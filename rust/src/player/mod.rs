//! Player ferret controller, articulated rig, wearable gear loadout, and orbit camera.

pub mod camera;
pub mod camera_director;
pub mod ferret;
pub mod gear;
pub mod remote_ferret;

pub use camera::OrbitCamera;
pub use camera_director::{CameraBeatRequest, CameraDirector, DirectorMode};
pub use ferret::FerretAgent;
pub use gear::{
    AbilityActivation, AbilityEffectKind, AbilityPreviewSim, AbilityRuntimeState,
    AbilityTickOutcome, GEAR_CATALOG, GearKind, GearLoadout, GearSlot, GearSpec, GearVisualSet,
    PreviewBurst, PreviewDummyPose, PreviewFrame, PreviewPropPose, PreviewVfxState,
};
pub use remote_ferret::{
    REMOTE_FLAG_AIR_FLIPPED, REMOTE_FLAG_CROUCHING, REMOTE_FLAG_GLIDER, REMOTE_FLAG_GRABBING,
    REMOTE_FLAG_HAS_SKATES, REMOTE_FLAG_IN_WATER, REMOTE_FLAG_JETPACK, REMOTE_FLAG_MOUNTED,
    REMOTE_FLAG_ON_FLOOR, REMOTE_FLAG_RAGDOLL, REMOTE_FLAG_SLIDING, REMOTE_FLAG_SPRINTING,
    REMOTE_FLAG_UNDERWATER, REMOTE_GEAR_EMPTY, RemoteFerretManager, RemoteFerretSample,
};
