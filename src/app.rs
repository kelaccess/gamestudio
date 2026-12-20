//! Window + GPU setup and the main loop. Runs the engine, the editor UI (egui) and renders the
//! game either into the editor's scene panel, straight to the window (editor hidden), or into a
//! separate game window (detached layout).

use crate::editor::{Editor, Profiler, Sample};
use crate::engine::{Engine, RunState};
use crate::render::Renderer;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;
use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, DeviceId, ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{CursorGrabMode, Fullscreen, Window, WindowId};

pub struct Gpu {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub adapter_name: String,
}

struct GameWin {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
}

struct GameTex {
    _tex: wgpu::Texture,
    view: wgpu::TextureView,
    size: [u32; 2],
}

/// Where the game image goes this frame.
#[derive(Clone, Copy)]
enum GameOut {
    /// Directly into the target (editor hidden), egui drawn on top.
    Direct,
    /// Into the offscreen texture shown by the scene panel (size in pixels).
    Texture([u32; 2]),
    /// Not on the main window (detached or no scene panel visible).
    None,
}

struct Running {
    // Drop order matters: egui-winit owns the Wayland clipboard, which must go before the window.
    egui_state: egui_winit::State,
    game_win: Option<GameWin>,
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    gpu: Gpu,
    renderer: Renderer,
    engine: Engine,
    last: Instant,
    mouse_locked: bool,
    /// While a number field is dragged: the virtual pointer (points), the real cursor position to
    /// return to, whether a true lock worked (else confined + warped back), and raw motion.
    drag_lock: Option<(egui::Pos2, winit::dpi::PhysicalPosition<f64>, bool)>,
    drag_acc: (f64, f64),
    /// After a drag ends: tell egui where the real cursor is again.
    drag_return: Option<egui::Pos2>,
    fps_timer: Instant,
    fps_frames: u32,
    fps: f32,
    frame_no: u64,
    shot: ShotPlan,
    egui_ctx: egui::Context,
    egui_rend: egui_wgpu::Renderer,
    editor: Editor,
    game_tex: GameTex,
    prof: Profiler,
    game_had_keys: bool,
    render_ms: f32,
}

/// Automated capture used for testing: run `lua` at given frames, save a PNG at `frame`, then exit.
#[derive(Clone, Default)]
pub struct ShotPlan {
    pub path: Option<PathBuf>,
    pub frame: u64,
    pub lua: Vec<(u64, String)>,
    /// Editor actions to run at given frames (by palette label, e.g. "Add cube").
    pub actions: Vec<(u64, String)>,
    pub size: Option<[u32; 2]>,
    /// Fake editor input for tests: (frame, event) with "key:W:down", "key:W:up" or "click:X:Y".
    pub input: Vec<(u64, String)>,
}

pub struct App {
    root: PathBuf,
    shot: ShotPlan,
    edit: bool,
    run: Option<Running>,
}

impl App {
    pub fn new(root: PathBuf, shot: ShotPlan, edit: bool) -> Self {
        Self { root, shot, edit, run: None }
    }
}

fn init_gpu(window: Arc<Window>) -> (wgpu::Instance, wgpu::Adapter, wgpu::Surface<'static>, wgpu::SurfaceConfiguration, Gpu) {
    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor { backends: wgpu::Backends::PRIMARY, ..Default::default() });
    let surface = instance.create_surface(window.clone()).expect("create surface");
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: Some(&surface),
        force_fallback_adapter: false,
    }))
    .expect("no GPU adapter found");
    let info = adapter.get_info();
    let (device, queue) = pollster::block_on(adapter.request_device(
        &wgpu::DeviceDescriptor {
            label: Some("gamestudio"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
            memory_hints: wgpu::MemoryHints::Performance,
        },
        None,
    ))
    .expect("request device");
    let config = surface_config(&surface, &adapter, window.inner_size(), None);
    surface.configure(&device, &config);
    (instance, adapter, surface, config, Gpu { device, queue, adapter_name: format!("{} ({:?})", info.name, info.backend) })
}

fn surface_config(
    surface: &wgpu::Surface,
    adapter: &wgpu::Adapter,
    size: winit::dpi::PhysicalSize<u32>,
    prefer: Option<wgpu::TextureFormat>,
) -> wgpu::SurfaceConfiguration {
    let caps = surface.get_capabilities(adapter);
    let format = prefer
        .filter(|f| caps.formats.contains(f))
        .or_else(|| caps.formats.iter().copied().find(|f| f.is_srgb()))
        .unwrap_or(caps.formats[0]);
    wgpu::SurfaceConfiguration {
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        format,
        width: size.width.max(1),
        height: size.height.max(1),
        present_mode: if std::env::var("GS_NOVSYNC").is_ok() { wgpu::PresentMode::AutoNoVsync } else { wgpu::PresentMode::AutoVsync },
        desired_maximum_frame_latency: 2,
        alpha_mode: caps.alpha_modes[0],
        view_formats: vec![],
    }
}

fn make_game_tex(device: &wgpu::Device, format: wgpu::TextureFormat, size: [u32; 2]) -> GameTex {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("game view"),
        size: wgpu::Extent3d { width: size[0].max(1), height: size[1].max(1), depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let view = tex.create_view(&Default::default());
    GameTex { _tex: tex, view, size }
}

fn is_fkey(k: egui::Key) -> bool {
    use egui::Key::*;
    matches!(k, F1 | F2 | F3 | F4 | F5 | F6 | F7 | F8 | F9 | F10 | F11 | F12 | Escape)
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.run.is_some() {
            return;
        }
        if self.shot.path.is_some() {
            crate::editor::NO_PREFS_SAVE.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        let mut engine = Engine::new(self.root.clone());
        let [w, h] = match self.shot.size {
            Some(s) => s,
            None if self.edit => [1600, 940],
            None => engine.config.window,
        };
        let attrs = Window::default_attributes()
            .with_title(format!("{} - GameStudio", engine.config.name))
            .with_inner_size(winit::dpi::LogicalSize::new(w.max(320), h.max(200)));
        let window = Arc::new(el.create_window(attrs).expect("create window"));
        let (instance, adapter, surface, config, gpu) = init_gpu(window.clone());
        engine.shared.borrow_mut().console.info(format!("GPU: {}", gpu.adapter_name));
        let renderer = Renderer::new(&gpu.device);

        let egui_ctx = egui::Context::default();
        let egui_state = egui_winit::State::new(
            egui_ctx.clone(),
            egui::ViewportId::ROOT,
            &*window,
            Some(window.scale_factor() as f32),
            None,
            Some(gpu.device.limits().max_texture_dimension_2d as usize),
        );
        let mut egui_rend = egui_wgpu::Renderer::new(&gpu.device, config.format, None, 1, false);
        let game_tex = make_game_tex(&gpu.device, config.format, [1, 1]);
        let tex_id = egui_rend.register_native_texture(&gpu.device, &game_tex.view, wgpu::FilterMode::Nearest);
        let mut editor = Editor::new(tex_id, self.edit);
        editor.on_project_opened(&engine);
        if !self.edit {
            engine.play();
        }
        el.set_control_flow(ControlFlow::Poll);
        self.run = Some(Running {
            window,
            surface,
            config,
            instance,
            adapter,
            gpu,
            renderer,
            engine,
            last: Instant::now(),
            mouse_locked: false,
            drag_lock: None,
            drag_acc: (0.0, 0.0),
            drag_return: None,
            fps_timer: Instant::now(),
            fps_frames: 0,
            fps: 0.0,
            frame_no: 0,
            shot: self.shot.clone(),
            egui_ctx,
            egui_state,
            egui_rend,
            editor,
            game_tex,
            prof: Profiler::default(),
            game_win: None,
            game_had_keys: false,
            render_ms: 0.0,
        });
    }

    fn window_event(&mut self, el: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(r) = self.run.as_mut() else { return };

        // ---- the detached game window: everything goes to the game
        if r.game_win.as_ref().is_some_and(|g| g.window.id() == id) {
            let running = r.engine.is_running();
            r.engine.shared.borrow_mut().input.on_window_event(&event, running, running);
            match event {
                WindowEvent::CloseRequested => r.editor.detached = false,
                WindowEvent::Resized(size) => {
                    let g = r.game_win.as_mut().unwrap();
                    g.config.width = size.width.max(1);
                    g.config.height = size.height.max(1);
                    g.surface.configure(&r.gpu.device, &g.config);
                }
                WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed && !event.repeat => {
                    if let PhysicalKey::Code(code) = event.physical_key {
                        let shift = r.engine.shared.borrow().input.key_code_held(KeyCode::ShiftLeft);
                        match code {
                            KeyCode::F5 if shift => r.engine.stop(),
                            KeyCode::F5 if r.engine.state == RunState::Editing => r.engine.play(),
                            KeyCode::F5 => r.engine.restart(),
                            KeyCode::F6 => r.engine.pause(),
                            KeyCode::Escape => r.engine.shared.borrow_mut().input.want_lock = false,
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
            return;
        }

        // ---- main window
        let _ = r.egui_state.on_window_event(&r.window, &event);
        let to_game = r.editor.keyboard_to_game(&r.engine) && !r.editor.detached;
        let in_view = r.mouse_locked || {
            let m = r.engine.shared.borrow().input.mouse_px;
            r.viewport_px().is_some_and(|(min, size)| m.x >= min[0] && m.y >= min[1] && m.x < min[0] + size[0] && m.y < min[1] + size[1])
        };
        r.engine.shared.borrow_mut().input.on_window_event(&event, to_game, to_game && in_view);
        match event {
            WindowEvent::CloseRequested => {
                if r.shot.path.is_some() {
                    el.exit();
                } else {
                    r.editor.request_quit(&mut r.engine);
                }
            }
            WindowEvent::Resized(size) => {
                r.config.width = size.width.max(1);
                r.config.height = size.height.max(1);
                r.surface.configure(&r.gpu.device, &r.config);
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed && !event.repeat => {
                if event.physical_key == PhysicalKey::Code(KeyCode::Escape) && r.mouse_locked {
                    r.engine.shared.borrow_mut().input.want_lock = false;
                }
            }
            WindowEvent::RedrawRequested => r.frame(el),
            _ => {}
        }
    }

    fn device_event(&mut self, _el: &ActiveEventLoop, _id: DeviceId, event: DeviceEvent) {
        if let (Some(r), DeviceEvent::MouseMotion { delta }) = (self.run.as_mut(), event) {
            if r.drag_lock.is_some() {
                r.drag_acc.0 += delta.0;
                r.drag_acc.1 += delta.1;
            }
            if r.editor.keyboard_to_game(&r.engine) || r.editor.detached {
                r.engine.shared.borrow_mut().input.on_mouse_motion(delta.0, delta.1);
            }
        }
    }

    fn about_to_wait(&mut self, _el: &ActiveEventLoop) {
        if let Some(r) = self.run.as_ref() {
            r.window.request_redraw();
        }
    }
}

impl Running {
    /// The game area on the main window in physical pixels: (min, size).
    fn viewport_px(&self) -> Option<([f32; 2], [f32; 2])> {
        if self.editor.detached {
            return None;
        }
        if !self.editor.visible {
            return Some(([0.0, 0.0], [self.config.width as f32, self.config.height as f32]));
        }
        let ppp = self.egui_ctx.pixels_per_point();
        self.editor.viewport.map(|r| ([r.min.x * ppp, r.min.y * ppp], [r.width() * ppp, r.height() * ppp]))
    }

    /// Keeps the mouse in place while a number field is dragged (so it never runs off screen).
    fn sync_drag_lock(&mut self) {
        let want = crate::editor::style::drag_lock_active() && !self.mouse_locked && self.shot.path.is_none();
        match (&self.drag_lock, want) {
            (None, true) => {
                let Some(pos) = self.egui_ctx.input(|i| i.pointer.latest_pos()) else { return };
                let ppp = self.egui_ctx.pixels_per_point() as f64;
                let phys = winit::dpi::PhysicalPosition::new(pos.x as f64 * ppp, pos.y as f64 * ppp);
                let locked = self.window.set_cursor_grab(CursorGrabMode::Locked).is_ok();
                if !locked {
                    let _ = self.window.set_cursor_grab(CursorGrabMode::Confined);
                }
                self.window.set_cursor_visible(false);
                self.drag_acc = (0.0, 0.0);
                self.drag_lock = Some((pos, phys, locked));
            }
            (Some((_, phys, locked)), false) => {
                let (phys, locked) = (*phys, *locked);
                let _ = self.window.set_cursor_grab(CursorGrabMode::None);
                if !locked {
                    let _ = self.window.set_cursor_position(phys);
                }
                self.window.set_cursor_visible(true);
                self.drag_lock = None;
                let ppp = self.egui_ctx.pixels_per_point() as f64;
                self.drag_return = Some(egui::pos2((phys.x / ppp) as f32, (phys.y / ppp) as f32));
            }
            (Some((_, phys, false)), true) => {
                let _ = self.window.set_cursor_position(*phys);
            }
            _ => {}
        }
    }

    fn sync_mouse_lock(&mut self) {
        let want = self.engine.shared.borrow().input.want_lock
            && self.engine.state == RunState::Playing
            && (self.editor.keyboard_to_game(&self.engine) || self.editor.detached);
        if want == self.mouse_locked {
            return;
        }
        let win = self.game_win.as_ref().map(|g| g.window.clone()).unwrap_or_else(|| self.window.clone());
        if want {
            let _ = win.set_cursor_grab(CursorGrabMode::Locked).or_else(|_| win.set_cursor_grab(CursorGrabMode::Confined));
            win.set_cursor_visible(false);
            self.mouse_locked = true;
        } else {
            let _ = win.set_cursor_grab(CursorGrabMode::None);
            win.set_cursor_visible(true);
            self.mouse_locked = false;
        }
    }

    fn sync_game_window(&mut self, el: &ActiveEventLoop) {
        if self.editor.detached && self.game_win.is_none() {
            let [w, h] = self.engine.config.window;
            let attrs = Window::default_attributes()
                .with_title(format!("{} - game", self.engine.config.name))
                .with_inner_size(winit::dpi::LogicalSize::new(w.max(320), h.max(200)));
            match el.create_window(attrs) {
                Ok(win) => {
                    let win = Arc::new(win);
                    match self.instance.create_surface(win.clone()) {
                        Ok(surface) => {
                            let config = surface_config(&surface, &self.adapter, win.inner_size(), Some(self.config.format));
                            surface.configure(&self.gpu.device, &config);
                            self.game_win = Some(GameWin { window: win, surface, config });
                        }
                        Err(e) => {
                            self.editor.detached = false;
                            self.engine.shared.borrow_mut().console.error(format!("can't open game window: {e}"));
                        }
                    }
                }
                Err(e) => {
                    self.editor.detached = false;
                    self.engine.shared.borrow_mut().console.error(format!("can't open game window: {e}"));
                }
            }
        } else if !self.editor.detached && self.game_win.is_some() {
            if self.mouse_locked {
                self.engine.shared.borrow_mut().input.want_lock = false;
                self.sync_mouse_lock();
            }
            self.game_win = None;
        }
    }

    fn frame(&mut self, el: &ActiveEventLoop) {
        let now = Instant::now();
        let mut dt = (now - self.last).as_secs_f32();
        self.last = now;
        self.frame_no += 1;
        if self.shot.path.is_some() {
            dt = 1.0 / 60.0; // deterministic timing for captures
        }
        for (f, code) in self.shot.lua.clone() {
            if f == self.frame_no {
                self.engine.eval(&code);
            }
        }
        for (f, label) in self.shot.actions.clone() {
            if f == self.frame_no {
                self.editor.run_by_label(&label, &self.egui_ctx, &mut self.engine);
            }
        }

        // fps
        self.fps_frames += 1;
        let el_t = self.fps_timer.elapsed().as_secs_f32();
        if el_t >= 0.5 {
            self.fps = self.fps_frames as f32 / el_t;
            self.fps_frames = 0;
            self.fps_timer = Instant::now();
        }
        self.prof.fps = self.fps;

        if self.engine.poll_files() {
            self.editor.files_changed(&self.engine);
        }

        // ---- editor UI
        let t_ui = Instant::now();
        let mut raw = self.egui_state.take_egui_input(&self.window);
        if self.editor.keyboard_to_game(&self.engine) && !self.editor.detached {
            // The game owns the keyboard: only function keys, Esc and Ctrl/Alt combos reach the editor.
            raw.events.retain(|e| match e {
                egui::Event::Text(_) => false,
                egui::Event::Key { key, modifiers, .. } => modifiers.ctrl || modifiers.alt || is_fkey(*key),
                _ => true,
            });
        }
        if let Some(p) = self.drag_return.take() {
            raw.events.push(egui::Event::PointerMoved(p));
        }
        // number-field drag: real pointer moves are replaced by the virtual pointer (raw motion)
        if let Some((virt, ..)) = self.drag_lock.as_mut() {
            let ppp = self.egui_ctx.pixels_per_point() as f64;
            raw.events.retain(|e| !matches!(e, egui::Event::PointerMoved(_)));
            *virt += egui::vec2((self.drag_acc.0 / ppp) as f32, (self.drag_acc.1 / ppp) as f32);
            self.drag_acc = (0.0, 0.0);
            raw.events.push(egui::Event::PointerMoved(*virt));
        }
        for (f, ev) in &self.shot.input {
            if *f != self.frame_no {
                continue;
            }
            let parts: Vec<&str> = ev.split(':').collect();
            match parts.as_slice() {
                ["key", name, state] => {
                    if let Some(key) = egui::Key::from_name(name) {
                        raw.events.push(egui::Event::Key {
                            key,
                            physical_key: Some(key),
                            pressed: *state == "down",
                            repeat: false,
                            modifiers: Default::default(),
                        });
                    }
                }
                ["click", x, y] => {
                    let pos = egui::pos2(x.parse().unwrap_or(0.0), y.parse().unwrap_or(0.0));
                    raw.events.push(egui::Event::PointerMoved(pos));
                    for pressed in [true, false] {
                        raw.events.push(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() });
                    }
                }
                // drag testing: move:X:Y, press:X:Y, release:X:Y
                [kind @ ("move" | "press" | "release"), x, y] => {
                    let pos = egui::pos2(x.parse().unwrap_or(0.0), y.parse().unwrap_or(0.0));
                    raw.events.push(egui::Event::PointerMoved(pos));
                    if *kind != "move" {
                        raw.events.push(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: *kind == "press", modifiers: Default::default() });
                    }
                }
                ["ctrl", name] => {
                    if let Some(key) = egui::Key::from_name(name) {
                        for pressed in [true, false] {
                            let modifiers = egui::Modifiers { ctrl: true, command: true, ..Default::default() };
                            raw.events.push(egui::Event::Key { key, physical_key: Some(key), pressed, repeat: false, modifiers });
                        }
                    }
                }
                ["paste", ..] => raw.events.push(egui::Event::Paste(ev["paste:".len()..].replace("\\n", "\n"))),
                _ => eprintln!("--input: can't parse '{ev}'"),
            }
        }
        let Running { egui_ctx, editor, engine, prof, .. } = self;
        let out = egui_ctx.run(raw, |ctx| editor.ui(ctx, engine, prof));
        self.egui_state.handle_platform_output(&self.window, out.platform_output);
        let ppp = out.pixels_per_point;
        let jobs = self.egui_ctx.tessellate(out.shapes, ppp);
        let ui_ms = t_ui.elapsed().as_secs_f32() * 1000.0;

        if self.editor.quit {
            if self.shot.path.is_none() {
                self.save_thumb();
            }
            el.exit();
            return;
        }
        if std::mem::take(&mut self.editor.thumb_request) {
            self.save_thumb();
        }
        self.sync_drag_lock();
        if std::mem::take(&mut self.editor.fullscreen_toggle) {
            let fs = self.window.fullscreen().is_some();
            self.window.set_fullscreen(if fs { None } else { Some(Fullscreen::Borderless(None)) });
        }
        self.sync_game_window(el);

        // ---- where does the game go, and how big is it
        let win = [self.config.width, self.config.height];
        let (game_out, area) = if let Some(g) = &self.game_win {
            (GameOut::None, Some(([0.0, 0.0], [g.config.width as f32, g.config.height as f32])))
        } else if !self.editor.visible {
            (GameOut::Direct, self.viewport_px())
        } else {
            match self.viewport_px() {
                Some((min, size)) if size[0] >= 2.0 && size[1] >= 2.0 => (GameOut::Texture([size[0].round() as u32, size[1].round() as u32]), Some((min, size))),
                _ => (GameOut::None, None),
            }
        };
        let game_size = match (game_out, &self.game_win) {
            (_, Some(g)) => [g.config.width, g.config.height],
            (GameOut::Texture(s), _) => s,
            _ => win,
        };
        {
            let mut st = self.engine.shared.borrow_mut();
            st.fps = self.fps;
            st.input.poll_gamepads();
            let game = Renderer::game_size(game_size, st.world.fx.pixel);
            if let Some((min, size)) = area {
                let m = st.input.mouse_px;
                st.input.mouse_game = glam::Vec2::new((m.x - min[0]) / size[0] * game[0] as f32, (m.y - min[1]) / size[1] * game[1] as f32);
            }
            st.screen = glam::Vec2::new(game[0] as f32, game[1] as f32);
        }

        // ---- game logic
        let game_keys = self.editor.keyboard_to_game(&self.engine) || self.editor.detached;
        if self.game_had_keys && !game_keys {
            self.engine.shared.borrow_mut().input.release_all();
        }
        self.game_had_keys = game_keys;
        self.engine.update(dt);
        self.engine.shared.borrow_mut().input.end_frame();
        self.sync_mouse_lock();
        if self.engine.shared.borrow().quit_requested {
            if self.editor.visible || self.engine.state != RunState::Playing && self.shot.path.is_none() {
                // In the editor, quit() from Lua just stops the game.
                self.engine.shared.borrow_mut().quit_requested = false;
                self.engine.stop();
            } else {
                el.exit();
                return;
            }
        }

        // ---- textures
        for (id, delta) in &out.textures_delta.set {
            self.egui_rend.update_texture(&self.gpu.device, &self.gpu.queue, *id, delta);
        }
        if let GameOut::Texture(s) = game_out {
            if self.game_tex.size != s {
                self.game_tex = make_game_tex(&self.gpu.device, self.config.format, s);
                self.egui_rend.update_egui_texture_from_wgpu_texture(&self.gpu.device, &self.game_tex.view, wgpu::FilterMode::Nearest, self.editor.game_tex);
            }
        }

        let t_r = Instant::now();
        if self.shot.path.is_some() && self.frame_no >= self.shot.frame {
            self.capture(win, game_out, &jobs, ppp);
            el.exit();
            return;
        }

        // ---- detached game window
        if let Some(g) = self.game_win.take() {
            if let Ok(frame) = g.surface.get_current_texture() {
                let view = frame.texture.create_view(&Default::default());
                let mut enc = self.gpu.device.create_command_encoder(&Default::default());
                self.render_game(&mut enc, &view, g.config.format, [g.config.width, g.config.height]);
                self.gpu.queue.submit([enc.finish()]);
                g.window.pre_present_notify();
                frame.present();
            } else {
                g.surface.configure(&self.gpu.device, &g.config);
            }
            self.game_win = Some(g);
        }

        // ---- main window
        let frame = match self.surface.get_current_texture() {
            Ok(f) => f,
            Err(wgpu::SurfaceError::Outdated | wgpu::SurfaceError::Lost) => {
                self.surface.configure(&self.gpu.device, &self.config);
                return;
            }
            Err(e) => {
                eprintln!("surface error: {e:?}");
                return;
            }
        };
        let view = frame.texture.create_view(&Default::default());
        let mut enc = self.gpu.device.create_command_encoder(&Default::default());
        let extra = self.draw(&mut enc, &view, self.config.format, win, game_out, &jobs, ppp);
        self.gpu.queue.submit(extra.into_iter().chain([enc.finish()]));
        for id in &out.textures_delta.free {
            self.egui_rend.free_texture(id);
        }
        self.render_ms = t_r.elapsed().as_secs_f32() * 1000.0;
        let cpu = now.elapsed().as_secs_f32() * 1000.0;
        self.engine.shared.borrow_mut().cpu_ms = cpu;
        self.prof.push(Sample {
            frame_ms: dt * 1000.0,
            cpu_ms: cpu,
            script_ms: self.engine.timings.script_ms,
            physics_ms: self.engine.timings.physics_ms,
            render_ms: self.render_ms,
            ui_ms,
        });
        self.window.pre_present_notify();
        frame.present();
    }

    fn render_game(&mut self, enc: &mut wgpu::CommandEncoder, view: &wgpu::TextureView, format: wgpu::TextureFormat, size: [u32; 2]) {
        let cam = self.editor.view.view_camera(&self.engine);
        {
            let st = self.engine.shared.borrow();
            self.renderer.render(&self.gpu.device, &self.gpu.queue, enc, &st.world, &st.assets, &cam, &st.hud, view, format, size);
        }
        let mut st = self.engine.shared.borrow_mut();
        st.view_proj = self.renderer.last_view_proj;
        st.stats = self.renderer.stats;
    }

    /// Draws the game (as decided by `game_out`) and the editor UI into `target`.
    /// Returns command buffers that must be submitted before the encoder.
    #[allow(clippy::too_many_arguments)]
    fn draw(
        &mut self,
        enc: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        format: wgpu::TextureFormat,
        size: [u32; 2],
        game_out: GameOut,
        jobs: &[egui::ClippedPrimitive],
        ppp: f32,
    ) -> Vec<wgpu::CommandBuffer> {
        let load = match game_out {
            GameOut::Direct => {
                self.render_game(enc, target, format, size);
                wgpu::LoadOp::Load
            }
            GameOut::Texture(s) => {
                let view = self.game_tex.view.clone();
                self.render_game(enc, &view, format, s);
                wgpu::LoadOp::Clear(wgpu::Color { r: 0.005, g: 0.005, b: 0.007, a: 1.0 })
            }
            GameOut::None => wgpu::LoadOp::Clear(wgpu::Color { r: 0.005, g: 0.005, b: 0.007, a: 1.0 }),
        };
        let sd = egui_wgpu::ScreenDescriptor { size_in_pixels: size, pixels_per_point: ppp };
        let extra = self.egui_rend.update_buffers(&self.gpu.device, &self.gpu.queue, enc, jobs, &sd);
        {
            let mut rp = enc
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("egui"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: target,
                        resolve_target: None,
                        ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                })
                .forget_lifetime();
            self.egui_rend.render(&mut rp, jobs, &sd);
        }
        extra
    }

    fn capture(&mut self, out: [u32; 2], game_out: GameOut, jobs: &[egui::ClippedPrimitive], ppp: f32) {
        let path = self.shot.path.clone().unwrap();
        let format = self.config.format;
        let tex = self.gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("capture"),
            size: wgpu::Extent3d { width: out[0], height: out[1], depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = tex.create_view(&Default::default());
        let mut enc = self.gpu.device.create_command_encoder(&Default::default());
        let extra = self.draw(&mut enc, &view, format, out, game_out, jobs, ppp);
        let row = (out[0] * 4).div_ceil(256) * 256;
        let buf = self.gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("capture"),
            size: (row * out[1]) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo { texture: &tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(out[1]) } },
            wgpu::Extent3d { width: out[0], height: out[1], depth_or_array_layers: 1 },
        );
        self.gpu.queue.submit(extra.into_iter().chain([enc.finish()]));
        buf.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        self.gpu.device.poll(wgpu::Maintain::Wait);
        let img = read_image(&self.gpu.device, &buf, row, out, format);
        match img.save(&path) {
            Ok(_) => eprintln!("saved capture to {}", path.display()),
            Err(e) => eprintln!("capture failed: {e}"),
        }
    }

    /// Renders the game view small and writes it to `<project>/.gamestudio/thumb.png` (project viewer).
    fn save_thumb(&mut self) {
        let out = [480u32, 270u32];
        let format = self.config.format;
        let tex = self.gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("thumbnail"),
            size: wgpu::Extent3d { width: out[0], height: out[1], depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = tex.create_view(&Default::default());
        let mut enc = self.gpu.device.create_command_encoder(&Default::default());
        self.render_game(&mut enc, &view, format, out);
        let row = (out[0] * 4).div_ceil(256) * 256;
        let buf = self.gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("thumbnail"),
            size: (row * out[1]) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo { texture: &tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(out[1]) } },
            wgpu::Extent3d { width: out[0], height: out[1], depth_or_array_layers: 1 },
        );
        self.gpu.queue.submit([enc.finish()]);
        buf.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        self.gpu.device.poll(wgpu::Maintain::Wait);
        let img = read_image(&self.gpu.device, &buf, row, out, format);
        let path = crate::editor::projects::thumb_path(&self.engine.root);
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Err(e) = img.save(&path) {
            eprintln!("thumbnail failed: {e}");
        }
    }
}

/// Copies a mapped readback buffer (rows padded to `row` bytes) into an RGBA image.
fn read_image(_device: &wgpu::Device, buf: &wgpu::Buffer, row: u32, out: [u32; 2], format: wgpu::TextureFormat) -> image::RgbaImage {
    let data = buf.slice(..).get_mapped_range();
    let bgra = matches!(format, wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb);
    let mut pixels: Vec<u8> = Vec::with_capacity((out[0] * out[1] * 4) as usize);
    for y in 0..out[1] {
        let start = (y * row) as usize;
        for px in data[start..start + (out[0] * 4) as usize].chunks_exact(4) {
            if bgra {
                pixels.extend_from_slice(&[px[2], px[1], px[0], 255]);
            } else {
                pixels.extend_from_slice(&[px[0], px[1], px[2], 255]);
            }
        }
    }
    image::RgbaImage::from_raw(out[0], out[1], pixels).unwrap()
}
