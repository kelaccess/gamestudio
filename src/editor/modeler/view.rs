//! Camera and the software-rasterized pixel viewport.

use super::*;

impl Modeler {
    pub(super) fn camera_basis(&self) -> (Vec3, Vec3, Vec3, Vec3) {
        let cp = self.pitch.cos();
        let cam_pos =
            self.target + vec3(cp * self.yaw.sin(), self.pitch.sin(), cp * self.yaw.cos()) * self.dist;
        let forward = (self.target - cam_pos).normalize_or_zero();
        let right = forward.cross(Vec3::Y).normalize_or_zero();
        let up = right.cross(forward).normalize_or_zero();
        (cam_pos, forward, right, up)
    }

    pub(super) fn project(&self, p: Vec3, rect: Rect, basis: &(Vec3, Vec3, Vec3, Vec3)) -> Option<(Pos2, f32)> {
        let (cam_pos, forward, right, up) = *basis;
        let rel = p - cam_pos;
        let z = rel.dot(forward);
        if z <= 0.05 {
            return None;
        }
        let x = rel.dot(right);
        let y = rel.dot(up);
        let focal = rect.width().min(rect.height()) * 0.95;
        let c = rect.center();
        Some((Pos2::new(c.x + (x / z) * focal, c.y - (y / z) * focal), z))
    }

    pub(super) fn draw_viewport(&mut self, ui: &egui::Ui, rect: Rect, pixel_size: f32) {
        let painter = ui.painter().with_clip_rect(rect);
        let basis = self.camera_basis();

        let px = pixel_size.max(1.0);
        let rw = (rect.width() / px).round().clamp(64.0, 960.0) as usize;
        let rh = (rect.height() / px).round().clamp(48.0, 540.0) as usize;
        let scale_x = rw as f32 / rect.width().max(1.0);
        let scale_y = rh as f32 / rect.height().max(1.0);
        let to_buf = |sp: Pos2, z: f32| -> (f32, f32, f32) {
            ((sp.x - rect.min.x) * scale_x, (sp.y - rect.min.y) * scale_y, z)
        };

        let mut buf = SoftBuf::new(rw, rh, BG());

        // Ground grid.
        let grid_col = with_alpha(DIM(), 95);
        let grid_half = 4;
        for i in -grid_half..=grid_half {
            let k = i as f32 * 0.5;
            let a = vec3(k, 0.0, -grid_half as f32 * 0.5);
            let b = vec3(k, 0.0, grid_half as f32 * 0.5);
            if let (Some((pa, za)), Some((pb, zb))) =
                (self.project(a, rect, &basis), self.project(b, rect, &basis))
            {
                let ba = to_buf(pa, za);
                let bb = to_buf(pb, zb);
                if let Some((ca, cb)) = clip_line_2d((ba.0, ba.1), (bb.0, bb.1), rw as f32 - 1.0, rh as f32 - 1.0) {
                    buf.line_blend(ca.0.round() as i32, ca.1.round() as i32, cb.0.round() as i32, cb.1.round() as i32, grid_col);
                }
            }
            let c = vec3(-grid_half as f32 * 0.5, 0.0, k);
            let d = vec3(grid_half as f32 * 0.5, 0.0, k);
            if let (Some((pc, zc)), Some((pd, zd))) =
                (self.project(c, rect, &basis), self.project(d, rect, &basis))
            {
                let bc = to_buf(pc, zc);
                let bd = to_buf(pd, zd);
                if let Some((ca, cb)) = clip_line_2d((bc.0, bc.1), (bd.0, bd.1), rw as f32 - 1.0, rh as f32 - 1.0) {
                    buf.line_blend(ca.0.round() as i32, ca.1.round() as i32, cb.0.round() as i32, cb.1.round() as i32, grid_col);
                }
            }
        }

        // World origin RGB axes.
        let axis_len = 1.2_f32;
        for (dir, col) in [
            (vec3(axis_len, 0.0, 0.0), with_alpha(AXIS[0], 175)),
            (vec3(0.0, axis_len, 0.0), with_alpha(AXIS[1], 175)),
            (vec3(0.0, 0.0, axis_len), with_alpha(AXIS[2], 175)),
        ] {
            if let (Some((po, zo)), Some((pe, ze))) =
                (self.project(Vec3::ZERO, rect, &basis), self.project(dir, rect, &basis))
            {
                let bo = to_buf(po, zo);
                let be = to_buf(pe, ze);
                if let Some((ca, cb)) = clip_line_2d((bo.0, bo.1), (be.0, be.1), rw as f32 - 1.0, rh as f32 - 1.0) {
                    buf.line_blend(ca.0.round() as i32, ca.1.round() as i32, cb.0.round() as i32, cb.1.round() as i32, col);
                }
            }
        }

        // Highlighted connected part faces in Object/Part mode.
        let part_set: HashSet<usize> = if self.mode == EditMode::Object {
            self.sel_face
                .filter(|&fi| fi < self.mesh.faces.len())
                .map(|fi| self.mesh.connected_faces(fi).into_iter().collect())
                .unwrap_or_default()
        } else {
            HashSet::new()
        };

        // Rasterize Z-buffered shaded faces and 1px Bresenham edges.
        let cam_pos = basis.0;
        let light_dir = vec3(0.55, 0.85, 0.6).normalize();
        let base_col = SOFT();
        let edge_col = BORDER();

        for (fi, f) in self.mesh.faces.iter().enumerate() {
            if f.len() < 3 {
                continue;
            }
            let n = self.mesh.face_normal(fi);
            let center = self.mesh.face_center(fi);
            if !self.wireframe && n.dot(cam_pos - center) <= 0.0 {
                continue;
            }
            let mut pts = Vec::with_capacity(f.len());
            let mut ok = true;
            for &vi in f {
                if let Some((sp, z)) = self.project(self.mesh.verts[vi], rect, &basis) {
                    pts.push(to_buf(sp, z));
                } else {
                    ok = false;
                    break;
                }
            }
            if !ok {
                continue;
            }

            let selected = self.sel_all
                || (self.mode == EditMode::Face && (self.sel_faces.contains(&fi) || self.sel_face == Some(fi)))
                || (self.mode == EditMode::Object && part_set.contains(&fi));

            if self.wireframe {
                let col = if selected { ACCENT() } else { TEXT() };
                let count = pts.len();
                for i in 0..count {
                    let a = pts[i];
                    let b = pts[(i + 1) % count];
                    if let Some((ca, cb)) = clip_line_depth(a, b, rw as f32 - 1.0, rh as f32 - 1.0) {
                        buf.line_depth(ca, cb, 0.002, col);
                    }
                }
            } else {
                let shade = 0.35 + 0.65 * n.dot(light_dir).max(0.0);
                let fill = if selected {
                    scale_color(ACCENT(), shade.max(0.55))
                } else {
                    scale_color(base_col, shade)
                };
                let tint = if selected { Some((ACCENT(), 0.5_f32)) } else { None };
                if !self.draw_painted_face(&mut buf, fi, &pts, shade, tint) {
                    for i in 1..(pts.len() - 1) {
                        buf.fill_triangle(pts[0], pts[i], pts[i + 1], fill);
                    }
                }
                let paint_sel = self.mode == EditMode::Paint && self.sel_faces.contains(&fi);
                let e_col = if selected || paint_sel { ACCENT() } else { edge_col };
                let e_bias = if selected || paint_sel { 0.01 } else { 0.004 };
                let count = pts.len();
                for i in 0..count {
                    let a = pts[i];
                    let b = pts[(i + 1) % count];
                    if let Some((ca, cb)) = clip_line_depth(a, b, rw as f32 - 1.0, rh as f32 - 1.0) {
                        buf.line_depth(ca, cb, e_bias, e_col);
                    }
                }
            }
        }

        // Pixelated vertex dots in Vertex mode (stamped directly into SoftBuf).
        if self.mode == EditMode::Vertex {
            let border = BORDER();
            for (vi, &v) in self.mesh.verts.iter().enumerate() {
                if let Some((sp, z)) = self.project(v, rect, &basis) {
                    let (bx, by, bz) = to_buf(sp, z);
                    let selected = self.sel_all || self.sel_verts.contains(&vi) || self.sel_vert == Some(vi);
                    let half = if selected { 2 } else { 1 };
                    let fill = if selected { CYAN() } else { TEXT() };
                    buf.draw_pixel_dot(bx.round() as i32, by.round() as i32, bz, half, fill, border);
                }
            }
        }

        // Upload low-res buffer with nearest-neighbor sampling and paint across viewport rect.
        let img = buf.into_color_image();
        let ctx = ui.ctx();
        let tex_id = match &mut self.tex {
            Some(tex) => {
                tex.set(img, egui::TextureOptions::NEAREST);
                tex.id()
            }
            None => {
                let tex = ctx.load_texture("modeler_vp", img, egui::TextureOptions::NEAREST);
                let id = tex.id();
                self.tex = Some(tex);
                id
            }
        };
        painter.image(
            tex_id,
            rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
        painter.rect_stroke(rect, CornerRadius::ZERO, Stroke::new(1.0_f32, BORDER()), StrokeKind::Inside);

        // Marquee box selection overlay (Blender Box select).
        if let Some(SelectDrag::Box { start, cur, add, sub }) = self.select_drag {
            let box_rect = Rect::from_two_pos(start, cur);
            let stroke_w = if pico() { 2.0_f32 } else { 1.0_f32 };
            let col = if sub { RED() } else if add { GREEN() } else { ACCENT() };
            painter.rect_filled(box_rect, CornerRadius::ZERO, with_alpha(col, 40));
            painter.rect_stroke(box_rect, CornerRadius::ZERO, Stroke::new(stroke_w, col), StrokeKind::Inside);
        }

        self.draw_knife_overlay(&painter, rect, &basis);

        // Live sculpt / paint-select brush ring.
        if let Some(hp) = self.last_hover_pos {
            if self.mode == EditMode::Sculpt {
                let (shift, ctrl) = ui.input(|i| (i.modifiers.shift, i.modifiers.ctrl || i.modifiers.command));
                let col = if shift { CYAN() } else if ctrl { RED() } else { ACCENT() };
                painter.circle_stroke(hp, self.sculpt_radius, Stroke::new(1.5_f32, with_alpha(col, 210)));
                painter.circle_filled(hp, 2.0_f32, col);
            } else if self.mode == EditMode::Paint {
                self.draw_paint_overlay(ui, &painter, rect, &basis);
            } else if self.select_tool == SelectTool::Paint && matches!(self.mode, EditMode::Face | EditMode::Vertex) {
                painter.circle_stroke(hp, 14.0_f32, Stroke::new(1.0_f32, with_alpha(ACCENT(), 190)));
            }
        }

        if self.bevel.is_some() {
            if let Some(hp) = self.last_hover_pos {
                let center = self.bevel_center_screen(rect, &basis);
                painter.extend(Shape::dashed_line(&[center, hp], Stroke::new(1.5_f32, with_alpha(ACCENT(), 200)), 6.0, 4.0));
                painter.circle_filled(center, 3.0_f32, ACCENT());
                painter.text(
                    hp + Vec2::new(14.0, -14.0),
                    Align2::LEFT_BOTTOM,
                    format!("Bevel {:.3}  depth {:.1}", self.bevel_width, self.bevel_depth),
                    mono_font(),
                    ACCENT(),
                );
            }
        }

        // Draw 3D axis move gizmo at selection center.
        if let Some(origin) = self.selection_center().filter(|_| self.knife.is_none()) {
            if let Some((po, _)) = self.project(origin, rect, &basis) {
                let len = self.gizmo_length();
                let active_axis = self.gizmo_drag.map(|d| d.axis).or(self.hovered_gizmo_axis);
                for (axis, dir, col, label) in self.gizmo_axes() {
                    if let Some((pe, _)) = self.project(origin + dir * len, rect, &basis) {
                        let is_hot = active_axis == Some(axis);
                        let draw_col = if is_hot { Color32::WHITE } else { col };
                        let width = if is_hot { 3.5_f32 } else { 2.5_f32 };
                        painter.line_segment([po, pe], Stroke::new(width, draw_col));

                        let sdir = pe - po;
                        let slen = sdir.length();
                        if slen > 4.0 {
                            let u = sdir / slen;
                            let perp = Vec2::new(-u.y, u.x);
                            let tip_base = pe - u * 10.0;
                            let head = vec![pe, tip_base + perp * 4.5, tip_base - perp * 4.5];
                            painter.add(Shape::convex_polygon(head, draw_col, Stroke::NONE));
                            painter.text(
                                pe + u * 12.0,
                                Align2::CENTER_CENTER,
                                label,
                                ui_font(),
                                draw_col,
                            );
                        }
                    }
                }
                painter.circle_filled(po, 3.5_f32, Color32::WHITE);
                painter.circle_stroke(po, 3.5_f32, Stroke::new(1.0_f32, BORDER()));
            }
        }
    }
}

/// Fraction of the depth subtracted from edge lines so they win against the coplanar faces they border.
pub(super) const EDGE_DEPTH_BIAS: f32 = 0.008;

pub(super) struct SoftBuf {
    w: usize,
    h: usize,
    pixels: Vec<Color32>,
    depth: Vec<f32>,
}

impl SoftBuf {
    pub(super) fn new(w: usize, h: usize, clear: Color32) -> Self {
        let n = w * h;
        Self {
            w,
            h,
            pixels: vec![clear; n],
            depth: vec![f32::INFINITY; n],
        }
    }

    #[inline]
    pub(super) fn blend_pixel(&mut self, x: i32, y: i32, col: Color32) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            let idx = y as usize * self.w + x as usize;
            let dst = self.pixels[idx];
            let a = col.a() as u32;
            let inv = 255 - a;
            let r = ((col.r() as u32 * a + dst.r() as u32 * inv) / 255) as u8;
            let g = ((col.g() as u32 * a + dst.g() as u32 * inv) / 255) as u8;
            let b = ((col.b() as u32 * a + dst.b() as u32 * inv) / 255) as u8;
            self.pixels[idx] = Color32::from_rgb(r, g, b);
        }
    }

    #[inline]
    pub(super) fn set_pixel_depth(&mut self, x: i32, y: i32, z: f32, col: Color32) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            let idx = y as usize * self.w + x as usize;
            if z < self.depth[idx] {
                self.depth[idx] = z;
                self.pixels[idx] = col;
            }
        }
    }

    /// 1px Bresenham line blended over the buffer (for ground grid and axes).
    pub(super) fn line_blend(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, col: Color32) {
        let mut x = x0;
        let mut y = y0;
        let dx = (x1 - x0).abs();
        let dy = -(y1 - y0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;
        loop {
            self.blend_pixel(x, y, col);
            if x == x1 && y == y1 {
                break;
            }
            let e2 = err * 2;
            if e2 >= dy {
                if x == x1 {
                    break;
                }
                err += dy;
                x += sx;
            }
            if e2 <= dx {
                if y == y1 {
                    break;
                }
                err += dx;
                y += sy;
            }
        }
    }

    /// 1px Bresenham line with Z-buffer test. The bias is `bias` plus a share of the depth itself:
    /// Bresenham lands up to a pixel away from the exact edge, and the face plane's depth changes by
    /// a depth-proportional amount per pixel, so a fixed bias lets neighbouring coplanar faces
    /// overwrite parts of the line (broken dashes).
    pub(super) fn line_depth(&mut self, a: (f32, f32, f32), b: (f32, f32, f32), bias: f32, col: Color32) {
        let x0 = a.0.round() as i32;
        let y0 = a.1.round() as i32;
        let x1 = b.0.round() as i32;
        let y1 = b.1.round() as i32;
        let steps = (x1 - x0).abs().max((y1 - y0).abs());
        let mut x = x0;
        let mut y = y0;
        let dx = (x1 - x0).abs();
        let dy = -(y1 - y0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;
        let mut step = 0i32;
        loop {
            let t = if steps > 0 { step as f32 / steps as f32 } else { 0.0 };
            let z = a.2 + (b.2 - a.2) * t;
            let z = z - bias - z * EDGE_DEPTH_BIAS;
            self.set_pixel_depth(x, y, z, col);
            if x == x1 && y == y1 {
                break;
            }
            let e2 = err * 2;
            if e2 >= dy {
                if x == x1 {
                    break;
                }
                err += dy;
                x += sx;
            }
            if e2 <= dx {
                if y == y1 {
                    break;
                }
                err += dx;
                y += sy;
            }
            step += 1;
        }
    }

    /// Z-buffered flat-shaded triangle using perspective-correct 1/z interpolation.
    pub(super) fn fill_triangle(&mut self, v0: (f32, f32, f32), v1: (f32, f32, f32), v2: (f32, f32, f32), col: Color32) {
        let min_x = v0.0.min(v1.0).min(v2.0).floor().max(0.0) as i32;
        let max_x = v0.0.max(v1.0).max(v2.0).ceil().min(self.w.saturating_sub(1) as f32) as i32;
        let min_y = v0.1.min(v1.1).min(v2.1).floor().max(0.0) as i32;
        let max_y = v0.1.max(v1.1).max(v2.1).ceil().min(self.h.saturating_sub(1) as f32) as i32;
        if min_x > max_x || min_y > max_y {
            return;
        }

        let area = (v1.0 - v0.0) * (v2.1 - v0.1) - (v2.0 - v0.0) * (v1.1 - v0.1);
        if area.abs() < 1e-4 {
            return;
        }
        let inv_area = 1.0 / area;

        let iz0 = 1.0 / v0.2.max(0.05);
        let iz1 = 1.0 / v1.2.max(0.05);
        let iz2 = 1.0 / v2.2.max(0.05);

        for y in min_y..=max_y {
            let py = y as f32 + 0.5;
            for x in min_x..=max_x {
                let px = x as f32 + 0.5;
                let w0 = ((v1.0 - px) * (v2.1 - py) - (v2.0 - px) * (v1.1 - py)) * inv_area;
                let w1 = ((v2.0 - px) * (v0.1 - py) - (v0.0 - px) * (v2.1 - py)) * inv_area;
                let w2 = 1.0 - w0 - w1;
                if w0 >= -1e-4 && w1 >= -1e-4 && w2 >= -1e-4 {
                    let iz = w0 * iz0 + w1 * iz1 + w2 * iz2;
                    if iz > 0.0 {
                        let z = 1.0 / iz;
                        self.set_pixel_depth(x, y, z, col);
                    }
                }
            }
        }
    }

    /// Stamps a crisp square pixel block with a 1-texel border and depth bias.
    pub(super) fn draw_pixel_dot(&mut self, cx: i32, cy: i32, z: f32, half: i32, fill: Color32, border: Color32) {
        let zb = z - 0.03;
        for dy in -half..=half {
            for dx in -half..=half {
                let is_border = dx == -half || dx == half || dy == -half || dy == half;
                let col = if is_border { border } else { fill };
                self.set_pixel_depth(cx + dx, cy + dy, zb, col);
            }
        }
    }

    pub(super) fn into_color_image(self) -> egui::ColorImage {
        egui::ColorImage {
            size: [self.w, self.h],
            pixels: self.pixels,
        }
    }
}

/// Liang-Barsky 2D line clip to `[0, max_x] x [0, max_y]`.
pub(super) fn clip_line_2d(a: (f32, f32), b: (f32, f32), max_x: f32, max_y: f32) -> Option<((f32, f32), (f32, f32))> {
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    let mut t0 = 0.0_f32;
    let mut t1 = 1.0_f32;

    for (p, q) in [(-dx, a.0), (dx, max_x - a.0), (-dy, a.1), (dy, max_y - a.1)] {
        if p.abs() < 1e-6 {
            if q < 0.0 {
                return None;
            }
        } else {
            let r = q / p;
            if p < 0.0 {
                if r > t1 {
                    return None;
                }
                if r > t0 {
                    t0 = r;
                }
            } else {
                if r < t0 {
                    return None;
                }
                if r < t1 {
                    t1 = r;
                }
            }
        }
    }

    Some(((a.0 + dx * t0, a.1 + dy * t0), (a.0 + dx * t1, a.1 + dy * t1)))
}

/// Liang-Barsky 2D line clip preserving interpolated depth `z`.
pub(super) fn clip_line_depth(
    a: (f32, f32, f32),
    b: (f32, f32, f32),
    max_x: f32,
    max_y: f32,
) -> Option<((f32, f32, f32), (f32, f32, f32))> {
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    let dz = b.2 - a.2;
    let mut t0 = 0.0_f32;
    let mut t1 = 1.0_f32;

    for (p, q) in [(-dx, a.0), (dx, max_x - a.0), (-dy, a.1), (dy, max_y - a.1)] {
        if p.abs() < 1e-6 {
            if q < 0.0 {
                return None;
            }
        } else {
            let r = q / p;
            if p < 0.0 {
                if r > t1 {
                    return None;
                }
                if r > t0 {
                    t0 = r;
                }
            } else {
                if r < t0 {
                    return None;
                }
                if r < t1 {
                    t1 = r;
                }
            }
        }
    }

    Some((
        (a.0 + dx * t0, a.1 + dy * t0, a.2 + dz * t0),
        (a.0 + dx * t1, a.1 + dy * t1, a.2 + dz * t1),
    ))
}

impl SoftBuf {
    /// Like `fill_triangle` but samples `tile` with affine (screen-space) texel coordinates,
    /// multiplied by the flat `shade` and optionally blended toward a highlight tint.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn fill_triangle_tex(
        &mut self,
        v0: (f32, f32, f32),
        v1: (f32, f32, f32),
        v2: (f32, f32, f32),
        t0: (f32, f32),
        t1: (f32, f32),
        t2: (f32, f32),
        tile: &FaceTile,
        shade: f32,
        tint: Option<(Color32, f32)>,
    ) {
        let min_x = v0.0.min(v1.0).min(v2.0).floor().max(0.0) as i32;
        let max_x = v0.0.max(v1.0).max(v2.0).ceil().min(self.w.saturating_sub(1) as f32) as i32;
        let min_y = v0.1.min(v1.1).min(v2.1).floor().max(0.0) as i32;
        let max_y = v0.1.max(v1.1).max(v2.1).ceil().min(self.h.saturating_sub(1) as f32) as i32;
        if min_x > max_x || min_y > max_y {
            return;
        }
        let area = (v1.0 - v0.0) * (v2.1 - v0.1) - (v2.0 - v0.0) * (v1.1 - v0.1);
        if area.abs() < 1e-4 {
            return;
        }
        let inv_area = 1.0 / area;
        let iz0 = 1.0 / v0.2.max(0.05);
        let iz1 = 1.0 / v1.2.max(0.05);
        let iz2 = 1.0 / v2.2.max(0.05);
        let res = tile.res() as i32;
        for y in min_y..=max_y {
            let py = y as f32 + 0.5;
            for x in min_x..=max_x {
                let px = x as f32 + 0.5;
                let w0 = ((v1.0 - px) * (v2.1 - py) - (v2.0 - px) * (v1.1 - py)) * inv_area;
                let w1 = ((v2.0 - px) * (v0.1 - py) - (v0.0 - px) * (v2.1 - py)) * inv_area;
                let w2 = 1.0 - w0 - w1;
                if w0 >= -1e-4 && w1 >= -1e-4 && w2 >= -1e-4 {
                    let iz = w0 * iz0 + w1 * iz1 + w2 * iz2;
                    if iz > 0.0 {
                        let z = 1.0 / iz;
                        let idx = y as usize * self.w + x as usize;
                        if z >= self.depth[idx] {
                            continue;
                        }
                        // Perspective-correct: interpolate uv / z and divide by the interpolated
                        // 1 / z, so the picture stays fixed on the surface from any camera angle.
                        let u = (w0 * t0.0 * iz0 + w1 * t1.0 * iz1 + w2 * t2.0 * iz2) * z;
                        let v = (w0 * t0.1 * iz0 + w1 * t1.1 * iz1 + w2 * t2.1 * iz2) * z;
                        let tx = (u.floor() as i32).clamp(0, res - 1) as usize;
                        let ty = (v.floor() as i32).clamp(0, res - 1) as usize;
                        let mut col = scale_color(to_c32(tile.get(tx, ty)), shade);
                        if let Some((tc, amt)) = tint {
                            col = mix_color(col, tc, amt);
                        }
                        self.depth[idx] = z;
                        self.pixels[idx] = col;
                    }
                }
            }
        }
    }
}
