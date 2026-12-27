//! Game orchestration, activities, scoring, procedural audio, canonical UI theme, HUD,
//! activity journal, wearables wardrobe studio, and active wearable ability execution.

pub mod activities;
pub mod activity_journal;
pub mod app;
pub mod audio;
pub mod controls_menu;
pub mod gear_actions;
pub mod gear_gizmos_pack2;
pub mod gear_gizmos_pack3a;
pub mod gear_gizmos_pack3b;
pub mod gear_gizmos_pack4a;
pub mod gear_gizmos_pack4b;
pub mod gear_projectiles;
pub mod hud;
pub mod input;
pub mod manager;
pub mod music;
pub mod pa_system;
pub mod story;
pub mod ui_art;
pub mod ui_theme;
pub mod vfx_particles;
pub mod vfx_shaders;
pub mod wardrobe;

pub use activities::{
    ActivityTracker, CHALLENGE_COUNT, ChallengeGoalKind, ChallengeSpec, GOLDEN_TROPHY_COUNT,
    RACE_COUNT, STUNT_RING_COUNT, TASK_COUNT, WorldActivitiesLayout, compute_world_activities,
};
pub use activity_journal::{ActivityJournal, JournalAction};
pub use app::FrizzyFoeGame;
pub use audio::{AudioBank, SfxKind};
pub use controls_menu::{ControlsMenu, ControlsMenuAction};
pub use gear_actions::AbilityWorldVfx;
pub use hud::HudController;
pub use manager::ChaosManager;
pub use music::MusicController;
pub use pa_system::PaSystem;
pub use story::{StoryCliOpts, StoryRuntime};
pub use vfx_particles::{ParticleStyle, WorldVfxJuice};
pub use vfx_shaders::VfxShaderPalette;
pub use wardrobe::{WardrobeAction, WardrobeOverlay};
