//! Headless tools: `--demo DIR` plays every tool on a synthetic desktop, `--wav DIR` writes the sounds.

use crate::game::Game;
use crate::gpu::{Gpu, Image};
use crate::rng::Rng;
use crate::sim::*;
use crate::synth::{Bank, RATE};
use crate::text::Fonts;
use std::{fs, path::Path, time::Instant};

const DT: f32 = 1.0 / 60.0;

pub const NAMES: [&str; TOOLS] = [
    "hammer", "chainsaw", "machine-gun", "flame-thrower", "color-thrower", "phaser", "stamp", "termites", "washing",
    "anvil", "cream-pie", "black-hole", "bomb-duck", "cat-paw", "magnet", "coffee", "plunger", "bowling",
    "axe", "frying-pan", "boxing-glove", "fly-swatter", "piano", "meteorite", "egg", "snowball",
    "katana", "drill", "scissors", "magnifier", "spray-paint", "paint-roller", "rainbow-pen", "ketchup",
    "acid", "slime-bucket", "freeze-ray", "eraser", "vacuum", "bowling-pin", "lipstick", "shotgun",
    "nail-gun", "lightning-wand", "firework", "dynamite", "red-button", "chicken", "bsod-usb", "steamroller",
    "ray-gun", "thundergun", "monkey-bomb", "portal-gun", "gravity-gun", "tool-gun", "crowbar", "lightsaber",
    "diamond-pickaxe", "gauntlet", "zombie", "pikachu", "green-shell", "boomerang", "arm-cannon", "kirby",
    "sackboy", "blades-of-chaos", "keyblade", "tnt-crate", "energy-sword", "needler", "creeper", "bfg-9000",
    "c4-bomb", "holy-grenade", "super-sheep", "sonic", "pac-man", "tetromino", "tortoise", "snail",
];

pub fn save_png(path: &Path, img: &Image) -> Result<(), String> {
    let f = fs::File::create(path).map_err(|e| e.to_string())?;
    let mut e = png::Encoder::new(std::io::BufWriter::new(f), img.w, img.h);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    e.write_header().and_then(|mut w| w.write_image_data(&img.px)).map_err(|e| e.to_string())
}

fn load_png(path: &Path) -> Result<Image, String> {
    let f = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut dec = png::Decoder::new(std::io::BufReader::new(f));
    dec.set_transformations(png::Transformations::ALPHA | png::Transformations::EXPAND);
    let mut reader = dec.read_info().map_err(|e| e.to_string())?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    let px = match info.color_type {
        png::ColorType::Rgba => buf[..info.buffer_size()].to_vec(),
        png::ColorType::Rgb => buf[..info.buffer_size()].chunks_exact(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
        _ => return Err(format!("unsupported PNG color type: {:?}", info.color_type)),
    };
    Ok(Image { w: info.width, h: info.height, px })
}

/// A made-up desktop, so that no real screen content ends up in the pictures.
fn desktop(w: u32, h: u32) -> Image {
    let mut img = Image { w, h, px: Vec::with_capacity((w * h * 4) as usize) };
    for y in 0..h {
        for x in 0..w {
            let (fx, fy) = (x as f32 / w as f32, y as f32 / h as f32);
            let hill = 0.68 + 0.07 * (fx * 5.0 + 0.6).sin() + 0.03 * (fx * 11.0).sin();
            let c = if fy < hill {
                let k = fy / hill;
                [70.0 + 120.0 * k, 135.0 + 80.0 * k, 225.0 + 15.0 * k]
            } else {
                let k = (fy - hill) / (1.0 - hill);
                [95.0 - 45.0 * k, 175.0 - 60.0 * k, 60.0 - 25.0 * k]
            };
            img.px.extend(c.map(|v| v as u8));
            img.px.push(255);
        }
    }
    let mut r = Rng::new(5);
    let s = h as f32 / 1080.0;
    let mut rect = |x: f32, y: f32, w: f32, h: f32, c| img.rect((x * s) as i32, (y * s) as i32, (w * s) as i32, (h * s) as i32, c);
    for (x, y, w, h, bar, page) in [
        (170.0, 90.0, 900.0, 640.0, [32, 90, 190], [247, 247, 240]),
        (900.0, 330.0, 830.0, 560.0, [60, 60, 70], [28, 30, 38]),
    ] {
        rect(x - 3.0, y - 3.0, w + 6.0, h + 6.0, bar);
        rect(x, y + 34.0, w, h - 34.0, page);
        for (i, c) in [[230, 70, 60], [240, 190, 60], [70, 190, 90]].iter().enumerate() {
            rect(x + w - 30.0 - 28.0 * i as f32, y + 8.0, 18.0, 18.0, *c);
        }
        let mut ly = y + 64.0;
        while ly < y + h - 24.0 {
            let mut lx = x + 28.0 + if page[0] < 100 { 26.0 * r.below(4) as f32 } else { 0.0 };
            let end = x + w - r.range(40.0, 420.0);
            while lx < end {
                let ww = r.range(18.0, 90.0);
                let ink = if page[0] < 100 { [[120, 190, 240], [230, 150, 90], [160, 210, 130], [200, 200, 210]][r.below(4)] } else { [70, 72, 80] };
                rect(lx, ly, ww, 10.0, ink);
                lx += ww + 10.0;
            }
            ly += 25.0;
        }
    }
    for i in 0..6 {
        let c = [[240, 200, 80], [90, 170, 240], [230, 100, 90], [120, 200, 120], [200, 200, 210], [180, 120, 220]][i];
        rect(44.0, 60.0 + 120.0 * i as f32, 62.0, 62.0, c);
        rect(36.0, 130.0 + 120.0 * i as f32, 78.0, 9.0, [245, 245, 245]);
    }
    rect(0.0, 1036.0, 4000.0, 44.0, [28, 72, 170]);
    rect(0.0, 1036.0, 130.0, 44.0, [60, 150, 60]);
    img
}

struct Stage {
    gpu: Gpu,
    game: Game,
    size: (u32, u32),
}

impl Stage {
    fn run(&mut self, secs: f32, left: bool, path: impl Fn(f32) -> [f32; 2]) {
        let n = (secs / DT).ceil() as usize;
        for i in 0..n {
            let p = path(i as f32 / n as f32);
            self.game.input = Input { mouse: [p[0] * self.size.0 as f32, p[1] * self.size.1 as f32], left };
            self.game.step(DT);
            if i + 1 < n {
                let mut f = self.game.frame(DT);
                f.tools.clear();
                f.held = None;
                self.gpu.render_blind(self.size, &f);
            }
        }
    }
    fn click(&mut self, at: [f32; 2]) {
        self.run(DT, false, |_| at);
        self.run(0.12, true, |_| at);
    }
    fn shot(&mut self) -> Image {
        let f = self.game.frame(DT);
        self.gpu.render_image(self.size, &f)
    }
}

/// `only` limits the run to some tools (or `mayhem`, the final scene); empty means everything.
pub fn run(dir: &Path, only: &[&str]) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let size = (1920, 1080);
    let fonts = Fonts::load()?;
    let instance = crate::gpu::instance();
    let mut gpu = Gpu::new(&instance, None, |_| wgpu::TextureFormat::Rgba8Unorm, &fonts.stamps(), Some(4), true)?;
    println!("GPU: {}", gpu.adapter_name);

    let title = (950, 750);
    gpu.set_panel(&fonts.intro(title.0, title.1));
    gpu.set_desktop(&Image { w: 1, h: 1, px: vec![0; 4] });
    save_png(&dir.join("title.png"), &gpu.render_image(title, &crate::title_frame(title, 0.0, 0, None, None)))?;

    let img = if let Ok(p) = std::env::var("DESKTOP_DESTROYER_BG") {
        load_png(Path::new(&p))?
    } else {
        desktop(size.0, size.1)
    };
    let size = (img.w, img.h);
    gpu.set_panel(&fonts.menu(Game::cell_size(size.0, size.1), 0));
    gpu.set_desktop(&img);
    let mut s = Stage { gpu, game: Game::new(&img, 11), size };
    save_png(&dir.join("clean.png"), &{
        let mut f = s.game.frame(DT);
        f.held = None;
        s.gpu.render_image(size, &f)
    })?;

    for (tool, name) in NAMES.iter().enumerate().filter(|(_, n)| only.is_empty() || only.contains(n)) {
        s.gpu.set_desktop(&img);
        s.game = Game::new(&img, 11 + tool as u32);
        s.game.dock_on = false;
        if tool == WASH {
            s.game.select(FLAME);
            s.run(DT, false, |_| [0.3, 0.4]);
            s.run(1.6, true, |t| [0.25 + 0.4 * t, 0.42]);
            s.game.select(HAMMER);
            for i in 0..5 {
                s.click([0.3 + 0.08 * i as f32, 0.6]);
            }
            s.run(3.0, false, |_| [0.5, 0.5]);
        }
        s.game.select(tool);
        match tool {
            HAMMER => {
                for p in [[0.25, 0.3], [0.42, 0.55], [0.68, 0.5], [0.5, 0.33]] {
                    s.click(p);
                    s.run(0.1, false, |_| p);
                }
                s.click([0.5, 0.6]);
            }
            CHAINSAW => {
                s.run(DT, false, |_| [0.2, 0.3]);
                s.run(1.4, true, |t| [0.2 + 0.38 * t, 0.42 + 0.13 * (t * 9.0).sin()]);
            }
            MACHINE_GUN => {
                s.run(DT, false, |_| [0.2, 0.3]);
                s.run(2.0, true, |t| [0.2 + 0.35 * t, 0.35 + 0.12 * (t * 7.0).sin()]);
            }
            FLAME => {
                s.run(DT, false, |_| [0.2, 0.3]);
                s.run(2.6, true, |t| [0.22 + 0.26 * t, 0.36 + 0.1 * (t * 6.0).sin()]);
            }
            COLOR => {
                s.run(DT, false, |_| [0.2, 0.3]);
                s.run(4.8, true, |t| [0.25 + 0.3 * t, 0.42 + 0.18 * (t * 12.0).sin()]);
            }
            PHASER => {
                for i in 0..6 {
                    let p = [0.25 + 0.055 * i as f32, 0.35 + 0.06 * (i % 3) as f32];
                    s.click(p);
                    s.run(if i == 5 { 0.05 } else { 0.4 }, false, |_| p);
                }
            }
            STAMP => {
                for i in 0..14 {
                    s.click([0.17 + 0.105 * (i % 7) as f32, 0.34 + 0.24 * (i / 7) as f32]);
                }
                s.run(0.5, false, |_| [0.86, 0.6]);
            }
            TERMITE => {
                for i in 0..14 {
                    s.click([0.3 + 0.03 * i as f32, 0.4 + 0.03 * (i % 5) as f32]);
                }
                s.run(6.0, false, |_| [0.62, 0.62]);
                s.game.select(HAMMER);
                for t in s.game.sim.termite_positions().into_iter().take(3) {
                    s.click([t[0] / size.0 as f32, t[1] / size.1 as f32]);
                }
                s.game.select(TERMITE);
                s.run(0.6, false, |_| [0.62, 0.62]);
            }
            ANVIL => {
                s.click([0.3, 0.4]);
                s.run(1.2, false, |_| [0.6, 0.55]);
                s.click([0.62, 0.55]);
                s.run(0.12, false, |_| [0.62, 0.55]);
            }
            PIE => {
                for p in [[0.25, 0.35], [0.4, 0.55], [0.7, 0.5]] {
                    s.click(p);
                    s.run(0.85, false, |_| p);
                }
                s.run(0.3, false, |_| [0.52, 0.35]);
            }
            BLACK_HOLE => {
                s.run(DT, false, |_| [0.25, 0.4]);
                s.run(1.2, true, |_| [0.25, 0.4]);
                s.run(1.0, false, |_| [0.55, 0.5]);
                s.run(1.8, true, |_| [0.55, 0.5]);
            }
            DUCK => {
                s.click([0.28, 0.4]);
                s.run(1.7, false, |_| [0.5, 0.5]);
                s.click([0.62, 0.45]);
                s.run(0.9, false, |_| [0.62, 0.45]);
                s.click([0.42, 0.6]);
                s.run(0.62, false, |_| [0.8, 0.3]);
            }
            PAW => {
                for p in [[0.25, 0.3], [0.35, 0.5], [0.62, 0.5]] {
                    s.click(p);
                    s.run(0.6, false, |_| p);
                }
                s.click([0.5, 0.45]);
            }
            MAGNET => {
                s.run(DT, false, |_| [0.25, 0.4]);
                s.run(2.0, true, |t| [0.25 + 0.3 * t, 0.42 + 0.1 * (t * 6.0).sin()]);
            }
            COFFEE => {
                s.run(DT, false, |_| [0.3, 0.3]);
                s.run(3.6, true, |t| [0.25 + 0.3 * t, 0.36]);
            }
            PLUNGER => {
                for p in [[0.25, 0.35], [0.42, 0.55], [0.7, 0.5]] {
                    s.click(p);
                    s.run(0.35, false, |_| p);
                }
                s.click([0.55, 0.35]);
            }
            BOWLING => {
                s.run(DT, false, |_| [0.2, 0.3]);
                s.run(0.1, false, |t| [0.2 + 0.15 * t, 0.3 + 0.1 * t]);
                s.run(0.1, true, |t| [0.36 + 0.1 * t, 0.41 + 0.05 * t]);
                s.run(2.3, false, |_| [0.75, 0.35]);
            }
            _ => {
                s.run(DT, false, |_| [0.3, 0.35]);
                s.run(1.2, true, |t| [0.28 + 0.2 * t, 0.42 + 0.1 * (t * 10.0).sin()]);
            }
        }
        save_png(&dir.join(format!("{}-{name}.png", tool + 1)), &s.shot())?;
        println!("{name}");
    }

    if !only.is_empty() && !only.contains(&"mayhem") {
        return Ok(());
    }
    // Full multi-tool mayhem showcase across the whole desktop!
    s.gpu.set_desktop(&img);
    s.game = Game::new(&img, 77);
    s.game.dock_on = false;
    s.game.dock_peek = 0.0;
    // 1. Glossy paint splats on top-left Explorer window
    s.game.select(COLOR);
    s.run(DT, false, |_| [0.14, 0.16]);
    s.run(1.8, true, |t| [0.14 + 0.30 * t, 0.16 + 0.07 * (t * 9.0).sin()]);
    // 2. Freeze ray frost patch on top-right sky
    s.game.select(FREEZE_RAY);
    s.run(DT, false, |_| [0.76, 0.14]);
    s.run(1.0, true, |t| [0.76 + 0.14 * t, 0.14 + 0.08 * (t * 6.0).sin()]);
    // 3. Chainsaw slicing through the Explorer window
    s.game.select(CHAINSAW);
    s.run(DT, false, |_| [0.15, 0.42]);
    s.run(1.1, true, |t| [0.15 + 0.28 * t, 0.44 + 0.06 * (t * 8.0).sin()]);
    // 4. Hammer shattered glass craters
    s.game.select(HAMMER);
    for p in [[0.24, 0.28], [0.46, 0.22], [0.64, 0.20], [0.58, 0.56], [0.80, 0.50]] {
        s.click(p);
    }
    // 5. Machine gun bullet holes across the PowerShell Terminal
    s.game.select(MACHINE_GUN);
    s.run(DT, false, |_| [0.52, 0.64]);
    s.run(1.3, true, |t| [0.52 + 0.34 * t, 0.64 + 0.07 * (t * 10.0).sin()]);
    // 6. Lightsaber molten cyan slash across the Terminal
    s.game.select(LIGHTSABER);
    s.run(DT, false, |_| [0.55, 0.38]);
    s.run(0.65, true, |t| [0.55 + 0.22 * t, 0.38 + 0.26 * t]);
    // 7. Linked Blue & Orange Portals
    s.game.select(PORTAL_GUN);
    s.click([0.10, 0.68]);
    s.click([0.90, 0.32]);
    // 8. Termites chewing tunnels
    s.game.select(TERMITE);
    for i in 0..8 {
        s.click([0.32 + 0.025 * i as f32, 0.72 + 0.02 * (i % 3) as f32]);
    }
    // 9. Tortoise + dandelions & Snail with slime trail on bottom-left
    s.game.select(TORTOISE);
    s.click([0.18, 0.80]);
    s.game.select(SNAIL);
    s.click([0.30, 0.84]);
    // 10. Sackboy + Pikachu + Ray Gun plasma burns
    s.game.select(SACKBOY);
    s.click([0.84, 0.76]);
    s.game.select(RAY_GUN);
    for p in [[0.72, 0.42], [0.78, 0.46]] {
        s.click(p);
    }
    // 11. Blazing Flamethrower fire across the center-left
    s.game.select(FLAME);
    s.run(DT, false, |_| [0.28, 0.34]);
    s.run(1.8, true, |t| [0.28 + 0.34 * t, 0.34 + 0.07 * (t * 7.0).sin()]);
    // Let creatures & fire come alive for a brief moment
    s.run(1.2, false, |_| [0.64, 0.42]);
    save_png(&dir.join("mayhem.png"), &s.shot())?;
    s.run(1.0, false, |_| [0.62, 0.62]);
    s.run(DT, false, |_| [0.633, 0.95]);
    save_png(&dir.join("toolbar.png"), &s.shot())?;
    s.game.menu_open = true;
    s.run(DT, false, |_| [0.42, 0.46]);
    save_png(&dir.join("menu.png"), &s.shot())?;

    Ok(())
}

/// Average cost of a frame with each tool in full action, without vertical sync.
pub fn bench(only: &[&str]) -> Result<(), String> {
    let size = (1920, 1080);
    let fonts = Fonts::load()?;
    let instance = crate::gpu::instance();
    let mut gpu = Gpu::new(&instance, None, |_| wgpu::TextureFormat::Rgba8Unorm, &fonts.stamps(), None, true)?;
    println!("{} at {}x{}", gpu.adapter_name, size.0, size.1);
    let img = if let Ok(p) = std::env::var("DESKTOP_DESTROYER_BG") {
        load_png(Path::new(&p))?
    } else {
        desktop(size.0, size.1)
    };
    let size = (img.w, img.h);
    for (tool, name) in NAMES.iter().enumerate().filter(|(_, n)| only.is_empty() || only.contains(n)) {
        let compile = gpu.compile(tool);
        gpu.set_desktop(&img);
        let mut g = Game::new(&img, 5);
        g.select(tool);
        let (mut cpu, mut total) = (vec![], vec![]);
        for i in 0..240 {
            let t = i as f32 / 240.0;
            g.input = Input { mouse: [500.0 + 700.0 * t, 450.0 + 150.0 * (t * 12.0).sin()], left: i % 60 != 0 };
            let start = Instant::now();
            g.step(1.0 / 120.0);
            let f = g.frame(1.0 / 120.0);
            cpu.push(start.elapsed().as_secs_f32() * 1000.0);
            gpu.render_blind(size, &f);
            total.push(start.elapsed().as_secs_f32() * 1000.0);
        }
        // skip the warm-up; the median ignores hiccups from other programs
        let stat = |v: &[f32], q: f32| {
            let mut v = v[60..].to_vec();
            v.sort_by(f32::total_cmp);
            v[(v.len() as f32 * q) as usize]
        };
        let (m, p90) = (stat(&total, 0.5), stat(&total, 0.9));
        println!("{name:18} median {m:5.2} ms = {:4.0} fps   90% under {p90:5.2} ms   simulation {:.3} ms   shader {compile:.2} s", 1000.0 / m, stat(&cpu, 0.5));
    }
    Ok(())
}

/// Render one tool alone on a transparent background; used to draw the logo.
pub fn sprite(name: &str, path: &Path) -> Result<(), String> {
    const S: u32 = 1024;
    let tool = NAMES.iter().position(|n| *n == name).ok_or("unknown tool")?;
    let fonts = Fonts::load()?;
    let mut gpu = Gpu::new(&crate::gpu::instance(), None, |_| wgpu::TextureFormat::Rgba8Unorm, &fonts.stamps(), Some(4), true)?;
    gpu.set_desktop(&Image { w: 1, h: 1, px: vec![0; 4] });
    let k = 116.0;
    let r = TOOL_RECT[tool];
    let at = [512.0 - (r[0] + r[2]) / 2.0 * k, 512.0 + (r[1] + r[3]) / 2.0 * k];
    let [black, white] = [0.0, 1.0].map(|v| {
        let f = crate::gpu::Frame {
            unit: 32.0,
            ui_only: true,
            ui: vec![crate::gpu::Inst { a: [0.0, 0.0, S as f32, S as f32], b: [0.0; 4], c: [v, v, v, 1.0] }],
            tools: vec![(tool, crate::gpu::Inst { a: [at[0], at[1], k, 1.0], b: [1.0, 0.0, 0.0, 0.0], c: r })],
            ..Default::default()
        };
        gpu.render_image((S, S), &f)
    });
    // what a white background adds is what the tool does not cover
    let mut out = black;
    for (p, w) in out.px.as_chunks_mut::<4>().0.iter_mut().zip(white.px.as_chunks::<4>().0) {
        let a = 255 - w[1].saturating_sub(p[1]) as u32;
        for c in &mut p[..3] {
            *c = (*c as u32 * 255 / a.max(1)).min(255) as u8;
        }
        p[3] = a as u8;
    }
    save_png(path, &out)
}

/// Render all 79 3D tool models grouped into 4 crisp category sheets (`tab1.png`..`tab4.png`).
pub fn gallery(dir: &Path) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let cell = 64.0f32;
    let size = ((20.0 * cell) as u32, (12.0 * cell) as u32);
    let [pw, ph] = Game::panel_size(cell);
    let fonts = Fonts::load()?;
    let mut gpu = Gpu::new(&crate::gpu::instance(), None, |_| wgpu::TextureFormat::Rgba8Unorm, &fonts.stamps(), Some(4), true)?;
    gpu.set_desktop(&Image { w: 1, h: 1, px: vec![0; 4] });
    let board = crate::game::Board { at: [0.0, 0.0], cell };
    for tab in 0..crate::game::TABS {
        gpu.set_panel(&fonts.menu(cell, tab));
        let tools: Vec<_> = (0..crate::game::TAB_TOOLS[tab].len())
            .map(|slot| (crate::game::TAB_TOOLS[tab][slot], board.icon(tab, slot, 0.0)))
            .collect();
        let f = crate::gpu::Frame {
            unit: 32.0,
            ui_only: true,
            ui: vec![crate::gpu::Inst {
                a: [0.0, 0.0, 20.0 * cell, 12.0 * cell],
                b: [0.0, 0.0, 20.0 * cell / pw, 12.0 * cell / ph],
                c: [0.0; 4],
            }],
            tools,
            ..Default::default()
        };
        save_png(&dir.join(format!("tab{}.png", tab + 1)), &gpu.render_image(size, &f))?;
    }
    Ok(())
}

pub fn wav(dir: &Path) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let b = Bank::build();
    let write = |name: String, v: &[f32]| {
        let n = v.len() as u32 * 2;
        let mut o = Vec::with_capacity(44 + n as usize);
        o.extend(b"RIFF");
        o.extend((36 + n).to_le_bytes());
        o.extend(b"WAVEfmt ");
        o.extend(16u32.to_le_bytes());
        o.extend(1u16.to_le_bytes());
        o.extend(1u16.to_le_bytes());
        o.extend((RATE as u32).to_le_bytes());
        o.extend((RATE as u32 * 2).to_le_bytes());
        o.extend(2u16.to_le_bytes());
        o.extend(16u16.to_le_bytes());
        o.extend(b"data");
        o.extend(n.to_le_bytes());
        o.extend(v.iter().flat_map(|x| ((x * 32767.0) as i16).to_le_bytes()));
        fs::write(dir.join(name), o).map_err(|e| e.to_string())
    };
    const ONE: [&str; 19] = ["gun-tail", "flame-begin", "flame-end", "paint-shot", "paint-splat", "phaser", "stamp", "termite-drop", "termite-squish",
        "anvil", "pie", "squeak", "boom", "meow", "scratch", "zap", "plunger-stick", "plunger-pop", "collapse",
    ];
    for (i, v) in b.sfx.iter().enumerate() {
        let name = match i {
            0..8 => format!("smash-{}.wav", i + 1),
            8..17 => format!("shell-{}.wav", i - 7),
            _ => format!("{}.wav", ONE[i - 17]),
        };
        write(name, v)?;
    }
    for (n, v) in ["saw-idle", "saw-cutting", "machine-gun", "flame", "fire", "termites", "washing", "black-hole", "magnet", "pouring", "rolling"].iter().zip(&b.loops) {
        write(format!("loop-{n}.wav"), &v.repeat(2))?;
    }
    Ok(())
}
