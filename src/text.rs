//! CPU-drawn pictures: title window, tool menu and stamp motifs. Fonts come from the system.

use crate::gpu::Image;
use fontdue::{Font, FontSettings};

pub struct Fonts {
    sans: Font,
    serif: Font,
}

fn load(names: &[&str]) -> Result<Font, String> {
    let dir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    names
        .iter()
        .find_map(|n| std::fs::read(format!("{dir}\\Fonts\\{n}")).ok())
        .ok_or_else(|| format!("none of these system fonts were found: {names:?}"))
        .and_then(|b| Font::from_bytes(b, FontSettings::default()).map_err(String::from))
}

const NAVY: [u8; 3] = [40, 0, 84];
const WHITE: [u8; 3] = [255, 255, 255];
const YELLOW: [u8; 3] = [255, 255, 60];

pub const TOOL_NAMES: [&str; 18] = [
    "1: Hammer",
    "2: Chain-saw",
    "3: Machine gun",
    "4: Flame-thrower",
    "5: Color-thrower",
    "6: Phaser",
    "7: Stamp",
    "8: Termites",
    "9: Washing",
    "S1: Anvil",
    "S2: Cream pie",
    "S3: Black hole",
    "S4: Bomb duck",
    "S5: Cat paw",
    "S6: Magnet",
    "S7: Coffee",
    "S8: Plunger",
    "S9: Bowling",
];

impl Image {
    fn filled(w: u32, h: u32, c: [u8; 4]) -> Self {
        Self { w, h, px: c.repeat((w * h) as usize) }
    }
    fn blend(&mut self, x: i32, y: i32, c: [u8; 3], a: f32) {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 {
            return;
        }
        let i = (y as usize * self.w as usize + x as usize) * 4;
        for (p, c) in self.px[i..i + 3].iter_mut().zip(c) {
            *p = (*p as f32 * (1.0 - a) + c as f32 * a).round() as u8;
        }
    }
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: [u8; 3]) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.blend(xx, yy, c, 1.0);
            }
        }
    }
}

fn width(f: &Font, s: &str, px: f32) -> f32 {
    s.chars().map(|c| f.metrics(c, px).advance_width).sum()
}
#[allow(clippy::too_many_arguments)]
/// Draw text; `anchor` 0 = left, 0.5 = centred. `y` is the baseline.
fn text(img: &mut Image, f: &Font, s: &str, px: f32, x: f32, y: f32, anchor: f32, c: [u8; 3]) {
    let mut x = x - width(f, s, px) * anchor;
    for ch in s.chars() {
        let (m, bmp) = f.rasterize(ch, px);
        for (i, a) in bmp.iter().enumerate() {
            let gx = x as i32 + m.xmin + (i % m.width) as i32;
            let gy = y as i32 - m.ymin - m.height as i32 + (i / m.width) as i32;
            img.blend(gx, gy, c, *a as f32 / 255.0);
        }
        x += m.advance_width;
    }
}

impl Fonts {
    pub fn load() -> Result<Self, String> {
        Ok(Self {
            sans: load(&["arialbd.ttf", "segoeuib.ttf", "tahomabd.ttf"])?,
            serif: load(&["timesbi.ttf", "georgiaz.ttf", "arialbi.ttf"])?,
        })
    }

    /// Title window, laid out on a 500 x 400 grid.
    pub fn intro(&self, w: u32, h: u32) -> Image {
        let mut img = Image::filled(w, h, [NAVY[0], NAVY[1], NAVY[2], 255]);
        let s = (w as f32 / 500.0).min(h as f32 / 400.0);
        let (ox, oy) = ((w as f32 - 500.0 * s) / 2.0, (h as f32 - 400.0 * s) / 2.0);
        let mut t = |f: &Font, txt: &str, px: f32, x: f32, y: f32, a: f32, c| text(&mut img, f, txt, px * s, ox + x * s, oy + y * s, a, c);
        t(&self.serif, "Desktop Destroyer", 50.0, 250.0, 58.0, 0.5, YELLOW);
        t(&self.serif, "A ray-traced tribute, written in Rust", 21.0, 250.0, 92.0, 0.5, [90, 235, 110]);
        t(&self.serif, "After Desktop Games (2000)", 21.0, 250.0, 126.0, 0.5, [255, 90, 235]);
        t(&self.serif, "by Ing. Miroslav Němeček, Gemtree Software", 21.0, 250.0, 152.0, 0.5, [255, 150, 60]);
        for (i, (k, v)) in [
            ("1 to 9 (F1 to F9) ...", "classic tools"),
            ("Shift + 1 to 9 ...", "silly tools"),
            ("left mouse button ...", "action"),
            ("right mouse button ...", "menu"),
            ("Esc ...", "quit"),
        ]
        .iter()
        .enumerate()
        {
            let y = 206.0 + 26.0 * i as f32;
            t(&self.sans, k, 17.0, 262.0, y, 1.0, WHITE);
            t(&self.sans, v, 17.0, 270.0, y, 0.0, WHITE);
        }
        t(&self.serif, "Press any key to start...", 24.0, 250.0, 366.0, 0.5, [190, 190, 255]);
        img
    }

    /// Tool menu: 24 x 10 cells of `u` pixels, icons are drawn on top by the GPU.
    pub fn menu(&self, u: f32) -> Image {
        let (w, h) = ((24.0 * u) as u32, (10.0 * u) as u32);
        let mut img = Image::filled(w, h, [NAVY[0], NAVY[1], NAVY[2], 255]);
        for (i, n) in TOOL_NAMES.iter().enumerate() {
            let (cx, cy) = ((i % 9 % 3 + i / 9 * 3) as f32 * 4.0 + 2.0, (i % 9 / 3) as f32 * 3.0 + 2.78);
            text(&mut img, &self.sans, n, u * 0.44, cx * u, cy * u, 0.5, WHITE);
        }
        img.rect(0, (9.0 * u) as i32, w as i32, (u * 0.05).ceil() as i32, WHITE);
        img.rect((11.98 * u) as i32, 0, (u * 0.05).ceil() as i32, (9.0 * u) as i32, [120, 80, 170]);
        for (s, x) in [("right button = back", 4.0), ("Shift + 1 to 9 = silly tools", 12.0), ("Esc = quit", 20.0)] {
            text(&mut img, &self.sans, s, u * 0.44, x * u, 9.66 * u, 0.5, YELLOW);
        }
        img
    }

    /// Ten 256-pixel stamp motifs side by side, white ink on black.
    pub fn stamps(&self) -> Image {
        const S: i32 = 256;
        let mut img = Image::filled(2560, 256, [0, 0, 0, 255]);
        let mut shape = |cell: i32, f: &dyn Fn(f32, f32) -> bool| {
            for y in 0..S * 3 {
                for x in 0..S * 3 {
                    let q = |v: i32| (v as f32 + 0.5) / (S * 3) as f32 * 2.0 - 1.0;
                    if f(q(x), q(y)) {
                        // 3x3 supersampling accumulated in the alpha-free channels
                        let i = ((y / 3) * 2560 + cell * S + x / 3) as usize * 4;
                        for k in 0..3 {
                            img.px[i + k] = img.px[i + k].saturating_add(29);
                        }
                    }
                }
            }
        };
        let frame = |x: f32, y: f32, hw: f32, hh: f32, t: f32| {
            let inside = |a: f32, b: f32| x.abs() < a && y.abs() < b;
            inside(hw, hh) && !inside(hw - t, hh - t)
        };
        let ring = |x: f32, y: f32, r: f32, t: f32| (x.hypot(y) - r).abs() < t;
        for c in [0, 1, 2] {
            shape(c, &|x, y| frame(x, y, 0.94, 0.42, 0.06) || frame(x, y, 0.84, 0.32, 0.025));
        }
        shape(3, &|x, y| ring(x, y, 0.88, 0.05) || ring(x, y, 0.76, 0.02));
        shape(4, &|x, y| ring(x, y, 0.88, 0.05) || (y.abs() - 0.30).abs() < 0.025 && x.hypot(y) < 0.86);
        // smiley
        shape(5, &|x, y| {
            ring(x, y, 0.84, 0.06)
                || ((x.abs() - 0.30) / 0.10).hypot((y + 0.25) / 0.17) < 1.0
                || (ring(x, y, 0.52, 0.055) && y > 0.12)
        });
        // skull
        shape(6, &|x, y| {
            let head = (x / 0.68).hypot((y + 0.18) / 0.62) < 1.0 || (x.abs() < 0.38 && y > 0.2 && y < 0.72);
            let eyes = ((x.abs() - 0.28) / 0.19).hypot((y + 0.10) / 0.20) < 1.0;
            let nose = y > 0.12 && y < 0.30 && x.abs() < (y - 0.10) * 0.6;
            let teeth = y > 0.48 && (x.abs() < 0.025 || (x.abs() - 0.19).abs() < 0.025);
            head && !eyes && !nose && !teeth
        });
        // paw
        shape(7, &|x, y| {
            let pad = (x / 0.44).hypot((y - 0.34) / 0.36) < 1.0;
            let toe = |cx: f32, cy: f32| ((x - cx) / 0.17).hypot((y - cy) / 0.24) < 1.0;
            pad || toe(-0.62, -0.02) || toe(-0.24, -0.40) || toe(0.24, -0.40) || toe(0.62, -0.02)
        });
        // bomb
        shape(8, &|x, y| {
            let body = (x + 0.05).hypot(y - 0.2) < 0.58 && (x + 0.25).hypot(y - 0.02) >= 0.12;
            let neck = (x - 0.33 + y + 0.27).abs() < 0.16 && (x - 0.33 - y - 0.27).abs() < 0.2;
            let fuse = ((x - 0.62).hypot(y + 0.40) - 0.20).abs() < 0.035 && y < -0.36;
            let (a, r) = ((y + 0.42).atan2(x - 0.82), (x - 0.82).hypot(y + 0.42));
            body || neck || fuse || r < 0.10 + 0.07 * (a * 6.0).cos()
        });
        shape(9, &|x, y| frame(x, y, 0.94, 0.62, 0.05));
        let mut line = |cell: i32, s: &str, y: f32, max: f32| {
            let px = (max * S as f32 / width(&self.sans, s, 100.0) * 100.0).min(92.0);
            let cy = (y + 1.0) * 128.0 + px * 0.36;
            text(&mut img, &self.sans, s, px, cell as f32 * 256.0 + 128.0, cy, 0.5, WHITE);
        };
        line(0, "DESTROYED", 0.0, 0.76);
        line(1, "APPROVED", 0.0, 0.76);
        line(2, "REJECTED", 0.0, 0.76);
        line(3, "BUG", -0.12, 0.42);
        line(3, "INSIDE", 0.36, 0.40);
        line(4, "ERROR", -0.55, 0.36);
        line(4, "404", 0.0, 0.50);
        line(4, "OOPS", 0.55, 0.34);
        line(9, "FORMAT C:", -0.28, 0.80);
        line(9, "IN PROGRESS", 0.28, 0.80);
        img
    }
}
