//! Player ferret controller, articulated rig, wearable gear loadout, and orbit camera.

pub mod camera;
pub mod ferret;
pub mod gear;

pub use camera::OrbitCamera;
pub use ferret::FerretAgent;
pub use gear::{GearKind, GearLoadout, GearSlot};
