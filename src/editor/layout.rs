//! Editor window layout: top bar, center tabs, toolbar, docked panels, retro screens, overlays.

use super::*;

#[derive(Clone, Copy)]
pub(super) enum Icon {
    Play,
    Restart,
    Pause,
    Stop,
}

/// Square icon button with painted glyphs (no font icons needed).
pub(super) fn icon_button(ui: &mut egui::Ui, rect: Rect, icon: Icon, color: Color32, enabled: bool, tip: &str) -> bool {
    let sense = if enabled { egui::Sense::click() } else { egui::Sense::hover() };
    let resp = style::tip(ui.interact(rect, egui::Id::new(("icon_btn", rect.min.x as i32)), sense), tip);
    let p = ui.painter();
    if enabled && resp.hovered() {
        p.rect_filled(rect, 0.0, BAR_HOVER());
    }
    let col = if enabled { color } else { BAR_OFF() };
    let c = rect.center();
    match icon {
        Icon::Play => {
            let pts = vec![c + egui::vec2(-5.0, -7.0), c + egui::vec2(7.0, 0.0), c + egui::vec2(-5.0, 7.0)];
            p.add(egui::Shape::convex_polygon(pts, col, egui::Stroke::NONE));
        }
        Icon::Restart => {
            p.rect_filled(Rect::from_center_size(c + egui::vec2(-7.0, 0.0), egui::vec2(2.5, 14.0)), 0.0, col);
            let pts = vec![c + egui::vec2(-3.0, -7.0), c + egui::vec2(8.0, 0.0), c + egui::vec2(-3.0, 7.0)];
            p.add(egui::Shape::convex_polygon(pts, col, egui::Stroke::NONE));
        }
        Icon::Pause => {
            p.rect_filled(Rect::from_center_size(c + egui::vec2(-3.5, 0.0), egui::vec2(3.5, 14.0)), 0.0, col);
            p.rect_filled(Rect::from_center_size(c + egui::vec2(3.5, 0.0), egui::vec2(3.5, 14.0)), 0.0, col);
        }
        Icon::Stop => {
            p.rect_filled(Rect::from_center_size(c, egui::vec2(12.0, 12.0)), 0.0, col);
        }
    }
    resp.clicked()
}

// 7 x 7 pixel-art icons for the retro screen tabs
pub(super) const ICON_SCENE: [&str; 7] = ["..###..", "##...##", "#.###.#", "#..#..#", "#..#..#", "##.#.##", "..###.."];

pub(super) const ICON_CODE: [&str; 7] = ["####...", ".......", ".#####.", ".......", ".###...", ".......", "#####.."];

pub(super) const ICON_MODELER: [&str; 7] = ["..###..", ".#...#.", "#.###.#", "#..#..#", "#..#..#", ".#.#.#.", "..###.."];

pub(super) const ICON_SYNTH: [&str; 7] = ["...####", "...#..#", "...#..#", "...#..#", ".###.##", ".###.##", "......."];

pub(super) const ICON_CONSOLE: [&str; 7] = [".......", "#......", ".#.....", "..#....", ".#.....", "#..###.", "......."];

// 7 x 7 pixel-art toolbar icons
pub(super) const TB_CUBE: [&str; 7] = [".#####.", "#....##", "#####.#", "#...#.#", "#...#.#", "#...##.", "#####.."];

pub(super) const TB_SPHERE: [&str; 7] = ["..###..", ".#####.", "##.####", "#######", "#######", ".#####.", "..###.."];

pub(super) const TB_PLANE: [&str; 7] = [".......", ".......", "..#####", ".#...#.", "#####..", ".......", "......."];

pub(super) const TB_CYLINDER: [&str; 7] = [".#####.", "#.....#", "#######", "#.....#", "#.....#", "#.....#", ".#####."];

pub(super) const TB_CONE: [&str; 7] = ["...#...", "...#...", "..#.#..", "..#.#..", ".#...#.", ".#...#.", "#######"];

pub(super) const TB_CAPSULE: [&str; 7] = ["..###..", ".#...#.", ".#...#.", ".#...#.", ".#...#.", ".#...#.", "..###.."];

pub(super) const TB_RAMP: [&str; 7] = [".......", "......#", ".....##", "....#.#", "...#..#", "..#...#", "#######"];

pub(super) const TB_LIGHT: [&str; 7] = ["...#...", ".#...#.", "..###..", "#.###.#", "..###..", ".#...#.", "...#..."];

pub(super) const TB_CAMERA: [&str; 7] = [".......", ".####.#", ".#..###", ".#..###", ".####.#", ".......", "......."];

pub(super) const TB_TRIGGER: [&str; 7] = ["#.#.#.#", ".......", "#.....#", "...#...", "#.....#", ".......", "#.#.#.#"];

pub(super) const TB_EMPTY: [&str; 7] = ["...#...", "...#...", ".......", "##...##", ".......", "...#...", "...#..."];

pub(super) const TB_MODEL: [&str; 7] = ["...#...", "...#...", ".#####.", "..###..", "#..#..#", "#.....#", "#######"];

pub(super) const TB_FRAME: [&str; 7] = ["##...##", "#.....#", ".......", "...#...", ".......", "#.....#", "##...##"];

pub(super) const TB_DUP: [&str; 7] = ["####...", "#..#...", "#.####.", "###..#.", "..#..#.", "..####.", "......."];

pub(super) const TB_DELETE: [&str; 7] = ["#.....#", ".#...#.", "..#.#..", "...#...", "..#.#..", ".#...#.", "#.....#"];

impl Editor {
    /// PICO-8 style intro: a burst of colour noise, the logo typed out, a little jingle.
    /// Any key or click skips it.
    pub(super) fn boot_screen(&mut self, ctx: &egui::Context, engine: &mut Engine) {
        let Some((start, notes)) = self.boot else { return };
        let t = start.elapsed().as_secs_f32();
        let skip = ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Key { pressed: true, .. })) || i.pointer.any_pressed());
        if t > 2.8 || (skip && t > 0.15) {
            self.boot = None;
            // swallow the key that skipped the intro
            ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Key { .. } | egui::Event::Text(_))));
            return;
        }
        ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Key { .. } | egui::Event::Text(_))));
        // jingle
        const JINGLE: [(f32, f32, f32); 5] = [(0.50, 523.25, 0.08), (0.60, 659.25, 0.08), (0.70, 783.99, 0.08), (0.80, 1046.5, 0.08), (0.92, 1567.98, 0.35)];
        if notes < JINGLE.len() && t >= JINGLE[notes].0 {
            let (_, f, d) = JINGLE[notes];
            let s = crate::audio::Synth { wave: crate::audio::Wave::Square, freq: f, dur: d, vol: 0.18, ..Default::default() };
            engine.shared.borrow_mut().audio.play_synth(&s);
            self.boot = Some((start, notes + 1));
        }
        const COLS: [u32; 15] = [0x1d2b53, 0x7e2553, 0x008751, 0xab5236, 0x5f574f, 0xc2c3c7, 0xfff1e8, 0xff004d, 0xffa300, 0xffec27, 0x00e436, 0x29adff, 0x83769c, 0xff77a8, 0xffccaa];
        let screen = ctx.screen_rect();
        egui::Area::new(egui::Id::new("boot")).order(egui::Order::Debug).fixed_pos(screen.min).show(ctx, |ui| {
            let p = ui.painter();
            p.rect_filled(screen, 0.0, Color32::BLACK);
            let cell = 24.0;
            if t < 0.45 {
                // colour noise, thinning out
                let frame = (t * 30.0) as u32;
                let density = 1.0 - t / 0.45;
                let cols = (screen.width() / cell) as u32 + 1;
                let rows = (screen.height() / cell) as u32 + 1;
                for y in 0..rows {
                    for x in 0..cols {
                        let h = (x.wrapping_mul(73_856_093) ^ y.wrapping_mul(19_349_663) ^ frame.wrapping_mul(83_492_791)).wrapping_mul(2_654_435_761);
                        if (h % 1000) as f32 / 1000.0 < density * 0.8 {
                            let c = style::rgb(COLS[(h >> 12) as usize % COLS.len()]);
                            p.rect_filled(Rect::from_min_size(screen.min + egui::vec2(x as f32, y as f32) * cell, egui::vec2(cell, cell * 0.5)), 0.0, c);
                        }
                    }
                }
                return;
            }
            let o = screen.min + egui::vec2(48.0, 48.0);
            // logo: a stack of PICO coloured blocks plus the name, one letter colour each
            for (i, c) in [0xff004du32, 0xffa300, 0xffec27, 0x00e436, 0x29adff, 0xff77a8].iter().enumerate() {
                let r = Rect::from_min_size(o + egui::vec2(i as f32 * 14.0, 0.0), egui::vec2(14.0, 56.0));
                p.rect_filled(r, 0.0, style::rgb(*c));
            }
            let name = "GAMESTUDIO";
            let shown = (((t - 0.45) / 0.04) as usize).min(name.len());
            let mut x = o.x + 6.0 * 14.0 + 20.0;
            for (i, ch) in name.chars().take(shown).enumerate() {
                let c = style::rgb([0xfff1e8, 0xffccaa, 0xff77a8, 0xffec27, 0x29adff][i % 5]);
                let g = p.layout_no_wrap(ch.to_string(), style::pixel_font(56.0), c);
                let w = g.size().x;
                p.galley(egui::pos2(x, o.y), g, c);
                x += w;
            }
            let lines = [
                (format!("gamestudio {}", env!("CARGO_PKG_VERSION")), 0xc2c3c7u32),
                (String::new(), 0),
                (format!("project: {}", engine.config.name), 0xfff1e8),
            ];
            for (i, (l, c)) in lines.iter().enumerate() {
                if t > 0.9 + i as f32 * 0.12 {
                    p.text(o + egui::vec2(0.0, 84.0 + i as f32 * 35.0), egui::Align2::LEFT_TOP, l, style::pixel_font(28.0), style::rgb(*c));
                }
            }
            if t > 1.5 && (t * 2.5) as u32 % 2 == 0 {
                p.text(o + egui::vec2(0.0, 84.0 + 4.0 * 35.0), egui::Align2::LEFT_TOP, "press any key", style::pixel_font(28.0), style::rgb(0xff77a8));
            }
        });
    }

    pub(super) fn top_bar(&mut self, ctx: &egui::Context, engine: &mut Engine) {
        let editing = engine.state == RunState::Editing;
        let modeler_active = self.modeler_active();
        if !modeler_active {
            self.modeler.cancel_knife();
        }
        let synth_active = (pico() && Screen::of(self.focus) == Screen::Synth) || (!pico() && self.center_synth);
        let flags = (
            editing,
            if modeler_active { self.modeler.has_selection() } else { self.selected.is_some() },
            self.show_profiler,
            self.prefs.auto_restart,
            self.prefs.layout,
            self.detached,
            if modeler_active { self.modeler.can_undo() } else { !self.undo.is_empty() },
            if modeler_active { self.modeler.can_redo() } else { !self.redo.is_empty() },
            !self.code.tabs.is_empty(),
            self.visible,
            self.prefs.pico,
            self.focus == Panel::Synth || self.center_synth,
            self.show_files,
            modeler_active,
            self.prefs.show_poly_counter,
        );
        let state = move |a: Action| -> (bool, Option<bool>) {
            use Action::*;
            let (editing, sel, prof, auto, _layout, det, cu, cr, tabs, vis, pk, synth, files, mod_on, polys) = flags;
            match a {
                Undo => ((editing || mod_on) && cu, None),
                Redo => ((editing || mod_on) && cr, None),
                Duplicate | Delete | Rename | FocusSelected | SnapToGround | SavePrefab => (sel, None),
                Deselect => (sel, None),
                AddPyramid => (mod_on, None),
                CloseTab | Find | GotoLine => (tabs, None),
                Profiler => (true, Some(prof)),
                SynthDesigner => (true, Some(synth)),
                ToggleFiles => (true, Some(files)),
                AutoRestart => (true, Some(auto)),
                TogglePolyCounter => (true, Some(polys)),
                Sub(Choice::Layout) => (!pk, None),
                NextScreen | PrevScreen => (pk, None),
                DetachGame => (true, Some(det)),
                ToggleEditor => (true, Some(vis)),
                _ => (true, None),
            }
        };
        let opts: Vec<(Choice, Vec<(String, bool, bool)>)> = if self.menubar.is_open() {
            Choice::ALL.iter().map(|c| (*c, self.choice_options(*c, engine))).collect()
        } else {
            Vec::new()
        };
        let options = |c: Choice| opts.iter().find(|o| o.0 == c).map(|o| o.1.clone()).unwrap_or_default();
        let mut run = None;
        let mut screen_click: Option<Panel> = None;
        egui::TopBottomPanel::top("top_bar")
            .exact_height(style::top_bar_h())
            .show_separator_line(!pico())
            .frame(egui::Frame::new().fill(BAR()))
            .show(ctx, |ui| {
                let full = ui.max_rect();
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.add_space(6.0);
                    run = self.menubar.show(ui, &state, &options);
                });

                // run controls, centred
                let c = full.center();
                let running = engine.is_running();
                let paused = engine.state == RunState::Paused;
                let sz = egui::vec2(36.0, big(28.0, 34.0));
                let r_play = Rect::from_center_size(c - egui::vec2(40.0, 0.0), sz);
                let r_pause = Rect::from_center_size(c, sz);
                let r_stop = Rect::from_center_size(c + egui::vec2(40.0, 0.0), sz);
                let (play_col, stop_col) = if pico() { (BAR_TEXT(), BAR_TEXT()) } else { (GREEN(), RED()) };
                let (play_icon, play_tip) = if running { (Icon::Restart, "Restart (F5)") } else { (Icon::Play, "Play (F5)") };
                if icon_button(ui, r_play, play_icon, play_col, true, play_tip) {
                    run = Some(Action::PlayRestart);
                }
                let (pause_icon, pause_tip) = if paused { (Icon::Play, "Resume (F6)") } else { (Icon::Pause, "Pause (F6)") };
                if icon_button(ui, r_pause, pause_icon, TEXT(), running, pause_tip) {
                    run = Some(Action::Pause);
                }
                if icon_button(ui, r_stop, Icon::Stop, stop_col, running, "Stop (Shift+F5)") {
                    run = Some(Action::Stop);
                }

                // PICO look: screen tabs on the right, like PICO-8's editor icons
                if pico() {
                    let cur = Screen::of(self.focus);
                    let tabs = [
                        (Screen::Scene, &ICON_SCENE[..], "Scene: place and edit objects (Ctrl+1, Alt+Left/Right)", Panel::Viewport),
                        (Screen::Code, &ICON_CODE[..], "Code: Lua scripts and project files (Ctrl+2)", Panel::Code),
                        (Screen::Modeler, &ICON_MODELER[..], "3D Modeler: build and export .obj models", Panel::Modeler),
                        (Screen::Synth, &ICON_SYNTH[..], "Synth: chiptune sound designer", Panel::Synth),
                        (Screen::Console, &ICON_CONSOLE[..], "Console: messages and Lua commands (Ctrl+6)", Panel::Console),
                    ];
                    let w = 44.0;
                    for (i, (scr, icon, tip, panel)) in tabs.iter().enumerate() {
                        let rect = Rect::from_min_size(egui::pos2(full.right() - 8.0 - w * (5 - i) as f32, full.top() + 4.0), egui::vec2(w - 4.0, full.height() - 4.0));
                        let resp = style::tip(ui.interact(rect, egui::Id::new(("screen_tab", i)), egui::Sense::click()), tip);
                        let active = cur == *scr;
                        let p = ui.painter();
                        if active {
                            p.rect_filled(rect, 0.0, PANEL());
                        } else if resp.hovered() {
                            p.rect_filled(rect, 0.0, BAR_HOVER());
                        }
                        let col = if active { TEXT() } else if resp.hovered() { BAR_TEXT() } else { BAR_OFF() };
                        pixel_icon(p, rect.center(), icon, 3.0, col);
                        if resp.clicked() {
                            screen_click = Some(*panel);
                        }
                    }
                    // Global Sound / Model picker in the open space between run controls and screen tabs
                    if synth_active || modeler_active {
                        let picker_area = Rect::from_min_max(
                            egui::pos2(c.x + 76.0, full.top()),
                            egui::pos2(full.right() - 8.0 - w * 5.0 - 12.0, full.max.y),
                        );
                        if picker_area.width() > 140.0 {
                            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(picker_area).layout(egui::Layout::right_to_left(egui::Align::Center)), |ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                if synth_active {
                                    let sounds = self.synth_designer.list_sound_names(engine);
                                    if style::tip(ui.button(egui::RichText::new("Save").color(TEXT())), "Save current sound to sfx/<name>.json").clicked() {
                                        self.synth_designer.save_current_sound(engine);
                                    }
                                    if style::tip(ui.button(egui::RichText::new("+").color(TEXT())), "Create a new named sound").clicked() {
                                        self.synth_designer.save_if_changed(engine);
                                        self.synth_designer.new_sound(engine);
                                    }
                                    let shown = if self.synth_designer.sound_name.is_empty() { "(sound)".to_string() } else { self.synth_designer.sound_name.clone() };
                                    egui::ComboBox::from_id_salt("top_sound_picker")
                                        .selected_text(shown)
                                        .width((picker_area.width() - 150.0).clamp(80.0, 150.0))
                                        .icon(style::combo_icon)
                                        .show_ui(ui, |ui| {
                                            if sounds.is_empty() {
                                                ui.label(egui::RichText::new("(no saved sounds)").color(DIM()));
                                            }
                                            for s in &sounds {
                                                if ui.selectable_label(self.synth_designer.sound_name == *s, s).clicked() {
                                                    self.synth_designer.save_if_changed(engine);
                                                    self.synth_designer.load_sound_by_name(engine, s);
                                                }
                                            }
                                        });
                                    ui.label(egui::RichText::new("Sound").color(BAR_TEXT()));
                                } else if modeler_active {
                                    let models = self.modeler.list_model_names(engine);
                                    if style::tip(ui.button(egui::RichText::new("Save").color(TEXT())), "Save current model to assets/<name>.obj").clicked() {
                                        self.modeler.save_current_model(engine);
                                    }
                                    if style::tip(ui.button(egui::RichText::new("+").color(TEXT())), "Start a new blank cube model").clicked() {
                                        self.modeler.save_if_changed(engine);
                                        self.modeler.new_model();
                                    }
                                    let shown = if self.modeler.name.is_empty() { "(model)".to_string() } else { self.modeler.name.clone() };
                                    egui::ComboBox::from_id_salt("top_model_picker")
                                        .selected_text(shown)
                                        .width((picker_area.width() - 150.0).clamp(80.0, 150.0))
                                        .icon(style::combo_icon)
                                        .show_ui(ui, |ui| {
                                            if models.is_empty() {
                                                ui.label(egui::RichText::new("(no saved models)").color(DIM()));
                                            }
                                            for m in &models {
                                                if ui.selectable_label(self.modeler.name == *m, m).clicked() {
                                                    self.modeler.save_if_changed(engine);
                                                    self.modeler.load_model_by_name(engine, m);
                                                }
                                            }
                                        });
                                    ui.label(egui::RichText::new("Model").color(BAR_TEXT()));
                                }
                            });
                        }
                    }
                    return;
                }

                // look controls, right aligned (or Sound/Model picker when those tabs are open)
                let right = Rect::from_min_max(egui::pos2(c.x + 80.0, full.top()), full.max);
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(right).layout(egui::Layout::right_to_left(egui::Align::Center)), |ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.add_space(10.0);
                    if synth_active {
                        let sounds = self.synth_designer.list_sound_names(engine);
                        if style::tip(ui.button("Save"), "Save current sound to sfx/<name>.json").clicked() {
                            self.synth_designer.save_current_sound(engine);
                        }
                        ui.add_space(4.0);
                        if style::tip(ui.button("+"), "Create a new named sound").clicked() {
                            self.synth_designer.save_if_changed(engine);
                                        self.synth_designer.new_sound(engine);
                        }
                        ui.add_space(4.0);
                        let shown = if self.synth_designer.sound_name.is_empty() { "(sound)".to_string() } else { self.synth_designer.sound_name.clone() };
                        egui::ComboBox::from_id_salt("top_sound_picker_clean")
                            .selected_text(shown)
                            .width(150.0)
                            .show_ui(ui, |ui| {
                                if sounds.is_empty() {
                                    ui.label(egui::RichText::new("(no saved sounds)").color(DIM()));
                                }
                                for s in &sounds {
                                    if ui.selectable_label(self.synth_designer.sound_name == *s, s).clicked() {
                                        self.synth_designer.save_if_changed(engine);
                                                    self.synth_designer.load_sound_by_name(engine, s);
                                    }
                                }
                            });
                        ui.add_space(8.0);
                        ui.label(egui::RichText::new("Sound").color(DIM()));
                        return;
                    }
                    if modeler_active {
                        let models = self.modeler.list_model_names(engine);
                        if style::tip(ui.button("Save"), "Save current model to assets/<name>.obj").clicked() {
                            self.modeler.save_current_model(engine);
                        }
                        ui.add_space(4.0);
                        if style::tip(ui.button("+"), "Start a new blank cube model").clicked() {
                            self.modeler.save_if_changed(engine);
                                        self.modeler.new_model();
                        }
                        ui.add_space(4.0);
                        let shown = if self.modeler.name.is_empty() { "(model)".to_string() } else { self.modeler.name.clone() };
                        egui::ComboBox::from_id_salt("top_model_picker_clean")
                            .selected_text(shown)
                            .width(150.0)
                            .show_ui(ui, |ui| {
                                if models.is_empty() {
                                    ui.label(egui::RichText::new("(no saved models)").color(DIM()));
                                }
                                for m in &models {
                                    if ui.selectable_label(self.modeler.name == *m, m).clicked() {
                                        self.modeler.save_if_changed(engine);
                                                    self.modeler.load_model_by_name(engine, m);
                                    }
                                }
                            });
                        ui.add_space(8.0);
                        ui.label(egui::RichText::new("Model").color(DIM()));
                        return;
                    }
                    let cur = engine.shared.borrow().world.env.look.preset.clone();
                    let shown = crate::world::LOOK_PRESETS.iter().find(|p| p.0 == cur).map(|p| p.1).unwrap_or("Custom");
                    let mut cb = egui::ComboBox::from_id_salt("top_look").selected_text(shown).width(130.0);
                    if pico() {
                        cb = cb.icon(style::combo_icon);
                    }
                    let r = cb.show_ui(ui, |ui| {
                        for (i, (id, name, about)) in crate::world::LOOK_PRESETS.iter().enumerate() {
                            if style::tip(ui.selectable_label(cur == *id, *name), about).clicked() {
                                run = Some(Action::Pick(Choice::RenderLook, i as u8));
                            }
                        }
                    });
                    style::tip(r.response, "Game look: a preset for how the 3D scene is drawn. Fine-tune it in the inspector (click empty space) under Advanced");
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new("Look").color(DIM()));
                    ui.add_space(18.0);
                    let mut st = engine.shared.borrow_mut();
                    let mut px = st.world.fx.pixel;
                    let r = style::tip(
                        ui.add(egui::DragValue::new(&mut px).range(1.0..=12.0).speed(0.05).fixed_decimals(1)),
                        "Size of one game pixel. Drag, or click to type (Ctrl+[ and Ctrl+])",
                    );
                    style::drag_lock(&r);
                    if r.changed() {
                        st.world.fx.pixel = px;
                        engine.config.fx.pixel = px;
                        engine.scene_dirty = true;
                        self.touched = true;
                    }
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new("Pixel size").color(DIM()));
                });
            });
        if let Some(p) = screen_click {
            self.set_focus(ctx, engine, p);
        }
        if let Some(a) = run {
            self.run(a, ctx, engine);
        }
    }

    /// Tab strip (Scene + one tab per open script) and the active tab's content.
    pub(super) fn center(&mut self, ui: &mut egui::Ui, engine: &mut Engine) {
        let ctx = ui.ctx().clone();
        let pk = pico();
        let scr = Screen::of(self.focus);
        if pk {
            self.center_code = scr == Screen::Code;
            self.center_synth = scr == Screen::Synth;
            self.center_modeler = scr == Screen::Modeler;
        }
        // the retro look has no tab strip on the Scene screen and no Scene/Synth/Modeler tab on the Code screen
        if !pk || scr == Screen::Code {
            let strip_h = big(36.0, 38.0);
            let (strip, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), strip_h), egui::Sense::hover());
            ui.painter().rect_filled(strip, 0.0, PANEL());
            ui.painter().line_segment([strip.left_bottom(), strip.right_bottom()], egui::Stroke::new(1.0_f32, BORDER()));
            if self.code.tabs.is_empty() && !pk {
                self.center_code = false;
            }
            self.code.active = self.code.active.min(self.code.tabs.len().saturating_sub(1));

            // (label, dirty, kind: 0=Scene, 1=Synth, 3=Modeler, 2=Code)
            let mut entries: Vec<(String, bool, u8)> = vec![("Scene".into(), false, 0)];
            if !pk {
                entries.push(("Modeler".into(), false, 3));
                entries.push(("Synth".into(), false, 1));
            }
            let code_start = entries.len();
            for t in &self.code.tabs {
                let name = Path::new(&t.path).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                entries.push((name, t.dirty(), 2));
            }
            let font = ui_font();
            let mut x = strip.left();
            let mut switch: Option<u8> = None;
            let mut switch_code: Option<usize> = None;
            let mut close: Option<usize> = None;
            for (i, (label, dirty, kind)) in entries.iter().enumerate() {
                let is_scene = *kind == 0;
                let is_synth = *kind == 1;
                let is_modeler = *kind == 3;
                if pk && is_scene {
                    continue;
                }
                let galley = ui.painter().layout_no_wrap(label.clone(), font.clone(), TEXT());
                let lead = if is_scene { 18.0 } else { 0.0 };
                let w = galley.size().x + 32.0 + lead + if *kind == 2 { 18.0 } else { 0.0 };
                let rect = Rect::from_min_size(egui::pos2(x, strip.top()), egui::vec2(w, strip_h));
                x += w;
                let resp = ui.interact(rect, egui::Id::new(("center_tab", i)), egui::Sense::click());
                let active = match *kind {
                    0 => !self.center_code && !self.center_synth && !self.center_modeler,
                    1 => self.center_synth,
                    3 => self.center_modeler,
                    _ => self.center_code && self.code.active == i - code_start,
                };
                let p = ui.painter();
                let fill = if active {
                    BG()
                } else if resp.hovered() {
                    PANEL_HI()
                } else {
                    PANEL()
                };
                p.rect_filled(rect, 0.0, fill);
                if active {
                    p.rect_filled(Rect::from_min_size(rect.min, egui::vec2(w, 2.0)), 0.0, ACCENT());
                }
                p.line_segment([rect.right_top(), rect.right_bottom()], egui::Stroke::new(1.0_f32, BORDER()));
                let tx = rect.left() + 16.0 + lead;
                if is_scene {
                    let dot = match engine.state {
                        RunState::Editing => DIM(),
                        RunState::Playing => GREEN(),
                        RunState::Paused => YELLOW(),
                        RunState::Error => RED(),
                    };
                    p.rect_filled(Rect::from_center_size(egui::pos2(rect.left() + 20.0, rect.center().y), egui::vec2(7.0, 7.0)), 0.0, dot);
                }
                p.galley(egui::pos2(tx, rect.center().y - galley.size().y / 2.0), galley, if active { TEXT() } else { DIM() });
                if *kind == 2 {
                    let ci = i - code_start;
                    let cr = Rect::from_center_size(egui::pos2(rect.right() - 16.0, rect.center().y), egui::vec2(16.0, 16.0));
                    let close_resp = ui.interact(cr, egui::Id::new(("center_tab_close", i)), egui::Sense::click());
                    let p = ui.painter();
                    if close_resp.hovered() {
                        p.rect_filled(cr, 0.0, HOVER());
                    }
                    if close_resp.hovered() || resp.hovered() || (active && !*dirty) {
                        let s = 4.0;
                        let col = if close_resp.hovered() { TEXT() } else { DIM() };
                        p.line_segment([cr.center() - egui::vec2(s, s), cr.center() + egui::vec2(s, s)], egui::Stroke::new(1.5_f32, col));
                        p.line_segment([cr.center() + egui::vec2(-s, s), cr.center() + egui::vec2(s, -s)], egui::Stroke::new(1.5_f32, col));
                    } else if *dirty {
                        p.circle_filled(cr.center(), 4.0, TEXT());
                    }
                    if close_resp.clicked() || resp.middle_clicked() {
                        close = Some(ci);
                        continue;
                    }
                    style::tip(resp.clone(), &format!("{}  (middle-click or Ctrl+W closes it)", self.code.tabs[ci].path));
                } else if is_synth {
                    style::tip(resp.clone(), "Synth: chiptune sound designer");
                } else if is_modeler {
                    style::tip(resp.clone(), "Modeler: build and export 3D .obj models");
                } else {
                    style::tip(resp.clone(), "Scene: the 3D view (Ctrl+1)");
                }
                if resp.clicked() {
                    if *kind == 2 {
                        switch_code = Some(i - code_start);
                    } else {
                        switch = Some(*kind);
                    }
                }
            }
            if let Some(i) = close {
                self.code.active = i;
                self.code.close_active();
                if self.code.tabs.is_empty() && !pk {
                    self.center_code = false;
                    self.focus = Panel::Viewport;
                }
            }
            if let Some(ci) = switch_code {
                self.center_synth = false;
                self.center_modeler = false;
                self.center_code = true;
                self.code.active = ci;
                self.set_focus(&ctx, engine, Panel::Code);
            } else if let Some(kind) = switch {
                if kind == 1 {
                    self.center_code = false;
                    self.center_modeler = false;
                    self.center_synth = true;
                    self.set_focus(&ctx, engine, Panel::Synth);
                } else if kind == 3 {
                    self.center_code = false;
                    self.center_synth = false;
                    self.center_modeler = true;
                    self.set_focus(&ctx, engine, Panel::Modeler);
                } else {
                    self.center_code = false;
                    self.center_synth = false;
                    self.center_modeler = false;
                    self.set_focus(&ctx, engine, Panel::Viewport);
                }
            }
        }

        let content = ui.available_rect_before_wrap();
        let pressed = ctx.input(|i| i.pointer.primary_pressed() || i.pointer.secondary_pressed());
        let clicked_here = pressed && ctx.input(|i| i.pointer.interact_pos()).is_some_and(|p| content.contains(p));
        if self.center_modeler && !pk {
            self.viewport = None;
            if clicked_here {
                self.focus = Panel::Modeler;
                self.game_focus = false;
            }
            let mut add_path = None;
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(content), |ui| {
                ui.set_clip_rect(content);
                egui::Frame::new().fill(BG()).inner_margin(egui::Margin::same(10)).show(ui, |ui| {
                    add_path = self.modeler.show_contents(ui, engine);
                });
            });
            if let Some(p) = add_path {
                self.add_object(engine, &p);
                self.toast(format!("added {p}"), GREEN());
            }
            return;
        }
        if self.center_synth && !pk {
            self.viewport = None;
            if clicked_here {
                self.focus = Panel::Synth;
                self.game_focus = false;
            }
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(content), |ui| {
                ui.set_clip_rect(content);
                egui::Frame::new().fill(BG()).inner_margin(egui::Margin::same(14)).show(ui, |ui| {
                    self.synth_designer.show_contents(ui, engine);
                });
            });
            return;
        }
        if pk && scr == Screen::Code && self.code.tabs.is_empty() {
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(content), |ui| {
                ui.add_space(60.0);
                ui.vertical_centered(|ui| {
                    ui.label(egui::RichText::new("No script open").color(DIM()));
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new("Pick a .lua file on the left, or make one with File > New script").color(DIM()));
                });
            });
            return;
        }
        if self.center_code && !self.code.tabs.is_empty() {
            self.viewport = None;
            if clicked_here {
                self.focus = Panel::Code;
                self.game_focus = false;
            }
            let has = ui
                .allocate_new_ui(egui::UiBuilder::new().max_rect(content), |ui| {
                    ui.set_clip_rect(content);
                    let err = engine.error.clone();
                    self.code.show(ui, &engine.root, err.as_ref())
                })
                .inner;
            if has {
                self.focus = Panel::Code;
            }
            return;
        }
        if self.detached {
            self.viewport = None;
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(content), |ui| {
                ui.centered_and_justified(|ui| {
                    ui.label(egui::RichText::new("The game is running in its own window").color(DIM()));
                });
            });
            return;
        }
        self.viewport = Some(content);
        if clicked_here {
            self.focus = Panel::Viewport;
        }
        let typing = style::typing(&ctx);
        let mut touched = false;
        let focused = self.focus == Panel::Viewport;
        let tex = self.game_tex;
        let mut sel = self.selected;
        let mut gf = self.game_focus;
        self.view.show(ui, content, scene_view::ViewInput { engine, selected: &mut sel, focused, typing, game_focus: &mut gf, tex, touched: &mut touched, poly_counter: self.prefs.show_poly_counter });
        self.selected = sel;
        self.game_focus = gf;
        if gf {
            self.focus = Panel::Viewport;
        }
        self.touched |= touched;
        if engine.state == RunState::Editing {
            if let Some(a) = self.toolbar(ui, content) {
                self.run(a, &ctx, engine);
            }
        }
    }

    /// Row of pixel-art buttons over the scene: add objects, frame, delete.
    pub(super) fn toolbar(&mut self, ui: &mut egui::Ui, area: Rect) -> Option<Action> {
        use Action::*;
        let items: [(Option<Action>, &[&str], &str); 16] = [
            (Some(AddCube), &TB_CUBE, "Add a cube (Shift+1)"),
            (Some(AddSphere), &TB_SPHERE, "Add a sphere (Shift+2)"),
            (Some(AddPlane), &TB_PLANE, "Add a flat plane (Shift+3)"),
            (Some(AddCylinder), &TB_CYLINDER, "Add a cylinder (Shift+4)"),
            (Some(AddCone), &TB_CONE, "Add a cone (Shift+5)"),
            (Some(AddCapsule), &TB_CAPSULE, "Add a capsule (Shift+6)"),
            (Some(AddRamp), &TB_RAMP, "Add a ramp (Shift+7)"),
            (Some(AddLight), &TB_LIGHT, "Add a point light (Shift+8)"),
            (Some(AddCamera), &TB_CAMERA, "Add a camera (Shift+C)"),
            (Some(AddEmpty), &TB_EMPTY, "Add an empty object, handy as a parent or marker (Shift+9)"),
            (Some(AddTrigger), &TB_TRIGGER, "Add an invisible trigger zone that notices what walks into it (Shift+0)"),
            (Some(AddModel), &TB_MODEL, "Add a model from your project files (Shift+M)"),
            (None, &[], ""),
            (Some(FocusSelected), &TB_FRAME, "Move the camera to the selected object (F)"),
            (Some(Duplicate), &TB_DUP, "Duplicate the selected object (Ctrl+D)"),
            (Some(Delete), &TB_DELETE, "Delete the selected object (Delete)"),
        ];
        let b = big(28.0, 36.0);
        let gap = 2.0;
        let sep = 10.0;
        let w: f32 = items.iter().map(|(a, _, _)| if a.is_some() { b + gap } else { sep }).sum::<f32>() + 6.0;
        let bar = Rect::from_min_size(area.min + egui::vec2(10.0, 10.0), egui::vec2(w, b + 6.0));
        if bar.right() > area.right() - 10.0 || bar.bottom() > area.bottom() - 10.0 {
            return None; // scene view too small
        }
        let p = ui.painter().clone();
        if pico() {
            p.rect_filled(bar.translate(egui::vec2(3.0, 3.0)), 0.0, Color32::from_black_alpha(160));
        }
        p.rect_filled(bar, 0.0, PANEL());
        p.rect_stroke(bar, 0.0, egui::Stroke::new(big(1.0, 2.0), STROKE()), egui::StrokeKind::Inside);
        let mut x = bar.left() + 3.0;
        let mut out = None;
        let has_sel = self.selected.is_some();
        for (i, (a, icon, tip)) in items.iter().enumerate() {
            let Some(a) = a else {
                p.line_segment([egui::pos2(x + sep / 2.0, bar.top() + 6.0), egui::pos2(x + sep / 2.0, bar.bottom() - 6.0)], egui::Stroke::new(big(1.0, 2.0), BORDER()));
                x += sep;
                continue;
            };
            let r = Rect::from_min_size(egui::pos2(x, bar.top() + 3.0), egui::vec2(b, b));
            x += b + gap;
            let enabled = !matches!(a, FocusSelected | Duplicate | Delete) || has_sel;
            let sense = if enabled { egui::Sense::click() } else { egui::Sense::hover() };
            let resp = style::tip(ui.interact(r, egui::Id::new(("toolbar", i)), sense), tip);
            let col = if !enabled {
                BORDER()
            } else if resp.hovered() {
                p.rect_filled(r, 0.0, HOVER());
                ON_HOVER()
            } else {
                SOFT()
            };
            style::pixel_icon(&p, r.center(), icon, big(2.0, 3.0), col);
            if resp.clicked() {
                out = Some(*a);
            }
        }
        out
    }

    pub(super) fn docked(&mut self, ctx: &egui::Context, engine: &mut Engine) {
        let pressed = ctx.input(|i| i.pointer.primary_pressed() || i.pointer.secondary_pressed());
        let ppos = ctx.input(|i| i.pointer.interact_pos());
        let clicked_in = |rect: Rect, p: Panel, me: &mut Self| {
            if pressed && ppos.is_some_and(|pp| rect.contains(pp)) {
                me.focus = p;
                me.game_focus = false;
            }
        };
        let side = egui::Frame::new().fill(PANEL()).inner_margin(egui::Margin { left: 6, right: 6, top: 0, bottom: 6 });

        let left = style::pinned_panel(ctx, "left", egui::SidePanel::left("left").resizable(true).default_width(270.0).width_range(180.0..=520.0).frame(side), |ui| {
            let h = ui.available_height();
            let top = ui.allocate_ui(egui::vec2(ui.available_width(), h * 0.58), |ui| {
                ui.set_min_height(h * 0.58);
                self.hierarchy_ui(ui, engine);
            });
            let r1 = top.response.rect;
            let (sep, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
            ui.painter().rect_filled(sep, 0.0, BORDER());
            let bottom = ui.allocate_ui(egui::vec2(ui.available_width(), ui.available_height()), |ui| {
                ui.set_min_height(ui.available_height());
                self.assets_ui(ctx, ui, engine);
            });
            (r1, bottom.response.rect)
        });
        clicked_in(left.inner.0, Panel::Hierarchy, self);
        clicked_in(left.inner.1, Panel::Assets, self);

        let right = style::pinned_panel(ctx, "right", egui::SidePanel::right("right").resizable(true).default_width(330.0).width_range(240.0..=600.0).frame(side), |ui| {
            self.inspector_ui(ui, engine);
        });
        clicked_in(right.response.rect, Panel::Inspector, self);

        let bottom = egui::TopBottomPanel::bottom("console").resizable(true).default_height(170.0).height_range(70.0..=520.0).frame(side).show(ctx, |ui| {
            self.console_ui(ui, engine);
        });
        clicked_in(bottom.response.rect, Panel::Console, self);

        egui::CentralPanel::default().frame(egui::Frame::new().fill(BG())).show(ctx, |ui| {
            self.center(ui, engine);
        });
    }

    /// Retro look: one screen at a time (Scene, Code or Console), picked with the icons in the top bar.
    pub(super) fn pico_screens(&mut self, ctx: &egui::Context, engine: &mut Engine) {
        let pressed = ctx.input(|i| i.pointer.primary_pressed() || i.pointer.secondary_pressed());
        let ppos = ctx.input(|i| i.pointer.interact_pos());
        let clicked = |rect: Rect| pressed && ppos.is_some_and(|pp| rect.contains(pp));
        let side = egui::Frame::new().fill(PANEL()).inner_margin(egui::Margin { left: 8, right: 8, top: 2, bottom: 8 });
        match Screen::of(self.focus) {
            Screen::Scene => {
                let left = style::pinned_panel(ctx, "p8_objects", egui::SidePanel::left("p8_objects").resizable(true).default_width(300.0).width_range(200.0..=560.0).frame(side), |ui| {
                    self.hierarchy_ui(ui, engine);
                });
                if clicked(left.response.rect) {
                    self.focus = Panel::Hierarchy;
                    self.game_focus = false;
                }
                let right = style::pinned_panel(ctx, "p8_inspector", egui::SidePanel::right("p8_inspector").resizable(true).default_width(440.0).width_range(300.0..=700.0).frame(side), |ui| {
                    self.inspector_ui(ui, engine);
                });
                if clicked(right.response.rect) {
                    self.focus = Panel::Inspector;
                    self.game_focus = false;
                }
            }
            Screen::Code => {
                if self.show_files {
                    let left = style::pinned_panel(ctx, "p8_files", egui::SidePanel::left("p8_files").resizable(true).default_width(300.0).width_range(200.0..=560.0).frame(side), |ui| {
                        self.assets_ui(ctx, ui, engine);
                    });
                    if clicked(left.response.rect) {
                        self.focus = Panel::Assets;
                        self.game_focus = false;
                    }
                }
            }
            Screen::Modeler => {
                let mut add_path = None;
                let px = engine.shared.borrow().world.fx.pixel.max(1.0);
                let left = style::pinned_panel(ctx, "p8_mod_left", egui::SidePanel::left("p8_mod_left").resizable(true).default_width(300.0).width_range(220.0..=500.0).frame(side), |ui| {
                    add_path = self.modeler.left_panel(ui, engine);
                });
                if clicked(left.response.rect) {
                    self.focus = Panel::Modeler;
                    self.game_focus = false;
                }
                if !self.modeler.tools_left {
                    let right = style::pinned_panel(ctx, "p8_mod_right", egui::SidePanel::right("p8_mod_right").resizable(true).default_width(400.0).width_range(240.0..=540.0).frame(side), |ui| {
                        self.modeler.right_panel(ui);
                    });
                    if clicked(right.response.rect) {
                        self.focus = Panel::Modeler;
                        self.game_focus = false;
                    }
                }
                egui::CentralPanel::default().frame(egui::Frame::new().fill(BG())).show(ctx, |ui| {
                    self.modeler.viewport_panel(ui, px);
                });
                if let Some(p) = add_path {
                    self.add_object(engine, &p);
                    self.toast(format!("added {p}"), GREEN());
                }
                self.viewport = None;
                return;
            }
            Screen::Synth => {
                let left = style::pinned_panel(ctx, "p8_synth_left", egui::SidePanel::left("p8_synth_left").resizable(true).default_width(320.0).width_range(240.0..=500.0).frame(side), |ui| {
                    self.synth_designer.left_panel(ui, engine);
                });
                if clicked(left.response.rect) {
                    self.focus = Panel::Synth;
                    self.game_focus = false;
                }
                egui::CentralPanel::default().frame(egui::Frame::new().fill(BG()).inner_margin(egui::Margin::same(12))).show(ctx, |ui| {
                    self.synth_designer.main_panel(ui, engine);
                });
                self.viewport = None;
                return;
            }
            Screen::Console => {
                egui::CentralPanel::default().frame(side.fill(BG())).show(ctx, |ui| {
                    self.console_ui(ui, engine);
                });
                self.viewport = None;
                return;
            }
        }
        egui::CentralPanel::default().frame(egui::Frame::new().fill(BG())).show(ctx, |ui| {
            self.center(ui, engine);
        });
    }

    pub(super) fn overlay(&mut self, ctx: &egui::Context, engine: &mut Engine) {
        let central = egui::CentralPanel::default().frame(egui::Frame::new().fill(BG())).show(ctx, |ui| {
            self.center(ui, engine);
        });
        if self.center_code {
            return;
        }
        let frame = egui::Frame::new().fill(PANEL()).stroke(egui::Stroke::new(1.0_f32, BORDER())).inner_margin(egui::Margin::same(6));
        let area = central.response.rect.shrink(8.0);
        let top = area.top() + 40.0;
        egui::Window::new("Hierarchy").frame(frame).default_pos([area.left() + 4.0, top]).default_size([260.0, 340.0]).title_bar(false).constrain_to(area).show(ctx, |ui| {
            self.hierarchy_ui(ui, engine);
        });
        egui::Window::new("Inspector").frame(frame).default_pos([area.right() - 330.0, top]).default_size([320.0, 500.0]).title_bar(false).constrain_to(area).show(ctx, |ui| {
            self.inspector_ui(ui, engine);
        });
        egui::Window::new("Console").frame(frame).default_pos([area.left() + 4.0, area.bottom() - 180.0]).default_size([560.0, 170.0]).title_bar(false).constrain_to(area).show(ctx, |ui| {
            self.console_ui(ui, engine);
        });
        if self.focus == Panel::Assets {
            egui::Window::new("Assets").frame(frame).default_pos([area.left() + 4.0, top + 360.0]).default_size([260.0, 260.0]).title_bar(false).constrain_to(area).show(ctx, |ui| {
                self.assets_ui(ctx, ui, engine);
            });
        }
    }
}
