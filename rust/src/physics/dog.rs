//! Pure-Rust quadruped animation & reunion state machine plus thin Godot `StrayDogController` bridge.
//!
//! # Invariants
//! - Pure-Rust `DogFsmState` and pose math are 100% Godot-free, zero-allocation, and tested under
//!   `cargo test`.
//! - `StrayDogController` reuses strictly `MeshCache` primitives and `MaterialPalette` slots
//!   (`FurBrown`, `FurCream`, `FurDark`, `PinkNose`, `EyeBlack`, `VelvetRed`) with zero
//!   `StandardMaterial3D::new_gd()` calls and clean `queue_free()` teardown (`0` orphans).
//! - Units: meters (`_M`), meters/second (`_MPS`), seconds (`_SECS`), radians (`_RAD`).

use crate::physics::tuning::wrap_angle_rad;
use crate::world::map::IslandMap;
use crate::world::materials::{MaterialKey, MaterialPalette};
use crate::world::mesh_cache::MeshCache;
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::{MeshInstance3D, Node3D};
use godot::obj::NewAlloc;
use godot::prelude::*;
use std::f32::consts::{PI, TAU};

/// Number of articulated visual parts driven by [`DogRigPose`].
pub const DOG_PART_COUNT: usize = 9;

/// Maximum per-step delta time clamp (seconds) to avoid phase jumps on hitches.
const DOG_MAX_DT_SECS: f32 = 0.10;

/// Duration of the celebratory tackle-and-lick clip before auto-settling into [`DogAnimClip::HappyTailWag`].
pub const DOG_TACKLE_DURATION_SECS: f32 = 1.60;

/// Distance threshold (meters) where [`DogAnimClip::EchoChase`] triggers [`DogAnimClip::SlobberyTackle`].
pub const DOG_REUNION_TACKLE_DIST_M: f32 = 1.80;

/// Chase movement speed toward the reunion target (meters/second).
const DOG_CHASE_SPEED_MPS: f32 = 5.4;

/// Turn smoothing rate (radians/second scale).
const DOG_TURN_RATE_PER_S: f32 = 8.5;

/// Canonical part index order for the 9-part quadruped rig.
#[repr(usize)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DogPart {
    Body = 0,
    Chest = 1,
    Head = 2,
    Snout = 3,
    EarL = 4,
    EarR = 5,
    Tail = 6,
    FrontLegs = 7,
    BackLegs = 8,
}

/// Story animation clips for Episode 1's Stray Dog reunion arc.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum DogAnimClip {
    /// Crouched treeline peek with perked ears and curious head tilt.
    #[default]
    TreelineLurk,
    /// Bounding sprint chasing the echoing foghorn toward the Ranger.
    EchoChase,
    /// Joyful pounce-and-lick tackle that settles into [`Self::HappyTailWag`].
    SlobberyTackle,
    /// Seated/bouncy rapid tail wagging after reunion.
    HappyTailWag,
}

impl DogAnimClip {
    /// All canonical clips in lifecycle order.
    pub const ALL: [Self; 4] = [
        Self::TreelineLurk,
        Self::EchoChase,
        Self::SlobberyTackle,
        Self::HappyTailWag,
    ];

    /// Stable snake_case identifier.
    pub const fn id(self) -> &'static str {
        match self {
            Self::TreelineLurk => "treeline_lurk",
            Self::EchoChase => "echo_chase",
            Self::SlobberyTackle => "slobbery_tackle",
            Self::HappyTailWag => "happy_tail_wag",
        }
    }
}

/// Additive local transform delta for one dog rig part.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct DogPartPose {
    /// Additive local offset `[x, y, z]` in meters.
    pub offset_m: [f32; 3],
    /// Additive local Euler rotation `[pitch_x, yaw_y, roll_z]` in radians.
    pub rot_rad: [f32; 3],
}

/// Pure-Rust zero-allocation pose snapshot for all 9 parts of the Stray Dog rig.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DogRigPose {
    /// Root additive offset `[x, y, z]` in meters.
    pub root_offset_m: [f32; 3],
    /// Root pitch delta (radians).
    pub root_pitch_rad: f32,
    /// Root roll delta (radians).
    pub root_roll_rad: f32,
    /// Per-part additive transforms indexed by `DogPart as usize`.
    pub parts: [DogPartPose; DOG_PART_COUNT],
}

impl Default for DogRigPose {
    fn default() -> Self {
        Self {
            root_offset_m: [0.0; 3],
            root_pitch_rad: 0.0,
            root_roll_rad: 0.0,
            parts: [DogPartPose::default(); DOG_PART_COUNT],
        }
    }
}

/// Pure-Rust, zero-allocation state machine and procedural pose evaluator for the Stray Dog.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DogFsmState {
    clip: DogAnimClip,
    time_secs: f32,
    tackle_timer_secs: f32,
}

impl Default for DogFsmState {
    fn default() -> Self {
        Self::new()
    }
}

impl DogFsmState {
    /// Create a fresh FSM parked in [`DogAnimClip::TreelineLurk`].
    pub const fn new() -> Self {
        Self {
            clip: DogAnimClip::TreelineLurk,
            time_secs: 0.0,
            tackle_timer_secs: 0.0,
        }
    }

    /// Return the currently active animation clip.
    #[inline]
    pub const fn clip(&self) -> DogAnimClip {
        self.clip
    }

    /// Switch animation clip cleanly and reset clip-local timers where needed.
    pub fn set_clip(&mut self, clip: DogAnimClip) {
        if self.clip == clip {
            return;
        }
        self.clip = clip;
        if clip == DogAnimClip::SlobberyTackle {
            self.tackle_timer_secs = 0.0;
        }
    }

    /// Advance FSM timers and transitions and evaluate the current 9-part [`DogRigPose`].
    pub fn step(&mut self, dt_secs: f32, dist_to_target_m: f32) -> DogRigPose {
        let dt = if dt_secs.is_finite() {
            dt_secs.clamp(0.0, DOG_MAX_DT_SECS)
        } else {
            0.0
        };
        let dist = if dist_to_target_m.is_finite() {
            dist_to_target_m.max(0.0)
        } else {
            f32::MAX
        };

        self.time_secs += dt;
        match self.clip {
            DogAnimClip::EchoChase => {
                if dist <= DOG_REUNION_TACKLE_DIST_M {
                    self.clip = DogAnimClip::SlobberyTackle;
                    self.tackle_timer_secs = 0.0;
                }
            }
            DogAnimClip::SlobberyTackle => {
                self.tackle_timer_secs += dt;
                if self.tackle_timer_secs >= DOG_TACKLE_DURATION_SECS {
                    self.clip = DogAnimClip::HappyTailWag;
                }
            }
            DogAnimClip::TreelineLurk | DogAnimClip::HappyTailWag => {}
        }

        eval_dog_pose(self.clip, self.time_secs, self.tackle_timer_secs)
    }
}

/// Evaluate a deterministic 9-part quadruped pose for `clip` at time `t_secs`.
pub fn eval_dog_pose(clip: DogAnimClip, t_secs: f32, tackle_t_secs: f32) -> DogRigPose {
    let t = if t_secs.is_finite() { t_secs } else { 0.0 };
    let mut pose = DogRigPose::default();

    match clip {
        DogAnimClip::TreelineLurk => {
            // Low crouched peek, gentle alert sniff, perked ears scanning left/right.
            let breath = (t * 2.4).sin();
            let peek_yaw = 0.16 * (t * 1.1).sin();
            let ear_perk = 0.14 + 0.08 * (t * 3.1).sin();
            pose.root_offset_m = [0.0, -0.10 + 0.012 * breath, 0.0];
            pose.root_pitch_rad = 0.06;
            pose.parts[DogPart::Body as usize].rot_rad = [0.06, 0.0, 0.0];
            pose.parts[DogPart::Chest as usize].rot_rad = [-0.04, 0.0, 0.0];
            pose.parts[DogPart::Head as usize].rot_rad =
                [-0.14, peek_yaw, 0.08 * (t * 1.1).sin()];
            pose.parts[DogPart::Snout as usize].rot_rad = [0.05 * (t * 6.5).sin(), 0.0, 0.0];
            pose.parts[DogPart::EarL as usize].rot_rad = [-ear_perk, 0.0, 0.08];
            pose.parts[DogPart::EarR as usize].rot_rad = [-ear_perk * 0.9, 0.0, -0.08];
            pose.parts[DogPart::Tail as usize].rot_rad = [-0.18, 0.18 * (t * 4.0).sin(), 0.0];
            pose.parts[DogPart::FrontLegs as usize].rot_rad = [0.22, 0.0, 0.0];
            pose.parts[DogPart::BackLegs as usize].rot_rad = [-0.26, 0.0, 0.0];
        }
        DogAnimClip::EchoChase => {
            // Energetic bounding gallop cycle.
            let ph = (t * 10.5).rem_euclid(TAU);
            let hop = (ph.sin() * 0.5 + 0.5) * 0.14;
            let stride = ph.sin();
            let wag = (t * 16.0).sin();
            pose.root_offset_m = [0.0, hop, 0.0];
            pose.root_pitch_rad = -0.16 * ph.cos();
            pose.parts[DogPart::Body as usize].rot_rad = [0.10 * ph.cos(), 0.0, 0.04 * wag];
            pose.parts[DogPart::Chest as usize].rot_rad = [-0.08 * ph.cos(), 0.0, 0.0];
            pose.parts[DogPart::Head as usize].rot_rad = [-0.10 + 0.08 * ph.cos(), 0.0, 0.05 * wag];
            pose.parts[DogPart::Snout as usize].rot_rad = [0.06 * ph.sin(), 0.0, 0.0];
            pose.parts[DogPart::EarL as usize].rot_rad = [0.30 * stride.abs(), 0.0, 0.14];
            pose.parts[DogPart::EarR as usize].rot_rad = [0.30 * stride.abs(), 0.0, -0.14];
            pose.parts[DogPart::Tail as usize].rot_rad = [-0.36, 0.48 * wag, 0.0];
            pose.parts[DogPart::FrontLegs as usize].rot_rad = [0.62 * stride, 0.0, 0.0];
            pose.parts[DogPart::BackLegs as usize].rot_rad = [-0.62 * stride, 0.0, 0.0];
        }
        DogAnimClip::SlobberyTackle => {
            // Joyful pounce arc followed by rapid head-shake licking wiggle.
            let local_t = if tackle_t_secs.is_finite() {
                tackle_t_secs.max(0.0)
            } else {
                0.0
            };
            let arc = ((local_t / 0.45).clamp(0.0, 1.0) * PI).sin();
            let lick = (t * 19.0).sin();
            let wag = (t * 24.0).sin();
            pose.root_offset_m = [0.04 * lick, 0.22 * arc + 0.04 * wag.abs(), 0.0];
            pose.root_pitch_rad = -0.26 * arc - 0.12;
            pose.root_roll_rad = 0.14 * lick;
            pose.parts[DogPart::Body as usize].rot_rad = [-0.08, 0.10 * wag, 0.08 * lick];
            pose.parts[DogPart::Chest as usize].rot_rad = [-0.14, 0.0, 0.0];
            pose.parts[DogPart::Head as usize].rot_rad = [0.18 + 0.14 * lick, 0.26 * lick, 0.18 * lick];
            pose.parts[DogPart::Snout as usize].rot_rad = [0.12 * lick.abs(), 0.0, 0.0];
            pose.parts[DogPart::EarL as usize].rot_rad = [0.22, 0.0, 0.24 * lick];
            pose.parts[DogPart::EarR as usize].rot_rad = [0.22, 0.0, -0.24 * lick];
            pose.parts[DogPart::Tail as usize].rot_rad = [-0.42, 0.68 * wag, 0.0];
            pose.parts[DogPart::FrontLegs as usize].rot_rad = [-0.55 - 0.18 * lick, 0.0, 0.0];
            pose.parts[DogPart::BackLegs as usize].rot_rad = [0.30, 0.0, 0.0];
        }
        DogAnimClip::HappyTailWag => {
            // Bouncy happy stance with full-body wiggle and high-speed tail wag.
            let wag = (t * 18.0).sin();
            let bounce = (t * 6.8).sin().abs();
            let head_tilt = 0.18 * (t * 2.2).sin();
            pose.root_offset_m = [0.0, 0.045 * bounce, 0.0];
            pose.root_pitch_rad = -0.05 * bounce;
            pose.parts[DogPart::Body as usize].rot_rad = [0.0, -0.10 * wag, 0.06 * wag];
            pose.parts[DogPart::Chest as usize].rot_rad = [-0.04 * bounce, 0.06 * wag, 0.0];
            pose.parts[DogPart::Head as usize].rot_rad = [-0.12, 0.10 * wag, head_tilt];
            pose.parts[DogPart::Snout as usize].rot_rad = [0.04 * bounce, 0.0, 0.0];
            pose.parts[DogPart::EarL as usize].rot_rad = [-0.08 + 0.12 * bounce, 0.0, 0.10];
            pose.parts[DogPart::EarR as usize].rot_rad = [-0.08 + 0.12 * bounce, 0.0, -0.10];
            pose.parts[DogPart::Tail as usize].rot_rad = [-0.45, 0.72 * wag, 0.0];
            pose.parts[DogPart::FrontLegs as usize].rot_rad = [-0.08 * bounce, 0.0, 0.0];
            pose.parts[DogPart::BackLegs as usize].rot_rad = [0.08 * bounce, 0.0, 0.0];
        }
    }

    pose
}

/// Rest local transforms for each of the 9 quadruped rig parts (facing `+Z`, paws at `Y = 0`).
const DOG_PART_REST_POS: [[f32; 3]; DOG_PART_COUNT] = [
    [0.0, 0.42, -0.04],  // Body
    [0.0, 0.46, 0.24],   // Chest
    [0.0, 0.62, 0.40],   // Head
    [0.0, 0.56, 0.58],   // Snout
    [0.13, 0.74, 0.36],  // EarL
    [-0.13, 0.74, 0.36], // EarR
    [0.0, 0.49, -0.34],  // Tail
    [0.0, 0.28, 0.22],   // FrontLegs
    [0.0, 0.28, -0.24],  // BackLegs
];

/// Thin Godot bridge hosting the Episode 1 Stray Dog built strictly from `MeshCache` + `MaterialPalette`.
pub struct StrayDogController {
    root: Gd<Node3D>,
    body_pivot: Gd<Node3D>,
    parts: [Gd<Node3D>; DOG_PART_COUNT],
    fsm: DogFsmState,
    world_pos: Vector3,
    yaw_rad: f32,
    active: bool,
    mounted: bool,
}

impl StrayDogController {
    /// Mount the Stray Dog hierarchy under `parent`, parked hidden until Episode 1 activates it.
    pub fn mount(parent: &mut Gd<Node3D>, mats: &MaterialPalette, mc: &MeshCache) -> Self {
        let mut root = Node3D::new_alloc();
        root.set_name("StrayDog");
        root.set_visible(false);
        parent.add_child(&root);

        let mut body_pivot = Node3D::new_alloc();
        body_pivot.set_name("BodyPivot");
        root.add_child(&body_pivot);

        let fur_brown = mats.material(MaterialKey::FurBrown);
        let fur_cream = mats.material(MaterialKey::FurCream);
        let fur_dark = mats.material(MaterialKey::FurDark);
        let pink_nose = mats.material(MaterialKey::PinkNose);
        let eye_black = mats.material(MaterialKey::EyeBlack);
        let velvet_red = mats.material(MaterialKey::VelvetRed);

        let body = spawn_part_mesh(
            &mut body_pivot,
            "Body",
            DOG_PART_REST_POS[DogPart::Body as usize],
            &mc.sphere_12x6,
            fur_brown,
            Vector3::new(0.36, 0.30, 0.62),
        );
        let mut chest = spawn_part_mesh(
            &mut body_pivot,
            "Chest",
            DOG_PART_REST_POS[DogPart::Chest as usize],
            &mc.sphere_12x6,
            fur_cream,
            Vector3::new(0.34, 0.32, 0.34),
        );
        // Signature red bandana/collar on the chest.
        add_child_mesh(
            &mut chest,
            "Collar",
            Vector3::new(0.0, 0.08, 0.02),
            Vector3::new(0.25, 0.0, 0.0),
            &mc.torus_12x6,
            velvet_red,
            Vector3::new(0.34, 0.34, 0.34),
        );

        let mut head = spawn_part_mesh(
            &mut body_pivot,
            "Head",
            DOG_PART_REST_POS[DogPart::Head as usize],
            &mc.sphere_12x6,
            fur_brown,
            Vector3::new(0.34, 0.30, 0.34),
        );
        add_child_mesh(
            &mut head,
            "EyeL",
            Vector3::new(0.09, 0.05, 0.14),
            Vector3::ZERO,
            &mc.sphere_12x6,
            eye_black,
            Vector3::new(0.055, 0.06, 0.045),
        );
        add_child_mesh(
            &mut head,
            "EyeR",
            Vector3::new(-0.09, 0.05, 0.14),
            Vector3::ZERO,
            &mc.sphere_12x6,
            eye_black,
            Vector3::new(0.055, 0.06, 0.045),
        );

        let mut snout = spawn_part_mesh(
            &mut body_pivot,
            "Snout",
            DOG_PART_REST_POS[DogPart::Snout as usize],
            &mc.sphere_12x6,
            fur_cream,
            Vector3::new(0.18, 0.14, 0.22),
        );
        add_child_mesh(
            &mut snout,
            "Nose",
            Vector3::new(0.0, 0.03, 0.10),
            Vector3::ZERO,
            &mc.sphere_12x6,
            pink_nose,
            Vector3::new(0.075, 0.055, 0.065),
        );

        let ear_l = spawn_part_mesh(
            &mut body_pivot,
            "EarL",
            DOG_PART_REST_POS[DogPart::EarL as usize],
            &mc.cone_10,
            fur_dark,
            Vector3::new(0.10, 0.18, 0.08),
        );
        let ear_r = spawn_part_mesh(
            &mut body_pivot,
            "EarR",
            DOG_PART_REST_POS[DogPart::EarR as usize],
            &mc.cone_10,
            fur_dark,
            Vector3::new(0.10, 0.18, 0.08),
        );
        let tail = spawn_part_mesh(
            &mut body_pivot,
            "Tail",
            DOG_PART_REST_POS[DogPart::Tail as usize],
            &mc.cyl_8,
            fur_dark,
            Vector3::new(0.07, 0.28, 0.07),
        );

        let front_legs = spawn_leg_pair(
            &mut body_pivot,
            "FrontLegs",
            DOG_PART_REST_POS[DogPart::FrontLegs as usize],
            &mc.cyl_8,
            &mc.sphere_12x6,
            fur_brown,
            fur_cream,
        );
        let back_legs = spawn_leg_pair(
            &mut body_pivot,
            "BackLegs",
            DOG_PART_REST_POS[DogPart::BackLegs as usize],
            &mc.cyl_8,
            &mc.sphere_12x6,
            fur_brown,
            fur_cream,
        );

        Self {
            root,
            body_pivot,
            parts: [
                body, chest, head, snout, ear_l, ear_r, tail, front_legs, back_legs,
            ],
            fsm: DogFsmState::new(),
            world_pos: Vector3::ZERO,
            yaw_rad: 0.0,
            active: false,
            mounted: true,
        }
    }

    /// Show or hide the dog and snap its starting world transform.
    pub fn set_active(&mut self, active: bool, world_pos: Vector3, yaw_rad: f32) {
        self.active = active;
        if world_pos.is_finite() {
            self.world_pos = world_pos;
        }
        if yaw_rad.is_finite() {
            self.yaw_rad = yaw_rad;
        }
        if self.root.is_instance_valid() {
            self.root.set_visible(active);
            self.root.set_position(self.world_pos);
            self.root.set_rotation(Vector3::new(0.0, self.yaw_rad, 0.0));
        }
    }

    /// Force a specific animation clip on the underlying [`DogFsmState`].
    pub fn set_clip(&mut self, clip: DogAnimClip) {
        self.fsm.set_clip(clip);
    }

    /// Advance chase movement, FSM transitions, and 9-part procedural transforms.
    pub fn update(&mut self, dt_secs: f32, target_pos: Vector3) {
        self.step_update(dt_secs, target_pos, None);
    }

    /// Advance chase movement grounded cleanly to `IslandMap` terrain, FSM transitions, and 9-part transforms.
    pub fn update_grounded(&mut self, dt_secs: f32, target_pos: Vector3, map: &IslandMap) {
        self.step_update(dt_secs, target_pos, Some(map));
    }

    fn step_update(&mut self, dt_secs: f32, target_pos: Vector3, map: Option<&IslandMap>) {
        if !self.mounted || !self.active || !self.root.is_instance_valid() {
            return;
        }
        let dt = if dt_secs.is_finite() {
            dt_secs.clamp(0.0, DOG_MAX_DT_SECS)
        } else {
            0.0
        };
        if !self.world_pos.is_finite() {
            self.world_pos = Vector3::ZERO;
        }
        if !self.yaw_rad.is_finite() {
            self.yaw_rad = 0.0;
        }
        let safe_target = if target_pos.is_finite() {
            target_pos
        } else {
            self.world_pos
        };
        let dx = safe_target.x - self.world_pos.x;
        let dz = safe_target.z - self.world_pos.z;
        let horiz_dist = dx.hypot(dz);

        if self.fsm.clip() == DogAnimClip::EchoChase && horiz_dist > DOG_REUNION_TACKLE_DIST_M * 0.6
        {
            let step = (DOG_CHASE_SPEED_MPS * dt).min(horiz_dist);
            let inv = horiz_dist.max(1e-4).recip();
            self.world_pos.x += dx * inv * step;
            self.world_pos.z += dz * inv * step;
            if let Some(island) = map {
                let ground_y = island.height(self.world_pos.x, self.world_pos.z);
                if ground_y.is_finite() {
                    self.world_pos.y = ground_y;
                }
            } else {
                self.world_pos.y += (safe_target.y - self.world_pos.y) * (6.0 * dt).clamp(0.0, 1.0);
            }

            let desired_yaw = dx.atan2(dz);
            let diff = wrap_angle_rad(desired_yaw - self.yaw_rad);
            self.yaw_rad =
                wrap_angle_rad(self.yaw_rad + diff * (DOG_TURN_RATE_PER_S * dt).clamp(0.0, 1.0));
        }

        let pose = self.fsm.step(dt, horiz_dist);
        self.root.set_position(self.world_pos);
        self.root.set_rotation(Vector3::new(0.0, self.yaw_rad, 0.0));
        if self.body_pivot.is_instance_valid() {
            self.body_pivot.set_position(Vector3::new(
                pose.root_offset_m[0],
                pose.root_offset_m[1],
                pose.root_offset_m[2],
            ));
            self.body_pivot
                .set_rotation(Vector3::new(pose.root_pitch_rad, 0.0, pose.root_roll_rad));
        }
        for (i, part_node) in self.parts.iter_mut().enumerate() {
            if !part_node.is_instance_valid() {
                continue;
            }
            let rest = DOG_PART_REST_POS[i];
            let p = pose.parts[i];
            part_node.set_position(Vector3::new(
                rest[0] + p.offset_m[0],
                rest[1] + p.offset_m[1],
                rest[2] + p.offset_m[2],
            ));
            part_node.set_rotation(Vector3::new(p.rot_rad[0], p.rot_rad[1], p.rot_rad[2]));
        }
    }

    /// Current active animation clip.
    #[inline]
    pub const fn clip(&self) -> DogAnimClip {
        self.fsm.clip()
    }

    /// Returns `true` when the Godot node hierarchy is mounted and valid.
    #[inline]
    pub fn is_mounted(&self) -> bool {
        self.mounted && self.root.is_instance_valid()
    }

    /// Queue-free the Stray Dog node tree cleanly (`0` orphans).
    pub fn shutdown(&mut self) {
        if self.root.is_instance_valid() {
            self.root.queue_free();
        }
        self.active = false;
        self.mounted = false;
    }
}

fn spawn_part_mesh(
    parent: &mut Gd<Node3D>,
    name: &str,
    rest_pos: [f32; 3],
    mesh: &Gd<godot::classes::ArrayMesh>,
    mat: &Gd<godot::classes::StandardMaterial3D>,
    scale: Vector3,
) -> Gd<Node3D> {
    let mut pivot = Node3D::new_alloc();
    pivot.set_name(name);
    pivot.set_position(Vector3::new(rest_pos[0], rest_pos[1], rest_pos[2]));
    parent.add_child(&pivot);
    add_child_mesh(&mut pivot, "Mesh", Vector3::ZERO, Vector3::ZERO, mesh, mat, scale);
    pivot
}

fn spawn_leg_pair(
    parent: &mut Gd<Node3D>,
    name: &str,
    rest_pos: [f32; 3],
    cyl_mesh: &Gd<godot::classes::ArrayMesh>,
    paw_mesh: &Gd<godot::classes::ArrayMesh>,
    leg_mat: &Gd<godot::classes::StandardMaterial3D>,
    paw_mat: &Gd<godot::classes::StandardMaterial3D>,
) -> Gd<Node3D> {
    let mut pivot = Node3D::new_alloc();
    pivot.set_name(name);
    pivot.set_position(Vector3::new(rest_pos[0], rest_pos[1], rest_pos[2]));
    parent.add_child(&pivot);

    for (tag, sx) in [("L", 0.11_f32), ("R", -0.11_f32)] {
        add_child_mesh(
            &mut pivot,
            &format!("Leg{tag}"),
            Vector3::new(sx, -0.12, 0.0),
            Vector3::ZERO,
            cyl_mesh,
            leg_mat,
            Vector3::new(0.08, 0.28, 0.08),
        );
        add_child_mesh(
            &mut pivot,
            &format!("Paw{tag}"),
            Vector3::new(sx, -0.25, 0.03),
            Vector3::ZERO,
            paw_mesh,
            paw_mat,
            Vector3::new(0.10, 0.07, 0.13),
        );
    }
    pivot
}

fn add_child_mesh(
    parent: &mut Gd<Node3D>,
    name: &str,
    pos: Vector3,
    rot: Vector3,
    mesh: &Gd<godot::classes::ArrayMesh>,
    mat: &Gd<godot::classes::StandardMaterial3D>,
    scale: Vector3,
) {
    let mut mi = MeshInstance3D::new_alloc();
    mi.set_name(name);
    mi.set_mesh(mesh);
    mi.set_material_override(mat);
    mi.set_position(pos);
    mi.set_rotation(rot);
    mi.set_scale(scale);
    mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    parent.add_child(&mi);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dog_fsm_transitions_chase_to_tackle_to_wag() {
        let mut fsm = DogFsmState::new();
        assert_eq!(fsm.clip(), DogAnimClip::TreelineLurk);

        fsm.set_clip(DogAnimClip::EchoChase);
        let pose_chase = fsm.step(0.05, 8.0);
        assert_eq!(fsm.clip(), DogAnimClip::EchoChase);
        assert_pose_finite(&pose_chase);

        let pose_tackle = fsm.step(0.05, DOG_REUNION_TACKLE_DIST_M - 0.1);
        assert_eq!(fsm.clip(), DogAnimClip::SlobberyTackle);
        assert_pose_finite(&pose_tackle);

        // Advance past DOG_TACKLE_DURATION_SECS in small 60 Hz steps.
        for _ in 0..120 {
            let p = fsm.step(1.0 / 60.0, 0.5);
            assert_pose_finite(&p);
        }
        assert_eq!(fsm.clip(), DogAnimClip::HappyTailWag);
    }

    #[test]
    fn dog_all_clips_produce_finite_bounded_poses() {
        for clip in DogAnimClip::ALL {
            for i in 0..24 {
                let t = i as f32 * 0.12;
                let pose = eval_dog_pose(clip, t, t);
                assert_pose_finite(&pose);
                assert!(pose.root_offset_m[1].abs() <= 0.40);
                assert!(pose.root_pitch_rad.abs() <= 0.60);
            }
        }
        assert_eq!(DogAnimClip::TreelineLurk.id(), "treeline_lurk");
        assert_eq!(DogAnimClip::HappyTailWag.id(), "happy_tail_wag");
    }

    #[test]
    fn treeline_lurk_head_roll_is_continuous_across_zero_crossing() {
        let t_zero = PI / 1.1;
        let eps = 1.0e-3_f32;
        let before = eval_dog_pose(DogAnimClip::TreelineLurk, t_zero - eps, 0.0);
        let after = eval_dog_pose(DogAnimClip::TreelineLurk, t_zero + eps, 0.0);
        let roll_delta = (after.parts[DogPart::Head as usize].rot_rad[2]
            - before.parts[DogPart::Head as usize].rot_rad[2])
            .abs();
        assert!(
            roll_delta < 0.01,
            "TreelineLurk head roll snapped across zero: delta={roll_delta}"
        );
    }

    #[test]
    fn dog_fsm_sanitizes_non_finite_dt_and_distance() {
        let mut fsm = DogFsmState::new();
        fsm.set_clip(DogAnimClip::EchoChase);
        let p = fsm.step(f32::NAN, f32::NAN);
        assert_eq!(fsm.clip(), DogAnimClip::EchoChase);
        assert_pose_finite(&p);
        let p2 = fsm.step(f32::INFINITY, f32::NEG_INFINITY);
        assert_eq!(fsm.clip(), DogAnimClip::EchoChase);
        assert_pose_finite(&p2);
    }

    fn assert_pose_finite(pose: &DogRigPose) {
        assert!(pose.root_offset_m.iter().all(|v| v.is_finite()));
        assert!(pose.root_pitch_rad.is_finite());
        assert!(pose.root_roll_rad.is_finite());
        for part in &pose.parts {
            assert!(part.offset_m.iter().all(|v| v.is_finite()));
            assert!(part.rot_rad.iter().all(|v| v.is_finite()));
        }
    }
}
