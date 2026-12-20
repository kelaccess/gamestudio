//! Built-in, Godot-inspired quick manual with Ctrl+Click symbol lookup from the code editor.

use super::style::*;
use egui::Stroke;

pub struct Entry {
    pub symbol: &'static str,
    pub aliases: &'static [&'static str],
    pub signature: &'static str,
    pub summary: &'static str,
    pub example: &'static str,
}

pub struct Page {
    pub title: &'static str,
    pub about: &'static str,
    pub entries: &'static [Entry],
}

pub static PAGES: &[Page] = &[
    Page {
        title: "Getting Started",
        about: "A project is a folder with main.lua, game.json and scene files. main.lua and every object script can define init, update and draw; the engine calls them for you. Scripts attached to objects get their own self.",
        entries: &[
            Entry {
                symbol: "init",
                aliases: &[],
                signature: "function init()",
                summary: "Runs once when the game starts (or when an object with a script spawns). Set up starting values and physics bodies here.",
                example: "function init()\n  score = 0\nend",
            },
            Entry {
                symbol: "update",
                aliases: &[],
                signature: "function update(dt)",
                summary: "Runs every frame. dt is the time in seconds since the last frame, so multiply speeds by dt for smooth motion.",
                example: "function update(dt)\n  self.ry = self.ry + 90 * dt\nend",
            },
            Entry {
                symbol: "draw",
                aliases: &[],
                signature: "function draw()",
                summary: "Runs every frame to paint 2D HUD text and rectangles on top of the 3D scene.",
                example: "function draw()\n  text(\"Score: \" .. score, 8, 8, 7)\nend",
            },
            Entry {
                symbol: "self",
                aliases: &[],
                signature: "self",
                summary: "Inside an object script, self refers to the object the script is attached to. Use a dot for properties (self.x) and a colon for methods (self:setVel).",
                example: "self.y = self.y + 1\nself:move(0, 0.1, 0)",
            },
            Entry {
                symbol: "onScene",
                aliases: &[],
                signature: "function onScene(name)",
                summary: "Optional. Runs every time a scene loads: right after init(), and again after each go(...). Use it to set up things that depend on which scene is showing.",
                example: "function onScene(name)\n  if name == \"level2\" then music(\"assets/boss.ogg\") end\nend",
            },
            Entry {
                symbol: "print",
                aliases: &["warn"],
                signature: "print(...) / warn(msg)",
                summary: "print writes a line to the Console tab (handy for checking values while the game runs). warn writes a highlighted warning.",
                example: "print(\"speed\", self:vel())",
            },
        ],
    },
    Page {
        title: "Object",
        about: "Position, rotation, scale, appearance, and helpers on every object.",
        entries: &[
            Entry {
                symbol: "pos",
                aliases: &["setPos", "set_pos", "worldPos", "world_pos"],
                signature: "self:pos() -> x, y, z  |  self:setPos(x, y, z)",
                summary: "Reads or sets the object's local position. Use self:worldPos() when an object is parented to another object.",
                example: "local x, y, z = self:worldPos()\nself:setPos(0, 2, 0)",
            },
            Entry {
                symbol: "move",
                aliases: &["moveLocal", "move_local"],
                signature: "self:move(x, y, z)  |  self:moveLocal(x, y, z)",
                summary: "Shifts the object directly without physics velocity. moveLocal shifts relative to where the object is facing.",
                example: "self:move(0, 2 * dt, 0)",
            },
            Entry {
                symbol: "forward",
                aliases: &["right"],
                signature: "self:forward() -> fx, fy, fz",
                summary: "Returns the unit vector pointing in the direction the object is facing. f = forward, x/y/z are the axes.",
                example: "local fx, _, fz = self:forward()\nself:setVel(fx * 5, nil, fz * 5)",
            },
            Entry {
                symbol: "turn",
                aliases: &["lookAt", "look_at"],
                signature: "self:turn(deg)  |  self:lookAt(x, y, z)",
                summary: "Rotates an object around Y by degrees, or aims it straight at a world point.",
                example: "self:turn(90 * dt)",
            },
            Entry {
                symbol: "dist",
                aliases: &[],
                signature: "self:dist(other) -> number",
                summary: "Returns the 3D distance between this object and another object.",
                example: "if player and self:dist(player) < 3 then\n  print(\"close!\")\nend",
            },
            Entry {
                symbol: "destroy",
                aliases: &["clone"],
                signature: "self:destroy()  |  self:clone() -> obj",
                summary: "Removes this object (and its children) from the scene, or duplicates it.",
                example: "self:destroy()",
            },
            Entry {
                symbol: "x",
                aliases: &["y", "z", "rx", "ry", "rz", "scale", "visible", "color"],
                signature: "self.x / .y / .z / .rx / .ry / .rz / .scale",
                summary: "Direct properties for position, rotation (degrees), uniform scale, visibility, and color.",
                example: "self.ry = self.ry + 45 * dt\nself.visible = true",
            },
        ],
    },
    Page {
        title: "Physics",
        about: "Give objects a body to make them fall, collide and be pushed. Trigger zones (sensor = true) detect overlaps without blocking.",
        entries: &[
            Entry {
                symbol: "body",
                aliases: &["bodyKind", "body_kind", "sensor"],
                signature: "self:body(kind, opts)",
                summary: "Attaches a physics body: static (never moves), dynamic (falls and tumbles), kinematic (moved by script), or character (upright player).",
                example: "self:body(\"character\")\n-- trigger zone:\nself:body(\"static\", { sensor = true })",
            },
            Entry {
                symbol: "setVel",
                aliases: &["set_vel", "vel"],
                signature: "self:setVel(x, y, z)  |  self:vel() -> vx, vy, vz",
                summary: "Sets or reads the physics body velocity. Passing nil keeps the current velocity on that axis (useful so gravity keeps working).",
                example: "self:setVel(5, nil, 0)",
            },
            Entry {
                symbol: "impulse",
                aliases: &["push"],
                signature: "self:impulse(x, y, z)  |  self:push(x, y, z)",
                summary: "impulse applies an instant velocity kick; push applies a force for the current frame only.",
                example: "self:impulse(0, 6, 0)",
            },
            Entry {
                symbol: "grounded",
                aliases: &["touching", "entered", "exited"],
                signature: "self:grounded() -> bool",
                summary: "True when a character or dynamic body is resting on something solid underneath.",
                example: "if btnp(\"a\") and self:grounded() then\n  self:setVel(nil, 8, nil)\nend",
            },
            Entry {
                symbol: "onEnter",
                aliases: &["on_enter", "onExit", "on_exit"],
                signature: "function MyScript:onEnter(other)",
                summary: "Called automatically when an object enters or exits a trigger zone (sensor = true).",
                example: "function Coin:onEnter(other)\n  if other.name == \"player\" then self:destroy() end\nend",
            },
            Entry {
                symbol: "raycast",
                aliases: &[],
                signature: "raycast(x, y, z, dx, dy, dz, max) -> obj, dist, hx, hy, hz",
                summary: "Casts an invisible ray and returns the first solid object hit, or nil.",
                example: "local hit, dist = raycast(0, 2, 0, 0, -1, 0, 10)",
            },
            Entry {
                symbol: "gravity",
                aliases: &[],
                signature: "gravity(x, y, z)",
                summary: "Sets the world gravity. The default is 0, -20, 0 (down). Lower it for floaty jumps, or point it sideways for odd levels.",
                example: "gravity(0, -9.8, 0)",
            },
        ],
    },
    Page {
        title: "Input",
        about: "Read the keyboard, mouse and gamepads. move() and btn() work with all three at once, so the same code supports every controller.",
        entries: &[
            Entry {
                symbol: "move",
                aliases: &[],
                signature: "move() -> x, y",
                summary: "Reads WASD, arrow keys, or left stick and returns two numbers from -1 to 1 (left/right, back/forward).",
                example: "local turn, drive = move()",
            },
            Entry {
                symbol: "btn",
                aliases: &["btnp"],
                signature: "btn(name) -> bool  |  btnp(name) -> bool",
                summary: "btn is true while held; btnp is true only on the frame first pressed. 'a' is Space, 'b' is Shift, 'x' is E.",
                example: "if btnp(\"a\") then synth(\"jump\") end",
            },
            Entry {
                symbol: "key",
                aliases: &["keyp"],
                signature: "key(name) -> bool  |  keyp(name) -> bool",
                summary: "Checks a specific keyboard key by name (e.g. 'w', 'space', 'e', 'shift').",
                example: "if keyp(\"e\") then print(\"interact\") end",
            },
            Entry {
                symbol: "look",
                aliases: &["lockMouse", "lock_mouse", "mouseLocked", "mouse_locked", "mbtn", "mbtnp"],
                signature: "look() -> dx, dy  |  lockMouse(bool)",
                summary: "Mouse or right-stick movement delta for first-person and orbit cameras. Click the game to lock the mouse (Esc releases).",
                example: "local dx, dy = look()",
            },
            Entry {
                symbol: "mouse",
                aliases: &["mbtn", "mbtnp", "wheel"],
                signature: "mouse() / mbtn(n) / mbtnp(n) / wheel()",
                summary: "mouse() returns the pointer position in game pixels. mbtn is true while a mouse button is held, mbtnp only on the frame it was pressed (1 = left, 2 = right, 3 = middle). wheel() returns the scroll amount this frame.",
                example: "local mx, my = mouse()\nif mbtnp(1) then print(\"click at\", mx, my) end",
            },
            Entry {
                symbol: "lockMouse",
                aliases: &["mouseLocked", "lock_mouse"],
                signature: "lockMouse(bool) / mouseLocked()",
                summary: "Captures the mouse for first-person controls so look() keeps reporting movement. Esc releases it; mouseLocked() tells you if it is captured.",
                example: "function init()\n  lockMouse(true)\nend",
            },
        ],
    },
    Page {
        title: "Camera",
        about: "Controlling the view and Camera nodes with priority queues.",
        entries: &[
            Entry {
                symbol: "cam.pos",
                aliases: &["cam.angles", "cam.lookAt", "cam.look_at", "cam.forward", "cam.follow"],
                signature: "cam.pos(x, y, z)  |  cam.lookAt(x, y, z)  |  cam.follow(obj, dist, height, smooth)",
                summary: "Global camera helpers (use a dot, not a colon!).",
                example: "cam.pos(0, 5, 12)\ncam.lookAt(0, 0, 0)",
            },
            Entry {
                symbol: "camera",
                aliases: &["cam.active", "cameraPriority", "camera_priority", "cameraActive", "camera_active", "cameraFov", "camera_fov"],
                signature: "obj:camera(priority, fov, active)  |  cam.active()",
                summary: "Camera nodes use a priority queue: the active camera with the highest priority drives the game view.",
                example: "local c = spawn(\"camera\", { y = 4, z = 10 })\nc.cameraPriority = 10",
            },
        ],
    },
    Page {
        title: "Spawning & Prefabs",
        about: "Creating objects and spawning saved prefabs from Lua.",
        entries: &[
            Entry {
                symbol: "spawn",
                aliases: &[],
                signature: "spawn(kind, opts) -> obj",
                summary: "Creates a built-in primitive ('cube', 'sphere', 'plane', 'camera', 'light', 'empty') or model path.",
                example: "local b = spawn(\"cube\", { y = 2, color = 8, body = \"dynamic\" })",
            },
            Entry {
                symbol: "spawnPrefab",
                aliases: &["spawn_prefab"],
                signature: "spawnPrefab(name, opts) -> obj",
                summary: "Instantiates a prefab saved in prefabs/<name>.json along with its children, script, and body.",
                example: "local e = spawnPrefab(\"enemy\", { x = 4, y = 1, z = -3 })",
            },
            Entry {
                symbol: "find",
                aliases: &["findAll", "find_all", "namespace"],
                signature: "find(name) -> obj?  |  findAll(tag) -> table",
                summary: "Looks up objects already in the scene. Always check for nil before using the result.",
                example: "local player = find(\"player\")\nif player then print(player.x) end",
            },
        ],
    },
    Page {
        title: "Scenes & Flow",
        about: "A game can have several scenes (levels, menus). The main scene is scene.json; others live in scenes/. Switch with go(name).",
        entries: &[
            Entry {
                symbol: "go",
                aliases: &["restart"],
                signature: "go(sceneName)  |  restart()",
                summary: "Loads scenes/<sceneName>.json. Global variables and objects with o.keep = true survive the switch.",
                example: "go(\"level2\")",
            },
            Entry {
                symbol: "scene",
                aliases: &["scenes"],
                signature: "scene() / scenes()",
                summary: "scene() returns the name of the scene that is showing. scenes() returns a list with every scene name in the project.",
                example: "if scene() == \"menu\" and btnp(\"start\") then go(\"level1\") end",
            },
            Entry {
                symbol: "namespace",
                aliases: &[],
                signature: "namespace(\"s\")",
                summary: "Makes a global table holding every named object in the scene, so s.player works without find(). Names with spaces or symbols become _ . Objects spawned later with a name show up automatically.",
                example: "namespace(\"s\")\ns.player.y = 2",
            },
            Entry {
                symbol: "restart",
                aliases: &["quit"],
                signature: "restart() / quit()",
                summary: "restart() starts the game over with fresh objects and scripts. quit() closes the exported game (in the editor it just stops play).",
                example: "if btnp(\"select\") then restart() end",
            },
        ],
    },
    Page {
        title: "Audio & Synth",
        about: "Play chiptune sounds made in the Synth designer, built-in presets, or your own wav/ogg/mp3 files. Music loops in the background.",
        entries: &[
            Entry {
                symbol: "synth",
                aliases: &["sound", "music"],
                signature: "synth(\"jump\")  |  synth({ wave = \"square\", freq = 440, dur = 0.2 })",
                summary: "Plays a built-in chiptune preset or a custom sound table (design sounds in the Synth tab and click Copy Lua).",
                example: "synth(\"coin\")",
            },
            Entry {
                symbol: "sfx",
                aliases: &[],
                signature: "sfx(name, vol, pitch)",
                summary: "Plays a sound once. name can be a sound you designed in the Synth tab, a built-in preset (\"jump\", \"coin\", ...), or an audio file path. vol and pitch are optional (1 = normal).",
                example: "sfx(\"jump\")\nsfx(\"assets/boom.wav\", 0.8, 1.2)",
            },
            Entry {
                symbol: "music",
                aliases: &["stopMusic", "stop_music"],
                signature: "music(path, vol) / stopMusic()",
                summary: "Starts looping background music from an audio file; calling it again switches tracks. stopMusic() stops it.",
                example: "music(\"assets/song.ogg\", 0.6)",
            },
            Entry {
                symbol: "beep",
                aliases: &["note"],
                signature: "beep(freqOrNote, dur, wave) / note(name)",
                summary: "beep plays a quick tone without designing a sound. note(\"A4\") converts a note name into its frequency in Hz.",
                example: "beep(note(\"C5\"), 0.1, \"square\")",
            },
        ],
    },
    Page {
        title: "Lighting & Looks",
        about: "Change how the game looks while it runs: the overall preset, sky, sun, fog and colour palette. The same settings are in the Inspector when nothing is selected.",
        entries: &[
            Entry {
                symbol: "style",
                aliases: &["sky", "sun", "ambient"],
                signature: "style(\"retro\" | \"modern\" | \"ps1\" | \"n64\" | \"clean\" | \"cute\")",
                summary: "Switches the game's visual preset. Calling sky(), sun(), or ambient() with no arguments returns the current values.",
                example: "style(\"cute\")",
            },
            Entry {
                symbol: "gfx",
                aliases: &[],
                signature: "gfx(name) / gfx{...}",
                summary: "gfx(name) switches the look preset: \"retro\", \"modern\", \"ps1\", \"n64\" or \"clean\". gfx{...} sets single dials from 0 to 1: smoothLight, smoothTextures, shine, shadow, shadowSoft, tonemap.",
                example: "gfx(\"ps1\")\ngfx{ shadow = 0.5 }",
            },
            Entry {
                symbol: "fog",
                aliases: &[],
                signature: "fog(start, end, color) / fog(false)",
                summary: "Distance fog: things fade into the colour between start and end distance. fog(false) turns it off.",
                example: "fog(10, 40, \"#1d2b53\")",
            },
            Entry {
                symbol: "palette",
                aliases: &["paletteStrength"],
                signature: "palette(name)",
                summary: "Locks all colours to a palette: pico8, sweetie16, endesga32, nes, gameboy, cga or gray4 (or nil to turn it off). paletteStrength(0..1) controls how strongly.",
                example: "palette(\"gameboy\")",
            },
        ],
    },
    Page {
        title: "HUD & Math",
        about: "Draw 2D on top of the game inside draw(). Coordinates are game pixels from the top-left; screen() gives the size. Plus small math helpers.",
        entries: &[
            Entry {
                symbol: "text",
                aliases: &["rect"],
                signature: "text(str, x, y, color)  |  rect(x, y, w, h, color)",
                summary: "Draws crisp 2D text or rectangles inside draw().",
                example: "text(\"Hello\", 8, 8, 7)",
            },
            Entry {
                symbol: "lerp",
                aliases: &["clamp", "approach", "time"],
                signature: "lerp(a, b, t)  |  clamp(v, min, max)  |  approach(cur, target, step)",
                summary: "Common smoothing and limiting helpers for movement, cameras, and animations.",
                example: "self.x = lerp(self.x, 5, dt * 4)",
            },
            Entry {
                symbol: "line",
                aliases: &["circ", "circfill"],
                signature: "line(x1, y1, x2, y2, color, width) / circ / circfill(x, y, r, color)",
                summary: "More HUD shapes: lines, circle outlines and filled circles.",
                example: "circfill(64, 64, 6, 8)\nline(0, 0, 32, 32, 7)",
            },
            Entry {
                symbol: "font",
                aliases: &[],
                signature: "font(name)",
                summary: "BETA (untested): picks the pixel font for the text() calls after it: pico8, classic, chunky, tall, round, tiny, wide, term, serif, thin or slant. font() goes back to the default. text() also takes a font name as its 7th argument for a single line.",
                example: "function draw()\n  font(\"round\")\n  text(\"SCORE \" .. score, 4, 4, 7)\nend",
            },
            Entry {
                symbol: "bar",
                aliases: &[],
                signature: "bar(x, y, w, h, fraction, color, bg)",
                summary: "A ready-made progress or health bar; fraction goes from 0 (empty) to 1 (full).",
                example: "bar(8, 20, 60, 6, hp / maxHp, 11, 1)",
            },
            Entry {
                symbol: "button",
                aliases: &[],
                signature: "button(label, x, y, w, h, color)",
                summary: "Draws a clickable HUD button and returns true on the frame it is clicked. Great for menus.",
                example: "if button(\"Start\", 40, 60, 48, 14) then go(\"level1\") end",
            },
            Entry {
                symbol: "screen",
                aliases: &["worldToScreen"],
                signature: "screen() / worldToScreen(x, y, z)",
                summary: "screen() returns the game width and height in pixels. worldToScreen turns a 3D position into HUD coordinates (nil when it is behind the camera), e.g. to put a name tag over an enemy.",
                example: "local sx, sy = worldToScreen(enemy.x, enemy.y + 1, enemy.z)\nif sx then text(\"!\", sx, sy, 8) end",
            },
            Entry {
                symbol: "rnd",
                aliases: &["flr", "sgn"],
                signature: "rnd(n) / flr(x) / sgn(x)",
                summary: "rnd(n) gives a random number from 0 up to n (or a random item when given a table). flr rounds down, sgn returns -1, 0 or 1.",
                example: "local x = flr(rnd(10))",
            },
            Entry {
                symbol: "time",
                aliases: &["frame", "fps"],
                signature: "time() / frame() / fps()",
                summary: "time() is seconds since the game started, frame() the frame count, fps() the current frames per second.",
                example: "self.y = 1 + math.sin(time() * 2) * 0.3",
            },
        ],
    },
];

/// Search match on an entry's name, aliases, signature, description or example.
fn entry_matches(e: &Entry, q: &str) -> bool {
    [e.symbol, e.signature, e.summary, e.example].iter().any(|t| t.to_lowercase().contains(q)) || e.aliases.iter().any(|a| a.to_lowercase().contains(q))
}

/// Entries added in the latest update (shown with a grey *new; cleared each update).
const NEW_SYMBOLS: &[&str] = &["font", "onScene", "print", "mouse", "lockMouse", "gravity", "scene", "namespace", "restart", "sfx", "music", "beep", "gfx", "fog", "palette", "line", "bar", "button", "screen", "rnd", "time"];

fn normalize(s: &str) -> String {
    s.trim().to_lowercase()
}

fn find_symbol(sym: &str) -> Option<(usize, &'static str)> {
    let q = normalize(sym);
    if q.is_empty() {
        return None;
    }
    for (pi, page) in PAGES.iter().enumerate() {
        for e in page.entries {
            if normalize(e.symbol) == q || e.aliases.iter().any(|a| normalize(a) == q) {
                return Some((pi, e.symbol));
            }
        }
    }
    None
}

pub fn has_symbol(sym: &str) -> bool {
    find_symbol(sym).is_some()
}

#[derive(Default)]
pub struct Manual {
    pub open: bool,
    pub page: usize,
    pub highlight: Option<String>,
    pub query: String,
}

impl Manual {
    pub fn lookup(&mut self, sym: &str) {
        if let Some((pi, canon)) = find_symbol(sym) {
            self.page = pi;
            self.highlight = Some(canon.to_string());
            self.query.clear();
            self.open = true;
        }
    }

    pub fn ui(&mut self, ctx: &egui::Context, saved: Option<[f32; 4]>) -> Option<egui::Rect> {
        if !self.open {
            return None;
        }
        let mut open = self.open;
        let title = "Manual";
        let (pos, size) = match saved {
            Some(r) => {
                let (p, s) = fit_saved_rect(ctx, r);
                (Some(p), Some(s))
            }
            None => (None, Some([big(720.0, 800.0), big(480.0, 520.0)])),
        };
        let rect = animated_window(
            ctx,
            egui::Id::new("gs_manual"),
            title,
            &mut open,
            pos,
            size,
            true,
            |ui| {
                // Fill the window so filtering the page list never shrinks it.
                ui.set_min_size(ui.available_size());
                let full_h = ui.available_height();
                ui.horizontal(|ui| {
                    ui.set_min_height(ui.available_height());
                    // Left sidebar: search + page list
                    ui.vertical(|ui| {
                        let sw = big(170.0, 195.0);
                        ui.set_width(sw);
                        ui.add(
                            egui::TextEdit::singleline(&mut self.query)
                                .hint_text("Search manual...")
                                .desired_width(sw),
                        );
                        ui.add_space(6.0);
                        let q = self.query.trim().to_lowercase();
                        for (i, page) in PAGES.iter().enumerate() {
                            if !q.is_empty() {
                                let matches = page.title.to_lowercase().contains(&q) || page.entries.iter().any(|e| entry_matches(e, &q));
                                if !matches {
                                    continue;
                                }
                            }
                            let sel = self.page == i;
                            let bh = big(24.0, 28.0);
                            let (brect, bresp) = ui.allocate_exact_size(egui::vec2(sw, bh), egui::Sense::click());
                            let ht = anim(ctx, egui::Id::new(("manual_page_h", i)), bresp.hovered() || sel, 0.12);
                            let bp = ui.painter();
                            let bg = if sel {
                                ACCENT_DIM()
                            } else {
                                lerp_color(PANEL(), PANEL_HI(), ht)
                            };
                            bp.rect_filled(brect, 0.0, bg);
                            if ht > 0.02 {
                                let bar_w = if sel { 3.0_f32 } else { 2.0_f32 * ht };
                                bp.rect_filled(
                                    egui::Rect::from_min_size(brect.min, egui::vec2(bar_w, brect.height())),
                                    0.0,
                                    if sel { ACCENT() } else { lerp_color(DIM(), ACCENT(), ht) },
                                );
                            }
                            bp.text(
                                egui::pos2(brect.left() + 10.0, brect.center().y),
                                egui::Align2::LEFT_CENTER,
                                page.title,
                                ui_font(),
                                if sel { TEXT() } else { lerp_color(SOFT(), TEXT(), ht) },
                            );
                            if bresp.clicked() {
                                self.page = i;
                                self.highlight = None;
                            }
                        }
                    });

                    ui.separator();

                    // Right content pane
                    ui.vertical(|ui| {
                        let q = self.query.trim().to_lowercase();
                        let page = &PAGES[self.page.min(PAGES.len() - 1)];
                        // While searching, every matching entry from every page is listed.
                        let entries: Vec<(&'static str, &Entry)> = if q.is_empty() {
                            page.entries.iter().map(|e| (page.title, e)).collect()
                        } else {
                            PAGES.iter().flat_map(|p| p.entries.iter().filter(|e| entry_matches(e, &q)).map(move |e| (p.title, e))).collect()
                        };
                        if q.is_empty() {
                            ui.label(egui::RichText::new(page.title).font(ui_font()).color(ACCENT()).strong());
                            ui.add(egui::Label::new(egui::RichText::new(page.about).font(ui_font()).color(DIM())).wrap());
                        } else {
                            let n = entries.len();
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(format!("{n} result{} for \"{}\"", if n == 1 { "" } else { "s" }, self.query.trim())).font(ui_font()).color(ACCENT()).strong());
                                new_mark(ui);
                            });
                        }
                        ui.add_space(6.0);
                        let used = ui.min_rect().height();
                        egui::ScrollArea::vertical()
                            .id_salt("manual_page_scroll")
                            .auto_shrink([false, false])
                            .min_scrolled_height((full_h - used).max(120.0))
                            .show(ui, |ui| {
                            if entries.is_empty() {
                                ui.label(egui::RichText::new("Nothing matches. Try a shorter word, or open the Lua API reference (F12) for the full list.").font(ui_font()).color(DIM()));
                            }
                            for (page_title, e) in entries {
                                let is_hi = self.highlight.as_deref() == Some(e.symbol);
                                egui::Frame::new()
                                    .fill(if is_hi { ACCENT_DIM() } else { BG() })
                                    .stroke(Stroke::new(if is_hi { 2.0_f32 } else { 1.0_f32 }, if is_hi { ACCENT() } else { BORDER() }))
                                    .inner_margin(egui::Margin::same(8))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        if !q.is_empty() {
                                            ui.label(egui::RichText::new(page_title).font(ui_font()).color(DIM()));
                                        }
                                        ui.horizontal_wrapped(|ui| {
                                            ui.label(egui::RichText::new(e.signature).font(mono_font()).color(CYAN()));
                                            if NEW_SYMBOLS.contains(&e.symbol) {
                                                new_mark(ui);
                                            }
                                        });
                                        ui.add_space(2.0);
                                        ui.add(egui::Label::new(egui::RichText::new(e.summary).font(ui_font()).color(TEXT())).wrap());
                                        ui.add_space(4.0);
                                        ui.label(egui::RichText::new(e.example).font(mono_font()).color(GREEN()));
                                    });
                                ui.add_space(6.0);
                            }
                            ui.add_space(4.0);
                            ui.label(egui::RichText::new("Tip: hold Ctrl and click any function or property in code to jump here.").font(ui_font()).color(DIM()));
                        });
                    });
                });
            });
        self.open = open;
        rect
    }
}
