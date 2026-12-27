//! Locomotion and action pose builders for Frizzy Foe's 26-bone ferret rig.
//!
//! Covers IK-grounded idle (with personality micro-behaviors), 4-beat diagonal trot with
//! stance-vs-swing foot planting, asymmetric mustelid half-bound gallop, belly-slide,
//! roller-skating carve, spread-eagle glider hover, sneak prowl, dook war-dance hops,
//! play-bow attack lunges, airborne flips/jetpack, surface swim, and underwater otter-torpedo.

use crate::player::ferret::animation::mount_ik::{GroundPawTargets, solve_all_ground_paws_ik};
use crate::player::ferret::animation::secondary::IdleMicroSample;
use crate::player::ferret::animation::showcase::{
    build_bounding_leap_pose, build_dook_war_dance_pose, build_play_bow_pose,
    build_sneak_prowl_pose,
};
use crate::player::ferret::animation::{
    AIR_FLIP_DURATION_SECS, FerretAnimInput, IDLE_SPEED_THRESHOLD_MPS, MAX_UNDERWATER_PITCH_RAD,
    PAW_SOLE_OFFSET_M, finite_or, leg_bones, lerp,
};
use crate::player::ferret::skeleton::{FerretBone, FerretFacePose, FerretPose, Quat};
use std::f32::consts::{PI, TAU};

/// Alert breathing idle pose with micro-behavior overlays and IK-grounded paws flush on `Y = 0.0`.
pub(super) fn build_idle_pose(
    time_secs: f32,
    gaze_current: [f32; 2],
    micro: IdleMicroSample,
) -> FerretPose {
    let breath = (time_secs * 2.6).sin();
    let look_yaw = (time_secs * 0.65).sin() * 0.14 + (time_secs * 0.27).cos() * 0.06;
    let head_tilt = (time_secs * 0.52 + 0.7).sin() * 0.09;

    let mut p = FerretPose::rest();
    p.set_offset(
        FerretBone::Pelvis,
        [micro.pelvis_shift_x_m, breath * 0.004, 0.0],
    );
    p.set_euler(FerretBone::SpineMid, [-0.04 + breath * 0.02, 0.0, 0.0]);
    p.set_euler(
        FerretBone::Chest,
        [0.03 - breath * 0.015, look_yaw * 0.20 + micro.head_yaw_rad * 0.16, 0.0],
    );
    p.set_scale(
        FerretBone::Chest,
        [1.0 + breath * 0.018, 1.0 + breath * 0.015, 1.0],
    );
    p.set_euler(
        FerretBone::Neck,
        [
            -0.08 + micro.head_pitch_rad * 0.45,
            look_yaw * 0.32 + micro.head_yaw_rad * 0.35,
            head_tilt * 0.35 + micro.head_roll_rad * 0.35,
        ],
    );
    p.set_euler(
        FerretBone::Head,
        [
            0.04 + micro.head_pitch_rad * 0.65,
            look_yaw * 0.52 + micro.head_yaw_rad * 0.65,
            head_tilt + micro.head_roll_rad * 0.75,
        ],
    );
    if micro.ear_perk_rad.abs() > 1e-4 {
        p.set_euler(FerretBone::EarL, [micro.ear_perk_rad, 0.0, -micro.ear_perk_rad * 0.4]);
        p.set_euler(FerretBone::EarR, [micro.ear_perk_rad, 0.0, micro.ear_perk_rad * 0.4]);
    }

    // Grounded paws via 2-bone IK so weight shifts keep soles locked on Y = 0.0.
    solve_all_ground_paws_ik(&mut p, GroundPawTargets::default());

    let wag = (time_secs * 2.4).sin() * 0.12 + micro.tail_swish_rad;
    p.set_euler(FerretBone::Tail0, [0.08, wag, 0.0]);
    p.set_euler(
        FerretBone::Tail1,
        [0.12, (time_secs * 2.4 - 0.5).sin() * 0.16 + micro.tail_swish_rad * 1.15, 0.0],
    );
    p.set_euler(
        FerretBone::Tail2,
        [0.14, (time_secs * 2.4 - 1.0).sin() * 0.20 + micro.tail_swish_rad * 1.30, 0.0],
    );
    p.set_euler(
        FerretBone::Tail3,
        [0.14, (time_secs * 2.4 - 1.5).sin() * 0.22 + micro.tail_swish_rad * 1.45, 0.0],
    );

    let eye_yaw = if micro.eye_lead_yaw_rad.abs() > 1e-4 {
        (gaze_current[0] + micro.eye_lead_yaw_rad).clamp(-0.36, 0.36)
    } else {
        gaze_current[0]
    };
    p.face = FerretFacePose {
        upper_lid_close: 0.03,
        lower_lid_raise: 0.04,
        lid_anger_tilt: 0.0,
        brow_lift: 0.12 + micro.brow_lift_add,
        brow_furrow: 0.0,
        iris_scale: 1.0,
        eye_look_rad: [eye_yaw, gaze_current[1]],
        jaw_open: 0.0,
        tongue_blep: 0.0,
        whisker_twitch_rad: (time_secs * 5.2).sin() * 0.025 + micro.whisker_perk_rad,
        smile_seam_weight: 1.0,
    };
    p
}

/// Crisp 4-beat diagonal trot using IK stance-vs-swing foot planting on `Y = 0.0`.
pub(super) fn build_trot_pose(
    gait_phase: f32,
    hspeed: f32,
    gaze_current: [f32; 2],
) -> FerretPose {
    let ph = gait_phase;
    let speed_amp = (hspeed / 7.5).clamp(0.32, 1.05);
    let stride_m = 0.105 * speed_amp;
    let lift_m = 0.068 * speed_amp;

    let mut trot = FerretPose::rest();
    let bob = (ph * 2.0).sin().abs() * 0.018 * speed_amp;
    trot.set_offset(FerretBone::Pelvis, [0.0, -0.012 + bob, 0.0]);
    trot.set_euler(
        FerretBone::Pelvis,
        [0.03, ph.sin() * 0.10 * speed_amp, ph.cos() * 0.055],
    );
    trot.set_euler(
        FerretBone::SpineMid,
        [-0.04, -ph.sin() * 0.14 * speed_amp, 0.0],
    );
    trot.set_euler(
        FerretBone::Chest,
        [0.04, ph.sin() * 0.11 * speed_amp, -ph.cos() * 0.055],
    );
    trot.set_euler(FerretBone::Neck, [-0.07, -ph.sin() * 0.08 * speed_amp, 0.0]);
    trot.set_euler(FerretBone::Head, [0.04, -ph.sin() * 0.04 * speed_amp, 0.0]);

    // 4-beat diagonal pairs: (FrontL, RearR) near ph, (FrontR, RearL) near ph + PI.
    let fl = sample_ik_foot(FerretBone::FrontPawL.rest_world_pos_m(), ph, stride_m, lift_m);
    let rr = sample_ik_foot(FerretBone::RearPawR.rest_world_pos_m(), ph + 0.22, stride_m, lift_m);
    let fr = sample_ik_foot(FerretBone::FrontPawR.rest_world_pos_m(), ph + PI, stride_m, lift_m);
    let rl = sample_ik_foot(
        FerretBone::RearPawL.rest_world_pos_m(),
        ph + PI + 0.22,
        stride_m,
        lift_m,
    );

    solve_all_ground_paws_ik(
        &mut trot,
        GroundPawTargets {
            front_l: fl.0,
            front_r: fr.0,
            rear_l: rl.0,
            rear_r: rr.0,
            front_rot_l: fl.1,
            front_rot_r: fr.1,
            rear_rot_l: rl.1,
            rear_rot_r: rr.1,
        },
    );

    apply_tail_wave(&mut trot, ph, 0.10, 0.18, 0.16);
    trot.face = FerretFacePose {
        upper_lid_close: 0.02,
        lower_lid_raise: 0.08,
        brow_lift: 0.14,
        eye_look_rad: gaze_current,
        jaw_open: if hspeed > 4.2 { 0.26 } else { 0.0 },
        smile_seam_weight: if hspeed > 4.2 { 0.0 } else { 1.0 },
        ..FerretFacePose::default()
    };
    trot
}

/// Authentic asymmetric mustelid half-bound gallop:
/// snappy spine-hunch gather -> explosive hind push-off -> stretched aerial flight with
/// staggered front paw reach, wind-swept ears, and stabilized forward gaze.
pub(super) fn build_half_bound_pose(
    gait_phase: f32,
    hspeed: f32,
    is_sprinting: bool,
    gaze_current: [f32; 2],
) -> FerretPose {
    let speed_amp = (hspeed / 12.0).clamp(0.45, 1.15);
    // Continuous 4π-periodic warp (2 gait cycles per wrap) so both `sin/cos(warped)` and
    // `apply_tail_wave`'s `warped * 0.5` stay smooth across u = 0.38 and cycle boundaries.
    let cycles = gait_phase.rem_euclid(2.0 * TAU) / TAU;
    let cycle_idx = cycles.floor();
    let u = cycles - cycle_idx;
    let warped = cycle_idx * TAU
        + if u < 0.38 {
            let g = u / 0.38;
            PI + g * PI // gather half (c < 0, tucked arched spine)
        } else {
            let f = (u - 0.38) / 0.62;
            TAU + f * PI // flight/extension half (c > 0)
        };
    // `ext > 0` = extended aerial stretch; `ext < 0` = gathered arched spine coil.
    let ext = (warped - PI * 0.5).cos();
    let push = warped.sin();

    let mut bound = FerretPose::rest();
    let air_lift = (ext * 0.5 + 0.5).powf(1.35) * 0.115 * speed_amp;
    let pel_pitch = 0.15 - ext * 0.30;
    let mid_pitch = -0.10 + ext * 0.44;
    let chest_pitch = -0.06 + ext * 0.25;
    let neck_pitch = 0.04 - ext * 0.20;
    // Stabilized forward gaze: head counter-rotates against summed torso+neck pitch!
    let torso_sum = pel_pitch + mid_pitch + chest_pitch + neck_pitch;
    let head_pitch = (-torso_sum * 0.85 - 0.04).clamp(-0.55, 0.45);

    bound.set_offset(FerretBone::Pelvis, [0.0, air_lift - 0.018, push * 0.025]);
    bound.set_euler(FerretBone::Pelvis, [pel_pitch, 0.0, 0.0]);
    bound.set_euler(FerretBone::SpineMid, [mid_pitch, 0.0, 0.0]);
    bound.set_euler(FerretBone::Chest, [chest_pitch, 0.0, 0.0]);
    bound.set_euler(FerretBone::Neck, [neck_pitch, 0.0, 0.0]);
    bound.set_euler(FerretBone::Head, [head_pitch, 0.0, 0.0]);

    // Wind-swept ears hugging head in sprint flight.
    bound.set_euler(FerretBone::EarL, [-0.22, -0.16, 0.14]);
    bound.set_euler(FerretBone::EarR, [-0.22, 0.16, -0.14]);

    // Staggered front paw reach (~0.38 rad lead) and explosive hind push-off (~0.24 rad stagger).
    apply_bound_leg(&mut bound, true, true, warped);
    apply_bound_leg(&mut bound, true, false, warped + 0.38);
    apply_bound_leg(&mut bound, false, true, warped + PI);
    apply_bound_leg(&mut bound, false, false, warped + PI + 0.24);

    // Clamp stance-phase paws cleanly so feet plant onto Y = 0.0 rather than piercing the ground.
    let fk = bound.compute_world_positions();
    let min_paw_y = [
        fk[FerretBone::FrontPawL.idx()][1],
        fk[FerretBone::FrontPawR.idx()][1],
        fk[FerretBone::RearPawL.idx()][1],
        fk[FerretBone::RearPawR.idx()][1],
    ]
    .into_iter()
    .fold(f32::INFINITY, f32::min);
    if min_paw_y < PAW_SOLE_OFFSET_M {
        bound.delta_pos_m[FerretBone::Pelvis.idx()][1] += PAW_SOLE_OFFSET_M - min_paw_y;
    }

    apply_tail_wave(&mut bound, warped, -0.05, 0.25, 0.18);
    bound.face = FerretFacePose {
        upper_lid_close: 0.0,
        lower_lid_raise: 0.12,
        lid_anger_tilt: 0.0,
        brow_lift: 0.24,
        brow_furrow: 0.0,
        iris_scale: 1.0,
        eye_look_rad: gaze_current,
        jaw_open: if is_sprinting { 0.86 } else { 0.68 },
        tongue_blep: 0.0,
        whisker_twitch_rad: -0.07,
        smile_seam_weight: 0.0,
    };
    bound
}

/// Blend diagonal trot into mustelid half-bound gallop seamlessly with speed.
pub(super) fn build_run_pose(
    gait_phase: f32,
    hspeed: f32,
    gallop_t: f32,
    is_sprinting: bool,
    gaze_current: [f32; 2],
) -> FerretPose {
    let mut trot = build_trot_pose(gait_phase, hspeed, gaze_current);
    if gallop_t <= 0.005 {
        return trot;
    }
    let bound = build_half_bound_pose(gait_phase, hspeed, is_sprinting, gaze_current);
    trot.blend_toward(&bound, gallop_t);
    trot
}

/// Belly-low sneaky prowl with IK-grounded stance/swing paws creep-stepping cleanly on `Y = 0.0`.
pub(super) fn build_sneak_pose(time_secs: f32, gait_phase: f32, hspeed: f32) -> FerretPose {
    let mut p = build_sneak_prowl_pose(time_secs);
    if hspeed > IDLE_SPEED_THRESHOLD_MPS {
        let ph = gait_phase;
        let amp = (hspeed / 6.5).clamp(0.35, 1.0);
        p.set_euler(FerretBone::SpineMid, [-0.08, ph.sin() * 0.12 * amp, 0.0]);
        p.set_euler(FerretBone::Chest, [0.12, -ph.sin() * 0.10 * amp, 0.0]);

        let stride_m = 0.072 * amp;
        let lift_m = 0.036 * amp;
        let fl = sample_ik_foot([0.132, PAW_SOLE_OFFSET_M, 0.255], ph, stride_m, lift_m);
        let fr = sample_ik_foot([-0.132, PAW_SOLE_OFFSET_M, 0.255], ph + PI, stride_m, lift_m);
        let rl = sample_ik_foot(
            [0.138, PAW_SOLE_OFFSET_M, -0.240],
            ph + PI + 0.26,
            stride_m,
            lift_m,
        );
        let rr = sample_ik_foot([0.138 * -1.0, PAW_SOLE_OFFSET_M, -0.240], ph + 0.26, stride_m, lift_m);
        solve_all_ground_paws_ik(
            &mut p,
            GroundPawTargets {
                front_l: fl.0,
                front_r: fr.0,
                rear_l: rl.0,
                rear_r: rr.0,
                front_rot_l: fl.1,
                front_rot_r: fr.1,
                rear_rot_l: rl.1,
                rear_rot_r: rr.1,
            },
        );
    }
    p
}

/// Aerodynamic penguin/otter belly slide with steering rudder tail and ecstatic grin!
pub(super) fn build_belly_slide_pose(
    time_secs: f32,
    hspeed: f32,
    turn_curve: f32,
) -> FerretPose {
    let speed_t = (hspeed / 16.0).clamp(0.0, 1.0);
    let shimmer = (time_secs * 18.0).sin() * 0.014;
    let tc = turn_curve.clamp(-0.42, 0.42);

    let mut p = FerretPose::rest();
    // Slinky flat toboggan belly skimming right along Y = 0.0 with streamlined forward gaze.
    p.set_offset(FerretBone::Pelvis, [0.0, -0.112, 0.0]);
    p.set_scale(FerretBone::Pelvis, [1.06, 0.88, 1.05]);
    p.set_euler(FerretBone::Pelvis, [-0.02, 0.0, -tc * 0.50]);
    p.set_euler(FerretBone::SpineMid, [-0.04, -tc * 0.25, shimmer]);
    p.set_euler(FerretBone::Chest, [-0.06, -tc * 0.20, -shimmer]);
    p.set_euler(FerretBone::Neck, [0.34, tc * 0.15, 0.0]);
    p.set_euler(FerretBone::Head, [-0.36, tc * 0.22, -tc * 0.18]);

    // Ears swept sleekly back in the slipstream!
    p.set_euler(FerretBone::EarL, [-0.34, -0.22, 0.20]);
    p.set_euler(FerretBone::EarR, [-0.34, 0.22, -0.20]);

    // Front arms gliding forward and slightly outward like a penguin belly-slide (-X = forward).
    p.set_euler(FerretBone::FrontUpperL, [-1.24, 0.22, 0.44]);
    p.set_euler(FerretBone::FrontLowerL, [0.16, 0.0, 0.0]);
    p.set_euler(FerretBone::FrontPawL, [0.24, 0.0, 0.0]);
    p.set_euler(FerretBone::FrontUpperR, [-1.24, -0.22, -0.44]);
    p.set_euler(FerretBone::FrontLowerR, [0.16, 0.0, 0.0]);
    p.set_euler(FerretBone::FrontPawR, [0.24, 0.0, 0.0]);

    // Hind legs streamlined straight back behind the rump like an otter torpedo!
    p.set_euler(FerretBone::RearUpperL, [1.28, -0.08, 0.16]);
    p.set_euler(FerretBone::RearLowerL, [-0.10, 0.0, 0.0]);
    p.set_euler(FerretBone::RearPawL, [0.55, 0.0, 0.0]);
    p.set_euler(FerretBone::RearUpperR, [1.28, 0.08, -0.16]);
    p.set_euler(FerretBone::RearLowerR, [-0.10, 0.0, 0.0]);
    p.set_euler(FerretBone::RearPawR, [0.55, 0.0, 0.0]);

    // Rudder tail streaming flat behind and sweeping strongly into turns!
    let rudder_yaw = -tc * 1.45;
    let tip_flutter = (time_secs * 14.0).sin() * 0.08 * (0.4 + speed_t * 0.6);
    p.set_euler(FerretBone::Tail0, [-0.22, rudder_yaw * 0.35 + tip_flutter, 0.0]);
    p.set_euler(FerretBone::Tail1, [-0.16, rudder_yaw * 0.55 - tip_flutter, 0.0]);
    p.set_euler(FerretBone::Tail2, [-0.10, rudder_yaw * 0.72 + tip_flutter, 0.0]);
    p.set_euler(FerretBone::Tail3, [0.0, rudder_yaw * 0.90, 0.0]);

    p.face = FerretFacePose {
        upper_lid_close: 0.0,
        lower_lid_raise: 0.16,
        brow_lift: 0.28,
        jaw_open: 0.78,
        whisker_twitch_rad: -0.09,
        smile_seam_weight: 0.0,
        ..FerretFacePose::default()
    };
    p
}

/// Rhythmic push-glide roller-skating pose with deep carve banking and lifted inner paw!
pub(super) fn build_skating_pose(
    gait_phase: f32,
    hspeed: f32,
    turn_curve: f32,
    gaze_current: [f32; 2],
) -> FerretPose {
    let speed_t = (hspeed / 14.0).clamp(0.35, 1.15);
    let ph = gait_phase;
    let (s, c) = ph.sin_cos();
    let tc = turn_curve.clamp(-0.42, 0.42);
    let carve_abs = (tc.abs() / 0.30).clamp(0.0, 1.0);
    // Turning left (`tc > 0`): inner left paw lifts off during a deep carve!
    let lift_left_carve = (tc / 0.25).clamp(0.0, 1.0) * 0.065;
    let lift_right_carve = (-tc / 0.25).clamp(0.0, 1.0) * 0.065;

    let mut p = FerretPose::rest();
    let bank = -tc * 0.85 + s * 0.08 * speed_t;
    p.set_offset(FerretBone::Pelvis, [s * 0.028 * speed_t, -0.026 + c.abs() * 0.014, 0.0]);
    p.set_euler(FerretBone::Pelvis, [0.06, -s * 0.10, bank]);
    p.set_euler(FerretBone::SpineMid, [-0.04, s * 0.12, bank * 0.35]);
    p.set_euler(FerretBone::Chest, [0.08, s * 0.10, bank * 0.25]);
    p.set_euler(FerretBone::Neck, [-0.14, tc * 0.22, -bank * 0.25]);
    p.set_euler(FerretBone::Head, [0.02, tc * 0.28, -bank * 0.32]);

    p.set_euler(FerretBone::EarL, [-0.20 * speed_t, -0.14, 0.14]);
    p.set_euler(FerretBone::EarR, [-0.20 * speed_t, 0.14, -0.14]);

    // Push-glide strokes: alternate side-pushing strokes while the opposite foot glides smoothly.
    let push_l = s.max(0.0) * (1.0 - carve_abs * 0.45);
    let push_r = (-s).max(0.0) * (1.0 - carve_abs * 0.45);

    let targets = GroundPawTargets {
        front_l: [
            0.108 + push_l * 0.042,
            PAW_SOLE_OFFSET_M + lift_left_carve * 0.75 + push_l * 0.018,
            0.250 - push_l * 0.065,
        ],
        front_r: [
            -0.108 - push_r * 0.042,
            PAW_SOLE_OFFSET_M + lift_right_carve * 0.75 + push_r * 0.018,
            0.250 - push_r * 0.065,
        ],
        rear_l: [
            0.118 + push_l * 0.068,
            PAW_SOLE_OFFSET_M + lift_left_carve + push_l * 0.032,
            -0.235 - push_l * 0.085,
        ],
        rear_r: [
            -0.118 - push_r * 0.068,
            PAW_SOLE_OFFSET_M + lift_right_carve + push_r * 0.032,
            -0.235 - push_r * 0.085,
        ],
        front_rot_l: Quat::from_euler_yxz([0.0, push_l * 0.25, 0.0]),
        front_rot_r: Quat::from_euler_yxz([0.0, -push_r * 0.25, 0.0]),
        rear_rot_l: Quat::from_euler_yxz([0.0, push_l * 0.30, 0.0]),
        rear_rot_r: Quat::from_euler_yxz([0.0, -push_r * 0.30, 0.0]),
    };
    solve_all_ground_paws_ik(&mut p, targets);

    apply_tail_wave(&mut p, ph, 0.06, 0.14, 0.28 * speed_t);
    p.face = FerretFacePose {
        upper_lid_close: 0.0,
        lower_lid_raise: 0.12,
        brow_lift: 0.22,
        eye_look_rad: gaze_current,
        jaw_open: 0.44 + speed_t * 0.30,
        whisker_twitch_rad: -0.06,
        smile_seam_weight: 0.0,
        ..FerretFacePose::default()
    };
    p
}

/// Spread-eagle flying-squirrel glider hover pose (`glider_active`).
pub(super) fn build_glider_pose(
    time_secs: f32,
    turn_curve: f32,
    gaze_current: [f32; 2],
) -> FerretPose {
    let shimmer = (time_secs * 9.0).sin() * 0.04;
    let tc = turn_curve.clamp(-0.42, 0.42);

    let mut p = FerretPose::rest();
    p.set_offset(FerretBone::Pelvis, [0.0, 0.10, 0.0]);
    p.set_scale(FerretBone::Pelvis, [1.06, 0.90, 1.04]);
    p.set_euler(FerretBone::Pelvis, [0.08, 0.0, -tc * 0.65 + shimmer]);
    p.set_euler(FerretBone::SpineMid, [-0.06, 0.0, -tc * 0.15]);
    p.set_euler(FerretBone::Chest, [-0.08, 0.0, -tc * 0.12]);
    p.set_euler(FerretBone::Neck, [-0.14, tc * 0.18, 0.0]);
    p.set_euler(FerretBone::Head, [0.10, tc * 0.22, tc * 0.20]);

    p.set_euler(FerretBone::EarL, [-0.20, -0.14, 0.22]);
    p.set_euler(FerretBone::EarR, [-0.20, 0.14, -0.22]);

    // Front and rear limbs splayed wide like a soaring flying squirrel!
    p.set_euler(FerretBone::FrontUpperL, [-0.85, 0.42, 1.08 + shimmer]);
    p.set_euler(FerretBone::FrontLowerL, [0.12, 0.0, 0.0]);
    p.set_euler(FerretBone::FrontPawL, [0.10, 0.0, 0.0]);
    p.set_euler(FerretBone::FrontUpperR, [-0.85, -0.42, -1.08 - shimmer]);
    p.set_euler(FerretBone::FrontLowerR, [0.12, 0.0, 0.0]);
    p.set_euler(FerretBone::FrontPawR, [0.10, 0.0, 0.0]);

    p.set_euler(FerretBone::RearUpperL, [0.88, -0.34, 0.98 - shimmer]);
    p.set_euler(FerretBone::RearLowerL, [-0.10, 0.0, 0.0]);
    p.set_euler(FerretBone::RearPawL, [0.15, 0.0, 0.0]);
    p.set_euler(FerretBone::RearUpperR, [0.88, 0.34, -0.98 + shimmer]);
    p.set_euler(FerretBone::RearLowerR, [-0.10, 0.0, 0.0]);
    p.set_euler(FerretBone::RearPawR, [0.15, 0.0, 0.0]);

    // Flat streaming rudder tail balancing the glide.
    p.set_euler(FerretBone::Tail0, [-0.16, -tc * 0.75 + shimmer, 0.0]);
    p.set_euler(FerretBone::Tail1, [-0.10, -tc * 0.55 - shimmer, 0.0]);
    p.set_euler(FerretBone::Tail2, [-0.06, -tc * 0.45, 0.0]);
    p.set_euler(FerretBone::Tail3, [0.02, -tc * 0.35, 0.0]);

    p.face = FerretFacePose {
        upper_lid_close: 0.0,
        lower_lid_raise: 0.14,
        brow_lift: 0.28,
        eye_look_rad: gaze_current,
        jaw_open: 0.72,
        whisker_twitch_rad: -0.06,
        smile_seam_weight: 0.0,
        ..FerretFacePose::default()
    };
    p
}

pub(super) fn build_dook_pose(time_secs: f32, dook_timer: f32) -> FerretPose {
    let hop_phase = (0.55 - dook_timer).max(0.0) * 18.0;
    let hop_wave = hop_phase.sin().abs();
    let twist = (hop_phase * 0.85).cos();
    let mut p = build_dook_war_dance_pose(time_secs);
    p.set_offset(FerretBone::Pelvis, [twist * 0.035, 0.12 + hop_wave * 0.22, 0.0]);
    p.set_euler(FerretBone::Pelvis, [-0.18, twist * 0.28, twist * 0.24]);
    p.set_euler(FerretBone::SpineMid, [0.46, -twist * 0.22, -twist * 0.16]);
    p.set_euler(FerretBone::Chest, [0.22, twist * 0.25, twist * 0.22]);
    p.set_euler(FerretBone::Head, [-0.36, -twist * 0.24, -twist * 0.18]);
    p
}

pub(super) fn build_attack_playbow_pose(time_secs: f32, attack_timer: f32) -> FerretPose {
    let progress = (1.0 - attack_timer / 0.34).clamp(0.0, 1.0);
    let mut bow = build_play_bow_pose(time_secs);
    if progress > 0.35 {
        let lunge = ((progress - 0.35) / 0.65 * PI).sin();
        bow.set_offset(FerretBone::Pelvis, [0.0, 0.04 * lunge, 0.08 * lunge]);
        bow.set_euler(
            FerretBone::Chest,
            [0.15 - 0.35 * lunge, -0.32 * lunge, 0.15 * lunge],
        );
        bow.set_euler(FerretBone::Head, [-0.18, 0.25 * lunge, 0.0]);
        bow.set_euler(FerretBone::FrontUpperR, [-1.05 * lunge, 0.0, -0.35 * lunge]);
        bow.set_euler(FerretBone::FrontLowerR, [0.45 * lunge, 0.0, 0.0]);
    }
    bow
}

pub(super) fn build_airborne_pose(
    time_secs: f32,
    air_flip_timer: f32,
    turn_curve: f32,
    gaze_current: [f32; 2],
    input: FerretAnimInput,
) -> FerretPose {
    if input.glider_active {
        return build_glider_pose(time_secs, turn_curve, gaze_current);
    }

    let mut p = build_bounding_leap_pose(time_secs);
    let vy_norm = (finite_or(input.vert_vel_mps, 0.0) / 11.0).clamp(-1.0, 1.0);
    if air_flip_timer > 0.0 {
        let frac = 1.0 - (air_flip_timer / AIR_FLIP_DURATION_SECS).clamp(0.0, 1.0);
        let flip_angle = frac * TAU;
        p.set_offset(FerretBone::Pelvis, [0.0, 0.06, 0.0]);
        p.set_euler(FerretBone::Pelvis, [flip_angle, 0.0, 0.0]);
        p.set_euler(FerretBone::SpineMid, [0.42, 0.0, 0.0]);
        p.set_euler(FerretBone::Chest, [0.25, 0.0, 0.0]);
        p.set_euler(FerretBone::FrontUpperL, [0.85, 0.0, 0.18]);
        p.set_euler(FerretBone::FrontUpperR, [0.85, 0.0, -0.18]);
        p.set_euler(FerretBone::RearUpperL, [-0.75, 0.0, 0.14]);
        p.set_euler(FerretBone::RearUpperR, [-0.75, 0.0, -0.14]);
        p.face.jaw_open = 0.92;
        p.face.brow_lift = 0.35;
    } else if input.jetpack_active {
        let wobble = (time_secs * 18.0).sin() * 0.08;
        p.set_euler(FerretBone::Pelvis, [-0.32, 0.0, wobble]);
        p.set_euler(FerretBone::SpineMid, [-0.10, 0.0, 0.0]);
        p.set_euler(FerretBone::Chest, [-0.14, 0.0, -wobble]);
        p.set_euler(FerretBone::Head, [0.22, 0.0, 0.0]);
        p.face.jaw_open = 0.85;
        p.face.brow_lift = 0.30;
    } else {
        p.set_euler(FerretBone::Pelvis, [-vy_norm * 0.28, 0.0, 0.0]);
        if vy_norm < -0.15 {
            let fall = (-vy_norm).clamp(0.0, 1.0);
            p.set_euler(FerretBone::FrontUpperL, [-0.35 - fall * 0.45, 0.0, 0.15]);
            p.set_euler(FerretBone::FrontUpperR, [-0.35 - fall * 0.45, 0.0, -0.15]);
            p.set_euler(FerretBone::RearUpperL, [0.25 - fall * 0.45, 0.0, 0.12]);
            p.set_euler(FerretBone::RearUpperR, [0.25 - fall * 0.45, 0.0, -0.12]);
            if input.vert_vel_mps < -12.0 {
                p.face.iris_scale = 0.68;
                p.face.brow_lift = 0.50;
            }
        }
    }
    p
}

pub(super) fn build_swim_pose(swim_phase: f32, hspeed: f32) -> FerretPose {
    let ph = swim_phase;
    let mut p = FerretPose::rest();
    p.set_offset(FerretBone::Pelvis, [0.0, -0.05 + (ph * 0.5).sin() * 0.015, 0.0]);
    p.set_euler(FerretBone::Pelvis, [0.10, ph.sin() * 0.10, 0.0]);
    p.set_euler(FerretBone::SpineMid, [-0.06, -ph.sin() * 0.12, 0.0]);
    p.set_euler(FerretBone::Chest, [-0.14, ph.sin() * 0.08, 0.0]);
    p.set_euler(FerretBone::Neck, [-0.28, 0.0, 0.0]);
    p.set_euler(FerretBone::Head, [0.32, 0.0, 0.0]);

    let amp = (0.55 + hspeed * 0.04).clamp(0.5, 0.95);
    apply_leg_stride(&mut p, true, true, ph, 0.72 * amp, 0.90);
    apply_leg_stride(&mut p, true, false, ph + PI, 0.72 * amp, 0.90);
    apply_leg_stride(&mut p, false, true, ph + PI, 0.65 * amp, 0.85);
    apply_leg_stride(&mut p, false, false, ph, 0.65 * amp, 0.85);

    p.set_euler(FerretBone::Tail0, [-0.18, ph.sin() * 0.22, 0.0]);
    p.set_euler(FerretBone::Tail1, [-0.14, (ph - 0.6).sin() * 0.28, 0.0]);
    p.set_euler(FerretBone::Tail2, [-0.12, (ph - 1.2).sin() * 0.34, 0.0]);
    p.set_euler(FerretBone::Tail3, [-0.08, (ph - 1.8).sin() * 0.38, 0.0]);

    p.face = FerretFacePose {
        upper_lid_close: 0.05,
        lower_lid_raise: 0.10,
        brow_lift: 0.18,
        jaw_open: 0.22,
        smile_seam_weight: 0.0,
        ..FerretFacePose::default()
    };
    p
}

/// Sleek underwater otter-torpedo swim pose with 3D pitch tracking, tucked/sweeping forepaws,
/// rhythmic dolphin-kick hind legs, undulating spine/tail wave, and streamlined ears.
pub(super) fn build_underwater_swim_pose(
    swim_phase: f32,
    hspeed: f32,
    pitch_rad: f32,
    is_boosting: bool,
    gaze_current: [f32; 2],
) -> FerretPose {
    let ph = swim_phase;
    let pitch_clamped =
        finite_or(pitch_rad, 0.0).clamp(-MAX_UNDERWATER_PITCH_RAD, MAX_UNDERWATER_PITCH_RAD);
    let speed_norm = (finite_or(hspeed, 0.0).max(0.0) / 14.0).clamp(0.0, 1.0);
    let boost_t = if is_boosting { 1.0 } else { 0.0 };
    let wave_amp = lerp(0.12, 0.18, speed_norm) * lerp(1.0, 1.20, boost_t);

    let mut p = FerretPose::rest();
    let body_wave = ph.sin();
    // Streamlined horizontal otter-torpedo silhouette (cancel the upward rest-neck curve!).
    p.set_offset(FerretBone::Pelvis, [0.0, body_wave * 0.018, 0.0]);
    p.set_euler(
        FerretBone::Pelvis,
        [-pitch_clamped + (ph - 0.5).sin() * wave_amp * 0.35, body_wave * 0.05, 0.0],
    );
    p.set_euler(
        FerretBone::SpineMid,
        [ph.sin() * wave_amp * 0.70, -body_wave * 0.08, 0.0],
    );
    p.set_euler(
        FerretBone::Chest,
        [0.06 + (ph + 0.6).sin() * wave_amp * 0.50, body_wave * 0.06, 0.0],
    );
    p.set_euler(
        FerretBone::Neck,
        [0.92 + (ph + 1.1).sin() * wave_amp * 0.22, 0.0, 0.0],
    );
    p.set_euler(FerretBone::Head, [-0.88, 0.0, 0.0]);

    let ear_tuck = lerp(0.32, 0.48, boost_t);
    p.set_euler(FerretBone::EarL, [-ear_tuck, -0.24, 0.18]);
    p.set_euler(FerretBone::EarR, [-ear_tuck, 0.24, -0.18]);

    let tuck_back = lerp(0.95, 1.32, boost_t);
    let fin_sweep = ph.cos() * lerp(0.20, 0.10, boost_t);
    for (is_left, side) in [(true, 1.0_f32), (false, -1.0_f32)] {
        let (up, lo, paw) = leg_bones(true, is_left);
        p.set_euler(
            up,
            [tuck_back + fin_sweep, side * 0.08, side * lerp(0.16, 0.08, boost_t)],
        );
        p.set_euler(lo, [lerp(0.22, 0.12, boost_t), 0.0, 0.0]);
        p.set_euler(paw, [0.22, 0.0, 0.0]);
    }

    let kick = (ph - 0.8).sin() * lerp(0.45, 0.62, boost_t);
    for (is_left, side) in [(true, 1.0_f32), (false, -1.0_f32)] {
        let (up, lo, paw) = leg_bones(false, is_left);
        let lag_kick = if is_left {
            kick
        } else {
            (ph - 0.95).sin() * lerp(0.45, 0.62, boost_t)
        };
        p.set_euler(up, [0.95 + lag_kick * 0.65, 0.0, side * 0.06]);
        p.set_euler(lo, [0.25 + (-lag_kick).max(0.0) * 0.48, 0.0, 0.0]);
        p.set_euler(paw, [0.35 + lag_kick * 0.25, 0.0, 0.0]);
    }

    let tail_bones = [
        FerretBone::Tail0,
        FerretBone::Tail1,
        FerretBone::Tail2,
        FerretBone::Tail3,
    ];
    for (i, &tb) in tail_bones.iter().enumerate() {
        let lag = i as f32 * 0.65 + 1.1;
        let amp = lerp(0.24, 0.36, boost_t) + i as f32 * 0.05;
        p.set_euler(
            tb,
            [-0.08 + (ph - lag).sin() * amp, (ph * 0.5 - lag).cos() * 0.18, 0.0],
        );
    }

    p.face = FerretFacePose {
        upper_lid_close: lerp(0.14, 0.28, boost_t),
        lower_lid_raise: lerp(0.22, 0.34, boost_t),
        lid_anger_tilt: 0.22,
        brow_lift: 0.08,
        brow_furrow: lerp(0.32, 0.58, boost_t),
        iris_scale: 1.0,
        eye_look_rad: gaze_current,
        jaw_open: 0.0,
        tongue_blep: 0.0,
        whisker_twitch_rad: -0.09,
        smile_seam_weight: 1.0,
    };
    p
}

// ---------------------------------------------------------------------------
// Gait Foot Trajectory & Limb Helpers
// ---------------------------------------------------------------------------

/// Sample one stance-vs-swing foot target (`stance` slides flush at `Y = PAW_SOLE_OFFSET_M`).
fn sample_ik_foot(
    rest: [f32; 3],
    phase: f32,
    stride_m: f32,
    lift_m: f32,
) -> ([f32; 3], Quat) {
    let u = phase.rem_euclid(TAU) / TAU;
    if u < 0.5 {
        // Stance phase: foot planted flush on Y = 0.0 moving smoothly front -> back.
        let s = u * 2.0;
        let z = rest[2] + stride_m * (0.5 - s);
        ([rest[0], PAW_SOLE_OFFSET_M, z], Quat::IDENTITY)
    } else {
        // Swing phase: foot arches smoothly back -> front with natural wrist flex.
        let s = (u - 0.5) * 2.0;
        let z = rest[2] + stride_m * (-0.5 + s);
        let arch = (s * PI).sin();
        let pitch = arch * 0.30;
        (
            [rest[0], PAW_SOLE_OFFSET_M + arch * lift_m, z],
            Quat::from_euler_yxz([pitch, 0.0, 0.0]),
        )
    }
}

fn apply_leg_stride(
    pose: &mut FerretPose,
    is_front: bool,
    is_left: bool,
    phase: f32,
    swing_rad: f32,
    knee_bend: f32,
) {
    let (upper, lower, paw) = leg_bones(is_front, is_left);
    let (s, c) = phase.sin_cos();
    let lift = c.max(0.0);
    let upper_pitch = -s * swing_rad - lift * 0.16;
    let lower_pitch = if is_front {
        lift * knee_bend + 0.12
    } else {
        lift * knee_bend * 0.85 - s.max(0.0) * 0.20
    };
    let paw_pitch = -upper_pitch * 0.45 - lower_pitch * 0.50 + lift * 0.26;
    pose.set_euler(upper, [upper_pitch, 0.0, 0.0]);
    pose.set_euler(lower, [lower_pitch, 0.0, 0.0]);
    pose.set_euler(paw, [paw_pitch, 0.0, 0.0]);
}

fn apply_bound_leg(pose: &mut FerretPose, is_front: bool, is_left: bool, phase: f32) {
    let (upper, lower, paw) = leg_bones(is_front, is_left);
    let (s, c) = phase.sin_cos();
    let side = if is_left { 1.0 } else { -1.0 };
    if is_front {
        let up_x = -0.22 - c * 0.72;
        let lo_x = 0.25 + s.max(0.0) * 0.78;
        let pw_x = 0.24 - c * 0.20;
        pose.set_euler(upper, [up_x, 0.0, side * 0.08]);
        pose.set_euler(lower, [lo_x, 0.0, 0.0]);
        pose.set_euler(paw, [pw_x, 0.0, 0.0]);
    } else {
        let up_x = 0.14 - c * 0.78;
        let lo_x = 0.18 + (-s).max(0.0) * 0.72;
        let pw_x = 0.26 - c * 0.25;
        pose.set_euler(upper, [up_x, 0.0, side * 0.08]);
        pose.set_euler(lower, [lo_x, 0.0, 0.0]);
        pose.set_euler(paw, [pw_x, 0.0, 0.0]);
    }
}

pub(super) fn apply_tail_wave(
    pose: &mut FerretPose,
    phase: f32,
    base_pitch: f32,
    pitch_amp: f32,
    yaw_amp: f32,
) {
    let bones = [
        FerretBone::Tail0,
        FerretBone::Tail1,
        FerretBone::Tail2,
        FerretBone::Tail3,
    ];
    for (i, &b) in bones.iter().enumerate() {
        let lag = i as f32 * 0.62;
        let pitch = base_pitch + (phase - lag).sin() * pitch_amp;
        let yaw = (phase * 0.5 - lag).cos() * yaw_amp;
        pose.set_euler(b, [pitch, yaw, 0.0]);
    }
}
