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

impl Editor {
    // ------------------------------------------------------------------ hierarchy

    pub(super) fn hierarchy_ui(&mut self, ui: &mut egui::Ui, engine: &mut Engine) {
        let ctx = ui.ctx().clone();
        let focused = self.focus == Panel::Hierarchy && !self.game_focus;
        style::panel_header(ui, "Scene objects", focused);
        // scene picker: which scene is being edited, plus a button for a new one
        let mut scene_pick = None;
        let mut new_scene = false;
        // right to left: the "+" button takes its real size first, the picker gets exactly what is left
        // (sizing it from a guessed button width overflowed and made the panel grow every frame)
        let row = egui::vec2(ui.available_width(), ui.spacing().interact_size.y.max(field_h()));
        ui.allocate_ui_with_layout(row, egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let scenes = crate::project::list_scenes(&engine.root);
            let start = engine.config.start_scene.clone();
            if style::tip(ui.button("+"), "New scene").clicked() {
                new_scene = true;
            }
            let w = ui.available_width().max(0.0);
            let cb = egui::ComboBox::from_id_salt("scene_pick").width(w).truncate().selected_text(format!("Scene: {}", engine.scene_name)).show_ui(ui, |ui| {
                for (i, n) in scenes.iter().enumerate() {
                    let label = if *n == start { format!("{n}  (start)") } else { n.clone() };
                    if ui.selectable_label(*n == engine.scene_name, label).clicked() {
                        scene_pick = Some(i);
                    }
                }
            });
            style::tip(cb.response, "Scene being edited. Lua switches scenes with go(\"name\"). Game > Make this the start scene picks where the game begins");
        });
        if let Some(i) = scene_pick {
            self.run(Action::Pick(Choice::Scene, i as u8), &ctx, engine);
        }
        if new_scene {
            self.run(Action::NewScene, &ctx, engine);
        }
        let fid = Id::new("hier_filter");
        let fr = ui.add(egui::TextEdit::singleline(&mut self.hier_filter).id(fid).hint_text(egui::RichText::new("Filter").color(DIM())).desired_width(f32::INFINITY));
        if fr.has_focus() && (key(&ctx, Key::Escape) || key(&ctx, Key::ArrowDown) || key(&ctx, Key::Enter)) {
            fr.surrender_focus();
        }
        let typing = style::typing(&ctx);

        // flatten the tree (or a filtered flat list)
        let mut rows: Vec<(Handle, usize)> = Vec::new();
        let mut infos: HashMap<Handle, (String, String, bool)> = HashMap::new();
        {
            let st = engine.shared.borrow();
            let filter = self.hier_filter.to_lowercase();
            let mut kids: HashMap<Handle, Vec<Handle>> = HashMap::new();
            let mut roots = Vec::new();
            for (h, o) in st.world.iter() {
                let mut tags = String::new();
                if o.light.is_some() {
                    tags.push_str("light ");
                }
                if let Some(c) = &o.camera {
                    if c.active {
                        tags.push_str(&format!("cam p{} ", c.priority));
                    } else {
                        tags.push_str("cam off ");
                    }
                }
                if let Some(b) = &o.body {
                    tags.push_str(&b.kind);
                    tags.push(' ');
                }
                if !o.script.is_empty() {
                    tags.push_str("lua");
                }
                infos.insert(h, (o.name.clone(), tags, o.from_scene));
                if !filter.is_empty() {
                    if o.name.to_lowercase().contains(&filter) || o.tag.to_lowercase().contains(&filter) {
                        rows.push((h, 0));
                    }
                    continue;
                }
                match o.parent.filter(|p| st.world.alive(*p)) {
                    Some(p) => kids.entry(p).or_default().push(h),
                    None => roots.push(h),
                }
            }
            if filter.is_empty() {
                fn dfs(h: Handle, d: usize, kids: &HashMap<Handle, Vec<Handle>>, out: &mut Vec<(Handle, usize)>) {
                    out.push((h, d));
                    if let Some(k) = kids.get(&h) {
                        for c in k {
                            dfs(*c, d + 1, kids, out);
                        }
                    }
                }
                for r in roots {
                    dfs(r, 0, &kids, &mut rows);
                }
            }
        }
        self.hier_rows = rows.iter().map(|r| r.0).collect();

        let mut scroll_sel = false;
        if focused && !typing && self.rename.is_none() {
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Slash)) {
                fr.request_focus();
            }
            let n = rows.len();
            let cur = self.selected.and_then(|s| rows.iter().position(|r| r.0 == s));
            let mut next = None;
            if key(&ctx, Key::ArrowDown) && n > 0 {
                next = Some(cur.map(|c| (c + 1).min(n - 1)).unwrap_or(0));
            }
            if key(&ctx, Key::ArrowUp) && n > 0 {
                next = Some(cur.map(|c| c.saturating_sub(1)).unwrap_or(0));
            }
            if key(&ctx, Key::PageDown) && n > 0 {
                next = Some(cur.map(|c| (c + 15).min(n - 1)).unwrap_or(0));
            }
            if key(&ctx, Key::PageUp) && n > 0 {
                next = Some(cur.map(|c| c.saturating_sub(15)).unwrap_or(0));
            }
            if key(&ctx, Key::Home) && n > 0 {
                next = Some(0);
            }
            if key(&ctx, Key::End) && n > 0 {
                next = Some(n - 1);
            }
            if let Some(i) = next {
                self.selected = Some(rows[i].0);
                scroll_sel = true;
            }
            if key(&ctx, Key::Enter) && self.selected.is_some() {
                self.view.frame_selected(engine, self.selected);
            }
        }

        let mut clicked = None;
        let mut dbl = None;
        let mut rename_done: Option<Option<String>> = None;
        let mut ctx_action: Option<(Handle, Action)> = None;
        let mut ctx_unparent: Option<Handle> = None;
        if rows.is_empty() {
            ui.add_space(8.0);
            let msg = if self.hier_filter.is_empty() {
                "No objects yet.\n\nAdd one with the buttons on the scene, or press Shift+1 for a cube.".to_string()
            } else {
                format!("Nothing matches \"{}\".", self.hier_filter)
            };
            ui.add(egui::Label::new(RichText::new(msg).color(DIM())).wrap());
        }
        let mut drop_target: Option<Option<Handle>> = None;
        let drag_active = self.hier_drag;
        let pointer_pos = ctx.input(|i| i.pointer.hover_pos());
        egui::ScrollArea::vertical().id_salt("hier_scroll").auto_shrink([false, false]).show_rows(ui, row_h(), rows.len(), |ui, range| {
            for i in range {
                let (h, depth) = rows[i];
                let Some((name, tags, from_scene)) = infos.get(&h) else { continue };
                let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), row_h()), Sense::click_and_drag());
                let sel = self.selected == Some(h);
                let p = ui.painter();
                if sel {
                    p.rect_filled(rect, 0.0, if focused { ACCENT_DIM() } else if style::pico() { PANEL_HI() } else { HOVER() });
                    p.rect_filled(Rect::from_min_size(rect.min, egui::vec2(2.0, row_h())), 0.0, ACCENT());
                    if scroll_sel {
                        resp.scroll_to_me(None);
                    }
                } else if resp.hovered() {
                    p.rect_filled(rect, 0.0, PANEL_HI());
                }
                if let Some(dragged) = drag_active {
                    if dragged != h && pointer_pos.is_some_and(|pp| rect.contains(pp)) {
                        p.rect_stroke(rect, 0.0, Stroke::new(2.0_f32, ACCENT()), egui::StrokeKind::Inside);
                        drop_target = Some(Some(h));
                    }
                }
                let x = rect.left() + 8.0 + depth as f32 * 12.0;
                if depth > 0 {
                    p.line_segment([egui::pos2(x - 7.0, rect.top()), egui::pos2(x - 7.0, rect.center().y)], Stroke::new(1.0_f32, BORDER()));
                    p.line_segment([egui::pos2(x - 7.0, rect.center().y), egui::pos2(x - 2.0, rect.center().y)], Stroke::new(1.0_f32, BORDER()));
                }
                let renaming = matches!(&self.rename, Some((rh, _, _)) if *rh == h);
                if renaming {
                    let (_, text, just) = self.rename.as_mut().unwrap();
                    let er = Rect::from_min_max(egui::pos2(x, rect.top() + 1.0), rect.max - egui::vec2(4.0, 1.0));
                    let r = ui.put(er, egui::TextEdit::singleline(text).id(Id::new("rename_box")));
                    if *just {
                        r.request_focus();
                        *just = false;
                    } else if r.lost_focus() || !r.has_focus() {
                        let ok = ctx.input(|i| i.key_pressed(Key::Enter));
                        rename_done = Some(ok.then(|| text.clone()));
                    }
                    if r.has_focus() && ctx.input(|i| i.key_pressed(Key::Escape)) {
                        rename_done = Some(None);
                    }
                } else {
                    let col = if *from_scene { TEXT() } else { DIM() };
                    p.text(egui::pos2(x, rect.center().y), Align2::LEFT_CENTER, name, ui_font(14.5), col);
                    p.text(rect.right_center() - egui::vec2(6.0, 0.0), Align2::RIGHT_CENTER, tags, ui_font(12.5), DIM());
                }
                style::help_if(resp.hovered(), "Click to select. Right-click for menu. Drag onto another object to parent it. Double-click or F2 renames");
                if !renaming && resp.drag_started() {
                    self.hier_drag = Some(h);
                }
                if resp.clicked() {
                    clicked = Some(h);
                }
                if resp.double_clicked() {
                    dbl = Some(h);
                }
                let has_parent = engine.shared.borrow().world.get(h).is_some_and(|o| o.parent.is_some());
                resp.context_menu(|ui| {
                    clicked = Some(h);
                    if ui.button("Rename  (F2)").clicked() {
                        dbl = Some(h);
                        ui.close_menu();
                    }
                    if ui.button("Duplicate  (Ctrl+D)").clicked() {
                        ctx_action = Some((h, Action::Duplicate));
                        ui.close_menu();
                    }
                    if ui.button("Frame selected  (F)").clicked() {
                        ctx_action = Some((h, Action::FocusSelected));
                        ui.close_menu();
                    }
                    if ui.button("Snap to ground").clicked() {
                        ctx_action = Some((h, Action::SnapToGround));
                        ui.close_menu();
                    }
                    if has_parent && ui.button("Unparent (make root)").clicked() {
                        ctx_unparent = Some(h);
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Add preset script...").clicked() {
                        ctx_action = Some((h, Action::AddPreset));
                        ui.close_menu();
                    }
                    if ui.button("Save as prefab...").clicked() {
                        ctx_action = Some((h, Action::SavePrefab));
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Delete  (Del)").clicked() {
                        ctx_action = Some((h, Action::Delete));
                        ui.close_menu();
                    }
                });
            }
        });
        if let Some(dragged) = self.hier_drag {
            let (root_rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), row_h()), Sense::hover());
            let over_root = pointer_pos.is_some_and(|pp| root_rect.contains(pp));
            let p = ui.painter();
            p.rect_filled(root_rect, 0.0, if over_root { ACCENT_DIM() } else { PANEL_HI() });
            p.rect_stroke(root_rect, 0.0, Stroke::new(if over_root { 2.0_f32 } else { 1.0_f32 }, if over_root { ACCENT() } else { BORDER() }), egui::StrokeKind::Inside);
            p.text(root_rect.center(), Align2::CENTER_CENTER, "Drop here to make root (unparent)", ui_font(12.5), if over_root { TEXT() } else { DIM() });
            if over_root {
                drop_target = Some(None);
            }
            if let Some(pp) = pointer_pos {
                let dname = infos.get(&dragged).map(|i| i.0.as_str()).unwrap_or("object");
                let tp = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::new("hier_drag_ghost")));
                let galley = tp.layout_no_wrap(dname.to_string(), ui_font(13.0), TEXT());
                let grect = Rect::from_min_size(pp + egui::vec2(14.0, 6.0), galley.size() + egui::vec2(12.0, 6.0));
                tp.rect_filled(grect, 0.0, PANEL());
                tp.rect_stroke(grect, 0.0, Stroke::new(1.0_f32, ACCENT()), egui::StrokeKind::Inside);
                tp.galley(grect.min + egui::vec2(6.0, 3.0), galley, TEXT());
            }
            if !ctx.input(|i| i.pointer.primary_down()) {
                self.hier_drag = None;
                if let Some(new_parent) = drop_target {
                    let changed = engine.shared.borrow_mut().world.set_parent(dragged, new_parent);
                    if changed {
                        self.touched = true;
                        self.selected = Some(dragged);
                        let msg = match new_parent {
                            Some(ph) => format!("parented under '{}'", infos.get(&ph).map(|i| i.0.as_str()).unwrap_or("object")),
                            None => "moved to root".into(),
                        };
                        self.toast(msg, GREEN());
                    }
                }
            }
        }
        if let Some(h) = clicked {
            self.selected = Some(h);
            self.focus = Panel::Hierarchy;
        }
        if let Some(h) = ctx_unparent {
            if engine.shared.borrow_mut().world.set_parent(h, None) {
                self.touched = true;
                self.toast("moved to root", GREEN());
            }
        }
        if let Some((h, act)) = ctx_action {
            self.selected = Some(h);
            self.focus = Panel::Hierarchy;
            self.run(act, &ctx, engine);
        }
        if let Some(h) = dbl {
            let name = infos.get(&h).map(|i| i.0.clone()).unwrap_or_default();
            self.rename = Some((h, name, true));
        }
        if let Some(done) = rename_done {
            if let (Some(new), Some((h, _, _))) = (done, &self.rename) {
                let new = new.trim().to_string();
                if !new.is_empty() {
                    let mut st = engine.shared.borrow_mut();
                    let taken = st.world.find(&new).is_some_and(|o| o != *h);
                    let new = if taken { st.world.unique_name(&new) } else { new };
                    if let Some(o) = st.world.get_mut(*h) {
                        o.name = new;
                    }
                    self.touched = true;
                }
            }
            self.rename = None;
        }
    }

    // ------------------------------------------------------------------ assets

    pub(super) fn assets_ui(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, engine: &mut Engine) {
        let focused = self.focus == Panel::Assets && !self.game_focus;
        style::panel_header(ui, "Project files", focused);
        self.refresh_files(engine, false);
        let fid = Id::new("asset_filter");
        let fr = ui.add(egui::TextEdit::singleline(&mut self.asset_filter).id(fid).hint_text(egui::RichText::new("Filter").color(DIM())).desired_width(f32::INFINITY));
        if fr.has_focus() && (key(ctx, Key::Escape) || key(ctx, Key::ArrowDown) || key(ctx, Key::Enter)) {
            fr.surrender_focus();
        }
        let mut run_action: Option<Action> = None;
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if style::tip(ui.small_button("+ Script"), "Create a new Lua script in scripts/").clicked() {
                run_action = Some(Action::NewScript);
            }
            if style::tip(ui.small_button("Import"), "Copy models, images, or sounds into this project").clicked() {
                run_action = Some(Action::Import);
            }
        });
        ui.add_space(2.0);

        let filter = self.asset_filter.to_lowercase();
        let filtering = !filter.is_empty();
        let collapsed_id = Id::new("assets_collapsed_dirs");
        let mut collapsed_dirs = ctx.data_mut(|d| d.get_temp_mut_or_default::<std::collections::BTreeSet<String>>(collapsed_id).clone());

        let mut folders: std::collections::BTreeMap<String, Vec<(String, String)>> = std::collections::BTreeMap::new();
        let mut root_files: Vec<String> = Vec::new();
        for f in &self.files {
            if filtering && !f.to_lowercase().contains(&filter) {
                continue;
            }
            if let Some((dir, rest)) = f.split_once('/') {
                folders.entry(format!("{dir}/")).or_default().push((f.clone(), rest.to_string()));
            } else {
                root_files.push(f.clone());
            }
        }

        enum AssetRow {
            Folder { key: String, label: String, count: usize, collapsed: bool },
            File { path: String, display: String, in_folder: bool, is_last: bool },
        }

        let mut rows: Vec<AssetRow> = Vec::new();
        for (dir, files) in folders {
            let count = files.len();
            let collapsed = !filtering && collapsed_dirs.contains(&dir);
            rows.push(AssetRow::Folder { key: dir.clone(), label: dir, count, collapsed });
            if !collapsed {
                for (idx, (path, display)) in files.into_iter().enumerate() {
                    rows.push(AssetRow::File { path, display, in_folder: true, is_last: idx + 1 == count });
                }
            }
        }
        if !root_files.is_empty() {
            let root_key = String::new();
            let count = root_files.len();
            let collapsed = !filtering && collapsed_dirs.contains(&root_key);
            rows.push(AssetRow::Folder { key: root_key, label: "root".to_string(), count, collapsed });
            if !collapsed {
                for (idx, path) in root_files.into_iter().enumerate() {
                    rows.push(AssetRow::File { display: path.clone(), path, in_folder: true, is_last: idx + 1 == count });
                }
            }
        }

        let n = rows.len();
        self.asset_sel = self.asset_sel.min(n.saturating_sub(1));
        let mut activate = None;
        let mut toggle_dir = None;
        let mut scroll = false;
        if focused && !style::typing(&ctx) {
            if key(ctx, Key::Slash) {
                fr.request_focus();
            }
            if key(ctx, Key::ArrowDown) && n > 0 {
                self.asset_sel = (self.asset_sel + 1).min(n - 1);
                scroll = true;
            }
            if key(ctx, Key::ArrowUp) {
                self.asset_sel = self.asset_sel.saturating_sub(1);
                scroll = true;
            }
            if key(ctx, Key::Enter) && n > 0 {
                match &rows[self.asset_sel] {
                    AssetRow::Folder { key, .. } => {
                        if !filtering {
                            toggle_dir = Some(key.clone());
                        }
                    }
                    AssetRow::File { path, .. } => {
                        activate = Some(path.clone());
                    }
                }
            }
        }
        if n == 0 {
            ui.add_space(8.0);
            let msg = if self.asset_filter.is_empty() {
                "This project folder is empty.\n\nFile > New script makes a Lua file, File > Import copies in models, images and sounds.".to_string()
            } else {
                format!("No file matches \"{}\".", self.asset_filter)
            };
            ui.add(egui::Label::new(RichText::new(msg).color(DIM())).wrap());
        } else {
            egui::ScrollArea::vertical().id_salt("asset_scroll").auto_shrink([false, false]).show_rows(ui, row_h(), n, |ui, range| {
                for i in range {
                    let row = &rows[i];
                    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), row_h()), Sense::click());
                    let p = ui.painter();
                    let is_sel = i == self.asset_sel && focused;
                    if is_sel {
                        p.rect_filled(rect, 0.0, ACCENT_DIM());
                        p.rect_filled(Rect::from_min_size(rect.min, egui::vec2(2.0, row_h())), 0.0, ACCENT());
                        if scroll {
                            resp.scroll_to_me(None);
                        }
                    } else if resp.hovered() {
                        p.rect_filled(rect, 0.0, PANEL_HI());
                    }
                    match row {
                        AssetRow::Folder { key, label, count, collapsed } => {
                            let arrow = if *collapsed { ">" } else { "v" };
                            let arrow_col = if resp.hovered() { TEXT() } else { DIM() };
                            let arrow_g = p.layout_no_wrap(arrow.to_string(), ui_font(12.5), arrow_col);
                            let name_g = p.layout_no_wrap(label.clone(), ui_font(14.0), TEXT());
                            let count_g = p.layout_no_wrap(count.to_string(), ui_font(12.5), DIM());
                            let clip = p.with_clip_rect(rect.intersect(p.clip_rect()));
                            clip.galley(egui::pos2(rect.left() + 8.0, rect.center().y - arrow_g.size().y / 2.0), arrow_g, arrow_col);
                            clip.galley(egui::pos2(rect.left() + 22.0, rect.center().y - name_g.size().y / 2.0), name_g, TEXT());
                            clip.galley(egui::pos2(rect.right() - 6.0 - count_g.size().x, rect.center().y - count_g.size().y / 2.0), count_g, DIM());
                            if resp.clicked() {
                                self.asset_sel = i;
                                self.focus = Panel::Assets;
                                if !filtering {
                                    toggle_dir = Some(key.clone());
                                }
                            }
                            style::tip(resp, "Click or Enter to expand or collapse folder");
                        }
                        AssetRow::File { path, display, in_folder, is_last } => {
                            let text_x = if *in_folder {
                                let guide_x = rect.left() + 13.0;
                                let v_end = if *is_last { rect.center().y } else { rect.bottom() };
                                p.line_segment([egui::pos2(guide_x, rect.top()), egui::pos2(guide_x, v_end)], Stroke::new(1.0_f32, BORDER()));
                                p.line_segment([egui::pos2(guide_x, rect.center().y), egui::pos2(guide_x + 7.0, rect.center().y)], Stroke::new(1.0_f32, BORDER()));
                                rect.left() + 25.0
                            } else {
                                rect.left() + 8.0
                            };
                            let (kind, col) = kind_of(path);
                            // the type label only shows when it fits next to the name
                            let name_g = p.layout_no_wrap(display.clone(), ui_font(14.5), TEXT());
                            let kind_g = p.layout_no_wrap(kind.to_string(), ui_font(12.5), col);
                            let indent = text_x - rect.left();
                            let fits = indent + name_g.size().x + kind_g.size().x + 16.0 <= rect.width();
                            let clip = p.with_clip_rect(rect.intersect(p.clip_rect()));
                            clip.galley(egui::pos2(text_x, rect.center().y - name_g.size().y / 2.0), name_g, TEXT());
                            if fits {
                                clip.galley(egui::pos2(rect.right() - 6.0 - kind_g.size().x, rect.center().y - kind_g.size().y / 2.0), kind_g, col);
                            }
                            if resp.clicked() {
                                self.asset_sel = i;
                                self.focus = Panel::Assets;
                            }
                            if resp.double_clicked() {
                                activate = Some(path.clone());
                            }
                            let mut open_json: Option<String> = None;
                            let mut attach_script: Option<String> = None;
                            let has_sel = self.selected.is_some();
                            let is_prefab = path.starts_with("prefabs/") && path.ends_with(".json");
                            let kind = kind_of(path).0;
                            resp.context_menu(|ui| {
                                self.asset_sel = i;
                                self.focus = Panel::Assets;
                                if is_prefab {
                                    if ui.button("Add prefab to scene").clicked() {
                                        activate = Some(path.clone());
                                        ui.close_menu();
                                    }
                                    if ui.button("Open JSON").clicked() {
                                        open_json = Some(path.clone());
                                        ui.close_menu();
                                    }
                                } else if kind == "lua" {
                                    if ui.button("Open in code editor").clicked() {
                                        activate = Some(path.clone());
                                        ui.close_menu();
                                    }
                                    if has_sel && ui.button("Attach script to selected").clicked() {
                                        attach_script = Some(path.clone());
                                        ui.close_menu();
                                    }
                                } else if kind == "model" {
                                    if ui.button("Add model to scene").clicked() {
                                        activate = Some(path.clone());
                                        ui.close_menu();
                                    }
                                } else if kind == "image" {
                                    if has_sel && ui.button("Apply texture to selected").clicked() {
                                        activate = Some(path.clone());
                                        ui.close_menu();
                                    }
                                } else if kind == "sound" {
                                    if ui.button("Play sound").clicked() {
                                        activate = Some(path.clone());
                                        ui.close_menu();
                                    }
                                } else if ui.button("Open").clicked() {
                                    activate = Some(path.clone());
                                    ui.close_menu();
                                }
                                ui.separator();
                                if ui.button("Copy path").clicked() {
                                    ctx.copy_text(path.clone());
                                    self.toast("copied path", GREEN());
                                    ui.close_menu();
                                }
                            });
                            if let Some(p) = open_json {
                                self.open_file(ctx, engine, &p);
                            }
                            if let Some(sp) = attach_script {
                                if let Some(h) = self.selected {
                                    if let Some(o) = engine.shared.borrow_mut().world.get_mut(h) {
                                        o.script = sp.clone();
                                    }
                                    self.touched = true;
                                    self.toast(format!("attached {sp}"), GREEN());
                                }
                            }
                            style::tip(resp, "Enter or double-click: open code, add a prefab or model, put a texture on the selected object, or play a sound. Right-click for menu");
                        }
                    }
                }
            });
        }
        if let Some(dir) = toggle_dir {
            if !collapsed_dirs.remove(&dir) {
                collapsed_dirs.insert(dir);
            }
            ctx.data_mut(|d| {
                *d.get_temp_mut_or_default::<std::collections::BTreeSet<String>>(collapsed_id) = collapsed_dirs;
            });
        }
        if let Some(a) = run_action {
            self.run(a, ctx, engine);
        }
        if let Some(f) = activate {
            self.activate_asset(ctx, engine, &f);
        }
    }

    fn activate_asset(&mut self, ctx: &egui::Context, engine: &mut Engine, f: &str) {
        if f.starts_with("prefabs/") && f.ends_with(".json") {
            let stem = Path::new(f).file_stem().and_then(|s| s.to_str()).unwrap_or("");
            if !stem.is_empty() {
                let pos = self.view.cam.pos + self.view.cam.forward() * 6.0;
                let pos = glam::Vec3::new((pos.x * 2.0).round() / 2.0, (pos.y.max(0.5) * 2.0).round() / 2.0, (pos.z * 2.0).round() / 2.0);
                match engine.instantiate_prefab(stem, pos, false) {
                    Ok(h) => {
                        self.selected = Some(h);
                        self.touched = true;
                        self.toast(format!("added prefab {stem}"), GREEN());
                    }
                    Err(e) => self.toast(e, RED()),
                }
                return;
            }
        }
        match kind_of(f).0 {
            "lua" | "json" | "text" => self.open_file(ctx, engine, f),
            "model" => self.add_object(engine, f),
            "image" => {
                if let Some(h) = self.selected {
                    let mut st = engine.shared.borrow_mut();
                    let tex = st.assets.texture(f);
                    match tex {
                        Ok(id) => {
                            if let Some(o) = st.world.get_mut(h) {
                                o.texture_src = f.to_string();
                                o.texture = Some(id);
                            }
                            drop(st);
                            self.touched = true;
                            self.toast(format!("texture {f} applied"), GREEN());
                        }
                        Err(e) => {
                            drop(st);
                            self.toast(e, RED());
                        }
                    }
                } else {
                    self.toast("select an object first to apply a texture", YELLOW());
                }
            }
            "sound" => {
                let path = engine.root.join(f);
                if let Err(e) = engine.shared.borrow_mut().audio.play_file(&path, 1.0, 1.0) {
                    self.toast(e, RED());
                }
            }
            _ => {}
        }
    }

    // ------------------------------------------------------------------ inspector

    pub(super) fn inspector_ui(&mut self, ui: &mut egui::Ui, engine: &mut Engine) {
        let focused = self.focus == Panel::Inspector && !self.game_focus;
        style::panel_header(ui, "Inspector", focused);
        egui::ScrollArea::vertical().id_salt("insp_scroll").auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            match self.selected {
                Some(h) => self.object_inspector(ui, engine, h),
                None => self.project_inspector(ui, engine),
            }
        });
    }

    fn object_inspector(&mut self, ui: &mut egui::Ui, engine: &mut Engine, h: Handle) {
        let Some(mut o) = engine.shared.borrow().world.get(h).cloned() else { return };
        let before_mesh = o.mesh_src.clone();
        let before_tex = o.texture_src.clone();
        let before_body = o.body.clone();
        let mut changed = false;
        let models: Vec<String> = self.files.iter().filter(|f| kind_of(f).0 == "model").cloned().collect();
        let images: Vec<String> = self.files.iter().filter(|f| kind_of(f).0 == "image").cloned().collect();
        let scripts: Vec<String> = self.files.iter().filter(|f| kind_of(f).0 == "lua").cloned().collect();
        let mut open_script = None;
        let mut open_presets = false;
        let mut match_cam = false;
        let first = std::mem::take(&mut self.inspector_focus_req);

        // The retro look keeps the common settings up front and folds the rest away.
        let pk = style::pico();
        section(ui, "Object", true, |ui| {
            let r = text_prop(ui, "Name", &mut o.name, "");
            if first {
                r.request_focus();
            }
            changed |= r.changed();
            if !pk {
                changed |= text_prop(ui, "Tag", &mut o.tag, "none").changed();
            }
        });
        section(ui, "Transform", true, |ui| {
            vec3_prop(ui, "Position", &mut o.pos, 0.05, &mut changed);
            vec3_prop(ui, "Rotation", &mut o.rot, 1.0, &mut changed);
            vec3_prop(ui, "Scale", &mut o.scale, 0.02, &mut changed);
        });
        section(ui, if pk { "Look" } else { "Appearance" }, true, |ui| {
            let mut opts: Vec<&str> = vec![""];
            opts.extend(crate::mesh::PRIMITIVES.iter().copied());
            opts.extend(models.iter().map(|s| s.as_str()));
            combo_prop(ui, "Mesh", &mut o.mesh_src, &opts, &mut changed);
            let mut opts: Vec<&str> = vec!["", "grid", "checker"];
            opts.extend(images.iter().map(|s| s.as_str()));
            combo_prop(ui, "Texture", &mut o.texture_src, &opts, &mut changed);
            color4_prop(ui, "Color", &mut o.color, &mut changed);
            if !pk {
                num_prop(ui, "Tiling", &mut o.tile, 0.1..=64.0, 0.05, &mut changed);
                num_prop(ui, "Glow", &mut o.emissive, 0.0..=4.0, 0.01, &mut changed);
                check_prop(ui, "Visible", &mut o.visible, "", &mut changed);
                check_prop(ui, "Unlit", &mut o.unlit, "ignore lighting", &mut changed);
            }
        });
        section(ui, "Script", true, |ui| {
            let mut opts: Vec<&str> = vec!["", PRESET_OPTION];
            opts.extend(scripts.iter().map(|s| s.as_str()));
            let before = o.script.clone();
            combo_prop(ui, "File", &mut o.script, &opts, &mut changed);
            if o.script == PRESET_OPTION {
                // not a file: opens the searchable preset library instead
                o.script = before;
                open_presets = true;
            }
            if !o.script.is_empty() {
                prop(ui, "", |ui| {
                    if ui.button("Open in editor").clicked() {
                        open_script = Some(o.script.clone());
                    }
                });
                if let Ok(src) = std::fs::read_to_string(engine.root.join(&o.script)) {
                    let vars = crate::project::parse_script_vars(&src);
                    if !vars.is_empty() {
                        ui.add_space(2.0);
                        for (name, default_val) in vars {
                            let is_overridden = o.script_vars.contains_key(&name);
                            let mut val = o.script_vars.get(&name).cloned().unwrap_or(default_val);
                            let mut edited = false;
                            let mut reset = false;
                            ui.push_id(("script_var", &name), |ui| {
                                prop(ui, &name, |ui| {
                                    let w = (full_w(ui) - if is_overridden { 24.0 } else { 0.0 }).max(40.0);
                                    match &mut val {
                                        crate::world::ScriptVar::Bool(b) => {
                                            edited |= style::checkbox(ui, b, "").changed();
                                        }
                                        crate::world::ScriptVar::Num(n) => {
                                            let r = clipped_drag(ui, w, |ui| ui.add_sized([w, field_h()], egui::DragValue::new(n).speed(0.05).max_decimals(3)));
                                            style::drag_lock(&r);
                                            edited |= r.changed();
                                        }
                                        crate::world::ScriptVar::Str(s) => {
                                            edited |= ui.add(egui::TextEdit::singleline(s).desired_width(w)).changed();
                                        }
                                    }
                                    if is_overridden && style::tip(ui.small_button("x"), "Reset to script default").clicked() {
                                        reset = true;
                                    }
                                });
                            });
                            if reset {
                                o.script_vars.remove(&name);
                                changed = true;
                            } else if edited {
                                o.script_vars.insert(name, val);
                                changed = true;
                            }
                        }
                    }
                }
            }
        });
        section(ui, "Physics", !pk, |ui| {
            let mut has_body = o.body.is_some();
            let mut toggled = false;
            check_prop(ui, "Body", &mut has_body, "collides with things", &mut toggled);
            if toggled {
                o.body = has_body.then(BodyDesc::default);
                changed = true;
            }
            if let Some(b) = &mut o.body {
                combo_prop(ui, "Kind", &mut b.kind, &["static", "dynamic", "kinematic", "character"], &mut changed);
                combo_prop(ui, "Shape", &mut b.shape, &["auto", "box", "sphere", "capsule", "cylinder", "mesh"], &mut changed);
                num_prop(ui, "Mass", &mut b.mass, 0.01..=1000.0, 0.05, &mut changed);
                num_prop(ui, "Friction", &mut b.friction, 0.0..=2.0, 0.01, &mut changed);
                num_prop(ui, "Bounce", &mut b.bounce, 0.0..=1.0, 0.01, &mut changed);
                check_prop(ui, "Sensor", &mut b.sensor, "only detects overlaps", &mut changed);
            }
        });
        section(ui, "Light", !pk, |ui| {
            let mut has_light = o.light.is_some();
            let mut toggled = false;
            check_prop(ui, "Light", &mut has_light, "emits light", &mut toggled);
            if toggled {
                o.light = has_light.then(LightDesc::default);
                changed = true;
            }
            if let Some(l) = &mut o.light {
                color_prop(ui, "Color", &mut l.color, &mut changed);
                num_prop(ui, "Range", &mut l.range, 0.5..=60.0, 0.05, &mut changed);
                num_prop(ui, "Intensity", &mut l.intensity, 0.0..=8.0, 0.02, &mut changed);
            }
        });
        section(ui, "Camera", o.camera.is_some(), |ui| {
            let mut has_cam = o.camera.is_some();
            let mut toggled = false;
            check_prop(ui, "Camera", &mut has_cam, "game camera", &mut toggled);
            if toggled {
                o.camera = has_cam.then(crate::world::CameraDesc::default);
                changed = true;
            }
            if let Some(c) = &mut o.camera {
                let is_winner = engine.shared.borrow().world.active_camera_handle() == Some(h);
                let note = if is_winner { "active (in use)" } else if c.active { "waiting (lower priority)" } else { "disabled" };
                check_prop(ui, "Active", &mut c.active, note, &mut changed);
                prop(ui, "Priority", |ui| {
                    let w = full_w(ui);
                    let r = clipped_drag(ui, w, |ui| ui.add_sized([w, field_h()], egui::DragValue::new(&mut c.priority).speed(0.25)));
                    style::drag_lock(&r);
                    changed |= r.changed();
                });
                slider_prop(ui, "FOV", &mut c.fov, 20.0..=120.0, &mut changed);
                prop(ui, "", |ui| {
                    let looking = self.view.look_through == Some(h);
                    if ui.selectable_label(looking, "Look through").clicked() {
                        self.view.look_through = if looking { None } else { Some(h) };
                    }
                    if ui.button("Match editor view").clicked() {
                        match_cam = true;
                    }
                });
            }
        });
        if pk {
            section(ui, "More", false, |ui| {
                changed |= text_prop(ui, "Tag", &mut o.tag, "none").changed();
                num_prop(ui, "Tiling", &mut o.tile, 0.1..=64.0, 0.05, &mut changed);
                num_prop(ui, "Glow", &mut o.emissive, 0.0..=4.0, 0.01, &mut changed);
                check_prop(ui, "Visible", &mut o.visible, "", &mut changed);
                check_prop(ui, "Unlit", &mut o.unlit, "ignore lighting", &mut changed);
            });
        }
        if !o.from_scene {
            ui.add_space(6.0);
            ui.label(RichText::new("Spawned by Lua while playing, so it isn't saved with the scene.").color(DIM()).size(sz(13.0)));
        }
        if let Some(s) = open_script {
            let ctx = ui.ctx().clone();
            self.open_file(&ctx, engine, &s);
        }
        if open_presets {
            self.palette.toggle("preset ");
        }
        if !changed && !match_cam {
            return;
        }
        if changed {
            let running = engine.state != RunState::Editing;
            let mut st = engine.shared.borrow_mut();
            if o.mesh_src != before_mesh {
                o.mesh = if o.mesh_src.is_empty() { None } else { st.assets.mesh(&o.mesh_src).map_err(|e| st.console.error(e)).ok() };
            }
            if o.texture_src != before_tex {
                o.texture = if o.texture_src.is_empty() { None } else { st.assets.texture(&o.texture_src).map_err(|e| st.console.error(e)).ok() };
            }
            let body_changed = o.body != before_body || (o.mesh_src != before_mesh && o.body.is_some());
            o.dirty = true;
            if body_changed && o.body.is_none() {
                if let Some(rb) = o.rb.take() {
                    st.physics.remove_body(rb);
                }
            }
            if let Some(slot) = st.world.get_mut(h) {
                *slot = o;
            }
            if running && body_changed {
                st.create_body(h);
            }
            drop(st);
            self.touched = true;
        }
        if match_cam && self.view.match_camera_to_view(engine, h) {
            self.touched = true;
        }
    }

    fn project_inspector(&mut self, ui: &mut egui::Ui, engine: &mut Engine) {
        let (mut env, mut fx) = {
            let st = engine.shared.borrow();
            (st.world.env.clone(), st.world.fx.clone())
        };
        let (env0, fx0) = (env.clone(), fx.clone());
        let mut changed = false;
        let mut cfg_changed = false;
        let first = std::mem::take(&mut self.inspector_focus_req);
        ui.add(egui::Label::new(RichText::new("Nothing selected. These are the project settings.").color(DIM()).size(sz(13.0))).wrap());
        let pk = style::pico();
        section(ui, "Project", true, |ui| {
            let r = text_prop(ui, "Name", &mut engine.config.name, "");
            if first {
                r.request_focus();
            }
            cfg_changed |= r.changed();
            cfg_changed |= text_prop(ui, "Main file", &mut engine.config.main, "main.lua").changed();
        });
        let mut preset_pick: Option<&'static str> = None;
        let mut advanced = self.prefs.advanced_look;
        section(ui, "Look", true, |ui| {
            prop(ui, "Preset", |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
                    for (id, name, about) in crate::world::LOOK_PRESETS {
                        let on = env.look.preset == *id;
                        if style::tip(ui.selectable_label(on, *name), &format!("{name}: {about}")).clicked() && !on {
                            preset_pick = Some(id);
                        }
                    }
                    if env.look.preset == "custom" {
                        let _ = ui.selectable_label(true, "Custom");
                    }
                });
            });
            slider_prop(ui, "Pixel size", &mut fx.pixel, 1.0..=12.0, &mut changed);
            let before = fx.palette.clone();
            combo_prop(ui, "Palette", &mut fx.palette, crate::palette::NAMES, &mut changed);
            if fx.palette != before {
                fx.palette_colors = crate::palette::named(&fx.palette).unwrap_or_default();
            }
            if fx.palette != "none" {
                slider_prop(ui, "Palette strength", &mut fx.palette_strength, 0.0..=1.0, &mut changed);
            }
            prop(ui, "Advanced", |ui| {
                style::checkbox(ui, &mut advanced, RichText::new("show every dial").color(DIM()));
            });
            if advanced {
                let l = &mut env.look;
                slider_prop(ui, "Smooth lighting", &mut l.smooth_light, 0.0..=1.0, &mut changed);
                slider_prop(ui, "Smooth textures", &mut l.smooth_tex, 0.0..=1.0, &mut changed);
                slider_prop(ui, "Shine", &mut l.shine, 0.0..=1.0, &mut changed);
                slider_prop(ui, "Shadows", &mut l.shadow, 0.0..=1.0, &mut changed);
                slider_prop(ui, "Shadow softness", &mut l.shadow_soft, 0.0..=1.0, &mut changed);
                slider_prop(ui, "Tonemap", &mut l.tonemap, 0.0..=1.0, &mut changed);
                slider_prop(ui, "Wobble", &mut fx.jitter, 0.0..=1.0, &mut changed);
                slider_prop(ui, "Affine warp", &mut fx.affine, 0.0..=1.0, &mut changed);
                slider_prop(ui, "Dither", &mut fx.dither, 0.0..=1.0, &mut changed);
                prop(ui, "Color levels", |ui| {
                    let w = full_w(ui);
                    ui.spacing_mut().slider_width = slider_w(ui, w, "888");
                    changed |= ui.add(egui::Slider::new(&mut fx.levels, 0..=32)).changed();
                });
                slider_prop(ui, "Saturation", &mut fx.saturation, 0.0..=2.0, &mut changed);
                slider_prop(ui, "Contrast", &mut fx.contrast, 0.0..=2.0, &mut changed);
                slider_prop(ui, "Scanlines", &mut fx.scanlines, 0.0..=1.0, &mut changed);
                slider_prop(ui, "Vignette", &mut fx.vignette, 0.0..=1.0, &mut changed);
            }
        });
        if advanced != self.prefs.advanced_look {
            self.prefs.advanced_look = advanced;
            self.prefs.save();
        }
        if let Some(id) = preset_pick {
            self.set_look_preset(engine, id);
            return;
        }
        if env.look != env0.look {
            env.look.preset = "custom".into();
            env.style = if env.look.smooth_light >= 0.5 { Style::Modern } else { Style::Retro };
            if env.look.shadow > 0.0 {
                env.shadows = true;
            }
        }
        section(ui, "Lighting and sky", !pk, |ui| {
            color_prop(ui, "Sky top", &mut env.sky_top, &mut changed);
            color_prop(ui, "Sky bottom", &mut env.sky_bottom, &mut changed);
            color_prop(ui, "Ambient", &mut env.ambient, &mut changed);
            num_prop(ui, "Ambient amt", &mut env.ambient_strength, 0.0..=2.0, 0.01, &mut changed);
            color_prop(ui, "Sun color", &mut env.sun_color, &mut changed);
            num_prop(ui, "Sun amount", &mut env.sun_strength, 0.0..=4.0, 0.01, &mut changed);
            arr3_prop(ui, "Sun direction", &mut env.sun_dir, 0.02, &mut changed);
            color_prop(ui, "Fog color", &mut env.fog_color, &mut changed);
            num_prop(ui, "Fog start", &mut env.fog_start, 0.0..=400.0, 0.5, &mut changed);
            num_prop(ui, "Fog end", &mut env.fog_end, 1.0..=800.0, 0.5, &mut changed);
        });
        section(ui, "Physics", !pk, |ui| {
            arr3_prop(ui, "Gravity", &mut env.gravity, 0.1, &mut changed);
        });
        if cfg_changed {
            engine.scene_dirty = true;
        }
        if changed {
            let mut st = engine.shared.borrow_mut();
            if env.gravity != st.world.env.gravity {
                st.physics.set_gravity(env.gravity);
            }
            st.world.env = env.clone();
            st.world.fx = fx.clone();
            drop(st);
            // Only the fields edited here go into game.json. While playing, the live world also
            // holds whatever Lua changed (palette keys etc.), which must not be saved.
            engine.config.env = merge_changed(&engine.config.env, &env0, &env);
            engine.config.fx = merge_changed(&engine.config.fx, &fx0, &fx);
            engine.scene_dirty = true;
            self.touched = true;
        }
    }

    // ------------------------------------------------------------------ console

    pub(super) fn console_ui(&mut self, ui: &mut egui::Ui, engine: &mut Engine) {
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

    pub(super) fn status_bar(&mut self, ctx: &egui::Context, engine: &Engine, prof: &Profiler) {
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

    pub(super) fn profiler_window(&mut self, ctx: &egui::Context, engine: &Engine, prof: &Profiler) {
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
            let avg = |f: fn(&super::Sample) -> f32| prof.samples.iter().map(f).sum::<f32>() / prof.samples.len().max(1) as f32;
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

    pub(super) fn windows(&mut self, ctx: &egui::Context, engine: &mut Engine) {
        let any = self.show_api || self.show_shortcuts || self.show_about || self.show_prefs;
        if any && !self.game_focus && !self.palette.open && self.dialog.is_none() && !style::typing(&ctx) && key(ctx, Key::Escape) {
            if self.show_prefs {
                self.show_prefs = false;
            } else if self.show_shortcuts {
                self.show_shortcuts = false;
            } else if self.show_about {
                self.show_about = false;
            } else {
                self.show_api = false;
            }
        }
        if self.show_api {
            let mut open = true;
            let (api_pos, api_size) = match self.prefs.api_rect {
                Some(r) => {
                    let (p, s) = style::fit_saved_rect(ctx, r);
                    (p, s)
                }
                None => ([200.0, 70.0], [620.0, 560.0]),
            };
            let api_rect = style::animated_window(
                ctx,
                egui::Id::new("gs_lua_api"),
                "LUA API   F12",
                &mut open,
                Some(api_pos),
                Some(api_size),
                true,
                |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("search").color(DIM()));
                    ui.add(egui::TextEdit::singleline(&mut self.api_filter).desired_width(f32::INFINITY).hint_text(egui::RichText::new("e.g. spawn, raycast, sfx").color(DIM())));
                });
                let doc = include_str!("../../docs/API.md");
                let f = self.api_filter.to_lowercase();
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    for line in doc.lines() {
                        if !f.is_empty() && !line.to_lowercase().contains(&f) {
                            continue;
                        }
                        if let Some(h) = line.strip_prefix("## ").or_else(|| line.strip_prefix("# ")) {
                            ui.add_space(6.0);
                            ui.label(RichText::new(h).color(ACCENT()).strong().size(sz(15.0)));
                        } else if let Some(h) = line.strip_prefix("### ") {
                            ui.label(RichText::new(h).color(CYAN()).strong());
                        } else if line.starts_with("```") {
                        } else {
                            ui.label(RichText::new(line).monospace().size(sz(12.5)));
                        }
                    }
                });
            });
            if let Some(r) = api_rect {
                let new = [r.min.x, r.min.y, r.width(), r.height()];
                let moved = self.prefs.api_rect.map_or(true, |o| o.iter().zip(new).any(|(a, b)| (a - b).abs() > 1.0));
                if moved && !ctx.input(|i| i.pointer.any_down()) {
                    self.prefs.api_rect = Some(new);
                    self.prefs.save();
                }
            }
            self.show_api &= open;
        }
        if self.show_shortcuts {
            let mut open = true;
            style::animated_window(
                ctx,
                egui::Id::new("gs_shortcuts"),
                "KEYBOARD SHORTCUTS   Ctrl+/",
                &mut open,
                Some([240.0, 70.0]),
                Some([560.0, 560.0]),
                true,
                |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    let extra: &[(&str, &str)] = &[
                        ("Alt+F/E/G/V/O/H", "open a menu (arrows + Enter inside)"),
                        ("Esc", "give the keyboard back from the game / close"),
                        ("Tab / Shift+Tab", "next / previous field in a panel"),
                        ("/", "filter the hierarchy or assets list"),
                        ("Up / Down / Enter", "move and activate in lists"),
                        ("WASD QE / IJKL", "fly / turn the editor camera (scene focused)"),
                        ("Arrows, PgUp/PgDn", "move the selected object (Shift = fine)"),
                        ("Ctrl+Left/Right", "rotate the selected object"),
                        ("Ctrl while dragging", "snap the gizmo to the grid"),
                    ];
                    egui::Grid::new("sc_extra").num_columns(2).striped(true).spacing([16.0, 3.0]).show(ui, |ui| {
                        for (k, d) in extra {
                            ui.label(RichText::new(*k).monospace().color(ACCENT()));
                            ui.label(*d);
                            ui.end_row();
                        }
                    });
                    for (menu, name, _) in actions::MENUS.iter().chain(std::iter::once(&(actions::Menu::Hidden, "Other shortcuts", egui::Key::Escape))) {
                        ui.add_space(8.0);
                        ui.label(RichText::new(*name).strong().color(TEXT()));
                        egui::Grid::new(("sc", name)).num_columns(2).striped(true).spacing([16.0, 3.0]).show(ui, |ui| {
                            for a in ACTIONS.iter().filter(|a| a.menu == *menu && !matches!(a.action, actions::Action::Sub(_))) {
                                match &a.shortcut {
                                    Some(sc) => ui.label(RichText::new(actions::shortcut_text(sc)).monospace().color(ACCENT())),
                                    None => ui.label(RichText::new("(palette)").monospace().color(DIM())),
                                };
                                ui.label(a.label);
                                ui.end_row();
                            }
                        });
                    }
                });
            });
            self.show_shortcuts &= open;
        }
        if self.show_about {
            let mut open = true;
            style::animated_window(
                ctx,
                egui::Id::new("gs_about"),
                "ABOUT",
                &mut open,
                Some([300.0, 160.0]),
                None,
                false,
                |ui| {
                ui.label(RichText::new("GameStudio").color(ACCENT()).size(sz(22.0)).strong());
                ui.label(format!("version {}", env!("CARGO_PKG_VERSION")));
                ui.label("A small, fast 3D engine with Lua scripting.");
                ui.label(RichText::new("Rust, wgpu, egui, mlua, rapier3d, rodio, gilrs").color(DIM()));
            });
            self.show_about &= open;
        }
        if self.show_prefs {
            let mut open = true;
            let mut changed = false;
            let scr = ctx.screen_rect();
            let max_w = (scr.width() - 24.0).max(240.0);
            let win_w = (900.0 * style::scale()).min(max_w);
            let max_h = (scr.height() * 0.7).clamp(200.0, 600.0).min((scr.height() - 24.0).max(160.0));
            style::animated_window_at(
                ctx,
                egui::Id::new("gs_prefs").with(self.prefs_opens),
                "Preferences",
                &mut open,
                Some([scr.center().x, scr.center().y]),
                Some([win_w, max_h]),
                true,
                true,
                |ui| {
                ui.set_max_width(win_w - 16.0);
                egui::ScrollArea::vertical()
                    .id_salt("prefs_scroll")
                    .max_height(max_h - 44.0)
                    .max_width(win_w - 16.0)
                    .auto_shrink([false, true])
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                    .show(ui, |ui| {
                ui.set_max_width(win_w - 40.0);
                egui::Grid::new("prefs").num_columns(2).spacing([12.0, 6.0]).max_col_width((win_w - 64.0) * 0.68).show(ui, |ui| {
                    ui.label("look");
                    ui.horizontal_wrapped(|ui| {
                        if ui.selectable_label(self.prefs.pico, "Retro (pixel)").clicked() && !self.prefs.pico {
                            self.prefs.pico = true;
                            changed = true;
                        }
                        if ui.selectable_label(!self.prefs.pico, "Clean").clicked() && self.prefs.pico {
                            self.prefs.pico = false;
                            changed = true;
                        }
                    });
                    ui.end_row();
                    ui.label("font");
                    ui.vertical(|ui| {
                        let auto = self.prefs.font.is_empty();
                        if ui.selectable_label(auto, "Auto (matches the look)").clicked() && !auto {
                            self.prefs.font.clear();
                            changed = true;
                        }
                        for f in style::FONTS {
                            let on = !auto && self.prefs.font == f.name;
                            // each font previews itself
                            let mut fonts_ok = true;
                            if f.data.is_some() && !ui.ctx().fonts(|x| x.families().iter().any(|fam| *fam == egui::FontFamily::Name(f.name.into()))) {
                                fonts_ok = false;
                            }
                            let text = if fonts_ok && f.data.is_some() {
                                RichText::new(format!("{}  ({})", f.name, f.about)).family(egui::FontFamily::Name(f.name.into()))
                            } else {
                                RichText::new(format!("{}  ({})", f.name, f.about))
                            };
                            if ui.selectable_label(on, text).clicked() && !on {
                                self.prefs.font = f.name.to_string();
                                changed = true;
                            }
                        }
                    });
                    ui.end_row();
                    ui.label("cursor");
                    ui.horizontal_wrapped(|ui| {
                        for c in super::code::CursorStyle::ALL {
                            let on = self.prefs.cursor == c.name();
                            if ui.selectable_label(on, c.label()).clicked() && !on {
                                self.prefs.cursor = c.name().to_string();
                                changed = true;
                            }
                        }
                    });
                    ui.end_row();
                    ui.label("colors");
                    ui.vertical(|ui| {
                        let auto = self.prefs.scheme.is_empty();
                        if ui.selectable_label(auto, "Auto (matches the look)").clicked() && !auto {
                            self.prefs.scheme.clear();
                            changed = true;
                        }
                        for s in style::SCHEMES {
                            let on = !auto && self.prefs.scheme == s.name;
                            ui.horizontal_wrapped(|ui| {
                                // little swatch strip: background, panel, bar, accent, text
                                let (r, _) = ui.allocate_exact_size(egui::vec2(60.0, 18.0), Sense::hover());
                                for (i, c) in [s.bg, s.panel, s.bar, s.accent, s.text].iter().enumerate() {
                                    ui.painter().rect_filled(Rect::from_min_size(r.min + egui::vec2(i as f32 * 12.0, 0.0), egui::vec2(12.0, 18.0)), 0.0, *c);
                                }
                                let resp = style::tip(ui.selectable_label(on, s.name), s.about);
                                if resp.clicked() && !on {
                                    self.prefs.scheme = s.name.to_string();
                                    changed = true;
                                }
                            });
                        }
                    });
                    ui.end_row();
                    ui.label("boot screen");
                    changed |= style::checkbox(ui, &mut self.prefs.boot_screen, "short intro with a jingle").changed();
                    ui.end_row();
                    ui.label("UI zoom");
                    changed |= ui.add(egui::Slider::new(&mut self.prefs.ui_scale, 0.6..=2.5).step_by(0.05)).changed();
                    ui.end_row();
                    ui.label("code font size");
                    changed |= ui.add(egui::Slider::new(&mut self.prefs.code_size, 9.0..=28.0).step_by(0.5)).changed();
                    ui.end_row();
                    ui.label("3D sensitivity");
                    changed |= ui.add(egui::Slider::new(&mut self.prefs.look_sensitivity, 0.1..=4.0).step_by(0.05).suffix("x")).changed();
                    ui.end_row();
                    ui.label("polygon counter");
                    changed |= style::checkbox(ui, &mut self.prefs.show_poly_counter, "Show polygon counter").changed();
                    ui.end_row();
                    ui.label("animated caret");
                    changed |= style::checkbox(ui, &mut self.prefs.smooth_caret, "glide + trail + pulse").changed();
                    ui.end_row();
                    ui.label("auto restart");
                    changed |= style::checkbox(ui, &mut self.prefs.auto_restart, "restart on file change").changed();
                    ui.end_row();
                    ui.label("layout (clean look)");
                    ui.horizontal_wrapped(|ui| {
                        changed |= ui.radio_value(&mut self.prefs.layout, Layout::Docked, "docked").changed();
                        changed |= ui.radio_value(&mut self.prefs.layout, Layout::Overlay, "overlay").changed();
                    });
                    ui.end_row();
                });
                    });
            });
            if changed {
                self.prefs.save();
            }
            self.show_prefs &= open;
        }
        let _ = engine;
    }

    // ------------------------------------------------------------------ unsaved changes prompt

    pub(super) fn pending_window(&mut self, ctx: &egui::Context, engine: &mut Engine) {
        let Some(p) = self.pending.clone() else { return };
        let mut choice = None;
        // Plain letters are not used: typing must never throw work away. Discard needs a click or Alt+D.
        if key(ctx, Key::Escape) {
            choice = Some(0);
        }
        if key(ctx, Key::Enter) {
            choice = Some(1);
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::ALT, Key::D)) {
            choice = Some(2);
        }
        let dirty_files: Vec<String> = self.code.tabs.iter().filter(|t| t.dirty()).map(|t| t.path.clone()).collect();
        let screen = ctx.screen_rect();
        egui::Area::new(Id::new("pending")).order(egui::Order::Tooltip).fixed_pos(egui::pos2(screen.center().x - 200.0, screen.center().y - 70.0)).show(ctx, |ui| {
            egui::Frame::new().fill(PANEL_HI()).stroke(Stroke::new(1.0_f32, YELLOW())).inner_margin(egui::Margin::same(12)).show(ui, |ui| {
                ui.set_width(400.0);
                ui.label(RichText::new("UNSAVED CHANGES").color(YELLOW()).strong());
                ui.label("Save first?");
                for f in &dirty_files {
                    ui.label(RichText::new(format!("  {f}")).color(TEXT()));
                }
                if engine.scene_dirty {
                    ui.label(RichText::new("  the scene / project settings").color(TEXT()));
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button(RichText::new("Save  (Enter)").color(GREEN())).clicked() {
                        choice = Some(1);
                    }
                    if ui.button(RichText::new("Discard  (Alt+D)").color(RED())).clicked() {
                        choice = Some(2);
                    }
                    if ui.button("Cancel  (Esc)").clicked() {
                        choice = Some(0);
                    }
                });
                ui.label(RichText::new("Discarded text is kept: File > Restore earlier version").color(DIM()).size(sz(12.0)));
            });
        });
        let Some(c) = choice else { return };
        self.pending = None;
        if c == 0 {
            return;
        }
        if c == 1 {
            self.save(engine, true);
        } else {
            for t in &mut self.code.tabs {
                if t.dirty() {
                    super::history::keep(&engine.root, &t.path, &t.text, "discarded");
                }
                t.text = t.saved.clone();
            }
            engine.scene_dirty = false;
        }
        match p {
            Pending::Quit => self.quit = true,
            Pending::Open(path) => {
                engine.open(path);
                self.on_project_opened(engine);
            }
        }
    }

    // ------------------------------------------------------------------ dialogs

    pub(super) fn dialog_submit(&mut self, ctx: &egui::Context, engine: &mut Engine, kind: Kind, text: String) {
        match kind {
            Kind::NewProject => {
                let dir = dialogs::expand(&text);
                let name = dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "My Game".into());
                match crate::project::create_project(&dir, &name) {
                    Ok(()) => {
                        self.toast(format!("created {}", dir.display()), GREEN());
                        self.open_project(engine, dir);
                    }
                    Err(e) => self.toast(e, RED()),
                }
            }
            Kind::OpenProject => {
                let dir = dialogs::expand(&text);
                if crate::project::is_project(&dir) {
                    self.open_project(engine, std::fs::canonicalize(&dir).unwrap_or(dir));
                } else {
                    self.toast(format!("{} has no main.lua or game.json", dir.display()), RED());
                }
            }
            Kind::NewScript => {
                let mut rel = text.trim_start_matches("./").to_string();
                if !rel.ends_with(".lua") {
                    rel.push_str(".lua");
                }
                let path = engine.root.join(&rel);
                if !path.exists() {
                    if let Some(p) = path.parent() {
                        let _ = std::fs::create_dir_all(p);
                    }
                    if let Err(e) = std::fs::write(&path, crate::project::SCRIPT_TEMPLATE) {
                        self.toast(format!("can't create {rel}: {e}"), RED());
                        return;
                    }
                    engine.rescan();
                }
                self.refresh_files(engine, true);
                self.open_file(ctx, engine, &rel);
                if let Some(h) = self.selected {
                    if let Some(o) = engine.shared.borrow_mut().world.get_mut(h) {
                        if o.script.is_empty() {
                            o.script = rel.clone();
                        }
                    }
                    self.touched = true;
                }
            }
            Kind::NewScene | Kind::RenameScene => {
                let name = crate::project::clean_scene_name(&text);
                if name.is_empty() || crate::project::scene_exists(&engine.root, &name) {
                    self.toast(if name.is_empty() { "type a name".to_string() } else { format!("there already is a scene '{name}'") }, RED());
                    return;
                }
                if engine.scene_dirty {
                    if let Err(e) = engine.save() {
                        self.toast(format!("can't save: {e}"), RED());
                        return;
                    }
                }
                if kind == Kind::NewScene {
                    let ground = crate::project::SceneNode {
                        name: "ground".into(),
                        mesh: "cube".into(),
                        texture: "grid".into(),
                        pos: [0.0, -0.5, 0.0],
                        scale: [20.0, 1.0, 20.0],
                        color: [0.55, 0.75, 0.45, 1.0],
                        tile: 20.0,
                        body: Some(Default::default()),
                        ..Default::default()
                    };
                    let scene = crate::project::Scene { objects: vec![ground] };
                    if let Err(e) = crate::project::save_scene_named(&engine.root, &name, &scene) {
                        self.toast(format!("can't create the scene: {e}"), RED());
                        return;
                    }
                    self.switch_scene(engine, &name);
                    self.toast(format!("new scene '{name}' (Lua: go(\"{name}\"))"), GREEN());
                } else {
                    let old = engine.scene_name.clone();
                    if old == crate::project::MAIN_SCENE {
                        self.toast("the first scene is always called main", YELLOW());
                        return;
                    }
                    let from = engine.root.join(crate::project::scene_rel(&old));
                    if let Err(e) = std::fs::rename(&from, engine.root.join(crate::project::scene_rel(&name))) {
                        self.toast(format!("can't rename: {e}"), RED());
                        return;
                    }
                    engine.scene_name = name.clone();
                    if engine.config.start_scene == old {
                        engine.config.start_scene = name.clone();
                        let _ = crate::project::save_config(&engine.root, &engine.config);
                    }
                    engine.rescan();
                    self.refresh_files(engine, true);
                    self.toast(format!("renamed scene to '{name}'"), GREEN());
                }
            }
            Kind::SavePrefab => {
                let Some(h) = self.selected else {
                    self.toast("select an object first", YELLOW());
                    return;
                };
                let nodes = engine.extract_prefab(h);
                match crate::project::save_prefab(&engine.root, &text, &nodes) {
                    Ok(p) => {
                        engine.rescan();
                        self.refresh_files(engine, true);
                        self.toast(format!("saved prefab {}", p.file_name().unwrap_or_default().to_string_lossy()), GREEN());
                    }
                    Err(e) => self.toast(format!("save prefab failed: {e}"), RED()),
                }
            }
            Kind::ExportGame => {
                let dst = dialogs::expand(&text);
                match super::export::export_game(&engine.root, &dst) {
                    Ok(p) => self.toast(format!("exported game to {}", p.display()), GREEN()),
                    Err(e) => self.toast(format!("export failed: {e}"), RED()),
                }
            }
            Kind::Import => {
                let src = dialogs::expand(&text);
                let Some(name) = src.file_name() else { return };
                let dst_dir = engine.root.join("assets");
                let _ = std::fs::create_dir_all(&dst_dir);
                let dst = dst_dir.join(name);
                match std::fs::copy(&src, &dst) {
                    Ok(_) => {
                        // OBJ files usually come with a material file and textures next to them.
                        if crate::assets::ext_of(&text) == "obj" {
                            let mtl = src.with_extension("mtl");
                            if mtl.exists() {
                                let _ = std::fs::copy(&mtl, dst_dir.join(mtl.file_name().unwrap()));
                            }
                        }
                        let rel = Path::new("assets").join(name).display().to_string();
                        self.refresh_files(engine, true);
                        self.toast(format!("imported {rel}"), GREEN());
                        self.asset_filter = rel;
                        self.focus = Panel::Assets;
                    }
                    Err(e) => self.toast(format!("import failed: {e}"), RED()),
                }
            }
        }
    }
}
