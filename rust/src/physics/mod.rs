//! Physics-driven interactive props, articulated ragdoll NPCs, stylized people meshes, and rideable vehicles.

pub mod cleaning_bot;
pub mod dog;
pub mod godot_math;
pub mod people;
pub mod props;
pub mod ragdoll_npc;
pub mod time_freeze;
pub mod tuning;
pub mod vehicles;

pub use cleaning_bot::{CleaningBotClip, CleaningBotPool};
pub use dog::{DogAnimClip, StrayDogController};
pub use people::{PersonKind, PersonMaterialSet};
pub use props::{ImpactEvent, PropWorld};
pub use ragdoll_npc::NpcWorld;
pub use time_freeze::{
    DeferredNpcHit, DeferredPropImpulse, DeferredTimeStopQueue, TimeControlMode,
    gravity_scale_for_time_dilation, sanitize_time_scale, scale_velocity_for_time_dilation,
};
pub use vehicles::materials::VehicleMaterialSet;
pub use vehicles::{RoadVehicleKind, VehicleKind, VehicleWorld};
