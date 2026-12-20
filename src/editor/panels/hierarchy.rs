//! Scene objects panel (hierarchy tree, rename, drag to reparent).

use super::*;

impl Editor {
    pub(in crate::editor) fn hierarchy_ui(&mut self, ui: &mut egui::Ui, engine: &mut Engine) {
        let ctx = ui.ctx().clone();
        let focused = self.focus == Panel::Hierarchy && !self.game_focus;
        style::panel_header(ui, "Scene objects", focused);
        // scene picker: which scene is being edited, plus a button for a new one
        let mut scene_pick = None;
        let mut new_scene = false;
        // right to left: the "+" button takes its real size first, the picker gets exactly what is left
        // (sizing it from a guessed button width overflowed and made the panel grow every frame)
        let row = egui::vec2(ui.available_width(), ui.spacing().interact_size.y.max(field_h()));
        ui.allocate_ui_with_layout(row, egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let scenes = crate::project::list_scenes(&engine.root);
            let start = engine.config.start_scene.clone();
            if style::tip(ui.button("+"), "New scene").clicked() {
                new_scene = true;
            }
            let w = ui.available_width().max(0.0);
            let cb = egui::ComboBox::from_id_salt("scene_pick").width(w).truncate().selected_text(format!("Scene: {}", engine.scene_name)).show_ui(ui, |ui| {
                for (i, n) in scenes.iter().enumerate() {
                    let label = if *n == start { format!("{n}  (start)") } else { n.clone() };
                    if ui.selectable_label(*n == engine.scene_name, label).clicked() {
                        scene_pick = Some(i);
                    }
                }
            });
            style::tip(cb.response, "Scene being edited. Lua switches scenes with go(\"name\"). Game > Make this the start scene picks where the game begins");
        });
        if let Some(i) = scene_pick {
            self.run(Action::Pick(Choice::Scene, i as u8), &ctx, engine);
        }
        if new_scene {
            self.run(Action::NewScene, &ctx, engine);
        }
        let fid = Id::new("hier_filter");
        let fr = ui.add(egui::TextEdit::singleline(&mut self.hier_filter).id(fid).hint_text(egui::RichText::new("Filter").color(DIM())).desired_width(f32::INFINITY));
        if fr.has_focus() && (key(&ctx, Key::Escape) || key(&ctx, Key::ArrowDown) || key(&ctx, Key::Enter)) {
            fr.surrender_focus();
        }
        let typing = style::typing(&ctx);

        // flatten the tree (or a filtered flat list)
        let mut rows: Vec<(Handle, usize)> = Vec::new();
        let mut infos: HashMap<Handle, (String, String, bool)> = HashMap::new();
        {
            let st = engine.shared.borrow();
            let filter = self.hier_filter.to_lowercase();
            let mut kids: HashMap<Handle, Vec<Handle>> = HashMap::new();
            let mut roots = Vec::new();
            for (h, o) in st.world.iter() {
                let mut tags = String::new();
                if o.light.is_some() {
                    tags.push_str("light ");
                }
                if let Some(c) = &o.camera {
                    if c.active {
                        tags.push_str(&format!("cam p{} ", c.priority));
                    } else {
                        tags.push_str("cam off ");
                    }
                }
                if let Some(b) = &o.body {
                    tags.push_str(&b.kind);
                    tags.push(' ');
                }
                if !o.script.is_empty() {
                    tags.push_str("lua");
                }
                infos.insert(h, (o.name.clone(), tags, o.from_scene));
                if !filter.is_empty() {
                    if o.name.to_lowercase().contains(&filter) || o.tag.to_lowercase().contains(&filter) {
                        rows.push((h, 0));
                    }
                    continue;
                }
                match o.parent.filter(|p| st.world.alive(*p)) {
                    Some(p) => kids.entry(p).or_default().push(h),
                    None => roots.push(h),
                }
            }
            if filter.is_empty() {
                fn dfs(h: Handle, d: usize, kids: &HashMap<Handle, Vec<Handle>>, out: &mut Vec<(Handle, usize)>) {
                    out.push((h, d));
                    if let Some(k) = kids.get(&h) {
                        for c in k {
                            dfs(*c, d + 1, kids, out);
                        }
                    }
                }
                for r in roots {
                    dfs(r, 0, &kids, &mut rows);
                }
            }
        }
        self.hier_rows = rows.iter().map(|r| r.0).collect();

        let mut scroll_sel = false;
        if focused && !typing && self.rename.is_none() {
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Slash)) {
                fr.request_focus();
            }
            let n = rows.len();
            let cur = self.selected.and_then(|s| rows.iter().position(|r| r.0 == s));
            let mut next = None;
            if key(&ctx, Key::ArrowDown) && n > 0 {
                next = Some(cur.map(|c| (c + 1).min(n - 1)).unwrap_or(0));
            }
            if key(&ctx, Key::ArrowUp) && n > 0 {
                next = Some(cur.map(|c| c.saturating_sub(1)).unwrap_or(0));
            }
            if key(&ctx, Key::PageDown) && n > 0 {
                next = Some(cur.map(|c| (c + 15).min(n - 1)).unwrap_or(0));
            }
            if key(&ctx, Key::PageUp) && n > 0 {
                next = Some(cur.map(|c| c.saturating_sub(15)).unwrap_or(0));
            }
            if key(&ctx, Key::Home) && n > 0 {
                next = Some(0);
            }
            if key(&ctx, Key::End) && n > 0 {
                next = Some(n - 1);
            }
            if let Some(i) = next {
                self.selected = Some(rows[i].0);
                scroll_sel = true;
            }
            if key(&ctx, Key::Enter) && self.selected.is_some() {
                self.view.frame_selected(engine, self.selected);
            }
        }

        let mut clicked = None;
        let mut dbl = None;
        let mut rename_done: Option<Option<String>> = None;
        let mut ctx_action: Option<(Handle, Action)> = None;
        let mut ctx_unparent: Option<Handle> = None;
        if rows.is_empty() {
            ui.add_space(8.0);
            let msg = if self.hier_filter.is_empty() {
                "No objects yet.\n\nAdd one with the buttons on the scene, or press Shift+1 for a cube.".to_string()
            } else {
                format!("Nothing matches \"{}\".", self.hier_filter)
            };
            ui.add(egui::Label::new(RichText::new(msg).color(DIM())).wrap());
        }
        let mut drop_target: Option<Option<Handle>> = None;
        let drag_active = self.hier_drag;
        let pointer_pos = ctx.input(|i| i.pointer.hover_pos());
        egui::ScrollArea::vertical().id_salt("hier_scroll").auto_shrink([false, false]).show_rows(ui, row_h(), rows.len(), |ui, range| {
            for i in range {
                let (h, depth) = rows[i];
                let Some((name, tags, from_scene)) = infos.get(&h) else { continue };
                let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), row_h()), Sense::click_and_drag());
                let sel = self.selected == Some(h);
                let p = ui.painter();
                if sel {
                    p.rect_filled(rect, 0.0, if focused { ACCENT_DIM() } else if style::pico() { PANEL_HI() } else { HOVER() });
                    p.rect_filled(Rect::from_min_size(rect.min, egui::vec2(2.0, row_h())), 0.0, ACCENT());
                    if scroll_sel {
                        resp.scroll_to_me(None);
                    }
                } else if resp.hovered() {
                    p.rect_filled(rect, 0.0, PANEL_HI());
                }
                if let Some(dragged) = drag_active {
                    if dragged != h && pointer_pos.is_some_and(|pp| rect.contains(pp)) {
                        p.rect_stroke(rect, 0.0, Stroke::new(2.0_f32, ACCENT()), egui::StrokeKind::Inside);
                        drop_target = Some(Some(h));
                    }
                }
                let x = rect.left() + 8.0 + depth as f32 * 12.0;
                if depth > 0 {
                    p.line_segment([egui::pos2(x - 7.0, rect.top()), egui::pos2(x - 7.0, rect.center().y)], Stroke::new(1.0_f32, BORDER()));
                    p.line_segment([egui::pos2(x - 7.0, rect.center().y), egui::pos2(x - 2.0, rect.center().y)], Stroke::new(1.0_f32, BORDER()));
                }
                let renaming = matches!(&self.rename, Some((rh, _, _)) if *rh == h);
                if renaming {
                    let (_, text, just) = self.rename.as_mut().unwrap();
                    let er = Rect::from_min_max(egui::pos2(x, rect.top() + 1.0), rect.max - egui::vec2(4.0, 1.0));
                    let r = ui.put(er, egui::TextEdit::singleline(text).id(Id::new("rename_box")));
                    if *just {
                        r.request_focus();
                        *just = false;
                    } else if r.lost_focus() || !r.has_focus() {
                        let ok = ctx.input(|i| i.key_pressed(Key::Enter));
                        rename_done = Some(ok.then(|| text.clone()));
                    }
                    if r.has_focus() && ctx.input(|i| i.key_pressed(Key::Escape)) {
                        rename_done = Some(None);
                    }
                } else {
                    let col = if *from_scene { TEXT() } else { DIM() };
                    p.text(egui::pos2(x, rect.center().y), Align2::LEFT_CENTER, name, ui_font(14.5), col);
                    p.text(rect.right_center() - egui::vec2(6.0, 0.0), Align2::RIGHT_CENTER, tags, ui_font(12.5), DIM());
                }
                style::help_if(resp.hovered(), "Click to select. Right-click for menu. Drag onto another object to parent it. Double-click or F2 renames");
                if !renaming && resp.drag_started() {
                    self.hier_drag = Some(h);
                }
                if resp.clicked() {
                    clicked = Some(h);
                }
                if resp.double_clicked() {
                    dbl = Some(h);
                }
                let has_parent = engine.shared.borrow().world.get(h).is_some_and(|o| o.parent.is_some());
                resp.context_menu(|ui| {
                    clicked = Some(h);
                    if ui.button("Rename  (F2)").clicked() {
                        dbl = Some(h);
                        ui.close_menu();
                    }
                    if ui.button("Duplicate  (Ctrl+D)").clicked() {
                        ctx_action = Some((h, Action::Duplicate));
                        ui.close_menu();
                    }
                    if ui.button("Frame selected  (F)").clicked() {
                        ctx_action = Some((h, Action::FocusSelected));
                        ui.close_menu();
                    }
                    if ui.button("Snap to ground").clicked() {
                        ctx_action = Some((h, Action::SnapToGround));
                        ui.close_menu();
                    }
                    if has_parent && ui.button("Unparent (make root)").clicked() {
                        ctx_unparent = Some(h);
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Add preset script...").clicked() {
                        ctx_action = Some((h, Action::AddPreset));
                        ui.close_menu();
                    }
                    if ui.button("Save as prefab...").clicked() {
                        ctx_action = Some((h, Action::SavePrefab));
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Delete  (Del)").clicked() {
                        ctx_action = Some((h, Action::Delete));
                        ui.close_menu();
                    }
                });
            }
        });
        if let Some(dragged) = self.hier_drag {
            let (root_rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), row_h()), Sense::hover());
            let over_root = pointer_pos.is_some_and(|pp| root_rect.contains(pp));
            let p = ui.painter();
            p.rect_filled(root_rect, 0.0, if over_root { ACCENT_DIM() } else { PANEL_HI() });
            p.rect_stroke(root_rect, 0.0, Stroke::new(if over_root { 2.0_f32 } else { 1.0_f32 }, if over_root { ACCENT() } else { BORDER() }), egui::StrokeKind::Inside);
            p.text(root_rect.center(), Align2::CENTER_CENTER, "Drop here to make root (unparent)", ui_font(12.5), if over_root { TEXT() } else { DIM() });
            if over_root {
                drop_target = Some(None);
            }
            if let Some(pp) = pointer_pos {
                let dname = infos.get(&dragged).map(|i| i.0.as_str()).unwrap_or("object");
                let tp = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::new("hier_drag_ghost")));
                let galley = tp.layout_no_wrap(dname.to_string(), ui_font(13.0), TEXT());
                let grect = Rect::from_min_size(pp + egui::vec2(14.0, 6.0), galley.size() + egui::vec2(12.0, 6.0));
                tp.rect_filled(grect, 0.0, PANEL());
                tp.rect_stroke(grect, 0.0, Stroke::new(1.0_f32, ACCENT()), egui::StrokeKind::Inside);
                tp.galley(grect.min + egui::vec2(6.0, 3.0), galley, TEXT());
            }
            if !ctx.input(|i| i.pointer.primary_down()) {
                self.hier_drag = None;
                if let Some(new_parent) = drop_target {
                    let changed = engine.shared.borrow_mut().world.set_parent(dragged, new_parent);
                    if changed {
                        self.touched = true;
                        self.selected = Some(dragged);
                        let msg = match new_parent {
                            Some(ph) => format!("parented under '{}'", infos.get(&ph).map(|i| i.0.as_str()).unwrap_or("object")),
                            None => "moved to root".into(),
                        };
                        self.toast(msg, GREEN());
                    }
                }
            }
        }
        if let Some(h) = clicked {
            self.selected = Some(h);
            self.focus = Panel::Hierarchy;
        }
        if let Some(h) = ctx_unparent {
            if engine.shared.borrow_mut().world.set_parent(h, None) {
                self.touched = true;
                self.toast("moved to root", GREEN());
            }
        }
        if let Some((h, act)) = ctx_action {
            self.selected = Some(h);
            self.focus = Panel::Hierarchy;
            self.run(act, &ctx, engine);
        }
        if let Some(h) = dbl {
            let name = infos.get(&h).map(|i| i.0.clone()).unwrap_or_default();
            self.rename = Some((h, name, true));
        }
        if let Some(done) = rename_done {
            if let (Some(new), Some((h, _, _))) = (done, &self.rename) {
                let new = new.trim().to_string();
                if !new.is_empty() {
                    let mut st = engine.shared.borrow_mut();
                    let taken = st.world.find(&new).is_some_and(|o| o != *h);
                    let new = if taken { st.world.unique_name(&new) } else { new };
                    if let Some(o) = st.world.get_mut(*h) {
                        o.name = new;
                    }
                    self.touched = true;
                }
            }
            self.rename = None;
        }
    }

    // ------------------------------------------------------------------ assets
}
