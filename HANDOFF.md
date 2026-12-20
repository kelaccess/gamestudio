# GameStudio handoff: remaining work for tonight

You are picking up GameStudio, a Rust 3D game engine with Lua scripting and a built-in editor.
Read this whole file before touching anything. Then read `/var/home/kel/agy/APPS.md` entry #40
(the full history of the project) and `README.md`. The Lua API reference is `docs/API.md`.

## House rules (the owner is strict about these)
- **No emojis** anywhere: code, comments, UI text, commit messages, replies. No em dashes (the long dash) when writing to the user.
- **Never delete files** (`rm`, `rmdir`, `trash` ...) without asking the user first. Scratch work goes in `/tmp/opencode/gs/`.
- **Tell the user what you are about to build** (plainly, non-technical) before starting a new feature.
- **Keep the PC usable:** builds are limited to 3 jobs by `.cargo/config.toml`; always build as
  `nice -n 19 ionice -c3 cargo build --release 2>&1 | grep -E "^(warning|error)" -A10`.
  Do not run several builds at once. The build must stay warning-free.
- **Lua naming is camelCase** (`findAll`, `o:setVel`, `onEnter`, `jumpPower`). Never write new snake_case Lua.
- **Update `/var/home/kel/agy/APPS.md` entry #40** (and README if user-facing) after every change, with enough detail for a
  brand-new agent. Commit to git after each finished task (`git add -A && git commit -m "..."`), branch `main`.
- Do not touch `sys-shim/` or `.cargo/config.toml` (they make the build link on this Bazzite system).
- `egui_state` must stay the first field of `Running` in `src/app.rs` (Wayland clipboard drop order).

## How to test without a human
The binary has a screenshot harness. Test windows open briefly and grab the keyboard; keep runs few and small.
```sh
G=./target/release/gamestudio
$G <project> --size 1280x720 --shot /tmp/opencode/gs/x.png --frames 40 --action 5 "select player"   # editor
$G run <project> --size 480x270 --shot /tmp/opencode/gs/x.png --frames 120 --lua-at 5 'print(findAll())'  # game only
```
- `--action FRAME "label"` runs any menu item by its label (`"Add preset script..."`, `"Open scene: level2"`,
  `"Color scheme: nord"`, `"Editor font: classic"`, `"Game look: ps1"`), plus `select NAME`, `open FILE`, `menu Game`, `clean`.
- `--input FRAME EVENT`: `key:W:down`, `ctrl:S`, `click:X:Y`, `move:X:Y`, `press:X:Y`, `release:X:Y`, `paste:TEXT`.
- `--lua-at FRAME "code"` runs Lua in the game. Lua errors print as `[error] ...` on stderr.
- **Always use absolute paths for `--shot`.** Look at screenshots only after the command has finished.
- Use a throwaway project copy, never the user's projects: `/tmp/opencode/gs/sc1` (has scenes/level2.json).
  Make new copies with new folder names (`cp -r /tmp/opencode/gs/sc1/. /tmp/opencode/gs/<new>/`).
- Gotchas: a fake press exactly on a panel boundary hits the scene view (press 3 px inside the panel);
  the user's real mouse over a test window injects real pointer events.

## Where things stand (2026-12-20, end of the Claude session)
Committed and working: scenes + `go()`, trigger zones, `namespace()`, camelCase API, panel width fixes,
the README, git history. **Uncommitted but built and checked:** the preset library plumbing
(`build.rs`, `src/presets.rs`, the "[preset]" Script option, Objects > Add preset script / Shift+P,
palette entries `preset <Category>: <Name>`, `Editor::use_preset` in `src/editor/mod.rs`).
Commit it first (task 0).

**Possibly still in flight:** five helper agents of the previous session were writing:
- `presets/movement/` (~22 files present), `presets/pickups/` (~21), `presets/enemies/` (2 when written down),
  `presets/world/` (0 when written down): object scripts, about 25 per folder.
- New pixel fonts `src/editor/pixel_<name>.ttf` via `tools/pixel_fonts_extra.py`.

Check what exists before doing anything with them (task 2 and 3). Do not rewrite files that exist and pass tests.

## Tasks (in order; each is small)

### 0. Commit the preset plumbing
`git add build.rs src presets README.md HANDOFF.md && git commit -m "Preset script library: [preset] option, Shift+P, palette search"`.

### 1. Fix the preset list overlap (easy)
In the Ctrl+P palette (`src/editor/palette.rs`, `CommandPalette::show`), long `detail` text (the preset's description) is
drawn right-aligned and runs underneath the label. Truncate the detail to the space left of the label (measure
both with `ui.painter().layout_no_wrap`, cut the detail and add "..."), or draw it in a second, dimmer line for presets.
Test: `--action 3 clean --action 5 "select player" --action 8 "Add preset script..." --input 12 "paste:platf"`, look at the shot.

### 2. Finish and verify the preset library (easy, mostly Lua)
Target: about 100 presets in four folders: `presets/movement`, `presets/pickups`, `presets/enemies`, `presets/world`.
Format, mandatory, per file (the editor parses the header):
```lua
-- @name Moving platform
-- @category World
-- @about Slides back and forth between two points and carries whatever stands on it.
-- @needs nothing (it gives itself a kinematic body)
--
-- How to use: attach to a flat box. Change the settings below.
local MovingPlatform = {}

-- settings (change these)
MovingPlatform.distance = 5
MovingPlatform.speed = 1

function MovingPlatform:init() end
function MovingPlatform:update(dt) end
return MovingPlatform
```
Rules: camelCase names and file names; settings on the class table; short beginner-friendly comments;
never error when the player (`find("player")` or first object tagged "player") or a target is missing;
damage convention `self.health` + `function X:damage(amount, from)`; shared globals `score`, `lives`, `keys`.
Categories in use: Movement, Camera, Pickups, Game logic, Enemies, Combat, World, Effects (keep `@category` to these).
Ideas for missing ones are in APPS.md / ask the user. Then **batch-test every preset**: copy them all into a
test project's `scripts/`, write a test `main.lua` that spawns one suitable object per script (spread out), run
300 frames in `run` mode and require zero `[error]` lines. Rebuild the binary afterwards (build.rs bakes the
folder in) and check that Ctrl+P "preset" lists all of them.

### 3. Add the new pixel fonts to the editor (easy)
If new `src/editor/pixel_*.ttf` files exist beyond classic/chunky/tall/round (check `git status` and
`tools/pixel_fonts.json`), add them to `style::FONTS` in `src/editor/style.rs` exactly like the existing entries
(`FontInfo { name, about, data: include_bytes!("pixel_x.ttf"), rows, caps }`; rows = pixel rows per em, caps =
cap height in pixels, both from the font generator's metadata). Every FONTS entry is automatically registered as a
named egui font family and shows up in View > Editor font and Preferences. Screenshot-test each one with
`--action 3 "Editor font: <name>" --action 5 "open main.lua"`. If the fonts were not generated, generate about
6 new styles with `tools/pixel_fonts_extra.py` (monospace, full ASCII 32-126, distinct 0/O and 1/l/I), keeping the
existing font files byte-identical (`sha256sum` before/after). Never modify `src/editor/pixel.ttf`.

### 4. Project viewer with thumbnails (medium; the user already approved this design)
- A "Projects" screen: grid of cards, each with a thumbnail, project name (from game.json), folder path and
  "last opened" time. Type to filter, arrows + Enter or click to open, Esc closes.
- Lists: recent projects (`prefs.recent`), the bundled examples (`examples/*`), and every project found in one
  projects folder (new pref `projects_dir`, default `~/GameStudio`, changeable in the viewer and in Preferences;
  scan one level deep with `project::is_project`).
- Shows at startup when GameStudio is started without a project argument (today `cargo run` opens the tech demo;
  see `src/main.rs` argument handling), and from File > Projects (new action, Ctrl+Shift+O). Must work in both
  editor looks (retro and clean); use the existing style helpers (`style.rs`: colours `PANEL()`, `TEXT()`,
  `DIM()`, `ACCENT()`, `ui_font`, `big(clean, retro)`), square corners, keyboard operable.
- Thumbnails: when the user saves (Ctrl+S, `Editor::save`) and when a project is closed/switched or the app quits,
  save a small PNG (about 320x180) of the game view to `<project>/.gamestudio/thumb.png` (`.gamestudio/` is
  git-ignored and already holds the file history). The app already captures frames for `--shot`
  (search `shot` in `src/app.rs` for the readback + PNG writing code); reuse it at a reduced size.
  Load thumbnails lazily as egui textures, cache them, and show a placeholder card (pixel-art icon + name) when there is none.
- Add `--action` support so it can be screenshot-tested (`--action 5 "Projects..."`).
- Update README (Using the editor) and APPS.md.

### 5. README screenshots (easy, do last)
Create `docs/screenshots/` with: `editor-retro.png` (tech demo, retro look, object selected), `editor-clean.png`
(clean look, Tokyo Night scheme, game playing), `code-editor.png` (Catppuccin, Classic font, block cursor,
scripts/coin.lua open), `presets.png` (preset search open), `projects.png` (the project viewer).
Use `examples/techdemo` at `--size 1600x940`. Add an image block under the first paragraph of README.md
(one large image plus a 2x2 table). Warn the user right before taking them (about 6 test windows pop up).

## When done
Commit, update APPS.md #40 (status line + a "session 7" changes block), and give the user a short summary:
what was done, what was tested, anything left over.
