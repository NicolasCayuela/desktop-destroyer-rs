//! CPU-drawn pictures: title window, tool menu and stamp motifs. Fonts come from the system.

use crate::game::{Board, Game, PER_TAB, TABS, TAB_NAMES, TAB_TOOLS};
use crate::gpu::Image;
use crate::sim::TOOLS;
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

/// The program's logo, 256 pixels wide.
pub fn logo() -> Image {
    let mut r = png::Decoder::new(&include_bytes!("../assets/logo.png")[..]).read_info().expect("built-in picture");
    let mut px = vec![0; r.output_buffer_size()];
    let i = r.next_frame(&mut px).expect("built-in picture");
    assert_eq!(i.color_type, png::ColorType::Rgba, "the logo needs an alpha channel");
    Image { w: i.width, h: i.height, px }
}

/// Layout of the scrollable all-80-tools title screen.
#[derive(Clone, Copy)]
pub struct TitleLayout {
    pub w: f32,
    pub h: f32,
    pub s: f32,
    pub ox: f32,
    pub cell: f32,
    pub header_h: f32,
    pub sec_h: f32,
    pub content_h: f32,
    pub max_scroll: f32,
}

impl TitleLayout {
    pub fn new(w: u32, h: u32) -> Self {
        let (wf, hf) = (w as f32, h as f32);
        let s = (wf / 920.0).min(hf / 700.0).max(0.5);
        let cell = ((wf - 44.0) / 20.0).floor().max(16.0);
        let ox = ((wf - 20.0 * cell) / 2.0).round();
        let header_h = (154.0 * s).round();
        let sec_h = (11.35 * cell).round();
        let content_h = (TABS as f32 * sec_h + 0.6 * cell).ceil();
        let max_scroll = (content_h - (hf - header_h)).max(0.0);
        Self { w: wf, h: hf, s, ox, cell, header_h, sec_h, content_h, max_scroll }
    }
    /// Sub-tab jump pill rectangle in the fixed top header.
    pub fn tab_rect(&self, tab: usize) -> [f32; 4] {
        let tw = 5.0 * self.cell;
        let th = (32.0 * self.s).round();
        [self.ox + tab as f32 * tw + 2.0, self.header_h - th - 6.0, tw - 4.0, th]
    }
    pub fn hit_tab(&self, mouse: [f32; 2]) -> Option<usize> {
        (0..TABS).find(|&t| {
            let [x, y, w, h] = self.tab_rect(t);
            mouse[0] >= x && mouse[0] < x + w && mouse[1] >= y && mouse[1] < y + h
        })
    }
    pub fn section_scroll(&self, tab: usize) -> f32 {
        (tab as f32 * self.sec_h).min(self.max_scroll)
    }
    /// Slot rectangle in scrollable content coordinates (y = 0 at top of content).
    pub fn slot_in_content(&self, tab: usize, slot: usize) -> [f32; 4] {
        let c = self.cell;
        let x = self.ox + (slot % 5) as f32 * 4.0 * c;
        let y = tab as f32 * self.sec_h + 1.05 * c + (slot / 5) as f32 * 2.5 * c;
        [x, y, 4.0 * c, 2.5 * c]
    }
    /// Returns `(tool_id, screen_rect)` if the pointer is over a visible tool slot.
    pub fn hit_tool(&self, mouse: [f32; 2], scroll: f32) -> Option<(usize, [f32; 4])> {
        if mouse[1] < self.header_h || mouse[1] > self.h {
            return None;
        }
        let cy = mouse[1] - self.header_h + scroll;
        for tab in 0..TABS {
            for slot in 0..TAB_TOOLS[tab].len() {
                let [x, y, w, h] = self.slot_in_content(tab, slot);
                if mouse[0] >= x && mouse[0] < x + w && cy >= y && cy < y + h {
                    return Some((TAB_TOOLS[tab][slot], [x, y - scroll + self.header_h, w, h]));
                }
            }
        }
        None
    }
}

const NAVY: [u8; 3] = [40, 0, 84];
const WHITE: [u8; 3] = [255, 255, 255];
const YELLOW: [u8; 3] = [255, 255, 60];

pub const TOOL_NAMES: [&str; TOOLS] = [
    "Hammer", "Chain-saw", "Machine gun", "Flame-thrower", "Color-thrower", "Phaser", "Stamp", "Termites", "Washing",
    "Anvil", "Cream pie", "Black hole", "Bomb duck", "Cat paw", "Magnet", "Coffee", "Plunger", "Bowling",
    "Axe", "Frying pan", "Boxing glove", "Fly swatter", "Piano", "Meteorite", "Egg", "Snowball",
    "Katana", "Drill", "Scissors", "Magnifier", "Spray paint", "Paint roller", "Rainbow pen", "Ketchup",
    "Acid", "Slime bucket", "Freeze ray", "Eraser", "Vacuum", "Bowling pin", "Lipstick", "Shotgun",
    "Nail gun", "Lightning wand", "Firework", "Dynamite", "Big red button", "Chicken", "BSOD USB", "Steamroller",
    "Ray Gun", "Thundergun", "Monkey Bomb", "Portal Gun", "Gravity Gun", "Tool Gun", "Crowbar", "Lightsaber",
    "Diamond Pickaxe", "Gauntlet", "Zombie", "Pikachu", "Green Shell", "Boomerang", "Arm Cannon", "Kirby",
    "Sackboy", "Blades of Chaos", "Keyblade", "TNT Crate", "Energy Sword", "Needler", "Creeper", "BFG 9000",
    "C4 Bomb", "Holy Grenade", "Super Sheep", "Sonic", "Pac-Man", "Tetromino", "Tortoise", "Snail",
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
    /// Draw a picture `size` pixels wide, averaging its pixels.
    fn paste(&mut self, img: &Image, x: f32, y: f32, size: f32) {
        let k = img.w as f32 / size;
        for oy in 0..size as u32 {
            for ox in 0..size as u32 {
                let (mut sum, mut n) = ([0.0f32; 4], 0.0);
                for sy in (oy as f32 * k) as u32..(((oy + 1) as f32 * k).ceil() as u32).min(img.h) {
                    for sx in (ox as f32 * k) as u32..(((ox + 1) as f32 * k).ceil() as u32).min(img.w) {
                        let p = &img.px[((sy * img.w + sx) * 4) as usize..][..4];
                        let a = p[3] as f32;
                        for (s, v) in sum.iter_mut().zip([p[0] as f32 * a, p[1] as f32 * a, p[2] as f32 * a, a]) {
                            *s += v;
                        }
                        n += 1.0;
                    }
                }
                if sum[3] > 0.0 {
                    let c = [0, 1, 2].map(|i| (sum[i] / sum[3]) as u8);
                    self.blend(x as i32 + ox as i32, y as i32 + oy as i32, c, sum[3] / n / 255.0);
                }
            }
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

    /// Tab bar and tool names of one tab on a `Board`.
    fn names(&self, img: &mut Image, b: Board, tab: usize) {
        let c = b.cell;
        for t in 0..TABS {
            let [tx, ty, tw, th] = b.tab_rect(t);
            let bg = if t == tab { [92, 24, 165] } else { [34, 4, 72] };
            img.rect(tx as i32, ty as i32, tw as i32, th as i32, bg);
            let col = if t == tab { YELLOW } else { [190, 175, 220] };
            text(img, &self.sans, TAB_NAMES[t], c * 0.42, tx + tw * 0.5, ty + th * 0.68, 0.5, col);
        }
        img.rect(b.at[0] as i32, (b.at[1] + c) as i32, (20.0 * c) as i32, (c * 0.05).ceil() as i32, [150, 110, 210]);
        for s in 0..TAB_TOOLS[tab].len() {
            let tool = TAB_TOOLS[tab][s];
            let [x, y, ..] = b.slot(s);
            text(img, &self.sans, TOOL_NAMES[tool], c * 0.40, x + 2.0 * c, y + 2.30 * c, 0.5, WHITE);
        }
    }

    /// Title window texture: fixed header on top + all 4 sections (79 tools) stacked below for scrolling.
    pub fn intro(&self, w: u32, h: u32) -> Image {
        let l = TitleLayout::new(w, h);
        let total_h = (l.header_h + l.content_h).ceil() as u32;
        let mut img = Image::filled(w, total_h, [NAVY[0], NAVY[1], NAVY[2], 255]);
        let s = l.s;
        // Fixed top header (0..header_h)
        img.rect(0, 0, w as i32, l.header_h as i32, [30, 0, 66]);
        img.paste(&logo(), l.ox + 8.0 * s, 10.0 * s, 94.0 * s);
        let cx = l.w * 0.5 + 32.0 * s;
        text(&mut img, &self.serif, "Desktop Destroyer", 46.0 * s, cx, 50.0 * s, 0.5, YELLOW);
        text(&mut img, &self.serif, "80 ray-marched 3D tools — scroll or click a category", 17.5 * s, cx, 78.0 * s, 0.5, [90, 235, 110]);
        text(&mut img, &self.sans, "Click = play   |   Wheel = scroll   |   Esc = return here", 13.5 * s, cx, 102.0 * s, 0.5, [210, 200, 240]);
        let pill_colors = [[82, 26, 150], [110, 32, 130], [130, 38, 60], [32, 78, 155]];
        for t in 0..TABS {
            let [tx, ty, tw, th] = l.tab_rect(t);
            img.rect(tx as i32, ty as i32, tw as i32, th as i32, pill_colors[t]);
            text(&mut img, &self.sans, TAB_NAMES[t], 14.5 * s, tx + tw * 0.5, ty + th * 0.68, 0.5, YELLOW);
        }
        img.rect(0, (l.header_h - 2.0) as i32, w as i32, 2, [150, 110, 215]);
        // Scrollable content (header_h .. total_h): all 4 sections stacked vertically
        let c = l.cell;
        for tab in 0..TABS {
            let sy = l.header_h + tab as f32 * l.sec_h;
            img.rect(l.ox as i32, (sy + 0.12 * c) as i32, (20.0 * c) as i32, (0.85 * c) as i32, pill_colors[tab]);
            text(&mut img, &self.sans, TAB_NAMES[tab], c * 0.46, l.ox + 0.45 * c, sy + 0.72 * c, 0.0, YELLOW);
            img.rect(l.ox as i32, (sy + 1.02 * c) as i32, (20.0 * c) as i32, (10.0 * c) as i32, [50, 8, 98]);
            for slot in 0..TAB_TOOLS[tab].len() {
                let tool = TAB_TOOLS[tab][slot];
                let [x, y, sw, sh] = l.slot_in_content(tab, slot);
                // Crisp clickable card background for each tool
                img.rect((x + 3.0) as i32, (l.header_h + y + 3.0) as i32, (sw - 6.0) as i32, (sh - 6.0) as i32, [64, 14, 120]);
                text(&mut img, &self.sans, TOOL_NAMES[tool], c * 0.38, x + 2.0 * c, l.header_h + y + 2.28 * c, 0.5, WHITE);
            }
        }
        img
    }

    /// Tool menu, 20 x 12 cells of `u` pixels, and the toolbar below it. Icons are drawn on top by the GPU.
    pub fn menu(&self, u: f32, tab: usize) -> Image {
        let [w, h] = Game::panel_size(u);
        let mut img = Image::filled(w as u32, h as u32, [NAVY[0], NAVY[1], NAVY[2], 255]);
        self.names(&mut img, Board { at: [0.0; 2], cell: u }, tab);
        img.rect(0, (11.0 * u) as i32, (20.0 * u) as i32, (u * 0.05).ceil() as i32, WHITE);
        for (s, x) in [("right = back", 2.6), ("F1-F4 = tabs", 7.6), ("Tab = toolbar", 12.6), ("Esc = title", 17.4)] {
            text(&mut img, &self.sans, s, u * 0.40, x * u, 11.65 * u, 0.5, YELLOW);
        }
        let ([cw, ch], top) = (Game::dock_cell(u), 12.0 * u);
        // the toolbar lets the desktop shine through
        let row = w as usize * 4;
        img.px[top as usize * row..].as_chunks_mut::<4>().0.iter_mut().for_each(|p| p[3] = 205);
        // Left '<' and Right '>' paging arrows on the toolbar + continuous numbering (1..20, 21..40, 41..60, 61..79)
        img.rect(0, top as i32, cw as i32, ch as i32, [76, 20, 145]);
        text(&mut img, &self.sans, "<", u * 0.65, cw * 0.5, top + ch * 0.68, 0.5, YELLOW);
        let right_x = (PER_TAB + 1) as f32 * cw;
        img.rect(right_x as i32, top as i32, cw as i32, ch as i32, [76, 20, 145]);
        text(&mut img, &self.sans, ">", u * 0.65, right_x + cw * 0.5, top + ch * 0.68, 0.5, YELLOW);
        let base = tab * PER_TAB;
        for s in 0..TAB_TOOLS[tab].len() {
            let lbl = format!("{}", base + s + 1);
            text(&mut img, &self.sans, &lbl, u * 0.30, (s as f32 + 1.5) * cw, top + ch - u * 0.1, 0.5, WHITE);
        }
        // Top notification banner strip at y = top + ch (width 15.5 * u, height u)
        let notif_y = (top + ch) as usize;
        let notif_w = (15.5 * u).min(w) as i32;
        img.rect(0, notif_y as i32, notif_w, u as i32, [28, 8, 62]);
        img.rect(0, notif_y as i32, notif_w, 2, [255, 230, 60]);
        img.rect(0, (notif_y as f32 + u - 2.0) as i32, notif_w, 2, [255, 230, 60]);
        img.px[notif_y * row..].as_chunks_mut::<4>().0.iter_mut().for_each(|p| p[3] = 230);
        text(
            &mut img,
            &self.sans,
            "Esc = tools  |  R = reset  |  Space = pause  |  S = screenshot",
            u * 0.40,
            notif_w as f32 * 0.5,
            notif_y as f32 + u * 0.68,
            0.5,
            YELLOW,
        );
        // Transparent Strike & Spare celebration banners below the notification strip (4.0 * u tall)
        let banner_y = (notif_y as f32 + u) as usize;
        img.px[banner_y * row..].fill(0);
        let bw = (18.0 * u).min(w);
        let cx = bw * 0.5;
        let outlined = |img: &mut Image, font: &Font, label: &str, sz: f32, x: f32, y: f32, fill: [u8; 3], rim: [u8; 3]| {
            let r = (sz * 0.065).max(2.0);
            for (dx, dy) in [(-r, 0.0), (r, 0.0), (0.0, -r), (0.0, r), (-r * 0.7, -r * 0.7), (r * 0.7, -r * 0.7), (-r * 0.7, r * 0.7), (r * 0.7, r * 0.7)] {
                text(img, font, label, sz, x + dx, y + dy, 0.5, rim);
            }
            text(img, font, label, sz, x, y, 0.5, fill);
        };
        // Strip 0: Wii-Sports-style "Strike" banner (white speed stripes + gold-outlined cyan bold text)
        let sy = banner_y as f32;
        let stripe = |img: &mut Image, x0: f32, y0: f32, sw: f32, sh: f32, col: [u8; 3], a: u8| {
            let (ix0, iy0, ix1, iy1) = (x0.max(0.0) as i32, y0.max(0.0) as i32, (x0 + sw).min(w) as i32, (y0 + sh).min(h) as i32);
            for py in iy0..iy1 {
                for px in ix0..ix1 {
                    let i = (py as usize * img.w as usize + px as usize) * 4;
                    img.px[i..i + 4].copy_from_slice(&[col[0], col[1], col[2], a]);
                }
            }
        };
        stripe(&mut img, bw * 0.02, sy + u * 0.36, bw * 0.90, u * 0.24, WHITE, 235);
        stripe(&mut img, bw * 0.08, sy + u * 0.84, bw * 0.88, u * 0.28, WHITE, 242);
        stripe(&mut img, bw * 0.05, sy + u * 1.36, bw * 0.84, u * 0.24, WHITE, 235);
        // Golden bowling-ball burst accents flanking "Strike"
        stripe(&mut img, cx - u * 4.4, sy + u * 0.52, u * 1.0, u * 0.96, [235, 180, 28], 250);
        stripe(&mut img, cx + u * 3.4, sy + u * 0.52, u * 1.0, u * 0.96, [235, 180, 28], 250);
        outlined(&mut img, &self.sans, "Strike!", u * 1.48, cx, sy + u * 1.48, [105, 240, 255], [225, 168, 18]);
        // Strip 1: Wii-Sports-style "Spare" banner (sky-blue bold text with crisp white 3D outline)
        let py = sy + 2.0 * u;
        outlined(&mut img, &self.sans, "Spare!", u * 1.48, cx, py + u * 1.48, [48, 168, 255], WHITE);
        // Strip 2 (y = sy + 4.0*u, size 5.4*u x 4.0*u): Call of Duty Zombies Pack-a-Punch Machine!
        let pap_y = sy + 4.0 * u;
        let pap_w = (5.4 * u).min(w);
        let pcx = pap_w * 0.5;
        // Main dark cast-iron/brass cabinet body
        stripe(&mut img, pap_w * 0.06, pap_y + u * 0.55, pap_w * 0.88, u * 3.30, [42, 34, 48], 245);
        // Brass side trim pillars
        stripe(&mut img, pap_w * 0.06, pap_y + u * 0.55, pap_w * 0.09, u * 3.30, [168, 128, 42], 250);
        stripe(&mut img, pap_w * 0.85, pap_y + u * 0.55, pap_w * 0.09, u * 3.30, [168, 128, 42], 250);
        // Top arched neon marquee header ("PACK-A-PUNCH")
        stripe(&mut img, pap_w * 0.04, pap_y + u * 0.08, pap_w * 0.92, u * 0.86, [24, 16, 42], 252);
        stripe(&mut img, pap_w * 0.04, pap_y + u * 0.08, pap_w * 0.92, u * 0.10, [240, 192, 48], 255);
        stripe(&mut img, pap_w * 0.04, pap_y + u * 0.86, pap_w * 0.92, u * 0.08, [60, 210, 255], 255);
        outlined(&mut img, &self.sans, "PACK-A-PUNCH", u * 0.52, pcx, pap_y + u * 0.72, [255, 224, 72], [35, 16, 65]);
        // Glowing feed slot where you slide the gun!
        stripe(&mut img, pap_w * 0.19, pap_y + u * 1.25, pap_w * 0.62, u * 1.45, [12, 10, 20], 255);
        stripe(&mut img, pap_w * 0.19, pap_y + u * 1.25, pap_w * 0.62, u * 0.10, [65, 225, 255], 255);
        stripe(&mut img, pap_w * 0.19, pap_y + u * 2.62, pap_w * 0.62, u * 0.10, [255, 120, 40], 255);
        // Glowing inner furnace rollers
        stripe(&mut img, pap_w * 0.24, pap_y + u * 1.60, pap_w * 0.52, u * 0.22, [255, 95, 24], 235);
        stripe(&mut img, pap_w * 0.24, pap_y + u * 2.15, pap_w * 0.52, u * 0.22, [55, 195, 255], 235);
        text(&mut img, &self.sans, "SLIDE GUN HERE", u * 0.34, pcx, pap_y + u * 2.08, 0.5, WHITE);
        // Bottom brass control panel & "5000" / "P" badge
        stripe(&mut img, pap_w * 0.18, pap_y + u * 2.95, pap_w * 0.64, u * 0.70, [78, 56, 30], 250);
        text(&mut img, &self.sans, "5000 PTS  |  [P]", u * 0.32, pcx, pap_y + u * 3.42, 0.5, YELLOW);
        img
    }

    /// Ten 256-pixel stamp motifs + a 512x256 authentic Segoe UI BSOD texture (cells 10..12), white ink on black.
    pub fn stamps(&self) -> Image {
        const S: i32 = 256;
        const W: i32 = 3072; // 12 cells * 256
        let mut img = Image::filled(W as u32, 256, [0, 0, 0, 255]);
        let mut shape = |cell: i32, f: &dyn Fn(f32, f32) -> bool| {
            for y in 0..S * 3 {
                for x in 0..S * 3 {
                    let q = |v: i32| (v as f32 + 0.5) / (S * 3) as f32 * 2.0 - 1.0;
                    if f(q(x), q(y)) {
                        // 3x3 supersampling accumulated in the alpha-free channels
                        let i = ((y / 3) * W + cell * S + x / 3) as usize * 4;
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
        // Cells 10..12 (512x256): authentic Windows 10/11 Blue Screen of Death with real Segoe UI text & QR code!
        let bx = 10.0 * S as f32;
        text(&mut img, &self.sans, ":(", 68.0, bx + 42.0, 82.0, 0.0, WHITE);
        text(&mut img, &self.sans, "Your PC ran into a problem and needs to restart. We're", 15.5, bx + 44.0, 114.0, 0.0, WHITE);
        text(&mut img, &self.sans, "just collecting some error info, and then we'll restart for you.", 15.5, bx + 44.0, 134.0, 0.0, WHITE);
        text(&mut img, &self.sans, "100% complete", 15.5, bx + 44.0, 160.0, 0.0, WHITE);
        // Crisp 15x15 QR code on bottom-left (white border + 3 corner finder patterns + data modules)
        let (qx0, qy0, cell_px) = (10 * S + 44, 174, 4);
        img.rect(qx0 - 4, qy0 - 4, 15 * cell_px + 8, 15 * cell_px + 8, WHITE);
        let mut qr_seed = 0x5A3Cu32;
        for gy in 0..15 {
            for gx in 0..15 {
                let finder = |ox: i32, oy: i32| {
                    let (dx, dy) = (gx - ox, gy - oy);
                    if dx >= 0 && dx < 5 && dy >= 0 && dy < 5 {
                        Some(dx == 0 || dx == 4 || dy == 0 || dy == 4 || (dx == 2 && dy == 2))
                    } else {
                        None
                    }
                };
                let dark = finder(0, 0)
                    .or_else(|| finder(10, 0))
                    .or_else(|| finder(0, 10))
                    .unwrap_or_else(|| {
                        qr_seed = qr_seed.wrapping_mul(1664525).wrapping_add(1013904223);
                        (qr_seed >> 24) & 1 == 0
                    });
                if dark {
                    img.rect(qx0 + gx * cell_px, qy0 + gy * cell_px, cell_px, cell_px, [0, 0, 0]);
                }
            }
        }
        text(&mut img, &self.sans, "For more information about this issue and possible fixes, visit", 10.5, bx + 118.0, 186.0, 0.0, WHITE);
        text(&mut img, &self.sans, "https://www.windows.com/stopcode", 10.5, bx + 118.0, 200.0, 0.0, WHITE);
        text(&mut img, &self.sans, "If you call a support person, give them this info:", 10.0, bx + 118.0, 218.0, 0.0, WHITE);
        text(&mut img, &self.sans, "Stop code: CRITICAL_PROCESS_DIED", 10.5, bx + 118.0, 232.0, 0.0, WHITE);
        img
    }
}
