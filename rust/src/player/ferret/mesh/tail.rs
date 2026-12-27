//! Lush scalloped bottle-brush 4-bone tail (`22×16` loft) with smooth Catmull-Rom spline,
//! organic fur-rib undulation, full plush fur-shell alpha (`0.88..1.00`), and flush layered
//! overlapping fur plumes (zero sharp protruding spikes).

use super::{
    FUR_ALPHA_TAIL_FLUFF, FUR_CROWN_BROWN, FUR_DARK_CHOC, FUR_SANDY_TAN, FUR_WARM_SABLE,
    LoftStation, SkinnedMeshBuffer, TuftSpec, add3, blend_col, catmull_rom3, chain_weights,
    organic_noise3, push_pointed_tuft, push_skinned_loft, smoothstep, sub3, with_alpha,
};
use crate::player::ferret::skeleton::FerretBone;
use std::f32::consts::PI;

const TAIL_STATIONS: usize = 22;
const TAIL_RADIAL_SEGS: usize = 16;
const TAIL_UV_FLOW_SCALE: f32 = 2.2;

pub(crate) fn build_bushy_tail(fur: &mut SkinnedMeshBuffer) {
    let tail_chain = [
        FerretBone::Pelvis,
        FerretBone::Tail0,
        FerretBone::Tail1,
        FerretBone::Tail2,
        FerretBone::Tail3,
    ];

    let p_pel = FerretBone::Pelvis.rest_world_pos_m();
    let p0 = FerretBone::Tail0.rest_world_pos_m();
    let p1 = FerretBone::Tail1.rest_world_pos_m();
    let p2 = FerretBone::Tail2.rest_world_pos_m();
    let p3 = FerretBone::Tail3.rest_world_pos_m();
    let p_tip = [0.0, p3[1] + 0.125, p3[2] - 0.042];

    // Smooth spline knots starting inside rump so base merges seamlessly.
    let knots: [[f32; 3]; 6] = [
        [0.0, p_pel[1] - 0.008, p_pel[2] - 0.068],
        p0,
        p1,
        p2,
        p3,
        p_tip,
    ];

    let mut stations = Vec::with_capacity(TAIL_STATIONS);
    let mut centers = Vec::with_capacity(TAIL_STATIONS);
    for i in 0..TAIL_STATIONS {
        let t = i as f32 / (TAIL_STATIONS - 1) as f32;
        let scaled = t * (knots.len() - 1) as f32;
        let seg = (scaled.floor() as usize).min(knots.len() - 2);
        let u = scaled - seg as f32;
        let k0 = if seg == 0 { knots[0] } else { knots[seg - 1] };
        let k1 = knots[seg];
        let k2 = knots[seg + 1];
        let k3 = if seg + 2 < knots.len() { knots[seg + 2] } else { knots[seg + 1] };
        let center = catmull_rom3(k0, k1, k2, k3, u);
        centers.push(center);

        // Lush full bottle-brush ferret tail swelling generously through mid-tail,
        // tapering warmly only near the tip into a soft rounded brush (never a thin whip!).
        let swell = (t * PI).powf(0.75).sin().max(0.0);
        let root_join = (1.0 - smoothstep(0.0, 0.24, t)) * 0.024;
        let tip_cap = 1.0 - smoothstep(0.68, 1.0, t).powf(1.35);
        let rx = (0.052 + 0.036 * swell) * (0.20 + 0.80 * tip_cap) + root_join;
        let ry = (0.055 + 0.042 * swell) * (0.20 + 0.80 * tip_cap) + root_join;

        // Map `t ∈ [0..1]` onto tail bone chain `s ∈ [0.35..4.0]`.
        let s = (0.35 + t * 3.85).clamp(0.35, 4.0);
        let (bones, weights) = chain_weights(&tail_chain, s);
        stations.push(LoftStation {
            center,
            rx: rx.max(0.008),
            ry: ry.max(0.008),
            v_uv: t * TAIL_UV_FLOW_SCALE,
            bones,
            weights,
        });
    }

    let n_last = (TAIL_STATIONS - 1) as f32;
    push_skinned_loft(fur, &stations, TAIL_RADIAL_SEGS, true, true, |si, ang, wp, _| {
        let t = si as f32 / n_last;
        let noise = organic_noise3([wp[0] * 2.1, wp[1] * 2.1, wp[2] * 2.1]);

        // Seamless rump sandy/sable -> warm crown brown -> velvety dark-chocolate bottle-brush tip.
        let rump_mix = blend_col(FUR_SANDY_TAN, FUR_WARM_SABLE, smoothstep(0.0, 0.28, t));
        let mid_col = blend_col(rump_mix, FUR_CROWN_BROWN, smoothstep(0.16, 0.56, t + noise * 0.05));
        let rgb = blend_col(mid_col, FUR_DARK_CHOC, smoothstep(0.46, 0.88, t + noise * 0.05));
        let alpha = (0.88 + (FUR_ALPHA_TAIL_FLUFF - 0.88) * smoothstep(0.06, 0.26, t)).clamp(0.88, 1.0);

        // Organic staggered fur-rib undulation & soft backward chevron scallops along silhouette.
        let env = smoothstep(0.06, 0.22, t) * (1.0 - smoothstep(0.84, 1.0, t));
        let rib_a = (ang * 5.0 + t * 18.0).sin() * 0.0068;
        let rib_b = (ang * 8.0 - t * 24.0 + 1.1).cos() * 0.0038;
        let scallop = (t * 9.5 * PI).sin().abs() * 0.0065;
        let disp = (rib_a + rib_b + scallop) * env;
        (with_alpha(rgb, alpha), disp)
    });

    // Flush layered overlapping chevron fur plumes nestled snugly along the full bottle-brush envelope.
    let tier_indices: [(usize, f32, f32, f32); 3] = [
        (6, 0.048, 0.026, 0.095),
        (11, 0.046, 0.025, 0.092),
        (15, 0.036, 0.020, 0.076),
    ];
    for (ci, rx, rz, len) in tier_indices {
        let base_c = centers[ci];
        let next_c = centers[(ci + 2).min(TAIL_STATIONS - 1)];
        let dir = sub3(next_c, base_c);
        // `rotate_yxz([pitch_x, 0, 0], [0, 1, 0]) = [0, cos(pitch_x), sin(pitch_x)]`,
        // so `atan2(dir.z, dir.y)` aims plume `+Y` strictly along the sweeping spline tangent.
        let pitch_x = dir[2].atan2(dir[1]);
        let t = ci as f32 / n_last;
        let s = (0.35 + t * 3.85).clamp(0.35, 4.0);
        let (bones, weights) = chain_weights(&tail_chain, s);
        let c0 = with_alpha(
            blend_col(FUR_CROWN_BROWN, FUR_DARK_CHOC, smoothstep(0.28, 0.72, t)),
            0.94,
        );
        let c1 = with_alpha(
            blend_col(FUR_CROWN_BROWN, FUR_DARK_CHOC, smoothstep(0.18, 0.62, t)),
            0.99,
        );

        let offsets: [([f32; 3], f32, f32); 4] = [
            ([0.0, 0.022, 0.010], 0.0, 0.0),
            ([0.0, -0.018, -0.008], 0.0, 0.0),
            ([0.022, 0.002, 0.000], 0.12, -0.08),
            ([-0.022, 0.002, 0.000], -0.12, 0.08),
        ];
        for (off, yaw_add, roll_add) in offsets {
            push_pointed_tuft(
                fur,
                TuftSpec {
                    base_pos: add3(base_c, off),
                    base_rx: rx,
                    base_rz: rz,
                    height: len,
                    curve_back: 0.02,
                    euler_yxz: [pitch_x, yaw_add, roll_add],
                    base_col: c0,
                    tip_col: c1,
                    bones,
                    weights,
                },
            );
        }
    }
}
