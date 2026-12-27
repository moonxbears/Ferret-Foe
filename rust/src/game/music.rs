//! Dynamic 6-stem adaptive music mixer and procedural seamless loop synthesizer.
//!
//! Pure-Rust stem weighting, smoothing, and 16-bit mono `22_050 Hz` PCM synthesis are Godot-free
//! and tested directly under `cargo test`. [`MusicController`] is a thin GDExtension wrapper that
//! mounts six phase-locked looping `AudioStreamPlayer` voices onto the `"Music"` bus (guarded for
//! dummy-audio `--headless` runs) and updates gains without per-frame heap allocations.

use crate::game::audio::{SAMPLE_RATE, pcm_to_wav, resolve_audio_bus};
use crate::game::story::BiomeMood;
use godot::classes::audio_stream_wav::LoopMode;
use godot::classes::{AudioStreamPlayer, AudioStreamWav, Node};
use godot::prelude::*;
use std::f32::consts::TAU;

/// Canonical Godot audio bus name for adaptive music stems.
pub const MUSIC_BUS_NAME: &str = "Music";
/// Duration of every synchronized music stem loop in seconds (`4` bars at `120 BPM`).
pub const STEM_LOOP_DURATION_SECS: f32 = 8.0;
/// Number of samples per synchronized stem loop at [`SAMPLE_RATE`].
pub const STEM_LOOP_SAMPLE_COUNT: usize = (STEM_LOOP_DURATION_SECS as usize) * (SAMPLE_RATE as usize);

const STEM_SMOOTH_RATE_HZ: f32 = 3.2;
const STEM_SNAP_EPSILON: f32 = 0.0005;
const STEM_APPLY_EPSILON: f32 = 0.002;
const MUTE_VOLUME_DB: f32 = -60.0;
const MUSIC_BASE_GAIN_DB: f32 = -7.5;
const PA_DUCK_ELEVATOR_MULT: f32 = 0.30;
const PA_DUCK_ENSEMBLE_MULT: f32 = 0.35;
const MENU_DUCK_GAIN_MULT: f32 = 0.55;
const PCM_CLAMP_LIMIT: f32 = 0.92;
const BAR_DURATION_SECS: f32 = 2.0;
const BEAT_DURATION_SECS: f32 = 0.5;
const PRNG_SEED_BASE: u32 = 0x517C_C1B7;
const PRNG_STEM_MIX: u32 = 0x9E37_79B9;
const PRNG_LCG_MUL: u32 = 1_664_525;
const PRNG_LCG_INC: u32 = 1_013_904_223;

/// Six synchronized musical stems layered dynamically from biome Order/Madness/Celebration state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(usize)]
pub enum MusicStemKind {
    ElevatorBase = 0,
    GuitarBounce = 1,
    BassClaps = 2,
    TubaGroove = 3,
    KazooLead = 4,
    CrowdCheer = 5,
}

impl MusicStemKind {
    pub const COUNT: usize = 6;

    /// Canonical ordered list matching every `MusicStemKind` discriminant (`0..COUNT`).
    pub const ALL: [Self; Self::COUNT] = [
        Self::ElevatorBase,
        Self::GuitarBounce,
        Self::BassClaps,
        Self::TubaGroove,
        Self::KazooLead,
        Self::CrowdCheer,
    ];

    pub const fn index(self) -> usize {
        self as usize
    }

    pub const fn node_name(self) -> &'static str {
        match self {
            Self::ElevatorBase => "MusicStem0_ElevatorBase",
            Self::GuitarBounce => "MusicStem1_GuitarBounce",
            Self::BassClaps => "MusicStem2_BassClaps",
            Self::TubaGroove => "MusicStem3_TubaGroove",
            Self::KazooLead => "MusicStem4_KazooLead",
            Self::CrowdCheer => "MusicStem5_CrowdCheer",
        }
    }
}

/// Pure-Rust deterministic mapping from episode moods, celebration, and PA ducking to stem gains.
/// Every returned weight is guaranteed finite and clamped within `[0.0, 1.0]`.
pub fn compute_stem_weights(
    moods: &[BiomeMood; 4],
    in_celebration: bool,
    pa_ducking: bool,
) -> [f32; MusicStemKind::COUNT] {
    let ep_score = |idx: usize| -> f32 {
        match moods[idx] {
            BiomeMood::Order => 0.0,
            BiomeMood::Madness | BiomeMood::Celebration => 1.0,
        }
    };
    let e0 = ep_score(0);
    let e1 = ep_score(1);
    let e2 = ep_score(2);
    let e3 = ep_score(3);
    let madness_frac = (e0 + e1 + e2 + e3) * 0.25;
    let effective_celebration = in_celebration || moods.iter().all(|&m| m == BiomeMood::Celebration);

    let mut weights = if effective_celebration {
        [0.16, 0.90, 0.92, 0.88, 0.94, 0.85]
    } else {
        let elevator = 0.85 - 0.50 * madness_frac;
        let guitar = 0.55 * madness_frac + 0.20 * e0 + 0.15 * e2;
        let bass_claps = 0.50 * madness_frac + 0.25 * e1 + 0.15 * e3;
        let tuba = 0.42 * madness_frac + 0.22 * e0 + 0.24 * e3;
        let kazoo = 0.34 * madness_frac + 0.24 * e2 + 0.26 * e3;
        let cheer = if madness_frac >= 1.0 { 0.18 } else { 0.0 };
        [elevator, guitar, bass_claps, tuba, kazoo, cheer]
    };

    if pa_ducking {
        weights[MusicStemKind::ElevatorBase.index()] *= PA_DUCK_ELEVATOR_MULT;
        for w in &mut weights[1..] {
            *w *= PA_DUCK_ENSEMBLE_MULT;
        }
    }

    for w in &mut weights {
        *w = if w.is_finite() {
            w.clamp(0.0, 1.0)
        } else {
            0.0
        };
    }
    weights
}

/// Scales stem target weights softly while the Escape Menu or Main Menu is open.
pub fn apply_menu_duck(
    mut weights: [f32; MusicStemKind::COUNT],
    menu_ducked: bool,
) -> [f32; MusicStemKind::COUNT] {
    if menu_ducked {
        for w in &mut weights {
            *w = (*w * MENU_DUCK_GAIN_MULT).clamp(0.0, 1.0);
        }
    }
    weights
}

/// Exponentially smooths `current` toward `target` using frame delta `dt_secs` (clamped `[0.0, 1.0]`).
pub fn step_stem_weights(
    current: &mut [f32; MusicStemKind::COUNT],
    target: &[f32; MusicStemKind::COUNT],
    dt_secs: f32,
) {
    if !dt_secs.is_finite() || dt_secs <= 0.0 {
        return;
    }
    let alpha = (1.0 - (-dt_secs * STEM_SMOOTH_RATE_HZ).exp()).clamp(0.0, 1.0);
    for (cur, &tgt) in current.iter_mut().zip(target.iter()) {
        let safe_tgt = if tgt.is_finite() {
            tgt.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let safe_cur = if cur.is_finite() {
            cur.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let next = safe_cur + (safe_tgt - safe_cur) * alpha;
        *cur = if (safe_tgt - next).abs() < STEM_SNAP_EPSILON {
            safe_tgt
        } else {
            next.clamp(0.0, 1.0)
        };
    }
}

/// Converts a normalized stem weight (`[0.0, 1.0]`) to Godot gain in decibels (`[-60.0, 0.0]`).
pub fn weight_to_db(weight: f32) -> f32 {
    if !weight.is_finite() || weight <= 0.001 {
        return MUTE_VOLUME_DB;
    }
    let db = 20.0 * weight.clamp(0.001, 1.0).log10() + MUSIC_BASE_GAIN_DB;
    db.clamp(MUTE_VOLUME_DB, 0.0)
}

/// Quantizes `freq_hz` to an exact integer number of cycles across `STEM_LOOP_DURATION_SECS`
/// so looping waveforms wrap with zero phase discontinuity.
#[inline]
fn loop_freq_hz(freq_hz: f32) -> f32 {
    let cycles = (freq_hz * STEM_LOOP_DURATION_SECS).round().max(1.0);
    cycles / STEM_LOOP_DURATION_SECS
}

/// Smooth window tapering the first and last `fade_secs` of the loop for guaranteed click-free wrap.
#[inline]
fn loop_edge_window(t_secs: f32, fade_secs: f32) -> f32 {
    let dist_edge = t_secs.min(STEM_LOOP_DURATION_SECS - t_secs).max(0.0);
    if dist_edge >= fade_secs {
        1.0
    } else {
        let u = (dist_edge / fade_secs).clamp(0.0, 1.0);
        0.5 - 0.5 * (u * std::f32::consts::PI).cos()
    }
}

/// Generates seamless 16-bit mono PCM (`22_050 Hz`, `8.0 s`) for one music stem.
pub fn synthesize_stem_pcm(kind: MusicStemKind) -> Vec<i16> {
    let sr = SAMPLE_RATE as f32;
    let total = STEM_LOOP_SAMPLE_COUNT;
    let mut seed: u32 = PRNG_SEED_BASE ^ (kind as u32).wrapping_mul(PRNG_STEM_MIX);
    let mut next_noise = || -> f32 {
        seed = seed.wrapping_mul(PRNG_LCG_MUL).wrapping_add(PRNG_LCG_INC);
        ((seed >> 16) as f32 / 32_768.0) - 1.0
    };

    let mut pcm = Vec::with_capacity(total);
    let mut lp_a = 0.0_f32;
    let mut lp_b = 0.0_f32;

    for i in 0..total {
        let t = i as f32 / sr;
        let noise = next_noise();
        let raw = match kind {
            MusicStemKind::ElevatorBase => sample_elevator_base(t),
            MusicStemKind::GuitarBounce => sample_guitar_bounce(t),
            MusicStemKind::BassClaps => sample_bass_claps(t, noise, &mut lp_a),
            MusicStemKind::TubaGroove => sample_tuba_groove(t),
            MusicStemKind::KazooLead => sample_kazoo_lead(t),
            MusicStemKind::CrowdCheer => sample_crowd_cheer(t, noise, &mut lp_a, &mut lp_b),
        };
        let windowed = (raw * loop_edge_window(t, 0.02)).clamp(-PCM_CLAMP_LIMIT, PCM_CLAMP_LIMIT);
        pcm.push((windowed * i16::MAX as f32) as i16);
    }
    pcm
}

// Four-bar C -> Am -> F -> G chord roots and triad frequencies (integer-loop-friendly).
const CHORD_TRIADS_HZ: [[f32; 3]; 4] = [
    [261.63, 329.63, 392.00], // C major
    [220.00, 261.63, 329.63], // A minor
    [174.61, 220.00, 261.63], // F major
    [196.00, 246.94, 293.66], // G major
];

fn sample_elevator_base(t: f32) -> f32 {
    let bar = ((t / BAR_DURATION_SECS).floor() as usize).min(3);
    let u = t - bar as f32 * BAR_DURATION_SECS;
    let env = (u / 0.08).min(1.0) * ((BAR_DURATION_SECS - u) / 0.14).clamp(0.0, 1.0);
    let trem = 0.86 + 0.14 * (t * loop_freq_hz(3.0) * TAU).sin();
    let triad = CHORD_TRIADS_HZ[bar];
    let mut chord = 0.0_f32;
    for &freq in &triad {
        let f = loop_freq_hz(freq);
        chord += (t * f * TAU).sin() * 0.68 + (t * f * 2.0 * TAU).sin() * 0.16;
    }
    chord * env * trem * 0.24
}

fn sample_guitar_bounce(t: f32) -> f32 {
    let bar = ((t / BAR_DURATION_SECS).floor() as usize).min(3);
    let beat_in_bar = t - bar as f32 * BAR_DURATION_SECS;
    let half_idx = (beat_in_bar / BEAT_DURATION_SECS).floor() as usize;
    let beat_u = beat_in_bar - half_idx as f32 * BEAT_DURATION_SECS;
    // Bouncy off-beat strum on the "and" of each beat (+0.25 s).
    let strum_u = beat_u - 0.25;
    if strum_u < 0.0 {
        return 0.0;
    }
    let triad = CHORD_TRIADS_HZ[bar];
    let mut sum = 0.0_f32;
    for (string_idx, &freq) in triad.iter().enumerate() {
        let delay = string_idx as f32 * 0.011;
        let su = strum_u - delay;
        if su < 0.0 {
            continue;
        }
        let f = loop_freq_hz(freq * 2.0);
        let env = (su / 0.004).min(1.0) * (-su * 16.0).exp();
        let tone = (su * f * TAU).sin() * 0.56
            + (su * f * 2.0 * TAU).sin() * 0.28
            + (su * f * 3.0 * TAU).sin() * 0.14;
        sum += tone * env;
    }
    sum * 0.26
}

fn sample_bass_claps(t: f32, noise: f32, lp: &mut f32) -> f32 {
    let bar = ((t / BAR_DURATION_SECS).floor() as usize).min(3);
    let u_bar = t - bar as f32 * BAR_DURATION_SECS;
    let beat_idx = ((u_bar / BEAT_DURATION_SECS).floor() as usize).min(3);
    let u = u_bar - beat_idx as f32 * BEAT_DURATION_SECS;

    const BASS_ROOT_HZ: [[f32; 4]; 4] = [
        [130.81, 130.81, 164.81, 196.00], // C3 walk
        [110.00, 110.00, 130.81, 164.81], // Am walk
        [87.31, 87.31, 110.00, 130.81],   // F walk
        [98.00, 98.00, 123.47, 146.83],   // G walk
    ];
    let f = loop_freq_hz(BASS_ROOT_HZ[bar][beat_idx]);
    let bass_env = (u / 0.012).min(1.0) * (-u * 6.5).exp();
    let bass = ((t * f * TAU).sin() * 0.80 + (t * f * 2.0 * TAU).sin() * 0.22) * bass_env * 0.44;

    // Crisp cartoon handclap on beats 2 & 4 (`beat_idx == 1 || 3`).
    *lp += (noise - *lp) * 0.30;
    let clap = if beat_idx == 1 || beat_idx == 3 {
        let burst = if u < 0.010 {
            1.0
        } else if u < 0.022 {
            0.78
        } else {
            (-u * 26.0).exp()
        };
        let hp = noise - *lp * 0.52;
        hp * burst * 0.36
    } else {
        0.0
    };
    bass + clap
}

fn sample_tuba_groove(t: f32) -> f32 {
    let bar = ((t / BAR_DURATION_SECS).floor() as usize).min(3);
    let u_bar = t - bar as f32 * BAR_DURATION_SECS;
    let beat_idx = ((u_bar / BEAT_DURATION_SECS).floor() as usize).min(3);
    let u = u_bar - beat_idx as f32 * BEAT_DURATION_SECS;
    if beat_idx != 0 && beat_idx != 2 {
        return 0.0;
    }

    const TUBA_HZ: [[f32; 2]; 4] = [
        [65.41, 98.00], // C2 - G2
        [55.00, 82.41], // A1 - E2
        [87.31, 65.41], // F2 - C2
        [98.00, 73.42], // G2 - D2
    ];
    let target_hz = loop_freq_hz(TUBA_HZ[bar][beat_idx / 2]);
    let env = (u / 0.024).min(1.0) * (-u * 5.2).exp() * ((0.44 - u) / 0.08).clamp(0.0, 1.0);
    let ph = u * target_hz * TAU;
    let brass = ph.sin() + 0.65 * (ph * 2.0).sin() + 0.36 * (ph * 3.0).sin() + 0.18 * (ph * 4.0).sin();
    (brass * 0.55).tanh() * env * 0.52
}

fn sample_kazoo_lead(t: f32) -> f32 {
    const MELODY_HZ: [f32; 16] = [
        523.25, 659.25, 783.99, 659.25, // Bar 1: C major bounce
        523.25, 440.00, 523.25, 0.0,    // Bar 2: Am hop
        698.46, 587.33, 523.25, 440.00, // Bar 3: F tumble
        392.00, 493.88, 587.33, 523.25, // Bar 4: G -> C turn
    ];
    let step = ((t / BEAT_DURATION_SECS).floor() as usize).min(15);
    let base_hz = MELODY_HZ[step];
    if base_hz <= 0.0 {
        return 0.0;
    }
    let u = t - step as f32 * BEAT_DURATION_SECS;
    let env = (u / 0.02).min(1.0) * ((0.44 - u) / 0.07).clamp(0.0, 1.0);
    let buzz = 1.0 + 0.012 * (t * 28.0 * TAU).sin();
    let f = loop_freq_hz(base_hz) * buzz;
    let ph = u * f * TAU;
    let nasal = 0.58 * ph.sin()
        + 0.42 * (ph * 2.0).sin()
        + 0.34 * (ph * 3.0).sin()
        + 0.22 * (ph * 4.0).sin();
    (nasal * 0.72).tanh() * env * 0.24
}

fn sample_crowd_cheer(t: f32, noise: f32, lp_fast: &mut f32, lp_slow: &mut f32) -> f32 {
    *lp_fast += (noise - *lp_fast) * 0.24;
    *lp_slow += (noise - *lp_slow) * 0.04;
    let crowd_band = *lp_fast - *lp_slow * 0.72;
    let swell = 0.62
        + 0.24 * (t * loop_freq_hz(0.5) * TAU).sin()
        + 0.14 * (t * loop_freq_hz(1.25) * TAU).sin();
    let whoop_a = (t * loop_freq_hz(660.0) * TAU + 2.2 * (t * loop_freq_hz(0.5) * TAU).sin()).sin() * 0.06;
    let whoop_b = (t * loop_freq_hz(523.25) * TAU).sin() * 0.05;
    (crowd_band * 1.15 + whoop_a + whoop_b) * swell * 0.38
}

/// Computes Godot 4's inclusive `AudioStreamWav::loop_end` sample frame index.
///
/// Godot's `AudioStreamPlaybackWAV::_mix_internal` treats `loop_end` as an inclusive
/// `end_limit` (`aux = (end_limit - offset) / increment + 1`, matching `len - 1` for
/// non-looping streams). Passing `sample_count` reads one frame past the PCM buffer on
/// every loop wraparound, causing `SIGSEGV` (`SEGV_ACCERR`) under guard-paged allocators
/// such as Android Scudo.
pub fn wav_inclusive_loop_end(sample_count: usize) -> i32 {
    sample_count.saturating_sub(1).min(i32::MAX as usize) as i32
}

fn pcm_to_looping_wav(pcm: &[i16]) -> Gd<AudioStreamWav> {
    let mut wav = pcm_to_wav(pcm);
    if pcm.len() >= 2 {
        wav.set_loop_mode(LoopMode::FORWARD);
        wav.set_loop_begin(0);
        wav.set_loop_end(wav_inclusive_loop_end(pcm.len()));
    }
    wav
}

/// Thin Godot bridge mounting six synchronized music stem players on the `"Music"` bus.
pub struct MusicController {
    players: Vec<Gd<AudioStreamPlayer>>,
    current_weights: [f32; MusicStemKind::COUNT],
    applied_weights: [f32; MusicStemKind::COUNT],
    menu_ducked: bool,
}

impl MusicController {
    /// Synthesizes all 6 seamless loop stems and starts them phase-locked on `"Music"` (guarded).
    pub fn new(parent: &mut Gd<Node>) -> Self {
        let bus_name = resolve_audio_bus(MUSIC_BUS_NAME);
        let initial_weights = compute_stem_weights(&[BiomeMood::Order; 4], false, false);
        let mut players = Vec::with_capacity(MusicStemKind::COUNT);

        for kind in MusicStemKind::ALL {
            let pcm = synthesize_stem_pcm(kind);
            let stream = pcm_to_looping_wav(&pcm);
            let mut p = AudioStreamPlayer::new_alloc();
            p.set_name(kind.node_name());
            if let Some(bus) = bus_name {
                p.set_bus(bus);
            }
            p.set_stream(&stream);
            p.set_volume_db(weight_to_db(initial_weights[kind.index()]));
            parent.add_child(&p);
            p.play();
            players.push(p);
        }

        Self {
            players,
            current_weights: initial_weights,
            applied_weights: initial_weights,
            menu_ducked: false,
        }
    }

    /// Enables or disables soft pause/menu music ducking without stopping synchronized loops.
    pub fn set_menu_ducked(&mut self, ducked: bool) {
        self.menu_ducked = ducked;
    }

    /// Smoothly updates all 6 stem gains based on episode moods, celebration, and PA/menu ducking.
    pub fn update(
        &mut self,
        dt_secs: f32,
        moods: &[BiomeMood; 4],
        in_celebration: bool,
        pa_ducking: bool,
    ) {
        let target = apply_menu_duck(
            compute_stem_weights(moods, in_celebration, pa_ducking),
            self.menu_ducked,
        );
        step_stem_weights(&mut self.current_weights, &target, dt_secs);

        for (idx, player) in self.players.iter_mut().enumerate() {
            if !player.is_instance_valid() {
                continue;
            }
            let next = self.current_weights[idx];
            if (next - self.applied_weights[idx]).abs() >= STEM_APPLY_EPSILON
                || (next == 0.0 && self.applied_weights[idx] != 0.0)
            {
                self.applied_weights[idx] = next;
                player.set_volume_db(weight_to_db(next));
            }
        }
    }

    /// Returns the current smoothed stem gain weights (`[0.0, 1.0]`).
    pub fn weights(&self) -> [f32; MusicStemKind::COUNT] {
        self.current_weights
    }

    /// Stops, detaches, and queues deletion of all 6 music stem players (`0` orphans).
    pub fn shutdown(&mut self) {
        for mut p in self.players.drain(..) {
            if p.is_instance_valid() {
                p.stop();
                if let Some(mut parent) = p.get_parent() {
                    parent.remove_child(&p);
                }
                p.queue_free();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stem_weights_stay_clamped_deterministic_and_duck_elevator_base() {
        let order = [BiomeMood::Order; 4];
        let w_order = compute_stem_weights(&order, false, false);
        let w_order_repeat = compute_stem_weights(&order, false, false);
        assert_eq!(w_order, w_order_repeat);
        for w in w_order {
            assert!((0.0..=1.0).contains(&w), "weight out of bounds: {w}");
        }
        assert!(w_order[MusicStemKind::ElevatorBase.index()] > 0.7);
        assert_eq!(w_order[MusicStemKind::GuitarBounce.index()], 0.0);
        assert_eq!(w_order[MusicStemKind::CrowdCheer.index()], 0.0);

        let w_menu = apply_menu_duck(w_order, true);
        assert!(
            (w_menu[MusicStemKind::ElevatorBase.index()]
                - w_order[MusicStemKind::ElevatorBase.index()] * MENU_DUCK_GAIN_MULT)
                .abs()
                < 1e-4
        );
        assert_eq!(apply_menu_duck(w_order, false), w_order);

        let w_ducked = compute_stem_weights(&order, false, true);
        assert!(
            w_ducked[MusicStemKind::ElevatorBase.index()]
                < w_order[MusicStemKind::ElevatorBase.index()] * 0.5
        );

        let w_ep1 = compute_stem_weights(
            &[
                BiomeMood::Madness,
                BiomeMood::Order,
                BiomeMood::Order,
                BiomeMood::Order,
            ],
            false,
            false,
        );
        assert!(w_ep1[MusicStemKind::GuitarBounce.index()] > 0.2);
        assert!(w_ep1[MusicStemKind::TubaGroove.index()] > 0.2);

        let w_mad = compute_stem_weights(&[BiomeMood::Madness; 4], false, false);
        assert!(
            w_mad[MusicStemKind::ElevatorBase.index()]
                < w_order[MusicStemKind::ElevatorBase.index()]
        );
        assert!(w_mad[MusicStemKind::KazooLead.index()] > 0.7);
        assert!(w_mad[MusicStemKind::BassClaps.index()] > 0.7);

        let w_celeb = compute_stem_weights(&[BiomeMood::Celebration; 4], true, false);
        assert!(
            w_celeb[MusicStemKind::ElevatorBase.index()]
                < w_mad[MusicStemKind::ElevatorBase.index()]
        );
        assert!(w_celeb[MusicStemKind::CrowdCheer.index()] > 0.75);
        for w in w_celeb {
            assert!((0.0..=1.0).contains(&w), "celebration weight out of bounds: {w}");
        }
    }

    #[test]
    fn stem_weight_smoothing_converges_cleanly_and_ignores_invalid_dt() {
        let mut cur = compute_stem_weights(&[BiomeMood::Order; 4], false, false);
        let tgt = compute_stem_weights(&[BiomeMood::Celebration; 4], true, false);
        let before = cur;

        step_stem_weights(&mut cur, &tgt, 0.0);
        assert_eq!(cur, before);
        step_stem_weights(&mut cur, &tgt, f32::NAN);
        assert_eq!(cur, before);
        step_stem_weights(&mut cur, &tgt, -0.5);
        assert_eq!(cur, before);

        for _ in 0..240 {
            step_stem_weights(&mut cur, &tgt, 1.0 / 60.0);
            for w in cur {
                assert!((0.0..=1.0).contains(&w));
            }
        }
        for i in 0..MusicStemKind::COUNT {
            assert!(
                (cur[i] - tgt[i]).abs() < 0.002,
                "stem {i} failed to converge: {} vs {}",
                cur[i],
                tgt[i]
            );
        }
    }

    #[test]
    fn stem_pcm_synthesizers_produce_clean_seamless_non_silent_loops() {
        assert_eq!(MusicStemKind::ALL.len(), MusicStemKind::COUNT);
        for (idx, kind) in MusicStemKind::ALL.into_iter().enumerate() {
            assert_eq!(kind.index(), idx);
            let pcm = synthesize_stem_pcm(kind);
            assert_eq!(pcm.len(), STEM_LOOP_SAMPLE_COUNT);
            let peak = pcm.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0);
            assert!(peak > 1_500, "stem {kind:?} too quiet: peak={peak}");
            let first = pcm[0].abs();
            let last = pcm[pcm.len() - 1].abs();
            assert!(
                first < 64 && last < 64,
                "stem {kind:?} loop edge not smoothed: first={first}, last={last}"
            );
        }
    }

    #[test]
    fn wav_inclusive_loop_end_stays_strictly_within_pcm_bounds() {
        assert_eq!(wav_inclusive_loop_end(0), 0);
        assert_eq!(wav_inclusive_loop_end(1), 0);
        assert_eq!(wav_inclusive_loop_end(2), 1);
        let stem_end = wav_inclusive_loop_end(STEM_LOOP_SAMPLE_COUNT);
        assert_eq!(stem_end, (STEM_LOOP_SAMPLE_COUNT - 1) as i32);
        assert!((stem_end as usize) < STEM_LOOP_SAMPLE_COUNT);
    }
}
