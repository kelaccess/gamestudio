//! Keyboard, mouse and gamepad state with simple name-based lookups for Lua.

use gilrs::{Axis, Button, Gilrs};
use glam::Vec2;
use std::collections::HashSet;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::keyboard::{KeyCode, PhysicalKey};

#[derive(Default, Clone)]
pub struct Pad {
    held: HashSet<Button>,
    prev: HashSet<Button>,
    axes: [f32; 6],
}

pub struct Input {
    held: HashSet<KeyCode>,
    pressed: HashSet<KeyCode>,
    /// Window-space mouse position in physical pixels.
    pub mouse_px: Vec2,
    /// Mouse position in game (low-res) pixels.
    pub mouse_game: Vec2,
    pub mouse_delta: Vec2,
    pub mouse_sensitivity: f32,
    pub wheel: f32,
    mbtn: [bool; 3],
    mbtn_pressed: [bool; 3],
    gilrs: Option<Gilrs>,
    pads: Vec<Pad>,
    /// Lua asked for the mouse to be locked/unlocked.
    pub want_lock: bool,
}

pub fn key_from_name(name: &str) -> Option<KeyCode> {
    use KeyCode::*;
    let n = name.to_ascii_lowercase();
    if n.len() == 1 {
        let c = n.chars().next().unwrap();
        let letters = [KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM, KeyN, KeyO, KeyP, KeyQ, KeyR, KeyS, KeyT, KeyU, KeyV, KeyW, KeyX, KeyY, KeyZ];
        let digits = [Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9];
        if c.is_ascii_lowercase() {
            return Some(letters[(c as u8 - b'a') as usize]);
        }
        if c.is_ascii_digit() {
            return Some(digits[(c as u8 - b'0') as usize]);
        }
    }
    Some(match n.as_str() {
        "space" => Space,
        "enter" | "return" => Enter,
        "escape" | "esc" => Escape,
        "tab" => Tab,
        "backspace" => Backspace,
        "shift" | "lshift" => ShiftLeft,
        "rshift" => ShiftRight,
        "ctrl" | "lctrl" => ControlLeft,
        "rctrl" => ControlRight,
        "alt" | "lalt" => AltLeft,
        "up" => ArrowUp,
        "down" => ArrowDown,
        "left" => ArrowLeft,
        "right" => ArrowRight,
        "pageup" => PageUp,
        "pagedown" => PageDown,
        "home" => Home,
        "end" => End,
        "delete" => Delete,
        "insert" => Insert,
        "[" | "lbracket" => BracketLeft,
        "]" | "rbracket" => BracketRight,
        "f1" => F1,
        "f2" => F2,
        "f3" => F3,
        "f4" => F4,
        "f5" => F5,
        "f6" => F6,
        "f7" => F7,
        "f8" => F8,
        "f9" => F9,
        "f10" => F10,
        "f11" => F11,
        "f12" => F12,
        "-" | "minus" => Minus,
        "=" | "equals" => Equal,
        "," | "comma" => Comma,
        "." | "period" => Period,
        "/" | "slash" => Slash,
        _ => return None,
    })
}

fn pad_button(name: &str) -> Option<Button> {
    Some(match name {
        "a" => Button::South,
        "b" => Button::East,
        "x" => Button::West,
        "y" => Button::North,
        "lb" => Button::LeftTrigger,
        "rb" => Button::RightTrigger,
        "lt" => Button::LeftTrigger2,
        "rt" => Button::RightTrigger2,
        "start" => Button::Start,
        "select" | "back" => Button::Select,
        "ls" => Button::LeftThumb,
        "rs" => Button::RightThumb,
        "up" => Button::DPadUp,
        "down" => Button::DPadDown,
        "left" => Button::DPadLeft,
        "right" => Button::DPadRight,
        _ => return None,
    })
}

fn axis_index(name: &str) -> Option<usize> {
    Some(match name {
        "lx" => 0,
        "ly" => 1,
        "rx" => 2,
        "ry" => 3,
        "lt" => 4,
        "rt" => 5,
        _ => return None,
    })
}

/// Keyboard keys bound to the abstract PICO-8 style buttons.
fn virtual_keys(name: &str) -> &'static [KeyCode] {
    use KeyCode::*;
    match name {
        "left" => &[ArrowLeft, KeyA],
        "right" => &[ArrowRight, KeyD],
        "up" => &[ArrowUp, KeyW],
        "down" => &[ArrowDown, KeyS],
        "a" => &[Space, KeyZ],
        "b" => &[KeyX, ShiftLeft],
        "x" => &[KeyC, KeyE],
        "y" => &[KeyV, KeyQ],
        "start" => &[Enter],
        "select" => &[Tab],
        _ => &[],
    }
}

const DEADZONE: f32 = 0.18;

impl Input {
    pub fn new() -> Self {
        let gilrs = match Gilrs::new() {
            Ok(g) => Some(g),
            Err(e) => {
                eprintln!("[gamestudio] gamepads disabled: {e}");
                None
            }
        };
        Self {
            held: HashSet::new(),
            pressed: HashSet::new(),
            mouse_px: Vec2::ZERO,
            mouse_game: Vec2::ZERO,
            mouse_delta: Vec2::ZERO,
            mouse_sensitivity: 1.0,
            wheel: 0.0,
            mbtn: [false; 3],
            mbtn_pressed: [false; 3],
            gilrs,
            pads: Vec::new(),
            want_lock: false,
        }
    }

    /// Feeds a window event. `game_gets_keys` / `game_gets_mouse` gate what reaches the game.
    pub fn on_window_event(&mut self, ev: &WindowEvent, game_gets_keys: bool, game_gets_mouse: bool) {
        match ev {
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    match event.state {
                        ElementState::Pressed if game_gets_keys => {
                            if !event.repeat && self.held.insert(code) {
                                self.pressed.insert(code);
                            }
                        }
                        ElementState::Released => {
                            self.held.remove(&code);
                        }
                        _ => {}
                    }
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.mouse_px = Vec2::new(position.x as f32, position.y as f32);
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let i = match button {
                    MouseButton::Left => 0,
                    MouseButton::Right => 1,
                    MouseButton::Middle => 2,
                    _ => return,
                };
                match state {
                    ElementState::Pressed if game_gets_mouse => {
                        if !self.mbtn[i] {
                            self.mbtn_pressed[i] = true;
                        }
                        self.mbtn[i] = true;
                    }
                    ElementState::Released => self.mbtn[i] = false,
                    _ => {}
                }
            }
            WindowEvent::MouseWheel { delta, .. } if game_gets_mouse => {
                self.wheel += match delta {
                    MouseScrollDelta::LineDelta(_, y) => *y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 / 40.0,
                };
            }
            WindowEvent::Focused(false) => self.release_all(),
            _ => {}
        }
    }

    pub fn on_mouse_motion(&mut self, dx: f64, dy: f64) {
        let sens = self.mouse_sensitivity.clamp(0.1, 4.0);
        self.mouse_delta += Vec2::new(dx as f32, dy as f32) * sens;
    }

    pub fn release_all(&mut self) {
        self.held.clear();
        self.pressed.clear();
        self.mbtn = [false; 3];
    }

    pub fn poll_gamepads(&mut self) {
        let Some(g) = self.gilrs.as_mut() else { return };
        while g.next_event().is_some() {}
        let ids: Vec<_> = g.gamepads().filter(|(_, p)| p.is_connected()).map(|(id, _)| id).collect();
        self.pads.resize(ids.len(), Pad::default());
        let all_buttons = [
            Button::South, Button::East, Button::West, Button::North, Button::LeftTrigger, Button::RightTrigger, Button::LeftTrigger2,
            Button::RightTrigger2, Button::Start, Button::Select, Button::LeftThumb, Button::RightThumb, Button::DPadUp,
            Button::DPadDown, Button::DPadLeft, Button::DPadRight,
        ];
        for (k, id) in ids.iter().enumerate() {
            let gp = g.gamepad(*id);
            let pad = &mut self.pads[k];
            pad.prev = std::mem::take(&mut pad.held);
            for b in all_buttons {
                if gp.is_pressed(b) {
                    pad.held.insert(b);
                }
            }
            let dz = |v: f32| if v.abs() < DEADZONE { 0.0 } else { v };
            pad.axes = [
                dz(gp.value(Axis::LeftStickX)),
                dz(-gp.value(Axis::LeftStickY)),
                dz(gp.value(Axis::RightStickX)),
                dz(-gp.value(Axis::RightStickY)),
                gp.button_data(Button::LeftTrigger2).map(|d| d.value()).unwrap_or(0.0),
                gp.button_data(Button::RightTrigger2).map(|d| d.value()).unwrap_or(0.0),
            ];
        }
    }

    pub fn end_frame(&mut self) {
        self.pressed.clear();
        self.mbtn_pressed = [false; 3];
        self.mouse_delta = Vec2::ZERO;
        self.wheel = 0.0;
    }

    pub fn key(&self, name: &str) -> bool {
        key_from_name(name).is_some_and(|k| self.held.contains(&k))
    }
    pub fn keyp(&self, name: &str) -> bool {
        key_from_name(name).is_some_and(|k| self.pressed.contains(&k))
    }
    pub fn key_code_held(&self, k: KeyCode) -> bool {
        self.held.contains(&k)
    }

    fn pad_held(&self, pad: Option<usize>, b: Button) -> bool {
        match pad {
            Some(i) => self.pads.get(i).is_some_and(|p| p.held.contains(&b)),
            None => self.pads.iter().any(|p| p.held.contains(&b)),
        }
    }
    fn pad_pressed(&self, pad: Option<usize>, b: Button) -> bool {
        let f = |p: &Pad| p.held.contains(&b) && !p.prev.contains(&b);
        match pad {
            Some(i) => self.pads.get(i).is_some_and(f),
            None => self.pads.iter().any(f),
        }
    }

    /// Abstract button: keyboard bindings plus any gamepad (or a specific pad index).
    pub fn btn(&self, name: &str, pad: Option<usize>) -> bool {
        let kb = pad.is_none_or(|p| p == 0) && virtual_keys(name).iter().any(|k| self.held.contains(k));
        let stick = match name {
            "left" => self.axis("lx", pad) < -0.5,
            "right" => self.axis("lx", pad) > 0.5,
            "up" => self.axis("ly", pad) > 0.5,
            "down" => self.axis("ly", pad) < -0.5,
            _ => false,
        };
        kb || stick || pad_button(name).is_some_and(|b| self.pad_held(pad, b))
    }

    pub fn btnp(&self, name: &str, pad: Option<usize>) -> bool {
        let kb = pad.is_none_or(|p| p == 0) && virtual_keys(name).iter().any(|k| self.pressed.contains(k));
        kb || pad_button(name).is_some_and(|b| self.pad_pressed(pad, b))
    }

    pub fn axis(&self, name: &str, pad: Option<usize>) -> f32 {
        let Some(i) = axis_index(name) else { return 0.0 };
        match pad {
            Some(p) => self.pads.get(p).map(|p| p.axes[i]).unwrap_or(0.0),
            None => self.pads.iter().map(|p| p.axes[i]).fold(0.0, |a, b| if b.abs() > a.abs() { b } else { a }),
        }
    }

    /// Movement vector from WASD/arrows/left stick: x = right, y = forward (up on the stick).
    pub fn move_vec(&self, pad: Option<usize>) -> Vec2 {
        let mut v = Vec2::ZERO;
        if pad.is_none_or(|p| p == 0) {
            if virtual_keys("left").iter().any(|k| self.held.contains(k)) {
                v.x -= 1.0;
            }
            if virtual_keys("right").iter().any(|k| self.held.contains(k)) {
                v.x += 1.0;
            }
            if virtual_keys("up").iter().any(|k| self.held.contains(k)) {
                v.y += 1.0;
            }
            if virtual_keys("down").iter().any(|k| self.held.contains(k)) {
                v.y -= 1.0;
            }
        }
        v += Vec2::new(self.axis("lx", pad), self.axis("ly", pad));
        if v.length() > 1.0 {
            v = v.normalize();
        }
        v
    }

    pub fn mbtn(&self, i: usize) -> bool {
        self.mbtn.get(i).copied().unwrap_or(false)
    }
    pub fn mbtnp(&self, i: usize) -> bool {
        self.mbtn_pressed.get(i).copied().unwrap_or(false)
    }
    pub fn pad_count(&self) -> usize {
        self.pads.len()
    }
}
