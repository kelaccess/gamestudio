# GameStudio handoff: remaining work

You are picking up **GameStudio**, a Rust 3D game engine with Lua scripting and a built-in, keyboard-first
editor, at `/var/home/kel/agy/gamestudio`. Read this whole file first, then `/var/home/kel/agy/APPS.md`
entry **#40** (the project's full history) and `README.md`. The Lua API reference is `docs/API.md`.

Status at handoff: the previous agent was cut off by API limits, so **some work is finished but uncommitted,
some is written but untested, and some was never started.** Section "Where things stand" says exactly which.

---

## House rules (the owner is strict about these)

- **No emojis** anywhere: code, comments, UI text, commit messages, replies.
- **No em dashes** (`—`) when writing to the user; use commas, colons, parentheses or `-`.
- **Never delete files** (`rm`, `rmdir`, `trash`, ...) without asking the user first. Scratch work goes in `/tmp/opencode/gs/`.
- **Tell the user what you are about to build** (plainly, non-technical) before starting a new feature.
- **Keep the PC usable.** `.cargo/config.toml` limits builds to 3 jobs and `sys-shim/` makes linking work on this
  Bazzite system: do not touch either. Always build as:
  `nice -n 19 ionice -c3 cargo build --release 2>&1 | grep -E "^(warning|error)" -A10`
  One build at a time, and the build must stay **warning-free**.
- **Lua naming is camelCase** (`findAll`, `o:setVel`, `onEnter`, `jumpPower`). Never write new snake_case Lua.
  Old snake_case scripts still work, so do not "fix" the user's own files.
- **Commit after each finished task**: `git add -A && git commit -m "..."`, branch `main`. Never push.
- **Update `/var/home/kel/agy/APPS.md` entry #40** after every change, with enough detail for a brand-new agent.
  Update `README.md` too when the change is user-facing.
- `egui_state` must stay the **first field** of `Running` in `src/app.rs` (Wayland clipboard drop order).
- Test windows **grab the keyboard**. Keep runs few and small, and warn the user before a burst of them.

---

## How to test without a human

The binary has a screenshot harness built in.

```sh
G=./target/release/gamestudio
# editor: run actions at frames, then save a screenshot at frame N
$G <project> --size 1280x720 --shot /tmp/opencode/gs/x.png --frames 40 --action 5 "select player"
# game only
$G run <project> --size 480x270 --shot /tmp/opencode/gs/x.png --frames 120 --lua-at 5 'print(findAll())'
```

- `--action FRAME "label"` runs any menu item by label: `"Add preset script..."`, `"Open scene: level2"`,
  `"Color scheme: nord"`, `"Editor font: classic"`, `"Game look: ps1"`, `"Projects..."`, plus the test helpers
  `select NAME`, `open FILE`, `menu Game`, `clean`, `save thumbnail`.
- `--input FRAME EVENT`: `key:W:down`, `ctrl:S`, `click:X:Y`, `move:X:Y`, `press:X:Y`, `release:X:Y`, `paste:TEXT`.
- `--lua-at FRAME "code"` runs Lua in the game; Lua errors print as `[error] ...` on stderr.
- **`--shot` needs an absolute path.** Look at a PNG only after the command has finished.
- Use throwaway project copies, never the user's projects. `/tmp/opencode/gs/sc1` has ground, tower, player
  (character body), crystal and `scenes/level2.json`. Copy it with `cp -r /tmp/opencode/gs/sc1/. /tmp/opencode/gs/<new>/`.
- Gotchas: a fake press exactly on a panel boundary hits the scene view (press 3 px inside the panel); the user's
  real mouse over a test window injects real pointer events; `--action` labels are matched case-insensitively.

---

## Where things stand

### Done and committed

```
c3392cd  initial commit
26ccae4  panel creep fix
02bcff7  inspector stacked labels
7f3e7b8  pinned panels
16f668f  camelCase Lua API, snake_case still works
7d5c1e5  preset script library plumbing
```

- Engine: wgpu renderer, post pass (pixel/dither/palette), physics (rapier), audio, gamepad, scenes + `go()`,
  trigger zones, `namespace()`, 10 editor colour schemes, pixel fonts, file history, the whole editor.
- **camelCase API** (`16f668f`): every snake_case global and global-table key has a camelCase twin, object
  methods resolve camelCase names, callbacks accept either spelling, `gfx{}` dials and `stats()` take both.
- **Preset plumbing** (`7d5c1e5`): `build.rs` bakes `presets/<category>/*.lua` into the binary, `src/presets.rs`
  parses the `@name`/`@category`/`@about`/`@needs` header, the inspector's Script combo has a `[preset]` entry,
  Objects > Add preset script (Shift+P) and the Ctrl+P palette (`preset <Category>: <Name>`) open the searchable
  picker, and `Editor::use_preset` (`src/editor/mod.rs`) copies the script into `scripts/` and attaches it.

### Written, compiles, not screenshotted

The **project viewer** (task 4 below) is written but not verified:

- `src/editor/projects.rs` (new, ~330 lines): card grid, thumbnails, filter, keyboard nav, projects-folder field.
- `src/editor/mod.rs`: `pub mod projects;`, `Prefs.projects_dir`, `Editor.projects`, `thumb_request`,
  `thumb_countdown`, `projects::Outcome` handling in `ui()`, `Action::Projects` arm, `last_project()`,
  `START_WITH_PROJECTS`, thumbnail on save, thumbnail 180 frames after opening a project.
- `src/app.rs`: `save_thumb()` renders the game at 480x270 and writes `<project>/.gamestudio/thumb.png`;
  the pixel readback was factored into `read_image()` and shared with `capture()`.
- `src/main.rs`: started without a project argument, the editor opens the last project (or the tech demo) and
  the viewer appears over it.
- `src/editor/actions.rs`: `Projects` action, File > Projects..., Ctrl+Shift+O.
- `src/editor/palette.rs`: palette rows now truncate descriptions and show the full text of the selected row
  (`fit_text`), and label matches rank above description-only matches.

This group **compiles clean** (warning-free; the only issue was an unneeded `mut`, already removed) and is
committed as "Project viewer with thumbnails", but it was never looked at on screen. Expect layout bugs:
card size/columns, the projects-folder field stealing keys, the viewer drawing over the menus, and the
thumbnail appearing only after a save or a project open. Fix and verify with the runs in task 0.

### Presets: 107 files written, only partly tested

`presets/` has 107 object scripts, all with correct headers and 100% camelCase API calls, in 8 categories:

| Folder | Files | `@category` values |
|---|---|---|
| `presets/movement/` | 27 | Movement (19), Camera (8) |
| `presets/pickups/` | 27 | Pickups (11), Game logic (16) |
| `presets/enemies/` | 27 | Enemies (16), Combat (11) |
| `presets/world/` | 26 | World (12), Effects (14) |

Files are uncommitted. **Only `presets/world/` was batch-tested** (26/26 clean, one combined run, in
`/tmp/opencode/gs/pt_world/`). The other three folders were written but their test runs died with the agents,
so they are **unverified**: expect a few Lua errors and fix them.

### Fonts: designed, not built

Only the four original extra fonts exist (`pixel_classic`, `pixel_chunky`, `pixel_tall`, `pixel_round`) plus
`pixel.ttf`. The second batch (six fonts) exists as **complete glyph data** in the untracked
`tools/pixel_fonts_more.py` but was never run through the generator, so no `.ttf` files and no `FONTS`
entries yet. `tools/pixel_fonts_extra.py` itself is unmodified. See task 3.

---

## Tasks, in order

### 0. Look at the project viewer (it is committed but never seen)

```sh
cd /var/home/kel/agy/gamestudio
G=./target/release/gamestudio
```

First a plain build check (must print no warnings):

```sh
nice -n 19 ionice -c3 cargo build --release 2>&1 | grep -E "^(warning|error)" -A10
```

Then one small run to sanity-check the viewer (warn the user about one window):

```sh
$G /tmp/opencode/gs/sc1 --size 1280x720 --shot /tmp/opencode/gs/projects.png --frames 40 --action 5 "Projects..."
```

Check: cards render, the test project may have no thumbnail yet, the filter box is focused, arrows and Esc work,
the folder field does not swallow the arrow keys while it is not focused. Then check a thumbnail appears:

```sh
$G /tmp/opencode/gs/sc1 --size 1280x720 --shot /tmp/opencode/gs/thumb_test.png --frames 30 --action 5 "save thumbnail" --action 10 "Projects..."
ls -l /tmp/opencode/gs/sc1/.gamestudio/thumb.png
```

The thumbnail is written on save (Ctrl+S), on quit, 180 frames after opening a project, and by the
`save thumbnail` action. Also check both looks (`--action 3 clean`, and the retro default) and that
`/tmp/opencode/gs/sc1/.gamestudio/` is git-ignored (it is).

### 1. Finish and verify the preset library (Lua, easy)

Batch-test the three untested folders the way `pt_world` was tested: copy a folder's scripts plus one test
`main.lua` into a throwaway project, spawn one suitable object per script (spread out, with the body each needs:
`-- @needs` says what), run 300 frames, and require zero `[error]` lines.

```sh
G=./target/release/gamestudio
mkdir -p /tmp/opencode/gs/pt_move && cp -r /tmp/opencode/gs/sc1/. /tmp/opencode/gs/pt_move/
cp presets/movement/*.lua presets/pickups/*.lua presets/enemies/*.lua /tmp/opencode/gs/pt_move/scripts/
$G run /tmp/opencode/gs/pt_move --size 480x270 --shot /tmp/opencode/gs/pt_move.png --frames 300 2>&1 | grep -iE "error|warn"
```

Camera scripts fight each other if several run at once: test those a few at a time. Keyboard input cannot be
simulated well; at minimum every script must load, `init` and `update` without errors, and the obvious behaviours
(pickups collected, enemies approach, triggers fire) should be visible in `print`s or the screenshot.

Then remove any duplicate or broken script, rebuild (build.rs bakes the folder in) and confirm the picker lists
all of them: `--action 3 clean --action 5 "select player" --action 8 "Add preset script..." --input 12 "paste:coin"`.
Picking one must copy it into `scripts/` and set the object's Script field. Verify with `git status` in the
throwaway project (a new `scripts/coin.lua` appears) and a screenshot of the inspector.

Preset file format (keep it exactly, the editor parses the header):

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

Rules: camelCase names and file names, settings on the class table (`self.speed`), short beginner-friendly
comments, never error when `find("player")` or a target is missing, damage convention `self.health` +
`function X:damage(amount, from)`, shared globals `score`, `lives`, `keys`, particle scripts cap their count.
`@category` must stay one of: Movement, Camera, Pickups, Game logic, Enemies, Combat, World, Effects.

### 2. Engine gaps found while writing presets (small Rust fixes, one commit each)

Fix, then document each in `docs/API.md`, then test with `--lua-at`:

1. **`o:push(x, y, z)` never resets.** Rapier's `add_force` accumulates forever. Call `reset_forces` on every
   dynamic body after each step in `src/physics.rs` so `push` means "this frame". Document it.
2. **Custom fields on objects without a script leak.** `particle.vx = 1` goes into the `gs_data` registry table
   and is only cleaned up for scripted objects (`script::call_objects`). Drop `gs_data` entries for dead handles
   (e.g. each frame check a small pending list, or sweep every 60 frames).
3. **Method names shadow custom fields.** A setting called `light`, `body`, `move`, `turn`, `push`, `dist` is
   silently hidden by the method of the same name. Document the full method list in the Object scripts section of
   `docs/API.md`.
4. **No read-only body info.** Add `o.bodyKind` (nil if no body) and `o.sensor` to `obj_index` in `src/script.rs`
   so presets can check instead of always calling `o:body(...)`.
5. **Trigger zones report the static ground they overlap.** In `Shared::update_triggers` (`src/state.rs`) skip
   fixed (static) bodies by default.
6. Optional niceties: `fileExists(path)`, `o.uvX`/`o.uvY` (texture offset, for scrolling conveyors), and
   `sky()`, `sun()`, `ambient()` returning current values when called without arguments (needed to blend day/night).

### 3. More pixel fonts (the hard part is already done)

A helper agent designed the whole second batch but died before running the generator. Its output is
**`tools/pixel_fonts_more.py`** (untracked, commit it): six complete glyph sets, 95 printable ASCII glyphs
each, every row rectangular (verified), plus a metadata table in exactly the same shape as the one in
`tools/pixel_fonts_extra.py`:

```python
FONTS_MORE = [ (file, json name, family, psname, glyphs, glyph width, cap rows, descender rows, x-height, advance), ... ]
```

| File | Name | Cell | rows (em) | caps | advance |
|---|---|---|---|---|---|
| `pixel_tiny.ttf` | Tiny 3x5 | 3x5 + 2 descender | 8 | 3 | 4 |
| `pixel_wide.ttf` | Wide 7x7 | 7x7 blocky | 10 | 5 | 8 |
| `pixel_term.ttf` | Terminal 8x14 | VGA-like, 2 px stems | 14 | 7 | 8 |
| `pixel_serif.ttf` | Serif 7x9 | typewriter slab serifs | 12 | 6 | 8 |
| `pixel_thin.ttf` | Thin 5x9 | light | 12 | 6 | 6 |
| `pixel_slant.ttf` | Slant 5x9 | italic (Thin sheared 2 px, 7 px wide on a 6 px advance) | 12 | 6 | 6 |

`pixel_fonts_more.py` also defines `slant(base, fix, shift, extra)` and builds `SLANT` from `THIN`
(`SLANT_FIX` is empty; use it if a hand-fixed glyph is needed). The `rows`/`caps` columns above are what
`caps rows` in the table plus descenders give; cross-check against `tools/pixel_fonts.json` for the four
existing fonts before trusting them (the existing entries list `rows` as rows-per-em: PICO-8 is 7, Classic is
10, Chunky 9, Tall 11, Round 10).

Steps:

1. In `tools/pixel_fonts_extra.py` add `from pixel_fonts_more import FONTS_MORE` and extend `FONTS` with it
   (append, do not reorder: the four existing fonts must come out **byte-identical**, check with `sha256sum`
   before/after). Do not modify `src/editor/pixel.ttf` or `tools/pixel_font.py`.
2. Run `python3 tools/pixel_fonts_extra.py --preview /tmp/opencode/gs` and look at the six new preview PNGs.
   Judge them as code: `0/O`, `1/l/I`, `{}[]()<>=~!@#$%^&*_+|:;"',.?/`. Fix ugly glyphs in
   `tools/pixel_fonts_more.py` (that file is data only) and regenerate. `--preview` also writes
   `font_<name>.png` next to nothing else; `tools/pixel_fonts.json` gets the new entries automatically.
3. Add the six to `style::FONTS` in `src/editor/style.rs`, same shape as the existing entries:
   `FontInfo { name: "Tiny 3x5", about: "...", data: include_bytes!("pixel_tiny.ttf"), rows: 8, caps: 3 }`.
   `rows` = pixel rows per em (the editor snaps font sizes to whole multiples of it, so a wrong value makes
   text blurry), `caps` = cap height in pixels. Every entry automatically appears in View > Editor font and in
   Preferences.
4. Screenshot-test each one: `--action 3 "Editor font: tiny" --action 5 "open main.lua"` (the label is the
   `name` field, lowercase-insensitive). Then commit.

### 4. README screenshots (do last)

Create `docs/screenshots/` with `editor-retro.png`, `editor-clean.png`, `code-editor.png`, `presets.png`,
`projects.png` from `examples/techdemo` at `--size 1600x940`, add an image block under the first paragraph of
`README.md` (one large image plus a 2x2 table), and warn the user first (about 6 test windows pop up).

### 5. Finish the docs and the registry

- `README.md`: the project viewer and the extra fonts (the preset library is already documented).
- `/var/home/kel/agy/APPS.md` entry #40: status line plus a new "session 7" block covering camelCase, the preset
  library, the project viewer, the fonts, the API gap fixes, and anything still open.
- Final summary for the user: what was done, what was tested, what is left.

---

## Known open items the user still has to try by hand

Mouse-lock feel, real Wayland paste, audio, gamepad, gizmo dragging, the detached game window (Game > Detach),
and the boot jingle. Nothing in the repo blocks on these.

## Things not to touch

- `sys-shim/`, `.cargo/config.toml` (build/link shims for this Bazzite host).
- `games/one/` (the user's own project) and `examples/techdemo/scripts/cube.lua` (the user's own script).
- The OpenCode database (it holds credentials).
