//! Keyboard shortcuts and viewport mouse input (gizmo drags, selection drags, picking).

use super::*;

impl Modeler {
    pub(super) fn handle_hotkeys(&mut self, ui: &egui::Ui) {
        if ui.ctx().wants_keyboard_input() {
            return;
        }
        if self.knife_hotkeys(ui) {
            return;
        }
        if self.bevel.is_some() {
            let (enter, esc, depth_up, depth_down) = ui.input(|i| {
                (
                    i.key_pressed(egui::Key::Enter),
                    i.key_pressed(egui::Key::Escape),
                    i.key_pressed(egui::Key::CloseBracket),
                    i.key_pressed(egui::Key::OpenBracket),
                )
            });
            if enter {
                self.confirm_bevel();
            } else if esc {
                self.cancel_bevel();
            } else if depth_up || depth_down {
                self.bevel_depth = (self.bevel_depth + if depth_up { 0.25 } else { -0.25 }).clamp(-2.0, 2.0);
                self.apply_bevel_preview();
                self.status = format!("bevel depth {:.2} x width", self.bevel_depth);
            }
            return;
        }
        let mut do_undo = false;
        let mut do_redo = false;
        let mut do_select_linked = false;
        let mut do_bevel = false;
        let mut do_select_all = false;
        let mut do_clear_sel = false;
        let mut do_extrude = false;
        let mut do_inset = false;
        let mut do_delete = false;
        let mut do_toggle_paint = false;
        let mut do_exit_paint = false;
        let mut do_toggle_xray = false;
        let mut radius_delta = 0.0_f32;
        let mut do_color_selected = false;
        let mut do_apply_texture = false;
        let mut paint_tool: Option<PaintTool> = None;
        let mode_now = self.mode;
        let mut set_mode: Option<EditMode> = None;
        let mut move_fwd = 0.0_f32;
        let mut move_right = 0.0_f32;

        ui.input(|i| {
            let ctrl = i.modifiers.ctrl || i.modifiers.command;
            let alt = i.modifiers.alt;
            if ctrl {
                if i.key_pressed(egui::Key::Z) {
                    if i.modifiers.shift {
                        do_redo = true;
                    } else {
                        do_undo = true;
                    }
                } else if i.key_pressed(egui::Key::Y) {
                    do_redo = true;
                } else if i.key_pressed(egui::Key::A) {
                    if i.modifiers.shift {
                        do_clear_sel = true;
                    } else {
                        do_select_all = true;
                    }
                } else if i.key_pressed(egui::Key::L) && !i.modifiers.shift {
                    do_select_linked = true;
                } else if i.key_pressed(egui::Key::B) && !i.modifiers.shift {
                    do_bevel = true;
                }
            } else if alt {
                if i.key_pressed(egui::Key::Z) {
                    do_toggle_xray = true;
                }
            } else {
                if i.key_down(egui::Key::W) {
                    move_fwd += 1.0;
                }
                if i.key_down(egui::Key::S) {
                    move_fwd -= 1.0;
                }
                if i.key_down(egui::Key::D) {
                    move_right += 1.0;
                }
                if i.key_down(egui::Key::A) {
                    move_right -= 1.0;
                }
                if i.key_pressed(egui::Key::Num1) {
                    set_mode = Some(EditMode::Face);
                } else if i.key_pressed(egui::Key::Num2) {
                    set_mode = Some(EditMode::Vertex);
                } else if i.key_pressed(egui::Key::Num3) {
                    set_mode = Some(EditMode::Object);
                } else if i.key_pressed(egui::Key::Num4) {
                    set_mode = Some(EditMode::Sculpt);
                } else if i.key_pressed(egui::Key::Num5) {
                    set_mode = Some(EditMode::Paint);
                } else if i.modifiers.shift
                    && matches!(mode_now, EditMode::Face | EditMode::Paint)
                    && i.key_pressed(egui::Key::F)
                {
                    do_color_selected = true;
                } else if i.modifiers.shift
                    && matches!(mode_now, EditMode::Face | EditMode::Paint)
                    && i.key_pressed(egui::Key::T)
                {
                    do_apply_texture = true;
                } else if mode_now == EditMode::Paint && i.key_pressed(egui::Key::B) {
                    paint_tool = Some(PaintTool::Brush);
                } else if mode_now == EditMode::Paint && i.key_pressed(egui::Key::F) {
                    paint_tool = Some(PaintTool::FillFace);
                } else if mode_now == EditMode::Paint && i.key_pressed(egui::Key::G) {
                    paint_tool = Some(PaintTool::FillPart);
                } else if mode_now == EditMode::Paint && i.key_pressed(egui::Key::V) {
                    paint_tool = Some(PaintTool::Pick);
                } else if i.key_pressed(egui::Key::C) {
                    do_toggle_paint = true;
                } else if i.key_pressed(egui::Key::Escape) {
                    do_exit_paint = true;
                } else if i.key_pressed(egui::Key::OpenBracket) {
                    radius_delta -= 6.0;
                } else if i.key_pressed(egui::Key::CloseBracket) {
                    radius_delta += 6.0;
                } else if i.key_pressed(egui::Key::E) {
                    do_extrude = true;
                } else if i.key_pressed(egui::Key::I) {
                    do_inset = true;
                } else if i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::X) {
                    do_delete = true;
                }
            }
        });

        if do_undo {
            self.perform_undo();
        }
        if do_redo {
            self.perform_redo();
        }
        if do_select_all {
            self.select_all();
        }
        if do_select_linked {
            self.select_linked_selection();
        }
        if do_bevel {
            self.begin_bevel();
        }
        if do_clear_sel {
            self.clear_selection();
        }
        if do_toggle_paint && self.knife.is_none() {
            self.select_tool = match self.select_tool {
                SelectTool::Box => SelectTool::Paint,
                SelectTool::Paint => SelectTool::Box,
            };
            self.status = match self.select_tool {
                SelectTool::Box => "select tool: Box".into(),
                SelectTool::Paint => "select tool: Paint (Esc to exit)".into(),
            };
        }
        if do_exit_paint && self.select_tool == SelectTool::Paint {
            self.select_tool = SelectTool::Box;
            self.status = "select tool: Box".into();
        }
        if do_toggle_xray {
            self.xray = !self.xray;
            self.status = if self.xray { "x-ray select: ON".into() } else { "x-ray select: OFF".into() };
        }
        if radius_delta != 0.0 {
            if self.mode == EditMode::Paint {
                self.adjust_paint_radius(radius_delta > 0.0);
            } else {
                self.sculpt_radius = (self.sculpt_radius + radius_delta).clamp(12.0, 160.0);
                self.status = format!("brush radius: {:.0}px", self.sculpt_radius);
            }
        }
        if do_color_selected {
            self.color_selected_faces();
        }
        if do_apply_texture {
            self.apply_texture(false);
        }
        if let Some(t) = paint_tool {
            self.set_paint_tool(t);
        }
        if let Some(m) = set_mode {
            self.cancel_knife();
            self.mode = m;
            self.gizmo_drag = None;
            self.select_drag = None;
            self.sculpt_stroke = None;
            self.paint.cancel_stroke();
            self.status = match m {
                EditMode::Face => "mode: Face".into(),
                EditMode::Vertex => "mode: Vertex".into(),
                EditMode::Object => "mode: Part/Object".into(),
                EditMode::Sculpt => "mode: Sculpt".into(),
                EditMode::Paint => "mode: Paint (B brush, F fill face, G fill part, V pick)".into(),
            };
        }
        if do_extrude && self.mode != EditMode::Paint && self.knife.is_none() {
            let mut faces = self.selected_faces_vec();
            if !faces.is_empty() {
                faces.sort_unstable_by(|a, b| b.cmp(a));
                self.push_undo();
                let mut new_sel = BTreeSet::new();
                for fi in faces {
                    if let Some(nf) = self.mesh.extrude_face(fi, self.extrude_dist) {
                        new_sel.insert(nf);
                    }
                }
                self.sel_faces = new_sel;
                self.sel_face = self.sel_faces.iter().next_back().copied();
                self.sel_all = false;
                self.status = format!("extruded {} face(s) by {:.2}", self.sel_faces.len(), self.extrude_dist);
            }
        }
        if do_inset && self.mode != EditMode::Paint && self.knife.is_none() {
            let mut faces = self.selected_faces_vec();
            if !faces.is_empty() {
                faces.sort_unstable_by(|a, b| b.cmp(a));
                self.push_undo();
                let mut new_sel = BTreeSet::new();
                for fi in faces {
                    if let Some(nf) = self.mesh.inset_face(fi, self.inset_scale) {
                        new_sel.insert(nf);
                    }
                }
                self.sel_faces = new_sel;
                self.sel_face = self.sel_faces.iter().next_back().copied();
                self.sel_all = false;
                self.status = format!("inset {} face(s) ({:.2})", self.sel_faces.len(), self.inset_scale);
            }
        }
        if move_fwd != 0.0 || move_right != 0.0 {
            let dt = ui.input(|i| i.stable_dt.clamp(0.001, 0.05));
            let shift = ui.input(|i| i.modifiers.shift);
            let (_, forward, right, _) = self.camera_basis();
            let fwd_xz = vec3(forward.x, 0.0, forward.z).normalize_or_zero();
            let speed = (self.dist * 0.9).max(1.5) * if shift { 2.5 } else { 1.0 };
            self.target += (fwd_xz * move_fwd + right * move_right) * (dt * speed);
            ui.ctx().request_repaint();
        }
        if do_delete && self.knife.is_none() {
            self.delete_selected();
        }
    }

    pub(super) fn gizmo_axes(&self) -> [(usize, Vec3, Color32, &'static str); 3] {
        [
            (0, Vec3::X, AXIS[0], "X"),
            (1, Vec3::Y, AXIS[1], "Y"),
            (2, Vec3::Z, AXIS[2], "Z"),
        ]
    }

    pub(super) fn gizmo_length(&self) -> f32 {
        (self.dist * 0.22).clamp(0.45, 2.5)
    }

    pub(super) fn hit_test_gizmo(
        &self,
        pos: Pos2,
        rect: Rect,
        basis: &(Vec3, Vec3, Vec3, Vec3),
    ) -> Option<(usize, Vec2, f32)> {
        let origin = self.selection_center()?;
        let len = self.gizmo_length();
        let (po, _) = self.project(origin, rect, basis)?;

        let mut best: Option<(usize, f32, Vec2, f32)> = None;
        for (axis, dir, _, _) in self.gizmo_axes() {
            if let Some((pe, _)) = self.project(origin + dir * len, rect, basis) {
                let d_seg = dist_to_segment(pos, po, pe);
                let d_tip = pos.distance(pe);
                let hit_d = d_seg.min(d_tip * 0.8);
                let screen_vec = pe - po;
                let screen_len = screen_vec.length();
                if screen_len > 4.0 && hit_d < 14.0 && best.map_or(true, |(_, bd, _, _)| hit_d < bd) {
                    best = Some((axis, hit_d, screen_vec / screen_len, len / screen_len));
                }
            }
        }
        best.map(|(axis, _, dir, wpp)| (axis, dir, wpp))
    }

    pub(super) fn handle_viewport_input(&mut self, ui: &egui::Ui, rect: Rect, resp: &egui::Response) {
        let basis = self.camera_basis();
        let shift = ui.input(|i| i.modifiers.shift);
        let ctrl = ui.input(|i| i.modifiers.ctrl || i.modifiers.command);
        let alt = ui.input(|i| i.modifiers.alt);
        self.last_hover_pos = resp.hover_pos();

        // Update hovered gizmo axis for visual feedback.
        if !matches!(self.mode, EditMode::Sculpt | EditMode::Paint) && self.gizmo_drag.is_none() {
            self.hovered_gizmo_axis = resp
                .hover_pos()
                .and_then(|hp| self.hit_test_gizmo(hp, rect, &basis).map(|(a, _, _)| a));
        } else {
            self.hovered_gizmo_axis = None;
        }

        // Orbit / Pan with RMB or MMB.
        let sens = self.sensitivity.clamp(0.1, 4.0);
        let orbit_or_pan = resp.dragged_by(PointerButton::Secondary) || resp.dragged_by(PointerButton::Middle);
        if orbit_or_pan {
            let d = resp.drag_delta();
            if shift {
                let (_, _, right, up) = basis;
                let pan_scale = self.dist * 0.002 * sens;
                self.target += (-right * d.x + up * d.y) * pan_scale;
            } else {
                self.yaw -= d.x * 0.01 * sens;
                self.pitch = (self.pitch + d.y * 0.01 * sens).clamp(-1.45, 1.45);
            }
        }

        // Scroll zoom (Shift+Scroll pans vertically; Linux/Wayland converts Shift+wheel to X).
        if resp.hovered() {
            let (sy, sx) = ui.input(|i| (i.smooth_scroll_delta.y, i.smooth_scroll_delta.x));
            let scroll = if sy.abs() > 0.01 { sy } else { sx };
            if scroll.abs() > 0.01 {
                if shift {
                    self.target.y += scroll * self.dist * 0.0025;
                } else {
                    self.dist = (self.dist * (1.0 - scroll * 0.0025)).clamp(0.8, 24.0);
                }
            }
        }

        // The click that confirmed a bevel must not also pick or box-select.
        if self.swallow_click {
            if ui.input(|i| i.pointer.primary_down() || i.pointer.primary_released()) {
                return;
            }
            self.swallow_click = false;
        }

        // Interactive bevel: mouse sets the width, LMB confirms, RMB cancels.
        if self.bevel.is_some() {
            if let Some(hp) = resp.hover_pos() {
                let center = self.bevel_center_screen(rect, &basis);
                self.update_bevel_drag(hp, center, shift, ctrl);
            }
            let (primary, secondary) = ui.input(|i| (i.pointer.primary_pressed(), i.pointer.secondary_pressed()));
            if primary && resp.hovered() {
                self.confirm_bevel();
                self.swallow_click = true;
            } else if secondary {
                self.cancel_bevel();
            }
            ui.ctx().request_repaint();
            return;
        }

        if self.knife.is_some() {
            self.knife_input(ui, rect, resp, &basis);
            return;
        }

        // L: select everything linked to the element under the cursor (Shift adds).
        if matches!(self.mode, EditMode::Face | EditMode::Vertex)
            && resp.hovered()
            && !ctrl
            && !alt
            && !ui.ctx().wants_keyboard_input()
            && ui.input(|i| i.key_pressed(egui::Key::L))
        {
            if let Some(hp) = resp.hover_pos() {
                self.select_linked_at(hp, rect, &basis, shift);
            }
        }

        if self.mode == EditMode::Paint {
            self.handle_paint_input(ui, rect, resp, &basis);
            return;
        }

        // Sculpt mode LMB stroke handling.
        if self.mode == EditMode::Sculpt {
            if resp.drag_started_by(PointerButton::Primary) {
                if let Some(press_pos) = ui.input(|i| i.pointer.press_origin()) {
                    self.push_undo();
                    let brush = if shift { SculptBrush::Smooth } else { self.sculpt_brush };
                    let grab_verts = if brush == SculptBrush::Grab {
                        let focal = rect.width().min(rect.height()) * 0.95;
                        self.brush_targets(press_pos, rect, &basis)
                            .into_iter()
                            .map(|(vi, w, z)| (vi, self.mesh.verts[vi], w, z / focal.max(1.0)))
                            .collect()
                    } else {
                        Vec::new()
                    };
                    self.sculpt_stroke = Some(SculptStroke {
                        brush,
                        invert: ctrl,
                        start_screen: press_pos,
                        grab_verts,
                        sym: self.sym_map(),
                    });
                    if brush != SculptBrush::Grab {
                        self.apply_sculpt_step(press_pos, rect, &basis);
                    }
                }
            }
            if self.sculpt_stroke.is_some() {
                if resp.dragged_by(PointerButton::Primary) {
                    if let Some(cur_pos) = resp.interact_pointer_pos() {
                        self.apply_sculpt_step(cur_pos, rect, &basis);
                        ui.ctx().request_repaint();
                    }
                } else {
                    self.sculpt_stroke = None;
                }
            }
            return;
        }

        // Start gizmo drag or Blender-style selection drag on LMB.
        if resp.drag_started_by(PointerButton::Primary) {
            if let Some(press_pos) = ui.input(|i| i.pointer.press_origin()) {
                if let Some((axis, axis_screen_dir, world_per_px)) =
                    self.hit_test_gizmo(press_pos, rect, &basis)
                {
                    let vert_indices = self.selection_verts();
                    if !vert_indices.is_empty() {
                        let start_center = self.selection_center().unwrap_or(Vec3::ZERO);
                        self.push_undo();
                        self.gizmo_sym = Some(self.sym_map());
                        self.gizmo_start_verts = vert_indices
                            .into_iter()
                            .map(|vi| (vi, self.mesh.verts[vi]))
                            .collect();
                        self.gizmo_drag = Some(GizmoDrag {
                            axis,
                            start_screen: press_pos,
                            axis_screen_dir,
                            world_per_px,
                            start_center,
                        });
                    }
                } else if matches!(self.mode, EditMode::Face | EditMode::Vertex) && !alt {
                    if self.select_tool == SelectTool::Paint {
                        self.select_drag = Some(SelectDrag::Paint { sub: ctrl });
                    } else {
                        self.select_drag = Some(SelectDrag::Box {
                            start: press_pos,
                            cur: press_pos,
                            add: shift,
                            sub: ctrl,
                        });
                    }
                }
            }
        }

        // Active selection drag (Blender Box select default or Paint select via C).
        if let Some(drag) = self.select_drag.take() {
            if resp.dragged_by(PointerButton::Primary) {
                match drag {
                    SelectDrag::Paint { sub } => {
                        if let Some(cur_pos) = resp.interact_pointer_pos() {
                            match self.mode {
                                EditMode::Face => {
                                    if let Some(fi) = self.find_picked_face(cur_pos, rect, &basis) {
                                        if sub {
                                            self.sel_faces.remove(&fi);
                                        } else {
                                            self.sel_all = false;
                                            self.sel_faces.insert(fi);
                                        }
                                        self.sel_face = self.sel_faces.iter().next_back().copied();
                                        self.status = format!("selected {} face(s)", self.sel_faces.len());
                                    }
                                }
                                EditMode::Vertex => {
                                    if let Some(vi) = self.find_picked_vertex(cur_pos, rect, &basis) {
                                        if sub {
                                            self.sel_verts.remove(&vi);
                                        } else {
                                            self.sel_all = false;
                                            self.sel_verts.insert(vi);
                                        }
                                        self.sel_vert = self.sel_verts.iter().next_back().copied();
                                        self.status = format!("selected {} vert(s)", self.sel_verts.len());
                                    }
                                }
                                _ => {}
                            }
                        }
                        self.select_drag = Some(SelectDrag::Paint { sub });
                    }
                    SelectDrag::Box { start, cur, add, sub } => {
                        let new_cur = resp.interact_pointer_pos().unwrap_or(cur);
                        self.select_drag = Some(SelectDrag::Box { start, cur: new_cur, add, sub });
                    }
                }
            } else if let SelectDrag::Box { start, cur, add, sub } = drag {
                let box_rect = Rect::from_two_pos(start, cur);
                if box_rect.width() > 3.0 || box_rect.height() > 3.0 {
                    let cam_pos = basis.0;
                    match self.mode {
                        EditMode::Face => {
                            if !add && !sub {
                                self.sel_all = false;
                                self.sel_faces.clear();
                            } else if self.sel_all && sub {
                                self.sel_faces = (0..self.mesh.faces.len()).collect();
                                self.sel_all = false;
                            }
                            for (fi, f) in self.mesh.faces.iter().enumerate() {
                                if f.len() < 3 {
                                    continue;
                                }
                                let n = self.mesh.face_normal(fi);
                                let center = self.mesh.face_center(fi);
                                if !self.wireframe && !self.xray && n.dot(cam_pos - center) <= 0.0 {
                                    continue;
                                }
                                let hit = self
                                    .project(center, rect, &basis)
                                    .is_some_and(|(sp, _)| box_rect.contains(sp))
                                    || f.iter().any(|&vi| {
                                        self.project(self.mesh.verts[vi], rect, &basis)
                                            .is_some_and(|(sp, _)| box_rect.contains(sp))
                                    });
                                if hit {
                                    if sub {
                                        self.sel_faces.remove(&fi);
                                    } else {
                                        self.sel_faces.insert(fi);
                                    }
                                }
                            }
                            self.sel_face = self.sel_faces.iter().next_back().copied();
                            self.status = format!("selected {} face(s)", self.sel_faces.len());
                        }
                        EditMode::Vertex => {
                            if !add && !sub {
                                self.sel_all = false;
                                self.sel_verts.clear();
                            } else if self.sel_all && sub {
                                self.sel_verts = (0..self.mesh.verts.len()).collect();
                                self.sel_all = false;
                            }
                            for (vi, &v) in self.mesh.verts.iter().enumerate() {
                                if self.project(v, rect, &basis).is_some_and(|(sp, _)| box_rect.contains(sp)) {
                                    if sub {
                                        self.sel_verts.remove(&vi);
                                    } else {
                                        self.sel_verts.insert(vi);
                                    }
                                }
                            }
                            self.sel_vert = self.sel_verts.iter().next_back().copied();
                            self.status = format!("selected {} vert(s)", self.sel_verts.len());
                        }
                        _ => {}
                    }
                }
            }
        }

        // Active gizmo drag update.
        if let Some(drag) = self.gizmo_drag {
            if resp.dragged_by(PointerButton::Primary) {
                if let Some(cur_pos) = resp.interact_pointer_pos() {
                    let delta_screen = cur_pos - drag.start_screen;
                    let raw = delta_screen.dot(drag.axis_screen_dir) * drag.world_per_px;
                    let start_axis = match drag.axis {
                        0 => drag.start_center.x,
                        1 => drag.start_center.y,
                        _ => drag.start_center.z,
                    };
                    let amount = if self.snap || ctrl {
                        ((start_axis + raw) / SNAP_STEP).round() * SNAP_STEP - start_axis
                    } else {
                        raw
                    };
                    let axis_vec = match drag.axis {
                        0 => Vec3::X,
                        1 => Vec3::Y,
                        _ => Vec3::Z,
                    };
                    for &(vi, start_p) in &self.gizmo_start_verts {
                        if vi < self.mesh.verts.len() {
                            self.mesh.verts[vi] = start_p + axis_vec * amount;
                        }
                    }
                    if let Some(map) = &self.gizmo_sym {
                        let moved: HashSet<usize> = self.gizmo_start_verts.iter().map(|&(vi, _)| vi).collect();
                        map.enforce(&mut self.mesh.verts, &moved);
                    }
                    let axis_name = match drag.axis {
                        0 => "X",
                        1 => "Y",
                        _ => "Z",
                    };
                    let snap_tag = if self.snap || ctrl { " [snap]" } else { "" };
                    self.status = format!("moved along {axis_name}: {amount:+.2}{snap_tag}");
                }
            } else {
                self.gizmo_drag = None;
                self.gizmo_start_verts.clear();
                self.gizmo_sym = None;
            }
        }

        // LMB click picks face / vertex / connected part.
        if resp.clicked_by(PointerButton::Primary) {
            if let Some(click_pos) = resp.interact_pointer_pos() {
                // Ignore click right on gizmo arrow center.
                if self.hit_test_gizmo(click_pos, rect, &basis).is_none() {
                    if alt && matches!(self.mode, EditMode::Face | EditMode::Vertex) {
                        self.pick_loop(click_pos, rect, &basis, shift);
                        return;
                    }
                    match self.mode {
                        EditMode::Face => self.pick_face(click_pos, rect, &basis, shift || ctrl),
                        EditMode::Vertex => self.pick_vertex(click_pos, rect, &basis, shift || ctrl),
                        EditMode::Object => self.pick_part(click_pos, rect, &basis),
                        EditMode::Sculpt | EditMode::Paint => {}
                    }
                }
            }
        }
    }
}
