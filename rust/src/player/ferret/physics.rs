//! Pure-Rust (Godot-free) ferret movement, buoyancy, ragdoll safety, and prop-push math.
//!
//! All helpers operate on plain `f32` / `[f32; N]` values with zero heap allocations and unit-suffixed
//! constants so core locomotion and impact invariants are tested directly under `cargo test`.

use crate::physics::tuning::{FERRET_DRAG_CHICKEN_SPEED_MULT, FERRET_DRAG_PERSON_SPEED_MULT};

// --- Jump & air-flip tuning ---
/// Input buffer duration allowing slightly early jump presses before touching down.
pub const JUMP_BUFFER_WINDOW_SECS: f32 = 0.12;
/// Grace window after walking off a ledge during which a normal ground jump is still allowed.
pub const COYOTE_TIME_SECS: f32 = 0.14;
/// Upward velocity for a standard ground or coyote jump.
pub const JUMP_VEL_MPS: f32 = 11.4;
/// Upward velocity for the mid-air double-jump flip.
pub const AIR_FLIP_VEL_MPS: f32 = 10.6;
/// Forward momentum boost applied on air-flip so double jumps feel crisp and playful.
pub const AIR_FLIP_FWD_POP_MPS: f32 = 3.2;
/// Minimum horizontal speed threshold before air-flip replaces velocity with a forward pop.
pub const AIR_FLIP_MAX_SPEED_MPS: f32 = 28.0;
/// Exponential upward velocity damping rate when jump is released early while rising.
pub const JUMP_CUT_DAMP_PER_SEC: f32 = 13.5;

// --- Locomotion & Roller Skates tuning ---
/// Base walking speed on dry ground.
pub const WALK_SPEED_MPS: f32 = 12.8;
/// Base sprinting speed on dry ground.
pub const SPRINT_SPEED_MPS: f32 = 19.0;
/// Base crouching speed on dry ground.
pub const CROUCH_SPEED_MPS: f32 = 8.5;
/// Standard floor acceleration rate toward target velocity.
pub const FLOOR_ACCEL_PER_SEC: f32 = 14.0;
/// Standard floor deceleration rate when no input is held.
pub const FLOOR_DECEL_PER_SEC: f32 = 16.0;
/// Air control acceleration rate.
pub const AIR_ACCEL_PER_SEC: f32 = 5.0;
/// Gentle air drag rate when no input is held.
pub const AIR_DRAG_PER_SEC: f32 = 1.1;
/// Fast initial burst acceleration on Roller Skates.
pub const SKATE_BURST_ACCEL_PER_SEC: f32 = 15.5;
/// Direction-redirect rate while carving turns on Roller Skates.
pub const SKATE_CARVE_ACCEL_PER_SEC: f32 = 5.8;
/// Low coast drag on Roller Skates so momentum carries playfully across turns and releases.
pub const SKATE_COAST_DRAG_PER_SEC: f32 = 1.45;
/// Downhill slope acceleration added while skating down an incline.
pub const SKATE_SLOPE_BOOST_MPS2: f32 = 10.5;
/// Alignment dot-product threshold below which skating switches into carve-drift preservation.
pub const SKATE_CARVE_DOT_THRESHOLD: f32 = 0.65;
/// Speed threshold above which carving turns preserve momentum.
pub const SKATE_CARVE_MIN_SPEED_MPS: f32 = 4.0;
/// Hard horizontal speed cap while skating (including downhill boosts).
pub const SKATE_MAX_SPEED_MPS: f32 = 34.0;

// --- Crouch-slide tuning ---
/// Minimum floor horizontal speed required to trigger a ferret belly-slide burst.
pub const SLIDE_MIN_SPEED_MPS: f32 = 11.0;
/// Instant horizontal speed burst added when initiating a crouch-slide.
pub const SLIDE_BURST_IMPULSE_MPS: f32 = 6.5;
/// Maximum horizontal speed reachable via crouch-slide burst.
pub const SLIDE_MAX_SPEED_MPS: f32 = 32.0;
/// Low friction decay rate during a crouch-slide.
pub const SLIDE_DRAG_PER_SEC: f32 = 1.85;
/// Subtle steering acceleration while belly-sliding.
pub const SLIDE_STEER_ACCEL_PER_SEC: f32 = 3.6;
/// Speed below which an active crouch-slide ends cleanly.
pub const SLIDE_EXIT_SPEED_MPS: f32 = 4.2;
/// Minimum cooldown between consecutive crouch-slide bursts.
pub const SLIDE_COOLDOWN_SECS: f32 = 0.45;

// --- Water & 3D underwater swimming tuning ---
/// Vertical offset above nominal water surface where the ferret begins floating.
pub const WATER_SURFACE_OFFSET_M: f32 = 0.05;
/// Depth below surface where `SurfaceSwim` transitions into full 3D `Underwater` swimming.
pub const WATER_SUBMERGE_THRESHOLD_M: f32 = 0.55;
/// Depth hysteresis threshold above which calm `Underwater` swimming returns to `SurfaceSwim`.
pub const WATER_SURFACE_EXIT_DEPTH_M: f32 = 0.36;
/// Depth window near the surface where ascending with Jump triggers a dolphin breach pop.
pub const WATER_BREACH_DEPTH_WINDOW_M: f32 = 0.75;
/// Minimum clearance kept above the seabed or riverbed floor while swimming underwater.
pub const WATER_SEABED_CLEARANCE_M: f32 = 0.30;
/// Downward air-to-water entry speed that plunges straight into `Underwater` mode.
pub const WATER_PLUNGE_DIVE_SPEED_MPS: f32 = 4.5;
/// Fluid deceleration damping applied during a high-speed plunge from air into water.
pub const WATER_PLUNGE_DRAG_PER_SEC: f32 = 3.2;
/// Linear buoyancy spring stiffness per unit immersion depth at the surface.
pub const WATER_BUOYANCY_SPRING_PER_S2: f32 = 24.0;
/// Vertical fluid damping rate applied while floating at the surface.
pub const WATER_BUOYANCY_DAMP_PER_SEC: f32 = 4.6;
/// Maximum immersion depth clamped for surface buoyancy force stability.
pub const WATER_MAX_BUOYANCY_DEPTH_M: f32 = 2.0;
/// Upward jump impulse when leaping/breaching out of water.
pub const WATER_SWIM_JUMP_VEL_MPS: f32 = 9.0;
/// Minimum downward speed on water entry required to emit a splash event.
pub const WATER_SPLASH_MIN_FALL_SPEED_MPS: f32 = 1.8;
/// Initial downward dive velocity when holding Crouch at the surface.
pub const WATER_DIVE_INIT_SPEED_MPS: f32 = 5.4;
/// Base horizontal swimming speed on the water surface.
pub const WATER_SURFACE_SWIM_MPS: f32 = 8.4;
/// Sprinting horizontal swimming speed on the water surface.
pub const WATER_SURFACE_SPRINT_MPS: f32 = 12.6;
/// Base 3D swimming speed while underwater.
pub const WATER_UNDERWATER_SWIM_MPS: f32 = 9.2;
/// Otter-torpedo underwater sprint speed multiplier.
pub const WATER_TORPEDO_BOOST_MULT: f32 = 1.55;
/// Vertical dive speed when holding Crouch underwater.
pub const WATER_DIVE_SPEED_MPS: f32 = 7.4;
/// Vertical ascend speed when holding Jump underwater.
pub const WATER_ASCEND_SPEED_MPS: f32 = 7.6;
/// Absolute camera forward Y deadzone before pitch blends into underwater vertical steering.
pub const WATER_CAM_PITCH_DEADZONE: f32 = 0.18;
/// Hard 3D speed cap for normal and boosted swimming.
pub const WATER_MAX_SWIM_SPEED_MPS: f32 = 24.0;
/// Horizontal fluid acceleration rate toward target swim velocity.
pub const WATER_HORIZ_ACCEL_PER_SEC: f32 = 7.5;
/// Horizontal fluid drag rate when no swim input is held.
pub const WATER_HORIZ_DRAG_PER_SEC: f32 = 3.4;
/// Vertical fluid acceleration rate toward explicit underwater swim target velocity.
pub const WATER_VERT_ACCEL_PER_SEC: f32 = 8.5;
/// Vertical fluid drag rate while underwater with no vertical input.
pub const WATER_VERT_DRAG_PER_SEC: f32 = 3.8;
/// Gentle upward idle buoyancy acceleration underwater (bare ferret).
pub const WATER_UNDERWATER_IDLE_BUOY_ACCEL_MPS2: f32 = 0.75;
/// Stronger upward idle buoyancy acceleration underwater while wearing the Rubber Duck Floatie.
pub const WATER_UNDERWATER_DUCK_BUOY_ACCEL_MPS2: f32 = 3.6;
/// Surface buoyancy spring multiplier while wearing the Rubber Duck Floatie.
pub const WATER_DUCK_FLOATIE_BUOYANCY_MULT: f32 = 1.45;
/// Breach jump velocity multiplier while wearing Moon Flippers.
pub const WATER_FLIPPERS_BREACH_MULT: f32 = 1.14;
/// Horizontal drag rate blending submerged ragdoll parts toward river current velocity.
pub const WATER_RAGDOLL_FLOW_DRAG_PER_SEC: f32 = 2.6;
/// Vertical damping rate applied to submerged ragdoll parts.
pub const WATER_RAGDOLL_BUOYANCY_DAMP_PER_SEC: f32 = 5.2;
/// Maximum upward buoyancy pitch angle (rad) for otter-torpedo swimming pose.
pub const WATER_MAX_SWIM_PITCH_RAD: f32 = 0.85;

// --- Gravity & jetpack tuning ---
/// Default downward gravitational acceleration for the ferret.
pub const BASE_GRAVITY_MPS2: f32 = 22.0;
/// Upward acceleration provided by the Soda Jetpack.
pub const JETPACK_THRUST_MPS2: f32 = 38.0;
/// Upward velocity cap while thrusting with the Soda Jetpack.
pub const JETPACK_MAX_UP_VEL_MPS: f32 = 18.0;
/// Jetpack fuel consumed per second while thrusting.
pub const JETPACK_BURN_PER_SEC: f32 = 0.5;
/// Jetpack fuel refilled per second while grounded.
pub const JETPACK_REFILL_PER_SEC: f32 = 0.9;
/// Jetpack fuel fraction restored whenever a gag launches the ferret.
pub const GAG_JETPACK_REFILL: f32 = 0.40;

// --- Ragdoll safety & recovery tuning ---
/// Maximum linear speed permitted on any ferret ragdoll body (prevents tunneling).
pub const RAGDOLL_MAX_LINEAR_SPEED_MPS: f32 = 40.0;
/// Maximum angular speed permitted on any ferret ragdoll body (prevents solver blow-ups).
pub const RAGDOLL_MAX_ANGULAR_SPEED_RAD_S: f32 = 18.0;
/// Upward hop velocity when popping back upright out of ragdoll.
pub const RAGDOLL_RECOVERY_UP_VEL_MPS: f32 = 4.8;
/// Fraction of ragdoll pelvis horizontal velocity preserved on recovery.
pub const RAGDOLL_RECOVERY_HORIZ_KEEP_FRAC: f32 = 0.35;
/// Safe horizontal cap for preserved recovery momentum.
pub const RAGDOLL_RECOVERY_MAX_HORIZ_MPS: f32 = 12.0;

// --- Tactile prop-pushing tuning ---
/// Base impulse multiplier scaling ferret contact velocity into prop impulse.
pub const PROP_PUSH_BASE_IMPULSE_NS: f32 = 5.2;
/// Maximum single-contact linear impulse delivered when plowing into a prop.
pub const PROP_PUSH_MAX_IMPULSE_NS: f32 = 36.0;
/// Vertical lift fraction added to pushed props so they hop and tumble playfully.
pub const PROP_PUSH_UP_LIFT_FRAC: f32 = 0.24;
/// Spin torque scale relative to linear push impulse magnitude.
pub const PROP_PUSH_SPIN_FACTOR: f32 = 0.65;
/// Push impulse multiplier while sprinting.
pub const PROP_PUSH_SPRINT_MULT: f32 = 1.28;
/// Push impulse multiplier while wearing Yellow Roller Skates.
pub const PROP_PUSH_SKATE_MULT: f32 = 1.32;
/// Push impulse multiplier while wearing the Hard Hat.
pub const PROP_PUSH_HARD_HAT_MULT: f32 = 1.45;
/// Effective ferret body mass used to dampen ferret slowdown on prop collisions.
pub const FERRET_EFFECTIVE_PUSH_MASS_KG: f32 = 6.5;

// --- Bite-and-drag anchor tuning ---
/// Forward lead (meters) ahead of the live `MouthSocket` where a bitten limb is clamped.
pub const FERRET_BITE_ANCHOR_LEAD_M: f32 = 0.16;
/// Fallback forward distance (meters) from `FerretPlayer` origin when `MouthSocket` is unavailable.
pub const FERRET_BITE_ANCHOR_FALLBACK_FWD_M: f32 = 0.68;
/// Fallback height (meters) above `FerretPlayer` origin when `MouthSocket` is unavailable.
pub const FERRET_BITE_ANCHOR_FALLBACK_UP_M: f32 = 0.42;
/// Minimum vertical clearance (meters) above `FerretPlayer` feet so dragged limbs never drive underground.
pub const FERRET_BITE_ANCHOR_MIN_Y_OFFSET_M: f32 = 0.28;
/// Maximum sane offset (meters) between `MouthSocket` and `FerretPlayer` origin before falling back.
pub const FERRET_BITE_ANCHOR_MAX_SOCKET_DIST_M: f32 = 1.8;

/// Canonical bite-target tie-break between a nearby chaos prop and a nearby NPC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BiteTargetChoice {
    Prop,
    Npc,
}

/// Pure state machine tracking coyote time, jump buffering, double-jump air-flip,
/// and variable-jump-height rise ownership (so gag launches are never cut by releasing Space).
#[derive(Debug, Clone, Copy, Default)]
pub struct JumpState {
    pub coyote_timer_secs: f32,
    pub buffer_timer_secs: f32,
    pub air_flipped: bool,
    pub jump_rise_active: bool,
}

/// Outcome returned when [`JumpState::try_consume_jump`] fires a jump or air-flip.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JumpOutcome {
    pub new_vel: [f32; 3],
    pub is_air_flip: bool,
}

impl JumpState {
    /// Advance coyote and input buffer timers for one fixed physics step.
    pub fn step_timers(&mut self, dt: f32, on_floor: bool, jump_just_pressed: bool) {
        let dt_safe = dt.max(0.0);
        if on_floor {
            self.coyote_timer_secs = COYOTE_TIME_SECS;
            self.air_flipped = false;
            self.jump_rise_active = false;
        } else {
            self.coyote_timer_secs = (self.coyote_timer_secs - dt_safe).max(0.0);
        }

        if jump_just_pressed {
            self.buffer_timer_secs = JUMP_BUFFER_WINDOW_SECS;
        } else {
            self.buffer_timer_secs = (self.buffer_timer_secs - dt_safe).max(0.0);
        }
    }

    /// Consume a buffered jump if coyote time allows a ground jump, or trigger the air-flip.
    pub fn try_consume_jump(
        &mut self,
        forward_xz: [f32; 2],
        input_xz: [f32; 2],
        current_vel: [f32; 3],
    ) -> Option<JumpOutcome> {
        if self.buffer_timer_secs <= 0.0 {
            return None;
        }
        if self.coyote_timer_secs > 0.0 {
            self.buffer_timer_secs = 0.0;
            self.coyote_timer_secs = 0.0;
            self.jump_rise_active = true;
            return Some(JumpOutcome {
                new_vel: [current_vel[0], JUMP_VEL_MPS, current_vel[2]],
                is_air_flip: false,
            });
        }
        if !self.air_flipped {
            self.buffer_timer_secs = 0.0;
            self.air_flipped = true;
            self.jump_rise_active = true;
            let pop_dir = normalize_xz_or_fallback(input_xz, forward_xz);
            let mut vx = current_vel[0] + pop_dir[0] * AIR_FLIP_FWD_POP_MPS;
            let mut vz = current_vel[2] + pop_dir[1] * AIR_FLIP_FWD_POP_MPS;
            let hlen = (vx * vx + vz * vz).sqrt();
            if hlen > AIR_FLIP_MAX_SPEED_MPS && hlen > 1.0e-5 {
                let s = AIR_FLIP_MAX_SPEED_MPS / hlen;
                vx *= s;
                vz *= s;
            }
            return Some(JumpOutcome {
                new_vel: [vx, AIR_FLIP_VEL_MPS, vz],
                is_air_flip: true,
            });
        }
        None
    }

    /// Smoothly cut upward velocity when jump is released early during a player-initiated jump.
    pub fn apply_variable_jump_cut(&mut self, dt: f32, vy: f32, jump_held: bool) -> f32 {
        if vy <= 0.0 {
            self.jump_rise_active = false;
            return vy;
        }
        if self.jump_rise_active && !jump_held {
            let factor = (-JUMP_CUT_DAMP_PER_SEC * dt.max(0.0)).exp();
            return vy * factor;
        }
        vy
    }

    /// Reset air-flip availability when launched by a trampoline, geyser, or bumper.
    /// Does not arm `jump_rise_active` so releasing Space never cancels gag airtime.
    pub fn on_gag_launch(&mut self) {
        self.air_flipped = false;
        self.coyote_timer_secs = 0.0;
        self.buffer_timer_secs = 0.0;
        self.jump_rise_active = false;
    }

    /// Reset all jump timers and flags (e.g., on teleport or ragdoll recovery).
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

/// Pure state tracker for the fast crouch belly-slide boost.
#[derive(Debug, Clone, Copy, Default)]
pub struct SlideState {
    pub active: bool,
    pub cooldown_secs: f32,
}

impl SlideState {
    /// Step slide cooldown/active state. Returns `Some(boosted_xz)` on the frame a slide burst fires.
    pub fn update(
        &mut self,
        dt: f32,
        on_floor: bool,
        in_water: bool,
        crouch_held: bool,
        prev_crouch_held: bool,
        horiz_xz: [f32; 2],
    ) -> Option<[f32; 2]> {
        self.cooldown_secs = (self.cooldown_secs - dt.max(0.0)).max(0.0);
        let speed = len_xz(horiz_xz);

        if crouch_held
            && !prev_crouch_held
            && on_floor
            && !in_water
            && self.cooldown_secs <= 0.0
            && speed > SLIDE_MIN_SPEED_MPS
        {
            self.active = true;
            self.cooldown_secs = SLIDE_COOLDOWN_SECS;
            let dir = normalize_xz_or_fallback(horiz_xz, [0.0, 1.0]);
            let boosted = (speed + SLIDE_BURST_IMPULSE_MPS).min(SLIDE_MAX_SPEED_MPS);
            return Some([dir[0] * boosted, dir[1] * boosted]);
        }

        if self.active && (!crouch_held || !on_floor || in_water || speed < SLIDE_EXIT_SPEED_MPS) {
            self.active = false;
        }
        None
    }

    /// Cancel any active slide (e.g., on ragdoll entry or teleport).
    pub fn reset(&mut self) {
        self.active = false;
        self.cooldown_secs = 0.0;
    }
}

/// Inputs for [`step_horiz_velocity`].
#[derive(Debug, Clone, Copy)]
pub struct HorizStepInput {
    pub current_xz: [f32; 2],
    pub input_xz: [f32; 2],
    pub target_speed_mps: f32,
    pub floor_normal: [f32; 3],
    pub on_floor: bool,
    pub has_skates: bool,
    pub is_sliding: bool,
    pub dt: f32,
}

/// Advance horizontal velocity with distinct feel for walking, Roller Skates carve-drift +
/// downhill slope boost, belly-sliding, and air control.
pub fn step_horiz_velocity(inp: HorizStepInput) -> [f32; 2] {
    let dt = inp.dt.max(0.0);
    let input_len = len_xz(inp.input_xz);
    let has_input = input_len > 0.02;

    if inp.on_floor && inp.is_sliding {
        let drag = (-SLIDE_DRAG_PER_SEC * dt).exp();
        let mut vx = inp.current_xz[0] * drag + inp.input_xz[0] * SLIDE_STEER_ACCEL_PER_SEC * dt;
        let mut vz = inp.current_xz[1] * drag + inp.input_xz[1] * SLIDE_STEER_ACCEL_PER_SEC * dt;
        let s = len_xz([vx, vz]);
        if s > SLIDE_MAX_SPEED_MPS && s > 1.0e-5 {
            let k = SLIDE_MAX_SPEED_MPS / s;
            vx *= k;
            vz *= k;
        }
        return [vx, vz];
    }

    if inp.on_floor && inp.has_skates {
        let mut vx = inp.current_xz[0];
        let mut vz = inp.current_xz[1];
        let cur_speed = len_xz([vx, vz]);

        if has_input {
            let in_dir = [inp.input_xz[0] / input_len, inp.input_xz[1] / input_len];
            let target_x = inp.input_xz[0] * inp.target_speed_mps;
            let target_z = inp.input_xz[1] * inp.target_speed_mps;
            let dot = if cur_speed > 1.0e-4 {
                (vx * in_dir[0] + vz * in_dir[1]) / cur_speed
            } else {
                1.0
            };

            let is_carving =
                cur_speed > SKATE_CARVE_MIN_SPEED_MPS && dot < SKATE_CARVE_DOT_THRESHOLD;
            let rate = if is_carving {
                SKATE_CARVE_ACCEL_PER_SEC
            } else {
                SKATE_BURST_ACCEL_PER_SEC
            };
            let alpha = 1.0 - (-rate * dt).exp();
            vx += (target_x - vx) * alpha;
            vz += (target_z - vz) * alpha;

            if is_carving {
                let preserved_speed = cur_speed * (-SKATE_COAST_DRAG_PER_SEC * dt).exp();
                let new_speed = len_xz([vx, vz]);
                if new_speed > 1.0e-4 && new_speed < preserved_speed {
                    let k = preserved_speed / new_speed;
                    vx *= k;
                    vz *= k;
                }
            }
        } else {
            let coast = (-SKATE_COAST_DRAG_PER_SEC * dt).exp();
            vx *= coast;
            vz *= coast;
        }

        // Gentle downhill slope speed boost along horizontal projection of the floor normal.
        let ny = inp.floor_normal[1];
        if ny > 0.30 && ny < 0.992 {
            vx += inp.floor_normal[0] * SKATE_SLOPE_BOOST_MPS2 * dt;
            vz += inp.floor_normal[2] * SKATE_SLOPE_BOOST_MPS2 * dt;
        }

        let final_speed = len_xz([vx, vz]);
        if final_speed > SKATE_MAX_SPEED_MPS && final_speed > 1.0e-5 {
            let k = SKATE_MAX_SPEED_MPS / final_speed;
            vx *= k;
            vz *= k;
        }
        return [vx, vz];
    }

    let rate = match (inp.on_floor, has_input) {
        (true, true) => FLOOR_ACCEL_PER_SEC,
        (true, false) => FLOOR_DECEL_PER_SEC,
        (false, true) => AIR_ACCEL_PER_SEC,
        (false, false) => AIR_DRAG_PER_SEC,
    };
    let alpha = 1.0 - (-rate * dt).exp();
    let target_x = inp.input_xz[0] * inp.target_speed_mps;
    let target_z = inp.input_xz[1] * inp.target_speed_mps;
    [
        inp.current_xz[0] + (target_x - inp.current_xz[0]) * alpha,
        inp.current_xz[1] + (target_z - inp.current_xz[1]) * alpha,
    ]
}

/// Water locomotion regime produced by [`step_water_motion`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WaterSwimMode {
    #[default]
    Dry,
    SurfaceSwim,
    Underwater,
}

/// Pure-Rust inputs for the canonical 3D surface-swim, diving, and underwater locomotion solver.
#[derive(Debug, Clone, Copy)]
pub struct WaterMotionInput {
    pub pos_y_m: f32,
    pub vel_mps: [f32; 3],
    pub move_input_xz: [f32; 2],
    pub cam_forward_3d: [f32; 3],
    pub water_surface_y_m: f32,
    pub seabed_y_m: f32,
    pub flow_vel_xz_mps: [f32; 2],
    pub was_in_water: bool,
    pub was_underwater: bool,
    pub jump_just_pressed: bool,
    pub jump_held: bool,
    pub crouch_held: bool,
    pub sprint_held: bool,
    pub swim_speed_mult: f32,
    pub has_duck_floatie: bool,
    pub has_flippers: bool,
    pub dt: f32,
}

/// Output state from one fixed-tick [`step_water_motion`] update.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WaterMotionOutput {
    pub mode: WaterSwimMode,
    pub new_vel_mps: [f32; 3],
    pub submersion_depth_m: f32,
    pub splashed_in: bool,
    pub breached_out: bool,
    pub dived_under: bool,
    pub is_boost_swimming: bool,
    pub swim_pitch_rad: f32,
    pub clamped_min_y_m: Option<f32>,
}

/// Canonical pure-Rust 3D water buoyancy, surface swimming, plunging, diving, otter-torpedo boost,
/// river current advection, surface breach, and seabed floor protection solver.
pub fn step_water_motion(inp: WaterMotionInput) -> WaterMotionOutput {
    let safe_vel = [
        sanitize_f32(inp.vel_mps[0]),
        sanitize_f32(inp.vel_mps[1]),
        sanitize_f32(inp.vel_mps[2]),
    ];
    let dry_out = WaterMotionOutput {
        mode: WaterSwimMode::Dry,
        new_vel_mps: safe_vel,
        submersion_depth_m: 0.0,
        splashed_in: false,
        breached_out: false,
        dived_under: false,
        is_boost_swimming: false,
        swim_pitch_rad: 0.0,
        clamped_min_y_m: None,
    };

    if !inp.water_surface_y_m.is_finite() || !inp.pos_y_m.is_finite() || !inp.dt.is_finite() {
        return dry_out;
    }

    let surface_threshold = inp.water_surface_y_m + WATER_SURFACE_OFFSET_M;
    if inp.pos_y_m >= surface_threshold {
        return dry_out;
    }

    let dt = inp.dt.max(0.0);
    let submersion_depth_m = (inp.water_surface_y_m - inp.pos_y_m).max(0.0);
    let splashed_in = !inp.was_in_water && safe_vel[1] <= -WATER_SPLASH_MIN_FALL_SPEED_MPS;
    let flow_x = sanitize_f32(inp.flow_vel_xz_mps[0]);
    let flow_z = sanitize_f32(inp.flow_vel_xz_mps[1]);
    let in_x = sanitize_f32(inp.move_input_xz[0]);
    let in_z = sanitize_f32(inp.move_input_xz[1]);
    let input_len = len_xz([in_x, in_z]).clamp(0.0, 1.0);
    let has_input = input_len > 0.02;
    let speed_mult = if inp.swim_speed_mult.is_finite() {
        inp.swim_speed_mult.clamp(0.25, 3.5)
    } else {
        1.0
    };
    let breach_mult = if inp.has_flippers {
        WATER_FLIPPERS_BREACH_MULT
    } else {
        1.0
    };
    let duck_mult = if inp.has_duck_floatie {
        WATER_DUCK_FLOATIE_BUOYANCY_MULT
    } else {
        1.0
    };

    let plunging_in = !inp.was_in_water && safe_vel[1] <= -WATER_PLUNGE_DIVE_SPEED_MPS;
    let mut mode = if plunging_in {
        WaterSwimMode::Underwater
    } else if inp.was_underwater {
        if submersion_depth_m < WATER_SURFACE_EXIT_DEPTH_M && !inp.crouch_held && safe_vel[1] >= 0.0
        {
            WaterSwimMode::SurfaceSwim
        } else {
            WaterSwimMode::Underwater
        }
    } else if submersion_depth_m > WATER_SUBMERGE_THRESHOLD_M {
        WaterSwimMode::Underwater
    } else {
        WaterSwimMode::SurfaceSwim
    };

    let mut dived_under = false;
    let mut breached_out = false;
    let is_boost_swimming;
    let mut vx = safe_vel[0];
    let mut vy = safe_vel[1];
    let mut vz = safe_vel[2];

    if mode == WaterSwimMode::SurfaceSwim {
        let base_spd = if inp.sprint_held {
            WATER_SURFACE_SPRINT_MPS
        } else {
            WATER_SURFACE_SWIM_MPS
        } * speed_mult;
        is_boost_swimming = inp.sprint_held && has_input;

        let target_vx = in_x * base_spd + flow_x;
        let target_vz = in_z * base_spd + flow_z;
        let h_rate = if has_input {
            WATER_HORIZ_ACCEL_PER_SEC
        } else {
            WATER_HORIZ_DRAG_PER_SEC
        };
        let h_alpha = 1.0 - (-h_rate * dt).exp();
        vx += (target_vx - vx) * h_alpha;
        vz += (target_vz - vz) * h_alpha;

        if inp.jump_just_pressed {
            vy = WATER_SWIM_JUMP_VEL_MPS * breach_mult;
            breached_out = true;
        } else if inp.crouch_held {
            let dive_alpha = 1.0 - (-WATER_VERT_ACCEL_PER_SEC * dt).exp();
            vy += (-WATER_DIVE_INIT_SPEED_MPS - vy) * dive_alpha;
            if submersion_depth_m + (-vy * dt) >= WATER_SUBMERGE_THRESHOLD_M {
                mode = WaterSwimMode::Underwater;
                dived_under = true;
            }
        } else {
            let buoy_depth = (surface_threshold - inp.pos_y_m).clamp(0.0, WATER_MAX_BUOYANCY_DEPTH_M);
            vy += (buoy_depth * WATER_BUOYANCY_SPRING_PER_S2 * duck_mult
                - vy * WATER_BUOYANCY_DAMP_PER_SEC)
                * dt;
        }
    } else {
        // Underwater: full 3D swimming with camera-pitch steering, Otter Torpedo boost, and breach.
        if !inp.was_underwater && (inp.crouch_held || plunging_in || submersion_depth_m > WATER_SUBMERGE_THRESHOLD_M) {
            dived_under = inp.was_in_water || plunging_in;
        }

        let boost_mult = if inp.sprint_held {
            WATER_TORPEDO_BOOST_MULT
        } else {
            1.0
        };
        is_boost_swimming = inp.sprint_held && (has_input || inp.jump_held || inp.crouch_held);
        let swim_spd = WATER_UNDERWATER_SWIM_MPS * speed_mult * boost_mult;

        let target_vx = in_x * swim_spd + flow_x;
        let target_vz = in_z * swim_spd + flow_z;
        let h_rate = if has_input {
            WATER_HORIZ_ACCEL_PER_SEC
        } else {
            WATER_HORIZ_DRAG_PER_SEC
        };
        let h_alpha = 1.0 - (-h_rate * dt).exp();
        vx += (target_vx - vx) * h_alpha;
        vz += (target_vz - vz) * h_alpha;

        if plunging_in {
            let plunge_drag = (-WATER_PLUNGE_DRAG_PER_SEC * dt).exp();
            vy *= plunge_drag;
        } else if inp.crouch_held {
            let target_vy = -WATER_DIVE_SPEED_MPS * boost_mult;
            let v_alpha = 1.0 - (-WATER_VERT_ACCEL_PER_SEC * dt).exp();
            vy += (target_vy - vy) * v_alpha;
        } else if inp.jump_held {
            let target_vy = WATER_ASCEND_SPEED_MPS * boost_mult;
            let v_alpha = 1.0 - (-WATER_VERT_ACCEL_PER_SEC * dt).exp();
            vy += (target_vy - vy) * v_alpha;
        } else {
            let cam_fy = sanitize_f32(inp.cam_forward_3d[1]).clamp(-1.0, 1.0);
            if has_input && cam_fy.abs() > WATER_CAM_PITCH_DEADZONE {
                let cam_fx = sanitize_f32(inp.cam_forward_3d[0]);
                let cam_fz = sanitize_f32(inp.cam_forward_3d[2]);
                let cam_h_len = len_xz([cam_fx, cam_fz]);
                let align = if cam_h_len > 1.0e-4 {
                    ((in_x * cam_fx + in_z * cam_fz) / (input_len * cam_h_len)).clamp(-1.0, 1.0)
                } else {
                    1.0
                };
                let target_vy = cam_fy * align * input_len * swim_spd;
                let v_alpha = 1.0 - (-WATER_VERT_ACCEL_PER_SEC * dt).exp();
                vy += (target_vy - vy) * v_alpha;
            } else {
                let idle_buoy = if inp.has_duck_floatie {
                    WATER_UNDERWATER_DUCK_BUOY_ACCEL_MPS2
                } else {
                    WATER_UNDERWATER_IDLE_BUOY_ACCEL_MPS2
                };
                vy = (vy + idle_buoy * dt) * (-WATER_VERT_DRAG_PER_SEC * dt).exp();
            }
        }

        // Lively dolphin breach pop when rising into the surface zone with Jump held or just pressed.
        if submersion_depth_m < WATER_BREACH_DEPTH_WINDOW_M
            && (inp.jump_just_pressed || (inp.jump_held && vy > 0.2))
        {
            vy = WATER_SWIM_JUMP_VEL_MPS * breach_mult;
            breached_out = true;
            mode = WaterSwimMode::SurfaceSwim;
        }
    }

    let capped = clamp_vec3_len([vx, vy, vz], WATER_MAX_SWIM_SPEED_MPS);
    vx = capped[0];
    vy = capped[1];
    vz = capped[2];

    let mut clamped_min_y_m = None;
    if inp.seabed_y_m.is_finite() {
        let min_y = inp.seabed_y_m + WATER_SEABED_CLEARANCE_M;
        if inp.pos_y_m < min_y {
            clamped_min_y_m = Some(min_y);
            if vy < 0.0 {
                vy = 0.0;
            }
        }
    }

    let swim_pitch_rad = if mode == WaterSwimMode::Underwater {
        vy.atan2(len_xz([vx, vz]).max(1.5))
            .clamp(-WATER_MAX_SWIM_PITCH_RAD, WATER_MAX_SWIM_PITCH_RAD)
    } else if inp.crouch_held {
        -0.45
    } else {
        0.0
    };

    WaterMotionOutput {
        mode,
        new_vel_mps: [sanitize_f32(vx), sanitize_f32(vy), sanitize_f32(vz)],
        submersion_depth_m,
        splashed_in,
        breached_out,
        dived_under,
        is_boost_swimming,
        swim_pitch_rad: sanitize_f32(swim_pitch_rad),
        clamped_min_y_m,
    }
}

/// Pure-Rust buoyancy & river current advection velocity for one submerged ragdoll rigid body.
/// Returns `None` when the body is dry above the water surface or inputs are non-finite.
pub fn compute_ragdoll_water_buoyancy_vel(
    part_y_m: f32,
    current_vel: [f32; 3],
    water_surface_y_m: f32,
    flow_vel_xz_mps: [f32; 2],
    has_duck_floatie: bool,
    dt: f32,
) -> Option<[f32; 3]> {
    if !part_y_m.is_finite() || !water_surface_y_m.is_finite() || !dt.is_finite() {
        return None;
    }
    let surface_threshold = water_surface_y_m + WATER_SURFACE_OFFSET_M;
    if part_y_m >= surface_threshold {
        return None;
    }

    let dt_safe = dt.max(0.0);
    let vx0 = sanitize_f32(current_vel[0]);
    let vy0 = sanitize_f32(current_vel[1]);
    let vz0 = sanitize_f32(current_vel[2]);
    let flow_x = sanitize_f32(flow_vel_xz_mps[0]);
    let flow_z = sanitize_f32(flow_vel_xz_mps[1]);

    let depth = (surface_threshold - part_y_m).clamp(0.0, WATER_MAX_BUOYANCY_DEPTH_M);
    let float_mult = if has_duck_floatie {
        WATER_DUCK_FLOATIE_BUOYANCY_MULT
    } else {
        1.0
    };
    let vy = vy0
        + (depth * WATER_BUOYANCY_SPRING_PER_S2 * float_mult
            - vy0 * WATER_RAGDOLL_BUOYANCY_DAMP_PER_SEC)
            * dt_safe;

    let h_alpha = 1.0 - (-WATER_RAGDOLL_FLOW_DRAG_PER_SEC * dt_safe).exp();
    let vx = vx0 + (flow_x - vx0) * h_alpha;
    let vz = vz0 + (flow_z - vz0) * h_alpha;

    Some(clamp_ragdoll_linear_vel([vx, vy, vz]))
}

/// Clamp a 3D vector's Euclidean length to `max_len`, zeroing non-finite inputs safely.
pub fn clamp_vec3_len(v: [f32; 3], max_len: f32) -> [f32; 3] {
    if !v[0].is_finite() || !v[1].is_finite() || !v[2].is_finite() || !max_len.is_finite() {
        return [0.0, 0.0, 0.0];
    }
    let cap = max_len.max(0.0);
    let len_sq = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
    if len_sq > cap * cap && len_sq > 1.0e-12 {
        let s = cap / len_sq.sqrt();
        [v[0] * s, v[1] * s, v[2] * s]
    } else {
        v
    }
}

/// Clamp a ragdoll body's linear velocity to [`RAGDOLL_MAX_LINEAR_SPEED_MPS`].
pub fn clamp_ragdoll_linear_vel(v: [f32; 3]) -> [f32; 3] {
    clamp_vec3_len(v, RAGDOLL_MAX_LINEAR_SPEED_MPS)
}

/// Clamp a ragdoll body's angular velocity to [`RAGDOLL_MAX_ANGULAR_SPEED_RAD_S`].
pub fn clamp_ragdoll_angular_vel(w: [f32; 3]) -> [f32; 3] {
    clamp_vec3_len(w, RAGDOLL_MAX_ANGULAR_SPEED_RAD_S)
}

/// Compute springy upright recovery velocity preserving a fraction of pelvis horizontal momentum.
pub fn compute_recovery_velocity(pelvis_vel: [f32; 3]) -> [f32; 3] {
    let safe = clamp_ragdoll_linear_vel(pelvis_vel);
    let mut hx = safe[0] * RAGDOLL_RECOVERY_HORIZ_KEEP_FRAC;
    let mut hz = safe[2] * RAGDOLL_RECOVERY_HORIZ_KEEP_FRAC;
    let hlen = len_xz([hx, hz]);
    if hlen > RAGDOLL_RECOVERY_MAX_HORIZ_MPS && hlen > 1.0e-5 {
        let s = RAGDOLL_RECOVERY_MAX_HORIZ_MPS / hlen;
        hx *= s;
        hz *= s;
    }
    [hx, RAGDOLL_RECOVERY_UP_VEL_MPS, hz]
}

/// Compute `(linear_impulse, torque_impulse)` when the standing ferret plows into a `RigidBody3D`.
pub fn compute_prop_push_impulse(
    ferret_vel: [f32; 3],
    collision_normal: [f32; 3],
    prop_mass_kg: f32,
    is_sprinting: bool,
    has_skates: bool,
    has_hard_hat: bool,
) -> ([f32; 3], [f32; 3]) {
    let mass = if prop_mass_kg.is_finite() {
        prop_mass_kg.max(0.25)
    } else {
        1.0
    };
    let h_vel = [ferret_vel[0], 0.0, ferret_vel[2]];
    let h_speed = len_xz([h_vel[0], h_vel[2]]);

    // Direction away from the ferret into the prop (negated collision normal), blended with motion.
    let mut push_x = -collision_normal[0];
    let mut push_z = -collision_normal[2];
    if h_speed > 0.25 {
        push_x = push_x * 0.55 + (h_vel[0] / h_speed) * 0.45;
        push_z = push_z * 0.55 + (h_vel[2] / h_speed) * 0.45;
    }
    let dir = normalize_xz_or_fallback([push_x, push_z], [0.0, 1.0]);

    let mut mult = 1.0_f32;
    if is_sprinting {
        mult *= PROP_PUSH_SPRINT_MULT;
    }
    if has_skates {
        mult *= PROP_PUSH_SKATE_MULT;
    }
    if has_hard_hat {
        mult *= PROP_PUSH_HARD_HAT_MULT;
    }

    // Scale softly with mass so light cups fly gleefully and heavier props still budge convincingly.
    let mass_scale = (mass * 0.45 + 0.55).clamp(0.65, 3.0);
    let raw_mag = (h_speed * 0.85 + 2.2) * (PROP_PUSH_BASE_IMPULSE_NS * 0.14) * mult * mass_scale;
    let mag = raw_mag.clamp(0.8, PROP_PUSH_MAX_IMPULSE_NS);

    let lin = [dir[0] * mag, mag * PROP_PUSH_UP_LIFT_FRAC, dir[1] * mag];
    // Playful tumble torque perpendicular to push direction.
    let spin_scale = (mag * PROP_PUSH_SPIN_FACTOR).min(10.0) / mass.sqrt();
    let torque = [dir[1] * spin_scale, spin_scale * 0.35, -dir[0] * spin_scale];
    (lin, torque)
}

/// Fraction of horizontal velocity retained by the ferret after brushing a prop of `prop_mass_kg`.
pub fn prop_push_ferret_retention(prop_mass_kg: f32) -> f32 {
    let m = if prop_mass_kg.is_finite() {
        prop_mass_kg.max(0.05)
    } else {
        1.0
    };
    (FERRET_EFFECTIVE_PUSH_MASS_KG / (FERRET_EFFECTIVE_PUSH_MASS_KG + m * 0.85)).clamp(0.20, 0.98)
}

/// Choose whether biting selects a nearby prop or a nearby NPC based on distance.
///
/// Prefers whichever valid target is closer, with NPC winning exact distance ties.
pub fn select_bite_target(
    prop_dist_m: Option<f32>,
    npc_dist_m: Option<f32>,
) -> Option<BiteTargetChoice> {
    let valid_prop = prop_dist_m.filter(|d| d.is_finite() && *d >= 0.0);
    let valid_npc = npc_dist_m.filter(|d| d.is_finite() && *d >= 0.0);
    match (valid_prop, valid_npc) {
        (Some(pd), Some(nd)) => {
            if nd <= pd {
                Some(BiteTargetChoice::Npc)
            } else {
                Some(BiteTargetChoice::Prop)
            }
        }
        (Some(_), None) => Some(BiteTargetChoice::Prop),
        (None, Some(_)) => Some(BiteTargetChoice::Npc),
        (None, None) => None,
    }
}

/// Ferret horizontal locomotion speed multiplier while dragging an NPC (or `1.0` when unencumbered).
#[inline]
pub fn drag_speed_multiplier(grabbing_npc: bool, is_chicken: bool) -> f32 {
    if !grabbing_npc {
        1.0
    } else if is_chicken {
        FERRET_DRAG_CHICKEN_SPEED_MULT
    } else {
        FERRET_DRAG_PERSON_SPEED_MULT
    }
}

/// Compute the world-space bite drag anchor at the ferret's snout with floor clearance and stale-socket guard.
pub fn compute_mouth_drag_anchor(
    ferret_pos: [f32; 3],
    forward_xz: [f32; 3],
    mouth_socket_pos: Option<[f32; 3]>,
) -> [f32; 3] {
    let fwd = normalize_xz_or_fallback([forward_xz[0], forward_xz[2]], [0.0, 1.0]);
    let min_y = ferret_pos[1] + FERRET_BITE_ANCHOR_MIN_Y_OFFSET_M;

    if let Some(ms) = mouth_socket_pos
        && ms[0].is_finite()
        && ms[1].is_finite()
        && ms[2].is_finite()
    {
        let dx = ms[0] - ferret_pos[0];
        let dy = ms[1] - ferret_pos[1];
        let dz = ms[2] - ferret_pos[2];
        let dist_sq = dx * dx + dy * dy + dz * dz;
        if dist_sq <= FERRET_BITE_ANCHOR_MAX_SOCKET_DIST_M * FERRET_BITE_ANCHOR_MAX_SOCKET_DIST_M {
            return [
                ms[0] + fwd[0] * FERRET_BITE_ANCHOR_LEAD_M,
                ms[1].max(min_y),
                ms[2] + fwd[1] * FERRET_BITE_ANCHOR_LEAD_M,
            ];
        }
    }

    [
        ferret_pos[0] + fwd[0] * FERRET_BITE_ANCHOR_FALLBACK_FWD_M,
        ferret_pos[1] + FERRET_BITE_ANCHOR_FALLBACK_UP_M,
        ferret_pos[2] + fwd[1] * FERRET_BITE_ANCHOR_FALLBACK_FWD_M,
    ]
}

/// Wrap any angle in radians into `(-PI, PI]`, delegating to the canonical physics helper.
#[inline]
pub fn wrap_angle_rad(angle: f32) -> f32 {
    crate::physics::tuning::wrap_angle_rad(angle)
}

fn len_xz(v: [f32; 2]) -> f32 {
    (v[0] * v[0] + v[1] * v[1]).sqrt()
}

fn normalize_xz_or_fallback(v: [f32; 2], fallback: [f32; 2]) -> [f32; 2] {
    let l = len_xz(v);
    if l > 1.0e-5 && l.is_finite() {
        [v[0] / l, v[1] / l]
    } else {
        let fl = len_xz(fallback);
        if fl > 1.0e-5 && fl.is_finite() {
            [fallback[0] / fl, fallback[1] / fl]
        } else {
            [0.0, 1.0]
        }
    }
}

fn sanitize_f32(v: f32) -> f32 {
    if v.is_finite() { v } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    const DT: f32 = 1.0 / 60.0;

    #[test]
    fn jump_buffer_fires_immediately_on_landing() {
        let mut js = JumpState::default();
        // Airborne and out of coyote time, already used air-flip.
        js.step_timers(DT, false, false);
        js.coyote_timer_secs = 0.0;
        js.air_flipped = true;

        // Press jump slightly early (~0.08 s before landing).
        js.step_timers(DT, false, true);
        assert!(js.try_consume_jump([0.0, 1.0], [0.0, 1.0], [0.0, -4.0, 0.0]).is_none());

        for _ in 0..4 {
            js.step_timers(DT, false, false);
        }
        assert!(js.buffer_timer_secs > 0.0);

        // Touch down -> buffered jump fires immediately as a ground jump.
        js.step_timers(DT, true, false);
        let out = js
            .try_consume_jump([0.0, 1.0], [0.0, 1.0], [3.0, 0.0, 0.0])
            .expect("buffered jump should trigger on floor contact");
        assert!(!out.is_air_flip);
        assert!((out.new_vel[1] - JUMP_VEL_MPS).abs() < 1.0e-4);
    }

    #[test]
    fn jump_buffer_expires_after_window() {
        let mut js = JumpState::default();
        js.coyote_timer_secs = 0.0;
        js.air_flipped = true;
        js.step_timers(DT, false, true);
        for _ in 0..9 {
            js.step_timers(DT, false, false);
        }
        assert!(js.buffer_timer_secs == 0.0);
        js.step_timers(DT, true, false);
        assert!(js.try_consume_jump([0.0, 1.0], [0.0, 1.0], [0.0, 0.0, 0.0]).is_none());
    }

    #[test]
    fn coyote_time_allows_late_ground_jump_then_air_flip() {
        let mut js = JumpState::default();
        js.step_timers(DT, true, false);
        // Step off ledge for ~0.10 s (still inside 0.14 s coyote window).
        for _ in 0..6 {
            js.step_timers(DT, false, false);
        }
        js.step_timers(DT, false, true);
        let first = js
            .try_consume_jump([0.0, 1.0], [0.0, 0.0], [2.0, -1.0, 0.0])
            .expect("coyote jump should succeed");
        assert!(!first.is_air_flip);
        assert!((first.new_vel[1] - JUMP_VEL_MPS).abs() < 1.0e-4);

        // Next airborne press triggers air-flip with forward momentum pop.
        js.step_timers(DT, false, true);
        let flip = js
            .try_consume_jump([0.0, 1.0], [1.0, 0.0], [0.0, 2.0, 0.0])
            .expect("air-flip should succeed");
        assert!(flip.is_air_flip);
        assert!((flip.new_vel[1] - AIR_FLIP_VEL_MPS).abs() < 1.0e-4);
        assert!((flip.new_vel[0] - AIR_FLIP_FWD_POP_MPS).abs() < 1.0e-4);

        // Third press mid-air is denied.
        js.step_timers(DT, false, true);
        assert!(js.try_consume_jump([0.0, 1.0], [1.0, 0.0], [0.0, 2.0, 0.0]).is_none());
    }

    #[test]
    fn variable_jump_cut_shortens_rise_but_skips_gag_launches() {
        let mut js = JumpState::default();
        js.step_timers(DT, true, true);
        let jump = js
            .try_consume_jump([0.0, 1.0], [0.0, 1.0], [0.0, 0.0, 0.0])
            .expect("ground jump");
        // Holding jump preserves full upward velocity.
        assert_eq!(js.apply_variable_jump_cut(DT, jump.new_vel[1], true), jump.new_vel[1]);
        // Releasing early smoothly cuts upward velocity.
        let mut vy = jump.new_vel[1];
        for _ in 0..6 {
            vy = js.apply_variable_jump_cut(DT, vy, false);
        }
        assert!(vy < jump.new_vel[1] * 0.45 && vy > 0.0);

        // Gag launch resets air_flipped and disables jump_rise_active so releasing Space won't cut it.
        js.air_flipped = true;
        js.on_gag_launch();
        assert!(!js.air_flipped);
        assert_eq!(js.apply_variable_jump_cut(DT, 18.0, false), 18.0);
    }

    #[test]
    fn roller_skates_preserve_momentum_and_boost_downhill() {
        // Coasting drag comparison: skates glide much farther than bare paws.
        let bare = step_horiz_velocity(HorizStepInput {
            current_xz: [16.0, 0.0],
            input_xz: [0.0, 0.0],
            target_speed_mps: 0.0,
            floor_normal: [0.0, 1.0, 0.0],
            on_floor: true,
            has_skates: false,
            is_sliding: false,
            dt: 0.25,
        });
        let skates = step_horiz_velocity(HorizStepInput {
            current_xz: [16.0, 0.0],
            input_xz: [0.0, 0.0],
            target_speed_mps: 0.0,
            floor_normal: [0.0, 1.0, 0.0],
            on_floor: true,
            has_skates: true,
            is_sliding: false,
            dt: 0.25,
        });
        assert!(skates[0] > bare[0] * 3.0);

        // Downhill slope boosts speed along normal's horizontal projection, capped safely.
        let slope_vel = step_horiz_velocity(HorizStepInput {
            current_xz: [18.0, 0.0],
            input_xz: [1.0, 0.0],
            target_speed_mps: 20.0,
            floor_normal: [0.45, 0.89, 0.0],
            on_floor: true,
            has_skates: true,
            is_sliding: false,
            dt: 0.5,
        });
        assert!(slope_vel[0] > 18.0);
        assert!(len_xz(slope_vel) <= SKATE_MAX_SPEED_MPS + 1.0e-3);

        // Carve-drift turning retains more speed than bare-paw snapping.
        let turn_skates = step_horiz_velocity(HorizStepInput {
            current_xz: [18.0, 0.0],
            input_xz: [0.0, 1.0],
            target_speed_mps: 18.0,
            floor_normal: [0.0, 1.0, 0.0],
            on_floor: true,
            has_skates: true,
            is_sliding: false,
            dt: 0.1,
        });
        let turn_bare = step_horiz_velocity(HorizStepInput {
            current_xz: [18.0, 0.0],
            input_xz: [0.0, 1.0],
            target_speed_mps: 18.0,
            floor_normal: [0.0, 1.0, 0.0],
            on_floor: true,
            has_skates: false,
            is_sliding: false,
            dt: 0.1,
        });
        assert!(len_xz(turn_skates) > len_xz(turn_bare));
    }

    #[test]
    fn crouch_slide_burst_triggers_only_above_threshold() {
        let mut slide = SlideState::default();
        assert!(slide.update(DT, true, false, true, false, [8.0, 0.0]).is_none());
        assert!(!slide.active);

        let boosted = slide
            .update(DT, true, false, true, false, [14.0, 0.0])
            .expect("fast crouch press should trigger slide burst");
        assert!(slide.active);
        assert!((boosted[0] - (14.0 + SLIDE_BURST_IMPULSE_MPS)).abs() < 1.0e-4);

        // Holding crouch does not re-trigger another burst.
        assert!(slide.update(DT, true, false, true, true, boosted).is_none());
        assert!(slide.active);

        // Releasing crouch ends slide.
        assert!(slide.update(DT, true, false, false, true, boosted).is_none());
        assert!(!slide.active);
    }

    fn base_water_input(pos_y_m: f32, water_surface_y_m: f32) -> WaterMotionInput {
        WaterMotionInput {
            pos_y_m,
            vel_mps: [0.0, 0.0, 0.0],
            move_input_xz: [0.0, 0.0],
            cam_forward_3d: [0.0, 0.0, -1.0],
            water_surface_y_m,
            seabed_y_m: water_surface_y_m - 8.0,
            flow_vel_xz_mps: [0.0, 0.0],
            was_in_water: true,
            was_underwater: false,
            jump_just_pressed: false,
            jump_held: false,
            crouch_held: false,
            sprint_held: false,
            swim_speed_mult: 1.0,
            has_duck_floatie: false,
            has_flippers: false,
            dt: DT,
        }
    }

    #[test]
    fn water_motion_surface_float_plunge_splash_and_nan_safety() {
        // High upland river at y = 42.0 m.
        let mut dry_in = base_water_input(43.0, 42.0);
        dry_in.was_in_water = false;
        dry_in.vel_mps = [0.0, -5.0, 0.0];
        let dry = step_water_motion(dry_in);
        assert_eq!(dry.mode, WaterSwimMode::Dry);
        assert!(!dry.splashed_in);

        // High-speed plunge into water splashes and enters Underwater preserving momentum.
        let mut plunge_in = base_water_input(41.8, 42.0);
        plunge_in.was_in_water = false;
        plunge_in.vel_mps = [0.0, -6.5, 0.0];
        let plunge = step_water_motion(plunge_in);
        assert_eq!(plunge.mode, WaterSwimMode::Underwater);
        assert!(plunge.splashed_in);
        assert!(plunge.new_vel_mps[1] < 0.0 && plunge.new_vel_mps[1] > -6.5);

        // Gentle surface float pushes upward toward waterline without re-splashing.
        let mut float_in = base_water_input(41.7, 42.0);
        float_in.vel_mps = [0.0, -0.5, 0.0];
        let floating = step_water_motion(float_in);
        assert_eq!(floating.mode, WaterSwimMode::SurfaceSwim);
        assert!(!floating.splashed_in);
        assert!(floating.new_vel_mps[1] > -0.5);

        // Non-finite surface or pos safely treated as Dry.
        let mut nan_in = base_water_input(0.0, f32::NAN);
        nan_in.vel_mps = [f32::NAN, -1.0, 0.0];
        let nan_out = step_water_motion(nan_in);
        assert_eq!(nan_out.mode, WaterSwimMode::Dry);
        assert!(nan_out.new_vel_mps[0].is_finite());
    }

    #[test]
    fn water_motion_dive_3d_pitch_boost_and_breach() {
        // Holding crouch from surface dives into Underwater mode.
        let mut y = -0.1_f32;
        let mut vel = [0.0_f32; 3];
        let mut was_under = false;
        let mut dived = false;
        for _ in 0..18 {
            let mut inp = base_water_input(y, 0.0);
            inp.vel_mps = vel;
            inp.was_underwater = was_under;
            inp.crouch_held = true;
            let out = step_water_motion(inp);
            vel = out.new_vel_mps;
            y += vel[1] * DT;
            was_under = out.mode == WaterSwimMode::Underwater;
            dived |= out.dived_under;
        }
        assert!(was_under, "holding crouch should submerge into Underwater");
        assert!(dived, "should emit dived_under event");
        assert!(y < -WATER_SUBMERGE_THRESHOLD_M);

        // 3D camera-pitch steering dives when looking downward and moving forward.
        let mut pitch_in = base_water_input(-3.0, 0.0);
        pitch_in.was_underwater = true;
        pitch_in.move_input_xz = [0.0, -1.0];
        pitch_in.cam_forward_3d = [0.0, -0.7, -0.714];
        let pitch_out = step_water_motion(pitch_in);
        assert_eq!(pitch_out.mode, WaterSwimMode::Underwater);
        assert!(pitch_out.new_vel_mps[1] < -0.5);
        assert!(pitch_out.swim_pitch_rad < 0.0);

        // Otter-torpedo sprint boost exceeds normal underwater swim speed and stays capped.
        let mut norm_in = base_water_input(-3.0, 0.0);
        norm_in.was_underwater = true;
        norm_in.move_input_xz = [0.0, -1.0];
        norm_in.cam_forward_3d = [0.0, 0.0, -1.0];
        let mut boost_in = norm_in;
        boost_in.sprint_held = true;
        let norm_out = step_water_motion(norm_in);
        let boost_out = step_water_motion(boost_in);
        assert!(!norm_out.is_boost_swimming);
        assert!(boost_out.is_boost_swimming);
        assert!(boost_out.new_vel_mps[2].abs() > norm_out.new_vel_mps[2].abs());
        assert!(boost_out.new_vel_mps[2].abs() <= WATER_MAX_SWIM_SPEED_MPS + 1e-4);

        // Surface breach pops upward when ascending near waterline with Jump held.
        let mut breach_in = base_water_input(-0.50, 0.0);
        breach_in.was_underwater = true;
        breach_in.vel_mps = [0.0, 4.0, 0.0];
        breach_in.jump_held = true;
        breach_in.has_flippers = true;
        let breach_out = step_water_motion(breach_in);
        assert!(breach_out.breached_out);
        assert!(breach_out.new_vel_mps[1] >= WATER_SWIM_JUMP_VEL_MPS * WATER_FLIPPERS_BREACH_MULT - 1e-3);
    }

    #[test]
    fn water_motion_seabed_clamp_duck_floatie_river_drift_and_ragdoll() {
        // Seabed floor protection stops downward sink below seabed + 0.30 m.
        let mut floor_in = base_water_input(-10.1, 0.0);
        floor_in.seabed_y_m = -10.0;
        floor_in.was_underwater = true;
        floor_in.crouch_held = true;
        floor_in.vel_mps = [0.0, -3.0, 0.0];
        let floor_out = step_water_motion(floor_in);
        assert_eq!(floor_out.clamped_min_y_m, Some(-9.7));
        assert!(floor_out.new_vel_mps[1] >= 0.0);

        // Duck floatie gives stronger underwater idle buoyancy than bare ferret.
        let mut bare_in = base_water_input(-3.0, 0.0);
        bare_in.was_underwater = true;
        let mut duck_in = bare_in;
        duck_in.has_duck_floatie = true;
        let bare_out = step_water_motion(bare_in);
        let duck_out = step_water_motion(duck_in);
        assert!(duck_out.new_vel_mps[1] > bare_out.new_vel_mps[1]);

        // River current advects zero-input swimmer downstream.
        let mut river_in = base_water_input(4.8, 5.0);
        river_in.flow_vel_xz_mps = [2.2, 0.0];
        let river_out = step_water_motion(river_in);
        assert!(river_out.new_vel_mps[0] > 0.1);

        // Submerged ragdoll body buoys upward and drifts along river current.
        assert!(compute_ragdoll_water_buoyancy_vel(2.0, [0.0, -1.0, 0.0], 0.0, [0.0, 0.0], false, DT).is_none());
        let rag_vel = compute_ragdoll_water_buoyancy_vel(-1.2, [0.0, -4.0, 0.0], 0.0, [2.2, 0.5], true, DT)
            .expect("submerged ragdoll should receive buoyancy velocity");
        assert!(rag_vel[1] > -4.0);
        assert!(rag_vel[0] > 0.0);
    }

    #[test]
    fn ragdoll_clamps_and_recovery_keep_safe_bounds() {
        let lin = clamp_ragdoll_linear_vel([100.0, 0.0, 0.0]);
        assert!((lin[0] - RAGDOLL_MAX_LINEAR_SPEED_MPS).abs() < 1.0e-3);

        let ang = clamp_ragdoll_angular_vel([0.0, 45.0, 0.0]);
        assert!((ang[1] - RAGDOLL_MAX_ANGULAR_SPEED_RAD_S).abs() < 1.0e-3);

        let bad = clamp_ragdoll_linear_vel([f32::NAN, 5.0, 0.0]);
        assert_eq!(bad, [0.0, 0.0, 0.0]);

        let rec = compute_recovery_velocity([10.0, -12.0, 0.0]);
        assert!((rec[0] - 3.5).abs() < 1.0e-3);
        assert!((rec[1] - RAGDOLL_RECOVERY_UP_VEL_MPS).abs() < 1.0e-3);

        let fast_rec = compute_recovery_velocity([40.0, 0.0, 40.0]);
        let hlen = len_xz([fast_rec[0], fast_rec[2]]);
        assert!(hlen <= RAGDOLL_RECOVERY_MAX_HORIZ_MPS + 1.0e-3);
    }

    #[test]
    fn prop_push_scales_with_speed_mass_and_gear() {
        let (base_lin, _) = compute_prop_push_impulse([10.0, 0.0, 0.0], [-1.0, 0.0, 0.0], 2.0, false, false, false);
        let (gear_lin, _) = compute_prop_push_impulse([10.0, 0.0, 0.0], [-1.0, 0.0, 0.0], 2.0, true, true, true);
        let (heavy_lin, _) = compute_prop_push_impulse([10.0, 0.0, 0.0], [-1.0, 0.0, 0.0], 10.0, false, false, false);
        assert!(gear_lin[0] > base_lin[0]);
        assert!(heavy_lin[0] > base_lin[0]);
        assert!(base_lin[1] > 0.0);
        assert!(prop_push_ferret_retention(0.5) > prop_push_ferret_retention(12.0));
    }

    #[test]
    fn wrap_angle_stays_in_pi_bounds() {
        assert!((wrap_angle_rad(3.5 * PI) + 0.5 * PI).abs() < 1.0e-4);
        assert!((wrap_angle_rad(-3.5 * PI) - 0.5 * PI).abs() < 1.0e-4);
        assert_eq!(wrap_angle_rad(f32::INFINITY), 0.0);
    }

    #[test]
    fn bite_target_selects_closer_candidate_and_drag_helpers_stay_bounded() {
        assert_eq!(select_bite_target(None, None), None);
        assert_eq!(select_bite_target(Some(2.4), None), Some(BiteTargetChoice::Prop));
        assert_eq!(select_bite_target(None, Some(1.8)), Some(BiteTargetChoice::Npc));
        assert_eq!(select_bite_target(Some(3.1), Some(1.2)), Some(BiteTargetChoice::Npc));
        assert_eq!(select_bite_target(Some(1.0), Some(2.5)), Some(BiteTargetChoice::Prop));
        assert_eq!(select_bite_target(Some(2.0), Some(2.0)), Some(BiteTargetChoice::Npc));
        assert_eq!(select_bite_target(Some(f32::NAN), Some(1.5)), Some(BiteTargetChoice::Npc));

        assert!((drag_speed_multiplier(false, false) - 1.0).abs() < 1e-6);
        assert!((drag_speed_multiplier(true, false) - FERRET_DRAG_PERSON_SPEED_MULT).abs() < 1e-6);
        assert!((drag_speed_multiplier(true, true) - FERRET_DRAG_CHICKEN_SPEED_MULT).abs() < 1e-6);
        assert!(drag_speed_multiplier(true, true) > drag_speed_multiplier(true, false));

        // Live mouth socket within range gets forward lead and floor clearance clamp.
        let anchor =
            compute_mouth_drag_anchor([10.0, 2.0, 5.0], [0.0, 0.0, 1.0], Some([10.0, 2.1, 5.5]));
        assert!((anchor[0] - 10.0).abs() < 1e-4);
        assert!((anchor[1] - (2.0 + FERRET_BITE_ANCHOR_MIN_Y_OFFSET_M)).abs() < 1e-4);
        assert!((anchor[2] - (5.5 + FERRET_BITE_ANCHOR_LEAD_M)).abs() < 1e-4);

        // Stale far-away socket safely falls back to ferret pose.
        let fb =
            compute_mouth_drag_anchor([10.0, 2.0, 5.0], [1.0, 0.0, 0.0], Some([99.0, 2.5, 5.0]));
        assert!((fb[0] - (10.0 + FERRET_BITE_ANCHOR_FALLBACK_FWD_M)).abs() < 1e-4);
        assert!((fb[1] - (2.0 + FERRET_BITE_ANCHOR_FALLBACK_UP_M)).abs() < 1e-4);
    }
}
