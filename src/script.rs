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

mod api;
mod classes;
mod names;
mod object;
mod vm;

pub use api::register;
pub use classes::{attach_pending, call_objects, call_triggers, get_fn};
pub use vm::{arm_watchdog, new_lua};
use names::*;
use object::*;
use vm::project_path;

fn sh(lua: &Lua) -> SharedRc {
    lua.app_data_ref::<SharedRc>().expect("shared state").clone()
}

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
