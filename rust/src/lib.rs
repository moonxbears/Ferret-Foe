//! GDExtension entry point and top-level domain module registry for Frizzy Foe.

pub mod debug;
pub mod game;
pub mod net;
pub mod physics;
pub mod player;
pub mod world;

pub use game::FrizzyFoeGame;

use godot::init::{ExtensionLibrary, gdextension};

struct FrizzyFoeExtension;

#[gdextension]
unsafe impl ExtensionLibrary for FrizzyFoeExtension {}
