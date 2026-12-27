//! Seamless anatomical legs, shoulder-blade & pear-shaped haunch transitions,
//! soft overlapping shoulder/haunch fur-tuft collars, plump 4-toed paws (`COLOR.a = 0.26..0.36`),
//! glossy pink paw pads on `nose_tongue`, and delicate curved dark claws.

use super::body::torso_shoulder_sleeve_color;
use super::{
    CLAW_DARK, FUR_ALPHA_LIMB_PLUSH, FUR_ALPHA_PAW_SLEEK, FUR_CROWN_BROWN, FUR_DARK_CHOC,
    FUR_SANDY_TAN, FUR_WARM_SABLE, LoftStation, NOSE_NOSTRIL, NOSE_PINK, SkinnedMeshBuffer,
    TuftSpec, blend_col, chain_weights, lerp, organic_noise3, push_pointed_tuft,
    push_skinned_ellipsoid, push_skinned_loft, rigid_bone, smoothstep, with_alpha,
};
use crate::player::ferret::skeleton::FerretBone;

const LEG_RADIAL_SEGS: usize = 22;
const LEG_UV_FLOW_SCALE: f32 = 1.35;

pub(crate) fn build_all_legs_and_paws(
    fur: &mut SkinnedMeshBuffer,
    nose_tongue: &mut SkinnedMeshBuffer,
    details: &mut SkinnedMeshBuffer,
) {
    let legs: [(FerretBone, FerretBone, FerretBone, FerretBone, f32, bool); 4] = [
        (
            FerretBone::Chest,
            FerretBone::FrontUpperL,
            FerretBone::FrontLowerL,
            FerretBone::FrontPawL,
            1.0,
            true,
        ),
        (
            FerretBone::Chest,
            FerretBone::FrontUpperR,
            FerretBone::FrontLowerR,
            FerretBone::FrontPawR,
            -1.0,
            true,
        ),
        (
            FerretBone::Pelvis,
            FerretBone::RearUpperL,
            FerretBone::RearLowerL,
            FerretBone::RearPawL,
            1.0,
            false,
        ),
        (
            FerretBone::Pelvis,
            FerretBone::RearUpperR,
            FerretBone::RearLowerR,
            FerretBone::RearPawR,
            -1.0,
            false,
        ),
    ];

    for (root_b, upper_b, lower_b, paw_b, side, is_front) in legs {
        build_single_leg(fur, nose_tongue, details, root_b, upper_b, lower_b, paw_b, side, is_front);
    }
}

#[allow(clippy::too_many_arguments)]
fn build_single_leg(
    fur: &mut SkinnedMeshBuffer,
    nose_tongue: &mut SkinnedMeshBuffer,
    details: &mut SkinnedMeshBuffer,
    root_b: FerretBone,
    upper_b: FerretBone,
    lower_b: FerretBone,
    paw_b: FerretBone,
    side: f32,
    is_front: bool,
) {
    let p_up = upper_b.rest_world_pos_m();
    let p_lo = lower_b.rest_world_pos_m();
    let p_pw = paw_b.rest_world_pos_m();

    // Deep scapula/shoulder-blade (front) or pear-shaped haunch (rear) anchor tucked wholly inside torso
    // (low enough that the tilted anchor cap never pokes through the dorsal flank!).
    let p_anchor = [
        p_up[0] - side * if is_front { 0.048 } else { 0.054 },
        p_up[1] + if is_front { 0.044 } else { 0.046 },
        p_up[2] + if is_front { -0.016 } else { 0.014 },
    ];
    let p_blend_top = [
        lerp(p_anchor[0], p_up[0], 0.45),
        lerp(p_anchor[1], p_up[1], 0.45),
        lerp(p_anchor[2], p_up[2], 0.45),
    ];
    let p_mid_up = [
        lerp(p_up[0], p_lo[0], 0.48),
        lerp(p_up[1], p_lo[1], 0.48),
        lerp(p_up[2], p_lo[2], 0.48),
    ];
    let p_mid_lo = [
        lerp(p_lo[0], p_pw[0], 0.45),
        lerp(p_lo[1], p_pw[1], 0.45),
        lerp(p_lo[2], p_pw[2], 0.45),
    ];
    let p_wrist = [
        lerp(p_lo[0], p_pw[0], 0.84),
        lerp(p_lo[1], p_pw[1], 0.84),
        lerp(p_lo[2], p_pw[2], 0.84),
    ];
    let p_sole = [p_pw[0], 0.019, p_pw[2] + 0.010];

    let thigh_rx = if is_front { 0.066 } else { 0.078 };
    let thigh_ry = if is_front { 0.080 } else { 0.102 };
    let leg_chain = [root_b, upper_b, lower_b, paw_b];

    // 11 stations: broad organic upper transition tapering smoothly to a trim wrist & plump paw.
    let pts: [([f32; 3], f32, f32, f32); 11] = [
        (p_anchor, thigh_rx * 1.02, thigh_ry * 0.98, 0.00),
        (p_blend_top, thigh_rx * 1.04, thigh_ry * 1.02, 0.30),
        (p_up, thigh_rx * 0.98, thigh_ry * 1.00, 0.80),
        (p_mid_up, thigh_rx * 0.85, thigh_ry * 0.86, 1.30),
        (lerp3(p_mid_up, p_lo, 0.52), thigh_rx * 0.71, thigh_ry * 0.68, 1.72),
        (p_lo, 0.049, 0.053, 2.02),
        (p_mid_lo, 0.042, 0.045, 2.40),
        (lerp3(p_mid_lo, p_wrist, 0.58), 0.038, 0.041, 2.70),
        (p_wrist, 0.036, 0.039, 2.88),
        (p_pw, 0.040, 0.043, 2.97),
        (p_sole, 0.041, 0.039, 3.00),
    ];

    let stations: Vec<LoftStation> = pts
        .iter()
        .enumerate()
        .map(|(i, &(center, rx, ry, s))| {
            let (bones, weights) = chain_weights(&leg_chain, s);
            LoftStation {
                center,
                rx,
                ry,
                v_uv: i as f32 / (pts.len() - 1) as f32 * LEG_UV_FLOW_SCALE,
                bones,
                weights,
            }
        })
        .collect();

    let n_last = (pts.len() - 1) as f32;
    push_skinned_loft(fur, &stations, LEG_RADIAL_SEGS, true, true, |si, _, wp, nrm| {
        let t = si as f32 / n_last;
        let noise = organic_noise3([wp[0] * 1.8, wp[1] * 1.8, wp[2] * 1.8]);

        // Match torso flank coat seamlessly across upper shoulder/haunch before feathering to socks.
        let anchor_col = if is_front {
            blend_col(FUR_SANDY_TAN, torso_shoulder_sleeve_color(wp), smoothstep(0.0, 0.34, t))
        } else {
            blend_col(FUR_SANDY_TAN, FUR_WARM_SABLE, smoothstep(0.04, 0.42, t + noise * 0.04))
        };
        let mid_brown = blend_col(anchor_col, FUR_CROWN_BROWN, smoothstep(0.28, 0.68, t + noise * 0.05));
        let base_rgb = blend_col(mid_brown, FUR_DARK_CHOC, smoothstep(0.58, 0.94, t + noise * 0.05));
        let sock_rgb = blend_col(base_rgb, FUR_DARK_CHOC, smoothstep(0.11, 0.02, wp[1]) * 0.45);

        // Plush upper shoulder/haunch (`0.82` -> seamless fur-shell transition with zero grazing blades)
        // feathers smoothly down into sleek low-shell wrist/paw.
        let upper_fluff = 0.82 + (FUR_ALPHA_LIMB_PLUSH - 0.82) * smoothstep(0.08, 0.42, t);
        let alpha = upper_fluff + (FUR_ALPHA_PAW_SLEEK - upper_fluff) * smoothstep(0.60, 0.90, t);

        // Medial flattening + lateral pear-shaped haunch swell eliminates hard peg intersection.
        let outer_w = smoothstep(-0.2, 0.8, nrm[0] * side);
        let flare = (1.0 - smoothstep(0.06, 0.46, t)) * outer_w * if is_front { 0.010 } else { 0.015 };
        (with_alpha(sock_rgb, alpha), flare + noise * 0.0014 * (1.0 - t))
    });

    build_paw_toes_pads_claws(fur, nose_tongue, details, paw_b, p_pw, side);
}

/// Plump sleek 4-toed paw (`COLOR.a = 0.26..0.36`), glossy pink paw pads (`nose_tongue`),
/// and delicate tapered dark claws (`matte_details`), grounded cleanly at `Y = 0.0`.
fn build_paw_toes_pads_claws(
    fur: &mut SkinnedMeshBuffer,
    nose_tongue: &mut SkinnedMeshBuffer,
    details: &mut SkinnedMeshBuffer,
    paw_b: FerretBone,
    p_pw: [f32; 3],
    side: f32,
) {
    let (pb, pw) = rigid_bone(paw_b);
    let sleek_choc = with_alpha(FUR_DARK_CHOC, FUR_ALPHA_PAW_SLEEK);

    // Main plump paw dome resting right on Y = 0.000.
    push_skinned_ellipsoid(
        fur,
        [p_pw[0], 0.021, p_pw[2] + 0.026],
        [0.042, 0.021, 0.049],
        [0.0, side * 0.06, 0.0],
        10,
        14,
        |_, u| {
            let a = FUR_ALPHA_PAW_SLEEK + 0.05 * smoothstep(-0.3, 0.7, u[1]);
            with_alpha(FUR_DARK_CHOC, a)
        },
        pb,
        pw,
    );

    // Glossy pink metacarpal/metatarsal main palm pad on `nose_tongue` (grounded flush at Y=0.0005).
    push_skinned_ellipsoid(
        nose_tongue,
        [p_pw[0], 0.0052, p_pw[2] + 0.026],
        [0.022, 0.0046, 0.020],
        [0.0, side * 0.06, 0.0],
        8,
        12,
        |local, _| {
            let edge = ((local[0] / 0.022).powi(2) + (local[2] / 0.020).powi(2)).sqrt();
            blend_col(NOSE_PINK, NOSE_NOSTRIL, smoothstep(0.65, 1.0, edge) * 0.35)
        },
        pb,
        pw,
    );

    // 4 plump splayed toes with digital pink toe beans and delicate tapered dark claws.
    let toe_specs: [(f32, f32, f32); 4] = [
        (-0.026, 0.058, -0.25),
        (-0.009, 0.068, -0.08),
        (0.009, 0.068, 0.08),
        (0.026, 0.058, 0.25),
    ];
    for (tx, tz, yaw) in toe_specs {
        let toe_pos = [p_pw[0] + tx, 0.0145, p_pw[2] + tz];
        push_skinned_ellipsoid(
            fur,
            toe_pos,
            [0.0115, 0.0125, 0.021],
            [0.06, yaw + side * 0.05, 0.0],
            8,
            10,
            |_, _| sleek_choc,
            pb,
            pw,
        );
        // Cute glossy pink toe bean pad flush on underside (`min_y = 0.0005`).
        push_skinned_ellipsoid(
            nose_tongue,
            [toe_pos[0], 0.0044, toe_pos[2] + 0.004],
            [0.0076, 0.0038, 0.0092],
            [0.0, yaw + side * 0.05, 0.0],
            6,
            8,
            |_, _| NOSE_PINK,
            pb,
            pw,
        );
        // Delicate tapered dark claw curving softly forward above the floor plane.
        push_pointed_tuft(
            details,
            TuftSpec {
                base_pos: [toe_pos[0] + yaw.sin() * 0.006, 0.012, toe_pos[2] + 0.014],
                base_rx: 0.0038,
                base_rz: 0.0042,
                height: 0.014,
                curve_back: 0.28,
                euler_yxz: [1.72, yaw + side * 0.05, 0.0],
                base_col: CLAW_DARK,
                tip_col: CLAW_DARK,
                bones: pb,
                weights: pw,
            },
        );
    }
}

#[inline]
fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [lerp(a[0], b[0], t), lerp(a[1], b[1], t), lerp(a[2], b[2], t)]
}
