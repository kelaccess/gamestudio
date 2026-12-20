# GameStudio

A small, fast 3D game engine written in Rust that you program in Lua, with a built-in, keyboard-first editor.
PICO-8 simplicity (`init` / `update` / `draw`, one-line sounds, built-in shapes) with Godot-style freedom
(objects with scripts, parenting, physics, model import). Runs well on old hardware (an AMD Phenom with a 4 GB GPU is the target).

![GameStudio retro editor](docs/screenshots/editor-retro.png)

| Clean editor | Code editor |
|---|---|
| ![Clean editor](docs/screenshots/editor-clean.png) | ![Code editor](docs/screenshots/code-editor.png) |
| **Preset scripts** | **Project viewer** |
| ![Preset scripts](docs/screenshots/presets.png) | ![Project viewer](docs/screenshots/projects.png) |

## Features
**Engine**
- One renderer with dials: lighting per vertex or per pixel, sharp or filtered textures, shine, sun shadows (strength and softness), tonemap.
  6 game looks: Retro, Modern, PS1, N64, Clean pixel and Cute, or mix your own.
- Pixel pipeline: any pixel size, Bayer dithering, colour levels, palette lock with perceptual colour matching (OKLab, keeps brightness) including the `cute` pastel palette and a strength slider, saturation, contrast, scanlines, vignette, PS1 vertex wobble and texture warp.
- Instanced rendering with frustum culling (thousands of objects in a handful of draw calls).
- Rapier physics: static / dynamic / kinematic / character bodies, raycasts, and invisible trigger zones with enter / exit events.
- Multiple scenes per project, switched from Lua with `go("level2")` (globals survive, objects marked `keep` too).
- Lua 5.4: a main script plus per-object scripts, hot restart when any project file changes, errors shown on screen and in the editor.
  The API is camelCase (`findAll`, `o:setVel`, `cam.lookAt`, `onEnter`); the older snake_case names still work.
- `namespace("s")` makes every scene object available as `s.player`, `s.myBox` without `find` calls.
- Chiptune synth with presets, wav/ogg playback and looping music.
- Keyboard, mouse and gamepads. OBJ, glTF/GLB and PNG/JPG import.

**Editor**
- Two looks: *Retro* (PICO-8 style, pixel font, one screen at a time: Scene, Code, Console) and *Clean* (Zed / VS Code style docked panels and tabs).
- 20 colour schemes (PICO-8, Clean dark, Nord, Game Boy, Commodore 64, Amber and Green terminal, Sweetie 16, Dracula, Gruvbox, Solarized Dark, Monokai, Catppuccin, Tokyo Night, Vaporwave, Matrix, Ocean, Forest, Coffee, Cute), any of them with either look.
- 12 editor fonts: System plus 11 hand-made pixel fonts (PICO-8, Classic 5x7, Chunky 8x8, Tall 4x8, Rounded 6x8, Tiny 3x5, Wide 7x7, Terminal 8x14, Serif 7x9, Thin 5x9, Slant 5x9), always drawn crisp.
- Project viewer with thumbnails (File > Projects..., Ctrl+Shift+O): browse recent projects, examples and your projects folder with live filtering and keyboard navigation.
- Code editor with Lua highlighting, error lines, find, go to line, auto-indent, and an animated cursor (line, block or underline).
- Scene view with a fly camera, picking, a move gizmo, and a pixel-art toolbar to add objects (including invisible trigger zones, drawn as dashed boxes while editing).
- Preset script library: ready-made object scripts (player controllers, cameras, pickups, doors, enemies, platforms, effects ...).
  Pick "[preset]" in the inspector's Script field (or Objects > Add preset script, Shift+P), search, Enter: the script is copied into
  your `scripts/` folder and attached to the selected object.
- Scenes: a scene picker above the object list, Game > Open / New / Rename scene, and a start scene for the finished game.
- Inspector with plain-language help for every field (shown in the status bar in the retro look).
- Local file history: every save keeps the previous version, and File > Restore earlier version brings it back.
- Everything is reachable from the keyboard: menus with Alt+letter, Ctrl+P finds any command, file, object or setting.

## Quick start
Needs Rust (stable) and a GPU with Vulkan, Metal or DX12. Linux is the main target.
```sh
cargo run --release                          # opens the editor on the tech demo
cargo run --release -- edit path/to/project  # opens the editor on your project (edit is the default)
cargo run --release -- run path/to/project   # plays the game only (F1 shows the editor)
cargo run --release -- new path/to/project   # creates a new project
```

## Your first game
A project is a folder:
```
mygame/
  game.json     name, window size, look (preset, pixel size, palette, ...)
  scene.json    the first scene ("main"): objects placed in the editor (find("name") or namespace("s"))
  scenes/       more scenes (level2.json ...), switch with go("level2")
  main.lua      init(), update(dt), draw()
  scripts/      object scripts
  assets/       .obj .gltf .glb .png .jpg .wav .ogg
```
Minimal `main.lua`:
```lua
function init()
  box = spawn("cube", { y = 1, color = 8, body = "dynamic" })
  spawn("cube", { y = -0.5, sx = 20, sz = 20, color = 3, body = "static" })
  cam.pos(0, 4, 8) cam.lookAt(0, 0, 0)
end

function update(dt)
  if btnp("a") then box:impulse(0, 6, 0) synth("jump") end
end

function draw()
  text("press space", 4, 4, 7)
end
```
Full Lua reference: [docs/API.md](docs/API.md) (also inside the editor with F12).

## Using the editor
| Keys | What |
|---|---|
| F5 / Shift+F5 / F6 / F7 | play or restart / stop / pause / step one frame |
| Shift+P | add a preset script to the selected object |
| Shift+0 | add a trigger zone |
| Ctrl+F5 | play from the start scene |
| Ctrl+1 / Ctrl+2 | scene / code |
| Alt+Left / Alt+Right | previous / next screen (retro look) |
| Ctrl+Tab / Ctrl+W | next tab / close script tab |
| Ctrl+3 .. Ctrl+6 | object list / inspector / project files / console |
| WASD, Q/E, right mouse | fly the editor camera (click the scene first) |
| Esc | give the keyboard back from the running game |
| Alt+F, E, G, V, O, H | open a menu, then arrows, Right for a submenu, Enter |
| Ctrl+P | command palette (commands, files, objects, every setting) |
| Ctrl+S / Ctrl+Z | save / undo |
| F1 | hide or show the editor |
| Ctrl+/ | list every shortcut |

- **Game look:** Game > Game look (or the inspector when nothing is selected) picks a preset. Tick *Advanced* in the inspector's Look section for every dial; moving one makes the look *Custom*. Game > Game palette and Game > Pixel size list their options too.
- **Editor appearance:** View > Editor look, Color scheme, Editor font, Cursor and Layout, or Edit > Preferences.
- **Numbers:** drag any number field left or right (the mouse stays in place while you drag), or click it to type.
- **Help:** hover anything. In the retro look the explanation appears in the status bar at the bottom.
- **Nothing gets lost:** Play saves open scripts first, every save keeps the previous version, and "Discard" in the unsaved-changes prompt keeps the text in the history too (File > Restore earlier version).

## Testing helpers
`--shot out.png --frames N` renders N frames and saves a screenshot, `--lua "code"` runs Lua at frame 3,
`--lua-at FRAME "code"` at any frame, `--action FRAME "label"` runs an editor action by its menu label
(also `select NAME`, `open FILE`, `menu Game`, `clean`, `boot`, and settings such as `"Color scheme: nord"` or `"Game look: ps1"`),
`--input FRAME EVENT` fakes input (`key:W:down`, `ctrl:S`, `click:X:Y`, `paste:TEXT`), `--size WxH` sets the window size,
`GS_NOVSYNC=1` disables vsync. Test runs never write the editor preferences file.

Pixel fonts are generated (no dependencies) with `python3 tools/pixel_font.py` (PICO-8) and
`python3 tools/pixel_fonts_extra.py --preview /tmp` (the other four).

## Repository layout
```
src/            engine (app, render, physics, audio, input, script = Lua API, world, project)
src/editor/     the IDE (menus, actions table, panels, code editor, scene view, styles, fonts)
src/shaders/    scene.wgsl (3D) and post.wgsl (pixel / palette pass)
presets/        the preset script library (one folder per category, baked into the binary by build.rs)
docs/           API.md (Lua reference)
examples/       techdemo (the default project)
tools/          pixel font generators
sys-shim/       link shims for Bazzite (see below)
```

## Build notes (Bazzite / Fedora Atomic)
The system has `libasound.so.2` and `libudev.so.1` but no `-devel` headers. `sys-shim/` contains
pkg-config files and `.so` symlinks so `alsa-sys` and `libudev-sys` link without installing anything
(wired up in `.cargo/config.toml`). On other distros install the ALSA and udev development packages
instead and the shim is simply unused.
