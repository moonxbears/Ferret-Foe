//! Pure-Rust (Godot-free) natural procedural animation and facial expression state machine
//! for Frizzy Foe's 26-bone ferret rig.
//!
//! Drives authentic mustelid locomotion (IK-grounded diagonal trot blending into an asymmetric
//! spine-flexing half-bound gallop), curious idle with micro-behaviors (double nose-sniff,
//! head-cock with weight shift, eye-leads-head saccade, happy tail-swish) before settling into
//! sleepy sploot rest, belly-low sneaky prowl, belly-slide toboggan, roller-skate push-glides &
//! carve banking, spread-eagle glider hover, play-bow attack lunges, weasel war-dance dook hops,
//! determined squinted bite-carry, startled `O_O` skid-stops, wet-fur helical shake-off,
//! underwater otter-torpedo swimming, terrain slope alignment, 2nd-order damped spring secondary
//! motion, and mounted trick scooter / BMX analytical 2-bone limb IK.

mod locomotion;
mod mount_ik;
mod secondary;
mod showcase;
pub mod story;

pub use showcase::{build_motion_showcase_pose, build_showcase_pose, build_sleepy_sploot_pose};
pub use story::{FerretStoryAnim, FerretStoryAnimState};

use crate::player::ferret::skeleton::{FerretBone, FerretPose, Quat};
use locomotion::{
    build_airborne_pose, build_attack_playbow_pose, build_belly_slide_pose, build_dook_pose,
    build_idle_pose, build_run_pose, build_skating_pose, build_sneak_pose, build_swim_pose,
    build_underwater_swim_pose,
};
use mount_ik::{build_generic_seated_pose, build_trick_ride_pose};
use secondary::{SecondaryMotionState, sample_idle_micro_behaviors};
use showcase::build_startled_skid_pose;
use std::f32::consts::TAU;

/// Vertical distance from `FrontPaw*`/`RearPaw*` bone centers to the flat paw sole (`Y = 0.0`).
pub(super) const PAW_SOLE_OFFSET_M: f32 = 0.042;
pub(super) const IDLE_SPEED_THRESHOLD_MPS: f32 = 0.35;
pub(super) const GALLOP_BLEND_START_MPS: f32 = 4.2;
pub(super) const GALLOP_BLEND_END_MPS: f32 = 7.2;
pub(super) const IDLE_SPLOOT_DELAY_SECS: f32 = 7.5;
pub(super) const STARTLE_DURATION_SECS: f32 = 0.58;
pub(super) const AIR_FLIP_DURATION_SECS: f32 = 0.42;
pub(super) const MAX_TURN_LEAN_RAD: f32 = 0.42;
pub(super) const MAX_SLOPE_ALIGN_RAD: f32 = 0.42;
pub(super) const MAX_UNDERWATER_PITCH_RAD: f32 = 0.85;
pub(super) const SHAKE_DURATION_SECS: f32 = 0.65;
const MOUNT_TRICK_BLEND_SPEED: f32 = 20.0;

/// Mount posture family driving specialized rider IK and trick overlays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FerretMountKind {
    #[default]
    GenericSeated,
    TrickScooter,
    BmxBike,
}

/// Per-tick mounted vehicle state feeding analytical limb IK and trick poses.
#[derive(Debug, Clone, Copy, Default)]
pub struct FerretMountPoseInput {
    pub kind: FerretMountKind,
    pub speed_mps: f32,
    pub steer: f32,
    pub handlebar_yaw_rad: f32,
    pub crank_spin_rad: f32,
    pub hop_charge: f32,
    pub in_air: bool,
    pub in_manual: bool,
    pub tailwhip_active: bool,
    pub barspin_active: bool,
    pub superman_active: bool,
    pub tabletop_active: bool,
    pub no_hander_active: bool,
}

/// Per-tick kinematic & gameplay inputs fed into [`FerretAnimator::step`].
#[derive(Debug, Clone, Copy, Default)]
pub struct FerretAnimInput {
    pub horiz_speed_mps: f32,
    pub vert_vel_mps: f32,
    pub turn_rate_rad_s: f32,
    pub on_floor: bool,
    pub in_water: bool,
    pub is_underwater: bool,
    pub swim_pitch_rad: f32,
    pub is_swim_boosting: bool,
    pub is_crouching: bool,
    pub is_sprinting: bool,
    pub is_grabbing: bool,
    pub is_mounted: bool,
    pub air_flipped: bool,
    pub jetpack_active: bool,
    pub attack_timer_secs: f32,
    pub dook_timer_secs: f32,
    pub just_landed_speed_mps: f32,
    pub just_startled: bool,
    pub is_sliding: bool,
    pub has_skates: bool,
    pub glider_active: bool,
    pub slope_pitch_rad: f32,
    pub slope_roll_rad: f32,
    pub just_exited_water: bool,
    pub mount: FerretMountPoseInput,
}

/// The 8 canonical reference poses (4 per reference sheet), built from the exact same
/// pose primitives used by live gameplay so studio captures match live visuals 1:1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FerretShowcasePose {
    // Reference Sheet 1
    CuriousStand,
    SneakProwl,
    BoundingLeap,
    PlayBow,
    // Reference Sheet 2
    DookWarDance,
    BiteCarry,
    SleepySploot,
    StartledSkid,
}

impl FerretShowcasePose {
    pub const SHEET_1: [Self; 4] = [
        Self::CuriousStand,
        Self::SneakProwl,
        Self::BoundingLeap,
        Self::PlayBow,
    ];
    pub const SHEET_2: [Self; 4] = [
        Self::DookWarDance,
        Self::BiteCarry,
        Self::SleepySploot,
        Self::StartledSkid,
    ];
}

/// The 4 dynamic motion-sheet showcase states rendered in `05_ferret_motion_sheet.png`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FerretMotionPose {
    DiagonalTrot,
    HalfBoundGallop,
    BellySlide,
    UnderwaterTorpedo,
}

impl FerretMotionPose {
    pub const ALL: [Self; 4] = [
        Self::DiagonalTrot,
        Self::HalfBoundGallop,
        Self::BellySlide,
        Self::UnderwaterTorpedo,
    ];
}

/// Stateful procedural animator producing smoothly blended [`FerretPose`] frames.
#[derive(Debug, Clone)]
pub struct FerretAnimator {
    time_secs: f32,
    gait_phase: f32,
    swim_phase: f32,
    idle_secs: f32,
    prev_calm_idle: bool,
    sploot_blend: f32,
    startle_timer: f32,
    air_flip_timer: f32,
    prev_air_flipped: bool,
    prev_hspeed: f32,
    secondary: SecondaryMotionState,
    current_pose: FerretPose,
}

impl Default for FerretAnimator {
    fn default() -> Self {
        Self::new()
    }
}

impl FerretAnimator {
    pub fn new() -> Self {
        Self {
            time_secs: 0.0,
            gait_phase: 0.0,
            swim_phase: 0.0,
            idle_secs: 0.0,
            prev_calm_idle: false,
            sploot_blend: 0.0,
            startle_timer: 0.0,
            air_flip_timer: 0.0,
            prev_air_flipped: false,
            prev_hspeed: 0.0,
            secondary: SecondaryMotionState::new(),
            current_pose: FerretPose::rest(),
        }
    }

    /// Current wet-fur helical shake intensity in `[0.0, 1.0]` (`0.0` when not shaking off).
    pub fn shake_amp(&self) -> f32 {
        self.secondary.shake_amp()
    }

    /// Advance the procedural animation & expression simulation by `dt` seconds and return
    /// the current smoothly blended [`FerretPose`].
    pub fn step(&mut self, dt: f32, input: FerretAnimInput) -> FerretPose {
        self.step_inner(dt, input, None)
    }

    /// Advance the procedural animation & expression simulation by `dt` seconds, layering any
    /// active additive [`FerretStoryAnimState`] clip cleanly atop locomotion and secondary motion.
    pub fn step_with_story(
        &mut self,
        dt: f32,
        input: FerretAnimInput,
        story_anim: &FerretStoryAnimState,
    ) -> FerretPose {
        self.step_inner(dt, input, Some(story_anim))
    }

    fn step_inner(
        &mut self,
        dt: f32,
        input: FerretAnimInput,
        story_anim: Option<&FerretStoryAnimState>,
    ) -> FerretPose {
        let dt = finite_or(dt, 1.0 / 60.0).clamp(0.0005, 0.05);
        let hspeed = finite_or(input.horiz_speed_mps, 0.0).max(0.0);
        self.time_secs += dt;

        // Detect hard sprint braking -> brief startled skid-stop.
        let decel = (self.prev_hspeed - hspeed) / dt;
        if input.just_startled || (input.on_floor && self.prev_hspeed > 8.4 && decel > 28.0) {
            self.startle_timer = STARTLE_DURATION_SECS;
        }
        self.prev_hspeed = hspeed;
        self.startle_timer = (self.startle_timer - dt).max(0.0);

        // Detect double-jump air flip trigger.
        if input.air_flipped && !self.prev_air_flipped {
            self.air_flip_timer = AIR_FLIP_DURATION_SECS;
        }
        if input.on_floor || input.in_water {
            self.air_flip_timer = 0.0;
        } else {
            self.air_flip_timer = (self.air_flip_timer - dt).max(0.0);
        }
        self.prev_air_flipped = input.air_flipped;

        // Wet-fur shake-off lifecycle (cancelled immediately by jump/attack/sprint/etc.).
        self.secondary.step_shake(dt, input);

        // Advance continuous gait & swim phases.
        let gallop_t = smoothstep(GALLOP_BLEND_START_MPS, GALLOP_BLEND_END_MPS, hspeed);
        if hspeed > IDLE_SPEED_THRESHOLD_MPS && input.on_floor && !input.in_water && !input.is_sliding
        {
            let cadence = if input.is_crouching {
                7.2 + hspeed * 0.72
            } else if input.has_skates {
                (5.4 + hspeed * 0.58) * 0.68
            } else {
                lerp(6.8 + hspeed * 1.25, 10.2 + hspeed * 0.55, gallop_t)
            };
            self.gait_phase = (self.gait_phase + dt * cadence).rem_euclid(2.0 * TAU);
        }
        if input.in_water {
            let base_swim_rate = if input.is_underwater {
                if input.is_swim_boosting { 15.5 } else { 11.8 }
            } else {
                9.5
            };
            let speed_swim_gain = if input.is_swim_boosting { 0.68 } else { 0.45 };
            self.swim_phase = (self.swim_phase
                + dt * (base_swim_rate + hspeed * speed_swim_gain))
                .rem_euclid(2.0 * TAU);
        }

        // Calm idle tracking drives personality micro-behaviors before the 7.5 s sleepy sploot.
        let is_calm_idle = input.on_floor
            && !input.in_water
            && !input.is_crouching
            && !input.is_sliding
            && !input.is_grabbing
            && !input.is_mounted
            && hspeed < IDLE_SPEED_THRESHOLD_MPS
            && input.attack_timer_secs <= 0.0
            && input.dook_timer_secs <= 0.0
            && self.startle_timer <= 0.0
            && self.secondary.shake_amp() <= 0.01;
        if is_calm_idle {
            self.idle_secs += dt;
        } else {
            self.idle_secs = 0.0;
        }
        let target_sploot = if self.idle_secs > IDLE_SPLOOT_DELAY_SECS {
            1.0
        } else {
            0.0
        };
        let sploot_rate = if target_sploot > self.sploot_blend {
            1.4
        } else {
            7.5
        };
        self.sploot_blend += (target_sploot - self.sploot_blend) * (1.0 - (-sploot_rate * dt).exp());

        // Update 2nd-order damped springs, slope alignment, blink, ear twitches, and eye gaze.
        let (blink_val, ear_twitch_l, ear_twitch_r) =
            self.secondary
                .step_all(dt, input, is_calm_idle, self.prev_calm_idle);
        self.prev_calm_idle = is_calm_idle;

        let gaze = self.secondary.gaze_current;
        let turn_curve = self.secondary.turn_curve;
        let micro = if is_calm_idle {
            sample_idle_micro_behaviors(self.idle_secs, self.secondary.idle_side_sign)
        } else {
            secondary::IdleMicroSample::default()
        };

        // Synthesize target pose for the dominant locomotion / action state.
        let mut target = if input.dook_timer_secs > 0.0 {
            build_dook_pose(self.time_secs, input.dook_timer_secs)
        } else if input.attack_timer_secs > 0.0 {
            build_attack_playbow_pose(self.time_secs, input.attack_timer_secs)
        } else if input.in_water {
            if input.is_underwater {
                build_underwater_swim_pose(
                    self.swim_phase,
                    hspeed,
                    input.swim_pitch_rad,
                    input.is_swim_boosting,
                    gaze,
                )
            } else {
                build_swim_pose(self.swim_phase, hspeed)
            }
        } else if input.is_mounted {
            match input.mount.kind {
                FerretMountKind::GenericSeated => {
                    build_generic_seated_pose(hspeed, input.mount, self.time_secs)
                }
                FerretMountKind::TrickScooter | FerretMountKind::BmxBike => {
                    build_trick_ride_pose(input.mount, self.time_secs)
                }
            }
        } else if !input.on_floor {
            build_airborne_pose(self.time_secs, self.air_flip_timer, turn_curve, gaze, input)
        } else if self.startle_timer > 0.0 && hspeed < 6.0 {
            let s = (self.startle_timer / STARTLE_DURATION_SECS).clamp(0.0, 1.0);
            let mut p = build_startled_skid_pose(self.time_secs);
            if s < 0.35 {
                let stand = build_idle_pose(self.time_secs, gaze, micro);
                p.blend_toward(&stand, 1.0 - s / 0.35);
            }
            p
        } else if input.is_sliding {
            build_belly_slide_pose(self.time_secs, hspeed, turn_curve)
        } else if input.is_crouching {
            build_sneak_pose(self.time_secs, self.gait_phase, hspeed)
        } else if hspeed > IDLE_SPEED_THRESHOLD_MPS && input.has_skates {
            build_skating_pose(self.gait_phase, hspeed, turn_curve, gaze)
        } else if hspeed > IDLE_SPEED_THRESHOLD_MPS {
            build_run_pose(self.gait_phase, hspeed, gallop_t, input.is_sprinting, gaze)
        } else {
            let mut idle = build_idle_pose(self.time_secs, gaze, micro);
            if self.sploot_blend > 0.005 {
                let sploot = build_sleepy_sploot_pose(self.time_secs);
                idle.blend_toward(&sploot, self.sploot_blend);
            }
            idle
        };

        // Layer Bite/Carry expression & jaw clamp whenever holding a prop/NPC in mouth.
        if input.is_grabbing {
            apply_bite_carry_overlay(&mut target, self.time_secs);
        }

        // Layer slope alignment, 2nd-order spring secondary motion, wet shake-off, blinking.
        self.secondary
            .apply_to_pose(&mut target, blink_val, ear_twitch_l, ear_twitch_r, input);
        let story_active = story_anim.is_some_and(|s| s.active().is_some());
        if let Some(story) = story_anim
            && story_active
        {
            let mut face = target.face;
            story.apply_additive(&mut target, &mut face);
            target.face = face;
        }
        apply_jaw_and_tongue_bones(&mut target);

        let is_trick_mount =
            input.is_mounted && input.mount.kind != FerretMountKind::GenericSeated;
        let blend_speed = if input.dook_timer_secs > 0.0
            || input.attack_timer_secs > 0.0
            || self.secondary.shake_amp() > 0.1
            || story_active
        {
            22.0
        } else if is_trick_mount {
            MOUNT_TRICK_BLEND_SPEED
        } else if !input.on_floor {
            16.0
        } else {
            14.0
        };
        self.current_pose
            .blend_toward(&target, 1.0 - (-blend_speed * dt).exp());
        self.current_pose
    }
}

// ---------------------------------------------------------------------------
// Shared Pure-Rust Math & Facial Helpers
// ---------------------------------------------------------------------------

/// Overlay the determined squinted `> <` bite expression onto any running/standing pose.
pub(super) fn apply_bite_carry_overlay(pose: &mut FerretPose, t: f32) {
    pose.face.upper_lid_close = 0.94;
    pose.face.lower_lid_raise = 0.94;
    pose.face.lid_anger_tilt = 0.80;
    pose.face.brow_lift = -0.38;
    pose.face.brow_furrow = 1.0;
    pose.face.jaw_open = 0.24;
    pose.face.tongue_blep = 0.0;
    pose.face.whisker_twitch_rad = (t * 14.0).sin() * 0.03 - 0.04;
    pose.face.smile_seam_weight = 0.0;
}

/// Drive `Jaw` and `Tongue` bones directly from `face.jaw_open` and `face.tongue_blep`.
pub(super) fn apply_jaw_and_tongue_bones(pose: &mut FerretPose) {
    let open = pose.face.jaw_open.clamp(0.0, 1.0);
    // Hinge jaw smoothly at the cheeks instead of dropping vertically below the muzzle.
    pose.set_offset(FerretBone::Jaw, [0.0, -0.003 * open, 0.002 * open]);
    pose.set_euler(FerretBone::Jaw, [open * 0.58, 0.0, 0.0]);

    let blep = pose.face.tongue_blep.clamp(0.0, 1.0);
    if blep > 0.01 {
        // Protrude tongue softly out over lower lip and curl its tip gently down!
        pose.set_offset(FerretBone::Tongue, [0.0, -0.002 * blep, 0.034 * blep]);
        pose.set_euler(FerretBone::Tongue, [0.22 * blep, 0.0, 0.0]);
        pose.set_scale(
            FerretBone::Tongue,
            [1.0 + 0.08 * blep, 1.0, 1.0 + 0.28 * blep],
        );
    } else if open > 0.15 {
        // Seat pink tongue neatly inside the curved lower jaw cup while open.
        pose.set_offset(FerretBone::Tongue, [0.0, 0.002, 0.008 * open]);
        pose.set_euler(FerretBone::Tongue, [0.12, 0.0, 0.0]);
        pose.set_scale(FerretBone::Tongue, [1.0, 1.0, 1.05]);
    } else {
        // Tucked neatly inside closed mouth so it never clips through chin or smile seam.
        pose.set_offset(FerretBone::Tongue, [0.0, -0.005, -0.020]);
        pose.set_euler(FerretBone::Tongue, [0.0, 0.0, 0.0]);
        pose.set_scale(FerretBone::Tongue, [0.78, 0.78, 0.76]);
    }
}

pub(super) fn leg_bones(is_front: bool, is_left: bool) -> (FerretBone, FerretBone, FerretBone) {
    match (is_front, is_left) {
        (true, true) => (
            FerretBone::FrontUpperL,
            FerretBone::FrontLowerL,
            FerretBone::FrontPawL,
        ),
        (true, false) => (
            FerretBone::FrontUpperR,
            FerretBone::FrontLowerR,
            FerretBone::FrontPawR,
        ),
        (false, true) => (
            FerretBone::RearUpperL,
            FerretBone::RearLowerL,
            FerretBone::RearPawL,
        ),
        (false, false) => (
            FerretBone::RearUpperR,
            FerretBone::RearLowerR,
            FerretBone::RearPawR,
        ),
    }
}

#[inline]
pub(super) fn finite_or(value: f32, fallback: f32) -> f32 {
    if value.is_finite() { value } else { fallback }
}

#[inline]
pub(super) fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

#[inline]
pub(super) fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0).max(1e-5)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
pub(super) fn vec_add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[inline]
pub(super) fn vec_sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
pub(super) fn vec_scale(a: [f32; 3], s: f32) -> [f32; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}

#[inline]
pub(super) fn vec_dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
pub(super) fn vec_cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[inline]
pub(super) fn vec_len(a: [f32; 3]) -> f32 {
    vec_dot(a, a).sqrt()
}

#[inline]
pub(super) fn vec_normalize(a: [f32; 3]) -> [f32; 3] {
    let len = vec_len(a);
    if len <= 1e-6 {
        [0.0, 1.0, 0.0]
    } else {
        vec_scale(a, 1.0 / len)
    }
}

#[inline]
pub(super) fn quat_conj(q: Quat) -> Quat {
    Quat {
        x: -q.x,
        y: -q.y,
        z: -q.z,
        w: q.w,
    }
}

pub(super) fn quat_from_two_vectors(from: [f32; 3], to: [f32; 3]) -> Quat {
    let f = vec_normalize(from);
    let t = vec_normalize(to);
    let d = vec_dot(f, t);
    if d > 0.999_999 {
        return Quat::IDENTITY;
    }
    if d < -0.999_999 {
        let axis_hint = if f[0].abs() < 0.9 {
            [1.0, 0.0, 0.0]
        } else {
            [0.0, 1.0, 0.0]
        };
        let axis = vec_normalize(vec_cross(f, axis_hint));
        return Quat {
            x: axis[0],
            y: axis[1],
            z: axis[2],
            w: 0.0,
        }
        .normalized();
    }
    let c = vec_cross(f, t);
    Quat {
        x: c[0],
        y: c[1],
        z: c[2],
        w: 1.0 + d,
    }
    .normalized()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::ferret::animation::mount_ik::{
        BMX_CRANK_CENTER_LOCAL_M, BMX_CRANK_RADIUS_M, BMX_GRIP_L_M, BMX_GRIP_R_M, BMX_PEDAL_X_M,
        PLAYBOW_ELBOW_Y_M, SCOOTER_DECK_PAW_L_M, SCOOTER_DECK_PAW_R_M, SCOOTER_GRIP_L_M,
        SCOOTER_GRIP_R_M, SCOOTER_HEADTUBE_PIVOT_Z_M, rotate_point_around_y_pivot,
    };
    use crate::player::ferret::animation::secondary::Spring2;
    use crate::player::ferret::skeleton::BONE_COUNT;
    use std::f32::consts::PI;

    fn dist(a: [f32; 3], b: [f32; 3]) -> f32 {
        let dx = a[0] - b[0];
        let dy = a[1] - b[1];
        let dz = a[2] - b[2];
        (dx * dx + dy * dy + dz * dz).sqrt()
    }

    fn assert_all_finite(fk: &[[f32; 3]; BONE_COUNT]) {
        for (i, p) in fk.iter().enumerate() {
            assert!(
                p[0].is_finite() && p[1].is_finite() && p[2].is_finite(),
                "Bone {i} has non-finite position {p:?}"
            );
        }
    }

    #[test]
    fn all_eight_showcase_poses_produce_finite_fk_and_distinct_expressions() {
        let mut all = Vec::new();
        all.extend_from_slice(&FerretShowcasePose::SHEET_1);
        all.extend_from_slice(&FerretShowcasePose::SHEET_2);

        for kind in all {
            let pose = build_showcase_pose(kind, 1.25);
            let fk = pose.compute_world_positions();
            assert_all_finite(&fk);
        }

        let sneak = build_showcase_pose(FerretShowcasePose::SneakProwl, 0.0);
        assert!(sneak.face.brow_furrow > 0.7 && sneak.face.upper_lid_close > 0.3);

        let bite = build_showcase_pose(FerretShowcasePose::BiteCarry, 0.0);
        assert!(bite.face.upper_lid_close > 0.9 && bite.face.lower_lid_raise > 0.9);

        let sploot = build_showcase_pose(FerretShowcasePose::SleepySploot, 0.0);
        assert!(sploot.face.tongue_blep > 0.9 && sploot.face.upper_lid_close > 0.55);

        let startled = build_showcase_pose(FerretShowcasePose::StartledSkid, 0.0);
        assert!(startled.face.iris_scale < 0.65 && startled.face.jaw_open > 0.5);
    }

    #[test]
    fn grounded_showcase_poses_plant_paws_and_fix_tail_sploot_and_playbow() {
        // CuriousStand, SneakProwl, BiteCarry, StartledSkid keep all 4 paws flush on Y = 0.0!
        for kind in [
            FerretShowcasePose::CuriousStand,
            FerretShowcasePose::SneakProwl,
            FerretShowcasePose::BiteCarry,
            FerretShowcasePose::StartledSkid,
        ] {
            let pose = build_showcase_pose(kind, 0.35);
            let fk = pose.compute_world_positions();
            for paw in [
                FerretBone::FrontPawL,
                FerretBone::FrontPawR,
                FerretBone::RearPawL,
                FerretBone::RearPawR,
            ] {
                let y = fk[paw.idx()][1];
                assert!(
                    (y - PAW_SOLE_OFFSET_M).abs() <= 0.015,
                    "{kind:?} {} y={y:.4} expected ~{PAW_SOLE_OFFSET_M:.3}",
                    paw.name()
                );
            }
        }

        // BiteCarry front elbows must stay cleanly above floor plane (>= 0.055 m so loft clears Y = 0.0).
        let bite_fk = build_showcase_pose(FerretShowcasePose::BiteCarry, 0.35).compute_world_positions();
        for lo in [FerretBone::FrontLowerL, FerretBone::FrontLowerR] {
            assert!(
                bite_fk[lo.idx()][1] >= 0.055,
                "BiteCarry {} dipped low: y={:.4}",
                lo.name(),
                bite_fk[lo.idx()][1]
            );
        }

        // SneakProwl truly crouches belly-low compared to CuriousStand.
        let stand_fk = build_showcase_pose(FerretShowcasePose::CuriousStand, 0.0).compute_world_positions();
        let sneak_fk = build_showcase_pose(FerretShowcasePose::SneakProwl, 0.0).compute_world_positions();
        assert!(
            sneak_fk[FerretBone::Pelvis.idx()][1] < stand_fk[FerretBone::Pelvis.idx()][1] - 0.055,
            "SneakProwl pelvis should sit significantly lower than CuriousStand"
        );

        // PlayBow forearms rest ON TOP of Y = 0.0 (never clipped below!) and rear paws grounded.
        let bow_fk = build_showcase_pose(FerretShowcasePose::PlayBow, 0.35).compute_world_positions();
        for lo in [FerretBone::FrontLowerL, FerretBone::FrontLowerR] {
            assert!(
                bow_fk[lo.idx()][1] >= PLAYBOW_ELBOW_Y_M - 0.006,
                "PlayBow {} clipped low: y={:.4}",
                lo.name(),
                bow_fk[lo.idx()][1]
            );
        }
        for paw in [
            FerretBone::FrontPawL,
            FerretBone::FrontPawR,
            FerretBone::RearPawL,
            FerretBone::RearPawR,
        ] {
            assert!(
                bow_fk[paw.idx()][1] >= PAW_SOLE_OFFSET_M - 0.012
                    && bow_fk[paw.idx()][1] <= PAW_SOLE_OFFSET_M + 0.020,
                "PlayBow {} y={:.4}",
                paw.name(),
                bow_fk[paw.idx()][1]
            );
        }

        // DookWarDance and StartledSkid apply tamed tail scale ONLY at Tail0 (no cone compounding).
        let dook = build_showcase_pose(FerretShowcasePose::DookWarDance, 0.2);
        assert_eq!(dook.scale[FerretBone::Tail0.idx()], [1.12, 1.12, 1.03]);
        assert_eq!(dook.scale[FerretBone::Tail1.idx()], [1.0, 1.0, 1.0]);
        assert_eq!(dook.scale[FerretBone::Tail3.idx()], [1.0, 1.0, 1.0]);

        let skid = build_showcase_pose(FerretShowcasePose::StartledSkid, 0.2);
        assert_eq!(skid.scale[FerretBone::Tail0.idx()], [1.10, 1.10, 1.02]);
        assert_eq!(skid.scale[FerretBone::Tail1.idx()], [1.0, 1.0, 1.0]);
        assert_eq!(skid.scale[FerretBone::Tail3.idx()], [1.0, 1.0, 1.0]);

        // SleepySploot tucks front paws forward near chin instead of airplane wings.
        let sploot_fk = build_showcase_pose(FerretShowcasePose::SleepySploot, 0.35).compute_world_positions();
        assert!(
            sploot_fk[FerretBone::FrontPawL.idx()][0] < 0.145,
            "sploot FL={:?}",
            sploot_fk[FerretBone::FrontPawL.idx()]
        );
        assert!(
            sploot_fk[FerretBone::FrontPawR.idx()][0] > -0.145,
            "sploot FR={:?}",
            sploot_fk[FerretBone::FrontPawR.idx()]
        );
        assert!(
            sploot_fk[FerretBone::FrontPawL.idx()][2]
                > sploot_fk[FerretBone::FrontUpperL.idx()][2] + 0.12,
            "sploot FL={:?} vs upper={:?}",
            sploot_fk[FerretBone::FrontPawL.idx()],
            sploot_fk[FerretBone::FrontUpperL.idx()]
        );
    }

    #[test]
    fn animator_transitions_smoothly_across_locomotion_actions_and_idle_sploot() {
        let mut anim = FerretAnimator::new();

        for _ in 0..540 {
            anim.step(
                1.0 / 60.0,
                FerretAnimInput {
                    on_floor: true,
                    ..Default::default()
                },
            );
        }
        assert!(
            anim.current_pose.face.tongue_blep > 0.5,
            "Long calm idle should transition into sleepy sploot with blep tongue"
        );

        for _ in 0..45 {
            anim.step(
                1.0 / 60.0,
                FerretAnimInput {
                    horiz_speed_mps: 16.0,
                    on_floor: true,
                    is_sprinting: true,
                    turn_rate_rad_s: 2.0,
                    ..Default::default()
                },
            );
        }
        assert!(anim.current_pose.face.tongue_blep < 0.1);
        assert!(anim.current_pose.face.jaw_open > 0.45);

        let brake_pose = anim.step(
            1.0 / 60.0,
            FerretAnimInput {
                horiz_speed_mps: 0.5,
                on_floor: true,
                ..Default::default()
            },
        );
        assert!(
            anim.startle_timer > 0.0,
            "Sudden hard brake should trigger startle timer"
        );
        let _ = brake_pose.compute_world_positions();
    }

    #[test]
    fn new_locomotion_states_slide_skate_glider_and_motion_sheet_are_distinct() {
        let mut anim = FerretAnimator::new();
        for kind in FerretMotionPose::ALL {
            let p = build_motion_showcase_pose(kind, 0.35);
            assert_all_finite(&p.compute_world_positions());
        }

        // Belly slide lowers pelvis and beams ecstatic grin.
        let mut slide_pose = FerretPose::rest();
        for _ in 0..30 {
            slide_pose = anim.step(
                1.0 / 60.0,
                FerretAnimInput {
                    horiz_speed_mps: 12.0,
                    turn_rate_rad_s: 2.2,
                    on_floor: true,
                    is_sliding: true,
                    ..Default::default()
                },
            );
        }
        let slide_fk = slide_pose.compute_world_positions();
        assert_all_finite(&slide_fk);
        assert!(slide_fk[FerretBone::Pelvis.idx()][1] < 0.18);
        assert!(
            slide_fk[FerretBone::FrontPawL.idx()][2]
                > slide_fk[FerretBone::FrontUpperL.idx()][2] + 0.12,
            "BellySlide front paws should glide forward like a penguin slide (FL={:?} vs upper={:?})",
            slide_fk[FerretBone::FrontPawL.idx()],
            slide_fk[FerretBone::FrontUpperL.idx()]
        );
        assert!(slide_pose.face.jaw_open > 0.55);

        // Underwater otter-torpedo stays streamlined horizontally (no sharp vertical neck kink).
        let torpedo_fk =
            build_motion_showcase_pose(FerretMotionPose::UnderwaterTorpedo, 0.42)
                .compute_world_positions();
        let head_above_chest =
            torpedo_fk[FerretBone::Head.idx()][1] - torpedo_fk[FerretBone::Chest.idx()][1];
        assert!(
            head_above_chest < 0.18,
            "UnderwaterTorpedo head should streamline nearly level with chest (delta_y={head_above_chest:.4})"
        );

        // Roller-skating banks and lifts inner paw on sharp carve!
        let mut skate_pose = FerretPose::rest();
        for _ in 0..30 {
            skate_pose = anim.step(
                1.0 / 60.0,
                FerretAnimInput {
                    horiz_speed_mps: 11.0,
                    turn_rate_rad_s: 3.0,
                    on_floor: true,
                    has_skates: true,
                    ..Default::default()
                },
            );
        }
        let skate_fk = skate_pose.compute_world_positions();
        assert_all_finite(&skate_fk);
        assert!(
            skate_fk[FerretBone::RearPawL.idx()][1] > skate_fk[FerretBone::RearPawR.idx()][1] + 0.025,
            "Carving left on skates should lift inner left rear paw"
        );

        // Glider spreads limbs wide horizontally (distinct from jetpack hover).
        let mut glider_pose = FerretPose::rest();
        for _ in 0..30 {
            glider_pose = anim.step(
                1.0 / 60.0,
                FerretAnimInput {
                    horiz_speed_mps: 9.0,
                    vert_vel_mps: -2.0,
                    on_floor: false,
                    glider_active: true,
                    ..Default::default()
                },
            );
        }
        let glider_fk = glider_pose.compute_world_positions();
        assert_all_finite(&glider_fk);
        assert!(
            (glider_fk[FerretBone::FrontPawL.idx()][0] - glider_fk[FerretBone::FrontPawR.idx()][0])
                > 0.42,
            "Glider should spread front paws wide like a flying squirrel"
        );
    }

    #[test]
    fn wet_shake_triggers_decays_and_cancels_on_jump_attack_or_sprint() {
        let mut anim = FerretAnimator::new();
        assert_eq!(anim.shake_amp(), 0.0);

        // Exit water onto dry ground -> shake starts immediately!
        anim.step(
            1.0 / 60.0,
            FerretAnimInput {
                on_floor: true,
                just_exited_water: true,
                ..Default::default()
            },
        );
        assert!(anim.shake_amp() > 0.0);

        // Mid-shake amplitude peaks near 1.0.
        for _ in 0..10 {
            anim.step(
                1.0 / 60.0,
                FerretAnimInput {
                    on_floor: true,
                    ..Default::default()
                },
            );
        }
        assert!(anim.shake_amp() > 0.9);

        // Let shake run its full ~0.65 s duration -> decays cleanly to 0.0.
        for _ in 0..45 {
            anim.step(
                1.0 / 60.0,
                FerretAnimInput {
                    on_floor: true,
                    ..Default::default()
                },
            );
        }
        assert_eq!(anim.shake_amp(), 0.0);

        // Jump, attack, and sprint each cancel shake immediately!
        for cancel_input in [
            FerretAnimInput {
                on_floor: false,
                vert_vel_mps: 6.0,
                ..Default::default()
            },
            FerretAnimInput {
                on_floor: true,
                attack_timer_secs: 0.25,
                ..Default::default()
            },
            FerretAnimInput {
                on_floor: true,
                is_sprinting: true,
                ..Default::default()
            },
        ] {
            anim.step(
                1.0 / 60.0,
                FerretAnimInput {
                    on_floor: true,
                    just_exited_water: true,
                    ..Default::default()
                },
            );
            assert!(anim.shake_amp() > 0.0);
            anim.step(1.0 / 60.0, cancel_input);
            assert_eq!(anim.shake_amp(), 0.0);
        }
    }

    #[test]
    fn slope_alignment_clamps_and_idle_micro_behaviors_fire_before_sploot() {
        let mut anim = FerretAnimator::new();
        for _ in 0..60 {
            anim.step(
                1.0 / 60.0,
                FerretAnimInput {
                    on_floor: true,
                    slope_pitch_rad: 5.0,
                    slope_roll_rad: -5.0,
                    ..Default::default()
                },
            );
        }
        assert!((anim.secondary.slope_pitch_rad - MAX_SLOPE_ALIGN_RAD).abs() < 0.02);
        assert!((anim.secondary.slope_roll_rad + MAX_SLOPE_ALIGN_RAD).abs() < 0.02);

        // Check micro-behavior sequence before 7.5 s sploot (double-sniff peaks at 1.18 s & 1.80 s).
        let sniff = secondary::sample_idle_micro_behaviors(1.18, 1.0);
        assert!(sniff.whisker_perk_rad > 0.0, "sniff={sniff:?}");
        let cock = secondary::sample_idle_micro_behaviors(3.3, 1.0);
        assert!(cock.pelvis_shift_x_m.abs() > 0.01 && cock.head_roll_rad.abs() > 0.15);
        let saccade = secondary::sample_idle_micro_behaviors(4.55, 1.0);
        assert!(saccade.eye_lead_yaw_rad.abs() > saccade.head_yaw_rad.abs());
        let swish = secondary::sample_idle_micro_behaviors(6.3, 1.0);
        assert!(swish.tail_swish_rad.abs() > 0.05, "swish={swish:?}");
    }

    #[test]
    fn second_order_spring_is_stable_bounded_and_nan_safe() {
        let mut sp = Spring2::default();
        sp.add_impulse(f32::NAN, 5.0);
        assert_eq!(sp.vel, 0.0);
        for _ in 0..120 {
            let v = sp.step(0.5, 180.0, 14.0, 0.05, -0.6, 0.6);
            assert!(v.is_finite() && (-0.6..=0.6).contains(&v));
        }
        assert!((sp.value - 0.5).abs() < 0.01);
        let v_nan = sp.step(f32::INFINITY, f32::NAN, -1.0, f32::NAN, -0.6, 0.6);
        assert!(v_nan.is_finite());
    }

    #[test]
    fn scooter_neutral_riding_locks_paws_on_grips_and_deck() {
        let mut pose = build_trick_ride_pose(
            FerretMountPoseInput {
                kind: FerretMountKind::TrickScooter,
                speed_mps: 8.0,
                ..Default::default()
            },
            0.0,
        );
        apply_jaw_and_tongue_bones(&mut pose);
        let fk = pose.compute_world_positions();
        assert_all_finite(&fk);

        assert!(dist(fk[FerretBone::FrontPawL.idx()], SCOOTER_GRIP_L_M) <= 0.055);
        assert!(dist(fk[FerretBone::FrontPawR.idx()], SCOOTER_GRIP_R_M) <= 0.055);
        assert!(dist(fk[FerretBone::RearPawL.idx()], SCOOTER_DECK_PAW_L_M) <= 0.055);
        assert!(dist(fk[FerretBone::RearPawR.idx()], SCOOTER_DECK_PAW_R_M) <= 0.055);
    }

    #[test]
    fn bmx_riding_tracks_grips_and_all_four_crank_phases() {
        for phase in [0.0_f32, PI * 0.5, PI, PI * 1.5] {
            let mut pose = build_trick_ride_pose(
                FerretMountPoseInput {
                    kind: FerretMountKind::BmxBike,
                    speed_mps: 10.0,
                    crank_spin_rad: phase,
                    ..Default::default()
                },
                0.0,
            );
            apply_jaw_and_tongue_bones(&mut pose);
            let fk = pose.compute_world_positions();
            assert_all_finite(&fk);

            let (s, c) = phase.sin_cos();
            let pedal_l = [
                BMX_PEDAL_X_M,
                BMX_CRANK_CENTER_LOCAL_M[1] + BMX_CRANK_RADIUS_M * s,
                BMX_CRANK_CENTER_LOCAL_M[2] + BMX_CRANK_RADIUS_M * c,
            ];
            let pedal_r = [
                -BMX_PEDAL_X_M,
                BMX_CRANK_CENTER_LOCAL_M[1] - BMX_CRANK_RADIUS_M * s,
                BMX_CRANK_CENTER_LOCAL_M[2] - BMX_CRANK_RADIUS_M * c,
            ];

            assert!(dist(fk[FerretBone::FrontPawL.idx()], BMX_GRIP_L_M) <= 0.055);
            assert!(dist(fk[FerretBone::FrontPawR.idx()], BMX_GRIP_R_M) <= 0.055);
            assert!(dist(fk[FerretBone::RearPawL.idx()], pedal_l) <= 0.055);
            assert!(dist(fk[FerretBone::RearPawR.idx()], pedal_r) <= 0.055);
        }
    }

    #[test]
    fn superman_locks_front_paws_and_extends_rear_legs_behind() {
        for (kind, grip_l, grip_r) in [
            (FerretMountKind::TrickScooter, SCOOTER_GRIP_L_M, SCOOTER_GRIP_R_M),
            (FerretMountKind::BmxBike, BMX_GRIP_L_M, BMX_GRIP_R_M),
        ] {
            let pose = build_trick_ride_pose(
                FerretMountPoseInput {
                    kind,
                    speed_mps: 12.0,
                    in_air: true,
                    superman_active: true,
                    ..Default::default()
                },
                0.2,
            );
            let fk = pose.compute_world_positions();
            assert_all_finite(&fk);
            assert!(dist(fk[FerretBone::FrontPawL.idx()], grip_l) <= 0.055);
            assert!(dist(fk[FerretBone::FrontPawR.idx()], grip_r) <= 0.055);
            assert!(fk[FerretBone::RearPawL.idx()][2] < -0.45);
            assert!(fk[FerretBone::RearPawR.idx()][2] < -0.45);
        }
    }

    #[test]
    fn tailwhip_lifts_rear_paws_high_clear_of_deck() {
        for kind in [FerretMountKind::TrickScooter, FerretMountKind::BmxBike] {
            let pose = build_trick_ride_pose(
                FerretMountPoseInput {
                    kind,
                    speed_mps: 10.0,
                    in_air: true,
                    tailwhip_active: true,
                    ..Default::default()
                },
                0.3,
            );
            let fk = pose.compute_world_positions();
            assert_all_finite(&fk);
            assert!(fk[FerretBone::RearPawL.idx()][1] > 0.18);
            assert!(fk[FerretBone::RearPawR.idx()][1] > 0.18);
        }
    }

    #[test]
    fn no_hander_throws_front_paws_wide_above_grips() {
        for (kind, grip_y) in [
            (FerretMountKind::TrickScooter, SCOOTER_GRIP_L_M[1]),
            (FerretMountKind::BmxBike, BMX_GRIP_L_M[1]),
        ] {
            let pose = build_trick_ride_pose(
                FerretMountPoseInput {
                    kind,
                    speed_mps: 11.0,
                    in_air: true,
                    no_hander_active: true,
                    ..Default::default()
                },
                0.4,
            );
            let fk = pose.compute_world_positions();
            assert_all_finite(&fk);
            let fl = fk[FerretBone::FrontPawL.idx()];
            let fr = fk[FerretBone::FrontPawR.idx()];
            assert!(fl[0].abs() > 0.25 && fl[1] > grip_y);
            assert!(fr[0].abs() > 0.25 && fr[1] > grip_y);
        }
    }

    #[test]
    fn mount_inputs_handle_nan_and_barspin_clears_grips() {
        let barspin = build_trick_ride_pose(
            FerretMountPoseInput {
                kind: FerretMountKind::TrickScooter,
                speed_mps: 11.0,
                in_air: true,
                barspin_active: true,
                ..Default::default()
            },
            0.25,
        );
        let bfk = barspin.compute_world_positions();
        assert_all_finite(&bfk);
        assert!(dist(bfk[FerretBone::FrontPawL.idx()], SCOOTER_GRIP_L_M) >= 0.08);
        assert!(dist(bfk[FerretBone::FrontPawR.idx()], SCOOTER_GRIP_R_M) >= 0.08);

        let mut anim = FerretAnimator::new();
        for _ in 0..30 {
            let pose = anim.step(
                1.0 / 60.0,
                FerretAnimInput {
                    horiz_speed_mps: 12.0,
                    is_mounted: true,
                    mount: FerretMountPoseInput {
                        kind: FerretMountKind::TrickScooter,
                        speed_mps: f32::NAN,
                        steer: f32::INFINITY,
                        handlebar_yaw_rad: f32::NAN,
                        crank_spin_rad: f32::NEG_INFINITY,
                        hop_charge: f32::NAN,
                        in_air: true,
                        barspin_active: true,
                        ..Default::default()
                    },
                    ..Default::default()
                },
            );
            assert_all_finite(&pose.compute_world_positions());
        }
    }

    #[test]
    fn handlebar_yaw_and_hop_charge_keep_paws_locked() {
        let yaw = 0.45_f32;
        let turned = build_trick_ride_pose(
            FerretMountPoseInput {
                kind: FerretMountKind::TrickScooter,
                speed_mps: 8.0,
                handlebar_yaw_rad: yaw,
                ..Default::default()
            },
            0.0,
        );
        let tfk = turned.compute_world_positions();
        let expected_l =
            rotate_point_around_y_pivot(SCOOTER_GRIP_L_M, SCOOTER_HEADTUBE_PIVOT_Z_M, yaw);
        let expected_r =
            rotate_point_around_y_pivot(SCOOTER_GRIP_R_M, SCOOTER_HEADTUBE_PIVOT_Z_M, yaw);
        assert!(dist(tfk[FerretBone::FrontPawL.idx()], expected_l) <= 0.055);
        assert!(dist(tfk[FerretBone::FrontPawR.idx()], expected_r) <= 0.055);

        let crouched = build_trick_ride_pose(
            FerretMountPoseInput {
                kind: FerretMountKind::TrickScooter,
                speed_mps: 8.0,
                hop_charge: 1.0,
                ..Default::default()
            },
            0.0,
        );
        let cfk = crouched.compute_world_positions();
        assert!((cfk[FerretBone::Pelvis.idx()][1] - 0.14).abs() < 0.01);
        assert!(dist(cfk[FerretBone::FrontPawL.idx()], SCOOTER_GRIP_L_M) <= 0.055);
        assert!(dist(cfk[FerretBone::RearPawL.idx()], SCOOTER_DECK_PAW_L_M) <= 0.055);
    }

    #[test]
    fn swim_and_underwater_otter_torpedo_poses_are_finite_and_pitch_accurately() {
        let mut anim = FerretAnimator::new();
        let cases = [
            (false, 0.0_f32, false, "surface"),
            (true, -0.65_f32, false, "diving"),
            (true, 0.65_f32, false, "ascending"),
            (true, 0.15_f32, true, "boost"),
        ];
        let mut dive_head_y = 0.0_f32;
        let mut ascend_head_y = 0.0_f32;

        for (is_underwater, pitch, boost, label) in cases {
            let mut last = FerretPose::rest();
            for _ in 0..24 {
                last = anim.step(
                    1.0 / 60.0,
                    FerretAnimInput {
                        horiz_speed_mps: if boost { 14.0 } else { 7.5 },
                        on_floor: false,
                        in_water: true,
                        is_underwater,
                        swim_pitch_rad: pitch,
                        is_swim_boosting: boost,
                        ..Default::default()
                    },
                );
            }
            let fk = last.compute_world_positions();
            assert_all_finite(&fk);
            let head_rel_y = fk[FerretBone::Head.idx()][1] - fk[FerretBone::Pelvis.idx()][1];
            if label == "diving" {
                dive_head_y = head_rel_y;
            } else if label == "ascending" {
                ascend_head_y = head_rel_y;
            }
            if boost {
                assert!(last.face.brow_furrow > 0.4 && last.face.jaw_open < 0.05);
            }
        }
        assert!(ascend_head_y > dive_head_y);

        let nan_pose = anim.step(
            1.0 / 60.0,
            FerretAnimInput {
                in_water: true,
                is_underwater: true,
                swim_pitch_rad: f32::NAN,
                ..Default::default()
            },
        );
        assert_all_finite(&nan_pose.compute_world_positions());
    }

    #[test]
    fn locomotion_and_swim_poses_are_continuous_across_phase_wraps() {
        let max_pose_delta = |a: &FerretPose, b: &FerretPose| -> (f32, f32) {
            let mut max_pos = 0.0_f32;
            let mut max_rot = 0.0_f32;
            for i in 0..a.delta_pos_m.len() {
                for k in 0..3 {
                    max_pos = max_pos.max((a.delta_pos_m[i][k] - b.delta_pos_m[i][k]).abs());
                }
                let qa = a.rot[i];
                let qb = b.rot[i];
                let dot = (qa.x * qb.x + qa.y * qb.y + qa.z * qb.z + qa.w * qb.w)
                    .abs()
                    .clamp(0.0, 1.0);
                max_rot = max_rot.max(2.0 * dot.acos());
            }
            (max_pos, max_rot)
        };

        let eps = 1.0e-3_f32;
        let bound_boundaries = [
            0.38 * TAU,
            TAU,
            1.38 * TAU,
            2.0 * TAU,
        ];
        for b in bound_boundaries {
            let p0 = locomotion::build_half_bound_pose((b - eps).rem_euclid(2.0 * TAU), 15.2, true, [0.0, 0.0]);
            let p1 = locomotion::build_half_bound_pose((b + eps).rem_euclid(2.0 * TAU), 15.2, true, [0.0, 0.0]);
            let (dp, dr) = max_pose_delta(&p0, &p1);
            assert!(dp < 0.01 && dr < 0.08, "half-bound discontinuity at {b}: dp={dp} dr={dr}");
        }

        for b in [TAU, 2.0 * TAU] {
            let r0 = locomotion::build_run_pose((b - eps).rem_euclid(2.0 * TAU), 12.0, 0.85, true, [0.0, 0.0]);
            let r1 = locomotion::build_run_pose((b + eps).rem_euclid(2.0 * TAU), 12.0, 0.85, true, [0.0, 0.0]);
            let (dp, dr) = max_pose_delta(&r0, &r1);
            assert!(dp < 0.01 && dr < 0.08, "run discontinuity at {b}: dp={dp} dr={dr}");

            let s0 = locomotion::build_skating_pose((b - eps).rem_euclid(2.0 * TAU), 18.0, 0.15, [0.0, 0.0]);
            let s1 = locomotion::build_skating_pose((b + eps).rem_euclid(2.0 * TAU), 18.0, 0.15, [0.0, 0.0]);
            let (dp, dr) = max_pose_delta(&s0, &s1);
            assert!(dp < 0.01 && dr < 0.08, "skate discontinuity at {b}: dp={dp} dr={dr}");

            let w0 = locomotion::build_swim_pose((b - eps).rem_euclid(2.0 * TAU), 8.0);
            let w1 = locomotion::build_swim_pose((b + eps).rem_euclid(2.0 * TAU), 8.0);
            let (dp, dr) = max_pose_delta(&w0, &w1);
            assert!(dp < 0.01 && dr < 0.08, "swim discontinuity at {b}: dp={dp} dr={dr}");

            let u0 = locomotion::build_underwater_swim_pose((b - eps).rem_euclid(2.0 * TAU), 9.0, 0.1, true, [0.0, 0.0]);
            let u1 = locomotion::build_underwater_swim_pose((b + eps).rem_euclid(2.0 * TAU), 9.0, 0.1, true, [0.0, 0.0]);
            let (dp, dr) = max_pose_delta(&u0, &u1);
            assert!(dp < 0.01 && dr < 0.08, "underwater swim discontinuity at {b}: dp={dp} dr={dr}");
        }
    }
}
