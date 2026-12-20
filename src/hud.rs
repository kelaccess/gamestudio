//! 2D HUD: Lua `draw()` records commands here; they are painted with a private egui context
//! straight into the low-res game target, so text and shapes get pixelated with the 3D scene.

use egui::{Color32, FontId, Pos2, Rect, Stroke, Vec2};

#[derive(Clone, Debug)]
pub enum HudCmd {
    Rect { r: Rect, color: Color32, fill: bool },
    Line { a: Pos2, b: Pos2, color: Color32, width: f32 },
    Circle { c: Pos2, r: f32, color: Color32, fill: bool },
    /// `font`: index into `HUD_FONTS` + 1 (0 = default monospace).
    Text { pos: Pos2, text: String, size: f32, color: Color32, align: egui::Align2, shadow: bool, font: u8 },
}

/// Game text fonts for `font(name)` (BETA, untested): Lua name and index into `editor::style::FONTS`.
pub const HUD_FONTS: &[(&str, usize)] = &[
    ("pico8", 1), ("classic", 2), ("chunky", 3), ("tall", 4), ("round", 5), ("tiny", 6),
    ("wide", 7), ("term", 8), ("serif", 9), ("thin", 10), ("slant", 11),
];

/// `font(name)` value: 0 = default, else index into `HUD_FONTS` + 1. Unknown names give None.
pub fn hud_font_id(name: &str) -> Option<u8> {
    let n = name.trim().to_ascii_lowercase();
    if n.is_empty() || n == "default" || n == "mono" {
        return Some(0);
    }
    HUD_FONTS.iter().position(|(k, _)| *k == n).map(|i| i as u8 + 1)
}

pub struct HudRenderer {
    ctx: egui::Context,
    renderer: egui_wgpu::Renderer,
    start: std::time::Instant,
}

impl HudRenderer {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let ctx = egui::Context::default();
        let mut fonts = egui::FontDefinitions::default();
        // Monospace everywhere gives a nice terminal/retro feel for game text.
        if let Some(mono) = fonts.families.get(&egui::FontFamily::Monospace).cloned() {
            fonts.families.insert(egui::FontFamily::Proportional, mono);
        }
        // BETA (untested): the editor's bundled pixel fonts, selectable from Lua with font(name).
        for (key, idx) in HUD_FONTS {
            if let Some(data) = crate::editor::style::FONTS[*idx].data {
                fonts.font_data.insert((*key).into(), std::sync::Arc::new(egui::FontData::from_static(data)));
                fonts.families.insert(egui::FontFamily::Name((*key).into()), vec![(*key).into(), "Hack".into()]);
            }
        }
        ctx.set_fonts(fonts);
        Self { ctx, renderer: egui_wgpu::Renderer::new(device, format, None, 1, false), start: std::time::Instant::now() }
    }

    /// Clears `target` to transparent and paints the HUD commands into it.
    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        size: [u32; 2],
        cmds: &[HudCmd],
    ) {
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(size[0] as f32, size[1] as f32))),
            time: Some(self.start.elapsed().as_secs_f64()),
            ..Default::default()
        };
        self.ctx.set_pixels_per_point(1.0);
        let out = self.ctx.run(raw, |ctx| {
            if cmds.is_empty() {
                return;
            }
            let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("hud")));
            for c in cmds {
                match c {
                    HudCmd::Rect { r, color, fill } => {
                        if *fill {
                            p.rect_filled(*r, 0.0, *color);
                        } else {
                            p.rect_stroke(r.shrink(0.5), 0.0, Stroke::new(1.0_f32, *color), egui::StrokeKind::Middle);
                        }
                    }
                    HudCmd::Line { a, b, color, width } => {
                        p.line_segment([*a, *b], Stroke::new(*width, *color));
                    }
                    HudCmd::Circle { c, r, color, fill } => {
                        if *fill {
                            p.circle_filled(*c, *r, *color);
                        } else {
                            p.circle_stroke(*c, *r, Stroke::new(1.0_f32, *color));
                        }
                    }
                    HudCmd::Text { pos, text, size, color, align, shadow, font } => {
                        let font = match HUD_FONTS.get((*font as usize).wrapping_sub(1)) {
                            Some((key, _)) => FontId::new(*size, egui::FontFamily::Name((*key).into())),
                            None => FontId::monospace(*size),
                        };
                        if *shadow {
                            let sh = Color32::from_black_alpha((color.a() as f32 * 0.7) as u8);
                            p.text(*pos + Vec2::new(1.0, 1.0), *align, text, font.clone(), sh);
                        }
                        p.text(*pos, *align, text, font, *color);
                    }
                }
            }
        });
        let jobs = self.ctx.tessellate(out.shapes, 1.0);
        for (id, delta) in &out.textures_delta.set {
            self.renderer.update_texture(device, queue, *id, delta);
        }
        let sd = egui_wgpu::ScreenDescriptor { size_in_pixels: size, pixels_per_point: 1.0 };
        {
            let extra = self.renderer.update_buffers(device, queue, encoder, &jobs, &sd);
            queue.submit(extra);
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("hud"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            let mut pass = pass.forget_lifetime();
            self.renderer.render(&mut pass, &jobs, &sd);
        }
        for id in &out.textures_delta.free {
            self.renderer.free_texture(id);
        }
    }
}
