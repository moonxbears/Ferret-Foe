//! Player ferret controller, articulated rig, wearable gear loadout, and orbit camera.

pub mod camera;
pub mod camera_director;
pub mod ferret;
pub mod gear;

pub use camera::OrbitCamera;
pub use camera_director::{CameraBeatRequest, CameraDirector, DirectorMode};
pub use ferret::FerretAgent;
pub use gear::{
    AbilityActivation, AbilityEffectKind, AbilityPreviewSim, AbilityRuntimeState,
    AbilityTickOutcome, GEAR_CATALOG, GearKind, GearLoadout, GearSlot, GearSpec, GearVisualSet,
    PreviewBurst, PreviewDummyPose, PreviewFrame, PreviewPropPose, PreviewVfxState,
};
