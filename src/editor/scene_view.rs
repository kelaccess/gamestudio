//! Scene viewport: shows the game texture, editor fly camera, picking, translate gizmo and
//! keyboard nudging. While the game runs, clicking (or Ctrl+1) hands the keyboard to the game.

use super::style::*;
use crate::engine::{Engine, RunState};
use crate::world::{Camera, Handle};
use egui::{Align2, Color32, Key, Pos2, Rect, Sense, Stroke};
use glam::{Mat4, Vec2, Vec3, Vec4};

struct Drag {
    axis: usize,
    handle: Handle,
    start_mouse: Pos2,
    start_pos: Vec3,
    /// screen pixels per world unit along the axis (direction * length)
    axis_px: Vec2,
}

pub struct SceneView {
    pub cam: Camera,
    pub speed: f32,
    drag: Option<Drag>,
    pub snap: f32,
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
}

fn project(vp: Mat4, rect: Rect, p: Vec3) -> Option<Pos2> {
    let c = vp * Vec4::new(p.x, p.y, p.z, 1.0);
    if c.w <= 0.001 {
        return None;
    }
    let n = c.truncate() / c.w;
    Some(egui::pos2(rect.left() + (n.x * 0.5 + 0.5) * rect.width(), rect.top() + (0.5 - n.y * 0.5) * rect.height()))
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
        Self { cam, speed: 8.0, drag: None, snap: 0.5 }
    }

    /// Which camera the renderer should use this frame.
    pub fn view_camera(&self, engine: &Engine) -> Camera {
        if engine.state == RunState::Editing {
            self.cam.clone()
        } else {
            engine.shared.borrow().world.camera.clone()
        }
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
            return;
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

        // ---- camera: RMB look, MMB pan, wheel dolly, WASD/QE fly, IJKL turn
        if resp.dragged_by(egui::PointerButton::Secondary) {
            let d = resp.drag_delta();
            self.cam.yaw -= d.x * 0.25;
            self.cam.pitch = (self.cam.pitch - d.y * 0.25).clamp(-89.0, 89.0);
        }
        if resp.dragged_by(egui::PointerButton::Middle) {
            let d = resp.drag_delta();
            let up = self.cam.right().cross(self.cam.forward());
            self.cam.pos += (-self.cam.right() * d.x + up * d.y) * 0.02 * (self.speed / 8.0);
        }
        if resp.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll != 0.0 {
                self.cam.pos += self.cam.forward() * scroll * 0.02 * self.speed;
            }
        }
        let keys_ok = (v.focused || resp.hovered() || resp.dragged_by(egui::PointerButton::Secondary)) && !v.typing;
        let mods = ui.input(|i| i.modifiers);
        if keys_ok && !mods.ctrl && !mods.alt {
            let fast = if mods.shift { 3.0 } else { 1.0 };
            let step = self.speed * fast * dt;
            let f = self.cam.forward();
            let r = self.cam.right();
            let down = |k: Key| ui.input(|i| i.key_down(k));
            if down(Key::W) {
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
            if down(Key::E) {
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
        let mut gizmo_hit: Option<(usize, Pos2, Pos2)> = None;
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
                    for i in 0..3 {
                        if let Some(es) = project(vp, rect, o + axes[i] * len) {
                            let active = self.drag.as_ref().is_some_and(|d| d.axis == i);
                            let hot = hover.is_some_and(|p| seg_dist(p, os, es) < 7.0) && self.drag.is_none();
                            let w: f32 = if active || hot { 4.0 } else { 2.5 };
                            painter.line_segment([os, es], Stroke::new(w, cols[i]));
                            painter.rect_filled(Rect::from_center_size(es, egui::vec2(8.0, 8.0)), 0.0, cols[i]);
                            if hot {
                                gizmo_hit = Some((i, os, es));
                            }
                        }
                    }
                    painter.rect_filled(Rect::from_center_size(os, egui::vec2(6.0, 6.0)), 0.0, Color32::WHITE);
                }
            }
        }
        if resp.drag_started_by(egui::PointerButton::Primary) {
            if let (Some((axis, os, es)), Some(h)) = (gizmo_hit, *v.selected) {
                let st = v.engine.shared.borrow();
                let o = st.world.world_pos(h);
                let len = (o.distance(self.cam.pos) * 0.15).max(0.3);
                let dir = Vec2::new(es.x - os.x, es.y - os.y) / len;
                let start_pos = st.world.get(h).map(|o| o.pos).unwrap_or_default();
                drop(st);
                self.drag = Some(Drag {
                    axis,
                    handle: h,
                    start_mouse: resp.interact_pointer_pos().unwrap_or(os),
                    start_pos,
                    axis_px: dir,
                });
            }
        }
        if let Some(d) = &self.drag {
            if let Some(p) = resp.interact_pointer_pos() {
                let delta = Vec2::new(p.x - d.start_mouse.x, p.y - d.start_mouse.y);
                let l2 = d.axis_px.length_squared().max(1e-4);
                let mut amount = delta.dot(d.axis_px) / l2;
                if ui.input(|i| i.modifiers.ctrl) {
                    amount = (amount / self.snap).round() * self.snap;
                }
                let mut axis = Vec3::ZERO;
                axis[d.axis] = 1.0;
                if let Some(o) = v.engine.shared.borrow_mut().world.get_mut(d.handle) {
                    o.pos = d.start_pos + axis * amount;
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
