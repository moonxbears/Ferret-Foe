//! Pure Rust binding storage, smart-swap rebinding, settings clamping, radial stick shaping,
//! and menu navigation auto-repeat (Godot-free).

use crate::game::input::actions::{
    BindingSlot, ControllerFamily, ControllerGlyphStyle, GameAction, GamepadBinding,
    InputDeviceKind, KeyMouseBinding, PadAxis, PadButton,
};
use crate::game::input::presets::{ControllerPreset, apply_preset_to_profile, default_bindings};
use crate::game::input::touch_policy::TouchControlsMode;

pub const MIN_DEADZONE: f32 = 0.05;
pub const MAX_DEADZONE: f32 = 0.45;
pub const DEFAULT_DEADZONE: f32 = 0.15;

pub const MIN_TRIGGER_THRESHOLD: f32 = 0.15;
pub const MAX_TRIGGER_THRESHOLD: f32 = 0.80;
pub const DEFAULT_TRIGGER_THRESHOLD: f32 = 0.35;

pub const MIN_LOOK_SENSITIVITY: f32 = 0.3;
pub const MAX_LOOK_SENSITIVITY: f32 = 2.5;
pub const DEFAULT_LOOK_SENSITIVITY: f32 = 1.0;

pub const MIN_RUMBLE_STRENGTH: f32 = 0.0;
pub const MAX_RUMBLE_STRENGTH: f32 = 1.0;
pub const DEFAULT_RUMBLE_STRENGTH: f32 = 0.8;

pub const NAV_INITIAL_DELAY_SECS: f32 = 0.38;
pub const NAV_REPEAT_INTERVAL_SECS: f32 = 0.12;

/// Primary/secondary keyboard-mouse and single gamepad binding for one action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActionBinding {
    pub kbm_primary: Option<KeyMouseBinding>,
    pub kbm_secondary: Option<KeyMouseBinding>,
    pub gamepad: Option<GamepadBinding>,
}

impl ActionBinding {
    pub const EMPTY: Self = Self {
        kbm_primary: None,
        kbm_secondary: None,
        gamepad: None,
    };
}

/// Tunable analog, look, and feedback settings persisted alongside bindings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InputSettings {
    pub left_deadzone: f32,
    pub right_deadzone: f32,
    pub trigger_threshold: f32,
    pub look_sensitivity: f32,
    pub invert_look_y: bool,
    pub invert_look_x: bool,
    pub southpaw_sticks: bool,
    pub rumble_enabled: bool,
    pub rumble_strength: f32,
    pub glyph_style: ControllerGlyphStyle,
    pub touch_controls_mode: TouchControlsMode,
}

impl Default for InputSettings {
    fn default() -> Self {
        Self {
            left_deadzone: DEFAULT_DEADZONE,
            right_deadzone: DEFAULT_DEADZONE,
            trigger_threshold: DEFAULT_TRIGGER_THRESHOLD,
            look_sensitivity: DEFAULT_LOOK_SENSITIVITY,
            invert_look_y: false,
            invert_look_x: false,
            southpaw_sticks: false,
            rumble_enabled: true,
            rumble_strength: DEFAULT_RUMBLE_STRENGTH,
            glyph_style: ControllerGlyphStyle::Auto,
            touch_controls_mode: TouchControlsMode::Auto,
        }
    }
}

impl InputSettings {
    /// Clamp every numeric field into its supported range, replacing NaN/Inf with defaults.
    pub fn clamp(&mut self) {
        self.left_deadzone = clamp_finite(self.left_deadzone, MIN_DEADZONE, MAX_DEADZONE, DEFAULT_DEADZONE);
        self.right_deadzone = clamp_finite(self.right_deadzone, MIN_DEADZONE, MAX_DEADZONE, DEFAULT_DEADZONE);
        self.trigger_threshold = clamp_finite(
            self.trigger_threshold,
            MIN_TRIGGER_THRESHOLD,
            MAX_TRIGGER_THRESHOLD,
            DEFAULT_TRIGGER_THRESHOLD,
        );
        self.look_sensitivity = clamp_finite(
            self.look_sensitivity,
            MIN_LOOK_SENSITIVITY,
            MAX_LOOK_SENSITIVITY,
            DEFAULT_LOOK_SENSITIVITY,
        );
        self.rumble_strength = clamp_finite(
            self.rumble_strength,
            MIN_RUMBLE_STRENGTH,
            MAX_RUMBLE_STRENGTH,
            DEFAULT_RUMBLE_STRENGTH,
        );
    }
}

fn clamp_finite(val: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if val.is_finite() {
        val.clamp(min, max)
    } else {
        fallback
    }
}

/// Result returned after rebinding an action, identifying any swapped owner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RebindResult {
    pub action: GameAction,
    pub swapped_with: Option<GameAction>,
}

/// Full player input configuration and revision counter for zero-alloc HUD invalidation.
#[derive(Debug, Clone, PartialEq)]
pub struct InputProfile {
    pub bindings: [ActionBinding; GameAction::COUNT],
    pub settings: InputSettings,
    pub active_preset: ControllerPreset,
    pub revision: u64,
}

impl InputProfile {
    pub fn default_profile() -> Self {
        Self {
            bindings: default_bindings(),
            settings: InputSettings::default(),
            active_preset: ControllerPreset::Default,
            revision: 1,
        }
    }

    #[inline]
    pub fn bump_revision(&mut self) {
        self.revision = self.revision.wrapping_add(1);
    }

    pub fn apply_preset(&mut self, preset: ControllerPreset) {
        apply_preset_to_profile(self, preset);
    }

    pub fn reset_all(&mut self) {
        self.bindings = default_bindings();
        self.settings = InputSettings::default();
        self.active_preset = ControllerPreset::Default;
        self.bump_revision();
    }

    pub fn reset_action(&mut self, action: GameAction) {
        let defaults = default_bindings();
        self.bindings[action.index()] = defaults[action.index()];
        if self.settings.southpaw_sticks && action.is_axis_action() {
            self.sync_move_stick_bindings();
        }
        self.bump_revision();
    }

    /// Toggle southpaw stick layout while keeping `MoveForward..MoveRight` stick bindings
    /// synchronized (`LeftX/Y` <-> `RightX/Y`) so Controls UI badges match live stick mapping.
    pub fn set_southpaw_sticks(&mut self, enabled: bool) {
        if self.settings.southpaw_sticks == enabled {
            return;
        }
        self.settings.southpaw_sticks = enabled;
        self.sync_move_stick_bindings();
        self.bump_revision();
    }

    /// Ensure standard stick bindings on `MoveForward..MoveRight` match `settings.southpaw_sticks`.
    pub fn sync_move_stick_bindings(&mut self) {
        let southpaw = self.settings.southpaw_sticks;
        let pairs: [(GameAction, PadAxis, bool); 4] = [
            (GameAction::MoveForward, if southpaw { PadAxis::RightY } else { PadAxis::LeftY }, false),
            (GameAction::MoveBackward, if southpaw { PadAxis::RightY } else { PadAxis::LeftY }, true),
            (GameAction::MoveLeft, if southpaw { PadAxis::RightX } else { PadAxis::LeftX }, false),
            (GameAction::MoveRight, if southpaw { PadAxis::RightX } else { PadAxis::LeftX }, true),
        ];
        for (action, axis, positive) in pairs {
            let slot = &mut self.bindings[action.index()].gamepad;
            if slot.is_some_and(GamepadBinding::is_stick_axis) {
                *slot = Some(if positive {
                    GamepadBinding::AxisPos(axis)
                } else {
                    GamepadBinding::AxisNeg(axis)
                });
            }
        }
    }

    /// Compact movement stick hint respecting `southpaw_sticks` (`"RS Move"` or `"LS Move"`).
    #[inline]
    pub const fn move_stick_label(&self) -> &'static str {
        if self.settings.southpaw_sticks {
            "RS Move"
        } else {
            "LS Move"
        }
    }

    /// Compact camera look stick hint respecting `southpaw_sticks` (`"LS Look"` or `"RS Look"`).
    #[inline]
    pub const fn look_stick_label(&self) -> &'static str {
        if self.settings.southpaw_sticks {
            "LS Look"
        } else {
            "RS Look"
        }
    }

    /// Resolve the effective gamepad binding for `action` under `family`.
    /// For protected `PauseBack` left at default `East`, Nintendo resolves to physical `South` (`B`).
    #[inline]
    pub fn effective_gamepad_binding(
        &self,
        action: GameAction,
        family: ControllerFamily,
    ) -> Option<GamepadBinding> {
        let raw = self.bindings[action.index()].gamepad?;
        if action == GameAction::PauseBack
            && family == ControllerFamily::Nintendo
            && raw == GamepadBinding::Button(PadButton::East)
        {
            return Some(GamepadBinding::Button(family.ui_cancel_button()));
        }
        Some(raw)
    }

    /// Rebind an action's primary keyboard/mouse binding, smart-swapping with any
    /// non-protected conflicting owner so no action is silently left unbound.
    pub fn rebind_kbm(&mut self, action: GameAction, new_binding: KeyMouseBinding) -> RebindResult {
        if action != GameAction::PauseBack
            && (self.bindings[GameAction::PauseBack.index()].kbm_primary == Some(new_binding)
                || self.bindings[GameAction::PauseBack.index()].kbm_secondary == Some(new_binding))
        {
            return RebindResult {
                action,
                swapped_with: None,
            };
        }

        let old_primary = self.bindings[action.index()].kbm_primary;
        if self.bindings[action.index()].kbm_secondary == Some(new_binding) {
            self.bindings[action.index()].kbm_secondary = old_primary;
            self.bindings[action.index()].kbm_primary = Some(new_binding);
            self.bump_revision();
            return RebindResult {
                action,
                swapped_with: None,
            };
        }

        let mut swapped_with = None;
        for other in GameAction::ALL {
            if other == action || other.is_required_nav() {
                continue;
            }
            let ob = &mut self.bindings[other.index()];
            if ob.kbm_primary == Some(new_binding) {
                ob.kbm_primary = old_primary;
                swapped_with = Some(other);
                break;
            }
            if ob.kbm_secondary == Some(new_binding) {
                ob.kbm_secondary = old_primary;
                swapped_with = Some(other);
                break;
            }
        }

        self.bindings[action.index()].kbm_primary = Some(new_binding);
        self.bump_revision();
        RebindResult {
            action,
            swapped_with,
        }
    }

    /// Rebind an action's gamepad binding, smart-swapping with any non-protected
    /// conflicting owner so gameplay actions are never silently lost.
    pub fn rebind_gamepad(
        &mut self,
        action: GameAction,
        new_binding: GamepadBinding,
    ) -> RebindResult {
        let old_pad = self.bindings[action.index()].gamepad;
        let mut swapped_with = None;

        if !action.is_required_nav() {
            for other in GameAction::ALL {
                if other == action || other.is_required_nav() {
                    continue;
                }
                if self.bindings[other.index()].gamepad == Some(new_binding) {
                    self.bindings[other.index()].gamepad = old_pad;
                    swapped_with = Some(other);
                    break;
                }
            }
        }

        self.bindings[action.index()].gamepad = Some(new_binding);
        self.bump_revision();
        RebindResult {
            action,
            swapped_with,
        }
    }

    /// Clear a binding slot for `action`. Refuses to clear protected navigation actions.
    pub fn unbind(&mut self, action: GameAction, slot: BindingSlot) {
        if action.is_required_nav() {
            return;
        }
        match slot {
            BindingSlot::KeyboardMouse => {
                self.bindings[action.index()].kbm_primary = None;
                self.bindings[action.index()].kbm_secondary = None;
            }
            BindingSlot::Gamepad => {
                self.bindings[action.index()].gamepad = None;
            }
        }
        self.bump_revision();
    }

    /// Zero-allocation badge append into `out` (e.g. `[E]`, `[X]`, `[□]`, `[Hold L3]`, `[Jump]`).
    pub fn write_action_badge(
        &self,
        action: GameAction,
        device: InputDeviceKind,
        family: ControllerFamily,
        out: &mut String,
    ) {
        let binding = &self.bindings[action.index()];
        out.push('[');
        match device {
            InputDeviceKind::KeyboardMouse => {
                if let Some(km) = binding.kbm_primary.or(binding.kbm_secondary) {
                    out.push_str(km.label());
                } else {
                    out.push_str("Unbound");
                }
            }
            InputDeviceKind::Gamepad => {
                if let Some(pad) = self.effective_gamepad_binding(action, family) {
                    out.push_str(pad.label(family));
                } else {
                    out.push_str("Unbound");
                }
            }
            InputDeviceKind::Touch => {
                out.push_str(action.touch_label());
            }
        }
        out.push(']');
    }

    /// Owned badge string for non-hot-path UI labels.
    pub fn action_label(
        &self,
        action: GameAction,
        device: InputDeviceKind,
        family: ControllerFamily,
    ) -> String {
        let mut out = String::with_capacity(12);
        self.write_action_badge(action, device, family, &mut out);
        out
    }

    /// Display label for an action's keyboard/mouse bindings (e.g. `E / LMB` or `Unbound`).
    pub fn binding_label_kbm(&self, action: GameAction) -> String {
        let b = &self.bindings[action.index()];
        match (b.kbm_primary, b.kbm_secondary) {
            (Some(p), Some(s)) => format!("{} / {}", p.label(), s.label()),
            (Some(p), None) => p.label().to_string(),
            (None, Some(s)) => s.label().to_string(),
            (None, None) => "Unbound".to_string(),
        }
    }

    /// Display label for an action's gamepad binding using the resolved controller family.
    pub fn binding_label_gamepad(&self, action: GameAction, family: ControllerFamily) -> String {
        match self.effective_gamepad_binding(action, family) {
            Some(pad) => pad.label(family).to_string(),
            None => "Unbound".to_string(),
        }
    }
}

/// Scaled radial deadzone with response curve exponent and unit-circle clamp.
/// Zero input inside the deadzone; smoothly ramps from 0.0 at deadzone edge to 1.0 at rim.
pub fn shape_stick_2d(raw_x: f32, raw_y: f32, deadzone: f32, curve_exp: f32) -> (f32, f32) {
    if !raw_x.is_finite() || !raw_y.is_finite() {
        return (0.0, 0.0);
    }
    let dz = clamp_finite(deadzone, MIN_DEADZONE, MAX_DEADZONE, DEFAULT_DEADZONE);
    let exp = if curve_exp.is_finite() && curve_exp > 0.0 {
        curve_exp
    } else {
        1.0
    };

    let mag_sq = raw_x * raw_x + raw_y * raw_y;
    if mag_sq <= dz * dz || mag_sq <= f32::EPSILON {
        return (0.0, 0.0);
    }
    let mag = mag_sq.sqrt();
    let clamped_mag = mag.min(1.0);
    let norm = ((clamped_mag - dz) / (1.0 - dz)).clamp(0.0, 1.0);
    let shaped = norm.powf(exp);
    let scale = shaped / mag;
    (raw_x * scale, raw_y * scale)
}

/// Digital direction auto-repeater for menu navigation (immediate edge, delayed repeat).
#[derive(Debug, Clone, Copy)]
pub struct NavRepeater {
    last_dir: (i8, i8),
    hold_timer_secs: f32,
    repeating: bool,
}

impl Default for NavRepeater {
    fn default() -> Self {
        Self::new()
    }
}

impl NavRepeater {
    pub const fn new() -> Self {
        Self {
            last_dir: (0, 0),
            hold_timer_secs: 0.0,
            repeating: false,
        }
    }

    /// Update with current discrete direction `(-1..=1, -1..=1)` and delta time.
    /// Emits direction immediately on change, then after `0.38s`, then every `0.12s`.
    pub fn update(&mut self, dir_x: i8, dir_y: i8, dt_secs: f32) -> (i8, i8) {
        let dir = (dir_x.clamp(-1, 1), dir_y.clamp(-1, 1));
        if dir == (0, 0) {
            self.last_dir = (0, 0);
            self.hold_timer_secs = 0.0;
            self.repeating = false;
            return (0, 0);
        }
        if dir != self.last_dir {
            self.last_dir = dir;
            self.hold_timer_secs = NAV_INITIAL_DELAY_SECS;
            self.repeating = false;
            return dir;
        }
        let dt = if dt_secs.is_finite() {
            dt_secs.max(0.0)
        } else {
            0.0
        };
        self.hold_timer_secs -= dt;
        if self.hold_timer_secs <= 0.0 {
            self.repeating = true;
            self.hold_timer_secs += NAV_REPEAT_INTERVAL_SECS;
            if self.hold_timer_secs <= 0.0 {
                self.hold_timer_secs = NAV_REPEAT_INTERVAL_SECS;
            }
            return dir;
        }
        (0, 0)
    }

    pub fn is_repeating(&self) -> bool {
        self.repeating
    }

    /// Clear any latched direction and repeat timers (called on controller disconnect).
    pub fn reset(&mut self) {
        self.last_dir = (0, 0);
        self.hold_timer_secs = 0.0;
        self.repeating = false;
    }
}
