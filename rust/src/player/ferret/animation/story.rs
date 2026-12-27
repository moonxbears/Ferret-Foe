//! Pure-Rust (Godot-free) expressive story animation clips layered additively atop
//! [`FerretPose`] and [`FerretFacePose`] during scripted beats, vent crawls, and celebratory moments.
//!
//! Zero heap allocations, bounded finite rotations (always unit quaternions), and deterministic
//! playback/looping semantics tested directly under `cargo test`.

use crate::player::ferret::skeleton::{FerretBone, FerretFacePose, FerretPose, Quat};
use std::f32::consts::{PI, TAU};

const SNIFF_SNEEZE_SECS: f32 = 1.10;
const PROUD_BUTT_BOP_DOOK_SECS: f32 = 1.25;
const VENT_CRAWL_WIGGLE_SECS: f32 = 0.90;
const SOOT_SHAKE_SECS: f32 = 0.85;
const TROPHY_PUNT_SECS: f32 = 0.75;
const NOSE_STICKER_FLAP_SECS: f32 = 1.15;

const MAX_STORY_ROT_RAD: f32 = 1.15;
const MAX_STORY_OFFSET_M: f32 = 0.16;

/// Canonical set of expressive additive story animation clips for the player ferret.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FerretStoryAnim {
    /// Curious double-sniff wind-up followed by a comic full-body sneeze snap.
    SniffSneeze,
    /// Triumphant bouncy hip-bump war-dance wiggle with joyful open-jaw grin.
    ProudButtBopDook,
    /// Looping low-slung S-curve belly wiggle for crawling through HVAC ducts.
    VentCrawlWiggle,
    /// Rapid nose-to-tail helical soot/dust shake-off with pinned ears and squint.
    SootShake,
    /// Cheeky wind-up and snappy headbutt/front-paw punt of a trophy prop.
    TrophyPunt,
    /// Cross-eyed snout glare and rapid head-bob trying to flap a sticker off the nose.
    NoseStickerFlap,
}

impl FerretStoryAnim {
    /// All six canonical story animation variants.
    pub const ALL: [Self; 6] = [
        Self::SniffSneeze,
        Self::ProudButtBopDook,
        Self::VentCrawlWiggle,
        Self::SootShake,
        Self::TrophyPunt,
        Self::NoseStickerFlap,
    ];

    /// Stable string identifier matching variant names for GDScript/debug bridge round-trips.
    pub const fn id(self) -> &'static str {
        match self {
            Self::SniffSneeze => "SniffSneeze",
            Self::ProudButtBopDook => "ProudButtBopDook",
            Self::VentCrawlWiggle => "VentCrawlWiggle",
            Self::SootShake => "SootShake",
            Self::TrophyPunt => "TrophyPunt",
            Self::NoseStickerFlap => "NoseStickerFlap",
        }
    }

    /// Parse a string identifier into a [`FerretStoryAnim`] variant, returning `None` if unknown.
    pub fn parse_id(id: &str) -> Option<Self> {
        match id {
            "SniffSneeze" => Some(Self::SniffSneeze),
            "ProudButtBopDook" => Some(Self::ProudButtBopDook),
            "VentCrawlWiggle" => Some(Self::VentCrawlWiggle),
            "SootShake" => Some(Self::SootShake),
            "TrophyPunt" => Some(Self::TrophyPunt),
            "NoseStickerFlap" => Some(Self::NoseStickerFlap),
            _ => None,
        }
    }

    /// Clip duration in seconds (for looping clips, duration of one seamless cycle).
    pub const fn duration_secs(self) -> f32 {
        match self {
            Self::SniffSneeze => SNIFF_SNEEZE_SECS,
            Self::ProudButtBopDook => PROUD_BUTT_BOP_DOOK_SECS,
            Self::VentCrawlWiggle => VENT_CRAWL_WIGGLE_SECS,
            Self::SootShake => SOOT_SHAKE_SECS,
            Self::TrophyPunt => TROPHY_PUNT_SECS,
            Self::NoseStickerFlap => NOSE_STICKER_FLAP_SECS,
        }
    }

    /// Whether the clip loops continuously until explicitly cleared.
    pub const fn loops(self) -> bool {
        matches!(self, Self::VentCrawlWiggle)
    }
}

/// Playback state for an active additive [`FerretStoryAnim`] clip.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FerretStoryAnimState {
    active: Option<FerretStoryAnim>,
    elapsed_secs: f32,
}

impl FerretStoryAnimState {
    /// Create an idle story animation state with no active clip.
    pub const fn new() -> Self {
        Self {
            active: None,
            elapsed_secs: 0.0,
        }
    }

    /// Start playing `anim` from the beginning (replacing any previously active clip).
    pub fn trigger(&mut self, anim: FerretStoryAnim) {
        self.active = Some(anim);
        self.elapsed_secs = 0.0;
    }

    /// Immediately stop any active story animation clip.
    pub fn clear(&mut self) {
        self.active = None;
        self.elapsed_secs = 0.0;
    }

    /// Advance the active clip by `dt_secs`, expiring non-looping clips once complete.
    pub fn step(&mut self, dt_secs: f32) {
        let Some(anim) = self.active else {
            return;
        };
        if !dt_secs.is_finite() || dt_secs <= 0.0 {
            return;
        }
        let dur = anim.duration_secs().max(1.0e-4);
        let next = self.elapsed_secs + dt_secs;
        if anim.loops() {
            self.elapsed_secs = next.rem_euclid(dur);
        } else if next >= dur {
            self.active = None;
            self.elapsed_secs = 0.0;
        } else {
            self.elapsed_secs = next;
        }
    }

    /// Currently active clip, or `None` if idle.
    pub const fn active(&self) -> Option<FerretStoryAnim> {
        self.active
    }

    /// Normalized playback progress in `[0.0, 1.0]` (`0.0` when idle).
    pub fn progress(&self) -> f32 {
        let Some(anim) = self.active else {
            return 0.0;
        };
        let dur = anim.duration_secs().max(1.0e-4);
        (self.elapsed_secs / dur).clamp(0.0, 1.0)
    }

    /// Layer the active story clip's additive skeletal offsets/rotations onto `pose` and
    /// facial expression overrides onto `face`. Leaves both untouched when idle.
    pub fn apply_additive(&self, pose: &mut FerretPose, face: &mut FerretFacePose) {
        let Some(anim) = self.active else {
            return;
        };
        let p = self.progress();
        match anim {
            FerretStoryAnim::SniffSneeze => apply_sniff_sneeze(pose, face, p),
            FerretStoryAnim::ProudButtBopDook => apply_proud_butt_bop_dook(pose, face, p),
            FerretStoryAnim::VentCrawlWiggle => apply_vent_crawl_wiggle(pose, face, p),
            FerretStoryAnim::SootShake => apply_soot_shake(pose, face, p),
            FerretStoryAnim::TrophyPunt => apply_trophy_punt(pose, face, p),
            FerretStoryAnim::NoseStickerFlap => apply_nose_sticker_flap(pose, face, p),
        }
        clamp_face(face);
    }
}

fn apply_sniff_sneeze(pose: &mut FerretPose, face: &mut FerretFacePose, p: f32) {
    if p < 0.42 {
        let u = p / 0.42;
        let sniff = (u * TAU * 2.0).sin().max(0.0) * (u * PI).sin();
        add_rot(pose, FerretBone::Neck, [-0.14 * sniff, 0.0, 0.0]);
        add_rot(pose, FerretBone::Head, [-0.18 * sniff, 0.0, 0.06 * (u * TAU).sin()]);
        add_rot(pose, FerretBone::EarL, [-0.10 * sniff, 0.0, 0.08 * sniff]);
        add_rot(pose, FerretBone::EarR, [-0.10 * sniff, 0.0, -0.08 * sniff]);
        face.brow_lift = face.brow_lift.max(0.24 * sniff);
        face.whisker_twitch_rad += 0.16 * sniff;
    } else if p < 0.68 {
        let u = (p - 0.42) / 0.26;
        let wind = (u * PI * 0.5).sin();
        add_offset(pose, FerretBone::Pelvis, [0.0, 0.015 * wind, -0.025 * wind]);
        add_rot(pose, FerretBone::SpineMid, [-0.14 * wind, 0.0, 0.0]);
        add_rot(pose, FerretBone::Chest, [-0.16 * wind, 0.0, 0.0]);
        add_rot(pose, FerretBone::Neck, [-0.26 * wind, 0.0, 0.0]);
        add_rot(pose, FerretBone::Head, [-0.30 * wind, 0.0, 0.0]);
        add_rot(pose, FerretBone::EarL, [-0.18 * wind, 0.0, -0.14 * wind]);
        add_rot(pose, FerretBone::EarR, [-0.18 * wind, 0.0, 0.14 * wind]);
        face.upper_lid_close = face.upper_lid_close.max(0.55 * wind);
        face.lower_lid_raise = face.lower_lid_raise.max(0.45 * wind);
        face.jaw_open = face.jaw_open.max(0.52 * wind);
        face.brow_lift = face.brow_lift.max(0.42 * wind);
        face.smile_seam_weight *= 1.0 - wind;
    } else {
        let u = (p - 0.68) / 0.32;
        let snap = (u * PI).sin().powf(0.65);
        add_offset(pose, FerretBone::Pelvis, [0.0, -0.022 * snap, 0.032 * snap]);
        add_rot(pose, FerretBone::SpineMid, [0.22 * snap, 0.0, 0.0]);
        add_rot(pose, FerretBone::Chest, [0.26 * snap, 0.0, 0.0]);
        add_rot(pose, FerretBone::Neck, [0.42 * snap, 0.0, 0.0]);
        add_rot(pose, FerretBone::Head, [0.48 * snap, 0.0, 0.05 * (u * TAU * 2.0).sin() * snap]);
        add_rot(pose, FerretBone::EarL, [-0.38 * snap, -0.14 * snap, 0.24 * snap]);
        add_rot(pose, FerretBone::EarR, [-0.38 * snap, 0.14 * snap, -0.24 * snap]);
        add_rot(pose, FerretBone::Tail0, [0.24 * snap, 0.0, 0.0]);
        add_rot(pose, FerretBone::Tail1, [0.18 * snap, 0.0, 0.0]);
        face.upper_lid_close = face.upper_lid_close.max(0.95 * snap);
        face.lower_lid_raise = face.lower_lid_raise.max(0.90 * snap);
        face.brow_furrow = face.brow_furrow.max(0.65 * snap);
        face.jaw_open = face.jaw_open.max(0.76 * snap);
        face.whisker_twitch_rad += (u * TAU * 4.0).sin() * 0.18 * snap;
        face.smile_seam_weight *= 1.0 - snap;
    }
}

fn apply_proud_butt_bop_dook(pose: &mut FerretPose, face: &mut FerretFacePose, p: f32) {
    let env = smooth_env(p);
    let bop = (p * TAU * 3.0).sin();
    let bounce = (p * TAU * 3.0).abs().min(1.0);
    let tail_wag = (p * TAU * 4.0).sin();

    add_offset(
        pose,
        FerretBone::Pelvis,
        [0.048 * bop * env, 0.055 * (1.0 - bounce * 0.5) * env, 0.0],
    );
    add_rot(pose, FerretBone::Pelvis, [-0.14 * env, 0.22 * bop * env, 0.18 * bop * env]);
    add_rot(pose, FerretBone::SpineMid, [-0.16 * env, -0.18 * bop * env, -0.10 * bop * env]);
    add_rot(pose, FerretBone::Chest, [-0.12 * env, -0.14 * bop * env, 0.0]);
    add_rot(pose, FerretBone::Neck, [-0.16 * env, 0.08 * bop * env, 0.0]);
    add_rot(pose, FerretBone::Head, [-0.12 * env, 0.12 * bop * env, -0.14 * bop * env]);

    add_rot(pose, FerretBone::Tail0, [-0.34 * env, 0.36 * tail_wag * env, 0.0]);
    add_rot(pose, FerretBone::Tail1, [-0.20 * env, 0.34 * tail_wag * env, 0.0]);
    add_rot(pose, FerretBone::Tail2, [-0.14 * env, 0.28 * tail_wag * env, 0.0]);
    add_rot(pose, FerretBone::Tail3, [0.0, 0.24 * tail_wag * env, 0.0]);

    add_rot(pose, FerretBone::EarL, [0.08 * env, 0.0, 0.16 * env]);
    add_rot(pose, FerretBone::EarR, [0.08 * env, 0.0, -0.16 * env]);

    face.lower_lid_raise = face.lower_lid_raise.max(0.58 * env);
    face.upper_lid_close = face.upper_lid_close.max(0.18 * env);
    face.brow_lift = face.brow_lift.max(0.36 * env);
    face.jaw_open = face.jaw_open.max(0.72 * env);
    face.smile_seam_weight *= 1.0 - env;
}

fn apply_vent_crawl_wiggle(pose: &mut FerretPose, face: &mut FerretFacePose, p: f32) {
    let phase = p * TAU;
    let s0 = phase.sin();
    let s1 = (phase - 0.7).sin();
    let s2 = (phase - 1.4).sin();
    let s3 = (phase - 2.1).sin();

    add_offset(pose, FerretBone::Pelvis, [0.018 * s0, -0.075, 0.0]);
    add_rot(pose, FerretBone::Pelvis, [0.08, 0.16 * s0, 0.05 * s0]);
    add_rot(pose, FerretBone::SpineMid, [0.06, -0.22 * s1, 0.04 * s1]);
    add_rot(pose, FerretBone::Chest, [0.05, 0.18 * s2, -0.04 * s2]);
    add_rot(pose, FerretBone::Neck, [-0.10, -0.14 * s2, 0.0]);
    add_rot(pose, FerretBone::Head, [-0.08, 0.10 * s3, 0.05 * s3]);

    // Pinned ears so the ferret squeezes neatly through low ductwork.
    add_rot(pose, FerretBone::EarL, [-0.36, -0.12, 0.18]);
    add_rot(pose, FerretBone::EarR, [-0.36, 0.12, -0.18]);

    add_rot(pose, FerretBone::Tail0, [0.10, 0.24 * s1, 0.0]);
    add_rot(pose, FerretBone::Tail1, [0.08, 0.28 * s2, 0.0]);
    add_rot(pose, FerretBone::Tail2, [0.04, 0.30 * s3, 0.0]);
    add_rot(pose, FerretBone::Tail3, [0.0, 0.32 * (phase - 2.7).sin(), 0.0]);

    // Slight elbows-out army crawl shimmer.
    add_rot(pose, FerretBone::FrontUpperL, [0.18 * s0, 0.0, 0.22]);
    add_rot(pose, FerretBone::FrontUpperR, [-0.18 * s0, 0.0, -0.22]);
    add_rot(pose, FerretBone::RearUpperL, [-0.16 * s0, 0.0, 0.18]);
    add_rot(pose, FerretBone::RearUpperR, [0.16 * s0, 0.0, -0.18]);

    face.upper_lid_close = face.upper_lid_close.max(0.28);
    face.brow_furrow = face.brow_furrow.max(0.55);
    face.brow_lift = face.brow_lift.min(-0.12);
    face.whisker_twitch_rad += 0.08 * s2;
}

fn apply_soot_shake(pose: &mut FerretPose, face: &mut FerretFacePose, p: f32) {
    let env = smooth_env(p);
    let ph = p * TAU * 6.0;
    let chain: [(FerretBone, f32, f32); 9] = [
        (FerretBone::Head, 0.0, 1.00),
        (FerretBone::Neck, 0.45, 0.88),
        (FerretBone::Chest, 0.90, 0.78),
        (FerretBone::SpineMid, 1.35, 0.66),
        (FerretBone::Pelvis, 1.80, 0.44),
        (FerretBone::Tail0, 2.25, 0.70),
        (FerretBone::Tail1, 2.75, 0.84),
        (FerretBone::Tail2, 3.25, 0.96),
        (FerretBone::Tail3, 3.75, 1.08),
    ];
    for (bone, lag, weight) in chain {
        let roll = (ph - lag).sin() * 0.56 * env * weight;
        let pitch = (ph - lag).cos() * 0.06 * env * weight;
        add_rot(pose, bone, [pitch, 0.0, roll]);
    }
    add_offset(pose, FerretBone::Pelvis, [(ph - 1.35).sin() * 0.022 * env, 0.0, 0.0]);
    let ear_whip = (ph - 0.15).sin() * 0.52 * env;
    add_rot(pose, FerretBone::EarL, [0.06 * env, 0.0, ear_whip]);
    add_rot(pose, FerretBone::EarR, [0.06 * env, 0.0, ear_whip]);

    face.upper_lid_close = face.upper_lid_close.max(0.84 * env);
    face.lower_lid_raise = face.lower_lid_raise.max(0.74 * env);
    face.brow_furrow = face.brow_furrow.max(0.45 * env);
    face.whisker_twitch_rad += (ph * 1.1).sin() * 0.18 * env;
}

fn apply_trophy_punt(pose: &mut FerretPose, face: &mut FerretFacePose, p: f32) {
    if p < 0.34 {
        let u = p / 0.34;
        let coil = (u * PI * 0.5).sin();
        add_offset(pose, FerretBone::Pelvis, [0.0, -0.045 * coil, -0.040 * coil]);
        add_rot(pose, FerretBone::SpineMid, [0.16 * coil, -0.10 * coil, 0.0]);
        add_rot(pose, FerretBone::Chest, [0.18 * coil, -0.12 * coil, 0.0]);
        add_rot(pose, FerretBone::Neck, [-0.14 * coil, 0.0, 0.0]);
        add_rot(pose, FerretBone::Head, [-0.16 * coil, 0.0, 0.0]);
        add_rot(pose, FerretBone::FrontUpperR, [-0.45 * coil, 0.0, -0.12 * coil]);
        face.brow_furrow = face.brow_furrow.max(0.72 * coil);
        face.lower_lid_raise = face.lower_lid_raise.max(0.40 * coil);
    } else if p < 0.62 {
        let u = (p - 0.34) / 0.28;
        let thrust = (u * PI).sin().powf(0.6);
        add_offset(pose, FerretBone::Pelvis, [0.0, 0.042 * thrust, 0.055 * thrust]);
        add_rot(pose, FerretBone::SpineMid, [-0.22 * thrust, 0.16 * thrust, 0.0]);
        add_rot(pose, FerretBone::Chest, [-0.24 * thrust, 0.20 * thrust, 0.0]);
        add_rot(pose, FerretBone::Neck, [0.22 * thrust, 0.0, 0.0]);
        add_rot(pose, FerretBone::Head, [0.28 * thrust, 0.0, 0.0]);
        add_rot(pose, FerretBone::FrontUpperR, [0.76 * thrust, 0.0, -0.18 * thrust]);
        add_rot(pose, FerretBone::FrontLowerR, [-0.30 * thrust, 0.0, 0.0]);
        add_rot(pose, FerretBone::Tail0, [-0.32 * thrust, 0.0, 0.0]);
        add_rot(pose, FerretBone::Tail1, [-0.22 * thrust, 0.0, 0.0]);
        face.brow_furrow = face.brow_furrow.max(0.84 * thrust);
        face.jaw_open = face.jaw_open.max(0.58 * thrust);
        face.smile_seam_weight *= 1.0 - thrust;
    } else {
        let u = (p - 0.62) / 0.38;
        let settle = (1.0 - u) * (u * PI).sin();
        add_offset(pose, FerretBone::Pelvis, [0.0, 0.025 * settle, 0.020 * settle]);
        add_rot(pose, FerretBone::Head, [-0.14 * settle, 0.10 * settle, 0.0]);
        add_rot(pose, FerretBone::Tail0, [-0.18 * settle, 0.28 * (u * TAU).sin() * settle, 0.0]);
        face.lower_lid_raise = face.lower_lid_raise.max(0.45 * settle);
        face.jaw_open = face.jaw_open.max(0.42 * settle);
        face.smile_seam_weight *= 1.0 - settle * 0.8;
    }
}

fn apply_nose_sticker_flap(pose: &mut FerretPose, face: &mut FerretFacePose, p: f32) {
    let env = smooth_env(p);
    let bob = (p * TAU * 5.0).sin();
    let tilt = (p * TAU * 2.5).cos();

    add_rot(pose, FerretBone::Neck, [-0.12 * env + 0.10 * bob * env, 0.10 * tilt * env, 0.0]);
    add_rot(pose, FerretBone::Head, [0.16 * bob * env, 0.14 * tilt * env, 0.20 * tilt * env]);
    add_rot(pose, FerretBone::EarL, [-0.18 * env, 0.0, 0.24 * bob * env]);
    add_rot(pose, FerretBone::EarR, [-0.18 * env, 0.0, -0.24 * bob * env]);
    add_rot(pose, FerretBone::Tail0, [0.0, 0.22 * tilt * env, 0.0]);

    // Goofy cross-eyed focus pitched slightly down toward the tip of the nose!
    face.eye_look_rad = [
        face.eye_look_rad[0] * (1.0 - env) + (0.14 * tilt) * env,
        face.eye_look_rad[1] * (1.0 - env) - 0.26 * env,
    ];
    face.iris_scale = face.iris_scale * (1.0 - env * 0.22) + 0.78 * (env * 0.22);
    face.brow_lift = face.brow_lift.max(0.46 * env);
    face.jaw_open = face.jaw_open.max((0.36 + 0.26 * bob.abs()) * env);
    face.whisker_twitch_rad += (p * TAU * 8.0).sin() * 0.20 * env;
    face.smile_seam_weight *= 1.0 - env;
}

#[inline]
fn smooth_env(p: f32) -> f32 {
    let fade_in = (p / 0.14).clamp(0.0, 1.0);
    let fade_out = ((1.0 - p) / 0.16).clamp(0.0, 1.0);
    let s_in = fade_in * fade_in * (3.0 - 2.0 * fade_in);
    let s_out = fade_out * fade_out * (3.0 - 2.0 * fade_out);
    (s_in * s_out).clamp(0.0, 1.0)
}

#[inline]
fn add_rot(pose: &mut FerretPose, bone: FerretBone, euler_rad: [f32; 3]) {
    let clamped = [
        sanitize_clamp(euler_rad[0], -MAX_STORY_ROT_RAD, MAX_STORY_ROT_RAD),
        sanitize_clamp(euler_rad[1], -MAX_STORY_ROT_RAD, MAX_STORY_ROT_RAD),
        sanitize_clamp(euler_rad[2], -MAX_STORY_ROT_RAD, MAX_STORY_ROT_RAD),
    ];
    let q_add = Quat::from_euler_yxz(clamped);
    let idx = bone.idx();
    pose.rot[idx] = pose.rot[idx].mul(q_add).normalized();
}

#[inline]
fn add_offset(pose: &mut FerretPose, bone: FerretBone, offset_m: [f32; 3]) {
    let idx = bone.idx();
    for k in 0..3 {
        let next = pose.delta_pos_m[idx][k]
            + sanitize_clamp(offset_m[k], -MAX_STORY_OFFSET_M, MAX_STORY_OFFSET_M);
        pose.delta_pos_m[idx][k] = sanitize_clamp(next, -0.5, 0.5);
    }
}

#[inline]
fn sanitize_clamp(v: f32, min: f32, max: f32) -> f32 {
    if v.is_finite() { v.clamp(min, max) } else { 0.0 }
}

fn clamp_face(face: &mut FerretFacePose) {
    face.upper_lid_close = sanitize_clamp(face.upper_lid_close, 0.0, 1.0);
    face.lower_lid_raise = sanitize_clamp(face.lower_lid_raise, 0.0, 1.0);
    face.lid_anger_tilt = sanitize_clamp(face.lid_anger_tilt, -0.5, 0.8);
    face.brow_lift = sanitize_clamp(face.brow_lift, -0.5, 0.8);
    face.brow_furrow = sanitize_clamp(face.brow_furrow, -0.5, 1.0);
    face.iris_scale = sanitize_clamp(face.iris_scale, 0.45, 1.15);
    face.eye_look_rad[0] = sanitize_clamp(face.eye_look_rad[0], -0.38, 0.38);
    face.eye_look_rad[1] = sanitize_clamp(face.eye_look_rad[1], -0.32, 0.32);
    face.jaw_open = sanitize_clamp(face.jaw_open, 0.0, 1.0);
    face.tongue_blep = sanitize_clamp(face.tongue_blep, 0.0, 1.0);
    face.whisker_twitch_rad = sanitize_clamp(face.whisker_twitch_rad, -0.25, 0.25);
    face.smile_seam_weight = sanitize_clamp(face.smile_seam_weight, 0.0, 1.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_pose_unit_and_finite(pose: &FerretPose, face: &FerretFacePose, label: &str) {
        for (i, q) in pose.rot.iter().enumerate() {
            assert!(
                q.x.is_finite() && q.y.is_finite() && q.z.is_finite() && q.w.is_finite(),
                "{label} bone {i} has non-finite rotation {q:?}"
            );
            let norm = (q.x * q.x + q.y * q.y + q.z * q.z + q.w * q.w).sqrt();
            assert!(
                (norm - 1.0).abs() < 1.0e-4,
                "{label} bone {i} rotation not unit (norm={norm})"
            );
        }
        for (i, off) in pose.delta_pos_m.iter().enumerate() {
            for k in 0..3 {
                assert!(
                    off[k].is_finite() && off[k].abs() <= 0.5,
                    "{label} bone {i} offset[{k}] out of bounds: {}",
                    off[k]
                );
            }
        }
        assert!(face.upper_lid_close.is_finite() && (0.0..=1.0).contains(&face.upper_lid_close));
        assert!(face.lower_lid_raise.is_finite() && (0.0..=1.0).contains(&face.lower_lid_raise));
        assert!(face.iris_scale.is_finite() && (0.45..=1.15).contains(&face.iris_scale));
        assert!(face.jaw_open.is_finite() && (0.0..=1.0).contains(&face.jaw_open));
        assert!(face.whisker_twitch_rad.is_finite() && face.whisker_twitch_rad.abs() <= 0.25);
        assert_eq!(
            pose.compute_world_positions()
                .iter()
                .all(|p| p[0].is_finite() && p[1].is_finite() && p[2].is_finite()),
            true,
            "{label} FK produced non-finite positions"
        );
    }

    #[test]
    fn parse_id_round_trips_all_variants_and_rejects_unknown() {
        for anim in FerretStoryAnim::ALL {
            assert_eq!(FerretStoryAnim::parse_id(anim.id()), Some(anim));
            assert!(anim.duration_secs() > 0.1 && anim.duration_secs() < 5.0);
        }
        assert_eq!(FerretStoryAnim::parse_id(""), None);
        assert_eq!(FerretStoryAnim::parse_id("UnknownClip"), None);
    }

    #[test]
    fn non_looping_clips_expire_cleanly_and_ignore_bad_dt() {
        for anim in FerretStoryAnim::ALL {
            if anim.loops() {
                continue;
            }
            let mut state = FerretStoryAnimState::new();
            state.trigger(anim);
            assert_eq!(state.active(), Some(anim));
            assert_eq!(state.progress(), 0.0);

            state.step(f32::NAN);
            state.step(-0.5);
            state.step(0.0);
            assert_eq!(state.active(), Some(anim));
            assert_eq!(state.progress(), 0.0);

            state.step(anim.duration_secs() * 0.5);
            assert_eq!(state.active(), Some(anim));
            assert!((state.progress() - 0.5).abs() < 1.0e-4);

            state.step(anim.duration_secs() * 0.6);
            assert_eq!(state.active(), None, "{anim:?} must expire after duration");
            assert_eq!(state.progress(), 0.0);
        }
    }

    #[test]
    fn vent_crawl_wiggle_loops_stably_across_multiple_cycles() {
        let mut state = FerretStoryAnimState::new();
        state.trigger(FerretStoryAnim::VentCrawlWiggle);
        assert!(FerretStoryAnim::VentCrawlWiggle.loops());

        let dur = FerretStoryAnim::VentCrawlWiggle.duration_secs();
        for _ in 0..240 {
            state.step(1.0 / 60.0);
            assert_eq!(state.active(), Some(FerretStoryAnim::VentCrawlWiggle));
            let p = state.progress();
            assert!(p.is_finite() && (0.0..=1.0).contains(&p));
        }

        // Exact cycle wrap matches start pose continuously.
        let mut pose_a = FerretPose::rest();
        let mut face_a = FerretFacePose::default();
        state.clear();
        state.trigger(FerretStoryAnim::VentCrawlWiggle);
        state.apply_additive(&mut pose_a, &mut face_a);

        let mut pose_b = FerretPose::rest();
        let mut face_b = FerretFacePose::default();
        state.step(dur * 5.0);
        state.apply_additive(&mut pose_b, &mut face_b);
        assert_pose_unit_and_finite(&pose_b, &face_b, "VentCrawlWiggleWrap");

        let pelvis_diff = (pose_a.delta_pos_m[FerretBone::Pelvis.idx()][0]
            - pose_b.delta_pos_m[FerretBone::Pelvis.idx()][0])
            .abs();
        assert!(pelvis_diff < 1.0e-3, "loop wrap pelvis jump={pelvis_diff}");
    }

    #[test]
    fn all_clips_produce_finite_unit_quats_and_bounded_rotations() {
        for anim in FerretStoryAnim::ALL {
            let mut state = FerretStoryAnimState::new();
            state.trigger(anim);
            let mut saw_motion = false;

            let steps = 20;
            for i in 0..steps {
                let mut pose = FerretPose::rest();
                let mut face = FerretFacePose::default();
                state.apply_additive(&mut pose, &mut face);
                assert_pose_unit_and_finite(&pose, &face, anim.id());

                for (bi, q) in pose.rot.iter().enumerate() {
                    let dot = q.w.abs().clamp(0.0, 1.0);
                    let angle_rad = 2.0 * dot.acos();
                    assert!(
                        angle_rad <= MAX_STORY_ROT_RAD * 2.0 + 1.0e-3,
                        "{anim:?} step {i} bone {bi} excessive angle={angle_rad}"
                    );
                    if (1.0 - dot) > 1.0e-4 {
                        saw_motion = true;
                    }
                }
                state.step(anim.duration_secs() / (steps as f32 + 1.0));
            }
            assert!(saw_motion, "{anim:?} produced no skeletal motion");
        }
    }

    #[test]
    fn clear_stops_active_clip_and_leaves_pose_unchanged() {
        let mut state = FerretStoryAnimState::new();
        state.trigger(FerretStoryAnim::SniffSneeze);
        state.step(0.5);
        state.clear();
        assert_eq!(state.active(), None);

        let mut pose = FerretPose::rest();
        let mut face = FerretFacePose::default();
        state.apply_additive(&mut pose, &mut face);
        assert_eq!(pose.rot[FerretBone::Head.idx()], Quat::IDENTITY);
        assert_eq!(face, FerretFacePose::default());
    }
}
