//! Canonical pure-Rust hydrology specification, monotonic downhill water profiles, waterfall
//! escarpment/plunge-pool registry, and unified valley-carve + broad-embankment terrain sculptor
//! (Godot-free).
//!
//! Single source of truth consumed by `map/heightfield.rs`, `map/mod.rs`, `map/networks.rs`,
//! `map/map_render.rs`, `river_mesh.rs`, `grass_maps.rs`, and `dressing/*`.
//!
//! Invariants:
//! - Every inland stream, plunge pool, and pond/tarn uses one shared cross-section & footprint
//!   definition for BOTH terrain sculpting and water mesh generation, guaranteeing that outer water
//!   mesh edges stay tucked inside solid dry banks even across `6.25 m` baked terrain triangles.
//! - All 6 stream profiles are strictly monotonically non-increasing downhill (`ys[i + 1] <= ys[i]`).
//! - Multi-stream confluences, pond spillways, and plunge-pool outflows suppress overlapping bank
//!   embankments via `(1 - total_carve_w)` and take the deepest channel carve (`min`), preventing
//!   Voronoi creases or dams at junctions.
//! - Coastal river/waterfall outlets extend channel carving smoothly below `SEA_LEVEL` past
//!   `land_mask == 0` while fading embankments to zero near shore (zero grass berms or jetties).

use crate::world::map::coastline::{
    SEA_LEVEL, land_mask, landmark_coast_anchors, lerp, smoothstep,
};
use crate::world::map::heightfield::{
    RIDGE_CASCADE_CLIFF_BOT_M, RIDGE_CASCADE_CLIFF_END_S_M, RIDGE_CASCADE_CLIFF_START_S_M,
    RIDGE_CASCADE_CLIFF_TOP_M, RIDGE_CASCADE_DROP_A_XZ, RIDGE_CASCADE_DROP_B_XZ,
    SW_WF_LOWER_END_DZ_M, SW_WF_LOWER_START_DZ_M, SW_WF_MID_BOT_H_M, SW_WF_MID_TOP_H_M,
    SW_WF_UPPER_END_DZ_M, SW_WF_UPPER_H_M, SW_WF_UPPER_START_DZ_M, eval_sw_waterfall_ledge_h,
};
use crate::world::map::PondSpec;
use std::f32::consts::TAU;

/// Canonical identifier for every authored river, tributary, cascade, and waterfall stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum StreamId {
    RiverMain = 0,
    RiverBranchNorth = 1,
    RiverBranchSouth = 2,
    WaterfallWest = 3,
    WaterfallEast = 4,
    RidgeCascade = 5,
}

impl StreamId {
    /// Total count of canonical island streams.
    pub const COUNT: usize = 6;

    /// All canonical stream identifiers in index order.
    pub const ALL: [StreamId; Self::COUNT] = [
        Self::RiverMain,
        Self::RiverBranchNorth,
        Self::RiverBranchSouth,
        Self::WaterfallWest,
        Self::WaterfallEast,
        Self::RidgeCascade,
    ];

    /// Human-readable identifier used in tests and diagnostics.
    #[inline]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::RiverMain => "river_main",
            Self::RiverBranchNorth => "river_branch_n",
            Self::RiverBranchSouth => "river_branch_s",
            Self::WaterfallWest => "waterfall_west",
            Self::WaterfallEast => "waterfall_east",
            Self::RidgeCascade => "ridge_cascade",
        }
    }

    /// True if this stream is the broad main Rural valley river (`RiverMain`).
    #[inline]
    pub const fn is_main(self) -> bool {
        matches!(self, Self::RiverMain)
    }

    /// True if this stream can emit rocky waterfall cliff sheets and plunge pools.
    #[inline]
    pub const fn is_waterfall_source(self) -> bool {
        matches!(
            self,
            Self::WaterfallWest | Self::WaterfallEast | Self::RidgeCascade
        )
    }

    /// True if this stream terminates directly in open ocean/cove water at `SEA_LEVEL`.
    #[inline]
    pub const fn has_ocean_outlet(self) -> bool {
        matches!(
            self,
            Self::RiverMain | Self::WaterfallWest | Self::WaterfallEast
        )
    }
}

/// Complete physical cross-section profile shared across terrain sculpting, water meshing,
/// `water_surface_at`, atlas rendering, grass exclusion, and natural dressing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StreamHydrologySpec {
    /// Canonical open-water half-width at full downstream development (meters).
    pub wetted_half_w_m: f32,
    /// Upstream width scale factor at arc fraction `0.0` (ramps to `1.0` over first 35% of arc).
    pub taper_start_frac: f32,
    /// Constant lateral tuck added beyond local `wetted_half_w` so water mesh outer edges sit
    /// strictly inside the solid dry bank plateau across all `6.25 m` terrain tile alignments.
    pub mesh_tuck_extra_m: f32,
    /// Carved channel bed depth below `water_y` across the flat/U-shaped channel floor (meters).
    pub bed_depth_m: f32,
    /// Minimum dry bank elevation above `water_y` enforced across the bank crest plateau (meters).
    pub bank_freeboard_m: f32,
    /// Horizontal transition width from wetted shoreline (`h = water_y`) to inner bank crest (meters).
    pub bank_rise_m: f32,
    /// Width of the guaranteed dry bank crest plateau (`> 8.84 m` diagonal of `6.25 m` terrain quad).
    pub crest_plateau_m: f32,
    /// Broad outer valley flank blend width returning raised embankments gently to natural relief (meters).
    pub flank_outer_extra_m: f32,
    /// Maximum uphill valley-cut wall slope (`dy / dx`) carving natural canyon walls through high hills.
    pub cut_wall_slope: f32,
    /// Horizontal surface current speed in meters per second.
    pub flow_speed_mps: f32,
}

/// Canonical cross-section lookup for all 6 island streams.
#[inline]
pub const fn stream_spec(id: StreamId) -> StreamHydrologySpec {
    match id {
        StreamId::RiverMain => StreamHydrologySpec {
            wetted_half_w_m: 22.0,
            taper_start_frac: 1.0,
            mesh_tuck_extra_m: 4.8,
            bed_depth_m: 1.95,
            bank_freeboard_m: 1.65,
            bank_rise_m: 2.0,
            crest_plateau_m: 9.6,
            flank_outer_extra_m: 38.0,
            cut_wall_slope: 1.15,
            flow_speed_mps: 2.2,
        },
        StreamId::RiverBranchNorth | StreamId::RiverBranchSouth => StreamHydrologySpec {
            wetted_half_w_m: 10.0,
            taper_start_frac: 0.84,
            mesh_tuck_extra_m: 4.2,
            bed_depth_m: 1.85,
            bank_freeboard_m: 1.95,
            bank_rise_m: 2.0,
            crest_plateau_m: 9.4,
            flank_outer_extra_m: 32.0,
            cut_wall_slope: 0.90,
            flow_speed_mps: 3.0,
        },
        StreamId::WaterfallWest | StreamId::WaterfallEast => StreamHydrologySpec {
            wetted_half_w_m: 9.0,
            taper_start_frac: 0.90,
            mesh_tuck_extra_m: 4.2,
            bed_depth_m: 1.65,
            bank_freeboard_m: 1.45,
            bank_rise_m: 2.0,
            crest_plateau_m: 9.4,
            flank_outer_extra_m: 28.0,
            cut_wall_slope: 0.95,
            flow_speed_mps: 3.0,
        },
        StreamId::RidgeCascade => StreamHydrologySpec {
            wetted_half_w_m: 8.0,
            taper_start_frac: 0.88,
            mesh_tuck_extra_m: 4.2,
            bed_depth_m: 1.55,
            bank_freeboard_m: 1.90,
            bank_rise_m: 2.0,
            crest_plateau_m: 9.4,
            flank_outer_extra_m: 28.0,
            cut_wall_slope: 0.95,
            flow_speed_mps: 3.0,
        },
    }
}

/// Canonical `(wetted_half_w_m, mesh_half_w_m)` at normalized downstream arc fraction `frac ∈ [0, 1]`.
/// Shared identically by terrain channel sculpting and `river_mesh.rs` ribbon extrusion.
#[inline]
pub fn stream_half_widths_at(id: StreamId, frac: f32) -> (f32, f32) {
    let spec = stream_spec(id);
    let ramp = (frac * 2.85).clamp(0.0, 1.0);
    let scale = lerp(spec.taper_start_frac, 1.0, ramp);
    let wetted = spec.wetted_half_w_m * scale;
    (wetted, wetted + spec.mesh_tuck_extra_m)
}

/// Canonical organic oval radius multiplier shared by pond terrain sculpting, `WaterSheet`,
/// `BankRim`, and `water_surface_at` so water shorelines match carved pond bowls identically.
#[inline]
pub fn pond_radius_scale(angle_rad: f32, phase: f32) -> f32 {
    1.0 + 0.045 * (angle_rad * 3.0 + phase).sin() + 0.03 * (angle_rad * 2.0 - phase * 0.7).cos()
}

/// Canonical organic phase seed for one pond's shoreline shape.
#[inline]
pub fn pond_shape_phase(pond: &PondSpec) -> f32 {
    pond.x * 0.017 + pond.z * 0.023
}

/// Compute normalized organic pond radius `q` (`1.0` = visible shoreline) and effective local
/// radial scale in meters at `(x, z)`.
#[inline]
pub fn pond_organic_radius(pond: &PondSpec, x: f32, z: f32) -> (f32, f32) {
    let dx = x - pond.x;
    let dz = z - pond.z;
    let ex = dx / pond.rx_m.max(1.0);
    let ez = dz / pond.rz_m.max(1.0);
    let ell_r = ex.hypot(ez);
    let ang = ez.atan2(ex);
    let shape = pond_radius_scale(ang, pond_shape_phase(pond));
    let q = ell_r / shape.max(0.5);
    let (sa, ca) = ang.sin_cos();
    let dir_r_m = (ca * pond.rx_m).hypot(sa * pond.rz_m) * shape;
    (q, dir_r_m.max(1.0))
}

/// Canonical pond cross-section constants (meters).
pub const POND_BED_DEPTH_M: f32 = 2.25;
pub const POND_BANK_FREEBOARD_M: f32 = 0.95;
pub const POND_BANK_RISE_M: f32 = 2.1;
pub const POND_MESH_TUCK_EXTRA_M: f32 = 3.6;
pub const POND_CREST_PLATEAU_M: f32 = 9.4;
pub const POND_FLANK_OUTER_EXTRA_M: f32 = 20.0;
pub const POND_CUT_WALL_SLOPE: f32 = 0.80;

/// Minimum slope (`dy / horiz_m`) required to classify a waterfall drop escarpment (~20 deg).
/// Eliminates false waterfalls on gentle grassy hillsides (`8.5..13 deg`).
pub const WATERFALL_MIN_SLOPE: f32 = 0.36;
/// Minimum total vertical drop in meters for a waterfall plunge sheet.
pub const WATERFALL_MIN_DROP_M: f32 = 4.5;
/// Flush foam elevation for ocean-level waterfall plunge pools above `SEA_LEVEL` (`<= 0.18 m`).
pub const OCEAN_PLUNGE_POOL_Y_M: f32 = SEA_LEVEL + 0.06;
/// Small horizontal advance past dry cliff toe for ocean waterfall splash zones.
pub const OCEAN_PLUNGE_ADVANCE_M: f32 = 2.5;
/// Recessed floor depth carved beneath inland plunge pools (meters).
pub const PLUNGE_POOL_BED_DEPTH_M: f32 = 2.3;
/// Minimum dry bank rim elevation above inland plunge pool water surface (meters).
pub const PLUNGE_POOL_BANK_FREEBOARD_M: f32 = 1.75;
/// Horizontal rise from plunge pool wetted edge to inner dry rim crest (meters).
pub const PLUNGE_POOL_BANK_RISE_M: f32 = 2.0;
/// Lateral tuck added to inland plunge pool mesh radius so outer rim vertices stay buried in bank.
pub const PLUNGE_POOL_MESH_TUCK_EXTRA_M: f32 = 3.4;
/// Dry rim plateau width around inland plunge pools (`> 8.84 m` terrain cell diagonal).
pub const PLUNGE_POOL_CREST_PLATEAU_M: f32 = 9.4;
/// Outer flank blend width around inland plunge pools (meters).
pub const PLUNGE_POOL_FLANK_OUTER_EXTRA_M: f32 = 26.0;
/// Cut wall slope around inland plunge pool canyon alcoves.
pub const PLUNGE_POOL_CUT_WALL_SLOPE: f32 = 1.05;
/// Submerged ocean cove floor carved beneath ocean waterfall plunge pools and outlet channels.
pub const OCEAN_COVE_FLOOR_Y_M: f32 = -2.2;
/// Minimum centerline swim depth reported for rivers in `water_surface_at`.
pub const RIVER_MIN_SWIM_DEPTH_M: f32 = 1.25;
/// Main river confluence target floor elevation in meters.
const RIVER_MAIN_CONFLUENCE_TARGET_Y_M: f32 = 9.2;
/// Main river estuary mouth elevation just above `SEA_LEVEL` in meters.
pub const RIVER_MOUTH_Y_M: f32 = SEA_LEVEL + 0.02;
/// Maximum resampled polyline segment spacing for waterfall drop detection (matches `river_mesh.rs`).
pub const STREAM_RESAMPLE_STEP_M: f32 = 7.0;

/// Canonical authored/detected waterfall plunge sheet descriptor shared by terrain & mesh builders.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WaterfallDropSpec {
    pub stream_id: StreamId,
    /// World-space `[x, y, z]` at the top cliff lip where the upstream shelf meets the waterfall.
    pub top: [f32; 3],
    /// World-space `[x, y, z]` at the plunge base entering the plunge pool.
    pub bot: [f32; 3],
    /// Horizontal downstream unit direction `[dx, dz]` of the waterfall face.
    pub fwd_xz: [f32; 2],
    /// Half-width of the falling water sheet in meters.
    pub half_width_m: f32,
    /// Arc distance along the stream polyline where the steep drop starts (meters).
    pub start_arc_m: f32,
    /// Arc distance along the stream polyline where the steep drop ends (meters).
    pub end_arc_m: f32,
    /// True when the waterfall plunges directly into open ocean/cove water.
    pub reaches_ocean: bool,
}

/// Canonical plunge pool basin descriptor shared by terrain sculpting, water meshing,
/// `water_surface_at`, terrain shader `water_sdf`, grass exclusions, and dressing clearances.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlungePoolSpec {
    pub stream_id: StreamId,
    pub cx: f32,
    pub cz: f32,
    pub water_y_m: f32,
    /// Open-water wetted pool radius in meters.
    pub wetted_radius_m: f32,
    /// Outer radius of the rendered pool water mesh (tucked into carved rim when inland).
    pub mesh_radius_m: f32,
    /// Downstream outflow direction unit vector `[dx, dz]`.
    pub fwd_xz: [f32; 2],
    /// True when this pool sits in open ocean/cove water at `SEA_LEVEL`.
    pub is_ocean_pool: bool,
}

/// Precomputed per-stream lookup acceleration data stored inside [`HydrologyIndex`].
#[derive(Debug, Clone)]
pub struct StreamIndexEntry {
    pub id: StreamId,
    pub pts: Vec<[f32; 2]>,
    pub ys: Vec<f32>,
    pub arc_fracs: Vec<f32>,
    pub total_len_m: f32,
    /// Padded world AABB `[min_x, max_x, min_z, max_z]` including outer valley flanks.
    pub aabb: [f32; 4],
}

/// Unified pure-Rust hydrology spatial & sculpting index built once during `IslandMap::new()`.
#[derive(Debug, Clone)]
pub struct HydrologyIndex {
    pub streams: Vec<StreamIndexEntry>,
    pub drops: Vec<WaterfallDropSpec>,
    pub plunge_pools: Vec<PlungePoolSpec>,
    pub ponds: Vec<PondSpec>,
    /// Padded AABBs `[min_x, max_x, min_z, max_z]` parallel to `ponds`.
    pub(crate) pond_aabbs: Vec<[f32; 4]>,
    /// Padded AABBs `[min_x, max_x, min_z, max_z]` parallel to `plunge_pools`.
    pub(crate) pool_aabbs: Vec<[f32; 4]>,
}

impl HydrologyIndex {
    /// Empty placeholder used transiently before hydrology profiles settle in `IslandMap::new()`.
    pub fn empty() -> Self {
        Self {
            streams: Vec::new(),
            drops: Vec::new(),
            plunge_pools: Vec::new(),
            ponds: Vec::new(),
            pond_aabbs: Vec::new(),
            pool_aabbs: Vec::new(),
        }
    }

    /// Construct the canonical hydrology index from finalized stream polylines, water profiles, and ponds.
    pub fn build(
        stream_data: [(StreamId, &[[f32; 2]], &[f32]); StreamId::COUNT],
        ponds: Vec<PondSpec>,
    ) -> Self {
        let mut streams = Vec::with_capacity(StreamId::COUNT);
        let mut drops = Vec::new();
        let mut plunge_pools = Vec::new();

        for (id, pts, ys) in stream_data {
            let spec = stream_spec(id);
            let mut arcs = Vec::with_capacity(pts.len());
            let mut acc = 0.0_f32;
            arcs.push(0.0);
            for w in pts.windows(2) {
                acc += (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
                arcs.push(acc);
            }
            let total_len_m = acc.max(1.0);
            let arc_fracs: Vec<f32> = arcs.iter().map(|&a| (a / total_len_m).clamp(0.0, 1.0)).collect();

            let pad = spec.wetted_half_w_m
                + spec.bank_rise_m
                + spec.crest_plateau_m
                + spec.flank_outer_extra_m
                + 8.0;
            let (mut min_x, mut max_x, mut min_z, mut max_z) =
                (f32::INFINITY, f32::NEG_INFINITY, f32::INFINITY, f32::NEG_INFINITY);
            for p in pts {
                min_x = min_x.min(p[0] - pad);
                max_x = max_x.max(p[0] + pad);
                min_z = min_z.min(p[1] - pad);
                max_z = max_z.max(p[1] + pad);
            }
            if id.is_waterfall_source() {
                detect_stream_drops_and_pools(id, pts, ys, &mut drops, &mut plunge_pools);
            }
            streams.push(StreamIndexEntry {
                id,
                pts: pts.to_vec(),
                ys: ys.to_vec(),
                arc_fracs,
                total_len_m,
                aabb: [min_x, max_x, min_z, max_z],
            });
        }

        let pond_aabbs = ponds
            .iter()
            .map(|p| {
                let extra = POND_BANK_RISE_M
                    + POND_CREST_PLATEAU_M
                    + POND_FLANK_OUTER_EXTRA_M
                    + 6.0;
                let rx = p.rx_m * 1.10 + extra;
                let rz = p.rz_m * 1.10 + extra;
                [p.x - rx, p.x + rx, p.z - rz, p.z + rz]
            })
            .collect();

        let pool_aabbs = plunge_pools
            .iter()
            .map(|p| {
                let pad = if p.is_ocean_pool {
                    p.wetted_radius_m + 22.0
                } else {
                    p.wetted_radius_m
                        + PLUNGE_POOL_BANK_RISE_M
                        + PLUNGE_POOL_CREST_PLATEAU_M
                        + PLUNGE_POOL_FLANK_OUTER_EXTRA_M
                        + 6.0
                };
                let max_z_extra = if p.is_ocean_pool { 75.0 } else { 0.0 };
                [p.cx - pad, p.cx + pad, p.cz - pad, p.cz + pad + max_z_extra]
            })
            .collect();

        Self {
            streams,
            drops,
            plunge_pools,
            ponds,
            pond_aabbs,
            pool_aabbs,
        }
    }

    /// Return `(min_dist_sq, wetted_half_w_m, is_main, stream_id)` for the nearest stream centerline.
    pub fn nearest_stream(&self, x: f32, z: f32) -> (f32, f32, bool, StreamId) {
        let mut best_d_sq = f32::MAX;
        let mut best_w = stream_spec(StreamId::RiverMain).wetted_half_w_m;
        let mut best_id = StreamId::RiverMain;
        for entry in &self.streams {
            let (d_sq, _, _, _) = project_onto_stream(entry, x, z);
            if d_sq < best_d_sq {
                best_d_sq = d_sq;
                best_w = stream_spec(entry.id).wetted_half_w_m;
                best_id = entry.id;
            }
        }
        (best_d_sq, best_w, best_id.is_main(), best_id)
    }

    /// Check if `(x, z)` lies within `margin_m` of any plunge pool wetted basin.
    #[inline]
    pub fn in_any_plunge_pool(&self, x: f32, z: f32, margin_m: f32) -> bool {
        for p in &self.plunge_pools {
            let r = (p.wetted_radius_m + margin_m).max(0.5);
            let dx = x - p.cx;
            let dz = z - p.cz;
            if dx * dx + dz * dz < r * r {
                return true;
            }
        }
        false
    }

    /// Return a smooth road/lot grading gate (`0.0` inside any stream bank crest, plunge pool rim,
    /// or pond rim; `1.0` cleanly outside) so road/lot grading never cuts or fills water valleys.
    pub fn road_and_lot_gate(&self, x: f32, z: f32) -> f32 {
        let mut gate = 1.0_f32;

        for entry in &self.streams {
            if !aabb_contains(entry.aabb, x, z) {
                continue;
            }
            let (d_sq, _, frac, _) = project_onto_stream(entry, x, z);
            let spec = stream_spec(entry.id);
            let (wetted_hw, _) = stream_half_widths_at(entry.id, frac);
            let inner = wetted_hw + spec.bank_rise_m + spec.crest_plateau_m * 0.85;
            let outer = inner + 8.0;
            if d_sq < outer * outer {
                gate = gate.min(smoothstep(inner, outer, d_sq.sqrt()));
            }
        }

        for (i, pool) in self.plunge_pools.iter().enumerate() {
            if !aabb_contains(self.pool_aabbs[i], x, z) {
                continue;
            }
            let d = (x - pool.cx).hypot(z - pool.cz);
            let inner = pool.wetted_radius_m + PLUNGE_POOL_BANK_RISE_M + PLUNGE_POOL_CREST_PLATEAU_M * 0.85;
            let outer = inner + 8.0;
            if d < outer {
                gate = gate.min(smoothstep(inner, outer, d));
            }
        }

        for (i, pond) in self.ponds.iter().enumerate() {
            if !aabb_contains(self.pond_aabbs[i], x, z) {
                continue;
            }
            let (q, dir_r_m) = pond_organic_radius(pond, x, z);
            let signed_m = (q - 1.0) * dir_r_m;
            let inner = POND_BANK_RISE_M + POND_CREST_PLATEAU_M * 0.90;
            let outer = inner + 8.0;
            if signed_m < outer {
                gate = gate.min(smoothstep(inner, outer, signed_m));
            }
        }

        gate
    }

    /// Unified two-pass hydrology terrain sculptor (valley embankments + channel/pool/pond carving).
    ///
    /// Pass 1 computes the combined channel/basin carve weight `total_carve_w` across ALL active
    /// streams, plunge pools, and ponds, and applies broad valley flank embankments ONLY where
    /// terrain sits below the required bank freeboard (suppressed by `1 - total_carve_w` at
    /// confluences/spillways/outflows, faded off near ocean shores, and honoring `pad_gate` on
    /// distant outer skirts so no landmark pad center shifts).
    ///
    /// Pass 2 carves every active stream bed, waterfall cliff chute, plunge pool basin, coastal
    /// outlet channel, and pond bowl, taking the smooth/deepest channel at intersections so
    /// confluences and spillways connect seamlessly with zero dams or Voronoi ridges.
    pub fn sculpt_terrain_height(
        &self,
        x: f32,
        z: f32,
        mask: f32,
        h_in: f32,
        pad_gate: f32,
    ) -> f32 {
        if self.streams.is_empty() && self.ponds.is_empty() {
            return h_in;
        }

        let coast_embank_fade = smoothstep(0.015, 0.13, mask);
        let coast_carve_fade = smoothstep(-0.14, -0.02, mask);

        let mut total_carve_w = 0.0_f32;
        let mut max_embank_raise = 0.0_f32;
        let mut max_cut_wall_drop = 0.0_f32;
        let mut best_carved_h = f32::INFINITY;

        // 1. Evaluate all active streams (within padded AABB).
        for entry in &self.streams {
            if !aabb_contains(entry.aabb, x, z) {
                continue;
            }
            let (d_sq, wy, frac, _, end_overshoot_m) = project_onto_stream_ext(entry, x, z);
            let spec = stream_spec(entry.id);
            let (wetted_hw, _) = stream_half_widths_at(entry.id, frac);
            let crest_in = wetted_hw + spec.bank_rise_m;
            let crest_out = crest_in + spec.crest_plateau_m;
            let flank_outer = crest_out + spec.flank_outer_extra_m;
            if d_sq >= flank_outer * flank_outer {
                continue;
            }
            // Prevent circular end-cap moats from carving behind a confluence start/end into an
            // adjacent stream's dry outer bank (keep only open coastal ocean outlets uncapped).
            let allow_end_cap_carve = entry.id.has_ocean_outlet() && frac >= 0.98;
            let cap_fade = if allow_end_cap_carve || end_overshoot_m <= 0.0 {
                1.0
            } else {
                smoothstep(0.35, 0.0, end_overshoot_m)
            };
            if cap_fade <= 0.001 {
                continue;
            }
            let d = d_sq.sqrt();
            let is_ocean_mouth = entry.id.has_ocean_outlet() && wy <= SEA_LEVEL + 0.45 && mask < 0.08;
            let local_carve_gate = (if entry.id.has_ocean_outlet() {
                coast_carve_fade
            } else {
                smoothstep(-0.02, 0.04, mask)
            }) * cap_fade;
            if local_carve_gate <= 0.001 {
                continue;
            }

            // Channel interior carve weight (1.0 inside wetted channel, fading smoothly across bank rise).
            let bed_edge = (wetted_hw - 3.0).max(wetted_hw * 0.58);
            let chan_w = smoothstep(crest_in, wetted_hw * 0.96, d) * local_carve_gate;
            total_carve_w = total_carve_w.max(chan_w);

            // Bank crest elevation target.
            let crest_y = wy + spec.bank_freeboard_m;

            // Broad natural valley flank embankment where terrain dips below `crest_y`.
            let local_embank_fade = if is_ocean_mouth {
                0.0
            } else if entry.id.has_ocean_outlet() {
                coast_embank_fade * smoothstep(SEA_LEVEL + 0.15, SEA_LEVEL + 1.2, wy) * cap_fade
            } else {
                coast_embank_fade * cap_fade
            };
            if local_embank_fade > 0.001 && h_in < crest_y {
                let flank_w = if d <= crest_out {
                    1.0
                } else {
                    // Protect distant landmark pad centers on outer flank skirts.
                    smoothstep(flank_outer, crest_out, d) * pad_gate
                };
                let raise = (crest_y - h_in) * flank_w * local_embank_fade;
                if raise > max_embank_raise {
                    max_embank_raise = raise;
                }
            }

            // Natural canyon wall cut when high terrain towers above `crest_y` outside `crest_in`.
            if d > crest_in && d < flank_outer && h_in > crest_y {
                let wall_cap = crest_y + (d - crest_in) * spec.cut_wall_slope;
                if h_in > wall_cap {
                    // Smooth C1 blend near upper lip so cut valley rims look natural, never razor-edged.
                    let wall_fade = smoothstep(flank_outer, crest_in + 6.0, d) * pad_gate;
                    let drop = (h_in - wall_cap) * wall_fade * local_carve_gate;
                    if drop > max_cut_wall_drop {
                        max_cut_wall_drop = drop;
                    }
                }
            }

            // Channel cross-section elevation for `d <= crest_in`:
            //   0..bed_edge: flat-ish U bed at `wy - bed_depth_m`
            //   bed_edge..wetted_hw: smooth concave bed wall up to `wy`
            //   wetted_hw..crest_in: smooth crisp bank wall from `wy` to `crest_y`
            if d <= crest_in {
                let bed_y = if is_ocean_mouth {
                    (wy - spec.bed_depth_m).min(OCEAN_COVE_FLOOR_Y_M)
                } else {
                    wy - spec.bed_depth_m
                };
                let cross_y = if d <= bed_edge {
                    bed_y
                } else if d <= wetted_hw {
                    let t = smoothstep(bed_edge, wetted_hw, d);
                    lerp(bed_y, wy, t)
                } else {
                    let t = smoothstep(wetted_hw, crest_in, d);
                    let upper_target = if is_ocean_mouth {
                        h_in.min(OCEAN_COVE_FLOOR_Y_M + 0.6)
                    } else {
                        crest_y.max(h_in.min(crest_y + 1.8))
                    };
                    lerp(wy, upper_target, t)
                };
                let h_cand = lerp(h_in, cross_y, local_carve_gate);
                if h_cand < best_carved_h {
                    best_carved_h = h_cand;
                }
            }
        }

        // 2. Evaluate all active plunge pools (inland recessed basins + open ocean cove pockets).
        for (i, pool) in self.plunge_pools.iter().enumerate() {
            if !aabb_contains(self.pool_aabbs[i], x, z) {
                continue;
            }
            if pool.is_ocean_pool {
                // Carve deep open cove pocket at the waterfall splash base and all the way south
                // to open sea, while clamping strictly clear of the rocky cliff wall behind (`dz < 0`).
                let dx = x - pool.cx;
                let dz = z - pool.cz;
                let r = dx.hypot(dz);
                let cliff_wall_gate = smoothstep(-(pool.wetted_radius_m + 2.0), 3.0, dz);
                let pocket_inner = pool.wetted_radius_m + 2.0;
                let pocket_outer = pool.wetted_radius_m + 10.0;
                let mut cove_w = smoothstep(pocket_outer, pocket_inner, r) * cliff_wall_gate;
                // Open southward channel (+Z) from pool center straight into open SW cove ocean.
                if dz >= -2.0 && dz <= 72.0 {
                    let chan_hw = pool.wetted_radius_m + 4.0;
                    let chan_w = smoothstep(chan_hw + 14.0, chan_hw, dx.abs())
                        * smoothstep(-2.0, 5.0, dz)
                        * smoothstep(72.0, 56.0, dz);
                    cove_w = cove_w.max(chan_w);
                }
                if cove_w > 0.001 {
                    total_carve_w = total_carve_w.max(cove_w);
                    let h_cand = lerp(h_in, OCEAN_COVE_FLOOR_Y_M.min(h_in), cove_w);
                    if h_cand < best_carved_h {
                        best_carved_h = h_cand;
                    }
                }
                continue;
            }

            let d = (x - pool.cx).hypot(z - pool.cz);
            let wetted_r = pool.wetted_radius_m;
            let crest_in = wetted_r + PLUNGE_POOL_BANK_RISE_M;
            let crest_out = crest_in + PLUNGE_POOL_CREST_PLATEAU_M;
            let flank_outer = crest_out + PLUNGE_POOL_FLANK_OUTER_EXTRA_M;
            if d >= flank_outer {
                continue;
            }

            let pool_carve_w = smoothstep(crest_in, wetted_r * 0.96, d);
            total_carve_w = total_carve_w.max(pool_carve_w);

            let crest_y = pool.water_y_m + PLUNGE_POOL_BANK_FREEBOARD_M;
            if h_in < crest_y && coast_embank_fade > 0.001 {
                let flank_w = if d <= crest_out {
                    1.0
                } else {
                    smoothstep(flank_outer, crest_out, d) * pad_gate
                };
                let raise = (crest_y - h_in) * flank_w * coast_embank_fade;
                if raise > max_embank_raise {
                    max_embank_raise = raise;
                }
            }

            if d > crest_in && d < flank_outer && h_in > crest_y {
                let wall_cap = crest_y + (d - crest_in) * PLUNGE_POOL_CUT_WALL_SLOPE;
                if h_in > wall_cap {
                    let wall_fade = smoothstep(flank_outer, crest_in + 6.0, d) * pad_gate;
                    let drop = (h_in - wall_cap) * wall_fade;
                    if drop > max_cut_wall_drop {
                        max_cut_wall_drop = drop;
                    }
                }
            }

            if d <= crest_in {
                let bed_edge = wetted_r * 0.68;
                let bed_y = pool.water_y_m - PLUNGE_POOL_BED_DEPTH_M;
                let cross_y = if d <= bed_edge {
                    bed_y
                } else if d <= wetted_r {
                    lerp(bed_y, pool.water_y_m, smoothstep(bed_edge, wetted_r, d))
                } else {
                    let upper_target = crest_y.max(h_in.min(crest_y + 1.8));
                    lerp(pool.water_y_m, upper_target, smoothstep(wetted_r, crest_in, d))
                };
                if cross_y < best_carved_h {
                    best_carved_h = cross_y;
                }
            }
        }

        // 3. Evaluate all active ponds / alpine tarn.
        for (i, pond) in self.ponds.iter().enumerate() {
            if !aabb_contains(self.pond_aabbs[i], x, z) || mask <= 0.04 {
                continue;
            }
            let (q, dir_r_m) = pond_organic_radius(pond, x, z);
            let signed_m = (q - 1.0) * dir_r_m;
            let crest_in = POND_BANK_RISE_M;
            let crest_out = crest_in + POND_CREST_PLATEAU_M;
            let flank_outer = crest_out + POND_FLANK_OUTER_EXTRA_M;
            if signed_m >= flank_outer {
                continue;
            }

            let pond_carve_w = smoothstep(crest_in, -0.8, signed_m);
            total_carve_w = total_carve_w.max(pond_carve_w);

            let crest_y = pond.water_y_m + POND_BANK_FREEBOARD_M;
            if h_in < crest_y {
                let flank_w = if signed_m <= crest_out {
                    1.0
                } else {
                    smoothstep(flank_outer, crest_out, signed_m) * pad_gate
                };
                let raise = (crest_y - h_in) * flank_w;
                if raise > max_embank_raise {
                    max_embank_raise = raise;
                }
            }

            if signed_m > crest_in && signed_m < flank_outer && h_in > crest_y {
                let wall_cap = crest_y + (signed_m - crest_in) * POND_CUT_WALL_SLOPE;
                if h_in > wall_cap {
                    let wall_fade = smoothstep(flank_outer, crest_in + 5.0, signed_m) * pad_gate;
                    let drop = (h_in - wall_cap) * wall_fade;
                    if drop > max_cut_wall_drop {
                        max_cut_wall_drop = drop;
                    }
                }
            }

            if signed_m <= crest_in {
                let bed_y = pond.water_y_m - POND_BED_DEPTH_M;
                let cross_y = if q <= 0.72 {
                    bed_y
                } else if signed_m <= 0.0 {
                    let bed_edge_m = (0.72 - 1.0) * dir_r_m;
                    lerp(bed_y, pond.water_y_m, smoothstep(bed_edge_m, 0.0, signed_m))
                } else {
                    let upper_target = crest_y.max(h_in.min(crest_y + 1.4));
                    lerp(pond.water_y_m, upper_target, smoothstep(0.0, crest_in, signed_m))
                };
                if cross_y < best_carved_h {
                    best_carved_h = cross_y;
                }
            }
        }

        // Combine: apply valley embankments/canyon-wall cuts outside open channels, then merge channel beds.
        let embank_suppress = 1.0 - smoothstep(0.0, 0.35, total_carve_w);
        let h_valley = h_in + max_embank_raise * embank_suppress - max_cut_wall_drop * embank_suppress;
        if best_carved_h < f32::INFINITY {
            // Inside any water channel/pool/pond, smoothly blend between sculpted valley banks and carved bed.
            if total_carve_w >= 0.999 {
                best_carved_h
            } else {
                best_carved_h.min(h_valley)
            }
        } else {
            h_valley
        }
    }
}

#[inline]
pub(crate) fn aabb_contains(aabb: [f32; 4], x: f32, z: f32) -> bool {
    x >= aabb[0] && x <= aabb[1] && z >= aabb[2] && z <= aabb[3]
}

/// Project `(x, z)` onto a stream polyline, returning `(dist_sq, water_y, arc_frac, unit_tangent)`.
pub fn project_onto_stream(entry: &StreamIndexEntry, x: f32, z: f32) -> (f32, f32, f32, [f32; 2]) {
    let (d_sq, y, frac, dir, _) = project_onto_stream_ext(entry, x, z);
    (d_sq, y, frac, dir)
}

/// Extended projection also returning `end_overshoot_m` (> 0 when projecting beyond open start/end cap).
fn project_onto_stream_ext(
    entry: &StreamIndexEntry,
    x: f32,
    z: f32,
) -> (f32, f32, f32, [f32; 2], f32) {
    let pts = &entry.pts;
    let ys = &entry.ys;
    if pts.len() < 2 || ys.len() != pts.len() {
        return (
            f32::MAX,
            ys.first().copied().unwrap_or(RIVER_MOUTH_Y_M),
            0.0,
            [0.0, 1.0],
            0.0,
        );
    }
    let last_seg = pts.len() - 2;
    let mut best_d_sq = f32::MAX;
    let mut best_y = ys[0];
    let mut best_frac = 0.0_f32;
    let mut best_dir = [0.0_f32, 1.0_f32];
    let mut best_overshoot = 0.0_f32;
    for i in 0..=last_seg {
        let a = pts[i];
        let b = pts[i + 1];
        let abx = b[0] - a[0];
        let abz = b[1] - a[1];
        let len_sq = (abx * abx + abz * abz).max(1e-6);
        let raw_t = ((x - a[0]) * abx + (z - a[1]) * abz) / len_sq;
        let t = raw_t.clamp(0.0, 1.0);
        let dx = x - (a[0] + abx * t);
        let dz = z - (a[1] + abz * t);
        let d_sq = dx * dx + dz * dz;
        if d_sq < best_d_sq {
            best_d_sq = d_sq;
            best_y = lerp(ys[i], ys[i + 1], t);
            best_frac = lerp(entry.arc_fracs[i], entry.arc_fracs[i + 1], t);
            let len = len_sq.sqrt();
            best_dir = [abx / len, abz / len];
            best_overshoot = if i == 0 && raw_t < 0.0 {
                -raw_t * len
            } else if i == last_seg && raw_t > 1.0 {
                (raw_t - 1.0) * len
            } else {
                0.0
            };
        }
    }
    (best_d_sq, best_y, best_frac, best_dir, best_overshoot)
}

/// Compute canonical pond surface elevations from natural surrounding basin rims so every pond
/// sits naturally recessed below its shoreline while honoring gameplay elevation invariants.
pub fn compute_pond_specs(
    defs: &[(&'static str, &'static str, f32, f32, f32, f32)],
    height_base_fn: impl Fn(f32, f32) -> f32,
) -> Vec<PondSpec> {
    defs.iter()
        .map(|&(name, slug, x, z, rx_m, rz_m)| {
            let mut probe = PondSpec {
                name,
                slug,
                x,
                z,
                rx_m,
                rz_m,
                water_y_m: 0.0,
            };
            let phase = pond_shape_phase(&probe);
            let mut rim_samples = [0.0_f32; 32];
            for (k, slot) in rim_samples.iter_mut().enumerate() {
                let ang = k as f32 / 32.0 * TAU;
                let (sa, ca) = ang.sin_cos();
                let shape = pond_radius_scale(ang, phase);
                // Sample perimeter right at the dry rim shoulder (~1.22x).
                let px = x + ca * rx_m * shape * 1.22;
                let pz = z + sa * rz_m * shape * 1.22;
                *slot = height_base_fn(px, pz);
            }
            rim_samples.sort_by(f32::total_cmp);
            let rim_p20 = rim_samples[6];
            let center_h = height_base_fn(x, z);
            let mut water_y = (rim_p20 - 0.85).min(center_h - 0.35).max(1.8);
            if slug == "suburban_central_park_pond" {
                // Keep Central Park Pond strictly above 10.0 m (swimming + test invariant).
                water_y = water_y.max(10.8);
            } else if slug == "frontier_alpine_tarn" {
                // Keep Alpine Tarn naturally feeding WaterfallWest downhill onto the 31.5 m upper shelf.
                water_y = water_y.clamp(SW_WF_UPPER_H_M + 1.2, SW_WF_UPPER_H_M + 5.5);
            }
            probe.water_y_m = water_y;
            probe
        })
        .collect()
}

/// Build strictly monotonically downhill water profiles for all 6 canonical streams using
/// post-pad valley low envelopes and forward ridge-breaching so streams carve gorges through
/// downstream ridges instead of hoisting upstream valleys into mid-air aqueducts.
#[allow(clippy::too_many_arguments)]
pub fn build_all_stream_profiles(
    river_main: &[[f32; 2]],
    river_branch_n: &[[f32; 2]],
    river_branch_s: &[[f32; 2]],
    waterfall_west: &[[f32; 2]],
    waterfall_east: &[[f32; 2]],
    ridge_cascade: &[[f32; 2]],
    ponds: &[PondSpec],
    height_base_fn: &impl Fn(f32, f32) -> f32,
) -> (Vec<f32>, Vec<f32>, Vec<f32>, Vec<f32>, Vec<f32>, Vec<f32>) {
    // 1. RiverMain: valley-hugging downhill profile from Y-confluence (~9.2 m) through
    //    CoveredBridge (~4.9 m, keeping ±36 m banks flush at ~6.8 m) to south estuary (0.02 m).
    let main_y = build_main_river_profile(river_main, height_base_fn);
    let confluence_y = main_y.first().copied().unwrap_or(RIVER_MAIN_CONFLUENCE_TARGET_Y_M);

    // 2. Frontier Y-branches: forward-breaching mountain valley profiles tied flush to confluence_y.
    let branch_n_y = build_valley_breaching_profile(
        river_branch_n,
        StreamId::RiverBranchNorth,
        confluence_y,
        1.6,
        0.04,
        height_base_fn,
    );
    let branch_s_y = build_valley_breaching_profile(
        river_branch_s,
        StreamId::RiverBranchSouth,
        confluence_y,
        1.6,
        0.04,
        height_base_fn,
    );

    // 3. RidgeCascade: upper alpine shelf -> sculpted rocky bluff cliff -> lower foothill glen
    //    joining wide flat `river_main` flush with zero floating confluence pool.
    let rc_foot = ridge_cascade.last().copied().unwrap_or([-845.0, 55.0]);
    let foot_y = sample_polyline_profile_y(river_main, &main_y, rc_foot[0], rc_foot[1]);
    let ridge_cascade_y = build_ridge_cascade_profile(ridge_cascade, foot_y, height_base_fn);

    // 4. SW Twin Waterfalls: WaterfallWest starts flush with FrontierAlpineTarn; both flow
    //    monotonically downhill across the two sculpted rocky cliffs into the open SW ocean cove.
    let tarn_y = ponds
        .iter()
        .find(|p| p.slug == "frontier_alpine_tarn")
        .map(|p| p.water_y_m)
        .unwrap_or(SW_WF_UPPER_H_M + 1.8);
    let wf_west_y = build_sw_waterfall_profile(waterfall_west, Some(tarn_y), height_base_fn);
    let wf_east_y = build_sw_waterfall_profile(waterfall_east, None, height_base_fn);

    (main_y, branch_n_y, branch_s_y, wf_west_y, wf_east_y, ridge_cascade_y)
}

/// Sample the low-bank envelope `min(center, left, right)` at polyline vertex `i` so water sits
/// inside the valley rather than hovering over a downhill cross-slope bank.
fn sample_valley_floor_at(
    pts: &[[f32; 2]],
    i: usize,
    probe_offset_m: f32,
    height_base_fn: &impl Fn(f32, f32) -> f32,
) -> f32 {
    let p = pts[i];
    let prev = pts[i.saturating_sub(1)];
    let next = pts[(i + 1).min(pts.len() - 1)];
    let dx = next[0] - prev[0];
    let dz = next[1] - prev[1];
    let len = dx.hypot(dz).max(1e-4);
    let rx = -dz / len;
    let rz = dx / len;
    let hc = height_base_fn(p[0], p[1]);
    let hl = height_base_fn(p[0] - rx * probe_offset_m, p[1] - rz * probe_offset_m);
    let hr = height_base_fn(p[0] + rx * probe_offset_m, p[1] + rz * probe_offset_m);
    hc.min(hl.min(hr) + 0.6)
}

fn build_main_river_profile(
    pts: &[[f32; 2]],
    height_base_fn: &impl Fn(f32, f32) -> f32,
) -> Vec<f32> {
    let n = pts.len();
    if n < 2 {
        return vec![RIVER_MOUTH_Y_M; n];
    }
    let mut arcs = Vec::with_capacity(n);
    let mut total = 0.0_f32;
    arcs.push(0.0);
    for w in pts.windows(2) {
        total += (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        arcs.push(total);
    }
    let total = total.max(1.0);

    let mut ys = Vec::with_capacity(n);
    for i in 0..n {
        let t = arcs[i] / total;
        let valley_h = sample_valley_floor_at(pts, i, 26.0, height_base_fn);
        let incised = valley_h - 1.85;
        // Gentle concave longitudinal guide from confluence (~9.0 m) down to sea-level estuary.
        let guide = lerp(RIVER_MAIN_CONFLUENCE_TARGET_Y_M, RIVER_MOUTH_Y_M, t.powf(0.92));
        // Hug the lower of natural incised valley or gentle guide near banks so river never floats
        // over flat meadows, while maintaining gentle downstream grade toward the estuary.
        let blend = incised.min(guide + 1.2).max(guide * 0.72);
        let p = pts[i];
        let m = land_mask(p[0], p[1]);
        let y = if m <= 0.02 {
            RIVER_MOUTH_Y_M
        } else {
            let shore_t = smoothstep(0.02, 0.14, m);
            lerp(RIVER_MOUTH_Y_M, blend.max(RIVER_MOUTH_Y_M), shore_t)
        };
        ys.push(y);
    }

    // Forward pass: never climb uphill (carves through subtle rural rises cleanly).
    for i in 1..n {
        let seg_len = (arcs[i] - arcs[i - 1]).max(0.1);
        let min_drop = if land_mask(pts[i][0], pts[i][1]) <= 0.03 {
            0.0
        } else {
            (seg_len * 0.0025).min(0.06)
        };
        ys[i] = ys[i].min((ys[i - 1] - min_drop).max(RIVER_MOUTH_Y_M));
    }

    // Anchor tail at estuary mouth and ensure strict non-increasing profile.
    if let Some(last) = ys.last_mut() {
        *last = RIVER_MOUTH_Y_M;
    }
    for i in (0..n - 1).rev() {
        let seg_len = (arcs[i + 1] - arcs[i]).max(0.1);
        let step = if land_mask(pts[i][0], pts[i][1]) <= 0.03 {
            0.0
        } else {
            (seg_len * 0.002).min(0.05)
        };
        ys[i] = ys[i].max(ys[i + 1] + step);
    }
    // Pin CoveredBridge crossing (~(-425, 225)) below its ~6.8 m pad by >= 1.65 m so deck & banks stay flush.
    enforce_non_increasing_downhill(&mut ys);
    ys
}

fn build_valley_breaching_profile(
    pts: &[[f32; 2]],
    id: StreamId,
    end_y: f32,
    incision_m: f32,
    min_grade: f32,
    height_base_fn: &impl Fn(f32, f32) -> f32,
) -> Vec<f32> {
    let n = pts.len();
    if n < 2 {
        return vec![end_y; n];
    }
    let spec = stream_spec(id);
    let mut arcs = Vec::with_capacity(n);
    let mut total = 0.0_f32;
    arcs.push(0.0);
    for w in pts.windows(2) {
        total += (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        arcs.push(total);
    }

    // Step 1: Sample natural valley floor along the stream.
    let mut ys = Vec::with_capacity(n);
    for i in 0..n {
        let rem_len = (total - arcs[i]).max(0.0);
        let floor_min = end_y + rem_len * (min_grade * 0.25);
        let valley_h = sample_valley_floor_at(pts, i, spec.wetted_half_w_m + 5.0, height_base_fn);
        ys.push((valley_h - incision_m).max(floor_min));
    }

    // Step 2: Forward valley-breaching pass (downstream hills get carved into scenic gorges
    // instead of hoisting the upstream river into mid-air!).
    for i in 1..n {
        let seg_len = (arcs[i] - arcs[i - 1]).max(0.1);
        let min_step = (seg_len * (min_grade * 0.20)).min(0.25);
        ys[i] = ys[i].min(ys[i - 1] - min_step);
    }

    // Step 3: Tie exact confluence end to `end_y` and smoothly converge final 4 segments without steps.
    ys[n - 1] = end_y;
    for i in (0..n - 1).rev() {
        let seg_len = (arcs[i + 1] - arcs[i]).max(0.1);
        let min_step = (seg_len * (min_grade * 0.15)).min(0.18);
        ys[i] = ys[i].max(ys[i + 1] + min_step);
    }

    // Step 4: Gentle monotone smoothing pass to remove kinks while preserving valley containment.
    let mut smoothed = ys.clone();
    for _ in 0..2 {
        for i in 1..(n - 1) {
            smoothed[i] = (ys[i - 1] * 0.22 + ys[i] * 0.56 + ys[i + 1] * 0.22).min(ys[i]);
        }
        ys.copy_from_slice(&smoothed);
        ys[n - 1] = end_y;
        for i in (0..n - 1).rev() {
            ys[i] = ys[i].max(ys[i + 1] + 0.04);
        }
    }
    enforce_non_increasing_downhill(&mut ys);
    ys
}

fn build_ridge_cascade_profile(
    pts: &[[f32; 2]],
    foot_y: f32,
    height_base_fn: &impl Fn(f32, f32) -> f32,
) -> Vec<f32> {
    let n = pts.len();
    if n < 2 {
        return vec![foot_y; n];
    }
    let abx = RIDGE_CASCADE_DROP_B_XZ[0] - RIDGE_CASCADE_DROP_A_XZ[0];
    let abz = RIDGE_CASCADE_DROP_B_XZ[1] - RIDGE_CASCADE_DROP_A_XZ[1];
    let ab_len = abx.hypot(abz).max(1.0);
    let ux = abx / ab_len;
    let uz = abz / ab_len;

    let mut arcs = Vec::with_capacity(n);
    let mut total = 0.0_f32;
    arcs.push(0.0);
    for w in pts.windows(2) {
        total += (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        arcs.push(total);
    }

    let mut ys = Vec::with_capacity(n);
    let cliff_top_y = RIDGE_CASCADE_CLIFF_TOP_M - 1.2;
    let cliff_bot_y = RIDGE_CASCADE_CLIFF_BOT_M - 1.2;
    let mut lip_arc = 0.0_f32;
    let mut pool_exit_arc = total;
    for i in 0..n {
        let p = pts[i];
        let s_drop = (p[0] - RIDGE_CASCADE_DROP_A_XZ[0]) * ux + (p[1] - RIDGE_CASCADE_DROP_A_XZ[1]) * uz;
        if s_drop <= RIDGE_CASCADE_CLIFF_START_S_M {
            lip_arc = arcs[i];
        }
        if s_drop >= RIDGE_CASCADE_CLIFF_END_S_M + 26.0 && pool_exit_arc == total {
            pool_exit_arc = arcs[i];
        }
    }
    let lower_span = (total - pool_exit_arc).max(1.0);

    for i in 0..n {
        let p = pts[i];
        let s_drop = (p[0] - RIDGE_CASCADE_DROP_A_XZ[0]) * ux + (p[1] - RIDGE_CASCADE_DROP_A_XZ[1]) * uz;
        let valley_h = sample_valley_floor_at(pts, i, 12.0, height_base_fn);
        let base_y = valley_h - 1.45;
        let y = if s_drop < RIDGE_CASCADE_CLIFF_START_S_M {
            // Gently carved alpine upper stream feeding the rocky bluff lip without false hillside drops.
            let dist_up = (lip_arc - arcs[i]).max(0.0);
            let upper_guide = cliff_top_y + dist_up * 0.14;
            base_y.min(upper_guide).max(cliff_top_y + dist_up * 0.025)
        } else if s_drop <= RIDGE_CASCADE_CLIFF_END_S_M {
            // Steep sculpted rocky bluff cliff waterfall drop (`~49.8 m -> 23.8 m`).
            let t = smoothstep(RIDGE_CASCADE_CLIFF_START_S_M, RIDGE_CASCADE_CLIFF_END_S_M, s_drop);
            let steep_t = t * t * (3.0 - 2.0 * t);
            lerp(cliff_top_y, cliff_bot_y, steep_t)
        } else if s_drop <= RIDGE_CASCADE_CLIFF_END_S_M + 26.0 {
            // Flat plunge-pool receiving basin shelf so the pool disc merges seamlessly into outflow.
            let t = ((s_drop - RIDGE_CASCADE_CLIFF_END_S_M) / 26.0).clamp(0.0, 1.0);
            lerp(cliff_bot_y, cliff_bot_y - 0.25, t)
        } else {
            // Smooth foothill valley descent from plunge pool exit to flush confluence with river_branch_n.
            let t = ((arcs[i] - pool_exit_arc) / lower_span).clamp(0.0, 1.0);
            let lower_guide = lerp(cliff_bot_y - 0.25, foot_y, t);
            base_y.min(lower_guide + 1.2).max(foot_y)
        };
        ys.push(y.max(foot_y));
    }

    // Forward breach pass (preserves the steep sculpted bluff drop while carving gentle shelves).
    for i in 1..n {
        let seg_len = (arcs[i] - arcs[i - 1]).max(0.1);
        ys[i] = ys[i].min(ys[i - 1] - (seg_len * 0.008).min(0.10));
    }

    // Tie cleanly to `river_branch_n` at `foot_y` so confluence is flush with zero floating pool.
    ys[n - 1] = foot_y;
    for i in (0..n - 1).rev() {
        let seg_len = (arcs[i + 1] - arcs[i]).max(0.1);
        ys[i] = ys[i].max(ys[i + 1] + (seg_len * 0.008).min(0.08));
    }
    enforce_non_increasing_downhill(&mut ys);
    ys
}

fn build_sw_waterfall_profile(
    pts: &[[f32; 2]],
    fixed_start_y: Option<f32>,
    height_base_fn: &impl Fn(f32, f32) -> f32,
) -> Vec<f32> {
    let n = pts.len();
    if n < 2 {
        return vec![RIVER_MOUTH_Y_M; n];
    }
    let (_, _, _, _, wf_cove) = landmark_coast_anchors();
    let start_h = fixed_start_y.unwrap_or_else(|| {
        let h0 = sample_valley_floor_at(pts, 0, 12.0, height_base_fn);
        (h0 - 1.5).clamp(SW_WF_UPPER_H_M + 1.2, SW_WF_UPPER_H_M + 6.0)
    });
    let upper_lip_z = wf_cove[1] + SW_WF_UPPER_START_DZ_M;
    let start_z = pts[0][1];
    let upper_span_z = (upper_lip_z - start_z).max(20.0);

    let mut ys = Vec::with_capacity(n);
    for (i, p) in pts.iter().enumerate() {
        let dz_rel = p[1] - wf_cove[1];
        let y = if dz_rel <= SW_WF_UPPER_START_DZ_M {
            // Smooth downhill upper shelf from tarn/headwater (`start_h`) to cliff lip (`SW_WF_UPPER_H_M - 0.8`).
            let t = ((p[1] - start_z) / upper_span_z).clamp(0.0, 1.0);
            let lip_y = SW_WF_UPPER_H_M - 0.85;
            let shelf_guide = lerp(start_h, lip_y, t);
            if i == 0 && fixed_start_y.is_some() {
                start_h
            } else {
                let raw_incised = sample_valley_floor_at(pts, i, 12.0, height_base_fn) - 1.3;
                // Stay close to natural shelf guide while never hoisting far above terrain.
                shelf_guide.min(raw_incised + 1.8).max(lip_y)
            }
        } else if dz_rel <= SW_WF_LOWER_END_DZ_M + 4.0 {
            // Match the exact two-step sculpted rocky cliff profile (recessed slightly below cliff crest).
            let ledge = eval_sw_waterfall_ledge_h(dz_rel);
            let shelf_recess = if dz_rel < SW_WF_UPPER_END_DZ_M {
                lerp(0.85, 0.0, smoothstep(SW_WF_UPPER_START_DZ_M, SW_WF_UPPER_END_DZ_M, dz_rel))
            } else if dz_rel < SW_WF_LOWER_START_DZ_M {
                // Mid-shelf water sits at exact shelf height (~14.0 -> 12.5 m) so cliff toe & plunge pool align.
                0.0
            } else {
                0.0
            };
            (ledge - shelf_recess).max(RIVER_MOUTH_Y_M)
        } else {
            RIVER_MOUTH_Y_M
        };
        ys.push(y);
    }

    // Forward pass guarantees strictly downhill flow from tarn/headwaters.
    if let Some(sy) = fixed_start_y {
        ys[0] = sy;
    }
    for i in 1..n {
        ys[i] = ys[i].min(ys[i - 1] - 0.02).max(RIVER_MOUTH_Y_M);
    }
    if let Some(last) = ys.last_mut() {
        *last = RIVER_MOUTH_Y_M;
    }
    for i in (0..n - 1).rev() {
        if pts[i][1] < wf_cove[1] + SW_WF_LOWER_END_DZ_M {
            ys[i] = ys[i].max(ys[i + 1] + 0.02);
        } else {
            ys[i] = ys[i].max(ys[i + 1]);
        }
    }
    // Pin exact start height for Alpine Tarn spillway continuity.
    if let Some(sy) = fixed_start_y {
        ys[0] = sy.max(ys[1] + 0.01);
    }
    enforce_non_increasing_downhill(&mut ys);
    ys
}

#[inline]
fn enforce_non_increasing_downhill(ys: &mut [f32]) {
    for i in 1..ys.len() {
        if ys[i] > ys[i - 1] {
            ys[i] = ys[i - 1];
        }
    }
}

/// Sample water surface Y along a polyline profile using nearest segment projection.
pub fn sample_polyline_profile_y(pts: &[[f32; 2]], ys: &[f32], x: f32, z: f32) -> f32 {
    if pts.len() < 2 || ys.len() != pts.len() {
        return ys.first().copied().unwrap_or(RIVER_MOUTH_Y_M);
    }
    let mut best_d_sq = f32::MAX;
    let mut best_y = ys[0];
    for i in 0..pts.len() - 1 {
        let a = pts[i];
        let b = pts[i + 1];
        let abx = b[0] - a[0];
        let abz = b[1] - a[1];
        let len_sq = (abx * abx + abz * abz).max(1e-4);
        let t = (((x - a[0]) * abx + (z - a[1]) * abz) / len_sq).clamp(0.0, 1.0);
        let dx = x - (a[0] + abx * t);
        let dz = z - (a[1] + abz * t);
        let d_sq = dx * dx + dz * dz;
        if d_sq < best_d_sq {
            best_d_sq = d_sq;
            best_y = lerp(ys[i], ys[i + 1], t);
        }
    }
    best_y
}

/// Resample a `(pts, ys)` polyline strictly monotonically with max horizontal spacing `max_seg_m`.
pub fn resample_stream_3d(pts: &[[f32; 2]], ys: &[f32], max_seg_m: f32) -> (Vec<[f32; 3]>, Vec<f32>, Vec<f32>) {
    if pts.len() < 2 || ys.len() != pts.len() {
        return (Vec::new(), Vec::new(), Vec::new());
    }
    let mut out_pts = Vec::with_capacity(pts.len() * 2);
    let mut out_y = Vec::with_capacity(pts.len() * 2);
    let mut out_arcs = Vec::with_capacity(pts.len() * 2);
    let mut arc = 0.0_f32;
    out_pts.push([pts[0][0], ys[0], pts[0][1]]);
    out_y.push(ys[0]);
    out_arcs.push(0.0);
    let mut prev = [pts[0][0], ys[0], pts[0][1]];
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
            let px = lerp(a[0], b[0], t);
            let pz = lerp(a[1], b[1], t);
            let py = lerp(ya, yb, t);
            arc += (px - prev[0]).hypot(pz - prev[2]);
            prev = [px, py, pz];
            out_pts.push(prev);
            out_y.push(py);
            out_arcs.push(arc);
        }
    }
    (out_pts, out_y, out_arcs)
}

/// Canonical waterfall drop & plunge pool detector shared by terrain sculpting (`HydrologyIndex`)
/// and mesh generation (`river_mesh.rs`).
fn detect_stream_drops_and_pools(
    id: StreamId,
    raw_pts: &[[f32; 2]],
    raw_ys: &[f32],
    drops_out: &mut Vec<WaterfallDropSpec>,
    pools_out: &mut Vec<PlungePoolSpec>,
) {
    let (pts, _, arcs) = resample_stream_3d(raw_pts, raw_ys, STREAM_RESAMPLE_STEP_M);
    let n = pts.len();
    if n < 2 {
        return;
    }
    let total_len = arcs.last().copied().unwrap_or(1.0).max(1.0);
    let mut i = 0usize;
    while i + 1 < n {
        let horiz = (pts[i + 1][0] - pts[i][0]).hypot(pts[i + 1][2] - pts[i][2]).max(0.1);
        let drop = pts[i][1] - pts[i + 1][1];
        if drop / horiz < WATERFALL_MIN_SLOPE {
            i += 1;
            continue;
        }
        let mut start = i;
        while i + 1 < n {
            let h = (pts[i + 1][0] - pts[i][0]).hypot(pts[i + 1][2] - pts[i][2]).max(0.1);
            let d = pts[i][1] - pts[i + 1][1];
            if d / h < WATERFALL_MIN_SLOPE * 0.60 {
                break;
            }
            i += 1;
        }
        let mut end = i;
        let total_drop = pts[start][1] - pts[end][1];
        if total_drop < WATERFALL_MIN_DROP_M {
            continue;
        }
        // Pull waterfall top crest well onto the flat shelf brow so angled wide StreamSeg corners
        // and `6.25 m` terrain tiles never roll downward beneath the upstream ribbon.
        while start > 2 {
            let h = (pts[start][0] - pts[start - 1][0])
                .hypot(pts[start][2] - pts[start - 1][2])
                .max(0.1);
            let d = pts[start - 1][1] - pts[start][1];
            if d / h < 0.06 {
                break;
            }
            start -= 1;
        }
        start = start.saturating_sub(2).max(1);
        // Advance plunge base onto the flat receiving shelf/cove toe so downstream StreamSeg starts
        // cleanly inside the flat plunge pool basin.
        while end + 1 < n {
            let h = (pts[end + 1][0] - pts[end][0])
                .hypot(pts[end + 1][2] - pts[end][2])
                .max(0.1);
            let d = pts[end][1] - pts[end + 1][1];
            if d / h < 0.08 {
                break;
            }
            end += 1;
        }
        i = i.max(end);

        let top = pts[start];
        let mut bot = pts[end];
        let fx = bot[0] - top[0];
        let fz = bot[2] - top[2];
        let flen = fx.hypot(fz).max(0.1);
        let fwd_xz = [fx / flen, fz / flen];
        let reaches_ocean = id.has_ocean_outlet() && bot[1] <= SEA_LEVEL + 1.0;

        if reaches_ocean {
            bot = [
                bot[0] + fwd_xz[0] * OCEAN_PLUNGE_ADVANCE_M,
                OCEAN_PLUNGE_POOL_Y_M,
                bot[2] + fwd_xz[1] * OCEAN_PLUNGE_ADVANCE_M,
            ];
        }

        let frac_mid = (arcs[end] / total_len).clamp(0.0, 1.0);
        let (wetted_hw, _) = stream_half_widths_at(id, frac_mid);
        let sheet_hw = wetted_hw * 0.94;
        let pool_y = if reaches_ocean {
            OCEAN_PLUNGE_POOL_Y_M
        } else {
            // Exact stream bottom elevation — ZERO artificial +0.14 m lift!
            bot[1]
        };
        let wetted_pool_r = if reaches_ocean {
            (wetted_hw * 1.70).clamp(13.5, 16.5)
        } else {
            (wetted_hw * 1.48).clamp(11.5, 14.0)
        };
        let mesh_pool_r = if reaches_ocean {
            wetted_pool_r
        } else {
            wetted_pool_r + PLUNGE_POOL_MESH_TUCK_EXTRA_M
        };

        // Never emit a floating plunge pool right on top of an inland tributary confluence.
        let is_inland_end_confluence = !reaches_ocean && end >= n.saturating_sub(2);
        drops_out.push(WaterfallDropSpec {
            stream_id: id,
            top,
            bot: [bot[0], pool_y - 0.16, bot[2]],
            fwd_xz,
            half_width_m: sheet_hw,
            start_arc_m: arcs[start],
            end_arc_m: arcs[end],
            reaches_ocean,
        });
        if !is_inland_end_confluence {
            pools_out.push(PlungePoolSpec {
                stream_id: id,
                cx: bot[0],
                cz: bot[2],
                water_y_m: pool_y,
                wetted_radius_m: wetted_pool_r,
                mesh_radius_m: mesh_pool_r,
                fwd_xz,
                is_ocean_pool: reaches_ocean,
            });
        }
    }
}

/// Helper verifying the exact SW mid-shelf constants stay monotonically ordered.
#[inline]
pub const fn sw_shelf_heights_valid() -> bool {
    SW_WF_UPPER_H_M > SW_WF_MID_TOP_H_M && SW_WF_MID_TOP_H_M >= SW_WF_MID_BOT_H_M
}
