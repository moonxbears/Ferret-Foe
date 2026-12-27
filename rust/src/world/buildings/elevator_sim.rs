//! Pure-Rust (Godot-free) elevator shaft state machine and kinematics simulation.
//!
//! Coordinates are building-local meters (`+Y` up, XZ floor plane). The hoistway doorway always
//! faces `+Z` (`door_z_m = shaft_center_xz[1] + shaft_size_xz[1] * 0.5`). `cab_y_m` tracks the
//! exact target floor surface elevation (`floor_heights_m[f]`); the Godot bridge adds
//! [`ELEVATOR_CAB_FLOOR_OFFSET_M`] for the cab floor deck top surface.
//!
//! Hot-path invariant: [`ElevatorShaftSim::step`] performs zero heap allocations.

/// Outer X width of the elevator shaft enclosure in building-local meters.
pub const ELEVATOR_SHAFT_WIDTH_M: f32 = 2.00;
/// Outer Z depth of the elevator shaft enclosure in building-local meters.
pub const ELEVATOR_SHAFT_DEPTH_M: f32 = 2.00;
/// Structural wall thickness of the elevator shaft enclosure in meters.
pub const ELEVATOR_WALL_THICK_M: f32 = 0.14;
/// Clear opening width of the `+Z` hoistway and cab doorway in meters.
pub const ELEVATOR_DOOR_WIDTH_M: f32 = 1.36;
/// Clear opening height of the `+Z` hoistway and cab doorway in meters.
pub const ELEVATOR_DOOR_HEIGHT_M: f32 = 2.30;
/// Clear interior half-width of the elevator cab along local X in meters.
pub const ELEVATOR_CAB_INNER_HALF_W_M: f32 = 0.80;
/// Clear interior half-depth of the elevator cab along local Z in meters.
pub const ELEVATOR_CAB_INNER_HALF_D_M: f32 = 0.80;
/// Clear interior ceiling height inside the elevator cab in meters.
pub const ELEVATOR_CAB_CLEAR_H_M: f32 = 2.40;
/// Vertical offset of the cab deck top surface above `floor_heights_m[f]` in meters.
pub const ELEVATOR_CAB_FLOOR_OFFSET_M: f32 = 0.024;
/// Horizontal interaction radius from the `+Z` doorway/call panel on each floor in meters.
pub const ELEVATOR_CALL_INTERACT_RADIUS_M: f32 = 2.40;

/// Full slide duration for opening or closing the elevator doors in seconds.
pub const ELEVATOR_DOOR_OPEN_SECS: f32 = 0.60;
/// Default duration the doors hold open after arrival or safety reset in seconds.
pub const ELEVATOR_DOOR_HOLD_SECS: f32 = 5.0;
/// Wait duration at an unmounted destination floor before requesting a sync mount in seconds.
pub const ELEVATOR_WAIT_SYNC_LOAD_SECS: f32 = 0.20;

/// Minimum floor count that enables express vertical speed and acceleration.
pub const ELEVATOR_EXPRESS_FLOOR_THRESHOLD: usize = 12;
/// Maximum vertical cruise speed for standard buildings (`floor_count < 12`) in m/s.
pub const ELEVATOR_STANDARD_MAX_SPEED_MPS: f32 = 6.5;
/// Vertical acceleration/deceleration magnitude for standard buildings in m/s².
pub const ELEVATOR_STANDARD_ACCEL_MPS2: f32 = 6.0;
/// Maximum vertical cruise speed for express towers (`floor_count >= 12`) in m/s.
pub const ELEVATOR_EXPRESS_MAX_SPEED_MPS: f32 = 11.0;
/// Vertical acceleration/deceleration magnitude for express towers in m/s².
pub const ELEVATOR_EXPRESS_ACCEL_MPS2: f32 = 8.0;

/// Alignment tolerance between `cab_y_m` and a floor's elevation for open doors in meters.
pub const ELEVATOR_FLOOR_ALIGN_TOL_M: f32 = 0.05;

const ELEVATOR_ARRIVE_POS_TOL_M: f32 = 0.002;
const ELEVATOR_ARRIVE_VEL_TOL_MPS: f32 = 0.02;
const ELEVATOR_DOORWAY_HALF_W_EXTRA_M: f32 = 0.06;
const ELEVATOR_DOORWAY_INNER_MARGIN_M: f32 = 0.25;
const ELEVATOR_DOORWAY_OUTER_MARGIN_M: f32 = 0.45;
const ELEVATOR_DOORWAY_HEIGHT_EXTRA_M: f32 = 0.15;
const ELEVATOR_CALL_VERT_MIN_M: f32 = -0.5;
const ELEVATOR_CALL_VERT_MAX_M: f32 = 2.6;
const ELEVATOR_CAB_FLOOR_ENTER_TOL_M: f32 = -0.25;
const ELEVATOR_CALL_PANEL_Z_BACK_TOL_M: f32 = 0.10;
const ELEVATOR_CALL_PANEL_X_INSET_M: f32 = 0.16;
const ELEVATOR_CALL_PANEL_HEIGHT_M: f32 = 1.15;
const ELEVATOR_CALL_PANEL_Z_OUTSET_M: f32 = 0.06;
const ELEVATOR_MAX_STEP_DT_SECS: f32 = 0.5;

/// High-level state machine phase for one elevator shaft.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ElevatorPhase {
    /// Parked at a floor with both cab and hoistway doors fully closed.
    IdleClosed,
    /// Doors actively sliding open at `cab_floor_idx`.
    DoorsOpening,
    /// Doors fully open and counting down `door_hold_secs`.
    DoorsOpen,
    /// Doors actively sliding shut before idling or departing.
    DoorsClosing,
    /// Cab travelling vertically toward `target_floor_idx` with all doors shut.
    Moving,
    /// Cab arrived at exact `target_floor_idx` elevation, waiting for destination floor mount.
    WaitingForFloorLoad,
}

impl ElevatorPhase {
    /// Canonical lowercase phase identifier shared with runtime telemetry and tests.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::IdleClosed => "idle_closed",
            Self::DoorsOpening => "doors_opening",
            Self::DoorsOpen => "doors_open",
            Self::DoorsClosing => "doors_closing",
            Self::Moving => "moving",
            Self::WaitingForFloorLoad => "waiting_for_floor_load",
        }
    }

    /// Compact wire-safe `u8` representation matching [`Self::from_u8`].
    pub const fn to_u8(self) -> u8 {
        match self {
            Self::IdleClosed => 0,
            Self::DoorsOpening => 1,
            Self::DoorsOpen => 2,
            Self::DoorsClosing => 3,
            Self::Moving => 4,
            Self::WaitingForFloorLoad => 5,
        }
    }

    /// Decode a compact `u8` back to [`ElevatorPhase`].
    pub const fn from_u8(raw: u8) -> Option<Self> {
        match raw {
            0 => Some(Self::IdleClosed),
            1 => Some(Self::DoorsOpening),
            2 => Some(Self::DoorsOpen),
            3 => Some(Self::DoorsClosing),
            4 => Some(Self::Moving),
            5 => Some(Self::WaitingForFloorLoad),
            _ => None,
        }
    }
}

/// Pure-Rust decoupled elevator shaft sync payload (converted to/from `net::ElevatorNetState` in `app.rs`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ElevatorSyncSample {
    pub building_idx: u16,
    pub cab_y_m: f32,
    pub door_open_frac: f32,
    pub target_floor: u8,
    pub phase: u8,
}

/// Zero-allocation audio event tags emitted by elevator interactions and state transitions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ElevatorAudioCue {
    /// Arrival bell chime.
    Ding,
    /// Pneumatic door opening slide.
    DoorOpen,
    /// Pneumatic door closing slide.
    DoorClose,
    /// Tactile button press click.
    ButtonClick,
}

/// Speed and timing configuration for one elevator shaft.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ElevatorConfig {
    /// Maximum vertical cruise speed in m/s.
    pub max_speed_mps: f32,
    /// Vertical acceleration and braking magnitude in m/s².
    pub accel_mps2: f32,
    /// Duration for doors to slide from fully closed to fully open (or reverse) in seconds.
    pub door_open_secs: f32,
    /// Default dwell time doors stay open at a floor in seconds.
    pub door_hold_secs: f32,
    /// Grace wait before requesting synchronous floor mounting when a destination is unloaded.
    pub wait_sync_load_secs: f32,
}

impl ElevatorConfig {
    /// Returns the canonical standard or express profile for a building with `floor_count` floors.
    pub const fn for_floor_count(floor_count: usize) -> Self {
        let (max_speed_mps, accel_mps2) = if floor_count >= ELEVATOR_EXPRESS_FLOOR_THRESHOLD {
            (ELEVATOR_EXPRESS_MAX_SPEED_MPS, ELEVATOR_EXPRESS_ACCEL_MPS2)
        } else {
            (ELEVATOR_STANDARD_MAX_SPEED_MPS, ELEVATOR_STANDARD_ACCEL_MPS2)
        };
        Self {
            max_speed_mps,
            accel_mps2,
            door_open_secs: ELEVATOR_DOOR_OPEN_SECS,
            door_hold_secs: ELEVATOR_DOOR_HOLD_SECS,
            wait_sync_load_secs: ELEVATOR_WAIT_SYNC_LOAD_SECS,
        }
    }
}

/// Per-tick kinematic and state-transition output from [`ElevatorShaftSim::step`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ElevatorStepResult {
    /// Cab base elevation before this tick in building-local meters.
    pub old_cab_y_m: f32,
    /// Cab base elevation after this tick in building-local meters.
    pub new_cab_y_m: f32,
    /// Exact vertical displacement (`new_cab_y_m - old_cab_y_m`) in meters.
    pub dy_m: f32,
    /// Signed vertical cab velocity at end of tick in m/s.
    pub vel_y_mps: f32,
    /// Door opening fraction (`0.0` closed, `1.0` open).
    pub door_open_frac: f32,
    /// Set to `Some(target_floor_idx)` when waiting too long for an unmounted destination floor.
    pub need_sync_load_floor: Option<usize>,
    /// Floor index that the streaming scheduler should preload and pin while en route or waiting.
    pub priority_floor: Option<usize>,
    /// `true` on the tick the cab arrives at a mounted floor and chimes.
    pub ding: bool,
    /// `true` on ticks where doors begin opening or closing.
    pub door_sfx: bool,
}

/// Pure-Rust simulation state for a single vertical elevator shaft serving `N` floors.
#[derive(Clone, Debug)]
pub struct ElevatorShaftSim {
    /// Building-local `(x, z)` shaft center in meters.
    pub shaft_center_xz: [f32; 2],
    /// Building-local `(width_x, depth_z)` outer shaft size in meters.
    pub shaft_size_xz: [f32; 2],
    /// Sorted ascending building-local floor surface elevations in meters.
    pub floor_heights_m: Vec<f32>,
    /// Tuned velocity and door-timing configuration.
    pub config: ElevatorConfig,
    /// Current nearest floor index matching `cab_y_m`.
    pub cab_floor_idx: usize,
    /// Active destination floor index (`0..floor_heights_m.len()`).
    pub target_floor_idx: usize,
    /// Exact cab base elevation in building-local meters (add `ELEVATOR_CAB_FLOOR_OFFSET_M` for deck top).
    pub cab_y_m: f32,
    /// Current signed vertical cab velocity in m/s.
    pub cab_vel_y_mps: f32,
    /// Current state-machine phase.
    pub phase: ElevatorPhase,
    /// Shared cab/active-hoistway door openness fraction (`0.0..=1.0`).
    pub door_open_frac: f32,
    /// Remaining open-door dwell timer in seconds.
    pub door_hold_secs: f32,
    /// Elapsed wait time in [`ElevatorPhase::WaitingForFloorLoad`] in seconds.
    pub wait_load_secs: f32,
    /// Optional follow-up floor requested while already moving or closing.
    pub queued_floor: Option<usize>,
    /// Exterior floor index whose call indicator lamp is lit, if any.
    pub call_lit_floor: Option<usize>,
    /// Current/last commanded travel direction (`-1` down, `0` idle, `+1` up).
    pub last_move_dir: i8,
    pending_door_cue: Option<ElevatorAudioCue>,
}

impl ElevatorShaftSim {
    /// Constructs a new simulation parked closed on Floor `0`.
    ///
    /// Returns `None` if `floor_heights_m` is empty, contains non-finite values, or shaft
    /// dimensions/coordinates are non-finite or non-positive.
    pub fn new(
        shaft_center_xz: [f32; 2],
        shaft_size_xz: [f32; 2],
        floor_heights_m: Vec<f32>,
    ) -> Option<Self> {
        let valid_geom = shaft_center_xz.iter().all(|v| v.is_finite())
            && shaft_size_xz.iter().all(|v| v.is_finite() && *v > 0.0)
            && !floor_heights_m.is_empty()
            && floor_heights_m.iter().all(|v| v.is_finite());
        if !valid_geom {
            return None;
        }
        let config = ElevatorConfig::for_floor_count(floor_heights_m.len());
        let cab_y_m = floor_heights_m[0];
        Some(Self {
            shaft_center_xz,
            shaft_size_xz,
            floor_heights_m,
            config,
            cab_floor_idx: 0,
            target_floor_idx: 0,
            cab_y_m,
            cab_vel_y_mps: 0.0,
            phase: ElevatorPhase::IdleClosed,
            door_open_frac: 0.0,
            door_hold_secs: 0.0,
            wait_load_secs: 0.0,
            queued_floor: None,
            call_lit_floor: None,
            last_move_dir: 0,
            pending_door_cue: None,
        })
    }

    /// Number of floors served by this shaft.
    #[inline]
    pub fn floor_count(&self) -> usize {
        self.floor_heights_m.len()
    }

    /// Building-local floor surface elevation for `floor_idx`, if valid.
    #[inline]
    pub fn floor_y_m(&self, floor_idx: usize) -> Option<f32> {
        self.floor_heights_m.get(floor_idx).copied()
    }

    /// Current walkable top surface elevation of the cab deck in building-local meters.
    #[inline]
    pub fn cab_floor_top_y_m(&self) -> f32 {
        self.cab_y_m + ELEVATOR_CAB_FLOOR_OFFSET_M
    }

    /// Building-local Z plane of the `+Z` doorway opening.
    #[inline]
    pub fn door_z_m(&self) -> f32 {
        self.shaft_center_xz[1] + self.shaft_size_xz[1] * 0.5
    }

    /// Building-local position of the decorative call-button panel on `floor_idx`.
    pub fn call_panel_local_pos(&self, floor_idx: usize) -> Option<[f32; 3]> {
        let floor_y_m = self.floor_y_m(floor_idx)?;
        let max_x_m = self.shaft_center_xz[0] + self.shaft_size_xz[0] * 0.5;
        let max_z_m = self.door_z_m();
        Some([
            max_x_m - ELEVATOR_CALL_PANEL_X_INSET_M,
            floor_y_m + ELEVATOR_CALL_PANEL_HEIGHT_M,
            max_z_m + ELEVATOR_CALL_PANEL_Z_OUTSET_M,
        ])
    }

    /// Returns the floor index the streaming scheduler should pin while doors close or cab travels.
    pub fn priority_floor(&self) -> Option<usize> {
        match self.phase {
            ElevatorPhase::DoorsClosing
            | ElevatorPhase::Moving
            | ElevatorPhase::WaitingForFloorLoad => Some(self.target_floor_idx),
            ElevatorPhase::IdleClosed
            | ElevatorPhase::DoorsOpening
            | ElevatorPhase::DoorsOpen => None,
        }
    }

    /// Returns `true` when `local_pos` lies inside the cab interior volume at the current `cab_y_m`.
    pub fn is_point_inside_cab_local(&self, local_pos: [f32; 3]) -> bool {
        let dx = (local_pos[0] - self.shaft_center_xz[0]).abs();
        let dz = (local_pos[2] - self.shaft_center_xz[1]).abs();
        let dy = local_pos[1] - self.cab_floor_top_y_m();
        dx <= ELEVATOR_CAB_INNER_HALF_W_M
            && dz <= ELEVATOR_CAB_INNER_HALF_D_M
            && dy >= ELEVATOR_CAB_FLOOR_ENTER_TOL_M
            && dy <= ELEVATOR_CAB_CLEAR_H_M
    }

    /// Returns `true` when `local_pos` occupies the active doorway threshold at `cab_floor_idx`.
    pub fn is_point_in_doorway_local(&self, local_pos: [f32; 3]) -> bool {
        if !self.is_cab_aligned_at(self.cab_floor_idx) {
            return false;
        }
        let door_z_m = self.door_z_m();
        let half_w_m = ELEVATOR_DOOR_WIDTH_M * 0.5 + ELEVATOR_DOORWAY_HALF_W_EXTRA_M;
        let dx = (local_pos[0] - self.shaft_center_xz[0]).abs();
        let dy = local_pos[1] - self.cab_y_m;
        dx <= half_w_m
            && local_pos[2] >= door_z_m - ELEVATOR_DOORWAY_INNER_MARGIN_M
            && local_pos[2] <= door_z_m + ELEVATOR_DOORWAY_OUTER_MARGIN_M
            && dy >= ELEVATOR_CALL_VERT_MIN_M
            && dy <= ELEVATOR_DOOR_HEIGHT_M + ELEVATOR_DOORWAY_HEIGHT_EXTRA_M
    }

    /// Returns `Some(floor_idx)` when `local_pos` is outside the shaft cavity and within
    /// [`ELEVATOR_CALL_INTERACT_RADIUS_M`] of the `+Z` doorway/call panel on that floor.
    pub fn is_point_near_call_panel_local(&self, local_pos: [f32; 3]) -> Option<usize> {
        let half_w = self.shaft_size_xz[0] * 0.5;
        let half_d = self.shaft_size_xz[1] * 0.5;
        let inner_half_w = (half_w - ELEVATOR_WALL_THICK_M).max(0.0);
        let inner_half_d = (half_d - ELEVATOR_WALL_THICK_M).max(0.0);
        let dx_center = (local_pos[0] - self.shaft_center_xz[0]).abs();
        let dz_center = (local_pos[2] - self.shaft_center_xz[1]).abs();
        if dx_center < inner_half_w && dz_center < inner_half_d {
            return None;
        }

        let door_z_m = self.shaft_center_xz[1] + half_d;
        if local_pos[2] < door_z_m - ELEVATOR_CALL_PANEL_Z_BACK_TOL_M {
            return None;
        }
        let dist_xz = (local_pos[0] - self.shaft_center_xz[0]).hypot(local_pos[2] - door_z_m);
        if dist_xz > ELEVATOR_CALL_INTERACT_RADIUS_M {
            return None;
        }

        let mut best_floor: Option<(usize, f32)> = None;
        for (idx, &floor_y_m) in self.floor_heights_m.iter().enumerate() {
            let dy = local_pos[1] - floor_y_m;
            if !(ELEVATOR_CALL_VERT_MIN_M..=ELEVATOR_CALL_VERT_MAX_M).contains(&dy) {
                continue;
            }
            let err = dy.abs();
            if best_floor.is_none_or(|(_, best_err)| err < best_err) {
                best_floor = Some((idx, err));
            }
        }
        best_floor.map(|(idx, _)| idx)
    }

    /// Returns the hoistway door open fraction for `floor_idx`.
    ///
    /// Returns `0.0` for every floor except the aligned cab floor during an active door phase, so
    /// all other floors' hoistway doors remain solidly shut.
    pub fn floor_door_open_frac(&self, floor_idx: usize) -> f32 {
        let door_active = matches!(
            self.phase,
            ElevatorPhase::DoorsOpening | ElevatorPhase::DoorsOpen | ElevatorPhase::DoorsClosing
        );
        if door_active && floor_idx == self.cab_floor_idx && self.is_cab_aligned_at(floor_idx) {
            self.door_open_frac
        } else {
            0.0
        }
    }

    /// Requests the elevator from an exterior hall call panel on `floor_idx`.
    ///
    /// Returns `false` if `floor_idx` is out of bounds.
    pub fn call_to_floor(&mut self, floor_idx: usize) -> bool {
        if floor_idx >= self.floor_heights_m.len() {
            return false;
        }

        let at_floor = !matches!(
            self.phase,
            ElevatorPhase::Moving | ElevatorPhase::WaitingForFloorLoad
        ) && self.cab_floor_idx == floor_idx
            && self.is_cab_aligned_at(floor_idx);

        if at_floor {
            if self.call_lit_floor == Some(floor_idx) {
                self.call_lit_floor = None;
            }
            self.target_floor_idx = floor_idx;
            self.last_move_dir = 0;
            match self.phase {
                ElevatorPhase::IdleClosed => {
                    self.phase = ElevatorPhase::DoorsOpening;
                    self.pending_door_cue = Some(ElevatorAudioCue::DoorOpen);
                }
                ElevatorPhase::DoorsOpening | ElevatorPhase::DoorsOpen => {
                    self.door_hold_secs = self.config.door_hold_secs;
                }
                ElevatorPhase::DoorsClosing => {
                    self.phase = ElevatorPhase::DoorsOpening;
                    self.pending_door_cue = Some(ElevatorAudioCue::DoorOpen);
                    self.door_hold_secs = self.config.door_hold_secs;
                }
                ElevatorPhase::Moving | ElevatorPhase::WaitingForFloorLoad => {}
            }
            return true;
        }

        self.call_lit_floor = Some(floor_idx);
        match self.phase {
            ElevatorPhase::IdleClosed => {
                self.target_floor_idx = floor_idx;
                self.update_move_dir();
                self.phase = ElevatorPhase::Moving;
            }
            ElevatorPhase::DoorsOpening | ElevatorPhase::DoorsOpen => {
                self.target_floor_idx = floor_idx;
                self.update_move_dir();
                self.phase = ElevatorPhase::DoorsClosing;
                self.pending_door_cue = Some(ElevatorAudioCue::DoorClose);
            }
            ElevatorPhase::DoorsClosing => {
                if self.target_floor_idx == self.cab_floor_idx {
                    self.target_floor_idx = floor_idx;
                    self.update_move_dir();
                } else if self.target_floor_idx != floor_idx {
                    self.queued_floor = Some(floor_idx);
                }
            }
            ElevatorPhase::Moving | ElevatorPhase::WaitingForFloorLoad => {
                if self.target_floor_idx != floor_idx {
                    self.queued_floor = Some(floor_idx);
                }
            }
        }
        true
    }

    /// Selects a destination floor from inside the cab (supports safe mid-transit redirects).
    ///
    /// Returns `false` if `floor_idx` is out of bounds.
    pub fn select_floor(&mut self, floor_idx: usize) -> bool {
        if floor_idx >= self.floor_heights_m.len() {
            return false;
        }
        self.queued_floor = None;

        let at_floor = !matches!(
            self.phase,
            ElevatorPhase::Moving | ElevatorPhase::WaitingForFloorLoad
        ) && self.cab_floor_idx == floor_idx
            && self.is_cab_aligned_at(floor_idx);

        if at_floor {
            if self.call_lit_floor == Some(floor_idx) {
                self.call_lit_floor = None;
            }
            self.target_floor_idx = floor_idx;
            self.last_move_dir = 0;
            match self.phase {
                ElevatorPhase::IdleClosed | ElevatorPhase::DoorsClosing => {
                    self.phase = ElevatorPhase::DoorsOpening;
                    self.pending_door_cue = Some(ElevatorAudioCue::DoorOpen);
                    self.door_hold_secs = self.config.door_hold_secs;
                }
                ElevatorPhase::DoorsOpening | ElevatorPhase::DoorsOpen => {
                    self.door_hold_secs = self.config.door_hold_secs;
                }
                ElevatorPhase::Moving | ElevatorPhase::WaitingForFloorLoad => {}
            }
            return true;
        }

        if matches!(
            self.phase,
            ElevatorPhase::Moving | ElevatorPhase::WaitingForFloorLoad
        ) && self.target_floor_idx == floor_idx
        {
            return true;
        }

        self.target_floor_idx = floor_idx;
        self.update_move_dir();
        match self.phase {
            ElevatorPhase::IdleClosed => {
                self.phase = ElevatorPhase::Moving;
            }
            ElevatorPhase::DoorsOpening | ElevatorPhase::DoorsOpen => {
                self.phase = ElevatorPhase::DoorsClosing;
                self.pending_door_cue = Some(ElevatorAudioCue::DoorClose);
            }
            ElevatorPhase::DoorsClosing | ElevatorPhase::Moving => {}
            ElevatorPhase::WaitingForFloorLoad => {
                self.wait_load_secs = 0.0;
                self.phase = ElevatorPhase::Moving;
            }
        }
        true
    }

    /// Export a compact Host-authoritative sync snapshot for `building_idx`.
    pub fn export_sync_sample(&self, building_idx: usize) -> ElevatorSyncSample {
        ElevatorSyncSample {
            building_idx: building_idx.min(u16::MAX as usize) as u16,
            cab_y_m: self.cab_y_m,
            door_open_frac: self.door_open_frac,
            target_floor: self.target_floor_idx.min(u8::MAX as usize) as u8,
            phase: self.phase.to_u8(),
        }
    }

    /// Apply or interpolate a remote Host sync sample safely within shaft elevation bounds.
    /// Returns exact vertical cab displacement `dy_m` for carrying standing/ragdolled riders.
    pub fn apply_sync_sample(&mut self, sample: ElevatorSyncSample, interp_alpha: f32) -> f32 {
        let old_y = self.cab_y_m;
        let min_y = self.floor_heights_m.first().copied().unwrap_or(0.0);
        let max_y = self.floor_heights_m.last().copied().unwrap_or(min_y);
        let target_y = if sample.cab_y_m.is_finite() {
            sample.cab_y_m.clamp(min_y, max_y)
        } else {
            old_y
        };
        let target_door = if sample.door_open_frac.is_finite() {
            sample.door_open_frac.clamp(0.0, 1.0)
        } else {
            self.door_open_frac
        };
        let alpha = if interp_alpha.is_finite() {
            interp_alpha.clamp(0.0, 1.0)
        } else {
            1.0
        };
        let next_y = if (target_y - old_y).abs() > 2.5 {
            target_y
        } else {
            old_y + (target_y - old_y) * alpha
        };
        let next_door = if (target_door - self.door_open_frac).abs() > 0.65 {
            target_door
        } else {
            self.door_open_frac + (target_door - self.door_open_frac) * alpha
        };
        let max_floor = self.floor_heights_m.len().saturating_sub(1);
        let target_floor = usize::from(sample.target_floor).min(max_floor);
        if let Some(phase) = ElevatorPhase::from_u8(sample.phase) {
            self.phase = phase;
        }
        self.cab_y_m = next_y;
        self.door_open_frac = next_door;
        self.target_floor_idx = target_floor;
        self.cab_floor_idx = self.nearest_floor_index(next_y);
        self.update_move_dir();
        let dy = next_y - old_y;
        self.cab_vel_y_mps = 0.0;
        dy
    }

    /// Abort a stalled `WaitingForFloorLoad` wait after exhausting sync-load retries,
    /// redirecting to `fallback_floor` (when valid & mounted) or parking closed cleanly.
    pub fn abort_waiting_for_floor_load(&mut self, fallback_floor: Option<usize>) {
        self.wait_load_secs = 0.0;
        self.queued_floor = None;
        self.cab_vel_y_mps = 0.0;
        self.door_open_frac = 0.0;
        if let Some(fb) = fallback_floor
            && fb < self.floor_heights_m.len()
        {
            self.target_floor_idx = fb;
            if self.is_cab_aligned_at(fb) {
                self.cab_floor_idx = fb;
                self.cab_y_m = self.floor_heights_m[fb];
                self.last_move_dir = 0;
                self.phase = ElevatorPhase::DoorsOpening;
            } else {
                self.update_move_dir();
                self.phase = ElevatorPhase::Moving;
            }
        } else {
            self.last_move_dir = 0;
            self.phase = ElevatorPhase::IdleClosed;
        }
    }

    /// Advances the elevator state machine and trapezoidal vertical kinematics by `dt_secs`.
    pub fn step(
        &mut self,
        dt_secs: f32,
        target_floor_mounted: bool,
        ferret_in_doorway: bool,
    ) -> ElevatorStepResult {
        let old_cab_y_m = self.cab_y_m;
        if !dt_secs.is_finite() || dt_secs <= 0.0 {
            return ElevatorStepResult {
                old_cab_y_m,
                new_cab_y_m: old_cab_y_m,
                dy_m: 0.0,
                vel_y_mps: self.cab_vel_y_mps,
                door_open_frac: self.door_open_frac,
                need_sync_load_floor: None,
                priority_floor: self.priority_floor(),
                ding: false,
                door_sfx: false,
            };
        }

        let dt = dt_secs.min(ELEVATOR_MAX_STEP_DT_SECS);
        let mut ding = false;
        let mut door_sfx = self.pending_door_cue.take().is_some();
        let mut need_sync_load_floor = None;

        match self.phase {
            ElevatorPhase::IdleClosed => {
                self.cab_vel_y_mps = 0.0;
                self.door_open_frac = 0.0;
                if let Some(queued) = self.queued_floor.take() {
                    if queued != self.cab_floor_idx {
                        self.target_floor_idx = queued;
                        self.update_move_dir();
                        self.phase = ElevatorPhase::Moving;
                    }
                }
            }
            ElevatorPhase::DoorsOpening => {
                self.cab_vel_y_mps = 0.0;
                let rate = self.config.door_open_secs.max(0.05).recip();
                self.door_open_frac = (self.door_open_frac + dt * rate).min(1.0);
                if self.door_open_frac >= 1.0 {
                    self.phase = ElevatorPhase::DoorsOpen;
                    self.door_hold_secs = self.config.door_hold_secs;
                }
            }
            ElevatorPhase::DoorsOpen => {
                self.cab_vel_y_mps = 0.0;
                self.door_open_frac = 1.0;
                if ferret_in_doorway {
                    self.door_hold_secs = self.config.door_hold_secs;
                } else {
                    self.door_hold_secs -= dt;
                    if self.door_hold_secs <= 0.0 {
                        if self.target_floor_idx == self.cab_floor_idx {
                            if let Some(queued) = self.queued_floor.take() {
                                self.target_floor_idx = queued;
                                self.update_move_dir();
                            }
                        }
                        self.phase = ElevatorPhase::DoorsClosing;
                        door_sfx = true;
                    }
                }
            }
            ElevatorPhase::DoorsClosing => {
                self.cab_vel_y_mps = 0.0;
                if ferret_in_doorway {
                    self.phase = ElevatorPhase::DoorsOpening;
                    self.door_hold_secs = self.config.door_hold_secs;
                    door_sfx = true;
                } else {
                    let rate = self.config.door_open_secs.max(0.05).recip();
                    self.door_open_frac = (self.door_open_frac - dt * rate).max(0.0);
                    if self.door_open_frac <= 0.0 {
                        self.door_open_frac = 0.0;
                        if !self.is_cab_aligned_at(self.target_floor_idx) {
                            self.update_move_dir();
                            self.phase = ElevatorPhase::Moving;
                        } else if let Some(queued) = self.queued_floor.take() {
                            if queued != self.cab_floor_idx {
                                self.target_floor_idx = queued;
                                self.update_move_dir();
                                self.phase = ElevatorPhase::Moving;
                            } else {
                                self.phase = ElevatorPhase::IdleClosed;
                                self.last_move_dir = 0;
                            }
                        } else {
                            self.phase = ElevatorPhase::IdleClosed;
                            self.last_move_dir = 0;
                        }
                    }
                }
            }
            ElevatorPhase::Moving => {
                self.door_open_frac = 0.0;
                let (new_y, new_vel, arrived) = self.step_vertical_motion(dt);
                self.cab_y_m = new_y;
                self.cab_vel_y_mps = new_vel;
                if arrived {
                    self.finish_arrival(target_floor_mounted, &mut ding, &mut door_sfx);
                } else {
                    self.cab_floor_idx = self.nearest_floor_index(new_y);
                }
            }
            ElevatorPhase::WaitingForFloorLoad => {
                self.cab_vel_y_mps = 0.0;
                self.door_open_frac = 0.0;
                self.cab_y_m = self.floor_heights_m[self.target_floor_idx];
                if target_floor_mounted {
                    ding = true;
                    door_sfx = true;
                    self.wait_load_secs = 0.0;
                    self.phase = ElevatorPhase::DoorsOpening;
                } else {
                    self.wait_load_secs += dt;
                    if self.wait_load_secs >= self.config.wait_sync_load_secs {
                        need_sync_load_floor = Some(self.target_floor_idx);
                    }
                }
            }
        }

        let new_cab_y_m = self.cab_y_m;
        ElevatorStepResult {
            old_cab_y_m,
            new_cab_y_m,
            dy_m: new_cab_y_m - old_cab_y_m,
            vel_y_mps: self.cab_vel_y_mps,
            door_open_frac: self.door_open_frac,
            need_sync_load_floor,
            priority_floor: self.priority_floor(),
            ding,
            door_sfx,
        }
    }

    fn finish_arrival(
        &mut self,
        target_floor_mounted: bool,
        ding: &mut bool,
        door_sfx: &mut bool,
    ) {
        self.cab_floor_idx = self.target_floor_idx;
        self.cab_y_m = self.floor_heights_m[self.target_floor_idx];
        self.cab_vel_y_mps = 0.0;
        self.last_move_dir = 0;
        self.wait_load_secs = 0.0;
        if self.call_lit_floor == Some(self.target_floor_idx) {
            self.call_lit_floor = None;
        }
        if target_floor_mounted {
            *ding = true;
            *door_sfx = true;
            self.phase = ElevatorPhase::DoorsOpening;
        } else {
            self.phase = ElevatorPhase::WaitingForFloorLoad;
        }
    }

    fn step_vertical_motion(&self, dt: f32) -> (f32, f32, bool) {
        let target_y = self.floor_heights_m[self.target_floor_idx];
        let dist = target_y - self.cab_y_m;
        let abs_dist = dist.abs();
        let vel = self.cab_vel_y_mps;
        let accel = self.config.accel_mps2;
        let v_max = self.config.max_speed_mps;

        if abs_dist <= ELEVATOR_ARRIVE_POS_TOL_M && vel.abs() <= ELEVATOR_ARRIVE_VEL_TOL_MPS {
            return (target_y, 0.0, true);
        }

        // Mid-ride redirect opposing current travel: brake smoothly to rest before reversing.
        if vel * dist < 0.0 {
            let decel_step = accel * dt;
            if vel.abs() <= decel_step {
                let stop_disp = 0.5 * vel * (vel.abs() / accel);
                let new_y = self.cab_y_m + stop_disp;
                let arrived = (target_y - new_y).abs() <= ELEVATOR_ARRIVE_POS_TOL_M;
                return if arrived {
                    (target_y, 0.0, true)
                } else {
                    (new_y, 0.0, false)
                };
            }
            let new_vel = vel - vel.signum() * decel_step;
            let new_y = self.cab_y_m + 0.5 * (vel + new_vel) * dt;
            return (new_y, new_vel, false);
        }

        let dir = if dist >= 0.0 { 1.0 } else { -1.0 };
        let speed = vel.abs();

        // Discrete trapezoidal braking envelope:
        // 0.5 * (speed + v_new) * dt + v_new^2 / (2 * accel) <= abs_dist
        let b = accel * dt;
        let c = b * speed - 2.0 * accel * abs_dist;
        if c >= 0.0 {
            // Braking immediately to zero reaches or covers the remaining distance.
            if speed <= accel * dt + ELEVATOR_ARRIVE_VEL_TOL_MPS {
                return (target_y, 0.0, true);
            }
            let new_speed = (speed - accel * dt).max(0.0);
            let new_vel = dir * new_speed;
            let new_y = self.cab_y_m + 0.5 * (vel + new_vel) * dt;
            return (new_y, new_vel, false);
        }

        let disc = (b * b - 4.0 * c).max(0.0);
        let brake_cap = (0.5 * (-b + disc.sqrt())).max(0.0);
        let accel_cap = speed + accel * dt;
        let decel_floor = (speed - accel * dt).max(0.0);
        let new_speed = accel_cap.min(v_max).min(brake_cap).max(decel_floor);
        let new_vel = dir * new_speed;
        let step_disp = 0.5 * (vel + new_vel) * dt;
        let new_y = self.cab_y_m + step_disp;

        let new_dist = target_y - new_y;
        let crossed_target = new_dist * dist <= 0.0;
        if crossed_target && new_speed <= accel * dt + ELEVATOR_ARRIVE_VEL_TOL_MPS {
            return (target_y, 0.0, true);
        }
        if new_dist.abs() <= ELEVATOR_ARRIVE_POS_TOL_M
            && new_speed <= accel * dt + ELEVATOR_ARRIVE_VEL_TOL_MPS
        {
            return (target_y, 0.0, true);
        }
        (new_y, new_vel, false)
    }

    #[inline]
    fn is_cab_aligned_at(&self, floor_idx: usize) -> bool {
        let Some(&floor_y_m) = self.floor_heights_m.get(floor_idx) else {
            return false;
        };
        (self.cab_y_m - floor_y_m).abs() <= ELEVATOR_FLOOR_ALIGN_TOL_M
    }

    fn update_move_dir(&mut self) {
        let target_y = self.floor_heights_m[self.target_floor_idx];
        let diff = target_y - self.cab_y_m;
        self.last_move_dir = if diff > ELEVATOR_ARRIVE_POS_TOL_M {
            1
        } else if diff < -ELEVATOR_ARRIVE_POS_TOL_M {
            -1
        } else {
            0
        };
    }

    fn nearest_floor_index(&self, y_m: f32) -> usize {
        let upper = self.floor_heights_m.partition_point(|&h| h < y_m);
        if upper == 0 {
            return 0;
        }
        if upper >= self.floor_heights_m.len() {
            return self.floor_heights_m.len() - 1;
        }
        let d_lo = (y_m - self.floor_heights_m[upper - 1]).abs();
        let d_hi = (self.floor_heights_m[upper] - y_m).abs();
        if d_hi < d_lo { upper } else { upper - 1 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT_60HZ: f32 = 1.0 / 60.0;

    fn make_heights(count: usize, pitch_m: f32) -> Vec<f32> {
        (0..count).map(|i| i as f32 * pitch_m).collect()
    }

    fn make_sim(floor_count: usize, pitch_m: f32) -> ElevatorShaftSim {
        ElevatorShaftSim::new(
            [-2.64, -1.55],
            [ELEVATOR_SHAFT_WIDTH_M, ELEVATOR_SHAFT_DEPTH_M],
            make_heights(floor_count, pitch_m),
        )
        .expect("valid elevator shaft sim")
    }

    fn step_until_open(
        sim: &mut ElevatorShaftSim,
        mounted: bool,
        max_ticks: usize,
    ) -> (usize, bool, bool) {
        let mut saw_ding = false;
        let mut saw_door_sfx = false;
        for tick in 0..max_ticks {
            let res = sim.step(DT_60HZ, mounted, false);
            saw_ding |= res.ding;
            saw_door_sfx |= res.door_sfx;
            if sim.phase == ElevatorPhase::DoorsOpen {
                return (tick + 1, saw_ding, saw_door_sfx);
            }
        }
        panic!("elevator did not reach DoorsOpen in {max_ticks} ticks (phase={:?})", sim.phase);
    }

    #[test]
    fn call_from_same_floor_opens_holds_and_reverses_when_closing() {
        let mut sim = make_sim(4, 3.75);
        assert!(sim.call_to_floor(0));
        assert_eq!(sim.phase, ElevatorPhase::DoorsOpening);
        assert_eq!(sim.floor_door_open_frac(1), 0.0);

        let (_, _, saw_door) = step_until_open(&mut sim, true, 60);
        assert!(saw_door);
        assert!((sim.door_open_frac - 1.0).abs() < 1e-5);
        assert!((sim.floor_door_open_frac(0) - 1.0).abs() < 1e-5);
        assert_eq!(sim.floor_door_open_frac(1), 0.0);

        // Wait past hold timer so doors start closing.
        let hold_ticks = (ELEVATOR_DOOR_HOLD_SECS / DT_60HZ).ceil() as usize + 2;
        for _ in 0..hold_ticks {
            sim.step(DT_60HZ, true, false);
        }
        assert_eq!(sim.phase, ElevatorPhase::DoorsClosing);

        // Calling again on the same floor while closing reverses immediately to opening.
        assert!(sim.call_to_floor(0));
        assert_eq!(sim.phase, ElevatorPhase::DoorsOpening);
        let res = sim.step(DT_60HZ, true, false);
        assert!(res.door_sfx);
    }

    #[test]
    fn remote_call_and_round_trip_trapezoidal_motion_without_overshoot() {
        let mut sim = make_sim(5, 4.0);
        assert!(sim.call_to_floor(4));
        assert_eq!(sim.phase, ElevatorPhase::Moving);
        assert_eq!(sim.priority_floor(), Some(4));

        let mut max_y = sim.cab_y_m;
        let mut max_speed = 0.0_f32;
        let mut saw_ding = false;
        for _ in 0..600 {
            let res = sim.step(DT_60HZ, true, false);
            assert!((res.dy_m - (res.new_cab_y_m - res.old_cab_y_m)).abs() < 1e-6);
            max_y = max_y.max(res.new_cab_y_m);
            max_speed = max_speed.max(res.vel_y_mps.abs());
            saw_ding |= res.ding;
            // All non-target hoistway doors stay strictly closed while moving.
            if sim.phase == ElevatorPhase::Moving {
                for f in 0..5 {
                    assert_eq!(sim.floor_door_open_frac(f), 0.0);
                }
            }
            if sim.phase == ElevatorPhase::DoorsOpen {
                break;
            }
        }
        assert_eq!(sim.phase, ElevatorPhase::DoorsOpen);
        assert_eq!(sim.cab_floor_idx, 4);
        assert!((sim.cab_y_m - 16.0).abs() < 1e-5);
        assert!(max_y <= 16.0 + 1e-4, "upward overshoot: {max_y}");
        assert!(max_speed <= ELEVATOR_STANDARD_MAX_SPEED_MPS + 1e-4);
        assert!(saw_ding);
        assert_eq!(sim.call_lit_floor, None);

        // Downward ride back to Floor 0.
        assert!(sim.select_floor(0));
        assert_eq!(sim.phase, ElevatorPhase::DoorsClosing);
        let mut min_y = sim.cab_y_m;
        for _ in 0..700 {
            let res = sim.step(DT_60HZ, true, false);
            min_y = min_y.min(res.new_cab_y_m);
            if sim.phase == ElevatorPhase::DoorsOpen {
                break;
            }
        }
        assert_eq!(sim.phase, ElevatorPhase::DoorsOpen);
        assert_eq!(sim.cab_floor_idx, 0);
        assert!(sim.cab_y_m.abs() < 1e-5);
        assert!(min_y >= -1e-4, "downward overshoot: {min_y}");
    }

    #[test]
    fn doorway_safety_sensor_prevents_closing_and_reopens() {
        let mut sim = make_sim(4, 3.75);
        assert!(sim.call_to_floor(0));
        step_until_open(&mut sim, true, 60);

        let door_pos = [sim.shaft_center_xz[0], sim.cab_y_m + 0.3, sim.door_z_m() + 0.05];
        assert!(sim.is_point_in_doorway_local(door_pos));

        // Hold doorway occupied past the normal hold duration: doors must stay fully open.
        for _ in 0..420 {
            let res = sim.step(DT_60HZ, true, true);
            assert_eq!(sim.phase, ElevatorPhase::DoorsOpen);
            assert!((res.door_open_frac - 1.0).abs() < 1e-5);
        }

        // Leave doorway so doors start closing, then step back in: must reopen immediately.
        let wait_ticks = (ELEVATOR_DOOR_HOLD_SECS / DT_60HZ).ceil() as usize + 5;
        for _ in 0..wait_ticks {
            sim.step(DT_60HZ, true, false);
        }
        assert_eq!(sim.phase, ElevatorPhase::DoorsClosing);
        let reopen_res = sim.step(DT_60HZ, true, true);
        assert_eq!(sim.phase, ElevatorPhase::DoorsOpening);
        assert!(reopen_res.door_sfx);
    }

    #[test]
    fn waiting_for_floor_load_holds_doors_shut_and_triggers_sync_load() {
        let mut sim = make_sim(8, 4.4);
        assert!(sim.select_floor(7));

        let mut saw_wait = false;
        let mut sync_req = None;
        for _ in 0..800 {
            let res = sim.step(DT_60HZ, false, false);
            if sim.phase == ElevatorPhase::WaitingForFloorLoad {
                saw_wait = true;
                assert_eq!(res.door_open_frac, 0.0);
                assert_eq!(sim.floor_door_open_frac(7), 0.0);
                assert_eq!(res.priority_floor, Some(7));
                assert!(!res.ding);
                assert!((sim.cab_y_m - 7.0 * 4.4).abs() < 1e-4);
            }
            if res.need_sync_load_floor.is_some() {
                sync_req = res.need_sync_load_floor;
                break;
            }
        }
        assert!(saw_wait);
        assert_eq!(sync_req, Some(7));

        // Once destination floor mounts, elevator chimes and opens doors.
        let res = sim.step(DT_60HZ, true, false);
        assert!(res.ding);
        assert!(res.door_sfx);
        assert_eq!(sim.phase, ElevatorPhase::DoorsOpening);
    }

    #[test]
    fn express_speed_applies_to_twelve_plus_floors_and_supports_mid_ride_redirect() {
        let mut sim = make_sim(20, 4.4);
        assert_eq!(sim.config.max_speed_mps, ELEVATOR_EXPRESS_MAX_SPEED_MPS);
        assert_eq!(sim.config.accel_mps2, ELEVATOR_EXPRESS_ACCEL_MPS2);

        assert!(sim.select_floor(19));
        let mut peak_speed = 0.0_f32;
        for _ in 0..160 {
            let res = sim.step(DT_60HZ, true, false);
            peak_speed = peak_speed.max(res.vel_y_mps.abs());
        }
        assert!(
            peak_speed > ELEVATOR_STANDARD_MAX_SPEED_MPS + 1.0,
            "express tower should exceed standard speed: {peak_speed}"
        );
        assert!(peak_speed <= ELEVATOR_EXPRESS_MAX_SPEED_MPS + 1e-4);

        // Redirect smoothly to Floor 0 mid-ascent (must decelerate smoothly without jumping velocity).
        let prev_vel = sim.cab_vel_y_mps;
        assert!(prev_vel > 5.0);
        assert!(sim.select_floor(0));
        let redirect_step = sim.step(DT_60HZ, true, false);
        assert!((redirect_step.vel_y_mps - prev_vel).abs() <= ELEVATOR_EXPRESS_ACCEL_MPS2 * DT_60HZ + 1e-3);

        for _ in 0..1200 {
            sim.step(DT_60HZ, true, false);
            if sim.phase == ElevatorPhase::DoorsOpen {
                break;
            }
        }
        assert_eq!(sim.phase, ElevatorPhase::DoorsOpen);
        assert_eq!(sim.cab_floor_idx, 0);
        assert!(sim.cab_y_m.abs() < 1e-5);
    }

    #[test]
    fn hoistway_door_isolation_and_spatial_queries() {
        let mut sim = make_sim(4, 3.75);
        let inside_cab = [sim.shaft_center_xz[0], sim.cab_floor_top_y_m() + 0.3, sim.shaft_center_xz[1]];
        assert!(sim.is_point_inside_cab_local(inside_cab));
        assert_eq!(sim.is_point_near_call_panel_local(inside_cab), None);

        let outside_front = [sim.shaft_center_xz[0] + 0.6, 0.2, sim.door_z_m() + 0.8];
        assert!(!sim.is_point_inside_cab_local(outside_front));
        assert_eq!(sim.is_point_near_call_panel_local(outside_front), Some(0));

        let upper_front = [sim.shaft_center_xz[0] + 0.6, 2.0 * 3.75 + 0.1, sim.door_z_m() + 0.6];
        assert_eq!(sim.is_point_near_call_panel_local(upper_front), Some(2));

        let behind_shaft = [sim.shaft_center_xz[0], 0.2, sim.shaft_center_xz[1] - 1.5];
        assert_eq!(sim.is_point_near_call_panel_local(behind_shaft), None);

        // Open on Floor 0, verify only Floor 0 reports nonzero door openness.
        assert!(sim.call_to_floor(0));
        step_until_open(&mut sim, true, 60);
        assert!(sim.floor_door_open_frac(0) > 0.99);
        assert_eq!(sim.floor_door_open_frac(1), 0.0);
        assert_eq!(sim.floor_door_open_frac(2), 0.0);
        assert_eq!(sim.floor_door_open_frac(3), 0.0);

        // Out-of-bounds commands fail cleanly.
        assert!(!sim.call_to_floor(99));
        assert!(!sim.select_floor(99));
    }

    #[test]
    fn sync_sample_round_trips_and_clamps_and_abort_recovers_waiting_cab() {
        let mut host = make_sim(6, 4.0);
        assert!(host.select_floor(4));
        for _ in 0..90 {
            host.step(DT_60HZ, true, false);
        }
        let sample = host.export_sync_sample(42);
        assert_eq!(sample.building_idx, 42);
        assert_eq!(sample.target_floor, 4);
        assert_eq!(ElevatorPhase::from_u8(sample.phase), Some(host.phase));

        let mut client = make_sim(6, 4.0);
        client.apply_sync_sample(sample, 1.0);
        assert!((client.cab_y_m - host.cab_y_m).abs() < 1e-5);
        assert_eq!(client.target_floor_idx, 4);
        assert_eq!(client.phase, host.phase);

        // Non-finite and out-of-range sync values are sanitized safely.
        client.apply_sync_sample(
            ElevatorSyncSample {
                building_idx: 42,
                cab_y_m: f32::NAN,
                door_open_frac: 9.0,
                target_floor: 250,
                phase: 99,
            },
            1.0,
        );
        assert!(client.cab_y_m.is_finite());
        assert!((client.door_open_frac - 1.0).abs() < 1e-5);
        assert_eq!(client.target_floor_idx, 5);

        // Abort waiting recovers cleanly to nearest mounted fallback floor.
        client.phase = ElevatorPhase::WaitingForFloorLoad;
        client.wait_load_secs = 2.0;
        client.abort_waiting_for_floor_load(Some(0));
        assert_eq!(client.wait_load_secs, 0.0);
        assert_eq!(client.target_floor_idx, 0);
        assert_eq!(client.phase, ElevatorPhase::Moving);
    }
}
