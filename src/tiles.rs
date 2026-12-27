//! Bookkeeping of which parts of the screen need work, in 64-pixel tiles.
//!
//! Lighting the whole relief every frame would be wasteful: most of the picture never changes.

use crate::gpu::{Inst, Light};

const TILE: f32 = 64.0;
/// Seconds after which heat and wetness are invisible.
const FADE: f32 = 6.0;
/// Embers and water only need this many updates per second.
const SLOW_RATE: f32 = 30.0;

pub struct Tiles {
    size: (u32, u32),
    cols: usize,
    rows: usize,
    fading_until: Vec<f32>,
    dirty: Vec<bool>,
    was_lit: Vec<bool>,
    last_slow: f32,
    last_time: f32,
}

impl Tiles {
    pub fn new(w: u32, h: u32) -> Self {
        let (cols, rows) = ((w as f32 / TILE).ceil() as usize, (h as f32 / TILE).ceil() as usize);
        let n = cols * rows;
        Self {
            size: (w, h),
            cols,
            rows,
            fading_until: vec![-1.0; n],
            dirty: vec![false; n],
            was_lit: vec![false; n],
            last_slow: 0.0,
            last_time: 0.0,
        }
    }

    pub fn busy(&self, time: f32) -> bool {
        self.was_lit.iter().any(|l| *l) || self.fading_until.iter().any(|t| *t > time)
    }

    fn each(&self, x: f32, y: f32, rx: f32, ry: f32) -> impl Iterator<Item = usize> + use<> {
        let cell = |v: f32, n: usize| (v / TILE).floor().clamp(0.0, n as f32 - 1.0) as usize;
        let cols = self.cols;
        let (x0, x1) = (cell(x - rx, cols), cell(x + rx, cols));
        let (y0, y1) = (cell(y - ry, self.rows), cell(y + ry, self.rows));
        (y0..=y1).flat_map(move |r| (x0..=x1).map(move |c| r * cols + c))
    }

    /// Returns the rectangles that must fade and those that must be lit again.
    pub fn update(&mut self, time: f32, unit: f32, decals: &[Inst], lights: &[Light]) -> (Vec<[u32; 4]>, Vec<[u32; 4]>) {
        self.dirty.fill(false);
        for d in decals {
            // relief casts shadows and shifts a little beyond its own bounds
            let r = d.a[2].hypot(d.a[3]) + unit * 0.7;
            let kind = d.b[1] as u32;
            let fades = matches!(kind, 2 | 3 | 5 | 10 | 11);
            for t in self.each(d.a[0], d.a[1], r, r) {
                self.dirty[t] = true;
                if fades {
                    self.fading_until[t] = time + FADE;
                }
            }
        }
        // lit tiles, and those the light has just left
        let mut lit = vec![false; self.dirty.len()];
        for l in lights {
            for t in self.each(l.p[0], l.p[1], l.p[3] * unit, l.p[3] * unit) {
                lit[t] = true;
            }
        }
        for (d, (now, before)) in self.dirty.iter_mut().zip(lit.iter().zip(&self.was_lit)) {
            *d |= *now || *before;
        }
        self.was_lit = lit;
        let slow = time - self.last_slow >= 1.0 / SLOW_RATE;
        if slow {
            self.last_slow = time;
        }
        // one last pass is owed to the tiles whose time has just run out
        let fading: Vec<bool> = self.fading_until.iter().map(|t| *t > self.last_time).collect();
        for (d, f) in self.dirty.iter_mut().zip(&fading) {
            *d |= *f && slow;
        }
        for (t, f) in self.fading_until.iter_mut().zip(&fading) {
            // keep the final lighting pass pending until a slow tick has served it
            if *f && *t <= time && !slow {
                *t = time + 1e-3;
            }
        }
        self.last_time = time;
        (self.rects(&fading), self.rects(&self.dirty))
    }

    /// Cover the marked tiles with few rectangles.
    fn rects(&self, on: &[bool]) -> Vec<[u32; 4]> {
        let mut out: Vec<[usize; 4]> = Vec::new();
        for r in 0..self.rows {
            let mut c = 0;
            while c < self.cols {
                if !on[r * self.cols + c] {
                    c += 1;
                    continue;
                }
                let start = c;
                while c < self.cols && on[r * self.cols + c] {
                    c += 1;
                }
                match out.iter_mut().find(|q| q[0] == start && q[2] == c && q[3] == r) {
                    Some(q) => q[3] = r + 1,
                    None => out.push([start, r, c, r + 1]),
                }
            }
        }
        let t = TILE as u32;
        out.iter()
            .map(|q| {
                let (x, y) = (q[0] as u32 * t, q[1] as u32 * t);
                [x, y, (q[2] as u32 * t).min(self.size.0) - x, (q[3] as u32 * t).min(self.size.1) - y]
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decal(x: f32, y: f32, kind: f32) -> Inst {
        Inst { a: [x, y, 10.0, 10.0], b: [0.0, kind, 0.0, 0.0], c: [0.0; 4] }
    }

    #[test]
    fn untouched_screen_costs_nothing() {
        let mut t = Tiles::new(1920, 1080);
        assert_eq!(t.update(0.1, 32.0, &[], &[]), (vec![], vec![]));
        assert!(!t.busy(0.1));
    }

    #[test]
    fn cold_marks_are_lit_once_and_hot_ones_until_they_fade() {
        let mut t = Tiles::new(1920, 1080);
        let (fade, light) = t.update(0.1, 32.0, &[decal(500.0, 500.0, 0.0)], &[]);
        assert!(fade.is_empty() && light.len() == 1);
        assert!(t.update(0.2, 32.0, &[], &[]).1.is_empty());
        t.update(0.3, 32.0, &[decal(500.0, 500.0, 3.0)], &[]);
        assert!(t.busy(5.0));
        assert!(!t.update(5.0, 32.0, &[], &[]).1.is_empty());
        t.update(6.4, 32.0, &[], &[]);
        assert!(!t.busy(6.5) && t.update(6.5, 32.0, &[], &[]).1.is_empty());
    }

    #[test]
    fn rectangles_stay_inside_the_screen() {
        let mut t = Tiles::new(1366, 768);
        let light = Light { p: [1360.0, 760.0, 1.0, 99.0], c: [1.0; 4] };
        for r in t.update(0.1, 32.0, &[decal(-50.0, 900.0, 3.0)], &[light]).1 {
            assert!(r[2] > 0 && r[3] > 0 && r[0] + r[2] <= 1366 && r[1] + r[3] <= 768, "{r:?}");
        }
    }
}
