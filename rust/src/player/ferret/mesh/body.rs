//! Seamless high-resolution torso, widened creamy throat/chest ruff, and organic coat markings.
//!
//! Stations progress front-to-back (head base -> nape -> chest -> spine -> rump) so `UV.y`
//! increases along natural mustelid hair-flow direction. Upper neck widens smoothly into the
//! skull cheeks with dual `Neck` + `Head` skin weights while leaving forward mouth clearance.

use super::{
    FUR_ALPHA_BODY_PLUSH, FUR_ALPHA_RUFF_FLUFF, FUR_CREAM, FUR_CREAM_BRIGHT, FUR_CROWN_BROWN,
    FUR_DARK_CHOC, FUR_SANDY_TAN, FUR_WARM_SABLE, LoftStation, SkinnedMeshBuffer, TuftSpec,
    blend_col, chain_weights, organic_noise3, push_pointed_tuft, push_skinned_loft, smoothstep,
    with_alpha,
};
use crate::player::ferret::skeleton::FerretBone;

const TORSO_RADIAL_SEGS: usize = 44;
const TORSO_UV_FLOW_SCALE: f32 = 2.6;

/// Shared anchor coat color helper so torso shoulder/haunch sleeves match limb origins seamlessly.
pub(crate) fn torso_shoulder_sleeve_color(wp: [f32; 3]) -> [f32; 4] {
    let side_abs = wp[0].abs();
    let n = organic_noise3(wp);
    let sh_z = 1.0 - smoothstep(0.08, 0.24, (wp[2] - 0.195).abs() + n * 0.016);
    let sh_y = 1.0 - smoothstep(0.24, 0.42, wp[1] + n * 0.014);
    let sh_x = smoothstep(0.045, 0.130, side_abs);
    let sleeve = (sh_z * sh_y * sh_x).clamp(0.0, 1.0);
    let mid = blend_col(FUR_SANDY_TAN, FUR_WARM_SABLE, smoothstep(0.05, 0.48, sleeve));
    let rich = blend_col(mid, FUR_CROWN_BROWN, smoothstep(0.45, 0.95, sleeve) * 0.70);
    blend_col(rich, FUR_DARK_CHOC, sleeve * smoothstep(0.22, 0.11, wp[1]) * 0.45)
}

pub(crate) fn build_torso_and_neck(fur: &mut SkinnedMeshBuffer) {
    // Spine chain indices: 0=Head, 1=Neck, 2=Chest, 3=SpineMid, 4=Pelvis.
    // Front-to-back order ensures UV.y increases strictly along natural hair flow!
    let profile: [([f32; 3], f32, f32, f32); 28] = [
        ([0.0, 0.568, 0.340], 0.016, 0.016, 0.00), // Sealed inside skull center
        ([0.0, 0.556, 0.336], 0.052, 0.050, 0.04),
        ([0.0, 0.536, 0.328], 0.088, 0.080, 0.16), // Upper skull-base overlap
        ([0.0, 0.512, 0.320], 0.098, 0.086, 0.34), // Trim sculpted throat under cheeks (no column!)
        ([0.0, 0.486, 0.312], 0.104, 0.090, 0.58), // Cleared cleanly behind lower jaw floor
        ([0.0, 0.458, 0.304], 0.110, 0.098, 0.84), // Graceful S-curve neck
        ([0.0, 0.430, 0.296], 0.116, 0.108, 1.06), // Mid neck blended smoothly to Neck+Head
        ([0.0, 0.398, 0.282], 0.124, 0.118, 1.28), // Soft throat widening into chest ruff
        ([0.0, 0.364, 0.264], 0.132, 0.128, 1.48), // Upper chest ruff swell
        ([0.0, 0.330, 0.240], 0.140, 0.136, 1.68), // Fluffy creamy chest bib
        ([0.0, 0.304, 0.208], 0.145, 0.140, 1.88), // Broad shoulders
        ([0.0, 0.298, 0.166], 0.144, 0.138, 2.08), // Mid shoulders
        ([0.0, 0.304, 0.118], 0.142, 0.136, 2.30), // Supple behind forelegs
        ([0.0, 0.316, 0.064], 0.146, 0.140, 2.54), // Rising graceful mustelid arch
        ([0.0, 0.326, 0.006], 0.153, 0.145, 2.78), // Mid-back arch approach
        ([0.0, 0.328, -0.052], 0.159, 0.149, 3.04), // Classic ferret mid-back apex
        ([0.0, 0.320, -0.112], 0.167, 0.154, 3.28), // Lower back flowing into pear haunch
        ([0.0, 0.305, -0.172], 0.175, 0.159, 3.50), // Upper flank sweep
        ([0.0, 0.288, -0.232], 0.180, 0.162, 3.70), // Full pear-shaped haunch swell
        ([0.0, 0.270, -0.290], 0.176, 0.159, 3.86), // Mid-hip
        ([0.0, 0.254, -0.342], 0.162, 0.147, 3.96), // Taper toward lush tail root
        ([0.0, 0.240, -0.386], 0.138, 0.126, 4.00), // Plush rump curve
        ([0.0, 0.228, -0.418], 0.104, 0.096, 4.00),
        ([0.0, 0.218, -0.440], 0.068, 0.064, 4.00),
        ([0.0, 0.210, -0.452], 0.038, 0.036, 4.00),
        ([0.0, 0.206, -0.458], 0.020, 0.019, 4.00),
        ([0.0, 0.204, -0.461], 0.010, 0.010, 4.00),
        ([0.0, 0.203, -0.462], 0.004, 0.004, 4.00),
    ];

    let spine_chain = [
        FerretBone::Head,
        FerretBone::Neck,
        FerretBone::Chest,
        FerretBone::SpineMid,
        FerretBone::Pelvis,
    ];

    let stations: Vec<LoftStation> = profile
        .iter()
        .enumerate()
        .map(|(i, &(center, rx, ry, s))| {
            let (bones, weights) = chain_weights(&spine_chain, s);
            LoftStation {
                center,
                rx,
                ry,
                v_uv: i as f32 / (profile.len() - 1) as f32 * TORSO_UV_FLOW_SCALE,
                bones,
                weights,
            }
        })
        .collect();

    let n_last = (profile.len() - 1) as f32;
    push_skinned_loft(fur, &stations, TORSO_RADIAL_SEGS, true, true, |si, ang, wp, nrm| {
        let t = si as f32 / n_last;
        let noise_a = organic_noise3(wp);
        let noise_b = organic_noise3([wp[0] * 1.9 + 0.4, wp[1] * 2.1, wp[2] * 1.7 - 0.3]);

        // Warm sandy-tan flank base with organic dorsal saddle shading (zero stair-stepping!).
        let mut col = with_alpha(FUR_SANDY_TAN, FUR_ALPHA_BODY_PLUSH);
        let top_mask = smoothstep(0.12, 0.86, nrm[1] + noise_a * 0.14)
            * smoothstep(0.06, 0.28, 1.0 - t);
        col = blend_col(
            col,
            with_alpha(FUR_WARM_SABLE, FUR_ALPHA_BODY_PLUSH + 0.04),
            top_mask * 0.78,
        );

        // Rich darker crown-brown nape leading cleanly from head crown down upper neck back.
        let nape_mask = smoothstep(0.46, 0.14, t) * smoothstep(-0.22, 0.56, -nrm[2] + noise_a * 0.12);
        col = blend_col(
            col,
            with_alpha(FUR_CROWN_BROWN, FUR_ALPHA_BODY_PLUSH + 0.02),
            nape_mask * 0.84,
        );

        // Smooth organic creamy belly, throat & plush chest bib!
        let belly_mask = smoothstep(-0.08, -0.58, nrm[1] + noise_a * 0.11);
        let throat_bib = smoothstep(0.46, 0.20, t) * smoothstep(0.10, 0.72, nrm[2] + noise_a * 0.10);
        let cream_w = belly_mask.max(throat_bib);
        let ruff_zone = smoothstep(0.44, 0.22, t)
            * smoothstep(0.08, 0.65, nrm[2])
            * smoothstep(0.10, 0.24, t);
        let belly_alpha = FUR_ALPHA_BODY_PLUSH + (FUR_ALPHA_RUFF_FLUFF - FUR_ALPHA_BODY_PLUSH) * ruff_zone;
        let cream_col = blend_col(FUR_CREAM, FUR_CREAM_BRIGHT, ruff_zone * 0.62);
        col = blend_col(col, with_alpha(cream_col, belly_alpha), cream_w);

        // Subtle organic shoulder/hip wash matching upper leg coats seamlessly.
        let side_abs = wp[0].abs();
        let sh_z = 1.0 - smoothstep(0.08, 0.24, (wp[2] - 0.195).abs() + noise_a * 0.016);
        let sh_y = 1.0 - smoothstep(0.24, 0.42, wp[1] + noise_a * 0.014);
        let sh_x = smoothstep(0.045, 0.128, side_abs);
        let sh_w = (sh_z * sh_y * sh_x).clamp(0.0, 1.0);
        col = blend_col(col, with_alpha(torso_shoulder_sleeve_color(wp), FUR_ALPHA_BODY_PLUSH), sh_w * 0.92);

        // Organic warm sable haunch wash blending seamlessly into rear thigh anchors.
        let hip_z = 1.0 - smoothstep(0.10, 0.26, (wp[2] + 0.245).abs() + noise_a * 0.020);
        let hip_y = 1.0 - smoothstep(0.22, 0.39, wp[1] + noise_a * 0.016);
        let hip_x = smoothstep(0.050, 0.132, side_abs);
        let hip_w = (hip_z * hip_y * hip_x).clamp(0.0, 1.0);
        col = blend_col(
            col,
            with_alpha(FUR_WARM_SABLE, FUR_ALPHA_BODY_PLUSH + 0.06),
            hip_w * 0.78,
        );
        col = blend_col(
            col,
            with_alpha(FUR_CROWN_BROWN, FUR_ALPHA_BODY_PLUSH + 0.04),
            hip_w * smoothstep(0.26, 0.13, wp[1]) * 0.56,
        );

        // Subtle anatomical contour sculpting: soft chest ruff swell + shoulder/haunch curve.
        let chest_ruff_disp = throat_bib * smoothstep(0.18, 0.38, t) * (1.0 - smoothstep(0.38, 0.48, t)) * 0.014;
        let sh_bump = sh_w * 0.010;
        let hip_bump = hip_w * 0.012;
        let micro_fluff = (noise_a * 0.0030 + noise_b * 0.0018 + (ang * 7.0 + t * 14.0).sin() * 0.0015)
            * smoothstep(0.08, 0.92, t);
        let disp = chest_ruff_disp + sh_bump + hip_bump + micro_fluff;

        // Extra-fluffy haunch rim fur along rear curve for soft plush silhouette.
        let haunch_fluff = smoothstep(0.62, 0.78, t) * (1.0 - smoothstep(0.84, 0.95, t)) * smoothstep(0.08, 0.15, side_abs);
        col[3] = col[3].max(FUR_ALPHA_BODY_PLUSH + 0.20 * haunch_fluff).clamp(0.0, 1.0);

        (col, disp)
    });

    build_chest_ruff_tufts(fur);
}

/// Soft overlapping creamy fur tufts cascading naturally down the upper chest & throat bib.
fn build_chest_ruff_tufts(fur: &mut SkinnedMeshBuffer) {
    let (chest_b, chest_w) = chain_weights(&[FerretBone::Neck, FerretBone::Chest], 0.62);
    let specs: [([f32; 3], f32, f32, f32, [f32; 3]); 5] = [
        ([0.000, 0.368, 0.356], 0.036, 0.016, 0.072, [-2.56, 0.0, 0.0]),
        ([0.036, 0.376, 0.348], 0.028, 0.014, 0.064, [-2.50, -0.22, -0.14]),
        ([-0.036, 0.376, 0.348], 0.028, 0.014, 0.064, [-2.50, 0.22, 0.14]),
        ([0.058, 0.394, 0.326], 0.024, 0.013, 0.054, [-2.42, -0.38, -0.18]),
        ([-0.058, 0.394, 0.326], 0.024, 0.013, 0.054, [-2.42, 0.38, 0.18]),
    ];
    for (pos, rx, rz, h, euler) in specs {
        push_pointed_tuft(
            fur,
            TuftSpec {
                base_pos: pos,
                base_rx: rx,
                base_rz: rz,
                height: h,
                curve_back: 0.14,
                euler_yxz: euler,
                base_col: with_alpha(FUR_CREAM, FUR_ALPHA_RUFF_FLUFF),
                tip_col: with_alpha(FUR_CREAM_BRIGHT, 0.98),
                bones: chest_b,
                weights: chest_w,
            },
        );
    }
}
