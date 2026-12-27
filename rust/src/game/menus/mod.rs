//! Canonical Main Menu, Escape Menu, Multi-Slot Save/Load, Unified Settings, and Multiplayer
//! Lobby UI overlays mounted on a dedicated `CanvasLayer` (`layer = 40`).
//!
//! Pure-Rust menu flow, focus stepping, and launch-mode rules live in [`state`] (tested directly
//! under `cargo test`). Each overlay owns a single cohesive modal card using shared `ui_theme` and
//! `ui_art` toy-box styling with pre-allocated nodes and dirty-checked refreshes.

pub mod controller;
pub mod escape_menu;
pub mod main_menu;
pub mod multiplayer_modal;
pub mod save_load_modal;
pub mod settings_modal;
pub mod state;

pub use controller::{GAME_MENU_LAYER_INDEX, GameMenuController};
pub use multiplayer_modal::{MP_ACCENT_RGB, MultiplayerAction, MultiplayerOverlay};
pub use state::{
    EscapeMenuItem, GameMenuScreen, LanLobbyEntry, MainMenuItem, MenuCommand, MenuReturnTarget,
    MultiplayerMenuSnapshot, MultiplayerRosterEntry, MultiplayerSessionStatus, PauseStatusInfo,
    SaveLoadMode, poll_edge, should_start_on_main_menu, step_linear_focus,
};
