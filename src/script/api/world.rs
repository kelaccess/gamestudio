//! Objects, scenes and physics globals.

use super::*;

/// Objects.
pub(super) fn objects(lua: &Lua, g: &Table) -> LResult<()> {
    func!(lua, g, "spawn", |lua, (kind, opts): (String, Option<Table>)| {
        let h = spawn_from(lua, &kind, opts.as_ref())?;
        attach_pending(lua)?;
        Ok(LObj(h))
    });
    func!(lua, g, "spawn_prefab", |lua, (name, opts): (String, Option<Table>)| {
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
    func!(lua, g, "find", |lua, name: String| Ok(sh(lua).borrow().world.find(&name).map(LObj)));
    func!(lua, g, "find_all", |lua, name: Option<String>| {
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
    func!(lua, g, "namespace", |lua, name: Option<String>| {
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
    Ok(())
}

/// Scenes.
pub(super) fn scenes(lua: &Lua, g: &Table) -> LResult<()> {
    // go("level2") switches scene at the end of this frame (Lua globals stay, objects with keep = true too).
    func!(lua, g, "go", |lua, name: String| {
        let s = sh(lua);
        let mut st = s.borrow_mut();
        if !crate::project::scene_exists(&st.root, &name) {
            let all = crate::project::list_scenes(&st.root).join(", ");
            return Err(err(format!("no scene called '{name}' (scenes: {all})")));
        }
        st.scene_request = Some(name);
        Ok(())
    });
    func!(lua, g, "scene", |lua, ()| Ok(sh(lua).borrow().scene_name.clone()));
    func!(lua, g, "scenes", |lua, ()| {
        let root = sh(lua).borrow().root.clone();
        lua.create_sequence_from(crate::project::list_scenes(&root))
    });
    Ok(())
}

/// Physics.
pub(super) fn physics(lua: &Lua, g: &Table) -> LResult<()> {
    func!(lua, g, "raycast", |lua, (ox, oy, oz, dx, dy, dz, max): (f32, f32, f32, f32, f32, f32, Option<f32>)| {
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
    Ok(())
}
