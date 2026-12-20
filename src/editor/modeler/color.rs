//! Small color helpers shared by the modeler's drawing and paint code.

use egui::Color32;

pub(super) fn with_alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

pub(super) fn scale_color(c: Color32, factor: f32) -> Color32 {
    let f = factor.clamp(0.0, 1.25);
    let r = (c.r() as f32 * f).clamp(0.0, 255.0) as u8;
    let g = (c.g() as f32 * f).clamp(0.0, 255.0) as u8;
    let b = (c.b() as f32 * f).clamp(0.0, 255.0) as u8;
    Color32::from_rgb(r, g, b)
}

pub(super) fn to_c32(c: [u8; 4]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

pub(super) fn from_c32(c: Color32) -> [u8; 4] {
    [c.r(), c.g(), c.b(), 255]
}

pub(super) fn mix_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}
