//! Pure-Rust arcade trick riding physics, bunny-hop charging, ramp/halfpipe launches,
//! manual combo linking, mid-air tricks, stomp boosts, and bail detection for
//! [`TrickRideKind::TrickScooter`] and [`TrickRideKind::BmxBike`] (Godot-free).
//!
//! Coordinate convention matches `driving.rs` (Godot right-handed `+Y`-up, `EulerOrder::YXZ`):
//! - Forward vector is `(sin(yaw), 0, cos(yaw))`.
//! - Positive pitch (`X` Euler) tilts the `+Z` nose downward (`-X` lifts the nose UP, so
//!   manuals and backflips move toward negative `X` pitch).
//! - Positive roll (`Z` Euler) tilts the `+X` left side upward (right side downward, so
//!   right turns with `steer > 0` lean inward with positive `Z` roll).
//! - Positive `wheel_spin_rad` rolls the top of a wheel forward toward `+Z`.
//! - Forward BMX pedaling decreases `crank_spin_rad` so the front pedal drives downward in
//!   the `[+0.13, y + r * sin(theta), z + r * cos(theta)]` crank convention.
//!
//! Hot-path invariant: [`step_trick_ride`] performs zero heap allocations per step. Pending
//! tricks live in a fixed-size stack array inside [`TrickRideState`]; a `String` label is
//! allocated only on the discrete event of banking a [`StompedCombo`].

use std::f32::consts::{PI, TAU};
use std::fmt::Write as _;

use crate::physics::tuning::wrap_angle_rad;

use super::driving::{
    BRAKE_ACCEL_MULTIPLIER, DEEP_WATER_DEPTH_M, DEEP_WATER_DRAG_RATE_HZ,
    DEEP_WATER_MAX_SPEED_FRAC, DEEP_WATER_THROTTLE_SCALE, DriveStepPose, LANDING_COMPRESSION_GAIN,
    LandSurfaceSample, MAX_SUSP_IMPULSE_MPS, MAX_SUSP_TRAVEL_M, MAX_VISUAL_PITCH_RAD,
    MAX_VISUAL_ROLL_RAD, VEHICLE_GRAVITY_MPS2, VehicleMotionState,
};

// Local wheel radii and axle offsets matching the calibrated scooter and BMX meshes (`m`).
const SCOOTER_WHEEL_RADIUS_M: f32 = 0.11;
const SCOOTER_FRONT_AXLE_Z_M: f32 = 0.36;
const SCOOTER_REAR_AXLE_Z_M: f32 = -0.38;
const BMX_WHEEL_RADIUS_M: f32 = 0.24;
const BMX_FRONT_AXLE_Z_M: f32 = 0.44;
const BMX_REAR_AXLE_Z_M: f32 = -0.44;
const BMX_CRANK_GEAR_RATIO: f32 = 0.22;
const BMX_MAX_CRANK_OMEGA_RAD_S: f32 = 14.0;

// Timing, deadzone, and clamp constants.
const DEFAULT_STEP_DT_SECS: f32 = 1.0 / 60.0;
const MIN_STEP_DT_SECS: f32 = 0.0001;
const MAX_STEP_DT_SECS: f32 = 0.05;
const THROTTLE_DEADZONE: f32 = 0.05;
const STOP_SPEED_EPS_MPS: f32 = 0.03;
const REVERSE_STEER_SPEED_MPS: f32 = -0.25;
const FLIP_INPUT_DEADZONE: f32 = 0.25;
const SUPERMAN_MAX_STEER: f32 = 0.35;

// Bunny-hop and ramp-launch tuning.
const HOP_CHARGE_SECS: f32 = 0.45;
const HOP_CROUCH_OFFSET_M: f32 = -0.08;
const HOP_MIN_VY_MPS: f32 = 6.2;
const HOP_MAX_VY_MPS: f32 = 10.4;
const HOP_SPEED_BONUS_MAX_MPS: f32 = 0.65;
const HOP_RAMP_VY_BONUS_FRAC: f32 = 0.45;
const HOP_CLEARANCE_M: f32 = 0.08;
const HOP_INITIAL_NOSE_UP_RAD: f32 = -0.14;
const RAMP_MIN_SPEED_MPS: f32 = 4.5;
const RAMP_LAUNCH_THRESH_MPS: f32 = 2.0;
const RAMP_AIRBORNE_CLEARANCE_M: f32 = 0.035;
const MAX_RAMP_LAUNCH_VY_MPS: f32 = 15.5;
const MAX_GROUND_STEP_JUMP_M: f32 = 0.65;
const RAMP_GROUND_VY_RISE_HZ: f32 = 38.0;
const RAMP_GROUND_VY_FALL_HZ: f32 = 18.0;

// Manual, suspension, steering, and leaning constants.
const MANUAL_MIN_SPEED_MPS: f32 = 2.5;
const MANUAL_TARGET_PITCH_RAD: f32 = -0.34;
const MANUAL_LINK_START_PITCH_RAD: f32 = -0.22;
const MANUAL_PITCH_BLEND_HZ: f32 = 12.0;
const MANUAL_WOBBLE_FREQ_RAD_S: f32 = 7.5;
const MANUAL_WOBBLE_AMP_RAD: f32 = 0.025;
const MANUAL_BASE_POINTS: u32 = 25;
const MANUAL_POINTS_PER_SEC: f32 = 120.0;
const MAX_GROUND_BAR_YAW_RAD: f32 = 0.42;
const BAR_STEER_BLEND_HZ: f32 = 14.0;
const TILT_SMOOTH_RATE_HZ: f32 = 11.5;
const WATER_BUOYANCY_RATE_HZ: f32 = 6.5;

// Air trick timing, angle thresholds, and combo tuning.
const FLIP_COMPLETION_RAD: f32 = 5.2;
const FLIP_BOUNDARY_EPS_RAD: f32 = 1e-4;
const AUTO_LEVEL_WINDOW_RAD: f32 = 0.95;
const AUTO_LEVEL_RATE_HZ: f32 = 6.5;
const SPIN_SNAP_MARGIN_RAD: f32 = 0.52;
const SUPERMAN_MIN_HOLD_SECS: f32 = 0.15;
const TABLETOP_MIN_HOLD_SECS: f32 = 0.08;
const TABLETOP_MAX_ROLL_RAD: f32 = 1.05;
const TABLETOP_ROLL_BLEND_HZ: f32 = 12.0;
const AIR_ROLL_RECOVER_HZ: f32 = 8.0;
const NO_HANDER_DURATION_SECS: f32 = 0.42;

// Stomp boost, bail thresholds, and combo buffer sizing.
const STOMP_SPEED_BOOST_MPS: f32 = 3.5;
const STOMP_MIN_SUSP_IMPULSE_MPS: f32 = 1.8;
const STOMP_SUSP_GAIN: f32 = 0.34;
const BAIL_PITCH_ERR_RAD: f32 = 1.15;
const TAILWHIP_BAIL_ERR_RAD: f32 = 0.90;
const BAIL_MIN_FWD_SPEED_MPS: f32 = 5.5;
const BAIL_FWD_SPEED_FRAC: f32 = 0.65;
const BAIL_UP_SPEED_MPS: f32 = 6.2;
const BAIL_SPEED_KEEP_FRAC: f32 = 0.45;
const MAX_PENDING_TRICKS: usize = 8;

// Base trick scores.
const PTS_BACKFLIP: u32 = 400;
const PTS_FRONTFLIP: u32 = 400;
const PTS_TAILWHIP: u32 = 300;
const PTS_BARSPIN: u32 = 220;
const PTS_SUPERMAN: u32 = 280;
const PTS_TABLETOP: u32 = 260;
const PTS_NO_HANDER: u32 = 320;
const PTS_SPIN_180: u32 = 150;
const PTS_SPIN_360: u32 = 300;
const PTS_SPIN_540: u32 = 500;
const PTS_SPIN_720: u32 = 750;
const PTS_SPIN_900: u32 = 1050;

/// Selectable articulated trick ride type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TrickRideKind {
    TrickScooter,
    BmxBike,
}

#[derive(Debug, Clone, Copy)]
struct TrickTuning {
    accel_mps2: f32,
    boost_accel_mps2: f32,
    min_speed_mps: f32,
    base_max_speed_mps: f32,
    boost_max_speed_mps: f32,
    coast_drag_rate_hz: f32,
    steer_rate_rad: f32,
    ground_offset_m: f32,
    wheel_radius_m: f32,
    front_axle_z_m: f32,
    rear_axle_z_m: f32,
    has_cranks: bool,
    lean_roll_rad: f32,
    squat_gain: f32,
    spring_stiffness: f32,
    spring_damping: f32,
    flip_rate_rad_s: f32,
    air_spin_rate_rad_s: f32,
    tailwhip_duration_secs: f32,
    barspin_duration_secs: f32,
}

const SCOOTER_TUNING: TrickTuning = TrickTuning {
    accel_mps2: 34.0,
    boost_accel_mps2: 42.0,
    min_speed_mps: -7.5,
    base_max_speed_mps: 22.0,
    boost_max_speed_mps: 26.0,
    coast_drag_rate_hz: 2.4,
    steer_rate_rad: 2.85,
    ground_offset_m: 0.0,
    wheel_radius_m: SCOOTER_WHEEL_RADIUS_M,
    front_axle_z_m: SCOOTER_FRONT_AXLE_Z_M,
    rear_axle_z_m: SCOOTER_REAR_AXLE_Z_M,
    has_cranks: false,
    lean_roll_rad: 0.34,
    squat_gain: 0.0020,
    spring_stiffness: 125.0,
    spring_damping: 12.5,
    flip_rate_rad_s: 7.6,
    air_spin_rate_rad_s: 6.8,
    tailwhip_duration_secs: 0.42,
    barspin_duration_secs: 0.28,
};

const BMX_TUNING: TrickTuning = TrickTuning {
    accel_mps2: 36.0,
    boost_accel_mps2: 45.0,
    min_speed_mps: -8.0,
    base_max_speed_mps: 24.0,
    boost_max_speed_mps: 29.0,
    coast_drag_rate_hz: 2.2,
    steer_rate_rad: 2.55,
    ground_offset_m: 0.0,
    wheel_radius_m: BMX_WHEEL_RADIUS_M,
    front_axle_z_m: BMX_FRONT_AXLE_Z_M,
    rear_axle_z_m: BMX_REAR_AXLE_Z_M,
    has_cranks: true,
    lean_roll_rad: 0.38,
    squat_gain: 0.0022,
    spring_stiffness: 118.0,
    spring_damping: 11.8,
    flip_rate_rad_s: 7.2,
    air_spin_rate_rad_s: 6.2,
    tailwhip_duration_secs: 0.50,
    barspin_duration_secs: 0.32,
};

#[inline]
const fn tuning_for(kind: TrickRideKind) -> &'static TrickTuning {
    match kind {
        TrickRideKind::TrickScooter => &SCOOTER_TUNING,
        TrickRideKind::BmxBike => &BMX_TUNING,
    }
}

/// Per-tick rider control input for trick scooter and BMX stepping.
#[derive(Debug, Clone, Copy, Default)]
pub struct TrickInput {
    pub throttle: f32,
    pub steer: f32,
    pub hop_held: bool,
    pub hop_just_pressed: bool,
    pub hop_just_released: bool,
    pub sprint_boost: bool,
    pub barspin_just_pressed: bool,
    pub manual_or_style_held: bool,
    pub tailwhip_just_pressed: bool,
    pub no_hander_just_pressed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TrickTag {
    Backflip,
    Frontflip,
    Spin,
    Tailwhip,
    Barspin,
    Superman,
    Tabletop,
    NoHander,
    Manual,
}

#[derive(Debug, Clone, Copy)]
struct PendingTrick {
    tag: TrickTag,
    count: u32,
    points: u32,
}

/// Persistent allocation-free trick, combo, and articulated animation state per ride.
#[derive(Debug, Clone, Copy, Default)]
pub struct TrickRideState {
    wheel_spin_rad: f32,
    crank_spin_rad: f32,
    steer_bar_yaw_rad: f32,
    deck_whip_yaw_rad: f32,
    hop_charge: f32,
    hop_charging: bool,
    manual_pitch_rad: f32,
    manual_time_secs: f32,
    in_manual: bool,
    air_pitch_rad: f32,
    air_pitch_accum_rad: f32,
    air_roll_rad: f32,
    air_yaw_accum_rad: f32,
    backflip_count: u32,
    frontflip_count: u32,
    spin_level: u32,
    tailwhip_active: bool,
    tailwhip_remaining_rad: f32,
    barspin_active: bool,
    barspin_remaining_rad: f32,
    superman_active: bool,
    superman_hold_secs: f32,
    superman_awarded: bool,
    tabletop_active: bool,
    tabletop_hold_secs: f32,
    tabletop_awarded: bool,
    no_hander_active: bool,
    no_hander_timer_secs: f32,
    pending_tricks: [Option<PendingTrick>; MAX_PENDING_TRICKS],
    pending_len: usize,
    active_trick_label: &'static str,
}

impl TrickRideState {
    /// Clears pending combo entries, active trick timers, and airtime orientation offsets.
    fn clear_all_tricks(&mut self) {
        self.clear_air_state();
        self.clear_manual();
        self.clear_pending_combo();
        self.hop_charge = 0.0;
        self.hop_charging = false;
        self.active_trick_label = "";
    }

    fn clear_air_state(&mut self) {
        self.air_pitch_rad = 0.0;
        self.air_pitch_accum_rad = 0.0;
        self.air_roll_rad = 0.0;
        self.air_yaw_accum_rad = 0.0;
        self.backflip_count = 0;
        self.frontflip_count = 0;
        self.spin_level = 0;
        self.tailwhip_active = false;
        self.tailwhip_remaining_rad = 0.0;
        self.deck_whip_yaw_rad = 0.0;
        self.barspin_active = false;
        self.barspin_remaining_rad = 0.0;
        self.superman_active = false;
        self.superman_hold_secs = 0.0;
        self.superman_awarded = false;
        self.tabletop_active = false;
        self.tabletop_hold_secs = 0.0;
        self.tabletop_awarded = false;
        self.no_hander_active = false;
        self.no_hander_timer_secs = 0.0;
    }

    fn clear_manual(&mut self) {
        self.in_manual = false;
        self.manual_time_secs = 0.0;
    }

    fn clear_pending_combo(&mut self) {
        self.pending_tricks = [None; MAX_PENDING_TRICKS];
        self.pending_len = 0;
    }

    fn upsert_trick(&mut self, tag: TrickTag, count: u32, points: u32) {
        for slot in self.pending_tricks[..self.pending_len].iter_mut() {
            if let Some(entry) = slot
                && entry.tag == tag
            {
                entry.count = count;
                entry.points = points;
                return;
            }
        }
        if self.pending_len < MAX_PENDING_TRICKS {
            self.pending_tricks[self.pending_len] = Some(PendingTrick { tag, count, points });
            self.pending_len += 1;
        }
    }

    fn increment_trick(&mut self, tag: TrickTag, base_points: u32) -> &'static str {
        let mut new_count = 1;
        for slot in self.pending_tricks[..self.pending_len].iter_mut() {
            if let Some(entry) = slot
                && entry.tag == tag
            {
                entry.count += 1;
                entry.points = base_points * entry.count;
                new_count = entry.count;
                let label = entry_label(tag, new_count);
                self.active_trick_label = label;
                return label;
            }
        }
        if self.pending_len < MAX_PENDING_TRICKS {
            self.pending_tricks[self.pending_len] = Some(PendingTrick {
                tag,
                count: 1,
                points: base_points,
            });
            self.pending_len += 1;
        }
        let label = entry_label(tag, new_count);
        self.active_trick_label = label;
        label
    }

    fn pending_points_total(&self) -> u32 {
        let mut base_sum = 0_u32;
        for entry in self.pending_tricks[..self.pending_len].iter().flatten() {
            base_sum = base_sum.saturating_add(entry.points);
        }
        combo_multiplied_points(base_sum, self.pending_len as u32)
    }

    fn bank_combo(&mut self) -> Option<StompedCombo> {
        if self.pending_len == 0 {
            return None;
        }
        let trick_count = self.pending_len as u32;
        let mut base_sum = 0_u32;
        let mut label = String::with_capacity(64);
        for (i, entry) in self.pending_tricks[..self.pending_len].iter().flatten().enumerate() {
            if i > 0 {
                label.push_str(" + ");
            }
            label.push_str(entry_label(entry.tag, entry.count));
            base_sum = base_sum.saturating_add(entry.points);
        }
        if trick_count > 1 {
            let _ = write!(label, " (x{trick_count})!");
        } else {
            label.push('!');
        }
        let points = combo_multiplied_points(base_sum, trick_count);
        self.clear_pending_combo();
        self.active_trick_label = "";
        Some(StompedCombo {
            label,
            points,
            trick_count,
            boost_mps: STOMP_SPEED_BOOST_MPS,
        })
    }
}

/// Snapshot of articulated visual rig state emitted each fixed tick.
#[derive(Debug, Clone, Copy, Default)]
pub struct TrickAnimSnapshot {
    pub wheel_spin_rad: f32,
    pub crank_spin_rad: f32,
    pub steer_bar_yaw_rad: f32,
    pub deck_whip_yaw_rad: f32,
    pub hop_charge: f32,
    pub manual_pitch_rad: f32,
    pub in_air: bool,
    pub in_manual: bool,
    pub tailwhip_active: bool,
    pub barspin_active: bool,
    pub superman_active: bool,
    pub tabletop_active: bool,
    pub no_hander_active: bool,
    pub combo_count: u32,
    pub pending_points: u32,
    pub active_trick_label: &'static str,
}

/// Banked clean trick combo emitted when landing upright (or exiting a linked manual).
#[derive(Debug, Clone, PartialEq)]
pub struct StompedCombo {
    pub label: String,
    pub points: u32,
    pub trick_count: u32,
    pub boost_mps: f32,
}

/// Bail/wipeout event emitted when landing inverted or with an incomplete tailwhip.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BailEvent {
    pub launch_vel: [f32; 3],
    pub label: &'static str,
}

/// Outcome of stepping a trick scooter or BMX bike for a single fixed physics tick.
#[derive(Debug, Clone)]
pub struct TrickStepOutcome {
    pub pose: DriveStepPose,
    pub anim: TrickAnimSnapshot,
    pub jumped: bool,
    pub trick_triggered: Option<&'static str>,
    pub stomped_combo: Option<StompedCombo>,
    pub bailed: Option<BailEvent>,
}

#[inline]
fn sanitize_finite(val: f32, fallback: f32) -> f32 {
    if val.is_finite() { val } else { fallback }
}

#[inline]
fn exp_blend(rate_hz: f32, dt: f32) -> f32 {
    1.0 - (-rate_hz.max(0.0) * dt).exp()
}

#[inline]
fn exp_decay(rate_hz: f32, dt: f32) -> f32 {
    (-rate_hz.max(0.0) * dt).exp()
}

#[inline]
fn combo_multiplied_points(base_sum: u32, trick_count: u32) -> u32 {
    if trick_count <= 1 {
        return base_sum;
    }
    let mult = 1.0 + 0.5 * (trick_count - 1) as f32;
    (base_sum as f32 * mult).round() as u32
}

#[inline]
fn count_flips(accum_mag_rad: f32) -> u32 {
    if accum_mag_rad + FLIP_BOUNDARY_EPS_RAD < FLIP_COMPLETION_RAD {
        0
    } else {
        1 + ((accum_mag_rad + FLIP_BOUNDARY_EPS_RAD - FLIP_COMPLETION_RAD) / TAU) as u32
    }
}

#[inline]
fn spin_tier(yaw_mag_rad: f32) -> (u32, u32, &'static str) {
    let half_turns = ((yaw_mag_rad + SPIN_SNAP_MARGIN_RAD) / PI).floor().max(0.0) as u32;
    match half_turns {
        0 => (0, 0, ""),
        1 => (1, PTS_SPIN_180, "180"),
        2 => (2, PTS_SPIN_360, "360"),
        3 => (3, PTS_SPIN_540, "540"),
        4 => (4, PTS_SPIN_720, "720"),
        _ => (5, PTS_SPIN_900, "900+"),
    }
}

fn entry_label(tag: TrickTag, count: u32) -> &'static str {
    match tag {
        TrickTag::Backflip => match count {
            1 => "BACKFLIP",
            2 => "DOUBLE BACKFLIP",
            3 => "TRIPLE BACKFLIP",
            _ => "QUAD+ BACKFLIP",
        },
        TrickTag::Frontflip => match count {
            1 => "FRONTFLIP",
            2 => "DOUBLE FRONTFLIP",
            3 => "TRIPLE FRONTFLIP",
            _ => "QUAD+ FRONTFLIP",
        },
        TrickTag::Spin => match count {
            1 => "180",
            2 => "360",
            3 => "540",
            4 => "720",
            _ => "900+",
        },
        TrickTag::Tailwhip => match count {
            1 => "TAILWHIP",
            2 => "DOUBLE TAILWHIP",
            3 => "TRIPLE TAILWHIP",
            _ => "QUAD+ TAILWHIP",
        },
        TrickTag::Barspin => match count {
            1 => "BARSPIN",
            2 => "DOUBLE BARSPIN",
            3 => "TRIPLE BARSPIN",
            _ => "QUAD+ BARSPIN",
        },
        TrickTag::Superman => "SUPERMAN",
        TrickTag::Tabletop => "TABLETOP",
        TrickTag::NoHander => match count {
            1 => "DOOK NO-HANDER",
            _ => "DOUBLE NO-HANDER",
        },
        TrickTag::Manual => "MANUAL",
    }
}

/// Lowest tire contact Y relative to ground (`y = 0`) for a wheel centered at `[0, r, z]`
/// tilted around vehicle origin `[0, 0, 0]` by `pitch_rad` (`+X` drops `+Z` nose).
#[inline]
fn tire_bottom_y_m(wheel_radius_m: f32, axle_z_m: f32, pitch_rad: f32) -> f32 {
    wheel_radius_m * pitch_rad.cos() - axle_z_m * pitch_rad.sin() - wheel_radius_m
}

/// Vertical lift keeping the lowest grounded wheel flush on the surface (`>= 0`).
#[inline]
fn grounded_pitch_lift_m(tuning: &TrickTuning, local_pitch_rad: f32) -> f32 {
    let front_bot = tire_bottom_y_m(tuning.wheel_radius_m, tuning.front_axle_z_m, local_pitch_rad);
    let rear_bot = tire_bottom_y_m(tuning.wheel_radius_m, tuning.rear_axle_z_m, local_pitch_rad);
    -front_bot.min(rear_bot).min(0.0)
}

#[inline]
fn step_suspension_spring(motion: &mut VehicleMotionState, tuning: &TrickTuning, dt: f32) {
    let accel =
        -tuning.spring_stiffness * motion.suspension_offset_m - tuning.spring_damping * motion.suspension_vel_mps;
    motion.suspension_vel_mps += accel * dt;
    motion.suspension_offset_m = (motion.suspension_offset_m + motion.suspension_vel_mps * dt)
        .clamp(-MAX_SUSP_TRAVEL_M, MAX_SUSP_TRAVEL_M);
    if motion.suspension_offset_m.abs() >= MAX_SUSP_TRAVEL_M
        && motion.suspension_offset_m * motion.suspension_vel_mps > 0.0
    {
        motion.suspension_vel_mps *= -0.25;
    }
}

fn sanitize_state_and_motion(
    pos: &mut [f32; 3],
    yaw_rad: &mut f32,
    speed_mps: &mut f32,
    motion: &mut VehicleMotionState,
    state: &mut TrickRideState,
) {
    for c in pos.iter_mut() {
        *c = sanitize_finite(*c, 0.0);
    }
    *yaw_rad = sanitize_finite(*yaw_rad, 0.0);
    *speed_mps = sanitize_finite(*speed_mps, 0.0);
    motion.vel_y_mps = sanitize_finite(motion.vel_y_mps, 0.0);
    motion.visual_pitch_rad = sanitize_finite(motion.visual_pitch_rad, 0.0);
    motion.visual_roll_rad = sanitize_finite(motion.visual_roll_rad, 0.0);
    motion.suspension_offset_m = sanitize_finite(motion.suspension_offset_m, 0.0);
    motion.suspension_vel_mps = sanitize_finite(motion.suspension_vel_mps, 0.0);
    state.wheel_spin_rad = sanitize_finite(state.wheel_spin_rad, 0.0);
    state.crank_spin_rad = sanitize_finite(state.crank_spin_rad, 0.0);
    state.steer_bar_yaw_rad = sanitize_finite(state.steer_bar_yaw_rad, 0.0);
    state.deck_whip_yaw_rad = sanitize_finite(state.deck_whip_yaw_rad, 0.0);
    state.hop_charge = sanitize_finite(state.hop_charge, 0.0).clamp(0.0, 1.0);
    state.manual_pitch_rad = sanitize_finite(state.manual_pitch_rad, 0.0);
    state.air_pitch_rad = sanitize_finite(state.air_pitch_rad, 0.0);
    state.air_pitch_accum_rad = sanitize_finite(state.air_pitch_accum_rad, 0.0);
    state.air_roll_rad = sanitize_finite(state.air_roll_rad, 0.0);
    state.air_yaw_accum_rad = sanitize_finite(state.air_yaw_accum_rad, 0.0);
}

fn sanitize_surface(sample: LandSurfaceSample, fallback_y_m: f32) -> LandSurfaceSample {
    LandSurfaceSample {
        surface_y_m: sanitize_finite(sample.surface_y_m, fallback_y_m),
        pitch_rad: sanitize_finite(sample.pitch_rad, 0.0),
        roll_rad: sanitize_finite(sample.roll_rad, 0.0),
        water_y_m: sample.water_y_m.filter(|w| w.is_finite()),
    }
}

fn step_longitudinal_speed(
    speed_mps: &mut f32,
    throttle: f32,
    sprint_boost: bool,
    in_deep_water: bool,
    in_air: bool,
    tuning: &TrickTuning,
    dt: f32,
) {
    let base_max = if sprint_boost {
        tuning.boost_max_speed_mps
    } else {
        tuning.base_max_speed_mps
    };
    let effective_max = if in_deep_water {
        base_max * DEEP_WATER_MAX_SPEED_FRAC
    } else {
        base_max
    };
    let effective_min = if in_deep_water {
        tuning.min_speed_mps * DEEP_WATER_MAX_SPEED_FRAC
    } else {
        tuning.min_speed_mps
    };

    if !in_air {
        if throttle.abs() < THROTTLE_DEADZONE {
            *speed_mps *= exp_decay(tuning.coast_drag_rate_hz, dt);
            if speed_mps.abs() < STOP_SPEED_EPS_MPS {
                *speed_mps = 0.0;
            }
        } else {
            let throttle_scale = if in_deep_water {
                DEEP_WATER_THROTTLE_SCALE
            } else {
                1.0
            };
            let is_braking = (*speed_mps > 0.5 && throttle < 0.0)
                || (*speed_mps < -0.5 && throttle > 0.0);
            let base_accel = if sprint_boost {
                tuning.boost_accel_mps2
            } else {
                tuning.accel_mps2
            };
            let accel = if is_braking {
                base_accel * BRAKE_ACCEL_MULTIPLIER
            } else {
                base_accel * throttle_scale
            };
            *speed_mps = (*speed_mps + throttle * accel * dt).clamp(effective_min, effective_max);
        }
    }

    if in_deep_water {
        *speed_mps *= exp_decay(DEEP_WATER_DRAG_RATE_HZ, dt);
        *speed_mps = speed_mps.clamp(effective_min, effective_max);
    }
}

fn step_air_tricks(
    yaw_rad: &mut f32,
    motion: &mut VehicleMotionState,
    state: &mut TrickRideState,
    input: TrickInput,
    tuning: &TrickTuning,
    dt: f32,
) -> Option<&'static str> {
    let mut triggered = None;

    // 1. Mid-air yaw spin (180/360/540/720/900+).
    let d_yaw = -input.steer * tuning.air_spin_rate_rad_s * dt;
    *yaw_rad += d_yaw;
    state.air_yaw_accum_rad += d_yaw;
    let (tier, tier_pts, tier_label) = spin_tier(state.air_yaw_accum_rad.abs());
    if tier > state.spin_level {
        state.spin_level = tier;
        state.upsert_trick(TrickTag::Spin, tier, tier_pts);
        state.active_trick_label = tier_label;
        triggered = Some(tier_label);
    }

    // 2. Backflip (throttle < -0.25) & Frontflip (throttle > 0.25) with forgiving auto-level.
    if input.throttle.abs() > FLIP_INPUT_DEADZONE {
        let d_pitch = input.throttle * tuning.flip_rate_rad_s * dt;
        state.air_pitch_rad += d_pitch;
        state.air_pitch_accum_rad += d_pitch;
    } else {
        let wrapped = wrap_angle_rad(state.air_pitch_rad);
        if wrapped.abs() <= AUTO_LEVEL_WINDOW_RAD {
            let level_delta = -wrapped * exp_blend(AUTO_LEVEL_RATE_HZ, dt);
            state.air_pitch_rad += level_delta;
            state.air_pitch_accum_rad += level_delta;
        }
    }

    if state.air_pitch_accum_rad < 0.0 {
        let flips = count_flips(-state.air_pitch_accum_rad);
        if flips > state.backflip_count {
            state.backflip_count = flips;
            let label = entry_label(TrickTag::Backflip, flips);
            state.upsert_trick(TrickTag::Backflip, flips, PTS_BACKFLIP * flips);
            state.active_trick_label = label;
            triggered = Some(label);
        }
    } else {
        let flips = count_flips(state.air_pitch_accum_rad);
        if flips > state.frontflip_count {
            state.frontflip_count = flips;
            let label = entry_label(TrickTag::Frontflip, flips);
            state.upsert_trick(TrickTag::Frontflip, flips, PTS_FRONTFLIP * flips);
            state.active_trick_label = label;
            triggered = Some(label);
        }
    }

    // 3. Tailwhip (deck spins 2π around headtube; stackable while airborne).
    if input.tailwhip_just_pressed {
        if !state.tailwhip_active {
            state.tailwhip_active = true;
            state.deck_whip_yaw_rad = 0.0;
            state.tailwhip_remaining_rad = TAU;
        } else {
            state.tailwhip_remaining_rad += TAU;
        }
        triggered = Some(state.increment_trick(TrickTag::Tailwhip, PTS_TAILWHIP));
    }
    if state.tailwhip_active {
        let whip_step = (TAU / tuning.tailwhip_duration_secs) * dt;
        if state.tailwhip_remaining_rad <= whip_step {
            state.deck_whip_yaw_rad = 0.0;
            state.tailwhip_remaining_rad = 0.0;
            state.tailwhip_active = false;
        } else {
            state.deck_whip_yaw_rad += whip_step;
            state.tailwhip_remaining_rad -= whip_step;
        }
    }

    // 4. Barspin (handlebars spin 2π; stackable while airborne).
    if input.barspin_just_pressed {
        if !state.barspin_active {
            state.barspin_active = true;
            state.steer_bar_yaw_rad = 0.0;
            state.barspin_remaining_rad = TAU;
        } else {
            state.barspin_remaining_rad += TAU;
        }
        triggered = Some(state.increment_trick(TrickTag::Barspin, PTS_BARSPIN));
    }
    if state.barspin_active {
        let bar_step = (TAU / tuning.barspin_duration_secs) * dt;
        if state.barspin_remaining_rad <= bar_step {
            state.steer_bar_yaw_rad = 0.0;
            state.barspin_remaining_rad = 0.0;
            state.barspin_active = false;
        } else {
            state.steer_bar_yaw_rad += bar_step;
            state.barspin_remaining_rad -= bar_step;
        }
    } else {
        let target_bar = -input.steer * MAX_GROUND_BAR_YAW_RAD;
        state.steer_bar_yaw_rad +=
            (target_bar - state.steer_bar_yaw_rad) * exp_blend(BAR_STEER_BLEND_HZ, dt);
    }

    // 5. Superman / Tabletop (holding manual_or_style_held in air).
    if input.manual_or_style_held {
        if input.steer.abs() < SUPERMAN_MAX_STEER {
            state.superman_active = true;
            state.tabletop_active = false;
            state.superman_hold_secs += dt;
            state.air_roll_rad *= exp_decay(AIR_ROLL_RECOVER_HZ, dt);
            if !state.superman_awarded && state.superman_hold_secs >= SUPERMAN_MIN_HOLD_SECS {
                state.superman_awarded = true;
                triggered = Some(state.increment_trick(TrickTag::Superman, PTS_SUPERMAN));
            }
        } else {
            state.tabletop_active = true;
            state.superman_active = false;
            state.tabletop_hold_secs += dt;
            let target_roll = input.steer.signum() * TABLETOP_MAX_ROLL_RAD;
            state.air_roll_rad +=
                (target_roll - state.air_roll_rad) * exp_blend(TABLETOP_ROLL_BLEND_HZ, dt);
            if !state.tabletop_awarded && state.tabletop_hold_secs >= TABLETOP_MIN_HOLD_SECS {
                state.tabletop_awarded = true;
                triggered = Some(state.increment_trick(TrickTag::Tabletop, PTS_TABLETOP));
            }
        }
    } else {
        state.superman_active = false;
        state.tabletop_active = false;
        state.air_roll_rad *= exp_decay(AIR_ROLL_RECOVER_HZ, dt);
    }

    // 6. Dook No-Hander burst.
    if input.no_hander_just_pressed && !state.no_hander_active {
        state.no_hander_active = true;
        state.no_hander_timer_secs = NO_HANDER_DURATION_SECS;
        triggered = Some(state.increment_trick(TrickTag::NoHander, PTS_NO_HANDER));
    }
    if state.no_hander_active {
        state.no_hander_timer_secs = (state.no_hander_timer_secs - dt).max(0.0);
        if state.no_hander_timer_secs <= 0.0 {
            state.no_hander_active = false;
        }
    }

    // Keep cached motion Euler angles synced inside normal ground bounds while airtime uses raw values.
    motion.visual_pitch_rad = wrap_angle_rad(state.air_pitch_rad).clamp(-MAX_VISUAL_PITCH_RAD, MAX_VISUAL_PITCH_RAD);
    motion.visual_roll_rad = state.air_roll_rad.clamp(-MAX_VISUAL_ROLL_RAD, MAX_VISUAL_ROLL_RAD);
    triggered
}

fn handle_landing(
    yaw_rad: f32,
    speed_mps: &mut f32,
    motion: &mut VehicleMotionState,
    state: &mut TrickRideState,
    impact_mps: f32,
    input: TrickInput,
    tuning: &TrickTuning,
) -> (Option<&'static str>, Option<StompedCombo>, Option<BailEvent>) {
    let pitch_err = wrap_angle_rad(state.air_pitch_rad).abs();
    let whip_err = wrap_angle_rad(state.deck_whip_yaw_rad).abs();
    let bail_label = if pitch_err > BAIL_PITCH_ERR_RAD {
        Some("WIPEOUT!")
    } else if state.tailwhip_active && whip_err > TAILWHIP_BAIL_ERR_RAD {
        Some("TAILWHIP SHIN-BANGER!")
    } else {
        None
    };

    if let Some(label) = bail_label {
        let launch_speed = (speed_mps.abs() * BAIL_FWD_SPEED_FRAC).max(BAIL_MIN_FWD_SPEED_MPS);
        let dir_sign = if *speed_mps < -0.5 { -1.0 } else { 1.0 };
        let launch_vel = [
            yaw_rad.sin() * launch_speed * dir_sign,
            BAIL_UP_SPEED_MPS,
            yaw_rad.cos() * launch_speed * dir_sign,
        ];
        *speed_mps *= BAIL_SPEED_KEEP_FRAC;
        motion.suspension_vel_mps = -MAX_SUSP_IMPULSE_MPS;
        motion.visual_pitch_rad = 0.0;
        motion.visual_roll_rad = 0.0;
        state.clear_all_tricks();
        return (None, None, Some(BailEvent { launch_vel, label }));
    }

    // Clean stomp: snap orientation cleanly and compress suspension strongly on trick landings.
    let had_pending = state.pending_len > 0;
    if had_pending {
        motion.suspension_vel_mps -= (impact_mps * STOMP_SUSP_GAIN)
            .max(STOMP_MIN_SUSP_IMPULSE_MPS)
            .min(MAX_SUSP_IMPULSE_MPS);
    } else {
        motion.suspension_vel_mps -= (impact_mps * LANDING_COMPRESSION_GAIN).min(MAX_SUSP_IMPULSE_MPS);
    }
    state.clear_air_state();
    state.steer_bar_yaw_rad = -input.steer * MAX_GROUND_BAR_YAW_RAD;
    motion.visual_pitch_rad = 0.0;
    motion.visual_roll_rad = 0.0;

    if input.manual_or_style_held && *speed_mps > MANUAL_MIN_SPEED_MPS {
        state.in_manual = true;
        state.manual_pitch_rad = MANUAL_LINK_START_PITCH_RAD;
        if state.manual_time_secs <= 0.0 {
            state.upsert_trick(TrickTag::Manual, 1, MANUAL_BASE_POINTS);
        }
        state.active_trick_label = "MANUAL";
        return (Some("MANUAL"), None, None);
    }

    if had_pending {
        let stomped = state.bank_combo();
        if let Some(ref combo) = stomped
            && *speed_mps >= 0.0
        {
            *speed_mps = (*speed_mps + combo.boost_mps).min(tuning.boost_max_speed_mps);
        }
        return (None, stomped, None);
    }

    (None, None, None)
}

fn step_ground_manual(
    speed_mps: &mut f32,
    state: &mut TrickRideState,
    input: TrickInput,
    elapsed_secs: f32,
    tuning: &TrickTuning,
    dt: f32,
) -> (Option<&'static str>, Option<StompedCombo>) {
    let can_manual = input.manual_or_style_held && *speed_mps > MANUAL_MIN_SPEED_MPS;
    let mut triggered = None;
    let mut stomped = None;

    if can_manual {
        if !state.in_manual {
            state.in_manual = true;
            state.manual_time_secs = 0.0;
            state.upsert_trick(TrickTag::Manual, 1, MANUAL_BASE_POINTS);
            state.active_trick_label = "MANUAL";
            triggered = Some("MANUAL");
        } else {
            state.manual_time_secs += dt;
            let pts = MANUAL_BASE_POINTS + (state.manual_time_secs * MANUAL_POINTS_PER_SEC) as u32;
            state.upsert_trick(TrickTag::Manual, 1, pts);
        }
        let wobble = (elapsed_secs * MANUAL_WOBBLE_FREQ_RAD_S).sin() * MANUAL_WOBBLE_AMP_RAD;
        let target_pitch = MANUAL_TARGET_PITCH_RAD + wobble;
        state.manual_pitch_rad +=
            (target_pitch - state.manual_pitch_rad) * exp_blend(MANUAL_PITCH_BLEND_HZ, dt);
    } else {
        if state.in_manual {
            state.clear_manual();
            stomped = state.bank_combo();
            if let Some(ref combo) = stomped
                && *speed_mps >= 0.0
            {
                *speed_mps = (*speed_mps + combo.boost_mps).min(tuning.boost_max_speed_mps);
            }
        }
        state.manual_pitch_rad *= exp_decay(MANUAL_PITCH_BLEND_HZ, dt);
        if state.manual_pitch_rad.abs() < 0.001 {
            state.manual_pitch_rad = 0.0;
        }
    }

    (triggered, stomped)
}

fn active_display_label(state: &TrickRideState, in_air: bool) -> &'static str {
    if state.no_hander_active {
        return entry_label(TrickTag::NoHander, 1);
    }
    if state.tailwhip_active {
        for entry in state.pending_tricks[..state.pending_len].iter().flatten() {
            if entry.tag == TrickTag::Tailwhip {
                return entry_label(TrickTag::Tailwhip, entry.count);
            }
        }
        return "TAILWHIP";
    }
    if state.barspin_active {
        for entry in state.pending_tricks[..state.pending_len].iter().flatten() {
            if entry.tag == TrickTag::Barspin {
                return entry_label(TrickTag::Barspin, entry.count);
            }
        }
        return "BARSPIN";
    }
    if state.superman_active {
        return "SUPERMAN";
    }
    if state.tabletop_active {
        return "TABLETOP";
    }
    if in_air || state.in_manual {
        return state.active_trick_label;
    }
    ""
}

fn build_snapshot(state: &TrickRideState, in_air: bool) -> TrickAnimSnapshot {
    TrickAnimSnapshot {
        wheel_spin_rad: state.wheel_spin_rad,
        crank_spin_rad: state.crank_spin_rad,
        steer_bar_yaw_rad: state.steer_bar_yaw_rad,
        deck_whip_yaw_rad: state.deck_whip_yaw_rad,
        hop_charge: state.hop_charge,
        manual_pitch_rad: state.manual_pitch_rad,
        in_air,
        in_manual: state.in_manual,
        tailwhip_active: state.tailwhip_active,
        barspin_active: state.barspin_active,
        superman_active: state.superman_active,
        tabletop_active: state.tabletop_active,
        no_hander_active: state.no_hander_active,
        combo_count: state.pending_len as u32,
        pending_points: state.pending_points_total(),
        active_trick_label: active_display_label(state, in_air),
    }
}

/// Step a [`TrickRideKind::TrickScooter`] or [`TrickRideKind::BmxBike`] for one fixed tick.
#[allow(clippy::too_many_arguments)]
pub fn step_trick_ride(
    kind: TrickRideKind,
    pos: &mut [f32; 3],
    yaw_rad: &mut f32,
    speed_mps: &mut f32,
    motion: &mut VehicleMotionState,
    state: &mut TrickRideState,
    dt: f32,
    elapsed_secs: f32,
    input: TrickInput,
    mut sample_surface: impl FnMut(f32, f32, f32) -> LandSurfaceSample,
) -> TrickStepOutcome {
    let tuning = tuning_for(kind);
    let dt = sanitize_finite(dt, DEFAULT_STEP_DT_SECS).clamp(MIN_STEP_DT_SECS, MAX_STEP_DT_SECS);
    let elapsed_secs = sanitize_finite(elapsed_secs, 0.0);
    let clean_input = TrickInput {
        throttle: sanitize_finite(input.throttle, 0.0).clamp(-1.0, 1.0),
        steer: sanitize_finite(input.steer, 0.0).clamp(-1.0, 1.0),
        ..input
    };
    sanitize_state_and_motion(pos, yaw_rad, speed_mps, motion, state);

    let prev_speed = *speed_mps;
    let prev_y = pos[1];
    let pre_surface = motion
        .cached_land_surface([pos[0], pos[2]])
        .unwrap_or_else(|| sanitize_surface(sample_surface(pos[0], pos[2], *yaw_rad), prev_y));
    let pre_deep_water = pre_surface
        .water_y_m
        .is_some_and(|wy| wy - pre_surface.surface_y_m > DEEP_WATER_DEPTH_M);

    // 1. Speed, wheel spin, and BMX crank cadence.
    step_longitudinal_speed(
        speed_mps,
        clean_input.throttle,
        clean_input.sprint_boost,
        pre_deep_water,
        motion.airborne,
        tuning,
        dt,
    );
    state.wheel_spin_rad += (*speed_mps * dt) / tuning.wheel_radius_m;
    if tuning.has_cranks
        && !motion.airborne
        && !pre_deep_water
        && clean_input.throttle.abs() > THROTTLE_DEADZONE
        && speed_mps.abs() > 0.1
    {
        let crank_omega = ((*speed_mps / tuning.wheel_radius_m) * BMX_CRANK_GEAR_RATIO)
            .clamp(-BMX_MAX_CRANK_OMEGA_RAD_S, BMX_MAX_CRANK_OMEGA_RAD_S);
        state.crank_spin_rad -= crank_omega * dt;
    }

    // 2. Ground steering (air yaw spin runs in `step_air_tricks`).
    let reverse_sign = if *speed_mps < REVERSE_STEER_SPEED_MPS {
        -1.0
    } else {
        1.0
    };
    let steer_speed_factor = if speed_mps.abs() < 0.08 {
        0.0
    } else {
        (speed_mps.abs() / 6.0).clamp(0.45, 1.2)
    };
    if !motion.airborne {
        *yaw_rad -= clean_input.steer * reverse_sign * tuning.steer_rate_rad * steer_speed_factor * dt;
        let target_bar = -clean_input.steer * MAX_GROUND_BAR_YAW_RAD;
        state.steer_bar_yaw_rad +=
            (target_bar - state.steer_bar_yaw_rad) * exp_blend(BAR_STEER_BLEND_HZ, dt);
    }

    pos[0] += yaw_rad.sin() * (*speed_mps) * dt;
    pos[2] += yaw_rad.cos() * (*speed_mps) * dt;

    // 3. Post-step surface sample and deep-water handling.
    let surface = sanitize_surface(sample_surface(pos[0], pos[2], *yaw_rad), prev_y);
    motion.store_land_surface([pos[0], pos[2]], surface);
    let in_deep_water = surface
        .water_y_m
        .is_some_and(|wy| wy - surface.surface_y_m > DEEP_WATER_DEPTH_M);
    let ground_target_y = surface.surface_y_m + tuning.ground_offset_m;

    let mut jumped = false;
    let mut trick_triggered = None;
    let mut stomped_combo = None;
    let mut bailed = None;

    if in_deep_water {
        let water_y = surface.water_y_m.unwrap_or(ground_target_y);
        let bob = (elapsed_secs * 2.4 + pos[0] * 0.07).sin() * 0.08
            + (elapsed_secs * 3.9 + pos[2] * 0.05).cos() * 0.03;
        let float_target_y = (water_y - 0.14 + bob).max(ground_target_y);
        pos[1] += (float_target_y - pos[1]) * exp_blend(WATER_BUOYANCY_RATE_HZ, dt);
        motion.vel_y_mps = 0.0;
        motion.airborne = false;
        motion.drift_slip_rad = 0.0;
        motion.visual_pitch_rad = (elapsed_secs * 2.1 + pos[0] * 0.05).sin() * 0.05;
        motion.visual_roll_rad = (elapsed_secs * 1.7 + pos[2] * 0.06).cos() * 0.06;
        state.clear_all_tricks();
        step_suspension_spring(motion, tuning, dt);
        return TrickStepOutcome {
            pose: DriveStepPose {
                visual_y_m: pos[1] + motion.suspension_offset_m,
                visual_pitch_rad: motion.visual_pitch_rad,
                visual_yaw_rad: *yaw_rad,
                visual_roll_rad: motion.visual_roll_rad,
                landed_impact_mps: 0.0,
                in_deep_water: true,
            },
            anim: build_snapshot(state, false),
            jumped: false,
            trick_triggered: None,
            stomped_combo: None,
            bailed: None,
        };
    }

    // 4. Vertical motion: bunny-hop charge/release, ramp launch, parabolic air, and landing.
    let mut landed_impact_mps = 0.0;
    if motion.airborne {
        motion.vel_y_mps -= VEHICLE_GRAVITY_MPS2 * dt;
        pos[1] += motion.vel_y_mps * dt;
        if pos[1] <= ground_target_y {
            landed_impact_mps = (-motion.vel_y_mps).max(0.0);
            pos[1] = ground_target_y;
            motion.vel_y_mps = 0.0;
            motion.airborne = false;
            let (trig, stomp, bail) = handle_landing(
                *yaw_rad,
                speed_mps,
                motion,
                state,
                landed_impact_mps,
                clean_input,
                tuning,
            );
            trick_triggered = trig;
            stomped_combo = stomp;
            bailed = bail;
        } else {
            trick_triggered = step_air_tricks(yaw_rad, motion, state, clean_input, tuning, dt);
        }
    } else {
        let was_charging = state.hop_charging;
        let quick_tap = clean_input.hop_just_pressed && !clean_input.hop_held;
        let releasing_hop = clean_input.hop_just_released || (was_charging && !clean_input.hop_held);

        if clean_input.hop_held {
            state.hop_charging = true;
            state.hop_charge = (state.hop_charge + dt / HOP_CHARGE_SECS).min(1.0);
        }

        let dy = ground_target_y - prev_y;
        let ground_vy = if dy > MAX_GROUND_STEP_JUMP_M {
            0.0
        } else {
            (dy / dt).clamp(-MAX_RAMP_LAUNCH_VY_MPS, MAX_RAMP_LAUNCH_VY_MPS)
        };
        let slope_up_vy = if surface.pitch_rad < 0.0 {
            (-surface.pitch_rad).min(1.1).tan() * speed_mps.abs()
        } else {
            0.0
        };
        let effective_up_vy = ground_vy.max(slope_up_vy).min(MAX_RAMP_LAUNCH_VY_MPS);

        if (releasing_hop && state.hop_charge > 0.0) || quick_tap {
            let charge = state.hop_charge;
            let base_pop = HOP_MIN_VY_MPS + (HOP_MAX_VY_MPS - HOP_MIN_VY_MPS) * charge;
            let speed_bonus =
                (speed_mps.abs() / tuning.base_max_speed_mps).clamp(0.0, 1.0) * HOP_SPEED_BONUS_MAX_MPS;
            let ramp_bonus = effective_up_vy.max(0.0) * HOP_RAMP_VY_BONUS_FRAC;
            motion.vel_y_mps = (base_pop + speed_bonus + ramp_bonus).min(MAX_RAMP_LAUNCH_VY_MPS);
            motion.airborne = true;
            pos[1] = (pos[1] + HOP_CLEARANCE_M).max(ground_target_y + HOP_CLEARANCE_M);
            motion.suspension_offset_m = 0.06;
            motion.suspension_vel_mps = 1.4;
            state.hop_charge = 0.0;
            state.hop_charging = false;
            state.clear_air_state();
            state.air_pitch_rad = (state.manual_pitch_rad + HOP_INITIAL_NOSE_UP_RAD)
                .min(HOP_INITIAL_NOSE_UP_RAD);
            state.clear_manual();
            state.manual_pitch_rad = 0.0;
            jumped = true;
        } else {
            let ballistic_y = prev_y + motion.vel_y_mps * dt - 0.5 * VEHICLE_GRAVITY_MPS2 * dt * dt;
            let launching = speed_mps.abs() >= RAMP_MIN_SPEED_MPS
                && (motion.vel_y_mps - ground_vy) > RAMP_LAUNCH_THRESH_MPS
                && ballistic_y > ground_target_y + RAMP_AIRBORNE_CLEARANCE_M;
            if launching {
                motion.airborne = true;
                motion.vel_y_mps = motion.vel_y_mps.clamp(0.0, MAX_RAMP_LAUNCH_VY_MPS);
                pos[1] = (prev_y + motion.vel_y_mps * dt).max(ground_target_y);
                state.hop_charge = 0.0;
                state.hop_charging = false;
                state.clear_air_state();
                state.air_pitch_rad = motion.visual_pitch_rad + state.manual_pitch_rad;
                state.clear_manual();
                state.manual_pitch_rad = 0.0;
            } else {
                let blend_hz = if effective_up_vy > motion.vel_y_mps {
                    RAMP_GROUND_VY_RISE_HZ
                } else {
                    RAMP_GROUND_VY_FALL_HZ
                };
                motion.vel_y_mps += (effective_up_vy - motion.vel_y_mps) * exp_blend(blend_hz, dt);
                pos[1] = ground_target_y;

                let (m_trig, m_stomp) =
                    step_ground_manual(speed_mps, state, clean_input, elapsed_secs, tuning, dt);
                trick_triggered = m_trig;
                stomped_combo = m_stomp;
            }
        }
    }

    // 5. Suspension spring (with bunny-hop crouch override while charging on ground).
    if !motion.airborne && state.hop_charging {
        let target_crouch = HOP_CROUCH_OFFSET_M * state.hop_charge;
        motion.suspension_offset_m +=
            (target_crouch - motion.suspension_offset_m) * exp_blend(18.0, dt);
        motion.suspension_vel_mps = 0.0;
    } else {
        step_suspension_spring(motion, tuning, dt);
    }

    // 6. Visual chassis pitch, tire-contact lift, and inward carving roll (`steer > 0` => +Z roll).
    let (visual_pitch_rad, visual_roll_rad, pitch_lift_m) = if motion.airborne {
        (state.air_pitch_rad, state.air_roll_rad, 0.0)
    } else {
        let accel_mps2 = ((*speed_mps - prev_speed) / dt).clamp(-50.0, 50.0);
        let squat_pitch = -accel_mps2 * tuning.squat_gain;
        let target_pitch = surface.pitch_rad + squat_pitch;
        let target_roll = surface.roll_rad + clean_input.steer * steer_speed_factor * tuning.lean_roll_rad;
        motion.visual_pitch_rad = (motion.visual_pitch_rad
            + (target_pitch - motion.visual_pitch_rad) * exp_blend(TILT_SMOOTH_RATE_HZ, dt))
        .clamp(-MAX_VISUAL_PITCH_RAD, MAX_VISUAL_PITCH_RAD);
        motion.visual_roll_rad = (motion.visual_roll_rad
            + (target_roll - motion.visual_roll_rad) * exp_blend(TILT_SMOOTH_RATE_HZ, dt))
        .clamp(-MAX_VISUAL_ROLL_RAD, MAX_VISUAL_ROLL_RAD);
        let visual_pitch = motion.visual_pitch_rad + state.manual_pitch_rad;
        let lift_m = grounded_pitch_lift_m(tuning, visual_pitch - surface.pitch_rad);
        (visual_pitch, motion.visual_roll_rad, lift_m)
    };

    TrickStepOutcome {
        pose: DriveStepPose {
            visual_y_m: pos[1] + motion.suspension_offset_m + pitch_lift_m,
            visual_pitch_rad,
            visual_yaw_rad: *yaw_rad,
            visual_roll_rad,
            landed_impact_mps,
            in_deep_water: false,
        },
        anim: build_snapshot(state, motion.airborne),
        jumped,
        trick_triggered,
        stomped_combo,
        bailed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn flat_ground(_x: f32, _z: f32, _yaw: f32) -> LandSurfaceSample {
        LandSurfaceSample {
            surface_y_m: 0.0,
            pitch_rad: 0.0,
            roll_rad: 0.0,
            water_y_m: None,
        }
    }

    fn launch_high_air(
        kind: TrickRideKind,
        speed_mps: f32,
        vy_mps: f32,
    ) -> ([f32; 3], f32, f32, VehicleMotionState, TrickRideState) {
        let pos = [0.0, 4.0, 0.0];
        let yaw = 0.0;
        let motion = VehicleMotionState {
            vel_y_mps: vy_mps,
            airborne: true,
            ..VehicleMotionState::default()
        };
        let state = TrickRideState::default();
        let _ = kind;
        (pos, yaw, speed_mps, motion, state)
    }

    #[test]
    fn ground_speeds_boost_drag_and_inward_lean_sign_hold() {
        // Right turn (`steer > 0`) MUST produce positive Z roll (inward two-wheel lean right).
        for (kind, base_cap, boost_cap) in [
            (TrickRideKind::TrickScooter, 22.0, 26.0),
            (TrickRideKind::BmxBike, 24.0, 29.0),
        ] {
            let mut pos = [0.0; 3];
            let mut yaw = 0.0;
            let mut speed = 0.0;
            let mut motion = VehicleMotionState::default();
            let mut state = TrickRideState::default();
            let mut last = None;

            for i in 0..90 {
                last = Some(step_trick_ride(
                    kind,
                    &mut pos,
                    &mut yaw,
                    &mut speed,
                    &mut motion,
                    &mut state,
                    DT,
                    i as f32 * DT,
                    TrickInput {
                        throttle: 1.0,
                        steer: 1.0,
                        ..Default::default()
                    },
                    flat_ground,
                ));
            }
            let out = last.expect("stepped");
            assert!(
                speed > base_cap - 0.5 && speed <= boost_cap,
                "{kind:?} base speed={speed:.2} expected near {base_cap}"
            );
            assert!(
                out.pose.visual_roll_rad > 0.15,
                "{kind:?} right turn should lean inward (+Z roll), got {}",
                out.pose.visual_roll_rad
            );
            assert!(
                out.anim.wheel_spin_rad > 20.0,
                "{kind:?} wheel should spin forward"
            );
            if kind == TrickRideKind::BmxBike {
                assert!(
                    out.anim.crank_spin_rad < -5.0,
                    "BMX forward pedaling should decrease crank_spin_rad, got {}",
                    out.anim.crank_spin_rad
                );
            } else {
                assert_eq!(out.anim.crank_spin_rad, 0.0);
            }

            // Sprint boost lifts speed above base cap toward boost cap.
            for i in 90..150 {
                step_trick_ride(
                    kind,
                    &mut pos,
                    &mut yaw,
                    &mut speed,
                    &mut motion,
                    &mut state,
                    DT,
                    i as f32 * DT,
                    TrickInput {
                        throttle: 1.0,
                        sprint_boost: true,
                        ..Default::default()
                    },
                    flat_ground,
                );
            }
            assert!(
                speed > base_cap + 2.0 && speed <= boost_cap + 0.01,
                "{kind:?} boost speed={speed:.2} expected near {boost_cap}"
            );
        }

        // Opposite-input braking slows faster than coasting.
        let mut p_c = [0.0; 3];
        let mut y_c = 0.0;
        let mut s_c = 20.0;
        let mut m_c = VehicleMotionState::default();
        let mut st_c = TrickRideState::default();
        let mut p_b = [0.0; 3];
        let mut y_b = 0.0;
        let mut s_b = 20.0;
        let mut m_b = VehicleMotionState::default();
        let mut st_b = TrickRideState::default();
        for i in 0..10 {
            step_trick_ride(TrickRideKind::BmxBike, &mut p_c, &mut y_c, &mut s_c, &mut m_c, &mut st_c, DT, i as f32 * DT, TrickInput::default(), flat_ground);
            step_trick_ride(TrickRideKind::BmxBike, &mut p_b, &mut y_b, &mut s_b, &mut m_b, &mut st_b, DT, i as f32 * DT, TrickInput { throttle: -1.0, ..Default::default() }, flat_ground);
        }
        assert!(s_b < s_c - 6.0, "braking {s_b:.2} should beat coast {s_c:.2}");
    }

    #[test]
    fn coast_drag_is_dt_invariant() {
        let run = |hz: usize| {
            let dt = 1.0 / hz as f32;
            let mut pos = [0.0; 3];
            let mut yaw = 0.0;
            let mut speed = 18.0;
            let mut motion = VehicleMotionState::default();
            let mut state = TrickRideState::default();
            for i in 0..hz {
                step_trick_ride(
                    TrickRideKind::BmxBike,
                    &mut pos,
                    &mut yaw,
                    &mut speed,
                    &mut motion,
                    &mut state,
                    dt,
                    i as f32 * dt,
                    TrickInput::default(),
                    flat_ground,
                );
            }
            speed
        };
        let s30 = run(30);
        let s60 = run(60);
        let s120 = run(120);
        assert!((s30 - s60).abs() < 0.05, "30Hz={s30} vs 60Hz={s60}");
        assert!((s120 - s60).abs() < 0.05, "120Hz={s120} vs 60Hz={s60}");
    }

    #[test]
    fn bunny_hop_charge_and_quick_tap_launch_properly() {
        // Charged hop compresses suspension and launches higher than quick tap.
        let mut pos = [0.0; 3];
        let mut yaw = 0.0;
        let mut speed = 6.0;
        let mut motion = VehicleMotionState::default();
        let mut state = TrickRideState::default();
        let mut min_susp = 0.0_f32;
        for i in 0..30 {
            let out = step_trick_ride(
                TrickRideKind::TrickScooter,
                &mut pos,
                &mut yaw,
                &mut speed,
                &mut motion,
                &mut state,
                DT,
                i as f32 * DT,
                TrickInput {
                    hop_held: true,
                    hop_just_pressed: i == 0,
                    ..Default::default()
                },
                flat_ground,
            );
            min_susp = min_susp.min(motion.suspension_offset_m);
            assert!(!out.jumped);
        }
        assert!(state.hop_charge > 0.99, "expected full charge, got {}", state.hop_charge);
        assert!(min_susp < -0.06, "expected hop crouch compression, got {min_susp}");
        let release = step_trick_ride(
            TrickRideKind::TrickScooter,
            &mut pos,
            &mut yaw,
            &mut speed,
            &mut motion,
            &mut state,
            DT,
            0.5,
            TrickInput {
                hop_just_released: true,
                ..Default::default()
            },
            flat_ground,
        );
        assert!(release.jumped && release.anim.in_air);
        let charged_vy = motion.vel_y_mps;
        assert!(charged_vy > 10.0, "expected charged vy > 10.0, got {charged_vy}");

        // Quick tap on single frame (`hop_just_pressed && !hop_held`).
        let mut pos_q = [0.0; 3];
        let mut yaw_q = 0.0;
        let mut speed_q = 6.0;
        let mut motion_q = VehicleMotionState::default();
        let mut state_q = TrickRideState::default();
        let tap = step_trick_ride(
            TrickRideKind::TrickScooter,
            &mut pos_q,
            &mut yaw_q,
            &mut speed_q,
            &mut motion_q,
            &mut state_q,
            DT,
            0.0,
            TrickInput {
                hop_just_pressed: true,
                ..Default::default()
            },
            flat_ground,
        );
        assert!(tap.jumped && motion_q.vel_y_mps >= HOP_MIN_VY_MPS);
        assert!(charged_vy > motion_q.vel_y_mps + 3.0);
    }

    #[test]
    fn ramp_launch_catches_big_air_at_moderate_speed() {
        let mut pos = [0.0; 3];
        let mut yaw = 0.0;
        let mut speed = 10.0;
        let mut motion = VehicleMotionState::default();
        let mut state = TrickRideState::default();
        let ramp = |_x: f32, z: f32, _yaw: f32| {
            let (y, pitch) = if z < 8.0 {
                (z.max(0.0) * 0.65, -0.58)
            } else {
                (0.0, 0.0)
            };
            LandSurfaceSample {
                surface_y_m: y,
                pitch_rad: pitch,
                roll_rad: 0.0,
                water_y_m: None,
            }
        };
        let mut max_air_vy = 0.0_f32;
        let mut saw_air = false;
        for i in 0..120 {
            let out = step_trick_ride(
                TrickRideKind::BmxBike,
                &mut pos,
                &mut yaw,
                &mut speed,
                &mut motion,
                &mut state,
                DT,
                i as f32 * DT,
                TrickInput {
                    throttle: 1.0,
                    ..Default::default()
                },
                ramp,
            );
            if out.anim.in_air {
                saw_air = true;
                max_air_vy = max_air_vy.max(motion.vel_y_mps);
            }
        }
        assert!(saw_air, "expected seamless launch off ramp lip");
        assert!(max_air_vy > 5.5 && max_air_vy <= MAX_RAMP_LAUNCH_VY_MPS);
    }

    #[test]
    fn manual_links_air_combo_and_banks_on_release_with_boost() {
        let (mut pos, mut yaw, mut speed, mut motion, mut state) =
            launch_high_air(TrickRideKind::BmxBike, 12.0, 5.0);
        let mut saw_bank_before_release = false;

        // Do a quick barspin in air, then hold manual while landing.
        step_trick_ride(
            TrickRideKind::BmxBike,
            &mut pos,
            &mut yaw,
            &mut speed,
            &mut motion,
            &mut state,
            DT,
            0.0,
            TrickInput {
                barspin_just_pressed: true,
                manual_or_style_held: true,
                ..Default::default()
            },
            flat_ground,
        );
        // Step until grounded into manual (keep steer at 0.0 so we don't tabletop).
        for i in 1..60 {
            let out = step_trick_ride(
                TrickRideKind::BmxBike,
                &mut pos,
                &mut yaw,
                &mut speed,
                &mut motion,
                &mut state,
                DT,
                i as f32 * DT,
                TrickInput {
                    throttle: 0.0,
                    manual_or_style_held: true,
                    ..Default::default()
                },
                flat_ground,
            );
            if out.stomped_combo.is_some() {
                saw_bank_before_release = true;
            }
        }
        assert!(!saw_bank_before_release, "landing into manual should not bank yet");
        assert!(state.in_manual, "should be rolling in linked manual");
        assert!(
            state.manual_pitch_rad < -0.20,
            "manual should lift nose up (-X pitch), got {}",
            state.manual_pitch_rad
        );
        assert!(state.pending_len >= 2, "expected air trick + manual linked");

        let speed_before_bank = speed;
        let banked = step_trick_ride(
            TrickRideKind::BmxBike,
            &mut pos,
            &mut yaw,
            &mut speed,
            &mut motion,
            &mut state,
            DT,
            1.1,
            TrickInput::default(),
            flat_ground,
        );
        let combo = banked.stomped_combo.expect("releasing manual should bank combo");
        assert!(combo.label.contains("BARSPIN"), "label={}", combo.label);
        assert!(combo.label.contains("MANUAL"), "label={}", combo.label);
        assert!(combo.trick_count >= 2 && combo.points > 400);
        assert!(speed > speed_before_bank + 2.5, "expected stomp speed boost");
    }

    #[test]
    fn all_air_tricks_trigger_stack_and_stomp_cleanly() {
        // Test backflip + double tailwhip + double barspin + 360 + superman + no-hander.
        let (mut pos, mut yaw, mut speed, mut motion, mut state) =
            launch_high_air(TrickRideKind::TrickScooter, 14.0, 14.0);
        let mut saw_superman = false;
        let mut saw_no_hander = false;
        let mut saw_double_whip = false;
        let mut saw_double_bar = false;
        let mut saw_backflip = false;
        let mut saw_360 = false;
        let mut stomped = None;

        for i in 0..180 {
            let t = i as f32 * DT;
            // First 0.85s: backflip (`throttle = -1.0`) + spin (`steer = 1.0`).
            // Hold superman after flip finishes; tap tailwhips & barspins spaced apart.
            let throttle = if i < 50 { -1.0 } else { 0.0 };
            let steer = if i < 56 { 1.0 } else { 0.0 };
            let barspin_just_pressed = i == 2 || i == 22;
            let tailwhip_just_pressed = i == 4 || i == 30;
            let no_hander_just_pressed = i == 42;
            let manual_or_style_held = (56..80).contains(&i);
            let out = step_trick_ride(
                TrickRideKind::TrickScooter,
                &mut pos,
                &mut yaw,
                &mut speed,
                &mut motion,
                &mut state,
                DT,
                t,
                TrickInput {
                    throttle,
                    steer,
                    barspin_just_pressed,
                    tailwhip_just_pressed,
                    no_hander_just_pressed,
                    manual_or_style_held,
                    ..Default::default()
                },
                flat_ground,
            );
            saw_superman |= out.anim.superman_active && out.trick_triggered == Some("SUPERMAN");
            saw_no_hander |= out.anim.no_hander_active && out.trick_triggered == Some("DOOK NO-HANDER");
            saw_double_whip |= out.trick_triggered == Some("DOUBLE TAILWHIP");
            saw_double_bar |= out.trick_triggered == Some("DOUBLE BARSPIN");
            saw_backflip |= out.trick_triggered == Some("BACKFLIP");
            saw_360 |= out.trick_triggered == Some("360");
            if let Some(c) = out.stomped_combo {
                stomped = Some(c);
                break;
            }
            assert!(out.bailed.is_none(), "unexpected bail: {:?}", out.bailed);
        }

        assert!(saw_backflip, "expected BACKFLIP");
        assert!(saw_360, "expected 360");
        assert!(saw_double_whip, "expected DOUBLE TAILWHIP");
        assert!(saw_double_bar, "expected DOUBLE BARSPIN");
        assert!(saw_superman, "expected SUPERMAN");
        assert!(saw_no_hander, "expected DOOK NO-HANDER");
        let combo = stomped.expect("expected clean stomped combo");
        assert!(combo.label.contains("BACKFLIP"), "label={}", combo.label);
        assert!(combo.label.contains("DOUBLE TAILWHIP"), "label={}", combo.label);
        assert!(combo.label.contains("DOUBLE BARSPIN"), "label={}", combo.label);
        assert!(combo.label.contains("360"), "label={}", combo.label);
        assert!(combo.label.contains("SUPERMAN"), "label={}", combo.label);
        assert!(combo.label.contains("DOOK NO-HANDER"), "label={}", combo.label);
        assert!(combo.trick_count >= 6, "count={}", combo.trick_count);
    }

    #[test]
    fn frontflip_and_tabletop_work_in_air() {
        let (mut pos, mut yaw, mut speed, mut motion, mut state) =
            launch_high_air(TrickRideKind::BmxBike, 12.0, 12.0);
        let mut saw_frontflip = false;
        let mut saw_tabletop = false;
        let mut max_roll = 0.0_f32;
        for i in 0..140 {
            let out = step_trick_ride(
                TrickRideKind::BmxBike,
                &mut pos,
                &mut yaw,
                &mut speed,
                &mut motion,
                &mut state,
                DT,
                i as f32 * DT,
                TrickInput {
                    throttle: if i < 53 { 1.0 } else { 0.0 },
                    steer: if (56..80).contains(&i) { 1.0 } else { 0.0 },
                    manual_or_style_held: (56..80).contains(&i),
                    ..Default::default()
                },
                flat_ground,
            );
            saw_frontflip |= out.trick_triggered == Some("FRONTFLIP");
            saw_tabletop |= out.anim.tabletop_active && out.trick_triggered == Some("TABLETOP");
            max_roll = max_roll.max(out.pose.visual_roll_rad.abs());
        }
        assert!(saw_frontflip, "expected FRONTFLIP");
        assert!(saw_tabletop, "expected TABLETOP");
        assert!(max_roll > 0.75, "tabletop should whip sideways, max_roll={max_roll}");
    }

    #[test]
    fn bail_triggers_for_inverted_landing_and_incomplete_tailwhip() {
        // 1. Inverted landing -> WIPEOUT!
        let (mut pos, mut yaw, mut speed, mut motion, mut state) =
            launch_high_air(TrickRideKind::BmxBike, 12.0, -5.0);
        pos[1] = 0.05;
        state.air_pitch_rad = PI;
        let inv = step_trick_ride(
            TrickRideKind::BmxBike,
            &mut pos,
            &mut yaw,
            &mut speed,
            &mut motion,
            &mut state,
            DT,
            0.0,
            TrickInput::default(),
            flat_ground,
        );
        let bail = inv.bailed.expect("inverted landing must bail");
        assert_eq!(bail.label, "WIPEOUT!");
        assert!(bail.launch_vel[1] > 4.0 && bail.launch_vel[2] > 4.0);
        assert!(inv.stomped_combo.is_none());

        // 1b. Boundary: pitch error just inside 1.15 rad stomps cleanly; > 1.15 rad bails.
        let (mut p_ok, mut y_ok, mut s_ok, mut m_ok, mut st_ok) =
            launch_high_air(TrickRideKind::BmxBike, 10.0, -5.0);
        p_ok[1] = 0.04;
        st_ok.air_pitch_rad = 1.05;
        st_ok.upsert_trick(TrickTag::Barspin, 1, PTS_BARSPIN);
        let ok_out = step_trick_ride(
            TrickRideKind::BmxBike,
            &mut p_ok,
            &mut y_ok,
            &mut s_ok,
            &mut m_ok,
            &mut st_ok,
            DT,
            0.0,
            TrickInput::default(),
            flat_ground,
        );
        assert!(ok_out.bailed.is_none() && ok_out.stomped_combo.is_some());

        // 2. Incomplete tailwhip -> TAILWHIP SHIN-BANGER!
        let (mut pos2, mut yaw2, mut speed2, mut motion2, mut state2) =
            launch_high_air(TrickRideKind::TrickScooter, 10.0, -5.0);
        pos2[1] = 0.04;
        state2.tailwhip_active = true;
        state2.deck_whip_yaw_rad = PI;
        state2.tailwhip_remaining_rad = PI;
        let whip_bail = step_trick_ride(
            TrickRideKind::TrickScooter,
            &mut pos2,
            &mut yaw2,
            &mut speed2,
            &mut motion2,
            &mut state2,
            DT,
            0.0,
            TrickInput::default(),
            flat_ground,
        );
        let wb = whip_bail.bailed.expect("half-finished tailwhip must bail");
        assert_eq!(wb.label, "TAILWHIP SHIN-BANGER!");
        assert_eq!(whip_bail.anim.combo_count, 0);

        // 2b. Tailwhip within 0.90 rad of completion snaps cleanly without bailing.
        let (mut p_snap, mut y_snap, mut s_snap, mut m_snap, mut st_snap) =
            launch_high_air(TrickRideKind::TrickScooter, 10.0, -5.0);
        p_snap[1] = 0.04;
        st_snap.tailwhip_active = true;
        st_snap.deck_whip_yaw_rad = TAU - 0.55;
        st_snap.tailwhip_remaining_rad = 0.55;
        st_snap.upsert_trick(TrickTag::Tailwhip, 1, PTS_TAILWHIP);
        let snap_out = step_trick_ride(
            TrickRideKind::TrickScooter,
            &mut p_snap,
            &mut y_snap,
            &mut s_snap,
            &mut m_snap,
            &mut st_snap,
            DT,
            0.0,
            TrickInput::default(),
            flat_ground,
        );
        assert!(snap_out.bailed.is_none());
        assert_eq!(snap_out.anim.deck_whip_yaw_rad, 0.0);
        let c = snap_out.stomped_combo.expect("snapped tailwhip should stomp");
        assert_eq!(c.points, PTS_TAILWHIP);
    }

    #[test]
    fn left_lean_ramp_hop_bonus_double_flip_and_combo_multiplier_hold() {
        // Left turn (`steer < 0`) leans left -> negative Z roll.
        let mut pos = [0.0; 3];
        let mut yaw = 0.0;
        let mut speed = 12.0;
        let mut motion = VehicleMotionState::default();
        let mut state = TrickRideState::default();
        let mut out = None;
        for i in 0..30 {
            out = Some(step_trick_ride(
                TrickRideKind::TrickScooter,
                &mut pos,
                &mut yaw,
                &mut speed,
                &mut motion,
                &mut state,
                DT,
                i as f32 * DT,
                TrickInput {
                    throttle: 1.0,
                    steer: -1.0,
                    ..Default::default()
                },
                flat_ground,
            ));
        }
        assert!(
            out.expect("stepped").pose.visual_roll_rad < -0.15,
            "left turn should lean inward (-Z roll)"
        );

        // Bunny-hop on an upward ramp yields extra pop over flat ground.
        let mut pr = [0.0; 3];
        let mut yr = 0.0;
        let mut sr = 12.0;
        let mut mr = VehicleMotionState::default();
        let mut str_ = TrickRideState::default();
        let ramp = |_x: f32, z: f32, _yaw: f32| LandSurfaceSample {
            surface_y_m: z.max(0.0) * 0.4,
            pitch_rad: -0.38,
            roll_rad: 0.0,
            water_y_m: None,
        };
        let r_hop = step_trick_ride(
            TrickRideKind::BmxBike,
            &mut pr,
            &mut yr,
            &mut sr,
            &mut mr,
            &mut str_,
            DT,
            0.0,
            TrickInput {
                hop_just_pressed: true,
                ..Default::default()
            },
            ramp,
        );
        assert!(r_hop.jumped && mr.vel_y_mps > HOP_MIN_VY_MPS + 1.5);

        // Double backflip + 900+ spin tier checks + exact multiplier formula.
        assert_eq!(count_flips(5.1), 0);
        assert_eq!(count_flips(5.2), 1);
        assert_eq!(count_flips(TAU + 5.2), 2);
        assert_eq!(spin_tier(5.1 * PI).2, "900+");
        // n=3: base * (1.0 + 0.5 * 2) = base * 2.0.
        assert_eq!(combo_multiplied_points(1000, 3), 2000);
        assert_eq!(combo_multiplied_points(1000, 2), 1500);
        assert_eq!(combo_multiplied_points(1000, 1), 1000);

        // Hopping out of a manual preserves the manual in the pending combo.
        let mut pm = [0.0; 3];
        let mut ym = 0.0;
        let mut sm = 10.0;
        let mut mm = VehicleMotionState::default();
        let mut stm = TrickRideState::default();
        for i in 0..10 {
            step_trick_ride(
                TrickRideKind::BmxBike,
                &mut pm,
                &mut ym,
                &mut sm,
                &mut mm,
                &mut stm,
                DT,
                i as f32 * DT,
                TrickInput {
                    manual_or_style_held: true,
                    ..Default::default()
                },
                flat_ground,
            );
        }
        assert!(stm.in_manual && stm.pending_len == 1);
        let m_hop = step_trick_ride(
            TrickRideKind::BmxBike,
            &mut pm,
            &mut ym,
            &mut sm,
            &mut mm,
            &mut stm,
            DT,
            0.2,
            TrickInput {
                hop_just_pressed: true,
                barspin_just_pressed: true,
                ..Default::default()
            },
            flat_ground,
        );
        assert!(m_hop.jumped && !stm.in_manual && stm.pending_len == 1);
    }

    #[test]
    fn deep_water_clears_air_state_and_nan_inputs_stay_finite() {
        let (mut pos, mut yaw, mut speed, mut motion, mut state) =
            launch_high_air(TrickRideKind::BmxBike, 20.0, 4.0);
        state.tailwhip_active = true;
        state.upsert_trick(TrickTag::Backflip, 1, PTS_BACKFLIP);
        let water = |_x: f32, _z: f32, _yaw: f32| LandSurfaceSample {
            surface_y_m: -2.0,
            pitch_rad: 0.0,
            roll_rad: 0.0,
            water_y_m: Some(0.0),
        };
        let out = step_trick_ride(
            TrickRideKind::BmxBike,
            &mut pos,
            &mut yaw,
            &mut speed,
            &mut motion,
            &mut state,
            DT,
            1.0,
            TrickInput {
                throttle: 1.0,
                ..Default::default()
            },
            water,
        );
        assert!(out.pose.in_deep_water && !out.anim.in_air && out.anim.combo_count == 0);

        // NaN & Inf poisoning test.
        let mut np = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY];
        let mut ny = f32::NAN;
        let mut ns = f32::INFINITY;
        let mut nm = VehicleMotionState {
            vel_y_mps: f32::NAN,
            visual_pitch_rad: f32::INFINITY,
            visual_roll_rad: f32::NEG_INFINITY,
            suspension_offset_m: f32::NAN,
            suspension_vel_mps: f32::NAN,
            ..Default::default()
        };
        let mut nst = TrickRideState::default();
        let n_out = step_trick_ride(
            TrickRideKind::TrickScooter,
            &mut np,
            &mut ny,
            &mut ns,
            &mut nm,
            &mut nst,
            f32::NAN,
            f32::INFINITY,
            TrickInput {
                throttle: f32::NAN,
                steer: f32::INFINITY,
                ..Default::default()
            },
            |_x, _z, _y| LandSurfaceSample {
                surface_y_m: f32::NAN,
                pitch_rad: f32::INFINITY,
                roll_rad: f32::NEG_INFINITY,
                water_y_m: Some(f32::NAN),
            },
        );
        assert!(np.iter().all(|v| v.is_finite()));
        assert!(ny.is_finite() && ns.is_finite());
        assert!(n_out.pose.visual_y_m.is_finite());
        assert!(n_out.pose.visual_pitch_rad.is_finite());
        assert!(n_out.pose.visual_yaw_rad.is_finite());
        assert!(n_out.pose.visual_roll_rad.is_finite());
    }

    #[test]
    fn grounded_tires_never_sink_during_accel_brake_or_manual() {
        for kind in [TrickRideKind::TrickScooter, TrickRideKind::BmxBike] {
            let tuning = tuning_for(kind);
            let mut pos = [0.0; 3];
            let mut yaw = 0.0;
            let mut speed = 0.0;
            let mut motion = VehicleMotionState::default();
            let mut state = TrickRideState::default();

            let check_flush = |phase: &str, out: &TrickStepOutcome| {
                let front_y = out.pose.visual_y_m
                    + tire_bottom_y_m(
                        tuning.wheel_radius_m,
                        tuning.front_axle_z_m,
                        out.pose.visual_pitch_rad,
                    );
                let rear_y = out.pose.visual_y_m
                    + tire_bottom_y_m(
                        tuning.wheel_radius_m,
                        tuning.rear_axle_z_m,
                        out.pose.visual_pitch_rad,
                    );
                assert!(
                    front_y >= -0.002,
                    "{kind:?} {phase}: front tire sank to {front_y:.4} m (pitch={:.3})",
                    out.pose.visual_pitch_rad
                );
                assert!(
                    rear_y >= -0.002,
                    "{kind:?} {phase}: rear tire sank to {rear_y:.4} m (pitch={:.3})",
                    out.pose.visual_pitch_rad
                );
                (front_y, rear_y)
            };

            // Full boost acceleration.
            for i in 0..60 {
                let out = step_trick_ride(
                    kind,
                    &mut pos,
                    &mut yaw,
                    &mut speed,
                    &mut motion,
                    &mut state,
                    DT,
                    i as f32 * DT,
                    TrickInput {
                        throttle: 1.0,
                        sprint_boost: true,
                        ..Default::default()
                    },
                    flat_ground,
                );
                check_flush("accel", &out);
            }

            // Full manual on flat ground keeps rear tire flush and pops front tire cleanly up.
            let mut last_manual = (0.0_f32, 0.0_f32);
            for i in 60..120 {
                let out = step_trick_ride(
                    kind,
                    &mut pos,
                    &mut yaw,
                    &mut speed,
                    &mut motion,
                    &mut state,
                    DT,
                    i as f32 * DT,
                    TrickInput {
                        throttle: 0.35,
                        manual_or_style_held: true,
                        ..Default::default()
                    },
                    flat_ground,
                );
                last_manual = check_flush("manual", &out);
            }
            assert!(last_manual.1.abs() <= 0.002, "{kind:?} manual rear tire not flush: {}", last_manual.1);
            assert!(last_manual.0 > 0.15, "{kind:?} manual front tire should lift: {}", last_manual.0);

            // Hard opposite-input braking keeps front tire flush.
            for i in 120..150 {
                let out = step_trick_ride(
                    kind,
                    &mut pos,
                    &mut yaw,
                    &mut speed,
                    &mut motion,
                    &mut state,
                    DT,
                    i as f32 * DT,
                    TrickInput {
                        throttle: -1.0,
                        ..Default::default()
                    },
                    flat_ground,
                );
                check_flush("brake", &out);
            }
        }
    }
}
