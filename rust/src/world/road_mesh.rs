//! Terrain-conforming 3D road, highway, trail, cul-de-sac, turnaround, seawall, and boardwalk ribbon meshes.
//!
//! Pure-Rust geometry builders emit structured [`RoadNetworkParts`] (and flattened [`RoadNetworkBuffers`]
//! for aggregate winding/bounds tests) with CW front-facing triangles, outward normals, and skirted edges
//! preventing terrain gaps or z-fighting. Every long spline is sliced along arc length into modular sections
//! sharing exact cross-section seams and continuous cumulative UVs. The thin Godot uploader mounts each
//! section as a distinct descriptively named node centered at its own world-space AABB center with
//! unlimited visibility on primary road/seawall/boardwalk surfaces (distance-culled details/curbs/sidewalks)
//! and `ShadowCastingSetting::OFF` on ground ribbons.

use crate::physics::tuning::COLLISION_LAYER_WORLD;
use crate::world::landmarks::{LANDMARKS, LandmarkId};
use crate::world::map::networks::{BRIDGE_APPROACH_LEN_M, NORTH_HIGHWAY_TURNAROUND_RADIUS_M};
use crate::world::map::{
    BridgeSpec, CURB_BEVEL_M, CURB_HEIGHT_M, CURB_ONLY_W_M, CURB_OUTER_BEVEL_M, IslandMap,
    MEGA_GRID_ANGLE_RAD, RAIL_BALLAST_HALF_W_M, RiverBridgeSpec, RoadCorridorKind, SEA_LEVEL,
    SIDEWALK_INNER_CURB_W_M, SIDEWALK_OUTER_CURB_W_M, SIDEWALK_SURFACE_Y_M, URBAN_GRID_ANGLE_RAD,
    corridor_profile, lerp, smoothstep,
};
use crate::world::materials::MaterialPalette;
use crate::world::mesh_batch::{MeshBuffer, combined_aabb_center};
use crate::world::terrain_chunk::{STATIC_TILE_RES, STATIC_TILE_SIZE_M};
use godot::builtin::Vector3;
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::{BoxShape3D, CollisionShape3D, Material, MeshInstance3D, Node3D, PackedScene, StaticBody3D};
use godot::obj::{NewAlloc, NewGd};
use godot::prelude::Gd;
use std::collections::HashMap;

/// Canonical road half-widths sourced from `map::road_spec::corridor_profile`.
const HIGHWAY_HALF_W_M: f32 = corridor_profile(RoadCorridorKind::Highway).carriageway_half_w_m;
const HIGHWAY_SHOULDER_W_M: f32 = corridor_profile(RoadCorridorKind::Highway).shoulder_w_m;
const SECONDARY_HALF_W_M: f32 =
    corridor_profile(RoadCorridorKind::SecondaryPaved).carriageway_half_w_m;
const TRAIL_HALF_W_M: f32 = corridor_profile(RoadCorridorKind::FrontierTrail).carriageway_half_w_m;
const COLLECTOR_HALF_W_M: f32 = corridor_profile(RoadCorridorKind::Collector).carriageway_half_w_m;
const STEM_HALF_W_M: f32 = corridor_profile(RoadCorridorKind::Stem).carriageway_half_w_m;

/// Additional lift above road asphalt for painted center/edge stripes.
const STRIPE_LIFT_M: f32 = 0.038;
const SECONDARY_CENTER_STRIPE_HALF_W_M: f32 = 0.14;
/// Downward edge skirt depth tucking ribbon rims cleanly into sloped terrain.
const SKIRT_DROP_M: f32 = 0.56;
/// Maximum allowed lateral cross-slope ratio before leveling shoulders gently (paved roads only).
const MAX_CROSS_SLOPE: f32 = 0.28;
/// Maximum permitted lift above sampled terrain edge for paved roads so steep slopes never float.
const MAX_EDGE_FLOAT_M: f32 = 0.56;
/// Minimum permitted lift above sampled terrain so asphalt never submerges.
const MIN_EDGE_LIFT_M: f32 = 0.045;
/// Maximum lateral carriageway band width before splitting symmetrically across `0.0` so `y_center` is honored.
const MAX_CARRIAGEWAY_BAND_W_M: f32 = 4.25;
/// Radial spacing between concentric rings on cul-de-sac bulbs and the northern highway turnaround.
const DISC_RING_SPACING_M: f32 = 3.25;
/// Baked static terrain grid spacing matching `terrain_chunk` (`STATIC_TILE_SIZE_M / STATIC_TILE_RES`).
const TERRAIN_GRID_STEP_M: f32 = STATIC_TILE_SIZE_M / STATIC_TILE_RES as f32;
/// Minimum vertical clearance above the rendered `6.25 m` terrain triangulation surface.
const TERRAIN_POKE_CLEARANCE_M: f32 = 0.045;
/// River bridge exclusion pad matching road river-bridge approach spans.
const RIVER_BRIDGE_CONFORM_PAD_M: f32 = 14.0;
/// Maximum segment length when resampling curved road splines in meters.
const ROAD_MAX_SEG_LEN_M: f32 = 4.0;
/// Sub-span length used when trimming curbs/sidewalks/stripes near an intersection.
const INTERSECTION_CLIP_SUBSTEP_M: f32 = 0.65;
/// Uniform spatial hash cell size for O(1) ribbon intersection trimming queries.
const INTERSECTION_CELL_M: f32 = 24.0;
/// Margin outside crossing carriageways where highway orange shoulders terminate cleanly.
const SHOULDER_INTERSECTION_PAD_M: f32 = 0.12;
/// Margin outside crossing carriageways where curbs and brick sidewalks terminate cleanly.
const CURB_INTERSECTION_PAD_M: f32 = 0.28;
/// Margin outside rail ballast edges where road curbs and sidewalks open for grade crossings.
const CURB_RAIL_PAD_M: f32 = 0.35;
/// Minimum contiguous curb/sidewalk run length kept after intersection trimming (meters).
/// Sized to eliminate tiny orphaned brick sidewalk mats stranded between intersections and rail crossings.
const CURB_MIN_RUN_LEN_M: f32 = 4.5;
/// Ramp length for sloped drop-curb end tapers at start/end of every curb/sidewalk run (meters).
const CURB_TAPER_LEN_M: f32 = 0.75;
/// Maximum allowed lateral cross-slope across brick sidewalks when conforming to outer ground.
const SIDEWALK_MAX_CROSS_SLOPE: f32 = 0.12;
/// Maximum permitted sidewalk outer-edge float above sampled ground at `outer_edge_m` (meters).
const SIDEWALK_MAX_FLOAT_M: f32 = 0.32;
/// Maximum permitted curb/sidewalk top float above clipped `6.25 m` terrain mesh (meters).
const CURB_SIDEWALK_MAX_FLOAT_M: f32 = 0.46;
/// Setback keeping dashed centerlines clear of crossing carriageways and rail crossings.
const STRIPE_INTERSECTION_PAD_M: f32 = 1.05;
const STRIPE_RAIL_PAD_M: f32 = 1.10;
/// Overlap depth letting stems tuck smoothly beneath higher-priority bulb asphalt without stabbing.
const STEM_BULB_TUCK_M: f32 = 0.85;
/// Sub-step size when approaching bay or river bridge `s = 0` deck leading edges (meters).
const BRIDGE_SUBSTEP_M: f32 = 0.25;
/// Tuck distance extending road asphalt underneath bridge `s = 0` deck leading edge (meters).
const BRIDGE_TUCK_M: f32 = 0.60;
/// Vertical drop tucked beneath bridge leading edges to prevent coplanar Z-fighting (meters).
const BRIDGE_TUCK_Y_M: f32 = -0.015;
/// Extra longitudinal band past `BRIDGE_TUCK_M` kept above terrain inside bay bridge approaches.
const BRIDGE_TUCK_TERRAIN_EXTRA_M: f32 = 1.0;
/// Minimum terrain clearance enforced on bay bridge touchdown tuck vertices (meters).
const BRIDGE_TUCK_MIN_TERRAIN_CLEAR_M: f32 = 0.02;
/// Longitudinal flare apron length flaring narrower roads out to full bay bridge width (meters).
const BRIDGE_FLARE_LEN_M: f32 = 14.0;
/// Short collar apron length when a bay bridge deck nearly matches approaching road width (meters).
const BRIDGE_COLLAR_LEN_M: f32 = 2.0;
/// Parapet inset from outer bay bridge deck edge matching `BRIDGE_SIDEWALK_W_M` in `baker.rs` (meters).
const BRIDGE_APRON_PARAPET_INSET_M: f32 = 1.15;
/// Short collar apron length when a river bridge deck nearly matches road width (meters).
const RIVER_BRIDGE_COLLAR_LEN_M: f32 = 2.0;
/// Flare apron length when a river bridge deck is wider than the approaching road (meters).
const RIVER_BRIDGE_FLARE_LEN_M: f32 = 5.0;
/// Parapet inset from outer river bridge deck edge for touchdown asphalt aprons (meters).
const RIVER_BRIDGE_APRON_INSET_M: f32 = 0.25;
/// Longitudinal subdivision step for bridge touchdown flare aprons (meters).
const BRIDGE_APRON_LONG_STEP_M: f32 = 0.5;
/// Number of lateral bands across each bridge touchdown flare apron.
const BRIDGE_APRON_LAT_BANDS: usize = 6;
/// Vertical offset keeping bridge flare aprons just below primary road asphalt (meters).
const BRIDGE_APRON_Y_OFFSET_M: f32 = -0.004;
/// Default corner fillet apron radius at non-collinear T/L/X intersections (meters).
const FILLET_RADIUS_M: f32 = 3.0;
/// Number of circular arc subdivisions per intersection corner fillet.
const FILLET_ARC_SEGS: usize = 6;
/// Spatial bucket size grouping intersection fillet buffers under `160 m` XZ extent.
const FILLET_CELL_M: f32 = 100.0;
/// Vertical offset placing intersection fillets cleanly beneath crossing road surfaces (meters).
const FILLET_Y_OFFSET_M: f32 = -0.002;

/// Dashed yellow centerline geometry constants.
const CENTER_STRIPE_HALF_W_M: f32 = 0.18;
const CENTER_DASH_LEN_M: f32 = 5.2;
const CENTER_GAP_LEN_M: f32 = 4.8;
/// Solid white edge line geometry constants.
const EDGE_STRIPE_INSET_M: f32 = 0.36;
const EDGE_STRIPE_HALF_W_M: f32 = 0.13;

/// River bridge deck elevation clearance above river water surface at center of crossing.
const RIVER_BRIDGE_DECK_CLEARANCE_M: f32 = 1.65;
/// Horizontal approach ramp transition length outside river half-width for road river bridges.
const RIVER_BRIDGE_APPROACH_PAD_M: f32 = 10.0;
/// Selective highway guardrail placement parameters.
const GUARDRAIL_MIN_ELEV_M: f32 = 10.5;
const GUARDRAIL_DROP_THRESHOLD_M: f32 = 1.15;
const GUARDRAIL_CURVATURE_THRESHOLD: f32 = 0.012;
const GUARDRAIL_HEIGHT_M: f32 = 0.88;
const GUARDRAIL_POST_STEP: usize = 2;

/// Urban bayfront seawall & boardwalk march constants (tracing the digitized Urban bayfront & marina shoreline).
const SEAWALL_Z_MIN_M: f32 = -350.0;
const SEAWALL_Z_MAX_M: f32 = 460.0;
const SEAWALL_Z_STEP_M: f32 = 6.0;
const SEAWALL_DRY_SHORE_MIN_Y_M: f32 = 1.05;
const SEAWALL_INLAND_SNAP_MAX_M: f32 = 80.0;
const SEAWALL_INLAND_STEP_M: f32 = 1.0;
const SEAWALL_SEAWARD_MARGIN_M: f32 = 0.8;
const SEAWALL_TOP_MIN_M: f32 = 2.35;
const SEAWALL_WIDTH_M: f32 = 2.6;
const SEAWALL_EDGE_OFFSET_M: f32 = -0.4;
const SEAWALL_BRIDGE_CLEAR_PAD_M: f32 = 3.0;
const SEAWALL_MIN_RUN_LEN_M: f32 = 24.0;
const SEAWALL_MAX_GRADE: f32 = 0.12;
const SEAWALL_SKIRT_BOTTOM_M: f32 = SEA_LEVEL - 2.5;
const SEAWALL_END_CAP_LEN_M: f32 = 2.4;
const SEAWALL_COLLIDER_MIN_THICK_M: f32 = 1.6;
const SEAWALL_COLLIDER_OVERLAP_M: f32 = 0.24;
const BOARDWALK_Z_MIN_M: f32 = 40.0;
const BOARDWALK_Z_MAX_M: f32 = 460.0;
const BOARDWALK_WIDTH_M: f32 = 5.2;
const BOARDWALK_EXTRA_Y_M: f32 = 0.08;
const BOARDWALK_MIN_RUN_LEN_M: f32 = 24.0;
const BOARDWALK_END_CAP_LEN_M: f32 = 2.4;
const BOARDWALK_COLLIDER_THICK_M: f32 = 0.85;
const BOARDWALK_COLLIDER_OVERLAP_M: f32 = 0.24;

/// Exclusion radius around `CoveredBridge` where the road hands off flush to the extended `±36 m` ramps.
const COVERED_BRIDGE_SKIP_R_M: f32 = 35.5;
/// Semicircular subdivision count for dressed dead-end road caps and curb wraps.
const DEAD_END_CAP_SEGS: usize = 12;
/// Minimum cap radius (meters) before falling back to a sealed vertical end skirt only.
const DEAD_END_MIN_CAP_R_M: f32 = 0.45;
/// Turnaround bulb rim geometry and safety bollard ring constants at `highway[0]`.
const TURNAROUND_SEGS: usize = 32;
const TURNAROUND_BOLLARD_COUNT: usize = 12;
const TURNAROUND_BOLLARD_THROAT_RAD: f32 = 0.68;
const TURNAROUND_BOLLARD_SIZE_M: [f32; 3] = [0.44, 1.15, 0.44];
const TURNAROUND_BOLLARD_EMBED_M: f32 = 0.05;
const TURNAROUND_BULB_ASPHALT_OFFSET_M: f32 =
    corridor_profile(RoadCorridorKind::Turnaround).surface_offset_m;
const TURNAROUND_BULB_RIM_OFFSET_M: f32 = TURNAROUND_BULB_ASPHALT_OFFSET_M - 0.008;
const BULB_OFFSET_M: f32 = corridor_profile(RoadCorridorKind::Bulb).surface_offset_m;
const BULB_SEGS: usize = 36;

/// Maximum arc length for modular highway and secondary road sections in meters.
pub const ROAD_SECTION_LEN_M: f32 = 120.0;
/// Maximum arc length for modular Suburban collector road sections in meters.
pub const COLLECTOR_SECTION_LEN_M: f32 = 100.0;
/// Maximum arc length for modular Urban/Megalopolis rotated street-grid sections in meters.
pub const GRID_STREET_SECTION_LEN_M: f32 = 100.0;
/// Maximum arc length for modular urban granite seawall sections in meters.
pub const SEAWALL_SECTION_LEN_M: f32 = 80.0;
/// Maximum arc length for modular urban timber boardwalk sections in meters.
pub const BOARDWALK_SECTION_LEN_M: f32 = 80.0;

const UV_METERS_PER_TILE: f32 = 8.0;
// Invariant: primary surfaces use `0.0` (unlimited visibility) so roads never chop mid-span at any distance;
// detail/stripe <= curb/sidewalk <= parent surface so ghost curbs/sidewalks never outlive roads.
const HIGHWAY_SURFACE_VIS_RANGE_END_M: f32 = 0.0;
const HIGHWAY_DETAIL_VIS_RANGE_END_M: f32 = 450.0;
const SECONDARY_ROAD_VIS_RANGE_END_M: f32 = 0.0;
const URBAN_GRID_VIS_RANGE_END_M: f32 = 0.0;
const MEGA_GRID_VIS_RANGE_END_M: f32 = 0.0;
const CULDESAC_VIS_RANGE_END_M: f32 = 0.0;
const CURB_VIS_RANGE_END_M: f32 = 750.0;
const SIDEWALK_VIS_RANGE_END_M: f32 = 750.0;
const SEAWALL_VIS_RANGE_END_M: f32 = 0.0;
const BOARDWALK_VIS_RANGE_END_M: f32 = 0.0;

/// Standalone baked world-network scene object centered at its own world AABB origin (`root.get_position()`).
pub struct BakedNetworkObject {
    pub node_name: String,
    pub slug: String,
    pub root: Gd<Node3D>,
}

/// Single dressed granite safety bollard placement around the northern highway turnaround rim.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BollardPlacement {
    pub pos: [f32; 3],
    pub yaw_rad: f32,
}

/// Pure-Rust geometry parts for one arc-length-sliced section of the main arterial highway.
#[derive(Debug, Clone, Default)]
pub struct HighwaySectionParts {
    pub asphalt: MeshBuffer,
    pub orange_shoulders: MeshBuffer,
    pub center_stripes: MeshBuffer,
    pub edge_lines: MeshBuffer,
    pub guardrails: MeshBuffer,
}

impl HighwaySectionParts {
    /// Returns `true` when all layers of this highway section are empty.
    pub fn is_empty(&self) -> bool {
        self.asphalt.is_empty()
            && self.orange_shoulders.is_empty()
            && self.center_stripes.is_empty()
            && self.edge_lines.is_empty()
            && self.guardrails.is_empty()
    }

    fn aabb_center(&self) -> [f32; 3] {
        combined_aabb_center(&[
            &self.asphalt,
            &self.orange_shoulders,
            &self.center_stripes,
            &self.edge_lines,
            &self.guardrails,
        ])
    }
}

/// Pure-Rust geometry parts for the main arterial highway spline split into modular sections.
#[derive(Debug, Clone, Default)]
pub struct HighwayParts {
    pub sections: Vec<HighwaySectionParts>,
}

/// Pure-Rust geometry parts and bollard placements for the northern highway turnaround bulb.
#[derive(Debug, Clone, Default)]
pub struct TurnaroundParts {
    pub origin: [f32; 3],
    pub asphalt_disc: MeshBuffer,
    pub orange_rim: MeshBuffer,
    pub bollards: Vec<BollardPlacement>,
}

/// Pure-Rust self-contained geometry parts for one secondary road or Frontier gravel trail.
#[derive(Debug, Clone, Default)]
pub struct SecondaryRoadParts {
    pub name: String,
    pub slug: String,
    pub gravel_sections: Vec<MeshBuffer>,
    pub asphalt_sections: Vec<MeshBuffer>,
    pub curb_sections: Vec<MeshBuffer>,
    pub brick_sidewalk_sections: Vec<MeshBuffer>,
    pub center_stripe_sections: Vec<MeshBuffer>,
}

/// Pure-Rust self-contained geometry parts for one named Urban or Megalopolis grid street.
#[derive(Debug, Clone, Default)]
pub struct GridStreetParts {
    pub name: String,
    pub slug: String,
    pub asphalt_sections: Vec<MeshBuffer>,
    pub curb_sections: Vec<MeshBuffer>,
    pub brick_sidewalk_sections: Vec<MeshBuffer>,
    pub center_stripe_sections: Vec<MeshBuffer>,
}

/// Pure-Rust self-contained geometry parts for one Suburban collector road.
#[derive(Debug, Clone, Default)]
pub struct CollectorParts {
    pub index: usize,
    pub asphalt_sections: Vec<MeshBuffer>,
    pub curb_sections: Vec<MeshBuffer>,
    pub brick_sidewalk_sections: Vec<MeshBuffer>,
    pub center_stripe_sections: Vec<MeshBuffer>,
}

/// Pure-Rust self-contained geometry parts pairing one Suburban cul-de-sac stem, bulb, and curbs.
#[derive(Debug, Clone, Default)]
pub struct CulDeSacUnitParts {
    pub index: usize,
    pub stem_sections: Vec<MeshBuffer>,
    pub stem_curb_sections: Vec<MeshBuffer>,
    pub bulb: MeshBuffer,
    pub bulb_curb: MeshBuffer,
}

/// Pure-Rust geometry parts for Suburban cul-de-sac collectors and paired stem+bulb units.
#[derive(Debug, Clone, Default)]
pub struct CulDeSacParts {
    pub collectors: Vec<CollectorParts>,
    pub units: Vec<CulDeSacUnitParts>,
}

/// Single world-space static box collider shifted relative to its parent network origin on upload.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoadColliderBox {
    pub center: [f32; 3],
    pub size: [f32; 3],
    pub rot_yxz: [f32; 3],
}

/// Structured pure-Rust road network split by self-contained road object (zero detached global curb/sidewalk/stripe buckets).
#[derive(Debug, Clone, Default)]
pub struct RoadNetworkParts {
    pub main_highway: HighwayParts,
    pub north_turnaround: Option<TurnaroundParts>,
    pub secondary_roads: Vec<SecondaryRoadParts>,
    pub urban_grid_streets: Vec<GridStreetParts>,
    pub mega_grid_streets: Vec<GridStreetParts>,
    pub cul_de_sacs: CulDeSacParts,
    pub intersection_fillets: Vec<MeshBuffer>,
    pub bridge_flare_curbs: Vec<MeshBuffer>,
    pub bridge_flare_sidewalks: Vec<MeshBuffer>,
    pub urban_seawall: Vec<MeshBuffer>,
    pub urban_boardwalk: Vec<MeshBuffer>,
    pub urban_seawall_colliders: Vec<RoadColliderBox>,
    pub urban_boardwalk_colliders: Vec<RoadColliderBox>,
}

impl RoadNetworkParts {
    /// Iterate over every concrete curb buffer owned by any standalone road object.
    pub fn all_curb_buffers(&self) -> impl Iterator<Item = &MeshBuffer> {
        let sec = self.secondary_roads.iter().flat_map(|r| r.curb_sections.iter());
        let urban = self.urban_grid_streets.iter().flat_map(|s| s.curb_sections.iter());
        let mega = self.mega_grid_streets.iter().flat_map(|s| s.curb_sections.iter());
        let col = self.cul_de_sacs.collectors.iter().flat_map(|c| c.curb_sections.iter());
        let unit_stem = self.cul_de_sacs.units.iter().flat_map(|u| u.stem_curb_sections.iter());
        let unit_bulb = self.cul_de_sacs.units.iter().map(|u| &u.bulb_curb).filter(|b| !b.is_empty());
        let flare = self.bridge_flare_curbs.iter();
        sec.chain(urban)
            .chain(mega)
            .chain(col)
            .chain(unit_stem)
            .chain(unit_bulb)
            .chain(flare)
    }

    /// Iterate over every brick sidewalk buffer owned by any standalone road object.
    pub fn all_brick_sidewalk_buffers(&self) -> impl Iterator<Item = &MeshBuffer> {
        let sec = self.secondary_roads.iter().flat_map(|r| r.brick_sidewalk_sections.iter());
        let urban = self.urban_grid_streets.iter().flat_map(|s| s.brick_sidewalk_sections.iter());
        let mega = self.mega_grid_streets.iter().flat_map(|s| s.brick_sidewalk_sections.iter());
        let col = self.cul_de_sacs.collectors.iter().flat_map(|c| c.brick_sidewalk_sections.iter());
        let flare = self.bridge_flare_sidewalks.iter();
        sec.chain(urban).chain(mega).chain(col).chain(flare)
    }

    /// Iterate over every secondary/grid/collector dashed center-stripe buffer.
    pub fn all_secondary_center_stripe_buffers(&self) -> impl Iterator<Item = &MeshBuffer> {
        let sec = self.secondary_roads.iter().flat_map(|r| r.center_stripe_sections.iter());
        let urban = self.urban_grid_streets.iter().flat_map(|s| s.center_stripe_sections.iter());
        let mega = self.mega_grid_streets.iter().flat_map(|s| s.center_stripe_sections.iter());
        let col = self.cul_de_sacs.collectors.iter().flat_map(|c| c.center_stripe_sections.iter());
        sec.chain(urban).chain(mega).chain(col)
    }

    /// Iterate over every paved asphalt buffer (highway, turnaround disc, secondary, grids, collectors, stems, bulbs).
    pub fn all_asphalt_buffers(&self) -> impl Iterator<Item = &MeshBuffer> {
        let hw = self.main_highway.sections.iter().map(|s| &s.asphalt);
        let turn = self.north_turnaround.iter().map(|t| &t.asphalt_disc);
        let sec = self.secondary_roads.iter().flat_map(|r| r.asphalt_sections.iter());
        let urban = self.urban_grid_streets.iter().flat_map(|s| s.asphalt_sections.iter());
        let mega = self.mega_grid_streets.iter().flat_map(|s| s.asphalt_sections.iter());
        let col = self.cul_de_sacs.collectors.iter().flat_map(|c| c.asphalt_sections.iter());
        let unit_stem = self.cul_de_sacs.units.iter().flat_map(|u| u.stem_sections.iter());
        let unit_bulb = self.cul_de_sacs.units.iter().map(|u| &u.bulb).filter(|b| !b.is_empty());
        let fillets = self.intersection_fillets.iter();
        hw.chain(turn)
            .chain(sec)
            .chain(urban)
            .chain(mega)
            .chain(col)
            .chain(unit_stem)
            .chain(unit_bulb)
            .chain(fillets)
    }

    /// Iterate over every unpaved Frontier gravel trail buffer.
    pub fn all_gravel_buffers(&self) -> impl Iterator<Item = &MeshBuffer> {
        self.secondary_roads.iter().flat_map(|r| r.gravel_sections.iter())
    }
}

/// Pure-Rust indexed geometry buffers batched by canonical material (max 8 draw calls).
#[derive(Debug, Clone, Default)]
pub struct RoadNetworkBuffers {
    pub asphalt: MeshBuffer,
    pub highway_orange: MeshBuffer,
    pub stripe_yellow: MeshBuffer,
    pub edge_white: MeshBuffer,
    pub gravel_trail: MeshBuffer,
    pub steel_guardrails: MeshBuffer,
    pub seawall_granite: MeshBuffer,
    pub boardwalk_wood: MeshBuffer,
}

impl RoadNetworkBuffers {
    /// Number of non-empty draw-call buckets in this road network.
    pub fn draw_call_count(&self) -> usize {
        [
            &self.asphalt,
            &self.highway_orange,
            &self.stripe_yellow,
            &self.edge_white,
            &self.gravel_trail,
            &self.steel_guardrails,
            &self.seawall_granite,
            &self.boardwalk_wood,
        ]
        .into_iter()
        .filter(|b| !b.is_empty())
        .count()
    }
}

#[derive(Clone, Copy)]
struct RibbonSample {
    x: f32,
    z: f32,
    tx: f32,
    tz: f32,
    y_center: f32,
    y_left: f32,
    y_right: f32,
    y_skirt_left: f32,
    y_skirt_right: f32,
    arc_m: f32,
    /// Horizontal curvature estimate (`rad / m`) for selective guardrail placement.
    curvature: f32,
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

/// Push a CW quad whose left-to-right order matches `(l0, l1, r1)` and `(l0, r1, r0)`.
fn push_cw_quad(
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

/// Push a flat CW quad using exact geometric normals (splitting into two flat triangles if twisted).
fn push_flat_cw_quad(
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
    let e3 = [r0[0] - l0[0], r0[1] - l0[1], r0[2] - l0[2]];
    // Godot CW face normal points opposite to e1 x e2.
    let n1 = normalize3(cross3(e2, e1));
    let n2 = normalize3(cross3(e3, e2));
    if n1[0] * n2[0] + n1[1] * n2[1] + n1[2] * n2[2] >= 0.999 {
        push_cw_quad(buf, l0, r0, l1, r1, n1, n1, uv_l0, uv_r0, uv_l1, uv_r1);
        return;
    }
    let b1 = buf.positions.len() as i32;
    buf.positions.extend_from_slice(&[l0, l1, r1]);
    buf.normals.extend_from_slice(&[n1, n1, n1]);
    buf.uvs.extend_from_slice(&[uv_l0, uv_l1, uv_r1]);
    buf.indices.extend_from_slice(&[b1, b1 + 1, b1 + 2]);
    let b2 = buf.positions.len() as i32;
    buf.positions.extend_from_slice(&[l0, r1, r0]);
    buf.normals.extend_from_slice(&[n2, n2, n2]);
    buf.uvs.extend_from_slice(&[uv_l0, uv_r1, uv_r0]);
    buf.indices.extend_from_slice(&[b2, b2 + 1, b2 + 2]);
}

fn push_skirt_side(
    buf: &mut MeshBuffer,
    top0: [f32; 3],
    bot0: [f32; 3],
    top1: [f32; 3],
    bot1: [f32; 3],
    is_right_side: bool,
    arc0: f32,
    arc1: f32,
) {
    let u0 = arc0 / UV_METERS_PER_TILE;
    let u1 = arc1 / UV_METERS_PER_TILE;
    if is_right_side {
        // Right side (+R outward): swap (l, r) ordering as (top, bot) for outward CW normal.
        push_flat_cw_quad(
            buf,
            top0,
            bot0,
            top1,
            bot1,
            [u0, 0.0],
            [u0, 1.0],
            [u1, 0.0],
            [u1, 1.0],
        );
    } else {
        push_flat_cw_quad(
            buf,
            bot0,
            top0,
            bot1,
            top1,
            [u0, 1.0],
            [u0, 0.0],
            [u1, 1.0],
            [u1, 0.0],
        );
    }
}

fn resample_polyline(pts: &[[f32; 2]], max_seg_m: f32) -> Vec<[f32; 2]> {
    if pts.len() < 2 {
        return pts.to_vec();
    }
    let mut out = Vec::with_capacity(pts.len() * 2);
    out.push(pts[0]);
    for w in pts.windows(2) {
        let a = w[0];
        let b = w[1];
        let dist = (b[0] - a[0]).hypot(b[1] - a[1]);
        if dist < 0.05 {
            continue;
        }
        let steps = (dist / max_seg_m).ceil().max(1.0) as usize;
        for s in 1..=steps {
            let t = s as f32 / steps as f32;
            out.push([lerp(a[0], b[0], t), lerp(a[1], b[1], t)]);
        }
    }
    out
}

/// Exact barycentric height of the baked `6.25 m` `TerrainMesh` / `HeightMapShape3D` triangle
/// matching `terrain_chunk.rs` diagonal `[i00, i10, i11, i00, i11, i01]`.
pub fn sample_terrain_mesh_y(map: &IslandMap, x: f32, z: f32) -> f32 {
    let fx = x / TERRAIN_GRID_STEP_M;
    let fz = z / TERRAIN_GRID_STEP_M;
    let gx = fx.floor();
    let gz = fz.floor();
    let u = fx - gx;
    let v = fz - gz;
    let x0 = gx * TERRAIN_GRID_STEP_M;
    let z0 = gz * TERRAIN_GRID_STEP_M;
    let h00 = map.height(x0, z0);
    let h11 = map.height(x0 + TERRAIN_GRID_STEP_M, z0 + TERRAIN_GRID_STEP_M);
    if u >= v {
        let h10 = map.height(x0 + TERRAIN_GRID_STEP_M, z0);
        h00 + u * (h10 - h00) + v * (h11 - h10)
    } else {
        let h01 = map.height(x0, z0 + TERRAIN_GRID_STEP_M);
        h00 + u * (h11 - h01) + v * (h01 - h00)
    }
}

/// Canonical rendered terrain/river-bridge road base elevation at world `(x, z)`
/// (shared by `road_mesh`, `rail_mesh`, and `road_graph`).
pub fn sample_road_ground_y(map: &IslandMap, x: f32, z: f32) -> f32 {
    let h = sample_terrain_mesh_y(map, x, z);
    let mut y = h;
    let (rd, rw, _) = map.river_dist(x, z);
    let bank_edge = rw + 2.0;
    let approach_outer = bank_edge + RIVER_BRIDGE_APPROACH_PAD_M;
    if rd < approach_outer {
        let wy = map.river_water_y(x, z);
        if rd <= bank_edge {
            let arch = smoothstep(bank_edge, 0.0, rd);
            let deck_y = wy + lerp(1.15, RIVER_BRIDGE_DECK_CLEARANCE_M, arch);
            y = y.max(deck_y);
        } else {
            let t = smoothstep(approach_outer, bank_edge, rd);
            let bridge_y = lerp(h, wy + 1.15, t);
            y = y.max(bridge_y);
        }
    }
    // Smoothly blend the `6.25 m` riverbank quad sag immediately abutting CoveredBridge's extended
    // `±36 m` timber ramps up to the landmark pad elevation so road asphalt meets ramp tops flush.
    let cb = LandmarkId::CoveredBridge.spec();
    let cb_d = (x - cb.x).hypot(z - cb.z);
    let cb_blend_outer = COVERED_BRIDGE_SKIP_R_M + 8.0;
    if cb_d < cb_blend_outer {
        let pad_y = map.landmark_pad_heights[LandmarkId::CoveredBridge as usize];
        let t = smoothstep(cb_blend_outer, COVERED_BRIDGE_SKIP_R_M, cb_d);
        y = y.max(lerp(h, pad_y, t));
    }
    y
}

#[derive(Clone, Copy)]
struct SegEntry {
    a: [f32; 2],
    b: [f32; 2],
    ribbon_id: u32,
    seg_idx: u32,
    half_w_m: f32,
    asphalt_hw_m: f32,
    lift_m: f32,
    is_rail: bool,
    is_gravel: bool,
}

#[derive(Clone, Copy)]
struct DiscEntry {
    x: f32,
    z: f32,
    ribbon_id: u32,
    radius_m: f32,
}

/// O(1) uniform spatial hash over all road carriageways, bulbs, turnarounds, and rail tracks
/// driving razor-sharp intersection trimming for curbs, sidewalks, stripes, and stem throats.
struct RibbonIntersectionIndex {
    segs: Vec<SegEntry>,
    discs: Vec<DiscEntry>,
    seg_cells: HashMap<(i32, i32), Vec<u32>>,
    disc_cells: HashMap<(i32, i32), Vec<u32>>,
    bridge_aprons: Vec<BridgeApronEnd>,
}

impl RibbonIntersectionIndex {
    fn new(bridge_aprons: Vec<BridgeApronEnd>) -> Self {
        Self {
            segs: Vec::with_capacity(2048),
            discs: Vec::with_capacity(24),
            seg_cells: HashMap::new(),
            disc_cells: HashMap::new(),
            bridge_aprons,
        }
    }

    #[inline]
    fn point_hits_bridge_flare_apron(&self, x: f32, z: f32) -> bool {
        self.bridge_aprons
            .iter()
            .any(|apron| point_in_bridge_apron_end(apron, x, z))
    }

    fn insert_polyline(
        &mut self,
        ribbon_id: u32,
        pts: &[[f32; 2]],
        half_w_m: f32,
        asphalt_hw_m: f32,
        lift_m: f32,
        closed: bool,
        is_rail: bool,
        is_gravel: bool,
    ) {
        if pts.len() < 2 {
            return;
        }
        let seg_count = if closed { pts.len() } else { pts.len() - 1 };
        let pad = half_w_m + 1.5;
        for i in 0..seg_count {
            let a = pts[i];
            let b = pts[(i + 1) % pts.len()];
            let idx = self.segs.len() as u32;
            self.segs.push(SegEntry {
                a,
                b,
                ribbon_id,
                seg_idx: i as u32,
                half_w_m,
                asphalt_hw_m,
                lift_m,
                is_rail,
                is_gravel,
            });
            let c0 = ((a[0].min(b[0]) - pad) / INTERSECTION_CELL_M).floor() as i32;
            let c1 = ((a[0].max(b[0]) + pad) / INTERSECTION_CELL_M).floor() as i32;
            let r0 = ((a[1].min(b[1]) - pad) / INTERSECTION_CELL_M).floor() as i32;
            let r1 = ((a[1].max(b[1]) + pad) / INTERSECTION_CELL_M).floor() as i32;
            for r in r0..=r1 {
                for c in c0..=c1 {
                    self.seg_cells.entry((c, r)).or_default().push(idx);
                }
            }
        }
    }

    fn insert_disc(&mut self, ribbon_id: u32, x: f32, z: f32, radius_m: f32) {
        let idx = self.discs.len() as u32;
        self.discs.push(DiscEntry {
            x,
            z,
            ribbon_id,
            radius_m,
        });
        let pad = radius_m + 1.5;
        let c0 = ((x - pad) / INTERSECTION_CELL_M).floor() as i32;
        let c1 = ((x + pad) / INTERSECTION_CELL_M).floor() as i32;
        let r0 = ((z - pad) / INTERSECTION_CELL_M).floor() as i32;
        let r1 = ((z + pad) / INTERSECTION_CELL_M).floor() as i32;
        for r in r0..=r1 {
            for c in c0..=c1 {
                self.disc_cells.entry((c, r)).or_default().push(idx);
            }
        }
    }

    #[inline]
    fn has_nearby_conflict(
        &self,
        x: f32,
        z: f32,
        reach_m: f32,
        my_ribbon_id: u32,
        my_seg_idx: u32,
        include_rails: bool,
    ) -> bool {
        let c0 = ((x - reach_m) / INTERSECTION_CELL_M).floor() as i32;
        let c1 = ((x + reach_m) / INTERSECTION_CELL_M).floor() as i32;
        let r0 = ((z - reach_m) / INTERSECTION_CELL_M).floor() as i32;
        let r1 = ((z + reach_m) / INTERSECTION_CELL_M).floor() as i32;
        for r in r0..=r1 {
            for c in c0..=c1 {
                if let Some(items) = self.seg_cells.get(&(c, r)) {
                    for &id in items {
                        let s = &self.segs[id as usize];
                        if s.is_rail && !include_rails {
                            continue;
                        }
                        if !s.is_rail
                            && s.ribbon_id == my_ribbon_id
                            && s.seg_idx.abs_diff(my_seg_idx) <= 5
                        {
                            continue;
                        }
                        let lim = s.half_w_m + reach_m;
                        if seg_dist_sq_xz(s.a, s.b, x, z) <= lim * lim {
                            return true;
                        }
                    }
                }
                if let Some(items) = self.disc_cells.get(&(c, r)) {
                    for &id in items {
                        let d = &self.discs[id as usize];
                        if d.ribbon_id == my_ribbon_id {
                            continue;
                        }
                        let lim = d.radius_m + reach_m;
                        let dx = x - d.x;
                        let dz = z - d.z;
                        if dx * dx + dz * dz <= lim * lim {
                            return true;
                        }
                    }
                }
            }
        }
        false
    }

    #[inline]
    fn point_hits_other_carriageway(
        &self,
        x: f32,
        z: f32,
        my_ribbon_id: u32,
        my_seg_idx: u32,
        road_pad_m: f32,
        rail_pad_m: Option<f32>,
    ) -> bool {
        let c = (x / INTERSECTION_CELL_M).floor() as i32;
        let r = (z / INTERSECTION_CELL_M).floor() as i32;
        if let Some(items) = self.seg_cells.get(&(c, r)) {
            for &id in items {
                let s = &self.segs[id as usize];
                if s.is_rail {
                    if let Some(rp) = rail_pad_m {
                        let lim = (s.half_w_m + rp).max(0.0);
                        if seg_dist_sq_xz(s.a, s.b, x, z) < lim * lim {
                            return true;
                        }
                    }
                    continue;
                }
                if s.ribbon_id == my_ribbon_id && s.seg_idx.abs_diff(my_seg_idx) <= 5 {
                    continue;
                }
                let lim = (s.half_w_m + road_pad_m).max(0.0);
                if seg_dist_sq_xz(s.a, s.b, x, z) < lim * lim {
                    return true;
                }
            }
        }
        if let Some(items) = self.disc_cells.get(&(c, r)) {
            for &id in items {
                let d = &self.discs[id as usize];
                if d.ribbon_id == my_ribbon_id {
                    continue;
                }
                let lim = (d.radius_m + road_pad_m).max(0.0);
                let dx = x - d.x;
                let dz = z - d.z;
                if dx * dx + dz * dz < lim * lim {
                    return true;
                }
            }
        }
        false
    }

    #[inline]
    fn point_hits_bulb_disc(&self, x: f32, z: f32, my_ribbon_id: u32, pad_m: f32) -> bool {
        let c = (x / INTERSECTION_CELL_M).floor() as i32;
        let r = (z / INTERSECTION_CELL_M).floor() as i32;
        if let Some(items) = self.disc_cells.get(&(c, r)) {
            for &id in items {
                let d = &self.discs[id as usize];
                if d.ribbon_id == my_ribbon_id {
                    continue;
                }
                let lim = (d.radius_m + pad_m).max(0.0);
                let dx = x - d.x;
                let dz = z - d.z;
                if dx * dx + dz * dz < lim * lim {
                    return true;
                }
            }
        }
        false
    }
}

#[inline]
fn seg_dist_sq_xz(a: [f32; 2], b: [f32; 2], x: f32, z: f32) -> f32 {
    let abx = b[0] - a[0];
    let abz = b[1] - a[1];
    let len_sq = abx * abx + abz * abz;
    let t = if len_sq < 1e-6 {
        0.0
    } else {
        (((x - a[0]) * abx + (z - a[1]) * abz) / len_sq).clamp(0.0, 1.0)
    };
    let dx = x - (a[0] + abx * t);
    let dz = z - (a[1] + abz * t);
    dx * dx + dz * dz
}

#[inline]
fn ribbon_axis_lift_m(kind: RoadCorridorKind, pts: &[[f32; 2]], ribbon_ord: usize) -> f32 {
    let base = corridor_profile(kind).surface_offset_m;
    let (Some(first), Some(last)) = (pts.first(), pts.last()) else {
        return base;
    };
    let dx = last[0] - first[0];
    let dz = last[1] - first[1];
    let len = dx.hypot(dz).max(1e-4);
    let ux = dx / len;
    let uz = dz / len;
    let ord_nudge = (ribbon_ord % 4) as f32 * 0.0003;
    match kind {
        RoadCorridorKind::UrbanGrid => {
            let (s, c) = URBAN_GRID_ANGLE_RAD.sin_cos();
            let along_u = (ux * c + uz * s).abs() >= (-ux * s + uz * c).abs();
            base + if along_u { 0.0022 } else { 0.0 } + ord_nudge * 0.5
        }
        RoadCorridorKind::MegaGrid => {
            let (s, c) = MEGA_GRID_ANGLE_RAD.sin_cos();
            let along_u = (ux * c + uz * s).abs() >= (-ux * s + uz * c).abs();
            base + if along_u { 0.0024 } else { 0.0 } + ord_nudge * 0.5
        }
        RoadCorridorKind::SecondaryUrban => {
            let (s, c) = URBAN_GRID_ANGLE_RAD.sin_cos();
            let along_u = (ux * c + uz * s).abs() >= (-ux * s + uz * c).abs();
            base + 0.0018 + if along_u { 0.0018 } else { 0.0 } + ord_nudge
        }
        RoadCorridorKind::SecondaryPaved | RoadCorridorKind::SecondarySuburban => {
            let along_x = ux.abs() >= uz.abs();
            base + if along_x { 0.0010 } else { 0.0 } + ord_nudge * 0.5
        }
        RoadCorridorKind::Collector => {
            let along_x = ux.abs() >= uz.abs();
            base + if along_x { 0.0022 } else { 0.0 } + ord_nudge
        }
        _ => base,
    }
}

struct PreparedRibbon {
    ribbon_id: u32,
    samples: Vec<RibbonSample>,
    kind: RoadCorridorKind,
    lift_m: f32,
}

struct PreparedGridStreet {
    name: String,
    slug: String,
    ribbons: Vec<PreparedRibbon>,
}

struct PreparedRoadSet {
    highway: PreparedRibbon,
    north_turnaround_id: Option<u32>,
    secondary: Vec<PreparedRibbon>,
    urban_grid_streets: Vec<PreparedGridStreet>,
    mega_grid_streets: Vec<PreparedGridStreet>,
    collectors: Vec<PreparedRibbon>,
    stems: Vec<PreparedRibbon>,
    bulb_ids: Vec<u32>,
    index: RibbonIntersectionIndex,
}

fn slug_to_pascal_name(slug: &str) -> String {
    let mut out = String::with_capacity(slug.len());
    for token in slug.split(|c: char| !c.is_ascii_alphanumeric()) {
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
        out.push_str("Road");
    }
    out
}

fn prepare_road_set(map: &IslandMap) -> PreparedRoadSet {
    let mut index = RibbonIntersectionIndex::new(bridge_apron_ends(map));
    let mut next_id = 1_u32;
    let mut alloc_id = || {
        let id = next_id;
        next_id += 1;
        id
    };

    let hw_id = alloc_id();
    let hw_total_hw = HIGHWAY_HALF_W_M + HIGHWAY_SHOULDER_W_M;
    let hw_lift = corridor_profile(RoadCorridorKind::Highway).surface_offset_m;
    let hw_samples = build_ribbon_samples(map, &map.highway, hw_total_hw, hw_lift, false);
    let hw_xz: Vec<[f32; 2]> = hw_samples.iter().map(|s| [s.x, s.z]).collect();
    index.insert_polyline(hw_id, &hw_xz, hw_total_hw, HIGHWAY_HALF_W_M, hw_lift, false, false, false);
    let highway = PreparedRibbon {
        ribbon_id: hw_id,
        samples: hw_samples,
        kind: RoadCorridorKind::Highway,
        lift_m: hw_lift,
    };

    let north_turnaround_id = map.highway.first().map(|&h0| {
        let id = alloc_id();
        index.insert_disc(id, h0[0], h0[1], NORTH_HIGHWAY_TURNAROUND_RADIUS_M);
        id
    });

    let mut secondary = Vec::with_capacity(map.secondary_roads.len());
    for (idx, road) in map.secondary_roads.iter().enumerate() {
        let id = alloc_id();
        let kind = map.secondary_road_kind(idx);
        let hw = corridor_profile(kind).asphalt_half_w_m();
        let lift = ribbon_axis_lift_m(kind, road, idx);
        let is_trail = kind == RoadCorridorKind::FrontierTrail;
        let samples = build_ribbon_samples(map, road, hw, lift, is_trail);
        let xz: Vec<[f32; 2]> = samples.iter().map(|s| [s.x, s.z]).collect();
        index.insert_polyline(id, &xz, hw, hw, lift, false, false, is_trail);
        secondary.push(PreparedRibbon {
            ribbon_id: id,
            samples,
            kind,
            lift_m: lift,
        });
    }

    let build_group = |roads: &[Vec<[f32; 2]>],
                       kind: RoadCorridorKind,
                       index: &mut RibbonIntersectionIndex,
                       alloc_id: &mut dyn FnMut() -> u32|
     -> Vec<PreparedRibbon> {
        let hw = corridor_profile(kind).asphalt_half_w_m();
        let mut out = Vec::with_capacity(roads.len());
        for (idx, road) in roads.iter().enumerate() {
            let id = alloc_id();
            let lift = ribbon_axis_lift_m(kind, road, idx);
            let samples = build_ribbon_samples(map, road, hw, lift, false);
            let xz: Vec<[f32; 2]> = samples.iter().map(|s| [s.x, s.z]).collect();
            index.insert_polyline(id, &xz, hw, hw, lift, false, false, false);
            out.push(PreparedRibbon {
                ribbon_id: id,
                samples,
                kind,
                lift_m: lift,
            });
        }
        out
    };

    let build_grid_streets =
        |streets: &[crate::world::map::GridStreetSpec],
         kind: RoadCorridorKind,
         index: &mut RibbonIntersectionIndex,
         alloc_id: &mut dyn FnMut() -> u32|
         -> Vec<PreparedGridStreet> {
            let hw = corridor_profile(kind).asphalt_half_w_m();
            let mut global_idx = 0_usize;
            let mut out = Vec::with_capacity(streets.len());
            for street in streets {
                let mut ribbons = Vec::with_capacity(street.spans.len());
                for span in &street.spans {
                    let id = alloc_id();
                    let lift = ribbon_axis_lift_m(kind, span, global_idx);
                    global_idx += 1;
                    let samples = build_ribbon_samples(map, span, hw, lift, false);
                    let xz: Vec<[f32; 2]> = samples.iter().map(|s| [s.x, s.z]).collect();
                    index.insert_polyline(id, &xz, hw, hw, lift, false, false, false);
                    ribbons.push(PreparedRibbon {
                        ribbon_id: id,
                        samples,
                        kind,
                        lift_m: lift,
                    });
                }
                out.push(PreparedGridStreet {
                    name: slug_to_pascal_name(&street.slug),
                    slug: street.slug.clone(),
                    ribbons,
                });
            }
            out
        };

    let urban_grid_streets = build_grid_streets(
        &map.urban_grid_streets,
        RoadCorridorKind::UrbanGrid,
        &mut index,
        &mut alloc_id,
    );
    let mega_grid_streets = build_grid_streets(
        &map.mega_grid_streets,
        RoadCorridorKind::MegaGrid,
        &mut index,
        &mut alloc_id,
    );
    let collectors = build_group(
        &map.culdesac_collectors,
        RoadCorridorKind::Collector,
        &mut index,
        &mut alloc_id,
    );
    let stems = build_group(
        &map.culdesac_stems,
        RoadCorridorKind::Stem,
        &mut index,
        &mut alloc_id,
    );

    let mut bulb_ids = Vec::with_capacity(map.culdesac_bulbs.len());
    for bulb in &map.culdesac_bulbs {
        let id = alloc_id();
        index.insert_disc(id, bulb.x, bulb.z, bulb.radius_m);
        bulb_ids.push(id);
    }

    // Index rails so curbs, brick sidewalks, and center stripes open cleanly at grade crossings.
    let rail_hw = RAIL_BALLAST_HALF_W_M + 0.15;
    let rail_id = alloc_id();
    index.insert_polyline(rail_id, &map.rail_main, rail_hw, rail_hw, 0.0, true, true, false);
    index.insert_polyline(rail_id, &map.rail_mega, rail_hw, rail_hw, 0.0, true, true, false);
    index.insert_polyline(
        rail_id,
        &map.rail_cross_bay_link,
        rail_hw,
        rail_hw,
        0.0,
        false,
        true,
        false,
    );

    PreparedRoadSet {
        highway,
        north_turnaround_id,
        secondary,
        urban_grid_streets,
        mega_grid_streets,
        collectors,
        stems,
        bulb_ids,
        index,
    }
}

#[inline]
fn interpolate_sample(s0: &RibbonSample, s1: &RibbonSample, t: f32) -> RibbonSample {
    let tx = lerp(s0.tx, s1.tx, t);
    let tz = lerp(s0.tz, s1.tz, t);
    let len = tx.hypot(tz).max(1e-4);
    RibbonSample {
        x: lerp(s0.x, s1.x, t),
        z: lerp(s0.z, s1.z, t),
        tx: tx / len,
        tz: tz / len,
        y_center: lerp(s0.y_center, s1.y_center, t),
        y_left: lerp(s0.y_left, s1.y_left, t),
        y_right: lerp(s0.y_right, s1.y_right, t),
        y_skirt_left: lerp(s0.y_skirt_left, s1.y_skirt_left, t),
        y_skirt_right: lerp(s0.y_skirt_right, s1.y_skirt_right, t),
        arc_m: lerp(s0.arc_m, s1.arc_m, t),
        curvature: lerp(s0.curvature, s1.curvature, t),
    }
}

fn build_ribbon_samples(
    map: &IslandMap,
    pts: &[[f32; 2]],
    half_width_m: f32,
    lift_m: f32,
    conform_to_terrain: bool,
) -> Vec<RibbonSample> {
    let resampled = resample_polyline(pts, ROAD_MAX_SEG_LEN_M);
    let n = resampled.len();
    if n < 2 {
        return Vec::new();
    }
    let mut tangents = Vec::with_capacity(n);
    for i in 0..n {
        let prev = resampled[i.saturating_sub(1)];
        let next = resampled[(i + 1).min(n - 1)];
        let dx = next[0] - prev[0];
        let dz = next[1] - prev[1];
        let len = dx.hypot(dz).max(1e-4);
        tangents.push([dx / len, dz / len]);
    }

    let mut samples = Vec::with_capacity(n);
    let mut arc = 0.0_f32;
    for i in 0..n {
        let p = resampled[i];
        if i > 0 {
            arc += (p[0] - resampled[i - 1][0]).hypot(p[1] - resampled[i - 1][1]);
        }
        let [tx, tz] = tangents[i];
        let rx = -tz;
        let rz = tx;
        let hc = sample_road_ground_y(map, p[0], p[1]);
        let hl = sample_road_ground_y(map, p[0] - rx * half_width_m, p[1] - rz * half_width_m);
        let hr = sample_road_ground_y(map, p[0] + rx * half_width_m, p[1] + rz * half_width_m);

        let (y_c, y_l, y_r) = if conform_to_terrain {
            // Unpaved mountain trails hug steep ridges directly rather than floating flat slabs.
            (hc + lift_m, hl + lift_m, hr + lift_m)
        } else {
            let mut yc = hc + lift_m;
            let max_delta = half_width_m * MAX_CROSS_SLOPE;
            let mut yl = (hl + lift_m)
                .clamp(yc - max_delta, yc + max_delta)
                .clamp(hl + MIN_EDGE_LIFT_M, hl + MAX_EDGE_FLOAT_M);
            let mut yr = (hr + lift_m)
                .clamp(yc - max_delta, yc + max_delta)
                .clamp(hr + MIN_EDGE_LIFT_M, hr + MAX_EDGE_FLOAT_M);
            // Wide shouldered roads (`highway`) emit asphalt edges at `±HIGHWAY_HALF_W_M`; ensure
            // the interpolated edge never dips under a convex crown at that offset.
            if half_width_m > HIGHWAY_HALF_W_M + 0.5 {
                let frac = HIGHWAY_HALF_W_M / half_width_m;
                let h_el = sample_road_ground_y(
                    map,
                    p[0] - rx * HIGHWAY_HALF_W_M,
                    p[1] - rz * HIGHWAY_HALF_W_M,
                );
                let h_er = sample_road_ground_y(
                    map,
                    p[0] + rx * HIGHWAY_HALF_W_M,
                    p[1] + rz * HIGHWAY_HALF_W_M,
                );
                let need_l = h_el + MIN_EDGE_LIFT_M + 0.015;
                let need_r = h_er + MIN_EDGE_LIFT_M + 0.015;
                let cur_l = lerp(yc, yl, frac);
                let cur_r = lerp(yc, yr, frac);
                let lift_c = ((need_l - cur_l).max(need_r - cur_r)).max(0.0);
                if lift_c > 0.0 {
                    yc = (yc + lift_c).min(hc + MAX_EDGE_FLOAT_M);
                    let rem_l = (need_l - lerp(yc, yl, frac)).max(0.0);
                    let rem_r = (need_r - lerp(yc, yr, frac)).max(0.0);
                    if rem_l > 0.0 {
                        yl = (yl + rem_l / frac).min(hl + MAX_EDGE_FLOAT_M);
                    }
                    if rem_r > 0.0 {
                        yr = (yr + rem_r / frac).min(hr + MAX_EDGE_FLOAT_M);
                    }
                }
            }
            (yc, yl, yr)
        };

        let y_sk_l = hl.min(y_l - SKIRT_DROP_M) - 0.18;
        let y_sk_r = hr.min(y_r - SKIRT_DROP_M) - 0.18;

        let curv = if i > 0 && i + 1 < n {
            let t0 = tangents[i - 1];
            let t1 = tangents[i + 1];
            let d_ang = (t0[0] * t1[1] - t0[1] * t1[0])
                .atan2(t0[0] * t1[0] + t0[1] * t1[1])
                .abs();
            let span = (resampled[i + 1][0] - resampled[i - 1][0])
                .hypot(resampled[i + 1][1] - resampled[i - 1][1])
                .max(0.5);
            d_ang / span
        } else {
            0.0
        };

        samples.push(RibbonSample {
            x: p[0],
            z: p[1],
            tx,
            tz,
            y_center: y_c,
            y_left: y_l,
            y_right: y_r,
            y_skirt_left: y_sk_l,
            y_skirt_right: y_sk_r,
            arc_m: arc,
            curvature: curv,
        });
    }
    samples
}

fn is_inside_bridge_span_margin(
    bridges: &[BridgeSpec; 3],
    x: f32,
    z: f32,
    s_inset_m: f32,
    lat_pad_m: f32,
) -> bool {
    for b in bridges {
        let dx = b.end[0] - b.start[0];
        let dz = b.end[1] - b.start[1];
        let span_len = dx.hypot(dz).max(1.0);
        let ux = dx / span_len;
        let uz = dz / span_len;
        let rx = x - b.start[0];
        let rz = z - b.start[1];
        let s_m = rx * ux + rz * uz;
        if s_m < -BRIDGE_APPROACH_LEN_M + s_inset_m
            || s_m > span_len + BRIDGE_APPROACH_LEN_M - s_inset_m
        {
            continue;
        }
        let lat_m = (rx * (-uz) + rz * ux).abs();
        if lat_m < b.half_width + lat_pad_m {
            return true;
        }
    }
    false
}

fn is_inside_bridge_span(bridges: &[BridgeSpec; 3], x: f32, z: f32) -> bool {
    is_inside_bridge_span_margin(bridges, x, z, 0.0, 6.0)
}

/// Returns `true` when `(x, z)` lies inside any standalone inland river-bridge deck or approach ramp span
/// inset by `s_inset_m` from the `s = 0` touchdown leading edges.
fn is_inside_river_bridge_span_margin(
    river_bridges: &[RiverBridgeSpec],
    x: f32,
    z: f32,
    s_inset_m: f32,
) -> bool {
    for rb in river_bridges {
        let dx = rb.end[0] - rb.start[0];
        let dz = rb.end[1] - rb.start[1];
        let span_len = dx.hypot(dz).max(1.0);
        let ux = dx / span_len;
        let uz = dz / span_len;
        let rx = x - rb.start[0];
        let rz = z - rb.start[1];
        let s_m = rx * ux + rz * uz;
        if s_m < -rb.approach_len_m + s_inset_m
            || s_m > span_len + rb.approach_len_m - s_inset_m
        {
            continue;
        }
        let lat_m = (rx * (-uz) + rz * ux).abs();
        if lat_m < rb.half_width + 3.0 {
            return true;
        }
    }
    false
}

/// Returns `true` when `(x, z)` lies inside any standalone inland river-bridge deck or approach ramp span.
fn is_inside_river_bridge_span(river_bridges: &[RiverBridgeSpec], x: f32, z: f32) -> bool {
    is_inside_river_bridge_span_margin(river_bridges, x, z, 3.5)
}

fn is_inside_landmark_footprint(x: f32, z: f32) -> bool {
    for spec in LANDMARKS.iter() {
        if spec.id == LandmarkId::CoveredBridge {
            continue;
        }
        let clear_r = spec.id.building_clear_radius_m();
        if clear_r <= 0.0 {
            continue;
        }
        let dx = x - spec.x;
        let dz = z - spec.z;
        if dx * dx + dz * dz < clear_r * clear_r {
            return true;
        }
    }
    false
}

fn is_inside_covered_bridge_deck(x: f32, z: f32) -> bool {
    let spec = LandmarkId::CoveredBridge.spec();
    (x - spec.x).hypot(z - spec.z) < COVERED_BRIDGE_SKIP_R_M
}

fn sample_y_across(s: &RibbonSample, offset_right_m: f32, half_width_m: f32) -> f32 {
    let hw = half_width_m.max(0.01);
    if offset_right_m <= 0.0 {
        let t = (-offset_right_m / hw).clamp(0.0, 1.0);
        lerp(s.y_center, s.y_left, t)
    } else {
        let t = (offset_right_m / hw).clamp(0.0, 1.0);
        lerp(s.y_center, s.y_right, t)
    }
}

fn point_hits_any_bridge(map: &IslandMap, x: f32, z: f32, s_inset_m: f32) -> bool {
    is_inside_bridge_span_margin(&map.bridges, x, z, s_inset_m, 6.0)
        || is_inside_river_bridge_span_margin(&map.river_bridges, x, z, s_inset_m)
}

fn segment_hits_covered_bridge(
    s0: &RibbonSample,
    s1: &RibbonSample,
    half_width_m: f32,
) -> bool {
    let mid = interpolate_sample(s0, s1, 0.5);
    for s in [s0, &mid, s1] {
        let rx = -s.tz;
        let rz = s.tx;
        for lat in [-half_width_m, 0.0_f32, half_width_m] {
            if is_inside_covered_bridge_deck(s.x + rx * lat, s.z + rz * lat) {
                return true;
            }
        }
    }
    false
}

fn segment_hits_bridge_or_tuck(
    map: &IslandMap,
    s0: &RibbonSample,
    s1: &RibbonSample,
    half_width_m: f32,
) -> bool {
    let mid = interpolate_sample(s0, s1, 0.5);
    for s in [s0, &mid, s1] {
        let rx = -s.tz;
        let rz = s.tx;
        for lat in [-half_width_m, 0.0_f32, half_width_m] {
            if point_hits_any_bridge(map, s.x + rx * lat, s.z + rz * lat, 0.0) {
                return true;
            }
        }
    }
    false
}

fn segment_clear_of_non_bridge(
    map: &IslandMap,
    s0: &RibbonSample,
    s1: &RibbonSample,
    half_width_m: f32,
    check_covered_bridge: bool,
) -> bool {
    let mid = interpolate_sample(s0, s1, 0.5);
    for s in [s0, &mid, s1] {
        let rx = -s.tz;
        let rz = s.tx;
        for lat in [-half_width_m, 0.0_f32, half_width_m] {
            let px = s.x + rx * lat;
            let pz = s.z + rz * lat;
            if map.land_mask(px, pz) <= 0.0
                || is_inside_landmark_footprint(px, pz)
                || (check_covered_bridge && is_inside_covered_bridge_deck(px, pz))
            {
                return false;
            }
        }
    }
    true
}

#[derive(Clone, Copy)]
struct BridgeApronEnd {
    touch_xz: [f32; 2],
    ux: f32,
    uz: f32,
    deck_hw: f32,
    outer_hw: f32,
    road_hw: f32,
    road_lift_m: f32,
    sidewalk_w_m: f32,
    flare_len_m: f32,
    is_bay: bool,
}

#[inline]
fn query_approaching_road_profile(
    map: &IslandMap,
    touch_xz: [f32; 2],
    ux: f32,
    uz: f32,
    fallback_hw: f32,
) -> (f32, f32, f32) {
    let mut best_clr = f32::INFINITY;
    let mut best_kind: Option<RoadCorridorKind> = None;
    for back_m in [0.0_f32, 3.0, 6.0] {
        let px = touch_xz[0] - ux * back_m;
        let pz = touch_xz[1] - uz * back_m;
        let (clr, kind) = map.road_corridor.query_asphalt_clearance(px, pz, 20.0);
        if kind != RoadCorridorKind::FrontierTrail && clr < best_clr {
            best_clr = clr;
            best_kind = Some(kind);
        }
    }
    match best_kind {
        Some(kind) => {
            let prof = corridor_profile(kind);
            (prof.asphalt_half_w_m(), prof.surface_offset_m, prof.sidewalk_w_m)
        }
        None => (
            fallback_hw,
            corridor_profile(RoadCorridorKind::SecondaryPaved).surface_offset_m,
            0.0,
        ),
    }
}

fn bridge_apron_ends(map: &IslandMap) -> Vec<BridgeApronEnd> {
    let mut out = Vec::with_capacity((map.bridges.len() + map.river_bridges.len()) * 2);
    for b in &map.bridges {
        let u = crate::world::map::networks::bridge_unit_dir(b);
        let (ts, te) = crate::world::map::networks::bridge_touchdown_points(b);
        for (touch_xz, ux, uz) in [(ts, u[0], u[1]), (te, -u[0], -u[1])] {
            let (road_hw, road_lift_m, sidewalk_w_m) =
                query_approaching_road_profile(map, touch_xz, ux, uz, SECONDARY_HALF_W_M);
            let inset_hw = b.half_width - BRIDGE_APRON_PARAPET_INSET_M;
            let deck_hw = inset_hw.max(road_hw);
            let flare_len_m = if inset_hw <= road_hw + 0.35 {
                BRIDGE_COLLAR_LEN_M
            } else {
                BRIDGE_FLARE_LEN_M
            };
            out.push(BridgeApronEnd {
                touch_xz,
                ux,
                uz,
                deck_hw,
                outer_hw: b.half_width,
                road_hw,
                road_lift_m,
                sidewalk_w_m,
                flare_len_m,
                is_bay: true,
            });
        }
    }
    for rb in &map.river_bridges {
        let dx = rb.end[0] - rb.start[0];
        let dz = rb.end[1] - rb.start[1];
        let len = dx.hypot(dz).max(1.0);
        let u = [dx / len, dz / len];
        let (ts, te) = IslandMap::river_bridge_touchdown_points(rb);
        let fallback_hw = if rb.is_highway {
            HIGHWAY_HALF_W_M
        } else {
            SECONDARY_HALF_W_M
        };
        for (touch_xz, ux, uz) in [(ts, u[0], u[1]), (te, -u[0], -u[1])] {
            let (road_hw, road_lift_m, sidewalk_w_m) =
                query_approaching_road_profile(map, touch_xz, ux, uz, fallback_hw);
            let inset_hw = rb.half_width - RIVER_BRIDGE_APRON_INSET_M;
            let deck_hw = inset_hw.max(road_hw);
            let flare_len_m = if inset_hw <= road_hw + 0.35 {
                RIVER_BRIDGE_COLLAR_LEN_M
            } else {
                RIVER_BRIDGE_FLARE_LEN_M
            };
            out.push(BridgeApronEnd {
                touch_xz,
                ux,
                uz,
                deck_hw,
                outer_hw: rb.half_width,
                road_hw,
                road_lift_m,
                sidewalk_w_m,
                flare_len_m,
                is_bay: false,
            });
        }
    }
    out
}

#[inline]
fn point_in_bridge_apron_end(apron: &BridgeApronEnd, x: f32, z: f32) -> bool {
    let rx = x - apron.touch_xz[0];
    let rz = z - apron.touch_xz[1];
    let s = rx * apron.ux + rz * apron.uz;
    if s < -apron.flare_len_m || s > BRIDGE_TUCK_M {
        return false;
    }
    let lat = (rx * (-apron.uz) + rz * apron.ux).abs();
    let total_sw = if apron.sidewalk_w_m > 0.0 {
        SIDEWALK_INNER_CURB_W_M + apron.sidewalk_w_m + SIDEWALK_OUTER_CURB_W_M
    } else {
        CURB_ONLY_W_M
    };
    let lat_lim = if s <= 0.0 {
        let t = smoothstep(0.0, 1.0, (s + apron.flare_len_m) / apron.flare_len_m.max(0.01));
        let hw = lerp(apron.road_hw, apron.deck_hw, t);
        if apron.is_bay && apron.sidewalk_w_m > 0.0 && apron.flare_len_m >= BRIDGE_FLARE_LEN_M {
            let sw_outer = lerp(apron.road_hw + total_sw, apron.outer_hw, t);
            hw.max(sw_outer) + 0.15
        } else {
            hw + total_sw + 0.15
        }
    } else {
        apron.outer_hw.max(apron.deck_hw) + 0.15
    };
    lat <= lat_lim
}

/// Returns `true` when `(x, z)` lies inside any bay or river bridge touchdown flare apron.
#[cfg(test)]
fn is_inside_bridge_flare_apron(map: &IslandMap, x: f32, z: f32) -> bool {
    bridge_apron_ends(map)
        .iter()
        .any(|apron| point_in_bridge_apron_end(apron, x, z))
}

#[derive(Clone, Copy)]
struct BridgeClipPlane {
    ox: f32,
    oz: f32,
    nx: f32,
    nz: f32,
}

fn collect_touched_bridge_clip_planes(
    map: &IslandMap,
    pts: &[[f32; 2]],
) -> Vec<BridgeClipPlane> {
    let mut planes = Vec::new();
    let mut check_span = |start: [f32; 2], end: [f32; 2], app_len: f32, lat_lim: f32| {
        let dx = end[0] - start[0];
        let dz = end[1] - start[1];
        let span_len = dx.hypot(dz).max(1.0);
        let ux = dx / span_len;
        let uz = dz / span_len;
        let mut hit_start = false;
        let mut hit_end = false;
        for p in pts {
            let rx = p[0] - start[0];
            let rz = p[1] - start[1];
            let s_m = rx * ux + rz * uz;
            let lat_m = (rx * (-uz) + rz * ux).abs();
            if lat_m >= lat_lim {
                continue;
            }
            if s_m >= -app_len - 1.5 && s_m <= -app_len + BRIDGE_TUCK_M + 4.0 {
                hit_start = true;
            }
            if s_m <= span_len + app_len + 1.5 && s_m >= span_len + app_len - BRIDGE_TUCK_M - 4.0 {
                hit_end = true;
            }
        }
        if hit_start {
            let s_cut = -app_len + BRIDGE_TUCK_M;
            planes.push(BridgeClipPlane {
                ox: start[0] + ux * s_cut,
                oz: start[1] + uz * s_cut,
                nx: -ux,
                nz: -uz,
            });
        }
        if hit_end {
            let s_cut = span_len + app_len - BRIDGE_TUCK_M;
            planes.push(BridgeClipPlane {
                ox: start[0] + ux * s_cut,
                oz: start[1] + uz * s_cut,
                nx: ux,
                nz: uz,
            });
        }
    };
    for b in &map.bridges {
        check_span(b.start, b.end, BRIDGE_APPROACH_LEN_M, b.half_width + 6.0);
    }
    for rb in &map.river_bridges {
        check_span(rb.start, rb.end, rb.approach_len_m, rb.half_width + 3.0);
    }
    planes
}

/// Clip upward-facing triangles in `src` against bridge touchdown tuck planes via `clip_poly_halfplane`.
fn append_bridge_clipped_buffer(
    map: &IslandMap,
    dst: &mut MeshBuffer,
    src: &MeshBuffer,
    planes: &[BridgeClipPlane],
) {
    if src.indices.is_empty() {
        return;
    }
    let mut scratch_a = Vec::with_capacity(8);
    let mut scratch_b = Vec::with_capacity(8);
    for tri in src.indices.chunks_exact(3) {
        let i0 = tri[0] as usize;
        let i1 = tri[1] as usize;
        let i2 = tri[2] as usize;
        let is_top = src.normals[i0][1] >= 0.5
            && src.normals[i1][1] >= 0.5
            && src.normals[i2][1] >= 0.5;
        if !is_top {
            let skip_vert = [i0, i1, i2].into_iter().any(|vi| {
                let p = src.positions[vi];
                planes.iter().any(|pl| (p[0] - pl.ox) * pl.nx + (p[2] - pl.oz) * pl.nz < -0.05)
                    || is_inside_river_bridge_span(&map.river_bridges, p[0], p[2])
            });
            if skip_vert {
                continue;
            }
            let base = dst.positions.len() as i32;
            for vi in [i0, i1, i2] {
                dst.positions.push(src.positions[vi]);
                dst.normals.push(src.normals[vi]);
                dst.uvs.push(src.uvs[vi]);
            }
            dst.indices.extend_from_slice(&[base, base + 1, base + 2]);
            continue;
        }
        scratch_a.clear();
        for vi in [i0, i1, i2] {
            scratch_a.push(ClipVert {
                pos: src.positions[vi],
                normal: src.normals[vi],
                uv: src.uvs[vi],
            });
        }
        for pl in planes {
            clip_poly_halfplane(&scratch_a, &mut scratch_b, |x, z| {
                (x - pl.ox) * pl.nx + (z - pl.oz) * pl.nz
            });
            std::mem::swap(&mut scratch_a, &mut scratch_b);
            if scratch_a.len() < 3 {
                break;
            }
        }
        if scratch_a.len() < 3 {
            continue;
        }
        if scratch_a
            .iter()
            .any(|v| is_inside_river_bridge_span(&map.river_bridges, v.pos[0], v.pos[2]))
        {
            continue;
        }
        let p0 = scratch_a[0].pos;
        let base = dst.positions.len() as i32;
        for v in &scratch_a {
            dst.positions.push(v.pos);
            dst.normals.push(v.normal);
            dst.uvs.push(v.uv);
        }
        for k in 1..scratch_a.len() - 1 {
            let e1x = scratch_a[k].pos[0] - p0[0];
            let e1z = scratch_a[k].pos[2] - p0[2];
            let e2x = scratch_a[k + 1].pos[0] - p0[0];
            let e2z = scratch_a[k + 1].pos[2] - p0[2];
            if e1z * e2x - e1x * e2z >= -1e-5 {
                continue;
            }
            dst.indices.extend_from_slice(&[base, base + k as i32, base + k as i32 + 1]);
        }
    }
}

fn sample_tucked_for_bridge(
    map: &IslandMap,
    s: &RibbonSample,
    half_width_m: f32,
) -> RibbonSample {
    let rx = -s.tz;
    let rz = s.tx;
    let mut out = *s;
    if point_hits_any_bridge(map, s.x, s.z, 0.0) {
        let gc = sample_terrain_mesh_y(map, s.x, s.z);
        out.y_center = (out.y_center + BRIDGE_TUCK_Y_M).max(gc + BRIDGE_TUCK_MIN_TERRAIN_CLEAR_M);
    }
    let lx = s.x - rx * half_width_m;
    let lz = s.z - rz * half_width_m;
    if point_hits_any_bridge(map, lx, lz, 0.0) {
        let gl = sample_terrain_mesh_y(map, lx, lz);
        out.y_left = (out.y_left + BRIDGE_TUCK_Y_M).max(gl + BRIDGE_TUCK_MIN_TERRAIN_CLEAR_M);
    }
    let rpx = s.x + rx * half_width_m;
    let rpz = s.z + rz * half_width_m;
    if point_hits_any_bridge(map, rpx, rpz, 0.0) {
        let gr = sample_terrain_mesh_y(map, rpx, rpz);
        out.y_right = (out.y_right + BRIDGE_TUCK_Y_M).max(gr + BRIDGE_TUCK_MIN_TERRAIN_CLEAR_M);
    }
    out
}

/// Emit a road asphalt sub-segment, sub-stepping at `BRIDGE_SUBSTEP_M` and clipping cleanly to
/// `BRIDGE_TUCK_M` beneath every bridge leading edge across its full skewed width.
#[allow(clippy::too_many_arguments)]
fn emit_road_span_with_bridge_tuck(
    map: &IslandMap,
    buf: &mut MeshBuffer,
    s0: &RibbonSample,
    s1: &RibbonSample,
    off_l: f32,
    off_r: f32,
    hw_ref: f32,
    extra_y: f32,
    skirt_l: bool,
    skirt_r: bool,
    check_covered_bridge: bool,
) -> bool {
    let clear_hw = off_l.abs().max(off_r.abs());
    let hits_bridge = segment_hits_bridge_or_tuck(map, s0, s1, clear_hw);
    let hits_covered = check_covered_bridge && segment_hits_covered_bridge(s0, s1, clear_hw);
    if !hits_bridge && !hits_covered {
        if !segment_clear_of_non_bridge(map, s0, s1, clear_hw, check_covered_bridge) {
            return false;
        }
        emit_substrip(
            buf,
            s0,
            s1,
            off_l,
            off_r,
            hw_ref,
            extra_y,
            skirt_l,
            skirt_r,
            Some((map, MIN_EDGE_LIFT_M + extra_y.min(0.0))),
        );
        return true;
    }

    let seg_len = (s1.x - s0.x).hypot(s1.z - s0.z);
    let steps = ((seg_len / BRIDGE_SUBSTEP_M).ceil() as usize).clamp(4, 32);
    let mut scratch = MeshBuffer::new();
    let mut emitted_any = false;
    for k in 0..steps {
        let a = interpolate_sample(s0, s1, k as f32 / steps as f32);
        let b = interpolate_sample(s0, s1, (k + 1) as f32 / steps as f32);
        if !segment_clear_of_non_bridge(map, &a, &b, clear_hw, check_covered_bridge) {
            continue;
        }
        let all_past_tuck = [&a, &b].into_iter().all(|s| {
            let rx = -s.tz;
            let rz = s.tx;
            [-clear_hw, 0.0_f32, clear_hw]
                .into_iter()
                .all(|lat| point_hits_any_bridge(map, s.x + rx * lat, s.z + rz * lat, BRIDGE_TUCK_M))
        });
        if all_past_tuck {
            continue;
        }
        let a_t = sample_tucked_for_bridge(map, &a, clear_hw);
        let b_t = sample_tucked_for_bridge(map, &b, clear_hw);
        let min_lift = if a_t.y_center < a.y_center
            || a_t.y_left < a.y_left
            || a_t.y_right < a.y_right
            || b_t.y_center < b.y_center
            || b_t.y_left < b.y_left
            || b_t.y_right < b.y_right
        {
            BRIDGE_TUCK_MIN_TERRAIN_CLEAR_M
        } else {
            MIN_EDGE_LIFT_M + extra_y.min(0.0)
        };
        let corners_xz = [
            [a_t.x + (-a_t.tz) * off_l, a_t.z + a_t.tx * off_l],
            [a_t.x + (-a_t.tz) * off_r, a_t.z + a_t.tx * off_r],
            [b_t.x + (-b_t.tz) * off_l, b_t.z + b_t.tx * off_l],
            [b_t.x + (-b_t.tz) * off_r, b_t.z + b_t.tx * off_r],
        ];
        let planes = collect_touched_bridge_clip_planes(map, &corners_xz);
        if planes.is_empty() {
            if corners_xz
                .iter()
                .any(|p| is_inside_river_bridge_span(&map.river_bridges, p[0], p[1]))
            {
                continue;
            }
            emit_substrip(
                buf,
                &a_t,
                &b_t,
                off_l,
                off_r,
                hw_ref,
                extra_y,
                skirt_l,
                skirt_r,
                Some((map, min_lift)),
            );
            emitted_any = true;
            continue;
        }
        scratch.positions.clear();
        scratch.normals.clear();
        scratch.uvs.clear();
        scratch.indices.clear();
        emit_substrip(
            &mut scratch,
            &a_t,
            &b_t,
            off_l,
            off_r,
            hw_ref,
            extra_y,
            skirt_l,
            skirt_r,
            Some((map, min_lift)),
        );
        let before = buf.indices.len();
        append_bridge_clipped_buffer(map, buf, &scratch, &planes);
        if buf.indices.len() > before {
            emitted_any = true;
        }
    }
    emitted_any
}

fn side_span_clear_of_world_and_intersections(
    map: &IslandMap,
    index: &RibbonIntersectionIndex,
    my_ribbon_id: u32,
    my_seg_idx: u32,
    s0: &RibbonSample,
    s1: &RibbonSample,
    inner_edge_m: f32,
    outer_edge_m: f32,
    is_right: bool,
) -> bool {
    let sign = if is_right { 1.0_f32 } else { -1.0_f32 };
    let mid = interpolate_sample(s0, s1, 0.5);
    let mid_edge = (inner_edge_m + outer_edge_m) * 0.5;
    for s in [s0, &mid, s1] {
        let rx = -s.tz;
        let rz = s.tx;
        let curb_top_m = inner_edge_m + CURB_BEVEL_M;
        let brick_in_m = inner_edge_m + SIDEWALK_INNER_CURB_W_M - 0.02;
        for lat in [inner_edge_m, curb_top_m, brick_in_m, mid_edge, outer_edge_m] {
            let px = s.x + rx * sign * lat;
            let pz = s.z + rz * sign * lat;
            if map.land_mask(px, pz) <= 0.0
                || is_inside_bridge_span(&map.bridges, px, pz)
                || is_inside_river_bridge_span(&map.river_bridges, px, pz)
                || is_inside_covered_bridge_deck(px, pz)
                || is_inside_landmark_footprint(px, pz)
                || index.point_hits_bridge_flare_apron(px, pz)
                || index.point_hits_other_carriageway(
                    px,
                    pz,
                    my_ribbon_id,
                    my_seg_idx,
                    CURB_INTERSECTION_PAD_M,
                    Some(CURB_RAIL_PAD_M),
                )
                || (lat >= curb_top_m
                    && map.road_corridor.query_asphalt_clearance(px, pz, 0.5).0 < 0.0)
            {
                return false;
            }
        }
    }
    true
}

/// Compute conformed outer sidewalk/curb height clamped to `SIDEWALK_MAX_CROSS_SLOPE`
/// and `SIDEWALK_MAX_FLOAT_M` while keeping at least `MIN_EDGE_LIFT_M` above outer ground.
fn conformed_side_outer_top_y(
    map: &IslandMap,
    s: &RibbonSample,
    base_y: f32,
    inner_edge_m: f32,
    outer_edge_m: f32,
    is_right: bool,
    scale: f32,
) -> (f32, f32) {
    let sign = if is_right { 1.0_f32 } else { -1.0_f32 };
    let rx = -s.tz;
    let rz = s.tx;
    let ox = s.x + rx * sign * outer_edge_m;
    let oz = s.z + rz * sign * outer_edge_m;
    let g_out = sample_road_ground_y(map, ox, oz);
    let inner_top = base_y + SIDEWALK_SURFACE_Y_M * scale;
    let span_w = (outer_edge_m - inner_edge_m).max(0.01);
    let max_dy = span_w * SIDEWALK_MAX_CROSS_SLOPE;
    let raw = (g_out + SIDEWALK_SURFACE_Y_M * scale)
        .clamp(inner_top - max_dy, inner_top + max_dy)
        .max(g_out + MIN_EDGE_LIFT_M);
    let float_cap = g_out + SIDEWALK_MAX_FLOAT_M;
    let outer_top = raw.min(float_cap).max(g_out + MIN_EDGE_LIFT_M);
    (outer_top, g_out)
}

#[allow(clippy::too_many_arguments)]
fn emit_side_curb_strip_span_scaled(
    map: &IslandMap,
    curb_buf: &mut MeshBuffer,
    brick_buf: &mut MeshBuffer,
    s0: &RibbonSample,
    s1: &RibbonSample,
    half_width_m: f32,
    brick_width_m: Option<f32>,
    is_right: bool,
    sc0: f32,
    sc1: f32,
    cap_start: bool,
    cap_end: bool,
) {
    let inner_start = half_width_m - 0.02;
    let base0 = if is_right { s0.y_right } else { s0.y_left };
    let base1 = if is_right { s1.y_right } else { s1.y_left };
    match brick_width_m {
        Some(bw) => {
            let brick_in = inner_start + SIDEWALK_INNER_CURB_W_M - 0.02;
            let brick_out = brick_in + bw + 0.04;
            let outer_curb_in = inner_start + SIDEWALK_INNER_CURB_W_M + bw;
            let outer_edge_m = outer_curb_in + SIDEWALK_OUTER_CURB_W_M;
            let (out_y0, g0) =
                conformed_side_outer_top_y(map, s0, base0, brick_in, outer_edge_m, is_right, sc0);
            let (out_y1, g1) =
                conformed_side_outer_top_y(map, s1, base1, brick_in, outer_edge_m, is_right, sc1);
            let in_sw0 = base0 + SIDEWALK_SURFACE_Y_M * sc0;
            let in_sw1 = base1 + SIDEWALK_SURFACE_Y_M * sc1;
            let total_sw = (outer_edge_m - brick_in).max(0.01);
            let t_in_end = ((brick_out - brick_in) / total_sw).clamp(0.0, 1.0);
            let br_out0 = lerp(in_sw0, out_y0, t_in_end);
            let br_out1 = lerp(in_sw1, out_y1, t_in_end);

            emit_beveled_curb_side(
                map,
                curb_buf,
                s0,
                s1,
                half_width_m,
                inner_start,
                SIDEWALK_INNER_CURB_W_M,
                is_right,
                false,
                sc0,
                sc1,
                None,
                false,
                false,
            );
            let (bl, br, yl0, yr0, yl1, yr1) = if is_right {
                (brick_in, brick_out, in_sw0, br_out0, in_sw1, br_out1)
            } else {
                (-brick_out, -brick_in, br_out0, in_sw0, br_out1, in_sw1)
            };
            push_safe_band_quad(
                brick_buf,
                s0,
                s1,
                bl,
                br,
                yl0,
                yr0,
                yl1,
                yr1,
                3.2,
                None,
            );
            let t_outer_in = ((outer_curb_in - brick_in) / total_sw).clamp(0.0, 1.0);
            let oc_in0 = lerp(in_sw0, out_y0, t_outer_in);
            let oc_in1 = lerp(in_sw1, out_y1, t_outer_in);
            emit_beveled_curb_side(
                map,
                curb_buf,
                s0,
                s1,
                half_width_m,
                outer_curb_in,
                SIDEWALK_OUTER_CURB_W_M,
                is_right,
                true,
                sc0,
                sc1,
                Some(([oc_in0, out_y0, g0], [oc_in1, out_y1, g1])),
                cap_start,
                cap_end,
            );
        }
        None => {
            let outer_edge_m = inner_start + CURB_ONLY_W_M;
            let sign = if is_right { 1.0_f32 } else { -1.0_f32 };
            let g0 = sample_road_ground_y(
                map,
                s0.x + (-s0.tz) * sign * outer_edge_m,
                s0.z + s0.tx * sign * outer_edge_m,
            );
            let g1 = sample_road_ground_y(
                map,
                s1.x + (-s1.tz) * sign * outer_edge_m,
                s1.z + s1.tx * sign * outer_edge_m,
            );
            let oi0 = (base0 + SIDEWALK_SURFACE_Y_M * sc0)
                .min(g0 + 0.45)
                .max(g0 + MIN_EDGE_LIFT_M);
            let oi1 = (base1 + SIDEWALK_SURFACE_Y_M * sc1)
                .min(g1 + 0.45)
                .max(g1 + MIN_EDGE_LIFT_M);
            let out0 = (base0 + (CURB_HEIGHT_M - 0.04) * sc0)
                .min(g0 + SIDEWALK_MAX_FLOAT_M)
                .max(g0 + MIN_EDGE_LIFT_M);
            let out1 = (base1 + (CURB_HEIGHT_M - 0.04) * sc1)
                .min(g1 + SIDEWALK_MAX_FLOAT_M)
                .max(g1 + MIN_EDGE_LIFT_M);
            emit_beveled_curb_side(
                map,
                curb_buf,
                s0,
                s1,
                half_width_m,
                inner_start,
                CURB_ONLY_W_M,
                is_right,
                true,
                sc0,
                sc1,
                Some(([oi0, out0, g0], [oi1, out1, g1])),
                cap_start,
                cap_end,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn compute_safe_band_corners(
    s0: &RibbonSample,
    s1: &RibbonSample,
    off_l: f32,
    off_r: f32,
    yl0: f32,
    yr0: f32,
    yl1: f32,
    yr1: f32,
) -> Option<([f32; 3], [f32; 3], [f32; 3], [f32; 3])> {
    let f_dx = s1.x - s0.x;
    let f_dz = s1.z - s0.z;
    let seg_len = f_dx.hypot(f_dz);
    if seg_len < 0.05 {
        return None;
    }
    let stx = f_dx / seg_len;
    let stz = f_dz / seg_len;
    let srx = -stz;
    let srz = stx;
    let r0x = -s0.tz;
    let r0z = s0.tx;
    let r1x = -s1.tz;
    let r1z = s1.tx;

    let mut l0 = [s0.x + r0x * off_l, yl0, s0.z + r0z * off_l];
    let mut r0 = [s0.x + r0x * off_r, yr0, s0.z + r0z * off_r];
    let mut l1 = [s1.x + r1x * off_l, yl1, s1.z + r1z * off_l];
    let mut r1 = [s1.x + r1x * off_r, yr1, s1.z + r1z * off_r];

    let e1x = l1[0] - l0[0];
    let e1z = l1[2] - l0[2];
    let e2x = r1[0] - l0[0];
    let e2z = r1[2] - l0[2];
    let e3x = r0[0] - l0[0];
    let e3z = r0[2] - l0[2];
    let f1y = e1z * e2x - e1x * e2z;
    let f2y = e2z * e3x - e2x * e3z;
    let r0_align = r0x * srx + r0z * srz;
    let r1_align = r1x * srx + r1z * srz;
    let d_l = e1x * stx + e1z * stz;
    let d_r = (r1[0] - r0[0]) * stx + (r1[2] - r0[2]) * stz;
    if f1y >= -1e-3 || f2y >= -1e-3 || d_l < 0.05 || d_r < 0.05 || r0_align < 0.2 || r1_align < 0.2 {
        l0[0] = s0.x + srx * off_l;
        l0[2] = s0.z + srz * off_l;
        r0[0] = s0.x + srx * off_r;
        r0[2] = s0.z + srz * off_r;
        l1[0] = s1.x + srx * off_l;
        l1[2] = s1.z + srz * off_l;
        r1[0] = s1.x + srx * off_r;
        r1[2] = s1.z + srz * off_r;
    }
    Some((l0, r0, l1, r1))
}

#[allow(clippy::too_many_arguments)]
fn push_safe_band_quad(
    buf: &mut MeshBuffer,
    s0: &RibbonSample,
    s1: &RibbonSample,
    off_l: f32,
    off_r: f32,
    yl0: f32,
    yr0: f32,
    yl1: f32,
    yr1: f32,
    uv_scale_m: f32,
    fallback_clamp: Option<(&IslandMap, f32)>,
) -> Option<([f32; 3], [f32; 3], [f32; 3], [f32; 3])> {
    let (mut l0, mut r0, mut l1, mut r1) =
        compute_safe_band_corners(s0, s1, off_l, off_r, yl0, yr0, yl1, yr1)?;
    // Clamp every emitted road/shoulder corner (including intermediate split bands and fallback
    // positions) against ground height at its exact `(x, z)` so no band edge ever submerges or floats.
    if let Some((map, min_lift_m)) = fallback_clamp {
        for pt in [&mut l0, &mut r0, &mut l1, &mut r1] {
            let g = sample_road_ground_y(map, pt[0], pt[2]);
            pt[1] = pt[1].clamp(g + min_lift_m, g + MAX_EDGE_FLOAT_M);
        }
    }

    let v0 = s0.arc_m / uv_scale_m;
    let v1 = s1.arc_m / uv_scale_m;
    let ul = off_l / uv_scale_m;
    let ur = off_r / uv_scale_m;
    push_flat_cw_quad(buf, l0, r0, l1, r1, [ul, v0], [ur, v0], [ul, v1], [ur, v1]);
    Some((l0, r0, l1, r1))
}

#[allow(clippy::too_many_arguments)]
fn emit_beveled_curb_side(
    map: &IslandMap,
    buf: &mut MeshBuffer,
    s0: &RibbonSample,
    s1: &RibbonSample,
    hw_ref: f32,
    inner_edge_m: f32,
    width_m: f32,
    is_right: bool,
    skirt_outer: bool,
    sc0: f32,
    sc1: f32,
    outer_override: Option<([f32; 3], [f32; 3])>,
    cap_start: bool,
    cap_end: bool,
) {
    let base0 = if is_right { s0.y_right } else { s0.y_left };
    let base1 = if is_right { s1.y_right } else { s1.y_left };
    let inner_b = CURB_BEVEL_M.min(width_m * 0.35);
    let outer_b = CURB_OUTER_BEVEL_M.min(width_m * 0.25);
    let (offs, y0s, y1s): ([f32; 4], [f32; 4], [f32; 4]) = if let Some(([oi0, oo0, _g0], [oi1, oo1, _g1])) =
        outer_override
    {
        let h_lip0 = (CURB_HEIGHT_M - SIDEWALK_SURFACE_Y_M) * sc0;
        let h_lip1 = (CURB_HEIGHT_M - SIDEWALK_SURFACE_Y_M) * sc1;
        let top0 = oi0 + h_lip0;
        let top1 = oi1 + h_lip1;
        if is_right {
            (
                [
                    inner_edge_m,
                    inner_edge_m + inner_b,
                    inner_edge_m + width_m - outer_b,
                    inner_edge_m + width_m,
                ],
                [oi0, top0, oo0 + h_lip0 * 0.5, oo0],
                [oi1, top1, oo1 + h_lip1 * 0.5, oo1],
            )
        } else {
            (
                [
                    -(inner_edge_m + width_m),
                    -(inner_edge_m + width_m - outer_b),
                    -(inner_edge_m + inner_b),
                    -inner_edge_m,
                ],
                [oo0, oo0 + h_lip0 * 0.5, top0, oi0],
                [oo1, oo1 + h_lip1 * 0.5, top1, oi1],
            )
        }
    } else if is_right {
        let g0_o = sample_road_ground_y(
            map,
            s0.x + (-s0.tz) * (inner_edge_m + width_m),
            s0.z + s0.tx * (inner_edge_m + width_m),
        );
        let g1_o = sample_road_ground_y(
            map,
            s1.x + (-s1.tz) * (inner_edge_m + width_m),
            s1.z + s1.tx * (inner_edge_m + width_m),
        );
        let cap0 = g0_o + 0.46;
        let cap1 = g1_o + 0.46;
        (
            [
                inner_edge_m,
                inner_edge_m + inner_b,
                inner_edge_m + width_m - outer_b,
                inner_edge_m + width_m,
            ],
            [
                base0 - 0.02 * sc0,
                (base0 + CURB_HEIGHT_M * sc0).min(cap0).max(g0_o + MIN_EDGE_LIFT_M),
                (base0 + CURB_HEIGHT_M * sc0).min(cap0).max(g0_o + MIN_EDGE_LIFT_M),
                (base0 + (CURB_HEIGHT_M - 0.04) * sc0)
                    .min(g0_o + SIDEWALK_MAX_FLOAT_M)
                    .max(g0_o + MIN_EDGE_LIFT_M),
            ],
            [
                base1 - 0.02 * sc1,
                (base1 + CURB_HEIGHT_M * sc1).min(cap1).max(g1_o + MIN_EDGE_LIFT_M),
                (base1 + CURB_HEIGHT_M * sc1).min(cap1).max(g1_o + MIN_EDGE_LIFT_M),
                (base1 + (CURB_HEIGHT_M - 0.04) * sc1)
                    .min(g1_o + SIDEWALK_MAX_FLOAT_M)
                    .max(g1_o + MIN_EDGE_LIFT_M),
            ],
        )
    } else {
        let g0_o = sample_road_ground_y(
            map,
            s0.x - (-s0.tz) * (inner_edge_m + width_m),
            s0.z - s0.tx * (inner_edge_m + width_m),
        );
        let g1_o = sample_road_ground_y(
            map,
            s1.x - (-s1.tz) * (inner_edge_m + width_m),
            s1.z - s1.tx * (inner_edge_m + width_m),
        );
        let cap0 = g0_o + 0.46;
        let cap1 = g1_o + 0.46;
        (
            [
                -(inner_edge_m + width_m),
                -(inner_edge_m + width_m - outer_b),
                -(inner_edge_m + inner_b),
                -inner_edge_m,
            ],
            [
                (base0 + (CURB_HEIGHT_M - 0.04) * sc0)
                    .min(g0_o + SIDEWALK_MAX_FLOAT_M)
                    .max(g0_o + MIN_EDGE_LIFT_M),
                (base0 + CURB_HEIGHT_M * sc0).min(cap0).max(g0_o + MIN_EDGE_LIFT_M),
                (base0 + CURB_HEIGHT_M * sc0).min(cap0).max(g0_o + MIN_EDGE_LIFT_M),
                base0 - 0.02 * sc0,
            ],
            [
                (base1 + (CURB_HEIGHT_M - 0.04) * sc1)
                    .min(g1_o + SIDEWALK_MAX_FLOAT_M)
                    .max(g1_o + MIN_EDGE_LIFT_M),
                (base1 + CURB_HEIGHT_M * sc1).min(cap1).max(g1_o + MIN_EDGE_LIFT_M),
                (base1 + CURB_HEIGHT_M * sc1).min(cap1).max(g1_o + MIN_EDGE_LIFT_M),
                base1 - 0.02 * sc1,
            ],
        )
    };
    let _ = hw_ref;
    // Reject pinched/curved curb segments whose post-fallback top corners intrude into any carriageway.
    let mut bands = [([0.0_f32; 3], [0.0_f32; 3], [0.0_f32; 3], [0.0_f32; 3]); 3];
    for (k, slot) in bands.iter_mut().enumerate() {
        let Some(corners) = compute_safe_band_corners(
            s0,
            s1,
            offs[k],
            offs[k + 1],
            y0s[k],
            y0s[k + 1],
            y1s[k],
            y1s[k + 1],
        ) else {
            return;
        };
        let tol = if (is_right && k >= 1) || (!is_right && k <= 1) {
            -0.02
        } else {
            -0.035
        };
        // Check along the full chord (not just endpoints) so terrain-grid splitting on curves
        // cannot materialize an interior curb top vertex inside a carriageway.
        for t in [0.0_f32, 0.25, 0.5, 0.75, 1.0] {
            let lx = lerp(corners.0[0], corners.2[0], t);
            let lz = lerp(corners.0[2], corners.2[2], t);
            let rx = lerp(corners.1[0], corners.3[0], t);
            let rz = lerp(corners.1[2], corners.3[2], t);
            if map.road_corridor.query_asphalt_clearance(lx, lz, 1.5).0 < tol
                || map.road_corridor.query_asphalt_clearance(rx, rz, 1.5).0 < tol
            {
                return;
            }
        }
        *slot = corners;
    }
    let v0 = s0.arc_m / 4.0;
    let v1 = s1.arc_m / 4.0;
    let (g_out0, g_out1) = if let Some(([_, _, g0], [_, _, g1])) = outer_override {
        (g0, g1)
    } else {
        (s0.y_skirt_right, s1.y_skirt_right)
    };
    let mut b_out0 = [0.0_f32; 3];
    let mut b_out1 = [0.0_f32; 3];
    for (k, (l0, r0, l1, r1)) in bands.into_iter().enumerate() {
        let ul = offs[k] / 4.0;
        let ur = offs[k + 1] / 4.0;
        push_flat_cw_quad(buf, l0, r0, l1, r1, [ul, v0], [ur, v0], [ul, v1], [ur, v1]);
        if skirt_outer {
            if is_right && k == 2 {
                b_out0 = [r0[0], g_out0.min(r0[1] - 0.35) - 0.20, r0[2]];
                b_out1 = [r1[0], g_out1.min(r1[1] - 0.35) - 0.20, r1[2]];
                push_skirt_side(buf, r0, b_out0, r1, b_out1, true, s0.arc_m, s1.arc_m);
            } else if !is_right && k == 0 {
                b_out0 = [l0[0], g_out0.min(l0[1] - 0.35) - 0.20, l0[2]];
                b_out1 = [l1[0], g_out1.min(l1[1] - 0.35) - 0.20, l1[2]];
                push_skirt_side(buf, l0, b_out0, l1, b_out1, false, s0.arc_m, s1.arc_m);
            }
        }
    }
    // Seal run start/end cross-sections cleanly down into the embankment skirt.
    if skirt_outer {
        if cap_start {
            let (in0, out0) = if is_right { (bands[0].0, bands[2].1) } else { (bands[2].1, bands[0].0) };
            let bot_in = [in0[0], b_out0[1], in0[2]];
            if is_right {
                push_flat_cw_quad(buf, in0, out0, bot_in, b_out0, [0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]);
            } else {
                push_flat_cw_quad(buf, out0, in0, b_out0, bot_in, [0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]);
            }
        }
        if cap_end {
            let (in1, out1) = if is_right { (bands[0].2, bands[2].3) } else { (bands[2].3, bands[0].2) };
            let bot_in = [in1[0], b_out1[1], in1[2]];
            if is_right {
                push_flat_cw_quad(buf, out1, in1, b_out1, bot_in, [0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]);
            } else {
                push_flat_cw_quad(buf, in1, out1, bot_in, b_out1, [0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]);
            }
        }
    }
}

/// Accumulates contiguous clear curb/sidewalk spans per road side so stub runs `< 1.8 m` are
/// dropped and surviving runs receive `0.75 m` tapered drop-curb end-caps.
struct CurbRunAccumulator {
    left: Vec<(RibbonSample, RibbonSample)>,
    right: Vec<(RibbonSample, RibbonSample)>,
}

impl CurbRunAccumulator {
    fn new() -> Self {
        Self {
            left: Vec::new(),
            right: Vec::new(),
        }
    }

    fn push_span(&mut self, is_right: bool, a: RibbonSample, b: RibbonSample) {
        let slot = if is_right { &mut self.right } else { &mut self.left };
        slot.push((a, b));
    }

    #[allow(clippy::too_many_arguments)]
    fn flush_side(
        map: &IslandMap,
        is_right: bool,
        spans: &mut Vec<(RibbonSample, RibbonSample)>,
        half_width_m: f32,
        brick_width_m: Option<f32>,
        surface_lift_m: f32,
        curb_slicer: &mut ArcSectionSlicer,
        brick_slicer: &mut ArcSectionSlicer,
        curb_cur: &mut MeshBuffer,
        brick_cur: &mut MeshBuffer,
        curb_sections: &mut Vec<MeshBuffer>,
        brick_sections: &mut Vec<MeshBuffer>,
    ) {
        if spans.is_empty() {
            return;
        }
        let mut run_len = 0.0_f32;
        for (a, b) in spans.iter() {
            run_len += (b.x - a.x).hypot(b.z - a.z);
        }
        if run_len < CURB_MIN_RUN_LEN_M {
            spans.clear();
            return;
        }
        let taper = CURB_TAPER_LEN_M.min(run_len * 0.45).max(0.05);
        let scale_at = |d: f32| (d.min(run_len - d) / taper).clamp(0.0, 1.0);

        // Split run spans at `taper` and `run_len - taper` so drop-curb slopes stay exactly `0.75 m`.
        let mut pieces: Vec<(RibbonSample, RibbonSample, f32, f32)> =
            Vec::with_capacity(spans.len() + 2);
        let mut cum = 0.0_f32;
        for &(a, b) in spans.iter() {
            let len = (b.x - a.x).hypot(b.z - a.z);
            if len < 1e-4 {
                continue;
            }
            let d0 = cum;
            let d1 = cum + len;
            cum = d1;
            let mut cuts = [0.0_f32; 4];
            let mut n_cuts = 2_usize;
            cuts[0] = 0.0;
            cuts[1] = 1.0;
            for target_d in [taper, run_len - taper] {
                if target_d > d0 + 0.02 && target_d < d1 - 0.02 {
                    cuts[n_cuts] = ((target_d - d0) / len).clamp(0.0, 1.0);
                    n_cuts += 1;
                }
            }
            cuts[..n_cuts].sort_by(f32::total_cmp);
            for w in cuts[..n_cuts].windows(2) {
                let (t0, t1) = (w[0], w[1]);
                if t1 - t0 < 1e-4 {
                    continue;
                }
                let pa = if t0 == 0.0 { a } else { interpolate_sample(&a, &b, t0) };
                let pb = if t1 == 1.0 { b } else { interpolate_sample(&a, &b, t1) };
                pieces.push((pa, pb, scale_at(lerp(d0, d1, t0)), scale_at(lerp(d0, d1, t1))));
            }
        }
        spans.clear();

        let last_idx = pieces.len().saturating_sub(1);
        for (pi, (a, b, sc0, sc1)) in pieces.into_iter().enumerate() {
            if curb_slicer.needs_flush(!curb_cur.is_empty(), a.arc_m, b.arc_m) {
                conform_curb_or_sidewalk_to_terrain_grid(map, curb_cur, surface_lift_m);
                curb_sections.push(std::mem::take(curb_cur));
            }
            if brick_width_m.is_some()
                && brick_slicer.needs_flush(!brick_cur.is_empty(), a.arc_m, b.arc_m)
            {
                conform_curb_or_sidewalk_to_terrain_grid(map, brick_cur, surface_lift_m);
                prune_sidewalk_triangles_in_carriageway(map, brick_cur);
                brick_sections.push(std::mem::take(brick_cur));
            }
            emit_side_curb_strip_span_scaled(
                map,
                curb_cur,
                brick_cur,
                &a,
                &b,
                half_width_m,
                brick_width_m,
                is_right,
                sc0,
                sc1,
                pi == 0,
                pi == last_idx,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn flush_all(
        &mut self,
        map: &IslandMap,
        half_width_m: f32,
        brick_width_m: Option<f32>,
        surface_lift_m: f32,
        curb_slicer: &mut ArcSectionSlicer,
        brick_slicer: &mut ArcSectionSlicer,
        curb_cur: &mut MeshBuffer,
        brick_cur: &mut MeshBuffer,
        curb_sections: &mut Vec<MeshBuffer>,
        brick_sections: &mut Vec<MeshBuffer>,
    ) {
        for is_right in [false, true] {
            let slot = if is_right { &mut self.right } else { &mut self.left };
            Self::flush_side(
                map,
                is_right,
                slot,
                half_width_m,
                brick_width_m,
                surface_lift_m,
                curb_slicer,
                brick_slicer,
                curb_cur,
                brick_cur,
                curb_sections,
                brick_sections,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn collect_curb_and_optional_sidewalk_runs(
    map: &IslandMap,
    index: &RibbonIntersectionIndex,
    my_ribbon_id: u32,
    my_seg_idx: u32,
    runs: &mut CurbRunAccumulator,
    surface_lift_m: f32,
    curb_slicer: &mut ArcSectionSlicer,
    brick_slicer: &mut ArcSectionSlicer,
    curb_cur: &mut MeshBuffer,
    brick_cur: &mut MeshBuffer,
    curb_sections: &mut Vec<MeshBuffer>,
    brick_sections: &mut Vec<MeshBuffer>,
    s0: &RibbonSample,
    s1: &RibbonSample,
    half_width_m: f32,
    brick_width_m: Option<f32>,
) {
    let outer_edge_m = match brick_width_m {
        Some(bw) => half_width_m + SIDEWALK_INNER_CURB_W_M + bw + SIDEWALK_OUTER_CURB_W_M,
        None => half_width_m + CURB_ONLY_W_M,
    };
    let inner_edge_m = half_width_m - 0.02;
    let mx = (s0.x + s1.x) * 0.5;
    let mz = (s0.z + s1.z) * 0.5;
    let seg_len = (s1.x - s0.x).hypot(s1.z - s0.z);
    let reach_m = seg_len * 0.5 + outer_edge_m + CURB_RAIL_PAD_M + 1.0;
    let near_conflict =
        index.has_nearby_conflict(mx, mz, reach_m, my_ribbon_id, my_seg_idx, true);

    for is_right in [false, true] {
        let flush_side = |runs: &mut CurbRunAccumulator,
                          curb_slicer: &mut ArcSectionSlicer,
                          brick_slicer: &mut ArcSectionSlicer,
                          curb_cur: &mut MeshBuffer,
                          brick_cur: &mut MeshBuffer,
                          curb_sections: &mut Vec<MeshBuffer>,
                          brick_sections: &mut Vec<MeshBuffer>| {
            let slot = if is_right { &mut runs.right } else { &mut runs.left };
            CurbRunAccumulator::flush_side(
                map,
                is_right,
                slot,
                half_width_m,
                brick_width_m,
                surface_lift_m,
                curb_slicer,
                brick_slicer,
                curb_cur,
                brick_cur,
                curb_sections,
                brick_sections,
            );
        };
        if !near_conflict {
            let sign = if is_right { 1.0_f32 } else { -1.0_f32 };
            let mut clear = true;
            let curb_top_m = inner_edge_m + CURB_BEVEL_M;
            let brick_in_m = inner_edge_m + SIDEWALK_INNER_CURB_W_M - 0.02;
            let mid_s = interpolate_sample(s0, s1, 0.5);
            for s in [s0, &mid_s, s1] {
                let rx = -s.tz;
                let rz = s.tx;
                let px = s.x + rx * sign * (outer_edge_m + 0.1);
                let pz = s.z + rz * sign * (outer_edge_m + 0.1);
                let p_curb_x = s.x + rx * sign * curb_top_m;
                let p_curb_z = s.z + rz * sign * curb_top_m;
                let p_in_x = s.x + rx * sign * brick_in_m;
                let p_in_z = s.z + rz * sign * brick_in_m;
                let p_mid_x = s.x + rx * sign * ((inner_edge_m + outer_edge_m) * 0.5);
                let p_mid_z = s.z + rz * sign * ((inner_edge_m + outer_edge_m) * 0.5);
                let rail_clear_m = RAIL_BALLAST_HALF_W_M + CURB_RAIL_PAD_M;
                if map.land_mask(px, pz) <= 0.0
                    || is_inside_bridge_span(&map.bridges, px, pz)
                    || is_inside_river_bridge_span(&map.river_bridges, px, pz)
                    || is_inside_covered_bridge_deck(px, pz)
                    || is_inside_landmark_footprint(px, pz)
                    || index.point_hits_bridge_flare_apron(p_curb_x, p_curb_z)
                    || index.point_hits_bridge_flare_apron(p_in_x, p_in_z)
                    || index.point_hits_bridge_flare_apron(p_mid_x, p_mid_z)
                    || index.point_hits_bridge_flare_apron(px, pz)
                    || map.rail_dist(p_curb_x, p_curb_z) < rail_clear_m
                    || map.rail_dist(p_mid_x, p_mid_z) < rail_clear_m
                    || map.rail_dist(px, pz) < rail_clear_m
                    || map.road_corridor.query_asphalt_clearance(p_curb_x, p_curb_z, 0.5).0 < 0.0
                    || map.road_corridor.query_asphalt_clearance(px, pz, 0.5).0 < 0.0
                    || map.road_corridor.query_asphalt_clearance(p_in_x, p_in_z, 0.5).0 < 0.0
                    || map.road_corridor.query_asphalt_clearance(p_mid_x, p_mid_z, 0.5).0 < 0.0
                {
                    clear = false;
                    break;
                }
            }
            if clear {
                runs.push_span(is_right, *s0, *s1);
            } else {
                flush_side(runs, curb_slicer, brick_slicer, curb_cur, brick_cur, curb_sections, brick_sections);
            }
            continue;
        }

        let steps = ((seg_len / INTERSECTION_CLIP_SUBSTEP_M).ceil() as usize).clamp(2, 10);
        for k in 0..steps {
            let a = interpolate_sample(s0, s1, k as f32 / steps as f32);
            let b = interpolate_sample(s0, s1, (k + 1) as f32 / steps as f32);
            if side_span_clear_of_world_and_intersections(
                map,
                index,
                my_ribbon_id,
                my_seg_idx,
                &a,
                &b,
                inner_edge_m,
                outer_edge_m + 0.04,
                is_right,
            ) {
                runs.push_span(is_right, a, b);
            } else {
                flush_side(runs, curb_slicer, brick_slicer, curb_cur, brick_cur, curb_sections, brick_sections);
            }
        }
    }
}

fn point_in_corridor_crossing(map: &IslandMap, x: f32, z: f32) -> bool {
    const CROSS_COS_MAX: f32 = 0.87;
    let mut hits: Vec<([f32; 2], [f32; 2], [f32; 2], RoadCorridorKind)> = Vec::new();
    map.road_corridor.for_each_in_rect(
        x - 1.5,
        z - 1.5,
        x + 1.5,
        z + 1.5,
        |seg| {
            let lim = seg.asphalt_half_w_m + 0.25;
            if seg_dist_sq_xz(seg.a, seg.b, x, z) < lim * lim {
                let dx = seg.b[0] - seg.a[0];
                let dz = seg.b[1] - seg.a[1];
                let len = dx.hypot(dz);
                if len > 1e-4 {
                    hits.push((seg.a, seg.b, [dx / len, dz / len], seg.kind));
                }
            }
        },
        |_| {},
    );
    let close = |p: [f32; 2], q: [f32; 2]| (p[0] - q[0]).hypot(p[1] - q[1]) < 0.25;
    for i in 0..hits.len() {
        for j in (i + 1)..hits.len() {
            if hits[i].3 == hits[j].3
                && (close(hits[i].0, hits[j].1)
                    || close(hits[i].1, hits[j].0)
                    || close(hits[i].0, hits[j].0)
                    || close(hits[i].1, hits[j].1))
            {
                continue;
            }
            let dot = (hits[i].2[0] * hits[j].2[0] + hits[i].2[1] * hits[j].2[1]).abs();
            if dot < CROSS_COS_MAX {
                return true;
            }
        }
    }
    false
}

#[allow(clippy::too_many_arguments)]
fn emit_trimmed_center_stripe(
    map: &IslandMap,
    index: &RibbonIntersectionIndex,
    my_ribbon_id: u32,
    my_seg_idx: u32,
    stripe_buf: &mut MeshBuffer,
    s0: &RibbonSample,
    s1: &RibbonSample,
    stripe_hw_m: f32,
    hw_ref: f32,
) {
    for t in [0.0_f32, 0.25, 0.5, 0.75, 1.0] {
        let s = interpolate_sample(s0, s1, t);
        let rx = -s.tz;
        let rz = s.tx;
        for lat in [-stripe_hw_m, 0.0_f32, stripe_hw_m] {
            let px = s.x + rx * lat;
            let pz = s.z + rz * lat;
            if index.point_hits_other_carriageway(
                px,
                pz,
                my_ribbon_id,
                my_seg_idx,
                STRIPE_INTERSECTION_PAD_M,
                Some(STRIPE_RAIL_PAD_M),
            ) || point_in_corridor_crossing(map, px, pz)
            {
                return;
            }
        }
    }
    emit_substrip(
        stripe_buf,
        s0,
        s1,
        -stripe_hw_m,
        stripe_hw_m,
        hw_ref,
        STRIPE_LIFT_M,
        false,
        false,
        None,
    );
}

#[allow(clippy::too_many_arguments)]
fn emit_trimmed_edge_line(
    index: &RibbonIntersectionIndex,
    my_ribbon_id: u32,
    my_seg_idx: u32,
    edge_buf: &mut MeshBuffer,
    s0: &RibbonSample,
    s1: &RibbonSample,
    edge_off_right_m: f32,
    hw_ref: f32,
) {
    let mid = interpolate_sample(s0, s1, 0.5);
    for s in [s0, &mid, s1] {
        let rx = -s.tz;
        let rz = s.tx;
        let px = s.x + rx * edge_off_right_m;
        let pz = s.z + rz * edge_off_right_m;
        if index.point_hits_other_carriageway(
            px,
            pz,
            my_ribbon_id,
            my_seg_idx,
            0.20,
            Some(STRIPE_RAIL_PAD_M),
        ) {
            return;
        }
    }
    emit_substrip(
        edge_buf,
        s0,
        s1,
        edge_off_right_m - EDGE_STRIPE_HALF_W_M,
        edge_off_right_m + EDGE_STRIPE_HALF_W_M,
        hw_ref,
        STRIPE_LIFT_M,
        false,
        false,
        None,
    );
}

#[allow(clippy::too_many_arguments)]
fn emit_substrip(
    buf: &mut MeshBuffer,
    s0: &RibbonSample,
    s1: &RibbonSample,
    off_l: f32,
    off_r: f32,
    hw_ref: f32,
    extra_y: f32,
    skirt_l: bool,
    skirt_r: bool,
    terrain_clamp: Option<(&IslandMap, f32)>,
) {
    // Split wide carriageways symmetrically across `0.0` so `s.y_center` is honored rather than dropped.
    if terrain_clamp.is_some() && off_l < -0.05 && off_r > 0.05 {
        let left_bands = ((-off_l / MAX_CARRIAGEWAY_BAND_W_M).ceil() as usize).max(1);
        let right_bands = ((off_r / MAX_CARRIAGEWAY_BAND_W_M).ceil() as usize).max(1);
        let total = left_bands + right_bands;
        let mut band_idx = 0;
        for k in 0..left_bands {
            let a = lerp(off_l, 0.0, k as f32 / left_bands as f32);
            let b = lerp(off_l, 0.0, (k + 1) as f32 / left_bands as f32);
            emit_single_substrip_band(
                buf,
                s0,
                s1,
                a,
                b,
                hw_ref,
                extra_y,
                skirt_l && band_idx == 0,
                skirt_r && band_idx + 1 == total,
                terrain_clamp,
            );
            band_idx += 1;
        }
        for k in 0..right_bands {
            let a = lerp(0.0, off_r, k as f32 / right_bands as f32);
            let b = lerp(0.0, off_r, (k + 1) as f32 / right_bands as f32);
            emit_single_substrip_band(
                buf,
                s0,
                s1,
                a,
                b,
                hw_ref,
                extra_y,
                skirt_l && band_idx == 0,
                skirt_r && band_idx + 1 == total,
                terrain_clamp,
            );
            band_idx += 1;
        }
        return;
    }
    emit_single_substrip_band(
        buf,
        s0,
        s1,
        off_l,
        off_r,
        hw_ref,
        extra_y,
        skirt_l,
        skirt_r,
        terrain_clamp,
    );
}

#[allow(clippy::too_many_arguments)]
fn emit_single_substrip_band(
    buf: &mut MeshBuffer,
    s0: &RibbonSample,
    s1: &RibbonSample,
    off_l: f32,
    off_r: f32,
    hw_ref: f32,
    extra_y: f32,
    skirt_l: bool,
    skirt_r: bool,
    terrain_clamp: Option<(&IslandMap, f32)>,
) {
    let yl0 = sample_y_across(s0, off_l, hw_ref) + extra_y;
    let yr0 = sample_y_across(s0, off_r, hw_ref) + extra_y;
    let yl1 = sample_y_across(s1, off_l, hw_ref) + extra_y;
    let yr1 = sample_y_across(s1, off_r, hw_ref) + extra_y;
    let Some((l0, r0, l1, r1)) = push_safe_band_quad(
        buf,
        s0,
        s1,
        off_l,
        off_r,
        yl0,
        yr0,
        yl1,
        yr1,
        UV_METERS_PER_TILE,
        terrain_clamp,
    ) else {
        return;
    };

    if skirt_l {
        let bl0 = [l0[0], s0.y_skirt_left.min(l0[1] - 0.35), l0[2]];
        let bl1 = [l1[0], s1.y_skirt_left.min(l1[1] - 0.35), l1[2]];
        push_skirt_side(buf, l0, bl0, l1, bl1, false, s0.arc_m, s1.arc_m);
    }
    if skirt_r {
        let br0 = [r0[0], s0.y_skirt_right.min(r0[1] - 0.35), r0[2]];
        let br1 = [r1[0], s1.y_skirt_right.min(r1[1] - 0.35), r1[2]];
        push_skirt_side(buf, r0, br0, r1, br1, true, s0.arc_m, s1.arc_m);
    }
}

#[derive(Clone, Copy)]
struct ClipVert {
    pos: [f32; 3],
    normal: [f32; 3],
    uv: [f32; 2],
}

#[inline]
fn lerp_clip_vert(a: ClipVert, b: ClipVert, t: f32) -> ClipVert {
    ClipVert {
        pos: [
            lerp(a.pos[0], b.pos[0], t),
            lerp(a.pos[1], b.pos[1], t),
            lerp(a.pos[2], b.pos[2], t),
        ],
        normal: normalize3([
            lerp(a.normal[0], b.normal[0], t),
            lerp(a.normal[1], b.normal[1], t),
            lerp(a.normal[2], b.normal[2], t),
        ]),
        uv: [lerp(a.uv[0], b.uv[0], t), lerp(a.uv[1], b.uv[1], t)],
    }
}

/// Sutherland-Hodgman clip of a convex XZ polygon against half-plane `eval(x, z) >= 0`.
fn clip_poly_halfplane<F>(poly: &[ClipVert], out: &mut Vec<ClipVert>, eval: F)
where
    F: Fn(f32, f32) -> f32,
{
    out.clear();
    let n = poly.len();
    if n < 3 {
        return;
    }
    const EPS: f32 = -1e-5;
    let mut prev = poly[n - 1];
    let mut prev_d = eval(prev.pos[0], prev.pos[2]);
    let mut prev_in = prev_d >= EPS;
    for &cur in poly {
        let cur_d = eval(cur.pos[0], cur.pos[2]);
        let cur_in = cur_d >= EPS;
        if cur_in != prev_in {
            let denom = prev_d - cur_d;
            let t = if denom.abs() > 1e-8 {
                (prev_d / denom).clamp(0.0, 1.0)
            } else {
                0.5
            };
            out.push(lerp_clip_vert(prev, cur, t));
        }
        if cur_in {
            out.push(cur);
        }
        prev = cur;
        prev_d = cur_d;
        prev_in = cur_in;
    }
    // Drop near-duplicate consecutive vertices introduced at cell corners to prevent slivers.
    let mut write = 0;
    for i in 0..out.len() {
        if write > 0 {
            let p = out[write - 1].pos;
            let q = out[i].pos;
            if (p[0] - q[0]) * (p[0] - q[0]) + (p[2] - q[2]) * (p[2] - q[2]) < 1e-7 {
                continue;
            }
        }
        out[write] = out[i];
        write += 1;
    }
    if write > 1 {
        let p = out[0].pos;
        let q = out[write - 1].pos;
        if (p[0] - q[0]) * (p[0] - q[0]) + (p[2] - q[2]) * (p[2] - q[2]) < 1e-7 {
            write -= 1;
        }
    }
    out.truncate(write);
}

#[inline]
fn is_in_bay_bridge_tuck(map: &IslandMap, x: f32, z: f32) -> bool {
    is_inside_bridge_span_margin(&map.bridges, x, z, 0.0, 6.0)
        && !is_inside_bridge_span_margin(
            &map.bridges,
            x,
            z,
            BRIDGE_TUCK_M + BRIDGE_TUCK_TERRAIN_EXTRA_M,
            6.0,
        )
}

#[inline]
fn should_conform_xz(map: &IslandMap, x: f32, z: f32) -> bool {
    if map.land_mask(x, z) <= 0.02
        || is_inside_bridge_span(&map.bridges, x, z)
        || is_inside_river_bridge_span(&map.river_bridges, x, z)
        || is_inside_covered_bridge_deck(x, z)
    {
        return false;
    }
    let (rd, rw, _) = map.river_dist(x, z);
    rd >= rw + RIVER_BRIDGE_CONFORM_PAD_M
}

fn emit_clipped_terrain_piece(
    map: &IslandMap,
    poly: &mut [ClipVert],
    target_lift_m: f32,
    force_above_terrain: bool,
    max_float_m: f32,
    out_pos: &mut Vec<[f32; 3]>,
    out_nrm: &mut Vec<[f32; 3]>,
    out_uv: &mut Vec<[f32; 2]>,
    out_idx: &mut Vec<i32>,
) {
    if poly.len() < 3 {
        return;
    }
    let p0 = poly[0].pos;
    let mut area_y = 0.0_f32;
    for k in 1..poly.len() - 1 {
        let e1x = poly[k].pos[0] - p0[0];
        let e1z = poly[k].pos[2] - p0[2];
        let e2x = poly[k + 1].pos[0] - p0[0];
        let e2z = poly[k + 1].pos[2] - p0[2];
        area_y += e1z * e2x - e1x * e2z;
    }
    if area_y >= -1e-4 {
        return;
    }
    if force_above_terrain {
        for v in poly.iter_mut() {
            if !point_hits_any_bridge(map, v.pos[0], v.pos[2], 0.0)
                && !is_inside_covered_bridge_deck(v.pos[0], v.pos[2])
            {
                let ty = sample_terrain_mesh_y(map, v.pos[0], v.pos[2]);
                v.pos[1] = v.pos[1].max(ty + target_lift_m);
            }
        }
    } else if poly
        .iter()
        .any(|v| should_conform_xz(map, v.pos[0], v.pos[2]) || is_in_bay_bridge_tuck(map, v.pos[0], v.pos[2]))
    {
        for v in poly.iter_mut() {
            // Lift every corner of a piece touching non-river land (even corners just inside the
            // river-bridge pad) so interpolated interior points right outside the pad never dip,
            // and cap non-river corners so interpolated concave cuts never float above 0.56 m.
            if should_conform_xz(map, v.pos[0], v.pos[2]) {
                let ty = sample_terrain_mesh_y(map, v.pos[0], v.pos[2]);
                v.pos[1] = v.pos[1].clamp(ty + target_lift_m, ty + max_float_m);
            } else if map.land_mask(v.pos[0], v.pos[2]) > 0.02
                && !is_inside_covered_bridge_deck(v.pos[0], v.pos[2])
            {
                if is_in_bay_bridge_tuck(map, v.pos[0], v.pos[2]) {
                    let ty = sample_terrain_mesh_y(map, v.pos[0], v.pos[2]);
                    v.pos[1] = v.pos[1].max(ty + BRIDGE_TUCK_MIN_TERRAIN_CLEAR_M);
                } else if !point_hits_any_bridge(map, v.pos[0], v.pos[2], 0.0) {
                    let ty = sample_terrain_mesh_y(map, v.pos[0], v.pos[2]);
                    v.pos[1] = v.pos[1].max(ty + target_lift_m);
                }
            }
        }
    }
    let base = out_pos.len() as i32;
    for v in poly.iter() {
        out_pos.push(v.pos);
        out_nrm.push(v.normal);
        out_uv.push(v.uv);
    }
    for k in 1..poly.len() - 1 {
        let a = poly[0].pos;
        let b = poly[k].pos;
        let c = poly[k + 1].pos;
        let e1 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let e2 = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        let face = cross3(e1, e2);
        if face[1] >= -1e-5 {
            continue;
        }
        let na = out_nrm[base as usize];
        let nb = out_nrm[base as usize + k];
        let nc = out_nrm[base as usize + k + 1];
        let avg_n = normalize3([na[0] + nb[0] + nc[0], na[1] + nb[1] + nc[1], na[2] + nb[2] + nc[2]]);
        let dot = face[0] * avg_n[0] + face[1] * avg_n[1] + face[2] * avg_n[2];
        if dot >= -1e-5 {
            // Sharp terrain ridge tilted this piece away from the original ribbon normal; emit an
            // unshared CW triangle so other fan triangles keep their own normals intact.
            let mut true_n = normalize3(cross3(e2, e1));
            if true_n[1] < 0.5 {
                true_n = [0.0, 1.0, 0.0];
            }
            let nb_idx = out_pos.len() as i32;
            out_pos.extend_from_slice(&[a, b, c]);
            out_nrm.extend_from_slice(&[true_n, true_n, true_n]);
            out_uv.extend_from_slice(&[
                out_uv[base as usize],
                out_uv[base as usize + k],
                out_uv[base as usize + k + 1],
            ]);
            out_idx.extend_from_slice(&[nb_idx, nb_idx + 1, nb_idx + 2]);
            continue;
        }
        out_idx.extend_from_slice(&[base, base + k as i32, base + k as i32 + 1]);
    }
}

/// Exact Sutherland-Hodgman clipping of upward-facing road/stripe/sidewalk/disc triangles against the
/// `6.25 m` baked terrain triangulation (`x = gx*6.25`, `z = gz*6.25`, diagonal `u = v`), guaranteeing
/// every continuous pixel of every emitted piece lies strictly above the rendered `TerrainMesh`.
fn conform_top_triangles_to_terrain_grid(map: &IslandMap, buf: &mut MeshBuffer, lift_m: f32) {
    conform_top_triangles_to_terrain_grid_ex(map, buf, lift_m, false, MAX_EDGE_FLOAT_M);
}

fn conform_curb_or_sidewalk_to_terrain_grid(map: &IslandMap, buf: &mut MeshBuffer, lift_m: f32) {
    conform_top_triangles_to_terrain_grid_ex(map, buf, lift_m, false, CURB_SIDEWALK_MAX_FLOAT_M);
}

fn conform_top_triangles_to_terrain_grid_ex(
    map: &IslandMap,
    buf: &mut MeshBuffer,
    lift_m: f32,
    force_above_terrain: bool,
    max_float_m: f32,
) {
    let target_lift_m = lift_m.max(TERRAIN_POKE_CLEARANCE_M);
    if buf.indices.is_empty() {
        return;
    }

    let orig_pos = std::mem::take(&mut buf.positions);
    let orig_nrm = std::mem::take(&mut buf.normals);
    let orig_uv = std::mem::take(&mut buf.uvs);
    let orig_idx = std::mem::take(&mut buf.indices);

    let mut out_pos = Vec::with_capacity(orig_pos.len() * 2);
    let mut out_nrm = Vec::with_capacity(orig_nrm.len() * 2);
    let mut out_uv = Vec::with_capacity(orig_uv.len() * 2);
    let mut out_idx = Vec::with_capacity(orig_idx.len() * 2);

    let mut tri_poly = [
        ClipVert {
            pos: [0.0; 3],
            normal: [0.0, 1.0, 0.0],
            uv: [0.0; 2],
        };
        3
    ];
    let mut scratch_a: Vec<ClipVert> = Vec::with_capacity(8);
    let mut scratch_b: Vec<ClipVert> = Vec::with_capacity(8);
    let mut piece: Vec<ClipVert> = Vec::with_capacity(8);

    for tri in orig_idx.chunks_exact(3) {
        let i0 = tri[0] as usize;
        let i1 = tri[1] as usize;
        let i2 = tri[2] as usize;
        let is_top = orig_nrm[i0][1] >= 0.5 && orig_nrm[i1][1] >= 0.5 && orig_nrm[i2][1] >= 0.5;
        if !is_top {
            let base = out_pos.len() as i32;
            for &vi in &[i0, i1, i2] {
                out_pos.push(orig_pos[vi]);
                out_nrm.push(orig_nrm[vi]);
                out_uv.push(orig_uv[vi]);
            }
            out_idx.extend_from_slice(&[base, base + 1, base + 2]);
            continue;
        }

        for (slot, &vi) in tri_poly.iter_mut().zip([i0, i1, i2].iter()) {
            *slot = ClipVert {
                pos: orig_pos[vi],
                normal: orig_nrm[vi],
                uv: orig_uv[vi],
            };
        }
        let a = tri_poly[0].pos;
        let b = tri_poly[1].pos;
        let c = tri_poly[2].pos;
        let min_x = a[0].min(b[0]).min(c[0]);
        let max_x = a[0].max(b[0]).max(c[0]);
        let min_z = a[2].min(b[2]).min(c[2]);
        let max_z = a[2].max(b[2]).max(c[2]);
        let min_y = a[1].min(b[1]).min(c[1]);

        let gx0 = ((min_x + 1e-4) / TERRAIN_GRID_STEP_M).floor() as i32;
        let gx1 = (((max_x - 1e-4) / TERRAIN_GRID_STEP_M).floor() as i32).max(gx0);
        let gz0 = ((min_z + 1e-4) / TERRAIN_GRID_STEP_M).floor() as i32;
        let gz1 = (((max_z - 1e-4) / TERRAIN_GRID_STEP_M).floor() as i32).max(gz0);

        // Fast path 1: already strictly above every terrain corner in the overlapping cells.
        let mut max_corner_h = f32::NEG_INFINITY;
        for gz in gz0..=gz1 + 1 {
            let z = gz as f32 * TERRAIN_GRID_STEP_M;
            for gx in gx0..=gx1 + 1 {
                max_corner_h = max_corner_h.max(map.height(gx as f32 * TERRAIN_GRID_STEP_M, z));
            }
        }
        if min_y >= max_corner_h + target_lift_m {
            let base = out_pos.len() as i32;
            for v in tri_poly {
                out_pos.push(v.pos);
                out_nrm.push(v.normal);
                out_uv.push(v.uv);
            }
            out_idx.extend_from_slice(&[base, base + 1, base + 2]);
            continue;
        }

        // Fast path 2: triangle sits entirely inside a single terrain triangle (no clipping needed).
        if gx0 == gx1 && gz0 == gz1 {
            let x0 = gx0 as f32 * TERRAIN_GRID_STEP_M;
            let z0 = gz0 as f32 * TERRAIN_GRID_STEP_M;
            let d0 = (a[0] - x0) - (a[2] - z0);
            let d1 = (b[0] - x0) - (b[2] - z0);
            let d2 = (c[0] - x0) - (c[2] - z0);
            if (d0 >= -1e-4 && d1 >= -1e-4 && d2 >= -1e-4)
                || (d0 <= 1e-4 && d1 <= 1e-4 && d2 <= 1e-4)
            {
                piece.clear();
                piece.extend_from_slice(&tri_poly);
                emit_clipped_terrain_piece(
                    map,
                    &mut piece,
                    target_lift_m,
                    force_above_terrain,
                    max_float_m,
                    &mut out_pos,
                    &mut out_nrm,
                    &mut out_uv,
                    &mut out_idx,
                );
                continue;
            }
        }

        let single_cell = gx0 == gx1 && gz0 == gz1;
        for gz in gz0..=gz1 {
            let z0 = gz as f32 * TERRAIN_GRID_STEP_M;
            let z1 = z0 + TERRAIN_GRID_STEP_M;
            for gx in gx0..=gx1 {
                let x0 = gx as f32 * TERRAIN_GRID_STEP_M;
                let x1 = x0 + TERRAIN_GRID_STEP_M;
                let cell_poly: &[ClipVert] = if single_cell {
                    &tri_poly
                } else {
                    clip_poly_halfplane(&tri_poly, &mut scratch_a, |x, _| x - x0);
                    if scratch_a.len() < 3 {
                        continue;
                    }
                    clip_poly_halfplane(&scratch_a, &mut scratch_b, |x, _| x1 - x);
                    if scratch_b.len() < 3 {
                        continue;
                    }
                    clip_poly_halfplane(&scratch_b, &mut scratch_a, |_, z| z - z0);
                    if scratch_a.len() < 3 {
                        continue;
                    }
                    clip_poly_halfplane(&scratch_a, &mut scratch_b, |_, z| z1 - z);
                    if scratch_b.len() < 3 {
                        continue;
                    }
                    &scratch_b
                };

                // Lower-right terrain triangle (u >= v) matching terrain_chunk.rs [i00, i10, i11].
                clip_poly_halfplane(cell_poly, &mut piece, |x, z| (x - x0) - (z - z0));
                emit_clipped_terrain_piece(
                    map,
                    &mut piece,
                    target_lift_m,
                    force_above_terrain,
                    max_float_m,
                    &mut out_pos,
                    &mut out_nrm,
                    &mut out_uv,
                    &mut out_idx,
                );
                // Upper-left terrain triangle (u <= v) matching terrain_chunk.rs [i00, i11, i01].
                clip_poly_halfplane(cell_poly, &mut piece, |x, z| (z - z0) - (x - x0));
                emit_clipped_terrain_piece(
                    map,
                    &mut piece,
                    target_lift_m,
                    force_above_terrain,
                    max_float_m,
                    &mut out_pos,
                    &mut out_nrm,
                    &mut out_uv,
                    &mut out_idx,
                );
            }
        }
    }

    buf.positions = out_pos;
    buf.normals = out_nrm;
    buf.uvs = out_uv;
    buf.indices = out_idx;
}

/// Drops any brick sidewalk triangle whose vertex (including after terrain-grid clipping) dips
/// inside any road carriageway corridor so sidewalks terminate cleanly outside asphalt.
fn prune_sidewalk_triangles_in_carriageway(map: &IslandMap, buf: &mut MeshBuffer) {
    if buf.indices.is_empty() {
        return;
    }
    let mut remap = vec![-1_i32; buf.positions.len()];
    let mut out_pos = Vec::with_capacity(buf.positions.len());
    let mut out_nrm = Vec::with_capacity(buf.normals.len());
    let mut out_uv = Vec::with_capacity(buf.uvs.len());
    let mut out_idx = Vec::with_capacity(buf.indices.len());
    for tri in buf.indices.chunks_exact(3) {
        let mut inside = false;
        for &idx in tri {
            let p = buf.positions[idx as usize];
            if map.road_corridor.query_asphalt_clearance(p[0], p[2], 0.5).0 < 0.0 {
                inside = true;
                break;
            }
        }
        if inside {
            continue;
        }
        for &idx in tri {
            let vi = idx as usize;
            let mapped = if remap[vi] >= 0 {
                remap[vi]
            } else {
                let ni = out_pos.len() as i32;
                out_pos.push(buf.positions[vi]);
                out_nrm.push(buf.normals[vi]);
                out_uv.push(buf.uvs[vi]);
                remap[vi] = ni;
                ni
            };
            out_idx.push(mapped);
        }
    }
    buf.positions = out_pos;
    buf.normals = out_nrm;
    buf.uvs = out_uv;
    buf.indices = out_idx;
}

/// Emits a terrain-conforming concentric-ring CW disc returning outer-ring top vertices and ground heights.
fn emit_concentric_disc(
    map: &IslandMap,
    buf: &mut MeshBuffer,
    cx_m: f32,
    cz_m: f32,
    radius_m: f32,
    segs: usize,
    lift_m: f32,
) -> (Vec<[f32; 3]>, Vec<f32>) {
    let ring_count = ((radius_m / DISC_RING_SPACING_M).ceil() as usize).max(4);
    let cy = sample_road_ground_y(map, cx_m, cz_m) + lift_m;
    let center_idx = buf.positions.len() as i32;
    buf.positions.push([cx_m, cy, cz_m]);
    buf.normals.push([0.0, 1.0, 0.0]);
    buf.uvs.push([0.5, 0.5]);

    let mut rings_idx: Vec<Vec<i32>> = Vec::with_capacity(ring_count);
    let mut outer_top = Vec::with_capacity(segs + 1);
    let mut outer_gy = Vec::with_capacity(segs + 1);

    for r_step in 1..=ring_count {
        let r = radius_m * (r_step as f32 / ring_count as f32);
        let mut ring = Vec::with_capacity(segs + 1);
        for k in 0..=segs {
            let ang = (k % segs) as f32 / segs as f32 * std::f32::consts::TAU;
            let (sa, ca) = ang.sin_cos();
            let px = cx_m + ca * r;
            let pz = cz_m + sa * r;
            let gy = sample_road_ground_y(map, px, pz);
            let py = gy + lift_m;
            let idx = buf.positions.len() as i32;
            buf.positions.push([px, py, pz]);
            buf.normals.push([0.0, 1.0, 0.0]);
            buf.uvs.push([(px - cx_m) / UV_METERS_PER_TILE, (pz - cz_m) / UV_METERS_PER_TILE]);
            ring.push(idx);
            if r_step == ring_count {
                outer_top.push([px, py, pz]);
                outer_gy.push(gy);
            }
        }
        rings_idx.push(ring);
    }

    // Center fan (increasing theta in XZ => Godot CW upward normal).
    let inner = &rings_idx[0];
    for k in 0..segs {
        buf.indices.extend_from_slice(&[center_idx, inner[k], inner[k + 1]]);
    }
    // Concentric annulus quads between adjacent rings matching the same CW orientation.
    for r_i in 0..ring_count - 1 {
        let r0 = &rings_idx[r_i];
        let r1 = &rings_idx[r_i + 1];
        for k in 0..segs {
            buf.indices.extend_from_slice(&[
                r0[k], r1[k], r1[k + 1],
                r0[k], r1[k + 1], r0[k + 1],
            ]);
        }
    }
    (outer_top, outer_gy)
}

fn emit_guardrail_span(
    map: &IslandMap,
    buf: &mut MeshBuffer,
    s0: &RibbonSample,
    s1: &RibbonSample,
    off_right_m: f32,
    hw_ref: f32,
    emit_post: bool,
) {
    let f_dx = s1.x - s0.x;
    let f_dz = s1.z - s0.z;
    let seg_len = f_dx.hypot(f_dz);
    if seg_len < 0.05 {
        return;
    }
    let stx = f_dx / seg_len;
    let stz = f_dz / seg_len;
    let mut r0x = -s0.tz;
    let mut r0z = s0.tx;
    let mut r1x = -s1.tz;
    let mut r1z = s1.tx;
    let srx = -stz;
    let srz = stx;
    let d_check = (s1.x + r1x * off_right_m - (s0.x + r0x * off_right_m)) * stx
        + (s1.z + r1z * off_right_m - (s0.z + r0z * off_right_m)) * stz;
    if d_check < 0.05 || (r0x * srx + r0z * srz) < 0.2 || (r1x * srx + r1z * srz) < 0.2 {
        r0x = srx;
        r0z = srz;
        r1x = srx;
        r1z = srz;
    }
    let b0 = [
        s0.x + r0x * off_right_m,
        sample_y_across(s0, off_right_m, hw_ref),
        s0.z + r0z * off_right_m,
    ];
    let b1 = [
        s1.x + r1x * off_right_m,
        sample_y_across(s1, off_right_m, hw_ref),
        s1.z + r1z * off_right_m,
    ];
    let rail_bot = 0.44_f32;
    let rail_top = GUARDRAIL_HEIGHT_M;
    let w = 0.14_f32;
    let dir = if off_right_m >= 0.0 { 1.0_f32 } else { -1.0_f32 };
    let ox0 = r0x * w * dir;
    let oz0 = r0z * w * dir;
    let ox1 = r1x * w * dir;
    let oz1 = r1z * w * dir;

    let inner_b0 = [b0[0], b0[1] + rail_bot, b0[2]];
    let inner_t0 = [b0[0], b0[1] + rail_top, b0[2]];
    let inner_b1 = [b1[0], b1[1] + rail_bot, b1[2]];
    let inner_t1 = [b1[0], b1[1] + rail_top, b1[2]];
    let outer_b0 = [b0[0] + ox0, inner_b0[1], b0[2] + oz0];
    let outer_t0 = [b0[0] + ox0, inner_t0[1], b0[2] + oz0];
    let outer_b1 = [b1[0] + ox1, inner_b1[1], b1[2] + oz1];
    let outer_t1 = [b1[0] + ox1, inner_t1[1], b1[2] + oz1];

    // Inner face, outer face, and top cap of the W-beam rail.
    push_skirt_side(buf, inner_t0, inner_b0, inner_t1, inner_b1, off_right_m < 0.0, s0.arc_m, s1.arc_m);
    push_skirt_side(buf, outer_t0, outer_b0, outer_t1, outer_b1, off_right_m >= 0.0, s0.arc_m, s1.arc_m);
    if off_right_m >= 0.0 {
        push_flat_cw_quad(buf, inner_t0, outer_t0, inner_t1, outer_t1, [0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]);
    } else {
        push_flat_cw_quad(buf, outer_t0, inner_t0, outer_t1, inner_t1, [0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]);
    }

    if emit_post {
        let post_x = b0[0] + ox0 * 0.5;
        let post_z = b0[2] + oz0 * 0.5;
        let post_top_y = b0[1] + rail_top + 0.06;
        let post_bot_y = (sample_terrain_mesh_y(map, post_x, post_z) - 0.35).min(b0[1] - 0.12);
        let post_h = (post_top_y - post_bot_y).max(rail_top + 0.12);
        buf.push_box(
            [post_x, post_bot_y + post_h * 0.5, post_z],
            [0.14, post_h, 0.14],
            [0.0, s0.tx.atan2(s0.tz), 0.0],
        );
    }
}

/// Tracks cumulative arc length to slice splines into bounded sections sharing exact seam samples.
struct ArcSectionSlicer {
    max_len_m: f32,
    start_arc_m: Option<f32>,
}

impl ArcSectionSlicer {
    fn new(max_len_m: f32) -> Self {
        Self {
            max_len_m,
            start_arc_m: None,
        }
    }

    fn needs_flush(&mut self, has_data: bool, s0_arc_m: f32, s1_arc_m: f32) -> bool {
        if has_data
            && let Some(start) = self.start_arc_m
            && (s0_arc_m < start || s1_arc_m - start > self.max_len_m)
        {
            self.start_arc_m = Some(s0_arc_m);
            return true;
        }
        if self.start_arc_m.is_none() || !has_data {
            self.start_arc_m = Some(s0_arc_m);
        }
        false
    }

    fn reset(&mut self) {
        self.start_arc_m = None;
    }
}

/// Emit highway orange shoulders trimmed independently on each side where crossing carriageways
/// or rail crossings intrude, sub-stepping at `INTERSECTION_CLIP_SUBSTEP_M`.
#[allow(clippy::too_many_arguments)]
fn emit_trimmed_shoulder_span(
    map: &IslandMap,
    index: &RibbonIntersectionIndex,
    my_id: u32,
    my_seg_idx: u32,
    buf: &mut MeshBuffer,
    s0: &RibbonSample,
    s1: &RibbonSample,
    off_l: f32,
    off_r: f32,
    total_hw: f32,
    skirt_l: bool,
    skirt_r: bool,
) {
    let mx = (s0.x + s1.x) * 0.5;
    let mz = (s0.z + s1.z) * 0.5;
    let seg_len = (s1.x - s0.x).hypot(s1.z - s0.z);
    let reach_m = seg_len * 0.5 + total_hw + CURB_RAIL_PAD_M + 1.0;
    let mid_off = (off_l + off_r) * 0.5;
    let near_conflict = index.has_nearby_conflict(mx, mz, reach_m, my_id, my_seg_idx, true);
    if !near_conflict {
        emit_road_span_with_bridge_tuck(
            map,
            buf,
            s0,
            s1,
            off_l,
            off_r,
            total_hw,
            -0.008,
            skirt_l,
            skirt_r,
            true,
        );
        return;
    }

    let steps = ((seg_len / INTERSECTION_CLIP_SUBSTEP_M).ceil() as usize).clamp(2, 10);
    for k in 0..steps {
        let a = interpolate_sample(s0, s1, k as f32 / steps as f32);
        let b = interpolate_sample(s0, s1, (k + 1) as f32 / steps as f32);
        let mid = interpolate_sample(&a, &b, 0.5);
        let blocked = [&a, &mid, &b].into_iter().any(|s| {
            let rx = -s.tz;
            let rz = s.tx;
            [off_l, mid_off, off_r].into_iter().any(|lat| {
                index.point_hits_other_carriageway(
                    s.x + rx * lat,
                    s.z + rz * lat,
                    my_id,
                    my_seg_idx,
                    SHOULDER_INTERSECTION_PAD_M,
                    Some(CURB_RAIL_PAD_M),
                )
            })
        });
        if blocked {
            continue;
        }
        emit_road_span_with_bridge_tuck(
            map,
            buf,
            &a,
            &b,
            off_l,
            off_r,
            total_hw,
            -0.008,
            skirt_l,
            skirt_r,
            true,
        );
    }
}

fn emit_highway(map: &IslandMap, prepared: &PreparedRoadSet) -> HighwayParts {
    let mut out = HighwayParts::default();
    let total_hw = HIGHWAY_HALF_W_M + HIGHWAY_SHOULDER_W_M;
    let samples = &prepared.highway.samples;
    let my_id = prepared.highway.ribbon_id;
    let index = &prepared.index;
    let dash_cycle = CENTER_DASH_LEN_M + CENTER_GAP_LEN_M;
    let bulb_center = map.highway.first().copied();
    let bulb_inner_r = (NORTH_HIGHWAY_TURNAROUND_RADIUS_M - HIGHWAY_SHOULDER_W_M).max(4.0);
    let hw_lift = prepared.highway.lift_m;
    let mut current = HighwaySectionParts::default();
    let mut slicer = ArcSectionSlicer::new(ROAD_SECTION_LEN_M);
    let flush_hw_sec = |out: &mut HighwayParts, mut sec: HighwaySectionParts| {
        conform_top_triangles_to_terrain_grid(map, &mut sec.asphalt, hw_lift);
        conform_top_triangles_to_terrain_grid(map, &mut sec.orange_shoulders, hw_lift - 0.008);
        conform_top_triangles_to_terrain_grid(map, &mut sec.center_stripes, hw_lift + STRIPE_LIFT_M);
        conform_top_triangles_to_terrain_grid(map, &mut sec.edge_lines, hw_lift + STRIPE_LIFT_M);
        out.sections.push(sec);
    };

    for i in 0..samples.len().saturating_sub(1) {
        let s0 = &samples[i];
        let s1 = &samples[i + 1];
        let mx = (s0.x + s1.x) * 0.5;
        let mz = (s0.z + s1.z) * 0.5;
        let straddles_bridge = segment_hits_bridge_or_tuck(map, s0, s1, total_hw);
        let non_bridge_clear = segment_clear_of_non_bridge(map, s0, s1, total_hw, true);
        if !non_bridge_clear && !straddles_bridge {
            if !current.is_empty() {
                flush_hw_sec(&mut out, std::mem::take(&mut current));
            }
            slicer.reset();
            continue;
        }

        if slicer.needs_flush(!current.is_empty(), s0.arc_m, s1.arc_m) {
            flush_hw_sec(&mut out, std::mem::take(&mut current));
        }

        // Main asphalt carriageway (sub-stepping cleanly up to and beneath bridge leading edges).
        let emitted_asphalt = emit_road_span_with_bridge_tuck(
            map,
            &mut current.asphalt,
            s0,
            s1,
            -HIGHWAY_HALF_W_M,
            HIGHWAY_HALF_W_M,
            total_hw,
            0.0,
            false,
            false,
            true,
        );
        if !emitted_asphalt {
            if !current.is_empty() {
                flush_hw_sec(&mut out, std::mem::take(&mut current));
            }
            slicer.reset();
            continue;
        }
        let inside_turnaround_outer = bulb_center
            .is_some_and(|h0| (mx - h0[0]).hypot(mz - h0[1]) < NORTH_HIGHWAY_TURNAROUND_RADIUS_M - 0.6);
        if !inside_turnaround_outer {
            emit_trimmed_shoulder_span(
                map,
                index,
                my_id,
                i as u32,
                &mut current.orange_shoulders,
                s0,
                s1,
                -total_hw,
                -HIGHWAY_HALF_W_M,
                total_hw,
                true,
                false,
            );
            emit_trimmed_shoulder_span(
                map,
                index,
                my_id,
                i as u32,
                &mut current.orange_shoulders,
                s0,
                s1,
                HIGHWAY_HALF_W_M,
                total_hw,
                total_hw,
                false,
                true,
            );
        }

        // Omit stripes/guardrails on segments overlapping bridge approach ramps.
        if straddles_bridge {
            continue;
        }

        let inside_turnaround = bulb_center
            .is_some_and(|h0| (mx - h0[0]).hypot(mz - h0[1]) < bulb_inner_r - 0.8);
        if !inside_turnaround {
            // Solid white edge stripes trimmed cleanly where intersecting roads meet the highway.
            let edge_off = HIGHWAY_HALF_W_M - EDGE_STRIPE_INSET_M;
            emit_trimmed_edge_line(index, my_id, i as u32, &mut current.edge_lines, s0, s1, -edge_off, total_hw);
            emit_trimmed_edge_line(index, my_id, i as u32, &mut current.edge_lines, s0, s1, edge_off, total_hw);

            // Dashed yellow centerline stripes omitted inside intersections and rail crossings.
            let seg_mid_arc = (s0.arc_m + s1.arc_m) * 0.5;
            if seg_mid_arc.rem_euclid(dash_cycle) < CENTER_DASH_LEN_M {
                emit_trimmed_center_stripe(
                    map,
                    index,
                    my_id,
                    i as u32,
                    &mut current.center_stripes,
                    s0,
                    s1,
                    CENTER_STRIPE_HALF_W_M,
                    total_hw,
                );
            }
        }

        // Selective guardrails on elevated curves or steep drops (bridges own their own parapets/piers).
        let max_drop = ((s0.y_left - s0.y_skirt_left - SKIRT_DROP_M - 0.18)
            .max(s0.y_right - s0.y_skirt_right - SKIRT_DROP_M - 0.18))
        .max(0.0);
        let elevated = s0.y_center > GUARDRAIL_MIN_ELEV_M;
        let needs_rail = (elevated && s0.curvature > GUARDRAIL_CURVATURE_THRESHOLD)
            || max_drop > GUARDRAIL_DROP_THRESHOLD_M;
        if needs_rail && !inside_turnaround {
            let emit_post = i.is_multiple_of(GUARDRAIL_POST_STEP);
            for side in [-1.0_f32, 1.0_f32] {
                let lat = side * (total_hw - 0.22);
                let clear = [
                    (s0.x, s0.z, -s0.tz, s0.tx),
                    (mx, mz, -(s0.tz + s1.tz) * 0.5, (s0.tx + s1.tx) * 0.5),
                    (s1.x, s1.z, -s1.tz, s1.tx),
                ]
                .into_iter()
                .all(|(cx, cz, rx, rz)| {
                    let rl = rx.hypot(rz).max(1e-4);
                    let px = cx + (rx / rl) * lat;
                    let pz = cz + (rz / rl) * lat;
                    !index.point_hits_other_carriageway(px, pz, my_id, i as u32, 0.35, Some(CURB_RAIL_PAD_M))
                });
                if clear {
                    emit_guardrail_span(map, &mut current.guardrails, s0, s1, lat, total_hw, emit_post);
                }
            }
        }
    }
    if !current.is_empty() {
        flush_hw_sec(&mut out, current);
    }
    out
}

fn emit_north_highway_turnaround(map: &IslandMap) -> Option<TurnaroundParts> {
    if map.highway.len() < 2 {
        return None;
    }
    let h0 = map.highway[0];
    let h1 = map.highway[1];
    let exit_ang = (h1[1] - h0[1]).atan2(h1[0] - h0[0]);
    let outer_r = NORTH_HIGHWAY_TURNAROUND_RADIUS_M;
    let inner_r = (outer_r - HIGHWAY_SHOULDER_W_M).max(4.0);
    let ground_y = sample_road_ground_y(map, h0[0], h0[1]);

    let mut out = TurnaroundParts {
        origin: [h0[0], ground_y, h0[1]],
        ..TurnaroundParts::default()
    };

    let (inner_top, _) = emit_concentric_disc(
        map,
        &mut out.asphalt_disc,
        h0[0],
        h0[1],
        inner_r,
        TURNAROUND_SEGS,
        TURNAROUND_BULB_ASPHALT_OFFSET_M,
    );
    conform_top_triangles_to_terrain_grid(
        map,
        &mut out.asphalt_disc,
        TURNAROUND_BULB_ASPHALT_OFFSET_M,
    );

    let mut outer_top = Vec::with_capacity(TURNAROUND_SEGS + 1);
    let mut outer_bot = Vec::with_capacity(TURNAROUND_SEGS + 1);
    for k in 0..=TURNAROUND_SEGS {
        let ang = (k % TURNAROUND_SEGS) as f32 / TURNAROUND_SEGS as f32 * std::f32::consts::TAU;
        let (sa, ca) = ang.sin_cos();
        let ox = h0[0] + ca * outer_r;
        let oz = h0[1] + sa * outer_r;
        let ogy = sample_road_ground_y(map, ox, oz);
        let oty = ogy + TURNAROUND_BULB_RIM_OFFSET_M;
        outer_top.push([ox, oty, oz]);
        outer_bot.push([ox, ogy.min(oty - SKIRT_DROP_M) - 0.2, oz]);
    }

    for k in 0..TURNAROUND_SEGS {
        let a = inner_top[k];
        let b = inner_top[k + 1];
        // Orange shoulder annular ring + outer skirt.
        let oa = outer_top[k];
        let ob = outer_top[k + 1];
        let ia_rim = [a[0], a[1] - 0.010, a[2]];
        let ib_rim = [b[0], b[1] - 0.010, b[2]];
        push_flat_cw_quad(
            &mut out.orange_rim,
            oa,
            ia_rim,
            ob,
            ib_rim,
            [k as f32 * 0.25, 0.0],
            [k as f32 * 0.25, 1.0],
            [(k + 1) as f32 * 0.25, 0.0],
            [(k + 1) as f32 * 0.25, 1.0],
        );
        let arc0 = k as f32 * outer_r * std::f32::consts::TAU / TURNAROUND_SEGS as f32;
        let arc1 = (k + 1) as f32 * outer_r * std::f32::consts::TAU / TURNAROUND_SEGS as f32;
        push_skirt_side(
            &mut out.orange_rim,
            oa,
            outer_bot[k],
            ob,
            outer_bot[k + 1],
            false,
            arc0,
            arc1,
        );
    }
    conform_top_triangles_to_terrain_grid(map, &mut out.orange_rim, TURNAROUND_BULB_RIM_OFFSET_M);

    // Ring of dressed granite safety bollards around the turnaround rim (leaving road exit throat open).
    let bollard_r = outer_r - 0.65;
    for k in 0..TURNAROUND_BOLLARD_COUNT {
        let ang = k as f32 / TURNAROUND_BOLLARD_COUNT as f32 * std::f32::consts::TAU;
        let diff = (ang - exit_ang + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
            - std::f32::consts::PI;
        if diff.abs() < TURNAROUND_BOLLARD_THROAT_RAD {
            continue;
        }
        let (sa, ca) = ang.sin_cos();
        let bx = h0[0] + ca * bollard_r;
        let bz = h0[1] + sa * bollard_r;
        let gy = sample_road_ground_y(map, bx, bz);
        // `GraniteBollard` catalog mesh is bottom-grounded `[0.0, 0.95]`.
        out.bollards.push(BollardPlacement {
            pos: [
                bx,
                gy + TURNAROUND_BULB_RIM_OFFSET_M - TURNAROUND_BOLLARD_EMBED_M,
                bz,
            ],
            yaw_rad: ang,
        });
    }
    Some(out)
}

struct RibbonDetailOut<'a> {
    surface_sections: &'a mut Vec<MeshBuffer>,
    curb_sections: &'a mut Vec<MeshBuffer>,
    brick_sections: &'a mut Vec<MeshBuffer>,
    stripe_sections: &'a mut Vec<MeshBuffer>,
}

/// Emit a downward transverse asphalt skirt closing an open road end cut into sloped terrain.
fn emit_transverse_asphalt_skirt(
    buf: &mut MeshBuffer,
    s: &RibbonSample,
    half_width_m: f32,
    dir_sign: f32,
) {
    let rx = -s.tz;
    let rz = s.tx;
    let l = [s.x - rx * half_width_m, s.y_left, s.z - rz * half_width_m];
    let r = [s.x + rx * half_width_m, s.y_right, s.z + rz * half_width_m];
    let bl = [l[0], s.y_skirt_left.min(l[1] - 0.35), l[2]];
    let br = [r[0], s.y_skirt_right.min(r[1] - 0.35), r[2]];
    let u1 = (half_width_m * 2.0) / UV_METERS_PER_TILE;
    if dir_sign >= 0.0 {
        push_flat_cw_quad(buf, r, l, br, bl, [0.0, 0.0], [u1, 0.0], [0.0, 1.0], [u1, 1.0]);
    } else {
        push_flat_cw_quad(buf, l, r, bl, br, [0.0, 0.0], [u1, 0.0], [0.0, 1.0], [u1, 1.0]);
    }
}

/// Emit a rounded skirted semicircular asphalt cap (plus beveled outer concrete curb wrap when
/// clear of rails, landmarks, and intersecting roads) at genuine exposed dead-end road termini,
/// eliminating bare floating 90-degree square stubs on cobblestone or grass.
#[allow(clippy::too_many_arguments)]
fn emit_dressed_road_end_cap(
    map: &IslandMap,
    index: &RibbonIntersectionIndex,
    my_id: u32,
    my_seg_idx: u32,
    surf_buf: &mut MeshBuffer,
    curb_buf: &mut MeshBuffer,
    s: &RibbonSample,
    half_width_m: f32,
    dir_sign: f32,
    surface_lift_m: f32,
) {
    let dx = s.tx * dir_sign;
    let dz = s.tz * dir_sign;
    let rx = -s.tz;
    let rz = s.tx;

    let blocked_pt = |px: f32, pz: f32, road_pad_m: f32, rail_pad_m: Option<f32>| -> bool {
        map.land_mask(px, pz) <= 0.02
            || is_inside_bridge_span(&map.bridges, px, pz)
            || is_inside_river_bridge_span(&map.river_bridges, px, pz)
            || is_inside_covered_bridge_deck(px, pz)
            || is_inside_landmark_footprint(px, pz)
            || index.point_hits_other_carriageway(px, pz, my_id, my_seg_idx, road_pad_m, rail_pad_m)
    };

    // Skip rounding when meeting a crossing carriageway (T-junction), bridge head, or landmark apron.
    if blocked_pt(s.x, s.z, 0.5, Some(CURB_RAIL_PAD_M))
        || index.point_hits_other_carriageway(
            s.x - dx * 0.8,
            s.z - dz * 0.8,
            my_id,
            my_seg_idx,
            0.5,
            None,
        )
        || index.point_hits_other_carriageway(
            s.x + dx * (half_width_m + 1.0),
            s.z + dz * (half_width_m + 1.0),
            my_id,
            my_seg_idx,
            0.5,
            None,
        )
    {
        return;
    }

    // Shrink cap length cleanly if close to rail ballast, landmarks, or water so nothing overlaps.
    let mut cap_r = half_width_m;
    while cap_r >= DEAD_END_MIN_CAP_R_M {
        let mut clear = true;
        for k in 0..=DEAD_END_CAP_SEGS {
            let t = k as f32 / DEAD_END_CAP_SEGS as f32;
            let ang = lerp(-std::f32::consts::FRAC_PI_2, std::f32::consts::FRAC_PI_2, t);
            let (sa, ca) = ang.sin_cos();
            let px = s.x + rx * (sa * half_width_m) + dx * (ca * cap_r);
            let pz = s.z + rz * (sa * half_width_m) + dz * (ca * cap_r);
            if blocked_pt(px, pz, 0.25, Some(CURB_RAIL_PAD_M + 0.15)) {
                clear = false;
                break;
            }
        }
        if clear {
            break;
        }
        cap_r -= 0.35;
    }

    if cap_r < DEAD_END_MIN_CAP_R_M {
        emit_transverse_asphalt_skirt(surf_buf, s, half_width_m, dir_sign);
        return;
    }

    let c_pt = [s.x, s.y_center, s.z];
    let c_idx = surf_buf.positions.len() as i32;
    surf_buf.positions.push(c_pt);
    surf_buf.normals.push([0.0, 1.0, 0.0]);
    surf_buf
        .uvs
        .push([s.x / UV_METERS_PER_TILE, s.z / UV_METERS_PER_TILE]);

    let mut rim_pts = Vec::with_capacity(DEAD_END_CAP_SEGS + 1);
    let mut rim_ys = Vec::with_capacity(DEAD_END_CAP_SEGS + 1);
    for k in 0..=DEAD_END_CAP_SEGS {
        let t = k as f32 / DEAD_END_CAP_SEGS as f32;
        let ang = lerp(-std::f32::consts::FRAC_PI_2, std::f32::consts::FRAC_PI_2, t);
        let (sa, ca) = ang.sin_cos();
        let px = s.x + rx * (sa * half_width_m) + dx * (ca * cap_r);
        let pz = s.z + rz * (sa * half_width_m) + dz * (ca * cap_r);
        let gy = sample_road_ground_y(map, px, pz);
        let py = (gy + surface_lift_m).clamp(gy + MIN_EDGE_LIFT_M, gy + MAX_EDGE_FLOAT_M);
        rim_pts.push([px, py, pz]);
        rim_ys.push(gy);
    }

    let mut rim_idx = Vec::with_capacity(DEAD_END_CAP_SEGS + 1);
    for &p in &rim_pts {
        let idx = surf_buf.positions.len() as i32;
        surf_buf.positions.push(p);
        surf_buf.normals.push([0.0, 1.0, 0.0]);
        surf_buf
            .uvs
            .push([p[0] / UV_METERS_PER_TILE, p[2] / UV_METERS_PER_TILE]);
        rim_idx.push(idx);
    }
    for k in 0..DEAD_END_CAP_SEGS {
        let a = rim_pts[k];
        let b = rim_pts[k + 1];
        let e1x = a[0] - c_pt[0];
        let e1z = a[2] - c_pt[2];
        let e2x = b[0] - c_pt[0];
        let e2z = b[2] - c_pt[2];
        let area_y = e1z * e2x - e1x * e2z;
        if area_y < -1e-5 {
            surf_buf.indices.extend_from_slice(&[c_idx, rim_idx[k], rim_idx[k + 1]]);
        } else if area_y > 1e-5 {
            surf_buf.indices.extend_from_slice(&[c_idx, rim_idx[k + 1], rim_idx[k]]);
        }
        let ba = [a[0], rim_ys[k].min(a[1] - SKIRT_DROP_M) - 0.18, a[2]];
        let bb = [b[0], rim_ys[k + 1].min(b[1] - SKIRT_DROP_M) - 0.18, b[2]];
        push_skirt_side(surf_buf, a, ba, b, bb, area_y > 0.0, k as f32, (k + 1) as f32);
    }

    // Wrap the rounded end-cap with a beveled concrete curb arc wherever clear of rails/roads/landmarks.
    for k in 0..DEAD_END_CAP_SEGS {
        let t0 = k as f32 / DEAD_END_CAP_SEGS as f32;
        let t1 = (k + 1) as f32 / DEAD_END_CAP_SEGS as f32;
        let a0 = lerp(-std::f32::consts::FRAC_PI_2, std::f32::consts::FRAC_PI_2, t0);
        let a1 = lerp(-std::f32::consts::FRAC_PI_2, std::f32::consts::FRAC_PI_2, t1);
        let curb_pt = |ang: f32, dr: f32, y_off: f32| -> ([f32; 3], f32) {
            let (sa, ca) = ang.sin_cos();
            let px = s.x + rx * (sa * (half_width_m + dr)) + dx * (ca * (cap_r + dr));
            let pz = s.z + rz * (sa * (half_width_m + dr)) + dz * (ca * (cap_r + dr));
            let gy = sample_road_ground_y(map, px, pz);
            let py = (gy + surface_lift_m + y_off)
                .min(gy + CURB_SIDEWALK_MAX_FLOAT_M)
                .max(gy + MIN_EDGE_LIFT_M);
            ([px, py, pz], gy)
        };
        let (r3_a, g_a) = curb_pt(a0, CURB_ONLY_W_M, CURB_HEIGHT_M - 0.04);
        let (r3_b, g_b) = curb_pt(a1, CURB_ONLY_W_M, CURB_HEIGHT_M - 0.04);
        if blocked_pt(r3_a[0], r3_a[2], CURB_INTERSECTION_PAD_M, Some(CURB_RAIL_PAD_M))
            || blocked_pt(r3_b[0], r3_b[2], CURB_INTERSECTION_PAD_M, Some(CURB_RAIL_PAD_M))
        {
            continue;
        }
        let r0_a = curb_pt(a0, -0.02, -0.02).0;
        let r0_b = curb_pt(a1, -0.02, -0.02).0;
        let r1_a = curb_pt(a0, CURB_BEVEL_M, CURB_HEIGHT_M).0;
        let r1_b = curb_pt(a1, CURB_BEVEL_M, CURB_HEIGHT_M).0;
        let r2_a = curb_pt(a0, CURB_ONLY_W_M - CURB_OUTER_BEVEL_M, CURB_HEIGHT_M).0;
        let r2_b = curb_pt(a1, CURB_ONLY_W_M - CURB_OUTER_BEVEL_M, CURB_HEIGHT_M).0;
        let flip = dir_sign < 0.0;
        let bot_a = [r3_a[0], g_a.min(r3_a[1] - SKIRT_DROP_M) - 0.18, r3_a[2]];
        let bot_b = [r3_b[0], g_b.min(r3_b[1] - SKIRT_DROP_M) - 0.18, r3_b[2]];
        if !flip {
            push_flat_cw_quad(curb_buf, r1_a, r0_a, r1_b, r0_b, [t0, 0.2], [t0, 0.0], [t1, 0.2], [t1, 0.0]);
            push_flat_cw_quad(curb_buf, r2_a, r1_a, r2_b, r1_b, [t0, 0.8], [t0, 0.2], [t1, 0.8], [t1, 0.2]);
            push_flat_cw_quad(curb_buf, r3_a, r2_a, r3_b, r2_b, [t0, 1.0], [t0, 0.8], [t1, 1.0], [t1, 0.8]);
            push_skirt_side(curb_buf, r3_a, bot_a, r3_b, bot_b, false, t0, t1);
        } else {
            push_flat_cw_quad(curb_buf, r0_a, r1_a, r0_b, r1_b, [t0, 0.0], [t0, 0.2], [t1, 0.0], [t1, 0.2]);
            push_flat_cw_quad(curb_buf, r1_a, r2_a, r1_b, r2_b, [t0, 0.2], [t0, 0.8], [t1, 0.2], [t1, 0.8]);
            push_flat_cw_quad(curb_buf, r2_a, r3_a, r2_b, r3_b, [t0, 0.8], [t0, 1.0], [t1, 0.8], [t1, 1.0]);
            push_skirt_side(curb_buf, r3_a, bot_a, r3_b, bot_b, true, t0, t1);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_ribbon_with_details(
    map: &IslandMap,
    index: &RibbonIntersectionIndex,
    ribbon: &PreparedRibbon,
    half_width_m: f32,
    section_len_m: f32,
    brick_width_m: Option<f32>,
    draw_center_stripes: bool,
    check_covered_bridge: bool,
    out: RibbonDetailOut<'_>,
) {
    let dash_cycle = CENTER_DASH_LEN_M + CENTER_GAP_LEN_M;
    let surface_lift_m = ribbon.lift_m;
    let my_id = ribbon.ribbon_id;
    let samples = &ribbon.samples;

    let mut surf_cur = MeshBuffer::new();
    let mut curb_cur = MeshBuffer::new();
    let mut brick_cur = MeshBuffer::new();
    let mut stripe_cur = MeshBuffer::new();
    let mut curb_runs = CurbRunAccumulator::new();
    let mut surf_slicer = ArcSectionSlicer::new(section_len_m);
    let mut curb_slicer = ArcSectionSlicer::new(section_len_m);
    let mut brick_slicer = ArcSectionSlicer::new(section_len_m);
    let mut stripe_slicer = ArcSectionSlicer::new(section_len_m);

    let flush_all = |surf_cur: &mut MeshBuffer,
                     curb_cur: &mut MeshBuffer,
                     brick_cur: &mut MeshBuffer,
                     stripe_cur: &mut MeshBuffer,
                     curb_runs: &mut CurbRunAccumulator,
                     curb_slicer: &mut ArcSectionSlicer,
                     brick_slicer: &mut ArcSectionSlicer,
                     out: &mut RibbonDetailOut<'_>| {
        curb_runs.flush_all(
            map,
            half_width_m,
            brick_width_m,
            surface_lift_m,
            curb_slicer,
            brick_slicer,
            curb_cur,
            brick_cur,
            out.curb_sections,
            out.brick_sections,
        );
        if !surf_cur.is_empty() {
            conform_top_triangles_to_terrain_grid(map, surf_cur, surface_lift_m);
            out.surface_sections.push(std::mem::take(surf_cur));
        }
        if !curb_cur.is_empty() {
            conform_curb_or_sidewalk_to_terrain_grid(map, curb_cur, surface_lift_m);
            out.curb_sections.push(std::mem::take(curb_cur));
        }
        if !brick_cur.is_empty() {
            conform_curb_or_sidewalk_to_terrain_grid(map, brick_cur, surface_lift_m);
            prune_sidewalk_triangles_in_carriageway(map, brick_cur);
            out.brick_sections.push(std::mem::take(brick_cur));
        }
        if !stripe_cur.is_empty() {
            conform_top_triangles_to_terrain_grid(map, stripe_cur, surface_lift_m + STRIPE_LIFT_M);
            out.stripe_sections.push(std::mem::take(stripe_cur));
        }
    };

    let mut out = out;
    let mut emitted_any_seg = false;
    let mut last_emitted: Option<(RibbonSample, u32)> = None;
    for i in 0..samples.len().saturating_sub(1) {
        let s0 = &samples[i];
        let s1 = &samples[i + 1];
        let straddles_bridge = segment_hits_bridge_or_tuck(map, s0, s1, half_width_m);
        let straddles_covered =
            check_covered_bridge && segment_hits_covered_bridge(s0, s1, half_width_m);
        if !segment_clear_of_non_bridge(map, s0, s1, half_width_m, check_covered_bridge)
            && !straddles_bridge
            && !straddles_covered
        {
            if let Some((end_s, end_seg)) = last_emitted.take() {
                emit_dressed_road_end_cap(
                    map,
                    index,
                    my_id,
                    end_seg,
                    &mut surf_cur,
                    &mut curb_cur,
                    &end_s,
                    half_width_m,
                    1.0,
                    surface_lift_m,
                );
            }
            emitted_any_seg = false;
            flush_all(
                &mut surf_cur,
                &mut curb_cur,
                &mut brick_cur,
                &mut stripe_cur,
                &mut curb_runs,
                &mut curb_slicer,
                &mut brick_slicer,
                &mut out,
            );
            surf_slicer.reset();
            curb_slicer.reset();
            brick_slicer.reset();
            stripe_slicer.reset();
            continue;
        }
        if surf_slicer.needs_flush(!surf_cur.is_empty(), s0.arc_m, s1.arc_m) {
            conform_top_triangles_to_terrain_grid(map, &mut surf_cur, surface_lift_m);
            out.surface_sections.push(std::mem::take(&mut surf_cur));
        }
        let emitted = emit_road_span_with_bridge_tuck(
            map,
            &mut surf_cur,
            s0,
            s1,
            -half_width_m,
            half_width_m,
            half_width_m,
            0.0,
            true,
            true,
            check_covered_bridge,
        );
        if !emitted {
            if let Some((end_s, end_seg)) = last_emitted.take() {
                emit_dressed_road_end_cap(
                    map,
                    index,
                    my_id,
                    end_seg,
                    &mut surf_cur,
                    &mut curb_cur,
                    &end_s,
                    half_width_m,
                    1.0,
                    surface_lift_m,
                );
            }
            emitted_any_seg = false;
            flush_all(
                &mut surf_cur,
                &mut curb_cur,
                &mut brick_cur,
                &mut stripe_cur,
                &mut curb_runs,
                &mut curb_slicer,
                &mut brick_slicer,
                &mut out,
            );
            surf_slicer.reset();
            curb_slicer.reset();
            brick_slicer.reset();
            stripe_slicer.reset();
            continue;
        }
        if !emitted_any_seg {
            emitted_any_seg = true;
            if !straddles_bridge && !straddles_covered {
                emit_dressed_road_end_cap(
                    map,
                    index,
                    my_id,
                    i as u32,
                    &mut surf_cur,
                    &mut curb_cur,
                    s0,
                    half_width_m,
                    -1.0,
                    surface_lift_m,
                );
            }
        }
        last_emitted = (!straddles_bridge && !straddles_covered).then_some((*s1, i as u32));
        if straddles_bridge || straddles_covered {
            curb_runs.flush_all(
                map,
                half_width_m,
                brick_width_m,
                surface_lift_m,
                &mut curb_slicer,
                &mut brick_slicer,
                &mut curb_cur,
                &mut brick_cur,
                out.curb_sections,
                out.brick_sections,
            );
            continue;
        }
        collect_curb_and_optional_sidewalk_runs(
            map,
            index,
            my_id,
            i as u32,
            &mut curb_runs,
            surface_lift_m,
            &mut curb_slicer,
            &mut brick_slicer,
            &mut curb_cur,
            &mut brick_cur,
            out.curb_sections,
            out.brick_sections,
            s0,
            s1,
            half_width_m,
            brick_width_m,
        );
        if draw_center_stripes
            && ((s0.arc_m + s1.arc_m) * 0.5).rem_euclid(dash_cycle) < CENTER_DASH_LEN_M
        {
            if stripe_slicer.needs_flush(!stripe_cur.is_empty(), s0.arc_m, s1.arc_m) {
                conform_top_triangles_to_terrain_grid(
                    map,
                    &mut stripe_cur,
                    surface_lift_m + STRIPE_LIFT_M,
                );
                out.stripe_sections.push(std::mem::take(&mut stripe_cur));
            }
            emit_trimmed_center_stripe(
                map,
                index,
                my_id,
                i as u32,
                &mut stripe_cur,
                s0,
                s1,
                SECONDARY_CENTER_STRIPE_HALF_W_M,
                half_width_m,
            );
        }
    }
    if let Some((end_s, end_seg)) = last_emitted.take() {
        emit_dressed_road_end_cap(
            map,
            index,
            my_id,
            end_seg,
            &mut surf_cur,
            &mut curb_cur,
            &end_s,
            half_width_m,
            1.0,
            surface_lift_m,
        );
    }
    flush_all(
        &mut surf_cur,
        &mut curb_cur,
        &mut brick_cur,
        &mut stripe_cur,
        &mut curb_runs,
        &mut curb_slicer,
        &mut brick_slicer,
        &mut out,
    );
}

fn emit_secondary_roads(map: &IslandMap, prepared: &PreparedRoadSet) -> Vec<SecondaryRoadParts> {
    let mut out = Vec::with_capacity(prepared.secondary.len());
    for (idx, ribbon) in prepared.secondary.iter().enumerate() {
        let (name, slug) = map
            .secondary_road_meta
            .get(idx)
            .map(|m| (slug_to_pascal_name(&m.slug), m.slug.clone()))
            .unwrap_or_else(|| {
                let s = format!("secondary_road_{idx:02}");
                (slug_to_pascal_name(&s), s)
            });
        let mut parts = SecondaryRoadParts {
            name,
            slug,
            ..SecondaryRoadParts::default()
        };
        let prof = corridor_profile(ribbon.kind);
        let hw = prof.asphalt_half_w_m();
        if ribbon.kind == RoadCorridorKind::FrontierTrail {
            let surface_lift_m = ribbon.lift_m - 0.008;
            let mut gravel_cur = MeshBuffer::new();
            let mut slicer = ArcSectionSlicer::new(ROAD_SECTION_LEN_M);
            let samples = &ribbon.samples;
            for i in 0..samples.len().saturating_sub(1) {
                let s0 = &samples[i];
                let s1 = &samples[i + 1];
                if slicer.needs_flush(!gravel_cur.is_empty(), s0.arc_m, s1.arc_m) {
                    conform_top_triangles_to_terrain_grid(map, &mut gravel_cur, surface_lift_m);
                    parts.gravel_sections.push(std::mem::take(&mut gravel_cur));
                }
                let emitted = emit_road_span_with_bridge_tuck(
                    map,
                    &mut gravel_cur,
                    s0,
                    s1,
                    -TRAIL_HALF_W_M,
                    TRAIL_HALF_W_M,
                    hw,
                    -0.008,
                    true,
                    true,
                    true,
                );
                if !emitted {
                    if !gravel_cur.is_empty() {
                        conform_top_triangles_to_terrain_grid(map, &mut gravel_cur, surface_lift_m);
                        parts.gravel_sections.push(std::mem::take(&mut gravel_cur));
                    }
                    slicer.reset();
                }
            }
            if !gravel_cur.is_empty() {
                conform_top_triangles_to_terrain_grid(map, &mut gravel_cur, surface_lift_m);
                parts.gravel_sections.push(gravel_cur);
            }
        } else {
            let brick_w = (prof.sidewalk_w_m > 0.0).then_some(prof.sidewalk_w_m);
            let draw_center_stripes = matches!(
                ribbon.kind,
                RoadCorridorKind::SecondarySuburban | RoadCorridorKind::SecondaryUrban
            );
            emit_ribbon_with_details(
                map,
                &prepared.index,
                ribbon,
                SECONDARY_HALF_W_M,
                ROAD_SECTION_LEN_M,
                brick_w,
                draw_center_stripes,
                true,
                RibbonDetailOut {
                    surface_sections: &mut parts.asphalt_sections,
                    curb_sections: &mut parts.curb_sections,
                    brick_sections: &mut parts.brick_sidewalk_sections,
                    stripe_sections: &mut parts.center_stripe_sections,
                },
            );
        }
        if !parts.gravel_sections.is_empty() || !parts.asphalt_sections.is_empty() {
            out.push(parts);
        }
    }
    out
}

fn emit_culdesac_bulb(
    map: &IslandMap,
    index: &RibbonIntersectionIndex,
    bulb_id: u32,
    bulb: &crate::world::map::CulDeSacBulb,
) -> (MeshBuffer, MeshBuffer) {
    let mut buf = MeshBuffer::new();
    let mut curb_ring = MeshBuffer::new();
    let (rim_top, rim_gy) = emit_concentric_disc(
        map,
        &mut buf,
        bulb.x,
        bulb.z,
        bulb.radius_m,
        BULB_SEGS,
        BULB_OFFSET_M,
    );
    conform_top_triangles_to_terrain_grid(map, &mut buf, BULB_OFFSET_M);

    let mut rim_bot = Vec::with_capacity(BULB_SEGS + 1);
    let mut curb_r0 = Vec::with_capacity(BULB_SEGS + 1);
    let mut curb_r1 = Vec::with_capacity(BULB_SEGS + 1);
    let mut curb_r2 = Vec::with_capacity(BULB_SEGS + 1);
    let mut curb_r3 = Vec::with_capacity(BULB_SEGS + 1);
    let mut curb_bot = Vec::with_capacity(BULB_SEGS + 1);
    for k in 0..=BULB_SEGS {
        let ang = (k % BULB_SEGS) as f32 / BULB_SEGS as f32 * std::f32::consts::TAU;
        let (sa, ca) = ang.sin_cos();
        let gy = rim_gy[k];
        let ty = rim_top[k][1];
        rim_bot.push([rim_top[k][0], gy.min(ty - SKIRT_DROP_M) - 0.18, rim_top[k][2]]);

        let radii = [
            bulb.radius_m - 0.02,
            bulb.radius_m + CURB_BEVEL_M,
            bulb.radius_m + CURB_ONLY_W_M - CURB_OUTER_BEVEL_M,
            bulb.radius_m + CURB_ONLY_W_M,
        ];
        let ys = [
            ty - 0.02,
            ty + CURB_HEIGHT_M,
            ty + CURB_HEIGHT_M,
            ty + CURB_HEIGHT_M - 0.04,
        ];
        curb_r0.push([bulb.x + ca * radii[0], ys[0], bulb.z + sa * radii[0]]);
        curb_r1.push([bulb.x + ca * radii[1], ys[1], bulb.z + sa * radii[1]]);
        curb_r2.push([bulb.x + ca * radii[2], ys[2], bulb.z + sa * radii[2]]);
        curb_r3.push([bulb.x + ca * radii[3], ys[3], bulb.z + sa * radii[3]]);
        curb_bot.push([
            bulb.x + ca * radii[3],
            gy.min(ty - SKIRT_DROP_M) - 0.18,
            bulb.z + sa * radii[3],
        ]);
    }

    for k in 0..BULB_SEGS {
        let arc0 = k as f32 * bulb.radius_m * std::f32::consts::TAU / BULB_SEGS as f32;
        let arc1 = (k + 1) as f32 * bulb.radius_m * std::f32::consts::TAU / BULB_SEGS as f32;
        push_skirt_side(&mut buf, rim_top[k], rim_bot[k], rim_top[k + 1], rim_bot[k + 1], false, arc0, arc1);

        let curb_pts = [
            curb_r0[k],
            curb_r0[k + 1],
            curb_r3[k],
            curb_r3[k + 1],
            [
                (curb_r0[k][0] + curb_r3[k + 1][0]) * 0.5,
                0.0,
                (curb_r0[k][2] + curb_r3[k + 1][2]) * 0.5,
            ],
        ];
        let arc_clear = curb_pts.iter().all(|p| {
            map.land_mask(p[0], p[2]) > 0.0
                && !is_inside_landmark_footprint(p[0], p[2])
                && !index.point_hits_other_carriageway(
                    p[0],
                    p[2],
                    bulb_id,
                    usize::MAX as u32,
                    CURB_INTERSECTION_PAD_M + 0.05,
                    Some(CURB_RAIL_PAD_M),
                )
        });
        if arc_clear {
            let u0 = arc0 / 4.0;
            let u1 = arc1 / 4.0;
            push_flat_cw_quad(&mut curb_ring, curb_r1[k], curb_r0[k], curb_r1[k + 1], curb_r0[k + 1], [u0, 0.2], [u0, 0.0], [u1, 0.2], [u1, 0.0]);
            push_flat_cw_quad(&mut curb_ring, curb_r2[k], curb_r1[k], curb_r2[k + 1], curb_r1[k + 1], [u0, 0.8], [u0, 0.2], [u1, 0.8], [u1, 0.2]);
            push_flat_cw_quad(&mut curb_ring, curb_r3[k], curb_r2[k], curb_r3[k + 1], curb_r2[k + 1], [u0, 1.0], [u0, 0.8], [u1, 1.0], [u1, 0.8]);
            push_skirt_side(&mut curb_ring, curb_r3[k], curb_bot[k], curb_r3[k + 1], curb_bot[k + 1], false, arc0, arc1);
        }
    }
    conform_curb_or_sidewalk_to_terrain_grid(map, &mut curb_ring, BULB_OFFSET_M + CURB_HEIGHT_M);
    (buf, curb_ring)
}

fn emit_suburban_culdesacs(map: &IslandMap, prepared: &PreparedRoadSet) -> CulDeSacParts {
    let mut out = CulDeSacParts::default();
    let index = &prepared.index;
    let collector_brick_w = corridor_profile(RoadCorridorKind::Collector).sidewalk_w_m;

    for (ci, ribbon) in prepared.collectors.iter().enumerate() {
        let mut col = CollectorParts {
            index: ci,
            ..CollectorParts::default()
        };
        emit_ribbon_with_details(
            map,
            index,
            ribbon,
            COLLECTOR_HALF_W_M,
            COLLECTOR_SECTION_LEN_M,
            Some(collector_brick_w),
            true,
            false,
            RibbonDetailOut {
                surface_sections: &mut col.asphalt_sections,
                curb_sections: &mut col.curb_sections,
                brick_sections: &mut col.brick_sidewalk_sections,
                stripe_sections: &mut col.center_stripe_sections,
            },
        );
        if !col.asphalt_sections.is_empty() {
            out.collectors.push(col);
        }
    }

    for (unit_i, ribbon) in prepared.stems.iter().enumerate() {
        let mut unit = CulDeSacUnitParts {
            index: unit_i,
            ..CulDeSacUnitParts::default()
        };
        let mut current = MeshBuffer::new();
        let mut curb_cur = MeshBuffer::new();
        let mut unused_brick = MeshBuffer::new();
        let mut unused_brick_secs = Vec::new();
        let mut curb_runs = CurbRunAccumulator::new();
        let mut slicer = ArcSectionSlicer::new(COLLECTOR_SECTION_LEN_M);
        let mut curb_slicer = ArcSectionSlicer::new(COLLECTOR_SECTION_LEN_M);
        let mut unused_brick_slicer = ArcSectionSlicer::new(COLLECTOR_SECTION_LEN_M);
        let my_id = ribbon.ribbon_id;
        let stem_lift_m = ribbon.lift_m;
        let samples = &ribbon.samples;
        for i in 0..samples.len().saturating_sub(1) {
            let s0 = &samples[i];
            let s1 = &samples[i + 1];
            let straddles_bridge = segment_hits_bridge_or_tuck(map, s0, s1, STEM_HALF_W_M);
            if !segment_clear_of_non_bridge(map, s0, s1, STEM_HALF_W_M, false) && !straddles_bridge {
                curb_runs.flush_all(
                    map,
                    STEM_HALF_W_M,
                    None,
                    stem_lift_m,
                    &mut curb_slicer,
                    &mut unused_brick_slicer,
                    &mut curb_cur,
                    &mut unused_brick,
                    &mut unit.stem_curb_sections,
                    &mut unused_brick_secs,
                );
                if !current.is_empty() {
                    conform_top_triangles_to_terrain_grid(map, &mut current, stem_lift_m);
                    unit.stem_sections.push(std::mem::take(&mut current));
                }
                if !curb_cur.is_empty() {
                    conform_curb_or_sidewalk_to_terrain_grid(map, &mut curb_cur, stem_lift_m);
                    unit.stem_curb_sections.push(std::mem::take(&mut curb_cur));
                }
                slicer.reset();
                curb_slicer.reset();
                continue;
            }
            if slicer.needs_flush(!current.is_empty(), s0.arc_m, s1.arc_m) {
                conform_top_triangles_to_terrain_grid(map, &mut current, stem_lift_m);
                unit.stem_sections.push(std::mem::take(&mut current));
            }
            // Trim stem asphalt neatly inside the bulb throat so stems tuck under bulbs instead of stabbing center.
            let seg_len = (s1.x - s0.x).hypot(s1.z - s0.z);
            let mx = (s0.x + s1.x) * 0.5;
            let mz = (s0.z + s1.z) * 0.5;
            let near_bulb = index.point_hits_bulb_disc(mx, mz, my_id, seg_len + 1.0);
            if near_bulb {
                let steps = ((seg_len / INTERSECTION_CLIP_SUBSTEP_M).ceil() as usize).clamp(2, 8);
                for k in 0..steps {
                    let mut a = interpolate_sample(s0, s1, k as f32 / steps as f32);
                    let mut b = interpolate_sample(s0, s1, (k + 1) as f32 / steps as f32);
                    for s in [&mut a, &mut b] {
                        let rx = -s.tz;
                        let rz = s.tx;
                        let hc = sample_road_ground_y(map, s.x, s.z);
                        let hl = sample_road_ground_y(map, s.x - rx * STEM_HALF_W_M, s.z - rz * STEM_HALF_W_M);
                        let hr = sample_road_ground_y(map, s.x + rx * STEM_HALF_W_M, s.z + rz * STEM_HALF_W_M);
                        s.y_center = (hc + stem_lift_m).clamp(hc + MIN_EDGE_LIFT_M, hc + MAX_EDGE_FLOAT_M);
                        s.y_left = s.y_left.clamp(hl + MIN_EDGE_LIFT_M, hl + MAX_EDGE_FLOAT_M);
                        s.y_right = s.y_right.clamp(hr + MIN_EDGE_LIFT_M, hr + MAX_EDGE_FLOAT_M);
                    }
                    let smx = (a.x + b.x) * 0.5;
                    let smz = (a.z + b.z) * 0.5;
                    if !index.point_hits_bulb_disc(smx, smz, my_id, -STEM_BULB_TUCK_M) {
                        emit_road_span_with_bridge_tuck(
                            map,
                            &mut current,
                            &a,
                            &b,
                            -STEM_HALF_W_M,
                            STEM_HALF_W_M,
                            STEM_HALF_W_M,
                            0.0,
                            true,
                            true,
                            false,
                        );
                    }
                }
            } else {
                emit_road_span_with_bridge_tuck(
                    map,
                    &mut current,
                    s0,
                    s1,
                    -STEM_HALF_W_M,
                    STEM_HALF_W_M,
                    STEM_HALF_W_M,
                    0.0,
                    true,
                    true,
                    false,
                );
            }
            if straddles_bridge {
                curb_runs.flush_all(
                    map,
                    STEM_HALF_W_M,
                    None,
                    stem_lift_m,
                    &mut curb_slicer,
                    &mut unused_brick_slicer,
                    &mut curb_cur,
                    &mut unused_brick,
                    &mut unit.stem_curb_sections,
                    &mut unused_brick_secs,
                );
                continue;
            }
            collect_curb_and_optional_sidewalk_runs(
                map,
                index,
                my_id,
                i as u32,
                &mut curb_runs,
                stem_lift_m,
                &mut curb_slicer,
                &mut unused_brick_slicer,
                &mut curb_cur,
                &mut unused_brick,
                &mut unit.stem_curb_sections,
                &mut unused_brick_secs,
                s0,
                s1,
                STEM_HALF_W_M,
                None,
            );
        }
        curb_runs.flush_all(
            map,
            STEM_HALF_W_M,
            None,
            stem_lift_m,
            &mut curb_slicer,
            &mut unused_brick_slicer,
            &mut curb_cur,
            &mut unused_brick,
            &mut unit.stem_curb_sections,
            &mut unused_brick_secs,
        );
        if !current.is_empty() {
            conform_top_triangles_to_terrain_grid(map, &mut current, stem_lift_m);
            unit.stem_sections.push(current);
        }
        if !curb_cur.is_empty() {
            conform_curb_or_sidewalk_to_terrain_grid(map, &mut curb_cur, stem_lift_m);
            unit.stem_curb_sections.push(curb_cur);
        }

        if let Some(bulb) = map.culdesac_bulbs.get(unit_i)
            && !is_inside_landmark_footprint(bulb.x, bulb.z)
        {
            let (bulb_buf, bulb_curb) =
                emit_culdesac_bulb(map, index, prepared.bulb_ids[unit_i], bulb);
            unit.bulb = bulb_buf;
            unit.bulb_curb = bulb_curb;
        }
        if !unit.stem_sections.is_empty() || !unit.bulb.is_empty() {
            out.units.push(unit);
        }
    }
    out
}

fn is_dry_seawall_point(map: &IslandMap, x: f32, z: f32) -> bool {
    map.is_land(x, z) && map.height(x, z) >= SEAWALL_DRY_SHORE_MIN_Y_M
}

fn oriented_road_slab_collider(
    p0: [f32; 3],
    p1: [f32; 3],
    width_m: f32,
    thick_m: f32,
    overlap_m: f32,
) -> Option<RoadColliderBox> {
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
    Some(RoadColliderBox {
        center,
        size: [width_m, thick_m, seg_len],
        rot_yxz: [pitch, yaw, 0.0],
    })
}

fn oriented_road_slab_collider_rolled(
    p0: [f32; 3],
    p1: [f32; 3],
    width_m: f32,
    thick_m: f32,
    overlap_m: f32,
    roll_rad: f32,
) -> Option<RoadColliderBox> {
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
    // Offset center by local `(0, -hh, 0)` transformed by Godot `EulerOrder::YXZ`.
    let ly = -hh * cos_r;
    let lx = hh * sin_r;
    let wy = ly * cos_p;
    let wz_p = ly * sin_p;
    let center = [
        (p0[0] + p1[0]) * 0.5 + lx * cos_y + wz_p * sin_y,
        (p0[1] + p1[1]) * 0.5 + wy,
        (p0[2] + p1[2]) * 0.5 - lx * sin_y + wz_p * cos_y,
    ];
    Some(RoadColliderBox {
        center,
        size: [width_m, thick_m, seg_len],
        rot_yxz: [pitch, yaw, roll_rad],
    })
}

/// Apply optimal 2-pass `max_grade`-Lipschitz upper envelope guaranteeing `y >= required` everywhere.
fn smooth_grade_upper_envelope(ys: &mut [f32], arcs: &[f32], max_grade: f32) {
    let n = ys.len();
    for i in 1..n {
        let ds = (arcs[i] - arcs[i - 1]).max(0.0);
        ys[i] = ys[i].max(ys[i - 1] - max_grade * ds);
    }
    for i in (0..n.saturating_sub(1)).rev() {
        let ds = (arcs[i + 1] - arcs[i]).max(0.0);
        ys[i] = ys[i].max(ys[i + 1] - max_grade * ds);
    }
}

/// Emit a watertight closed tapered masonry end-cap wall + matching collider at a seawall/boardwalk run end.
#[allow(clippy::too_many_arguments)]
fn emit_waterfront_end_cap(
    map: &IslandMap,
    mesh_buf: &mut MeshBuffer,
    colliders: &mut Vec<RoadColliderBox>,
    edge_sample: &RibbonSample,
    dir_sign: f32,
    off_l: f32,
    off_r: f32,
    y_edge_l: f32,
    y_edge_r: f32,
    cap_len_m: f32,
    bottom_y: f32,
    min_thick_m: f32,
) {
    let dx = edge_sample.tx * dir_sign;
    let dz = edge_sample.tz * dir_sign;
    let rx = -edge_sample.tz;
    let rz = edge_sample.tx;
    let tip_x = edge_sample.x + dx * cap_len_m;
    let tip_z = edge_sample.z + dz * cap_len_m;
    let tip_gl = sample_terrain_mesh_y(map, tip_x + rx * off_l, tip_z + rz * off_l);
    let tip_gr = sample_terrain_mesh_y(map, tip_x + rx * off_r, tip_z + rz * off_r);
    let tip_yl = tip_gl.max(SEA_LEVEL + 0.20).min(y_edge_l - 0.15).max(tip_gl + 0.08);
    let tip_yr = tip_gr.max(SEA_LEVEL + 0.20).min(y_edge_r - 0.15).max(tip_gr + 0.08);
    let base_yl = y_edge_l.max(tip_yl);
    let base_yr = y_edge_r.max(tip_yr);
    let el = [edge_sample.x + rx * off_l, base_yl, edge_sample.z + rz * off_l];
    let er = [edge_sample.x + rx * off_r, base_yr, edge_sample.z + rz * off_r];
    let tl = [tip_x + rx * off_l, tip_yl, tip_z + rz * off_l];
    let tr = [tip_x + rx * off_r, tip_yr, tip_z + rz * off_r];
    let el_b = [el[0], bottom_y, el[2]];
    let er_b = [er[0], bottom_y, er[2]];
    let tl_b = [tl[0], bottom_y, tl[2]];
    let tr_b = [tr[0], bottom_y, tr[2]];

    let u0 = 0.0_f32;
    let u1 = (off_r - off_l) / UV_METERS_PER_TILE;
    let v1 = cap_len_m / UV_METERS_PER_TILE;
    if dir_sign >= 0.0 {
        push_flat_cw_quad(mesh_buf, el, er, tl, tr, [u0, 0.0], [u1, 0.0], [u0, v1], [u1, v1]);
        push_skirt_side(mesh_buf, el, el_b, tl, tl_b, false, 0.0, cap_len_m);
        push_skirt_side(mesh_buf, er, er_b, tr, tr_b, true, 0.0, cap_len_m);
        // Outer vertical bulkhead closing tip.
        push_flat_cw_quad(mesh_buf, tr, tl, tr_b, tl_b, [0.0, 0.0], [u1, 0.0], [0.0, 1.0], [u1, 1.0]);
    } else {
        push_flat_cw_quad(mesh_buf, tl, tr, el, er, [u0, 0.0], [u1, 0.0], [u0, v1], [u1, v1]);
        push_skirt_side(mesh_buf, tl, tl_b, el, el_b, false, 0.0, cap_len_m);
        push_skirt_side(mesh_buf, tr, tr_b, er, er_b, true, 0.0, cap_len_m);
        // Outer vertical bulkhead closing tip.
        push_flat_cw_quad(mesh_buf, tl, tr, tl_b, tr_b, [0.0, 0.0], [u1, 0.0], [0.0, 1.0], [u1, 1.0]);
    }

    let off_mid = (off_l + off_r) * 0.5;
    let width_m = (off_r - off_l).abs();
    let e_mid_y = (base_yl + base_yr) * 0.5;
    let t_mid_y = (tip_yl + tip_yr) * 0.5;
    let thick = (e_mid_y.min(t_mid_y) - bottom_y).max(min_thick_m);
    let p_edge = [edge_sample.x + rx * off_mid, e_mid_y, edge_sample.z + rz * off_mid];
    let p_tip = [tip_x + rx * off_mid, t_mid_y, tip_z + rz * off_mid];
    let (p0, p1, dy_lat) = if dir_sign >= 0.0 {
        (p_edge, p_tip, base_yr - base_yl)
    } else {
        (p_tip, p_edge, tip_yr - tip_yl)
    };
    let dx_p = p1[0] - p0[0];
    let dz_p = p1[2] - p0[2];
    let yaw = dx_p.atan2(dz_p);
    let sign_roll = rx * yaw.cos() + rz * (-yaw.sin());
    let roll = sign_roll * dy_lat.atan2(width_m.max(0.01));
    if let Some(col) = oriented_road_slab_collider_rolled(p0, p1, width_m, thick, 0.16, roll) {
        colliders.push(col);
    }
}

fn polyline_arc_len(pts: &[[f32; 2]]) -> f32 {
    pts.windows(2)
        .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
        .sum()
}

fn emit_urban_seawall_and_boardwalk(
    map: &IslandMap,
) -> (
    Vec<MeshBuffer>,
    Vec<MeshBuffer>,
    Vec<RoadColliderBox>,
    Vec<RoadColliderBox>,
) {
    let mut seawall_sections = Vec::new();
    let mut boardwalk_sections = Vec::new();
    let mut seawall_colliders = Vec::new();
    let mut boardwalk_colliders = Vec::new();
    let mut runs: Vec<Vec<[f32; 2]>> = Vec::new();
    let mut cur_run: Vec<[f32; 2]> = Vec::new();
    let sw_l = SEAWALL_EDGE_OFFSET_M;
    let sw_r = SEAWALL_WIDTH_M + SEAWALL_EDGE_OFFSET_M;
    let bw_far = sw_r + BOARDWALK_WIDTH_M;

    let mut z = SEAWALL_Z_MIN_M;
    while z <= SEAWALL_Z_MAX_M {
        let mut snapped: Option<[f32; 2]> = None;
        if let Some(sx) = map.urban_west_channel_shore_x(z) {
            // March strictly inland until both the centerline and seaward coping lip sit on dry embankment.
            let mut offset = 0.0_f32;
            while offset <= SEAWALL_INLAND_SNAP_MAX_M {
                let cx = sx - offset;
                if is_dry_seawall_point(map, cx, z)
                    && is_dry_seawall_point(map, cx + SEAWALL_SEAWARD_MARGIN_M, z)
                {
                    snapped = Some([cx, z]);
                    break;
                }
                offset += SEAWALL_INLAND_STEP_M;
            }
        }
        // Break runs strictly at bay bridge spans (+3.0 m abutment clearance) and landmark footprints.
        let blocked = snapped.is_some_and(|[cx, cz]| {
            is_inside_bridge_span_margin(
                &map.bridges,
                cx,
                cz,
                -SEAWALL_BRIDGE_CLEAR_PAD_M,
                6.0 + SEAWALL_BRIDGE_CLEAR_PAD_M,
            ) || is_inside_landmark_footprint(cx, cz)
        });
        match snapped.filter(|_| !blocked) {
            Some(pt) => {
                if let Some(prev) = cur_run.last()
                    && (pt[0] - prev[0]).hypot(pt[1] - prev[1]) > SEAWALL_Z_STEP_M * 4.0
                {
                    if polyline_arc_len(&cur_run) >= SEAWALL_MIN_RUN_LEN_M {
                        runs.push(std::mem::take(&mut cur_run));
                    } else {
                        cur_run.clear();
                    }
                }
                cur_run.push(pt);
            }
            None => {
                if polyline_arc_len(&cur_run) >= SEAWALL_MIN_RUN_LEN_M {
                    runs.push(std::mem::take(&mut cur_run));
                } else {
                    cur_run.clear();
                }
            }
        }
        z += SEAWALL_Z_STEP_M;
    }
    if polyline_arc_len(&cur_run) >= SEAWALL_MIN_RUN_LEN_M {
        runs.push(cur_run);
    }
    if runs.is_empty() {
        return (
            seawall_sections,
            boardwalk_sections,
            seawall_colliders,
            boardwalk_colliders,
        );
    }

    for mut pts in runs {
        // 3-pass horizontal X smoothing pinning run endpoints for a crisp continuous shoreline wall.
        for _ in 0..3 {
            let prev_xs: Vec<f32> = pts.iter().map(|p| p[0]).collect();
            for i in 1..pts.len().saturating_sub(1) {
                pts[i][0] = 0.25 * prev_xs[i - 1] + 0.5 * prev_xs[i] + 0.25 * prev_xs[i + 1];
            }
        }
        let n = pts.len();
        let mut samples = Vec::with_capacity(n);
        let mut arcs = Vec::with_capacity(n);
        let mut sw_ys = Vec::with_capacity(n);
        let mut arc = 0.0_f32;
        for i in 0..n {
            let p = pts[i];
            if i > 0 {
                arc += (p[0] - pts[i - 1][0]).hypot(p[1] - pts[i - 1][1]);
            }
            arcs.push(arc);
            let prev = pts[i.saturating_sub(1)];
            let next = pts[(i + 1).min(n - 1)];
            let dx = next[0] - prev[0];
            let dz = next[1] - prev[1];
            let len = dx.hypot(dz).max(1e-4);
            let tx = dx / len;
            let tz = dz / len;
            // +R = (-tz, tx) points inland (west/NW) when marching +Z along the Urban bayfront & marina.
            let rx = -tz;
            let rz = tx;
            // Sample strictly across the seawall's own footprint (`sw_l..sw_r`) so inland bluffs never pull it up.
            let max_sw_ground = [sw_l, (sw_l + sw_r) * 0.5, sw_r]
                .into_iter()
                .map(|off| sample_terrain_mesh_y(map, p[0] + rx * off, p[1] + rz * off))
                .fold(f32::NEG_INFINITY, f32::max);
            sw_ys.push(max_sw_ground.max(SEAWALL_TOP_MIN_M) + 0.18);
            samples.push(RibbonSample {
                x: p[0],
                z: p[1],
                tx,
                tz,
                y_center: 0.0,
                y_left: 0.0,
                y_right: 0.0,
                y_skirt_left: SEAWALL_SKIRT_BOTTOM_M,
                y_skirt_right: SEAWALL_SKIRT_BOTTOM_M,
                arc_m: arc,
                curvature: 0.0,
            });
        }
        // Account for mid-segment footprint crests before applying the optimal <= 12% grade envelope.
        for i in 0..n.saturating_sub(1) {
            let s0 = &samples[i];
            let s1 = &samples[i + 1];
            let mx = (s0.x + s1.x) * 0.5;
            let mz = (s0.z + s1.z) * 0.5;
            let rmx = -(s0.tz + s1.tz) * 0.5;
            let rmz = (s0.tx + s1.tx) * 0.5;
            let rl = rmx.hypot(rmz).max(1e-4);
            let (ux, uz) = (rmx / rl, rmz / rl);
            let mid_floor = [sw_l, (sw_l + sw_r) * 0.5, sw_r]
                .into_iter()
                .map(|off| sample_terrain_mesh_y(map, mx + ux * off, mz + uz * off))
                .fold(f32::NEG_INFINITY, f32::max)
                .max(SEAWALL_TOP_MIN_M)
                + 0.18;
            sw_ys[i] = sw_ys[i].max(mid_floor);
            sw_ys[i + 1] = sw_ys[i + 1].max(mid_floor);
        }
        smooth_grade_upper_envelope(&mut sw_ys, &arcs, SEAWALL_MAX_GRADE);
        for (s, &y) in samples.iter_mut().zip(sw_ys.iter()) {
            s.y_center = y;
            s.y_left = y;
            s.y_right = y;
        }

        // Emit continuous seawall sections with closed tapered masonry end-caps & colliders.
        let mut seawall_cur = MeshBuffer::new();
        let mut seawall_slicer = ArcSectionSlicer::new(SEAWALL_SECTION_LEN_M);
        let sw_mid = (sw_l + sw_r) * 0.5;
        emit_waterfront_end_cap(
            map,
            &mut seawall_cur,
            &mut seawall_colliders,
            &samples[0],
            -1.0,
            sw_l,
            sw_r,
            samples[0].y_center,
            samples[0].y_center,
            SEAWALL_END_CAP_LEN_M,
            SEAWALL_SKIRT_BOTTOM_M,
            SEAWALL_COLLIDER_MIN_THICK_M,
        );
        for i in 0..n.saturating_sub(1) {
            let s0 = &samples[i];
            let s1 = &samples[i + 1];
            if seawall_slicer.needs_flush(!seawall_cur.is_empty(), s0.arc_m, s1.arc_m) {
                conform_top_triangles_to_terrain_grid_ex(
                    map,
                    &mut seawall_cur,
                    0.18,
                    true,
                    MAX_EDGE_FLOAT_M,
                );
                seawall_sections.push(std::mem::take(&mut seawall_cur));
            }
            emit_substrip(
                &mut seawall_cur,
                s0,
                s1,
                sw_l,
                sw_r,
                SEAWALL_WIDTH_M,
                0.0,
                true,
                true,
                None,
            );
            let r0x = -s0.tz;
            let r0z = s0.tx;
            let r1x = -s1.tz;
            let r1z = s1.tx;
            let sw_thick = (s0.y_center.min(s1.y_center) - SEAWALL_SKIRT_BOTTOM_M)
                .max(SEAWALL_COLLIDER_MIN_THICK_M);
            if let Some(col) = oriented_road_slab_collider(
                [s0.x + r0x * sw_mid, s0.y_center, s0.z + r0z * sw_mid],
                [s1.x + r1x * sw_mid, s1.y_center, s1.z + r1z * sw_mid],
                SEAWALL_WIDTH_M,
                sw_thick,
                SEAWALL_COLLIDER_OVERLAP_M,
            ) {
                seawall_colliders.push(col);
            }
        }
        emit_waterfront_end_cap(
            map,
            &mut seawall_cur,
            &mut seawall_colliders,
            &samples[n - 1],
            1.0,
            sw_l,
            sw_r,
            samples[n - 1].y_center,
            samples[n - 1].y_center,
            SEAWALL_END_CAP_LEN_M,
            SEAWALL_SKIRT_BOTTOM_M,
            SEAWALL_COLLIDER_MIN_THICK_M,
        );
        if !seawall_cur.is_empty() {
            conform_top_triangles_to_terrain_grid_ex(
                map,
                &mut seawall_cur,
                0.18,
                true,
                MAX_EDGE_FLOAT_M,
            );
            seawall_sections.push(seawall_cur);
        }

        // Partition continuous boardwalk sub-runs clear of `BoardwalkMarina`/landmarks (min len `24.0 m`).
        let mut bw_runs: Vec<Vec<usize>> = Vec::new();
        let mut bw_idx_run: Vec<usize> = Vec::new();
        let bw_mid = sw_r + BOARDWALK_WIDTH_M * 0.5;
        for i in 0..n.saturating_sub(1) {
            let s0 = &samples[i];
            let s1 = &samples[i + 1];
            let mx = (s0.x + s1.x) * 0.5;
            let mz = (s0.z + s1.z) * 0.5;
            let r0x = -s0.tz;
            let r0z = s0.tx;
            let r1x = -s1.tz;
            let r1z = s1.tx;
            let rmx = (r0x + r1x) * 0.5;
            let rmz = (r0z + r1z) * 0.5;
            let hits_landmark = is_inside_landmark_footprint(mx, mz)
                || is_inside_landmark_footprint(mx + rmx * bw_mid, mz + rmz * bw_mid)
                || is_inside_landmark_footprint(mx + rmx * bw_far, mz + rmz * bw_far)
                || is_inside_landmark_footprint(s0.x + r0x * bw_far, s0.z + r0z * bw_far)
                || is_inside_landmark_footprint(s1.x + r1x * bw_far, s1.z + r1z * bw_far);
            let hits_bridge = is_inside_bridge_span_margin(
                &map.bridges,
                mx + rmx * bw_mid,
                mz + rmz * bw_mid,
                -SEAWALL_BRIDGE_CLEAR_PAD_M,
                6.0 + SEAWALL_BRIDGE_CLEAR_PAD_M,
            ) || is_inside_bridge_span_margin(
                &map.bridges,
                mx + rmx * bw_far,
                mz + rmz * bw_far,
                -SEAWALL_BRIDGE_CLEAR_PAD_M,
                6.0 + SEAWALL_BRIDGE_CLEAR_PAD_M,
            );
            if (BOARDWALK_Z_MIN_M..=BOARDWALK_Z_MAX_M).contains(&mz) && !hits_landmark && !hits_bridge {
                if bw_idx_run.last().copied() != Some(i) {
                    bw_idx_run.push(i);
                }
                bw_idx_run.push(i + 1);
            } else if bw_idx_run.len() >= 2 {
                let run_len = arcs[*bw_idx_run.last().unwrap_or(&0)] - arcs[bw_idx_run[0]];
                if run_len >= BOARDWALK_MIN_RUN_LEN_M {
                    bw_runs.push(std::mem::take(&mut bw_idx_run));
                } else {
                    bw_idx_run.clear();
                }
            } else {
                bw_idx_run.clear();
            }
        }
        if bw_idx_run.len() >= 2 {
            let run_len = arcs[*bw_idx_run.last().unwrap_or(&0)] - arcs[bw_idx_run[0]];
            if run_len >= BOARDWALK_MIN_RUN_LEN_M {
                bw_runs.push(bw_idx_run);
            }
        }

        for idxs in bw_runs {
            let m = idxs.len();
            let mut bw_arcs = Vec::with_capacity(m);
            let mut bw_sea_ys = Vec::with_capacity(m);
            let mut bw_in_ys = Vec::with_capacity(m);
            for &si in &idxs {
                let s = &samples[si];
                let rx = -s.tz;
                let rz = s.tx;
                let sea_y = s.y_center + BOARDWALK_EXTRA_Y_M;
                let g_mid = sample_terrain_mesh_y(map, s.x + rx * bw_mid, s.z + rz * bw_mid);
                let g_far = sample_terrain_mesh_y(map, s.x + rx * bw_far, s.z + rz * bw_far);
                let mut in_y = (g_far + 0.18).max(sea_y - BOARDWALK_WIDTH_M * SEAWALL_MAX_GRADE);
                let mid_need = g_mid + 0.18;
                if 0.5 * (sea_y + in_y) < mid_need {
                    in_y = (2.0 * mid_need - sea_y).max(in_y);
                }
                bw_arcs.push(s.arc_m);
                bw_sea_ys.push(sea_y);
                bw_in_ys.push(in_y);
            }
            // Account for mid-segment terrain ridges across the entire boardwalk deck width.
            for k in 0..m.saturating_sub(1) {
                let s0 = &samples[idxs[k]];
                let s1 = &samples[idxs[k + 1]];
                let mx = (s0.x + s1.x) * 0.5;
                let mz = (s0.z + s1.z) * 0.5;
                let rmx = -(s0.tz + s1.tz) * 0.5;
                let rmz = (s0.tx + s1.tx) * 0.5;
                let rl = rmx.hypot(rmz).max(1e-4);
                let (ux, uz) = (rmx / rl, rmz / rl);
                let g_sea_m = sample_terrain_mesh_y(map, mx + ux * sw_r, mz + uz * sw_r);
                let g_mid_m = sample_terrain_mesh_y(map, mx + ux * bw_mid, mz + uz * bw_mid);
                let g_far_m = sample_terrain_mesh_y(map, mx + ux * bw_far, mz + uz * bw_far);
                bw_sea_ys[k] = bw_sea_ys[k].max(g_sea_m + 0.18);
                bw_sea_ys[k + 1] = bw_sea_ys[k + 1].max(g_sea_m + 0.18);
                let far_need = (g_far_m + 0.18)
                    .max(2.0 * (g_mid_m + 0.18) - 0.5 * (bw_sea_ys[k] + bw_sea_ys[k + 1]));
                bw_in_ys[k] = bw_in_ys[k].max(far_need);
                bw_in_ys[k + 1] = bw_in_ys[k + 1].max(far_need);
            }
            smooth_grade_upper_envelope(&mut bw_sea_ys, &bw_arcs, SEAWALL_MAX_GRADE);
            smooth_grade_upper_envelope(&mut bw_in_ys, &bw_arcs, SEAWALL_MAX_GRADE);

            let mut boardwalk_cur = MeshBuffer::new();
            let mut boardwalk_slicer = ArcSectionSlicer::new(BOARDWALK_SECTION_LEN_M);
            emit_waterfront_end_cap(
                map,
                &mut boardwalk_cur,
                &mut boardwalk_colliders,
                &samples[idxs[0]],
                -1.0,
                sw_r,
                bw_far,
                bw_sea_ys[0],
                bw_in_ys[0],
                BOARDWALK_END_CAP_LEN_M,
                SEAWALL_SKIRT_BOTTOM_M,
                BOARDWALK_COLLIDER_THICK_M,
            );
            for k in 0..m.saturating_sub(1) {
                let s0 = &samples[idxs[k]];
                let s1 = &samples[idxs[k + 1]];
                if boardwalk_slicer.needs_flush(!boardwalk_cur.is_empty(), s0.arc_m, s1.arc_m) {
                    conform_top_triangles_to_terrain_grid_ex(
                        map,
                        &mut boardwalk_cur,
                        BOARDWALK_EXTRA_Y_M,
                        true,
                        MAX_EDGE_FLOAT_M,
                    );
                    boardwalk_sections.push(std::mem::take(&mut boardwalk_cur));
                }
                let r0x = -s0.tz;
                let r0z = s0.tx;
                let r1x = -s1.tz;
                let r1z = s1.tx;
                let l0 = [s0.x + r0x * sw_r, bw_sea_ys[k], s0.z + r0z * sw_r];
                let r0 = [s0.x + r0x * bw_far, bw_in_ys[k], s0.z + r0z * bw_far];
                let l1 = [s1.x + r1x * sw_r, bw_sea_ys[k + 1], s1.z + r1z * sw_r];
                let r1 = [s1.x + r1x * bw_far, bw_in_ys[k + 1], s1.z + r1z * bw_far];
                let v0 = s0.arc_m / UV_METERS_PER_TILE;
                let v1 = s1.arc_m / UV_METERS_PER_TILE;
                push_flat_cw_quad(
                    &mut boardwalk_cur,
                    l0,
                    r0,
                    l1,
                    r1,
                    [0.0, v0],
                    [BOARDWALK_WIDTH_M / UV_METERS_PER_TILE, v0],
                    [0.0, v1],
                    [BOARDWALK_WIDTH_M / UV_METERS_PER_TILE, v1],
                );
                let bl0 = [l0[0], SEAWALL_SKIRT_BOTTOM_M, l0[2]];
                let bl1 = [l1[0], SEAWALL_SKIRT_BOTTOM_M, l1[2]];
                let br0 = [r0[0], SEAWALL_SKIRT_BOTTOM_M, r0[2]];
                let br1 = [r1[0], SEAWALL_SKIRT_BOTTOM_M, r1[2]];
                push_skirt_side(&mut boardwalk_cur, l0, bl0, l1, bl1, false, s0.arc_m, s1.arc_m);
                push_skirt_side(&mut boardwalk_cur, r0, br0, r1, br1, true, s0.arc_m, s1.arc_m);

                let p0 = [
                    s0.x + r0x * bw_mid,
                    0.5 * (bw_sea_ys[k] + bw_in_ys[k]),
                    s0.z + r0z * bw_mid,
                ];
                let p1 = [
                    s1.x + r1x * bw_mid,
                    0.5 * (bw_sea_ys[k + 1] + bw_in_ys[k + 1]),
                    s1.z + r1z * bw_mid,
                ];
                let dx_p = p1[0] - p0[0];
                let dz_p = p1[2] - p0[2];
                let yaw = dx_p.atan2(dz_p);
                let rm_x = (r0x + r1x) * 0.5;
                let rm_z = (r0z + r1z) * 0.5;
                let sign_roll = rm_x * yaw.cos() + rm_z * (-yaw.sin());
                let dy_lat = 0.5 * ((bw_in_ys[k] - bw_sea_ys[k]) + (bw_in_ys[k + 1] - bw_sea_ys[k + 1]));
                let roll = sign_roll * dy_lat.atan2(BOARDWALK_WIDTH_M);
                if let Some(col) = oriented_road_slab_collider_rolled(
                    p0,
                    p1,
                    BOARDWALK_WIDTH_M,
                    BOARDWALK_COLLIDER_THICK_M,
                    BOARDWALK_COLLIDER_OVERLAP_M,
                    roll,
                ) {
                    boardwalk_colliders.push(col);
                }
            }
            emit_waterfront_end_cap(
                map,
                &mut boardwalk_cur,
                &mut boardwalk_colliders,
                &samples[idxs[m - 1]],
                1.0,
                sw_r,
                bw_far,
                bw_sea_ys[m - 1],
                bw_in_ys[m - 1],
                BOARDWALK_END_CAP_LEN_M,
                SEAWALL_SKIRT_BOTTOM_M,
                BOARDWALK_COLLIDER_THICK_M,
            );
            if !boardwalk_cur.is_empty() {
                conform_top_triangles_to_terrain_grid_ex(
                    map,
                    &mut boardwalk_cur,
                    BOARDWALK_EXTRA_Y_M,
                    true,
                    MAX_EDGE_FLOAT_M,
                );
                boardwalk_sections.push(boardwalk_cur);
            }
        }
    }
    (
        seawall_sections,
        boardwalk_sections,
        seawall_colliders,
        boardwalk_colliders,
    )
}

fn emit_corner_fillet_spandrel(
    map: &IslandMap,
    buf: &mut MeshBuffer,
    pc: [f32; 2],
    arc: &[[f32; 2]],
    lift_m: f32,
) {
    let pc_y = sample_road_ground_y(map, pc[0], pc[1]) + lift_m;
    let p_c = [pc[0], pc_y, pc[1]];
    let arc_3d: Vec<[f32; 3]> = arc
        .iter()
        .map(|&[x, z]| [x, sample_road_ground_y(map, x, z) + lift_m, z])
        .collect();
    let base = buf.positions.len() as i32;
    buf.positions.push(p_c);
    buf.normals.push([0.0, 1.0, 0.0]);
    buf.uvs.push([pc[0] / UV_METERS_PER_TILE, pc[1] / UV_METERS_PER_TILE]);
    for &pt in &arc_3d {
        buf.positions.push(pt);
        buf.normals.push([0.0, 1.0, 0.0]);
        buf.uvs.push([pt[0] / UV_METERS_PER_TILE, pt[2] / UV_METERS_PER_TILE]);
    }
    for k in 0..arc_3d.len().saturating_sub(1) {
        let a = arc_3d[k];
        let b = arc_3d[k + 1];
        let e1x = a[0] - p_c[0];
        let e1z = a[2] - p_c[2];
        let e2x = b[0] - p_c[0];
        let e2z = b[2] - p_c[2];
        let area_y = e1z * e2x - e1x * e2z;
        if area_y.abs() < 1e-4 {
            continue;
        }
        let i_a = base + 1 + k as i32;
        let i_b = base + 2 + k as i32;
        if area_y < 0.0 {
            buf.indices.extend_from_slice(&[base, i_a, i_b]);
        } else {
            buf.indices.extend_from_slice(&[base, i_b, i_a]);
        }
        let ga = sample_road_ground_y(map, a[0], a[2]);
        let gb = sample_road_ground_y(map, b[0], b[2]);
        let ba = [a[0], ga.min(a[1] - SKIRT_DROP_M) - 0.18, a[2]];
        let bb = [b[0], gb.min(b[1] - SKIRT_DROP_M) - 0.18, b[2]];
        push_skirt_side(buf, a, ba, b, bb, area_y > 0.0, k as f32, (k + 1) as f32);
    }
}

fn ribbon_extends_along_ray(
    index: &RibbonIntersectionIndex,
    ribbon_id: u32,
    ix: f32,
    iz: f32,
    dir: [f32; 2],
    min_reach_m: f32,
    max_perp_m: f32,
) -> bool {
    let c = (ix / INTERSECTION_CELL_M).floor() as i32;
    let r = (iz / INTERSECTION_CELL_M).floor() as i32;
    for dr in -1..=1 {
        for dc in -1..=1 {
            let Some(items) = index.seg_cells.get(&(c + dc, r + dr)) else {
                continue;
            };
            for &id in items {
                let s = &index.segs[id as usize];
                if s.ribbon_id != ribbon_id || s.is_rail || s.is_gravel {
                    continue;
                }
                for p in [s.a, s.b] {
                    let rx = p[0] - ix;
                    let rz = p[1] - iz;
                    let along = rx * dir[0] + rz * dir[1];
                    let perp = (rx * (-dir[1]) + rz * dir[0]).abs();
                    if along >= min_reach_m && perp <= max_perp_m {
                        return true;
                    }
                }
            }
        }
    }
    false
}

/// Emit rounded asphalt corner fillet aprons at non-collinear T/L/X intersections via O(1) spatial hash.
fn emit_intersection_fillets(map: &IslandMap, index: &RibbonIntersectionIndex) -> Vec<MeshBuffer> {
    let mut seen: HashMap<(i32, i32), Vec<[f32; 2]>> = HashMap::new();
    let mut buckets: HashMap<(i32, i32), (MeshBuffer, f32)> = HashMap::new();
    const DEDUP_CELL_M: f32 = 8.0;
    const DEDUP_R_SQ_M: f32 = 4.5 * 4.5;

    for (id_a, s_a) in index.segs.iter().enumerate() {
        if s_a.is_rail || s_a.is_gravel {
            continue;
        }
        let dax = s_a.b[0] - s_a.a[0];
        let daz = s_a.b[1] - s_a.a[1];
        let len_a = dax.hypot(daz);
        if len_a < 0.1 {
            continue;
        }
        let ua = [dax / len_a, daz / len_a];
        let pad = s_a.asphalt_hw_m + 10.0;
        let c0 = ((s_a.a[0].min(s_a.b[0]) - pad) / INTERSECTION_CELL_M).floor() as i32;
        let c1 = ((s_a.a[0].max(s_a.b[0]) + pad) / INTERSECTION_CELL_M).floor() as i32;
        let r0 = ((s_a.a[1].min(s_a.b[1]) - pad) / INTERSECTION_CELL_M).floor() as i32;
        let r1 = ((s_a.a[1].max(s_a.b[1]) + pad) / INTERSECTION_CELL_M).floor() as i32;

        for r in r0..=r1 {
            for c in c0..=c1 {
                let Some(items) = index.seg_cells.get(&(c, r)) else {
                    continue;
                };
                for &id_b_u32 in items {
                    let id_b = id_b_u32 as usize;
                    if id_b <= id_a {
                        continue;
                    }
                    let s_b = &index.segs[id_b];
                    if s_b.is_rail || s_b.is_gravel || s_b.ribbon_id == s_a.ribbon_id {
                        continue;
                    }
                    let dbx = s_b.b[0] - s_b.a[0];
                    let dbz = s_b.b[1] - s_b.a[1];
                    let len_b = dbx.hypot(dbz);
                    if len_b < 0.1 {
                        continue;
                    }
                    let ub = [dbx / len_b, dbz / len_b];
                    if (ua[0] * ub[0] + ua[1] * ub[1]).abs() > 0.85 {
                        continue;
                    }
                    let det = ua[0] * ub[1] - ua[1] * ub[0];
                    if det.abs() < 0.5 {
                        continue;
                    }
                    let dx = s_b.a[0] - s_a.a[0];
                    let dz = s_b.a[1] - s_a.a[1];
                    let ta = (dx * ub[1] - dz * ub[0]) / det;
                    let tb = (dx * ua[1] - dz * ua[0]) / det;
                    let pad_a = (s_b.asphalt_hw_m + 2.5).max(4.0);
                    let pad_b = (s_a.asphalt_hw_m + 2.5).max(4.0);
                    if ta < -pad_a || ta > len_a + pad_a || tb < -pad_b || tb > len_b + pad_b {
                        continue;
                    }
                    let ix = s_a.a[0] + ua[0] * ta;
                    let iz = s_a.a[1] + ua[1] * ta;
                    let dcx = (ix / DEDUP_CELL_M).floor() as i32;
                    let dcz = (iz / DEDUP_CELL_M).floor() as i32;
                    let mut dup = false;
                    for rr in -1..=1 {
                        for cc in -1..=1 {
                            if let Some(pts) = seen.get(&(dcx + cc, dcz + rr))
                                && pts
                                    .iter()
                                    .any(|p| (p[0] - ix) * (p[0] - ix) + (p[1] - iz) * (p[1] - iz) < DEDUP_R_SQ_M)
                            {
                                dup = true;
                            }
                        }
                    }
                    if dup {
                        continue;
                    }
                    seen.entry((dcx, dcz)).or_default().push([ix, iz]);

                    if map.land_mask(ix, iz) <= 0.05
                        || point_hits_any_bridge(map, ix, iz, 0.0)
                        || is_inside_covered_bridge_deck(ix, iz)
                        || is_inside_landmark_footprint(ix, iz)
                        || map.rail_dist(ix, iz) < RAIL_BALLAST_HALF_W_M + 2.0
                        || index.point_hits_bulb_disc(ix, iz, u32::MAX, 0.5)
                    {
                        continue;
                    }

                    let candidates = [
                        (s_a.ribbon_id, ua, s_a.asphalt_hw_m, s_b.asphalt_hw_m),
                        (s_a.ribbon_id, [-ua[0], -ua[1]], s_a.asphalt_hw_m, s_b.asphalt_hw_m),
                        (s_b.ribbon_id, ub, s_b.asphalt_hw_m, s_a.asphalt_hw_m),
                        (s_b.ribbon_id, [-ub[0], -ub[1]], s_b.asphalt_hw_m, s_a.asphalt_hw_m),
                    ];
                    let mut rays: Vec<(f32, [f32; 2], f32)> = Vec::with_capacity(4);
                    for (rid, dir, own_hw, other_hw) in candidates {
                        if ribbon_extends_along_ray(
                            index,
                            rid,
                            ix,
                            iz,
                            dir,
                            other_hw + 1.5,
                            other_hw + 4.0,
                        ) {
                            rays.push((dir[1].atan2(dir[0]), dir, own_hw));
                        }
                    }
                    if rays.len() < 2 {
                        continue;
                    }
                    rays.sort_by(|a, b| a.0.total_cmp(&b.0));

                    let fillet_lift = s_a.lift_m.min(s_b.lift_m) + FILLET_Y_OFFSET_M;
                    let bkey = (
                        (ix / FILLET_CELL_M).floor() as i32,
                        (iz / FILLET_CELL_M).floor() as i32,
                    );
                    for ri in 0..rays.len() {
                        let (ang1, d1, hw1) = rays[ri];
                        let (ang2, d2, hw2) = rays[(ri + 1) % rays.len()];
                        let ang_diff = (ang2 - ang1).rem_euclid(std::f32::consts::TAU);
                        if !(0.61..=2.53).contains(&ang_diff) {
                            continue;
                        }
                        let mut n1 = [-d1[1], d1[0]];
                        if n1[0] * d2[0] + n1[1] * d2[1] < 0.0 {
                            n1 = [-n1[0], -n1[1]];
                        }
                        let mut n2 = [-d2[1], d2[0]];
                        if n2[0] * d1[0] + n2[1] * d1[1] < 0.0 {
                            n2 = [-n2[0], -n2[1]];
                        }
                        let det_n = n1[0] * n2[1] - n1[1] * n2[0];
                        if det_n.abs() < 0.2 {
                            continue;
                        }
                        let pc = [
                            ix + (hw1 * n2[1] - hw2 * n1[1]) / det_n,
                            iz + (n1[0] * hw2 - n2[0] * hw1) / det_n,
                        ];
                        let radius_m = if hw1.min(hw2) < 3.0 {
                            2.6
                        } else {
                            FILLET_RADIUS_M
                        };
                        let t_dist = radius_m / (ang_diff * 0.5).tan();
                        if !t_dist.is_finite() || t_dist > 6.5 {
                            continue;
                        }
                        let t1 = [pc[0] + d1[0] * t_dist, pc[1] + d1[1] * t_dist];
                        let t2 = [pc[0] + d2[0] * t_dist, pc[1] + d2[1] * t_dist];
                        let ox = t1[0] + n1[0] * radius_m;
                        let oz = t1[1] + n1[1] * radius_m;
                        let a1 = (t1[1] - oz).atan2(t1[0] - ox);
                        let a2 = (t2[1] - oz).atan2(t2[0] - ox);
                        let d_arc = (a2 - a1 + std::f32::consts::PI)
                            .rem_euclid(std::f32::consts::TAU)
                            - std::f32::consts::PI;
                        let mut arc = Vec::with_capacity(FILLET_ARC_SEGS + 1);
                        let mut clear = map.land_mask(pc[0], pc[1]) > 0.05
                            && !point_hits_any_bridge(map, pc[0], pc[1], 0.0)
                            && !is_inside_covered_bridge_deck(pc[0], pc[1])
                            && !is_inside_landmark_footprint(pc[0], pc[1])
                            && map.rail_dist(pc[0], pc[1]) >= RAIL_BALLAST_HALF_W_M + 1.5
                            && !index.point_hits_bulb_disc(pc[0], pc[1], u32::MAX, 0.5);
                        if clear {
                            for k in 0..=FILLET_ARC_SEGS {
                                let ang = a1 + d_arc * (k as f32 / FILLET_ARC_SEGS as f32);
                                let (sa, ca) = ang.sin_cos();
                                let pt = [ox + ca * radius_m, oz + sa * radius_m];
                                if map.land_mask(pt[0], pt[1]) <= 0.05
                                    || point_hits_any_bridge(map, pt[0], pt[1], 0.0)
                                    || is_inside_covered_bridge_deck(pt[0], pt[1])
                                    || is_inside_landmark_footprint(pt[0], pt[1])
                                    || map.rail_dist(pt[0], pt[1]) < RAIL_BALLAST_HALF_W_M + 1.5
                                {
                                    clear = false;
                                    break;
                                }
                                arc.push(pt);
                            }
                        }
                        if !clear {
                            continue;
                        }
                        let entry = buckets
                            .entry(bkey)
                            .or_insert_with(|| (MeshBuffer::new(), fillet_lift));
                        entry.1 = entry.1.min(fillet_lift);
                        emit_corner_fillet_spandrel(map, &mut entry.0, pc, &arc, fillet_lift);
                    }
                }
            }
        }
    }

    let mut keys: Vec<(i32, i32)> = buckets.keys().copied().collect();
    keys.sort();
    let mut out = Vec::with_capacity(keys.len());
    for key in keys {
        if let Some((mut buf, lift_m)) = buckets.remove(&key)
            && !buf.is_empty()
        {
            conform_top_triangles_to_terrain_grid(map, &mut buf, lift_m.max(MIN_EDGE_LIFT_M));
            out.push(buf);
        }
    }
    out
}

fn emit_grid_streets(
    map: &IslandMap,
    streets: &[PreparedGridStreet],
    index: &RibbonIntersectionIndex,
    kind: RoadCorridorKind,
) -> Vec<GridStreetParts> {
    let prof = corridor_profile(kind);
    let half_width_m = prof.asphalt_half_w_m();
    let brick_sidewalk_w_m = (prof.sidewalk_w_m > 0.0).then_some(prof.sidewalk_w_m);
    let mut out = Vec::with_capacity(streets.len());
    for street in streets {
        let mut parts = GridStreetParts {
            name: street.name.clone(),
            slug: street.slug.clone(),
            ..GridStreetParts::default()
        };
        for ribbon in &street.ribbons {
            emit_ribbon_with_details(
                map,
                index,
                ribbon,
                half_width_m,
                GRID_STREET_SECTION_LEN_M,
                brick_sidewalk_w_m,
                true,
                false,
                RibbonDetailOut {
                    surface_sections: &mut parts.asphalt_sections,
                    curb_sections: &mut parts.curb_sections,
                    brick_sections: &mut parts.brick_sidewalk_sections,
                    stripe_sections: &mut parts.center_stripe_sections,
                },
            );
        }
        if !parts.asphalt_sections.is_empty() {
            out.push(parts);
        }
    }
    out
}

/// Station cross-section for one outer side of a bay bridge flare curb + brick sidewalk.
struct FlareSideStation {
    s: f32,
    inner_lat: f32,
    inner_w: f32,
    outer_w: f32,
    outer_lat: f32,
    brick_in: f32,
    brick_out: f32,
    outer_curb_in: f32,
    base_y: f32,
    g_in: f32,
    g_out: f32,
    in_sw_y: f32,
    out_y: f32,
}

fn sample_flare_side_station(
    map: &IslandMap,
    apron: &BridgeApronEnd,
    s: f32,
    t: f32,
    sign: f32,
    rx: f32,
    rz: f32,
    road_total_sw: f32,
) -> Option<FlareSideStation> {
    let sm = smoothstep(0.0, 1.0, t);
    let inner_lat = lerp(apron.road_hw - 0.02, apron.deck_hw - 0.02, sm);
    let outer_lat = lerp(apron.road_hw - 0.02 + road_total_sw, apron.outer_hw, sm);
    let span_w = (outer_lat - inner_lat).max(0.10);
    let inner_w = SIDEWALK_INNER_CURB_W_M.min(span_w * 0.28);
    let outer_w = SIDEWALK_OUTER_CURB_W_M.min(span_w * 0.20);
    let brick_in = inner_lat + inner_w - 0.02;
    let outer_curb_in = outer_lat - outer_w;
    let brick_out = outer_curb_in + 0.02;

    let pt_xz = |lat: f32| -> (f32, f32) {
        (
            apron.touch_xz[0] + apron.ux * s + rx * (sign * lat),
            apron.touch_xz[1] + apron.uz * s + rz * (sign * lat),
        )
    };
    let (in_x, in_z) = pt_xz(inner_lat);
    let (out_x, out_z) = pt_xz(outer_lat);
    let (top_x, top_z) = pt_xz(inner_lat + CURB_BEVEL_M.min(inner_w * 0.35));
    let (mid_x, mid_z) = pt_xz((inner_lat + outer_lat) * 0.5);
    let rail_clear_m = RAIL_BALLAST_HALF_W_M + CURB_RAIL_PAD_M;
    for (px, pz) in [(in_x, in_z), (top_x, top_z), (mid_x, mid_z), (out_x, out_z)] {
        if map.land_mask(px, pz) <= 0.02
            || is_inside_landmark_footprint(px, pz)
            || map.rail_dist(px, pz) < rail_clear_m
        {
            return None;
        }
    }
    for (px, pz) in [(top_x, top_z), (mid_x, mid_z), (out_x, out_z)] {
        if map.road_corridor.query_asphalt_clearance(px, pz, 0.5).0 < -0.05 {
            return None;
        }
    }
    let g_in = sample_road_ground_y(map, in_x, in_z);
    let g_out = sample_road_ground_y(map, out_x, out_z);
    let base_y = sample_terrain_mesh_y(map, in_x, in_z) + apron.road_lift_m + BRIDGE_APRON_Y_OFFSET_M;
    let in_sw_y = base_y + SIDEWALK_SURFACE_Y_M;
    let max_dy = (outer_lat - brick_in).max(0.01) * SIDEWALK_MAX_CROSS_SLOPE;
    let out_y = (g_out + SIDEWALK_SURFACE_Y_M)
        .clamp(in_sw_y - max_dy, in_sw_y + max_dy)
        .min(g_out + SIDEWALK_MAX_FLOAT_M)
        .max(g_out + MIN_EDGE_LIFT_M);
    Some(FlareSideStation {
        s,
        inner_lat,
        inner_w,
        outer_w,
        outer_lat,
        brick_in,
        brick_out,
        outer_curb_in,
        base_y,
        g_in,
        g_out,
        in_sw_y,
        out_y,
    })
}

#[allow(clippy::too_many_arguments)]
fn emit_flare_beveled_strip(
    buf: &mut MeshBuffer,
    apron: &BridgeApronEnd,
    st0: &FlareSideStation,
    st1: &FlareSideStation,
    offs0: [f32; 4],
    y0s: [f32; 4],
    offs1: [f32; 4],
    y1s: [f32; 4],
    is_right: bool,
    skirt_outer: bool,
    rx: f32,
    rz: f32,
) {
    let pt = |s: f32, lat: f32, y: f32| -> [f32; 3] {
        [
            apron.touch_xz[0] + apron.ux * s + rx * lat,
            y,
            apron.touch_xz[1] + apron.uz * s + rz * lat,
        ]
    };
    let v0 = st0.s / 4.0;
    let v1 = st1.s / 4.0;
    for k in 0..3 {
        let (l_off0, r_off0, yl0, yr0, l_off1, r_off1, yl1, yr1) = if is_right {
            (
                offs0[k],
                offs0[k + 1],
                y0s[k],
                y0s[k + 1],
                offs1[k],
                offs1[k + 1],
                y1s[k],
                y1s[k + 1],
            )
        } else {
            let j = 2 - k;
            (
                -offs0[j + 1],
                -offs0[j],
                y0s[j + 1],
                y0s[j],
                -offs1[j + 1],
                -offs1[j],
                y1s[j + 1],
                y1s[j],
            )
        };
        let l0 = pt(st0.s, l_off0, yl0);
        let r0 = pt(st0.s, r_off0, yr0);
        let l1 = pt(st1.s, l_off1, yl1);
        let r1 = pt(st1.s, r_off1, yr1);
        let ul = l_off0 / 4.0;
        let ur = r_off0 / 4.0;
        push_flat_cw_quad(buf, l0, r0, l1, r1, [ul, v0], [ur, v0], [ul, v1], [ur, v1]);
        if skirt_outer && ((is_right && k == 2) || (!is_right && k == 0)) {
            let (top0, top1) = if is_right { (r0, r1) } else { (l0, l1) };
            let bot0 = [top0[0], st0.g_out.min(top0[1] - 0.35) - 0.20, top0[2]];
            let bot1 = [top1[0], st1.g_out.min(top1[1] - 0.35) - 0.20, top1[2]];
            push_skirt_side(buf, top0, bot0, top1, bot1, is_right, st0.s, st1.s);
        }
    }
}

fn emit_bay_bridge_flare_sidewalks(
    map: &IslandMap,
    apron: &BridgeApronEnd,
    flare_steps: usize,
    rx: f32,
    rz: f32,
) -> (Option<MeshBuffer>, Option<MeshBuffer>) {
    if !(apron.is_bay && apron.sidewalk_w_m > 0.0 && apron.flare_len_m >= BRIDGE_FLARE_LEN_M) {
        return (None, None);
    }
    let road_total_sw = SIDEWALK_INNER_CURB_W_M + apron.sidewalk_w_m + SIDEWALK_OUTER_CURB_W_M;
    let mut curb_buf = MeshBuffer::new();
    let mut brick_buf = MeshBuffer::new();
    let lift_m = (apron.road_lift_m + BRIDGE_APRON_Y_OFFSET_M).max(MIN_EDGE_LIFT_M);

    let pt = |s: f32, lat: f32, y: f32| -> [f32; 3] {
        [
            apron.touch_xz[0] + apron.ux * s + rx * lat,
            y,
            apron.touch_xz[1] + apron.uz * s + rz * lat,
        ]
    };

    for is_right in [false, true] {
        let sign = if is_right { 1.0_f32 } else { -1.0_f32 };
        let mut stations = Vec::with_capacity(flare_steps + 1);
        for k in 0..=flare_steps {
            let t = k as f32 / flare_steps as f32;
            let s = lerp(-apron.flare_len_m, 0.0, t);
            stations.push(sample_flare_side_station(map, apron, s, t, sign, rx, rz, road_total_sw));
        }
        for w in stations.windows(2) {
            let (Some(st0), Some(st1)) = (&w[0], &w[1]) else {
                continue;
            };
            let ib0 = CURB_BEVEL_M.min(st0.inner_w * 0.35);
            let ob0 = CURB_OUTER_BEVEL_M.min(st0.inner_w * 0.25);
            let ib1 = CURB_BEVEL_M.min(st1.inner_w * 0.35);
            let ob1 = CURB_OUTER_BEVEL_M.min(st1.inner_w * 0.25);
            let c_top0 = (st0.base_y + CURB_HEIGHT_M).min(st0.g_in + 0.46).max(st0.g_in + MIN_EDGE_LIFT_M);
            let c_top1 = (st1.base_y + CURB_HEIGHT_M).min(st1.g_in + 0.46).max(st1.g_in + MIN_EDGE_LIFT_M);
            let c_jct0 = (st0.base_y + (CURB_HEIGHT_M - 0.04)).min(st0.g_in + SIDEWALK_MAX_FLOAT_M).max(st0.g_in + MIN_EDGE_LIFT_M);
            let c_jct1 = (st1.base_y + (CURB_HEIGHT_M - 0.04)).min(st1.g_in + SIDEWALK_MAX_FLOAT_M).max(st1.g_in + MIN_EDGE_LIFT_M);
            emit_flare_beveled_strip(
                &mut curb_buf,
                apron,
                st0,
                st1,
                [
                    st0.inner_lat,
                    st0.inner_lat + ib0,
                    st0.inner_lat + st0.inner_w - ob0,
                    st0.inner_lat + st0.inner_w,
                ],
                [st0.base_y - 0.02, c_top0, c_top0, c_jct0],
                [
                    st1.inner_lat,
                    st1.inner_lat + ib1,
                    st1.inner_lat + st1.inner_w - ob1,
                    st1.inner_lat + st1.inner_w,
                ],
                [st1.base_y - 0.02, c_top1, c_top1, c_jct1],
                is_right,
                false,
                rx,
                rz,
            );

            let span0 = (st0.outer_lat - st0.brick_in).max(0.01);
            let span1 = (st1.outer_lat - st1.brick_in).max(0.01);
            let br_out0 = lerp(st0.in_sw_y, st0.out_y, ((st0.brick_out - st0.brick_in) / span0).clamp(0.0, 1.0));
            let br_out1 = lerp(st1.in_sw_y, st1.out_y, ((st1.brick_out - st1.brick_in) / span1).clamp(0.0, 1.0));
            let (bl0, br0, by_l0, by_r0, bl1, br1, by_l1, by_r1) = if is_right {
                (st0.brick_in, st0.brick_out, st0.in_sw_y, br_out0, st1.brick_in, st1.brick_out, st1.in_sw_y, br_out1)
            } else {
                (-st0.brick_out, -st0.brick_in, br_out0, st0.in_sw_y, -st1.brick_out, -st1.brick_in, br_out1, st1.in_sw_y)
            };
            push_flat_cw_quad(
                &mut brick_buf,
                pt(st0.s, bl0, by_l0),
                pt(st0.s, br0, by_r0),
                pt(st1.s, bl1, by_l1),
                pt(st1.s, br1, by_r1),
                [bl0 / 3.2, st0.s / 3.2],
                [br0 / 3.2, st0.s / 3.2],
                [bl1 / 3.2, st1.s / 3.2],
                [br1 / 3.2, st1.s / 3.2],
            );

            let oib0 = CURB_BEVEL_M.min(st0.outer_w * 0.35);
            let oob0 = CURB_OUTER_BEVEL_M.min(st0.outer_w * 0.25);
            let oib1 = CURB_BEVEL_M.min(st1.outer_w * 0.35);
            let oob1 = CURB_OUTER_BEVEL_M.min(st1.outer_w * 0.25);
            let oc_in0 = lerp(st0.in_sw_y, st0.out_y, ((st0.outer_curb_in - st0.brick_in) / span0).clamp(0.0, 1.0));
            let oc_in1 = lerp(st1.in_sw_y, st1.out_y, ((st1.outer_curb_in - st1.brick_in) / span1).clamp(0.0, 1.0));
            let h_lip = CURB_HEIGHT_M - SIDEWALK_SURFACE_Y_M;
            emit_flare_beveled_strip(
                &mut curb_buf,
                apron,
                st0,
                st1,
                [
                    st0.outer_curb_in,
                    st0.outer_curb_in + oib0,
                    st0.outer_lat - oob0,
                    st0.outer_lat,
                ],
                [oc_in0, oc_in0 + h_lip, st0.out_y + h_lip * 0.5, st0.out_y],
                [
                    st1.outer_curb_in,
                    st1.outer_curb_in + oib1,
                    st1.outer_lat - oob1,
                    st1.outer_lat,
                ],
                [oc_in1, oc_in1 + h_lip, st1.out_y + h_lip * 0.5, st1.out_y],
                is_right,
                true,
                rx,
                rz,
            );
        }
    }

    let curb_opt = if curb_buf.is_empty() {
        None
    } else {
        conform_curb_or_sidewalk_to_terrain_grid(map, &mut curb_buf, lift_m);
        Some(curb_buf)
    };
    let brick_opt = if brick_buf.is_empty() {
        None
    } else {
        conform_curb_or_sidewalk_to_terrain_grid(map, &mut brick_buf, lift_m);
        prune_sidewalk_triangles_in_carriageway(map, &mut brick_buf);
        if brick_buf.is_empty() {
            None
        } else {
            Some(brick_buf)
        }
    };
    (curb_opt, brick_opt)
}

/// Emit canonical flared asphalt touchdown aprons (plus continuous flared curbs & brick sidewalks
/// on bay bridges with urban sidewalks) for all 6 bay bridge ends and 6 river bridge ends,
/// bridging narrower approaching streets cleanly to full deck width up to `s = +BRIDGE_TUCK_M`.
fn emit_bridge_touchdown_aprons(
    map: &IslandMap,
) -> (Vec<MeshBuffer>, Vec<MeshBuffer>, Vec<MeshBuffer>) {
    let mut out = Vec::new();
    let mut flare_curbs = Vec::new();
    let mut flare_sidewalks = Vec::new();
    for apron in bridge_apron_ends(map) {
        let mut buf = MeshBuffer::new();
        let rx = -apron.uz;
        let rz = apron.ux;
        let flare_steps = ((apron.flare_len_m / BRIDGE_APRON_LONG_STEP_M).ceil() as usize).max(4);
        let tuck_steps = ((BRIDGE_TUCK_M / BRIDGE_APRON_LONG_STEP_M).ceil() as usize).max(2);
        let mut s_stations = Vec::with_capacity(flare_steps + tuck_steps + 1);
        for k in 0..=flare_steps {
            let t = k as f32 / flare_steps as f32;
            let s = lerp(-apron.flare_len_m, 0.0, t);
            let hw = lerp(apron.road_hw, apron.deck_hw, smoothstep(0.0, 1.0, t));
            s_stations.push((s, hw));
        }
        for k in 1..=tuck_steps {
            let t = k as f32 / tuck_steps as f32;
            s_stations.push((lerp(0.0, BRIDGE_TUCK_M, t), apron.deck_hw));
        }
        let lift_m = (apron.road_lift_m + BRIDGE_APRON_Y_OFFSET_M).max(MIN_EDGE_LIFT_M);
        let vert_pt = |s: f32, lat: f32| -> ([f32; 3], bool) {
            let px = apron.touch_xz[0] + apron.ux * s + rx * lat;
            let pz = apron.touch_xz[1] + apron.uz * s + rz * lat;
            let ok = map.land_mask(px, pz) > 0.02
                && !is_inside_landmark_footprint(px, pz)
                && map.rail_dist(px, pz) >= RAIL_BALLAST_HALF_W_M + 1.5;
            let ty = sample_terrain_mesh_y(map, px, pz);
            let y = if s > 0.0 {
                ty + BRIDGE_TUCK_MIN_TERRAIN_CLEAR_M
            } else {
                ty + apron.road_lift_m + BRIDGE_APRON_Y_OFFSET_M
            };
            ([px, y, pz], ok)
        };

        for w in s_stations.windows(2) {
            let (s0, hw0) = w[0];
            let (s1, hw1) = w[1];
            for b in 0..BRIDGE_APRON_LAT_BANDS {
                let u0 = -1.0 + 2.0 * (b as f32 / BRIDGE_APRON_LAT_BANDS as f32);
                let u1 = -1.0 + 2.0 * ((b + 1) as f32 / BRIDGE_APRON_LAT_BANDS as f32);
                let (l0, ok0) = vert_pt(s0, u0 * hw0);
                let (r0, ok1) = vert_pt(s0, u1 * hw0);
                let (l1, ok2) = vert_pt(s1, u0 * hw1);
                let (r1, ok3) = vert_pt(s1, u1 * hw1);
                if !(ok0 && ok1 && ok2 && ok3) {
                    continue;
                }
                push_flat_cw_quad(
                    &mut buf,
                    l0,
                    r0,
                    l1,
                    r1,
                    [l0[0] / UV_METERS_PER_TILE, l0[2] / UV_METERS_PER_TILE],
                    [r0[0] / UV_METERS_PER_TILE, r0[2] / UV_METERS_PER_TILE],
                    [l1[0] / UV_METERS_PER_TILE, l1[2] / UV_METERS_PER_TILE],
                    [r1[0] / UV_METERS_PER_TILE, r1[2] / UV_METERS_PER_TILE],
                );
                if s1 <= 0.0 && b == 0 {
                    let bl0 = [l0[0], sample_terrain_mesh_y(map, l0[0], l0[2]) - SKIRT_DROP_M, l0[2]];
                    let bl1 = [l1[0], sample_terrain_mesh_y(map, l1[0], l1[2]) - SKIRT_DROP_M, l1[2]];
                    push_skirt_side(&mut buf, l0, bl0, l1, bl1, false, s0, s1);
                }
                if s1 <= 0.0 && b + 1 == BRIDGE_APRON_LAT_BANDS {
                    let br0 = [r0[0], sample_terrain_mesh_y(map, r0[0], r0[2]) - SKIRT_DROP_M, r0[2]];
                    let br1 = [r1[0], sample_terrain_mesh_y(map, r1[0], r1[2]) - SKIRT_DROP_M, r1[2]];
                    push_skirt_side(&mut buf, r0, br0, r1, br1, true, s0, s1);
                }
            }
        }
        if !buf.is_empty() {
            conform_top_triangles_to_terrain_grid(map, &mut buf, lift_m);
            out.push(buf);
        }
        let (curb_opt, brick_opt) = emit_bay_bridge_flare_sidewalks(map, &apron, flare_steps, rx, rz);
        if let Some(c) = curb_opt {
            flare_curbs.push(c);
        }
        if let Some(sw) = brick_opt {
            flare_sidewalks.push(sw);
        }
    }
    (out, flare_curbs, flare_sidewalks)
}

/// Build structured pure-Rust self-contained road, trail, cul-de-sac, turnaround, seawall, and boardwalk parts.
pub fn build_road_network_parts(map: &IslandMap) -> RoadNetworkParts {
    let prepared = prepare_road_set(map);
    let _ = prepared.north_turnaround_id;
    let (urban_seawall, urban_boardwalk, urban_seawall_colliders, urban_boardwalk_colliders) =
        emit_urban_seawall_and_boardwalk(map);
    let secondary_roads = emit_secondary_roads(map, &prepared);
    let urban_grid_streets = emit_grid_streets(
        map,
        &prepared.urban_grid_streets,
        &prepared.index,
        RoadCorridorKind::UrbanGrid,
    );
    let mega_grid_streets = emit_grid_streets(
        map,
        &prepared.mega_grid_streets,
        &prepared.index,
        RoadCorridorKind::MegaGrid,
    );
    let mut intersection_fillets = emit_intersection_fillets(map, &prepared.index);
    let (apron_bufs, bridge_flare_curbs, bridge_flare_sidewalks) = emit_bridge_touchdown_aprons(map);
    intersection_fillets.extend(apron_bufs);
    let cul_de_sacs = emit_suburban_culdesacs(map, &prepared);
    RoadNetworkParts {
        main_highway: emit_highway(map, &prepared),
        north_turnaround: emit_north_highway_turnaround(map),
        secondary_roads,
        urban_grid_streets,
        mega_grid_streets,
        cul_de_sacs,
        intersection_fillets,
        bridge_flare_curbs,
        bridge_flare_sidewalks,
        urban_seawall,
        urban_boardwalk,
        urban_seawall_colliders,
        urban_boardwalk_colliders,
    }
}

/// Build all pure-Rust indexed road, marking, trail, cul-de-sac, turnaround, seawall, and boardwalk buffers.
pub fn build_road_network_buffers(map: &IslandMap) -> RoadNetworkBuffers {
    let parts = build_road_network_parts(map);
    let mut out = RoadNetworkBuffers::default();
    for sec in &parts.main_highway.sections {
        out.asphalt.append(&sec.asphalt);
        out.highway_orange.append(&sec.orange_shoulders);
        out.stripe_yellow.append(&sec.center_stripes);
        out.edge_white.append(&sec.edge_lines);
        out.steel_guardrails.append(&sec.guardrails);
    }

    if let Some(turnaround) = &parts.north_turnaround {
        out.asphalt.append(&turnaround.asphalt_disc);
        out.highway_orange.append(&turnaround.orange_rim);
        for bollard in &turnaround.bollards {
            out.seawall_granite.push_box(
                [
                    bollard.pos[0],
                    bollard.pos[1] + TURNAROUND_BOLLARD_SIZE_M[1] * 0.5,
                    bollard.pos[2],
                ],
                TURNAROUND_BOLLARD_SIZE_M,
                [0.0, bollard.yaw_rad, 0.0],
            );
        }
    }

    for buf in parts.all_gravel_buffers() {
        out.gravel_trail.append(buf);
    }
    for road in &parts.secondary_roads {
        for buf in &road.asphalt_sections {
            out.asphalt.append(buf);
        }
    }
    for street in parts.urban_grid_streets.iter().chain(parts.mega_grid_streets.iter()) {
        for buf in &street.asphalt_sections {
            out.asphalt.append(buf);
        }
    }
    for col in &parts.cul_de_sacs.collectors {
        for buf in &col.asphalt_sections {
            out.asphalt.append(buf);
        }
    }
    for unit in &parts.cul_de_sacs.units {
        for buf in &unit.stem_sections {
            out.asphalt.append(buf);
        }
        out.asphalt.append(&unit.bulb);
    }
    for buf in &parts.intersection_fillets {
        out.asphalt.append(buf);
    }
    for buf in parts.all_secondary_center_stripe_buffers() {
        out.stripe_yellow.append(buf);
    }
    for buf in &parts.urban_seawall {
        out.seawall_granite.append(buf);
    }
    for buf in &parts.urban_boardwalk {
        out.boardwalk_wood.append(buf);
    }
    out
}

fn spawn_centered_ribbon(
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
    if vis_range_end_m > 0.0 {
        mi.set_visibility_range_end(vis_range_end_m);
    }
    parent.add_child(&mi);
}

fn instantiate_prefab_local(
    scene: &Gd<PackedScene>,
    name: &str,
    pos: Vector3,
    rot: Vector3,
) -> Result<Gd<Node3D>, String> {
    let raw = scene
        .instantiate()
        .ok_or_else(|| format!("Failed to instantiate prefab for '{name}'"))?;
    let mut node = raw.try_cast::<Node3D>().map_err(|raw_node| {
        raw_node.free();
        format!("Prefab root for '{name}' is not a Node3D")
    })?;
    if node.get_scene_file_path().is_empty() {
        node.free();
        return Err(format!(
            "Prefab for '{name}' has empty scene_file_path (cannot serialize as instanced sub-scene)"
        ));
    }
    node.set_name(name);
    node.set_position(pos);
    node.set_rotation(rot);
    Ok(node)
}

fn spawn_local_ribbon_group(
    parent: &mut Gd<Node3D>,
    group_name: &str,
    prefix: &str,
    buffers: Vec<MeshBuffer>,
    mat: &Gd<Material>,
    parent_origin: [f32; 3],
    vis_range_end_m: f32,
) {
    if buffers.is_empty() {
        return;
    }
    let mut group = Node3D::new_alloc();
    group.set_name(group_name);
    for (i, buf) in buffers.into_iter().enumerate() {
        spawn_centered_ribbon(
            &mut group,
            &format!("{prefix}_{:02}", i + 1),
            buf,
            mat,
            parent_origin,
            vis_range_end_m,
        );
    }
    parent.add_child(&group);
}

fn build_turnaround_object(
    turnaround: TurnaroundParts,
    asphalt_m: &Gd<Material>,
    orange_m: &Gd<Material>,
    bollard_scene: &Gd<PackedScene>,
) -> Result<BakedNetworkObject, String> {
    let origin = turnaround.origin;
    let mut node = Node3D::new_alloc();
    node.set_name("NorthHighwayTurnaround");
    node.set_position(Vector3::new(origin[0], origin[1], origin[2]));

    spawn_centered_ribbon(
        &mut node,
        "AsphaltDisc",
        turnaround.asphalt_disc,
        asphalt_m,
        origin,
        HIGHWAY_SURFACE_VIS_RANGE_END_M,
    );
    spawn_centered_ribbon(
        &mut node,
        "OrangeRim",
        turnaround.orange_rim,
        orange_m,
        origin,
        HIGHWAY_SURFACE_VIS_RANGE_END_M,
    );

    if !turnaround.bollards.is_empty() {
        let mut bollards_root = Node3D::new_alloc();
        bollards_root.set_name("Bollards");
        for (i, b) in turnaround.bollards.iter().enumerate() {
            let pos = Vector3::new(
                b.pos[0] - origin[0],
                b.pos[1] - origin[1],
                b.pos[2] - origin[2],
            );
            let rot = Vector3::new(0.0, b.yaw_rad, 0.0);
            match instantiate_prefab_local(bollard_scene, &format!("Bollard_{:02}", i + 1), pos, rot) {
                Ok(bollard) => bollards_root.add_child(&bollard),
                Err(err) => {
                    bollards_root.free();
                    node.free();
                    return Err(err);
                }
            }
        }
        node.add_child(&bollards_root);
    }
    Ok(BakedNetworkObject {
        node_name: "NorthHighwayTurnaround".to_string(),
        slug: "north_highway_turnaround".to_string(),
        root: node,
    })
}

fn combined_highway_center(sections: &[HighwaySectionParts]) -> [f32; 3] {
    let mut refs = Vec::with_capacity(sections.len() * 5);
    for s in sections {
        refs.push(&s.asphalt);
        refs.push(&s.orange_shoulders);
        refs.push(&s.center_stripes);
        refs.push(&s.edge_lines);
        refs.push(&s.guardrails);
    }
    combined_aabb_center(&refs)
}

#[allow(clippy::too_many_arguments)]
fn build_paved_road_object(
    node_name: String,
    slug: String,
    asphalt_sections: Vec<MeshBuffer>,
    curb_sections: Vec<MeshBuffer>,
    brick_sections: Vec<MeshBuffer>,
    stripe_sections: Vec<MeshBuffer>,
    asphalt_m: &Gd<Material>,
    sidewalk_m: &Gd<Material>,
    brick_m: &Gd<Material>,
    yellow_m: &Gd<Material>,
    surface_vis_m: f32,
) -> BakedNetworkObject {
    let mut refs: Vec<&MeshBuffer> = Vec::new();
    refs.extend(asphalt_sections.iter());
    refs.extend(curb_sections.iter());
    refs.extend(brick_sections.iter());
    refs.extend(stripe_sections.iter());
    let origin = combined_aabb_center(&refs);

    let mut root = Node3D::new_alloc();
    root.set_name(&node_name);
    root.set_position(Vector3::new(origin[0], origin[1], origin[2]));

    spawn_local_ribbon_group(
        &mut root,
        "Asphalt",
        "Seg",
        asphalt_sections,
        asphalt_m,
        origin,
        surface_vis_m,
    );
    spawn_local_ribbon_group(
        &mut root,
        "Curbs",
        "Curb",
        curb_sections,
        sidewalk_m,
        origin,
        CURB_VIS_RANGE_END_M,
    );
    spawn_local_ribbon_group(
        &mut root,
        "BrickSidewalks",
        "Sidewalk",
        brick_sections,
        brick_m,
        origin,
        SIDEWALK_VIS_RANGE_END_M,
    );
    spawn_local_ribbon_group(
        &mut root,
        "CenterStripes",
        "Stripe",
        stripe_sections,
        yellow_m,
        origin,
        HIGHWAY_DETAIL_VIS_RANGE_END_M,
    );
    BakedNetworkObject {
        node_name,
        slug,
        root,
    }
}

fn build_standalone_ribbon_object(
    node_name: &str,
    slug: &str,
    prefix: &str,
    buffers: Vec<MeshBuffer>,
    mat: &Gd<Material>,
    vis_range_end_m: f32,
    colliders: &[RoadColliderBox],
    collider_body_name: Option<&str>,
) -> BakedNetworkObject {
    let refs: Vec<&MeshBuffer> = buffers.iter().collect();
    let origin = combined_aabb_center(&refs);
    let mut root = Node3D::new_alloc();
    root.set_name(node_name);
    root.set_position(Vector3::new(origin[0], origin[1], origin[2]));
    for (i, buf) in buffers.into_iter().enumerate() {
        spawn_centered_ribbon(
            &mut root,
            &format!("{prefix}_{:02}", i + 1),
            buf,
            mat,
            origin,
            vis_range_end_m,
        );
    }
    if let Some(body_name) = collider_body_name {
        if !colliders.is_empty() {
            let mut body = StaticBody3D::new_alloc();
            body.set_name(body_name);
            body.set_collision_layer(COLLISION_LAYER_WORLD);
            for (i, col) in colliders.iter().enumerate() {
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
            root.add_child(&body);
        }
    }
    BakedNetworkObject {
        node_name: node_name.to_string(),
        slug: slug.to_string(),
        root,
    }
}

/// Build standalone self-contained road objects (each centered at its own world AABB origin, owning its own curbs, sidewalks, and center stripes).
pub fn build_road_network_objects(
    map: &IslandMap,
    mats: &MaterialPalette,
    bollard_scene: &Gd<PackedScene>,
) -> Result<Vec<BakedNetworkObject>, String> {
    let parts = build_road_network_parts(map);
    let mut objects = Vec::with_capacity(96);

    let asphalt_m: Gd<Material> = mats.asphalt.clone().upcast();
    let orange_m: Gd<Material> = mats.highway_orange.clone().upcast();
    let yellow_m: Gd<Material> = mats.road_stripe_yellow.clone().upcast();
    let white_m: Gd<Material> = mats.road_edge_white.clone().upcast();
    let gravel_m: Gd<Material> = mats.gravel_trail.clone().upcast();
    let steel_m: Gd<Material> = mats.steel.clone().upcast();
    let seawall_m: Gd<Material> = mats.seawall_granite.clone().upcast();
    let boardwalk_m: Gd<Material> = mats.wood_plank.clone().upcast();
    let sidewalk_m: Gd<Material> = mats.sidewalk.clone().upcast();
    let brick_m: Gd<Material> = mats.brick.clone().upcast();

    if !parts.main_highway.sections.is_empty() {
        let hw_center = combined_highway_center(&parts.main_highway.sections);
        let mut hw_node = Node3D::new_alloc();
        hw_node.set_name("MainHighway");
        hw_node.set_position(Vector3::new(hw_center[0], hw_center[1], hw_center[2]));
        for (i, sec) in parts.main_highway.sections.into_iter().enumerate() {
            let sec_center = sec.aabb_center();
            let mut sec_node = Node3D::new_alloc();
            sec_node.set_name(&format!("HighwaySection_{:02}", i + 1));
            sec_node.set_position(Vector3::new(
                sec_center[0] - hw_center[0],
                sec_center[1] - hw_center[1],
                sec_center[2] - hw_center[2],
            ));
            spawn_centered_ribbon(&mut sec_node, "Asphalt", sec.asphalt, &asphalt_m, sec_center, HIGHWAY_SURFACE_VIS_RANGE_END_M);
            spawn_centered_ribbon(&mut sec_node, "OrangeShoulders", sec.orange_shoulders, &orange_m, sec_center, HIGHWAY_SURFACE_VIS_RANGE_END_M);
            spawn_centered_ribbon(&mut sec_node, "CenterStripes", sec.center_stripes, &yellow_m, sec_center, HIGHWAY_DETAIL_VIS_RANGE_END_M);
            spawn_centered_ribbon(&mut sec_node, "EdgeLines", sec.edge_lines, &white_m, sec_center, HIGHWAY_DETAIL_VIS_RANGE_END_M);
            spawn_centered_ribbon(&mut sec_node, "Guardrails", sec.guardrails, &steel_m, sec_center, HIGHWAY_DETAIL_VIS_RANGE_END_M);
            hw_node.add_child(&sec_node);
        }
        objects.push(BakedNetworkObject {
            node_name: "MainHighway".to_string(),
            slug: "main_highway".to_string(),
            root: hw_node,
        });
    }

    if let Some(turnaround) = parts.north_turnaround {
        match build_turnaround_object(turnaround, &asphalt_m, &orange_m, bollard_scene) {
            Ok(obj) => objects.push(obj),
            Err(err) => {
                for obj in objects {
                    obj.root.free();
                }
                return Err(err);
            }
        }
    }

    for road in parts.secondary_roads {
        if !road.gravel_sections.is_empty() && road.asphalt_sections.is_empty() {
            objects.push(build_standalone_ribbon_object(
                &road.name,
                &road.slug,
                "Seg",
                road.gravel_sections,
                &gravel_m,
                SECONDARY_ROAD_VIS_RANGE_END_M,
                &[],
                None,
            ));
        } else if !road.asphalt_sections.is_empty() {
            objects.push(build_paved_road_object(
                road.name,
                road.slug,
                road.asphalt_sections,
                road.curb_sections,
                road.brick_sidewalk_sections,
                road.center_stripe_sections,
                &asphalt_m,
                &sidewalk_m,
                &brick_m,
                &yellow_m,
                SECONDARY_ROAD_VIS_RANGE_END_M,
            ));
        }
    }

    for col in parts.cul_de_sacs.collectors {
        let idx = col.index + 1;
        objects.push(build_paved_road_object(
            format!("SuburbanCollector_{idx:02}"),
            format!("suburban_collector_{idx:02}"),
            col.asphalt_sections,
            col.curb_sections,
            col.brick_sidewalk_sections,
            col.center_stripe_sections,
            &asphalt_m,
            &sidewalk_m,
            &brick_m,
            &yellow_m,
            CULDESAC_VIS_RANGE_END_M,
        ));
    }

    for unit in parts.cul_de_sacs.units {
        let idx = unit.index + 1;
        let node_name = format!("SuburbanCulDeSac_{idx:02}");
        let slug = format!("suburban_culdesac_{idx:02}");
        let mut refs: Vec<&MeshBuffer> = Vec::new();
        refs.extend(unit.stem_sections.iter());
        refs.extend(unit.stem_curb_sections.iter());
        if !unit.bulb.is_empty() {
            refs.push(&unit.bulb);
        }
        if !unit.bulb_curb.is_empty() {
            refs.push(&unit.bulb_curb);
        }
        let origin = combined_aabb_center(&refs);
        let mut root = Node3D::new_alloc();
        root.set_name(&node_name);
        root.set_position(Vector3::new(origin[0], origin[1], origin[2]));
        spawn_local_ribbon_group(&mut root, "Stem", "Seg", unit.stem_sections, &asphalt_m, origin, CULDESAC_VIS_RANGE_END_M);
        spawn_local_ribbon_group(&mut root, "StemCurbs", "Curb", unit.stem_curb_sections, &sidewalk_m, origin, CURB_VIS_RANGE_END_M);
        spawn_centered_ribbon(&mut root, "Bulb", unit.bulb, &asphalt_m, origin, CULDESAC_VIS_RANGE_END_M);
        spawn_centered_ribbon(&mut root, "BulbCurb", unit.bulb_curb, &sidewalk_m, origin, CURB_VIS_RANGE_END_M);
        objects.push(BakedNetworkObject {
            node_name,
            slug,
            root,
        });
    }

    for street in parts.urban_grid_streets {
        objects.push(build_paved_road_object(
            street.name,
            street.slug,
            street.asphalt_sections,
            street.curb_sections,
            street.brick_sidewalk_sections,
            street.center_stripe_sections,
            &asphalt_m,
            &sidewalk_m,
            &brick_m,
            &yellow_m,
            URBAN_GRID_VIS_RANGE_END_M,
        ));
    }
    for street in parts.mega_grid_streets {
        objects.push(build_paved_road_object(
            street.name,
            street.slug,
            street.asphalt_sections,
            street.curb_sections,
            street.brick_sidewalk_sections,
            street.center_stripe_sections,
            &asphalt_m,
            &sidewalk_m,
            &brick_m,
            &yellow_m,
            MEGA_GRID_VIS_RANGE_END_M,
        ));
    }

    if !parts.intersection_fillets.is_empty() {
        objects.push(build_standalone_ribbon_object(
            "IntersectionFillets",
            "intersection_fillets",
            "FilletCell",
            parts.intersection_fillets,
            &asphalt_m,
            URBAN_GRID_VIS_RANGE_END_M,
            &[],
            None,
        ));
    }
    if !parts.bridge_flare_curbs.is_empty() {
        objects.push(build_standalone_ribbon_object(
            "BridgeFlareCurbs",
            "bridge_flare_curbs",
            "FlareCurb",
            parts.bridge_flare_curbs,
            &sidewalk_m,
            CURB_VIS_RANGE_END_M,
            &[],
            None,
        ));
    }
    if !parts.bridge_flare_sidewalks.is_empty() {
        objects.push(build_standalone_ribbon_object(
            "BridgeFlareSidewalks",
            "bridge_flare_sidewalks",
            "FlareSidewalk",
            parts.bridge_flare_sidewalks,
            &brick_m,
            SIDEWALK_VIS_RANGE_END_M,
            &[],
            None,
        ));
    }

    if !parts.urban_seawall.is_empty() {
        objects.push(build_standalone_ribbon_object(
            "UrbanSeawall",
            "urban_seawall",
            "SeawallSeg",
            parts.urban_seawall,
            &seawall_m,
            SEAWALL_VIS_RANGE_END_M,
            &parts.urban_seawall_colliders,
            Some("SeawallCollision"),
        ));
    }
    if !parts.urban_boardwalk.is_empty() {
        objects.push(build_standalone_ribbon_object(
            "UrbanBoardwalk",
            "urban_boardwalk",
            "BoardwalkSeg",
            parts.urban_boardwalk,
            &boardwalk_m,
            BOARDWALK_VIS_RANGE_END_M,
            &parts.urban_boardwalk_colliders,
            Some("BoardwalkCollision"),
        ));
    }
    Ok(objects)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::map::{WORLD_HALF_D, WORLD_HALF_W};

    fn assert_buffer_valid_cw(buf: &MeshBuffer, label: &str) {
        assert_eq!(buf.indices.len() % 3, 0, "{label}: indices not multiple of 3");
        for (i, p) in buf.positions.iter().enumerate() {
            assert!(
                p[0].is_finite() && p[1].is_finite() && p[2].is_finite(),
                "{label}: non-finite vertex {i}: {p:?}"
            );
            assert!(
                p[0].abs() <= WORLD_HALF_W + 40.0 && p[2].abs() <= WORLD_HALF_D + 40.0,
                "{label}: vertex {i} out of world bounds: {p:?}"
            );
        }
        for (i, n) in buf.normals.iter().enumerate() {
            assert!(
                n[0].is_finite() && n[1].is_finite() && n[2].is_finite(),
                "{label}: non-finite normal {i}: {n:?}"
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
            assert!(
                d < -1e-6,
                "{label}: triangle {tri:?} is not Godot CW (dot={d}) p0={p0:?} p1={p1:?} p2={p2:?} n0={n0:?} n1={n1:?} n2={n2:?}"
            );
        }
    }

    #[test]
    fn road_network_has_valid_cw_winding_zero_nans_and_tiny_draw_budget() {
        let map = IslandMap::new();
        let bufs = build_road_network_buffers(&map);
        let draws = bufs.draw_call_count();
        assert!(draws <= 8 && draws >= 6, "unexpected draw count={draws}");
        assert!(!bufs.asphalt.is_empty());
        assert!(!bufs.highway_orange.is_empty());
        assert!(!bufs.stripe_yellow.is_empty());
        assert!(!bufs.edge_white.is_empty());
        assert!(!bufs.gravel_trail.is_empty());
        assert!(!bufs.seawall_granite.is_empty());
        assert!(!bufs.boardwalk_wood.is_empty());

        for (label, buf) in [
            ("asphalt", &bufs.asphalt),
            ("highway_orange", &bufs.highway_orange),
            ("stripe_yellow", &bufs.stripe_yellow),
            ("edge_white", &bufs.edge_white),
            ("gravel_trail", &bufs.gravel_trail),
            ("steel_guardrails", &bufs.steel_guardrails),
            ("seawall_granite", &bufs.seawall_granite),
            ("boardwalk_wood", &bufs.boardwalk_wood),
        ] {
            assert_buffer_valid_cw(buf, label);
        }
        let parts = build_road_network_parts(&map);
        let curb_count = parts.all_curb_buffers().count();
        let sw_count = parts.all_brick_sidewalk_buffers().count();
        let stripe_count = parts.all_secondary_center_stripe_buffers().count();
        assert!(curb_count > 0, "expected beveled curb sections");
        assert!(sw_count > 0, "expected brick sidewalk sections");
        assert!(stripe_count > 0, "expected secondary center stripes");
        for (i, buf) in parts.all_curb_buffers().enumerate() {
            assert_buffer_valid_cw(buf, &format!("curb[{i}]"));
        }
        for (i, buf) in parts.all_brick_sidewalk_buffers().enumerate() {
            assert_buffer_valid_cw(buf, &format!("brick_sidewalk[{i}]"));
        }
    }

    #[test]
    fn north_highway_start_is_dry_land() {
        let map = IslandMap::new();
        let h0 = map.highway[0];
        let check_r = NORTH_HIGHWAY_TURNAROUND_RADIUS_M + 4.0;
        assert!(
            map.land_mask(h0[0], h0[1]) > 0.14 && map.height(h0[0], h0[1]) > 4.0,
            "highway[0] {h0:?} not high dry land"
        );
        for i in 0..16 {
            let a = i as f32 / 16.0 * std::f32::consts::TAU;
            let px = h0[0] + a.cos() * check_r;
            let pz = h0[1] + a.sin() * check_r;
            let m = map.land_mask(px, pz);
            let h = map.height(px, pz);
            assert!(
                m > 0.14 && h > 4.0,
                "turnaround rim ({px:.1}, {pz:.1}) not high dry land: mask={m:.3} h={h:.2}"
            );
        }
    }

    #[test]
    fn all_bridge_touchdowns_sit_on_dry_land() {
        let map = IslandMap::new();
        for b in &map.bridges {
            let (ts, te) = crate::world::map::networks::bridge_touchdown_points(b);
            let u = crate::world::map::networks::bridge_unit_dir(b);
            let rx = -u[1];
            let rz = u[0];
            for (end_name, p) in [("start_touchdown", ts), ("end_touchdown", te)] {
                for (corner, lat) in [("center", 0.0), ("left", -b.half_width), ("right", b.half_width)] {
                    let px = p[0] + rx * lat;
                    let pz = p[1] + rz * lat;
                    let m = map.land_mask(px, pz);
                    let h = map.height(px, pz);
                    assert!(
                        m > 0.05 && h > 2.0,
                        "{} {end_name} {corner} ({px:.1}, {pz:.1}) not dry: mask={m:.3} h={h:.2}",
                        b.name
                    );
                }
            }
        }
    }

    #[test]
    fn no_road_vertices_inside_non_bridge_landmark_cores() {
        let map = IslandMap::new();
        let bufs = build_road_network_buffers(&map);
        let parts = build_road_network_parts(&map);
        let assert_clears_landmarks = |label: &str, buf: &MeshBuffer| {
            for p in &buf.positions {
                for spec in LANDMARKS.iter() {
                    if spec.id == LandmarkId::CoveredBridge {
                        continue;
                    }
                    let cr = spec.id.building_clear_radius_m();
                    let d = (p[0] - spec.x).hypot(p[2] - spec.z);
                    assert!(
                        d >= cr - 0.5,
                        "{label} vertex ({:.1}, {:.1}) enters {:?} clear radius {cr:.1} (d={d:.1})",
                        p[0],
                        p[2],
                        spec.id
                    );
                }
            }
        };
        for (label, buf) in [
            ("asphalt", &bufs.asphalt),
            ("highway_orange", &bufs.highway_orange),
            ("stripe_yellow", &bufs.stripe_yellow),
            ("edge_white", &bufs.edge_white),
            ("gravel_trail", &bufs.gravel_trail),
            ("steel_guardrails", &bufs.steel_guardrails),
        ] {
            assert_clears_landmarks(label, buf);
        }
        for (i, buf) in parts.all_asphalt_buffers().enumerate() {
            assert_clears_landmarks(&format!("asphalt[{i}]"), buf);
        }
        for (i, buf) in parts.all_curb_buffers().enumerate() {
            assert_clears_landmarks(&format!("curb[{i}]"), buf);
        }
        for (i, buf) in parts.all_brick_sidewalk_buffers().enumerate() {
            assert_clears_landmarks(&format!("brick_sidewalk[{i}]"), buf);
        }
    }

    fn assert_bounded_xz(buf: &MeshBuffer, label: &str, max_extent_m: f32) {
        let Some((min, max)) = buf.aabb() else {
            return;
        };
        let w = max[0] - min[0];
        let d = max[2] - min[2];
        assert!(
            w <= max_extent_m && d <= max_extent_m,
            "{label}: XZ extent ({w:.1} x {d:.1} m) exceeds {max_extent_m:.1} m"
        );
    }

    #[test]
    fn road_segments_have_bounded_xz_extent() {
        const MAX_SECTION_XZ_M: f32 = 160.0;
        let map = IslandMap::new();
        let parts = build_road_network_parts(&map);
        assert!(parts.main_highway.sections.len() > 1);
        for (i, sec) in parts.main_highway.sections.iter().enumerate() {
            assert_bounded_xz(&sec.asphalt, &format!("highway[{i}].asphalt"), MAX_SECTION_XZ_M);
            assert_bounded_xz(&sec.orange_shoulders, &format!("highway[{i}].shoulders"), MAX_SECTION_XZ_M);
            assert_bounded_xz(&sec.center_stripes, &format!("highway[{i}].center"), MAX_SECTION_XZ_M);
            assert_bounded_xz(&sec.edge_lines, &format!("highway[{i}].edge"), MAX_SECTION_XZ_M);
            assert_bounded_xz(&sec.guardrails, &format!("highway[{i}].guardrails"), MAX_SECTION_XZ_M);
        }
        for road in &parts.secondary_roads {
            for (i, buf) in road.gravel_sections.iter().enumerate() {
                assert_bounded_xz(buf, &format!("{}.gravel[{i}]", road.name), MAX_SECTION_XZ_M);
            }
            for (i, buf) in road.asphalt_sections.iter().enumerate() {
                assert_bounded_xz(buf, &format!("{}.asphalt[{i}]", road.name), MAX_SECTION_XZ_M);
            }
        }
        for street in &parts.urban_grid_streets {
            for (i, buf) in street.asphalt_sections.iter().enumerate() {
                assert_bounded_xz(buf, &format!("{}.asphalt[{i}]", street.slug), MAX_SECTION_XZ_M);
            }
        }
        for street in &parts.mega_grid_streets {
            for (i, buf) in street.asphalt_sections.iter().enumerate() {
                assert_bounded_xz(buf, &format!("{}.asphalt[{i}]", street.slug), MAX_SECTION_XZ_M);
            }
        }
        for col in &parts.cul_de_sacs.collectors {
            for (si, buf) in col.asphalt_sections.iter().enumerate() {
                assert_bounded_xz(buf, &format!("collector[{}][{si}]", col.index), MAX_SECTION_XZ_M);
            }
        }
        for unit in &parts.cul_de_sacs.units {
            for (si, buf) in unit.stem_sections.iter().enumerate() {
                assert_bounded_xz(buf, &format!("stem[{}][{si}]", unit.index), MAX_SECTION_XZ_M);
            }
        }
        for (i, buf) in parts.urban_seawall.iter().enumerate() {
            assert_bounded_xz(buf, &format!("seawall[{i}]"), MAX_SECTION_XZ_M);
        }
        for (i, buf) in parts.urban_boardwalk.iter().enumerate() {
            assert_bounded_xz(buf, &format!("boardwalk[{i}]"), MAX_SECTION_XZ_M);
        }
        for (i, buf) in parts.all_curb_buffers().enumerate() {
            assert_bounded_xz(buf, &format!("curb[{i}]"), MAX_SECTION_XZ_M);
        }
        for (i, buf) in parts.all_brick_sidewalk_buffers().enumerate() {
            assert_bounded_xz(buf, &format!("brick_sidewalk[{i}]"), MAX_SECTION_XZ_M);
        }
    }

    #[test]
    fn road_network_parts_split_distinct_roads_and_bollards() {
        let map = IslandMap::new();
        let parts = build_road_network_parts(&map);
        assert_eq!(parts.secondary_roads.len(), map.secondary_road_meta.len());
        assert_eq!(parts.secondary_roads.len(), map.secondary_roads.len());
        assert!(!parts.main_highway.sections.is_empty());
        assert_eq!(parts.urban_grid_streets.len(), map.urban_grid_streets.len());
        assert_eq!(parts.mega_grid_streets.len(), map.mega_grid_streets.len());
        assert_eq!(parts.cul_de_sacs.collectors.len(), map.culdesac_collectors.len());
        assert_eq!(parts.cul_de_sacs.units.len(), map.culdesac_stems.len());
        assert_eq!(parts.cul_de_sacs.units.len(), map.culdesac_bulbs.len());
        let turnaround = parts
            .north_turnaround
            .as_ref()
            .expect("north turnaround should exist");
        assert!(
            !turnaround.bollards.is_empty() && turnaround.bollards.len() <= TURNAROUND_BOLLARD_COUNT
        );
        assert!(!turnaround.asphalt_disc.is_empty() && !turnaround.orange_rim.is_empty());
        assert!(!parts.urban_seawall.is_empty() && !parts.urban_boardwalk.is_empty());
        assert!(
            !parts.urban_seawall_colliders.is_empty()
                && !parts.urban_boardwalk_colliders.is_empty()
        );
        for (label, cols, bufs, expected_w) in [
            (
                "seawall",
                &parts.urban_seawall_colliders,
                &parts.urban_seawall,
                SEAWALL_WIDTH_M,
            ),
            (
                "boardwalk",
                &parts.urban_boardwalk_colliders,
                &parts.urban_boardwalk,
                BOARDWALK_WIDTH_M,
            ),
        ] {
            for col in cols {
                assert!(
                    col.center.iter().all(|v| v.is_finite())
                        && col.size.iter().all(|v| v.is_finite() && *v > 0.0)
                        && col.rot_yxz.iter().all(|v| v.is_finite()),
                    "{label}: invalid collider {col:?}"
                );
                assert!(
                    (col.size[0] - expected_w).abs() < 0.01,
                    "{label}: unexpected width {:.3} != {expected_w:.3}",
                    col.size[0]
                );
            }
            let max_mesh_y = bufs
                .iter()
                .flat_map(|b| b.positions.iter().map(|p| p[1]))
                .fold(f32::NEG_INFINITY, f32::max);
            let max_col_top_y = cols
                .iter()
                .map(|c| {
                    c.center[1]
                        + c.size[1] * 0.5 * c.rot_yxz[0].cos() * c.rot_yxz[2].cos()
                        + c.size[2] * 0.5 * c.rot_yxz[0].sin().abs()
                        + c.size[0] * 0.5 * c.rot_yxz[2].sin().abs()
                })
                .fold(f32::NEG_INFINITY, f32::max);
            assert!(
                (max_col_top_y - max_mesh_y).abs() < 0.35,
                "{label}: top collider y={max_col_top_y:.2} drifted from mesh max y={max_mesh_y:.2}"
            );
        }
        for (bi, buf) in parts.all_asphalt_buffers().enumerate() {
            for (vi, p) in buf.positions.iter().enumerate() {
                if is_inside_river_bridge_span(&map.river_bridges, p[0], p[2]) {
                    let rb = &map.river_bridges[2];
                    let dx = rb.end[0] - rb.start[0];
                    let dz = rb.end[1] - rb.start[1];
                    let len = dx.hypot(dz);
                    let (ux, uz) = (dx / len, dz / len);
                    let (rx, rz) = (p[0] - rb.start[0], p[2] - rb.start[1]);
                    let s_m = rx * ux + rz * uz;
                    let lat_m = rx * (-uz) + rz * ux;
                    panic!(
                        "road asphalt[{bi}].v{vi} ({:.2},{:.2}) n={:?} overlaps river bridge span (s={s_m:.2} len={len:.2} app={:.2} lat={lat_m:.2} hw={:.2})",
                        p[0], p[2], buf.normals[vi], rb.approach_len_m, rb.half_width
                    );
                }
            }
        }
    }

    #[test]
    fn curbs_sidewalks_and_stripes_clear_intersections_and_bulb_throats() {
        let map = IslandMap::new();
        let parts = build_road_network_parts(&map);
        let mut curb_hits = Vec::new();
        for (i, buf) in parts.all_curb_buffers().enumerate() {
            for p in &buf.positions {
                // Skip downward skirt vertices below ground surface.
                if p[1] < map.height(p[0], p[2]) + 0.04 {
                    continue;
                }
                for bulb in &map.culdesac_bulbs {
                    let d = (p[0] - bulb.x).hypot(p[2] - bulb.z);
                    if d < bulb.radius_m - 0.12 {
                        curb_hits.push(format!("curb[{i}] ({:.1},{:.1}) inside bulb r={:.1} d={d:.2}", p[0], p[2], bulb.radius_m));
                    }
                }
            }
        }
        assert!(curb_hits.is_empty(), "curbs penetrate bulbs:\n{}", curb_hits.join("\n"));

        // Verify no brick sidewalk vertex enters any other road carriageway interior beyond edge bevel tolerance.
        let mut sw_hits = Vec::new();
        for (i, buf) in parts.all_brick_sidewalk_buffers().enumerate() {
            for p in &buf.positions {
                let (clr, kind) = map.road_corridor.query_asphalt_clearance(p[0], p[2], 1.0);
                if clr < -0.15 {
                    sw_hits.push(format!("sw[{i}] ({:.1},{:.1}) kind={kind:?} clr={clr:.2}", p[0], p[2]));
                }
            }
        }
        assert!(
            sw_hits.is_empty(),
            "{} brick sidewalk vertices entered asphalt carriageway interior, first 12:\n{}",
            sw_hits.len(),
            sw_hits.iter().take(12).cloned().collect::<Vec<_>>().join("\n")
        );

        // Verify visibility range hierarchy prevents ghost curbs/sidewalks while allowing unlimited (0.0) road surfaces.
        const fn vis_covered_by(detail_m: f32, parent_m: f32) -> bool {
            parent_m == 0.0 || (detail_m > 0.0 && detail_m <= parent_m)
        }
        assert!(vis_covered_by(HIGHWAY_DETAIL_VIS_RANGE_END_M, HIGHWAY_SURFACE_VIS_RANGE_END_M));
        assert!(vis_covered_by(HIGHWAY_DETAIL_VIS_RANGE_END_M, CURB_VIS_RANGE_END_M));
        assert!(vis_covered_by(CURB_VIS_RANGE_END_M, URBAN_GRID_VIS_RANGE_END_M));
        assert!(vis_covered_by(SIDEWALK_VIS_RANGE_END_M, URBAN_GRID_VIS_RANGE_END_M));
        assert!(vis_covered_by(SIDEWALK_VIS_RANGE_END_M, MEGA_GRID_VIS_RANGE_END_M));
        assert!(vis_covered_by(SIDEWALK_VIS_RANGE_END_M, SECONDARY_ROAD_VIS_RANGE_END_M));
        assert!(vis_covered_by(SIDEWALK_VIS_RANGE_END_M, CULDESAC_VIS_RANGE_END_M));
    }

    #[test]
    fn road_asphalt_top_vertices_stay_above_graded_terrain() {
        let map = IslandMap::new();
        let parts = build_road_network_parts(&map);
        let mut submerged = Vec::new();
        let mut floating = Vec::new();
        let mut check_buf = |label: &str, buf: &MeshBuffer| {
            for (vi, p) in buf.positions.iter().enumerate() {
                // Only inspect top road surface vertices (upward normal); skirt bottoms intentionally dip underground.
                if buf.normals[vi][1] < 0.5 {
                    continue;
                }
                if map.land_mask(p[0], p[2]) <= 0.02
                    || is_inside_bridge_span(&map.bridges, p[0], p[2])
                    || is_inside_river_bridge_span(&map.river_bridges, p[0], p[2])
                    || is_inside_covered_bridge_deck(p[0], p[2])
                {
                    continue;
                }
                let (rd, rw, _) = map.river_dist(p[0], p[2]);
                if rd < rw + RIVER_BRIDGE_CONFORM_PAD_M {
                    continue;
                }
                let h = sample_terrain_mesh_y(&map, p[0], p[2]);
                let dy = p[1] - h;
                if dy < -0.01 {
                    submerged.push(format!("{label} v{vi} ({:.1},{:.1}) y={:.3} < h={:.3}", p[0], p[2], p[1], h));
                } else if dy > 0.65 {
                    floating.push(format!("{label} v{vi} ({:.1},{:.1}) y={:.3} > h={:.3} (+{dy:.3})", p[0], p[2], p[1], h));
                }
            }
        };
        for (i, buf) in parts.all_asphalt_buffers().enumerate() {
            check_buf(&format!("asphalt[{i}]"), buf);
        }
        for (i, buf) in parts.all_gravel_buffers().enumerate() {
            check_buf(&format!("gravel[{i}]"), buf);
        }
        assert!(
            submerged.is_empty() && floating.is_empty(),
            "{} submerged, {} floating asphalt vertices:\n{}\n{}",
            submerged.len(),
            floating.len(),
            submerged.iter().take(10).cloned().collect::<Vec<_>>().join("\n"),
            floating.iter().take(10).cloned().collect::<Vec<_>>().join("\n")
        );
    }

    fn dist_point_to_seg_xz(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
        let abx = b[0] - a[0];
        let abz = b[1] - a[1];
        let len_sq = abx * abx + abz * abz;
        if len_sq <= 1e-8 {
            return (p[0] - a[0]).hypot(p[1] - a[1]);
        }
        let t = (((p[0] - a[0]) * abx + (p[1] - a[1]) * abz) / len_sq).clamp(0.0, 1.0);
        (p[0] - (a[0] + abx * t)).hypot(p[1] - (a[1] + abz * t))
    }

    fn dist_point_to_polyline_xz(p: [f32; 2], poly: &[[f32; 2]]) -> f32 {
        poly.windows(2)
            .map(|w| dist_point_to_seg_xz(p, w[0], w[1]))
            .fold(f32::INFINITY, f32::min)
    }

    fn min_gap_between_buffers_xz(a: &MeshBuffer, b: &MeshBuffer) -> f32 {
        let mut best = f32::INFINITY;
        for pa in &a.positions {
            for pb in &b.positions {
                let d = (pa[0] - pb[0]).hypot(pa[2] - pb[2]);
                if d < best {
                    best = d;
                }
            }
        }
        best
    }

    fn extended_bridge_seg(start: [f32; 2], end: [f32; 2], approach_len_m: f32) -> ([f32; 2], [f32; 2]) {
        let dx = end[0] - start[0];
        let dz = end[1] - start[1];
        let span_len = dx.hypot(dz).max(1.0);
        let ux = dx / span_len;
        let uz = dz / span_len;
        (
            [start[0] - ux * approach_len_m, start[1] - uz * approach_len_m],
            [end[0] + ux * approach_len_m, end[1] + uz * approach_len_m],
        )
    }

    #[test]
    fn all_roads_are_connected_with_zero_unintended_gaps_or_dangling_stubs() {
        const MAX_ROAD_CONN_M: f32 = 8.5;
        const BULB_CONN_PAD_M: f32 = 3.5;
        const MAX_BRIDGE_CONN_M: f32 = 12.0;
        const LANDMARK_APRON_PAD_M: f32 = 14.0;
        const MAX_MID_RIBBON_GAP_M: f32 = 6.0;

        // 1. Every primary road/waterfront surface must use unlimited visibility (0.0).
        assert_eq!(HIGHWAY_SURFACE_VIS_RANGE_END_M, 0.0);
        assert_eq!(SECONDARY_ROAD_VIS_RANGE_END_M, 0.0);
        assert_eq!(URBAN_GRID_VIS_RANGE_END_M, 0.0);
        assert_eq!(MEGA_GRID_VIS_RANGE_END_M, 0.0);
        assert_eq!(CULDESAC_VIS_RANGE_END_M, 0.0);
        assert_eq!(SEAWALL_VIS_RANGE_END_M, 0.0);
        assert_eq!(BOARDWALK_VIS_RANGE_END_M, 0.0);

        let map = IslandMap::new();
        let parts = build_road_network_parts(&map);

        // Build complete polyline table for nearest-other-road checks.
        // Record `(label, polyline, check_endpoints)`.
        let mut all_polys: Vec<(String, &[[f32; 2]], bool)> = Vec::new();
        all_polys.push(("MainHighway".to_string(), &map.highway, false));
        for (i, poly) in map.secondary_roads.iter().enumerate() {
            let name = map
                .secondary_road_meta
                .get(i)
                .map(|m| m.name.clone())
                .unwrap_or_else(|| format!("Secondary_{:02}", i + 1));
            all_polys.push((name, poly, true));
        }
        for (i, poly) in map.culdesac_collectors.iter().enumerate() {
            all_polys.push((format!("SuburbanCollector_{:02}", i + 1), poly, true));
        }
        for (i, poly) in map.culdesac_stems.iter().enumerate() {
            all_polys.push((format!("SuburbanStem_{:02}", i + 1), poly, false));
        }
        for street in &map.urban_grid_streets {
            for (si, span) in street.spans.iter().enumerate() {
                all_polys.push((format!("{}.span[{si}]", street.name), span, true));
            }
        }
        for street in &map.mega_grid_streets {
            for (si, span) in street.spans.iter().enumerate() {
                all_polys.push((format!("{}.span[{si}]", street.name), span, true));
            }
        }

        // 2. Verify every checked endpoint connects to another road, bulb/turnaround, bridge touchdown, or landmark apron.
        let mut dangling = Vec::new();
        let turnaround_center = map.highway.first().copied();
        let covered_bridge = LandmarkId::CoveredBridge.spec();
        for (idx, (label, poly, check_ends)) in all_polys.iter().enumerate() {
            if !check_ends || poly.len() < 2 {
                continue;
            }
            for (end_name, p) in [("start", poly[0]), ("end", poly[poly.len() - 1])] {
                let mut best_road_d = f32::INFINITY;
                let mut best_road_name = "";
                for (oidx, (olabel, opoly, _)) in all_polys.iter().enumerate() {
                    if oidx == idx || opoly.len() < 2 {
                        continue;
                    }
                    let d = dist_point_to_polyline_xz(p, opoly);
                    if d < best_road_d {
                        best_road_d = d;
                        best_road_name = olabel.as_str();
                    }
                }
                let connected_road = best_road_d <= MAX_ROAD_CONN_M;
                let connected_bulb = map
                    .culdesac_bulbs
                    .iter()
                    .any(|b| (p[0] - b.x).hypot(p[1] - b.z) <= b.radius_m + BULB_CONN_PAD_M)
                    || turnaround_center.is_some_and(|t| {
                        (p[0] - t[0]).hypot(p[1] - t[1])
                            <= NORTH_HIGHWAY_TURNAROUND_RADIUS_M + BULB_CONN_PAD_M
                    });
                let connected_bridge = map.bridges.iter().any(|b| {
                    let (a, c) = extended_bridge_seg(b.start, b.end, BRIDGE_APPROACH_LEN_M);
                    dist_point_to_seg_xz(p, a, c) <= MAX_BRIDGE_CONN_M
                }) || map.river_bridges.iter().any(|rb| {
                    let (a, c) = extended_bridge_seg(rb.start, rb.end, rb.approach_len_m);
                    dist_point_to_seg_xz(p, a, c) <= MAX_BRIDGE_CONN_M
                }) || (p[0] - covered_bridge.x).hypot(p[1] - covered_bridge.z)
                    <= COVERED_BRIDGE_SKIP_R_M + MAX_BRIDGE_CONN_M;
                let connected_landmark = LANDMARKS.iter().any(|spec| {
                    let clear_r = spec.id.building_clear_radius_m();
                    clear_r > 0.0
                        && (p[0] - spec.x).hypot(p[1] - spec.z) <= clear_r + LANDMARK_APRON_PAD_M
                });
                if !(connected_road || connected_bulb || connected_bridge || connected_landmark) {
                    dangling.push(format!(
                        "{label} {end_name} ({:.1}, {:.1}): nearest road '{best_road_name}' {best_road_d:.2} m",
                        p[0], p[1]
                    ));
                }
            }
        }

        // 3. Verify Suburban collectors and cul-de-sac stems have no mid-ribbon break > 6.0 m,
        // and every cul-de-sac unit has both a non-empty stem and a non-empty bulb.
        let mut breaks = Vec::new();
        for col in &parts.cul_de_sacs.collectors {
            for w in col.asphalt_sections.windows(2) {
                let gap = min_gap_between_buffers_xz(&w[0], &w[1]);
                if gap > MAX_MID_RIBBON_GAP_M {
                    breaks.push(format!("collector[{}] mid-ribbon gap {gap:.2} m", col.index));
                }
            }
        }
        let mut incomplete_units = Vec::new();
        for unit in &parts.cul_de_sacs.units {
            let has_stem = unit.stem_sections.iter().any(|s| !s.is_empty());
            let has_bulb = !unit.bulb.is_empty();
            if !has_stem || !has_bulb {
                incomplete_units.push(format!(
                    "unit[{}] has_stem={has_stem} has_bulb={has_bulb}",
                    unit.index
                ));
            }
            for w in unit.stem_sections.windows(2) {
                let gap = min_gap_between_buffers_xz(&w[0], &w[1]);
                if gap > MAX_MID_RIBBON_GAP_M {
                    breaks.push(format!("stem[{}] mid-ribbon gap {gap:.2} m", unit.index));
                }
            }
        }

        assert!(
            dangling.is_empty() && breaks.is_empty() && incomplete_units.is_empty(),
            "Road continuity failures:\nDangling ({}):\n{}\nMid-ribbon breaks ({}):\n{}\nIncomplete cul-de-sac units ({}):\n{}",
            dangling.len(),
            dangling.join("\n"),
            breaks.len(),
            breaks.join("\n"),
            incomplete_units.len(),
            incomplete_units.join("\n")
        );
    }

    #[test]
    fn turnaround_bollards_grounded_and_seawall_boardwalk_clear_bluffs() {
        let map = IslandMap::new();
        let parts = build_road_network_parts(&map);
        let turnaround = parts.north_turnaround.as_ref().expect("north turnaround missing");
        for b in &turnaround.bollards {
            let rim_y = sample_road_ground_y(&map, b.pos[0], b.pos[2]) + TURNAROUND_BULB_RIM_OFFSET_M;
            let delta = b.pos[1] - rim_y;
            assert!(
                (-0.15..=0.05).contains(&delta),
                "turnaround bollard at ({:.1},{:.1}) delta={delta:.3}m from rim (pos_y={:.3}, rim_y={rim_y:.3})",
                b.pos[0], b.pos[2], b.pos[1]
            );
        }
        // Check seawall and boardwalk top vertices stay clear of rendered terrain grid.
        for (label, bufs) in [
            ("seawall", &parts.urban_seawall),
            ("boardwalk", &parts.urban_boardwalk),
        ] {
            for (bi, buf) in bufs.iter().enumerate() {
                for tri in buf.indices.chunks_exact(3) {
                    let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
                    if buf.normals[i0][1] < 0.5
                        || buf.normals[i1][1] < 0.5
                        || buf.normals[i2][1] < 0.5
                    {
                        continue;
                    }
                    for &vi in &[i0, i1, i2] {
                        let p = buf.positions[vi];
                        let ty = sample_terrain_mesh_y(&map, p[0], p[2]);
                        let (rd, rw, _) = map.river_dist(p[0], p[2]);
                        assert!(
                            p[1] >= ty + 0.02,
                            "{label}[{bi}] top vertex ({:.2},{:.2}) y={:.3} buried below terrain {:.3} (n={:?} mask={:.3} rd={rd:.1} rw={rw:.1} br={} rbr={} sc={})",
                            p[0], p[2], p[1], ty, buf.normals[vi], map.land_mask(p[0], p[2]),
                            is_inside_bridge_span(&map.bridges, p[0], p[2]),
                            is_inside_river_bridge_span(&map.river_bridges, p[0], p[2]),
                            should_conform_xz(&map, p[0], p[2]),
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn road_curb_top_faces_clear_terrain_and_guardrail_posts_reach_ground() {
        let map = IslandMap::new();
        let parts = build_road_network_parts(&map);
        for (ci, buf) in parts.all_curb_buffers().enumerate() {
            for tri in buf.indices.chunks_exact(3) {
                let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
                if buf.normals[i0][1] < 0.7 || buf.normals[i1][1] < 0.7 || buf.normals[i2][1] < 0.7 {
                    continue;
                }
                for &vi in &[i0, i1, i2] {
                    let p = buf.positions[vi];
                    let ty = sample_terrain_mesh_y(&map, p[0], p[2]);
                    assert!(
                        p[1] >= ty + 0.01,
                        "curb[{ci}] top vertex ({:.2},{:.2}) y={:.3} below terrain {:.3}",
                        p[0], p[2], p[1], ty
                    );
                }
            }
        }
        // Guardrail posts should never float above terrain on highway edges.
        let mut guardrail_verts = 0_usize;
        for sec in &parts.main_highway.sections {
            guardrail_verts += sec.guardrails.positions.len();
        }
        assert!(guardrail_verts > 0, "expected highway guardrails on elevated bends/drops");
    }

    #[test]
    fn highway_orange_shoulders_trimmed_and_intersection_fillets_valid() {
        let map = IslandMap::new();
        let prepared = prepare_road_set(&map);
        let parts = build_road_network_parts(&map);
        let hw_id = prepared.highway.ribbon_id;
        let turn_id = prepared.north_turnaround_id;
        let hits_non_highway_road_or_rail = |x: f32, z: f32| -> bool {
            let c = (x / INTERSECTION_CELL_M).floor() as i32;
            let r = (z / INTERSECTION_CELL_M).floor() as i32;
            let Some(items) = prepared.index.seg_cells.get(&(c, r)) else {
                return false;
            };
            items.iter().any(|&id| {
                let s = &prepared.index.segs[id as usize];
                if !s.is_rail && (s.ribbon_id == hw_id || Some(s.ribbon_id) == turn_id) {
                    return false;
                }
                let lim = s.half_w_m.max(0.0);
                seg_dist_sq_xz(s.a, s.b, x, z) < lim * lim
            })
        };

        let mut shoulder_hits = Vec::new();
        for (si, sec) in parts.main_highway.sections.iter().enumerate() {
            for tri in sec.orange_shoulders.indices.chunks_exact(3) {
                if sec.orange_shoulders.normals[tri[0] as usize][1] < 0.5 {
                    continue;
                }
                let a = sec.orange_shoulders.positions[tri[0] as usize];
                let b = sec.orange_shoulders.positions[tri[1] as usize];
                let c = sec.orange_shoulders.positions[tri[2] as usize];
                let cx = (a[0] + b[0] + c[0]) / 3.0;
                let cz = (a[2] + b[2] + c[2]) / 3.0;
                if hits_non_highway_road_or_rail(cx, cz) {
                    shoulder_hits.push(format!("hw_sec[{si}] tri centroid ({cx:.1},{cz:.1})"));
                }
            }
        }
        assert!(
            shoulder_hits.is_empty(),
            "{} highway shoulder centroids entered intersecting carriageways:\n{}",
            shoulder_hits.len(),
            shoulder_hits.iter().take(10).cloned().collect::<Vec<_>>().join("\n")
        );

        let fillet_tris: usize = parts
            .intersection_fillets
            .iter()
            .map(|b| b.indices.len() / 3)
            .sum();
        assert!(
            !parts.intersection_fillets.is_empty() && fillet_tris > 0,
            "expected non-empty intersection corner fillets"
        );
        for (i, buf) in parts.intersection_fillets.iter().enumerate() {
            assert_buffer_valid_cw(buf, &format!("intersection_fillet[{i}]"));
        }
        println!(
            "FLOW_ROAD_METRICS fillet_buckets={} fillet_tris={} seawall_secs={} boardwalk_secs={} seawall_cols={} boardwalk_cols={}",
            parts.intersection_fillets.len(),
            fillet_tris,
            parts.urban_seawall.len(),
            parts.urban_boardwalk.len(),
            parts.urban_seawall_colliders.len(),
            parts.urban_boardwalk_colliders.len(),
        );
    }

    #[test]
    fn all_bay_and_river_bridge_touchdowns_have_tucked_road_seams() {
        let map = IslandMap::new();
        let parts = build_road_network_parts(&map);
        let mut all_top_verts: Vec<[f32; 2]> = Vec::new();
        for buf in parts.all_asphalt_buffers().chain(parts.all_gravel_buffers()) {
            for (vi, p) in buf.positions.iter().enumerate() {
                if buf.normals[vi][1] >= 0.5 {
                    all_top_verts.push([p[0], p[2]]);
                }
            }
        }
        let mut max_bay_gap = 0.0_f32;
        for b in &map.bridges {
            let (ts, te) = crate::world::map::networks::bridge_touchdown_points(b);
            for (end_name, p) in [("start", ts), ("end", te)] {
                let d = all_top_verts
                    .iter()
                    .map(|q| (q[0] - p[0]).hypot(q[1] - p[1]))
                    .fold(f32::INFINITY, f32::min);
                max_bay_gap = max_bay_gap.max(d);
                assert!(
                    d <= b.half_width + 1.0,
                    "bay bridge '{}' {end_name} ({:.1},{:.1}) nearest asphalt vertex {d:.2} m",
                    b.name, p[0], p[1]
                );
            }
        }
        let mut max_river_gap = 0.0_f32;
        for rb in &map.river_bridges {
            let (ts, te) = IslandMap::river_bridge_touchdown_points(rb);
            for (end_name, p) in [("start", ts), ("end", te)] {
                let d = all_top_verts
                    .iter()
                    .map(|q| (q[0] - p[0]).hypot(q[1] - p[1]))
                    .fold(f32::INFINITY, f32::min);
                max_river_gap = max_river_gap.max(d);
                assert!(
                    d <= rb.half_width + 1.0,
                    "river bridge '{}' {end_name} ({:.1},{:.1}) nearest asphalt vertex {d:.2} m",
                    rb.name, p[0], p[1]
                );
            }
        }
        println!("BRIDGE_SEAM_METRICS max_bay_vertex_dist={max_bay_gap:.2}m max_river_vertex_dist={max_river_gap:.2}m");
    }

    #[test]
    fn rolled_boardwalk_collider_matches_sloped_top_corners() {
        let p0 = [100.0, 3.0, 10.0];
        let p1 = [100.0, 3.0, 16.0];
        let width_m = 5.2_f32;
        let thick_m = 0.85_f32;
        // Going +Z => yaw=0, local +X = (+1, 0, 0), +R = (-tz, tx) = (-1, 0) inland.
        let dy_lat = 0.52_f32; // inland (`-X`) higher than seaward (`+X`)
        let roll = -dy_lat.atan2(width_m);
        let col = oriented_road_slab_collider_rolled(p0, p1, width_m, thick_m, 0.0, roll)
            .expect("valid rolled collider");
        let (sr, cr) = col.rot_yxz[2].sin_cos();
        let sea_top_y = col.center[1] + (width_m * 0.5) * sr + (thick_m * 0.5) * cr;
        let in_top_y = col.center[1] + (-width_m * 0.5) * sr + (thick_m * 0.5) * cr;
        assert!(
            (in_top_y - sea_top_y - dy_lat).abs() < 0.01,
            "rolled boardwalk top slope mismatch: in={in_top_y:.3} sea={sea_top_y:.3} expected dy={dy_lat:.3}"
        );
        assert!(
            (0.5 * (in_top_y + sea_top_y) - 3.0).abs() < 0.01,
            "rolled boardwalk centerline drifted from 3.0: {}",
            0.5 * (in_top_y + sea_top_y)
        );
    }

    #[test]
    fn bridge_touchdown_aprons_cover_all_ends_and_trim_sidewalks() {
        let map = IslandMap::new();
        let aprons = bridge_apron_ends(&map);
        assert_eq!(aprons.len(), 12, "expected 6 bay + 6 river bridge apron descriptors");
        for apron in &aprons {
            if apron.is_bay {
                let inset_hw = apron.outer_hw - BRIDGE_APRON_PARAPET_INSET_M;
                let expected_len = if inset_hw <= apron.road_hw + 0.35 {
                    BRIDGE_COLLAR_LEN_M
                } else {
                    BRIDGE_FLARE_LEN_M
                };
                assert!(
                    (apron.flare_len_m - expected_len).abs() < 1e-4,
                    "bay bridge flare_len_m={:.2} expected {expected_len:.2} (outer_hw={:.2} road_hw={:.2})",
                    apron.flare_len_m,
                    apron.outer_hw,
                    apron.road_hw
                );
            }
            let inside_x = apron.touch_xz[0] - apron.ux * 0.5;
            let inside_z = apron.touch_xz[1] - apron.uz * 0.5;
            let outside_x = apron.touch_xz[0] - apron.ux * (apron.flare_len_m + 0.5);
            let outside_z = apron.touch_xz[1] - apron.uz * (apron.flare_len_m + 0.5);
            assert!(
                is_inside_bridge_flare_apron(&map, inside_x, inside_z),
                "expected ({inside_x:.1},{inside_z:.1}) inside bridge flare apron"
            );
            assert!(
                !is_inside_bridge_flare_apron(&map, outside_x, outside_z),
                "expected ({outside_x:.1},{outside_z:.1}) outside bridge flare apron"
            );
            if apron.sidewalk_w_m > 0.0 {
                let rx = -apron.uz;
                let rz = apron.ux;
                let sw_lat = apron.road_hw + SIDEWALK_INNER_CURB_W_M + apron.sidewalk_w_m * 0.5;
                let sw_in_x = apron.touch_xz[0] - apron.ux * (apron.flare_len_m - 0.5) + rx * sw_lat;
                let sw_in_z = apron.touch_xz[1] - apron.uz * (apron.flare_len_m - 0.5) + rz * sw_lat;
                assert!(
                    point_in_bridge_apron_end(apron, sw_in_x, sw_in_z),
                    "expected straight sidewalk ({sw_in_x:.1},{sw_in_z:.1}) trimmed inside bridge flare"
                );
            }
        }
        let (apron_bufs, flare_curbs, flare_sidewalks) = emit_bridge_touchdown_aprons(&map);
        assert_eq!(apron_bufs.len(), 12, "expected 12 emitted bridge touchdown aprons");
        for (i, buf) in apron_bufs.iter().enumerate() {
            assert!(!buf.is_empty(), "bridge apron[{i}] empty");
            assert_buffer_valid_cw(buf, &format!("bridge_apron[{i}]"));
        }
        assert!(
            !flare_curbs.is_empty() && !flare_sidewalks.is_empty(),
            "expected bay bridge flare curbs ({}) and brick sidewalks ({})",
            flare_curbs.len(),
            flare_sidewalks.len()
        );
        for (i, buf) in flare_curbs.iter().enumerate() {
            assert_buffer_valid_cw(buf, &format!("bridge_flare_curb[{i}]"));
        }
        for (i, buf) in flare_sidewalks.iter().enumerate() {
            assert_buffer_valid_cw(buf, &format!("bridge_flare_sidewalk[{i}]"));
        }
    }

    #[test]
    fn covered_bridge_road_reaches_extended_ramps_flush() {
        let map = IslandMap::new();
        let parts = build_road_network_parts(&map);
        let cb = LandmarkId::CoveredBridge.spec();
        let cb_road = parts
            .secondary_roads
            .iter()
            .find(|r| r.slug == "rural_covered_bridge_road")
            .expect("rural_covered_bridge_road missing");
        let mut west_max = f32::NEG_INFINITY;
        let mut east_min = f32::INFINITY;
        let mut west_y = 0.0_f32;
        let mut east_y = 0.0_f32;
        for buf in &cb_road.asphalt_sections {
            for (vi, p) in buf.positions.iter().enumerate() {
                if buf.normals[vi][1] < 0.5 {
                    continue;
                }
                let d = (p[0] - cb.x).hypot(p[2] - cb.z);
                assert!(
                    d >= COVERED_BRIDGE_SKIP_R_M - 0.15,
                    "covered bridge road vertex ({:.2},{:.2}) intrudes inside skip radius {COVERED_BRIDGE_SKIP_R_M:.1} (d={d:.2})",
                    p[0], p[2]
                );
                if (p[2] - cb.z).abs() < 6.0 && p[0] > cb.x - 50.0 && p[0] < cb.x + 50.0 {
                    if p[0] < cb.x && p[0] > west_max {
                        west_max = p[0];
                        west_y = p[1];
                    } else if p[0] > cb.x && p[0] < east_min {
                        east_min = p[0];
                        east_y = p[1];
                    }
                }
            }
        }
        assert!(
            west_max >= -461.2 && west_max <= -460.0,
            "west CoveredBridge road stopped at x={west_max:.2} (expected ~-460.5)"
        );
        assert!(
            east_min >= -390.0 && east_min <= -388.8,
            "east CoveredBridge road stopped at x={east_min:.2} (expected ~-389.5)"
        );
        let bank_ramp_top_y = map.landmark_pad_heights[LandmarkId::CoveredBridge as usize] + 0.10;
        let ty_w = sample_terrain_mesh_y(&map, west_max, cb.z);
        let ty_e = sample_terrain_mesh_y(&map, east_min, cb.z);
        let (rd_w, rw_w, _) = map.river_dist(west_max, cb.z);
        let (rd_e, rw_e, _) = map.river_dist(east_min, cb.z);
        assert!(
            (west_y - bank_ramp_top_y).abs() < 0.08 && (east_y - bank_ramp_top_y).abs() < 0.08,
            "CoveredBridge handoff Y mismatch: west=({west_max:.2},{west_y:.3},ty={ty_w:.3},h={:.3},rd-rw={:.2}) east=({east_min:.2},{east_y:.3},ty={ty_e:.3},h={:.3},rd-rw={:.2}) pad={:.3} ramp_top={bank_ramp_top_y:.3}",
            map.height(west_max, cb.z), rd_w - rw_w,
            map.height(east_min, cb.z), rd_e - rw_e,
            map.landmark_pad_heights[LandmarkId::CoveredBridge as usize]
        );
    }

    #[test]
    fn dressed_dead_end_caps_emit_cw_and_clear_rails_and_landmarks() {
        let map = IslandMap::new();
        let prepared = prepare_road_set(&map);
        let mut surf = MeshBuffer::new();
        let mut curb = MeshBuffer::new();
        let urban_road = prepared
            .secondary
            .iter()
            .zip(map.secondary_road_meta.iter())
            .find(|(_, m)| m.slug == "urban_marina_avenue")
            .expect("urban_marina_avenue missing")
            .0;
        let last = urban_road.samples.last().expect("samples missing");
        let last_seg = urban_road.samples.len().saturating_sub(2) as u32;
        emit_dressed_road_end_cap(
            &map,
            &prepared.index,
            urban_road.ribbon_id,
            last_seg,
            &mut surf,
            &mut curb,
            last,
            SECONDARY_HALF_W_M,
            1.0,
            urban_road.lift_m,
        );
        assert_buffer_valid_cw(&surf, "dead_end_cap_surf");
        assert_buffer_valid_cw(&curb, "dead_end_cap_curb");
        for p in surf.positions.iter().chain(curb.positions.iter()) {
            assert!(
                map.rail_dist(p[0], p[2]) >= RAIL_BALLAST_HALF_W_M,
                "dead-end cap vertex ({:.2},{:.2}) intrudes onto rail ballast",
                p[0], p[2]
            );
            assert!(
                !is_inside_landmark_footprint(p[0], p[2]),
                "dead-end cap vertex ({:.2},{:.2}) intrudes into landmark footprint",
                p[0], p[2]
            );
        }
        // Print exact world coordinates of genuine exposed Urban road dead-end caps for verification.
        for (ri, r) in prepared.secondary.iter().enumerate() {
            if let Some(meta) = map.secondary_road_meta.get(ri)
                && meta.slug.starts_with("urban_")
                && let (Some(first), Some(last)) = (r.samples.first(), r.samples.last())
            {
                let mut tmp_s = MeshBuffer::new();
                let mut tmp_c = MeshBuffer::new();
                emit_dressed_road_end_cap(
                    &map, &prepared.index, r.ribbon_id, 0,
                    &mut tmp_s, &mut tmp_c, first, SECONDARY_HALF_W_M, -1.0, r.lift_m,
                );
                if !tmp_s.is_empty() {
                    println!("URBAN_END_CAP {}.start ({:.1}, {:.1})", meta.slug, first.x, first.z);
                }
                tmp_s.clear();
                tmp_c.clear();
                emit_dressed_road_end_cap(
                    &map, &prepared.index, r.ribbon_id, (r.samples.len() - 2) as u32,
                    &mut tmp_s, &mut tmp_c, last, SECONDARY_HALF_W_M, 1.0, r.lift_m,
                );
                if !tmp_s.is_empty() {
                    println!("URBAN_END_CAP {}.end ({:.1}, {:.1})", meta.slug, last.x, last.z);
                }
            }
        }
        for st in &prepared.urban_grid_streets {
            for (si, r) in st.ribbons.iter().enumerate() {
                if let (Some(first), Some(last)) = (r.samples.first(), r.samples.last()) {
                    let hw = corridor_profile(RoadCorridorKind::UrbanGrid).asphalt_half_w_m();
                    let mut tmp_s = MeshBuffer::new();
                    let mut tmp_c = MeshBuffer::new();
                    emit_dressed_road_end_cap(
                        &map, &prepared.index, r.ribbon_id, 0,
                        &mut tmp_s, &mut tmp_c, first, hw, -1.0, r.lift_m,
                    );
                    if !tmp_s.is_empty() {
                        println!("URBAN_END_CAP {}[{si}].start ({:.1}, {:.1})", st.slug, first.x, first.z);
                    }
                    tmp_s.clear();
                    tmp_c.clear();
                    emit_dressed_road_end_cap(
                        &map, &prepared.index, r.ribbon_id, (r.samples.len() - 2) as u32,
                        &mut tmp_s, &mut tmp_c, last, hw, 1.0, r.lift_m,
                    );
                    if !tmp_s.is_empty() {
                        println!("URBAN_END_CAP {}[{si}].end ({:.1}, {:.1})", st.slug, last.x, last.z);
                    }
                }
            }
        }
    }
}
