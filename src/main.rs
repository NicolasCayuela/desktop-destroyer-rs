#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Desktop Destroyer: wreck a picture of your own screen with eighteen ray-traced tools.

#![allow(clippy::needless_range_loop)] // x and y are handled by the same loop

mod audio;
mod capture;
mod demo;
mod game;
mod gpu;
mod mesh;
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

/// Scrollable title screen / instant in-game picker showing all 80 tools grouped under 4 sub-tab headers.
pub fn title_frame(size: (u32, u32), scroll: f32, active_tab: usize, hover: Option<(usize, [f32; 4])>, hover_tab: Option<usize>) -> Frame {
    title_frame_at(size, [0.0, 0.0], None, scroll, active_tab, hover, hover_tab)
}

fn title_frame_at(
    size: (u32, u32),
    off: [f32; 2],
    backdrop: Option<(u32, u32)>,
    scroll: f32,
    active_tab: usize,
    hover: Option<(usize, [f32; 4])>,
    hover_tab: Option<usize>,
) -> Frame {
    let l = text::TitleLayout::new(size.0, size.1);
    let [ox, oy] = off;
    let view_h = (l.h - l.header_h).max(1.0);
    let total_h = l.header_h + l.content_h;
    let scroll = scroll.clamp(0.0, l.max_scroll);
    let mut icons = Vec::with_capacity(sim::TOOLS);
    for tab in 0..game::TABS {
        for slot in 0..game::TAB_TOOLS[tab].len() {
            let tool = game::TAB_TOOLS[tab][slot];
            let [x, y, ..] = l.slot_in_content(tab, slot);
            icons.push((tool, game::icon(tool, [x + 2.0 * l.cell, y + 1.02 * l.cell], l.cell * 0.85, 0.0)));
        }
    }
    let flat = |x, y, w, h, c| Inst { a: [x, y, w, h], b: [0.0; 4], c };
    let outline = |[x, y, w, h]: [f32; 4], t: f32, c: [f32; 4]| [
        flat(x, y, w, t, c),
        flat(x, y + h - t, w, t, c),
        flat(x, y, t, h, c),
        flat(x + w - t, y, t, h, c),
    ];
    let shift_r = |[x, y, w, h]: [f32; 4]| [x + ox, y + oy, w, h];
    let mut ui = Vec::new();
    if let Some((sw, sh)) = backdrop {
        ui.push(flat(0.0, 0.0, sw as f32, sh as f32, [0.04, 0.02, 0.08, 0.62]));
    }
    ui.push(Inst {
        a: [ox, oy + l.header_h, l.w, view_h],
        b: [0.0, (l.header_h + scroll) / total_h, 1.0, view_h / total_h],
        c: [0.0; 4],
    });
    let mut ui_top = Vec::new();
    // Hover highlight on the hovered tool (only below the sticky header)
    if let Some((_, r)) = hover {
        ui_top.extend(outline(shift_r(r), (l.cell * 0.08).ceil(), [1.0; 4]));
    }
    // Sticky top header drawn on top so scrolled icons tuck cleanly underneath
    ui_top.push(Inst { a: [ox, oy, l.w, l.header_h], b: [0.0, 0.0, 1.0, l.header_h / total_h], c: [0.0; 4] });
    // Active & hovered tab outlines in the sticky header
    let tab_t = (2.5 * l.s).ceil();
    ui_top.extend(outline(shift_r(l.tab_rect(active_tab)), tab_t, [1.0, 1.0, 0.28, 1.0]));
    if let Some(ht) = hover_tab && ht != active_tab {
        ui_top.extend(outline(shift_r(l.tab_rect(ht)), tab_t, [1.0, 1.0, 1.0, 0.75]));
    }
    // Crisp outer frame when shown as a centered fullscreen overlay
    if backdrop.is_some() {
        ui_top.extend(outline([ox - 2.0, oy - 2.0, l.w + 4.0, l.h + 4.0], 2.0, [0.82, 0.52, 1.0, 0.9]));
    }
    // Subtle scrollbar on the right edge
    if l.max_scroll > 0.0 {
        let track_h = view_h - 12.0;
        let thumb_h = (track_h * (view_h / l.content_h)).max(36.0);
        let thumb_y = oy + l.header_h + 6.0 + (track_h - thumb_h) * (scroll / l.max_scroll);
        ui_top.push(Inst { a: [ox + l.w - 10.0, oy + l.header_h + 6.0, 6.0, track_h], b: [0.0; 4], c: [1.0, 1.0, 1.0, 0.14] });
        ui_top.push(Inst { a: [ox + l.w - 10.0, thumb_y, 6.0, thumb_h], b: [0.0; 4], c: [1.0, 1.0, 0.35, 0.85] });
    }
    Frame {
        unit: 32.0,
        ui_only: backdrop.is_none(),
        ui,
        icon_area: [l.ox, 0.0, 20.0 * l.cell, l.content_h],
        icon_key: 300,
        icon_quad: Some(Inst {
            a: [ox + l.ox, oy + l.header_h, 20.0 * l.cell, view_h],
            b: [0.0, scroll / l.content_h, 1.0, view_h / l.content_h],
            c: [1.0, 0.0, 0.0, 0.0],
        }),
        icons,
        ui_top,
        ..Default::default()
    }
}

struct App {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    gpu: Gpu,
    fonts: text::Fonts,
    /// Cached CPU-rasterized title launcher texture `(w, h, image)` so returning via Esc is instant.
    title_panel: Option<(u32, u32, Image)>,
    /// Cached in-game menu/dock textures per tab so switching tools/tabs never re-rasterizes fonts.
    menu_panels: [Option<Image>; game::TABS],
    menu_cell: f32,
    /// Instant fullscreen 80-tool picker overlay opened by pressing Esc in-game (zero window resize!).
    picker_open: bool,
    /// Cached clean desktop screenshot so `R` / `Backspace` instantly resets all destruction!
    desktop_shot: Option<Image>,
    /// Freeze-frame photo mode toggled with `Space` in-game.
    paused: bool,
    /// Global audio mute toggled with `M` in-game.
    muted: bool,
    audio: Option<audio::Audio>,
    /// None while the title window is showing.
    game: Option<Game>,
    start: Instant,
    last: Instant,
    focused: bool,
    /// Mouse position on the title window.
    pointer: [f32; 2],
    title_scroll: f32,
    title_tab: usize,
    panel_tab: usize,
    /// The system cursor is showing, and not the tool in hand.
    cursor: bool,
    frames: u32,
    /// Seconds spent drawing without a pause, for the statistics.
    busy: f32,
    mods: ModifiersState,
    /// Center window on next Resized event after exiting fullscreen.
    center_on_resize: bool,
    /// Something outside the simulation asks for a frame.
    stale: bool,
}

impl App {
    fn new(el: &ActiveEventLoop) -> Result<Self, String> {
        // Load system fonts & rasterize stamp atlas in parallel while the window and wgpu initialize!
        let font_job = std::thread::spawn(|| -> Result<(text::Fonts, Image), String> {
            let fonts = text::Fonts::load()?;
            let stamps = fonts.stamps();
            Ok((fonts, stamps))
        });
        let logo = text::logo();
        let attrs = Window::default_attributes()
            .with_title("Desktop Destroyer")
            .with_inner_size(LogicalSize::new(920.0, 700.0))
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
        let instance = gpu::instance();
        let surface = instance.create_surface(window.clone()).map_err(|e| e.to_string())?;
        let (fonts, stamps) = font_job.join().map_err(|_| "font thread panicked".to_string())??;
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
            &stamps,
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
        let intro_img = fonts.intro(config.width, config.height);
        gpu.set_panel(&intro_img);
        let title_panel = Some((config.width, config.height, intro_img));
        gpu.set_desktop(&Image { w: 1, h: 1, px: vec![0; 4] });
        let audio = audio::Audio::new().map_err(|e| eprintln!("sound disabled: {e}")).ok();
        let now = Instant::now();
        Ok(Self { window, surface, config, gpu, fonts, title_panel, menu_panels: [None, None, None, None], menu_cell: 0.0, picker_open: false, desktop_shot: None, paused: false, muted: false, audio, game: None, start: now, last: now, focused: true, pointer: [-1.0; 2], title_scroll: 0.0, title_tab: 0, panel_tab: 0, cursor: true, frames: 0, busy: 0.0, mods: ModifiersState::empty(), center_on_resize: false, stale: true })
    }

    fn picker_size(&self) -> (u32, u32) {
        if self.picker_open
            && let Some((pw, ph, _)) = &self.title_panel
        {
            return (*pw, *ph);
        }
        (self.config.width, self.config.height)
    }

    fn picker_offset(&self) -> [f32; 2] {
        if !self.picker_open {
            return [0.0, 0.0];
        }
        let (pw, ph) = self.picker_size();
        [
            ((self.config.width as f32 - pw as f32) * 0.5).round().max(0.0),
            ((self.config.height as f32 - ph as f32) * 0.5).round().max(0.0),
        ]
    }

    fn picker_pointer(&self) -> [f32; 2] {
        let [ox, oy] = self.picker_offset();
        [self.pointer[0] - ox, self.pointer[1] - oy]
    }

    fn title_hover(&self) -> Option<(usize, [f32; 4])> {
        let (w, h) = self.picker_size();
        text::TitleLayout::new(w, h).hit_tool(self.picker_pointer(), self.title_scroll)
    }

    fn title_hover_tab(&self) -> Option<usize> {
        let (w, h) = self.picker_size();
        text::TitleLayout::new(w, h).hit_tab(self.picker_pointer())
    }

    fn sync_title_tab_from_scroll(&mut self) {
        let (w, h) = self.picker_size();
        let l = text::TitleLayout::new(w, h);
        let idx = ((self.title_scroll + l.sec_h * 0.35) / l.sec_h).floor().clamp(0.0, (game::TABS - 1) as f32) as usize;
        self.title_tab = idx;
    }

    fn set_title_tab(&mut self, tab: usize) {
        self.title_tab = tab;
        let (w, h) = self.picker_size();
        let l = text::TitleLayout::new(w, h);
        self.title_scroll = l.section_scroll(tab);
        self.stale = true;
    }

    fn apply_game_panel(&mut self, cell: f32, tab: usize) {
        if (self.menu_cell - cell).abs() > 0.5 {
            self.menu_cell = cell;
            self.menu_panels = [None, None, None, None];
        }
        if self.menu_panels[tab].is_none() {
            self.menu_panels[tab] = Some(self.fonts.menu(cell, tab));
        }
        if let Some(img) = &self.menu_panels[tab] {
            self.gpu.set_panel(img);
        }
        self.panel_tab = tab;
    }

    fn sync_game_panel(&mut self) {
        if let Some(g) = &self.game
            && g.tab != self.panel_tab
        {
            let (cell, tab) = (g.cell, g.tab);
            self.apply_game_panel(cell, tab);
            self.stale = true;
        }
    }

    /// Hide the title, photograph the screen, then cover it.
    fn begin(&mut self, tool: usize) -> Result<(), String> {
        let m = self.window.current_monitor().or_else(|| self.window.primary_monitor()).ok_or("no monitor found")?;
        self.window.set_visible(false);
        std::thread::sleep(Duration::from_millis(350)); // let the closing animation finish
        let (p, s) = (m.position(), m.size());
        let shot = capture::monitor(p.x, p.y, s.width, s.height)?;
        let tab = game::tab_of(tool);
        self.apply_game_panel(Game::cell_size(shot.w, shot.h), tab);
        self.gpu.set_desktop(&shot);
        let mut game = Game::new(&shot, self.start.elapsed().as_micros() as u32);
        self.desktop_shot = Some(shot);
        game.input.mouse = [s.width as f32 / 2.0, s.height as f32 / 2.0];
        game.select(tool);
        self.window.set_fullscreen(Some(Fullscreen::Borderless(Some(m))));
        self.window.set_visible(true);
        self.window.focus_window();
        self.game = Some(game);
        self.picker_open = false;
        self.show_cursor();
        self.stale = true;
        self.last = Instant::now();
        self.start = self.last;
        self.frames = 0;
        self.busy = 0.0;
        Ok(())
    }

    fn set_title_panel(&mut self, w: u32, h: u32) {
        let reuse = matches!(&self.title_panel, Some((pw, ph, _)) if *pw == w && *ph == h);
        if !reuse {
            let img = self.fonts.intro(w, h);
            self.title_panel = Some((w, h, img));
        }
        if let Some((_, _, img)) = &self.title_panel {
            self.gpu.set_panel(img);
        }
    }

    /// Instantly open the 80-tool scrollable picker overlay in-place (zero window resize / DWM flicker / desktop loss!).
    fn open_picker(&mut self) {
        if let Some(g) = &mut self.game {
            g.input.left = false;
            g.menu_open = false;
            g.sim.cancel_hold();
            self.title_tab = g.tab;
            self.pointer = g.input.mouse;
        }
        if let Some(a) = &self.audio {
            a.update(&[], &Default::default());
        }
        self.picker_open = true;
        let (pw, ph) = self.picker_size();
        let l = text::TitleLayout::new(pw, ph);
        self.title_scroll = l.section_scroll(self.title_tab);
        if let Some((_, _, img)) = &self.title_panel {
            self.gpu.set_panel(img);
        }
        self.show_cursor();
        self.stale = true;
    }

    fn pick_from_overlay(&mut self, tool: usize) {
        self.picker_open = false;
        if let Some(g) = &mut self.game {
            g.select(tool);
            let (cell, tab) = (g.cell, g.tab);
            self.apply_game_panel(cell, tab);
            self.stale = true;
        }
        self.show_cursor();
    }

    /// Instantly wipe all damage, props, and termites and restore the pristine desktop (`R` / `Backspace`).
    fn reset_desktop(&mut self) {
        let Some(shot) = &self.desktop_shot else { return };
        let (tool, mouse, dock_on) = match &self.game {
            Some(g) => (g.sim.tool, g.input.mouse, g.dock_on),
            None => return,
        };
        self.gpu.set_desktop(shot);
        let mut game = Game::new(shot, self.start.elapsed().as_micros() as u32);
        game.input.mouse = mouse;
        game.dock_on = dock_on;
        game.dock_peek = 0.0;
        game.select(tool);
        let (cell, tab) = (game.cell, game.tab);
        self.game = Some(game);
        self.apply_game_panel(cell, tab);
        self.paused = false;
        self.stale = true;
    }

    /// Save a clean full-resolution PNG screenshot of the wrecked desktop to `screenshots/` (`S` / `F12`).
    fn save_screenshot(&mut self) {
        let Some(g) = &mut self.game else { return };
        let size = (self.config.width, self.config.height);
        let mut frame = g.frame(0.0);
        frame.ui.clear();
        frame.ui_top.clear();
        frame.icons.clear();
        frame.icon_quad = None;
        let img = self.gpu.render_image(size, &frame);
        let dir = Path::new("screenshots");
        let _ = std::fs::create_dir_all(dir);
        let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
        let path = dir.join(format!("wreck-{ms}.png"));
        if let Err(e) = demo::save_png(&path, &img) {
            eprintln!("screenshot failed: {e}");
        } else if !self.muted
            && let Some(a) = &self.audio
        {
            a.update(&[(synth::Sfx::Snip, 0.9, 0.0)], &Default::default());
        }
        self.stale = true;
    }

    fn set_menu(&mut self, open: bool) {
        if let Some(g) = &mut self.game {
            g.menu_open = open;
            if open {
                g.input.left = false;
                g.sim.cancel_hold();
            }
            self.stale = true;
        }
        self.show_cursor();
    }
    /// The system cursor points at the menu, picker overlay, and toolbar; elsewhere the tool replaces it.
    fn show_cursor(&mut self) {
        let on = self.picker_open || self.game.as_ref().is_none_or(|g| g.menu_open || g.over_dock());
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
        self.sync_game_panel();
        self.show_cursor();
    }

    /// An untouched game asks for no frame at all.
    fn wants_frame(&self) -> bool {
        self.stale || self.gpu.incomplete || (!self.picker_open && self.game.as_ref().is_some_and(Game::dirty))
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
        let frame = if self.picker_open {
            let psize = self.picker_size();
            let off = self.picker_offset();
            title_frame_at(psize, off, Some(size), self.title_scroll, self.title_tab, self.title_hover(), self.title_hover_tab())
        } else if let Some(g) = &mut self.game {
            if self.paused {
                if let Some(a) = &self.audio {
                    a.update(&[], &Default::default());
                }
                g.frame(0.0)
            } else {
                // small steps keep fast strokes smooth on slow machines
                let n = (dt / 0.02).ceil().max(1.0);
                let mut loops = [(0.0, 0.0); synth::Loop::COUNT];
                for _ in 0..n as usize {
                    g.step(dt / n);
                    loops = g.sim.loops;
                }
                if !self.focused || self.muted {
                    loops = Default::default();
                }
                if let Some(a) = &self.audio {
                    if self.muted {
                        a.update(&[], &Default::default());
                    } else {
                        a.update(&g.sim.sfx, &loops);
                    }
                }
                g.sim.sfx.clear();
                g.frame(dt)
            }
        } else {
            title_frame(size, self.title_scroll, self.title_tab, self.title_hover(), self.title_hover_tab())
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
                    if self.center_on_resize {
                        self.center_on_resize = false;
                        if let Some(m) = self.window.current_monitor().or_else(|| self.window.primary_monitor()) {
                            let (ms, mp, o) = (m.size(), m.position(), self.window.outer_size());
                            self.window.set_outer_position(winit::dpi::PhysicalPosition::new(
                                mp.x + (ms.width.saturating_sub(o.width) / 2) as i32,
                                mp.y + (ms.height.saturating_sub(o.height) / 2) as i32,
                            ));
                        }
                    }
                    let l = text::TitleLayout::new(s.width, s.height);
                    self.title_scroll = self.title_scroll.clamp(0.0, l.max_scroll);
                    self.set_title_panel(s.width, s.height);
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
                    if self.game.is_some() && !self.picker_open {
                        self.open_picker();
                        return Ok(true);
                    }
                    return Ok(false);
                }
                if code == KeyCode::KeyP && !self.picker_open {
                    if let Some(g) = &mut self.game {
                        g.sim.pack_a_punch(g.input.mouse);
                        self.stale = true;
                        return Ok(true);
                    }
                }
                if matches!(code, KeyCode::KeyR | KeyCode::Backspace) && !self.picker_open && self.game.is_some() {
                    self.reset_desktop();
                    return Ok(true);
                }
                if matches!(code, KeyCode::KeyS | KeyCode::F12) && !self.picker_open && self.game.is_some() {
                    self.save_screenshot();
                    return Ok(true);
                }
                if code == KeyCode::Space && !self.picker_open && self.game.is_some() {
                    self.paused = !self.paused;
                    self.stale = true;
                    return Ok(true);
                }
                if code == KeyCode::KeyM && !self.picker_open && self.game.is_some() {
                    self.muted = !self.muted;
                    if self.muted
                        && let Some(a) = &self.audio
                    {
                        a.update(&[], &Default::default());
                    }
                    self.stale = true;
                    return Ok(true);
                }
                if let Some(tab) = tab_key(code) {
                    if self.game.is_some() && !self.picker_open {
                        if let Some(g) = &mut self.game {
                            g.tab = tab;
                            g.dock_peek = g.dock_peek.max(2.2);
                        }
                        self.sync_game_panel();
                    } else {
                        self.set_title_tab(tab);
                    }
                    return Ok(true);
                }
                if self.game.is_none() || self.picker_open {
                    let (pw, ph) = self.picker_size();
                    let l = text::TitleLayout::new(pw, ph);
                    match code {
                        KeyCode::ArrowDown | KeyCode::PageDown => {
                            let step = if code == KeyCode::PageDown { 320.0 } else { 90.0 };
                            self.title_scroll = (self.title_scroll + step).clamp(0.0, l.max_scroll);
                            self.sync_title_tab_from_scroll();
                            self.stale = true;
                        }
                        KeyCode::ArrowUp | KeyCode::PageUp => {
                            let step = if code == KeyCode::PageUp { 320.0 } else { 90.0 };
                            self.title_scroll = (self.title_scroll - step).clamp(0.0, l.max_scroll);
                            self.sync_title_tab_from_scroll();
                            self.stale = true;
                        }
                        KeyCode::ArrowRight => {
                            self.set_title_tab((self.title_tab + 1) % game::TABS);
                        }
                        KeyCode::ArrowLeft => {
                            self.set_title_tab((self.title_tab + game::TABS - 1) % game::TABS);
                        }
                        KeyCode::Enter | KeyCode::Space => {
                            let tool = self.title_hover().map_or(game::TAB_TOOLS[self.title_tab][0], |(t, _)| t);
                            if self.picker_open { self.pick_from_overlay(tool); } else { self.begin(tool)?; }
                        }
                        _ if tool_key(code).is_some() => {
                            let t = tool_key(code).unwrap();
                            let shift = if self.mods.shift_key() { 10 } else { 0 };
                            let list = game::TAB_TOOLS[self.title_tab];
                            let tool = list[(t + shift).min(list.len() - 1)];
                            if self.picker_open { self.pick_from_overlay(tool); } else { self.begin(tool)?; }
                        }
                        _ => {}
                    }
                } else if let (KeyCode::Tab, Some(g)) = (code, &mut self.game) {
                    g.dock_on = !g.dock_on;
                    if g.dock_on {
                        g.dock_peek = g.dock_peek.max(2.5);
                    }
                    self.stale = true;
                } else if let (KeyCode::ArrowRight, Some(g)) = (code, &self.game) {
                    self.choose(game::next_tool(g.sim.tool, true));
                } else if let (KeyCode::ArrowLeft, Some(g)) = (code, &self.game) {
                    self.choose(game::next_tool(g.sim.tool, false));
                } else if let (KeyCode::ArrowDown, Some(g)) = (code, &mut self.game) {
                    g.tab = (g.tab + 1) % game::TABS;
                    g.dock_peek = g.dock_peek.max(2.2);
                    self.sync_game_panel();
                } else if let (KeyCode::ArrowUp, Some(g)) = (code, &mut self.game) {
                    g.tab = (g.tab + game::TABS - 1) % game::TABS;
                    g.dock_peek = g.dock_peek.max(2.2);
                    self.sync_game_panel();
                } else if let (Some(t), Some(g)) = (tool_key(code), &self.game) {
                    let shift = if self.mods.shift_key() { 10 } else { 0 };
                    let list = game::TAB_TOOLS[g.tab];
                    self.choose(list[(t + shift).min(list.len() - 1)]);
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let up = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 / 32.0,
                };
                if up != 0.0 {
                    if self.game.is_some() && !self.picker_open {
                        if let Some(g) = &self.game {
                            let next = game::next_tool(g.sim.tool, up < 0.0);
                            if !g.menu_open {
                                self.choose(next);
                            }
                        }
                    } else {
                        let (pw, ph) = self.picker_size();
                        let l = text::TitleLayout::new(pw, ph);
                        self.title_scroll = (self.title_scroll - up * 75.0).clamp(0.0, l.max_scroll);
                        self.sync_title_tab_from_scroll();
                        self.stale = true;
                    }
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                if self.game.is_some() && !self.picker_open {
                    if let Some(g) = &mut self.game {
                        g.input.mouse = [position.x as f32, position.y as f32];
                    }
                } else {
                    let before = (self.title_hover(), self.title_hover_tab());
                    self.pointer = [position.x as f32, position.y as f32];
                    if let Some(g) = &mut self.game {
                        g.input.mouse = self.pointer;
                    }
                    self.stale |= before != (self.title_hover(), self.title_hover_tab());
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let down = state == ElementState::Pressed;
                if self.game.is_none() || self.picker_open {
                    if down && matches!(button, MouseButton::Left | MouseButton::Right) {
                        let (pw, ph) = self.picker_size();
                        let l = text::TitleLayout::new(pw, ph);
                        if let Some(tab) = l.hit_tab(self.picker_pointer()) {
                            self.set_title_tab(tab);
                        } else if let Some((tool, _)) = self.title_hover() {
                            if self.picker_open { self.pick_from_overlay(tool); } else { self.begin(tool)?; }
                        } else if self.picker_open {
                            // Clicking the dimmed backdrop (left or right) returns smoothly to the game
                            let [px, py] = self.picker_pointer();
                            let outside = px < 0.0 || py < 0.0 || px > pw as f32 || py > ph as f32;
                            if outside || matches!(button, MouseButton::Right) {
                                if let Some(g) = &self.game {
                                    let t = g.sim.tool;
                                    self.pick_from_overlay(t);
                                }
                            }
                        }
                    }
                    return Ok(true);
                }
                match (&mut self.game, button) {
                    (Some(g), MouseButton::Left) => {
                        if down && let Some(tab) = g.hovered_tab() {
                            g.tab = tab;
                            g.input.left = false;
                            self.sync_game_panel();
                            return Ok(true);
                        }
                        // Pick before marking left=true, because holding left hides the auto-hide toolbar
                        let pick = g.hovered().filter(|_| down);
                        if let Some(t) = pick {
                            g.input.left = false;
                            self.choose(t);
                            return Ok(true);
                        }
                        if down && g.over_dock() {
                            g.input.left = false;
                            return Ok(true);
                        }
                        g.input.left = down;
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

fn tab_key(c: KeyCode) -> Option<usize> {
    use KeyCode::*;
    [F1, F2, F3, F4].iter().position(|k| *k == c)
}

/// Physical keys, so the digit row works on AZERTY without Shift (1..9, 0 -> slots 0..9).
fn tool_key(c: KeyCode) -> Option<usize> {
    use KeyCode::*;
    const ROWS: [[KeyCode; 10]; 2] = [
        [Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9, Digit0],
        [Numpad1, Numpad2, Numpad3, Numpad4, Numpad5, Numpad6, Numpad7, Numpad8, Numpad9, Numpad0],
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
        ["--gallery", dir] => Some(demo::gallery(Path::new(dir))),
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
