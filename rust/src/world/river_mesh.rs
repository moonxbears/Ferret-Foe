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

use crate::world::map::coastline::smoothstep;
use crate::world::map::hydrology::{
    POND_MESH_TUCK_EXTRA_M, STREAM_RESAMPLE_STEP_M, StreamId, pond_radius_scale, pond_shape_phase,
    resample_stream_3d, stream_half_widths_at,
};
use crate::world::map::{IslandMap, PondSpec, SEA_LEVEL, lerp};
use crate::world::materials::MaterialPalette;
use crate::world::mesh_batch::{MeshBuffer, combined_aabb_center};
use crate::world::road_mesh::{BakedNetworkObject, sample_terrain_mesh_y};
use godot::builtin::Vector3;
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::{Material, MeshInstance3D, Node3D};
use godot::obj::NewAlloc;
use godot::prelude::Gd;

/// Maximum arc length for modular river and waterfall stream sections in meters.
pub const RIVER_SECTION_LEN_M: f32 = 120.0;
/// Match `water.gdshader`'s river world-scale (`uv_scale = wave_scale * 14.0 = 0.12 * 14.0`).
const RIVER_UV_METERS_PER_UNIT: f32 = 14.0;
const RIVER_STREAM_VIS_RANGE_END_M: f32 = 650.0;
const WATERFALL_SHEET_VIS_RANGE_END_M: f32 = 1400.0;
const PLUNGE_POOL_VIS_RANGE_END_M: f32 = 650.0;

const WATERFALL_SHEET_COLS: usize = 6;
const WATERFALL_SHEET_ROWS: usize = 14;
const POOL_SEGS: usize = 24;
const POOL_MID_RING_SCALE: f32 = 0.58;

/// Standalone inland pond oval mesh and pebble rim geometry constants.
const POND_SEGS: usize = 32;
const POND_WATER_MID_SCALE: f32 = 0.62;
const POND_RIM_INNER_SCALE: f32 = 0.88;
const POND_RIM_OUTER_SCALE: f32 = 1.12;
const POND_RIM_INNER_DROP_M: f32 = 0.36;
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
struct StreamEmitSpec<'a> {
    id: StreamId,
    pts: &'a [[f32; 2]],
    ys: &'a [f32],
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

fn push_cw_quad_up_smooth(
    buf: &mut MeshBuffer,
    l0: [f32; 3],
    r0: [f32; 3],
    l1: [f32; 3],
    r1: [f32; 3],
    n0: [f32; 3],
    n1: [f32; 3],
    uv_l0: [f32; 2],
    uv_r0: [f32; 2],
    uv_l1: [f32; 2],
    uv_r1: [f32; 2],
) {
    let base = buf.positions.len() as i32;
    buf.positions.extend_from_slice(&[l0, r0, l1, r1]);
    buf.normals.extend_from_slice(&[n0, n0, n1, n1]);
    buf.uvs.extend_from_slice(&[uv_l0, uv_r0, uv_l1, uv_r1]);
    buf.indices
        .extend_from_slice(&[base, base + 2, base + 3, base, base + 3, base + 1]);
}

/// Extra margin keeping shelf stream ribbons clear of open cove ocean beyond cliff plunge bases.
const WATERFALL_COVE_CUTOFF_Y_M: f32 = SEA_LEVEL + 0.45;
/// Gentle cliff clearance so curved waterfall sheets pour cleanly over rock brows without poking rock.
const WATERFALL_CLIFF_CLEARANCE_M: f32 = 0.45;
const WATERFALL_CLIFF_PUSH_MAX_M: f32 = 2.80;
/// Upstream overlap anchoring the waterfall sheet's `v=0` fade-in seamlessly inside the shelf ribbon.
const WATERFALL_TOP_OVERLAP_M: f32 = 3.2;
/// Final vertical tuck distance so tributaries enter receiving streams without a raised step edge.
const TRIBUTARY_CONFLUENCE_TUCK_M: f32 = 0.03;

fn emit_stream_parts(map: &IslandMap, spec: StreamEmitSpec<'_>) -> StreamParts {
    let mut out = StreamParts::default();
    let (pts, ys, arcs) = resample_stream_3d(spec.pts, spec.ys, STREAM_RESAMPLE_STEP_M);
    let n = pts.len();
    if n < 2 {
        return out;
    }
    out.profile = ys;
    let total_len = arcs.last().copied().unwrap_or(1.0).max(1.0);

    let mut rights = Vec::with_capacity(n);
    for i in 0..n {
        let prev = pts[i.saturating_sub(1)];
        let next = pts[(i + 1).min(n - 1)];
        let dx = next[0] - prev[0];
        let dz = next[2] - prev[2];
        let len = dx.hypot(dz).max(1e-4);
        rights.push([-dz / len, dx / len]);
    }

    // Skip stream segments covered by canonical waterfall plunge drops or extending into open SW cove.
    let mut skip_seg = vec![false; n - 1];
    let stream_drops: Vec<_> = map
        .hydrology
        .drops
        .iter()
        .filter(|d| d.stream_id == spec.id)
        .copied()
        .collect();
    for drop in &stream_drops {
        for i in 0..n - 1 {
            let mid_arc = (arcs[i] + arcs[i + 1]) * 0.5;
            if mid_arc >= drop.start_arc_m - 0.1 && mid_arc <= drop.end_arc_m + 0.1 {
                skip_seg[i] = true;
            }
            if drop.reaches_ocean && mid_arc >= drop.end_arc_m - 0.1 {
                skip_seg[i] = true;
            }
        }
    }
    if spec.id.is_waterfall_source() {
        for i in 0..n - 1 {
            if skip_seg[i] {
                continue;
            }
            let p0 = pts[i];
            let p1 = pts[i + 1];
            if p0[1].min(p1[1]) > WATERFALL_COVE_CUTOFF_Y_M {
                continue;
            }
            let frac0 = (arcs[i] / total_len).clamp(0.0, 1.0);
            let frac1 = (arcs[i + 1] / total_len).clamp(0.0, 1.0);
            let (_, hw0) = stream_half_widths_at(spec.id, frac0);
            let (_, hw1) = stream_half_widths_at(spec.id, frac1);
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

    // Precompute smooth C1-continuous per-station normals so consecutive quads share identical
    // boundary normals with zero horizontal Fresnel shading stripes across bends or slope changes.
    let mut station_normals = vec![[0.0_f32, 1.0_f32, 0.0_f32]; n];
    for i in 0..n {
        let p_prev = if i > 0 && !skip_seg[i - 1] { pts[i - 1] } else { pts[i] };
        let p_next = if i + 1 < n && !skip_seg[i] { pts[i + 1] } else { pts[i] };
        let fwd = [p_next[0] - p_prev[0], p_next[1] - p_prev[1], p_next[2] - p_prev[2]];
        let right = [rights[i][0], 0.0, rights[i][1]];
        let n_raw = normalize3(cross3(right, fwd));
        station_normals[i] = if n_raw[1] > 0.1 { n_raw } else { [0.0, 1.0, 0.0] };
    }
    for _ in 0..4 {
        let prev_n = station_normals.clone();
        for i in 0..n {
            let has_prev = i > 0 && !skip_seg[i - 1];
            let has_next = i + 1 < n && !skip_seg[i];
            let (mut sx, mut sy, mut sz) = (prev_n[i][0] * 0.50, prev_n[i][1] * 0.50, prev_n[i][2] * 0.50);
            if has_prev {
                sx += prev_n[i - 1][0] * 0.25;
                sy += prev_n[i - 1][1] * 0.25;
                sz += prev_n[i - 1][2] * 0.25;
            } else {
                sx += prev_n[i][0] * 0.25;
                sy += prev_n[i][1] * 0.25;
                sz += prev_n[i][2] * 0.25;
            }
            if has_next {
                sx += prev_n[i + 1][0] * 0.25;
                sy += prev_n[i + 1][1] * 0.25;
                sz += prev_n[i + 1][2] * 0.25;
            } else {
                sx += prev_n[i][0] * 0.25;
                sy += prev_n[i][1] * 0.25;
                sz += prev_n[i][2] * 0.25;
            }
            station_normals[i] = normalize3([sx, sy, sz]);
        }
    }
    // Blend tributary confluence tails smoothly toward horizontal river_main normal `(0, 1, 0)`
    // so Fresnel sky reflections merge invisibly across the Y-confluence and RidgeCascade mouth.
    if !spec.id.is_main() && !spec.id.has_ocean_outlet() {
        let blend_count = 5.min(n);
        for k in 0..blend_count {
            let idx = n - 1 - k;
            let w = 1.0 - (k as f32 / blend_count as f32);
            let s = w * w * (3.0 - 2.0 * w);
            let cur = station_normals[idx];
            station_normals[idx] = normalize3([lerp(cur[0], 0.0, s), lerp(cur[1], 1.0, s), lerp(cur[2], 0.0, s)]);
        }
    }

    let mut current = MeshBuffer::new();
    let mut section_start_arc = arcs[0];
    let flush = |current: &mut MeshBuffer, out: &mut StreamParts| {
        if !current.is_empty() {
            out.stream_sections.push(std::mem::take(current));
        }
    };

    for i in 0..n - 1 {
        if skip_seg[i] {
            flush(&mut current, &mut out);
            section_start_arc = arcs[i + 1];
            continue;
        }
        if !current.is_empty() && arcs[i + 1] - section_start_arc > RIVER_SECTION_LEN_M {
            flush(&mut current, &mut out);
            section_start_arc = arcs[i];
        } else if current.is_empty() {
            section_start_arc = arcs[i];
        }
        let p0 = pts[i];
        let p1 = pts[i + 1];
        let frac0 = (arcs[i] / total_len).clamp(0.0, 1.0);
        let frac1 = (arcs[i + 1] / total_len).clamp(0.0, 1.0);
        let (_, hw0) = stream_half_widths_at(spec.id, frac0);
        let (_, hw1) = stream_half_widths_at(spec.id, frac1);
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
        push_cw_quad_up_smooth(
            &mut current,
            l0,
            r0,
            l1,
            r1,
            station_normals[i],
            station_normals[i + 1],
            [u_l0, v0],
            [u_r0, v0],
            [u_l1, v1],
            [u_r1, v1],
        );
    }
    flush(&mut current, &mut out);

    // Emit waterfall plunge sheets & plunge pools directly from canonical `map.hydrology`.
    for drop in &stream_drops {
        let mut sheet = MeshBuffer::new();
        emit_plunge_sheet(map, &mut sheet, drop.top, drop.bot, drop.fwd_xz, drop.half_width_m);
        if !sheet.is_empty() {
            out.falls_sheets.push(sheet);
        }
    }
    for pool in map.hydrology.plunge_pools.iter().filter(|p| p.stream_id == spec.id) {
        let mut buf = MeshBuffer::new();
        emit_plunge_pool(&mut buf, pool.cx, pool.water_y_m, pool.cz, pool.mesh_radius_m);
        if !buf.is_empty() {
            out.plunge_pools.push(buf);
        }
    }
    out
}

/// Emit a cliff-hugging curved waterfall plunge sheet with `UV.y = 0` (top crest) -> `1` (bottom base),
/// overlapping the upstream shelf lip smoothly and clearing left/center/right sculpted rock brows.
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
    // Overlap the sheet's `v=0` fade-in upstream into the flat shelf ribbon so zero rock gap shows at the crest.
    let start_top = [
        top[0] - fwd_xz[0] * WATERFALL_TOP_OVERLAP_M,
        top[1] + 0.03,
        top[2] - fwd_xz[1] * WATERFALL_TOP_OVERLAP_M,
    ];
    let drop_h = (start_top[1] - bot[1]).max(1.0);
    let bulge_m = (drop_h * 0.045).clamp(0.55, 1.35);

    // Pass 1: Compute terrain-clearing centerline curve across all rows (horizontal pour over brow -> gravity drop).
    let mut row_centers: Vec<[f32; 3]> = Vec::with_capacity(WATERFALL_SHEET_ROWS + 1);
    let mut row_flares: Vec<f32> = Vec::with_capacity(WATERFALL_SHEET_ROWS + 1);
    let mut prev_s = -1.0e6_f32;
    let mut prev_y = f32::INFINITY;
    for r in 0..=WATERFALL_SHEET_ROWS {
        let v = r as f32 / WATERFALL_SHEET_ROWS as f32;
        let flare = lerp(1.02, 1.16, v);
        // Pour horizontally out over the brow before accelerating downward so rock shelves never poke through.
        let arch = v.powf(0.72);
        let bulge = (v * std::f32::consts::PI).sin() * bulge_m;
        let base_cx = lerp(start_top[0], bot[0], arch) + fwd_xz[0] * bulge;
        let base_cz = lerp(start_top[2], bot[2], arch) + fwd_xz[1] * bulge;
        let mut cy = lerp(start_top[1], bot[1], v.powf(1.85));
        let mut extra_push = 0.0_f32;
        if r > 0 && r < WATERFALL_SHEET_ROWS {
            // Probe left/center/right inside the carved cliff chute (keeping clear of raised side banks).
            let mut max_terr_y = f32::NEG_INFINITY;
            for lat_frac in [-0.55_f32, 0.0, 0.55] {
                let across = lat_frac * half_width_m * flare;
                let ty = sample_terrain_mesh_y(map, base_cx + sx * across, base_cz + sz * across);
                if ty > max_terr_y {
                    max_terr_y = ty;
                }
            }
            let target_y = max_terr_y + WATERFALL_CLIFF_CLEARANCE_M;
            if target_y > cy {
                let deficit = target_y - cy;
                // Lift over the flat upper brow (`v < 0.56`) and push forward along the steep cliff face.
                let brow_w = 1.0 - smoothstep(0.12, 0.56, v);
                let face_w = 1.0 - brow_w * 0.60;
                cy += (deficit * brow_w).min(3.6);
                extra_push = (deficit * face_w).clamp(0.0, WATERFALL_CLIFF_PUSH_MAX_M);
            }
        }
        let mut cx = base_cx + fwd_xz[0] * extra_push;
        let mut cz = base_cz + fwd_xz[1] * extra_push;
        // Enforce strictly monotonic forward & downward progression so zero sheet triangles ever fold.
        let cur_s = (cx - start_top[0]) * fwd_xz[0] + (cz - start_top[2]) * fwd_xz[1];
        if r > 0 && cur_s < prev_s + 0.08 {
            let nudge = (prev_s + 0.08) - cur_s;
            cx += fwd_xz[0] * nudge;
            cz += fwd_xz[1] * nudge;
            prev_s += 0.08;
        } else {
            prev_s = cur_s;
        }
        if r > 0 && r < WATERFALL_SHEET_ROWS {
            cy = cy.min(prev_y - 0.02).max(bot[1] + 0.02);
        }
        prev_y = cy;
        row_centers.push([cx, cy, cz]);
        row_flares.push(flare);
    }

    // Pass 2: Emit vertices with smooth outward normals derived directly from row tangents
    // (rotates smoothly from upward `(0,1,0)` at the pouring crest lip to `+fwd` down the curtain).
    let mut grid = Vec::with_capacity((WATERFALL_SHEET_ROWS + 1) * (WATERFALL_SHEET_COLS + 1));
    let side_vec = [sx, 0.0, sz];
    for r in 0..=WATERFALL_SHEET_ROWS {
        let v = r as f32 / WATERFALL_SHEET_ROWS as f32;
        let c_prev = row_centers[r.saturating_sub(1)];
        let c_next = row_centers[(r + 1).min(WATERFALL_SHEET_ROWS)];
        let tangent_down = [
            c_next[0] - c_prev[0],
            c_next[1] - c_prev[1],
            c_next[2] - c_prev[2],
        ];
        let n = normalize3(cross3(tangent_down, side_vec));
        let [cx, cy, cz] = row_centers[r];
        let flare = row_flares[r];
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
            // Godot CW outward facing +fwd: (t0, t1, b1) and (t0, b1, b0).
            buf.indices.extend_from_slice(&[t0, t1, b1, t0, b1, b0]);
        }
    }
}

fn emit_plunge_pool(buf: &mut MeshBuffer, cx: f32, y: f32, cz: f32, radius_m: f32) {
    let center_idx = buf.positions.len() as i32;
    buf.positions.push([cx, y, cz]);
    buf.normals.push([0.0, 1.0, 0.0]);
    buf.uvs.push([0.5, 0.5]);

    let mut mid_ring = Vec::with_capacity(POOL_SEGS + 1);
    let mut out_ring = Vec::with_capacity(POOL_SEGS + 1);
    for k in 0..=POOL_SEGS {
        let ang = (k % POOL_SEGS) as f32 / POOL_SEGS as f32 * std::f32::consts::TAU;
        let (sa, ca) = ang.sin_cos();
        let mr = radius_m * POOL_MID_RING_SCALE;
        let mi = buf.positions.len() as i32;
        buf.positions.push([cx + ca * mr, y, cz + sa * mr]);
        buf.normals.push([0.0, 1.0, 0.0]);
        buf.uvs.push([0.5 + ca * 0.5 * POOL_MID_RING_SCALE, 0.5 + sa * 0.5 * POOL_MID_RING_SCALE]);
        mid_ring.push(mi);

        let oi = buf.positions.len() as i32;
        buf.positions.push([cx + ca * radius_m, y, cz + sa * radius_m]);
        buf.normals.push([0.0, 1.0, 0.0]);
        buf.uvs.push([0.5 + ca * 0.5, 0.5 + sa * 0.5]);
        out_ring.push(oi);
    }
    for k in 0..POOL_SEGS {
        // Increasing angle in XZ gives CW upward triangles.
        buf.indices.extend_from_slice(&[center_idx, mid_ring[k], mid_ring[k + 1]]);
        buf.indices.extend_from_slice(&[mid_ring[k], out_ring[k], out_ring[k + 1]]);
        buf.indices.extend_from_slice(&[mid_ring[k], out_ring[k + 1], mid_ring[k + 1]]);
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
        StreamEmitSpec {
            id: StreamId::RiverMain,
            pts: &map.river_main,
            ys: &map.river_main_y,
        },
    );
    let main_start_y = map.river_main_y.first().copied().unwrap_or(SEA_LEVEL);
    let river_branch_n_y: Vec<f32> = tuck_tributary_end(&map.river_branch_n_y, main_start_y);
    let river_branch_s_y: Vec<f32> = tuck_tributary_end(&map.river_branch_s_y, main_start_y);
    let river_branch_n = emit_stream_parts(
        map,
        StreamEmitSpec {
            id: StreamId::RiverBranchNorth,
            pts: &map.river_branch_n,
            ys: &river_branch_n_y,
        },
    );
    let river_branch_s = emit_stream_parts(
        map,
        StreamEmitSpec {
            id: StreamId::RiverBranchSouth,
            pts: &map.river_branch_s,
            ys: &river_branch_s_y,
        },
    );
    let waterfall_west = emit_stream_parts(
        map,
        StreamEmitSpec {
            id: StreamId::WaterfallWest,
            pts: &map.waterfall_west,
            ys: &map.waterfall_west_y,
        },
    );
    let waterfall_east = emit_stream_parts(
        map,
        StreamEmitSpec {
            id: StreamId::WaterfallEast,
            pts: &map.waterfall_east,
            ys: &map.waterfall_east_y,
        },
    );
    let rc_end_y = map.ridge_cascade_y.last().copied().unwrap_or(main_start_y);
    let ridge_cascade_y = tuck_tributary_end(&map.ridge_cascade_y, rc_end_y);
    let ridge_cascade = emit_stream_parts(
        map,
        StreamEmitSpec {
            id: StreamId::RidgeCascade,
            pts: &map.ridge_cascade,
            ys: &ridge_cascade_y,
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
    wf_m: &Gd<Material>,
    pool_m: &Gd<Material>,
) -> Option<BakedNetworkObject> {
    let mut refs: Vec<&MeshBuffer> = parts.stream_sections.iter().collect();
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
    let phase = pond_shape_phase(spec);
    let mut water_sheet = MeshBuffer::new();
    let mut bank_rim = MeshBuffer::new();

    // Softly rounded 2-ring oval water surface sheet at `spec.water_y_m` (Godot CW upward),
    // with outer ring tucked `POND_MESH_TUCK_EXTRA_M` solidly inside the carved dry bank rim.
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
        let dir_r_m = (ca * spec.rx_m).hypot(sa * spec.rz_m) * shape;
        let outer_scale = 1.0 + POND_MESH_TUCK_EXTRA_M / dir_r_m.max(1.0);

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

        let ox = ca * spec.rx_m * shape * outer_scale;
        let oz = sa * spec.rz_m * shape * outer_scale;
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

    // Subtle gravel/pebble shoreline rim hugging the baked 6.25 m terrain triangles cleanly.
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

        let inner_g = sample_terrain_mesh_y(map, ix, iz);
        let outer_g = sample_terrain_mesh_y(map, ox, oz);
        let inner_y = (spec.water_y_m - POND_RIM_INNER_DROP_M).max(inner_g + POND_RIM_FLOOR_CLEAR_M);
        let outer_y = outer_g + POND_RIM_OUTER_LIFT_M;

        let v = rim_arc / POND_RIM_UV_METERS_PER_UNIT;
        rim_inner.push(([ix, inner_y, iz], [0.0, v]));
        rim_outer.push(([ox, outer_y, oz], [1.0, v]));
    }
    let mut quad_normals = Vec::with_capacity(POND_SEGS);
    for k in 0..POND_SEGS {
        let (o0, _) = rim_outer[k];
        let (i1, _) = rim_inner[k + 1];
        let (o1, _) = rim_outer[k + 1];
        let e1 = [o1[0] - o0[0], o1[1] - o0[1], o1[2] - o0[2]];
        let e2 = [i1[0] - o0[0], i1[1] - o0[1], i1[2] - o0[2]];
        quad_normals.push(normalize3(cross3(e2, e1)));
    }
    let mut ring_normals = Vec::with_capacity(POND_SEGS + 1);
    for k in 0..=POND_SEGS {
        let prev = quad_normals[(k + POND_SEGS - 1) % POND_SEGS];
        let next = quad_normals[k % POND_SEGS];
        ring_normals.push(normalize3([prev[0] + next[0], prev[1] + next[1], prev[2] + next[2]]));
    }
    for k in 0..POND_SEGS {
        let (i0, uvi0) = rim_inner[k];
        let (o0, uvo0) = rim_outer[k];
        let (i1, uvi1) = rim_inner[k + 1];
        let (o1, uvo1) = rim_outer[k + 1];
        push_cw_quad_up_smooth(
            &mut bank_rim,
            o0,
            i0,
            o1,
            i1,
            ring_normals[k],
            ring_normals[k + 1],
            uvo0,
            uvi0,
            uvo1,
            uvi1,
        );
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
        build_stream_object(name, slug, stream, &river_m, &wf_m, &pool_m)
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
                // Consecutive quads inside a section share exact smooth boundary normals (zero Fresnel stripes).
                for q in sec.normals.chunks_exact(4).collect::<Vec<_>>().windows(2) {
                    let n_end = q[0][2];
                    let n_start = q[1][0];
                    let ndot = n_end[0] * n_start[0] + n_end[1] * n_start[1] + n_end[2] * n_start[2];
                    assert!(
                        ndot > 0.9999,
                        "{name}.stream[{i}]: flat normal step between adjacent quads (dot={ndot:.5})"
                    );
                }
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
                let prev_n = prev.normals[prev_end - 1];
                let next_n = next.normals[0];
                let ndot = prev_n[0] * next_n[0] + prev_n[1] * next_n[1] + prev_n[2] * next_n[2];
                assert!(
                    ndot > 0.9999,
                    "{name}: normal seam discontinuity across stream sections (dot={ndot:.5})"
                );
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

    fn tri_bary_y_xz(a: [f32; 3], b: [f32; 3], c: [f32; 3], wx: f32, wz: f32) -> Option<f32> {
        let v0x = b[0] - a[0];
        let v0z = b[2] - a[2];
        let v1x = c[0] - a[0];
        let v1z = c[2] - a[2];
        let det = v0x * v1z - v1x * v0z;
        if det.abs() < 1.0e-5 {
            return None;
        }
        let px = wx - a[0];
        let pz = wz - a[2];
        let u = (px * v1z - v1x * pz) / det;
        let v = (v0x * pz - px * v0z) / det;
        let w = 1.0 - u - v;
        if u >= -0.02 && v >= -0.02 && w >= -0.02 {
            Some(w * a[1] + u * b[1] + v * c[1])
        } else {
            None
        }
    }

    #[test]
    fn all_water_bodies_are_strictly_contained_below_baked_terrain_banks() {
        use crate::world::map::WaterBodyKind;

        let map = IslandMap::new();
        let parts = build_river_network_parts(&map);
        let ponds = build_pond_parts(&map);

        // Index every water surface triangle so junction/confluence/spillway vertices can be recognized.
        struct WaterTri {
            body: &'static str,
            mesh_idx: usize,
            is_stream: bool,
            a: [f32; 3],
            b: [f32; 3],
            c: [f32; 3],
            aabb: [f32; 4],
        }
        let mut all_tris: Vec<WaterTri> = Vec::new();
        let mut push_buf = |body: &'static str, mesh_idx: usize, is_stream: bool, buf: &MeshBuffer| {
            for tri in buf.indices.chunks_exact(3) {
                let a = buf.positions[tri[0] as usize];
                let b = buf.positions[tri[1] as usize];
                let c = buf.positions[tri[2] as usize];
                all_tris.push(WaterTri {
                    body,
                    mesh_idx,
                    is_stream,
                    a,
                    b,
                    c,
                    aabb: [
                        a[0].min(b[0]).min(c[0]) - 0.5,
                        a[0].max(b[0]).max(c[0]) + 0.5,
                        a[2].min(b[2]).min(c[2]) - 0.5,
                        a[2].max(b[2]).max(c[2]) + 0.5,
                    ],
                });
            }
        };

        let streams: [(&'static str, &StreamParts); 6] = [
            ("river_main", &parts.river_main),
            ("river_branch_n", &parts.river_branch_n),
            ("river_branch_s", &parts.river_branch_s),
            ("waterfall_west", &parts.waterfall_west),
            ("waterfall_east", &parts.waterfall_east),
            ("ridge_cascade", &parts.ridge_cascade),
        ];
        for (name, p) in streams {
            for (i, sec) in p.stream_sections.iter().enumerate() {
                push_buf(name, i, true, sec);
            }
            for (i, pool) in p.plunge_pools.iter().enumerate() {
                push_buf(name, 100 + i, false, pool);
            }
        }
        for pond in &ponds {
            push_buf(pond.slug, 200, false, &pond.water_sheet);
        }

        let covered_by_flush_water = |src_body: &'static str, src_idx: usize, src_is_stream: bool, p: [f32; 3]| -> bool {
            for t in &all_tris {
                if t.body == src_body && t.mesh_idx == src_idx {
                    continue;
                }
                if t.body == src_body && t.is_stream && src_is_stream {
                    continue;
                }
                if p[0] < t.aabb[0] || p[0] > t.aabb[1] || p[2] < t.aabb[2] || p[2] > t.aabb[3] {
                    continue;
                }
                if let Some(oy) = tri_bary_y_xz(t.a, t.b, t.c, p[0], p[2])
                    && (oy - p[1]).abs() <= 0.45
                {
                    return true;
                }
            }
            false
        };

        let mut failures: Vec<String> = Vec::new();
        const MAX_EDGE_OVERHANG_M: f32 = 0.05;
        const OCEAN_MOUTH_Y_M: f32 = 0.35;

        // 1. Check all 6 streams: outer edges tucked inside baked 6.25 m terrain + recessed centerlines.
        for (name, p) in streams {
            for (si, sec) in p.stream_sections.iter().enumerate() {
                for &v in &sec.positions {
                    let mesh_y = sample_terrain_mesh_y(&map, v[0], v[2]);
                    if v[1] <= OCEAN_MOUTH_Y_M && mesh_y <= SEA_LEVEL + 0.05 {
                        continue;
                    }
                    let over = v[1] - mesh_y;
                    if over > MAX_EDGE_OVERHANG_M && !covered_by_flush_water(name, si, true, v) {
                        failures.push(format!(
                            "{name}.StreamSeg_{:02}: edge overhang {over:+.2}m at ({:.1},{:.1}) wy={:.2} mesh_y={mesh_y:.2} raw_h={:.2}",
                            si + 1, v[0], v[2], v[1], map.height(v[0], v[2])
                        ));
                    }
                }
                for q in sec.positions.chunks_exact(4) {
                    let cx = (q[0][0] + q[1][0] + q[2][0] + q[3][0]) * 0.25;
                    let cy = (q[0][1] + q[1][1] + q[2][1] + q[3][1]) * 0.25;
                    let cz = (q[0][2] + q[1][2] + q[2][2] + q[3][2]) * 0.25;
                    let bed_y = sample_terrain_mesh_y(&map, cx, cz);
                    let depth = cy - bed_y;
                    if depth < 0.25 {
                        failures.push(format!(
                            "{name}.StreamSeg_{:02}: shallow/poking bed depth={depth:+.2}m at ({cx:.1},{cz:.1}) wy={cy:.2} bed_y={bed_y:.2}",
                            si + 1
                        ));
                    }
                }
            }
            // Check plunge pools (center depth + outer rim containment).
            for (pi, pool) in p.plunge_pools.iter().enumerate() {
                let pool_y = pool.positions[0][1];
                let cx = pool.positions[0][0];
                let cz = pool.positions[0][2];
                let is_ocean = pool_y <= OCEAN_MOUTH_Y_M;
                if is_ocean {
                    if pool_y > 0.18 {
                        failures.push(format!("{name}.PlungePool_{:02}: ocean pool hovers at y={pool_y:.2}m", pi + 1));
                    }
                } else {
                    let center_y = sample_terrain_mesh_y(&map, cx, cz);
                    if pool_y - center_y < 0.60 {
                        failures.push(format!(
                            "{name}.PlungePool_{:02}: center shallow depth={:.2}m at ({cx:.1},{cz:.1})",
                            pi + 1, pool_y - center_y
                        ));
                    }
                }
                // Outer ring vertices sit at indices `2, 4, ..., 2*(POOL_SEGS+1)` (every odd-offset pair after center).
                for k in 0..POOL_SEGS {
                    let v = pool.positions[2 + k * 2];
                    let mesh_y = sample_terrain_mesh_y(&map, v[0], v[2]);
                    if is_ocean && mesh_y <= SEA_LEVEL + 0.05 {
                        continue;
                    }
                    let over = v[1] - mesh_y;
                    if over > MAX_EDGE_OVERHANG_M && !covered_by_flush_water(name, 100 + pi, false, v) {
                        failures.push(format!(
                            "{name}.PlungePool_{:02}: rim overhang {over:+.2}m at ({:.1},{:.1}) wy={:.2} mesh_y={mesh_y:.2}",
                            pi + 1, v[0], v[2], v[1]
                        ));
                    }
                }
            }
        }

        // 2. Check all 3 ponds: recessed center + outer WaterSheet rim tucked below dry bank.
        for (spec, pond) in map.ponds.iter().zip(ponds.iter()) {
            let center_y = sample_terrain_mesh_y(&map, spec.x, spec.z);
            if spec.water_y_m - center_y < 0.80 {
                failures.push(format!(
                    "{}: pond center too shallow ({:.2}m)",
                    pond.slug,
                    spec.water_y_m - center_y
                ));
            }
            for k in 0..POND_SEGS {
                let v = pond.water_sheet.positions[2 + k * 2];
                let mesh_y = sample_terrain_mesh_y(&map, v[0], v[2]);
                let over = v[1] - mesh_y;
                if over > MAX_EDGE_OVERHANG_M && !covered_by_flush_water(pond.slug, 200, false, v) {
                    failures.push(format!(
                        "{}: pond rim overhang {over:+.2}m at ({:.1},{:.1}) wy={:.2} mesh_y={mesh_y:.2}",
                        pond.slug, v[0], v[2], v[1]
                    ));
                }
            }
        }

        // 3. Check all 3 coastal outlets (RiverMain, WaterfallWest, WaterfallEast) stay open to sea.
        for (name, p) in [
            ("river_main", &parts.river_main),
            ("waterfall_west", &parts.waterfall_west),
            ("waterfall_east", &parts.waterfall_east),
        ] {
            let mut mouth = [0.0_f32, 0.0_f32, f32::NEG_INFINITY];
            for buf in p.stream_sections.iter().chain(p.plunge_pools.iter()) {
                let n = buf.positions.len().max(1) as f32;
                let mut sum = [0.0_f32; 3];
                for v in &buf.positions {
                    sum[0] += v[0];
                    sum[1] += v[1];
                    sum[2] += v[2];
                }
                let cent = [sum[0] / n, sum[1] / n, sum[2] / n];
                if cent[2] > mouth[2] {
                    mouth = cent;
                }
            }
            for s in 0..=16 {
                let zs = mouth[2] + s as f32 * 4.0;
                let ty = sample_terrain_mesh_y(&map, mouth[0], zs);
                if ty > 0.05 {
                    failures.push(format!(
                        "{name}: coastal outlet blocked by berm ty={ty:+.2}m at ({:.1},{zs:.1})",
                        mouth[0]
                    ));
                }
            }
        }

        // 4. Junction continuity & water_surface_at dry-bank / plunge-pool parity.
        let main0 = map.river_main_y[0];
        let bn_end = *map.river_branch_n_y.last().unwrap();
        let bs_end = *map.river_branch_s_y.last().unwrap();
        assert!((bn_end - main0).abs() <= 0.10, "branch_n confluence mismatch: {bn_end} vs {main0}");
        assert!((bs_end - main0).abs() <= 0.10, "branch_s confluence mismatch: {bs_end} vs {main0}");

        let tarn = map.ponds.iter().find(|p| p.slug == "frontier_alpine_tarn").unwrap();
        assert!(
            (map.waterfall_west_y[0] - tarn.water_y_m).abs() <= 0.05,
            "WaterfallWest start {:.2}m must match AlpineTarn {:.2}m",
            map.waterfall_west_y[0],
            tarn.water_y_m
        );

        // Dry bank 7 m outside RiverMain's wetted channel at CoveredBridge must report None (not River).
        let dry_bank = map.water_surface_at(-425.0 + 29.0, 225.0);
        assert_eq!(
            dry_bank.body_kind,
            WaterBodyKind::None,
            "Dry raised bank beside RiverMain falsely detected as {:?}",
            dry_bank.body_kind
        );

        // Every inland plunge pool center must report WaterBodyKind::River matching pool.water_y_m.
        for pool in map.hydrology.plunge_pools.iter().filter(|p| !p.is_ocean_pool) {
            let ws = map.water_surface_at(pool.cx, pool.cz);
            assert_eq!(
                ws.body_kind,
                WaterBodyKind::River,
                "Inland plunge pool ({:.1},{:.1}) not detected as River",
                pool.cx,
                pool.cz
            );
            assert!(
                (ws.surface_y_m - pool.water_y_m).abs() <= 0.15,
                "Inland plunge pool surface mismatch: query={:.2} vs pool={:.2}",
                ws.surface_y_m,
                pool.water_y_m
            );
        }

        assert!(
            failures.is_empty(),
            "{} water-vs-terrain containment failure(s) (first 24):\n{}",
            failures.len(),
            failures.iter().take(24).cloned().collect::<Vec<_>>().join("\n")
        );
    }
}
