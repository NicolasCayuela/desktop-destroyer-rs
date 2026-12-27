#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Desktop Destroyer: wreck a picture of your own screen with eighteen ray-traced tools.

#![allow(clippy::needless_range_loop)] // x and y are handled by the same loop

mod audio;
mod capture;
mod demo;
mod game;
mod gpu;
mod rng;
mod sim;
mod synth;
mod text;
mod tiles;

use game::Game;
use gpu::{Frame, Gpu, Image, Inst};
use std::{path::Path, sync::Arc, time::Duration, time::Instant};
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{KeyCode, ModifiersState, PhysicalKey},
    window::{Fullscreen, Icon, Window, WindowButtons, WindowId},
};

/// Title picture: every tool can be picked. `hover` is the one under the mouse.
pub fn title_frame(size: (u32, u32), hover: Option<usize>) -> Frame {
    let b = text::title_board(size.0, size.1);
    Frame {
        unit: 32.0,
        ui_only: true,
        ui: vec![Inst { a: [0.0, 0.0, size.0 as f32, size.1 as f32], b: [0.0, 0.0, 1.0, 1.0], c: [0.0; 4] }],
        icon_area: b.area(),
        icons: (0..sim::TOOLS).map(|i| (i, b.icon(i, 0.0))).collect(),
        ui_top: hover.map_or(vec![], |i| b.highlight(i).to_vec()),
        ..Default::default()
    }
}

struct App {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    gpu: Gpu,
    audio: Option<audio::Audio>,
    /// None while the title window is showing.
    game: Option<Game>,
    start: Instant,
    last: Instant,
    focused: bool,
    /// Mouse position on the title window.
    pointer: [f32; 2],
    /// The system cursor is showing, and not the tool in hand.
    cursor: bool,
    frames: u32,
    /// Seconds spent drawing without a pause, for the statistics.
    busy: f32,
    mods: ModifiersState,
    /// Something outside the simulation asks for a frame.
    stale: bool,
}

impl App {
    fn new(el: &ActiveEventLoop) -> Result<Self, String> {
        let logo = text::logo();
        let attrs = Window::default_attributes()
            .with_title("Desktop Destroyer")
            .with_inner_size(LogicalSize::new(760.0, 600.0))
            .with_enabled_buttons(WindowButtons::CLOSE | WindowButtons::MINIMIZE)
            .with_window_icon(Icon::from_rgba(logo.px, logo.w, logo.h).ok())
            .with_resizable(false);
        let window = Arc::new(el.create_window(attrs).map_err(|e| e.to_string())?);
        if let Some(m) = window.current_monitor() {
            let (s, p, o) = (m.size(), m.position(), window.outer_size());
            window.set_outer_position(winit::dpi::PhysicalPosition::new(
                p.x + (s.width.saturating_sub(o.width) / 2) as i32,
                p.y + (s.height.saturating_sub(o.height) / 2) as i32,
            ));
        }
        // fonts are large once parsed, so they are only kept while drawing text
        let fonts = text::Fonts::load()?;
        let instance = gpu::instance();
        let surface = instance.create_surface(window.clone()).map_err(|e| e.to_string())?;
        let mut picked = None;
        let mut gpu = Gpu::new(
            &instance,
            Some(&surface),
            |a| {
                let caps = surface.get_capabilities(a);
                // colours are already gamma encoded, so avoid sRGB surfaces
                let f = caps.formats.iter().copied().find(|f| {
                    matches!(f, wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Rgba8Unorm)
                });
                let f = f.unwrap_or(caps.formats[0]);
                picked = Some((f, caps.alpha_modes[0]));
                f
            },
            &fonts.stamps(),
            None,
            false,
        )?;
        let (format, alpha_mode) = picked.ok_or("no surface format")?;
        let size = window.inner_size();
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::Fifo,
            desired_maximum_frame_latency: 1,
            alpha_mode,
            view_formats: vec![],
        };
        surface.configure(&gpu.device, &config);
        gpu.set_panel(&fonts.intro(config.width, config.height));
        gpu.set_desktop(&Image { w: 1, h: 1, px: vec![0; 4] });
        let audio = audio::Audio::new().map_err(|e| eprintln!("sound disabled: {e}")).ok();
        let now = Instant::now();
        Ok(Self { window, surface, config, gpu, audio, game: None, start: now, last: now, focused: true, pointer: [-1.0; 2], cursor: true, frames: 0, busy: 0.0, mods: ModifiersState::empty(), stale: true })
    }

    fn title_hover(&self) -> Option<usize> {
        text::title_board(self.config.width, self.config.height).hit(self.pointer)
    }

    /// Hide the title, photograph the screen, then cover it.
    fn begin(&mut self, tool: usize) -> Result<(), String> {
        let m = self.window.current_monitor().or_else(|| self.window.primary_monitor()).ok_or("no monitor found")?;
        self.window.set_visible(false);
        std::thread::sleep(Duration::from_millis(350)); // let the closing animation finish
        let (p, s) = (m.position(), m.size());
        let shot = capture::monitor(p.x, p.y, s.width, s.height)?;
        self.gpu.set_panel(&text::Fonts::load()?.menu(Game::cell_size(shot.w, shot.h)));
        self.gpu.set_desktop(&shot);
        let mut game = Game::new(&shot, self.start.elapsed().as_micros() as u32);
        game.input.mouse = [s.width as f32 / 2.0, s.height as f32 / 2.0];
        game.select(tool);
        self.window.set_fullscreen(Some(Fullscreen::Borderless(Some(m))));
        self.window.set_visible(true);
        self.window.focus_window();
        self.game = Some(game);
        self.show_cursor();
        self.stale = true;
        self.last = Instant::now();
        self.start = self.last;
        self.frames = 0;
        self.busy = 0.0;
        Ok(())
    }

    fn set_menu(&mut self, open: bool) {
        if let Some(g) = &mut self.game {
            g.menu_open = open;
            self.stale = true;
        }
        self.show_cursor();
    }
    /// The system cursor points at the menu and at the toolbar; elsewhere the tool replaces it.
    fn show_cursor(&mut self) {
        let on = self.game.as_ref().is_none_or(|g| g.menu_open || g.over_dock());
        if on != self.cursor {
            self.cursor = on;
            self.window.set_cursor_visible(on);
        }
    }
    fn choose(&mut self, tool: usize) {
        if let Some(g) = &mut self.game {
            g.select(tool);
            self.stale = true;
        }
        self.show_cursor();
    }

    /// An untouched game asks for no frame at all.
    fn wants_frame(&self) -> bool {
        self.stale || self.gpu.incomplete || self.game.as_ref().is_some_and(Game::dirty)
    }

    fn redraw(&mut self) -> Result<(), String> {
        self.stale = false;
        let now = Instant::now();
        let gap = (now - self.last).as_secs_f32();
        if gap < 0.1 {
            self.busy += gap;
            self.frames += 1;
        }
        let dt = gap.min(0.1);
        self.last = now;
        let size = (self.config.width, self.config.height);
        let frame = match &mut self.game {
            Some(g) => {
                // small steps keep fast strokes smooth on slow machines
                let n = (dt / 0.02).ceil().max(1.0);
                let mut loops = [(0.0, 0.0); synth::Loop::COUNT];
                for _ in 0..n as usize {
                    g.step(dt / n);
                    loops = g.sim.loops;
                }
                if !self.focused {
                    loops = Default::default();
                }
                if let Some(a) = &self.audio {
                    a.update(&g.sim.sfx, &loops);
                }
                g.sim.sfx.clear();
                g.frame(dt)
            }
            None => title_frame(size, self.title_hover()),
        };
        self.show_cursor();
        let out = match self.surface.get_current_texture() {
            Ok(t) => t,
            Err(wgpu::SurfaceError::OutOfMemory) => return Err("the GPU ran out of memory".into()),
            Err(_) => {
                self.surface.configure(&self.gpu.device, &self.config);
                self.stale = true;
                // the marks of this frame must not be lost
                if let Some(g) = &mut self.game {
                    g.sim.decals = frame.decals;
                }
                return Ok(());
            }
        };
        self.gpu.render(&out.texture.create_view(&Default::default()), size, &frame);
        out.present();
        Ok(())
    }

    /// Returns false when the application should quit.
    fn event(&mut self, ev: WindowEvent) -> Result<bool, String> {
        match ev {
            WindowEvent::CloseRequested => return Ok(false),
            WindowEvent::Resized(s) if s.width > 0 && s.height > 0 => {
                self.stale = true;
                self.config.width = s.width;
                self.config.height = s.height;
                self.surface.configure(&self.gpu.device, &self.config);
                if self.game.is_none() {
                    self.gpu.set_panel(&text::Fonts::load()?.intro(s.width, s.height));
                    self.gpu.set_desktop(&Image { w: 1, h: 1, px: vec![0; 4] });
                }
            }
            WindowEvent::ModifiersChanged(m) => self.mods = m.state(),
            WindowEvent::Focused(f) => {
                self.stale = true;
                self.focused = f;
                if let (false, Some(g)) = (f, &mut self.game) {
                    g.input.left = false;
                }
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed && !event.repeat => {
                let PhysicalKey::Code(code) = event.physical_key else { return Ok(true) };
                if code == KeyCode::Escape {
                    return Ok(false);
                }
                if self.game.is_none() {
                    // Alt, Ctrl, Win and friends belong to the system
                    if !is_modifier(code) {
                        let shift = if self.mods.shift_key() { 9 } else { 0 };
                        self.begin(tool_key(code).map_or(sim::HAMMER, |t| t + shift))?;
                    }
                } else if let (KeyCode::Tab, Some(g)) = (code, &mut self.game) {
                    g.dock_on = !g.dock_on;
                    self.stale = true;
                } else if let Some(t) = tool_key(code) {
                    self.choose(if self.mods.shift_key() { t + 9 } else { t });
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let up = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32,
                };
                if let (Some(g), true) = (&self.game, up != 0.0) {
                    let step = if up > 0.0 { sim::TOOLS - 1 } else { 1 };
                    let next = (g.sim.tool + step) % sim::TOOLS;
                    if !g.menu_open {
                        self.choose(next);
                    }
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                if let Some(g) = &mut self.game {
                    g.input.mouse = [position.x as f32, position.y as f32];
                } else {
                    let before = self.title_hover();
                    self.pointer = [position.x as f32, position.y as f32];
                    self.stale |= before != self.title_hover();
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let down = state == ElementState::Pressed;
                match (&mut self.game, button) {
                    (None, MouseButton::Left | MouseButton::Right) if down => self.begin(self.title_hover().unwrap_or(sim::HAMMER))?,
                    (Some(g), MouseButton::Left) => {
                        // asked before the button counts as a stroke, which would hide the toolbar
                        let pick = g.hovered().filter(|_| down);
                        g.input.left = down;
                        if let Some(t) = pick {
                            self.choose(t);
                        }
                    }
                    (Some(g), MouseButton::Right) if down => {
                        let open = !g.menu_open;
                        if open { self.set_menu(true) } else { let t = g.sim.tool; self.choose(t) }
                    }
                    _ => {}
                }
            }
            WindowEvent::RedrawRequested => self.redraw()?,
            _ => {}
        }
        Ok(true)
    }
}

fn is_modifier(c: KeyCode) -> bool {
    use KeyCode::*;
    matches!(c, AltLeft | AltRight | ControlLeft | ControlRight | ShiftLeft | ShiftRight | SuperLeft | SuperRight | PrintScreen)
}

/// Physical keys, so the digit row works on AZERTY without Shift.
fn tool_key(c: KeyCode) -> Option<usize> {
    use KeyCode::*;
    const ROWS: [[KeyCode; 9]; 3] = [
        [Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9],
        [F1, F2, F3, F4, F5, F6, F7, F8, F9],
        [Numpad1, Numpad2, Numpad3, Numpad4, Numpad5, Numpad6, Numpad7, Numpad8, Numpad9],
    ];
    ROWS.iter().find_map(|r| r.iter().position(|k| *k == c))
}

#[derive(Default)]
struct Shell {
    app: Option<App>,
    error: Option<String>,
}

impl ApplicationHandler for Shell {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.app.is_none() {
            match App::new(el) {
                Ok(a) => {
                    a.window.request_redraw();
                    self.app = Some(a);
                }
                Err(e) => {
                    self.error = Some(e);
                    el.exit();
                }
            }
        }
    }
    fn about_to_wait(&mut self, _: &ActiveEventLoop) {
        // asked again on every turn: a request made while the window is hidden is lost
        if let Some(a) = &self.app
            && a.wants_frame()
        {
            a.window.request_redraw();
        }
    }
    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, ev: WindowEvent) {
        let Some(app) = &mut self.app else { return };
        match app.event(ev) {
            Ok(true) => {}
            Ok(false) => el.exit(),
            Err(e) => {
                self.error = Some(e);
                el.exit();
            }
        }
    }
}

fn play() -> Result<(), String> {
    let el = EventLoop::new().map_err(|e| e.to_string())?;
    el.set_control_flow(ControlFlow::Wait);
    let mut shell = Shell::default();
    el.run_app(&mut shell).map_err(|e| e.to_string())?;
    if let Some(a) = shell.app.take()
        && std::env::var_os("DESKTOP_DESTROYER_STATS").is_some()
    {
        let playing = a.game.as_ref().map(|g| text::TOOL_NAMES[g.sim.tool]);
        eprintln!("{} | {}x{} | playing: {playing:?} | sound: {} | {:.1} fps while drawing", a.gpu.adapter_name, a.config.width, a.config.height, a.audio.is_some(), a.frames as f32 / a.busy.max(1e-3));
    }
    shell.error.map_or(Ok(()), Err)
}

fn fail(msg: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MessageBoxW};
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (m, t) = (wide(msg), wide("Desktop Destroyer"));
    // SAFETY: both strings are NUL terminated and outlive the call.
    unsafe { MessageBoxW(std::ptr::null_mut(), m.as_ptr(), t.as_ptr(), MB_ICONERROR) };
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let headless = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["--demo", dir, ref only @ ..] => Some(demo::run(Path::new(dir), only)),
        ["--bench", ref only @ ..] => Some(demo::bench(only)),
        ["--sprite", tool, file] => Some(demo::sprite(tool, Path::new(file))),
        ["--wav", dir] => Some(demo::wav(Path::new(dir))),
        _ => None,
    };
    match headless {
        Some(Ok(())) => {}
        Some(Err(e)) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
        None => {
            if let Err(e) = play() {
                fail(&e);
                std::process::exit(1);
            }
        }
    }
}
