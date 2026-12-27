//! Game orchestration, activities, scoring, procedural audio, canonical UI theme, HUD,
//! activity journal, wearables wardrobe studio, and active wearable ability execution.

pub mod activities;
pub mod activity_journal;
pub mod app;
pub mod audio;
pub mod controls_menu;
pub mod elevator_ui;
pub mod gear_actions;
pub mod gear_gizmos_pack2;
pub mod gear_gizmos_pack3a;
pub mod gear_gizmos_pack3b;
pub mod gear_gizmos_pack4a;
pub mod gear_gizmos_pack4b;
pub mod gear_projectiles;
pub mod graphics_quality;
pub mod hud;
pub mod input;
pub mod manager;
pub mod menus;
pub mod mobile_lifecycle;
pub mod music;
pub mod pa_system;
pub mod prewarm;
pub mod save;
pub mod settings;
pub mod story;
pub mod touch_controls;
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
pub use elevator_ui::{ElevatorFloorPicker, ElevatorPickerAction};
pub use gear_actions::AbilityWorldVfx;
pub use graphics_quality::{
    GraphicsQualityProfile, apply_graphics_quality_profile, has_live_gpu_display,
};
pub use hud::{HUD_MAX_REMOTE_FRIENDS, HudController, HudRemoteFriend};
pub use manager::ChaosManager;
pub use menus::{
    EscapeMenuItem, GameMenuController, GameMenuScreen, LanLobbyEntry, MP_ACCENT_RGB,
    MainMenuItem, MenuCommand, MenuReturnTarget, MultiplayerAction, MultiplayerMenuSnapshot,
    MultiplayerRosterEntry, MultiplayerSessionStatus, PauseStatusInfo, SaveLoadMode,
    should_start_on_main_menu,
};
pub use mobile_lifecycle::{
    MobileLifecycleEvents, MobileLifecycleListener, mount_mobile_lifecycle_listener,
    take_mobile_lifecycle_events,
};
pub use music::MusicController;
pub use pa_system::PaSystem;
pub use save::{
    ActivitySaveData, ChaosSaveData, GameSaveData, GearSaveData, PlayerSaveData, SAVE_SLOT_COUNT,
    SaveSlotId, SaveSlotSummary,
};
pub use settings::{
    DEFAULT_UI_SCALE, GameSettings, GraphicsQuality, MAX_UI_SCALE, MIN_UI_SCALE,
    ResolvedGraphicsQuality, UI_SCALE_STEP, WindowModeSetting, apply_audio_settings_to_server,
    apply_display_settings_to_server, apply_ui_scale_to_window, is_mobile_platform_os,
};
pub use story::{StoryCliOpts, StoryRuntime};
pub use touch_controls::{
    TouchControlsContext, TouchControlsDebugSnapshot, TouchControlsOverlay,
};
pub use vfx_particles::{ParticleStyle, WorldVfxJuice};
pub use vfx_shaders::VfxShaderPalette;
pub use wardrobe::{WardrobeAction, WardrobeOverlay};
