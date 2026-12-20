//! Floating windows (preferences, about, shortcuts, dialogs) and confirmation prompts.

use super::*;

impl Editor {
    pub(in crate::editor) fn windows(&mut self, ctx: &egui::Context, engine: &mut Engine) {
        let any = self.show_api || self.show_shortcuts || self.show_about || self.show_prefs;
        if any && !self.game_focus && !self.palette.open && self.dialog.is_none() && !style::typing(&ctx) && key(ctx, Key::Escape) {
            if self.show_prefs {
                self.show_prefs = false;
            } else if self.show_shortcuts {
                self.show_shortcuts = false;
            } else if self.show_about {
                self.show_about = false;
            } else {
                self.show_api = false;
            }
        }
        if self.show_api {
            let mut open = true;
            let (api_pos, api_size) = match self.prefs.api_rect {
                Some(r) => {
                    let (p, s) = style::fit_saved_rect(ctx, r);
                    (p, s)
                }
                None => ([200.0, 70.0], [620.0, 560.0]),
            };
            let api_rect = style::animated_window(
                ctx,
                egui::Id::new("gs_lua_api"),
                "Lua API",
                &mut open,
                Some(api_pos),
                Some(api_size),
                true,
                |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("search").color(DIM()));
                    ui.add(egui::TextEdit::singleline(&mut self.api_filter).desired_width(f32::INFINITY).hint_text(egui::RichText::new("e.g. spawn, raycast, sfx").color(DIM())));
                });
                let doc = include_str!("../../../docs/API.md");
                let f = self.api_filter.to_lowercase();
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    for line in doc.lines() {
                        if !f.is_empty() && !line.to_lowercase().contains(&f) {
                            continue;
                        }
                        if let Some(h) = line.strip_prefix("## ").or_else(|| line.strip_prefix("# ")) {
                            ui.add_space(6.0);
                            ui.label(RichText::new(h).color(ACCENT()).strong());
                        } else if let Some(h) = line.strip_prefix("### ") {
                            ui.label(RichText::new(h).color(CYAN()).strong());
                        } else if line.starts_with("```") {
                        } else {
                            ui.label(RichText::new(line).monospace());
                        }
                    }
                });
            });
            if let Some(r) = api_rect {
                let new = [r.min.x, r.min.y, r.width(), r.height()];
                let moved = self.prefs.api_rect.map_or(true, |o| o.iter().zip(new).any(|(a, b)| (a - b).abs() > 1.0));
                if moved && !ctx.input(|i| i.pointer.any_down()) {
                    self.prefs.api_rect = Some(new);
                    self.prefs.save();
                }
            }
            self.show_api &= open;
        }
        if self.show_shortcuts {
            let mut open = true;
            style::animated_window(
                ctx,
                egui::Id::new("gs_shortcuts"),
                "Keyboard shortcuts",
                &mut open,
                Some([240.0, 70.0]),
                Some([560.0, 560.0]),
                true,
                |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    let extra: &[(&str, &str)] = &[
                        ("Alt+F/E/G/V/O/H", "open a menu (arrows + Enter inside)"),
                        ("Esc", "give the keyboard back from the game / close"),
                        ("Tab / Shift+Tab", "next / previous field in a panel"),
                        ("/", "filter the hierarchy or assets list"),
                        ("Up / Down / Enter", "move and activate in lists"),
                        ("WASD QE / IJKL", "fly / turn the editor camera (scene focused)"),
                        ("Arrows, PgUp/PgDn", "move the selected object (Shift = fine)"),
                        ("Ctrl+Left/Right", "rotate the selected object"),
                        ("Ctrl while dragging", "snap the gizmo to the grid"),
                    ];
                    egui::Grid::new("sc_extra").num_columns(2).striped(true).spacing([16.0, 3.0]).show(ui, |ui| {
                        for (k, d) in extra {
                            ui.label(RichText::new(*k).monospace().color(ACCENT()));
                            ui.label(*d);
                            ui.end_row();
                        }
                    });
                    for (menu, name, _) in actions::MENUS.iter().chain(std::iter::once(&(actions::Menu::Hidden, "Other shortcuts", egui::Key::Escape))) {
                        ui.add_space(8.0);
                        ui.label(RichText::new(*name).strong().color(TEXT()));
                        egui::Grid::new(("sc", name)).num_columns(2).striped(true).spacing([16.0, 3.0]).show(ui, |ui| {
                            for a in ACTIONS.iter().filter(|a| a.menu == *menu && !matches!(a.action, actions::Action::Sub(_))) {
                                match &a.shortcut {
                                    Some(sc) => ui.label(RichText::new(actions::shortcut_text(sc)).monospace().color(ACCENT())),
                                    None => ui.label(RichText::new("(palette)").monospace().color(DIM())),
                                };
                                ui.label(a.label);
                                ui.end_row();
                            }
                        });
                    }
                });
            });
            self.show_shortcuts &= open;
        }
        if self.show_about {
            let mut open = true;
            style::animated_window(
                ctx,
                egui::Id::new("gs_about"),
                "About",
                &mut open,
                Some([300.0, 160.0]),
                None,
                false,
                |ui| {
                ui.label(RichText::new("GameStudio").color(ACCENT()).strong());
                ui.label(format!("version {}", env!("CARGO_PKG_VERSION")));
                ui.label(RichText::new("Rust, wgpu, egui, mlua, rapier3d, rodio, gilrs").color(DIM()));
            });
            self.show_about &= open;
        }
        if self.show_prefs {
            let mut open = true;
            let mut changed = false;
            let scr = ctx.screen_rect();
            let max_w = (scr.width() - 24.0).max(240.0);
            let win_w = (900.0 * style::scale()).min(max_w);
            let max_h = (scr.height() * 0.7).clamp(200.0, 600.0).min((scr.height() - 24.0).max(160.0));
            style::animated_window_at(
                ctx,
                egui::Id::new("gs_prefs").with(self.prefs_opens),
                "Preferences",
                &mut open,
                Some([scr.center().x, scr.center().y]),
                Some([win_w, max_h]),
                true,
                true,
                |ui| {
                ui.set_max_width(win_w - 16.0);
                egui::ScrollArea::vertical()
                    .id_salt("prefs_scroll")
                    .max_height(max_h - 44.0)
                    .max_width(win_w - 16.0)
                    .auto_shrink([false, true])
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                    .show(ui, |ui| {
                ui.set_max_width(win_w - 40.0);
                egui::Grid::new("prefs").num_columns(2).spacing([12.0, 6.0]).max_col_width((win_w - 64.0) * 0.68).show(ui, |ui| {
                    ui.label("look");
                    ui.horizontal_wrapped(|ui| {
                        if ui.selectable_label(self.prefs.pico, "Retro (pixel)").clicked() && !self.prefs.pico {
                            self.prefs.pico = true;
                            changed = true;
                        }
                        if ui.selectable_label(!self.prefs.pico, "Clean").clicked() && self.prefs.pico {
                            self.prefs.pico = false;
                            changed = true;
                        }
                    });
                    ui.end_row();
                    ui.label("font");
                    ui.vertical(|ui| {
                        let auto = self.prefs.font.is_empty();
                        if ui.selectable_label(auto, "Auto (matches the look)").clicked() && !auto {
                            self.prefs.font.clear();
                            changed = true;
                        }
                        for f in style::FONTS {
                            let on = !auto && self.prefs.font == f.name;
                            // each font previews itself
                            let mut fonts_ok = true;
                            if f.data.is_some() && !ui.ctx().fonts(|x| x.families().iter().any(|fam| *fam == egui::FontFamily::Name(f.name.into()))) {
                                fonts_ok = false;
                            }
                            let text = if fonts_ok && f.data.is_some() {
                                RichText::new(f.name).font(egui::FontId::new(style::sz_for(f, style::TEXT_SIZE), egui::FontFamily::Name(f.name.into())))
                            } else {
                                RichText::new(f.name)
                            };
                            if ui.selectable_label(on, text).clicked() && !on {
                                self.prefs.font = f.name.to_string();
                                changed = true;
                            }
                        }
                    });
                    ui.end_row();
                    ui.label("cursor");
                    ui.horizontal_wrapped(|ui| {
                        for c in crate::editor::code::CursorStyle::ALL {
                            let on = self.prefs.cursor == c.name();
                            if ui.selectable_label(on, c.label()).clicked() && !on {
                                self.prefs.cursor = c.name().to_string();
                                changed = true;
                            }
                        }
                    });
                    ui.end_row();
                    ui.label("colors");
                    ui.vertical(|ui| {
                        let auto = self.prefs.scheme.is_empty();
                        if ui.selectable_label(auto, "Auto (matches the look)").clicked() && !auto {
                            self.prefs.scheme.clear();
                            changed = true;
                        }
                        for s in style::SCHEMES {
                            let on = !auto && self.prefs.scheme == s.name;
                            ui.horizontal_wrapped(|ui| {
                                // little swatch strip: background, panel, bar, accent, text
                                let (r, _) = ui.allocate_exact_size(egui::vec2(60.0, 18.0), Sense::hover());
                                for (i, c) in [s.bg, s.panel, s.bar, s.accent, s.text].iter().enumerate() {
                                    ui.painter().rect_filled(Rect::from_min_size(r.min + egui::vec2(i as f32 * 12.0, 0.0), egui::vec2(12.0, 18.0)), 0.0, *c);
                                }
                                let resp = ui.selectable_label(on, s.name);
                                if resp.clicked() && !on {
                                    self.prefs.scheme = s.name.to_string();
                                    changed = true;
                                }
                            });
                        }
                    });
                    ui.end_row();
                    ui.label("boot screen");
                    changed |= style::checkbox(ui, &mut self.prefs.boot_screen, "short intro with a jingle").changed();
                    ui.end_row();
                    ui.label("UI zoom");
                    changed |= ui.add(egui::Slider::new(&mut self.prefs.ui_scale, 0.6..=2.5).step_by(0.05)).changed();
                    ui.end_row();
                    ui.label("code font size");
                    changed |= ui.add(egui::Slider::new(&mut self.prefs.code_size, 9.0..=28.0).step_by(0.5)).changed();
                    ui.end_row();
                    ui.label("3D sensitivity");
                    changed |= ui.add(egui::Slider::new(&mut self.prefs.look_sensitivity, 0.1..=4.0).step_by(0.05).suffix("x")).changed();
                    ui.end_row();
                    ui.label("modeler tools");
                    changed |= style::checkbox(ui, &mut self.prefs.modeler_tools_left, "in left panel + toolbar").changed();
                    ui.end_row();
                    ui.label("polygon counter");
                    changed |= style::checkbox(ui, &mut self.prefs.show_poly_counter, "Show polygon counter").changed();
                    ui.end_row();
                    ui.label("animated caret");
                    changed |= style::checkbox(ui, &mut self.prefs.smooth_caret, "glide + trail + pulse").changed();
                    ui.end_row();
                    ui.label("auto restart");
                    changed |= style::checkbox(ui, &mut self.prefs.auto_restart, "restart on file change").changed();
                    ui.end_row();
                    ui.label("layout (clean look)");
                    ui.horizontal_wrapped(|ui| {
                        changed |= ui.radio_value(&mut self.prefs.layout, Layout::Docked, "docked").changed();
                        changed |= ui.radio_value(&mut self.prefs.layout, Layout::Overlay, "overlay").changed();
                    });
                    ui.end_row();
                });
                    });
            });
            if changed {
                self.prefs.save();
            }
            self.show_prefs &= open;
        }
        let _ = engine;
    }

    // ------------------------------------------------------------------ unsaved changes prompt

    pub(in crate::editor) fn pending_window(&mut self, ctx: &egui::Context, engine: &mut Engine) {
        let Some(p) = self.pending.clone() else { return };
        let mut choice = None;
        // Plain letters are not used: typing must never throw work away. Discard needs a click or Alt+D.
        if key(ctx, Key::Escape) {
            choice = Some(0);
        }
        if key(ctx, Key::Enter) {
            choice = Some(1);
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::ALT, Key::D)) {
            choice = Some(2);
        }
        let dirty_files: Vec<String> = self.code.tabs.iter().filter(|t| t.dirty()).map(|t| t.path.clone()).collect();
        let screen = ctx.screen_rect();
        egui::Area::new(Id::new("pending")).order(egui::Order::Tooltip).fixed_pos(egui::pos2(screen.center().x - 200.0, screen.center().y - 70.0)).show(ctx, |ui| {
            style::popup_frame(ctx, YELLOW()).inner_margin(egui::Margin::same(12)).show(ui, |ui| {
                ui.set_width(400.0);
                ui.label(RichText::new(if style::pico() { "UNSAVED CHANGES" } else { "Unsaved changes" }).color(YELLOW()).strong());
                ui.label("Save first?");
                for f in &dirty_files {
                    ui.label(RichText::new(format!("  {f}")).color(TEXT()));
                }
                if engine.scene_dirty {
                    ui.label(RichText::new("  the scene / project settings").color(TEXT()));
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button(RichText::new("Save  (Enter)").color(GREEN())).clicked() {
                        choice = Some(1);
                    }
                    if ui.button(RichText::new("Discard  (Alt+D)").color(RED())).clicked() {
                        choice = Some(2);
                    }
                    if ui.button("Cancel  (Esc)").clicked() {
                        choice = Some(0);
                    }
                });
                ui.label(RichText::new("Discarded text is kept: File > Restore earlier version").color(DIM()));
            });
        });
        let Some(c) = choice else { return };
        self.pending = None;
        if c == 0 {
            return;
        }
        if c == 1 {
            self.save(engine, true);
        } else {
            for t in &mut self.code.tabs {
                if t.dirty() {
                    crate::editor::history::keep(&engine.root, &t.path, &t.text, "discarded");
                }
                t.text = t.saved.clone();
            }
            engine.scene_dirty = false;
        }
        match p {
            Pending::Quit => self.quit = true,
            Pending::Open(path) => {
                self.synth_designer.save_if_changed(engine);
                self.modeler.save_if_changed(engine);
                engine.open(path);
                self.on_project_opened(engine);
            }
        }
    }

    // ------------------------------------------------------------------ dialogs

    pub(in crate::editor) fn dialog_submit(&mut self, ctx: &egui::Context, engine: &mut Engine, kind: Kind, text: String) {
        match kind {
            Kind::NewProject => {
                let dir = dialogs::expand(&text);
                let name = dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "My Game".into());
                match crate::project::create_project(&dir, &name) {
                    Ok(()) => {
                        self.toast(format!("created {}", dir.display()), GREEN());
                        self.open_project(engine, dir);
                    }
                    Err(e) => self.toast(e, RED()),
                }
            }
            Kind::OpenProject => {
                let dir = dialogs::expand(&text);
                if crate::project::is_project(&dir) {
                    self.open_project(engine, std::fs::canonicalize(&dir).unwrap_or(dir));
                } else {
                    self.toast(format!("{} has no main.lua or game.json", dir.display()), RED());
                }
            }
            Kind::NewScript => {
                let mut rel = text.trim_start_matches("./").to_string();
                if !rel.ends_with(".lua") {
                    rel.push_str(".lua");
                }
                let path = engine.root.join(&rel);
                if !path.exists() {
                    if let Some(p) = path.parent() {
                        let _ = std::fs::create_dir_all(p);
                    }
                    if let Err(e) = std::fs::write(&path, crate::project::SCRIPT_TEMPLATE) {
                        self.toast(format!("can't create {rel}: {e}"), RED());
                        return;
                    }
                    engine.rescan();
                }
                self.refresh_files(engine, true);
                self.open_file(ctx, engine, &rel);
                if let Some(h) = self.selected {
                    if let Some(o) = engine.shared.borrow_mut().world.get_mut(h) {
                        if o.script.is_empty() {
                            o.script = rel.clone();
                        }
                    }
                    self.touched = true;
                }
            }
            Kind::NewScene | Kind::RenameScene => {
                let name = crate::project::clean_scene_name(&text);
                if name.is_empty() || crate::project::scene_exists(&engine.root, &name) {
                    self.toast(if name.is_empty() { "type a name".to_string() } else { format!("there already is a scene '{name}'") }, RED());
                    return;
                }
                if engine.scene_dirty {
                    if let Err(e) = engine.save() {
                        self.toast(format!("can't save: {e}"), RED());
                        return;
                    }
                }
                if kind == Kind::NewScene {
                    let ground = crate::project::SceneNode {
                        name: "ground".into(),
                        mesh: "cube".into(),
                        texture: "grid".into(),
                        pos: [0.0, -0.5, 0.0],
                        scale: [20.0, 1.0, 20.0],
                        color: [0.55, 0.75, 0.45, 1.0],
                        tile: 20.0,
                        body: Some(Default::default()),
                        ..Default::default()
                    };
                    let scene = crate::project::Scene { objects: vec![ground] };
                    if let Err(e) = crate::project::save_scene_named(&engine.root, &name, &scene) {
                        self.toast(format!("can't create the scene: {e}"), RED());
                        return;
                    }
                    self.switch_scene(engine, &name);
                    self.toast(format!("new scene '{name}' (Lua: go(\"{name}\"))"), GREEN());
                } else {
                    let old = engine.scene_name.clone();
                    if old == crate::project::MAIN_SCENE {
                        self.toast("the first scene is always called main", YELLOW());
                        return;
                    }
                    let from = engine.root.join(crate::project::scene_rel(&old));
                    if let Err(e) = std::fs::rename(&from, engine.root.join(crate::project::scene_rel(&name))) {
                        self.toast(format!("can't rename: {e}"), RED());
                        return;
                    }
                    engine.scene_name = name.clone();
                    if engine.config.start_scene == old {
                        engine.config.start_scene = name.clone();
                        let _ = crate::project::save_config(&engine.root, &engine.config);
                    }
                    engine.rescan();
                    self.refresh_files(engine, true);
                    self.toast(format!("renamed scene to '{name}'"), GREEN());
                }
            }
            Kind::SavePrefab => {
                let Some(h) = self.selected else {
                    self.toast("select an object first", YELLOW());
                    return;
                };
                let nodes = engine.extract_prefab(h);
                match crate::project::save_prefab(&engine.root, &text, &nodes) {
                    Ok(p) => {
                        engine.rescan();
                        self.refresh_files(engine, true);
                        self.toast(format!("saved prefab {}", p.file_name().unwrap_or_default().to_string_lossy()), GREEN());
                    }
                    Err(e) => self.toast(format!("save prefab failed: {e}"), RED()),
                }
            }
            Kind::ExportGame => {
                let dst = dialogs::expand(&text);
                match crate::editor::export::export_game(&engine.root, &dst) {
                    Ok(p) => self.toast(format!("exported game to {}", p.display()), GREEN()),
                    Err(e) => self.toast(format!("export failed: {e}"), RED()),
                }
            }
            Kind::Import => {
                let src = dialogs::expand(&text);
                let Some(name) = src.file_name() else { return };
                let dst_dir = engine.root.join("assets");
                let _ = std::fs::create_dir_all(&dst_dir);
                let dst = dst_dir.join(name);
                match std::fs::copy(&src, &dst) {
                    Ok(_) => {
                        // OBJ files usually come with a material file and textures next to them.
                        if crate::assets::ext_of(&text) == "obj" {
                            let mtl = src.with_extension("mtl");
                            if let Some(mtl_name) = mtl.file_name().filter(|_| mtl.exists()) {
                                let _ = std::fs::copy(&mtl, dst_dir.join(mtl_name));
                                // Textures the material uses (map_Kd etc.), kept at the same relative path.
                                let base = mtl.parent().unwrap_or(Path::new("."));
                                for line in std::fs::read_to_string(&mtl).unwrap_or_default().lines() {
                                    let t = line.trim();
                                    if !t.starts_with("map_") && !t.starts_with("bump") && !t.starts_with("norm") {
                                        continue;
                                    }
                                    let Some(tex) = t.split_whitespace().last() else { continue };
                                    let rel_tex = Path::new(tex);
                                    if rel_tex.is_absolute() || rel_tex.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
                                        continue;
                                    }
                                    let to = dst_dir.join(rel_tex);
                                    if let Some(dir) = to.parent() {
                                        let _ = std::fs::create_dir_all(dir);
                                    }
                                    let _ = std::fs::copy(base.join(rel_tex), to);
                                }
                            }
                        }
                        let rel = Path::new("assets").join(name).display().to_string();
                        self.refresh_files(engine, true);
                        self.toast(format!("imported {rel}"), GREEN());
                        self.asset_filter = rel;
                        self.focus = Panel::Assets;
                    }
                    Err(e) => self.toast(format!("import failed: {e}"), RED()),
                }
            }
        }
    }
}
