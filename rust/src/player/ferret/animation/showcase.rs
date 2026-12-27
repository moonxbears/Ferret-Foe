//! The 8 canonical reference-sheet poses and 4 motion-showcase poses, built from the exact
//! same IK & pose primitives used by live gameplay so studio captures match gameplay 1:1.

use crate::player::ferret::animation::locomotion::{
    build_belly_slide_pose, build_half_bound_pose, build_trot_pose, build_underwater_swim_pose,
};
use crate::player::ferret::animation::mount_ik::{
    GroundPawTargets, compute_fk_transforms, solve_all_ground_paws_ik,
    solve_play_bow_flat_forearm, solve_rear_ground_paws_ik,
};
use crate::player::ferret::animation::{
    FerretMotionPose, FerretShowcasePose, PAW_SOLE_OFFSET_M, apply_bite_carry_overlay,
    apply_jaw_and_tongue_bones,
};
use crate::player::ferret::skeleton::{FerretBone, FerretFacePose, FerretPose, Quat};

/// Evaluate any of the 8 reference-sheet showcase poses directly (reused by `FerretStudioRig` & tests).
pub fn build_showcase_pose(pose_kind: FerretShowcasePose, time_secs: f32) -> FerretPose {
    let mut p = match pose_kind {
        FerretShowcasePose::CuriousStand => build_curious_stand_pose(),
        FerretShowcasePose::SneakProwl => build_sneak_prowl_pose(time_secs),
        FerretShowcasePose::BoundingLeap => build_bounding_leap_pose(time_secs),
        FerretShowcasePose::PlayBow => build_play_bow_pose(time_secs),
        FerretShowcasePose::DookWarDance => build_dook_war_dance_pose(time_secs),
        FerretShowcasePose::BiteCarry => build_bite_carry_pose(time_secs),
        FerretShowcasePose::SleepySploot => build_sleepy_sploot_pose(time_secs),
        FerretShowcasePose::StartledSkid => build_startled_skid_pose(time_secs),
    };
    apply_jaw_and_tongue_bones(&mut p);
    p
}

/// Evaluate any of the 4 motion-sheet poses using the exact canonical locomotion builders.
pub fn build_motion_showcase_pose(pose_kind: FerretMotionPose, time_secs: f32) -> FerretPose {
    let mut p = match pose_kind {
        FerretMotionPose::DiagonalTrot => build_trot_pose(time_secs * 9.0 + 0.85, 4.6, [0.04, 0.02]),
        FerretMotionPose::HalfBoundGallop => {
            build_half_bound_pose(time_secs * 12.0 + 2.35, 13.5, true, [0.06, 0.02])
        }
        FerretMotionPose::BellySlide => build_belly_slide_pose(time_secs, 13.5, 0.22),
        FerretMotionPose::UnderwaterTorpedo => {
            build_underwater_swim_pose(time_secs * 10.5 + 1.85, 12.5, 0.0, true, [0.04, 0.0])
        }
    };
    apply_jaw_and_tongue_bones(&mut p);
    p
}

// ---------------------------------------------------------------------------
// Canonical Reference Pose Builders (shared by gameplay & studio verification)
// ---------------------------------------------------------------------------

/// Ref Sheet 1 Top-Left: Alert curious standing ferret with IK-grounded paws & cheerful tail.
pub(super) fn build_curious_stand_pose() -> FerretPose {
    let mut p = FerretPose::rest();
    p.set_euler(FerretBone::SpineMid, [-0.05, 0.04, 0.0]);
    p.set_euler(FerretBone::Chest, [0.04, 0.08, 0.0]);
    p.set_euler(FerretBone::Neck, [-0.08, 0.14, 0.04]);
    p.set_euler(FerretBone::Head, [0.03, 0.22, -0.12]);

    solve_all_ground_paws_ik(
        &mut p,
        GroundPawTargets {
            front_l: [0.108, PAW_SOLE_OFFSET_M, 0.258],
            front_r: [-0.108, PAW_SOLE_OFFSET_M, 0.228],
            rear_l: [0.118, PAW_SOLE_OFFSET_M, -0.238],
            rear_r: [-0.118, PAW_SOLE_OFFSET_M, -0.228],
            front_rot_l: Quat::from_euler_yxz([0.0, 0.08, 0.0]),
            front_rot_r: Quat::from_euler_yxz([0.0, -0.06, 0.0]),
            rear_rot_l: Quat::from_euler_yxz([0.0, 0.06, 0.0]),
            rear_rot_r: Quat::from_euler_yxz([0.0, -0.06, 0.0]),
        },
    );

    p.set_euler(FerretBone::Tail0, [0.06, -0.08, 0.0]);
    p.set_euler(FerretBone::Tail1, [0.12, -0.10, 0.0]);
    p.set_euler(FerretBone::Tail2, [0.18, -0.06, 0.0]);
    p.set_euler(FerretBone::Tail3, [0.18, 0.0, 0.0]);

    p.face = FerretFacePose {
        upper_lid_close: 0.02,
        lower_lid_raise: 0.04,
        lid_anger_tilt: 0.0,
        brow_lift: 0.12,
        brow_furrow: 0.0,
        iris_scale: 1.0,
        eye_look_rad: [0.08, 0.04],
        jaw_open: 0.0,
        tongue_blep: 0.0,
        whisker_twitch_rad: 0.0,
        smile_seam_weight: 1.0,
    };
    p
}

/// Ref Sheet 1 Top-Right: Truly belly-low sneaky slink with all 4 paws IK-grounded on `Y = 0.0`!
pub(super) fn build_sneak_prowl_pose(t: f32) -> FerretPose {
    let mut p = FerretPose::rest();
    // Low slink putting belly ~0.04 m above floor while keeping all 4 paws flush on Y = 0.0!
    p.set_offset(FerretBone::Pelvis, [0.0, -0.072, -0.015]);
    p.set_euler(FerretBone::Pelvis, [0.03, 0.0, 0.0]);
    p.set_euler(FerretBone::SpineMid, [-0.08, 0.0, 0.0]);
    p.set_euler(FerretBone::Chest, [0.08, 0.0, 0.0]);
    p.set_euler(FerretBone::Neck, [0.36, 0.0, 0.0]);
    p.set_euler(FerretBone::Head, [-0.42, 0.12, 0.04]);

    p.set_euler(FerretBone::EarL, [-0.14, -0.12, 0.16]);
    p.set_euler(FerretBone::EarR, [-0.14, 0.12, -0.16]);

    // Staggered sneaky stance solved cleanly via analytical 2-bone IK.
    solve_all_ground_paws_ik(
        &mut p,
        GroundPawTargets {
            front_l: [0.136, PAW_SOLE_OFFSET_M, 0.295],
            front_r: [-0.136, PAW_SOLE_OFFSET_M, 0.215],
            rear_l: [0.142, PAW_SOLE_OFFSET_M, -0.275],
            rear_r: [-0.142, PAW_SOLE_OFFSET_M, -0.205],
            front_rot_l: Quat::from_euler_yxz([0.0, 0.10, 0.0]),
            front_rot_r: Quat::from_euler_yxz([0.0, -0.10, 0.0]),
            rear_rot_l: Quat::from_euler_yxz([0.0, 0.12, 0.0]),
            rear_rot_r: Quat::from_euler_yxz([0.0, -0.12, 0.0]),
        },
    );

    // Low sleek trailing tail staying cleanly above the floor!
    let sway = (t * 2.8).sin() * 0.10;
    p.set_euler(FerretBone::Tail0, [-0.10, sway, 0.0]);
    p.set_euler(FerretBone::Tail1, [-0.04, sway * 1.1, 0.0]);
    p.set_euler(FerretBone::Tail2, [0.12, sway * 1.2, 0.0]);
    p.set_euler(FerretBone::Tail3, [0.20, sway * 1.3, 0.0]);

    p.face = FerretFacePose {
        upper_lid_close: 0.46,
        lower_lid_raise: 0.28,
        lid_anger_tilt: 0.74,
        brow_lift: -0.24,
        brow_furrow: 0.94,
        iris_scale: 0.96,
        eye_look_rad: [0.10, 0.05],
        jaw_open: 0.0,
        tongue_blep: 0.0,
        whisker_twitch_rad: -0.04,
        smile_seam_weight: 1.0,
    };
    p
}

/// Ref Sheet 1 Bottom-Left: Stretched dynamic mid-air bounding leap with happy open laugh!
pub(super) fn build_bounding_leap_pose(t: f32) -> FerretPose {
    let mut p = FerretPose::rest();
    p.set_offset(FerretBone::Pelvis, [0.0, 0.16, 0.0]);
    p.set_euler(FerretBone::Pelvis, [-0.12, 0.0, 0.0]);
    p.set_euler(FerretBone::SpineMid, [0.14, 0.0, 0.0]);
    p.set_euler(FerretBone::Chest, [0.12, 0.0, 0.0]);
    p.set_euler(FerretBone::Neck, [-0.16, 0.0, 0.0]);
    p.set_euler(FerretBone::Head, [-0.10, 0.12, -0.05]);

    p.set_euler(FerretBone::EarL, [-0.18, -0.14, 0.10]);
    p.set_euler(FerretBone::EarR, [-0.18, 0.14, -0.10]);

    p.set_euler(FerretBone::FrontUpperL, [-0.98, 0.05, 0.10]);
    p.set_euler(FerretBone::FrontLowerL, [0.34, 0.0, 0.0]);
    p.set_euler(FerretBone::FrontPawL, [0.44, 0.0, 0.0]);
    p.set_euler(FerretBone::FrontUpperR, [-0.72, -0.05, -0.10]);
    p.set_euler(FerretBone::FrontLowerR, [0.40, 0.0, 0.0]);
    p.set_euler(FerretBone::FrontPawR, [0.38, 0.0, 0.0]);

    p.set_euler(FerretBone::RearUpperL, [0.88, 0.04, 0.08]);
    p.set_euler(FerretBone::RearLowerL, [-0.24, 0.0, 0.0]);
    p.set_euler(FerretBone::RearPawL, [0.48, 0.0, 0.0]);
    p.set_euler(FerretBone::RearUpperR, [0.64, -0.04, -0.08]);
    p.set_euler(FerretBone::RearLowerR, [-0.14, 0.0, 0.0]);
    p.set_euler(FerretBone::RearPawR, [0.42, 0.0, 0.0]);

    let wave = (t * 8.0).sin() * 0.08;
    p.set_euler(FerretBone::Tail0, [-0.10, wave, 0.0]);
    p.set_euler(FerretBone::Tail1, [0.06, wave, 0.0]);
    p.set_euler(FerretBone::Tail2, [0.14, wave, 0.0]);
    p.set_euler(FerretBone::Tail3, [0.16, wave, 0.0]);

    p.face = FerretFacePose {
        upper_lid_close: 0.0,
        lower_lid_raise: 0.12,
        lid_anger_tilt: 0.0,
        brow_lift: 0.24,
        brow_furrow: 0.0,
        iris_scale: 1.0,
        eye_look_rad: [0.06, 0.04],
        jaw_open: 0.88,
        tongue_blep: 0.0,
        whisker_twitch_rad: -0.05,
        smile_seam_weight: 0.0,
    };
    p
}

/// Ref Sheet 1 Bottom-Right: Play-bow with forearms resting flat ON TOP of `Y = 0.0`,
/// visible paws forward, rump high, and tall curled J-hook tail!
pub(super) fn build_play_bow_pose(t: f32) -> FerretPose {
    let mut p = FerretPose::rest();
    // Rump high at Y ≈ 0.263, chest bowed low at Y ≈ 0.181 (belly bottom +0.035 m above floor).
    p.set_offset(FerretBone::Pelvis, [0.0, 0.018, -0.020]);
    p.set_euler(FerretBone::Pelvis, [0.26, 0.0, 0.0]);
    p.set_euler(FerretBone::SpineMid, [0.06, 0.0, 0.0]);
    p.set_euler(FerretBone::Chest, [-0.34, 0.0, 0.0]);
    p.set_euler(FerretBone::Neck, [-0.26, 0.0, 0.0]);
    p.set_euler(FerretBone::Head, [0.16, -0.14, 0.08]);

    // Exact forearm placement on top of Y = 0.0 (elbow >= 0.054 m, paw sole at 0.000 m!).
    let (fk_pos, fk_rot, _) = compute_fk_transforms(&p);
    solve_play_bow_flat_forearm(&mut p, &fk_pos, &fk_rot, true);
    solve_play_bow_flat_forearm(&mut p, &fk_pos, &fk_rot, false);

    // Tall braced hind legs IK-grounded flush on Y = 0.0!
    solve_rear_ground_paws_ik(
        &mut p,
        [0.122, PAW_SOLE_OFFSET_M, -0.255],
        [-0.122, PAW_SOLE_OFFSET_M, -0.255],
        Quat::from_euler_yxz([0.0, 0.06, 0.0]),
        Quat::from_euler_yxz([0.0, -0.06, 0.0]),
    );

    // Tall joyful curled J-hook tail arching high over the back.
    let wag = (t * 9.0).sin() * 0.12;
    p.set_euler(FerretBone::Tail0, [0.52, wag, 0.0]);
    p.set_euler(FerretBone::Tail1, [0.46, wag, 0.0]);
    p.set_euler(FerretBone::Tail2, [0.34, wag, 0.0]);
    p.set_euler(FerretBone::Tail3, [0.18, wag, 0.0]);

    p.face = FerretFacePose {
        upper_lid_close: 0.0,
        lower_lid_raise: 0.14,
        lid_anger_tilt: 0.0,
        brow_lift: 0.26,
        brow_furrow: 0.0,
        iris_scale: 1.0,
        eye_look_rad: [-0.08, 0.08],
        jaw_open: 0.90,
        tongue_blep: 0.0,
        whisker_twitch_rad: 0.04,
        smile_seam_weight: 0.0,
    };
    p
}

/// Ref Sheet 2 Top-Left: Manic twisted mid-air war-dance hop with tamed bottle-brush tail!
pub(super) fn build_dook_war_dance_pose(t: f32) -> FerretPose {
    let mut p = FerretPose::rest();
    p.set_offset(FerretBone::Pelvis, [0.02, 0.15, 0.0]);
    // Coiled manic S-twist war-dance arch.
    p.set_euler(FerretBone::Pelvis, [-0.22, 0.24, 0.16]);
    p.set_euler(FerretBone::SpineMid, [0.48, -0.22, -0.14]);
    p.set_euler(FerretBone::Chest, [0.22, 0.26, 0.16]);
    p.set_euler(FerretBone::Neck, [-0.30, 0.18, -0.08]);
    p.set_euler(FerretBone::Head, [-0.26, 0.20, -0.16]);

    p.set_euler(FerretBone::FrontUpperL, [0.36, 0.0, 0.20]);
    p.set_euler(FerretBone::FrontLowerL, [0.38, 0.0, 0.0]);
    p.set_euler(FerretBone::FrontPawL, [0.46, 0.0, 0.0]);
    p.set_euler(FerretBone::FrontUpperR, [0.14, 0.0, -0.22]);
    p.set_euler(FerretBone::FrontLowerR, [0.48, 0.0, 0.0]);
    p.set_euler(FerretBone::FrontPawR, [0.50, 0.0, 0.0]);

    p.set_euler(FerretBone::RearUpperL, [0.44, 0.0, 0.18]);
    p.set_euler(FerretBone::RearLowerL, [0.28, 0.0, 0.0]);
    p.set_euler(FerretBone::RearPawL, [0.52, 0.0, 0.0]);
    p.set_euler(FerretBone::RearUpperR, [0.18, 0.0, -0.18]);
    p.set_euler(FerretBone::RearLowerR, [0.40, 0.0, 0.0]);
    p.set_euler(FerretBone::RearPawR, [0.50, 0.0, 0.0]);

    // Tamed bottle-brush scale applied ONLY at Tail0 so child scales never compound into a cone!
    let wag = (t * 14.0).sin() * 0.20;
    p.set_euler(FerretBone::Tail0, [0.28, wag, 0.0]);
    p.set_euler(FerretBone::Tail1, [0.24, wag, 0.0]);
    p.set_euler(FerretBone::Tail2, [0.18, wag, 0.0]);
    p.set_euler(FerretBone::Tail3, [0.12, wag, 0.0]);
    p.set_scale(FerretBone::Tail0, [1.12, 1.12, 1.03]);

    p.face = FerretFacePose {
        upper_lid_close: 0.0,
        lower_lid_raise: 0.16,
        lid_anger_tilt: 0.0,
        brow_lift: 0.30,
        brow_furrow: 0.0,
        iris_scale: 1.02,
        eye_look_rad: [0.06, 0.06],
        jaw_open: 0.96,
        tongue_blep: 0.0,
        whisker_twitch_rad: 0.08,
        smile_seam_weight: 0.0,
    };
    p
}

/// Ref Sheet 2 Top-Right: Low muscular braced bite/carry hunch with IK paws & tight `> <` squint!
fn build_bite_carry_pose(t: f32) -> FerretPose {
    let mut p = FerretPose::rest();
    // Keep muscular arched hunch while holding chest/shoulders high enough that elbows clear Y = 0.0!
    p.set_offset(FerretBone::Pelvis, [0.0, -0.020, -0.010]);
    p.set_euler(FerretBone::Pelvis, [0.04, 0.0, 0.0]);
    p.set_euler(FerretBone::SpineMid, [0.14, 0.0, 0.0]);
    p.set_euler(FerretBone::Chest, [-0.16, 0.0, 0.0]);
    p.set_euler(FerretBone::Neck, [0.08, 0.0, 0.0]);
    p.set_euler(FerretBone::Head, [-0.22, -0.10, 0.06]);

    p.set_euler(FerretBone::EarL, [-0.16, -0.16, 0.20]);
    p.set_euler(FerretBone::EarR, [-0.16, 0.16, -0.20]);

    // Braced sturdy paws planted cleanly on Y = 0.0 with front elbows lifted well clear of floor.
    solve_all_ground_paws_ik(
        &mut p,
        GroundPawTargets {
            front_l: [0.134, PAW_SOLE_OFFSET_M, 0.268],
            front_r: [-0.134, PAW_SOLE_OFFSET_M, 0.236],
            rear_l: [0.136, PAW_SOLE_OFFSET_M, -0.252],
            rear_r: [-0.136, PAW_SOLE_OFFSET_M, -0.222],
            front_rot_l: Quat::from_euler_yxz([0.0, 0.10, 0.0]),
            front_rot_r: Quat::from_euler_yxz([0.0, -0.10, 0.0]),
            rear_rot_l: Quat::from_euler_yxz([0.0, 0.08, 0.0]),
            rear_rot_r: Quat::from_euler_yxz([0.0, -0.08, 0.0]),
        },
    );

    let sway = (t * 4.5).sin() * 0.08;
    p.set_euler(FerretBone::Tail0, [0.42, sway, 0.0]);
    p.set_euler(FerretBone::Tail1, [0.34, sway, 0.0]);
    p.set_euler(FerretBone::Tail2, [0.24, sway, 0.0]);
    p.set_euler(FerretBone::Tail3, [0.14, sway, 0.0]);

    apply_bite_carry_overlay(&mut p, t);
    p
}

/// Ref Sheet 2 Bottom-Left: Melted pancake sleepy sploot with tucked forward paws (no airplane
/// wings!), splayed hind legs, flat tail, heavy eyelids & pink blep tongue!
pub fn build_sleepy_sploot_pose(t: f32) -> FerretPose {
    let breath = (t * 1.6).sin();
    let mut p = FerretPose::rest();
    // Apply melt scale once at Pelvis (never compounding across SpineMid -> Chest -> Head/paws).
    p.set_offset(FerretBone::Pelvis, [0.0, -0.118, 0.0]);
    p.set_scale(FerretBone::Pelvis, [1.06, 0.90, 1.03]);
    p.set_scale(
        FerretBone::SpineMid,
        [1.0 + breath * 0.015, 1.0 + breath * 0.018, 1.0],
    );
    p.set_scale(FerretBone::Chest, [1.0, 1.0, 1.0]);

    p.set_euler(FerretBone::Pelvis, [-0.02, 0.0, 0.0]);
    p.set_euler(FerretBone::SpineMid, [-0.06, 0.0, 0.0]);
    p.set_euler(FerretBone::Chest, [0.14, 0.0, 0.0]);
    p.set_offset(FerretBone::Neck, [0.0, -0.042, 0.022]);
    p.set_euler(FerretBone::Neck, [0.42, 0.0, 0.0]);
    p.set_euler(FerretBone::Head, [-0.42, 0.08, 0.10]);

    p.set_euler(FerretBone::EarL, [-0.08, -0.10, 0.22]);
    p.set_euler(FerretBone::EarR, [-0.08, 0.10, -0.22]);

    // Cozy tucked-forward front paws resting beside the chin (no stiff sideways airplane wings!),
    // paired with classic frog-dog splayed hind legs stretched flat back behind!
    solve_all_ground_paws_ik(
        &mut p,
        GroundPawTargets {
            front_l: [0.102, 0.040, 0.405],
            front_r: [-0.102, 0.040, 0.405],
            rear_l: [0.168, 0.042, -0.440],
            rear_r: [-0.168, 0.042, -0.440],
            front_rot_l: Quat::from_euler_yxz([0.04, -0.08, 0.0]),
            front_rot_r: Quat::from_euler_yxz([0.04, 0.08, 0.0]),
            rear_rot_l: Quat::from_euler_yxz([0.65, -0.22, 0.18]),
            rear_rot_r: Quat::from_euler_yxz([0.65, 0.22, -0.18]),
        },
    );

    // Tail resting completely flat and relaxed on the floor behind.
    p.set_euler(FerretBone::Tail0, [-0.26, 0.08, 0.0]);
    p.set_euler(FerretBone::Tail1, [-0.20, 0.06, 0.0]);
    p.set_euler(FerretBone::Tail2, [-0.28, -0.04, 0.0]);
    p.set_euler(FerretBone::Tail3, [-0.30, -0.08, 0.0]);

    p.face = FerretFacePose {
        upper_lid_close: 0.72,
        lower_lid_raise: 0.28,
        lid_anger_tilt: -0.06,
        brow_lift: -0.10,
        brow_furrow: 0.0,
        iris_scale: 0.96,
        eye_look_rad: [0.0, -0.08],
        jaw_open: 0.14,
        tongue_blep: 1.0,
        whisker_twitch_rad: -0.06,
        smile_seam_weight: 0.40,
    };
    p
}

/// Ref Sheet 2 Bottom-Right: Startled skid-stop! Braced front paws on `Y = 0.0`, rump high,
/// crisp puffed tail (`[1.10, 1.10, 1.02]` on `Tail0` only), wide `O_O` shock!
pub(super) fn build_startled_skid_pose(t: f32) -> FerretPose {
    let quiver = (t * 36.0).sin() * 0.016;
    let mut p = FerretPose::rest();
    p.set_offset(FerretBone::Pelvis, [0.0, 0.012, -0.02]);
    p.set_euler(FerretBone::Pelvis, [0.22, 0.0, quiver]);
    p.set_euler(FerretBone::SpineMid, [0.10, 0.0, -quiver]);
    p.set_euler(FerretBone::Chest, [-0.22, 0.0, quiver]);
    p.set_euler(FerretBone::Neck, [-0.26, 0.0, 0.0]);
    p.set_euler(FerretBone::Head, [0.04, 0.08, -0.04]);

    p.set_euler(FerretBone::EarL, [0.16, 0.12, -0.18]);
    p.set_euler(FerretBone::EarR, [0.16, -0.12, 0.18]);

    // Front paws braced straight forward skidding cleanly ON Y = 0.0; hind paws planted!
    solve_all_ground_paws_ik(
        &mut p,
        GroundPawTargets {
            front_l: [0.126, PAW_SOLE_OFFSET_M, 0.340],
            front_r: [-0.126, PAW_SOLE_OFFSET_M, 0.320],
            rear_l: [0.126, PAW_SOLE_OFFSET_M, -0.245],
            rear_r: [-0.126, PAW_SOLE_OFFSET_M, -0.235],
            front_rot_l: Quat::from_euler_yxz([-0.12, 0.10, 0.0]),
            front_rot_r: Quat::from_euler_yxz([-0.12, -0.10, 0.0]),
            rear_rot_l: Quat::from_euler_yxz([0.0, 0.08, 0.0]),
            rear_rot_r: Quat::from_euler_yxz([0.0, -0.08, 0.0]),
        },
    );

    // Crisp puffed upright tail (scaled ONLY at Tail0 so child scales never compound!).
    p.set_euler(FerretBone::Tail0, [0.50, quiver * 2.0, 0.0]);
    p.set_euler(FerretBone::Tail1, [0.42, -quiver * 2.0, 0.0]);
    p.set_euler(FerretBone::Tail2, [0.28, quiver * 2.0, 0.0]);
    p.set_euler(FerretBone::Tail3, [0.18, 0.0, 0.0]);
    p.set_scale(FerretBone::Tail0, [1.10, 1.10, 1.02]);

    p.face = FerretFacePose {
        upper_lid_close: 0.0,
        lower_lid_raise: 0.0,
        lid_anger_tilt: -0.10,
        brow_lift: 0.58,
        brow_furrow: 0.0,
        iris_scale: 0.54,
        eye_look_rad: [0.02, 0.02],
        jaw_open: 0.72,
        tongue_blep: 0.0,
        whisker_twitch_rad: 0.14,
        smile_seam_weight: 0.0,
    };
    p
}
