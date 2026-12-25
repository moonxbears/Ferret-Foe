//! Physics-driven interactive props, articulated ragdoll NPCs, and rideable vehicles.

pub mod props;
pub mod ragdoll_npc;
pub mod vehicles;

pub use props::{ImpactEvent, PropWorld};
pub use ragdoll_npc::NpcWorld;
pub use vehicles::{VehicleKind, VehicleWorld};
