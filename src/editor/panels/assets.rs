//! Project files panel.

use super::*;

impl Editor {
    pub(in crate::editor) fn assets_ui(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, engine: &mut Engine) {
        let focused = self.focus == Panel::Assets && !self.game_focus;
        style::panel_header(ui, "Project files", focused);
        self.refresh_files(engine, false);
        let fid = Id::new("asset_filter");
        let fr = ui.add(egui::TextEdit::singleline(&mut self.asset_filter).id(fid).hint_text(egui::RichText::new("Filter").color(DIM())).desired_width(f32::INFINITY));
        if fr.has_focus() && (key(ctx, Key::Escape) || key(ctx, Key::ArrowDown) || key(ctx, Key::Enter)) {
            fr.surrender_focus();
        }
        let mut run_action: Option<Action> = None;
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if style::tip(ui.small_button("+ Script"), "Create a new Lua script in scripts/").clicked() {
                run_action = Some(Action::NewScript);
            }
            if style::tip(ui.small_button("Import"), "Copy models, images, or sounds into this project").clicked() {
                run_action = Some(Action::Import);
            }
            let n = self.unused_files.len();
            if n > 0 || !self.prefs.hide_unused {
                let label = if self.prefs.hide_unused { format!("{n} unused hidden") } else { "Hide unused".to_string() };
                let help = "Files no scene, prefab or used script refers to. Hiding only hides them from this list, nothing is deleted";
                if style::tip(ui.small_button(label), help).clicked() {
                    self.prefs.hide_unused = !self.prefs.hide_unused;
                    self.prefs.save();
                }
            }
        });
        ui.add_space(2.0);

        let filter = self.asset_filter.to_lowercase();
        let filtering = !filter.is_empty();
        let collapsed_id = Id::new("assets_collapsed_dirs");
        let mut collapsed_dirs = ctx.data_mut(|d| d.get_temp_mut_or_default::<std::collections::BTreeSet<String>>(collapsed_id).clone());

        let mut folders: std::collections::BTreeMap<String, Vec<(String, String)>> = std::collections::BTreeMap::new();
        let mut root_files: Vec<String> = Vec::new();
        let pin_key = engine.root.display().to_string();
        let pins: Vec<String> = self.prefs.pins.get(&pin_key).map(|v| v.iter().filter(|p| self.files.contains(p)).cloned().collect()).unwrap_or_default();
        let mut pin_toggle: Option<String> = None;
        for f in &self.files {
            if filtering && !f.to_lowercase().contains(&filter) {
                continue;
            }
            if pins.contains(f) || (self.prefs.hide_unused && !filtering && self.unused_files.contains(f)) {
                continue;
            }
            if let Some((dir, rest)) = f.split_once('/') {
                folders.entry(format!("{dir}/")).or_default().push((f.clone(), rest.to_string()));
            } else {
                root_files.push(f.clone());
            }
        }

        enum AssetRow {
            Folder { key: String, label: egui::text::LayoutJob, count: usize, collapsed: bool },
            File { path: String, display: String, in_folder: bool, is_last: bool },
        }

        let mut rows: Vec<AssetRow> = Vec::new();
        let shown_pins: Vec<&String> = pins.iter().filter(|f| !filtering || f.to_lowercase().contains(&filter)).collect();
        if !shown_pins.is_empty() {
            // "\u{1}" keeps the group's collapse key apart from any real folder name.
            let key = "\u{1}pinned".to_string();
            let count = shown_pins.len();
            let collapsed = !filtering && collapsed_dirs.contains(&key);
            rows.push(AssetRow::Folder { key, label: egui::text::LayoutJob::simple_singleline("pinned".into(), ui_font(), TEXT()), count, collapsed });
            if !collapsed {
                for (idx, path) in shown_pins.into_iter().enumerate() {
                    rows.push(AssetRow::File { display: path.clone(), path: path.clone(), in_folder: true, is_last: idx + 1 == count });
                }
            }
        }
        for (dir, files) in folders {
            let count = files.len();
            let collapsed = !filtering && collapsed_dirs.contains(&dir);
            rows.push(AssetRow::Folder { key: dir.clone(), label: egui::text::LayoutJob::simple_singleline(dir, ui_font(), TEXT()), count, collapsed });
            if !collapsed {
                for (idx, (path, display)) in files.into_iter().enumerate() {
                    rows.push(AssetRow::File { path, display, in_folder: true, is_last: idx + 1 == count });
                }
            }
        }
        if !root_files.is_empty() {
            let root_key = String::new();
            let count = root_files.len();
            let collapsed = !filtering && collapsed_dirs.contains(&root_key);
            rows.push(AssetRow::Folder { key: root_key, label: egui::text::LayoutJob::simple_singleline("root".into(), ui_font(), TEXT()), count, collapsed });
            if !collapsed {
                for (idx, path) in root_files.into_iter().enumerate() {
                    rows.push(AssetRow::File { display: path.clone(), path, in_folder: true, is_last: idx + 1 == count });
                }
            }
        }

        let n = rows.len();
        self.asset_sel = self.asset_sel.min(n.saturating_sub(1));
        let mut activate = None;
        let mut toggle_dir = None;
        let mut scroll = false;
        if focused && !style::typing(&ctx) {
            if key(ctx, Key::Slash) {
                fr.request_focus();
            }
            if key(ctx, Key::ArrowDown) && n > 0 {
                self.asset_sel = (self.asset_sel + 1).min(n - 1);
                scroll = true;
            }
            if key(ctx, Key::ArrowUp) {
                self.asset_sel = self.asset_sel.saturating_sub(1);
                scroll = true;
            }
            if key(ctx, Key::Enter) && n > 0 {
                match &rows[self.asset_sel] {
                    AssetRow::Folder { key, .. } => {
                        if !filtering {
                            toggle_dir = Some(key.clone());
                        }
                    }
                    AssetRow::File { path, .. } => {
                        activate = Some(path.clone());
                    }
                }
            }
        }
        if n == 0 {
            ui.add_space(8.0);
            let msg = if self.asset_filter.is_empty() {
                "This project folder is empty.\n\nFile > New script makes a Lua file, File > Import copies in models, images and sounds.".to_string()
            } else {
                format!("No file matches \"{}\".", self.asset_filter)
            };
            ui.add(egui::Label::new(RichText::new(msg).color(DIM())).wrap());
        } else {
            egui::ScrollArea::vertical().id_salt("asset_scroll").auto_shrink([false, false]).show_rows(ui, row_h(), n, |ui, range| {
                for i in range {
                    let row = &rows[i];
                    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), row_h()), Sense::click());
                    let p = ui.painter();
                    let is_sel = i == self.asset_sel && focused;
                    if is_sel {
                        p.rect_filled(rect, 0.0, ACCENT_DIM());
                        p.rect_filled(Rect::from_min_size(rect.min, egui::vec2(2.0, row_h())), 0.0, ACCENT());
                        if scroll {
                            resp.scroll_to_me(None);
                        }
                    } else if resp.hovered() {
                        p.rect_filled(rect, 0.0, PANEL_HI());
                    }
                    match row {
                        AssetRow::Folder { key, label, count, collapsed } => {
                            let arrow_col = if resp.hovered() { TEXT() } else { DIM() };
                            let name_g = p.layout_job(label.clone());
                            let count_g = p.layout_no_wrap(count.to_string(), ui_font(), DIM());
                            let clip = p.with_clip_rect(rect.intersect(p.clip_rect()));
                            style::fold_arrow(&clip, egui::pos2(rect.left() + 12.0, rect.center().y), !*collapsed, arrow_col);
                            clip.galley(egui::pos2(rect.left() + 22.0, rect.center().y - name_g.size().y / 2.0), name_g, TEXT());
                            clip.galley(egui::pos2(rect.right() - 6.0 - count_g.size().x, rect.center().y - count_g.size().y / 2.0), count_g, DIM());
                            if resp.clicked() {
                                self.asset_sel = i;
                                self.focus = Panel::Assets;
                                if !filtering {
                                    toggle_dir = Some(key.clone());
                                }
                            }
                            style::tip(resp, "Click or Enter to expand or collapse folder");
                        }
                        AssetRow::File { path, display, in_folder, is_last } => {
                            let text_x = if *in_folder {
                                let guide_x = rect.left() + 13.0;
                                let v_end = if *is_last { rect.center().y } else { rect.bottom() };
                                p.line_segment([egui::pos2(guide_x, rect.top()), egui::pos2(guide_x, v_end)], Stroke::new(1.0_f32, BORDER()));
                                p.line_segment([egui::pos2(guide_x, rect.center().y), egui::pos2(guide_x + 7.0, rect.center().y)], Stroke::new(1.0_f32, BORDER()));
                                rect.left() + 25.0
                            } else {
                                rect.left() + 8.0
                            };
                            let (kind, col) = kind_of(path);
                            // the type label only shows when it fits next to the name
                            let name_g = p.layout_no_wrap(display.clone(), ui_font(), TEXT());
                            let kind_g = p.layout_no_wrap(kind.to_string(), ui_font(), col);
                            let indent = text_x - rect.left();
                            let fits = indent + name_g.size().x + kind_g.size().x + 16.0 <= rect.width();
                            let clip = p.with_clip_rect(rect.intersect(p.clip_rect()));
                            clip.galley(egui::pos2(text_x, rect.center().y - name_g.size().y / 2.0), name_g, TEXT());
                            if fits {
                                clip.galley(egui::pos2(rect.right() - 6.0 - kind_g.size().x, rect.center().y - kind_g.size().y / 2.0), kind_g, col);
                            }
                            if resp.clicked() {
                                self.asset_sel = i;
                                self.focus = Panel::Assets;
                            }
                            if resp.double_clicked() {
                                activate = Some(path.clone());
                            }
                            let mut open_json: Option<String> = None;
                            let mut attach_script: Option<String> = None;
                            let has_sel = self.selected.is_some();
                            let is_prefab = path.starts_with("prefabs/") && path.ends_with(".json");
                            let kind = kind_of(path).0;
                            resp.context_menu(|ui| {
                                self.asset_sel = i;
                                self.focus = Panel::Assets;
                                if is_prefab {
                                    if ui.button("Add prefab to scene").clicked() {
                                        activate = Some(path.clone());
                                        ui.close_menu();
                                    }
                                    if ui.button("Open JSON").clicked() {
                                        open_json = Some(path.clone());
                                        ui.close_menu();
                                    }
                                } else if kind == "lua" {
                                    if ui.button("Open in code editor").clicked() {
                                        activate = Some(path.clone());
                                        ui.close_menu();
                                    }
                                    if has_sel && ui.button("Attach script to selected").clicked() {
                                        attach_script = Some(path.clone());
                                        ui.close_menu();
                                    }
                                } else if kind == "model" {
                                    if ui.button("Add model to scene").clicked() {
                                        activate = Some(path.clone());
                                        ui.close_menu();
                                    }
                                } else if kind == "image" {
                                    if has_sel && ui.button("Apply texture to selected").clicked() {
                                        activate = Some(path.clone());
                                        ui.close_menu();
                                    }
                                } else if kind == "sound" {
                                    if ui.button("Play sound").clicked() {
                                        activate = Some(path.clone());
                                        ui.close_menu();
                                    }
                                } else if ui.button("Open").clicked() {
                                    activate = Some(path.clone());
                                    ui.close_menu();
                                }
                                ui.separator();
                                let pinned = pins.contains(path);
                                let label = if pinned { "Unpin" } else { "Pin to top" };
                                if ui.button(label).clicked() {
                                    pin_toggle = Some(path.clone());
                                    ui.close_menu();
                                }
                                if ui.button("Copy path").clicked() {
                                    ctx.copy_text(path.clone());
                                    self.toast("copied path", GREEN());
                                    ui.close_menu();
                                }
                            });
                            if let Some(p) = open_json {
                                self.open_file(ctx, engine, &p);
                            }
                            if let Some(sp) = attach_script {
                                if let Some(h) = self.selected {
                                    if let Some(o) = engine.shared.borrow_mut().world.get_mut(h) {
                                        o.script = sp.clone();
                                    }
                                    self.touched = true;
                                    self.toast(format!("attached {sp}"), GREEN());
                                }
                            }
                            style::tip(resp, "Enter or double-click: open code, add a prefab or model, put a texture on the selected object, or play a sound. Right-click for menu");
                        }
                    }
                }
            });
        }
        if let Some(dir) = toggle_dir {
            if !collapsed_dirs.remove(&dir) {
                collapsed_dirs.insert(dir);
            }
            ctx.data_mut(|d| {
                *d.get_temp_mut_or_default::<std::collections::BTreeSet<String>>(collapsed_id) = collapsed_dirs;
            });
        }
        if let Some(f) = pin_toggle {
            let list = self.prefs.pins.entry(pin_key).or_default();
            if let Some(i) = list.iter().position(|p| *p == f) {
                list.remove(i);
            } else {
                list.push(f);
            }
            self.prefs.save();
        }
        if let Some(a) = run_action {
            self.run(a, ctx, engine);
        }
        if let Some(f) = activate {
            self.activate_asset(ctx, engine, &f);
        }
    }

    pub(in crate::editor) fn activate_asset(&mut self, ctx: &egui::Context, engine: &mut Engine, f: &str) {
        if f.starts_with("prefabs/") && f.ends_with(".json") {
            let stem = Path::new(f).file_stem().and_then(|s| s.to_str()).unwrap_or("");
            if !stem.is_empty() {
                let pos = self.view.cam.pos + self.view.cam.forward() * 6.0;
                let pos = glam::Vec3::new((pos.x * 2.0).round() / 2.0, (pos.y.max(0.5) * 2.0).round() / 2.0, (pos.z * 2.0).round() / 2.0);
                match engine.instantiate_prefab(stem, pos, false) {
                    Ok(h) => {
                        self.selected = Some(h);
                        self.touched = true;
                        self.toast(format!("added prefab {stem}"), GREEN());
                    }
                    Err(e) => self.toast(e, RED()),
                }
                return;
            }
        }
        match kind_of(f).0 {
            "lua" | "json" | "text" => self.open_file(ctx, engine, f),
            "model" => self.add_object(engine, f),
            "image" => {
                if let Some(h) = self.selected {
                    let mut st = engine.shared.borrow_mut();
                    let tex = st.assets.texture(f);
                    match tex {
                        Ok(id) => {
                            if let Some(o) = st.world.get_mut(h) {
                                o.texture_src = f.to_string();
                                o.texture = Some(id);
                            }
                            drop(st);
                            self.touched = true;
                            self.toast(format!("texture {f} applied"), GREEN());
                        }
                        Err(e) => {
                            drop(st);
                            self.toast(e, RED());
                        }
                    }
                } else {
                    self.toast("select an object first to apply a texture", YELLOW());
                }
            }
            "sound" => {
                let path = engine.root.join(f);
                if let Err(e) = engine.shared.borrow_mut().audio.play_file(&path, 1.0, 1.0) {
                    self.toast(e, RED());
                }
            }
            _ => {}
        }
    }

    // ------------------------------------------------------------------ inspector
}
