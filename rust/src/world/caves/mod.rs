//! Authored secret caves, hidden areas, deterministic interior/exterior geometry plans,
//! scene baker, and runtime streaming bridge.
//!
//! Splits secret site responsibilities cleanly across:
//! - [`registry`]: canonical 12-site registry (6 multi-chamber `CaveSystem`s + 6 `SecretArea`s) covering all 7 land districts (Godot-free).
//! - [`geometry`]: deterministic seeded exterior massif/arch and multi-chamber interior geometry blueprints (Godot-free).
//! - [`builder`]: thin GDExtension scene baker writing exterior & streamable interior `.tscn` scenes.
//! - [`streamer`]: pure-Rust hysteresis policy + thin GDExtension `CaveStreamer` bridge.

pub mod builder;
pub mod geometry;
pub mod registry;
pub mod streamer;

pub use builder::{
    CAVE_INTERIORS_DIR_RES, CAVES_ASSETS_DIR_RES, CAVES_SCENES_DIR_RES, bake_all_cave_scenes,
    cave_interior_scene_path, cave_scene_path, map_cave_material,
};
pub use geometry::{
    CAVE_SYSTEM_DISCOVERY_OFFSET_LOCAL, CAVE_SYSTEM_FAST_TRAVEL_OFFSET_LOCAL,
    CAVE_SYSTEM_RELIC_OFFSET_LOCAL, CaveBoxPart, CaveCylPart, CaveExteriorPlan, CaveGagKind,
    CaveGagSpec, CaveInteriorPlan, CaveLightSpec, CaveMaterial, CavePropSpec,
    SECRET_AREA_DISCOVERY_OFFSET_LOCAL, SECRET_AREA_FAST_TRAVEL_OFFSET_LOCAL,
    SECRET_AREA_RELIC_OFFSET_LOCAL, generate_cave_exterior, generate_cave_interior,
};
pub use registry::{
    CAVE_SYSTEM_COUNT, CaveTheme, SECRET_AREA_COUNT, SECRET_SITE_COUNT, SECRET_SITES,
    SecretSiteId, SecretSiteKind, SecretSiteSpec, local_to_world_arr,
};
pub use streamer::{
    CAVE_LOAD_RADIUS_M, CAVE_UNLOAD_RADIUS_M, CaveActivation, CaveRecord, CaveStreamEvent,
    CaveStreamPlan, CaveStreamStats, CaveStreamer, CaveStreamingPolicy, MAX_ACTIVE_CAVE_LIGHTS,
    MAX_ACTIVE_CAVES, MAX_CAVE_LOADS_PER_TICK,
};
