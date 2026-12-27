//! Analytical two-bone limb IK, ground-contact paw solving, play-bow forearm placement,
//! and mounted trick scooter / BMX rider posture.
//!
//! Pure-Rust (Godot-free) and zero-allocation on hot paths.

use crate::player::ferret::animation::{
    FerretMountKind, FerretMountPoseInput, PAW_SOLE_OFFSET_M, finite_or, vec_add, vec_cross,
    vec_dot, vec_len, vec_normalize, vec_scale, vec_sub, quat_conj, quat_from_two_vectors,
};
use crate::player::ferret::skeleton::{BONE_COUNT, FerretBone, FerretFacePose, FerretPose, Quat};

const MAX_GRIP_HANDLEBAR_YAW_RAD: f32 = 0.55;
const MAX_HOP_CROUCH_M: f32 = 0.07;

/// Minimum `FrontLower` centerline height in meters so the forearm (`r ≈ 0.048 m`) rests on `Y = 0.0`.
pub(super) const PLAYBOW_ELBOW_Y_M: f32 = 0.054;

// Ferret-local mount calibration constants (paired 1:1 with `trick_rides` vehicle geometry).
pub(super) const SCOOTER_HEADTUBE_PIVOT_Z_M: f32 = 0.24;
pub(super) const SCOOTER_GRIP_L_M: [f32; 3] = [0.20, 0.55, 0.18];
pub(super) const SCOOTER_GRIP_R_M: [f32; 3] = [-0.20, 0.55, 0.18];
pub(super) const SCOOTER_DECK_PAW_L_M: [f32; 3] = [0.085, PAW_SOLE_OFFSET_M, -0.24];
pub(super) const SCOOTER_DECK_PAW_R_M: [f32; 3] = [-0.085, PAW_SOLE_OFFSET_M, -0.15];

pub(super) const BMX_HEADTUBE_PIVOT_Z_M: f32 = 0.32;
pub(super) const BMX_GRIP_L_M: [f32; 3] = [0.21, 0.52, 0.19];
pub(super) const BMX_GRIP_R_M: [f32; 3] = [-0.21, 0.52, 0.19];
pub(super) const BMX_CRANK_CENTER_LOCAL_M: [f32; 3] = [0.0, 0.05, -0.17];
pub(super) const BMX_CRANK_RADIUS_M: f32 = 0.055;
pub(super) const BMX_PEDAL_X_M: f32 = 0.13;

/// Default anatomical pole directions for grounded quadruped IK (elbows & hocks point backward).
pub(super) const GROUND_FRONT_POLE_L: [f32; 3] = [0.24, -0.18, -1.0];
pub(super) const GROUND_FRONT_POLE_R: [f32; 3] = [-0.24, -0.18, -1.0];
pub(super) const GROUND_REAR_POLE_L: [f32; 3] = [0.24, -0.06, -1.0];
pub(super) const GROUND_REAR_POLE_R: [f32; 3] = [-0.24, -0.06, -1.0];

struct MountTargets {
    front_l: [f32; 3],
    front_r: [f32; 3],
    rear_l: [f32; 3],
    rear_r: [f32; 3],
    front_pole_l: [f32; 3],
    front_pole_r: [f32; 3],
    rear_pole_l: [f32; 3],
    rear_pole_r: [f32; 3],
}

/// World-space paw bone targets (`[front_l, front_r, rear_l, rear_r]`) for grounded 4-limb IK.
#[derive(Debug, Clone, Copy)]
pub(super) struct GroundPawTargets {
    pub front_l: [f32; 3],
    pub front_r: [f32; 3],
    pub rear_l: [f32; 3],
    pub rear_r: [f32; 3],
    pub front_rot_l: Quat,
    pub front_rot_r: Quat,
    pub rear_rot_l: Quat,
    pub rear_rot_r: Quat,
}

impl Default for GroundPawTargets {
    fn default() -> Self {
        Self {
            front_l: FerretBone::FrontPawL.rest_world_pos_m(),
            front_r: FerretBone::FrontPawR.rest_world_pos_m(),
            rear_l: FerretBone::RearPawL.rest_world_pos_m(),
            rear_r: FerretBone::RearPawR.rest_world_pos_m(),
            front_rot_l: Quat::IDENTITY,
            front_rot_r: Quat::IDENTITY,
            rear_rot_l: Quat::IDENTITY,
            rear_rot_r: Quat::IDENTITY,
        }
    }
}

/// Solve all 4 grounded limbs with one stack-allocated FK pass using quadruped elbow/hock poles.
pub(super) fn solve_all_ground_paws_ik(pose: &mut FerretPose, targets: GroundPawTargets) {
    let (fk_pos, fk_rot, _) = compute_fk_transforms(pose);
    solve_limb_two_bone_ik(
        pose,
        &fk_pos,
        &fk_rot,
        FerretBone::Chest,
        FerretBone::FrontUpperL,
        FerretBone::FrontLowerL,
        FerretBone::FrontPawL,
        targets.front_l,
        GROUND_FRONT_POLE_L,
        targets.front_rot_l,
    );
    solve_limb_two_bone_ik(
        pose,
        &fk_pos,
        &fk_rot,
        FerretBone::Chest,
        FerretBone::FrontUpperR,
        FerretBone::FrontLowerR,
        FerretBone::FrontPawR,
        targets.front_r,
        GROUND_FRONT_POLE_R,
        targets.front_rot_r,
    );
    solve_limb_two_bone_ik(
        pose,
        &fk_pos,
        &fk_rot,
        FerretBone::Pelvis,
        FerretBone::RearUpperL,
        FerretBone::RearLowerL,
        FerretBone::RearPawL,
        targets.rear_l,
        GROUND_REAR_POLE_L,
        targets.rear_rot_l,
    );
    solve_limb_two_bone_ik(
        pose,
        &fk_pos,
        &fk_rot,
        FerretBone::Pelvis,
        FerretBone::RearUpperR,
        FerretBone::RearLowerR,
        FerretBone::RearPawR,
        targets.rear_r,
        GROUND_REAR_POLE_R,
        targets.rear_rot_r,
    );
}

/// Solve one rear limb pair cleanly onto grounded targets using a precomputed FK snapshot.
pub(super) fn solve_rear_ground_paws_ik(
    pose: &mut FerretPose,
    rear_l: [f32; 3],
    rear_r: [f32; 3],
    rear_rot_l: Quat,
    rear_rot_r: Quat,
) {
    let (fk_pos, fk_rot, _) = compute_fk_transforms(pose);
    solve_limb_two_bone_ik(
        pose,
        &fk_pos,
        &fk_rot,
        FerretBone::Pelvis,
        FerretBone::RearUpperL,
        FerretBone::RearLowerL,
        FerretBone::RearPawL,
        rear_l,
        GROUND_REAR_POLE_L,
        rear_rot_l,
    );
    solve_limb_two_bone_ik(
        pose,
        &fk_pos,
        &fk_rot,
        FerretBone::Pelvis,
        FerretBone::RearUpperR,
        FerretBone::RearLowerR,
        FerretBone::RearPawR,
        rear_r,
        GROUND_REAR_POLE_R,
        rear_rot_r,
    );
}

/// Place a front limb analytically so its elbow/forearm rests flat ON TOP of `Y = 0.0`
/// (`FrontLower.y >= PLAYBOW_ELBOW_Y_M`) and its paw points straight forward at `Y = PAW_SOLE_OFFSET_M`.
pub(super) fn solve_play_bow_flat_forearm(
    pose: &mut FerretPose,
    fk_pos: &[[f32; 3]; BONE_COUNT],
    fk_rot: &[Quat; BONE_COUNT],
    is_left: bool,
) {
    let (upper, lower, paw, side) = if is_left {
        (
            FerretBone::FrontUpperL,
            FerretBone::FrontLowerL,
            FerretBone::FrontPawL,
            1.0_f32,
        )
    } else {
        (
            FerretBone::FrontUpperR,
            FerretBone::FrontLowerR,
            FerretBone::FrontPawR,
            -1.0_f32,
        )
    };

    let p_up = fk_pos[upper.idx()];
    let parent_world_rot = fk_rot[FerretBone::Chest.idx()];
    let v1_rest = lower.rest_local_pos_m();
    let v2_rest = paw.rest_local_pos_m();
    let l1 = vec_len(v1_rest);
    let l2 = vec_len(v2_rest);
    if l1 <= 1e-5 || l2 <= 1e-5 {
        return;
    }

    // Angle upper arm forward and down to set the elbow smoothly at PLAYBOW_ELBOW_Y_M (never below).
    let dx1 = side * 0.022;
    let dy1 = (PLAYBOW_ELBOW_Y_M - p_up[1]).clamp(-l1 * 0.92, l1 * 0.45);
    let dz1 = (l1 * l1 - dx1 * dx1 - dy1 * dy1).max(1e-5).sqrt();
    let p_lo = [p_up[0] + dx1, p_up[1] + dy1, p_up[2] + dz1];

    // Extend forearm nearly flat forward so both forearm bottom and paw sole rest cleanly on Y = 0.0.
    let dx2 = side * 0.012;
    let dy2 = (PAW_SOLE_OFFSET_M - p_lo[1]).clamp(-l2 * 0.65, l2 * 0.45);
    let dz2 = (l2 * l2 - dx2 * dx2 - dy2 * dy2).max(1e-5).sqrt();
    let p_pw = [p_lo[0] + dx2, p_lo[1] + dy2, p_lo[2] + dz2];

    let u1_world = vec_normalize(vec_sub(p_lo, p_up));
    let u2_world = vec_normalize(vec_sub(p_pw, p_lo));
    let u1_rest = vec_scale(v1_rest, 1.0 / l1);
    let u2_rest = vec_scale(v2_rest, 1.0 / l2);

    let upper_world_rot = quat_from_two_vectors(u1_rest, u1_world).normalized();
    let upper_local_rot = quat_conj(parent_world_rot).mul(upper_world_rot).normalized();
    let u2_in_upper = quat_conj(upper_world_rot).rotate_vec(u2_world);
    let lower_local_rot = quat_from_two_vectors(u2_rest, u2_in_upper).normalized();
    let lower_world_rot = upper_world_rot.mul(lower_local_rot).normalized();

    let desired_paw_world_rot = Quat::from_euler_yxz([0.0, side * 0.08, 0.0]);
    let paw_local_rot = quat_conj(lower_world_rot)
        .mul(desired_paw_world_rot)
        .normalized();

    pose.rot[upper.idx()] = upper_local_rot;
    pose.rot[lower.idx()] = lower_local_rot;
    pose.rot[paw.idx()] = paw_local_rot;
}

/// Seated / perched driver posture for generic vehicles (cars, carts, boats).
pub(super) fn build_generic_seated_pose(
    hspeed: f32,
    mount: FerretMountPoseInput,
    time_secs: f32,
) -> FerretPose {
    let speed = finite_or(mount.speed_mps, hspeed)
        .abs()
        .max(finite_or(hspeed, 0.0).abs());
    let steer = finite_or(mount.steer, 0.0).clamp(-1.0, 1.0);
    let speed_t = (speed / 22.0).clamp(0.0, 1.0);
    let mut p = FerretPose::rest();
    p.set_offset(FerretBone::Pelvis, [0.0, -0.08, 0.0]);
    p.set_euler(FerretBone::Pelvis, [-0.18, 0.0, steer * 0.06]);
    p.set_euler(FerretBone::SpineMid, [0.14, steer * 0.10, steer * 0.10]);
    p.set_euler(FerretBone::Chest, [0.10, steer * 0.12, steer * 0.08]);
    p.set_euler(
        FerretBone::Head,
        [-0.10, (time_secs * 1.4).sin() * 0.06 + steer * 0.16, -steer * 0.08],
    );
    p.set_euler(FerretBone::EarL, [-0.18 * speed_t, -0.14 * speed_t, 0.12 * speed_t]);
    p.set_euler(FerretBone::EarR, [-0.18 * speed_t, 0.14 * speed_t, -0.12 * speed_t]);
    p.set_euler(FerretBone::FrontUpperL, [-0.45, 0.0, 0.14]);
    p.set_euler(FerretBone::FrontUpperR, [-0.45, 0.0, -0.14]);
    p.set_euler(FerretBone::RearUpperL, [-0.55, 0.0, 0.20]);
    p.set_euler(FerretBone::RearLowerL, [0.75, 0.0, 0.0]);
    p.set_euler(FerretBone::RearUpperR, [-0.55, 0.0, -0.20]);
    p.set_euler(FerretBone::RearLowerR, [0.75, 0.0, 0.0]);
    p.face.jaw_open = if speed > 6.0 { 0.35 + speed_t * 0.50 } else { 0.0 };
    p.face.brow_lift = 0.14 + speed_t * 0.16;
    p.face.smile_seam_weight = if speed > 6.0 { 0.0 } else { 1.0 };
    p
}

/// Evaluate a complete mounted scooter/BMX pose with exact analytical 2-bone IK for all 4 limbs.
pub(super) fn build_trick_ride_pose(mount: FerretMountPoseInput, time_secs: f32) -> FerretPose {
    let is_bmx = mount.kind == FerretMountKind::BmxBike;
    let speed = finite_or(mount.speed_mps, 0.0).abs();
    let steer = finite_or(mount.steer, 0.0).clamp(-1.0, 1.0);
    let grip_yaw = finite_or(mount.handlebar_yaw_rad, 0.0)
        .clamp(-MAX_GRIP_HANDLEBAR_YAW_RAD, MAX_GRIP_HANDLEBAR_YAW_RAD);
    let crank = finite_or(mount.crank_spin_rad, 0.0);
    let hop_charge = if mount.in_air {
        0.0
    } else {
        finite_or(mount.hop_charge, 0.0).clamp(0.0, 1.0)
    };
    let speed_t = (speed / 24.0).clamp(0.0, 1.0);

    let mut p = FerretPose::rest();

    // Base upright scooter stance vs athletic seated BMX stance.
    let (
        mut pelvis_pos,
        mut pel_euler,
        mut mid_euler,
        mut chest_euler,
        mut neck_euler,
        mut head_euler,
    ) = if is_bmx {
        (
            [0.0_f32, 0.19, -0.23],
            [-0.78_f32, 0.0, steer * 0.06],
            [-0.06_f32, steer * 0.06, steer * 0.08],
            [0.44_f32, steer * 0.08, steer * 0.06],
            [0.92_f32, steer * 0.08, -steer * 0.04],
            [-0.60_f32, steer * 0.12, -steer * 0.08],
        )
    } else {
        (
            [0.0_f32, 0.21, -0.26],
            [-0.82_f32, 0.0, steer * 0.08],
            [-0.08_f32, steer * 0.06, steer * 0.10],
            [0.46_f32, steer * 0.08, steer * 0.08],
            [0.90_f32, steer * 0.08, -steer * 0.05],
            [-0.56_f32, steer * 0.12, -steer * 0.10],
        )
    };

    let (pivot_z, base_grip_l, base_grip_r) = if is_bmx {
        (BMX_HEADTUBE_PIVOT_Z_M, BMX_GRIP_L_M, BMX_GRIP_R_M)
    } else {
        (SCOOTER_HEADTUBE_PIVOT_Z_M, SCOOTER_GRIP_L_M, SCOOTER_GRIP_R_M)
    };
    let grip_l = rotate_point_around_y_pivot(base_grip_l, pivot_z, grip_yaw);
    let grip_r = rotate_point_around_y_pivot(base_grip_r, pivot_z, grip_yaw);

    let (base_rear_l, base_rear_r) = if is_bmx {
        let (s, c) = crank.sin_cos();
        (
            [
                BMX_PEDAL_X_M,
                BMX_CRANK_CENTER_LOCAL_M[1] + BMX_CRANK_RADIUS_M * s,
                BMX_CRANK_CENTER_LOCAL_M[2] + BMX_CRANK_RADIUS_M * c,
            ],
            [
                -BMX_PEDAL_X_M,
                BMX_CRANK_CENTER_LOCAL_M[1] - BMX_CRANK_RADIUS_M * s,
                BMX_CRANK_CENTER_LOCAL_M[2] - BMX_CRANK_RADIUS_M * c,
            ],
        )
    } else {
        (SCOOTER_DECK_PAW_L_M, SCOOTER_DECK_PAW_R_M)
    };

    let mut targets = MountTargets {
        front_l: grip_l,
        front_r: grip_r,
        rear_l: base_rear_l,
        rear_r: base_rear_r,
        front_pole_l: [0.25, -0.35, -1.0],
        front_pole_r: [-0.25, -0.35, -1.0],
        rear_pole_l: [0.22, 0.20, 1.0],
        rear_pole_r: [-0.22, 0.20, 1.0],
    };

    let tail_wag = (time_secs * (3.2 + speed_t * 6.0)).sin() * 0.12;
    let mut tail_pitch = [0.06_f32, 0.10, 0.12, 0.10];

    let mut face = FerretFacePose {
        upper_lid_close: 0.02,
        lower_lid_raise: 0.10 + speed_t * 0.06,
        lid_anger_tilt: 0.0,
        brow_lift: 0.16 + speed_t * 0.14,
        brow_furrow: 0.0,
        iris_scale: 1.0,
        eye_look_rad: [steer * 0.16, 0.04],
        jaw_open: if speed > 6.5 { 0.30 + speed_t * 0.48 } else { 0.0 },
        tongue_blep: 0.0,
        whisker_twitch_rad: -0.05 * speed_t,
        smile_seam_weight: if speed > 6.5 { 0.0 } else { 1.0 },
    };

    if hop_charge > 0.01 {
        pelvis_pos[1] -= hop_charge * MAX_HOP_CROUCH_M;
        mid_euler[0] += hop_charge * 0.08;
        chest_euler[0] += hop_charge * 0.12;
        head_euler[0] -= hop_charge * 0.16;
        face.brow_furrow = face.brow_furrow.max(hop_charge * 0.72);
        face.brow_lift -= hop_charge * 0.28;
        face.lid_anger_tilt = face.lid_anger_tilt.max(hop_charge * 0.42);
        face.upper_lid_close = face.upper_lid_close.max(hop_charge * 0.18);
    }

    if mount.in_manual && !mount.in_air {
        pelvis_pos[2] -= 0.02;
        pelvis_pos[1] += 0.015;
        pel_euler[0] -= 0.06;
        mid_euler[0] -= 0.06;
        chest_euler[0] += 0.10;
        tail_pitch = [-0.18, -0.10, 0.06, 0.12];
        face.brow_lift = face.brow_lift.max(0.24);
        face.jaw_open = face.jaw_open.max(0.45);
        face.smile_seam_weight = 0.0;
    }

    if mount.superman_active {
        pelvis_pos = [0.0, 0.45, -0.37];
        pel_euler = [-0.12, 0.0, steer * 0.10];
        mid_euler = [0.02, 0.0, 0.0];
        chest_euler = [0.10, 0.0, 0.0];
        neck_euler = [0.95, 0.0, 0.0];
        head_euler = [-0.90, 0.0, 0.0];
        targets.rear_l = [0.12, 0.42, -0.57];
        targets.rear_r = [-0.12, 0.42, -0.57];
        targets.rear_pole_l = [0.18, -1.0, 0.0];
        targets.rear_pole_r = [-0.18, -1.0, 0.0];
        tail_pitch = [-0.14, -0.12, -0.06, 0.02];
        face.jaw_open = 0.94;
        face.brow_lift = 0.34;
        face.smile_seam_weight = 0.0;
    } else if mount.tailwhip_active {
        pelvis_pos = [0.0, 0.27, -0.27];
        pel_euler = [-0.76, 0.0, steer * 0.12];
        mid_euler = [-0.06, 0.0, 0.0];
        chest_euler = [0.42, 0.0, 0.0];
        targets.rear_l = [0.13, 0.26, -0.36];
        targets.rear_r = [-0.13, 0.26, -0.36];
        targets.rear_pole_l = [0.25, 0.35, 1.0];
        targets.rear_pole_r = [-0.25, 0.35, 1.0];
        tail_pitch = [0.24, 0.20, 0.16, 0.10];
        face.jaw_open = 0.86;
        face.brow_lift = 0.30;
        face.smile_seam_weight = 0.0;
    } else if mount.tabletop_active {
        let side = if steer < -0.1 { -1.0_f32 } else { 1.0_f32 };
        pelvis_pos[1] -= 0.03;
        pelvis_pos[0] -= side * 0.03;
        pel_euler[2] += side * 0.36;
        mid_euler[2] += side * 0.20;
        chest_euler[2] += side * 0.12;
        head_euler[2] -= side * 0.28;
        targets.rear_l[1] += 0.05;
        targets.rear_r[1] += 0.05;
        face.brow_furrow = 0.45;
        face.lid_anger_tilt = 0.28;
        face.jaw_open = 0.48;
        face.smile_seam_weight = 0.0;
    }

    if mount.no_hander_active {
        let lift_y = if is_bmx { 0.63 } else { 0.65 };
        let z_off = if is_bmx { 0.13 } else { 0.12 };
        targets.front_l = [0.29, lift_y, z_off];
        targets.front_r = [-0.29, lift_y, z_off];
        targets.front_pole_l = [0.35, -0.60, -0.75];
        targets.front_pole_r = [-0.35, -0.60, -0.75];
        face.jaw_open = 0.96;
        face.brow_lift = 0.36;
        face.whisker_twitch_rad = 0.08;
        face.smile_seam_weight = 0.0;
    } else if mount.barspin_active {
        targets.front_l = [
            base_grip_l[0] + 0.06,
            base_grip_l[1] + 0.05,
            base_grip_l[2] - 0.08,
        ];
        targets.front_r = [
            base_grip_r[0] - 0.06,
            base_grip_r[1] + 0.05,
            base_grip_r[2] - 0.08,
        ];
        face.jaw_open = 0.88;
        face.brow_lift = 0.34;
        face.smile_seam_weight = 0.0;
    }

    let pel_rest = FerretBone::Pelvis.rest_world_pos_m();
    p.set_offset(
        FerretBone::Pelvis,
        [
            pelvis_pos[0] - pel_rest[0],
            pelvis_pos[1] - pel_rest[1],
            pelvis_pos[2] - pel_rest[2],
        ],
    );
    p.set_euler(FerretBone::Pelvis, pel_euler);
    p.set_euler(FerretBone::SpineMid, mid_euler);
    p.set_euler(FerretBone::Chest, chest_euler);
    p.set_euler(FerretBone::Neck, neck_euler);
    p.set_euler(FerretBone::Head, head_euler);

    let ear_wind = if mount.in_air { speed_t.max(0.65) } else { speed_t };
    p.set_euler(
        FerretBone::EarL,
        [-0.20 * ear_wind, -0.14 * ear_wind, 0.12 * ear_wind],
    );
    p.set_euler(
        FerretBone::EarR,
        [-0.20 * ear_wind, 0.14 * ear_wind, -0.12 * ear_wind],
    );

    p.set_euler(FerretBone::Tail0, [tail_pitch[0], tail_wag * 0.7, 0.0]);
    p.set_euler(FerretBone::Tail1, [tail_pitch[1], tail_wag, 0.0]);
    p.set_euler(FerretBone::Tail2, [tail_pitch[2], tail_wag * 1.15, 0.0]);
    p.set_euler(FerretBone::Tail3, [tail_pitch[3], tail_wag * 1.25, 0.0]);

    let (fk_pos, fk_rot, _) = compute_fk_transforms(&p);
    let front_paw_rot = if mount.no_hander_active {
        Quat::from_euler_yxz([-0.35, 0.0, 0.0])
    } else {
        Quat::from_euler_yxz([0.15, grip_yaw, 0.0])
    };
    let rear_paw_rot = if mount.superman_active {
        Quat::from_euler_yxz([1.35, 0.0, 0.0])
    } else {
        Quat::IDENTITY
    };

    solve_limb_two_bone_ik(
        &mut p,
        &fk_pos,
        &fk_rot,
        FerretBone::Chest,
        FerretBone::FrontUpperL,
        FerretBone::FrontLowerL,
        FerretBone::FrontPawL,
        targets.front_l,
        targets.front_pole_l,
        front_paw_rot,
    );
    solve_limb_two_bone_ik(
        &mut p,
        &fk_pos,
        &fk_rot,
        FerretBone::Chest,
        FerretBone::FrontUpperR,
        FerretBone::FrontLowerR,
        FerretBone::FrontPawR,
        targets.front_r,
        targets.front_pole_r,
        front_paw_rot,
    );
    solve_limb_two_bone_ik(
        &mut p,
        &fk_pos,
        &fk_rot,
        FerretBone::Pelvis,
        FerretBone::RearUpperL,
        FerretBone::RearLowerL,
        FerretBone::RearPawL,
        targets.rear_l,
        targets.rear_pole_l,
        rear_paw_rot,
    );
    solve_limb_two_bone_ik(
        &mut p,
        &fk_pos,
        &fk_rot,
        FerretBone::Pelvis,
        FerretBone::RearUpperR,
        FerretBone::RearLowerR,
        FerretBone::RearPawR,
        targets.rear_r,
        targets.rear_pole_r,
        rear_paw_rot,
    );

    p.face = face;
    p
}

/// Analytical two-bone limb IK solver operating directly in `FerretPose` bone-local rotations.
///
/// Consumes precomputed FK world positions/rotations for `parent` and `upper`, solves the
/// elbow/knee triangle with the law of cosines along `pole_dir_world`, writes local rotations
/// for `upper`, `lower`, and `paw`, and performs zero heap allocations.
#[allow(clippy::too_many_arguments)]
pub(super) fn solve_limb_two_bone_ik(
    pose: &mut FerretPose,
    world_pos: &[[f32; 3]; BONE_COUNT],
    world_rot: &[Quat; BONE_COUNT],
    parent: FerretBone,
    upper: FerretBone,
    lower: FerretBone,
    paw: FerretBone,
    target_world: [f32; 3],
    pole_dir_world: [f32; 3],
    desired_paw_world_rot: Quat,
) {
    let p_root = world_pos[upper.idx()];
    let parent_world_rot = world_rot[parent.idx()];

    let v1_rest = lower.rest_local_pos_m();
    let v2_rest = paw.rest_local_pos_m();
    let l1 = vec_len(v1_rest);
    let l2 = vec_len(v2_rest);
    if l1 <= 1e-5 || l2 <= 1e-5 {
        return;
    }

    let to_target = vec_sub(target_world, p_root);
    let raw_dist = vec_len(to_target);
    let min_reach = (l1 - l2).abs() + 1e-4;
    let max_reach = (l1 + l2) - 1e-4;
    let d = raw_dist.clamp(min_reach, max_reach);
    let dir = if raw_dist > 1e-5 {
        vec_scale(to_target, 1.0 / raw_dist)
    } else {
        [0.0, -1.0, 0.0]
    };

    let cos_alpha = ((l1 * l1 + d * d - l2 * l2) / (2.0 * l1 * d)).clamp(-1.0, 1.0);
    let sin_alpha = (1.0 - cos_alpha * cos_alpha).max(0.0).sqrt();

    let mut perp = vec_sub(pole_dir_world, vec_scale(dir, vec_dot(pole_dir_world, dir)));
    if vec_len(perp) < 1e-4 {
        let fallback = if dir[2].abs() < 0.9 {
            [0.0, 0.0, -1.0]
        } else {
            [1.0, 0.0, 0.0]
        };
        perp = vec_sub(fallback, vec_scale(dir, vec_dot(fallback, dir)));
    }
    let perp = vec_normalize(perp);

    let p_mid = vec_add(
        p_root,
        vec_add(vec_scale(dir, l1 * cos_alpha), vec_scale(perp, l1 * sin_alpha)),
    );
    let p_end = vec_add(p_root, vec_scale(dir, d));
    let u1_world = vec_normalize(vec_sub(p_mid, p_root));
    let u2_world = vec_normalize(vec_sub(p_end, p_mid));

    let u1_rest = vec_scale(v1_rest, 1.0 / l1);
    let u2_rest = vec_scale(v2_rest, 1.0 / l2);

    let upper_world_rot = quat_from_two_vectors(u1_rest, u1_world).normalized();
    let upper_local_rot = quat_conj(parent_world_rot).mul(upper_world_rot).normalized();

    let u2_in_upper = quat_conj(upper_world_rot).rotate_vec(u2_world);
    let lower_local_rot = quat_from_two_vectors(u2_rest, u2_in_upper).normalized();
    let lower_world_rot = upper_world_rot.mul(lower_local_rot).normalized();

    let paw_local_rot = quat_conj(lower_world_rot)
        .mul(desired_paw_world_rot)
        .normalized();

    pose.rot[upper.idx()] = upper_local_rot;
    pose.rot[lower.idx()] = lower_local_rot;
    pose.rot[paw.idx()] = paw_local_rot;
}

/// Stack-allocated forward kinematics mirroring `FerretPose::compute_world_positions`.
pub(super) fn compute_fk_transforms(
    pose: &FerretPose,
) -> (
    [[f32; 3]; BONE_COUNT],
    [Quat; BONE_COUNT],
    [[f32; 3]; BONE_COUNT],
) {
    let mut world_pos = [[0.0_f32; 3]; BONE_COUNT];
    let mut world_rot = [Quat::IDENTITY; BONE_COUNT];
    let mut world_scale = [[1.0_f32; 3]; BONE_COUNT];

    for bone in FerretBone::ALL {
        let i = bone.idx();
        let rest_local = bone.rest_local_pos_m();
        let local_p = [
            rest_local[0] + pose.delta_pos_m[i][0],
            rest_local[1] + pose.delta_pos_m[i][1],
            rest_local[2] + pose.delta_pos_m[i][2],
        ];
        if let Some(parent) = bone.parent() {
            let pi = parent.idx();
            let scaled = [
                local_p[0] * world_scale[pi][0],
                local_p[1] * world_scale[pi][1],
                local_p[2] * world_scale[pi][2],
            ];
            let rotated = world_rot[pi].rotate_vec(scaled);
            world_pos[i] = vec_add(world_pos[pi], rotated);
            world_rot[i] = world_rot[pi].mul(pose.rot[i]).normalized();
            world_scale[i] = [
                world_scale[pi][0] * pose.scale[i][0],
                world_scale[pi][1] * pose.scale[i][1],
                world_scale[pi][2] * pose.scale[i][2],
            ];
        } else {
            world_pos[i] = local_p;
            world_rot[i] = pose.rot[i].normalized();
            world_scale[i] = pose.scale[i];
        }
    }
    (world_pos, world_rot, world_scale)
}

#[inline]
pub(super) fn rotate_point_around_y_pivot(point: [f32; 3], pivot_z: f32, yaw_rad: f32) -> [f32; 3] {
    let (s, c) = yaw_rad.sin_cos();
    let dz = point[2] - pivot_z;
    [
        point[0] * c + dz * s,
        point[1],
        -point[0] * s + dz * c + pivot_z,
    ]
}

// Re-export vec_cross check for any downstream angle-normal checks without dead code warnings.
#[allow(dead_code)]
#[inline]
pub(super) fn limb_bend_normal(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    vec_normalize(vec_cross(a, b))
}
