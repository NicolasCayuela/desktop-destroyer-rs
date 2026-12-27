//! Glue shared by the window and the headless demo: simulation, menu and frame building.

use crate::gpu::{Frame, Image, Inst};
use crate::sim::{Input, Sim, TOOL_RECT, TOOLS};
use crate::tiles::Tiles;

/// Seconds without smashing before the toolbar comes back.
const DOCK_DELAY: f32 = 0.8;

fn flat(x: f32, y: f32, w: f32, h: f32, c: [f32; 4]) -> Inst {
    Inst { a: [x, y, w, h], b: [0.0; 4], c }
}
fn outline([x, y, w, h]: [f32; 4], t: f32, c: [f32; 4]) -> [Inst; 4] {
    [flat(x, y, w, t, c), flat(x, y + h - t, w, t, c), flat(x, y, t, h, c), flat(x + w - t, y, t, h, c)]
}

/// All the tools in a grid of 24 x 9 cells: classics on the left, silly ones on the right.
#[derive(Clone, Copy)]
pub struct Board {
    pub at: [f32; 2],
    pub cell: f32,
}

impl Board {
    /// Pixel rectangle of a tool.
    pub fn slot(&self, tool: usize) -> [f32; 4] {
        let c = self.cell;
        let (sx, sy) = ((tool % 9 % 3 + tool / 9 * 3) as f32 * 4.0, (tool % 9 / 3) as f32 * 3.0);
        [self.at[0] + sx * c, self.at[1] + sy * c, 4.0 * c, 3.0 * c]
    }
    pub fn hit(&self, mouse: [f32; 2]) -> Option<usize> {
        (0..TOOLS).find(|i| inside(self.slot(*i), mouse))
    }
    pub fn area(&self) -> [f32; 4] {
        [self.at[0], self.at[1], 24.0 * self.cell, 9.0 * self.cell]
    }
    pub fn icon(&self, tool: usize, time: f32) -> Inst {
        let [x, y, ..] = self.slot(tool);
        icon(tool, [x + 2.0 * self.cell, y + 1.25 * self.cell], self.cell, time)
    }
    pub fn highlight(&self, tool: usize) -> [Inst; 4] {
        outline(self.slot(tool), (self.cell * 0.08).ceil(), [1.0; 4])
    }
}

fn inside([x, y, w, h]: [f32; 4], p: [f32; 2]) -> bool {
    p[0] >= x && p[0] < x + w && p[1] >= y && p[1] < y + h
}

pub struct Game {
    pub sim: Sim,
    pub input: Input,
    pub menu_open: bool,
    /// The toolbar at the bottom of the screen, switched with Tab.
    pub dock_on: bool,
    /// Counts down after a stroke; the toolbar stays away until it reaches zero.
    dock_wait: f32,
    /// Pixels per menu cell.
    pub cell: f32,
    tiles: Tiles,
    drawn: Option<([f32; 2], bool, bool)>,
}

impl Game {
    pub fn cell_size(w: u32, h: u32) -> f32 {
        (h as f32 / 1080.0 * 46.0).min(w as f32 / 26.0).max(20.0).round()
    }
    /// Size of one toolbar cell.
    pub fn dock_cell(cell: f32) -> [f32; 2] {
        [(cell * 1.42).round(), (cell * 1.5).round()]
    }
    /// Size of the picture holding the menu and, below it, the toolbar.
    pub fn panel_size(cell: f32) -> [f32; 2] {
        let [w, h] = Self::dock_cell(cell);
        [(24.0 * cell).max(TOOLS as f32 * w), 10.0 * cell + h]
    }
    pub fn new(screen: &Image, seed: u32) -> Self {
        Self {
            sim: Sim::new(screen, seed),
            input: Input::default(),
            menu_open: false,
            dock_on: true,
            dock_wait: 0.0,
            cell: Self::cell_size(screen.w, screen.h),
            tiles: Tiles::new(screen.w, screen.h),
            drawn: None,
        }
    }
    fn board(&self) -> Board {
        let c = self.cell;
        Board { at: [((self.sim.w - 24.0 * c) / 2.0).round(), ((self.sim.h - 10.0 * c) / 2.0).round()], cell: c }
    }
    fn dock_area(&self) -> [f32; 4] {
        let [w, h] = Self::dock_cell(self.cell);
        let w = w * TOOLS as f32;
        [((self.sim.w - w) / 2.0).round(), (self.sim.h - h - self.cell * 0.3).round(), w, h]
    }
    fn dock_slot(&self, tool: usize) -> [f32; 4] {
        let ([x, y, ..], [w, h]) = (self.dock_area(), Self::dock_cell(self.cell));
        [x + tool as f32 * w, y, w, h]
    }
    fn dock_shown(&self) -> bool {
        let near = !self.input.left && inside(self.dock_area(), self.input.mouse);
        self.dock_on && !self.menu_open && (self.dock_wait <= 0.0 || near)
    }
    /// The mouse is on the toolbar, so it points instead of smashing.
    pub fn over_dock(&self) -> bool {
        self.dock_shown() && inside(self.dock_area(), self.input.mouse)
    }
    /// Tool under the cursor, in the menu or on the toolbar.
    pub fn hovered(&self) -> Option<usize> {
        if self.menu_open {
            self.board().hit(self.input.mouse)
        } else if self.over_dock() {
            (0..TOOLS).find(|i| inside(self.dock_slot(*i), self.input.mouse))
        } else {
            None
        }
    }
    /// Whether anything visible changed since the last frame.
    pub fn dirty(&self) -> bool {
        self.sim.moving()
            || self.tiles.busy(self.sim.time)
            || self.drawn != Some((self.input.mouse, self.menu_open, self.dock_shown()))
            || self.input.left
            || self.dock_wait > 0.0
            || self.hovered().is_some()
    }
    pub fn select(&mut self, tool: usize) {
        self.sim.select(tool);
        self.menu_open = false;
    }
    pub fn step(&mut self, dt: f32) {
        let pointing = self.menu_open || self.over_dock();
        if self.input.left && !pointing {
            self.dock_wait = DOCK_DELAY;
        } else {
            self.dock_wait = (self.dock_wait - dt).max(0.0);
        }
        self.sim.step(dt, self.input, !pointing);
    }

    pub fn frame(&mut self, dt: f32) -> Frame {
        self.drawn = Some((self.input.mouse, self.menu_open, self.dock_shown()));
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
        // part of the prepared picture, in its own pixels
        let part = |to: [f32; 4], x: f32, y: f32| Inst { a: to, b: [x / pw, y / ph, to[2] / pw, to[3] / ph], c: [0.0; 4] };
        let hover = self.hovered();
        if !self.menu_open {
            (f.tools, f.held) = self.sim.tool_instances(self.input.mouse);
            // fast displays share the work between two frames
            f.slices = if dt < 0.0115 { 2 } else { 1 };
            if self.over_dock() {
                f.held = None;
            }
            if self.dock_shown() {
                let area = self.dock_area();
                f.ui.push(part(area, 0.0, 10.0 * c));
                f.icon_area = area;
                for i in 0..TOOLS {
                    let [x, y, w, _] = self.dock_slot(i);
                    f.icons.push((i, icon(i, [x + w / 2.0, y + c * 0.62], c * 0.41, 0.0)));
                }
                let t = (c * 0.06).ceil();
                f.ui_top.extend(outline(self.dock_slot(self.sim.tool), t, [1.0, 1.0, 0.24, 1.0]));
                if let Some(i) = hover {
                    let [x, y, w, _] = self.dock_slot(i);
                    f.ui_top.extend(outline(self.dock_slot(i), t, [1.0; 4]));
                    // the name, borrowed from the menu
                    let menu = Board { at: [0.0; 2], cell: c }.slot(i);
                    let tip = [(x + w / 2.0 - 1.9 * c).round(), (y - 0.75 * c).round(), 3.8 * c, 0.6 * c];
                    f.ui_top.push(part(tip, menu[0] + 0.1 * c, menu[1] + 2.33 * c));
                }
            }
            return f;
        }
        let b = self.board();
        let ([x, y], s) = (b.at, c * 0.35);
        f.ui.push(flat(x + s, y + s, 24.0 * c, 10.0 * c, [0.0, 0.0, 0.0, 0.35]));
        f.ui.push(part([x, y, 24.0 * c, 10.0 * c], 0.0, 0.0));
        f.icon_area = b.area();
        for i in 0..TOOLS {
            if hover == Some(i) {
                f.tools.push((i, b.icon(i, self.sim.time))); // alive under the cursor
            } else {
                f.icons.push((i, b.icon(i, 0.0)));
            }
        }
        if let Some(i) = hover {
            f.ui_top.extend(b.highlight(i));
        }
        f
    }
}

/// Tool rendered as a menu icon, centred on `at`.
pub fn icon(tool: usize, at: [f32; 2], cell: f32, time: f32) -> Inst {
    // visual centre and extent of each model, in units
    const VIEW: [[f32; 3]; TOOLS] = [
        [3.6, 1.2, 8.4],
        [3.0, 0.1, 7.6],
        [3.2, -3.0, 7.4],
        [5.5, -5.7, 6.6],
        [5.5, -5.7, 6.6],
        [3.0, -3.1, 6.8],
        [0.45, 1.3, 5.0],
        [1.9, -1.5, 5.6],
        [3.7, -3.7, 6.8],
        [-0.4, 0.0, 3.6],
        [0.0, 0.35, 4.0],
        [0.0, 0.0, 2.2],
        [0.1, 0.15, 3.0],
        [2.1, -1.95, 6.8],
        [2.0, -1.8, 5.0],
        [1.9, 1.7, 2.9],
        [2.2, -2.4, 6.4],
        [0.0, 0.0, 2.5],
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
        for i in 0..TOOLS {
            g.input = Input { mouse: centre(g.dock_slot(i)), left: true };
            assert_eq!(g.hovered(), Some(i));
            g.step(0.02);
            assert!(g.frame(0.02).decals.is_empty() && g.over_dock());
        }
        g.dock_on = false;
        assert_eq!(g.hovered(), None);
    }

    #[test]
    fn toolbar_makes_room_while_smashing() {
        let mut g = game();
        g.input = Input { mouse: [900.0, 400.0], left: false };
        g.step(0.02);
        assert!(g.dock_shown());
        g.input.left = true;
        g.step(0.02);
        assert!(!g.dock_shown());
        // a stroke may cross the place of the toolbar
        g.input.mouse = centre(g.dock_slot(5));
        g.step(0.02);
        assert!(!g.over_dock());
        g.input = Input { mouse: [900.0, 400.0], left: false };
        for _ in 0..60 {
            g.step(0.02);
        }
        assert!(g.dock_shown());
    }

    #[test]
    fn every_menu_cell_can_be_hit() {
        for (w, h) in [(1920, 1080), (1366, 768), (3840, 2160), (1080, 1920)] {
            let c = Game::cell_size(w, h);
            assert!(TOOLS as f32 * Game::dock_cell(c)[0] <= w as f32, "{w}x{h}");
            let b = Board { at: [10.0, 20.0], cell: c };
            assert!((0..TOOLS).all(|i| b.hit(centre(b.slot(i))) == Some(i)));
        }
    }
}
