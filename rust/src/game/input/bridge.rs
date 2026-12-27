//! Thin Godot GDExtension bridge for input polling, device auto-detection, live rebind
//! capture, UI navigation repeat, and controller rumble.

use crate::game::input::actions::{
    BindingSlot, ControllerFamily, GameAction, GamepadBinding, InputDeviceKind, KeyCode,
    KeyMouseBinding, MouseBtn, PadAxis, PadButton, detect_controller_family,
};
use crate::game::input::bindings::{InputProfile, NavRepeater, RebindResult, shape_stick_2d};
use crate::game::input::persistence::{load_profile_from_user_dir, save_profile_to_user_dir};
use godot::classes::{
    Input, InputEvent, InputEventJoypadButton, InputEventJoypadMotion, InputEventKey,
    InputEventMouseButton, InputEventMouseMotion,
};
use godot::global::{JoyAxis, JoyButton, Key, MouseButton};
use godot::obj::Singleton;
use godot::prelude::{Gd, godot_warn};

const CAPTURE_DEBOUNCE_SECS: f32 = 0.18;
const CAPTURE_AXIS_THRESHOLD: f32 = 0.65;
const DEVICE_SCAN_INTERVAL_SECS: f32 = 0.5;
const STICK_MOVE_CURVE_EXP: f32 = 1.25;
const STICK_LOOK_CURVE_EXP: f32 = 1.55;
const NAV_AXIS_THRESHOLD: f32 = 0.5;
const MOUSE_MOTION_DEVICE_SWITCH_PX: f32 = 2.0;

const GEAR_HOTKEY_COUNT: usize = 7;
const GEAR_HOTKEYS: [Key; GEAR_HOTKEY_COUNT] = [
    Key::KEY_1,
    Key::KEY_2,
    Key::KEY_3,
    Key::KEY_4,
    Key::KEY_5,
    Key::KEY_6,
    Key::KEY_7,
];

/// Discrete UI navigation pulse emitted once per physics tick for overlays and menus.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct UiNavState {
    pub move_x: i8,
    pub move_y: i8,
    pub confirm: bool,
    pub cancel: bool,
    pub tab_prev: bool,
    pub tab_next: bool,
    pub secondary: bool,
    pub tertiary: bool,
    pub scroll_y: f32,
}

/// Zero-allocation immutable snapshot of all player inputs for one `60 Hz` physics step.
#[derive(Debug, Clone, Copy, Default)]
pub struct FrameInputSnapshot {
    pub move_x: f32,
    pub move_z: f32,
    pub look_x: f32,
    pub look_y: f32,
    pub throttle_boost: f32,
    held_mask: u32,
    pressed_mask: u32,
    released_mask: u32,
}

impl FrameInputSnapshot {
    #[inline]
    pub const fn held(&self, action: GameAction) -> bool {
        (self.held_mask & (1u32 << action.index())) != 0
    }

    #[inline]
    pub const fn just_pressed(&self, action: GameAction) -> bool {
        (self.pressed_mask & (1u32 << action.index())) != 0
    }

    #[inline]
    pub const fn just_released(&self, action: GameAction) -> bool {
        (self.released_mask & (1u32 << action.index())) != 0
    }
}

/// Result of routing an `InputEvent` through `InputManager` during live rebind capture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureOutcome {
    Captured(RebindResult),
    Cancelled,
    ConsumedWhileCapturing,
}

/// Canonical runtime owner for bindings, active device detection, capture mode, and polling.
pub struct InputManager {
    pub profile: InputProfile,
    active_device: InputDeviceKind,
    detected_family: ControllerFamily,
    connected_controller_name: String,
    active_joy_device: Option<i32>,
    joy_device_from_hardware: bool,
    device_scan_timer_secs: f32,
    device_revision: u64,
    prev_held_mask: u32,
    prev_ui_held_mask: u8,
    prev_gear_held: [bool; GEAR_HOTKEY_COUNT],
    pending_wheel_up: bool,
    pending_wheel_down: bool,
    nav_repeater: NavRepeater,
    capture_target: Option<(GameAction, BindingSlot)>,
    capture_debounce_secs: f32,
}

const UI_BIT_CONFIRM: u8 = 1 << 0;
const UI_BIT_CANCEL: u8 = 1 << 1;
const UI_BIT_TAB_PREV: u8 = 1 << 2;
const UI_BIT_TAB_NEXT: u8 = 1 << 3;
const UI_BIT_SECONDARY: u8 = 1 << 4;
const UI_BIT_TERTIARY: u8 = 1 << 5;

impl InputManager {
    /// Construct an `InputManager` by loading persisted settings from `user://controls_config.cfg`.
    pub fn new_loading_config() -> Self {
        let (profile, warnings) = load_profile_from_user_dir();
        for w in warnings {
            godot_warn!("controls_config: {w}");
        }
        let mut mgr = Self {
            profile,
            active_device: InputDeviceKind::KeyboardMouse,
            detected_family: ControllerFamily::Xbox,
            connected_controller_name: String::new(),
            active_joy_device: None,
            joy_device_from_hardware: false,
            device_scan_timer_secs: 0.0,
            device_revision: 1,
            prev_held_mask: 0,
            prev_ui_held_mask: 0,
            prev_gear_held: [false; GEAR_HOTKEY_COUNT],
            pending_wheel_up: false,
            pending_wheel_down: false,
            nav_repeater: NavRepeater::new(),
            capture_target: None,
            capture_debounce_secs: 0.0,
        };
        mgr.refresh_connected_controller();
        mgr
    }

    #[inline]
    pub const fn active_device(&self) -> InputDeviceKind {
        self.active_device
    }

    #[inline]
    pub const fn resolved_family(&self) -> ControllerFamily {
        self.profile.settings.glyph_style.resolve(self.detected_family)
    }

    #[inline]
    pub fn connected_controller_name(&self) -> &str {
        &self.connected_controller_name
    }

    #[inline]
    pub const fn has_connected_controller(&self) -> bool {
        self.active_joy_device.is_some()
    }

    /// Monotonic counter bumped whenever bindings, glyph style, or active device changes.
    #[inline]
    pub const fn display_revision(&self) -> u64 {
        self.profile.revision.wrapping_add(self.device_revision)
    }

    /// Zero-allocation badge append into `out` using the current device and glyph family.
    #[inline]
    pub fn write_badge(&self, action: GameAction, out: &mut String) {
        self.profile
            .write_action_badge(action, self.active_device, self.resolved_family(), out);
    }

    #[inline]
    pub const fn is_capturing(&self) -> bool {
        self.capture_target.is_some()
    }

    /// Returns `true` if `action` was held on the most recent physics input poll (zero alloc).
    #[inline]
    pub const fn is_action_held(&self, action: GameAction) -> bool {
        (self.prev_held_mask & (1u32 << action.index())) != 0
    }

    #[inline]
    pub const fn capture_target(&self) -> Option<(GameAction, BindingSlot)> {
        self.capture_target
    }

    pub fn begin_capture(&mut self, action: GameAction, slot: BindingSlot) {
        self.capture_target = Some((action, slot));
        self.capture_debounce_secs = CAPTURE_DEBOUNCE_SECS;
    }

    pub fn cancel_capture(&mut self) {
        self.capture_target = None;
        self.capture_debounce_secs = 0.0;
    }

    /// Feed Godot `InputEvent`s here for device auto-switching, transient wheel latching,
    /// and live key/button/axis rebind capture.
    pub fn handle_event(&mut self, event: &Gd<InputEvent>) -> Option<CaptureOutcome> {
        if let Ok(ke) = event.clone().try_cast::<InputEventKey>() {
            return self.handle_key_event(&ke);
        }
        if let Ok(mb) = event.clone().try_cast::<InputEventMouseButton>() {
            return self.handle_mouse_button_event(&mb);
        }
        if let Ok(mm) = event.clone().try_cast::<InputEventMouseMotion>() {
            let rel = mm.get_relative();
            if rel.x.abs() + rel.y.abs() >= MOUSE_MOTION_DEVICE_SWITCH_PX {
                self.set_active_device(InputDeviceKind::KeyboardMouse);
            }
            return self.capture_target.map(|_| CaptureOutcome::ConsumedWhileCapturing);
        }
        if let Ok(jb) = event.clone().try_cast::<InputEventJoypadButton>() {
            return self.handle_joy_button_event(&jb);
        }
        if let Ok(jm) = event.clone().try_cast::<InputEventJoypadMotion>() {
            return self.handle_joy_motion_event(&jm);
        }
        None
    }

    fn handle_key_event(&mut self, ke: &Gd<InputEventKey>) -> Option<CaptureOutcome> {
        if !ke.is_pressed() || ke.is_echo() {
            return self.capture_target.map(|_| CaptureOutcome::ConsumedWhileCapturing);
        }
        self.set_active_device(InputDeviceKind::KeyboardMouse);
        let code = ke.get_keycode();

        let (action, slot) = self.capture_target?;
        if self.capture_debounce_secs > 0.0 {
            return Some(CaptureOutcome::ConsumedWhileCapturing);
        }
        if code == Key::ESCAPE {
            self.cancel_capture();
            return Some(CaptureOutcome::Cancelled);
        }
        if slot != BindingSlot::KeyboardMouse {
            return Some(CaptureOutcome::ConsumedWhileCapturing);
        }
        let Some(mapped) = key_from_godot(code) else {
            return Some(CaptureOutcome::ConsumedWhileCapturing);
        };
        let result = self.profile.rebind_kbm(action, KeyMouseBinding::Key(mapped));
        self.cancel_capture();
        Some(CaptureOutcome::Captured(result))
    }

    fn handle_mouse_button_event(&mut self, mb: &Gd<InputEventMouseButton>) -> Option<CaptureOutcome> {
        if !mb.is_pressed() {
            return self.capture_target.map(|_| CaptureOutcome::ConsumedWhileCapturing);
        }
        self.set_active_device(InputDeviceKind::KeyboardMouse);
        let btn = mb.get_button_index();

        if let Some((action, slot)) = self.capture_target {
            if self.capture_debounce_secs > 0.0 || slot != BindingSlot::KeyboardMouse {
                return Some(CaptureOutcome::ConsumedWhileCapturing);
            }
            let Some(mapped) = mouse_from_godot(btn) else {
                return Some(CaptureOutcome::ConsumedWhileCapturing);
            };
            let result = self.profile.rebind_kbm(action, KeyMouseBinding::Mouse(mapped));
            self.cancel_capture();
            return Some(CaptureOutcome::Captured(result));
        }

        if btn == MouseButton::WHEEL_UP {
            self.pending_wheel_up = true;
        } else if btn == MouseButton::WHEEL_DOWN {
            self.pending_wheel_down = true;
        }
        None
    }

    fn handle_joy_button_event(&mut self, jb: &Gd<InputEventJoypadButton>) -> Option<CaptureOutcome> {
        if !jb.is_pressed() {
            return self.capture_target.map(|_| CaptureOutcome::ConsumedWhileCapturing);
        }
        let dev = jb.get_device();
        self.note_joy_device(dev, false);
        self.set_active_device(InputDeviceKind::Gamepad);

        let (action, slot) = self.capture_target?;
        if self.capture_debounce_secs > 0.0 || slot != BindingSlot::Gamepad {
            return Some(CaptureOutcome::ConsumedWhileCapturing);
        }
        let Some(mapped) = pad_button_from_godot(jb.get_button_index()) else {
            return Some(CaptureOutcome::ConsumedWhileCapturing);
        };
        let result = self.profile.rebind_gamepad(action, GamepadBinding::Button(mapped));
        self.cancel_capture();
        Some(CaptureOutcome::Captured(result))
    }

    fn handle_joy_motion_event(&mut self, jm: &Gd<InputEventJoypadMotion>) -> Option<CaptureOutcome> {
        let value = jm.get_axis_value();
        if value.abs() < 0.25 {
            return self.capture_target.map(|_| CaptureOutcome::ConsumedWhileCapturing);
        }
        let dev = jm.get_device();
        self.note_joy_device(dev, false);
        if value.abs() >= CAPTURE_AXIS_THRESHOLD {
            self.set_active_device(InputDeviceKind::Gamepad);
        }

        let (action, slot) = self.capture_target?;
        if self.capture_debounce_secs > 0.0 || slot != BindingSlot::Gamepad {
            return Some(CaptureOutcome::ConsumedWhileCapturing);
        }
        if value.abs() < CAPTURE_AXIS_THRESHOLD {
            return Some(CaptureOutcome::ConsumedWhileCapturing);
        }
        let Some(axis) = pad_axis_from_godot(jm.get_axis()) else {
            return Some(CaptureOutcome::ConsumedWhileCapturing);
        };
        let binding = if axis.is_trigger() {
            if value < CAPTURE_AXIS_THRESHOLD {
                return Some(CaptureOutcome::ConsumedWhileCapturing);
            }
            GamepadBinding::AxisPos(axis)
        } else if value > 0.0 {
            GamepadBinding::AxisPos(axis)
        } else {
            GamepadBinding::AxisNeg(axis)
        };
        let result = self.profile.rebind_gamepad(action, binding);
        self.cancel_capture();
        Some(CaptureOutcome::Captured(result))
    }

    /// Poll all bound keyboard, mouse, and gamepad inputs on the fixed `60 Hz` step.
    /// Zero steady-state heap allocations.
    pub fn step_physics(&mut self, dt: f32) -> FrameInputSnapshot {
        let dt_safe = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
        if self.capture_debounce_secs > 0.0 {
            self.capture_debounce_secs = (self.capture_debounce_secs - dt_safe).max(0.0);
        }
        self.device_scan_timer_secs -= dt_safe;
        if self.device_scan_timer_secs <= 0.0 {
            self.device_scan_timer_secs = DEVICE_SCAN_INTERVAL_SECS;
            self.refresh_connected_controller();
        }

        let input = Input::singleton();
        let wheel_up = self.pending_wheel_up;
        let wheel_down = self.pending_wheel_down;
        self.pending_wheel_up = false;
        self.pending_wheel_down = false;

        let mut held_mask = 0u32;
        let joy_dev = self.active_joy_device;
        let trig_thresh = self.profile.settings.trigger_threshold;

        for action in GameAction::ALL {
            let b = &self.profile.bindings[action.index()];
            let mut active = false;
            if let Some(km) = b.kbm_primary
                && is_kbm_pressed(&input, km, wheel_up, wheel_down)
            {
                active = true;
            }
            if !active
                && let Some(km) = b.kbm_secondary
                && is_kbm_pressed(&input, km, wheel_up, wheel_down)
            {
                active = true;
            }
            if !active
                && let (Some(dev), Some(pad)) = (joy_dev, b.gamepad)
                && is_gamepad_pressed(&input, dev, pad, trig_thresh)
            {
                active = true;
            }
            if active {
                held_mask |= 1u32 << action.index();
            }
        }

        let pressed_mask = held_mask & !self.prev_held_mask;
        let released_mask = !held_mask & self.prev_held_mask;
        self.prev_held_mask = held_mask;

        // Movement: digital actions merged with shaped analog stick (respects southpaw).
        let dig_x = bit_f32(held_mask, GameAction::MoveRight) - bit_f32(held_mask, GameAction::MoveLeft);
        let dig_z = bit_f32(held_mask, GameAction::MoveBackward) - bit_f32(held_mask, GameAction::MoveForward);

        let (mut stick_mx, mut stick_mz) = (0.0f32, 0.0f32);
        let (mut look_x, mut look_y) = (0.0f32, 0.0f32);
        let mut throttle_boost = 0.0f32;

        if let Some(dev) = joy_dev {
            let settings = &self.profile.settings;
            let (move_ax_x, move_ax_y, look_ax_x, look_ax_y) = if settings.southpaw_sticks {
                (JoyAxis::RIGHT_X, JoyAxis::RIGHT_Y, JoyAxis::LEFT_X, JoyAxis::LEFT_Y)
            } else {
                (JoyAxis::LEFT_X, JoyAxis::LEFT_Y, JoyAxis::RIGHT_X, JoyAxis::RIGHT_Y)
            };
            let (sx, sy) = shape_stick_2d(
                input.get_joy_axis(dev, move_ax_x),
                input.get_joy_axis(dev, move_ax_y),
                settings.left_deadzone,
                STICK_MOVE_CURVE_EXP,
            );
            stick_mx = sx;
            stick_mz = sy;

            let (lx, ly) = shape_stick_2d(
                input.get_joy_axis(dev, look_ax_x),
                input.get_joy_axis(dev, look_ax_y),
                settings.right_deadzone,
                STICK_LOOK_CURVE_EXP,
            );
            look_x = lx;
            look_y = ly;

            if let Some(GamepadBinding::AxisPos(axis)) =
                self.profile.bindings[GameAction::Sprint.index()].gamepad
            {
                let v = input.get_joy_axis(dev, pad_axis_to_godot(axis));
                if v.is_finite() {
                    throttle_boost = v.clamp(0.0, 1.0);
                }
            }
        }

        let move_x = if stick_mx.abs() > 0.0 {
            stick_mx
        } else {
            dig_x
        };
        let move_z = if stick_mz.abs() > 0.0 {
            stick_mz
        } else {
            dig_z
        };
        if throttle_boost <= 0.0 && (held_mask & (1u32 << GameAction::Sprint.index())) != 0 {
            throttle_boost = 1.0;
        }

        FrameInputSnapshot {
            move_x: move_x.clamp(-1.0, 1.0),
            move_z: move_z.clamp(-1.0, 1.0),
            look_x,
            look_y,
            throttle_boost,
            held_mask,
            pressed_mask,
            released_mask,
        }
    }

    /// Return rising-edge triggers for gear hotkeys 1..=7.
    pub fn poll_gear_hotkeys(&mut self) -> [bool; GEAR_HOTKEY_COUNT] {
        let input = Input::singleton();
        let mut edges = [false; GEAR_HOTKEY_COUNT];
        for (i, key) in GEAR_HOTKEYS.iter().enumerate() {
            let down = input.is_key_pressed(*key);
            edges[i] = down && !self.prev_gear_held[i];
            self.prev_gear_held[i] = down;
        }
        edges
    }

    /// Compute discrete menu navigation pulses with initial delay and auto-repeat.
    pub fn poll_ui_nav(&mut self, dt: f32, _snap: &FrameInputSnapshot) -> UiNavState {
        let input = Input::singleton();
        let joy_dev = self.active_joy_device;

        let mut raw_x: i8 = 0;
        let mut raw_y: i8 = 0;
        if input.is_key_pressed(Key::LEFT) || input.is_key_pressed(Key::A) {
            raw_x -= 1;
        }
        if input.is_key_pressed(Key::RIGHT) || input.is_key_pressed(Key::D) {
            raw_x += 1;
        }
        if input.is_key_pressed(Key::UP) || input.is_key_pressed(Key::W) {
            raw_y -= 1;
        }
        if input.is_key_pressed(Key::DOWN) || input.is_key_pressed(Key::S) {
            raw_y += 1;
        }

        if let Some(dev) = joy_dev {
            if input.is_joy_button_pressed(dev, JoyButton::DPAD_LEFT) {
                raw_x -= 1;
            }
            if input.is_joy_button_pressed(dev, JoyButton::DPAD_RIGHT) {
                raw_x += 1;
            }
            if input.is_joy_button_pressed(dev, JoyButton::DPAD_UP) {
                raw_y -= 1;
            }
            if input.is_joy_button_pressed(dev, JoyButton::DPAD_DOWN) {
                raw_y += 1;
            }
            let lx = input.get_joy_axis(dev, JoyAxis::LEFT_X);
            let ly = input.get_joy_axis(dev, JoyAxis::LEFT_Y);
            if lx < -NAV_AXIS_THRESHOLD {
                raw_x -= 1;
            } else if lx > NAV_AXIS_THRESHOLD {
                raw_x += 1;
            }
            if ly < -NAV_AXIS_THRESHOLD {
                raw_y -= 1;
            } else if ly > NAV_AXIS_THRESHOLD {
                raw_y += 1;
            }
        }

        let (move_x, move_y) = self.nav_repeater.update(raw_x, raw_y, dt);

        let mut ui_held = 0u8;
        let pad_confirm = joy_dev.is_some_and(|d| input.is_joy_button_pressed(d, JoyButton::A));
        let pad_cancel = joy_dev.is_some_and(|d| input.is_joy_button_pressed(d, JoyButton::B));
        let pad_tab_prev =
            joy_dev.is_some_and(|d| input.is_joy_button_pressed(d, JoyButton::LEFT_SHOULDER));
        let pad_tab_next =
            joy_dev.is_some_and(|d| input.is_joy_button_pressed(d, JoyButton::RIGHT_SHOULDER));
        let pad_secondary = joy_dev.is_some_and(|d| input.is_joy_button_pressed(d, JoyButton::X));
        let pad_tertiary = joy_dev.is_some_and(|d| input.is_joy_button_pressed(d, JoyButton::Y));

        if input.is_key_pressed(Key::ENTER)
            || input.is_key_pressed(Key::KP_ENTER)
            || input.is_key_pressed(Key::SPACE)
            || pad_confirm
        {
            ui_held |= UI_BIT_CONFIRM;
        }
        if input.is_key_pressed(Key::ESCAPE) || input.is_key_pressed(Key::BACKSPACE) || pad_cancel {
            ui_held |= UI_BIT_CANCEL;
        }
        if input.is_key_pressed(Key::Q) || input.is_key_pressed(Key::BRACKETLEFT) || pad_tab_prev {
            ui_held |= UI_BIT_TAB_PREV;
        }
        if input.is_key_pressed(Key::E) || input.is_key_pressed(Key::BRACKETRIGHT) || pad_tab_next {
            ui_held |= UI_BIT_TAB_NEXT;
        }
        if input.is_key_pressed(Key::X) || input.is_key_pressed(Key::DELETE) || pad_secondary {
            ui_held |= UI_BIT_SECONDARY;
        }
        if input.is_key_pressed(Key::R) || pad_tertiary {
            ui_held |= UI_BIT_TERTIARY;
        }

        let ui_pressed = ui_held & !self.prev_ui_held_mask;
        self.prev_ui_held_mask = ui_held;

        let scroll_y = joy_dev
            .map(|d| {
                let ry = input.get_joy_axis(d, JoyAxis::RIGHT_Y);
                if ry.abs() > self.profile.settings.right_deadzone {
                    ry
                } else {
                    0.0
                }
            })
            .unwrap_or(0.0);

        UiNavState {
            move_x,
            move_y,
            confirm: (ui_pressed & UI_BIT_CONFIRM) != 0,
            cancel: (ui_pressed & UI_BIT_CANCEL) != 0,
            tab_prev: (ui_pressed & UI_BIT_TAB_PREV) != 0,
            tab_next: (ui_pressed & UI_BIT_TAB_NEXT) != 0,
            secondary: (ui_pressed & UI_BIT_SECONDARY) != 0,
            tertiary: (ui_pressed & UI_BIT_TERTIARY) != 0,
            scroll_y,
        }
    }

    /// Trigger controller vibration scaled by user rumble settings.
    pub fn trigger_rumble(&self, weak: f32, strong: f32, duration_secs: f32) {
        if !self.profile.settings.rumble_enabled {
            return;
        }
        let Some(dev) = self.active_joy_device else {
            return;
        };
        let strength = self.profile.settings.rumble_strength.clamp(0.0, 1.0);
        if strength <= 0.0 || !duration_secs.is_finite() || duration_secs <= 0.0 {
            return;
        }
        let w = if weak.is_finite() {
            (weak * strength).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let s = if strong.is_finite() {
            (strong * strength).clamp(0.0, 1.0)
        } else {
            0.0
        };
        if w <= 0.0 && s <= 0.0 {
            return;
        }
        Input::singleton()
            .start_joy_vibration_ex(dev, w, s)
            .duration(duration_secs)
            .done();
    }

    pub fn save_config(&self) -> Result<(), String> {
        save_profile_to_user_dir(&self.profile)
    }

    pub fn reload_config(&mut self) -> Vec<String> {
        let (profile, warnings) = load_profile_from_user_dir();
        self.profile = profile;
        self.device_revision = self.device_revision.wrapping_add(1);
        warnings
    }

    fn set_active_device(&mut self, kind: InputDeviceKind) {
        if self.active_device != kind {
            self.active_device = kind;
            self.device_revision = self.device_revision.wrapping_add(1);
        }
    }

    fn note_joy_device(&mut self, device: i32, from_hardware: bool) {
        if from_hardware {
            self.joy_device_from_hardware = true;
        }
        if self.active_joy_device != Some(device) {
            self.active_joy_device = Some(device);
            self.joy_device_from_hardware = from_hardware;
            let name = Input::singleton().get_joy_name(device).to_string();
            self.detected_family = detect_controller_family(&name);
            self.connected_controller_name = name;
            self.device_revision = self.device_revision.wrapping_add(1);
        }
    }

    fn refresh_connected_controller(&mut self) {
        let input = Input::singleton();
        let pads = input.get_connected_joypads();
        if pads.is_empty() {
            if self.active_joy_device.is_some() && self.joy_device_from_hardware {
                self.active_joy_device = None;
                self.joy_device_from_hardware = false;
                self.connected_controller_name.clear();
                self.detected_family = ControllerFamily::Xbox;
                self.device_revision = self.device_revision.wrapping_add(1);
            }
            return;
        }
        let first_dev = pads.get(0).unwrap_or(0) as i32;
        let current_valid = self
            .active_joy_device
            .is_some_and(|cur| (0..pads.len()).any(|i| pads.get(i).unwrap_or(-1) as i32 == cur));
        let chosen = if current_valid {
            self.active_joy_device.unwrap_or(first_dev)
        } else {
            first_dev
        };
        self.note_joy_device(chosen, true);
    }
}

#[inline]
fn bit_f32(mask: u32, action: GameAction) -> f32 {
    if (mask & (1u32 << action.index())) != 0 {
        1.0
    } else {
        0.0
    }
}

fn is_kbm_pressed(input: &Input, km: KeyMouseBinding, wheel_up: bool, wheel_down: bool) -> bool {
    match km {
        KeyMouseBinding::Key(code) => input.is_key_pressed(key_to_godot(code)),
        KeyMouseBinding::Mouse(MouseBtn::WheelUp) => wheel_up,
        KeyMouseBinding::Mouse(MouseBtn::WheelDown) => wheel_down,
        KeyMouseBinding::Mouse(btn) => input.is_mouse_button_pressed(mouse_to_godot(btn)),
    }
}

fn is_gamepad_pressed(
    input: &Input,
    device: i32,
    binding: GamepadBinding,
    trigger_threshold: f32,
) -> bool {
    match binding {
        GamepadBinding::Button(btn) => input.is_joy_button_pressed(device, pad_button_to_godot(btn)),
        GamepadBinding::AxisPos(axis) => {
            let v = input.get_joy_axis(device, pad_axis_to_godot(axis));
            let thresh = if axis.is_trigger() {
                trigger_threshold
            } else {
                NAV_AXIS_THRESHOLD
            };
            v >= thresh
        }
        GamepadBinding::AxisNeg(axis) => {
            let v = input.get_joy_axis(device, pad_axis_to_godot(axis));
            v <= -NAV_AXIS_THRESHOLD
        }
    }
}

pub fn key_to_godot(code: KeyCode) -> Key {
    match code {
        KeyCode::A => Key::A,
        KeyCode::B => Key::B,
        KeyCode::C => Key::C,
        KeyCode::D => Key::D,
        KeyCode::E => Key::E,
        KeyCode::F => Key::F,
        KeyCode::G => Key::G,
        KeyCode::H => Key::H,
        KeyCode::I => Key::I,
        KeyCode::J => Key::J,
        KeyCode::K => Key::K,
        KeyCode::L => Key::L,
        KeyCode::M => Key::M,
        KeyCode::N => Key::N,
        KeyCode::O => Key::O,
        KeyCode::P => Key::P,
        KeyCode::Q => Key::Q,
        KeyCode::R => Key::R,
        KeyCode::S => Key::S,
        KeyCode::T => Key::T,
        KeyCode::U => Key::U,
        KeyCode::V => Key::V,
        KeyCode::W => Key::W,
        KeyCode::X => Key::X,
        KeyCode::Y => Key::Y,
        KeyCode::Z => Key::Z,
        KeyCode::Num0 => Key::KEY_0,
        KeyCode::Num1 => Key::KEY_1,
        KeyCode::Num2 => Key::KEY_2,
        KeyCode::Num3 => Key::KEY_3,
        KeyCode::Num4 => Key::KEY_4,
        KeyCode::Num5 => Key::KEY_5,
        KeyCode::Num6 => Key::KEY_6,
        KeyCode::Num7 => Key::KEY_7,
        KeyCode::Num8 => Key::KEY_8,
        KeyCode::Num9 => Key::KEY_9,
        KeyCode::Space => Key::SPACE,
        KeyCode::Shift => Key::SHIFT,
        KeyCode::Ctrl => Key::CTRL,
        KeyCode::Alt => Key::ALT,
        KeyCode::Tab => Key::TAB,
        KeyCode::Enter => Key::ENTER,
        KeyCode::Escape => Key::ESCAPE,
        KeyCode::Backspace => Key::BACKSPACE,
        KeyCode::Delete => Key::DELETE,
        KeyCode::Up => Key::UP,
        KeyCode::Down => Key::DOWN,
        KeyCode::Left => Key::LEFT,
        KeyCode::Right => Key::RIGHT,
        KeyCode::PageUp => Key::PAGEUP,
        KeyCode::PageDown => Key::PAGEDOWN,
        KeyCode::F1 => Key::F1,
        KeyCode::F2 => Key::F2,
        KeyCode::F3 => Key::F3,
        KeyCode::F4 => Key::F4,
        KeyCode::F5 => Key::F5,
        KeyCode::F6 => Key::F6,
        KeyCode::F7 => Key::F7,
        KeyCode::F8 => Key::F8,
        KeyCode::F9 => Key::F9,
        KeyCode::F10 => Key::F10,
        KeyCode::F11 => Key::F11,
        KeyCode::F12 => Key::F12,
        KeyCode::BracketLeft => Key::BRACKETLEFT,
        KeyCode::BracketRight => Key::BRACKETRIGHT,
        KeyCode::Minus => Key::MINUS,
        KeyCode::Equal => Key::EQUAL,
        KeyCode::Comma => Key::COMMA,
        KeyCode::Period => Key::PERIOD,
        KeyCode::Slash => Key::SLASH,
        KeyCode::Semicolon => Key::SEMICOLON,
        KeyCode::Apostrophe => Key::APOSTROPHE,
        KeyCode::QuoteLeft => Key::QUOTELEFT,
        KeyCode::Backslash => Key::BACKSLASH,
    }
}

pub fn key_from_godot(code: Key) -> Option<KeyCode> {
    match code {
        Key::A => Some(KeyCode::A),
        Key::B => Some(KeyCode::B),
        Key::C => Some(KeyCode::C),
        Key::D => Some(KeyCode::D),
        Key::E => Some(KeyCode::E),
        Key::F => Some(KeyCode::F),
        Key::G => Some(KeyCode::G),
        Key::H => Some(KeyCode::H),
        Key::I => Some(KeyCode::I),
        Key::J => Some(KeyCode::J),
        Key::K => Some(KeyCode::K),
        Key::L => Some(KeyCode::L),
        Key::M => Some(KeyCode::M),
        Key::N => Some(KeyCode::N),
        Key::O => Some(KeyCode::O),
        Key::P => Some(KeyCode::P),
        Key::Q => Some(KeyCode::Q),
        Key::R => Some(KeyCode::R),
        Key::S => Some(KeyCode::S),
        Key::T => Some(KeyCode::T),
        Key::U => Some(KeyCode::U),
        Key::V => Some(KeyCode::V),
        Key::W => Some(KeyCode::W),
        Key::X => Some(KeyCode::X),
        Key::Y => Some(KeyCode::Y),
        Key::Z => Some(KeyCode::Z),
        Key::KEY_0 => Some(KeyCode::Num0),
        Key::KEY_1 => Some(KeyCode::Num1),
        Key::KEY_2 => Some(KeyCode::Num2),
        Key::KEY_3 => Some(KeyCode::Num3),
        Key::KEY_4 => Some(KeyCode::Num4),
        Key::KEY_5 => Some(KeyCode::Num5),
        Key::KEY_6 => Some(KeyCode::Num6),
        Key::KEY_7 => Some(KeyCode::Num7),
        Key::KEY_8 => Some(KeyCode::Num8),
        Key::KEY_9 => Some(KeyCode::Num9),
        Key::SPACE => Some(KeyCode::Space),
        Key::SHIFT => Some(KeyCode::Shift),
        Key::CTRL => Some(KeyCode::Ctrl),
        Key::ALT => Some(KeyCode::Alt),
        Key::TAB => Some(KeyCode::Tab),
        Key::ENTER | Key::KP_ENTER => Some(KeyCode::Enter),
        Key::ESCAPE => Some(KeyCode::Escape),
        Key::BACKSPACE => Some(KeyCode::Backspace),
        Key::DELETE => Some(KeyCode::Delete),
        Key::UP => Some(KeyCode::Up),
        Key::DOWN => Some(KeyCode::Down),
        Key::LEFT => Some(KeyCode::Left),
        Key::RIGHT => Some(KeyCode::Right),
        Key::PAGEUP => Some(KeyCode::PageUp),
        Key::PAGEDOWN => Some(KeyCode::PageDown),
        Key::F1 => Some(KeyCode::F1),
        Key::F2 => Some(KeyCode::F2),
        Key::F3 => Some(KeyCode::F3),
        Key::F4 => Some(KeyCode::F4),
        Key::F5 => Some(KeyCode::F5),
        Key::F6 => Some(KeyCode::F6),
        Key::F7 => Some(KeyCode::F7),
        Key::F8 => Some(KeyCode::F8),
        Key::F9 => Some(KeyCode::F9),
        Key::F10 => Some(KeyCode::F10),
        Key::F11 => Some(KeyCode::F11),
        Key::F12 => Some(KeyCode::F12),
        Key::BRACKETLEFT => Some(KeyCode::BracketLeft),
        Key::BRACKETRIGHT => Some(KeyCode::BracketRight),
        Key::MINUS => Some(KeyCode::Minus),
        Key::EQUAL => Some(KeyCode::Equal),
        Key::COMMA => Some(KeyCode::Comma),
        Key::PERIOD => Some(KeyCode::Period),
        Key::SLASH => Some(KeyCode::Slash),
        Key::SEMICOLON => Some(KeyCode::Semicolon),
        Key::APOSTROPHE => Some(KeyCode::Apostrophe),
        Key::QUOTELEFT => Some(KeyCode::QuoteLeft),
        Key::BACKSLASH => Some(KeyCode::Backslash),
        _ => None,
    }
}

pub fn mouse_to_godot(btn: MouseBtn) -> MouseButton {
    match btn {
        MouseBtn::Left => MouseButton::LEFT,
        MouseBtn::Right => MouseButton::RIGHT,
        MouseBtn::Middle => MouseButton::MIDDLE,
        MouseBtn::WheelUp => MouseButton::WHEEL_UP,
        MouseBtn::WheelDown => MouseButton::WHEEL_DOWN,
        MouseBtn::XButton1 => MouseButton::XBUTTON1,
        MouseBtn::XButton2 => MouseButton::XBUTTON2,
    }
}

pub fn mouse_from_godot(btn: MouseButton) -> Option<MouseBtn> {
    match btn {
        MouseButton::LEFT => Some(MouseBtn::Left),
        MouseButton::RIGHT => Some(MouseBtn::Right),
        MouseButton::MIDDLE => Some(MouseBtn::Middle),
        MouseButton::WHEEL_UP => Some(MouseBtn::WheelUp),
        MouseButton::WHEEL_DOWN => Some(MouseBtn::WheelDown),
        MouseButton::XBUTTON1 => Some(MouseBtn::XButton1),
        MouseButton::XBUTTON2 => Some(MouseBtn::XButton2),
        _ => None,
    }
}

pub fn pad_button_to_godot(btn: PadButton) -> JoyButton {
    match btn {
        PadButton::South => JoyButton::A,
        PadButton::East => JoyButton::B,
        PadButton::West => JoyButton::X,
        PadButton::North => JoyButton::Y,
        PadButton::LeftShoulder => JoyButton::LEFT_SHOULDER,
        PadButton::RightShoulder => JoyButton::RIGHT_SHOULDER,
        PadButton::LeftStick => JoyButton::LEFT_STICK,
        PadButton::RightStick => JoyButton::RIGHT_STICK,
        PadButton::Back => JoyButton::BACK,
        PadButton::Start => JoyButton::START,
        PadButton::DpadUp => JoyButton::DPAD_UP,
        PadButton::DpadDown => JoyButton::DPAD_DOWN,
        PadButton::DpadLeft => JoyButton::DPAD_LEFT,
        PadButton::DpadRight => JoyButton::DPAD_RIGHT,
    }
}

pub fn pad_button_from_godot(btn: JoyButton) -> Option<PadButton> {
    match btn {
        JoyButton::A => Some(PadButton::South),
        JoyButton::B => Some(PadButton::East),
        JoyButton::X => Some(PadButton::West),
        JoyButton::Y => Some(PadButton::North),
        JoyButton::LEFT_SHOULDER => Some(PadButton::LeftShoulder),
        JoyButton::RIGHT_SHOULDER => Some(PadButton::RightShoulder),
        JoyButton::LEFT_STICK => Some(PadButton::LeftStick),
        JoyButton::RIGHT_STICK => Some(PadButton::RightStick),
        JoyButton::BACK => Some(PadButton::Back),
        JoyButton::START => Some(PadButton::Start),
        JoyButton::DPAD_UP => Some(PadButton::DpadUp),
        JoyButton::DPAD_DOWN => Some(PadButton::DpadDown),
        JoyButton::DPAD_LEFT => Some(PadButton::DpadLeft),
        JoyButton::DPAD_RIGHT => Some(PadButton::DpadRight),
        _ => None,
    }
}

pub fn pad_axis_to_godot(axis: PadAxis) -> JoyAxis {
    match axis {
        PadAxis::LeftX => JoyAxis::LEFT_X,
        PadAxis::LeftY => JoyAxis::LEFT_Y,
        PadAxis::RightX => JoyAxis::RIGHT_X,
        PadAxis::RightY => JoyAxis::RIGHT_Y,
        PadAxis::TriggerLeft => JoyAxis::TRIGGER_LEFT,
        PadAxis::TriggerRight => JoyAxis::TRIGGER_RIGHT,
    }
}

pub fn pad_axis_from_godot(axis: JoyAxis) -> Option<PadAxis> {
    match axis {
        JoyAxis::LEFT_X => Some(PadAxis::LeftX),
        JoyAxis::LEFT_Y => Some(PadAxis::LeftY),
        JoyAxis::RIGHT_X => Some(PadAxis::RightX),
        JoyAxis::RIGHT_Y => Some(PadAxis::RightY),
        JoyAxis::TRIGGER_LEFT => Some(PadAxis::TriggerLeft),
        JoyAxis::TRIGGER_RIGHT => Some(PadAxis::TriggerRight),
        _ => None,
    }
}
