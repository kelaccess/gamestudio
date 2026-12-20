//! Object handles in Lua: properties (`obj.x`, `obj.color`, ...), methods and `spawn`.

use super::*;

pub(super) fn obj_index(lua: &Lua, h: Handle, key: Value) -> LResult<Value> {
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

pub(super) fn obj_newindex(lua: &Lua, h: Handle, key: Value, val: Value) -> LResult<()> {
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
                    if p.is_some_and(|p| st.world.would_cycle(h, p)) {
                        return Err(err("can't parent an object to itself or to one of its children"));
                    }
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

pub(super) fn vec3_args(args: &[Value], at: usize) -> Option<Vec3> {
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
pub(super) fn point_arg(lua: &Lua, args: &[Value], at: usize) -> LResult<Vec3> {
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

pub(super) fn body_desc(kind: &str, opts: Option<&Table>) -> LResult<BodyDesc> {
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

pub(super) fn spawn_from(lua: &Lua, kind: &str, opts: Option<&Table>) -> LResult<Handle> {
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
