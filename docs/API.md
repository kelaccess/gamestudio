# GameStudio Lua API

Names are camelCase (`findAll`, `o:setVel`, `cam.lookAt`, `onEnter`). The older snake_case
spellings (`find_all`, `o:set_vel` ...) still work, so old scripts keep running.

Everything is a plain global function. Colours can be a PICO-8 index `0`-`15`, a hex number `0xff8800`,
a string `"#ff8800"` / `"#ff880080"`, or a table `{r, g, b, a}` (0-1 or 0-255).

## Game loop
| Function | What it does |
|---|---|
| `init()` | Runs once after the scene loads. |
| `update(dt)` | Runs every frame. `dt` = seconds since last frame. |
| `draw()` | Runs every frame after update; put HUD drawing here. |
| `onScene(name)` | Optional. Runs every time a scene loads: right after `init()`, and after each `go(...)`. |

## Objects
| Function | |
|---|---|
| `spawn(kind, opts)` | `kind`: `"cube" "sphere" "plane" "cylinder" "cone" "capsule" "ramp"`, a model path (`"assets/tree.obj"`, `.gltf`, `.glb`), `"empty"`, `"light"` or `"camera"`. Returns the object. |
| `spawnPrefab(name, opts)` | Spawn `prefabs/<name>.json` (`spawn_prefab` alias). `opts`: `x y z`, `rx ry rz`, `name`, `tag`. Returns the root object. |
| `find(name)` | First object with that name (scene objects keep their editor names). |
| `findAll(name_or_tag)` | List of matching objects; no argument = every object. |

`opts` for `spawn` (all optional): `x y z`, `rx ry rz` (degrees), `scale` (number or `{x,y,z}`), `sx sy sz`,
`color`, `alpha`, `texture` (`"assets/brick.png"`, `"checker"`, `"grid"`), `tile` (texture repeat),
`name`, `tag`, `script`, `parent`, `unlit`, `emissive`, `visible`, `keep` (survives scene switches),
`body` (`"static"`, `"dynamic"`, `"kinematic"`, `"character"` or a table, see Physics),
`light` (`true` or `{color, range, intensity}`).

### Object properties (read and write)
`x y z` position (relative to parent), `rx ry rz` rotation in degrees, `sx sy sz` / `scale`,
`color` (returns hex), `alpha`, `visible`, `unlit`, `emissive`, `tile`, `name`, `tag`, `mesh`, `texture`,
`parent` (object or `nil`), `keep` (`true` = not removed when the scene changes), `cameraPriority`, `cameraActive`, `cameraFov`. Read-only: `alive`, `id`, `script`, `bodyKind` (`body_kind`, string body kind or `nil` if no body), `sensor` (boolean).
Any other field you set (`self.speed = 5`) is stored on the object for your own use.

### Object methods
| Method | |
|---|---|
| `o:destroy()` | Remove it (and its children). |
| `o:pos()` / `o:worldPos()` | Returns `x, y, z`. |
| `o:setPos(x, y, z)` / `o:move(dx, dy, dz)` | Teleport / nudge. |
| `o:moveLocal(dx, dy, dz)` | Move relative to its own facing. |
| `o:turn(deg)` / `o:turn(x, y, z)` | Rotate (single number spins around Y). |
| `o:lookAt(x, y, z)` or `o:lookAt(other)` | Face a point (its -Z axis is "forward"). |
| `o:forward()` / `o:right()` | Direction vectors. |
| `o:dist(other)` or `o:dist(x, y, z)` | Distance. |
| `o:clone()` | Copy (with body and script). |
| `o:children()` / `o:child(name)` | Hierarchy. |
| `o:light(color, range, intensity)` | Make it a point light; `o:light(false)` removes it. |
| `o:camera(priority, fov, active)` | Make it a camera node (higher `priority` wins); `o:camera(false)` removes it. |

## Object scripts
A script file returns a table of functions; `self` is the object:
```lua
local Coin = {}
function Coin:init() self.spin = 180 end
function Coin:update(dt) self.ry = self.ry + self.spin * dt end
function Coin:draw() end -- optional HUD drawing
return Coin
```
Attach with `spawn("cube", { script = "scripts/coin.lua" })` or the editor's Script field.
Top-level literals like `Coin.spin = 180` (number, boolean, or string) appear in the editor inspector;
per-object overrides are saved as `script_vars` in the scene JSON and applied to `self` before `init()` runs.
`require("name")` loads `name.lua` from the project root or `scripts/`.

Built-in object methods shadow custom fields (and script methods) of the same name. Avoid reusing:
`destroy`, `pos`, `worldPos` (`world_pos`), `setPos` (`set_pos`), `move`, `moveLocal` (`move_local`),
`turn`, `lookAt` (`look_at`), `forward`, `right`, `dist`, `body`, `impulse`, `push`, `vel`,
`setVel` (`set_vel`), `grounded`, `touching`, `entered`, `exited`, `light`, `clone`, `children`, `child`.

## Physics (Rapier)
| | |
|---|---|
| `o:body(kind, opts)` | Add a body. `kind`: `static`, `dynamic`, `kinematic` (moved by you, pushes others), `character` (dynamic, never tips over, no friction). `opts`: `shape` (`auto box sphere capsule cylinder mesh`), `mass`, `friction`, `bounce`, `sensor` (detects overlaps, no collision). |
| `o:vel()` / `o:setVel(x, y, z)` | Velocity; pass `nil` to keep a component (`o:setVel(5, nil, 0)`). |
| `o:impulse(x, y, z)` / `o:push(x, y, z)` | Instant kick / force for this frame (forces are reset after each physics step, so call `o:push` every frame for a continuous force). |
| `o:grounded()` | Standing on something? |
| `o:touching()` | List of touching objects; `o:touching(other)` or `o:touching("tag")` returns a bool. |
| `raycast(ox, oy, oz, dx, dy, dz, max)` | Returns `obj, dist, hx, hy, hz, nx, ny, nz` or nothing. |
| `gravity(x, y, z)` | Default `0, -20, 0`. |

Setting `x/y/z/rx/ry/rz` on a body teleports it. Changing scale rebuilds the collider.

### Trigger zones
An invisible box that notices what walks into it: Objects > Add trigger zone (Shift+0) in the editor
(a hidden cube with a static `sensor` body, drawn as a dashed yellow box while editing), or
`spawn("cube", { visible = false, sx = 4, sz = 4, body = { kind = "static", sensor = true } })`.
Objects with a non-static body are detected by physics (static bodies such as ground and walls are skipped); objects without a body count when their centre is inside.

| | |
|---|---|
| `o:entered()` / `o:exited()` | What came in / went out this frame (a list); `o:entered(player)` or `o:entered("tag")` returns a bool. |
| `function Zone:onEnter(other)` / `Zone:onExit(other)` | In the zone's object script: called once when something comes in / goes out. |
| `function onEnter(zone, other)` / `onExit(zone, other)` | The same in `main.lua`, for every zone (check `zone.name`). |

```lua
function onEnter(zone, other)
  if zone.name == "door" and other == s.player then go("level2") end
end
```

## Scenes
A project can have many scenes: `scene.json` is the first one (`main`), the others live in `scenes/<name>.json`.
Make and pick them in the editor (the Scene box above the object list, or Game > Open scene / New scene).
Play (F5) starts in the scene you are editing; Ctrl+F5 and `run` mode start in the start scene
(Game > Make this the start scene).

| | |
|---|---|
| `go(name)` | Switch scene at the end of this frame. Every object is removed except those with `keep = true`; Lua globals (score, lives ...) stay. Then `onScene(name)` runs. |
| `scene()` | Name of the current scene. |
| `scenes()` | List of every scene name. |

```lua
function init() score = 0 end
function onScene(name)
  player = find("player")         -- objects are new after a switch, look them up again
  if name == "level2" then sky(0x101020, 0x303060) end
end
```

## Scene objects by name
| | |
|---|---|
| `namespace("s")` | Makes a global table `s` holding every named scene object: `s.player`, `s.tower`. No `find` needed. Names with spaces or symbols become `_` (`"my box"` is `s.myBox`). Looked up live: objects spawned later with a name appear, removed ones are `nil`. Returns the table (`local s = namespace("s")`); `for name, obj in pairs(s)` lists them all. |

## Camera
`cam.pos(x, y, z)` (no args = get), `cam.lookAt(x, y, z | obj)`, `cam.angles(yaw, pitch)`, `cam.fov(deg)`,
`cam.ortho(size)` (orthographic for top-down/isometric, `cam.ortho(nil)` = perspective),
`cam.range(near, far)`, `cam.forward()`, `cam.right()`,
`cam.follow(obj, dist, height, smooth)` (simple third-person follow), `cam.active()` (active camera node, or `nil`).

## Look and pixels
| | |
|---|---|
| `gfx(name)` | Game look preset: `"retro"`, `"modern"`, `"ps1"`, `"n64"`, `"clean"` (sets the dials below plus pixel size, wobble, warp, dither, colour levels). Returns the current preset (`"custom"` after changing a dial). |
| `gfx{...}` | Single dials, each 0..1: `smoothLight` (per vertex .. per pixel), `smoothTextures`, `shine`, `shadow` (0 = off), `shadowSoft`, `tonemap`. |
| `style("retro" / "modern")` | Old shortcut for `gfx("retro")` / `gfx("modern")`. |
| `pixel(n)` | Size of one game pixel (1 = full res, 4 = chunky). Any value 1-32, fractions allowed. |
| `dither(0..1)` | Ordered (Bayer) dithering. |
| `colors(n)` | Limit to `n` levels per channel (`0` = off). |
| `palette(name)` | Lock to a palette: `pico8 sweetie16 endesga32 nes gameboy cga gray4`, a table of colours, or `nil`/`"none"`. Colours are matched by how they look to the eye, keeping brightness. |
| `paletteStrength(0..1)` | How much the palette replaces the real colours (1 = fully locked). |
| `saturation(0..2)`, `contrast(0..2)` | Colour tweaks (1 = unchanged). |
| `scanlines(0..1)`, `vignette(0..1)` | CRT-ish extras. |
| `jitter(0..1)`, `affine(0..1)` | PS1 vertex wobble / texture warp. |
| `sky(top, bottom)`, `ambient(color, strength)`, `sun(x, y, z, color, strength)` | Lighting. Called with no arguments, they return current values: `top, bottom` (hex), `color, strength`, and `x, y, z, color, strength`. |
| `fog(start, end, color)` / `fog(false)` | Distance fog. |
| `shadows(bool)` | Sun shadows on or off (strength comes from `gfx{shadow = ...}`). |

## 2D HUD (call inside `draw`)
Coordinates are game pixels: `screen()` returns `w, h` (changes with `pixel()`).
`text(s, x, y, color, size, align, font)` (`align`: `"left" "center" "right"`), `textSize()` (default size),
`font(name)` (BETA, untested) picks the pixel font for later `text()` calls: `"pico8" "classic" "chunky" "tall" "round" "tiny" "wide" "term" "serif" "thin" "slant"`, or `font()` for the default,
`rect / rectfill(x, y, w, h, color)`, `line(x1, y1, x2, y2, color, width)`, `circ / circfill(x, y, r, color)`,
`bar(x, y, w, h, fraction, color, bg)`, `button(label, x, y, w, h, color)` returns `true` when clicked,
`worldToScreen(x, y, z)` returns `sx, sy` (or `nil` if behind the camera).

## Input
| | |
|---|---|
| `btn(name, pad)` / `btnp(name, pad)` | Held / just pressed. Names: `left right up down a b x y start select` (+ gamepad `lb rb lt rt ls rs`). Keyboard: arrows/WASD, A=Space/Z, B=X/Shift, X=C/E, Y=V/Q, Start=Enter. |
| `move(pad)` | `x, y` from WASD/arrows/left stick (y = forward). |
| `look(pad)` | `dx, dy` from mouse movement + right stick. |
| `key(name)` / `keyp(name)` | Raw keys: `"a"`-`"z"`, `"0"`-`"9"`, `space enter escape tab shift ctrl alt up down left right pageup pagedown home end delete f1`-`f12 - = [ ]`. |
| `mouse()`, `mbtn(n)`, `mbtnp(n)`, `wheel()` | Mouse in game pixels; `n` 1 = left, 2 = right, 3 = middle. |
| `lockMouse(bool)`, `mouseLocked()` | Capture the mouse for FPS controls (Esc releases). |
| `padAxis(name, pad)`, `pads()` | `lx ly rx ry lt rt`; number of connected pads. |

## Sound
`synth(preset)` with presets `jump coin hit explode laser powerup blip step lose`, or
`synth{ wave="square|pulse|saw|tri|sine|noise", freq=440 or "C4", slide=Hz/s, dur, vol, attack, release, vibrato, arp }`,
`synth("jump", { freq = 300 })` tweaks a preset, `beep(freq_or_note, dur, wave)`, `note("A4")` gives Hz,
`sfx("assets/boom.wav", vol, pitch)`, `music("assets/song.ogg", vol)` (loops), `stopMusic()`.

## Misc
`print(...)` (console), `warn(msg)`, `time()`, `frame()`, `fps()`, `stats()` (table: `objects drawn culled drawCalls triangles width height cpuMs`),
`rnd(n)` (float 0..n) / `rnd(table)` (random element), `flr`, `ceil`, `clamp(v, lo, hi)`, `lerp(a, b, t)`,
`sgn`, `approach(v, target, step)`, `fileExists(path)` (`file_exists`), `restart()`, `quit()`. The full Lua 5.4 standard library is available.

## Keys while running
`F5` restart, `F6` pause, `F11` fullscreen, `Esc` release the mouse. Saving any project file restarts the game automatically.
