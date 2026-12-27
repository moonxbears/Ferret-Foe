//! Pure-Rust vehicle driving dynamics, suspension springs, handbrake drift, crest airtime,
//! water buoyancy/planing/current drift, ghost coasting, and wall bounce math (Godot-free).
//!
//! All angles are radians in Godot's right-handed `+Y`-up convention where forward is
//! `(sin(yaw), 0, cos(yaw))`:
//! - Positive pitch (`X` Euler rotation) tilts the `+Z` nose downward.
//! - Positive roll (`Z` Euler rotation) tilts the `+X` left side upward (right side downward).

use crate::physics::tuning::wrap_angle_rad;

/// Stylized gravity used for snappy, readable vehicle crest arcs and stunt hops (`m/s²`).
pub const VEHICLE_GRAVITY_MPS2: f32 = 18.0;
/// Maximum duration a dismounted moving vehicle continues ghost-coasting (`s`).
pub const GHOST_COAST_DURATION_SECS: f32 = 3.5;
/// Opposite-input braking multiplier relative to forward acceleration.
pub const BRAKE_ACCEL_MULTIPLIER: f32 = 2.2;
/// Opposite-input braking multiplier for watercraft.
pub const WATER_BRAKE_MULTIPLIER: f32 = 2.0;
/// Minimum horizontal impact speed against a static wall to emit a crash event (`m/s`).
pub const WALL_CRASH_MIN_SPEED_MPS: f32 = 6.5;
/// Minimum vehicle speed required to launch airborne off a sharp terrain crest (`m/s`).
pub const CREST_MIN_SPEED_MPS: f32 = 8.0;
/// Minimum vertical velocity difference between ballistic path and dropping slope to enter airtime (`m/s`).
pub const CREST_LAUNCH_THRESH_MPS: f32 = 2.4;
/// Vertical clearance required before entering airborne state to prevent jitter on minor bumps (`m`).
pub const AIRBORNE_ENTER_CLEARANCE_M: f32 = 0.06;
/// Maximum upward launch velocity imparted by a steep crest (`m/s`).
pub const MAX_LAUNCH_VY_MPS: f32 = 9.5;
/// Maximum vertical suspension travel from neutral ride height (`m`).
pub const MAX_SUSP_TRAVEL_M: f32 = 0.28;
/// Maximum downward suspension impulse velocity on landing (`m/s`).
pub const MAX_SUSP_IMPULSE_MPS: f32 = 3.2;
/// Suspension compression velocity gain per `m/s` of downward landing impact.
pub const LANDING_COMPRESSION_GAIN: f32 = 0.28;
/// Water depth above terrain at which a land vehicle enters heavy water drag and bobbing (`m`).
pub const DEEP_WATER_DEPTH_M: f32 = 0.45;
/// Exponential drag rate applied to land vehicles submerged in deep water (`1/s`).
pub const DEEP_WATER_DRAG_RATE_HZ: f32 = 6.2;
/// Maximum throttle effectiveness for a land vehicle wading in deep water.
pub const DEEP_WATER_THROTTLE_SCALE: f32 = 0.30;
/// Maximum speed fraction retained by a land vehicle in deep water.
pub const DEEP_WATER_MAX_SPEED_FRAC: f32 = 0.28;
/// Exponential drag rate applied when holding handbrake on land (`1/s`).
pub const HANDBRAKE_DRAG_RATE_HZ: f32 = 1.85;
/// Turn rate boost multiplier during a moving handbrake drift.
pub const HANDBRAKE_TURN_MULT: f32 = 1.48;
/// Maximum arcade drift slip angle during a handbrake corner whip (`rad`).
pub const MAX_DRIFT_SLIP_RAD: f32 = 0.38;
/// Maximum speed at which a Golf Cart or Moped triggers a playful stunt hop on handbrake (`m/s`).
pub const STUNT_HOP_MAX_SPEED_MPS: f32 = 7.5;
/// Maximum terrain pitch magnitude allowing a playful stunt hop (`rad`).
pub const STUNT_HOP_MAX_SLOPE_RAD: f32 = 0.16;
/// Exponential drag rate when a watercraft beaches onto dry land (`1/s`).
pub const BEACH_DRAG_RATE_HZ: f32 = 7.0;
/// Downstream river current speed applied to drifting kayaks (`m/s`).
pub const KAYAK_RIVER_CURRENT_MPS: f32 = 3.4;
/// Maximum bow-up planing pitch for watercraft at full speed (`rad`).
pub const WATER_PLANING_PITCH_RAD: f32 = 0.11;
/// Maximum inward banking roll angle for watercraft carving turns (`rad`).
pub const WATER_BANK_ROLL_RAD: f32 = 0.22;
/// Maximum smoothed chassis pitch magnitude (`rad`).
pub const MAX_VISUAL_PITCH_RAD: f32 = 0.42;
/// Maximum smoothed chassis roll magnitude (`rad`).
pub const MAX_VISUAL_ROLL_RAD: f32 = 0.42;
/// Damped bounce fraction when hitting a static wall head-on.
pub const WALL_BOUNCE_FACTOR: f32 = 0.30;
/// Speed fraction retained when glancing/sliding along a static wall.
pub const WALL_GLANCE_SPEED_KEEP: f32 = 0.62;
/// Minimum normal alignment (`|dot(dir, normal)|`) treated as head-on vs glancing slide.
pub const WALL_HEAD_ON_DOT_MIN: f32 = 0.65;
/// Upper bound on physics step `dt` passed into vehicle integrators (`s`).
const MAX_STEP_DT_SECS: f32 = 0.05;
const MIN_STEP_DT_SECS: f32 = 0.0001;
const THROTTLE_DEADZONE: f32 = 0.05;
const STOP_SPEED_EPS_MPS: f32 = 0.03;
const REVERSE_STEER_SPEED_MPS: f32 = -0.25;
const TILT_SMOOTH_RATE_HZ: f32 = 10.5;
const AIR_PITCH_SMOOTH_RATE_HZ: f32 = 5.0;
const DRIFT_SLIP_ENTER_HZ: f32 = 8.5;
const DRIFT_SLIP_RECOVER_HZ: f32 = 6.0;
const GROUND_VY_SMOOTH_HZ: f32 = 18.0;
const MAX_GROUND_VY_MPS: f32 = 18.0;
const WATER_BUOYANCY_RATE_HZ: f32 = 6.5;
const SURFACE_CACHE_TOLERANCE_M: f32 = 0.05;

#[inline]
fn sanitize_finite(v: f32, fallback: f32) -> f32 {
    if v.is_finite() { v } else { fallback }
}

#[inline]
fn sanitize_land_surface(sample: LandSurfaceSample, fallback_y: f32) -> LandSurfaceSample {
    LandSurfaceSample {
        surface_y_m: sanitize_finite(sample.surface_y_m, fallback_y),
        pitch_rad: sanitize_finite(sample.pitch_rad, 0.0).clamp(-1.2, 1.2),
        roll_rad: sanitize_finite(sample.roll_rad, 0.0).clamp(-1.2, 1.2),
        water_y_m: sample.water_y_m.filter(|w| w.is_finite()),
    }
}

#[inline]
fn sanitize_water_surface(sample: WaterSurfaceSample, fallback_y: f32) -> WaterSurfaceSample {
    let river_current_dir_xz = sample
        .river_current_dir_xz
        .filter(|d| d[0].is_finite() && d[1].is_finite());
    WaterSurfaceSample {
        ground_y_m: sanitize_finite(sample.ground_y_m, fallback_y),
        water_y_m: sanitize_finite(sample.water_y_m, fallback_y),
        river_current_dir_xz,
        ground_pitch_rad: sanitize_finite(sample.ground_pitch_rad, 0.0).clamp(-1.2, 1.2),
        ground_roll_rad: sanitize_finite(sample.ground_roll_rad, 0.0).clamp(-1.2, 1.2),
    }
}

/// Dynamic per-vehicle motion, suspension, drift, and ghost-coast state.
#[derive(Debug, Clone, Copy, Default)]
pub struct VehicleMotionState {
    pub vel_y_mps: f32,
    pub visual_pitch_rad: f32,
    pub visual_roll_rad: f32,
    pub drift_slip_rad: f32,
    pub suspension_offset_m: f32,
    pub suspension_vel_mps: f32,
    pub ghost_coast_secs: f32,
    pub airborne: bool,
    pub last_land_surface: Option<LandSurfaceSample>,
    pub last_water_surface: Option<WaterSurfaceSample>,
    pub last_surface_xz: [f32; 2],
}

impl VehicleMotionState {
    /// Arm ghost-coasting after the player dismounts a moving vehicle.
    pub fn arm_ghost_coast(&mut self, current_speed_mps: f32) {
        let speed = sanitize_finite(current_speed_mps, 0.0);
        if speed.abs() > 0.6 {
            self.ghost_coast_secs = GHOST_COAST_DURATION_SECS;
        } else {
            self.ghost_coast_secs = 0.0;
        }
    }

    /// Returns `true` when this vehicle should keep stepping while unmounted.
    #[inline]
    pub fn is_ghost_coasting(&self) -> bool {
        self.ghost_coast_secs > 0.0 || self.airborne
    }

    /// Return the cached post-step [`LandSurfaceSample`] when `pos_xz` matches the last sampled
    /// coordinate within [`SURFACE_CACHE_TOLERANCE_M`], halving per-tick Jolt surface raycasts.
    #[inline]
    pub fn cached_land_surface(&self, pos_xz: [f32; 2]) -> Option<LandSurfaceSample> {
        let sample = self.last_land_surface?;
        if (pos_xz[0] - self.last_surface_xz[0]).abs() <= SURFACE_CACHE_TOLERANCE_M
            && (pos_xz[1] - self.last_surface_xz[1]).abs() <= SURFACE_CACHE_TOLERANCE_M
        {
            Some(sample)
        } else {
            None
        }
    }

    /// Cache the post-step [`LandSurfaceSample`] for reuse as next tick's pre-step surface check.
    #[inline]
    pub fn store_land_surface(&mut self, pos_xz: [f32; 2], sample: LandSurfaceSample) {
        self.last_land_surface = Some(sample);
        self.last_water_surface = None;
        self.last_surface_xz = pos_xz;
    }

    /// Return the cached post-step [`WaterSurfaceSample`] when `pos_xz` matches the last sampled
    /// coordinate within [`SURFACE_CACHE_TOLERANCE_M`].
    #[inline]
    pub fn cached_water_surface(&self, pos_xz: [f32; 2]) -> Option<WaterSurfaceSample> {
        let sample = self.last_water_surface?;
        if (pos_xz[0] - self.last_surface_xz[0]).abs() <= SURFACE_CACHE_TOLERANCE_M
            && (pos_xz[1] - self.last_surface_xz[1]).abs() <= SURFACE_CACHE_TOLERANCE_M
        {
            Some(sample)
        } else {
            None
        }
    }

    /// Cache the post-step [`WaterSurfaceSample`] for reuse on the next tick.
    #[inline]
    pub fn store_water_surface(&mut self, pos_xz: [f32; 2], sample: WaterSurfaceSample) {
        self.last_water_surface = Some(sample);
        self.last_land_surface = None;
        self.last_surface_xz = pos_xz;
    }
}

/// Pure-Rust tuning parameters for any land vehicle (road vehicles, golf cart, tractor, moped).
#[derive(Debug, Clone, Copy)]
pub struct LandDriveTuning {
    pub accel_mps2: f32,
    pub min_speed_mps: f32,
    pub max_speed_mps: f32,
    pub coast_drag_rate_hz: f32,
    pub steer_rate_rad: f32,
    pub rider_height_m: f32,
    pub half_len_m: f32,
    pub half_wid_m: f32,
    pub ground_offset_m: f32,
    /// Upward hop speed (`m/s`) when tapping handbrake on slow, flat ground (`0.0` disables hop).
    pub stunt_hop_mps: f32,
    pub spring_stiffness: f32,
    pub spring_damping: f32,
    pub squat_gain: f32,
    pub roll_gain: f32,
}

/// Pure-Rust tuning parameters for watercraft (`RiverKayak`, `Speedboat`).
#[derive(Debug, Clone, Copy)]
pub struct WaterDriveTuning {
    pub accel_mps2: f32,
    pub min_speed_mps: f32,
    pub max_speed_mps: f32,
    pub coast_drag_rate_hz: f32,
    pub steer_rate_rad: f32,
    pub rider_height_m: f32,
    pub waterline_offset_m: f32,
    pub land_clearance_m: f32,
    pub river_current_mps: f32,
    pub planing_pitch_rad: f32,
    pub bank_roll_rad: f32,
    pub idle_turn_frac: f32,
}

/// Surface sample returned at a post-step world XZ coordinate for land driving.
#[derive(Debug, Clone, Copy)]
pub struct LandSurfaceSample {
    pub surface_y_m: f32,
    pub pitch_rad: f32,
    pub roll_rad: f32,
    /// Water surface elevation if the vehicle overlaps a river or ocean basin.
    pub water_y_m: Option<f32>,
}

/// Surface sample returned at a post-step world XZ coordinate for watercraft driving.
#[derive(Debug, Clone, Copy)]
pub struct WaterSurfaceSample {
    pub ground_y_m: f32,
    pub water_y_m: f32,
    /// Optional unit downstream flow direction `[dx, dz]` when inside a river channel.
    pub river_current_dir_xz: Option<[f32; 2]>,
    pub ground_pitch_rad: f32,
    pub ground_roll_rad: f32,
}

/// Visual pose and discrete events emitted by a single vehicle drive step.
#[derive(Debug, Clone, Copy, Default)]
pub struct DriveStepPose {
    pub visual_y_m: f32,
    pub visual_pitch_rad: f32,
    pub visual_yaw_rad: f32,
    pub visual_roll_rad: f32,
    pub landed_impact_mps: f32,
    pub in_deep_water: bool,
}

/// Outcome of resolving a bumper ray hit against a static vertical wall.
#[derive(Debug, Clone, Copy)]
pub struct WallBounceResult {
    pub new_pos: [f32; 3],
    pub new_yaw_rad: f32,
    pub new_speed_mps: f32,
    pub impact_speed_mps: f32,
    /// `Some(impact_speed_mps)` when `impact_speed_mps > WALL_CRASH_MIN_SPEED_MPS`.
    pub crash_speed_mps: Option<f32>,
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
fn step_suspension_spring(
    motion: &mut VehicleMotionState,
    stiffness: f32,
    damping: f32,
    dt: f32,
) {
    let accel = -stiffness * motion.suspension_offset_m - damping * motion.suspension_vel_mps;
    motion.suspension_vel_mps += accel * dt;
    motion.suspension_offset_m = (motion.suspension_offset_m + motion.suspension_vel_mps * dt)
        .clamp(-MAX_SUSP_TRAVEL_M, MAX_SUSP_TRAVEL_M);
    if motion.suspension_offset_m.abs() >= MAX_SUSP_TRAVEL_M
        && motion.suspension_offset_m * motion.suspension_vel_mps > 0.0
    {
        motion.suspension_vel_mps *= -0.25;
    }
}

/// Step a land vehicle with `dt`-invariant coast drag, crisp opposite-input braking,
/// handbrake drift slip (plus optional stunt hop), smooth spring-damped suspension,
/// crest airtime with landing bounce, and deep-water drag/bobbing.
#[allow(clippy::too_many_arguments)]
pub fn step_land_drive(
    pos: &mut [f32; 3],
    yaw_rad: &mut f32,
    speed_mps: &mut f32,
    motion: &mut VehicleMotionState,
    dt: f32,
    elapsed_secs: f32,
    throttle: f32,
    steer: f32,
    handbrake: bool,
    tuning: &LandDriveTuning,
    mut sample_surface: impl FnMut(f32, f32, f32) -> LandSurfaceSample,
) -> DriveStepPose {
    let dt = sanitize_finite(dt, MIN_STEP_DT_SECS).clamp(MIN_STEP_DT_SECS, MAX_STEP_DT_SECS);
    let elapsed_secs = sanitize_finite(elapsed_secs, 0.0);
    let throttle = sanitize_finite(throttle, 0.0).clamp(-1.0, 1.0);
    let steer = sanitize_finite(steer, 0.0).clamp(-1.0, 1.0);
    pos[0] = sanitize_finite(pos[0], 0.0);
    pos[1] = sanitize_finite(pos[1], 0.0);
    pos[2] = sanitize_finite(pos[2], 0.0);
    *yaw_rad = wrap_angle_rad(sanitize_finite(*yaw_rad, 0.0));
    *speed_mps = sanitize_finite(*speed_mps, 0.0);
    motion.vel_y_mps = sanitize_finite(motion.vel_y_mps, 0.0);
    motion.visual_pitch_rad = sanitize_finite(motion.visual_pitch_rad, 0.0);
    motion.visual_roll_rad = sanitize_finite(motion.visual_roll_rad, 0.0);
    motion.drift_slip_rad = sanitize_finite(motion.drift_slip_rad, 0.0);
    motion.suspension_offset_m = sanitize_finite(motion.suspension_offset_m, 0.0);
    motion.suspension_vel_mps = sanitize_finite(motion.suspension_vel_mps, 0.0);
    motion.ghost_coast_secs = sanitize_finite(motion.ghost_coast_secs, 0.0).max(0.0);

    let prev_speed = *speed_mps;
    let prev_y = pos[1];

    // Reuse previous tick's post-step surface when position matches, halving Jolt raycasts.
    let pre_surface = motion
        .cached_land_surface([pos[0], pos[2]])
        .unwrap_or_else(|| sanitize_land_surface(sample_surface(pos[0], pos[2], *yaw_rad), prev_y));
    let pre_deep_water = pre_surface.water_y_m.is_some_and(|wy| {
        wy - pre_surface.surface_y_m > DEEP_WATER_DEPTH_M
            && (!motion.airborne || pos[1] <= wy + DEEP_WATER_DEPTH_M)
    });

    // 1. Longitudinal speed: throttle, crisp opposite-input braking, dt-invariant coast drag, handbrake.
    let throttle_scale = if pre_deep_water {
        DEEP_WATER_THROTTLE_SCALE
    } else {
        1.0
    };
    let effective_max = if pre_deep_water {
        tuning.max_speed_mps * DEEP_WATER_MAX_SPEED_FRAC
    } else {
        tuning.max_speed_mps
    };
    let effective_min = if pre_deep_water {
        tuning.min_speed_mps * DEEP_WATER_MAX_SPEED_FRAC
    } else {
        tuning.min_speed_mps
    };

    if throttle.abs() < THROTTLE_DEADZONE {
        *speed_mps *= exp_decay(tuning.coast_drag_rate_hz, dt);
        if speed_mps.abs() < STOP_SPEED_EPS_MPS {
            *speed_mps = 0.0;
        }
    } else {
        let is_braking = (*speed_mps > 0.5 && throttle < 0.0)
            || (*speed_mps < -0.5 && throttle > 0.0);
        let accel = if is_braking {
            tuning.accel_mps2 * BRAKE_ACCEL_MULTIPLIER
        } else {
            tuning.accel_mps2 * throttle_scale
        };
        *speed_mps = (*speed_mps + throttle * accel * dt).clamp(effective_min, effective_max);
    }

    if handbrake {
        *speed_mps *= exp_decay(HANDBRAKE_DRAG_RATE_HZ, dt);
        if speed_mps.abs() < STOP_SPEED_EPS_MPS {
            *speed_mps = 0.0;
        }
        // Playful stunt hop for light open vehicles (Golf Cart, Moped) at low speed on flat ground.
        if !motion.airborne
            && !pre_deep_water
            && motion.ghost_coast_secs <= 0.0
            && tuning.stunt_hop_mps > 0.0
            && speed_mps.abs() <= STUNT_HOP_MAX_SPEED_MPS
            && pre_surface.pitch_rad.abs() <= STUNT_HOP_MAX_SLOPE_RAD
            && motion.suspension_offset_m.abs() < 0.10
        {
            motion.vel_y_mps = tuning.stunt_hop_mps;
            motion.airborne = true;
            motion.suspension_offset_m = 0.05;
            motion.suspension_vel_mps = 0.9;
        }
    }

    if pre_deep_water {
        *speed_mps *= exp_decay(DEEP_WATER_DRAG_RATE_HZ, dt);
        *speed_mps = speed_mps.clamp(effective_min, effective_max);
    }

    // 2. Steering & arcade handbrake drift slip.
    let reverse_sign = if *speed_mps < REVERSE_STEER_SPEED_MPS {
        -1.0
    } else {
        1.0
    };
    let steer_speed_factor = if speed_mps.abs() < 0.08 {
        0.0
    } else {
        (speed_mps.abs() / 6.0).clamp(0.35, 1.25)
    };
    let drift_active = handbrake && !motion.airborne && !pre_deep_water && speed_mps.abs() > 2.0;
    let turn_mult = if drift_active {
        HANDBRAKE_TURN_MULT
    } else {
        1.0
    };
    *yaw_rad = wrap_angle_rad(
        *yaw_rad - steer * reverse_sign * tuning.steer_rate_rad * turn_mult * steer_speed_factor * dt,
    );

    let target_slip = if drift_active && steer.abs() > 0.05 {
        -steer
            * reverse_sign
            * MAX_DRIFT_SLIP_RAD
            * (speed_mps.abs() / 18.0).clamp(0.25, 1.0)
    } else {
        0.0
    };
    let slip_rate = if target_slip.abs() > motion.drift_slip_rad.abs() {
        DRIFT_SLIP_ENTER_HZ
    } else {
        DRIFT_SLIP_RECOVER_HZ
    };
    motion.drift_slip_rad += (target_slip - motion.drift_slip_rad) * exp_blend(slip_rate, dt);

    // Subtle lateral slide during drifts keeps corners whippy and controllable.
    let travel_yaw = *yaw_rad - motion.drift_slip_rad * 0.45;
    pos[0] += travel_yaw.sin() * (*speed_mps) * dt;
    pos[2] += travel_yaw.cos() * (*speed_mps) * dt;

    // 3. Post-step surface sampling, deep water buoyancy, crest airtime & landing bounce.
    let surface = sanitize_land_surface(sample_surface(pos[0], pos[2], *yaw_rad), prev_y);
    motion.store_land_surface([pos[0], pos[2]], surface);
    let in_deep_water = surface
        .water_y_m
        .is_some_and(|wy| wy - surface.surface_y_m > DEEP_WATER_DEPTH_M);
    let ground_target_y = surface.surface_y_m + tuning.ground_offset_m;
    let water_y = surface.water_y_m.unwrap_or(ground_target_y);
    let submerged_in_water =
        in_deep_water && (!motion.airborne || pos[1] <= water_y + DEEP_WATER_DEPTH_M);
    let mut landed_impact_mps = 0.0;

    if submerged_in_water {
        if motion.airborne {
            landed_impact_mps = (-motion.vel_y_mps).max(0.0);
        }
        let bob = (elapsed_secs * 2.4 + pos[0] * 0.07).sin() * 0.08
            + (elapsed_secs * 3.9 + pos[2] * 0.05).cos() * 0.03;
        let float_target_y = (water_y - 0.14 + bob).max(ground_target_y);
        pos[1] += (float_target_y - pos[1]) * exp_blend(WATER_BUOYANCY_RATE_HZ, dt);
        motion.vel_y_mps = 0.0;
        motion.airborne = false;
    } else if motion.airborne {
        motion.vel_y_mps -= VEHICLE_GRAVITY_MPS2 * dt;
        pos[1] += motion.vel_y_mps * dt;
        if pos[1] <= ground_target_y {
            landed_impact_mps = (-motion.vel_y_mps).max(0.0);
            motion.suspension_vel_mps -=
                (landed_impact_mps * LANDING_COMPRESSION_GAIN).min(MAX_SUSP_IMPULSE_MPS);
            pos[1] = ground_target_y;
            motion.vel_y_mps = 0.0;
            motion.airborne = false;
        }
    } else {
        let ground_vy = ((ground_target_y - prev_y) / dt).clamp(-MAX_GROUND_VY_MPS, MAX_GROUND_VY_MPS);
        let ballistic_y = prev_y + motion.vel_y_mps * dt - 0.5 * VEHICLE_GRAVITY_MPS2 * dt * dt;
        let launching = speed_mps.abs() > CREST_MIN_SPEED_MPS
            && (motion.vel_y_mps - ground_vy) > CREST_LAUNCH_THRESH_MPS
            && ballistic_y > ground_target_y + AIRBORNE_ENTER_CLEARANCE_M;
        if launching {
            motion.airborne = true;
            motion.vel_y_mps = motion.vel_y_mps.clamp(0.0, MAX_LAUNCH_VY_MPS);
            pos[1] = (prev_y + motion.vel_y_mps * dt).max(ground_target_y);
        } else {
            motion.vel_y_mps += (ground_vy - motion.vel_y_mps) * exp_blend(GROUND_VY_SMOOTH_HZ, dt);
            pos[1] = ground_target_y;
        }
    }

    // 4. Spring-damped suspension travel.
    step_suspension_spring(motion, tuning.spring_stiffness, tuning.spring_damping, dt);

    // 5. Smooth terrain pitch/roll + squat/dive + cornering body roll + airborne pitch.
    let accel_mps2 = ((*speed_mps - prev_speed) / dt).clamp(-45.0, 45.0);
    let squat_pitch = if motion.airborne {
        0.0
    } else {
        -accel_mps2 * tuning.squat_gain
    };
    let target_pitch = if motion.airborne {
        (-motion.vel_y_mps * 0.028).clamp(-0.26, 0.28)
    } else if in_deep_water {
        (elapsed_secs * 2.1 + pos[0] * 0.05).sin() * 0.05 + squat_pitch * 0.4
    } else {
        surface.pitch_rad + squat_pitch
    };

    // Turning right (steer > 0) shifts body outward to left (+X down -> negative roll).
    let drift_lean = motion.drift_slip_rad * 0.26;
    let corner_roll = -steer * steer_speed_factor * tuning.roll_gain + drift_lean;
    let target_roll = if motion.airborne {
        corner_roll * 0.35
    } else if in_deep_water {
        (elapsed_secs * 1.7 + pos[2] * 0.06).cos() * 0.06
    } else {
        surface.roll_rad + corner_roll
    };

    let pitch_rate = if motion.airborne {
        AIR_PITCH_SMOOTH_RATE_HZ
    } else {
        TILT_SMOOTH_RATE_HZ
    };
    motion.visual_pitch_rad = (motion.visual_pitch_rad
        + (target_pitch - motion.visual_pitch_rad) * exp_blend(pitch_rate, dt))
    .clamp(-MAX_VISUAL_PITCH_RAD, MAX_VISUAL_PITCH_RAD);
    motion.visual_roll_rad = (motion.visual_roll_rad
        + (target_roll - motion.visual_roll_rad) * exp_blend(TILT_SMOOTH_RATE_HZ, dt))
    .clamp(-MAX_VISUAL_ROLL_RAD, MAX_VISUAL_ROLL_RAD);

    let visual_yaw_rad = *yaw_rad + motion.drift_slip_rad * 0.85;
    let visual_y_m = pos[1] + motion.suspension_offset_m;

    DriveStepPose {
        visual_y_m,
        visual_pitch_rad: motion.visual_pitch_rad,
        visual_yaw_rad,
        visual_roll_rad: motion.visual_roll_rad,
        landed_impact_mps,
        in_deep_water: submerged_in_water,
    }
}

/// Step a watercraft (`RiverKayak`, `Speedboat`) with `dt`-invariant drag, wave bobbing,
/// speed planing pitch, inward banking roll into turns, downstream river current drift,
/// and strong beaching drag on dry land.
#[allow(clippy::too_many_arguments)]
pub fn step_water_drive(
    pos: &mut [f32; 3],
    yaw_rad: &mut f32,
    speed_mps: &mut f32,
    motion: &mut VehicleMotionState,
    dt: f32,
    elapsed_secs: f32,
    throttle: f32,
    steer: f32,
    tuning: &WaterDriveTuning,
    mut sample_surface: impl FnMut(f32, f32, f32) -> WaterSurfaceSample,
) -> DriveStepPose {
    let dt = sanitize_finite(dt, MIN_STEP_DT_SECS).clamp(MIN_STEP_DT_SECS, MAX_STEP_DT_SECS);
    let elapsed_secs = sanitize_finite(elapsed_secs, 0.0);
    let throttle = sanitize_finite(throttle, 0.0).clamp(-1.0, 1.0);
    let steer = sanitize_finite(steer, 0.0).clamp(-1.0, 1.0);
    pos[0] = sanitize_finite(pos[0], 0.0);
    pos[1] = sanitize_finite(pos[1], 0.0);
    pos[2] = sanitize_finite(pos[2], 0.0);
    *yaw_rad = wrap_angle_rad(sanitize_finite(*yaw_rad, 0.0));
    *speed_mps = sanitize_finite(*speed_mps, 0.0);
    motion.visual_pitch_rad = sanitize_finite(motion.visual_pitch_rad, 0.0);
    motion.visual_roll_rad = sanitize_finite(motion.visual_roll_rad, 0.0);
    motion.drift_slip_rad = sanitize_finite(motion.drift_slip_rad, 0.0);
    motion.suspension_offset_m = sanitize_finite(motion.suspension_offset_m, 0.0);

    let prev_y = pos[1];
    let pre = motion
        .cached_water_surface([pos[0], pos[2]])
        .unwrap_or_else(|| sanitize_water_surface(sample_surface(pos[0], pos[2], *yaw_rad), prev_y));
    let pre_beached = pre.ground_y_m > pre.water_y_m + 0.15;

    if throttle.abs() < THROTTLE_DEADZONE {
        *speed_mps *= exp_decay(tuning.coast_drag_rate_hz, dt);
        if speed_mps.abs() < STOP_SPEED_EPS_MPS {
            *speed_mps = 0.0;
        }
    } else {
        let is_braking = (*speed_mps > 0.5 && throttle < 0.0)
            || (*speed_mps < -0.5 && throttle > 0.0);
        let scale = if pre_beached { 0.22 } else { 1.0 };
        let accel = if is_braking {
            tuning.accel_mps2 * WATER_BRAKE_MULTIPLIER
        } else {
            tuning.accel_mps2 * scale
        };
        *speed_mps =
            (*speed_mps + throttle * accel * dt).clamp(tuning.min_speed_mps, tuning.max_speed_mps);
    }

    if pre_beached {
        *speed_mps *= exp_decay(BEACH_DRAG_RATE_HZ, dt);
    }

    let speed_norm = (speed_mps.abs() / tuning.max_speed_mps.max(1.0)).clamp(0.0, 1.0);
    let turn_authority = speed_norm.max(if pre_beached {
        0.15
    } else {
        tuning.idle_turn_frac
    });
    let reverse_sign = if *speed_mps < REVERSE_STEER_SPEED_MPS {
        -1.0
    } else {
        1.0
    };
    *yaw_rad = wrap_angle_rad(
        *yaw_rad - steer * reverse_sign * tuning.steer_rate_rad * turn_authority * dt,
    );

    pos[0] += yaw_rad.sin() * (*speed_mps) * dt;
    pos[2] += yaw_rad.cos() * (*speed_mps) * dt;

    let surface = sanitize_water_surface(sample_surface(pos[0], pos[2], *yaw_rad), prev_y);
    motion.store_water_surface([pos[0], pos[2]], surface);
    let beached = surface.ground_y_m > surface.water_y_m + 0.15;

    // Downstream river current gently pushes kayaks even while coasting/idle.
    if !beached
        && tuning.river_current_mps > 0.0
        && let Some([cx, cz]) = surface.river_current_dir_xz
    {
        pos[0] += cx * tuning.river_current_mps * dt;
        pos[2] += cz * tuning.river_current_mps * dt;
    }

    let (target_pitch, target_roll, visual_y) = if beached {
        let base_y = surface.ground_y_m + tuning.land_clearance_m;
        pos[1] = base_y;
        motion.suspension_offset_m *= exp_decay(10.0, dt);
        (surface.ground_pitch_rad, surface.ground_roll_rad, base_y)
    } else {
        let base_y = surface.water_y_m + tuning.waterline_offset_m;
        pos[1] = base_y;
        let bob = (elapsed_secs * 2.1 + pos[0] * 0.04).sin() * 0.075
            + (elapsed_secs * 3.7 + pos[2] * 0.05).cos() * 0.028;
        motion.suspension_offset_m = bob;

        let forward_frac = (*speed_mps / tuning.max_speed_mps.max(1.0)).clamp(-0.35, 1.0);
        // Bow lifts upward when planing forward (negative X pitch raises +Z nose).
        let planing = -forward_frac * tuning.planing_pitch_rad;
        let wave_pitch = (elapsed_secs * 2.3 + pos[2] * 0.06).cos() * 0.028;
        // Boats bank inward into turns (right turn: steer > 0 -> +X left side up -> positive roll).
        let bank_roll = steer * speed_norm * tuning.bank_roll_rad;
        let wave_roll = (elapsed_secs * 1.9 + pos[0] * 0.06).sin() * 0.032;
        (planing + wave_pitch, bank_roll + wave_roll, base_y + bob)
    };

    motion.vel_y_mps = 0.0;
    motion.airborne = false;
    motion.drift_slip_rad *= exp_decay(8.0, dt);
    motion.visual_pitch_rad = (motion.visual_pitch_rad
        + (target_pitch - motion.visual_pitch_rad) * exp_blend(8.0, dt))
    .clamp(-MAX_VISUAL_PITCH_RAD, MAX_VISUAL_PITCH_RAD);
    motion.visual_roll_rad = (motion.visual_roll_rad
        + (target_roll - motion.visual_roll_rad) * exp_blend(8.5, dt))
    .clamp(-MAX_VISUAL_ROLL_RAD, MAX_VISUAL_ROLL_RAD);

    DriveStepPose {
        visual_y_m: visual_y,
        visual_pitch_rad: motion.visual_pitch_rad,
        visual_yaw_rad: *yaw_rad,
        visual_roll_rad: motion.visual_roll_rad,
        landed_impact_mps: 0.0,
        in_deep_water: false,
    }
}

/// Continue coasting a dismounted land vehicle for up to [`GHOST_COAST_DURATION_SECS`]
/// so it rolls smoothly to a halt (and can still ram props/NPCs) instead of freezing dead.
#[allow(clippy::too_many_arguments)]
pub fn step_ghost_coast(
    pos: &mut [f32; 3],
    yaw_rad: &mut f32,
    speed_mps: &mut f32,
    motion: &mut VehicleMotionState,
    dt: f32,
    elapsed_secs: f32,
    tuning: &LandDriveTuning,
    sample_surface: impl FnMut(f32, f32, f32) -> LandSurfaceSample,
) -> DriveStepPose {
    let dt = sanitize_finite(dt, MIN_STEP_DT_SECS).clamp(MIN_STEP_DT_SECS, MAX_STEP_DT_SECS);
    motion.ghost_coast_secs = (sanitize_finite(motion.ghost_coast_secs, 0.0) - dt).max(0.0);
    let pose = step_land_drive(
        pos,
        yaw_rad,
        speed_mps,
        motion,
        dt,
        elapsed_secs,
        0.0,
        0.0,
        false,
        tuning,
        sample_surface,
    );
    if motion.ghost_coast_secs <= 0.0 && !motion.airborne {
        if speed_mps.abs() < 0.25 {
            *speed_mps = 0.0;
        }
        motion.drift_slip_rad = 0.0;
    }
    pose
}

/// Resolve a bumper ray impact against a vertical static wall (`normal.y.abs() < 0.55`).
///
/// Head-on impacts bounce back damped by [`WALL_BOUNCE_FACTOR`]; glancing hits deflect and
/// slide along the wall tangent while retaining [`WALL_GLANCE_SPEED_KEEP`] of speed.
pub fn resolve_wall_bounce(
    pos: [f32; 3],
    yaw_rad: f32,
    speed_mps: f32,
    hit_normal_xz: [f32; 2],
    hit_dist_m: f32,
    probe_dist_m: f32,
) -> WallBounceResult {
    let pos = [
        sanitize_finite(pos[0], 0.0),
        sanitize_finite(pos[1], 0.0),
        sanitize_finite(pos[2], 0.0),
    ];
    let speed_mps = sanitize_finite(speed_mps, 0.0);
    let raw_nx = sanitize_finite(hit_normal_xz[0], 0.0);
    let raw_nz = sanitize_finite(hit_normal_xz[1], 1.0);
    let n_len = raw_nx.hypot(raw_nz);
    let (nx, nz) = if n_len > 1e-4 && n_len.is_finite() {
        (raw_nx / n_len, raw_nz / n_len)
    } else {
        (0.0, 1.0)
    };
    let hit_dist_m = sanitize_finite(hit_dist_m, 0.0).max(0.0);
    let probe_dist_m = sanitize_finite(probe_dist_m, hit_dist_m).max(0.0);

    let safe_yaw = wrap_angle_rad(yaw_rad);
    let sign = if speed_mps < 0.0 { -1.0 } else { 1.0 };
    let fx = safe_yaw.sin() * sign;
    let fz = safe_yaw.cos() * sign;

    // Positive alignment when traveling straight into the wall normal.
    let into_wall = (-(fx * nx + fz * nz)).max(0.0);
    let impact_speed_mps = into_wall * speed_mps.abs();

    let push_out_m = (probe_dist_m - hit_dist_m).max(0.0) + 0.08;
    let new_pos = [pos[0] + nx * push_out_m, pos[1], pos[2] + nz * push_out_m];

    let (new_speed_mps, new_yaw_rad) = if into_wall >= WALL_HEAD_ON_DOT_MIN {
        (-speed_mps * WALL_BOUNCE_FACTOR, safe_yaw)
    } else {
        // Project velocity direction onto wall tangent and nudge heading smoothly along it.
        let dot = fx * nx + fz * nz;
        let tx = fx - nx * dot;
        let tz = fz - nz * dot;
        let t_len = tx.hypot(tz);
        let nudged_yaw = if t_len > 1e-3 {
            let tangent_yaw = (tx / t_len * sign).atan2(tz / t_len * sign);
            let diff = wrap_angle_rad(tangent_yaw - safe_yaw);
            wrap_angle_rad(safe_yaw + diff * 0.35)
        } else {
            safe_yaw
        };
        (speed_mps * WALL_GLANCE_SPEED_KEEP, nudged_yaw)
    };

    let crash_speed_mps = if impact_speed_mps > WALL_CRASH_MIN_SPEED_MPS {
        Some(impact_speed_mps)
    } else {
        None
    };

    WallBounceResult {
        new_pos,
        new_yaw_rad,
        new_speed_mps,
        impact_speed_mps,
        crash_speed_mps,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_land_tuning() -> LandDriveTuning {
        LandDriveTuning {
            accel_mps2: 28.0,
            min_speed_mps: -10.0,
            max_speed_mps: 30.0,
            coast_drag_rate_hz: 3.0,
            steer_rate_rad: 2.2,
            rider_height_m: 1.5,
            half_len_m: 1.8,
            half_wid_m: 0.9,
            ground_offset_m: 0.0,
            stunt_hop_mps: 0.0,
            spring_stiffness: 95.0,
            spring_damping: 11.5,
            squat_gain: 0.0042,
            roll_gain: 0.055,
        }
    }

    fn flat_sample(_x: f32, _z: f32, _yaw: f32) -> LandSurfaceSample {
        LandSurfaceSample {
            surface_y_m: 2.0,
            pitch_rad: 0.0,
            roll_rad: 0.0,
            water_y_m: None,
        }
    }

    #[test]
    fn coast_drag_is_dt_invariant() {
        let tuning = test_land_tuning();

        // Simulate 1.0 second at 60 Hz vs 120 Hz vs 30 Hz.
        let run = |hz: usize| {
            let dt = 1.0 / hz as f32;
            let mut pos = [0.0, 2.0, 0.0];
            let mut yaw = 0.0;
            let mut speed = 20.0;
            let mut motion = VehicleMotionState::default();
            for i in 0..hz {
                step_land_drive(
                    &mut pos,
                    &mut yaw,
                    &mut speed,
                    &mut motion,
                    dt,
                    i as f32 * dt,
                    0.0,
                    0.0,
                    false,
                    &tuning,
                    flat_sample,
                );
            }
            speed
        };

        let s30 = run(30);
        let s60 = run(60);
        let s120 = run(120);
        let expected = 20.0 * (-tuning.coast_drag_rate_hz).exp();
        assert!((s60 - expected).abs() < 0.05, "60Hz={s60} expected={expected}");
        assert!((s30 - s60).abs() < 0.05, "30Hz={s30} vs 60Hz={s60}");
        assert!((s120 - s60).abs() < 0.05, "120Hz={s120} vs 60Hz={s60}");
    }

    #[test]
    fn opposite_input_braking_is_faster_than_acceleration() {
        let tuning = test_land_tuning();
        let dt = 1.0 / 60.0;

        let mut p_acc = [0.0, 2.0, 0.0];
        let mut y_acc = 0.0;
        let mut s_acc = 0.0;
        let mut m_acc = VehicleMotionState::default();

        let mut p_brk = [0.0, 2.0, 0.0];
        let mut y_brk = 0.0;
        let mut s_brk = 20.0;
        let mut m_brk = VehicleMotionState::default();

        for i in 0..10 {
            let t = i as f32 * dt;
            step_land_drive(&mut p_acc, &mut y_acc, &mut s_acc, &mut m_acc, dt, t, 1.0, 0.0, false, &tuning, flat_sample);
            step_land_drive(&mut p_brk, &mut y_brk, &mut s_brk, &mut m_brk, dt, t, -1.0, 0.0, false, &tuning, flat_sample);
        }
        let accel_delta = s_acc;
        let brake_delta = 20.0 - s_brk;
        assert!(
            brake_delta > accel_delta * 2.0,
            "brake_delta={brake_delta:.2} should exceed 2x accel_delta={accel_delta:.2}"
        );
    }

    #[test]
    fn handbrake_drift_adds_turn_rate_slip_and_light_vehicle_stunt_hop() {
        let tuning = test_land_tuning();
        let dt = 1.0 / 60.0;

        let mut p_norm = [0.0, 2.0, 0.0];
        let mut y_norm = 0.0;
        let mut s_norm = 18.0;
        let mut m_norm = VehicleMotionState::default();

        let mut p_drft = [0.0, 2.0, 0.0];
        let mut y_drft = 0.0;
        let mut s_drft = 18.0;
        let mut m_drft = VehicleMotionState::default();

        for i in 0..20 {
            let t = i as f32 * dt;
            step_land_drive(&mut p_norm, &mut y_norm, &mut s_norm, &mut m_norm, dt, t, 1.0, 1.0, false, &tuning, flat_sample);
            step_land_drive(&mut p_drft, &mut y_drft, &mut s_drft, &mut m_drft, dt, t, 1.0, 1.0, true, &tuning, flat_sample);
        }
        assert!(
            y_drft.abs() > y_norm.abs() * 1.15,
            "drift yaw={y_drft:.3} should turn sharper than normal={y_norm:.3}"
        );
        assert!(
            m_drft.drift_slip_rad.abs() > 0.15,
            "expected visible drift slip, got {}",
            m_drft.drift_slip_rad
        );

        // Stunt hop on low-speed Golf Cart / Moped.
        let mut hop_tuning = test_land_tuning();
        hop_tuning.stunt_hop_mps = 4.6;
        let mut p_hop = [0.0, 2.0, 0.0];
        let mut y_hop = 0.0;
        let mut s_hop = 3.0;
        let mut m_hop = VehicleMotionState::default();
        step_land_drive(&mut p_hop, &mut y_hop, &mut s_hop, &mut m_hop, dt, 0.0, 0.0, 0.0, true, &hop_tuning, flat_sample);
        assert!(m_hop.airborne && m_hop.vel_y_mps > 3.0, "expected stunt hop launch");
    }

    #[test]
    fn crest_launch_goes_airborne_and_compresses_suspension_on_landing() {
        let tuning = test_land_tuning();
        let dt = 1.0 / 60.0;
        let mut pos = [0.0, 0.0, 0.0];
        let mut yaw = 0.0;
        let mut speed = 22.0;
        let mut motion = VehicleMotionState::default();

        // Steep ramp rising to z = 10 m, then abrupt drop back to y = 0 m.
        let ramp_sample = |_x: f32, z: f32, _yaw: f32| {
            let y = if z < 10.0 {
                (z * 0.45).max(0.0)
            } else {
                0.0
            };
            LandSurfaceSample {
                surface_y_m: y,
                pitch_rad: if z < 10.0 { -0.40 } else { 0.0 },
                roll_rad: 0.0,
                water_y_m: None,
            }
        };

        let mut saw_airborne = false;
        let mut max_impact = 0.0_f32;
        let mut min_susp_offset = 0.0_f32;
        for i in 0..180 {
            let out = step_land_drive(
                &mut pos,
                &mut yaw,
                &mut speed,
                &mut motion,
                dt,
                i as f32 * dt,
                1.0,
                0.0,
                false,
                &tuning,
                ramp_sample,
            );
            saw_airborne |= motion.airborne;
            max_impact = max_impact.max(out.landed_impact_mps);
            min_susp_offset = min_susp_offset.min(motion.suspension_offset_m);
        }
        assert!(saw_airborne, "vehicle should catch air off steep ramp crest");
        assert!(max_impact > 3.0, "expected real landing impact, got {max_impact}");
        assert!(min_susp_offset < -0.05, "expected bouncy suspension compression, got {min_susp_offset}");
        assert!(!motion.airborne, "vehicle should settle back onto ground");
    }

    #[test]
    fn deep_water_drags_land_vehicle_and_bobs() {
        let tuning = test_land_tuning();
        let dt = 1.0 / 60.0;
        let mut pos = [0.0, 2.0, 0.0];
        let mut yaw = 0.0;
        let mut speed = 25.0;
        let mut motion = VehicleMotionState::default();

        let water_sample = |_x: f32, _z: f32, _yaw: f32| LandSurfaceSample {
            surface_y_m: 0.0,
            pitch_rad: 0.0,
            roll_rad: 0.0,
            water_y_m: Some(2.0),
        };
        let out = step_land_drive(
            &mut pos,
            &mut yaw,
            &mut speed,
            &mut motion,
            dt,
            0.5,
            1.0,
            0.0,
            false,
            &tuning,
            water_sample,
        );
        assert!(out.in_deep_water);
        for i in 1..40 {
            step_land_drive(
                &mut pos,
                &mut yaw,
                &mut speed,
                &mut motion,
                dt,
                0.5 + i as f32 * dt,
                1.0,
                0.0,
                false,
                &tuning,
                water_sample,
            );
        }
        assert!(
            speed < tuning.max_speed_mps * DEEP_WATER_MAX_SPEED_FRAC + 0.05,
            "land vehicle sped through deep water: {speed}"
        );
    }

    #[test]
    fn water_drive_planes_banks_drifts_downstream_and_beaches() {
        let kayak = WaterDriveTuning {
            accel_mps2: 18.0,
            min_speed_mps: -6.0,
            max_speed_mps: 18.0,
            coast_drag_rate_hz: 2.0,
            steer_rate_rad: 2.2,
            rider_height_m: 0.95,
            waterline_offset_m: 0.0,
            land_clearance_m: 0.12,
            river_current_mps: KAYAK_RIVER_CURRENT_MPS,
            planing_pitch_rad: WATER_PLANING_PITCH_RAD,
            bank_roll_rad: WATER_BANK_ROLL_RAD,
            idle_turn_frac: 0.45,
        };
        let dt = 1.0 / 60.0;

        // Idle kayak drifts downstream along +X.
        let mut pos = [0.0, 2.0, 0.0];
        let mut yaw = 0.0;
        let mut speed = 0.0;
        let mut motion = VehicleMotionState::default();
        let river = |_x: f32, _z: f32, _yaw: f32| WaterSurfaceSample {
            ground_y_m: 0.5,
            water_y_m: 2.0,
            river_current_dir_xz: Some([1.0, 0.0]),
            ground_pitch_rad: 0.0,
            ground_roll_rad: 0.0,
        };
        for i in 0..60 {
            step_water_drive(&mut pos, &mut yaw, &mut speed, &mut motion, dt, i as f32 * dt, 0.0, 0.0, &kayak, river);
        }
        assert!(pos[0] > 3.0, "expected downstream drift > 3m, got {}", pos[0]);

        // Full-speed carving turn lifts bow (negative pitch) and banks inward (positive roll on right turn).
        let mut out = DriveStepPose::default();
        for i in 0..90 {
            out = step_water_drive(&mut pos, &mut yaw, &mut speed, &mut motion, dt, 1.0 + i as f32 * dt, 1.0, 1.0, &kayak, river);
        }
        assert!(out.visual_pitch_rad < -0.02, "expected bow-up planing pitch, got {}", out.visual_pitch_rad);
        assert!(out.visual_roll_rad > 0.05, "expected inward banking roll, got {}", out.visual_roll_rad);

        // Beaching applies heavy drag.
        let beach = |_x: f32, _z: f32, _yaw: f32| WaterSurfaceSample {
            ground_y_m: 3.0,
            water_y_m: 2.0,
            river_current_dir_xz: None,
            ground_pitch_rad: 0.0,
            ground_roll_rad: 0.0,
        };
        let speed_before = speed;
        for i in 0..30 {
            step_water_drive(&mut pos, &mut yaw, &mut speed, &mut motion, dt, 3.0 + i as f32 * dt, 0.0, 0.0, &kayak, beach);
        }
        assert!(speed < speed_before * 0.15, "beaching drag too weak: {speed_before} -> {speed}");
    }

    #[test]
    fn ghost_coast_rolls_forward_and_expires() {
        let tuning = test_land_tuning();
        let dt = 1.0 / 60.0;
        let mut pos = [0.0, 2.0, 0.0];
        let mut yaw = 0.0;
        let mut speed = 15.0;
        let mut motion = VehicleMotionState::default();
        motion.arm_ghost_coast(speed);
        assert!(motion.is_ghost_coasting());

        for i in 0..220 {
            step_ghost_coast(
                &mut pos,
                &mut yaw,
                &mut speed,
                &mut motion,
                dt,
                i as f32 * dt,
                &tuning,
                flat_sample,
            );
        }
        assert!(pos[2] > 3.5, "ghost coast should carry vehicle forward, z={}", pos[2]);
        assert_eq!(motion.ghost_coast_secs, 0.0);
        assert_eq!(speed, 0.0);
    }

    #[test]
    fn wall_bounce_handles_head_on_and_glancing_collisions() {
        // Head-on into wall facing -Z (normal [0, -1]).
        let head_on = resolve_wall_bounce([0.0, 0.0, 10.0], 0.0, 12.0, [0.0, -1.0], 1.5, 2.0);
        assert!(head_on.new_speed_mps < -2.0 && head_on.new_speed_mps > -5.0);
        assert!(head_on.crash_speed_mps.is_some());
        assert!(head_on.new_pos[2] < 10.0);

        // Glancing hit along angled wall.
        let glance = resolve_wall_bounce([0.0, 0.0, 10.0], 0.2, 12.0, [-0.96, -0.28], 1.5, 2.0);
        assert!(glance.new_speed_mps > 6.0, "glancing hit should preserve slide speed");
        assert!(glance.crash_speed_mps.is_none(), "gentle glance should not trigger hard crash");

        // Extreme/non-finite yaw values never spin or produce NaN.
        for bad_yaw in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1.0e12, -1.0e12] {
            let res = resolve_wall_bounce([0.0, 0.0, 10.0], bad_yaw, 12.0, [-0.96, -0.28], 1.5, 2.0);
            assert!(res.new_yaw_rad.is_finite() && res.new_speed_mps.is_finite());
        }
    }

    #[test]
    fn acceleration_squat_and_corner_roll_follow_godot_sign_convention() {
        let tuning = test_land_tuning();
        let dt = 1.0 / 60.0;
        let mut pos = [0.0, 2.0, 0.0];
        let mut yaw = 0.0;
        let mut speed = 10.0;
        let mut motion = VehicleMotionState::default();

        let mut out = DriveStepPose::default();
        for i in 0..15 {
            out = step_land_drive(&mut pos, &mut yaw, &mut speed, &mut motion, dt, i as f32 * dt, 1.0, 1.0, false, &tuning, flat_sample);
        }
        assert!(out.visual_pitch_rad < -0.02, "acceleration should squat nose up (negative X pitch), got {}", out.visual_pitch_rad);
        assert!(out.visual_roll_rad < -0.02, "right turn should lean body left (negative Z roll), got {}", out.visual_roll_rad);
    }

    #[test]
    fn airborne_vehicle_over_deep_water_falls_under_gravity_before_buoyancy() {
        let tuning = test_land_tuning();
        let dt = 1.0 / 60.0;
        let mut pos = [0.0, 12.0, 0.0];
        let mut yaw = 0.0;
        let mut speed = 15.0;
        let mut motion = VehicleMotionState {
            airborne: true,
            vel_y_mps: 0.0,
            ..VehicleMotionState::default()
        };
        let ocean = |_x: f32, _z: f32, _yaw: f32| LandSurfaceSample {
            surface_y_m: -5.0,
            pitch_rad: 0.0,
            roll_rad: 0.0,
            water_y_m: Some(0.0),
        };

        // First few ticks high above water (y ~ 12 m >> 0.45 m) stay airborne and accelerate downward under gravity!
        let mut out = DriveStepPose::default();
        for i in 0..15 {
            out = step_land_drive(
                &mut pos,
                &mut yaw,
                &mut speed,
                &mut motion,
                dt,
                i as f32 * dt,
                0.0,
                0.0,
                false,
                &tuning,
                ocean,
            );
            assert!(motion.airborne, "should stay airborne while high above ocean at y={}", pos[1]);
            assert!(!out.in_deep_water);
            assert!(motion.vel_y_mps < 0.0);
        }

        // Continuing to fall splashes cleanly into deep water buoyancy with positive splash impact.
        let mut splash_impact = 0.0_f32;
        for i in 15..140 {
            out = step_land_drive(
                &mut pos,
                &mut yaw,
                &mut speed,
                &mut motion,
                dt,
                i as f32 * dt,
                0.0,
                0.0,
                false,
                &tuning,
                ocean,
            );
            splash_impact = splash_impact.max(out.landed_impact_mps);
        }
        assert!(splash_impact > 10.0, "expected splashdown impact, got {splash_impact}");
        assert!(!motion.airborne && out.in_deep_water);
        assert!(pos[1].abs() < 0.8, "vehicle should settle near water surface, y={}", pos[1]);
    }

    #[test]
    fn land_drive_reuses_cached_pre_surface_and_sanitizes_nan_inputs() {
        let tuning = test_land_tuning();
        let dt = 1.0 / 60.0;
        let mut pos = [0.0, 2.0, 0.0];
        let mut yaw = 0.0;
        let mut speed = 10.0;
        let mut motion = VehicleMotionState::default();
        let mut sample_calls = 0_usize;

        for i in 0..10 {
            step_land_drive(
                &mut pos,
                &mut yaw,
                &mut speed,
                &mut motion,
                dt,
                i as f32 * dt,
                1.0,
                0.0,
                false,
                &tuning,
                |_x, _z, _yaw| {
                    sample_calls += 1;
                    flat_sample(0.0, 0.0, 0.0)
                },
            );
        }
        // Tick 0 samples pre + post (2 calls); ticks 1..10 reuse cached post-step surface (1 call each) -> 11 total!
        assert_eq!(sample_calls, 11, "expected 11 surface samples across 10 ticks, got {sample_calls}");

        // Non-finite inputs never poison state.
        let out = step_land_drive(
            &mut pos,
            &mut yaw,
            &mut speed,
            &mut motion,
            f32::NAN,
            f32::INFINITY,
            f32::NAN,
            f32::NEG_INFINITY,
            false,
            &tuning,
            |_x, _z, _yaw| LandSurfaceSample {
                surface_y_m: f32::NAN,
                pitch_rad: f32::INFINITY,
                roll_rad: f32::NAN,
                water_y_m: Some(f32::NAN),
            },
        );
        assert!(pos[0].is_finite() && pos[1].is_finite() && pos[2].is_finite());
        assert!(yaw.is_finite() && speed.is_finite() && out.visual_y_m.is_finite());

        let bounce = resolve_wall_bounce(
            [f32::NAN, 1.0, 2.0],
            f32::NAN,
            f32::INFINITY,
            [f32::NAN, f32::NAN],
            f32::NAN,
            f32::INFINITY,
        );
        assert!(bounce.new_pos.iter().all(|v| v.is_finite()));
        assert!(bounce.new_yaw_rad.is_finite() && bounce.new_speed_mps.is_finite());
    }
}
