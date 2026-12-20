//! Per-object script classes (`script = "scripts/enemy.lua"`) and their callbacks.

use super::*;

pub(super) fn load_class(lua: &Lua, path: &str) -> LResult<Table> {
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
