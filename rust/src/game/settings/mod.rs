//! Unified game settings model, INI persistence (`user://game_settings.cfg`), and thin Godot
//! audio/display applicators.
//!
//! Pure-Rust settings bounds, clamping, dB conversion, and INI serialization live in [`model`]
//! and [`persistence`] (Godot-free parts tested directly under `cargo test`).

pub mod model;
pub mod persistence;

pub use model::{
    BASE_FOV_STEP_DEG, BUS_MIN_AUDIBLE_DB, BUS_MUTE_DB, BUS_MUTE_THRESHOLD_LINEAR,
    DEFAULT_BASE_FOV_DEG, DEFAULT_MASTER_VOLUME, DEFAULT_MUSIC_VOLUME, DEFAULT_PA_VOLUME,
    DEFAULT_SFX_VOLUME, DEFAULT_UI_SCALE, GameSettings, GraphicsQuality, MAX_BASE_FOV_DEG,
    MAX_UI_SCALE, MAX_VOLUME_LINEAR, MIN_BASE_FOV_DEG, MIN_UI_SCALE, MIN_VOLUME_LINEAR,
    ResolvedGraphicsQuality, UI_SCALE_STEP, VOLUME_STEP_LINEAR, WindowModeSetting,
    linear_to_bus_db, step_clamped_f32,
};
pub use persistence::{
    GAME_SETTINGS_PATH, apply_audio_settings_to_server, apply_display_settings_to_server,
    apply_ui_scale_to_window, delete_game_settings_in_user_dir, deserialize_game_settings,
    is_mobile_platform_os, load_game_settings_from_user_dir, save_game_settings_to_user_dir,
    serialize_game_settings,
};
