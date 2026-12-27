//! Pure-Rust canonical stylized foliage mesh builders shared across single trees,
//! bushes, grass tufts, wildflowers, hedgerows, and distant macro forest groves.
//!
//! Geometry invariants:
//! - Front faces follow Godot clockwise (CW) winding viewed from outside:
//!   `dot((p1 - p0) x (p2 - p0), avg_normal) < 0`.
//! - Single-surface vertex-colored buffers use `COLOR.a` as the `foliage.gdshader`
//!   wind-sway mask (`0.0` grounded trunks/branches/roots -> `0.15..=1.0` foliage).
//! - Trunks are centered at `(0.0, 0.0)` so `prefabs.rs` `TrunkCollision` aligns cleanly.

use crate::world::mesh_batch::MeshBuffer;
use std::f32::consts::{PI, TAU};

// --- Shared storybook palette matching the island reference art ---

/// Deep shaded pine root bark (`COLOR.a = 0.0`).
pub const PINE_BARK_BOT_RGBA: [f32; 4] = [0.27, 0.15, 0.09, 0.0];
/// Warm chestnut upper pine trunk bark (`COLOR.a = 0.0`).
pub const PINE_BARK_TOP_RGBA: [f32; 4] = [0.46, 0.27, 0.15, 0.0];

/// Warm chestnut oak root base bark (`COLOR.a = 0.0`).
pub const OAK_BARK_BOT_RGBA: [f32; 4] = [0.29, 0.17, 0.10, 0.0];
/// Sunlit warm chestnut oak mid/limb bark (`COLOR.a = 0.0`).
pub const OAK_BARK_TOP_RGBA: [f32; 4] = [0.49, 0.30, 0.17, 0.0];

/// Deep emerald cloud-canopy underside.
pub const OAK_LEAF_BOT_RGB: [f32; 3] = [0.13, 0.34, 0.13];
/// Fresh meadow green cloud-canopy midtone.
pub const OAK_LEAF_MID_RGB: [f32; 3] = [0.30, 0.59, 0.17];
/// Sunny chartreuse cloud-canopy crown.
pub const OAK_LEAF_TOP_RGB: [f32; 3] = [0.55, 0.78, 0.22];

/// Deep forest-green bush skirt.
pub const BUSH_LEAF_BOT_RGB: [f32; 3] = [0.10, 0.28, 0.11];
/// Cozy medium forest-emerald bush midtone.
pub const BUSH_LEAF_MID_RGB: [f32; 3] = [0.22, 0.48, 0.16];
/// Muted sunny leafy bush crown.
pub const BUSH_LEAF_TOP_RGB: [f32; 3] = [0.38, 0.62, 0.20];

/// Vivid pastel pink blossom petals (bright enough to pop cleanly at ground height).
pub const BLOSSOM_PINK_RGB: [f32; 3] = [0.99, 0.56, 0.72];
/// Cream-white blossom petals.
pub const BLOSSOM_CREAM_RGB: [f32; 3] = [1.0, 0.98, 0.93];
/// Soft butter-yellow blossom petals.
pub const BLOSSOM_YELLOW_RGB: [f32; 3] = [1.0, 0.86, 0.28];
/// Golden raised blossom center.
pub const BLOSSOM_CENTER_RGB: [f32; 3] = [1.0, 0.74, 0.14];

/// Canonical oak canopy cloud-lobe definition used by both the oak tree builder
/// and orchard apple placement/clearance tests.
#[derive(Debug, Clone, Copy)]
pub struct OakLobeSpec {
    pub center_m: [f32; 3],
    pub radius_xz_m: f32,
    pub radius_y_m: f32,
    pub radial_segs: usize,
    pub rings: usize,
    pub ruffle_amp: f32,
    pub phase_rad: f32,
    pub alpha_bot: f32,
    pub alpha_top: f32,
    /// Subtle vertical shading tint bias applied inside the canopy (`-1.0..1.0`).
    pub brightness_bias: f32,
}

/// Canonical maximum harmonic ruffle multiplier applied to `OAK_CLOUD_LOBES` vertices.
pub const OAK_LOBE_RUFFLE_AMP: f32 = 0.095;

/// Canonical 11-lobe billowing cloud crown for `build_tree_oak_buffer()`.
/// Total canopy height reaches `~7.59 m` above `y = 0.0`, leaving the flared chestnut
/// trunk and 3 forked branches (`y = 0.0..2.85 m`) clearly visible beneath the cloud puffs.
pub const OAK_CLOUD_LOBES: [OakLobeSpec; 11] = [
    // 0: Hero central upper dome (10x4 = 60 tris) -> top ~7.59 m
    OakLobeSpec { center_m: [0.0, 5.82, -0.05], radius_xz_m: 1.88, radius_y_m: 1.62, radial_segs: 10, rings: 4, ruffle_amp: OAK_LOBE_RUFFLE_AMP, phase_rad: 0.4, alpha_bot: 0.50, alpha_top: 1.00, brightness_bias: 0.14 },
    // 1: Right billowing puff (10x4 = 60 tris)
    OakLobeSpec { center_m: [1.72, 4.92, 0.46], radius_xz_m: 1.56, radius_y_m: 1.34, radial_segs: 10, rings: 4, ruffle_amp: OAK_LOBE_RUFFLE_AMP, phase_rad: 1.5, alpha_bot: 0.36, alpha_top: 0.92, brightness_bias: 0.06 },
    // 2: Left billowing puff (10x4 = 60 tris)
    OakLobeSpec { center_m: [-1.68, 5.04, 0.50], radius_xz_m: 1.54, radius_y_m: 1.32, radial_segs: 10, rings: 4, ruffle_amp: OAK_LOBE_RUFFLE_AMP, phase_rad: 2.7, alpha_bot: 0.38, alpha_top: 0.92, brightness_bias: 0.04 },
    // 3: Front sunlit shoulder puff (10x4 = 60 tris)
    OakLobeSpec { center_m: [0.10, 4.86, 1.48], radius_xz_m: 1.44, radius_y_m: 1.22, radial_segs: 10, rings: 4, ruffle_amp: OAK_LOBE_RUFFLE_AMP, phase_rad: 3.9, alpha_bot: 0.34, alpha_top: 0.88, brightness_bias: 0.08 },
    // 4: Rear deep canopy puff (10x4 = 60 tris)
    OakLobeSpec { center_m: [0.18, 4.96, -1.52], radius_xz_m: 1.48, radius_y_m: 1.26, radial_segs: 10, rings: 4, ruffle_amp: OAK_LOBE_RUFFLE_AMP, phase_rad: 5.0, alpha_bot: 0.32, alpha_top: 0.84, brightness_bias: -0.05 },
    // 5: Upper-left crown puff (8x4 = 48 tris)
    OakLobeSpec { center_m: [-1.05, 6.08, -0.58], radius_xz_m: 1.28, radius_y_m: 1.14, radial_segs: 8, rings: 4, ruffle_amp: OAK_LOBE_RUFFLE_AMP, phase_rad: 0.9, alpha_bot: 0.56, alpha_top: 0.98, brightness_bias: 0.16 },
    // 6: Upper-right crown puff (8x4 = 48 tris)
    OakLobeSpec { center_m: [1.10, 5.95, -0.48], radius_xz_m: 1.24, radius_y_m: 1.10, radial_segs: 8, rings: 4, ruffle_amp: OAK_LOBE_RUFFLE_AMP, phase_rad: 2.1, alpha_bot: 0.54, alpha_top: 0.96, brightness_bias: 0.14 },
    // 7: Lower-right shoulder accent puff (8x4 = 48 tris)
    OakLobeSpec { center_m: [1.38, 4.02, -0.78], radius_xz_m: 1.12, radius_y_m: 0.92, radial_segs: 8, rings: 4, ruffle_amp: OAK_LOBE_RUFFLE_AMP, phase_rad: 3.4, alpha_bot: 0.22, alpha_top: 0.64, brightness_bias: -0.10 },
    // 8: Lower-left shoulder accent puff (8x4 = 48 tris)
    OakLobeSpec { center_m: [-1.32, 4.08, -0.72], radius_xz_m: 1.10, radius_y_m: 0.90, radial_segs: 8, rings: 4, ruffle_amp: OAK_LOBE_RUFFLE_AMP, phase_rad: 4.5, alpha_bot: 0.22, alpha_top: 0.66, brightness_bias: -0.09 },
    // 9: Front-right lower puff framing fork (8x4 = 48 tris)
    OakLobeSpec { center_m: [1.15, 4.18, 1.25], radius_xz_m: 1.06, radius_y_m: 0.88, radial_segs: 8, rings: 4, ruffle_amp: OAK_LOBE_RUFFLE_AMP, phase_rad: 5.6, alpha_bot: 0.24, alpha_top: 0.68, brightness_bias: -0.04 },
    // 10: Front-left lower puff framing fork (8x4 = 48 tris)
    OakLobeSpec { center_m: [-1.08, 4.24, 1.18], radius_xz_m: 1.04, radius_y_m: 0.86, radial_segs: 8, rings: 4, ruffle_amp: OAK_LOBE_RUFFLE_AMP, phase_rad: 1.2, alpha_bot: 0.24, alpha_top: 0.70, brightness_bias: -0.03 },
];

/// Canonical protruding orchard apple centers matching `OAK_CLOUD_LOBES` (`r = 0.28 m`).
pub const OAK_APPLE_OFFSETS_M: [[f32; 3]; 6] = [
    [3.52, 4.62, 0.72],
    [-3.48, 4.78, 0.80],
    [0.18, 4.44, 3.22],
    [0.28, 4.54, -3.34],
    [-2.20, 6.32, -1.78],
    [2.32, 6.26, -1.52],
];

/// Spec for a single scalloped/fluted storybook conifer tier.
#[derive(Debug, Clone, Copy)]
pub struct FlutedPineTierSpec {
    pub center_xz_m: [f32; 2],
    pub base_y_m: f32,
    pub height_m: f32,
    pub radius_m: f32,
    pub flutes: usize,
    pub yaw_rad: f32,
    pub droop_frac: f32,
    pub flute_amp: f32,
    pub include_shoulder: bool,
    pub color_top_rgb: [f32; 3],
    pub color_mid_rgb: [f32; 3],
    pub color_rim_rgb: [f32; 3],
    pub color_tuck_rgb: [f32; 3],
    pub alpha_base: f32,
    pub alpha_top: f32,
}

/// Spec for a single pillowy cloud-canopy foliage lobe.
#[derive(Debug, Clone, Copy)]
pub struct CloudCanopyLobeSpec {
    pub center_m: [f32; 3],
    pub canopy_center_m: [f32; 3],
    pub radius_xz_m: f32,
    pub radius_y_m: f32,
    pub radial_segs: usize,
    pub rings: usize,
    pub ruffle_amp: f32,
    pub phase_rad: f32,
    pub normal_blend: f32,
    pub color_bot_rgb: [f32; 3],
    pub color_mid_rgb: [f32; 3],
    pub color_top_rgb: [f32; 3],
    pub alpha_bot: f32,
    pub alpha_top: f32,
}

/// Spec for one organic outward-forking oak primary limb.
#[derive(Debug, Clone, Copy)]
pub struct OakLimbSpec {
    pub start_m: [f32; 3],
    pub end_m: [f32; 3],
    pub radius_start_m: f32,
    pub radius_end_m: f32,
    pub segments: usize,
}

/// Spec for one pastel 5-petal blossom placed on a bush mound using `(theta, phi)` angles.
#[derive(Debug, Clone, Copy)]
pub struct BushBlossomPlacement {
    pub theta_rad: f32,
    pub phi_frac: f32,
    pub scale_m: f32,
    pub spin_rad: f32,
    pub petal_rgb: [f32; 3],
}

/// Spec for one plump pillowy flowering bush mound.
#[derive(Debug, Clone, Copy)]
pub struct FloweringBushMoundSpec {
    pub center_xz_m: [f32; 2],
    pub base_y_m: f32,
    pub radius_xz_m: f32,
    pub height_m: f32,
    pub radial_segs: usize,
    pub rings: usize,
    pub ruffle_amp: f32,
    pub phase_rad: f32,
    pub color_bot_rgb: [f32; 3],
    pub color_mid_rgb: [f32; 3],
    pub color_top_rgb: [f32; 3],
    pub alpha_bot: f32,
    pub alpha_top: f32,
}

const HEDGEROW_LENGTH_M: f32 = 14.0;

// --- Small pure vector & winding helpers ---

#[inline]
fn add3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[inline]
fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
fn mul3(v: [f32; 3], s: f32) -> [f32; 3] {
    [v[0] * s, v[1] * s, v[2] * s]
}

#[inline]
fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[inline]
fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
fn normalize3(v: [f32; 3]) -> [f32; 3] {
    let len_sq = dot3(v, v);
    if len_sq <= 1e-12 {
        return [0.0, 1.0, 0.0];
    }
    let inv = len_sq.sqrt().recip();
    [v[0] * inv, v[1] * inv, v[2] * inv]
}

#[inline]
fn lerp_rgb(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let k = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * k,
        a[1] + (b[1] - a[1]) * k,
        a[2] + (b[2] - a[2]) * k,
    ]
}

#[inline]
fn bias_rgb(rgb: [f32; 3], bias: f32) -> [f32; 3] {
    let k = 1.0 + bias;
    [
        (rgb[0] * k).clamp(0.0, 1.0),
        (rgb[1] * k).clamp(0.0, 1.0),
        (rgb[2] * k).clamp(0.0, 1.0),
    ]
}

#[inline]
fn rgba(rgb: [f32; 3], a: f32) -> [f32; 4] {
    [rgb[0], rgb[1], rgb[2], a.clamp(0.0, 1.0)]
}

#[inline]
fn push_vert(
    buf: &mut MeshBuffer,
    pos: [f32; 3],
    normal: [f32; 3],
    uv: [f32; 2],
    color: [f32; 4],
) -> i32 {
    let idx = buf.positions.len() as i32;
    buf.positions.push(pos);
    buf.normals.push(normalize3(normal));
    buf.uvs.push(uv);
    buf.colors.push(color);
    idx
}

#[inline]
fn push_quad_cw(buf: &mut MeshBuffer, a: i32, b: i32, c: i32, d: i32) {
    buf.indices.extend_from_slice(&[a, b, c, a, c, d]);
}

/// Emit one triangle with explicit outward normal hint, enforcing strict Godot CW winding.
fn push_tri_oriented(
    buf: &mut MeshBuffer,
    p0: [f32; 3],
    p1: [f32; 3],
    p2: [f32; 3],
    outward_hint: [f32; 3],
    color: [f32; 4],
) {
    let raw_n = cross3(sub3(p2, p0), sub3(p1, p0));
    if dot3(raw_n, raw_n) <= 1e-12 {
        return;
    }
    let (a, b, c, n) = if dot3(raw_n, outward_hint) >= 0.0 {
        (p0, p1, p2, normalize3(raw_n))
    } else {
        (p0, p2, p1, normalize3(mul3(raw_n, -1.0)))
    };
    let i0 = push_vert(buf, a, n, [0.0, 1.0], color);
    let i1 = push_vert(buf, b, n, [0.5, 0.0], color);
    let i2 = push_vert(buf, c, n, [1.0, 1.0], color);
    buf.indices.extend_from_slice(&[i0, i1, i2]);
}

fn basis_from_axis(axis: [f32; 3]) -> ([f32; 3], [f32; 3], [f32; 3]) {
    let up = normalize3(axis);
    let ref_v = if up[0].abs() < 0.8 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 0.0, 1.0]
    };
    let v = normalize3(cross3(ref_v, up));
    let u = normalize3(cross3(up, v));
    (u, up, v)
}

/// Accumulate smooth outward CW normals onto `[first_vert..buf.positions.len()]`
/// from the triangles `[first_idx..buf.indices.len()]`, with optional upward painterly tilt
/// applied only when it keeps every triangle strictly CW front-facing.
fn recompute_smooth_normals_range(
    buf: &mut MeshBuffer,
    first_vert: usize,
    first_idx: usize,
    up_tilt: f32,
) {
    let vcount = buf.positions.len() - first_vert;
    let mut accum = vec![[0.0_f32; 3]; vcount];
    for tri in buf.indices[first_idx..].chunks_exact(3) {
        let i0 = tri[0] as usize;
        let i1 = tri[1] as usize;
        let i2 = tri[2] as usize;
        let p0 = buf.positions[i0];
        let p1 = buf.positions[i1];
        let p2 = buf.positions[i2];
        // CW front face: outward normal is cross(p2 - p0, p1 - p0).
        let out_n = cross3(sub3(p2, p0), sub3(p1, p0));
        for idx in [i0, i1, i2] {
            if idx >= first_vert {
                let slot = &mut accum[idx - first_vert];
                slot[0] += out_n[0];
                slot[1] += out_n[1];
                slot[2] += out_n[2];
            }
        }
    }
    for (i, raw) in accum.into_iter().enumerate() {
        let base_n = normalize3(raw);
        let tilted = normalize3([base_n[0], base_n[1] + up_tilt, base_n[2]]);
        buf.normals[first_vert + i] = if dot3(tilted, base_n) > 0.35 {
            tilted
        } else {
            base_n
        };
    }
}

/// Keep a blended vertex normal strictly compatible with its triangle faces inside
/// `[first_idx..buf.indices.len()]`, falling back toward face normals only where needed.
fn enforce_cw_normal_compatibility(buf: &mut MeshBuffer, first_vert: usize, first_idx: usize) {
    for tri in buf.indices[first_idx..].chunks_exact(3) {
        let i0 = tri[0] as usize;
        let i1 = tri[1] as usize;
        let i2 = tri[2] as usize;
        let p0 = buf.positions[i0];
        let p1 = buf.positions[i1];
        let p2 = buf.positions[i2];
        let face = cross3(sub3(p1, p0), sub3(p2, p0));
        let avg = add3(add3(buf.normals[i0], buf.normals[i1]), buf.normals[i2]);
        if dot3(face, avg) < -1e-4 {
            continue;
        }
        let geom_n = normalize3(mul3(face, -1.0));
        for idx in [i0, i1, i2] {
            if idx >= first_vert {
                buf.normals[idx] = normalize3(add3(mul3(buf.normals[idx], 0.35), mul3(geom_n, 0.65)));
            }
        }
    }
}

fn ground_buffer_to_zero(buf: &mut MeshBuffer) {
    let Some((min, _)) = buf.aabb() else {
        return;
    };
    let dy = -min[1];
    for p in &mut buf.positions {
        p[1] += dy;
    }
}

// --- Canonical sculpting helpers ---

/// Append a scalloped/fluted drooping storybook bell pine tier by routing through the
/// canonical `MeshBuffer::push_scalloped_bell_tier` primitive.
pub fn push_fluted_pine_tier(buf: &mut MeshBuffer, spec: FlutedPineTierSpec) {
    let rings = if spec.include_shoulder { 4 } else { 3 };
    buf.push_scalloped_bell_tier(
        [spec.center_xz_m[0], spec.base_y_m, spec.center_xz_m[1]],
        spec.radius_m,
        spec.height_m,
        spec.flutes,
        rings,
        spec.droop_frac,
        spec.flute_amp,
        spec.yaw_rad,
        rgba(spec.color_rim_rgb, spec.alpha_base),
        rgba(spec.color_top_rgb, spec.alpha_top),
    );
}

/// Append a high-smoothness pillowy foliage puff using canopy-centered blended outward+upward
/// normals via the canonical `MeshBuffer::push_pillowy_lobe_colored` primitive.
pub fn push_cloud_canopy_lobe(buf: &mut MeshBuffer, spec: CloudCanopyLobeSpec) {
    buf.push_pillowy_lobe_colored(
        spec.center_m,
        spec.canopy_center_m,
        spec.radius_xz_m,
        spec.radius_y_m,
        spec.radial_segs,
        spec.rings,
        spec.ruffle_amp,
        spec.phase_rad,
        spec.normal_blend,
        rgba(spec.color_bot_rgb, spec.alpha_bot),
        rgba(spec.color_top_rgb, spec.alpha_top),
    );
}

/// Append a root-flared vertical trunk spanning `y_bot_m..=y_top_m` with `COLOR.a = 0.0`,
/// delegating to `MeshBuffer::push_flared_trunk_colored`.
#[allow(clippy::too_many_arguments)]
pub fn push_flared_trunk(
    buf: &mut MeshBuffer,
    center_xz_m: [f32; 2],
    y_bot_m: f32,
    _y_waist_m: f32,
    y_top_m: f32,
    radius_root_m: f32,
    radius_waist_m: f32,
    radius_top_m: f32,
    segments: usize,
    flare_amp: f32,
    color_bot: [f32; 4],
    color_top: [f32; 4],
) {
    buf.push_flared_trunk_colored(
        [center_xz_m[0], y_bot_m, center_xz_m[1]],
        (y_top_m - y_bot_m).max(0.1),
        radius_root_m,
        radius_waist_m,
        radius_top_m,
        segments,
        4,
        flare_amp,
        color_bot,
        color_top,
        &[],
    );
}

fn push_tapered_limb(
    buf: &mut MeshBuffer,
    limb: OakLimbSpec,
    color_bot: [f32; 4],
    color_top: [f32; 4],
) {
    let segs = limb.segments.max(5);
    let delta = sub3(limb.end_m, limb.start_m);
    let len = dot3(delta, delta).sqrt().max(1e-4);
    let (u, up, v) = basis_from_axis(delta);
    let slope = (limb.radius_start_m - limb.radius_end_m) / len;
    let first_vert = buf.positions.len();
    let first_idx = buf.indices.len();

    let mut bot_ring = Vec::with_capacity(segs + 1);
    let mut top_ring = Vec::with_capacity(segs + 1);
    for i in 0..=segs {
        let wrap = i % segs;
        let uv_u = i as f32 / segs as f32;
        let a = (wrap as f32 / segs as f32) * TAU;
        let (sa, ca) = a.sin_cos();
        let radial = add3(mul3(u, ca), mul3(v, sa));
        let n = normalize3(add3(radial, mul3(up, slope)));
        let pb = add3(limb.start_m, mul3(radial, limb.radius_start_m));
        let pt = add3(limb.end_m, mul3(radial, limb.radius_end_m));
        bot_ring.push(push_vert(buf, pb, n, [uv_u, 1.0], color_bot));
        top_ring.push(push_vert(buf, pt, n, [uv_u, 0.0], color_top));
    }
    for i in 0..segs {
        push_quad_cw(buf, bot_ring[i + 1], top_ring[i + 1], top_ring[i], bot_ring[i]);
    }
    enforce_cw_normal_compatibility(buf, first_vert, first_idx);
}

/// Append a warm chestnut root-flared oak trunk (`COLOR.a = 0.0`) centered at `center_xz_m`,
/// forking into organic primary limbs extending upward/outward into the cloud canopy.
#[allow(clippy::too_many_arguments)]
pub fn push_branched_oak_trunk(
    buf: &mut MeshBuffer,
    center_xz_m: [f32; 2],
    y_bot_m: f32,
    y_waist_m: f32,
    y_top_m: f32,
    radius_root_m: f32,
    radius_waist_m: f32,
    radius_top_m: f32,
    trunk_segs: usize,
    limbs: &[OakLimbSpec],
) {
    push_flared_trunk(
        buf,
        center_xz_m,
        y_bot_m,
        y_waist_m,
        y_top_m,
        radius_root_m,
        radius_waist_m,
        radius_top_m,
        trunk_segs,
        0.16,
        OAK_BARK_BOT_RGBA,
        OAK_BARK_TOP_RGBA,
    );
    let limb_bot = [
        OAK_BARK_BOT_RGBA[0] + (OAK_BARK_TOP_RGBA[0] - OAK_BARK_BOT_RGBA[0]) * 0.65,
        OAK_BARK_BOT_RGBA[1] + (OAK_BARK_TOP_RGBA[1] - OAK_BARK_BOT_RGBA[1]) * 0.65,
        OAK_BARK_BOT_RGBA[2] + (OAK_BARK_TOP_RGBA[2] - OAK_BARK_BOT_RGBA[2]) * 0.65,
        0.0,
    ];
    for &limb in limbs {
        push_tapered_limb(buf, limb, limb_bot, OAK_BARK_TOP_RGBA);
    }
}

fn bush_dome_sample(spec: FloweringBushMoundSpec, theta: f32, phi_frac: f32) -> ([f32; 3], [f32; 3], f32) {
    let phi = phi_frac.clamp(0.0, 1.0) * (PI * 0.54);
    let (sin_p, cos_p) = phi.sin_cos();
    let base_cos = (PI * 0.54).cos();
    let y_norm = ((cos_p - base_cos) / (1.0 - base_cos)).clamp(0.0, 1.0);
    let ruffle = 1.0
        + spec.ruffle_amp
            * sin_p
            * (0.50 * (5.0 * theta + spec.phase_rad).sin()
                + 0.30 * (3.0 * theta - 0.9 * spec.phase_rad).cos()
                + 0.20 * (7.0 * theta + 1.4 * spec.phase_rad).sin());
    let (st, ct) = theta.sin_cos();
    let rx = spec.radius_xz_m * ruffle * sin_p;
    let y_bump = 1.0 + spec.ruffle_amp * 0.28 * sin_p * (5.0 * theta + spec.phase_rad).cos();
    let pos = [
        spec.center_xz_m[0] + rx * ct,
        spec.base_y_m + spec.height_m * y_norm * (if y_norm > 0.01 { y_bump } else { 1.0 }),
        spec.center_xz_m[1] + rx * st,
    ];
    let normal = normalize3([
        sin_p * ct / spec.radius_xz_m.max(1e-4),
        (cos_p + 0.15) / spec.height_m.max(1e-4),
        sin_p * st / spec.radius_xz_m.max(1e-4),
    ]);
    (pos, normal, y_norm)
}

/// Append a crisp 10-triangle plump 5-petal pastel blossom with broad petals and a raised golden center.
pub fn push_five_petal_blossom(
    buf: &mut MeshBuffer,
    center_m: [f32; 3],
    normal: [f32; 3],
    scale_m: f32,
    spin_rad: f32,
    petal_rgb: [f32; 3],
    wind_alpha: f32,
) {
    let (u, n, v) = basis_from_axis(normal);
    let petal_col = rgba(petal_rgb, wind_alpha);
    let center_col = rgba(BLOSSOM_CENTER_RGB, wind_alpha);
    let r_inner = 0.020 * scale_m;
    let r_outer = 0.155 * scale_m;
    let half_spread_rad = 0.48_f32;
    let lift_inner = 0.010 * scale_m;
    let lift_outer = 0.022 * scale_m;

    for k in 0..5 {
        let a = spin_rad + (k as f32 / 5.0) * TAU;
        let dir = add3(mul3(u, a.cos()), mul3(v, a.sin()));
        let dir_l = add3(mul3(u, (a - half_spread_rad).cos()), mul3(v, (a - half_spread_rad).sin()));
        let dir_r = add3(mul3(u, (a + half_spread_rad).cos()), mul3(v, (a + half_spread_rad).sin()));
        let p_in = add3(center_m, add3(mul3(dir, r_inner), mul3(n, lift_inner)));
        let p_l = add3(center_m, add3(mul3(dir_l, r_outer), mul3(n, lift_outer)));
        let p_r = add3(center_m, add3(mul3(dir_r, r_outer), mul3(n, lift_outer)));
        push_tri_oriented(buf, p_in, p_r, p_l, n, petal_col);
    }

    let c_apex = add3(center_m, mul3(n, 0.056 * scale_m));
    let r_center = 0.052 * scale_m;
    let lift_ring = 0.026 * scale_m;
    for k in 0..5 {
        let a0 = spin_rad + (k as f32 / 5.0) * TAU;
        let a1 = spin_rad + ((k + 1) as f32 / 5.0) * TAU;
        let d0 = add3(mul3(u, a0.cos()), mul3(v, a0.sin()));
        let d1 = add3(mul3(u, a1.cos()), mul3(v, a1.sin()));
        let p0 = add3(center_m, add3(mul3(d0, r_center), mul3(n, lift_ring)));
        let p1 = add3(center_m, add3(mul3(d1, r_center), mul3(n, lift_ring)));
        push_tri_oriented(buf, c_apex, p1, p0, n, center_col);
    }
}

/// Append a plump pillowy rounded dome bush mound studded with pastel 5-petal blossoms.
pub fn push_flowering_bush_mound(
    buf: &mut MeshBuffer,
    spec: FloweringBushMoundSpec,
    blossoms: &[BushBlossomPlacement],
) {
    let segs = spec.radial_segs.max(6);
    let bands = spec.rings.max(2);
    let first_vert = buf.positions.len();
    let first_idx = buf.indices.len();

    let mut grid = Vec::with_capacity((bands + 1) * (segs + 1));
    for r in 0..=bands {
        let v = r as f32 / bands as f32;
        for s in 0..=segs {
            let wrap = s % segs;
            let u = s as f32 / segs as f32;
            let theta = (wrap as f32 / segs as f32) * TAU;
            let (pos, normal, y_norm) = bush_dome_sample(spec, theta, v);
            let rgb = if y_norm < 0.45 {
                lerp_rgb(spec.color_bot_rgb, spec.color_mid_rgb, y_norm / 0.45)
            } else {
                lerp_rgb(spec.color_mid_rgb, spec.color_top_rgb, (y_norm - 0.45) / 0.55)
            };
            let alpha = spec.alpha_bot + (spec.alpha_top - spec.alpha_bot) * y_norm;
            grid.push(push_vert(buf, pos, normal, [u, v], rgba(rgb, alpha)));
        }
    }

    let stride = segs + 1;
    for r in 0..bands {
        for s in 0..segs {
            let i00 = grid[r * stride + s];
            let i01 = grid[r * stride + s + 1];
            let i10 = grid[(r + 1) * stride + s];
            let i11 = grid[(r + 1) * stride + s + 1];
            if r == 0 {
                buf.indices.extend_from_slice(&[i00, i10, i11]);
            } else {
                push_quad_cw(buf, i11, i01, i00, i10);
            }
        }
    }
    enforce_cw_normal_compatibility(buf, first_vert, first_idx);

    for bl in blossoms {
        let (surf_pos, surf_n, y_norm) = bush_dome_sample(spec, bl.theta_rad, bl.phi_frac);
        let lift_pos = add3(surf_pos, mul3(surf_n, 0.042 * bl.scale_m));
        let alpha = spec.alpha_bot + (spec.alpha_top - spec.alpha_bot) * y_norm;
        push_five_petal_blossom(
            buf,
            lift_pos,
            surf_n,
            bl.scale_m,
            bl.spin_rad,
            bl.petal_rgb,
            alpha,
        );
    }
}

/// Append one graceful curved tapered blade ribbon via the canonical `push_curved_grass_blade`.
#[allow(clippy::too_many_arguments)]
fn push_arched_blade(
    buf: &mut MeshBuffer,
    base_pos: [f32; 3],
    yaw_rad: f32,
    height_m: f32,
    base_half_w_m: f32,
    lean_m: f32,
    droop_frac: f32,
    color_bot: [f32; 4],
    color_tip: [f32; 4],
) {
    buf.push_curved_grass_blade(
        base_pos,
        yaw_rad,
        height_m,
        base_half_w_m,
        lean_m,
        droop_frac,
        color_bot,
        color_tip,
    );
}

/// Append a slim 2-segment arched wildflower stem (`3` tris) returning its tip position.
fn push_arched_stem(
    buf: &mut MeshBuffer,
    base_pos: [f32; 3],
    yaw_rad: f32,
    height_m: f32,
    lean_m: f32,
    color_bot: [f32; 4],
    color_top: [f32; 4],
) -> [f32; 3] {
    let (sy, cy) = yaw_rad.sin_cos();
    let lean_dir = [cy, 0.0, sy];
    let side_dir = [-sy, 0.0, cy];
    let first_vert = buf.positions.len();
    let first_idx = buf.indices.len();

    let mid = [
        base_pos[0] + lean_dir[0] * lean_m * 0.32,
        base_pos[1] + height_m * 0.56,
        base_pos[2] + lean_dir[2] * lean_m * 0.32,
    ];
    let tip = [
        base_pos[0] + lean_dir[0] * lean_m,
        base_pos[1] + height_m,
        base_pos[2] + lean_dir[2] * lean_m,
    ];
    let mid_col = [
        color_bot[0] + (color_top[0] - color_bot[0]) * 0.55,
        color_bot[1] + (color_top[1] - color_bot[1]) * 0.55,
        color_bot[2] + (color_top[2] - color_bot[2]) * 0.55,
        color_bot[3] + (color_top[3] - color_bot[3]) * 0.55,
    ];
    let hw0 = 0.026_f32;
    let hw1 = 0.017_f32;

    let b_l = push_vert(buf, sub3(base_pos, mul3(side_dir, hw0)), [0.0, 1.0, 0.0], [0.0, 0.0], color_bot);
    let b_r = push_vert(buf, add3(base_pos, mul3(side_dir, hw0)), [0.0, 1.0, 0.0], [1.0, 0.0], color_bot);
    let m_l = push_vert(buf, sub3(mid, mul3(side_dir, hw1)), [0.0, 1.0, 0.0], [0.0, 0.55], mid_col);
    let m_r = push_vert(buf, add3(mid, mul3(side_dir, hw1)), [0.0, 1.0, 0.0], [1.0, 0.55], mid_col);
    let t_i = push_vert(buf, tip, [0.0, 1.0, 0.0], [0.5, 1.0], color_top);

    push_quad_cw(buf, b_r, m_r, m_l, b_l);
    buf.indices.extend_from_slice(&[m_r, t_i, m_l]);

    recompute_smooth_normals_range(buf, first_vert, first_idx, 0.2);
    enforce_cw_normal_compatibility(buf, first_vert, first_idx);
    tip
}

// --- Single canonical asset builders (delegated from `mesh_cache.rs`) ---

/// Pure-Rust builder for the 4-tier drooping scalloped bell pine (height `~9.8 m`, base at `y = 0`).
/// `COLOR.a` encodes the wind sway mask (`0.0` trunk -> `1.0` spire tip).
pub fn build_tree_pine_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    // Smooth 12-seg flared walnut trunk centered at (0, 0) for TrunkCollision.
    b.push_flared_trunk_colored(
        [0.0, 0.0, 0.0],
        3.20,
        0.50,
        0.34,
        0.22,
        12,
        4,
        0.16,
        PINE_BARK_BOT_RGBA,
        PINE_BARK_TOP_RGBA,
        &[],
    );
    // 4 overlapping tiered drooping scalloped bell skirts matching Images 1–3.
    let tiers: [FlutedPineTierSpec; 4] = [
        FlutedPineTierSpec {
            center_xz_m: [0.0, 0.0],
            base_y_m: 2.35,
            height_m: 2.85,
            radius_m: 2.72,
            flutes: 8,
            yaw_rad: 0.08,
            droop_frac: 0.22,
            flute_amp: 0.19,
            include_shoulder: true,
            color_top_rgb: [0.24, 0.56, 0.34],
            color_mid_rgb: [0.17, 0.45, 0.28],
            color_rim_rgb: [0.11, 0.34, 0.23],
            color_tuck_rgb: [0.08, 0.22, 0.16],
            alpha_base: 0.18,
            alpha_top: 0.42,
        },
        FlutedPineTierSpec {
            center_xz_m: [0.0, 0.0],
            base_y_m: 4.30,
            height_m: 2.70,
            radius_m: 2.18,
            flutes: 7,
            yaw_rad: 0.52,
            droop_frac: 0.20,
            flute_amp: 0.18,
            include_shoulder: true,
            color_top_rgb: [0.28, 0.60, 0.36],
            color_mid_rgb: [0.20, 0.48, 0.30],
            color_rim_rgb: [0.13, 0.37, 0.25],
            color_tuck_rgb: [0.09, 0.24, 0.17],
            alpha_base: 0.38,
            alpha_top: 0.64,
        },
        FlutedPineTierSpec {
            center_xz_m: [0.0, 0.0],
            base_y_m: 6.15,
            height_m: 2.50,
            radius_m: 1.62,
            flutes: 7,
            yaw_rad: 0.96,
            droop_frac: 0.18,
            flute_amp: 0.16,
            include_shoulder: true,
            color_top_rgb: [0.32, 0.65, 0.38],
            color_mid_rgb: [0.23, 0.52, 0.32],
            color_rim_rgb: [0.16, 0.42, 0.27],
            color_tuck_rgb: [0.10, 0.26, 0.18],
            alpha_base: 0.58,
            alpha_top: 0.84,
        },
        FlutedPineTierSpec {
            center_xz_m: [0.0, 0.0],
            base_y_m: 7.75,
            height_m: 2.15,
            radius_m: 1.05,
            flutes: 6,
            yaw_rad: 0.38,
            droop_frac: 0.15,
            flute_amp: 0.14,
            include_shoulder: true,
            color_top_rgb: [0.37, 0.70, 0.40],
            color_mid_rgb: [0.27, 0.58, 0.34],
            color_rim_rgb: [0.19, 0.46, 0.29],
            color_tuck_rgb: [0.11, 0.29, 0.19],
            alpha_base: 0.78,
            alpha_top: 1.00,
        },
    ];
    for tier in tiers {
        push_fluted_pine_tier(&mut b, tier);
    }
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust builder for the branching pillowy cloud-canopy oak (height `~7.6 m`, base at `y = 0`).
/// `COLOR.a` encodes the wind sway mask (`0.0` trunk/limbs -> `1.0` crown top).
pub fn build_tree_oak_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    // Smooth 12-seg flared walnut trunk with 3 visible forked upper branches.
    b.push_flared_trunk_colored(
        [0.0, 0.0, 0.0],
        2.85,
        0.54,
        0.36,
        0.29,
        12,
        4,
        0.18,
        OAK_BARK_BOT_RGBA,
        OAK_BARK_TOP_RGBA,
        &[
            [1.40, 3.92, 0.44],
            [-1.36, 3.98, 0.46],
            [0.14, 4.05, -1.26],
        ],
    );

    // 11 overlapping ruffled billowing cloud lobes with balanced crevice separation.
    let canopy_center = [0.0, 5.05, 0.0];
    for lobe in OAK_CLOUD_LOBES {
        push_cloud_canopy_lobe(
            &mut b,
            CloudCanopyLobeSpec {
                center_m: lobe.center_m,
                canopy_center_m: canopy_center,
                radius_xz_m: lobe.radius_xz_m,
                radius_y_m: lobe.radius_y_m,
                radial_segs: lobe.radial_segs,
                rings: lobe.rings,
                ruffle_amp: lobe.ruffle_amp,
                phase_rad: lobe.phase_rad,
                normal_blend: 0.36,
                color_bot_rgb: bias_rgb(OAK_LEAF_BOT_RGB, lobe.brightness_bias * 0.6),
                color_mid_rgb: bias_rgb(OAK_LEAF_MID_RGB, lobe.brightness_bias * 0.8),
                color_top_rgb: bias_rgb(OAK_LEAF_TOP_RGB, lobe.brightness_bias),
                alpha_bot: lobe.alpha_bot,
                alpha_top: lobe.alpha_top,
            },
        );
    }
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust builder for a trio of nestled flowering leafy bush mounds (`444 tris`, base at `y = 0`).
/// `COLOR.a` encodes gentle wind sway (`0.08..=0.48`).
pub fn build_bush_cluster_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    // Hero center dome (12x4 = 84 tris) + 12 plump blossoms (120 tris) = 204 tris.
    let hero_mound = FloweringBushMoundSpec {
        center_xz_m: [0.0, 0.0],
        base_y_m: 0.0,
        radius_xz_m: 1.06,
        height_m: 1.18,
        radial_segs: 12,
        rings: 4,
        ruffle_amp: 0.12,
        phase_rad: 0.3,
        color_bot_rgb: BUSH_LEAF_BOT_RGB,
        color_mid_rgb: BUSH_LEAF_MID_RGB,
        color_top_rgb: BUSH_LEAF_TOP_RGB,
        alpha_bot: 0.08,
        alpha_top: 0.48,
    };
    let hero_blossoms: [BushBlossomPlacement; 12] = [
        BushBlossomPlacement { theta_rad: 0.30, phi_frac: 0.36, scale_m: 1.38, spin_rad: 0.2, petal_rgb: BLOSSOM_PINK_RGB },
        BushBlossomPlacement { theta_rad: 0.92, phi_frac: 0.56, scale_m: 1.24, spin_rad: 1.4, petal_rgb: BLOSSOM_YELLOW_RGB },
        BushBlossomPlacement { theta_rad: 1.48, phi_frac: 0.34, scale_m: 1.34, spin_rad: 0.9, petal_rgb: BLOSSOM_CREAM_RGB },
        BushBlossomPlacement { theta_rad: 2.08, phi_frac: 0.54, scale_m: 1.32, spin_rad: 2.3, petal_rgb: BLOSSOM_PINK_RGB },
        BushBlossomPlacement { theta_rad: 2.68, phi_frac: 0.32, scale_m: 1.30, spin_rad: 1.7, petal_rgb: BLOSSOM_YELLOW_RGB },
        BushBlossomPlacement { theta_rad: 3.30, phi_frac: 0.52, scale_m: 1.36, spin_rad: 2.5, petal_rgb: BLOSSOM_PINK_RGB },
        BushBlossomPlacement { theta_rad: 3.92, phi_frac: 0.36, scale_m: 1.28, spin_rad: 3.3, petal_rgb: BLOSSOM_CREAM_RGB },
        BushBlossomPlacement { theta_rad: 4.55, phi_frac: 0.56, scale_m: 1.30, spin_rad: 0.5, petal_rgb: BLOSSOM_YELLOW_RGB },
        BushBlossomPlacement { theta_rad: 5.15, phi_frac: 0.40, scale_m: 1.34, spin_rad: 1.1, petal_rgb: BLOSSOM_PINK_RGB },
        BushBlossomPlacement { theta_rad: 5.78, phi_frac: 0.54, scale_m: 1.22, spin_rad: 2.8, petal_rgb: BLOSSOM_CREAM_RGB },
        BushBlossomPlacement { theta_rad: 1.10, phi_frac: 0.14, scale_m: 1.32, spin_rad: 0.6, petal_rgb: BLOSSOM_PINK_RGB },
        BushBlossomPlacement { theta_rad: 4.20, phi_frac: 0.16, scale_m: 1.28, spin_rad: 2.1, petal_rgb: BLOSSOM_CREAM_RGB },
    ];
    push_flowering_bush_mound(&mut b, hero_mound, &hero_blossoms);

    // Medium rear-left dome (10x3 = 50 tris) + 7 plump blossoms (70 tris) = 120 tris.
    let med_mound = FloweringBushMoundSpec {
        center_xz_m: [-0.74, -0.34],
        base_y_m: 0.0,
        radius_xz_m: 0.72,
        height_m: 0.84,
        radial_segs: 10,
        rings: 3,
        ruffle_amp: 0.11,
        phase_rad: 2.1,
        color_bot_rgb: BUSH_LEAF_BOT_RGB,
        color_mid_rgb: bias_rgb(BUSH_LEAF_MID_RGB, -0.04),
        color_top_rgb: bias_rgb(BUSH_LEAF_TOP_RGB, -0.03),
        alpha_bot: 0.08,
        alpha_top: 0.44,
    };
    let med_blossoms: [BushBlossomPlacement; 7] = [
        BushBlossomPlacement { theta_rad: 0.50, phi_frac: 0.44, scale_m: 1.20, spin_rad: 1.2, petal_rgb: BLOSSOM_YELLOW_RGB },
        BushBlossomPlacement { theta_rad: 1.50, phi_frac: 0.34, scale_m: 1.24, spin_rad: 0.8, petal_rgb: BLOSSOM_PINK_RGB },
        BushBlossomPlacement { theta_rad: 2.35, phi_frac: 0.50, scale_m: 1.26, spin_rad: 0.4, petal_rgb: BLOSSOM_CREAM_RGB },
        BushBlossomPlacement { theta_rad: 3.30, phi_frac: 0.38, scale_m: 1.22, spin_rad: 1.6, petal_rgb: BLOSSOM_PINK_RGB },
        BushBlossomPlacement { theta_rad: 4.30, phi_frac: 0.52, scale_m: 1.20, spin_rad: 2.8, petal_rgb: BLOSSOM_YELLOW_RGB },
        BushBlossomPlacement { theta_rad: 5.35, phi_frac: 0.36, scale_m: 1.18, spin_rad: 2.0, petal_rgb: BLOSSOM_CREAM_RGB },
        BushBlossomPlacement { theta_rad: 2.80, phi_frac: 0.14, scale_m: 1.18, spin_rad: 3.1, petal_rgb: BLOSSOM_PINK_RGB },
    ];
    push_flowering_bush_mound(&mut b, med_mound, &med_blossoms);

    // Small front-right dome (10x3 = 50 tris) + 7 plump blossoms (70 tris) = 120 tris; total = 444 tris.
    let small_mound = FloweringBushMoundSpec {
        center_xz_m: [0.68, 0.48],
        base_y_m: 0.0,
        radius_xz_m: 0.62,
        height_m: 0.72,
        radial_segs: 10,
        rings: 3,
        ruffle_amp: 0.11,
        phase_rad: 4.2,
        color_bot_rgb: BUSH_LEAF_BOT_RGB,
        color_mid_rgb: bias_rgb(BUSH_LEAF_MID_RGB, 0.03),
        color_top_rgb: bias_rgb(BUSH_LEAF_TOP_RGB, 0.04),
        alpha_bot: 0.08,
        alpha_top: 0.42,
    };
    let small_blossoms: [BushBlossomPlacement; 7] = [
        BushBlossomPlacement { theta_rad: 0.35, phi_frac: 0.46, scale_m: 1.20, spin_rad: 1.1, petal_rgb: BLOSSOM_CREAM_RGB },
        BushBlossomPlacement { theta_rad: 1.25, phi_frac: 0.34, scale_m: 1.24, spin_rad: 2.3, petal_rgb: BLOSSOM_PINK_RGB },
        BushBlossomPlacement { theta_rad: 2.25, phi_frac: 0.50, scale_m: 1.18, spin_rad: 0.7, petal_rgb: BLOSSOM_YELLOW_RGB },
        BushBlossomPlacement { theta_rad: 3.25, phi_frac: 0.38, scale_m: 1.20, spin_rad: 1.9, petal_rgb: BLOSSOM_PINK_RGB },
        BushBlossomPlacement { theta_rad: 4.35, phi_frac: 0.48, scale_m: 1.16, spin_rad: 2.9, petal_rgb: BLOSSOM_CREAM_RGB },
        BushBlossomPlacement { theta_rad: 5.45, phi_frac: 0.36, scale_m: 1.22, spin_rad: 0.3, petal_rgb: BLOSSOM_YELLOW_RGB },
        BushBlossomPlacement { theta_rad: 0.85, phi_frac: 0.14, scale_m: 1.18, spin_rad: 1.5, petal_rgb: BLOSSOM_PINK_RGB },
    ];
    push_flowering_bush_mound(&mut b, small_mound, &small_blossoms);

    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust builder for a plush, dense velvety grass tuft with slender softly curving blades (base at `y = 0`).
/// `COLOR.a` rises from `0.0` at roots to `0.95` at rounded blade tips.
pub fn build_grass_tuft_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let base_c = [0.18, 0.44, 0.14, 0.0];
    let tip_fresh = [0.50, 0.76, 0.22, 0.95];
    let tip_warm = [0.58, 0.81, 0.25, 0.90];
    // 15 slender curving blades * 7 tris = 105 tris covering ~0.95 m densely without wide spikes.
    let blades: [([f32; 3], f32, f32, f32, f32, f32, [f32; 4]); 15] = [
        ([0.00, 0.0, 0.00], 0.18, 0.46, 0.044, 0.20, 0.26, tip_fresh),
        ([0.11, 0.0, 0.08], 0.82, 0.42, 0.042, 0.26, 0.30, tip_warm),
        ([-0.12, 0.0, 0.07], 1.72, 0.40, 0.042, 0.24, 0.28, tip_fresh),
        ([0.05, 0.0, -0.13], 2.55, 0.44, 0.043, 0.22, 0.28, tip_warm),
        ([-0.10, 0.0, -0.12], 3.45, 0.38, 0.040, 0.28, 0.32, tip_fresh),
        ([0.20, 0.0, -0.04], 4.25, 0.36, 0.039, 0.28, 0.32, tip_warm),
        ([-0.22, 0.0, -0.03], 5.10, 0.38, 0.040, 0.26, 0.30, tip_fresh),
        ([0.16, 0.0, 0.18], 0.48, 0.34, 0.038, 0.25, 0.32, tip_warm),
        ([-0.18, 0.0, 0.17], 2.15, 0.35, 0.038, 0.26, 0.32, tip_fresh),
        ([0.03, 0.0, 0.22], 1.32, 0.32, 0.037, 0.24, 0.30, tip_warm),
        ([-0.04, 0.0, -0.22], 4.82, 0.33, 0.037, 0.25, 0.30, tip_fresh),
        ([0.24, 0.0, 0.10], 5.72, 0.30, 0.036, 0.26, 0.34, tip_fresh),
        ([-0.25, 0.0, 0.12], 2.94, 0.32, 0.036, 0.25, 0.32, tip_warm),
        ([0.18, 0.0, -0.18], 3.92, 0.31, 0.036, 0.24, 0.32, tip_fresh),
        ([-0.20, 0.0, -0.18], 0.96, 0.30, 0.036, 0.26, 0.34, tip_warm),
    ];
    for (pos, yaw, h, hw, lean, droop, tip_c) in blades {
        push_arched_blade(&mut b, pos, yaw, h, hw, lean, droop, base_c, tip_c);
    }
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust builder for a bright pastel wildflower patch rising cleanly above the lawn carpet (`min_y == 0`).
/// Combines 6 low slender grass blades nestled with 8 plump pink, butter-yellow, and daisy-white flowers.
pub fn build_wildflower_patch_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let stem_bot = [0.19, 0.44, 0.14, 0.0];
    let stem_top = [0.38, 0.66, 0.20, 0.80];

    let tuft: [([f32; 3], f32, f32, f32, f32, f32, [f32; 4]); 6] = [
        ([-0.14, 0.0, 0.08], 0.40, 0.28, 0.038, 0.20, 0.30, [0.48, 0.74, 0.22, 0.72]),
        ([0.16, 0.0, -0.10], 3.55, 0.26, 0.038, 0.19, 0.30, [0.52, 0.76, 0.24, 0.70]),
        ([0.06, 0.0, 0.20], 1.65, 0.25, 0.036, 0.20, 0.28, [0.50, 0.76, 0.22, 0.70]),
        ([-0.24, 0.0, -0.10], 2.75, 0.28, 0.036, 0.22, 0.30, [0.55, 0.78, 0.24, 0.72]),
        ([0.26, 0.0, 0.14], 4.85, 0.24, 0.036, 0.21, 0.30, [0.49, 0.75, 0.23, 0.68]),
        ([-0.04, 0.0, -0.24], 5.65, 0.26, 0.036, 0.20, 0.28, [0.54, 0.78, 0.25, 0.70]),
    ];
    for (pos, yaw, h, hw, lean, droop, tip_c) in tuft {
        push_arched_blade(&mut b, pos, yaw, h, hw, lean, droop, stem_bot, tip_c);
    }

    let blooms: [([f32; 3], f32, f32, f32, f32, [f32; 3], f32); 8] = [
        ([0.00, 0.0, 0.00], 0.3, 0.56, 0.08, 1.72, BLOSSOM_PINK_RGB, 0.94),
        ([0.28, 0.0, 0.18], 1.1, 0.44, 0.12, 1.56, BLOSSOM_CREAM_RGB, 0.86),
        ([-0.26, 0.0, 0.20], 2.2, 0.52, 0.11, 1.64, BLOSSOM_YELLOW_RGB, 0.90),
        ([0.22, 0.0, -0.28], 4.4, 0.42, 0.10, 1.54, BLOSSOM_CREAM_RGB, 0.82),
        ([-0.24, 0.0, -0.22], 3.3, 0.48, 0.10, 1.60, BLOSSOM_PINK_RGB, 0.88),
        ([0.40, 0.0, -0.06], 0.7, 0.38, 0.12, 1.50, BLOSSOM_YELLOW_RGB, 0.80),
        ([-0.40, 0.0, 0.02], 2.9, 0.40, 0.12, 1.50, BLOSSOM_CREAM_RGB, 0.82),
        ([0.04, 0.0, 0.38], 5.1, 0.46, 0.10, 1.58, BLOSSOM_PINK_RGB, 0.84),
    ];
    for (base, yaw, h, lean, scale, rgb, alpha) in blooms {
        let tip = push_arched_stem(&mut b, base, yaw, h, lean, stem_bot, stem_top);
        let head_n = normalize3([yaw.cos() * 0.28, 1.0, yaw.sin() * 0.28]);
        push_five_petal_blossom(&mut b, add3(tip, mul3(head_n, 0.016)), head_n, scale, yaw * 1.3, rgb, alpha);
    }
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust builder for a `14.0 m` Rural pillowy blossom hedgerow along `Z = -7.0..+7.0` (base at `y = 0`).
/// Uses `COLOR.a = 1.0` because `farm_hedgerow.tscn` renders with opaque `vertex_color_lit`.
pub fn build_farm_hedgerow_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let end_r = 1.48_f32;
    let end_z = HEDGEROW_LENGTH_M * 0.5 - end_r;
    let mounds: [FloweringBushMoundSpec; 5] = [
        FloweringBushMoundSpec {
            center_xz_m: [-0.14, -end_z],
            base_y_m: 0.0,
            radius_xz_m: end_r,
            height_m: 1.92,
            radial_segs: 14,
            rings: 5,
            ruffle_amp: 0.06,
            phase_rad: 0.4,
            color_bot_rgb: BUSH_LEAF_BOT_RGB,
            color_mid_rgb: BUSH_LEAF_MID_RGB,
            color_top_rgb: BUSH_LEAF_TOP_RGB,
            alpha_bot: 1.0,
            alpha_top: 1.0,
        },
        FloweringBushMoundSpec {
            center_xz_m: [0.18, -end_z * 0.5],
            base_y_m: 0.0,
            radius_xz_m: 1.62,
            height_m: 2.22,
            radial_segs: 14,
            rings: 5,
            ruffle_amp: 0.06,
            phase_rad: 1.7,
            color_bot_rgb: BUSH_LEAF_BOT_RGB,
            color_mid_rgb: bias_rgb(BUSH_LEAF_MID_RGB, -0.03),
            color_top_rgb: bias_rgb(BUSH_LEAF_TOP_RGB, -0.02),
            alpha_bot: 1.0,
            alpha_top: 1.0,
        },
        FloweringBushMoundSpec {
            center_xz_m: [-0.10, 0.0],
            base_y_m: 0.0,
            radius_xz_m: 1.68,
            height_m: 2.38,
            radial_segs: 14,
            rings: 5,
            ruffle_amp: 0.06,
            phase_rad: 3.1,
            color_bot_rgb: BUSH_LEAF_BOT_RGB,
            color_mid_rgb: BUSH_LEAF_MID_RGB,
            color_top_rgb: bias_rgb(BUSH_LEAF_TOP_RGB, 0.04),
            alpha_bot: 1.0,
            alpha_top: 1.0,
        },
        FloweringBushMoundSpec {
            center_xz_m: [0.16, end_z * 0.5],
            base_y_m: 0.0,
            radius_xz_m: 1.56,
            height_m: 2.12,
            radial_segs: 14,
            rings: 5,
            ruffle_amp: 0.06,
            phase_rad: 4.4,
            color_bot_rgb: BUSH_LEAF_BOT_RGB,
            color_mid_rgb: bias_rgb(BUSH_LEAF_MID_RGB, 0.02),
            color_top_rgb: BUSH_LEAF_TOP_RGB,
            alpha_bot: 1.0,
            alpha_top: 1.0,
        },
        FloweringBushMoundSpec {
            center_xz_m: [-0.12, end_z],
            base_y_m: 0.0,
            radius_xz_m: end_r,
            height_m: 1.92,
            radial_segs: 14,
            rings: 5,
            ruffle_amp: 0.06,
            phase_rad: 5.5,
            color_bot_rgb: BUSH_LEAF_BOT_RGB,
            color_mid_rgb: BUSH_LEAF_MID_RGB,
            color_top_rgb: BUSH_LEAF_TOP_RGB,
            alpha_bot: 1.0,
            alpha_top: 1.0,
        },
    ];
    let flowers: [&[BushBlossomPlacement]; 5] = [
        &[
            BushBlossomPlacement { theta_rad: 3.3, phi_frac: 0.45, scale_m: 1.28, spin_rad: 0.3, petal_rgb: BLOSSOM_CREAM_RGB },
            BushBlossomPlacement { theta_rad: 0.2, phi_frac: 0.36, scale_m: 1.24, spin_rad: 1.1, petal_rgb: BLOSSOM_PINK_RGB },
        ],
        &[
            BushBlossomPlacement { theta_rad: 0.1, phi_frac: 0.48, scale_m: 1.26, spin_rad: 1.4, petal_rgb: BLOSSOM_PINK_RGB },
            BushBlossomPlacement { theta_rad: 3.0, phi_frac: 0.38, scale_m: 1.24, spin_rad: 2.0, petal_rgb: BLOSSOM_YELLOW_RGB },
        ],
        &[
            BushBlossomPlacement { theta_rad: 3.0, phi_frac: 0.36, scale_m: 1.32, spin_rad: 2.2, petal_rgb: BLOSSOM_YELLOW_RGB },
            BushBlossomPlacement { theta_rad: 0.4, phi_frac: 0.38, scale_m: 1.30, spin_rad: 0.8, petal_rgb: BLOSSOM_CREAM_RGB },
        ],
        &[
            BushBlossomPlacement { theta_rad: 3.2, phi_frac: 0.42, scale_m: 1.24, spin_rad: 1.9, petal_rgb: BLOSSOM_PINK_RGB },
            BushBlossomPlacement { theta_rad: 0.3, phi_frac: 0.46, scale_m: 1.26, spin_rad: 0.5, petal_rgb: BLOSSOM_CREAM_RGB },
        ],
        &[
            BushBlossomPlacement { theta_rad: 0.2, phi_frac: 0.44, scale_m: 1.26, spin_rad: 2.7, petal_rgb: BLOSSOM_YELLOW_RGB },
            BushBlossomPlacement { theta_rad: 3.4, phi_frac: 0.40, scale_m: 1.22, spin_rad: 1.5, petal_rgb: BLOSSOM_PINK_RGB },
        ],
    ];
    for (spec, bl) in mounds.into_iter().zip(flowers) {
        push_flowering_bush_mound(&mut b, spec, bl);
    }

    if let Some((min, max)) = b.aabb() {
        let len = max[2] - min[2];
        if len > 1e-4 {
            let scale_z = HEDGEROW_LENGTH_M / len;
            let mid_z = 0.5 * (min[2] + max[2]);
            for p in &mut b.positions {
                p[2] = (p[2] - mid_z) * scale_z;
            }
        }
    }
    ground_buffer_to_zero(&mut b);
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_foliage_invariants(
        name: &str,
        buf: &MeshBuffer,
        tri_range: std::ops::RangeInclusive<usize>,
        expected_min_y: f32,
        expect_wind_mask: bool,
    ) {
        assert!(!buf.indices.is_empty(), "{name}: empty indices");
        assert_eq!(buf.indices.len() % 3, 0, "{name}: index count not multiple of 3");
        assert_eq!(buf.positions.len(), buf.normals.len(), "{name}: normals mismatch");
        assert_eq!(buf.positions.len(), buf.colors.len(), "{name}: colors mismatch");
        assert!(buf.positions.iter().flatten().all(|v| v.is_finite()), "{name}: non-finite pos");
        assert!(buf.normals.iter().flatten().all(|v| v.is_finite()), "{name}: non-finite norm");
        assert!(buf.colors.iter().flatten().all(|v| v.is_finite()), "{name}: non-finite color");
        assert!(
            tri_range.contains(&buf.triangle_count()),
            "{name}: tris={} outside {tri_range:?}",
            buf.triangle_count()
        );
        let (min, max) = buf.aabb().expect("non-empty aabb");
        assert!(
            (min[1] - expected_min_y).abs() < 1e-3,
            "{name}: min_y={} expected {expected_min_y}",
            min[1]
        );
        assert!(max[1] > 0.3, "{name}: unexpectedly short max_y={}", max[1]);
        if expect_wind_mask {
            let min_a = buf.colors.iter().map(|c| c[3]).fold(f32::INFINITY, f32::min);
            let max_a = buf.colors.iter().map(|c| c[3]).fold(f32::NEG_INFINITY, f32::max);
            assert!(
                min_a <= 0.09 && max_a >= 0.45,
                "{name}: wind mask range [{min_a}, {max_a}] invalid"
            );
            assert!(
                buf.colors.iter().all(|c| (0.0..=1.0).contains(&c[3])),
                "{name}: wind mask outside [0.0, 1.0]"
            );
        } else {
            assert!(
                buf.colors.iter().all(|c| (c[3] - 1.0).abs() < 1e-4),
                "{name}: expected opaque alpha == 1.0"
            );
        }
        for tri in buf.indices.chunks_exact(3) {
            let p0 = buf.positions[tri[0] as usize];
            let p1 = buf.positions[tri[1] as usize];
            let p2 = buf.positions[tri[2] as usize];
            let e1 = sub3(p1, p0);
            let e2 = sub3(p2, p0);
            let face = cross3(e1, e2);
            let avg_n = add3(
                add3(buf.normals[tri[0] as usize], buf.normals[tri[1] as usize]),
                buf.normals[tri[2] as usize],
            );
            let d = dot3(face, avg_n);
            assert!(
                d < -1e-6,
                "{name}: triangle {tri:?} is not Godot CW front-facing (dot={d})"
            );
        }
    }

    #[test]
    fn canonical_single_foliage_meshes_hit_budgets_grounding_and_cw_winding() {
        let pine = build_tree_pine_buffer();
        assert_foliage_invariants("tree_pine", &pine, 450..=1800, 0.0, true);
        let (_, pine_max) = pine.aabb().expect("pine aabb");
        assert!((9.5..=10.5).contains(&pine_max[1]), "pine height={}", pine_max[1]);

        let oak = build_tree_oak_buffer();
        assert_foliage_invariants("tree_oak", &oak, 500..=1800, 0.0, true);
        let (_, oak_max) = oak.aabb().expect("oak aabb");
        assert!((7.1..=7.9).contains(&oak_max[1]), "oak height={}", oak_max[1]);

        let bush = build_bush_cluster_buffer();
        assert_foliage_invariants("bush_cluster", &bush, 400..=460, 0.0, true);

        let grass = build_grass_tuft_buffer();
        assert_foliage_invariants("grass_tuft", &grass, 60..=120, 0.0, true);

        let flowers = build_wildflower_patch_buffer();
        assert_foliage_invariants("wildflower_patch", &flowers, 120..=360, 0.0, true);

        let hedge = build_farm_hedgerow_buffer();
        assert_foliage_invariants("farm_hedgerow", &hedge, 400..=1200, 0.0, false);
        let (hmin, hmax) = hedge.aabb().expect("hedge aabb");
        assert!(((hmax[2] - hmin[2]) - HEDGEROW_LENGTH_M).abs() < 0.05);
        println!(
            "foliage tris: pine={} (h={:.2}) oak={} (h={:.2}) bush={} grass={} wildflowers={} hedgerow={} (len={:.2})",
            pine.triangle_count(),
            pine_max[1],
            oak.triangle_count(),
            oak_max[1],
            bush.triangle_count(),
            grass.triangle_count(),
            flowers.triangle_count(),
            hedge.triangle_count(),
            hmax[2] - hmin[2],
        );
    }

    #[test]
    fn oak_apple_offsets_clear_every_ruffled_canopy_lobe() {
        let max_ruffle = 1.0 + OAK_LOBE_RUFFLE_AMP;
        for pos in OAK_APPLE_OFFSETS_M {
            for lobe in OAK_CLOUD_LOBES {
                let dx = (pos[0] - lobe.center_m[0]) / (lobe.radius_xz_m * max_ruffle);
                let dy = (pos[1] - lobe.center_m[1]) / (lobe.radius_y_m * max_ruffle);
                let dz = (pos[2] - lobe.center_m[2]) / (lobe.radius_xz_m * max_ruffle);
                let ell = (dx * dx + dy * dy + dz * dz).sqrt();
                assert!(
                    ell >= 1.0,
                    "apple {pos:?} buried inside oak lobe {:?} (ell={ell:.3})",
                    lobe.center_m
                );
            }
        }
    }
}
