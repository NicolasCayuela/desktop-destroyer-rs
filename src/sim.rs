//! Game logic: the nine tools, everything that flies, burns or crawls, and the marks they leave.

use crate::gpu::{Image, Inst, Light};
use crate::rng::Rng;
use crate::synth::{Loop, Sfx};
use std::f32::consts::{PI, TAU};

/// Period of the original game's timer; rates below are expressed relative to it.
const TICK: f32 = 0.055;
const MAX_PARTICLES: usize = 3000;
const MAX_TERMITES: usize = 200;

pub const HAMMER: usize = 0;
pub const CHAINSAW: usize = 1;
pub const MACHINE_GUN: usize = 2;
pub const FLAME: usize = 3;
pub const COLOR: usize = 4;
pub const PHASER: usize = 5;
pub const STAMP: usize = 6;
pub const TERMITE: usize = 7;
pub const WASH: usize = 8;
pub const ANVIL: usize = 9;
pub const PIE: usize = 10;
pub const BLACK_HOLE: usize = 11;
pub const DUCK: usize = 12;
pub const PAW: usize = 13;
pub const MAGNET: usize = 14;
pub const COFFEE: usize = 15;
pub const PLUNGER: usize = 16;
pub const BOWLING: usize = 17;
pub const TOOLS: usize = 18;

/// A tool and where to draw it.
pub type Placed = (usize, Inst);

const DUCK_FUSE: f32 = 1.6;

/// Quad covering each tool and its shadow, in units around the cursor (x0, y0, x1, y1), y up.
pub const TOOL_RECT: [[f32; 4]; TOOLS] = [
    [-1.5, -5.8, 9.2, 6.2],
    [-1.8, -4.2, 9.6, 3.0],
    [-1.0, -9.2, 9.4, 1.8],
    [2.0, -11.6, 11.2, -2.2],
    [2.0, -11.6, 11.2, -2.2],
    [-0.2, -8.4, 8.6, 0.6],
    [-2.0, -4.2, 4.6, 4.8],
    [-1.4, -6.6, 6.8, 1.4],
    [0.2, -10.0, 9.8, 0.0],
    [-3.2, -3.4, 4.0, 2.2],
    [-2.6, -4.4, 4.2, 3.2],
    [-1.6, -1.6, 1.6, 1.6],
    [-1.9, -2.9, 3.0, 2.0],
    [-1.4, -8.2, 8.0, 1.4],
    [-1.2, -6.4, 5.8, 1.4],
    [-0.4, -1.8, 4.6, 3.6],
    [-1.7, -8.2, 8.2, 1.7],
    [-1.3, -2.8, 2.6, 1.3],
];

const PAINTS: [[f32; 3]; 8] = [
    [0.93, 0.03, 0.05],
    [0.04, 0.80, 0.10],
    [0.05, 0.10, 0.95],
    [1.00, 0.92, 0.05],
    [0.58, 0.05, 0.98],
    [0.05, 0.92, 0.98],
    [1.00, 0.55, 0.04],
    [1.00, 0.40, 0.75],
];
const INKS: [[f32; 3]; 5] =
    [[0.85, 0.05, 0.08], [0.10, 0.22, 0.80], [0.05, 0.55, 0.18], [0.55, 0.10, 0.70], [0.85, 0.35, 0.02]];

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Shard = 0,
    Splinter = 1,
    Shell = 2,
    Fire = 3,
    Paint = 4,
    Termite = 5,
    Smoke = 6,
    Spark = 7,
    Flash = 8,
    Beam = 9,
    Water = 10,
    Glow = 11,
    Chunk = 12,
    Drip = 13,
}

#[derive(Clone, Copy)]
struct Particle {
    kind: Kind,
    /// Pixels; z in units above the screen.
    pos: [f32; 3],
    vel: [f32; 3],
    gravity: f32,
    size: f32,
    grow: f32,
    rot: f32,
    spin: f32,
    seed: f32,
    age: f32,
    life: f32,
    color: [f32; 4],
    timer: f32,
    /// Fire that has landed, or paint colour index.
    flag: usize,
}

/// Objects that live on after the click.
#[derive(Clone, Copy, PartialEq)]
enum PropKind {
    Duck,
    Ball,
}
#[derive(Clone, Copy)]
struct Prop {
    kind: PropKind,
    pos: [f32; 2],
    vel: [f32; 2],
    age: f32,
    roll: [f32; 2],
    travelled: f32,
}

struct Termite {
    pos: [f32; 2],
    heading: f32,
    turn: f32,
    timer: f32,
    dig: f32,
    walk: f32,
}

#[derive(Clone, Copy, Default)]
pub struct Input {
    pub mouse: [f32; 2],
    pub left: bool,
}

pub struct Sim {
    pub w: f32,
    pub h: f32,
    /// Pixels per unit (one unit was a 32-pixel cell in the original).
    pub u: f32,
    pub tool: usize,
    pub time: f32,
    rng: Rng,
    /// Colours for debris, at 1/4 resolution.
    colors: Vec<[u8; 3]>,
    colors_w: usize,
    /// Brightness of the damaged screen at 1/8 resolution; picks the smash sound.
    lum: Vec<f32>,
    lum_w: usize,
    particles: Vec<Particle>,
    termites: Vec<Termite>,
    was_left: bool,
    last: [f32; 2],
    press: f32,
    clock: f32,
    cooldown: f32,
    firing: f32,
    anim: f32,
    motif: usize,
    props: Vec<Prop>,
    /// Seconds since a scripted gesture (anvil, pie, paw...) began; None when the hand is free.
    gesture: Option<f32>,
    /// Where the gesture was started, in pixels.
    target: [f32; 2],
    lift: f32,
    hidden: bool,
    hand: [f32; 2],
    speed: [f32; 2],
    hole: f32,
    hole_open: bool,
    hole_at: [f32; 2],
    zap: ([f32; 2], f32),
    blast: ([f32; 2], f32),
    shake: f32,
    /// Outputs, drained by the host every frame.
    pub decals: Vec<Inst>,
    pub sfx: Vec<(Sfx, f32, f32)>,
    /// Wanted (volume, pan) of each looping sound.
    pub loops: [(f32, f32); Loop::COUNT],
}

impl Sim {
    pub fn new(screen: &Image, seed: u32) -> Self {
        let (w, h) = (screen.w as usize, screen.h as usize);
        let lum_w = w.div_ceil(8);
        let mut lum = Vec::with_capacity(lum_w * h.div_ceil(8));
        for y in (0..h).step_by(8) {
            for x in (0..w).step_by(8) {
                let i = (y * w + x) * 4;
                lum.push(screen.px[i..i + 3].iter().map(|&v| v as f32).sum::<f32>() / 765.0);
            }
        }
        let mut colors = Vec::with_capacity(w.div_ceil(4) * h.div_ceil(4));
        for y in (0..h).step_by(4) {
            for x in (0..w).step_by(4) {
                let i = (y * w + x) * 4;
                colors.push([screen.px[i], screen.px[i + 1], screen.px[i + 2]]);
            }
        }
        Self {
            w: w as f32,
            h: h as f32,
            u: 32.0 * (h as f32 / 1000.0).max(1.0),
            tool: HAMMER,
            time: 0.0,
            rng: Rng::new(seed),
            colors,
            colors_w: w.div_ceil(4),
            lum,
            lum_w,
            particles: Vec::new(),
            termites: Vec::new(),
            was_left: false,
            last: [0.0; 2],
            press: 0.0,
            clock: 0.0,
            cooldown: 0.0,
            firing: 0.0,
            anim: 0.0,
            motif: 0,
            props: Vec::new(),
            gesture: None,
            target: [0.0; 2],
            lift: 0.0,
            hidden: false,
            hand: [0.0; 2],
            speed: [0.0; 2],
            hole: 0.0,
            hole_open: false,
            hole_at: [0.0; 2],
            zap: ([0.0; 2], 0.0),
            blast: ([0.0; 2], 0.0),
            shake: 0.0,
            decals: Vec::new(),
            sfx: Vec::new(),
            loops: [(0.0, 0.0); Loop::COUNT],
        }
    }

    pub fn select(&mut self, tool: usize) {
        self.tool = tool;
        self.press = 0.0;
        self.cooldown = 0.0;
        self.firing = 0.0;
        self.gesture = None;
        self.lift = 0.0;
        self.hidden = false;
        self.hand = [0.0; 2];
        self.hole_open = false;
        // a button still held from the menu must not fire the new tool
        self.was_left = true;
    }

    pub fn termite_positions(&self) -> Vec<[f32; 2]> {
        self.termites.iter().map(|t| t.pos).collect()
    }

    fn pan(&self, x: f32) -> f32 {
        ((x / self.w - 0.5) * 1.6).clamp(-1.0, 1.0)
    }
    fn play(&mut self, s: Sfx, vol: f32, x: f32) {
        let p = self.pan(x);
        self.sfx.push((s, vol, p));
    }
    fn hold(&mut self, l: Loop, vol: f32, x: f32) {
        self.loops[l as usize] = (vol, self.pan(x));
    }
    fn pixel(&self, x: f32, y: f32) -> [f32; 4] {
        let gx = ((x.max(0.0) / 4.0) as usize).min(self.colors_w - 1);
        let gy = ((y.max(0.0) / 4.0) as usize).min(self.colors.len() / self.colors_w - 1);
        let c = self.colors[gy * self.colors_w + gx].map(|v| v as f32 / 255.0);
        [c[0], c[1], c[2], 1.0]
    }

    // Marks -----------------------------------------------------------------

    fn mark(&mut self, kind: u32, x: f32, y: f32, half: [f32; 2], rot: f32, c: [f32; 4]) {
        let seed = self.rng.f();
        let u = self.u;
        self.decals.push(Inst { a: [x, y, half[0] * u, half[1] * u], b: [rot, kind as f32, seed, 0.0], c });
    }
    /// Pull the remembered brightness towards `v` in a disc.
    fn tint(&mut self, x: f32, y: f32, r: f32, v: Option<f32>, amount: f32) {
        let (cx, cy, r) = (x / 8.0, y / 8.0, (r * self.u / 8.0).max(1.0));
        let rows = self.lum.len() / self.lum_w;
        for gy in (cy - r).max(0.0) as usize..((cy + r + 1.0).max(0.0) as usize).min(rows) {
            for gx in (cx - r).max(0.0) as usize..((cx + r + 1.0).max(0.0) as usize).min(self.lum_w) {
                if (gx as f32 - cx).hypot(gy as f32 - cy) <= r {
                    let goal = v.unwrap_or_else(|| {
                        let p = self.pixel(gx as f32 * 8.0, gy as f32 * 8.0);
                        (p[0] + p[1] + p[2]) / 3.0
                    });
                    let l = &mut self.lum[gy * self.lum_w + gx];
                    *l += (goal - *l) * amount;
                }
            }
        }
    }
    fn brightness(&self, x: f32, y: f32) -> f32 {
        let (mut sum, mut n) = (0.0, 0.0);
        let rows = self.lum.len() / self.lum_w;
        for dy in -2..=2i32 {
            for dx in -2..=2i32 {
                let gx = ((x / 8.0) as i32 + dx).clamp(0, self.lum_w as i32 - 1) as usize;
                let gy = ((y / 8.0) as i32 + dy).clamp(0, rows as i32 - 1) as usize;
                sum += self.lum[gy * self.lum_w + gx];
                n += 1.0;
            }
        }
        sum / n
    }

    /// Grow one branching crack out of the impact.
    fn crack(&mut self, x: f32, y: f32, angle: f32, len: f32, width: f32, depth: u32) {
        let (mut x, mut y, mut a, mut left) = (x, y, angle, len);
        while left > 0.0 {
            let step = self.rng.range(0.16, 0.34).min(left + 0.05);
            a += self.rng.s() * 0.62;
            let w = width * (0.35 + 0.65 * left / len);
            let (nx, ny) = (x + a.cos() * step * self.u, y + a.sin() * step * self.u);
            let half = [step * 0.5 + w * 0.7, (w * 2.4).max(1.6 / self.u)];
            self.mark(0, (x + nx) / 2.0, (y + ny) / 2.0, half, a, [w.max(0.8 / self.u), 0.16, 0.8, 0.0]);
            (x, y) = (nx, ny);
            left -= step;
            if depth > 0 && self.rng.f() < 0.42 {
                let side = if self.rng.f() < 0.5 { 1.0 } else { -1.0 };
                let da = side * self.rng.range(0.5, 1.15);
                let sub = left * self.rng.range(0.4, 0.8);
                self.crack(x, y, a + da, sub, w * 0.75, depth - 1);
            }
        }
    }

    fn kill_termites(&mut self, x: f32, y: f32, reach: f32) {
        let r = reach * self.u;
        let mut i = 0;
        while i < self.termites.len() {
            let p = self.termites[i].pos;
            if (p[0] - x).hypot(p[1] - y) < r {
                self.termites.swap_remove(i);
                let s = self.rng.range(1.0, 1.35);
                let a = self.rng.f() * TAU;
                self.mark(8, p[0], p[1], [s, s], a, [0.0; 4]);
                self.tint(p[0], p[1], 0.7, Some(0.2), 0.7);
                self.play(Sfx::Squish, 0.9, p[0]);
                for _ in 0..9 {
                    let (a, v) = (self.rng.f() * TAU, self.rng.range(2.0, 9.0));
                    let z = self.rng.range(2.0, 6.0);
                    let size = self.rng.range(0.05, 0.12);
                    let mut d = self.spawn(Kind::Paint, [p[0], p[1], 0.2], 0.5, size);
                    d.vel = [a.cos() * v, a.sin() * v, z];
                    d.color = [0.6, 0.01, 0.01, 1.0];
                    d.gravity = 14.0;
                    d.flag = usize::MAX;
                    self.push(d);
                }
            } else {
                i += 1;
            }
        }
    }

    // Particles -------------------------------------------------------------

    fn spawn(&mut self, kind: Kind, pos: [f32; 3], life: f32, size: f32) -> Particle {
        Particle {
            kind,
            pos,
            vel: [0.0; 3],
            gravity: 0.0,
            size,
            grow: 0.0,
            rot: self.rng.f() * TAU,
            spin: 0.0,
            seed: self.rng.f(),
            age: 0.0,
            life,
            color: [1.0; 4],
            timer: 0.0,
            flag: 0,
        }
    }
    fn push(&mut self, p: Particle) {
        if self.particles.len() < MAX_PARTICLES {
            self.particles.push(p);
        }
    }

    /// Debris follows the original arc: a random kick, then falling off the bottom of the screen.
    fn debris(&mut self, kind: Kind, x: f32, y: f32, size: f32) {
        let j = self.u * 0.5;
        let pos = [x + self.rng.s() * j, y + self.rng.s() * j, self.rng.range(0.2, 1.2)];
        let mut p = self.spawn(kind, pos, 6.0, size);
        p.vel = [self.rng.s() / TICK, self.rng.s() / TICK, self.rng.range(0.0, 5.0)];
        p.spin = self.rng.s() * 14.0;
        p.color = self.pixel(p.pos[0], p.pos[1]);
        self.push(p);
    }

    fn update_particles(&mut self, dt: f32) {
        let u = self.u;
        let mut i = 0;
        let mut burning = 0.0f32;
        let mut fire_x = 0.0;
        while i < self.particles.len() {
            let mut p = self.particles[i];
            p.age += dt;
            p.pos[0] += p.vel[0] * u * dt;
            p.pos[1] += p.vel[1] * u * dt;
            p.pos[2] = (p.pos[2] + p.vel[2] * dt).max(0.0);
            p.size += p.grow * dt;
            p.rot += p.spin * dt;
            let mut dead = p.age >= p.life;
            match p.kind {
                Kind::Shard if p.flag == 1 => {} // orbiting the black hole
                Kind::Shard | Kind::Splinter | Kind::Shell | Kind::Chunk => {
                    p.vel[1] += 0.2 / (TICK * TICK) * dt;
                    p.vel[2] -= 4.0 * dt;
                    if p.pos[1] > self.h + u {
                        dead = true;
                        if p.kind == Kind::Shell {
                            let k = self.rng.below(9) as u8;
                            let v = self.rng.range(0.25, 0.45);
                            self.play(Sfx::Shell(k), v, p.pos[0]);
                        }
                    }
                }
                Kind::Fire if p.flag == 0 => {
                    if dead {
                        // the flame lands and spreads around the target
                        dead = false;
                        p.flag = 1;
                        p.pos[0] += self.rng.s() * self.rng.f() * 3.2 * u;
                        p.pos[1] += self.rng.s() * self.rng.f() * 3.2 * u;
                        p.pos[2] = 0.3;
                        p.vel = [self.rng.s() * 0.8, self.rng.s() * 0.8, 0.0];
                        p.age = 0.0;
                        p.life = self.rng.range(1.0, 2.6);
                        p.size = self.rng.range(0.65, 1.1);
                        p.grow = -0.1;
                        p.rot = 0.0;
                        p.spin = 0.0;
                        self.kill_termites(p.pos[0], p.pos[1], 1.2);
                    }
                }
                Kind::Fire => {
                    burning += 1.0;
                    fire_x += p.pos[0];
                    p.vel[0] += self.rng.s() * 12.0 * dt;
                    p.vel[1] += self.rng.s() * 12.0 * dt;
                    p.timer -= dt;
                    if p.timer <= 0.0 && p.age < p.life * 0.8 {
                        p.timer = self.rng.range(0.12, 0.3);
                        let (x, y) = (p.pos[0] + self.rng.s() * 0.4 * u, p.pos[1] + (self.rng.s() * 0.4 + 0.45) * u);
                        let s = self.rng.range(0.5, 1.0) * p.size * 1.15;
                        let a = self.rng.f() * TAU;
                        self.mark(3, x, y, [s, s], a, [0.9, 0.0, 0.0, 0.0]);
                        self.tint(x, y, 0.5, Some(0.04), 0.5);
                        self.kill_termites(p.pos[0], p.pos[1], 1.0);
                        if self.rng.f() < 0.35 {
                            let life = self.rng.range(0.9, 1.8);
                            let mut s = self.spawn(Kind::Smoke, [p.pos[0], p.pos[1] - u * 0.6, 1.5], life, 0.5);
                            s.vel = [self.rng.s() * 0.6, -self.rng.range(1.5, 3.0), 0.5];
                            s.grow = 0.9;
                            s.spin = self.rng.s();
                            s.color = [0.10, 0.09, 0.09, 0.30];
                            self.push(s);
                        }
                        if self.rng.f() < 0.5 {
                            let life = self.rng.range(0.4, 1.0);
                            let mut s = self.spawn(Kind::Spark, p.pos, life, 0.05);
                            s.vel = [self.rng.s() * 2.0, -self.rng.range(2.0, 6.0), 1.0];
                            s.color = [1.0, 0.55, 0.1, 1.0];
                            self.push(s);
                        }
                    }
                }
                Kind::Paint if p.flag == usize::MAX => p.vel[2] -= p.gravity * dt,
                Kind::Paint => {
                    // lob towards the target
                    let k = p.age / p.life;
                    p.pos[2] = 0.9 + 1.6 * (k * PI).sin() - 0.7 * k;
                    if dead {
                        let r = self.rng.range(2.4, 3.0);
                        let c = PAINTS[p.flag];
                        self.mark(4, p.pos[0], p.pos[1], [r, r], 0.0, [c[0], c[1], c[2], 1.0]);
                        self.tint(p.pos[0], p.pos[1], r * 0.7, Some((c[0] + c[1] + c[2]) / 3.0), 1.0);
                        self.kill_termites(p.pos[0], p.pos[1], 1.7);
                        self.play(Sfx::Splat, 0.9, p.pos[0]);
                        for _ in 0..14 {
                            let (a, v) = (self.rng.f() * TAU, self.rng.range(4.0, 13.0));
                            let z = self.rng.range(1.0, 5.0);
                            let size = self.rng.range(0.05, 0.16);
                            let mut d = self.spawn(Kind::Paint, [p.pos[0], p.pos[1], 0.3], 0.4, size);
                            d.vel = [a.cos() * v, a.sin() * v, z];
                            d.gravity = 16.0;
                            d.color = p.color;
                            d.flag = usize::MAX;
                            self.push(d);
                        }
                    }
                }
                Kind::Drip => {
                    p.vel[1] *= (-0.35 * dt).exp();
                    p.timer += p.vel[1] * dt;
                    if p.timer > 0.09 {
                        p.timer = 0.0;
                        let r = p.size * 1.3;
                        self.mark(13, p.pos[0], p.pos[1], [r, r * 1.8], 0.0, [1.0, 0.0, 0.0, 0.0]);
                    }
                }
                Kind::Spark => p.vel[1] += 6.0 * dt,
                Kind::Water => p.vel[1] += 22.0 * dt,
                _ => {}
            }
            if self.hole > 0.2 && !matches!(p.kind, Kind::Glow | Kind::Flash | Kind::Beam) {
                let d = [(self.hole_at[0] - p.pos[0]) / u, (self.hole_at[1] - p.pos[1]) / u];
                let r = d[0].hypot(d[1]).max(0.3);
                let pull = 160.0 * self.hole / (r * r + 1.0) * dt;
                for k in 0..2 {
                    p.vel[k] = p.vel[k] * (1.0 - 1.2 * dt) + d[k] / r * pull;
                }
                dead |= r < self.hole * 0.9;
            }
            if dead || p.size <= 0.0 {
                self.particles.swap_remove(i);
            } else {
                self.particles[i] = p;
                i += 1;
            }
        }
        if burning > 0.0 {
            self.hold(Loop::Fire, (0.25 + burning * 0.02).min(0.8), fire_x / burning);
        }
    }

    fn update_termites(&mut self, dt: f32) {
        let u = self.u;
        for i in 0..self.termites.len() {
            let mut t = Termite { ..self.termites[i] };
            t.timer -= dt;
            if t.timer <= 0.0 {
                t.timer = self.rng.range(0.3, 1.3);
                t.turn = self.rng.s() * 3.2;
            }
            t.heading += t.turn * dt;
            // steer back inside when reaching a border
            let m = 0.8 * u;
            if t.pos[0] < m || t.pos[0] > self.w - m || t.pos[1] < m || t.pos[1] > self.h - m {
                let want = (self.h / 2.0 - t.pos[1]).atan2(self.w / 2.0 - t.pos[0]);
                let d = (want - t.heading + PI).rem_euclid(TAU) - PI;
                t.heading += d * (6.0 * dt).min(1.0);
            }
            let speed = 1.25 + 0.5 * (self.time * 3.0 + i as f32).sin();
            t.pos[0] = (t.pos[0] + t.heading.cos() * speed * u * dt).clamp(0.0, self.w);
            t.pos[1] = (t.pos[1] + t.heading.sin() * speed * u * dt).clamp(0.0, self.h);
            t.walk += speed * dt * 11.0;
            t.dig += speed * dt;
            if t.dig > 0.07 {
                t.dig = 0.0;
                let s = self.rng.range(0.12, 0.2);
                let (x, y) = (t.pos[0] + self.rng.s() * 0.05 * u, t.pos[1] + self.rng.s() * 0.05 * u);
                self.mark(7, x, y, [s, s], 0.0, [0.0; 4]);
                self.tint(x, y, 0.15, Some(0.05), 0.3);
            }
            self.termites[i] = t;
        }
        if !self.termites.is_empty() {
            let n = self.termites.len() as f32;
            let x = self.termites.iter().map(|t| t.pos[0]).sum::<f32>() / n;
            self.hold(Loop::Termite, (0.10 + 0.03 * n).min(0.4), x);
        }
    }

    // Tools -----------------------------------------------------------------

    /// Number of events of period `every` elapsed during this step while the trigger is held.
    fn ticks(&mut self, dt: f32, every: f32) -> usize {
        self.clock += dt;
        let n = (self.clock / every) as usize;
        self.clock -= n as f32 * every;
        n
    }

    /// Advance the whole game. `active` is false while the menu is open.
    pub fn step(&mut self, dt: f32, input: Input, active: bool) {
        self.time += dt;
        self.anim += dt;
        self.loops = [(0.0, 0.0); Loop::COUNT];
        if active {
            self.use_tool(dt, input);
            self.was_left = input.left;
            self.last = input.mouse;
        }
        self.update_particles(dt);
        self.update_termites(dt);
        self.update_props(dt);
        self.update_hole(dt, input.mouse);
        self.shake = (self.shake - dt * 2.6).max(0.0);
        self.zap.1 = (self.zap.1 - dt * 6.0).max(0.0);
        self.blast.1 = (self.blast.1 - dt * 3.0).max(0.0);
    }

    /// False when the next frame would look exactly like the last one.
    pub fn moving(&self) -> bool {
        let animated = matches!(self.tool, CHAINSAW | BLACK_HOLE | DUCK | TERMITE);
        animated
            || !self.particles.is_empty()
            || !self.termites.is_empty()
            || !self.props.is_empty()
            || !self.decals.is_empty()
            || self.was_left
            || self.gesture.is_some()
            || self.press > 0.002
            || self.firing + self.hole + self.shake + self.zap.1 + self.blast.1 > 0.0
            || self.cooldown > 0.0
    }

    fn cracks(&mut self, x: f32, y: f32, n: usize, len: (f32, f32), width: f32) {
        let start = self.rng.f() * TAU;
        for i in 0..n {
            let a = start + (i as f32 + self.rng.s() * 0.3) / n as f32 * TAU;
            let l = self.rng.range(len.0, len.1);
            self.crack(x, y, a, l, width, 2);
        }
    }
    fn sparks(&mut self, x: f32, y: f32, n: usize, speed: f32, color: [f32; 4]) {
        for _ in 0..n {
            let life = self.rng.range(0.2, 0.7);
            let mut p = self.spawn(Kind::Spark, [x, y, 0.3], life, 0.06);
            let (a, v) = (self.rng.f() * TAU, self.rng.range(0.2, 1.0) * speed);
            p.vel = [a.cos() * v, a.sin() * v, 2.0];
            p.rot = a;
            p.color = color;
            self.push(p);
        }
    }

    fn explode(&mut self, x: f32, y: f32) {
        let u = self.u;
        self.play(Sfx::Boom, 1.0, x);
        self.shake = 1.0;
        self.blast = ([x, y], 1.0);
        self.kill_termites(x, y, 4.5);
        self.mark(15, x, y, [3.0, 3.0], 0.0, [0.45, 0.9, 0.0, 0.0]);
        for _ in 0..12 {
            let (a, d) = (self.rng.f() * TAU, self.rng.f() * 2.2 * u);
            let s = self.rng.range(0.9, 1.7);
            self.mark(3, x + a.cos() * d, y + a.sin() * d, [s, s], a, [1.0, 0.0, 0.0, 0.0]);
        }
        self.cracks(x, y, 12, (2.5, 5.0), 0.06);
        self.tint(x, y, 2.6, Some(0.03), 0.9);
        for _ in 0..45 {
            let s = self.rng.range(0.12, 0.42);
            self.debris(Kind::Shard, x, y, s);
        }
        for _ in 0..22 {
            let life = self.rng.range(0.2, 0.55);
            let mut p = self.spawn(Kind::Fire, [x, y, 0.8], life, 0.5);
            let (a, v) = (self.rng.f() * TAU, self.rng.range(2.0, 11.0));
            p.vel = [a.cos() * v, a.sin() * v, 1.0];
            p.grow = 2.6;
            p.spin = self.rng.s() * 5.0;
            self.push(p);
        }
        for _ in 0..12 {
            let life = self.rng.range(1.0, 2.2);
            let mut p = self.spawn(Kind::Smoke, [x, y, 1.5], life, 0.9);
            p.vel = [self.rng.s() * 3.0, self.rng.s() * 2.0 - 1.6, 0.6];
            p.grow = 1.5;
            p.color = [0.13, 0.12, 0.12, 0.45];
            self.push(p);
        }
        let mut f = self.spawn(Kind::Flash, [x, y, 1.0], 0.13, 5.0);
        f.grow = 12.0;
        self.push(f);
        for _ in 0..16 {
            // what is left of the duck
            let s = self.rng.range(0.10, 0.26);
            let j = [x, y, 0.6];
            let mut p = self.spawn(Kind::Shard, j, 6.0, s);
            p.vel = [self.rng.s() * 20.0, self.rng.s() * 20.0 - 8.0, 3.0];
            p.spin = self.rng.s() * 14.0;
            p.color = [1.0, 0.80, 0.08, 1.0];
            self.push(p);
        }
        self.sparks(x, y, 30, 22.0, [1.0, 0.6, 0.15, 1.0]);
        for p in self.props.iter_mut().filter(|p| p.kind == PropKind::Duck) {
            if (p.pos[0] - x).hypot(p.pos[1] - y) < 4.5 * u {
                p.age = p.age.max(DUCK_FUSE - 0.12); // chain reaction
            }
        }
    }

    fn update_props(&mut self, dt: f32) {
        let u = self.u;
        let mut i = 0;
        while i < self.props.len() {
            let mut p = self.props[i];
            p.age += dt;
            let gone;
            match p.kind {
                PropKind::Duck => {
                    if self.rng.f() < dt * 40.0 {
                        self.sparks(p.pos[0] - 0.08 * u, p.pos[1] - 1.5 * u, 1, 5.0, [1.0, 0.7, 0.2, 1.0]);
                    }
                    gone = p.age >= DUCK_FUSE;
                }
                PropKind::Ball => {
                    let v = p.vel[0].hypot(p.vel[1]);
                    let slow = v < 3.0 || p.age > 7.0;
                    if slow {
                        p.vel[1] += 60.0 * dt; // it finally drops out of the picture
                    } else {
                        let k = (-0.28 * dt).exp();
                        p.vel = [p.vel[0] * k, p.vel[1] * k];
                    }
                    for k in 0..2 {
                        p.pos[k] += p.vel[k] * u * dt;
                        p.roll[k] += p.vel[k] / 1.05 * dt;
                    }
                    p.travelled += v * dt;
                    if p.travelled > 0.55 && !slow {
                        p.travelled = 0.0;
                        let r = self.rng.range(0.55, 0.8);
                        self.mark(15, p.pos[0], p.pos[1], [r, r], 0.0, [0.16, 0.30, 0.0, 0.0]);
                        self.tint(p.pos[0], p.pos[1], 0.5, Some(0.2), 0.3);
                        let s = self.rng.range(0.06, 0.16);
                        self.debris(Kind::Shard, p.pos[0], p.pos[1], s);
                        self.kill_termites(p.pos[0], p.pos[1], 1.4);
                    }
                    let edge = [self.w, self.h];
                    for k in 0..2 {
                        let m = 1.05 * u;
                        let out = p.pos[k] < m || p.pos[k] > edge[k] - m;
                        if out && !(slow && k == 1) {
                            p.pos[k] = p.pos[k].clamp(m, edge[k] - m);
                            p.vel[k] = -p.vel[k] * 0.86;
                            let [x, y] = p.pos;
                            self.play(Sfx::Smash(4 + self.motif as u8 % 4), 0.9, x);
                            self.motif += 1;
                            self.shake = self.shake.max(0.45);
                            self.cracks(x, y, 7, (1.0, 2.8), 0.045);
                            for _ in 0..12 {
                                let s = self.rng.range(0.10, 0.3);
                                self.debris(Kind::Shard, x, y, s);
                            }
                        }
                    }
                    gone = p.pos[1] > self.h + 2.0 * u;
                    if !slow {
                        self.hold(Loop::Roll, (v / 18.0).min(0.9), p.pos[0]);
                    }
                }
            }
            if gone {
                self.props.swap_remove(i);
                if p.kind == PropKind::Duck {
                    self.explode(p.pos[0], p.pos[1]);
                }
            } else {
                self.props[i] = p;
                i += 1;
            }
        }
    }

    fn update_hole(&mut self, dt: f32, mouse: [f32; 2]) {
        let u = self.u;
        if self.hole_open {
            self.hole = (self.hole + (3.1 - self.hole) * (1.0 - (-0.9 * dt).exp())).max(0.05);
            let k = 1.0 - (-5.0 * dt).exp();
            for (at, m) in self.hole_at.iter_mut().zip(mouse) {
                *at += (m - *at) * k;
            }
            let [x, y] = self.hole_at;
            self.hold(Loop::Hole, (self.hole * 0.4).min(1.0), x);
            // the screen comes apart and spirals in
            let n = (self.hole * 60.0 * dt + self.rng.f()) as usize;
            for _ in 0..n {
                let (a, r) = (self.rng.f() * TAU, self.hole * self.rng.range(1.8, 3.6));
                let pos = [x + a.cos() * r * u, y + a.sin() * r * u, 0.4];
                let s = self.rng.range(0.07, 0.26);
                let mut p = self.spawn(Kind::Shard, pos, 3.0, s);
                p.vel = [-a.sin() * 8.0, a.cos() * 8.0, 0.0];
                p.spin = self.rng.s() * 12.0;
                p.color = self.pixel(pos[0], pos[1]);
                p.flag = 1;
                self.push(p);
                if self.rng.f() < 0.10 {
                    self.crack(pos[0], pos[1], a + PI, r * 0.35, 0.035, 1);
                }
            }
            let mut i = 0;
            while i < self.termites.len() {
                let t = &mut self.termites[i];
                let d = [x - t.pos[0], y - t.pos[1]];
                let r = (d[0].hypot(d[1]) / u).max(0.2);
                let v = (24.0 * self.hole / (r * r + 1.0)).min(20.0) * dt / r;
                t.pos = [t.pos[0] + d[0] * v, t.pos[1] + d[1] * v];
                if r < self.hole * 0.8 {
                    self.termites.swap_remove(i);
                } else {
                    i += 1;
                }
            }
        } else if self.hole > 0.0 {
            let before = self.hole;
            self.hole = (self.hole - dt * 9.0).max(0.0);
            if self.hole == 0.0 {
                let [x, y] = self.hole_at;
                let r = self.target[0]; // radius when the button was released
                self.mark(11, x, y, [r * 1.7, r * 1.7], 0.0, [0.0; 4]);
                self.tint(x, y, r * 1.1, Some(0.0), 1.0);
                self.cracks(x, y, 9, (r * 1.2, r * 2.0), 0.045);
                self.shake = self.shake.max(0.3 * r);
                let mut g = self.spawn(Kind::Glow, [x, y, 0.3], 0.25, r * 2.5);
                g.color = [1.0, 0.75, 0.5, 1.0];
                self.push(g);
                for _ in 0..(r * 14.0) as usize {
                    let s = self.rng.range(0.1, 0.3);
                    self.debris(Kind::Shard, x, y, s);
                }
            } else if before == self.target[0] {
                self.play(Sfx::Collapse, 0.9, self.hole_at[0]);
            }
            self.particles.retain(|p| p.flag != 1 || p.kind != Kind::Shard);
        }
    }

    /// Hand position, height and pose of the tools that play a short scripted move.
    fn gestures(&mut self, dt: f32, x: f32, y: f32, click: bool) {
        let u = self.u;
        let Some(before) = self.gesture else {
            if click {
                self.gesture = Some(0.0);
                self.target = [x, y];
                if self.tool == PAW {
                    self.play(Sfx::Scratch, 0.7, x);
                    if self.rng.f() < 0.35 {
                        self.play(Sfx::Meow, 0.8, x);
                    }
                }
            }
            self.lift = if self.tool == ANVIL { 1.6 + 0.1 * (self.time * 2.0).sin() } else { 0.0 };
            self.press = 0.0;
            self.hand = [0.0; 2];
            return;
        };
        let t = before + dt;
        self.gesture = Some(t);
        let hit = |at: f32| before < at && t >= at;
        let [tx, ty] = self.target;
        let ease = |a: f32, b: f32| { let k = ((t - a) / (b - a)).clamp(0.0, 1.0); k * k * (3.0 - 2.0 * k) };
        match self.tool {
            ANVIL => {
                const FALL: f32 = 0.16;
                self.lift = if t < FALL { 7.0 * (1.0 - (t / FALL).powi(2)) } else { 1.6 * ease(0.5, 0.95) };
                let back = ease(0.5, 0.95);
                self.hand = [(tx - x) * (1.0 - back), (ty - y) * (1.0 - back)];
                if hit(FALL) {
                    self.play(Sfx::Anvil, 1.0, tx);
                    self.shake = 0.8;
                    self.kill_termites(tx, ty, 3.0);
                    self.mark(15, tx, ty, [2.7, 2.3], 0.0, [0.55, 0.45, 0.0, 0.0]);
                    self.cracks(tx, ty, 13, (2.5, 5.5), 0.06);
                    self.tint(tx, ty, 2.0, Some(0.12), 0.7);
                    for _ in 0..42 {
                        let s = self.rng.range(0.12, 0.4);
                        let (ox, oy) = (self.rng.s() * 1.8 * u, self.rng.s() * 1.5 * u);
                        self.debris(Kind::Shard, tx + ox, ty + oy, s);
                    }
                    for _ in 0..8 {
                        let life = self.rng.range(0.5, 1.0);
                        let side = if self.rng.f() < 0.5 { -1.0 } else { 1.0 };
                        let mut p = self.spawn(Kind::Smoke, [tx + side * 1.5 * u, ty + 1.2 * u, 0.5], life, 0.5);
                        p.vel = [side * self.rng.range(1.0, 4.0), self.rng.s(), 0.2];
                        p.grow = 1.4;
                        p.color = [0.55, 0.53, 0.50, 0.25];
                        self.push(p);
                    }
                }
                if t > 0.95 {
                    self.gesture = None;
                }
            }
            PIE => {
                self.press = ease(0.0, 0.12);
                self.hidden = t > 0.17 && t < 0.55;
                if self.hidden || t >= 0.55 {
                    self.press = 0.0;
                } else {
                    self.hand = [tx - x, ty - y];
                }
                if t >= 0.55 {
                    self.hand = [(1.0 - ease(0.55, 0.8)) * 3.0 * u, (1.0 - ease(0.55, 0.8)) * 3.0 * u];
                }
                if hit(0.12) {
                    self.play(Sfx::Pie, 1.0, tx);
                    self.shake = self.shake.max(0.2);
                    self.kill_termites(tx, ty, 2.4);
                    let (r, a) = (self.rng.range(2.6, 3.1), self.rng.f() * TAU);
                    self.mark(14, tx, ty, [r, r], a, [0.0; 4]);
                    self.tint(tx, ty, 2.2, Some(0.95), 1.0);
                    for i in 0..34 {
                        let (a, v) = (self.rng.f() * TAU, self.rng.range(4.0, 17.0));
                        let (life, size) = (self.rng.range(0.25, 0.55), self.rng.range(0.07, 0.24));
                        let mut p = self.spawn(Kind::Paint, [tx, ty, 0.4], life, size);
                        p.vel = [a.cos() * v, a.sin() * v, 3.0];
                        p.gravity = 12.0;
                        p.color = if i == 0 { [0.8, 0.02, 0.03, 1.0] } else { [1.0, 0.96, 0.88, 1.0] };
                        p.flag = usize::MAX;
                        self.push(p);
                    }
                    for _ in 0..12 {
                        let s = self.rng.range(0.10, 0.24);
                        let mut p = self.spawn(Kind::Shard, [tx, ty, 0.6], 6.0, s);
                        p.vel = [self.rng.s() * 14.0, self.rng.s() * 14.0, 2.0];
                        p.spin = self.rng.s() * 12.0;
                        p.color = [0.72, 0.42, 0.16, 1.0];
                        self.push(p);
                    }
                }
                if t > 0.8 {
                    self.gesture = None;
                }
            }
            PAW => {
                const SWIPE: f32 = 0.17;
                let at = |t: f32| {
                    let k = (t / SWIPE).clamp(0.0, 1.0);
                    let k = k * k * (3.0 - 2.0 * k);
                    [tx + (-1.5 + 3.2 * k) * u, ty + (-1.7 + 3.6 * k) * u]
                };
                self.press = if t < SWIPE { 1.0 } else { 1.0 - ease(SWIPE, 0.3) };
                let p = at(t);
                let back = ease(SWIPE + 0.05, 0.42);
                self.hand = [(p[0] - x) * (1.0 - back), (p[1] - y) * (1.0 - back)];
                if before < SWIPE {
                    let q = at(before);
                    let d = (p[0] - q[0]).hypot(p[1] - q[1]);
                    let a = (p[1] - q[1]).atan2(p[0] - q[0]);
                    let (mx, my) = ((p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0);
                    for i in 0..4 {
                        let k = (i as f32 - 1.5) * 0.54 * u;
                        let (cx, cy) = (mx - 0.25 * u + 0.707 * k, my - 0.25 * u - 0.707 * k);
                        let w = 0.050;
                        self.mark(9, cx, cy, [d / 2.0 / u + w * 2.4, w * 2.4], a, [w, 0.3, 0.0, 0.0]);
                        let s = self.rng.range(0.08, 0.18);
                        self.debris(Kind::Splinter, cx, cy, s);
                    }
                    self.kill_termites(p[0], p[1], 1.4);
                }
                if t > 0.42 {
                    self.gesture = None;
                }
            }
            _ => self.gesture = None,
        }
    }

    pub fn shake(&self) -> [f32; 2] {
        let a = self.shake * self.shake * 0.45 * self.u;
        [(self.time * 97.0).sin() * a, (self.time * 83.0).cos() * a]
    }
    /// Image distortion around the black hole or the magnet, see `Frame::warp`.
    pub fn warp(&self, mouse: [f32; 2]) -> [f32; 4] {
        if self.hole > 0.0 {
            [self.hole_at[0], self.hole_at[1], self.hole * self.u, 1.0]
        } else if self.tool == MAGNET && self.press > 0.01 {
            [mouse[0], mouse[1], self.press * 4.2 * self.u, 2.0]
        } else {
            [0.0; 4]
        }
    }

    fn use_tool(&mut self, dt: f32, input: Input) {
        let [x, y] = input.mouse;
        let u = self.u;
        let click = input.left && !self.was_left;
        let release = !input.left && self.was_left;
        if click {
            self.clock = 0.0;
            self.last = input.mouse;
        }
        let first = click as usize;
        let goal = if input.left { 1.0 } else { 0.0 };
        let speed = if self.tool == HAMMER && input.left { 40.0 } else { 16.0 };
        self.press += (goal - self.press) * (1.0 - (-speed * dt).exp());
        self.cooldown -= dt;
        self.firing = (self.firing - dt / 0.3).max(0.0);
        if dt > 0.0 {
            let k = 1.0 - (-18.0 * dt).exp();
            for i in 0..2 {
                self.speed[i] += ((input.mouse[i] - self.last[i]) / u / dt - self.speed[i]) * k;
            }
        }
        match self.tool {
            ANVIL | PIE | PAW => self.gestures(dt, x, y, click),
            BLACK_HOLE => {
                if click && self.hole == 0.0 {
                    self.hole_open = true;
                    self.hole_at = [x, y];
                }
                if !input.left && self.hole_open {
                    self.hole_open = false;
                    self.target[0] = self.hole;
                }
            }
            DUCK if click && self.props.len() < 16 => {
                self.play(Sfx::Squeak, 0.7, x);
                self.props.push(Prop { kind: PropKind::Duck, pos: [x, y], vel: [0.0; 2], age: 0.0, roll: [0.0; 2], travelled: 0.0 });
            }
            MAGNET if input.left => {
                self.hold(Loop::Magnet, 0.8, x);
                for _ in 0..first + self.ticks(dt, 0.04) {
                    let r = self.rng.range(3.0, 4.6);
                    let (ox, oy) = (self.rng.s() * 0.6 * u, self.rng.s() * 0.6 * u);
                    self.mark(12, x + ox, y + oy, [r, r], 0.0, [0.13, self.time * 0.35, 0.0, 0.0]);
                }
            }
            COFFEE => {
                if input.left && self.press > 0.75 {
                    self.hold(Loop::Pour, 0.8, x);
                    for _ in 0..self.ticks(dt, 0.012) {
                        let (sx, sy) = (x + 0.42 * u, y - 1.25 * u);
                        let size = self.rng.range(0.09, 0.15);
                        let sx = sx + self.rng.f() * 0.08 * u;
                        let mut p = self.spawn(Kind::Paint, [sx, sy, 0.8], 0.13, size);
                        p.vel = [-0.42 / 0.13, 1.25 / 0.13, -4.0];
                        p.color = [0.20, 0.09, 0.03, 1.0];
                        p.flag = usize::MAX;
                        self.push(p);
                    }
                    self.cooldown = self.cooldown.max(0.0);
                    if self.rng.f() < dt * 9.0 {
                        let r = self.rng.range(0.8, 1.5);
                        let (ox, oy) = (self.rng.s() * 0.7 * u, self.rng.s() * 0.5 * u);
                        self.mark(13, x + ox, y + oy, [r, r], 0.0, [0.0; 4]);
                        self.tint(x + ox, y + oy, r * 0.7, Some(0.12), 0.7);
                        self.kill_termites(x, y, 1.4);
                    }
                    if self.rng.f() < dt * 7.0 {
                        let (life, size) = (self.rng.range(1.2, 3.4), self.rng.range(0.09, 0.17));
                        let dx = self.rng.s() * u;
                        let mut p = self.spawn(Kind::Drip, [x + dx, y + 0.3 * u, 0.12], life, size);
                        p.vel = [0.0, self.rng.range(1.2, 3.8), 0.0];
                        p.color = [0.16, 0.07, 0.02, 1.0];
                        self.push(p);
                    }
                    if self.rng.f() < dt * 2.6 {
                        let (zx, zy) = (x + self.rng.s() * 1.6 * u, y + self.rng.f() * 3.0 * u);
                        self.play(Sfx::Zap, 0.7, zx);
                        self.zap = ([zx, zy], 1.0);
                        self.mark(3, zx, zy, [0.7, 0.7], 0.0, [1.0, 0.0, 0.0, 0.0]);
                        self.sparks(zx, zy, 18, 15.0, [0.55, 0.8, 1.0, 1.0]);
                        let mut g = self.spawn(Kind::Glow, [zx, zy, 0.3], 0.12, 2.0);
                        g.color = [0.5, 0.75, 1.0, 1.0];
                        self.push(g);
                    }
                }
            }
            PLUNGER => {
                if click {
                    self.play(Sfx::Stick, 0.9, x);
                    self.gesture = Some(0.0);
                    self.target = [x, y];
                    self.kill_termites(x, y, 1.3);
                }
                if self.gesture.is_some() && input.left {
                    // stuck: it follows the hand only a little
                    let d = [self.target[0] - x, self.target[1] - y];
                    self.hand = [d[0] * 0.9, d[1] * 0.9];
                } else if self.gesture.take().is_some() {
                    self.hand = [0.0; 2];
                    let [x, y] = self.target;
                    self.play(Sfx::Pop, 1.0, x);
                    self.shake = self.shake.max(0.25);
                    let r = 1.3;
                    let mut p = self.spawn(Kind::Chunk, [x, y, 1.2], 6.0, r);
                    p.rot = 0.0;
                    p.vel = [self.rng.range(2.0, 9.0), -self.rng.range(9.0, 16.0), 5.0];
                    p.spin = self.rng.s() * 1.5;
                    p.color = [x, y, r * u, 1.0];
                    self.push(p);
                    self.cracks(x, y, 9, (1.5, 2.6), 0.04);
                    self.mark(16, x, y, [r, r], 0.0, [0.0; 4]);
                    self.tint(x, y, r, Some(0.1), 1.0);
                    for _ in 0..16 {
                        let s = self.rng.range(0.08, 0.24);
                        self.debris(Kind::Shard, x, y, s);
                    }
                    if self.rng.f() < 0.5 {
                        self.play(Sfx::Zap, 0.5, x);
                        self.zap = ([x, y], 1.0);
                        self.sparks(x, y, 14, 13.0, [0.55, 0.8, 1.0, 1.0]);
                    }
                }
            }
            BOWLING => {
                self.hidden = self.cooldown > 0.0;
                if click && self.cooldown <= 0.0 && self.props.len() < 16 {
                    self.cooldown = 0.6;
                    self.hidden = true;
                    let mut v = self.speed;
                    let n = v[0].hypot(v[1]);
                    if n < 6.0 {
                        let a = self.rng.f() * TAU;
                        v = [a.cos() * 22.0, a.sin() * 16.0];
                    } else {
                        let k = n.clamp(18.0, 42.0) / n;
                        v = [v[0] * k, v[1] * k];
                    }
                    self.play(Sfx::Smash(2), 0.8, x);
                    self.mark(15, x, y, [1.1, 1.1], 0.0, [0.3, 0.5, 0.0, 0.0]);
                    self.cracks(x, y, 6, (0.8, 1.8), 0.04);
                    self.props.push(Prop { kind: PropKind::Ball, pos: [x, y], vel: v, age: 0.0, roll: [0.0; 2], travelled: 0.0 });
                }
            }
            HAMMER if click => {
                self.press = 0.75;
                self.kill_termites(x, y, 1.5);
                let b = self.brightness(x, y);
                self.play(Sfx::Smash(((b * 8.0) as u8).min(7)), 1.0, x);
                let r = self.rng.range(0.6, 0.95);
                let n = 7 + self.rng.below(4);
                let start = self.rng.f() * TAU;
                for i in 0..n {
                    let a = start + (i as f32 + self.rng.s() * 0.3) / n as f32 * TAU;
                    let len = self.rng.range(1.1, 2.5);
                    self.crack(x + a.cos() * u * 0.12, y + a.sin() * u * 0.12, a, len, 0.042, 2);
                }
                self.mark(1, x, y, [r, r], 0.0, [0.0; 4]);
                self.tint(x, y, 0.9, Some(0.1), 0.45);
                for _ in 0..4 + (b * 30.0) as usize {
                    let s = self.rng.range(0.10, 0.34);
                    self.debris(Kind::Shard, x, y, s);
                }
            }
            CHAINSAW => {
                if input.left {
                    self.hold(Loop::Saw, 0.9, x);
                    let [lx, ly] = self.last;
                    let d = (x - lx).hypot(y - ly);
                    if click || d > 0.5 {
                        self.kill_termites(x, y, 1.3);
                        let w = 0.095;
                        let half = [d / 2.0 / u + w * 2.4, w * 2.4];
                        self.mark(9, (x + lx) / 2.0, (y + ly) / 2.0, half, (y - ly).atan2(x - lx), [w, 0.4, 0.0, 0.0]);
                        self.tint(x, y, 0.15, Some(0.0), 0.6);
                    }
                    let n = d / u * 7.0 + self.rng.f() + dt * 14.0;
                    for _ in 0..(n as usize).min(60) {
                        let k = self.rng.f();
                        let s = self.rng.range(0.10, 0.26);
                        self.debris(Kind::Splinter, lx + (x - lx) * k, ly + (y - ly) * k, s);
                        if self.rng.f() < 0.35 {
                            let life = self.rng.range(0.15, 0.45);
                            let mut p = self.spawn(Kind::Spark, [x, y, 0.4], life, 0.055);
                            p.vel = [-self.rng.range(3.0, 16.0), self.rng.s() * 7.0, 2.0];
                            p.rot = p.vel[1].atan2(p.vel[0]);
                            p.color = [1.0, 0.7, 0.25, 1.0];
                            self.push(p);
                        }
                    }
                } else {
                    self.hold(Loop::Idle, 0.55, x);
                }
            }
            MACHINE_GUN => {
                if input.left {
                    self.hold(Loop::Gun, 0.95, x);
                    for _ in 0..first + self.ticks(dt, 1.0 / 14.0) {
                        self.kill_termites(x, y, 1.2);
                        let (hx, hy) = (x + self.rng.s() * 0.42 * u, y + self.rng.s() * 0.42 * u);
                        let (s, a) = (self.rng.range(0.55, 0.8), self.rng.f() * TAU);
                        self.mark(2, hx, hy, [s, s], a, [0.0; 4]);
                        self.tint(hx, hy, 0.3, Some(0.05), 0.5);
                        self.firing = 1.0;
                        let size = self.rng.range(0.7, 1.15);
                        let mut f = self.spawn(Kind::Flash, [x + 0.45 * u, y + 0.45 * u, 1.0], 0.06, size);
                        f.rot = self.rng.f() * TAU;
                        self.push(f);
                        for _ in 0..3 {
                            let s = self.rng.range(0.05, 0.12);
                            self.debris(Kind::Shard, hx, hy, s);
                        }
                        let mut c = self.spawn(Kind::Shell, [x + 3.4 * u, y + 2.4 * u, 1.6], 6.0, 0.30);
                        c.vel = [self.rng.f() / TICK, -self.rng.f() / TICK - 4.0, self.rng.range(0.0, 3.0)];
                        c.spin = self.rng.s() * 22.0;
                        self.push(c);
                        let mut s = self.spawn(Kind::Smoke, [x + 0.5 * u, y + 0.4 * u, 1.2], 0.7, 0.3);
                        s.vel = [self.rng.s(), -1.6, 0.4];
                        s.grow = 1.3;
                        s.color = [0.55, 0.55, 0.55, 0.12];
                        self.push(s);
                    }
                } else if release {
                    self.play(Sfx::GunTail, 0.8, x);
                }
            }
            FLAME => {
                if click {
                    self.play(Sfx::FlameBegin, 0.9, x);
                }
                if input.left {
                    self.hold(Loop::Flame, 0.8, x);
                    self.firing = 1.0;
                    for _ in 0..first + self.ticks(dt, 1.0 / 30.0) {
                        let (mx, my) = (x + 2.75 * u, y + 3.0 * u);
                        let life = self.rng.range(0.26, 0.36);
                        let mut p = self.spawn(Kind::Fire, [mx, my, 0.9], life, 0.26);
                        let (tx, ty) = (x + self.rng.s() * 0.5 * u, y + self.rng.s() * 0.5 * u);
                        p.vel = [(tx - mx) / u / life, (ty - my) / u / life, -0.8];
                        p.grow = 2.1;
                        p.spin = self.rng.s() * 5.0;
                        self.push(p);
                    }
                } else if release {
                    self.play(Sfx::FlameEnd, 0.8, x);
                }
            }
            COLOR if input.left && self.cooldown <= 0.0 && (click || self.was_left) => {
                self.cooldown = 9.0 * TICK;
                self.firing = 1.0;
                self.play(Sfx::PaintShot, 0.9, x);
                let k = self.rng.below(8);
                let (mx, my) = (x + 2.75 * u, y + 3.0 * u);
                let life = 0.32;
                let mut p = self.spawn(Kind::Paint, [mx, my, 0.9], life, 0.30);
                p.vel = [(x - mx) / u / life, (y - my) / u / life, 0.0];
                p.grow = 0.5;
                p.flag = k;
                p.color = [PAINTS[k][0], PAINTS[k][1], PAINTS[k][2], 1.0];
                self.push(p);
            }
            PHASER => {
                if click && self.cooldown <= 0.0 {
                    self.cooldown = 6.0 * TICK;
                    self.clock = TICK;
                    self.play(Sfx::Phaser, 0.9, x);
                }
                if self.cooldown > 0.0 {
                    self.firing = 1.0;
                    for _ in 0..self.ticks(dt, TICK) {
                        self.kill_termites(x, y, 1.4);
                        let (hx, hy) = (x + self.rng.s() * 0.12 * u, y + self.rng.s() * 0.12 * u);
                        let (s, a) = (self.rng.range(0.75, 1.05), self.rng.f() * TAU);
                        self.mark(5, hx, hy, [s, s], a, [0.0; 4]);
                        self.tint(hx, hy, 0.6, Some(0.02), 0.7);
                        let mut b = self.spawn(Kind::Beam, [x + 0.42 * u, y + 0.42 * u, 0.5], 0.10, 0.6);
                        b.rot = PI / 4.0;
                        b.color = [0.65, 0.2, 1.0, 0.95];
                        self.push(b);
                        let mut g = self.spawn(Kind::Glow, [x, y, 0.2], 0.16, 2.2);
                        g.color = [0.7, 0.3, 1.0, 1.0];
                        self.push(g);
                        for _ in 0..7 {
                            let life = self.rng.range(0.2, 0.6);
                            let mut p = self.spawn(Kind::Spark, [x, y, 0.2], life, 0.06);
                            let (a, v) = (self.rng.f() * TAU, self.rng.range(3.0, 14.0));
                            p.vel = [a.cos() * v, a.sin() * v, 2.0];
                            p.rot = a;
                            p.color = [0.8, 0.45, 1.0, 1.0];
                            self.push(p);
                        }
                    }
                }
            }
            STAMP if click => {
                self.press = 0.9;
                self.play(Sfx::Stamp, 1.0, x);
                self.kill_termites(x, y, 1.6);
                let ink = INKS[self.rng.below(INKS.len())];
                // never the same print twice in a row
                self.motif = (self.motif + 1 + self.rng.below(9)) % 10;
                let motif = self.motif as f32;
                let a = self.rng.s() * 0.30;
                self.mark(6, x, y, [2.4, 2.4], a, [ink[0], ink[1], ink[2], motif]);
            }
            TERMITE if click && self.termites.len() < MAX_TERMITES => {
                let heading = self.rng.f() * TAU;
                self.play(Sfx::Drop, 0.6, x);
                self.termites.push(Termite { pos: [x, y], heading, turn: 0.0, timer: 0.4, dig: 0.0, walk: 0.0 });
            }
            WASH if input.left => {
                self.hold(Loop::Wash, 0.8, x);
                let [lx, ly] = self.last;
                let d = (x - lx).hypot(y - ly);
                let n = (d / (0.7 * u)).ceil().max(1.0) as usize;
                for i in 1..=n {
                    let k = i as f32 / n as f32;
                    let s = self.rng.range(1.35, 1.65);
                    let a = self.rng.f() * TAU;
                    self.mark(10, lx + (x - lx) * k, ly + (y - ly) * k, [s, s], a, [0.0; 4]);
                    self.tint(lx + (x - lx) * k, ly + (y - ly) * k, 1.1, None, 1.0);
                }
                for _ in 0..first + self.ticks(dt, 0.006) {
                    let (mx, my) = (x + 1.1 * u, y + 1.1 * u);
                    let life = self.rng.range(0.10, 0.18);
                    let size = self.rng.range(0.05, 0.11);
                    let mut p = self.spawn(Kind::Water, [mx, my, 0.9], life, size);
                    let (tx, ty) = (x + self.rng.s() * 1.1 * u, y + self.rng.s() * 1.1 * u);
                    p.vel = [(tx - mx) / u / life, (ty - my) / u / life, -4.0];
                    p.rot = p.vel[1].atan2(p.vel[0]);
                    self.push(p);
                    if self.rng.f() < 0.4 {
                        let life = self.rng.range(0.25, 0.6);
                        let mut p = self.spawn(Kind::Water, [tx, ty, 0.3], life, size);
                        let (a, v) = (self.rng.f() * TAU, self.rng.range(2.0, 8.0));
                        p.vel = [a.cos() * v, a.sin() * v - 2.0, 1.0];
                        p.rot = p.vel[1].atan2(p.vel[0]);
                        self.push(p);
                    }
                }
            }
            _ => {}
        }
    }

    // Drawing ---------------------------------------------------------------

    pub fn particle_instances(&self) -> Vec<Inst> {
        let mut out = Vec::with_capacity(self.particles.len() + self.termites.len());
        for t in &self.termites {
            out.push(Inst {
                a: [t.pos[0], t.pos[1], 0.22, 0.62 * self.u],
                b: [t.heading, Kind::Termite as u32 as f32, 0.0, 0.0],
                c: [0.0, 0.0, 0.0, t.walk],
            });
        }
        // additive and transparent things go last
        let glow = |k: Kind| matches!(k, Kind::Fire | Kind::Smoke | Kind::Spark | Kind::Flash | Kind::Beam | Kind::Glow);
        for pass in [false, true] {
            for p in self.particles.iter().filter(|p| glow(p.kind) == pass) {
                let mut c = p.color;
                if p.kind == Kind::Fire {
                    c[0] = p.flag as f32;
                }
                let life = if p.kind == Kind::Fire && p.flag == 0 { 0.5 } else { p.age / p.life };
                let size = p.size * (1.0 + if p.kind == Kind::Shard || p.kind == Kind::Shell { p.pos[2] * 0.06 } else { 0.0 });
                out.push(Inst {
                    a: [p.pos[0], p.pos[1], p.pos[2], size * self.u],
                    b: [p.rot, if p.kind == Kind::Drip { 4.0 } else { p.kind as u32 as f32 }, p.seed, life],
                    c,
                });
            }
        }
        out
    }

    pub fn lights(&self, mouse: [f32; 2]) -> Vec<Light> {
        let u = self.u;
        let mut out = Vec::new();
        let mut flicker = Rng::new((self.time * 60.0) as u32 + 7);
        if self.tool == MACHINE_GUN && self.firing > 0.75 {
            out.push(Light { p: [mouse[0] + 0.5 * u, mouse[1] + 0.5 * u, 1.3, 9.0], c: [2.6, 1.7, 0.7, 0.0] });
        }
        if self.tool == PHASER && self.cooldown > 0.0 {
            out.push(Light { p: [mouse[0], mouse[1], 0.8, 9.0], c: [1.6, 0.5, 3.0, 0.0] });
        }
        if self.blast.1 > 0.0 {
            let ([x, y], k) = self.blast;
            out.push(Light { p: [x, y, 2.0, 15.0], c: [4.5 * k, 2.8 * k, 1.2 * k, 0.0] });
        }
        if self.zap.1 > 0.0 {
            let ([x, y], k) = self.zap;
            let k = k * flicker.range(0.5, 1.0);
            out.push(Light { p: [x, y, 0.8, 7.0], c: [1.2 * k, 1.9 * k, 3.0 * k, 0.0] });
        }
        // flames are gathered into a coarse grid so that a wall of fire costs a dozen lights
        let mut cells: Vec<([i32; 2], [f32; 3])> = Vec::new();
        for p in self.particles.iter().filter(|p| p.kind == Kind::Fire) {
            let key = [(p.pos[0] / (3.5 * u)) as i32, (p.pos[1] / (3.5 * u)) as i32];
            let w = if p.flag == 0 { 0.4 } else { (1.0 - p.age / p.life).min(0.6) };
            match cells.iter_mut().find(|c| c.0 == key) {
                Some((_, s)) => {
                    s[0] += p.pos[0] * w;
                    s[1] += p.pos[1] * w;
                    s[2] += w;
                }
                None => cells.push((key, [p.pos[0] * w, p.pos[1] * w, w])),
            }
        }
        cells.sort_by(|a, b| b.1[2].total_cmp(&a.1[2]));
        for (_, s) in cells.into_iter().filter(|c| c.1[2] > 0.01) {
            if out.len() == crate::gpu::MAX_LIGHTS {
                break;
            }
            let k = (s[2] * 0.40).min(0.95) * flicker.range(0.8, 1.1);
            out.push(Light { p: [s[0] / s[2], s[1] / s[2], 1.4, 7.5], c: [1.7 * k, 0.75 * k, 0.22 * k, 0.0] });
        }
        out
    }

    /// Objects on the screen, and the tool in hand.
    pub fn tool_instances(&self, mouse: [f32; 2]) -> (Vec<Placed>, Option<Placed>) {
        let anim = self.anim % 60.0;
        let make = |tool: usize, at: [f32; 2], b: [f32; 4]| {
            let (mut c, lift) = (TOOL_RECT[tool], b[3]);
            // room for perspective and for the shadow sliding away
            c[0] -= lift * 0.16;
            c[1] -= lift * 0.95;
            c[2] += lift * 0.72;
            c[3] += lift * 0.16;
            (tool, Inst { a: [at[0], at[1], self.u, 0.0], b, c })
        };
        let props = self
            .props
            .iter()
            .map(|p| match p.kind {
                PropKind::Duck => {
                    let k = (p.age / DUCK_FUSE).powi(2);
                    make(DUCK, p.pos, [k * 1.6, anim, 0.0, 0.0])
                }
                PropKind::Ball => make(BOWLING, p.pos, [0.0, p.roll[0], p.roll[1], 0.0]),
            })
            .collect();
        let held = (!self.hidden && !(self.tool == BLACK_HOLE && self.hole > 0.0)).then(|| {
            let at = [mouse[0] + self.hand[0], mouse[1] + self.hand[1]];
            let b = match self.tool {
                BOWLING => [0.0, 0.4, 0.2, 0.5],
                DUCK => [0.0, anim, 0.0, 0.6],
                _ => [self.press, anim, self.firing, self.lift],
            };
            make(self.tool, at, b)
        });
        (props, held)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sim() -> Sim {
        Sim::new(&Image { w: 640, h: 480, px: vec![200; 640 * 480 * 4] }, 3)
    }
    fn hold(s: &mut Sim, at: [f32; 2], secs: f32) {
        for _ in 0..(secs * 60.0) as usize {
            s.step(1.0 / 60.0, Input { mouse: at, left: true }, true);
        }
    }
    fn lift(s: &mut Sim) {
        s.step(1.0 / 60.0, Input::default(), true);
    }

    #[test]
    fn every_tool_marks_the_screen() {
        for t in 0..TOOLS {
            let mut s = sim();
            s.select(t);
            lift(&mut s);
            hold(&mut s, [320.0, 240.0], 1.0);
            lift(&mut s);
            for _ in 0..180 {
                s.step(1.0 / 60.0, Input::default(), true);
            }
            assert!(!s.decals.is_empty(), "tool {t} left no mark");
        }
    }

    #[test]
    fn button_held_from_the_menu_does_not_fire() {
        let mut s = sim();
        s.select(HAMMER);
        hold(&mut s, [320.0, 240.0], 0.5);
        assert!(s.decals.is_empty());
    }

    #[test]
    fn hammer_squashes_termites() {
        let mut s = sim();
        s.select(TERMITE);
        lift(&mut s);
        hold(&mut s, [320.0, 240.0], 0.05);
        assert_eq!(s.termites.len(), 1);
        s.select(HAMMER);
        lift(&mut s);
        s.step(1.0 / 60.0, Input { mouse: [320.0, 240.0], left: true }, true);
        assert_eq!(s.termites.len(), 0);
        assert!(s.sfx.iter().any(|e| e.0 == Sfx::Squish));
    }

    #[test]
    fn smash_sound_follows_brightness_and_washing_restores_it() {
        let mut s = sim();
        let before = s.brightness(320.0, 240.0);
        s.tint(320.0, 240.0, 2.0, Some(0.0), 1.0);
        assert!(s.brightness(320.0, 240.0) < 0.05);
        s.select(WASH);
        lift(&mut s);
        hold(&mut s, [320.0, 240.0], 0.1);
        assert!((s.brightness(320.0, 240.0) - before).abs() < 0.05);
    }

    #[test]
    fn termites_stay_on_screen_and_particles_expire() {
        let mut s = sim();
        s.select(TERMITE);
        for _ in 0..20 {
            lift(&mut s);
            hold(&mut s, [5.0, 5.0], 0.05);
        }
        s.select(FLAME);
        lift(&mut s);
        for _ in 0..60 * 30 {
            s.step(1.0 / 60.0, Input::default(), true);
        }
        assert!(s.termites.iter().all(|t| (0.0..=640.0).contains(&t.pos[0]) && (0.0..=480.0).contains(&t.pos[1])));
        assert!(s.particles.is_empty());
    }

    #[test]
    fn everything_comes_to_rest() {
        // the window stops drawing when nothing moves, so nothing may linger
        for t in [HAMMER, ANVIL, PIE, PAW, COFFEE, PLUNGER, BOWLING, FLAME, PHASER] {
            let mut s = sim();
            s.select(t);
            lift(&mut s);
            hold(&mut s, [320.0, 240.0], 0.7);
            for _ in 0..60 * 20 {
                s.step(1.0 / 60.0, Input::default(), true);
                s.decals.clear();
            }
            assert!(!s.moving(), "tool {t} never settles");
        }
    }

    #[test]
    fn ducks_explode_in_chain() {
        let mut s = sim();
        s.select(DUCK);
        for i in 0..3 {
            lift(&mut s);
            hold(&mut s, [250.0 + 60.0 * i as f32, 240.0], 0.1);
        }
        assert_eq!(s.props.len(), 3);
        for _ in 0..120 {
            s.step(1.0 / 60.0, Input::default(), true);
        }
        assert!(s.props.is_empty());
        assert_eq!(s.sfx.iter().filter(|e| e.0 == Sfx::Boom).count(), 3);
    }

    #[test]
    fn black_hole_swallows_termites() {
        let mut s = sim();
        s.select(TERMITE);
        lift(&mut s);
        hold(&mut s, [300.0, 240.0], 0.05);
        s.select(BLACK_HOLE);
        lift(&mut s);
        hold(&mut s, [330.0, 240.0], 3.0);
        assert!(s.termites.is_empty());
    }
}
