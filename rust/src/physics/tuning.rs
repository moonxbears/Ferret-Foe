//! Pure-Rust canonical physics tuning profiles, tether spring solver, radial launch torque,
//! gag launch velocities, and ragdoll recovery/launch math.
//!
//! Zero Godot imports: all helpers operate on `[f32; 3]` vectors in SI units (meters, seconds,
//! kilograms, radians, m/s, N·m) and are unit-tested directly under `cargo test`.

use crate::world::builders::{GagKind, PropKind};
use std::f32::consts::{PI, TAU};

/// Fixed Jolt Physics simulation timestep matching Godot's `60 Hz` tick rate.
pub const FIXED_PHYSICS_DT_SECS: f32 = 1.0 / 60.0;

/// Physics collision layer bit for static world geometry (terrain, buildings, ramps, bridges).
pub const COLLISION_LAYER_WORLD: u32 = 1 << 0;
/// Physics collision layer bit for solid `AnimatableBody3D` vehicles.
pub const COLLISION_LAYER_VEHICLES: u32 = 1 << 1;
/// Physics collision layer bit for dynamic `RigidBody3D` chaos props.
pub const COLLISION_LAYER_PROPS: u32 = 1 << 2;
/// Collision mask assigned to dynamic chaos props and active NPC ragdolls.
pub const PROP_COLLISION_MASK: u32 =
    COLLISION_LAYER_WORLD | COLLISION_LAYER_VEHICLES | COLLISION_LAYER_PROPS;
/// Collision layer assigned to solid vehicles so world queries, props, NPCs, and bumpers hit them.
pub const VEHICLE_COLLISION_LAYER: u32 = COLLISION_LAYER_WORLD | COLLISION_LAYER_VEHICLES;
/// Collision mask assigned to solid vehicles for world and vehicle-to-vehicle interaction.
pub const VEHICLE_COLLISION_MASK: u32 = COLLISION_LAYER_WORLD | COLLISION_LAYER_VEHICLES;
/// Raycast mask used by vehicle bumper checks against static walls and other solid vehicles.
/// Intentionally excludes `COLLISION_LAYER_PROPS` so cars smash through light props instead of bouncing off them.
pub const VEHICLE_BUMPER_MASK: u32 = COLLISION_LAYER_WORLD | COLLISION_LAYER_VEHICLES;
/// Raycast mask used by vehicle downward surface probes against static world geometry.
pub const VEHICLE_SURFACE_MASK: u32 = COLLISION_LAYER_WORLD;
/// Raycast mask used by the spring-arm orbit camera against static world geometry.
pub const CAMERA_COLLISION_MASK: u32 = COLLISION_LAYER_WORLD;

/// Maximum linear speed clamp for chaos props after impulses or gag launches.
pub const PROP_MAX_SPEED_MPS: f32 = 42.0;
/// Maximum linear speed clamp for active ragdoll bodies.
pub const RAGDOLL_MAX_SPEED_MPS: f32 = 38.0;
/// Maximum angular speed clamp for active NPC ragdoll bodies (prevents Jolt solver blow-ups).
pub const NPC_RAGDOLL_MAX_ANGULAR_SPEED_RAD_S: f32 = 14.0;
/// Number of articulated `RigidBody3D` parts in a human NPC ragdoll
/// (`[pelvis, torso, head, arm_l, arm_r, leg_l, leg_r]`).
pub const NPC_RAGDOLL_BODY_COUNT: usize = 7;
/// Maximum linear speed clamp applied by the critically damped bite tether.
pub const TETHER_MAX_SPEED_MPS: f32 = 24.0;
/// Distance beyond which a grabbed prop tether snaps cleanly.
pub const TETHER_BREAK_DIST_M: f32 = 9.0;
/// Natural angular frequency (rad/s) for the exact critically damped bite tether spring.
pub const TETHER_OMEGA_RAD_PER_S: f32 = 12.0;
/// Per-tick angular velocity multiplier applied while holding a prop.
pub const TETHER_ANGULAR_DAMP_FACTOR: f32 = 0.82;

/// Maximum reach distance (meters) for biting a chaos prop.
pub const PROP_BITE_RADIUS_M: f32 = 3.6;
/// Maximum reach distance (meters) for biting a standing or ragdolled NPC.
pub const NPC_BITE_RADIUS_M: f32 = 3.2;
/// Gentle stumble launch speed (m/s) when biting a standing person into ragdoll so the jaw latches cleanly.
pub const NPC_BITE_TRIP_SPEED_MPS: f32 = 2.6;
/// Natural angular frequency (rad/s) for dragging an articulated NPC ragdoll from the ferret's jaws.
pub const RAGDOLL_DRAG_OMEGA_RAD_PER_S: f32 = 13.5;
/// Maximum linear drag speed (m/s) applied to the bitten ragdoll limb (prevents launching into orbit).
pub const RAGDOLL_DRAG_MAX_SPEED_MPS: f32 = 20.0;
/// Per-tick velocity delta clamp (m/s) on the grabbed ragdoll limb so Jolt joints never jitter or explode.
pub const RAGDOLL_DRAG_MAX_VEL_DELTA_MPS: f32 = 6.5;
/// Distance (meters) beyond which a dragged NPC tether snaps cleanly (e.g. snagged behind a wall).
pub const RAGDOLL_DRAG_BREAK_DIST_M: f32 = 7.5;
/// Per-tick angular velocity multiplier applied to the bitten ragdoll limb while dragging.
pub const RAGDOLL_DRAG_ANGULAR_DAMP: f32 = 0.80;
/// Ferret horizontal locomotion speed multiplier while dragging a human NPC.
pub const FERRET_DRAG_PERSON_SPEED_MULT: f32 = 0.68;
/// Ferret horizontal locomotion speed multiplier while dragging a light chicken NPC.
pub const FERRET_DRAG_CHICKEN_SPEED_MULT: f32 = 0.92;

/// Base throw speed (m/s) when yeeting a dragged NPC.
pub const NPC_THROW_BASE_SPEED_MPS: f32 = 16.0;
/// Attack power multiplier added to NPC throw speed.
pub const NPC_THROW_POWER_SCALE: f32 = 0.40;
/// Upward aim bias mixed into NPC throw direction.
pub const NPC_THROW_UP_BIAS: f32 = 0.35;
/// Fraction of the ferret's linear velocity inherited by a thrown NPC.
pub const NPC_THROW_FERRET_VEL_INHERIT: f32 = 0.45;

/// Minimum impulse falloff factor at the outer edge of a radial blast.
const RADIAL_MIN_FALLOFF: f32 = 0.25;
/// Upward lift bias mixed into radial launch directions.
const RADIAL_LIFT_BIAS: f32 = 0.72;
/// Mass clamp range used when scaling radial impulses.
const RADIAL_MASS_MIN_KG: f32 = 0.6;
const RADIAL_MASS_MAX_KG: f32 = 5.0;
/// Torque impulse multiplier for offset-derived radial tumble spin.
const RADIAL_SPIN_FACTOR: f32 = 1.65;
/// Maximum torque impulse magnitude applied during a radial launch.
pub const RADIAL_MAX_SPIN_TORQUE_NM: f32 = 18.0;

/// Base throw speed added along the ferret's aim direction before mass scaling.
pub const PROP_THROW_SPEED_BASE_MPS: f32 = 13.5;
/// Upward arc speed added when throwing a prop.
pub const PROP_THROW_LIFT_MPS: f32 = 3.8;
/// Fraction of the ferret's linear velocity inherited by a thrown prop.
pub const PROP_THROW_VELOCITY_INHERIT: f32 = 0.65;
/// Maximum linear speed allowed for a thrown prop.
pub const PROP_THROW_MAX_SPEED_MPS: f32 = 34.0;
/// Natural tumbling angular speed scale on prop throw.
pub const PROP_THROW_SPIN_RAD_PER_S: f32 = 7.5;

/// Shared `PhysicsMaterial` restitution for pooled 5-body NPC ragdoll rigs.
pub const RAGDOLL_BOUNCE: f32 = 0.28;
/// Shared `PhysicsMaterial` friction for pooled 5-body NPC ragdoll rigs.
pub const RAGDOLL_FRICTION: f32 = 0.52;
/// Linear damping on pooled NPC ragdoll bodies.
pub const RAGDOLL_LINEAR_DAMP: f32 = 0.18;
/// Angular damping on pooled NPC ragdoll bodies.
pub const RAGDOLL_ANGULAR_DAMP: f32 = 0.55;
/// Anatomical Y-axis twist limit (`±0.65 rad`) on all 4 ragdoll joints.
pub const RAGDOLL_JOINT_Y_LIMIT_RAD: f32 = 0.65;
/// Upward boost added to the ragdoll head on coordinated launch.
const RAGDOLL_HEAD_LIFT_MPS: f32 = 1.8;
/// Outward lateral flail velocity applied to ragdoll arms on launch.
const RAGDOLL_ARM_FLAIL_MPS: f32 = 1.6;
/// Gentle opposite lateral flail velocity applied to ragdoll legs on launch.
const RAGDOLL_LEG_FLAIL_MPS: f32 = 0.95;
/// Pelvis linear speed above which ragdoll upright recovery waits to land.
pub const RAGDOLL_RECOVERY_SPEED_MPS: f32 = 2.2;
/// Maximum extra delay beyond nominal ragdoll timer while waiting to settle.
pub const RAGDOLL_MAX_RECOVERY_HOLD_SECS: f32 = 2.5;
/// Maximum angular speed assigned to a ragdoll pelvis on launch.
const RAGDOLL_MAX_TUMBLE_RAD_PER_S: f32 = 10.5;

/// Cooldown before the same prop or ragdoll can be relaunched by a gag trigger.
pub const GAG_LAUNCH_COOLDOWN_SECS: f32 = 0.35;

/// Quantized `(bounce_bp, friction_bp)` cache key for shared `PhysicsMaterial` resources.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PropMaterialKey {
    pub bounce_bp: u16,
    pub friction_bp: u16,
}

/// Canonical per-`PropKind` surface and damping tuning profile.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PropPhysicsProfile {
    /// Restitution coefficient (`0.0..=1.0`).
    pub bounce: f32,
    /// Surface friction coefficient (`0.0..=1.0`).
    pub friction: f32,
    /// Linear aerodynamic damping multiplier.
    pub linear_damp: f32,
    /// Angular spin damping multiplier.
    pub angular_damp: f32,
    /// Enable continuous collision detection for small fast-moving props.
    pub use_ccd: bool,
}

impl PropPhysicsProfile {
    const fn new(
        bounce: f32,
        friction: f32,
        linear_damp: f32,
        angular_damp: f32,
        use_ccd: bool,
    ) -> Self {
        Self {
            bounce,
            friction,
            linear_damp,
            angular_damp,
            use_ccd,
        }
    }

    /// Basis-point key for deduplicating shared `PhysicsMaterial` instances.
    pub fn material_key(self) -> PropMaterialKey {
        PropMaterialKey {
            bounce_bp: (self.bounce.clamp(0.0, 1.0) * 1000.0).round() as u16,
            friction_bp: (self.friction.clamp(0.0, 1.0) * 1000.0).round() as u16,
        }
    }
}

/// Canonical surface, damping, and CCD profile for every `PropKind` variant.
pub fn prop_physics_profile(kind: PropKind) -> PropPhysicsProfile {
    match kind {
        // Bouncy balls & floaty orbs.
        PropKind::BeachBall => PropPhysicsProfile::new(0.84, 0.22, 0.62, 0.28, false),
        PropKind::SoccerBall => PropPhysicsProfile::new(0.78, 0.28, 0.18, 0.16, false),
        PropKind::GolfBall => PropPhysicsProfile::new(0.80, 0.24, 0.06, 0.12, true),
        PropKind::Balloon => PropPhysicsProfile::new(0.85, 0.22, 1.35, 0.45, false),
        PropKind::PlanetOrb => PropPhysicsProfile::new(0.68, 0.34, 0.12, 0.18, false),

        // Wheeled & low-friction gliding props.
        PropKind::ShoppingCart => PropPhysicsProfile::new(0.26, 0.12, 0.12, 0.26, false),
        PropKind::Skateboard => PropPhysicsProfile::new(0.32, 0.12, 0.08, 0.20, false),
        PropKind::Suitcase => PropPhysicsProfile::new(0.25, 0.18, 0.14, 0.28, false),
        PropKind::PieTray => PropPhysicsProfile::new(0.36, 0.20, 0.16, 0.24, false),
        PropKind::PizzaBox => PropPhysicsProfile::new(0.38, 0.22, 0.26, 0.22, false),

        // Lively tumbling light props (plus CCD on small fast Apple).
        PropKind::RedSoloCupProp => PropPhysicsProfile::new(0.50, 0.32, 0.22, 0.16, false),
        PropKind::CoffeeCup => PropPhysicsProfile::new(0.46, 0.35, 0.14, 0.18, false),
        PropKind::TrafficCone => PropPhysicsProfile::new(0.48, 0.36, 0.16, 0.20, false),
        PropKind::CanStack => PropPhysicsProfile::new(0.44, 0.38, 0.12, 0.18, false),
        PropKind::TrashCan => PropPhysicsProfile::new(0.36, 0.42, 0.12, 0.22, false),
        PropKind::PicnicBasket => PropPhysicsProfile::new(0.34, 0.44, 0.14, 0.22, false),
        PropKind::AppleBasket => PropPhysicsProfile::new(0.36, 0.42, 0.12, 0.22, false),
        PropKind::FloppyFish => PropPhysicsProfile::new(0.52, 0.26, 0.16, 0.14, false),
        PropKind::Pumpkin => PropPhysicsProfile::new(0.40, 0.44, 0.12, 0.20, false),
        PropKind::Instrument => PropPhysicsProfile::new(0.38, 0.38, 0.14, 0.22, false),
        PropKind::Painting => PropPhysicsProfile::new(0.34, 0.40, 0.18, 0.24, false),
        PropKind::ModelShip => PropPhysicsProfile::new(0.35, 0.38, 0.16, 0.22, false),
        PropKind::Apple => PropPhysicsProfile::new(0.48, 0.34, 0.10, 0.16, true),

        // Heavy weighty props with grounded friction and solid momentum.
        PropKind::MarbleBust => PropPhysicsProfile::new(0.18, 0.68, 0.14, 0.34, false),
        PropKind::Cannonball => PropPhysicsProfile::new(0.24, 0.52, 0.06, 0.18, true),
        PropKind::CiderBarrel => PropPhysicsProfile::new(0.22, 0.56, 0.12, 0.28, false),
        PropKind::Barrel => PropPhysicsProfile::new(0.24, 0.54, 0.12, 0.26, false),
        PropKind::HayBale => PropPhysicsProfile::new(0.20, 0.72, 0.18, 0.38, false),
        PropKind::LogBundle => PropPhysicsProfile::new(0.16, 0.70, 0.14, 0.36, false),
        PropKind::GlassCase => PropPhysicsProfile::new(0.18, 0.62, 0.14, 0.32, false),
        PropKind::GrillProp => PropPhysicsProfile::new(0.22, 0.58, 0.14, 0.30, false),
        PropKind::PottedPlant => PropPhysicsProfile::new(0.20, 0.64, 0.14, 0.32, false),
        PropKind::VelvetStanchion => PropPhysicsProfile::new(0.26, 0.50, 0.14, 0.28, false),
        PropKind::MilkCan => PropPhysicsProfile::new(0.32, 0.50, 0.12, 0.24, false),
        PropKind::SeafoodCrate => PropPhysicsProfile::new(0.22, 0.60, 0.14, 0.30, false),

        // Story Shinies (small hero keepsakes with CCD so they never tunnel through floors/vents).
        PropKind::StoryRustyLadle => PropPhysicsProfile::new(0.30, 0.44, 0.14, 0.20, true),
        PropKind::StoryCrackedTeacup => PropPhysicsProfile::new(0.22, 0.42, 0.14, 0.22, true),
        PropKind::StoryOldPhoto => PropPhysicsProfile::new(0.20, 0.48, 0.24, 0.28, true),
        PropKind::StoryGlowingTrophy => PropPhysicsProfile::new(0.36, 0.36, 0.12, 0.20, true),

        // Order/Madness overlay props (reuses Balloon for balloons).
        PropKind::PuddleCone => PropPhysicsProfile::new(0.48, 0.36, 0.16, 0.20, false),
        PropKind::ChecklistBoard => PropPhysicsProfile::new(0.28, 0.44, 0.18, 0.24, false),
        PropKind::PinkFlamingo => PropPhysicsProfile::new(0.44, 0.36, 0.16, 0.20, false),
        PropKind::BlankWhiteCube => PropPhysicsProfile::new(0.20, 0.56, 0.14, 0.30, false),
        PropKind::LawnChair => PropPhysicsProfile::new(0.26, 0.48, 0.16, 0.26, false),
        PropKind::PaperAirplane => PropPhysicsProfile::new(0.18, 0.32, 0.85, 0.42, false),
    }
}

/// Linear and angular impulses produced by a radial blast or ferret tackle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RadialLaunch {
    pub linear_impulse: [f32; 3],
    pub torque_impulse: [f32; 3],
}

/// Outcome of one critically damped bite-tether step.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TetherStep {
    /// Body stays tethered with this clamped target velocity (m/s).
    Held { velocity: [f32; 3] },
    /// Tether exceeded `TETHER_BREAK_DIST_M` or received non-finite input and snapped.
    Snapped,
}

#[inline]
fn len_sq(v: [f32; 3]) -> f32 {
    v[0] * v[0] + v[1] * v[1] + v[2] * v[2]
}

#[inline]
fn is_finite_vec3(v: [f32; 3]) -> bool {
    v[0].is_finite() && v[1].is_finite() && v[2].is_finite()
}

#[inline]
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[inline]
fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[inline]
fn scale(v: [f32; 3], s: f32) -> [f32; 3] {
    [v[0] * s, v[1] * s, v[2] * s]
}

#[inline]
fn normalize_or(v: [f32; 3], fallback: [f32; 3]) -> [f32; 3] {
    let lsq = len_sq(v);
    if lsq > 1e-6 && lsq.is_finite() {
        scale(v, lsq.sqrt().recip())
    } else {
        fallback
    }
}

/// Clamp a 3D vector's Euclidean magnitude to `max_len`, guarding non-finite inputs to zero.
pub fn clamp_vec3_len(v: [f32; 3], max_len: f32) -> [f32; 3] {
    if !is_finite_vec3(v) || !max_len.is_finite() || max_len <= 0.0 {
        return [0.0; 3];
    }
    let lsq = len_sq(v);
    let max_sq = max_len * max_len;
    if lsq > max_sq {
        scale(v, max_len / lsq.sqrt())
    } else {
        v
    }
}

/// Wrap any angle in radians into `(-PI, PI]` in O(1), sanitizing non-finite inputs to `0.0`.
///
/// Uses `rem_euclid(TAU)` prior to shifting so extreme finite inputs (`±1.0e12`, `±f32::MAX`)
/// never overflow `angle_rad + PI` or spin in a `while` loop.
#[inline]
pub fn wrap_angle_rad(angle_rad: f32) -> f32 {
    if !angle_rad.is_finite() {
        return 0.0;
    }
    let r = angle_rad.rem_euclid(TAU);
    let wrapped = if r > PI { r - TAU } else { r };
    if !wrapped.is_finite() {
        0.0
    } else if wrapped <= -PI {
        PI
    } else {
        wrapped
    }
}

/// Compute a radial launch impulse and natural offset-derived tumble torque for `body_pos`.
///
/// Returns `None` if `body_pos` lies outside `radius` or if inputs are invalid.
pub fn compute_radial_launch(
    center: [f32; 3],
    body_pos: [f32; 3],
    radius: f32,
    power: f32,
    mass_kg: f32,
) -> Option<RadialLaunch> {
    if !radius.is_finite() || radius <= 0.0 || !power.is_finite() {
        return None;
    }
    let diff = sub(body_pos, center);
    if !is_finite_vec3(diff) {
        return None;
    }
    let dist_sq = len_sq(diff);
    if dist_sq > radius * radius {
        return None;
    }

    let dist = dist_sq.sqrt();
    let falloff = (1.0 - dist / radius).max(RADIAL_MIN_FALLOFF);
    let radial_dir = if dist > 0.05 {
        scale(diff, dist.recip())
    } else {
        [0.0, 1.0, 0.0]
    };
    let impulse_dir = normalize_or(
        [radial_dir[0], radial_dir[1] + RADIAL_LIFT_BIAS, radial_dir[2]],
        [0.0, 1.0, 0.0],
    );
    let eff_mass = mass_kg.max(0.1).clamp(RADIAL_MASS_MIN_KG, RADIAL_MASS_MAX_KG);
    let linear_impulse = scale(impulse_dir, power * falloff * eff_mass);

    // Derive tumble torque from horizontal impact direction crossed with vertical + subtle offset yaw
    // so props launched from opposite sides flip naturally in opposite directions.
    let horiz = [diff[0], 0.0, diff[2]];
    let horiz_len = len_sq(horiz).sqrt();
    let torque_impulse = if horiz_len > 0.05 {
        let horiz_dir = scale(horiz, horiz_len.recip());
        let flip_axis = cross([0.0, 1.0, 0.0], horiz_dir);
        let yaw_twist = ((diff[0] - diff[2]) * 0.45 + diff[1] * 0.35).clamp(-0.65, 0.65);
        let torque_dir = normalize_or([flip_axis[0], yaw_twist, flip_axis[2]], flip_axis);
        let torque_mag = (power * falloff * RADIAL_SPIN_FACTOR * (eff_mass * 0.5).sqrt())
            .clamp(0.0, RADIAL_MAX_SPIN_TORQUE_NM);
        scale(torque_dir, torque_mag)
    } else {
        [0.0; 3]
    };

    Some(RadialLaunch {
        linear_impulse,
        torque_impulse,
    })
}

/// Exact analytical critically damped spring tether velocity step with stretch-break detection.
///
/// Zero overshoot and unconditionally stable for any non-negative `dt`.
pub fn compute_spring_tether_vel(
    body_pos: [f32; 3],
    body_vel: [f32; 3],
    anchor_pos: [f32; 3],
    dt: f32,
) -> TetherStep {
    if !is_finite_vec3(body_pos) || !is_finite_vec3(body_vel) || !is_finite_vec3(anchor_pos) {
        return TetherStep::Snapped;
    }
    let x0 = sub(body_pos, anchor_pos);
    if len_sq(x0) > TETHER_BREAK_DIST_M * TETHER_BREAK_DIST_M {
        return TetherStep::Snapped;
    }

    let safe_dt = dt.clamp(0.0, 0.1);
    let omega = TETHER_OMEGA_RAD_PER_S;
    let exp_term = (-omega * safe_dt).exp();
    let term = add(body_vel, scale(x0, omega));
    let next_vel = scale(sub(body_vel, scale(term, omega * safe_dt)), exp_term);
    TetherStep::Held {
        velocity: clamp_vec3_len(next_vel, TETHER_MAX_SPEED_MPS),
    }
}

/// Exact analytical critically damped moving-anchor drag step for a bitten NPC ragdoll limb.
///
/// Operates in the anchor's moving reference frame (`anchor_vel`) so dragging a person while
/// walking or sprinting keeps the bitten limb clamped cleanly at the ferret's snout without
/// rubber-band lag, while clamping per-tick velocity delta (`RAGDOLL_DRAG_MAX_VEL_DELTA_MPS`)
/// and peak drag speed (`RAGDOLL_DRAG_MAX_SPEED_MPS`) so Jolt joints never jitter or explode.
pub fn compute_ragdoll_drag_vel(
    part_pos: [f32; 3],
    part_vel: [f32; 3],
    anchor_pos: [f32; 3],
    anchor_vel: [f32; 3],
    dt: f32,
) -> TetherStep {
    if !is_finite_vec3(part_pos)
        || !is_finite_vec3(part_vel)
        || !is_finite_vec3(anchor_pos)
        || !is_finite_vec3(anchor_vel)
        || !dt.is_finite()
    {
        return TetherStep::Snapped;
    }
    let x0 = sub(part_pos, anchor_pos);
    if len_sq(x0) > RAGDOLL_DRAG_BREAK_DIST_M * RAGDOLL_DRAG_BREAK_DIST_M {
        return TetherStep::Snapped;
    }

    let safe_dt = dt.clamp(0.0, 0.1);
    let safe_anchor_vel = clamp_vec3_len(anchor_vel, RAGDOLL_DRAG_MAX_SPEED_MPS);
    let v0 = sub(part_vel, safe_anchor_vel);
    let omega = RAGDOLL_DRAG_OMEGA_RAD_PER_S;
    let exp_term = (-omega * safe_dt).exp();
    let term = add(v0, scale(x0, omega));
    let v_rel_next = scale(sub(v0, scale(term, omega * safe_dt)), exp_term);
    let desired_vel = add(safe_anchor_vel, v_rel_next);

    let dv = clamp_vec3_len(sub(desired_vel, part_vel), RAGDOLL_DRAG_MAX_VEL_DELTA_MPS);
    let next_vel = clamp_vec3_len(add(part_vel, dv), RAGDOLL_DRAG_MAX_SPEED_MPS);
    TetherStep::Held { velocity: next_vel }
}

/// Compute clamped throw velocity for yeeting a dragged NPC along `aim_dir` with ferret momentum.
pub fn compute_npc_throw_vel(
    ferret_vel: [f32; 3],
    aim_dir: [f32; 3],
    attack_power: f32,
) -> [f32; 3] {
    let fwd = normalize_or(aim_dir, [0.0, 0.0, -1.0]);
    let launch_dir = normalize_or([fwd[0], fwd[1] + NPC_THROW_UP_BIAS, fwd[2]], [0.0, 1.0, 0.0]);
    let safe_power = if attack_power.is_finite() {
        attack_power.max(0.0)
    } else {
        0.0
    };
    let launch_speed = NPC_THROW_BASE_SPEED_MPS + safe_power * NPC_THROW_POWER_SCALE;
    let safe_ferret_vel = if is_finite_vec3(ferret_vel) {
        ferret_vel
    } else {
        [0.0; 3]
    };
    let raw = add(
        scale(launch_dir, launch_speed),
        scale(safe_ferret_vel, NPC_THROW_FERRET_VEL_INHERIT),
    );
    clamp_vec3_len(raw, RAGDOLL_MAX_SPEED_MPS)
}

/// Weight-aware prop throw velocity inheriting the ferret's momentum and clamped to max speed.
pub fn compute_prop_throw_vel(
    ferret_vel: [f32; 3],
    aim_dir: [f32; 3],
    mass_kg: f32,
    power: f32,
) -> [f32; 3] {
    let dir = normalize_or(aim_dir, [0.0, 0.0, -1.0]);
    let safe_mass = if mass_kg.is_finite() {
        mass_kg.max(0.25)
    } else {
        1.0
    };
    let safe_power = if power.is_finite() {
        power.clamp(0.0, 20.0)
    } else {
        1.0
    };
    let safe_ferret_vel = if is_finite_vec3(ferret_vel) {
        clamp_vec3_len(ferret_vel, PROP_THROW_MAX_SPEED_MPS)
    } else {
        [0.0; 3]
    };
    let mass_scale = (2.2 / safe_mass.max(0.8)).powf(0.32).clamp(0.55, 1.35);
    let launch_speed = (PROP_THROW_SPEED_BASE_MPS * safe_power) * mass_scale;
    let raw = [
        safe_ferret_vel[0] * PROP_THROW_VELOCITY_INHERIT + dir[0] * launch_speed,
        safe_ferret_vel[1] * PROP_THROW_VELOCITY_INHERIT
            + dir[1] * launch_speed
            + PROP_THROW_LIFT_MPS * mass_scale,
        safe_ferret_vel[2] * PROP_THROW_VELOCITY_INHERIT + dir[2] * launch_speed,
    ];
    clamp_vec3_len(raw, PROP_THROW_MAX_SPEED_MPS)
}

/// Natural throw spin axis and angular velocity perpendicular to `aim_dir`.
pub fn compute_prop_throw_spin(aim_dir: [f32; 3], mass_kg: f32) -> [f32; 3] {
    let dir = normalize_or(aim_dir, [0.0, 0.0, -1.0]);
    let axis = normalize_or(cross([0.0, 1.0, 0.0], dir), [1.0, 0.0, 0.0]);
    let safe_mass = if mass_kg.is_finite() {
        mass_kg.max(0.4)
    } else {
        1.0
    };
    let inv_weight = (2.0 / safe_mass).sqrt().clamp(0.5, 1.35);
    scale(axis, PROP_THROW_SPIN_RAD_PER_S * inv_weight)
}

/// Coordinated initial velocities across all 7 human ragdoll bodies
/// (`[pelvis, torso, head, arm_l, arm_r, leg_l, leg_r]`) plus hit-direction-derived pelvis tumble
/// angular velocity so joints never yank on frame 1.
pub fn compute_ragdoll_part_velocities(
    kick_vel: [f32; 3],
    hit_dir: [f32; 3],
) -> ([[f32; 3]; NPC_RAGDOLL_BODY_COUNT], [f32; 3]) {
    let base = clamp_vec3_len(kick_vel, RAGDOLL_MAX_SPEED_MPS);
    let dir = normalize_or(hit_dir, normalize_or(base, [0.0, 0.0, -1.0]));
    let horiz = normalize_or([dir[0], 0.0, dir[2]], [0.0, 0.0, -1.0]);
    let right = normalize_or(cross(horiz, [0.0, 1.0, 0.0]), [1.0, 0.0, 0.0]);

    let pelvis = clamp_vec3_len(scale(base, 0.92), RAGDOLL_MAX_SPEED_MPS);
    let torso = base;
    let head = clamp_vec3_len(
        add(scale(base, 1.05), [0.0, RAGDOLL_HEAD_LIFT_MPS, 0.0]),
        RAGDOLL_MAX_SPEED_MPS,
    );
    let arm_l = clamp_vec3_len(
        add(scale(base, 0.96), scale(right, -RAGDOLL_ARM_FLAIL_MPS)),
        RAGDOLL_MAX_SPEED_MPS,
    );
    let arm_r = clamp_vec3_len(
        add(scale(base, 0.96), scale(right, RAGDOLL_ARM_FLAIL_MPS)),
        RAGDOLL_MAX_SPEED_MPS,
    );
    let leg_l = clamp_vec3_len(
        add(scale(base, 0.88), scale(right, -RAGDOLL_LEG_FLAIL_MPS)),
        RAGDOLL_MAX_SPEED_MPS,
    );
    let leg_r = clamp_vec3_len(
        add(scale(base, 0.88), scale(right, RAGDOLL_LEG_FLAIL_MPS)),
        RAGDOLL_MAX_SPEED_MPS,
    );

    let speed = len_sq(base).sqrt();
    let spin_mag = (speed * 0.45).clamp(0.0, RAGDOLL_MAX_TUMBLE_RAD_PER_S);
    let flip_axis = cross([0.0, 1.0, 0.0], horiz);
    let yaw_wobble = (horiz[0] - horiz[2]) * 0.35;
    let spin_dir = normalize_or([flip_axis[0], yaw_wobble, flip_axis[2]], [1.0, 0.0, 0.0]);
    let pelvis_ang_vel = scale(spin_dir, spin_mag);

    ([pelvis, torso, head, arm_l, arm_r, leg_l, leg_r], pelvis_ang_vel)
}

/// Smart recovery gate: holds upright recovery while airborne/sliding up to `2.5 s` extra.
pub fn should_ragdoll_recover(timer_secs: f32, pelvis_speed_mps: f32) -> bool {
    if timer_secs > 0.0 {
        return false;
    }
    if timer_secs <= -RAGDOLL_MAX_RECOVERY_HOLD_SECS {
        return true;
    }
    pelvis_speed_mps.is_finite() && pelvis_speed_mps <= RAGDOLL_RECOVERY_SPEED_MPS
}

/// Launch velocity for a prop or active ragdoll entering a `Trampoline`, `Geyser`, or `PinballBumper`.
pub fn compute_gag_launch_vel(
    kind: GagKind,
    gag_pos: [f32; 3],
    gag_dir: [f32; 3],
    gag_power: f32,
    body_pos: [f32; 3],
    max_speed: f32,
) -> Option<[f32; 3]> {
    let raw = match kind {
        GagKind::PinballBumper => {
            let diff = sub(body_pos, gag_pos);
            let horiz = normalize_or(
                [diff[0], 0.0, diff[2]],
                normalize_or([gag_dir[0], 0.0, gag_dir[2]], [1.0, 0.0, 0.0]),
            );
            add(scale(horiz, gag_power), [0.0, gag_power * 0.55, 0.0])
        }
        GagKind::Trampoline | GagKind::Geyser => {
            let dir = normalize_or(gag_dir, [0.0, 1.0, 0.0]);
            add(scale(dir, gag_power), [0.0, gag_power * 0.45, 0.0])
        }
        GagKind::SonicAmp
        | GagKind::Cannon
        | GagKind::FireAlarm
        | GagKind::AquariumValve
        | GagKind::BellShockwave => return None,
    };
    Some(clamp_vec3_len(raw, max_speed))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics::props::ALL_PROP_KINDS;

    #[test]
    fn all_prop_profiles_stay_within_tier_bounds() {
        for kind in ALL_PROP_KINDS {
            let p = prop_physics_profile(kind);
            assert!(
                (0.0..=1.0).contains(&p.bounce) && (0.0..=1.0).contains(&p.friction),
                "out-of-range material on {kind:?}: {p:?}"
            );
            assert!(p.linear_damp >= 0.0 && p.angular_damp >= 0.0);
        }

        // Bouncy balls.
        for kind in [
            PropKind::BeachBall,
            PropKind::SoccerBall,
            PropKind::GolfBall,
            PropKind::Balloon,
            PropKind::PlanetOrb,
        ] {
            let p = prop_physics_profile(kind);
            assert!((0.68..=0.85).contains(&p.bounce), "{kind:?} bounce={}", p.bounce);
            assert!((0.22..=0.35).contains(&p.friction), "{kind:?} friction={}", p.friction);
        }
        assert!(prop_physics_profile(PropKind::Balloon).linear_damp > 1.0);
        assert!(prop_physics_profile(PropKind::BeachBall).linear_damp > 0.5);

        // CCD enabled on small fast balls.
        for kind in [PropKind::GolfBall, PropKind::Apple, PropKind::Cannonball] {
            assert!(prop_physics_profile(kind).use_ccd, "{kind:?} should use CCD");
        }

        // Wheeled / gliding props.
        for kind in [
            PropKind::ShoppingCart,
            PropKind::Skateboard,
            PropKind::Suitcase,
            PropKind::PieTray,
            PropKind::PizzaBox,
        ] {
            let p = prop_physics_profile(kind);
            assert!((0.12..=0.22).contains(&p.friction), "{kind:?} friction={}", p.friction);
            assert!((0.25..=0.38).contains(&p.bounce), "{kind:?} bounce={}", p.bounce);
        }

        // Heavy weighty props.
        for kind in [
            PropKind::MarbleBust,
            PropKind::Cannonball,
            PropKind::CiderBarrel,
            PropKind::Barrel,
            PropKind::HayBale,
            PropKind::LogBundle,
            PropKind::GlassCase,
            PropKind::GrillProp,
            PropKind::PottedPlant,
            PropKind::VelvetStanchion,
            PropKind::MilkCan,
            PropKind::SeafoodCrate,
        ] {
            let p = prop_physics_profile(kind);
            assert!((0.50..=0.72).contains(&p.friction), "{kind:?} friction={}", p.friction);
            assert!((0.16..=0.32).contains(&p.bounce), "{kind:?} bounce={}", p.bounce);
        }
    }

    #[test]
    fn clamp_vec3_len_preserves_short_and_sanitizes_nan() {
        let short = [3.0, 4.0, 0.0];
        assert_eq!(clamp_vec3_len(short, 10.0), short);
        let long = clamp_vec3_len([30.0, 40.0, 0.0], 10.0);
        let mag = len_sq(long).sqrt();
        assert!((mag - 10.0).abs() < 1e-4);
        assert_eq!(clamp_vec3_len([f32::NAN, 1.0, 0.0], 5.0), [0.0; 3]);
        assert_eq!(clamp_vec3_len([1.0, 2.0, 3.0], -1.0), [0.0; 3]);
    }

    #[test]
    fn wrap_angle_rad_handles_non_finite_extreme_and_boundary_inputs() {
        assert_eq!(wrap_angle_rad(f32::NAN), 0.0);
        assert_eq!(wrap_angle_rad(f32::INFINITY), 0.0);
        assert_eq!(wrap_angle_rad(f32::NEG_INFINITY), 0.0);

        for extreme in [1.0e12_f32, -1.0e12_f32, f32::MAX, f32::MIN] {
            let w = wrap_angle_rad(extreme);
            assert!(
                w.is_finite() && w > -PI && w <= PI,
                "extreme wrap_angle_rad({extreme}) = {w} out of (-PI, PI]"
            );
        }

        assert!((wrap_angle_rad(3.5 * PI) + 0.5 * PI).abs() < 1.0e-4);
        assert!((wrap_angle_rad(-3.5 * PI) - 0.5 * PI).abs() < 1.0e-4);
        assert!((wrap_angle_rad(PI) - PI).abs() < 1.0e-6);
        assert!((wrap_angle_rad(-PI) - PI).abs() < 1.0e-6);
        assert_eq!(wrap_angle_rad(0.0), 0.0);
        let tiny_neg = wrap_angle_rad(-1.0e-20);
        assert!(tiny_neg.is_finite() && tiny_neg > -PI && tiny_neg <= PI);
    }

    #[test]
    fn radial_launch_torque_depends_on_hit_offset() {
        assert!(compute_radial_launch([0.0; 3], [10.0, 0.0, 0.0], 5.0, 12.0, 2.0).is_none());
        let left = compute_radial_launch([0.0; 3], [-2.0, 0.0, 0.0], 6.0, 12.0, 2.0).unwrap();
        let right = compute_radial_launch([0.0; 3], [2.0, 0.0, 0.0], 6.0, 12.0, 2.0).unwrap();
        // Horizontal impulses and flip torques mirror across center.
        assert!(left.linear_impulse[0] < 0.0 && right.linear_impulse[0] > 0.0);
        assert!(left.torque_impulse[2] * right.torque_impulse[2] < 0.0);
        assert!(len_sq(left.torque_impulse).sqrt() <= RADIAL_MAX_SPIN_TORQUE_NM + 1e-4);
        assert!(len_sq(right.torque_impulse).sqrt() <= RADIAL_MAX_SPIN_TORQUE_NM + 1e-4);
    }

    #[test]
    fn spring_tether_is_critically_damped_clamped_and_snaps() {
        // Equilibrium produces zero velocity.
        let eq = compute_spring_tether_vel([1.0, 2.0, 3.0], [0.0; 3], [1.0, 2.0, 3.0], 1.0 / 60.0);
        assert_eq!(eq, TetherStep::Held { velocity: [0.0; 3] });

        // Stretch beyond 9.0 m snaps cleanly.
        let snapped = compute_spring_tether_vel([0.0; 3], [0.0; 3], [9.1, 0.0, 0.0], 1.0 / 60.0);
        assert_eq!(snapped, TetherStep::Snapped);

        // Large lag within break distance clamps strictly to <= 24 m/s.
        let far = compute_spring_tether_vel([0.0; 3], [30.0, 0.0, 0.0], [8.5, 0.0, 0.0], 1.0 / 60.0);
        if let TetherStep::Held { velocity } = far {
            assert!(len_sq(velocity).sqrt() <= TETHER_MAX_SPEED_MPS + 1e-4);
        } else {
            panic!("expected Held inside break distance");
        }

        // Simulate 120 ticks of 1D approach — must converge monotonically with zero overshoot.
        let mut pos = [0.0, 0.0, 0.0];
        let mut vel = [0.0, 0.0, 0.0];
        let anchor = [4.0, 0.0, 0.0];
        let dt = 1.0 / 60.0;
        for _ in 0..120 {
            let TetherStep::Held { velocity } = compute_spring_tether_vel(pos, vel, anchor, dt)
            else {
                panic!("tether unexpectedly snapped");
            };
            vel = velocity;
            pos[0] += vel[0] * dt;
            assert!(pos[0] <= anchor[0] + 1e-3, "overshot anchor: {}", pos[0]);
        }
        assert!((pos[0] - anchor[0]).abs() < 0.05);
    }

    #[test]
    fn throw_vel_scales_by_mass_and_clamps() {
        let light = compute_prop_throw_vel([2.0, 0.0, 0.0], [1.0, 0.0, 0.0], 0.6, 1.0);
        let heavy = compute_prop_throw_vel([2.0, 0.0, 0.0], [1.0, 0.0, 0.0], 14.0, 1.0);
        assert!(len_sq(light) > len_sq(heavy));
        let extreme = compute_prop_throw_vel([30.0, 0.0, 0.0], [1.0, 0.0, 0.0], 0.4, 5.0);
        assert!(len_sq(extreme).sqrt() <= PROP_THROW_MAX_SPEED_MPS + 1e-4);
    }

    #[test]
    fn ragdoll_drag_tracks_moving_anchor_clamps_delta_and_snaps() {
        let dt = FIXED_PHYSICS_DT_SECS;

        // Zero lag with matching moving velocity maintains velocity smoothly.
        let steady = compute_ragdoll_drag_vel(
            [1.0, 0.5, 0.0],
            [8.0, 0.0, 0.0],
            [1.0, 0.5, 0.0],
            [8.0, 0.0, 0.0],
            dt,
        );
        assert_eq!(steady, TetherStep::Held { velocity: [8.0, 0.0, 0.0] });

        // Stretch past break distance snaps cleanly; non-finite input snaps cleanly.
        assert_eq!(
            compute_ragdoll_drag_vel(
                [0.0; 3],
                [0.0; 3],
                [RAGDOLL_DRAG_BREAK_DIST_M + 0.2, 0.0, 0.0],
                [0.0; 3],
                dt,
            ),
            TetherStep::Snapped
        );
        assert_eq!(
            compute_ragdoll_drag_vel([f32::NAN, 0.0, 0.0], [0.0; 3], [0.0; 3], [0.0; 3], dt),
            TetherStep::Snapped
        );

        // Large lag clamps per-tick velocity delta so Jolt joints never spike.
        let TetherStep::Held { velocity: step_v } = compute_ragdoll_drag_vel(
            [0.0; 3],
            [0.0; 3],
            [6.0, 0.0, 0.0],
            [12.0, 0.0, 0.0],
            dt,
        ) else {
            panic!("expected Held inside break distance");
        };
        assert!(len_sq(step_v).sqrt() <= RAGDOLL_DRAG_MAX_VEL_DELTA_MPS + 1e-4);
        assert!(step_v[0] > 0.0);

        // Simulate 120 ticks dragging behind a moving ferret (9.0 m/s): converges tight to anchor!
        let mut part_pos = [0.0, 0.3, 0.0];
        let mut part_vel = [0.0, 0.0, 0.0];
        let mut anchor_pos = [0.8, 0.4, 0.0];
        let anchor_vel = [9.0, 0.0, 0.0];
        for _ in 0..120 {
            let TetherStep::Held { velocity } =
                compute_ragdoll_drag_vel(part_pos, part_vel, anchor_pos, anchor_vel, dt)
            else {
                panic!("moving drag unexpectedly snapped");
            };
            assert!(len_sq(velocity).sqrt() <= RAGDOLL_DRAG_MAX_SPEED_MPS + 1e-4);
            part_vel = velocity;
            part_pos = add(part_pos, scale(part_vel, dt));
            anchor_pos[0] += anchor_vel[0] * dt;
        }
        assert!(
            len_sq(sub(anchor_pos, part_pos)).sqrt() < 0.10,
            "dragged limb failed to track moving ferret snout: pos={part_pos:?} anchor={anchor_pos:?}"
        );
    }

    #[test]
    fn npc_throw_vel_inherits_momentum_and_clamps() {
        let normal = compute_npc_throw_vel([4.0, 0.0, 0.0], [1.0, 0.0, 0.0], 16.0);
        assert!(normal[0] > 16.0 && normal[1] > 4.0);
        assert!(len_sq(normal).sqrt() <= RAGDOLL_MAX_SPEED_MPS + 1e-4);

        let extreme = compute_npc_throw_vel([40.0, 0.0, 0.0], [1.0, 0.0, 0.0], 200.0);
        assert!(len_sq(extreme).sqrt() <= RAGDOLL_MAX_SPEED_MPS + 1e-4);
    }

    #[test]
    fn ragdoll_part_velocities_coordinate_and_clamp() {
        let (vels, ang) = compute_ragdoll_part_velocities([10.0, 5.0, 0.0], [1.0, 0.0, 0.0]);
        assert_eq!(vels.len(), NPC_RAGDOLL_BODY_COUNT);
        // Pelvis 92%, torso 100%, head 105% + lift, arms 96% + opposite flail, legs 88% + opposite flail.
        assert!((vels[0][0] - 9.2).abs() < 1e-4);
        assert!((vels[1][0] - 10.0).abs() < 1e-4);
        assert!((vels[2][0] - 10.5).abs() < 1e-4);
        assert!(vels[2][1] > vels[1][1] + 1.5);
        assert!(vels[3][2] * vels[4][2] < 0.0);
        assert!((vels[5][0] - 8.8).abs() < 1e-4);
        assert!((vels[6][0] - 8.8).abs() < 1e-4);
        assert!(vels[5][2] * vels[6][2] < 0.0);
        assert!(len_sq(ang).sqrt() > 0.1);

        let (clamped, _) = compute_ragdoll_part_velocities([100.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
        for v in clamped {
            assert!(len_sq(v).sqrt() <= RAGDOLL_MAX_SPEED_MPS + 1e-4);
        }
    }

    #[test]
    fn smart_ragdoll_recovery_holds_while_airborne_up_to_cap() {
        assert!(!should_ragdoll_recover(0.5, 0.0));
        assert!(!should_ragdoll_recover(-0.5, 6.0));
        assert!(should_ragdoll_recover(-0.1, 1.5));
        assert!(should_ragdoll_recover(-RAGDOLL_MAX_RECOVERY_HOLD_SECS, 15.0));
    }

    #[test]
    fn gag_launch_handles_trampoline_geyser_and_bumper() {
        let tr = compute_gag_launch_vel(
            GagKind::Trampoline,
            [0.0; 3],
            [0.0, 1.0, 0.0],
            20.0,
            [0.0, 0.5, 0.0],
            PROP_MAX_SPEED_MPS,
        )
        .unwrap();
        assert!(tr[1] > 20.0);
        let bmp = compute_gag_launch_vel(
            GagKind::PinballBumper,
            [0.0; 3],
            [0.0, 1.0, 0.0],
            16.0,
            [2.0, 0.0, 0.0],
            PROP_MAX_SPEED_MPS,
        )
        .unwrap();
        assert!(bmp[0] > 10.0 && bmp[1] > 5.0);
        assert!(
            compute_gag_launch_vel(
                GagKind::FireAlarm,
                [0.0; 3],
                [0.0, 1.0, 0.0],
                16.0,
                [0.0; 3],
                PROP_MAX_SPEED_MPS,
            )
            .is_none()
        );
    }

    #[test]
    fn prop_throw_helpers_sanitize_non_finite_ferret_vel_power_and_mass() {
        let v = compute_prop_throw_vel([f32::NAN, 0.0, 0.0], [0.0, 0.0, 1.0], 2.0, f32::NAN);
        assert!(v[0].is_finite() && v[1].is_finite() && v[2].is_finite());
        assert!(v[2] > 5.0, "NaN ferret_vel must not zero out prop throw along aim_dir: {v:?}");

        let v_bad_mass = compute_prop_throw_vel([2.0, 0.0, 0.0], [0.0, 0.0, 1.0], f32::NAN, 1.2);
        assert!(v_bad_mass.iter().all(|c| c.is_finite()) && v_bad_mass[2] > 5.0);

        let spin = compute_prop_throw_spin([0.0, 0.0, 1.0], f32::NAN);
        assert!(spin.iter().all(|c| c.is_finite()));
    }
}
