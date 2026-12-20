//! Scene viewport: shows the game texture, editor fly camera, picking, translate gizmo and
//! keyboard nudging. While the game runs, clicking (or Ctrl+1) hands the keyboard to the game.

use super::style::*;
use crate::engine::{Engine, RunState};
use crate::world::{Camera, Handle};
use egui::{Align2, Color32, Key, Pos2, Rect, Sense, Stroke};
use glam::{Mat4, Vec2, Vec3, Vec4};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GizmoMode {
    Move,
    Rotate,
    Scale,
}

struct Drag {
    mode: GizmoMode,
    axis: usize,
    handle: Handle,
    start_mouse: Pos2,
    start_pos: Vec3,
    start_rot: Vec3,
    start_scale: Vec3,
    /// screen pixels per world unit along the axis (direction * length), or screen tangent for Rotate
    axis_px: Vec2,
}

pub struct SceneView {
    pub cam: Camera,
    pub speed: f32,
    drag: Option<Drag>,
    pub snap: f32,
    pub gizmo: GizmoMode,
    pub look_through: Option<Handle>,
    pub sensitivity: f32,
}

pub struct ViewInput<'a> {
    pub engine: &'a mut Engine,
    pub selected: &'a mut Option<Handle>,
    pub focused: bool,
    pub typing: bool,
    pub game_focus: &'a mut bool,
    pub tex: egui::TextureId,
    /// Set when the user edited something (for undo).
    pub touched: &'a mut bool,
    pub poly_counter: bool,
}

fn project(vp: Mat4, rect: Rect, p: Vec3) -> Option<Pos2> {
    let c = vp * Vec4::new(p.x, p.y, p.z, 1.0);
    if c.w <= 0.001 {
        return None;
    }
    let n = c.truncate() / c.w;
    Some(egui::pos2(rect.left() + (n.x * 0.5 + 0.5) * rect.width(), rect.top() + (0.5 - n.y * 0.5) * rect.height()))
}

fn group(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// Whole-scene totals (every object with a mesh, visible or not), bottom-left of the viewport.
fn poly_counter_overlay(ui: &egui::Ui, rect: Rect, engine: &Engine) {
    let (mut tris, mut verts, mut objs) = (0usize, 0usize, 0usize);
    {
        let st = engine.shared.borrow();
        for (_, o) in st.world.iter() {
            if let Some(m) = o.mesh.and_then(|id| st.assets.meshes.get(id)) {
                tris += m.indices.len() / 3;
                verts += m.vertices.len();
                objs += 1;
            }
        }
    }
    let text = format!("Scene  {} tris  {} verts  {} objects", group(tris), group(verts), group(objs));
    let painter = ui.painter_at(rect);
    let g = painter.layout_no_wrap(text, ui_font(14.0), TEXT());
    let r = Rect::from_min_size(egui::pos2(rect.left() + 10.0, rect.bottom() - 10.0 - g.size().y - 8.0), g.size() + egui::vec2(16.0, 8.0));
    painter.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(24, 30, 42, 170));
    painter.galley(r.center() - g.size() / 2.0, g, TEXT());
}

fn seg_dist(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_sq().max(1e-6)).clamp(0.0, 1.0);
    (a + ab * t).distance(p)
}

impl SceneView {
    pub fn new() -> Self {
        let mut cam = Camera { pos: Vec3::new(8.0, 7.0, 12.0), ..Default::default() };
        cam.look_at(Vec3::ZERO);
        Self { cam, speed: 8.0, drag: None, snap: 0.5, gizmo: GizmoMode::Move, look_through: None, sensitivity: 1.0 }
    }

    /// Which camera the renderer should use this frame.
    pub fn view_camera(&self, engine: &Engine) -> Camera {
        if engine.state == RunState::Editing {
            if let Some(h) = self.look_through {
                let st = engine.shared.borrow();
                if let Some(o) = st.world.get(h) {
                    if let Some(cd) = &o.camera {
                        let m = st.world.world_matrix(h);
                        let pos = m.w_axis.truncate();
                        let fwd = (-m.z_axis.truncate()).normalize_or(Vec3::NEG_Z);
                        let mut cam = self.cam.clone();
                        cam.pos = pos;
                        cam.look_at(pos + fwd);
                        cam.fov = cd.fov.clamp(10.0, 150.0);
                        cam.ortho = None;
                        return cam;
                    }
                }
            }
            self.cam.clone()
        } else {
            engine.shared.borrow().world.camera.clone()
        }
    }

    /// Copies the editor camera position and yaw/pitch onto a camera node.
    pub fn match_camera_to_view(&self, engine: &Engine, h: Handle) -> bool {
        let mut st = engine.shared.borrow_mut();
        let Some(o) = st.world.get_mut(h) else { return false };
        if o.camera.is_none() {
            return false;
        }
        o.pos = self.cam.pos;
        o.rot.x = self.cam.pitch;
        o.rot.y = self.cam.yaw;
        o.dirty = true;
        true
    }

    /// Drops an object straight down so its bottom rests flush on the highest surface below it (or y = 0).
    pub fn snap_to_ground(&self, engine: &Engine, h: Handle) -> bool {
        let (world_pos, obj_min_y, hit_y) = {
            let st = engine.shared.borrow();
            if !st.world.alive(h) {
                return false;
            }
            let Some(o) = st.world.get(h) else { return false };
            let m = st.world.world_matrix(h);
            let world_pos = m.w_axis.truncate();
            let obj_min_y = if let Some(md) = o.mesh.and_then(|id| st.assets.meshes.get(id)) {
                let (a, b) = (md.min, md.max);
                let mut min_y = f32::MAX;
                for i in 0..8 {
                    let c = Vec3::new(if i & 1 == 0 { a.x } else { b.x }, if i & 2 == 0 { a.y } else { b.y }, if i & 4 == 0 { a.z } else { b.z });
                    min_y = min_y.min(m.transform_point3(c).y);
                }
                min_y
            } else {
                world_pos.y - 0.5 * o.scale.y.abs()
            };

            let mats = st.world.world_matrices();
            let mut best_y: Option<f32> = None;
            for (other, oo) in st.world.iter() {
                if other == h || !oo.visible || oo.body.as_ref().is_some_and(|b| b.sensor) {
                    continue;
                }
                let Some(om) = mats[other.idx as usize] else { continue };
                let Some(md) = oo.mesh.and_then(|id| st.assets.meshes.get(id)) else { continue };
                let (a, b) = (md.min, md.max);
                let mut wmin = Vec3::splat(f32::MAX);
                let mut wmax = Vec3::splat(f32::MIN);
                for i in 0..8 {
                    let c = Vec3::new(if i & 1 == 0 { a.x } else { b.x }, if i & 2 == 0 { a.y } else { b.y }, if i & 4 == 0 { a.z } else { b.z });
                    let wc = om.transform_point3(c);
                    wmin = wmin.min(wc);
                    wmax = wmax.max(wc);
                }
                if world_pos.x >= wmin.x && world_pos.x <= wmax.x && world_pos.z >= wmin.z && world_pos.z <= wmax.z && wmax.y <= world_pos.y + 1e-4 {
                    best_y = Some(best_y.map_or(wmax.y, |y| y.max(wmax.y)));
                }
            }
            let hit_y = match best_y {
                Some(y) => y,
                None if world_pos.y >= 0.0 => 0.0,
                None => return false,
            };
            (world_pos, obj_min_y, hit_y)
        };
        let bottom_offset = world_pos.y - obj_min_y;
        let target_world_y = hit_y + bottom_offset;
        let dy = target_world_y - world_pos.y;
        let mut st = engine.shared.borrow_mut();
        let Some(o) = st.world.get_mut(h) else { return false };
        o.pos.y += dy;
        o.dirty = true;
        true
    }

    /// Points the editor camera at the whole scene from a pleasant 3/4 angle.
    pub fn frame_scene(&mut self, engine: &Engine) {
        let st = engine.shared.borrow();
        let mut min = Vec3::splat(f32::MAX);
        let mut max = Vec3::splat(f32::MIN);
        let mut any = false;
        for (h, o) in st.world.iter() {
            // skip huge things like the ground so they don't swamp the framing
            if o.scale.max_element() > 30.0 {
                continue;
            }
            let p = st.world.world_pos(h);
            let r = o.mesh.and_then(|id| st.assets.meshes.get(id)).map(|m| m.radius).unwrap_or(0.5) * o.scale.max_element();
            min = min.min(p - Vec3::splat(r));
            max = max.max(p + Vec3::splat(r));
            any = true;
        }
        if !any {
            return;
        }
        let center = (min + max) * 0.5;
        let radius = ((max - min).length() * 0.5).clamp(2.0, 60.0);
        self.cam.pos = center + Vec3::new(0.55, 0.5, 0.75).normalize() * radius * 1.9;
        self.cam.look_at(center);
    }

    pub fn frame_selected(&mut self, engine: &Engine, sel: Option<Handle>) {
        let Some(h) = sel else { return };
        let st = engine.shared.borrow();
        let Some(o) = st.world.get(h) else { return };
        let m = st.world.world_matrix(h);
        let r = o.mesh.and_then(|id| st.assets.meshes.get(id)).map(|md| md.radius).unwrap_or(0.5) * o.scale.max_element();
        let target = m.w_axis.truncate();
        let dist = (r * 3.0).max(3.0);
        self.cam.pos = target - self.cam.forward() * dist;
    }

    pub fn show(&mut self, ui: &mut egui::Ui, rect: Rect, v: ViewInput) {
        let editing = v.engine.state == RunState::Editing;
        ui.painter().image(v.tex, rect, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
        let resp = ui.interact(rect, egui::Id::new("scene_view"), Sense::click_and_drag());
        let dt = ui.input(|i| i.stable_dt).min(0.05);
        let aspect = rect.width() / rect.height().max(1.0);

        if !editing {
            // running: hand input to the game
            if resp.clicked() || resp.drag_started() {
                *v.game_focus = true;
            }
            // One short, centred pill only when it matters; a thin accent frame while the game has the keyboard.
            let label = match v.engine.state {
                RunState::Paused => Some("Paused"),
                RunState::Error => None,
                _ if *v.game_focus => None,
                _ => Some("Click to control the game"),
            };
            if *v.game_focus {
                ui.painter().rect_stroke(rect.shrink(0.5), 0.0, Stroke::new(1.0_f32, ACCENT()), egui::StrokeKind::Inside);
            }
            if let Some(label) = label {
                let g = ui.painter().layout_no_wrap(label.into(), ui_font(14.0), TEXT());
                let r = Rect::from_center_size(egui::pos2(rect.center().x, rect.bottom() - 30.0), g.size() + egui::vec2(24.0, 12.0));
                ui.painter().rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(30, 33, 39, 220));
                ui.painter().galley(r.center() - g.size() / 2.0, g, TEXT());
            }
            if v.poly_counter {
                poly_counter_overlay(ui, rect, v.engine);
            }
            return;
        }

        // ---- look-through camera sync (before rendering/controls)
        let mut looking_name: Option<String> = None;
        if let Some(h) = self.look_through {
            let st = v.engine.shared.borrow();
            if let Some(o) = st.world.get(h) {
                if let Some(cd) = &o.camera {
                    let m = st.world.world_matrix(h);
                    let pos = m.w_axis.truncate();
                    let fwd = (-m.z_axis.truncate()).normalize_or(Vec3::NEG_Z);
                    self.cam.pos = pos;
                    self.cam.look_at(pos + fwd);
                    self.cam.fov = cd.fov.clamp(10.0, 150.0);
                    self.cam.ortho = None;
                    looking_name = Some(o.name.clone());
                } else {
                    drop(st);
                    self.look_through = None;
                }
            } else {
                drop(st);
                self.look_through = None;
            }
        }

        let vp = self.cam.view_proj(aspect);
        if resp.clicked() || resp.secondary_clicked() || resp.drag_started() {
            // Release any focused text field so WASD goes to the camera, not into the code.
            ui.ctx().memory_mut(|m| {
                if let Some(id) = m.focused() {
                    m.surrender_focus(id);
                }
            });
        }

        let mods = ui.input(|i| i.modifiers);
        let rmb = resp.dragged_by(egui::PointerButton::Secondary);
        let not_typing = !v.typing && !typing(ui.ctx());

        // ---- gizmo mode shortcuts (W/E/R) and Esc to exit look-through
        if self.look_through.is_some() && not_typing && ui.input(|i| i.key_pressed(Key::Escape)) {
            self.look_through = None;
            looking_name = None;
        }
        if (v.focused || resp.hovered()) && !rmb && not_typing && !mods.ctrl && !mods.alt {
            if ui.input(|i| i.key_pressed(Key::W)) {
                self.gizmo = GizmoMode::Move;
            }
            if ui.input(|i| i.key_pressed(Key::E)) {
                self.gizmo = GizmoMode::Rotate;
            }
            if ui.input(|i| i.key_pressed(Key::R)) {
                self.gizmo = GizmoMode::Scale;
            }
        }

        // ---- camera: RMB look, MMB pan, wheel dolly, WASD/QE fly, IJKL turn
        let sens = self.sensitivity.clamp(0.1, 4.0);
        let cam_before = (self.cam.pos, self.cam.yaw, self.cam.pitch);
        if rmb {
            let d = resp.drag_delta();
            self.cam.yaw -= d.x * 0.25 * sens;
            self.cam.pitch = (self.cam.pitch - d.y * 0.25 * sens).clamp(-89.0, 89.0);
        }
        if resp.dragged_by(egui::PointerButton::Middle) {
            let d = resp.drag_delta();
            let up = self.cam.right().cross(self.cam.forward());
            self.cam.pos += (-self.cam.right() * d.x + up * d.y) * 0.02 * sens * (self.speed / 8.0);
        }
        if resp.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll != 0.0 {
                self.cam.pos += self.cam.forward() * scroll * 0.02 * self.speed;
            }
        }
        let keys_ok = (v.focused || resp.hovered() || rmb) && not_typing;
        if keys_ok && !mods.ctrl && !mods.alt {
            let fast = if mods.shift { 3.0 } else { 1.0 };
            let step = self.speed * fast * dt;
            let f = self.cam.forward();
            let r = self.cam.right();
            let down = |k: Key| ui.input(|i| i.key_down(k));
            if rmb && down(Key::W) {
                self.cam.pos += f * step;
            }
            if down(Key::S) {
                self.cam.pos -= f * step;
            }
            if down(Key::A) {
                self.cam.pos -= r * step;
            }
            if down(Key::D) {
                self.cam.pos += r * step;
            }
            if rmb && down(Key::E) {
                self.cam.pos += Vec3::Y * step;
            }
            if down(Key::Q) {
                self.cam.pos -= Vec3::Y * step;
            }
            if down(Key::J) {
                self.cam.yaw += 90.0 * dt * fast;
            }
            if down(Key::L) {
                self.cam.yaw -= 90.0 * dt * fast;
            }
            if down(Key::I) {
                self.cam.pitch = (self.cam.pitch + 70.0 * dt * fast).min(89.0);
            }
            if down(Key::K) {
                self.cam.pitch = (self.cam.pitch - 70.0 * dt * fast).max(-89.0);
            }
        }
        if let Some(h) = self.look_through {
            if self.cam.pos != cam_before.0 || self.cam.yaw != cam_before.1 || self.cam.pitch != cam_before.2 {
                if let Some(o) = v.engine.shared.borrow_mut().world.get_mut(h) {
                    if o.camera.is_some() {
                        o.pos = self.cam.pos;
                        o.rot.x = self.cam.pitch;
                        o.rot.y = self.cam.yaw;
                        o.dirty = true;
                        *v.touched = true;
                    }
                }
            }
        }

        // ---- keyboard nudge of the selection: arrows X/Z, PgUp/PgDn Y, Ctrl+Left/Right rotate
        if v.focused && !v.typing {
            if let Some(h) = *v.selected {
                let step = if mods.shift { 0.1 } else { self.snap };
                let mut d = Vec3::ZERO;
                let mut rot = 0.0;
                let pressed = |k: Key| ui.input(|i| i.key_pressed(k));
                if mods.ctrl {
                    if pressed(Key::ArrowLeft) {
                        rot = 15.0;
                    }
                    if pressed(Key::ArrowRight) {
                        rot = -15.0;
                    }
                } else {
                    // arrows follow the camera's facing, snapped to the nearest world axis
                    let f = self.cam.forward();
                    let fwd = if f.x.abs() > f.z.abs() { Vec3::new(f.x.signum(), 0.0, 0.0) } else { Vec3::new(0.0, 0.0, f.z.signum()) };
                    let right = Vec3::new(-fwd.z, 0.0, fwd.x);
                    if pressed(Key::ArrowUp) {
                        d += fwd * step;
                    }
                    if pressed(Key::ArrowDown) {
                        d -= fwd * step;
                    }
                    if pressed(Key::ArrowRight) {
                        d += right * step;
                    }
                    if pressed(Key::ArrowLeft) {
                        d -= right * step;
                    }
                    if pressed(Key::PageUp) {
                        d.y += step;
                    }
                    if pressed(Key::PageDown) {
                        d.y -= step;
                    }
                }
                if d != Vec3::ZERO || rot != 0.0 {
                    if let Some(o) = v.engine.shared.borrow_mut().world.get_mut(h) {
                        o.pos += d;
                        o.rot.y += rot;
                        o.dirty = true;
                    }
                    *v.touched = true;
                }
            }
        }

        // ---- invisible objects, trigger zones, and cameras (only while editing)
        let painter = ui.painter_at(rect);
        if v.engine.state == RunState::Editing {
            let st = v.engine.shared.borrow();
            let mats = st.world.world_matrices();
            let active_cam = st.world.active_camera_handle();
            for (h, o) in st.world.iter() {
                let Some(m) = mats[h.idx as usize] else { continue };
                let sel = *v.selected == Some(h);
                if let Some(cam) = &o.camera {
                    if self.look_through != Some(h) {
                        let is_active = active_cam == Some(h);
                        let col = if sel || is_active {
                            Color32::from_rgb(86, 214, 255)
                        } else if cam.active {
                            Color32::from_rgb(130, 175, 210)
                        } else {
                            Color32::from_rgb(110, 115, 130)
                        };
                        let w: f32 = if sel { 2.0 } else { 1.2 };
                        let o_pt = m.transform_point3(Vec3::ZERO);
                        let hh = (cam.fov.clamp(20.0, 120.0).to_radians() * 0.5).tan() * 0.7;
                        let hw = hh * 1.4;
                        let d = -1.1;
                        let c = [
                            m.transform_point3(Vec3::new(-hw, -hh, d)),
                            m.transform_point3(Vec3::new(hw, -hh, d)),
                            m.transform_point3(Vec3::new(hw, hh, d)),
                            m.transform_point3(Vec3::new(-hw, hh, d)),
                        ];
                        if let Some(op) = project(vp, rect, o_pt) {
                            for pt in c {
                                if let Some(cp) = project(vp, rect, pt) {
                                    painter.line_segment([op, cp], Stroke::new(w, col));
                                }
                            }
                        }
                        for (i, j) in [(0, 1), (1, 2), (2, 3), (3, 0)] {
                            if let (Some(p), Some(q)) = (project(vp, rect, c[i]), project(vp, rect, c[j])) {
                                painter.line_segment([p, q], Stroke::new(w, col));
                            }
                        }
                    }
                }
                let sensor = o.body.as_ref().is_some_and(|b| b.sensor);
                if o.visible && !sensor {
                    continue;
                }
                let Some(md) = o.mesh.and_then(|id| st.assets.meshes.get(id)) else { continue };
                let (a, b) = (md.min, md.max);
                let corner = |i: usize| m.transform_point3(Vec3::new(if i & 1 == 0 { a.x } else { b.x }, if i & 2 == 0 { a.y } else { b.y }, if i & 4 == 0 { a.z } else { b.z }));
                let col = if sensor { Color32::from_rgb(255, 204, 51) } else { Color32::from_rgb(160, 170, 190) };
                let col = if sel { col } else { col.gamma_multiply(0.7) };
                let w: f32 = if sel { 2.0 } else { 1.0 };
                for (i, j) in [(0, 1), (2, 3), (4, 5), (6, 7), (0, 2), (1, 3), (4, 6), (5, 7), (0, 4), (1, 5), (2, 6), (3, 7)] {
                    if let (Some(p), Some(q)) = (project(vp, rect, corner(i)), project(vp, rect, corner(j))) {
                        // dashed: trigger zones are not solid
                        let n = ((q - p).length() / 8.0).ceil().max(1.0) as usize;
                        for k in (0..n).step_by(2) {
                            let t0 = k as f32 / n as f32;
                            let t1 = ((k + 1) as f32 / n as f32).min(1.0);
                            painter.line_segment([p + (q - p) * t0, p + (q - p) * t1], Stroke::new(w, col));
                        }
                    }
                }
            }
        }

        // ---- gizmo
        let draw_mode = self.drag.as_ref().map(|d| d.mode).unwrap_or(self.gizmo);
        let mut gizmo_hit: Option<(usize, Pos2, Vec2)> = None;
        let mut origin_screen = None;
        if let Some(h) = *v.selected {
            let st = v.engine.shared.borrow();
            if st.world.alive(h) {
                let m = st.world.world_matrix(h);
                let o = m.w_axis.truncate();
                let len = (o.distance(self.cam.pos) * 0.15).max(0.3);
                if let Some(os) = project(vp, rect, o) {
                    origin_screen = Some(os);
                    let cols = AXIS;
                    let axes = [Vec3::X, Vec3::Y, Vec3::Z];
                    let hover = resp.hover_pos();
                    match draw_mode {
                        GizmoMode::Move | GizmoMode::Scale => {
                            let tip_size = if draw_mode == GizmoMode::Scale { egui::vec2(10.0, 10.0) } else { egui::vec2(8.0, 8.0) };
                            for i in 0..3 {
                                if let Some(es) = project(vp, rect, o + axes[i] * len) {
                                    let active = self.drag.as_ref().is_some_and(|d| d.axis == i);
                                    let hot = hover.is_some_and(|p| seg_dist(p, os, es) < 7.0) && self.drag.is_none();
                                    let w: f32 = if active || hot { 4.0 } else { 2.5 };
                                    painter.line_segment([os, es], Stroke::new(w, cols[i]));
                                    painter.rect_filled(Rect::from_center_size(es, tip_size), 0.0, cols[i]);
                                    if hot {
                                        let dir = Vec2::new(es.x - os.x, es.y - os.y) / len;
                                        gizmo_hit = Some((i, os, dir));
                                    }
                                }
                            }
                            painter.rect_filled(Rect::from_center_size(os, egui::vec2(6.0, 6.0)), 0.0, Color32::WHITE);
                        }
                        GizmoMode::Rotate => {
                            const SEGS: usize = 24;
                            let mut ring_pts = [[None; SEGS]; 3];
                            let mut best_dist = 7.0_f32;
                            for i in 0..3 {
                                let (u, v_ax) = match i {
                                    0 => (Vec3::Y, Vec3::Z),
                                    1 => (Vec3::X, Vec3::Z),
                                    _ => (Vec3::X, Vec3::Y),
                                };
                                for (k, slot) in ring_pts[i].iter_mut().enumerate() {
                                    let a = (k as f32 / SEGS as f32) * std::f32::consts::TAU;
                                    *slot = project(vp, rect, o + (u * a.cos() + v_ax * a.sin()) * len);
                                }
                                if self.drag.is_none() {
                                    if let Some(hp) = hover {
                                        for k in 0..SEGS {
                                            if let (Some(p0), Some(p1)) = (ring_pts[i][k], ring_pts[i][(k + 1) % SEGS]) {
                                                let dist = seg_dist(hp, p0, p1);
                                                if dist < best_dist {
                                                    best_dist = dist;
                                                    let t = Vec2::new(p1.x - p0.x, p1.y - p0.y).normalize_or(Vec2::X);
                                                    gizmo_hit = Some((i, os, t));
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            for i in 0..3 {
                                let active = self.drag.as_ref().is_some_and(|d| d.axis == i);
                                let hot = gizmo_hit.is_some_and(|(a, _, _)| a == i);
                                let w: f32 = if active || hot { 4.0 } else { 2.0 };
                                for k in 0..SEGS {
                                    if let (Some(p0), Some(p1)) = (ring_pts[i][k], ring_pts[i][(k + 1) % SEGS]) {
                                        painter.line_segment([p0, p1], Stroke::new(w, cols[i]));
                                    }
                                }
                            }
                            painter.rect_filled(Rect::from_center_size(os, egui::vec2(5.0, 5.0)), 0.0, Color32::WHITE);
                        }
                    }
                }
            }
        }
        if resp.drag_started_by(egui::PointerButton::Primary) {
            if let (Some((axis, os, axis_px)), Some(h)) = (gizmo_hit, *v.selected) {
                let st = v.engine.shared.borrow();
                let (start_pos, start_rot, start_scale) = st
                    .world
                    .get(h)
                    .map(|o| (o.pos, o.rot, o.scale))
                    .unwrap_or((Vec3::ZERO, Vec3::ZERO, Vec3::ONE));
                drop(st);
                self.drag = Some(Drag {
                    mode: draw_mode,
                    axis,
                    handle: h,
                    start_mouse: resp.interact_pointer_pos().unwrap_or(os),
                    start_pos,
                    start_rot,
                    start_scale,
                    axis_px,
                });
            }
        }
        if let Some(d) = &self.drag {
            if let Some(p) = resp.interact_pointer_pos() {
                let delta = Vec2::new(p.x - d.start_mouse.x, p.y - d.start_mouse.y);
                let ctrl = ui.input(|i| i.modifiers.ctrl);
                if let Some(o) = v.engine.shared.borrow_mut().world.get_mut(d.handle) {
                    match d.mode {
                        GizmoMode::Move => {
                            let l2 = d.axis_px.length_squared().max(1e-4);
                            let mut amount = delta.dot(d.axis_px) / l2;
                            if ctrl {
                                amount = (amount / self.snap).round() * self.snap;
                            }
                            let mut axis = Vec3::ZERO;
                            axis[d.axis] = 1.0;
                            o.pos = d.start_pos + axis * amount;
                        }
                        GizmoMode::Rotate => {
                            let mut deg = delta.dot(d.axis_px) * 0.6;
                            if ctrl {
                                deg = (deg / 15.0).round() * 15.0;
                            }
                            let mut rot = d.start_rot;
                            rot[d.axis] += deg;
                            o.rot = rot;
                        }
                        GizmoMode::Scale => {
                            let l2 = d.axis_px.length_squared().max(1e-4);
                            let amount = delta.dot(d.axis_px) / l2;
                            let mut s = d.start_scale[d.axis] + amount;
                            if ctrl {
                                s = (s / 0.25).round() * 0.25;
                            }
                            let mut scale = d.start_scale;
                            scale[d.axis] = s.max(0.05);
                            o.scale = scale;
                        }
                    }
                    o.dirty = true;
                }
                *v.touched = true;
            }
            if !resp.dragged() {
                self.drag = None;
            }
        }

        // ---- picking
        if resp.clicked() && gizmo_hit.is_none() {
            if let Some(p) = resp.interact_pointer_pos() {
                *v.selected = self.pick(v.engine, vp, rect, p);
            }
        }

        if let (Some(h), Some(os)) = (*v.selected, origin_screen) {
            if let Some(o) = v.engine.shared.borrow().world.get(h) {
                painter.text(os + egui::vec2(10.0, -12.0), Align2::LEFT_BOTTOM, &o.name, ui_font(13.0), Color32::WHITE);
            }
        }

        if v.poly_counter {
            poly_counter_overlay(ui, rect, v.engine);
        }

        if let Some(name) = looking_name {
            let text = format!("LOOKING THROUGH: {name} (Esc to exit)");
            let g = painter.layout_no_wrap(text, ui_font(13.0), TEXT());
            let r = Rect::from_center_size(egui::pos2(rect.center().x, rect.top() + 20.0), g.size() + egui::vec2(24.0, 10.0));
            painter.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(24, 30, 42, 225));
            painter.rect_stroke(r, 0.0, Stroke::new(1.0_f32, ACCENT()), egui::StrokeKind::Inside);
            painter.galley(r.center() - g.size() / 2.0, g, TEXT());
        }
    }

    fn pick(&self, engine: &Engine, vp: Mat4, rect: Rect, p: Pos2) -> Option<Handle> {
        let nx = (p.x - rect.left()) / rect.width() * 2.0 - 1.0;
        let ny = 1.0 - (p.y - rect.top()) / rect.height() * 2.0;
        let inv = vp.inverse();
        let a = inv * Vec4::new(nx, ny, 0.0, 1.0);
        let b = inv * Vec4::new(nx, ny, 1.0, 1.0);
        let ro = a.truncate() / a.w;
        let rd = (b.truncate() / b.w - ro).normalize();
        let st = engine.shared.borrow();
        let mats = st.world.world_matrices();
        let mut best: Option<(f32, Handle)> = None;
        for (h, o) in st.world.iter() {
            let Some(m) = mats[h.idx as usize] else { continue };
            let (min, max) = match o.mesh.and_then(|id| st.assets.meshes.get(id)) {
                Some(md) => (md.min, md.max),
                None => (Vec3::splat(-0.3), Vec3::splat(0.3)),
            };
            let inv_m = m.inverse();
            let lo = inv_m.transform_point3(ro);
            let ld = inv_m.transform_vector3(rd);
            let mut t0 = f32::MIN;
            let mut t1 = f32::MAX;
            let mut ok = true;
            for i in 0..3 {
                if ld[i].abs() < 1e-8 {
                    if lo[i] < min[i] || lo[i] > max[i] {
                        ok = false;
                        break;
                    }
                } else {
                    let ta = (min[i] - lo[i]) / ld[i];
                    let tb = (max[i] - lo[i]) / ld[i];
                    t0 = t0.max(ta.min(tb));
                    t1 = t1.min(ta.max(tb));
                }
            }
            if !ok || t1 < t0.max(0.0) {
                continue;
            }
            let hit_local = lo + ld * t0.max(0.0);
            let dist = m.transform_point3(hit_local).distance(ro);
            if best.is_none_or(|(d, _)| dist < d) {
                best = Some((dist, h));
            }
        }
        best.map(|(_, h)| h)
    }
}
