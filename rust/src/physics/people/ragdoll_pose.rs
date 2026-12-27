//! Pure-Rust (Godot-free) 7-body human ragdoll rig specification and real-time Jolt-to-`Skeleton3D`
//! pose mapper for Frizzy Foe's 30 stylized islander characters.
//!
//! # Purpose & Invariants
//! - **Zero visual spheres**: Ragdoll `RigidBody3D`s are pure invisible physics collision proxies
//!   that drive each character's real 13-bone GPU-skinned `Skeleton3D` via relative joint rotations.
//! - **Coordinate convention (Godot right-handed, matching `skeleton.rs` & `animation.rs`)**:
//!   `+Y` up, `+Z` character forward, `+X` character LEFT (`-X` character RIGHT).
//! - **Zero self-overlap at spawn**: Every non-jointed body pair maintains positive capsule/sphere
//!   separation at rest so Jolt never injects frame-0 depenetration pops.
//! - **Anti-collapse anatomical envelopes**: Joint limits and quaternion angle clamps prevent the
//!   ragdoll spine, neck, arms, or legs from folding/curling into a ball, and knees (`ShinL`/`ShinR`)
//!   only flex backward (`+X` pitch `>= 0`).

use crate::physics::people::animation::{
    ArmAnimMode, PersonAnimProfile, PersonPose, QUAT_IDENTITY,
};
use crate::physics::people::skeleton::{PERSON_BONE_COUNT, PersonBone, PersonSkeletonSpec};
use crate::physics::tuning::RAGDOLL_JOINT_Y_LIMIT_RAD;
use std::f32::consts::PI;

/// Number of articulated physics bodies in a human ragdoll proxy rig.
pub const HUMAN_RAGDOLL_PART_COUNT: usize = 7;

/// Number of `Generic6DofJoint3D` constraints joining the 7 human ragdoll bodies.
pub const HUMAN_RAGDOLL_JOINT_COUNT: usize = 6;

/// Minimum spawn pelvis height (meters) ensuring leg capsules (`bottom = -0.31 m`) start clear of ground.
pub const HUMAN_RAGDOLL_MIN_SPAWN_PELVIS_Y_M: f32 = 0.32;

/// Single-body collision sphere radius (meters) for ragdolled chickens.
pub const CHICKEN_RAGDOLL_RADIUS_M: f32 = 0.22;

/// Mass (kg) of a ragdolled chicken body.
pub const CHICKEN_RAGDOLL_MASS_KG: f32 = 1.4;

/// Diagonal inertia tensor (kg·m²) floor for ragdolled chickens (prevents floor-graze spin spikes).
pub const CHICKEN_RAGDOLL_INERTIA_KG_M2: [f32; 3] = [0.10, 0.10, 0.10];

/// Local Y offset (meters) centering the grounded `chicken_mesh` (`Y = 0..0.78`) onto its physics sphere.
pub const CHICKEN_MESH_OFFSET_Y_M: f32 = -0.32;

/// Limb surface restitution (low so arms/legs thud and sprawl naturally instead of whipping off floors).
pub const HUMAN_RAGDOLL_LIMB_BOUNCE: f32 = 0.12;

/// Limb surface friction (allows shoes/limbs to slide cleanly on high-speed impact and during drag).
pub const HUMAN_RAGDOLL_LIMB_FRICTION: f32 = 0.24;

/// Minimum diagonal inertia floor (kg·m²) preventing capsule impact spin spikes in Jolt.
pub const HUMAN_RAGDOLL_MIN_INERTIA_KG_M2: f32 = 0.14;

// Anatomical pose angle clamps (radians) applied when projecting Jolt body rotations onto Skeleton3D.
const MAX_SPINE_TOTAL_ANGLE_RAD: f32 = 0.82;
const MAX_NECK_TOTAL_ANGLE_RAD: f32 = 0.92;
const MAX_SHOULDER_ANGLE_RAD: f32 = 1.50;
const MAX_HIP_ANGLE_RAD: f32 = 1.25;

// Soft ragdoll knee & elbow bend bounds (radians).
const RAGDOLL_KNEE_MIN_FLEX_RAD: f32 = 0.14;
const RAGDOLL_KNEE_MAX_FLEX_RAD: f32 = 0.88;
const RAGDOLL_ELBOW_BASE_FLEX_RAD: f32 = -0.24;
const RAGDOLL_ELBOW_SPEED_FLEX_RAD: f32 = -0.26;
const RAGDOLL_ELBOW_HUG_FLEX_RAD: f32 = -0.06;

/// Canonical indices of the 7 articulated physics bodies in a human ragdoll rig.
#[repr(usize)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HumanRagdollPart {
    Pelvis = 0,
    Torso = 1,
    Head = 2,
    ArmL = 3,
    ArmR = 4,
    LegL = 5,
    LegR = 6,
}

impl HumanRagdollPart {
    /// All 7 parts in canonical array order (`0..7`).
    pub const ALL: [Self; HUMAN_RAGDOLL_PART_COUNT] = [
        Self::Pelvis,
        Self::Torso,
        Self::Head,
        Self::ArmL,
        Self::ArmR,
        Self::LegL,
        Self::LegR,
    ];

    /// Zero-based index into `NpcRagdoll::bodies`.
    #[inline]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// True if this part is an extremity (`Head`, `ArmL/R`, `LegL/R`) rather than core (`Pelvis`/`Torso`).
    #[inline]
    pub const fn is_extremity(self) -> bool {
        !matches!(self, Self::Pelvis | Self::Torso)
    }
}

/// Pure-Rust collider primitive specification for a ragdoll rigid body.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RagdollColliderShape {
    Sphere { radius_m: f32 },
    Capsule { radius_m: f32, height_m: f32 },
}

/// Pure-Rust descriptor for one body in the 7-body human ragdoll proxy rig.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HumanRagdollPartSpec {
    pub part: HumanRagdollPart,
    pub name: &'static str,
    /// Position in ragdoll root local space (meters, relative to Pelvis center `[0, 0, 0]`).
    pub local_offset_m: [f32; 3],
    pub shape: RagdollColliderShape,
    pub mass_kg: f32,
    /// Explicit local diagonal inertia tensor (kg·m²) preventing thin-limb axial spin spikes in Jolt.
    pub inertia_kg_m2: [f32; 3],
    /// Multiplier applied to `RAGDOLL_ANGULAR_DAMP` (higher on extremities for smooth limb settle).
    pub angular_damp_mult: f32,
}

/// Pure-Rust descriptor for one `Generic6DofJoint3D` constraint in the human ragdoll rig.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HumanRagdollJointSpec {
    pub name: &'static str,
    pub parent: HumanRagdollPart,
    pub child: HumanRagdollPart,
    /// Anchor position in ragdoll root local space (meters).
    pub anchor_local_m: [f32; 3],
    /// Lower angular limits `[x, y, z]` in radians (`<= 0.0`).
    pub ang_lower_rad: [f32; 3],
    /// Upper angular limits `[x, y, z]` in radians (`>= 0.0`).
    pub ang_upper_rad: [f32; 3],
}

/// Canonical 7-body human ragdoll layout (`+X` = Left, `-X` = Right, `+Y` = Up, `+Z` = Forward).
///
/// Masses stay within a `< 3.1:1` parent-to-child ratio for rock-solid Jolt joint convergence
/// even when dragging by an ankle, wrist, or head.
pub const HUMAN_RAGDOLL_PARTS: [HumanRagdollPartSpec; HUMAN_RAGDOLL_PART_COUNT] = [
    HumanRagdollPartSpec {
        part: HumanRagdollPart::Pelvis,
        name: "Pelvis",
        local_offset_m: [0.0, 0.0, 0.0],
        shape: RagdollColliderShape::Sphere { radius_m: 0.18 },
        mass_kg: 2.4,
        inertia_kg_m2: [0.22, 0.22, 0.22],
        angular_damp_mult: 1.50,
    },
    HumanRagdollPartSpec {
        part: HumanRagdollPart::Torso,
        name: "Torso",
        local_offset_m: [0.0, 0.32, 0.0],
        shape: RagdollColliderShape::Capsule {
            radius_m: 0.17,
            height_m: 0.40,
        },
        mass_kg: 2.6,
        inertia_kg_m2: [0.26, 0.26, 0.26],
        angular_damp_mult: 1.50,
    },
    HumanRagdollPartSpec {
        part: HumanRagdollPart::Head,
        name: "Head",
        local_offset_m: [0.0, 0.70, 0.0],
        shape: RagdollColliderShape::Sphere { radius_m: 0.22 },
        mass_kg: 1.3,
        inertia_kg_m2: [0.16, 0.16, 0.16],
        angular_damp_mult: 1.85,
    },
    HumanRagdollPartSpec {
        part: HumanRagdollPart::ArmL,
        name: "ArmL",
        local_offset_m: [0.27, 0.28, 0.0],
        shape: RagdollColliderShape::Capsule {
            radius_m: 0.075,
            height_m: 0.30,
        },
        mass_kg: 0.85,
        inertia_kg_m2: [0.28, 0.28, 0.28],
        angular_damp_mult: 3.00,
    },
    HumanRagdollPartSpec {
        part: HumanRagdollPart::ArmR,
        name: "ArmR",
        local_offset_m: [-0.27, 0.28, 0.0],
        shape: RagdollColliderShape::Capsule {
            radius_m: 0.075,
            height_m: 0.30,
        },
        mass_kg: 0.85,
        inertia_kg_m2: [0.28, 0.28, 0.28],
        angular_damp_mult: 3.00,
    },
    HumanRagdollPartSpec {
        part: HumanRagdollPart::LegL,
        name: "LegL",
        local_offset_m: [0.105, -0.17, 0.0],
        shape: RagdollColliderShape::Capsule {
            radius_m: 0.080,
            height_m: 0.28,
        },
        mass_kg: 1.0,
        inertia_kg_m2: [0.30, 0.30, 0.30],
        angular_damp_mult: 3.00,
    },
    HumanRagdollPartSpec {
        part: HumanRagdollPart::LegR,
        name: "LegR",
        local_offset_m: [-0.105, -0.17, 0.0],
        shape: RagdollColliderShape::Capsule {
            radius_m: 0.080,
            height_m: 0.28,
        },
        mass_kg: 1.0,
        inertia_kg_m2: [0.30, 0.30, 0.30],
        angular_damp_mult: 3.00,
    },
];

/// Canonical 6 anatomical `Generic6DofJoint3D` constraints binding the 7-body human ragdoll.
///
/// Spine and neck ranges prevent folding into a tight ball while shoulder and hip limits allow
/// lively, natural flopping and limb-dragging across the ground.
pub const HUMAN_RAGDOLL_JOINTS: [HumanRagdollJointSpec; HUMAN_RAGDOLL_JOINT_COUNT] = [
    HumanRagdollJointSpec {
        name: "JointSpine",
        parent: HumanRagdollPart::Pelvis,
        child: HumanRagdollPart::Torso,
        anchor_local_m: [0.0, 0.14, 0.0],
        ang_lower_rad: [-0.42, -0.45, -0.36],
        ang_upper_rad: [0.52, 0.45, 0.36],
    },
    HumanRagdollJointSpec {
        name: "JointNeck",
        parent: HumanRagdollPart::Torso,
        child: HumanRagdollPart::Head,
        anchor_local_m: [0.0, 0.50, 0.0],
        ang_lower_rad: [-0.48, -RAGDOLL_JOINT_Y_LIMIT_RAD, -0.40],
        ang_upper_rad: [0.52, RAGDOLL_JOINT_Y_LIMIT_RAD, 0.40],
    },
    HumanRagdollJointSpec {
        name: "JointShoulderL",
        parent: HumanRagdollPart::Torso,
        child: HumanRagdollPart::ArmL,
        anchor_local_m: [0.20, 0.39, 0.0],
        ang_lower_rad: [-1.15, -0.50, -0.35],
        ang_upper_rad: [0.85, 0.50, 1.25],
    },
    HumanRagdollJointSpec {
        name: "JointShoulderR",
        parent: HumanRagdollPart::Torso,
        child: HumanRagdollPart::ArmR,
        anchor_local_m: [-0.20, 0.39, 0.0],
        ang_lower_rad: [-1.15, -0.50, -1.25],
        ang_upper_rad: [0.85, 0.50, 0.35],
    },
    HumanRagdollJointSpec {
        name: "JointHipL",
        parent: HumanRagdollPart::Pelvis,
        child: HumanRagdollPart::LegL,
        anchor_local_m: [0.105, -0.02, 0.0],
        ang_lower_rad: [-1.00, -0.32, -0.22],
        ang_upper_rad: [0.50, 0.32, 0.58],
    },
    HumanRagdollJointSpec {
        name: "JointHipR",
        parent: HumanRagdollPart::Pelvis,
        child: HumanRagdollPart::LegR,
        anchor_local_m: [-0.105, -0.02, 0.0],
        ang_lower_rad: [-1.00, -0.32, -0.58],
        ang_upper_rad: [0.50, 0.32, 0.22],
    },
];

/// Compute the initial world-space Y offset above ground for a human ragdoll's pelvis body.
#[inline]
pub fn spawn_pelvis_y_for_spec(spec: &PersonSkeletonSpec) -> f32 {
    let hips_y = spec.joint_pos_m(PersonBone::Hips)[1];
    if hips_y.is_finite() {
        hips_y.max(HUMAN_RAGDOLL_MIN_SPAWN_PELVIS_Y_M)
    } else {
        HUMAN_RAGDOLL_MIN_SPAWN_PELVIS_Y_M
    }
}

/// Map the 7 live Jolt physics body orientations (`[x, y, z, w]` unit quaternions in world space)
/// onto a full 13-bone [`PersonPose`] with zero heap allocations.
///
/// The caller positions the character's root `Node3D` directly at `pelvis_xf`; this function sets
/// `hips_offset_m = -rest_offset_m(Hips)` so the skinned `Hips` pivot coincides exactly with the
/// Jolt pelvis center, and transfers clamped shortest-arc relative rotations down every limb chain.
pub fn compute_ragdoll_person_pose(
    body_quats: &[[f32; 4]; HUMAN_RAGDOLL_PART_COUNT],
    spec: &PersonSkeletonSpec,
    profile: &PersonAnimProfile,
    pelvis_speed_mps: f32,
) -> PersonPose {
    let q_pelvis = quat_sanitize(body_quats[HumanRagdollPart::Pelvis.index()]);
    let q_torso = quat_sanitize(body_quats[HumanRagdollPart::Torso.index()]);
    let q_head = quat_sanitize(body_quats[HumanRagdollPart::Head.index()]);
    let q_arm_l = quat_sanitize(body_quats[HumanRagdollPart::ArmL.index()]);
    let q_arm_r = quat_sanitize(body_quats[HumanRagdollPart::ArmR.index()]);
    let q_leg_l = quat_sanitize(body_quats[HumanRagdollPart::LegL.index()]);
    let q_leg_r = quat_sanitize(body_quats[HumanRagdollPart::LegR.index()]);

    let hips_rest = spec.rest_offset_m(PersonBone::Hips);
    let hips_offset_m = [-hips_rest[0], -hips_rest[1], -hips_rest[2]];

    // Split spine & neck bends across their two bones so mesh skinning stays smooth and pinch-free.
    let rel_torso = clamp_quat_angle(quat_rel(q_pelvis, q_torso), MAX_SPINE_TOTAL_ANGLE_RAD);
    let half_torso = quat_scale_angle(rel_torso, 0.5);

    let rel_head = clamp_quat_angle(quat_rel(q_torso, q_head), MAX_NECK_TOTAL_ANGLE_RAD);
    let neck_rot = quat_scale_angle(rel_head, 0.35);
    let head_rot = quat_scale_angle(rel_head, 0.65);

    let rel_arm_l = clamp_quat_angle(quat_rel(q_torso, q_arm_l), MAX_SHOULDER_ANGLE_RAD);
    let rel_arm_r = clamp_quat_angle(quat_rel(q_torso, q_arm_r), MAX_SHOULDER_ANGLE_RAD);

    let rel_leg_l = clamp_quat_angle(quat_rel(q_pelvis, q_leg_l), MAX_HIP_ANGLE_RAD);
    let rel_leg_r = clamp_quat_angle(quat_rel(q_pelvis, q_leg_r), MAX_HIP_ANGLE_RAD);

    let speed_t = if pelvis_speed_mps.is_finite() {
        (pelvis_speed_mps.abs() / 10.0).clamp(0.0, 1.0)
    } else {
        0.0
    };

    // Soft ragdoll elbow flexion (damped on ChestHug characters so cradled props stay tidy).
    let elbow_l_pitch = ragdoll_elbow_pitch_rad(profile.left_arm, rel_arm_l, speed_t);
    let elbow_r_pitch = ragdoll_elbow_pitch_rad(profile.right_arm, rel_arm_r, speed_t);

    // Anatomical backward knee flexion (`+X` pitch strictly >= 0 — never hyperextends).
    let knee_l_pitch = ragdoll_knee_pitch_rad(rel_leg_l, speed_t);
    let knee_r_pitch = ragdoll_knee_pitch_rad(rel_leg_r, speed_t);

    let mut bone_rotations = [QUAT_IDENTITY; PERSON_BONE_COUNT];
    bone_rotations[PersonBone::Hips.index()] = QUAT_IDENTITY;
    bone_rotations[PersonBone::Spine.index()] = half_torso;
    bone_rotations[PersonBone::Chest.index()] = half_torso;
    bone_rotations[PersonBone::Neck.index()] = neck_rot;
    bone_rotations[PersonBone::Head.index()] = head_rot;
    bone_rotations[PersonBone::UpperArmL.index()] = rel_arm_l;
    bone_rotations[PersonBone::ForearmL.index()] = quat_from_x_pitch(elbow_l_pitch);
    bone_rotations[PersonBone::UpperArmR.index()] = rel_arm_r;
    bone_rotations[PersonBone::ForearmR.index()] = quat_from_x_pitch(elbow_r_pitch);
    bone_rotations[PersonBone::ThighL.index()] = rel_leg_l;
    bone_rotations[PersonBone::ShinL.index()] = quat_from_x_pitch(knee_l_pitch);
    bone_rotations[PersonBone::ThighR.index()] = rel_leg_r;
    bone_rotations[PersonBone::ShinR.index()] = quat_from_x_pitch(knee_r_pitch);

    PersonPose {
        hips_offset_m,
        bone_rotations,
    }
}

#[inline]
fn ragdoll_elbow_pitch_rad(mode: ArmAnimMode, rel_arm: [f32; 4], speed_t: f32) -> f32 {
    if matches!(mode, ArmAnimMode::ChestHug) {
        return RAGDOLL_ELBOW_HUG_FLEX_RAD;
    }
    let swing_frac = (quat_angle_rad(rel_arm) / MAX_SHOULDER_ANGLE_RAD).clamp(0.0, 1.0);
    RAGDOLL_ELBOW_BASE_FLEX_RAD + RAGDOLL_ELBOW_SPEED_FLEX_RAD * (0.5 * speed_t + 0.5 * swing_frac)
}

#[inline]
fn ragdoll_knee_pitch_rad(rel_leg: [f32; 4], speed_t: f32) -> f32 {
    // Forward thigh swing (`-X` pitch) naturally deepens knee bend, while trailing legs relax slightly.
    let sin_p = (2.0 * (rel_leg[3] * rel_leg[0] - rel_leg[1] * rel_leg[2])).clamp(-1.0, 1.0);
    let pitch_x = sin_p.asin();
    let forward_swing = (-pitch_x).max(0.0);
    let raw = RAGDOLL_KNEE_MIN_FLEX_RAD + forward_swing * 0.55 + speed_t * 0.28;
    raw.clamp(RAGDOLL_KNEE_MIN_FLEX_RAD, RAGDOLL_KNEE_MAX_FLEX_RAD)
}

// ---------------------------------------------------------------------------
// Pure-Rust unit quaternion math helpers (shortest-arc, non-finite safe)
// ---------------------------------------------------------------------------

#[inline]
fn quat_sanitize(q: [f32; 4]) -> [f32; 4] {
    if !q[0].is_finite() || !q[1].is_finite() || !q[2].is_finite() || !q[3].is_finite() {
        return QUAT_IDENTITY;
    }
    let len_sq = q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3];
    if len_sq <= 1.0e-10 || !len_sq.is_finite() {
        return QUAT_IDENTITY;
    }
    let inv = len_sq.sqrt().recip();
    [q[0] * inv, q[1] * inv, q[2] * inv, q[3] * inv]
}

#[inline]
fn quat_conj(q: [f32; 4]) -> [f32; 4] {
    [-q[0], -q[1], -q[2], q[3]]
}

#[inline]
fn quat_mul(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}

/// Shortest-arc relative unit quaternion `parent^-1 * child` with `w >= 0.0`.
#[inline]
fn quat_rel(parent: [f32; 4], child: [f32; 4]) -> [f32; 4] {
    let q = quat_sanitize(quat_mul(quat_conj(parent), child));
    if q[3] < 0.0 {
        [-q[0], -q[1], -q[2], -q[3]]
    } else {
        q
    }
}

#[inline]
fn quat_angle_rad(q: [f32; 4]) -> f32 {
    2.0 * q[3].abs().clamp(0.0, 1.0).acos()
}

/// Scale the rotation angle of a shortest-arc unit quaternion `q` (`w >= 0`) by `factor`.
#[inline]
fn quat_scale_angle(q: [f32; 4], factor: f32) -> [f32; 4] {
    let w = q[3].clamp(-1.0, 1.0);
    let half = w.acos();
    if half <= 1.0e-5 || !factor.is_finite() {
        return QUAT_IDENTITY;
    }
    let sin_half = half.sin();
    if sin_half.abs() <= 1.0e-6 {
        return QUAT_IDENTITY;
    }
    let new_half = (half * factor).clamp(0.0, PI);
    let s = new_half.sin() / sin_half;
    quat_sanitize([q[0] * s, q[1] * s, q[2] * s, new_half.cos()])
}

/// Clamp the rotation angle of shortest-arc unit quaternion `q` (`w >= 0`) to `<= max_angle_rad`.
#[inline]
fn clamp_quat_angle(q: [f32; 4], max_angle_rad: f32) -> [f32; 4] {
    let angle = quat_angle_rad(q);
    if angle <= max_angle_rad || angle <= 1.0e-5 {
        q
    } else {
        quat_scale_angle(q, max_angle_rad / angle)
    }
}

#[inline]
fn quat_from_x_pitch(angle_rad: f32) -> [f32; 4] {
    let (s, c) = (angle_rad * 0.5).sin_cos();
    [s, 0.0, 0.0, c]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics::people::{PersonKind, build_person_mesh_set};

    fn axis_angle_quat(axis: [f32; 3], angle_rad: f32) -> [f32; 4] {
        let len = (axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2]).sqrt();
        let inv = if len > 1e-6 { len.recip() } else { 0.0 };
        let (s, c) = (angle_rad * 0.5).sin_cos();
        [axis[0] * inv * s, axis[1] * inv * s, axis[2] * inv * s, c]
    }

    /// Exact distance between two vertical capsules/spheres defined by `HumanRagdollPartSpec`.
    fn part_pair_clearance_m(a: &HumanRagdollPartSpec, b: &HumanRagdollPartSpec) -> f32 {
        let (ra, ha) = match a.shape {
            RagdollColliderShape::Sphere { radius_m } => (radius_m, 0.0),
            RagdollColliderShape::Capsule { radius_m, height_m } => {
                (radius_m, (height_m * 0.5 - radius_m).max(0.0))
            }
        };
        let (rb, hb) = match b.shape {
            RagdollColliderShape::Sphere { radius_m } => (radius_m, 0.0),
            RagdollColliderShape::Capsule { radius_m, height_m } => {
                (radius_m, (height_m * 0.5 - radius_m).max(0.0))
            }
        };
        let dx = a.local_offset_m[0] - b.local_offset_m[0];
        let dz = a.local_offset_m[2] - b.local_offset_m[2];
        let a_min_y = a.local_offset_m[1] - ha;
        let a_max_y = a.local_offset_m[1] + ha;
        let b_min_y = b.local_offset_m[1] - hb;
        let b_max_y = b.local_offset_m[1] + hb;
        let dy = if a_max_y < b_min_y {
            b_min_y - a_max_y
        } else if b_max_y < a_min_y {
            a_min_y - b_max_y
        } else {
            0.0
        };
        (dx * dx + dy * dy + dz * dz).sqrt() - (ra + rb)
    }

    #[test]
    fn all_non_adjacent_human_ragdoll_colliders_have_positive_clearance() {
        for i in 0..HUMAN_RAGDOLL_PART_COUNT {
            assert_eq!(HUMAN_RAGDOLL_PARTS[i].part.index(), i);
            assert!(HUMAN_RAGDOLL_PARTS[i].mass_kg > 0.5);
            assert!(
                HUMAN_RAGDOLL_PARTS[i]
                    .inertia_kg_m2
                    .iter()
                    .all(|&v| v.is_finite() && v >= HUMAN_RAGDOLL_MIN_INERTIA_KG_M2),
                "part {} inertia below needle-spin floor: {:?}",
                HUMAN_RAGDOLL_PARTS[i].name,
                HUMAN_RAGDOLL_PARTS[i].inertia_kg_m2
            );
            assert!(HUMAN_RAGDOLL_PARTS[i].angular_damp_mult >= 1.0);
            for j in (i + 1)..HUMAN_RAGDOLL_PART_COUNT {
                let is_jointed = HUMAN_RAGDOLL_JOINTS.iter().any(|jt| {
                    (jt.parent.index() == i && jt.child.index() == j)
                        || (jt.parent.index() == j && jt.child.index() == i)
                });
                if is_jointed {
                    continue;
                }
                let clearance =
                    part_pair_clearance_m(&HUMAN_RAGDOLL_PARTS[i], &HUMAN_RAGDOLL_PARTS[j]);
                assert!(
                    clearance >= 0.04,
                    "non-jointed parts {} and {} overlap/too close at rest: clearance={clearance:.4} m",
                    HUMAN_RAGDOLL_PARTS[i].name,
                    HUMAN_RAGDOLL_PARTS[j].name
                );
            }
        }
    }

    #[test]
    fn human_ragdoll_handedness_and_joint_limits_are_anatomical_and_mirrored() {
        // +X is character LEFT, -X is character RIGHT (matches people/skeleton.rs).
        assert!(HUMAN_RAGDOLL_PARTS[HumanRagdollPart::ArmL.index()].local_offset_m[0] > 0.15);
        assert!(HUMAN_RAGDOLL_PARTS[HumanRagdollPart::ArmR.index()].local_offset_m[0] < -0.15);
        assert!(HUMAN_RAGDOLL_PARTS[HumanRagdollPart::LegL.index()].local_offset_m[0] > 0.05);
        assert!(HUMAN_RAGDOLL_PARTS[HumanRagdollPart::LegR.index()].local_offset_m[0] < -0.05);

        // Lowest leg capsule bottom sits cleanly above -HUMAN_RAGDOLL_MIN_SPAWN_PELVIS_Y_M.
        let leg = HUMAN_RAGDOLL_PARTS[HumanRagdollPart::LegL.index()];
        let leg_bottom = match leg.shape {
            RagdollColliderShape::Capsule { height_m, .. } => leg.local_offset_m[1] - height_m * 0.5,
            RagdollColliderShape::Sphere { radius_m } => leg.local_offset_m[1] - radius_m,
        };
        assert!(
            leg_bottom + HUMAN_RAGDOLL_MIN_SPAWN_PELVIS_Y_M >= 0.0,
            "leg capsule penetrates ground at min spawn height (bottom={leg_bottom:.3} m)"
        );

        // Every joint includes 0.0 rad in its limits and enforces parent < child topological order.
        for jt in &HUMAN_RAGDOLL_JOINTS {
            assert!(
                jt.parent.index() < jt.child.index(),
                "joint {} not topologically ordered",
                jt.name
            );
            for axis in 0..3 {
                assert!(
                    jt.ang_lower_rad[axis] < 0.0 && jt.ang_upper_rad[axis] > 0.0,
                    "joint {} axis {axis} does not bracket zero rest angle",
                    jt.name
                );
                assert!(
                    jt.ang_upper_rad[axis] - jt.ang_lower_rad[axis] <= 2.2,
                    "joint {} axis {axis} span too wide (risk of curling into ball)",
                    jt.name
                );
            }
        }
    }

    #[test]
    fn ragdoll_pose_is_unit_bounded_and_free_of_knee_hyperextension_for_all_30_people() {
        let extreme_quats: [[f32; 4]; HUMAN_RAGDOLL_PART_COUNT] = [
            axis_angle_quat([0.3, 0.9, -0.2], 1.7),
            axis_angle_quat([1.0, 0.2, 0.3], 2.9),
            axis_angle_quat([0.0, 1.0, 0.4], -2.5),
            axis_angle_quat([0.4, -0.3, 1.0], 2.8),
            axis_angle_quat([-0.7, 0.2, -1.0], 2.7),
            axis_angle_quat([1.0, 0.1, 0.2], -2.6),
            axis_angle_quat([1.0, -0.2, -0.3], 2.4),
        ];

        for kind in PersonKind::ALL {
            let mesh_set = build_person_mesh_set(kind);
            let spec = mesh_set.skeleton().copied().expect("person skeleton spec");
            let profile = PersonAnimProfile::for_kind(kind);

            // Spawn frame (all bodies aligned at arbitrary yaw) -> zero spine/neck/limb bend jump.
            let yaw_q = axis_angle_quat([0.0, 1.0, 0.0], 1.15);
            let aligned_pose =
                compute_ragdoll_person_pose(&[yaw_q; HUMAN_RAGDOLL_PART_COUNT], &spec, &profile, 0.0);
            let hips_rest = spec.rest_offset_m(PersonBone::Hips);
            assert!((aligned_pose.hips_offset_m[1] + hips_rest[1]).abs() < 1.0e-5);
            assert!(quat_angle_rad(aligned_pose.bone_rotation(PersonBone::Spine)) < 1.0e-4);
            assert!(quat_angle_rad(aligned_pose.bone_rotation(PersonBone::Head)) < 1.0e-4);

            // Extreme body tumble -> still strictly unit, finite, anatomically clamped, knees >= 0.
            let pose = compute_ragdoll_person_pose(&extreme_quats, &spec, &profile, 14.0);
            for (b_idx, &q) in pose.bone_rotations.iter().enumerate() {
                assert!(q.iter().all(|v| v.is_finite()), "{}: bone {b_idx} non-finite", kind.slug());
                let len = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
                assert!(
                    (len - 1.0).abs() < 1.0e-4,
                    "{}: bone {b_idx} not unit ({len})",
                    kind.slug()
                );
            }

            let spine_total = quat_angle_rad(pose.bone_rotation(PersonBone::Spine))
                + quat_angle_rad(pose.bone_rotation(PersonBone::Chest));
            assert!(
                spine_total <= MAX_SPINE_TOTAL_ANGLE_RAD + 1.0e-3,
                "spine folded too far: {spine_total}"
            );
            let neck_total = quat_angle_rad(pose.bone_rotation(PersonBone::Neck))
                + quat_angle_rad(pose.bone_rotation(PersonBone::Head));
            assert!(
                neck_total <= MAX_NECK_TOTAL_ANGLE_RAD + 1.0e-3,
                "neck folded too far: {neck_total}"
            );

            // Knees only flex backward (+X pitch >= 0).
            for shin in [PersonBone::ShinL, PersonBone::ShinR] {
                let q = pose.bone_rotation(shin);
                let sin_p = (2.0 * (q[3] * q[0] - q[1] * q[2])).clamp(-1.0, 1.0);
                let pitch = sin_p.asin();
                assert!(
                    pitch >= RAGDOLL_KNEE_MIN_FLEX_RAD - 1.0e-3
                        && pitch <= RAGDOLL_KNEE_MAX_FLEX_RAD + 1.0e-3,
                    "{}: {shin:?} knee pitch out of bounds ({pitch})",
                    kind.slug()
                );
            }
        }
    }

    #[test]
    fn ragdoll_pose_sanitizes_non_finite_body_quaternions() {
        let mesh_set = build_person_mesh_set(PersonKind::OrchardFarmer);
        let spec = mesh_set.skeleton().copied().expect("spec");
        let profile = PersonAnimProfile::for_kind(PersonKind::OrchardFarmer);
        let bad = [[f32::NAN, f32::INFINITY, 0.0, 0.0]; HUMAN_RAGDOLL_PART_COUNT];
        let pose = compute_ragdoll_person_pose(&bad, &spec, &profile, f32::NAN);
        for q in pose.bone_rotations {
            assert!(q.iter().all(|v| v.is_finite()));
            let len = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
            assert!((len - 1.0).abs() < 1.0e-4);
        }
    }
}
