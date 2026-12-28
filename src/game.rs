//! Glue shared by the window and the headless demo: simulation, 4-tab menu and frame building.

use crate::gpu::{Frame, Image, Inst};
use crate::sim::{Input, Sim, TOOL_RECT, TOOLS};
use crate::tiles::Tiles;

/// Seconds without smashing before the toolbar comes back.
const DOCK_DELAY: f32 = 0.8;

pub const TABS: usize = 4;
pub const PER_TAB: usize = 20;

pub const TAB_NAMES: [&str; TABS] = ["F1 Classics", "F2 Everyday & Chaos", "F3 Weapons & Sci-Fi", "F4 Pop Culture"];

/// All 80 selectable tools (slot 39 = 3D bowling pin prop; slot 60 = zombie horde prop), 4 full tabs of 20.
pub const TAB_TOOLS: [&[usize]; TABS] = [
    &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19],
    &[20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 40],
    &[41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 80, 81],
    &[59, 61, 62, 63, 64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79],
];

pub fn next_tool(current: usize, forward: bool) -> usize {
    let all: Vec<usize> = TAB_TOOLS.iter().flat_map(|t| t.iter().copied()).collect();
    let idx = all.iter().position(|&t| t == current).unwrap_or(0);
    let next = if forward { (idx + 1) % all.len() } else { (idx + all.len() - 1) % all.len() };
    all[next]
}

pub fn tab_of(tool: usize) -> usize {
    TAB_TOOLS.iter().position(|t| t.contains(&tool)).unwrap_or(0)
}

fn flat(x: f32, y: f32, w: f32, h: f32, c: [f32; 4]) -> Inst {
    Inst { a: [x, y, w, h], b: [0.0; 4], c }
}
fn outline([x, y, w, h]: [f32; 4], t: f32, c: [f32; 4]) -> [Inst; 4] {
    [flat(x, y, w, t, c), flat(x, y + h - t, w, t, c), flat(x, y, t, h, c), flat(x + w - t, y, t, h, c)]
}

/// 20 tools of one tab in a 5 x 4 grid (20 x 10 cells) with a 1-cell tab bar on top.
#[derive(Clone, Copy)]
pub struct Board {
    pub at: [f32; 2],
    pub cell: f32,
}

impl Board {
    /// Pixel rectangle of tab header `tab` (0..4).
    pub fn tab_rect(&self, tab: usize) -> [f32; 4] {
        let c = self.cell;
        [self.at[0] + tab as f32 * 5.0 * c, self.at[1], 5.0 * c, c]
    }
    pub fn hit_tab(&self, mouse: [f32; 2]) -> Option<usize> {
        (0..TABS).find(|t| inside(self.tab_rect(*t), mouse))
    }
    /// Pixel rectangle of slot `slot` (0..20) inside the current tab.
    pub fn slot(&self, slot: usize) -> [f32; 4] {
        let c = self.cell;
        let (sx, sy) = ((slot % 5) as f32 * 4.0, 1.0 + (slot / 5) as f32 * 2.5);
        [self.at[0] + sx * c, self.at[1] + sy * c, 4.0 * c, 2.5 * c]
    }
    pub fn hit(&self, tab: usize, mouse: [f32; 2]) -> Option<usize> {
        (0..TAB_TOOLS[tab].len()).find(|s| inside(self.slot(*s), mouse)).map(|s| TAB_TOOLS[tab][s])
    }
    pub fn area(&self) -> [f32; 4] {
        [self.at[0], self.at[1] + self.cell, 20.0 * self.cell, 10.0 * self.cell]
    }
    pub fn icon(&self, tab: usize, slot: usize, time: f32) -> Inst {
        let [x, y, ..] = self.slot(slot);
        let tool = TAB_TOOLS[tab][slot];
        icon(tool, [x + 2.0 * self.cell, y + 1.05 * self.cell], self.cell * 0.85, time)
    }
    pub fn highlight(&self, slot: usize) -> [Inst; 4] {
        outline(self.slot(slot), (self.cell * 0.08).ceil(), [1.0; 4])
    }
}

fn inside([x, y, w, h]: [f32; 4], p: [f32; 2]) -> bool {
    p[0] >= x && p[0] < x + w && p[1] >= y && p[1] < y + h
}

pub struct Game {
    pub sim: Sim,
    pub input: Input,
    pub tab: usize,
    pub menu_open: bool,
    /// The toolbar at the bottom of the screen, switched with Tab.
    pub dock_on: bool,
    /// Counts down after a stroke; the toolbar stays away until it reaches zero.
    dock_wait: f32,
    /// Temporary peek timer for the toolbar (5s on launch, 2.2s on keyboard/wheel tool switch).
    pub dock_peek: f32,
    /// Pixels per menu cell.
    pub cell: f32,
    tiles: Tiles,
    drawn: Option<([f32; 2], bool, bool, usize, Option<usize>, Option<usize>)>,
}

impl Game {
    pub fn cell_size(w: u32, h: u32) -> f32 {
        (h as f32 / 1080.0 * 44.0).min(w as f32 / 26.0).max(20.0).round()
    }
    /// Size of one toolbar cell (left '<' + 20 tools + right '>' fit across the screen).
    pub fn dock_cell(cell: f32) -> [f32; 2] {
        [(cell * 1.14).round(), (cell * 1.45).round()]
    }
    /// Size of the picture holding the menu (20 x 12 cells), toolbar, Esc strip, Strike/Spare banners, and Pack-a-Punch machine.
    pub fn panel_size(cell: f32) -> [f32; 2] {
        let [w, h] = Self::dock_cell(cell);
        [(20.0 * cell).max((PER_TAB + 2) as f32 * w), 12.0 * cell + h + cell + 8.0 * cell]
    }
    pub fn new(screen: &Image, seed: u32) -> Self {
        Self {
            sim: Sim::new(screen, seed),
            input: Input::default(),
            tab: 0,
            menu_open: false,
            dock_on: true,
            dock_wait: 0.0,
            dock_peek: 5.0,
            cell: Self::cell_size(screen.w, screen.h),
            tiles: Tiles::new(screen.w, screen.h),
            drawn: None,
        }
    }
    pub fn board(&self) -> Board {
        let c = self.cell;
        Board { at: [((self.sim.w - 20.0 * c) / 2.0).round(), ((self.sim.h - 12.0 * c) / 2.0).round()], cell: c }
    }
    fn dock_area(&self) -> [f32; 4] {
        let [w, h] = Self::dock_cell(self.cell);
        let w = w * (PER_TAB + 2) as f32;
        [((self.sim.w - w) / 2.0).round(), (self.sim.h - h - self.cell * 0.3).round(), w, h]
    }
    fn dock_prev(&self) -> [f32; 4] {
        let ([x, y, ..], [w, h]) = (self.dock_area(), Self::dock_cell(self.cell));
        [x, y, w, h]
    }
    fn dock_next(&self) -> [f32; 4] {
        let ([x, y, ..], [w, h]) = (self.dock_area(), Self::dock_cell(self.cell));
        [x + (PER_TAB + 1) as f32 * w, y, w, h]
    }
    fn dock_slot(&self, slot: usize) -> [f32; 4] {
        let ([x, y, ..], [w, h]) = (self.dock_area(), Self::dock_cell(self.cell));
        [x + (slot + 1) as f32 * w, y, w, h]
    }
    fn dock_shown(&self) -> bool {
        let [_, h] = Self::dock_cell(self.cell);
        // Show for the first 5 seconds after launching (or briefly when switching tools), then auto-hide until mouse approaches bottom
        let peek_show = self.dock_peek > 0.0 && !self.input.left;
        let near_bottom = !self.input.left && self.dock_wait <= 0.0 && self.input.mouse[1] >= self.sim.h - h - self.cell * 2.4;
        self.dock_on && !self.menu_open && (peek_show || near_bottom)
    }
    /// The mouse is on the toolbar, so it points instead of smashing.
    pub fn over_dock(&self) -> bool {
        self.dock_shown() && inside(self.dock_area(), self.input.mouse)
    }
    /// Tab under the cursor when the menu is open, or '<' / '>' page arrow on the bottom toolbar.
    pub fn hovered_tab(&self) -> Option<usize> {
        if self.menu_open {
            self.board().hit_tab(self.input.mouse)
        } else if self.over_dock() {
            if inside(self.dock_prev(), self.input.mouse) {
                Some((self.tab + TABS - 1) % TABS)
            } else if inside(self.dock_next(), self.input.mouse) {
                Some((self.tab + 1) % TABS)
            } else {
                None
            }
        } else {
            None
        }
    }
    /// Tool under the cursor, in the menu or on the toolbar.
    pub fn hovered(&self) -> Option<usize> {
        if self.menu_open {
            self.board().hit(self.tab, self.input.mouse)
        } else if self.over_dock() {
            (0..TAB_TOOLS[self.tab].len()).find(|s| inside(self.dock_slot(*s), self.input.mouse)).map(|s| TAB_TOOLS[self.tab][s])
        } else {
            None
        }
    }
    /// Whether anything visible changed since the last frame.
    pub fn dirty(&self) -> bool {
        self.sim.moving()
            || self.tiles.busy(self.sim.time)
            || self.drawn != Some((self.input.mouse, self.menu_open, self.dock_shown(), self.tab, self.hovered(), self.hovered_tab()))
            || self.input.left
            || self.dock_wait > 0.0
            || self.dock_peek > 0.0
            || self.sim.time < 4.1
    }
    pub fn select(&mut self, tool: usize) {
        self.sim.select(tool);
        self.tab = tab_of(tool);
        self.menu_open = false;
        self.dock_peek = self.dock_peek.max(2.2);
    }
    pub fn step(&mut self, dt: f32) {
        let pointing = self.menu_open || self.over_dock();
        if self.input.left && !pointing {
            self.dock_wait = DOCK_DELAY;
            self.dock_peek = 0.0;
        } else {
            self.dock_wait = (self.dock_wait - dt).max(0.0);
            self.dock_peek = (self.dock_peek - dt).max(0.0);
        }
        self.sim.step(dt, self.input, !pointing);
    }

    pub fn frame(&mut self, dt: f32) -> Frame {
        self.drawn = Some((self.input.mouse, self.menu_open, self.dock_shown(), self.tab, self.hovered(), self.hovered_tab()));
        let mut f = Frame {
            time: self.sim.time,
            unit: self.sim.u,
            cooling: (-dt * 0.9).exp(),
            decals: std::mem::take(&mut self.sim.decals),
            particles: self.sim.particle_instances(),
            lights: self.sim.lights(self.input.mouse),
            shake: self.sim.shake(),
            warp: self.sim.warp(self.input.mouse),
            ..Default::default()
        };
        (f.fading, f.relight) = self.tiles.update(f.time, f.unit, &f.decals, &f.lights);
        let c = self.cell;
        let [pw, ph] = Self::panel_size(c);
        let part = |to: [f32; 4], x: f32, y: f32| Inst { a: to, b: [x / pw, y / ph, to[2] / pw, to[3] / ph], c: [0.0; 4] };
        let hover = self.hovered();
        if !self.menu_open {
            (f.tools, f.held) = self.sim.tool_instances(self.input.mouse);
            f.slices = if dt < 0.0115 { 2 } else { 1 };
            if self.over_dock() {
                f.held = None;
            }
            // Show a clear top notification for 4 seconds (suppressed if Pack-a-Punch machine occupies top-center)
            let pap_visible = matches!(self.sim.tool, crate::sim::RAY_GUN | crate::sim::THUNDERGUN);
            if self.sim.time < 4.0 && !pap_visible {
                let [_, dh] = Self::dock_cell(c);
                let bw = (15.5 * c).min(self.sim.w - 20.0);
                let bh = c;
                let bx = ((self.sim.w - bw) / 2.0).round();
                let by = (c * 0.45).round();
                f.ui_top.push(part([bx, by, bw, bh], 0.0, 12.0 * c + dh));
            }
            if self.dock_shown() {
                let area = self.dock_area();
                f.ui.push(part(area, 0.0, 12.0 * c));
                f.icon_area = area;
                f.icon_key = 100 + self.tab as u32;
                for s in 0..TAB_TOOLS[self.tab].len() {
                    let tool = TAB_TOOLS[self.tab][s];
                    let [x, y, w, _] = self.dock_slot(s);
                    f.icons.push((tool, icon(tool, [x + w / 2.0, y + c * 0.58], c * 0.35, 0.0)));
                }
                let t = (c * 0.06).ceil();
                if let Some(s) = TAB_TOOLS[self.tab].iter().position(|&tool| tool == self.sim.tool) {
                    f.ui_top.extend(outline(self.dock_slot(s), t, [1.0, 1.0, 0.24, 1.0]));
                }
                if let Some(tool) = hover
                    && let Some(s) = TAB_TOOLS[self.tab].iter().position(|&t| t == tool)
                {
                    let [x, y, w, _] = self.dock_slot(s);
                    f.ui_top.extend(outline(self.dock_slot(s), t, [1.0; 4]));
                    let menu = Board { at: [0.0; 2], cell: c }.slot(s);
                    let tip_x = (x + w / 2.0 - 1.9 * c).round().clamp(4.0, (self.sim.w - 3.8 * c - 4.0).max(4.0));
                    let tip = [tip_x, (y - 0.72 * c).round(), 3.8 * c, 0.58 * c];
                    f.ui_top.push(part(tip, menu[0] + 0.1 * c, menu[1] + 1.88 * c));
                }
                if self.hovered_tab().is_some() {
                    let r = if inside(self.dock_prev(), self.input.mouse) { self.dock_prev() } else { self.dock_next() };
                    f.ui_top.extend(outline(r, t, [1.0; 4]));
                }
            }
            // Pack-a-Punch Machine at top-center when holding Ray Gun or Thundergun (slide gun into slot to upgrade!)
            if matches!(self.sim.tool, crate::sim::RAY_GUN | crate::sim::THUNDERGUN) {
                let [mx, my, mw, mh] = self.sim.pap_rect();
                let jitter = if self.sim.pap_anim > 0.0 {
                    [(self.sim.time * 95.0).sin() * 5.0, (self.sim.time * 120.0).cos() * 4.0]
                } else {
                    [0.0, 0.0]
                };
                let [_, dh] = Self::dock_cell(c);
                let src_y = 12.0 * c + dh + c + 4.0 * c;
                let dst = [mx + jitter[0], my + jitter[1], mw, mh];
                f.ui_top.push(Inst {
                    a: dst,
                    b: [0.0, src_y / ph, (5.4 * c).min(pw) / pw, (4.0 * c) / ph],
                    c: [0.0; 4],
                });
                let glow_col = if self.sim.pap_anim > 0.0 {
                    [1.0, 0.25, 0.85, 1.0]
                } else if self.sim.pap {
                    [1.0, 0.20, 0.35, 0.9]
                } else {
                    [0.25, 0.88, 1.0, 0.75]
                };
                f.ui_top.extend(outline(dst, (c * 0.06).ceil(), glow_col));
            }
            // Animated "Strike" / "Spare" bowling celebration banner!
            if let Some((kind, timer)) = self.sim.banner {
                let elapsed = (2.4 - timer).max(0.0);
                let scale = if elapsed < 0.16 {
                    let k = elapsed / 0.16;
                    0.35 + 0.77 * (1.0 - (1.0 - k) * (1.0 - k))
                } else if elapsed < 0.30 {
                    1.12 - 0.12 * ((elapsed - 0.16) / 0.14)
                } else {
                    1.0
                };
                let slide_x = if timer < 0.40 {
                    let k = 1.0 - timer / 0.40;
                    k * k * self.sim.w * 0.65
                } else {
                    0.0
                };
                let [_, dh] = Self::dock_cell(c);
                let src_y = 12.0 * c + dh + c + if kind == 0 { 0.0 } else { 2.0 * c };
                let bw = 18.0 * c * scale;
                let bh = 2.6 * c * scale;
                let bx = (self.sim.w - bw) * 0.5 + slide_x;
                let by = self.sim.h * 0.32 - bh * 0.5;
                f.ui_top.push(Inst {
                    a: [bx, by, bw, bh],
                    b: [0.0, src_y / ph, (18.0 * c).min(pw) / pw, (2.0 * c) / ph],
                    c: [0.0; 4],
                });
            }
            return f;
        }
        let b = self.board();
        let ([x, y], s) = (b.at, c * 0.35);
        f.ui.push(flat(x + s, y + s, 20.0 * c, 12.0 * c, [0.0, 0.0, 0.0, 0.35]));
        f.ui.push(part([x, y, 20.0 * c, 12.0 * c], 0.0, 0.0));
        f.icon_area = b.area();
        f.icon_key = self.tab as u32;
        for slot in 0..TAB_TOOLS[self.tab].len() {
            let tool = TAB_TOOLS[self.tab][slot];
            if hover == Some(tool) {
                f.tools.push((tool, b.icon(self.tab, slot, self.sim.time)));
            } else {
                f.icons.push((tool, b.icon(self.tab, slot, 0.0)));
            }
        }
        if let Some(tool) = hover
            && let Some(slot) = TAB_TOOLS[self.tab].iter().position(|&t| t == tool)
        {
            f.ui_top.extend(b.highlight(slot));
        }
        if let Some(t) = self.hovered_tab() {
            f.ui_top.extend(outline(b.tab_rect(t), (c * 0.06).ceil(), [1.0, 1.0, 0.4, 1.0]));
        }
        f
    }
}

/// Center a GLB icon on the actual slot center (undoing SDF VIEW offsets) and return `(a, slot_rect)`.
pub fn glb_icon_fit(_tool: usize, inst: &Inst) -> ([f32; 4], [f32; 4]) {
    let s = inst.a[2];
    let x0 = inst.a[0] + inst.c[0] * s;
    let x1 = inst.a[0] + inst.c[2] * s;
    let y0 = inst.a[1] - inst.c[3] * s;
    let y1 = inst.a[1] - inst.c[1] * s;
    let cx = (x0 + x1) * 0.5;
    let cy = (y0 + y1) * 0.5;
    let w = (x1 - x0).max(1.0);
    let h = (y1 - y0).max(1.0);
    let fit_scale = w.min(h) / 2.65;
    ([cx, cy, fit_scale, inst.a[3]], [x0, y0, w, h])
}

/// Tool rendered as a menu icon, centred on `at`.
pub fn icon(tool: usize, at: [f32; 2], cell: f32, time: f32) -> Inst {
    // visual centre and extent of each model, in units
    const VIEW: [[f32; 3]; TOOLS] = [
        [3.6, 1.2, 8.4],   // 0 Hammer
        [3.0, 0.1, 7.6],   // 1 Chainsaw
        [3.2, -3.0, 7.4],  // 2 Machine gun
        [5.5, -5.7, 6.6],  // 3 Flame-thrower
        [5.5, -5.7, 6.6],  // 4 Color-thrower
        [3.0, -3.1, 6.8],  // 5 Phaser
        [0.45, 1.3, 5.0],  // 6 Stamp
        [1.9, -1.5, 5.6],  // 7 Termites
        [3.7, -3.7, 6.8],  // 8 Washing
        [-0.4, 0.0, 3.6],  // 9 Anvil
        [0.0, 0.35, 4.0],  // 10 Cream pie
        [0.0, 0.0, 2.2],   // 11 Black hole
        [0.1, 0.15, 3.0],  // 12 Bomb duck
        [2.1, -1.95, 6.8], // 13 Cat paw
        [2.0, -1.8, 5.0],  // 14 Magnet
        [1.9, 1.7, 2.9],   // 15 Coffee
        [2.2, -2.4, 6.4],  // 16 Plunger
        [0.0, 0.0, 2.5],   // 17 Bowling
        [3.4, 1.0, 8.2],   // 18 Axe
        [2.0, -0.5, 6.8],  // 19 Frying pan
        [1.5, -1.5, 5.0],  // 20 Boxing glove
        [2.8, -0.8, 7.6],  // 21 Fly swatter
        [0.0, 0.1, 3.6],   // 22 Piano
        [0.0, 0.0, 3.0],   // 23 Meteorite
        [0.0, 0.1, 2.4],   // 24 Egg
        [0.0, 0.0, 2.5],   // 25 Snowball
        [2.6, -2.6, 7.4],  // 26 Katana
        [2.4, -2.6, 6.6],  // 27 Drill
        [1.8, -1.8, 5.4],  // 28 Scissors
        [1.4, -1.4, 5.2],  // 29 Magnifier
        [2.2, -2.2, 5.0],  // 30 Spray paint
        [1.6, -1.6, 5.6],  // 31 Paint roller
        [2.0, -2.0, 5.8],  // 32 Rainbow pen
        [1.8, -1.8, 4.8],  // 33 Ketchup
        [1.4, -1.4, 4.4],  // 34 Acid
        [1.0, 1.65, 3.5],  // 35 Slime bucket
        [2.4, -2.4, 6.4],  // 36 Freeze ray
        [0.8, -0.8, 3.4],  // 37 Eraser
        [2.2, -2.2, 6.2],  // 38 Vacuum
        [0.0, 0.05, 3.0],  // 39 Bowling pin
        [1.6, -1.6, 4.8],  // 40 Lipstick
        [2.8, -2.8, 7.8],  // 41 Shotgun
        [2.0, -2.0, 5.8],  // 42 Nail gun
        [2.0, -2.0, 5.8],  // 43 Lightning wand
        [2.2, -2.2, 6.2],  // 44 Firework
        [0.0, 0.4, 3.6],   // 45 Dynamite
        [0.0, 0.0, 3.4],   // 46 Big red button
        [0.1, 0.0, 3.2],   // 47 Chicken
        [1.4, -1.4, 4.2],  // 48 BSOD USB
        [0.1, 0.1, 3.6],   // 49 Steamroller
        [2.5, -2.6, 6.8],  // 50 Ray Gun
        [2.3, -2.3, 6.6],  // 51 Thundergun
        [0.0, 0.1, 3.0],   // 52 Monkey Bomb
        [2.2, -2.2, 6.2],  // 53 Portal Gun
        [2.2, -2.2, 6.2],  // 54 Gravity Gun
        [2.2, -2.1, 6.2],  // 55 Tool Gun
        [2.2, -2.2, 6.4],  // 56 Crowbar
        [2.6, -2.6, 7.6],  // 57 Lightsaber
        [2.0, -2.0, 6.2],  // 58 Diamond Pickaxe
        [0.3, -0.9, 4.2],  // 59 Infinity Gauntlet
        [0.0, 0.0, 2.5],   // 60 Poké Ball
        [0.2, 0.2, 3.6],   // 61 Pikachu
        [0.0, 0.0, 2.8],   // 62 Green Shell
        [0.0, 0.3, 3.2],   // 63 Boomerang
        [2.2, -2.2, 6.0],  // 64 Arm Cannon
        [0.0, 0.0, 2.8],   // 65 Kirby
        [0.0, 0.0, 3.2],   // 66 Sackboy
        [2.2, -2.2, 6.2],  // 67 Blades of Chaos
        [2.5, -2.5, 7.2],  // 68 Keyblade
        [0.0, 0.0, 2.8],   // 69 TNT Crate
        [2.0, -2.0, 5.6],  // 70 Energy Sword
        [2.0, -2.0, 5.6],  // 71 Needler
        [0.0, 0.0, 3.2],   // 72 Creeper
        [2.1, -2.1, 5.8],  // 73 BFG 9000
        [0.0, 0.0, 2.8],   // 74 C4 Bomb
        [0.0, 0.3, 3.2],   // 75 Holy Hand Grenade
        [0.0, 0.1, 3.0],   // 76 Super Sheep
        [0.1, 0.0, 3.2],   // 77 Sonic
        [0.0, 0.0, 2.5],   // 78 Pac-Man
        [0.0, 0.0, 2.8],   // 79 Tetromino
        [-0.2, 0.0, 3.2],  // 80 Tortoise
        [-0.1, 0.0, 2.8],  // 81 Snail
    ];
    let [cx, cy, extent] = VIEW[tool];
    let s = cell * 2.35 / extent;
    let r = TOOL_RECT[tool];
    let half = [cell * 1.95 / s, cell * 1.24 / s];
    Inst {
        a: [at[0] - cx * s, at[1] + cy * s, s, 1.0],
        b: if tool == crate::sim::BOWLING { [0.0, time * 1.5, 0.2, 0.0] } else { [0.0, time, 0.0, 0.0] },
        c: [r[0].max(cx - half[0]), (cy - half[1]).max(r[1]), r[2].min(cx + half[0]), (cy + half[1]).min(r[3])],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game() -> Game {
        Game::new(&Image { w: 1920, h: 1080, px: vec![200; 1920 * 1080 * 4] }, 3)
    }
    fn centre([x, y, w, h]: [f32; 4]) -> [f32; 2] {
        [x + w / 2.0, y + h / 2.0]
    }

    #[test]
    fn toolbar_picks_tools_without_smashing() {
        let mut g = game();
        for s in 0..TAB_TOOLS[0].len() {
            g.input = Input { mouse: centre(g.dock_slot(s)), left: false };
            assert_eq!(g.hovered(), Some(TAB_TOOLS[0][s]));
            g.step(0.02);
            assert!(g.frame(0.02).decals.is_empty() && g.over_dock());
        }
        g.dock_on = false;
        assert_eq!(g.hovered(), None);
    }

    #[test]
    fn toolbar_makes_room_while_smashing() {
        let mut g = game();
        // Visible during the first 5 seconds
        g.input = Input { mouse: [900.0, 400.0], left: false };
        g.step(0.02);
        assert!(g.dock_shown());
        // After 5 seconds far from bottom: toolbar hides
        g.dock_peek = 0.0;
        g.sim.time = 5.5;
        g.step(0.02);
        assert!(!g.dock_shown());
        // Near bottom without holding left button: toolbar reappears
        g.input = Input { mouse: centre(g.dock_slot(5)), left: false };
        g.step(0.02);
        assert!(g.dock_shown() && g.over_dock());
        // Holding left button while dragging across the bottom hides the toolbar
        g.input.left = true;
        g.step(0.02);
        assert!(!g.dock_shown() && !g.over_dock());
    }

    #[test]
    fn every_menu_cell_can_be_hit() {
        for (w, h) in [(1920, 1080), (1366, 768), (3840, 2160), (1080, 1920)] {
            let c = Game::cell_size(w, h);
            assert!((PER_TAB + 2) as f32 * Game::dock_cell(c)[0] <= w as f32, "{w}x{h}");
            let b = Board { at: [10.0, 20.0], cell: c };
            for tab in 0..TABS {
                assert!((0..TAB_TOOLS[tab].len()).all(|s| b.hit(tab, centre(b.slot(s))) == Some(TAB_TOOLS[tab][s])));
            }
        }
    }
}
