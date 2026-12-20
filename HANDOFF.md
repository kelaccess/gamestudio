# GameStudio Handoff (v0.2.5, branch beta)

You are picking up **GameStudio**, a Rust 3D game engine with Lua 5.4 scripting and a built-in keyboard-first egui editor, at `/var/home/kel/agy/gamestudio`.

- **Version:** `0.2.2` (`Cargo.toml`; all UI version labels read `env!("CARGO_PKG_VERSION")`)
- **Branch:** `beta`, pushed to the PUBLIC repo https://github.com/kelaccess/gamestudio (`origin`, default branch `beta`). Push only when the user asks. `main` (v0.2.2, `4a76494`) is local only.
- **Release commits:** v0.2.2 = `5c6ace3`, v0.2.1 = `9fc1bb1`, v0.2.0 = `cdf92f7`.
- **Build status:** Warning-free release build (`EXIT=0`), `cargo test --release` 100/100
- **Untouched user project:** `games/one/` has uncommitted user files; do not stage, modify, or commit them.

Read `/var/home/kel/agy/APPS.md` entry **#40** for the complete project history.

---

## House Rules (Strict)

- **No emojis** anywhere (code, comments, UI text, commit messages, replies).
- **No em dashes** when writing to the user; use commas, colons, parentheses, or regular hyphens.
- **Never delete files** (`rm`, `rmdir`, `trash`, etc.) without asking the user first. Put temporary/screenshot files in `/tmp/opencode/gs/`.
- **Tell the user what you are about to build** (plainly, non-technical) before starting a new feature.
- **Build command** (one build at a time, warning-free):
  `cd /var/home/kel/agy/gamestudio && nice -n 19 ionice -c3 cargo build --release 2>&1 | grep -E "^(warning|error)" -A10; echo "EXIT=${PIPESTATUS[0]}"`
- **Lua naming is camelCase** (`findAll`, `o:setVel`, `onEnter`, `jumpPower`).
- **Commit on `beta` (or the branch the user names), never push.** The user allows ~80% CPU: add `-j 6` to cargo.
- **Update `/var/home/kel/agy/APPS.md` entry #40** after every change.
- **Never touch:** `sys-shim/`, `.cargo/config.toml`, `games/one/`, `examples/techdemo/scripts/cube.lua`, or `egui_state` being the first field of `Running` in `src/app.rs` (Wayland clipboard drop order).

---

## How to Test

Screenshot harness (writes PNGs to `/tmp/opencode/gs/`):

```sh
G=/var/home/kel/agy/gamestudio/target/release/gamestudio
$G /tmp/opencode/gs/sc1 --size 1280x720 --shot /tmp/opencode/gs/x.png --frames 40 --action 5 "select player"
```

---

## Code Map (after the beta split)

- `src/script.rs` + `src/script/`: `names` (camelCase/snake aliases), `object` (object handles, properties, methods, `spawn`), `classes` (per-object script classes), `vm` (Lua state, sandbox, watchdog, memory cap, tests), `api` (`register` calls one fn per area in `api/{misc,world,view,hud,sound}.rs`; `func!(lua, g, "name", closure)`).
- `src/editor/mod.rs`: types, `Editor::new`, `ui`, state helpers, `modeler_active()`. `dispatch.rs`: actions/shortcuts/palette/test labels (`run_by_label`). `layout.rs`: top bar, center tabs, toolbar, docked layout, retro screens, overlays, boot screen.
- `src/editor/panels.rs`: shared property widgets; `panels/{hierarchy,assets,inspector,console,windows}.rs`.
- `src/editor/modeler.rs`: Modeler state, undo, small helpers; `modeler/{mesh,primitives,select,bevel,obj,input,sculpt,view,ui,color,debug,symmetry,knife,paint,tests}.rs`. Children use `use super::*;`.
- **Symmetry:** always go through `symmetry::SymMap` (`sym_map()`, `enforce`, `expand`, `expand_faces`) or `sym_images`/`masks`; never hand-roll per-axis mirror loops.
- **User experience rule:** the user should not have to manage folders and files; the editor handles them (hide unused files, pins, editor-driven actions instead of path typing where possible).
- **Unused files / pins:** `editor/usage.rs` (reference scan, tested); `prefs.hide_unused`, `prefs.pins` (per project folder); drawn in `panels/assets.rs`.
- **"*new" tags (grey, theme DIM):** mark this update's additions with `style::new_tag(label)` (plain labels), `style::new_mark(ui)` (after a styled label) or `NEW_SYMBOLS` in `manual.rs` (manual entries). At the start of every update remove ALL existing ones first (grep `new_tag(\|new_mark(` and empty `NEW_SYMBOLS`).
- **Completion data comes from `docs/API.md`:** document new Lua functions there (table rows or backticked `name(args)`) and completion picks them up.
- **Subdivide:** `modeler/subdiv.rs` (`SubdivKind`, `EditMesh::subdivide_kind`); always go through `replace_faces_resampled` so paint and neighbours stay intact.
- **Styling:** one text size (`style::TEXT_SIZE`, `ui_font()`, `mono_font()`; `code_font(size)` only for the code editor). Floating boxes use `style::animated_window` (windows) or `style::popup_frame` (prompts/popups). Hover fades go through `style::anim` (instant in retro). Expand arrows: `style::fold_arrow`. Bar heights: `style::top_bar_h()` / `status_bar_h()`. Window titles are written in normal case; the retro look upper-cases them.
- **Visual sweep:** `/tmp/opencode/sweep.sh <outdir>` screenshots every tab and window in both looks (recreate from APPS.md #40 notes if /tmp was cleared: loop over looks `retro`/`clean` and actions `Go to code`, `3D Modeler...`, `Synth designer...`, `Go to console`, `Preferences`, `About GameStudio`, `Keyboard shortcuts`, `Lua API reference`, `Profiler`, `Command palette`, `Export game...`, `Projects...`).

## Recent Shipped Work

- `5c6ace3` **v0.2.2**: Scene viewport polygon counter (`poly_counter_overlay`, pref `show_poly_counter`, View > Polygon counter); Preferences window centered on every open, fits screen/UI scale, vertical scroll only (`style::animated_window_at`); Manual and Lua API windows remember position/size across restarts (prefs `manual_rect`, `api_rect`) with unchanged scaling.
- `9fc1bb1` **v0.2.1**: Knife Sym X/Y/Z + occlusion + interior line ends; paint per-corner UVs (`EditMesh.face_uv`, no swimming, mirrored copies flip, weld/merge/vertex-delete keep UVs); flat-region bevel with Depth (default 1.0), pinch/open-fan fixes, distance-based bevel drag; compact modeler toolbar; relative edge depth bias.
- **Paint invariants:** `faces`, `face_paint`, `face_uv` are parallel (and `face_uv[i].len() == faces[i].len()`). Use the helpers at the top of `src/editor/modeler/paint.rs`; tests count `paint::SYNC_FALLBACKS` to catch ops that rely on the defensive `sync_face_attrs`.

### Round 2 (after v0.2.0)

- `0406e96` Select Linked (`L` / `Shift+L` / `Ctrl+L`), Alt+Click face/edge loops, interactive Bevel (`Ctrl+B`, hidden `Action::Bevel` before `ToggleFiles`; outside the modeler Ctrl+B still toggles project files), live symmetry in vertex X/Y/Z fields.
- `5653a65` + merge `e82667a` Knife tool (`K`, Face/Vert modes) in `src/editor/modeler/knife.rs`.
- `925b136` Paint mode (`5`) in `src/editor/modeler/paint.rs`: per-face texel tiles, Brush `B` / Fill Face `F` / Fill Part `G` / Pick `V`, palette, textures baked to faces (`Shift+T`), atlas save (`.obj` + `.mtl` + `.png`), engine loads OBJ `map_Kd`, re-saved models hot-reload in the scene.
- `557f03e` Position-correct paint inheritance (`ParentPaint` resample) for split faces.
- **Rule for new mesh ops:** any op that creates or removes faces must go through the face-attribute helpers documented at the top of `paint.rs` (`push_face_from`, `push_face_resampled`, `replace_faces_from`, `replace_faces_resampled`, `remove_face_at`, `sync_face_attrs`), or `face_paint` desyncs from `faces`.
- Test actions: `modeler bevel test`, `modeler loop test`, `modeler paint test`, `modeler paint save test`, `modeler paint resave test`, `modeler paint knife test`, `modeler knife test` (+ ` wire`), `modeler knife preview`.

## Earlier Work (Leading into v0.2.0)

- `cdf92f7` **v0.2.0: Blender-style 3D Modeler selection, Sculpt mode, and Auto Mirror** (`Cargo.toml`, `Cargo.lock`, `src/editor/modeler.rs`):
  - **Blender-style selection**: LMB click selects one face/vert (click empty space clears); Shift+Click toggles; LMB drag is **Box Select** by default (plain replaces, Shift adds, Ctrl subtracts, colored marquee); **C** toggles **Paint Select** (`Esc` exits); **Alt+Z** toggles X-Ray select-through.
  - **Sculpt mode (`Sculpt (4)`)**: `Draw`, `Inflate`, `Smooth`, `Grab`, `Flatten`, `Pinch` brushes with cosine falloff, `[` / `]` radius adjustment, `Shift+drag` temporary Smooth, `Ctrl+drag` carve/invert, and live brush circle overlay.
  - **Live Symmetry & Mesh Ops**: `Sym X` / `Sym Y` / `Sym Z` live symmetry toggles (gizmo drags + sculpt strokes), **Auto Mirror X** (clips negative X, mirrors positive X, welds seam, enables `Sym X`), **Smooth Mesh**, **Merge Doubles**, and **Recalc Normals**.
  - All existing user shortcuts preserved: `Ctrl+Z`, `Ctrl+Y`/`Ctrl+Shift+Z`, `Ctrl+A`, `Ctrl+Shift+A`, `Del`/`X`, `Ctrl+D`, `WASD` (+ `Shift` 2.5x speed), `Shift+Scroll` vertical pan, `Ctrl` grid snap, `1`/`2`/`3`/`4`, `E`, `I`.
- `44feace` **Sidebar black-bar fix, multi-face selection, global 3D sensitivity** (`src/editor/style.rs`, `src/editor/synth_panel.rs`, `src/editor/modeler.rs`, `src/editor/mod.rs`, `src/editor/panels.rs`, `src/editor/scene_view.rs`, `src/input.rs`):
  - `style::pinned_panel` now wraps panel contents in a clipped child `Ui` bounded to the panel's rect, eliminating the unpainted black vertical gap across all sidebars (Synth Timeline/Sliders, Modeler, Scene, Code).
  - Tightened Synth sidebar widget/slider widths so nothing clips.
  - Added `look_sensitivity` (`0.1x..=4.0x`) in Preferences, wired into 3D Modeler orbit/pan, Scene Viewport RMB look/MMB pan, and game viewport `Input::mouse_delta`.
- Earlier milestones (`f5f707b`, `32e0468`, `5c54b14`): uniform 14.0+ pixel fonts, low-res Z-buffered `SoftBuf` Modeler viewport with pixelated vertex dots, FL/PICO-8 16-step SFX timeline with `Timeline` | `Sliders` toggle, global named `sfx/<name>.json` and bare-name model loading, top-bar `Sound` and `Model` pickers, autocomplete snippet tab-stops, and animated floating windows with hover-lit red `X`.

---

## Architecture & Gotchas

- **Global shortcuts:** `Editor`-scoped actions in `src/editor/actions.rs` (`Undo`, `Redo`, `Deselect`, `Delete`, `Duplicate`, `Bevel`) are handled by `Editor::run()` in `src/editor/dispatch.rs` before panel-local `handle_hotkeys`. Route Modeler shortcuts with `self.modeler_active()`.
- **Lua sandbox:** scripts can only read/write inside the project (`vm::project_path`), cannot run programs or load native modules, and any single entry into Lua is stopped after 3 s (`WATCHDOG_LIMIT`). Call `script::arm_watchdog(&lua)` before every new entry point into Lua.
- **Wayland `Shift+Scroll`:** winit converts Shift+vertical-wheel into `smooth_scroll_delta.x`; always check both `.y` and `.x`.
- **Uniform text size:** never pass sizes to fonts; use `ui_font()` / `mono_font()` (both `TEXT_SIZE`). `style::sz_for(font, size)` snaps a size to a pixel font's grid (font previews).
- **Explicit f32 literals:** Use `1.0_f32`, `2.0_f32`, etc. in `Stroke::new(...)` to avoid `float_literal_f32_fallback` warnings.

---

## Suggested Next Steps / Manual-Only Verification

- **Open polish ideas for the 3D Modeler:** per-pixel knife occlusion (partial cuts), uneven mixed-region bevels, cap for single-face corner vertex bevel, less lossy resample for split faces.
- **Needs a real-mouse test by the user:** bevel drag, knife clicks/snapping/sym, paint brush strokes and ring, Alt+Click loops (KDE may grab Alt+drag), Manual/API window position restore after restart, polygon counter during Play.
- **Manual-only checks** (cannot be automated headlessly): interactive Sculpt/gizmo feel, live audio playback, mouse-lock feel, real Wayland paste, gamepad, detached game window, and boot jingle.

## Robustness rules (from the bug audits)
- Anything a Lua script can size (sound duration, text size, effect values, body scale) must be finite-checked and clamped before it reaches audio buffers, epaint, wgpu or parry: those abort the whole editor.
- Parent links: never assign `o.parent` directly without `World::would_cycle`; loaders drop looping links.
- Textures are scaled to the GPU limit at upload (`render.rs`); keep new GPU uploads going through that path.
- Synth designer / modeler have no save prompt: `save_if_changed` runs before switching items, opening another project and quitting. Call it from any new path that replaces their content.
- Saving `scene.json`/`game.json` over an unparseable file keeps it as `<file>.broken`.

## NEXT SESSION: verify the BETA items (built, never run)
- **Game text fonts (`font(name)`, BETA, untested):** `hud.rs` registers the editor's bundled pixel fonts in the HUD egui context (`HUD_FONTS`: pico8 classic chunky tall round tiny wide term serif thin slant -> `editor::style::FONTS` index), `hud_font_id` maps names, `Shared::hud_font` holds the current font (reset to 0 in `Engine::start`), `HudCmd::Text.font` (0 = default monospace). Lua: `font(name)` / `font()`, `text(..., align, font)` 7th arg, `button()` uses the current font. Docs: API.md line + manual entry "font" (in NEW_SYMBOLS). To verify: run a scene with `--lua-at 10 'function draw() font("round") text("HELLO", 4, 4, 7, 16) font() text("default", 4, 30, 7) end'`, screenshot, check every font name renders (pixel fonts may need integer sizes to look crisp; `FontInfo.rows` gives each font's native size), check unknown names error clearly, then remove the BETA wording in hud.rs, api/hud.rs, API.md and manual.rs.
- **5 preset scripts marked `[Beta, untested]`:** presets/world/pendulum.lua, presets/world/floatingLabel.lua, presets/enemies/hopper.lua, presets/pickups/collectAllGoal.lua, presets/movement/autoRunner.lua. Attach each in a test scene, fix anything broken, drop the tag.

