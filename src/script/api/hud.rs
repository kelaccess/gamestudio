//! 2D HUD drawing and input globals.

use super::*;

pub(super) fn hud_push(lua: &Lua, cmd: HudCmd) {
    sh(lua).borrow_mut().hud.push(cmd);
}

pub(super) fn default_text_size(st: &Shared) -> f32 {
    (st.screen.y / 22.0).clamp(7.0, 40.0).round()
}

impl Shared {
    pub(super) fn renderer_text_width(&self, text: &str, size: f32) -> f32 {
        // Monospace: egui's Hack font advance is ~0.6 em.
        text.chars().count() as f32 * size * 0.6
    }
}

/// 2D HUD.
pub(super) fn hud(lua: &Lua, g: &Table) -> LResult<()> {
    func!(lua, g, "screen", |lua, ()| {
        let s = sh(lua);
        let st = s.borrow();
        Ok((st.screen.x, st.screen.y))
    });
    // BETA (untested): font(name) picks the font for later text() calls; text() also takes a font name as 7th argument.
    func!(lua, g, "font", |lua, name: Option<String>| {
        let id = crate::hud::hud_font_id(name.as_deref().unwrap_or("")).ok_or_else(|| {
            mlua::Error::runtime(format!("unknown font '{}' (try: {})", name.unwrap_or_default(), crate::hud::HUD_FONTS.iter().map(|(k, _)| *k).collect::<Vec<_>>().join(", ")))
        })?;
        sh(lua).borrow_mut().hud_font = id;
        Ok(())
    });
    func!(lua, g, "text", |lua, (txt, x, y, col, size, align, font): (Value, f32, f32, Value, Option<f32>, Option<String>, Option<String>)| {
        let s = sh(lua);
        let mut st = s.borrow_mut();
        let text = match &txt {
            Value::String(s) => s.to_string_lossy().to_string(),
            Value::Integer(i) => i.to_string(),
            Value::Number(n) => {
                if n.fract() == 0.0 {
                    format!("{}", *n as i64)
                } else {
                    format!("{n:.2}")
                }
            }
            Value::Boolean(b) => b.to_string(),
            _ => String::new(),
        };
        // Huge sizes crash the text renderer; nothing above a few screens tall is readable anyway.
        let size = size.filter(|v| v.is_finite()).map_or_else(|| default_text_size(&st), |v| v.clamp(1.0, (st.screen.y * 4.0).max(64.0)));
        let align = match align.as_deref() {
            Some("center") => Align2::CENTER_TOP,
            Some("right") => Align2::RIGHT_TOP,
            _ => Align2::LEFT_TOP,
        };
        let font = font.as_deref().and_then(crate::hud::hud_font_id).unwrap_or(st.hud_font);
        st.hud.push(HudCmd::Text { pos: Pos2::new(x, y), text, size, color: hud_color(&col, [1.0; 4]), align, shadow: true, font });
        Ok(())
    });
    func!(lua, g, "text_size", |lua, ()| Ok(default_text_size(&sh(lua).borrow())));
    func!(lua, g, "rect", |lua, (x, y, w, h, col): (f32, f32, f32, f32, Value)| {
        hud_push(lua, HudCmd::Rect { r: Rect::from_min_size(Pos2::new(x, y), egui::vec2(w, h)), color: hud_color(&col, [1.0; 4]), fill: false });
        Ok(())
    });
    func!(lua, g, "rectfill", |lua, (x, y, w, h, col): (f32, f32, f32, f32, Value)| {
        hud_push(lua, HudCmd::Rect { r: Rect::from_min_size(Pos2::new(x, y), egui::vec2(w, h)), color: hud_color(&col, [1.0; 4]), fill: true });
        Ok(())
    });
    func!(lua, g, "line", |lua, (x1, y1, x2, y2, col, w): (f32, f32, f32, f32, Value, Option<f32>)| {
        hud_push(lua, HudCmd::Line { a: Pos2::new(x1, y1), b: Pos2::new(x2, y2), color: hud_color(&col, [1.0; 4]), width: w.unwrap_or(1.0) });
        Ok(())
    });
    func!(lua, g, "circ", |lua, (x, y, r, col): (f32, f32, f32, Value)| {
        hud_push(lua, HudCmd::Circle { c: Pos2::new(x, y), r, color: hud_color(&col, [1.0; 4]), fill: false });
        Ok(())
    });
    func!(lua, g, "circfill", |lua, (x, y, r, col): (f32, f32, f32, Value)| {
        hud_push(lua, HudCmd::Circle { c: Pos2::new(x, y), r, color: hud_color(&col, [1.0; 4]), fill: true });
        Ok(())
    });
    func!(lua, g, "bar", |lua, (x, y, w, h, frac, col, bg): (f32, f32, f32, f32, f32, Value, Value)| {
        let s = sh(lua);
        let mut st = s.borrow_mut();
        let r = Rect::from_min_size(Pos2::new(x, y), egui::vec2(w, h));
        st.hud.push(HudCmd::Rect { r, color: hud_color(&bg, [0.1, 0.1, 0.12, 0.85]), fill: true });
        let fw = (w - 2.0).max(0.0) * frac.clamp(0.0, 1.0);
        st.hud.push(HudCmd::Rect { r: Rect::from_min_size(Pos2::new(x + 1.0, y + 1.0), egui::vec2(fw, (h - 2.0).max(0.0))), color: hud_color(&col, [0.0, 0.89, 0.21, 1.0]), fill: true });
        Ok(())
    });
    func!(lua, g, "button", |lua, (label, x, y, w, h, col): (String, f32, f32, Option<f32>, Option<f32>, Value)| {
        let s = sh(lua);
        let mut st = s.borrow_mut();
        let size = default_text_size(&st);
        let w = w.unwrap_or_else(|| st.renderer_text_width(&label, size) + size);
        let h = h.unwrap_or(size * 1.6);
        let r = Rect::from_min_size(Pos2::new(x, y), egui::vec2(w, h));
        let m = st.input.mouse_game;
        let hover = r.contains(Pos2::new(m.x, m.y));
        let base = parse_color(&col).unwrap_or([0.16, 0.17, 0.2, 0.92]);
        let fill = if hover { [base[0] * 0.6 + 0.4, base[1] * 0.6 + 0.4, base[2] * 0.6 + 0.4, base[3]] } else { base };
        st.hud.push(HudCmd::Rect { r, color: color32(fill), fill: true });
        st.hud.push(HudCmd::Rect { r, color: if hover { Color32::WHITE } else { Color32::from_gray(150) }, fill: false });
        let font = st.hud_font;
        st.hud.push(HudCmd::Text { pos: r.center(), text: label, size, color: Color32::WHITE, align: Align2::CENTER_CENTER, shadow: true, font });
        Ok(hover && st.input.mbtnp(0))
    });
    func!(lua, g, "world_to_screen", |lua, (x, y, z): (f32, f32, f32)| {
        let s = sh(lua);
        let st = s.borrow();
        Ok(match st.world_to_screen(Vec3::new(x, y, z)) {
            Some(p) => (Some(p.x), Some(p.y)),
            None => (None, None),
        })
    });
    Ok(())
}

/// Input.
pub(super) fn input(lua: &Lua, g: &Table) -> LResult<()> {
    func!(lua, g, "key", |lua, name: String| Ok(sh(lua).borrow().input.key(&name)));
    func!(lua, g, "keyp", |lua, name: String| Ok(sh(lua).borrow().input.keyp(&name)));
    func!(lua, g, "btn", |lua, (name, pad): (String, Option<usize>)| Ok(sh(lua).borrow().input.btn(&name, pad)));
    func!(lua, g, "btnp", |lua, (name, pad): (String, Option<usize>)| Ok(sh(lua).borrow().input.btnp(&name, pad)));
    func!(lua, g, "move", |lua, pad: Option<usize>| {
        let v = sh(lua).borrow().input.move_vec(pad);
        Ok((v.x, v.y))
    });
    func!(lua, g, "look", |lua, pad: Option<usize>| {
        let s = sh(lua);
        let st = s.borrow();
        let i = &st.input;
        let d = i.mouse_delta + Vec2::new(i.axis("rx", pad), -i.axis("ry", pad)) * 12.0;
        Ok((d.x, d.y))
    });
    func!(lua, g, "mouse", |lua, ()| {
        let s = sh(lua);
        let st = s.borrow();
        Ok((st.input.mouse_game.x, st.input.mouse_game.y))
    });
    func!(lua, g, "mbtn", |lua, n: Option<usize>| Ok(sh(lua).borrow().input.mbtn(n.unwrap_or(1).saturating_sub(1))));
    func!(lua, g, "mbtnp", |lua, n: Option<usize>| Ok(sh(lua).borrow().input.mbtnp(n.unwrap_or(1).saturating_sub(1))));
    func!(lua, g, "wheel", |lua, ()| Ok(sh(lua).borrow().input.wheel));
    func!(lua, g, "lock_mouse", |lua, on: bool| {
        sh(lua).borrow_mut().input.want_lock = on;
        Ok(())
    });
    func!(lua, g, "pad_axis", |lua, (name, pad): (String, Option<usize>)| Ok(sh(lua).borrow().input.axis(&name, pad)));
    func!(lua, g, "pads", |lua, ()| Ok(sh(lua).borrow().input.pad_count()));
    func!(lua, g, "mouse_locked", |lua, ()| Ok(sh(lua).borrow().input.want_lock));
    Ok(())
}
