//! Canonical owner of `IslandWorld/StoryWorldOverlay/LM_<Id>/{OrderGroup, MadnessGroup}` mounting
//! and zero-rebuild visibility + collision swapping between `Order` and `Madness`/`Celebration`.
//!
//! Pure-Rust landmark-to-episode mapping and mood counters are tested under `cargo test`; the thin
//! Godot wrapper sits as a sibling of `Landmarks` outside `ChaosProps` so `WorldStreamer` never
//! collects overlay props.

use crate::game::pa_system::PA_SPEAKERS;
use crate::game::story::{BiomeMood, ClueMarkVariant, EPISODE_COUNT, EpisodeId, ShinyKind};
use crate::physics::tuning::COLLISION_LAYER_WORLD;
use crate::world::builders::frontier::{
    FIRE_LOOKOUT_DOG_GATE_GAP_W_M, FIRE_LOOKOUT_DOG_GATE_LOCAL_M, FIRE_LOOKOUT_DOG_START_LOCAL_M,
    FIRE_LOOKOUT_FOGHORN_SOCKET_LOCAL_M, FIRE_LOOKOUT_LADLE_LOCAL_M, FIRE_LOOKOUT_RANGER_LOCAL_M,
    FIRE_LOOKOUT_STASH_MOUNT_LOCAL_M,
};
use crate::world::builders::megalopolis::{
    DOME_ATRIUM_LOCK_LOCAL_M, DOME_TROPHY_LOCAL_M, METRO_DEPARTURE_BOARD_LOCAL_M,
    METRO_TURNSTILE_LOCAL_M,
};
use crate::world::builders::suburban::{
    CULDESAC_CLOCHE_LOCAL_M, CULDESAC_DECIBEL_LOCAL_M, CULDESAC_HOA_LOCAL_M,
    CULDESAC_STAGE_LOCAL_M, SKATE_PARK_BARRICADE_GAP_W_M, SKATE_PARK_BARRICADE_LOCAL_M,
    SKATE_PARK_KID_LOCAL_M,
};
use crate::world::builders::urban::{
    MUSEUM_CURATOR_LOCAL_M, MUSEUM_EAST_VENT_LOCAL_M, MUSEUM_LOBBY_BOTS_LOCAL_M,
    MUSEUM_PEDESTAL_SOCKETS_LOCAL_M, MUSEUM_PHOTO_LOCAL_M, MUSEUM_VAULT_GRATE_LOCAL_M,
    MUSEUM_VAULT_LOCAL_M,
};
use crate::world::builders::{local_to_world, mat_ref};
use crate::world::landmarks::LandmarkId;
use crate::world::map::{IslandMap, RailLoopId};
use crate::world::materials::{MaterialKey, MaterialPalette};
use crate::world::mesh_cache::MeshCache;
use crate::world::story_decals::{
    attach_clue_sticker_node, build_story_decal_quad, make_story_decal_material_with_frost,
};
use crate::world::story_meshes::{
    build_decibel_meter_buffer, build_pa_loudspeaker_node, build_shiny_hero_visual,
    build_story_accessory_node, build_velvet_cloche_buffer,
};
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::{
    ArrayMesh, BoxShape3D, CollisionShape3D, Material, MeshInstance3D, Node, Node3D, QuadMesh,
    RigidBody3D, StaticBody3D,
};
use godot::prelude::*;
use std::collections::HashMap;

/// Root node name mounted as a direct child of `IslandWorld`.
pub const STORY_OVERLAY_ROOT_NAME: &str = "StoryWorldOverlay";
/// Child container holding `Order`-phase props/signage per landmark.
pub const ORDER_GROUP_NAME: &str = "OrderGroup";
/// Child container holding `Madness`/`Celebration`-phase props/signage per landmark.
pub const MADNESS_GROUP_NAME: &str = "MadnessGroup";
/// Idempotent Ep 1 `OrderGroup` container child name.
const EP1_ORDER_CONTAINER_NAME: &str = "Ep1OrderProps";
/// Idempotent Ep 1 `MadnessGroup` container child name.
const EP1_MADNESS_CONTAINER_NAME: &str = "Ep1MadnessProps";
/// Idempotent Ep 2 `OrderGroup` container child name.
const EP2_ORDER_CONTAINER_NAME: &str = "Ep2OrderProps";
/// Idempotent Ep 2 `MadnessGroup` container child name.
const EP2_MADNESS_CONTAINER_NAME: &str = "Ep2MadnessProps";
/// Idempotent Ep 3 `OrderGroup` container child name.
const EP3_ORDER_CONTAINER_NAME: &str = "Ep3OrderProps";
/// Idempotent Ep 3 `MadnessGroup` container child name.
const EP3_MADNESS_CONTAINER_NAME: &str = "Ep3MadnessProps";
/// Idempotent Ep 4 `OrderGroup` container child name.
const EP4_ORDER_CONTAINER_NAME: &str = "Ep4OrderProps";
/// Idempotent Ep 4 `MadnessGroup` container child name.
const EP4_MADNESS_CONTAINER_NAME: &str = "Ep4MadnessProps";
/// World-space `StoryWorldOverlay` child container for `MegalopolisLoop` `Order` station props.
const EP4_STATIONS_ORDER_NAME: &str = "Ep4StationsOrder";
/// World-space `StoryWorldOverlay` child container for `MegalopolisLoop` `Madness` station props.
const EP4_STATIONS_MADNESS_NAME: &str = "Ep4StationsMadness";
/// Name of the toggleable `FireLookout` treeline stray-dog gate `StaticBody3D`.
pub const EP1_DOG_GATE_NAME: &str = "Ep1DogGate";
/// Name of the toggleable `SuburbanSkatePark` symmetry barricade `StaticBody3D`.
pub const EP2_SKATE_BARRICADE_NAME: &str = "Ep2SkateBarricade";
/// Name of the toggleable `CityArtMuseum` breakaway vault grate `StaticBody3D`.
pub const EP3_VAULT_GRATE_NAME: &str = "Ep3VaultGrate";
/// Name of the toggleable `MetroSkybridgePlaza` turnstile barrier `StaticBody3D`.
pub const EP4_TURNSTILE_BARRIER_NAME: &str = "Ep4TurnstileBarrier";
/// Name of the toggleable `ObservationDome` sealed atrium Trophy lock `StaticBody3D`.
pub const EP4_TROPHY_LOCK_NAME: &str = "Ep4TrophyLock";
/// Name of the `ObservationDome` sibling frosted shutter ring (independent of `Order`/`Madness`).
pub const EP4_FROSTED_SHUTTERS_NAME: &str = "FrostedShutters";
/// World-space `StoryWorldOverlay` child container for the 23 physical PA loudspeaker poles.
pub const PA_LOUDSPEAKERS_CONTAINER_NAME: &str = "PaLoudspeakers";
/// Visibility cull distance for Ep 1/Ep 2/Ep 3/Ep 4 story overlay props (meters).
const EP1_PROP_VIS_RANGE_M: f32 = 90.0;
/// `story_print_atlas.png` sub-rect for the orange `"PAUSED"` cone placard (col 0, row 0).
const ATLAS_UV_PAUSED: [f32; 4] = [0.0, 0.0, 0.5, 0.25];
/// `story_print_atlas.png` sub-rect for the `"SPECIMEN #0"` placard (col 1, row 0).
const ATLAS_UV_SPECIMEN_ZERO: [f32; 4] = [0.5, 0.0, 0.5, 0.25];
/// `story_print_atlas.png` sub-rect for the `"999% WOBBLY"` flipped scorecard (col 0, row 1).
const ATLAS_UV_WOBBLY_SCORECARD: [f32; 4] = [0.0, 0.25, 0.5, 0.25];
/// `story_print_atlas.png` sub-rect for the `"NO SMUDGES"` museum plaque (col 1, row 1).
const ATLAS_UV_NO_SMUDGES: [f32; 4] = [0.5, 0.25, 0.5, 0.25];
/// `story_print_atlas.png` sub-rect for the `"SILENCE"` HOA sign (col 0, row 2).
const ATLAS_UV_SILENCE: [f32; 4] = [0.0, 0.50, 0.5, 0.25];
/// `story_print_atlas.png` sub-rect for the `"LATE? / FUN? / WOBBLE!"` flipped board (col 1, row 2).
const ATLAS_UV_DEPARTURE_FLIP: [f32; 4] = [0.5, 0.50, 0.5, 0.25];
/// `story_print_atlas.png` sub-rect for taped kid crayon drawings (col 0, row 3).
const ATLAS_UV_KID_DRAWING: [f32; 4] = [0.0, 0.75, 0.5, 0.25];
/// `story_print_atlas.png` sub-rect for the rainbow chalk mural (col 1, row 3).
const ATLAS_UV_RAINBOW: [f32; 4] = [0.5, 0.75, 0.5, 0.25];

/// Canonical ordered list of all 12 Episode 1 (`Frontier` + `Rural`) landmarks.
pub const EP1_LANDMARKS: [LandmarkId; 12] = [
    LandmarkId::FireLookout,
    LandmarkId::PineRidgeCampground,
    LandmarkId::WildernessLodge,
    LandmarkId::HistoricCaveMine,
    LandmarkId::ScenicFallsViewpoint,
    LandmarkId::TimberMill,
    LandmarkId::RedBarnWindmill,
    LandmarkId::AppleOrchardMarket,
    LandmarkId::EquestrianRanch,
    LandmarkId::RiverKayakPicnic,
    LandmarkId::CoveredBridge,
    LandmarkId::CountryFairground,
];

/// Canonical ordered list of all 7 Episode 2 (`Suburban` + `Rurban`) landmarks.
pub const EP2_LANDMARKS: [LandmarkId; 7] = [
    LandmarkId::CulDeSacsPools,
    LandmarkId::SuburbanSkatePark,
    LandmarkId::WaterTower,
    LandmarkId::StripMall,
    LandmarkId::BotanicalGarden,
    LandmarkId::HeritageAmphitheater,
    LandmarkId::GolfCourseClubhouse,
];

/// Canonical ordered list of all 9 Episode 3 (`PeriUrban` + `Urban`) landmarks.
pub const EP3_LANDMARKS: [LandmarkId; 9] = [
    LandmarkId::CityArtMuseum,
    LandmarkId::FoodTruckPlaza,
    LandmarkId::Planetarium,
    LandmarkId::FountainSquare,
    LandmarkId::ClockTowerPlaza,
    LandmarkId::SeafoodMarket,
    LandmarkId::BoardwalkMarina,
    LandmarkId::Aquarium,
    LandmarkId::ArcadeBazaar,
];

/// Canonical ordered list of all 5 Episode 4 (`Megalopolis`) landmarks.
pub const EP4_LANDMARKS: [LandmarkId; 5] = [
    LandmarkId::ObservationDome,
    LandmarkId::CoastalLighthouse,
    LandmarkId::HistoricFort,
    LandmarkId::CarnivalPier,
    LandmarkId::MetroSkybridgePlaza,
];

/// Exact world-space anchor coordinates for Episode 4's Megalopolis finale set-pieces.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ep4MegalopolisPoints {
    pub dome_origin: Vector3,
    pub dome_yaw: f32,
    pub trophy_pos: Vector3,
    pub atrium_lock_pos: Vector3,
    pub metro_origin: Vector3,
    pub metro_yaw: f32,
    pub turnstile_pos: Vector3,
    pub lighthouse_origin: Vector3,
    pub lighthouse_yaw: f32,
    pub station_switch_positions: [Vector3; 4],
}

/// Pure-math computation of Ep 4 Megalopolis landmark & 4 `MegalopolisLoop` rail station positions.
pub fn compute_ep4_megalopolis_points(map: &IslandMap) -> Ep4MegalopolisPoints {
    let dome_spec = LandmarkId::ObservationDome.spec();
    let dome_origin = Vector3::new(dome_spec.x, map.height(dome_spec.x, dome_spec.z), dome_spec.z);
    let dome_world =
        |l: [f32; 3]| local_to_world(dome_origin, dome_spec.yaw, Vector3::new(l[0], l[1], l[2]));

    let metro_spec = LandmarkId::MetroSkybridgePlaza.spec();
    let metro_origin =
        Vector3::new(metro_spec.x, map.height(metro_spec.x, metro_spec.z), metro_spec.z);
    let metro_world =
        |l: [f32; 3]| local_to_world(metro_origin, metro_spec.yaw, Vector3::new(l[0], l[1], l[2]));

    let lh_spec = LandmarkId::CoastalLighthouse.spec();
    let lighthouse_origin = Vector3::new(lh_spec.x, map.height(lh_spec.x, lh_spec.z), lh_spec.z);

    let mut station_switch_positions = [Vector3::ZERO; 4];
    let mut idx = 0_usize;
    for st in &map.stations {
        if st.loop_id == RailLoopId::MegalopolisLoop && idx < 4 {
            station_switch_positions[idx] =
                Vector3::new(st.plat_x, map.height(st.plat_x, st.plat_z), st.plat_z);
            idx += 1;
        }
    }

    Ep4MegalopolisPoints {
        dome_origin,
        dome_yaw: dome_spec.yaw,
        trophy_pos: dome_world(DOME_TROPHY_LOCAL_M),
        atrium_lock_pos: dome_world(DOME_ATRIUM_LOCK_LOCAL_M),
        metro_origin,
        metro_yaw: metro_spec.yaw,
        turnstile_pos: metro_world(METRO_TURNSTILE_LOCAL_M),
        lighthouse_origin,
        lighthouse_yaw: lh_spec.yaw,
        station_switch_positions,
    }
}

struct Ep4LandmarkSpec {
    lm: LandmarkId,
    order_pos: [f32; 3],
    madness_pos: [f32; 3],
    order_uv: [f32; 4],
}

const EP4_SECONDARY_SPECS: [Ep4LandmarkSpec; 3] = [
    Ep4LandmarkSpec { lm: LandmarkId::CoastalLighthouse, order_pos: [12.8, 0.0, 12.2], madness_pos: [19.4, 0.0, 12.2], order_uv: ATLAS_UV_PAUSED },
    Ep4LandmarkSpec { lm: LandmarkId::HistoricFort, order_pos: [-5.5, 0.60, 4.5], madness_pos: [5.5, 0.60, 5.5], order_uv: ATLAS_UV_SILENCE },
    Ep4LandmarkSpec { lm: LandmarkId::CarnivalPier, order_pos: [-4.5, 0.70, 11.2], madness_pos: [4.5, 0.70, 11.2], order_uv: ATLAS_UV_PAUSED },
];

/// Exact world-space anchor coordinates for Episode 3's `CityArtMuseum` set-piece.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ep3MuseumPoints {
    pub origin: Vector3,
    pub yaw: f32,
    pub vent_entry_pos: Vector3,
    pub vault_grate_pos: Vector3,
    pub vault_pos: Vector3,
    pub photo_pos: Vector3,
    pub curator_pos: Vector3,
    pub lobby_bots_center: Vector3,
    pub pedestal_positions: [Vector3; 3],
}

/// Pure-math computation of Ep 3 `CityArtMuseum` world coordinates honoring `yaw`.
pub fn compute_ep3_museum_points(map: &IslandMap) -> Ep3MuseumPoints {
    let spec = LandmarkId::CityArtMuseum.spec();
    let origin = Vector3::new(spec.x, map.height(spec.x, spec.z), spec.z);
    let to_world = |l: [f32; 3]| local_to_world(origin, spec.yaw, Vector3::new(l[0], l[1], l[2]));
    Ep3MuseumPoints {
        origin,
        yaw: spec.yaw,
        vent_entry_pos: to_world(MUSEUM_EAST_VENT_LOCAL_M),
        vault_grate_pos: to_world(MUSEUM_VAULT_GRATE_LOCAL_M),
        vault_pos: to_world(MUSEUM_VAULT_LOCAL_M),
        photo_pos: to_world(MUSEUM_PHOTO_LOCAL_M),
        curator_pos: to_world(MUSEUM_CURATOR_LOCAL_M),
        lobby_bots_center: to_world(MUSEUM_LOBBY_BOTS_LOCAL_M),
        pedestal_positions: [
            to_world(MUSEUM_PEDESTAL_SOCKETS_LOCAL_M[0]),
            to_world(MUSEUM_PEDESTAL_SOCKETS_LOCAL_M[1]),
            to_world(MUSEUM_PEDESTAL_SOCKETS_LOCAL_M[2]),
        ],
    }
}

struct Ep3LandmarkSpec {
    lm: LandmarkId,
    order_pos: [f32; 3],
    madness_pos: [f32; 3],
}

const EP3_SECONDARY_SPECS: [Ep3LandmarkSpec; 8] = [
    Ep3LandmarkSpec { lm: LandmarkId::FoodTruckPlaza, order_pos: [-3.5, 0.2, 10.5], madness_pos: [3.5, 0.2, 10.5] },
    Ep3LandmarkSpec { lm: LandmarkId::Planetarium, order_pos: [-3.6, 0.0, 12.2], madness_pos: [3.6, 0.0, 12.2] },
    Ep3LandmarkSpec { lm: LandmarkId::FountainSquare, order_pos: [-11.5, 0.24, 13.5], madness_pos: [11.5, 0.24, 13.5] },
    Ep3LandmarkSpec { lm: LandmarkId::ClockTowerPlaza, order_pos: [-4.5, 0.24, 10.8], madness_pos: [4.5, 0.24, 10.8] },
    Ep3LandmarkSpec { lm: LandmarkId::SeafoodMarket, order_pos: [-8.5, 0.50, 8.8], madness_pos: [8.5, 0.50, 8.8] },
    Ep3LandmarkSpec { lm: LandmarkId::BoardwalkMarina, order_pos: [3.5, 0.70, 5.2], madness_pos: [-3.5, 0.70, 5.2] },
    Ep3LandmarkSpec { lm: LandmarkId::Aquarium, order_pos: [-4.2, 0.0, 12.0], madness_pos: [4.2, 0.0, 12.0] },
    Ep3LandmarkSpec { lm: LandmarkId::ArcadeBazaar, order_pos: [-3.5, 0.24, 11.2], madness_pos: [3.5, 0.24, 11.2] },
];

/// Exact world-space anchor coordinates for Episode 2's Perfection Contest & Skate-Park set-piece.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ep2PerfectionPoints {
    pub stage_pos: Vector3,
    pub cloche_pos: Vector3,
    pub decibel_pos: Vector3,
    pub barricade_pos: Vector3,
    pub hoa_pos: Vector3,
    pub kid_pos: Vector3,
}

/// Pure-math computation of Ep 2 `CulDeSacsPools` & `SuburbanSkatePark` world coordinates.
pub fn compute_ep2_perfection_points(map: &IslandMap) -> Ep2PerfectionPoints {
    let cul_spec = LandmarkId::CulDeSacsPools.spec();
    let cul_origin = Vector3::new(cul_spec.x, map.height(cul_spec.x, cul_spec.z), cul_spec.z);
    let cul_world = |l: [f32; 3]| local_to_world(cul_origin, cul_spec.yaw, Vector3::new(l[0], l[1], l[2]));

    let sk_spec = LandmarkId::SuburbanSkatePark.spec();
    let sk_origin = Vector3::new(sk_spec.x, map.height(sk_spec.x, sk_spec.z), sk_spec.z);
    let sk_world = |l: [f32; 3]| local_to_world(sk_origin, sk_spec.yaw, Vector3::new(l[0], l[1], l[2]));

    Ep2PerfectionPoints {
        stage_pos: cul_world(CULDESAC_STAGE_LOCAL_M),
        cloche_pos: cul_world(CULDESAC_CLOCHE_LOCAL_M),
        decibel_pos: cul_world(CULDESAC_DECIBEL_LOCAL_M),
        barricade_pos: sk_world(SKATE_PARK_BARRICADE_LOCAL_M),
        hoa_pos: cul_world(CULDESAC_HOA_LOCAL_M),
        kid_pos: sk_world(SKATE_PARK_KID_LOCAL_M),
    }
}

struct Ep2LandmarkSpec {
    lm: LandmarkId,
    order_pos: [f32; 3],
    madness_pos: [f32; 3],
}

const EP2_SECONDARY_SPECS: [Ep2LandmarkSpec; 5] = [
    Ep2LandmarkSpec { lm: LandmarkId::WaterTower, order_pos: [0.0, 0.0, 10.5], madness_pos: [-5.5, 0.0, 11.0] },
    Ep2LandmarkSpec { lm: LandmarkId::StripMall, order_pos: [0.0, 0.12, 13.5], madness_pos: [-6.5, 0.12, 13.0] },
    Ep2LandmarkSpec { lm: LandmarkId::BotanicalGarden, order_pos: [0.0, 0.0, 14.5], madness_pos: [-5.0, 0.0, 15.0] },
    Ep2LandmarkSpec { lm: LandmarkId::HeritageAmphitheater, order_pos: [-8.5, 0.0, 2.8], madness_pos: [8.5, 0.0, 2.8] },
    Ep2LandmarkSpec { lm: LandmarkId::GolfCourseClubhouse, order_pos: [-7.5, 0.0, 5.5], madness_pos: [-13.0, 0.0, 8.0] },
];

/// Exact world-space anchor coordinates for Episode 1's `FireLookout` set-piece.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ep1LookoutPoints {
    pub foghorn_pos: Vector3,
    pub ranger_pos: Vector3,
    pub dog_start_pos: Vector3,
    pub ladle_pos: Vector3,
    pub gate_pos: Vector3,
}

/// Pure-math computation of `FireLookout` world coordinates using `IslandMap::height` and `local_to_world`.
pub fn compute_ep1_lookout_points(map: &IslandMap) -> Ep1LookoutPoints {
    let spec = LandmarkId::FireLookout.spec();
    let origin = Vector3::new(spec.x, map.height(spec.x, spec.z), spec.z);
    let yaw = spec.yaw;
    let to_world = |l: [f32; 3]| local_to_world(origin, yaw, Vector3::new(l[0], l[1], l[2]));
    Ep1LookoutPoints {
        foghorn_pos: to_world(FIRE_LOOKOUT_FOGHORN_SOCKET_LOCAL_M),
        ranger_pos: to_world(FIRE_LOOKOUT_RANGER_LOCAL_M),
        dog_start_pos: to_world(FIRE_LOOKOUT_DOG_START_LOCAL_M),
        ladle_pos: to_world(FIRE_LOOKOUT_LADLE_LOCAL_M),
        gate_pos: to_world(FIRE_LOOKOUT_DOG_GATE_LOCAL_M),
    }
}

struct Ep1LandmarkSpec {
    lm: LandmarkId,
    order_pos: [f32; 3],
    madness_pos: [f32; 3],
    has_rope_swing: bool,
    has_rainbow_mural: bool,
}

const EP1_SECONDARY_SPECS: [Ep1LandmarkSpec; 11] = [
    Ep1LandmarkSpec { lm: LandmarkId::PineRidgeCampground, order_pos: [0.0, 0.0, 12.0], madness_pos: [-5.5, 0.0, 11.0], has_rope_swing: true, has_rainbow_mural: true },
    Ep1LandmarkSpec { lm: LandmarkId::WildernessLodge, order_pos: [2.5, 0.0, 13.5], madness_pos: [-6.0, 0.0, 12.5], has_rope_swing: true, has_rainbow_mural: false },
    Ep1LandmarkSpec { lm: LandmarkId::HistoricCaveMine, order_pos: [-3.5, 0.0, 13.0], madness_pos: [4.2, 0.0, 14.5], has_rope_swing: false, has_rainbow_mural: false },
    Ep1LandmarkSpec { lm: LandmarkId::ScenicFallsViewpoint, order_pos: [-3.0, 0.8, 3.8], madness_pos: [3.6, 0.8, 3.6], has_rope_swing: false, has_rainbow_mural: false },
    Ep1LandmarkSpec { lm: LandmarkId::TimberMill, order_pos: [3.5, 0.0, 13.5], madness_pos: [-4.5, 0.0, 12.0], has_rope_swing: true, has_rainbow_mural: false },
    Ep1LandmarkSpec { lm: LandmarkId::RedBarnWindmill, order_pos: [0.0, 0.0, 15.5], madness_pos: [-5.5, 0.0, 16.5], has_rope_swing: false, has_rainbow_mural: false },
    Ep1LandmarkSpec { lm: LandmarkId::AppleOrchardMarket, order_pos: [4.0, 0.0, 12.0], madness_pos: [-4.0, 0.0, 8.5], has_rope_swing: true, has_rainbow_mural: false },
    Ep1LandmarkSpec { lm: LandmarkId::EquestrianRanch, order_pos: [-3.0, 0.0, 22.0], madness_pos: [5.0, 0.0, 22.0], has_rope_swing: false, has_rainbow_mural: false },
    Ep1LandmarkSpec { lm: LandmarkId::RiverKayakPicnic, order_pos: [-4.5, 0.0, 12.0], madness_pos: [3.0, 0.0, 12.5], has_rope_swing: true, has_rainbow_mural: false },
    Ep1LandmarkSpec { lm: LandmarkId::CoveredBridge, order_pos: [-2.8, 2.15, 16.0], madness_pos: [2.8, 2.15, 16.0], has_rope_swing: false, has_rainbow_mural: false },
    Ep1LandmarkSpec { lm: LandmarkId::CountryFairground, order_pos: [0.0, 0.0, 19.5], madness_pos: [-6.0, 0.0, 15.5], has_rope_swing: false, has_rainbow_mural: true },
];

/// Canonical mapping from each of the 33 hero landmarks to its episodic biome pair.
/// Matches `docs/story-milestone-plan.md` §2 (`12 Ep1 + 7 Ep2 + 9 Ep3 + 5 Ep4 = 33`).
pub const fn episode_for_landmark(lm: LandmarkId) -> EpisodeId {
    match lm {
        // Ep 1 (12): 6 Frontier + 6 Rural
        LandmarkId::FireLookout
        | LandmarkId::PineRidgeCampground
        | LandmarkId::WildernessLodge
        | LandmarkId::HistoricCaveMine
        | LandmarkId::ScenicFallsViewpoint
        | LandmarkId::TimberMill
        | LandmarkId::RedBarnWindmill
        | LandmarkId::AppleOrchardMarket
        | LandmarkId::EquestrianRanch
        | LandmarkId::RiverKayakPicnic
        | LandmarkId::CoveredBridge
        | LandmarkId::CountryFairground => EpisodeId::Ep1,

        // Ep 2 (7): 3 Rurban + 4 Suburban
        LandmarkId::BotanicalGarden
        | LandmarkId::HeritageAmphitheater
        | LandmarkId::GolfCourseClubhouse
        | LandmarkId::WaterTower
        | LandmarkId::CulDeSacsPools
        | LandmarkId::StripMall
        | LandmarkId::SuburbanSkatePark => EpisodeId::Ep2,

        // Ep 3 (9): 1 PeriUrban + 8 Urban
        LandmarkId::FoodTruckPlaza
        | LandmarkId::Planetarium
        | LandmarkId::CityArtMuseum
        | LandmarkId::FountainSquare
        | LandmarkId::ClockTowerPlaza
        | LandmarkId::SeafoodMarket
        | LandmarkId::BoardwalkMarina
        | LandmarkId::Aquarium
        | LandmarkId::ArcadeBazaar => EpisodeId::Ep3,

        // Ep 4 (5): 5 Megalopolis
        LandmarkId::CoastalLighthouse
        | LandmarkId::ObservationDome
        | LandmarkId::HistoricFort
        | LandmarkId::CarnivalPier
        | LandmarkId::MetroSkybridgePlaza => EpisodeId::Ep4,
    }
}

/// Pure-Rust decoupled snapshot of Host-authoritative story progression, landmark moods,
/// episodic barriers, hoard den stage, and `ObservationDome` climax set-piece flags.
///
/// Kept free of `crate::net` imports so `game/app.rs` converts cleanly to/from wire messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorldStorySyncSnapshot {
    pub landmark_moods: [u8; LandmarkId::COUNT],
    pub ep1_dog_gate_open: bool,
    pub ep2_skate_barricade_open: bool,
    pub ep2_cloche_popped: bool,
    pub ep3_vault_open: bool,
    pub ep3_photo_taken: bool,
    pub ep4_turnstile_jammed: bool,
    pub ep4_atrium_unlocked: bool,
    pub ep4_trophy_taken: bool,
    pub dome_frosted_shutters_raised: bool,
    pub hoard_den_stage: u8,
    pub climax_vent_dumped: bool,
    pub climax_drawer_open: bool,
    pub climax_console_shattered: bool,
    pub climax_postgame_dressing: bool,
}

impl Default for WorldStorySyncSnapshot {
    fn default() -> Self {
        Self::default_order()
    }
}

impl WorldStorySyncSnapshot {
    /// Baseline `Order`-mood snapshot with all barriers closed and finale unplayed.
    pub const fn default_order() -> Self {
        Self {
            landmark_moods: [0; LandmarkId::COUNT],
            ep1_dog_gate_open: false,
            ep2_skate_barricade_open: false,
            ep2_cloche_popped: false,
            ep3_vault_open: false,
            ep3_photo_taken: false,
            ep4_turnstile_jammed: false,
            ep4_atrium_unlocked: false,
            ep4_trophy_taken: false,
            dome_frosted_shutters_raised: false,
            hoard_den_stage: 0,
            climax_vent_dumped: false,
            climax_drawer_open: false,
            climax_console_shattered: false,
            climax_postgame_dressing: false,
        }
    }
}

/// Compact `u8` encoding for [`BiomeMood`] inside [`WorldStorySyncSnapshot`].
#[inline]
pub const fn biome_mood_to_u8(mood: BiomeMood) -> u8 {
    match mood {
        BiomeMood::Order => 0,
        BiomeMood::Madness => 1,
        BiomeMood::Celebration => 2,
    }
}

/// Decode a compact `u8` back to [`BiomeMood`] (unknown values default to `Order`).
#[inline]
pub const fn biome_mood_from_u8(raw: u8) -> BiomeMood {
    match raw {
        1 => BiomeMood::Madness,
        2 => BiomeMood::Celebration,
        _ => BiomeMood::Order,
    }
}

/// Snapshot telemetry for headless verification and debug overlays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StoryOverlayStats {
    pub mounted: bool,
    pub landmark_groups: usize,
    pub order_active_count: usize,
    pub madness_active_count: usize,
}

/// Pure-Rust tracker of per-landmark overlay visibility state with idempotent updates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverlayMoodState {
    landmark_moods: [BiomeMood; LandmarkId::COUNT],
    order_active_count: usize,
    madness_active_count: usize,
}

impl Default for OverlayMoodState {
    fn default() -> Self {
        Self::new(&[BiomeMood::Order; EPISODE_COUNT])
    }
}

impl OverlayMoodState {
    /// Initialize all 33 landmark groups from the 4 episode biome moods.
    pub fn new(initial_moods: &[BiomeMood; EPISODE_COUNT]) -> Self {
        let mut landmark_moods = [BiomeMood::Order; LandmarkId::COUNT];
        let mut order_active_count = 0_usize;
        let mut madness_active_count = 0_usize;
        for lm in LandmarkId::ALL {
            let mood = initial_moods[episode_for_landmark(lm).index()];
            landmark_moods[lm as usize] = mood;
            if is_order_visible(mood) {
                order_active_count += 1;
            } else {
                madness_active_count += 1;
            }
        }
        Self {
            landmark_moods,
            order_active_count,
            madness_active_count,
        }
    }

    /// Current applied mood for `lm`.
    pub const fn mood_for(&self, lm: LandmarkId) -> BiomeMood {
        self.landmark_moods[lm as usize]
    }

    /// Update a single landmark mood; returns `Some((order_visible, madness_visible))` iff changed.
    pub fn set_landmark_mood(&mut self, lm: LandmarkId, mood: BiomeMood) -> Option<(bool, bool)> {
        let slot = &mut self.landmark_moods[lm as usize];
        let prev = *slot;
        if prev == mood {
            return None;
        }
        *slot = mood;
        let prev_order = is_order_visible(prev);
        let next_order = is_order_visible(mood);
        if prev_order != next_order {
            if next_order {
                self.madness_active_count = self.madness_active_count.saturating_sub(1);
                self.order_active_count += 1;
            } else {
                self.order_active_count = self.order_active_count.saturating_sub(1);
                self.madness_active_count += 1;
            }
        }
        Some((next_order, !next_order))
    }

    /// Build a telemetry snapshot for `StoryWorldOverlay::stats`.
    pub const fn stats(&self, mounted: bool, landmark_groups: usize) -> StoryOverlayStats {
        StoryOverlayStats {
            mounted,
            landmark_groups,
            order_active_count: self.order_active_count,
            madness_active_count: self.madness_active_count,
        }
    }
}

#[inline]
const fn is_order_visible(mood: BiomeMood) -> bool {
    matches!(mood, BiomeMood::Order)
}

struct LandmarkOverlayGroup {
    order_group: Gd<Node3D>,
    madness_group: Gd<Node3D>,
    saved_layers: HashMap<u64, (u32, u32)>,
}

fn toggle_group_recursive(
    node: &mut Gd<Node>,
    active: bool,
    saved_layers: &mut HashMap<u64, (u32, u32)>,
) {
    if let Ok(mut rb) = node.clone().try_cast::<RigidBody3D>() {
        let id = rb.instance_id().to_i64() as u64;
        if active {
            if let Some(&(layer, mask)) = saved_layers.get(&id) {
                rb.set_collision_layer(layer);
                rb.set_collision_mask(mask);
            }
            rb.set_freeze_enabled(false);
            rb.set_sleeping(true);
        } else {
            let cur_layer = rb.get_collision_layer();
            let cur_mask = rb.get_collision_mask();
            if cur_layer != 0 || cur_mask != 0 {
                saved_layers.entry(id).or_insert((cur_layer, cur_mask));
            }
            rb.set_linear_velocity(Vector3::ZERO);
            rb.set_angular_velocity(Vector3::ZERO);
            rb.set_freeze_enabled(true);
            rb.set_collision_layer(0);
            rb.set_collision_mask(0);
        }
    } else if let Ok(mut sb) = node.clone().try_cast::<StaticBody3D>() {
        let id = sb.instance_id().to_i64() as u64;
        if active {
            if let Some(&(layer, mask)) = saved_layers.get(&id) {
                sb.set_collision_layer(layer);
                sb.set_collision_mask(mask);
            }
        } else {
            let cur_layer = sb.get_collision_layer();
            let cur_mask = sb.get_collision_mask();
            if cur_layer != 0 || cur_mask != 0 {
                saved_layers.entry(id).or_insert((cur_layer, cur_mask));
            }
            sb.set_collision_layer(0);
            sb.set_collision_mask(0);
        }
    }

    let child_count = node.get_child_count();
    for i in 0..child_count {
        if let Some(mut child) = node.get_child(i) {
            toggle_group_recursive(&mut child, active, saved_layers);
        }
    }
}

fn apply_group_state(
    group: &mut Gd<Node3D>,
    active: bool,
    saved_layers: &mut HashMap<u64, (u32, u32)>,
) {
    if !group.is_instance_valid() {
        return;
    }
    group.set_visible(active);
    let mut base = group.clone().upcast::<Node>();
    toggle_group_recursive(&mut base, active, saved_layers);
}

/// Canonical runtime owner of `IslandWorld/StoryWorldOverlay/LM_<Id>/{OrderGroup, MadnessGroup}`.
pub struct StoryWorldOverlay {
    root_node: Option<Gd<Node3D>>,
    groups: Vec<Option<LandmarkOverlayGroup>>,
    mood_state: OverlayMoodState,
    mounted: bool,
    landmark_groups: usize,
    ep1_dog_gate: Option<Gd<StaticBody3D>>,
    ep1_dog_gate_saved_layers: Option<(u32, u32)>,
    ep1_dog_gate_open: bool,
    ep1_order_prop_count: usize,
    ep1_madness_prop_count: usize,
    ep2_skate_barricade: Option<Gd<StaticBody3D>>,
    ep2_skate_barricade_saved_layers: Option<(u32, u32)>,
    ep2_skate_barricade_open: bool,
    ep2_cloche_group: Option<Gd<Node3D>>,
    ep2_cloche_popped: bool,
    ep2_order_prop_count: usize,
    ep2_madness_prop_count: usize,
    ep3_vault_grate: Option<Gd<StaticBody3D>>,
    ep3_vault_grate_saved_layers: Option<(u32, u32)>,
    ep3_vault_open: bool,
    ep3_photo_display: Option<Gd<Node3D>>,
    ep3_photo_taken: bool,
    ep3_order_prop_count: usize,
    ep3_madness_prop_count: usize,
    ep4_stations_order: Option<Gd<Node3D>>,
    ep4_stations_madness: Option<Gd<Node3D>>,
    ep4_turnstile_barrier: Option<Gd<StaticBody3D>>,
    ep4_turnstile_saved_layers: Option<(u32, u32)>,
    ep4_turnstile_jammed: bool,
    ep4_trophy_lock: Option<Gd<StaticBody3D>>,
    ep4_trophy_lock_saved_layers: Option<(u32, u32)>,
    ep4_atrium_unlocked: bool,
    ep4_trophy_display: Option<Gd<Node3D>>,
    ep4_trophy_taken: bool,
    dome_frosted_shutters: Option<Gd<Node3D>>,
    dome_frosted_shutters_raised: bool,
    ep4_order_prop_count: usize,
    ep4_madness_prop_count: usize,
    ep4_station_count: usize,
    pa_loudspeakers_root: Option<Gd<Node3D>>,
    pa_loudspeaker_count: usize,
}

impl StoryWorldOverlay {
    /// Mount `IslandWorld/StoryWorldOverlay` as a sibling of `Landmarks` outside `ChaosProps`.
    pub fn mount(root: &mut Node3D, initial_moods: &[BiomeMood; EPISODE_COUNT]) -> Self {
        let Some(mut island_world) = root
            .get_node_or_null("IslandWorld")
            .and_then(|n| n.try_cast::<Node3D>().ok())
        else {
            godot_error!("StoryWorldOverlay: missing 'IslandWorld' child under root node");
            return Self {
                root_node: None,
                groups: Vec::new(),
                mood_state: OverlayMoodState::new(initial_moods),
                mounted: false,
                landmark_groups: 0,
                ep1_dog_gate: None,
                ep1_dog_gate_saved_layers: None,
                ep1_dog_gate_open: false,
                ep1_order_prop_count: 0,
                ep1_madness_prop_count: 0,
                ep2_skate_barricade: None,
                ep2_skate_barricade_saved_layers: None,
                ep2_skate_barricade_open: false,
                ep2_cloche_group: None,
                ep2_cloche_popped: false,
                ep2_order_prop_count: 0,
                ep2_madness_prop_count: 0,
                ep3_vault_grate: None,
                ep3_vault_grate_saved_layers: None,
                ep3_vault_open: false,
                ep3_photo_display: None,
                ep3_photo_taken: false,
                ep3_order_prop_count: 0,
                ep3_madness_prop_count: 0,
                ep4_stations_order: None,
                ep4_stations_madness: None,
                ep4_turnstile_barrier: None,
                ep4_turnstile_saved_layers: None,
                ep4_turnstile_jammed: false,
                ep4_trophy_lock: None,
                ep4_trophy_lock_saved_layers: None,
                ep4_atrium_unlocked: false,
                ep4_trophy_display: None,
                ep4_trophy_taken: false,
                dome_frosted_shutters: None,
                dome_frosted_shutters_raised: false,
                ep4_order_prop_count: 0,
                ep4_madness_prop_count: 0,
                ep4_station_count: 0,
                pa_loudspeakers_root: None,
                pa_loudspeaker_count: 0,
            };
        };

        if let Some(mut existing) = island_world.get_node_or_null(STORY_OVERLAY_ROOT_NAME) {
            island_world.remove_child(&existing);
            existing.queue_free();
        }

        let landmarks_root = island_world
            .get_node_or_null("Landmarks")
            .and_then(|n| n.try_cast::<Node3D>().ok());

        let mut overlay_root = Node3D::new_alloc();
        overlay_root.set_name(STORY_OVERLAY_ROOT_NAME);
        let mood_state = OverlayMoodState::new(initial_moods);
        let mut groups = Vec::with_capacity(LandmarkId::COUNT);

        for lm in LandmarkId::ALL {
            let lm_name = format!("LM_{lm:?}");
            let mut lm_container = Node3D::new_alloc();
            lm_container.set_name(&lm_name);
            if let Some(lm_node) = landmarks_root
                .as_ref()
                .and_then(|lr| lr.get_node_or_null(lm_name.as_str()))
                .and_then(|n| n.try_cast::<Node3D>().ok())
            {
                lm_container.set_position(lm_node.get_position());
                lm_container.set_rotation(lm_node.get_rotation());
            } else {
                let spec = lm.spec();
                lm_container.set_position(Vector3::new(spec.x, 0.0, spec.z));
                lm_container.set_rotation(Vector3::new(0.0, spec.yaw, 0.0));
            }

            let mut order_group = Node3D::new_alloc();
            order_group.set_name(ORDER_GROUP_NAME);
            let mut madness_group = Node3D::new_alloc();
            madness_group.set_name(MADNESS_GROUP_NAME);
            let mut saved_layers = HashMap::new();
            let order_active = is_order_visible(mood_state.mood_for(lm));
            apply_group_state(&mut order_group, order_active, &mut saved_layers);
            apply_group_state(&mut madness_group, !order_active, &mut saved_layers);
            lm_container.add_child(&order_group);
            lm_container.add_child(&madness_group);
            overlay_root.add_child(&lm_container);

            groups.push(Some(LandmarkOverlayGroup {
                order_group,
                madness_group,
                saved_layers,
            }));
        }

        island_world.add_child(&overlay_root);
        let landmark_groups = groups.len();
        Self {
            root_node: Some(overlay_root),
            groups,
            mood_state,
            mounted: true,
            landmark_groups,
            ep1_dog_gate: None,
            ep1_dog_gate_saved_layers: None,
            ep1_dog_gate_open: false,
            ep1_order_prop_count: 0,
            ep1_madness_prop_count: 0,
            ep2_skate_barricade: None,
            ep2_skate_barricade_saved_layers: None,
            ep2_skate_barricade_open: false,
            ep2_cloche_group: None,
            ep2_cloche_popped: false,
            ep2_order_prop_count: 0,
            ep2_madness_prop_count: 0,
            ep3_vault_grate: None,
            ep3_vault_grate_saved_layers: None,
            ep3_vault_open: false,
            ep3_photo_display: None,
            ep3_photo_taken: false,
            ep3_order_prop_count: 0,
            ep3_madness_prop_count: 0,
            ep4_stations_order: None,
            ep4_stations_madness: None,
            ep4_turnstile_barrier: None,
            ep4_turnstile_saved_layers: None,
            ep4_turnstile_jammed: false,
            ep4_trophy_lock: None,
            ep4_trophy_lock_saved_layers: None,
            ep4_atrium_unlocked: false,
            ep4_trophy_display: None,
            ep4_trophy_taken: false,
            dome_frosted_shutters: None,
            dome_frosted_shutters_raised: false,
            ep4_order_prop_count: 0,
            ep4_madness_prop_count: 0,
            ep4_station_count: 0,
            pa_loudspeakers_root: None,
            pa_loudspeaker_count: 0,
        }
    }

    /// Idempotently mount shadowless PA loudspeaker poles for all non-global [`PA_SPEAKERS`]
    /// entries under `StoryWorldOverlay/PaLoudspeakers`, grounded at `(x, map.height(x, z), z)`.
    pub fn populate_pa_loudspeakers(
        &mut self,
        map: &IslandMap,
        mats: &MaterialPalette,
        mc: &MeshCache,
    ) {
        if !self.mounted {
            return;
        }
        let Some(overlay_root) = self.root_node.as_mut() else {
            return;
        };
        if !overlay_root.is_instance_valid() {
            return;
        }
        self.pa_loudspeakers_root = None;
        self.pa_loudspeaker_count = 0;

        let mut container = reset_container(overlay_root, PA_LOUDSPEAKERS_CONTAINER_NAME);
        for speaker in PA_SPEAKERS {
            if speaker.is_global_only {
                continue;
            }
            let ground_y = map.height(speaker.pos_m[0], speaker.pos_m[2]);
            let mut pole = build_pa_loudspeaker_node(speaker.id, mats, mc);
            pole.set_position(Vector3::new(speaker.pos_m[0], ground_y, speaker.pos_m[2]));
            let mut pole_base = pole.clone().upcast::<Node>();
            disable_shadows_recursive(&mut pole_base);
            container.add_child(&pole);
            self.pa_loudspeaker_count += 1;
        }
        self.pa_loudspeakers_root = Some(container);
    }

    /// Number of mounted physical PA loudspeaker pole markers under `StoryWorldOverlay/PaLoudspeakers`.
    pub fn pa_loudspeaker_count(&self) -> usize {
        self.pa_loudspeaker_count
    }

    /// Compute exact world-space coordinates for `FireLookout`'s Ep 1 set-piece (pure math).
    pub fn ep1_lookout_points(&self, map: &IslandMap) -> Ep1LookoutPoints {
        compute_ep1_lookout_points(map)
    }

    /// Compute exact world-space coordinates for Ep 2's Perfection Contest & Skate-Park set-piece (pure math).
    pub fn ep2_perfection_points(&self, map: &IslandMap) -> Ep2PerfectionPoints {
        compute_ep2_perfection_points(map)
    }

    /// Compute exact world-space coordinates for Ep 3's `CityArtMuseum` set-piece (pure math).
    pub fn ep3_museum_points(&self, map: &IslandMap) -> Ep3MuseumPoints {
        compute_ep3_museum_points(map)
    }

    /// Compute exact world-space coordinates for Ep 4's Megalopolis landmarks & 4 rail stations (pure math).
    pub fn ep4_megalopolis_points(&self, map: &IslandMap) -> Ep4MegalopolisPoints {
        compute_ep4_megalopolis_points(map)
    }

    /// Idempotently populate `OrderGroup` and `MadnessGroup` across all 12 Episode 1 landmarks
    /// and immediately re-apply each landmark's current `BiomeMood` visibility/collision.
    pub fn populate_ep1_overlays(
        &mut self,
        map: &IslandMap,
        mats: &MaterialPalette,
        mc: &MeshCache,
        clue_mark: ClueMarkVariant,
    ) {
        if !self.mounted {
            return;
        }
        self.ep1_dog_gate = None;
        self.ep1_dog_gate_saved_layers = None;
        self.ep1_order_prop_count = 0;
        self.ep1_madness_prop_count = 0;

        self.sync_container_heights(&EP1_LANDMARKS, map);
        self.populate_fire_lookout_ep1(mats, mc, clue_mark);
        for spec in &EP1_SECONDARY_SPECS {
            self.populate_secondary_ep1(spec, mats, mc);
        }

        self.apply_landmarks_mood_state(&EP1_LANDMARKS);
        self.apply_ep1_dog_gate_state();
    }

    /// Idempotently populate `OrderGroup` and `MadnessGroup` across all 7 Episode 2 landmarks
    /// and immediately re-apply each landmark's current `BiomeMood` visibility/collision.
    pub fn populate_ep2_overlays(
        &mut self,
        map: &IslandMap,
        mats: &MaterialPalette,
        mc: &MeshCache,
        clue_mark: ClueMarkVariant,
    ) {
        if !self.mounted {
            return;
        }
        self.ep2_skate_barricade = None;
        self.ep2_skate_barricade_saved_layers = None;
        self.ep2_cloche_group = None;
        self.ep2_order_prop_count = 0;
        self.ep2_madness_prop_count = 0;

        self.sync_container_heights(&EP2_LANDMARKS, map);
        self.populate_culdesac_ep2(mats, mc, clue_mark);
        self.populate_skate_park_ep2(mats, mc);
        for spec in &EP2_SECONDARY_SPECS {
            self.populate_secondary_ep2(spec, mats, mc);
        }

        self.apply_landmarks_mood_state(&EP2_LANDMARKS);
        self.apply_ep2_skate_barricade_state();
        self.apply_ep2_cloche_state();
    }

    /// Idempotently populate `OrderGroup` and `MadnessGroup` across all 9 Episode 3 landmarks
    /// and immediately re-apply each landmark's current `BiomeMood` visibility/collision.
    pub fn populate_ep3_overlays(
        &mut self,
        map: &IslandMap,
        mats: &MaterialPalette,
        mc: &MeshCache,
        clue_mark: ClueMarkVariant,
    ) {
        if !self.mounted {
            return;
        }
        self.ep3_vault_grate = None;
        self.ep3_vault_grate_saved_layers = None;
        self.ep3_photo_display = None;
        self.ep3_order_prop_count = 0;
        self.ep3_madness_prop_count = 0;

        self.sync_container_heights(&EP3_LANDMARKS, map);
        self.populate_city_art_museum_ep3(mats, mc, clue_mark);
        for spec in &EP3_SECONDARY_SPECS {
            self.populate_secondary_ep3(spec, mats, mc);
        }

        self.apply_landmarks_mood_state(&EP3_LANDMARKS);
        self.apply_ep3_vault_grate_state();
        self.apply_ep3_photo_display_state();
    }

    /// Idempotently populate `OrderGroup` and `MadnessGroup` across all 5 Episode 4 landmarks,
    /// the 4 `MegalopolisLoop` rail stations (under world-space `Ep4StationsOrder` /
    /// `Ep4StationsMadness` containers on `StoryWorldOverlay`), and the independent
    /// `LM_ObservationDome/FrostedShutters` sibling node.
    pub fn populate_ep4_overlays(
        &mut self,
        map: &IslandMap,
        mats: &MaterialPalette,
        mc: &MeshCache,
        clue_mark: ClueMarkVariant,
    ) {
        if !self.mounted {
            return;
        }
        self.ep4_stations_order = None;
        self.ep4_stations_madness = None;
        self.ep4_turnstile_barrier = None;
        self.ep4_turnstile_saved_layers = None;
        self.ep4_trophy_lock = None;
        self.ep4_trophy_lock_saved_layers = None;
        self.ep4_trophy_display = None;
        self.dome_frosted_shutters = None;
        self.ep4_order_prop_count = 0;
        self.ep4_madness_prop_count = 0;
        self.ep4_station_count = 0;

        self.sync_container_heights(&EP4_LANDMARKS, map);
        self.populate_megalopolis_stations_ep4(map, mats, mc);
        self.populate_metro_plaza_ep4(mats, mc);
        self.populate_observation_dome_ep4(mats, mc, clue_mark);
        for spec in &EP4_SECONDARY_SPECS {
            self.populate_secondary_ep4(spec, mats, mc);
        }

        self.apply_landmarks_mood_state(&EP4_LANDMARKS);
        self.apply_ep4_stations_mood_state();
        self.apply_ep4_turnstile_state();
        self.apply_ep4_trophy_lock_state();
        self.apply_ep4_trophy_display_state();
        self.apply_dome_frosted_shutters_state();
    }

    fn sync_container_heights(&mut self, landmarks: &[LandmarkId], map: &IslandMap) {
        let Some(root) = self.root_node.as_ref() else {
            return;
        };
        for &lm in landmarks {
            let lm_name = format!("LM_{lm:?}");
            let Some(mut lm_node) = root
                .get_node_or_null(lm_name.as_str())
                .and_then(|n| n.try_cast::<Node3D>().ok())
            else {
                continue;
            };
            let pos = lm_node.get_position();
            if pos.y.abs() < 1e-4 {
                let spec = lm.spec();
                lm_node.set_position(Vector3::new(
                    spec.x,
                    crate::world::baker::landmark_placement_y(map, lm),
                    spec.z,
                ));
            }
        }
    }

    fn apply_landmarks_mood_state(&mut self, landmarks: &[LandmarkId]) {
        for &lm in landmarks {
            let order_active = is_order_visible(self.mood_state.mood_for(lm));
            if let Some(Some(group)) = self.groups.get_mut(lm as usize) {
                apply_group_state(&mut group.order_group, order_active, &mut group.saved_layers);
                apply_group_state(
                    &mut group.madness_group,
                    !order_active,
                    &mut group.saved_layers,
                );
            }
        }
    }

    fn populate_fire_lookout_ep1(
        &mut self,
        mats: &MaterialPalette,
        mc: &MeshCache,
        clue_mark: ClueMarkVariant,
    ) {
        let Some(Some(group)) = self.groups.get_mut(LandmarkId::FireLookout as usize) else {
            return;
        };
        let mut order_root = reset_container(&mut group.order_group, EP1_ORDER_CONTAINER_NAME);
        let mut madness_root =
            reset_container(&mut group.madness_group, EP1_MADNESS_CONTAINER_NAME);

        // OrderGroup: 2 PAUSED cones, checklist board, firewood cube, dog gate, ranger clipboard,
        // foghorn jam target, and stash box with Rusty Soup Ladle + clue sticker.
        for (i, px) in [-2.6_f32, 2.6].into_iter().enumerate() {
            add_paused_cone(
                &mut order_root,
                &format!("PausedCone_{:02}", i + 1),
                Vector3::new(px, 0.0, 8.2),
                mats,
                mc,
            );
            self.ep1_order_prop_count += 1;
        }
        add_checklist_board(
            &mut order_root,
            "ChecklistBoard_01",
            Vector3::new(-3.2, 0.0, 10.6),
            0.25,
            mats,
            mc,
        );
        self.ep1_order_prop_count += 1;
        add_firewood_cube(
            &mut order_root,
            "FirewoodCube_01",
            Vector3::new(3.6, 0.0, 9.2),
            mats,
            mc,
        );
        self.ep1_order_prop_count += 1;

        let gate = build_ep1_dog_gate(mats, mc);
        let gate_id = gate.instance_id().to_i64() as u64;
        let saved = (COLLISION_LAYER_WORLD, COLLISION_LAYER_WORLD);
        group.saved_layers.insert(gate_id, saved);
        order_root.add_child(&gate);
        self.ep1_dog_gate = Some(gate);
        self.ep1_dog_gate_saved_layers = Some(saved);
        self.ep1_order_prop_count += 1;

        add_ranger_clipboard(
            &mut order_root,
            "RangerClipboard",
            Vector3::new(
                FIRE_LOOKOUT_RANGER_LOCAL_M[0] + 0.45,
                FIRE_LOOKOUT_RANGER_LOCAL_M[1] + 0.95,
                FIRE_LOOKOUT_RANGER_LOCAL_M[2] + 0.35,
            ),
            mats,
            mc,
        );
        self.ep1_order_prop_count += 1;

        add_foghorn_jam_target(
            &mut order_root,
            "FoghornJamTarget",
            Vector3::new(
                FIRE_LOOKOUT_FOGHORN_SOCKET_LOCAL_M[0],
                FIRE_LOOKOUT_FOGHORN_SOCKET_LOCAL_M[1],
                FIRE_LOOKOUT_FOGHORN_SOCKET_LOCAL_M[2],
            ),
            mats,
            mc,
        );
        self.ep1_order_prop_count += 1;

        add_ladle_stash_box(
            &mut order_root,
            "LadleStashBox",
            Vector3::new(
                FIRE_LOOKOUT_STASH_MOUNT_LOCAL_M[0],
                FIRE_LOOKOUT_STASH_MOUNT_LOCAL_M[1],
                FIRE_LOOKOUT_STASH_MOUNT_LOCAL_M[2],
            ),
            Vector3::new(
                FIRE_LOOKOUT_LADLE_LOCAL_M[0] - FIRE_LOOKOUT_STASH_MOUNT_LOCAL_M[0],
                FIRE_LOOKOUT_LADLE_LOCAL_M[1] - FIRE_LOOKOUT_STASH_MOUNT_LOCAL_M[1],
                FIRE_LOOKOUT_LADLE_LOCAL_M[2] - FIRE_LOOKOUT_STASH_MOUNT_LOCAL_M[2],
            ),
            mats,
            mc,
            clue_mark,
        );
        self.ep1_order_prop_count += 1;

        // MadnessGroup: open mud puddle, pine rope swing, crooked lawn chair, balloons, dog toys.
        add_mud_puddle(&mut madness_root, "MudPuddle_01", Vector3::new(-1.8, 0.0, 9.6), 1.5, mats, mc);
        self.ep1_madness_prop_count += 1;
        add_pine_rope_swing(&mut madness_root, "PineRopeSwing_01", Vector3::new(-9.0, 0.0, 9.0), mats, mc);
        self.ep1_madness_prop_count += 1;
        add_crooked_lawn_chair(&mut madness_root, "LawnChair_01", Vector3::new(3.2, 0.0, 10.2), -0.45, mats, mc);
        self.ep1_madness_prop_count += 1;
        for (i, (bx, bz, mat_key)) in [
            (-2.5_f32, 12.2_f32, MaterialKey::FlamingoPink),
            (2.5, 12.2, MaterialKey::PastelYellow),
        ]
        .into_iter()
        .enumerate()
        {
            add_story_balloon(
                &mut madness_root,
                &format!("Balloon_{:02}", i + 1),
                Vector3::new(bx, 0.0, bz),
                mat_key,
                mats,
                mc,
            );
            self.ep1_madness_prop_count += 1;
        }
        add_dog_toy_scatter(&mut madness_root, "DogToys_01", Vector3::new(0.8, 0.0, 10.4), mats, mc);
        self.ep1_madness_prop_count += 1;
    }

    fn populate_secondary_ep1(
        &mut self,
        spec: &Ep1LandmarkSpec,
        mats: &MaterialPalette,
        mc: &MeshCache,
    ) {
        let Some(Some(group)) = self.groups.get_mut(spec.lm as usize) else {
            return;
        };
        let mut order_root = reset_container(&mut group.order_group, EP1_ORDER_CONTAINER_NAME);
        let mut madness_root =
            reset_container(&mut group.madness_group, EP1_MADNESS_CONTAINER_NAME);

        let op = Vector3::new(spec.order_pos[0], spec.order_pos[1], spec.order_pos[2]);
        let mp = Vector3::new(spec.madness_pos[0], spec.madness_pos[1], spec.madness_pos[2]);

        add_paused_cone(&mut order_root, "PausedCone_01", op, mats, mc);
        add_checklist_board(
            &mut order_root,
            "ChecklistBoard_01",
            op + Vector3::new(1.15, 0.0, 0.15),
            -0.2,
            mats,
            mc,
        );
        add_firewood_cube(
            &mut order_root,
            "FirewoodCube_01",
            op + Vector3::new(-1.35, 0.0, -0.25),
            mats,
            mc,
        );
        self.ep1_order_prop_count += 3;

        add_mud_puddle(&mut madness_root, "MudPuddle_01", mp, 1.35, mats, mc);
        add_crooked_lawn_chair(
            &mut madness_root,
            "LawnChair_01",
            mp + Vector3::new(1.3, 0.0, 0.4),
            0.38,
            mats,
            mc,
        );
        add_story_balloon(
            &mut madness_root,
            "Balloon_01",
            mp + Vector3::new(-1.2, 0.0, 0.3),
            MaterialKey::PastelCoral,
            mats,
            mc,
        );
        add_dog_toy_scatter(
            &mut madness_root,
            "DogToys_01",
            mp + Vector3::new(0.2, 0.0, 1.0),
            mats,
            mc,
        );
        self.ep1_madness_prop_count += 4;

        if spec.has_rope_swing {
            add_pine_rope_swing(
                &mut madness_root,
                "PineRopeSwing_01",
                mp + Vector3::new(-2.4, 0.0, -1.6),
                mats,
                mc,
            );
            self.ep1_madness_prop_count += 1;
        }
        if spec.has_rainbow_mural {
            add_decal_child(
                &mut madness_root,
                "RainbowChalkMural",
                Vector2::new(2.2, 1.1),
                ATLAS_UV_RAINBOW,
                mp + Vector3::new(0.0, 0.04, -1.1),
                Vector3::new(-std::f32::consts::FRAC_PI_2, 0.0, 0.14),
            );
            self.ep1_madness_prop_count += 1;
        }
    }

    /// Open or close the `FireLookout` treeline stray-dog gate (`open=true` hides & disables collision).
    pub fn set_ep1_dog_gate_open(&mut self, open: bool) {
        self.ep1_dog_gate_open = open;
        self.apply_ep1_dog_gate_state();
    }

    /// Whether the `FireLookout` treeline stray-dog gate has been opened.
    pub fn ep1_dog_gate_open(&self) -> bool {
        self.ep1_dog_gate_open
    }

    /// Total count of populated Episode 1 `OrderGroup` overlay props.
    pub fn ep1_order_prop_count(&self) -> usize {
        self.ep1_order_prop_count
    }

    /// Total count of populated Episode 1 `MadnessGroup` overlay props.
    pub fn ep1_madness_prop_count(&self) -> usize {
        self.ep1_madness_prop_count
    }

    fn populate_culdesac_ep2(
        &mut self,
        mats: &MaterialPalette,
        mc: &MeshCache,
        clue_mark: ClueMarkVariant,
    ) {
        let Some(Some(group)) = self.groups.get_mut(LandmarkId::CulDeSacsPools as usize) else {
            return;
        };
        let mut order_root = reset_container(&mut group.order_group, EP2_ORDER_CONTAINER_NAME);
        let mut madness_root =
            reset_container(&mut group.madness_group, EP2_MADNESS_CONTAINER_NAME);

        // OrderGroup: synced sprinklers, mirrored flamingo rows, velvet cloche + teacup + clue sticker,
        // "SPECIMEN #0" placard, decibel meter tower, and "SILENCE" sign.
        for (i, sx) in [-6.8_f32, 6.8].into_iter().enumerate() {
            add_sprinkler_marker(
                &mut order_root,
                &format!("SyncedSprinkler_{:02}", i + 1),
                Vector3::new(sx, 0.14, 1.5),
                false,
                mats,
                mc,
            );
            self.ep2_order_prop_count += 1;
        }
        add_flamingo_row(
            &mut order_root,
            "FlamingoRow_L",
            Vector3::new(-5.6, 0.14, 0.8),
            3,
            0.0,
            false,
            mats,
            mc,
        );
        add_flamingo_row(
            &mut order_root,
            "FlamingoRow_R",
            Vector3::new(5.6, 0.14, 0.8),
            3,
            0.0,
            false,
            mats,
            mc,
        );
        self.ep2_order_prop_count += 2;

        let cloche_pos = Vector3::new(
            CULDESAC_CLOCHE_LOCAL_M[0],
            CULDESAC_CLOCHE_LOCAL_M[1],
            CULDESAC_CLOCHE_LOCAL_M[2],
        );
        let cloche_display = build_specimen_cloche_display(cloche_pos, mats, mc);
        order_root.add_child(&cloche_display);
        self.ep2_cloche_group = Some(cloche_display);
        self.ep2_order_prop_count += 1;

        add_specimen_placard_and_clue(
            &mut order_root,
            "SpecimenZeroPlacard",
            cloche_pos + Vector3::new(0.0, -0.44, 0.56),
            clue_mark,
        );
        self.ep2_order_prop_count += 1;

        let mut meter = build_story_accessory_node(
            "DecibelMeter",
            &build_decibel_meter_buffer(),
            mats,
            true,
        );
        meter.set_position(Vector3::new(
            CULDESAC_DECIBEL_LOCAL_M[0],
            CULDESAC_DECIBEL_LOCAL_M[1],
            CULDESAC_DECIBEL_LOCAL_M[2],
        ));
        order_root.add_child(&meter);
        self.ep2_order_prop_count += 1;

        add_sign_post(
            &mut order_root,
            "SilenceSign_01",
            Vector3::new(-2.2, 0.14, -2.1),
            0.12,
            Vector2::new(1.05, 0.54),
            ATLAS_UV_SILENCE,
            mats,
            mc,
        );
        self.ep2_order_prop_count += 1;

        // MadnessGroup: rainbow sprinkler geysers, wobbly flamingo conga line, crooked lawn chairs,
        // rainbow chalk mural, flipped "999% WOBBLY" scorecard, and mailbox balloons.
        for (i, sx) in [-6.8_f32, 6.8].into_iter().enumerate() {
            add_sprinkler_marker(
                &mut madness_root,
                &format!("RainbowSprinkler_{:02}", i + 1),
                Vector3::new(sx, 0.14, 1.5),
                true,
                mats,
                mc,
            );
            self.ep2_madness_prop_count += 1;
        }
        add_flamingo_row(
            &mut madness_root,
            "FlamingoCongaLine",
            Vector3::new(-1.8, 0.14, 2.2),
            5,
            0.35,
            true,
            mats,
            mc,
        );
        self.ep2_madness_prop_count += 1;
        for (i, (cx, cz, yaw)) in [(-3.2_f32, 3.8_f32, -0.52_f32), (3.6, 3.2, 0.64)]
            .into_iter()
            .enumerate()
        {
            add_crooked_lawn_chair(
                &mut madness_root,
                &format!("LawnChair_{:02}", i + 1),
                Vector3::new(cx, 0.14, cz),
                yaw,
                mats,
                mc,
            );
            self.ep2_madness_prop_count += 1;
        }
        add_decal_child(
            &mut madness_root,
            "RainbowChalkMural_01",
            Vector2::new(2.8, 1.4),
            ATLAS_UV_RAINBOW,
            Vector3::new(0.0, 0.18, 1.2),
            Vector3::new(-std::f32::consts::FRAC_PI_2, 0.0, 0.16),
        );
        self.ep2_madness_prop_count += 1;
        add_sign_post(
            &mut madness_root,
            "WobblyScorecard_01",
            Vector3::new(2.3, 0.50, -3.55),
            -0.26,
            Vector2::new(1.15, 0.58),
            ATLAS_UV_WOBBLY_SCORECARD,
            mats,
            mc,
        );
        self.ep2_madness_prop_count += 1;
        for (i, (bx, bz, mat_key)) in [
            (-9.2_f32, -7.8_f32, MaterialKey::FlamingoPink),
            (9.2, -7.8, MaterialKey::PastelYellow),
            (1.8, -15.6, MaterialKey::PastelCoral),
        ]
        .into_iter()
        .enumerate()
        {
            add_story_balloon(
                &mut madness_root,
                &format!("MailboxBalloon_{:02}", i + 1),
                Vector3::new(bx, 0.0, bz),
                mat_key,
                mats,
                mc,
            );
            self.ep2_madness_prop_count += 1;
        }
    }

    fn populate_skate_park_ep2(&mut self, mats: &MaterialPalette, mc: &MeshCache) {
        let Some(Some(group)) = self.groups.get_mut(LandmarkId::SuburbanSkatePark as usize) else {
            return;
        };
        let mut order_root = reset_container(&mut group.order_group, EP2_ORDER_CONTAINER_NAME);
        let mut madness_root =
            reset_container(&mut group.madness_group, EP2_MADNESS_CONTAINER_NAME);

        let barricade = build_ep2_skate_barricade(mats, mc);
        let bar_id = barricade.instance_id().to_i64() as u64;
        let saved = (COLLISION_LAYER_WORLD, COLLISION_LAYER_WORLD);
        group.saved_layers.insert(bar_id, saved);
        order_root.add_child(&barricade);
        self.ep2_skate_barricade = Some(barricade);
        self.ep2_skate_barricade_saved_layers = Some(saved);
        self.ep2_order_prop_count += 1;

        add_sign_post(
            &mut order_root,
            "SilenceSign_01",
            Vector3::new(-4.4, 0.0, 14.2),
            0.18,
            Vector2::new(1.05, 0.54),
            ATLAS_UV_SILENCE,
            mats,
            mc,
        );
        add_sprinkler_marker(
            &mut order_root,
            "SyncedSprinkler_01",
            Vector3::new(0.0, 0.24, -6.4),
            false,
            mats,
            mc,
        );
        add_flamingo_row(
            &mut order_root,
            "FlamingoPair_L",
            Vector3::new(-5.2, 0.0, 13.6),
            2,
            0.0,
            false,
            mats,
            mc,
        );
        add_flamingo_row(
            &mut order_root,
            "FlamingoPair_R",
            Vector3::new(5.2, 0.0, 13.6),
            2,
            0.0,
            false,
            mats,
            mc,
        );
        self.ep2_order_prop_count += 4;

        add_skate_banner(&mut madness_root, "SkateBanner_L", Vector3::new(-4.2, 0.0, 13.8), MaterialKey::FlamingoPink, mats, mc);
        add_skate_banner(&mut madness_root, "SkateBanner_R", Vector3::new(4.2, 0.0, 13.8), MaterialKey::CrystalCyan, mats, mc);
        add_sprinkler_marker(
            &mut madness_root,
            "RainbowSprinkler_01",
            Vector3::new(0.0, 0.24, -6.4),
            true,
            mats,
            mc,
        );
        add_decal_child(
            &mut madness_root,
            "RainbowChalkMural_01",
            Vector2::new(3.0, 1.5),
            ATLAS_UV_RAINBOW,
            Vector3::new(0.0, 0.04, 15.0),
            Vector3::new(-std::f32::consts::FRAC_PI_2, 0.0, -0.10),
        );
        add_sign_post(
            &mut madness_root,
            "WobblyScorecard_01",
            Vector3::new(4.6, 0.0, 14.8),
            -0.22,
            Vector2::new(1.15, 0.58),
            ATLAS_UV_WOBBLY_SCORECARD,
            mats,
            mc,
        );
        add_story_balloon(&mut madness_root, "Balloon_01", Vector3::new(-5.6, 0.0, 14.6), MaterialKey::PastelCoral, mats, mc);
        add_story_balloon(&mut madness_root, "Balloon_02", Vector3::new(5.6, 0.0, 14.6), MaterialKey::PastelYellow, mats, mc);
        self.ep2_madness_prop_count += 7;
    }

    fn populate_secondary_ep2(
        &mut self,
        spec: &Ep2LandmarkSpec,
        mats: &MaterialPalette,
        mc: &MeshCache,
    ) {
        let Some(Some(group)) = self.groups.get_mut(spec.lm as usize) else {
            return;
        };
        let mut order_root = reset_container(&mut group.order_group, EP2_ORDER_CONTAINER_NAME);
        let mut madness_root =
            reset_container(&mut group.madness_group, EP2_MADNESS_CONTAINER_NAME);

        let op = Vector3::new(spec.order_pos[0], spec.order_pos[1], spec.order_pos[2]);
        let mp = Vector3::new(spec.madness_pos[0], spec.madness_pos[1], spec.madness_pos[2]);

        add_sprinkler_marker(&mut order_root, "SyncedSprinkler_01", op, false, mats, mc);
        add_sign_post(
            &mut order_root,
            "SilenceSign_01",
            op + Vector3::new(0.0, 0.0, 1.15),
            0.0,
            Vector2::new(1.0, 0.52),
            ATLAS_UV_SILENCE,
            mats,
            mc,
        );
        add_flamingo_row(&mut order_root, "FlamingoRow_L", op + Vector3::new(-1.8, 0.0, 0.0), 1, 0.0, false, mats, mc);
        add_flamingo_row(&mut order_root, "FlamingoRow_R", op + Vector3::new(1.8, 0.0, 0.0), 1, 0.0, false, mats, mc);
        self.ep2_order_prop_count += 4;

        add_sprinkler_marker(&mut madness_root, "RainbowSprinkler_01", mp, true, mats, mc);
        add_flamingo_row(&mut madness_root, "FlamingoConga_01", mp + Vector3::new(-1.5, 0.0, 0.5), 2, 0.35, true, mats, mc);
        add_crooked_lawn_chair(&mut madness_root, "LawnChair_01", mp + Vector3::new(1.4, 0.0, 0.3), 0.44, mats, mc);
        add_decal_child(
            &mut madness_root,
            "RainbowChalkMural_01",
            Vector2::new(2.2, 1.1),
            ATLAS_UV_RAINBOW,
            mp + Vector3::new(0.0, 0.04, -1.1),
            Vector3::new(-std::f32::consts::FRAC_PI_2, 0.0, 0.14),
        );
        add_story_balloon(&mut madness_root, "Balloon_01", mp + Vector3::new(-1.2, 0.0, -0.4), MaterialKey::FlamingoPink, mats, mc);
        add_sign_post(
            &mut madness_root,
            "WobblyScorecard_01",
            mp + Vector3::new(1.1, 0.0, -0.9),
            -0.30,
            Vector2::new(1.05, 0.52),
            ATLAS_UV_WOBBLY_SCORECARD,
            mats,
            mc,
        );
        self.ep2_madness_prop_count += 6;
    }

    /// Open or close the `SuburbanSkatePark` symmetry barricade (`open=true` hides & disables collision).
    pub fn set_ep2_skate_barricade_open(&mut self, open: bool) {
        self.ep2_skate_barricade_open = open;
        self.apply_ep2_skate_barricade_state();
    }

    /// Whether the `SuburbanSkatePark` symmetry barricade has been opened.
    pub fn ep2_skate_barricade_open(&self) -> bool {
        self.ep2_skate_barricade_open
    }

    /// Pop or restore the `CulDeSacsPools` velvet cloche + teacup hero display (`popped=true` hides both).
    pub fn set_ep2_cloche_popped(&mut self, popped: bool) {
        self.ep2_cloche_popped = popped;
        self.apply_ep2_cloche_state();
    }

    /// Whether the `CulDeSacsPools` velvet cloche has been popped.
    pub fn ep2_cloche_popped(&self) -> bool {
        self.ep2_cloche_popped
    }

    /// Total count of populated Episode 2 `OrderGroup` overlay props.
    pub fn ep2_order_prop_count(&self) -> usize {
        self.ep2_order_prop_count
    }

    /// Total count of populated Episode 2 `MadnessGroup` overlay props.
    pub fn ep2_madness_prop_count(&self) -> usize {
        self.ep2_madness_prop_count
    }

    fn populate_city_art_museum_ep3(
        &mut self,
        mats: &MaterialPalette,
        mc: &MeshCache,
        clue_mark: ClueMarkVariant,
    ) {
        let Some(Some(group)) = self.groups.get_mut(LandmarkId::CityArtMuseum as usize) else {
            return;
        };
        let mut order_root = reset_container(&mut group.order_group, EP3_ORDER_CONTAINER_NAME);
        let mut madness_root =
            reset_container(&mut group.madness_group, EP3_MADNESS_CONTAINER_NAME);

        // OrderGroup: minimalist white cube covers over pedestals, velvet stanchion ropes,
        // "NO SMUDGES" plaques, breakaway vault grate, and vault Old Photo hero display + clue sticker.
        for (i, sock) in MUSEUM_PEDESTAL_SOCKETS_LOCAL_M.into_iter().enumerate() {
            add_white_cube_cover(
                &mut order_root,
                &format!("CubeCover_{:02}", i + 1),
                Vector3::new(sock[0], sock[1] + 0.34, sock[2]),
                mats,
                mc,
            );
            self.ep3_order_prop_count += 1;
        }
        for (i, (rx, rz)) in [(-2.4_f32, -1.8_f32), (2.4, -1.8), (0.0, 2.2)]
            .into_iter()
            .enumerate()
        {
            add_velvet_rope_marker(
                &mut order_root,
                &format!("VelvetRopeOverlay_{:02}", i + 1),
                Vector3::new(rx, 0.28, rz),
                mats,
                mc,
            );
            self.ep3_order_prop_count += 1;
        }
        for (i, (px, py, pz, yaw)) in [
            (-1.9_f32, 0.28_f32, -10.2_f32, 0.0_f32),
            (1.9, 0.28, -10.2, 0.0),
            (4.8, 0.28, 12.2, -0.22),
        ]
        .into_iter()
        .enumerate()
        {
            add_sign_post(
                &mut order_root,
                &format!("NoSmudgesPlaque_{:02}", i + 1),
                Vector3::new(px, py, pz),
                yaw,
                Vector2::new(1.05, 0.54),
                ATLAS_UV_NO_SMUDGES,
                mats,
                mc,
            );
            self.ep3_order_prop_count += 1;
        }

        let grate = build_ep3_vault_grate(mats, mc);
        let grate_id = grate.instance_id().to_i64() as u64;
        let saved = (COLLISION_LAYER_WORLD, COLLISION_LAYER_WORLD);
        group.saved_layers.insert(grate_id, saved);
        order_root.add_child(&grate);
        self.ep3_vault_grate = Some(grate);
        self.ep3_vault_grate_saved_layers = Some(saved);
        self.ep3_order_prop_count += 1;

        let photo_display = build_vault_photo_display(
            Vector3::new(
                MUSEUM_PHOTO_LOCAL_M[0],
                MUSEUM_PHOTO_LOCAL_M[1],
                MUSEUM_PHOTO_LOCAL_M[2],
            ),
            mats,
            mc,
            clue_mark,
        );
        order_root.add_child(&photo_display);
        self.ep3_photo_display = Some(photo_display);
        self.ep3_order_prop_count += 1;

        // MadnessGroup: taped kid crayon drawings, macaroni-glitter banners, rainbow chalk murals,
        // tipped traffic-cone sculptures, outdoor string lights, confetti strips, and balloons.
        for (i, (dx, dy, dz, yaw)) in [
            (-5.2_f32, 2.2_f32, -10.55_f32, 0.08_f32),
            (5.2, 2.3, -10.55, -0.09),
            (-2.0, 2.2, 11.45, 0.05),
        ]
        .into_iter()
        .enumerate()
        {
            add_decal_child(
                &mut madness_root,
                &format!("KidDrawing_{:02}", i + 1),
                Vector2::new(1.15, 0.72),
                ATLAS_UV_KID_DRAWING,
                Vector3::new(dx, dy, dz),
                Vector3::new(0.0, yaw, 0.06 * if i % 2 == 0 { 1.0 } else { -1.0 }),
            );
            self.ep3_madness_prop_count += 1;
        }
        add_glitter_banner(
            &mut madness_root,
            "MacaroniGlitterBanner",
            Vector3::new(0.0, 3.6, -10.5),
            Vector3::ZERO,
            mats,
            mc,
        );
        self.ep3_madness_prop_count += 1;
        for (i, (mx, mz, yaw)) in [(-3.0_f32, 1.4_f32, 0.14_f32), (3.4, 13.0, -0.18)]
            .into_iter()
            .enumerate()
        {
            add_decal_child(
                &mut madness_root,
                &format!("RainbowChalkMural_{:02}", i + 1),
                Vector2::new(2.8, 1.4),
                ATLAS_UV_RAINBOW,
                Vector3::new(mx, if i == 0 { 0.31 } else { 0.04 }, mz),
                Vector3::new(-std::f32::consts::FRAC_PI_2, 0.0, yaw),
            );
            self.ep3_madness_prop_count += 1;
        }
        for (i, (cx, cz, yaw)) in [(-4.8_f32, 12.6_f32, 0.4_f32), (4.8, 12.6, -0.6)]
            .into_iter()
            .enumerate()
        {
            add_tipped_cone_sculpture(
                &mut madness_root,
                &format!("TippedConeSculpture_{:02}", i + 1),
                Vector3::new(cx, 0.0, cz),
                yaw,
                mats,
                mc,
            );
            self.ep3_madness_prop_count += 1;
        }
        add_string_lights(
            &mut madness_root,
            "OutdoorStringLights",
            Vector3::new(0.0, 3.8, 12.0),
            12.0,
            mats,
            mc,
        );
        add_confetti_strip(
            &mut madness_root,
            "ConfettiStrip_01",
            Vector3::new(0.0, 0.32, 0.0),
            mats,
            mc,
        );
        self.ep3_madness_prop_count += 2;
        for (i, (bx, bz, key)) in [
            (-5.8_f32, 13.2_f32, MaterialKey::FlamingoPink),
            (5.8, 13.2, MaterialKey::PastelYellow),
            (0.0, 0.28 + 0.0, MaterialKey::CrystalCyan),
        ]
        .into_iter()
        .enumerate()
        {
            add_story_balloon(
                &mut madness_root,
                &format!("Balloon_{:02}", i + 1),
                Vector3::new(bx, if i == 2 { 0.28 } else { 0.0 }, bz),
                key,
                mats,
                mc,
            );
            self.ep3_madness_prop_count += 1;
        }
    }

    fn populate_secondary_ep3(
        &mut self,
        spec: &Ep3LandmarkSpec,
        mats: &MaterialPalette,
        mc: &MeshCache,
    ) {
        let Some(Some(group)) = self.groups.get_mut(spec.lm as usize) else {
            return;
        };
        let mut order_root = reset_container(&mut group.order_group, EP3_ORDER_CONTAINER_NAME);
        let mut madness_root =
            reset_container(&mut group.madness_group, EP3_MADNESS_CONTAINER_NAME);

        let op = Vector3::new(spec.order_pos[0], spec.order_pos[1], spec.order_pos[2]);
        let mp = Vector3::new(spec.madness_pos[0], spec.madness_pos[1], spec.madness_pos[2]);

        let uv = if (spec.lm as usize) % 2 == 0 {
            ATLAS_UV_NO_SMUDGES
        } else {
            ATLAS_UV_PAUSED
        };
        add_sign_post(
            &mut order_root,
            "OrderPlacard_01",
            op,
            0.0,
            Vector2::new(1.0, 0.52),
            uv,
            mats,
            mc,
        );
        add_white_cube_cover(
            &mut order_root,
            "MinimalCube_01",
            op + Vector3::new(-1.3, 0.34, 0.2),
            mats,
            mc,
        );
        add_velvet_rope_marker(
            &mut order_root,
            "VelvetRopeOverlay_01",
            op + Vector3::new(1.2, 0.0, 0.0),
            mats,
            mc,
        );
        self.ep3_order_prop_count += 3;

        add_decal_child(
            &mut madness_root,
            "KidDrawing_01",
            Vector2::new(1.05, 0.65),
            ATLAS_UV_KID_DRAWING,
            mp + Vector3::new(0.0, 1.35, 0.0),
            Vector3::new(0.0, 0.0, 0.08),
        );
        add_decal_child(
            &mut madness_root,
            "RainbowChalkMural_01",
            Vector2::new(2.2, 1.1),
            ATLAS_UV_RAINBOW,
            mp + Vector3::new(0.0, 0.04, -0.9),
            Vector3::new(-std::f32::consts::FRAC_PI_2, 0.0, 0.14),
        );
        add_tipped_cone_sculpture(
            &mut madness_root,
            "TippedCone_01",
            mp + Vector3::new(1.2, 0.0, 0.4),
            -0.35,
            mats,
            mc,
        );
        add_story_balloon(
            &mut madness_root,
            "Balloon_01",
            mp + Vector3::new(-1.2, 0.0, 0.2),
            MaterialKey::PastelMint,
            mats,
            mc,
        );
        add_string_lights(
            &mut madness_root,
            "StringLightPennants_01",
            mp + Vector3::new(0.0, 2.4, 0.0),
            3.2,
            mats,
            mc,
        );
        self.ep3_madness_prop_count += 5;
    }

    /// Open or close the `CityArtMuseum` breakaway vault grate (`open=true` hides & disables collision).
    pub fn set_ep3_vault_open(&mut self, open: bool) {
        self.ep3_vault_open = open;
        self.apply_ep3_vault_grate_state();
    }

    /// Whether the `CityArtMuseum` breakaway vault grate is open.
    pub fn ep3_vault_open(&self) -> bool {
        self.ep3_vault_open
    }

    /// Hide or restore the `CityArtMuseum` vault Old Photo display visual & clue sticker.
    pub fn set_ep3_photo_taken(&mut self, taken: bool) {
        self.ep3_photo_taken = taken;
        self.apply_ep3_photo_display_state();
    }

    /// Whether the `CityArtMuseum` vault Old Photo visual has been taken.
    pub fn ep3_photo_taken(&self) -> bool {
        self.ep3_photo_taken
    }

    /// Total count of populated Episode 3 `OrderGroup` overlay props.
    pub fn ep3_order_prop_count(&self) -> usize {
        self.ep3_order_prop_count
    }

    /// Total count of populated Episode 3 `MadnessGroup` overlay props.
    pub fn ep3_madness_prop_count(&self) -> usize {
        self.ep3_madness_prop_count
    }

    fn populate_megalopolis_stations_ep4(
        &mut self,
        map: &IslandMap,
        mats: &MaterialPalette,
        mc: &MeshCache,
    ) {
        let Some(mut root) = self.root_node.clone() else {
            return;
        };
        let mut stations_order = reset_container(&mut root, EP4_STATIONS_ORDER_NAME);
        let mut stations_madness = reset_container(&mut root, EP4_STATIONS_MADNESS_NAME);

        for (i, st) in map
            .stations
            .iter()
            .filter(|st| st.loop_id == RailLoopId::MegalopolisLoop)
            .enumerate()
        {
            let pos = Vector3::new(st.plat_x, map.height(st.plat_x, st.plat_z), st.plat_z);
            let plat_name = format!("MegaStation_{:02}", i + 1);

            let mut order_node = Node3D::new_alloc();
            order_node.set_name(&plat_name);
            order_node.set_position(pos);
            order_node.set_rotation(Vector3::new(0.0, st.plat_yaw_rad, 0.0));
            add_station_switch_lever(&mut order_node, "SwitchLever", Vector3::new(-1.4, 0.0, 0.8), false, mats, mc);
            add_sign_post(
                &mut order_node,
                "DepartureBoardPaused",
                Vector3::new(1.2, 0.0, 0.8),
                0.0,
                Vector2::new(1.35, 0.68),
                ATLAS_UV_PAUSED,
                mats,
                mc,
            );
            stations_order.add_child(&order_node);
            self.ep4_order_prop_count += 2;

            let mut madness_node = Node3D::new_alloc();
            madness_node.set_name(&plat_name);
            madness_node.set_position(pos);
            madness_node.set_rotation(Vector3::new(0.0, st.plat_yaw_rad, 0.0));
            add_station_switch_lever(&mut madness_node, "SwitchLeverFlipped", Vector3::new(-1.4, 0.0, 0.8), true, mats, mc);
            add_sign_post(
                &mut madness_node,
                "DepartureBoardFlipped",
                Vector3::new(1.2, 0.0, 0.8),
                -0.14,
                Vector2::new(1.35, 0.68),
                ATLAS_UV_DEPARTURE_FLIP,
                mats,
                mc,
            );
            add_skate_banner(&mut madness_node, "StationPennant_L", Vector3::new(-2.4, 0.0, 0.4), MaterialKey::FlamingoPink, mats, mc);
            add_skate_banner(&mut madness_node, "StationPennant_R", Vector3::new(2.4, 0.0, 0.4), MaterialKey::PastelYellow, mats, mc);
            stations_madness.add_child(&madness_node);
            self.ep4_madness_prop_count += 4;
            self.ep4_station_count += 1;
        }

        self.ep4_stations_order = Some(stations_order);
        self.ep4_stations_madness = Some(stations_madness);
    }

    fn populate_metro_plaza_ep4(&mut self, mats: &MaterialPalette, mc: &MeshCache) {
        let Some(Some(group)) = self.groups.get_mut(LandmarkId::MetroSkybridgePlaza as usize) else {
            return;
        };
        let mut order_root = reset_container(&mut group.order_group, EP4_ORDER_CONTAINER_NAME);
        let mut madness_root =
            reset_container(&mut group.madness_group, EP4_MADNESS_CONTAINER_NAME);

        // OrderGroup: toggleable turnstile barrier, departure board "PAUSED" face, lane arrows, suitcase stacks.
        let barrier = build_ep4_turnstile_barrier(mats, mc);
        let bar_id = barrier.instance_id().to_i64() as u64;
        let saved = (COLLISION_LAYER_WORLD, COLLISION_LAYER_WORLD);
        group.saved_layers.insert(bar_id, saved);
        order_root.add_child(&barrier);
        self.ep4_turnstile_barrier = Some(barrier);
        self.ep4_turnstile_saved_layers = Some(saved);
        self.ep4_order_prop_count += 1;

        let db = METRO_DEPARTURE_BOARD_LOCAL_M;
        add_decal_child(
            &mut order_root,
            "MetroBoardPausedFace",
            Vector2::new(2.85, 1.25),
            ATLAS_UV_PAUSED,
            Vector3::new(db[0], db[1], db[2] + 0.13),
            Vector3::ZERO,
        );
        self.ep4_order_prop_count += 1;

        for (i, lx) in [-9.1_f32, -7.5, -5.9].into_iter().enumerate() {
            add_lane_arrow(
                &mut order_root,
                &format!("LaneArrow_{:02}", i + 1),
                Vector3::new(lx, 0.30, 4.4),
                mats,
                mc,
            );
            self.ep4_order_prop_count += 1;
        }
        for (i, (sx, sz)) in [(-12.2_f32, 3.6_f32), (-3.8, 4.2)].into_iter().enumerate() {
            add_neat_suitcase_stack(
                &mut order_root,
                &format!("SuitcaseStack_{:02}", i + 1),
                Vector3::new(sx, 0.28, sz),
                mats,
                mc,
            );
            self.ep4_order_prop_count += 1;
        }

        // MadnessGroup: flipped departure board, rainbow chalk murals, crooked lawn chairs, balloons.
        add_decal_child(
            &mut madness_root,
            "MetroBoardFlippedFace",
            Vector2::new(2.85, 1.25),
            ATLAS_UV_DEPARTURE_FLIP,
            Vector3::new(db[0], db[1], db[2] + 0.13),
            Vector3::new(0.0, 0.0, -0.07),
        );
        self.ep4_madness_prop_count += 1;
        for (i, (mx, mz, yaw)) in [(-7.5_f32, 4.8_f32, 0.12_f32), (2.2, 4.0, -0.18)]
            .into_iter()
            .enumerate()
        {
            add_decal_child(
                &mut madness_root,
                &format!("RainbowChalkMural_{:02}", i + 1),
                Vector2::new(2.8, 1.4),
                ATLAS_UV_RAINBOW,
                Vector3::new(mx, 0.32, mz),
                Vector3::new(-std::f32::consts::FRAC_PI_2, 0.0, yaw),
            );
            self.ep4_madness_prop_count += 1;
        }
        for (i, (cx, cz, yaw)) in [(-10.8_f32, 5.2_f32, 0.45_f32), (4.6, 5.8, -0.52)]
            .into_iter()
            .enumerate()
        {
            add_crooked_lawn_chair(
                &mut madness_root,
                &format!("LawnChair_{:02}", i + 1),
                Vector3::new(cx, 0.28, cz),
                yaw,
                mats,
                mc,
            );
            self.ep4_madness_prop_count += 1;
        }
        for (i, (bx, bz, key)) in [
            (-11.4_f32, 2.2_f32, MaterialKey::FlamingoPink),
            (-3.4, 2.2, MaterialKey::CrystalCyan),
            (1.4, 1.8, MaterialKey::PastelYellow),
        ]
        .into_iter()
        .enumerate()
        {
            add_story_balloon(
                &mut madness_root,
                &format!("Balloon_{:02}", i + 1),
                Vector3::new(bx, 0.28, bz),
                key,
                mats,
                mc,
            );
            self.ep4_madness_prop_count += 1;
        }
    }

    fn populate_observation_dome_ep4(
        &mut self,
        mats: &MaterialPalette,
        mc: &MeshCache,
        clue_mark: ClueMarkVariant,
    ) {
        let Some(Some(group)) = self.groups.get_mut(LandmarkId::ObservationDome as usize) else {
            return;
        };
        let mut order_root = reset_container(&mut group.order_group, EP4_ORDER_CONTAINER_NAME);
        let mut madness_root =
            reset_container(&mut group.madness_group, EP4_MADNESS_CONTAINER_NAME);

        // OrderGroup: toggleable sealed atrium Trophy lock + TrophyHeroDisplay with bottom-right clue sticker.
        let lock = build_ep4_trophy_lock(mats, mc);
        let lock_id = lock.instance_id().to_i64() as u64;
        let saved = (COLLISION_LAYER_WORLD, COLLISION_LAYER_WORLD);
        group.saved_layers.insert(lock_id, saved);
        order_root.add_child(&lock);
        self.ep4_trophy_lock = Some(lock);
        self.ep4_trophy_lock_saved_layers = Some(saved);
        self.ep4_order_prop_count += 1;

        let trophy_display = build_dome_trophy_display(
            Vector3::new(
                DOME_TROPHY_LOCAL_M[0],
                DOME_TROPHY_LOCAL_M[1],
                DOME_TROPHY_LOCAL_M[2],
            ),
            mats,
            mc,
            clue_mark,
        );
        order_root.add_child(&trophy_display);
        self.ep4_trophy_display = Some(trophy_display);
        self.ep4_order_prop_count += 1;

        add_sign_post(
            &mut order_root,
            "SilenceSign_01",
            Vector3::new(-3.2, 0.24, 9.6),
            0.22,
            Vector2::new(1.1, 0.56),
            ATLAS_UV_SILENCE,
            mats,
            mc,
        );
        add_lane_arrow(&mut order_root, "LaneArrow_01", Vector3::new(0.0, 0.28, 10.2), mats, mc);
        self.ep4_order_prop_count += 2;

        // MadnessGroup: festive pennants, chalk murals, crooked lawn chairs, balloons.
        add_skate_banner(&mut madness_root, "DomePennant_L", Vector3::new(-5.2, 0.24, 12.4), MaterialKey::FlamingoPink, mats, mc);
        add_skate_banner(&mut madness_root, "DomePennant_R", Vector3::new(5.2, 0.24, 12.4), MaterialKey::CrystalCyan, mats, mc);
        add_decal_child(
            &mut madness_root,
            "RainbowChalkMural_01",
            Vector2::new(3.2, 1.6),
            ATLAS_UV_RAINBOW,
            Vector3::new(0.0, 0.28, 12.6),
            Vector3::new(-std::f32::consts::FRAC_PI_2, 0.0, 0.14),
        );
        add_crooked_lawn_chair(&mut madness_root, "LawnChair_01", Vector3::new(-3.6, 0.24, 14.0), 0.36, mats, mc);
        add_crooked_lawn_chair(&mut madness_root, "LawnChair_02", Vector3::new(3.6, 0.24, 14.0), -0.44, mats, mc);
        add_story_balloon(&mut madness_root, "Balloon_01", Vector3::new(-6.4, 0.24, 11.2), MaterialKey::PastelYellow, mats, mc);
        add_story_balloon(&mut madness_root, "Balloon_02", Vector3::new(6.4, 0.24, 11.2), MaterialKey::PastelCoral, mats, mc);
        self.ep4_madness_prop_count += 7;

        // Sibling FrostedShutters node mounted directly on LM_ObservationDome outside OrderGroup/MadnessGroup
        // so it tracks PreClimaxReveal / g_dome_frost independently of biome mood swaps.
        if let Some(root) = self.root_node.as_ref() {
            let dome_name = format!("LM_{:?}", LandmarkId::ObservationDome);
            if let Some(mut lm_node) = root
                .get_node_or_null(dome_name.as_str())
                .and_then(|n| n.try_cast::<Node3D>().ok())
            {
                let mut shutters = reset_container(&mut lm_node, EP4_FROSTED_SHUTTERS_NAME);
                populate_frosted_shutters_ring(&mut shutters);
                shutters.set_visible(self.dome_frosted_shutters_raised);
                self.dome_frosted_shutters = Some(shutters);
            }
        }
    }

    fn populate_secondary_ep4(
        &mut self,
        spec: &Ep4LandmarkSpec,
        mats: &MaterialPalette,
        mc: &MeshCache,
    ) {
        let Some(Some(group)) = self.groups.get_mut(spec.lm as usize) else {
            return;
        };
        let mut order_root = reset_container(&mut group.order_group, EP4_ORDER_CONTAINER_NAME);
        let mut madness_root =
            reset_container(&mut group.madness_group, EP4_MADNESS_CONTAINER_NAME);

        let op = Vector3::new(spec.order_pos[0], spec.order_pos[1], spec.order_pos[2]);
        let mp = Vector3::new(spec.madness_pos[0], spec.madness_pos[1], spec.madness_pos[2]);

        add_lane_arrow(&mut order_root, "LaneArrow_01", op + Vector3::new(0.0, 0.04, 1.4), mats, mc);
        add_sign_post(
            &mut order_root,
            "OrderPlacard_01",
            op,
            0.0,
            Vector2::new(1.05, 0.54),
            spec.order_uv,
            mats,
            mc,
        );
        add_neat_suitcase_stack(&mut order_root, "SuitcaseStack_01", op + Vector3::new(1.4, 0.0, -0.3), mats, mc);
        self.ep4_order_prop_count += 3;

        add_skate_banner(&mut madness_root, "Pennant_01", mp + Vector3::new(-1.4, 0.0, 0.0), MaterialKey::FlamingoPink, mats, mc);
        add_crooked_lawn_chair(&mut madness_root, "LawnChair_01", mp + Vector3::new(1.2, 0.0, 0.4), -0.38, mats, mc);
        add_decal_child(
            &mut madness_root,
            "RainbowChalkMural_01",
            Vector2::new(2.4, 1.2),
            ATLAS_UV_RAINBOW,
            mp + Vector3::new(0.0, 0.04, -1.0),
            Vector3::new(-std::f32::consts::FRAC_PI_2, 0.0, 0.14),
        );
        add_story_balloon(&mut madness_root, "Balloon_01", mp + Vector3::new(0.8, 0.0, -0.8), MaterialKey::PastelMint, mats, mc);
        self.ep4_madness_prop_count += 4;
    }

    /// Jam or unjam the `MetroSkybridgePlaza` turnstile barrier (`jammed=true` opens/hides barrier).
    pub fn set_ep4_turnstile_jammed(&mut self, jammed: bool) {
        self.ep4_turnstile_jammed = jammed;
        self.apply_ep4_turnstile_state();
    }

    /// Whether the `MetroSkybridgePlaza` turnstile barrier has been jammed open.
    pub fn ep4_turnstile_jammed(&self) -> bool {
        self.ep4_turnstile_jammed
    }

    /// Unlock or lock the `ObservationDome` sealed atrium Trophy display (`unlocked=true` opens/hides).
    pub fn set_ep4_atrium_unlocked(&mut self, unlocked: bool) {
        self.ep4_atrium_unlocked = unlocked;
        self.apply_ep4_trophy_lock_state();
    }

    /// Whether the `ObservationDome` sealed atrium Trophy lock has been unlocked.
    pub fn ep4_atrium_unlocked(&self) -> bool {
        self.ep4_atrium_unlocked
    }

    /// Hide or restore the `ObservationDome` `TrophyHeroDisplay` visual & clue sticker.
    pub fn set_ep4_trophy_taken(&mut self, taken: bool) {
        self.ep4_trophy_taken = taken;
        self.apply_ep4_trophy_display_state();
    }

    /// Whether the `ObservationDome` Trophy display visual has been taken.
    pub fn ep4_trophy_taken(&self) -> bool {
        self.ep4_trophy_taken
    }

    /// Raise or lower the `LM_ObservationDome/FrostedShutters` sibling ring (tracks `PreClimaxReveal`).
    pub fn set_dome_frosted_shutters_raised(&mut self, raised: bool) {
        self.dome_frosted_shutters_raised = raised;
        self.apply_dome_frosted_shutters_state();
    }

    /// Whether `LM_ObservationDome/FrostedShutters` is currently raised/visible.
    pub fn dome_frosted_shutters_raised(&self) -> bool {
        self.dome_frosted_shutters_raised
    }

    /// Total count of populated Episode 4 `OrderGroup` overlay props (including rail station props).
    pub fn ep4_order_prop_count(&self) -> usize {
        self.ep4_order_prop_count
    }

    /// Total count of populated Episode 4 `MadnessGroup` overlay props (including rail station props).
    pub fn ep4_madness_prop_count(&self) -> usize {
        self.ep4_madness_prop_count
    }

    /// Number of populated `MegalopolisLoop` rail station overlay platforms.
    pub fn ep4_station_count(&self) -> usize {
        self.ep4_station_count
    }

    fn apply_ep4_stations_mood_state(&mut self) {
        let order_active =
            is_order_visible(self.mood_state.mood_for(LandmarkId::MetroSkybridgePlaza));
        if let Some(node) = self.ep4_stations_order.as_mut() {
            if node.is_instance_valid() {
                node.set_visible(order_active);
            }
        }
        if let Some(node) = self.ep4_stations_madness.as_mut() {
            if node.is_instance_valid() {
                node.set_visible(!order_active);
            }
        }
    }

    fn apply_ep4_turnstile_state(&mut self) {
        let Some(barrier) = self.ep4_turnstile_barrier.as_mut() else {
            return;
        };
        if !barrier.is_instance_valid() {
            return;
        }
        let active = !self.ep4_turnstile_jammed
            && is_order_visible(self.mood_state.mood_for(LandmarkId::MetroSkybridgePlaza));
        barrier.set_visible(active);
        if active {
            let (layer, mask) = self
                .ep4_turnstile_saved_layers
                .unwrap_or((COLLISION_LAYER_WORLD, COLLISION_LAYER_WORLD));
            barrier.set_collision_layer(layer);
            barrier.set_collision_mask(mask);
        } else {
            barrier.set_collision_layer(0);
            barrier.set_collision_mask(0);
        }
    }

    fn apply_ep4_trophy_lock_state(&mut self) {
        let Some(lock) = self.ep4_trophy_lock.as_mut() else {
            return;
        };
        if !lock.is_instance_valid() {
            return;
        }
        let active = !self.ep4_atrium_unlocked
            && is_order_visible(self.mood_state.mood_for(LandmarkId::ObservationDome));
        lock.set_visible(active);
        if active {
            let (layer, mask) = self
                .ep4_trophy_lock_saved_layers
                .unwrap_or((COLLISION_LAYER_WORLD, COLLISION_LAYER_WORLD));
            lock.set_collision_layer(layer);
            lock.set_collision_mask(mask);
        } else {
            lock.set_collision_layer(0);
            lock.set_collision_mask(0);
        }
    }

    fn apply_ep4_trophy_display_state(&mut self) {
        let Some(display) = self.ep4_trophy_display.as_mut() else {
            return;
        };
        if !display.is_instance_valid() {
            return;
        }
        let visible = !self.ep4_trophy_taken
            && is_order_visible(self.mood_state.mood_for(LandmarkId::ObservationDome));
        display.set_visible(visible);
    }

    fn apply_dome_frosted_shutters_state(&mut self) {
        let Some(shutters) = self.dome_frosted_shutters.as_mut() else {
            return;
        };
        if !shutters.is_instance_valid() {
            return;
        }
        shutters.set_visible(self.dome_frosted_shutters_raised);
    }

    fn apply_ep3_vault_grate_state(&mut self) {
        let Some(grate) = self.ep3_vault_grate.as_mut() else {
            return;
        };
        if !grate.is_instance_valid() {
            return;
        }
        let active = !self.ep3_vault_open
            && is_order_visible(self.mood_state.mood_for(LandmarkId::CityArtMuseum));
        grate.set_visible(active);
        if active {
            let (layer, mask) = self
                .ep3_vault_grate_saved_layers
                .unwrap_or((COLLISION_LAYER_WORLD, COLLISION_LAYER_WORLD));
            grate.set_collision_layer(layer);
            grate.set_collision_mask(mask);
        } else {
            grate.set_collision_layer(0);
            grate.set_collision_mask(0);
        }
    }

    fn apply_ep3_photo_display_state(&mut self) {
        let Some(display) = self.ep3_photo_display.as_mut() else {
            return;
        };
        if !display.is_instance_valid() {
            return;
        }
        let visible = !self.ep3_photo_taken
            && is_order_visible(self.mood_state.mood_for(LandmarkId::CityArtMuseum));
        display.set_visible(visible);
    }

    fn apply_ep2_skate_barricade_state(&mut self) {
        let Some(barricade) = self.ep2_skate_barricade.as_mut() else {
            return;
        };
        if !barricade.is_instance_valid() {
            return;
        }
        let active = !self.ep2_skate_barricade_open
            && is_order_visible(self.mood_state.mood_for(LandmarkId::SuburbanSkatePark));
        barricade.set_visible(active);
        if active {
            let (layer, mask) = self
                .ep2_skate_barricade_saved_layers
                .unwrap_or((COLLISION_LAYER_WORLD, COLLISION_LAYER_WORLD));
            barricade.set_collision_layer(layer);
            barricade.set_collision_mask(mask);
        } else {
            barricade.set_collision_layer(0);
            barricade.set_collision_mask(0);
        }
    }

    fn apply_ep2_cloche_state(&mut self) {
        let Some(cloche) = self.ep2_cloche_group.as_mut() else {
            return;
        };
        if !cloche.is_instance_valid() {
            return;
        }
        let visible = !self.ep2_cloche_popped
            && is_order_visible(self.mood_state.mood_for(LandmarkId::CulDeSacsPools));
        cloche.set_visible(visible);
    }

    fn apply_ep1_dog_gate_state(&mut self) {
        let Some(gate) = self.ep1_dog_gate.as_mut() else {
            return;
        };
        if !gate.is_instance_valid() {
            return;
        }
        let active = !self.ep1_dog_gate_open
            && is_order_visible(self.mood_state.mood_for(LandmarkId::FireLookout));
        gate.set_visible(active);
        if active {
            let (layer, mask) = self
                .ep1_dog_gate_saved_layers
                .unwrap_or((COLLISION_LAYER_WORLD, COLLISION_LAYER_WORLD));
            gate.set_collision_layer(layer);
            gate.set_collision_mask(mask);
        } else {
            gate.set_collision_layer(0);
            gate.set_collision_mask(0);
        }
    }

    /// Apply the post-game celebration unlock across the entire island:
    /// lower `FrostedShutters`, open every episodic barrier/lock, and switch all 33 landmarks
    /// and 4 `MegalopolisLoop` stations to `BiomeMood::Celebration`.
    pub fn apply_postgame_celebration_unlock(&mut self) {
        self.set_dome_frosted_shutters_raised(false);
        self.set_ep1_dog_gate_open(true);
        self.set_ep2_skate_barricade_open(true);
        self.set_ep3_vault_open(true);
        self.set_ep4_turnstile_jammed(true);
        self.set_ep4_atrium_unlocked(true);
        self.apply_biome_moods(&[BiomeMood::Celebration; EPISODE_COUNT]);
    }

    /// Zero-rebuild visibility and collision toggle across all 33 landmark overlay groups.
    /// Untouched groups return in O(1) without traversing scene children.
    pub fn apply_biome_moods(&mut self, moods: &[BiomeMood; EPISODE_COUNT]) {
        if !self.mounted {
            return;
        }
        for lm in LandmarkId::ALL {
            let mood = moods[episode_for_landmark(lm).index()];
            self.on_landmark_activated(lm, mood);
        }
    }

    /// Ensure an activated landmark's overlay matches `mood` even if mood changed while unloaded.
    pub fn on_landmark_activated(&mut self, lm: LandmarkId, mood: BiomeMood) {
        if !self.mounted {
            return;
        }
        let Some((order_active, madness_active)) = self.mood_state.set_landmark_mood(lm, mood)
        else {
            return;
        };
        if let Some(Some(group)) = self.groups.get_mut(lm as usize) {
            apply_group_state(&mut group.order_group, order_active, &mut group.saved_layers);
            apply_group_state(
                &mut group.madness_group,
                madness_active,
                &mut group.saved_layers,
            );
        }
        if lm == LandmarkId::FireLookout {
            self.apply_ep1_dog_gate_state();
        } else if lm == LandmarkId::SuburbanSkatePark {
            self.apply_ep2_skate_barricade_state();
        } else if lm == LandmarkId::CulDeSacsPools {
            self.apply_ep2_cloche_state();
        } else if lm == LandmarkId::CityArtMuseum {
            self.apply_ep3_vault_grate_state();
            self.apply_ep3_photo_display_state();
        } else if lm == LandmarkId::MetroSkybridgePlaza {
            self.apply_ep4_turnstile_state();
            self.apply_ep4_stations_mood_state();
        } else if lm == LandmarkId::ObservationDome {
            self.apply_ep4_trophy_lock_state();
            self.apply_ep4_trophy_display_state();
        }
    }

    /// Export current landmark moods and episodic overlay flags into a decoupled sync snapshot.
    pub fn export_sync_state(&self, out: &mut WorldStorySyncSnapshot) {
        for lm in LandmarkId::ALL {
            out.landmark_moods[lm as usize] = biome_mood_to_u8(self.mood_state.mood_for(lm));
        }
        out.ep1_dog_gate_open = self.ep1_dog_gate_open;
        out.ep2_skate_barricade_open = self.ep2_skate_barricade_open;
        out.ep2_cloche_popped = self.ep2_cloche_popped;
        out.ep3_vault_open = self.ep3_vault_open;
        out.ep3_photo_taken = self.ep3_photo_taken;
        out.ep4_turnstile_jammed = self.ep4_turnstile_jammed;
        out.ep4_atrium_unlocked = self.ep4_atrium_unlocked;
        out.ep4_trophy_taken = self.ep4_trophy_taken;
        out.dome_frosted_shutters_raised = self.dome_frosted_shutters_raised;
    }

    /// Mirror Host-authoritative landmark moods and episodic overlay flags with zero rebuilds.
    pub fn apply_sync_state(&mut self, snap: &WorldStorySyncSnapshot) {
        self.ep1_dog_gate_open = snap.ep1_dog_gate_open;
        self.ep2_skate_barricade_open = snap.ep2_skate_barricade_open;
        self.ep2_cloche_popped = snap.ep2_cloche_popped;
        self.ep3_vault_open = snap.ep3_vault_open;
        self.ep3_photo_taken = snap.ep3_photo_taken;
        self.ep4_turnstile_jammed = snap.ep4_turnstile_jammed;
        self.ep4_atrium_unlocked = snap.ep4_atrium_unlocked;
        self.ep4_trophy_taken = snap.ep4_trophy_taken;
        self.dome_frosted_shutters_raised = snap.dome_frosted_shutters_raised;

        self.apply_ep1_dog_gate_state();
        self.apply_ep2_skate_barricade_state();
        self.apply_ep2_cloche_state();
        self.apply_ep3_vault_grate_state();
        self.apply_ep3_photo_display_state();
        self.apply_ep4_turnstile_state();
        self.apply_ep4_trophy_lock_state();
        self.apply_ep4_trophy_display_state();
        self.apply_dome_frosted_shutters_state();
        self.apply_ep4_stations_mood_state();

        if self.mounted {
            for lm in LandmarkId::ALL {
                let mood = biome_mood_from_u8(snap.landmark_moods[lm as usize]);
                self.on_landmark_activated(lm, mood);
            }
        }
    }

    /// Current overlay counters matching `debug_story_overlay_state()`.
    pub fn stats(&self) -> StoryOverlayStats {
        self.mood_state.stats(self.mounted, self.landmark_groups)
    }

    /// Detach and `queue_free` the entire `StoryWorldOverlay` hierarchy with zero orphans.
    pub fn shutdown(&mut self) {
        self.ep1_dog_gate = None;
        self.ep1_dog_gate_saved_layers = None;
        self.ep1_dog_gate_open = false;
        self.ep1_order_prop_count = 0;
        self.ep1_madness_prop_count = 0;
        self.ep2_skate_barricade = None;
        self.ep2_skate_barricade_saved_layers = None;
        self.ep2_skate_barricade_open = false;
        self.ep2_cloche_group = None;
        self.ep2_cloche_popped = false;
        self.ep2_order_prop_count = 0;
        self.ep2_madness_prop_count = 0;
        self.ep3_vault_grate = None;
        self.ep3_vault_grate_saved_layers = None;
        self.ep3_vault_open = false;
        self.ep3_photo_display = None;
        self.ep3_photo_taken = false;
        self.ep3_order_prop_count = 0;
        self.ep3_madness_prop_count = 0;
        self.ep4_stations_order = None;
        self.ep4_stations_madness = None;
        self.ep4_turnstile_barrier = None;
        self.ep4_turnstile_saved_layers = None;
        self.ep4_turnstile_jammed = false;
        self.ep4_trophy_lock = None;
        self.ep4_trophy_lock_saved_layers = None;
        self.ep4_atrium_unlocked = false;
        self.ep4_trophy_display = None;
        self.ep4_trophy_taken = false;
        self.dome_frosted_shutters = None;
        self.dome_frosted_shutters_raised = false;
        self.ep4_order_prop_count = 0;
        self.ep4_madness_prop_count = 0;
        self.ep4_station_count = 0;
        self.pa_loudspeakers_root = None;
        self.pa_loudspeaker_count = 0;
        if let Some(mut node) = self.root_node.take() {
            if node.is_instance_valid() {
                if let Some(mut parent) = node.get_parent() {
                    parent.remove_child(&node);
                }
                node.queue_free();
            }
        }
        self.groups.clear();
        self.mounted = false;
        self.landmark_groups = 0;
    }
}

fn reset_container(parent: &mut Gd<Node3D>, name: &str) -> Gd<Node3D> {
    if let Some(mut existing) = parent.get_node_or_null(name) {
        parent.remove_child(&existing);
        existing.queue_free();
    }
    let mut container = Node3D::new_alloc();
    container.set_name(name);
    parent.add_child(&container);
    container
}

#[allow(clippy::too_many_arguments)]
fn add_mesh_part(
    parent: &mut Gd<Node3D>,
    name: &str,
    mesh: &Gd<ArrayMesh>,
    mat: &Gd<Material>,
    pos: Vector3,
    rot: Vector3,
    scale: Vector3,
    cast_shadow: bool,
) {
    let mut mi = MeshInstance3D::new_alloc();
    mi.set_name(name);
    mi.set_mesh(mesh);
    mi.set_material_override(mat);
    mi.set_position(pos);
    mi.set_rotation(rot);
    mi.set_scale(scale);
    if !cast_shadow {
        mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    }
    mi.set_visibility_range_end(EP1_PROP_VIS_RANGE_M);
    parent.add_child(&mi);
}

fn add_decal_child(
    parent: &mut Gd<Node3D>,
    name: &str,
    size_m: Vector2,
    uv_rect: [f32; 4],
    pos: Vector3,
    rot: Vector3,
) {
    match build_story_decal_quad(name, size_m, uv_rect, 0.0) {
        Ok(mut quad) => {
            quad.set_position(pos);
            quad.set_rotation(rot);
            parent.add_child(&quad);
        }
        Err(err) => godot_error!("StoryWorldOverlay: failed to build decal '{name}': {err}"),
    }
}

fn add_paused_cone(
    parent: &mut Gd<Node3D>,
    name: &str,
    pos: Vector3,
    mats: &MaterialPalette,
    mc: &MeshCache,
) {
    let mut node = Node3D::new_alloc();
    node.set_name(name);
    node.set_position(pos);
    let vc_lit = mat_ref(mats, MaterialKey::VertexColorLit);
    add_mesh_part(&mut node, "ConeMesh", &mc.prop_puddle_cone, &vc_lit, Vector3::ZERO, Vector3::ZERO, Vector3::ONE, false);
    add_decal_child(&mut node, "PausedPlacard", Vector2::new(0.46, 0.24), ATLAS_UV_PAUSED, Vector3::new(0.0, 0.42, 0.20), Vector3::new(-0.18, 0.0, 0.0));
    parent.add_child(&node);
}

fn add_checklist_board(
    parent: &mut Gd<Node3D>,
    name: &str,
    pos: Vector3,
    yaw_rad: f32,
    mats: &MaterialPalette,
    mc: &MeshCache,
) {
    let mut node = Node3D::new_alloc();
    node.set_name(name);
    node.set_position(pos);
    node.set_rotation(Vector3::new(0.0, yaw_rad, 0.0));
    let vc_lit = mat_ref(mats, MaterialKey::VertexColorLit);
    let print_atlas = mat_ref(mats, MaterialKey::StoryPrintAtlas);
    add_mesh_part(&mut node, "BoardMesh", &mc.prop_checklist_board, &vc_lit, Vector3::ZERO, Vector3::ZERO, Vector3::ONE, false);
    add_mesh_part(&mut node, "Sheet", &mc.box_unit, &print_atlas, Vector3::new(0.0, 0.45, 0.044), Vector3::ZERO, Vector3::new(0.46, 0.62, 0.01), false);
    parent.add_child(&node);
}

fn add_firewood_cube(
    parent: &mut Gd<Node3D>,
    name: &str,
    pos: Vector3,
    mats: &MaterialPalette,
    mc: &MeshCache,
) {
    let mut node = Node3D::new_alloc();
    node.set_name(name);
    node.set_position(pos);
    let wood_log = mat_ref(mats, MaterialKey::WoodLog);
    let steel_dark = mat_ref(mats, MaterialKey::SteelDark);
    for (row, y) in [0.16_f32, 0.44, 0.72].into_iter().enumerate() {
        for (col, x) in [-0.28_f32, 0.0, 0.28].into_iter().enumerate() {
            add_mesh_part(
                &mut node,
                &format!("Log_{row}_{col}"),
                &mc.cyl_8,
                &wood_log,
                Vector3::new(x, y, 0.0),
                Vector3::new(std::f32::consts::FRAC_PI_2, 0.0, 0.0),
                Vector3::new(0.24, 0.88, 0.24),
                true,
            );
        }
    }
    add_mesh_part(&mut node, "TidyStrap", &mc.box_unit, &steel_dark, Vector3::new(0.0, 0.44, 0.0), Vector3::ZERO, Vector3::new(0.92, 0.62, 0.08), false);
    parent.add_child(&node);
}

fn build_ep1_dog_gate(mats: &MaterialPalette, mc: &MeshCache) -> Gd<StaticBody3D> {
    let mut body = StaticBody3D::new_alloc();
    body.set_name(EP1_DOG_GATE_NAME);
    body.set_position(Vector3::new(
        FIRE_LOOKOUT_DOG_GATE_LOCAL_M[0],
        FIRE_LOOKOUT_DOG_GATE_LOCAL_M[1] + 0.90,
        FIRE_LOOKOUT_DOG_GATE_LOCAL_M[2],
    ));
    body.set_collision_layer(COLLISION_LAYER_WORLD);
    body.set_collision_mask(COLLISION_LAYER_WORLD);

    let mut shape = BoxShape3D::new_gd();
    shape.set_size(Vector3::new(FIRE_LOOKOUT_DOG_GATE_GAP_W_M, 1.8, 0.28));
    let mut cs = CollisionShape3D::new_alloc();
    cs.set_name("Collision");
    cs.set_shape(&shape);
    body.add_child(&cs);

    let mut body_n3d = body.clone().upcast::<Node3D>();
    let wood_plank = mat_ref(mats, MaterialKey::WoodPlank);
    let orange = mat_ref(mats, MaterialKey::HighwayOrange);
    for (name, ry) in [("TopRail", 0.52_f32), ("MidRail", 0.0), ("LowRail", -0.52)] {
        add_mesh_part(&mut body_n3d, name, &mc.box_unit, &wood_plank, Vector3::new(0.0, ry, 0.0), Vector3::ZERO, Vector3::new(FIRE_LOOKOUT_DOG_GATE_GAP_W_M, 0.16, 0.12), true);
    }
    add_mesh_part(&mut body_n3d, "HazardBar", &mc.box_unit, &orange, Vector3::new(0.0, 0.26, 0.07), Vector3::ZERO, Vector3::new(FIRE_LOOKOUT_DOG_GATE_GAP_W_M - 0.4, 0.12, 0.04), false);
    add_decal_child(&mut body_n3d, "GatePausedSign", Vector2::new(1.1, 0.56), ATLAS_UV_PAUSED, Vector3::new(0.0, 0.22, 0.11), Vector3::ZERO);
    body
}

fn add_ranger_clipboard(
    parent: &mut Gd<Node3D>,
    name: &str,
    pos: Vector3,
    mats: &MaterialPalette,
    mc: &MeshCache,
) {
    let mut node = Node3D::new_alloc();
    node.set_name(name);
    node.set_position(pos);
    node.set_rotation(Vector3::new(-0.35, -0.25, 0.08));
    let wood_dark = mat_ref(mats, MaterialKey::WoodDark);
    let paper = mat_ref(mats, MaterialKey::DrywallWhite);
    let steel = mat_ref(mats, MaterialKey::Steel);
    add_mesh_part(&mut node, "Backboard", &mc.box_unit, &wood_dark, Vector3::ZERO, Vector3::ZERO, Vector3::new(0.32, 0.42, 0.025), false);
    add_mesh_part(&mut node, "ChecklistSheet", &mc.box_unit, &paper, Vector3::new(0.0, -0.01, 0.018), Vector3::ZERO, Vector3::new(0.27, 0.35, 0.012), false);
    add_mesh_part(&mut node, "Clip", &mc.box_unit, &steel, Vector3::new(0.0, 0.18, 0.025), Vector3::ZERO, Vector3::new(0.11, 0.04, 0.03), false);
    parent.add_child(&node);
}

fn add_foghorn_jam_target(
    parent: &mut Gd<Node3D>,
    name: &str,
    pos: Vector3,
    mats: &MaterialPalette,
    mc: &MeshCache,
) {
    let mut node = Node3D::new_alloc();
    node.set_name(name);
    node.set_position(pos);
    let gold = mat_ref(mats, MaterialKey::AncientRelicGold);
    let orange = mat_ref(mats, MaterialKey::HighwayOrange);
    add_mesh_part(&mut node, "TargetRing", &mc.torus_12x6, &gold, Vector3::ZERO, Vector3::new(std::f32::consts::FRAC_PI_2, 0.0, 0.0), Vector3::new(0.38, 0.38, 0.38), false);
    add_mesh_part(&mut node, "PlugHint", &mc.cyl_8, &orange, Vector3::new(0.0, 0.0, 0.12), Vector3::new(std::f32::consts::FRAC_PI_2, 0.0, 0.0), Vector3::new(0.16, 0.24, 0.16), false);
    parent.add_child(&node);
}

fn add_ladle_stash_box(
    parent: &mut Gd<Node3D>,
    name: &str,
    pos: Vector3,
    ladle_offset: Vector3,
    mats: &MaterialPalette,
    mc: &MeshCache,
    clue_mark: ClueMarkVariant,
) {
    let mut node = Node3D::new_alloc();
    node.set_name(name);
    node.set_position(pos);
    let cardboard = mat_ref(mats, MaterialKey::CardboardBox);
    add_mesh_part(&mut node, "CrateBase", &mc.box_unit, &cardboard, Vector3::new(0.0, ladle_offset.y + 0.12, 0.0), Vector3::ZERO, Vector3::new(0.68, 0.24, 0.56), false);
    let mut ladle = build_shiny_hero_visual(ShinyKind::RustySoupLadle, mats, mc);
    ladle.set_position(ladle_offset + Vector3::new(0.0, 0.44, 0.0));
    node.add_child(&ladle);
    if let Err(err) = attach_clue_sticker_node(
        &mut node,
        "LadleClueSticker",
        clue_mark,
        Color::WHITE,
        ladle_offset + Vector3::new(0.0, 0.12, 0.29),
        Vector3::ZERO,
        0.22,
    ) {
        godot_error!("StoryWorldOverlay: failed to attach ladle clue sticker: {err}");
    }
    parent.add_child(&node);
}

fn add_mud_puddle(
    parent: &mut Gd<Node3D>,
    name: &str,
    pos: Vector3,
    radius_m: f32,
    mats: &MaterialPalette,
    mc: &MeshCache,
) {
    let mut node = Node3D::new_alloc();
    node.set_name(name);
    node.set_position(pos);
    let mud = mat_ref(mats, MaterialKey::CaveRockDark);
    let rim = mat_ref(mats, MaterialKey::GravelTrail);
    add_mesh_part(&mut node, "Rim", &mc.cyl_12, &rim, Vector3::new(0.0, 0.018, 0.0), Vector3::ZERO, Vector3::new(radius_m * 1.12, 0.02, radius_m * 0.88), false);
    add_mesh_part(&mut node, "Mud", &mc.cyl_12, &mud, Vector3::new(0.0, 0.032, 0.0), Vector3::ZERO, Vector3::new(radius_m, 0.02, radius_m * 0.78), false);
    parent.add_child(&node);
}

fn add_pine_rope_swing(
    parent: &mut Gd<Node3D>,
    name: &str,
    pos: Vector3,
    mats: &MaterialPalette,
    mc: &MeshCache,
) {
    let mut node = Node3D::new_alloc();
    node.set_name(name);
    node.set_position(pos);
    let wood_plank = mat_ref(mats, MaterialKey::WoodPlank);
    let wood_log = mat_ref(mats, MaterialKey::WoodLog);
    let rope = mat_ref(mats, MaterialKey::HayGold);
    add_mesh_part(&mut node, "Post", &mc.cyl_8, &wood_log, Vector3::new(-0.95, 1.5, 0.0), Vector3::new(0.0, 0.0, -0.08), Vector3::new(0.22, 3.0, 0.22), false);
    add_mesh_part(&mut node, "Branch", &mc.cyl_8, &wood_log, Vector3::new(0.15, 2.85, 0.0), Vector3::new(0.0, 0.0, std::f32::consts::FRAC_PI_2 - 0.12), Vector3::new(0.16, 2.4, 0.16), false);
    for rx in [-0.34_f32, 0.34] {
        add_mesh_part(&mut node, "Rope", &mc.cyl_8, &rope, Vector3::new(rx, 1.78, 0.04), Vector3::new(0.06, 0.0, 0.04), Vector3::new(0.045, 2.05, 0.045), false);
    }
    add_mesh_part(&mut node, "Seat", &mc.box_unit, &wood_plank, Vector3::new(0.0, 0.78, 0.09), Vector3::new(0.06, 0.08, -0.09), Vector3::new(0.92, 0.08, 0.34), false);
    parent.add_child(&node);
}

fn add_crooked_lawn_chair(
    parent: &mut Gd<Node3D>,
    name: &str,
    pos: Vector3,
    yaw_rad: f32,
    mats: &MaterialPalette,
    mc: &MeshCache,
) {
    let mut node = Node3D::new_alloc();
    node.set_name(name);
    node.set_position(pos);
    node.set_rotation(Vector3::new(0.05, yaw_rad, -0.10));
    let vc_lit = mat_ref(mats, MaterialKey::VertexColorLit);
    add_mesh_part(&mut node, "ChairMesh", &mc.prop_lawn_chair, &vc_lit, Vector3::ZERO, Vector3::ZERO, Vector3::ONE, false);
    parent.add_child(&node);
}

fn add_story_balloon(
    parent: &mut Gd<Node3D>,
    name: &str,
    pos: Vector3,
    color_key: MaterialKey,
    mats: &MaterialPalette,
    mc: &MeshCache,
) {
    let mut node = Node3D::new_alloc();
    node.set_name(name);
    node.set_position(pos);
    let mat = mat_ref(mats, color_key);
    let string_mat = mat_ref(mats, MaterialKey::DrywallWhite);
    add_mesh_part(&mut node, "String", &mc.cyl_8, &string_mat, Vector3::new(0.0, 0.90, 0.0), Vector3::ZERO, Vector3::new(0.025, 1.8, 0.025), false);
    add_mesh_part(&mut node, "Orb", &mc.sphere_12x6, &mat, Vector3::new(0.0, 2.02, 0.0), Vector3::ZERO, Vector3::new(0.46, 0.56, 0.46), false);
    parent.add_child(&node);
}

fn add_dog_toy_scatter(
    parent: &mut Gd<Node3D>,
    name: &str,
    pos: Vector3,
    mats: &MaterialPalette,
    mc: &MeshCache,
) {
    let mut node = Node3D::new_alloc();
    node.set_name(name);
    node.set_position(pos);
    let red = mat_ref(mats, MaterialKey::JetpackRed);
    let mint = mat_ref(mats, MaterialKey::PastelMint);
    add_mesh_part(&mut node, "Ball", &mc.sphere_12x6, &red, Vector3::new(-0.22, 0.14, 0.0), Vector3::ZERO, Vector3::splat(0.28), false);
    add_mesh_part(&mut node, "BoneShaft", &mc.box_unit, &mint, Vector3::new(0.26, 0.08, 0.18), Vector3::new(0.0, 0.55, 0.0), Vector3::new(0.36, 0.07, 0.08), false);
    add_mesh_part(&mut node, "BoneTipL", &mc.sphere_12x6, &mint, Vector3::new(0.11, 0.08, 0.27), Vector3::ZERO, Vector3::splat(0.11), false);
    add_mesh_part(&mut node, "BoneTipR", &mc.sphere_12x6, &mint, Vector3::new(0.41, 0.08, 0.09), Vector3::ZERO, Vector3::splat(0.11), false);
    parent.add_child(&node);
}

fn add_sprinkler_marker(
    parent: &mut Gd<Node3D>,
    name: &str,
    pos: Vector3,
    rainbow: bool,
    mats: &MaterialPalette,
    mc: &MeshCache,
) {
    let mut node = Node3D::new_alloc();
    node.set_name(name);
    node.set_position(pos);
    let base_mat = mat_ref(mats, MaterialKey::SteelDark);
    add_mesh_part(&mut node, "NozzleBase", &mc.cyl_8, &base_mat, Vector3::new(0.0, 0.06, 0.0), Vector3::ZERO, Vector3::new(0.28, 0.12, 0.28), false);
    if rainbow {
        for (i, (key, radius)) in [
            (MaterialKey::FlamingoPink, 0.55_f32),
            (MaterialKey::PastelYellow, 0.42),
            (MaterialKey::CrystalCyan, 0.28),
        ]
        .into_iter()
        .enumerate()
        {
            let jet_mat = mat_ref(mats, key);
            add_mesh_part(
                &mut node,
                &format!("GeyserRing_{i}"),
                &mc.torus_12x6,
                &jet_mat,
                Vector3::new(0.0, 0.28 + i as f32 * 0.26, 0.0),
                Vector3::new(0.0, i as f32 * 0.5, 0.08 * (i as f32 - 1.0)),
                Vector3::splat(radius),
                false,
            );
        }
    } else {
        let mist_mat = mat_ref(mats, MaterialKey::PastelBlue);
        add_mesh_part(&mut node, "SyncedRing", &mc.torus_12x6, &mist_mat, Vector3::new(0.0, 0.18, 0.0), Vector3::ZERO, Vector3::new(0.45, 0.25, 0.45), false);
    }
    parent.add_child(&node);
}

#[allow(clippy::too_many_arguments)]
fn add_flamingo_row(
    parent: &mut Gd<Node3D>,
    name: &str,
    pos: Vector3,
    count: usize,
    wobble_rad: f32,
    conga_curve: bool,
    mats: &MaterialPalette,
    mc: &MeshCache,
) {
    let mut node = Node3D::new_alloc();
    node.set_name(name);
    node.set_position(pos);
    let vc_lit = mat_ref(mats, MaterialKey::VertexColorLit);
    for i in 0..count {
        let t = i as f32 - (count as f32 - 1.0) * 0.5;
        let offset = if conga_curve {
            Vector3::new(t * 0.72, 0.0, (i as f32 * 0.9).sin() * 0.42)
        } else {
            Vector3::new(0.0, 0.0, t * 0.85)
        };
        let rot = if wobble_rad > 0.0 {
            let sign = if i % 2 == 0 { 1.0 } else { -1.0 };
            Vector3::new(wobble_rad * 0.45 * sign, i as f32 * 0.42, wobble_rad * sign)
        } else {
            Vector3::ZERO
        };
        add_mesh_part(
            &mut node,
            &format!("Flamingo_{:02}", i + 1),
            &mc.prop_pink_flamingo,
            &vc_lit,
            offset,
            rot,
            Vector3::ONE,
            false,
        );
    }
    parent.add_child(&node);
}

fn build_specimen_cloche_display(
    pos: Vector3,
    mats: &MaterialPalette,
    mc: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("SpecimenCloche");
    root.set_position(pos);
    let cloche = build_story_accessory_node(
        "VelvetCloche",
        &build_velvet_cloche_buffer(),
        mats,
        false,
    );
    root.add_child(&cloche);
    let mut teacup = build_shiny_hero_visual(ShinyKind::CrackedTeacup, mats, mc);
    teacup.set_position(Vector3::new(0.0, 0.16, 0.0));
    root.add_child(&teacup);
    root
}

fn add_specimen_placard_and_clue(
    parent: &mut Gd<Node3D>,
    name: &str,
    pos: Vector3,
    clue_mark: ClueMarkVariant,
) {
    let mut node = Node3D::new_alloc();
    node.set_name(name);
    node.set_position(pos);
    add_decal_child(
        &mut node,
        "SpecimenZeroSign",
        Vector2::new(0.86, 0.42),
        ATLAS_UV_SPECIMEN_ZERO,
        Vector3::ZERO,
        Vector3::ZERO,
    );
    if let Err(err) = attach_clue_sticker_node(
        &mut node,
        "SpecimenClueSticker",
        clue_mark,
        Color::WHITE,
        Vector3::new(0.32, -0.14, 0.02),
        Vector3::new(0.0, 0.0, 0.12),
        0.20,
    ) {
        godot_error!("StoryWorldOverlay: failed to attach Specimen #0 clue sticker: {err}");
    }
    parent.add_child(&node);
}

#[allow(clippy::too_many_arguments)]
fn add_sign_post(
    parent: &mut Gd<Node3D>,
    name: &str,
    pos: Vector3,
    yaw_rad: f32,
    sign_size_m: Vector2,
    uv_rect: [f32; 4],
    mats: &MaterialPalette,
    mc: &MeshCache,
) {
    let mut node = Node3D::new_alloc();
    node.set_name(name);
    node.set_position(pos);
    node.set_rotation(Vector3::new(0.0, yaw_rad, 0.0));
    let steel_dark = mat_ref(mats, MaterialKey::SteelDark);
    let white = mat_ref(mats, MaterialKey::DrywallWhite);
    add_mesh_part(&mut node, "Post", &mc.cyl_8, &steel_dark, Vector3::new(0.0, 0.65, 0.0), Vector3::ZERO, Vector3::new(0.06, 1.30, 0.06), false);
    add_mesh_part(&mut node, "Backing", &mc.box_unit, &white, Vector3::new(0.0, 1.30, 0.0), Vector3::ZERO, Vector3::new(sign_size_m.x + 0.08, sign_size_m.y + 0.08, 0.05), false);
    add_decal_child(&mut node, "SignFace", sign_size_m, uv_rect, Vector3::new(0.0, 1.30, 0.032), Vector3::ZERO);
    parent.add_child(&node);
}

fn add_skate_banner(
    parent: &mut Gd<Node3D>,
    name: &str,
    pos: Vector3,
    color_key: MaterialKey,
    mats: &MaterialPalette,
    mc: &MeshCache,
) {
    let mut node = Node3D::new_alloc();
    node.set_name(name);
    node.set_position(pos);
    let pole_mat = mat_ref(mats, MaterialKey::SteelDark);
    let banner_mat = mat_ref(mats, color_key);
    add_mesh_part(&mut node, "Pole", &mc.cyl_8, &pole_mat, Vector3::new(0.0, 1.65, 0.0), Vector3::ZERO, Vector3::new(0.07, 3.30, 0.07), false);
    add_mesh_part(&mut node, "Pennant", &mc.box_unit, &banner_mat, Vector3::new(0.56, 2.75, 0.0), Vector3::new(0.0, 0.0, -0.06), Vector3::new(1.12, 0.68, 0.03), false);
    parent.add_child(&node);
}

fn build_ep2_skate_barricade(mats: &MaterialPalette, mc: &MeshCache) -> Gd<StaticBody3D> {
    let mut body = StaticBody3D::new_alloc();
    body.set_name(EP2_SKATE_BARRICADE_NAME);
    body.set_position(Vector3::new(
        SKATE_PARK_BARRICADE_LOCAL_M[0],
        SKATE_PARK_BARRICADE_LOCAL_M[1] + 0.90,
        SKATE_PARK_BARRICADE_LOCAL_M[2],
    ));
    body.set_collision_layer(COLLISION_LAYER_WORLD);
    body.set_collision_mask(COLLISION_LAYER_WORLD);

    let mut shape = BoxShape3D::new_gd();
    shape.set_size(Vector3::new(SKATE_PARK_BARRICADE_GAP_W_M, 1.8, 0.28));
    let mut cs = CollisionShape3D::new_alloc();
    cs.set_name("Collision");
    cs.set_shape(&shape);
    body.add_child(&cs);

    let mut body_n3d = body.clone().upcast::<Node3D>();
    let steel_dark = mat_ref(mats, MaterialKey::SteelDark);
    let white = mat_ref(mats, MaterialKey::DrywallWhite);
    let gold = mat_ref(mats, MaterialKey::AncientRelicGold);
    for (name, ry) in [("TopRail", 0.56_f32), ("MidRail", 0.0), ("LowRail", -0.56)] {
        add_mesh_part(&mut body_n3d, name, &mc.box_unit, &steel_dark, Vector3::new(0.0, ry, 0.0), Vector3::ZERO, Vector3::new(SKATE_PARK_BARRICADE_GAP_W_M, 0.14, 0.12), false);
    }
    add_mesh_part(&mut body_n3d, "TrimBar", &mc.box_unit, &white, Vector3::new(0.0, 0.28, 0.06), Vector3::ZERO, Vector3::new(SKATE_PARK_BARRICADE_GAP_W_M - 0.5, 0.12, 0.04), false);
    add_mesh_part(&mut body_n3d, "LockPlate", &mc.box_unit, &gold, Vector3::new(0.0, 0.0, 0.08), Vector3::ZERO, Vector3::new(0.42, 0.34, 0.05), false);
    add_decal_child(&mut body_n3d, "BarricadeSilenceSign", Vector2::new(1.35, 0.68), ATLAS_UV_SILENCE, Vector3::new(0.0, 0.28, 0.11), Vector3::ZERO);
    body
}

fn disable_shadows_recursive(node: &mut Gd<Node>) {
    if let Ok(mut mi) = node.clone().try_cast::<MeshInstance3D>() {
        mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    }
    let count = node.get_child_count();
    for i in 0..count {
        if let Some(mut child) = node.get_child(i) {
            disable_shadows_recursive(&mut child);
        }
    }
}

fn add_white_cube_cover(
    parent: &mut Gd<Node3D>,
    name: &str,
    pos: Vector3,
    mats: &MaterialPalette,
    mc: &MeshCache,
) {
    let mut node = Node3D::new_alloc();
    node.set_name(name);
    node.set_position(pos);
    let white = mat_ref(mats, MaterialKey::DrywallWhite);
    let trim = mat_ref(mats, MaterialKey::VelvetRed);
    add_mesh_part(&mut node, "Cube", &mc.box_unit, &white, Vector3::ZERO, Vector3::ZERO, Vector3::splat(0.70), false);
    add_mesh_part(&mut node, "Trim", &mc.box_unit, &trim, Vector3::new(0.32, 0.32, 0.32), Vector3::ZERO, Vector3::splat(0.08), false);
    parent.add_child(&node);
}

fn add_velvet_rope_marker(
    parent: &mut Gd<Node3D>,
    name: &str,
    pos: Vector3,
    mats: &MaterialPalette,
    mc: &MeshCache,
) {
    let mut node = Node3D::new_alloc();
    node.set_name(name);
    node.set_position(pos);
    let gold = mat_ref(mats, MaterialKey::AncientRelicGold);
    let red = mat_ref(mats, MaterialKey::VelvetRed);
    for px in [-0.65_f32, 0.65] {
        add_mesh_part(&mut node, "Post", &mc.cyl_8, &gold, Vector3::new(px, 0.44, 0.0), Vector3::ZERO, Vector3::new(0.08, 0.88, 0.08), false);
    }
    add_mesh_part(&mut node, "Rope", &mc.cyl_8, &red, Vector3::new(0.0, 0.72, 0.0), Vector3::new(0.0, 0.0, std::f32::consts::FRAC_PI_2), Vector3::new(0.06, 1.32, 0.06), false);
    parent.add_child(&node);
}

fn build_ep3_vault_grate(mats: &MaterialPalette, mc: &MeshCache) -> Gd<StaticBody3D> {
    let mut body = StaticBody3D::new_alloc();
    body.set_name(EP3_VAULT_GRATE_NAME);
    body.set_position(Vector3::new(
        MUSEUM_VAULT_GRATE_LOCAL_M[0],
        MUSEUM_VAULT_GRATE_LOCAL_M[1],
        MUSEUM_VAULT_GRATE_LOCAL_M[2],
    ));
    body.set_collision_layer(COLLISION_LAYER_WORLD);
    body.set_collision_mask(COLLISION_LAYER_WORLD);

    let mut shape = BoxShape3D::new_gd();
    shape.set_size(Vector3::new(2.36, 2.36, 0.24));
    let mut cs = CollisionShape3D::new_alloc();
    cs.set_name("Collision");
    cs.set_shape(&shape);
    body.add_child(&cs);

    let mut body_n3d = body.clone().upcast::<Node3D>();
    let vent_mat = mat_ref(mats, MaterialKey::VentMetal);
    let gold = mat_ref(mats, MaterialKey::AncientRelicGold);
    for (i, ry) in [-0.88_f32, -0.44, 0.0, 0.44, 0.88].into_iter().enumerate() {
        add_mesh_part(&mut body_n3d, &format!("Bar_{:02}", i + 1), &mc.box_unit, &vent_mat, Vector3::new(0.0, ry, 0.0), Vector3::ZERO, Vector3::new(2.26, 0.09, 0.12), false);
    }
    for (i, rx) in [-0.72_f32, 0.0, 0.72].into_iter().enumerate() {
        add_mesh_part(&mut body_n3d, &format!("Strut_{:02}", i + 1), &mc.box_unit, &vent_mat, Vector3::new(rx, 0.0, 0.0), Vector3::ZERO, Vector3::new(0.09, 2.26, 0.12), false);
    }
    add_mesh_part(&mut body_n3d, "LockBadge", &mc.box_unit, &gold, Vector3::new(0.0, 0.0, 0.10), Vector3::ZERO, Vector3::new(0.32, 0.28, 0.06), false);
    body
}

fn build_vault_photo_display(
    pos: Vector3,
    mats: &MaterialPalette,
    mc: &MeshCache,
    clue_mark: ClueMarkVariant,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("VaultPhotoDisplay");
    root.set_position(pos);
    let photo = build_shiny_hero_visual(ShinyKind::OldPhoto, mats, mc);
    let mut photo_base = photo.clone().upcast::<Node>();
    disable_shadows_recursive(&mut photo_base);
    root.add_child(&photo);
    if let Err(err) = attach_clue_sticker_node(
        &mut root,
        "PhotoClueSticker",
        clue_mark,
        Color::WHITE,
        Vector3::new(0.18, -0.14, 0.05),
        Vector3::new(0.0, 0.0, 0.10),
        0.18,
    ) {
        godot_error!("StoryWorldOverlay: failed to attach vault photo clue sticker: {err}");
    }
    root
}

fn add_glitter_banner(
    parent: &mut Gd<Node3D>,
    name: &str,
    pos: Vector3,
    rot: Vector3,
    mats: &MaterialPalette,
    mc: &MeshCache,
) {
    let mut node = Node3D::new_alloc();
    node.set_name(name);
    node.set_position(pos);
    node.set_rotation(rot);
    let yellow = mat_ref(mats, MaterialKey::PastelYellow);
    let coral = mat_ref(mats, MaterialKey::PastelCoral);
    let gold = mat_ref(mats, MaterialKey::AncientRelicGold);
    add_mesh_part(&mut node, "BannerBacking", &mc.box_unit, &yellow, Vector3::ZERO, Vector3::ZERO, Vector3::new(3.4, 0.65, 0.04), false);
    for (i, mx) in [-1.2_f32, -0.6, 0.0, 0.6, 1.2].into_iter().enumerate() {
        let key_mat = if i % 2 == 0 { &gold } else { &coral };
        add_mesh_part(&mut node, &format!("Macaroni_{:02}", i + 1), &mc.torus_12x6, key_mat, Vector3::new(mx, 0.0, 0.04), Vector3::new(std::f32::consts::FRAC_PI_2, 0.0, i as f32 * 0.4), Vector3::splat(0.14), false);
    }
    parent.add_child(&node);
}

fn add_tipped_cone_sculpture(
    parent: &mut Gd<Node3D>,
    name: &str,
    pos: Vector3,
    yaw_rad: f32,
    mats: &MaterialPalette,
    mc: &MeshCache,
) {
    let mut node = Node3D::new_alloc();
    node.set_name(name);
    node.set_position(pos);
    node.set_rotation(Vector3::new(0.0, yaw_rad, 0.0));
    let vc_lit = mat_ref(mats, MaterialKey::VertexColorLit);
    add_mesh_part(&mut node, "ConeBase", &mc.prop_puddle_cone, &vc_lit, Vector3::new(0.0, 0.0, 0.0), Vector3::new(0.14, 0.0, -0.22), Vector3::ONE, false);
    add_mesh_part(&mut node, "ConeTop", &mc.prop_puddle_cone, &vc_lit, Vector3::new(0.16, 0.56, 0.0), Vector3::new(-0.28, 0.5, 1.15), Vector3::splat(0.85), false);
    parent.add_child(&node);
}

fn add_string_lights(
    parent: &mut Gd<Node3D>,
    name: &str,
    pos: Vector3,
    span_m: f32,
    mats: &MaterialPalette,
    mc: &MeshCache,
) {
    let mut node = Node3D::new_alloc();
    node.set_name(name);
    node.set_position(pos);
    let wire = mat_ref(mats, MaterialKey::SteelDark);
    let palette = [
        MaterialKey::FlamingoPink,
        MaterialKey::PastelYellow,
        MaterialKey::CrystalCyan,
        MaterialKey::PastelMint,
    ];
    add_mesh_part(&mut node, "Cord", &mc.box_unit, &wire, Vector3::ZERO, Vector3::ZERO, Vector3::new(span_m, 0.03, 0.03), false);
    let bulb_count = ((span_m / 0.85).round() as usize).clamp(3, 12);
    for i in 0..bulb_count {
        let t = (i as f32 / (bulb_count - 1) as f32) - 0.5;
        let bx = t * span_m;
        let sag = -(1.0 - (t * 2.0).powi(2)) * 0.24;
        let bulb_mat = mat_ref(mats, palette[i % palette.len()]);
        add_mesh_part(&mut node, &format!("Bulb_{:02}", i + 1), &mc.sphere_12x6, &bulb_mat, Vector3::new(bx, sag - 0.06, 0.0), Vector3::ZERO, Vector3::splat(0.11), false);
    }
    parent.add_child(&node);
}

fn add_confetti_strip(
    parent: &mut Gd<Node3D>,
    name: &str,
    pos: Vector3,
    mats: &MaterialPalette,
    mc: &MeshCache,
) {
    let mut node = Node3D::new_alloc();
    node.set_name(name);
    node.set_position(pos);
    let palette = [
        MaterialKey::FlamingoPink,
        MaterialKey::PastelYellow,
        MaterialKey::CrystalCyan,
        MaterialKey::PastelCoral,
    ];
    for i in 0..8 {
        let x = -2.4 + (i as f32) * 0.68;
        let z = ((i as f32) * 1.1).sin() * 0.9;
        let mat = mat_ref(mats, palette[i % palette.len()]);
        add_mesh_part(&mut node, &format!("Strip_{:02}", i + 1), &mc.box_unit, &mat, Vector3::new(x, 0.015, z), Vector3::new(0.0, i as f32 * 0.55, 0.0), Vector3::new(0.32, 0.012, 0.14), false);
    }
    parent.add_child(&node);
}

fn add_station_switch_lever(
    parent: &mut Gd<Node3D>,
    name: &str,
    pos: Vector3,
    flipped: bool,
    mats: &MaterialPalette,
    mc: &MeshCache,
) {
    let mut node = Node3D::new_alloc();
    node.set_name(name);
    node.set_position(pos);
    let steel_dark = mat_ref(mats, MaterialKey::SteelDark);
    let handle_mat = mat_ref(
        mats,
        if flipped {
            MaterialKey::PastelMint
        } else {
            MaterialKey::HighwayOrange
        },
    );
    add_mesh_part(&mut node, "BaseBox", &mc.box_unit, &steel_dark, Vector3::new(0.0, 0.22, 0.0), Vector3::ZERO, Vector3::new(0.46, 0.44, 0.46), false);
    let tilt = if flipped { 0.96_f32 } else { 0.0 };
    let mut pivot = Node3D::new_alloc();
    pivot.set_name("LeverPivot");
    pivot.set_position(Vector3::new(0.0, 0.42, 0.0));
    pivot.set_rotation(Vector3::new(0.0, 0.0, tilt));
    add_mesh_part(&mut pivot, "Shaft", &mc.cyl_8, &steel_dark, Vector3::new(0.0, 0.48, 0.0), Vector3::ZERO, Vector3::new(0.08, 0.96, 0.08), false);
    add_mesh_part(&mut pivot, "Handle", &mc.sphere_12x6, &handle_mat, Vector3::new(0.0, 0.98, 0.0), Vector3::ZERO, Vector3::splat(0.22), false);
    node.add_child(&pivot);
    parent.add_child(&node);
}

fn add_lane_arrow(
    parent: &mut Gd<Node3D>,
    name: &str,
    pos: Vector3,
    mats: &MaterialPalette,
    mc: &MeshCache,
) {
    let mut node = Node3D::new_alloc();
    node.set_name(name);
    node.set_position(pos);
    let paint = mat_ref(mats, MaterialKey::RoadEdgeWhite);
    add_mesh_part(&mut node, "Stem", &mc.box_unit, &paint, Vector3::new(0.0, 0.012, 0.18), Vector3::ZERO, Vector3::new(0.22, 0.016, 0.72), false);
    add_mesh_part(&mut node, "HeadL", &mc.box_unit, &paint, Vector3::new(-0.18, 0.012, -0.22), Vector3::new(0.0, 0.65, 0.0), Vector3::new(0.18, 0.016, 0.48), false);
    add_mesh_part(&mut node, "HeadR", &mc.box_unit, &paint, Vector3::new(0.18, 0.012, -0.22), Vector3::new(0.0, -0.65, 0.0), Vector3::new(0.18, 0.016, 0.48), false);
    parent.add_child(&node);
}

fn add_neat_suitcase_stack(
    parent: &mut Gd<Node3D>,
    name: &str,
    pos: Vector3,
    mats: &MaterialPalette,
    mc: &MeshCache,
) {
    let mut node = Node3D::new_alloc();
    node.set_name(name);
    node.set_position(pos);
    let navy = mat_ref(mats, MaterialKey::CaptainNavy);
    let steel = mat_ref(mats, MaterialKey::SteelDark);
    let trim = mat_ref(mats, MaterialKey::AncientRelicGold);
    add_mesh_part(&mut node, "CaseBottom", &mc.box_unit, &navy, Vector3::new(0.0, 0.18, 0.0), Vector3::ZERO, Vector3::new(0.84, 0.36, 0.56), false);
    add_mesh_part(&mut node, "CaseTop", &mc.box_unit, &steel, Vector3::new(0.0, 0.50, 0.0), Vector3::ZERO, Vector3::new(0.68, 0.28, 0.46), false);
    add_mesh_part(&mut node, "HandleTrim", &mc.box_unit, &trim, Vector3::new(0.0, 0.67, 0.0), Vector3::ZERO, Vector3::new(0.24, 0.06, 0.08), false);
    parent.add_child(&node);
}

fn build_ep4_turnstile_barrier(mats: &MaterialPalette, mc: &MeshCache) -> Gd<StaticBody3D> {
    let mut body = StaticBody3D::new_alloc();
    body.set_name(EP4_TURNSTILE_BARRIER_NAME);
    body.set_position(Vector3::new(
        METRO_TURNSTILE_LOCAL_M[0],
        METRO_TURNSTILE_LOCAL_M[1] + 0.72,
        METRO_TURNSTILE_LOCAL_M[2],
    ));
    body.set_collision_layer(COLLISION_LAYER_WORLD);
    body.set_collision_mask(COLLISION_LAYER_WORLD);

    let mut shape = BoxShape3D::new_gd();
    shape.set_size(Vector3::new(4.8, 1.44, 0.28));
    let mut cs = CollisionShape3D::new_alloc();
    cs.set_name("Collision");
    cs.set_shape(&shape);
    body.add_child(&cs);

    let mut body_n3d = body.clone().upcast::<Node3D>();
    let orange = mat_ref(mats, MaterialKey::HighwayOrange);
    let steel = mat_ref(mats, MaterialKey::SteelDark);
    for (i, lx) in [-1.6_f32, 0.0, 1.6].into_iter().enumerate() {
        add_mesh_part(&mut body_n3d, &format!("GateArm_{:02}", i + 1), &mc.box_unit, &orange, Vector3::new(lx, 0.08, 0.0), Vector3::ZERO, Vector3::new(1.32, 0.14, 0.10), false);
    }
    add_mesh_part(&mut body_n3d, "LockBeam", &mc.box_unit, &steel, Vector3::new(0.0, -0.34, 0.0), Vector3::ZERO, Vector3::new(4.65, 0.10, 0.12), false);
    add_decal_child(&mut body_n3d, "TurnstilePausedSign", Vector2::new(1.25, 0.62), ATLAS_UV_PAUSED, Vector3::new(0.0, 0.30, 0.15), Vector3::ZERO);
    body
}

fn build_ep4_trophy_lock(mats: &MaterialPalette, mc: &MeshCache) -> Gd<StaticBody3D> {
    let mut body = StaticBody3D::new_alloc();
    body.set_name(EP4_TROPHY_LOCK_NAME);
    body.set_position(Vector3::new(
        DOME_ATRIUM_LOCK_LOCAL_M[0],
        DOME_ATRIUM_LOCK_LOCAL_M[1],
        DOME_ATRIUM_LOCK_LOCAL_M[2],
    ));
    body.set_collision_layer(COLLISION_LAYER_WORLD);
    body.set_collision_mask(COLLISION_LAYER_WORLD);

    let mut shape = BoxShape3D::new_gd();
    shape.set_size(Vector3::new(2.24, 2.50, 2.24));
    let mut cs = CollisionShape3D::new_alloc();
    cs.set_name("Collision");
    cs.set_shape(&shape);
    body.add_child(&cs);

    let mut body_n3d = body.clone().upcast::<Node3D>();
    let glass = mat_ref(mats, MaterialKey::GlassCyan);
    let gold = mat_ref(mats, MaterialKey::AncientRelicGold);
    for (name, pos, scale) in [
        ("PaneN", Vector3::new(0.0, 0.0, -1.10), Vector3::new(2.14, 2.38, 0.05)),
        ("PaneS", Vector3::new(0.0, 0.0, 1.10), Vector3::new(2.14, 2.38, 0.05)),
        ("PaneW", Vector3::new(-1.10, 0.0, 0.0), Vector3::new(0.05, 2.38, 2.14)),
        ("PaneE", Vector3::new(1.10, 0.0, 0.0), Vector3::new(0.05, 2.38, 2.14)),
    ] {
        add_mesh_part(&mut body_n3d, name, &mc.box_unit, &glass, pos, Vector3::ZERO, scale, false);
    }
    add_mesh_part(&mut body_n3d, "LockSeal", &mc.box_unit, &gold, Vector3::new(0.0, 0.0, 1.14), Vector3::ZERO, Vector3::new(0.36, 0.32, 0.06), false);
    body
}

fn build_dome_trophy_display(
    pos: Vector3,
    mats: &MaterialPalette,
    mc: &MeshCache,
    clue_mark: ClueMarkVariant,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("TrophyHeroDisplay");
    root.set_position(pos);
    let trophy = build_shiny_hero_visual(ShinyKind::GlowingKidsTrophy, mats, mc);
    let mut trophy_base = trophy.clone().upcast::<Node>();
    disable_shadows_recursive(&mut trophy_base);
    root.add_child(&trophy);
    if let Err(err) = attach_clue_sticker_node(
        &mut root,
        "TrophyClueSticker",
        clue_mark,
        Color::WHITE,
        Vector3::new(0.22, -0.14, 0.16),
        Vector3::new(0.0, 0.0, 0.10),
        0.18,
    ) {
        godot_error!("StoryWorldOverlay: failed to attach trophy clue sticker: {err}");
    }
    root
}

fn populate_frosted_shutters_ring(shutters: &mut Gd<Node3D>) {
    let panel_count = 8_usize;
    let ring_r_m = 22.25_f32;
    let panel_y_m = 8.40_f32;
    let panel_size = Vector2::new(15.5, 9.5);
    let mat = match make_story_decal_material_with_frost(ATLAS_UV_SILENCE, 1.0) {
        Ok(m) => m,
        Err(err) => {
            godot_error!("StoryWorldOverlay: failed to build frosted shutter material: {err}");
            return;
        }
    };
    let mut quad = QuadMesh::new_gd();
    quad.set_size(panel_size);
    for i in 0..panel_count {
        let ang = (i as f32 / panel_count as f32) * std::f32::consts::TAU;
        let mut mi = MeshInstance3D::new_alloc();
        mi.set_name(&format!("FrostedShutter_{:02}", i + 1));
        mi.set_mesh(&quad);
        mi.set_material_override(&mat);
        mi.set_position(Vector3::new(ang.cos() * ring_r_m, panel_y_m, ang.sin() * ring_r_m));
        // QuadMesh faces +Z; rotate so normal points radially outward from dome center.
        mi.set_rotation(Vector3::new(0.0, std::f32::consts::FRAC_PI_2 - ang, 0.0));
        mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
        mi.set_visibility_range_end(0.0);
        shutters.add_child(&mi);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_33_landmarks_map_to_expected_episode_counts() {
        let mut counts = [0_usize; EPISODE_COUNT];
        for lm in LandmarkId::ALL {
            counts[episode_for_landmark(lm).index()] += 1;
        }
        assert_eq!(counts, [12, 7, 9, 5]);
        assert_eq!(counts.iter().sum::<usize>(), LandmarkId::COUNT);
    }

    #[test]
    fn overlay_mood_state_toggles_are_idempotent_and_exact() {
        let mut st = OverlayMoodState::new(&[BiomeMood::Order; EPISODE_COUNT]);
        assert_eq!(
            st.stats(true, 33),
            StoryOverlayStats {
                mounted: true,
                landmark_groups: 33,
                order_active_count: 33,
                madness_active_count: 0,
            }
        );

        // No-op when mood unchanged.
        assert_eq!(st.set_landmark_mood(LandmarkId::FireLookout, BiomeMood::Order), None);

        // Flip Ep 1 landmarks to Madness.
        for lm in LandmarkId::ALL {
            if episode_for_landmark(lm) == EpisodeId::Ep1 {
                assert_eq!(
                    st.set_landmark_mood(lm, BiomeMood::Madness),
                    Some((false, true))
                );
            }
        }
        assert_eq!(st.stats(true, 33).order_active_count, 21);
        assert_eq!(st.stats(true, 33).madness_active_count, 12);

        // Flipping Madness -> Celebration keeps MadnessGroup active and updates mood.
        assert_eq!(
            st.set_landmark_mood(LandmarkId::FireLookout, BiomeMood::Celebration),
            Some((false, true))
        );
        assert_eq!(st.mood_for(LandmarkId::FireLookout), BiomeMood::Celebration);
        assert_eq!(st.stats(true, 33).order_active_count, 21);
        assert_eq!(st.stats(true, 33).madness_active_count, 12);
        // Repeating Celebration is idempotent.
        assert_eq!(
            st.set_landmark_mood(LandmarkId::FireLookout, BiomeMood::Celebration),
            None
        );
    }

    #[test]
    fn ep1_landmarks_count_and_lookout_points_math_match_spec() {
        assert_eq!(EP1_LANDMARKS.len(), 12);
        for lm in EP1_LANDMARKS {
            assert_eq!(episode_for_landmark(lm), EpisodeId::Ep1);
        }

        let map = IslandMap::new();
        let pts = compute_ep1_lookout_points(&map);
        let spec = LandmarkId::FireLookout.spec();
        let origin = Vector3::new(spec.x, map.height(spec.x, spec.z), spec.z);
        let expected_foghorn = local_to_world(
            origin,
            spec.yaw,
            Vector3::new(
                FIRE_LOOKOUT_FOGHORN_SOCKET_LOCAL_M[0],
                FIRE_LOOKOUT_FOGHORN_SOCKET_LOCAL_M[1],
                FIRE_LOOKOUT_FOGHORN_SOCKET_LOCAL_M[2],
            ),
        );
        let expected_gate = local_to_world(
            origin,
            spec.yaw,
            Vector3::new(
                FIRE_LOOKOUT_DOG_GATE_LOCAL_M[0],
                FIRE_LOOKOUT_DOG_GATE_LOCAL_M[1],
                FIRE_LOOKOUT_DOG_GATE_LOCAL_M[2],
            ),
        );
        assert!((pts.foghorn_pos - expected_foghorn).length() < 1e-4);
        assert!((pts.gate_pos - expected_gate).length() < 1e-4);
        assert!(pts.ladle_pos.y > origin.y + 11.0);
        assert!(pts.foghorn_pos.y > origin.y + 11.5);
        assert!((pts.ranger_pos - pts.gate_pos).length() < 4.5);
        assert!((pts.dog_start_pos - pts.gate_pos).length() > 4.5);
    }

    #[test]
    fn ep2_landmarks_count_and_perfection_points_math_match_spec() {
        assert_eq!(EP2_LANDMARKS.len(), 7);
        for lm in EP2_LANDMARKS {
            assert_eq!(episode_for_landmark(lm), EpisodeId::Ep2);
        }

        let map = IslandMap::new();
        let pts = compute_ep2_perfection_points(&map);
        let cul = LandmarkId::CulDeSacsPools.spec();
        let cul_origin = Vector3::new(cul.x, map.height(cul.x, cul.z), cul.z);
        let expected_stage = local_to_world(
            cul_origin,
            cul.yaw,
            Vector3::new(
                CULDESAC_STAGE_LOCAL_M[0],
                CULDESAC_STAGE_LOCAL_M[1],
                CULDESAC_STAGE_LOCAL_M[2],
            ),
        );
        let expected_cloche = local_to_world(
            cul_origin,
            cul.yaw,
            Vector3::new(
                CULDESAC_CLOCHE_LOCAL_M[0],
                CULDESAC_CLOCHE_LOCAL_M[1],
                CULDESAC_CLOCHE_LOCAL_M[2],
            ),
        );
        let expected_decibel = local_to_world(
            cul_origin,
            cul.yaw,
            Vector3::new(
                CULDESAC_DECIBEL_LOCAL_M[0],
                CULDESAC_DECIBEL_LOCAL_M[1],
                CULDESAC_DECIBEL_LOCAL_M[2],
            ),
        );
        let expected_hoa = local_to_world(
            cul_origin,
            cul.yaw,
            Vector3::new(
                CULDESAC_HOA_LOCAL_M[0],
                CULDESAC_HOA_LOCAL_M[1],
                CULDESAC_HOA_LOCAL_M[2],
            ),
        );
        let sk = LandmarkId::SuburbanSkatePark.spec();
        let sk_origin = Vector3::new(sk.x, map.height(sk.x, sk.z), sk.z);
        let expected_barricade = local_to_world(
            sk_origin,
            sk.yaw,
            Vector3::new(
                SKATE_PARK_BARRICADE_LOCAL_M[0],
                SKATE_PARK_BARRICADE_LOCAL_M[1],
                SKATE_PARK_BARRICADE_LOCAL_M[2],
            ),
        );
        let expected_kid = local_to_world(
            sk_origin,
            sk.yaw,
            Vector3::new(
                SKATE_PARK_KID_LOCAL_M[0],
                SKATE_PARK_KID_LOCAL_M[1],
                SKATE_PARK_KID_LOCAL_M[2],
            ),
        );

        assert!((pts.stage_pos - expected_stage).length() < 1e-4);
        assert!((pts.cloche_pos - expected_cloche).length() < 1e-4);
        assert!((pts.decibel_pos - expected_decibel).length() < 1e-4);
        assert!((pts.hoa_pos - expected_hoa).length() < 1e-4);
        assert!((pts.barricade_pos - expected_barricade).length() < 1e-4);
        assert!((pts.kid_pos - expected_kid).length() < 1e-4);
        assert!(pts.cloche_pos.y > pts.stage_pos.y + 1.0);
        assert!((pts.hoa_pos - pts.stage_pos).length() < 5.0);
        assert!((pts.kid_pos - pts.barricade_pos).length() < 5.0);
    }

    #[test]
    fn ep3_landmarks_count_and_museum_points_math_match_spec() {
        assert_eq!(EP3_LANDMARKS.len(), 9);
        for lm in EP3_LANDMARKS {
            assert_eq!(episode_for_landmark(lm), EpisodeId::Ep3);
        }

        let map = IslandMap::new();
        let pts = compute_ep3_museum_points(&map);
        let spec = LandmarkId::CityArtMuseum.spec();
        assert!((pts.yaw - spec.yaw).abs() < 1e-6);
        assert!(pts.origin.is_finite());

        let expected_vent = local_to_world(
            pts.origin,
            spec.yaw,
            Vector3::new(
                MUSEUM_EAST_VENT_LOCAL_M[0],
                MUSEUM_EAST_VENT_LOCAL_M[1],
                MUSEUM_EAST_VENT_LOCAL_M[2],
            ),
        );
        let expected_vault = local_to_world(
            pts.origin,
            spec.yaw,
            Vector3::new(
                MUSEUM_VAULT_LOCAL_M[0],
                MUSEUM_VAULT_LOCAL_M[1],
                MUSEUM_VAULT_LOCAL_M[2],
            ),
        );
        let expected_photo = local_to_world(
            pts.origin,
            spec.yaw,
            Vector3::new(
                MUSEUM_PHOTO_LOCAL_M[0],
                MUSEUM_PHOTO_LOCAL_M[1],
                MUSEUM_PHOTO_LOCAL_M[2],
            ),
        );
        assert!((pts.vent_entry_pos - expected_vent).length() < 1e-4);
        assert!((pts.vault_pos - expected_vault).length() < 1e-4);
        assert!((pts.photo_pos - expected_photo).length() < 1e-4);
        assert!(pts.curator_pos.is_finite());
        assert!(pts.lobby_bots_center.is_finite());
        assert!(pts.vent_entry_pos.distance_to(pts.vault_pos) > 10.0);
        assert!(pts.vault_grate_pos.distance_to(pts.vault_pos) > 1.5);
        assert!(pts.curator_pos.distance_to(pts.lobby_bots_center) > 5.0);
        assert!(pts.pedestal_positions[0].distance_to(pts.pedestal_positions[1]) > 2.0);
        assert!(pts.pedestal_positions[1].distance_to(pts.pedestal_positions[2]) > 2.0);
    }

    #[test]
    fn ep4_landmarks_count_and_megalopolis_points_math_match_spec() {
        assert_eq!(EP4_LANDMARKS.len(), 5);
        for lm in EP4_LANDMARKS {
            assert_eq!(episode_for_landmark(lm), EpisodeId::Ep4);
        }

        let map = IslandMap::new();
        let pts = compute_ep4_megalopolis_points(&map);

        let dome = LandmarkId::ObservationDome.spec();
        assert!((pts.dome_yaw - dome.yaw).abs() < 1e-6);
        let expected_trophy = local_to_world(
            pts.dome_origin,
            dome.yaw,
            Vector3::new(
                DOME_TROPHY_LOCAL_M[0],
                DOME_TROPHY_LOCAL_M[1],
                DOME_TROPHY_LOCAL_M[2],
            ),
        );
        let expected_lock = local_to_world(
            pts.dome_origin,
            dome.yaw,
            Vector3::new(
                DOME_ATRIUM_LOCK_LOCAL_M[0],
                DOME_ATRIUM_LOCK_LOCAL_M[1],
                DOME_ATRIUM_LOCK_LOCAL_M[2],
            ),
        );
        assert!((pts.trophy_pos - expected_trophy).length() < 1e-4);
        assert!((pts.atrium_lock_pos - expected_lock).length() < 1e-4);

        let metro = LandmarkId::MetroSkybridgePlaza.spec();
        assert!((pts.metro_yaw - metro.yaw).abs() < 1e-6);
        let expected_turnstile = local_to_world(
            pts.metro_origin,
            metro.yaw,
            Vector3::new(
                METRO_TURNSTILE_LOCAL_M[0],
                METRO_TURNSTILE_LOCAL_M[1],
                METRO_TURNSTILE_LOCAL_M[2],
            ),
        );
        assert!((pts.turnstile_pos - expected_turnstile).length() < 1e-4);

        let lh = LandmarkId::CoastalLighthouse.spec();
        assert!((pts.lighthouse_yaw - lh.yaw).abs() < 1e-6);
        assert!(pts.lighthouse_origin.is_finite());

        let mega_stations: Vec<_> = map
            .stations
            .iter()
            .filter(|st| st.loop_id == RailLoopId::MegalopolisLoop)
            .collect();
        assert_eq!(mega_stations.len(), 4);
        for (i, st) in mega_stations.iter().enumerate() {
            let expected = Vector3::new(st.plat_x, map.height(st.plat_x, st.plat_z), st.plat_z);
            assert!((pts.station_switch_positions[i] - expected).length() < 1e-4);
            assert!(pts.station_switch_positions[i].is_finite());
        }
    }

    #[test]
    fn celebration_mood_switches_all_33_landmarks_to_madness_active() {
        let st = OverlayMoodState::new(&[BiomeMood::Celebration; EPISODE_COUNT]);
        let stats = st.stats(true, LandmarkId::COUNT);
        assert_eq!(stats.order_active_count, 0);
        assert_eq!(stats.madness_active_count, LandmarkId::COUNT);
        for lm in LandmarkId::ALL {
            assert_eq!(st.mood_for(lm), BiomeMood::Celebration);
        }

        // Verify transitioning from mixed Order/Madness to all-Celebration yields exact counts.
        let mut mixed = OverlayMoodState::new(&[
            BiomeMood::Order,
            BiomeMood::Madness,
            BiomeMood::Order,
            BiomeMood::Order,
        ]);
        for lm in LandmarkId::ALL {
            let _ = mixed.set_landmark_mood(lm, BiomeMood::Celebration);
        }
        let after = mixed.stats(true, LandmarkId::COUNT);
        assert_eq!(after.order_active_count, 0);
        assert_eq!(after.madness_active_count, LandmarkId::COUNT);
    }

    #[test]
    fn pa_speakers_contain_23_physical_poles_with_finite_coords() {
        let physical: Vec<_> = PA_SPEAKERS.iter().filter(|s| !s.is_global_only).collect();
        let global: Vec<_> = PA_SPEAKERS.iter().filter(|s| s.is_global_only).collect();
        assert_eq!(physical.len(), 23);
        assert_eq!(global.len(), 1);
        for s in physical {
            assert!(s.pos_m.iter().all(|v| v.is_finite()), "non-finite PA speaker {}", s.id);
        }
    }
}
