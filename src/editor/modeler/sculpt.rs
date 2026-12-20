//! Sculpt mode brushes.

use super::*;

impl Modeler {
    pub(super) fn draw_sculpt_controls(&mut self, ui: &mut egui::Ui) {
        let btn_w = ((ui.available_width() - 6.0) * 0.5).max(56.0);
        let brushes = [
            (SculptBrush::Draw, "Draw", "Pull surface out along normal (Ctrl carves)"),
            (SculptBrush::Inflate, "Inflate", "Expand surface evenly along vertex normals"),
            (SculptBrush::Smooth, "Smooth", "Smooth bumps (Shift+drag in any brush)"),
            (SculptBrush::Grab, "Grab", "Pull a soft-falloff region with the mouse"),
            (SculptBrush::Flatten, "Flatten", "Level vertices toward the average plane"),
            (SculptBrush::Pinch, "Pinch", "Pinch vertices toward the brush center"),
        ];
        for pair in brushes.chunks(2) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                for &(brush, label, help) in pair {
                    let active = self.sculpt_brush == brush;
                    let b = egui::Button::new(
                        egui::RichText::new(label)
                            .font(ui_font(14.0))
                            .color(if active { BG() } else { TEXT() }),
                    )
                    .fill(if active { ACCENT() } else { PANEL_HI() })
                    .min_size(Vec2::new(btn_w, 24.0));
                    if tip(ui.add(b), help).clicked() {
                        self.sculpt_brush = brush;
                        if self.mode != EditMode::Sculpt {
                            self.mode = EditMode::Sculpt;
                            self.status = format!("mode: Sculpt ({label})");
                        }
                    }
                }
            });
            ui.add_space(2.0);
        }
        ui.add_space(4.0);
        ui.add(egui::Slider::new(&mut self.sculpt_radius, 12.0..=160.0).text("Radius").suffix(" px"));
        ui.add(egui::Slider::new(&mut self.sculpt_strength, 0.05..=1.0).text("Strength"));
        ui.add_space(2.0);
        ui.label(egui::RichText::new("Shift: Smooth | Ctrl: Carve | [ / ]: Radius").font(ui_font(14.0)).color(DIM()));
    }

    /// Vertices under the sculpt brush at `pos`: `(vertex, cosine falloff weight, view depth)`.
    /// Only vertices facing the camera are hit (all of them in X-Ray), so a stroke on the front of
    /// a model never deforms its back.
    pub(super) fn brush_targets(&self, pos: Pos2, rect: Rect, basis: &(Vec3, Vec3, Vec3, Vec3)) -> Vec<(usize, f32, f32)> {
        let r = self.sculpt_radius.max(8.0);
        let cam = basis.0;
        let vnorms = self.mesh.vertex_normals();
        self.mesh
            .verts
            .iter()
            .enumerate()
            .filter(|&(vi, &v)| self.xray || vnorms[vi].dot(cam - v) > 0.0)
            .filter_map(|(vi, &v)| {
                let (sp, z) = self.project(v, rect, basis)?;
                let d = sp.distance(pos);
                (d <= r).then(|| (vi, 0.5 * (1.0 + (PI * (d / r)).cos()), z))
            })
            .collect()
    }

    pub(super) fn apply_sculpt_step(&mut self, pos: Pos2, rect: Rect, basis: &(Vec3, Vec3, Vec3, Vec3)) {
        let Some(stroke) = self.sculpt_stroke.as_ref() else { return };
        let strength = self.sculpt_strength.clamp(0.05, 1.0);
        let sign = if stroke.invert { -1.0_f32 } else { 1.0_f32 };
        let mut touched: HashSet<usize> = HashSet::new();

        match stroke.brush {
            SculptBrush::Grab => {
                let (_, _, right, up) = *basis;
                let ds = pos - stroke.start_screen;
                for &(vi, start_p, w, wpp) in &stroke.grab_verts {
                    if vi < self.mesh.verts.len() {
                        let offset = (right * ds.x - up * ds.y) * (wpp * w * (0.6 + strength * 0.6));
                        self.mesh.verts[vi] = start_p + offset;
                        touched.insert(vi);
                    }
                }
            }
            SculptBrush::Smooth => {
                let inside: Vec<usize> = self.brush_targets(pos, rect, basis).into_iter().map(|(vi, ..)| vi).collect();
                self.mesh.smooth_verts(&inside, (strength * 0.5).clamp(0.02, 0.5));
                touched.extend(inside);
            }
            brush @ (SculptBrush::Draw | SculptBrush::Inflate | SculptBrush::Flatten | SculptBrush::Pinch) => {
                let hits = self.brush_targets(pos, rect, basis);
                let vnorms = self.mesh.vertex_normals();
                let w_sum: f32 = hits.iter().map(|h| h.1).sum();
                if w_sum > 1e-4 {
                    let avg_p = hits.iter().fold(Vec3::ZERO, |a, &(vi, w, _)| a + self.mesh.verts[vi] * w) / w_sum;
                    let avg_n = hits.iter().fold(Vec3::ZERO, |a, &(vi, w, _)| a + vnorms[vi] * w).normalize_or(Vec3::Y);
                    let step = self.dist * 0.025 * strength;
                    for (vi, w, _) in hits {
                        let old = self.mesh.verts[vi];
                        self.mesh.verts[vi] = match brush {
                            SculptBrush::Draw => old + avg_n * (step * w * sign),
                            SculptBrush::Inflate => old + vnorms[vi] * (step * w * sign),
                            SculptBrush::Flatten => old - avg_n * ((old - avg_p).dot(avg_n) * strength * 0.35 * w),
                            _ => old + (avg_p - old) * (strength * 0.2 * w * sign),
                        };
                        touched.insert(vi);
                    }
                }
            }
        }

        if let Some(stroke) = self.sculpt_stroke.as_ref() {
            stroke.sym.enforce(&mut self.mesh.verts, &touched);
        }
    }
}
