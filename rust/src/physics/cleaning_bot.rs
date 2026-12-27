//! Pure-Rust Polite Cleaning Bot AI/bumper FSM plus pooled Godot `CleaningBotPool` bridge.
//!
//! # Invariants
//! - Pure-Rust `CleaningBotPoolSim` is 100% Godot-free, zero-allocation, and tested under
//!   `cargo test`.
//! - Pool is strictly capped at [`MAX_CLEANING_BOTS`] (`10`: up to `8` Dome + `2` Museum lobby).
//! - Non-lethal bumper impulse is clamped to horizontal `<= 6.5 m/s` + vertical pop `2.2 m/s`.
//! - Built strictly from `MeshCache` primitives, `MaterialPalette` slots, and
//!   `vehicle_emissive.gdshader` with zero `StandardMaterial3D::new_gd()` calls and `0` orphans.

use crate::physics::tuning::COLLISION_LAYER_VEHICLES;
use crate::world::materials::{MaterialKey, MaterialPalette};
use crate::world::mesh_batch::MeshBuffer;
use crate::world::mesh_cache::MeshCache;
use godot::builtin::{
    PackedColorArray, PackedFloat32Array, PackedInt32Array, PackedVector2Array, PackedVector3Array,
    VarArray, Variant,
};
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::mesh::{ArrayType, PrimitiveType};
use godot::classes::{
    AnimatableBody3D, ArrayMesh, CollisionShape3D, Material, MeshInstance3D, Node3D,
    ResourceLoader, Shader, ShaderMaterial, SphereShape3D,
};
use godot::global::godot_error;
use godot::obj::{NewAlloc, NewGd};
use godot::prelude::*;
use std::f32::consts::{FRAC_PI_4, TAU};

/// Maximum pre-allocated Polite Cleaning Bots across the island (`<= 8` Dome + `2` Museum).
pub const MAX_CLEANING_BOTS: usize = 10;

/// Maximum horizontal non-lethal re-centering nudge speed (m/s).
pub const CLEANING_BOT_MAX_HORIZ_IMPULSE_MPS: f32 = 6.5;

/// Fixed vertical pop impulse added when a Polite Cleaning Bot nudges the ferret (m/s).
pub const CLEANING_BOT_POP_UP_MPS: f32 = 2.2;

/// Hover bob amplitude during [`CleaningBotClip::PatrolHover`] (meters).
pub const CLEANING_BOT_PATROL_HOVER_AMP_M: f32 = 0.06;

/// Rapid panic spin yaw speed during [`CleaningBotClip::VentDumpPanicSpin`] (rad/s).
pub const CLEANING_BOT_PANIC_SPIN_RAD_S: f32 = 7.5;

/// Bumper trigger radius around each bot center (meters).
const CLEANING_BOT_BUMPER_RADIUS_M: f32 = 1.05;

/// Cooldown after nudging the ferret before the same bot can nudge again (seconds).
const CLEANING_BOT_NUDGE_COOLDOWN_SECS: f32 = 0.85;

/// Maximum delta time clamp per step (seconds).
const CLEANING_BOT_MAX_DT_SECS: f32 = 0.10;

/// Duration of [`CleaningBotClip::RecenterNudge`] / [`CleaningBotClip::BonkWobble`] (seconds).
const CLEANING_BOT_ACT_DURATION_SECS: f32 = 0.65;

/// Duration of [`CleaningBotClip::VentDumpPanicSpin`] before calming (seconds).
const CLEANING_BOT_PANIC_DURATION_SECS: f32 = 4.2;

/// Canonical path to the glossy emissive shader reused for the bot chime beacon.
const VEHICLE_EMISSIVE_SHADER_PATH: &str = "res://shaders/vehicle_emissive.gdshader";

/// Calm chime beacon sRGB vertex colors (RGB tint + alpha emission drive for `vehicle_emissive.gdshader`).
const BEACON_CALM_BOT_SRGBA: [f32; 4] = [0.16, 0.72, 0.68, 0.95];
const BEACON_CALM_TOP_SRGBA: [f32; 4] = [0.45, 0.98, 0.88, 1.35];

/// Panic beacon sRGB vertex colors during Beat 3 Great Vent Dump.
const BEACON_PANIC_BOT_SRGBA: [f32; 4] = [0.92, 0.24, 0.16, 1.15];
const BEACON_PANIC_TOP_SRGBA: [f32; 4] = [1.0, 0.74, 0.22, 1.65];

/// Procedural animation state for a Polite Cleaning Bot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum CleaningBotClip {
    /// Calm hovering patrol (`0.06 m` sine bob).
    #[default]
    PatrolHover,
    /// Brief polite re-centering nudge bounce after bumping the ferret.
    RecenterNudge,
    /// Wobbly tip-tilt after being bonked at high speed.
    BonkWobble,
    /// Frantic `7.5 rad/s` yaw spin during Beat 3 Great Vent Dump.
    VentDumpPanicSpin,
    /// Joyful post-game bob with crooked paper party hat visible.
    PostGameParty,
}

impl CleaningBotClip {
    /// Stable snake_case identifier.
    pub const fn id(self) -> &'static str {
        match self {
            Self::PatrolHover => "patrol_hover",
            Self::RecenterNudge => "recenter_nudge",
            Self::BonkWobble => "bonk_wobble",
            Self::VentDumpPanicSpin => "vent_dump_panic_spin",
            Self::PostGameParty => "post_game_party",
        }
    }
}

/// Pure-Rust per-bot simulation slot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CleaningBotSim {
    pub active: bool,
    pub pos: [f32; 3],
    pub hover_offset_y_m: f32,
    pub tilt_pitch_rad: f32,
    pub tilt_roll_rad: f32,
    pub yaw_rad: f32,
    pub phase_rad: f32,
    pub orbit_angle_rad: f32,
    pub orbit_radius_m: f32,
    pub clip: CleaningBotClip,
    pub clip_timer_secs: f32,
    pub nudge_cooldown_secs: f32,
}

impl CleaningBotSim {
    const fn inactive(slot_idx: usize) -> Self {
        Self {
            active: false,
            pos: [0.0; 3],
            hover_offset_y_m: 0.0,
            tilt_pitch_rad: 0.0,
            tilt_roll_rad: 0.0,
            yaw_rad: 0.0,
            phase_rad: (slot_idx as f32) * FRAC_PI_4,
            orbit_angle_rad: (slot_idx as f32) * 0.628_318_55,
            orbit_radius_m: 0.0,
            clip: CleaningBotClip::PatrolHover,
            clip_timer_secs: 0.0,
            nudge_cooldown_secs: 0.0,
        }
    }
}

/// Pure-Rust, zero-allocation pool simulator for up to [`MAX_CLEANING_BOTS`] bots.
#[derive(Debug, Clone)]
pub struct CleaningBotPoolSim {
    pub center: [f32; 3],
    pub zone_radius_m: f32,
    pub active_count: usize,
    pub party_mode: bool,
    pub bots: [CleaningBotSim; MAX_CLEANING_BOTS],
}

impl Default for CleaningBotPoolSim {
    fn default() -> Self {
        Self::new()
    }
}

impl CleaningBotPoolSim {
    /// Construct a parked pool of [`MAX_CLEANING_BOTS`] inactive bots.
    pub fn new() -> Self {
        Self {
            center: [0.0; 3],
            zone_radius_m: 0.0,
            active_count: 0,
            party_mode: false,
            bots: std::array::from_fn(CleaningBotSim::inactive),
        }
    }

    /// Configure active patrol bots around `center` within `radius_m` (clamped to [`MAX_CLEANING_BOTS`]).
    pub fn configure_zone(&mut self, center: [f32; 3], active_count: usize, radius_m: f32) {
        let clamped = active_count.min(MAX_CLEANING_BOTS);
        let safe_r = if radius_m.is_finite() {
            radius_m.max(0.0)
        } else {
            0.0
        };
        if center.iter().all(|v| v.is_finite()) {
            self.center = center;
        }
        self.zone_radius_m = safe_r;
        self.active_count = clamped;

        for (i, bot) in self.bots.iter_mut().enumerate() {
            if i < clamped {
                let frac = (i as f32) / (clamped.max(1) as f32);
                let angle = frac * TAU;
                bot.active = true;
                bot.orbit_angle_rad = angle;
                bot.orbit_radius_m = safe_r * (0.72 + 0.22 * ((i % 2) as f32));
                bot.pos = [
                    self.center[0] + angle.cos() * bot.orbit_radius_m,
                    self.center[1],
                    self.center[2] + angle.sin() * bot.orbit_radius_m,
                ];
                bot.yaw_rad = angle + std::f32::consts::FRAC_PI_2;
                bot.clip = if self.party_mode {
                    CleaningBotClip::PostGameParty
                } else {
                    CleaningBotClip::PatrolHover
                };
                bot.clip_timer_secs = 0.0;
                bot.nudge_cooldown_secs = 0.0;
            } else {
                bot.active = false;
                bot.clip = CleaningBotClip::PatrolHover;
                bot.clip_timer_secs = 0.0;
            }
        }
    }

    /// Switch all active bots into [`CleaningBotClip::VentDumpPanicSpin`].
    pub fn trigger_vent_dump_panic(&mut self) {
        for bot in &mut self.bots {
            if !bot.active {
                continue;
            }
            bot.clip = CleaningBotClip::VentDumpPanicSpin;
            bot.clip_timer_secs = CLEANING_BOT_PANIC_DURATION_SECS;
        }
    }

    /// Toggle post-game party mode (`PostGameParty` clip and crooked paper party hats).
    pub fn set_postgame_party(&mut self, active: bool) {
        self.party_mode = active;
        for bot in &mut self.bots {
            if !bot.active {
                continue;
            }
            bot.clip = if active {
                CleaningBotClip::PostGameParty
            } else {
                CleaningBotClip::PatrolHover
            };
            bot.clip_timer_secs = 0.0;
        }
    }

    /// Advance all active bots and return an optional clamped non-lethal nudge impulse on the ferret.
    pub fn step(
        &mut self,
        dt_secs: f32,
        ferret_pos: [f32; 3],
        ferret_vel: [f32; 3],
    ) -> Option<[f32; 3]> {
        let dt = if dt_secs.is_finite() {
            dt_secs.clamp(0.0, CLEANING_BOT_MAX_DT_SECS)
        } else {
            0.0
        };
        if self.active_count == 0 || dt <= 0.0 {
            return None;
        }

        let ferret_valid =
            ferret_pos.iter().all(|v| v.is_finite()) && ferret_vel.iter().all(|v| v.is_finite());
        let ferret_speed = if ferret_valid {
            ferret_vel[0].hypot(ferret_vel[2])
        } else {
            0.0
        };
        let bump_r_sq = CLEANING_BOT_BUMPER_RADIUS_M * CLEANING_BOT_BUMPER_RADIUS_M;
        let mut out_impulse: Option<[f32; 3]> = None;

        for bot in &mut self.bots {
            if !bot.active {
                continue;
            }
            bot.phase_rad = (bot.phase_rad + dt * 2.8).rem_euclid(TAU);
            if bot.nudge_cooldown_secs > 0.0 {
                bot.nudge_cooldown_secs = (bot.nudge_cooldown_secs - dt).max(0.0);
            }
            if bot.clip_timer_secs > 0.0 {
                bot.clip_timer_secs = (bot.clip_timer_secs - dt).max(0.0);
                if bot.clip_timer_secs <= 0.0 {
                    bot.clip = if self.party_mode {
                        CleaningBotClip::PostGameParty
                    } else {
                        CleaningBotClip::PatrolHover
                    };
                }
            }

            match bot.clip {
                CleaningBotClip::PatrolHover => {
                    bot.orbit_angle_rad = (bot.orbit_angle_rad + dt * 0.42).rem_euclid(TAU);
                    bot.pos[0] = self.center[0] + bot.orbit_angle_rad.cos() * bot.orbit_radius_m;
                    bot.pos[2] = self.center[2] + bot.orbit_angle_rad.sin() * bot.orbit_radius_m;
                    bot.yaw_rad = bot.orbit_angle_rad + std::f32::consts::FRAC_PI_2;
                    bot.hover_offset_y_m = CLEANING_BOT_PATROL_HOVER_AMP_M * bot.phase_rad.sin();
                    bot.tilt_pitch_rad = 0.03 * bot.phase_rad.cos();
                    bot.tilt_roll_rad = 0.0;
                }
                CleaningBotClip::RecenterNudge => {
                    bot.hover_offset_y_m =
                        CLEANING_BOT_PATROL_HOVER_AMP_M * 1.4 * bot.phase_rad.sin();
                    bot.tilt_pitch_rad = 0.16 * (bot.phase_rad * 3.0).sin();
                    bot.tilt_roll_rad = 0.08 * (bot.phase_rad * 2.0).cos();
                }
                CleaningBotClip::BonkWobble => {
                    bot.hover_offset_y_m = 0.04 * (bot.phase_rad * 4.0).sin().abs();
                    bot.tilt_pitch_rad = 0.24 * (bot.phase_rad * 5.0).sin();
                    bot.tilt_roll_rad = 0.28 * (bot.phase_rad * 4.5).cos();
                }
                CleaningBotClip::VentDumpPanicSpin => {
                    bot.yaw_rad = (bot.yaw_rad + CLEANING_BOT_PANIC_SPIN_RAD_S * dt).rem_euclid(TAU);
                    bot.hover_offset_y_m = 0.10 + 0.08 * (bot.phase_rad * 5.0).sin().abs();
                    bot.tilt_pitch_rad = 0.18 * (bot.phase_rad * 6.0).sin();
                    bot.tilt_roll_rad = 0.18 * (bot.phase_rad * 6.0).cos();
                }
                CleaningBotClip::PostGameParty => {
                    bot.yaw_rad = (bot.yaw_rad + 1.2 * dt).rem_euclid(TAU);
                    bot.hover_offset_y_m = 0.09 + 0.07 * (bot.phase_rad * 2.1).sin().abs();
                    bot.tilt_pitch_rad = 0.07 * (bot.phase_rad * 1.8).sin();
                    bot.tilt_roll_rad = 0.12 * (bot.phase_rad * 1.6).cos();
                }
            }

            if ferret_valid && bot.nudge_cooldown_secs <= 0.0 && out_impulse.is_none() {
                let dx = ferret_pos[0] - bot.pos[0];
                let dy = (ferret_pos[1] - bot.pos[1]).abs();
                let dz = ferret_pos[2] - bot.pos[2];
                let d_sq = dx * dx + dz * dz;
                if d_sq <= bump_r_sq && dy <= 1.2 {
                    bot.nudge_cooldown_secs = CLEANING_BOT_NUDGE_COOLDOWN_SECS;
                    if ferret_speed > 7.0 {
                        bot.clip = CleaningBotClip::BonkWobble;
                    } else {
                        bot.clip = CleaningBotClip::RecenterNudge;
                    }
                    bot.clip_timer_secs = CLEANING_BOT_ACT_DURATION_SECS;

                    if !self.party_mode {
                        out_impulse = Some(clamp_bot_nudge_impulse(
                            dx,
                            dz,
                            CLEANING_BOT_MAX_HORIZ_IMPULSE_MPS,
                        ));
                    }
                }
            }
        }

        out_impulse
    }
}

/// Compute a strictly clamped non-lethal horizontal impulse + fixed `2.2 m/s` vertical pop.
pub fn clamp_bot_nudge_impulse(dir_x: f32, dir_z: f32, requested_speed_mps: f32) -> [f32; 3] {
    let raw_len = dir_x.hypot(dir_z);
    let (nx, nz) = if raw_len > 1e-4 && raw_len.is_finite() {
        (dir_x / raw_len, dir_z / raw_len)
    } else {
        (0.0, 1.0)
    };
    let clamped_speed = if requested_speed_mps.is_finite() {
        requested_speed_mps.clamp(0.0, CLEANING_BOT_MAX_HORIZ_IMPULSE_MPS)
    } else {
        0.0
    };
    [nx * clamped_speed, CLEANING_BOT_POP_UP_MPS, nz * clamped_speed]
}

struct CleaningBotNode {
    body: Gd<AnimatableBody3D>,
    collider: Gd<CollisionShape3D>,
    visual: Gd<Node3D>,
    beacon: Gd<MeshInstance3D>,
    beacon_is_panic: bool,
    party_hat: Gd<MeshInstance3D>,
}

/// Pre-allocated Godot pool of [`MAX_CLEANING_BOTS`] Polite Cleaning Bots on `COLLISION_LAYER_VEHICLES`.
pub struct CleaningBotPool {
    root: Gd<Node3D>,
    nodes: Vec<CleaningBotNode>,
    beacon_calm_mesh: Gd<ArrayMesh>,
    beacon_panic_mesh: Gd<ArrayMesh>,
    sim: CleaningBotPoolSim,
    mounted: bool,
}

impl CleaningBotPool {
    /// Pre-allocate all [`MAX_CLEANING_BOTS`] pooled bots parked hidden under `parent`.
    pub fn mount(parent: &mut Gd<Node3D>, mats: &MaterialPalette, mc: &MeshCache) -> Self {
        let mut root = Node3D::new_alloc();
        root.set_name("PoliteCleaningBots");
        parent.add_child(&root);

        let beacon_mat = load_beacon_material(mats);
        let beacon_calm_mesh = build_beacon_mesh(BEACON_CALM_BOT_SRGBA, BEACON_CALM_TOP_SRGBA);
        let beacon_panic_mesh = build_beacon_mesh(BEACON_PANIC_BOT_SRGBA, BEACON_PANIC_TOP_SRGBA);
        let dome_mat = mats.material(MaterialKey::PastelMint);
        let bumper_mat = mats.material(MaterialKey::CreamWall);
        let hat_mat = mats.material(MaterialKey::VelvetRed);
        let trim_mat = mats.material(MaterialKey::Gold);

        let mut shape = SphereShape3D::new_gd();
        shape.set_radius(0.55);

        let mut nodes = Vec::with_capacity(MAX_CLEANING_BOTS);
        for idx in 0..MAX_CLEANING_BOTS {
            let mut body = AnimatableBody3D::new_alloc();
            body.set_name(&format!("CleaningBot_{idx}"));
            body.set_sync_to_physics(false);
            body.set_collision_layer(COLLISION_LAYER_VEHICLES);
            body.set_collision_mask(0);
            body.set_visible(false);
            root.add_child(&body);

            let mut collider = CollisionShape3D::new_alloc();
            collider.set_shape(&shape);
            collider.set_position(Vector3::new(0.0, 0.35, 0.0));
            collider.set_disabled(true);
            body.add_child(&collider);

            let mut visual = Node3D::new_alloc();
            visual.set_name("Visual");
            body.add_child(&visual);

            add_bot_mesh(
                &mut visual,
                "Dome",
                Vector3::new(0.0, 0.30, 0.0),
                Vector3::ZERO,
                &mc.sphere_12x6,
                &dome_mat.clone().upcast::<Material>(),
                Vector3::new(0.86, 0.44, 0.86),
            );
            add_bot_mesh(
                &mut visual,
                "Bumper",
                Vector3::new(0.0, 0.14, 0.0),
                Vector3::ZERO,
                &mc.torus_12x6,
                &bumper_mat.clone().upcast::<Material>(),
                Vector3::new(0.98, 0.36, 0.98),
            );
            for (tag, sx) in [("L", 0.46_f32), ("R", -0.46_f32)] {
                add_bot_mesh(
                    &mut visual,
                    &format!("MopArm{tag}"),
                    Vector3::new(sx, 0.16, 0.24),
                    Vector3::new(1.15, 0.0, 0.0),
                    &mc.cyl_8,
                    &trim_mat.clone().upcast::<Material>(),
                    Vector3::new(0.09, 0.34, 0.09),
                );
            }
            let beacon = add_bot_mesh(
                &mut visual,
                "Beacon",
                Vector3::new(0.0, 0.56, 0.0),
                Vector3::ZERO,
                &beacon_calm_mesh,
                &beacon_mat,
                Vector3::new(0.18, 0.14, 0.18),
            );

            let mut party_hat = MeshInstance3D::new_alloc();
            party_hat.set_name("PartyHat");
            party_hat.set_mesh(&mc.cone_10);
            party_hat.set_material_override(hat_mat);
            party_hat.set_position(Vector3::new(0.08, 0.72, 0.0));
            party_hat.set_rotation(Vector3::new(0.12, 0.0, -0.26));
            party_hat.set_scale(Vector3::new(0.24, 0.34, 0.24));
            party_hat.set_cast_shadows_setting(ShadowCastingSetting::OFF);
            party_hat.set_visible(false);
            visual.add_child(&party_hat);

            nodes.push(CleaningBotNode {
                body,
                collider,
                visual,
                beacon,
                beacon_is_panic: false,
                party_hat,
            });
        }

        Self {
            root,
            nodes,
            beacon_calm_mesh,
            beacon_panic_mesh,
            sim: CleaningBotPoolSim::new(),
            mounted: true,
        }
    }

    /// Position and activate up to [`MAX_CLEANING_BOTS`] bots patrolling around `center`.
    pub fn configure_zone(&mut self, center: Vector3, active_count: usize, radius_m: f32) {
        self.sim
            .configure_zone([center.x, center.y, center.z], active_count, radius_m);
        for (i, node) in self.nodes.iter_mut().enumerate() {
            let bot = &self.sim.bots[i];
            if node.body.is_instance_valid() {
                node.body.set_visible(bot.active);
                node.body
                    .set_position(Vector3::new(bot.pos[0], bot.pos[1], bot.pos[2]));
                node.body.set_rotation(Vector3::new(0.0, bot.yaw_rad, 0.0));
            }
            if node.collider.is_instance_valid() {
                node.collider.set_disabled(!bot.active);
            }
            if node.party_hat.is_instance_valid() {
                node.party_hat.set_visible(bot.active && self.sim.party_mode);
            }
        }
    }

    /// Step all active bots and return an optional clamped non-lethal nudge impulse for the ferret.
    pub fn update(
        &mut self,
        dt_secs: f32,
        ferret_pos: Vector3,
        ferret_vel: Vector3,
    ) -> Option<Vector3> {
        if !self.mounted {
            return None;
        }
        let impulse = self.sim.step(
            dt_secs,
            [ferret_pos.x, ferret_pos.y, ferret_pos.z],
            [ferret_vel.x, ferret_vel.y, ferret_vel.z],
        );

        for (i, node) in self.nodes.iter_mut().enumerate() {
            let bot = &self.sim.bots[i];
            if !bot.active || !node.body.is_instance_valid() {
                continue;
            }
            node.body
                .set_position(Vector3::new(bot.pos[0], bot.pos[1], bot.pos[2]));
            node.body.set_rotation(Vector3::new(0.0, bot.yaw_rad, 0.0));
            if node.visual.is_instance_valid() {
                node.visual
                    .set_position(Vector3::new(0.0, bot.hover_offset_y_m, 0.0));
                node.visual
                    .set_rotation(Vector3::new(bot.tilt_pitch_rad, 0.0, bot.tilt_roll_rad));
            }
            let want_panic_beacon = bot.clip == CleaningBotClip::VentDumpPanicSpin;
            if want_panic_beacon != node.beacon_is_panic && node.beacon.is_instance_valid() {
                let mesh = if want_panic_beacon {
                    &self.beacon_panic_mesh
                } else {
                    &self.beacon_calm_mesh
                };
                node.beacon.set_mesh(mesh);
                node.beacon_is_panic = want_panic_beacon;
            }
        }

        impulse.map(|v| Vector3::new(v[0], v[1], v[2]))
    }

    /// Trigger Beat 3 frantic spin on all active bots.
    pub fn trigger_vent_dump_panic(&mut self) {
        self.sim.trigger_vent_dump_panic();
    }

    /// Enable or disable Beat 8 post-game party hats and happy bobbing.
    pub fn set_postgame_party(&mut self, active: bool) {
        self.sim.set_postgame_party(active);
        for (i, node) in self.nodes.iter_mut().enumerate() {
            if node.party_hat.is_instance_valid() {
                node.party_hat.set_visible(self.sim.bots[i].active && active);
            }
        }
    }

    /// Maximum pool capacity ([`MAX_CLEANING_BOTS`]).
    #[inline]
    pub const fn pool_cap(&self) -> usize {
        MAX_CLEANING_BOTS
    }

    /// Number of currently active patrol bots.
    #[inline]
    pub const fn active_count(&self) -> usize {
        self.sim.active_count
    }

    /// Queue-free the entire bot pool cleanly (`0` orphans).
    pub fn shutdown(&mut self) {
        if self.root.is_instance_valid() {
            self.root.queue_free();
        }
        self.nodes.clear();
        self.sim.active_count = 0;
        self.mounted = false;
    }
}

fn load_beacon_material(mats: &MaterialPalette) -> Gd<Material> {
    let mut loader = ResourceLoader::singleton();
    if let Some(res) = loader.load(VEHICLE_EMISSIVE_SHADER_PATH)
        && let Ok(shader) = res.try_cast::<Shader>()
    {
        let mut sm = ShaderMaterial::new_gd();
        sm.set_shader(&shader);
        return sm.upcast();
    }
    godot_error!(
        "Missing '{VEHICLE_EMISSIVE_SHADER_PATH}' for PoliteCleaningBot beacon; reusing MaterialKey::HoardGlow"
    );
    mats.material(MaterialKey::HoardGlow).clone().upcast()
}

fn build_beacon_mesh(color_bot_srgba: [f32; 4], color_top_srgba: [f32; 4]) -> Gd<ArrayMesh> {
    let mut buf = MeshBuffer::new();
    buf.push_sphere_colored(
        [0.0; 3],
        0.5,
        1.0,
        12,
        6,
        Some(color_bot_srgba),
        Some(color_top_srgba),
    );
    let verts: Vec<Vector3> = buf
        .positions
        .iter()
        .map(|p| Vector3::new(p[0], p[1], p[2]))
        .collect();
    let norms: Vec<Vector3> = buf
        .normals
        .iter()
        .map(|n| Vector3::new(n[0], n[1], n[2]))
        .collect();
    let uvs: Vec<Vector2> = buf.uvs.iter().map(|u| Vector2::new(u[0], u[1])).collect();
    let tangents = buf.compute_tangents();
    // Convert perceptual sRGB RGB to linear for `vehicle_emissive.gdshader` while preserving alpha drive.
    let cols: Vec<Color> = buf
        .colors
        .iter()
        .map(|c| Color::from_rgba(c[0], c[1], c[2], c[3]).srgb_to_linear())
        .collect();

    let mut arrays = VarArray::new();
    arrays.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
    arrays.set(
        ArrayType::VERTEX.ord() as usize,
        &PackedVector3Array::from(verts.as_slice()).to_variant(),
    );
    arrays.set(
        ArrayType::NORMAL.ord() as usize,
        &PackedVector3Array::from(norms.as_slice()).to_variant(),
    );
    arrays.set(
        ArrayType::TANGENT.ord() as usize,
        &PackedFloat32Array::from(tangents.as_slice()).to_variant(),
    );
    arrays.set(
        ArrayType::TEX_UV.ord() as usize,
        &PackedVector2Array::from(uvs.as_slice()).to_variant(),
    );
    arrays.set(
        ArrayType::COLOR.ord() as usize,
        &PackedColorArray::from(cols.as_slice()).to_variant(),
    );
    arrays.set(
        ArrayType::INDEX.ord() as usize,
        &PackedInt32Array::from(buf.indices.as_slice()).to_variant(),
    );
    let mut mesh = ArrayMesh::new_gd();
    mesh.add_surface_from_arrays(PrimitiveType::TRIANGLES, &arrays);
    mesh
}

fn add_bot_mesh(
    parent: &mut Gd<Node3D>,
    name: &str,
    pos: Vector3,
    rot: Vector3,
    mesh: &Gd<godot::classes::ArrayMesh>,
    mat: &Gd<Material>,
    scale: Vector3,
) -> Gd<MeshInstance3D> {
    let mut mi = MeshInstance3D::new_alloc();
    mi.set_name(name);
    mi.set_mesh(mesh);
    mi.set_material_override(mat);
    mi.set_position(pos);
    mi.set_rotation(rot);
    mi.set_scale(scale);
    mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    parent.add_child(&mi);
    mi
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pool_caps_at_max_and_clamps_nudge_impulse() {
        let mut sim = CleaningBotPoolSim::new();
        sim.configure_zone([10.0, 2.0, -5.0], 24, 6.0);
        assert_eq!(sim.active_count, MAX_CLEANING_BOTS);

        // Place ferret right next to bot 0 to trigger a polite re-centering nudge.
        let b0 = sim.bots[0].pos;
        let impulse = sim
            .step(1.0 / 60.0, [b0[0] + 0.3, b0[1], b0[2] + 0.4], [1.0, 0.0, 0.0])
            .expect("expected bumper nudge impulse");
        let horiz = impulse[0].hypot(impulse[2]);
        assert!(horiz <= CLEANING_BOT_MAX_HORIZ_IMPULSE_MPS + 1e-4);
        assert!((impulse[1] - CLEANING_BOT_POP_UP_MPS).abs() < 1e-4);
        assert_eq!(sim.bots[0].clip, CleaningBotClip::RecenterNudge);

        let extreme = clamp_bot_nudge_impulse(100.0, 50.0, 999.0);
        assert!(extreme[0].hypot(extreme[2]) <= CLEANING_BOT_MAX_HORIZ_IMPULSE_MPS + 1e-4);
        assert!((extreme[1] - CLEANING_BOT_POP_UP_MPS).abs() < 1e-4);
    }

    #[test]
    fn vent_dump_panic_and_postgame_party_modes() {
        let mut sim = CleaningBotPoolSim::new();
        sim.configure_zone([0.0, 0.0, 0.0], 4, 5.0);

        sim.trigger_vent_dump_panic();
        assert_eq!(sim.bots[0].clip, CleaningBotClip::VentDumpPanicSpin);
        let y0 = sim.bots[0].yaw_rad;
        sim.step(0.1, [50.0, 0.0, 50.0], [0.0; 3]);
        assert_ne!(sim.bots[0].yaw_rad, y0);

        sim.set_postgame_party(true);
        assert_eq!(sim.bots[0].clip, CleaningBotClip::PostGameParty);
        let b0 = sim.bots[0].pos;
        assert!(
            sim.step(1.0 / 60.0, b0, [0.0; 3]).is_none(),
            "party bots should not shove player"
        );
    }
}
