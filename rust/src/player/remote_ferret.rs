//! Canonical remote friend ferret rig, wearable gear, nametag, and tackle manager
//! (thin GDExtension bridge over pure-Rust helpers).
//!
//! # Invariants
//! - Reuses Frizzy Foe's canonical [`FerretRig`] (with shared [`FerretSharedAssets`]),
//!   [`FerretAnimator`], and lazy per-slot [`GearVisualSet`] across all 150 wearables.
//! - Bit constants `REMOTE_FLAG_*` match `crate::net::FerretStateFlags` bit-for-bit.
//! - Steady-state [`RemoteFerretManager::sync_peers`] and [`RemoteFerretManager::check_local_tackle`]
//!   perform zero heap allocations and skip unchanged gear/nametag FFI writes.
//! - Every spawned node (`FerretRig`, mounted wearables, and billboard `Label3D`) is removed and
//!   queue-freed cleanly on peer leave, [`RemoteFerretManager::clear`], or
//!   [`RemoteFerretManager::shutdown`] (`0` orphan nodes).
//! - Units: meters (`_M`), meters/second (`_MPS`), seconds (`_SECS`), radians (`_RAD`).

use crate::net::{REMOTE_SCALE_MAX, REMOTE_SCALE_MIN, TACKLE_MAX_IMPULSE_MPS};
use crate::physics::godot_math::is_finite_vec3;
use crate::player::ferret::animation::{FerretAnimInput, FerretAnimator, build_sleepy_sploot_pose};
use crate::player::ferret::physics::wrap_angle_rad;
use crate::player::ferret::rig::{FerretRig, FerretSharedAssets};
use crate::player::ferret::skeleton::FerretBone;
use crate::player::gear::catalog::{GearKind, GearLoadout};
use crate::player::gear::visuals::GearVisualSet;
use crate::world::materials::MaterialPalette;
use crate::world::mesh_cache::MeshCache;
use godot::classes::base_material_3d::BillboardMode;
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::label_3d::DrawFlags;
use godot::classes::{
    BoneAttachment3D, Label3D, MeshInstance3D, Node3D, StandardMaterial3D, TorusMesh,
};
use godot::global::{HorizontalAlignment, VerticalAlignment};
use godot::prelude::*;

/// Peer is grounded on a walkable surface (`FerretStateFlags::ON_FLOOR`).
pub const REMOTE_FLAG_ON_FLOOR: u16 = 1 << 0;
/// Peer is crouching / sneaking (`FerretStateFlags::CROUCHING`).
pub const REMOTE_FLAG_CROUCHING: u16 = 1 << 1;
/// Peer is sprinting (`FerretStateFlags::SPRINTING`).
pub const REMOTE_FLAG_SPRINTING: u16 = 1 << 2;
/// Peer is in water (`FerretStateFlags::IN_WATER`).
pub const REMOTE_FLAG_IN_WATER: u16 = 1 << 3;
/// Peer is submerged underwater (`FerretStateFlags::UNDERWATER`).
pub const REMOTE_FLAG_UNDERWATER: u16 = 1 << 4;
/// Peer is actively ragdolled (`FerretStateFlags::RAGDOLL`).
pub const REMOTE_FLAG_RAGDOLL: u16 = 1 << 5;
/// Peer is holding a prop or NPC in its jaws (`FerretStateFlags::GRABBING`).
pub const REMOTE_FLAG_GRABBING: u16 = 1 << 6;
/// Peer is riding a mounted vehicle (`FerretStateFlags::MOUNTED`).
pub const REMOTE_FLAG_MOUNTED: u16 = 1 << 7;
/// Peer triggered a mid-air double-jump flip (`FerretStateFlags::AIR_FLIPPED`).
pub const REMOTE_FLAG_AIR_FLIPPED: u16 = 1 << 8;
/// Peer is firing jetpack thrust (`FerretStateFlags::JETPACK`).
pub const REMOTE_FLAG_JETPACK: u16 = 1 << 9;
/// Peer is belly-sliding (`FerretStateFlags::SLIDING`).
pub const REMOTE_FLAG_SLIDING: u16 = 1 << 10;
/// Peer is gliding (`FerretStateFlags::GLIDER`).
pub const REMOTE_FLAG_GLIDER: u16 = 1 << 11;
/// Peer has skates equipped (`FerretStateFlags::HAS_SKATES`).
pub const REMOTE_FLAG_HAS_SKATES: u16 = 1 << 12;

/// Sentinel value indicating an empty wearable slot in [`RemoteFerretSample::equipped_gear`].
pub const REMOTE_GEAR_EMPTY: u16 = u16::MAX;

/// Maximum camera distance (`m`) at which remote friend nametags remain visible.
pub const NAMETAG_MAX_DIST_M: f32 = 140.0;
/// Base vertical offset (`m`) above the remote ferret origin for its billboard nametag.
const NAMETAG_HEIGHT_OFFSET_M: f32 = 0.92;
const NAMETAG_PIXEL_SIZE_M: f32 = 0.0045;
const NAMETAG_FONT_SIZE: i32 = 44;
const NAMETAG_OUTLINE_SIZE: i32 = 10;
const NAMETAG_OUTLINE_RGB: [f32; 3] = [0.06, 0.05, 0.08];

const VISUAL_SCALE_MIN: f32 = REMOTE_SCALE_MIN;
const VISUAL_SCALE_MAX: f32 = REMOTE_SCALE_MAX;
const COLOR_DIFF_EPS: f32 = 1.0e-3;
const SCALE_UNIT_EPS: f32 = 1.0e-4;
const MAX_DT_SECS: f32 = 0.1;
const MAX_TURN_RATE_RAD_S: f32 = 16.0;
const MIN_LAND_DETECT_VERT_VEL_MPS: f32 = -2.0;

const COLLAR_INNER_RADIUS_M: f32 = 0.088;
const COLLAR_OUTER_RADIUS_M: f32 = 0.132;
const COLLAR_OFFSET_Y_M: f32 = 0.015;
const COLLAR_OFFSET_Z_M: f32 = 0.008;
const COLLAR_PITCH_RAD: f32 = 0.42;
const COLLAR_EMISSION_ENERGY: f32 = 0.22;

/// Contact radius (`m`) for local-to-remote ferret tackles and ragdoll slams.
pub const TACKLE_RADIUS_M: f32 = 1.6;
/// Minimum local ferret speed (`m/s`) required to trigger a tackle impulse on a remote peer.
pub const TACKLE_MIN_SPEED_MPS: f32 = 7.5;
/// Per-peer cooldown (`s`) preventing tackle impulse spam across consecutive ticks.
pub const TACKLE_COOLDOWN_SECS: f32 = 0.65;
const TACKLE_IMPULSE_SCALE: f32 = 1.15;
const TACKLE_RAGDOLL_SPEED_MULT: f32 = 1.25;
const TACKLE_UPWARD_LIFT_MPS: f32 = 5.5;
const TACKLE_RAGDOLL_EXTRA_LIFT_MPS: f32 = 1.5;

/// Interpolated state sample for one remote friend ferret fed into [`RemoteFerretManager::sync_peers`].
#[derive(Debug, Clone, PartialEq)]
pub struct RemoteFerretSample {
    pub player_id: u16,
    pub name: String,
    pub color_rgb: [f32; 3],
    pub equipped_gear: [u16; 5],
    pub pos_m: [f32; 3],
    pub vel_mps: [f32; 3],
    pub yaw_rad: f32,
    pub flags: u16,
    pub attack_timer_secs: f32,
    pub dook_timer_secs: f32,
    pub fur_wetness: f32,
    pub visual_scale: f32,
    pub ragdoll_rot_quat: [f32; 4],
}

struct RemotePeerRig {
    player_id: u16,
    rig: FerretRig,
    gear_visuals: GearVisualSet,
    animator: FerretAnimator,
    nametag: Gd<Label3D>,
    collar_attach: Gd<BoneAttachment3D>,
    collar_mat: Gd<StandardMaterial3D>,
    name: String,
    color_rgb: [f32; 3],
    equipped_gear: [u16; 5],
    pos: Vector3,
    prev_yaw_rad: f32,
    prev_vert_vel_mps: f32,
    was_on_floor: bool,
    was_in_water: bool,
    ragdoll_time_secs: f32,
    tackle_cooldown_secs: f32,
    last_seen_stamp: u64,
}

/// Manages canonical skinned [`FerretRig`]s, lazy [`GearVisualSet`]s, procedural animation,
/// distance-culled billboard nametags, and tackle checks for all connected remote peers.
pub struct RemoteFerretManager {
    container: Gd<Node3D>,
    shared_assets: FerretSharedAssets,
    mats: MaterialPalette,
    mesh_cache: MeshCache,
    peers: Vec<RemotePeerRig>,
    collar_mesh: Gd<TorusMesh>,
    sync_stamp: u64,
}

impl RemoteFerretManager {
    /// Mount a single `RemoteFerrets` container `Node3D` under `parent`.
    pub fn new(
        parent: &mut Gd<Node3D>,
        shared_assets: FerretSharedAssets,
        mats: MaterialPalette,
        mesh_cache: MeshCache,
    ) -> Self {
        let mut container = Node3D::new_alloc();
        container.set_name("RemoteFerrets");
        parent.add_child(&container);
        let mut collar_mesh = TorusMesh::new_gd();
        collar_mesh.set_inner_radius(COLLAR_INNER_RADIUS_M);
        collar_mesh.set_outer_radius(COLLAR_OUTER_RADIUS_M);
        collar_mesh.set_rings(16);
        collar_mesh.set_ring_segments(8);
        Self {
            container,
            shared_assets,
            mats,
            mesh_cache,
            peers: Vec::with_capacity(8),
            collar_mesh,
            sync_stamp: 0,
        }
    }

    /// Synchronize all live remote friend ferret rigs, gear loadouts, poses, fur FX, and nametags
    /// to match `samples`. Zero heap allocations occur in steady state.
    pub fn sync_peers(
        &mut self,
        samples: &[RemoteFerretSample],
        dt_secs: f32,
        camera_pos: Vector3,
    ) {
        if !self.container.is_instance_valid() {
            return;
        }
        let dt = sanitize_dt(dt_secs);
        let cam_pos = if is_finite_vec3(camera_pos) {
            [camera_pos.x, camera_pos.y, camera_pos.z]
        } else {
            [f32::NAN; 3]
        };
        self.sync_stamp = self.sync_stamp.wrapping_add(1);

        for sample in samples {
            if let Some(peer) = self
                .peers
                .iter_mut()
                .find(|p| p.player_id == sample.player_id)
            {
                peer.last_seen_stamp = self.sync_stamp;
                update_peer_rig(peer, sample, dt, cam_pos);
            } else {
                let mut peer = self.spawn_peer(sample);
                peer.last_seen_stamp = self.sync_stamp;
                update_peer_rig(&mut peer, sample, dt, cam_pos);
                self.peers.push(peer);
            }
        }

        let stamp = self.sync_stamp;
        let mut i = 0;
        while i < self.peers.len() {
            if self.peers[i].last_seen_stamp != stamp {
                let mut removed = self.peers.swap_remove(i);
                self.free_peer(&mut removed);
            } else {
                i += 1;
            }
        }
    }

    /// Return the latest world position of remote peer `player_id`, if currently active.
    pub fn peer_pos(&self, player_id: u16) -> Option<Vector3> {
        self.peers
            .iter()
            .find(|p| p.player_id == player_id)
            .map(|p| p.pos)
    }

    /// Return the number of currently spawned remote ferret rigs.
    pub fn rig_count(&self) -> usize {
        self.peers.len()
    }

    /// Check whether the local ferret sprints, tackles, or ragdoll-slams into any remote peer.
    ///
    /// Advances per-peer tackle cooldowns by `dt_secs` and returns `Some((target_id, impulse_vel))`
    /// when a contact triggers within [`TACKLE_RADIUS_M`] at speed `>= TACKLE_MIN_SPEED_MPS`.
    pub fn check_local_tackle(
        &mut self,
        local_pos: Vector3,
        local_vel: Vector3,
        local_ragdoll: bool,
        dt_secs: f32,
    ) -> Option<(u16, Vector3)> {
        let dt = if dt_secs.is_finite() {
            dt_secs.max(0.0)
        } else {
            0.0
        };
        for peer in &mut self.peers {
            if peer.tackle_cooldown_secs > 0.0 {
                peer.tackle_cooldown_secs = (peer.tackle_cooldown_secs - dt).max(0.0);
            }
        }
        if !is_finite_vec3(local_pos) || !is_finite_vec3(local_vel) {
            return None;
        }
        let lp = [local_pos.x, local_pos.y, local_pos.z];
        let lv = [local_vel.x, local_vel.y, local_vel.z];

        for peer in &mut self.peers {
            if peer.tackle_cooldown_secs > 0.0 {
                continue;
            }
            let pp = [peer.pos.x, peer.pos.y, peer.pos.z];
            if let Some(imp) = compute_remote_tackle_impulse(lp, lv, local_ragdoll, pp) {
                peer.tackle_cooldown_secs = TACKLE_COOLDOWN_SECS;
                return Some((peer.player_id, Vector3::new(imp[0], imp[1], imp[2])));
            }
        }
        None
    }

    /// Remove and queue-free all remote ferret rigs, wearables, and nametags (`0` orphans).
    pub fn clear(&mut self) {
        let mut idx = self.peers.len();
        while idx > 0 {
            idx -= 1;
            let mut peer = self.peers.swap_remove(idx);
            self.free_peer(&mut peer);
        }
    }

    /// Remove all remote ferret rigs and cleanly free the `RemoteFerrets` container (`0` orphans).
    pub fn shutdown(&mut self) {
        self.clear();
        if self.container.is_instance_valid() {
            if let Some(mut parent) = self.container.get_parent() {
                parent.remove_child(&self.container);
            }
            self.container.queue_free();
        }
    }

    fn spawn_peer(&mut self, sample: &RemoteFerretSample) -> RemotePeerRig {
        let mut rig = FerretRig::new(
            &mut self.container,
            &format!("RemoteFerret_{}", sample.player_id),
            &self.shared_assets,
        );
        let mut gear_visuals = GearVisualSet::attach_to_rig(&mut rig, &self.mats, &self.mesh_cache);
        let loadout = gear_indices_to_loadout(sample.equipped_gear);
        gear_visuals.sync_visibility(&loadout);

        let safe_color = sanitize_rgb(sample.color_rgb);
        let mut nametag = build_nametag_label(sample.player_id, &sample.name, safe_color);
        self.container.add_child(&nametag);

        let (collar_attach, collar_mat) =
            attach_accent_collar(&mut rig, &self.collar_mesh, sample.player_id, safe_color);

        let safe_pos = sanitize_vec3(sample.pos_m);
        let safe_yaw = wrap_angle_rad(finite_or(sample.yaw_rad, 0.0));
        let safe_vel = sanitize_vec3(sample.vel_mps);
        let safe_scale = sanitize_visual_scale(sample.visual_scale);
        nametag.set_position(Vector3::new(
            safe_pos[0],
            safe_pos[1] + NAMETAG_HEIGHT_OFFSET_M * safe_scale,
            safe_pos[2],
        ));

        RemotePeerRig {
            player_id: sample.player_id,
            rig,
            gear_visuals,
            animator: FerretAnimator::new(),
            nametag,
            collar_attach,
            collar_mat,
            name: sample.name.clone(),
            color_rgb: safe_color,
            equipped_gear: sample.equipped_gear,
            pos: Vector3::new(safe_pos[0], safe_pos[1], safe_pos[2]),
            prev_yaw_rad: safe_yaw,
            prev_vert_vel_mps: safe_vel[1],
            was_on_floor: (sample.flags & REMOTE_FLAG_ON_FLOOR) != 0,
            was_in_water: (sample.flags & REMOTE_FLAG_IN_WATER) != 0,
            ragdoll_time_secs: 0.0,
            tackle_cooldown_secs: 0.0,
            last_seen_stamp: self.sync_stamp,
        }
    }

    fn free_peer(&mut self, peer: &mut RemotePeerRig) {
        peer.gear_visuals.shutdown();
        if peer.collar_attach.is_instance_valid() {
            if let Some(mut parent) = peer.collar_attach.get_parent() {
                parent.remove_child(&peer.collar_attach);
            }
            peer.collar_attach.queue_free();
        }
        let container_valid = self.container.is_instance_valid();
        if peer.nametag.is_instance_valid() {
            if container_valid && peer.nametag.get_parent().is_some() {
                self.container.remove_child(&peer.nametag);
            }
            peer.nametag.queue_free();
        }
        if peer.rig.root.is_instance_valid() {
            if container_valid && peer.rig.root.get_parent().is_some() {
                self.container.remove_child(&peer.rig.root);
            }
            peer.rig.root.queue_free();
        }
    }
}

fn attach_accent_collar(
    rig: &mut FerretRig,
    collar_mesh: &Gd<TorusMesh>,
    player_id: u16,
    rgb: [f32; 3],
) -> (Gd<BoneAttachment3D>, Gd<StandardMaterial3D>) {
    let mut attach = BoneAttachment3D::new_alloc();
    attach.set_name(&format!("RemoteCollarAttach_{player_id}"));
    attach.set_bone_name(FerretBone::Neck.name());

    let mut mat = StandardMaterial3D::new_gd();
    let col = Color::from_rgb(rgb[0], rgb[1], rgb[2]);
    mat.set_albedo(col);
    mat.set_roughness(0.38);
    mat.set_feature(godot::classes::base_material_3d::Feature::EMISSION, true);
    mat.set_emission(col);
    mat.set_emission_energy_multiplier(COLLAR_EMISSION_ENERGY);

    let mut band = MeshInstance3D::new_alloc();
    band.set_name(&format!("RemoteCollar_{player_id}"));
    band.set_mesh(collar_mesh);
    band.set_material_override(&mat);
    band.set_position(Vector3::new(0.0, COLLAR_OFFSET_Y_M, COLLAR_OFFSET_Z_M));
    band.set_rotation(Vector3::new(COLLAR_PITCH_RAD, 0.0, 0.0));
    band.set_cast_shadows_setting(ShadowCastingSetting::OFF);

    attach.add_child(&band);
    if rig.skeleton.is_instance_valid() {
        rig.skeleton.add_child(&attach);
    }
    (attach, mat)
}

fn build_nametag_label(player_id: u16, name: &str, rgb: [f32; 3]) -> Gd<Label3D> {
    let mut label = Label3D::new_alloc();
    label.set_name(&format!("RemoteTag_{player_id}"));
    label.set_billboard_mode(BillboardMode::ENABLED);
    label.set_pixel_size(NAMETAG_PIXEL_SIZE_M);
    label.set_font_size(NAMETAG_FONT_SIZE);
    label.set_outline_size(NAMETAG_OUTLINE_SIZE);
    label.set_outline_modulate(Color::from_rgb(
        NAMETAG_OUTLINE_RGB[0],
        NAMETAG_OUTLINE_RGB[1],
        NAMETAG_OUTLINE_RGB[2],
    ));
    label.set_horizontal_alignment(HorizontalAlignment::CENTER);
    label.set_vertical_alignment(VerticalAlignment::BOTTOM);
    label.set_draw_flag(DrawFlags::SHADED, false);
    label.set_draw_flag(DrawFlags::DOUBLE_SIDED, false);
    label.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    label.set_modulate(Color::from_rgb(rgb[0], rgb[1], rgb[2]));
    label.set_text(name);
    label
}

fn update_peer_rig(
    peer: &mut RemotePeerRig,
    sample: &RemoteFerretSample,
    dt_secs: f32,
    cam_pos: [f32; 3],
) {
    let safe_pos = sanitize_vec3(sample.pos_m);
    let safe_vel = sanitize_vec3(sample.vel_mps);
    let safe_yaw = wrap_angle_rad(finite_or(sample.yaw_rad, peer.prev_yaw_rad));
    let safe_scale = sanitize_visual_scale(sample.visual_scale);
    let safe_color = sanitize_rgb(sample.color_rgb);
    let is_ragdoll = (sample.flags & REMOTE_FLAG_RAGDOLL) != 0;
    let on_floor = (sample.flags & REMOTE_FLAG_ON_FLOOR) != 0;
    let in_water = (sample.flags & REMOTE_FLAG_IN_WATER) != 0;

    peer.pos = Vector3::new(safe_pos[0], safe_pos[1], safe_pos[2]);

    // Sync lazy wearable visuals strictly when equipped indices change.
    if peer.equipped_gear != sample.equipped_gear {
        peer.equipped_gear = sample.equipped_gear;
        let loadout = gear_indices_to_loadout(sample.equipped_gear);
        peer.gear_visuals.sync_visibility(&loadout);
    }

    // Sync nametag text and accent color (nametag + neck collar) strictly when changed.
    let color_dirty = color_changed(peer.color_rgb, safe_color);
    if color_dirty {
        peer.color_rgb = safe_color;
        let col = Color::from_rgb(safe_color[0], safe_color[1], safe_color[2]);
        peer.collar_mat.set_albedo(col);
        peer.collar_mat.set_emission(col);
        if peer.nametag.is_instance_valid() {
            peer.nametag.set_modulate(col);
        }
    }
    if peer.nametag.is_instance_valid() {
        if peer.name.as_str() != sample.name.as_str() {
            peer.name.clear();
            peer.name.push_str(&sample.name);
            peer.nametag.set_text(&peer.name);
        }
        peer.nametag.set_position(Vector3::new(
            safe_pos[0],
            safe_pos[1] + NAMETAG_HEIGHT_OFFSET_M * safe_scale,
            safe_pos[2],
        ));
        peer.nametag
            .set_visible(should_show_nametag(cam_pos, safe_pos, NAMETAG_MAX_DIST_M));
    }

    // Apply world transform (ragdoll quaternion when flopped, upright yaw otherwise) + scale.
    let rot_basis = if is_ragdoll {
        let q = sanitize_quat(sample.ragdoll_rot_quat);
        Basis::from_quaternion(Quaternion::new(q[0], q[1], q[2], q[3]))
    } else {
        Basis::from_axis_angle(Vector3::UP, safe_yaw)
    };
    let scaled_basis = if (safe_scale - 1.0).abs() > SCALE_UNIT_EPS {
        rot_basis.scaled(Vector3::splat(safe_scale))
    } else {
        rot_basis
    };
    if peer.rig.root.is_instance_valid() {
        let xf = Transform3D::new(scaled_basis, peer.pos);
        if peer.rig.root.is_inside_tree() {
            peer.rig.root.set_global_transform(xf);
        } else {
            peer.rig.root.set_transform(xf);
        }
    }

    // Drive canonical animation pose (ragdoll flail override while flopped).
    let turn_rate_rad_s = if dt_secs > 1.0e-4 {
        (wrap_angle_rad(safe_yaw - peer.prev_yaw_rad) / dt_secs)
            .clamp(-MAX_TURN_RATE_RAD_S, MAX_TURN_RATE_RAD_S)
    } else {
        0.0
    };
    let just_landed_speed_mps =
        if !peer.was_on_floor && on_floor && peer.prev_vert_vel_mps < MIN_LAND_DETECT_VERT_VEL_MPS {
            -peer.prev_vert_vel_mps
        } else {
            0.0
        };
    let just_exited_water = peer.was_in_water && !in_water;

    let (pose, shake_amp) = if is_ragdoll {
        peer.ragdoll_time_secs += dt_secs;
        let hspeed = (safe_vel[0] * safe_vel[0] + safe_vel[2] * safe_vel[2]).sqrt();
        let mut pose = build_sleepy_sploot_pose(peer.ragdoll_time_secs);
        let wobble = (peer.ragdoll_time_secs * (7.0 + hspeed.min(20.0) * 0.5)).sin() * 0.25;
        pose.set_euler(FerretBone::Tail3, [wobble * 0.7, wobble, 0.0]);
        pose.set_euler(FerretBone::EarL, [-0.18 - wobble * 0.4, -0.14, 0.28]);
        pose.set_euler(FerretBone::EarR, [-0.18 + wobble * 0.4, 0.14, -0.28]);
        (pose, 0.0)
    } else {
        peer.ragdoll_time_secs = 0.0;
        let anim_input = remote_sample_to_anim_input(
            safe_vel,
            turn_rate_rad_s,
            sample.flags,
            sample.attack_timer_secs,
            sample.dook_timer_secs,
            just_landed_speed_mps,
            just_exited_water,
        );
        let pose = peer.animator.step(dt_secs, anim_input);
        (pose, peer.animator.shake_amp())
    };
    peer.rig.apply_pose(&pose);
    peer.rig.set_fur_fx(sample.fur_wetness, shake_amp);

    peer.prev_yaw_rad = safe_yaw;
    peer.prev_vert_vel_mps = safe_vel[1];
    peer.was_on_floor = on_floor;
    peer.was_in_water = in_water;
}

/// Convert up to 5 network gear catalog indices into a canonical [`GearLoadout`].
///
/// [`REMOTE_GEAR_EMPTY`] and out-of-range indices are ignored safely without panicking.
pub fn gear_indices_to_loadout(indices: [u16; 5]) -> GearLoadout {
    let mut loadout = GearLoadout::new();
    loadout.unequip_all();
    for idx in indices {
        if idx == REMOTE_GEAR_EMPTY {
            continue;
        }
        if let Some(kind) = GearKind::from_index(idx as usize) {
            loadout.equip(kind);
        }
    }
    loadout
}

/// Returns `true` when `peer_pos` is within `max_dist_m` of `cam_pos` (inclusive) and all inputs
/// are finite.
pub fn should_show_nametag(cam_pos: [f32; 3], peer_pos: [f32; 3], max_dist_m: f32) -> bool {
    if !is_finite_arr3(cam_pos)
        || !is_finite_arr3(peer_pos)
        || !max_dist_m.is_finite()
        || max_dist_m <= 0.0
    {
        return false;
    }
    let dx = peer_pos[0] - cam_pos[0];
    let dy = peer_pos[1] - cam_pos[1];
    let dz = peer_pos[2] - cam_pos[2];
    let dist_sq = dx * dx + dy * dy + dz * dz;
    dist_sq.is_finite() && dist_sq <= max_dist_m * max_dist_m
}

/// Compute the launch impulse velocity (`m/s`) applied to a remote peer when tackled or
/// ragdoll-slammed by the local ferret.
///
/// Returns `None` if inputs are non-finite, distance exceeds [`TACKLE_RADIUS_M`], or local speed
/// is below [`TACKLE_MIN_SPEED_MPS`].
pub fn compute_remote_tackle_impulse(
    local_pos: [f32; 3],
    local_vel: [f32; 3],
    local_ragdoll: bool,
    peer_pos: [f32; 3],
) -> Option<[f32; 3]> {
    if !is_finite_arr3(local_pos) || !is_finite_arr3(local_vel) || !is_finite_arr3(peer_pos) {
        return None;
    }
    let dx = peer_pos[0] - local_pos[0];
    let dy = peer_pos[1] - local_pos[1];
    let dz = peer_pos[2] - local_pos[2];
    let dist_sq = dx * dx + dy * dy + dz * dz;
    if !dist_sq.is_finite() || dist_sq > TACKLE_RADIUS_M * TACKLE_RADIUS_M {
        return None;
    }
    let speed = (local_vel[0] * local_vel[0]
        + local_vel[1] * local_vel[1]
        + local_vel[2] * local_vel[2])
        .sqrt();
    if !speed.is_finite() || speed < TACKLE_MIN_SPEED_MPS {
        return None;
    }

    let horiz_sep = (dx * dx + dz * dz).sqrt();
    let horiz_vel = (local_vel[0] * local_vel[0] + local_vel[2] * local_vel[2]).sqrt();
    let (dir_x, dir_z) = if horiz_sep > 1.0e-3 {
        (dx / horiz_sep, dz / horiz_sep)
    } else if horiz_vel > 1.0e-3 {
        (local_vel[0] / horiz_vel, local_vel[2] / horiz_vel)
    } else {
        (0.0, 1.0)
    };

    let mult = if local_ragdoll {
        TACKLE_RAGDOLL_SPEED_MULT
    } else {
        1.0
    };
    let horiz_mag = (speed * TACKLE_IMPULSE_SCALE * mult).min(TACKLE_MAX_IMPULSE_MPS);
    let up_y = TACKLE_UPWARD_LIFT_MPS
        + if local_ragdoll {
            TACKLE_RAGDOLL_EXTRA_LIFT_MPS
        } else {
            0.0
        };
    let mut imp = [dir_x * horiz_mag, up_y, dir_z * horiz_mag];
    let mag = (imp[0] * imp[0] + imp[1] * imp[1] + imp[2] * imp[2]).sqrt();
    if mag > TACKLE_MAX_IMPULSE_MPS && mag.is_finite() {
        let s = TACKLE_MAX_IMPULSE_MPS / mag;
        imp[0] *= s;
        imp[1] *= s;
        imp[2] *= s;
    }
    Some(imp)
}

/// Clamp a remote ferret visual scale into `[0.25, 4.5]`, falling back to `1.0` if non-finite.
pub fn sanitize_visual_scale(scale: f32) -> f32 {
    if scale.is_finite() {
        scale.clamp(VISUAL_SCALE_MIN, VISUAL_SCALE_MAX)
    } else {
        1.0
    }
}

/// Normalize a `[x, y, z, w]` quaternion safely, falling back to identity `[0, 0, 0, 1]` on
/// non-finite or near-zero inputs.
pub fn sanitize_quat(q: [f32; 4]) -> [f32; 4] {
    if !q[0].is_finite() || !q[1].is_finite() || !q[2].is_finite() || !q[3].is_finite() {
        return [0.0, 0.0, 0.0, 1.0];
    }
    let len_sq = q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3];
    if !len_sq.is_finite() || len_sq <= 1.0e-6 {
        return [0.0, 0.0, 0.0, 1.0];
    }
    let inv = 1.0 / len_sq.sqrt();
    [q[0] * inv, q[1] * inv, q[2] * inv, q[3] * inv]
}

fn remote_sample_to_anim_input(
    vel_mps: [f32; 3],
    turn_rate_rad_s: f32,
    flags: u16,
    attack_timer_secs: f32,
    dook_timer_secs: f32,
    just_landed_speed_mps: f32,
    just_exited_water: bool,
) -> FerretAnimInput {
    let horiz_speed_mps = (vel_mps[0] * vel_mps[0] + vel_mps[2] * vel_mps[2]).sqrt();
    let in_water = (flags & REMOTE_FLAG_IN_WATER) != 0;
    let is_underwater = (flags & REMOTE_FLAG_UNDERWATER) != 0;
    let swim_pitch_rad = if is_underwater && horiz_speed_mps > 0.2 {
        vel_mps[1].atan2(horiz_speed_mps).clamp(-0.85, 0.85)
    } else {
        0.0
    };
    FerretAnimInput {
        horiz_speed_mps,
        vert_vel_mps: vel_mps[1],
        turn_rate_rad_s,
        on_floor: (flags & REMOTE_FLAG_ON_FLOOR) != 0,
        in_water,
        is_underwater,
        swim_pitch_rad,
        is_swim_boosting: in_water && (flags & REMOTE_FLAG_SPRINTING) != 0,
        is_crouching: (flags & REMOTE_FLAG_CROUCHING) != 0,
        is_sprinting: (flags & REMOTE_FLAG_SPRINTING) != 0,
        is_grabbing: (flags & REMOTE_FLAG_GRABBING) != 0,
        is_mounted: (flags & REMOTE_FLAG_MOUNTED) != 0,
        air_flipped: (flags & REMOTE_FLAG_AIR_FLIPPED) != 0,
        jetpack_active: (flags & REMOTE_FLAG_JETPACK) != 0,
        attack_timer_secs: finite_or(attack_timer_secs, 0.0).max(0.0),
        dook_timer_secs: finite_or(dook_timer_secs, 0.0).max(0.0),
        just_landed_speed_mps,
        is_sliding: (flags & REMOTE_FLAG_SLIDING) != 0,
        has_skates: (flags & REMOTE_FLAG_HAS_SKATES) != 0,
        glider_active: (flags & REMOTE_FLAG_GLIDER) != 0,
        just_exited_water,
        ..Default::default()
    }
}

#[inline]
fn is_finite_arr3(v: [f32; 3]) -> bool {
    v[0].is_finite() && v[1].is_finite() && v[2].is_finite()
}

#[inline]
fn finite_or(v: f32, fallback: f32) -> f32 {
    if v.is_finite() { v } else { fallback }
}

#[inline]
fn sanitize_dt(dt_secs: f32) -> f32 {
    if dt_secs.is_finite() {
        dt_secs.clamp(0.0, MAX_DT_SECS)
    } else {
        1.0 / 60.0
    }
}

#[inline]
fn sanitize_vec3(v: [f32; 3]) -> [f32; 3] {
    [
        finite_or(v[0], 0.0),
        finite_or(v[1], 0.0),
        finite_or(v[2], 0.0),
    ]
}

#[inline]
fn sanitize_rgb(rgb: [f32; 3]) -> [f32; 3] {
    [
        finite_or(rgb[0], 1.0).clamp(0.0, 1.0),
        finite_or(rgb[1], 1.0).clamp(0.0, 1.0),
        finite_or(rgb[2], 1.0).clamp(0.0, 1.0),
    ]
}

#[inline]
fn color_changed(a: [f32; 3], b: [f32; 3]) -> bool {
    (a[0] - b[0]).abs() > COLOR_DIFF_EPS
        || (a[1] - b[1]).abs() > COLOR_DIFF_EPS
        || (a[2] - b[2]).abs() > COLOR_DIFF_EPS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_flag_bits_match_canonical_order() {
        assert_eq!(REMOTE_FLAG_ON_FLOOR, 1 << 0);
        assert_eq!(REMOTE_FLAG_CROUCHING, 1 << 1);
        assert_eq!(REMOTE_FLAG_SPRINTING, 1 << 2);
        assert_eq!(REMOTE_FLAG_IN_WATER, 1 << 3);
        assert_eq!(REMOTE_FLAG_UNDERWATER, 1 << 4);
        assert_eq!(REMOTE_FLAG_RAGDOLL, 1 << 5);
        assert_eq!(REMOTE_FLAG_GRABBING, 1 << 6);
        assert_eq!(REMOTE_FLAG_MOUNTED, 1 << 7);
        assert_eq!(REMOTE_FLAG_AIR_FLIPPED, 1 << 8);
        assert_eq!(REMOTE_FLAG_JETPACK, 1 << 9);
        assert_eq!(REMOTE_FLAG_SLIDING, 1 << 10);
        assert_eq!(REMOTE_FLAG_GLIDER, 1 << 11);
        assert_eq!(REMOTE_FLAG_HAS_SKATES, 1 << 12);
        assert_eq!(REMOTE_GEAR_EMPTY, u16::MAX);
    }

    #[test]
    fn gear_indices_to_loadout_equips_valid_slots_and_ignores_empty_or_oob() {
        let empty = gear_indices_to_loadout([REMOTE_GEAR_EMPTY; 5]);
        assert_eq!(empty.equipped_count(), 0);

        let mixed = gear_indices_to_loadout([
            GearKind::RedSoloCup as u16,
            GearKind::LaserVisor as u16,
            GearKind::ChaosSnowglobe as u16, // highest catalog index (149)
            999,                             // out of bounds -> ignored
            REMOTE_GEAR_EMPTY,
        ]);
        assert_eq!(mixed.equipped_count(), 3);
        assert!(mixed.is_equipped(GearKind::RedSoloCup));
        assert!(mixed.is_equipped(GearKind::LaserVisor));
        assert!(mixed.is_equipped(GearKind::ChaosSnowglobe));
    }

    #[test]
    fn should_show_nametag_culls_by_distance_and_rejects_non_finite() {
        assert!(should_show_nametag([0.0, 0.0, 0.0], [10.0, 0.0, 0.0], NAMETAG_MAX_DIST_M));
        assert!(should_show_nametag([0.0, 0.0, 0.0], [140.0, 0.0, 0.0], NAMETAG_MAX_DIST_M));
        assert!(!should_show_nametag([0.0, 0.0, 0.0], [140.1, 0.0, 0.0], NAMETAG_MAX_DIST_M));
        assert!(!should_show_nametag([f32::NAN, 0.0, 0.0], [0.0, 0.0, 0.0], NAMETAG_MAX_DIST_M));
        assert!(!should_show_nametag([0.0, 0.0, 0.0], [0.0, f32::INFINITY, 0.0], NAMETAG_MAX_DIST_M));
        assert!(!should_show_nametag([0.0, 0.0, 0.0], [0.0, 0.0, 0.0], 0.0));
        assert!(!should_show_nametag([0.0, 0.0, 0.0], [0.0, 0.0, 0.0], -5.0));
    }

    #[test]
    fn compute_remote_tackle_impulse_respects_radius_speed_and_ragdoll_boost() {
        // Too far away.
        assert_eq!(
            compute_remote_tackle_impulse([0.0, 0.0, 0.0], [12.0, 0.0, 0.0], false, [2.0, 0.0, 0.0]),
            None
        );
        // Too slow.
        assert_eq!(
            compute_remote_tackle_impulse([0.0, 0.0, 0.0], [6.0, 0.0, 0.0], false, [1.0, 0.0, 0.0]),
            None
        );
        // Non-finite input.
        assert_eq!(
            compute_remote_tackle_impulse([f32::NAN, 0.0, 0.0], [12.0, 0.0, 0.0], false, [1.0, 0.0, 0.0]),
            None
        );

        let standing = compute_remote_tackle_impulse(
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            false,
            [1.0, 0.0, 0.0],
        )
        .expect("standing tackle");
        let ragdoll = compute_remote_tackle_impulse(
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            true,
            [1.0, 0.0, 0.0],
        )
        .expect("ragdoll tackle");

        assert!(standing[0] > 0.0);
        assert!(standing[1] >= TACKLE_UPWARD_LIFT_MPS - 1.0e-3);
        assert!(ragdoll[0] > standing[0]);
        assert!(ragdoll[1] > standing[1]);

        let huge = compute_remote_tackle_impulse(
            [0.0, 0.0, 0.0],
            [90.0, 0.0, 0.0],
            true,
            [0.5, 0.0, 0.0],
        )
        .expect("clamped tackle");
        let mag = (huge[0] * huge[0] + huge[1] * huge[1] + huge[2] * huge[2]).sqrt();
        assert!(mag <= TACKLE_MAX_IMPULSE_MPS + 1.0e-3);
    }

    #[test]
    fn sanitize_visual_scale_and_quat_guard_invalid_values() {
        assert_eq!(sanitize_visual_scale(1.0), 1.0);
        assert_eq!(sanitize_visual_scale(0.05), VISUAL_SCALE_MIN);
        assert_eq!(sanitize_visual_scale(99.0), VISUAL_SCALE_MAX);
        assert_eq!(sanitize_visual_scale(f32::NAN), 1.0);
        assert_eq!(sanitize_visual_scale(f32::INFINITY), 1.0);

        assert_eq!(sanitize_quat([0.0, 0.0, 0.0, 0.0]), [0.0, 0.0, 0.0, 1.0]);
        assert_eq!(sanitize_quat([f32::NAN, 0.0, 0.0, 1.0]), [0.0, 0.0, 0.0, 1.0]);
        let q = sanitize_quat([0.0, 2.0, 0.0, 2.0]);
        let len = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
        assert!((len - 1.0).abs() < 1.0e-5);
        assert!((q[1] - std::f32::consts::FRAC_1_SQRT_2).abs() < 1.0e-5);
        assert!((q[3] - std::f32::consts::FRAC_1_SQRT_2).abs() < 1.0e-5);
    }

    #[test]
    fn remote_sample_to_anim_input_maps_all_flags_and_swim_pitch() {
        let flags = REMOTE_FLAG_IN_WATER
            | REMOTE_FLAG_UNDERWATER
            | REMOTE_FLAG_SPRINTING
            | REMOTE_FLAG_GRABBING
            | REMOTE_FLAG_HAS_SKATES;
        let inp = remote_sample_to_anim_input(
            [0.0, 3.0, 4.0],
            1.5,
            flags,
            0.2,
            0.4,
            0.0,
            false,
        );
        assert!(inp.in_water);
        assert!(inp.is_underwater);
        assert!(inp.is_swim_boosting);
        assert!(inp.is_sprinting);
        assert!(inp.is_grabbing);
        assert!(inp.has_skates);
        assert!(!inp.on_floor);
        assert!((inp.horiz_speed_mps - 4.0).abs() < 1.0e-4);
        assert!((inp.swim_pitch_rad - (3.0_f32).atan2(4.0)).abs() < 1.0e-4);
        assert!((inp.attack_timer_secs - 0.2).abs() < 1.0e-4);
        assert!((inp.dook_timer_secs - 0.4).abs() < 1.0e-4);
    }
}
