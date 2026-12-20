//! Editor commands: running actions (menus, shortcuts, palette, test labels) and palette choices.

use super::*;
use dialogs::{Kind, PathDialog};

/// Pixel sizes offered in the Game > Pixel size submenu.
pub(super) const PIXEL_SIZES: [f32; 8] = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0];

impl Editor {
    /// Options of a choice for submenus and the palette: (label, checked, enabled).
    pub(super) fn choice_options(&self, c: Choice, engine: &Engine) -> Vec<(String, bool, bool)> {
        let st = engine.shared.borrow();
        let pk = self.prefs.pico;
        match c {
            Choice::RenderLook => {
                let cur = &st.world.env.look.preset;
                crate::world::LOOK_PRESETS.iter().map(|p| (p.1.to_string(), cur == p.0, true)).collect()
            }
            Choice::GamePalette => crate::palette::NAMES.iter().map(|n| (n.to_string(), st.world.fx.palette == *n, true)).collect(),
            Choice::PixelSize => PIXEL_SIZES
                .iter()
                .map(|p| (if *p == 1.0 { "1  (full resolution)".to_string() } else { format!("{p}") }, (st.world.fx.pixel - p).abs() < 0.01, true))
                .collect(),
            Choice::EditorLook => vec![("Retro (pixel, one screen at a time)".into(), pk, true), ("Clean (panels and tabs)".into(), !pk, true)],
            Choice::Scheme => {
                let auto = self.prefs.scheme.is_empty();
                let mut v = vec![("Auto (matches the look)".to_string(), auto, true)];
                v.extend(style::SCHEMES.iter().map(|s| (s.name.to_string(), !auto && self.prefs.scheme == s.name, true)));
                v
            }
            Choice::Font => {
                let auto = self.prefs.font.is_empty();
                let mut v = vec![("Auto (matches the look)".to_string(), auto, true)];
                v.extend(style::FONTS.iter().map(|f| (f.name.to_string(), !auto && self.prefs.font == f.name, true)));
                v
            }
            Choice::Cursor => code::CursorStyle::ALL.iter().map(|c| (c.label().to_string(), self.code.cursor == *c, true)).collect(),
            Choice::Scene => crate::project::list_scenes(&engine.root)
                .into_iter()
                .map(|n| {
                    let label = if n == engine.config.start_scene { format!("{n}  (start)") } else { n.clone() };
                    (label, n == engine.scene_name, true)
                })
                .collect(),
            Choice::Layout => vec![
                ("Docked panels".into(), self.prefs.layout == Layout::Docked, !pk),
                ("Overlay on the game".into(), self.prefs.layout == Layout::Overlay, !pk),
            ],
        }
    }

    /// Applies option `i` of a choice.
    pub(super) fn pick(&mut self, c: Choice, i: usize, ctx: &egui::Context, engine: &mut Engine) {
        match c {
            Choice::RenderLook => {
                let Some(p) = crate::world::LOOK_PRESETS.get(i) else { return };
                self.set_look_preset(engine, p.0);
            }
            Choice::GamePalette => {
                let Some(n) = crate::palette::NAMES.get(i) else { return };
                let mut st = engine.shared.borrow_mut();
                st.world.fx.palette = n.to_string();
                st.world.fx.palette_colors = crate::palette::named(n).unwrap_or_default();
                engine.config.fx.palette = n.to_string();
                engine.config.fx.palette_colors.clear();
                drop(st);
                engine.scene_dirty = true;
                self.touched = true;
                self.toast(format!("palette: {n}"), ACCENT());
            }
            Choice::PixelSize => {
                let Some(p) = PIXEL_SIZES.get(i).copied() else { return };
                engine.shared.borrow_mut().world.fx.pixel = p;
                engine.config.fx.pixel = p;
                engine.scene_dirty = true;
                self.touched = true;
                self.toast(format!("pixel size {p}"), ACCENT());
            }
            Choice::EditorLook => {
                let want = i == 0;
                if want != self.prefs.pico {
                    self.run(Action::ToggleLook, ctx, engine);
                }
            }
            Choice::Scheme => {
                self.prefs.scheme = if i == 0 { String::new() } else { style::SCHEMES.get(i - 1).map(|s| s.name.to_string()).unwrap_or_default() };
                self.prefs.save();
                self.apply_style(ctx, true);
                self.toast(format!("colors: {}", style::scheme().name), ACCENT());
            }
            Choice::Font => {
                self.prefs.font = if i == 0 { String::new() } else { style::FONTS.get(i - 1).map(|f| f.name.to_string()).unwrap_or_default() };
                self.prefs.save();
                self.apply_style(ctx, true);
                self.toast(format!("font: {}", style::font().name), ACCENT());
            }
            Choice::Cursor => {
                let Some(c) = code::CursorStyle::ALL.get(i) else { return };
                self.prefs.cursor = c.name().to_string();
                self.code.cursor = *c;
                self.prefs.save();
            }
            Choice::Layout => {
                self.prefs.layout = if i == 0 { Layout::Docked } else { Layout::Overlay };
                self.prefs.save();
            }
            Choice::Scene => {
                let Some(name) = crate::project::list_scenes(&engine.root).get(i).cloned() else { return };
                if name == engine.scene_name {
                    return;
                }
                if engine.scene_dirty {
                    if let Err(e) = engine.save() {
                        self.toast(format!("can't save this scene first: {e}"), RED());
                        return;
                    }
                }
                self.switch_scene(engine, &name);
                self.toast(format!("scene: {name}"), ACCENT());
            }
        }
    }

    /// Copies preset `i` into scripts/ (reusing an identical copy, else a free name) and attaches
    /// it to the selected object; with nothing selected it just opens the copy.
    pub(super) fn use_preset(&mut self, ctx: &egui::Context, engine: &mut Engine, i: usize) {
        let Some(p) = crate::presets::all().get(i) else { return };
        let dir = engine.root.join("scripts");
        let _ = std::fs::create_dir_all(&dir);
        let stem = p.file.trim_end_matches(".lua");
        let mut rel = String::new();
        for n in 1..100 {
            let name = if n == 1 { format!("{stem}.lua") } else { format!("{stem}{n}.lua") };
            let path = dir.join(&name);
            match std::fs::read_to_string(&path) {
                Ok(old) if old == p.source => {
                    rel = format!("scripts/{name}");
                    break;
                }
                Ok(_) => continue,
                Err(_) => {
                    if let Err(e) = std::fs::write(&path, p.source) {
                        self.toast(format!("can't write {name}: {e}"), RED());
                        return;
                    }
                    rel = format!("scripts/{name}");
                    break;
                }
            }
        }
        if rel.is_empty() {
            return;
        }
        engine.rescan();
        self.refresh_files(engine, true);
        let needs = if p.needs.is_empty() || p.needs.starts_with("nothing") { String::new() } else { format!(". Needs {}", p.needs) };
        match self.selected.filter(|_| engine.state == RunState::Editing) {
            Some(h) => {
                if let Some(o) = engine.shared.borrow_mut().world.get_mut(h) {
                    o.script = rel.clone();
                }
                self.touched = true;
                self.toast(format!("attached {} ({rel}){needs}", p.name), GREEN());
            }
            None => {
                self.open_file(ctx, engine, &rel);
                self.toast(format!("added {rel}: attach it in the Inspector's Script field{needs}"), GREEN());
            }
        }
    }

    /// Runs an action by its menu label, or a few test helpers (used by `--action`).
    pub fn run_by_label(&mut self, label: &str, ctx: &egui::Context, engine: &mut Engine) {
        if label == "save thumbnail" {
            self.thumb_request = true;
            return;
        }
        if let Some(rest) = label.strip_prefix("scheme ") {
            let i = style::scheme_index(rest, self.prefs.pico);
            self.prefs.scheme = style::SCHEMES[i].name.to_string();
            return;
        }
        // "Color scheme: nord", "Game look: ps1", ...
        if let Some((head, opt)) = label.split_once(": ") {
            if let Some(c) = Choice::ALL.iter().find(|c| c.label().eq_ignore_ascii_case(head)) {
                let opt = opt.to_lowercase();
                match self.choice_options(*c, engine).iter().position(|o| o.0.to_lowercase().starts_with(&opt)) {
                    Some(i) => self.pick(*c, i, ctx, engine),
                    None => eprintln!("--action: '{head}' has no option '{opt}'"),
                }
                return;
            }
        }
        if label.starts_with("modeler knife") {
            if !(self.modeler_active()) {
                self.run(Action::Modeler, ctx, engine);
            }
            self.modeler.knife_test_action(label);
            return;
        }
        if label == "clean" {
            self.prefs.pico = false;
            return;
        }
        if label == "boot" {
            self.boot = Some((Instant::now(), 0));
            return;
        }
        if let Some(q) = label.strip_prefix("manual search ") {
            self.manual.query = q.to_string();
            self.manual.open = true;
            return;
        }
        if label == "modeler tools left" {
            self.prefs.modeler_tools_left = true;
            return;
        }
        if let Some(which) = label.strip_prefix("modeler ").and_then(|r| r.strip_suffix(" test")) {
            if !(self.modeler_active()) {
                self.run(Action::Modeler, ctx, engine);
            }
            if which == "paint save" {
                // Painted demo model saved into the project and added to the scene (the Add to Scene flow).
                self.modeler.debug_scene("paint");
                if let Some(p) = self.modeler.save_current_model(engine) {
                    self.add_object(engine, &p);
                }
                return;
            }
            if which == "paint resave" {
                // Repaint the front face and re-save: the scene object must pick up the new texture.
                self.modeler.debug_repaint();
                self.modeler.save_current_model(engine);
                return;
            }
            self.modeler.debug_scene(which);
            return;
        }
        if let Some(rest) = label.strip_prefix("select ") {
            self.selected = engine.shared.borrow().world.find(rest);
            return;
        }
        if let Some(rest) = label.strip_prefix("open ") {
            self.open_file(ctx, engine, rest);
            return;
        }
        if let Some(rest) = label.strip_prefix("menu ") {
            if let Some((m, _, _)) = actions::MENUS.iter().find(|m| m.1.eq_ignore_ascii_case(rest)) {
                self.menubar.open_menu(*m);
            }
            return;
        }
        if let Some(rest) = label.strip_prefix("type ") {
            if let Some(t) = self.code.tabs.get_mut(self.code.active) {
                t.text.push_str(&rest.replace("\\n", "\n"));
            }
            return;
        }
        let l = label.to_lowercase();
        match ACTIONS.iter().find(|a| a.label.to_lowercase().starts_with(&l)) {
            Some(a) => self.run(a.action, ctx, engine),
            None => eprintln!("--action: no action called '{label}'"),
        }
    }

    /// Saves edited scripts and runs the game (from the start scene, or the open scene / a
    /// restart of the running game), handing it keyboard focus.
    fn start_game(&mut self, engine: &mut Engine, from_start: bool) {
        if self.code.any_dirty() {
            if let Err(e) = self.code.save_all(&engine.root) {
                self.toast(format!("couldn't save scripts, playing the last saved version: {e}"), RED());
            }
        }
        if from_start {
            engine.play_from_start();
        } else if engine.state == RunState::Editing {
            engine.play();
        } else {
            engine.restart();
        }
        self.game_focus = true;
        self.focus = Panel::Viewport;
        self.center_code = false;
    }

    pub fn run(&mut self, a: Action, ctx: &egui::Context, engine: &mut Engine) {
        use Action::*;
        match a {
            NewProject => self.dialog = Some(PathDialog::new(Kind::NewProject, engine)),
            OpenProject => self.dialog = Some(PathDialog::new(Kind::OpenProject, engine)),
            Projects => self.projects.show_now(&self.prefs.projects_dir),
            Save => self.save(engine, false),
            SaveAll => self.save(engine, true),
            NewScript => self.dialog = Some(PathDialog::new(Kind::NewScript, engine)),
            Import => self.dialog = Some(PathDialog::new(Kind::Import, engine)),
            CloseTab => {
                if self.center_code {
                    self.code.close_active();
                    if self.code.tabs.is_empty() && !self.prefs.pico {
                        self.set_focus(ctx, engine, Panel::Viewport);
                    } else {
                        self.code.want_focus = true;
                    }
                }
            }
            OpenFolder => {
                let _ = std::process::Command::new("xdg-open").arg(&engine.root).spawn();
            }
            Quit => self.request_quit(engine),
            Undo => {
                if self.modeler_active() {
                    self.modeler.perform_undo();
                } else {
                    self.undo(engine);
                }
            }
            Redo => {
                if self.modeler_active() {
                    self.modeler.perform_redo();
                } else {
                    self.redo(engine);
                }
            }
            Duplicate => {
                if self.modeler_active() {
                    self.modeler.duplicate_selected();
                } else if let Some(h) = self.selected {
                    let sh = engine.shared.clone();
                    let mut st = sh.borrow_mut();
                    if let Some(mut o) = st.world.get(h).cloned() {
                        o.name = st.world.unique_name(&o.name);
                        o.pos.x += 1.0;
                        o.rb = None;
                        let body = engine.state != RunState::Editing && o.body.is_some();
                        let nh = st.spawn(o, body);
                        st.pending_scripts.clear();
                        drop(st);
                        self.selected = Some(nh);
                        self.touched = true;
                    }
                }
            }
            Delete => {
                if self.modeler_active() {
                    self.modeler.delete_selected();
                } else if let Some(h) = self.selected.take() {
                    engine.shared.borrow_mut().destroy(h);
                    self.touched = true;
                }
            }
            Rename => {
                if let Some(h) = self.selected {
                    let name = engine.shared.borrow().world.get(h).map(|o| o.name.clone()).unwrap_or_default();
                    self.rename = Some((h, name, true));
                    self.focus = Panel::Hierarchy;
                }
            }
            Deselect => {
                if self.modeler_active() {
                    self.modeler.clear_selection();
                } else {
                    self.selected = None;
                }
            }
            Find => {
                self.set_focus(ctx, engine, Panel::Code);
                self.code.open_find();
            }
            GotoLine => {
                self.set_focus(ctx, engine, Panel::Code);
                self.code.open_goto();
            }
            Preferences => {
                self.show_prefs = !self.show_prefs;
                if self.show_prefs {
                    self.prefs_opens = self.prefs_opens.wrapping_add(1);
                }
            }
            PlayRestart => self.start_game(engine, false),
            Stop => {
                engine.stop();
                self.game_focus = false;
                self.last = None;
            }
            Pause => engine.pause(),
            Step => {
                if engine.state == RunState::Playing {
                    engine.pause();
                }
                engine.step_once = true;
            }
            ToggleStyle => {
                let modern = engine.shared.borrow().world.env.style == Style::Modern;
                self.set_look_preset(engine, if modern { "retro" } else { "modern" });
            }
            RestoreVersion => {
                if self.code.tabs.is_empty() {
                    self.toast("open a script first", YELLOW());
                } else {
                    self.palette.toggle("version ");
                }
            }
            Sub(c) => {
                // from the palette or a shortcut: open the palette filtered to this choice
                self.palette.toggle(&format!("{}: ", c.label().to_lowercase()));
            }
            Pick(c, i) => self.pick(c, i as usize, ctx, engine),
            PixelUp | PixelDown => {
                let mut st = engine.shared.borrow_mut();
                let d = if a == PixelUp { 1.0 } else { -1.0 };
                let p = (st.world.fx.pixel.round() + d).clamp(1.0, 16.0);
                st.world.fx.pixel = p;
                engine.config.fx.pixel = p;
                drop(st);
                self.touched = true;
                self.toast(format!("pixel size {p}"), ACCENT());
            }
            CyclePalette => {
                let names = crate::palette::NAMES;
                let mut st = engine.shared.borrow_mut();
                let i = names.iter().position(|n| *n == st.world.fx.palette).map(|i| (i + 1) % names.len()).unwrap_or(0);
                st.world.fx.palette = names[i].to_string();
                st.world.fx.palette_colors = crate::palette::named(names[i]).unwrap_or_default();
                engine.config.fx.palette = st.world.fx.palette.clone();
                engine.config.fx.palette_colors.clear();
                drop(st);
                self.touched = true;
                self.toast(format!("palette: {}", names[i]), ACCENT());
            }
            TogglePolyCounter => {
                self.prefs.show_poly_counter = !self.prefs.show_poly_counter;
                self.prefs.save();
            }
            AutoRestart => {
                self.prefs.auto_restart = !self.prefs.auto_restart;
                engine.auto_restart = self.prefs.auto_restart;
                self.prefs.save();
            }
            ToggleEditor => {
                self.visible = !self.visible;
                self.game_focus = !self.visible || engine.is_running();
            }
            CommandPalette => self.palette.toggle(""),
            Profiler => self.show_profiler = !self.show_profiler,
            FocusViewport => self.set_focus(ctx, engine, Panel::Viewport),
            FocusCode => self.set_focus(ctx, engine, Panel::Code),
            FocusHierarchy => self.set_focus(ctx, engine, Panel::Hierarchy),
            FocusInspector => self.set_focus(ctx, engine, Panel::Inspector),
            FocusAssets => self.set_focus(ctx, engine, Panel::Assets),
            FocusConsole => self.set_focus(ctx, engine, Panel::Console),
            NextTab => {
                // cycles Scene -> file 1 -> file 2 -> ... -> Scene
                if !self.center_code && !self.code.tabs.is_empty() {
                    self.code.active = 0;
                    self.set_focus(ctx, engine, Panel::Code);
                } else if self.center_code && self.code.active + 1 < self.code.tabs.len() {
                    self.code.active += 1;
                    self.set_focus(ctx, engine, Panel::Code);
                } else {
                    self.set_focus(ctx, engine, Panel::Viewport);
                }
            }
            NextScreen | PrevScreen => {
                let order = [Panel::Viewport, Panel::Code, Panel::Console];
                let cur = order.iter().position(|p| Screen::of(*p) == Screen::of(self.focus)).unwrap_or(0);
                let n = if a == NextScreen { (cur + 1) % 3 } else { (cur + 2) % 3 };
                self.set_focus(ctx, engine, order[n]);
            }
            ToggleLook => {
                self.prefs.pico = !self.prefs.pico;
                self.prefs.save();
                self.apply_style(ctx, true);
                self.toast(if self.prefs.pico { "retro look" } else { "clean look" }, ACCENT());
            }
            DetachGame => self.detached = !self.detached,
            Fullscreen => self.fullscreen_toggle = true,
            ToggleFiles => self.show_files = !self.show_files,
            Bevel => {
                if self.modeler_active() {
                    self.modeler.begin_bevel();
                }
            }
            ZoomIn => self.prefs.ui_scale = (self.prefs.ui_scale + 0.1).min(2.5),
            ZoomOut => self.prefs.ui_scale = (self.prefs.ui_scale - 0.1).max(0.6),
            ZoomReset => self.prefs.ui_scale = 1.0,
            AddPyramid => {
                if self.modeler_active() {
                    self.modeler.add_primitive("pyramid");
                }
            }
            AddCube | AddSphere | AddPlane | AddCylinder | AddCone | AddCapsule | AddRamp => {
                let kind = match a {
                    AddCube => "cube",
                    AddSphere => "sphere",
                    AddPlane => "plane",
                    AddCylinder => "cylinder",
                    AddCone => "cone",
                    AddCapsule => "capsule",
                    _ => "ramp",
                };
                if self.modeler_active() {
                    self.modeler.add_primitive(kind);
                    self.toast(format!("added {kind} to model"), GREEN());
                } else {
                    self.add_object(engine, kind);
                }
            }
            AddLight => self.add_object(engine, "light"),
            AddCamera => self.add_object(engine, "camera"),
            AddEmpty => self.add_object(engine, "empty"),
            AddTrigger => self.add_object(engine, "trigger"),
            AddPreset => self.palette.toggle("preset "),
            GizmoMove => {
                self.view.gizmo = scene_view::GizmoMode::Move;
                self.toast("move tool", ACCENT());
            }
            GizmoRotate => {
                self.view.gizmo = scene_view::GizmoMode::Rotate;
                self.toast("rotate tool", ACCENT());
            }
            GizmoScale => {
                self.view.gizmo = scene_view::GizmoMode::Scale;
                self.toast("scale tool", ACCENT());
            }
            SnapToGround => {
                if let Some(h) = self.selected {
                    if self.view.snap_to_ground(engine, h) {
                        self.touched = true;
                        self.toast("snapped to ground", GREEN());
                    }
                }
            }
            SavePrefab => {
                if let Some(h) = self.selected {
                    let name = engine.shared.borrow().world.get(h).map(|o| o.name.clone()).unwrap_or_default();
                    let mut d = PathDialog::new(Kind::SavePrefab, engine);
                    d.text = name;
                    self.dialog = Some(d);
                }
            }
            AddPrefab => self.palette.toggle("prefab "),
            SynthDesigner => {
                if self.focus == Panel::Synth || self.center_synth {
                    self.center_synth = false;
                    self.set_focus(ctx, engine, Panel::Viewport);
                } else {
                    self.center_code = false;
                    self.center_modeler = false;
                    self.center_synth = true;
                    self.set_focus(ctx, engine, Panel::Synth);
                }
            }
            Modeler => {
                if self.modeler_active() {
                    self.center_modeler = false;
                    self.set_focus(ctx, engine, Panel::Viewport);
                } else {
                    self.center_code = false;
                    self.center_synth = false;
                    self.center_modeler = true;
                    self.set_focus(ctx, engine, Panel::Modeler);
                }
            }
            ExportGame => self.dialog = Some(PathDialog::new(Kind::ExportGame, engine)),
            NewScene => self.dialog = Some(PathDialog::new(Kind::NewScene, engine)),
            RenameScene => {
                if engine.scene_name == crate::project::MAIN_SCENE {
                    self.toast("the first scene is always called main", YELLOW());
                } else {
                    self.dialog = Some(PathDialog::new(Kind::RenameScene, engine));
                }
            }
            SetStartScene => {
                engine.config.start_scene = engine.scene_name.clone();
                match crate::project::save_config(&engine.root, &engine.config) {
                    Ok(()) => self.toast(format!("the game now starts in '{}'", engine.scene_name), GREEN()),
                    Err(e) => self.toast(format!("can't save game.json: {e}"), RED()),
                }
            }
            PlayFromStart => self.start_game(engine, true),
            AddModel => self.palette.toggle("model "),
            FocusSelected => self.view.frame_selected(engine, self.selected),
            ApiReference => self.manual.open = !self.manual.open,
            Shortcuts => self.show_shortcuts = !self.show_shortcuts,
            Examples => self.palette.toggle("example "),
            About => self.show_about = !self.show_about,
        }
        if matches!(a, ZoomIn | ZoomOut | ZoomReset) {
            self.prefs.save();
        }
    }

    pub(super) fn handle_shortcuts(&mut self, ctx: &egui::Context, engine: &mut Engine) {
        if self.palette.open || self.dialog.is_some() || self.pending.is_some() {
            return;
        }
        if self.menubar.is_open() {
            return;
        }
        if self.visible && self.menubar.handle_alt(ctx) {
            return;
        }
        let typing = style::typing(ctx);
        let game_keys = self.keyboard_to_game(engine);
        // Esc returns the keyboard from the game to the editor
        if self.visible && self.game_focus && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            self.game_focus = false;
            engine.shared.borrow_mut().input.want_lock = false;
            return;
        }
        let mut fired = Vec::new();
        for info in ACTIONS {
            let Some(sc) = &info.shortcut else { continue };
            if info.scope == Scope::Editor && (typing || game_keys || !self.visible) {
                continue;
            }
            if info.action == Action::FocusSelected && (self.focus != Panel::Viewport || self.modeler_active()) {
                continue;
            }
            // Ctrl+B is Bevel inside the 3D modeler and "Show project files" everywhere else.
            if (info.action == Action::Bevel && !self.modeler_active()) || (info.action == Action::ToggleFiles && self.modeler_active()) {
                continue;
            }
            if actions::take(ctx, sc) {
                fired.push(info.action);
            }
        }
        for a in fired {
            self.run(a, ctx, engine);
        }
    }

    pub(super) fn palette_entries(&mut self, engine: &Engine) -> Vec<palette::Entry> {
        let mut v = Vec::new();
        for info in ACTIONS {
            if let Action::Sub(c) = info.action {
                for (i, (label, _, enabled)) in self.choice_options(c, engine).into_iter().enumerate() {
                    if enabled {
                        v.push(palette::Entry { label: format!("{}: {label}", c.label()), detail: String::new(), item: palette::Item::Action(Action::Pick(c, i as u8)) });
                    }
                }
                continue;
            }
            v.push(palette::Entry {
                label: info.label.to_string(),
                detail: info.shortcut.as_ref().map(actions::shortcut_text).unwrap_or_default(),
                item: palette::Item::Action(info.action),
            });
        }
        self.refresh_files(engine, false);
        for f in &self.files {
            let ext = crate::assets::ext_of(f);
            if ext == "lua" || ext == "json" {
                v.push(palette::Entry { label: format!("open {f}"), detail: "file".into(), item: palette::Item::OpenFile(f.clone()) });
            }
            if ["obj", "gltf", "glb"].contains(&ext.as_str()) {
                v.push(palette::Entry { label: format!("model {f}"), detail: "add to scene".into(), item: palette::Item::AddModel(f.clone()) });
            }
        }
        let st = engine.shared.borrow();
        for (h, o) in st.world.iter().take(2000) {
            v.push(palette::Entry { label: format!("select {}", o.name), detail: o.mesh_src.clone(), item: palette::Item::SelectObject(h) });
        }
        let ex = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples");
        if let Ok(rd) = std::fs::read_dir(ex) {
            for e in rd.flatten() {
                if crate::project::is_project(&e.path()) {
                    v.push(palette::Entry {
                        label: format!("example {}", e.file_name().to_string_lossy()),
                        detail: "open project".into(),
                        item: palette::Item::OpenProject(e.path()),
                    });
                }
            }
        }
        if let Some(t) = self.code.tabs.get(self.code.active) {
            for (p, ms, why, size) in history::list(&engine.root, &t.path) {
                v.push(palette::Entry { label: format!("version {}  {}  ({why})", t.path, history::age(ms)), detail: format!("{size} bytes"), item: palette::Item::RestoreVersion(p) });
            }
        }
        for (i, p) in crate::presets::all().iter().enumerate() {
            v.push(palette::Entry { label: format!("preset {}: {}", p.category, p.name), detail: p.about.clone(), item: palette::Item::Preset(i) });
        }
        for name in crate::project::list_prefabs(&engine.root) {
            v.push(palette::Entry { label: format!("prefab {name}"), detail: "add prefab to the current scene".into(), item: palette::Item::Prefab(name) });
        }
        for r in &self.prefs.recent {
            v.push(palette::Entry { label: format!("recent {r}"), detail: "open project".into(), item: palette::Item::OpenProject(PathBuf::from(r)) });
        }
        v
    }
}
