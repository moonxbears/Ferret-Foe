//! Master island geography, landmark catalog, materials, mesh caches/batchers, activity visuals, static baker, and scene controller.

pub mod activity_nodes;
pub mod ambient_crowds;
pub mod baker;
pub mod builders;
pub mod buildings;
pub mod catalog;
pub mod caves;
pub mod climax_dome;
pub mod districts;
pub mod dressing;
pub mod foliage_meshes;
pub mod grass_field;
pub mod grass_maps;
pub mod interiors;
pub mod landmarks;
pub mod macro_filler_meshes;
pub mod main_hoard_den;
pub mod map;
pub mod materials;
pub mod mesh_batch;
pub mod mesh_cache;
pub mod pedestrian_paths;
#[cfg(test)]
mod placement_audit;
pub mod procedural_textures;
pub mod rail_mesh;
pub mod river_bridge_mesh;
pub mod river_mesh;
pub mod road_graph;
pub mod road_mesh;
pub mod scene_batcher;
pub mod story_decals;
pub mod story_meshes;
pub mod story_overlay;
pub mod streamer;
pub mod terrain_chunk;
pub mod underwater;

pub use climax_dome::{CLIMAX_SHARD_POOL_CAP, ClimaxDomeController};
pub use landmarks::{LANDMARKS, LandmarkId, LandmarkSpec};
pub use main_hoard_den::{MAIN_HOARD_DEN_XZ_M, MainHoardDenController};
pub use map::{
    BridgeSpec, CHUNK_SIZE, CulDeSacBulb, CulDeSacLot, District, IslandMap, MEGA_GRID_ANGLE_RAD,
    MEGA_GRID_PERIOD_M, RailLoopId, RailStation, RailTiePlacement, SEA_LEVEL, ShoreKind,
    TERRAIN_CHUNK_SIZE_M, URBAN_GRID_ANGLE_RAD, URBAN_GRID_PERIOD_M, WORLD_D, WORLD_HALF_D,
    WORLD_HALF_W, WORLD_W, WaterBodyKind,
};
pub use materials::MaterialPalette;
pub use mesh_cache::MeshCache;
pub use streamer::{LandmarkActivation, StreamEvent, WorldStreamer};
pub use underwater::UnderwaterController;
