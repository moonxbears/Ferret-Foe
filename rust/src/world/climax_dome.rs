//! Climax sequence set-pieces, pure-Rust ballistic shard/flutter simulation, and runtime
//! controller for `ObservationDome`'s `UpperGallery` finale (`Beats 3–8`).
//!
//! Pure-Rust constants, coordinate helpers, Bezier sticker flutter math, and fixed-size 24-slot
//! shard physics live above the Godot bridge with zero engine dependencies and are unit-tested
//! directly under `cargo test climax_dome`. The thin [`ClimaxDomeController`] mounts a single
//! sibling `ClimaxDomeSetPieces` subtree under `IslandWorld` (outside `ChaosProps`), uses zero
//! `StandardMaterial3D::new_gd()` calls, keeps `cast_shadow = OFF` on shards/decals/confetti/
//! balloons/stickers, performs zero heap allocations in `step`, and frees every node on
//! `shutdown()`.

use crate::game::story::{ClueMarkVariant, ShinyKind};
use crate::physics::tuning::COLLISION_LAYER_WORLD;
use crate::world::builders::{local_to_world, mat_ref};
use crate::world::landmarks::LandmarkId;
use crate::world::map::IslandMap;
use crate::world::materials::{MaterialKey, MaterialPalette};
use crate::world::mesh_cache::MeshCache;
use crate::world::story_decals::{
    STORY_DECAL_SHADER_PATH, STORY_DECAL_VIS_RANGE_M, attach_clue_sticker_node,
    build_story_decal_quad,
};
use crate::world::story_meshes::{build_control_console_buffer, build_shiny_hero_visual};
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::{
    ArrayMesh, BoxMesh, BoxShape3D, CollisionShape3D, Image, ImageTexture, Material,
    MeshInstance3D, Node, Node3D, ProjectSettings, QuadMesh, Resource, ResourceLoader, Shader,
    ShaderMaterial, StaticBody3D, Texture2D,
};
use godot::global::Error as GodotError;
use godot::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Total pre-allocated glass shard pool capacity for the Beat 7 console shatter (`12` hero + `12` micro).
pub const CLIMAX_SHARD_POOL_CAP: usize = 24;
/// Number of larger hero glass shards in the fixed pool (`0..CLIMAX_HERO_SHARD_COUNT`).
pub const CLIMAX_HERO_SHARD_COUNT: usize = 12;
/// Duration of the loose Beat 4 clue sticker flutter from the desk drawer to the ferret's nose (s).
pub const CLIMAX_STICKER_FLUTTER_SECS: f32 = 0.85;
/// Lateral sine flutter angular frequency for the loose Beat 4 clue sticker (rad/s).
pub const CLIMAX_STICKER_FLUTTER_FREQ_RAD_S: f32 = 9.2;
/// Outward drawer travel distance on Beat 4 (m).
pub const CLIMAX_DRAWER_SLIDE_DIST_M: f32 = 0.58;
/// Number of Dome cleaning bots expected on `UpperGallery` during Climax Beats 2–8.
pub const CLIMAX_DOME_BOT_COUNT: usize = 8;

/// Root node name mounted as a sibling under `IslandWorld` (outside `ChaosProps`).
pub const CLIMAX_DOME_SET_PIECES_ROOT_NAME: &str = "ClimaxDomeSetPieces";
/// Authored texture path for the Founder's desk treehouse sketch.
pub const TREEHOUSE_SKETCH_TEX_PATH: &str = "res://assets/world/textures/treehouse_sketch_albedo.png";

/// Canonical `ObservationDome` `UpperGallery` local-space coordinates (`y = 8.8`, top `9.05`, `r = 15.5`, `yaw = -1.9`).
pub const DOME_VENT_DUMP_LOCAL_M: [f32; 3] = [0.0, 12.2, 6.2];
/// Founder's glass desk base position on `UpperGallery`.
pub const DOME_DESK_LOCAL_M: [f32; 3] = [7.6, 9.05, -4.0];
/// Makeshift skate ramp base position aimed along a clear chord at `DOME_CONSOLE_LOCAL_M`.
pub const DOME_RAMP_LOCAL_M: [f32; 3] = [-8.0, 9.05, 5.0];
/// Shatterable master glass control console base position on `UpperGallery`.
pub const DOME_CONSOLE_LOCAL_M: [f32; 3] = [0.0, 9.05, 0.0];
/// Founder's authored stand / post-game crooked trophy seat position on `UpperGallery`.
pub const DOME_FOUNDER_LOCAL_M: [f32; 3] = [5.4, 9.05, -2.5];

const UPPER_GALLERY_TOP_Y_M: f32 = 9.05;
const GRAVITY_MPS2: f32 = 9.81;
const MAX_STEP_DT_SECS: f32 = 0.1;
const SHARD_BOUNCE_RESTITUTION: f32 = 0.34;
const SHARD_FLOOR_FRICTION: f32 = 0.76;
const SHARD_ANG_DAMP_ON_BOUNCE: f32 = 0.78;
const SHARD_SETTLE_SPEED_MPS: f32 = 0.18;
const SHARD_HALF_HEIGHT_M: f32 = 0.04;
const HERO_SHARD_LIFETIME_SECS: f32 = 12.0;
const MICRO_SHARD_LIFETIME_SECS: f32 = 5.5;
const DRAWER_SLIDE_RATE_PER_S: f32 = 2.6;
const AVALANCHE_DURATION_SECS: f32 = 1.15;
const STICKER_ARC_BASE_LIFT_M: f32 = 0.95;
const STICKER_ARC_DIST_SCALE: f32 = 0.14;
const STICKER_ARC_MAX_LIFT_M: f32 = 2.2;
const STICKER_FLUTTER_LAT_AMP_M: f32 = 0.16;
const STICKER_FLUTTER_VERT_AMP_M: f32 = 0.045;
const STICKER_LOCAL_ROLL_POS_M: [f32; 3] = [-0.28, 0.06, 0.04];
const STICKER_SIZE_M: f32 = 0.24;
const AVALANCHE_ITEM_COUNT: usize = 18;
const CONFETTI_RIBBON_COUNT: usize = 14;
const BALLOON_COUNT: usize = 10;
const SET_PIECE_VIS_RANGE_M: f32 = 140.0;
const DETAIL_VIS_RANGE_M: f32 = 95.0;
const CONSOLE_COLLIDER_SIZE_M: [f32; 3] = [2.60, 2.02, 1.05];
const VENT_GRATE_SIZE_M: [f32; 3] = [2.60, 0.16, 2.20];

/// Resolved world-space anchor points for `ObservationDome`'s climax finale (`Beats 3–8`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClimaxDomePoints {
    pub dome_origin: Vector3,
    pub dome_yaw: f32,
    pub floor_y_m: f32,
    pub vent_dump_pos: Vector3,
    pub desk_pos: Vector3,
    pub ramp_pos: Vector3,
    pub console_pos: Vector3,
    pub founder_pos: Vector3,
    pub ring_center_pos: Vector3,
}

impl ClimaxDomePoints {
    /// Compute canonical world-space climax anchor points from `LandmarkId::ObservationDome` and `map`.
    pub fn from_map(map: &IslandMap) -> Self {
        let spec = LandmarkId::ObservationDome.spec();
        let dome_origin = Vector3::new(spec.x, map.height(spec.x, spec.z), spec.z);
        let dome_yaw = spec.yaw;
        let to_world = |local: [f32; 3]| {
            local_to_world(dome_origin, dome_yaw, Vector3::new(local[0], local[1], local[2]))
        };
        let console_pos = to_world(DOME_CONSOLE_LOCAL_M);
        Self {
            dome_origin,
            dome_yaw,
            floor_y_m: dome_origin.y + UPPER_GALLERY_TOP_Y_M,
            vent_dump_pos: to_world(DOME_VENT_DUMP_LOCAL_M),
            desk_pos: to_world(DOME_DESK_LOCAL_M),
            ramp_pos: to_world(DOME_RAMP_LOCAL_M),
            console_pos,
            founder_pos: to_world(DOME_FOUNDER_LOCAL_M),
            ring_center_pos: console_pos,
        }
    }
}

/// Pure-Rust inverse of `builders::local_to_world` for zero-alloc world-to-dome-local conversion.
#[inline]
pub fn world_to_local_arr(origin: [f32; 3], yaw_rad: f32, world: [f32; 3]) -> [f32; 3] {
    let dx = world[0] - origin[0];
    let dy = world[1] - origin[1];
    let dz = world[2] - origin[2];
    let c = yaw_rad.cos();
    let s = yaw_rad.sin();
    [dx * c - dz * s, dy, dx * s + dz * c]
}

/// State machine for the Beat 4 loose clue sticker fluttering onto the ferret's nose.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StickerFlutterState {
    Inactive,
    Fluttering { elapsed_secs: f32, start: [f32; 3] },
    Attached,
}

/// Pure-Rust simulation state for one slot in the fixed 24-shard glass shatter pool.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClimaxShardSim {
    pub active: bool,
    pub is_hero: bool,
    pub pos: [f32; 3],
    pub vel: [f32; 3],
    pub rot: [f32; 3],
    pub ang_vel: [f32; 3],
    pub age_secs: f32,
    pub lifetime_secs: f32,
}

impl ClimaxShardSim {
    const fn inactive(is_hero: bool) -> Self {
        Self {
            active: false,
            is_hero,
            pos: [0.0; 3],
            vel: [0.0; 3],
            rot: [0.0; 3],
            ang_vel: [0.0; 3],
            age_secs: 0.0,
            lifetime_secs: if is_hero {
                HERO_SHARD_LIFETIME_SECS
            } else {
                MICRO_SHARD_LIFETIME_SECS
            },
        }
    }
}

#[inline]
fn sanitize_vec3(v: [f32; 3]) -> [f32; 3] {
    [
        if v[0].is_finite() { v[0] } else { 0.0 },
        if v[1].is_finite() { v[1] } else { 0.0 },
        if v[2].is_finite() { v[2] } else { 0.0 },
    ]
}

/// Evaluate the damped quadratic Bezier arc + `9.2 rad/s` sine flutter for the Beat 4 clue sticker.
///
/// Strictly returns `start` at `progress <= 0.0` and `target` at `progress >= 1.0`, guarding all
/// non-finite inputs so the visual node can never receive `NaN` or `Inf`.
pub fn eval_sticker_flutter_pos(start: [f32; 3], target: [f32; 3], progress: f32) -> [f32; 3] {
    let s = sanitize_vec3(start);
    let e = sanitize_vec3(target);
    let raw_t = if progress.is_finite() { progress } else { 0.0 };
    let t = raw_t.clamp(0.0, 1.0);
    if t <= 0.0 {
        return s;
    }
    if t >= 1.0 {
        return e;
    }

    let dx = e[0] - s[0];
    let dz = e[2] - s[2];
    let horiz_dist = dx.hypot(dz);
    let lift = (STICKER_ARC_BASE_LIFT_M + horiz_dist * STICKER_ARC_DIST_SCALE)
        .clamp(STICKER_ARC_BASE_LIFT_M, STICKER_ARC_MAX_LIFT_M);
    let mid = [
        (s[0] + e[0]) * 0.5,
        s[1].max(e[1]) + lift,
        (s[2] + e[2]) * 0.5,
    ];

    let omt = 1.0 - t;
    let bx = omt * omt * s[0] + 2.0 * omt * t * mid[0] + t * t * e[0];
    let by = omt * omt * s[1] + 2.0 * omt * t * mid[1] + t * t * e[1];
    let bz = omt * omt * s[2] + 2.0 * omt * t * mid[2] + t * t * e[2];

    let (perp_x, perp_z) = if horiz_dist > 1.0e-4 {
        (-dz / horiz_dist, dx / horiz_dist)
    } else {
        (1.0, 0.0)
    };
    let env = (t * PI).sin() * omt;
    let phase = t * CLIMAX_STICKER_FLUTTER_SECS * CLIMAX_STICKER_FLUTTER_FREQ_RAD_S;
    let lat = phase.sin() * STICKER_FLUTTER_LAT_AMP_M * env;
    let bob = (phase * 1.5).cos() * STICKER_FLUTTER_VERT_AMP_M * env;

    [bx + perp_x * lat, by + bob, bz + perp_z * lat]
}

/// Pure-Rust simulation state for `ObservationDome`'s Beats 3–8 finale set-pieces.
#[derive(Debug, Clone, PartialEq)]
pub struct ClimaxDomeSim {
    pub vent_dumped: bool,
    pub avalanche_progress: f32,
    pub drawer_open: bool,
    pub drawer_slide: f32,
    pub sticker_state: StickerFlutterState,
    pub console_shattered: bool,
    pub postgame_dressing: bool,
    pub shards: [ClimaxShardSim; CLIMAX_SHARD_POOL_CAP],
}

impl Default for ClimaxDomeSim {
    fn default() -> Self {
        Self::new()
    }
}

impl ClimaxDomeSim {
    /// Construct a reset finale simulation with all 24 shard slots pre-allocated (`12` hero + `12` micro).
    pub const fn new() -> Self {
        let mut shards = [ClimaxShardSim::inactive(false); CLIMAX_SHARD_POOL_CAP];
        let mut i = 0;
        while i < CLIMAX_HERO_SHARD_COUNT {
            shards[i] = ClimaxShardSim::inactive(true);
            i += 1;
        }
        Self {
            vent_dumped: false,
            avalanche_progress: 0.0,
            drawer_open: false,
            drawer_slide: 0.0,
            sticker_state: StickerFlutterState::Inactive,
            console_shattered: false,
            postgame_dressing: false,
            shards,
        }
    }

    /// Count currently active pooled glass shards.
    pub fn active_shard_count(&self) -> usize {
        self.shards.iter().filter(|s| s.active).count()
    }

    /// Count hero slots in the fixed shard pool (always `CLIMAX_HERO_SHARD_COUNT`).
    pub fn hero_slot_count(&self) -> usize {
        self.shards.iter().filter(|s| s.is_hero).count()
    }

    /// True once the Beat 4 loose clue sticker has finished fluttering onto the ferret's nose.
    pub const fn is_sticker_attached(&self) -> bool {
        matches!(self.sticker_state, StickerFlutterState::Attached)
    }

    /// Trigger the Beat 3 overhead vent hoard avalanche (idempotent).
    pub fn trigger_vent_dump(&mut self) {
        self.vent_dumped = true;
    }

    /// Open the Beat 4 desk top drawer and launch the loose clue sticker if not yet started.
    pub fn open_desk_drawer(&mut self, sticker_start_world: [f32; 3]) {
        self.drawer_open = true;
        if matches!(self.sticker_state, StickerFlutterState::Inactive) {
            self.sticker_state = StickerFlutterState::Fluttering {
                elapsed_secs: 0.0,
                start: sanitize_vec3(sticker_start_world),
            };
        }
    }

    /// Shatter the Beat 7 glass control console and burst all 24 pre-allocated shards outward.
    pub fn shatter_console(&mut self, console_world_pos: [f32; 3]) {
        if self.console_shattered {
            return;
        }
        self.console_shattered = true;
        let origin = sanitize_vec3(console_world_pos);
        for (idx, shard) in self.shards.iter_mut().enumerate() {
            let is_hero = idx < CLIMAX_HERO_SHARD_COUNT;
            let ring_idx = if is_hero {
                idx
            } else {
                idx - CLIMAX_HERO_SHARD_COUNT
            };
            let count = if is_hero {
                CLIMAX_HERO_SHARD_COUNT
            } else {
                CLIMAX_SHARD_POOL_CAP - CLIMAX_HERO_SHARD_COUNT
            };
            let phase = (ring_idx as f32 / count as f32) * TAU + if is_hero { 0.17 } else { 0.52 };
            let jitter = ((idx as f32 * 2.39996).sin() * 0.5 + 0.5).clamp(0.0, 1.0);
            let horiz_speed = if is_hero {
                3.4 + jitter * 3.8
            } else {
                4.8 + jitter * 5.6
            };
            let up_speed = if is_hero {
                3.2 + jitter * 2.9
            } else {
                4.6 + jitter * 4.2
            };
            let spawn_r = if is_hero { 0.55 } else { 0.35 };
            let spawn_y = if is_hero {
                1.05 + jitter * 0.55
            } else {
                1.35 + jitter * 0.50
            };

            shard.active = true;
            shard.is_hero = is_hero;
            shard.pos = [
                origin[0] + phase.cos() * spawn_r,
                origin[1] + spawn_y,
                origin[2] + phase.sin() * spawn_r,
            ];
            shard.vel = [
                phase.cos() * horiz_speed,
                up_speed,
                phase.sin() * horiz_speed,
            ];
            shard.rot = [jitter * 1.4, phase, (1.0 - jitter) * 1.2];
            shard.ang_vel = [
                4.0 + jitter * 5.5,
                (phase * 2.0).sin() * 6.5,
                -3.5 - (1.0 - jitter) * 5.0,
            ];
            shard.age_secs = 0.0;
            shard.lifetime_secs = if is_hero {
                HERO_SHARD_LIFETIME_SECS
            } else {
                MICRO_SHARD_LIFETIME_SECS
            };
        }
    }

    /// Toggle Beat 8 post-game celebration dressing visibility.
    pub fn set_postgame_dressing(&mut self, visible: bool) {
        self.postgame_dressing = visible;
    }

    /// Idempotently align simulation state with saved/loaded story progression flags.
    pub fn sync_from_story(
        &mut self,
        vent_dumped: bool,
        drawer_open: bool,
        console_shattered: bool,
        postgame: bool,
    ) {
        self.vent_dumped = vent_dumped;
        self.avalanche_progress = if vent_dumped { 1.0 } else { 0.0 };

        self.drawer_open = drawer_open;
        self.drawer_slide = if drawer_open { 1.0 } else { 0.0 };
        self.sticker_state = if drawer_open {
            StickerFlutterState::Attached
        } else {
            StickerFlutterState::Inactive
        };

        if !console_shattered {
            self.console_shattered = false;
            for (idx, shard) in self.shards.iter_mut().enumerate() {
                *shard = ClimaxShardSim::inactive(idx < CLIMAX_HERO_SHARD_COUNT);
            }
        } else if !self.console_shattered {
            self.console_shattered = true;
            for (idx, shard) in self.shards.iter_mut().enumerate() {
                *shard = ClimaxShardSim::inactive(idx < CLIMAX_HERO_SHARD_COUNT);
            }
        }

        self.postgame_dressing = postgame;
    }

    /// Advance drawer slide, avalanche tumble, sticker flutter, and 24 ballistic glass shards.
    ///
    /// Performs zero heap allocations and ignores non-finite or non-positive timesteps.
    pub fn step(&mut self, dt_secs: f32, floor_y_m: f32, nose_world_pos: [f32; 3]) {
        if !dt_secs.is_finite() || dt_secs <= 0.0 {
            return;
        }
        let dt = dt_secs.min(MAX_STEP_DT_SECS);
        let safe_floor_y = if floor_y_m.is_finite() {
            floor_y_m
        } else {
            0.0
        };
        let _ = sanitize_vec3(nose_world_pos);

        if self.vent_dumped && self.avalanche_progress < 1.0 {
            self.avalanche_progress =
                (self.avalanche_progress + dt / AVALANCHE_DURATION_SECS).clamp(0.0, 1.0);
        }

        let target_slide = if self.drawer_open { 1.0 } else { 0.0 };
        if self.drawer_slide < target_slide {
            self.drawer_slide = (self.drawer_slide + dt * DRAWER_SLIDE_RATE_PER_S).min(1.0);
        } else if self.drawer_slide > target_slide {
            self.drawer_slide = (self.drawer_slide - dt * DRAWER_SLIDE_RATE_PER_S).max(0.0);
        }
        self.drawer_slide = self.drawer_slide.clamp(0.0, 1.0);

        if let StickerFlutterState::Fluttering {
            elapsed_secs,
            start,
        } = self.sticker_state
        {
            let next = elapsed_secs + dt;
            if next >= CLIMAX_STICKER_FLUTTER_SECS {
                self.sticker_state = StickerFlutterState::Attached;
            } else {
                self.sticker_state = StickerFlutterState::Fluttering {
                    elapsed_secs: next,
                    start,
                };
            }
        }

        let min_center_y = safe_floor_y + SHARD_HALF_HEIGHT_M;
        for shard in &mut self.shards {
            if !shard.active {
                continue;
            }
            shard.age_secs += dt;
            if shard.age_secs >= shard.lifetime_secs {
                shard.active = false;
                continue;
            }
            shard.vel[1] -= GRAVITY_MPS2 * dt;
            shard.pos[0] += shard.vel[0] * dt;
            shard.pos[1] += shard.vel[1] * dt;
            shard.pos[2] += shard.vel[2] * dt;

            if shard.pos[1] < min_center_y {
                shard.pos[1] = min_center_y;
                if shard.vel[1] < 0.0 {
                    shard.vel[1] = -shard.vel[1] * SHARD_BOUNCE_RESTITUTION;
                    if shard.vel[1] < SHARD_SETTLE_SPEED_MPS {
                        shard.vel[1] = 0.0;
                    }
                    shard.vel[0] *= SHARD_FLOOR_FRICTION;
                    shard.vel[2] *= SHARD_FLOOR_FRICTION;
                    shard.ang_vel[0] *= SHARD_ANG_DAMP_ON_BOUNCE;
                    shard.ang_vel[1] *= SHARD_ANG_DAMP_ON_BOUNCE;
                    shard.ang_vel[2] *= SHARD_ANG_DAMP_ON_BOUNCE;
                    if shard.vel[0].abs() < SHARD_SETTLE_SPEED_MPS
                        && shard.vel[2].abs() < SHARD_SETTLE_SPEED_MPS
                        && shard.vel[1] == 0.0
                    {
                        shard.vel[0] = 0.0;
                        shard.vel[2] = 0.0;
                        shard.ang_vel = [0.0; 3];
                    }
                }
            }

            shard.rot[0] += shard.ang_vel[0] * dt;
            shard.rot[1] += shard.ang_vel[1] * dt;
            shard.rot[2] += shard.ang_vel[2] * dt;
        }
    }

    /// Evaluate the current world-space position of the loose Beat 4 clue sticker, if visible.
    pub fn current_sticker_world_pos(&self, nose_world_pos: [f32; 3]) -> Option<[f32; 3]> {
        let nose = sanitize_vec3(nose_world_pos);
        match self.sticker_state {
            StickerFlutterState::Inactive => None,
            StickerFlutterState::Fluttering {
                elapsed_secs,
                start,
            } => Some(eval_sticker_flutter_pos(
                start,
                nose,
                elapsed_secs / CLIMAX_STICKER_FLUTTER_SECS,
            )),
            StickerFlutterState::Attached => Some(nose),
        }
    }
}

#[derive(Clone)]
struct AvalancheItemSlot {
    node: Gd<Node3D>,
    start_local: Vector3,
    end_local: Vector3,
    end_rot: Vector3,
    spin_rate: Vector3,
    delay_frac: f32,
}

/// Thin Godot runtime controller owning `ObservationDome`'s `ClimaxDomeSetPieces` subtree.
pub struct ClimaxDomeController {
    sim: ClimaxDomeSim,
    points: ClimaxDomePoints,
    root: Option<Gd<Node3D>>,
    vent_grate: Option<Gd<StaticBody3D>>,
    vent_grate_saved_layers: Option<(u32, u32)>,
    avalanche_root: Option<Gd<Node3D>>,
    avalanche_items: Vec<AvalancheItemSlot>,
    top_drawer: Option<Gd<Node3D>>,
    loose_sticker: Option<Gd<MeshInstance3D>>,
    console_visual: Option<Gd<Node3D>>,
    console_body: Option<Gd<StaticBody3D>>,
    console_saved_layers: Option<(u32, u32)>,
    shard_nodes: [Option<Gd<MeshInstance3D>>; CLIMAX_SHARD_POOL_CAP],
    last_shard_visible: [bool; CLIMAX_SHARD_POOL_CAP],
    postgame_root: Option<Gd<Node3D>>,
    last_avalanche_applied: f32,
    last_drawer_slide_applied: f32,
    last_sticker_visible: bool,
}

impl Default for ClimaxDomeController {
    fn default() -> Self {
        Self::new()
    }
}

impl ClimaxDomeController {
    /// Construct an unmounted controller handle.
    pub const fn new() -> Self {
        const NONE_SHARD: Option<Gd<MeshInstance3D>> = None;
        Self {
            sim: ClimaxDomeSim::new(),
            points: ClimaxDomePoints {
                dome_origin: Vector3::ZERO,
                dome_yaw: 0.0,
                floor_y_m: UPPER_GALLERY_TOP_Y_M,
                vent_dump_pos: Vector3::ZERO,
                desk_pos: Vector3::ZERO,
                ramp_pos: Vector3::ZERO,
                console_pos: Vector3::ZERO,
                founder_pos: Vector3::ZERO,
                ring_center_pos: Vector3::ZERO,
            },
            root: None,
            vent_grate: None,
            vent_grate_saved_layers: None,
            avalanche_root: None,
            avalanche_items: Vec::new(),
            top_drawer: None,
            loose_sticker: None,
            console_visual: None,
            console_body: None,
            console_saved_layers: None,
            shard_nodes: [NONE_SHARD; CLIMAX_SHARD_POOL_CAP],
            last_shard_visible: [false; CLIMAX_SHARD_POOL_CAP],
            postgame_root: None,
            last_avalanche_applied: -1.0,
            last_drawer_slide_applied: -1.0,
            last_sticker_visible: false,
        }
    }

    /// Mount `ClimaxDomeSetPieces` directly beneath `root` (`IslandWorld`, outside `ChaosProps`).
    pub fn mount(
        root: &mut Gd<Node3D>,
        map: &IslandMap,
        mats: &MaterialPalette,
        mc: &MeshCache,
        clue_mark: ClueMarkVariant,
    ) -> Result<Self, String> {
        let points = ClimaxDomePoints::from_map(map);
        let mut set_root = Node3D::new_alloc();
        set_root.set_name(CLIMAX_DOME_SET_PIECES_ROOT_NAME);
        set_root.set_position(points.dome_origin);
        set_root.set_rotation(Vector3::new(0.0, points.dome_yaw, 0.0));

        let build_res = (|| -> Result<Self, String> {
            let (vent_grate, vent_grate_saved_layers) = build_vent_dump_grate(&mut set_root, mats);
            let (avalanche_root, avalanche_items) =
                build_hoard_avalanche_pool(&mut set_root, mats, mc)?;
            let (top_drawer, loose_sticker) =
                build_founder_desk(&mut set_root, mats, mc, clue_mark)?;
            build_climax_skate_ramp(&mut set_root, mats, mc);
            let (console_visual, console_body, console_saved_layers, shard_nodes) =
                build_control_console_and_shards(&mut set_root, mats, mc);
            let postgame_root = build_postgame_dressing(&mut set_root, mats, mc);

            Ok(Self {
                sim: ClimaxDomeSim::new(),
                points,
                root: Some(set_root.clone()),
                vent_grate: Some(vent_grate),
                vent_grate_saved_layers: Some(vent_grate_saved_layers),
                avalanche_root: Some(avalanche_root),
                avalanche_items,
                top_drawer: Some(top_drawer),
                loose_sticker: Some(loose_sticker),
                console_visual: Some(console_visual),
                console_body: Some(console_body),
                console_saved_layers: Some(console_saved_layers),
                shard_nodes,
                last_shard_visible: [false; CLIMAX_SHARD_POOL_CAP],
                postgame_root: Some(postgame_root),
                last_avalanche_applied: -1.0,
                last_drawer_slide_applied: -1.0,
                last_sticker_visible: false,
            })
        })();

        let mut controller = match build_res {
            Ok(ctrl) => ctrl,
            Err(err) => {
                set_root.free();
                return Err(err);
            }
        };

        root.add_child(&set_root.upcast::<Node>());
        controller.apply_static_visibility();
        Ok(controller)
    }

    /// Advance dynamic drawer slide, avalanche tumble, loose sticker flutter, and 24 shards.
    ///
    /// Performs zero heap allocations.
    pub fn step(&mut self, dt_secs: f32, nose_world_pos: Vector3) {
        let nose = [nose_world_pos.x, nose_world_pos.y, nose_world_pos.z];
        self.sim.step(dt_secs, self.points.floor_y_m, nose);

        if (self.sim.drawer_slide - self.last_drawer_slide_applied).abs() > 1.0e-5
            && let Some(drawer) = self.top_drawer.as_mut()
            && drawer.is_instance_valid()
        {
            self.last_drawer_slide_applied = self.sim.drawer_slide;
            let slide_z = self.sim.drawer_slide * CLIMAX_DRAWER_SLIDE_DIST_M;
            drawer.set_position(Vector3::new(0.0, 0.72, 0.16 + slide_z));
        }

        if self.sim.vent_dumped && (self.sim.avalanche_progress - self.last_avalanche_applied).abs() > 1.0e-5 {
            self.apply_avalanche_poses();
        }

        let origin = [
            self.points.dome_origin.x,
            self.points.dome_origin.y,
            self.points.dome_origin.z,
        ];
        if let Some(world_pos) = self.sim.current_sticker_world_pos(nose) {
            if let Some(sticker) = self.loose_sticker.as_mut()
                && sticker.is_instance_valid()
            {
                let lp = world_to_local_arr(origin, self.points.dome_yaw, world_pos);
                if !self.last_sticker_visible {
                    sticker.set_visible(true);
                    self.last_sticker_visible = true;
                }
                sticker.set_position(Vector3::new(lp[0], lp[1], lp[2]));
                let rot_t = match self.sim.sticker_state {
                    StickerFlutterState::Fluttering { elapsed_secs, .. } => {
                        (elapsed_secs * CLIMAX_STICKER_FLUTTER_FREQ_RAD_S).sin() * 0.45
                    }
                    _ => 0.0,
                };
                sticker.set_rotation(Vector3::new(rot_t * 0.35, rot_t, rot_t * 0.5));
            }
        } else if self.last_sticker_visible {
            self.last_sticker_visible = false;
            if let Some(sticker) = self.loose_sticker.as_mut()
                && sticker.is_instance_valid()
            {
                sticker.set_visible(false);
            }
        }

        for (idx, shard_sim) in self.sim.shards.iter().enumerate() {
            let was_vis = self.last_shard_visible[idx];
            if !shard_sim.active && !was_vis {
                continue;
            }
            let Some(Some(node)) = self.shard_nodes.get_mut(idx) else {
                continue;
            };
            if !node.is_instance_valid() {
                self.last_shard_visible[idx] = false;
                continue;
            }
            if was_vis != shard_sim.active {
                node.set_visible(shard_sim.active);
                self.last_shard_visible[idx] = shard_sim.active;
            }
            if shard_sim.active {
                let lp = world_to_local_arr(origin, self.points.dome_yaw, shard_sim.pos);
                node.set_position(Vector3::new(lp[0], lp[1], lp[2]));
                node.set_rotation(Vector3::new(
                    shard_sim.rot[0],
                    shard_sim.rot[1],
                    shard_sim.rot[2],
                ));
            }
        }
    }

    /// Trigger the Beat 3 overhead vent hoard dump.
    pub fn trigger_vent_dump(&mut self) {
        self.sim.trigger_vent_dump();
        self.apply_static_visibility();
        self.apply_avalanche_poses();
    }

    /// Open the Beat 4 Founder's desk top drawer and flutter the loose clue sticker toward the nose.
    pub fn open_desk_drawer(&mut self) {
        let start_local = Vector3::new(
            DOME_DESK_LOCAL_M[0] + STICKER_LOCAL_ROLL_POS_M[0],
            DOME_DESK_LOCAL_M[1] + 0.84,
            DOME_DESK_LOCAL_M[2] + 0.48,
        );
        let start_w = local_to_world(self.points.dome_origin, self.points.dome_yaw, start_local);
        self.sim.open_desk_drawer([start_w.x, start_w.y, start_w.z]);
    }

    /// Shatter the Beat 7 glass control console and burst all 24 pre-allocated pooled glass shards.
    pub fn shatter_console(&mut self) {
        let c = self.points.console_pos;
        self.sim.shatter_console([c.x, c.y, c.z]);
        self.apply_static_visibility();
        self.step_shards_visual_only();
    }

    /// Toggle Beat 8 post-game celebration dressing (crooked trophy seat, confetti ribbons, balloons).
    pub fn set_postgame_dressing(&mut self, visible: bool) {
        self.sim.set_postgame_dressing(visible);
        self.apply_static_visibility();
    }

    /// Idempotently sync every Beat 3–8 visual/collision state from saved story flags.
    pub fn sync_from_story(
        &mut self,
        vent_dumped: bool,
        drawer_open: bool,
        console_shattered: bool,
        postgame: bool,
    ) {
        self.sim
            .sync_from_story(vent_dumped, drawer_open, console_shattered, postgame);
        self.last_avalanche_applied = -1.0;
        self.apply_static_visibility();
        if let Some(drawer) = self.top_drawer.as_mut()
            && drawer.is_instance_valid()
        {
            drawer.set_position(Vector3::new(
                0.0,
                0.72,
                0.16 + self.sim.drawer_slide * CLIMAX_DRAWER_SLIDE_DIST_M,
            ));
        }
        if vent_dumped {
            self.apply_avalanche_poses();
        }
        if !drawer_open {
            self.last_sticker_visible = false;
            if let Some(sticker) = self.loose_sticker.as_mut()
                && sticker.is_instance_valid()
            {
                sticker.set_visible(false);
            }
        }
        self.step_shards_visual_only();
    }

    /// Write current Beat 3–8 finale flags into a decoupled world-story sync snapshot.
    pub fn export_sync_state(
        &self,
        out: &mut crate::world::story_overlay::WorldStorySyncSnapshot,
    ) {
        out.climax_vent_dumped = self.sim.vent_dumped;
        out.climax_drawer_open = self.sim.drawer_open;
        out.climax_console_shattered = self.sim.console_shattered;
        out.climax_postgame_dressing = self.sim.postgame_dressing;
    }

    /// Mirror Host-authoritative finale flags from a decoupled world-story sync snapshot.
    pub fn apply_sync_state(
        &mut self,
        snap: &crate::world::story_overlay::WorldStorySyncSnapshot,
    ) {
        self.sync_from_story(
            snap.climax_vent_dumped,
            snap.climax_drawer_open,
            snap.climax_console_shattered,
            snap.climax_postgame_dressing,
        );
    }

    /// Detach and free `ClimaxDomeSetPieces` and all pooled child handles (`0` orphans).
    pub fn shutdown(&mut self) {
        self.vent_grate = None;
        self.vent_grate_saved_layers = None;
        self.avalanche_root = None;
        self.avalanche_items.clear();
        self.top_drawer = None;
        self.loose_sticker = None;
        self.console_visual = None;
        self.console_body = None;
        self.console_saved_layers = None;
        for slot in &mut self.shard_nodes {
            *slot = None;
        }
        self.postgame_root = None;
        if let Some(node) = self.root.take() {
            free_detached_node(node);
        }
        self.last_avalanche_applied = -1.0;
    }

    /// Canonical world-space anchor points for `ObservationDome`'s finale.
    pub const fn world_points(&self) -> &ClimaxDomePoints {
        &self.points
    }

    /// True once the Beat 3 overhead vent hoard has been dumped.
    pub const fn is_vent_dumped(&self) -> bool {
        self.sim.vent_dumped
    }

    /// True once the Beat 4 Founder's desk top drawer is open.
    pub const fn is_drawer_open(&self) -> bool {
        self.sim.drawer_open
    }

    /// True once the Beat 4 loose clue sticker has attached to the ferret's nose.
    pub const fn is_sticker_attached(&self) -> bool {
        self.sim.is_sticker_attached()
    }

    /// True once the Beat 7 glass control console has been shattered.
    pub const fn is_console_shattered(&self) -> bool {
        self.sim.console_shattered
    }

    /// Fixed shard pool capacity (`24`).
    pub const fn shard_pool_cap(&self) -> usize {
        CLIMAX_SHARD_POOL_CAP
    }

    /// Number of currently active pooled glass shards.
    pub fn active_shard_count(&self) -> usize {
        self.sim.active_shard_count()
    }

    /// True when Beat 8 post-game celebration dressing is visible.
    pub const fn is_postgame_dressing_visible(&self) -> bool {
        self.sim.postgame_dressing
    }

    /// True while the `ClimaxDomeSetPieces` root node is alive.
    pub fn is_mounted(&self) -> bool {
        self.root.as_ref().is_some_and(Gd::is_instance_valid)
    }

    fn apply_static_visibility(&mut self) {
        let grate_active = !self.sim.vent_dumped;
        set_static_body_active(
            &mut self.vent_grate,
            self.vent_grate_saved_layers,
            grate_active,
        );
        if let Some(av) = self.avalanche_root.as_mut()
            && av.is_instance_valid()
        {
            av.set_visible(self.sim.vent_dumped);
        }

        let console_intact = !self.sim.console_shattered;
        if let Some(vis) = self.console_visual.as_mut()
            && vis.is_instance_valid()
        {
            vis.set_visible(console_intact);
        }
        set_static_body_active(
            &mut self.console_body,
            self.console_saved_layers,
            console_intact,
        );

        if let Some(pg) = self.postgame_root.as_mut()
            && pg.is_instance_valid()
        {
            pg.set_visible(self.sim.postgame_dressing);
        }
    }

    fn apply_avalanche_poses(&mut self) {
        let prog = self.sim.avalanche_progress;
        self.last_avalanche_applied = prog;
        for slot in &mut self.avalanche_items {
            if !slot.node.is_instance_valid() {
                continue;
            }
            let span = (1.0 - slot.delay_frac).max(0.15);
            let t = ((prog - slot.delay_frac) / span).clamp(0.0, 1.0);
            let ease = 1.0 - (1.0 - t) * (1.0 - t);
            let bounce = if t > 0.72 {
                ((t - 0.72) / 0.28 * PI).sin() * 0.22
            } else {
                0.0
            };
            let pos = slot.start_local.lerp(slot.end_local, ease) + Vector3::new(0.0, bounce, 0.0);
            slot.node.set_position(pos);
            let spin = 1.0 - ease;
            slot.node.set_rotation(slot.end_rot + slot.spin_rate * spin);
        }
    }

    fn step_shards_visual_only(&mut self) {
        let origin = [
            self.points.dome_origin.x,
            self.points.dome_origin.y,
            self.points.dome_origin.z,
        ];
        for (idx, shard_sim) in self.sim.shards.iter().enumerate() {
            let Some(Some(node)) = self.shard_nodes.get_mut(idx) else {
                continue;
            };
            if !node.is_instance_valid() {
                continue;
            }
            node.set_visible(shard_sim.active);
            if shard_sim.active {
                let lp = world_to_local_arr(origin, self.points.dome_yaw, shard_sim.pos);
                node.set_position(Vector3::new(lp[0], lp[1], lp[2]));
                node.set_rotation(Vector3::new(
                    shard_sim.rot[0],
                    shard_sim.rot[1],
                    shard_sim.rot[2],
                ));
            }
        }
    }
}

fn free_detached_node(mut node: Gd<Node3D>) {
    if !node.is_instance_valid() {
        return;
    }
    if let Some(mut parent) = node.get_parent() {
        parent.remove_child(&node);
    }
    node.queue_free();
}

fn set_static_body_active(
    slot: &mut Option<Gd<StaticBody3D>>,
    saved_layers: Option<(u32, u32)>,
    active: bool,
) {
    let Some(body) = slot.as_mut() else {
        return;
    };
    if !body.is_instance_valid() {
        return;
    }
    body.set_visible(active);
    if active {
        let (layer, mask) = saved_layers.unwrap_or((COLLISION_LAYER_WORLD, COLLISION_LAYER_WORLD));
        body.set_collision_layer(layer);
        body.set_collision_mask(mask);
    } else {
        body.set_collision_layer(0);
        body.set_collision_mask(0);
    }
}

fn add_mesh_child(
    parent: &mut Gd<Node3D>,
    name: &str,
    mesh: &Gd<ArrayMesh>,
    mat: &Gd<Material>,
    pos: Vector3,
    rot: Vector3,
    scale: Vector3,
    cast_shadow: bool,
    vis_range_end_m: f32,
) -> Gd<MeshInstance3D> {
    let mut mi = MeshInstance3D::new_alloc();
    mi.set_name(name);
    mi.set_mesh(mesh);
    mi.set_material_override(mat);
    mi.set_position(pos);
    mi.set_rotation(rot);
    mi.set_scale(scale);
    if !cast_shadow {
        mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    }
    mi.set_visibility_range_end(vis_range_end_m);
    parent.add_child(&mi);
    mi
}

fn build_vent_dump_grate(
    parent: &mut Gd<Node3D>,
    mats: &MaterialPalette,
) -> (Gd<StaticBody3D>, (u32, u32)) {
    let vent_mat = mat_ref(mats, MaterialKey::VentMetal);
    let mut body = StaticBody3D::new_alloc();
    body.set_name("VentDumpGrate");
    body.set_position(Vector3::new(
        DOME_VENT_DUMP_LOCAL_M[0],
        DOME_VENT_DUMP_LOCAL_M[1],
        DOME_VENT_DUMP_LOCAL_M[2],
    ));
    body.set_collision_layer(COLLISION_LAYER_WORLD);
    body.set_collision_mask(COLLISION_LAYER_WORLD);

    let mut frame_mesh = BoxMesh::new_gd();
    frame_mesh.set_size(Vector3::new(
        VENT_GRATE_SIZE_M[0],
        VENT_GRATE_SIZE_M[1],
        VENT_GRATE_SIZE_M[2],
    ));
    let mut frame_mi = MeshInstance3D::new_alloc();
    frame_mi.set_name("GratePanel");
    frame_mi.set_mesh(&frame_mesh);
    frame_mi.set_material_override(&vent_mat);
    frame_mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    frame_mi.set_visibility_range_end(SET_PIECE_VIS_RANGE_M);
    body.add_child(&frame_mi);

    let mut shape = BoxShape3D::new_gd();
    shape.set_size(Vector3::new(
        VENT_GRATE_SIZE_M[0],
        VENT_GRATE_SIZE_M[1],
        VENT_GRATE_SIZE_M[2],
    ));
    let mut cs = CollisionShape3D::new_alloc();
    cs.set_name("Collision");
    cs.set_shape(&shape);
    body.add_child(&cs);

    parent.add_child(&body);
    (body, (COLLISION_LAYER_WORLD, COLLISION_LAYER_WORLD))
}

fn build_hoard_avalanche_pool(
    parent: &mut Gd<Node3D>,
    mats: &MaterialPalette,
    mc: &MeshCache,
) -> Result<(Gd<Node3D>, Vec<AvalancheItemSlot>), String> {
    let mut av_root = Node3D::new_alloc();
    av_root.set_name("HoardAvalanche");
    av_root.set_visible(false);

    let start_origin = Vector3::new(
        DOME_VENT_DUMP_LOCAL_M[0],
        DOME_VENT_DUMP_LOCAL_M[1] - 0.15,
        DOME_VENT_DUMP_LOCAL_M[2],
    );
    let mut slots = Vec::with_capacity(AVALANCHE_ITEM_COUNT);

    let res = (|| -> Result<(), String> {
        // 4 Shiny visual replicas (canonical story heroes).
        for (i, shiny) in ShinyKind::ALL.into_iter().enumerate() {
            let mut node = build_shiny_hero_visual(shiny, mats, mc);
            node.set_name(&format!("AvalancheShiny_{}", shiny.id()));
            let angle = i as f32 * FRAC_PI_2 + 0.4;
            let end = Vector3::new(
                DOME_VENT_DUMP_LOCAL_M[0] + angle.cos() * 1.45,
                UPPER_GALLERY_TOP_Y_M + 0.24,
                DOME_VENT_DUMP_LOCAL_M[2] + angle.sin() * 1.35,
            );
            let start = start_origin + Vector3::new(angle.cos() * 0.45, 0.0, angle.sin() * 0.40);
            node.set_position(start);
            av_root.add_child(&node);
            slots.push(AvalancheItemSlot {
                node,
                start_local: start,
                end_local: end,
                end_rot: Vector3::new(0.18, angle, -0.22),
                spin_rate: Vector3::new(4.2, 5.1, 3.6),
                delay_frac: i as f32 * 0.06,
            });
        }

        // 4 taped kid drawings from story_print_atlas.png (shadowless).
        for i in 0..4usize {
            let uv_x = (i % 2) as f32 * 0.5;
            let uv_y = (i / 2) as f32 * 0.25 + 0.5;
            let mut quad = build_story_decal_quad(
                &format!("AvalancheDrawing_{i:02}"),
                Vector2::new(0.55, 0.42),
                [uv_x, uv_y, 0.5, 0.25],
                0.0,
            )?;
            let angle = i as f32 * FRAC_PI_2 + 1.05;
            let r = 2.0 + (i % 2) as f32 * 0.6;
            let end = Vector3::new(
                DOME_VENT_DUMP_LOCAL_M[0] + angle.cos() * r,
                UPPER_GALLERY_TOP_Y_M + 0.03 + i as f32 * 0.01,
                DOME_VENT_DUMP_LOCAL_M[2] + angle.sin() * r,
            );
            let start = start_origin + Vector3::new(angle.cos() * 0.35, 0.1, angle.sin() * 0.30);
            quad.set_position(start);
            let n3d = quad.upcast::<Node3D>();
            av_root.add_child(&n3d);
            slots.push(AvalancheItemSlot {
                node: n3d.clone(),
                start_local: start,
                end_local: end,
                end_rot: Vector3::new(-FRAC_PI_2, angle, 0.12),
                spin_rate: Vector3::new(2.8, 3.2, 2.4),
                delay_frac: 0.08 + i as f32 * 0.05,
            });
        }

        // 5 pink flamingo feathers (shadowless).
        let flamingo_mat = mat_ref(mats, MaterialKey::FlamingoPink);
        for i in 0..5usize {
            let mut holder = Node3D::new_alloc();
            holder.set_name(&format!("AvalancheFeather_{i:02}"));
            add_mesh_child(
                &mut holder,
                "Plume",
                &mc.box_unit,
                &flamingo_mat,
                Vector3::ZERO,
                Vector3::ZERO,
                Vector3::new(0.11, 0.015, 0.34),
                false,
                DETAIL_VIS_RANGE_M,
            );
            let angle = i as f32 * (TAU / 5.0) + 0.25;
            let r = 1.65 + (i % 3) as f32 * 0.62;
            let end = Vector3::new(
                DOME_VENT_DUMP_LOCAL_M[0] + angle.cos() * r,
                UPPER_GALLERY_TOP_Y_M + 0.03,
                DOME_VENT_DUMP_LOCAL_M[2] + angle.sin() * r,
            );
            let start = start_origin + Vector3::new(angle.cos() * 0.50, 0.2, angle.sin() * 0.45);
            holder.set_position(start);
            av_root.add_child(&holder);
            slots.push(AvalancheItemSlot {
                node: holder,
                start_local: start,
                end_local: end,
                end_rot: Vector3::new(0.05, angle + 0.4, 0.04),
                spin_rate: Vector3::new(1.8, 4.5, 2.2),
                delay_frac: 0.14 + i as f32 * 0.05,
            });
        }

        // 5 hoard scraps (cardboard, brass, rust, plank).
        let scrap_keys = [
            MaterialKey::CardboardBox,
            MaterialKey::BrassTrim,
            MaterialKey::RustIron,
            MaterialKey::WoodPlank,
            MaterialKey::CardboardBox,
        ];
        for (i, key) in scrap_keys.into_iter().enumerate() {
            let mut holder = Node3D::new_alloc();
            holder.set_name(&format!("AvalancheScrap_{i:02}"));
            let mat = mat_ref(mats, key);
            let mesh = if i % 2 == 0 { &mc.box_unit } else { &mc.cyl_8 };
            let scale = if i % 2 == 0 {
                Vector3::new(0.38, 0.22, 0.30)
            } else {
                Vector3::new(0.24, 0.16, 0.24)
            };
            add_mesh_child(
                &mut holder,
                "Piece",
                mesh,
                &mat,
                Vector3::ZERO,
                Vector3::ZERO,
                scale,
                false,
                DETAIL_VIS_RANGE_M,
            );
            let angle = i as f32 * (TAU / 5.0) + 0.9;
            let r = 1.2 + (i % 2) as f32 * 0.85;
            let end = Vector3::new(
                DOME_VENT_DUMP_LOCAL_M[0] + angle.cos() * r,
                UPPER_GALLERY_TOP_Y_M + scale.y * 0.5,
                DOME_VENT_DUMP_LOCAL_M[2] + angle.sin() * r,
            );
            let start = start_origin + Vector3::new(angle.cos() * 0.42, 0.05, angle.sin() * 0.42);
            holder.set_position(start);
            av_root.add_child(&holder);
            slots.push(AvalancheItemSlot {
                node: holder,
                start_local: start,
                end_local: end,
                end_rot: Vector3::new(0.12 * i as f32, angle, -0.15),
                spin_rate: Vector3::new(3.8, 3.1, 4.4),
                delay_frac: i as f32 * 0.04,
            });
        }
        Ok(())
    })();

    if let Err(err) = res {
        av_root.free();
        return Err(err);
    }

    parent.add_child(&av_root);
    Ok((av_root, slots))
}

fn load_resource<T: Inherits<Resource>>(res_path: &str) -> Result<Gd<T>, String> {
    let mut loader = ResourceLoader::singleton();
    let res = loader
        .load(res_path)
        .ok_or_else(|| format!("Missing climax asset '{res_path}'"))?;
    res.try_cast::<T>()
        .map_err(|_| format!("Climax asset '{res_path}' has unexpected resource type"))
}

fn load_texture_res(res_path: &str) -> Result<Gd<Texture2D>, String> {
    let mut loader = ResourceLoader::singleton();
    if loader.exists(res_path)
        && let Some(res) = loader.load(res_path)
        && let Ok(tex) = res.try_cast::<Texture2D>()
    {
        return Ok(tex);
    }
    let abs = ProjectSettings::singleton().globalize_path(res_path);
    let mut img = Image::load_from_file(&abs)
        .ok_or_else(|| format!("Missing or unreadable climax texture '{res_path}'"))?;
    let mip_err = img.generate_mipmaps();
    if mip_err != GodotError::OK {
        return Err(format!(
            "Failed to generate mipmaps for climax texture '{res_path}': {mip_err:?}"
        ));
    }
    let tex = ImageTexture::create_from_image(&img)
        .ok_or_else(|| format!("Failed to upload climax texture '{res_path}'"))?;
    Ok(tex.upcast::<Texture2D>())
}

fn make_treehouse_sketch_material() -> Result<Gd<ShaderMaterial>, String> {
    let shader = load_resource::<Shader>(STORY_DECAL_SHADER_PATH)?;
    let tex = load_texture_res(TREEHOUSE_SKETCH_TEX_PATH)?;
    let mut mat = ShaderMaterial::new_gd();
    mat.set_shader(&shader);
    mat.set_shader_parameter("atlas_tex", &tex.to_variant());
    mat.set_shader_parameter("uv_rect", &Vector4::new(0.0, 0.0, 1.0, 1.0).to_variant());
    mat.set_shader_parameter("frost_tint", &0.0_f32.to_variant());
    Ok(mat)
}

fn build_founder_desk(
    parent: &mut Gd<Node3D>,
    mats: &MaterialPalette,
    mc: &MeshCache,
    clue_mark: ClueMarkVariant,
) -> Result<(Gd<Node3D>, Gd<MeshInstance3D>), String> {
    let steel_dark = mat_ref(mats, MaterialKey::SteelDark);
    let glass_cyan = mat_ref(mats, MaterialKey::GlassCyan);
    let cardboard = mat_ref(mats, MaterialKey::CardboardBox);

    let mut desk = Node3D::new_alloc();
    desk.set_name("FounderDesk");
    desk.set_position(Vector3::new(
        DOME_DESK_LOCAL_M[0],
        DOME_DESK_LOCAL_M[1],
        DOME_DESK_LOCAL_M[2],
    ));
    desk.set_rotation(Vector3::new(0.0, -0.58, 0.0));

    // Glass tabletop + collider.
    let mut desk_body = StaticBody3D::new_alloc();
    desk_body.set_name("DeskBody");
    desk_body.set_collision_layer(COLLISION_LAYER_WORLD);
    desk_body.set_collision_mask(COLLISION_LAYER_WORLD);
    let mut top_shape = BoxShape3D::new_gd();
    top_shape.set_size(Vector3::new(1.85, 0.92, 0.95));
    let mut cs = CollisionShape3D::new_alloc();
    cs.set_name("Collision");
    cs.set_position(Vector3::new(0.0, 0.46, 0.0));
    cs.set_shape(&top_shape);
    desk_body.add_child(&cs);
    desk.add_child(&desk_body);

    add_mesh_child(
        &mut desk,
        "GlassTop",
        &mc.box_unit,
        &glass_cyan,
        Vector3::new(0.0, 0.90, 0.0),
        Vector3::ZERO,
        Vector3::new(1.85, 0.06, 0.95),
        true,
        SET_PIECE_VIS_RANGE_M,
    );
    for (name, x) in [("LegL", -0.82), ("LegR", 0.82)] {
        add_mesh_child(
            &mut desk,
            name,
            &mc.box_unit,
            &steel_dark,
            Vector3::new(x, 0.44, 0.0),
            Vector3::ZERO,
            Vector3::new(0.10, 0.88, 0.84),
            true,
            SET_PIECE_VIS_RANGE_M,
        );
    }
    add_mesh_child(
        &mut desk,
        "ModestyPanel",
        &mc.box_unit,
        &steel_dark,
        Vector3::new(0.0, 0.56, -0.38),
        Vector3::ZERO,
        Vector3::new(1.60, 0.58, 0.06),
        true,
        SET_PIECE_VIS_RANGE_M,
    );

    // Sliding top drawer revealing the sticker roll and treehouse sketch.
    let mut top_drawer = Node3D::new_alloc();
    top_drawer.set_name("TopDrawer");
    top_drawer.set_position(Vector3::new(0.0, 0.72, 0.16));
    add_mesh_child(
        &mut top_drawer,
        "DrawerTray",
        &mc.box_unit,
        &steel_dark,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::new(1.12, 0.16, 0.54),
        true,
        SET_PIECE_VIS_RANGE_M,
    );
    add_mesh_child(
        &mut top_drawer,
        "DrawerPull",
        &mc.box_unit,
        &mat_ref(mats, MaterialKey::AncientRelicGold),
        Vector3::new(0.0, 0.0, 0.29),
        Vector3::ZERO,
        Vector3::new(0.28, 0.04, 0.05),
        false,
        DETAIL_VIS_RANGE_M,
    );

    let mut sticker_roll = Node3D::new_alloc();
    sticker_roll.set_name("StoryStickerRoll");
    sticker_roll.set_position(Vector3::new(
        STICKER_LOCAL_ROLL_POS_M[0],
        STICKER_LOCAL_ROLL_POS_M[1],
        STICKER_LOCAL_ROLL_POS_M[2],
    ));
    add_mesh_child(
        &mut sticker_roll,
        "RollCore",
        &mc.cyl_12,
        &cardboard,
        Vector3::ZERO,
        Vector3::new(0.0, 0.0, FRAC_PI_2),
        Vector3::new(0.16, 0.10, 0.16),
        false,
        DETAIL_VIS_RANGE_M,
    );
    if let Err(err) = attach_clue_sticker_node(
        &mut sticker_roll,
        "RollClueSticker",
        clue_mark,
        Color::from_rgb(1.0, 0.94, 0.72),
        Vector3::new(0.0, 0.095, 0.0),
        Vector3::new(-FRAC_PI_2, 0.0, 0.0),
        0.16,
    ) {
        top_drawer.add_child(&sticker_roll);
        desk.add_child(&top_drawer);
        desk.free();
        return Err(err);
    }
    top_drawer.add_child(&sticker_roll);

    let sketch_mat = match make_treehouse_sketch_material() {
        Ok(m) => m,
        Err(err) => {
            desk.add_child(&top_drawer);
            desk.free();
            return Err(err);
        }
    };
    let mut sketch_quad = QuadMesh::new_gd();
    sketch_quad.set_size(Vector2::new(0.46, 0.42));
    let mut sketch_mi = MeshInstance3D::new_alloc();
    sketch_mi.set_name("TreehouseSketch");
    sketch_mi.set_mesh(&sketch_quad);
    sketch_mi.set_material_override(&sketch_mat);
    sketch_mi.set_position(Vector3::new(0.24, 0.092, 0.02));
    sketch_mi.set_rotation(Vector3::new(-FRAC_PI_2, -0.14, 0.0));
    sketch_mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    sketch_mi.set_visibility_range_end(STORY_DECAL_VIS_RANGE_M);
    top_drawer.add_child(&sketch_mi);

    desk.add_child(&top_drawer);
    parent.add_child(&desk);

    let mut loose_sticker = attach_clue_sticker_node(
        parent,
        "LooseClueSticker",
        clue_mark,
        Color::from_rgb(1.0, 0.94, 0.72),
        Vector3::new(
            DOME_DESK_LOCAL_M[0],
            DOME_DESK_LOCAL_M[1] + 0.90,
            DOME_DESK_LOCAL_M[2],
        ),
        Vector3::ZERO,
        STICKER_SIZE_M,
    )?;
    loose_sticker.set_visible(false);

    Ok((top_drawer, loose_sticker))
}

fn build_climax_skate_ramp(parent: &mut Gd<Node3D>, mats: &MaterialPalette, mc: &MeshCache) {
    let wood = mat_ref(mats, MaterialKey::WoodPlank);
    let steel = mat_ref(mats, MaterialKey::Steel);
    let rust = mat_ref(mats, MaterialKey::RustIron);
    let white = mat_ref(mats, MaterialKey::DrywallWhite);
    let red = mat_ref(mats, MaterialKey::VelvetRed);

    let dx = DOME_CONSOLE_LOCAL_M[0] - DOME_RAMP_LOCAL_M[0];
    let dz = DOME_CONSOLE_LOCAL_M[2] - DOME_RAMP_LOCAL_M[2];
    let aim_yaw = dx.atan2(dz);

    let mut ramp_root = Node3D::new_alloc();
    ramp_root.set_name("ClimaxSkateRamp");
    ramp_root.set_position(Vector3::new(
        DOME_RAMP_LOCAL_M[0],
        DOME_RAMP_LOCAL_M[1],
        DOME_RAMP_LOCAL_M[2],
    ));
    ramp_root.set_rotation(Vector3::new(0.0, aim_yaw, 0.0));

    // Angled launch plank collider aimed straight along +Z toward DOME_CONSOLE_LOCAL_M.
    let mut ramp_body = StaticBody3D::new_alloc();
    ramp_body.set_name("RampSurface");
    ramp_body.set_position(Vector3::new(0.0, 0.56, 0.0));
    ramp_body.set_rotation(Vector3::new(-0.34, 0.0, 0.0));
    ramp_body.set_collision_layer(COLLISION_LAYER_WORLD);
    ramp_body.set_collision_mask(COLLISION_LAYER_WORLD);

    let mut plank_mesh = BoxMesh::new_gd();
    plank_mesh.set_size(Vector3::new(2.2, 0.16, 3.6));
    let mut plank_mi = MeshInstance3D::new_alloc();
    plank_mi.set_name("PlankMesh");
    plank_mi.set_mesh(&plank_mesh);
    plank_mi.set_material_override(&wood);
    plank_mi.set_visibility_range_end(SET_PIECE_VIS_RANGE_M);
    ramp_body.add_child(&plank_mi);

    let mut shape = BoxShape3D::new_gd();
    shape.set_size(Vector3::new(2.2, 0.16, 3.6));
    let mut cs = CollisionShape3D::new_alloc();
    cs.set_name("Collision");
    cs.set_shape(&shape);
    ramp_body.add_child(&cs);
    ramp_root.add_child(&ramp_body);

    // Blank minimalist cubes propping up the ramp tail.
    for (name, pos, scale) in [
        (
            "SupportCubeL",
            Vector3::new(-0.72, 0.48, 1.15),
            Vector3::new(0.68, 0.96, 0.68),
        ),
        (
            "SupportCubeR",
            Vector3::new(0.72, 0.48, 1.15),
            Vector3::new(0.68, 0.96, 0.68),
        ),
        (
            "GuideCubeSide",
            Vector3::new(1.55, 0.34, -0.45),
            Vector3::new(0.68, 0.68, 0.68),
        ),
    ] {
        add_mesh_child(
            &mut ramp_root,
            name,
            &mc.box_unit,
            &white,
            pos,
            Vector3::ZERO,
            scale,
            true,
            SET_PIECE_VIS_RANGE_M,
        );
    }
    add_mesh_child(
        &mut ramp_root,
        "GuideCubeRibbon",
        &mc.box_unit,
        &red,
        Vector3::new(1.88, 0.68, -0.12),
        Vector3::ZERO,
        Vector3::new(0.08, 0.08, 0.08),
        false,
        DETAIL_VIS_RANGE_M,
    );

    // Tipped supply cart flanking the ramp base.
    let mut cart = Node3D::new_alloc();
    cart.set_name("TippedSupplyCart");
    cart.set_position(Vector3::new(-1.72, 0.42, 0.25));
    cart.set_rotation(Vector3::new(0.18, 0.35, 1.32));
    add_mesh_child(
        &mut cart,
        "CartBed",
        &mc.box_unit,
        &rust,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::new(0.78, 0.14, 1.25),
        true,
        SET_PIECE_VIS_RANGE_M,
    );
    add_mesh_child(
        &mut cart,
        "CartHandle",
        &mc.box_unit,
        &steel,
        Vector3::new(0.0, 0.42, -0.58),
        Vector3::ZERO,
        Vector3::new(0.74, 0.72, 0.08),
        false,
        DETAIL_VIS_RANGE_M,
    );
    for (name, wx, wz) in [
        ("WheelFL", -0.34, 0.48),
        ("WheelFR", 0.34, 0.48),
        ("WheelRL", -0.34, -0.48),
        ("WheelRR", 0.34, -0.48),
    ] {
        add_mesh_child(
            &mut cart,
            name,
            &mc.cyl_8,
            &steel,
            Vector3::new(wx, -0.14, wz),
            Vector3::new(0.0, 0.0, FRAC_PI_2),
            Vector3::new(0.18, 0.08, 0.18),
            false,
            DETAIL_VIS_RANGE_M,
        );
    }
    ramp_root.add_child(&cart);

    parent.add_child(&ramp_root);
}

fn build_control_console_and_shards(
    parent: &mut Gd<Node3D>,
    mats: &MaterialPalette,
    mc: &MeshCache,
) -> (
    Gd<Node3D>,
    Gd<StaticBody3D>,
    (u32, u32),
    [Option<Gd<MeshInstance3D>>; CLIMAX_SHARD_POOL_CAP],
) {
    let vc_lit = mat_ref(mats, MaterialKey::VertexColorLit);
    let glass_cyan = mat_ref(mats, MaterialKey::GlassCyan);
    let frosted = mat_ref(mats, MaterialKey::FrostedGlass);

    let dx = DOME_RAMP_LOCAL_M[0] - DOME_CONSOLE_LOCAL_M[0];
    let dz = DOME_RAMP_LOCAL_M[2] - DOME_CONSOLE_LOCAL_M[2];
    let face_ramp_yaw = dx.atan2(dz);

    let mut console_root = Node3D::new_alloc();
    console_root.set_name("ClimaxControlConsole");
    console_root.set_position(Vector3::new(
        DOME_CONSOLE_LOCAL_M[0],
        DOME_CONSOLE_LOCAL_M[1],
        DOME_CONSOLE_LOCAL_M[2],
    ));
    console_root.set_rotation(Vector3::new(0.0, face_ramp_yaw, 0.0));

    let console_mesh = build_control_console_buffer().to_array_mesh();
    let mut console_visual = Node3D::new_alloc();
    console_visual.set_name("ConsoleVisual");
    add_mesh_child(
        &mut console_visual,
        "ConsoleMesh",
        &console_mesh,
        &vc_lit,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::ONE,
        true,
        SET_PIECE_VIS_RANGE_M,
    );
    console_root.add_child(&console_visual);

    let mut console_body = StaticBody3D::new_alloc();
    console_body.set_name("ConsoleCollider");
    console_body.set_collision_layer(COLLISION_LAYER_WORLD);
    console_body.set_collision_mask(COLLISION_LAYER_WORLD);
    let mut shape = BoxShape3D::new_gd();
    shape.set_size(Vector3::new(
        CONSOLE_COLLIDER_SIZE_M[0],
        CONSOLE_COLLIDER_SIZE_M[1],
        CONSOLE_COLLIDER_SIZE_M[2],
    ));
    let mut cs = CollisionShape3D::new_alloc();
    cs.set_name("Collision");
    cs.set_position(Vector3::new(0.0, CONSOLE_COLLIDER_SIZE_M[1] * 0.5, 0.0));
    cs.set_shape(&shape);
    console_body.add_child(&cs);
    console_root.add_child(&console_body);
    parent.add_child(&console_root);

    // Pre-allocated 24-slot glass shard pool (12 hero + 12 micro), zero runtime allocs, shadowless.
    let mut shard_pool_root = Node3D::new_alloc();
    shard_pool_root.set_name("ConsoleShardPool");
    const NONE_SHARD: Option<Gd<MeshInstance3D>> = None;
    let mut shard_nodes = [NONE_SHARD; CLIMAX_SHARD_POOL_CAP];
    for (idx, slot) in shard_nodes.iter_mut().enumerate() {
        let is_hero = idx < CLIMAX_HERO_SHARD_COUNT;
        let t = (idx as f32 * 1.713).sin() * 0.5 + 0.5;
        let scale = if is_hero {
            Vector3::new(0.26 + t * 0.24, 0.045, 0.18 + (1.0 - t) * 0.16)
        } else {
            Vector3::new(0.11 + t * 0.10, 0.025, 0.09 + (1.0 - t) * 0.07)
        };
        let mat = if idx % 2 == 0 { &glass_cyan } else { &frosted };
        let mut mi = add_mesh_child(
            &mut shard_pool_root,
            &format!("GlassShard_{idx:02}"),
            &mc.box_unit,
            mat,
            Vector3::ZERO,
            Vector3::ZERO,
            scale,
            false,
            DETAIL_VIS_RANGE_M,
        );
        mi.set_visible(false);
        *slot = Some(mi);
    }
    parent.add_child(&shard_pool_root);

    (
        console_visual,
        console_body,
        (COLLISION_LAYER_WORLD, COLLISION_LAYER_WORLD),
        shard_nodes,
    )
}

fn build_postgame_dressing(
    parent: &mut Gd<Node3D>,
    mats: &MaterialPalette,
    mc: &MeshCache,
) -> Gd<Node3D> {
    let mut pg_root = Node3D::new_alloc();
    pg_root.set_name("PostGameDomeDressing");
    pg_root.set_visible(false);

    // Crooked trophy seat base for the Founder.
    let gold = mat_ref(mats, MaterialKey::AncientRelicGold);
    let velvet = mat_ref(mats, MaterialKey::VelvetRed);
    let mut seat = Node3D::new_alloc();
    seat.set_name("CrookedTrophySeat");
    seat.set_position(Vector3::new(
        DOME_FOUNDER_LOCAL_M[0],
        DOME_FOUNDER_LOCAL_M[1],
        DOME_FOUNDER_LOCAL_M[2],
    ));
    seat.set_rotation(Vector3::new(0.06, -0.42, -0.09));
    add_mesh_child(
        &mut seat,
        "SeatBase",
        &mc.cyl_12,
        &gold,
        Vector3::new(0.0, 0.24, 0.0),
        Vector3::ZERO,
        Vector3::new(0.95, 0.48, 0.95),
        true,
        SET_PIECE_VIS_RANGE_M,
    );
    add_mesh_child(
        &mut seat,
        "SeatCushion",
        &mc.cyl_12,
        &velvet,
        Vector3::new(0.0, 0.50, 0.0),
        Vector3::ZERO,
        Vector3::new(0.76, 0.12, 0.76),
        false,
        DETAIL_VIS_RANGE_M,
    );
    pg_root.add_child(&seat);

    let party_keys = [
        MaterialKey::PastelCoral,
        MaterialKey::PastelYellow,
        MaterialKey::PastelMint,
        MaterialKey::PastelBlue,
        MaterialKey::FlamingoPink,
        MaterialKey::AncientRelicGold,
    ];

    // Festive confetti ribbons around UpperGallery (cast_shadow = OFF).
    for i in 0..CONFETTI_RIBBON_COUNT {
        let angle = (i as f32 / CONFETTI_RIBBON_COUNT as f32) * TAU;
        let r = 8.4 + (i % 3) as f32 * 2.1;
        let y = UPPER_GALLERY_TOP_Y_M + 2.4 + (i % 4) as f32 * 0.65;
        let mat = mat_ref(mats, party_keys[i % party_keys.len()]);
        add_mesh_child(
            &mut pg_root,
            &format!("ConfettiRibbon_{i:02}"),
            &mc.box_unit,
            &mat,
            Vector3::new(angle.cos() * r, y, angle.sin() * r),
            Vector3::new(0.22 * (i as f32).sin(), -angle, 0.35),
            Vector3::new(1.55, 0.04, 0.18),
            false,
            DETAIL_VIS_RANGE_M,
        );
    }

    // Colorful balloons clustered around the UpperGallery perimeter (cast_shadow = OFF).
    let string_mat = mat_ref(mats, MaterialKey::Steel);
    for i in 0..BALLOON_COUNT {
        let angle = (i as f32 / BALLOON_COUNT as f32) * TAU + 0.31;
        let r = 11.4 + (i % 2) as f32 * 1.4;
        let lift = 2.6 + (i % 3) as f32 * 0.72;
        let mat = mat_ref(mats, party_keys[(i + 2) % party_keys.len()]);
        let mut holder = Node3D::new_alloc();
        holder.set_name(&format!("Balloon_{i:02}"));
        holder.set_position(Vector3::new(
            angle.cos() * r,
            UPPER_GALLERY_TOP_Y_M + lift,
            angle.sin() * r,
        ));
        add_mesh_child(
            &mut holder,
            "Orb",
            &mc.sphere_12x6,
            &mat,
            Vector3::ZERO,
            Vector3::ZERO,
            Vector3::new(0.54, 0.68, 0.54),
            false,
            DETAIL_VIS_RANGE_M,
        );
        add_mesh_child(
            &mut holder,
            "String",
            &mc.cyl_8,
            &string_mat,
            Vector3::new(0.0, -lift * 0.5, 0.0),
            Vector3::ZERO,
            Vector3::new(0.025, lift, 0.025),
            false,
            DETAIL_VIS_RANGE_M,
        );
        pg_root.add_child(&holder);
    }

    parent.add_child(&pg_root);
    pg_root
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shard_pool_cap_and_hero_micro_split() {
        let sim = ClimaxDomeSim::new();
        assert_eq!(CLIMAX_SHARD_POOL_CAP, 24);
        assert_eq!(CLIMAX_HERO_SHARD_COUNT, 12);
        assert_eq!(sim.shards.len(), CLIMAX_SHARD_POOL_CAP);
        assert_eq!(sim.hero_slot_count(), 12);
        assert_eq!(sim.active_shard_count(), 0);
        assert!(sim.shards[..12].iter().all(|s| s.is_hero));
        assert!(sim.shards[12..].iter().all(|s| !s.is_hero));
    }

    #[test]
    fn drawer_slide_clamped_to_unit_interval() {
        let mut sim = ClimaxDomeSim::new();
        assert_eq!(sim.drawer_slide, 0.0);
        sim.open_desk_drawer([1.0, 2.0, 3.0]);
        for _ in 0..80 {
            sim.step(0.05, 9.05, [0.0, 9.8, 0.0]);
            assert!((0.0..=1.0).contains(&sim.drawer_slide));
        }
        assert_eq!(sim.drawer_slide, 1.0);
        assert!(sim.is_sticker_attached());

        // Re-opening after attachment must not restart the flutter.
        sim.open_desk_drawer([5.0, 5.0, 5.0]);
        assert!(sim.is_sticker_attached());
    }

    #[test]
    fn sticker_flutter_endpoints_and_finiteness() {
        let start = [2.0, 9.8, -3.0];
        let target = [-1.5, 10.1, 1.2];
        assert_eq!(eval_sticker_flutter_pos(start, target, 0.0), start);
        assert_eq!(eval_sticker_flutter_pos(start, target, -1.0), start);
        assert_eq!(eval_sticker_flutter_pos(start, target, 1.0), target);
        assert_eq!(eval_sticker_flutter_pos(start, target, 2.5), target);

        let mid = eval_sticker_flutter_pos(start, target, 0.5);
        assert!(mid[0].is_finite() && mid[1].is_finite() && mid[2].is_finite());
        assert!(mid[1] > start[1].max(target[1]));

        let bad = eval_sticker_flutter_pos([f32::NAN, 1.0, f32::INFINITY], target, f32::NAN);
        assert!(bad[0].is_finite() && bad[1].is_finite() && bad[2].is_finite());
    }

    #[test]
    fn console_shatter_ballistic_bounce_and_floor_clamp() {
        let mut sim = ClimaxDomeSim::new();
        let floor_y = 25.0_f32;
        sim.shatter_console([10.0, floor_y, -4.0]);
        assert!(sim.console_shattered);
        assert_eq!(sim.active_shard_count(), CLIMAX_SHARD_POOL_CAP);

        // Non-finite / zero dt must be ignored safely.
        let before = sim.shards[0];
        sim.step(f32::NAN, floor_y, [0.0; 3]);
        sim.step(-0.1, floor_y, [0.0; 3]);
        assert_eq!(sim.shards[0], before);

        let mut saw_bounce = false;
        let mut prev_vy = sim.shards[0].vel[1];
        for _ in 0..180 {
            sim.step(1.0 / 60.0, floor_y, [10.0, floor_y + 0.8, -3.0]);
            for shard in &sim.shards {
                if shard.active {
                    assert!(shard.pos[1] >= floor_y);
                    assert!(shard.pos[0].is_finite() && shard.pos[1].is_finite() && shard.pos[2].is_finite());
                }
            }
            if prev_vy < 0.0 && sim.shards[0].vel[1] > 0.0 {
                saw_bounce = true;
            }
            prev_vy = sim.shards[0].vel[1];
        }
        assert!(saw_bounce, "expected hero shard to bounce off floor_y");

        // Advance past hero lifetime: pool drains cleanly with zero active shards.
        for _ in 0..160 {
            sim.step(0.08, floor_y, [10.0, floor_y + 0.8, -3.0]);
        }
        assert_eq!(sim.active_shard_count(), 0);
    }

    #[test]
    fn sync_from_story_is_idempotent() {
        let mut sim = ClimaxDomeSim::new();
        sim.sync_from_story(true, true, true, true);
        let snap = sim.clone();
        assert!(sim.vent_dumped);
        assert_eq!(sim.avalanche_progress, 1.0);
        assert!(sim.drawer_open);
        assert_eq!(sim.drawer_slide, 1.0);
        assert!(sim.is_sticker_attached());
        assert!(sim.console_shattered);
        assert!(sim.postgame_dressing);
        assert_eq!(sim.active_shard_count(), 0);

        sim.sync_from_story(true, true, true, true);
        assert_eq!(sim, snap);

        sim.sync_from_story(false, false, false, false);
        assert!(!sim.vent_dumped);
        assert_eq!(sim.avalanche_progress, 0.0);
        assert!(!sim.drawer_open);
        assert_eq!(sim.drawer_slide, 0.0);
        assert_eq!(sim.sticker_state, StickerFlutterState::Inactive);
        assert!(!sim.console_shattered);
        assert!(!sim.postgame_dressing);
    }

    #[test]
    fn climax_dome_points_and_world_to_local_round_trip() {
        let map = IslandMap::new();
        let pts = ClimaxDomePoints::from_map(&map);
        let spec = LandmarkId::ObservationDome.spec();
        assert_eq!(pts.dome_origin.x, spec.x);
        assert_eq!(pts.dome_origin.z, spec.z);
        assert_eq!(pts.dome_yaw, spec.yaw);
        assert!((pts.floor_y_m - (pts.dome_origin.y + UPPER_GALLERY_TOP_Y_M)).abs() < 1.0e-4);

        let origin = [pts.dome_origin.x, pts.dome_origin.y, pts.dome_origin.z];
        let desk_w = [pts.desk_pos.x, pts.desk_pos.y, pts.desk_pos.z];
        let desk_l = world_to_local_arr(origin, pts.dome_yaw, desk_w);
        assert!((desk_l[0] - DOME_DESK_LOCAL_M[0]).abs() < 1.0e-3);
        assert!((desk_l[1] - DOME_DESK_LOCAL_M[1]).abs() < 1.0e-3);
        assert!((desk_l[2] - DOME_DESK_LOCAL_M[2]).abs() < 1.0e-3);
    }
}
