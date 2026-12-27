//! Pure Rust zero-allocation per-frame touch control input accumulator and merge helpers
//! (Godot-free).

use crate::game::input::actions::GameAction;

/// Zero-allocation snapshot of virtual on-screen touch controls fed into `InputManager`
/// and merged into `FrameInputSnapshot` on the fixed `60 Hz` physics step.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TouchFrameInput {
    /// Virtual thumbstick horizontal axis in `[-1.0, 1.0]` (`-1` = left, `+1` = right).
    pub move_x: f32,
    /// Virtual thumbstick vertical axis in `[-1.0, 1.0]` (`-1` = forward/up, `+1` = backward/down).
    pub move_z: f32,
    /// Accumulated touch-drag camera look delta in screen pixels since the last physics tick.
    pub look_delta_x_px: f32,
    /// Accumulated touch-drag camera look delta in screen pixels since the last physics tick.
    pub look_delta_y_px: f32,
    /// Analog sprint/ride boost in `[0.0, 1.0]` (e.g. outer stick ring or Sprint hold).
    pub throttle_boost: f32,
    /// Bitmask of currently held gameplay actions (`1u32 << action.index()`).
    pub held_mask: u32,
    /// Bitmask of one-shot tapped actions triggered since the last physics tick so brief
    /// taps between `60 Hz` steps are never dropped.
    pub pulse_mask: u32,
    /// True while any virtual touch control is actively touched or emitting a pulse.
    pub active: bool,
}

impl TouchFrameInput {
    pub const ZERO: Self = Self {
        move_x: 0.0,
        move_z: 0.0,
        look_delta_x_px: 0.0,
        look_delta_y_px: 0.0,
        throttle_boost: 0.0,
        held_mask: 0,
        pulse_mask: 0,
        active: false,
    };

    #[inline]
    pub const fn set_held(&mut self, action: GameAction, held: bool) {
        let bit = 1u32 << action.index();
        if held {
            self.held_mask |= bit;
        } else {
            self.held_mask &= !bit;
        }
    }

    #[inline]
    pub const fn trigger_pulse(&mut self, action: GameAction) {
        self.pulse_mask |= 1u32 << action.index();
        self.active = true;
    }

    #[inline]
    pub const fn is_held(&self, action: GameAction) -> bool {
        (self.held_mask & (1u32 << action.index())) != 0
    }

    #[inline]
    pub const fn has_pulse(&self, action: GameAction) -> bool {
        (self.pulse_mask & (1u32 << action.index())) != 0
    }

    /// Replace continuous fields (`move_x/z`, `throttle_boost`, `held_mask`, `active`) from an
    /// updated touch overlay frame while preserving/accumulating transient pulses and look deltas
    /// until the next `60 Hz` physics step drains them.
    pub fn apply_frame(&mut self, next: Self) {
        self.move_x = sanitize_axis(next.move_x, -1.0, 1.0);
        self.move_z = sanitize_axis(next.move_z, -1.0, 1.0);
        self.throttle_boost = sanitize_axis(next.throttle_boost, 0.0, 1.0);
        self.held_mask = next.held_mask;
        self.pulse_mask |= next.pulse_mask;
        self.add_look_delta(next.look_delta_x_px, next.look_delta_y_px);
        self.active = next.active
            || self.held_mask != 0
            || self.pulse_mask != 0
            || self.move_x.abs() > 0.0
            || self.move_z.abs() > 0.0;
    }

    /// Accumulate touch-drag look delta in pixels (finite-guarded).
    pub fn add_look_delta(&mut self, dx_px: f32, dy_px: f32) {
        if dx_px.is_finite() {
            self.look_delta_x_px += dx_px;
        }
        if dy_px.is_finite() {
            self.look_delta_y_px += dy_px;
        }
    }

    /// Return the combined held + one-shot pulse bitmask for the current physics tick.
    #[inline]
    pub const fn effective_held_mask(&self) -> u32 {
        self.held_mask | self.pulse_mask
    }

    /// Consume and zero one-shot pulses and accumulated look deltas after `step_physics` reads them.
    pub fn drain_transients(&mut self) -> (f32, f32, u32) {
        let dx = if self.look_delta_x_px.is_finite() {
            self.look_delta_x_px
        } else {
            0.0
        };
        let dy = if self.look_delta_y_px.is_finite() {
            self.look_delta_y_px
        } else {
            0.0
        };
        let pulses = self.pulse_mask;
        self.look_delta_x_px = 0.0;
        self.look_delta_y_px = 0.0;
        self.pulse_mask = 0;
        self.active = self.held_mask != 0 || self.move_x.abs() > 0.0 || self.move_z.abs() > 0.0;
        (dx, dy, pulses)
    }

    /// Immediately zero every continuous and transient field (called on hide/modal/BT connect).
    pub fn clear(&mut self) {
        *self = Self::ZERO;
    }
}

#[inline]
fn sanitize_axis(v: f32, min: f32, max: f32) -> f32 {
    if v.is_finite() {
        v.clamp(min, max)
    } else {
        0.0
    }
}
