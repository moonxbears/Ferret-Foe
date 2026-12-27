//! Mobile on-screen touch controls subsystem for Android and iOS: pure-Rust layout, safe-area
//! math, and multi-touch pointer routing (`layout`) paired with a thin toybox `CanvasLayer`
//! Godot UI bridge (`overlay`).

pub mod layout;
pub mod overlay;

pub use layout::{
    BUTTON_HIT_SLOP_PX, LEFT_ZONE_SPLIT_RATIO, MAX_TOUCH_POINTERS, SPRINT_TAP_MAX_SECS,
    STICK_BASE_RADIUS_PX, STICK_DEADZONE_RATIO, STICK_KNOB_RADIUS_PX, STICK_MAX_TRAVEL_PX,
    STICK_SPRINT_ASSIST_RATIO, SafeAreaInsets, TOUCH_LOOK_SENSITIVITY_SCALE, TouchButtonId,
    TouchButtonLayout, TouchButtonPalette, TouchButtonShape, TouchControlsContext,
    TouchControlsLayout, TouchControlsState, TouchOutputFrame, TouchPointer, TouchPointerRole,
    TouchRect,
};
pub use overlay::{
    TOUCH_CONTROLS_LAYER_INDEX, TouchControlsDebugSnapshot, TouchControlsOverlay,
};
