//! GameStudio: a small, fast 3D game engine with Lua scripting.
//!
//! Usage: gamestudio [run] [project-folder]

mod app;
mod assets;
mod audio;
mod editor;
mod engine;
mod hud;
mod input;
mod mesh;
mod palette;
mod physics;
mod presets;
mod project;
mod render;
mod script;
mod state;
mod world;

use std::path::PathBuf;

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut shot = app::ShotPlan::default();
    let mut i = 0;
    while i < args.len() {
        let take = |args: &mut Vec<String>, i: usize| -> String {
            args.remove(i);
            if i < args.len() { args.remove(i) } else { String::new() }
        };
        match args[i].as_str() {
            "--shot" => shot.path = Some(PathBuf::from(take(&mut args, i))),
            "--frames" => shot.frame = take(&mut args, i).parse().unwrap_or(120),
            "--lua" => {
                let code = take(&mut args, i);
                shot.lua.push((3, code));
            }
            "--lua-at" => {
                // --lua-at FRAME CODE
                let frame: u64 = take(&mut args, i).parse().unwrap_or(3);
                let code = if i < args.len() { args.remove(i) } else { String::new() };
                shot.lua.push((frame, code));
            }
            "--action" => {
                // --action FRAME "menu label"   (editor test helper)
                let frame: u64 = take(&mut args, i).parse().unwrap_or(3);
                let label = if i < args.len() { args.remove(i) } else { String::new() };
                shot.actions.push((frame, label));
            }
            "--input" => {
                // --input FRAME "key:W:down" | "key:W:up" | "click:X:Y"   (editor test helper)
                let frame: u64 = take(&mut args, i).parse().unwrap_or(3);
                let ev = if i < args.len() { args.remove(i) } else { String::new() };
                shot.input.push((frame, ev));
            }
            "--size" => {
                let s = take(&mut args, i);
                if let Some((w, h)) = s.split_once('x') {
                    shot.size = Some([w.parse().unwrap_or(1280), h.parse().unwrap_or(720)]);
                }
            }
            _ => i += 1,
        }
    }
    if shot.path.is_some() && shot.frame == 0 {
        shot.frame = 120;
    }
    if args.first().is_some_and(|a| a == "new") {
        let Some(dir) = args.get(1).map(PathBuf::from) else {
            eprintln!("usage: gamestudio new <folder>");
            std::process::exit(1);
        };
        let name = dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or("My Game".into());
        match project::create_project(&dir, &name) {
            Ok(()) => println!("created {} - run it with: gamestudio {}", dir.display(), dir.display()),
            Err(e) => {
                eprintln!("error: {e}");
                std::process::exit(1);
            }
        }
        return;
    }
    let mut edit = true;
    if args.first().is_some_and(|a| a == "run") {
        args.remove(0);
        edit = false;
    } else if args.first().is_some_and(|a| a == "edit") {
        args.remove(0);
    }
    if args.first().is_some_and(|a| a == "-h" || a == "--help") {
        println!(
            "GameStudio {}\n\nusage: gamestudio [edit] [project-folder]   open the editor (default)\n       gamestudio run <project-folder>       play the game only (F1 shows the editor)\n       gamestudio new <folder>               create a new project\n\nkeys: F5 play/restart, Shift+F5 stop, F6 pause, F1 editor, Ctrl+P commands, Ctrl+/ all shortcuts",
            env!("CARGO_PKG_VERSION")
        );
        return;
    }
    let root = match args.first() {
        Some(p) => PathBuf::from(p),
        None => {
            // no project named: open the last one (or the tech demo) behind the project viewer
            if edit {
                editor::START_WITH_PROJECTS.store(true, std::sync::atomic::Ordering::Relaxed);
            }
            editor::last_project().unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/techdemo"))
        }
    };
    let root = std::fs::canonicalize(&root).unwrap_or(root);
    if !project::is_project(&root) {
        eprintln!("'{}' is not a GameStudio project (no main.lua or game.json)", root.display());
        std::process::exit(1);
    }
    let el = winit::event_loop::EventLoop::new().expect("event loop");
    let mut app = app::App::new(root, shot, edit);
    el.run_app(&mut app).expect("run");
}
