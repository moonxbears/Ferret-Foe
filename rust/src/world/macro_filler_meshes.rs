//! Pure-Rust builders for 15 smooth, softly rounded toy-box single-surface vertex-colored
//! macro filler meshes used to dress distant hillsides, alpine slopes, rocky
//! coastlines, rural fields, forest floors, pocket plazas, camps, and shorelines
//! across the 4.0 × 2.2 km island.
//!
//! Every mesh extends a deep foundation skirt below `y = 0.0` so hillside slopes
//! never expose hollow or floating undersides. Foliage meshes encode a `COLOR.a`
//! wind-sway mask (`0.0` grounded trunks/bases/stone/wood → `0.70..=1.0` sunlit tips)
//! for `foliage.gdshader`; solid stone/timber/hay/cargo meshes keep `COLOR.a = 1.0`
//! for `vertex_color_lit`.

use crate::world::foliage_meshes::{
    BLOSSOM_CREAM_RGB, BLOSSOM_PINK_RGB, BLOSSOM_YELLOW_RGB, BUSH_LEAF_BOT_RGB, BUSH_LEAF_MID_RGB,
    BUSH_LEAF_TOP_RGB, BushBlossomPlacement, CloudCanopyLobeSpec, FlutedPineTierSpec,
    FloweringBushMoundSpec, OAK_LEAF_BOT_RGB, OAK_LEAF_MID_RGB, OAK_LEAF_TOP_RGB,
    PINE_BARK_BOT_RGBA, PINE_BARK_TOP_RGBA, OAK_BARK_BOT_RGBA, OAK_BARK_TOP_RGBA,
    push_cloud_canopy_lobe, push_fluted_pine_tier, push_flowering_bush_mound,
};
use crate::world::mesh_batch::MeshBuffer;
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, FRAC_PI_8, PI, TAU};

/// Spec for a softly rounded pillowy clay rock boulder with a deep vertical skirt down to `y_bot_m`.
struct ClayBoulderSpec {
    center_xz: [f32; 2],
    radius_xz: [f32; 2],
    yaw_rad: f32,
    y_bot_m: f32,
    y_top_m: f32,
    phase: f32,
    bump_amp: f32,
    color_bot: [f32; 4],
    color_top: [f32; 4],
}

/// Append one smoothly rounded matte-clay boulder lobe (`COLOR.a = 1.0`) whose upper crown domes
/// softly like painted clay and whose lower walls sink deeply to `y_bot_m`.
fn push_clay_boulder(buf: &mut MeshBuffer, spec: ClayBoulderSpec) {
    let base_y = spec.y_bot_m;
    let total_h = (spec.y_top_m - base_y).max(0.5);
    let cy = base_y + total_h * 0.5;
    let r_avg = (spec.radius_xz[0] + spec.radius_xz[1]) * 0.5;
    let cx = spec.center_xz[0];
    let cz = spec.center_xz[1];
    let sx = spec.radius_xz[0] / r_avg.max(1e-4);
    let sz = spec.radius_xz[1] / r_avg.max(1e-4);
    let (sy, cy_yaw) = spec.yaw_rad.sin_cos();

    let first_vert = buf.positions.len();
    buf.push_pillowy_lobe_colored(
        [0.0, 0.0, 0.0],
        [0.0, -0.10 * total_h, 0.0],
        r_avg,
        total_h * 0.5,
        12,
        6,
        spec.bump_amp,
        spec.phase,
        0.18,
        spec.color_bot,
        spec.color_top,
    );
    // Stretch into oriented elliptical boulder and pin lower rim flush at y_bot_m.
    for i in first_vert..buf.positions.len() {
        let lp = buf.positions[i];
        let lx = lp[0] * sx;
        let lz = lp[2] * sz;
        let wx = cx + lx * cy_yaw - lz * sy;
        let wz = cz + lx * sy + lz * cy_yaw;
        let wy = cy + lp[1];
        buf.positions[i] = [wx, wy, wz];
        let ln = buf.normals[i];
        let nx = ln[0] / sx.max(0.2);
        let nz = ln[2] / sz.max(0.2);
        let rx = nx * cy_yaw - nz * sy;
        let rz = nx * sy + nz * cy_yaw;
        let len = (rx * rx + ln[1] * ln[1] + rz * rz).sqrt().max(1e-6);
        buf.normals[i] = [rx / len, ln[1] / len, rz / len];
    }
}

/// Pure-Rust builder for a softly rounded matte-clay granite outcrop cluster with mossy tops.
///
/// Footprint radius `~5.8 m`, peak height `~5.3 m` above `y = 0.0`, bedrock skirt down to
/// `y <= -3.2 m`. Uses `COLOR.a = 1.0` for `vertex_color_lit`.
pub fn build_macro_rock_outcrop_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let bot = [0.34, 0.35, 0.36, 1.0];
    let top_stone = [0.60, 0.58, 0.54, 1.0];
    let top_moss = [0.44, 0.56, 0.36, 1.0];

    let rocks: [ClayBoulderSpec; 6] = [
        ClayBoulderSpec { center_xz: [-0.30, -0.35], radius_xz: [3.85, 3.00], yaw_rad: 0.32, y_bot_m: -3.65, y_top_m: 5.25, phase: 0.5, bump_amp: 0.06, color_bot: bot, color_top: top_stone },
        ClayBoulderSpec { center_xz: [2.45, 0.85], radius_xz: [2.80, 2.30], yaw_rad: -0.45, y_bot_m: -3.50, y_top_m: 3.90, phase: 1.9, bump_amp: 0.065, color_bot: bot, color_top: top_moss },
        ClayBoulderSpec { center_xz: [-2.75, 1.05], radius_xz: [2.65, 2.20], yaw_rad: 0.85, y_bot_m: -3.45, y_top_m: 3.45, phase: 3.1, bump_amp: 0.06, color_bot: bot, color_top: top_moss },
        ClayBoulderSpec { center_xz: [0.65, -2.55], radius_xz: [2.70, 2.15], yaw_rad: -0.25, y_bot_m: -3.40, y_top_m: 3.20, phase: 4.4, bump_amp: 0.055, color_bot: bot, color_top: top_stone },
        ClayBoulderSpec { center_xz: [1.65, 3.05], radius_xz: [2.05, 1.65], yaw_rad: 0.55, y_bot_m: -3.30, y_top_m: 2.25, phase: 5.2, bump_amp: 0.06, color_bot: bot, color_top: top_stone },
        ClayBoulderSpec { center_xz: [-1.85, 2.85], radius_xz: [1.90, 1.60], yaw_rad: -0.70, y_bot_m: -3.30, y_top_m: 1.95, phase: 6.3, bump_amp: 0.06, color_bot: bot, color_top: top_moss },
    ];
    for spec in rocks {
        push_clay_boulder(&mut b, spec);
    }
    b
}

/// Pure-Rust builder for a smooth wave-worn coastal clay boulder headland cluster.
///
/// Footprint radius `~5.4 m`, peak height `~4.3 m` above `y = 0.0`, deep tidal skirt down to
/// `y <= -4.0 m`, `COLOR.a = 1.0`.
pub fn build_macro_coastal_crag_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let bot_wet = [0.30, 0.34, 0.36, 1.0];
    let top_warm = [0.58, 0.56, 0.50, 1.0];
    let top_lichen = [0.48, 0.56, 0.44, 1.0];

    let rocks: [ClayBoulderSpec; 6] = [
        ClayBoulderSpec { center_xz: [-0.20, -0.25], radius_xz: [3.60, 2.85], yaw_rad: 0.22, y_bot_m: -4.45, y_top_m: 4.30, phase: 0.9, bump_amp: 0.055, color_bot: bot_wet, color_top: top_warm },
        ClayBoulderSpec { center_xz: [2.55, 1.10], radius_xz: [2.60, 2.15], yaw_rad: -0.52, y_bot_m: -4.30, y_top_m: 3.15, phase: 2.1, bump_amp: 0.06, color_bot: bot_wet, color_top: top_lichen },
        ClayBoulderSpec { center_xz: [-2.45, 1.35], radius_xz: [2.50, 2.05], yaw_rad: 0.78, y_bot_m: -4.25, y_top_m: 2.55, phase: 3.6, bump_amp: 0.055, color_bot: bot_wet, color_top: top_warm },
        ClayBoulderSpec { center_xz: [-0.95, -2.55], radius_xz: [2.55, 2.05], yaw_rad: -0.18, y_bot_m: -4.20, y_top_m: 2.80, phase: 4.8, bump_amp: 0.055, color_bot: bot_wet, color_top: top_lichen },
        ClayBoulderSpec { center_xz: [0.55, 3.05], radius_xz: [2.10, 1.70], yaw_rad: 0.35, y_bot_m: -4.15, y_top_m: 1.75, phase: 5.9, bump_amp: 0.06, color_bot: bot_wet, color_top: top_warm },
        ClayBoulderSpec { center_xz: [3.15, -1.75], radius_xz: [1.85, 1.55], yaw_rad: 1.05, y_bot_m: -4.15, y_top_m: 1.50, phase: 6.7, bump_amp: 0.06, color_bot: bot_wet, color_top: top_warm },
    ];
    for spec in rocks {
        push_clay_boulder(&mut b, spec);
    }
    b
}

/// Pure-Rust builder for a staggered stand of 4 smooth drooping scalloped bell pines.
///
/// Footprint radius `~5.8 m`, canopy height `~15.6 m` above `y = 0.0`, trunks buried
/// down to `y <= -2.2 m`. `COLOR.a` encodes wind sway (`0.0` trunks → `1.0` tips).
pub fn build_macro_pine_grove_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();

    // Pine 0: hero 4-tier drooping bell pine (tip y = 15.6 m, buried y = -2.6 m).
    b.push_flared_trunk_colored([-0.30, -2.60, -0.40], 6.70, 0.72, 0.46, 0.30, 8, 3, 0.14, PINE_BARK_BOT_RGBA, PINE_BARK_TOP_RGBA, &[]);
    let pine0_tiers: [FlutedPineTierSpec; 4] = [
        FlutedPineTierSpec { center_xz_m: [-0.30, -0.40], base_y_m: 2.75, height_m: 4.10, radius_m: 3.30, flutes: 6, yaw_rad: 0.15, droop_frac: 0.18, flute_amp: 0.15, include_shoulder: false, color_top_rgb: [0.28, 0.59, 0.34], color_mid_rgb: [0.20, 0.48, 0.28], color_rim_rgb: [0.14, 0.38, 0.24], color_tuck_rgb: [0.09, 0.24, 0.17], alpha_base: 0.18, alpha_top: 0.44 },
        FlutedPineTierSpec { center_xz_m: [-0.30, -0.40], base_y_m: 5.95, height_m: 3.90, radius_m: 2.65, flutes: 6, yaw_rad: 0.62, droop_frac: 0.17, flute_amp: 0.14, include_shoulder: false, color_top_rgb: [0.32, 0.63, 0.36], color_mid_rgb: [0.23, 0.52, 0.30], color_rim_rgb: [0.16, 0.42, 0.26], color_tuck_rgb: [0.10, 0.26, 0.18], alpha_base: 0.40, alpha_top: 0.66 },
        FlutedPineTierSpec { center_xz_m: [-0.30, -0.40], base_y_m: 9.05, height_m: 3.65, radius_m: 2.00, flutes: 5, yaw_rad: 1.05, droop_frac: 0.16, flute_amp: 0.13, include_shoulder: false, color_top_rgb: [0.36, 0.68, 0.38], color_mid_rgb: [0.26, 0.56, 0.32], color_rim_rgb: [0.19, 0.46, 0.28], color_tuck_rgb: [0.11, 0.28, 0.19], alpha_base: 0.62, alpha_top: 0.86 },
        FlutedPineTierSpec { center_xz_m: [-0.30, -0.40], base_y_m: 11.95, height_m: 3.65, radius_m: 1.32, flutes: 5, yaw_rad: 0.38, droop_frac: 0.14, flute_amp: 0.12, include_shoulder: false, color_top_rgb: [0.42, 0.74, 0.40], color_mid_rgb: [0.31, 0.62, 0.34], color_rim_rgb: [0.22, 0.50, 0.30], color_tuck_rgb: [0.12, 0.31, 0.20], alpha_base: 0.80, alpha_top: 1.00 },
    ];
    for tier in pine0_tiers {
        push_fluted_pine_tier(&mut b, tier);
    }

    // Pine 1: tall 4-tier teal-emerald flank (tip y = 13.4 m, buried y = -2.5 m).
    b.push_flared_trunk_colored([2.65, -2.50, 1.50], 6.10, 0.64, 0.40, 0.26, 8, 3, 0.13, PINE_BARK_BOT_RGBA, PINE_BARK_TOP_RGBA, &[]);
    let pine1_tiers: [FlutedPineTierSpec; 4] = [
        FlutedPineTierSpec { center_xz_m: [2.65, 1.50], base_y_m: 2.35, height_m: 3.55, radius_m: 2.90, flutes: 5, yaw_rad: 0.90, droop_frac: 0.17, flute_amp: 0.14, include_shoulder: false, color_top_rgb: [0.26, 0.54, 0.36], color_mid_rgb: [0.19, 0.45, 0.30], color_rim_rgb: [0.13, 0.36, 0.25], color_tuck_rgb: [0.08, 0.23, 0.17], alpha_base: 0.18, alpha_top: 0.44 },
        FlutedPineTierSpec { center_xz_m: [2.65, 1.50], base_y_m: 5.10, height_m: 3.35, radius_m: 2.32, flutes: 5, yaw_rad: 1.40, droop_frac: 0.16, flute_amp: 0.13, include_shoulder: false, color_top_rgb: [0.29, 0.58, 0.38], color_mid_rgb: [0.21, 0.49, 0.32], color_rim_rgb: [0.15, 0.39, 0.26], color_tuck_rgb: [0.09, 0.25, 0.18], alpha_base: 0.40, alpha_top: 0.66 },
        FlutedPineTierSpec { center_xz_m: [2.65, 1.50], base_y_m: 7.75, height_m: 3.15, radius_m: 1.72, flutes: 5, yaw_rad: 0.55, droop_frac: 0.15, flute_amp: 0.13, include_shoulder: false, color_top_rgb: [0.33, 0.63, 0.40], color_mid_rgb: [0.24, 0.52, 0.34], color_rim_rgb: [0.17, 0.42, 0.28], color_tuck_rgb: [0.10, 0.27, 0.19], alpha_base: 0.62, alpha_top: 0.84 },
        FlutedPineTierSpec { center_xz_m: [2.65, 1.50], base_y_m: 10.25, height_m: 3.15, radius_m: 1.12, flutes: 5, yaw_rad: 1.85, droop_frac: 0.13, flute_amp: 0.12, include_shoulder: false, color_top_rgb: [0.38, 0.69, 0.42], color_mid_rgb: [0.28, 0.57, 0.36], color_rim_rgb: [0.20, 0.46, 0.30], color_tuck_rgb: [0.11, 0.29, 0.20], alpha_base: 0.80, alpha_top: 1.00 },
    ];
    for tier in pine1_tiers {
        push_fluted_pine_tier(&mut b, tier);
    }

    // Pine 2: medium 3-tier mossy flank (tip y = 11.7 m, buried y = -2.4 m).
    b.push_flared_trunk_colored([-2.75, -2.40, 1.85], 5.60, 0.58, 0.38, 0.24, 8, 3, 0.13, PINE_BARK_BOT_RGBA, PINE_BARK_TOP_RGBA, &[]);
    let pine2_tiers: [FlutedPineTierSpec; 3] = [
        FlutedPineTierSpec { center_xz_m: [-2.75, 1.85], base_y_m: 2.25, height_m: 3.85, radius_m: 2.80, flutes: 5, yaw_rad: 0.45, droop_frac: 0.17, flute_amp: 0.14, include_shoulder: false, color_top_rgb: [0.31, 0.59, 0.29], color_mid_rgb: [0.23, 0.48, 0.24], color_rim_rgb: [0.16, 0.38, 0.20], color_tuck_rgb: [0.10, 0.25, 0.15], alpha_base: 0.18, alpha_top: 0.48 },
        FlutedPineTierSpec { center_xz_m: [-2.75, 1.85], base_y_m: 5.30, height_m: 3.60, radius_m: 2.08, flutes: 5, yaw_rad: 1.25, droop_frac: 0.16, flute_amp: 0.13, include_shoulder: false, color_top_rgb: [0.35, 0.64, 0.31], color_mid_rgb: [0.26, 0.53, 0.26], color_rim_rgb: [0.18, 0.42, 0.22], color_tuck_rgb: [0.11, 0.27, 0.16], alpha_base: 0.46, alpha_top: 0.74 },
        FlutedPineTierSpec { center_xz_m: [-2.75, 1.85], base_y_m: 8.15, height_m: 3.55, radius_m: 1.32, flutes: 5, yaw_rad: 2.05, droop_frac: 0.14, flute_amp: 0.12, include_shoulder: false, color_top_rgb: [0.42, 0.72, 0.34], color_mid_rgb: [0.31, 0.59, 0.28], color_rim_rgb: [0.22, 0.47, 0.24], color_tuck_rgb: [0.12, 0.30, 0.17], alpha_base: 0.70, alpha_top: 0.96 },
    ];
    for tier in pine2_tiers {
        push_fluted_pine_tier(&mut b, tier);
    }

    // Pine 3: rear 3-tier companion pine (tip y = 10.4 m, buried y = -2.35 m).
    b.push_flared_trunk_colored([0.45, -2.35, -2.70], 5.25, 0.54, 0.35, 0.22, 8, 3, 0.13, PINE_BARK_BOT_RGBA, PINE_BARK_TOP_RGBA, &[]);
    let pine3_tiers: [FlutedPineTierSpec; 3] = [
        FlutedPineTierSpec { center_xz_m: [0.45, -2.70], base_y_m: 2.05, height_m: 3.45, radius_m: 2.68, flutes: 5, yaw_rad: 2.15, droop_frac: 0.17, flute_amp: 0.14, include_shoulder: false, color_top_rgb: [0.29, 0.58, 0.32], color_mid_rgb: [0.21, 0.48, 0.26], color_rim_rgb: [0.14, 0.38, 0.22], color_tuck_rgb: [0.09, 0.24, 0.16], alpha_base: 0.18, alpha_top: 0.48 },
        FlutedPineTierSpec { center_xz_m: [0.45, -2.70], base_y_m: 4.80, height_m: 3.15, radius_m: 1.98, flutes: 5, yaw_rad: 0.35, droop_frac: 0.15, flute_amp: 0.13, include_shoulder: false, color_top_rgb: [0.34, 0.64, 0.34], color_mid_rgb: [0.25, 0.53, 0.28], color_rim_rgb: [0.18, 0.42, 0.24], color_tuck_rgb: [0.10, 0.26, 0.17], alpha_base: 0.46, alpha_top: 0.74 },
        FlutedPineTierSpec { center_xz_m: [0.45, -2.70], base_y_m: 7.25, height_m: 3.15, radius_m: 1.24, flutes: 5, yaw_rad: 1.45, droop_frac: 0.13, flute_amp: 0.12, include_shoulder: false, color_top_rgb: [0.40, 0.71, 0.36], color_mid_rgb: [0.29, 0.59, 0.30], color_rim_rgb: [0.21, 0.47, 0.26], color_tuck_rgb: [0.11, 0.29, 0.18], alpha_base: 0.70, alpha_top: 0.94 },
    ];
    for tier in pine3_tiers {
        push_fluted_pine_tier(&mut b, tier);
    }

    b
}

/// Pure-Rust builder for a broad spreading stand of 3 smooth puffy pillowy oaks + understory domes.
///
/// Footprint radius `~6.2 m`, crown height `~11.6 m` above `y = 0.0`, trunks buried
/// down to `y <= -2.0 m`. `COLOR.a` encodes wind sway (`0.0` trunks → `1.0` crown top).
pub fn build_macro_oak_grove_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();

    b.push_flared_trunk_colored(
        [0.0, -2.40, -0.35],
        7.35,
        0.84,
        0.56,
        0.42,
        10,
        3,
        0.16,
        OAK_BARK_BOT_RGBA,
        OAK_BARK_TOP_RGBA,
        &[[2.10, 8.60, 0.60], [-2.05, 8.55, 0.65], [0.20, 8.85, -1.75]],
    );
    b.push_flared_trunk_colored(
        [2.85, -2.25, 1.25],
        6.10,
        0.66,
        0.44,
        0.32,
        10,
        3,
        0.15,
        OAK_BARK_BOT_RGBA,
        OAK_BARK_TOP_RGBA,
        &[[1.40, 7.00, 0.40], [-0.60, 6.90, -1.60]],
    );
    b.push_flared_trunk_colored(
        [-2.75, -2.20, 1.05],
        5.80,
        0.64,
        0.42,
        0.30,
        10,
        3,
        0.15,
        OAK_BARK_BOT_RGBA,
        OAK_BARK_TOP_RGBA,
        &[[-1.45, 6.75, 0.40], [0.70, 6.65, -1.50]],
    );

    let lobes: [CloudCanopyLobeSpec; 12] = [
        // Hero central oak canopy (top ~11.6 m)
        CloudCanopyLobeSpec { center_m: [0.0, 8.60, -0.35], canopy_center_m: [0.0, 7.60, -0.35], radius_xz_m: 3.15, radius_y_m: 2.85, radial_segs: 12, rings: 6, ruffle_amp: 0.06, phase_rad: 0.4, normal_blend: 0.62, color_bot_rgb: OAK_LEAF_BOT_RGB, color_mid_rgb: OAK_LEAF_MID_RGB, color_top_rgb: OAK_LEAF_TOP_RGB, alpha_bot: 0.48, alpha_top: 1.00 },
        CloudCanopyLobeSpec { center_m: [-1.45, 7.80, -1.65], canopy_center_m: [0.0, 7.60, -0.35], radius_xz_m: 2.45, radius_y_m: 2.15, radial_segs: 12, rings: 6, ruffle_amp: 0.06, phase_rad: 1.6, normal_blend: 0.62, color_bot_rgb: OAK_LEAF_BOT_RGB, color_mid_rgb: OAK_LEAF_MID_RGB, color_top_rgb: [0.54, 0.78, 0.22], alpha_bot: 0.40, alpha_top: 0.90 },
        CloudCanopyLobeSpec { center_m: [1.55, 7.75, -1.45], canopy_center_m: [0.0, 7.60, -0.35], radius_xz_m: 2.35, radius_y_m: 2.05, radial_segs: 12, rings: 6, ruffle_amp: 0.06, phase_rad: 2.8, normal_blend: 0.62, color_bot_rgb: OAK_LEAF_BOT_RGB, color_mid_rgb: [0.33, 0.62, 0.18], color_top_rgb: [0.59, 0.81, 0.24], alpha_bot: 0.42, alpha_top: 0.92 },
        CloudCanopyLobeSpec { center_m: [0.15, 7.20, 1.55], canopy_center_m: [0.0, 7.60, -0.35], radius_xz_m: 2.40, radius_y_m: 2.00, radial_segs: 12, rings: 6, ruffle_amp: 0.06, phase_rad: 3.9, normal_blend: 0.62, color_bot_rgb: OAK_LEAF_BOT_RGB, color_mid_rgb: OAK_LEAF_MID_RGB, color_top_rgb: OAK_LEAF_TOP_RGB, alpha_bot: 0.36, alpha_top: 0.86 },
        // East warm golden-green flank oak (reaches x >= +6.1 m)
        CloudCanopyLobeSpec { center_m: [3.35, 6.05, 1.25], canopy_center_m: [2.85, 5.45, 1.05], radius_xz_m: 2.85, radius_y_m: 2.45, radial_segs: 12, rings: 6, ruffle_amp: 0.06, phase_rad: 0.9, normal_blend: 0.60, color_bot_rgb: [0.15, 0.36, 0.13], color_mid_rgb: [0.34, 0.62, 0.18], color_top_rgb: [0.60, 0.82, 0.24], alpha_bot: 0.36, alpha_top: 0.92 },
        CloudCanopyLobeSpec { center_m: [2.25, 5.25, -1.25], canopy_center_m: [2.85, 5.45, 1.05], radius_xz_m: 2.15, radius_y_m: 1.85, radial_segs: 12, rings: 6, ruffle_amp: 0.06, phase_rad: 2.2, normal_blend: 0.58, color_bot_rgb: [0.14, 0.35, 0.13], color_mid_rgb: [0.31, 0.59, 0.18], color_top_rgb: [0.56, 0.78, 0.22], alpha_bot: 0.28, alpha_top: 0.80 },
        CloudCanopyLobeSpec { center_m: [4.25, 5.05, 0.15], canopy_center_m: [2.85, 5.45, 1.05], radius_xz_m: 1.95, radius_y_m: 1.70, radial_segs: 12, rings: 6, ruffle_amp: 0.06, phase_rad: 3.4, normal_blend: 0.58, color_bot_rgb: [0.15, 0.35, 0.13], color_mid_rgb: [0.33, 0.61, 0.18], color_top_rgb: [0.58, 0.80, 0.23], alpha_bot: 0.28, alpha_top: 0.82 },
        // West emerald flank oak (reaches x <= -6.0 m)
        CloudCanopyLobeSpec { center_m: [-3.30, 5.75, 1.05], canopy_center_m: [-2.75, 5.20, 0.90], radius_xz_m: 2.85, radius_y_m: 2.35, radial_segs: 12, rings: 6, ruffle_amp: 0.06, phase_rad: 1.4, normal_blend: 0.60, color_bot_rgb: [0.12, 0.32, 0.14], color_mid_rgb: [0.27, 0.56, 0.18], color_top_rgb: [0.51, 0.75, 0.23], alpha_bot: 0.34, alpha_top: 0.88 },
        CloudCanopyLobeSpec { center_m: [-2.15, 5.00, -1.20], canopy_center_m: [-2.75, 5.20, 0.90], radius_xz_m: 2.10, radius_y_m: 1.80, radial_segs: 12, rings: 6, ruffle_amp: 0.06, phase_rad: 4.5, normal_blend: 0.58, color_bot_rgb: [0.12, 0.31, 0.14], color_mid_rgb: [0.26, 0.54, 0.18], color_top_rgb: [0.49, 0.72, 0.22], alpha_bot: 0.26, alpha_top: 0.78 },
        CloudCanopyLobeSpec { center_m: [-4.15, 4.85, 0.20], canopy_center_m: [-2.75, 5.20, 0.90], radius_xz_m: 1.90, radius_y_m: 1.65, radial_segs: 12, rings: 6, ruffle_amp: 0.06, phase_rad: 5.7, normal_blend: 0.58, color_bot_rgb: [0.13, 0.32, 0.14], color_mid_rgb: [0.28, 0.57, 0.18], color_top_rgb: [0.52, 0.75, 0.23], alpha_bot: 0.26, alpha_top: 0.80 },
        // Plush understory bough puffs (East & West)
        CloudCanopyLobeSpec { center_m: [2.10, 2.30, 2.35], canopy_center_m: [2.10, 2.15, 2.35], radius_xz_m: 2.05, radius_y_m: 1.45, radial_segs: 12, rings: 6, ruffle_amp: 0.065, phase_rad: 0.7, normal_blend: 0.52, color_bot_rgb: BUSH_LEAF_BOT_RGB, color_mid_rgb: BUSH_LEAF_MID_RGB, color_top_rgb: BUSH_LEAF_TOP_RGB, alpha_bot: 0.12, alpha_top: 0.48 },
        CloudCanopyLobeSpec { center_m: [-2.05, 2.15, 2.15], canopy_center_m: [-2.05, 2.05, 2.15], radius_xz_m: 1.98, radius_y_m: 1.38, radial_segs: 12, rings: 6, ruffle_amp: 0.065, phase_rad: 3.1, normal_blend: 0.52, color_bot_rgb: BUSH_LEAF_BOT_RGB, color_mid_rgb: BUSH_LEAF_MID_RGB, color_top_rgb: BUSH_LEAF_TOP_RGB, alpha_bot: 0.12, alpha_top: 0.46 },
    ];
    for lobe in lobes {
        push_cloud_canopy_lobe(&mut b, lobe);
    }

    b
}

/// Pure-Rust builder for a plush rounded pillowy flowering hedgerow belt along Z.
///
/// Dimensions `~15.0 m` long × `~4.4 m` wide × `~3.2 m` tall above `y = 0.0`, earth/root
/// skirt down to `y <= -1.4 m`. `COLOR.a` encodes gentle wind sway (`0.0` base → `0.82` tops).
pub fn build_macro_hedgerow_belt_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let soil = [0.34, 0.25, 0.16, 0.0];

    b.push_beveled_box_colored([0.0, -0.80, 0.0], [2.40, 1.60, 12.60], 0.30, [0.0; 3], soil);

    let mounds: [(FloweringBushMoundSpec, &[BushBlossomPlacement]); 6] = [
        (
            FloweringBushMoundSpec { center_xz_m: [-0.22, -5.42], base_y_m: -0.30, radius_xz_m: 1.95, height_m: 3.22, radial_segs: 12, rings: 5, ruffle_amp: 0.06, phase_rad: 0.3, color_bot_rgb: BUSH_LEAF_BOT_RGB, color_mid_rgb: BUSH_LEAF_MID_RGB, color_top_rgb: BUSH_LEAF_TOP_RGB, alpha_bot: 0.08, alpha_top: 0.72 },
            &[BushBlossomPlacement { theta_rad: 3.2, phi_frac: 0.44, scale_m: 1.38, spin_rad: 0.2, petal_rgb: BLOSSOM_PINK_RGB }],
        ),
        (
            FloweringBushMoundSpec { center_xz_m: [0.26, -3.28], base_y_m: -0.30, radius_xz_m: 2.02, height_m: 3.55, radial_segs: 12, rings: 5, ruffle_amp: 0.06, phase_rad: 1.5, color_bot_rgb: BUSH_LEAF_BOT_RGB, color_mid_rgb: BUSH_LEAF_MID_RGB, color_top_rgb: [0.55, 0.79, 0.23], alpha_bot: 0.10, alpha_top: 0.78 },
            &[
                BushBlossomPlacement { theta_rad: 0.2, phi_frac: 0.42, scale_m: 1.42, spin_rad: 1.1, petal_rgb: BLOSSOM_CREAM_RGB },
                BushBlossomPlacement { theta_rad: 3.0, phi_frac: 0.30, scale_m: 1.34, spin_rad: 2.0, petal_rgb: BLOSSOM_YELLOW_RGB },
            ],
        ),
        (
            FloweringBushMoundSpec { center_xz_m: [-0.26, -1.08], base_y_m: -0.30, radius_xz_m: 2.04, height_m: 3.74, radial_segs: 12, rings: 5, ruffle_amp: 0.06, phase_rad: 2.8, color_bot_rgb: BUSH_LEAF_BOT_RGB, color_mid_rgb: BUSH_LEAF_MID_RGB, color_top_rgb: BUSH_LEAF_TOP_RGB, alpha_bot: 0.12, alpha_top: 0.82 },
            &[
                BushBlossomPlacement { theta_rad: 3.3, phi_frac: 0.46, scale_m: 1.44, spin_rad: 0.7, petal_rgb: BLOSSOM_PINK_RGB },
                BushBlossomPlacement { theta_rad: 0.5, phi_frac: 0.34, scale_m: 1.36, spin_rad: 1.8, petal_rgb: BLOSSOM_CREAM_RGB },
            ],
        ),
        (
            FloweringBushMoundSpec { center_xz_m: [0.24, 1.12], base_y_m: -0.30, radius_xz_m: 2.05, height_m: 3.64, radial_segs: 12, rings: 5, ruffle_amp: 0.06, phase_rad: 3.9, color_bot_rgb: BUSH_LEAF_BOT_RGB, color_mid_rgb: BUSH_LEAF_MID_RGB, color_top_rgb: [0.56, 0.80, 0.24], alpha_bot: 0.10, alpha_top: 0.80 },
            &[
                BushBlossomPlacement { theta_rad: 0.1, phi_frac: 0.44, scale_m: 1.40, spin_rad: 2.6, petal_rgb: BLOSSOM_YELLOW_RGB },
                BushBlossomPlacement { theta_rad: 3.1, phi_frac: 0.38, scale_m: 1.34, spin_rad: 0.5, petal_rgb: BLOSSOM_PINK_RGB },
            ],
        ),
        (
            FloweringBushMoundSpec { center_xz_m: [-0.22, 3.32], base_y_m: -0.30, radius_xz_m: 1.98, height_m: 3.45, radial_segs: 12, rings: 5, ruffle_amp: 0.06, phase_rad: 5.0, color_bot_rgb: BUSH_LEAF_BOT_RGB, color_mid_rgb: BUSH_LEAF_MID_RGB, color_top_rgb: BUSH_LEAF_TOP_RGB, alpha_bot: 0.10, alpha_top: 0.76 },
            &[
                BushBlossomPlacement { theta_rad: 3.2, phi_frac: 0.40, scale_m: 1.38, spin_rad: 1.4, petal_rgb: BLOSSOM_CREAM_RGB },
                BushBlossomPlacement { theta_rad: 0.3, phi_frac: 0.48, scale_m: 1.32, spin_rad: 2.3, petal_rgb: BLOSSOM_PINK_RGB },
            ],
        ),
        (
            FloweringBushMoundSpec { center_xz_m: [0.20, 5.42], base_y_m: -0.30, radius_xz_m: 1.95, height_m: 3.20, radial_segs: 12, rings: 5, ruffle_amp: 0.06, phase_rad: 6.1, color_bot_rgb: BUSH_LEAF_BOT_RGB, color_mid_rgb: BUSH_LEAF_MID_RGB, color_top_rgb: [0.54, 0.78, 0.22], alpha_bot: 0.08, alpha_top: 0.72 },
            &[BushBlossomPlacement { theta_rad: 0.2, phi_frac: 0.42, scale_m: 1.36, spin_rad: 0.9, petal_rgb: BLOSSOM_YELLOW_RGB }],
        ),
    ];
    for (spec, blossoms) in mounds {
        push_flowering_bush_mound(&mut b, spec, blossoms);
    }

    b
}

/// Pure-Rust builder for a cozy rounded golden haystack rick with smooth bales and beveled stakes.
///
/// Footprint `~8.0 × 5.5 m`, height `~4.4 m` above `y = 0.0`, earth base skirt down to
/// `y <= -1.5 m`. Uses `COLOR.a = 1.0` for `vertex_color_lit`.
pub fn build_macro_haystack_mound_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let earth = [0.36, 0.27, 0.17, 1.0];
    let hay_shadow = [0.80, 0.64, 0.24, 1.0];
    let hay_mid = [0.92, 0.77, 0.30, 1.0];
    let hay_gold = [0.98, 0.88, 0.42, 1.0];
    let timber = [0.38, 0.25, 0.15, 1.0];

    b.push_beveled_box_colored([0.0, -0.68, 0.0], [7.80, 1.84, 5.20], 0.30, [0.0; 3], earth);
    b.push_beveled_box_colored([-0.35, 1.05, 0.0], [4.55, 1.85, 3.25], 0.42, [0.0; 3], hay_shadow);
    b.push_beveled_box_colored([-0.35, 2.38, 0.0], [4.15, 1.45, 2.85], 0.48, [0.0; 3], hay_mid);
    // Cozy plump rounded haystack crown reaching y = 4.40 m.
    b.push_cylinder_colored([-0.35, 3.05, 0.0], 1.38, 1.38, 4.10, 12, [0.0, 0.0, FRAC_PI_2], true, true, hay_mid, hay_gold, 0.0);

    // Smooth round flanking hay bales (14 segments).
    b.push_cylinder_colored([2.95, 0.85, 0.85], 0.86, 0.86, 1.85, 14, [FRAC_PI_2, 0.25, 0.0], true, true, hay_shadow, hay_gold, 0.0);
    b.push_cylinder_colored([-3.10, 0.78, -1.15], 0.80, 0.80, 1.70, 14, [FRAC_PI_2, -0.35, 0.0], true, true, hay_shadow, hay_mid, 0.0);
    b.push_beveled_box_colored([2.55, 0.52, -1.55], [1.70, 0.92, 1.15], 0.16, [0.0, 0.42, 0.0], hay_mid);

    // Softly beveled walnut retaining stakes.
    b.push_beveled_box_colored([-2.55, 1.30, 1.65], [0.20, 2.85, 0.20], 0.05, [-0.06, 0.0, 0.04], timber);
    b.push_beveled_box_colored([1.85, 1.25, 1.65], [0.20, 2.75, 0.20], 0.05, [-0.05, 0.0, -0.05], timber);
    b.push_beveled_box_colored([-0.35, 1.20, -1.68], [0.20, 2.70, 0.20], 0.05, [0.06, 0.0, 0.02], timber);

    b
}

/// Pure-Rust builder for a smooth mossy fallen old-growth log along Z.
///
/// Dimensions `~10.0 m` long × `~3.0 m` wide × `~2.2 m` tall above `y = 0.0`, earth/root
/// skirt down to `y <= -1.4 m`. Uses `COLOR.a = 1.0` for `vertex_color_lit`.
pub fn build_macro_fallen_log_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let soil = [0.30, 0.22, 0.14, 1.0];
    let bark_dark = [0.38, 0.23, 0.14, 1.0];
    let bark_warm = [0.54, 0.35, 0.21, 1.0];
    let moss_dark = [0.24, 0.49, 0.19, 1.0];
    let moss_hi = [0.46, 0.69, 0.26, 1.0];
    let stone_bot = [0.38, 0.40, 0.39, 1.0];
    let stone_top = [0.58, 0.59, 0.54, 1.0];

    b.push_beveled_box_colored([0.0, -0.625, -0.10], [2.55, 1.85, 8.80], 0.28, [0.0; 3], soil);
    b.push_cylinder_colored([0.0, 0.68, 0.20], 0.66, 0.94, 9.60, 14, [FRAC_PI_2, 0.0, 0.0], true, true, bark_dark, bark_warm, 0.03);
    b.push_cylinder_colored([0.0, 0.78, -4.15], 0.92, 1.32, 1.70, 12, [FRAC_PI_2 + 0.08, 0.0, 0.0], false, true, bark_dark, bark_dark, 0.05);

    // Beveled rounded root spurs.
    b.push_beveled_box_colored([-0.90, 1.12, -4.40], [0.42, 1.65, 0.50], 0.12, [-0.28, 0.20, 0.42], bark_dark);
    b.push_beveled_box_colored([0.92, 1.00, -4.22], [0.40, 1.50, 0.46], 0.12, [-0.22, -0.18, -0.48], bark_warm);

    // Pillowy mossy cushions draped gently across the trunk top.
    b.push_pillowy_lobe_colored([0.04, 1.44, -0.95], [0.04, 1.15, 0.20], 0.78, 0.42, 12, 6, 0.05, 0.4, 0.35, [moss_dark[0], moss_dark[1], moss_dark[2], 1.0], [moss_hi[0], moss_hi[1], moss_hi[2], 1.0]);
    b.push_pillowy_lobe_colored([-0.06, 1.38, 1.35], [0.0, 1.12, 0.20], 0.72, 0.38, 12, 6, 0.05, 2.2, 0.35, [moss_dark[0], moss_dark[1], moss_dark[2], 1.0], [moss_hi[0], moss_hi[1], moss_hi[2], 1.0]);

    // Smooth rounded mossy clay boulders wedged against the trunk.
    b.push_pillowy_lobe_colored([0.98, 0.42, 1.15], [0.98, 0.20, 1.15], 0.88, 0.72, 12, 6, 0.055, 1.1, 0.18, stone_bot, stone_top);
    b.push_pillowy_lobe_colored([-0.92, 0.34, -1.55], [-0.92, 0.15, -1.55], 0.82, 0.62, 12, 6, 0.055, 3.0, 0.18, [moss_dark[0], moss_dark[1], moss_dark[2], 1.0], stone_top);

    b
}

/// Pure-Rust builder for a rustic `~14 m` timber split-rail pasture fence along Z.
///
/// Footprint fits inside `[-0.85, +0.85] × [-7.1, +7.1]`, height `~1.48 m` above `y = 0.0`,
/// earth/stone footing skirt down to `y <= -1.5 m`. Uses `COLOR.a = 1.0` for `vertex_color_lit`.
pub fn build_macro_split_rail_fence_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let earth = [0.38, 0.29, 0.19, 1.0];
    let post_wood = [0.46, 0.31, 0.19, 1.0];
    let cap_wood = [0.58, 0.41, 0.25, 1.0];
    let rail_dark = [0.52, 0.36, 0.22, 1.0];
    let rail_warm = [0.68, 0.49, 0.31, 1.0];
    let stone = [0.56, 0.55, 0.51, 1.0];

    b.push_beveled_box_colored([0.0, -0.78, 0.0], [1.08, 1.74, 13.70], 0.18, [0.0; 3], earth);

    let post_zs: [f32; 5] = [-6.68, -3.34, 0.0, 3.34, 6.68];
    let post_tilts: [[f32; 3]; 5] = [
        [0.015, 0.0, -0.02],
        [-0.01, 0.0, 0.015],
        [0.008, 0.0, -0.01],
        [-0.014, 0.0, -0.018],
        [0.012, 0.0, 0.02],
    ];
    for (z, tilt) in post_zs.into_iter().zip(post_tilts) {
        let h = 3.04;
        b.push_beveled_box_colored([0.0, -1.65 + h * 0.5, z], [0.28, h, 0.28], 0.055, tilt, post_wood);
        b.push_box_colored([0.0, -1.65 + h + 0.05, z], [0.35, 0.12, 0.35], tilt, cap_wood);
    }

    let bay_mids: [f32; 4] = [-5.01, -1.67, 1.67, 5.01];
    for (idx, z_mid) in bay_mids.into_iter().enumerate() {
        let side = if idx % 2 == 0 { 0.06 } else { -0.06 };
        let pitch_lo = if idx % 2 == 0 { 0.018 } else { -0.015 };
        let pitch_hi = if idx % 2 == 0 { -0.012 } else { 0.016 };
        b.push_cylinder_colored(
            [side, 0.56, z_mid],
            0.095,
            0.105,
            3.42,
            8,
            [FRAC_PI_2 + pitch_lo, 0.0, 0.0],
            true,
            true,
            rail_dark,
            rail_warm,
            0.03,
        );
        b.push_cylinder_colored(
            [-side, 1.06, z_mid],
            0.09,
            0.10,
            3.42,
            8,
            [FRAC_PI_2 + pitch_hi, 0.0, 0.0],
            true,
            true,
            rail_dark,
            rail_warm,
            0.03,
        );
    }

    // Accent fieldstones nestled beside outer posts.
    b.push_beveled_box_colored([0.46, 0.08, -6.25], [0.46, 0.38, 0.62], 0.11, [0.0, 0.25, 0.0], stone);
    b.push_beveled_box_colored([-0.44, 0.06, 6.18], [0.44, 0.34, 0.58], 0.10, [0.0, -0.32, 0.0], stone);

    b
}

/// Pure-Rust builder for a `~14 m` orchard row of 3 lush rounded apple trees and harvest crates.
///
/// Footprint fits inside `[-2.4, +2.4] × [-7.1, +7.1]`, height `~5.8 m` above `y = 0.0`,
/// flared trunks sunk to `y <= -1.8 m`. `COLOR.a` encodes wind sway (`0.0` trunks/crates →
/// `>= 0.80` canopy tips).
pub fn build_macro_orchard_row_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let crate_dark = [0.54, 0.35, 0.19, 0.0];
    let apple_red_bot = [0.76, 0.14, 0.12, 0.64];
    let apple_red_top = [0.96, 0.26, 0.20, 0.72];
    let apple_gold_bot = [0.86, 0.60, 0.12, 0.64];
    let apple_gold_top = [0.99, 0.82, 0.26, 0.72];
    let crate_apple_red_bot = [0.74, 0.14, 0.12, 0.0];
    let crate_apple_red_top = [0.95, 0.26, 0.20, 0.0];
    let crate_apple_gold_bot = [0.86, 0.60, 0.12, 0.0];
    let crate_apple_gold_top = [0.99, 0.82, 0.26, 0.0];

    let tree_centers: [(f32, f32, f32, f32); 3] = [
        (-0.08, -4.60, 0.2, 1.00),
        (0.10, 0.0, 1.8, 1.06),
        (-0.06, 4.60, 3.4, 0.96),
    ];

    for (idx, &(tx, tz, phase, scale)) in tree_centers.iter().enumerate() {
        b.push_flared_trunk_colored(
            [tx, -2.05, tz],
            4.55 * scale,
            0.46,
            0.31,
            0.22,
            8,
            3,
            0.14,
            OAK_BARK_BOT_RGBA,
            OAK_BARK_TOP_RGBA,
            &[[0.85, 5.10 * scale, 0.30], [-0.82, 5.05 * scale, -0.30]],
        );

        let canopy_y = 3.55 * scale;
        let cc = [tx, canopy_y, tz];
        let lobes: [CloudCanopyLobeSpec; 4] = [
            CloudCanopyLobeSpec {
                center_m: [tx, canopy_y + 0.55 * scale, tz],
                canopy_center_m: cc,
                radius_xz_m: 1.72 * scale,
                radius_y_m: 1.48 * scale,
                radial_segs: 12,
                rings: 6,
                ruffle_amp: 0.055,
                phase_rad: phase,
                normal_blend: 0.60,
                color_bot_rgb: OAK_LEAF_BOT_RGB,
                color_mid_rgb: OAK_LEAF_MID_RGB,
                color_top_rgb: OAK_LEAF_TOP_RGB,
                alpha_bot: 0.42,
                alpha_top: 0.94,
            },
            CloudCanopyLobeSpec {
                center_m: [tx + 0.68 * scale, canopy_y - 0.15 * scale, tz + 0.38 * scale],
                canopy_center_m: cc,
                radius_xz_m: 1.32 * scale,
                radius_y_m: 1.12 * scale,
                radial_segs: 12,
                rings: 6,
                ruffle_amp: 0.055,
                phase_rad: phase + 1.2,
                normal_blend: 0.58,
                color_bot_rgb: [0.15, 0.36, 0.13],
                color_mid_rgb: [0.32, 0.60, 0.18],
                color_top_rgb: [0.58, 0.80, 0.23],
                alpha_bot: 0.32,
                alpha_top: 0.84,
            },
            CloudCanopyLobeSpec {
                center_m: [tx - 0.68 * scale, canopy_y - 0.10 * scale, tz - 0.34 * scale],
                canopy_center_m: cc,
                radius_xz_m: 1.30 * scale,
                radius_y_m: 1.10 * scale,
                radial_segs: 12,
                rings: 6,
                ruffle_amp: 0.055,
                phase_rad: phase + 2.5,
                normal_blend: 0.58,
                color_bot_rgb: OAK_LEAF_BOT_RGB,
                color_mid_rgb: OAK_LEAF_MID_RGB,
                color_top_rgb: [0.52, 0.76, 0.22],
                alpha_bot: 0.32,
                alpha_top: 0.84,
            },
            CloudCanopyLobeSpec {
                center_m: [tx + 0.05 * scale, canopy_y - 0.28 * scale, tz + (if idx == 1 { -0.55 } else { 0.55 }) * scale],
                canopy_center_m: cc,
                radius_xz_m: 1.24 * scale,
                radius_y_m: 1.00 * scale,
                radial_segs: 12,
                rings: 6,
                ruffle_amp: 0.055,
                phase_rad: phase + 3.9,
                normal_blend: 0.56,
                color_bot_rgb: BUSH_LEAF_BOT_RGB,
                color_mid_rgb: OAK_LEAF_MID_RGB,
                color_top_rgb: OAK_LEAF_TOP_RGB,
                alpha_bot: 0.28,
                alpha_top: 0.78,
            },
        ];
        for lobe in lobes {
            push_cloud_canopy_lobe(&mut b, lobe);
        }

        // Protruding ripe red and golden orchard apples swaying gently with canopy.
        let apple_offsets: [([f32; 3], bool); 4] = [
            ([1.68, 0.28, 0.45], idx != 2),
            ([-1.65, 0.34, -0.38], idx == 1),
            ([0.36, 0.85, 1.48], idx != 0),
            ([-0.42, -0.18, -1.42], true),
        ];
        for (off, is_red) in apple_offsets {
            let (cb, ct) = if is_red {
                (apple_red_bot, apple_red_top)
            } else {
                (apple_gold_bot, apple_gold_top)
            };
            b.push_sphere_colored(
                [tx + off[0] * scale, canopy_y + off[1] * scale, tz + off[2] * scale],
                0.22,
                0.42,
                6,
                3,
                Some(cb),
                Some(ct),
            );
        }

        // Grounded wooden harvest crate tucked beside each flared trunk (`COLOR.a = 0.0`).
        let crate_side = if idx % 2 == 0 { 0.92 } else { -0.92 };
        let crate_pos = [tx + crate_side, 0.08, tz + 0.52 * (if idx == 1 { -1.0 } else { 1.0 })];
        let crate_yaw = if idx == 1 { -0.32 } else { 0.24 };
        b.push_beveled_box_colored(crate_pos, [0.84, 0.72, 0.64], 0.06, [0.0, crate_yaw, 0.0], crate_dark);
        let (cb, ct) = if idx == 1 {
            (crate_apple_gold_bot, crate_apple_gold_top)
        } else {
            (crate_apple_red_bot, crate_apple_red_top)
        };
        b.push_sphere_colored([crate_pos[0], 0.46, crate_pos[2]], 0.24, 0.32, 6, 3, Some(cb), Some(ct));
    }

    b
}

/// Pure-Rust builder for a Frontier/ranger overlook timber camp clearing.
///
/// Footprint fits inside `[-4.3, +4.3] × [-3.3, +3.3]`, height `~2.6 m` above `y = 0.0`,
/// earth/stone skirt down to `y <= -1.8 m`. Uses `COLOR.a = 1.0` for `vertex_color_lit`.
pub fn build_macro_woodland_camp_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let earth = [0.37, 0.29, 0.20, 1.0];
    let deck_wood = [0.56, 0.38, 0.24, 1.0];
    let plank_hi = [0.66, 0.46, 0.29, 1.0];
    let stone_bot = [0.40, 0.41, 0.40, 1.0];
    let stone_top = [0.62, 0.60, 0.56, 1.0];
    let ash = [0.24, 0.23, 0.22, 1.0];
    let ember = [0.98, 0.42, 0.12, 1.0];
    let flame_hi = [1.0, 0.80, 0.24, 1.0];
    let bark = [0.42, 0.26, 0.15, 1.0];
    let bark_cut = [0.78, 0.60, 0.39, 1.0];
    let pine_green = [0.24, 0.48, 0.28, 1.0];
    let cream = [0.95, 0.90, 0.78, 1.0];
    let roof_slate = [0.32, 0.39, 0.35, 1.0];
    let lantern_glass = [1.0, 0.88, 0.44, 1.0];

    // Deep earth clearing skirt.
    b.push_beveled_box_colored([0.0, -0.95, 0.0], [8.00, 2.20, 6.00], 0.32, [0.0; 3], earth);

    // Timber overlook deck pad on rear half + deck plank accents.
    b.push_beveled_box_colored([-0.55, 0.21, -1.55], [5.80, 0.24, 2.20], 0.06, [0.0; 3], deck_wood);
    b.push_box_colored([-0.55, 0.34, -1.05], [5.60, 0.04, 0.42], [0.0; 3], plank_hi);
    b.push_box_colored([-0.55, 0.34, -2.05], [5.60, 0.04, 0.42], [0.0; 3], plank_hi);

    // Stone fire ring with glowing embers and stylized flame core.
    let fire_c = [0.45, 0.15, 0.72];
    b.push_cylinder_colored([fire_c[0], 0.18, fire_c[2]], 0.78, 0.84, 0.18, 10, [0.0; 3], true, true, ash, ember, 0.0);
    for i in 0..9 {
        let a = (i as f32 / 9.0) * TAU;
        let rx = fire_c[0] + a.cos() * 0.92;
        let rz = fire_c[2] + a.sin() * 0.92;
        b.push_sphere_colored([rx, 0.26, rz], 0.29, 0.40, 6, 3, Some(stone_bot), Some(stone_top));
    }
    b.push_cylinder_colored([fire_c[0], 0.34, fire_c[2]], 0.11, 0.11, 0.95, 6, [FRAC_PI_2, 0.55, 0.14], true, true, bark, ash, 0.0);
    b.push_cylinder_colored([fire_c[0], 0.34, fire_c[2]], 0.11, 0.11, 0.95, 6, [FRAC_PI_2, -0.65, -0.14], true, true, bark, ash, 0.0);
    b.push_cylinder_colored([fire_c[0], 0.62, fire_c[2]], 0.0, 0.30, 0.68, 8, [0.0; 3], false, true, ember, flame_hi, 0.05);
    b.push_cylinder_colored([fire_c[0] + 0.16, 0.50, fire_c[2] - 0.10], 0.0, 0.20, 0.46, 8, [0.15, 0.0, -0.18], false, true, ember, flame_hi, 0.04);
    b.push_cylinder_colored([fire_c[0] - 0.14, 0.48, fire_c[2] + 0.12], 0.0, 0.18, 0.42, 8, [-0.14, 0.0, 0.18], false, true, ember, flame_hi, 0.04);

    // Sheltered split firewood rack at rear-left.
    let rack_x = -2.45;
    let rack_z = -1.55;
    b.push_beveled_box_colored([rack_x, 0.40, rack_z], [1.75, 0.14, 0.92], 0.04, [0.0; 3], bark);
    for sx in [-0.76_f32, 0.76] {
        for sz in [-0.36_f32, 0.36] {
            b.push_box_colored([rack_x + sx, 0.96, rack_z + sz], [0.12, 1.08, 0.12], [0.0; 3], bark);
        }
    }
    b.push_beveled_box_colored([rack_x, 1.56, rack_z], [2.05, 0.14, 1.18], 0.05, [0.14, 0.0, 0.0], roof_slate);
    for &(ox, oy) in &[
        (-0.46, 0.62), (0.0, 0.62), (0.46, 0.62),
        (-0.24, 0.94), (0.24, 0.94), (0.0, 1.24),
    ] {
        b.push_cylinder_colored(
            [rack_x + ox, oy, rack_z],
            0.18,
            0.19,
            0.84,
            6,
            [FRAC_PI_2, 0.0, 0.0],
            true,
            true,
            bark,
            bark_cut,
            0.0,
        );
    }

    // Two rustic log benches facing the fire ring.
    let benches: [([f32; 3], f32); 2] = [
        ([0.45, 0.15, -1.18], 0.0),
        ([2.35, 0.15, 0.85], -1.25),
    ];
    for (bc, yaw) in benches {
        let (sy, cy) = yaw.sin_cos();
        for local_x in [-0.72_f32, 0.72] {
            b.push_cylinder_colored(
                [bc[0] + local_x * cy, bc[1] + 0.24, bc[2] - local_x * sy],
                0.22,
                0.24,
                0.48,
                8,
                [0.0; 3],
                true,
                true,
                bark,
                bark_cut,
                0.0,
            );
        }
        b.push_beveled_box_colored([bc[0], bc[1] + 0.56, bc[2]], [2.10, 0.20, 0.54], 0.06, [0.0, yaw, 0.0], plank_hi);
    }

    // Trail marker signpost + base stone collar.
    let post_xz = [3.05, -1.80];
    b.push_beveled_box_colored([post_xz[0], 0.24, post_xz[1]], [0.68, 0.28, 0.68], 0.09, [0.0; 3], stone_top);
    b.push_beveled_box_colored([post_xz[0], 1.38, post_xz[1]], [0.22, 2.28, 0.22], 0.045, [0.0; 3], bark);
    b.push_box_colored([post_xz[0], 2.54, post_xz[1]], [0.30, 0.10, 0.30], [0.0; 3], roof_slate);
    b.push_box_colored([post_xz[0] - 0.34, 2.12, post_xz[1]], [0.92, 0.26, 0.08], [0.0, 0.28, 0.0], cream);
    b.push_box_colored([post_xz[0] + 0.30, 1.76, post_xz[1] + 0.06], [0.84, 0.24, 0.08], [0.0, -0.45, 0.0], pine_green);

    // Cozy camp lantern resting on timber deck corner.
    b.push_box_colored([-1.28, 0.48, -0.68], [0.20, 0.26, 0.20], [0.0; 3], lantern_glass);
    b.push_box_colored([-1.28, 0.64, -0.68], [0.26, 0.08, 0.26], [0.0; 3], roof_slate);

    b
}

/// Pure-Rust builder for a cozy octagonal cream-and-sage-roofed park gazebo pavilion.
///
/// Footprint fits inside `[-3.5, +3.5] × [-3.5, +3.5]`, height `~6.2 m` above `y = 0.0`,
/// stepped stone plinth sunk to `y <= -2.0 m`. Uses `COLOR.a = 1.0` for `vertex_color_lit`.
pub fn build_macro_park_gazebo_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let stone_bot = [0.56, 0.55, 0.50, 1.0];
    let stone_top = [0.78, 0.75, 0.68, 1.0];
    let deck_cream = [0.89, 0.84, 0.74, 1.0];
    let cream = [0.95, 0.92, 0.84, 1.0];
    let trim_sand = [0.84, 0.78, 0.65, 1.0];
    let sage_bot = [0.30, 0.50, 0.38, 1.0];
    let sage_top = [0.46, 0.68, 0.52, 1.0];
    let brass = [0.88, 0.72, 0.30, 1.0];
    let bench_wood = [0.68, 0.50, 0.32, 1.0];

    // Deep stepped octagonal stone plinth (rotated by PI/8 so +Z face is wide & centered).
    let oct_rot = [0.0, FRAC_PI_8, 0.0];
    b.push_cylinder_colored([0.0, -1.035, 0.0], 3.16, 3.28, 2.43, 8, oct_rot, true, true, stone_bot, stone_top, 0.0);
    b.push_cylinder_colored([0.0, 0.30, 0.0], 2.90, 2.94, 0.24, 8, oct_rot, true, true, stone_top, trim_sand, 0.0);
    b.push_cylinder_colored([0.0, 0.50, 0.0], 2.66, 2.68, 0.16, 8, oct_rot, true, true, trim_sand, deck_cream, 0.0);

    // Entry steps on the wide +Z doorway face.
    b.push_box_colored([0.0, 0.26, 2.86], [1.65, 0.24, 0.52], [0.0; 3], stone_top);
    b.push_box_colored([0.0, 0.44, 2.58], [1.55, 0.16, 0.44], [0.0; 3], deck_cream);

    // 8 turned corner posts.
    let post_r = 2.38_f32;
    let mut corners = [[0.0_f32; 2]; 8];
    for (i, corner) in corners.iter_mut().enumerate() {
        let a = FRAC_PI_8 + (i as f32 / 8.0) * TAU;
        let px = a.cos() * post_r;
        let pz = a.sin() * post_r;
        *corner = [px, pz];
        b.push_box_colored([px, 0.72, pz], [0.28, 0.28, 0.28], [0.0, -a, 0.0], trim_sand);
        b.push_cylinder_colored([px, 1.94, pz], 0.095, 0.115, 2.22, 6, [0.0; 3], true, true, trim_sand, cream, 0.0);
        b.push_box_colored([px, 3.09, pz], [0.28, 0.18, 0.28], [0.0, -a, 0.0], cream);
    }

    // Balustrade railings on 7 bays; bay between i=1 and i=2 (centered on +Z) remains open doorway.
    for i in 0..8 {
        if i == 1 {
            continue;
        }
        let p0 = corners[i];
        let p1 = corners[(i + 1) % 8];
        let mid_x = (p0[0] + p1[0]) * 0.5;
        let mid_z = (p0[1] + p1[1]) * 0.5;
        let dx = p1[0] - p0[0];
        let dz = p1[1] - p0[1];
        let span = (dx * dx + dz * dz).sqrt();
        let yaw = (-dz).atan2(dx);
        let bay_rot = [0.0, yaw, 0.0];
        b.push_box_colored([mid_x, 0.76, mid_z], [span - 0.14, 0.12, 0.14], bay_rot, trim_sand);
        b.push_box_colored([mid_x, 1.46, mid_z], [span - 0.10, 0.11, 0.18], bay_rot, cream);
        for t in [-0.28_f32, 0.28] {
            let sx = mid_x + dx * t;
            let sz = mid_z + dz * t;
            b.push_box_colored([sx, 1.11, sz], [0.11, 0.62, 0.11], bay_rot, cream);
        }
        // Built-in interior wood benches hugging the 3 rear bays (opposite +Z doorway).
        if matches!(i, 4 | 5 | 6) {
            let len = (mid_x * mid_x + mid_z * mid_z).sqrt().max(1e-4);
            let in_x = mid_x - (mid_x / len) * 0.34;
            let in_z = mid_z - (mid_z / len) * 0.34;
            b.push_beveled_box_colored([in_x, 0.96, in_z], [span - 0.36, 0.16, 0.42], 0.04, bay_rot, bench_wood);
        }
    }

    // Cornice entablature ring.
    b.push_cylinder_colored([0.0, 3.30, 0.0], 2.66, 2.58, 0.28, 8, oct_rot, true, true, trim_sand, cream, 0.0);

    // Two-tier sage octagonal roof, cream lantern cupola, and brass finial spire.
    b.push_cylinder_colored([0.0, 3.98, 0.0], 1.10, 3.34, 1.14, 8, oct_rot, true, true, sage_bot, sage_top, 0.0);
    b.push_cylinder_colored([0.0, 4.70, 0.0], 0.92, 0.94, 0.40, 8, oct_rot, true, true, trim_sand, cream, 0.0);
    b.push_cylinder_colored([0.0, 5.30, 0.0], 0.0, 1.24, 0.90, 8, oct_rot, false, true, sage_bot, sage_top, 0.0);
    b.push_sphere_colored([0.0, 5.84, 0.0], 0.18, 0.32, 8, 3, Some(brass), Some(brass));
    b.push_cylinder_colored([0.0, 6.10, 0.0], 0.0, 0.08, 0.34, 8, [0.0; 3], false, true, brass, brass, 0.0);

    b
}

/// Pure-Rust builder for a raised stone/timber garden planter bed with pastel blooms and trellis.
///
/// Footprint fits inside `[-3.3, +3.3] × [-1.7, +1.7]`, height `~2.7 m` above `y = 0.0`,
/// stone skirt down to `y <= -1.5 m`. `COLOR.a` is `0.0` on stone/wood/soil/trellis and
/// rises to `>= 0.72` on sunlit leaves and pastel blossoms for `foliage.gdshader`.
pub fn build_macro_garden_bed_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let stone_rgba = [0.64, 0.62, 0.56, 0.0];
    let timber_rgba = [0.58, 0.40, 0.25, 0.0];
    let soil_rgba = [0.32, 0.23, 0.15, 0.0];
    let trellis_rgba = [0.92, 0.89, 0.81, 0.0];

    // Raised stone planter skirt + dark soil pad + timber coping rims.
    b.push_beveled_box_colored([0.0, -0.58, 0.0], [6.10, 2.14, 2.90], 0.14, [0.0; 3], stone_rgba);
    b.push_box_colored([0.0, 0.48, 0.0], [5.86, 0.12, 2.66], [0.0; 3], soil_rgba);
    b.push_beveled_box_colored([0.0, 0.56, 1.44], [6.36, 0.20, 0.28], 0.045, [0.0; 3], timber_rgba);
    b.push_beveled_box_colored([0.0, 0.56, -1.44], [6.36, 0.20, 0.28], 0.045, [0.0; 3], timber_rgba);
    b.push_beveled_box_colored([-3.04, 0.56, 0.0], [0.28, 0.20, 3.16], 0.045, [0.0; 3], timber_rgba);
    b.push_beveled_box_colored([3.04, 0.56, 0.0], [0.28, 0.20, 3.16], 0.045, [0.0; 3], timber_rgba);

    // 5 lush flowering bush mounds studded with pastel pink/cream/yellow blossoms (`alpha >= 0.72` at tips).
    let mounds: [(FloweringBushMoundSpec, &[BushBlossomPlacement]); 5] = [
        (
            FloweringBushMoundSpec { center_xz_m: [-2.05, 0.10], base_y_m: 0.42, radius_xz_m: 0.96, height_m: 1.08, radial_segs: 10, rings: 3, ruffle_amp: 0.06, phase_rad: 0.3, color_bot_rgb: BUSH_LEAF_BOT_RGB, color_mid_rgb: BUSH_LEAF_MID_RGB, color_top_rgb: BUSH_LEAF_TOP_RGB, alpha_bot: 0.08, alpha_top: 0.84 },
            &[
                BushBlossomPlacement { theta_rad: 1.4, phi_frac: 0.26, scale_m: 0.96, spin_rad: 0.3, petal_rgb: BLOSSOM_PINK_RGB },
                BushBlossomPlacement { theta_rad: 4.4, phi_frac: 0.30, scale_m: 0.92, spin_rad: 1.5, petal_rgb: BLOSSOM_CREAM_RGB },
            ],
        ),
        (
            FloweringBushMoundSpec { center_xz_m: [-1.02, -0.22], base_y_m: 0.42, radius_xz_m: 1.02, height_m: 1.24, radial_segs: 10, rings: 3, ruffle_amp: 0.06, phase_rad: 1.4, color_bot_rgb: BUSH_LEAF_BOT_RGB, color_mid_rgb: BUSH_LEAF_MID_RGB, color_top_rgb: [0.54, 0.78, 0.22], alpha_bot: 0.10, alpha_top: 0.88 },
            &[
                BushBlossomPlacement { theta_rad: 0.9, phi_frac: 0.24, scale_m: 1.00, spin_rad: 0.8, petal_rgb: BLOSSOM_YELLOW_RGB },
                BushBlossomPlacement { theta_rad: 3.6, phi_frac: 0.28, scale_m: 0.96, spin_rad: 2.1, petal_rgb: BLOSSOM_PINK_RGB },
                BushBlossomPlacement { theta_rad: 2.3, phi_frac: 0.32, scale_m: 0.90, spin_rad: 1.0, petal_rgb: BLOSSOM_CREAM_RGB },
            ],
        ),
        (
            FloweringBushMoundSpec { center_xz_m: [0.0, 0.16], base_y_m: 0.42, radius_xz_m: 1.08, height_m: 1.30, radial_segs: 10, rings: 3, ruffle_amp: 0.06, phase_rad: 2.7, color_bot_rgb: BUSH_LEAF_BOT_RGB, color_mid_rgb: BUSH_LEAF_MID_RGB, color_top_rgb: BUSH_LEAF_TOP_RGB, alpha_bot: 0.10, alpha_top: 0.90 },
            &[
                BushBlossomPlacement { theta_rad: 0.4, phi_frac: 0.22, scale_m: 1.04, spin_rad: 0.4, petal_rgb: BLOSSOM_CREAM_RGB },
                BushBlossomPlacement { theta_rad: 2.6, phi_frac: 0.26, scale_m: 1.02, spin_rad: 1.9, petal_rgb: BLOSSOM_PINK_RGB },
                BushBlossomPlacement { theta_rad: 4.8, phi_frac: 0.30, scale_m: 0.96, spin_rad: 2.8, petal_rgb: BLOSSOM_YELLOW_RGB },
            ],
        ),
        (
            FloweringBushMoundSpec { center_xz_m: [1.05, -0.20], base_y_m: 0.42, radius_xz_m: 1.02, height_m: 1.22, radial_segs: 10, rings: 3, ruffle_amp: 0.06, phase_rad: 4.0, color_bot_rgb: BUSH_LEAF_BOT_RGB, color_mid_rgb: BUSH_LEAF_MID_RGB, color_top_rgb: [0.55, 0.79, 0.24], alpha_bot: 0.10, alpha_top: 0.88 },
            &[
                BushBlossomPlacement { theta_rad: 1.2, phi_frac: 0.25, scale_m: 0.98, spin_rad: 1.2, petal_rgb: BLOSSOM_PINK_RGB },
                BushBlossomPlacement { theta_rad: 4.1, phi_frac: 0.29, scale_m: 0.96, spin_rad: 0.6, petal_rgb: BLOSSOM_YELLOW_RGB },
            ],
        ),
        (
            FloweringBushMoundSpec { center_xz_m: [2.05, 0.12], base_y_m: 0.42, radius_xz_m: 0.96, height_m: 1.06, radial_segs: 10, rings: 3, ruffle_amp: 0.06, phase_rad: 5.3, color_bot_rgb: BUSH_LEAF_BOT_RGB, color_mid_rgb: BUSH_LEAF_MID_RGB, color_top_rgb: BUSH_LEAF_TOP_RGB, alpha_bot: 0.08, alpha_top: 0.84 },
            &[
                BushBlossomPlacement { theta_rad: 0.7, phi_frac: 0.26, scale_m: 0.94, spin_rad: 2.3, petal_rgb: BLOSSOM_CREAM_RGB },
                BushBlossomPlacement { theta_rad: 3.4, phi_frac: 0.30, scale_m: 0.92, spin_rad: 1.1, petal_rgb: BLOSSOM_PINK_RGB },
            ],
        ),
    ];
    for (spec, blossoms) in mounds {
        push_flowering_bush_mound(&mut b, spec, blossoms);
    }

    // Arched cream pergola/trellis lattice spanning across the bed center (`COLOR.a = 0.0`).
    let post_xs: [f32; 2] = [-1.72, 1.72];
    let post_zs: [f32; 2] = [-0.56, 0.56];
    for px in post_xs {
        for pz in post_zs {
            b.push_box_colored([px, 1.22, pz], [0.13, 1.48, 0.13], [0.0; 3], trellis_rgba);
        }
    }
    let arch_segs = 6usize;
    let arch_r = 1.72_f32;
    let arch_base_y = 1.94_f32;
    for pz in post_zs {
        for s in 0..arch_segs {
            let a0 = (s as f32 / arch_segs as f32) * PI;
            let a1 = ((s + 1) as f32 / arch_segs as f32) * PI;
            let am = (a0 + a1) * 0.5;
            let x0 = arch_r * a0.cos();
            let y0 = arch_base_y + 0.78 * a0.sin();
            let x1 = arch_r * a1.cos();
            let y1 = arch_base_y + 0.78 * a1.sin();
            let seg_len = ((x1 - x0).powi(2) + (y1 - y0).powi(2)).sqrt() + 0.04;
            let roll = (y1 - y0).atan2(x1 - x0);
            b.push_box_colored(
                [(x0 + x1) * 0.5, (y0 + y1) * 0.5, pz],
                [seg_len, 0.10, 0.12],
                [0.0, 0.0, roll],
                trellis_rgba,
            );
            if s < arch_segs - 1 {
                let lx = arch_r * (am + PI / (2.0 * arch_segs as f32)).cos();
                let ly = arch_base_y + 0.78 * (am + PI / (2.0 * arch_segs as f32)).sin();
                if pz < 0.0 {
                    b.push_box_colored([lx, ly, 0.0], [0.08, 0.08, 1.24], [0.0; 3], trellis_rgba);
                }
            }
        }
    }
    // Side lattice crossbars linking front and rear trellis posts.
    for px in post_xs {
        for ry in [1.18_f32, 1.56] {
            b.push_box_colored([px, ry, 0.0], [0.07, 0.07, 1.16], [0.0; 3], trellis_rgba);
        }
    }

    b
}

/// Pure-Rust builder for a grouped harbor/freight cargo depot cluster on a concrete pad.
///
/// Footprint fits inside `[-3.9, +3.9] × [-2.7, +2.7]`, height `~2.8 m` above `y = 0.0`,
/// concrete skirt down to `y <= -1.6 m`. Uses `COLOR.a = 1.0` for `vertex_color_lit`.
pub fn build_macro_harbor_cargo_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let concrete = [0.58, 0.58, 0.55, 1.0];
    let container_blue = [0.22, 0.48, 0.62, 1.0];
    let container_rib = [0.16, 0.37, 0.49, 1.0];
    let cream_trim = [0.89, 0.85, 0.74, 1.0];
    let pallet = [0.56, 0.39, 0.22, 1.0];
    let crate_gold = [0.78, 0.58, 0.30, 1.0];
    let crate_cedar = [0.66, 0.42, 0.22, 1.0];
    let drum_red = [0.78, 0.24, 0.18, 1.0];
    let drum_mustard = [0.88, 0.66, 0.18, 1.0];
    let drum_teal = [0.22, 0.58, 0.54, 1.0];
    let drum_rib = [0.26, 0.28, 0.30, 1.0];
    let tarp = [0.34, 0.54, 0.48, 1.0];
    let rope = [0.82, 0.69, 0.42, 1.0];

    // Concrete depot pad skirt (`min_y = -1.85 <= -1.6`).
    b.push_beveled_box_colored([0.0, -0.825, 0.0], [7.55, 2.05, 5.15], 0.16, [0.0; 3], concrete);

    // Coastal-blue shipping container box with vertical steel corrugation ribs.
    let cont_c = [-1.25, 1.48, -0.95];
    b.push_beveled_box_colored(cont_c, [4.45, 2.56, 2.30], 0.09, [0.0; 3], container_blue);
    for rx in [-1.60_f32, -0.55, 0.50, 1.55] {
        b.push_box_colored([cont_c[0] + rx, cont_c[1], cont_c[2] + 1.16], [0.16, 2.28, 0.06], [0.0; 3], container_rib);
        b.push_box_colored([cont_c[0] + rx, cont_c[1], cont_c[2] - 1.16], [0.16, 2.28, 0.06], [0.0; 3], container_rib);
    }
    b.push_box_colored([cont_c[0] + 2.24, cont_c[1], cont_c[2] - 0.55], [0.06, 2.34, 0.12], [0.0; 3], cream_trim);
    b.push_box_colored([cont_c[0] + 2.24, cont_c[1], cont_c[2] + 0.55], [0.06, 2.34, 0.12], [0.0; 3], cream_trim);

    // Timber pallet + stacked beveled wooden shipping crates on back-right.
    b.push_box_colored([2.35, 0.28, -0.92], [2.15, 0.16, 2.15], [0.0; 3], pallet);
    b.push_beveled_box_colored([2.05, 0.84, -1.05], [1.18, 0.96, 1.10], 0.07, [0.0, 0.08, 0.0], crate_gold);
    b.push_beveled_box_colored([2.92, 0.78, -0.60], [0.96, 0.84, 0.94], 0.07, [0.0, -0.18, 0.0], crate_cedar);
    b.push_beveled_box_colored([2.20, 1.72, -0.98], [0.94, 0.82, 0.88], 0.06, [0.0, 0.34, 0.0], crate_cedar);

    // Ribbed steel cargo drums grouped front-right.
    let drums: [([f32; 2], [f32; 4]); 3] = [
        ([2.00, 1.38], drum_red),
        ([2.90, 0.92], drum_mustard),
        ([2.68, 1.82], drum_teal),
    ];
    for ([dx, dz], col) in drums {
        b.push_cylinder_colored([dx, 0.72, dz], 0.37, 0.37, 1.04, 10, [0.0; 3], true, true, col, col, 0.0);
        b.push_cylinder_colored([dx, 0.50, dz], 0.395, 0.395, 0.08, 10, [0.0; 3], false, false, drum_rib, drum_rib, 0.0);
        b.push_cylinder_colored([dx, 0.94, dz], 0.395, 0.395, 0.08, 10, [0.0; 3], false, false, drum_rib, drum_rib, 0.0);
    }

    // Tarp-covered cargo pallet bundle front-left.
    b.push_box_colored([-2.12, 0.28, 1.32], [2.25, 0.16, 1.65], [0.0; 3], pallet);
    b.push_beveled_box_colored([-2.12, 0.82, 1.32], [1.98, 0.96, 1.42], 0.20, [0.0, 0.04, 0.0], tarp);
    b.push_box_colored([-2.62, 0.84, 1.32], [0.10, 1.00, 1.46], [0.0, 0.04, 0.0], cream_trim);
    b.push_box_colored([-1.62, 0.84, 1.32], [0.10, 1.00, 1.46], [0.0, 0.04, 0.0], cream_trim);

    // Coiled hemp mooring rope front-center.
    b.push_torus([-0.15, 0.33, 1.48], 0.44, 0.13, 12, 5, Some(rope));
    b.push_torus([-0.15, 0.31, 1.48], 0.22, 0.10, 10, 4, Some(rope));

    b
}

/// Pure-Rust builder for a civic pocket-plaza octagonal/round stone fountain basin with seating.
///
/// Footprint fits inside `[-3.7, +3.7] × [-3.7, +3.7]`, height `~3.45 m` above `y = 0.0`,
/// deep stone plinth down to `y <= -1.8 m`. Uses `COLOR.a = 1.0` for `vertex_color_lit`.
pub fn build_macro_plaza_fountain_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let plinth_bot = [0.54, 0.53, 0.49, 1.0];
    let limestone = [0.80, 0.77, 0.70, 1.0];
    let marble_hi = [0.91, 0.89, 0.83, 1.0];
    let water_deep = [0.18, 0.56, 0.74, 1.0];
    let water_bright = [0.46, 0.84, 0.94, 1.0];
    let brass = [0.88, 0.72, 0.30, 1.0];

    // Deep stepped round-cut stone plaza plinth (`min_y = -2.05 <= -1.8`).
    b.push_cylinder_colored([0.0, -0.935, 0.0], 3.55, 3.60, 2.23, 12, [0.0; 3], true, true, plinth_bot, limestone, 0.0);

    // 4 curved-layout perimeter stone seating benches.
    for i in 0..4 {
        let a = FRAC_PI_4 + (i as f32) * FRAC_PI_2;
        let bx = a.cos() * 2.94;
        let bz = a.sin() * 2.94;
        let rot = [0.0, -a, 0.0];
        b.push_beveled_box_colored([bx, 0.42, bz], [0.56, 0.48, 1.78], 0.08, rot, marble_hi);
    }

    // Outer fountain basin drum + molded coping rim torus.
    b.push_cylinder_colored([0.0, 0.54, 0.0], 2.48, 2.52, 0.72, 12, [0.0; 3], true, true, limestone, marble_hi, 0.0);
    b.push_torus([0.0, 0.92, 0.0], 2.34, 0.19, 16, 5, Some(marble_hi));

    // Recessed glossy blue-teal basin water disc + lighter inner ripple ring.
    b.push_cylinder_colored([0.0, 0.79, 0.0], 2.24, 2.24, 0.10, 12, [0.0; 3], true, false, water_deep, water_deep, 0.0);
    b.push_cylinder_colored([0.0, 0.85, 0.0], 1.24, 1.24, 0.06, 12, [0.0; 3], true, false, water_deep, water_bright, 0.0);

    // Central tiered pedestal & two overflowing bowls.
    b.push_cylinder_colored([0.0, 1.20, 0.0], 0.42, 0.66, 0.90, 10, [0.0; 3], true, true, limestone, marble_hi, 0.0);
    b.push_cylinder_colored([0.0, 1.82, 0.0], 1.22, 0.42, 0.40, 12, [0.0; 3], true, true, limestone, marble_hi, 0.0);
    b.push_torus([0.0, 2.02, 0.0], 1.15, 0.09, 12, 4, Some(marble_hi));
    b.push_cylinder_colored([0.0, 2.04, 0.0], 1.07, 1.07, 0.06, 12, [0.0; 3], true, false, water_deep, water_bright, 0.0);

    b.push_cylinder_colored([0.0, 2.32, 0.0], 0.24, 0.34, 0.62, 10, [0.0; 3], true, true, limestone, marble_hi, 0.0);
    b.push_cylinder_colored([0.0, 2.72, 0.0], 0.68, 0.24, 0.28, 10, [0.0; 3], true, true, limestone, marble_hi, 0.0);
    b.push_cylinder_colored([0.0, 2.86, 0.0], 0.58, 0.58, 0.06, 10, [0.0; 3], true, false, water_deep, water_bright, 0.0);

    // Brass spout finial + bright upward water jet plume + 4 spilling water arcs.
    b.push_sphere_colored([0.0, 2.98, 0.0], 0.16, 0.28, 8, 3, Some(brass), Some(brass));
    b.push_cylinder_colored([0.0, 3.24, 0.0], 0.0, 0.16, 0.46, 8, [0.0; 3], false, true, water_deep, water_bright, 0.0);
    for i in 0..4 {
        let a = (i as f32) * FRAC_PI_2;
        let wx = a.cos() * 0.88;
        let wz = a.sin() * 0.88;
        b.push_cylinder_colored(
            [wx, 2.34, wz],
            0.055,
            0.075,
            0.96,
            6,
            [a.sin() * 0.48, 0.0, -a.cos() * 0.48],
            true,
            true,
            water_deep,
            water_bright,
            0.0,
        );
    }

    b
}

/// Pure-Rust builder for a rustic shoreline driftwood timber jetty/dock along Z.
///
/// Footprint fits inside `[-2.3, +2.3] × [-4.4, +4.4]`, height `~2.95 m` above `y = 0.0`,
/// chunky pilings sinking deep to `y <= -2.8 m`. Uses `COLOR.a = 1.0` for `vertex_color_lit`.
pub fn build_macro_driftwood_dock_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let piling_wet = [0.28, 0.22, 0.16, 1.0];
    let piling_top = [0.54, 0.45, 0.34, 1.0];
    let beam_wood = [0.42, 0.33, 0.23, 1.0];
    let deck_a = [0.64, 0.56, 0.44, 1.0];
    let deck_b = [0.56, 0.48, 0.38, 1.0];
    let curb_wood = [0.48, 0.39, 0.29, 1.0];
    let rope = [0.80, 0.67, 0.41, 1.0];
    let iron = [0.24, 0.26, 0.28, 1.0];
    let tackle_red = [0.80, 0.26, 0.20, 1.0];
    let cream = [0.94, 0.90, 0.80, 1.0];
    let lantern_glow = [1.0, 0.88, 0.42, 1.0];

    // Landward shore abutment apron (`-Z` bank end).
    b.push_beveled_box_colored([0.0, -0.15, -3.72], [3.95, 1.50, 0.86], 0.12, [0.0; 3], beam_wood);

    // Substructure longitudinal stringers & cross joists.
    for sx in [-1.42_f32, 1.42] {
        b.push_box_colored([sx, 0.42, 0.0], [0.26, 0.28, 7.85], [0.0; 3], beam_wood);
    }
    for sz in [-3.10_f32, 0.0, 3.10] {
        b.push_box_colored([0.0, 0.42, sz], [3.90, 0.24, 0.26], [0.0; 3], beam_wood);
    }

    // Solid beveled driftwood deck frame + 9 alternating weathered plank slats.
    b.push_beveled_box_colored([0.0, 0.62, 0.0], [3.92, 0.16, 8.12], 0.04, [0.0; 3], beam_wood);
    for i in 0..9 {
        let pz = -3.56 + (i as f32) * 0.89;
        let col = if i % 2 == 0 { deck_a } else { deck_b };
        b.push_box_colored([0.0, 0.72, pz], [3.80, 0.07, 0.76], [0.0; 3], col);
    }

    // Low side wheel-guard curb rails.
    for side in [-1.74_f32, 1.74] {
        b.push_beveled_box_colored([side, 0.84, 0.0], [0.24, 0.18, 7.80], 0.04, [0.0; 3], curb_wood);
    }

    // 6 chunky pilings sinking deep to `y = -3.15 <= -2.8`.
    let pilings: [([f32; 2], f32); 6] = [
        ([-1.80, -3.58], 1.25),
        ([1.80, -3.58], 1.25),
        ([-1.80, 0.0], 1.40),
        ([1.80, 0.0], 1.40),
        ([-1.80, 3.60], 1.65),
        ([1.80, 3.60], 1.65),
    ];
    for (idx, ([px, pz], top_y)) in pilings.into_iter().enumerate() {
        let h = top_y + 3.15;
        b.push_cylinder_colored([px, -3.15 + h * 0.5, pz], 0.23, 0.27, h, 8, [0.0; 3], true, true, piling_wet, piling_top, 0.03);
        if matches!(idx, 4 | 5) {
            b.push_cylinder_colored([px, top_y - 0.30, pz], 0.275, 0.275, 0.18, 8, [0.0; 3], false, false, rope, rope, 0.0);
        }
    }

    // Corner mooring bollards on waterside (`+Z`) edge.
    for bx in [-1.12_f32, 1.12] {
        b.push_cylinder_colored([bx, 0.98, 3.45], 0.14, 0.16, 0.44, 8, [0.0; 3], true, true, iron, iron, 0.0);
        b.push_box_colored([bx, 1.18, 3.45], [0.46, 0.10, 0.18], [0.0; 3], iron);
    }

    // Coiled hemp mooring rope on front-right deck.
    b.push_torus([1.05, 0.85, 2.55], 0.36, 0.10, 10, 5, Some(rope));

    // Classic red/cream fishing tackle box mid-left.
    b.push_beveled_box_colored([-1.06, 0.96, 0.82], [0.76, 0.42, 0.46], 0.06, [0.0, 0.22, 0.0], tackle_red);
    b.push_box_colored([-1.06, 1.12, 0.82], [0.78, 0.06, 0.48], [0.0, 0.22, 0.0], cream);
    b.push_box_colored([-1.06, 1.21, 0.82], [0.24, 0.09, 0.08], [0.0, 0.22, 0.0], iron);

    // Standing harbor lantern post at rear-right deck corner (`y` reaches ~2.92 m).
    let lp = [1.46, 0.72, -2.95];
    b.push_beveled_box_colored([lp[0], lp[1] + 0.88, lp[2]], [0.16, 1.76, 0.16], 0.035, [0.0; 3], curb_wood);
    b.push_box_colored([lp[0], lp[1] + 1.88, lp[2]], [0.26, 0.30, 0.26], [0.0; 3], lantern_glow);
    b.push_cylinder_colored([lp[0], lp[1] + 2.12, lp[2]], 0.0, 0.24, 0.20, 8, [0.0; 3], false, true, iron, iron, 0.0);

    b
}

#[cfg(test)]
mod tests {
    use super::*;

    const PINE_GROVE_MAX_TRIS: usize = 2500;
    const OAK_GROVE_MAX_TRIS: usize = 2500;
    const ROCK_OUTCROP_MAX_TRIS: usize = 1200;
    const COASTAL_CRAG_MAX_TRIS: usize = 1200;
    const HEDGEROW_BELT_MAX_TRIS: usize = 1200;
    const HAYSTACK_MOUND_MAX_TRIS: usize = 700;
    const FALLEN_LOG_MAX_TRIS: usize = 750;
    const SPLIT_RAIL_FENCE_MAX_TRIS: usize = 750;
    const ORCHARD_ROW_MAX_TRIS: usize = 2200;
    const WOODLAND_CAMP_MAX_TRIS: usize = 1200;
    const PARK_GAZEBO_MAX_TRIS: usize = 1200;
    const GARDEN_BED_MAX_TRIS: usize = 1100;
    const HARBOR_CARGO_MAX_TRIS: usize = 1000;
    const PLAZA_FOUNTAIN_MAX_TRIS: usize = 1200;
    const DRIFTWOOD_DOCK_MAX_TRIS: usize = 1000;

    const PINE_GROVE_MIN_SKIRT_Y_M: f32 = -2.2;
    const OAK_GROVE_MIN_SKIRT_Y_M: f32 = -2.0;
    const ROCK_OUTCROP_MIN_SKIRT_Y_M: f32 = -3.2;
    const COASTAL_CRAG_MIN_SKIRT_Y_M: f32 = -4.0;
    const HEDGEROW_BELT_MIN_SKIRT_Y_M: f32 = -1.4;
    const HAYSTACK_MOUND_MIN_SKIRT_Y_M: f32 = -1.5;
    const FALLEN_LOG_MIN_SKIRT_Y_M: f32 = -1.4;
    const SPLIT_RAIL_FENCE_MIN_SKIRT_Y_M: f32 = -1.5;
    const ORCHARD_ROW_MIN_SKIRT_Y_M: f32 = -1.8;
    const WOODLAND_CAMP_MIN_SKIRT_Y_M: f32 = -1.8;
    const PARK_GAZEBO_MIN_SKIRT_Y_M: f32 = -2.0;
    const GARDEN_BED_MIN_SKIRT_Y_M: f32 = -1.5;
    const HARBOR_CARGO_MIN_SKIRT_Y_M: f32 = -1.6;
    const PLAZA_FOUNTAIN_MIN_SKIRT_Y_M: f32 = -1.8;
    const DRIFTWOOD_DOCK_MIN_SKIRT_Y_M: f32 = -2.8;

    fn assert_common_macro_invariants(
        name: &str,
        buf: &MeshBuffer,
        max_tris: usize,
        max_allowed_min_y: f32,
        expect_opaque_alpha: bool,
        min_wind_tip_alpha: f32,
    ) {
        assert!(!buf.indices.is_empty(), "{name}: empty indices");
        assert_eq!(buf.indices.len() % 3, 0, "{name}: index count not multiple of 3");
        assert_eq!(buf.positions.len(), buf.normals.len(), "{name}: normals len mismatch");
        assert_eq!(buf.positions.len(), buf.colors.len(), "{name}: colors len mismatch");
        assert!(buf.positions.iter().flatten().all(|v| v.is_finite()), "{name}: non-finite pos");
        assert!(buf.normals.iter().flatten().all(|v| v.is_finite()), "{name}: non-finite norm");
        assert!(buf.colors.iter().flatten().all(|v| v.is_finite()), "{name}: non-finite color");
        assert!(
            buf.triangle_count() <= max_tris,
            "{name}: triangle budget exceeded ({} > {max_tris})",
            buf.triangle_count()
        );

        let (min, max) = buf.aabb().expect("non-empty mesh buffer");
        assert!(
            min[1] <= max_allowed_min_y,
            "{name}: foundation skirt too shallow (min_y={} > {max_allowed_min_y})",
            min[1]
        );
        assert!(max[1] > 1.0, "{name}: unexpected low top bound {}", max[1]);

        if expect_opaque_alpha {
            assert!(
                buf.colors.iter().all(|c| (c[3] - 1.0).abs() < 1e-4),
                "{name}: expected opaque COLOR.a == 1.0 for vertex_color_lit"
            );
        } else {
            let min_a = buf.colors.iter().map(|c| c[3]).fold(f32::INFINITY, f32::min);
            let max_a = buf.colors.iter().map(|c| c[3]).fold(f32::NEG_INFINITY, f32::max);
            assert!(
                min_a <= 0.01 && max_a >= min_wind_tip_alpha,
                "{name}: invalid wind mask range [{min_a}, {max_a}] (need <=0.01 .. >={min_wind_tip_alpha})"
            );
            assert!(
                buf.colors.iter().all(|c| (0.0..=1.0).contains(&c[3])),
                "{name}: wind mask outside [0.0, 1.0]"
            );
        }

        for tri in buf.indices.chunks_exact(3) {
            let p0 = buf.positions[tri[0] as usize];
            let p1 = buf.positions[tri[1] as usize];
            let p2 = buf.positions[tri[2] as usize];
            let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
            let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
            let face = [
                e1[1] * e2[2] - e1[2] * e2[1],
                e1[2] * e2[0] - e1[0] * e2[2],
                e1[0] * e2[1] - e1[1] * e2[0],
            ];
            let n0 = buf.normals[tri[0] as usize];
            let n1 = buf.normals[tri[1] as usize];
            let n2 = buf.normals[tri[2] as usize];
            let avg = [n0[0] + n1[0] + n2[0], n0[1] + n1[1] + n2[1], n0[2] + n1[2] + n2[2]];
            let d = face[0] * avg[0] + face[1] * avg[1] + face[2] * avg[2];
            assert!(
                d < -1e-6,
                "{name}: triangle {tri:?} is not Godot CW front-facing (dot={d})"
            );
        }
    }

    #[test]
    fn macro_filler_meshes_hit_budgets_skirts_wind_masks_and_cw_winding() {
        let cases: [(&str, MeshBuffer, usize, f32, bool, f32); 15] = [
            ("macro_pine_grove", build_macro_pine_grove_buffer(), PINE_GROVE_MAX_TRIS, PINE_GROVE_MIN_SKIRT_Y_M, false, 0.70),
            ("macro_oak_grove", build_macro_oak_grove_buffer(), OAK_GROVE_MAX_TRIS, OAK_GROVE_MIN_SKIRT_Y_M, false, 0.70),
            ("macro_rock_outcrop", build_macro_rock_outcrop_buffer(), ROCK_OUTCROP_MAX_TRIS, ROCK_OUTCROP_MIN_SKIRT_Y_M, true, 1.0),
            ("macro_coastal_crag", build_macro_coastal_crag_buffer(), COASTAL_CRAG_MAX_TRIS, COASTAL_CRAG_MIN_SKIRT_Y_M, true, 1.0),
            ("macro_hedgerow_belt", build_macro_hedgerow_belt_buffer(), HEDGEROW_BELT_MAX_TRIS, HEDGEROW_BELT_MIN_SKIRT_Y_M, false, 0.70),
            ("macro_haystack_mound", build_macro_haystack_mound_buffer(), HAYSTACK_MOUND_MAX_TRIS, HAYSTACK_MOUND_MIN_SKIRT_Y_M, true, 1.0),
            ("macro_fallen_log", build_macro_fallen_log_buffer(), FALLEN_LOG_MAX_TRIS, FALLEN_LOG_MIN_SKIRT_Y_M, true, 1.0),
            ("macro_split_rail_fence", build_macro_split_rail_fence_buffer(), SPLIT_RAIL_FENCE_MAX_TRIS, SPLIT_RAIL_FENCE_MIN_SKIRT_Y_M, true, 1.0),
            ("macro_orchard_row", build_macro_orchard_row_buffer(), ORCHARD_ROW_MAX_TRIS, ORCHARD_ROW_MIN_SKIRT_Y_M, false, 0.80),
            ("macro_woodland_camp", build_macro_woodland_camp_buffer(), WOODLAND_CAMP_MAX_TRIS, WOODLAND_CAMP_MIN_SKIRT_Y_M, true, 1.0),
            ("macro_park_gazebo", build_macro_park_gazebo_buffer(), PARK_GAZEBO_MAX_TRIS, PARK_GAZEBO_MIN_SKIRT_Y_M, true, 1.0),
            ("macro_garden_bed", build_macro_garden_bed_buffer(), GARDEN_BED_MAX_TRIS, GARDEN_BED_MIN_SKIRT_Y_M, false, 0.72),
            ("macro_harbor_cargo", build_macro_harbor_cargo_buffer(), HARBOR_CARGO_MAX_TRIS, HARBOR_CARGO_MIN_SKIRT_Y_M, true, 1.0),
            ("macro_plaza_fountain", build_macro_plaza_fountain_buffer(), PLAZA_FOUNTAIN_MAX_TRIS, PLAZA_FOUNTAIN_MIN_SKIRT_Y_M, true, 1.0),
            ("macro_driftwood_dock", build_macro_driftwood_dock_buffer(), DRIFTWOOD_DOCK_MAX_TRIS, DRIFTWOOD_DOCK_MIN_SKIRT_Y_M, true, 1.0),
        ];

        for (name, buf, max_tris, max_min_y, opaque, min_tip_a) in &cases {
            assert_common_macro_invariants(name, buf, *max_tris, *max_min_y, *opaque, *min_tip_a);
            let (min, max) = buf.aabb().expect("non-empty aabb");
            println!(
                "{name}: tris={} min=[{:.2}, {:.2}, {:.2}] max=[{:.2}, {:.2}, {:.2}]",
                buf.triangle_count(),
                min[0], min[1], min[2],
                max[0], max[1], max[2],
            );
        }
    }

    fn assert_fits_footprint(name: &str, buf: &MeshBuffer, half_extents_xz: [f32; 2]) {
        let (min, max) = buf.aabb().expect("non-empty aabb");
        assert!(
            min[0] >= -half_extents_xz[0] && max[0] <= half_extents_xz[0],
            "{name}: X bounds [{}, {}] exceed ±{}",
            min[0], max[0], half_extents_xz[0]
        );
        assert!(
            min[2] >= -half_extents_xz[1] && max[2] <= half_extents_xz[1],
            "{name}: Z bounds [{}, {}] exceed ±{}",
            min[2], max[2], half_extents_xz[1]
        );
    }

    #[test]
    fn macro_filler_meshes_match_target_footprints_and_heights() {
        let (_, pine_max) = build_macro_pine_grove_buffer().aabb().expect("pine aabb");
        assert!((14.5..=16.5).contains(&pine_max[1]), "pine top={}", pine_max[1]);

        let (oak_min, oak_max) = build_macro_oak_grove_buffer().aabb().expect("oak aabb");
        assert!((10.5..=12.5).contains(&oak_max[1]), "oak top={}", oak_max[1]);
        assert!(oak_max[0] >= 5.5 && oak_min[0] <= -5.5, "oak X span=[{}, {}]", oak_min[0], oak_max[0]);

        let (_, rock_max) = build_macro_rock_outcrop_buffer().aabb().expect("rock aabb");
        assert!((4.6..=5.9).contains(&rock_max[1]), "rock top={}", rock_max[1]);

        let (_, crag_max) = build_macro_coastal_crag_buffer().aabb().expect("crag aabb");
        assert!((3.7..=4.9).contains(&crag_max[1]), "crag top={}", crag_max[1]);

        let (hedge_min, hedge_max) = build_macro_hedgerow_belt_buffer().aabb().expect("hedge aabb");
        let hedge_len = hedge_max[2] - hedge_min[2];
        let hedge_w = hedge_max[0] - hedge_min[0];
        assert!((14.2..=15.8).contains(&hedge_len), "hedge len={hedge_len}");
        assert!((3.8..=5.0).contains(&hedge_w), "hedge w={hedge_w}");
        assert!((2.8..=3.6).contains(&hedge_max[1]), "hedge top={}", hedge_max[1]);

        let (hay_min, hay_max) = build_macro_haystack_mound_buffer().aabb().expect("hay aabb");
        assert!((7.2..=8.8).contains(&(hay_max[0] - hay_min[0])), "hay len={}", hay_max[0] - hay_min[0]);
        assert!((4.8..=6.2).contains(&(hay_max[2] - hay_min[2])), "hay w={}", hay_max[2] - hay_min[2]);
        assert!((3.9..=4.9).contains(&hay_max[1]), "hay top={}", hay_max[1]);

        let (log_min, log_max) = build_macro_fallen_log_buffer().aabb().expect("log aabb");
        assert!((9.2..=10.8).contains(&(log_max[2] - log_min[2])), "log len={}", log_max[2] - log_min[2]);
        assert!((2.4..=3.8).contains(&(log_max[0] - log_min[0])), "log w={}", log_max[0] - log_min[0]);
        assert!((1.8..=2.7).contains(&log_max[1]), "log top={}", log_max[1]);

        let fence = build_macro_split_rail_fence_buffer();
        assert_fits_footprint("macro_split_rail_fence", &fence, [0.85, 7.1]);
        let (fmin, fmax) = fence.aabb().expect("fence aabb");
        assert!((13.0..=14.2).contains(&(fmax[2] - fmin[2])), "fence len={}", fmax[2] - fmin[2]);
        assert!((1.2..=1.8).contains(&fmax[1]), "fence top={}", fmax[1]);

        let orchard = build_macro_orchard_row_buffer();
        assert_fits_footprint("macro_orchard_row", &orchard, [2.4, 7.1]);
        let (omin, omax) = orchard.aabb().expect("orchard aabb");
        assert!((12.5..=14.2).contains(&(omax[2] - omin[2])), "orchard len={}", omax[2] - omin[2]);
        assert!((4.8..=6.6).contains(&omax[1]), "orchard top={}", omax[1]);

        let camp = build_macro_woodland_camp_buffer();
        assert_fits_footprint("macro_woodland_camp", &camp, [4.3, 3.3]);
        let (_, cmax) = camp.aabb().expect("camp aabb");
        assert!((2.2..=3.1).contains(&cmax[1]), "camp top={}", cmax[1]);

        let gazebo = build_macro_park_gazebo_buffer();
        assert_fits_footprint("macro_park_gazebo", &gazebo, [3.5, 3.5]);
        let (_, gmax) = gazebo.aabb().expect("gazebo aabb");
        assert!((5.6..=6.8).contains(&gmax[1]), "gazebo top={}", gmax[1]);

        let bed = build_macro_garden_bed_buffer();
        assert_fits_footprint("macro_garden_bed", &bed, [3.3, 1.7]);
        let (bmin, bmax) = bed.aabb().expect("bed aabb");
        assert!((6.0..=6.6).contains(&(bmax[0] - bmin[0])), "bed len={}", bmax[0] - bmin[0]);
        assert!((2.8..=3.4).contains(&(bmax[2] - bmin[2])), "bed w={}", bmax[2] - bmin[2]);
        assert!((2.4..=3.1).contains(&bmax[1]), "bed top={}", bmax[1]);

        let cargo = build_macro_harbor_cargo_buffer();
        assert_fits_footprint("macro_harbor_cargo", &cargo, [3.9, 2.7]);
        let (hmin, hmax) = cargo.aabb().expect("cargo aabb");
        assert!((7.2..=7.8).contains(&(hmax[0] - hmin[0])), "cargo len={}", hmax[0] - hmin[0]);
        assert!((4.9..=5.4).contains(&(hmax[2] - hmin[2])), "cargo w={}", hmax[2] - hmin[2]);
        assert!((2.4..=3.2).contains(&hmax[1]), "cargo top={}", hmax[1]);

        let fountain = build_macro_plaza_fountain_buffer();
        assert_fits_footprint("macro_plaza_fountain", &fountain, [3.7, 3.7]);
        let (ft_min, ft_max) = fountain.aabb().expect("fountain aabb");
        assert!((6.8..=7.4).contains(&(ft_max[0] - ft_min[0])), "fountain diam={}", ft_max[0] - ft_min[0]);
        assert!((3.0..=3.9).contains(&ft_max[1]), "fountain top={}", ft_max[1]);

        let dock = build_macro_driftwood_dock_buffer();
        assert_fits_footprint("macro_driftwood_dock", &dock, [2.3, 4.4]);
        let (dmin, dmax) = dock.aabb().expect("dock aabb");
        assert!((8.0..=8.8).contains(&(dmax[2] - dmin[2])), "dock len={}", dmax[2] - dmin[2]);
        assert!((3.8..=4.6).contains(&(dmax[0] - dmin[0])), "dock w={}", dmax[0] - dmin[0]);
        assert!((2.5..=3.4).contains(&dmax[1]), "dock top={}", dmax[1]);
    }
}
