//! Every sound is synthesised at start-up; no recordings are shipped.

use crate::rng::Rng;
use std::f32::consts::{PI, TAU};

pub const RATE: usize = 44_100;
const SR: f32 = RATE as f32;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sfx {
    /// 0 = dark spot, dull thud; 7 = bright spot, ringing glass.
    Smash(u8),
    Shell(u8),
    GunTail,
    FlameBegin,
    FlameEnd,
    PaintShot,
    Splat,
    Phaser,
    Stamp,
    Drop,
    Squish,
    Anvil,
    Pie,
    Squeak,
    Boom,
    Meow,
    Scratch,
    Zap,
    Stick,
    Pop,
    Collapse,
    Cluck,
    Pins,
    Strike,
    PianoCrash,
    C4Beep,
    Lightsaber,
    RayGun,
    HolyChoir,
    CreeperHiss,
    SonicRing,
    PacChomp,
    SnowThump,
    Portal,
    GravityPunt,
    Clang,
    Whoosh,
    EggCrack,
    Punch,
    Slash,
    Snip,
    Swat,
    NailShot,
    Shotgun,
    ThunderBoom,
    CymbalClap,
    NeedlerShot,
    PlasmaShot,
    BfgBlast,
    #[allow(dead_code)]
    Pokeball,
    PikaZap,
    StarSpit,
    KeyUnlock,
    ShellBonk,
    SheepBaa,
    StickerPop,
    Kiss,
    BlockBreak,
    TetrisDrop,
    Siren,
    ErrorChime,
    FuseLight,
    ZombieGroan,
    TortoiseChomp,
    LeafRustle,
    SnailRetract,
    Spare,
    PackAPunch,
    RayGunPap,
    ThunderPap,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Loop {
    Idle,
    Saw,
    Gun,
    Flame,
    Fire,
    Termite,
    Wash,
    Hole,
    Magnet,
    Pour,
    Roll,
    Vacuum,
    Rub,
    Sparkle,
    Charge,
    Spray,
    SaberHum,
    Drill,
    Freeze,
    Boomerang,
}

impl Loop {
    pub const COUNT: usize = 20;
}

impl Sfx {
    pub const COUNT: usize = 85;
    pub fn index(self) -> usize {
        match self {
            Sfx::Smash(k) => k as usize,
            Sfx::Shell(k) => 8 + k as usize,
            Sfx::GunTail => 17,
            Sfx::FlameBegin => 18,
            Sfx::FlameEnd => 19,
            Sfx::PaintShot => 20,
            Sfx::Splat => 21,
            Sfx::Phaser => 22,
            Sfx::Stamp => 23,
            Sfx::Drop => 24,
            Sfx::Squish => 25,
            Sfx::Anvil => 26,
            Sfx::Pie => 27,
            Sfx::Squeak => 28,
            Sfx::Boom => 29,
            Sfx::Meow => 30,
            Sfx::Scratch => 31,
            Sfx::Zap => 32,
            Sfx::Stick => 33,
            Sfx::Pop => 34,
            Sfx::Collapse => 35,
            Sfx::Cluck => 36,
            Sfx::Pins => 37,
            Sfx::Strike => 38,
            Sfx::PianoCrash => 39,
            Sfx::C4Beep => 40,
            Sfx::Lightsaber => 41,
            Sfx::RayGun => 42,
            Sfx::HolyChoir => 43,
            Sfx::CreeperHiss => 44,
            Sfx::SonicRing => 45,
            Sfx::PacChomp => 46,
            Sfx::SnowThump => 47,
            Sfx::Portal => 48,
            Sfx::GravityPunt => 49,
            Sfx::Clang => 50,
            Sfx::Whoosh => 51,
            Sfx::EggCrack => 52,
            Sfx::Punch => 53,
            Sfx::Slash => 54,
            Sfx::Snip => 55,
            Sfx::Swat => 56,
            Sfx::NailShot => 57,
            Sfx::Shotgun => 58,
            Sfx::ThunderBoom => 59,
            Sfx::CymbalClap => 60,
            Sfx::NeedlerShot => 61,
            Sfx::PlasmaShot => 62,
            Sfx::BfgBlast => 63,
            Sfx::Pokeball => 64,
            Sfx::PikaZap => 65,
            Sfx::StarSpit => 66,
            Sfx::KeyUnlock => 67,
            Sfx::ShellBonk => 68,
            Sfx::SheepBaa => 69,
            Sfx::StickerPop => 70,
            Sfx::Kiss => 71,
            Sfx::BlockBreak => 72,
            Sfx::TetrisDrop => 73,
            Sfx::Siren => 74,
            Sfx::ErrorChime => 75,
            Sfx::FuseLight => 76,
            Sfx::ZombieGroan => 77,
            Sfx::TortoiseChomp => 78,
            Sfx::LeafRustle => 79,
            Sfx::SnailRetract => 80,
            Sfx::Spare => 81,
            Sfx::PackAPunch => 82,
            Sfx::RayGunPap => 83,
            Sfx::ThunderPap => 84,
        }
    }
}

pub struct Bank {
    pub sfx: Vec<Vec<f32>>,
    pub loops: Vec<Vec<f32>>,
}

/// State-variable filter: returns (low, band, high).
#[derive(Default)]
struct Svf {
    l: f32,
    b: f32,
}
impl Svf {
    fn run(&mut self, x: f32, hz: f32, q: f32) -> (f32, f32, f32) {
        // two half steps keep it stable up to ~12 kHz
        let f = 2.0 * (PI * hz.min(12_000.0) / (SR * 2.0)).sin();
        let mut h = 0.0;
        for _ in 0..2 {
            self.l += f * self.b;
            h = x - self.l - self.b / q;
            self.b += f * h;
        }
        (self.l, self.b, h)
    }
}

fn len(secs: f32) -> usize {
    (secs * SR) as usize
}
fn env(t: f32, attack: f32, decay: f32) -> f32 {
    (t / attack).min(1.0) * (-t / decay).exp()
}
/// Add a decaying sine.
fn ping(out: &mut [f32], at: f32, hz: f32, amp: f32, decay: f32) {
    let start = len(at);
    for (i, o) in out.iter_mut().enumerate().skip(start).take(len(decay * 7.0)) {
        let t = (i - start) as f32 / SR;
        *o += (TAU * hz * t).sin() * amp * env(t, 0.0006, decay);
    }
}
/// Add a filtered noise burst; `band` picks band-pass over low-pass.
#[allow(clippy::too_many_arguments)]
fn burst(out: &mut [f32], r: &mut Rng, at: f32, hz: (f32, f32), q: f32, amp: f32, attack: f32, decay: f32, band: bool) {
    let mut f = Svf::default();
    let start = len(at);
    for (i, o) in out.iter_mut().enumerate().skip(start) {
        let t = (i - start) as f32 / SR;
        let e = env(t, attack, decay);
        if t > attack && e < 1e-4 {
            break;
        }
        let cut = hz.1 + (hz.0 - hz.1) * (-t / decay).exp();
        let (l, b, _) = f.run(r.s(), cut, q);
        *o += if band { b } else { l } * amp * e;
    }
}
/// Small diffuse room.
fn room(out: &mut [f32], wet: f32, size: f32) {
    let mut acc = vec![0.0; out.len()];
    for (k, d) in [0.0297f32, 0.0371, 0.0411, 0.0437, 0.0533].iter().enumerate() {
        let n = len(d * size);
        let g = 0.76 - k as f32 * 0.02;
        let mut line = vec![0.0f32; n];
        let mut lp = 0.0;
        for i in 0..out.len() {
            let y = line[i % n];
            lp += (y - lp) * 0.45;
            line[i % n] = out[i] + lp * g;
            acc[i] += y * 0.2;
        }
    }
    for (o, a) in out.iter_mut().zip(acc) {
        *o += a * wet;
    }
}
fn finish(mut v: Vec<f32>, peak: f32) -> Vec<f32> {
    // remove rumble, soft clip, normalise and fade the tail
    let (mut px, mut py) = (0.0, 0.0);
    for x in v.iter_mut() {
        let y = *x - px + 0.996 * py;
        px = *x;
        py = y;
        *x = y;
    }
    let m = v.iter().fold(1e-6f32, |m, x| m.max(x.abs()));
    v.iter_mut().for_each(|x| *x = (*x / m * 1.5).tanh() / 1.5f32.tanh() * peak);
    let (n, f) = (v.len(), len(0.02).min(v.len()));
    for i in 0..f {
        v[n - 1 - i] *= i as f32 / f as f32;
    }
    v
}
/// Cross-fade the extra tail over the head so the loop has no seam.
fn seamless(mut v: Vec<f32>, secs: f32, peak: f32) -> Vec<f32> {
    let n = len(secs);
    let f = v.len() - n;
    for i in 0..f {
        let k = i as f32 / f as f32;
        v[i] = v[i] * k.sqrt() + v[n + i] * (1.0 - k).sqrt();
    }
    v.truncate(n);
    // Remove DC offset so asymmetric loops never thump on fade-in/out
    let mean = v.iter().sum::<f32>() / v.len().max(1) as f32;
    for x in &mut v {
        *x -= mean;
    }
    let m = v.iter().fold(1e-6f32, |m, x| m.max(x.abs()));
    v.iter_mut().for_each(|x| *x = (*x / m * 1.4).tanh() / 1.4f32.tanh() * peak);
    v
}

fn smash(k: u8, r: &mut Rng) -> Vec<f32> {
    let bright = k as f32 / 7.0;
    let mut v = vec![0.0; len(0.7 + 0.9 * bright)];
    // the blow itself
    ping(&mut v, 0.0, 95.0 + 50.0 * bright, 1.0 - 0.45 * bright, 0.055);
    burst(&mut v, r, 0.0, (2200.0, 300.0), 0.8, 1.1, 0.0008, 0.035, false);
    burst(&mut v, r, 0.002, (3000.0 + 5000.0 * bright, 2500.0), 0.9, 0.35 + 0.9 * bright, 0.001, 0.05 + 0.07 * bright, true);
    // glass splitting, then falling pieces
    for i in 0..(5.0 + 38.0 * bright) as usize {
        let at = if i < 9 { r.f() * 0.02 } else { 0.03 + r.f() * r.f() * 0.75 };
        let hz = r.range(1500.0, 3200.0 + 5200.0 * bright);
        let a = (0.05 + 0.20 * bright) * r.f() * (1.0 - at * 0.8);
        let d = r.range(0.012, 0.03 + 0.07 * bright);
        for h in [1.0, 1.53, 2.31] {
            ping(&mut v, at, hz * h, a / h, d / h);
        }
        burst(&mut v, r, at, (7000.0, 5000.0), 1.2, a * 0.8, 0.0005, 0.006, true);
    }
    room(&mut v, 0.35, 0.8);
    finish(v, 0.9)
}

fn shell(k: u8, r: &mut Rng) -> Vec<f32> {
    let mut v = vec![0.0; len(0.75)];
    let base = 2300.0 + 260.0 * k as f32 + r.range(-90.0, 90.0);
    let (mut at, mut gap, mut amp) = (0.0, r.range(0.10, 0.17), 1.0);
    for _ in 0..3 + r.below(3) {
        for (h, a, d) in [(1.0, 1.0, 0.055), (2.71, 0.6, 0.035), (4.35, 0.35, 0.02)] {
            ping(&mut v, at, base * h * r.range(0.985, 1.015), amp * a, d);
        }
        burst(&mut v, r, at, (6500.0, 5000.0), 1.0, amp * 0.7, 0.0004, 0.004, true);
        at += gap;
        gap *= 0.62;
        amp *= 0.55;
    }
    room(&mut v, 0.25, 0.6);
    finish(v, 0.7)
}

/// Two-stroke engine: firing pulses through resonant exhaust and body.
fn engine(r: &mut Rng, secs: f32, hz: f32, rough: f32, load: f32) -> Vec<f32> {
    let n = len(secs + 0.15);
    let (mut a, mut b, mut c) = (Svf::default(), Svf::default(), Svf::default());
    let (mut phase, mut jitter, mut kick) = (0.0f32, 1.0, 1.0);
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / SR;
        phase += hz * jitter * (1.0 + 0.03 * (TAU * t / secs * 2.0).sin()) / SR;
        if phase >= 1.0 {
            phase -= 1.0;
            jitter = 1.0 + r.s() * rough;
            kick = 1.0 + r.s() * rough * 3.0;
        }
        let pop = (-phase * (9.0 - 4.0 * load)).exp() * kick;
        let src = pop + r.s() * pop * 0.8;
        let (l, _, _) = a.run(src, 420.0 + 900.0 * load, 1.6);
        let (_, m, _) = b.run(src, 1250.0 + 700.0 * load, 3.5);
        // chain teeth whirring
        let chain = r.s() * (0.6 + 0.4 * (TAU * hz * 5.0 * t).sin());
        let (_, s, _) = c.run(chain, 3300.0 + 900.0 * load, 2.0);
        out.push(l + m * (0.35 + 0.5 * load) + s * (0.03 + 0.38 * load));
    }
    seamless(out, secs, 0.75)
}

fn gunshot(v: &mut [f32], r: &mut Rng, at: f32, amp: f32) {
    burst(v, r, at, (7000.0, 500.0), 0.7, 1.6 * amp, 0.0004, 0.016, false);
    burst(v, r, at, (900.0, 160.0), 0.9, 1.5 * amp, 0.001, 0.034, false);
    ping(v, at, 120.0, 0.7 * amp, 0.022);
    ping(v, at + 0.028, 2900.0, 0.10 * amp, 0.007); // bolt
}

fn noise_loop(r: &mut Rng, secs: f32, mut f: impl FnMut(f32, f32, &mut Rng) -> f32) -> Vec<f32> {
    (0..len(secs + 0.3)).map(|i| { let n = r.s(); f(i as f32 / SR, n, r) }).collect()
}

/// Harmonic tone whose pitch and loudness follow functions of time.
fn voice(out: &mut [f32], hz: impl Fn(f32) -> f32, amp: impl Fn(f32) -> f32, partials: &[f32]) {
    let mut ph = 0.0f32;
    for (i, o) in out.iter_mut().enumerate() {
        let t = i as f32 / SR;
        ph = (ph + hz(t) / SR).fract();
        let tone: f32 = partials.iter().enumerate().map(|(k, a)| a * (TAU * ph * (k + 1) as f32).sin()).sum();
        *o += tone * amp(t);
    }
}

fn silly_sfx(sfx: &mut Vec<Vec<f32>>, r: &mut Rng) {
    // anvil: heavy thud and a long clang
    let mut v = vec![0.0; len(2.0)];
    ping(&mut v, 0.0, 58.0, 1.4, 0.12);
    burst(&mut v, r, 0.0, (3000.0, 200.0), 0.8, 1.3, 0.0008, 0.06, false);
    for (h, a, d) in [(1.0, 0.6, 0.55), (1.51, 0.4, 0.42), (2.76, 0.45, 0.33), (4.07, 0.25, 0.22), (5.40, 0.2, 0.15), (8.2, 0.1, 0.07)] {
        ping(&mut v, 0.0, 640.0 * h, a, d);
        ping(&mut v, 0.0, 643.5 * h, a * 0.6, d);
    }
    room(&mut v, 0.4, 1.4);
    sfx.push(finish(v, 0.95));
    // cream pie: tin slap, then a wet flop
    let mut v = vec![0.0; len(0.7)];
    burst(&mut v, r, 0.0, (1500.0, 180.0), 1.4, 1.3, 0.002, 0.07, false);
    ping(&mut v, 0.0, 1370.0, 0.18, 0.05);
    ping(&mut v, 0.0, 2190.0, 0.10, 0.04);
    for _ in 0..22 {
        let (at, hz, a) = (0.03 + r.f() * 0.35, r.range(250.0, 1000.0), r.range(0.1, 0.4));
        burst(&mut v, r, at, (hz * 1.6, hz), 4.0, a, 0.004, 0.02, true);
    }
    sfx.push(finish(v, 0.85));
    // duck "coin-coin!" double nasal quack
    let mut v = vec![0.0; len(0.46)];
    let (mut qf1, mut qf2) = (Svf::default(), Svf::default());
    let mut qph = 0.0f32;
    for (i, o) in v.iter_mut().enumerate() {
        let t = i as f32 / SR;
        // Two crisp syllables: 0.00..0.15s ("coin") and 0.21..0.39s ("coin!")
        let (active, u) = if t < 0.15 {
            (true, t / 0.15)
        } else if t >= 0.21 && t < 0.39 {
            (true, (t - 0.21) / 0.18)
        } else {
            (false, 0.0)
        };
        if active {
            let hz = 320.0 - 95.0 * u * u + 14.0 * (u * PI).sin();
            qph = (qph + hz / SR) % 1.0;
            // Nasal buzzy glottal pulse (narrow pulse + sawtooth)
            let buzz = (if qph < 0.24 { 1.0 } else { -0.35 }) * 0.7 + (qph * 2.0 - 1.0) * 0.3;
            let e = (u / 0.08).min(1.0) * ((1.0 - u) / 0.22).clamp(0.0, 1.0);
            let f1 = 1080.0 - 340.0 * u;
            let f2 = 2250.0 - 650.0 * u;
            *o = (qf1.run(buzz, f1, 4.8).1 * 0.95 + qf2.run(buzz, f2, 5.5).1 * 0.72) * e;
        }
    }
    sfx.push(finish(v, 0.85));
    // explosion
    let mut v = vec![0.0; len(2.2)];
    burst(&mut v, r, 0.0, (6000.0, 90.0), 0.7, 2.0, 0.0008, 0.20, false);
    burst(&mut v, r, 0.0, (400.0, 60.0), 0.8, 2.2, 0.004, 0.42, false);
    voice(&mut v, |t| 32.0 + 90.0 * (-t / 0.07).exp(), |t| 1.3 * env(t, 0.002, 0.28), &[1.0]);
    for _ in 0..40 {
        let (at, hz, a) = (0.15 + r.f() * 1.3, r.range(500.0, 4000.0), 0.3 * r.f() * r.f());
        burst(&mut v, r, at, (hz, hz * 0.5), 1.5, a, 0.001, 0.02, true);
    }
    room(&mut v, 0.7, 2.0);
    sfx.push(finish(v, 1.0));
    // meow: natural feline "myaaow" formant sweep
    let mut raw = vec![0.0; len(0.62)];
    voice(
        &mut raw,
        |t| {
            let k = (t / 0.58).min(1.0);
            540.0 + 240.0 * (k * PI).sin() - 120.0 * k * k + 6.0 * (TAU * 5.5 * t).sin()
        },
        |t| (t / 0.05).min(1.0) * ((0.58 - t) / 0.20).clamp(0.0, 1.0),
        &[1.0, 0.72, 0.52, 0.36, 0.24, 0.15, 0.09],
    );
    let (mut f1, mut f2) = (Svf::default(), Svf::default());
    let v = raw.iter().enumerate().map(|(i, x)| {
        let k = (i as f32 / SR / 0.58).min(1.0);
        let open = (k * PI).sin();
        f1.run(*x, 520.0 + 540.0 * open, 3.6).1 * 0.85 + 0.65 * f2.run(*x, 2400.0 - 1100.0 * k, 4.2).1 + x * 0.08
    });
    sfx.push(finish(v.collect(), 0.72));
    // cat claws ripping + quick feline hiss (no weird sci-fi oscillators)
    let mut v = vec![0.0; len(0.32)];
    for (at, hi, lo, a) in [(0.00, 6800.0, 2900.0, 0.85), (0.028, 7600.0, 3200.0, 0.78), (0.058, 6200.0, 2600.0, 0.70), (0.092, 5400.0, 2200.0, 0.55)] {
        burst(&mut v, r, at, (hi, lo), 1.8, a, 0.003, 0.045, true);
    }
    // quick breathy feline "khhh!" hiss layered underneath
    burst(&mut v, r, 0.01, (4400.0, 3100.0), 1.3, 0.65, 0.012, 0.14, true);
    sfx.push(finish(v, 0.72));
    // short circuit
    let mut v = vec![0.0; len(0.38)];
    let mut gate = 1.0;
    for (i, o) in v.iter_mut().enumerate() {
        if i % 260 == 0 {
            gate = if r.f() < 0.62 { r.range(0.4, 1.0) } else { 0.0 };
        }
        let t = i as f32 / SR;
        let buzz = if (t * 100.0).fract() < 0.32 { 1.0 } else { -0.35 };
        *o = (r.s() * 0.8 + buzz * 0.6) * gate * (1.0 - t / 0.38);
    }
    burst(&mut v, r, 0.0, (9000.0, 6000.0), 0.9, 1.3, 0.0004, 0.01, true);
    sfx.push(finish(v, 0.6));
    // plunger pushed on
    let mut v = vec![0.0; len(0.3)];
    voice(&mut v, |t| 300.0 - 600.0 * t, |t| 0.9 * env(t, 0.004, 0.06), &[1.0, 0.3]);
    burst(&mut v, r, 0.0, (900.0, 300.0), 2.0, 0.8, 0.003, 0.05, false);
    sfx.push(finish(v, 0.75));
    // plunger ripped off
    let mut v = vec![0.0; len(0.5)];
    voice(&mut v, |t| 170.0 + 5200.0 * t.min(0.09), |t| 1.2 * env(t, 0.003, 0.05), &[1.0, 0.4, 0.2]);
    burst(&mut v, r, 0.05, (5000.0, 1200.0), 1.2, 1.0, 0.001, 0.05, true);
    for _ in 0..8 {
        let (at, hz) = (0.06 + r.f() * 0.2, r.range(1800.0, 5200.0));
        ping(&mut v, at, hz, 0.15, 0.02);
    }
    sfx.push(finish(v, 0.9));
    // black hole collapsing
    let mut v = vec![0.0; len(1.0)];
    voice(&mut v, |t| 60.0 + 900.0 * (t / 0.42).min(1.0).powi(3), |t| if t < 0.42 { 0.5 * t / 0.42 } else { 0.0 }, &[1.0, 0.5, 0.3]);
    burst(&mut v, r, 0.42, (2500.0, 60.0), 0.8, 2.0, 0.001, 0.13, false);
    ping(&mut v, 0.42, 42.0, 1.4, 0.12);
    room(&mut v, 0.6, 1.8);
    sfx.push(finish(v, 0.9));
}

fn silly_loops(loops: &mut Vec<Vec<f32>>, r: &mut Rng) {
    // black hole: detuned drones and rushing air, all periodic over two seconds
    let mut a = Svf::default();
    let v = noise_loop(r, 2.0, |t, n, _| {
        let drone: f32 = [41.0, 41.5, 61.5, 82.0, 123.5].iter().map(|h| (TAU * h * t).sin()).sum();
        let sweep = 420.0 + 260.0 * (TAU * 1.0 * t).sin();
        drone * 0.20 + a.run(n, sweep, 2.5).1 * 0.45 * (1.0 + 0.4 * (TAU * 3.0 * t).sin())
    });
    loops.push(seamless(v, 2.0, 0.8));
    // magnet: rich CRT degauss hum with sub-harmonic buzz & gentle saturation
    let mut mf = Svf::default();
    let v = noise_loop(r, 1.0, |t, n, _| {
        let w = 1.0 + 0.3 * (TAU * 7.0 * t).sin();
        let raw = (TAU * 50.0 * t).sin() * 0.45
            + (TAU * 100.0 * t).sin()
            + 0.6 * (TAU * 200.0 * t).sin()
            + 0.35 * (TAU * 700.0 * t).sin();
        (raw * w * 0.32).tanh() + mf.run(n, 420.0, 2.0).1 * 0.08
    });
    loops.push(seamless(v, 1.0, 0.52));
    // pouring: bubbles over a thin stream
    let mut a = Svf::default();
    let mut v = noise_loop(r, 2.0, |_, n, _| a.run(n, 1500.0, 0.8).1 * 0.12);
    for _ in 0..70 {
        let (at, hz, amp) = (r.f() * 2.25, r.range(380.0, 1150.0), r.range(0.08, 0.35));
        let start = len(at);
        let mut ph = 0.0;
        for (i, o) in v.iter_mut().enumerate().skip(start).take(len(0.05)) {
            let t = (i - start) as f32 / SR;
            ph += TAU * hz * (1.0 + 7.0 * t) / SR;
            *o += f32::sin(ph) * amp * env(t, 0.003, 0.012);
        }
    }
    loops.push(seamless(v, 2.0, 0.5));
    // ball rolling over broken glass
    let (mut a, mut b) = (Svf::default(), Svf::default());
    let mut v = noise_loop(r, 2.0, |t, n, _| a.run(n, 150.0, 1.2).0 * (1.0 + 0.4 * (TAU * 4.0 * t).sin()) + b.run(n, 700.0, 1.0).1 * 0.12);
    for _ in 0..60 {
        let (at, hz, amp) = (r.f() * 2.25, r.range(2500.0, 7000.0), 0.3 * r.f());
        burst(&mut v, r, at, (hz, hz), 2.5, amp, 0.0005, 0.006, true);
    }
    loops.push(seamless(v, 2.0, 0.75));
}

impl Bank {
    pub fn build() -> Self {
        let mut r = Rng::new(2000);
        let r = &mut r;
        let mut sfx: Vec<Vec<f32>> = Vec::with_capacity(Sfx::COUNT);
        for k in 0..8 {
            sfx.push(smash(k, r));
        }
        for k in 0..9 {
            sfx.push(shell(k, r));
        }
        // machine gun reverberation
        let mut v = vec![0.0; len(1.3)];
        gunshot(&mut v, r, 0.0, 1.0);
        room(&mut v, 1.6, 2.4);
        sfx.push(finish(v, 0.8));
        // flame thrower: ignition, then the valve closing
        let mut v = vec![0.0; len(0.55)];
        burst(&mut v, r, 0.0, (300.0, 1500.0), 0.8, 1.0, 0.09, 0.14, false);
        burst(&mut v, r, 0.03, (600.0, 2600.0), 1.2, 0.5, 0.05, 0.10, true);
        ping(&mut v, 0.0, 3100.0, 0.10, 0.006);
        ping(&mut v, 0.02, 70.0, 0.8, 0.09);
        sfx.push(finish(v, 0.85));
        let mut v = vec![0.0; len(0.7)];
        burst(&mut v, r, 0.0, (1300.0, 150.0), 0.8, 1.0, 0.004, 0.13, false);
        burst(&mut v, r, 0.0, (5200.0, 2600.0), 1.0, 0.28, 0.004, 0.11, true);
        sfx.push(finish(v, 0.7));
        // paint gun: a cork popping out of a tube
        let mut v = vec![0.0; len(0.3)];
        let mut ph = 0.0;
        for (i, o) in v.iter_mut().enumerate() {
            let t = i as f32 / SR;
            ph += TAU * (170.0 + 560.0 * (-t / 0.02).exp()) / SR;
            *o += ph.sin() * env(t, 0.001, 0.045);
        }
        burst(&mut v, r, 0.0, (2600.0, 900.0), 1.0, 0.7, 0.001, 0.028, true);
        sfx.push(finish(v, 0.85));
        // splat
        let mut v = vec![0.0; len(0.45)];
        burst(&mut v, r, 0.0, (1900.0, 260.0), 1.8, 1.1, 0.002, 0.045, false);
        for _ in 0..12 {
            let (at, hz, a) = (0.01 + r.f() * 0.16, r.range(400.0, 1500.0), r.range(0.1, 0.45));
            burst(&mut v, r, at, (hz * 1.7, hz), 5.0, a, 0.002, 0.012, true);
        }
        sfx.push(finish(v, 0.85));
        // phaser: falling frequency-modulated tone
        let mut v = vec![0.0; len(0.5)];
        let (mut ph, mut fm) = (0.0, 0.0);
        for (i, o) in v.iter_mut().enumerate() {
            let t = i as f32 / SR;
            let hz = 260.0 + 2100.0 * (-t / 0.11).exp();
            fm += TAU * 61.0 / SR;
            ph += TAU * hz * (1.0 + 0.10 * f32::sin(fm)) / SR;
            let e = (t / 0.004).min(1.0) * (1.0 - t / 0.5).max(0.0).powf(1.3);
            *o = (f32::sin(ph) + 0.5 * f32::sin(ph * 2.01) + 0.25 * f32::sin(ph * 3.02 + f32::sin(fm))) * e;
        }
        burst(&mut v, r, 0.0, (6000.0, 1500.0), 2.0, 0.35, 0.002, 0.12, true);
        room(&mut v, 0.3, 1.0);
        sfx.push(finish(v, 0.75));
        // stamp: wood and rubber on a desk
        let mut v = vec![0.0; len(0.4)];
        ping(&mut v, 0.0, 105.0, 1.0, 0.045);
        ping(&mut v, 0.0, 236.0, 0.5, 0.028);
        ping(&mut v, 0.002, 610.0, 0.22, 0.014);
        burst(&mut v, r, 0.0, (1700.0, 300.0), 0.8, 0.9, 0.0008, 0.016, false);
        burst(&mut v, r, 0.11, (2600.0, 1400.0), 1.6, 0.14, 0.008, 0.02, true); // peeling off
        room(&mut v, 0.25, 0.7);
        sfx.push(finish(v, 0.95));
        // termite put down
        let mut v = vec![0.0; len(0.14)];
        for i in 0..5 {
            let hz = r.range(1500.0, 2600.0);
            burst(&mut v, r, i as f32 * 0.018, (hz, hz), 5.0, 0.7, 0.0006, 0.004, true);
        }
        sfx.push(finish(v, 0.5));
        // squish
        let mut v = vec![0.0; len(0.42)];
        burst(&mut v, r, 0.0, (3400.0, 2600.0), 2.0, 0.6, 0.0006, 0.007, true); // shell cracks
        for i in 0..18 {
            let at = 0.004 + i as f32 * 0.011 + r.f() * 0.008;
            let hz = r.range(300.0, 1100.0);
            burst(&mut v, r, at, (hz * 2.0, hz), 7.0, (1.0 - i as f32 / 20.0) * 0.7, 0.003, 0.011, true);
        }
        burst(&mut v, r, 0.0, (800.0, 150.0), 1.2, 0.8, 0.003, 0.05, false);
        sfx.push(finish(v, 0.9));

        silly_sfx(&mut sfx, r);
        // Goofy chicken cluck: "bok-bok-BAWK!"
        let mut v = vec![0.0; len(0.65)];
        let (mut f1, mut f2) = (Svf::default(), Svf::default());
        for (start, dur, base_hz, amp) in [(0.0, 0.11, 320.0, 0.7), (0.14, 0.11, 350.0, 0.8), (0.28, 0.28, 440.0, 1.0)] {
            let s0 = len(start);
            let mut ph = 0.0;
            for i in 0..len(dur) {
                let t = i as f32 / SR;
                let k = t / dur;
                let hz = base_hz * (1.0 + 0.55 * (k * PI).sin() + 0.12 * (TAU * 32.0 * t).sin());
                ph = (ph + hz / SR) % 1.0;
                let saw = ph * 2.0 - 1.0;
                let e = (t / 0.008).min(1.0) * (1.0 - k).powf(0.6);
                let sig = f1.run(saw, 720.0 + 420.0 * k, 3.8).1 * 0.7 + f2.run(saw, 1650.0 + 300.0 * k, 4.5).1 * 0.5;
                if s0 + i < v.len() { v[s0 + i] += sig * e * amp; }
            }
        }
        sfx.push(finish(v, 0.92));
        // Bowling pins: heavy ball-into-headpin crack + 18 staggered maple-wood pin knocks in a bowling alley!
        let mut v = vec![0.0; len(1.25)];
        // Initial heavy ball-on-headpin wooden impact
        ping(&mut v, 0.0, 220.0, 1.1, 0.055);
        ping(&mut v, 0.0, 960.0, 0.95, 0.032);
        burst(&mut v, r, 0.0, (4200.0, 900.0), 1.4, 1.35, 0.0005, 0.028, true);
        // Cascade of 18 maple-wood pins scattering & clacking
        for i in 0..18 {
            let at = 0.025 + i as f32 * 0.036 + r.f() * 0.045;
            let hz = r.range(860.0, 1850.0);
            let amp = r.range(0.40, 0.95) * (1.0 - i as f32 / 24.0);
            ping(&mut v, at, hz, amp, 0.028);
            ping(&mut v, at, hz * 1.58, amp * 0.55, 0.018);
            ping(&mut v, at, hz * 2.42, amp * 0.30, 0.012);
            burst(&mut v, r, at, (3200.0, 1100.0), 2.4, amp * 0.65, 0.0004, 0.014, true);
        }
        room(&mut v, 0.58, 1.65);
        sfx.push(finish(v, 0.96));
        // Strike celebration: Wii-Sports-inspired triumphant brass + glockenspiel fanfare + cheering crowd swell!
        let mut v = vec![0.0; len(1.55)];
        // Cheering bowling-alley crowd applause swell underneath
        let (mut cf1, mut cf2) = (Svf::default(), Svf::default());
        for (i, o) in v.iter_mut().enumerate() {
            let t = i as f32 / SR;
            let swell = (t / 0.25).min(1.0) * ((1.55 - t) / 0.55).clamp(0.0, 1.0);
            let n = r.s();
            *o += (cf1.run(n, 1150.0, 1.4).1 * 0.45 + cf2.run(n, 2600.0, 1.8).1 * 0.35) * swell * 0.38;
        }
        // Bright ascending brass/chime Strike fanfare (G4 -> C5 -> E5 -> G5 -> C6! chord)
        for &(at, hz, dur, a) in &[
            (0.00, 392.00f32, 0.14, 0.55),
            (0.08, 523.25, 0.14, 0.60),
            (0.16, 659.25, 0.14, 0.65),
            (0.24, 783.99, 0.16, 0.72),
            (0.34, 1046.50, 0.78, 0.85),
            (0.34, 783.99, 0.72, 0.58),
            (0.34, 659.25, 0.70, 0.52),
            (0.34, 523.25, 0.68, 0.48),
        ] {
            ping(&mut v, at, hz, a, dur);
            ping(&mut v, at, hz * 2.0, a * 0.38, dur * 0.65);
            ping(&mut v, at, hz * 3.0, a * 0.16, dur * 0.40);
        }
        room(&mut v, 0.50, 1.4);
        sfx.push(finish(v, 0.94));
        // Heavy grand piano crash: huge wooden thud + loud dissonant string cluster
        let mut v = vec![0.0; len(1.6)];
        ping(&mut v, 0.0, 58.0, 1.2, 0.14);
        burst(&mut v, r, 0.0, (900.0, 140.0), 0.9, 1.3, 0.001, 0.09, false);
        for &hz in &[110.0f32, 116.5, 146.8, 155.6, 207.6, 233.1, 277.2, 311.1, 370.0, 415.3, 466.2, 554.4] {
            ping(&mut v, 0.015, hz, 0.28, 0.48);
            ping(&mut v, 0.015, hz * 2.01, 0.14, 0.25);
        }
        room(&mut v, 0.55, 1.6);
        sfx.push(finish(v, 0.95));
        // C4 Bomb sharp electronic beep (CS-style 2950 Hz piezo chirp with smooth 3 ms release)
        let mut v = vec![0.0; len(0.14)];
        for (i, o) in v.iter_mut().enumerate() {
            let t = i as f32 / SR;
            let gate = ((0.085 - t) / 0.003).clamp(0.0, 1.0);
            *o = ((TAU * 2950.0 * t).sin() + 0.25 * (TAU * 5900.0 * t).sin()) * gate * (t / 0.002).min(1.0);
        }
        sfx.push(finish(v, 0.72));
        // Lightsaber ignition & plasma hum sweep (proper integrated phase)
        let mut v = vec![0.0; len(0.65)];
        let (mut ph, mut ph2, mut f) = (0.0f32, 0.0f32, Svf::default());
        for (i, o) in v.iter_mut().enumerate() {
            let t = i as f32 / SR;
            let hz = 92.0 + 38.0 * (-t / 0.08).exp();
            ph = (ph + hz / SR) % 1.0;
            ph2 += TAU * (hz * 2.01) / SR;
            let buzz = (ph * 2.0 - 1.0) * 0.6 + ph2.sin() * 0.4;
            let e = (t / 0.015).min(1.0) * (-t / 0.35).exp();
            *o = f.run(buzz, 480.0 + 1800.0 * (-t / 0.10).exp(), 2.2).0 * e;
        }
        burst(&mut v, r, 0.0, (4200.0, 900.0), 1.5, 0.65, 0.004, 0.09, true);
        sfx.push(finish(v, 0.88));
        // Ray Gun iconic retro sci-fi plasma blast ("PEW-BZZ-WOOOW!")
        let mut v = vec![0.0; len(0.46)];
        let (mut ph, mut fm, mut sub) = (0.0f32, 0.0f32, 0.0f32);
        for (i, o) in v.iter_mut().enumerate() {
            let t = i as f32 / SR;
            let hz = 240.0 + 2550.0 * (-t / 0.062).exp();
            fm += TAU * (118.0 - 45.0 * (t / 0.46)) / SR;
            ph += TAU * hz * (1.0 + 0.30 * fm.sin()) / SR;
            sub += TAU * (135.0 * (-t / 0.10).exp() + 55.0) / SR;
            let ring = ph.sin() * (0.68 + 0.32 * (fm * 1.5).sin());
            *o = (ring * 0.82 + sub.sin() * 0.35) * env(t, 0.0015, 0.15);
        }
        burst(&mut v, r, 0.0, (6200.0, 1400.0), 1.8, 0.65, 0.0006, 0.045, true);
        ping(&mut v, 0.0, 1180.0, 0.32, 0.07);
        room(&mut v, 0.35, 1.1);
        sfx.push(finish(v, 0.94));
        // Holy Hand Grenade angelic choir chord ("Hallelujah!") with true integrated vibrato phase
        let mut v = vec![0.0; len(1.3)];
        for &hz in &[261.63f32, 329.63, 392.0, 523.25, 659.25] {
            let mut ph = 0.0f32;
            for (i, o) in v.iter_mut().enumerate() {
                let t = i as f32 / SR;
                let vib = 1.0 + 0.008 * (TAU * 5.2 * t).sin();
                ph += TAU * hz * vib / SR;
                let e = (t / 0.12).min(1.0) * (1.0 - t / 1.3).max(0.0).powf(0.8);
                *o += (ph.sin() + 0.45 * (ph * 2.0).sin() + 0.2 * (ph * 3.0).sin()) * e * 0.22;
            }
        }
        room(&mut v, 0.65, 2.0);
        sfx.push(finish(v, 0.88));
        // Creeper sizzling fuse hiss ("Tssssss...")
        let mut v = vec![0.0; len(1.1)];
        burst(&mut v, r, 0.0, (5800.0, 3400.0), 1.4, 0.9, 0.03, 0.55, true);
        burst(&mut v, r, 0.05, (9200.0, 6200.0), 1.1, 0.5, 0.05, 0.45, true);
        sfx.push(finish(v, 0.85));
        // Sonic golden ring chime (bright high metallic shimmer)
        let mut v = vec![0.0; len(0.45)];
        ping(&mut v, 0.0, 1567.98, 0.7, 0.12);
        ping(&mut v, 0.055, 2093.0, 0.85, 0.18);
        ping(&mut v, 0.055, 4186.0, 0.35, 0.12);
        sfx.push(finish(v, 0.82));
        // Pac-Man retro arcade chomp ("waka", low-pass filtered to tame aliasing)
        let mut v = vec![0.0; len(0.18)];
        let (mut ph, mut lp) = (0.0f32, Svf::default());
        for (i, o) in v.iter_mut().enumerate() {
            let t = i as f32 / SR;
            let k = t / 0.18;
            let hz = 240.0 + 380.0 * (k * PI).sin();
            ph += TAU * hz / SR;
            let sq = lp.run(ph.sin().signum(), 3600.0, 0.9).0;
            *o = sq * 0.5 * (t / 0.005).min(1.0) * (1.0 - k);
        }
        sfx.push(finish(v, 0.72));
        // SnowThump: soft crunchy snow pack impact
        let mut v = vec![0.0; len(0.32)];
        ping(&mut v, 0.0, 110.0, 0.85, 0.045);
        burst(&mut v, r, 0.0, (2400.0, 500.0), 1.1, 1.0, 0.003, 0.065, false);
        burst(&mut v, r, 0.01, (5500.0, 2800.0), 1.4, 0.55, 0.005, 0.09, true);
        sfx.push(finish(v, 0.80));
        // Portal: sci-fi harmonic whoosh warp
        let mut v = vec![0.0; len(0.48)];
        voice(&mut v, |t| 240.0 + 920.0 * (t / 0.45 * PI).sin().max(0.0), |t| env(t, 0.015, 0.16), &[1.0, 0.6, 0.35, 0.2]);
        burst(&mut v, r, 0.0, (1200.0, 3600.0), 2.5, 0.45, 0.02, 0.14, true);
        room(&mut v, 0.45, 1.3);
        sfx.push(finish(v, 0.85));
        // GravityPunt: heavy zero-point electromagnetic thump
        let mut v = vec![0.0; len(0.55)];
        voice(&mut v, |t| 65.0 + 380.0 * (-t / 0.06).exp(), |t| 1.2 * env(t, 0.003, 0.18), &[1.0, 0.5, 0.3]);
        burst(&mut v, r, 0.0, (3200.0, 220.0), 1.0, 1.2, 0.002, 0.10, false);
        room(&mut v, 0.35, 1.1);
        sfx.push(finish(v, 0.92));
        // Clang: bright metallic pan / crowbar ring
        let mut v = vec![0.0; len(1.0)];
        ping(&mut v, 0.0, 180.0, 0.8, 0.05);
        for (h, a, d) in [(1.0, 0.75, 0.38), (1.47, 0.55, 0.30), (2.23, 0.45, 0.22), (3.11, 0.30, 0.15), (4.65, 0.18, 0.09)] {
            ping(&mut v, 0.0, 520.0 * h, a, d);
        }
        burst(&mut v, r, 0.0, (4800.0, 1200.0), 1.5, 0.75, 0.0006, 0.025, true);
        room(&mut v, 0.35, 1.0);
        sfx.push(finish(v, 0.90));
        // 51 Whoosh: snappy throwing air whoosh (Egg, Pie, Boomerang)
        let mut v = vec![0.0; len(0.28)];
        burst(&mut v, r, 0.0, (400.0, 2200.0), 2.2, 1.1, 0.03, 0.09, true);
        voice(&mut v, |t| 220.0 + 520.0 * (t / 0.24 * PI).sin().max(0.0), |t| 0.35 * env(t, 0.03, 0.08), &[1.0]);
        sfx.push(finish(v, 0.78));
        // 52 EggCrack: crisp shell crack + wet yolk plop
        let mut v = vec![0.0; len(0.40)];
        burst(&mut v, r, 0.0, (6200.0, 2800.0), 2.2, 1.1, 0.0005, 0.014, true);
        burst(&mut v, r, 0.015, (1400.0, 240.0), 2.0, 1.0, 0.003, 0.055, false);
        for _ in 0..8 {
            let (at, hz) = (0.02 + r.f() * 0.14, r.range(380.0, 1100.0));
            burst(&mut v, r, at, (hz * 1.8, hz), 5.0, 0.35, 0.002, 0.012, true);
        }
        sfx.push(finish(v, 0.85));
        // 53 Punch: heavy leather boxing glove impact
        let mut v = vec![0.0; len(0.45)];
        voice(&mut v, |t| 48.0 + 140.0 * (-t / 0.035).exp(), |t| 1.4 * env(t, 0.002, 0.11), &[1.0, 0.35]);
        burst(&mut v, r, 0.0, (1600.0, 180.0), 0.9, 1.3, 0.001, 0.05, false);
        room(&mut v, 0.25, 0.7);
        sfx.push(finish(v, 0.95));
        // 54 Slash: sharp metallic sword/axe whoosh + crisp cleave
        let mut v = vec![0.0; len(0.36)];
        burst(&mut v, r, 0.0, (5200.0, 1100.0), 2.0, 1.1, 0.006, 0.075, true);
        ping(&mut v, 0.01, 2400.0, 0.45, 0.08);
        ping(&mut v, 0.01, 3780.0, 0.28, 0.06);
        sfx.push(finish(v, 0.85));
        // 55 Snip: crisp twin metallic scissor-blade snip
        let mut v = vec![0.0; len(0.22)];
        for at in [0.0, 0.055] {
            burst(&mut v, r, at, (7500.0, 3200.0), 2.8, 0.95, 0.0005, 0.016, true);
            ping(&mut v, at, 3200.0, 0.5, 0.025);
            ping(&mut v, at, 5100.0, 0.3, 0.018);
        }
        sfx.push(finish(v, 0.80));
        // 56 Swat: fast plastic fly-swatter whip-crack slap
        let mut v = vec![0.0; len(0.26)];
        burst(&mut v, r, 0.0, (4800.0, 700.0), 1.3, 1.4, 0.0005, 0.024, false);
        ping(&mut v, 0.0, 290.0, 0.75, 0.022);
        sfx.push(finish(v, 0.90));
        // 57 NailShot: pneumatic air-psst + sharp metallic nail clack
        let mut v = vec![0.0; len(0.26)];
        burst(&mut v, r, 0.0, (6500.0, 1800.0), 1.5, 0.95, 0.0004, 0.022, true);
        ping(&mut v, 0.0, 1450.0, 0.75, 0.025);
        ping(&mut v, 0.0, 3120.0, 0.50, 0.018);
        ping(&mut v, 0.0, 190.0, 0.70, 0.030);
        sfx.push(finish(v, 0.88));
        // 58 Shotgun: thunderous 12-gauge blast + mechanical "chk-chk" pump rack
        let mut v = vec![0.0; len(0.95)];
        burst(&mut v, r, 0.0, (5500.0, 120.0), 0.7, 2.2, 0.0005, 0.14, false);
        voice(&mut v, |t| 42.0 + 110.0 * (-t / 0.05).exp(), |t| 1.4 * env(t, 0.001, 0.16), &[1.0, 0.4]);
        // pump-action rack: chk (0.34s) - chk (0.48s)
        burst(&mut v, r, 0.34, (4400.0, 1800.0), 2.5, 0.55, 0.002, 0.028, true);
        ping(&mut v, 0.34, 1850.0, 0.25, 0.02);
        burst(&mut v, r, 0.48, (5200.0, 2200.0), 2.5, 0.65, 0.002, 0.032, true);
        ping(&mut v, 0.48, 2300.0, 0.30, 0.022);
        room(&mut v, 0.55, 1.5);
        sfx.push(finish(v, 0.98));
        // 59 ThunderBoom: massive BO1 Thundergun pneumatic compressed-air cannon blast ("THWOOOM-PSSSSHHH!")
        let mut v = vec![0.0; len(1.45)];
        voice(&mut v, |t| 28.0 + 220.0 * (-t / 0.06).exp(), |t| 1.65 * env(t, 0.001, 0.34), &[1.0, 0.7, 0.35]);
        burst(&mut v, r, 0.0, (4600.0, 180.0), 0.75, 2.0, 0.002, 0.30, false);
        burst(&mut v, r, 0.05, (6800.0, 1400.0), 1.4, 1.25, 0.015, 0.45, true);
        room(&mut v, 0.75, 1.9);
        sfx.push(finish(v, 0.98));
        // 60 CymbalClap: Monkey Bomb wind-up carnival music-box jingle + rhythmic brass cymbal claps!
        let mut v = vec![0.0; len(1.85)];
        // Bouncy high-pitched music-box circus melody
        let melody = [
            (0.00, 1046.50f32), (0.14, 1318.51), (0.28, 1567.98), (0.42, 1318.51),
            (0.56, 1174.66), (0.70, 1479.98), (0.84, 1567.98), (0.98, 1046.50),
            (1.12, 1318.51), (1.26, 1567.98), (1.40, 1760.00), (1.54, 1567.98),
        ];
        for &(at, hz) in &melody {
            ping(&mut v, at, hz, 0.42, 0.20);
            ping(&mut v, at, hz * 2.0, 0.18, 0.11);
        }
        // Rhythmic brass cymbal claps on every other beat
        for &at in &[0.14f32, 0.56, 0.98, 1.40] {
            burst(&mut v, r, at, (9200.0, 4000.0), 1.3, 0.95, 0.0006, 0.11, true);
            for &hz in &[1480.0f32, 2210.0, 3140.0, 4680.0] {
                ping(&mut v, at, hz, 0.18, 0.13);
            }
        }
        room(&mut v, 0.42, 1.15);
        sfx.push(finish(v, 0.90));
        // 61 NeedlerShot: crystalline Halo pink-shard zip-ping
        let mut v = vec![0.0; len(0.24)];
        voice(&mut v, |t| 2400.0 - 1500.0 * (t / 0.12).min(1.0), |t| 0.85 * env(t, 0.002, 0.065), &[1.0, 0.65, 0.35]);
        ping(&mut v, 0.0, 3850.0, 0.45, 0.045);
        burst(&mut v, r, 0.0, (7000.0, 3000.0), 3.0, 0.4, 0.001, 0.025, true);
        sfx.push(finish(v, 0.82));
        // 62 PlasmaShot: heavy Metroid charged Arm Cannon blast
        let mut v = vec![0.0; len(0.55)];
        voice(&mut v, |t| 110.0 + 1350.0 * (-t / 0.08).exp(), |t| 1.1 * env(t, 0.002, 0.18), &[1.0, 0.7, 0.4, 0.2]);
        burst(&mut v, r, 0.0, (4600.0, 420.0), 1.2, 1.0, 0.002, 0.11, false);
        room(&mut v, 0.4, 1.2);
        sfx.push(finish(v, 0.92));
        // 63 BfgBlast: iconic DOOM deep resonant emerald plasma discharge
        let mut v = vec![0.0; len(1.4)];
        voice(&mut v, |t| 52.0 + 620.0 * (-t / 0.18).exp() + 28.0 * (TAU * 36.0 * t).sin(), |t| 1.3 * env(t, 0.006, 0.42), &[1.0, 0.8, 0.5, 0.3]);
        burst(&mut v, r, 0.0, (3800.0, 140.0), 0.8, 1.7, 0.004, 0.32, false);
        room(&mut v, 0.65, 1.9);
        sfx.push(finish(v, 0.98));
        // 64 Pokeball: crisp ball-open shimmer + electronic capture chime
        let mut v = vec![0.0; len(0.52)];
        burst(&mut v, r, 0.0, (5400.0, 2200.0), 2.4, 0.55, 0.002, 0.04, true);
        ping(&mut v, 0.0, 880.0, 0.65, 0.10);
        ping(&mut v, 0.07, 1318.5, 0.75, 0.14);
        ping(&mut v, 0.15, 1760.0, 0.70, 0.18);
        sfx.push(finish(v, 0.84));
        // 65 PikaZap: cute high chirpy electric squeak + crackling thunderbolt
        let mut v = vec![0.0; len(0.45)];
        voice(&mut v, |t| if t < 0.11 { 1150.0 + 3800.0 * t } else { 1500.0 + 2600.0 * (t - 0.11).min(0.12) }, |t| if t < 0.24 { env(t, 0.005, 0.10) * 0.75 } else { 0.0 }, &[1.0, 0.4, 0.2]);
        burst(&mut v, r, 0.08, (8500.0, 2800.0), 1.6, 0.95, 0.002, 0.14, true);
        sfx.push(finish(v, 0.86));
        // 66 StarSpit: bright cartoon Kirby star-pop chime
        let mut v = vec![0.0; len(0.42)];
        voice(&mut v, |t| 260.0 + 1200.0 * (t / 0.08).min(1.0), |t| 0.85 * env(t, 0.003, 0.09), &[1.0, 0.45]);
        ping(&mut v, 0.04, 1568.0, 0.65, 0.14);
        ping(&mut v, 0.10, 2093.0, 0.55, 0.16);
        sfx.push(finish(v, 0.84));
        // 67 KeyUnlock: magical Kingdom Hearts crystalline lock-chime arpeggio
        let mut v = vec![0.0; len(0.85)];
        for (i, &hz) in [1046.5f32, 1318.5, 1568.0, 2093.0, 2637.0].iter().enumerate() {
            let at = i as f32 * 0.045;
            ping(&mut v, at, hz, 0.55, 0.22);
            ping(&mut v, at, hz * 2.0, 0.20, 0.14);
        }
        room(&mut v, 0.45, 1.3);
        sfx.push(finish(v, 0.86));
        // 68 ShellBonk: hollow Mario Kart shell clack-bonk
        let mut v = vec![0.0; len(0.28)];
        voice(&mut v, |t| 360.0 + 380.0 * (-t / 0.025).exp(), |t| 1.1 * env(t, 0.001, 0.065), &[1.0, 0.5, 0.25]);
        burst(&mut v, r, 0.0, (2800.0, 900.0), 2.5, 0.75, 0.0008, 0.022, true);
        sfx.push(finish(v, 0.86));
        // 69 SheepBaa: funny Worms bleating "Baaaa!" (dual vocal formant + LP)
        let mut v = vec![0.0; len(0.55)];
        let (mut f1, mut f2, mut lp) = (Svf::default(), Svf::default(), Svf::default());
        let mut ph = 0.0f32;
        for (i, o) in v.iter_mut().enumerate() {
            let t = i as f32 / SR;
            let vib = 1.0 + 0.07 * (TAU * 22.0 * t).sin();
            let hz = (290.0 - 45.0 * t) * vib;
            ph = (ph + hz / SR) % 1.0;
            let saw = lp.run(ph * 2.0 - 1.0, 4200.0, 0.8).0;
            let e = (t / 0.02).min(1.0) * ((0.52 - t) / 0.12).clamp(0.0, 1.0);
            let form1 = f1.run(saw, 860.0 + 180.0 * (TAU * 22.0 * t).sin(), 4.2).1;
            let form2 = f2.run(saw, 1950.0 + 220.0 * (TAU * 22.0 * t).sin(), 3.6).1;
            *o = (form1 * 0.75 + form2 * 0.42 + saw * 0.08) * e;
        }
        sfx.push(finish(v, 0.82));
        // 70 StickerPop: bouncy LittleBigPlanet bubbly fabric sticker pop
        let mut v = vec![0.0; len(0.24)];
        voice(&mut v, |t| 340.0 + 980.0 * (t / 0.06).min(1.0), |t| 1.0 * env(t, 0.002, 0.045), &[1.0, 0.35]);
        ping(&mut v, 0.03, 1280.0, 0.35, 0.04);
        sfx.push(finish(v, 0.80));
        // 71 Kiss: playful lipstick "mwah!" smooch pop
        let mut v = vec![0.0; len(0.26)];
        voice(&mut v, |t| 520.0 + 1650.0 * (t / 0.055).min(1.0), |t| 0.9 * env(t, 0.004, 0.035), &[1.0, 0.3]);
        burst(&mut v, r, 0.03, (5500.0, 2400.0), 2.0, 0.6, 0.002, 0.028, true);
        sfx.push(finish(v, 0.78));
        // 72 BlockBreak: crunchy Minecraft stone-block crack
        let mut v = vec![0.0; len(0.32)];
        for at in [0.0, 0.025, 0.055] {
            burst(&mut v, r, at, (2800.0, 420.0), 1.4, 0.95, 0.0006, 0.032, false);
            ping(&mut v, at, r.range(240.0, 460.0), 0.55, 0.028);
        }
        sfx.push(finish(v, 0.88));
        // 73 TetrisDrop: clean retro 8-bit chiptune block lock-in blip (LP filtered)
        let mut v = vec![0.0; len(0.22)];
        let (mut ph, mut lp) = (0.0f32, Svf::default());
        for (i, o) in v.iter_mut().enumerate() {
            let t = i as f32 / SR;
            let hz = if t < 0.06 { 440.0 } else { 659.25 };
            ph += TAU * hz / SR;
            let sq = lp.run(ph.sin().signum(), 4400.0, 0.9).0;
            *o = sq * 0.55 * env(t, 0.002, 0.075);
        }
        sfx.push(finish(v, 0.78));
        // 74 Siren: warning klaxon alarm for Big Red Button
        let mut v = vec![0.0; len(0.85)];
        voice(&mut v, |t| 520.0 + 360.0 * (TAU * 3.0 * t).sin(), |t| 0.8 * (t / 0.02).min(1.0) * ((0.82 - t) / 0.1).clamp(0.0, 1.0), &[1.0, 0.65, 0.4, 0.25]);
        sfx.push(finish(v, 0.85));
        // 75 ErrorChime: classic Windows critical-error chord ("BONG!")
        let mut v = vec![0.0; len(0.65)];
        for &hz in &[196.0f32, 233.08, 311.13, 392.0] {
            ping(&mut v, 0.0, hz, 0.50, 0.22);
            ping(&mut v, 0.0, hz * 2.0, 0.22, 0.12);
        }
        room(&mut v, 0.35, 1.0);
        sfx.push(finish(v, 0.90));
        // 76 FuseLight: match strike + sizzling fuse hiss
        let mut v = vec![0.0; len(0.45)];
        burst(&mut v, r, 0.0, (4200.0, 1800.0), 1.8, 0.9, 0.004, 0.04, true);
        burst(&mut v, r, 0.04, (7800.0, 4800.0), 1.4, 0.65, 0.01, 0.22, true);
        sfx.push(finish(v, 0.80));
        // 77 ZombieGroan: raspy Call of Duty Zombies low guttural snarl
        let mut v = vec![0.0; len(0.72)];
        let (mut f1, mut f2) = (Svf::default(), Svf::default());
        let mut ph = 0.0f32;
        for (i, o) in v.iter_mut().enumerate() {
            let t = i as f32 / SR;
            let k = t / 0.72;
            let hz = 92.0 + 38.0 * (k * PI).sin() - 28.0 * k + 11.0 * (TAU * 24.0 * t).sin();
            ph = (ph + hz / SR) % 1.0;
            let saw = (ph * 2.0 - 1.0) + r.s() * 0.45;
            let e = (t / 0.05).min(1.0) * (1.0 - k).powf(0.7);
            *o = (f1.run(saw, 420.0 + 260.0 * (k * PI).sin(), 3.2).1 * 0.7 + f2.run(saw, 1150.0, 2.8).1 * 0.45) * e;
        }
        room(&mut v, 0.4, 1.2);
        sfx.push(finish(v, 0.88));
        // 78 TortoiseChomp: crisp leafy dandelion crunch!
        let mut v = vec![0.0; len(0.24)];
        burst(&mut v, r, 0.0, (2400.0, 900.0), 2.2, 0.85, 0.002, 0.045, true);
        burst(&mut v, r, 0.035, (3800.0, 1500.0), 2.8, 0.72, 0.002, 0.055, true);
        burst(&mut v, r, 0.085, (1900.0, 750.0), 1.9, 0.55, 0.003, 0.040, true);
        sfx.push(finish(v, 0.82));
        // 79 LeafRustle: soft grassy dandelion sprout rustle
        let mut v = vec![0.0; len(0.32)];
        burst(&mut v, r, 0.0, (4400.0, 2200.0), 1.4, 0.55, 0.015, 0.14, true);
        burst(&mut v, r, 0.06, (6200.0, 3200.0), 1.6, 0.45, 0.012, 0.12, true);
        sfx.push(finish(v, 0.75));
        // 80 SnailRetract: cute wet suction squelch when snail drops or tucks into shell
        let mut v = vec![0.0; len(0.22)];
        voice(&mut v, |t| 240.0 + 480.0 * (t / 0.14).min(1.0), |t| env(t, 0.006, 0.14), &[1.0, 0.35]);
        burst(&mut v, r, 0.02, (1600.0, 700.0), 3.2, 0.42, 0.004, 0.06, true);
        sfx.push(finish(v, 0.80));
        // 81 Spare: upbeat Wii-style "Nice Spare!" chime fanfare + warm applause burst
        let mut v = vec![0.0; len(1.25)];
        let mut cf = Svf::default();
        for (i, o) in v.iter_mut().enumerate() {
            let t = i as f32 / SR;
            let swell = (t / 0.18).min(1.0) * ((1.25 - t) / 0.45).clamp(0.0, 1.0);
            *o += cf.run(r.s(), 1800.0, 1.5).1 * swell * 0.28;
        }
        for (at, hz, dur) in [
            (0.00, 523.25, 0.16), (0.09, 659.25, 0.16), (0.18, 783.99, 0.18),
            (0.28, 880.00, 0.18), (0.38, 1046.5, 0.68), (0.38, 783.99, 0.62), (0.38, 659.25, 0.58),
        ] {
            ping(&mut v, at, hz, 0.58, dur);
            ping(&mut v, at, hz * 2.0, 0.22, dur * 0.6);
        }
        room(&mut v, 0.48, 1.1);
        sfx.push(finish(v, 0.92));
        // 82 PackAPunch: mechanical gear-clunk + electric PaP whir + upbeat saloon/chime upgrade ding!
        let mut v = vec![0.0; len(1.35)];
        burst(&mut v, r, 0.0, (1400.0, 320.0), 1.8, 0.9, 0.002, 0.08, false);
        voice(&mut v, |t| 140.0 + 520.0 * (t / 0.55).min(1.0), |t| if t < 0.58 { env(t, 0.04, 0.22) * 0.55 } else { 0.0 }, &[1.0, 0.5, 0.35]);
        for (at, hz, dur) in [
            (0.45, 587.33, 0.16), (0.56, 739.99, 0.16), (0.67, 880.0, 0.18),
            (0.78, 1174.66, 0.48), (0.78, 880.0, 0.45), (0.78, 1479.98, 0.42),
        ] {
            ping(&mut v, at, hz, 0.65, dur);
        }
        room(&mut v, 0.55, 1.2);
        sfx.push(finish(v, 0.94));
        // 83 RayGunPap: Pack-a-Punched Porter's X2 metallic dual-tone harmonic laser pew!
        let mut v = vec![0.0; len(0.42)];
        voice(&mut v, |t| 1950.0 * (-t / 0.07).exp() + 260.0 + 180.0 * (TAU * 38.0 * t).sin(), |t| env(t, 0.001, 0.14), &[1.0, 0.65, 0.4, 0.25]);
        ping(&mut v, 0.0, 1480.0, 0.55, 0.12);
        ping(&mut v, 0.015, 2220.0, 0.45, 0.14);
        burst(&mut v, r, 0.0, (7200.0, 1800.0), 1.6, 0.75, 0.001, 0.09, true);
        room(&mut v, 0.4, 1.1);
        sfx.push(finish(v, 0.95));
        // 84 ThunderPap: Pack-a-Punched Zeus Cannon harmonic thunder-boom + electric crackle!
        let mut v = vec![0.0; len(1.55)];
        voice(&mut v, |t| 24.0 + 260.0 * (-t / 0.055).exp(), |t| 1.8 * env(t, 0.001, 0.38), &[1.0, 0.75, 0.45]);
        ping(&mut v, 0.0, 620.0, 0.55, 0.22);
        ping(&mut v, 0.02, 1240.0, 0.48, 0.26);
        burst(&mut v, r, 0.0, (6400.0, 160.0), 0.7, 2.2, 0.001, 0.36, false);
        burst(&mut v, r, 0.04, (8400.0, 1800.0), 1.5, 1.3, 0.01, 0.52, true);
        room(&mut v, 0.8, 2.0);
        sfx.push(finish(v, 0.99));

        let mut loops = vec![engine(r, 1.6, 31.0, 0.10, 0.0), engine(r, 1.2, 118.0, 0.03, 1.0)];
        // machine gun, 14 rounds per second like the simulation
        let mut v = vec![0.0; len(1.0 + 0.2)];
        for i in 0..17 {
            let a = r.range(0.85, 1.0);
            gunshot(&mut v, r, i as f32 / 14.0, a);
        }
        room(&mut v, 0.5, 1.2);
        loops.push(seamless(v, 1.0, 0.85));
        // flame jet
        let (mut a, mut b) = (Svf::default(), Svf::default());
        let v = noise_loop(r, 2.0, |t, n, _| {
            let w = 1.0 + 0.25 * (TAU * 11.0 * t).sin() * (TAU * 1.5 * t).sin();
            a.run(n, 520.0 * w, 0.8).0 * 1.2 * w + b.run(n, 2100.0 * w, 0.9).1 * 0.28
        });
        loops.push(seamless(v, 2.0, 0.7));
        // burning: low roar with crackles
        let mut a = Svf::default();
        let mut v = noise_loop(r, 3.0, |t, n, _| a.run(n, 170.0 + 60.0 * (TAU * t * 2.0 / 3.0).sin(), 0.8).0 * 0.7);
        for _ in 0..95 {
            let (at, hz, amp) = (r.f() * 3.25, r.range(1200.0, 6000.0), r.f().powi(3) * 0.95 + 0.06);
            let d = r.range(0.002, 0.009);
            burst(&mut v, r, at, (hz, hz * 0.6), 1.5, amp, 0.0004, d, true);
        }
        loops.push(seamless(v, 3.0, 0.7));
        // termites: nibbling
        let mut v = vec![0.0; len(2.0 + 0.3)];
        let mut at = 0.0;
        while at < 2.2 {
            let hz = r.range(1900.0, 3600.0);
            let amp = r.range(0.35, 1.0);
            burst(&mut v, r, at, (hz, hz * 0.7), 4.0, amp, 0.0008, 0.006, true);
            burst(&mut v, r, at + 0.02, (hz * 0.6, hz * 0.4), 3.0, amp * 0.6, 0.002, 0.009, true);
            at += if r.f() < 0.15 { r.range(0.14, 0.26) } else { r.range(0.045, 0.085) };
        }
        loops.push(seamless(v, 2.0, 0.6));
        // pressure washer
        let (mut a, mut b, mut c) = (Svf::default(), Svf::default(), Svf::default());
        let v = noise_loop(r, 2.0, |t, n, r| {
            let gurgle = 700.0 + 260.0 * (TAU * 3.5 * t).sin() * (TAU * 5.0 * t).cos() + 60.0 * r.s();
            a.run(n, 4800.0, 0.8).1 * 0.5 + b.run(n, 1700.0, 0.7).0 * 0.35 + c.run(n, gurgle, 5.0).1 * 0.16
        });
        loops.push(seamless(v, 2.0, 0.6));
        silly_loops(&mut loops, r);
        // Vacuum cleaner: steady electric turbine whine + airy suction hiss
        let (mut va, mut vb) = (Svf::default(), Svf::default());
        let v = noise_loop(r, 2.0, |t, n, _| {
            let hum = (TAU * 215.0 * t).sin() * 0.26 + (TAU * 430.0 * t).sin() * 0.16 + (TAU * 645.0 * t).sin() * 0.08;
            let air = va.run(n, 3200.0, 0.7).2 * 0.35 + vb.run(n, 950.0, 1.1).1 * 0.28;
            hum + air
        });
        loops.push(seamless(v, 2.0, 0.58));
        // Rub: soft rubber eraser scrubbing back and forth
        let mut ra = Svf::default();
        let v = noise_loop(r, 1.5, |t, n, _| {
            let stroke = 0.45 + 0.55 * (TAU * 4.0 * t).sin().abs();
            ra.run(n, 1400.0 + 500.0 * stroke, 1.4).1 * stroke
        });
        loops.push(seamless(v, 1.5, 0.45));
        // Sparkle: shimmering rainbow pen chimes with airy room shimmer & harmonics
        let mut v = vec![0.0; len(2.0 + 0.3)];
        for i in 0..24 {
            let at = i as f32 * 0.088 + r.f() * 0.03;
            let hz = [1046.5, 1174.7, 1318.5, 1568.0, 1760.0, 2093.0][r.below(6)];
            ping(&mut v, at, hz, 0.35, 0.14);
            ping(&mut v, at, hz * 2.0, 0.14, 0.09);
        }
        room(&mut v, 0.45, 1.1);
        loops.push(seamless(v, 2.0, 0.48));
        // Charge: rising/pulsing Metroid plasma hum with sweeping resonant filter
        let mut ca = Svf::default();
        let v = noise_loop(r, 1.5, |t, n, _| {
            let pulse = 0.7 + 0.3 * (TAU * 6.0 * t).sin();
            let hum = (TAU * 180.0 * t).sin() * 0.4 + (TAU * 362.0 * t).sin() * 0.28 + (TAU * 540.0 * t).sin() * 0.15;
            let cutoff = 1200.0 + 950.0 * (TAU * 2.0 * t).sin();
            hum * pulse + ca.run(n + hum * 0.3, cutoff, 2.6).1 * 0.24
        });
        loops.push(seamless(v, 1.5, 0.55));
        // Spray: fine aerosol paint hiss
        let (mut sa, mut sb) = (Svf::default(), Svf::default());
        let v = noise_loop(r, 1.5, |t, n, _| {
            let w = 0.85 + 0.15 * (TAU * 8.0 * t).sin();
            (sa.run(n, 5800.0, 0.9).2 * 0.65 + sb.run(n, 2600.0, 1.3).1 * 0.35) * w
        });
        loops.push(seamless(v, 1.5, 0.52));
        // SaberHum: iconic warm oscillating plasma blade hum
        let mut ha = Svf::default();
        let v = noise_loop(r, 2.0, |t, n, _| {
            let beat = 1.0 + 0.22 * (TAU * 3.5 * t).sin();
            let saw = (TAU * 94.0 * t).sin() * 0.55 + (TAU * 95.5 * t).sin() * 0.45 + (TAU * 189.0 * t).sin() * 0.32 + (TAU * 284.0 * t).sin() * 0.18;
            ha.run(saw * beat + n * 0.04, 620.0, 1.6).0
        });
        loops.push(seamless(v, 2.0, 0.62));
        // Drill: high-RPM electric power drill motor whine (true integrated phase, zero pitch-wobble bug!)
        let (mut da, mut dph) = (Svf::default(), 0.0f32);
        let v = noise_loop(r, 1.5, |t, n, _| {
            let hz = 340.0 + 18.0 * (TAU * 6.0 * t).sin();
            dph += TAU * hz / SR;
            let motor = dph.sin() * 0.45 + (dph * 2.0).sin() * 0.32 + (dph * 3.0).sin() * 0.18;
            motor + da.run(n, 2800.0, 1.4).1 * 0.32
        });
        loops.push(seamless(v, 1.5, 0.62));
        // Freeze: crystalline icy wind & sparkling frost beam
        let (mut fa, mut fb) = (Svf::default(), Svf::default());
        let v = noise_loop(r, 2.0, |t, n, _| {
            let shimmer = 0.7 + 0.3 * (TAU * 7.0 * t).sin();
            fa.run(n, 4800.0 + 1400.0 * (TAU * 2.5 * t).sin(), 2.2).1 * 0.55 * shimmer + fb.run(n, 7200.0, 1.2).2 * 0.35
        });
        loops.push(seamless(v, 2.0, 0.55));
        // Boomerang: rhythmic spinning air-blade "whup-whup-whup"
        let mut ba = Svf::default();
        let v = noise_loop(r, 1.0, |t, n, _| {
            let pulse = (0.5 + 0.5 * (TAU * 8.0 * t).sin()).powi(2);
            ba.run(n, 620.0 + 900.0 * pulse, 2.4).1 * pulse * 0.9 + (TAU * 160.0 * t).sin() * pulse * 0.25
        });
        loops.push(seamless(v, 1.0, 0.60));
        // Optional local WAV overrides in sounds/<name>.wav (ignored by git)
        for (slot, file) in [
            (Sfx::Pins.index(), "bowling-pins.wav"),
            (Sfx::Strike.index(), "bowling-strike.wav"),
            (Sfx::Spare.index(), "bowling-spare.wav"),
            (Sfx::CymbalClap.index(), "monkey-bomb.wav"),
            (Sfx::RayGun.index(), "ray-gun.wav"),
            (Sfx::RayGunPap.index(), "ray-gun-pap.wav"),
            (Sfx::ThunderBoom.index(), "thundergun.wav"),
            (Sfx::ThunderPap.index(), "thundergun-pap.wav"),
            (Sfx::PackAPunch.index(), "pack-a-punch.wav"),
            (Sfx::ZombieGroan.index(), "zombie-groan.wav"),
            (Sfx::Portal.index(), "portal-gun.wav"),
            (Sfx::GravityPunt.index(), "gravity-gun.wav"),
            (Sfx::Lightsaber.index(), "lightsaber.wav"),
            (Sfx::C4Beep.index(), "c4-bomb.wav"),
            (Sfx::HolyChoir.index(), "holy-grenade.wav"),
            (Sfx::CreeperHiss.index(), "creeper.wav"),
            (Sfx::SonicRing.index(), "sonic.wav"),
            (Sfx::PacChomp.index(), "pac-man.wav"),
            (Sfx::PikaZap.index(), "pikachu.wav"),
            (Sfx::StarSpit.index(), "kirby.wav"),
            (Sfx::KeyUnlock.index(), "keyblade.wav"),
            (Sfx::ShellBonk.index(), "green-shell.wav"),
            (Sfx::SheepBaa.index(), "super-sheep.wav"),
            (Sfx::StickerPop.index(), "sackboy.wav"),
            (Sfx::BfgBlast.index(), "bfg-9000.wav"),
            (Sfx::NeedlerShot.index(), "needler.wav"),
            (Sfx::PlasmaShot.index(), "arm-cannon.wav"),
            (Sfx::BlockBreak.index(), "diamond-pickaxe.wav"),
            (Sfx::TetrisDrop.index(), "tetromino.wav"),
        ] {
            if let Some(wav) = load_wav_override(file) {
                sfx[slot] = wav;
            }
        }
        Self { sfx, loops }
    }
}

/// Load a local 16-bit PCM or 32-bit float WAV from `sounds/<file>` and resample to `RATE` mono f32.
fn load_wav_override(file: &str) -> Option<Vec<f32>> {
    let bytes = std::fs::read(std::path::Path::new("sounds").join(file)).ok()?;
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return None;
    }
    let (mut fmt, mut ch, mut sr, mut bits) = (0u16, 1u16, RATE as u32, 16u16);
    let mut data: Option<&[u8]> = None;
    let mut i = 12usize;
    while i + 8 <= bytes.len() {
        let id = &bytes[i..i + 4];
        let sz = u32::from_le_bytes(bytes[i + 4..i + 8].try_into().ok()?) as usize;
        let end = (i + 8 + sz).min(bytes.len());
        if id == b"fmt " && end >= i + 24 {
            fmt = u16::from_le_bytes([bytes[i + 8], bytes[i + 9]]);
            ch = u16::from_le_bytes([bytes[i + 10], bytes[i + 11]]).max(1);
            sr = u32::from_le_bytes(bytes[i + 12..i + 16].try_into().ok()?).max(8000);
            bits = u16::from_le_bytes([bytes[i + 22], bytes[i + 23]]);
        } else if id == b"data" {
            data = Some(&bytes[i + 8..end]);
        }
        i = i + 8 + sz + (sz & 1);
    }
    let raw = data?;
    let mono: Vec<f32> = match (fmt, bits) {
        (1, 16) => raw
            .chunks_exact(2 * ch as usize)
            .map(|fr| {
                let sum: f32 = (0..ch as usize)
                    .map(|c| i16::from_le_bytes([fr[c * 2], fr[c * 2 + 1]]) as f32 / 32768.0)
                    .sum();
                sum / ch as f32
            })
            .collect(),
        (3, 32) => raw
            .chunks_exact(4 * ch as usize)
            .map(|fr| {
                let sum: f32 = (0..ch as usize)
                    .map(|c| f32::from_le_bytes(fr[c * 4..c * 4 + 4].try_into().unwrap_or([0; 4])))
                    .sum();
                sum / ch as f32
            })
            .collect(),
        _ => return None,
    };
    if mono.len() < 64 {
        return None;
    }
    let out_len = ((mono.len() as u64 * RATE as u64) / sr as u64).max(1) as usize;
    let mut out = Vec::with_capacity(out_len);
    for k in 0..out_len {
        let pos = k as f32 * (sr as f32 / SR);
        let idx = (pos as usize).min(mono.len() - 1);
        let next = (idx + 1).min(mono.len() - 1);
        let f = pos - idx as f32;
        out.push((mono[idx] * (1.0 - f) + mono[next] * f).clamp(-1.0, 1.0));
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bank_is_complete_clean_and_seamless() {
        let b = Bank::build();
        assert_eq!(b.sfx.len(), Sfx::COUNT);
        assert_eq!(b.loops.len(), Loop::COUNT);
        for (i, v) in b.sfx.iter().chain(&b.loops).enumerate() {
            assert!(v.iter().all(|x| x.is_finite() && x.abs() <= 1.0), "sound {i} clips");
            let rms = (v.iter().map(|x| x * x).sum::<f32>() / v.len() as f32).sqrt();
            assert!(rms > 0.01, "sound {i} is silent ({rms})");
        }
        for (i, v) in b.loops.iter().enumerate() {
            let step = v.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
            assert!((v[0] - v[v.len() - 1]).abs() <= step, "loop {i} clicks");
        }
    }
}
