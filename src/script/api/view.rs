//! Camera, environment (sky, light, fog) and pixel effect globals.

use super::*;

/// Camera.
pub(super) fn camera(lua: &Lua, g: &Table) -> LResult<()> {
    let cam = lua.create_table()?;
    cam.set(
        "pos",
        lua.create_function(|lua, (x, y, z): (Option<f32>, Option<f32>, Option<f32>)| {
            let s = sh(lua);
            let mut st = s.borrow_mut();
            let c = &mut st.world.camera;
            if let (Some(x), Some(y), Some(z)) = (x, y, z) {
                c.pos = Vec3::new(x, y, z);
            }
            Ok((c.pos.x, c.pos.y, c.pos.z))
        })?,
    )?;
    cam.set(
        "look_at",
        lua.create_function(|lua, args: Variadic<Value>| {
            let p = point_arg(lua, &args, 0)?;
            sh(lua).borrow_mut().world.camera.look_at(p);
            Ok(())
        })?,
    )?;
    cam.set(
        "angles",
        lua.create_function(|lua, (yaw, pitch): (Option<f32>, Option<f32>)| {
            let s = sh(lua);
            let mut st = s.borrow_mut();
            let c = &mut st.world.camera;
            if let Some(y) = yaw {
                c.yaw = y;
            }
            if let Some(p) = pitch {
                c.pitch = p.clamp(-89.5, 89.5);
            }
            Ok((c.yaw, c.pitch))
        })?,
    )?;
    cam.set(
        "fov",
        lua.create_function(|lua, v: Option<f32>| {
            let s = sh(lua);
            let mut st = s.borrow_mut();
            if let Some(v) = v {
                st.world.camera.fov = v.clamp(5.0, 170.0);
            }
            Ok(st.world.camera.fov)
        })?,
    )?;
    cam.set(
        "ortho",
        lua.create_function(|lua, size: Option<f32>| {
            sh(lua).borrow_mut().world.camera.ortho = size;
            Ok(())
        })?,
    )?;
    cam.set(
        "range",
        lua.create_function(|lua, (near, far): (f32, f32)| {
            let s = sh(lua);
            let mut st = s.borrow_mut();
            st.world.camera.near = near.max(0.001);
            st.world.camera.far = far.max(near + 0.01);
            Ok(())
        })?,
    )?;
    cam.set(
        "forward",
        lua.create_function(|lua, ()| {
            let f = sh(lua).borrow().world.camera.forward();
            Ok((f.x, f.y, f.z))
        })?,
    )?;
    cam.set(
        "right",
        lua.create_function(|lua, ()| {
            let f = sh(lua).borrow().world.camera.right();
            Ok((f.x, f.y, f.z))
        })?,
    )?;
    cam.set(
        "follow",
        lua.create_function(|lua, (obj, dist, height, smooth): (AnyUserData, Option<f32>, Option<f32>, Option<f32>)| {
            let h = obj.borrow::<LObj>()?.0;
            let s = sh(lua);
            let mut st = s.borrow_mut();
            let target = st.world.world_pos(h);
            let dist = dist.unwrap_or(8.0);
            let height = height.unwrap_or(4.0);
            let smooth = smooth.unwrap_or(0.0).clamp(0.0, 0.999);
            let c = &mut st.world.camera;
            let mut flat = Vec3::new(c.pos.x - target.x, 0.0, c.pos.z - target.z);
            if flat.length_squared() < 1e-4 {
                flat = Vec3::Z;
            }
            let want = target + flat.normalize() * dist + Vec3::Y * height;
            c.pos = c.pos.lerp(want, 1.0 - smooth);
            c.look_at(target + Vec3::Y * 0.5);
            Ok(())
        })?,
    )?;
    cam.set(
        "active",
        lua.create_function(|lua, ()| {
            let s = sh(lua);
            let st = s.borrow();
            match st.world.active_camera_handle() {
                Some(h) => Ok(Value::UserData(lua.create_userdata(LObj(h))?)),
                None => Ok(Value::Nil),
            }
        })?,
    )?;
    g.set("cam", cam)?;
    Ok(())
}

/// Environment.
pub(super) fn environment(lua: &Lua, g: &Table) -> LResult<()> {
    func!(lua, g, "style", |lua, name: Option<String>| {
        let s = sh(lua);
        let mut st = s.borrow_mut();
        if let Some(n) = name {
            st.world.apply_look_preset(if n == "modern" { "modern" } else { "retro" });
        }
        Ok(if st.world.env.style == Style::Modern { "modern" } else { "retro" })
    });
    // gfx("ps1") picks a preset, gfx{shine = 1, shadow = 0.5} sets single dials, gfx() returns the preset name.
    func!(lua, g, "gfx", |lua, v: Value| {
        let s = sh(lua);
        let mut st = s.borrow_mut();
        match &v {
            Value::Nil => {}
            Value::String(n) => {
                let n = n.to_str()?.to_string();
                if !st.world.apply_look_preset(&n) {
                    let names: Vec<&str> = crate::world::LOOK_PRESETS.iter().map(|p| p.0).collect();
                    return Err(err(format!("unknown gfx preset '{n}' ({})", names.join(", "))));
                }
            }
            Value::Table(t) => {
                let l = &mut st.world.env.look;
                for (k, f) in [
                    ("smooth_light", &mut l.smooth_light),
                    ("smooth_textures", &mut l.smooth_tex),
                    ("shine", &mut l.shine),
                    ("shadow", &mut l.shadow),
                    ("shadow_soft", &mut l.shadow_soft),
                    ("tonemap", &mut l.tonemap),
                ] {
                    let v = match t.get::<Option<f32>>(k)? {
                        Some(v) => Some(v),
                        None => t.get::<Option<f32>>(camel(k))?,
                    };
                    if let Some(x) = v {
                        *f = x.clamp(0.0, 1.0);
                    }
                }
                l.preset = "custom".into();
            }
            _ => return Err(err("gfx expects a preset name or a table of dials")),
        }
        Ok(st.world.env.look.preset.clone())
    });
    func!(lua, g, "sky", |lua, (top, bottom): (Value, Value)| {
        let s = sh(lua);
        let mut st = s.borrow_mut();
        if let Some(c) = parse_color(&top) {
            st.world.env.sky_top = [c[0], c[1], c[2]];
            st.world.env.sky_bottom = [c[0], c[1], c[2]];
        }
        if let Some(c) = parse_color(&bottom) {
            st.world.env.sky_bottom = [c[0], c[1], c[2]];
        }
        let t = st.world.env.sky_top;
        let b = st.world.env.sky_bottom;
        Ok((color_to_hex([t[0], t[1], t[2], 1.0]), color_to_hex([b[0], b[1], b[2], 1.0])))
    });
    func!(lua, g, "ambient", |lua, (color, strength): (Value, Option<f32>)| {
        let s = sh(lua);
        let mut st = s.borrow_mut();
        if let Some(c) = parse_color(&color) {
            st.world.env.ambient = [c[0], c[1], c[2]];
        }
        if let Some(v) = strength {
            st.world.env.ambient_strength = v;
        }
        let c = st.world.env.ambient;
        Ok((color_to_hex([c[0], c[1], c[2], 1.0]), st.world.env.ambient_strength))
    });
    func!(lua, g, "sun", |lua, (x, y, z, color, strength): (Option<f32>, Option<f32>, Option<f32>, Value, Option<f32>)| {
        let s = sh(lua);
        let mut st = s.borrow_mut();
        if let (Some(x), Some(y), Some(z)) = (x, y, z) {
            st.world.env.sun_dir = [x, y, z];
        }
        if let Some(c) = parse_color(&color) {
            st.world.env.sun_color = [c[0], c[1], c[2]];
        }
        if let Some(v) = strength {
            st.world.env.sun_strength = v;
        }
        let d = st.world.env.sun_dir;
        let c = st.world.env.sun_color;
        Ok((d[0], d[1], d[2], color_to_hex([c[0], c[1], c[2], 1.0]), st.world.env.sun_strength))
    });
    func!(lua, g, "fog", |lua, (start, end, color): (Value, Option<f32>, Value)| {
        let s = sh(lua);
        let mut st = s.borrow_mut();
        if matches!(start, Value::Boolean(false)) {
            st.world.env.fog_start = 1e6;
            st.world.env.fog_end = 1e6 + 1.0;
            return Ok(());
        }
        if let Some(v) = numf(&start) {
            st.world.env.fog_start = v;
        }
        if let Some(v) = end {
            st.world.env.fog_end = v;
        }
        if let Some(c) = parse_color(&color) {
            st.world.env.fog_color = [c[0], c[1], c[2]];
        }
        Ok(())
    });
    func!(lua, g, "shadows", |lua, on: bool| {
        sh(lua).borrow_mut().world.env.shadows = on;
        Ok(())
    });
    func!(lua, g, "gravity", |lua, (x, y, z): (f32, f32, f32)| {
        let s = sh(lua);
        let mut st = s.borrow_mut();
        st.world.env.gravity = [x, y, z];
        st.physics.set_gravity([x, y, z]);
        Ok(())
    });
    Ok(())
}

/// Pixel effects.
pub(super) fn effects(lua: &Lua, g: &Table) -> LResult<()> {
    macro_rules! fx_num {
        ($name:expr, $field:ident, $lo:expr, $hi:expr) => {
            func!(lua, g, $name, |lua, v: Option<f32>| {
                let s = sh(lua);
                let mut st = s.borrow_mut();
                if let Some(v) = v.filter(|v| v.is_finite()) {
                    st.world.fx.$field = v.clamp($lo, $hi);
                }
                Ok(st.world.fx.$field)
            });
        };
    }
    fx_num!("pixel", pixel, 1.0, 32.0);
    fx_num!("dither", dither, 0.0, 1.0);
    fx_num!("scanlines", scanlines, 0.0, 1.0);
    fx_num!("vignette", vignette, 0.0, 1.0);
    fx_num!("jitter", jitter, 0.0, 1.0);
    fx_num!("affine", affine, 0.0, 1.0);
    fx_num!("palette_strength", palette_strength, 0.0, 1.0);
    fx_num!("saturation", saturation, 0.0, 2.0);
    fx_num!("contrast", contrast, 0.0, 2.0);
    func!(lua, g, "colors", |lua, v: Option<u32>| {
        let s = sh(lua);
        let mut st = s.borrow_mut();
        if let Some(v) = v {
            st.world.fx.levels = if v < 2 { 0 } else { v.min(256) };
        }
        Ok(st.world.fx.levels)
    });
    func!(lua, g, "palette", |lua, v: Value| {
        let s = sh(lua);
        let mut st = s.borrow_mut();
        let fx = &mut st.world.fx;
        match &v {
            Value::Nil | Value::Boolean(false) => {
                fx.palette = "none".into();
                fx.palette_colors.clear();
            }
            Value::String(n) => {
                let n = n.to_str()?.to_string();
                if n == "none" {
                    fx.palette = n;
                    fx.palette_colors.clear();
                } else {
                    fx.palette_colors = palette::named(&n).ok_or_else(|| err(format!("unknown palette '{n}' ({})", palette::NAMES.join(", "))))?;
                    fx.palette = n;
                }
            }
            Value::Table(t) => {
                let mut cols = Vec::new();
                for v in t.sequence_values::<Value>() {
                    if let Some(c) = parse_color(&v?) {
                        cols.push([c[0], c[1], c[2]]);
                    }
                }
                cols.truncate(32);
                fx.palette = "custom".into();
                fx.palette_colors = cols;
            }
            _ => return Err(err("palette expects a name, a table of colors or nil")),
        }
        Ok(())
    });
    Ok(())
}
