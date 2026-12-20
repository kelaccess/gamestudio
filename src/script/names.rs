//! Naming: Lua API names are camelCase; snake_case aliases are kept for old scripts.

/// snake_case -> camelCase ("find_all" -> "findAll"). Names without `_` come back unchanged.
pub fn camel(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut up = false;
    for (i, c) in name.chars().enumerate() {
        if c == '_' && i > 0 {
            up = true;
        } else if up {
            out.extend(c.to_uppercase());
            up = false;
        } else {
            out.push(c);
        }
    }
    out
}

/// camelCase -> snake_case ("setVel" -> "set_vel").
pub fn snake(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 4);
    for c in name.chars() {
        if c.is_ascii_uppercase() {
            out.push('_');
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// An object name as a camelCase Lua field name: words joined, later words capitalised
/// ("my box" -> "myBox", "door-2" -> "door2", "2nd" -> "_2nd"). Used by `namespace`.
pub fn lua_name(name: &str) -> String {
    let mut s = String::new();
    let mut up = false;
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            if up && !s.is_empty() {
                s.extend(c.to_uppercase());
            } else {
                s.push(c);
            }
            up = false;
        } else {
            up = true;
        }
    }
    if s.is_empty() || s.starts_with(|c: char| c.is_ascii_digit()) {
        s.insert(0, '_');
    }
    s
}

/// The older snake_case form of an object name ("my box" -> "my_box"), still accepted by namespaces.
pub(super) fn lua_name_snake(name: &str) -> String {
    let mut s: String = name.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect();
    if s.is_empty() || s.starts_with(|c: char| c.is_ascii_digit()) {
        s.insert(0, '_');
    }
    s
}

pub(super) const LUA_KEYWORDS: &[&str] = &[
    "and", "break", "do", "else", "elseif", "end", "false", "for", "function", "goto", "if", "in", "local", "nil", "not", "or", "repeat",
    "return", "then", "true", "until", "while",
];
