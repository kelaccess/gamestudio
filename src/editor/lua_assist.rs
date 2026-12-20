//! Live Lua syntax/lint diagnostics (with plain-English explanations) and context-aware
//! autocomplete suggestions for the built-in code editor.

use std::cell::RefCell;
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diag {
    pub line: usize,
    pub message: String,
    pub is_warning: bool,
}

#[derive(Clone, Debug)]
pub struct Suggestion {
    pub insert: String,
    pub label: String,
    pub detail: String,
    pub kind: &'static str,
    pub is_call: bool,
    pub args: Vec<String>,
}

fn parse_sig(label: &str) -> (bool, Vec<String>) {
    let Some(open) = label.find('(') else { return (false, Vec::new()) };
    let Some(close) = label[open + 1..].find(')') else { return (false, Vec::new()) };
    let inner = label[open + 1..open + 1 + close].trim();
    if inner.is_empty() {
        return (true, Vec::new());
    }
    let args = inner.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
    (true, args)
}

#[derive(Clone, Debug)]
pub struct SuggestResult {
    pub replace_start_char: usize,
    pub items: Vec<Suggestion>,
}

thread_local! {
    static CHECK_LUA: RefCell<mlua::Lua> = RefCell::new(mlua::Lua::new());
}

/// Checks Lua source without running it. Returns the first syntax error (translated into a
/// descriptive beginner-friendly message) or a common GameStudio mistake warning.
pub fn check_lua(src: &str) -> Option<Diag> {
    if src.trim().is_empty() {
        return None;
    }
    let syntax_err = CHECK_LUA.with(|l| {
        let lua = l.borrow();
        lua.load(src).set_name("script").into_function().err().map(|e| e.to_string())
    });
    if let Some(raw) = syntax_err {
        return Some(describe_lua_error(&raw));
    }
    lint_gamestudio(src)
}

fn describe_lua_error(raw: &str) -> Diag {
    let first = raw.lines().next().unwrap_or(raw).trim();
    let (line, msg) = parse_line_and_msg(first);
    let friendly = if msg.contains("<eof> expected near 'end'") {
        "Extra 'end': there is one more 'end' than matching 'function', 'if', 'for', or 'while'.".to_string()
    } else if msg.contains("'end' expected") {
        format!("Missing 'end': a block is never closed ({msg}).")
    } else if msg.contains("'then' expected") {
        "Missing 'then': every 'if' and 'elseif' condition must be followed by 'then'.".to_string()
    } else if msg.contains("'do' expected") {
        "Missing 'do': every 'for' and 'while' loop must be followed by 'do'.".to_string()
    } else if msg.contains("unfinished string") {
        "Unclosed string: add the matching quote (\") or (') at the end of the text.".to_string()
    } else if msg.contains("unfinished long") {
        "Unclosed multi-line string or comment: add the matching ']]'.".to_string()
    } else if msg.contains("')' expected") {
        "Missing ')': a '(' was opened without a matching closing parenthesis.".to_string()
    } else if msg.contains("'}' expected") {
        "Missing '}': a '{' table literal was opened without a matching '}'.".to_string()
    } else if msg.contains("']' expected") {
        "Missing ']': a '[' index bracket was opened without a matching ']'.".to_string()
    } else if msg.contains("unexpected symbol near '!'") {
        "In Lua, 'not equal' is written '~=' (not '!=').".to_string()
    } else if msg.contains("unexpected symbol near '=='") {
        "Use a single '=' to assign a value, or '==' inside an 'if' condition.".to_string()
    } else if msg.contains("malformed number") {
        format!("Invalid number format ({msg}).")
    } else if msg.contains("unexpected symbol near") {
        format!("Unexpected syntax ({msg}). Check for a missing comma, operator, or '=' instead of '=='.")
    } else {
        format!("Syntax error: {msg}")
    };
    Diag { line: line.max(1), message: friendly, is_warning: false }
}

fn parse_line_and_msg(s: &str) -> (usize, &str) {
    // mlua formats errors like: `[string "script"]:12: 'then' expected near 'return'`
    if let Some(idx) = s.find("]:") {
        let after = &s[idx + 2..];
        if let Some(colon) = after.find(':') {
            if let Ok(line) = after[..colon].trim().parse::<usize>() {
                return (line, after[colon + 1..].trim());
            }
        }
    }
    (1, s)
}

const OBJ_METHODS_DOT_CHECK: &[&str] = &[
    "setVel", "set_vel", "move", "moveLocal", "move_local", "turn", "lookAt", "look_at",
    "forward", "right", "dist", "body", "impulse", "push", "vel", "grounded", "touching",
    "entered", "exited", "light", "camera", "clone", "destroy", "worldPos", "world_pos",
    "setPos", "set_pos", "children", "child",
];

const CAM_FUNCS_COLON_CHECK: &[&str] = &[
    "pos", "lookAt", "look_at", "angles", "forward", "follow", "active", "fov", "ortho",
];

fn lint_gamestudio(src: &str) -> Option<Diag> {
    for (idx, line) in src.lines().enumerate() {
        let code = line.split("--").next().unwrap_or("");
        for m in OBJ_METHODS_DOT_CHECK {
            let pat = format!("self.{m}(");
            if code.contains(&pat) {
                return Some(Diag {
                    line: idx + 1,
                    message: format!("Use a colon for object methods: write 'self:{m}(...)' instead of 'self.{m}(...)'."),
                    is_warning: true,
                });
            }
        }
        for c in CAM_FUNCS_COLON_CHECK {
            let pat = format!("cam:{c}(");
            if code.contains(&pat) {
                return Some(Diag {
                    line: idx + 1,
                    message: format!("Use a dot for 'cam' functions: write 'cam.{c}(...)' instead of 'cam:{c}(...)'."),
                    is_warning: true,
                });
            }
        }
    }
    None
}

const OBJ_METHODS: &[(&str, &str, &str)] = &[
    ("setVel", "setVel(x, y, z)", "set body velocity (nil keeps axis)"),
    ("vel", "vel()", "returns vx, vy, vz velocity"),
    ("impulse", "impulse(x, y, z)", "instant velocity kick"),
    ("push", "push(x, y, z)", "apply force for this frame"),
    ("move", "move(x, y, z)", "shift position in world space"),
    ("moveLocal", "moveLocal(x, y, z)", "shift position in local space"),
    ("setPos", "setPos(x, y, z)", "set world position"),
    ("pos", "pos()", "returns x, y, z position"),
    ("worldPos", "worldPos()", "returns world x, y, z"),
    ("turn", "turn(deg)", "spin around Y (or x, y, z)"),
    ("lookAt", "lookAt(x, y, z)", "rotate to face a point"),
    ("forward", "forward()", "returns forward fx, fy, fz vector"),
    ("right", "right()", "returns right rx, ry, rz vector"),
    ("dist", "dist(other)", "distance to another object"),
    ("body", "body(kind, opts)", "attach static/dynamic/kinematic/character"),
    ("grounded", "grounded()", "true when standing on something"),
    ("touching", "touching()", "list of overlapping objects"),
    ("entered", "entered()", "objects that entered this frame"),
    ("exited", "exited()", "objects that left this frame"),
    ("light", "light(color, range, power)", "attach or remove a point light"),
    ("camera", "camera(priority, fov, active)", "attach or remove a camera node"),
    ("clone", "clone()", "duplicate this object"),
    ("destroy", "destroy()", "remove this object"),
    ("children", "children()", "list child objects"),
    ("child", "child(name)", "find child by name"),
];

const CAM_FUNCS: &[(&str, &str, &str)] = &[
    ("pos", "pos(x, y, z)", "set or get camera position"),
    ("lookAt", "lookAt(x, y, z)", "aim camera at a point"),
    ("angles", "angles(yaw, pitch)", "set camera yaw and pitch in degrees"),
    ("forward", "forward()", "returns camera forward fx, fy, fz"),
    ("follow", "follow(obj, dist, height, smooth)", "smoothly follow an object"),
    ("active", "active()", "winning active camera node or nil"),
    ("fov", "fov(deg)", "set field of view in degrees"),
    ("ortho", "ortho(halfHeight)", "switch to orthographic camera"),
];

const OBJ_PROPS: &[(&str, &str)] = &[
    ("x", "world X position"),
    ("y", "world Y position"),
    ("z", "world Z position"),
    ("rx", "pitch rotation (degrees)"),
    ("ry", "yaw rotation (degrees)"),
    ("rz", "roll rotation (degrees)"),
    ("sx", "X scale"),
    ("sy", "Y scale"),
    ("sz", "Z scale"),
    ("scale", "uniform scale"),
    ("color", "object color (hex or index)"),
    ("alpha", "opacity (0..1)"),
    ("visible", "show or hide object"),
    ("unlit", "ignore lighting"),
    ("emissive", "glow strength"),
    ("tile", "texture repeat"),
    ("name", "object name"),
    ("tag", "object tag"),
    ("keep", "survive scene switches"),
    ("alive", "true if not destroyed"),
    ("bodyKind", "physics body kind or nil"),
    ("sensor", "true if trigger zone"),
    ("cameraPriority", "camera priority (higher wins)"),
    ("cameraActive", "true if camera is enabled"),
    ("cameraFov", "camera field of view"),
    ("parent", "parent object or nil"),
];

const GLOBALS: &[(&str, &str, &str)] = &[
    ("move", "move()", "WASD/arrows/stick -> x, y (-1..1)"),
    ("look", "look()", "mouse/right-stick delta -> dx, dy"),
    ("btn", "btn(name)", "true while button is held (a=Space, b=Shift)"),
    ("btnp", "btnp(name)", "true on the frame button is pressed"),
    ("key", "key(name)", "true while key is held"),
    ("keyp", "keyp(name)", "true on the frame key is pressed"),
    ("mbtn", "mbtn(n)", "true while mouse button is held"),
    ("mbtnp", "mbtnp(n)", "true on the frame mouse button is pressed"),
    ("spawn", "spawn(kind, opts)", "create a cube, camera, light, etc."),
    ("spawnPrefab", "spawnPrefab(name, opts)", "spawn a saved prefab from prefabs/"),
    ("find", "find(name)", "find an object by name"),
    ("findAll", "findAll(tag)", "list all objects (or by tag)"),
    ("raycast", "raycast(x, y, z, dx, dy, dz, max)", "cast a physics ray"),
    ("sfx", "sfx(name)", "play a project sound or preset by name"),
    ("synth", "synth(presetOrTable)", "play a chiptune sound effect"),
    ("sound", "sound(path)", "play a wav/ogg sound"),
    ("music", "music(path)", "play looping background music"),
    ("go", "go(sceneName)", "switch to another scene"),
    ("restart", "restart()", "restart the game"),
    ("time", "time()", "seconds since game started"),
    ("lerp", "lerp(a, b, t)", "linear blend between a and b"),
    ("clamp", "clamp(v, min, max)", "keep v inside min..max"),
    ("approach", "approach(cur, target, step)", "move cur toward target by step"),
    ("text", "text(str, x, y, color)", "draw HUD text"),
    ("rect", "rect(x, y, w, h, color)", "draw a HUD rectangle"),
    ("sky", "sky(top, bottom)", "set or get sky colors"),
    ("sun", "sun(x, y, z, color, strength)", "set or get sun light"),
    ("ambient", "ambient(color, strength)", "set or get ambient light"),
    ("style", "style(name)", "switch game look preset"),
    ("lockMouse", "lockMouse(bool)", "capture or release mouse cursor"),
    ("mouseLocked", "mouseLocked()", "true while mouse is captured"),
    ("fileExists", "fileExists(path)", "true if file exists in project"),
    ("namespace", "namespace(name)", "expose scene objects as name.obj"),
    ("print", "print(...)", "log a message to the console"),
];

const KEYWORDS: &[&str] = &[
    "and", "break", "do", "else", "elseif", "end", "false", "for", "function",
    "if", "in", "local", "nil", "not", "or", "repeat", "return", "then", "true", "until", "while",
];

fn is_ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

pub fn suggest(src: &str, cursor_char: usize) -> Option<SuggestResult> {
    let chars: Vec<char> = src.chars().collect();
    let cur = cursor_char.min(chars.len());
    let mut start = cur;
    while start > 0 && is_ident(chars[start - 1]) {
        start -= 1;
    }
    let prefix: String = chars[start..cur].iter().collect();
    let prefix_low = prefix.to_lowercase();

    let sep = if start > 0 { Some(chars[start - 1]) } else { None };
    let owner: String = if matches!(sep, Some('.' | ':')) {
        let mut os = start - 1;
        while os > 0 && is_ident(chars[os - 1]) {
            os -= 1;
        }
        chars[os..start - 1].iter().collect()
    } else {
        String::new()
    };

    let mut items: Vec<(i32, Suggestion)> = Vec::new();
    let mut seen = BTreeSet::new();
    let mut push = |insert: &str, label: &str, detail: &str, kind: &'static str| {
        if !seen.insert(insert.to_string()) {
            return;
        }
        let low = insert.to_lowercase();
        let score = if prefix_low.is_empty() {
            10
        } else if low.starts_with(&prefix_low) {
            100 - (low.len() as i32)
        } else if low.contains(&prefix_low) {
            40 - (low.len() as i32)
        } else {
            return;
        };
        let (is_call, args) = parse_sig(label);
        items.push((score, Suggestion { insert: insert.to_string(), label: label.to_string(), detail: detail.to_string(), kind, is_call, args }));
    };

    if sep == Some(':') {
        for (name, sig, desc) in OBJ_METHODS {
            push(name, sig, desc, "method");
        }
    } else if sep == Some('.') && owner == "cam" {
        for (name, sig, desc) in CAM_FUNCS {
            push(name, sig, desc, "cam");
        }
    } else if sep == Some('.') && owner == "self" {
        for (name, desc) in OBJ_PROPS {
            push(name, name, desc, "prop");
        }
        for (name, _) in crate::project::parse_script_vars(src) {
            push(&name, &name, "script setting", "setting");
        }
    } else if prefix.len() >= 2 {
        for (name, sig, desc) in GLOBALS {
            push(name, sig, desc, "fn");
        }
        for kw in KEYWORDS {
            push(kw, kw, "lua keyword", "kw");
        }
        // local identifiers already in this file
        let mut i = 0;
        while i < chars.len() {
            if chars[i].is_alphabetic() || chars[i] == '_' {
                let s = i;
                while i < chars.len() && is_ident(chars[i]) {
                    i += 1;
                }
                let w: String = chars[s..i].iter().collect();
                if w.len() >= 3 && w != prefix {
                    push(&w, &w, "in file", "word");
                }
            } else {
                i += 1;
            }
        }
    } else {
        return None;
    }

    if items.is_empty() {
        return None;
    }
    items.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.insert.cmp(&b.1.insert)));
    items.truncate(7);
    let out: Vec<Suggestion> = items.into_iter().map(|(_, s)| s).collect();
    if out.len() == 1 && out[0].insert == prefix {
        return None;
    }
    Some(SuggestResult { replace_start_char: start, items: out })
}
