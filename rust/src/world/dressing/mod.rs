//! Batched `MultiMeshInstance3D` natural dressing across the `4.0 × 2.2 km` island.
//!
//! Pure-Rust layout logic (`compute_world_dressing`) is split into focused sibling modules:
//! - [`spatial`]: footprint-aware OBB/disk exclusion indexing, road/rail/station/pond/vista
//!   clearances, and slope-safe `min_ground_y` anchoring.
//! - [`biome_layouts`]: structured multi-piece geographic site layouts across all 7 biomes
//!   (ranger overlooks, paddocks, terraced orchards, pocket parks, freight depots, civic plazas,
//!   headland gazebos, and dry-shore driftwood jetties).
//! - [`macro_filler`]: biome-authored macro groves, stratified rock outcrops, coastal sea-stack
//!   crags, hedgerow belts, haystacks, and fallen old-growth logs.
//! - [`scatter`]: organic grove-edge trees, boulders, lush shrubs, meadow grass tufts, wildflower
//!   patches, riverbank reeds, and moored coastal sailboats.
//! - [`scene`]: thin Godot bridge emitting distance-culled `MultiMeshInstance3D` batches (shadows
//!   off for ground cover/macro filler) plus one consolidated `SolidFillerBody` `StaticBody3D` per
//!   tile for solid macro filler.

pub mod biome_layouts;
pub mod macro_filler;
pub mod scatter;
pub mod scene;
pub mod spatial;

pub use scene::build_world_dressing_scene;
pub use spatial::{
    Obb2, footprint_sample_points, in_any_pond, in_rural_vista_corridor, parked_vehicle_positions,
};

use crate::world::districts::DistrictLayouts;
use crate::world::map::IslandMap;
use crate::world::terrain_chunk::STATIC_TILE_SIZE_M;
use rand::SeedableRng;
use rand::rngs::StdRng;
use std::collections::BTreeMap;

/// Explicit deterministic RNG seed for island-wide natural dressing scatter.
pub const WORLD_DRESSING_SEED: u64 = 0x4652_495A_5A59_4452;

/// Sub-grid divisions per axis inside each `400 × 400 m` tile for ground cover (`2×2 = 200 m` cells).
const DRESSING_GROUND_COVER_SUB_GRID_DIVS: usize = 2;

// Minimum guaranteed per-instance visibility ranges per dressing class (meters).
// `scene.rs` expands each emitted batch's `visibility_range_end` by its 3D bounding radius.
const VIS_RANGE_PINE_GROVE_M: f32 = 950.0;
const VIS_RANGE_OAK_GROVE_M: f32 = 800.0;
const VIS_RANGE_ROCK_OUTCROP_M: f32 = 800.0;
const VIS_RANGE_COASTAL_CRAG_M: f32 = 740.0;
const VIS_RANGE_HEDGEROW_BELT_M: f32 = 360.0;
const VIS_RANGE_HAYSTACK_MOUND_M: f32 = 420.0;
const VIS_RANGE_FALLEN_LOG_M: f32 = 320.0;
const VIS_RANGE_SPLIT_RAIL_FENCE_M: f32 = 400.0;
const VIS_RANGE_ORCHARD_ROW_M: f32 = 720.0;
const VIS_RANGE_WOODLAND_CAMP_M: f32 = 520.0;
const VIS_RANGE_PARK_GAZEBO_M: f32 = 680.0;
const VIS_RANGE_GARDEN_BED_M: f32 = 340.0;
const VIS_RANGE_HARBOR_CARGO_M: f32 = 500.0;
const VIS_RANGE_PLAZA_FOUNTAIN_M: f32 = 600.0;
const VIS_RANGE_DRIFTWOOD_DOCK_M: f32 = 520.0;
const VIS_RANGE_PINES_M: f32 = 430.0;
const VIS_RANGE_OAKS_M: f32 = 340.0;
const VIS_RANGE_BOULDERS_M: f32 = 250.0;
const VIS_RANGE_BUSHES_M: f32 = 145.0;
const VIS_RANGE_GRASS_M: f32 = 62.0;
const VIS_RANGE_WILDFLOWERS_M: f32 = 105.0;
const VIS_RANGE_REEDS_M: f32 = 135.0;
const VIS_RANGE_BOATS_M: f32 = 440.0;

/// Canonical dressing geometry bucket batched into one `MultiMeshInstance3D` per terrain tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DressingKind {
    PineGrove,
    OakGrove,
    RockOutcrop,
    CoastalCrag,
    HedgerowBelt,
    HaystackMound,
    FallenLog,
    SplitRailFenceRun,
    OrchardRowCluster,
    WoodlandTimberCamp,
    ParkGazeboPavilion,
    GardenTrellisBed,
    HarborCargoCluster,
    PlazaKioskFountain,
    CoastalDriftwoodDock,
    Pine,
    Oak,
    Boulder,
    Bush,
    GrassTuft,
    Wildflower,
    CattailReed,
    CoastalBoat,
}

impl DressingKind {
    /// All dressing kinds in deterministic serialization order.
    pub const ALL: [Self; 23] = [
        Self::PineGrove,
        Self::OakGrove,
        Self::RockOutcrop,
        Self::CoastalCrag,
        Self::HedgerowBelt,
        Self::HaystackMound,
        Self::FallenLog,
        Self::SplitRailFenceRun,
        Self::OrchardRowCluster,
        Self::WoodlandTimberCamp,
        Self::ParkGazeboPavilion,
        Self::GardenTrellisBed,
        Self::HarborCargoCluster,
        Self::PlazaKioskFountain,
        Self::CoastalDriftwoodDock,
        Self::Pine,
        Self::Oak,
        Self::Boulder,
        Self::Bush,
        Self::GrassTuft,
        Self::Wildflower,
        Self::CattailReed,
        Self::CoastalBoat,
    ];

    /// Node name emitted inside each `DressingTile_{tx}_{tz}` container.
    pub const fn node_name(self) -> &'static str {
        match self {
            Self::PineGrove => "PineGroves",
            Self::OakGrove => "OakGroves",
            Self::RockOutcrop => "RockOutcrops",
            Self::CoastalCrag => "CoastalCrags",
            Self::HedgerowBelt => "HedgerowBelts",
            Self::HaystackMound => "HaystackMounds",
            Self::FallenLog => "FallenLogs",
            Self::SplitRailFenceRun => "SplitRailFenceRuns",
            Self::OrchardRowCluster => "OrchardRowClusters",
            Self::WoodlandTimberCamp => "WoodlandTimberCamps",
            Self::ParkGazeboPavilion => "ParkGazeboPavilions",
            Self::GardenTrellisBed => "GardenTrellisBeds",
            Self::HarborCargoCluster => "HarborCargoClusters",
            Self::PlazaKioskFountain => "PlazaKioskFountains",
            Self::CoastalDriftwoodDock => "CoastalDriftwoodDocks",
            Self::Pine => "Pines",
            Self::Oak => "Oaks",
            Self::Boulder => "Boulders",
            Self::Bush => "Bushes",
            Self::GrassTuft => "GrassTufts",
            Self::Wildflower => "Wildflowers",
            Self::CattailReed => "CattailReeds",
            Self::CoastalBoat => "CoastalBoats",
        }
    }

    /// Minimum guaranteed per-instance visibility distance in meters for this dressing kind.
    /// `scene.rs` adds each emitted batch's 3D bounding radius so Godot's AABB-centered distance
    /// check never hides instances inside their own visibility radius.
    pub const fn vis_range_end_m(self) -> f32 {
        match self {
            Self::PineGrove => VIS_RANGE_PINE_GROVE_M,
            Self::OakGrove => VIS_RANGE_OAK_GROVE_M,
            Self::RockOutcrop => VIS_RANGE_ROCK_OUTCROP_M,
            Self::CoastalCrag => VIS_RANGE_COASTAL_CRAG_M,
            Self::HedgerowBelt => VIS_RANGE_HEDGEROW_BELT_M,
            Self::HaystackMound => VIS_RANGE_HAYSTACK_MOUND_M,
            Self::FallenLog => VIS_RANGE_FALLEN_LOG_M,
            Self::SplitRailFenceRun => VIS_RANGE_SPLIT_RAIL_FENCE_M,
            Self::OrchardRowCluster => VIS_RANGE_ORCHARD_ROW_M,
            Self::WoodlandTimberCamp => VIS_RANGE_WOODLAND_CAMP_M,
            Self::ParkGazeboPavilion => VIS_RANGE_PARK_GAZEBO_M,
            Self::GardenTrellisBed => VIS_RANGE_GARDEN_BED_M,
            Self::HarborCargoCluster => VIS_RANGE_HARBOR_CARGO_M,
            Self::PlazaKioskFountain => VIS_RANGE_PLAZA_FOUNTAIN_M,
            Self::CoastalDriftwoodDock => VIS_RANGE_DRIFTWOOD_DOCK_M,
            Self::Pine => VIS_RANGE_PINES_M,
            Self::Oak => VIS_RANGE_OAKS_M,
            Self::Boulder => VIS_RANGE_BOULDERS_M,
            Self::Bush => VIS_RANGE_BUSHES_M,
            Self::GrassTuft => VIS_RANGE_GRASS_M,
            Self::Wildflower => VIS_RANGE_WILDFLOWERS_M,
            Self::CattailReed => VIS_RANGE_REEDS_M,
            Self::CoastalBoat => VIS_RANGE_BOATS_M,
        }
    }

    /// Sub-grid divisions per axis inside each `400 × 400 m` dressing tile.
    /// Ground cover uses `2×2` (`200 × 200 m` cells) to shrink bounding-radius compensation;
    /// trees, rocks, and macro structures stay `1×1` to preserve exact node names and draw calls.
    pub const fn sub_grid_divs(self) -> usize {
        match self {
            Self::Bush | Self::GrassTuft | Self::Wildflower | Self::CattailReed => {
                DRESSING_GROUND_COVER_SUB_GRID_DIVS
            }
            _ => 1,
        }
    }

    /// Local unscaled half-extents `[hx, hz]` in meters used for footprint perimeter checks.
    pub const fn footprint_half_extents_m(self) -> [f32; 2] {
        match self {
            Self::PineGrove => [5.7, 5.4],
            Self::OakGrove => [6.2, 4.8],
            Self::RockOutcrop => [5.5, 5.05],
            Self::CoastalCrag => [5.25, 5.15],
            Self::HedgerowBelt => [2.25, 7.55],
            Self::HaystackMound => [4.15, 2.65],
            Self::FallenLog => [1.8, 5.1],
            Self::SplitRailFenceRun => [0.85, 7.1],
            Self::OrchardRowCluster => [2.4, 7.1],
            Self::WoodlandTimberCamp => [4.3, 3.3],
            Self::ParkGazeboPavilion => [3.5, 3.5],
            Self::GardenTrellisBed => [3.3, 1.7],
            Self::HarborCargoCluster => [3.9, 2.7],
            Self::PlazaKioskFountain => [3.7, 3.7],
            Self::CoastalDriftwoodDock => [2.3, 4.4],
            Self::Pine => [2.4, 2.4],
            Self::Oak => [2.6, 2.6],
            Self::Boulder => [1.6, 1.6],
            Self::Bush => [1.2, 1.2],
            Self::GrassTuft => [0.5, 0.5],
            Self::Wildflower => [0.55, 0.55],
            Self::CattailReed => [0.55, 0.55],
            Self::CoastalBoat => [2.0, 4.5],
        }
    }

    /// True when rendered with `foliage.gdshader` supporting `INSTANCE_CUSTOM` color tinting.
    pub const fn uses_foliage_shader(self) -> bool {
        matches!(
            self,
            Self::PineGrove
                | Self::OakGrove
                | Self::HedgerowBelt
                | Self::OrchardRowCluster
                | Self::GardenTrellisBed
                | Self::Pine
                | Self::Oak
                | Self::Bush
                | Self::GrassTuft
                | Self::Wildflower
                | Self::CattailReed
        )
    }

    /// True for solid batched dressing that receives compound primitive colliders in `SolidFillerBody`.
    pub const fn has_solid_collider(self) -> bool {
        !matches!(
            self,
            Self::Bush | Self::GrassTuft | Self::Wildflower | Self::CattailReed
        )
    }

    /// True for tall items subject to extra road/rail/sightline-wedge clearances.
    pub const fn is_tall(self) -> bool {
        matches!(
            self,
            Self::PineGrove
                | Self::OakGrove
                | Self::RockOutcrop
                | Self::OrchardRowCluster
                | Self::ParkGazeboPavilion
                | Self::Pine
                | Self::Oak
        )
    }

    /// True for macro dressing items whose full rotated footprint perimeter is audited.
    pub const fn is_macro(self) -> bool {
        matches!(
            self,
            Self::PineGrove
                | Self::OakGrove
                | Self::RockOutcrop
                | Self::CoastalCrag
                | Self::HedgerowBelt
                | Self::HaystackMound
                | Self::FallenLog
                | Self::SplitRailFenceRun
                | Self::OrchardRowCluster
                | Self::WoodlandTimberCamp
                | Self::ParkGazeboPavilion
                | Self::GardenTrellisBed
                | Self::HarborCargoCluster
                | Self::PlazaKioskFountain
                | Self::CoastalDriftwoodDock
        )
    }

    /// True for aquatic/coastal-water items (`CoastalBoat`, `CoastalCrag`).
    pub const fn is_coastal_or_water(self) -> bool {
        matches!(self, Self::CoastalBoat | Self::CoastalCrag)
    }
}

/// Single deterministic dressing instance placed in world meters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DressingInstance {
    pub kind: DressingKind,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub yaw_rad: f32,
    pub scale_xz: f32,
    pub scale_y: f32,
    /// Per-instance tint `(r, g, b, blend)` consumed by `foliage.gdshader` via `INSTANCE_CUSTOM`.
    pub custom_tint: [f32; 4],
}

/// Complete tile-bucketed natural dressing layout ready for baking.
#[derive(Debug, Clone, PartialEq)]
pub struct WorldDressingLayout {
    /// Placements grouped by static `400 × 400 m` tile coordinates `(tx, tz)` then `DressingKind`.
    pub tiles: BTreeMap<(i32, i32), BTreeMap<DressingKind, Vec<DressingInstance>>>,
}

impl WorldDressingLayout {
    /// Total instance count across every tile and dressing kind.
    pub fn total_instances(&self) -> usize {
        self.tiles
            .values()
            .flat_map(|m| m.values())
            .map(Vec::len)
            .sum()
    }

    /// Total instances of a specific `DressingKind` across the whole island.
    pub fn count_kind(&self, kind: DressingKind) -> usize {
        self.tiles
            .values()
            .filter_map(|m| m.get(&kind))
            .map(Vec::len)
            .sum()
    }

    /// Number of non-empty static `400 × 400 m` tiles containing dressing.
    pub fn tile_count(&self) -> usize {
        self.tiles.len()
    }

    pub(crate) fn push(&mut self, inst: DressingInstance) {
        let tx = (inst.x / STATIC_TILE_SIZE_M).floor() as i32;
        let tz = (inst.z / STATIC_TILE_SIZE_M).floor() as i32;
        self.tiles
            .entry((tx, tz))
            .or_default()
            .entry(inst.kind)
            .or_default()
            .push(inst);
    }
}

/// Compute all deterministic batched macro and scatter natural dressing placements across the island.
pub fn compute_world_dressing(
    map: &IslandMap,
    districts: &DistrictLayouts,
) -> WorldDressingLayout {
    let mut rng = StdRng::seed_from_u64(WORLD_DRESSING_SEED);
    let mut layout = WorldDressingLayout {
        tiles: BTreeMap::new(),
    };
    let mut excl = spatial::ExclusionIndex::build(districts);
    let mut tree_grid = spatial::SpatialDiskGrid::new(spatial::TREE_GRID_CELL_M);
    let mut macro_grid = spatial::SpatialDiskGrid::new(spatial::MACRO_GRID_CELL_M);

    let mut anchors = biome_layouts::place_biome_layouts(
        map,
        &mut rng,
        &mut excl,
        &mut tree_grid,
        &mut macro_grid,
        &mut layout,
    );

    macro_filler::scatter_macro_filler(
        map,
        &mut rng,
        &mut excl,
        &mut tree_grid,
        &mut macro_grid,
        &mut anchors,
        &mut layout,
    );

    scatter::scatter_all_foliage_and_props(
        map,
        districts,
        &mut rng,
        &mut excl,
        &mut tree_grid,
        &anchors,
        &mut layout,
    );

    layout
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::districts::compute_district_layouts;
    use crate::world::map::coastline::segment_dist;
    use crate::world::map::{WORLD_HALF_D, WORLD_HALF_W};
    use crate::world::terrain_chunk::in_museum_bay_sightline_wedge;

    #[test]
    fn world_dressing_is_deterministic_dense_and_respects_clearances() {
        let map = IslandMap::new();
        let districts = compute_district_layouts(&map);
        let a = compute_world_dressing(&map, &districts);
        let b = compute_world_dressing(&map, &districts);
        assert_eq!(a, b, "compute_world_dressing must be deterministic");

        let pine_groves = a.count_kind(DressingKind::PineGrove);
        let oak_groves = a.count_kind(DressingKind::OakGrove);
        let outcrops = a.count_kind(DressingKind::RockOutcrop);
        let crags = a.count_kind(DressingKind::CoastalCrag);
        let hedgerows = a.count_kind(DressingKind::HedgerowBelt);
        let haystacks = a.count_kind(DressingKind::HaystackMound);
        let logs = a.count_kind(DressingKind::FallenLog);
        let fences = a.count_kind(DressingKind::SplitRailFenceRun);
        let orchards = a.count_kind(DressingKind::OrchardRowCluster);
        let camps = a.count_kind(DressingKind::WoodlandTimberCamp);
        let gazebos = a.count_kind(DressingKind::ParkGazeboPavilion);
        let garden_beds = a.count_kind(DressingKind::GardenTrellisBed);
        let cargo = a.count_kind(DressingKind::HarborCargoCluster);
        let fountains = a.count_kind(DressingKind::PlazaKioskFountain);
        let docks = a.count_kind(DressingKind::CoastalDriftwoodDock);

        let pines = a.count_kind(DressingKind::Pine);
        let oaks = a.count_kind(DressingKind::Oak);
        let trees = pines + oaks;
        let boulders = a.count_kind(DressingKind::Boulder);
        let bushes = a.count_kind(DressingKind::Bush);
        let grass = a.count_kind(DressingKind::GrassTuft);
        let flowers = a.count_kind(DressingKind::Wildflower);
        let reeds = a.count_kind(DressingKind::CattailReed);
        let boats = a.count_kind(DressingKind::CoastalBoat);
        let total = a.total_instances();
        let macro_total: usize = DressingKind::ALL
            .iter()
            .filter(|k| k.is_macro())
            .map(|&k| a.count_kind(k))
            .sum();

        println!(
            "dressing counts (23 kinds): pine_groves={pine_groves} oak_groves={oak_groves} outcrops={outcrops} crags={crags} hedgerows={hedgerows} haystacks={haystacks} logs={logs} fences={fences} orchards={orchards} camps={camps} gazebos={gazebos} garden_beds={garden_beds} cargo={cargo} fountains={fountains} docks={docks} pines={pines} oaks={oaks} boulders={boulders} bushes={bushes} grass={grass} flowers={flowers} reeds={reeds} boats={boats} macro_total={macro_total} total={total} tiles={}",
            a.tile_count(),
        );

        assert_eq!(DressingKind::ALL.len(), 23);
        assert!(pine_groves >= 540, "expected >= 540 pine groves, got {pine_groves}");
        assert!(oak_groves >= 440, "expected >= 440 oak groves, got {oak_groves}");
        assert!(outcrops >= 150, "expected >= 150 rock outcrops, got {outcrops}");
        assert!(crags >= 60, "expected >= 60 coastal crags, got {crags}");
        assert!(hedgerows >= 140, "expected >= 140 hedgerow belts, got {hedgerows}");
        assert!(haystacks >= 65, "expected >= 65 haystack mounds, got {haystacks}");
        assert!(logs >= 110, "expected >= 110 fallen logs, got {logs}");
        assert!(fences >= 36, "expected >= 36 split-rail fence runs, got {fences}");
        assert!(orchards >= 18, "expected >= 18 orchard row clusters, got {orchards}");
        assert!(camps >= 12, "expected >= 12 woodland timber camps, got {camps}");
        assert!(gazebos >= 16, "expected >= 16 park gazebo pavilions, got {gazebos}");
        assert!(garden_beds >= 32, "expected >= 32 garden trellis beds, got {garden_beds}");
        assert!(cargo >= 12, "expected >= 12 harbor cargo clusters, got {cargo}");
        assert!(fountains >= 6, "expected >= 6 plaza kiosk fountains, got {fountains}");
        assert!(docks >= 8, "expected >= 8 coastal driftwood docks, got {docks}");
        assert!(macro_total >= 1650, "expected >= 1650 macro instances, got {macro_total}");
        assert!(trees >= 5500, "expected >= 5500 batched trees, got {trees}");
        assert!(boulders >= 600, "expected >= 600 hillside/river boulders, got {boulders}");
        assert!(bushes >= 3600, "expected >= 3600 bushes, got {bushes}");
        assert!(grass >= 4200, "expected >= 4200 grass tufts, got {grass}");
        assert!(flowers >= 2100, "expected >= 2100 wildflower patches, got {flowers}");
        assert!(reeds >= 550, "expected >= 550 riverbank reeds, got {reeds}");
        assert!(boats >= 18, "expected >= 18 coastal boats, got {boats}");
        assert!(total >= 14000, "expected >= 14000 total dressing instances, got {total}");

        // Confirm every new structured layout kind lands inside its intended biome(s).
        let mut by_district = std::collections::BTreeMap::<(u8, DressingKind), usize>::new();
        for kinds in a.tiles.values() {
            for (&kind, list) in kinds {
                for inst in list {
                    let d = map.district_at(inst.x, inst.z);
                    *by_district.entry((d as u8, kind)).or_default() += 1;
                }
            }
        }
        use crate::world::map::District;
        let dc = |d: District, k: DressingKind| -> usize {
            by_district.get(&(d as u8, k)).copied().unwrap_or(0)
        };
        assert!(dc(District::Frontier, DressingKind::WoodlandTimberCamp) >= 8, "Frontier camps");
        assert!(dc(District::Frontier, DressingKind::CoastalDriftwoodDock) >= 2, "Frontier docks");
        assert!(dc(District::Rural, DressingKind::SplitRailFenceRun) >= 20, "Rural fences");
        assert!(dc(District::Rural, DressingKind::OrchardRowCluster) >= 8, "Rural orchards");
        assert!(dc(District::Rural, DressingKind::CoastalDriftwoodDock) >= 2, "Rural river jetties");
        assert!(dc(District::Rurban, DressingKind::ParkGazeboPavilion) >= 4, "Rurban gazebos");
        assert!(dc(District::Rurban, DressingKind::OrchardRowCluster) >= 6, "Rurban orchards");
        assert!(dc(District::Rurban, DressingKind::SplitRailFenceRun) >= 10, "Rurban fences");
        assert!(dc(District::Suburban, DressingKind::ParkGazeboPavilion) >= 5, "Suburban gazebos");
        assert!(dc(District::Suburban, DressingKind::GardenTrellisBed) >= 10, "Suburban garden beds");
        assert!(dc(District::Suburban, DressingKind::CoastalDriftwoodDock) >= 2, "Suburban pond jetties");
        assert!(dc(District::PeriUrban, DressingKind::HarborCargoCluster) >= 2, "PeriUrban cargo depots");
        assert!(dc(District::PeriUrban, DressingKind::ParkGazeboPavilion) >= 1, "PeriUrban rest stops");
        assert!(dc(District::Urban, DressingKind::PlazaKioskFountain) >= 2, "Urban civic plazas");
        assert!(dc(District::Urban, DressingKind::HarborCargoCluster) >= 2, "Urban harbor cargo");
        assert!(dc(District::Megalopolis, DressingKind::PlazaKioskFountain) >= 2, "Megalopolis courtyards");
        assert!(dc(District::Megalopolis, DressingKind::ParkGazeboPavilion) >= 2, "Megalopolis headland gazebos");
        assert!(dc(District::Megalopolis, DressingKind::HarborCargoCluster) >= 2, "Megalopolis SE cargo");

        for ((tx, tz), kinds) in &a.tiles {
            let x0 = *tx as f32 * STATIC_TILE_SIZE_M;
            let z0 = *tz as f32 * STATIC_TILE_SIZE_M;
            for (&kind, list) in kinds {
                for inst in list {
                    assert!(inst.x.is_finite() && inst.y.is_finite() && inst.z.is_finite());
                    assert!(
                        inst.x >= x0 && inst.x <= x0 + STATIC_TILE_SIZE_M + 1e-3,
                        "tile ({tx},{tz}) x out of bounds: {}",
                        inst.x
                    );
                    assert!(
                        inst.z >= z0 && inst.z <= z0 + STATIC_TILE_SIZE_M + 1e-3,
                        "tile ({tx},{tz}) z out of bounds: {}",
                        inst.z
                    );
                    assert!(
                        inst.x.abs() <= WORLD_HALF_W && inst.z.abs() <= WORLD_HALF_D,
                        "{kind:?} outside world bounds"
                    );
                    match kind {
                        DressingKind::CoastalBoat => {
                            assert!(!map.is_land(inst.x, inst.z), "coastal boat on land");
                        }
                        DressingKind::CoastalCrag => {
                            let mask = map.land_mask(inst.x, inst.z);
                            assert!(
                                (-0.16..=0.16).contains(&mask),
                                "coastal crag mask out of range: {mask:.3}"
                            );
                            assert!(
                                !in_museum_bay_sightline_wedge(inst.x, inst.z),
                                "coastal crag entered Museum->Dome wedge"
                            );
                        }
                        _ => {
                            assert!(map.is_land(inst.x, inst.z), "{kind:?} not on land");
                            let pond_pad = if kind.is_tall() { 1.5 } else { 0.5 };
                            assert!(
                                !in_any_pond(&map, inst.x, inst.z, pond_pad),
                                "{kind:?} inside freshwater pond at ({:.1},{:.1})",
                                inst.x,
                                inst.z
                            );
                            for rb in &map.river_bridges {
                                let (ts, te) = IslandMap::river_bridge_touchdown_points(rb);
                                assert!(
                                    segment_dist(ts, te, inst.x, inst.z) >= rb.half_width + 2.0,
                                    "{kind:?} overlaps river bridge {} at ({:.1},{:.1})",
                                    rb.name,
                                    inst.x,
                                    inst.z
                                );
                            }
                            if kind.is_tall() {
                                assert!(
                                    !in_museum_bay_sightline_wedge(inst.x, inst.z),
                                    "{kind:?} entered Museum->Dome wedge"
                                );
                            }
                        }
                    }
                }
            }
        }

        // Verify all 3 reference tree bands (Central Park, river_main banks, Frontier/Rural seam) are lush.
        let mut central_park_trees = 0usize;
        let mut river_bank_trees = 0usize;
        let mut seam_trees = 0usize;
        for kinds in a.tiles.values() {
            for (&kind, list) in kinds {
                if !matches!(
                    kind,
                    DressingKind::Pine
                        | DressingKind::Oak
                        | DressingKind::PineGrove
                        | DressingKind::OakGrove
                ) {
                    continue;
                }
                for inst in list {
                    if (inst.x - 225.0).hypot(inst.z + 195.0) < 125.0 {
                        central_park_trees += 1;
                    }
                    let (rd, rw, _) = map.river_dist(inst.x, inst.z);
                    if rd >= rw && rd <= rw + 55.0 {
                        river_bank_trees += 1;
                    }
                    if (-920.0..=-660.0).contains(&inst.x) {
                        seam_trees += 1;
                    }
                }
            }
        }
        assert!(
            central_park_trees >= 40,
            "expected lush Suburban Central Park framing trees, got {central_park_trees}"
        );
        assert!(
            river_bank_trees >= 250,
            "expected lush river_main bank tree band, got {river_bank_trees}"
        );
        assert!(
            seam_trees >= 350,
            "expected lush Frontier/Rural seam tree band, got {seam_trees}"
        );
    }
}
