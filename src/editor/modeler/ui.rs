//! Side panels, floating toolbar and tool controls.

use super::*;

impl Modeler {
    /// Left sidebar panel: Add Primitive, Parts hierarchy, and File / OBJ controls.
    /// Returns `Some("assets/<name>.obj")` when the user clicks "Add to Scene".
    pub fn left_panel(&mut self, ui: &mut egui::Ui, engine: &mut Engine) -> Option<String> {
        let mut add_to_scene: Option<String> = None;
        if self.tools_left {
            let tools = new_tag("Tools");
            if let Some(i) = panel_tabs(ui, &["Model", &tools], usize::from(self.left_tools_tab)) {
                self.left_tools_tab = i == 1;
            }
            if self.left_tools_tab {
                self.tools_body(ui);
                return None;
            }
        } else {
            panel_header(ui, "Model", true);
        }
        if self.paint.root != engine.root {
            self.paint.root = engine.root.clone();
        }
        if self.mode == EditMode::Paint {
            self.paint.refresh_textures();
        }

        egui::ScrollArea::vertical().id_salt("modeler_left_scroll").show(ui, |ui| {
            // Parts section (connected components, like Hierarchy).
            section(ui, "Parts", true, |ui| {
                let comps = self.mesh.list_components();
                let active_part: HashSet<usize> = self
                    .sel_face
                    .filter(|&fi| fi < self.mesh.faces.len())
                    .map(|fi| self.mesh.connected_faces(fi).into_iter().collect())
                    .unwrap_or_default();

                if comps.is_empty() {
                    ui.label(egui::RichText::new("(empty mesh)").font(ui_font()).color(DIM()));
                } else {
                    for (idx, (seed_face, face_count)) in comps.iter().enumerate() {
                        let selected = active_part.contains(seed_face);
                        let label = format!("Part {} ({} faces)", idx + 1, face_count);
                        let fill = if selected { ACCENT_DIM() } else { Color32::TRANSPARENT };
                        let fg = if selected { ACCENT() } else { TEXT() };
                        let resp = ui.add_sized(
                            Vec2::new(ui.available_width(), 26.0),
                            egui::Button::new(egui::RichText::new(label).font(ui_font()).color(fg))
                                .fill(fill)
                                .stroke(if selected {
                                    Stroke::new(1.0_f32, ACCENT())
                                } else {
                                    Stroke::NONE
                                }),
                        );
                        if tip(resp, "Select this connected part").clicked() {
                            self.sel_all = false;
                            self.sel_faces.clear();
                            self.sel_faces.insert(*seed_face);
                            self.sel_face = Some(*seed_face);
                            self.mode = EditMode::Object;
                            self.gizmo_drag = None;
                            self.status = format!("selected part {} ({} faces)", idx + 1, face_count);
                        }
                    }
                }
            });

            // File / OBJ section.
            section(ui, "File / OBJ", true, |ui| {
                let existing_objs = self.list_project_objs(engine);
                if self.selected_obj.is_empty() {
                    if let Some(first) = existing_objs.first() {
                        self.selected_obj = first.clone();
                    }
                }

                ui.label(egui::RichText::new("Load OBJ").font(ui_font()).color(DIM()));
                let combo_label = if self.selected_obj.is_empty() {
                    "(none)".to_string()
                } else {
                    self.selected_obj.clone()
                };
                egui::ComboBox::from_id_salt("modeler_obj_picker")
                    .selected_text(combo_label)
                    .width((ui.available_width() - 4.0).max(80.0))
                    .show_ui(ui, |ui| {
                        for f in &existing_objs {
                            ui.selectable_value(&mut self.selected_obj, f.clone(), f);
                        }
                    });
                ui.add_space(2.0);
                let can_load = !self.selected_obj.is_empty();
                let load_btn = egui::Button::new(
                    egui::RichText::new("Load OBJ")
                        .font(ui_font())
                        .color(if can_load { TEXT() } else { DIM() }),
                )
                .fill(PANEL_HI())
                .min_size(Vec2::new(ui.available_width(), 26.0));
                if tip(ui.add_enabled(can_load, load_btn), "Load selected assets/*.obj into editor").clicked() {
                    let target_file = self.selected_obj.clone();
                    self.load_obj(engine, &target_file);
                }

                ui.add_space(6.0);
                ui.label(egui::RichText::new("Name").font(ui_font()).color(DIM()));
                ui.add(
                    egui::TextEdit::singleline(&mut self.name)
                        .desired_width(ui.available_width())
                        .font(mono_font()),
                );
                ui.add_space(4.0);

                let full_w = ui.available_width().max(80.0);
                let save_btn = egui::Button::new(
                    egui::RichText::new("Save OBJ").font(ui_font()).color(TEXT()),
                )
                .fill(PANEL_HI())
                .min_size(Vec2::new(full_w, 26.0));
                if tip(ui.add(save_btn), "Export mesh to assets/<name>.obj").clicked() {
                    self.save_obj(engine);
                }
                ui.add_space(3.0);

                let add_btn = egui::Button::new(
                    egui::RichText::new("Add to Scene").font(ui_font()).color(BG()),
                )
                .fill(ACCENT())
                .min_size(Vec2::new(full_w, 26.0));
                if tip(ui.add(add_btn), "Save OBJ and insert it into the scene").clicked() {
                    if let Some(rel) = self.save_obj(engine) {
                        add_to_scene = Some(rel);
                    }
                }
            });

            ui.add_space(6.0);
            ui.label(egui::RichText::new(&self.status).font(ui_font()).color(DIM()));
        });

        add_to_scene
    }

    /// Center edge-to-edge 3D viewport with compact floating toolbar at top-left.
    pub fn viewport_panel(&mut self, ui: &mut egui::Ui, pixel_size: f32) {
        self.handle_hotkeys(ui);
        let avail = ui.available_size();
        let size = Vec2::new(avail.x.max(120.0), avail.y.max(120.0));
        let (vp_rect, vp_resp) = ui.allocate_exact_size(size, Sense::click_and_drag());

        self.draw_viewport(ui, vp_rect, pixel_size);
        let (over_toolbar, tb_bottom) = self.draw_floating_toolbar(ui, vp_rect);

        // Viewport HUD stats placed below the toolbar (handles wrapping cleanly).
        let painter = ui.painter().with_clip_rect(vp_rect);
        let stats = format!(
            "V:{}  F:{}  T:{}",
            self.mesh.verts.len(),
            self.mesh.faces.len(),
            self.mesh.tri_count()
        );
        painter.text(
            Pos2::new(vp_rect.min.x + 10.0, tb_bottom + 6.0),
            Align2::LEFT_TOP,
            stats,
            mono_font(),
            TEXT(),
        );
        let bevel_hint = format!(
            "BEVEL {:.3} | Mouse distance: width | Shift fine | Ctrl snap | [ ] depth | LMB/Enter OK | RMB/Esc cancel",
            self.bevel_width
        );
        let hint = if self.bevel.is_some() {
            bevel_hint.as_str()
        } else if self.knife.is_some() {
            self.knife_hint().unwrap_or("")
        } else {
            match self.mode {
                EditMode::Sculpt => "LMB Sculpt | Shift Smooth | Ctrl Carve | [ / ] Radius | RMB Orbit | Ctrl+Z Undo",
                EditMode::Paint => self.paint_hint(),
                _ => "LMB Click/Box | Shift+Click Add | Alt+Click Loop | L Linked | Ctrl+B Bevel | K Knife | C Circle | E Extrude | I Inset | 1-5 Mode",
            }
        };
        let hint_col = with_alpha(TEXT(), 175);
        let text = Self::fit_hint(ui, hint, (vp_rect.width() - 16.0).max(80.0));
        let galley = ui.fonts(|f| f.layout_no_wrap(text, ui_font(), hint_col));
        let hint_pos = Pos2::new(vp_rect.min.x + 8.0, vp_rect.max.y - 6.0 - galley.size().y);
        painter.galley(hint_pos, galley, hint_col);

        if !over_toolbar {
            self.handle_viewport_input(ui, vp_rect, &vp_resp);
        }
    }

    pub(super) fn switch_mode_from_toolbar(&mut self, mode: EditMode) {
        self.cancel_knife();
        self.mode = mode;
        self.gizmo_drag = None;
        self.select_drag = None;
        self.sculpt_stroke = None;
        self.paint.cancel_stroke();
    }

    /// Compact floating toolbar at top-left of the 3D viewport (matching Scene view's floating bar).
    /// Adapts to the available width: short labels, dropdowns for modes and views, and the display
    /// toggles folded into the View dropdown when the viewport is very narrow.
    /// Returns `(pointer_over_toolbar, toolbar_bottom_y)`.
    pub(super) fn draw_floating_toolbar(&mut self, ui: &mut egui::Ui, vp_rect: Rect) -> (bool, f32) {
        let bar_rect = Rect::from_min_max(
            vp_rect.min + Vec2::new(8.0, 8.0),
            Pos2::new((vp_rect.max.x - 8.0).max(vp_rect.min.x + 40.0), (vp_rect.max.y - 8.0).max(vp_rect.min.y + 40.0)),
        );
        let mut over = false;
        let mut tb_bottom = bar_rect.min.y;
        let child_resp = ui.allocate_new_ui(egui::UiBuilder::new().max_rect(bar_rect), |ui| {
            ui.set_clip_rect(bar_rect);
            let frame_resp = egui::Frame::new()
                .fill(with_alpha(PANEL(), 225))
                .stroke(Stroke::new(1.0_f32, BORDER()))
                .corner_radius(CornerRadius::ZERO)
                .inner_margin(egui::Margin::symmetric(4, 3))
                .show(ui, |ui| {
                    let inner_w = ui.available_width();
                    let wide = inner_w >= 880.0;
                    let tiny = inner_w < 330.0;
                    ui.horizontal_wrapped(|ui| {
                        {
                            let sp = ui.spacing_mut();
                            sp.item_spacing = Vec2::new(2.0, 3.0);
                            sp.icon_width = 10.0;
                            sp.button_padding = Vec2::new(4.0, 2.0);
                            sp.interact_size = Vec2::new(0.0, 22.0);
                            sp.combo_width = 0.0;
                        }
                        let tb_btn = |ui: &mut egui::Ui, label: &str, active: bool, help: &str| -> bool {
                            let b = egui::Button::new(
                                egui::RichText::new(label)
                                    .font(ui_font())
                                    .color(if active { BG() } else { TEXT() }),
                            )
                            .fill(if active { ACCENT() } else { PANEL_HI() });
                            tip(ui.add(b), help).clicked()
                        };
                        let modes = [
                            (EditMode::Face, "Face", "Face (1): select and edit faces"),
                            (EditMode::Vertex, "Vert", "Vertex (2): select and move vertices"),
                            (EditMode::Object, "Part", "Part (3): select and transform connected parts"),
                            (EditMode::Sculpt, "Sculpt", "Sculpt (4): sculpt the mesh with brush tools"),
                            (EditMode::Paint, "Paint", "Paint (5): paint face colors and textures (brush, fill, eyedropper)"),
                        ];
                        let mut new_mode: Option<EditMode> = None;
                        if wide {
                            for (mode, label, help) in modes {
                                if tb_btn(ui, label, self.mode == mode, help) {
                                    new_mode = Some(mode);
                                }
                            }
                        } else {
                            let cur = modes.iter().find(|m| m.0 == self.mode).map(|m| m.1).unwrap_or("Face");
                            let resp = egui::ComboBox::from_id_salt("modeler_mode_combo")
                                .selected_text(egui::RichText::new(cur).font(ui_font()))
                                .width(52.0)
                                .show_ui(ui, |ui| {
                                    for (i, (mode, label, help)) in modes.iter().enumerate() {
                                        let text = format!("{label} ({})", i + 1);
                                        if tip(ui.selectable_label(self.mode == *mode, text), help).clicked() {
                                            new_mode = Some(*mode);
                                        }
                                    }
                                });
                            tip(resp.response, "Edit mode (keys 1-5)");
                        }
                        if let Some(mode) = new_mode {
                            self.switch_mode_from_toolbar(mode);
                        }

                        if !matches!(self.mode, EditMode::Sculpt | EditMode::Paint) {
                            if wide {
                                ui.separator();
                                if tb_btn(ui, "Box", self.select_tool == SelectTool::Box, "Box select drag (Blender default)") {
                                    self.select_tool = SelectTool::Box;
                                }
                                if tb_btn(ui, "Circle", self.select_tool == SelectTool::Paint, "Circle/paint brush select (C, Esc to exit)") {
                                    self.select_tool = SelectTool::Paint;
                                }
                            } else {
                                let (label, next) = match self.select_tool {
                                    SelectTool::Box => ("Box", SelectTool::Paint),
                                    SelectTool::Paint => ("Circ", SelectTool::Box),
                                };
                                if tb_btn(
                                    ui,
                                    label,
                                    false,
                                    "Select tool: Box (drag) or Circle (paint brush, C). Click to switch",
                                ) {
                                    self.select_tool = next;
                                }
                            }
                        }
                        if matches!(self.mode, EditMode::Face | EditMode::Vertex)
                            && tb_btn(
                                ui,
                                if wide { "Knife" } else { "K" },
                                self.knife.is_some(),
                                "Knife (K): click to add cut points on the mesh, Enter confirm, Esc cancel, Backspace undo point",
                            )
                        {
                            self.toggle_knife();
                            ui.memory_mut(|m| {
                                if let Some(id) = m.focused() {
                                    m.surrender_focus(id);
                                }
                            });
                        }

                        if wide {
                            ui.separator();
                        }

                        let views = [
                            ("Persp", 0.72_f32, 0.48_f32, "Perspective 3/4 view"),
                            ("Front", 0.0, 0.0, "Front view (+Z)"),
                            ("Side", std::f32::consts::FRAC_PI_2, 0.0, "Side view (+X)"),
                            ("Top", 0.0, 1.44, "Top view (+Y)"),
                        ];
                        if wide {
                            for (label, yaw, pitch, help) in views {
                                if tb_btn(ui, label, false, help) {
                                    self.yaw = yaw;
                                    self.pitch = pitch;
                                }
                            }
                        } else {
                            let resp = egui::ComboBox::from_id_salt("modeler_view_combo")
                                .selected_text(egui::RichText::new("View").font(ui_font()))
                                .width(36.0)
                                .show_ui(ui, |ui| {
                                    for (label, yaw, pitch, help) in views {
                                        if tip(ui.selectable_label(false, label), help).clicked() {
                                            self.yaw = yaw;
                                            self.pitch = pitch;
                                        }
                                    }
                                    if tiny {
                                        ui.separator();
                                        if tip(ui.selectable_label(self.wireframe, "Wire"), "Toggle wireframe view").clicked() {
                                            self.wireframe = !self.wireframe;
                                        }
                                        if tip(ui.selectable_label(self.xray, "X-Ray"), "Select through mesh (Alt+Z)").clicked() {
                                            self.xray = !self.xray;
                                        }
                                        if tip(ui.selectable_label(self.snap, "Snap"), "Toggle 0.25 grid snap while dragging gizmo (or hold Ctrl)").clicked() {
                                            self.snap = !self.snap;
                                        }
                                    }
                                });
                            tip(resp.response, "Camera views and display options");
                        }

                        if !tiny {
                            if wide {
                                ui.separator();
                            }
                            if tb_btn(ui, "Wire", self.wireframe, "Toggle wireframe view") {
                                self.wireframe = !self.wireframe;
                            }
                            if tb_btn(ui, "X-Ray", self.xray, "Select through mesh (Alt+Z)") {
                                self.xray = !self.xray;
                            }
                            if tb_btn(ui, "Snap", self.snap, "Toggle 0.25 grid snap while dragging gizmo (or hold Ctrl)") {
                                self.snap = !self.snap;
                            }
                        }

                        if wide {
                            ui.separator();
                            ui.label(egui::RichText::new("Sym").font(ui_font()).color(DIM()));
                        }
                        for (label, axis, on) in [("SX", 'X', self.sym_x), ("SY", 'Y', self.sym_y), ("SZ", 'Z', self.sym_z)] {
                            if tb_btn(ui, label, on, &format!("Live {axis}-axis symmetry")) {
                                match axis {
                                    'X' => self.sym_x = !self.sym_x,
                                    'Y' => self.sym_y = !self.sym_y,
                                    _ => self.sym_z = !self.sym_z,
                                }
                            }
                        }

                        if self.tools_left {
                            if wide {
                                ui.separator();
                            }
                            if tb_btn(ui, "Tools", self.quick_row, "Show or hide the quick tool row (all tools: Tools tab in the left panel)") {
                                self.quick_row = !self.quick_row;
                            }
                        }
                        if wide {
                            ui.separator();
                        }
                        for (is_undo, enabled, help) in [
                            (true, !self.undo.is_empty(), "Undo last edit (Ctrl+Z)"),
                            (false, !self.redo_stack.is_empty(), "Redo edit (Ctrl+Y / Ctrl+Shift+Z)"),
                        ] {
                            let resp = ui.add_enabled(
                                enabled,
                                egui::Button::new("").fill(PANEL_HI()).min_size(Vec2::new(24.0, 22.0)),
                            );
                            let col = if enabled { TEXT() } else { DIM() };
                            let c = resp.rect.center();
                            let d = if is_undo { -1.0_f32 } else { 1.0_f32 };
                            let st = Stroke::new(2.0_f32, col);
                            let painter = ui.painter();
                            let tip_pt = c + Vec2::new(5.0 * d, 0.0);
                            painter.line_segment([c - Vec2::new(5.0 * d, 0.0), tip_pt], st);
                            painter.line_segment([tip_pt, tip_pt - Vec2::new(4.0 * d, 4.0)], st);
                            painter.line_segment([tip_pt, tip_pt - Vec2::new(4.0 * d, -4.0)], st);
                            if tip(resp, help).clicked() {
                                if is_undo {
                                    self.perform_undo();
                                } else {
                                    self.perform_redo();
                                }
                            }
                        }
                    });
                    if self.tools_left && self.quick_row {
                        ui.add_space(2.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(2.0, 3.0);
                            ui.spacing_mut().button_padding = Vec2::new(4.0, 2.0);
                            self.draw_quick_row(ui);
                        });
                    }
                });
            tb_bottom = frame_resp.response.rect.max.y;
            if ui.rect_contains_pointer(frame_resp.response.rect) {
                over = true;
            }
        });
        let _ = child_resp;
        (over, tb_bottom)
    }

    /// Longest prefix of `hint` that fits `max_w` on one line, cut at a hint separator (" | " or ", ")
    /// and ending in "..." when something was dropped.
    pub(super) fn fit_hint(ui: &egui::Ui, hint: &str, max_w: f32) -> String {
        let measure = |t: &str| ui.fonts(|f| f.layout_no_wrap(t.to_string(), ui_font(), Color32::WHITE).size().x);
        if measure(hint) <= max_w {
            return hint.to_string();
        }
        let mut cuts: Vec<usize> = hint.match_indices(" | ").map(|(i, _)| i).collect();
        cuts.extend(hint.match_indices(", ").map(|(i, _)| i));
        cuts.sort_unstable();
        for &c in cuts.iter().rev() {
            let cand = format!("{} ...", &hint[..c]);
            if measure(&cand) <= max_w {
                return cand;
            }
        }
        let mut chars: Vec<char> = hint.chars().collect();
        while chars.len() > 1 {
            chars.pop();
            let cand: String = chars.iter().collect::<String>() + "...";
            if measure(&cand) <= max_w {
                return cand;
            }
        }
        String::new()
    }

    /// Right inspector panel: Selection, Face Ops, Vertex Ops, and Mesh & Symmetry tools.
    pub fn right_panel(&mut self, ui: &mut egui::Ui) {
        panel_header(ui, "Tools", true);
        self.tools_body(ui);
    }

    /// The Tools sections (right panel, or the left panel's Tools tab).
    pub(super) fn tools_body(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().id_salt("modeler_right_scroll").show(ui, |ui| {
            // Selection section.
            section(ui, "Selection", true, |ui| {
                let mode_str = match self.mode {
                    EditMode::Face => "Face",
                    EditMode::Vertex => "Vertex",
                    EditMode::Object => "Part",
                    EditMode::Sculpt => "Sculpt",
                    EditMode::Paint => "Paint",
                };
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Mode").font(ui_font()).color(DIM()));
                    ui.label(egui::RichText::new(mode_str).font(ui_font()).color(ACCENT()).strong());
                });
                let sel_summary = match self.mode {
                    EditMode::Face => {
                        let count = self.sel_faces.len();
                        if self.sel_all {
                            format!("All faces ({})", self.mesh.faces.len())
                        } else if count > 1 {
                            format!("{count} faces selected")
                        } else {
                            self.sel_face
                                .filter(|&fi| fi < self.mesh.faces.len())
                                .map(|fi| format!("Face #{fi} ({} verts)", self.mesh.faces[fi].len()))
                                .unwrap_or_else(|| "None".into())
                        }
                    }
                    EditMode::Vertex => {
                        let count = self.sel_verts.len();
                        if self.sel_all {
                            format!("All verts ({})", self.mesh.verts.len())
                        } else if count > 1 {
                            format!("{count} verts selected")
                        } else {
                            self.sel_vert
                                .filter(|&vi| vi < self.mesh.verts.len())
                                .map(|vi| format!("Vertex #{vi}"))
                                .unwrap_or_else(|| "None".into())
                        }
                    }
                    EditMode::Object => self
                        .sel_face
                        .filter(|&fi| fi < self.mesh.faces.len())
                        .map(|fi| format!("Part ({} faces)", self.mesh.connected_faces(fi).len()))
                        .unwrap_or_else(|| "None".into()),
                    EditMode::Sculpt => format!("Brush: {:?}", self.sculpt_brush),
                    EditMode::Paint => {
                        let n = if self.sel_all { self.mesh.faces.len() } else { self.sel_faces.len() };
                        format!("{n} face(s) selected for Color / Texture")
                    }
                };
                ui.label(egui::RichText::new(sel_summary).font(ui_font()).color(TEXT()));
                if self.mode == EditMode::Paint {
                    ui.horizontal(|ui| {
                        let c = self.paint.color;
                        let (r, _) = ui.allocate_exact_size(Vec2::new(36.0, 18.0), Sense::hover());
                        ui.painter().rect_filled(r, CornerRadius::ZERO, c);
                        ui.painter().rect_stroke(r, CornerRadius::ZERO, Stroke::new(1.0_f32, BORDER()), StrokeKind::Inside);
                        ui.label(
                            egui::RichText::new(format!("Color #{:02x}{:02x}{:02x}", c.r(), c.g(), c.b()))
                                .font(mono_font())
                                .color(TEXT()),
                        );
                    });
                }
                ui.label(
                    egui::RichText::new(format!(
                        "V: {}   F: {}   T: {}\nParts: {}",
                        self.mesh.verts.len(),
                        self.mesh.faces.len(),
                        self.mesh.tri_count(),
                        self.mesh.count_components()
                    ))
                    .font(mono_font())
                    .color(DIM()),
                );
                if matches!(self.mode, EditMode::Face | EditMode::Vertex | EditMode::Object) {
                    self.draw_selection_extras(ui);
                }
            });

            // Sculpt section.
            section(ui, "Sculpt", self.mode == EditMode::Sculpt, |ui| {
                self.draw_sculpt_controls(ui);
            });

            // Paint section.
            section(ui, "Paint", true, |ui| {
                self.draw_paint_controls(ui);
            });

            // Face Ops section.
            section(ui, "Face Ops", self.mode == EditMode::Face, |ui| {
                self.draw_face_controls(ui);
            });

            // Vertex Ops section.
            section(ui, "Vertex Ops", self.mode == EditMode::Vertex, |ui| {
                self.draw_vertex_controls(ui);
            });

            // Mesh & Symmetry section.
            section(ui, "Mesh & Symmetry", true, |ui| {
                self.draw_object_controls(ui);
            });
        });
    }

    /// Renders the 3-pane modeler layout (`left_panel` ~240px | `viewport_panel` flex | `right_panel` ~280px).
    /// Returns `Some("assets/<name>.obj")` when the user clicks "Add to Scene".
    pub fn show_contents(&mut self, ui: &mut egui::Ui, engine: &mut Engine) -> Option<String> {
        let mut add_to_scene: Option<String> = None;
        let pixel_size = engine.shared.borrow().world.fx.pixel.max(1.0);
        let full = ui.available_rect_before_wrap();
        let total_w = full.width().max(320.0);
        let left_w = 240.0_f32.min(total_w * 0.28);
        let right_w = if self.tools_left { 0.0 } else { 280.0_f32.min(total_w * 0.30) };

        let left_rect = Rect::from_min_max(full.min, Pos2::new(full.min.x + left_w, full.max.y));
        let right_rect = Rect::from_min_max(Pos2::new(full.max.x - right_w, full.min.y), full.max);
        let center_rect = Rect::from_min_max(
            Pos2::new(left_rect.max.x, full.min.y),
            Pos2::new(right_rect.min.x, full.max.y),
        );

        // Left PANEL().
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(left_rect), |ui| {
            ui.set_clip_rect(left_rect);
            egui::Frame::new()
                .fill(PANEL())
                .stroke(Stroke::new(1.0_f32, BORDER()))
                .inner_margin(egui::Margin::same(8))
                .show(ui, |ui| {
                    ui.set_min_size(ui.available_size());
                    if let Some(p) = self.left_panel(ui, engine) {
                        add_to_scene = Some(p);
                    }
                });
        });

        // Center edge-to-edge 3D viewport.
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(center_rect), |ui| {
            ui.set_clip_rect(center_rect);
            self.viewport_panel(ui, pixel_size);
        });

        // Right PANEL().
        if !self.tools_left {
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(right_rect), |ui| {
            ui.set_clip_rect(right_rect);
            egui::Frame::new()
                .fill(PANEL())
                .stroke(Stroke::new(1.0_f32, BORDER()))
                .inner_margin(egui::Margin::same(8))
                .show(ui, |ui| {
                    ui.set_min_size(ui.available_size());
                    self.right_panel(ui);
                });
        });
        }

        add_to_scene
    }

    pub(super) fn draw_face_controls(&mut self, ui: &mut egui::Ui) {
        let has_face = !self.sel_faces.is_empty() || self.sel_face.map_or(false, |fi| fi < self.mesh.faces.len());

        ui.add(egui::Slider::new(&mut self.extrude_dist, 0.05..=1.5).text("Extrude"));
        ui.add(egui::Slider::new(&mut self.inset_scale, 0.1..=0.95).text("Inset"));
        ui.add(egui::Slider::new(&mut self.bevel_width, 0.01..=0.5).text("Bevel"));
        tip(
            ui.add(egui::Slider::new(&mut self.bevel_depth, -1.0..=2.0).text("Depth")),
            "Flat-region bevel: inner ring offset along the normal as a multiple of the width (0 = flat inset, 1 = 45 degree band, negative sinks). Cube-style edge bevels ignore it ([ / ] adjust while beveling)",
        );
        ui.add_space(4.0);

        let btn_w = ((ui.available_width() - 6.0) * 0.5).max(60.0);
        let pair_btn = |ui: &mut egui::Ui, label: &str, help: &str, col: Color32| -> bool {
            let b = egui::Button::new(
                egui::RichText::new(label)
                    .font(ui_font())
                    .color(if has_face { col } else { DIM() }),
            )
            .fill(PANEL_HI())
            .min_size(Vec2::new(btn_w, 26.0));
            tip(ui.add_enabled(has_face, b), help).clicked()
        };

        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if pair_btn(ui, "Extrude (E)", "Extrude selected face(s) along normal (E)", TEXT()) {
                self.extrude_selected();
            }
            if pair_btn(ui, "Inset (I)", "Inset selected face(s) toward center (I)", TEXT()) {
                self.inset_selected();
            }
        });
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if pair_btn(ui, "Scale 0.8x", "Scale selection down by 0.8x", TEXT()) {
                if self.sel_all || self.mode == EditMode::Object || self.sel_faces.len() > 1 {
                    if let Some(center) = self.selection_center() {
                        let verts = self.selection_verts();
                        if !verts.is_empty() {
                            self.push_undo();
                            for vi in verts {
                                if vi < self.mesh.verts.len() {
                                    self.mesh.verts[vi] = center + (self.mesh.verts[vi] - center) * 0.8;
                                }
                            }
                            self.status = "scaled selection by 0.8x".into();
                        }
                    }
                } else if let Some(fi) = self.sel_face {
                    self.push_undo();
                    self.mesh.scale_face(fi, 0.8);
                    self.status = format!("scaled face #{fi} by 0.8x");
                }
            }
            if pair_btn(ui, "Scale 1.25x", "Scale selection up by 1.25x", TEXT()) {
                if self.sel_all || self.mode == EditMode::Object || self.sel_faces.len() > 1 {
                    if let Some(center) = self.selection_center() {
                        let verts = self.selection_verts();
                        if !verts.is_empty() {
                            self.push_undo();
                            for vi in verts {
                                if vi < self.mesh.verts.len() {
                                    self.mesh.verts[vi] = center + (self.mesh.verts[vi] - center) * 1.25;
                                }
                            }
                            self.status = "scaled selection by 1.25x".into();
                        }
                    }
                } else if let Some(fi) = self.sel_face {
                    self.push_undo();
                    self.mesh.scale_face(fi, 1.25);
                    self.status = format!("scaled face #{fi} by 1.25x");
                }
            }
        });
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if pair_btn(ui, "Move +", "Move selected face(s) outward along normal (+0.2)", TEXT()) {
                if self.sel_faces.len() > 1 {
                    let faces = self.selected_faces_vec();
                    let avg_n = faces.iter().fold(Vec3::ZERO, |acc, &fi| acc + self.mesh.face_normal(fi)).normalize_or_zero();
                    let verts = self.selection_verts();
                    if !verts.is_empty() {
                        self.push_undo();
                        for vi in verts {
                            self.mesh.verts[vi] += avg_n * 0.2;
                        }
                        self.status = format!("moved {} faces +0.2", faces.len());
                    }
                } else if let Some(fi) = self.sel_face {
                    self.push_undo();
                    let n = self.mesh.face_normal(fi);
                    self.mesh.move_face(fi, n * 0.2);
                    self.status = format!("moved face #{fi} +0.2");
                }
            }
            if pair_btn(ui, "Move -", "Move selected face(s) inward along normal (-0.2)", TEXT()) {
                if self.sel_faces.len() > 1 {
                    let faces = self.selected_faces_vec();
                    let avg_n = faces.iter().fold(Vec3::ZERO, |acc, &fi| acc + self.mesh.face_normal(fi)).normalize_or_zero();
                    let verts = self.selection_verts();
                    if !verts.is_empty() {
                        self.push_undo();
                        for vi in verts {
                            self.mesh.verts[vi] -= avg_n * 0.2;
                        }
                        self.status = format!("moved {} faces -0.2", faces.len());
                    }
                } else if let Some(fi) = self.sel_face {
                    self.push_undo();
                    let n = self.mesh.face_normal(fi);
                    self.mesh.move_face(fi, n * -0.2);
                    self.status = format!("moved face #{fi} -0.2");
                }
            }
        });
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if pair_btn(ui, "Pinch", "Collapse selected face to a single point", TEXT()) {
                if let Some(fi) = self.sel_face {
                    self.push_undo();
                    self.mesh.pinch_face_to_point(fi);
                    self.clamp_selection();
                    self.status = format!("pinched face #{fi} to point");
                }
            }
        });
        ui.add_space(4.0);
        self.draw_subdivide_controls(ui);
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if pair_btn(ui, "Bevel (Ctrl+B)", "Chamfer the border of the selected face(s) at the Bevel width (Ctrl+B: interactive, mouse sets width)", TEXT()) {
                self.bevel_selected();
            }
            if pair_btn(ui, "Linked (Ctrl+L)", "Select everything connected to the selection (L: piece under cursor, Shift+L adds)", TEXT()) {
                self.select_linked_selection();
            }
        });
        ui.label(
            egui::RichText::new("Alt+Click: face loop (Shift adds)")
                .font(ui_font())
                .color(DIM()),
        );
        ui.add_space(2.0);
        let del_btn = egui::Button::new(
            egui::RichText::new("Delete Face")
                .font(ui_font())
                .color(if has_face { RED() } else { DIM() }),
        )
        .fill(PANEL_HI())
        .min_size(Vec2::new(ui.available_width(), 26.0));
        if tip(ui.add_enabled(has_face, del_btn), "Delete selected face(s) (Del / X)").clicked() {
            self.delete_selected();
        }
    }

    pub(super) fn draw_vertex_controls(&mut self, ui: &mut egui::Ui) {
        if let Some(vi) = self.sel_vert.filter(|&i| i < self.mesh.verts.len()) {
            let mut v = self.mesh.verts[vi];
            let mut any_dragging = false;
            let mut any_started = false;
            let mut changed = false;

            ui.label(egui::RichText::new(format!("Vertex #{vi}")).font(ui_font()).color(CYAN()));
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for (axis, col, val) in [
                    ("X", AXIS[0], &mut v.x),
                    ("Y", AXIS[1], &mut v.y),
                    ("Z", AXIS[2], &mut v.z),
                ] {
                    ui.label(egui::RichText::new(axis).font(ui_font()).color(col).strong());
                    let resp = ui.add(egui::DragValue::new(val).speed(0.03));
                    drag_lock(&resp);
                    if resp.drag_started() {
                        any_started = true;
                    }
                    if resp.dragged() {
                        any_dragging = true;
                    }
                    if resp.changed() {
                        changed = true;
                    }
                }
            });

            if any_started && !self.drag_undo_pushed {
                self.push_undo();
                self.drag_undo_pushed = true;
                self.field_sym = Some(self.sym_map());
            }
            if changed {
                if !self.drag_undo_pushed && !any_dragging {
                    self.push_undo();
                }
                let map = match self.field_sym.take() {
                    Some(m) if self.drag_undo_pushed => m,
                    _ => self.sym_map(),
                };
                self.mesh.verts[vi] = v;
                map.enforce(&mut self.mesh.verts, &HashSet::from([vi]));
                if self.drag_undo_pushed {
                    self.field_sym = Some(map);
                }
            }
            if !any_dragging {
                self.drag_undo_pushed = false;
            }
        } else {
            ui.label(
                egui::RichText::new("Switch to Vert (2) and click a vertex.")
                    .font(ui_font())
                    .color(DIM()),
            );
        }

        ui.add_space(4.0);
        ui.add(egui::Slider::new(&mut self.bevel_width, 0.01..=0.5).text("Bevel"));
        let has_vert = !self.sel_verts.is_empty() || self.sel_vert.is_some_and(|vi| vi < self.mesh.verts.len());
        let vbtn_w = ((ui.available_width() - 6.0) * 0.5).max(60.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let vbtn = |ui: &mut egui::Ui, label: &str, help: &str| -> bool {
                let b = egui::Button::new(
                    egui::RichText::new(label)
                        .font(ui_font())
                        .color(if has_vert { TEXT() } else { DIM() }),
                )
                .fill(PANEL_HI())
                .min_size(Vec2::new(vbtn_w, 26.0));
                tip(ui.add_enabled(has_vert, b), help).clicked()
            };
            if vbtn(ui, "Bevel (Ctrl+B)", "Chamfer the selected vertices at the Bevel width (Ctrl+B: interactive, mouse sets width)") {
                self.bevel_selected();
            }
            if vbtn(ui, "Linked (Ctrl+L)", "Select everything connected to the selection (L: piece under cursor, Shift+L adds)") {
                self.select_linked_selection();
            }
        });
        ui.label(
            egui::RichText::new("Alt+Click: edge loop (Shift adds)")
                .font(ui_font())
                .color(DIM()),
        );
        ui.add_space(2.0);
        let merge_btn = egui::Button::new(
            egui::RichText::new("Merge Nearby").font(ui_font()).color(TEXT()),
        )
        .fill(PANEL_HI())
        .min_size(Vec2::new(ui.available_width(), 26.0));
        if tip(ui.add(merge_btn), "Weld nearby vertices within 0.05 distance").clicked() {
            self.push_undo();
            let count = self.mesh.weld_vertices(0.05);
            self.clamp_selection();
            self.status = format!("welded {count} nearby vertices");
        }
    }

    pub(super) fn draw_object_controls(&mut self, ui: &mut egui::Ui) {
        let has_part = self.sel_face.map_or(false, |fi| fi < self.mesh.faces.len());
        let btn_w = ((ui.available_width() - 6.0) * 0.5).max(60.0);

        let pbtn = |ui: &mut egui::Ui, label: &str, help: &str, col: Color32| -> bool {
            let b = egui::Button::new(
                egui::RichText::new(label)
                    .font(ui_font())
                    .color(if has_part { col } else { DIM() }),
            )
            .fill(PANEL_HI())
            .min_size(Vec2::new(btn_w, 26.0));
            tip(ui.add_enabled(has_part, b), help).clicked()
        };
        let btn = |ui: &mut egui::Ui, label: &str, help: &str| -> bool {
            let b = egui::Button::new(egui::RichText::new(label).font(ui_font()).color(TEXT()))
                .fill(PANEL_HI())
                .min_size(Vec2::new(btn_w, 26.0));
            tip(ui.add(b), help).clicked()
        };

        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if pbtn(ui, "Duplicate", "Duplicate the selected connected part", TEXT()) {
                if let Some(fi) = self.sel_face {
                    self.push_undo();
                    if let Some(new_seed) = self.mesh.duplicate_part(fi) {
                        self.sel_face = Some(new_seed);
                        self.status = "duplicated selected part".into();
                    }
                }
            }
            if pbtn(ui, "Delete Part", "Delete selected connected part (Del / X)", RED()) {
                self.delete_selected_part();
            }
        });
        ui.add_space(4.0);
        self.draw_subdivide_controls(ui);
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if btn(ui, "Mirror X", "Append a mirrored symmetry copy across X = 0") {
                self.push_undo();
                self.mesh.mirror_x_copy();
                self.status = "mirrored symmetry copy across X".into();
            }
        });
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if btn(ui, "Ground", "Shift mesh vertically so min Y = 0") {
                self.push_undo();
                self.mesh.ground();
                self.status = "grounded mesh to y = 0".into();
            }
            if btn(ui, "Center XZ", "Center mesh bounding box on X = 0, Z = 0") {
                self.push_undo();
                self.mesh.center_xz();
                self.status = "centered mesh on XZ".into();
            }
        });
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if btn(ui, "Flip Normals", "Reverse winding of every face") {
                self.push_undo();
                self.mesh.flip_normals();
                self.status = "flipped face normals".into();
            }
            if btn(ui, "Rotate Y 90", "Rotate mesh 90 degrees around Y axis") {
                self.push_undo();
                self.mesh.rotate_y_90();
                self.status = "rotated mesh 90 deg around Y".into();
            }
        });
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if btn(ui, "Auto Mirror X", "Cut negative X, mirror positive X, weld seam, enable Sym X") {
                self.push_undo();
                self.mesh.auto_mirror_x();
                self.sym_x = true;
                self.clamp_selection();
                self.status = "auto mirrored X (live Sym X ON)".into();
            }
            if btn(ui, "Smooth Mesh", "Apply one Laplacian smooth pass to the whole mesh") {
                self.push_undo();
                let all: Vec<usize> = (0..self.mesh.verts.len()).collect();
                self.mesh.smooth_verts(&all, 0.4);
                self.status = "smoothed mesh".into();
            }
        });
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if btn(ui, "Merge Doubles", "Weld vertices closer than 0.01") {
                self.push_undo();
                let n = self.mesh.merge_by_distance(0.01);
                self.clamp_selection();
                self.status = format!("merged {n} duplicate verts");
            }
            if btn(ui, "Recalc Normals", "Orient face normals outward from centroid") {
                self.push_undo();
                self.mesh.recalc_normals_outward();
                self.status = "recalculated outward normals".into();
            }
        });
    }
}

/// Collapsible inspector section matching `panels.rs`.
pub(super) fn section(ui: &mut egui::Ui, title: &str, open: bool, add: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(2.0);
    let t = if pico() {
        egui::RichText::new(title).color(ACCENT())
    } else {
        egui::RichText::new(title).strong().color(TEXT())
    };
    collapsing(t)
        .id_salt(("modeler_section", title))
        .default_open(open)
        .show_unindented(ui, |ui| {
            ui.add_space(2.0);
            add(ui);
            ui.add_space(4.0);
        });
}


impl Modeler {
    /// Grow / Shrink / Invert / Snap buttons under the selection summary.
    pub(super) fn draw_selection_extras(&mut self, ui: &mut egui::Ui) {
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let b = |ui: &mut egui::Ui, label: &str, help: &str| -> bool {
                let btn = egui::Button::new(egui::RichText::new(new_tag(label)).font(ui_font()).color(TEXT())).fill(PANEL_HI());
                tip(ui.add(btn), help).clicked()
            };
            if self.mode != EditMode::Object {
                if b(ui, "Grow", "Add the ring of faces / vertices around the selection") {
                    self.grow_selection(true);
                }
                if b(ui, "Shrink", "Drop the outer ring of the selection") {
                    self.grow_selection(false);
                }
                if b(ui, "Invert", "Select everything that is not selected") {
                    self.invert_selection();
                }
            }
            if b(ui, "Snap to Grid", "Round the selected vertices to the 0.25 grid") {
                self.snap_selection_to_grid();
            }
        });
    }

    /// Quick-action row under the floating toolbar (when the Tools panel is moved left).
    pub(super) fn draw_quick_row(&mut self, ui: &mut egui::Ui) {
        let q = |ui: &mut egui::Ui, label: &str, help: &str| -> bool {
            let b = egui::Button::new(egui::RichText::new(label).font(ui_font()).color(TEXT())).fill(PANEL_HI());
            tip(ui.add(b), help).clicked()
        };
        match self.mode {
            EditMode::Face => {
                if q(ui, "Extrude", "Extrude selected face(s) (E)") {
                    self.extrude_selected();
                }
                if q(ui, "Inset", "Inset selected face(s) (I)") {
                    self.inset_selected();
                }
                if q(ui, "Bevel", "Bevel selected face(s) (Ctrl+B)") {
                    self.bevel_selected();
                }
                if q(ui, "Linked", "Select everything connected (Ctrl+L)") {
                    self.select_linked_selection();
                }
            }
            EditMode::Vertex => {
                if q(ui, "Bevel", "Bevel selected vertices (Ctrl+B)") {
                    self.bevel_selected();
                }
                if q(ui, "Linked", "Select everything connected (Ctrl+L)") {
                    self.select_linked_selection();
                }
                if q(ui, "Merge", "Weld vertices closer than 0.05") {
                    self.push_undo();
                    let n = self.mesh.weld_vertices(0.05);
                    self.clamp_selection();
                    self.status = format!("welded {n} nearby vertices");
                }
            }
            EditMode::Object => {
                if q(ui, "Mirror X", "Append a mirrored copy across X = 0") {
                    self.push_undo();
                    self.mesh.mirror_x_copy();
                    self.status = "mirrored symmetry copy across X".into();
                }
                if q(ui, "Auto Mirror X", "Cut negative X, mirror positive X, weld seam, enable Sym X") {
                    self.push_undo();
                    self.mesh.auto_mirror_x();
                    self.sym_x = true;
                    self.clamp_selection();
                }
            }
            EditMode::Sculpt | EditMode::Paint => {}
        }
        if matches!(self.mode, EditMode::Face | EditMode::Vertex | EditMode::Object) {
            let label = format!("Subdivide: {}", self.subdiv_kind.label());
            if q(ui, &label, "Run Subdivide with the type and cuts set in the Tools tab") {
                self.apply_subdivide();
            }
            if q(ui, "Delete", "Delete the selection (Del / X)") {
                if self.mode == EditMode::Object {
                    self.delete_selected_part();
                } else {
                    self.delete_selected();
                }
            }
        }
        if q(ui, "Settings...", "Open the Tools tab in the left panel") {
            self.left_tools_tab = true;
        }
    }
}
