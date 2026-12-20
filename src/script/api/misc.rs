//! Console, misc and PICO-8 style math globals.

use super::*;

/// Console / misc.
pub(super) fn console(lua: &Lua, g: &Table) -> LResult<()> {
    func!(lua, g, "print", |lua, args: Variadic<Value>| {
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
    func!(lua, g, "warn", |lua, msg: String| {
        sh(lua).borrow_mut().console.warn(msg);
        Ok(())
    });
    func!(lua, g, "time", |lua, ()| Ok(sh(lua).borrow().time));
    func!(lua, g, "frame", |lua, ()| Ok(sh(lua).borrow().frame));
    func!(lua, g, "fps", |lua, ()| Ok(sh(lua).borrow().fps.round()));
    func!(lua, g, "stats", |lua, ()| {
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
    func!(lua, g, "quit", |lua, ()| {
        sh(lua).borrow_mut().quit_requested = true;
        Ok(())
    });
    func!(lua, g, "restart", |lua, ()| {
        sh(lua).borrow_mut().restart_requested = true;
        Ok(())
    });
    func!(lua, g, "file_exists", |lua, path: String| {
        Ok(sh(lua).borrow().assets.resolve(&path).exists())
    });
    Ok(())
}

/// Small math helpers (PICO-8 flavour).
pub(super) fn math(lua: &Lua, g: &Table) -> LResult<()> {
    func!(lua, g, "rnd", |lua, v: Value| -> LResult<Value> {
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
    func!(lua, g, "flr", |_, v: f64| Ok(v.floor()));
    func!(lua, g, "ceil", |_, v: f64| Ok(v.ceil()));
    func!(lua, g, "clamp", |_, (v, a, b): (f64, f64, f64)| Ok(v.max(a).min(b)));
    func!(lua, g, "lerp", |_, (a, b, t): (f64, f64, f64)| Ok(a + (b - a) * t));
    func!(lua, g, "sgn", |_, v: f64| Ok(if v < 0.0 { -1.0 } else { 1.0 }));
    func!(lua, g, "approach", |_, (v, target, step): (f64, f64, f64)| {
        Ok(if v < target { (v + step).min(target) } else { (v - step).max(target) })
    });
    Ok(())
}
