//! Canonical multi-slot game save data model, INI persistence (`user://save_*.cfg`),
//! legacy `user://story_save.cfg` autosave migration fallback, and slot summary formatting.
//!
//! Pure-Rust structs and serialization live in [`data`] and [`persistence`] (Godot-free parts
//! tested directly under `cargo test`).

pub mod atomic_io;
pub mod data;
pub mod persistence;

pub use atomic_io::{remove_user_file_if_exists, write_user_file_atomically};
pub use data::{
    ActivitySaveData, ChaosSaveData, GameSaveData, GearSaveData, MANUAL_SAVE_SLOT_COUNT,
    PlayerSaveData, SAVE_SLOT_COUNT, SaveSlotId, SaveSlotSummary, format_play_time,
    story_phase_display_label,
};
pub use persistence::{
    current_timestamp_label, delete_slot_in_user_dir, deserialize_game_save,
    list_save_slot_summaries, load_slot_from_user_dir, save_slot_to_user_dir, serialize_game_save,
};
