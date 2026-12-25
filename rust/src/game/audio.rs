//! Procedural 16-bit mono PCM synthesizer and pooled Godot audio bank for cartoon chaos SFX.

use godot::builtin::PackedByteArray;
use godot::classes::audio_stream_wav::Format as WavFormat;
use godot::classes::{AudioStreamPlayer, AudioStreamWav, Node};
use godot::prelude::*;

pub const SAMPLE_RATE: u32 = 22_050;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum SfxKind {
    Dook = 0,
    Jump = 1,
    LadleClang = 2,
    WoodCrash = 3,
    GlassShatter = 4,
    Splash = 5,
    CannonBoom = 6,
    NpcYelp = 7,
    ChickenCluck = 8,
    HoardChime = 9,
    LandmarkFanfare = 10,
    TrainHorn = 11,
}

impl SfxKind {
    pub const COUNT: usize = 12;
}

/// Pure-Rust 16-bit signed mono PCM synthesis for all 12 cartoon sound effects.
pub fn synthesize_pcm(kind: SfxKind) -> Vec<i16> {
    let sr = SAMPLE_RATE as f32;
    let mut seed: u32 = 0x9E37_79B9 ^ (kind as u32).wrapping_mul(0x85EB_CA6B);
    let mut next_noise = || -> f32 {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        ((seed >> 16) as f32 / 32768.0) - 1.0
    };

    let (duration, sample_fn): (f32, Box<dyn FnMut(f32, f32) -> f32>) = match kind {
        SfxKind::Dook => {
            // Double cheerful ferret "dook-dook!" chirpy chirp
            (
                0.28,
                Box::new(|t: f32, _| {
                    let pulse = |p_start: f32| {
                        let u = t - p_start;
                        if u < 0.0 || u > 0.11 {
                            return 0.0;
                        }
                        let env = (u / 0.015).min(1.0) * (1.0 - u / 0.11).powf(1.4);
                        let freq = 620.0 + (u / 0.11) * 440.0 + (u * 80.0).sin() * 55.0;
                        ((u * freq * std::f32::consts::TAU).sin()
                            + 0.4 * (u * freq * 2.0 * std::f32::consts::TAU).sin())
                            * env
                            * 0.65
                    };
                    pulse(0.0) + pulse(0.14)
                }),
            )
        }
        SfxKind::Jump => (
            0.16,
            Box::new(|t: f32, _| {
                let u = t / 0.16;
                let freq = 240.0 + u * 520.0;
                let env = (1.0 - u).powf(1.2) * (t / 0.01).min(1.0);
                (t * freq * std::f32::consts::TAU).sin() * env * 0.5
            }),
        ),
        SfxKind::LadleClang => (
            0.42,
            Box::new(|t: f32, _| {
                let env = (-t * 7.5).exp();
                let a = (t * 880.0 * std::f32::consts::TAU).sin();
                let b = (t * 1412.0 * std::f32::consts::TAU).sin() * 0.7;
                let c = (t * 2180.0 * std::f32::consts::TAU).sin() * 0.45;
                (a + b + c) * env * 0.42
            }),
        ),
        SfxKind::WoodCrash => {
            let mut lp = 0.0_f32;
            (
                0.24,
                Box::new(move |t: f32, n: f32| {
                    let env = (-t * 15.0).exp();
                    lp += (n - lp) * 0.28;
                    let thud = (t * (140.0 - t * 280.0).max(50.0) * std::f32::consts::TAU).sin();
                    (lp * 0.7 + thud * 0.55) * env * 0.85
                }),
            )
        }
        SfxKind::GlassShatter => (
            0.34,
            Box::new(|t: f32, n: f32| {
                let env = (-t * 9.0).exp();
                let ring = (t * 3150.0 * std::f32::consts::TAU).sin() * 0.35
                    + (t * 4720.0 * std::f32::consts::TAU).sin() * 0.28;
                (n * 0.65 + ring) * env * 0.55
            }),
        ),
        SfxKind::Splash => {
            let mut lp = 0.0_f32;
            (
                0.38,
                Box::new(move |t: f32, n: f32| {
                    let env = (t / 0.02).min(1.0) * (-t * 6.5).exp();
                    lp += (n - lp) * (0.14 + 0.16 * (1.0 - t / 0.38).max(0.0));
                    lp * env * 0.9
                }),
            )
        }
        SfxKind::CannonBoom => {
            let mut lp = 0.0_f32;
            (
                0.65,
                Box::new(move |t: f32, n: f32| {
                    let env = (-t * 4.8).exp();
                    lp += (n - lp) * 0.12;
                    let sub = (t * (95.0 - t * 75.0).max(32.0) * std::f32::consts::TAU).sin();
                    (sub * 0.85 + lp * 0.95) * env * 0.88
                }),
            )
        }
        SfxKind::NpcYelp => (
            0.26,
            Box::new(|t: f32, _| {
                let u = t / 0.26;
                let env = (u / 0.08).min(1.0) * (1.0 - u).powf(0.8);
                let freq = 420.0 + (u * 3.14).sin() * 340.0;
                ((t * freq * std::f32::consts::TAU).sin()
                    + 0.35 * (t * freq * 1.98 * std::f32::consts::TAU).sin())
                    * env
                    * 0.45
            }),
        ),
        SfxKind::ChickenCluck => (
            0.24,
            Box::new(|t: f32, _| {
                let p = |s: f32| {
                    let u = t - s;
                    if u < 0.0 || u > 0.06 {
                        return 0.0;
                    }
                    let freq = 920.0 - u * 6200.0;
                    (u * freq.max(320.0) * std::f32::consts::TAU).sin()
                        * (1.0 - u / 0.06)
                        * 0.5
                };
                p(0.0) + p(0.08) + p(0.16)
            }),
        ),
        SfxKind::HoardChime => (
            0.52,
            Box::new(|t: f32, _| {
                let note = |s: f32, f: f32| {
                    let u = t - s;
                    if u < 0.0 {
                        return 0.0;
                    }
                    (u * f * std::f32::consts::TAU).sin() * (-u * 6.5).exp() * 0.35
                };
                note(0.0, 523.25) + note(0.08, 659.25) + note(0.16, 783.99) + note(0.24, 1046.5)
            }),
        ),
        SfxKind::LandmarkFanfare => (
            0.70,
            Box::new(|t: f32, _| {
                let note = |s: f32, f: f32| {
                    let u = t - s;
                    if u < 0.0 {
                        return 0.0;
                    }
                    let env = (u / 0.02).min(1.0) * (-u * 4.2).exp();
                    ((u * f * std::f32::consts::TAU).sin()
                        + 0.25 * (u * f * 2.0 * std::f32::consts::TAU).sin())
                        * env
                        * 0.30
                };
                note(0.0, 392.0) + note(0.11, 523.25) + note(0.22, 659.25) + note(0.34, 783.99)
            }),
        ),
        SfxKind::TrainHorn => (
            0.60,
            Box::new(|t: f32, _| {
                let env = (t / 0.04).min(1.0) * ((0.60 - t) / 0.14).clamp(0.0, 1.0);
                let a = (t * 277.18 * std::f32::consts::TAU).sin();
                let b = (t * 349.23 * std::f32::consts::TAU).sin();
                let c = (t * 415.30 * std::f32::consts::TAU).sin();
                (a + b + c) * 0.22 * env
            }),
        ),
    };

    let mut f = sample_fn;
    let total = (duration * sr) as usize;
    let mut pcm = Vec::with_capacity(total);
    for i in 0..total {
        let t = i as f32 / sr;
        let sample = f(t, next_noise()).clamp(-0.98, 0.98);
        pcm.push((sample * i16::MAX as f32) as i16);
    }
    pcm
}

fn pcm_to_wav(pcm: &[i16]) -> Gd<AudioStreamWav> {
    let mut bytes = Vec::with_capacity(pcm.len() * 2);
    for s in pcm {
        bytes.extend_from_slice(&s.to_le_bytes());
    }
    let mut wav = AudioStreamWav::new_gd();
    wav.set_format(WavFormat::FORMAT_16_BITS);
    wav.set_mix_rate(SAMPLE_RATE as i32);
    wav.set_stereo(false);
    wav.set_data(&PackedByteArray::from(bytes.as_slice()));
    wav
}

pub struct AudioBank {
    streams: [Gd<AudioStreamWav>; SfxKind::COUNT],
    players: Vec<Gd<AudioStreamPlayer>>,
    cursor: usize,
}

impl AudioBank {
    pub fn new(parent: &mut Gd<Node>) -> Self {
        let streams = [
            pcm_to_wav(&synthesize_pcm(SfxKind::Dook)),
            pcm_to_wav(&synthesize_pcm(SfxKind::Jump)),
            pcm_to_wav(&synthesize_pcm(SfxKind::LadleClang)),
            pcm_to_wav(&synthesize_pcm(SfxKind::WoodCrash)),
            pcm_to_wav(&synthesize_pcm(SfxKind::GlassShatter)),
            pcm_to_wav(&synthesize_pcm(SfxKind::Splash)),
            pcm_to_wav(&synthesize_pcm(SfxKind::CannonBoom)),
            pcm_to_wav(&synthesize_pcm(SfxKind::NpcYelp)),
            pcm_to_wav(&synthesize_pcm(SfxKind::ChickenCluck)),
            pcm_to_wav(&synthesize_pcm(SfxKind::HoardChime)),
            pcm_to_wav(&synthesize_pcm(SfxKind::LandmarkFanfare)),
            pcm_to_wav(&synthesize_pcm(SfxKind::TrainHorn)),
        ];

        let mut players = Vec::with_capacity(8);
        for i in 0..8 {
            let mut p = AudioStreamPlayer::new_alloc();
            p.set_name(&format!("SfxPlayer{i}"));
            p.set_volume_db(-5.0);
            parent.add_child(&p);
            players.push(p);
        }

        Self {
            streams,
            players,
            cursor: 0,
        }
    }

    pub fn play(&mut self, kind: SfxKind, pitch_jitter: f32, volume_db: f32) {
        if self.players.is_empty() {
            return;
        }
        let cur = self.cursor;
        self.cursor = (self.cursor + 1) % self.players.len();
        let player = &mut self.players[cur];
        player.set_stream(&self.streams[kind as usize]);
        player.set_pitch_scale((1.0 + pitch_jitter).clamp(0.5, 2.0));
        player.set_volume_db(volume_db);
        player.play();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_12_sfx_synthesize_non_silent_pcm() {
        for idx in 0..SfxKind::COUNT {
            let kind = unsafe { std::mem::transmute::<usize, SfxKind>(idx) };
            let pcm = synthesize_pcm(kind);
            assert!(pcm.len() > 2000, "SFX {kind:?} too short: {}", pcm.len());
            let max_abs = pcm.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0);
            assert!(max_abs > 1000, "SFX {kind:?} nearly silent: {max_abs}");
        }
    }
}
