//! The global functions scripts call, registered by area (one module per area).

use super::*;

/// `func!(lua, g, "name", |lua, args| ...)` registers a global Lua function.
macro_rules! func {
    ($lua:ident, $g:ident, $name:expr, $f:expr) => {
        $g.set($name, $lua.create_function($f)?)?;
    };
}

mod hud;
mod misc;
mod sound;
mod view;
mod world;

pub fn register(lua: &Lua) -> LResult<()> {
    let g = lua.globals();
    lua.set_named_registry_value("gs_data", lua.create_table()?)?;
    lua.set_named_registry_value("gs_class", lua.create_table()?)?;
    lua.set_named_registry_value("gs_classes", lua.create_table()?)?;
    lua.set_named_registry_value("gs_camel", lua.create_table()?)?;
    misc::console(lua, &g)?;
    world::objects(lua, &g)?;
    world::scenes(lua, &g)?;
    view::camera(lua, &g)?;
    view::environment(lua, &g)?;
    view::effects(lua, &g)?;
    hud::hud(lua, &g)?;
    hud::input(lua, &g)?;
    sound::audio(lua, &g)?;
    world::physics(lua, &g)?;
    misc::math(lua, &g)?;
    Ok(())
}
