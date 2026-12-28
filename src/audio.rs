//! Minimal mixer: one-shot voices plus always-running loops whose gain is smoothed.

use crate::synth::{Bank, Loop, RATE, Sfx};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::{Arc, Mutex};

const MAX_VOICES: usize = 32;

struct Voice {
    sound: usize,
    pos: f32,
    rate: f32,
    gain: [f32; 2],
}

/// Sounds are stored as 16-bit samples, like in a WAV file: half the memory.
struct Mixer {
    sfx: Vec<Vec<i16>>,
    loops: Vec<Vec<i16>>,
    voices: Vec<Voice>,
    loop_pos: [f32; Loop::COUNT],
    loop_gain: [[f32; 2]; Loop::COUNT],
    loop_goal: [[f32; 2]; Loop::COUNT],
    jitter_seed: u32,
}

fn gains((vol, pan): (f32, f32)) -> [f32; 2] {
    let a = (pan.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
    [vol * a.cos(), vol * a.sin()]
}
fn pack(sounds: Vec<Vec<f32>>) -> Vec<Vec<i16>> {
    sounds.into_iter().map(|s| s.into_iter().map(|v| (v.clamp(-1.0, 1.0) * 32767.0) as i16).collect()).collect()
}
fn at(buf: &[i16], pos: f32, wrap: bool) -> f32 {
    let i = pos as usize;
    let next = if i + 1 < buf.len() { buf[i + 1] } else if wrap { buf[0] } else { 0 };
    let (a, b) = (buf[i] as f32, next as f32);
    (a + (b - a) * pos.fract()) / 32767.0
}

impl Mixer {
    fn empty() -> Self {
        Self {
            sfx: Vec::new(),
            loops: Vec::new(),
            voices: Vec::with_capacity(MAX_VOICES),
            loop_pos: [0.0; Loop::COUNT],
            loop_gain: [[0.0; 2]; Loop::COUNT],
            loop_goal: [[0.0; 2]; Loop::COUNT],
            jitter_seed: 0x1234_5678,
        }
    }
    fn load_packed(&mut self, sfx: Vec<Vec<i16>>, loops: Vec<Vec<i16>>) {
        self.sfx = sfx;
        self.loops = loops;
    }
    fn next_rate(&mut self, id: usize) -> f32 {
        // Keep musical fanfares & spoken cues exact; add subtle ±3.5% pitch variation to impacts/weapons
        let musical = id == Sfx::Strike.index()
            || id == Sfx::Spare.index()
            || id == Sfx::PackAPunch.index()
            || id == Sfx::HolyChoir.index()
            || id == Sfx::ErrorChime.index()
            || id == Sfx::KeyUnlock.index();
        if musical {
            return 1.0;
        }
        self.jitter_seed = self.jitter_seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let u = ((self.jitter_seed >> 8) as f32) / ((1u32 << 24) as f32);
        0.965 + u * 0.07
    }
    #[cfg(test)]
    fn new(bank: Bank) -> Self {
        let mut m = Self::empty();
        m.load_packed(pack(bank.sfx), pack(bank.loops));
        m
    }
    fn frame(&mut self, step: f32) -> [f32; 2] {
        if self.sfx.is_empty() || self.loops.is_empty() {
            return [0.0; 2];
        }
        let mut out = [0.0; 2];
        for v in &mut self.voices {
            let s = at(&self.sfx[v.sound], v.pos, false);
            out[0] += s * v.gain[0];
            out[1] += s * v.gain[1];
            v.pos += step * v.rate;
        }
        let sfx = &self.sfx;
        self.voices.retain(|v| (v.pos as usize) < sfx[v.sound].len());
        let k = (0.003 * step).min(1.0);
        for i in 0..Loop::COUNT {
            let (g, t) = (&mut self.loop_gain[i], self.loop_goal[i]);
            // about 8 ms to follow the trigger, independent of output sample rate
            g[0] += (t[0] - g[0]) * k;
            g[1] += (t[1] - g[1]) * k;
            let buf = &self.loops[i];
            if g[0] + g[1] > 1e-4 {
                let s = at(buf, self.loop_pos[i], true);
                out[0] += s * g[0];
                out[1] += s * g[1];
                self.loop_pos[i] += step;
                if self.loop_pos[i] as usize >= buf.len() {
                    self.loop_pos[i] -= buf.len() as f32;
                }
            } else {
                self.loop_pos[i] = 0.0; // a burst always starts on its first shot
            }
        }
        out.map(|x| (x * 0.8).tanh())
    }
}

pub struct Audio {
    mixer: Arc<Mutex<Mixer>>,
    _stream: cpal::Stream,
    has_strike_wav: bool,
    has_spare_wav: bool,
}

impl Audio {
    /// The game stays playable, silently, when this fails.
    pub fn new() -> Result<Self, String> {
        let dev = cpal::default_host().default_output_device().ok_or("no audio output device")?;
        let cfg = dev.default_output_config().map_err(|e| e.to_string())?;
        if cfg.sample_format() != cpal::SampleFormat::F32 {
            return Err(format!("unsupported sample format {:?}", cfg.sample_format()));
        }
        let (channels, step) = (cfg.channels() as usize, RATE as f32 / cfg.sample_rate().0 as f32);
        let has_strike_wav = std::path::Path::new("sounds/bowling-strike.wav").exists();
        let has_spare_wav = std::path::Path::new("sounds/bowling-spare.wav").exists();
        // Synthesize and pack the 85 SFX + 20 loops OFF the mutex lock so the audio thread never stalls!
        let mixer = Arc::new(Mutex::new(Mixer::empty()));
        let bg_mixer = mixer.clone();
        std::thread::spawn(move || {
            let bank = Bank::build();
            let sfx = pack(bank.sfx);
            let loops = pack(bank.loops);
            bg_mixer.lock().unwrap().load_packed(sfx, loops);
        });
        let m = mixer.clone();
        let stream = dev
            .build_output_stream(
                &cfg.into(),
                move |data: &mut [f32], _: &_| {
                    let mut m = m.lock().unwrap();
                    for out in data.chunks_mut(channels) {
                        let s = m.frame(step);
                        if channels == 1 {
                            out[0] = (s[0] + s[1]) * 0.5;
                        } else {
                            out.fill(0.0);
                            out[..2].copy_from_slice(&s);
                        }
                    }
                },
                |e| eprintln!("audio: {e}"),
                None,
            )
            .map_err(|e| e.to_string())?;
        stream.play().map_err(|e| e.to_string())?;
        Ok(Self { mixer, _stream: stream, has_strike_wav, has_spare_wav })
    }

    pub fn update(&self, sfx: &[(Sfx, f32, f32)], loops: &[(f32, f32); Loop::COUNT]) {
        let mut m = self.mixer.lock().unwrap();
        if m.sfx.is_empty() {
            m.loop_goal = loops.map(gains);
            return;
        }
        // Coalesce identical SFX triggered on the same frame to avoid phase-stacking clipping
        let mut batch: Vec<(usize, f32, f32)> = Vec::with_capacity(sfx.len());
        for &(s, vol, pan) in sfx {
            let id = s.index();
            if let Some(prev) = batch.iter_mut().find(|b| b.0 == id) {
                if vol > prev.1 {
                    prev.1 = vol;
                    prev.2 = pan;
                }
            } else {
                batch.push((id, vol, pan));
            }
        }
        for (id, vol, pan) in batch {
            if m.voices.len() == MAX_VOICES {
                // Steal the voice closest to finishing instead of index 0
                let victim = m
                    .voices
                    .iter()
                    .enumerate()
                    .max_by(|(_, a), (_, b)| {
                        let pa = a.pos / m.sfx[a.sound].len().max(1) as f32;
                        let pb = b.pos / m.sfx[b.sound].len().max(1) as f32;
                        pa.total_cmp(&pb)
                    })
                    .map(|(i, _)| i)
                    .unwrap_or(0);
                m.voices.swap_remove(victim);
            }
            let rate = m.next_rate(id);
            m.voices.push(Voice { sound: id, pos: 0.0, rate, gain: gains((vol, pan)) });
            // Spoken sports-announcer callout ("Nice Strike!" / "Nice Spare!") via Windows built-in SAPI TTS (non-blocking)
            if id == Sfx::Strike.index() && !self.has_strike_wav {
                speak_async("Nice strike!");
            } else if id == Sfx::Spare.index() && !self.has_spare_wav {
                speak_async("Nice spare!");
            }
        }
        m.loop_goal = loops.map(gains);
    }
}

#[cfg(windows)]
fn speak_async(phrase: &'static str) {
    use std::os::windows::process::CommandExt;
    std::thread::spawn(move || {
        let cmd = format!(
            "Add-Type -AssemblyName System.Speech; $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; $s.Rate = 2; $s.Volume = 100; $s.Speak('{phrase}')"
        );
        let _ = std::process::Command::new("powershell")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &cmd])
            .creation_flags(0x0800_0000)
            .output();
    });
}

#[cfg(not(windows))]
fn speak_async(_phrase: &'static str) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voices_end_and_loops_fade_out() {
        let mut m = Mixer::new(Bank::build());
        m.voices.push(Voice { sound: 0, pos: 0.0, rate: 1.0, gain: [1.0, 1.0] });
        m.loop_goal[1] = [0.7, 0.7];
        let peak = (0..RATE).map(|_| m.frame(1.0)[0].abs()).fold(0.0, f32::max);
        assert!(peak > 0.2 && peak <= 1.0);
        m.loop_goal[1] = [0.0; 2];
        for _ in 0..RATE * 2 {
            m.frame(0.9);
        }
        assert!(m.voices.is_empty());
        assert_eq!(m.frame(1.0), [0.0, 0.0]);
    }
}
