//! Console, status bar and profiler window.

use super::*;

impl Editor {
    pub(in crate::editor) fn console_ui(&mut self, ui: &mut egui::Ui, engine: &mut Engine) {
        let ctx = ui.ctx().clone();
        let focused = self.focus == Panel::Console && !self.game_focus;
        style::panel_header(ui, "Console", focused);
        let input_h = ui.spacing().interact_size.y + ui.spacing().item_spacing.y * 2.0 + 6.0;
        let lines: Vec<(Level, String)> = engine.shared.borrow().console.lines.iter().map(|l| (l.level, l.text.clone())).collect();
        let mut goto: Option<(String, usize)> = None;
        let avail = (ui.available_height() - input_h - 4.0).max(20.0);
        if lines.is_empty() {
            ui.add_space(8.0);
            ui.add(egui::Label::new(RichText::new("Nothing here yet. print() in your Lua code writes here, and errors show up here too.\nWhile the game runs you can type Lua below, e.g. player:pos(0, 5, 0).").color(DIM())).wrap());
        }
        egui::ScrollArea::vertical().id_salt("console_scroll").max_height(avail).auto_shrink([false, false]).stick_to_bottom(true).show_rows(
            ui,
            big(19.0, 21.0),
            lines.len(),
            |ui, range| {
                for i in range {
                    let (lvl, text) = &lines[i];
                    let col = match lvl {
                        Level::Info => TEXT(),
                        Level::Warn => YELLOW(),
                        Level::Error => RED(),
                    };
                    let first = text.lines().next().unwrap_or("");
                    let loc = (*lvl != Level::Info).then(|| crate::script::error_location(text)).flatten();
                    let r = ui.add(egui::Label::new(RichText::new(first).monospace().size(sz(13.0)).color(col)).sense(Sense::click()).truncate());
                    if let Some(l) = loc {
                        if r.clicked() {
                            goto = Some(l);
                        }
                        r.on_hover_text(format!("{text}\n\nclick to open {}", "the file at that line"));
                    } else if text.contains('\n') {
                        r.on_hover_text(text);
                    }
                }
            },
        );
        ui.horizontal(|ui| {
            ui.label(RichText::new(">").color(ACCENT()).monospace());
            let id = Id::new("console_input");
            let r = ui.add(
                egui::TextEdit::singleline(&mut self.console_input)
                    .id(id)
                    .font(mono_font(13.0))
                    .desired_width(ui.available_width() - big(70.0, 110.0))
                    .hint_text(egui::RichText::new(if engine.is_running() { "Run Lua in the game, e.g. player:pos(0, 5, 0)" } else { "Lua commands run while the game is playing" }).color(DIM())),
            );
            if std::mem::take(&mut self.console_focus_req) {
                r.request_focus();
            }
            if r.has_focus() {
                self.focus = Panel::Console;
                if !self.history.is_empty() {
                    let up = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::ArrowUp));
                    let down = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::ArrowDown));
                    if up {
                        let p = self.hist_pos.map(|p| p.saturating_sub(1)).unwrap_or(self.history.len() - 1);
                        self.hist_pos = Some(p);
                        self.console_input = self.history[p].clone();
                    }
                    if down {
                        match self.hist_pos {
                            Some(p) if p + 1 < self.history.len() => {
                                self.hist_pos = Some(p + 1);
                                self.console_input = self.history[p + 1].clone();
                            }
                            _ => {
                                self.hist_pos = None;
                                self.console_input.clear();
                            }
                        }
                    }
                }
            }
            if r.lost_focus() && ctx.input(|i| i.key_pressed(Key::Enter)) {
                let code = std::mem::take(&mut self.console_input);
                if !code.trim().is_empty() {
                    engine.shared.borrow_mut().console.info(format!("> {code}"));
                    // bare expressions get printed
                    let wrapped = if !code.contains('=') && !code.trim_start().starts_with("local") && !code.contains("print") {
                        format!("print({code})")
                    } else {
                        code.clone()
                    };
                    engine.eval(&wrapped);
                    self.history.push(code);
                    self.hist_pos = None;
                }
                r.request_focus();
            }
            if ui.button("Clear").clicked() {
                engine.shared.borrow_mut().console.lines.clear();
            }
        });
        if let Some((f, l)) = goto {
            let f = f.trim_start_matches("./").to_string();
            self.open_file(&ctx, engine, &f);
            self.code.goto_line(&f, l);
        }
    }

    // ------------------------------------------------------------------ status / profiler

    pub(in crate::editor) fn status_bar(&mut self, ctx: &egui::Context, engine: &Engine, prof: &Profiler) {
        let pk = style::pico();
        let h = big(26.0, 30.0);
        egui::TopBottomPanel::bottom("status").exact_height(h).show_separator_line(!pk).frame(egui::Frame::new().fill(BAR())).show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let sc = scheme();
                let (txt, col) = match engine.state {
                    RunState::Editing => ("Editing", sc.st_edit),
                    RunState::Playing => ("Playing", sc.st_play),
                    RunState::Paused => ("Paused", sc.st_pause),
                    RunState::Error => (if pk { "Error" } else { "Script error" }, sc.st_err),
                };
                let g = ui.painter().layout_no_wrap(txt.into(), ui_font(13.5), TEXT());
                let (r, _) = ui.allocate_exact_size(egui::vec2(g.size().x + 24.0, h), Sense::hover());
                ui.painter().rect_filled(r, 0.0, col);
                ui.painter().galley(r.center() - g.size() / 2.0, g, TEXT());
                ui.add_space(12.0);
                let fg = if pk { BAR_TEXT() } else { BAR_DIM() };
                let dim = BAR_DIM();
                // right side first so the message in the middle can use what is left
                let st = engine.shared.borrow();
                let mut right = vec![format!("{:.0} fps", prof.fps), format!("{} objects", st.world.count())];
                if self.center_code && !self.code.tabs.is_empty() {
                    let (l, c) = self.code.line_col;
                    right.push(if pk { format!("line {l}:{c}") } else { format!("Ln {l}, Col {c}") });
                }
                let right_w: f32 = right.iter().map(|t| ui.painter().layout_no_wrap(t.clone(), ui_font(13.0), dim).size().x + 18.0).sum::<f32>() + 8.0;
                let mid_w = (ui.available_width() - right_w).max(40.0);
                let (mid, _) = ui.allocate_exact_size(egui::vec2(mid_w, h), Sense::hover());
                let dirty = engine.scene_dirty || self.code.any_dirty();
                // retro look: the newest console message, like PICO-8's status line
                let help = style::help_text();
                let (msg, mcol) = if pk && !help.is_empty() {
                    (help, fg)
                } else if pk {
                    match st.console.lines.last() {
                        Some(l) if l.level == Level::Error => (format!("error: {}", l.text.lines().next().unwrap_or("")), fg),
                        Some(l) => (l.text.lines().next().unwrap_or("").to_string(), fg),
                        None => (engine.config.name.clone(), fg),
                    }
                } else {
                    (format!("{}{}", engine.config.name, if dirty { "  (unsaved changes)" } else { "" }), fg)
                };
                let msg = if pk && dirty && style::help_text().is_empty() { format!("* {msg}") } else { msg };
                let font = ui_font(13.5);
                let mut g = ui.painter().layout_no_wrap(msg.clone(), font.clone(), mcol);
                if g.size().x > mid.width() {
                    let keep = ((msg.chars().count() as f32) * mid.width() / g.size().x) as usize;
                    let short: String = msg.chars().take(keep.saturating_sub(3)).collect();
                    g = ui.painter().layout_no_wrap(format!("{short}..."), font, mcol);
                }
                ui.painter().with_clip_rect(mid).galley(egui::pos2(mid.left(), mid.center().y - g.size().y / 2.0), g, mcol);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 18.0;
                    ui.add_space(4.0);
                    for t in right {
                        ui.label(RichText::new(t).color(dim).size(sz(13.0)));
                    }
                });
            });
        });
    }

    pub(in crate::editor) fn profiler_window(&mut self, ctx: &egui::Context, engine: &Engine, prof: &Profiler) {
        let mut open = true;
        style::animated_window(
            ctx,
            egui::Id::new("gs_profiler"),
            "PROFILER   Ctrl+F",
            &mut open,
            Some([60.0, 80.0]),
            Some([420.0, 300.0]),
            true,
            |ui| {
            let last = prof.samples.back().copied().unwrap_or_default();
            let avg = |f: fn(&crate::editor::Sample) -> f32| prof.samples.iter().map(f).sum::<f32>() / prof.samples.len().max(1) as f32;
            let st = engine.shared.borrow();
            egui::Grid::new("prof_grid").num_columns(4).spacing([14.0, 2.0]).show(ui, |ui| {
                let row = |ui: &mut egui::Ui, n: &str, v: f32, a: f32, c: Color32| {
                    ui.label(RichText::new(n).color(c).monospace());
                    ui.label(RichText::new(format!("{v:6.2} ms")).monospace());
                    ui.label(RichText::new(format!("avg {a:6.2}")).monospace().color(DIM()));
                    ui.end_row();
                };
                row(ui, "frame", last.frame_ms, avg(|s| s.frame_ms), TEXT());
                row(ui, "cpu", last.cpu_ms, avg(|s| s.cpu_ms), ACCENT());
                row(ui, "lua", last.script_ms, avg(|s| s.script_ms), C_LUA);
                row(ui, "physics", last.physics_ms, avg(|s| s.physics_ms), GREEN());
                row(ui, "render", last.render_ms, avg(|s| s.render_ms), CYAN());
                row(ui, "editor ui", last.ui_ms, avg(|s| s.ui_ms), YELLOW());
            });
            ui.label(
                RichText::new(format!(
                    "{:.0} fps   {} objects   {} draws   {} instances   {}k tris   culled {}   game {}x{}   lua {} KB",
                    prof.fps,
                    st.world.count(),
                    st.stats.draw_calls,
                    st.stats.instances,
                    st.stats.triangles / 1000,
                    st.stats.culled,
                    st.stats.game_size[0],
                    st.stats.game_size[1],
                    engine.lua_memory() / 1024
                ))
                .monospace()
                .size(sz(11.0))
                .color(DIM()),
            );
            // stacked bar graph, one column per frame
            let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), ui.available_height().max(90.0)), Sense::hover());
            let p = ui.painter_at(rect);
            p.rect_filled(rect, 0.0, BG());
            let scale = rect.height() / 33.3;
            for (ms, label) in [(16.67, "60 fps"), (33.3, "30 fps")] {
                let y = rect.bottom() - ms * scale;
                p.line_segment([egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)], Stroke::new(1.0_f32, BORDER()));
                p.text(egui::pos2(rect.left() + 3.0, y + 1.0), Align2::LEFT_TOP, label, mono_font(9.5), DIM());
            }
            let n = prof.samples.len();
            let w = rect.width() / 300.0;
            for (i, s) in prof.samples.iter().enumerate() {
                let x = rect.right() - (n - i) as f32 * w;
                let mut y = rect.bottom();
                for (v, c) in [(s.script_ms, C_LUA), (s.physics_ms, GREEN()), (s.render_ms, CYAN()), (s.ui_ms, YELLOW())] {
                    let h = v * scale;
                    p.rect_filled(Rect::from_min_max(egui::pos2(x, y - h), egui::pos2(x + w.max(1.0), y)), 0.0, c);
                    y -= h;
                }
                let fy = rect.bottom() - s.frame_ms * scale;
                p.rect_filled(Rect::from_min_size(egui::pos2(x, fy), egui::vec2(w.max(1.0), 1.5)), 0.0, Color32::from_gray(150));
            }
        });
        if !open {
            self.show_profiler = false;
        }
    }

    // ------------------------------------------------------------------ help + prefs windows
}
