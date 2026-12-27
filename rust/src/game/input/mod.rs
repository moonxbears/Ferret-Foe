//! Canonical input layer: pure Rust actions, bindings, presets, mobile touch & Bluetooth
//! policy, zero-alloc touch frame accumulator, INI persistence, and thin Godot GDExtension
//! polling/capture bridge.

pub mod actions;
pub mod bindings;
pub mod bridge;
pub mod persistence;
pub mod presets;
pub mod touch_input;
pub mod touch_policy;

#[cfg(test)]
mod tests;

pub use actions::{
    ActionCategory, BindingSlot, ControllerFamily, ControllerGlyphStyle, GameAction,
    GamepadBinding, InputDeviceKind, KeyCode, KeyMouseBinding, MouseBtn, PadAxis, PadButton,
    detect_controller_family,
};
pub use bindings::{
    ActionBinding, DEFAULT_DEADZONE, DEFAULT_LOOK_SENSITIVITY, DEFAULT_RUMBLE_STRENGTH,
    DEFAULT_TRIGGER_THRESHOLD, InputProfile, InputSettings, MAX_DEADZONE, MAX_LOOK_SENSITIVITY,
    MAX_RUMBLE_STRENGTH, MAX_TRIGGER_THRESHOLD, MIN_DEADZONE, MIN_LOOK_SENSITIVITY,
    MIN_RUMBLE_STRENGTH, MIN_TRIGGER_THRESHOLD, NAV_INITIAL_DELAY_SECS, NAV_REPEAT_INTERVAL_SECS,
    NavRepeater, RebindResult, shape_stick_2d,
};
pub use bridge::{
    CaptureOutcome, FrameInputSnapshot, GAMEPAD_HOLD_BINDING_SECS, InputManager, UiNavState,
    key_from_godot, key_to_godot, mouse_from_godot, mouse_to_godot, pad_axis_from_godot,
    pad_axis_to_godot, pad_button_from_godot, pad_button_to_godot,
};
pub use persistence::{
    CONTROLS_CONFIG_PATH, deserialize_profile, load_profile_from_user_dir,
    save_profile_to_user_dir, serialize_profile,
};
pub use presets::{ControllerPreset, apply_preset_to_profile, default_bindings};
pub use touch_input::TouchFrameInput;
pub use touch_policy::{
    ConnectionTransition, DeviceSessionState, InputNotice, MAX_TRACKED_CONTROLLERS,
    PlatformInputCaps, TouchControlsMode, fallback_device_after_disconnect, initial_active_device,
    should_show_touch_controls,
};
