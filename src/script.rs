//! The Lua API. Everything a game can do is registered here as plain global functions
//! (PICO-8 style), plus object handles with properties and methods (Godot style).

use crate::audio::{self, Synth};
use crate::hud::HudCmd;
use crate::palette;
use crate::state::{Shared, SharedRc};
use crate::world::{BodyDesc, Handle, LightDesc, Object, ScriptVar, Style};
use egui::{Align2, Color32, Pos2, Rect};
use glam::{Quat, Vec2, Vec3};
use mlua::{AnyUserData, Function, HookTriggers, Lua, MetaMethod, MultiValue, Table, UserData, UserDataMethods, Value, Variadic, VmState};
use std::cell::Cell;
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, Instant};

type LResult<T> = mlua::Result<T>;

fn sh(lua: &Lua) -> SharedRc {
    lua.app_data_ref::<SharedRc>().expect("shared state").clone()
}

/// snake_case -> camelCase ("find_all" -> "findAll"). Names without `_` come back unchanged.
pub fn camel(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut up = false;
    for (i, c) in name.chars().enumerate() {
        if c == '_' && i > 0 {
            up = true;
        } else if up {
            out.extend(c.to_uppercase());
            up = false;
        } else {
            out.push(c);
        }
    }
    out
}

/// camelCase -> snake_case ("setVel" -> "set_vel").
pub fn snake(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 4);
    for c in name.chars() {
        if c.is_ascii_uppercase() {
            out.push('_');
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// An object name as a camelCase Lua field name: words joined, later words capitalised
/// ("my box" -> "myBox", "door-2" -> "door2", "2nd" -> "_2nd"). Used by `namespace`.
pub fn lua_name(name: &str) -> String {
    let mut s = String::new();
    let mut up = false;
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            if up && !s.is_empty() {
                s.extend(c.to_uppercase());
            } else {
                s.push(c);
            }
            up = false;
        } else {
            up = true;
        }
    }
    if s.is_empty() || s.starts_with(|c: char| c.is_ascii_digit()) {
        s.insert(0, '_');
    }
    s
}

/// The older snake_case form of an object name ("my box" -> "my_box"), still accepted by namespaces.
fn lua_name_snake(name: &str) -> String {
    let mut s: String = name.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect();
    if s.is_empty() || s.starts_with(|c: char| c.is_ascii_digit()) {
        s.insert(0, '_');
    }
    s
}

const LUA_KEYWORDS: &[&str] = &[
    "and", "break", "do", "else", "elseif", "end", "false", "for", "function", "goto", "if", "in", "local", "nil", "not", "or", "repeat",
    "return", "then", "true", "until", "while",
];

fn err(msg: impl Into<String>) -> mlua::Error {
    mlua::Error::RuntimeError(msg.into())
}

#[derive(Clone, Copy)]
pub struct LObj(pub Handle);

fn as_obj(v: &Value) -> Option<Handle> {
    match v {
        Value::UserData(ud) => ud.borrow::<LObj>().ok().map(|o| o.0),
        _ => None,
    }
}

fn num(v: &Value) -> Option<f64> {
    match v {
        Value::Integer(i) => Some(*i as f64),
        Value::Number(n) => Some(*n),
        Value::String(s) => s.to_str().ok()?.parse().ok(),
        _ => None,
    }
}

fn numf(v: &Value) -> Option<f32> {
    num(v).map(|n| n as f32)
}

/// Accepts a PICO-8 palette index (0-15), a hex number (0xff8800), "#ff8800", or {r,g,b[,a]}.
pub fn parse_color(v: &Value) -> Option<[f32; 4]> {
    match v {
        Value::Integer(_) | Value::Number(_) => {
            let n = num(v)? as i64;
            if (0..16).contains(&n) {
                let c = palette::hex_to_rgb(palette::PICO8[n as usize]);
                Some([c[0], c[1], c[2], 1.0])
            } else {
                let c = palette::hex_to_rgb(n as u32);
                Some([c[0], c[1], c[2], 1.0])
            }
        }
        Value::String(s) => {
            let s = s.to_str().ok()?;
            let h = s.trim_start_matches('#');
            let n = u32::from_str_radix(h, 16).ok()?;
            match h.len() {
                6 => {
                    let c = palette::hex_to_rgb(n);
                    Some([c[0], c[1], c[2], 1.0])
                }
                8 => {
                    let c = palette::hex_to_rgb(n >> 8);
                    Some([c[0], c[1], c[2], (n & 255) as f32 / 255.0])
                }
                _ => None,
            }
        }
        Value::Table(t) => {
            let get = |i: i64, k: &str| -> Option<f32> {
                let v: Value = t.raw_get(i).ok()?;
                let v = if v.is_nil() { t.raw_get(k).ok()? } else { v };
                numf(&v)
            };
            let r = get(1, "r")?;
            let g = get(2, "g")?;
            let b = get(3, "b")?;
            let a = get(4, "a").unwrap_or(1.0);
            let scale = if r > 1.0 || g > 1.0 || b > 1.0 { 255.0 } else { 1.0 };
            Some([r / scale, g / scale, b / scale, if a > 1.0 { a / 255.0 } else { a }])
        }
        _ => None,
    }
}

fn color32(c: [f32; 4]) -> Color32 {
    Color32::from_rgba_unmultiplied((c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8, (c[3] * 255.0) as u8)
}

fn hud_color(v: &Value, default: [f32; 4]) -> Color32 {
    color32(parse_color(v).unwrap_or(default))
}

fn color_to_hex(c: [f32; 4]) -> i64 {
    let b = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as i64;
    (b(c[0]) << 16) | (b(c[1]) << 8) | b(c[2])
}

fn key_of(h: Handle) -> i64 {
    h.pack() as i64
}

// ------------------------------------------------------------------ object properties

fn obj_index(lua: &Lua, h: Handle, key: Value) -> LResult<Value> {
    if let Value::String(s) = &key {
        let k = s.to_str()?.to_string();
        let shared = sh(lua);
        let st = shared.borrow();
        if k == "alive" {
            return Ok(Value::Boolean(st.world.alive(h)));
        }
        if k == "id" {
            return Ok(Value::Integer(key_of(h)));
        }
        if let Some(o) = st.world.get(h) {
            let f = |x: f32| Value::Number(x as f64);
            let v = match k.as_str() {
                "x" => Some(f(o.pos.x)),
                "y" => Some(f(o.pos.y)),
                "z" => Some(f(o.pos.z)),
                "rx" => Some(f(o.rot.x)),
                "ry" => Some(f(o.rot.y)),
                "rz" => Some(f(o.rot.z)),
                "sx" => Some(f(o.scale.x)),
                "sy" => Some(f(o.scale.y)),
                "sz" => Some(f(o.scale.z)),
                "scale" => Some(f(o.scale.x)),
                "alpha" => Some(f(o.color[3])),
                "emissive" => Some(f(o.emissive)),
                "tile" => Some(f(o.tile)),
                "color" => Some(Value::Integer(color_to_hex(o.color))),
                "visible" => Some(Value::Boolean(o.visible)),
                "keep" => Some(Value::Boolean(o.keep)),
                "unlit" => Some(Value::Boolean(o.unlit)),
                "name" => Some(Value::String(lua.create_string(&o.name)?)),
                "tag" => Some(Value::String(lua.create_string(&o.tag)?)),
                "mesh" => Some(Value::String(lua.create_string(&o.mesh_src)?)),
                "texture" => Some(Value::String(lua.create_string(&o.texture_src)?)),
                "script" => Some(Value::String(lua.create_string(&o.script)?)),
                "bodyKind" | "body_kind" => match &o.body {
                    Some(b) => Some(Value::String(lua.create_string(&b.kind)?)),
                    None => Some(Value::Nil),
                },
                "sensor" => Some(Value::Boolean(o.body.as_ref().is_some_and(|b| b.sensor))),
                "cameraPriority" | "camera_priority" => o.camera.as_ref().map(|c| Value::Integer(c.priority as i64)),
                "cameraActive" | "camera_active" => Some(Value::Boolean(o.camera.as_ref().is_some_and(|c| c.active))),
                "cameraFov" | "camera_fov" => o.camera.as_ref().map(|c| Value::Number(c.fov as f64)),
                "parent" => match o.parent {
                    Some(p) if st.world.alive(p) => Some(Value::UserData(lua.create_userdata(LObj(p))?)),
                    _ => Some(Value::Nil),
                },
                _ => None,
            };
            if let Some(v) = v {
                return Ok(v);
            }
        }
    }
    let data: Table = lua.named_registry_value("gs_data")?;
    if let Value::Table(t) = data.raw_get::<Value>(key_of(h))? {
        let v: Value = t.raw_get(key.clone())?;
        if !v.is_nil() {
            return Ok(v);
        }
    }
    let classes: Table = lua.named_registry_value("gs_class")?;
    if let Value::Table(c) = classes.raw_get::<Value>(key_of(h))? {
        let v: Value = c.get(key.clone())?;
        if !v.is_nil() {
            return Ok(v);
        }
    }
    // camelCase method names (o:setVel, o:lookAt) map to the snake_case methods; cached per name
    if let Value::String(s) = &key {
        let k = s.to_str()?.to_string();
        if k.chars().any(|c| c.is_ascii_uppercase()) {
            let cache: Table = lua.named_registry_value("gs_camel")?;
            if let Value::Function(f) = cache.raw_get::<Value>(k.as_str())? {
                return Ok(Value::Function(f));
            }
            let ud = lua.create_userdata(LObj(h))?;
            if let Ok(Value::Function(f)) = mlua::ObjectLike::get::<Value>(&ud, snake(&k)) {
                cache.raw_set(k.as_str(), f.clone())?;
                return Ok(Value::Function(f));
            }
        }
    }
    Ok(Value::Nil)
}

fn obj_newindex(lua: &Lua, h: Handle, key: Value, val: Value) -> LResult<()> {
    if let Value::String(s) = &key {
        let k = s.to_str()?.to_string();
        let shared = sh(lua);
        let mut st = shared.borrow_mut();
        let st = &mut *st;
        if st.world.alive(h) {
            let n = numf(&val);
            let mut handled = true;
            let mut rebody = false;
            {
                let o = st.world.get_mut(h).unwrap();
                let setn = |target: &mut f32, dirty: &mut bool| -> LResult<()> {
                    *target = n.ok_or_else(|| err(format!("'{k}' must be a number")))?;
                    *dirty = true;
                    Ok(())
                };
                match k.as_str() {
                    "x" => setn(&mut o.pos.x, &mut o.dirty)?,
                    "y" => setn(&mut o.pos.y, &mut o.dirty)?,
                    "z" => setn(&mut o.pos.z, &mut o.dirty)?,
                    "rx" => setn(&mut o.rot.x, &mut o.dirty)?,
                    "ry" => setn(&mut o.rot.y, &mut o.dirty)?,
                    "rz" => setn(&mut o.rot.z, &mut o.dirty)?,
                    "sx" | "sy" | "sz" | "scale" => {
                        let v = n.ok_or_else(|| err("scale must be a number"))?;
                        match k.as_str() {
                            "sx" => o.scale.x = v,
                            "sy" => o.scale.y = v,
                            "sz" => o.scale.z = v,
                            _ => o.scale = Vec3::splat(v),
                        }
                        rebody = o.rb.is_some();
                    }
                    "alpha" => o.color[3] = n.unwrap_or(1.0),
                    "emissive" => o.emissive = n.unwrap_or(0.0),
                    "tile" => o.tile = n.unwrap_or(1.0),
                    "color" => {
                        let c = parse_color(&val).ok_or_else(|| err("bad color"))?;
                        let a = o.color[3];
                        o.color = c;
                        if !matches!(val, Value::Table(_)) {
                            o.color[3] = a;
                        }
                    }
                    "visible" => o.visible = val.as_boolean().unwrap_or(!val.is_nil()),
                    "keep" => o.keep = val.as_boolean().unwrap_or(!val.is_nil()),
                    "cameraPriority" | "camera_priority" => {
                        let p = n.ok_or_else(|| err("cameraPriority must be a number"))? as i32;
                        o.camera.get_or_insert_with(crate::world::CameraDesc::default).priority = p;
                    }
                    "cameraActive" | "camera_active" => {
                        let a = val.as_boolean().unwrap_or(!val.is_nil());
                        o.camera.get_or_insert_with(crate::world::CameraDesc::default).active = a;
                    }
                    "cameraFov" | "camera_fov" => {
                        let f = n.ok_or_else(|| err("cameraFov must be a number"))?.clamp(10.0, 150.0);
                        o.camera.get_or_insert_with(crate::world::CameraDesc::default).fov = f;
                    }
                    "unlit" => o.unlit = val.as_boolean().unwrap_or(!val.is_nil()),
                    "name" => o.name = val.as_str().map(|s| s.to_string()).unwrap_or_default(),
                    "tag" => o.tag = val.as_str().map(|s| s.to_string()).unwrap_or_default(),
                    _ => handled = false,
                }
            }
            if handled {
                if rebody {
                    st.create_body(h);
                }
                return Ok(());
            }
            match k.as_str() {
                "mesh" => {
                    let name = val.as_str().map(|s| s.to_string()).unwrap_or_default();
                    let id = if name.is_empty() { None } else { Some(st.assets.mesh(&name).map_err(err)?) };
                    let o = st.world.get_mut(h).unwrap();
                    o.mesh_src = name;
                    o.mesh = id;
                    return Ok(());
                }
                "texture" => {
                    let name = val.as_str().map(|s| s.to_string()).unwrap_or_default();
                    let id = if name.is_empty() { None } else { Some(st.assets.texture(&name).map_err(err)?) };
                    let o = st.world.get_mut(h).unwrap();
                    o.texture_src = name;
                    o.texture = id;
                    return Ok(());
                }
                "parent" => {
                    let p = as_obj(&val);
                    // keep the world transform when re-parenting
                    let world_m = st.world.world_matrix(h);
                    let parent_m = p.map(|p| st.world.world_matrix(p)).unwrap_or(glam::Mat4::IDENTITY);
                    let local = parent_m.inverse() * world_m;
                    let (s, r, t) = local.to_scale_rotation_translation();
                    let o = st.world.get_mut(h).unwrap();
                    o.parent = p;
                    o.pos = t;
                    o.scale = s;
                    o.rot = crate::world::quat_to_euler(r);
                    return Ok(());
                }
                _ => {}
            }
        }
    }
    let data: Table = lua.named_registry_value("gs_data")?;
    let t = match data.raw_get::<Value>(key_of(h))? {
        Value::Table(t) => t,
        _ => {
            let t = lua.create_table()?;
            data.raw_set(key_of(h), t.clone())?;
            t
        }
    };
    t.raw_set(key, val)
}

fn vec3_args(args: &[Value], at: usize) -> Option<Vec3> {
    if let Some(h) = args.get(at).and_then(as_obj) {
        let _ = h;
        return None;
    }
    Some(Vec3::new(
        numf(args.get(at)?)?,
        numf(args.get(at + 1)?)?,
        numf(args.get(at + 2)?)?,
    ))
}

/// Reads either an object (its world position) or three numbers starting at `at`.
fn point_arg(lua: &Lua, args: &[Value], at: usize) -> LResult<Vec3> {
    if let Some(h) = args.get(at).and_then(as_obj) {
        return Ok(sh(lua).borrow().world.world_pos(h));
    }
    vec3_args(args, at).ok_or_else(|| err("expected x, y, z or an object"))
}

impl UserData for LObj {
    fn add_methods<M: UserDataMethods<Self>>(m: &mut M) {
        m.add_meta_method(MetaMethod::Index, |lua, this, key: Value| obj_index(lua, this.0, key));
        m.add_meta_method(MetaMethod::NewIndex, |lua, this, (key, val): (Value, Value)| obj_newindex(lua, this.0, key, val));
        m.add_meta_method(MetaMethod::Eq, |_, this, other: Value| Ok(as_obj(&other) == Some(this.0)));
        m.add_meta_method(MetaMethod::ToString, |lua, this, ()| {
            let s = sh(lua);
            let st = s.borrow();
            Ok(match st.world.get(this.0) {
                Some(o) => format!("object<{}>", o.name),
                None => "object<destroyed>".to_string(),
            })
        });

        m.add_method("destroy", |lua, this, ()| {
            sh(lua).borrow_mut().destroy(this.0);
            Ok(())
        });
        m.add_method("pos", |lua, this, ()| {
            let s = sh(lua);
            let st = s.borrow();
            let p = st.world.get(this.0).map(|o| o.pos).unwrap_or(Vec3::ZERO);
            Ok((p.x, p.y, p.z))
        });
        m.add_method("world_pos", |lua, this, ()| {
            let p = sh(lua).borrow().world.world_pos(this.0);
            Ok((p.x, p.y, p.z))
        });
        m.add_method("set_pos", |lua, this, (x, y, z): (f32, f32, f32)| {
            if let Some(o) = sh(lua).borrow_mut().world.get_mut(this.0) {
                o.pos = Vec3::new(x, y, z);
                o.dirty = true;
            }
            Ok(())
        });
        m.add_method("move", |lua, this, (x, y, z): (f32, f32, f32)| {
            if let Some(o) = sh(lua).borrow_mut().world.get_mut(this.0) {
                o.pos += Vec3::new(x, y, z);
                o.dirty = true;
            }
            Ok(())
        });
        m.add_method("move_local", |lua, this, (x, y, z): (f32, f32, f32)| {
            if let Some(o) = sh(lua).borrow_mut().world.get_mut(this.0) {
                o.pos += o.quat() * Vec3::new(x, y, z);
                o.dirty = true;
            }
            Ok(())
        });
        m.add_method("turn", |lua, this, (x, y, z): (f32, Option<f32>, Option<f32>)| {
            if let Some(o) = sh(lua).borrow_mut().world.get_mut(this.0) {
                // turn(deg) spins around Y; turn(x, y, z) for all axes
                match (y, z) {
                    (None, None) => o.rot.y += x,
                    _ => o.rot += Vec3::new(x, y.unwrap_or(0.0), z.unwrap_or(0.0)),
                }
                o.dirty = true;
            }
            Ok(())
        });
        m.add_method("look_at", |lua, this, args: Variadic<Value>| {
            let target = point_arg(lua, &args, 0)?;
            let s = sh(lua);
            let mut st = s.borrow_mut();
            let from = st.world.world_pos(this.0);
            if let Some(o) = st.world.get_mut(this.0) {
                let d = target - from;
                if d.length_squared() > 1e-8 {
                    let d = d.normalize();
                    o.rot.y = (-d.x).atan2(-d.z).to_degrees();
                    o.rot.x = d.y.clamp(-1.0, 1.0).asin().to_degrees();
                    o.rot.z = 0.0;
                    o.dirty = true;
                }
            }
            Ok(())
        });
        m.add_method("forward", |lua, this, ()| {
            let s = sh(lua);
            let st = s.borrow();
            let q = st.world.get(this.0).map(|o| o.quat()).unwrap_or(Quat::IDENTITY);
            let f = q * Vec3::NEG_Z;
            Ok((f.x, f.y, f.z))
        });
        m.add_method("right", |lua, this, ()| {
            let s = sh(lua);
            let st = s.borrow();
            let q = st.world.get(this.0).map(|o| o.quat()).unwrap_or(Quat::IDENTITY);
            let f = q * Vec3::X;
            Ok((f.x, f.y, f.z))
        });
        m.add_method("dist", |lua, this, args: Variadic<Value>| {
            let p = point_arg(lua, &args, 0)?;
            Ok(sh(lua).borrow().world.world_pos(this.0).distance(p))
        });
        m.add_method("body", |lua, this, (kind, opts): (Option<String>, Option<Table>)| {
            let desc = body_desc(kind.as_deref().unwrap_or("dynamic"), opts.as_ref())?;
            let s = sh(lua);
            let mut st = s.borrow_mut();
            if let Some(o) = st.world.get_mut(this.0) {
                o.body = Some(desc);
            }
            st.create_body(this.0);
            Ok(())
        });
        m.add_method("impulse", |lua, this, (x, y, z): (f32, f32, f32)| {
            let s = sh(lua);
            let mut st = s.borrow_mut();
            if let Some(rb) = st.world.get(this.0).and_then(|o| o.rb) {
                st.physics.impulse(rb, Vec3::new(x, y, z));
            }
            Ok(())
        });
        m.add_method("push", |lua, this, (x, y, z): (f32, f32, f32)| {
            let s = sh(lua);
            let mut st = s.borrow_mut();
            if let Some(rb) = st.world.get(this.0).and_then(|o| o.rb) {
                st.physics.force(rb, Vec3::new(x, y, z));
            }
            Ok(())
        });
        m.add_method("vel", |lua, this, ()| {
            let s = sh(lua);
            let st = s.borrow();
            let v = st.world.get(this.0).and_then(|o| o.rb).map(|rb| st.physics.velocity(rb)).unwrap_or(Vec3::ZERO);
            Ok((v.x, v.y, v.z))
        });
        m.add_method("set_vel", |lua, this, (x, y, z): (Option<f32>, Option<f32>, Option<f32>)| {
            let s = sh(lua);
            let mut st = s.borrow_mut();
            if let Some(rb) = st.world.get(this.0).and_then(|o| o.rb) {
                let cur = st.physics.velocity(rb);
                st.physics.set_velocity(rb, Vec3::new(x.unwrap_or(cur.x), y.unwrap_or(cur.y), z.unwrap_or(cur.z)));
            }
            Ok(())
        });
        m.add_method("grounded", |lua, this, ()| {
            let s = sh(lua);
            let st = s.borrow();
            Ok(st.world.get(this.0).and_then(|o| o.rb).is_some_and(|rb| st.physics.grounded(rb)))
        });
        m.add_method("touching", |lua, this, other: Value| {
            let s = sh(lua);
            let st = s.borrow();
            let list = st.world.get(this.0).and_then(|o| o.rb).map(|rb| st.physics.touching(rb)).unwrap_or_default();
            if let Some(o) = as_obj(&other) {
                return Ok(Value::Boolean(list.contains(&o)));
            }
            if let Value::String(tag) = &other {
                let tag = tag.to_str()?;
                return Ok(Value::Boolean(list.iter().any(|h| st.world.get(*h).is_some_and(|o| o.tag == *tag || o.name == *tag))));
            }
            let t = lua.create_table()?;
            for h in list.into_iter().filter(|h| st.world.alive(*h)) {
                t.raw_push(LObj(h))?;
            }
            Ok(Value::Table(t))
        });
        // trigger zones: what came in / went out this frame (no argument: a list; object or tag: a bool)
        for (method, entering) in [("entered", true), ("exited", false)] {
            m.add_method(method, move |lua, this, other: Value| {
                let s = sh(lua);
                let st = s.borrow();
                let map = if entering { &st.entered } else { &st.left };
                let list = map.get(&this.0).cloned().unwrap_or_default();
                if let Some(o) = as_obj(&other) {
                    return Ok(Value::Boolean(list.contains(&o)));
                }
                if let Value::String(tag) = &other {
                    let tag = tag.to_str()?;
                    return Ok(Value::Boolean(list.iter().any(|h| st.world.get(*h).is_some_and(|o| o.tag == *tag || o.name == *tag))));
                }
                let t = lua.create_table()?;
                for h in list {
                    t.raw_push(LObj(h))?;
                }
                Ok(Value::Table(t))
            });
        }
        m.add_method("camera", |lua, this, (priority, fov, active): (Value, Option<f32>, Option<bool>)| {
            let s = sh(lua);
            let mut st = s.borrow_mut();
            if let Some(o) = st.world.get_mut(this.0) {
                if matches!(priority, Value::Boolean(false)) {
                    o.camera = None;
                } else {
                    let mut c = o.camera.clone().unwrap_or_default();
                    if let Some(p) = numf(&priority) {
                        c.priority = p as i32;
                    }
                    if let Some(f) = fov {
                        c.fov = f.clamp(10.0, 150.0);
                    }
                    if let Some(a) = active {
                        c.active = a;
                    }
                    o.camera = Some(c);
                }
            }
            Ok(())
        });
        m.add_method("light", |lua, this, (color, range, intensity): (Value, Option<f32>, Option<f32>)| {
            let s = sh(lua);
            let mut st = s.borrow_mut();
            if let Some(o) = st.world.get_mut(this.0) {
                if matches!(color, Value::Boolean(false)) {
                    o.light = None;
                } else {
                    let mut l = o.light.clone().unwrap_or_default();
                    if let Some(c) = parse_color(&color) {
                        l.color = [c[0], c[1], c[2]];
                    }
                    if let Some(r) = range {
                        l.range = r;
                    }
                    if let Some(i) = intensity {
                        l.intensity = i;
                    }
                    o.light = Some(l);
                }
            }
            Ok(())
        });
        m.add_method("clone", |lua, this, ()| {
            let h = {
                let s = sh(lua);
                let mut st = s.borrow_mut();
                let Some(o) = st.world.get(this.0).cloned() else { return Ok(Value::Nil) };
                let mut o = o;
                o.rb = None;
                o.from_scene = false;
                o.name = st.world.unique_name(&o.name);
                let make_body = o.body.is_some();
                st.spawn(o, make_body)
            };
            attach_pending(lua)?;
            Ok(Value::UserData(lua.create_userdata(LObj(h))?))
        });
        m.add_method("children", |lua, this, ()| {
            let s = sh(lua);
            let st = s.borrow();
            let t = lua.create_table()?;
            for c in st.world.children(this.0) {
                t.raw_push(LObj(c))?;
            }
            Ok(t)
        });
        m.add_method("child", |lua, this, name: String| {
            let s = sh(lua);
            let st = s.borrow();
            Ok(st.world.children(this.0).into_iter().find(|c| st.world.get(*c).is_some_and(|o| o.name == name)).map(LObj))
        });
    }
}

fn body_desc(kind: &str, opts: Option<&Table>) -> LResult<BodyDesc> {
    let mut d = BodyDesc { kind: kind.to_string(), ..Default::default() };
    if !["static", "dynamic", "kinematic", "character"].contains(&kind) {
        return Err(err(format!("unknown body kind '{kind}' (static, dynamic, kinematic, character)")));
    }
    if let Some(t) = opts {
        if let Ok(s) = t.get::<String>("shape") {
            d.shape = s;
        }
        if let Ok(v) = t.get::<f32>("mass") {
            d.mass = v;
        }
        if let Ok(v) = t.get::<f32>("friction") {
            d.friction = v;
        }
        if let Ok(v) = t.get::<f32>("bounce") {
            d.bounce = v;
        }
        if let Value::Boolean(v) = t.get::<Value>("sensor")? {
            d.sensor = v;
        }
    }
    Ok(d)
}

// ------------------------------------------------------------------ object scripts

fn load_class(lua: &Lua, path: &str) -> LResult<Table> {
    let cache: Table = lua.named_registry_value("gs_classes")?;
    if let Value::Table(t) = cache.raw_get::<Value>(path)? {
        return Ok(t);
    }
    let root = sh(lua).borrow().root.clone();
    let full = project_path(&root, path).ok_or_else(|| err(format!("script '{path}' is outside the project folder")))?;
    let src = std::fs::read_to_string(&full).map_err(|e| err(format!("can't read script '{path}': {e}")))?;
    let v: Value = lua.load(src).set_name(format!("@{path}")).eval()?;
    let t = match v {
        Value::Table(t) => t,
        _ => return Err(err(format!("{path}: an object script must `return` a table of functions"))),
    };
    cache.raw_set(path, t.clone())?;
    Ok(t)
}

/// Attaches scripts to newly spawned objects and runs their `init`.
pub fn attach_pending(lua: &Lua) -> LResult<()> {
    loop {
        let (h, path, script_vars) = {
            let s = sh(lua);
            let mut st = s.borrow_mut();
            if st.pending_scripts.is_empty() {
                return Ok(());
            }
            let h = st.pending_scripts.remove(0);
            match st.world.get(h) {
                Some(o) if !o.script.is_empty() => (h, o.script.clone(), o.script_vars.clone()),
                _ => continue,
            }
        };
        let class = load_class(lua, &path)?;
        let classes: Table = lua.named_registry_value("gs_class")?;
        classes.raw_set(key_of(h), class.clone())?;
        if !script_vars.is_empty() {
            let data: Table = lua.named_registry_value("gs_data")?;
            let t = match data.raw_get::<Value>(key_of(h))? {
                Value::Table(t) => t,
                _ => {
                    let t = lua.create_table()?;
                    data.raw_set(key_of(h), t.clone())?;
                    t
                }
            };
            for (k, v) in script_vars {
                let lv = match v {
                    ScriptVar::Bool(b) => Value::Boolean(b),
                    ScriptVar::Num(n) => Value::Number(n),
                    ScriptVar::Str(s) => Value::String(lua.create_string(&s)?),
                };
                t.raw_set(k, lv)?;
            }
        }
        if let Some(f) = get_fn(&class, "init")? {
            f.call::<()>(LObj(h))?;
        }
    }
}

/// Calls `method(self, ...)` on every live object that has a script defining it.
pub fn call_objects(lua: &Lua, method: &str, dt: Option<f32>) -> LResult<()> {
    let classes: Table = lua.named_registry_value("gs_class")?;
    let data: Table = lua.named_registry_value("gs_data")?;
    let shared = sh(lua);
    let dead: Vec<Handle> = std::mem::take(&mut shared.borrow_mut().dead_handles);
    for h in dead {
        let k = key_of(h);
        classes.raw_set(k, Value::Nil)?;
        data.raw_set(k, Value::Nil)?;
    }
    let mut list: Vec<(i64, Table)> = Vec::new();
    for pair in classes.pairs::<i64, Table>() {
        let (k, v) = pair?;
        list.push((k, v));
    }
    list.sort_by_key(|(k, _)| *k as u32);
    for (k, class) in list {
        let h = Handle::unpack(k as u64);
        if !shared.borrow().world.alive(h) {
            classes.raw_set(k, Value::Nil)?;
            data.raw_set(k, Value::Nil)?;
            continue;
        }
        if let Some(f) = get_fn(&class, method)? {
            match dt {
                Some(dt) => f.call::<()>((LObj(h), dt))?,
                None => f.call::<()>(LObj(h))?,
            }
        }
    }
    Ok(())
}

/// A function stored under `name` or its camelCase twin (`on_enter` / `onEnter`).
pub fn get_fn(t: &Table, name: &str) -> LResult<Option<Function>> {
    if let Value::Function(f) = t.get::<Value>(name)? {
        return Ok(Some(f));
    }
    if name.contains('_') {
        if let Value::Function(f) = t.get::<Value>(camel(name))? {
            return Ok(Some(f));
        }
    }
    Ok(None)
}

/// Trigger zone events of this frame: object scripts' `on_enter(self, other)` / `on_exit(self, other)`
/// and the global `on_enter(zone, other)` / `on_exit(zone, other)` in main.lua.
pub fn call_triggers(lua: &Lua) -> LResult<()> {
    let (mut ent, mut left) = {
        let s = sh(lua);
        let st = s.borrow();
        if st.entered.is_empty() && st.left.is_empty() {
            return Ok(());
        }
        let ent: Vec<(Handle, Vec<Handle>)> = st.entered.iter().map(|(k, v)| (*k, v.clone())).collect();
        let left: Vec<(Handle, Vec<Handle>)> = st.left.iter().map(|(k, v)| (*k, v.clone())).collect();
        (ent, left)
    };
    ent.sort_by_key(|(h, _)| h.pack());
    left.sort_by_key(|(h, _)| h.pack());
    let classes: Table = lua.named_registry_value("gs_class")?;
    let globals = lua.globals();
    for (list, method) in [(left, "on_exit"), (ent, "on_enter")] {
        for (zone, others) in list {
            for other in others {
                if !sh(lua).borrow().world.alive(zone) {
                    break;
                }
                if let Value::Table(c) = classes.raw_get::<Value>(key_of(zone))? {
                    if let Some(f) = get_fn(&c, method)? {
                        f.call::<()>((LObj(zone), LObj(other)))?;
                    }
                }
                if let Some(f) = get_fn(&globals, method)? {
                    f.call::<()>((LObj(zone), LObj(other)))?;
                }
            }
        }
    }
    Ok(())
}

// ------------------------------------------------------------------ spawn

fn spawn_from(lua: &Lua, kind: &str, opts: Option<&Table>) -> LResult<Handle> {
    let mut o = Object { name: kind.rsplit('/').next().unwrap_or(kind).split('.').next().unwrap_or(kind).to_string(), ..Default::default() };
    match kind {
        "empty" | "" => {}
        "light" => {
            o.light = Some(LightDesc::default());
            o.name = "light".into();
        }
        "camera" => {
            o.camera = Some(crate::world::CameraDesc::default());
            o.visible = false;
            o.name = "camera".into();
        }
        _ => o.mesh_src = kind.to_string(),
    }
    let mut make_body = false;
    if let Some(t) = opts {
        let gf = |k: &str| -> Option<f32> { t.get::<Value>(k).ok().and_then(|v| numf(&v)) };
        if let Some(v) = gf("x") {
            o.pos.x = v;
        }
        if let Some(v) = gf("y") {
            o.pos.y = v;
        }
        if let Some(v) = gf("z") {
            o.pos.z = v;
        }
        if let Some(v) = gf("rx") {
            o.rot.x = v;
        }
        if let Some(v) = gf("ry") {
            o.rot.y = v;
        }
        if let Some(v) = gf("rz") {
            o.rot.z = v;
        }
        match t.get::<Value>("scale")? {
            Value::Table(s) => {
                o.scale = Vec3::new(s.get::<f32>(1).unwrap_or(1.0), s.get::<f32>(2).unwrap_or(1.0), s.get::<f32>(3).unwrap_or(1.0))
            }
            v => {
                if let Some(s) = numf(&v) {
                    o.scale = Vec3::splat(s);
                }
            }
        }
        if let Some(v) = gf("sx") {
            o.scale.x = v;
        }
        if let Some(v) = gf("sy") {
            o.scale.y = v;
        }
        if let Some(v) = gf("sz") {
            o.scale.z = v;
        }
        if let Some(c) = parse_color(&t.get::<Value>("color")?) {
            o.color = c;
        }
        if let Some(a) = gf("alpha") {
            o.color[3] = a;
        }
        if let Ok(s) = t.get::<String>("texture") {
            o.texture_src = s;
        }
        if let Ok(s) = t.get::<String>("name") {
            o.name = s;
        }
        if let Ok(s) = t.get::<String>("tag") {
            o.tag = s;
        }
        if let Ok(s) = t.get::<String>("script") {
            o.script = s;
        }
        if let Value::Boolean(b) = t.get::<Value>("unlit")? {
            o.unlit = b;
        }
        if let Value::Boolean(b) = t.get::<Value>("keep")? {
            o.keep = b;
        }
        if let Value::Boolean(b) = t.get::<Value>("visible")? {
            o.visible = b;
        }
        if let Some(v) = gf("emissive") {
            o.emissive = v;
        }
        if let Some(v) = gf("tile") {
            o.tile = v;
        }
        if let Some(p) = as_obj(&t.get::<Value>("parent")?) {
            o.parent = Some(p);
        }
        match t.get::<Value>("body")? {
            Value::String(s) => {
                o.body = Some(body_desc(&s.to_str()?, None)?);
                make_body = true;
            }
            Value::Table(bt) => {
                let kind = bt.get::<String>("kind").unwrap_or_else(|_| "dynamic".into());
                o.body = Some(body_desc(&kind, Some(&bt))?);
                make_body = true;
            }
            Value::Boolean(true) => {
                o.body = Some(body_desc("dynamic", None)?);
                make_body = true;
            }
            _ => {}
        }
        match t.get::<Value>("light")? {
            Value::Boolean(true) => o.light = Some(LightDesc::default()),
            Value::Table(lt) => {
                let mut l = LightDesc::default();
                if let Some(c) = parse_color(&lt.get::<Value>("color")?) {
                    l.color = [c[0], c[1], c[2]];
                }
                if let Ok(r) = lt.get::<f32>("range") {
                    l.range = r;
                }
                if let Ok(i) = lt.get::<f32>("intensity") {
                    l.intensity = i;
                }
                o.light = Some(l);
            }
            _ => {}
        }
    }
    let s = sh(lua);
    let mut st = s.borrow_mut();
    if o.name.is_empty() {
        o.name = "object".into();
    }
    Ok(st.spawn(o, make_body))
}

// ------------------------------------------------------------------ registration

fn hud_push(lua: &Lua, cmd: HudCmd) {
    sh(lua).borrow_mut().hud.push(cmd);
}

fn default_text_size(st: &Shared) -> f32 {
    (st.screen.y / 22.0).clamp(7.0, 40.0).round()
}

pub fn register(lua: &Lua) -> LResult<()> {
    let g = lua.globals();
    lua.set_named_registry_value("gs_data", lua.create_table()?)?;
    lua.set_named_registry_value("gs_class", lua.create_table()?)?;
    lua.set_named_registry_value("gs_classes", lua.create_table()?)?;
    lua.set_named_registry_value("gs_camel", lua.create_table()?)?;

    macro_rules! func {
        ($name:expr, $f:expr) => {
            g.set($name, lua.create_function($f)?)?;
        };
    }

    // ---- console / misc
    func!("print", |lua, args: Variadic<Value>| {
        let parts: Vec<String> = args
            .iter()
            .map(|v| match v {
                Value::String(s) => s.to_string_lossy().to_string(),
                Value::Nil => "nil".into(),
                Value::Boolean(b) => b.to_string(),
                Value::Integer(i) => i.to_string(),
                Value::Number(n) => {
                    if n.fract() == 0.0 && n.abs() < 1e15 {
                        format!("{}", *n as i64)
                    } else {
                        format!("{n:.4}").trim_end_matches('0').to_string()
                    }
                }
                Value::UserData(ud) => match ud.borrow::<LObj>() {
                    Ok(o) => {
                        let s = sh(lua);
                        let st = s.borrow();
                        st.world.get(o.0).map(|o| format!("object<{}>", o.name)).unwrap_or("object<destroyed>".into())
                    }
                    Err(_) => "userdata".into(),
                },
                other => format!("{}", other.type_name()),
            })
            .collect();
        sh(lua).borrow_mut().console.info(parts.join("  "));
        Ok(())
    });
    func!("warn", |lua, msg: String| {
        sh(lua).borrow_mut().console.warn(msg);
        Ok(())
    });
    func!("time", |lua, ()| Ok(sh(lua).borrow().time));
    func!("frame", |lua, ()| Ok(sh(lua).borrow().frame));
    func!("fps", |lua, ()| Ok(sh(lua).borrow().fps.round()));
    func!("stats", |lua, ()| {
        let s = sh(lua);
        let st = s.borrow();
        let t = lua.create_table()?;
        t.set("objects", st.world.count())?;
        t.set("drawn", st.stats.instances)?;
        t.set("culled", st.stats.culled)?;
        t.set("draw_calls", st.stats.draw_calls)?;
        t.set("triangles", st.stats.triangles)?;
        t.set("width", st.stats.game_size[0])?;
        t.set("height", st.stats.game_size[1])?;
        t.set("cpu_ms", st.cpu_ms)?;
        t.set("drawCalls", st.stats.draw_calls)?;
        t.set("cpuMs", st.cpu_ms)?;
        Ok(t)
    });
    func!("quit", |lua, ()| {
        sh(lua).borrow_mut().quit_requested = true;
        Ok(())
    });
    func!("restart", |lua, ()| {
        sh(lua).borrow_mut().restart_requested = true;
        Ok(())
    });
    func!("file_exists", |lua, path: String| {
        Ok(sh(lua).borrow().assets.resolve(&path).exists())
    });

    // ---- objects
    func!("spawn", |lua, (kind, opts): (String, Option<Table>)| {
        let h = spawn_from(lua, &kind, opts.as_ref())?;
        attach_pending(lua)?;
        Ok(LObj(h))
    });
    func!("spawn_prefab", |lua, (name, opts): (String, Option<Table>)| {
        let root_h = {
            let s = sh(lua);
            let mut st = s.borrow_mut();
            let mut nodes = crate::project::load_prefab(&st.root, &name).map_err(err)?;
            if nodes.is_empty() {
                return Err(err(format!("prefab '{name}' is empty")));
            }
            let root_idx = nodes.iter().position(|n| n.parent.is_none()).unwrap_or(0);
            let mut custom_name: Option<String> = None;
            if let Some(t) = &opts {
                let gf = |k: &str| -> Option<f32> { t.get::<Value>(k).ok().and_then(|v| numf(&v)) };
                let r = &mut nodes[root_idx];
                if let Some(v) = gf("x") {
                    r.pos[0] = v;
                }
                if let Some(v) = gf("y") {
                    r.pos[1] = v;
                }
                if let Some(v) = gf("z") {
                    r.pos[2] = v;
                }
                if let Some(v) = gf("rx") {
                    r.rot[0] = v;
                }
                if let Some(v) = gf("ry") {
                    r.rot[1] = v;
                }
                if let Some(v) = gf("rz") {
                    r.rot[2] = v;
                }
                if let Ok(n) = t.get::<String>("name") {
                    custom_name = Some(n);
                }
                if let Ok(tag) = t.get::<String>("tag") {
                    r.tag = tag;
                }
            }
            let h = crate::engine::spawn_prefab_nodes(&mut st, &nodes, true, false).map_err(err)?;
            if let Some(n) = custom_name {
                if let Some(o) = st.world.get_mut(h) {
                    o.name = n;
                }
            }
            h
        };
        attach_pending(lua)?;
        Ok(LObj(root_h))
    });
    func!("find", |lua, name: String| Ok(sh(lua).borrow().world.find(&name).map(LObj)));
    func!("find_all", |lua, name: Option<String>| {
        let s = sh(lua);
        let st = s.borrow();
        let t = lua.create_table()?;
        for (h, o) in st.world.iter() {
            if name.as_ref().is_none_or(|n| o.name == *n || o.tag == *n) {
                t.raw_push(LObj(h))?;
            }
        }
        Ok(t)
    });

    // namespace("s"): a global table where every named scene object is a field (s.player, s.my_box).
    // Looked up live, so objects spawned later appear and removed ones become nil.
    func!("namespace", |lua, name: Option<String>| {
        let name = name.unwrap_or_default();
        if name.is_empty() || lua_name(&name) != name || LUA_KEYWORDS.contains(&name.as_str()) {
            return Err(err(format!("namespace needs a plain name, e.g. namespace(\"s\") (got \"{name}\")")));
        }
        let globals = lua.globals();
        let existing: Value = globals.raw_get(name.as_str())?;
        let is_ns = matches!(&existing, Value::Table(t) if t.metatable().is_some_and(|m| m.raw_get::<bool>("__namespace").unwrap_or(false)));
        if !existing.is_nil() && !is_ns {
            return Err(err(format!("namespace(\"{name}\"): '{name}' is already used (a built-in or one of your globals); pick another name")));
        }
        let t = lua.create_table()?;
        let mt = lua.create_table()?;
        mt.raw_set("__namespace", true)?;
        mt.raw_set(
            "__index",
            lua.create_function(|lua, (_t, k): (Table, String)| {
                let s = sh(lua);
                let st = s.borrow();
                let h = st.world.find(&k).or_else(|| st.world.iter().find(|(_, o)| !o.name.is_empty() && (lua_name(&o.name) == k || lua_name_snake(&o.name) == k)).map(|(h, _)| h));
                Ok(h.map(LObj))
            })?,
        )?;
        mt.raw_set(
            "__newindex",
            lua.create_function(|_, (_t, k, _v): (Table, String, Value)| -> mlua::Result<()> {
                Err(err(format!("can't set '{k}' here: a namespace only holds the scene's objects (rename objects in the editor)")))
            })?,
        )?;
        mt.raw_set(
            "__pairs",
            lua.create_function(|lua, _t: Table| {
                let s = sh(lua);
                let st = s.borrow();
                let all = lua.create_table()?;
                for (h, o) in st.world.iter() {
                    if !o.name.is_empty() {
                        all.raw_set(lua_name(&o.name), LObj(h))?;
                    }
                }
                let next: Function = lua.globals().get("next")?;
                Ok((next, all, Value::Nil))
            })?,
        )?;
        t.set_metatable(Some(mt));
        globals.raw_set(name.as_str(), t.clone())?;
        Ok(t)
    });

    // ---- scenes
    // go("level2") switches scene at the end of this frame (Lua globals stay, objects with keep = true too).
    func!("go", |lua, name: String| {
        let s = sh(lua);
        let mut st = s.borrow_mut();
        if !crate::project::scene_exists(&st.root, &name) {
            let all = crate::project::list_scenes(&st.root).join(", ");
            return Err(err(format!("no scene called '{name}' (scenes: {all})")));
        }
        st.scene_request = Some(name);
        Ok(())
    });
    func!("scene", |lua, ()| Ok(sh(lua).borrow().scene_name.clone()));
    func!("scenes", |lua, ()| {
        let root = sh(lua).borrow().root.clone();
        lua.create_sequence_from(crate::project::list_scenes(&root))
    });

    // ---- camera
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

    // ---- environment
    func!("style", |lua, name: Option<String>| {
        let s = sh(lua);
        let mut st = s.borrow_mut();
        if let Some(n) = name {
            st.world.apply_look_preset(if n == "modern" { "modern" } else { "retro" });
        }
        Ok(if st.world.env.style == Style::Modern { "modern" } else { "retro" })
    });
    // gfx("ps1") picks a preset, gfx{shine = 1, shadow = 0.5} sets single dials, gfx() returns the preset name.
    func!("gfx", |lua, v: Value| {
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
    func!("sky", |lua, (top, bottom): (Value, Value)| {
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
    func!("ambient", |lua, (color, strength): (Value, Option<f32>)| {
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
    func!("sun", |lua, (x, y, z, color, strength): (Option<f32>, Option<f32>, Option<f32>, Value, Option<f32>)| {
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
    func!("fog", |lua, (start, end, color): (Value, Option<f32>, Value)| {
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
    func!("shadows", |lua, on: bool| {
        sh(lua).borrow_mut().world.env.shadows = on;
        Ok(())
    });
    func!("gravity", |lua, (x, y, z): (f32, f32, f32)| {
        let s = sh(lua);
        let mut st = s.borrow_mut();
        st.world.env.gravity = [x, y, z];
        st.physics.set_gravity([x, y, z]);
        Ok(())
    });

    // ---- pixel effects
    macro_rules! fx_num {
        ($name:expr, $field:ident, $lo:expr, $hi:expr) => {
            func!($name, |lua, v: Option<f32>| {
                let s = sh(lua);
                let mut st = s.borrow_mut();
                if let Some(v) = v {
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
    func!("colors", |lua, v: Option<u32>| {
        let s = sh(lua);
        let mut st = s.borrow_mut();
        if let Some(v) = v {
            st.world.fx.levels = if v < 2 { 0 } else { v.min(256) };
        }
        Ok(st.world.fx.levels)
    });
    func!("palette", |lua, v: Value| {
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

    // ---- 2D HUD
    func!("screen", |lua, ()| {
        let s = sh(lua);
        let st = s.borrow();
        Ok((st.screen.x, st.screen.y))
    });
    func!("text", |lua, (txt, x, y, col, size, align): (Value, f32, f32, Value, Option<f32>, Option<String>)| {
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
        let size = size.unwrap_or_else(|| default_text_size(&st));
        let align = match align.as_deref() {
            Some("center") => Align2::CENTER_TOP,
            Some("right") => Align2::RIGHT_TOP,
            _ => Align2::LEFT_TOP,
        };
        st.hud.push(HudCmd::Text { pos: Pos2::new(x, y), text, size, color: hud_color(&col, [1.0; 4]), align, shadow: true });
        Ok(())
    });
    func!("text_size", |lua, ()| Ok(default_text_size(&sh(lua).borrow())));
    func!("rect", |lua, (x, y, w, h, col): (f32, f32, f32, f32, Value)| {
        hud_push(lua, HudCmd::Rect { r: Rect::from_min_size(Pos2::new(x, y), egui::vec2(w, h)), color: hud_color(&col, [1.0; 4]), fill: false });
        Ok(())
    });
    func!("rectfill", |lua, (x, y, w, h, col): (f32, f32, f32, f32, Value)| {
        hud_push(lua, HudCmd::Rect { r: Rect::from_min_size(Pos2::new(x, y), egui::vec2(w, h)), color: hud_color(&col, [1.0; 4]), fill: true });
        Ok(())
    });
    func!("line", |lua, (x1, y1, x2, y2, col, w): (f32, f32, f32, f32, Value, Option<f32>)| {
        hud_push(lua, HudCmd::Line { a: Pos2::new(x1, y1), b: Pos2::new(x2, y2), color: hud_color(&col, [1.0; 4]), width: w.unwrap_or(1.0) });
        Ok(())
    });
    func!("circ", |lua, (x, y, r, col): (f32, f32, f32, Value)| {
        hud_push(lua, HudCmd::Circle { c: Pos2::new(x, y), r, color: hud_color(&col, [1.0; 4]), fill: false });
        Ok(())
    });
    func!("circfill", |lua, (x, y, r, col): (f32, f32, f32, Value)| {
        hud_push(lua, HudCmd::Circle { c: Pos2::new(x, y), r, color: hud_color(&col, [1.0; 4]), fill: true });
        Ok(())
    });
    func!("bar", |lua, (x, y, w, h, frac, col, bg): (f32, f32, f32, f32, f32, Value, Value)| {
        let s = sh(lua);
        let mut st = s.borrow_mut();
        let r = Rect::from_min_size(Pos2::new(x, y), egui::vec2(w, h));
        st.hud.push(HudCmd::Rect { r, color: hud_color(&bg, [0.1, 0.1, 0.12, 0.85]), fill: true });
        let fw = (w - 2.0).max(0.0) * frac.clamp(0.0, 1.0);
        st.hud.push(HudCmd::Rect { r: Rect::from_min_size(Pos2::new(x + 1.0, y + 1.0), egui::vec2(fw, (h - 2.0).max(0.0))), color: hud_color(&col, [0.0, 0.89, 0.21, 1.0]), fill: true });
        Ok(())
    });
    func!("button", |lua, (label, x, y, w, h, col): (String, f32, f32, Option<f32>, Option<f32>, Value)| {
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
        st.hud.push(HudCmd::Text { pos: r.center(), text: label, size, color: Color32::WHITE, align: Align2::CENTER_CENTER, shadow: true });
        Ok(hover && st.input.mbtnp(0))
    });
    func!("world_to_screen", |lua, (x, y, z): (f32, f32, f32)| {
        let s = sh(lua);
        let st = s.borrow();
        Ok(match st.world_to_screen(Vec3::new(x, y, z)) {
            Some(p) => (Some(p.x), Some(p.y)),
            None => (None, None),
        })
    });

    // ---- input
    func!("key", |lua, name: String| Ok(sh(lua).borrow().input.key(&name)));
    func!("keyp", |lua, name: String| Ok(sh(lua).borrow().input.keyp(&name)));
    func!("btn", |lua, (name, pad): (String, Option<usize>)| Ok(sh(lua).borrow().input.btn(&name, pad)));
    func!("btnp", |lua, (name, pad): (String, Option<usize>)| Ok(sh(lua).borrow().input.btnp(&name, pad)));
    func!("move", |lua, pad: Option<usize>| {
        let v = sh(lua).borrow().input.move_vec(pad);
        Ok((v.x, v.y))
    });
    func!("look", |lua, pad: Option<usize>| {
        let s = sh(lua);
        let st = s.borrow();
        let i = &st.input;
        let d = i.mouse_delta + Vec2::new(i.axis("rx", pad), -i.axis("ry", pad)) * 12.0;
        Ok((d.x, d.y))
    });
    func!("mouse", |lua, ()| {
        let s = sh(lua);
        let st = s.borrow();
        Ok((st.input.mouse_game.x, st.input.mouse_game.y))
    });
    func!("mbtn", |lua, n: Option<usize>| Ok(sh(lua).borrow().input.mbtn(n.unwrap_or(1).saturating_sub(1))));
    func!("mbtnp", |lua, n: Option<usize>| Ok(sh(lua).borrow().input.mbtnp(n.unwrap_or(1).saturating_sub(1))));
    func!("wheel", |lua, ()| Ok(sh(lua).borrow().input.wheel));
    func!("lock_mouse", |lua, on: bool| {
        sh(lua).borrow_mut().input.want_lock = on;
        Ok(())
    });
    func!("pad_axis", |lua, (name, pad): (String, Option<usize>)| Ok(sh(lua).borrow().input.axis(&name, pad)));
    func!("pads", |lua, ()| Ok(sh(lua).borrow().input.pad_count()));
    func!("mouse_locked", |lua, ()| Ok(sh(lua).borrow().input.want_lock));

    // ---- audio
    func!("sfx", |lua, (name, vol, pitch): (String, Option<f32>, Option<f32>)| {
        let s = sh(lua);
        let mut st = s.borrow_mut();
        let v = vol.unwrap_or(1.0);
        let p = pitch.unwrap_or(1.0);
        if let Some(asset) = audio::load_sfx_asset(&st.assets.root, &name) {
            st.audio.play_sfx_asset(&asset, v, p);
            return Ok(());
        }
        if let Some(mut syn) = audio::preset(&name) {
            syn.vol = (syn.vol * v.max(0.0)).clamp(0.0, 1.0);
            syn.freq = (syn.freq * p.max(0.05)).max(10.0);
            syn.slide *= p.max(0.05);
            st.audio.play_synth(&syn);
            return Ok(());
        }
        let mut full = st.assets.resolve(&name);
        if !full.exists() {
            for ext in ["wav", "ogg", "mp3"] {
                let candidate = st.assets.root.join("assets").join(format!("{name}.{ext}"));
                if candidate.exists() {
                    full = candidate;
                    break;
                }
            }
        }
        if let Err(e) = st.audio.play_file(&full, v, p) {
            st.console.error(e);
        }
        Ok(())
    });
    func!("music", |lua, (path, vol): (String, Option<f32>)| {
        let s = sh(lua);
        let mut st = s.borrow_mut();
        let full = st.assets.resolve(&path);
        if let Err(e) = st.audio.play_music(&full, vol.unwrap_or(0.7)) {
            st.console.error(e);
        }
        Ok(())
    });
    func!("stop_music", |lua, ()| {
        sh(lua).borrow_mut().audio.stop_music();
        Ok(())
    });
    func!("synth", |lua, (p, overrides): (Value, Option<Table>)| {
        let mut syn = match &p {
            Value::String(n) => {
                let n = n.to_str()?.to_string();
                audio::preset(&n).ok_or_else(|| err(format!("unknown synth preset '{n}' (jump, coin, hit, explode, laser, powerup, blip, step, lose)")))?
            }
            _ => Synth::default(),
        };
        let tables: Vec<&Table> = match (&p, &overrides) {
            (Value::Table(t), _) => vec![t],
            (_, Some(t)) => vec![t],
            _ => vec![],
        };
        for t in tables {
            if let Ok(w) = t.get::<String>("wave") {
                syn.wave = audio::wave_from_name(&w);
            }
            match t.get::<Value>("freq")? {
                Value::String(n) => syn.freq = audio::note_freq(&n.to_str()?).unwrap_or(syn.freq),
                v => {
                    if let Some(f) = numf(&v) {
                        syn.freq = f;
                    }
                }
            }
            if let Ok(v) = t.get::<f32>("slide") {
                syn.slide = v;
            }
            if let Ok(v) = t.get::<f32>("dur") {
                syn.dur = v;
            }
            if let Ok(v) = t.get::<f32>("vol") {
                syn.vol = v;
            }
            if let Ok(v) = t.get::<f32>("attack") {
                syn.attack = v;
            }
            if let Ok(v) = t.get::<f32>("release") {
                syn.release = v;
            }
            if let Ok(v) = t.get::<f32>("vibrato") {
                syn.vibrato = v;
            }
            if let Ok(v) = t.get::<f32>("arp") {
                syn.arp = v;
            }
        }
        sh(lua).borrow_mut().audio.play_synth(&syn);
        Ok(())
    });
    func!("beep", |lua, (freq, dur, wave): (Value, Option<f32>, Option<String>)| {
        let f = match &freq {
            Value::String(n) => audio::note_freq(&n.to_str()?).unwrap_or(440.0),
            v => numf(v).unwrap_or(440.0),
        };
        let syn = Synth { freq: f, dur: dur.unwrap_or(0.12), wave: audio::wave_from_name(wave.as_deref().unwrap_or("square")), vol: 0.35, ..Default::default() };
        sh(lua).borrow_mut().audio.play_synth(&syn);
        Ok(())
    });
    func!("note", |_, name: String| Ok(audio::note_freq(&name)));

    // ---- physics
    func!("raycast", |lua, (ox, oy, oz, dx, dy, dz, max): (f32, f32, f32, f32, f32, f32, Option<f32>)| {
        let s = sh(lua);
        let st = s.borrow();
        let mut out = MultiValue::new();
        if let Some((h, dist, p, n)) = st.physics.raycast(Vec3::new(ox, oy, oz), Vec3::new(dx, dy, dz), max.unwrap_or(1000.0), None) {
            let vals = [
                Value::UserData(lua.create_userdata(LObj(h))?),
                Value::Number(dist as f64),
                Value::Number(p.x as f64),
                Value::Number(p.y as f64),
                Value::Number(p.z as f64),
                Value::Number(n.x as f64),
                Value::Number(n.y as f64),
                Value::Number(n.z as f64),
            ];
            for v in vals {
                out.push_back(v);
            }
        }
        Ok(out)
    });

    // ---- small math helpers (PICO-8 flavour)
    func!("rnd", |lua, v: Value| -> LResult<Value> {
        let r: f64 = lua.globals().get::<Table>("math")?.get::<Function>("random")?.call(())?;
        Ok(match &v {
            Value::Table(t) => {
                let n = t.raw_len();
                if n == 0 {
                    Value::Nil
                } else {
                    t.raw_get((r * n as f64) as i64 + 1)?
                }
            }
            v => Value::Number(r * num(v).unwrap_or(1.0)),
        })
    });
    func!("flr", |_, v: f64| Ok(v.floor()));
    func!("ceil", |_, v: f64| Ok(v.ceil()));
    func!("clamp", |_, (v, a, b): (f64, f64, f64)| Ok(v.max(a).min(b)));
    func!("lerp", |_, (a, b, t): (f64, f64, f64)| Ok(a + (b - a) * t));
    func!("sgn", |_, v: f64| Ok(if v < 0.0 { -1.0 } else { 1.0 }));
    func!("approach", |_, (v, target, step): (f64, f64, f64)| {
        Ok(if v < target { (v + step).min(target) } else { (v - step).max(target) })
    });

    Ok(())
}

impl Shared {
    fn renderer_text_width(&self, text: &str, size: f32) -> f32 {
        // Monospace: egui's Hack font advance is ~0.6 em.
        text.chars().count() as f32 * size * 0.6
    }
}

/// Longest a single entry into Lua (init, one update/draw frame, a console line) may run before it
/// is stopped as a runaway loop.
const WATCHDOG_LIMIT: Duration = Duration::from_secs(3);
/// Memory cap for one game's Lua state.
const LUA_MEMORY_LIMIT: usize = 512 * 1024 * 1024;

/// Start time of the current entry into Lua, checked by the instruction hook.
struct Watchdog(Cell<Instant>);

/// Restarts the runaway-loop timer. Call before every entry into Lua (init, each frame, eval).
pub fn arm_watchdog(lua: &Lua) {
    if let Some(w) = lua.app_data_ref::<Watchdog>() {
        w.0.set(Instant::now());
    }
}

/// Creates a fresh Lua state with the whole API registered.
pub fn new_lua(shared: SharedRc, root: &Path) -> LResult<Lua> {
    let lua = Lua::new();
    lua.set_app_data(shared);
    lua.set_app_data(Watchdog(Cell::new(Instant::now())));
    lua.set_hook(HookTriggers::new().every_nth_instruction(20_000), |lua, _| {
        let started = lua.app_data_ref::<Watchdog>().map(|w| w.0.get());
        if started.is_some_and(|t| t.elapsed() > WATCHDOG_LIMIT) {
            return Err(err(format!(
                "script stopped: it ran for more than {} seconds without finishing (endless loop?)",
                WATCHDOG_LIMIT.as_secs()
            )));
        }
        Ok(VmState::Continue)
    });
    lua.set_memory_limit(LUA_MEMORY_LIMIT)?;
    register(&lua)?;
    add_camel_aliases(&lua)?;
    sandbox(&lua, root)?;
    let pkg: Table = lua.globals().get("package")?;
    let r = root.display();
    pkg.set("path", format!("{r}/?.lua;{r}/scripts/?.lua;{r}/?/init.lua"))?;
    Ok(lua)
}

/// Resolves `name` against the project root and refuses anything that ends up outside it
/// (`..`, absolute paths elsewhere, symlinks pointing out).
fn project_path(root: &Path, name: &str) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    for c in root.join(name).components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other),
        }
    }
    let canon_root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    // Check the deepest part of the path that exists, so symlinks can't lead out of the project.
    let mut probe = out.clone();
    let real = loop {
        if let Ok(p) = probe.canonicalize() {
            break p;
        }
        if !probe.pop() {
            break out.clone();
        }
    };
    (real.starts_with(&canon_root) && out.starts_with(root)).then_some(out)
}

/// Game scripts may read and write files inside their own project only, and can't run programs,
/// load native libraries or touch the environment. Time and date functions stay.
fn sandbox(lua: &Lua, root: &Path) -> LResult<()> {
    let g = lua.globals();
    let os: Table = g.get("os")?;
    for name in ["execute", "exit", "remove", "rename", "tmpname", "getenv", "setlocale"] {
        os.set(name, Value::Nil)?;
    }
    let pkg: Table = g.get("package")?;
    pkg.set("cpath", "")?;
    pkg.set("loadlib", Value::Nil)?;
    let root = root.to_path_buf();
    let safe = lua.create_function(move |_, name: String| {
        project_path(&root, &name)
            .map(|p| p.display().to_string())
            .ok_or_else(|| err(format!("'{name}' is outside the project folder")))
    })?;
    lua.load(
        r#"
        local safe = ...
        local open, lines, dofile0, loadfile0 = io.open, io.lines, dofile, loadfile
        io.open = function(p, m) return open(safe(p), m) end
        io.lines = function(p, ...) if p == nil then return lines() end return lines(safe(p), ...) end
        io.popen, io.input, io.output = nil, nil, nil
        dofile = function(p) return dofile0(safe(p)) end
        loadfile = function(p, ...) return loadfile0(safe(p), ...) end
        "#,
    )
    .set_name("=sandbox")
    .call::<()>(safe)
}

/// Every snake_case API name also exists as camelCase (`find_all` = `findAll`, `cam.look_at` = `cam.lookAt`).
/// Object methods are handled in `obj_index`.
fn add_camel_aliases(lua: &Lua) -> LResult<()> {
    let add = |t: &Table| -> LResult<()> {
        let mut pairs = Vec::new();
        for kv in t.pairs::<Value, Value>() {
            let (k, v) = kv?;
            if let Value::String(k) = k {
                let k = k.to_str()?.to_string();
                if k.contains('_') && !k.starts_with('_') && !k.starts_with("gs_") && matches!(v, Value::Function(_) | Value::Table(_)) {
                    pairs.push((camel(&k), v));
                }
            }
        }
        for (k, v) in pairs {
            if t.raw_get::<Value>(k.as_str())?.is_nil() {
                t.raw_set(k, v)?;
            }
        }
        Ok(())
    };
    let g = lua.globals();
    add(&g)?;
    let skip = ["package", "string", "table", "math", "io", "os", "coroutine", "utf8", "debug", "_G"];
    let mut tables = Vec::new();
    for kv in g.pairs::<String, Value>() {
        let (k, v) = kv?;
        if let Value::Table(t) = v {
            if !skip.contains(&k.as_str()) {
                tables.push(t);
            }
        }
    }
    for t in tables {
        add(&t)?;
    }
    Ok(())
}

/// Extracts "file.lua:LINE:" from a Lua error message.
pub fn error_location(msg: &str) -> Option<(String, usize)> {
    for (i, _) in msg.match_indices(".lua:") {
        let start = msg[..i].rfind(|c: char| c.is_whitespace() || c == '"' || c == '\'' || c == '[' || c == '\n').map(|p| p + 1).unwrap_or(0);
        let file = &msg[start..i + 4];
        let rest = &msg[i + 5..];
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        if let Ok(line) = digits.parse() {
            return Some((file.to_string(), line));
        }
    }
    None
}

#[cfg(test)]
mod sandbox_tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    fn project() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("gs_sandbox_test_{}", std::process::id()));
        std::fs::create_dir_all(dir.join("scripts")).unwrap();
        dir.canonicalize().unwrap()
    }

    fn lua_for(root: &Path) -> Lua {
        new_lua(Rc::new(RefCell::new(Shared::new(root.to_path_buf()))), root).unwrap()
    }

    #[test]
    fn project_paths_stay_inside_the_project() {
        let root = project();
        assert_eq!(project_path(&root, "scripts/a.lua"), Some(root.join("scripts/a.lua")));
        assert_eq!(project_path(&root, "scripts/../save.txt"), Some(root.join("save.txt")));
        assert_eq!(project_path(&root, "../outside.txt"), None);
        assert_eq!(project_path(&root, "/etc/passwd"), None);
    }

    #[test]
    fn scripts_cannot_run_programs_or_leave_the_project() {
        let root = project();
        let lua = lua_for(&root);
        let run = |code: &str| lua.load(code).exec();
        assert!(run("assert(os.execute == nil and io.popen == nil and os.remove == nil and os.getenv == nil)").is_ok());
        assert!(run("assert(package.loadlib == nil and package.cpath == '')").is_ok());
        assert!(run("assert(type(os.time()) == 'number' and type(os.clock()) == 'number')").is_ok());
        assert!(run("local f = assert(io.open('save.txt', 'w')) f:write('hi') f:close()").is_ok());
        assert_eq!(std::fs::read_to_string(root.join("save.txt")).unwrap(), "hi");
        let e = run("io.open('../escape.txt', 'w')").unwrap_err().to_string();
        assert!(e.contains("outside the project"), "{e}");
        assert!(run("dofile('/etc/hostname')").is_err());
    }

    #[test]
    fn endless_loops_are_stopped() {
        let root = project();
        let lua = lua_for(&root);
        arm_watchdog(&lua);
        let started = Instant::now();
        let e = lua.load("while true do end").exec().unwrap_err().to_string();
        assert!(e.contains("endless loop"), "{e}");
        assert!(started.elapsed() < WATCHDOG_LIMIT + Duration::from_secs(2));
        // The state is still usable afterwards (next frame re-arms the timer).
        arm_watchdog(&lua);
        assert!(lua.load("local x = 0 for i = 1, 1000 do x = x + i end assert(x == 500500)").exec().is_ok());
    }
}
