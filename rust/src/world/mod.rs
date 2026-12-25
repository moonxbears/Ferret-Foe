//! Master island geography, landmark catalog, materials, mesh caches/batchers, terrain chunking, and dynamic world streaming.

pub mod builders;
pub mod island_map;
pub mod landmarks;
pub mod materials;
pub mod mesh_batch;
pub mod mesh_cache;
pub mod streamer;
pub mod terrain_chunk;

pub use island_map::{BridgeSpec, District, IslandMap, RailLoopId, RailTiePlacement, WaterBodyKind};
pub use landmarks::{LANDMARKS, LandmarkId, LandmarkSpec};
pub use materials::MaterialPalette;
pub use mesh_batch::StaticMeshBatcher;
pub use mesh_cache::MeshCache;
pub use streamer::WorldStreamer;
