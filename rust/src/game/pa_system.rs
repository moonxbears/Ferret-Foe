//! 3D PA loudspeaker speaker registry, spatial emitter pool, global fallback,
//! procedural radio-blip chime synthesizer, and subtitle/ducking controller.
//!
//! Pure-Rust speaker lookup, envelope math, and blip synthesis are Godot-free and tested under
//! `cargo test`. [`PaSystem`] is a thin GDExtension wrapper mounting `3` pooled
//! `AudioStreamPlayer3D` emitters plus `1` global 2D `AudioStreamPlayer` fallback on the `"PA"`
//! bus (guarded for dummy-audio `--headless` runs).

use crate::game::audio::{SAMPLE_RATE, pcm_to_wav, resolve_audio_bus};
use crate::game::story::{PaLineId, PaLineSpec, PaToneProfile};
use godot::classes::{AudioStream, AudioStreamPlayer, AudioStreamPlayer3D, AudioStreamWav, Node, ResourceLoader};
use godot::prelude::*;
use std::f32::consts::TAU;
use std::fmt::Write as _;

/// Canonical Godot audio bus name for megaphone PA broadcasts.
pub const PA_BUS_NAME: &str = "PA";
/// Maximum audible distance (meters) for localized 3D PA loudspeaker emitters.
pub const PA_MAX_AUDIBLE_DIST_M: f32 = 110.0;
/// Number of pooled 3D loudspeaker emitters mounted under the host node.
pub const PA_POOL_SIZE: usize = 3;

const PA_UNIT_SIZE_M: f32 = 14.0;
const PA_BASE_VOLUME_DB: f32 = -3.0;
const PA_RANK_ATTEN_DB: f32 = 1.5;
const PA_MIN_DURATION_SECS: f32 = 0.5;
const PA_OPTIONAL_VO_DIR: &str = "res://assets/audio/pa/";
const PCM_CLAMP_LIMIT: f32 = 0.90;
const PRNG_SEED_BASE: u32 = 0x243F_6A88;
const PRNG_LCG_MUL: u32 = 1_664_525;
const PRNG_LCG_INC: u32 = 1_013_904_223;

/// Authored world loudspeaker pole or virtual global broadcast anchor.
#[derive(Debug, Clone, Copy)]
pub struct PaSpeakerSpec {
    pub id: &'static str,
    pub pos_m: [f32; 3],
    pub is_global_only: bool,
}

/// Authored PA speakers anchored near real landmarks across all 4 episode biome pairs,
/// plus one virtual global-only anchor for island-wide story lines (`#15`, `#16`, `#19`, `#20`).
pub const PA_SPEAKERS: [PaSpeakerSpec; 24] = [
    // Ep 1: Frontier & Rural
    PaSpeakerSpec {
        id: "pa_ep1_fire_lookout",
        pos_m: [-1290.0, 14.0, -560.0],
        is_global_only: false,
    },
    PaSpeakerSpec {
        id: "pa_ep1_pine_ridge",
        pos_m: [-880.0, 6.0, -540.0],
        is_global_only: false,
    },
    PaSpeakerSpec {
        id: "pa_ep1_wilderness_lodge",
        pos_m: [-1020.0, 6.0, -240.0],
        is_global_only: false,
    },
    PaSpeakerSpec {
        id: "pa_ep1_red_barn",
        pos_m: [-640.0, 8.5, -5.0],
        is_global_only: false,
    },
    PaSpeakerSpec {
        id: "pa_ep1_apple_orchard",
        pos_m: [-365.0, 5.5, -135.0],
        is_global_only: false,
    },
    PaSpeakerSpec {
        id: "pa_ep1_country_fairground",
        pos_m: [-465.0, 6.0, -465.0],
        is_global_only: false,
    },
    // Ep 2: Suburban & Rurban
    PaSpeakerSpec {
        id: "pa_ep2_amphitheater",
        pos_m: [-185.0, 7.0, -145.0],
        is_global_only: false,
    },
    PaSpeakerSpec {
        id: "pa_ep2_botanical_garden",
        pos_m: [-115.0, 6.0, -620.0],
        is_global_only: false,
    },
    PaSpeakerSpec {
        id: "pa_ep2_water_tower",
        pos_m: [135.0, 14.0, -335.0],
        is_global_only: false,
    },
    PaSpeakerSpec {
        id: "pa_ep2_cul_de_sacs",
        pos_m: [225.0, 6.0, 20.0],
        is_global_only: false,
    },
    PaSpeakerSpec {
        id: "pa_ep2_skate_park",
        pos_m: [240.0, 5.5, 270.0],
        is_global_only: false,
    },
    PaSpeakerSpec {
        id: "pa_ep2_strip_mall",
        pos_m: [225.0, 7.0, 565.0],
        is_global_only: false,
    },
    // Ep 3: Urban & Peri-Urban
    PaSpeakerSpec {
        id: "pa_ep3_food_truck_plaza",
        pos_m: [505.0, 6.0, -120.0],
        is_global_only: false,
    },
    PaSpeakerSpec {
        id: "pa_ep3_planetarium",
        pos_m: [741.4, 9.0, -39.7],
        is_global_only: false,
    },
    PaSpeakerSpec {
        id: "pa_ep3_city_art_museum",
        pos_m: [808.0, 10.0, 332.0],
        is_global_only: false,
    },
    PaSpeakerSpec {
        id: "pa_ep3_fountain_square",
        pos_m: [835.0, 7.0, 285.0],
        is_global_only: false,
    },
    PaSpeakerSpec {
        id: "pa_ep3_clock_tower",
        pos_m: [870.5, 14.0, 448.3],
        is_global_only: false,
    },
    PaSpeakerSpec {
        id: "pa_ep3_arcade_bazaar",
        pos_m: [672.8, 7.5, 460.4],
        is_global_only: false,
    },
    // Ep 4: Megalopolis
    PaSpeakerSpec {
        id: "pa_ep4_coastal_lighthouse",
        pos_m: [1035.0, 22.0, -760.0],
        is_global_only: false,
    },
    PaSpeakerSpec {
        id: "pa_ep4_observation_dome",
        pos_m: [1550.0, 16.0, -675.0],
        is_global_only: false,
    },
    PaSpeakerSpec {
        id: "pa_ep4_metro_skybridge",
        pos_m: [1384.8, 11.0, -244.7],
        is_global_only: false,
    },
    PaSpeakerSpec {
        id: "pa_ep4_historic_fort",
        pos_m: [1735.0, 8.0, -10.0],
        is_global_only: false,
    },
    PaSpeakerSpec {
        id: "pa_ep4_carnival_pier",
        pos_m: [1520.0, 9.0, 285.0],
        is_global_only: false,
    },
    // Virtual global fallback broadcast anchor for island-wide story lines.
    PaSpeakerSpec {
        id: "island_global_pa",
        pos_m: [0.0, 0.0, 0.0],
        is_global_only: true,
    },
];

/// Returns `true` for lines that always play over the global 2D channel (`#15`, `#16`, `#19`, `#20`).
pub const fn is_global_only_line(line_id: PaLineId) -> bool {
    matches!(
        line_id,
        PaLineId::Line15 | PaLineId::Line16 | PaLineId::Line19 | PaLineId::Line20
    )
}

/// Finds up to `3` nearest physical speakers within `max_dist_m` using squared distances and zero heap allocs.
/// Returned indices are sorted nearest-first; second tuple item is the count of valid entries (`0..=3`).
pub fn find_nearest_speakers(pos: [f32; 3], max_dist_m: f32) -> ([Option<usize>; PA_POOL_SIZE], usize) {
    let mut best_idx: [Option<usize>; PA_POOL_SIZE] = [None; PA_POOL_SIZE];
    if !max_dist_m.is_finite() || max_dist_m <= 0.0 || pos.iter().any(|c| !c.is_finite()) {
        return (best_idx, 0);
    }
    let max_dist_sq = max_dist_m * max_dist_m;
    let mut best_d2: [f32; PA_POOL_SIZE] = [f32::INFINITY; PA_POOL_SIZE];
    let mut found = 0_usize;

    for (idx, speaker) in PA_SPEAKERS.iter().enumerate() {
        if speaker.is_global_only {
            continue;
        }
        let dx = speaker.pos_m[0] - pos[0];
        let dy = speaker.pos_m[1] - pos[1];
        let dz = speaker.pos_m[2] - pos[2];
        let d2 = dx * dx + dy * dy + dz * dz;
        if d2 > max_dist_sq {
            continue;
        }

        let mut insert_at = PA_POOL_SIZE;
        for slot in 0..PA_POOL_SIZE {
            if d2 < best_d2[slot] {
                insert_at = slot;
                break;
            }
        }
        if insert_at == PA_POOL_SIZE {
            continue;
        }
        for shift in (insert_at + 1..PA_POOL_SIZE).rev() {
            best_d2[shift] = best_d2[shift - 1];
            best_idx[shift] = best_idx[shift - 1];
        }
        best_d2[insert_at] = d2;
        best_idx[insert_at] = Some(idx);
        if found < PA_POOL_SIZE {
            found += 1;
        }
    }
    (best_idx, found)
}

/// Resolves the world position of the nearest physical PA speaker for `(line_id, ferret_pos)`,
/// returning `None` for global-only lines or when no physical speaker lies within `max_dist_m`.
pub fn resolve_primary_speaker_pos(
    line_id: PaLineId,
    ferret_pos: [f32; 3],
    max_dist_m: f32,
) -> Option<[f32; 3]> {
    if is_global_only_line(line_id) {
        return None;
    }
    let (nearest, count) = find_nearest_speakers(ferret_pos, max_dist_m);
    if count == 0 {
        return None;
    }
    nearest[0].map(|idx| PA_SPEAKERS[idx].pos_m)
}

/// Returns the tone profile for an active PA line specification, or `None` when silent.
#[inline]
pub const fn active_tone_from_spec(spec: Option<&'static PaLineSpec>) -> Option<PaToneProfile> {
    match spec {
        Some(s) => Some(s.tone_profile),
        None => None,
    }
}

/// Computes `(volume_db, pitch_scale)` for the active PA line, applying Ep 4 trailing-off prosody
/// when `spec.pause_at_ms` is present and `spec.fade_tail_db < 0.0`.
pub fn compute_pa_envelope(elapsed_secs: f32, spec: &PaLineSpec) -> (f32, f32) {
    let (base_vol_db, base_pitch) = match spec.tone_profile {
        PaToneProfile::Polite => (PA_BASE_VOLUME_DB, 1.0_f32),
        PaToneProfile::Cracked => (PA_BASE_VOLUME_DB - 0.5, 0.98_f32),
        PaToneProfile::Whispering => (PA_BASE_VOLUME_DB - 2.5, 0.94_f32),
        PaToneProfile::Celebratory => (PA_BASE_VOLUME_DB + 1.0, 1.03_f32),
    };
    let Some(pause_ms) = spec.pause_at_ms else {
        return (base_vol_db, base_pitch);
    };
    if spec.fade_tail_db >= 0.0 || !elapsed_secs.is_finite() {
        return (base_vol_db, base_pitch);
    }
    let dur = spec.duration_secs.max(PA_MIN_DURATION_SECS);
    let pause_secs = (pause_ms as f32 / 1000.0).clamp(0.0, dur);
    if elapsed_secs <= pause_secs {
        return (base_vol_db, base_pitch);
    }
    let tail_len = (dur - pause_secs).max(0.25);
    let u = ((elapsed_secs - pause_secs) / tail_len).clamp(0.0, 1.0);
    let ease = u * u * (3.0 - 2.0 * u);
    let vol_db = (base_vol_db + spec.fade_tail_db * ease).clamp(-60.0, 0.0);
    let pitch = (base_pitch - 0.08 * ease).clamp(0.5, 2.0);
    (vol_db, pitch)
}

const fn tone_index(tone: PaToneProfile) -> usize {
    match tone {
        PaToneProfile::Polite => 0,
        PaToneProfile::Cracked => 1,
        PaToneProfile::Whispering => 2,
        PaToneProfile::Celebratory => 3,
    }
}

/// Pure-Rust procedural station chime / radio-blip PCM synthesizer used when no `.ogg` VO exists.
pub fn synthesize_pa_blip_pcm(tone: PaToneProfile) -> Vec<i16> {
    let sr = SAMPLE_RATE as f32;
    let duration_secs = match tone {
        PaToneProfile::Polite => 0.48,
        PaToneProfile::Cracked => 0.56,
        PaToneProfile::Whispering => 0.54,
        PaToneProfile::Celebratory => 0.62,
    };
    let total = (duration_secs * sr) as usize;
    let mut seed: u32 = PRNG_SEED_BASE ^ (tone_index(tone) as u32).wrapping_mul(0x9E37_79B9);
    let mut next_noise = || -> f32 {
        seed = seed.wrapping_mul(PRNG_LCG_MUL).wrapping_add(PRNG_LCG_INC);
        ((seed >> 16) as f32 / 32_768.0) - 1.0
    };
    let mut lp = 0.0_f32;
    let mut pcm = Vec::with_capacity(total);

    for i in 0..total {
        let t = i as f32 / sr;
        let n = next_noise();
        lp += (n - lp) * 0.25;
        let squelch = if t < 0.025 {
            (n - lp * 0.4) * (1.0 - t / 0.025) * 0.25
        } else {
            0.0
        };
        let chime = match tone {
            PaToneProfile::Polite => pa_chime_note(t, 0.02, 523.25, 0.24) + pa_chime_note(t, 0.17, 783.99, 0.28),
            PaToneProfile::Cracked => {
                let wobble = 1.0 + 0.018 * (t * 17.0 * TAU).sin();
                pa_chime_note(t, 0.02, 523.25 * wobble, 0.22) + pa_chime_note(t, 0.20, 739.99, 0.30)
            }
            PaToneProfile::Whispering => {
                pa_chime_note(t, 0.04, 392.0, 0.22) * 0.62 + pa_chime_note(t, 0.22, 493.88, 0.26) * 0.56
            }
            PaToneProfile::Celebratory => {
                pa_chime_note(t, 0.02, 523.25, 0.14)
                    + pa_chime_note(t, 0.11, 659.25, 0.14)
                    + pa_chime_note(t, 0.20, 783.99, 0.15)
                    + pa_chime_note(t, 0.29, 1_046.5, 0.28)
            }
        };
        let tail = ((duration_secs - t) / 0.04).clamp(0.0, 1.0);
        let sample = ((chime + squelch) * tail).clamp(-PCM_CLAMP_LIMIT, PCM_CLAMP_LIMIT);
        pcm.push((sample * i16::MAX as f32) as i16);
    }
    pcm
}

fn pa_chime_note(t: f32, start_secs: f32, freq_hz: f32, dur_secs: f32) -> f32 {
    let u = t - start_secs;
    if u < 0.0 || u > dur_secs {
        return 0.0;
    }
    let env = (u / 0.010).min(1.0) * (-u * 8.5).exp() * ((dur_secs - u) / 0.03).clamp(0.0, 1.0);
    ((u * freq_hz * TAU).sin() + 0.32 * (u * freq_hz * 2.0 * TAU).sin()) * env * 0.55
}

/// Thin Godot bridge managing 3D pooled loudspeakers, global fallback, subtitles, and music ducking.
pub struct PaSystem {
    emitters_3d: Vec<Gd<AudioStreamPlayer3D>>,
    global_player: Option<Gd<AudioStreamPlayer>>,
    blip_streams: [Gd<AudioStreamWav>; 4],
    active_line: Option<PaLineId>,
    active_spec: Option<&'static PaLineSpec>,
    active_primary_speaker_pos: Option<[f32; 3]>,
    active_uses_global: bool,
    active_emitter_count: usize,
    elapsed_secs: f32,
    remaining_secs: f32,
    last_story_active: bool,
    paused: bool,
    subtitle_buf: String,
    vo_path_buf: String,
}

impl PaSystem {
    /// Mounts `3` pooled `AudioStreamPlayer3D` emitters and `1` global `AudioStreamPlayer` onto `"PA"`.
    pub fn new(parent: &mut Gd<Node>) -> Self {
        let bus_name = resolve_audio_bus(PA_BUS_NAME);
        let mut emitters_3d = Vec::with_capacity(PA_POOL_SIZE);
        for i in 0..PA_POOL_SIZE {
            let mut p = AudioStreamPlayer3D::new_alloc();
            p.set_name(&format!("PaSpeaker3D_{i}"));
            p.set_max_distance(PA_MAX_AUDIBLE_DIST_M);
            p.set_unit_size(PA_UNIT_SIZE_M);
            if let Some(bus) = bus_name {
                p.set_bus(bus);
            }
            parent.add_child(&p);
            emitters_3d.push(p);
        }

        let mut global = AudioStreamPlayer::new_alloc();
        global.set_name("PaSpeakerGlobal2D");
        global.set_volume_db(PA_BASE_VOLUME_DB);
        if let Some(bus) = bus_name {
            global.set_bus(bus);
        }
        parent.add_child(&global);

        let blip_streams = [
            pcm_to_wav(&synthesize_pa_blip_pcm(PaToneProfile::Polite)),
            pcm_to_wav(&synthesize_pa_blip_pcm(PaToneProfile::Cracked)),
            pcm_to_wav(&synthesize_pa_blip_pcm(PaToneProfile::Whispering)),
            pcm_to_wav(&synthesize_pa_blip_pcm(PaToneProfile::Celebratory)),
        ];

        Self {
            emitters_3d,
            global_player: Some(global),
            blip_streams,
            active_line: None,
            active_spec: None,
            active_primary_speaker_pos: None,
            active_uses_global: false,
            active_emitter_count: 0,
            elapsed_secs: 0.0,
            remaining_secs: 0.0,
            last_story_active: false,
            paused: false,
            subtitle_buf: String::with_capacity(256),
            vo_path_buf: String::with_capacity(64),
        }
    }

    /// Pauses or resumes active PA stream playback without losing elapsed/remaining sync.
    pub fn set_paused(&mut self, paused: bool) {
        if self.paused == paused {
            return;
        }
        self.paused = paused;
        for emitter in &mut self.emitters_3d {
            if emitter.is_instance_valid() && (emitter.is_playing() || emitter.get_stream_paused())
            {
                emitter.set_stream_paused(paused);
            }
        }
        if let Some(player) = self.global_player.as_mut()
            && player.is_instance_valid()
            && (player.is_playing() || player.get_stream_paused())
        {
            player.set_stream_paused(paused);
        }
    }

    /// Triggers a PA line using optional `res://assets/audio/pa/` `.ogg` audio or the procedural blip chime.
    pub fn trigger_line(
        &mut self,
        line_id: PaLineId,
        rendered_text: &str,
        spec: &'static PaLineSpec,
        ferret_pos: [f32; 3],
    ) {
        self.paused = false;
        self.stop_active_players();
        self.subtitle_buf.clear();
        self.subtitle_buf.push_str(rendered_text);
        self.active_line = Some(line_id);
        self.active_spec = Some(spec);
        self.elapsed_secs = 0.0;
        self.remaining_secs = spec.duration_secs.max(PA_MIN_DURATION_SECS);

        let stream = self.resolve_line_stream(line_id, spec);
        let (vol_db, pitch_scale) = compute_pa_envelope(0.0, spec);
        let (nearest, count) = if is_global_only_line(line_id) {
            ([None; PA_POOL_SIZE], 0)
        } else {
            find_nearest_speakers(ferret_pos, PA_MAX_AUDIBLE_DIST_M)
        };

        if count == 0 {
            self.active_uses_global = true;
            self.active_emitter_count = 0;
            self.active_primary_speaker_pos = None;
            if let Some(player) = self.global_player.as_mut()
                && player.is_instance_valid()
            {
                player.set_stream(&stream);
                player.set_volume_db(vol_db);
                player.set_pitch_scale(pitch_scale);
                player.play();
            }
            return;
        }

        self.active_uses_global = false;
        self.active_emitter_count = 0;
        self.active_primary_speaker_pos = None;
        for (rank, maybe_idx) in nearest.iter().enumerate().take(count) {
            let Some(speaker_idx) = *maybe_idx else {
                continue;
            };
            let Some(emitter) = self.emitters_3d.get_mut(rank) else {
                continue;
            };
            if !emitter.is_instance_valid() {
                continue;
            }
            let pos = PA_SPEAKERS[speaker_idx].pos_m;
            if self.active_primary_speaker_pos.is_none() {
                self.active_primary_speaker_pos = Some(pos);
            }
            emitter.set_position(Vector3::new(pos[0], pos[1], pos[2]));
            emitter.set_stream(&stream);
            emitter.set_volume_db((vol_db - rank as f32 * PA_RANK_ATTEN_DB).clamp(-60.0, 0.0));
            emitter.set_pitch_scale(pitch_scale);
            emitter.play();
            self.active_emitter_count += 1;
        }
    }

    /// Synchronizes active playback, subtitles, and trailing-off pitch/fade envelope at `60 Hz`.
    pub fn update(
        &mut self,
        dt_secs: f32,
        ferret_pos: [f32; 3],
        active_from_story: Option<(PaLineId, &str, &'static PaLineSpec)>,
    ) {
        if self.paused {
            return;
        }
        let safe_dt = if dt_secs.is_finite() && dt_secs > 0.0 {
            dt_secs
        } else {
            0.0
        };

        match active_from_story {
            Some((line_id, text, spec)) => {
                self.last_story_active = true;
                if self.active_line != Some(line_id) || self.subtitle_buf != text {
                    self.trigger_line(line_id, text, spec, ferret_pos);
                }
            }
            None => {
                if self.last_story_active {
                    self.last_story_active = false;
                    self.clear_active();
                    return;
                }
            }
        }

        let Some(spec) = self.active_spec else {
            return;
        };
        self.elapsed_secs += safe_dt;
        self.remaining_secs = (self.remaining_secs - safe_dt).max(0.0);
        if self.remaining_secs <= 0.0 && active_from_story.is_none() {
            self.clear_active();
            return;
        }

        let (vol_db, pitch_scale) = compute_pa_envelope(self.elapsed_secs, spec);
        if self.active_uses_global {
            if let Some(player) = self.global_player.as_mut()
                && player.is_instance_valid()
            {
                player.set_volume_db(vol_db);
                player.set_pitch_scale(pitch_scale);
            }
        } else {
            for (rank, emitter) in self
                .emitters_3d
                .iter_mut()
                .enumerate()
                .take(self.active_emitter_count)
            {
                if emitter.is_instance_valid() {
                    emitter.set_volume_db(
                        (vol_db - rank as f32 * PA_RANK_ATTEN_DB).clamp(-60.0, 0.0),
                    );
                    emitter.set_pitch_scale(pitch_scale);
                }
            }
        }
    }

    pub fn active_subtitle(&self) -> &str {
        self.subtitle_buf.as_str()
    }

    pub fn active_line_id(&self) -> Option<PaLineId> {
        self.active_line
    }

    /// Returns the active PA broadcast's [`PaToneProfile`], or `None` when silent.
    pub fn active_tone(&self) -> Option<PaToneProfile> {
        active_tone_from_spec(self.active_spec)
    }

    /// Returns the world-space position of the nearest active physical PA speaker when localized,
    /// or `None` when silent or broadcasting globally.
    pub fn active_speaker_pos(&self) -> Option<Vector3> {
        self.active_primary_speaker_pos
            .map(|p| Vector3::new(p[0], p[1], p[2]))
    }

    pub fn is_ducking_music(&self) -> bool {
        self.active_line.is_some()
    }

    /// Returns total authored `PA_SPEAKERS` entries (`23` physical 3D poles + `1` global virtual).
    pub fn speaker_count(&self) -> usize {
        PA_SPEAKERS.len()
    }

    /// Clears any active PA broadcast subtitle and stops active emitters.
    pub fn reset(&mut self) {
        self.clear_active();
    }

    /// Stops, detaches, and queues deletion of all 3D emitters and the global 2D player (`0` orphans).
    pub fn shutdown(&mut self) {
        self.clear_active();
        for mut emitter in self.emitters_3d.drain(..) {
            if emitter.is_instance_valid() {
                emitter.stop();
                if let Some(mut parent) = emitter.get_parent() {
                    parent.remove_child(&emitter);
                }
                emitter.queue_free();
            }
        }
        if let Some(mut global) = self.global_player.take()
            && global.is_instance_valid()
        {
            global.stop();
            if let Some(mut parent) = global.get_parent() {
                parent.remove_child(&global);
            }
            global.queue_free();
        }
    }

    fn resolve_line_stream(&mut self, line_id: PaLineId, spec: &'static PaLineSpec) -> Gd<AudioStream> {
        let mut loader = ResourceLoader::singleton();
        if let Some(explicit_path) = spec.vo_res_path
            && loader.exists(explicit_path)
            && let Some(res) = loader.load(explicit_path)
            && let Ok(stream) = res.try_cast::<AudioStream>()
        {
            return stream;
        }
        self.vo_path_buf.clear();
        if write!(
            self.vo_path_buf,
            "{PA_OPTIONAL_VO_DIR}pa_line_{:02}.ogg",
            line_id.number()
        )
        .is_err()
        {
            debug_assert!(false, "formatting into an in-memory String cannot fail");
        }
        if loader.exists(self.vo_path_buf.as_str())
            && let Some(res) = loader.load(self.vo_path_buf.as_str())
            && let Ok(stream) = res.try_cast::<AudioStream>()
        {
            return stream;
        }
        self.blip_streams[tone_index(spec.tone_profile)]
            .clone()
            .upcast::<AudioStream>()
    }

    fn stop_active_players(&mut self) {
        for emitter in &mut self.emitters_3d {
            if emitter.is_instance_valid() {
                emitter.set_stream_paused(false);
                if emitter.is_playing() {
                    emitter.stop();
                }
            }
        }
        if let Some(player) = self.global_player.as_mut()
            && player.is_instance_valid()
        {
            player.set_stream_paused(false);
            if player.is_playing() {
                player.stop();
            }
        }
    }

    fn clear_active(&mut self) {
        self.paused = false;
        self.stop_active_players();
        self.active_line = None;
        self.active_spec = None;
        self.active_primary_speaker_pos = None;
        self.active_uses_global = false;
        self.active_emitter_count = 0;
        self.elapsed_secs = 0.0;
        self.remaining_secs = 0.0;
        self.subtitle_buf.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn pa_speakers_have_unique_ids_and_valid_island_coordinates() {
        let mut ids = HashSet::new();
        let mut physical = 0_usize;
        let mut global = 0_usize;
        for speaker in PA_SPEAKERS {
            assert!(!speaker.id.is_empty());
            assert!(ids.insert(speaker.id), "duplicate speaker id: {}", speaker.id);
            assert!(speaker.pos_m.iter().all(|c| c.is_finite()));
            if speaker.is_global_only {
                global += 1;
            } else {
                physical += 1;
                assert!(
                    speaker.pos_m[0].abs() <= 2_000.0 && speaker.pos_m[2].abs() <= 1_100.0,
                    "speaker {} outside 4.0x2.2km island bounds: {:?}",
                    speaker.id,
                    speaker.pos_m
                );
                assert!(
                    speaker.pos_m[1] > 0.0,
                    "speaker {} height must be positive: {}",
                    speaker.id,
                    speaker.pos_m[1]
                );
            }
        }
        assert!(physical >= 16);
        assert_eq!(global, 1);
    }

    #[test]
    fn find_nearest_speakers_orders_by_distance_and_enforces_radius_cutoff() {
        // Near City Art Museum / Fountain Square cluster.
        let (indices, count) = find_nearest_speakers([810.0, 4.0, 330.0], PA_MAX_AUDIBLE_DIST_M);
        assert!(count >= 2 && count <= PA_POOL_SIZE);
        let first = indices[0].expect("expected City Art Museum speaker");
        let second = indices[1].expect("expected Fountain Square speaker");
        assert_eq!(PA_SPEAKERS[first].id, "pa_ep3_city_art_museum");
        assert_eq!(PA_SPEAKERS[second].id, "pa_ep3_fountain_square");

        // Outside audible range of every pole (far ocean corner).
        let (empty, empty_count) = find_nearest_speakers([-1990.0, 0.0, 1080.0], PA_MAX_AUDIBLE_DIST_M);
        assert_eq!(empty_count, 0);
        assert!(empty.iter().all(|slot| slot.is_none()));

        // Invalid radius or NaN position returns empty safely.
        assert_eq!(find_nearest_speakers([810.0, 4.0, 330.0], 0.0).1, 0);
        assert_eq!(find_nearest_speakers([f32::NAN, 4.0, 330.0], 110.0).1, 0);
    }

    #[test]
    fn pa_envelope_applies_trailing_off_fade_and_pitch_droop_on_ep4_lines() {
        let polite = PaLineId::Line2.spec();
        let p0 = compute_pa_envelope(0.0, polite);
        let p1 = compute_pa_envelope(polite.duration_secs, polite);
        assert_eq!(p0, p1);

        let pier = PaLineId::Line14.spec();
        let start = compute_pa_envelope(0.5, pier);
        let end = compute_pa_envelope(pier.duration_secs, pier);
        assert!(end.0 < start.0 - 8.0, "expected Ep 4 tail fade: {start:?} -> {end:?}");
        assert!(end.1 < start.1 - 0.05, "expected Ep 4 pitch droop: {start:?} -> {end:?}");

        assert!(is_global_only_line(PaLineId::Line15));
        assert!(is_global_only_line(PaLineId::Line16));
        assert!(is_global_only_line(PaLineId::Line19));
        assert!(is_global_only_line(PaLineId::Line20));
        assert!(!is_global_only_line(PaLineId::Line2));
    }

    #[test]
    fn pa_blip_pcm_synthesizes_non_silent_finite_chimes_for_every_tone() {
        for tone in [
            PaToneProfile::Polite,
            PaToneProfile::Cracked,
            PaToneProfile::Whispering,
            PaToneProfile::Celebratory,
        ] {
            let pcm = synthesize_pa_blip_pcm(tone);
            assert!(pcm.len() > 8_000, "blip too short for {tone:?}");
            let peak = pcm.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0);
            assert!(peak > 2_000, "blip too quiet for {tone:?}: peak={peak}");
        }
    }

    #[test]
    fn active_tone_and_primary_speaker_selection_cover_localized_and_global_lines() {
        assert_eq!(active_tone_from_spec(None), None);
        assert_eq!(
            active_tone_from_spec(Some(PaLineId::Line1.spec())),
            Some(PaToneProfile::Polite)
        );
        assert_eq!(
            active_tone_from_spec(Some(PaLineId::Line15.spec())),
            Some(PaToneProfile::Cracked)
        );
        assert_eq!(
            active_tone_from_spec(Some(PaLineId::Line14.spec())),
            Some(PaToneProfile::Whispering)
        );
        assert_eq!(
            active_tone_from_spec(Some(PaLineId::Line19.spec())),
            Some(PaToneProfile::Celebratory)
        );

        // Localized line near City Art Museum picks the nearest physical speaker pole.
        let near_museum = resolve_primary_speaker_pos(
            PaLineId::Line9,
            [810.0, 4.0, 330.0],
            PA_MAX_AUDIBLE_DIST_M,
        );
        assert_eq!(near_museum, Some([808.0, 10.0, 332.0]));

        // Global-only lines return None even right next to a physical pole.
        for global_line in [
            PaLineId::Line15,
            PaLineId::Line16,
            PaLineId::Line19,
            PaLineId::Line20,
        ] {
            assert_eq!(
                resolve_primary_speaker_pos(
                    global_line,
                    [810.0, 4.0, 330.0],
                    PA_MAX_AUDIBLE_DIST_M,
                ),
                None,
                "expected global line {global_line:?} to have no localized speaker pos"
            );
        }

        // Localized line outside audible range returns None.
        assert_eq!(
            resolve_primary_speaker_pos(
                PaLineId::Line9,
                [-1990.0, 0.0, 1080.0],
                PA_MAX_AUDIBLE_DIST_M,
            ),
            None
        );
    }
}
