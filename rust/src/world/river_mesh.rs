//! Continuous spline-extruded 3D river water ribbons, permanent vertical waterfall plunge sheets,
//! churning plunge pools, and standalone inland freshwater ponds (pure-Rust geometry + thin Godot uploader).
//!
//! Invariants:
//! - Every river ribbon follows its monotonic downhill polyline profile (`river_*_y` / `waterfall_*_y` /
//!   `ridge_cascade_y`) so water never climbs uphill, with `UV.y` decreasing downstream to match
//!   `water.gdshader`'s `flow_speed_y > 0` / `flow_dir = (0, 1)` scroll direction.
//! - Waterfall plunge sheets encode `UV.y = 0.0` at the top crest and `UV.y = 1.0` at the bottom base
//!   to match `waterfall.gdshader`.
//! - Each river, waterfall, and pond mounts as a distinct local-centered folder under `IslandWorld/Rivers/`
//!   (rivers sliced into `120 m` `StreamSeg_01..N` ribbons, ponds as `WaterSheet` + subtle gravel `BankRim`),
//!   all `ShadowCastingSetting::OFF`.

use crate::world::map::{IslandMap, PondSpec, SEA_LEVEL, lerp};
use crate::world::materials::MaterialPalette;
use crate::world::mesh_batch::{MeshBuffer, combined_aabb_center};
use crate::world::road_mesh::BakedNetworkObject;
use godot::builtin::Vector3;
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::{Material, MeshInstance3D, Node3D};
use godot::obj::NewAlloc;
use godot::prelude::Gd;

/// Maximum arc length for modular river and waterfall stream sections in meters.
pub const RIVER_SECTION_LEN_M: f32 = 120.0;
/// Match `water.gdshader`'s river world-scale (`uv_scale = wave_scale * 14.0 = 0.12 * 14.0`).
const RIVER_UV_METERS_PER_UNIT: f32 = 14.0;
const RIVER_MAX_SEG_LEN_M: f32 = 7.0;
const RIVER_STREAM_VIS_RANGE_END_M: f32 = 650.0;
const WATERFALL_SHEET_VIS_RANGE_END_M: f32 = 1400.0;
const PLUNGE_POOL_VIS_RANGE_END_M: f32 = 650.0;
/// Bank tuck widening so water ribbons slide cleanly underneath carved banks without edge gaps.
const MAIN_HALF_W_M: f32 = 25.5;
const TRIB_HALF_W_M: f32 = 12.6;
const WATERFALL_STREAM_HALF_W_M: f32 = 10.6;
const RIDGE_CASCADE_HALF_W_M: f32 = 9.0;

/// Slope drop (`dy / horiz_m`) above which a waterfall stream emits a vertical plunge sheet.
const WATERFALL_SHEET_MIN_SLOPE: f32 = 0.14;
const WATERFALL_SHEET_MIN_DROP_M: f32 = 3.5;
const WATERFALL_SHEET_COLS: usize = 6;
const WATERFALL_SHEET_ROWS: usize = 8;
/// Lift of ocean-level plunge pools above `SEA_LEVEL` to prevent z-fighting with wave crests (`±0.22 m`).
const COVE_POOL_Y_M: f32 = SEA_LEVEL + 0.28;
const POOL_SEGS: usize = 16;

/// Standalone inland pond oval mesh and pebble rim geometry constants.
const POND_SEGS: usize = 32;
const POND_WATER_MID_SCALE: f32 = 0.62;
const POND_WATER_OUTER_SCALE: f32 = 1.06;
const POND_RIM_INNER_SCALE: f32 = 0.86;
const POND_RIM_OUTER_SCALE: f32 = 1.18;
const POND_RIM_INNER_DROP_M: f32 = 0.38;
const POND_RIM_OUTER_LIFT_M: f32 = 0.045;
const POND_RIM_FLOOR_CLEAR_M: f32 = 0.03;
const POND_RIM_UV_METERS_PER_UNIT: f32 = 4.0;
const POND_WATER_VIS_RANGE_END_M: f32 = 800.0;
const POND_RIM_VIS_RANGE_END_M: f32 = 700.0;

/// Pure-Rust geometry buffers for one standalone inland freshwater pond.
#[derive(Debug, Clone)]
pub struct PondParts {
    pub name: &'static str,
    pub slug: &'static str,
    pub water_y_m: f32,
    pub water_sheet: MeshBuffer,
    pub bank_rim: MeshBuffer,
}

/// Pure-Rust geometry buffers for one individual stream or waterfall.
#[derive(Debug, Clone, Default)]
pub struct StreamParts {
    pub stream_sections: Vec<MeshBuffer>,
    pub riverbed_sections: Vec<MeshBuffer>,
    pub falls_sheets: Vec<MeshBuffer>,
    pub plunge_pools: Vec<MeshBuffer>,
    /// Resampled vertical profile recorded for monotonicity unit testing.
    pub profile: Vec<f32>,
}

/// Structured pure-Rust river & waterfall network split per named water body.
#[derive(Debug, Clone, Default)]
pub struct RiverNetworkParts {
    pub river_main: StreamParts,
    pub river_branch_n: StreamParts,
    pub river_branch_s: StreamParts,
    pub waterfall_west: StreamParts,
    pub waterfall_east: StreamParts,
    pub ridge_cascade: StreamParts,
}

/// Pure-Rust indexed geometry buffers for the island river & waterfall network (3 aggregate buffers).
#[derive(Debug, Clone, Default)]
pub struct RiverNetworkBuffers {
    pub rivers: MeshBuffer,
    pub waterfalls: MeshBuffer,
    pub pools: MeshBuffer,
    /// Per-stream `(stream_name, sample_y_values)` recorded for monotonicity unit testing.
    pub stream_profiles: Vec<(&'static str, Vec<f32>)>,
}

#[derive(Clone, Copy)]
struct StreamSpec<'a> {
    pts: &'a [[f32; 2]],
    ys: &'a [f32],
    half_width_m: f32,
    taper_start_frac: f32,
    is_waterfall_source: bool,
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

/// Resample a `(pts, ys)` polyline strictly monotonically with max horizontal segment spacing.
fn resample_stream(pts: &[[f32; 2]], ys: &[f32], max_seg_m: f32) -> (Vec<[f32; 3]>, Vec<f32>) {
    if pts.len() < 2 || ys.len() != pts.len() {
        return (Vec::new(), Vec::new());
    }
    let mut out_pts = Vec::with_capacity(pts.len() * 2);
    let mut out_y = Vec::with_capacity(pts.len() * 2);
    out_pts.push([pts[0][0], ys[0], pts[0][1]]);
    out_y.push(ys[0]);
    for i in 0..pts.len() - 1 {
        let a = pts[i];
        let b = pts[i + 1];
        let ya = ys[i];
        let yb = ys[i + 1];
        let dist = (b[0] - a[0]).hypot(b[1] - a[1]);
        if dist < 0.05 {
            continue;
        }
        let steps = (dist / max_seg_m).ceil().max(1.0) as usize;
        for s in 1..=steps {
            let t = s as f32 / steps as f32;
            let y = lerp(ya, yb, t);
            out_pts.push([lerp(a[0], b[0], t), y, lerp(a[1], b[1], t)]);
            out_y.push(y);
        }
    }
    (out_pts, out_y)
}

fn push_cw_quad_up(
    buf: &mut MeshBuffer,
    l0: [f32; 3],
    r0: [f32; 3],
    l1: [f32; 3],
    r1: [f32; 3],
    uv_l0: [f32; 2],
    uv_r0: [f32; 2],
    uv_l1: [f32; 2],
    uv_r1: [f32; 2],
) {
    let e1 = [l1[0] - l0[0], l1[1] - l0[1], l1[2] - l0[2]];
    let e2 = [r1[0] - l0[0], r1[1] - l0[1], r1[2] - l0[2]];
    let n = normalize3(cross3(e2, e1));
    let base = buf.positions.len() as i32;
    buf.positions.extend_from_slice(&[l0, r0, l1, r1]);
    buf.normals.extend_from_slice(&[n, n, n, n]);
    buf.uvs.extend_from_slice(&[uv_l0, uv_r0, uv_l1, uv_r1]);
    buf.indices
        .extend_from_slice(&[base, base + 2, base + 3, base, base + 3, base + 1]);
}

/// Riverbed stone ribbon drop beneath inland river water surfaces in meters.
const RIVERBED_DROP_M: f32 = 1.35;
/// Extra margin keeping shelf stream ribbons clear of open cove ocean beyond cliff plunge bases.
const WATERFALL_COVE_CUTOFF_Y_M: f32 = SEA_LEVEL + 0.45;
/// Small distance past the dry cliff shoreline where an ocean waterfall plunge sheet enters the surf pool.
const WATERFALL_OCEAN_PLUNGE_PAST_SHORE_M: f32 = 1.6;
/// Maximum forward cliff clearance nudge so curved waterfall sheets never clip rock ledges.
const WATERFALL_CLIFF_CLEARANCE_M: f32 = 0.65;
const WATERFALL_CLIFF_PUSH_MAX_M: f32 = 4.0;
/// Final vertical tuck distance so tributaries enter `river_main` without a raised step edge.
const TRIBUTARY_CONFLUENCE_TUCK_M: f32 = 0.05;

fn emit_stream_parts(map: &IslandMap, spec: StreamSpec<'_>) -> StreamParts {
    let mut out = StreamParts::default();
    let (pts, ys) = resample_stream(spec.pts, spec.ys, RIVER_MAX_SEG_LEN_M);
    let n = pts.len();
    if n < 2 {
        return out;
    }
    out.profile = ys;

    let mut arc = 0.0_f32;
    let mut arcs = Vec::with_capacity(n);
    arcs.push(0.0);
    for i in 1..n {
        arc += (pts[i][0] - pts[i - 1][0]).hypot(pts[i][2] - pts[i - 1][2]);
        arcs.push(arc);
    }
    let total_len = arc.max(1.0);

    let mut rights = Vec::with_capacity(n);
    for i in 0..n {
        let prev = pts[i.saturating_sub(1)];
        let next = pts[(i + 1).min(n - 1)];
        let dx = next[0] - prev[0];
        let dz = next[2] - prev[2];
        let len = dx.hypot(dz).max(1e-4);
        rights.push([-dz / len, dx / len]);
    }

    // For waterfall streams, identify steep drop spans so flat stream bars never slice through
    // plunging waterfall sheets or jut out across open SW cove water as rigid straight bars.
    let mut skip_seg = vec![false; n - 1];
    if spec.is_waterfall_source {
        let mut i = 0;
        while i + 1 < n {
            let horiz = (pts[i + 1][0] - pts[i][0]).hypot(pts[i + 1][2] - pts[i][2]).max(0.1);
            let drop = pts[i][1] - pts[i + 1][1];
            if drop / horiz >= WATERFALL_SHEET_MIN_SLOPE {
                let start = i;
                while i + 1 < n {
                    let h = (pts[i + 1][0] - pts[i][0]).hypot(pts[i + 1][2] - pts[i][2]).max(0.1);
                    let d = pts[i][1] - pts[i + 1][1];
                    if d / h < WATERFALL_SHEET_MIN_SLOPE * 0.72 {
                        break;
                    }
                    i += 1;
                }
                let end = i;
                if pts[start][1] - pts[end][1] >= WATERFALL_SHEET_MIN_DROP_M {
                    // Skip the full steep span so no rigid sloping ribbon slices through the plunging sheet;
                    // the upstream shelf connects at `start` and the plunge pool covers `end`.
                    for s in start..end {
                        skip_seg[s] = true;
                    }
                }
            } else {
                i += 1;
            }
        }
        // Trim any cove-level segment where the centerline or either bank corner enters open ocean.
        for i in 0..n - 1 {
            let p0 = pts[i];
            let p1 = pts[i + 1];
            let min_y = p0[1].min(p1[1]);
            if min_y > WATERFALL_COVE_CUTOFF_Y_M {
                continue;
            }
            let frac0 = (arcs[i] / total_len).clamp(0.0, 1.0);
            let frac1 = (arcs[i + 1] / total_len).clamp(0.0, 1.0);
            let hw0 = spec.half_width_m * lerp(spec.taper_start_frac, 1.0, (frac0 * 2.5).clamp(0.0, 1.0));
            let hw1 = spec.half_width_m * lerp(spec.taper_start_frac, 1.0, (frac1 * 2.5).clamp(0.0, 1.0));
            let [r0x, r0z] = rights[i];
            let [r1x, r1z] = rights[i + 1];
            let mx = (p0[0] + p1[0]) * 0.5;
            let mz = (p0[2] + p1[2]) * 0.5;
            let corners = [
                [mx, mz],
                [p0[0] - r0x * hw0, p0[2] - r0z * hw0],
                [p0[0] + r0x * hw0, p0[2] + r0z * hw0],
                [p1[0] - r1x * hw1, p1[2] - r1z * hw1],
                [p1[0] + r1x * hw1, p1[2] + r1z * hw1],
            ];
            if corners.iter().any(|c| !map.is_land(c[0], c[1])) {
                skip_seg[i] = true;
            }
        }
    }

    let mut current = MeshBuffer::new();
    let mut bed_current = MeshBuffer::new();
    let mut section_start_arc = arcs[0];
    let flush_pair = |current: &mut MeshBuffer, bed_current: &mut MeshBuffer, out: &mut StreamParts| {
        if !current.is_empty() {
            out.stream_sections.push(std::mem::take(current));
        }
        if !bed_current.is_empty() {
            out.riverbed_sections.push(std::mem::take(bed_current));
        }
    };

    for i in 0..n - 1 {
        if skip_seg[i] {
            flush_pair(&mut current, &mut bed_current, &mut out);
            section_start_arc = arcs[i + 1];
            continue;
        }
        if !current.is_empty() && arcs[i + 1] - section_start_arc > RIVER_SECTION_LEN_M {
            flush_pair(&mut current, &mut bed_current, &mut out);
            section_start_arc = arcs[i];
        } else if current.is_empty() {
            section_start_arc = arcs[i];
        }
        let p0 = pts[i];
        let p1 = pts[i + 1];
        let frac0 = (arcs[i] / total_len).clamp(0.0, 1.0);
        let frac1 = (arcs[i + 1] / total_len).clamp(0.0, 1.0);
        let hw0 = spec.half_width_m * lerp(spec.taper_start_frac, 1.0, (frac0 * 2.5).clamp(0.0, 1.0));
        let hw1 = spec.half_width_m * lerp(spec.taper_start_frac, 1.0, (frac1 * 2.5).clamp(0.0, 1.0));
        let [r0x, r0z] = rights[i];
        let [r1x, r1z] = rights[i + 1];

        let l0 = [p0[0] - r0x * hw0, p0[1], p0[2] - r0z * hw0];
        let r0 = [p0[0] + r0x * hw0, p0[1], p0[2] + r0z * hw0];
        let l1 = [p1[0] - r1x * hw1, p1[1], p1[2] - r1z * hw1];
        let r1 = [p1[0] + r1x * hw1, p1[1], p1[2] + r1z * hw1];

        // Decreasing UV.y downhill ensures water.gdshader (flow_speed_y=1.2, flow_dir=(0,1)) scrolls downstream.
        let v0 = -arcs[i] / RIVER_UV_METERS_PER_UNIT;
        let v1 = -arcs[i + 1] / RIVER_UV_METERS_PER_UNIT;
        let u_l0 = -hw0 / RIVER_UV_METERS_PER_UNIT;
        let u_r0 = hw0 / RIVER_UV_METERS_PER_UNIT;
        let u_l1 = -hw1 / RIVER_UV_METERS_PER_UNIT;
        let u_r1 = hw1 / RIVER_UV_METERS_PER_UNIT;
        push_cw_quad_up(&mut current, l0, r0, l1, r1, [u_l0, v0], [u_r0, v0], [u_l1, v1], [u_r1, v1]);

        if !spec.is_waterfall_source {
            let bed_l0 = [l0[0], p0[1] - RIVERBED_DROP_M, l0[2]];
            let bed_r0 = [r0[0], p0[1] - RIVERBED_DROP_M, r0[2]];
            let bed_l1 = [l1[0], p1[1] - RIVERBED_DROP_M, l1[2]];
            let bed_r1 = [r1[0], p1[1] - RIVERBED_DROP_M, r1[2]];
            push_cw_quad_up(
                &mut bed_current,
                bed_l0,
                bed_r0,
                bed_l1,
                bed_r1,
                [u_l0, v0],
                [u_r0, v0],
                [u_l1, v1],
                [u_r1, v1],
            );
        }
    }
    flush_pair(&mut current, &mut bed_current, &mut out);

    if spec.is_waterfall_source {
        emit_waterfall_drops_from_profile(map, &pts, spec.half_width_m * 0.92, &mut out);
    }
    out
}

/// Detect contiguous steep drop spans along a stream profile and drape permanent vertical plunge sheets.
fn emit_waterfall_drops_from_profile(
    map: &IslandMap,
    pts: &[[f32; 3]],
    half_width_m: f32,
    out: &mut StreamParts,
) {
    let n = pts.len();
    let mut i = 0;
    while i + 1 < n {
        let horiz = (pts[i + 1][0] - pts[i][0]).hypot(pts[i + 1][2] - pts[i][2]).max(0.1);
        let drop = pts[i][1] - pts[i + 1][1];
        if drop / horiz < WATERFALL_SHEET_MIN_SLOPE {
            i += 1;
            continue;
        }
        let start = i;
        while i + 1 < n {
            let h = (pts[i + 1][0] - pts[i][0]).hypot(pts[i + 1][2] - pts[i][2]).max(0.1);
            let d = pts[i][1] - pts[i + 1][1];
            if d / h < WATERFALL_SHEET_MIN_SLOPE * 0.72 {
                break;
            }
            i += 1;
        }
        let end = i;
        let total_drop = pts[start][1] - pts[end][1];
        if total_drop < WATERFALL_SHEET_MIN_DROP_M {
            continue;
        }

        let top = pts[start];
        let mut bot = pts[end];
        let fx = bot[0] - top[0];
        let fz = bot[2] - top[2];
        let flen = fx.hypot(fz).max(0.1);
        let fwd = [fx / flen, fz / flen];
        let reaches_ocean = bot[1] <= SEA_LEVEL + 1.0;
        if reaches_ocean {
            // Pull ocean-bound plunge sheets back to the actual dry cliff shoreline so they never ramp over open sea.
            let mut shore_idx = start;
            for k in (start..=end).rev() {
                if map.is_land(pts[k][0], pts[k][2]) {
                    shore_idx = k;
                    break;
                }
            }
            bot = [
                pts[shore_idx][0] + fwd[0] * WATERFALL_OCEAN_PLUNGE_PAST_SHORE_M,
                SEA_LEVEL,
                pts[shore_idx][2] + fwd[1] * WATERFALL_OCEAN_PLUNGE_PAST_SHORE_M,
            ];
        }
        let pool_y = if reaches_ocean {
            COVE_POOL_Y_M
        } else {
            bot[1] + 0.14
        };
        let mut sheet = MeshBuffer::new();
        emit_plunge_sheet(
            map,
            &mut sheet,
            top,
            [bot[0], pool_y - 0.18, bot[2]],
            fwd,
            half_width_m,
        );
        if !sheet.is_empty() {
            out.falls_sheets.push(sheet);
        }
        let pool_radius_m = if reaches_ocean {
            half_width_m * 1.95
        } else {
            half_width_m * 1.75
        };
        let mut pool = MeshBuffer::new();
        emit_plunge_pool(&mut pool, bot[0], pool_y, bot[2], pool_radius_m);
        if !pool.is_empty() {
            out.plunge_pools.push(pool);
        }
    }
}

/// Emit a slightly arched curved waterfall plunge sheet with `UV.y = 0` (top crest) -> `1` (bottom base),
/// clearing cliff rock faces smoothly so sheets drape naturally into plunge pools.
fn emit_plunge_sheet(
    map: &IslandMap,
    buf: &mut MeshBuffer,
    top: [f32; 3],
    bot: [f32; 3],
    fwd_xz: [f32; 2],
    half_width_m: f32,
) {
    // Sheet horizontal right axis when looking from +fwd back at the waterfall face: up x fwd = (fz, 0, -fx).
    let sx = fwd_xz[1];
    let sz = -fwd_xz[0];
    let drop_h = (top[1] - bot[1]).max(1.0);
    let bulge_m = (drop_h * 0.08).clamp(0.8, 2.2);

    let mut grid = Vec::with_capacity((WATERFALL_SHEET_ROWS + 1) * (WATERFALL_SHEET_COLS + 1));
    for r in 0..=WATERFALL_SHEET_ROWS {
        let v = r as f32 / WATERFALL_SHEET_ROWS as f32;
        // Steep cliff-hugging falling-water lip clearing rock ledges cleanly into the surf line.
        let arch = v.powf(0.45);
        let bulge = (v * std::f32::consts::PI).sin() * bulge_m;
        let base_cx = lerp(top[0], bot[0], arch) + fwd_xz[0] * bulge;
        let base_cz = lerp(top[2], bot[2], arch) + fwd_xz[1] * bulge;
        let cy = lerp(top[1], bot[1], v * v * 0.45 + v * 0.55);
        let mut extra_push = 0.0_f32;
        if v > 0.05 && v < 0.95 {
            let terrain_y = map.height(base_cx, base_cz);
            if terrain_y + WATERFALL_CLIFF_CLEARANCE_M > cy {
                extra_push = (terrain_y + WATERFALL_CLIFF_CLEARANCE_M - cy)
                    .clamp(0.0, WATERFALL_CLIFF_PUSH_MAX_M);
            }
        }
        let cx = base_cx + fwd_xz[0] * extra_push;
        let cz = base_cz + fwd_xz[1] * extra_push;
        let flare = lerp(0.92, 1.24, v);
        let n = normalize3([fwd_xz[0], 0.24, fwd_xz[1]]);
        for c in 0..=WATERFALL_SHEET_COLS {
            let u = c as f32 / WATERFALL_SHEET_COLS as f32;
            let across = (u - 0.5) * 2.0 * half_width_m * flare;
            let idx = buf.positions.len() as i32;
            buf.positions.push([cx + sx * across, cy, cz + sz * across]);
            buf.normals.push(n);
            buf.uvs.push([u, v]);
            grid.push(idx);
        }
    }

    let stride = WATERFALL_SHEET_COLS + 1;
    for r in 0..WATERFALL_SHEET_ROWS {
        for c in 0..WATERFALL_SHEET_COLS {
            let t0 = grid[r * stride + c];
            let t1 = grid[r * stride + c + 1];
            let b0 = grid[(r + 1) * stride + c];
            let b1 = grid[(r + 1) * stride + c + 1];
            // Godot CW outward facing +fwd: (t0, b1, b0) and (t0, t1, b1).
            buf.indices.extend_from_slice(&[t0, t1, b1, t0, b1, b0]);
        }
    }
}

fn emit_plunge_pool(buf: &mut MeshBuffer, cx: f32, y: f32, cz: f32, radius_m: f32) {
    let center_idx = buf.positions.len() as i32;
    buf.positions.push([cx, y, cz]);
    buf.normals.push([0.0, 1.0, 0.0]);
    buf.uvs.push([0.5, 0.5]);

    let mut rim = Vec::with_capacity(POOL_SEGS + 1);
    for k in 0..=POOL_SEGS {
        let ang = (k % POOL_SEGS) as f32 / POOL_SEGS as f32 * std::f32::consts::TAU;
        let (sa, ca) = ang.sin_cos();
        let idx = buf.positions.len() as i32;
        buf.positions.push([cx + ca * radius_m, y, cz + sa * radius_m]);
        buf.normals.push([0.0, 1.0, 0.0]);
        buf.uvs.push([0.5 + ca * 0.5, 0.5 + sa * 0.5]);
        rim.push(idx);
    }
    for k in 0..POOL_SEGS {
        // Increasing angle in XZ gives CW upward triangles.
        buf.indices.extend_from_slice(&[center_idx, rim[k], rim[k + 1]]);
    }
}

/// Smoothly lower the final tributary samples slightly below `river_main`'s start surface
/// while keeping the profile strictly non-increasing downstream.
fn tuck_tributary_end(ys: &[f32], main_start_y: f32) -> Vec<f32> {
    let mut out = ys.to_vec();
    let n = out.len();
    if n < 2 {
        return out;
    }
    let target_end = (main_start_y - TRIBUTARY_CONFLUENCE_TUCK_M).min(out[n - 1]);
    let taper_count = 4.min(n - 1);
    let base_drop = out[n - 1] - target_end;
    if base_drop > 0.0 {
        for k in 0..taper_count {
            let idx = n - 1 - k;
            let w = 1.0 - (k as f32 / taper_count as f32);
            out[idx] -= base_drop * w * w;
        }
    }
    for i in 1..n {
        if out[i] > out[i - 1] {
            out[i] = out[i - 1];
        }
    }
    out
}

/// Build structured pure-Rust parts for every distinct river, waterfall, and plunge pool.
pub fn build_river_network_parts(map: &IslandMap) -> RiverNetworkParts {
    let river_main = emit_stream_parts(
        map,
        StreamSpec {
            pts: &map.river_main,
            ys: &map.river_main_y,
            half_width_m: MAIN_HALF_W_M,
            taper_start_frac: 0.85,
            is_waterfall_source: false,
        },
    );
    let main_start_y = map.river_main_y.first().copied().unwrap_or(SEA_LEVEL);
    let river_branch_n_y: Vec<f32> = tuck_tributary_end(&map.river_branch_n_y, main_start_y);
    let river_branch_s_y: Vec<f32> = tuck_tributary_end(&map.river_branch_s_y, main_start_y);
    let river_branch_n = emit_stream_parts(
        map,
        StreamSpec {
            pts: &map.river_branch_n,
            ys: &river_branch_n_y,
            half_width_m: TRIB_HALF_W_M,
            taper_start_frac: 0.65,
            is_waterfall_source: false,
        },
    );
    let river_branch_s = emit_stream_parts(
        map,
        StreamSpec {
            pts: &map.river_branch_s,
            ys: &river_branch_s_y,
            half_width_m: TRIB_HALF_W_M,
            taper_start_frac: 0.65,
            is_waterfall_source: false,
        },
    );
    let waterfall_west = emit_stream_parts(
        map,
        StreamSpec {
            pts: &map.waterfall_west,
            ys: &map.waterfall_west_y,
            half_width_m: WATERFALL_STREAM_HALF_W_M,
            taper_start_frac: 0.72,
            is_waterfall_source: true,
        },
    );
    let waterfall_east = emit_stream_parts(
        map,
        StreamSpec {
            pts: &map.waterfall_east,
            ys: &map.waterfall_east_y,
            half_width_m: WATERFALL_STREAM_HALF_W_M,
            taper_start_frac: 0.72,
            is_waterfall_source: true,
        },
    );
    let ridge_cascade = emit_stream_parts(
        map,
        StreamSpec {
            pts: &map.ridge_cascade,
            ys: &map.ridge_cascade_y,
            half_width_m: RIDGE_CASCADE_HALF_W_M,
            taper_start_frac: 0.60,
            is_waterfall_source: true,
        },
    );

    RiverNetworkParts {
        river_main,
        river_branch_n,
        river_branch_s,
        waterfall_west,
        waterfall_east,
        ridge_cascade,
    }
}

/// Build permanent flowing river ribbons, waterfall plunge sheets, and plunge pools in pure Rust.
pub fn build_river_network_buffers(map: &IslandMap) -> RiverNetworkBuffers {
    let parts = build_river_network_parts(map);
    let mut out = RiverNetworkBuffers::default();
    for (name, p) in [
        ("river_main", &parts.river_main),
        ("river_branch_n", &parts.river_branch_n),
        ("river_branch_s", &parts.river_branch_s),
        ("waterfall_west", &parts.waterfall_west),
        ("waterfall_east", &parts.waterfall_east),
        ("ridge_cascade", &parts.ridge_cascade),
    ] {
        for sec in &p.stream_sections {
            out.rivers.append(sec);
        }
        for sheet in &p.falls_sheets {
            out.waterfalls.append(sheet);
        }
        for pool in &p.plunge_pools {
            out.pools.append(pool);
        }
        if !p.profile.is_empty() {
            out.stream_profiles.push((name, p.profile.clone()));
        }
    }
    out
}

fn spawn_water_node(
    parent: &mut Gd<Node3D>,
    name: &str,
    mut buf: MeshBuffer,
    mat: &Gd<Material>,
    parent_origin: [f32; 3],
    vis_range_end_m: f32,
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
    mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    mi.set_visibility_range_end(vis_range_end_m);
    parent.add_child(&mi);
}

fn build_stream_object(
    node_name: &str,
    slug: &str,
    parts: StreamParts,
    river_m: &Gd<Material>,
    bed_m: &Gd<Material>,
    wf_m: &Gd<Material>,
    pool_m: &Gd<Material>,
) -> Option<BakedNetworkObject> {
    let mut refs: Vec<&MeshBuffer> = parts.stream_sections.iter().collect();
    refs.extend(parts.riverbed_sections.iter());
    refs.extend(parts.falls_sheets.iter());
    refs.extend(parts.plunge_pools.iter());
    if refs.is_empty() {
        return None;
    }
    let origin = combined_aabb_center(&refs);
    let mut node = Node3D::new_alloc();
    node.set_name(node_name);
    node.set_position(Vector3::new(origin[0], origin[1], origin[2]));
    for (i, sec) in parts.stream_sections.into_iter().enumerate() {
        spawn_water_node(
            &mut node,
            &format!("StreamSeg_{:02}", i + 1),
            sec,
            river_m,
            origin,
            RIVER_STREAM_VIS_RANGE_END_M,
        );
    }
    for (i, bed) in parts.riverbed_sections.into_iter().enumerate() {
        spawn_water_node(
            &mut node,
            &format!("RiverBed_{:02}", i + 1),
            bed,
            bed_m,
            origin,
            RIVER_STREAM_VIS_RANGE_END_M,
        );
    }
    for (i, sheet) in parts.falls_sheets.into_iter().enumerate() {
        spawn_water_node(
            &mut node,
            &format!("FallsSheet_{:02}", i + 1),
            sheet,
            wf_m,
            origin,
            WATERFALL_SHEET_VIS_RANGE_END_M,
        );
    }
    for (i, pool) in parts.plunge_pools.into_iter().enumerate() {
        spawn_water_node(
            &mut node,
            &format!("PlungePool_{:02}", i + 1),
            pool,
            pool_m,
            origin,
            PLUNGE_POOL_VIS_RANGE_END_M,
        );
    }
    if node.get_child_count() > 0 {
        Some(BakedNetworkObject {
            node_name: node_name.to_string(),
            slug: slug.to_string(),
            root: node,
        })
    } else {
        node.free();
        None
    }
}

#[inline]
fn pond_radius_scale(angle_rad: f32, phase: f32) -> f32 {
    1.0 + 0.045 * (angle_rad * 3.0 + phase).sin() + 0.03 * (angle_rad * 2.0 - phase * 0.7).cos()
}

fn node_ident_from_name(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for token in name.split(|c: char| !c.is_ascii_alphanumeric()) {
        if token.is_empty() {
            continue;
        }
        let mut chars = token.chars();
        if let Some(first) = chars.next() {
            out.push(first.to_ascii_uppercase());
            out.extend(chars);
        }
    }
    if out.is_empty() {
        out.push_str("Pond");
    }
    out
}

fn emit_pond_parts(map: &IslandMap, spec: &PondSpec) -> PondParts {
    let phase = spec.x * 0.017 + spec.z * 0.023;
    let mut water_sheet = MeshBuffer::new();
    let mut bank_rim = MeshBuffer::new();

    // Softly rounded 2-ring oval water surface sheet at `spec.water_y_m` (Godot CW upward).
    let center_idx = water_sheet.positions.len() as i32;
    water_sheet.positions.push([spec.x, spec.water_y_m, spec.z]);
    water_sheet.normals.push([0.0, 1.0, 0.0]);
    water_sheet.uvs.push([0.0, 0.0]);

    let mut mid_ring = Vec::with_capacity(POND_SEGS + 1);
    let mut out_ring = Vec::with_capacity(POND_SEGS + 1);
    for k in 0..=POND_SEGS {
        let ang = (k % POND_SEGS) as f32 / POND_SEGS as f32 * std::f32::consts::TAU;
        let (sa, ca) = ang.sin_cos();
        let shape = pond_radius_scale(ang, phase);

        let mx = ca * spec.rx_m * shape * POND_WATER_MID_SCALE;
        let mz = sa * spec.rz_m * shape * POND_WATER_MID_SCALE;
        let mi = water_sheet.positions.len() as i32;
        water_sheet
            .positions
            .push([spec.x + mx, spec.water_y_m, spec.z + mz]);
        water_sheet.normals.push([0.0, 1.0, 0.0]);
        water_sheet
            .uvs
            .push([mx / RIVER_UV_METERS_PER_UNIT, mz / RIVER_UV_METERS_PER_UNIT]);
        mid_ring.push(mi);

        let ox = ca * spec.rx_m * shape * POND_WATER_OUTER_SCALE;
        let oz = sa * spec.rz_m * shape * POND_WATER_OUTER_SCALE;
        let oi = water_sheet.positions.len() as i32;
        water_sheet
            .positions
            .push([spec.x + ox, spec.water_y_m, spec.z + oz]);
        water_sheet.normals.push([0.0, 1.0, 0.0]);
        water_sheet
            .uvs
            .push([ox / RIVER_UV_METERS_PER_UNIT, oz / RIVER_UV_METERS_PER_UNIT]);
        out_ring.push(oi);
    }
    for k in 0..POND_SEGS {
        water_sheet
            .indices
            .extend_from_slice(&[center_idx, mid_ring[k], mid_ring[k + 1]]);
        water_sheet
            .indices
            .extend_from_slice(&[mid_ring[k], out_ring[k], out_ring[k + 1]]);
        water_sheet
            .indices
            .extend_from_slice(&[mid_ring[k], out_ring[k + 1], mid_ring[k + 1]]);
    }

    // Subtle gravel/pebble shoreline rim tucked from submerged basin floor to dry outer lip.
    let mut rim_inner = Vec::with_capacity(POND_SEGS + 1);
    let mut rim_outer = Vec::with_capacity(POND_SEGS + 1);
    let mut rim_arc = 0.0_f32;
    let mut prev_ox = 0.0_f32;
    let mut prev_oz = 0.0_f32;
    for k in 0..=POND_SEGS {
        let ang = (k % POND_SEGS) as f32 / POND_SEGS as f32 * std::f32::consts::TAU;
        let (sa, ca) = ang.sin_cos();
        let shape = pond_radius_scale(ang, phase);

        let ix = spec.x + ca * spec.rx_m * shape * POND_RIM_INNER_SCALE;
        let iz = spec.z + sa * spec.rz_m * shape * POND_RIM_INNER_SCALE;
        let ox = spec.x + ca * spec.rx_m * shape * POND_RIM_OUTER_SCALE;
        let oz = spec.z + sa * spec.rz_m * shape * POND_RIM_OUTER_SCALE;
        if k > 0 {
            rim_arc += (ox - prev_ox).hypot(oz - prev_oz);
        }
        prev_ox = ox;
        prev_oz = oz;

        let inner_g = map.height(ix, iz);
        let outer_g = map.height(ox, oz);
        let inner_y = (spec.water_y_m - POND_RIM_INNER_DROP_M).max(inner_g + POND_RIM_FLOOR_CLEAR_M);
        let outer_y = outer_g + POND_RIM_OUTER_LIFT_M;

        let v = rim_arc / POND_RIM_UV_METERS_PER_UNIT;
        rim_inner.push(([ix, inner_y, iz], [0.0, v]));
        rim_outer.push(([ox, outer_y, oz], [1.0, v]));
    }
    for k in 0..POND_SEGS {
        let (i0, uvi0) = rim_inner[k];
        let (o0, uvo0) = rim_outer[k];
        let (i1, uvi1) = rim_inner[k + 1];
        let (o1, uvo1) = rim_outer[k + 1];
        // For increasing angle in XZ, outward is (o - i) and tangent is (i1 - i0).
        // `push_cw_quad_up` uses cross(r1-l0, l1-l0) with l=i, r=o; verify upward normal by passing (o0, i0, o1, i1).
        push_cw_quad_up(&mut bank_rim, o0, i0, o1, i1, uvo0, uvi0, uvo1, uvi1);
    }

    PondParts {
        name: spec.name,
        slug: spec.slug,
        water_y_m: spec.water_y_m,
        water_sheet,
        bank_rim,
    }
}

/// Build pure-Rust water sheet and gravel bank rim parts for every pond in `map.ponds`.
pub fn build_pond_parts(map: &IslandMap) -> Vec<PondParts> {
    map.ponds.iter().map(|spec| emit_pond_parts(map, spec)).collect()
}

fn build_pond_object(
    parts: PondParts,
    pool_m: &Gd<Material>,
    rim_m: &Gd<Material>,
) -> Option<BakedNetworkObject> {
    if parts.water_sheet.is_empty() && parts.bank_rim.is_empty() {
        return None;
    }
    let origin = combined_aabb_center(&[&parts.water_sheet, &parts.bank_rim]);
    let node_name = node_ident_from_name(parts.name);
    let mut node = Node3D::new_alloc();
    node.set_name(&node_name);
    node.set_position(Vector3::new(origin[0], origin[1], origin[2]));
    spawn_water_node(
        &mut node,
        "WaterSheet",
        parts.water_sheet,
        pool_m,
        origin,
        POND_WATER_VIS_RANGE_END_M,
    );
    spawn_water_node(
        &mut node,
        "BankRim",
        parts.bank_rim,
        rim_m,
        origin,
        POND_RIM_VIS_RANGE_END_M,
    );
    Some(BakedNetworkObject {
        node_name,
        slug: parts.slug.to_string(),
        root: node,
    })
}

/// Build standalone per-stream river, waterfall, and pond objects (each centered at its own world AABB origin).
pub fn build_river_network_objects(
    map: &IslandMap,
    mats: &MaterialPalette,
) -> Vec<BakedNetworkObject> {
    let parts = build_river_network_parts(map);
    let river_m: Gd<Material> = mats.water_river.clone().upcast();
    let bed_m: Gd<Material> = mats.gravel_trail.clone().upcast();
    let wf_m: Gd<Material> = mats.water_waterfall.clone().upcast();
    let pool_m: Gd<Material> = mats.water_pool.clone().upcast();
    let rim_m: Gd<Material> = mats.gravel_trail.clone().upcast();

    let mut out: Vec<BakedNetworkObject> = [
        ("RiverMain", "river_main", parts.river_main),
        ("RiverBranchNorth", "river_branch_north", parts.river_branch_n),
        ("RiverBranchSouth", "river_branch_south", parts.river_branch_s),
        ("WaterfallWest", "waterfall_west", parts.waterfall_west),
        ("WaterfallEast", "waterfall_east", parts.waterfall_east),
        ("RidgeCascade", "ridge_cascade", parts.ridge_cascade),
    ]
    .into_iter()
    .filter_map(|(name, slug, stream)| {
        build_stream_object(name, slug, stream, &river_m, &bed_m, &wf_m, &pool_m)
    })
    .collect();

    for pond in build_pond_parts(map) {
        if let Some(obj) = build_pond_object(pond, &pool_m, &rim_m) {
            out.push(obj);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_cw_and_finite(buf: &MeshBuffer, label: &str) {
        assert!(!buf.is_empty(), "{label} should not be empty");
        assert_eq!(buf.indices.len() % 3, 0, "{label}: bad index count");
        for (i, p) in buf.positions.iter().enumerate() {
            assert!(
                p[0].is_finite() && p[1].is_finite() && p[2].is_finite(),
                "{label}: non-finite vertex {i}: {p:?}"
            );
        }
        for (i, uv) in buf.uvs.iter().enumerate() {
            assert!(uv[0].is_finite() && uv[1].is_finite(), "{label}: non-finite UV {i}: {uv:?}");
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
    fn river_streams_flow_monotonically_downhill_with_cw_waterfalls_and_pools() {
        let map = IslandMap::new();
        let bufs = build_river_network_buffers(&map);
        assert_eq!(bufs.stream_profiles.len(), 6);
        for (name, ys) in &bufs.stream_profiles {
            assert!(ys.len() >= 2, "{name} has too few samples");
            for w in ys.windows(2) {
                assert!(
                    w[1] <= w[0] + 1e-4,
                    "stream '{name}' climbed uphill: {} -> {}",
                    w[0],
                    w[1]
                );
            }
        }
        assert_cw_and_finite(&bufs.rivers, "rivers");
        assert_cw_and_finite(&bufs.waterfalls, "waterfalls");
        assert_cw_and_finite(&bufs.pools, "pools");

        // Waterfall UVs must span top crest (0.0) to bottom plunge base (1.0) across at least 3 drops.
        let min_sheet_tris = 3 * 2 * WATERFALL_SHEET_COLS * WATERFALL_SHEET_ROWS;
        assert!(
            bufs.waterfalls.triangle_count() >= min_sheet_tris,
            "expected >= {min_sheet_tris} waterfall tris, got {}",
            bufs.waterfalls.triangle_count()
        );
        let min_v = bufs.waterfalls.uvs.iter().map(|u| u[1]).fold(f32::INFINITY, f32::min);
        let max_v = bufs.waterfalls.uvs.iter().map(|u| u[1]).fold(f32::NEG_INFINITY, f32::max);
        assert!(min_v <= 0.001 && max_v >= 0.999, "waterfall UV.y span={min_v}..{max_v}");
    }

    #[test]
    fn river_parts_split_distinct_streams_and_waterfalls() {
        let map = IslandMap::new();
        let parts = build_river_network_parts(&map);
        assert!(!parts.river_main.stream_sections.is_empty());
        assert!(!parts.river_branch_n.stream_sections.is_empty());
        assert!(!parts.river_branch_s.stream_sections.is_empty());
        assert!(
            !parts.waterfall_west.stream_sections.is_empty()
                && !parts.waterfall_west.plunge_pools.is_empty()
        );
        assert!(
            !parts.waterfall_east.stream_sections.is_empty()
                && !parts.waterfall_east.plunge_pools.is_empty()
        );
        assert!(!parts.ridge_cascade.stream_sections.is_empty());
        assert!(
            parts.waterfall_west.falls_sheets.len() >= 2
                && parts.waterfall_west.plunge_pools.len() >= 2,
            "waterfall_west expected >=2 falls_sheets and plunge_pools, got {} / {}",
            parts.waterfall_west.falls_sheets.len(),
            parts.waterfall_west.plunge_pools.len()
        );
        assert!(
            parts.waterfall_east.falls_sheets.len() >= 2
                && parts.waterfall_east.plunge_pools.len() >= 2,
            "waterfall_east expected >=2 falls_sheets and plunge_pools, got {} / {}",
            parts.waterfall_east.falls_sheets.len(),
            parts.waterfall_east.plunge_pools.len()
        );
    }

    #[test]
    fn river_stream_sections_have_bounded_xz_extent_and_monotonic_seams() {
        const MAX_SECTION_XZ_M: f32 = 160.0;
        let map = IslandMap::new();
        let parts = build_river_network_parts(&map);
        for (name, p) in [
            ("river_main", &parts.river_main),
            ("river_branch_n", &parts.river_branch_n),
            ("river_branch_s", &parts.river_branch_s),
            ("waterfall_west", &parts.waterfall_west),
            ("waterfall_east", &parts.waterfall_east),
            ("ridge_cascade", &parts.ridge_cascade),
        ] {
            for (i, sec) in p.stream_sections.iter().enumerate() {
                let (min, max) = sec.aabb().expect("stream section non-empty");
                let w = max[0] - min[0];
                let d = max[2] - min[2];
                assert!(
                    w <= MAX_SECTION_XZ_M && d <= MAX_SECTION_XZ_M,
                    "{name}.stream[{i}]: XZ extent ({w:.1} x {d:.1} m) exceeds {MAX_SECTION_XZ_M:.1} m"
                );
            }
            for (i, sheet) in p.falls_sheets.iter().enumerate() {
                let (min, max) = sheet.aabb().expect("falls sheet non-empty");
                let w = max[0] - min[0];
                let d = max[2] - min[2];
                assert!(
                    w <= MAX_SECTION_XZ_M && d <= MAX_SECTION_XZ_M,
                    "{name}.falls_sheet[{i}]: XZ extent ({w:.1} x {d:.1} m) exceeds {MAX_SECTION_XZ_M:.1} m"
                );
            }
            for (i, pool) in p.plunge_pools.iter().enumerate() {
                let (min, max) = pool.aabb().expect("plunge pool non-empty");
                let w = max[0] - min[0];
                let d = max[2] - min[2];
                assert!(
                    w <= MAX_SECTION_XZ_M && d <= MAX_SECTION_XZ_M,
                    "{name}.plunge_pool[{i}]: XZ extent ({w:.1} x {d:.1} m) exceeds {MAX_SECTION_XZ_M:.1} m"
                );
            }
            // Adjacent sections on contiguous river shelves share exact boundary coordinates and UV.y.
            for pair in p.stream_sections.windows(2) {
                let prev = &pair[0];
                let next = &pair[1];
                let prev_end = prev.positions.len();
                let prev_l = prev.positions[prev_end - 2];
                let prev_r = prev.positions[prev_end - 1];
                let next_l = next.positions[0];
                let next_r = next.positions[1];
                let gap = (prev_l[0] - next_l[0]).hypot(prev_l[2] - next_l[2]);
                let is_waterfall = matches!(name, "waterfall_west" | "waterfall_east" | "ridge_cascade");
                if is_waterfall && gap > 1.0 {
                    // Waterfall plunge sheet spans this shelf break; verify downhill monotonicity across the drop.
                    assert!(
                        next_l[1] <= prev_l[1] + 1e-4,
                        "{name}: waterfall shelf climbed across drop"
                    );
                    continue;
                }
                for k in 0..3 {
                    assert!(
                        (prev_l[k] - next_l[k]).abs() < 1e-5
                            && (prev_r[k] - next_r[k]).abs() < 1e-5,
                        "{name}: seam gap between stream sections"
                    );
                }
                let prev_v = prev.uvs[prev_end - 1][1];
                let next_v = next.uvs[0][1];
                assert!(
                    (prev_v - next_v).abs() < 1e-5,
                    "{name}: UV.y discontinuity across seam ({prev_v} vs {next_v})"
                );
                // Elevation along each section must stay non-increasing downstream.
                let prev_start_y = prev.positions[0][1];
                let prev_end_y = prev_l[1];
                let next_end_y = next.positions[next.positions.len() - 2][1];
                assert!(
                    prev_end_y <= prev_start_y + 1e-4 && next_end_y <= next_l[1] + 1e-4,
                    "{name}: stream climbed across section seam"
                );
            }
        }
        // Verify waterfall streams do not emit rigid ocean-level bars jutting into the SW cove.
        for (name, p) in [
            ("waterfall_west", &parts.waterfall_west),
            ("waterfall_east", &parts.waterfall_east),
        ] {
            for sec in &p.stream_sections {
                for v in &sec.positions {
                    assert!(
                        v[1] > WATERFALL_COVE_CUTOFF_Y_M || map.is_land(v[0], v[2]),
                        "{name}: stream bar vertex ({:.1},{:.1},{:.2}) juts out over SW cove ocean",
                        v[0],
                        v[2],
                        v[1]
                    );
                }
            }
        }
    }

    #[test]
    fn ponds_emit_cw_bounded_oval_sheets_and_bank_rims() {
        const MAX_POND_XZ_M: f32 = 160.0;
        let map = IslandMap::new();
        let ponds = build_pond_parts(&map);
        assert_eq!(ponds.len(), map.ponds.len());
        assert_eq!(ponds.len(), 3);
        let slugs: Vec<&str> = ponds.iter().map(|p| p.slug).collect();
        assert_eq!(
            slugs,
            vec![
                "frontier_alpine_tarn",
                "suburban_north_pond",
                "suburban_central_park_pond",
            ]
        );
        for (spec, p) in map.ponds.iter().zip(ponds.iter()) {
            assert_cw_and_finite(&p.water_sheet, &format!("{}.water", p.slug));
            assert_cw_and_finite(&p.bank_rim, &format!("{}.rim", p.slug));
            for v in &p.water_sheet.positions {
                assert!(
                    (v[1] - spec.water_y_m).abs() < 1e-4,
                    "{}: water vertex y={} != {}",
                    p.slug,
                    v[1],
                    spec.water_y_m
                );
            }
            for (label, buf) in [("water", &p.water_sheet), ("rim", &p.bank_rim)] {
                let (min, max) = buf.aabb().expect("pond buffer non-empty");
                let w = max[0] - min[0];
                let d = max[2] - min[2];
                assert!(
                    w <= MAX_POND_XZ_M && d <= MAX_POND_XZ_M,
                    "{}.{label}: XZ extent ({w:.1} x {d:.1} m) exceeds {MAX_POND_XZ_M:.1} m",
                    p.slug
                );
            }
        }
    }
}
