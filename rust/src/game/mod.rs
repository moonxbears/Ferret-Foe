//! Game orchestration, scoring, procedural audio, and HUD subsystems.

pub mod app;
pub mod audio;
pub mod hud;
pub mod manager;

pub use app::FrizzyFoeGame;
pub use audio::{AudioBank, SfxKind};
pub use hud::HudController;
pub use manager::ChaosManager;
