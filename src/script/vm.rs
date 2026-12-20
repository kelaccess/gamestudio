//! Creating the Lua state: sandboxed standard library, endless-loop watchdog and memory cap.

use super::*;

/// Longest a single entry into Lua (init, one update/draw frame, a console line) may run before it
/// is stopped as a runaway loop.
pub(super) const WATCHDOG_LIMIT: Duration = Duration::from_secs(3);
/// Memory cap for one game's Lua state.
pub(super) const LUA_MEMORY_LIMIT: usize = 512 * 1024 * 1024;

/// Start time of the current entry into Lua, checked by the instruction hook.
pub(super) struct Watchdog(Cell<Instant>);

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
pub(super) fn project_path(root: &Path, name: &str) -> Option<PathBuf> {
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
pub(super) fn sandbox(lua: &Lua, root: &Path) -> LResult<()> {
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
pub(super) fn add_camel_aliases(lua: &Lua) -> LResult<()> {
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
        // The wrappers keep the real io.open as an upvalue; debug must not hand it out.
        assert!(run("assert(debug == nil or debug.getupvalue == nil)").is_ok(), "debug.getupvalue reachable");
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
