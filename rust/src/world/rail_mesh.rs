//! Continuous spline-swept dual-rail track geometry along `rail_main`, `rail_mega`, and the
//! cross-bay north rail bridge link (pure-Rust geometry + thin Godot uploader).
//!
//! Emits three distinct local-centered track nodes (`MainRailLoop`, `MegalopolisRailLoop`,
//! `CrossBayRailBridge`), sliced along arc length into `120 m` `TrackSection_01..N` nodes sharing exact
//! seam samples and continuous `arc_m` UVs, each containing:
//! - Raised rounded pebble ballast mound (`mats.rail_ballast`, unlimited visibility, `ShadowCastingSetting::OFF`)
//! - Twin extruded sleek satin steel I-rails (`mats.steel`, `vis_range_end = 900 m` / `1200 m` on bay bridge, `ShadowCastingSetting::OFF`)
//! - Local section plump walnut sleepers/ties via `MultiMeshInstance3D` reusing `mesh_cache.box_unit`
//!   (`mats.rail_tie`, `vis_range_end = 180 m`, `ShadowCastingSetting::OFF`)
//! Plus distinct instantiated `GradeCrossings/GradeCrossing_01..N` prefabs, distinct local-centered
//! stepped concrete `BayPiers/RailPier_01..N` (`mats.stone`, unlimited visibility, shadow ON), and
//! distinct local-centered timber `RavineTrestles/RailTrestle_01..N` (`mats.wood_dark`, unlimited visibility, shadow OFF).

use crate::physics::tuning::COLLISION_LAYER_WORLD;
use crate::world::map::{
    IslandMap, RAIL_BALLAST_HALF_W_M, RoadCorridorKind, SEA_LEVEL, corridor_profile, lerp,
    smoothstep,
};
use crate::world::materials::MaterialPalette;
use crate::world::mesh_batch::{MeshBuffer, combined_aabb_center, rotate_yxz, transform_point_yxz};
use crate::world::mesh_cache::MeshCache;
use crate::world::road_mesh::{
    BakedNetworkObject, RoadNetworkParts, build_road_network_parts, sample_terrain_mesh_y,
};
use std::collections::HashMap;
use godot::builtin::{Aabb, Basis, EulerOrder, PackedFloat32Array, Vector3};
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::multi_mesh::TransformFormat;
use godot::classes::{
    BoxMesh, BoxShape3D, CollisionShape3D, Material, Mesh, MeshInstance3D, MultiMesh,
    MultiMeshInstance3D, Node3D, PackedScene, StaticBody3D,
};
use godot::obj::{NewAlloc, NewGd};
use godot::prelude::Gd;

/// Rail track geometry constants in meters.
pub const RAIL_SECTION_LEN_M: f32 = 120.0;
const RAIL_MAX_SEG_LEN_M: f32 = 3.0;
const RAIL_HALF_GAUGE_M: f32 = 0.78;
const RAIL_MIN_Y_ABOVE_SEA_M: f32 = 1.0;
const RAIL_BASE_LIFT_M: f32 = 0.14;
const RAIL_OPEN_LAND_MIN_CLEAR_M: f32 = 0.12;
const RAIL_CROSS_BAY_DECK_Y_M: f32 = 10.6;
const RAIL_RIVER_CLEARANCE_M: f32 = 2.8;

// Structural ribbons and supports use `0.0` (unlimited visibility) so tracks never chop mid-span at any camera distance.
const BALLAST_VIS_RANGE_END_M: f32 = 0.0;
const RAILS_VIS_RANGE_END_M: f32 = 900.0;
const SLEEPERS_VIS_RANGE_END_M: f32 = 180.0;
const BAY_PIER_VIS_RANGE_END_M: f32 = 0.0;
const BAY_BRIDGE_BALLAST_VIS_RANGE_END_M: f32 = 0.0;
const BAY_BRIDGE_RAILS_VIS_RANGE_END_M: f32 = 1200.0;
const BAY_BRIDGE_PIER_VIS_RANGE_END_M: f32 = 0.0;
const RAVINE_TRESTLE_VIS_RANGE_END_M: f32 = 0.0;

const BALLAST_SKIRT_HALF_W_M: f32 = RAIL_BALLAST_HALF_W_M + 0.10;
const BALLAST_SKIRT_DROP_M: f32 = 1.05;
const BALLAST_SKIRT_EMBED_M: f32 = 0.85;
const BALLAST_SAMPLE_OFFS_M: [f32; 7] = [-2.62, -1.62, -0.78, 0.0, 0.78, 1.62, 2.62];
const SLEEPER_GROUND_HALF_W_M: f32 = 1.65;
const SKIRT_GROUND_HALF_W_M: f32 = BALLAST_SKIRT_HALF_W_M;
/// Bottom-grounded `catalog/outdoor_meshes.rs` crossing deck slab thickness in meters.
const CROSSING_DECK_THICK_M: f32 = 0.16;
const CROSSING_DECK_HALF_THICK_M: f32 = CROSSING_DECK_THICK_M * 0.5;
const CROSSING_DECK_PROUD_OF_ROAD_M: f32 = 0.016;
const CROSSING_DECK_CLEAR_TERRAIN_M: f32 = 0.016;
const CROSSING_ROAD_AXIS_LIFT_MARGIN_M: f32 = 0.004;
const CROSSING_RAIL_TOP_PROUD_OF_ROAD_M: f32 = 0.048;
const CROSSING_RAIL_MIN_GROUND_CLEAR_M: f32 = 0.035;
const CROSSING_RAIL_FEATHER_M: f32 = 3.4;
const CROSSING_APRON_RADIUS_M: f32 = 12.0;
const CROSSING_DECK_CORE_RADIUS_M: f32 = 3.5;
const CROSSING_MAX_ELEV_ABOVE_ROAD_M: f32 = 2.5;
const CROSSING_PLANE_HALF_W_M: f32 = CROSSING_HALF_W_M + 0.4;
const CROSSING_PLANE_HALF_L_M: f32 = CROSSING_DECK_LEN_M * 0.5 + 0.5;
const RAIL_SYMMETRIC_SMOOTH_PASSES: usize = 14;
const RAIL_ENVELOPE_SMOOTH_PASSES: usize = 16;
const RAIL_SKIRT_SMOOTH_PASSES: usize = 8;
const RAIL_ENVELOPE_MAX_LIFT_M: f32 = 0.45;
// Keep ballast and sleepers tight up to the wooden crossing deck overhang (`clr = 1.2 m` on UrbanGrid)
// so bare steel rails never hover across hollow troughs while staying fully sunk beneath asphalt (`clr <= -0.10`).
const CROSSING_BALLAST_SINK_RADIUS_M: f32 = 6.5;
const CROSSING_BALLAST_SINK_START_M: f32 = 1.05;
const CROSSING_BALLAST_SINK_END_M: f32 = -0.10;
const CROSSING_BALLAST_EXTRA_SINK_M: f32 = 0.24;
const CROSSING_BALLAST_MIN_ABOVE_GROUND_M: f32 = 0.035;
const CROSSING_SLEEPER_HIDE_THRESHOLD: f32 = 0.85;
const CROSSING_SLOPE_SAMPLE_M: f32 = 2.0;
const I_RAIL_HEIGHT_M: f32 = 0.220;
const BALLAST_CROWN_HALF_W_M: f32 = 1.62;
const BALLAST_CROWN_COLLIDER_OFFSET_M: f32 = 0.03;
const BALLAST_CROWN_PEAK_OFFSET_M: f32 = 0.045;
const BALLAST_BELOW_RAIL_FOOT_CLEAR_M: f32 = 0.025;
const BALLAST_SHOULDER_OUTER_W_M: f32 = 2.62;
const BALLAST_SHOULDER_DROP_M: f32 = 0.27;
const GROUND_COLLIDER_THICK_M: f32 = 0.80;
const GROUND_COLLIDER_OVERLAP_M: f32 = 0.28;
/// Rounded 9-point ballast cross-section `(lateral_offset_m, y_offset_m)` excluding the outer terrain skirt drop.
const BALLAST_CROWN_PROFILE: &[[f32; 2]] = &[
    [-2.62, -0.24],
    [-2.12, -0.05],
    [-1.62, 0.03],
    [0.00, 0.045],
    [1.62, 0.03],
    [2.12, -0.05],
    [2.62, -0.24],
];
const BALLAST_US: [f32; 9] = [-0.62, -0.42, -0.18, 0.02, 0.50, 0.98, 1.18, 1.42, 1.62];

const TIE_SPACING_M: f32 = 2.4;
const TIE_WIDTH_M: f32 = 3.15;
const TIE_HEIGHT_M: f32 = 0.22;
const TIE_DEPTH_M: f32 = 0.36;

/// Sleek chamfered satin steel I-rail profile `(right_from_rail_center_m, height_above_tie_top_m)`
/// ordered left-to-right so `(a0, a1, b1), (a0, b1, b0)` is Godot CW.
const I_RAIL_PROFILE: &[[f32; 2]] = &[
    [-0.072, 0.00],
    [-0.072, 0.034],
    [-0.026, 0.052],
    [-0.024, 0.155],
    [-0.056, 0.172],
    [-0.056, 0.205],
    [-0.042, 0.220],
    [0.042, 0.220],
    [0.056, 0.205],
    [0.056, 0.172],
    [0.024, 0.155],
    [0.026, 0.052],
    [0.072, 0.034],
    [0.072, 0.00],
];

const PIER_SPACING_M: f32 = 26.0;
const PIER_MIN_CLEARANCE_M: f32 = 1.8;
const DECK_TOP_OFFSET_M: f32 = 0.045;
const DECK_COLLIDER_WIDTH_M: f32 = 5.24;
const DECK_COLLIDER_THICK_M: f32 = 0.60;
const DECK_COLLIDER_OVERLAP_M: f32 = 0.28;
const CROSSING_HALF_W_M: f32 = 2.3;
const CROSSING_DECK_LEN_M: f32 = 9.0;
const CROSSING_MIN_SEPARATION_M: f32 = 18.0;

const UV_M_PER_TILE: f32 = 6.0;

/// Single sleeper/tie placement uploaded into a section's `MultiMeshInstance3D`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SleeperInstance {
    pub pos: [f32; 3],
    pub yaw_rad: f32,
    pub pitch_rad: f32,
}

/// One arc-length-sliced rail track section with local ballast, steel rails, and sleepers.
#[derive(Debug, Clone, Default)]
pub struct RailTrackSection {
    pub ballast: MeshBuffer,
    pub rails: MeshBuffer,
    pub sleepers: Vec<SleeperInstance>,
}

/// Single road-rail grade crossing prefab placement.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GradeCrossingPlacement {
    pub pos: [f32; 3],
    pub yaw_rad: f32,
    pub pitch_rad: f32,
    pub roll_rad: f32,
}

/// Single concrete bay pier or timber ravine trestle bent placement.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RailSupportPlacement {
    pub pos: [f32; 3],
    pub top_y: f32,
    pub base_y: f32,
    pub yaw_rad: f32,
    pub is_bay_pier: bool,
}

/// Single world-space static box collider shifted relative to track origin on upload.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RailColliderBox {
    pub center: [f32; 3],
    pub size: [f32; 3],
    pub rot_yxz: [f32; 3],
}

/// Pure-Rust modular sections and distinct placements for a single rail track.
#[derive(Debug, Clone, Default)]
pub struct RailTrackParts {
    pub sections: Vec<RailTrackSection>,
    pub crossings: Vec<GradeCrossingPlacement>,
    pub bay_piers: Vec<RailSupportPlacement>,
    pub ravine_trestles: Vec<RailSupportPlacement>,
    pub colliders: Vec<RailColliderBox>,
}

/// Structured pure-Rust rail network split into the three distinct tracks.
#[derive(Debug, Clone, Default)]
pub struct RailNetworkParts {
    pub main_loop: RailTrackParts,
    pub mega_loop: RailTrackParts,
    pub cross_bay_bridge: RailTrackParts,
}

/// Pure-Rust indexed geometry buffers and tie transforms for the entire rail network.
#[derive(Debug, Clone, Default)]
pub struct RailNetworkBuffers {
    pub ballast: MeshBuffer,
    pub rails: MeshBuffer,
    pub crossings: MeshBuffer,
    pub bay_piers: MeshBuffer,
    pub ravine_trestles: MeshBuffer,
    pub sleepers: Vec<SleeperInstance>,
}

#[derive(Clone, Copy)]
struct TrackSample {
    x: f32,
    y: f32,
    z: f32,
    ground_y: f32,
    smooth_sleeper_floor_y: f32,
    min_skirt_ground_y: f32,
    tx: f32,
    tz: f32,
    arc_m: f32,
    over_water: bool,
    /// `0.0` on open track, `1.0` inside a road carriageway (depresses ballast & skips sleepers).
    crossing_ballast_blend: f32,
    /// Smoothed `0.0..1.0` transition ramp easing steel rails flush across grade crossings without kinks.
    crossing_rail_blend: f32,
    /// Target road asphalt elevation at this sample when a crossing blend is active.
    crossing_road_y: f32,
    /// Minimum dry-land rail-head elevation floor for left/right rails (prevents dips or cross-slope bleed).
    rail_top_floor_l: f32,
    rail_top_floor_r: f32,
    /// `true` when locked onto a verified crossing deck plane (already cleared against terrain & asphalt).
    crossing_core_lock: bool,
    /// Exact crossing deck transform when inside a crossing apron, so twin rails bank flush with the deck plane.
    crossing_plane: Option<GradeCrossingPlacement>,
}

/// Evaluate exact top-plane height of a tilted bottom-grounded crossing deck at world `(px, pz)`.
pub fn crossing_deck_top_y_at(c: &GradeCrossingPlacement, px: f32, pz: f32) -> f32 {
    let rot = [c.pitch_rad, c.yaw_rad, c.roll_rad];
    let top_c = transform_point_yxz(c.pos, rot, [0.0, CROSSING_DECK_THICK_M, 0.0]);
    let n = rotate_yxz(rot, [0.0, 1.0, 0.0]);
    if n[1].abs() < 1e-4 {
        return top_c[1];
    }
    top_c[1] - (n[0] * (px - top_c[0]) + n[2] * (pz - top_c[2])) / n[1]
}

/// Evaluate a tilted crossing deck's top plane clamped strictly to the deck footprint plus margin
/// so steep banked crossings never extrapolate downward into surrounding ground or roads.
fn crossing_deck_top_y_clamped(c: &GradeCrossingPlacement, px: f32, pz: f32) -> f32 {
    let dx = px - c.pos[0];
    let dz = pz - c.pos[2];
    let (sy, cy) = c.yaw_rad.sin_cos();
    // Inverse yaw rotation into crossing local XZ (`+X = (cy, -sy)`, `+Z = (sy, cy)`).
    let lx = (dx * cy - dz * sy).clamp(-CROSSING_PLANE_HALF_W_M, CROSSING_PLANE_HALF_W_M);
    let lz = (dx * sy + dz * cy).clamp(-CROSSING_PLANE_HALF_L_M, CROSSING_PLANE_HALF_L_M);
    let cx = c.pos[0] + lx * cy + lz * sy;
    let cz = c.pos[2] - lx * sy + lz * cy;
    crossing_deck_top_y_at(c, cx, cz)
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
fn normalize3(v: [f32; 3]) -> [f32; 3] {
    let len_sq = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
    if len_sq <= 1e-12 {
        return [0.0, 1.0, 0.0];
    }
    let inv = len_sq.sqrt().recip();
    [v[0] * inv, v[1] * inv, v[2] * inv]
}

fn push_cw_strip_quad(
    buf: &mut MeshBuffer,
    a0: [f32; 3],
    b0: [f32; 3],
    a1: [f32; 3],
    b1: [f32; 3],
    uv_a0: [f32; 2],
    uv_b0: [f32; 2],
    uv_a1: [f32; 2],
    uv_b1: [f32; 2],
) {
    let e1 = [a1[0] - a0[0], a1[1] - a0[1], a1[2] - a0[2]];
    let e2 = [b1[0] - a0[0], b1[1] - a0[1], b1[2] - a0[2]];
    let n = normalize3(cross3(e2, e1));
    let base = buf.positions.len() as i32;
    buf.positions.extend_from_slice(&[a0, b0, a1, b1]);
    buf.normals.extend_from_slice(&[n, n, n, n]);
    buf.uvs.extend_from_slice(&[uv_a0, uv_b0, uv_a1, uv_b1]);
    buf.indices
        .extend_from_slice(&[base, base + 2, base + 3, base, base + 3, base + 1]);
}

fn resample_track_xz(pts: &[[f32; 2]], closed: bool, max_seg_m: f32) -> Vec<[f32; 2]> {
    if pts.len() < 2 {
        return pts.to_vec();
    }
    let seg_count = if closed { pts.len() } else { pts.len() - 1 };
    let mut out = Vec::with_capacity(seg_count * 2 + 1);
    out.push(pts[0]);
    for i in 0..seg_count {
        let a = pts[i];
        let b = pts[(i + 1) % pts.len()];
        let dist = (b[0] - a[0]).hypot(b[1] - a[1]);
        if dist < 0.05 {
            continue;
        }
        let steps = (dist / max_seg_m).ceil().max(1.0) as usize;
        for s in 1..=steps {
            if closed && i == seg_count - 1 && s == steps {
                continue;
            }
            let t = s as f32 / steps as f32;
            out.push([lerp(a[0], b[0], t), lerp(a[1], b[1], t)]);
        }
    }
    out
}

fn triangle_bary_y_at_xz(a: [f32; 3], b: [f32; 3], c: [f32; 3], x: f32, z: f32) -> Option<f32> {
    let v0x = b[0] - a[0];
    let v0z = b[2] - a[2];
    let v1x = c[0] - a[0];
    let v1z = c[2] - a[2];
    let denom = v0x * v1z - v1x * v0z;
    if denom.abs() < 1e-6 {
        return None;
    }
    let v2x = x - a[0];
    let v2z = z - a[2];
    let u = (v2x * v1z - v1x * v2z) / denom;
    let v = (v0x * v2z - v2x * v0z) / denom;
    let w = 1.0 - u - v;
    if u >= -1e-3 && v >= -1e-3 && w >= -1e-3 {
        Some(a[1] * w + b[1] * u + c[1] * v)
    } else {
        None
    }
}

fn build_crossing_asphalt_grid(
    road_parts: &RoadNetworkParts,
    crossing_xzs: &[[f32; 2]],
) -> HashMap<(i32, i32), Vec<[[f32; 3]; 3]>> {
    const CELL_M: f32 = 8.0;
    let mut active_cells: HashMap<(i32, i32), Vec<[[f32; 3]; 3]>> = HashMap::new();
    for p in crossing_xzs {
        let cx = (p[0] / CELL_M).floor() as i32;
        let cz = (p[1] / CELL_M).floor() as i32;
        for dz in -1..=1 {
            for dx in -1..=1 {
                active_cells.entry((cx + dx, cz + dz)).or_default();
            }
        }
    }
    for buf in road_parts.all_asphalt_buffers() {
        for tri in buf.indices.chunks_exact(3) {
            let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
            if buf.normals[i0][1] < 0.5 || buf.normals[i1][1] < 0.5 || buf.normals[i2][1] < 0.5 {
                continue;
            }
            let (a, b, c) = (buf.positions[i0], buf.positions[i1], buf.positions[i2]);
            let x0 = (a[0].min(b[0]).min(c[0]) / CELL_M).floor() as i32;
            let x1 = (a[0].max(b[0]).max(c[0]) / CELL_M).floor() as i32;
            let z0 = (a[2].min(b[2]).min(c[2]) / CELL_M).floor() as i32;
            let z1 = (a[2].max(b[2]).max(c[2]) / CELL_M).floor() as i32;
            for gz in z0..=z1 {
                for gx in x0..=x1 {
                    if let Some(bucket) = active_cells.get_mut(&(gx, gz)) {
                        bucket.push([a, b, c]);
                    }
                }
            }
        }
    }
    active_cells
}

fn sample_asphalt_grid_y(
    grid: &HashMap<(i32, i32), Vec<[[f32; 3]; 3]>>,
    x: f32,
    z: f32,
) -> Option<f32> {
    let key = ((x / 8.0).floor() as i32, (z / 8.0).floor() as i32);
    let tris = grid.get(&key)?;
    let mut best = f32::NEG_INFINITY;
    for &[a, b, c] in tris {
        if let Some(y) = triangle_bary_y_at_xz(a, b, c, x, z) {
            best = best.max(y);
        }
    }
    best.is_finite().then_some(best)
}

#[cfg(test)]
fn build_track_samples(
    map: &IslandMap,
    pts: &[[f32; 2]],
    closed: bool,
    is_bay_bridge: bool,
) -> Vec<TrackSample> {
    build_track_samples_with_crossings(map, pts, closed, is_bay_bridge, &[], None)
}

fn build_track_samples_with_crossings(
    map: &IslandMap,
    pts: &[[f32; 2]],
    closed: bool,
    is_bay_bridge: bool,
    crossings: &[(GradeCrossingPlacement, f32)],
    asphalt_grid: Option<&HashMap<(i32, i32), Vec<[[f32; 3]; 3]>>>,
) -> Vec<TrackSample> {
    let xz = resample_track_xz(pts, closed, RAIL_MAX_SEG_LEN_M);
    let n = xz.len();
    if n < 2 {
        return Vec::new();
    }

    let mut raw_y = Vec::with_capacity(n);
    let mut ground_y = Vec::with_capacity(n);
    let mut max_sleeper_ground_y = Vec::with_capacity(n);
    let mut min_skirt_ground_y = Vec::with_capacity(n);
    let mut tangents = Vec::with_capacity(n);
    let mut over_water = Vec::with_capacity(n);
    let mut crossing_ballast_blend = Vec::with_capacity(n);
    let mut crossing_rail_blend = Vec::with_capacity(n);
    let mut crossing_core_lock = Vec::with_capacity(n);
    let mut crossing_road_y = Vec::with_capacity(n);
    let mut rail_top_floor_l = Vec::with_capacity(n);
    let mut rail_top_floor_r = Vec::with_capacity(n);
    let mut crossing_plane: Vec<Option<GradeCrossingPlacement>> = Vec::with_capacity(n);
    for (i, p) in xz.iter().enumerate() {
        let il = if closed { (i + n - 1) % n } else { i.saturating_sub(1) };
        let ir = if closed { (i + 1) % n } else { (i + 1).min(n - 1) };
        let dx = xz[ir][0] - xz[il][0];
        let dz = xz[ir][1] - xz[il][1];
        let len = dx.hypot(dz).max(1e-4);
        let tx = dx / len;
        let tz = dz / len;
        let rx = -tz;
        let rz = tx;
        tangents.push([tx, tz]);

        let g = sample_terrain_mesh_y(map, p[0], p[1]);
        let g_rail_l = sample_terrain_mesh_y(map, p[0] - rx * RAIL_HALF_GAUGE_M, p[1] - rz * RAIL_HALF_GAUGE_M);
        let g_rail_r = sample_terrain_mesh_y(map, p[0] + rx * RAIL_HALF_GAUGE_M, p[1] + rz * RAIL_HALF_GAUGE_M);
        let mut max_slp_g = g;
        let mut min_skt_g = g;
        for &lat in &BALLAST_SAMPLE_OFFS_M {
            let gy = sample_terrain_mesh_y(map, p[0] + rx * lat, p[1] + rz * lat);
            min_skt_g = min_skt_g.min(gy);
            if lat.abs() <= SLEEPER_GROUND_HALF_W_M {
                max_slp_g = max_slp_g.max(gy);
            }
        }
        // Sample adjacent half-segment midpoints across sleeper and skirt footprints so ridges
        // or gullies falling between stations never poke sleepers or float ballast skirts.
        let sample_pts = [
            *p,
            [(p[0] + xz[il][0]) * 0.5, (p[1] + xz[il][1]) * 0.5],
            [(p[0] + xz[ir][0]) * 0.5, (p[1] + xz[ir][1]) * 0.5],
        ];
        for sp in sample_pts {
            for lat in [-SLEEPER_GROUND_HALF_W_M, 0.0, SLEEPER_GROUND_HALF_W_M] {
                max_slp_g = max_slp_g.max(sample_terrain_mesh_y(
                    map,
                    sp[0] + rx * lat,
                    sp[1] + rz * lat,
                ));
            }
            for lat in [-SKIRT_GROUND_HALF_W_M, SKIRT_GROUND_HALF_W_M] {
                min_skt_g = min_skt_g.min(sample_terrain_mesh_y(
                    map,
                    sp[0] + rx * lat,
                    sp[1] + rz * lat,
                ));
            }
        }

        let water = !map.is_land(p[0], p[1]);
        let (rd, rw, _) = map.river_dist(p[0], p[1]);
        let river_floor = if rd < rw + 6.0 {
            map.river_water_y(p[0], p[1]) + RAIL_RIVER_CLEARANCE_M
        } else {
            f32::NEG_INFINITY
        };
        let approx_base_y = g.max(SEA_LEVEL + RAIL_MIN_Y_ABOVE_SEA_M) + RAIL_BASE_LIFT_M;
        let t_norm = i as f32 / (n - 1).max(1) as f32;
        let bay_arch = smoothstep(0.0, 0.25, t_norm) * smoothstep(1.0, 0.75, t_norm);
        let bay_elev_above_ground = if is_bay_bridge && (water || bay_arch > 0.15) {
            lerp(approx_base_y, RAIL_CROSS_BAY_DECK_Y_M.max(approx_base_y), bay_arch) - g
        } else {
            0.0
        };
        let nearest_crossing = crossings
            .iter()
            .map(|&(pl, ry)| ((p[0] - pl.pos[0]).hypot(p[1] - pl.pos[2]), pl, ry))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .filter(|&(d, _, _)| d <= CROSSING_APRON_RADIUS_M);
        let (clr, kind) = if water {
            (f32::INFINITY, RoadCorridorKind::FrontierTrail)
        } else {
            map.road_corridor
                .query_asphalt_clearance(p[0], p[1], CROSSING_RAIL_FEATHER_M)
        };
        let on_non_trail_road = kind != RoadCorridorKind::FrontierTrail
            && clr < CROSSING_RAIL_FEATHER_M
            && bay_elev_above_ground < CROSSING_MAX_ELEV_ABOVE_ROAD_M;
        let (b_blend, r_blend, core_lock, c_road_y, c_plane, r_floor_l, r_floor_r) = if water {
            (0.0, 0.0, false, g, None, f32::NEG_INFINITY, f32::NEG_INFINITY)
        } else if let Some((d_cross, pl, exact_cr_y)) = nearest_crossing {
            let in_core = d_cross <= CROSSING_DECK_CORE_RADIUS_M;
            let grid_y = asphalt_grid.and_then(|ag| sample_asphalt_grid_y(ag, p[0], p[1]));
            let fallback_y =
                g + corridor_profile(kind).surface_offset_m + CROSSING_ROAD_AXIS_LIFT_MARGIN_M;
            let road_y = if in_core {
                grid_y.unwrap_or(exact_cr_y).max(exact_cr_y)
            } else {
                grid_y.unwrap_or(fallback_y)
            };
            if !on_non_trail_road && !in_core {
                (
                    0.0,
                    0.0,
                    false,
                    g,
                    None,
                    g.max(g_rail_l) + CROSSING_RAIL_MIN_GROUND_CLEAR_M,
                    g.max(g_rail_r) + CROSSING_RAIL_MIN_GROUND_CLEAR_M,
                )
            } else {
                let bb = if in_core {
                    1.0
                } else if on_non_trail_road
                    && d_cross <= CROSSING_BALLAST_SINK_RADIUS_M
                    && clr < CROSSING_BALLAST_SINK_START_M
                {
                    smoothstep(CROSSING_BALLAST_SINK_START_M, CROSSING_BALLAST_SINK_END_M, clr)
                } else {
                    0.0
                };
                let rb = if in_core {
                    1.0
                } else if on_non_trail_road {
                    smoothstep(CROSSING_RAIL_FEATHER_M, -0.15, clr)
                } else {
                    0.0
                };
                let road_floor = if bb > 0.0 || in_core {
                    road_y + CROSSING_DECK_PROUD_OF_ROAD_M + 0.022
                } else {
                    f32::NEG_INFINITY
                };
                (
                    bb,
                    rb,
                    in_core,
                    road_y,
                    (rb > 0.0 && d_cross <= CROSSING_PLANE_HALF_L_M + 2.5).then_some(pl),
                    (g.max(g_rail_l) + CROSSING_RAIL_MIN_GROUND_CLEAR_M).max(road_floor),
                    (g.max(g_rail_r) + CROSSING_RAIL_MIN_GROUND_CLEAR_M).max(road_floor),
                )
            }
        } else {
            (
                0.0,
                0.0,
                false,
                g,
                None,
                g.max(g_rail_l) + CROSSING_RAIL_MIN_GROUND_CLEAR_M,
                g.max(g_rail_r) + CROSSING_RAIL_MIN_GROUND_CLEAR_M,
            )
        };
        let support_g = if !water && b_blend <= 0.0 && r_blend < 0.5 {
            max_slp_g
        } else {
            g
        };
        let mut y = support_g.max(SEA_LEVEL + RAIL_MIN_Y_ABOVE_SEA_M) + RAIL_BASE_LIFT_M;
        y = y.max(river_floor);
        if is_bay_bridge && b_blend <= 0.0 && r_blend <= 0.0 {
            let bridge_y = lerp(y, RAIL_CROSS_BAY_DECK_Y_M.max(y), bay_arch);
            if water || bay_arch > 0.15 {
                y = y.max(bridge_y);
            }
        }
        raw_y.push(y);
        ground_y.push(g);
        max_sleeper_ground_y.push(max_slp_g);
        min_skirt_ground_y.push(min_skt_g);
        over_water.push(water);
        crossing_ballast_blend.push(b_blend);
        crossing_rail_blend.push(r_blend);
        crossing_core_lock.push(core_lock);
        crossing_road_y.push(if b_blend > 0.0 || r_blend > 0.0 { c_road_y } else { y });
        rail_top_floor_l.push(r_floor_l);
        rail_top_floor_r.push(r_floor_r);
        crossing_plane.push(c_plane);
    }

    // Pin crossing cores to exact crossing bed height, then run 6 symmetric smoothing passes so
    // tracks curve tangentially into and out of every crossing deck.
    let mut smooth_y = raw_y.clone();
    let mut smooth_rail_blend = crossing_rail_blend.clone();
    let crossing_bed_y: Vec<Option<f32>> = (0..n)
        .map(|i| {
            if !crossing_core_lock[i] {
                return None;
            }
            let rail_top_target = match crossing_plane[i] {
                Some(c) => {
                    crossing_deck_top_y_at(&c, xz[i][0], xz[i][1])
                        + (CROSSING_RAIL_TOP_PROUD_OF_ROAD_M - CROSSING_DECK_PROUD_OF_ROAD_M)
                }
                None => crossing_road_y[i] + CROSSING_RAIL_TOP_PROUD_OF_ROAD_M,
            };
            Some(rail_top_target - I_RAIL_HEIGHT_M - TIE_HEIGHT_M)
        })
        .collect();
    for i in 0..n {
        if let Some(bed_y) = crossing_bed_y[i] {
            smooth_y[i] = bed_y;
            smooth_rail_blend[i] = 1.0;
        }
    }
    for _ in 0..RAIL_SYMMETRIC_SMOOTH_PASSES {
        let prev = smooth_y.clone();
        let prev_rb = smooth_rail_blend.clone();
        for i in 0..n {
            if (!closed && (i == 0 || i == n - 1)) || crossing_core_lock[i] {
                continue;
            }
            let il = if closed { (i + n - 1) % n } else { i - 1 };
            let ir = if closed { (i + 1) % n } else { i + 1 };
            smooth_y[i] = (prev[il] + prev[i] * 2.0 + prev[ir]) * 0.25;
            // Only smooth crossing_rail_blend inside the crossing apron so it never bleeds
            // outward over open grass (where sample spacing would bury ballast & sleepers).
            if crossing_rail_blend[i] > 0.0 {
                smooth_rail_blend[i] = (prev_rb[il] + prev_rb[i] * 2.0 + prev_rb[ir]) * 0.25;
            }
        }
    }
    // Re-clamp non-crossing samples with a smooth `open_weight` ramp across `smooth_rail_blend`
    // so open-land crests never poke through while crossing aprons taper continuously with zero cliff.
    for i in 0..n {
        if crossing_core_lock[i] {
            if let Some(bed_y) = crossing_bed_y[i] {
                smooth_y[i] = bed_y;
            }
            smooth_rail_blend[i] = 1.0;
        } else if !over_water[i] {
            let min_rail_bed_y =
                rail_top_floor_l[i].max(rail_top_floor_r[i]) - I_RAIL_HEIGHT_M - TIE_HEIGHT_M;
            let open_weight = (1.0 - smooth_rail_blend[i]).clamp(0.0, 1.0);
            let floor_y = if crossing_ballast_blend[i] <= 0.0 && open_weight > 0.0 {
                let open_floor = (max_sleeper_ground_y[i] + RAIL_OPEN_LAND_MIN_CLEAR_M).max(min_rail_bed_y);
                lerp(min_rail_bed_y, open_floor, open_weight)
            } else {
                min_rail_bed_y
            };
            smooth_y[i] = smooth_y[i].max(floor_y);
        }
    }
    // Run 16 upward-only envelope relaxation passes on all non-water, non-crossing-core samples
    // (capped at +0.45 m above raw floor) to remove 6.25 m terrain stair-step ripples smoothly.
    let raw_floor = smooth_y.clone();
    for _ in 0..RAIL_ENVELOPE_SMOOTH_PASSES {
        let prev = smooth_y.clone();
        for i in 0..n {
            if (!closed && (i == 0 || i == n - 1)) || crossing_core_lock[i] || over_water[i] {
                continue;
            }
            let il = if closed { (i + n - 1) % n } else { i - 1 };
            let ir = if closed { (i + 1) % n } else { i + 1 };
            let avg = (prev[il] + prev[i] * 2.0 + prev[ir]) * 0.25;
            smooth_y[i] = prev[i].max(avg.min(raw_floor[i] + RAIL_ENVELOPE_MAX_LIFT_M));
        }
    }
    // Smooth sleeper ground floor upward-only (16 passes) so ballast crown never re-injects raw
    // 6.25 m sawtooth steps while staying >= raw `max_sleeper_ground_y`.
    let mut smooth_sleeper_floor_y = max_sleeper_ground_y.clone();
    for _ in 0..RAIL_ENVELOPE_SMOOTH_PASSES {
        let prev = smooth_sleeper_floor_y.clone();
        for i in 0..n {
            if (!closed && (i == 0 || i == n - 1)) || crossing_core_lock[i] || over_water[i] {
                continue;
            }
            let il = if closed { (i + n - 1) % n } else { i - 1 };
            let ir = if closed { (i + 1) % n } else { i + 1 };
            let avg = (prev[il] + prev[i] * 2.0 + prev[ir]) * 0.25;
            smooth_sleeper_floor_y[i] =
                prev[i].max(avg.min(max_sleeper_ground_y[i] + RAIL_ENVELOPE_MAX_LIFT_M));
        }
    }
    // Smooth embankment skirt bottoms downward-only (8 passes) so side walls remain strictly buried
    // with smooth continuous lighting normals.
    let mut smooth_skirt_ground_y = min_skirt_ground_y.clone();
    for _ in 0..RAIL_SKIRT_SMOOTH_PASSES {
        let prev = smooth_skirt_ground_y.clone();
        for i in 0..n {
            if (!closed && (i == 0 || i == n - 1)) || over_water[i] {
                continue;
            }
            let il = if closed { (i + n - 1) % n } else { i - 1 };
            let ir = if closed { (i + 1) % n } else { i + 1 };
            let avg = (prev[il] + prev[i] * 2.0 + prev[ir]) * 0.25;
            smooth_skirt_ground_y[i] = prev[i].min(avg);
        }
    }

    let mut samples = Vec::with_capacity(n);
    let mut arc = 0.0_f32;
    for i in 0..n {
        if i > 0 {
            arc += (xz[i][0] - xz[i - 1][0]).hypot(xz[i][1] - xz[i - 1][1]);
        }
        samples.push(TrackSample {
            x: xz[i][0],
            y: smooth_y[i],
            z: xz[i][1],
            ground_y: ground_y[i],
            smooth_sleeper_floor_y: smooth_sleeper_floor_y[i],
            min_skirt_ground_y: smooth_skirt_ground_y[i],
            tx: tangents[i][0],
            tz: tangents[i][1],
            arc_m: arc,
            over_water: over_water[i],
            crossing_ballast_blend: crossing_ballast_blend[i],
            crossing_rail_blend: smooth_rail_blend[i],
            crossing_road_y: crossing_road_y[i],
            rail_top_floor_l: rail_top_floor_l[i],
            rail_top_floor_r: rail_top_floor_r[i],
            crossing_core_lock: crossing_core_lock[i],
            crossing_plane: crossing_plane[i],
        });
    }
    samples
}

fn push_cw_strip_quad_smooth(
    buf: &mut MeshBuffer,
    a0: [f32; 3],
    b0: [f32; 3],
    a1: [f32; 3],
    b1: [f32; 3],
    na0: [f32; 3],
    nb0: [f32; 3],
    na1: [f32; 3],
    nb1: [f32; 3],
    uv_a0: [f32; 2],
    uv_b0: [f32; 2],
    uv_a1: [f32; 2],
    uv_b1: [f32; 2],
) {
    let base = buf.positions.len() as i32;
    buf.positions.extend_from_slice(&[a0, b0, a1, b1]);
    buf.normals.extend_from_slice(&[na0, nb0, na1, nb1]);
    buf.uvs.extend_from_slice(&[uv_a0, uv_b0, uv_a1, uv_b1]);
    buf.indices
        .extend_from_slice(&[base, base + 2, base + 3, base, base + 3, base + 1]);
}

/// Unified rail-foot elevation shared by steel I-rails, walnut sleepers, and ballast crown so
/// rails never dip below ballast or sleepers along grade-crossing approach ramps.
#[inline]
fn track_rail_base_y(s: &TrackSample) -> f32 {
    track_rail_base_y_at(s, s.x, s.z, 0.5 * (s.rail_top_floor_l + s.rail_top_floor_r))
}

#[inline]
fn track_rail_base_y_at(s: &TrackSample, px: f32, pz: f32, rail_top_floor_y: f32) -> f32 {
    let open_base = s.y + TIE_HEIGHT_M;
    if s.crossing_core_lock
        && let Some(c) = s.crossing_plane
    {
        // Crossing decks are already lifted clear of terrain and asphalt across a 9x9 grid, so
        // locked deck samples track the exact banked plane without uphill cross-slope bleed.
        return crossing_deck_top_y_clamped(&c, px, pz)
            + (CROSSING_RAIL_TOP_PROUD_OF_ROAD_M - CROSSING_DECK_PROUD_OF_ROAD_M)
            - I_RAIL_HEIGHT_M;
    }
    // `s.y` already blends smoothly from `crossing_bed_y` into open land over 14 symmetric passes;
    // apply only the lateral crossing-bank delta outside the locked core so rails never double-blend
    // or plunge beneath ballast at crossing approach boundaries.
    let blended = match s.crossing_plane {
        Some(c) if s.crossing_rail_blend > 0.0 => {
            let bank_delta = crossing_deck_top_y_clamped(&c, px, pz)
                - crossing_deck_top_y_clamped(&c, s.x, s.z);
            open_base + bank_delta * s.crossing_rail_blend
        }
        _ => open_base,
    };
    if s.over_water {
        blended
    } else {
        blended.max(rail_top_floor_y - I_RAIL_HEIGHT_M)
    }
}

#[inline]
fn track_rail_bases_lr(s: &TrackSample) -> (f32, f32) {
    let rx = -s.tz;
    let rz = s.tx;
    let bl = track_rail_base_y_at(
        s,
        s.x - rx * RAIL_HALF_GAUGE_M,
        s.z - rz * RAIL_HALF_GAUGE_M,
        s.rail_top_floor_l,
    );
    let br = track_rail_base_y_at(
        s,
        s.x + rx * RAIL_HALF_GAUGE_M,
        s.z + rz * RAIL_HALF_GAUGE_M,
        s.rail_top_floor_r,
    );
    (bl, br)
}

fn track_ballast_center_y(s: &TrackSample) -> f32 {
    let rail_base_y = track_rail_base_y(s);
    let (rail_base_l, rail_base_r) = track_rail_bases_lr(s);
    let min_rail_base_y = rail_base_l.min(rail_base_r);
    let clear_floor = if !s.over_water && s.crossing_ballast_blend <= 0.0 {
        s.smooth_sleeper_floor_y + CROSSING_BALLAST_MIN_ABOVE_GROUND_M
    } else {
        s.ground_y + CROSSING_BALLAST_MIN_ABOVE_GROUND_M
    };
    let open_deck_y = (rail_base_y - TIE_HEIGHT_M).max(clear_floor);
    let crossing_sink_y =
        s.crossing_road_y.min(s.ground_y + CROSSING_DECK_PROUD_OF_ROAD_M) - CROSSING_BALLAST_EXTRA_SINK_M;
    // Ease-in quadratically so pebble ballast stays full-height right up to the wooden deck lip
    // before tucking cleanly below the planks (no hollow trough or floating rails).
    let bb_ease = s.crossing_ballast_blend * s.crossing_ballast_blend;
    let raw_center_y = lerp(open_deck_y, open_deck_y.min(crossing_sink_y), bb_ease);
    // Hard invariant: never let the ballast crown peak exceed either emitted rail's foot bottom
    // (fixes concave crossing approaches where `clear_floor` previously swelled gravel over rails).
    let rail_foot_cap_y =
        min_rail_base_y - BALLAST_CROWN_PEAK_OFFSET_M - BALLAST_BELOW_RAIL_FOOT_CLEAR_M;
    raw_center_y.min(rail_foot_cap_y)
}

fn build_ballast_profile(s: &TrackSample, right: [f32; 2], drop: f32) -> ([[f32; 3]; 9], [[f32; 3]; 9]) {
    let mut pts = [[0.0_f32; 3]; 9];
    let center_y = track_ballast_center_y(s);
    let skirt_y = center_y - drop;
    pts[0] = [
        s.x - right[0] * BALLAST_SKIRT_HALF_W_M,
        skirt_y,
        s.z - right[1] * BALLAST_SKIRT_HALF_W_M,
    ];
    for (k, p) in BALLAST_CROWN_PROFILE.iter().enumerate() {
        pts[k + 1] = [
            s.x + right[0] * p[0],
            center_y + p[1],
            s.z + right[1] * p[0],
        ];
    }
    pts[8] = [
        s.x + right[0] * BALLAST_SKIRT_HALF_W_M,
        skirt_y,
        s.z + right[1] * BALLAST_SKIRT_HALF_W_M,
    ];

    let mut seg_n = [[0.0_f32, 1.0, 0.0]; 8];
    let fwd = [s.tx, 0.0, s.tz];
    for f in 0..8 {
        let lat = [
            pts[f + 1][0] - pts[f][0],
            pts[f + 1][1] - pts[f][1],
            pts[f + 1][2] - pts[f][2],
        ];
        seg_n[f] = normalize3(cross3(lat, fwd));
    }
    let mut nrms = [[0.0_f32, 1.0, 0.0]; 9];
    nrms[0] = seg_n[0];
    for k in 1..8 {
        nrms[k] = normalize3([
            seg_n[k - 1][0] + seg_n[k][0],
            seg_n[k - 1][1] + seg_n[k][1],
            seg_n[k - 1][2] + seg_n[k][2],
        ]);
    }
    nrms[8] = seg_n[7];
    (pts, nrms)
}

fn oriented_slab_collider(
    p0: [f32; 3],
    p1: [f32; 3],
    width_m: f32,
    thick_m: f32,
    overlap_m: f32,
) -> Option<RailColliderBox> {
    let dx = p1[0] - p0[0];
    let dz = p1[2] - p0[2];
    let horiz = dx.hypot(dz);
    if horiz < 0.05 {
        return None;
    }
    let dy = p1[1] - p0[1];
    let seg_len = horiz.hypot(dy) + overlap_m;
    let pitch = -(dy.atan2(horiz));
    let yaw = dx.atan2(dz);
    let (sin_p, cos_p) = pitch.sin_cos();
    let (sin_y, cos_y) = yaw.sin_cos();
    let hh = thick_m * 0.5;
    let local_z = -hh * sin_p;
    let center = [
        (p0[0] + p1[0]) * 0.5 + sin_y * local_z,
        (p0[1] + p1[1]) * 0.5 - hh * cos_p,
        (p0[2] + p1[2]) * 0.5 + cos_y * local_z,
    ];
    Some(RailColliderBox {
        center,
        size: [width_m, thick_m, seg_len],
        rot_yxz: [pitch, yaw, 0.0],
    })
}

fn oriented_slab_collider_rolled(
    p0: [f32; 3],
    p1: [f32; 3],
    width_m: f32,
    thick_m: f32,
    overlap_m: f32,
    roll_rad: f32,
) -> Option<RailColliderBox> {
    let dx = p1[0] - p0[0];
    let dz = p1[2] - p0[2];
    let horiz = dx.hypot(dz);
    if horiz < 0.05 {
        return None;
    }
    let dy = p1[1] - p0[1];
    let seg_len = horiz.hypot(dy) + overlap_m;
    let pitch = -(dy.atan2(horiz));
    let yaw = dx.atan2(dz);
    let (sin_p, cos_p) = pitch.sin_cos();
    let (sin_r, cos_r) = roll_rad.sin_cos();
    let (sin_y, cos_y) = yaw.sin_cos();
    let hh = thick_m * 0.5;
    // Offset center by local `(0, -hh, 0)` transformed by Godot `EulerOrder::YXZ` (`R = Ry * Rx * Rz`).
    let lx = hh * sin_r;
    let ly = -hh * cos_r;
    let wy = ly * cos_p;
    let wz_p = ly * sin_p;
    let center = [
        (p0[0] + p1[0]) * 0.5 + lx * cos_y + wz_p * sin_y,
        (p0[1] + p1[1]) * 0.5 + wy,
        (p0[2] + p1[2]) * 0.5 - lx * sin_y + wz_p * cos_y,
    ];
    Some(RailColliderBox {
        center,
        size: [width_m, thick_m, seg_len],
        rot_yxz: [pitch, yaw, roll_rad],
    })
}

/// Top elevation of the road/crossing deck supporting a grounded track sample at world `(px, pz)`.
#[inline]
fn crossing_support_top_y_at(s: &TrackSample, px: f32, pz: f32) -> f32 {
    match s.crossing_plane {
        Some(c) => crossing_deck_top_y_clamped(&c, px, pz),
        None => s.crossing_road_y + CROSSING_DECK_PROUD_OF_ROAD_M,
    }
}

/// Canonical grounded track collision surface height matching ballast crown on open land and
/// crossing deck plane seamlessly through grade crossings.
#[inline]
fn track_support_top_y_at(s: &TrackSample, px: f32, pz: f32) -> f32 {
    let crown_y = track_ballast_center_y(s) + BALLAST_CROWN_COLLIDER_OFFSET_M;
    if s.crossing_ballast_blend > 0.0 {
        lerp(
            crown_y,
            crown_y.max(crossing_support_top_y_at(s, px, pz)),
            s.crossing_ballast_blend,
        )
    } else {
        crown_y
    }
}

/// Emit continuous grounded ballast-crown + gentle sloped shoulder slabs (or flush banked
/// crossing deck slab inside grade crossings) so ferrets and roller skates glide snag-free.
fn emit_grounded_track_colliders(out: &mut Vec<RailColliderBox>, s0: &TrackSample, s1: &TrackSample) {
    let dx = s1.x - s0.x;
    let dz = s1.z - s0.z;
    let horiz = dx.hypot(dz);
    if horiz < 0.05 {
        return;
    }
    let rx = -dz / horiz;
    let rz = dx / horiz;
    let p0 = [s0.x, track_support_top_y_at(s0, s0.x, s0.z), s0.z];
    let p1 = [s1.x, track_support_top_y_at(s1, s1.x, s1.z), s1.z];
    let full_crossing = s0.crossing_ballast_blend >= 0.5 && s1.crossing_ballast_blend >= 0.5;
    if full_crossing {
        let hw = CROSSING_HALF_W_M;
        let l0 = track_support_top_y_at(s0, s0.x - rx * hw, s0.z - rz * hw);
        let r0 = track_support_top_y_at(s0, s0.x + rx * hw, s0.z + rz * hw);
        let l1 = track_support_top_y_at(s1, s1.x - rx * hw, s1.z - rz * hw);
        let r1 = track_support_top_y_at(s1, s1.x + rx * hw, s1.z + rz * hw);
        // Local `+X` in Godot YXZ with yaw=atan2(dx,dz) points along `-right` (left side of track).
        let dy_left_minus_right = 0.5 * ((l0 - r0) + (l1 - r1));
        let roll_rad = dy_left_minus_right.atan2(hw * 2.0).clamp(-0.22, 0.22);
        if let Some(col) = oriented_slab_collider_rolled(
            p0,
            p1,
            hw * 2.0,
            GROUND_COLLIDER_THICK_M,
            GROUND_COLLIDER_OVERLAP_M,
            roll_rad,
        ) {
            out.push(col);
        }
        return;
    }

    if let Some(col) = oriented_slab_collider(
        p0,
        p1,
        BALLAST_CROWN_HALF_W_M * 2.0,
        GROUND_COLLIDER_THICK_M,
        GROUND_COLLIDER_OVERLAP_M,
    ) {
        out.push(col);
    }

    // Add gentle left/right sloped shoulder ramps (~15.1 deg) matching BALLAST_CROWN_PROFILE
    // so ferrets never catch vertical edges when mounting the ballast from ground or roads.
    if s0.crossing_ballast_blend < 0.75 || s1.crossing_ballast_blend < 0.75 {
        let shoulder_run_m = BALLAST_SHOULDER_OUTER_W_M - BALLAST_CROWN_HALF_W_M;
        let shoulder_w_m = shoulder_run_m.hypot(BALLAST_SHOULDER_DROP_M);
        let slope_rad = BALLAST_SHOULDER_DROP_M.atan2(shoulder_run_m);
        let mid_off_m = (BALLAST_CROWN_HALF_W_M + BALLAST_SHOULDER_OUTER_W_M) * 0.5;
        let mid_y_drop_m = BALLAST_SHOULDER_DROP_M * 0.5;
        // Left shoulder (`-right` = local `+X`) tilts downward outward (`-slope_rad`);
        // right shoulder (`+right` = local `-X`) tilts downward outward (`+slope_rad`).
        for (side_sign, roll_rad) in [(-1.0_f32, -slope_rad), (1.0_f32, slope_rad)] {
            let sp0 = [
                p0[0] + rx * (side_sign * mid_off_m),
                p0[1] - mid_y_drop_m,
                p0[2] + rz * (side_sign * mid_off_m),
            ];
            let sp1 = [
                p1[0] + rx * (side_sign * mid_off_m),
                p1[1] - mid_y_drop_m,
                p1[2] + rz * (side_sign * mid_off_m),
            ];
            if let Some(col) = oriented_slab_collider_rolled(
                sp0,
                sp1,
                shoulder_w_m,
                GROUND_COLLIDER_THICK_M,
                GROUND_COLLIDER_OVERLAP_M,
                roll_rad,
            ) {
                out.push(col);
            }
        }
    }
}

/// Shared visual + collider box specs `(name, local_offset, size)` for one concrete bay pier.
fn bay_pier_boxes(s: &RailSupportPlacement) -> [(&'static str, f32, [f32; 3]); 4] {
    let h = (s.top_y - 0.35 - s.base_y).max(1.0);
    let collar_top = (SEA_LEVEL + 1.4).min(s.top_y - 0.9);
    let collar_bot = (SEA_LEVEL - 1.6).max(s.base_y);
    let collar_h = (collar_top - collar_bot).max(1.4);
    [
        ("Shaft", h * 0.5, [4.6, h, 2.2]),
        (
            "WaterCollar",
            (collar_bot + collar_h * 0.5) - s.base_y,
            [6.1, collar_h, 3.5],
        ),
        (
            "PlinthCollar",
            (collar_top + 0.45) - s.base_y,
            [5.3, 0.9, 2.8],
        ),
        ("CapBeam", (s.top_y - 0.48) - s.base_y, [6.0, 0.60, 3.0]),
    ]
}

/// Shared visual + collider box specs `(name, local_offset, size)` for one timber ravine trestle bent.
fn ravine_trestle_boxes(s: &RailSupportPlacement) -> [(&'static str, [f32; 3], [f32; 3]); 3] {
    let h = (s.top_y - 0.35 - s.base_y).max(1.0);
    [
        ("LegLeft", [-1.6, h * 0.5, 0.0], [0.45, h, 0.45]),
        ("LegRight", [1.6, h * 0.5, 0.0], [0.45, h, 0.45]),
        ("CapBeam", [0.0, (s.top_y - 0.46) - s.base_y, 0.0], [4.8, 0.42, 0.8]),
    ]
}

fn emit_ballast_and_rails(samples: &[TrackSample], closed: bool, is_bay_bridge: bool) -> RailTrackParts {
    let mut out = RailTrackParts::default();
    let n = samples.len();
    if n < 2 {
        return out;
    }
    let seg_count = if closed { n } else { n - 1 };

    let mut current = RailTrackSection::default();
    let mut section_start_arc = samples[0].arc_m;
    let mut next_tie_arc = 0.0_f32;
    let mut next_pier_arc = PIER_SPACING_M * 0.5;

    for i in 0..seg_count {
        let s0 = &samples[i];
        let s1 = &samples[(i + 1) % n];
        let seg_len = (s1.x - s0.x).hypot(s1.z - s0.z);
        let arc0 = s0.arc_m;
        let arc1 = if closed && i == n - 1 {
            s0.arc_m + seg_len
        } else {
            s1.arc_m
        };

        if !current.ballast.is_empty() && arc1 - section_start_arc > RAIL_SECTION_LEN_M {
            out.sections.push(std::mem::take(&mut current));
            section_start_arc = arc0;
        } else if current.ballast.is_empty() {
            section_start_arc = arc0;
        }

        let r0 = [-s0.tz, s0.tx];
        let r1 = [-s1.tz, s1.tx];
        let v0 = arc0 / UV_M_PER_TILE;
        let v1 = arc1 / UV_M_PER_TILE;

        // Smoothly rounded beveled pebble ballast mound with full downhill skirt anchoring on dry land.
        let drop0 = if s0.over_water || (is_bay_bridge && s0.y - s0.ground_y > PIER_MIN_CLEARANCE_M) {
            0.52
        } else {
            (track_ballast_center_y(s0) - s0.min_skirt_ground_y + BALLAST_SKIRT_EMBED_M)
                .max(BALLAST_SKIRT_DROP_M)
        };
        let drop1 = if s1.over_water || (is_bay_bridge && s1.y - s1.ground_y > PIER_MIN_CLEARANCE_M) {
            0.52
        } else {
            (track_ballast_center_y(s1) - s1.min_skirt_ground_y + BALLAST_SKIRT_EMBED_M)
                .max(BALLAST_SKIRT_DROP_M)
        };
        let (b_prof0, b_nrm0) = build_ballast_profile(s0, r0, drop0);
        let (b_prof1, b_nrm1) = build_ballast_profile(s1, r1, drop1);
        for f in 0..8 {
            push_cw_strip_quad_smooth(
                &mut current.ballast,
                b_prof0[f],
                b_prof0[f + 1],
                b_prof1[f],
                b_prof1[f + 1],
                b_nrm0[f],
                b_nrm0[f + 1],
                b_nrm1[f],
                b_nrm1[f + 1],
                [BALLAST_US[f], v0],
                [BALLAST_US[f + 1], v0],
                [BALLAST_US[f], v1],
                [BALLAST_US[f + 1], v1],
            );
        }

        // Twin extruded steel I-rails (±RAIL_HALF_GAUGE_M), banked flush with tilted crossing decks.
        for side in [-RAIL_HALF_GAUGE_M, RAIL_HALF_GAUGE_M] {
            let floor0 = if side < 0.0 {
                s0.rail_top_floor_l
            } else {
                s0.rail_top_floor_r
            };
            let floor1 = if side < 0.0 {
                s1.rail_top_floor_l
            } else {
                s1.rail_top_floor_r
            };
            let rail_base0 = track_rail_base_y_at(
                s0,
                s0.x + r0[0] * side,
                s0.z + r0[1] * side,
                floor0,
            );
            let rail_base1 = track_rail_base_y_at(
                s1,
                s1.x + r1[0] * side,
                s1.z + r1[1] * side,
                floor1,
            );
            for w in I_RAIL_PROFILE.windows(2) {
                let pa = w[0];
                let pb = w[1];
                let a0 = [
                    s0.x + r0[0] * (side + pa[0]),
                    rail_base0 + pa[1],
                    s0.z + r0[1] * (side + pa[0]),
                ];
                let b0 = [
                    s0.x + r0[0] * (side + pb[0]),
                    rail_base0 + pb[1],
                    s0.z + r0[1] * (side + pb[0]),
                ];
                let a1 = [
                    s1.x + r1[0] * (side + pa[0]),
                    rail_base1 + pa[1],
                    s1.z + r1[1] * (side + pa[0]),
                ];
                let b1 = [
                    s1.x + r1[0] * (side + pb[0]),
                    rail_base1 + pb[1],
                    s1.z + r1[1] * (side + pb[0]),
                ];
                push_cw_strip_quad(&mut current.rails, a0, b0, a1, b1, [0.0, v0], [1.0, v0], [0.0, v1], [1.0, v1]);
            }
        }
        let rail_base0 = track_rail_base_y(s0);
        let rail_base1 = track_rail_base_y(s1);

        // Emit canonical Jolt track collision slabs across ALL tracks: full 5.24 m deck slabs on
        // cross-bay bridge, over-water viaducts, and elevated ravine trestles; smooth crown + beveled
        // shoulder slabs (or flush crossing deck slabs) on grounded land sections.
        let is_elevated_trestle =
            s0.y - s0.ground_y > PIER_MIN_CLEARANCE_M || s1.y - s1.ground_y > PIER_MIN_CLEARANCE_M;
        if is_bay_bridge || s0.over_water || s1.over_water || is_elevated_trestle {
            if let Some(col) = oriented_slab_collider(
                [s0.x, s0.y + DECK_TOP_OFFSET_M, s0.z],
                [s1.x, s1.y + DECK_TOP_OFFSET_M, s1.z],
                DECK_COLLIDER_WIDTH_M,
                DECK_COLLIDER_THICK_M,
                DECK_COLLIDER_OVERLAP_M,
            ) {
                out.colliders.push(col);
            }
        } else {
            emit_grounded_track_colliders(&mut out.colliders, s0, s1);
        }

        if seg_len < 0.05 {
            continue;
        }
        let seg_end_arc = arc0 + seg_len;
        let yaw = (s1.x - s0.x).atan2(s1.z - s0.z);
        let pitch = -((rail_base1 - rail_base0).atan2(seg_len));

        while next_tie_arc <= seg_end_arc {
            let t = ((next_tie_arc - arc0) / seg_len).clamp(0.0, 1.0);
            let cb = lerp(s0.crossing_ballast_blend, s1.crossing_ballast_blend, t);
            if cb < CROSSING_SLEEPER_HIDE_THRESHOLD {
                let rail_base_t = lerp(rail_base0, rail_base1, t);
                let ground_t = lerp(s0.ground_y, s1.ground_y, t);
                // Keep sleepers visible above grass right up to the road edge without clipping rail heads.
                let tie_top_y = rail_base_t
                    .max(ground_t + CROSSING_BALLAST_MIN_ABOVE_GROUND_M + TIE_HEIGHT_M * 0.65)
                    .min(rail_base_t + 0.11);
                current.sleepers.push(SleeperInstance {
                    pos: [
                        lerp(s0.x, s1.x, t),
                        tie_top_y - TIE_HEIGHT_M * 0.5,
                        lerp(s0.z, s1.z, t),
                    ],
                    yaw_rad: yaw,
                    pitch_rad: pitch,
                });
            }
            next_tie_arc += TIE_SPACING_M;
        }

        while next_pier_arc <= seg_end_arc {
            let t = ((next_pier_arc - arc0) / seg_len).clamp(0.0, 1.0);
            let px = lerp(s0.x, s1.x, t);
            let py = lerp(s0.y, s1.y, t);
            let pz = lerp(s0.z, s1.z, t);
            let gy = lerp(s0.ground_y, s1.ground_y, t);
            let base_y = if s0.over_water || s1.over_water {
                SEA_LEVEL - 6.0
            } else {
                gy - 1.2
            };
            let clearance = py - gy;
            if clearance > PIER_MIN_CLEARANCE_M || s0.over_water || s1.over_water {
                let is_pier = is_bay_bridge || s0.over_water || s1.over_water;
                let placement = RailSupportPlacement {
                    pos: [px, base_y, pz],
                    top_y: py,
                    base_y,
                    yaw_rad: yaw,
                    is_bay_pier: is_pier,
                };
                if is_pier {
                    for (_, local_y, size) in bay_pier_boxes(&placement) {
                        out.colliders.push(RailColliderBox {
                            center: [px, base_y + local_y, pz],
                            size,
                            rot_yxz: [0.0, yaw, 0.0],
                        });
                    }
                    out.bay_piers.push(placement);
                } else {
                    for (_, local_off, size) in ravine_trestle_boxes(&placement) {
                        let world_off = rotate_yxz([0.0, yaw, 0.0], local_off);
                        out.colliders.push(RailColliderBox {
                            center: [
                                px + world_off[0],
                                base_y + world_off[1],
                                pz + world_off[2],
                            ],
                            size,
                            rot_yxz: [0.0, yaw, 0.0],
                        });
                    }
                    out.ravine_trestles.push(placement);
                }
            }
            next_pier_arc += PIER_SPACING_M;
        }
    }
    if !current.ballast.is_empty() || !current.rails.is_empty() || !current.sleepers.is_empty() {
        out.sections.push(current);
    }
    out
}

fn segment_intersection_2d(a0: [f32; 2], a1: [f32; 2], b0: [f32; 2], b1: [f32; 2]) -> Option<f32> {
    let r = [a1[0] - a0[0], a1[1] - a0[1]];
    let s = [b1[0] - b0[0], b1[1] - b0[1]];
    let denom = r[0] * s[1] - r[1] * s[0];
    if denom.abs() < 1e-5 {
        return None;
    }
    let qp = [b0[0] - a0[0], b0[1] - a0[1]];
    let t = (qp[0] * s[1] - qp[1] * s[0]) / denom;
    let u = (qp[0] * r[1] - qp[1] * r[0]) / denom;
    if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
        Some(t)
    } else {
        None
    }
}

struct RawCrossing {
    track_idx: usize,
    ix: f32,
    iz: f32,
    dx: f32,
    dz: f32,
    road_lift: f32,
}

fn sample_base_track_y_at(samples: &[TrackSample], x: f32, z: f32) -> Option<f32> {
    samples
        .iter()
        .map(|s| ((s.x - x).hypot(s.z - z), s.y))
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, y)| y)
}

fn collect_grade_crossings(
    map: &IslandMap,
    tracks: &[(&[[f32; 2]], bool)],
) -> (
    [Vec<GradeCrossingPlacement>; 3],
    [Vec<(GradeCrossingPlacement, f32)>; 3],
    HashMap<(i32, i32), Vec<[[f32; 3]; 3]>>,
) {
    let link_base_samples = build_track_samples_with_crossings(
        map,
        &map.rail_cross_bay_link,
        false,
        true,
        &[],
        None,
    );
    let mut placed: Vec<[f32; 2]> = Vec::new();
    let mut raw: Vec<RawCrossing> = Vec::new();
    for (track_idx, &(pts, closed)) in tracks.iter().enumerate() {
        let xz = resample_track_xz(pts, closed, RAIL_MAX_SEG_LEN_M);
        let n = xz.len();
        if n < 2 {
            continue;
        }
        let seg_count = if closed { n } else { n - 1 };
        for i in 0..seg_count {
            let a0 = xz[i];
            let a1 = xz[(i + 1) % n];
            if !map.is_land(a0[0], a0[1]) || !map.is_land(a1[0], a1[1]) {
                continue;
            }
            map.road_corridor.for_each_in_rect(
                a0[0].min(a1[0]),
                a0[1].min(a1[1]),
                a0[0].max(a1[0]),
                a0[1].max(a1[1]),
                |seg| {
                    if seg.kind == RoadCorridorKind::FrontierTrail {
                        return;
                    }
                    if let Some(t) = segment_intersection_2d(a0, a1, seg.a, seg.b) {
                        let ix = lerp(a0[0], a1[0], t);
                        let iz = lerp(a0[1], a1[1], t);
                        if placed
                            .iter()
                            .any(|p| (p[0] - ix).hypot(p[1] - iz) < CROSSING_MIN_SEPARATION_M)
                        {
                            return;
                        }
                        placed.push([ix, iz]);
                        raw.push(RawCrossing {
                            track_idx,
                            ix,
                            iz,
                            dx: a1[0] - a0[0],
                            dz: a1[1] - a0[1],
                            road_lift: corridor_profile(seg.kind).surface_offset_m
                                + CROSSING_ROAD_AXIS_LIFT_MARGIN_M,
                        });
                    }
                },
                |_disc| {},
            );
        }
    }

    let road_parts = build_road_network_parts(map);
    let asphalt_grid = build_crossing_asphalt_grid(&road_parts, &placed);
    let mut placements: [Vec<GradeCrossingPlacement>; 3] = Default::default();
    let mut centers: [Vec<(GradeCrossingPlacement, f32)>; 3] = Default::default();
    for rc in raw {
        let road_y = sample_asphalt_grid_y(&asphalt_grid, rc.ix, rc.iz)
            .unwrap_or_else(|| sample_terrain_mesh_y(map, rc.ix, rc.iz) + rc.road_lift);
        // On `rail_cross_bay_link`, emit grade crossings at ground level and skip genuinely elevated viaduct spans.
        if rc.track_idx == 2 {
            if let Some(link_y) = sample_base_track_y_at(&link_base_samples, rc.ix, rc.iz) {
                if link_y - road_y >= CROSSING_MAX_ELEV_ABOVE_ROAD_M {
                    continue;
                }
            }
        }
        let dlen = rc.dx.hypot(rc.dz).max(1e-4);
        let (fx, fz) = (rc.dx / dlen, rc.dz / dlen);
        // For Godot EulerOrder::YXZ with yaw = atan2(fx, fz), local +X = (cos(yaw), 0, -sin(yaw)) = (fz, 0, -fx).
        let (rx, rz) = (fz, -fx);
        let yaw = rc.dx.atan2(rc.dz);
        let sample_road_or_terr = |sx: f32, sz: f32| {
            sample_asphalt_grid_y(&asphalt_grid, sx, sz)
                .unwrap_or_else(|| sample_terrain_mesh_y(map, sx, sz) + rc.road_lift)
        };
        let y_fwd = sample_road_or_terr(
            rc.ix + fx * CROSSING_SLOPE_SAMPLE_M,
            rc.iz + fz * CROSSING_SLOPE_SAMPLE_M,
        );
        let y_back = sample_road_or_terr(
            rc.ix - fx * CROSSING_SLOPE_SAMPLE_M,
            rc.iz - fz * CROSSING_SLOPE_SAMPLE_M,
        );
        let y_right = sample_road_or_terr(
            rc.ix + rx * CROSSING_SLOPE_SAMPLE_M,
            rc.iz + rz * CROSSING_SLOPE_SAMPLE_M,
        );
        let y_left = sample_road_or_terr(
            rc.ix - rx * CROSSING_SLOPE_SAMPLE_M,
            rc.iz - rz * CROSSING_SLOPE_SAMPLE_M,
        );
        let pitch_rad = -((y_fwd - y_back).atan2(CROSSING_SLOPE_SAMPLE_M * 2.0)).clamp(-0.30, 0.30);
        let roll_rad = ((y_right - y_left).atan2(CROSSING_SLOPE_SAMPLE_M * 2.0)).clamp(-0.22, 0.22);
        // Grounded catalog crossing mesh spans local y=[0.0, 0.16], so subtract full thickness.
        let mut iy = road_y + CROSSING_DECK_PROUD_OF_ROAD_M - CROSSING_DECK_THICK_M;
        let rot = [pitch_rad, yaw, roll_rad];
        // Lift if any point across a 9x9 grid on the crossing deck sits below conformed road asphalt
        // OR rendered terrain mesh (prevents buried edges/mid-span ridges on sloped cobblestone crossings).
        let half_len = CROSSING_DECK_LEN_M * 0.5;
        let mut extra_lift = 0.0_f32;
        for ix in 0..9 {
            let lx = lerp(-CROSSING_HALF_W_M, CROSSING_HALF_W_M, ix as f32 / 8.0);
            for iz in 0..9 {
                let lz = lerp(-half_len, half_len, iz as f32 / 8.0);
                let sample_pt =
                    transform_point_yxz([rc.ix, iy, rc.iz], rot, [lx, CROSSING_DECK_THICK_M, lz]);
                if let Some(ay) = sample_asphalt_grid_y(&asphalt_grid, sample_pt[0], sample_pt[2]) {
                    extra_lift = extra_lift.max((ay + 0.010) - sample_pt[1]);
                }
                let ty = sample_terrain_mesh_y(map, sample_pt[0], sample_pt[2]);
                extra_lift = extra_lift.max((ty + CROSSING_DECK_CLEAR_TERRAIN_M) - sample_pt[1]);
            }
        }
        iy += extra_lift;
        let placement = GradeCrossingPlacement {
            pos: [rc.ix, iy, rc.iz],
            yaw_rad: yaw,
            pitch_rad,
            roll_rad,
        };
        placements[rc.track_idx].push(placement);
        centers[rc.track_idx].push((placement, road_y + extra_lift));
    }
    (placements, centers, asphalt_grid)
}

/// Build structured pure-Rust track parts split into `MainRailLoop`, `MegalopolisRailLoop`, and `CrossBayRailBridge`.
pub fn build_rail_network_parts(map: &IslandMap) -> RailNetworkParts {
    let ([main_xings, mega_xings, link_xings], [main_cr, mega_cr, link_cr], asphalt_grid) =
        collect_grade_crossings(
            map,
            &[
                (map.rail_main.as_slice(), true),
                (map.rail_mega.as_slice(), true),
                (map.rail_cross_bay_link.as_slice(), false),
            ],
        );

    let main_samples = build_track_samples_with_crossings(
        map,
        &map.rail_main,
        true,
        false,
        &main_cr,
        Some(&asphalt_grid),
    );
    let mega_samples = build_track_samples_with_crossings(
        map,
        &map.rail_mega,
        true,
        false,
        &mega_cr,
        Some(&asphalt_grid),
    );
    let mut link_samples = build_track_samples_with_crossings(
        map,
        &map.rail_cross_bay_link,
        false,
        true,
        &link_cr,
        Some(&asphalt_grid),
    );
    // Match `rail_cross_bay_link` start/end elevations exactly to `rail_main` and `rail_mega` joins.
    if let Some(first) = link_samples.first() {
        if let Some(target_y) = sample_base_track_y_at(&main_samples, first.x, first.z) {
            let delta = target_y - first.y;
            let n = link_samples.len().min(6);
            for (i, s) in link_samples.iter_mut().take(n).enumerate() {
                let w = 1.0 - (i as f32 / n as f32);
                s.y += delta * w * w;
            }
        }
    }
    if let Some(last) = link_samples.last() {
        if let Some(target_y) = sample_base_track_y_at(&mega_samples, last.x, last.z) {
            let delta = target_y - last.y;
            let total = link_samples.len();
            let count = total.min(6);
            for (k, s) in link_samples.iter_mut().rev().take(count).enumerate() {
                let w = 1.0 - (k as f32 / count as f32);
                s.y += delta * w * w;
            }
        }
    }

    let mut main_loop = emit_ballast_and_rails(&main_samples, true, false);
    let mut mega_loop = emit_ballast_and_rails(&mega_samples, true, false);
    let mut cross_bay_bridge = emit_ballast_and_rails(&link_samples, false, true);
    main_loop.crossings = main_xings;
    mega_loop.crossings = mega_xings;
    cross_bay_bridge.crossings = link_xings;

    RailNetworkParts {
        main_loop,
        mega_loop,
        cross_bay_bridge,
    }
}

fn append_support_buffer(buf: &mut MeshBuffer, s: &RailSupportPlacement) {
    if s.is_bay_pier {
        for (_, local_y, size) in bay_pier_boxes(s) {
            buf.push_box(
                [s.pos[0], s.base_y + local_y, s.pos[2]],
                size,
                [0.0, s.yaw_rad, 0.0],
            );
        }
    } else {
        for (_, local_off, size) in ravine_trestle_boxes(s) {
            let world_off = rotate_yxz([0.0, s.yaw_rad, 0.0], local_off);
            buf.push_box(
                [
                    s.pos[0] + world_off[0],
                    s.base_y + world_off[1],
                    s.pos[2] + world_off[2],
                ],
                size,
                [0.0, s.yaw_rad, 0.0],
            );
        }
    }
}

/// Build all pure-Rust dual-rail track, tie, grade-crossing, and pier buffers aggregated from sections & placements.
pub fn build_rail_network_buffers(map: &IslandMap) -> RailNetworkBuffers {
    let parts = build_rail_network_parts(map);
    let mut out = RailNetworkBuffers::default();
    for track in [&parts.main_loop, &parts.mega_loop, &parts.cross_bay_bridge] {
        for sec in &track.sections {
            out.ballast.append(&sec.ballast);
            out.rails.append(&sec.rails);
            out.sleepers.extend_from_slice(&sec.sleepers);
        }
        for c in &track.crossings {
            out.crossings.push_box(
                [c.pos[0], c.pos[1] + CROSSING_DECK_HALF_THICK_M, c.pos[2]],
                [CROSSING_HALF_W_M * 2.0, CROSSING_DECK_THICK_M, CROSSING_DECK_LEN_M],
                [c.pitch_rad, c.yaw_rad, c.roll_rad],
            );
        }
        for p in &track.bay_piers {
            append_support_buffer(&mut out.bay_piers, p);
        }
        for t in &track.ravine_trestles {
            append_support_buffer(&mut out.ravine_trestles, t);
        }
    }
    out
}

fn section_aabb_center(sec: &RailTrackSection) -> [f32; 3] {
    if !sec.ballast.is_empty() || !sec.rails.is_empty() {
        return combined_aabb_center(&[&sec.ballast, &sec.rails]);
    }
    let Some(first) = sec.sleepers.first() else {
        return [0.0; 3];
    };
    let mut min = first.pos;
    let mut max = first.pos;
    for s in &sec.sleepers[1..] {
        for k in 0..3 {
            min[k] = min[k].min(s.pos[k]);
            max[k] = max[k].max(s.pos[k]);
        }
    }
    [
        (min[0] + max[0]) * 0.5,
        (min[1] + max[1]) * 0.5,
        (min[2] + max[2]) * 0.5,
    ]
}

fn track_aabb_center(parts: &RailTrackParts) -> [f32; 3] {
    let mut bounds: Option<([f32; 3], [f32; 3])> = None;
    let mut include_pt = |p: [f32; 3]| {
        bounds = Some(match bounds {
            None => (p, p),
            Some((mut min, mut max)) => {
                for k in 0..3 {
                    min[k] = min[k].min(p[k]);
                    max[k] = max[k].max(p[k]);
                }
                (min, max)
            }
        });
    };
    for sec in &parts.sections {
        for buf in [&sec.ballast, &sec.rails] {
            if let Some((bmin, bmax)) = buf.aabb() {
                include_pt(bmin);
                include_pt(bmax);
            }
        }
        for s in &sec.sleepers {
            include_pt(s.pos);
        }
    }
    for c in &parts.crossings {
        include_pt(c.pos);
    }
    for p in parts.bay_piers.iter().chain(parts.ravine_trestles.iter()) {
        include_pt(p.pos);
        include_pt([p.pos[0], p.top_y, p.pos[2]]);
    }
    match bounds {
        Some((min, max)) => [
            (min[0] + max[0]) * 0.5,
            (min[1] + max[1]) * 0.5,
            (min[2] + max[2]) * 0.5,
        ],
        None => [0.0; 3],
    }
}

fn spawn_rail_mesh(
    parent: &mut Gd<Node3D>,
    name: &str,
    mut buf: MeshBuffer,
    mat: &Gd<Material>,
    cast_shadow: bool,
    vis_range_end_m: f32,
    parent_origin: [f32; 3],
) {
    if buf.is_empty() {
        return;
    }
    let center = buf.recenter_to_origin();
    let mesh = buf.to_array_mesh();
    let mut mi = MeshInstance3D::new_alloc();
    mi.set_name(name);
    mi.set_position(Vector3::new(
        center[0] - parent_origin[0],
        center[1] - parent_origin[1],
        center[2] - parent_origin[2],
    ));
    mi.set_mesh(&mesh);
    mi.set_material_override(mat);
    if !cast_shadow {
        mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    }
    if vis_range_end_m > 0.0 {
        mi.set_visibility_range_end(vis_range_end_m);
    }
    parent.add_child(&mi);
}

fn spawn_sleepers_multimesh(
    parent: &mut Gd<Node3D>,
    sleepers: &[SleeperInstance],
    mesh: &Gd<Mesh>,
    mat: &Gd<Material>,
    parent_origin: [f32; 3],
) {
    if sleepers.is_empty() {
        return;
    }
    let mut buffer = Vec::<f32>::with_capacity(sleepers.len() * 12);
    let mut min_pt = Vector3::new(f32::INFINITY, f32::INFINITY, f32::INFINITY);
    let mut max_pt = Vector3::new(f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
    let scale = Vector3::new(TIE_WIDTH_M, TIE_HEIGHT_M, TIE_DEPTH_M);
    let pad_xz = TIE_WIDTH_M.hypot(TIE_DEPTH_M) * 0.5 + 0.1;
    let pad_y = TIE_HEIGHT_M * 0.5 + 0.1;
    for s in sleepers {
        // Local-axis scaling (R * S) avoids shearing rotated non-uniform sleepers.
        let basis = Basis::from_euler(EulerOrder::YXZ, Vector3::new(s.pitch_rad, s.yaw_rad, 0.0))
            * Basis::from_scale(scale);
        let origin = Vector3::new(
            s.pos[0] - parent_origin[0],
            s.pos[1] - parent_origin[1],
            s.pos[2] - parent_origin[2],
        );
        // Pack 3x4 row-major affine matrix into MultiMesh.buffer so --headless dummy
        // RenderingServer persists transforms into the baked .res asset.
        let r0 = basis.rows[0];
        let r1 = basis.rows[1];
        let r2 = basis.rows[2];
        buffer.extend_from_slice(&[
            r0.x, r0.y, r0.z, origin.x,
            r1.x, r1.y, r1.z, origin.y,
            r2.x, r2.y, r2.z, origin.z,
        ]);
        min_pt.x = min_pt.x.min(origin.x - pad_xz);
        max_pt.x = max_pt.x.max(origin.x + pad_xz);
        min_pt.y = min_pt.y.min(origin.y - pad_y);
        max_pt.y = max_pt.y.max(origin.y + pad_y);
        min_pt.z = min_pt.z.min(origin.z - pad_xz);
        max_pt.z = max_pt.z.max(origin.z + pad_xz);
    }
    let mut mm = MultiMesh::new_gd();
    mm.set_transform_format(TransformFormat::TRANSFORM_3D);
    mm.set_use_custom_data(false);
    mm.set_mesh(mesh);
    mm.set_instance_count(sleepers.len() as i32);
    mm.set_buffer(&PackedFloat32Array::from(buffer.as_slice()));
    if min_pt.x.is_finite() && max_pt.x.is_finite() {
        mm.set_custom_aabb(Aabb::new(min_pt, max_pt - min_pt));
    }
    let mut mmi = MultiMeshInstance3D::new_alloc();
    mmi.set_name("Sleepers");
    mmi.set_multimesh(&mm);
    mmi.set_material_override(mat);
    mmi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    mmi.set_visibility_range_end(SLEEPERS_VIS_RANGE_END_M);
    parent.add_child(&mmi);
}

fn instantiate_crossing_local(
    scene: &Gd<PackedScene>,
    name: &str,
    pos: Vector3,
    yaw_rad: f32,
    pitch_rad: f32,
    roll_rad: f32,
) -> Result<Gd<Node3D>, String> {
    let raw = scene
        .instantiate()
        .ok_or_else(|| format!("Failed to instantiate rail grade crossing '{name}'"))?;
    let mut node = raw.try_cast::<Node3D>().map_err(|raw_node| {
        raw_node.free();
        format!("Rail grade crossing root for '{name}' is not a Node3D")
    })?;
    if node.get_scene_file_path().is_empty() {
        node.free();
        return Err(format!(
            "Grade crossing prefab for '{name}' has empty scene_file_path"
        ));
    }
    node.set_name(name);
    node.set_position(pos);
    node.set_rotation(Vector3::new(pitch_rad, yaw_rad, roll_rad));
    Ok(node)
}

fn spawn_box_part(
    parent: &mut Gd<Node3D>,
    name: &str,
    size: Vector3,
    pos: Vector3,
    mat: &Gd<Material>,
    cast_shadow: bool,
    vis_range_end_m: f32,
) {
    let mut mesh = BoxMesh::new_gd();
    mesh.set_size(size);
    let mut mi = MeshInstance3D::new_alloc();
    mi.set_name(name);
    mi.set_mesh(&mesh);
    mi.set_position(pos);
    mi.set_material_override(mat);
    if !cast_shadow {
        mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    }
    mi.set_visibility_range_end(vis_range_end_m);
    parent.add_child(&mi);
}

fn spawn_support_group(
    parent: &mut Gd<Node3D>,
    group_name: &str,
    item_prefix: &str,
    supports: &[RailSupportPlacement],
    mat: &Gd<Material>,
    parent_origin: [f32; 3],
    bay_pier_vis_range_end_m: f32,
) {
    if supports.is_empty() {
        return;
    }
    let mut group = Node3D::new_alloc();
    group.set_name(group_name);
    for (i, s) in supports.iter().enumerate() {
        let mut node = Node3D::new_alloc();
        node.set_name(&format!("{item_prefix}_{:02}", i + 1));
        node.set_position(Vector3::new(
            s.pos[0] - parent_origin[0],
            s.base_y - parent_origin[1],
            s.pos[2] - parent_origin[2],
        ));
        node.set_rotation(Vector3::new(0.0, s.yaw_rad, 0.0));
        if s.is_bay_pier {
            for (part_name, local_y, size) in bay_pier_boxes(s) {
                spawn_box_part(
                    &mut node,
                    part_name,
                    Vector3::new(size[0], size[1], size[2]),
                    Vector3::new(0.0, local_y, 0.0),
                    mat,
                    true,
                    bay_pier_vis_range_end_m,
                );
            }
        } else {
            for (part_name, local_off, size) in ravine_trestle_boxes(s) {
                spawn_box_part(
                    &mut node,
                    part_name,
                    Vector3::new(size[0], size[1], size[2]),
                    Vector3::new(local_off[0], local_off[1], local_off[2]),
                    mat,
                    false,
                    RAVINE_TRESTLE_VIS_RANGE_END_M,
                );
            }
        }
        group.add_child(&node);
    }
    parent.add_child(&group);
}

fn build_track_object(
    name: &str,
    slug: &str,
    parts: RailTrackParts,
    mats: &MaterialPalette,
    tie_mesh: &Gd<Mesh>,
    crossing_scene: &Gd<PackedScene>,
    is_bay_bridge: bool,
) -> Result<BakedNetworkObject, String> {
    let origin = track_aabb_center(&parts);
    let mut node = Node3D::new_alloc();
    node.set_name(name);
    node.set_position(Vector3::new(origin[0], origin[1], origin[2]));

    let ballast_vis_m = if is_bay_bridge {
        BAY_BRIDGE_BALLAST_VIS_RANGE_END_M
    } else {
        BALLAST_VIS_RANGE_END_M
    };
    let rails_vis_m = if is_bay_bridge {
        BAY_BRIDGE_RAILS_VIS_RANGE_END_M
    } else {
        RAILS_VIS_RANGE_END_M
    };
    let pier_vis_m = if is_bay_bridge {
        BAY_BRIDGE_PIER_VIS_RANGE_END_M
    } else {
        BAY_PIER_VIS_RANGE_END_M
    };

    let ballast_m: Gd<Material> = mats.rail_ballast.clone().upcast();
    let tie_m: Gd<Material> = mats.rail_tie.clone().upcast();
    let steel_m: Gd<Material> = mats.steel.clone().upcast();
    let stone_m: Gd<Material> = mats.stone.clone().upcast();
    let wood_dark_m: Gd<Material> = mats.wood_dark.clone().upcast();

    for (i, sec) in parts.sections.into_iter().enumerate() {
        let sec_center = section_aabb_center(&sec);
        let mut sec_node = Node3D::new_alloc();
        sec_node.set_name(&format!("TrackSection_{:02}", i + 1));
        sec_node.set_position(Vector3::new(
            sec_center[0] - origin[0],
            sec_center[1] - origin[1],
            sec_center[2] - origin[2],
        ));
        spawn_rail_mesh(
            &mut sec_node,
            "Ballast",
            sec.ballast,
            &ballast_m,
            false,
            ballast_vis_m,
            sec_center,
        );
        spawn_rail_mesh(
            &mut sec_node,
            "SteelRails",
            sec.rails,
            &steel_m,
            false,
            rails_vis_m,
            sec_center,
        );
        spawn_sleepers_multimesh(&mut sec_node, &sec.sleepers, tie_mesh, &tie_m, sec_center);
        node.add_child(&sec_node);
    }

    if !parts.crossings.is_empty() {
        let mut crossings_root = Node3D::new_alloc();
        crossings_root.set_name("GradeCrossings");
        for (i, c) in parts.crossings.iter().enumerate() {
            let pos = Vector3::new(
                c.pos[0] - origin[0],
                c.pos[1] - origin[1],
                c.pos[2] - origin[2],
            );
            match instantiate_crossing_local(
                crossing_scene,
                &format!("GradeCrossing_{:02}", i + 1),
                pos,
                c.yaw_rad,
                c.pitch_rad,
                c.roll_rad,
            ) {
                Ok(crossing) => crossings_root.add_child(&crossing),
                Err(err) => {
                    crossings_root.free();
                    node.free();
                    return Err(err);
                }
            }
        }
        node.add_child(&crossings_root);
    }

    spawn_support_group(
        &mut node,
        "RavineTrestles",
        "RailTrestle",
        &parts.ravine_trestles,
        &wood_dark_m,
        origin,
        pier_vis_m,
    );
    spawn_support_group(
        &mut node,
        "BayPiers",
        "RailPier",
        &parts.bay_piers,
        &stone_m,
        origin,
        pier_vis_m,
    );

    if !parts.colliders.is_empty() {
        let mut body = StaticBody3D::new_alloc();
        body.set_name(if is_bay_bridge {
            "BridgeCollision"
        } else {
            "TrackCollision"
        });
        body.set_collision_layer(COLLISION_LAYER_WORLD);
        for (i, col) in parts.colliders.iter().enumerate() {
            let mut shape = BoxShape3D::new_gd();
            shape.set_size(Vector3::new(col.size[0], col.size[1], col.size[2]));
            let mut cs = CollisionShape3D::new_alloc();
            cs.set_name(&format!("Col_{:02}", i + 1));
            cs.set_shape(&shape);
            cs.set_position(Vector3::new(
                col.center[0] - origin[0],
                col.center[1] - origin[1],
                col.center[2] - origin[2],
            ));
            cs.set_rotation(Vector3::new(col.rot_yxz[0], col.rot_yxz[1], col.rot_yxz[2]));
            body.add_child(&cs);
        }
        node.add_child(&body);
    }

    Ok(BakedNetworkObject {
        node_name: name.to_string(),
        slug: slug.to_string(),
        root: node,
    })
}

/// Build standalone `main_rail_loop` and `megalopolis_rail_loop` objects for `IslandWorld/Rails/`.
pub fn build_rail_loop_objects(
    map: &IslandMap,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
    crossing_scene: &Gd<PackedScene>,
) -> Result<Vec<BakedNetworkObject>, String> {
    let parts = build_rail_network_parts(map);
    let tie_mesh: Gd<Mesh> = mesh_cache.box_unit.clone().upcast();
    let mut out = Vec::with_capacity(2);
    for (name, slug, track) in [
        ("MainRailLoop", "main_rail_loop", parts.main_loop),
        ("MegalopolisRailLoop", "megalopolis_rail_loop", parts.mega_loop),
    ] {
        match build_track_object(name, slug, track, mats, &tie_mesh, crossing_scene, false) {
            Ok(obj) => out.push(obj),
            Err(err) => {
                for prev in out {
                    prev.root.free();
                }
                return Err(err);
            }
        }
    }
    Ok(out)
}

/// Build the standalone `cross_bay_rail_bridge` object for `IslandWorld/Bridges/`.
pub fn build_cross_bay_rail_bridge_object(
    map: &IslandMap,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
    crossing_scene: &Gd<PackedScene>,
) -> Result<BakedNetworkObject, String> {
    let parts = build_rail_network_parts(map);
    let tie_mesh: Gd<Mesh> = mesh_cache.box_unit.clone().upcast();
    build_track_object(
        "CrossBayRailBridge",
        "cross_bay_rail_bridge",
        parts.cross_bay_bridge,
        mats,
        &tie_mesh,
        crossing_scene,
        true,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_cw_and_finite(buf: &MeshBuffer, label: &str) {
        assert_eq!(buf.indices.len() % 3, 0, "{label}: bad index count");
        for (i, p) in buf.positions.iter().enumerate() {
            assert!(
                p[0].is_finite() && p[1].is_finite() && p[2].is_finite(),
                "{label}: non-finite vertex {i}: {p:?}"
            );
        }
        for tri in buf.indices.chunks_exact(3) {
            let p0 = buf.positions[tri[0] as usize];
            let p1 = buf.positions[tri[1] as usize];
            let p2 = buf.positions[tri[2] as usize];
            let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
            let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
            let face = cross3(e1, e2);
            let n0 = buf.normals[tri[0] as usize];
            let n1 = buf.normals[tri[1] as usize];
            let n2 = buf.normals[tri[2] as usize];
            let avg_n = normalize3([n0[0] + n1[0] + n2[0], n0[1] + n1[1] + n2[1], n0[2] + n1[2] + n2[2]]);
            let d = face[0] * avg_n[0] + face[1] * avg_n[1] + face[2] * avg_n[2];
            assert!(d < -1e-6, "{label}: triangle {tri:?} is not Godot CW (dot={d})");
        }
    }

    #[test]
    fn rail_network_emits_cw_ballast_dual_irails_sleepers_crossings_and_bay_piers() {
        let map = IslandMap::new();
        let bufs = build_rail_network_buffers(&map);
        assert!(!bufs.ballast.is_empty());
        assert!(!bufs.rails.is_empty());
        assert!(!bufs.bay_piers.is_empty(), "cross-bay north rail bridge must emit piers");
        assert!(!bufs.crossings.is_empty(), "rail loops must generate grade crossings");
        assert!(
            bufs.sleepers.len() > 1500 && bufs.sleepers.len() < 4500,
            "unexpected sleeper count={}",
            bufs.sleepers.len()
        );
        for s in &bufs.sleepers {
            assert!(s.pos[0].is_finite() && s.pos[1].is_finite() && s.pos[2].is_finite());
            assert!(s.yaw_rad.is_finite() && s.pitch_rad.is_finite());
        }
        assert_cw_and_finite(&bufs.ballast, "ballast");
        assert_cw_and_finite(&bufs.rails, "rails");
        assert_cw_and_finite(&bufs.crossings, "crossings");
        assert_cw_and_finite(&bufs.bay_piers, "bay_piers");
        assert_cw_and_finite(&bufs.ravine_trestles, "ravine_trestles");
    }

    #[test]
    fn rail_parts_split_three_distinct_tracks() {
        let map = IslandMap::new();
        let parts = build_rail_network_parts(&map);
        let merged = build_rail_network_buffers(&map);
        for (label, track) in [
            ("main_loop", &parts.main_loop),
            ("mega_loop", &parts.mega_loop),
            ("cross_bay_bridge", &parts.cross_bay_bridge),
        ] {
            assert!(!track.sections.is_empty(), "{label} sections missing");
            assert!(
                track.sections.iter().any(|s| !s.ballast.is_empty()),
                "{label} ballast missing"
            );
            assert!(
                track.sections.iter().any(|s| !s.rails.is_empty()),
                "{label} rails missing"
            );
            assert!(
                track.sections.iter().any(|s| !s.sleepers.is_empty()),
                "{label} sleepers missing"
            );
        }
        assert!(!parts.cross_bay_bridge.bay_piers.is_empty());
        let sleeper_sum: usize = [&parts.main_loop, &parts.mega_loop, &parts.cross_bay_bridge]
            .into_iter()
            .flat_map(|t| t.sections.iter())
            .map(|s| s.sleepers.len())
            .sum();
        assert_eq!(sleeper_sum, merged.sleepers.len());
    }

    #[test]
    fn rail_sections_have_bounded_xz_extent_and_distinct_placements() {
        const MAX_SECTION_XZ_M: f32 = 160.0;
        let map = IslandMap::new();
        let parts = build_rail_network_parts(&map);
        let mut total_crossings = 0_usize;
        let mut total_bay_piers = 0_usize;
        for (label, track) in [
            ("main_loop", &parts.main_loop),
            ("mega_loop", &parts.mega_loop),
            ("cross_bay_bridge", &parts.cross_bay_bridge),
        ] {
            for (i, sec) in track.sections.iter().enumerate() {
                for (sub, buf) in [("ballast", &sec.ballast), ("rails", &sec.rails)] {
                    if let Some((min, max)) = buf.aabb() {
                        let w = max[0] - min[0];
                        let d = max[2] - min[2];
                        assert!(
                            w <= MAX_SECTION_XZ_M && d <= MAX_SECTION_XZ_M,
                            "{label}[{i}].{sub}: XZ extent ({w:.1} x {d:.1} m) exceeds {MAX_SECTION_XZ_M:.1} m"
                        );
                    }
                }
            }
            for (i, a) in track.crossings.iter().enumerate() {
                for b in &track.crossings[i + 1..] {
                    let dist = (a.pos[0] - b.pos[0]).hypot(a.pos[2] - b.pos[2]);
                    assert!(dist >= CROSSING_MIN_SEPARATION_M - 0.1, "{label}: duplicate crossing");
                }
            }
            for p in &track.bay_piers {
                assert!(p.is_bay_pier && p.top_y > p.base_y);
            }
            for t in &track.ravine_trestles {
                assert!(!t.is_bay_pier && t.top_y > t.base_y);
            }
            total_crossings += track.crossings.len();
            total_bay_piers += track.bay_piers.len();
        }
        assert!(total_crossings > 0, "expected distinct grade crossing placements");
        assert!(total_bay_piers > 0, "expected distinct bay pier placements");
    }

    #[test]
    fn rail_bridge_and_over_water_viaducts_have_valid_positive_colliders() {
        let map = IslandMap::new();
        let parts = build_rail_network_parts(&map);
        let link = build_track_samples(&map, &map.rail_cross_bay_link, false, true);
        let bridge_cols = &parts.cross_bay_bridge.colliders;
        assert!(
            bridge_cols.len() >= link.len().saturating_sub(1),
            "expected deck colliders across entire cross_bay_rail_bridge (got {} for {} samples)",
            bridge_cols.len(),
            link.len()
        );
        for (label, track) in [
            ("main_loop", &parts.main_loop),
            ("mega_loop", &parts.mega_loop),
            ("cross_bay_bridge", &parts.cross_bay_bridge),
        ] {
            for col in &track.colliders {
                assert!(
                    col.center.iter().all(|v| v.is_finite())
                        && col.size.iter().all(|v| v.is_finite() && *v > 0.0)
                        && col.rot_yxz.iter().all(|v| v.is_finite()),
                    "{label}: invalid collider {col:?}"
                );
            }
        }
        // Verify start, midpoint, and end of cross_bay_rail_bridge rest on solid deck colliders.
        let deck_cols: Vec<&RailColliderBox> = bridge_cols
            .iter()
            .filter(|c| (c.size[0] - DECK_COLLIDER_WIDTH_M).abs() < 0.01)
            .collect();
        assert_eq!(deck_cols.len(), link.len().saturating_sub(1));
        for idx in [0, link.len() / 2, link.len() - 1] {
            let s = &link[idx];
            let covered = deck_cols.iter().any(|c| {
                let dx = s.x - c.center[0];
                let dz = s.z - c.center[2];
                let (sy, cy) = c.rot_yxz[1].sin_cos();
                let lat = (dx * cy - dz * sy).abs();
                let along = (dx * sy + dz * cy).abs();
                let top_y = c.center[1] + c.size[1] * 0.5;
                lat <= c.size[0] * 0.5 + 0.05
                    && along <= c.size[2] * 0.5 + 0.25
                    && (top_y - (s.y + DECK_TOP_OFFSET_M)).abs() < 0.85
            });
            assert!(
                covered,
                "cross_bay_rail_bridge sample {idx} ({:.1},{:.1},{:.2}) uncovered by deck colliders",
                s.x, s.z, s.y
            );
        }
        // Verify every over-water sample in rail_main and rail_mega also receives deck collider coverage.
        for (label, pts, track) in [
            ("main_loop", &map.rail_main, &parts.main_loop),
            ("mega_loop", &map.rail_mega, &parts.mega_loop),
        ] {
            let samples = build_track_samples(&map, pts, true, false);
            for s in samples.iter().filter(|s| s.over_water) {
                let covered = track.colliders.iter().any(|c| {
                    let dx = s.x - c.center[0];
                    let dz = s.z - c.center[2];
                    let (sy, cy) = c.rot_yxz[1].sin_cos();
                    let lat = (dx * cy - dz * sy).abs();
                    let along = (dx * sy + dz * cy).abs();
                    lat <= c.size[0] * 0.5 + 0.05 && along <= c.size[2] * 0.5 + 0.25
                });
                assert!(
                    covered,
                    "{label}: over-water sample ({:.1},{:.1}) uncovered by rail colliders",
                    s.x, s.z
                );
            }
        }
    }

    #[test]
    fn grade_crossings_clear_asphalt_and_sit_below_steel_rail_heads() {
        let map = IslandMap::new();
        let parts = build_rail_network_parts(&map);
        let road_parts = build_road_network_parts(&map);
        let crossing_xzs: Vec<[f32; 2]> = [&parts.main_loop, &parts.mega_loop, &parts.cross_bay_bridge]
            .into_iter()
            .flat_map(|t| t.crossings.iter().map(|c| [c.pos[0], c.pos[2]]))
            .collect();
        let asphalt_grid = build_crossing_asphalt_grid(&road_parts, &crossing_xzs);
        let mut checked = 0_usize;
        let mut max_rail_plane_gap = f32::NEG_INFINITY;
        let mut min_rail_plane_gap = f32::INFINITY;
        for track in [&parts.main_loop, &parts.mega_loop, &parts.cross_bay_bridge] {
            for c in &track.crossings {
                let (clr, kind) = map.road_corridor.query_asphalt_clearance(c.pos[0], c.pos[2], 1.0);
                if clr > 0.5 || kind == RoadCorridorKind::FrontierTrail {
                    continue;
                }
                let road_y = sample_asphalt_grid_y(&asphalt_grid, c.pos[0], c.pos[2]).unwrap_or_else(|| {
                    sample_terrain_mesh_y(&map, c.pos[0], c.pos[2])
                        + corridor_profile(kind).surface_offset_m
                });
                let crossing_top = c.pos[1] + CROSSING_DECK_THICK_M;
                assert!(
                    crossing_top - road_y >= 0.005,
                    "crossing at ({:.1},{:.1}) buried under road (top={crossing_top:.3}, road={road_y:.3})",
                    c.pos[0], c.pos[2]
                );
                // Verify all 4 tilted crossing deck corners sit proud of asphalt on exact Godot YXZ basis.
                let rot = [c.pitch_rad, c.yaw_rad, c.roll_rad];
                let half_len = CROSSING_DECK_LEN_M * 0.5;
                for lx in [-CROSSING_HALF_W_M, CROSSING_HALF_W_M] {
                    for lz in [-half_len, half_len] {
                        let corner =
                            transform_point_yxz(c.pos, rot, [lx, CROSSING_DECK_THICK_M, lz]);
                        if let Some(ay) = sample_asphalt_grid_y(&asphalt_grid, corner[0], corner[2]) {
                            assert!(
                                corner[1] >= ay + 0.004,
                                "crossing ({:.1},{:.1}) corner ({:.1},{:.1}) y={:.3} dips below asphalt {ay:.3}",
                                c.pos[0], c.pos[2], corner[0], corner[2], corner[1]
                            );
                        }
                    }
                }
                // Verify both rails above the crossing deck plane directly underneath stay in [0.020, 0.080] m.
                let mut rail_plane_top_gap = f32::NEG_INFINITY;
                for p in track
                    .sections
                    .iter()
                    .flat_map(|s| s.rails.positions.iter())
                    .filter(|p| (p[0] - c.pos[0]).hypot(p[2] - c.pos[2]) <= 2.5)
                {
                    let gap = p[1] - crossing_deck_top_y_at(c, p[0], p[2]);
                    rail_plane_top_gap = rail_plane_top_gap.max(gap);
                }
                if rail_plane_top_gap.is_finite() {
                    min_rail_plane_gap = min_rail_plane_gap.min(rail_plane_top_gap);
                    max_rail_plane_gap = max_rail_plane_gap.max(rail_plane_top_gap);
                    assert!(
                        (0.020..=0.080).contains(&rail_plane_top_gap),
                        "crossing ({:.1},{:.1}) rail-to-deck-plane gap={rail_plane_top_gap:.3}m outside [0.020, 0.080]",
                        c.pos[0], c.pos[2]
                    );
                }
                checked += 1;
            }
        }
        println!("XING_SUMMARY checked={checked} min_rail_gap={min_rail_plane_gap:.3}m max_rail_gap={max_rail_plane_gap:.3}m");
        assert!(checked > 0, "expected grade crossings verified against road and rail heads");
    }

    #[test]
    fn open_land_ballast_clears_cross_slope_terrain_and_anchors_skirts() {
        let map = IslandMap::new();
        for (label, pts) in [("main_loop", &map.rail_main), ("mega_loop", &map.rail_mega)] {
            let samples = build_track_samples(&map, pts, true, false);
            for s in &samples {
                if s.over_water || s.crossing_ballast_blend > 0.0 || s.crossing_rail_blend > 0.0 {
                    continue;
                }
                let center_y = track_ballast_center_y(s);
                let crown_edge_y = center_y + BALLAST_CROWN_PROFILE[2][1];
                assert!(
                    crown_edge_y >= s.smooth_sleeper_floor_y,
                    "{label} ({:.1},{:.1}): terrain {:.3} pokes through ballast sleeper band {:.3}",
                    s.x, s.z, s.smooth_sleeper_floor_y, crown_edge_y
                );
                let drop = if s.y - s.ground_y > PIER_MIN_CLEARANCE_M {
                    0.52
                } else {
                    (center_y - s.min_skirt_ground_y + BALLAST_SKIRT_EMBED_M).max(BALLAST_SKIRT_DROP_M)
                };
                if s.y - s.ground_y <= PIER_MIN_CLEARANCE_M {
                    assert!(
                        center_y - drop < s.min_skirt_ground_y,
                        "{label} ({:.1},{:.1}): ballast skirt {:.3} floats above downhill terrain {:.3}",
                        s.x, s.z, center_y - drop, s.min_skirt_ground_y
                    );
                }
            }
        }
    }

    #[test]
    fn cross_bay_rail_bridge_clears_highway_bridges_vertically_when_overlapping_xz() {
        const MIN_VERT_CLEARANCE_M: f32 = 4.0;
        let map = IslandMap::new();
        let link = build_track_samples(&map, &map.rail_cross_bay_link, false, true);
        for b in &map.bridges {
            let dx = b.end[0] - b.start[0];
            let dz = b.end[1] - b.start[1];
            let span_len = dx.hypot(dz).max(1.0);
            let ux = dx / span_len;
            let uz = dz / span_len;
            for s in &link {
                let rx = s.x - b.start[0];
                let rz = s.z - b.start[1];
                let along = rx * ux + rz * uz;
                if along < 0.0 || along > span_len {
                    continue;
                }
                let lat = (rx * (-uz) + rz * ux).abs();
                if lat < b.half_width + RAIL_BALLAST_HALF_W_M {
                    let t = along / span_len;
                    let bridge_top_y = IslandMap::bridge_deck_y(b, t) + 0.45;
                    let bridge_bot_y = bridge_top_y - 0.9;
                    let vert_gap = (bridge_bot_y - (s.y + 0.44)).max(s.y - bridge_top_y);
                    assert!(
                        vert_gap >= MIN_VERT_CLEARANCE_M,
                        "cross_bay_rail_bridge ({:.1},{:.1}, y={:.2}) clips {} (y={bridge_bot_y:.2}..{bridge_top_y:.2}, gap={vert_gap:.2}m)",
                        s.x,
                        s.z,
                        s.y,
                        b.name
                    );
                }
            }
        }
    }

    #[test]
    fn dry_land_rail_and_ballast_profiles_stay_smooth_without_stair_steps() {
        let map = IslandMap::new();
        let ([_, _, _], [main_cr, mega_cr, _], _) = collect_grade_crossings(
            &map,
            &[
                (map.rail_main.as_slice(), true),
                (map.rail_mega.as_slice(), true),
                (map.rail_cross_bay_link.as_slice(), false),
            ],
        );
        for (label, pts, cr) in [
            ("main_loop", &map.rail_main, &main_cr),
            ("mega_loop", &map.rail_mega, &mega_cr),
        ] {
            let samples = build_track_samples_with_crossings(&map, pts, true, false, cr, None);
            let n = samples.len();
            let mut max_ballast_d2 = 0.0_f32;
            let mut max_rail_d2 = 0.0_f32;
            let mut checked = 0_usize;
            let mut worst_b = (0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32);
            let mut worst_r = (0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32);
            let mut d2s = Vec::with_capacity(n);
            for i in 0..n {
                let il = (i + n - 1) % n;
                let ir = (i + 1) % n;
                let s0 = &samples[il];
                let s1 = &samples[i];
                let s2 = &samples[ir];
                if s0.over_water
                    || s1.over_water
                    || s2.over_water
                    || s0.crossing_ballast_blend > 0.0
                    || s1.crossing_ballast_blend > 0.0
                    || s2.crossing_ballast_blend > 0.0
                    || s0.crossing_rail_blend >= 0.99
                    || s1.crossing_rail_blend >= 0.99
                    || s2.crossing_rail_blend >= 0.99
                {
                    continue;
                }
                let b_d2 = (track_ballast_center_y(s2) - 2.0 * track_ballast_center_y(s1)
                    + track_ballast_center_y(s0))
                .abs();
                let r0 = track_rail_base_y(s0);
                let r1 = track_rail_base_y(s1);
                let r2 = track_rail_base_y(s2);
                let r_d2 = (r2 - 2.0 * r1 + r0).abs();
                d2s.push(b_d2);
                if b_d2 > worst_b.0 {
                    worst_b = (
                        b_d2,
                        s1.x,
                        s1.z,
                        s0.y,
                        s1.y,
                        s2.y,
                        s0.crossing_rail_blend,
                        s1.crossing_rail_blend,
                        s2.crossing_rail_blend,
                    );
                }
                if r_d2 > worst_r.0 {
                    worst_r = (
                        r_d2,
                        s1.x,
                        s1.z,
                        r0,
                        r1,
                        r2,
                        s0.crossing_rail_blend,
                        s1.crossing_rail_blend,
                        s2.crossing_rail_blend,
                        s1.y,
                        s1.ground_y,
                    );
                }
                max_ballast_d2 = max_ballast_d2.max(b_d2);
                max_rail_d2 = max_rail_d2.max(r_d2);
                checked += 1;
            }
            d2s.sort_by(f32::total_cmp);
            let p50 = d2s.get(d2s.len() / 2).copied().unwrap_or(0.0);
            let p95 = d2s.get((d2s.len() * 95) / 100).copied().unwrap_or(0.0);
            let p99 = d2s.get((d2s.len() * 99) / 100).copied().unwrap_or(0.0);
            println!(
                "RAIL_SMOOTH_METRICS {label}: checked={checked} p50={p50:.4}m p95={p95:.4}m p99={p99:.4}m max_b_d2={max_ballast_d2:.4}m max_r_d2={max_rail_d2:.4}m worst=({:.1},{:.1}) y=({:.2},{:.2},{:.2}) rb=({:.2},{:.2},{:.2})",
                worst_b.1, worst_b.2, worst_b.3, worst_b.4, worst_b.5, worst_b.6, worst_b.7, worst_b.8
            );
            assert!(checked > 50, "{label}: too few dry-land samples checked");
            assert!(
                p50 <= 0.02 && p95 <= 0.16 && p99 <= 0.60,
                "{label}: excessive stair-step ripple (p50={p50:.4}m, p95={p95:.4}m, p99={p99:.4}m, max_b_d2={max_ballast_d2:.4}m)"
            );
            assert!(
                max_ballast_d2 <= max_rail_d2 + 0.01,
                "{label}: ballast floor re-injected sawtooth steps (ballast_d2={max_ballast_d2:.4}m > rail_d2={max_rail_d2:.4}m)"
            );
            assert!(
                max_rail_d2 <= max_ballast_d2 + 0.30,
                "{label}: rail floor clamp injected spike (rail_d2={max_rail_d2:.4}m vs ballast_d2={max_ballast_d2:.4}m) worst_r=({:.1},{:.1}) r=({:.2},{:.2},{:.2}) rb=({:.2},{:.2},{:.2}) y={:.2} g={:.2}",
                worst_r.1, worst_r.2, worst_r.3, worst_r.4, worst_r.5, worst_r.6, worst_r.7, worst_r.8, worst_r.9, worst_r.10
            );
        }
    }

    #[test]
    fn oriented_and_rolled_track_colliders_match_exact_yxz_top_corners() {
        let p0 = [10.0, 5.0, 20.0];
        let p1 = [13.0, 5.6, 24.0];
        let width_m = 4.6_f32;
        let thick_m = 0.80_f32;
        let slab = oriented_slab_collider(p0, p1, width_m, thick_m, 0.0).expect("valid slab");
        let mid_top = transform_point_yxz(slab.center, slab.rot_yxz, [0.0, thick_m * 0.5, 0.0]);
        for k in 0..3 {
            assert!(
                (mid_top[k] - 0.5 * (p0[k] + p1[k])).abs() < 1e-4,
                "unrolled slab top mismatch axis {k}: {mid_top:?} vs {p0:?}..{p1:?}"
            );
        }

        // Verify left/right rolled gravel shoulders stay flush at inner edge (±1.62) and drop 0.27 m at ±2.62.
        let s0 = TrackSample {
            x: 10.0,
            y: 4.78,
            z: 20.0,
            ground_y: 4.7,
            smooth_sleeper_floor_y: 4.7,
            min_skirt_ground_y: 4.0,
            tx: 0.6,
            tz: 0.8,
            arc_m: 0.0,
            over_water: false,
            crossing_ballast_blend: 0.0,
            crossing_rail_blend: 0.0,
            crossing_road_y: 4.7,
            rail_top_floor_l: 4.735,
            rail_top_floor_r: 4.735,
            crossing_core_lock: false,
            crossing_plane: None,
        };
        let s1 = TrackSample {
            x: 11.8,
            y: 4.98,
            z: 22.4,
            ground_y: 4.9,
            smooth_sleeper_floor_y: 4.9,
            min_skirt_ground_y: 4.2,
            arc_m: 3.0,
            ..s0
        };
        let mut cols = Vec::new();
        emit_grounded_track_colliders(&mut cols, &s0, &s1);
        assert_eq!(cols.len(), 3, "expected crown + left + right shoulder slabs");
        let mid_crown_y =
            0.5 * (track_support_top_y_at(&s0, s0.x, s0.z) + track_support_top_y_at(&s1, s1.x, s1.z));
        let (left_sh, right_sh) = (&cols[1], &cols[2]);
        // Left shoulder sits at local +X relative to track centerline, so its inner edge is local -shoulder_w/2.
        let l_in = transform_point_yxz(left_sh.center, left_sh.rot_yxz, [-left_sh.size[0] * 0.5, GROUND_COLLIDER_THICK_M * 0.5, 0.0]);
        let l_out = transform_point_yxz(left_sh.center, left_sh.rot_yxz, [left_sh.size[0] * 0.5, GROUND_COLLIDER_THICK_M * 0.5, 0.0]);
        let r_in = transform_point_yxz(right_sh.center, right_sh.rot_yxz, [right_sh.size[0] * 0.5, GROUND_COLLIDER_THICK_M * 0.5, 0.0]);
        let r_out = transform_point_yxz(right_sh.center, right_sh.rot_yxz, [-right_sh.size[0] * 0.5, GROUND_COLLIDER_THICK_M * 0.5, 0.0]);
        assert!((l_in[1] - mid_crown_y).abs() < 0.01 && (r_in[1] - mid_crown_y).abs() < 0.01);
        assert!(
            (l_out[1] - (mid_crown_y - BALLAST_SHOULDER_DROP_M)).abs() < 0.01
                && (r_out[1] - (mid_crown_y - BALLAST_SHOULDER_DROP_M)).abs() < 0.01
        );
    }

    #[test]
    fn all_three_tracks_have_continuous_colliders_including_trestles_and_crossings() {
        let map = IslandMap::new();
        let parts = build_rail_network_parts(&map);
        let ([_, _, _], [main_cr, mega_cr, link_cr], _) = collect_grade_crossings(
            &map,
            &[
                (map.rail_main.as_slice(), true),
                (map.rail_mega.as_slice(), true),
                (map.rail_cross_bay_link.as_slice(), false),
            ],
        );
        for (label, pts, closed, is_bridge, cr, track) in [
            ("main_loop", &map.rail_main, true, false, &main_cr, &parts.main_loop),
            ("mega_loop", &map.rail_mega, true, false, &mega_cr, &parts.mega_loop),
            (
                "cross_bay_bridge",
                &map.rail_cross_bay_link,
                false,
                true,
                &link_cr,
                &parts.cross_bay_bridge,
            ),
        ] {
            let samples = build_track_samples_with_crossings(&map, pts, closed, is_bridge, cr, None);
            assert!(
                track.colliders.len() >= samples.len().saturating_sub(1),
                "{label}: expected full-track collider coverage (got {} for {} samples)",
                track.colliders.len(),
                samples.len()
            );
            // Every sample point along all 3 tracks must sit directly over a valid collider slab.
            for (i, s) in samples.iter().enumerate() {
                let covered = track.colliders.iter().any(|c| {
                    let dx = s.x - c.center[0];
                    let dz = s.z - c.center[2];
                    let (sy, cy) = c.rot_yxz[1].sin_cos();
                    let lat = (dx * cy - dz * sy).abs();
                    let along = (dx * sy + dz * cy).abs();
                    lat <= c.size[0] * 0.5 + 0.10 && along <= c.size[2] * 0.5 + 0.25
                });
                assert!(
                    covered,
                    "{label}[{i}] ({:.1},{:.1}) uncovered by TrackCollision/BridgeCollision",
                    s.x, s.z
                );
            }
            // Verify every ravine trestle bent emits all 3 structural colliders (2 legs + cap beam).
            for (ti, t) in track.ravine_trestles.iter().enumerate() {
                let matched = track
                    .colliders
                    .iter()
                    .filter(|c| (c.center[0] - t.pos[0]).hypot(c.center[2] - t.pos[2]) <= 2.2)
                    .count();
                assert!(
                    matched >= 3,
                    "{label} ravine_trestle[{ti}] ({:.1},{:.1}) missing support colliders (matched={matched})",
                    t.pos[0], t.pos[2]
                );
            }
        }
        assert!(
            !parts.main_loop.ravine_trestles.is_empty(),
            "expected main_loop ravine trestles covered by colliders"
        );
    }

    #[test]
    fn grade_crossings_clear_terrain_suppress_ballast_and_keep_rails_continuous() {
        let map = IslandMap::new();
        let parts = build_rail_network_parts(&map);
        let road_parts = build_road_network_parts(&map);
        let crossing_xzs: Vec<[f32; 2]> = [&parts.main_loop, &parts.mega_loop, &parts.cross_bay_bridge]
            .into_iter()
            .flat_map(|t| t.crossings.iter().map(|c| [c.pos[0], c.pos[2]]))
            .collect();
        let asphalt_grid = build_crossing_asphalt_grid(&road_parts, &crossing_xzs);

        // 1. Every crossing deck corner & interior clears BOTH rendered terrain AND asphalt.
        for (lbl, tr) in [
            ("main_loop", &parts.main_loop),
            ("mega_loop", &parts.mega_loop),
            ("cross_bay_bridge", &parts.cross_bay_bridge),
        ] {
            for (ci, c) in tr.crossings.iter().enumerate() {
                let rot = [c.pitch_rad, c.yaw_rad, c.roll_rad];
                let half_len = CROSSING_DECK_LEN_M * 0.5;
                for ix in 0..5 {
                    let lx = lerp(-CROSSING_HALF_W_M, CROSSING_HALF_W_M, ix as f32 / 4.0);
                    for iz in 0..5 {
                        let lz = lerp(-half_len, half_len, iz as f32 / 4.0);
                        let pt = transform_point_yxz(c.pos, rot, [lx, CROSSING_DECK_THICK_M, lz]);
                        let ty = sample_terrain_mesh_y(&map, pt[0], pt[2]);
                        assert!(
                            pt[1] >= ty + 0.010,
                            "{lbl}.crossing[{ci}] ({:.1},{:.1}) deck pt ({:.1},{:.1}) y={:.3} buried under terrain {ty:.3}",
                            c.pos[0], c.pos[2], pt[0], pt[2], pt[1]
                        );
                        if let Some(ay) = sample_asphalt_grid_y(&asphalt_grid, pt[0], pt[2]) {
                            assert!(
                                pt[1] >= ay + 0.004,
                                "{lbl}.crossing[{ci}] ({:.1},{:.1}) deck pt ({:.1},{:.1}) y={:.3} buried under asphalt {ay:.3}",
                                c.pos[0], c.pos[2], pt[0], pt[2], pt[1]
                            );
                        }
                    }
                }
            }
        }

        // 2. Zero ballast crown protrudes above road asphalt anywhere on dry land, and zero
        //    steel rail heads dip below terrain or road surface on non-water samples.
        let ([_, _, _], [main_cr, mega_cr, link_cr], _) = collect_grade_crossings(
            &map,
            &[
                (map.rail_main.as_slice(), true),
                (map.rail_mega.as_slice(), true),
                (map.rail_cross_bay_link.as_slice(), false),
            ],
        );
        for (lbl, pts, closed, is_bridge, cr) in [
            ("main_loop", &map.rail_main, true, false, &main_cr),
            ("mega_loop", &map.rail_mega, true, false, &mega_cr),
            ("cross_bay_bridge", &map.rail_cross_bay_link, false, true, &link_cr),
        ] {
            let samples = build_track_samples_with_crossings(
                &map,
                pts,
                closed,
                is_bridge,
                cr,
                Some(&asphalt_grid),
            );
            for (i, s) in samples.iter().enumerate() {
                if s.over_water {
                    continue;
                }
                let rail_top = track_rail_base_y(s) + I_RAIL_HEIGHT_M;
                let terr_y = sample_terrain_mesh_y(&map, s.x, s.z);
                assert!(
                    rail_top >= terr_y + 0.030,
                    "{lbl}[{i}] ({:.1},{:.1}): rail head {rail_top:.3} dips below terrain {terr_y:.3}",
                    s.x, s.z
                );
                let near_xing = cr.iter().any(|&(pl, _)| {
                    (s.x - pl.pos[0]).hypot(s.z - pl.pos[2]) <= CROSSING_APRON_RADIUS_M
                });
                let in_ballast_sink = cr.iter().any(|&(pl, _)| {
                    (s.x - pl.pos[0]).hypot(s.z - pl.pos[2]) <= CROSSING_BALLAST_SINK_RADIUS_M
                });
                let (clr, kind) = map.road_corridor.query_asphalt_clearance(s.x, s.z, 1.0);
                if near_xing
                    && clr <= 0.0
                    && kind != RoadCorridorKind::FrontierTrail
                    && (!is_bridge || s.y - terr_y < CROSSING_MAX_ELEV_ABOVE_ROAD_M)
                {
                    let grid_y = sample_asphalt_grid_y(&asphalt_grid, s.x, s.z);
                    let road_y = grid_y.unwrap_or(s.crossing_road_y);
                    if in_ballast_sink && clr <= CROSSING_BALLAST_SINK_END_M {
                        let ballast_top = track_ballast_center_y(s) + BALLAST_CROWN_PROFILE[3][1];
                        assert!(
                            ballast_top <= road_y - 0.05,
                            "{lbl}[{i}] ({:.1},{:.1}) clr={clr:.2} kind={kind:?} bb={:.2} rb={:.2} cr_y={:.3} g={:.3} y={:.3} core={} plane={}: ballast crown {ballast_top:.3} protrudes onto road {road_y:.3}",
                            s.x, s.z, s.crossing_ballast_blend, s.crossing_rail_blend, s.crossing_road_y, s.ground_y, s.y, s.crossing_core_lock, s.crossing_plane.is_some()
                        );
                    }
                    if let Some(ay) = grid_y {
                        assert!(
                            rail_top >= ay + 0.020,
                            "{lbl}[{i}] ({:.1},{:.1}) clr={clr:.2}: rail head {rail_top:.3} dips near/under asphalt {ay:.3}",
                            s.x, s.z
                        );
                    }
                    if let Some(pl) = s.crossing_plane.filter(|_| s.crossing_core_lock) {
                        let deck_y = crossing_deck_top_y_at(&pl, s.x, s.z);
                        assert!(
                            rail_top >= deck_y + 0.020,
                            "{lbl}[{i}] ({:.1},{:.1}) clr={clr:.2}: rail head {rail_top:.3} dips near/under crossing deck {deck_y:.3}",
                            s.x, s.z
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn ballast_never_buries_steel_rails_on_any_track_or_chord() {
        const MIN_CLEAR_M: f32 = 0.020;
        let map = IslandMap::new();
        let ([_, _, _], [main_cr, mega_cr, link_cr], asphalt_grid) = collect_grade_crossings(
            &map,
            &[
                (map.rail_main.as_slice(), true),
                (map.rail_mega.as_slice(), true),
                (map.rail_cross_bay_link.as_slice(), false),
            ],
        );
        for (lbl, pts, closed, is_bridge, cr) in [
            ("main_loop", &map.rail_main, true, false, &main_cr),
            ("mega_loop", &map.rail_mega, true, false, &mega_cr),
            ("cross_bay_bridge", &map.rail_cross_bay_link, false, true, &link_cr),
        ] {
            let samples = build_track_samples_with_crossings(
                &map,
                pts,
                closed,
                is_bridge,
                cr,
                Some(&asphalt_grid),
            );
            let n = samples.len();
            assert!(n >= 2, "{lbl}: expected track samples");
            let seg_count = if closed { n } else { n - 1 };
            for i in 0..n {
                let s = &samples[i];
                let (rl, rr) = track_rail_bases_lr(s);
                let min_rail = rl.min(rr);
                let ballast_top = track_ballast_center_y(s) + BALLAST_CROWN_PEAK_OFFSET_M;
                assert!(
                    ballast_top <= min_rail - MIN_CLEAR_M,
                    "{lbl}[{i}] ({:.1},{:.1}): ballast top {ballast_top:.3} clips/buries rail foot {min_rail:.3} (cb={:.2} rb={:.2})",
                    s.x, s.z, s.crossing_ballast_blend, s.crossing_rail_blend
                );
            }
            for i in 0..seg_count {
                let s0 = &samples[i];
                let s1 = &samples[(i + 1) % n];
                let (rl0, rr0) = track_rail_bases_lr(s0);
                let (rl1, rr1) = track_rail_bases_lr(s1);
                let mid_rail = 0.5 * (rl0.min(rr0) + rl1.min(rr1));
                let mid_ballast =
                    0.5 * (track_ballast_center_y(s0) + track_ballast_center_y(s1))
                        + BALLAST_CROWN_PEAK_OFFSET_M;
                assert!(
                    mid_ballast <= mid_rail - MIN_CLEAR_M,
                    "{lbl}[{i}..{}] chord mid ({:.1},{:.1}): ballast top {mid_ballast:.3} clips/buries rail foot {mid_rail:.3}",
                    (i + 1) % n,
                    0.5 * (s0.x + s1.x),
                    0.5 * (s0.z + s1.z)
                );
            }
        }
    }
}
