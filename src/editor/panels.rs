//! The editor panels. All of them work from the keyboard: Ctrl+3..6 focuses a panel, arrows
//! move through lists, Enter activates, Tab walks through inspector fields.

use super::actions::{self, Action, Choice, ACTIONS};
use super::dialogs::{self, Kind};
use super::style::{self, *};
use super::{Editor, Layout, Panel, Pending, Profiler};
use crate::engine::{Engine, RunState};
use crate::state::Level;
use crate::world::{BodyDesc, Handle, LightDesc, Style};
use egui::{Align2, Color32, Id, Key, Rect, RichText, Sense, Stroke};
use std::collections::HashMap;
use std::path::Path;

mod assets;
mod console;
mod hierarchy;
mod inspector;
mod windows;

fn row_h() -> f32 {
    big(26.0, 30.0)
}
fn label_w() -> f32 {
    big(104.0, 150.0)
}
fn field_h() -> f32 {
    big(24.0, 28.0)
}

/// Script dropdown entry that opens the preset library.
const PRESET_OPTION: &str = "[preset]";

fn key(ctx: &egui::Context, k: Key) -> bool {
    ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, k))
}

fn kind_of(f: &str) -> (&'static str, Color32) {
    if f.starts_with("prefabs/") && f.ends_with(".json") {
        return ("prefab", GREEN());
    }
    match crate::assets::ext_of(f).as_str() {
        "lua" => ("lua", C_LUA),
        "json" => ("json", DIM()),
        "obj" | "gltf" | "glb" => ("model", CYAN()),
        "png" | "jpg" | "jpeg" => ("image", GREEN()),
        "wav" | "ogg" => ("sound", YELLOW()),
        "md" | "txt" => ("text", DIM()),
        _ => ("file", DIM()),
    }
}

const C_LUA: Color32 = Color32::from_rgb(198, 120, 221);

/// One inspector row: a dim label on the left, the editor filling the rest of the width.
/// Copies into `cfg` only the top-level fields that differ between `before` and `after`.
fn merge_changed<T: serde::Serialize + serde::de::DeserializeOwned + Clone>(cfg: &T, before: &T, after: &T) -> T {
    let (Ok(mut c), Ok(b), Ok(a)) = (serde_json::to_value(cfg), serde_json::to_value(before), serde_json::to_value(after)) else {
        return after.clone();
    };
    if let (Some(c), Some(b), Some(a)) = (c.as_object_mut(), b.as_object(), a.as_object()) {
        for (k, v) in a {
            if b.get(k) != Some(v) {
                c.insert(k.clone(), v.clone());
            }
        }
    }
    serde_json::from_value(c).unwrap_or_else(|_| after.clone())
}

/// Plain-language help for inspector rows (shown on hover).
fn prop_help(label: &str) -> &'static str {
    match label {
        "Name" => "Name: how Lua finds this object: find(\"tower\"), or s.tower after namespace(\"s\")",
        "Tag" => "Tag: a group name; findAll(\"enemy\") returns every object with that tag",
        "Position" => "Position: where it is (x, y, z). Drag a number, or click it to type",
        "Rotation" => "Rotation: turn in degrees around x, y and z",
        "Scale" => "Scale: size along x, y and z (1 = normal)",
        "Mesh" => "Mesh: the shape. A built-in primitive or a model from your assets",
        "Texture" => "Texture: an image wrapped on the shape (grid and checker are built in)",
        "Color" => "Color: tints the object. Click to pick",
        "Tiling" => "Tiling: how many times the texture repeats",
        "Glow" => "Glow: makes it shine on its own, even in the dark",
        "Visible" => "Visible: untick to hide it (it still collides)",
        "Unlit" => "Unlit: ignore lights and shadows, always full color",
        "File" => "Script: a Lua file that controls this object (init / update)",
        "Body" => "Body: give it physics so it collides and can fall",
        "Kind" => "Kind: static never moves, dynamic falls and bounces, kinematic is moved by code, character walks",
        "Shape" => "Shape: the collision shape (auto picks one from the mesh)",
        "Mass" => "Mass: how heavy it is",
        "Friction" => "Friction: 0 is ice, 1 is rubber",
        "Bounce" => "Bounce: 0 lands dead, 1 bounces forever",
        "Sensor" => "Sensor: things pass through, but touching() still reports them",
        "Light" => "Light: make this object glow onto things around it",
        "Camera" => "Camera: turns this object into a game camera (highest active priority wins)",
        "Active" => "Active: untick to disable this camera so a lower-priority one takes over",
        "Priority" => "Priority: higher numbers win when multiple cameras are active",
        "FOV" => "FOV: vertical field of view in degrees",
        "Range" => "Range: how far the light reaches",
        "Intensity" => "Intensity: how bright the light is",
        "Main file" => "Main file: the Lua file that runs first",
        "Preset" => "Preset: a ready-made look. Moving a dial under Advanced makes it Custom",
        "Advanced" => "Advanced: show every dial of the look",
        "Palette strength" => "Palette strength: 1 locks every color to the palette, lower blends in the real colors",
        "Smooth lighting" => "Smooth lighting: 0 lights per corner (blocky retro), 1 lights every pixel",
        "Smooth textures" => "Smooth textures: 0 keeps texture pixels sharp, 1 blurs them like N64",
        "Shine" => "Shine: shiny sun highlights and a soft rim light",
        "Shadow softness" => "Shadow softness: hard pixel edges or soft blurry edges",
        "Tonemap" => "Tonemap: very bright light rolls off softly instead of turning flat white",
        "Saturation" => "Saturation: 0 grey, 1 normal, 2 extra colorful",
        "Contrast" => "Contrast: 1 normal, higher makes darks darker and brights brighter",
        "Pixel size" => "Pixel size: how big one game pixel is on screen",
        "Palette" => "Palette: limit the game to a classic set of colors",
        "Dither" => "Dither: checkerboard blending between colors, like old consoles",
        "Scanlines" => "Scanlines: dark lines like an old TV",
        "Color levels" => "Color levels: fewer shades per channel (0 = unlimited)",
        "Vignette" => "Vignette: darker corners",
        "Wobble" => "Wobble: PS1-style shaky vertices",
        "Affine warp" => "Affine warp: PS1-style wobbly textures",
        "Gravity" => "Gravity: pull in x, y, z (y = -9.8 is Earth)",
        "Shadows" => "Shadows: how dark the sun shadows are (0 = no shadows)",
        _ => "",
    }
}

/// Width reserved for the label column in the inspector, measured from the active font so wide
/// or slanted pixel fonts never bleed over sliders and fields.
fn label_col_w(ui: &egui::Ui) -> f32 {
    let measured = ui.fonts(|f| f.layout_no_wrap("Smooth textures".to_string(), ui_font(14.0), Color32::WHITE).size().x);
    label_w().max(measured + 16.0)
}

/// Below this width the inspector puts each label on its own line above its fields, so a narrow
/// panel never has to grow to fit "label + three number fields" (which made it fight resizing).
fn stacked(ui: &egui::Ui) -> bool {
    ui.available_width() < label_col_w(ui) + big(175.0, 215.0)
}

fn prop<R>(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let resp = if stacked(ui) {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), row_h() * 0.75), Sense::hover());
            ui.painter().with_clip_rect(r).text(r.left_center() + egui::vec2(8.0, 0.0), Align2::LEFT_CENTER, label, ui_font(14.0), DIM());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.add_space(8.0);
                add(ui)
            })
            .inner
        })
    } else {
        let lw = label_col_w(ui);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let (r, _) = ui.allocate_exact_size(egui::vec2(lw, row_h()), Sense::hover());
            ui.painter().with_clip_rect(r).text(r.left_center() + egui::vec2(8.0, 0.0), Align2::LEFT_CENTER, label, ui_font(14.0), DIM());
            add(ui)
        })
    };
    style::help_if(ui.rect_contains_pointer(resp.response.rect), prop_help(label));
    resp.inner
}

fn full_w(ui: &egui::Ui) -> f32 {
    (ui.available_width() - 8.0).max(40.0)
}

/// Slider track width so track + value box fill `w` exactly (the value box is as wide as its text,
/// which in a pixel font is far more than a guessed constant; overflow made the panel grow).
fn slider_w(ui: &egui::Ui, w: f32, widest: &str) -> f32 {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let text = ui.fonts(|f| f.layout_no_wrap(widest.to_string(), font, Color32::WHITE).size().x);
    let value_box = text + 2.0 * ui.spacing().button_padding.x + 4.0;
    (w - value_box - ui.spacing().item_spacing.x).max(30.0)
}

fn text_prop(ui: &mut egui::Ui, label: &str, s: &mut String, hint: &str) -> egui::Response {
    prop(ui, label, |ui| {
        let w = full_w(ui);
        ui.add(egui::TextEdit::singleline(s).desired_width(w).hint_text(egui::RichText::new(hint).color(DIM())))
    })
}

fn clipped_drag(ui: &mut egui::Ui, w: f32, add: impl FnOnce(&mut egui::Ui) -> egui::Response) -> egui::Response {
    let (_, cell) = ui.allocate_space(egui::vec2(w, field_h()));
    let clip = cell.intersect(ui.clip_rect());
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(cell), |ui| {
        ui.set_clip_rect(clip);
        add(ui)
    })
    .inner
}

fn vec3_prop(ui: &mut egui::Ui, label: &str, v: &mut glam::Vec3, speed: f32, changed: &mut bool) {
    prop(ui, label, |ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        let w = ((full_w(ui) - 6.0) / 3.0).max(36.0);
        let h = field_h();
        for (i, col) in style::AXIS.into_iter().enumerate() {
            let dec = if v[i].abs() >= 1000.0 { 0 } else if v[i].abs() >= 100.0 { 1 } else { 2 };
            let (_, cell) = ui.allocate_space(egui::vec2(w, h));
            let clip = cell.intersect(ui.clip_rect());
            let r = ui
                .allocate_new_ui(egui::UiBuilder::new().max_rect(cell), |ui| {
                    ui.set_clip_rect(clip);
                    ui.add_sized([w, h], egui::DragValue::new(&mut v[i]).speed(speed).max_decimals(dec))
                })
                .inner;
            style::drag_lock(&r);
            ui.painter().with_clip_rect(clip).rect_filled(Rect::from_min_size(cell.left_top(), egui::vec2(2.0, cell.height())), 0.0, col);
            *changed |= r.changed();
        }
    });
}

fn arr3_prop(ui: &mut egui::Ui, label: &str, a: &mut [f32; 3], speed: f32, changed: &mut bool) {
    let mut v = glam::Vec3::from(*a);
    vec3_prop(ui, label, &mut v, speed, changed);
    *a = v.into();
}

fn num_prop(ui: &mut egui::Ui, label: &str, v: &mut f32, range: std::ops::RangeInclusive<f32>, speed: f32, changed: &mut bool) {
    prop(ui, label, |ui| {
        let w = full_w(ui);
        let r = clipped_drag(ui, w, |ui| ui.add_sized([w, field_h()], egui::DragValue::new(v).range(range).speed(speed).max_decimals(3)));
        style::drag_lock(&r);
        *changed |= r.changed();
    });
}

/// A slider that fills the row (the value is shown at the right; click it to type).
fn slider_prop(ui: &mut egui::Ui, label: &str, v: &mut f32, range: std::ops::RangeInclusive<f32>, changed: &mut bool) {
    prop(ui, label, |ui| {
        let w = full_w(ui);
        let widest = if *range.end() >= 100.0 {
            "888.88"
        } else if *range.end() >= 10.0 {
            "88.88"
        } else {
            "8.88"
        };
        ui.spacing_mut().slider_width = slider_w(ui, w, widest);
        let step = if *range.end() > 4.0 { 0.5 } else { 0.01 };
        *changed |= ui.add(egui::Slider::new(v, range).step_by(step).max_decimals(2)).changed();
    });
}

fn combo_prop(ui: &mut egui::Ui, label: &str, value: &mut String, options: &[&str], changed: &mut bool) {
    prop(ui, label, |ui| {
        let shown = if value.is_empty() { RichText::new("none").color(SOFT()) } else { RichText::new(value.as_str()) };
        let w = full_w(ui);
        let mut cb = egui::ComboBox::from_id_salt(("combo", label)).selected_text(shown).width(w).truncate();
        if style::pico() {
            cb = cb.icon(style::combo_icon);
        }
        cb.show_ui(ui, |ui| {
            for o in options {
                let text = if o.is_empty() { "none" } else { o };
                if ui.selectable_label(value == o, text).clicked() && value != o {
                    *value = o.to_string();
                    *changed = true;
                }
            }
        });
    });
}

fn color_prop(ui: &mut egui::Ui, label: &str, c: &mut [f32; 3], changed: &mut bool) {
    prop(ui, label, |ui| {
        ui.spacing_mut().interact_size = egui::vec2(full_w(ui), field_h());
        *changed |= ui.color_edit_button_rgb(c).changed();
    });
}

fn color4_prop(ui: &mut egui::Ui, label: &str, c: &mut [f32; 4], changed: &mut bool) {
    prop(ui, label, |ui| {
        ui.spacing_mut().interact_size = egui::vec2(full_w(ui), field_h());
        *changed |= ui.color_edit_button_rgba_unmultiplied(c).changed();
    });
}

fn check_prop(ui: &mut egui::Ui, label: &str, b: &mut bool, text: &str, changed: &mut bool) {
    prop(ui, label, |ui| {
        *changed |= style::checkbox(ui, b, RichText::new(text).color(DIM())).changed();
    });
}

/// Collapsible inspector section.
fn section(ui: &mut egui::Ui, title: &str, open: bool, add: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(2.0);
    let t = if style::pico() { RichText::new(title).color(ACCENT()) } else { RichText::new(title).strong().color(TEXT()) };
    style::collapsing(t).id_salt(("section", title)).default_open(open).show_unindented(ui, |ui| {
        ui.add_space(2.0);
        add(ui);
        ui.add_space(4.0);
    });
}
