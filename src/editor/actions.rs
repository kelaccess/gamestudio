//! Every editor command in one table. Menus, the command palette, the shortcut list and the
//! keyboard handler are all generated from it, so nothing is ever mouse-only.

use egui::Key;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Action {
    NewProject,
    OpenProject,
    Projects,
    Save,
    SaveAll,
    NewScript,
    Import,
    CloseTab,
    OpenFolder,
    RestoreVersion,
    Quit,
    Undo,
    Redo,
    Duplicate,
    Delete,
    Rename,
    Deselect,
    Find,
    GotoLine,
    Preferences,
    PlayRestart,
    Stop,
    Pause,
    Step,
    ToggleStyle,
    PixelUp,
    PixelDown,
    CyclePalette,
    AutoRestart,
    ToggleEditor,
    CommandPalette,
    Profiler,
    TogglePolyCounter,
    FocusViewport,
    FocusCode,
    FocusHierarchy,
    FocusInspector,
    FocusAssets,
    FocusConsole,
    NextTab,
    NextScreen,
    PrevScreen,
    ToggleLook,
    DetachGame,
    Fullscreen,
    ToggleFiles,
    Bevel,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    AddCube,
    AddSphere,
    AddPlane,
    AddCylinder,
    AddCone,
    AddCapsule,
    AddRamp,
    AddPyramid,
    AddLight,
    AddCamera,
    AddEmpty,
    AddTrigger,
    AddModel,
    AddPreset,
    GizmoMove,
    GizmoRotate,
    GizmoScale,
    SnapToGround,
    SavePrefab,
    AddPrefab,
    SynthDesigner,
    Modeler,
    ExportGame,
    NewScene,
    RenameScene,
    SetStartScene,
    PlayFromStart,
    FocusSelected,
    ApiReference,
    Shortcuts,
    Examples,
    About,
    /// Opens a submenu listing the options of a choice.
    Sub(Choice),
    /// Picks option `i` of a choice (from a submenu or the command palette).
    Pick(Choice, u8),
}

/// Settings that are picked from a list (submenus instead of "next ..." commands).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Choice {
    RenderLook,
    GamePalette,
    PixelSize,
    EditorLook,
    Scheme,
    Font,
    Cursor,
    Layout,
    Scene,
}

impl Choice {
    pub const ALL: [Choice; 9] =
        [Choice::Scene, Choice::RenderLook, Choice::GamePalette, Choice::PixelSize, Choice::EditorLook, Choice::Scheme, Choice::Font, Choice::Cursor, Choice::Layout];

    /// Label of the submenu (also the prefix of palette entries, "Color scheme: Nord").
    pub fn label(self) -> &'static str {
        match self {
            Choice::RenderLook => "Game look",
            Choice::GamePalette => "Game palette",
            Choice::PixelSize => "Pixel size",
            Choice::EditorLook => "Editor look",
            Choice::Scheme => "Color scheme",
            Choice::Font => "Editor font",
            Choice::Cursor => "Cursor",
            Choice::Layout => "Layout",
            Choice::Scene => "Open scene",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Menu {
    File,
    Edit,
    Game,
    View,
    Objects,
    Help,
    /// Not shown in a menu (still has a shortcut and appears in the palette and shortcut list).
    Hidden,
}

pub const MENUS: &[(Menu, &str, Key)] = &[
    (Menu::File, "File", Key::F),
    (Menu::Edit, "Edit", Key::E),
    (Menu::Game, "Game", Key::G),
    (Menu::View, "View", Key::V),
    (Menu::Objects, "Objects", Key::O),
    (Menu::Help, "Help", Key::H),
];

/// When a shortcut is allowed to fire.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scope {
    /// Always (function keys and Ctrl combos).
    Global,
    /// Only when no text field has focus and the running game doesn't own the keyboard.
    Editor,
}

#[derive(Clone, Copy, Debug)]
pub struct Shortcut {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub key: Key,
}

const fn k(key: Key) -> Option<Shortcut> {
    Some(Shortcut { ctrl: false, shift: false, alt: false, key })
}
const fn c(key: Key) -> Option<Shortcut> {
    Some(Shortcut { ctrl: true, shift: false, alt: false, key })
}
const fn cs(key: Key) -> Option<Shortcut> {
    Some(Shortcut { ctrl: true, shift: true, alt: false, key })
}
const fn al(key: Key) -> Option<Shortcut> {
    Some(Shortcut { ctrl: false, shift: false, alt: true, key })
}
const fn s(key: Key) -> Option<Shortcut> {
    Some(Shortcut { ctrl: false, shift: true, alt: false, key })
}

pub struct ActionInfo {
    pub action: Action,
    pub menu: Menu,
    pub label: &'static str,
    pub shortcut: Option<Shortcut>,
    pub scope: Scope,
    /// Draw a separator above this item in its menu.
    pub sep: bool,
}

const fn a(action: Action, menu: Menu, label: &'static str, shortcut: Option<Shortcut>, scope: Scope, sep: bool) -> ActionInfo {
    ActionInfo { action, menu, label, shortcut, scope, sep }
}

use Action::*;
use Menu::*;
use Scope::*;

pub static ACTIONS: &[ActionInfo] = &[
    a(NewProject, File, "New project...", c(Key::N), Global, false),
    a(Projects, File, "Projects...", cs(Key::O), Global, false),
    a(OpenProject, Hidden, "Open project...", c(Key::O), Global, false),
    a(Save, File, "Save", c(Key::S), Global, true),
    a(SaveAll, Hidden, "Save all", cs(Key::S), Global, false),
    a(NewScript, File, "New script...", cs(Key::N), Global, true),
    a(Import, File, "Import file...", c(Key::I), Global, false),
    a(ExportGame, File, "Export game...", None, Global, false),
    a(CloseTab, File, "Close tab", c(Key::W), Global, false),
    a(RestoreVersion, File, "Restore earlier version...", None, Global, true),
    a(OpenFolder, File, "Show project folder", None, Global, false),
    a(Quit, File, "Quit", c(Key::Q), Global, false),
    a(Undo, Edit, "Undo", c(Key::Z), Editor, false),
    a(Redo, Edit, "Redo", c(Key::Y), Editor, false),
    a(Duplicate, Edit, "Duplicate object", c(Key::D), Editor, true),
    a(Delete, Edit, "Delete object", k(Key::Delete), Editor, false),
    a(Rename, Edit, "Rename object", k(Key::F2), Editor, false),
    a(Deselect, Edit, "Select nothing", cs(Key::A), Editor, false),
    a(Find, Edit, "Find in file", cs(Key::F), Global, true),
    a(GotoLine, Edit, "Go to line", c(Key::G), Global, false),
    a(Preferences, Edit, "Preferences", c(Key::Comma), Global, true),
    a(PlayRestart, Game, "Play / restart", k(Key::F5), Global, false),
    a(PlayFromStart, Game, "Play from start scene", c(Key::F5), Global, false),
    a(Stop, Game, "Stop", s(Key::F5), Global, false),
    a(Pause, Game, "Pause / resume", k(Key::F6), Global, false),
    a(Step, Game, "Step one frame", k(Key::F7), Global, false),
    a(Sub(Choice::Scene), Game, "Open scene", None, Global, true),
    a(NewScene, Game, "New scene...", None, Global, false),
    a(RenameScene, Game, "Rename scene...", None, Global, false),
    a(SetStartScene, Game, "Make this the start scene", None, Global, false),
    a(Sub(Choice::RenderLook), Game, "Game look", None, Global, true),
    a(Sub(Choice::PixelSize), Game, "Pixel size", None, Global, false),
    a(Sub(Choice::GamePalette), Game, "Game palette", None, Global, false),
    a(ToggleStyle, Hidden, "Switch game look retro / modern", c(Key::T), Global, false),
    a(PixelUp, Hidden, "Bigger pixels", c(Key::CloseBracket), Global, false),
    a(PixelDown, Hidden, "Smaller pixels", c(Key::OpenBracket), Global, false),
    a(CyclePalette, Hidden, "Switch to the next game palette", cs(Key::T), Global, false),
    a(AutoRestart, Game, "Restart when files change", None, Global, true),
    a(SynthDesigner, Hidden, "Synth designer...", None, Global, false),
    a(Modeler, Hidden, "3D Modeler...", None, Global, false),
    a(ToggleEditor, View, "Show / hide editor", k(Key::F1), Global, false),
    a(CommandPalette, View, "Command palette", c(Key::P), Global, false),
    a(Profiler, View, "Profiler", c(Key::F), Global, false),
    a(TogglePolyCounter, View, "Polygon counter", None, Global, true),
    a(FocusViewport, View, "Go to scene", c(Key::Num1), Global, true),
    a(FocusCode, View, "Go to code", c(Key::Num2), Global, false),
    a(FocusHierarchy, View, "Go to object list", c(Key::Num3), Global, false),
    a(FocusInspector, View, "Go to inspector", c(Key::Num4), Global, false),
    a(FocusAssets, View, "Go to project files", c(Key::Num5), Global, false),
    a(FocusConsole, View, "Go to console", c(Key::Num6), Global, false),
    a(NextTab, Hidden, "Switch to the next tab", c(Key::Tab), Global, false),
    a(NextScreen, Hidden, "Switch to the next screen", al(Key::ArrowRight), Global, false),
    a(PrevScreen, Hidden, "Switch to the previous screen", al(Key::ArrowLeft), Global, false),
    a(ToggleLook, Hidden, "Switch editor look retro / clean", cs(Key::L), Global, false),
    a(Sub(Choice::EditorLook), View, "Editor look", None, Global, true),
    a(Sub(Choice::Scheme), View, "Color scheme", None, Global, false),
    a(Sub(Choice::Font), View, "Editor font", None, Global, false),
    a(Sub(Choice::Cursor), View, "Cursor", None, Global, false),
    a(Sub(Choice::Layout), View, "Layout", None, Global, false),
    a(DetachGame, View, "Game in separate window", cs(Key::D), Global, true),
    a(Fullscreen, View, "Fullscreen", k(Key::F11), Global, true),
    a(Bevel, Hidden, "Bevel selection (3D modeler)", c(Key::B), Global, false),
    a(ToggleFiles, View, "Show project files", c(Key::B), Global, false),
    a(ZoomIn, View, "Zoom UI in", c(Key::Equals), Global, false),
    a(ZoomOut, View, "Zoom UI out", c(Key::Minus), Global, false),
    a(ZoomReset, View, "Reset UI zoom", c(Key::Num0), Global, false),
    a(AddCube, Objects, "Add cube", s(Key::Num1), Editor, false),
    a(AddSphere, Objects, "Add sphere", s(Key::Num2), Editor, false),
    a(AddPlane, Objects, "Add plane", s(Key::Num3), Editor, false),
    a(AddCylinder, Objects, "Add cylinder", s(Key::Num4), Editor, false),
    a(AddCone, Objects, "Add cone", s(Key::Num5), Editor, false),
    a(AddCapsule, Objects, "Add capsule", s(Key::Num6), Editor, false),
    a(AddRamp, Objects, "Add ramp", s(Key::Num7), Editor, false),
    a(AddPyramid, Objects, "Add pyramid", None, Editor, false),
    a(AddLight, Objects, "Add point light", s(Key::Num8), Editor, true),
    a(AddCamera, Objects, "Add camera", s(Key::C), Editor, false),
    a(AddEmpty, Objects, "Add empty", s(Key::Num9), Editor, false),
    a(AddTrigger, Objects, "Add trigger zone", s(Key::Num0), Editor, false),
    a(AddPreset, Objects, "Add preset script...", s(Key::P), Editor, false),
    a(AddModel, Objects, "Add model from assets...", s(Key::M), Editor, false),
    a(FocusSelected, Objects, "Frame selected", k(Key::F), Editor, true),
    a(GizmoMove, Hidden, "Move tool", None, Editor, true),
    a(GizmoRotate, Hidden, "Rotate tool", None, Editor, false),
    a(GizmoScale, Hidden, "Scale tool", None, Editor, false),
    a(SnapToGround, Objects, "Snap to ground", None, Editor, true),
    a(SavePrefab, Objects, "Save as prefab...", None, Editor, false),
    a(AddPrefab, Objects, "Add prefab...", None, Editor, false),
    a(ApiReference, Help, "Lua API reference", k(Key::F12), Global, false),
    a(Shortcuts, Help, "Keyboard shortcuts", c(Key::Slash), Global, false),
    a(Examples, Hidden, "Open an example...", None, Global, false),
    a(About, Help, "About GameStudio", None, Global, true),
];

pub fn key_name(key: Key) -> &'static str {
    match key {
        Key::OpenBracket => "[",
        Key::CloseBracket => "]",
        Key::Comma => ",",
        Key::Equals => "=",
        Key::Minus => "-",
        Key::Slash => "/",
        Key::Backslash => "\\",
        Key::Num0 => "0",
        Key::Num1 => "1",
        Key::Num2 => "2",
        Key::Num3 => "3",
        Key::Num4 => "4",
        Key::Num5 => "5",
        Key::Num6 => "6",
        Key::Num7 => "7",
        Key::Num8 => "8",
        Key::Num9 => "9",
        other => other.name(),
    }
}

pub fn shortcut_text(s: &Shortcut) -> String {
    let mut out = String::new();
    if s.ctrl {
        out.push_str("Ctrl+");
    }
    if s.alt {
        out.push_str("Alt+");
    }
    if s.shift {
        out.push_str("Shift+");
    }
    out.push_str(key_name(s.key));
    out
}

/// Removes a key press matching the shortcut exactly (no extra modifiers) from the input queue.
pub fn take(ctx: &egui::Context, sc: &Shortcut) -> bool {
    ctx.input_mut(|i| {
        let pos = i.events.iter().position(|e| match e {
            // Physical key too: Shift+1 arrives as logical "!" on most layouts.
            egui::Event::Key { key, physical_key, pressed: true, modifiers, .. } => {
                (*key == sc.key || *physical_key == Some(sc.key))
                    && modifiers.ctrl == sc.ctrl
                    && modifiers.shift == sc.shift
                    && modifiers.alt == sc.alt
            }
            _ => false,
        });
        if let Some(p) = pos {
            i.events.remove(p);
            true
        } else {
            false
        }
    })
}
