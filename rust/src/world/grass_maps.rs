//! Pure-Rust terrain heightmap and stylized grass-mask rasterizer for GPU grass rendering (Godot-free).
//!
//! Outputs:
//! - Exact `641 × 353` `f32` LE heightmap (`6.25 m` spacing matching `STATIC_TILE_SIZE_M / STATIC_TILE_RES`
//!   vertex-for-vertex so GPU grass roots never float above terrain tiles).
//! - `2048 × 1126` `RGBA8` linear grass mask (`~1.95 m/px`):
//!   - `R`: grass density (`0.0` excluded on ocean, beaches, rivers, freshwater ponds, steep cliffs,
//!     roads, rails, bridges, stations, seawall, buildings/front ramps/pools, skyline spires,
//!     showcase lot, paved plazas, and tilled Rural loam parcels; up to `1.0` on lush meadows).
//!   - `G`: grass blade height / lushness (`0.48..0.65` manicured lawns, `0.68..0.90` Rural/Rurban
//!     meadows, `0.75..1.0` Frontier clearings, gently feathered shorter along road curbs).
//!   - `B`: organic wildflower patch density (pastel pink/cream/yellow meadow blossom drifts).
//!   - `A`: canopy & bush contact-shade AO (`1.0` open sun down to `~0.54` beneath trees/groves/bushes).

use crate::physics::vehicles::{SHOWCASE_ANCHOR_XZ, SHOWCASE_LOT_YAW_RAD};
use crate::world::caves::SECRET_SITES;
use crate::world::districts::{DistrictItemKind, DistrictLayouts, SKYLINE_SPIRES};
use crate::world::dressing::{DressingKind, WorldDressingLayout};
use crate::world::landmarks::{LANDMARKS, LandmarkId};
use crate::world::map::coastline::{
    WORLD_D, WORLD_HALF_D, WORLD_HALF_W, WORLD_W, segment_dist_sq, smoothstep, value_noise2,
};
use crate::world::map::hydrology::{StreamId, stream_spec};
use crate::world::map::networks::{STATION_HALF_L_M, STATION_HALF_W_M, bridge_touchdown_points};
use crate::world::map::{
    District, IslandMap, RAIL_BALLAST_HALF_W_M, SKYLINE_SPIRE_PLINTH_EXTRA_M,
    SKYLINE_SPIRE_YAW_RAD,
};
use crate::world::terrain_chunk::{STATIC_TILE_RES, STATIC_TILE_SIZE_M};

/// Heightmap width in pixels (`-2000..=+2000` at exact `6.25 m` spacing).
pub const HEIGHT_MAP_W_PX: u32 = 641;
/// Heightmap height in pixels (`-1100..=+1100` at exact `6.25 m` spacing).
pub const HEIGHT_MAP_H_PX: u32 = 353;
/// Exact world meters between adjacent heightmap samples (matches baked static terrain tiles).
pub const HEIGHT_MAP_STEP_M: f32 = STATIC_TILE_SIZE_M / STATIC_TILE_RES as f32;

/// Grass mask width in pixels (`~1.95 m/px` across `4000 m`).
pub const GRASS_MASK_W_PX: u32 = 2048;
/// Grass mask height in pixels (`~1.95 m/px` across `2200 m`).
pub const GRASS_MASK_H_PX: u32 = 1126;

const POLYLINE_GRID_CELL_M: f32 = 48.0;

// Canonical ribbon clearances beyond outer curb/sidewalk/ballast edges (meters).
const ROAD_INNER_CLEAR_PAD_M: f32 = 0.20;
const ROAD_OUTER_CLEAR_PAD_M: f32 = 1.45;
const RAIL_INNER_CLEAR_M: f32 = RAIL_BALLAST_HALF_W_M + 0.20;
const RAIL_OUTER_CLEAR_M: f32 = RAIL_BALLAST_HALF_W_M + 1.45;
const RIVER_EXTRA_INNER_M: f32 = 2.2;
const RIVER_EXTRA_OUTER_M: f32 = 5.0;
const POND_INNER_CLEAR_FACTOR: f32 = 1.04;
const POND_OUTER_CLEAR_FACTOR: f32 = 1.24;
const BRIDGE_EXTRA_INNER_M: f32 = 3.8;
const BRIDGE_EXTRA_OUTER_M: f32 = 5.8;
/// Matches stepped abutment footing width (`spec.half_width * 2.42`) in `river_bridge_mesh.rs`.
const RIVER_BRIDGE_FOOTING_HALF_W_FACTOR: f32 = 1.22;
const BRIDGE_FEATHER_WIDTH_M: f32 = BRIDGE_EXTRA_OUTER_M - BRIDGE_EXTRA_INNER_M;
const CURB_HEIGHT_FEATHER_EXTRA_M: f32 = 2.8;

const SEAWALL_Z_MIN_M: f32 = -464.0;
const SEAWALL_Z_MAX_M: f32 = 724.0;
const SEAWALL_TABLE_STEP_M: f32 = 4.0;
const SEAWALL_BOARDWALK_Z_MIN_M: f32 = 56.0;
const SEAWALL_BOARDWALK_Z_MAX_M: f32 = 704.0;

// Terrain slope/elevation thresholds matching terrain.gdshader and grass.gdshader.
const MIN_LAND_MASK: f32 = 0.10;
const FULL_LAND_MASK: f32 = 0.24;
const MIN_BEACH_HEIGHT_M: f32 = 1.90;
const FULL_BEACH_HEIGHT_M: f32 = 3.10;
const COAST_GUARD_MAX_MASK: f32 = 0.30;
const COAST_GUARD_MAX_HEIGHT_M: f32 = 4.20;
const COAST_NEIGHBOR_OFFSET_M: f32 = 2.05;
const COAST_NEIGHBOR_MIN_LAND_MASK: f32 = 0.04;
const COAST_NEIGHBOR_MIN_HEIGHT_M: f32 = 1.10;
const MIN_GRASS_NORMAL_Y: f32 = 0.76;
const FULL_GRASS_NORMAL_Y: f32 = 0.86;
const ALPINE_ROCK_START_M: f32 = 60.0;
const ALPINE_ROCK_END_M: f32 = 74.0;

// Megalopolis natural park hills retaining grass blades (matching terrain.gdshader).
const MEGA_DOME_PARK_INNER_R_M: f32 = 80.0;
const MEGA_DOME_PARK_OUTER_R_M: f32 = 125.0;
const MEGA_FORT_PARK_INNER_R_M: f32 = 48.0;
const MEGA_FORT_PARK_OUTER_R_M: f32 = 80.0;
const MEGA_COAST_PARK_MIN_LAND: f32 = 0.14;
const MEGA_COAST_PARK_MAX_LAND: f32 = 0.36;
const MEGA_COAST_PARK_MIN_HEIGHT_M: f32 = 3.0;
const MEGA_COAST_SLOPE_MIN_NY: f32 = 0.84;
const MEGA_COAST_SLOPE_MAX_NY: f32 = 0.92;
const MEGA_PARK_GRASS_DENSITY: f32 = 0.78;

// Rural parcel dimensions and warp matching terrain.gdshader `sample_rural_fields` and grass.gdshader.
const RURAL_FIELD_ANGLE_RAD: f32 = 0.46;
const RURAL_PARCEL_W_M: f32 = 128.0;
const RURAL_PARCEL_D_M: f32 = 96.0;
const RURAL_WARP_FREQ: f32 = 0.0022;
const RURAL_WARP_SCALE_XZ: [f32; 2] = [18.0, 14.0];
const RURAL_WARP_OFF_X: [f32; 2] = [1.1, -0.8];
const RURAL_WARP_OFF_Z: [f32; 2] = [-2.3, 1.7];
const RURAL_PASTURE_HASH_MIN: f32 = 0.56;
const RURAL_PARCEL_HASH_OFFSET_XZ: [f32; 2] = [17.5, 15.0];
const RURAL_HEDGE_SOLID_M: f32 = 1.6;
const RURAL_HEDGE_OUTER_M: f32 = 2.5;
const RURAL_MIN_BIOME_WEIGHT: f32 = 0.24;

// Auto Showcase asphalt lot OBB (local center shifted +1.5 along staggered 2x6 rows).
const SHOWCASE_LOT_LOCAL_CX_M: f32 = 1.5;
const SHOWCASE_LOT_HX_M: f32 = 22.5;
const SHOWCASE_LOT_HZ_M: f32 = 9.5;
const SHOWCASE_LOT_FEATHER_M: f32 = 1.8;

// Minimum canopy/bush AO floor so overlapping groves stay lush emerald, never pitch black.
const CANOPY_AO_MIN: f32 = 0.54;

// Canonical grass clearances around authored secret caves & `+Z` entrance mouth cones.
const SECRET_GRASS_CLEAR_PAD_M: f32 = 3.0;
const SECRET_GRASS_FEATHER_M: f32 = 2.0;
const SECRET_CONE_EXTRA_LEN_M: f32 = 10.0;
const SECRET_CONE_MOUTH_HW_M: f32 = 4.2;
const SECRET_CONE_FAR_HW_M: f32 = 8.2;

/// Baked pure-Rust heightmap and grass mask buffers ready to upload as Godot `ImageTexture`s.
#[derive(Debug, Clone)]
pub struct GrassBakeMaps {
    /// Raw little-endian `f32` bytes for `ImageFormat::RF` (`641 × 353 × 4` bytes).
    pub height_f32_le: Vec<u8>,
    /// Row-major `f32` heights matching `height_f32_le` (retained for tests and diagnostics).
    pub height_values: Vec<f32>,
    /// Linear `RGBA8` grass mask (`2048 × 1126 × 4` bytes).
    pub mask_rgba: Vec<u8>,
}

struct SegEntry {
    a: [f32; 2],
    b: [f32; 2],
    inner_r: f32,
    outer_r: f32,
    is_road_edge: bool,
}

/// Fast uniform spatial grid accelerating exact polyline distance checks (`O(1)` expected per pixel).
struct PolylineGrid {
    cols: usize,
    rows: usize,
    segs: Vec<SegEntry>,
    cells: Vec<Vec<u32>>,
}

impl PolylineGrid {
    fn from_map(map: &IslandMap) -> Self {
        let cols = (WORLD_W / POLYLINE_GRID_CELL_M).ceil() as usize;
        let rows = (WORLD_D / POLYLINE_GRID_CELL_M).ceil() as usize;
        let mut grid = Self {
            cols,
            rows,
            segs: Vec::with_capacity(2048),
            cells: vec![Vec::new(); cols * rows],
        };

        // Roads/bulbs/turnaround are queried directly from canonical `map.road_corridor`.
        // This grid accelerates rails, rivers, bay bridges, and standalone river bridges.
        grid.insert_polyline(&map.rail_main, true, RAIL_INNER_CLEAR_M, RAIL_OUTER_CLEAR_M, true);
        grid.insert_polyline(&map.rail_mega, true, RAIL_INNER_CLEAR_M, RAIL_OUTER_CLEAR_M, true);
        grid.insert_polyline(
            &map.rail_cross_bay_link,
            false,
            RAIL_INNER_CLEAR_M,
            RAIL_OUTER_CLEAR_M,
            true,
        );

        for (pts, id) in [
            (&map.river_main, StreamId::RiverMain),
            (&map.river_branch_n, StreamId::RiverBranchNorth),
            (&map.river_branch_s, StreamId::RiverBranchSouth),
            (&map.waterfall_west, StreamId::WaterfallWest),
            (&map.waterfall_east, StreamId::WaterfallEast),
            (&map.ridge_cascade, StreamId::RidgeCascade),
        ] {
            let half_w = stream_spec(id).wetted_half_w_m;
            grid.insert_polyline(
                pts,
                false,
                half_w + RIVER_EXTRA_INNER_M,
                half_w + RIVER_EXTRA_OUTER_M,
                false,
            );
        }

        for b in &map.bridges {
            let (ts, te) = bridge_touchdown_points(b);
            grid.insert_segment(
                ts,
                te,
                b.half_width + BRIDGE_EXTRA_INNER_M,
                b.half_width + BRIDGE_EXTRA_OUTER_M,
                true,
            );
        }

        for rb in &map.river_bridges {
            let (ts, te) = IslandMap::river_bridge_touchdown_points(rb);
            let inner_r =
                (rb.half_width * RIVER_BRIDGE_FOOTING_HALF_W_FACTOR).max(rb.half_width + BRIDGE_EXTRA_INNER_M);
            grid.insert_segment(ts, te, inner_r, inner_r + BRIDGE_FEATHER_WIDTH_M, true);
        }
        grid
    }

    fn insert_polyline(
        &mut self,
        pts: &[[f32; 2]],
        closed: bool,
        inner_r: f32,
        outer_r: f32,
        is_road_edge: bool,
    ) {
        if pts.len() < 2 {
            return;
        }
        let count = if closed { pts.len() } else { pts.len() - 1 };
        for i in 0..count {
            self.insert_segment(pts[i], pts[(i + 1) % pts.len()], inner_r, outer_r, is_road_edge);
        }
    }

    fn insert_segment(
        &mut self,
        a: [f32; 2],
        b: [f32; 2],
        inner_r: f32,
        outer_r: f32,
        is_road_edge: bool,
    ) {
        let idx = self.segs.len() as u32;
        self.segs.push(SegEntry {
            a,
            b,
            inner_r,
            outer_r,
            is_road_edge,
        });
        let pad = outer_r + if is_road_edge { CURB_HEIGHT_FEATHER_EXTRA_M } else { 0.0 };
        let min_x = a[0].min(b[0]) - pad;
        let max_x = a[0].max(b[0]) + pad;
        let min_z = a[1].min(b[1]) - pad;
        let max_z = a[1].max(b[1]) + pad;
        let c0 = (((min_x + WORLD_HALF_W) / POLYLINE_GRID_CELL_M).floor() as isize)
            .clamp(0, self.cols as isize - 1) as usize;
        let c1 = (((max_x + WORLD_HALF_W) / POLYLINE_GRID_CELL_M).floor() as isize)
            .clamp(0, self.cols as isize - 1) as usize;
        let r0 = (((min_z + WORLD_HALF_D) / POLYLINE_GRID_CELL_M).floor() as isize)
            .clamp(0, self.rows as isize - 1) as usize;
        let r1 = (((max_z + WORLD_HALF_D) / POLYLINE_GRID_CELL_M).floor() as isize)
            .clamp(0, self.rows as isize - 1) as usize;
        for r in r0..=r1 {
            let row = r * self.cols;
            for c in c0..=c1 {
                self.cells[row + c].push(idx);
            }
        }
    }

    #[inline]
    fn clearance_factors(&self, x: f32, z: f32) -> (f32, f32) {
        let c = (((x + WORLD_HALF_W) / POLYLINE_GRID_CELL_M).floor() as isize)
            .clamp(0, self.cols as isize - 1) as usize;
        let r = (((z + WORLD_HALF_D) / POLYLINE_GRID_CELL_M).floor() as isize)
            .clamp(0, self.rows as isize - 1) as usize;
        let mut dens_mult = 1.0_f32;
        let mut curb_h_mult = 1.0_f32;
        for &idx in &self.cells[r * self.cols + c] {
            let seg = &self.segs[idx as usize];
            let curb_outer = seg.outer_r + if seg.is_road_edge { CURB_HEIGHT_FEATHER_EXTRA_M } else { 0.0 };
            let d_sq = segment_dist_sq(seg.a, seg.b, x, z);
            if d_sq >= curb_outer * curb_outer {
                continue;
            }
            let d = d_sq.sqrt();
            if d < seg.outer_r {
                dens_mult = dens_mult.min(smoothstep(seg.inner_r, seg.outer_r, d));
            }
            if seg.is_road_edge {
                // Gently trim grass shorter right beside asphalt curbs for a soft manicured edge.
                let hm = 0.56 + 0.44 * smoothstep(seg.inner_r, curb_outer, d);
                curb_h_mult = curb_h_mult.min(hm);
            }
        }
        (dens_mult, curb_h_mult)
    }
}

/// Exact match to GLSL `hash21(vec2)` used in `terrain.gdshader`'s `sample_rural_fields`.
#[inline]
fn glsl_hash21(mut px: f32, mut py: f32) -> f32 {
    px = (px * 123.34).rem_euclid(1.0);
    py = (py * 456.21).rem_euclid(1.0);
    let d = px * (px + 45.32) + py * (py + 45.32);
    px += d;
    py += d;
    (px * py).rem_euclid(1.0)
}

/// Exact match to GLSL `vnoise(vec2)` used in `terrain.gdshader` and `grass.gdshader`.
#[inline]
fn glsl_vnoise(px: f32, py: f32) -> f32 {
    let ix = px.floor();
    let iy = py.floor();
    let mut fx = px - ix;
    let mut fy = py - iy;
    fx = fx * fx * (3.0 - 2.0 * fx);
    fy = fy * fy * (3.0 - 2.0 * fy);
    let a = glsl_hash21(ix, iy);
    let b = glsl_hash21(ix + 1.0, iy);
    let c = glsl_hash21(ix, iy + 1.0);
    let d = glsl_hash21(ix + 1.0, iy + 1.0);
    let ab = a + (b - a) * fx;
    let cd = c + (d - c) * fx;
    ab + (cd - ab) * fy
}

/// Exact match to GLSL `fbm3(vec2)` used in `terrain.gdshader`'s `sample_rural_fields` and
/// `grass.gdshader`'s `eval_rural_grass_color`.
#[inline]
fn glsl_fbm3(mut px: f32, mut py: f32) -> f32 {
    let mut v = 0.0_f32;
    let mut amp = 0.5_f32;
    for _ in 0..3 {
        v += amp * glsl_vnoise(px, py);
        // GLSL mat2(vec2(0.8, 0.6), vec2(-0.6, 0.8)) * p
        let rx = 0.8 * px - 0.6 * py;
        let ry = 0.6 * px + 0.8 * py;
        px = rx * 2.04 + 17.1;
        py = ry * 2.04 + 31.7;
        amp *= 0.5;
    }
    v
}

/// Return rotated, domain-warped Rural parcel coordinates `(rot_x, rot_z)` matching
/// `terrain.gdshader` and `grass.gdshader` identically.
#[inline]
fn rural_parcel_coords(x: f32, z: f32) -> (f32, f32) {
    let (fs, fc) = RURAL_FIELD_ANGLE_RAD.sin_cos();
    let fx = x * fc + z * fs;
    let fz = -x * fs + z * fc;
    let wx = (glsl_fbm3(x * RURAL_WARP_FREQ + RURAL_WARP_OFF_X[0], z * RURAL_WARP_FREQ + RURAL_WARP_OFF_X[1]) - 0.5)
        * RURAL_WARP_SCALE_XZ[0];
    let wz = (glsl_fbm3(x * RURAL_WARP_FREQ + RURAL_WARP_OFF_Z[0], z * RURAL_WARP_FREQ + RURAL_WARP_OFF_Z[1]) - 0.5)
        * RURAL_WARP_SCALE_XZ[1];
    (fx + wx, fz + wz)
}

/// Return density multiplier suppressing grass inside bare golden wheat (`< 0.30`) and sunny
/// straw oat (`0.30..0.56`) parcels while keeping clover pasture (`0.56..0.80`), meadow-sage
/// hayfield (`>= 0.80`), and narrow outer green hedgerow borders lush.
#[inline]
fn rural_parcel_density_mult(x: f32, z: f32) -> f32 {
    let (rot_x, rot_z) = rural_parcel_coords(x, z);
    let cx = (rot_x / RURAL_PARCEL_W_M).floor();
    let cz = (rot_z / RURAL_PARCEL_D_M).floor();
    let h = glsl_hash21(
        cx + RURAL_PARCEL_HASH_OFFSET_XZ[0],
        cz + RURAL_PARCEL_HASH_OFFSET_XZ[1],
    );
    if h >= RURAL_PASTURE_HASH_MIN {
        return 1.0;
    }
    let lx = rot_x.rem_euclid(RURAL_PARCEL_W_M);
    let lz = rot_z.rem_euclid(RURAL_PARCEL_D_M);
    let edge = lx.min(RURAL_PARCEL_W_M - lx).min(lz.min(RURAL_PARCEL_D_M - lz));
    if edge < RURAL_HEDGE_SOLID_M {
        1.0
    } else {
        1.0 - smoothstep(RURAL_HEDGE_SOLID_M, RURAL_HEDGE_OUTER_M, edge)
    }
}

/// Baseline `(density, height, wildflower)` for each district zone.
#[inline]
fn district_grass_profile(district: District) -> (f32, f32, f32) {
    match district {
        District::Ocean => (0.0, 0.0, 0.0),
        District::Frontier => (0.90, 0.86, 0.44),
        District::Rural => (0.94, 0.82, 0.58),
        District::Rurban => (1.00, 0.88, 0.82),
        District::Suburban => (0.95, 0.56, 0.48),
        District::PeriUrban => (0.50, 0.54, 0.30),
        District::Urban => (0.14, 0.48, 0.24),
        District::Megalopolis => (0.0, 0.46, 0.20),
    }
}

#[inline]
fn world_to_mask_px(x: f32, z: f32) -> (f32, f32) {
    (
        (x + WORLD_HALF_W) / WORLD_W * GRASS_MASK_W_PX as f32,
        (z + WORLD_HALF_D) / WORLD_D * GRASS_MASK_H_PX as f32,
    )
}

#[inline]
fn mask_px_bounds(min_x: f32, max_x: f32, min_z: f32, max_z: f32) -> (usize, usize, usize, usize) {
    let (fx0, fz0) = world_to_mask_px(min_x, min_z);
    let (fx1, fz1) = world_to_mask_px(max_x, max_z);
    let ix0 = (fx0.floor() as isize).clamp(0, GRASS_MASK_W_PX as isize - 1) as usize;
    let ix1 = (fx1.ceil() as isize).clamp(0, GRASS_MASK_W_PX as isize - 1) as usize;
    let iz0 = (fz0.floor() as isize).clamp(0, GRASS_MASK_H_PX as isize - 1) as usize;
    let iz1 = (fz1.ceil() as isize).clamp(0, GRASS_MASK_H_PX as isize - 1) as usize;
    (ix0, ix1, iz0, iz1)
}

#[inline]
fn px_center_world(px: usize, py: usize) -> (f32, f32) {
    (
        -WORLD_HALF_W + (px as f32 + 0.5) / GRASS_MASK_W_PX as f32 * WORLD_W,
        -WORLD_HALF_D + (py as f32 + 0.5) / GRASS_MASK_H_PX as f32 * WORLD_D,
    )
}

fn splat_clear_disk(dens: &mut [f32], cx: f32, cz: f32, inner_r: f32, outer_r: f32) {
    let (ix0, ix1, iz0, iz1) = mask_px_bounds(cx - outer_r, cx + outer_r, cz - outer_r, cz + outer_r);
    let w = GRASS_MASK_W_PX as usize;
    let outer_sq = outer_r * outer_r;
    for py in iz0..=iz1 {
        let row = py * w;
        let wz = -WORLD_HALF_D + (py as f32 + 0.5) / GRASS_MASK_H_PX as f32 * WORLD_D;
        let dz = wz - cz;
        for px in ix0..=ix1 {
            let wx = -WORLD_HALF_W + (px as f32 + 0.5) / GRASS_MASK_W_PX as f32 * WORLD_W;
            let dx = wx - cx;
            let d_sq = dx * dx + dz * dz;
            if d_sq < outer_sq {
                let keep = smoothstep(inner_r, outer_r, d_sq.sqrt());
                let idx = row + px;
                dens[idx] = dens[idx].min(keep);
            }
        }
    }
}

fn splat_clear_obb(
    dens: &mut [f32],
    cx: f32,
    cz: f32,
    hx: f32,
    hz: f32,
    yaw_rad: f32,
    feather_m: f32,
) {
    let bound = (hx + feather_m).hypot(hz + feather_m);
    let (ix0, ix1, iz0, iz1) = mask_px_bounds(cx - bound, cx + bound, cz - bound, cz + bound);
    let (sy, cy) = yaw_rad.sin_cos();
    let w = GRASS_MASK_W_PX as usize;
    for py in iz0..=iz1 {
        let row = py * w;
        let wz = -WORLD_HALF_D + (py as f32 + 0.5) / GRASS_MASK_H_PX as f32 * WORLD_D;
        let dz = wz - cz;
        for px in ix0..=ix1 {
            let wx = -WORLD_HALF_W + (px as f32 + 0.5) / GRASS_MASK_W_PX as f32 * WORLD_W;
            let dx = wx - cx;
            // Matches Godot YXZ yaw: local +X = (cy, -sy), local +Z = (sy, cy).
            let lx = (dx * cy - dz * sy).abs() - hx;
            let lz = (dx * sy + dz * cy).abs() - hz;
            let sdf = lx.max(lz);
            if sdf < feather_m {
                let keep = smoothstep(0.0, feather_m, sdf);
                let idx = row + px;
                dens[idx] = dens[idx].min(keep);
            }
        }
    }
}

fn splat_shade_disk(ao: &mut [f32], cx: f32, cz: f32, radius_m: f32, center_ao: f32) {
    let (ix0, ix1, iz0, iz1) = mask_px_bounds(cx - radius_m, cx + radius_m, cz - radius_m, cz + radius_m);
    let w = GRASS_MASK_W_PX as usize;
    let r_sq = radius_m * radius_m;
    let shade_amp = 1.0 - center_ao;
    for py in iz0..=iz1 {
        let row = py * w;
        let wz = -WORLD_HALF_D + (py as f32 + 0.5) / GRASS_MASK_H_PX as f32 * WORLD_D;
        let dz = wz - cz;
        for px in ix0..=ix1 {
            let wx = -WORLD_HALF_W + (px as f32 + 0.5) / GRASS_MASK_W_PX as f32 * WORLD_W;
            let dx = wx - cx;
            let d_sq = dx * dx + dz * dz;
            if d_sq < r_sq {
                let t = d_sq.sqrt() / radius_m;
                let falloff = (1.0 - t * t) * (1.0 - t * t);
                let factor = 1.0 - shade_amp * falloff;
                let idx = row + px;
                ao[idx] = (ao[idx] * factor).max(CANOPY_AO_MIN);
            }
        }
    }
}

fn splat_shade_ellipse(
    ao: &mut [f32],
    cx: f32,
    cz: f32,
    rx: f32,
    rz: f32,
    yaw_rad: f32,
    center_ao: f32,
) {
    let bound = rx.max(rz);
    let (ix0, ix1, iz0, iz1) = mask_px_bounds(cx - bound, cx + bound, cz - bound, cz + bound);
    let (sy, cy) = yaw_rad.sin_cos();
    let w = GRASS_MASK_W_PX as usize;
    let inv_rx = 1.0 / rx.max(0.1);
    let inv_rz = 1.0 / rz.max(0.1);
    let shade_amp = 1.0 - center_ao;
    for py in iz0..=iz1 {
        let row = py * w;
        let wz = -WORLD_HALF_D + (py as f32 + 0.5) / GRASS_MASK_H_PX as f32 * WORLD_D;
        let dz = wz - cz;
        for px in ix0..=ix1 {
            let wx = -WORLD_HALF_W + (px as f32 + 0.5) / GRASS_MASK_W_PX as f32 * WORLD_W;
            let dx = wx - cx;
            let nx = (dx * cy - dz * sy) * inv_rx;
            let nz = (dx * sy + dz * cy) * inv_rz;
            let q = nx * nx + nz * nz;
            if q < 1.0 {
                let falloff = (1.0 - q) * (1.0 - q);
                let factor = 1.0 - shade_amp * falloff;
                let idx = row + px;
                ao[idx] = (ao[idx] * factor).max(CANOPY_AO_MIN);
            }
        }
    }
}

/// Bilinearly sample a `HEIGHT_MAP_W_PX × HEIGHT_MAP_H_PX` coarse scalar grid.
#[inline]
fn sample_coarse_bilinear(grid: &[f32], x: f32, z: f32) -> f32 {
    let gw = HEIGHT_MAP_W_PX as usize;
    let gh = HEIGHT_MAP_H_PX as usize;
    let fx = ((x + WORLD_HALF_W) / HEIGHT_MAP_STEP_M).clamp(0.0, (gw - 1) as f32);
    let fz = ((z + WORLD_HALF_D) / HEIGHT_MAP_STEP_M).clamp(0.0, (gh - 1) as f32);
    let ix0 = fx.floor() as usize;
    let iz0 = fz.floor() as usize;
    let ix1 = (ix0 + 1).min(gw - 1);
    let iz1 = (iz0 + 1).min(gh - 1);
    let tx = fx - ix0 as f32;
    let tz = fz - iz0 as f32;
    let a = grid[iz0 * gw + ix0];
    let b = grid[iz0 * gw + ix1];
    let c = grid[iz1 * gw + ix0];
    let d = grid[iz1 * gw + ix1];
    (a + (b - a) * tx) + ((c + (d - c) * tx) - (a + (b - a) * tx)) * tz
}

fn landmark_clear_spec(id: LandmarkId) -> Option<(f32, f32)> {
    // Paved urban/civic plazas clear wide courtyards; green/natural landmarks keep lush grass
    // and clear only tight solid building pad centers.
    match id {
        LandmarkId::CityArtMuseum => Some((28.0, 32.0)),
        LandmarkId::FountainSquare => Some((26.0, 30.0)),
        LandmarkId::ClockTowerPlaza => Some((22.0, 26.0)),
        LandmarkId::StripMall => Some((32.0, 36.0)),
        LandmarkId::BoardwalkMarina => Some((26.0, 30.0)),
        LandmarkId::SeafoodMarket => Some((24.0, 28.0)),
        LandmarkId::Aquarium => Some((25.0, 29.0)),
        LandmarkId::CarnivalPier => Some((28.0, 32.0)),
        LandmarkId::FoodTruckPlaza => Some((24.0, 28.0)),
        LandmarkId::ArcadeBazaar => Some((24.0, 28.0)),
        LandmarkId::MetroSkybridgePlaza => Some((26.0, 30.0)),
        LandmarkId::Planetarium => Some((22.0, 26.0)),
        LandmarkId::SuburbanSkatePark => Some((22.0, 26.0)),
        LandmarkId::HistoricFort => Some((28.0, 33.0)),
        LandmarkId::ObservationDome => Some((25.0, 29.0)),
        // Natural/green landmarks: clear only central solid structure footprint.
        LandmarkId::AppleOrchardMarket => None, // MarketStand OBB cleared explicitly below.
        LandmarkId::RedBarnWindmill => Some((9.0, 11.5)),
        LandmarkId::EquestrianRanch => Some((8.5, 11.0)),
        LandmarkId::BotanicalGarden => Some((9.5, 12.0)),
        LandmarkId::HeritageAmphitheater => Some((10.0, 12.5)),
        LandmarkId::GolfCourseClubhouse => Some((8.0, 10.5)),
        LandmarkId::WaterTower => Some((6.0, 8.0)),
        LandmarkId::FireLookout => Some((5.5, 7.5)),
        LandmarkId::WildernessLodge => Some((8.5, 11.0)),
        LandmarkId::HistoricCaveMine => Some((9.0, 11.5)),
        LandmarkId::TimberMill => Some((9.5, 12.0)),
        LandmarkId::CountryFairground => Some((8.0, 10.5)),
        LandmarkId::CoastalLighthouse => Some((10.0, 14.0)),
        LandmarkId::CulDeSacsPools
        | LandmarkId::PineRidgeCampground
        | LandmarkId::ScenicFallsViewpoint
        | LandmarkId::RiverKayakPicnic
        | LandmarkId::CoveredBridge => None,
    }
}

fn build_seawall_shore_table(map: &IslandMap) -> Vec<Option<f32>> {
    let steps = ((SEAWALL_Z_MAX_M - SEAWALL_Z_MIN_M) / SEAWALL_TABLE_STEP_M).ceil() as usize + 1;
    let mut table = Vec::with_capacity(steps);
    for i in 0..steps {
        let z = SEAWALL_Z_MIN_M + i as f32 * SEAWALL_TABLE_STEP_M;
        table.push(map.urban_west_channel_shore_x(z));
    }
    table
}

#[inline]
fn seawall_clear_mult(table: &[Option<f32>], x: f32, z: f32) -> f32 {
    if !(SEAWALL_Z_MIN_M..=SEAWALL_Z_MAX_M).contains(&z) {
        return 1.0;
    }
    let idx = (((z - SEAWALL_Z_MIN_M) / SEAWALL_TABLE_STEP_M).round() as usize)
        .min(table.len().saturating_sub(1));
    let Some(sx) = table[idx] else {
        return 1.0;
    };
    let inland_w = if (SEAWALL_BOARDWALK_Z_MIN_M..=SEAWALL_BOARDWALK_Z_MAX_M).contains(&z) {
        7.4
    } else {
        2.2
    };
    let edge_inland = sx - inland_w - 0.8;
    if x >= edge_inland && x <= sx + 8.0 {
        0.0
    } else if x >= edge_inland - 1.4 && x < edge_inland {
        smoothstep(edge_inland, edge_inland - 1.4, x)
    } else {
        1.0
    }
}

fn splat_district_exclusions_and_ao(
    dens: &mut [f32],
    ao: &mut [f32],
    districts: &DistrictLayouts,
) {
    for (_, _, items) in districts.as_scenes() {
        for it in items {
            let (sy, cy) = it.yaw_rad.sin_cos();
            let he = it.kind.footprint_half_extents();
            let hx = he[0] * it.scale;
            let hz = he[1] * it.scale;

            if let Some(cavity) = it.kind.shell_cavity() {
                splat_clear_obb(dens, it.x, it.z, hx + 0.75, hz + 0.75, it.yaw_rad, 1.3);
                // Clear front entry ramp extending outward along local +Z.
                let ramp_len = (cavity.ramp_depth_m + 0.9) * it.scale;
                let ramp_hw = hx.min(2.6) + 0.6;
                let lz = hz + ramp_len * 0.5;
                let rx = it.x + lz * sy;
                let rz = it.z + lz * cy;
                splat_clear_obb(dens, rx, rz, ramp_hw, ramp_len * 0.5, it.yaw_rad, 1.1);
                continue;
            }

            match it.kind {
                DistrictItemKind::BackyardPool => {
                    splat_clear_obb(dens, it.x, it.z, hx + 0.75, hz + 0.75, it.yaw_rad, 1.2);
                }
                DistrictItemKind::TreePineForest => {
                    splat_shade_disk(ao, it.x, it.z, 4.4 * it.scale, 0.58);
                }
                DistrictItemKind::TreeOakPark | DistrictItemKind::TreeApple => {
                    splat_shade_disk(ao, it.x, it.z, 4.9 * it.scale, 0.60);
                }
                DistrictItemKind::FarmHedgerow => {
                    splat_shade_ellipse(ao, it.x, it.z, 2.5 * it.scale, 7.6 * it.scale, it.yaw_rad, 0.62);
                }
                DistrictItemKind::BoulderGranite => {
                    splat_clear_disk(dens, it.x, it.z, 1.1 * it.scale, 2.0 * it.scale);
                }
                DistrictItemKind::CampfireRing => {
                    splat_clear_disk(dens, it.x, it.z, 1.1 * it.scale, 2.1 * it.scale);
                }
                DistrictItemKind::CampTentBlue | DistrictItemKind::CampTentYellow => {
                    splat_clear_obb(dens, it.x, it.z, hx + 0.35, hz + 0.35, it.yaw_rad, 0.9);
                }
                _ => {}
            }
        }
    }

    for &(sx, sz, sw, _) in SKYLINE_SPIRES {
        let hs = sw * 0.5 + SKYLINE_SPIRE_PLINTH_EXTRA_M * 0.5 + 0.5;
        splat_clear_obb(dens, sx, sz, hs, hs, SKYLINE_SPIRE_YAW_RAD, 2.0);
    }

    // Clear the 2x6 Island Auto Showcase Lot centered near AppleOrchardMarket spawn.
    let (sy, cy) = SHOWCASE_LOT_YAW_RAD.sin_cos();
    let lot_cx = SHOWCASE_ANCHOR_XZ[0] + SHOWCASE_LOT_LOCAL_CX_M * cy;
    let lot_cz = SHOWCASE_ANCHOR_XZ[1] - SHOWCASE_LOT_LOCAL_CX_M * sy;
    splat_clear_obb(
        dens,
        lot_cx,
        lot_cz,
        SHOWCASE_LOT_HX_M,
        SHOWCASE_LOT_HZ_M,
        SHOWCASE_LOT_YAW_RAD,
        SHOWCASE_LOT_FEATHER_M,
    );
}

fn splat_landmark_exclusions(dens: &mut [f32]) {
    for spec in LANDMARKS.iter() {
        let local_to_world = |lx: f32, lz: f32| -> (f32, f32) {
            let (sy, cy) = spec.yaw.sin_cos();
            (spec.x + lx * cy + lz * sy, spec.z - lx * sy + lz * cy)
        };
        if spec.id == LandmarkId::AppleOrchardMarket {
            // Clear only the MarketStand building & front awning (keep orchard trees in lush grass!).
            let (wx, wz) = local_to_world(-9.0, -6.0);
            splat_clear_obb(dens, wx, wz, 7.2, 6.2, spec.yaw, 1.8);
            continue;
        }
        if spec.id == LandmarkId::CulDeSacsPools {
            // Clear TurnaroundCurbApron (14.55 m cylinder), PoolDeck, the 3 cul-de-sac houses,
            // and the 3 front concrete walkways (`2.4 × 5.4 m` centered at house-local `z = 7.9`).
            splat_clear_disk(dens, spec.x, spec.z, 14.65, 15.65);
            let (px, pz) = local_to_world(0.0, 19.0);
            splat_clear_obb(dens, px, pz, 7.4, 5.4, spec.yaw, 1.2);
            for (lx, lz, dyaw) in [(-19.0, -14.0, 0.65), (19.0, -14.0, -0.65), (0.0, -24.0, 0.0)] {
                let (hx, hz) = local_to_world(lx, lz);
                let hyaw = spec.yaw + dyaw;
                splat_clear_obb(dens, hx, hz, 5.3, 4.7, hyaw, 1.2);
                let (ds, dc) = dyaw.sin_cos();
                let (wx, wz) = local_to_world(lx + 7.9 * ds, lz + 7.9 * dc);
                splat_clear_obb(dens, wx, wz, 1.35, 2.95, hyaw, 0.8);
            }
            continue;
        }
        if let Some((inner_r, outer_r)) = landmark_clear_spec(spec.id) {
            splat_clear_disk(dens, spec.x, spec.z, inner_r, outer_r);
        }
    }
}

fn splat_clear_forward_cone(
    dens: &mut [f32],
    cx: f32,
    cz: f32,
    yaw_rad: f32,
    cone_len_m: f32,
    mouth_hw_m: f32,
    far_hw_m: f32,
    feather_m: f32,
) {
    let bound = cone_len_m + feather_m;
    let (ix0, ix1, iz0, iz1) = mask_px_bounds(cx - bound, cx + bound, cz - bound, cz + bound);
    let (sy, cy) = yaw_rad.sin_cos();
    let w = GRASS_MASK_W_PX as usize;
    let inv_len = 1.0 / cone_len_m.max(0.1);
    for py in iz0..=iz1 {
        let row = py * w;
        let wz = -WORLD_HALF_D + (py as f32 + 0.5) / GRASS_MASK_H_PX as f32 * WORLD_D;
        let dz = wz - cz;
        for px in ix0..=ix1 {
            let wx = -WORLD_HALF_W + (px as f32 + 0.5) / GRASS_MASK_W_PX as f32 * WORLD_W;
            let dx = wx - cx;
            // Matches local_to_world_arr inverse: local +Z faces (sin(yaw), cos(yaw)).
            let lx = dx * cy - dz * sy;
            let lz = dx * sy + dz * cy;
            if lz < -feather_m || lz > cone_len_m + feather_m {
                continue;
            }
            let t = (lz * inv_len).clamp(0.0, 1.0);
            let hw = mouth_hw_m + (far_hw_m - mouth_hw_m) * t;
            let side_sdf = lx.abs() - hw;
            let end_sdf = (-lz).max(lz - cone_len_m);
            let sdf = side_sdf.max(end_sdf);
            if sdf < feather_m {
                let keep = smoothstep(0.0, feather_m, sdf);
                let idx = row + px;
                dens[idx] = dens[idx].min(keep);
            }
        }
    }
}

fn splat_secret_site_exclusions(dens: &mut [f32]) {
    for spec in SECRET_SITES.iter() {
        let inner_r = spec.exterior_radius_m + SECRET_GRASS_CLEAR_PAD_M;
        let outer_r = inner_r + SECRET_GRASS_FEATHER_M;
        splat_clear_disk(dens, spec.x_m, spec.z_m, inner_r, outer_r);
        splat_clear_forward_cone(
            dens,
            spec.x_m,
            spec.z_m,
            spec.yaw_rad,
            spec.exterior_radius_m + SECRET_CONE_EXTRA_LEN_M,
            SECRET_CONE_MOUTH_HW_M,
            SECRET_CONE_FAR_HW_M,
            SECRET_GRASS_FEATHER_M,
        );
    }
}

fn splat_pond_exclusions(dens: &mut [f32], map: &IslandMap) {
    let w = GRASS_MASK_W_PX as usize;
    for p in &map.ponds {
        let outer_rx = p.rx_m * POND_OUTER_CLEAR_FACTOR;
        let outer_rz = p.rz_m * POND_OUTER_CLEAR_FACTOR;
        let (ix0, ix1, iz0, iz1) =
            mask_px_bounds(p.x - outer_rx, p.x + outer_rx, p.z - outer_rz, p.z + outer_rz);
        let inv_rx = 1.0 / p.rx_m.max(0.5);
        let inv_rz = 1.0 / p.rz_m.max(0.5);
        for py in iz0..=iz1 {
            let row = py * w;
            let wz = -WORLD_HALF_D + (py as f32 + 0.5) / GRASS_MASK_H_PX as f32 * WORLD_D;
            let ny = (wz - p.z) * inv_rz;
            for px in ix0..=ix1 {
                let wx = -WORLD_HALF_W + (px as f32 + 0.5) / GRASS_MASK_W_PX as f32 * WORLD_W;
                let nx = (wx - p.x) * inv_rx;
                let q = nx.hypot(ny);
                if q < POND_OUTER_CLEAR_FACTOR {
                    let keep = smoothstep(POND_INNER_CLEAR_FACTOR, POND_OUTER_CLEAR_FACTOR, q);
                    let idx = row + px;
                    dens[idx] = dens[idx].min(keep);
                }
            }
        }
    }
    // Clear GPU grass inside carved waterfall plunge pool basins & wet edges.
    for pool in &map.hydrology.plunge_pools {
        let inner_r = pool.wetted_radius_m + 1.5;
        let outer_r = pool.wetted_radius_m + 4.2;
        splat_clear_disk(dens, pool.cx, pool.cz, inner_r, outer_r);
    }
}

fn splat_dressing_exclusions_and_ao(
    dens: &mut [f32],
    ao: &mut [f32],
    dressing: &WorldDressingLayout,
) {
    for kinds in dressing.tiles.values() {
        for (&kind, instances) in kinds {
            let he = kind.footprint_half_extents_m();
            for inst in instances {
                match kind {
                    DressingKind::PineGrove => {
                        splat_shade_disk(ao, inst.x, inst.z, 9.8 * inst.scale_xz, 0.56);
                    }
                    DressingKind::OakGrove => {
                        splat_shade_disk(ao, inst.x, inst.z, 10.6 * inst.scale_xz, 0.58);
                    }
                    DressingKind::HedgerowBelt => {
                        splat_shade_ellipse(
                            ao,
                            inst.x,
                            inst.z,
                            3.0 * inst.scale_xz,
                            7.8 * inst.scale_xz,
                            inst.yaw_rad,
                            0.60,
                        );
                    }
                    DressingKind::OrchardRowCluster => {
                        splat_shade_ellipse(
                            ao,
                            inst.x,
                            inst.z,
                            3.6 * inst.scale_xz,
                            8.2 * inst.scale_xz,
                            inst.yaw_rad,
                            0.58,
                        );
                    }
                    DressingKind::GardenTrellisBed => {
                        splat_clear_obb(
                            dens,
                            inst.x,
                            inst.z,
                            he[0] * inst.scale_xz,
                            he[1] * inst.scale_xz,
                            inst.yaw_rad,
                            0.75,
                        );
                        splat_shade_ellipse(
                            ao,
                            inst.x,
                            inst.z,
                            4.2 * inst.scale_xz,
                            2.6 * inst.scale_xz,
                            inst.yaw_rad,
                            0.64,
                        );
                    }
                    DressingKind::ParkGazeboPavilion => {
                        splat_clear_obb(
                            dens,
                            inst.x,
                            inst.z,
                            he[0] * inst.scale_xz + 0.35,
                            he[1] * inst.scale_xz + 0.35,
                            inst.yaw_rad,
                            1.0,
                        );
                        splat_shade_disk(ao, inst.x, inst.z, 5.2 * inst.scale_xz, 0.60);
                    }
                    DressingKind::PlazaKioskFountain => {
                        splat_clear_obb(
                            dens,
                            inst.x,
                            inst.z,
                            he[0] * inst.scale_xz + 0.35,
                            he[1] * inst.scale_xz + 0.35,
                            inst.yaw_rad,
                            1.0,
                        );
                        splat_shade_disk(ao, inst.x, inst.z, 5.2 * inst.scale_xz, 0.64);
                    }
                    DressingKind::WoodlandTimberCamp
                    | DressingKind::HarborCargoCluster
                    | DressingKind::CoastalDriftwoodDock => {
                        let feather_m = if kind == DressingKind::CoastalDriftwoodDock {
                            0.9
                        } else {
                            1.0
                        };
                        splat_clear_obb(
                            dens,
                            inst.x,
                            inst.z,
                            he[0] * inst.scale_xz + 0.35,
                            he[1] * inst.scale_xz + 0.35,
                            inst.yaw_rad,
                            feather_m,
                        );
                    }
                    DressingKind::Pine => {
                        splat_shade_disk(ao, inst.x, inst.z, 4.3 * inst.scale_xz, 0.58);
                    }
                    DressingKind::Oak => {
                        splat_shade_disk(ao, inst.x, inst.z, 4.8 * inst.scale_xz, 0.60);
                    }
                    DressingKind::Bush => {
                        splat_shade_disk(ao, inst.x, inst.z, 2.0 * inst.scale_xz, 0.66);
                    }
                    _ => {}
                }
            }
        }
    }
}

/// Build the exact `641 × 353` heightmap and `2048 × 1126` grass density/height/wildflower/AO mask.
pub fn build_grass_bake_maps(
    map: &IslandMap,
    districts: &DistrictLayouts,
    dressing: &WorldDressingLayout,
) -> GrassBakeMaps {
    let hw = HEIGHT_MAP_W_PX as usize;
    let hh = HEIGHT_MAP_H_PX as usize;
    let grid_len = hw * hh;

    let mut height_values = Vec::with_capacity(grid_len);
    let mut height_f32_le = Vec::with_capacity(grid_len * 4);
    let mut land_grid = Vec::with_capacity(grid_len);
    let mut raw_dens = Vec::with_capacity(grid_len);
    let mut raw_height = Vec::with_capacity(grid_len);
    let mut raw_flower = Vec::with_capacity(grid_len);
    let mut raw_rural_w = Vec::with_capacity(grid_len);
    let mut raw_mega_w = Vec::with_capacity(grid_len);

    for iz in 0..hh {
        let z = -WORLD_HALF_D + iz as f32 * HEIGHT_MAP_STEP_M;
        for ix in 0..hw {
            let x = -WORLD_HALF_W + ix as f32 * HEIGHT_MAP_STEP_M;
            let h = map.height(x, z);
            height_values.push(h);
            height_f32_le.extend_from_slice(&h.to_le_bytes());

            let mask = map.land_mask(x, z);
            let dist = map.district_at(x, z);
            let (d_base, h_base, f_base) = district_grass_profile(dist);
            land_grid.push(mask);
            raw_dens.push(d_base);
            raw_height.push(h_base);
            raw_flower.push(f_base);
            raw_rural_w.push(if dist == District::Rural { 1.0 } else { 0.0 });
            raw_mega_w.push(if dist == District::Megalopolis { 1.0 } else { 0.0 });
        }
    }

    // Soften coarse district transitions with a 1-ring box filter (~12 m feather matching terrain shader).
    let mut dist_dens = vec![0.0_f32; grid_len];
    let mut dist_h = vec![0.0_f32; grid_len];
    let mut dist_flw = vec![0.0_f32; grid_len];
    let mut rural_w = vec![0.0_f32; grid_len];
    let mut mega_w = vec![0.0_f32; grid_len];
    let mut normal_y_grid = vec![1.0_f32; grid_len];
    let two_step = HEIGHT_MAP_STEP_M * 2.0;

    for iz in 0..hh {
        let z0 = iz.saturating_sub(1);
        let z1 = (iz + 1).min(hh - 1);
        for ix in 0..hw {
            let x0 = ix.saturating_sub(1);
            let x1 = (ix + 1).min(hw - 1);
            let hl = height_values[iz * hw + x0];
            let hr = height_values[iz * hw + x1];
            let hd = height_values[z0 * hw + ix];
            let hu = height_values[z1 * hw + ix];
            let nx = (hl - hr) / two_step;
            let nz = (hd - hu) / two_step;
            normal_y_grid[iz * hw + ix] = 1.0 / (nx * nx + 1.0 + nz * nz).sqrt();

            let mut sd = 0.0_f32;
            let mut sh = 0.0_f32;
            let mut sf = 0.0_f32;
            let mut sr = 0.0_f32;
            let mut sm = 0.0_f32;
            let mut count = 0.0_f32;
            for nz_i in z0..=z1 {
                for nx_i in x0..=x1 {
                    let k = nz_i * hw + nx_i;
                    sd += raw_dens[k];
                    sh += raw_height[k];
                    sf += raw_flower[k];
                    sr += raw_rural_w[k];
                    sm += raw_mega_w[k];
                    count += 1.0;
                }
            }
            let out_i = iz * hw + ix;
            dist_dens[out_i] = sd / count;
            dist_h[out_i] = sh / count;
            dist_flw[out_i] = sf / count;
            rural_w[out_i] = sr / count;
            mega_w[out_i] = sm / count;
        }
    }

    let net_grid = PolylineGrid::from_map(map);
    let seawall_table = build_seawall_shore_table(map);
    let obs_dome = LandmarkId::ObservationDome.spec();
    let historic_fort = LandmarkId::HistoricFort.spec();

    let mw = GRASS_MASK_W_PX as usize;
    let mh = GRASS_MASK_H_PX as usize;
    let mask_len = mw * mh;
    let mut dens = vec![0.0_f32; mask_len];
    let mut blade_h = vec![0.0_f32; mask_len];
    let mut flower = vec![0.0_f32; mask_len];
    let mut ao = vec![1.0_f32; mask_len];

    for py in 0..mh {
        let row = py * mw;
        for px in 0..mw {
            let (wx, wz) = px_center_world(px, py);
            let mut mask = sample_coarse_bilinear(&land_grid, wx, wz);
            if mask <= MIN_LAND_MASK {
                continue;
            }
            let mut h = sample_coarse_bilinear(&height_values, wx, wz);
            if h <= MIN_BEACH_HEIGHT_M {
                continue;
            }
            let ny = sample_coarse_bilinear(&normal_y_grid, wx, wz);
            if ny <= MIN_GRASS_NORMAL_Y {
                continue;
            }

            // Defeat 6.25 m heightgrid bilinear bleeding & ~1.95 m mask linear filtering along
            // steep seawalls, coastal cliffs, and bridge shoreline edges.
            if mask < COAST_GUARD_MAX_MASK || h < COAST_GUARD_MAX_HEIGHT_M {
                let exact_mask = map.land_mask(wx, wz);
                if exact_mask <= MIN_LAND_MASK {
                    continue;
                }
                let exact_h = map.height(wx, wz);
                if exact_h <= MIN_BEACH_HEIGHT_M {
                    continue;
                }
                let mut wet_neighbor = false;
                for (ox, oz) in [
                    (COAST_NEIGHBOR_OFFSET_M, 0.0),
                    (-COAST_NEIGHBOR_OFFSET_M, 0.0),
                    (0.0, COAST_NEIGHBOR_OFFSET_M),
                    (0.0, -COAST_NEIGHBOR_OFFSET_M),
                ] {
                    if map.land_mask(wx + ox, wz + oz) <= COAST_NEIGHBOR_MIN_LAND_MASK
                        || map.height(wx + ox, wz + oz) <= COAST_NEIGHBOR_MIN_HEIGHT_M
                    {
                        wet_neighbor = true;
                        break;
                    }
                }
                if wet_neighbor {
                    continue;
                }
                mask = exact_mask;
                h = exact_h;
            }

            let mut d = sample_coarse_bilinear(&dist_dens, wx, wz);
            let mw_val = sample_coarse_bilinear(&mega_w, wx, wz);
            if mw_val > 0.01 {
                // Keep concrete city blocks grass-free; allow blades only on natural park hills & grassy cliff bluffs.
                let dome_d = 1.0
                    - smoothstep(
                        MEGA_DOME_PARK_INNER_R_M,
                        MEGA_DOME_PARK_OUTER_R_M,
                        (wx - obs_dome.x).hypot(wz - obs_dome.z),
                    );
                let fort_d = 1.0
                    - smoothstep(
                        MEGA_FORT_PARK_INNER_R_M,
                        MEGA_FORT_PARK_OUTER_R_M,
                        (wx - historic_fort.x).hypot(wz - historic_fort.z),
                    );
                let coast_fringe = if h >= MEGA_COAST_PARK_MIN_HEIGHT_M {
                    (1.0 - smoothstep(MEGA_COAST_PARK_MIN_LAND, MEGA_COAST_PARK_MAX_LAND, mask))
                        * (1.0 - smoothstep(MEGA_COAST_SLOPE_MIN_NY, MEGA_COAST_SLOPE_MAX_NY, ny))
                } else {
                    0.0
                };
                let mega_park = dome_d.max(fort_d).max(coast_fringe * 0.65);
                d = d.max(mega_park * MEGA_PARK_GRASS_DENSITY * mw_val);
            }
            if d <= 0.004 {
                continue;
            }
            let land_fade = smoothstep(MIN_LAND_MASK, FULL_LAND_MASK, mask);
            let beach_fade = smoothstep(MIN_BEACH_HEIGHT_M, FULL_BEACH_HEIGHT_M, h);
            let slope_fade = smoothstep(MIN_GRASS_NORMAL_Y, FULL_GRASS_NORMAL_Y, ny);
            let alpine_fade = 1.0 - smoothstep(ALPINE_ROCK_START_M, ALPINE_ROCK_END_M, h);
            d *= land_fade * beach_fade * slope_fade * alpine_fade;

            // Boost organic green pocket grass in Urban parks only (never Megalopolis concrete blocks).
            if mw_val < 0.05 && d > 0.02 && d < 0.28 {
                let park_n = value_noise2(wx * 0.012 + 3.1, wz * 0.012 - 2.4);
                let park_boost = smoothstep(0.56, 0.78, park_n) * 0.62;
                d = (d + park_boost * land_fade * slope_fade).min(0.82);
            }

            let rw = sample_coarse_bilinear(&rural_w, wx, wz);
            if rw > RURAL_MIN_BIOME_WEIGHT {
                // Hard-clear cultivated golden wheat/straw oat interiors using exact rotated/warped parcel math.
                d *= rural_parcel_density_mult(wx, wz);
            }

            let (mut net_d, mut curb_h) = net_grid.clearance_factors(wx, wz);
            let road_reach = ROAD_OUTER_CLEAR_PAD_M + CURB_HEIGHT_FEATHER_EXTRA_M;
            let (road_clr, _) = map.road_corridor.query_outer_clearance(wx, wz, road_reach);
            if road_clr < road_reach {
                if road_clr < ROAD_OUTER_CLEAR_PAD_M {
                    net_d = net_d.min(smoothstep(ROAD_INNER_CLEAR_PAD_M, ROAD_OUTER_CLEAR_PAD_M, road_clr));
                }
                let hm = 0.56 + 0.44 * smoothstep(ROAD_INNER_CLEAR_PAD_M, road_reach, road_clr);
                curb_h = curb_h.min(hm);
            }
            let sea_d = seawall_clear_mult(&seawall_table, wx, wz);
            d *= net_d * sea_d;

            let idx = row + px;
            dens[idx] = d;
            let base_h = sample_coarse_bilinear(&dist_h, wx, wz);
            let patch_h = 0.86 + 0.24 * value_noise2(wx * 0.042 - 1.7, wz * 0.042 + 6.3);
            blade_h[idx] = (base_h * patch_h * curb_h * (0.68 + 0.32 * d)).clamp(0.0, 1.0);

            let base_f = sample_coarse_bilinear(&dist_flw, wx, wz);
            let drift_n = value_noise2(wx * 0.032 + 5.1, wz * 0.032 - 3.7);
            let fine_n = value_noise2(wx * 0.11 - 4.2, wz * 0.11 + 8.5);
            flower[idx] = (base_f * smoothstep(0.26, 0.78, drift_n * 0.72 + fine_n * 0.28)).clamp(0.0, 1.0);
        }
    }

    // Cul-de-sac bulbs and northern highway turnaround are already cleared via `map.road_corridor`.
    for st in &map.stations {
        splat_clear_obb(
            &mut dens,
            st.plat_x,
            st.plat_z,
            STATION_HALF_W_M + 0.8,
            STATION_HALF_L_M + 0.8,
            st.plat_yaw_rad,
            1.2,
        );
    }

    splat_district_exclusions_and_ao(&mut dens, &mut ao, districts);
    splat_landmark_exclusions(&mut dens);
    splat_secret_site_exclusions(&mut dens);
    splat_pond_exclusions(&mut dens, map);
    splat_dressing_exclusions_and_ao(&mut dens, &mut ao, dressing);

    let mut mask_rgba = Vec::with_capacity(mask_len * 4);
    for i in 0..mask_len {
        mask_rgba.push((dens[i].clamp(0.0, 1.0) * 255.0).round() as u8);
        mask_rgba.push((blade_h[i].clamp(0.0, 1.0) * 255.0).round() as u8);
        mask_rgba.push((flower[i].clamp(0.0, 1.0) * 255.0).round() as u8);
        mask_rgba.push((ao[i].clamp(0.0, 1.0) * 255.0).round() as u8);
    }

    GrassBakeMaps {
        height_f32_le,
        height_values,
        mask_rgba,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::districts::compute_district_layouts;
    use crate::world::dressing::compute_world_dressing;

    fn sample_mask_at(maps: &GrassBakeMaps, x: f32, z: f32) -> [u8; 4] {
        let px = (((x + WORLD_HALF_W) / WORLD_W * GRASS_MASK_W_PX as f32).floor() as isize)
            .clamp(0, GRASS_MASK_W_PX as isize - 1) as usize;
        let py = (((z + WORLD_HALF_D) / WORLD_D * GRASS_MASK_H_PX as f32).floor() as isize)
            .clamp(0, GRASS_MASK_H_PX as isize - 1) as usize;
        let idx = (py * GRASS_MASK_W_PX as usize + px) * 4;
        [
            maps.mask_rgba[idx],
            maps.mask_rgba[idx + 1],
            maps.mask_rgba[idx + 2],
            maps.mask_rgba[idx + 3],
        ]
    }

    #[test]
    fn grass_maps_match_terrain_grid_and_exclude_water_roads_plazas() {
        let map = IslandMap::new();
        let districts = compute_district_layouts(&map);
        let dressing = compute_world_dressing(&map, &districts);
        let maps = build_grass_bake_maps(&map, &districts, &dressing);

        assert_eq!(maps.height_values.len(), (HEIGHT_MAP_W_PX * HEIGHT_MAP_H_PX) as usize);
        assert_eq!(maps.height_f32_le.len(), maps.height_values.len() * 4);
        assert_eq!(maps.mask_rgba.len(), (GRASS_MASK_W_PX * GRASS_MASK_H_PX * 4) as usize);

        // Verify heightmap samples match map.height vertex-for-vertex on tile corners.
        for &(ix, iz) in &[(0usize, 0usize), (320, 176), (640, 352), (256, 192)] {
            let x = -WORLD_HALF_W + ix as f32 * HEIGHT_MAP_STEP_M;
            let z = -WORLD_HALF_D + iz as f32 * HEIGHT_MAP_STEP_M;
            let got = maps.height_values[iz * HEIGHT_MAP_W_PX as usize + ix];
            let exp = map.height(x, z);
            assert!((got - exp).abs() < 1e-4, "height mismatch at ({x},{z}): {got} vs {exp}");
        }

        // Open ocean must be zero grass.
        assert_eq!(sample_mask_at(&maps, -1950.0, -1050.0)[0], 0);
        // Highway centerline must be cleared.
        let h_mid = map.highway[map.highway.len() / 2];
        assert!(sample_mask_at(&maps, h_mid[0], h_mid[1])[0] <= 2, "highway center had grass");
        // Covered bridge & river center must be cleared.
        assert_eq!(sample_mask_at(&maps, -425.0, 225.0)[0], 0);
        // All standalone river bridge decks and approach touchdowns must be cleared.
        for rb in &map.river_bridges {
            let (ts, te) = IslandMap::river_bridge_touchdown_points(rb);
            for t in [0.05_f32, 0.25, 0.5, 0.75, 0.95] {
                let x = ts[0] + (te[0] - ts[0]) * t;
                let z = ts[1] + (te[1] - ts[1]) * t;
                assert!(
                    sample_mask_at(&maps, x, z)[0] <= 2,
                    "river bridge {} had grass at t={t:.2} ({x:.1},{z:.1})",
                    rb.name
                );
            }
        }
        // CulDeSacsPools circular turnaround asphalt + HouseBlue connecting concrete walkway must be cleared.
        let cds = LandmarkId::CulDeSacsPools.spec();
        assert_eq!(sample_mask_at(&maps, cds.x, cds.z)[0], 0);
        let (sy, cy) = cds.yaw.sin_cos();
        let (bs, bc) = (-0.65_f32).sin_cos();
        let blx = 19.0 + 7.9 * bs;
        let blz = -14.0 + 7.9 * bc;
        let walk_blue_x = cds.x + blx * cy + blz * sy;
        let walk_blue_z = cds.z - blx * sy + blz * cy;
        assert_eq!(
            sample_mask_at(&maps, walk_blue_x, walk_blue_z)[0],
            0,
            "CulDeSacsPools HouseBlue walkway had grass"
        );
        // Paved urban museum & fountain square plazas must be cleared.
        let mu = LandmarkId::CityArtMuseum.spec();
        assert_eq!(sample_mask_at(&maps, mu.x, mu.z)[0], 0);
        let fs = LandmarkId::FountainSquare.spec();
        assert_eq!(sample_mask_at(&maps, fs.x, fs.z)[0], 0);
        // Orchard lawn near spawn (outside MarketStand & Showcase lot) must be lush grass!
        let orch = LandmarkId::AppleOrchardMarket.spec();
        let spawn_m = sample_mask_at(&maps, orch.x + orch.spawn_offset[0], orch.z + orch.spawn_offset[2]);
        assert!(spawn_m[0] >= 200, "orchard spawn lawn should be lush, got {}", spawn_m[0]);
        // Auto showcase lot center must be cleared.
        let (sy, cy) = SHOWCASE_LOT_YAW_RAD.sin_cos();
        assert_eq!(
            sample_mask_at(
                &maps,
                SHOWCASE_ANCHOR_XZ[0] + SHOWCASE_LOT_LOCAL_CX_M * cy,
                SHOWCASE_ANCHOR_XZ[1] - SHOWCASE_LOT_LOCAL_CX_M * sy
            )[0],
            0
        );
        // Canopy shade AO must darken beneath placed pine/oak trees.
        let min_ao = maps.mask_rgba.iter().skip(3).step_by(4).copied().min().unwrap_or(255);
        assert!(min_ao < 180, "expected canopy contact shade AO < 180, got {min_ao}");

        // Solid biome layout floors/decks/cargo/fountains must clear grass density completely.
        let mut solid_checked = 0usize;
        for kinds in dressing.tiles.values() {
            for (&kind, instances) in kinds {
                if !matches!(
                    kind,
                    DressingKind::ParkGazeboPavilion
                        | DressingKind::PlazaKioskFountain
                        | DressingKind::WoodlandTimberCamp
                        | DressingKind::HarborCargoCluster
                        | DressingKind::CoastalDriftwoodDock
                ) {
                    continue;
                }
                for inst in instances {
                    let d = sample_mask_at(&maps, inst.x, inst.z)[0];
                    assert_eq!(
                        d, 0,
                        "{kind:?} at ({:.1},{:.1}) still has grass density {d}",
                        inst.x, inst.z
                    );
                    solid_checked += 1;
                }
            }
        }
        assert!(solid_checked >= 40, "expected >= 40 solid layout centers cleared, got {solid_checked}");
    }

    #[test]
    fn grass_maps_exclude_all_three_ponds() {
        let map = IslandMap::new();
        let districts = compute_district_layouts(&map);
        let dressing = compute_world_dressing(&map, &districts);
        let maps = build_grass_bake_maps(&map, &districts, &dressing);

        assert_eq!(map.ponds.len(), 3, "expected 3 canonical freshwater ponds");
        for p in &map.ponds {
            for &(ox, oz) in &[
                (0.0_f32, 0.0_f32),
                (p.rx_m * 0.75, 0.0),
                (-p.rx_m * 0.75, 0.0),
                (0.0, p.rz_m * 0.75),
                (0.0, -p.rz_m * 0.75),
            ] {
                let d = sample_mask_at(&maps, p.x + ox, p.z + oz)[0];
                assert_eq!(
                    d, 0,
                    "pond {} had grass density {d} at ({:.1},{:.1})",
                    p.slug,
                    p.x + ox,
                    p.z + oz
                );
            }
        }
    }

    #[test]
    fn megalopolis_grass_restricted_to_natural_park_hills() {
        let map = IslandMap::new();
        let districts = compute_district_layouts(&map);
        let dressing = compute_world_dressing(&map, &districts);
        let maps = build_grass_bake_maps(&map, &districts, &dressing);

        // Concrete Megalopolis city-block plateau must stay strictly grass-free.
        let mut plateau_checked = 0usize;
        for &(x, z) in &[
            (1320.0_f32, -260.0_f32),
            (1420.0, -140.0),
            (1260.0, -400.0),
            (1380.0, 20.0),
        ] {
            if map.district_at(x, z) == District::Megalopolis && map.land_mask(x, z) > 0.5 {
                let d = sample_mask_at(&maps, x, z)[0];
                assert_eq!(d, 0, "Megalopolis concrete block at ({x},{z}) had grass density {d}");
                plateau_checked += 1;
            }
        }
        assert!(plateau_checked >= 3, "expected >= 3 inland Megalopolis plateau probes");

        // ObservationDome headland hill and HistoricFort eastern bluff retain park grass outside their pads.
        let dome = LandmarkId::ObservationDome.spec();
        let fort = LandmarkId::HistoricFort.spec();
        let dome_hill_max = (0..16)
            .map(|i| {
                let ang = i as f32 * std::f32::consts::TAU / 16.0;
                sample_mask_at(&maps, dome.x + ang.cos() * 58.0, dome.z + ang.sin() * 58.0)[0]
            })
            .max()
            .unwrap_or(0);
        assert!(
            dome_hill_max >= 120,
            "expected ObservationDome hillside grass >= 120, got {dome_hill_max}"
        );
        let fort_bluff_max = (0..16)
            .map(|i| {
                let ang = i as f32 * std::f32::consts::TAU / 16.0;
                sample_mask_at(&maps, fort.x + ang.cos() * 52.0, fort.z + ang.sin() * 52.0)[0]
            })
            .max()
            .unwrap_or(0);
        assert!(
            fort_bluff_max >= 100,
            "expected HistoricFort bluff grass >= 100, got {fort_bluff_max}"
        );
    }

    #[test]
    fn grass_maps_exclude_caves_coasts_bay_bridges_and_align_rural_parcels() {
        use crate::world::caves::geometry::cave_interior_floor_local_bounds;
        use crate::world::caves::registry::local_to_world_arr;

        let map = IslandMap::new();
        let districts = compute_district_layouts(&map);
        let dressing = compute_world_dressing(&map, &districts);
        let maps = build_grass_bake_maps(&map, &districts, &dressing);

        // 1. All 12 caves must have strictly zero grass density across interior & exterior footprints.
        for spec in &SECRET_SITES {
            let (lmin, lmax) = cave_interior_floor_local_bounds(spec);
            let mut lx = lmin[0];
            while lx <= lmax[0] + 0.01 {
                let mut lz = lmin[1];
                while lz <= lmax[1] + 0.01 {
                    let w = local_to_world_arr(
                        [spec.x_m, 0.0, spec.z_m],
                        spec.yaw_rad,
                        [lx.min(lmax[0]), 0.0, lz.min(lmax[1])],
                    );
                    let d = sample_mask_at(&maps, w[0], w[2])[0];
                    assert_eq!(d, 0, "cave {:?} had grass {d} at ({:.1},{:.1})", spec.id, w[0], w[2]);
                    lz += 2.0;
                }
                lx += 2.0;
            }
        }

        // 2. All bay bridges & approaches must stay strictly grass-free across deck + abutment flank margins.
        for b in &map.bridges {
            let (ts, te) = bridge_touchdown_points(b);
            let dx = te[0] - ts[0];
            let dz = te[1] - ts[1];
            let len = dx.hypot(dz).max(1.0);
            let rx = -dz / len;
            let rz = dx / len;
            for t in [0.02_f32, 0.15, 0.5, 0.85, 0.98] {
                let bx = ts[0] + dx * t;
                let bz = ts[1] + dz * t;
                for lat in [-(b.half_width + 2.0), 0.0, b.half_width + 2.0] {
                    let d = sample_mask_at(&maps, bx + rx * lat, bz + rz * lat)[0];
                    assert_eq!(
                        d, 0,
                        "bay bridge {} had grass {d} at t={t:.2} lat={lat:.1}",
                        b.name
                    );
                }
            }
        }

        // 3. No grass pixel may land on ocean/low-beach water cells.
        let mw = GRASS_MASK_W_PX as usize;
        let mh = GRASS_MASK_H_PX as usize;
        for py in (0..mh).step_by(4) {
            for px in (0..mw).step_by(4) {
                let d = maps.mask_rgba[(py * mw + px) * 4];
                if d > 0 {
                    let (wx, wz) = px_center_world(px, py);
                    assert!(
                        map.land_mask(wx, wz) > MIN_LAND_MASK - 1e-4,
                        "grass {d} on water land_mask={} at ({wx:.1},{wz:.1})",
                        map.land_mask(wx, wz)
                    );
                    assert!(
                        map.height(wx, wz) > MIN_BEACH_HEIGHT_M - 1e-4,
                        "grass {d} on low coast h={} at ({wx:.1},{wz:.1})",
                        map.height(wx, wz)
                    );
                }
            }
        }

        // 4. Rural rotated+warped parcel classifier suppresses < 0.56 interiors and keeps >= 0.56 lush.
        let mut saw_suppressed = false;
        let mut saw_pasture = false;
        for iz in -4..=4 {
            for ix in -4..=4 {
                let wx = -520.0 + ix as f32 * 52.0;
                let wz = 140.0 + iz as f32 * 48.0;
                let (rx, rz) = rural_parcel_coords(wx, wz);
                let edge = rx
                    .rem_euclid(RURAL_PARCEL_W_M)
                    .min(RURAL_PARCEL_W_M - rx.rem_euclid(RURAL_PARCEL_W_M))
                    .min(rz.rem_euclid(RURAL_PARCEL_D_M).min(RURAL_PARCEL_D_M - rz.rem_euclid(RURAL_PARCEL_D_M)));
                if edge < 8.0 {
                    continue;
                }
                let h = glsl_hash21(
                    (rx / RURAL_PARCEL_W_M).floor() + RURAL_PARCEL_HASH_OFFSET_XZ[0],
                    (rz / RURAL_PARCEL_D_M).floor() + RURAL_PARCEL_HASH_OFFSET_XZ[1],
                );
                let m = rural_parcel_density_mult(wx, wz);
                if h < RURAL_PASTURE_HASH_MIN {
                    assert_eq!(m, 0.0, "expected bare wheat/oat interior suppressed at ({wx},{wz}) h={h}");
                    saw_suppressed = true;
                } else {
                    assert_eq!(m, 1.0, "expected pasture/hayfield interior kept at ({wx},{wz}) h={h}");
                    saw_pasture = true;
                }
            }
        }
        assert!(saw_suppressed && saw_pasture, "expected both bare and pasture rural parcels sampled");
    }
}
