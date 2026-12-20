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

/// Lua standard library members offered after `math.`, `string.` and `table.`.
const STD_LIBS: &[(&str, &[(&str, &str)])] = &[
    ("math", &[
        ("floor(x)", "round down"), ("ceil(x)", "round up"), ("abs(x)", "absolute value"), ("min(a, b)", "smaller value"),
        ("max(a, b)", "larger value"), ("sqrt(x)", "square root"), ("sin(rad)", "sine (radians)"), ("cos(rad)", "cosine (radians)"),
        ("atan(y, x)", "angle of a vector (radians)"), ("rad(deg)", "degrees to radians"), ("deg(rad)", "radians to degrees"),
        ("random(m, n)", "random number (integer m..n, or 0..1)"), ("fmod(a, b)", "remainder"), ("pi", "3.14159..."), ("huge", "infinity"),
    ]),
    ("string", &[
        ("format(fmt, ...)", "build text, e.g. \"%d pts\""), ("sub(s, i, j)", "part of a string"), ("len(s)", "length"),
        ("upper(s)", "upper case"), ("lower(s)", "lower case"), ("rep(s, n)", "repeat n times"), ("find(s, pattern)", "search"),
        ("gsub(s, pattern, repl)", "replace"),
    ]),
    ("table", &[
        ("insert(t, v)", "append (or insert at a position)"), ("remove(t, i)", "remove and return an item"),
        ("sort(t, cmp)", "sort in place"), ("concat(t, sep)", "join into a string"), ("unpack(t)", "table items as values"),
    ]),
];

/// Names from the open project, used to complete string arguments (`go("`, `sfx("`, ...).
#[derive(Default, Clone)]
pub struct ProjectNames {
    pub scenes: Vec<String>,
    pub sounds: Vec<String>,
    pub prefabs: Vec<String>,
    pub models: Vec<String>,
    pub objects: Vec<String>,
}

thread_local! {
    static PROJECT_NAMES: RefCell<ProjectNames> = RefCell::new(ProjectNames::default());
    static API_DOCS: Vec<(String, String, String, &'static str)> = parse_api_docs(include_str!("../../docs/API.md"));
}

/// Called by the editor when the project's file list changes.
pub fn set_project_names(names: ProjectNames) {
    PROJECT_NAMES.with(|p| *p.borrow_mut() = names);
}

/// Every `name(args)` signature documented in docs/API.md as (name, signature, description,
/// kind), so completion always matches the reference. `obj:name(...)` entries are methods,
/// `cam.name(...)` camera functions, the rest globals.
fn parse_api_docs(doc: &str) -> Vec<(String, String, String, &'static str)> {
    let mut out = Vec::new();
    for line in doc.lines() {
        let desc_col = if line.starts_with('|') { line.split('|').nth(2).map(|d| d.replace('`', "").trim().to_string()) } else { None };
        let mut rest = line;
        while let Some(a) = rest.find('`') {
            let Some(b) = rest[a + 1..].find('`') else { break };
            let span = rest[a + 1..a + 1 + b].to_string();
            rest = &rest[a + b + 2..];
            // "circ / circfill(x, y, r)" documents two functions with the same arguments.
            let args = span.find('(').map(|i| span[i..].to_string()).unwrap_or_default();
            for part in span.split(" / ") {
            let owned = if part.contains('(') { part.to_string() } else { format!("{part}{args}") };
            let code = owned.as_str();
            let (kind, body) = if let Some(m) = code.strip_prefix("obj:") {
                ("method", m)
            } else if let Some(m) = code.strip_prefix("cam.") {
                ("cam", m)
            } else {
                ("fn", code)
            };
            let Some(open) = body.find('(') else { continue };
            let name = &body[..open];
            if name.is_empty() || !name.chars().all(is_ident) || !body.ends_with(')') || body.contains('"') || body.contains('{') {
                continue;
            }
            let mut desc = desc_col.clone().unwrap_or_default();
            if desc.chars().count() > 70 {
                desc = desc.chars().take(67).collect::<String>() + "...";
            }
            out.push((name.to_string(), body.to_string(), desc, kind));
            }
        }
    }
    out
}

/// How well `cand` matches what was typed: prefix > camelCase initials or in-order letters
/// (`spf` -> spawnPrefab, `wts` -> worldToScreen) > substring. None = no match.
fn match_score(cand: &str, typed: &str) -> Option<i32> {
    if typed.is_empty() {
        return Some(10);
    }
    let low = cand.to_lowercase();
    let t = typed.to_lowercase();
    if low.starts_with(&t) {
        return Some(200 - low.len() as i32 + if cand.starts_with(typed) { 5 } else { 0 });
    }
    if low.contains(&t) {
        return Some(90 - low.len() as i32);
    }
    // In-order letters, rewarding hits on word starts (capitals, after '_', digits).
    let cc: Vec<char> = cand.chars().collect();
    let mut score = 60;
    let mut ci = 0;
    for tc in t.chars() {
        let mut found = false;
        while ci < cc.len() {
            let c = cc[ci];
            let start = ci == 0 || c.is_uppercase() || c.is_ascii_digit() || cc[ci - 1] == '_';
            ci += 1;
            if c.to_ascii_lowercase() == tc {
                score += if start { 6 } else { -2 };
                found = true;
                break;
            }
        }
        if !found {
            return None;
        }
    }
    (cc[0].to_ascii_lowercase() == t.chars().next()?).then_some(score - cc.len() as i32)
}

/// If the cursor is inside a string that is the first argument of a known call, the call name.
fn string_arg_call(chars: &[char], start: usize) -> Option<String> {
    let q = *chars.get(start.checked_sub(1)?)?;
    if q != '"' && q != '\'' {
        return None;
    }
    let mut i = start - 1;
    while i > 0 && chars[i - 1] == ' ' {
        i -= 1;
    }
    if i == 0 || chars[i - 1] != '(' {
        return None;
    }
    let mut j = i - 1;
    while j > 0 && is_ident(chars[j - 1]) {
        j -= 1;
    }
    Some(chars[j..i - 1].iter().collect())
}

/// Every `owner.name` / `owner:name` written in `src` (fields and methods used or assigned).
/// Returns (name, is_method) pairs; `function owner:name(` counts as a method.
fn members_in(chars: &[char], owner: &str, skip_at: usize) -> Vec<(String, bool)> {
    let own: Vec<char> = owner.chars().collect();
    let mut out: Vec<(String, bool)> = Vec::new();
    let mut i = 0;
    while i + own.len() < chars.len() {
        let before_ok = i == 0 || !is_ident(chars[i - 1]);
        if before_ok && chars[i..i + own.len()] == own[..] && matches!(chars[i + own.len()], '.' | ':') {
            let method = chars[i + own.len()] == ':';
            let s = i + own.len() + 1;
            let mut e = s;
            while e < chars.len() && is_ident(chars[e]) {
                e += 1;
            }
            if e > s && !(s..=e).contains(&skip_at) {
                let name: String = chars[s..e].iter().collect();
                let call = chars.get(e) == Some(&'(');
                let is_method = method || call && chars[..i].iter().rev().collect::<String>().starts_with(" noitcnuf");
                if !out.iter().any(|(n, _)| *n == name) {
                    out.push((name, is_method));
                }
            }
            i = e.max(i + 1);
        } else {
            i += 1;
        }
    }
    out
}

/// Tables used as script classes in `src` (`function Name:method(`), whose fields `self` sees.
fn class_tables(src: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in src.lines() {
        let t = line.trim_start();
        if let Some(rest) = t.strip_prefix("function ") {
            if let Some((name, _)) = rest.split_once(':') {
                let name = name.trim();
                if !name.is_empty() && name.chars().all(is_ident) && !out.iter().any(|n: &String| n == name) {
                    out.push(name.to_string());
                }
            }
        }
    }
    out
}

const BTN_NAMES: &[&str] = &["left", "right", "up", "down", "a", "b", "x", "y", "start", "select", "lb", "rb", "lt", "rt", "ls", "rs"];
const KEY_NAMES: &[&str] = &[
    "space", "enter", "escape", "tab", "shift", "ctrl", "alt", "up", "down", "left", "right", "w", "a", "s", "d", "e", "q", "r", "f",
    "pageup", "pagedown", "home", "end", "delete",
];

pub fn suggest(src: &str, cursor_char: usize) -> Option<SuggestResult> {
    let chars: Vec<char> = src.chars().collect();
    let cur = cursor_char.min(chars.len());
    let mut start = cur;
    while start > 0 && is_ident(chars[start - 1]) {
        start -= 1;
    }
    let prefix: String = chars[start..cur].iter().collect();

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
        if insert == prefix || !seen.insert(insert.to_string()) {
            return;
        }
        let Some(mut score) = match_score(insert, &prefix) else { return };
        if matches!(kind, "field" | "setting") || detail.ends_with(" method") || detail == "used in this file" {
            score += 15;
        }
        let (is_call, args) = parse_sig(label);
        items.push((score, Suggestion { insert: insert.to_string(), label: label.to_string(), detail: detail.to_string(), kind, is_call, args }));
    };

    if let Some(call) = string_arg_call(&chars, start) {
        let names = PROJECT_NAMES.with(|p| p.borrow().clone());
        let (list, what): (Vec<String>, &str) = match call.as_str() {
            "go" => (names.scenes, "scene"),
            "sfx" | "synth" => (names.sounds, "sound"),
            "spawnPrefab" | "spawn_prefab" => (names.prefabs, "prefab"),
            "spawn" => (["cube", "sphere", "plane", "cylinder", "cone", "capsule", "ramp", "empty", "light", "camera"].iter().map(|s| s.to_string()).chain(names.models).collect(), "kind"),
            "find" => (names.objects, "object"),
            "btn" | "btnp" => (BTN_NAMES.iter().map(|s| s.to_string()).collect(), "button"),
            "key" | "keyp" => (KEY_NAMES.iter().map(|s| s.to_string()).collect(), "key"),
            _ => return None,
        };
        for n in &list {
            push(n, n, what, "name");
        }
    } else if sep == Some(':') {
        // Methods this script defines on its class are callable as self:name().
        if owner == "self" {
            for class in class_tables(src) {
                for (name, is_method) in members_in(&chars, &class, start) {
                    if is_method && !matches!(name.as_str(), "init" | "update" | "draw") {
                        push(&name, &format!("{name}()"), &format!("{class} method"), "method");
                    }
                }
            }
        }
        for (name, is_method) in members_in(&chars, &owner, start) {
            if is_method {
                push(&name, &format!("{name}()"), "used in this file", "method");
            }
        }
        for (name, sig, desc) in OBJ_METHODS {
            push(name, sig, desc, "method");
        }
        API_DOCS.with(|d| d.iter().filter(|e| e.3 == "method").for_each(|e| push(&e.0, &e.1, &e.2, "method")));
    } else if sep == Some('.') && owner == "cam" {
        for (name, sig, desc) in CAM_FUNCS {
            push(name, sig, desc, "cam");
        }
        API_DOCS.with(|d| d.iter().filter(|e| e.3 == "cam").for_each(|e| push(&e.0, &e.1, &e.2, "cam")));
    } else if sep == Some('.') && STD_LIBS.iter().any(|(lib, _)| *lib == owner) {
        let members = STD_LIBS.iter().find(|(lib, _)| *lib == owner).map(|(_, m)| *m).unwrap_or(&[]);
        for (sig, desc) in members {
            let name = sig.split('(').next().unwrap_or(sig);
            push(name, sig, desc, "lua");
        }
    } else if sep == Some('.') && !owner.is_empty() {
        // Any other `obj.`: what this file uses on it, this script's settings on `self`, then
        // the built-in object properties.
        // Fields this file reads or writes on the same table come first.
        for (name, is_method) in members_in(&chars, &owner, start) {
            if !is_method {
                push(&name, &name, "field in this file", "field");
            }
        }
        if owner == "self" {
            for (name, _) in crate::project::parse_script_vars(src) {
                push(&name, &name, "script setting", "setting");
            }
            for class in class_tables(src) {
                for (name, is_method) in members_in(&chars, &class, start) {
                    if !is_method {
                        push(&name, &name, &format!("{class} setting"), "setting");
                    }
                }
            }
        }
        for (name, desc) in OBJ_PROPS {
            push(name, name, desc, "prop");
        }
    } else if !prefix.is_empty() && !prefix.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        for (name, sig, desc) in GLOBALS {
            push(name, sig, desc, "fn");
        }
        API_DOCS.with(|d| d.iter().filter(|e| e.3 == "fn").for_each(|e| push(&e.0, &e.1, &e.2, "fn")));
        for (lib, _) in STD_LIBS {
            push(lib, lib, "Lua library", "lua");
        }
        for kw in KEYWORDS {
            push(kw, kw, "lua keyword", "kw");
        }
        // identifiers already in this file
        let mut i = 0;
        while i < chars.len() {
            if chars[i].is_alphabetic() || chars[i] == '_' {
                let s = i;
                while i < chars.len() && is_ident(chars[i]) {
                    i += 1;
                }
                if !(s..i).contains(&start) && i - s >= 3 {
                    let w: String = chars[s..i].iter().collect();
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
    items.truncate(10);
    Some(SuggestResult { replace_start_char: start, items: items.into_iter().map(|(_, s)| s).collect() })
}

#[cfg(test)]
mod suggest_tests {
    use super::*;

    fn names(src: &str) -> Vec<String> {
        let cur = src.find('|').unwrap();
        let text = src.replace('|', "");
        suggest(&text, text[..cur].chars().count()).map(|r| r.items.into_iter().map(|s| s.insert).collect()).unwrap_or_default()
    }

    #[test]
    fn fuzzy_and_docs() {
        assert_eq!(names("spf|").first().map(String::as_str), Some("spawnPrefab"));
        assert!(names("wts|").contains(&"worldToScreen".to_string()));
        assert!(names("rnd|").contains(&"rnd".to_string()) || names("rn|").contains(&"rnd".to_string()));
        assert!(names("circf|").contains(&"circfill".to_string()), "docs-only functions are offered");
        assert!(names("math.fl|").contains(&"floor".to_string()));
    }

    #[test]
    fn never_panics_on_multibyte_text_at_any_cursor() {
        let src = "-- héllo wörld ✓ 日本\nlocal P = {}\nP.ñame = \"ü\"\nfunction P:dàsh() self.€ = 1 end\ngo(\"é\nsfx('ß\nself.é\nP:d\nmath.\"";
        for i in 0..=src.chars().count() + 2 {
            let _ = suggest(src, i);
        }
    }

    #[test]
    fn own_fields_settings_and_methods() {
        let src = "local P = {}\nP.jumpPower = 9\nfunction P:init()\n  self.test = false\n  self.dashLeft = 0\nend\nfunction P:dash()\nend\n";
        let at = |tail: &str| names(&format!("{src}{tail}|"));
        assert_eq!(at("self.te").first().map(String::as_str), Some("test"));
        assert!(at("self.ju").contains(&"jumpPower".to_string()));
        assert!(at("self.da").contains(&"dashLeft".to_string()));
        assert!(at("self:da").contains(&"dash".to_string()));
        assert!(at("P.ju").contains(&"jumpPower".to_string()));
    }

    #[test]
    fn string_arguments_use_project_names() {
        set_project_names(ProjectNames { scenes: vec!["level2".into(), "main".into()], sounds: vec!["jump".into()], ..Default::default() });
        assert_eq!(names("go(\"le|"), vec!["level2"]);
        assert_eq!(names("sfx('|"), vec!["jump"]);
        assert!(names("btnp(\"|").contains(&"a".to_string()));
        assert!(names("print(\"|").is_empty());
    }
}
