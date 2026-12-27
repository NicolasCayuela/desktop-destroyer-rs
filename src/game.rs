//! Glue shared by the window and the headless demo: simulation, menu and frame building.

use crate::gpu::{Frame, Image, Inst};
use crate::sim::{Input, Sim, TOOL_RECT, TOOLS};
use crate::tiles::Tiles;

pub struct Game {
    pub sim: Sim,
    pub input: Input,
    pub menu_open: bool,
    /// Pixels per menu cell.
    pub cell: f32,
    tiles: Tiles,
    drawn: Option<([f32; 2], bool)>,
}

impl Game {
    pub fn cell_size(w: u32, h: u32) -> f32 {
        (h as f32 / 1080.0 * 46.0).min(w as f32 / 25.0).max(20.0).round()
    }
    pub fn new(screen: &Image, seed: u32) -> Self {
        Self {
            sim: Sim::new(screen, seed),
            input: Input::default(),
            menu_open: false,
            cell: Self::cell_size(screen.w, screen.h),
            tiles: Tiles::new(screen.w, screen.h),
            drawn: None,
        }
    }
    fn origin(&self) -> [f32; 2] {
        [((self.sim.w - 24.0 * self.cell) / 2.0).round(), ((self.sim.h - 10.0 * self.cell) / 2.0).round()]
    }
    /// Menu cell of a tool: classics on the left, silly ones on the right.
    fn slot(tool: usize) -> (f32, f32) {
        ((tool % 9 % 3 + tool / 9 * 3) as f32 * 4.0, (tool % 9 / 3) as f32 * 3.0)
    }
    /// Tool under the cursor while the menu is open.
    pub fn hovered(&self) -> Option<usize> {
        let o = self.origin();
        let (x, y) = ((self.input.mouse[0] - o[0]) / self.cell, (self.input.mouse[1] - o[1]) / self.cell);
        ((0.0..24.0).contains(&x) && (0.0..9.0).contains(&y)).then(|| {
            let col = (x / 4.0) as usize;
            col / 3 * 9 + (y / 3.0) as usize * 3 + col % 3
        })
    }
    /// Whether anything visible changed since the last frame.
    pub fn dirty(&self) -> bool {
        self.sim.moving()
            || self.tiles.busy(self.sim.time)
            || self.drawn != Some((self.input.mouse, self.menu_open))
            || self.input.left
            || (self.menu_open && self.hovered().is_some())
    }
    pub fn select(&mut self, tool: usize) {
        self.sim.select(tool);
        self.menu_open = false;
    }
    pub fn step(&mut self, dt: f32) {
        self.sim.step(dt, self.input, !self.menu_open);
    }

    pub fn frame(&mut self, dt: f32) -> Frame {
        self.drawn = Some((self.input.mouse, self.menu_open));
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
        if !self.menu_open {
            (f.tools, f.held) = self.sim.tool_instances(self.input.mouse);
            // fast displays share the work between two frames
            f.slices = if dt < 0.0115 { 2 } else { 1 };
            return f;
        }
        let (o, c) = (self.origin(), self.cell);
        let s = c * 0.35;
        let flat = |x, y, w, h, c| Inst { a: [x, y, w, h], b: [0.0; 4], c };
        f.ui.push(flat(o[0] + s, o[1] + s, 24.0 * c, 10.0 * c, [0.0, 0.0, 0.0, 0.35]));
        f.ui.push(Inst { a: [o[0], o[1], 24.0 * c, 10.0 * c], b: [0.0, 0.0, 1.0, 1.0], c: [0.0; 4] });
        f.icon_area = [o[0], o[1], 24.0 * c, 9.0 * c];
        let hover = self.hovered();
        for i in 0..TOOLS {
            let (sx, sy) = Self::slot(i);
            let centre = [o[0] + (sx + 2.0) * c, o[1] + (sy + 1.25) * c];
            let time = if hover == Some(i) { self.sim.time } else { 0.0 };
            if hover == Some(i) {
                f.tools.push((i, icon(i, centre, c, time))); // alive under the cursor
            } else {
                f.icons.push((i, icon(i, centre, c, time)));
            }
        }
        if let Some(i) = hover {
            let (sx, sy) = Self::slot(i);
            let (x, y, t) = (o[0] + sx * c, o[1] + sy * c, (c * 0.08).ceil());
            for r in [[x, y, 4.0 * c, t], [x, y + 3.0 * c - t, 4.0 * c, t], [x, y, t, 3.0 * c], [x + 4.0 * c - t, y, t, 3.0 * c]] {
                f.ui_top.push(flat(r[0], r[1], r[2], r[3], [1.0; 4]));
            }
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
