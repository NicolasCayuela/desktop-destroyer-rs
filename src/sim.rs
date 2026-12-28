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
// 32 new everyday & weapon tools (18..50)
pub const AXE: usize = 18;
pub const FRYING_PAN: usize = 19;
pub const BOXING_GLOVE: usize = 20;
pub const FLY_SWATTER: usize = 21;
pub const PIANO: usize = 22;
pub const METEORITE: usize = 23;
pub const EGG: usize = 24;
pub const SNOWBALL: usize = 25;
pub const KATANA: usize = 26;
pub const DRILL: usize = 27;
pub const SCISSORS: usize = 28;
pub const MAGNIFIER: usize = 29;
pub const SPRAY_PAINT: usize = 30;
pub const PAINT_ROLLER: usize = 31;
pub const RAINBOW_PEN: usize = 32;
pub const KETCHUP: usize = 33;
pub const ACID: usize = 34;
pub const SLIME_BUCKET: usize = 35;
pub const FREEZE_RAY: usize = 36;
pub const ERASER: usize = 37;
pub const VACUUM: usize = 38;
pub const BOWLING_PIN: usize = 39;
pub const LIPSTICK: usize = 40;
pub const SHOTGUN: usize = 41;
pub const NAIL_GUN: usize = 42;
pub const LIGHTNING_WAND: usize = 43;
pub const FIREWORK: usize = 44;
pub const DYNAMITE: usize = 45;
pub const RED_BUTTON: usize = 46;
pub const CHICKEN: usize = 47;
pub const BSOD_USB: usize = 48;
pub const STEAMROLLER: usize = 49;
// 30 Pop Culture tools (50..80)
pub const RAY_GUN: usize = 50;
pub const THUNDERGUN: usize = 51;
pub const MONKEY_BOMB: usize = 52;
pub const PORTAL_GUN: usize = 53;
pub const GRAVITY_GUN: usize = 54;
pub const TOOL_GUN: usize = 55;
pub const CROWBAR: usize = 56;
pub const LIGHTSABER: usize = 57;
pub const PIXEL_PICKAXE: usize = 58;
pub const GAUNTLET: usize = 59;
pub const ZOMBIE: usize = 60;
pub const PIKACHU: usize = 61;
pub const GREEN_SHELL: usize = 62;
pub const BOOMERANG: usize = 63;
pub const ARM_CANNON: usize = 64;
pub const KIRBY: usize = 65;
pub const SACKBOY: usize = 66;
pub const BLADES_CHAOS: usize = 67;
pub const KEYBLADE: usize = 68;
pub const TNT_CRATE: usize = 69;
pub const ENERGY_SWORD: usize = 70;
pub const NEEDLER: usize = 71;
pub const CREEPER: usize = 72;
pub const BFG_9000: usize = 73;
pub const C4_BOMB: usize = 74;
pub const HOLY_GRENADE: usize = 75;
pub const SUPER_SHEEP: usize = 76;
pub const SONIC: usize = 77;
pub const PAC_MAN: usize = 78;
pub const TETROMINO: usize = 79;
pub const TORTOISE: usize = 80;
pub const SNAIL: usize = 81;
pub const TOOLS: usize = 82;

/// A tool and where to draw it.
pub type Placed = (usize, Inst);

const DUCK_FUSE: f32 = 1.6;

/// Quad covering each tool and its shadow, in units around the cursor (x0, y0, x1, y1), y up.
pub const TOOL_RECT: [[f32; 4]; TOOLS] = [
    [-1.5, -5.8, 9.2, 6.2],   // 0 Hammer
    [-1.8, -4.4, 9.8, 4.6],   // 1 Chainsaw
    [-1.0, -9.2, 9.4, 1.8],   // 2 Machine gun
    [2.0, -11.6, 11.2, -2.2], // 3 Flame-thrower
    [2.0, -11.6, 11.2, -2.2], // 4 Color-thrower
    [-0.2, -8.4, 8.6, 0.6],   // 5 Phaser
    [-2.0, -4.2, 4.6, 4.8],   // 6 Stamp
    [-1.4, -6.6, 6.8, 1.4],   // 7 Termites
    [0.2, -10.0, 9.8, 0.0],   // 8 Washing
    [-3.2, -3.4, 4.0, 2.2],   // 9 Anvil
    [-2.6, -5.6, 5.2, 3.2],   // 10 Cream pie + throwing hand
    [-1.6, -1.6, 1.6, 1.6],   // 11 Black hole
    [-1.9, -2.9, 3.0, 2.0],   // 12 Bomb duck
    [-1.4, -8.2, 8.0, 1.4],   // 13 Cat paw
    [-1.2, -6.4, 5.8, 1.4],   // 14 Magnet
    [-0.4, -1.8, 4.6, 3.6],   // 15 Coffee
    [-1.7, -8.2, 8.2, 1.7],   // 16 Plunger
    [-1.3, -2.8, 2.6, 1.3],   // 17 Bowling
    [-2.0, -5.8, 9.2, 6.2],   // 18 Axe
    [-2.4, -5.6, 6.2, 3.2],   // 19 Frying pan
    [-1.8, -5.8, 6.2, 2.2],   // 20 Boxing glove
    [-2.2, -7.2, 7.6, 3.2],   // 21 Fly swatter
    [-2.4, -2.4, 3.0, 2.6],   // 22 Piano
    [-2.0, -2.4, 2.4, 2.0],   // 23 Meteorite
    [-1.6, -2.2, 2.2, 2.0],   // 24 Egg
    [-2.7, -4.0, 3.6, 3.0],   // 25 Snowball (room to grow + cast shadow)
    [-1.2, -8.2, 8.2, 1.4],   // 26 Katana
    [-1.2, -7.6, 7.6, 1.8],   // 27 Drill
    [-1.2, -6.2, 6.2, 1.6],   // 28 Scissors
    [-2.0, -5.4, 5.4, 2.0],   // 29 Magnifier
    [-0.8, -6.2, 6.2, 1.2],   // 30 Spray paint
    [-2.2, -6.2, 6.2, 2.4],   // 31 Paint roller
    [-1.0, -6.6, 6.6, 1.2],   // 32 Rainbow pen
    [-1.2, -5.6, 5.6, 1.4],   // 33 Ketchup
    [-1.4, -4.8, 4.8, 1.6],   // 34 Acid
    [-1.2, -2.0, 4.0, 3.8],   // 35 Slime bucket
    [-1.0, -7.6, 7.6, 1.6],   // 36 Freeze ray
    [-1.4, -3.6, 3.8, 1.4],   // 37 Eraser
    [-1.4, -6.4, 7.2, 2.2],   // 38 Vacuum cleaner
    [-1.2, -2.0, 1.8, 2.0],   // 39 Bowling pin prop
    [-1.2, -5.6, 5.6, 1.4],   // 40 Lipstick
    [-1.2, -8.8, 8.8, 1.6],   // 41 Shotgun
    [-1.2, -6.2, 6.2, 1.8],   // 42 Nail gun
    [-1.2, -6.4, 6.4, 1.4],   // 43 Lightning wand
    [-1.2, -7.2, 7.2, 1.6],   // 44 Firework
    [-1.6, -2.6, 2.4, 2.8],   // 45 Dynamite
    [-2.0, -2.6, 2.6, 2.2],   // 46 Big red button
    [-2.0, -2.6, 2.8, 2.2],   // 47 Chicken
    [-1.2, -4.8, 4.8, 1.4],   // 48 BSOD USB
    [-2.4, -2.4, 2.8, 2.4],   // 49 Steamroller
    [-1.0, -8.2, 8.2, 2.0],   // 50 Ray Gun
    [-1.2, -7.8, 7.8, 2.2],   // 51 Thundergun
    [-1.8, -2.4, 2.4, 2.4],   // 52 Monkey Bomb
    [-1.4, -7.4, 7.4, 2.2],   // 53 Portal Gun
    [-1.4, -7.4, 7.4, 2.2],   // 54 Gravity Gun
    [-1.0, -7.2, 7.2, 2.4],   // 55 Tool Gun
    [-1.4, -7.4, 7.4, 1.8],   // 56 Crowbar
    [-1.0, -8.2, 8.2, 1.4],   // 57 Lightsaber
    [-2.2, -7.4, 7.4, 2.8],   // 58 Diamond Pickaxe
    [-2.0, -3.6, 3.0, 2.4],   // 59 Infinity Gauntlet
    [-1.6, -2.4, 2.2, 1.8],   // 60 Poké Ball
    [-2.0, -2.6, 2.8, 2.8],   // 61 Pikachu
    [-1.8, -2.4, 2.4, 2.0],   // 62 Green Shell
    [-2.2, -2.2, 2.6, 2.2],   // 63 Boomerang
    [-1.2, -7.2, 7.2, 1.8],   // 64 Arm Cannon
    [-2.0, -2.4, 2.4, 2.0],   // 65 Kirby
    [-1.8, -2.6, 2.4, 2.2],   // 66 Sackboy
    [-1.2, -7.2, 7.2, 2.4],   // 67 Blades of Chaos
    [-1.2, -8.2, 8.2, 1.8],   // 68 Keyblade
    [-1.8, -2.4, 2.4, 2.0],   // 69 TNT Crate
    [-1.4, -6.8, 6.8, 2.0],   // 70 Energy Sword
    [-1.2, -6.6, 6.6, 2.4],   // 71 Needler
    [-1.6, -2.6, 2.2, 2.2],   // 72 Creeper
    [-1.4, -6.8, 6.8, 2.2],   // 73 BFG 9000
    [-1.8, -2.0, 2.4, 1.8],   // 74 C4 Bomb
    [-1.6, -2.4, 2.2, 2.6],   // 75 Holy Hand Grenade
    [-2.0, -2.2, 2.6, 2.2],   // 76 Super Sheep
    [-1.8, -2.6, 2.6, 2.2],   // 77 Sonic
    [-1.6, -2.2, 2.2, 1.8],   // 78 Pac-Man
    [-1.8, -2.2, 2.4, 1.8],   // 79 Tetromino
    [-2.2, -2.0, 2.4, 2.0],   // 80 Tortoise
    [-2.0, -2.0, 2.2, 2.0],   // 81 Snail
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
    /// Standing or knocked-flying 3D bowling pin.
    Pin { knocked: bool },
    /// Parabolic lobbed projectile (Pie, Egg) that splats on landing.
    Lob { tool: usize },
    /// Timed explosive prop: (tool id).
    Timed(usize),
    /// Moving roaming/bouncing prop: (tool id).
    Rover(usize),
    /// Shambling zombie attracted to Monkey Bombs (blasted when the Monkey explodes).
    Zombie,
    /// Tortoise that seeks and chomps dandelion weeds & grass tufts.
    Tortoise { chomp: f32 },
    /// Garden snail that glides leaving iridescent slime trails and retracts when startled.
    Snail { retract: f32 },
    /// Heavy cast-iron anvil that stays on the desktop after falling (pulled by Magnet!).
    Anvil,
}
#[derive(Clone, Copy)]
struct Dandelion {
    pos: [f32; 2],
    size: f32,
    rot: f32,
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
    ignore_held: bool,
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
    hole_radius: f32,
    hole_open: bool,
    hole_at: [f32; 2],
    zap: ([f32; 2], f32),
    blast: ([f32; 2], f32),
    shake: f32,
    /// Linked blue (0) & orange (1) portal positions in pixels.
    portals: [Option<[f32; 2]>; 2],
    /// Stacked Tetris column heights (in cells of 0.9 * u).
    tetris_heights: Vec<u16>,
    /// Active dandelion & grass tufts waiting to be munched by tortoises or nibbled by snails.
    dandelions: Vec<Dandelion>,
    /// Current 10-pin bowling rack center (moves to a fresh random spot after each frame) & throw count.
    pin_rack: [f32; 2],
    bowling_throw: u8,
    /// Animated celebration banner `(0 = Strike, 1 = Spare, remaining_seconds)`.
    pub banner: Option<(u8, f32)>,
    /// Pack-a-Punch upgraded state (toggled with `P` or by sliding Ray Gun / Thundergun into the top machine!).
    pub pap: bool,
    /// Remaining seconds while the Pack-a-Punch machine swallows & upgrades the gun.
    pub pap_anim: f32,
    pap_cd: f32,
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
            ignore_held: false,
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
            hole_radius: 0.0,
            hole_open: false,
            hole_at: [0.0; 2],
            zap: ([0.0; 2], 0.0),
            blast: ([0.0; 2], 0.0),
            shake: 0.0,
            portals: [None, None],
            tetris_heights: vec![0; ((w as f32) / (0.9 * 32.0 * (h as f32 / 1000.0).max(1.0))).ceil() as usize + 6],
            dandelions: Vec::new(),
            pin_rack: [w as f32 * 0.5, h as f32 * 0.24],
            bowling_throw: 0,
            banner: None,
            pap: false,
            pap_anim: 0.0,
            pap_cd: 0.0,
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
        self.cancel_hold();
        self.pap = false;
        self.pap_anim = 0.0;
        self.pap_cd = 0.0;
        // Suppress a button still held from the menu without synthesizing a fake release event
        self.ignore_held = true;
        self.was_left = false;
        if tool != BOWLING {
            self.props.retain(|p| !matches!(p.kind, PropKind::Pin { knocked: false }));
        } else if !self.props.iter().any(|p| matches!(p.kind, PropKind::Pin { .. })) {
            self.rack_pins();
        }
    }

    /// Pixel rectangle of the top-center Pack-a-Punch machine (shown when holding Ray Gun or Thundergun).
    pub fn pap_rect(&self) -> [f32; 4] {
        let u = self.u;
        let (mw, mh) = (5.4 * u, 4.0 * u);
        [((self.w - mw) * 0.5).round(), (1.25 * u).round(), mw, mh]
    }

    /// Toggle Pack-a-Punch upgrade (`P` key or sliding gun into the Pack-a-Punch machine!).
    pub fn pack_a_punch(&mut self, at: [f32; 2]) {
        self.pap = !self.pap;
        self.play(Sfx::PackAPunch, 1.0, at[0]);
        let col = if self.pap { [1.0, 0.16, 0.65, 1.0] } else { [0.4, 0.85, 1.0, 1.0] };
        self.sparks(at[0], at[1], 24, 18.0, col);
        let mut g = self.spawn(Kind::Glow, [at[0], at[1], 0.9], 0.35, 3.2);
        g.color = col;
        self.push(g);
    }

    pub fn cancel_hold(&mut self) {
        if self.hole_open {
            self.hole_open = false;
            self.hole_radius = self.hole;
        }
        if self.tool == PLUNGER {
            self.gesture = None;
            self.hand = [0.0; 2];
        }
    }

    fn non_pin_props(&self) -> usize {
        self.props.iter().filter(|p| !matches!(p.kind, PropKind::Pin { .. })).count()
    }

    /// Place a classic 10-pin bowling triangle at a fresh random spot on the desktop!
    fn rack_pins(&mut self) {
        let u = self.u;
        let cx = self.rng.range(self.w * 0.22, self.w * 0.78);
        let top_y = self.rng.range(self.h * 0.16, self.h * 0.52);
        self.pin_rack = [cx, top_y + 1.5 * u];
        self.bowling_throw = 0;
        for row in 0..4 {
            for col in 0..=row {
                let x = cx + (col as f32 - row as f32 * 0.5) * 1.65 * u;
                let y = top_y + (3 - row) as f32 * 1.15 * u;
                self.props.push(Prop {
                    kind: PropKind::Pin { knocked: false },
                    pos: [x, y],
                    vel: [0.0; 2],
                    age: 0.0,
                    roll: [0.0; 2],
                    travelled: 0.0,
                });
            }
        }
    }

    fn trigger_bowling_clear(&mut self) {
        let u = self.u;
        let is_strike = self.bowling_throw <= 1;
        self.banner = Some((if is_strike { 0 } else { 1 }, 2.4));
        self.play(if is_strike { Sfx::Strike } else { Sfx::Spare }, 1.0, self.pin_rack[0]);
        let col = if is_strike { [1.0, 0.88, 0.15, 1.0] } else { [0.25, 1.0, 0.52, 1.0] };
        for k in 0..5 {
            self.sparks(self.pin_rack[0] + (k as f32 - 2.0) * 2.2 * u, self.pin_rack[1], 16, 22.0, col);
        }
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
        let pan = self.pan(x);
        let cur = &mut self.loops[l as usize];
        if cur.0 <= 0.0 {
            *cur = (vol, pan);
        } else {
            let sum = (cur.0 * cur.0 + vol * vol).sqrt().min(1.0);
            let w = vol / (cur.0 + vol).max(1e-4);
            *cur = (sum, cur.1 + (pan - cur.1) * w);
        }
    }

    fn timed_fuse(tool: usize) -> f32 {
        match tool {
            DYNAMITE | TNT_CRATE => 1.8,
            C4_BOMB => 2.2,
            MONKEY_BOMB => 3.4,
            HOLY_GRENADE | CREEPER => 2.0,
            SUPER_SHEEP => 2.4,
            _ => 1.6,
        }
    }

    /// If both portals are placed and `pos` enters one, return the exit position and velocity.
    fn portal_exit(&self, pos: [f32; 2], vel: [f32; 2]) -> Option<([f32; 2], [f32; 2])> {
        let (Some(a), Some(b)) = (self.portals[0], self.portals[1]) else { return None };
        let r = 1.2 * self.u;
        let dest = if (pos[0] - a[0]).hypot(pos[1] - a[1]) < r {
            b
        } else if (pos[0] - b[0]).hypot(pos[1] - b[1]) < r {
            a
        } else {
            return None;
        };
        let n = vel[0].hypot(vel[1]).max(1e-3);
        let dir = [vel[0] / n, vel[1] / n];
        let mut out = [
            (dest[0] + dir[0] * 1.75 * self.u).clamp(self.u * 0.5, self.w - self.u * 0.5),
            (dest[1] + dir[1] * 1.75 * self.u).clamp(self.u * 0.5, self.h - self.u * 0.5),
        ];
        // If clamping pushed the exit back inside the destination portal, push inward toward screen center
        if (out[0] - dest[0]).hypot(out[1] - dest[1]) < 1.35 * self.u {
            let (cx, cy) = (self.w * 0.5 - dest[0], self.h * 0.5 - dest[1]);
            let cd = cx.hypot(cy).max(1.0);
            out = [dest[0] + cx / cd * 1.85 * self.u, dest[1] + cy / cd * 1.85 * self.u];
        }
        Some((out, vel))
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

    fn kill_termites(&mut self, x: f32, y: f32, reach: f32) -> usize {
        let r = reach * self.u;
        let mut killed = 0;
        let mut i = 0;
        while i < self.termites.len() {
            let p = self.termites[i].pos;
            if (p[0] - x).hypot(p[1] - y) < r {
                self.termites.swap_remove(i);
                killed += 1;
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
        killed
    }

    /// Water and Freeze Ray extinguish nearby burning flames into rising white steam.
    fn extinguish_fire(&mut self, x: f32, y: f32, radius_u: f32) {
        let r = radius_u * self.u;
        for p in &mut self.particles {
            if p.kind == Kind::Fire && (p.pos[0] - x).hypot(p.pos[1] - y) < r {
                p.kind = Kind::Smoke;
                p.age = 0.0;
                p.life = self.rng.range(0.7, 1.3);
                p.vel = [self.rng.s() * 1.4, -self.rng.range(2.2, 4.4), 0.7];
                p.size = p.size.max(0.45);
                p.grow = 1.4;
                p.color = [0.92, 0.94, 0.98, 0.42];
            }
        }
    }

    /// Fire and Magnifier ignite nearby explosives (TNT, Dynamite, Bomb Duck) and melt Snowballs into water & steam.
    fn heat_props(&mut self, x: f32, y: f32, radius_u: f32) {
        let r = radius_u * self.u;
        let mut i = 0;
        while i < self.props.len() {
            let p = &mut self.props[i];
            if (p.pos[0] - x).hypot(p.pos[1] - y) < r {
                match p.kind {
                    PropKind::Duck => {
                        p.age = p.age.max(DUCK_FUSE - 0.14);
                        i += 1;
                    }
                    PropKind::Timed(tool @ (TNT_CRATE | DYNAMITE)) => {
                        p.age = p.age.max(Self::timed_fuse(tool) - 0.14);
                        i += 1;
                    }
                    PropKind::Rover(SNOWBALL) => {
                        let [sx, sy] = p.pos;
                        self.props.swap_remove(i);
                        for _ in 0..10 {
                            let life = self.rng.range(0.3, 0.65);
                            let sz = self.rng.range(0.06, 0.13);
                            let mut w = self.spawn(Kind::Water, [sx, sy, 0.3], life, sz);
                            let a = self.rng.f() * TAU;
                            let v = self.rng.range(2.0, 9.0);
                            w.vel = [a.cos() * v, a.sin() * v - 2.0, 1.5];
                            w.rot = w.vel[1].atan2(w.vel[0]);
                            self.push(w);
                        }
                        for _ in 0..4 {
                            let life = self.rng.range(0.6, 1.1);
                            let mut sm = self.spawn(Kind::Smoke, [sx, sy, 0.5], life, 0.55);
                            sm.vel = [self.rng.s() * 1.2, -self.rng.range(2.0, 4.0), 0.6];
                            sm.grow = 1.3;
                            sm.color = [0.92, 0.95, 0.99, 0.40];
                            self.push(sm);
                        }
                    }
                    _ => i += 1,
                }
            } else {
                i += 1;
            }
        }
    }

    /// Knock down standing Bowling Pins near `(x, y)` and trigger Strike/Spare if the rack clears.
    fn knock_pins_near(&mut self, x: f32, y: f32, radius_u: f32, vx: f32, vy: f32) {
        let r = radius_u * self.u;
        let mut hit = false;
        let mut remaining = 0usize;
        for p in &mut self.props {
            if let PropKind::Pin { knocked: false } = p.kind {
                let d = (p.pos[0] - x).hypot(p.pos[1] - y);
                if d < r {
                    hit = true;
                    p.kind = PropKind::Pin { knocked: true };
                    p.age = 0.0;
                    let dir = (p.pos[1] - y).atan2(p.pos[0] - x);
                    let spd = vx.hypot(vy).clamp(12.0, 28.0);
                    p.vel = [dir.cos() * spd + self.rng.s() * 4.0, dir.sin() * spd - 8.0];
                    p.roll = [0.0, self.rng.s() * 14.0];
                } else {
                    remaining += 1;
                }
            }
        }
        if hit {
            self.play(Sfx::Pins, 0.9, x);
            if remaining == 0 {
                self.trigger_bowling_clear();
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
                        self.heat_props(p.pos[0], p.pos[1], 1.8);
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
                        if p.flag == 1 {
                            self.mark(20, p.pos[0], p.pos[1], [r, r * 1.8], 0.0, [p.color[0], p.color[1], p.color[2], 2.0]);
                        } else {
                            self.mark(13, p.pos[0], p.pos[1], [r, r * 1.8], 0.0, [1.0, 0.0, 0.0, 0.0]);
                        }
                    }
                }
                Kind::Spark => {
                    p.vel[1] += 6.0 * dt;
                    p.rot = p.vel[1].atan2(p.vel[0]);
                }
                Kind::Water => {
                    p.vel[1] += 22.0 * dt;
                    p.rot = p.vel[1].atan2(p.vel[0]);
                }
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
            if let Some((out, _)) = self.portal_exit(t.pos, [t.heading.cos(), t.heading.sin()]) {
                t.pos = out;
                self.play(Sfx::Portal, 0.45, out[0]);
            }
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
        let animated = matches!(
            self.tool,
            CHAINSAW | BLACK_HOLE | DUCK | TERMITE | DRILL | FIREWORK | DYNAMITE
                | CHICKEN | MONKEY_BOMB | GRAVITY_GUN | LIGHTSABER | PIKACHU | GREEN_SHELL
                | BOOMERANG | BFG_9000 | C4_BOMB | SUPER_SHEEP | PAC_MAN | TETROMINO
                | METEORITE | STEAMROLLER | SACKBOY | HOLY_GRENADE | SONIC | RAINBOW_PEN | PAINT_ROLLER
        );
        animated
            || !self.particles.is_empty()
            || !self.termites.is_empty()
            || self.props.iter().any(|p| {
                !matches!(p.kind, PropKind::Pin { knocked: false })
                    && !(matches!(p.kind, PropKind::Anvil) && p.vel[0].hypot(p.vel[1]) < 0.05)
            })
            || !self.decals.is_empty()
            || self.was_left
            || self.gesture.is_some()
            || self.banner.is_some()
            || self.pap_anim > 0.0
            || self.pap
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

    fn explode(&mut self, x: f32, y: f32, is_duck: bool) {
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
        if is_duck {
            for _ in 0..16 {
                let s = self.rng.range(0.10, 0.26);
                let j = [x, y, 0.6];
                let mut p = self.spawn(Kind::Shard, j, 6.0, s);
                p.vel = [self.rng.s() * 20.0, self.rng.s() * 20.0 - 8.0, 3.0];
                p.spin = self.rng.s() * 14.0;
                p.color = [1.0, 0.80, 0.08, 1.0];
                self.push(p);
            }
        }
        self.sparks(x, y, 30, 22.0, [1.0, 0.6, 0.15, 1.0]);
        // Blast & obliterate zombies caught in the explosion!
        let mut zi = 0;
        while zi < self.props.len() {
            if matches!(self.props[zi].kind, PropKind::Zombie) {
                let zp = self.props[zi].pos;
                if (zp[0] - x).hypot(zp[1] - y) < 6.5 * u {
                    self.props.swap_remove(zi);
                    let a = self.rng.f() * TAU;
                    self.mark(8, zp[0], zp[1], [1.7, 1.7], a, [0.0; 4]);
                    self.play(Sfx::Squish, 0.85, zp[0]);
                    for _ in 0..14 {
                        let (ang, v) = (self.rng.f() * TAU, self.rng.range(4.0, 16.0));
                        let sz = self.rng.range(0.08, 0.20);
                        let mut d = self.spawn(Kind::Paint, [zp[0], zp[1], 0.4], 0.55, sz);
                        d.vel = [ang.cos() * v, ang.sin() * v, self.rng.range(2.0, 7.0)];
                        d.color = [0.58, 0.02, 0.02, 1.0];
                        d.gravity = 15.0;
                        d.flag = usize::MAX;
                        self.push(d);
                    }
                    continue;
                }
            }
            zi += 1;
        }
        for p in &mut self.props {
            let d = (p.pos[0] - x).hypot(p.pos[1] - y);
            if d < 5.0 * u {
                match p.kind {
                    PropKind::Duck => p.age = p.age.max(DUCK_FUSE - 0.12),
                    PropKind::Timed(tool) => p.age = p.age.max(Self::timed_fuse(tool) - 0.12),
                    PropKind::Pin { knocked: false } => {
                        let a = (p.pos[1] - y).atan2(p.pos[0] - x);
                        p.kind = PropKind::Pin { knocked: true };
                        p.age = 0.0;
                        p.vel = [a.cos() * 26.0, a.sin() * 26.0 - 12.0];
                        p.roll = [0.0, self.rng.s() * 14.0];
                    }
                    PropKind::Ball | PropKind::Rover(_) => {
                        let a = (p.pos[1] - y).atan2(p.pos[0] - x);
                        let push = (1.0 - d / (5.0 * u)) * 24.0;
                        p.vel[0] += a.cos() * push;
                        p.vel[1] += a.sin() * push;
                    }
                    _ => {}
                }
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
                PropKind::Zombie => {
                    // Shamble straight toward the nearest active Monkey Bomb!
                    let target = self
                        .props
                        .iter()
                        .filter(|q| matches!(q.kind, PropKind::Timed(MONKEY_BOMB)))
                        .min_by(|a, b| {
                            let da = (a.pos[0] - p.pos[0]).hypot(a.pos[1] - p.pos[1]);
                            let db = (b.pos[0] - p.pos[0]).hypot(b.pos[1] - p.pos[1]);
                            da.total_cmp(&db)
                        })
                        .map(|q| q.pos);
                    if let Some([tx, ty]) = target {
                        let (dx, dy) = (tx - p.pos[0], ty - p.pos[1]);
                        let dist = dx.hypot(dy).max(1.0);
                        if dist > 1.35 * u {
                            let spd = 4.6 + 1.2 * (p.age * 5.0 + p.roll[0]).sin().abs();
                            p.pos[0] += dx / dist * spd * u * dt;
                            p.pos[1] += dy / dist * spd * u * dt;
                        }
                        p.roll[1] += dt * 6.0;
                    }
                    gone = target.is_none() || p.age > 6.0;
                }
                PropKind::Tortoise { ref mut chomp } => {
                    // Find the nearest uneaten dandelion tuft to lumber over and chomp!
                    let nearest = self
                        .dandelions
                        .iter()
                        .enumerate()
                        .min_by(|(_, a), (_, b)| {
                            let da = (a.pos[0] - p.pos[0]).hypot(a.pos[1] - p.pos[1]);
                            let db = (b.pos[0] - p.pos[0]).hypot(b.pos[1] - p.pos[1]);
                            da.total_cmp(&db)
                        })
                        .map(|(idx, d)| (idx, *d));
                    if let Some((d_idx, d)) = nearest {
                        let (dx, dy) = (d.pos[0] - p.pos[0], d.pos[1] - p.pos[1]);
                        let dist = dx.hypot(dy).max(0.01);
                        if dist > 1.25 * u {
                            *chomp = (*chomp - dt * 3.0).max(0.0);
                            let spd = 1.85 * u;
                            p.pos[0] += dx / dist * spd * dt;
                            p.pos[1] += dy / dist * spd * dt;
                            p.vel = [dx / dist * 1.85, dy / dist * 1.85];
                        } else {
                            // Chomping the dandelion!
                            *chomp = (*chomp + dt * 2.5).min(1.0);
                            let prev = (p.roll[0] * 3.2) as u32;
                            p.roll[0] += dt;
                            let now = (p.roll[0] * 3.2) as u32;
                            if now > prev {
                                self.play(Sfx::TortoiseChomp, 0.72, d.pos[0]);
                                for k in 0..5 {
                                    let life = self.rng.range(0.28, 0.55);
                                    let bsz = self.rng.range(0.09, 0.17);
                                    let mut bit = self.spawn(Kind::Splinter, [d.pos[0], d.pos[1], 0.35], life, bsz);
                                    let a = self.rng.f() * TAU;
                                    let s = self.rng.range(2.0, 6.5);
                                    bit.vel = [a.cos() * s, a.sin() * s - 2.5, self.rng.range(2.0, 5.0)];
                                    bit.gravity = 18.0;
                                    bit.color = if k % 2 == 0 { [1.0, 0.86, 0.08, 1.0] } else { [0.24, 0.62, 0.14, 1.0] };
                                    self.push(bit);
                                }
                            }
                            if p.roll[0] >= 1.15 {
                                // Finished eating this dandelion: replace with munched stubs!
                                self.mark(26, d.pos[0], d.pos[1], [d.size, d.size], d.rot, [0.22, 0.52, 0.12, 1.0]);
                                self.dandelions.remove(d_idx);
                                p.roll[0] = 0.0;
                                *chomp = 0.0;
                            }
                        }
                    } else {
                        // Peaceful wandering when all dandelions are eaten
                        *chomp = (*chomp - dt * 3.0).max(0.0);
                        p.pos[0] += p.vel[0] * u * dt;
                        p.pos[1] += p.vel[1] * u * dt;
                        if self.rng.f() < dt * 0.6 {
                            let da = self.rng.s() * 1.1;
                            let (s, c) = da.sin_cos();
                            p.vel = [p.vel[0] * c - p.vel[1] * s, p.vel[0] * s + p.vel[1] * c];
                        }
                    }
                    // Gentle screen-edge bounce
                    let m = 1.2 * u;
                    if p.pos[0] < m || p.pos[0] > self.w - m { p.vel[0] = -p.vel[0]; p.pos[0] = p.pos[0].clamp(m, self.w - m); }
                    if p.pos[1] < m || p.pos[1] > self.h - m { p.vel[1] = -p.vel[1]; p.pos[1] = p.pos[1].clamp(m, self.h - m); }
                    // Startle any snail bumped by the tortoise!
                    for (j, other) in self.props.iter_mut().enumerate() {
                        if j != i
                            && let PropKind::Snail { retract } = &mut other.kind
                            && (other.pos[0] - p.pos[0]).hypot(other.pos[1] - p.pos[1]) < 1.55 * u
                            && *retract < 0.2
                        {
                            *retract = 1.0;
                            other.roll[0] = 2.4;
                        }
                    }
                    gone = p.age > 38.0;
                }
                PropKind::Snail { ref mut retract } => {
                    // Startle into shell if an explosion happens nearby!
                    if self.blast.1 > 0.5 && (self.blast.0[0] - p.pos[0]).hypot(self.blast.0[1] - p.pos[1]) < 14.0 * u && *retract < 0.5 {
                        *retract = 1.0;
                        p.roll[0] = 2.6;
                    }
                    if *retract > 0.01 {
                        if p.roll[0] > 0.0 {
                            p.roll[0] -= dt;
                        } else {
                            *retract = (*retract - dt * 1.1).max(0.0);
                        }
                    } else {
                        // Gently steer toward nearby dandelions if any, else wander smoothly
                        if let Some(d) = self.dandelions.iter().find(|d| (d.pos[0] - p.pos[0]).hypot(d.pos[1] - p.pos[1]) < 8.0 * u) {
                            let (dx, dy) = (d.pos[0] - p.pos[0], d.pos[1] - p.pos[1]);
                            let dist = dx.hypot(dy).max(1.0);
                            if dist > 0.9 * u {
                                let tgt = [dx / dist * 0.92, dy / dist * 0.92];
                                p.vel[0] += (tgt[0] - p.vel[0]) * (dt * 1.5).min(1.0);
                                p.vel[1] += (tgt[1] - p.vel[1]) * (dt * 1.5).min(1.0);
                            } else if self.rng.f() < dt * 1.8 {
                                // Cute tiny leaf nibble crumbs!
                                let mut bit = self.spawn(Kind::Splinter, [d.pos[0], d.pos[1], 0.2], 0.35, 0.08);
                                bit.vel = [self.rng.s() * 2.0, self.rng.s() * 2.0, 2.0];
                                bit.gravity = 14.0;
                                bit.color = [0.28, 0.68, 0.16, 1.0];
                                self.push(bit);
                            }
                        } else if self.rng.f() < dt * 0.75 {
                            let da = self.rng.s() * 0.9;
                            let (s, c) = da.sin_cos();
                            p.vel = [p.vel[0] * c - p.vel[1] * s, p.vel[0] * s + p.vel[1] * c];
                        }
                        let spd = p.vel[0].hypot(p.vel[1]);
                        p.pos[0] += p.vel[0] * u * dt;
                        p.pos[1] += p.vel[1] * u * dt;
                        p.travelled += spd * dt;
                        // Leave a glistening iridescent snail slime trail!
                        if p.travelled > 0.28 {
                            p.travelled = 0.0;
                            let ang = p.vel[1].atan2(p.vel[0]);
                            self.mark(27, p.pos[0], p.pos[1], [0.68, 0.34], ang, [0.85, 0.94, 0.98, 1.0]);
                        }
                        let m = 1.0 * u;
                        if p.pos[0] < m || p.pos[0] > self.w - m { p.vel[0] = -p.vel[0]; p.pos[0] = p.pos[0].clamp(m, self.w - m); }
                        if p.pos[1] < m || p.pos[1] > self.h - m { p.vel[1] = -p.vel[1]; p.pos[1] = p.pos[1].clamp(m, self.h - m); }
                    }
                    gone = p.age > 42.0;
                }
                PropKind::Anvil => {
                    // Heavy cast-iron anvil rests on the screen, sliding slowly when pulled by the Magnet!
                    let spd = p.vel[0].hypot(p.vel[1]);
                    if spd > 0.02 {
                        p.pos[0] = (p.pos[0] + p.vel[0] * u * dt).clamp(1.4 * u, self.w - 1.4 * u);
                        p.pos[1] = (p.pos[1] + p.vel[1] * u * dt).clamp(1.4 * u, self.h - 1.4 * u);
                        let drag = (-6.5 * dt).exp();
                        p.vel[0] *= drag;
                        p.vel[1] *= drag;
                        self.kill_termites(p.pos[0], p.pos[1], 1.6);
                        // Sliding heavy cast-iron anvil plows through standing bowling pins!
                        if spd > 1.8 {
                            let mut hit_pin = false;
                            let mut remaining = 0usize;
                            for j in 0..self.props.len() {
                                if j != i
                                    && let PropKind::Pin { knocked: false } = self.props[j].kind
                                {
                                    let d = (self.props[j].pos[0] - p.pos[0]).hypot(self.props[j].pos[1] - p.pos[1]);
                                    if d < 1.85 * u {
                                        hit_pin = true;
                                        self.props[j].kind = PropKind::Pin { knocked: true };
                                        self.props[j].age = 0.0;
                                        self.props[j].vel = [p.vel[0] * 1.1 + self.rng.s() * 6.0, p.vel[1] * 1.1 - 8.0];
                                        self.props[j].roll = [0.0, self.rng.s() * 14.0];
                                    } else {
                                        remaining += 1;
                                    }
                                }
                            }
                            if hit_pin {
                                self.play(Sfx::Pins, 0.9, p.pos[0]);
                                if remaining == 0 {
                                    self.trigger_bowling_clear();
                                }
                            }
                        }
                        if spd > 1.2 && self.rng.f() < dt * 14.0 {
                            self.sparks(p.pos[0], p.pos[1] + 0.5 * u, 2, 7.0, [1.0, 0.78, 0.35, 1.0]);
                        }
                    } else {
                        p.vel = [0.0; 2];
                    }
                    gone = false;
                }
                PropKind::Pin { knocked } => {
                    if knocked {
                        p.vel[1] += 42.0 * dt;
                        p.pos[0] += p.vel[0] * u * dt;
                        p.pos[1] += p.vel[1] * u * dt;
                        p.roll[0] += p.roll[1] * dt;
                        // Pin-to-pin chain knockdowns (realistic momentum transfer: slow edge hits stop at 1-3 pins, fast pocket hits chain to 10!)
                        let pspd = p.vel[0].hypot(p.vel[1]);
                        let mut hit_pin = false;
                        let mut remaining = 0usize;
                        for j in 0..self.props.len() {
                            if j != i {
                                if let PropKind::Pin { knocked: false } = self.props[j].kind {
                                    let d = (self.props[j].pos[0] - p.pos[0]).hypot(self.props[j].pos[1] - p.pos[1]);
                                    if d < 1.08 * u && pspd > 7.5 {
                                        hit_pin = true;
                                        self.props[j].kind = PropKind::Pin { knocked: true };
                                        self.props[j].age = 0.0;
                                        let dir = (self.props[j].pos[1] - p.pos[1]).atan2(self.props[j].pos[0] - p.pos[0]);
                                        let nspd = (pspd * 0.68).clamp(8.0, 26.0);
                                        self.props[j].vel = [dir.cos() * nspd + self.rng.s() * 3.5, dir.sin() * nspd - 6.5];
                                        self.props[j].roll = [0.0, self.rng.s() * (nspd * 0.7)];
                                    } else {
                                        remaining += 1;
                                    }
                                }
                            }
                        }
                        if hit_pin {
                            self.play(Sfx::Pins, 0.85, p.pos[0]);
                            if remaining == 0 {
                                self.trigger_bowling_clear();
                            }
                        }
                    }
                    gone = knocked && (p.pos[1] > self.h + 2.5 * u || p.age > 3.5);
                }
                PropKind::Lob { tool } => {
                    const FLIGHT: f32 = 0.36;
                    let step = dt.min((FLIGHT - (p.age - dt)).max(0.0));
                    p.pos[0] += p.vel[0] * u * step;
                    p.pos[1] += p.vel[1] * u * step;
                    p.roll[0] += 8.0 * step;
                    gone = p.age >= FLIGHT;
                    if gone {
                        let [tx, ty] = p.pos;
                        if tool == PIE {
                            self.play(Sfx::Pie, 1.0, tx);
                            self.shake = self.shake.max(0.2);
                            self.kill_termites(tx, ty, 2.5);
                            let (r, a) = (self.rng.range(2.6, 3.1), self.rng.f() * TAU);
                            self.mark(14, tx, ty, [r, r], a, [0.0; 4]);
                            self.tint(tx, ty, 2.2, Some(0.95), 1.0);
                            for _ in 0..32 {
                                let (a, v) = (self.rng.f() * TAU, self.rng.range(4.0, 17.0));
                                let (life, size) = (self.rng.range(0.25, 0.55), self.rng.range(0.07, 0.24));
                                let mut pt = self.spawn(Kind::Paint, [tx, ty, 0.4], life, size);
                                pt.vel = [a.cos() * v, a.sin() * v, 3.0];
                                pt.gravity = 12.0;
                                pt.color = [1.0, 0.96, 0.88, 1.0];
                                pt.flag = usize::MAX;
                                self.push(pt);
                            }
                        } else {
                            self.play(Sfx::EggCrack, 0.95, tx);
                            self.kill_termites(tx, ty, 1.9);
                            let a = self.rng.f() * TAU;
                            self.mark(20, tx, ty, [2.2, 2.0], a, [0.97, 0.96, 0.91, 2.0]);
                            self.mark(20, tx, ty, [0.88, 0.88], 0.0, [1.0, 0.76, 0.04, 2.0]);
                            for _ in 0..6 {
                                let (ox, life) = (self.rng.s() * 0.55 * u, self.rng.range(1.4, 2.8));
                                let mut d = self.spawn(Kind::Drip, [tx + ox, ty, 0.12], life, 0.16);
                                d.vel = [0.0, self.rng.range(1.2, 3.0), 0.0];
                                d.color = [1.0, 0.76, 0.04, 1.0];
                                d.flag = 1;
                                self.push(d);
                            }
                        }
                    }
                }
                PropKind::Duck => {
                    if self.rng.f() < dt * 40.0 {
                        self.sparks(p.pos[0] - 0.08 * u, p.pos[1] - 1.5 * u, 1, 5.0, [1.0, 0.7, 0.2, 1.0]);
                    }
                    gone = p.age >= DUCK_FUSE;
                }
                PropKind::Timed(tool) => {
                    let fuse = Self::timed_fuse(tool);
                    if tool == C4_BOMB {
                        // Accelerating Counter-Strike C4 beep!
                        let interval = (0.48 * (1.0 - p.age / fuse * 0.78)).max(0.09);
                        p.travelled += dt;
                        if p.travelled >= interval {
                            p.travelled = 0.0;
                            self.play(Sfx::C4Beep, 0.9, p.pos[0]);
                        }
                    }
                    if tool == MONKEY_BOMB {
                        // attracts termites toward the monkey bomb + rhythmic cymbal claps!
                        p.travelled += dt;
                        if p.travelled >= 0.36 {
                            p.travelled = 0.0;
                            self.play(Sfx::CymbalClap, 0.75, p.pos[0]);
                        }
                        for t in &mut self.termites {
                            t.heading = (p.pos[1] - t.pos[1]).atan2(p.pos[0] - t.pos[0]);
                        }
                    } else if tool == SUPER_SHEEP {
                        // Worms-style Super Sheep smoothly steers toward the mouse cursor leaving rainbow cape sparks!
                        let (dx, dy) = (self.last[0] - p.pos[0], self.last[1] - p.pos[1]);
                        let dist = dx.hypot(dy).max(1.0);
                        p.vel[0] += (dx / dist * 16.0 - p.vel[0]) * (dt * 3.5).min(1.0);
                        p.vel[1] += (dy / dist * 16.0 - p.vel[1]) * (dt * 3.5).min(1.0);
                        p.pos[0] = (p.pos[0] + p.vel[0] * u * dt).clamp(u, self.w - u);
                        p.pos[1] = (p.pos[1] + p.vel[1] * u * dt).clamp(u, self.h - u);
                    } else if tool == CREEPER {
                        p.pos[0] = (p.pos[0] + p.vel[0] * u * dt).clamp(u, self.w - u);
                        p.pos[1] = (p.pos[1] + p.vel[1] * u * dt).clamp(u, self.h - u);
                        if p.pos[0] <= u || p.pos[0] >= self.w - u { p.vel[0] = -p.vel[0]; }
                        if p.pos[1] <= u || p.pos[1] >= self.h - u { p.vel[1] = -p.vel[1]; }
                    } else if p.vel[0].hypot(p.vel[1]) > 0.02 {
                        // Stationary timed bombs (C4, Holy Grenade, Dynamite, TNT) slide smoothly when pulled by Magnet or knocked back!
                        p.pos[0] = (p.pos[0] + p.vel[0] * u * dt).clamp(u, self.w - u);
                        p.pos[1] = (p.pos[1] + p.vel[1] * u * dt).clamp(u, self.h - u);
                        let drag = (-5.5 * dt).exp();
                        p.vel[0] *= drag;
                        p.vel[1] *= drag;
                    }
                    if self.rng.f() < dt * 25.0 {
                        let col = if tool == CREEPER { [0.2, 1.0, 0.3, 1.0] } else { [1.0, 0.65, 0.15, 1.0] };
                        self.sparks(p.pos[0], p.pos[1] - 0.8 * u, 1, 6.0, col);
                    }
                    gone = p.age >= fuse;
                }
                PropKind::Rover(tool) => {
                    let max_age = match tool {
                        STEAMROLLER => 3.5,
                        BOOMERANG => 1.6,
                        FIREWORK => 0.9,
                        TETROMINO => 4.0,
                        SACKBOY => 9.0,
                        _ => 4.2,
                    };
                    let sackboy_popit = tool == SACKBOY && (p.age % 1.8) > 1.05;
                    if tool == BOOMERANG {
                        // curves out in a graceful 2D arc and returns!
                        let k = p.age / max_age;
                        let side = (k * PI).cos() * 0.55;
                        let perp = [-p.vel[1], p.vel[0]];
                        p.pos[0] += (p.vel[0] * (1.0 - 2.0 * k) + perp[0] * side) * u * dt;
                        p.pos[1] += (p.vel[1] * (1.0 - 2.0 * k) + perp[1] * side) * u * dt;
                    } else if tool == TETROMINO {
                        p.vel[1] += 28.0 * dt;
                        p.pos[1] += p.vel[1] * u * dt;
                    } else if !sackboy_popit {
                        p.pos[0] += p.vel[0] * u * dt;
                        p.pos[1] += p.vel[1] * u * dt;
                    }
                    if tool == CHICKEN {
                        p.roll[1] += dt * 7.5;
                    } else if tool == SACKBOY {
                        if !sackboy_popit {
                            p.roll[1] += dt * 7.0;
                            p.travelled = 0.0;
                            if self.rng.f() < dt * 1.6 {
                                let da = self.rng.s() * 1.2;
                                let (s, c) = da.sin_cos();
                                p.vel = [p.vel[0] * c - p.vel[1] * s, p.vel[0] * s + p.vel[1] * c];
                            }
                        } else {
                            // Sackboy stops, pulls out his glowing Popit string, and aims a sticker/prop!
                            let phase = (p.age % 1.8) - 1.05;
                            let dir = p.vel[1].atan2(p.vel[0]);
                            let reach = 2.1 * u;
                            let tx = (p.pos[0] + dir.cos() * reach).clamp(u, self.w - u);
                            let ty = (p.pos[1] + dir.sin() * reach).clamp(u, self.h - u);
                            // Glowing LittleBigPlanet Popit thread from Sackboy's hand to the target!
                            let mx = (p.pos[0] + tx) * 0.5;
                            let my = (p.pos[1] + ty) * 0.5;
                            let mut thread = self.spawn(Kind::Beam, [mx, my, 0.7], 0.06, 0.16);
                            thread.rot = (ty - p.pos[1]).atan2(tx - p.pos[0]);
                            thread.color = [1.0, 0.42, 0.85, 6.5];
                            self.push(thread);
                            // Floating Popit cursor bubble at the end of the thread
                            let mut bub = self.spawn(Kind::Glow, [tx, ty, 0.6], 0.06, 1.35);
                            bub.color = [1.0, 0.55, 0.92, 1.0];
                            self.push(bub);
                            if phase >= 0.48 && p.travelled < 0.5 {
                                p.travelled = 1.0;
                                let item = self.rng.below(8);
                                let col = match item {
                                    0 => [0.95, 0.14, 0.34],
                                    1 => [1.00, 0.82, 0.10],
                                    3 => [1.00, 0.86, 0.12],
                                    5 => [0.68, 0.49, 0.30],
                                    6 => [0.96, 0.34, 0.64],
                                    7 => [0.76, 0.54, 0.28],
                                    _ => PAINTS[self.rng.below(PAINTS.len())],
                                };
                                let rot = self.rng.s() * 0.45;
                                let sz = if item >= 5 { self.rng.range(1.5, 2.0) } else { self.rng.range(1.2, 1.6) };
                                self.mark(24, tx, ty, [sz, sz], rot, [col[0], col[1], col[2], item as f32]);
                                self.play(if item >= 5 { Sfx::Stamp } else { Sfx::StickerPop }, 0.85, tx);
                                self.sparks(tx, ty, 12, 14.0, [col[0], col[1], col[2], 1.0]);
                            }
                        }
                    } else if tool == STEAMROLLER {
                        self.hold(Loop::Roll, 0.8, p.pos[0]);
                    } else if tool == BOOMERANG {
                        self.hold(Loop::Boomerang, 0.75, p.pos[0]);
                    }
                    // Portal teleportation for rovers!
                    if !matches!(tool, STEAMROLLER | TETROMINO) {
                        if let Some((out, nv)) = self.portal_exit(p.pos, p.vel) {
                            p.pos = out;
                            p.vel = nv;
                            self.play(Sfx::Portal, 0.75, out[0]);
                            self.sparks(out[0], out[1], 10, 12.0, [0.3, 0.85, 1.0, 1.0]);
                        }
                    }
                    // bounce off edges for shell/sonic/pikachu/chicken/pacman/snowball
                    if !matches!(tool, STEAMROLLER | BOOMERANG | FIREWORK | TETROMINO) {
                        let m = 1.0 * u;
                        let mut bounced = false;
                        if p.pos[0] < m || p.pos[0] > self.w - m { p.vel[0] = -p.vel[0]; p.pos[0] = p.pos[0].clamp(m, self.w - m); bounced = true; }
                        if p.pos[1] < m || p.pos[1] > self.h - m { p.vel[1] = -p.vel[1]; p.pos[1] = p.pos[1].clamp(m, self.h - m); bounced = true; }
                        if bounced {
                            let sfx = match tool {
                                SNOWBALL => Sfx::SnowThump,
                                CHICKEN => Sfx::Cluck,
                                SONIC => Sfx::SonicRing,
                                PAC_MAN => Sfx::PacChomp,
                                GREEN_SHELL => Sfx::ShellBonk,
                                SACKBOY => Sfx::StickerPop,
                                _ => Sfx::Smash(3),
                            };
                            self.play(sfx, 0.7, p.pos[0]);
                        }
                    }
                    let speed_scale = if tool == BOOMERANG { (1.0 - 2.0 * (p.age / max_age)).abs() } else { 1.0 };
                    let dist_step = p.vel[0].hypot(p.vel[1]) * speed_scale * dt;
                    p.travelled += dist_step;
                    if tool == SNOWBALL {
                        p.roll[0] = (p.roll[0] + dist_step * 0.025).min(1.0);
                    }
                    if tool != SACKBOY && p.travelled > 0.65 {
                        p.travelled = 0.0;
                        let [px, py] = p.pos;
                        let eaten = self.kill_termites(px, py, 1.5);
                        if tool == SNOWBALL && eaten > 0 {
                            p.roll[0] = (p.roll[0] + eaten as f32 * 0.14).min(1.0);
                        }
                        match tool {
                            CHICKEN => {
                                self.mark(1, px, py, [0.45, 0.45], 0.0, [0.0; 4]);
                                if self.rng.f() < 0.25 {
                                    self.play(Sfx::Cluck, 0.7, px);
                                }
                                if self.rng.f() < 0.35 {
                                    self.mark(20, px, py, [0.95, 0.95], 0.0, [0.97, 0.96, 0.90, 2.0]);
                                    self.mark(20, px, py, [0.45, 0.45], 0.0, [1.0, 0.76, 0.04, 2.0]);
                                }
                            }
                            SNOWBALL => {
                                let r = 0.85 + p.roll[0] * 1.65;
                                let a = self.rng.f() * TAU;
                                self.mark(17, px, py, [r, r], a, [0.0; 4]);
                                self.sparks(px, py, 5, 8.0, [0.88, 0.96, 1.0, 1.0]);
                            }
                            STEAMROLLER => {
                                self.mark(15, px, py, [2.2, 2.6], 0.0, [0.35, 0.45, 0.0, 0.0]);
                                self.cracks(px, py, 3, (0.8, 2.0), 0.04);
                                self.dandelions.retain(|d| (d.pos[0] - px).hypot(d.pos[1] - py) > 2.6 * u);
                                self.knock_pins_near(px, py, 2.6, p.vel[0], p.vel[1]);
                                self.shake = self.shake.max(0.28);
                            }
                            GREEN_SHELL => {
                                self.mark(1, px, py, [0.85, 0.85], 0.0, [0.0; 4]);
                                self.cracks(px, py, 4, (0.8, 1.8), 0.035);
                                self.sparks(px, py, 4, 10.0, [0.2, 0.95, 0.3, 1.0]);
                                self.knock_pins_near(px, py, 1.55, p.vel[0], p.vel[1]);
                                // Ricochet off cast-iron Anvils with metallic clang & sparks!
                                if let Some(anvil) = self.props.iter().find(|q| matches!(q.kind, PropKind::Anvil) && (q.pos[0] - px).hypot(q.pos[1] - py) < 1.85 * u) {
                                    let nx = px - anvil.pos[0];
                                    let ny = py - anvil.pos[1];
                                    let nl = nx.hypot(ny).max(1.0);
                                    let spd = p.vel[0].hypot(p.vel[1]).max(14.0);
                                    p.vel = [nx / nl * spd, ny / nl * spd];
                                    self.play(Sfx::Clang, 0.85, px);
                                    self.sparks(px, py, 12, 16.0, [1.0, 0.86, 0.32, 1.0]);
                                }
                            }
                            BOOMERANG => {
                                let a = p.vel[1].atan2(p.vel[0]);
                                self.mark(9, px, py, [0.7, 0.14], a, [0.06, 0.32, 0.0, 0.0]);
                                self.sparks(px, py, 3, 8.0, [0.2, 0.7, 1.0, 1.0]);
                                self.knock_pins_near(px, py, 1.55, p.vel[0], p.vel[1]);
                            }
                            PIKACHU => {
                                let ba = self.rng.f() * TAU;
                                self.mark(23, px, py, [1.6, 0.45], ba, [1.0, 0.92, 0.15, 1.0]);
                                self.mark(3, px, py, [0.55, 0.55], 0.0, [1.0, 0.0, 0.0, 0.0]);
                                self.sparks(px, py, 8, 16.0, [1.0, 0.92, 0.15, 1.0]);
                                self.zap = ([px, py], 0.8);
                                self.play(Sfx::PikaZap, 0.65, px);
                            }
                            SONIC => {
                                // Iconic spinning Golden Sonic Rings!
                                let rrot = self.rng.s() * 0.35;
                                self.mark(29, px, py, [0.85, 0.85], rrot, [1.0, 0.85, 0.10, 1.0]);
                                self.sparks(px, py, 8, 15.0, [1.0, 0.85, 0.10, 1.0]);
                                if self.rng.f() < 0.35 { self.play(Sfx::SonicRing, 0.65, px); }
                            }
                            PAC_MAN => {
                                let dx = self.last[0] - px;
                                let dy = self.last[1] - py;
                                let dist = dx.hypot(dy).max(1.0);
                                p.vel[0] += (dx / dist * 14.0 - p.vel[0]) * 0.25;
                                p.vel[1] += (dy / dist * 14.0 - p.vel[1]) * 0.25;
                                self.mark(18, px, py, [1.05, 1.05], 0.0, [0.0, 0.0, 0.0, 4.0]);
                                self.play(Sfx::PacChomp, 0.6, px);
                            }
                            SACKBOY => {
                                // Sackboy joyfully places LittleBigPlanet Popit stickers (0..4) AND 3D craft props (5..7: cardboard, pink sponge, bolted wood)!
                                let item = self.rng.below(8);
                                let col = match item {
                                    0 => [0.95, 0.14, 0.34], // crimson felt heart
                                    1 => [1.00, 0.82, 0.10], // golden star
                                    3 => [1.00, 0.86, 0.12], // smiley badge
                                    5 => [0.68, 0.49, 0.30], // cardboard prop
                                    6 => [0.96, 0.34, 0.64], // pink sponge prop
                                    7 => [0.76, 0.54, 0.28], // bolted wood plank prop
                                    _ => PAINTS[self.rng.below(PAINTS.len())],
                                };
                                let rot = self.rng.s() * 0.45;
                                let sz = if item >= 5 { self.rng.range(1.45, 1.95) } else { self.rng.range(1.15, 1.55) };
                                self.mark(24, px, py, [sz, sz], rot, [col[0], col[1], col[2], item as f32]);
                                self.play(if item >= 5 { Sfx::Stamp } else { Sfx::StickerPop }, 0.82, px);
                                self.sparks(px, py, 8, 12.0, [col[0], col[1], col[2], 1.0]);
                            }
                            FIREWORK => {
                                self.sparks(px, py, 4, 8.0, [1.0, 0.7, 0.2, 1.0]);
                            }
                            _ => {}
                        }
                    }
                    let tetris_floor = if tool == TETROMINO {
                        let cell = 0.9 * u;
                        let col = p.roll[0].round() as isize;
                        let shape = (p.roll[1].round() as usize) % 5;
                        let cells: &[(isize, u16)] = match shape {
                            0 => &[(-1, 0), (0, 0), (1, 0), (0, 1)],  // T
                            1 => &[(0, 0), (1, 0), (0, 1), (1, 1)],   // O
                            2 => &[(-1, 0), (0, 0), (1, 0), (2, 0)],  // I
                            3 => &[(-1, 0), (0, 0), (1, 0), (1, 1)],  // L
                            _ => &[(-1, 0), (0, 0), (1, 0), (-1, 1)], // J
                        };
                        let base_h = cells
                            .iter()
                            .filter_map(|&(dx, _)| usize::try_from(col + dx).ok().and_then(|c| self.tetris_heights.get(c).copied()))
                            .max()
                            .unwrap_or(0);
                        (self.h - (0.5 + base_h as f32) * cell).max(cell)
                    } else {
                        self.h - 0.8 * u
                    };
                    gone = match tool {
                        BOOMERANG => p.age >= max_age,
                        TETROMINO => p.age >= max_age || p.pos[1] >= tetris_floor,
                        _ => p.age >= max_age || p.pos[0] > self.w + 3.0 * u || p.pos[1] > self.h + 2.0 * u || p.pos[1] < -2.0 * u,
                    };
                    if tool == TETROMINO && gone {
                        p.pos[1] = tetris_floor;
                    }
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
                    if let Some((out, nv)) = self.portal_exit(p.pos, p.vel) {
                        p.pos = out;
                        p.vel = nv;
                        self.play(Sfx::Portal, 0.85, out[0]);
                        self.sparks(out[0], out[1], 12, 14.0, [1.0, 0.55, 0.15, 1.0]);
                    }
                    p.travelled += v * dt;
                    // Check bowling ball collisions against standing bowling pins (realistic glancing vs pocket hits -> 1 to 10 pins!)
                    let mut hit_any = false;
                    let mut remaining = 0usize;
                    for j in 0..self.props.len() {
                        if let PropKind::Pin { knocked: false } = self.props[j].kind {
                            let d = (self.props[j].pos[0] - p.pos[0]).hypot(self.props[j].pos[1] - p.pos[1]);
                            if d < 1.28 * u {
                                hit_any = true;
                                self.props[j].kind = PropKind::Pin { knocked: true };
                                self.props[j].age = 0.0;
                                let dir = (self.props[j].pos[1] - p.pos[1]).atan2(self.props[j].pos[0] - p.pos[0]);
                                // Central hit = violent scatter (chain to 10); glancing edge hit = gentle wobble/tip (1-3 pins)
                                let centrality = (1.0 - d / (1.32 * u)).clamp(0.22, 1.0);
                                let spd = (v * (0.42 + 0.65 * centrality)).clamp(6.0, 34.0);
                                self.props[j].vel = [dir.cos() * spd + self.rng.s() * 4.0, dir.sin() * spd - (4.0 + 7.0 * centrality)];
                                self.props[j].roll = [0.0, self.rng.s() * (5.0 + 16.0 * centrality)];
                            } else {
                                remaining += 1;
                            }
                        }
                    }
                    if hit_any {
                        self.play(Sfx::Pins, 1.0, p.pos[0]);
                        self.shake = self.shake.max(0.35);
                        if remaining == 0 {
                            self.trigger_bowling_clear();
                        }
                    }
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
                match p.kind {
                    PropKind::Duck => self.explode(p.pos[0], p.pos[1], true),
                    PropKind::Timed(tool) => {
                        self.explode(p.pos[0], p.pos[1], false);
                        if tool == CREEPER {
                            // Minecraft square crater blocks!
                            for bx in -2..=2 {
                                for by in -2..=2 {
                                    if (bx * bx + by * by) <= 5 {
                                        self.mark(18, p.pos[0] + bx as f32 * 0.9 * u, p.pos[1] + by as f32 * 0.9 * u, [0.48, 0.48], 0.0, [0.08, 0.08, 0.09, 3.0]);
                                    }
                                }
                            }
                        } else if tool == TNT_CRATE {
                            // Crash Bandicoot TNT domino chain-ignition of nearby TNT crates + wood splinters!
                            let fuse = Self::timed_fuse(TNT_CRATE);
                            for other in &mut self.props {
                                if matches!(other.kind, PropKind::Timed(TNT_CRATE))
                                    && (other.pos[0] - p.pos[0]).hypot(other.pos[1] - p.pos[1]) < 9.0 * u
                                {
                                    other.age = other.age.max(fuse - 0.22);
                                }
                            }
                            for _ in 0..16 {
                                let s = self.rng.range(0.12, 0.28);
                                self.debris(Kind::Splinter, p.pos[0], p.pos[1], s);
                            }
                        } else if tool == C4_BOMB {
                            // Counter-Strike cascading C4 chain detonation across all planted C4s!
                            let fuse = Self::timed_fuse(C4_BOMB);
                            for other in &mut self.props {
                                if matches!(other.kind, PropKind::Timed(C4_BOMB)) {
                                    other.age = other.age.max(fuse - 0.18);
                                }
                            }
                        } else if tool == DYNAMITE {
                            // 3-stick cluster sub-bursts around the primary dynamite blast!
                            for k in 0..3 {
                                let ang = k as f32 * (TAU / 3.0) + self.rng.s() * 0.35;
                                let dist = self.rng.range(1.6, 2.6) * u;
                                let (bx, by) = (p.pos[0] + ang.cos() * dist, p.pos[1] + ang.sin() * dist);
                                let sa = self.rng.f() * TAU;
                                self.mark(3, bx, by, [1.35, 1.35], sa, [0.95, 0.0, 0.0, 0.0]);
                                self.cracks(bx, by, 5, (1.2, 2.6), 0.045);
                                self.sparks(bx, by, 12, 18.0, [1.0, 0.55, 0.12, 1.0]);
                            }
                        } else if tool == HOLY_GRENADE {
                            let mut g = self.spawn(Kind::Glow, [p.pos[0], p.pos[1], 0.6], 0.5, 8.0);
                            g.color = [1.0, 0.92, 0.45, 1.0];
                            self.push(g);
                            self.cracks(p.pos[0], p.pos[1], 18, (3.5, 7.0), 0.07);
                        }
                    }
                    PropKind::Rover(FIREWORK) => {
                        let [px, py] = p.pos;
                        self.play(Sfx::Boom, 0.85, px);
                        let mut fl = self.spawn(Kind::Flash, [px, py, 1.0], 0.16, 4.2);
                        fl.grow = 9.0;
                        self.push(fl);
                        let outer_col = PAINTS[self.rng.below(PAINTS.len())];
                        let inner_col = PAINTS[self.rng.below(PAINTS.len())];
                        // 2-ring chrysanthemum firework burst!
                        for i in 0..18 {
                            let a = i as f32 / 18.0 * TAU + self.rng.s() * 0.08;
                            let life = self.rng.range(0.45, 0.85);
                            let mut sp = self.spawn(Kind::Spark, [px, py, 0.6], life, 0.11);
                            let v = self.rng.range(18.0, 24.0);
                            sp.vel = [a.cos() * v, a.sin() * v, 2.5];
                            sp.rot = a;
                            sp.color = [outer_col[0], outer_col[1], outer_col[2], 1.0];
                            self.push(sp);
                        }
                        for i in 0..12 {
                            let a = i as f32 / 12.0 * TAU + self.rng.s() * 0.1;
                            let life = self.rng.range(0.35, 0.65);
                            let mut sp = self.spawn(Kind::Spark, [px, py, 0.6], life, 0.09);
                            let v = self.rng.range(9.0, 14.0);
                            sp.vel = [a.cos() * v, a.sin() * v, 2.0];
                            sp.rot = a;
                            sp.color = [inner_col[0], inner_col[1], inner_col[2], 1.0];
                            self.push(sp);
                        }
                        for k in 0..4 {
                            let col = PAINTS[self.rng.below(PAINTS.len())];
                            let a = k as f32 * 1.57 + self.rng.f();
                            self.mark(4, px + a.cos() * 1.2 * u, py + a.sin() * 1.2 * u, [1.4, 1.4], 0.0, [col[0], col[1], col[2], 1.0]);
                        }
                    }
                    PropKind::Rover(SNOWBALL) => {
                        let [px, py] = p.pos;
                        let r = 1.4 + p.roll[0] * 1.8;
                        self.play(Sfx::SnowThump, 0.9, px);
                        self.mark(17, px, py, [r, r], 0.0, [0.0; 4]);
                        self.sparks(px, py, 22, 16.0, [0.92, 0.97, 1.0, 1.0]);
                    }
                    PropKind::Rover(TETROMINO) => {
                        let cell = 0.9 * u;
                        let col = p.roll[0].round() as isize;
                        let shape = (p.roll[1].round() as usize) % 5;
                        let (cells, col_rgb): (&[(isize, u16)], [f32; 3]) = match shape {
                            0 => (&[(-1, 0), (0, 0), (1, 0), (0, 1)], [0.62, 0.12, 0.96]),  // T purple
                            1 => (&[(0, 0), (1, 0), (0, 1), (1, 1)], [1.00, 0.86, 0.08]),   // O yellow
                            2 => (&[(-1, 0), (0, 0), (1, 0), (2, 0)], [0.08, 0.88, 0.98]),  // I cyan
                            3 => (&[(-1, 0), (0, 0), (1, 0), (1, 1)], [1.00, 0.52, 0.06]),  // L orange
                            _ => (&[(-1, 0), (0, 0), (1, 0), (-1, 1)], [0.10, 0.34, 0.98]), // J blue
                        };
                        let base_h = cells
                            .iter()
                            .filter_map(|&(dx, _)| usize::try_from(col + dx).ok().and_then(|c| self.tetris_heights.get(c).copied()))
                            .max()
                            .unwrap_or(0);
                        for &(dx, dy) in cells {
                            if let Ok(c) = usize::try_from(col + dx)
                                && c < self.tetris_heights.len()
                            {
                                let row = base_h + dy;
                                self.tetris_heights[c] = self.tetris_heights[c].max(row + 1);
                                let bx = (c as f32 + 0.5) * cell;
                                let by = self.h - (0.5 + row as f32) * cell;
                                if by >= -cell {
                                    self.mark(18, bx, by, [0.45, 0.45], 0.0, [col_rgb[0], col_rgb[1], col_rgb[2], 3.0]);
                                    self.kill_termites(bx, by, 0.7);
                                }
                            }
                        }
                        self.play(Sfx::TetrisDrop, 0.85, p.pos[0]);
                        self.shake = self.shake.max(0.25);
                    }
                    _ => {}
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
            // Pull ALL active props and dandelions toward the black hole!
            self.dandelions.retain(|d| (d.pos[0] - x).hypot(d.pos[1] - y) > self.hole * 1.4 * u);
            let mut pi = 0;
            while pi < self.props.len() {
                let d = [x - self.props[pi].pos[0], y - self.props[pi].pos[1]];
                let r = (d[0].hypot(d[1]) / u).max(0.25);
                let pull = (18.0 * self.hole / (r * r + 1.0)).min(16.0) * dt;
                if let PropKind::Pin { knocked: false } = self.props[pi].kind {
                    if r < self.hole * 2.5 {
                        self.props[pi].kind = PropKind::Pin { knocked: true };
                        self.props[pi].age = 0.0;
                    }
                }
                self.props[pi].vel[0] += d[0] / (r * u) * pull;
                self.props[pi].vel[1] += d[1] / (r * u) * pull;
                if matches!(self.props[pi].kind, PropKind::Duck | PropKind::Zombie | PropKind::Tortoise { .. } | PropKind::Snail { .. }) {
                    self.props[pi].pos[0] += d[0] / (r * u) * pull * u * 0.45;
                    self.props[pi].pos[1] += d[1] / (r * u) * pull * u * 0.45;
                }
                if r < self.hole * 0.75 {
                    self.props.swap_remove(pi);
                    continue;
                }
                pi += 1;
            }
        } else if self.hole > 0.0 {
            let before = self.hole;
            if before == self.hole_radius {
                self.play(Sfx::Collapse, 0.9, self.hole_at[0]);
            }
            self.hole = (self.hole - dt * 9.0).max(0.0);
            if self.hole == 0.0 {
                let [x, y] = self.hole_at;
                let r = self.hole_radius.max(0.85);
                // Leave a large, permanent gravitational-lensing vortex warping the desktop pixels!
                self.mark(11, x, y, [r * 3.4, r * 3.4], 0.0, [0.0; 4]);
                self.tint(x, y, r * 1.1, Some(0.0), 1.0);
                self.cracks(x, y, 12, (r * 1.3, r * 2.4), 0.045);
                self.shake = self.shake.max(0.35 * r);
                let mut g = self.spawn(Kind::Glow, [x, y, 0.3], 0.32, r * 3.2);
                g.color = [1.0, 0.72, 0.42, 1.0];
                self.push(g);
                for _ in 0..(r * 18.0) as usize {
                    let s = self.rng.range(0.1, 0.3);
                    self.debris(Kind::Shard, x, y, s);
                }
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
            self.lift = if matches!(self.tool, ANVIL | PIANO | METEORITE) { 1.8 + 0.1 * (self.time * 2.0).sin() } else { 0.0 };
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
            METEORITE => {
                const FALL: f32 = 0.20;
                self.lift = if t < FALL { 9.5 * (1.0 - (t / FALL).powi(2)) } else { 1.8 * ease(0.55, 0.95) };
                let back = ease(0.55, 0.95);
                self.hand = [(tx - x) * (1.0 - back), (ty - y) * (1.0 - back)];
                if hit(FALL) {
                    self.explode(tx, ty, false);
                    for _ in 0..10 {
                        let (ox, oy, life) = (self.rng.s() * 1.5 * u, self.rng.s() * 1.5 * u, self.rng.range(1.2, 2.6));
                        let mut f = self.spawn(Kind::Fire, [tx + ox, ty + oy, 0.6], life, 0.85);
                        f.flag = 1;
                        self.push(f);
                    }
                }
                if t > 0.95 {
                    self.gesture = None;
                }
            }
            PIANO => {
                const FALL: f32 = 0.22;
                self.lift = if t < FALL { 9.5 * (1.0 - (t / FALL).powi(2)) } else { 1.8 * ease(0.65, 1.1) };
                let back = ease(0.65, 1.1);
                self.hand = [(tx - x) * (1.0 - back), (ty - y) * (1.0 - back)];
                if hit(FALL) {
                    self.play(Sfx::PianoCrash, 1.0, tx);
                    self.shake = 1.0;
                    self.kill_termites(tx, ty, 3.8);
                    self.mark(15, tx, ty, [3.4, 2.7], 0.0, [0.65, 0.55, 0.0, 0.0]);
                    let krot = self.rng.s() * 0.35;
                    self.mark(31, tx, ty, [2.8, 1.8], krot, [0.0; 4]);
                    self.cracks(tx, ty, 16, (2.5, 5.8), 0.065);
                    self.tint(tx, ty, 2.4, Some(0.10), 0.75);
                    for i in 0..28 {
                        let (ox, sz) = (self.rng.s() * 2.2 * u, self.rng.range(0.14, 0.34));
                        let mut p = self.spawn(Kind::Shard, [tx + ox, ty, 0.8], 5.5, sz);
                        p.vel = [self.rng.s() * 20.0, -self.rng.range(7.0, 20.0), 3.5];
                        p.spin = self.rng.s() * 14.0;
                        p.color = if i % 3 == 0 { [0.04, 0.04, 0.05, 1.0] } else { [0.97, 0.97, 0.95, 1.0] };
                        self.push(p);
                    }
                }
                if t > 1.1 {
                    self.gesture = None;
                }
            }
            ANVIL => {
                const FALL: f32 = 0.16;
                self.lift = if t < FALL { 7.0 * (1.0 - (t / FALL).powi(2)) } else { 1.6 * ease(0.28, 0.45) };
                self.hidden = t >= FALL && t < 0.28;
                let back = ease(0.28, 0.45);
                self.hand = [(tx - x) * (1.0 - back), (ty - y) * (1.0 - back)];
                if hit(FALL) {
                    self.play(Sfx::Anvil, 1.0, tx);
                    self.shake = 0.8;
                    self.kill_termites(tx, ty, 3.0);
                    self.mark(15, tx, ty, [2.7, 2.3], 0.0, [0.55, 0.45, 0.0, 0.0]);
                    self.cracks(tx, ty, 13, (2.5, 5.5), 0.06);
                    self.tint(tx, ty, 2.0, Some(0.12), 0.7);
                    // Leave the heavy cast-iron anvil sitting on the desktop!
                    let anvils = self.props.iter().filter(|p| matches!(p.kind, PropKind::Anvil)).count();
                    if anvils >= 12 {
                        if let Some(old) = self.props.iter().position(|p| matches!(p.kind, PropKind::Anvil)) {
                            self.props.remove(old);
                        }
                    }
                    self.props.push(Prop { kind: PropKind::Anvil, pos: [tx, ty], vel: [0.0; 2], age: 0.0, roll: [0.0; 2], travelled: 0.0 });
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
                if t > 0.45 {
                    self.hidden = false;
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
                    // Playful cat swipe bats nearby props sideways!
                    let sx = a.cos() * 24.0;
                    let sy = a.sin() * 24.0;
                    for prop in &mut self.props {
                        if (prop.pos[0] - p[0]).hypot(prop.pos[1] - p[1]) < 2.8 * u {
                            prop.vel[0] += sx * 0.45;
                            prop.vel[1] += sy * 0.45 - 3.0;
                            match &mut prop.kind {
                                PropKind::Pin { knocked } if !*knocked => {
                                    *knocked = true;
                                    prop.age = 0.0;
                                }
                                PropKind::Snail { retract } => {
                                    *retract = 1.0;
                                    prop.roll[0] = 2.4;
                                }
                                _ => {}
                            }
                        }
                    }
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
    /// Image distortion around the black hole (1), magnet (2), or clean suction pinch (3).
    pub fn warp(&self, mouse: [f32; 2]) -> [f32; 4] {
        if self.hole > 0.0 {
            [self.hole_at[0], self.hole_at[1], self.hole * self.u, 1.0]
        } else if self.tool == MAGNET && self.press > 0.01 {
            [mouse[0], mouse[1], self.press * 4.2 * self.u, 2.0]
        } else if self.tool == PLUNGER && self.gesture.is_some() {
            [self.target[0], self.target[1], 2.2 * self.u, 3.0]
        } else if matches!(self.tool, KIRBY | VACUUM) && self.press > 0.01 {
            [mouse[0], mouse[1], self.press * 2.2 * self.u, 3.0]
        } else {
            [0.0; 4]
        }
    }

    fn use_tool(&mut self, dt: f32, mut input: Input) {
        let [x, y] = input.mouse;
        let u = self.u;
        if self.ignore_held {
            if !input.left {
                self.ignore_held = false;
            }
            input.left = false;
        }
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
        if let Some((kind, t)) = self.banner {
            self.banner = if t > dt { Some((kind, t - dt)) } else { None };
        }
        // Pack-a-Punch Machine interaction: slide Ray Gun or Thundergun into the top-center machine!
        self.pap_cd = (self.pap_cd - dt).max(0.0);
        if matches!(self.tool, RAY_GUN | THUNDERGUN) {
            let [mx, my, mw, mh] = self.pap_rect();
            let (cx, cy) = (mx + mw * 0.5, my + mh * 0.52);
            let inside_pap = x >= mx && x <= mx + mw && y >= my && y <= my + mh;
            if self.pap_anim > 0.0 {
                self.hidden = true;
                self.pap_anim = (self.pap_anim - dt).max(0.0);
                if self.rng.f() < dt * 26.0 {
                    let col = if self.rng.f() < 0.5 { [0.25, 0.90, 1.0, 1.0] } else { [1.0, 0.25, 0.85, 1.0] };
                    let sx = cx + self.rng.s() * 1.2 * u;
                    let sy = cy + self.rng.s() * 0.5 * u;
                    self.sparks(sx, sy, 3, 14.0, col);
                }
                if self.pap_anim <= 0.0 {
                    self.hidden = false;
                    self.pap = !self.pap;
                    self.pap_cd = 1.8;
                    let col = if self.pap { [1.0, 0.16, 0.65, 1.0] } else { [0.4, 0.85, 1.0, 1.0] };
                    self.sparks(cx, cy, 32, 20.0, col);
                    let mut g = self.spawn(Kind::Glow, [cx, cy, 0.9], 0.40, 3.6);
                    g.color = col;
                    self.push(g);
                }
            } else if inside_pap && self.pap_cd <= 0.0 && (!self.pap || click) {
                self.pap_anim = 1.05;
                self.hidden = true;
                self.play(Sfx::PackAPunch, 1.0, cx);
                self.sparks(cx, cy, 16, 14.0, [0.25, 0.90, 1.0, 1.0]);
            }
        }
        if dt > 0.0 {
            let k = 1.0 - (-18.0 * dt).exp();
            for i in 0..2 {
                self.speed[i] += ((input.mouse[i] - self.last[i]) / u / dt - self.speed[i]) * k;
            }
        }
        match self.tool {
            ANVIL | PIANO | METEORITE | PAW => self.gestures(dt, x, y, click),
            PIE if click && self.props.len() < 24 => {
                self.firing = 1.0;
                self.play(Sfx::Whoosh, 0.8, x);
                let sx = x + 1.8 * u;
                let sy = y + 2.2 * u;
                self.props.push(Prop {
                    kind: PropKind::Lob { tool: PIE },
                    pos: [sx, sy],
                    vel: [(x - sx) / u / 0.36, (y - sy) / u / 0.36],
                    age: 0.0,
                    roll: [0.0; 2],
                    travelled: 0.0,
                });
            }
            BLACK_HOLE => {
                if click && self.hole == 0.0 {
                    self.hole_open = true;
                    self.hole_at = [x, y];
                }
                if !input.left && self.hole_open {
                    self.hole_open = false;
                    self.hole_radius = self.hole;
                }
            }
            DUCK if click && self.non_pin_props() < 16 => {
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
                // Gently pull ferromagnetic props (Anvils, C4, Holy Grenade, Steamroller, etc.) toward the magnet!
                let mut flux_targets: Vec<[f32; 2]> = Vec::new();
                let mut clank_at: Option<f32> = None;
                for p in &mut self.props {
                    let strength = match p.kind {
                        PropKind::Anvil => 26.0,
                        PropKind::Timed(C4_BOMB | HOLY_GRENADE) => 22.0,
                        PropKind::Rover(STEAMROLLER | GREEN_SHELL | BOOMERANG) => 16.0,
                        _ => 0.0,
                    };
                    if strength <= 0.0 {
                        continue;
                    }
                    let (dx, dy) = (x - p.pos[0], y - p.pos[1]);
                    let dist = dx.hypot(dy);
                    let ru = dist / u;
                    if ru > 0.75 && ru < 18.0 {
                        let pull = (strength / (ru * 0.35 + 0.85)).min(24.0) * dt;
                        p.vel[0] += dx / dist * pull;
                        p.vel[1] += dy / dist * pull;
                        if ru < 14.0 {
                            flux_targets.push(p.pos);
                        }
                    } else if ru <= 0.75 && p.vel[0].hypot(p.vel[1]) > 1.8 {
                        p.vel = [0.0; 2];
                        clank_at = Some(p.pos[0]);
                    }
                }
                if let Some(cx) = clank_at {
                    self.play(Sfx::Clang, 0.55, cx);
                    self.sparks(x, y, 8, 10.0, [0.45, 0.85, 1.0, 1.0]);
                }
                // Pull metallic particles (brass bullet shells & metal chunks) toward the magnet
                for pt in &mut self.particles {
                    if matches!(pt.kind, Kind::Shell | Kind::Chunk) {
                        let (dx, dy) = (x - pt.pos[0], y - pt.pos[1]);
                        let dist = dx.hypot(dy).max(1.0);
                        if dist < 15.0 * u {
                            let pull = (32.0 / (dist / u + 0.6)).min(40.0) * dt;
                            pt.vel[0] += dx / dist * pull;
                            pt.vel[1] += dy / dist * pull;
                        }
                    }
                }
                // Shimmering electromagnetic flux arcs snapping from the magnet to attracted metal objects!
                for tgt in flux_targets {
                    if self.rng.f() < dt * 16.0 {
                        let mx = (x + tgt[0]) * 0.5 + self.rng.s() * 0.35 * u;
                        let my = (y + tgt[1]) * 0.5 + self.rng.s() * 0.35 * u;
                        let mut arc = self.spawn(Kind::Beam, [mx, my, 0.65], 0.08, 0.14);
                        arc.rot = (tgt[1] - y).atan2(tgt[0] - x);
                        arc.color = [0.35, 0.78, 1.0, ((tgt[0] - x).hypot(tgt[1] - y) / u).clamp(1.2, 8.0)];
                        self.push(arc);
                    }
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
                    // Suction pop yanks nearby props toward the plunger!
                    for prop in &mut self.props {
                        let (dx, dy) = (x - prop.pos[0], y - prop.pos[1]);
                        let dist = dx.hypot(dy);
                        if dist > 1.0 && dist < 5.5 * u {
                            prop.vel[0] += dx / dist * 20.0;
                            prop.vel[1] += dy / dist * 20.0 - 4.0;
                            if let PropKind::Pin { knocked: false } = prop.kind {
                                prop.kind = PropKind::Pin { knocked: true };
                                prop.age = 0.0;
                            }
                        }
                    }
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
                // Keep pins ALWAYS visible while Bowling is active; auto re-rack at a new random spot after a frame finishes!
                let has_ball = self.props.iter().any(|p| matches!(p.kind, PropKind::Ball));
                if !self.props.iter().any(|p| matches!(p.kind, PropKind::Pin { .. })) {
                    self.rack_pins();
                } else if self.bowling_throw >= 2 && !has_ball && self.cooldown <= -0.6 {
                    // After 2 balls with pins left standing, reset cleanly to a new random rack!
                    self.props.retain(|p| !matches!(p.kind, PropKind::Pin { .. }));
                    self.rack_pins();
                }
                self.hidden = self.cooldown > 0.0;
                if click && self.cooldown <= 0.0 && self.props.len() < 28 {
                    if !self.props.iter().any(|p| matches!(p.kind, PropKind::Pin { knocked: false })) {
                        self.rack_pins();
                    }
                    self.bowling_throw = self.bowling_throw.saturating_add(1);
                    self.cooldown = 0.6;
                    self.hidden = true;
                    // Pure manual aiming: flick direction & speed, or straight up if stationary (ZERO auto-aim!)
                    let mut v = self.speed;
                    let n = v[0].hypot(v[1]);
                    if n < 3.0 {
                        v = [0.0, -28.0];
                    } else {
                        let k = n.clamp(14.0, 44.0) / n;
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
                    self.heat_props(x, y, 2.6);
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
                        let mut b = self.spawn(Kind::Beam, [x + 0.42 * u, y + 0.42 * u, 0.5], 0.10, 0.45);
                        b.rot = PI / 4.0;
                        b.color = [0.65, 0.2, 1.0, 4.2];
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
                    let wx = lx + (x - lx) * k;
                    let wy = ly + (y - ly) * k;
                    self.mark(10, wx, wy, [s, s], a, [0.0; 4]);
                    self.tint(wx, wy, 1.1, None, 1.0);
                    self.extinguish_fire(wx, wy, 2.5);
                    self.dandelions.retain(|d| (d.pos[0] - wx).hypot(d.pos[1] - wy) > 2.2 * u);
                    self.props.retain(|p| !matches!(p.kind, PropKind::Tortoise { .. } | PropKind::Snail { .. } | PropKind::Anvil) || (p.pos[0] - wx).hypot(p.pos[1] - wy) > 2.4 * u);
                    for portal in &mut self.portals {
                        if let Some([px, py]) = *portal
                            && (px - wx).hypot(py - wy) < 2.6 * u
                        {
                            *portal = None;
                        }
                    }
                    // Washing clears stacked Tetris heights in the washed columns
                    let cell = 0.9 * u;
                    let col = (wx / cell) as isize;
                    for dc in -1..=1 {
                        if let Ok(c) = usize::try_from(col + dc)
                            && c < self.tetris_heights.len()
                        {
                            let h_row = ((self.h - wy) / cell).max(0.0) as u16;
                            if h_row < self.tetris_heights[c] {
                                self.tetris_heights[c] = h_row;
                            }
                        }
                    }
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
            _ => self.use_new_tool(dt, input, click, release, first),
        }
    }

    /// Unique effects for the 62 new tools (18..80).
    fn use_new_tool(&mut self, dt: f32, input: Input, click: bool, release: bool, first: usize) {
        let [x, y] = input.mouse;
        let u = self.u;
        match self.tool {
            AXE if click => {
                self.press = 0.85;
                self.motif += 1;
                let heavy = self.motif % 3 == 0; // Every 3rd chop is a deep "TIMBER!" splitting cleave!
                self.kill_termites(x, y, if heavy { 2.8 } else { 2.0 });
                self.play(Sfx::Slash, 1.0, x);
                if heavy {
                    self.play(Sfx::BlockBreak, 0.9, x);
                    self.shake = self.shake.max(0.45);
                }
                // Aligned with the vertical-tilted axe blade (~1.38 rad)!
                let a = 1.38 + self.rng.s() * 0.12;
                let len = if heavy { 4.2 } else { 3.1 };
                let wid = if heavy { 0.34 } else { 0.22 };
                self.mark(9, x, y, [len, wid], a, [if heavy { 0.20 } else { 0.13 }, 0.65, 0.0, 0.0]);
                // Split screen wedges & wood/glass chips flying perpendicular to the blade!
                let perp = a + PI * 0.5;
                for side in [-1.0f32, 1.0] {
                    let mut ch = self.spawn(Kind::Chunk, [x + perp.cos() * side * 0.4 * u, y + perp.sin() * side * 0.4 * u, 0.5], 0.9, if heavy { 0.52 } else { 0.36 });
                    ch.vel = [perp.cos() * side * self.rng.range(9.0, 16.0), perp.sin() * side * self.rng.range(9.0, 16.0) - 5.0, 4.0];
                    ch.gravity = 24.0;
                    ch.spin = side * 12.0;
                    ch.color = self.pixel(x, y);
                    self.push(ch);
                }
                self.cracks(x, y, if heavy { 9 } else { 5 }, (1.6, if heavy { 4.2 } else { 3.0 }), 0.045);
                for _ in 0..if heavy { 28 } else { 18 } { let s = self.rng.range(0.10, 0.28); self.debris(Kind::Splinter, x, y, s); }
            }
            FRYING_PAN if click => {
                self.press = 0.9;
                self.motif += 1;
                self.kill_termites(x, y, 2.8);
                self.play(Sfx::Clang, 1.0, x);
                self.shake = self.shake.max(0.50);
                // Sizzling hot cast-iron pan dent + subtle charred scorch mark (case 3 = scorch!)
                let sc_a = self.rng.f() * TAU;
                self.mark(15, x, y, [2.4, 2.4], 0.0, [0.50, 0.42, 0.0, 0.0]);
                self.mark(3, x, y, [1.85, 1.85], sc_a, [0.35, 0.0, 0.0, 0.0]);
                // Comic knockback: send nearby props flying!
                for p in &mut self.props {
                    let (dx, dy) = (p.pos[0] - x, p.pos[1] - y);
                    let dist = dx.hypot(dy);
                    if dist < 5.5 * u && dist > 1.0 {
                        let k = 28.0 / dist;
                        p.vel[0] += dx * k;
                        p.vel[1] += dy * k - 8.0;
                        if let PropKind::Pin { knocked: false } = p.kind {
                            p.kind = PropKind::Pin { knocked: true };
                            p.age = 0.0;
                        }
                    }
                }
                // Ring of cartoon golden impact stars!
                for i in 0..12 {
                    let ang = i as f32 / 12.0 * TAU + self.rng.s() * 0.15;
                    let mut st = self.spawn(Kind::Spark, [x + ang.cos() * 0.6 * u, y + ang.sin() * 0.6 * u, 0.7], 0.48, 0.18);
                    st.vel = [ang.cos() * 14.0, ang.sin() * 14.0, 2.5];
                    st.color = [1.0, 0.90, 0.15, 1.0];
                    self.push(st);
                }
                // Every 2nd whack fries a sizzling sunny-side-up egg right on the hot skillet spot!
                if self.motif % 2 == 0 {
                    self.play(Sfx::EggCrack, 0.75, x);
                    let ea = self.rng.f() * TAU;
                    self.mark(20, x, y, [1.75, 1.55], ea, [0.97, 0.95, 0.90, 2.0]);
                    self.mark(20, x + 0.12 * u, y - 0.06 * u, [0.62, 0.62], 0.0, [1.0, 0.68, 0.06, 2.0]);
                    for _ in 0..6 {
                        let sx = x + self.rng.s() * 0.8 * u;
                        let sy = y + self.rng.s() * 0.5 * u;
                        let mut sm = self.spawn(Kind::Smoke, [sx, sy, 0.6], 0.85, 0.45);
                        sm.vel = [self.rng.s() * 1.5, -3.5, 0.8];
                        sm.grow = 1.6;
                        sm.color = [0.95, 0.95, 0.96, 0.35];
                        self.push(sm);
                    }
                }
            }
            BOXING_GLOVE if click => {
                self.press = 1.0;
                self.kill_termites(x, y, 2.4);
                self.play(Sfx::Punch, 1.0, x);
                self.shake = self.shake.max(0.65);
                self.mark(15, x, y, [2.5, 2.1], 0.0, [0.58, 0.28, 0.0, 0.0]);
                self.cracks(x, y, 10, (1.6, 3.8), 0.05);
                // Spring-loaded uppercut knockback on nearby props & pins + cartoon impact stars!
                for p in &mut self.props {
                    let (dx, dy) = (p.pos[0] - x, p.pos[1] - y);
                    let dist = dx.hypot(dy);
                    if dist < 5.5 * u && dist > 1.0 {
                        let k = 34.0 / dist;
                        p.vel[0] += dx * k;
                        p.vel[1] += dy * k - 12.0;
                        if let PropKind::Pin { knocked: false } = p.kind {
                            p.kind = PropKind::Pin { knocked: true };
                            p.age = 0.0;
                        }
                    }
                }
                self.sparks(x, y, 14, 16.0, [1.0, 0.86, 0.14, 1.0]);
            }
            FLY_SWATTER if click => {
                self.press = 1.0;
                self.kill_termites(x, y, 3.4);
                self.play(Sfx::Swat, 0.95, x);
                let a = self.rng.s() * 0.2;
                self.mark(20, x, y, [1.65, 1.45], a, [0.10, 0.38, 0.65, 0.0]);
                // Startle nearby snails into their shells and make chickens cluck & leap!
                let mut clucked = false;
                for prop in &mut self.props {
                    let d = (prop.pos[0] - x).hypot(prop.pos[1] - y);
                    if d < 4.5 * u {
                        match &mut prop.kind {
                            PropKind::Snail { retract } => {
                                *retract = 1.0;
                                prop.roll[0] = 2.6;
                            }
                            PropKind::Rover(CHICKEN) => {
                                let dir = (prop.pos[1] - y).atan2(prop.pos[0] - x);
                                prop.vel = [dir.cos() * 14.0, dir.sin() * 14.0 - 6.0];
                                clucked = true;
                            }
                            _ => {}
                        }
                    }
                }
                if clucked {
                    self.play(Sfx::Cluck, 0.95, x);
                }
            }
            EGG => {
                self.hidden = self.cooldown > 0.0;
                if click && self.cooldown <= 0.0 && self.props.len() < 24 {
                    self.cooldown = 0.24;
                    self.hidden = true;
                    self.play(Sfx::Whoosh, 0.78, x);
                    let sx = x + 3.0 * u;
                    let sy = y + 3.2 * u;
                    self.props.push(Prop {
                        kind: PropKind::Lob { tool: EGG },
                        pos: [sx, sy],
                        vel: [(x - sx) / u / 0.36, (y - sy) / u / 0.36],
                        age: 0.0,
                        roll: [0.0; 2],
                        travelled: 0.0,
                    });
                }
            }
            SNOWBALL if click && self.props.len() < 24 => {
                self.play(Sfx::SnowThump, 0.85, x);
                let mut v = self.speed;
                let n = v[0].hypot(v[1]);
                if n < 5.0 {
                    let a = self.rng.f() * TAU;
                    v = [a.cos() * 14.0, a.sin() * 12.0];
                } else {
                    let k = n.clamp(12.0, 26.0) / n;
                    v = [v[0] * k, v[1] * k];
                }
                self.props.push(Prop { kind: PropKind::Rover(SNOWBALL), pos: [x, y], vel: v, age: 0.0, roll: [0.0; 2], travelled: 0.0 });
                self.mark(17, x, y, [1.4, 1.4], 0.0, [0.0; 4]);
            }
            KATANA if input.left => {
                // Fast-flick razor-sharp Iaijutsu steel slash + glowing silver glint beam + cross-cut on rapid flicks!
                let [lx, ly] = self.last;
                let d = (x - lx).hypot(y - ly);
                if click || d > 1.0 {
                    if click { self.play(Sfx::Slash, 0.95, x); }
                    self.kill_termites(x, y, 1.8);
                    let a = (y - ly).atan2(x - lx);
                    self.mark(9, (x + lx) / 2.0, (y + ly) / 2.0, [d / 2.0 / u + 0.28, 0.14], a, [0.032, 0.50, 0.0, 0.0]);
                    if d > 1.1 * u {
                        let mut glint = self.spawn(Kind::Beam, [(x + lx) * 0.5, (y + ly) * 0.5, 0.6], 0.10, 0.16);
                        glint.rot = a;
                        glint.color = [0.88, 0.96, 1.0, (d / u).clamp(1.2, 6.0)];
                        self.push(glint);
                    }
                    self.sparks(x, y, 5, 14.0, [0.90, 0.96, 1.0, 1.0]);
                }
            }
            SCISSORS if input.left => {
                // Rhythmic snip-snip cutting fluttering desktop paper scraps along the drag path!
                let [lx, ly] = self.last;
                let d = (x - lx).hypot(y - ly);
                if click || d > 2.0 {
                    if click || self.cooldown <= 0.0 {
                        self.cooldown = 0.16;
                        self.play(Sfx::Snip, 0.85, x);
                    }
                    self.kill_termites(x, y, 1.5);
                    self.mark(9, (x + lx) / 2.0, (y + ly) / 2.0, [d / 2.0 / u + 0.16, 0.16], (y - ly).atan2(x - lx), [0.058, 0.42, 0.0, 0.0]);
                    if self.rng.f() < 0.45 {
                        let s = self.rng.range(0.14, 0.30);
                        self.debris(Kind::Shard, x, y, s);
                    }
                }
            }
            DRILL if input.left => {
                self.hold(Loop::Drill, 0.80, x);
                for _ in 0..first + self.ticks(dt, 0.09) {
                    self.kill_termites(x, y, 1.2);
                    let (ox, oy, a) = (self.rng.s() * 0.12 * u, self.rng.s() * 0.12 * u, self.rng.f() * TAU);
                    self.mark(2, x + ox, y + oy, [0.85, 0.85], a, [0.0; 4]);
                    for _ in 0..6 { let s = self.rng.range(0.06, 0.16); self.debris(Kind::Splinter, x, y, s); }
                }
            }
            MAGNIFIER if input.left => {
                self.hold(Loop::Fire, 0.45, x);
                self.heat_props(x, y, 1.8);
                for _ in 0..first + self.ticks(dt, 0.05) {
                    self.kill_termites(x, y, 1.0);
                    let a = self.rng.f() * TAU;
                    self.mark(3, x, y, [0.50, 0.50], a, [1.0, 0.0, 0.0, 0.0]);
                    let mut glow = self.spawn(Kind::Glow, [x, y, 0.45], 0.10, 1.15);
                    glow.color = [1.0, 0.95, 0.58, 1.0];
                    self.push(glow);
                    self.sparks(x, y, 3, 6.0, [1.0, 0.90, 0.30, 1.0]);
                    if self.rng.f() < 0.28 {
                        let life = self.rng.range(1.0, 1.9);
                        let mut f = self.spawn(Kind::Fire, [x, y, 0.35], life, 0.55);
                        f.flag = 1;
                        self.push(f);
                    }
                }
            }
            SPRAY_PAINT if input.left => {
                self.hold(Loop::Spray, 0.65, x);
                if click { self.motif = (self.motif + 1) % PAINTS.len(); self.play(Sfx::PaintShot, 0.5, x); }
                for _ in 0..first + self.ticks(dt, 0.025) {
                    let c = PAINTS[self.motif];
                    let (ox, oy, r) = (self.rng.s() * 0.4 * u, self.rng.s() * 0.4 * u, self.rng.range(1.1, 1.7));
                    self.mark(22, x + ox, y + oy, [r, r], 0.0, [c[0], c[1], c[2], 0.0]);
                }
            }
            PAINT_ROLLER if input.left => {
                self.hold(Loop::Rub, 0.50, x);
                if click { self.motif = (self.motif + 1) % PAINTS.len(); }
                let [lx, ly] = self.last;
                let d = (x - lx).hypot(y - ly);
                if click || d > 1.5 {
                    let c = PAINTS[self.motif];
                    let a = if d > 1.5 { (y - ly).atan2(x - lx) } else { 0.0 };
                    self.mark(22, (x + lx) / 2.0, (y + ly) / 2.0, [d / 2.0 / u + 0.55, 1.55], a, [c[0], c[1], c[2], 1.0]);
                }
            }
            RAINBOW_PEN if input.left => {
                self.hold(Loop::Sparkle, 0.55, x);
                for _ in 0..first + self.ticks(dt, 0.018) {
                    let t = self.time * 1.4;
                    let c = [(t * 6.28).sin() * 0.48 + 0.5, ((t + 0.33) * 6.28).sin() * 0.48 + 0.5, ((t + 0.66) * 6.28).sin() * 0.48 + 0.5];
                    self.mark(20, x, y, [0.46, 0.46], 0.0, [c[0], c[1], c[2], 2.0]);
                }
            }
            KETCHUP if input.left => {
                if click { self.play(Sfx::Splat, 0.7, x); }
                for _ in 0..first + self.ticks(dt, 0.05) {
                    let (r, ox, oy, a) = (self.rng.range(0.65, 1.25), self.rng.s() * 0.4 * u, self.rng.s() * 0.4 * u, self.rng.f() * TAU);
                    self.mark(20, x + ox, y + oy, [r, r], a, [0.78, 0.04, 0.03, 2.0]);
                    if self.rng.f() < 0.35 {
                        let life = self.rng.range(1.0, 2.4);
                        let mut d = self.spawn(Kind::Drip, [x + ox, y + oy, 0.12], life, 0.14);
                        d.vel = [0.0, self.rng.range(1.2, 3.2), 0.0];
                        d.color = [0.78, 0.04, 0.03, 1.0];
                        d.flag = 1;
                        self.push(d);
                    }
                }
            }
            ACID | SLIME_BUCKET if input.left => {
                if click { self.play(Sfx::Splat, 0.8, x); }
                for _ in 0..first + self.ticks(dt, 0.07) {
                    self.kill_termites(x, y, 1.8);
                    let r = if self.tool == SLIME_BUCKET { 1.85 } else { 1.1 };
                    let kind = if self.tool == ACID { 19 } else { 20 };
                    let (ox, oy, a) = (self.rng.s() * 0.4 * u, self.rng.s() * 0.4 * u, self.rng.f() * TAU);
                    self.mark(kind, x + ox, y + oy, [r, r], a, [0.18, 0.92, 0.14, 2.0]);
                    self.sparks(x, y, 4, 7.0, [0.25, 1.0, 0.2, 1.0]);
                    if self.rng.f() < 0.45 {
                        let life = self.rng.range(1.2, 2.6);
                        let mut d = self.spawn(Kind::Drip, [x + ox, y + oy, 0.12], life, 0.15);
                        d.vel = [0.0, self.rng.range(1.0, 2.8), 0.0];
                        d.color = [0.18, 0.92, 0.14, 1.0];
                        d.flag = 1;
                        self.push(d);
                    }
                }
            }
            FREEZE_RAY if input.left => {
                self.hold(Loop::Freeze, 0.72, x);
                self.firing = 1.0;
                self.extinguish_fire(x, y, 2.5);
                for _ in 0..first + self.ticks(dt, 0.045) {
                    self.kill_termites(x, y, 1.8);
                    let (r, ox, oy, a) = (self.rng.range(1.1, 1.8), self.rng.s() * 0.5 * u, self.rng.s() * 0.5 * u, self.rng.f() * TAU);
                    self.mark(17, x + ox, y + oy, [r, r], a, [0.0; 4]);
                    self.sparks(x, y, 5, 10.0, [0.65, 0.92, 1.0, 1.0]);
                }
            }
            ERASER | VACUUM if input.left => {
                let mode = if self.tool == ERASER { 0.0 } else { 1.0 };
                if self.tool == ERASER {
                    self.hold(Loop::Rub, 0.65, x);
                }
                if self.tool == VACUUM {
                    self.hold(Loop::Vacuum, 0.75, x);
                    for t in &mut self.termites {
                        let (dx, dy) = (x - t.pos[0], y - t.pos[1]);
                        let dist = dx.hypot(dy).max(1.0);
                        if dist < 6.0 * u {
                            t.pos[0] += dx / dist * 14.0 * u * dt;
                            t.pos[1] += dy / dist * 14.0 * u * dt;
                        }
                    }
                }
                for _ in 0..first + self.ticks(dt, 0.035) {
                    self.kill_termites(x, y, 1.8);
                    let r = if self.tool == VACUUM { 1.55 } else { 1.15 };
                    self.mark(18, x, y, [r, r], 0.0, [0.0, 0.0, 0.0, mode]);
                }
            }
            BOWLING_PIN if click => {
                self.mark(1, x, y, [0.5, 0.5], 0.0, [0.0; 4]);
            }
            LIPSTICK if input.left => {
                self.press = 0.9;
                if click {
                    self.play(Sfx::Kiss, 0.85, x);
                    let a = self.rng.s() * 0.45;
                    self.mark(20, x, y, [1.5, 1.1], a, [0.88, 0.06, 0.24, 1.0]);
                } else {
                    let (dx, dy) = (x - self.last[0], y - self.last[1]);
                    if dx.hypot(dy) > 0.25 * u {
                        self.mark(22, x, y, [0.45, 0.45], dy.atan2(dx), [0.86, 0.05, 0.22, 0.0]);
                    }
                }
            }
            SHOTGUN if click => {
                self.firing = 1.0;
                self.play(Sfx::Shotgun, 1.0, x);
                self.shake = self.shake.max(0.5);
                self.kill_termites(x, y, 3.0);
                for _ in 0..11 {
                    let (a, d, rot) = (self.rng.f() * TAU, self.rng.f() * 2.4 * u, self.rng.f() * TAU);
                    self.mark(2, x + a.cos() * d, y + a.sin() * d, [0.60, 0.60], rot, [0.0; 4]);
                    let s = self.rng.range(0.08, 0.2);
                    self.debris(Kind::Shard, x + a.cos() * d, y + a.sin() * d, s);
                }
                let mut c = self.spawn(Kind::Shell, [x + 2.8 * u, y + 2.0 * u, 1.6], 6.0, 0.36);
                c.vel = [self.rng.f() / TICK, -self.rng.f() / TICK - 4.0, 3.0];
                c.spin = self.rng.s() * 20.0;
                self.push(c);
                let mut f = self.spawn(Kind::Flash, [x, y, 1.0], 0.1, 2.4);
                f.rot = self.rng.f() * TAU;
                self.push(f);
            }
            NAIL_GUN if input.left => {
                for _ in 0..first + self.ticks(dt, 0.13) {
                    self.play(Sfx::NailShot, 0.9, x);
                    self.kill_termites(x, y, 1.3);
                    let (ox, oy) = (self.rng.s() * 0.12 * u, self.rng.s() * 0.12 * u);
                    self.mark(21, x + ox, y + oy, [0.46, 0.46], 0.0, [0.0; 4]);
                    self.sparks(x, y, 6, 10.0, [0.85, 0.88, 0.95, 1.0]);
                }
            }
            LIGHTNING_WAND if input.left => {
                self.firing = 1.0;
                for _ in 0..first + self.ticks(dt, 0.10) {
                    self.play(Sfx::Zap, 0.85, x);
                    self.zap = ([x, y], 1.0);
                    self.kill_termites(x, y, 2.5);
                    for _ in 0..3 {
                        let a = self.rng.f() * TAU;
                        let len = self.rng.range(1.8, 3.8);
                        self.mark(23, x + a.cos() * len * 0.45 * u, y + a.sin() * len * 0.45 * u, [len * 0.55, 0.50], a, [0.45, 0.85, 1.0, 1.0]);
                    }
                    self.mark(3, x, y, [0.65, 0.65], 0.0, [1.0, 0.0, 0.0, 0.0]);
                    self.sparks(x, y, 14, 18.0, [0.65, 0.92, 1.0, 1.0]);
                }
            }
            RED_BUTTON if click => {
                self.press = 1.0;
                self.play(Sfx::Siren, 0.95, x);
                self.shake = 1.0;
                for _ in 0..6 {
                    let (ex, ey) = (self.rng.range(0.15, 0.85) * self.w, self.rng.range(0.15, 0.85) * self.h);
                    self.explode(ex, ey, false);
                }
            }
            BSOD_USB if click => {
                self.press = 1.0;
                self.motif += 1;
                self.play(Sfx::ErrorChime, 0.95, x);
                self.zap = ([x, y], 1.0);
                self.sparks(x, y, 10, 12.0, [0.1, 0.65, 1.0, 1.0]);
                // 1st/2nd click: crisp 2:1 Windows 11 BSOD window; every 3rd click: FULL-SCREEN BSOD!
                if self.motif % 3 == 0 {
                    self.mark(18, self.w * 0.5, self.h * 0.5, [self.w / u * 0.51, self.h / u * 0.51], 0.0, [0.0, 0.0, 0.0, 2.0]);
                } else {
                    self.mark(18, x, y, [7.6, 3.8], 0.0, [0.0, 0.0, 0.0, 2.0]);
                }
            }
            DYNAMITE | MONKEY_BOMB | TNT_CRATE | C4_BOMB | HOLY_GRENADE | CREEPER | SUPER_SHEEP if click && self.props.len() < 24 => {
                match self.tool {
                    C4_BOMB => self.play(Sfx::C4Beep, 0.95, x),
                    HOLY_GRENADE => self.play(Sfx::HolyChoir, 1.0, x),
                    CREEPER => self.play(Sfx::CreeperHiss, 0.95, x),
                    MONKEY_BOMB => self.play(Sfx::CymbalClap, 0.9, x),
                    SUPER_SHEEP => self.play(Sfx::SheepBaa, 0.95, x),
                    DYNAMITE | TNT_CRATE => self.play(Sfx::FuseLight, 0.9, x),
                    _ => self.play(Sfx::Drop, 0.8, x),
                }
                let v = if matches!(self.tool, SUPER_SHEEP | CREEPER) {
                    let a = self.rng.f() * TAU;
                    [a.cos() * 7.0, a.sin() * 7.0]
                } else { [0.0; 2] };
                self.props.push(Prop { kind: PropKind::Timed(self.tool), pos: [x, y], vel: v, age: 0.0, roll: [0.0; 2], travelled: 0.0 });
                self.mark(3, x, y, [0.4, 0.4], 0.0, [0.5, 0.0, 0.0, 0.0]);
                if self.tool == MONKEY_BOMB {
                    // Spawn 6 Call of Duty Zombies from random places all across the screen & edges!
                    self.play(Sfx::ZombieGroan, 0.95, x);
                    for _ in 0..6 {
                        if self.props.len() >= 36 {
                            break;
                        }
                        let (mut zx, mut zy) = if self.rng.f() < 0.55 {
                            // Emerge from a random screen edge
                            match self.rng.below(4) {
                                0 => (u, self.rng.range(u, self.h - u)),
                                1 => (self.w - u, self.rng.range(u, self.h - u)),
                                2 => (self.rng.range(u, self.w - u), u),
                                _ => (self.rng.range(u, self.w - u), self.h - u),
                            }
                        } else {
                            // Spawn at a random spot anywhere across the desktop
                            (self.rng.range(u, self.w - u), self.rng.range(u, self.h - u))
                        };
                        if (zx - x).hypot(zy - y) < 4.5 * u {
                            let a = self.rng.f() * TAU;
                            zx = (x + a.cos() * 7.5 * u).clamp(u, self.w - u);
                            zy = (y + a.sin() * 7.5 * u).clamp(u, self.h - u);
                        }
                        let phase = self.rng.f() * TAU;
                        self.props.push(Prop {
                            kind: PropKind::Zombie,
                            pos: [zx, zy],
                            vel: [0.0; 2],
                            age: 0.0,
                            roll: [phase, 0.0],
                            travelled: 0.0,
                        });
                    }
                }
            }
            CHICKEN if click && self.non_pin_props() < 24 => {
                self.play(Sfx::Cluck, 0.95, x);
                let a = self.rng.f() * TAU;
                let variant = [0.0f32, 0.5, 1.0][self.motif % 3];
                self.motif += 1;
                self.props.push(Prop {
                    kind: PropKind::Rover(CHICKEN),
                    pos: [x, y],
                    vel: [a.cos() * 7.5, a.sin() * 6.5],
                    age: 0.0,
                    roll: [variant, 0.0],
                    travelled: 0.0,
                });
            }
            METEORITE if click => {
                self.explode(x, y, false);
                for _ in 0..10 {
                    let (ox, oy, life) = (self.rng.s() * 1.5 * u, self.rng.s() * 1.5 * u, self.rng.range(1.2, 2.6));
                    let mut f = self.spawn(Kind::Fire, [x + ox, y + oy, 0.6], life, 0.85);
                    f.flag = 1;
                    self.push(f);
                }
            }
            STEAMROLLER | GREEN_SHELL | BOOMERANG | PIKACHU | SONIC | PAC_MAN | FIREWORK | TETROMINO if click && self.non_pin_props() < 24 => {
                match self.tool {
                    SONIC => self.play(Sfx::SonicRing, 0.85, x),
                    PAC_MAN => self.play(Sfx::PacChomp, 0.8, x),
                    PIKACHU => self.play(Sfx::PikaZap, 0.9, x),
                    FIREWORK => self.play(Sfx::FlameBegin, 0.75, x),
                    GREEN_SHELL => self.play(Sfx::ShellBonk, 0.85, x),
                    BOOMERANG => self.play(Sfx::Whoosh, 0.85, x),
                    TETROMINO => self.play(Sfx::TetrisDrop, 0.75, x),
                    STEAMROLLER => self.play(Sfx::Punch, 0.8, x),
                    _ => self.play(Sfx::Drop, 0.75, x),
                }
                let a = self.rng.f() * TAU;
                let vel = match self.tool {
                    STEAMROLLER => [14.0, 0.0],
                    FIREWORK => [self.rng.s() * 4.0, -24.0],
                    TETROMINO => [0.0, 4.0],
                    BOOMERANG => [24.0, -10.0],
                    PIKACHU => [a.cos() * 9.5, a.sin() * 8.0],
                    SONIC => [a.cos() * 28.0, a.sin() * 22.0],
                    _ => [a.cos() * 16.0, a.sin() * 14.0],
                };
                let (pos, roll) = if self.tool == TETROMINO {
                    let cell = 0.9 * u;
                    let max_col = self.tetris_heights.len().saturating_sub(3) as isize;
                    let col = ((x / cell).floor() as isize).clamp(1, max_col.max(1));
                    let shape = self.motif % 5;
                    self.motif += 1;
                    ([(col as f32 + 0.5) * cell, y], [col as f32, shape as f32])
                } else {
                    ([x, y], [0.0; 2])
                };
                self.props.push(Prop { kind: PropKind::Rover(self.tool), pos, vel, age: 0.0, roll, travelled: 0.0 });
            }
            RAY_GUN if input.left && self.pap_anim <= 0.0 => {
                if click || self.cooldown <= 0.0 {
                    let pap = self.pap;
                    self.cooldown = if pap { 0.095 } else { 0.16 };
                    self.firing = 1.0;
                    self.play(if pap { Sfx::RayGunPap } else { Sfx::RayGun }, 0.98, x);
                    self.kill_termites(x, y, if pap { 3.2 } else { 2.2 });
                    let a = self.rng.f() * TAU;
                    let col = if pap { [1.0, 0.12, 0.28] } else { [0.15, 1.0, 0.25] };
                    let sz = if pap { 2.1 } else { 1.5 };
                    self.mark(19, x, y, [sz, sz], a, [col[0], col[1], col[2], 2.0]);
                    if pap {
                        self.shake = self.shake.max(0.28);
                    }
                    // Fire plasma beam directly from the Ray Gun muzzle tip into the impact point (x, y)
                    let (mx, my) = (x + 1.0 * u, y + 0.9 * u);
                    let mut b = self.spawn(Kind::Beam, [(x + mx) * 0.5, (y + my) * 0.5, 0.6], 0.13, if pap { 0.48 } else { 0.34 });
                    b.rot = (y - my).atan2(x - mx);
                    b.color = [col[0], col[1], col[2], if pap { 5.4 } else { 4.4 }];
                    self.push(b);
                    let mut muzzle = self.spawn(Kind::Glow, [mx, my, 0.7], 0.11, if pap { 1.85 } else { 1.35 });
                    muzzle.color = [col[0], col[1], col[2], 1.0];
                    self.push(muzzle);
                    self.sparks(x, y, if pap { 20 } else { 12 }, if pap { 20.0 } else { 16.0 }, [col[0], col[1], col[2], 1.0]);
                }
            }
            THUNDERGUN if click && self.pap_anim <= 0.0 => {
                let pap = self.pap;
                self.firing = 1.0;
                self.play(if pap { Sfx::ThunderPap } else { Sfx::ThunderBoom }, 1.0, x);
                self.shake = if pap { 1.0 } else { 0.85 };
                self.kill_termites(x, y, if pap { 8.5 } else { 5.0 });
                let sz = if pap { 3.6 } else { 2.4 };
                self.mark(16, x, y, [sz, sz], 0.0, [0.0; 4]);
                self.cracks(x, y, if pap { 18 } else { 12 }, (2.2, if pap { 6.5 } else { 4.8 }), 0.055);
                for _ in 0..if pap { 48 } else { 32 } { let s = self.rng.range(0.14, 0.36); self.debris(Kind::Shard, x, y, s); }
                if pap {
                    // Zeus Cannon electric shockwave blast: launches props & obliterates zombies in wide cone!
                    let mut zi = 0;
                    while zi < self.props.len() {
                        let d = (self.props[zi].pos[0] - x).hypot(self.props[zi].pos[1] - y);
                        if matches!(self.props[zi].kind, PropKind::Zombie) && d < 9.0 * u {
                            let zp = self.props[zi].pos;
                            self.props.swap_remove(zi);
                            let a = self.rng.f() * TAU;
                            self.mark(8, zp[0], zp[1], [1.7, 1.7], a, [0.0; 4]);
                            continue;
                        } else if d < 9.0 * u && d > 1.0 {
                            let k = 42.0 / d;
                            self.props[zi].vel[0] += (self.props[zi].pos[0] - x) * k;
                            self.props[zi].vel[1] += (self.props[zi].pos[1] - y) * k - 10.0;
                        }
                        zi += 1;
                    }
                    for _ in 0..6 {
                        let a = self.rng.f() * TAU;
                        let mut b = self.spawn(Kind::Beam, [x + a.cos() * 2.0 * u, y + a.sin() * 2.0 * u, 0.7], 0.16, 0.28);
                        b.rot = a;
                        b.color = [0.35, 0.92, 1.0, 5.5];
                        self.push(b);
                    }
                    self.sparks(x, y, 28, 24.0, [0.4, 0.92, 1.0, 1.0]);
                }
            }
            PORTAL_GUN if click => {
                self.firing = 1.0;
                self.play(Sfx::Portal, 0.9, x);
                let next_slot = (self.motif + 1) % 2;
                let mut px = x;
                let mut py = y;
                // Enforce minimum separation so portals never infinite-ping-pong!
                if let Some([ox, oy]) = self.portals[1 - next_slot] {
                    let (dx, dy) = (px - ox, py - oy);
                    let d = dx.hypot(dy);
                    if d < 3.4 * u {
                        let a = if d > 1.0 { dy.atan2(dx) } else { 0.0 };
                        px = (ox + a.cos() * 3.5 * u).clamp(1.2 * u, self.w - 1.2 * u);
                        py = (oy + a.sin() * 3.5 * u).clamp(1.2 * u, self.h - 1.2 * u);
                    }
                }
                self.motif = next_slot;
                self.portals[self.motif] = Some([px, py]);
                let col = if self.motif == 0 { [0.08, 0.62, 1.0] } else { [1.0, 0.48, 0.06] };
                self.mark(19, px, py, [2.2, 3.0], 0.0, [col[0], col[1], col[2], 0.0]);
                self.sparks(px, py, 16, 14.0, [col[0], col[1], col[2], 1.0]);
            }
            GRAVITY_GUN => {
                // Hold to magnetically grab & levitate the nearest prop in front of the muzzle; release to violently punt it!
                if input.left {
                    self.firing = 0.65;
                    self.hold(Loop::Magnet, 0.55, x);
                    let mut grabbed: Option<([f32; 2], f32)> = None;
                    if let Some(p) = self.props.iter_mut().min_by(|a, b| {
                        let da = (a.pos[0] - x).hypot(a.pos[1] - y);
                        let db = (b.pos[0] - x).hypot(b.pos[1] - y);
                        da.total_cmp(&db)
                    }) {
                        let (dx, dy) = (x - p.pos[0], y - p.pos[1]);
                        let dist = dx.hypot(dy);
                        if dist < 8.5 * u {
                            p.pos[0] += dx * (dt * 12.0).min(1.0);
                            p.pos[1] += dy * (dt * 12.0).min(1.0);
                            p.vel = [self.speed[0] * 0.4, self.speed[1] * 0.4];
                            grabbed = Some((p.pos, dist));
                        }
                    }
                    if let Some((gp, dist)) = grabbed {
                        let mut arc = self.spawn(Kind::Beam, [(x + gp[0]) * 0.5, (y + gp[1]) * 0.5, 0.7], 0.06, 0.16);
                        arc.rot = (gp[1] - y).atan2(gp[0] - x);
                        arc.color = [1.0, 0.55, 0.08, (dist / u).clamp(1.0, 6.0)];
                        self.push(arc);
                    }
                } else if release {
                    self.firing = 1.0;
                    self.play(Sfx::GravityPunt, 1.0, x);
                    self.shake = self.shake.max(0.42);
                    let mut punted = false;
                    let v = self.speed;
                    let n = v[0].hypot(v[1]);
                    let dir = if n > 2.5 { [v[0] / n, v[1] / n] } else { [0.0, -1.0] };
                    for p in &mut self.props {
                        if (p.pos[0] - x).hypot(p.pos[1] - y) < 4.5 * u {
                            p.vel = [dir[0] * 38.0, dir[1] * 38.0 - 6.0];
                            if let PropKind::Pin { knocked: false } = p.kind {
                                p.kind = PropKind::Pin { knocked: true };
                                p.age = 0.0;
                            }
                            punted = true;
                        }
                    }
                    if !punted {
                        self.mark(16, x, y, [1.6, 1.6], 0.0, [0.0; 4]);
                        let mut c = self.spawn(Kind::Chunk, [x, y, 1.2], 5.0, 1.5);
                        c.vel = [dir[0] * 26.0 + self.rng.range(-4.0, 4.0), dir[1] * 26.0 - 8.0, 5.0];
                        c.color = [x, y, 1.5 * u, 1.0];
                        self.push(c);
                    }
                    self.sparks(x, y, 18, 18.0, [1.0, 0.58, 0.10, 1.0]);
                }
            }
            TOOL_GUN if click => {
                // Authentic GMod Tool Gun: fires cyan beam & cycles Remover / Spawn Prop / Thruster / Duplicate!
                self.firing = 1.0;
                self.play(Sfx::Zap, 0.85, x);
                let (mx, my) = (x + 1.2 * u, y + 1.1 * u);
                let mut b = self.spawn(Kind::Beam, [(x + mx) * 0.5, (y + my) * 0.5, 0.6], 0.14, 0.30);
                b.rot = (y - my).atan2(x - mx);
                b.color = [0.18, 0.82, 1.0, 4.6];
                self.push(b);
                self.motif += 1;
                // If clicking directly on an existing prop, apply Remover (even) or Thruster (odd)!
                if let Some(idx) = self.props.iter().position(|p| (p.pos[0] - x).hypot(p.pos[1] - y) < 2.6 * u) {
                    if self.motif % 2 == 0 {
                        let pp = self.props.swap_remove(idx).pos;
                        self.sparks(pp[0], pp[1], 22, 16.0, [0.2, 0.88, 1.0, 1.0]);
                    } else {
                        let a = self.rng.f() * TAU;
                        self.props[idx].vel = [a.cos() * 34.0, a.sin() * 34.0 - 8.0];
                        self.sparks(x, y, 18, 16.0, [1.0, 0.52, 0.12, 1.0]);
                    }
                } else if self.non_pin_props() < 24 {
                    // Spawn a random GMod chaos prop (Duck, Chicken, Tortoise, Snail, Anvil, TNT)!
                    let a = self.rng.f() * TAU;
                    let kind = match self.motif % 6 {
                        0 => PropKind::Duck,
                        1 => PropKind::Rover(CHICKEN),
                        2 => PropKind::Tortoise { chomp: 0.0 },
                        3 => PropKind::Snail { retract: 0.0 },
                        4 => PropKind::Anvil,
                        _ => PropKind::Timed(TNT_CRATE),
                    };
                    self.props.push(Prop { kind, pos: [x, y], vel: [a.cos() * 5.0, a.sin() * 5.0], age: 0.0, roll: [0.0; 2], travelled: 0.0 });
                    self.sparks(x, y, 14, 14.0, [0.2, 0.85, 1.0, 1.0]);
                } else {
                    let col = PAINTS[self.rng.below(PAINTS.len())];
                    self.mark(4, x, y, [2.0, 2.0], 0.0, [col[0], col[1], col[2], 1.0]);
                }
            }
            CROWBAR if input.left => {
                // Classic fast Half-Life 2 crowbar swing cadence on hold: pries flying screen panels & knocks props!
                if click || self.cooldown <= 0.0 {
                    self.cooldown = 0.22;
                    self.press = 0.9;
                    self.play(Sfx::Clang, 0.95, x);
                    self.kill_termites(x, y, 2.2);
                    self.mark(16, x, y, [1.3, 1.3], 0.0, [0.0; 4]);
                    self.cracks(x, y, 6, (1.2, 2.6), 0.045);
                    let mut ch = self.spawn(Kind::Chunk, [x, y, 0.6], 1.2, 0.65);
                    ch.vel = [self.rng.s() * 16.0, -self.rng.range(8.0, 16.0), 4.5];
                    ch.gravity = 24.0;
                    ch.spin = self.rng.s() * 14.0;
                    ch.color = self.pixel(x, y);
                    self.push(ch);
                    for p in &mut self.props {
                        let (dx, dy) = (p.pos[0] - x, p.pos[1] - y);
                        let dist = dx.hypot(dy);
                        if dist < 4.5 * u && dist > 1.0 {
                            p.vel[0] += dx / dist * 22.0;
                            p.vel[1] += dy / dist * 22.0 - 8.0;
                        }
                    }
                    self.sparks(x, y, 10, 14.0, [1.0, 0.82, 0.35, 1.0]);
                }
            }
            LIGHTSABER | ENERGY_SWORD | BLADES_CHAOS => {
                if matches!(self.tool, LIGHTSABER | ENERGY_SWORD) {
                    self.hold(Loop::SaberHum, if input.left { 0.85 } else { 0.35 }, x);
                }
                if input.left {
                    self.firing = 1.0;
                    let [lx, ly] = self.last;
                    let d = (x - lx).hypot(y - ly);
                    if click || d > 1.0 {
                        if click { self.play(Sfx::Lightsaber, 0.85, x); }
                        self.kill_termites(x, y, 2.2);
                        let a = (y - ly).atan2(x - lx);
                        let col = if self.tool == BLADES_CHAOS { [1.0, 0.42, 0.06] } else { [0.15, 0.85, 1.0] };
                        if self.tool == ENERGY_SWORD {
                            let (px, py) = (-a.sin() * 0.21 * u, a.cos() * 0.21 * u);
                            self.mark(23, (x + lx) / 2.0 + px, (y + ly) / 2.0 + py, [d / 2.0 / u + 0.35, 0.26], a, [col[0], col[1], col[2], 0.0]);
                            self.mark(23, (x + lx) / 2.0 - px, (y + ly) / 2.0 - py, [d / 2.0 / u + 0.35, 0.26], a, [col[0], col[1], col[2], 0.0]);
                        } else if self.tool == BLADES_CHAOS {
                            // Wide sweeping fiery chain-blade arc leaving lingering real flames!
                            self.mark(23, (x + lx) / 2.0, (y + ly) / 2.0, [d / 2.0 / u + 0.55, 0.42], a, [col[0], col[1], col[2], 0.0]);
                            if self.rng.f() < 0.45 {
                                let life = self.rng.range(0.9, 1.8);
                                let mut f = self.spawn(Kind::Fire, [x, y, 0.4], life, 0.65);
                                f.flag = 1;
                                self.push(f);
                            }
                        } else {
                            self.mark(23, (x + lx) / 2.0, (y + ly) / 2.0, [d / 2.0 / u + 0.35, 0.30], a, [col[0], col[1], col[2], 0.0]);
                        }
                        self.sparks(x, y, 6, 14.0, [col[0], col[1], col[2], 1.0]);
                    }
                }
            }
            PIXEL_PICKAXE if input.left => {
                if click || self.cooldown <= 0.0 {
                    self.cooldown = 0.14;
                    self.press = 0.9;
                    self.play(Sfx::BlockBreak, 0.95, x);
                    self.kill_termites(x, y, 2.0);
                    let gx = (x / (1.1 * u)).round() * 1.1 * u;
                    let gy = (y / (1.1 * u)).round() * 1.1 * u;
                    // Minecraft ore palette: Diamond, Gold, Emerald, Redstone!
                    let ores = [[0.18, 0.92, 1.0], [1.0, 0.84, 0.12], [0.12, 0.92, 0.34], [0.98, 0.14, 0.14]];
                    let ore = ores[self.rng.below(ores.len())];
                    self.mark(30, gx, gy, [0.58, 0.58], 0.0, [ore[0], ore[1], ore[2], 1.0]);
                    self.sparks(gx, gy, 12, 13.0, [ore[0], ore[1], ore[2], 1.0]);
                }
            }
            GAUNTLET if click => {
                self.press = 1.0;
                self.play(Sfx::Collapse, 1.0, x);
                self.shake = 0.75;
                self.termites.truncate(self.termites.len() / 2);
                // Snap away half of active props & dandelions into drifting gold/ash dust!
                let keep_props = self.props.len() / 2;
                while self.props.len() > keep_props {
                    if let Some(p) = self.props.pop() {
                        self.sparks(p.pos[0], p.pos[1], 10, 8.0, [0.88, 0.74, 0.45, 1.0]);
                    }
                }
                self.dandelions.truncate(self.dandelions.len() / 2);
                for _ in 0..24 {
                    let (dx, dy) = (self.rng.range(0.05, 0.95) * self.w, self.rng.range(0.05, 0.95) * self.h);
                    self.mark(18, dx, dy, [1.1, 1.1], 0.0, [0.0, 0.0, 0.0, 1.0]);
                    self.sparks(dx, dy, 4, 8.0, [0.85, 0.75, 0.55, 1.0]);
                }
            }
            ZOMBIE if click => {
                self.press = 0.9;
                self.play(Sfx::ZombieGroan, 0.9, x);
                self.mark(8, x, y, [1.5, 1.5], 0.0, [0.0; 4]);
            }
            ARM_CANNON => {
                if input.left {
                    self.hold(Loop::Charge, 0.4 + 0.5 * self.press, x);
                    self.firing = 0.5 + 0.5 * self.press;
                    self.sparks(x, y, 1, 6.0, [0.25, 0.88, 1.0, 1.0]);
                }
                if release {
                    self.firing = 1.0;
                    self.play(Sfx::PlasmaShot, 1.0, x);
                    let r = 1.0 + self.press * 2.2;
                    self.kill_termites(x, y, r * 1.5);
                    let a = self.rng.f() * TAU;
                    self.mark(5, x, y, [r, r], a, [0.0; 4]);
                    self.sparks(x, y, 22, 18.0, [0.25, 0.88, 1.0, 1.0]);
                }
            }
            KIRBY => {
                if input.left {
                    self.hold(Loop::Vacuum, 0.65, x);
                    for t in &mut self.termites {
                        let (dx, dy) = (x - t.pos[0], y - t.pos[1]);
                        let dist = dx.hypot(dy).max(1.0);
                        if dist < 6.5 * u {
                            t.pos[0] += dx / dist * 16.0 * u * dt;
                            t.pos[1] += dy / dist * 16.0 * u * dt;
                        }
                    }
                    self.dandelions.retain(|d| (d.pos[0] - x).hypot(d.pos[1] - y) > 2.2 * u);
                    for _ in 0..first + self.ticks(dt, 0.06) {
                        self.kill_termites(x, y, 2.2);
                        self.mark(18, x, y, [1.3, 1.3], 0.0, [0.0, 0.0, 0.0, 1.0]);
                    }
                } else if release {
                    self.play(Sfx::StarSpit, 1.0, x);
                    let rot = self.rng.s() * 0.4;
                    self.mark(28, x, y, [2.1, 2.1], rot, [1.0, 0.88, 0.12, 1.0]);
                    self.sparks(x, y, 28, 20.0, [1.0, 0.90, 0.18, 1.0]);
                }
            }
            SACKBOY if click && self.non_pin_props() < 24 => {
                self.press = 0.9;
                let item = self.motif % 8;
                self.motif += 1;
                self.play(if item >= 5 { Sfx::Stamp } else { Sfx::StickerPop }, 0.95, x);
                let col = match item {
                    0 => [0.95, 0.14, 0.34],
                    1 => [1.00, 0.82, 0.10],
                    3 => [1.00, 0.86, 0.12],
                    5 => [0.68, 0.49, 0.30],
                    6 => [0.96, 0.34, 0.64],
                    7 => [0.76, 0.54, 0.28],
                    _ => PAINTS[self.rng.below(PAINTS.len())],
                };
                let a_rot = self.rng.s() * 0.4;
                let sz = if item >= 5 { 1.75 } else { 1.45 };
                self.mark(24, x, y, [sz, sz], a_rot, [col[0], col[1], col[2], item as f32]);
                let a = self.rng.f() * TAU;
                self.props.push(Prop {
                    kind: PropKind::Rover(SACKBOY),
                    pos: [x, y],
                    vel: [a.cos() * 6.8, a.sin() * 5.8],
                    age: 0.0,
                    roll: [0.0, 0.0],
                    travelled: 0.0,
                });
            }
            KEYBLADE if click => {
                // 3-hit Kingdom Hearts light combo: hits 1-2 golden slash arcs, hit 3 radiant Keyhole Seal + knockback!
                self.press = 0.9;
                self.motif += 1;
                self.kill_termites(x, y, 2.4);
                if self.motif % 3 == 0 {
                    self.play(Sfx::KeyUnlock, 1.0, x);
                    self.zap = ([x, y], 1.0);
                    self.mark(19, x, y, [2.0, 2.6], 0.0, [1.0, 0.90, 0.25, 1.0]);
                    self.sparks(x, y, 28, 20.0, [1.0, 0.96, 0.48, 1.0]);
                    for p in &mut self.props {
                        let (dx, dy) = (p.pos[0] - x, p.pos[1] - y);
                        let dist = dx.hypot(dy);
                        if dist < 6.0 * u && dist > 1.0 {
                            p.vel[0] += dx / dist * 24.0;
                            p.vel[1] += dy / dist * 24.0 - 8.0;
                        }
                    }
                } else {
                    self.play(Sfx::Slash, 0.85, x);
                    let a = if self.motif % 2 == 0 { -0.55 } else { 0.55 };
                    self.mark(23, x, y, [2.6, 0.32], a, [1.0, 0.92, 0.28, 0.0]);
                    self.sparks(x, y, 14, 16.0, [1.0, 0.94, 0.42, 1.0]);
                }
            }
            NEEDLER if input.left => {
                self.firing = 1.0;
                for _ in 0..first + self.ticks(dt, 0.09) {
                    self.play(Sfx::NeedlerShot, 0.75, x);
                    self.kill_termites(x, y, 1.5);
                    let (nx, ny, a) = (x + self.rng.s() * 0.8 * u, y + self.rng.s() * 0.8 * u, self.rng.f() * TAU);
                    self.mark(25, nx, ny, [0.85, 0.32], a, [1.0, 0.18, 0.78, 0.0]);
                    self.sparks(nx, ny, 8, 14.0, [1.0, 0.22, 0.80, 1.0]);
                    self.motif += 1;
                    if self.motif % 5 == 0 {
                        // Halo supercombine pink plasma explosion!
                        self.play(Sfx::Boom, 0.85, nx);
                        self.shake = self.shake.max(0.45);
                        self.mark(19, nx, ny, [1.8, 1.8], 0.0, [1.0, 0.18, 0.78, 2.0]);
                        self.sparks(nx, ny, 24, 20.0, [1.0, 0.25, 0.85, 1.0]);
                    }
                }
            }
            BFG_9000 if click => {
                self.firing = 1.0;
                self.play(Sfx::BfgBlast, 1.0, x);
                self.explode(x, y, false);
                self.mark(19, x, y, [3.2, 3.2], 0.0, [0.15, 1.0, 0.25, 2.0]);
                for _ in 0..6 {
                    let a = self.rng.f() * TAU;
                    let len = self.rng.range(3.0, 6.0);
                    self.mark(23, x + a.cos() * len * 0.5 * u, y + a.sin() * len * 0.5 * u, [len * 0.55, 0.45], a, [0.15, 1.0, 0.25, 1.0]);
                    self.sparks(x + a.cos() * len * u, y + a.sin() * len * u, 10, 18.0, [0.2, 1.0, 0.3, 1.0]);
                }
            }
            TORTOISE if click => {
                // Sprout 4 fresh dandelion weeds & grass tufts around the cursor for tortoises to feast on!
                self.play(Sfx::LeafRustle, 0.85, x);
                for _ in 0..4 {
                    if self.dandelions.len() >= 60 {
                        break;
                    }
                    let a = self.rng.f() * TAU;
                    let r = self.rng.range(1.6, 6.8) * u;
                    let dx = (x + a.cos() * r).clamp(1.2 * u, self.w - 1.2 * u);
                    let dy = (y + a.sin() * r).clamp(1.2 * u, self.h - 1.2 * u);
                    let sz = self.rng.range(1.05, 1.55);
                    let rot = self.rng.f() * TAU;
                    self.mark(26, dx, dy, [sz, sz], rot, [0.26, 0.62, 0.14, 0.0]);
                    self.dandelions.push(Dandelion { pos: [dx, dy], size: sz, rot });
                    for k in 0..3 {
                        let life = self.rng.range(0.25, 0.48);
                        let mut p = self.spawn(Kind::Splinter, [dx, dy, 0.25], life, 0.10);
                        p.vel = [self.rng.s() * 3.0, -self.rng.range(1.5, 4.0), 3.0];
                        p.gravity = 14.0;
                        p.color = if k == 0 { [1.0, 0.86, 0.08, 1.0] } else { [0.26, 0.64, 0.14, 1.0] };
                        self.push(p);
                    }
                }
                let tortoises = self.props.iter().filter(|p| matches!(p.kind, PropKind::Tortoise { .. })).count();
                if tortoises < 6 {
                    let a = self.rng.f() * TAU;
                    self.props.push(Prop {
                        kind: PropKind::Tortoise { chomp: 0.0 },
                        pos: [x, y],
                        vel: [a.cos() * 1.6, a.sin() * 1.6],
                        age: 0.0,
                        roll: [0.0, self.rng.f() * 10.0],
                        travelled: 0.0,
                    });
                }
            }
            SNAIL if click => {
                // Clicking on an existing snail startles it into its shell; otherwise spawns a gliding garden snail!
                let mut startled = false;
                for p in &mut self.props {
                    if let PropKind::Snail { retract } = &mut p.kind
                        && (p.pos[0] - x).hypot(p.pos[1] - y) < 1.8 * u
                    {
                        *retract = 1.0;
                        p.roll[0] = 2.6;
                        startled = true;
                    }
                }
                self.play(Sfx::SnailRetract, 0.85, x);
                if !startled {
                    let snails = self.props.iter().filter(|p| matches!(p.kind, PropKind::Snail { .. })).count();
                    if snails < 14 {
                        let a = self.rng.f() * TAU;
                        self.props.push(Prop {
                            kind: PropKind::Snail { retract: 0.0 },
                            pos: [x, y],
                            vel: [a.cos() * 0.9, a.sin() * 0.9],
                            age: 0.0,
                            roll: [0.0, self.rng.f() * 10.0],
                            travelled: 0.0,
                        });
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
        // Subtle ambient glow for held glowing plasma/energy weapons even when idle
        if !self.hidden {
            let idle_col = match self.tool {
                LIGHTSABER | ENERGY_SWORD => Some([0.15, 0.75, 1.25, 0.0]),
                BLADES_CHAOS => Some([1.1, 0.42, 0.08, 0.0]),
                BFG_9000 => Some([0.15, 1.15, 0.25, 0.0]),
                _ => None,
            };
            if let Some(c) = idle_col {
                out.push(Light { p: [mouse[0], mouse[1], 1.0, 7.5], c });
            }
        }
        if self.firing > 0.1 {
            let k = self.firing;
            let col = match self.tool {
                RAY_GUN if self.pap => Some([3.0 * k, 0.3 * k, 0.7 * k, 0.0]),
                RAY_GUN | BFG_9000 => Some([0.3 * k, 2.8 * k, 0.6 * k, 0.0]),
                LIGHTSABER | ENERGY_SWORD | FREEZE_RAY | ARM_CANNON | TOOL_GUN => Some([0.3 * k, 1.9 * k, 3.0 * k, 0.0]),
                BLADES_CHAOS | GRAVITY_GUN => Some([2.8 * k, 1.2 * k, 0.2 * k, 0.0]),
                THUNDERGUN if self.pap => Some([0.6 * k, 2.4 * k, 3.2 * k, 0.0]),
                SHOTGUN | THUNDERGUN => Some([3.0 * k, 1.8 * k, 0.6 * k, 0.0]),
                NEEDLER => Some([2.6 * k, 0.4 * k, 2.0 * k, 0.0]),
                LIGHTNING_WAND => Some([2.6 * k, 2.4 * k, 0.6 * k, 0.0]),
                PORTAL_GUN => Some(if self.motif == 0 { [0.3 * k, 1.8 * k, 3.0 * k, 0.0] } else { [3.0 * k, 1.3 * k, 0.2 * k, 0.0] }),
                _ => None,
            };
            if let Some(c) = col {
                out.push(Light { p: [mouse[0], mouse[1], 1.1, 10.0], c });
            }
        }
        if self.pap {
            let pulse = 0.65 + 0.35 * (self.time * 7.0).sin();
            out.push(Light { p: [mouse[0], mouse[1], 1.2, 8.0], c: [1.5 * pulse, 0.22 * pulse, 1.1 * pulse, 0.0] });
        }
        // Persistent blue & orange glow from placed portals
        for (idx, portal) in self.portals.iter().enumerate() {
            if let Some([px, py]) = portal {
                let c = if idx == 0 { [0.18, 1.0, 1.8, 0.0] } else { [1.8, 0.82, 0.14, 0.0] };
                out.push(Light { p: [*px, *py, 1.1, 8.5], c });
            }
        }
        // Dynamic lights from glowing active props (rockets, Pikachu, Sonic, C4, Holy Grenade, fuses)
        for p in &self.props {
            if out.len() + 2 >= crate::gpu::MAX_LIGHTS {
                break;
            }
            let glow = match p.kind {
                PropKind::Duck | PropKind::Timed(DYNAMITE) => Some([1.4, 0.75, 0.2, 0.0]),
                PropKind::Timed(C4_BOMB) if ((p.age * 14.0).sin() > 0.0) => Some([1.8, 0.15, 0.1, 0.0]),
                PropKind::Timed(CREEPER) => Some([0.3, 1.5, 0.35, 0.0]),
                PropKind::Timed(HOLY_GRENADE) => Some([1.9, 1.65, 0.45, 0.0]),
                PropKind::Rover(FIREWORK) => Some([1.8, 0.9, 0.25, 0.0]),
                PropKind::Rover(PIKACHU) => Some([1.8, 1.6, 0.25, 0.0]),
                PropKind::Rover(SONIC) => Some([0.25, 0.95, 2.0, 0.0]),
                _ => None,
            };
            if let Some(c) = glow {
                out.push(Light { p: [p.pos[0], p.pos[1], 1.0, 7.0], c });
            }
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
        // flames are gathered into a small stack-allocated grid (zero per-frame heap allocation!)
        let mut cells: [([i32; 2], [f32; 3]); 16] = [([0, 0], [0.0; 3]); 16];
        let mut n_cells = 0usize;
        for p in self.particles.iter().filter(|p| p.kind == Kind::Fire) {
            let key = [(p.pos[0] / (3.5 * u)) as i32, (p.pos[1] / (3.5 * u)) as i32];
            let w = if p.flag == 0 { 0.4 } else { (1.0 - p.age / p.life).min(0.6) };
            if let Some((_, s)) = cells[..n_cells].iter_mut().find(|c| c.0 == key) {
                s[0] += p.pos[0] * w;
                s[1] += p.pos[1] * w;
                s[2] += w;
            } else if n_cells < cells.len() {
                cells[n_cells] = (key, [p.pos[0] * w, p.pos[1] * w, w]);
                n_cells += 1;
            }
        }
        let slice = &mut cells[..n_cells];
        slice.sort_by(|a, b| b.1[2].total_cmp(&a.1[2]));
        for (_, s) in slice.iter().filter(|c| c.1[2] > 0.01) {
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
                PropKind::Pin { .. } => make(BOWLING_PIN, p.pos, [0.0, anim, p.roll[0], 0.0]),
                PropKind::Lob { tool } => {
                    let k = (p.age / 0.36).clamp(0.0, 1.0);
                    let arc = 3.2 * (k * PI).sin();
                    make(tool, p.pos, [0.5, anim + p.roll[0], if tool == PIE { 1.0 } else { 0.0 }, arc])
                }
                PropKind::Timed(TNT_CRATE) => {
                    // Crash Bandicoot 3-2-1 hopping countdown bounce!
                    let hop = 0.55 * (p.age * 9.5).sin().abs();
                    make(TNT_CRATE, p.pos, [1.0, anim, 0.0, hop])
                }
                PropKind::Timed(tool) => make(tool, p.pos, [1.0, anim, 0.0, 0.0]),
                PropKind::Zombie => {
                    // Use pure skeletal Walk animation without extra cartoon lift/waddle distortion
                    make(ZOMBIE, p.pos, [0.0, anim + p.roll[0], 0.0, 0.0])
                }
                PropKind::Tortoise { chomp } => {
                    make(TORTOISE, p.pos, [if chomp > 0.05 { 0.1 } else { 1.0 }, anim + p.roll[1], chomp, 0.0])
                }
                PropKind::Snail { retract } => {
                    make(SNAIL, p.pos, [if retract > 0.05 { 0.0 } else { 1.0 }, anim + p.roll[1], retract, 0.0])
                }
                PropKind::Anvil => make(ANVIL, p.pos, [0.0, 0.0, 0.0, 0.0]),
                PropKind::Rover(CHICKEN) => {
                    let hop_lift = 1.15 * p.roll[1].sin().abs();
                    make(CHICKEN, p.pos, [1.0, anim, p.roll[0], hop_lift])
                }
                PropKind::Rover(SACKBOY) => {
                    let popit = (p.age % 1.8) > 1.05;
                    let hop_lift = if popit { 0.05 } else { 0.78 * p.roll[1].sin().abs() };
                    make(SACKBOY, p.pos, [if popit { 0.2 } else { 0.75 }, p.age, if popit { 1.0 } else { 0.0 }, hop_lift])
                }
                PropKind::Rover(PIKACHU) => make(PIKACHU, p.pos, [0.35, anim, 0.0, 0.0]),
                PropKind::Rover(SNOWBALL) => make(SNOWBALL, p.pos, [1.0, anim, p.roll[0], 0.0]),
                PropKind::Rover(tool) => make(tool, p.pos, [1.0, anim, 0.0, 0.0]),
            })
            .collect();
        let held = (!self.hidden && !(self.tool == BLACK_HOLE && self.hole > 0.0)).then(|| {
            let at = [mouse[0] + self.hand[0], mouse[1] + self.hand[1]];
            let b = match self.tool {
                BOWLING => [0.0, 0.4, 0.2, 0.5],
                DUCK => [0.0, anim, 0.0, 0.6],
                PIE => [self.firing, anim, 0.0, self.lift],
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

    #[test]
    fn tortoise_eats_dandelions_and_snail_leaves_slime_trail() {
        let mut s = sim();
        s.select(TORTOISE);
        lift(&mut s);
        hold(&mut s, [300.0, 240.0], 0.05);
        assert!(!s.dandelions.is_empty(), "tortoise should sprout dandelions");
        let before = s.dandelions.len();
        s.select(SNAIL);
        lift(&mut s);
        hold(&mut s, [180.0, 200.0], 0.05);
        for _ in 0..60 * 6 {
            s.step(1.0 / 60.0, Input::default(), true);
        }
        assert!(s.dandelions.len() < before, "tortoise should eat at least one dandelion");
        assert!(s.decals.iter().any(|d| d.b[1] == 27.0), "snail should leave iridescent slime trail");
    }

    #[test]
    fn anvil_stays_and_magnet_pulls_it() {
        let mut s = sim();
        s.select(ANVIL);
        lift(&mut s);
        hold(&mut s, [200.0, 240.0], 0.25);
        let anvil_x0 = s.props.iter().find(|p| matches!(p.kind, PropKind::Anvil)).expect("anvil should stay").pos[0];
        s.select(MAGNET);
        lift(&mut s);
        hold(&mut s, [360.0, 240.0], 0.6);
        let anvil_x1 = s.props.iter().find(|p| matches!(p.kind, PropKind::Anvil)).expect("anvil should still exist").pos[0];
        assert!(anvil_x1 > anvil_x0 + 8.0, "magnet should pull anvil toward cursor ({anvil_x0} -> {anvil_x1})");
    }

    #[test]
    fn pack_a_punch_upgrades_ray_gun() {
        let mut s = sim();
        s.select(RAY_GUN);
        assert!(!s.pap);
        s.pack_a_punch([320.0, 240.0]);
        assert!(s.pap);
        assert!(s.sfx.iter().any(|e| e.0 == Sfx::PackAPunch));
        lift(&mut s);
        hold(&mut s, [320.0, 240.0], 0.05);
        assert!(s.sfx.iter().any(|e| e.0 == Sfx::RayGunPap));
    }

    #[test]
    fn portal_separation_prevents_ping_pong() {
        let mut s = sim();
        s.select(PORTAL_GUN);
        lift(&mut s);
        hold(&mut s, [300.0, 240.0], 0.05);
        lift(&mut s);
        hold(&mut s, [305.0, 240.0], 0.05);
        let (Some(a), Some(b)) = (s.portals[0], s.portals[1]) else { panic!("two portals expected") };
        assert!((a[0] - b[0]).hypot(a[1] - b[1]) >= 3.2 * s.u);
    }

    #[test]
    fn gravity_gun_grabs_and_punts_props() {
        let mut s = sim();
        s.select(ANVIL);
        lift(&mut s);
        hold(&mut s, [260.0, 240.0], 0.25);
        s.select(GRAVITY_GUN);
        lift(&mut s);
        hold(&mut s, [320.0, 240.0], 0.3);
        // Release to punt
        s.step(1.0 / 60.0, Input { mouse: [340.0, 240.0], left: false }, true);
        assert!(s.sfx.iter().any(|e| e.0 == Sfx::GravityPunt));
        let anvil = s.props.iter().find(|p| matches!(p.kind, PropKind::Anvil)).expect("anvil present");
        assert!(anvil.vel[0].hypot(anvil.vel[1]) > 5.0, "gravity gun should punt grabbed anvil");
    }

    #[test]
    fn tool_gun_spawns_and_removes_props() {
        let mut s = sim();
        s.select(TOOL_GUN);
        lift(&mut s);
        hold(&mut s, [300.0, 240.0], 0.05);
        assert_eq!(s.props.len(), 1, "tool gun should spawn a prop on empty desktop");
        lift(&mut s);
        hold(&mut s, [300.0, 240.0], 0.05);
        assert!(s.props.is_empty(), "tool gun remover should vaporize prop on 2nd click");
    }

    #[test]
    fn keyblade_three_hit_light_combo() {
        let mut s = sim();
        s.select(KEYBLADE);
        for _ in 0..3 {
            lift(&mut s);
            hold(&mut s, [300.0, 240.0], 0.05);
        }
        assert!(s.sfx.iter().any(|e| e.0 == Sfx::Slash));
        assert!(s.sfx.iter().any(|e| e.0 == Sfx::KeyUnlock));
    }

    #[test]
    fn blades_of_chaos_spawns_lingering_fire() {
        let mut s = sim();
        s.select(BLADES_CHAOS);
        lift(&mut s);
        for i in 0..20 {
            s.step(1.0 / 60.0, Input { mouse: [200.0 + i as f32 * 8.0, 240.0], left: true }, true);
        }
        assert!(s.particles.iter().any(|p| p.kind == Kind::Fire), "blades of chaos should ignite lingering flames");
    }

    #[test]
    fn tnt_crates_explode_in_domino_chain() {
        let mut s = sim();
        s.select(TNT_CRATE);
        lift(&mut s);
        hold(&mut s, [240.0, 240.0], 0.05);
        for _ in 0..45 {
            s.step(1.0 / 60.0, Input::default(), true);
        }
        lift(&mut s);
        hold(&mut s, [310.0, 240.0], 0.05);
        for _ in 0..110 {
            s.step(1.0 / 60.0, Input::default(), true);
        }
        assert!(s.props.is_empty(), "domino chain should detonate both TNT crates");
        assert!(s.sfx.iter().filter(|e| e.0 == Sfx::Boom).count() >= 2);
    }

    #[test]
    fn water_and_freeze_ray_extinguish_fire() {
        for ext_tool in [WASH, FREEZE_RAY] {
            let mut s = sim();
            let mut f = s.spawn(Kind::Fire, [320.0, 240.0, 0.3], 5.0, 0.8);
            f.flag = 1;
            s.push(f);
            assert!(s.particles.iter().any(|p| p.kind == Kind::Fire));
            s.select(ext_tool);
            lift(&mut s);
            hold(&mut s, [320.0, 240.0], 0.1);
            assert!(s.particles.iter().all(|p| p.kind != Kind::Fire), "tool {ext_tool} should extinguish fire");
            assert!(s.particles.iter().any(|p| p.kind == Kind::Smoke), "extinguishing fire should produce steam");
        }
    }

    #[test]
    fn cat_paw_bats_props_and_green_shell_knocks_pins() {
        let mut s = sim();
        s.select(SNAIL);
        lift(&mut s);
        hold(&mut s, [320.0, 240.0], 0.05);
        s.select(PAW);
        lift(&mut s);
        hold(&mut s, [320.0, 240.0], 0.25);
        let snail = s.props.iter().find(|p| matches!(p.kind, PropKind::Snail { .. })).expect("snail present");
        assert!(matches!(snail.kind, PropKind::Snail { retract } if retract > 0.5), "cat paw swipe should startle snail");

        // Green Shell knocking down a standing bowling pin
        let mut s2 = sim();
        s2.props.push(Prop { kind: PropKind::Pin { knocked: false }, pos: [340.0, 240.0], vel: [0.0; 2], age: 0.0, roll: [0.0; 2], travelled: 0.0 });
        s2.props.push(Prop { kind: PropKind::Rover(GREEN_SHELL), pos: [300.0, 240.0], vel: [20.0, 0.0], age: 0.0, roll: [0.0; 2], travelled: 0.0 });
        for _ in 0..25 {
            s2.step(1.0 / 60.0, Input::default(), true);
        }
        assert!(s2.sfx.iter().any(|e| e.0 == Sfx::Pins), "green shell should knock down standing pins");
    }

    #[test]
    fn fire_ignites_tnt_crate() {
        let mut s = sim();
        s.select(TNT_CRATE);
        lift(&mut s);
        hold(&mut s, [320.0, 240.0], 0.05);
        assert_eq!(s.props.len(), 1);
        s.select(MAGNIFIER);
        lift(&mut s);
        hold(&mut s, [320.0, 240.0], 0.25);
        assert!(s.props.is_empty(), "magnifier heat should rapidly ignite TNT crate");
        assert!(s.sfx.iter().any(|e| e.0 == Sfx::Boom));
    }
}
