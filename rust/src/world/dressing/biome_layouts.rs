//! Structured, multi-piece geographic site layouts across all 7 island biomes (Godot-free).
//!
//! Runs before [`crate::world::dressing::macro_filler`] and shares `excl`, `tree_grid`, and
//! `macro_grid` so every committed site stays strictly disjoint from district buildings, doors,
//! skyline spires, roads, rails, bridges, ponds, river margins, hero sightline corridors, macro
//! filler stands, and organic scatter foliage.

use crate::world::dressing::macro_filler::GroveAnchors;
use crate::world::dressing::spatial::{
    ExclusionIndex, Obb2, SpatialDiskGrid, validate_land_footprint,
};
use crate::world::dressing::{DressingInstance, DressingKind, WorldDressingLayout};
use crate::world::landmarks::LandmarkId;
use crate::world::map::coastline::channel_center_x;
use crate::world::map::{
    District, IslandMap, MEGA_GRID_ANGLE_RAD, MEGA_GRID_PERIOD_M, MEGA_GRID_PHASE_M, StreamId,
    URBAN_GRID_ANGLE_RAD, URBAN_GRID_PERIOD_M, URBAN_GRID_PHASE_M, rotate_grid_xz, stream_spec,
};
use rand::Rng;
use rand::rngs::StdRng;
use rand::seq::SliceRandom;
use std::f32::consts::{FRAC_PI_2, TAU};

/// Canonical Rural patchwork field alignment matching `map_render.rs` and `terrain.gdshader` (~26.4 deg).
pub(crate) const RURAL_FIELD_YAW_RAD: f32 = -0.46;
const URBAN_GRID_YAW_RAD: f32 = -URBAN_GRID_ANGLE_RAD;
const MEGA_GRID_YAW_RAD: f32 = -MEGA_GRID_ANGLE_RAD;

// Site targets tuned across all 7 biomes so open terrain feels intentionally authored.
const FRONTIER_OVERLOOK_TARGET: usize = 16;
const FRONTIER_LOGGING_TARGET: usize = 12;
const FRONTIER_TARN_DOCK_TARGET: usize = 3;
const FRONTIER_TRIB_DOCK_TARGET: usize = 5;

const RURAL_PADDOCK_TARGET: usize = 18;
const RURAL_LANE_FENCE_TARGET: usize = 8;
const RURAL_ORCHARD_TARGET: usize = 10;
const RURAL_RIVER_DOCK_TARGET: usize = 6;

const RURBAN_GAZEBO_TARGET: usize = 11;
const RURBAN_ORCHARD_TARGET: usize = 8;
const RURBAN_FENCE_LANE_TARGET: usize = 12;

const SUBURBAN_PARK_TARGET: usize = 16;
const SUBURBAN_POND_DOCK_TARGET_EACH: usize = 4;

const PERI_DEPOT_TARGET: usize = 7;
const PERI_REST_STOP_TARGET: usize = 5;

const URBAN_PLAZA_TARGET: usize = 8;
const URBAN_HARBOR_YARD_TARGET: usize = 7;
const URBAN_CHANNEL_DOCK_TARGET: usize = 4;

const MEGA_COURTYARD_TARGET: usize = 10;
const MEGA_HEADLAND_GAZEBO_TARGET: usize = 8;
const MEGA_CARGO_TARGET: usize = 7;

// Minimum inter-site spacing radii (meters).
const SITE_OVERLOOK_RADIUS_M: f32 = 85.0;
const SITE_LOGGING_RADIUS_M: f32 = 75.0;
const SITE_DOCK_RADIUS_M: f32 = 24.0;
const SITE_PADDOCK_RADIUS_M: f32 = 60.0;
const SITE_FENCE_LANE_RADIUS_M: f32 = 42.0;
const SITE_ORCHARD_RADIUS_M: f32 = 58.0;
const SITE_GAZEBO_RADIUS_M: f32 = 68.0;
const SITE_DEPOT_RADIUS_M: f32 = 46.0;
const SITE_PLAZA_RADIUS_M: f32 = 52.0;

// Slope elevation-span limits (max_y - min_y across a footprint's 9 samples).
const SPAN_DECK_TIGHT_M: f32 = 1.35;
const SPAN_BED_M: f32 = 1.35;
const SPAN_DOCK_BANK_M: f32 = 2.00;
const SPAN_CAMP_M: f32 = 1.65;
const SPAN_CARGO_M: f32 = 1.50;
const SPAN_LINEAR_M: f32 = 2.40;
const SPAN_ORCHARD_M: f32 = 2.60;
const SPAN_GROVE_M: f32 = 3.20;

// Small downward sink embeds for skirted meshes matched to exact mesh pad/skirt bounds (meters).
const CAMP_UPHILL_SINK_M: f32 = 0.10;
const DECK_UPHILL_SINK_M: f32 = 0.12;
const BED_UPHILL_SINK_M: f32 = 0.15;
const MIN_Y_SINK_FENCE_M: f32 = 0.25;
const MIN_Y_SINK_ORCHARD_M: f32 = 0.25;
const MIN_Y_SINK_GROVE_M: f32 = 0.25;
const MIN_Y_SINK_OUTCROP_M: f32 = 0.50;
const MIN_Y_SINK_LOG_M: f32 = 0.22;
const MIN_Y_SINK_HAY_M: f32 = 0.20;
const MIN_Y_SINK_HEDGE_M: f32 = 0.25;
const DOCK_UPHILL_SINK_M: f32 = 0.25;

// Pond name slugs matching `map/mod.rs`.
const SLUG_ALPINE_TARN: &str = "frontier_alpine_tarn";
const SLUG_NORTH_POND: &str = "suburban_north_pond";
const SLUG_CENTRAL_POND: &str = "suburban_central_park_pond";

const MAX_TREE_DISK_M: f32 = 9.0;
const MAX_MACRO_DISK_M: f32 = 16.0;

#[derive(Clone, Copy)]
enum AnchorY {
    /// Anchor to lowest sample minus sink so organic skirts stay fully grounded on slopes.
    MinSink(f32),
    /// Anchor near highest sample so raised flat floors/decks never suffer uphill poke-through
    /// while their deep skirts (`-1.6..-2.8 m`) remain buried below `min_y`.
    MaxFlush(f32),
}

#[derive(Clone, Copy)]
struct SitePiece {
    kind: DressingKind,
    lx: f32,
    lz: f32,
    dyaw_rad: f32,
    scale_xz: f32,
    scale_y: f32,
    anchor_y: AnchorY,
    max_y_span_m: f32,
    landmark_extra_m: f32,
    obb_pad_m: f32,
    avoid_rural_los: bool,
    required: bool,
    required_district: Option<District>,
}

struct PlannedPiece {
    inst: DressingInstance,
    obb: Obb2,
}

#[inline]
fn yaw_facing(from_x: f32, from_z: f32, to_x: f32, to_z: f32) -> f32 {
    (to_x - from_x).atan2(to_z - from_z)
}

#[inline]
fn piece_tint(rng: &mut StdRng, district: District, kind: DressingKind) -> [f32; 4] {
    match kind {
        DressingKind::OrchardRowCluster => match district {
            District::Rural => [
                rng.gen_range(0.95..1.14),
                rng.gen_range(0.96..1.12),
                rng.gen_range(0.78..0.96),
                0.44,
            ],
            _ => [
                rng.gen_range(0.92..1.12),
                rng.gen_range(0.96..1.14),
                rng.gen_range(0.80..0.98),
                0.40,
            ],
        },
        DressingKind::GardenTrellisBed => [
            rng.gen_range(0.94..1.08),
            rng.gen_range(0.96..1.08),
            rng.gen_range(0.92..1.06),
            rng.gen_range(0.18..0.32),
        ],
        DressingKind::OakGrove => [
            rng.gen_range(0.90..1.12),
            rng.gen_range(0.94..1.12),
            rng.gen_range(0.78..0.96),
            0.48,
        ],
        DressingKind::HedgerowBelt => [
            rng.gen_range(0.90..1.12),
            rng.gen_range(0.94..1.10),
            rng.gen_range(0.78..0.96),
            0.36,
        ],
        _ => [1.0, 1.0, 1.0, 0.0],
    }
}

/// Stamp covering disks along an OBB's major axis so `macro_filler` and `scatter` respect it.
fn stamp_covering_disks(
    grid: &mut SpatialDiskGrid,
    obb: Obb2,
    radius_pad_m: f32,
    max_radius_m: f32,
) {
    let (ax, az) = obb.axes();
    let short_h = obb.hx.min(obb.hz);
    let long_h = obb.hx.max(obb.hz);
    let r = (short_h + radius_pad_m).min(max_radius_m);
    if long_h <= short_h * 1.45 {
        grid.insert(obb.cx, obb.cz, r);
        return;
    }
    let dir = if obb.hx >= obb.hz { ax } else { az };
    let span = (long_h - short_h).max(0.0);
    let steps = ((span * 2.0) / (r.max(1.5) * 1.35)).ceil().clamp(1.0, 4.0) as usize;
    for i in 0..=steps {
        let t = (i as f32 / steps as f32) * 2.0 - 1.0;
        let px = obb.cx + dir[0] * (t * span);
        let pz = obb.cz + dir[1] * (t * span);
        grid.insert(px, pz, r);
    }
}

#[allow(clippy::too_many_arguments)]
fn try_commit_site(
    map: &IslandMap,
    rng: &mut StdRng,
    excl: &mut ExclusionIndex,
    tree_grid: &mut SpatialDiskGrid,
    macro_grid: &mut SpatialDiskGrid,
    anchors: &mut GroveAnchors,
    layout: &mut WorldDressingLayout,
    cx: f32,
    cz: f32,
    base_yaw: f32,
    pieces: &[SitePiece],
) -> bool {
    let base_obb = Obb2 {
        cx,
        cz,
        hx: 1.0,
        hz: 1.0,
        yaw: base_yaw,
    };
    let mut planned: Vec<PlannedPiece> = Vec::with_capacity(pieces.len());

    for piece in pieces {
        let [px, pz] = base_obb.world_pt(piece.lx, piece.lz);
        let pyaw = base_yaw + piece.dyaw_rad;
        let dist = map.district_at(px, pz);
        if dist == District::Ocean {
            if piece.required {
                return false;
            }
            continue;
        }
        if let Some(req_d) = piece.required_district
            && dist != req_d
        {
            if piece.required {
                return false;
            }
            continue;
        }
        let he = piece.kind.footprint_half_extents_m();
        let obb = Obb2 {
            cx: px,
            cz: pz,
            hx: he[0] * piece.scale_xz,
            hz: he[1] * piece.scale_xz,
            yaw: pyaw,
        };
        if planned.iter().any(|p| p.obb.overlaps(obb, 0.25)) {
            if piece.required {
                return false;
            }
            continue;
        }
        let Some((min_y, max_y)) = validate_land_footprint(
            map,
            excl,
            px,
            pz,
            pyaw,
            he,
            piece.scale_xz,
            piece.kind.is_tall(),
            false,
            piece.avoid_rural_los,
            piece.landmark_extra_m,
            piece.obb_pad_m,
        ) else {
            if piece.required {
                return false;
            }
            continue;
        };
        if max_y - min_y > piece.max_y_span_m {
            if piece.required {
                return false;
            }
            continue;
        }
        let y = match piece.anchor_y {
            AnchorY::MinSink(sink) => min_y - sink,
            AnchorY::MaxFlush(sink) => max_y - sink,
        };
        let custom_tint = piece_tint(rng, dist, piece.kind);
        planned.push(PlannedPiece {
            inst: DressingInstance {
                kind: piece.kind,
                x: px,
                y,
                z: pz,
                yaw_rad: pyaw,
                scale_xz: piece.scale_xz,
                scale_y: piece.scale_y,
                custom_tint,
            },
            obb,
        });
    }

    if planned.is_empty() {
        return false;
    }

    for p in planned {
        let kind = p.inst.kind;
        excl.insert_obb(p.obb);
        stamp_covering_disks(macro_grid, p.obb, 2.5, MAX_MACRO_DISK_M);
        if kind.is_tall() || kind.has_solid_collider() || kind == DressingKind::GardenTrellisBed {
            stamp_covering_disks(tree_grid, p.obb, 1.8, MAX_TREE_DISK_M);
        }
        match kind {
            DressingKind::PineGrove => anchors.pine_groves.push([p.inst.x, p.inst.z]),
            DressingKind::OakGrove => anchors.oak_groves.push([p.inst.x, p.inst.z]),
            DressingKind::RockOutcrop => anchors.outcrops.push([p.inst.x, p.inst.z]),
            _ => {}
        }
        layout.push(p.inst);
    }
    true
}

#[allow(clippy::too_many_arguments)]
fn try_place_shore_dock(
    map: &IslandMap,
    rng: &mut StdRng,
    excl: &mut ExclusionIndex,
    tree_grid: &mut SpatialDiskGrid,
    macro_grid: &mut SpatialDiskGrid,
    anchors: &mut GroveAnchors,
    dock_grid: &mut SpatialDiskGrid,
    layout: &mut WorldDressingLayout,
    x: f32,
    z: f32,
    water_tx: f32,
    water_tz: f32,
    req_district: District,
    avoid_rural_los: bool,
) -> bool {
    if map.district_at(x, z) != req_district {
        return false;
    }
    if dock_grid.overlaps(x, z, SITE_DOCK_RADIUS_M, SITE_DOCK_RADIUS_M) {
        return false;
    }
    let yaw = yaw_facing(x, z, water_tx, water_tz);
    let piece = [SitePiece {
        kind: DressingKind::CoastalDriftwoodDock,
        lx: 0.0,
        lz: 0.0,
        dyaw_rad: 0.0,
        scale_xz: 1.0,
        scale_y: 1.0,
        anchor_y: AnchorY::MaxFlush(DOCK_UPHILL_SINK_M),
        max_y_span_m: SPAN_DOCK_BANK_M,
        landmark_extra_m: 4.0,
        obb_pad_m: 1.2,
        avoid_rural_los,
        required: true,
        required_district: Some(req_district),
    }];
    if try_commit_site(
        map, rng, excl, tree_grid, macro_grid, anchors, layout, x, z, yaw, &piece,
    ) {
        dock_grid.insert(x, z, SITE_DOCK_RADIUS_M);
        return true;
    }
    false
}

fn place_pond_docks(
    map: &IslandMap,
    rng: &mut StdRng,
    excl: &mut ExclusionIndex,
    tree_grid: &mut SpatialDiskGrid,
    macro_grid: &mut SpatialDiskGrid,
    anchors: &mut GroveAnchors,
    dock_grid: &mut SpatialDiskGrid,
    layout: &mut WorldDressingLayout,
    pond_slug: &str,
    req_district: District,
    target: usize,
) {
    let Some(pond) = map.ponds.iter().find(|p| p.slug == pond_slug) else {
        return;
    };
    let mut angles: Vec<f32> = (0..32).map(|i| i as f32 * (TAU / 32.0)).collect();
    angles.shuffle(rng);
    let mut placed = 0usize;
    for ang in angles {
        if placed >= target {
            break;
        }
        let (sa, ca) = ang.sin_cos();
        for extra_m in [8.5_f32, 11.5, 14.5, 17.5] {
            let x = pond.x + ca * (pond.rx_m + extra_m);
            let z = pond.z + sa * (pond.rz_m + extra_m);
            if try_place_shore_dock(
                map,
                rng,
                excl,
                tree_grid,
                macro_grid,
                anchors,
                dock_grid,
                layout,
                x,
                z,
                pond.x,
                pond.z,
                req_district,
                false,
            ) {
                placed += 1;
                break;
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn place_stream_docks(
    map: &IslandMap,
    rng: &mut StdRng,
    excl: &mut ExclusionIndex,
    tree_grid: &mut SpatialDiskGrid,
    macro_grid: &mut SpatialDiskGrid,
    anchors: &mut GroveAnchors,
    dock_grid: &mut SpatialDiskGrid,
    layout: &mut WorldDressingLayout,
    streams: &[(&[[f32; 2]], f32)],
    req_district: District,
    avoid_rural_los: bool,
    target: usize,
) {
    let mut placed = 0usize;
    let mut candidates: Vec<([f32; 2], [f32; 2], f32)> = Vec::new();
    for &(pts, half_w) in streams {
        for seg in pts.windows(2) {
            let dx = seg[1][0] - seg[0][0];
            let dz = seg[1][1] - seg[0][1];
            let len = dx.hypot(dz);
            if len < 2.0 {
                continue;
            }
            let mid = [(seg[0][0] + seg[1][0]) * 0.5, (seg[0][1] + seg[1][1]) * 0.5];
            let normal = [-dz / len, dx / len];
            candidates.push((mid, normal, half_w));
        }
    }
    candidates.shuffle(rng);
    for (mid, normal, half_w) in candidates {
        if placed >= target {
            break;
        }
        let side_order = if rng.gen_bool(0.5) {
            [1.0_f32, -1.0_f32]
        } else {
            [-1.0_f32, 1.0_f32]
        };
        'search: for side in side_order {
            for extra_m in [8.5_f32, 12.0, 15.5, 19.0] {
                let off = half_w + extra_m;
                let x = mid[0] + normal[0] * side * off;
                let z = mid[1] + normal[1] * side * off;
                if try_place_shore_dock(
                    map,
                    rng,
                    excl,
                    tree_grid,
                    macro_grid,
                    anchors,
                    dock_grid,
                    layout,
                    x,
                    z,
                    mid[0],
                    mid[1],
                    req_district,
                    avoid_rural_los,
                ) {
                    placed += 1;
                    break 'search;
                }
            }
        }
    }
}

/// Generate shuffled world `(x, z)` centers inside open city grid blocks matching `period/phase/angle`.
fn collect_grid_block_centers(
    map: &IslandMap,
    rng: &mut StdRng,
    angle_rad: f32,
    period_m: f32,
    phase_m: f32,
    req_district: District,
    x_bounds: [f32; 2],
    z_bounds: [f32; 2],
) -> Vec<[f32; 2]> {
    let corners = [
        rotate_grid_xz(x_bounds[0], z_bounds[0], angle_rad),
        rotate_grid_xz(x_bounds[1], z_bounds[0], angle_rad),
        rotate_grid_xz(x_bounds[0], z_bounds[1], angle_rad),
        rotate_grid_xz(x_bounds[1], z_bounds[1], angle_rad),
    ];
    let min_u = corners.iter().map(|p| p[0]).fold(f32::INFINITY, f32::min);
    let max_u = corners.iter().map(|p| p[0]).fold(f32::NEG_INFINITY, f32::max);
    let min_v = corners.iter().map(|p| p[1]).fold(f32::INFINITY, f32::min);
    let max_v = corners.iter().map(|p| p[1]).fold(f32::NEG_INFINITY, f32::max);
    let ku0 = ((min_u - phase_m) / period_m).floor() as i32;
    let ku1 = ((max_u - phase_m) / period_m).ceil() as i32;
    let kv0 = ((min_v - phase_m) / period_m).floor() as i32;
    let kv1 = ((max_v - phase_m) / period_m).ceil() as i32;

    let mut out = Vec::new();
    for ku in ku0..=ku1 {
        for kv in kv0..=kv1 {
            let u = (ku as f32 + 0.5) * period_m + phase_m;
            let v = (kv as f32 + 0.5) * period_m + phase_m;
            let [x, z] = rotate_grid_xz(u, v, -angle_rad);
            if x >= x_bounds[0]
                && x <= x_bounds[1]
                && z >= z_bounds[0]
                && z <= z_bounds[1]
                && map.district_at(x, z) == req_district
                && map.land_mask(x, z) > 0.14
            {
                out.push([x, z]);
            }
        }
    }
    out.shuffle(rng);
    out
}

fn gazebo_park_pieces(
    req_district: District,
    include_hedge: bool,
    include_oak: bool,
    avoid_rural_los: bool,
) -> Vec<SitePiece> {
    let mut pieces = vec![
        SitePiece {
            kind: DressingKind::ParkGazeboPavilion,
            lx: 0.0,
            lz: 0.0,
            dyaw_rad: 0.0,
            scale_xz: 1.0,
            scale_y: 1.0,
            anchor_y: AnchorY::MaxFlush(DECK_UPHILL_SINK_M),
            max_y_span_m: SPAN_DECK_TIGHT_M,
            landmark_extra_m: 6.0,
            obb_pad_m: 1.5,
            avoid_rural_los,
            required: true,
            required_district: Some(req_district),
        },
        SitePiece {
            kind: DressingKind::GardenTrellisBed,
            lx: -5.6,
            lz: 6.2,
            dyaw_rad: 0.0,
            scale_xz: 1.0,
            scale_y: 1.0,
            anchor_y: AnchorY::MaxFlush(BED_UPHILL_SINK_M),
            max_y_span_m: SPAN_BED_M,
            landmark_extra_m: 4.0,
            obb_pad_m: 1.0,
            avoid_rural_los,
            required: true,
            required_district: Some(req_district),
        },
        SitePiece {
            kind: DressingKind::GardenTrellisBed,
            lx: 5.6,
            lz: 6.2,
            dyaw_rad: 0.0,
            scale_xz: 1.0,
            scale_y: 1.0,
            anchor_y: AnchorY::MaxFlush(BED_UPHILL_SINK_M),
            max_y_span_m: SPAN_BED_M,
            landmark_extra_m: 4.0,
            obb_pad_m: 1.0,
            avoid_rural_los,
            required: true,
            required_district: Some(req_district),
        },
    ];
    if include_hedge {
        pieces.push(SitePiece {
            kind: DressingKind::HedgerowBelt,
            lx: 0.0,
            lz: -7.2,
            dyaw_rad: FRAC_PI_2,
            scale_xz: 1.0,
            scale_y: 1.0,
            anchor_y: AnchorY::MinSink(MIN_Y_SINK_HEDGE_M),
            max_y_span_m: SPAN_LINEAR_M,
            landmark_extra_m: 4.0,
            obb_pad_m: 1.0,
            avoid_rural_los,
            required: false,
            required_district: Some(req_district),
        });
    }
    if include_oak {
        pieces.push(SitePiece {
            kind: DressingKind::OakGrove,
            lx: 0.0,
            lz: if include_hedge { -15.4 } else { -10.5 },
            dyaw_rad: 0.0,
            scale_xz: 0.96,
            scale_y: 1.0,
            anchor_y: AnchorY::MinSink(MIN_Y_SINK_GROVE_M),
            max_y_span_m: SPAN_GROVE_M,
            landmark_extra_m: 6.5,
            obb_pad_m: 1.6,
            avoid_rural_los,
            required: false,
            required_district: Some(req_district),
        });
    }
    pieces
}

fn civic_plaza_pieces(req_district: District, include_oak: bool) -> Vec<SitePiece> {
    let mut pieces = vec![
        SitePiece {
            kind: DressingKind::PlazaKioskFountain,
            lx: 0.0,
            lz: 0.0,
            dyaw_rad: 0.0,
            scale_xz: 1.0,
            scale_y: 1.0,
            anchor_y: AnchorY::MaxFlush(DECK_UPHILL_SINK_M),
            max_y_span_m: SPAN_DECK_TIGHT_M,
            landmark_extra_m: 5.5,
            obb_pad_m: 1.4,
            avoid_rural_los: false,
            required: true,
            required_district: Some(req_district),
        },
        SitePiece {
            kind: DressingKind::GardenTrellisBed,
            lx: -5.8,
            lz: 6.2,
            dyaw_rad: 0.0,
            scale_xz: 1.0,
            scale_y: 1.0,
            anchor_y: AnchorY::MaxFlush(BED_UPHILL_SINK_M),
            max_y_span_m: SPAN_BED_M,
            landmark_extra_m: 3.5,
            obb_pad_m: 0.9,
            avoid_rural_los: false,
            required: true,
            required_district: Some(req_district),
        },
        SitePiece {
            kind: DressingKind::GardenTrellisBed,
            lx: 5.8,
            lz: 6.2,
            dyaw_rad: 0.0,
            scale_xz: 1.0,
            scale_y: 1.0,
            anchor_y: AnchorY::MaxFlush(BED_UPHILL_SINK_M),
            max_y_span_m: SPAN_BED_M,
            landmark_extra_m: 3.5,
            obb_pad_m: 0.9,
            avoid_rural_los: false,
            required: true,
            required_district: Some(req_district),
        },
    ];
    if include_oak {
        pieces.push(SitePiece {
            kind: DressingKind::OakGrove,
            lx: 0.0,
            lz: -10.2,
            dyaw_rad: 0.0,
            scale_xz: 0.92,
            scale_y: 0.96,
            anchor_y: AnchorY::MinSink(MIN_Y_SINK_GROVE_M),
            max_y_span_m: SPAN_GROVE_M,
            landmark_extra_m: 5.5,
            obb_pad_m: 1.2,
            avoid_rural_los: false,
            required: false,
            required_district: Some(req_district),
        });
    }
    pieces
}

fn paddock_pieces(u_shaped: bool) -> Vec<SitePiece> {
    let mut pieces = vec![
        SitePiece {
            kind: DressingKind::SplitRailFenceRun,
            lx: -9.5,
            lz: 0.0,
            dyaw_rad: 0.0,
            scale_xz: 1.0,
            scale_y: 1.0,
            anchor_y: AnchorY::MinSink(MIN_Y_SINK_FENCE_M),
            max_y_span_m: SPAN_LINEAR_M,
            landmark_extra_m: 5.0,
            obb_pad_m: 1.2,
            avoid_rural_los: true,
            required: true,
            required_district: Some(District::Rural),
        },
        SitePiece {
            kind: DressingKind::SplitRailFenceRun,
            lx: -1.0,
            lz: -8.5,
            dyaw_rad: FRAC_PI_2,
            scale_xz: 1.0,
            scale_y: 1.0,
            anchor_y: AnchorY::MinSink(MIN_Y_SINK_FENCE_M),
            max_y_span_m: SPAN_LINEAR_M,
            landmark_extra_m: 5.0,
            obb_pad_m: 1.2,
            avoid_rural_los: true,
            required: true,
            required_district: Some(District::Rural),
        },
        SitePiece {
            kind: DressingKind::HaystackMound,
            lx: -1.0,
            lz: -1.5,
            dyaw_rad: 0.15,
            scale_xz: 1.0,
            scale_y: 1.0,
            anchor_y: AnchorY::MinSink(MIN_Y_SINK_HAY_M),
            max_y_span_m: SPAN_LINEAR_M,
            landmark_extra_m: 5.0,
            obb_pad_m: 1.2,
            avoid_rural_los: true,
            required: false,
            required_district: Some(District::Rural),
        },
        SitePiece {
            kind: DressingKind::HedgerowBelt,
            lx: -1.0,
            lz: -12.6,
            dyaw_rad: FRAC_PI_2,
            scale_xz: 1.0,
            scale_y: 1.0,
            anchor_y: AnchorY::MinSink(MIN_Y_SINK_HEDGE_M),
            max_y_span_m: SPAN_LINEAR_M,
            landmark_extra_m: 5.0,
            obb_pad_m: 1.2,
            avoid_rural_los: true,
            required: false,
            required_district: Some(District::Rural),
        },
    ];
    if u_shaped {
        pieces.push(SitePiece {
            kind: DressingKind::SplitRailFenceRun,
            lx: 7.5,
            lz: 0.0,
            dyaw_rad: 0.0,
            scale_xz: 1.0,
            scale_y: 1.0,
            anchor_y: AnchorY::MinSink(MIN_Y_SINK_FENCE_M),
            max_y_span_m: SPAN_LINEAR_M,
            landmark_extra_m: 5.0,
            obb_pad_m: 1.2,
            avoid_rural_los: true,
            required: false,
            required_district: Some(District::Rural),
        });
    }
    pieces
}

fn orchard_pieces(req_district: District, cols: usize, avoid_rural_los: bool) -> Vec<SitePiece> {
    let mut pieces = Vec::with_capacity(cols);
    let half = (cols as f32 - 1.0) * 0.5;
    for i in 0..cols {
        pieces.push(SitePiece {
            kind: DressingKind::OrchardRowCluster,
            lx: (i as f32 - half) * 9.5,
            lz: 0.0,
            dyaw_rad: 0.0,
            scale_xz: 1.0,
            scale_y: 1.0,
            anchor_y: AnchorY::MinSink(MIN_Y_SINK_ORCHARD_M),
            max_y_span_m: SPAN_ORCHARD_M,
            landmark_extra_m: 6.0,
            obb_pad_m: 1.5,
            avoid_rural_los,
            required: i < 2,
            required_district: Some(req_district),
        });
    }
    pieces
}

fn cargo_depot_pieces(req_district: District, count: usize) -> Vec<SitePiece> {
    let mut pieces = Vec::with_capacity(count);
    let half = (count as f32 - 1.0) * 0.5;
    for i in 0..count {
        pieces.push(SitePiece {
            kind: DressingKind::HarborCargoCluster,
            lx: (i as f32 - half) * 9.6,
            lz: 0.0,
            dyaw_rad: 0.0,
            scale_xz: 1.0,
            scale_y: 1.0,
            anchor_y: AnchorY::MaxFlush(DECK_UPHILL_SINK_M),
            max_y_span_m: SPAN_CARGO_M,
            landmark_extra_m: 4.5,
            obb_pad_m: 1.2,
            avoid_rural_los: false,
            required: i == 0,
            required_district: Some(req_district),
        });
    }
    pieces
}

fn place_frontier_layouts(
    map: &IslandMap,
    rng: &mut StdRng,
    excl: &mut ExclusionIndex,
    tree_grid: &mut SpatialDiskGrid,
    macro_grid: &mut SpatialDiskGrid,
    anchors: &mut GroveAnchors,
    dock_grid: &mut SpatialDiskGrid,
    layout: &mut WorldDressingLayout,
) {
    // 1. Hilltop/ridge ranger overlooks (WoodlandTimberCamp + RockOutcrop + FallenLog).
    let mut overlook_grid = SpatialDiskGrid::new(64.0);
    let mut placed = 0usize;
    for _ in 0..14000 {
        if placed >= FRONTIER_OVERLOOK_TARGET {
            break;
        }
        let x = rng.gen_range(-1860.0..-720.0);
        let z = rng.gen_range(-900.0..900.0);
        if map.district_at(x, z) != District::Frontier {
            continue;
        }
        let h = map.height(x, z);
        if h < 18.0 || map.normal(x, z)[1] < 0.72 {
            continue;
        }
        if overlook_grid.overlaps(x, z, SITE_OVERLOOK_RADIUS_M, SITE_OVERLOOK_RADIUS_M) {
            continue;
        }
        let mirror = if rng.gen_bool(0.5) { 1.0_f32 } else { -1.0_f32 };
        let pieces = [
            SitePiece {
                kind: DressingKind::WoodlandTimberCamp,
                lx: 0.0,
                lz: 0.0,
                dyaw_rad: 0.0,
                scale_xz: 1.0,
                scale_y: 1.0,
                anchor_y: AnchorY::MaxFlush(CAMP_UPHILL_SINK_M),
                max_y_span_m: SPAN_CAMP_M,
                landmark_extra_m: 6.5,
                obb_pad_m: 1.8,
                avoid_rural_los: true,
                required: true,
                required_district: Some(District::Frontier),
            },
            SitePiece {
                kind: DressingKind::RockOutcrop,
                lx: mirror * 10.6,
                lz: -4.2,
                dyaw_rad: rng.gen_range(-0.4..0.4),
                scale_xz: 0.96,
                scale_y: 0.92,
                anchor_y: AnchorY::MinSink(MIN_Y_SINK_OUTCROP_M),
                max_y_span_m: 4.5,
                landmark_extra_m: 8.0,
                obb_pad_m: 2.0,
                avoid_rural_los: true,
                required: false,
                required_district: Some(District::Frontier),
            },
            SitePiece {
                kind: DressingKind::FallenLog,
                lx: -mirror * 7.8,
                lz: 2.0,
                dyaw_rad: mirror * 0.35,
                scale_xz: 1.0,
                scale_y: 1.0,
                anchor_y: AnchorY::MinSink(MIN_Y_SINK_LOG_M),
                max_y_span_m: 2.8,
                landmark_extra_m: 4.5,
                obb_pad_m: 1.4,
                avoid_rural_los: true,
                required: false,
                required_district: Some(District::Frontier),
            },
        ];
        let yaw = rng.gen_range(0.0..TAU);
        if try_commit_site(
            map,
            rng,
            excl,
            tree_grid,
            macro_grid,
            anchors,
            layout,
            x,
            z,
            yaw,
            &pieces,
        ) {
            overlook_grid.insert(x, z, SITE_OVERLOOK_RADIUS_M);
            placed += 1;
        }
    }

    // 2. Valley logging landings (WoodlandTimberCamp + twin FallenLogs).
    let mut log_grid = SpatialDiskGrid::new(64.0);
    let mut logging_placed = 0usize;
    for _ in 0..12000 {
        if logging_placed >= FRONTIER_LOGGING_TARGET {
            break;
        }
        let x = rng.gen_range(-1620.0..-720.0);
        let z = rng.gen_range(-680.0..760.0);
        if map.district_at(x, z) != District::Frontier {
            continue;
        }
        let h = map.height(x, z);
        if h > 38.0 || map.normal(x, z)[1] < 0.78 {
            continue;
        }
        if overlook_grid.overlaps(x, z, SITE_LOGGING_RADIUS_M, SITE_OVERLOOK_RADIUS_M)
            || log_grid.overlaps(x, z, SITE_LOGGING_RADIUS_M, SITE_LOGGING_RADIUS_M)
        {
            continue;
        }
        let pieces = [
            SitePiece {
                kind: DressingKind::WoodlandTimberCamp,
                lx: 0.0,
                lz: 0.0,
                dyaw_rad: 0.0,
                scale_xz: 1.0,
                scale_y: 1.0,
                anchor_y: AnchorY::MaxFlush(CAMP_UPHILL_SINK_M),
                max_y_span_m: SPAN_CAMP_M,
                landmark_extra_m: 6.0,
                obb_pad_m: 1.6,
                avoid_rural_los: true,
                required: true,
                required_district: Some(District::Frontier),
            },
            SitePiece {
                kind: DressingKind::FallenLog,
                lx: -7.5,
                lz: -1.0,
                dyaw_rad: 0.08,
                scale_xz: 1.0,
                scale_y: 1.0,
                anchor_y: AnchorY::MinSink(MIN_Y_SINK_LOG_M),
                max_y_span_m: 2.5,
                landmark_extra_m: 4.5,
                obb_pad_m: 1.2,
                avoid_rural_los: true,
                required: false,
                required_district: Some(District::Frontier),
            },
            SitePiece {
                kind: DressingKind::FallenLog,
                lx: 7.5,
                lz: -0.6,
                dyaw_rad: -0.10,
                scale_xz: 1.0,
                scale_y: 1.0,
                anchor_y: AnchorY::MinSink(MIN_Y_SINK_LOG_M),
                max_y_span_m: 2.5,
                landmark_extra_m: 4.5,
                obb_pad_m: 1.2,
                avoid_rural_los: true,
                required: false,
                required_district: Some(District::Frontier),
            },
        ];
        let yaw = rng.gen_range(0.0..TAU);
        if try_commit_site(
            map,
            rng,
            excl,
            tree_grid,
            macro_grid,
            anchors,
            layout,
            x,
            z,
            yaw,
            &pieces,
        ) {
            log_grid.insert(x, z, SITE_LOGGING_RADIUS_M);
            logging_placed += 1;
        }
    }

    // 3. Alpine Tarn & tributary/upper-river shore decks facing water from dry bank.
    place_pond_docks(
        map,
        rng,
        excl,
        tree_grid,
        macro_grid,
        anchors,
        dock_grid,
        layout,
        SLUG_ALPINE_TARN,
        District::Frontier,
        FRONTIER_TARN_DOCK_TARGET,
    );
    let frontier_streams: [(&[[f32; 2]], f32); 3] = [
        (&map.river_branch_n, stream_spec(StreamId::RiverBranchNorth).wetted_half_w_m),
        (&map.river_branch_s, stream_spec(StreamId::RiverBranchSouth).wetted_half_w_m),
        (&map.river_main, stream_spec(StreamId::RiverMain).wetted_half_w_m),
    ];
    place_stream_docks(
        map,
        rng,
        excl,
        tree_grid,
        macro_grid,
        anchors,
        dock_grid,
        layout,
        &frontier_streams,
        District::Frontier,
        true,
        FRONTIER_TRIB_DOCK_TARGET,
    );
}

fn place_rural_layouts(
    map: &IslandMap,
    rng: &mut StdRng,
    excl: &mut ExclusionIndex,
    tree_grid: &mut SpatialDiskGrid,
    macro_grid: &mut SpatialDiskGrid,
    anchors: &mut GroveAnchors,
    dock_grid: &mut SpatialDiskGrid,
    layout: &mut WorldDressingLayout,
) {
    // 1. 26.4 deg-aligned pasture paddocks (L/U-shaped split-rail borders + haystack + hedgerow).
    let mut paddock_grid = SpatialDiskGrid::new(48.0);
    let mut paddocks = 0usize;
    for _ in 0..18000 {
        if paddocks >= RURAL_PADDOCK_TARGET {
            break;
        }
        let x = rng.gen_range(-840.0..-170.0);
        let z = rng.gen_range(-840.0..840.0);
        if map.district_at(x, z) != District::Rural || map.normal(x, z)[1] < 0.80 {
            continue;
        }
        if paddock_grid.overlaps(x, z, SITE_PADDOCK_RADIUS_M, SITE_PADDOCK_RADIUS_M) {
            continue;
        }
        let quarter = rng.gen_range(0..4) as f32 * FRAC_PI_2;
        let yaw = RURAL_FIELD_YAW_RAD + quarter;
        let pieces = paddock_pieces(rng.gen_bool(0.62));
        if try_commit_site(
            map, rng, excl, tree_grid, macro_grid, anchors, layout, x, z, yaw, &pieces,
        ) {
            paddock_grid.insert(x, z, SITE_PADDOCK_RADIUS_M);
            paddocks += 1;
        }
    }

    // 2. Terraced hillside apple orchards (parallel rows of OrchardRowCluster aligned at 26.4 deg).
    let mut orchard_grid = SpatialDiskGrid::new(48.0);
    let mut orchards = 0usize;
    for _ in 0..14000 {
        if orchards >= RURAL_ORCHARD_TARGET {
            break;
        }
        let x = rng.gen_range(-830.0..-170.0);
        let z = rng.gen_range(-820.0..820.0);
        if map.district_at(x, z) != District::Rural || map.normal(x, z)[1] < 0.72 {
            continue;
        }
        if orchard_grid.overlaps(x, z, SITE_ORCHARD_RADIUS_M, SITE_ORCHARD_RADIUS_M)
            || paddock_grid.overlaps(x, z, 36.0, SITE_PADDOCK_RADIUS_M)
        {
            continue;
        }
        let yaw = RURAL_FIELD_YAW_RAD + if rng.gen_bool(0.5) { 0.0 } else { FRAC_PI_2 };
        let cols = if rng.gen_bool(0.55) { 3 } else { 2 };
        let pieces = orchard_pieces(District::Rural, cols, true);
        if try_commit_site(
            map, rng, excl, tree_grid, macro_grid, anchors, layout, x, z, yaw, &pieces,
        ) {
            orchard_grid.insert(x, z, SITE_ORCHARD_RADIUS_M);
            orchards += 1;
        }
    }

    // 3. Extra aligned pasture lane fence borders (pairs end-to-end).
    let mut lane_grid = SpatialDiskGrid::new(36.0);
    let mut lanes = 0usize;
    for _ in 0..8000 {
        if lanes >= RURAL_LANE_FENCE_TARGET {
            break;
        }
        let x = rng.gen_range(-820.0..-180.0);
        let z = rng.gen_range(-820.0..820.0);
        if map.district_at(x, z) != District::Rural || map.normal(x, z)[1] < 0.78 {
            continue;
        }
        if lane_grid.overlaps(x, z, SITE_FENCE_LANE_RADIUS_M, SITE_FENCE_LANE_RADIUS_M) {
            continue;
        }
        let yaw = RURAL_FIELD_YAW_RAD + if rng.gen_bool(0.5) { 0.0 } else { FRAC_PI_2 };
        let pieces = [
            SitePiece {
                kind: DressingKind::SplitRailFenceRun,
                lx: 0.0,
                lz: -7.5,
                dyaw_rad: 0.0,
                scale_xz: 1.0,
                scale_y: 1.0,
                anchor_y: AnchorY::MinSink(MIN_Y_SINK_FENCE_M),
                max_y_span_m: SPAN_LINEAR_M,
                landmark_extra_m: 4.5,
                obb_pad_m: 1.0,
                avoid_rural_los: true,
                required: true,
                required_district: Some(District::Rural),
            },
            SitePiece {
                kind: DressingKind::SplitRailFenceRun,
                lx: 0.0,
                lz: 7.5,
                dyaw_rad: 0.0,
                scale_xz: 1.0,
                scale_y: 1.0,
                anchor_y: AnchorY::MinSink(MIN_Y_SINK_FENCE_M),
                max_y_span_m: SPAN_LINEAR_M,
                landmark_extra_m: 4.5,
                obb_pad_m: 1.0,
                avoid_rural_los: true,
                required: false,
                required_district: Some(District::Rural),
            },
        ];
        if try_commit_site(
            map, rng, excl, tree_grid, macro_grid, anchors, layout, x, z, yaw, &pieces,
        ) {
            lane_grid.insert(x, z, SITE_FENCE_LANE_RADIUS_M);
            lanes += 1;
        }
    }

    // 4. `river_main` valley fishing jetties.
    let rural_streams: [(&[[f32; 2]], f32); 1] =
        [(&map.river_main, stream_spec(StreamId::RiverMain).wetted_half_w_m)];
    place_stream_docks(
        map,
        rng,
        excl,
        tree_grid,
        macro_grid,
        anchors,
        dock_grid,
        layout,
        &rural_streams,
        District::Rural,
        true,
        RURAL_RIVER_DOCK_TARGET,
    );
}

fn place_rurban_layouts(
    map: &IslandMap,
    rng: &mut StdRng,
    excl: &mut ExclusionIndex,
    tree_grid: &mut SpatialDiskGrid,
    macro_grid: &mut SpatialDiskGrid,
    anchors: &mut GroveAnchors,
    layout: &mut WorldDressingLayout,
) {
    // 1. Estate hilltop gazebos (ParkGazeboPavilion + symmetric GardenTrellisBed pair + OakGrove).
    let mut gazebo_grid = SpatialDiskGrid::new(56.0);
    let mut gazebos = 0usize;
    for _ in 0..16000 {
        if gazebos >= RURBAN_GAZEBO_TARGET {
            break;
        }
        let x = rng.gen_range(-340.0..60.0);
        let z = rng.gen_range(-820.0..800.0);
        if map.district_at(x, z) != District::Rurban || map.normal(x, z)[1] < 0.78 {
            continue;
        }
        if gazebo_grid.overlaps(x, z, SITE_GAZEBO_RADIUS_M, SITE_GAZEBO_RADIUS_M) {
            continue;
        }
        let pieces = gazebo_park_pieces(District::Rurban, false, true, false);
        let yaw = rng.gen_range(0.0..TAU);
        if try_commit_site(
            map,
            rng,
            excl,
            tree_grid,
            macro_grid,
            anchors,
            layout,
            x,
            z,
            yaw,
            &pieces,
        ) {
            gazebo_grid.insert(x, z, SITE_GAZEBO_RADIUS_M);
            gazebos += 1;
        }
    }

    // 2. Estate orchard groves.
    let mut orchard_grid = SpatialDiskGrid::new(48.0);
    let mut orchards = 0usize;
    for _ in 0..14000 {
        if orchards >= RURBAN_ORCHARD_TARGET {
            break;
        }
        let x = rng.gen_range(-340.0..60.0);
        let z = rng.gen_range(-820.0..800.0);
        if map.district_at(x, z) != District::Rurban || map.normal(x, z)[1] < 0.74 {
            continue;
        }
        if orchard_grid.overlaps(x, z, SITE_ORCHARD_RADIUS_M, SITE_ORCHARD_RADIUS_M) {
            continue;
        }
        let yaw = RURAL_FIELD_YAW_RAD + if rng.gen_bool(0.5) { 0.0 } else { FRAC_PI_2 };
        let cols = if rng.gen_bool(0.45) { 3 } else { 2 };
        let pieces = orchard_pieces(District::Rurban, cols, false);
        if try_commit_site(
            map, rng, excl, tree_grid, macro_grid, anchors, layout, x, z, yaw, &pieces,
        ) {
            orchard_grid.insert(x, z, SITE_ORCHARD_RADIUS_M);
            orchards += 1;
        }
    }

    // 3. Estate split-rail lane borders.
    let mut lane_grid = SpatialDiskGrid::new(36.0);
    let mut lanes = 0usize;
    for _ in 0..12000 {
        if lanes >= RURBAN_FENCE_LANE_TARGET {
            break;
        }
        let x = rng.gen_range(-340.0..60.0);
        let z = rng.gen_range(-820.0..800.0);
        if map.district_at(x, z) != District::Rurban || map.normal(x, z)[1] < 0.76 {
            continue;
        }
        if lane_grid.overlaps(x, z, SITE_FENCE_LANE_RADIUS_M, SITE_FENCE_LANE_RADIUS_M) {
            continue;
        }
        let yaw = RURAL_FIELD_YAW_RAD + if rng.gen_bool(0.5) { 0.0 } else { FRAC_PI_2 };
        let pieces = [
            SitePiece {
                kind: DressingKind::SplitRailFenceRun,
                lx: 0.0,
                lz: -7.5,
                dyaw_rad: 0.0,
                scale_xz: 1.0,
                scale_y: 1.0,
                anchor_y: AnchorY::MinSink(MIN_Y_SINK_FENCE_M),
                max_y_span_m: SPAN_LINEAR_M,
                landmark_extra_m: 4.5,
                obb_pad_m: 1.0,
                avoid_rural_los: false,
                required: true,
                required_district: Some(District::Rurban),
            },
            SitePiece {
                kind: DressingKind::SplitRailFenceRun,
                lx: 0.0,
                lz: 7.5,
                dyaw_rad: 0.0,
                scale_xz: 1.0,
                scale_y: 1.0,
                anchor_y: AnchorY::MinSink(MIN_Y_SINK_FENCE_M),
                max_y_span_m: SPAN_LINEAR_M,
                landmark_extra_m: 4.5,
                obb_pad_m: 1.0,
                avoid_rural_los: false,
                required: false,
                required_district: Some(District::Rurban),
            },
        ];
        if try_commit_site(
            map, rng, excl, tree_grid, macro_grid, anchors, layout, x, z, yaw, &pieces,
        ) {
            lane_grid.insert(x, z, SITE_FENCE_LANE_RADIUS_M);
            lanes += 1;
        }
    }
}

fn place_suburban_layouts(
    map: &IslandMap,
    rng: &mut StdRng,
    excl: &mut ExclusionIndex,
    tree_grid: &mut SpatialDiskGrid,
    macro_grid: &mut SpatialDiskGrid,
    anchors: &mut GroveAnchors,
    dock_grid: &mut SpatialDiskGrid,
    layout: &mut WorldDressingLayout,
) {
    // 1. Lakeside boardwalk jetties around Central Park Pond and North Pond.
    place_pond_docks(
        map,
        rng,
        excl,
        tree_grid,
        macro_grid,
        anchors,
        dock_grid,
        layout,
        SLUG_CENTRAL_POND,
        District::Suburban,
        SUBURBAN_POND_DOCK_TARGET_EACH,
    );
    place_pond_docks(
        map,
        rng,
        excl,
        tree_grid,
        macro_grid,
        anchors,
        dock_grid,
        layout,
        SLUG_NORTH_POND,
        District::Suburban,
        SUBURBAN_POND_DOCK_TARGET_EACH,
    );

    // 2. Greenbelt pocket parks ringing Central Park & North Pond first, then filling Suburban voids.
    let mut park_grid = SpatialDiskGrid::new(56.0);
    let mut placed = 0usize;
    let pond_rings = [
        (SLUG_CENTRAL_POND, 58.0_f32, 130.0_f32, 4usize),
        (SLUG_NORTH_POND, 48.0_f32, 108.0_f32, 3usize),
    ];
    for (slug, r_min, r_max, cap) in pond_rings {
        let Some(pond) = map.ponds.iter().find(|p| p.slug == slug) else {
            continue;
        };
        let mut ring_placed = 0usize;
        for _ in 0..1600 {
            if ring_placed >= cap || placed >= SUBURBAN_PARK_TARGET {
                break;
            }
            let ang = rng.gen_range(0.0..TAU);
            let rad = rng.gen_range(r_min..r_max);
            let x = pond.x + ang.cos() * rad;
            let z = pond.z + ang.sin() * rad;
            if map.district_at(x, z) != District::Suburban || map.normal(x, z)[1] < 0.78 {
                continue;
            }
            if park_grid.overlaps(x, z, SITE_GAZEBO_RADIUS_M, SITE_GAZEBO_RADIUS_M) {
                continue;
            }
            let yaw = yaw_facing(x, z, pond.x, pond.z);
            let pieces = gazebo_park_pieces(District::Suburban, true, true, false);
            if try_commit_site(
                map, rng, excl, tree_grid, macro_grid, anchors, layout, x, z, yaw, &pieces,
            ) {
                park_grid.insert(x, z, SITE_GAZEBO_RADIUS_M);
                ring_placed += 1;
                placed += 1;
            }
        }
    }

    for _ in 0..18000 {
        if placed >= SUBURBAN_PARK_TARGET {
            break;
        }
        let x = rng.gen_range(-80.0..520.0);
        let z = rng.gen_range(-800.0..790.0);
        if map.district_at(x, z) != District::Suburban || map.normal(x, z)[1] < 0.78 {
            continue;
        }
        if park_grid.overlaps(x, z, SITE_GAZEBO_RADIUS_M, SITE_GAZEBO_RADIUS_M) {
            continue;
        }
        let pieces = gazebo_park_pieces(District::Suburban, true, true, false);
        let yaw = rng.gen_range(0.0..TAU);
        if try_commit_site(
            map,
            rng,
            excl,
            tree_grid,
            macro_grid,
            anchors,
            layout,
            x,
            z,
            yaw,
            &pieces,
        ) {
            park_grid.insert(x, z, SITE_GAZEBO_RADIUS_M);
            placed += 1;
        }
    }
}

fn place_peri_urban_layouts(
    map: &IslandMap,
    rng: &mut StdRng,
    excl: &mut ExclusionIndex,
    tree_grid: &mut SpatialDiskGrid,
    macro_grid: &mut SpatialDiskGrid,
    anchors: &mut GroveAnchors,
    layout: &mut WorldDressingLayout,
) {
    // 1. Structured freight/service depots tucked off highway & rail.
    let mut depot_grid = SpatialDiskGrid::new(40.0);
    let mut depots = 0usize;
    for _ in 0..18000 {
        if depots >= PERI_DEPOT_TARGET {
            break;
        }
        let x = rng.gen_range(370.0..610.0);
        let z = rng.gen_range(-740.0..620.0);
        if map.district_at(x, z) != District::PeriUrban || map.normal(x, z)[1] < 0.80 {
            continue;
        }
        if depot_grid.overlaps(x, z, SITE_DEPOT_RADIUS_M, SITE_DEPOT_RADIUS_M) {
            continue;
        }
        let yaw = if rng.gen_bool(0.65) {
            0.0
        } else {
            FRAC_PI_2
        } + rng.gen_range(-0.12..0.12);
        let count = if rng.gen_bool(0.55) { 2 } else { 3 };
        let pieces = cargo_depot_pieces(District::PeriUrban, count);
        if try_commit_site(
            map, rng, excl, tree_grid, macro_grid, anchors, layout, x, z, yaw, &pieces,
        ) {
            depot_grid.insert(x, z, SITE_DEPOT_RADIUS_M);
            depots += 1;
        }
    }

    // 2. Hillside rest-stop pocket parks (ParkGazeboPavilion + GardenTrellisBed pair).
    let mut rest_grid = SpatialDiskGrid::new(48.0);
    let mut stops = 0usize;
    for _ in 0..16000 {
        if stops >= PERI_REST_STOP_TARGET {
            break;
        }
        let x = rng.gen_range(370.0..610.0);
        let z = rng.gen_range(-740.0..620.0);
        if map.district_at(x, z) != District::PeriUrban || map.normal(x, z)[1] < 0.78 {
            continue;
        }
        if rest_grid.overlaps(x, z, SITE_GAZEBO_RADIUS_M, SITE_GAZEBO_RADIUS_M)
            || depot_grid.overlaps(x, z, 36.0, SITE_DEPOT_RADIUS_M)
        {
            continue;
        }
        let pieces = gazebo_park_pieces(District::PeriUrban, false, false, false);
        let yaw = rng.gen_range(0.0..TAU);
        if try_commit_site(
            map,
            rng,
            excl,
            tree_grid,
            macro_grid,
            anchors,
            layout,
            x,
            z,
            yaw,
            &pieces,
        ) {
            rest_grid.insert(x, z, SITE_GAZEBO_RADIUS_M);
            stops += 1;
        }
    }
}

fn place_urban_layouts(
    map: &IslandMap,
    rng: &mut StdRng,
    excl: &mut ExclusionIndex,
    tree_grid: &mut SpatialDiskGrid,
    macro_grid: &mut SpatialDiskGrid,
    anchors: &mut GroveAnchors,
    dock_grid: &mut SpatialDiskGrid,
    layout: &mut WorldDressingLayout,
) {
    // 1. Empty Urban grid block-interior civic pocket plazas.
    let mut plaza_grid = SpatialDiskGrid::new(48.0);
    let mut plazas = 0usize;
    let blocks = collect_grid_block_centers(
        map,
        rng,
        URBAN_GRID_ANGLE_RAD,
        URBAN_GRID_PERIOD_M,
        URBAN_GRID_PHASE_M,
        District::Urban,
        [520.0, 1080.0],
        [-580.0, 740.0],
    );
    for [bx, bz] in blocks {
        if plazas >= URBAN_PLAZA_TARGET {
            break;
        }
        if plaza_grid.overlaps(bx, bz, SITE_PLAZA_RADIUS_M, SITE_PLAZA_RADIUS_M) {
            continue;
        }
        let yaw = URBAN_GRID_YAW_RAD + rng.gen_range(0..4) as f32 * FRAC_PI_2;
        let pieces = civic_plaza_pieces(District::Urban, true);
        if try_commit_site(
            map, rng, excl, tree_grid, macro_grid, anchors, layout, bx, bz, yaw, &pieces,
        ) {
            plaza_grid.insert(bx, bz, SITE_PLAZA_RADIUS_M);
            plazas += 1;
        }
    }
    for _ in 0..10000 {
        if plazas >= URBAN_PLAZA_TARGET {
            break;
        }
        let x = rng.gen_range(520.0..1060.0);
        let z = rng.gen_range(-520.0..720.0);
        if map.district_at(x, z) != District::Urban
            || plaza_grid.overlaps(x, z, SITE_PLAZA_RADIUS_M, SITE_PLAZA_RADIUS_M)
        {
            continue;
        }
        let yaw = URBAN_GRID_YAW_RAD + rng.gen_range(0..4) as f32 * FRAC_PI_2;
        let pieces = civic_plaza_pieces(District::Urban, true);
        if try_commit_site(
            map, rng, excl, tree_grid, macro_grid, anchors, layout, x, z, yaw, &pieces,
        ) {
            plaza_grid.insert(x, z, SITE_PLAZA_RADIUS_M);
            plazas += 1;
        }
    }

    // 2. Working harborfront cargo yards near Marina / SeafoodMarket / Aquarium.
    let mut yard_grid = SpatialDiskGrid::new(40.0);
    let mut yards = 0usize;
    let harbor_anchors = [
        LandmarkId::BoardwalkMarina.spec(),
        LandmarkId::SeafoodMarket.spec(),
        LandmarkId::Aquarium.spec(),
    ];
    for sp in harbor_anchors {
        for _ in 0..1200 {
            if yards >= URBAN_HARBOR_YARD_TARGET {
                break;
            }
            let ang = rng.gen_range(0.0..TAU);
            let rad = rng.gen_range(30.0..125.0);
            let x = sp.x + ang.cos() * rad;
            let z = sp.z + ang.sin() * rad;
            if map.district_at(x, z) != District::Urban
                || yard_grid.overlaps(x, z, SITE_DEPOT_RADIUS_M, SITE_DEPOT_RADIUS_M)
            {
                continue;
            }
            let yaw = URBAN_GRID_YAW_RAD + if rng.gen_bool(0.5) { 0.0 } else { FRAC_PI_2 };
            let pieces = cargo_depot_pieces(District::Urban, 2);
            if try_commit_site(
                map, rng, excl, tree_grid, macro_grid, anchors, layout, x, z, yaw, &pieces,
            ) {
                yard_grid.insert(x, z, SITE_DEPOT_RADIUS_M);
                yards += 1;
            }
        }
    }
    for _ in 0..8000 {
        if yards >= URBAN_HARBOR_YARD_TARGET {
            break;
        }
        let x = rng.gen_range(680.0..1080.0);
        let z = rng.gen_range(-220.0..730.0);
        if map.district_at(x, z) != District::Urban
            || yard_grid.overlaps(x, z, SITE_DEPOT_RADIUS_M, SITE_DEPOT_RADIUS_M)
        {
            continue;
        }
        let yaw = URBAN_GRID_YAW_RAD + if rng.gen_bool(0.5) { 0.0 } else { FRAC_PI_2 };
        let pieces = cargo_depot_pieces(District::Urban, 2);
        if try_commit_site(
            map, rng, excl, tree_grid, macro_grid, anchors, layout, x, z, yaw, &pieces,
        ) {
            yard_grid.insert(x, z, SITE_DEPOT_RADIUS_M);
            yards += 1;
        }
    }

    // 3. Dry-shore harborfront decks along Urban channel facing east toward water.
    let mut z_samples: Vec<f32> = (-440..=700).step_by(24).map(|v| v as f32).collect();
    z_samples.shuffle(rng);
    let mut docks = 0usize;
    for z in z_samples {
        if docks >= URBAN_CHANNEL_DOCK_TARGET {
            break;
        }
        let Some(shore_x) = map.urban_west_channel_shore_x(z) else {
            continue;
        };
        let ch_x = channel_center_x(z);
        for inland_m in [13.5_f32, 18.0, 23.0, 28.0] {
            let x = shore_x - inland_m;
            if try_place_shore_dock(
                map,
                rng,
                excl,
                tree_grid,
                macro_grid,
                anchors,
                dock_grid,
                layout,
                x,
                z,
                ch_x,
                z,
                District::Urban,
                false,
            ) {
                docks += 1;
                break;
            }
        }
    }
}

fn place_megalopolis_layouts(
    map: &IslandMap,
    rng: &mut StdRng,
    excl: &mut ExclusionIndex,
    tree_grid: &mut SpatialDiskGrid,
    macro_grid: &mut SpatialDiskGrid,
    anchors: &mut GroveAnchors,
    layout: &mut WorldDressingLayout,
) {
    // 1. Open block corporate courtyards & station forecourts (PlazaKioskFountain + GardenTrellisBed pair).
    let mut court_grid = SpatialDiskGrid::new(48.0);
    let mut courts = 0usize;
    let blocks = collect_grid_block_centers(
        map,
        rng,
        MEGA_GRID_ANGLE_RAD,
        MEGA_GRID_PERIOD_M,
        MEGA_GRID_PHASE_M,
        District::Megalopolis,
        [1020.0, 1860.0],
        [-780.0, 480.0],
    );
    for [bx, bz] in blocks {
        if courts >= MEGA_COURTYARD_TARGET {
            break;
        }
        if court_grid.overlaps(bx, bz, SITE_PLAZA_RADIUS_M, SITE_PLAZA_RADIUS_M) {
            continue;
        }
        let yaw = MEGA_GRID_YAW_RAD + rng.gen_range(0..4) as f32 * FRAC_PI_2;
        let pieces = civic_plaza_pieces(District::Megalopolis, false);
        if try_commit_site(
            map, rng, excl, tree_grid, macro_grid, anchors, layout, bx, bz, yaw, &pieces,
        ) {
            court_grid.insert(bx, bz, SITE_PLAZA_RADIUS_M);
            courts += 1;
        }
    }
    for _ in 0..10000 {
        if courts >= MEGA_COURTYARD_TARGET {
            break;
        }
        let x = rng.gen_range(1020.0..1860.0);
        let z = rng.gen_range(-780.0..480.0);
        if map.district_at(x, z) != District::Megalopolis
            || court_grid.overlaps(x, z, SITE_PLAZA_RADIUS_M, SITE_PLAZA_RADIUS_M)
        {
            continue;
        }
        let yaw = MEGA_GRID_YAW_RAD + rng.gen_range(0..4) as f32 * FRAC_PI_2;
        let pieces = civic_plaza_pieces(District::Megalopolis, false);
        if try_commit_site(
            map, rng, excl, tree_grid, macro_grid, anchors, layout, x, z, yaw, &pieces,
        ) {
            court_grid.insert(x, z, SITE_PLAZA_RADIUS_M);
            courts += 1;
        }
    }

    // 2. Coastal headland overlook gazebos on Lighthouse / Dome / Star Fort / South Peninsula bluffs.
    let mut bluff_grid = SpatialDiskGrid::new(56.0);
    let mut gazebos = 0usize;
    let bluffs: [([f32; 2], f32, f32); 4] = [
        (
            [
                LandmarkId::CoastalLighthouse.spec().x,
                LandmarkId::CoastalLighthouse.spec().z,
            ],
            38.0,
            135.0,
        ),
        (
            [
                LandmarkId::ObservationDome.spec().x,
                LandmarkId::ObservationDome.spec().z,
            ],
            40.0,
            155.0,
        ),
        (
            [
                LandmarkId::HistoricFort.spec().x,
                LandmarkId::HistoricFort.spec().z,
            ],
            38.0,
            145.0,
        ),
        ([1660.0, 210.0], 20.0, 145.0),
    ];
    for ([ax, az], r_min, r_max) in bluffs {
        let mut local_placed = 0usize;
        for _ in 0..1800 {
            if local_placed >= 2 || gazebos >= MEGA_HEADLAND_GAZEBO_TARGET {
                break;
            }
            let ang = rng.gen_range(0.0..TAU);
            let rad = rng.gen_range(r_min..r_max);
            let x = ax + ang.cos() * rad;
            let z = az + ang.sin() * rad;
            if map.district_at(x, z) != District::Megalopolis
                || bluff_grid.overlaps(x, z, SITE_GAZEBO_RADIUS_M, SITE_GAZEBO_RADIUS_M)
            {
                continue;
            }
            let pieces = gazebo_park_pieces(District::Megalopolis, false, false, false);
            let yaw = rng.gen_range(0.0..TAU);
            if try_commit_site(
                map,
                rng,
                excl,
                tree_grid,
                macro_grid,
                anchors,
                layout,
                x,
                z,
                yaw,
                &pieces,
            ) {
                bluff_grid.insert(x, z, SITE_GAZEBO_RADIUS_M);
                local_placed += 1;
                gazebos += 1;
            }
        }
    }
    for _ in 0..10000 {
        if gazebos >= MEGA_HEADLAND_GAZEBO_TARGET {
            break;
        }
        let x = rng.gen_range(980.0..1890.0);
        let z = rng.gen_range(-850.0..450.0);
        if map.district_at(x, z) != District::Megalopolis
            || bluff_grid.overlaps(x, z, SITE_GAZEBO_RADIUS_M, SITE_GAZEBO_RADIUS_M)
        {
            continue;
        }
        let pieces = gazebo_park_pieces(District::Megalopolis, false, false, false);
        let yaw = rng.gen_range(0.0..TAU);
        if try_commit_site(
            map,
            rng,
            excl,
            tree_grid,
            macro_grid,
            anchors,
            layout,
            x,
            z,
            yaw,
            &pieces,
        ) {
            bluff_grid.insert(x, z, SITE_GAZEBO_RADIUS_M);
            gazebos += 1;
        }
    }

    // 3. SE port cargo pockets aligned to the Megalopolis grid.
    let mut cargo_grid = SpatialDiskGrid::new(40.0);
    let mut cargo_placed = 0usize;
    for _ in 0..14000 {
        if cargo_placed >= MEGA_CARGO_TARGET {
            break;
        }
        let x = rng.gen_range(1220.0..1880.0);
        let z = rng.gen_range(-200.0..520.0);
        if map.district_at(x, z) != District::Megalopolis
            || cargo_grid.overlaps(x, z, SITE_DEPOT_RADIUS_M, SITE_DEPOT_RADIUS_M)
        {
            continue;
        }
        let yaw = MEGA_GRID_YAW_RAD + if rng.gen_bool(0.5) { 0.0 } else { FRAC_PI_2 };
        let count = if rng.gen_bool(0.5) { 2 } else { 3 };
        let pieces = cargo_depot_pieces(District::Megalopolis, count);
        if try_commit_site(
            map, rng, excl, tree_grid, macro_grid, anchors, layout, x, z, yaw, &pieces,
        ) {
            cargo_grid.insert(x, z, SITE_DEPOT_RADIUS_M);
            cargo_placed += 1;
        }
    }
}

/// Place structured multi-piece geographic site layouts across all 7 island biomes, updating
/// shared exclusion/spatial grids and returning seeded [`GroveAnchors`] for downstream scatter.
pub(crate) fn place_biome_layouts(
    map: &IslandMap,
    rng: &mut StdRng,
    excl: &mut ExclusionIndex,
    tree_grid: &mut SpatialDiskGrid,
    macro_grid: &mut SpatialDiskGrid,
    layout: &mut WorldDressingLayout,
) -> GroveAnchors {
    let mut anchors = GroveAnchors {
        pine_groves: Vec::with_capacity(1150),
        oak_groves: Vec::with_capacity(880),
        outcrops: Vec::with_capacity(320),
    };
    let mut dock_grid = SpatialDiskGrid::new(32.0);

    place_frontier_layouts(
        map,
        rng,
        excl,
        tree_grid,
        macro_grid,
        &mut anchors,
        &mut dock_grid,
        layout,
    );
    place_rural_layouts(
        map,
        rng,
        excl,
        tree_grid,
        macro_grid,
        &mut anchors,
        &mut dock_grid,
        layout,
    );
    place_rurban_layouts(
        map,
        rng,
        excl,
        tree_grid,
        macro_grid,
        &mut anchors,
        layout,
    );
    place_suburban_layouts(
        map,
        rng,
        excl,
        tree_grid,
        macro_grid,
        &mut anchors,
        &mut dock_grid,
        layout,
    );
    place_peri_urban_layouts(
        map,
        rng,
        excl,
        tree_grid,
        macro_grid,
        &mut anchors,
        layout,
    );
    place_urban_layouts(
        map,
        rng,
        excl,
        tree_grid,
        macro_grid,
        &mut anchors,
        &mut dock_grid,
        layout,
    );
    place_megalopolis_layouts(
        map,
        rng,
        excl,
        tree_grid,
        macro_grid,
        &mut anchors,
        layout,
    );

    anchors
}
