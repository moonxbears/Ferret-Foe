//! 3D world-space visuals and pooled sprint-race waypoint markers for all island activities
//! (GDExtension bridge).
//!
//! Renders Golden Ferret Trophies, Aerial Stunt Rings, Timed District Challenge beacons, Sprint
//! Race start arches, pooled active/preview checkpoint gates, and an overhead directional arrow
//! using shared [`MeshCache`] geometry and [`MaterialPalette`] materials. Zero `RenderingDevice`
//! calls (100% `--headless` safe), zero per-frame heap allocations, and distance-culled updates
//! across the `4.0 × 2.2 km` island.

use crate::game::activities::{ActivityTracker, WorldActivitiesLayout};
use crate::world::materials::MaterialPalette;
use crate::world::mesh_cache::MeshCache;
use godot::classes::base_material_3d::{CullMode, Feature, Flags, ShadingMode, Transparency};
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::{ArrayMesh, Material, Mesh, MeshInstance3D, Node3D, StandardMaterial3D};
use godot::prelude::*;
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};

// Distance-culling thresholds around `player_pos`.
const TROPHY_CULL_DIST_M: f32 = 130.0;
const STUNT_RING_CULL_DIST_M: f32 = 200.0;
const BEACON_CULL_DIST_M: f32 = 220.0;
const ACTIVE_BEACON_CULL_DIST_M: f32 = 600.0;
const RACE_START_CULL_DIST_M: f32 = 220.0;
const ACTIVE_RACE_GATE_CULL_DIST_M: f32 = 900.0;

// Shared mesh geometry offsets (derived from grounded `MeshCache` buffers).
const TROPHY_MESH_CENTER_Y_M: f32 = 0.885;
const STUNT_RING_MESH_CENTER_Y_M: f32 = 2.62;

// Trophy visuals & animation.
const TROPHY_SCALE: f32 = 1.15;
const TROPHY_BOB_AMPLITUDE_M: f32 = 0.26;
const TROPHY_BOB_SPEED_RAD_S: f32 = 2.4;
const TROPHY_SPIN_SPEED_RAD_S: f32 = 1.65;
const TROPHY_HALO_SPIN_SPEED_RAD_S: f32 = 2.5;
const TROPHY_HALO_TILT_RAD: f32 = 0.34;
const TROPHY_PHASE_STEP_RAD: f32 = 0.73;

// Stunt ring visuals & animation.
const STUNT_RING_SCALE: f32 = 1.25;
const STUNT_RING_PULSE_AMPLITUDE: f32 = 0.055;
const STUNT_RING_PULSE_SPEED_RAD_S: f32 = 3.1;
const STUNT_RING_PHASE_STEP_RAD: f32 = 0.61;

// Challenge beacon visuals & animation.
const CHALLENGE_BEAM_HEIGHT_M: f32 = 48.0;
const CHALLENGE_BEAM_DIAMETER_M: f32 = 1.50;
const CHALLENGE_EMBLEM_BASE_Y_M: f32 = 2.55;
const CHALLENGE_EMBLEM_BOB_M: f32 = 0.32;
const CHALLENGE_EMBLEM_SPIN_RAD_S: f32 = 1.8;
const CHALLENGE_ACTIVE_SPIN_MULT: f32 = 2.2;
const CHALLENGE_PULSE_SPEED_RAD_S: f32 = 3.6;

// Sprint race start arch & pooled checkpoint gate visuals.
const RACE_START_BEAM_HEIGHT_M: f32 = 44.0;
const RACE_START_BEAM_DIAMETER_M: f32 = 1.40;
const RACE_GATE_GROUND_OFFSET_Y_M: f32 = -1.55;
const ACTIVE_GATE_RING_SCALE: f32 = 1.18;
const ACTIVE_GATE_BEAM_HEIGHT_M: f32 = 68.0;
const ACTIVE_GATE_BEAM_DIAMETER_M: f32 = 2.10;
const ACTIVE_GATE_PULSE_SPEED_RAD_S: f32 = 5.2;
const PREVIEW_GATE_RING_SCALE: f32 = 1.05;
const PREVIEW_GATE_BEAM_HEIGHT_M: f32 = 44.0;
const PREVIEW_GATE_BEAM_DIAMETER_M: f32 = 1.10;

// Floating directional arrow above the ferret during active Sprint Races.
const ARROW_HEIGHT_ABOVE_PLAYER_M: f32 = 2.45;
const ARROW_BOB_AMPLITUDE_M: f32 = 0.16;
const ARROW_BOB_SPEED_RAD_S: f32 = 4.4;
const ARROW_MIN_HORIZ_DIST_SQ_M2: f32 = 0.25;

/// Visual state for challenge beacons and sprint race start arches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BeaconVisualState {
    Available,
    Active,
    Completed,
}

/// Visual state for the pooled active race checkpoint gate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GateVisualStyle {
    Checkpoint,
    Finish,
}

/// Shared materials created once at startup for all activity world markers.
struct ActivityMaterials {
    pedestal_base: Gd<Material>,
    race_arch_vc: Gd<Material>,
    trophy_vc_glow: Gd<Material>,
    trophy_halo: Gd<Material>,
    trophy_gem: Gd<Material>,
    stunt_ring_active: Gd<Material>,
    stunt_ring_inner_glow: Gd<Material>,
    stunt_ring_cleared: Gd<Material>,
    beacon_available_solid: Gd<Material>,
    beacon_available_beam: Gd<Material>,
    beacon_active_solid: Gd<Material>,
    beacon_active_beam: Gd<Material>,
    beacon_completed_solid: Gd<Material>,
    beacon_completed_beam: Gd<Material>,
    race_start_available_solid: Gd<Material>,
    race_start_available_beam: Gd<Material>,
    race_start_active_solid: Gd<Material>,
    race_start_active_beam: Gd<Material>,
    race_start_completed_solid: Gd<Material>,
    race_start_completed_beam: Gd<Material>,
    active_gate_solid: Gd<Material>,
    active_gate_inner: Gd<Material>,
    active_gate_beam: Gd<Material>,
    finish_gate_solid: Gd<Material>,
    finish_gate_inner: Gd<Material>,
    finish_gate_beam: Gd<Material>,
    preview_gate_hoop: Gd<Material>,
    preview_gate_beam: Gd<Material>,
    arrow_checkpoint: Gd<Material>,
    arrow_finish: Gd<Material>,
}

impl ActivityMaterials {
    fn new(mats: &MaterialPalette) -> Self {
        let mut trophy_vc_glow = StandardMaterial3D::new_gd();
        trophy_vc_glow.set_albedo(Color::WHITE);
        trophy_vc_glow.set_flag(Flags::ALBEDO_FROM_VERTEX_COLOR, true);
        trophy_vc_glow.set_metallic(0.70);
        trophy_vc_glow.set_roughness(0.22);
        trophy_vc_glow.set_feature(Feature::EMISSION, true);
        trophy_vc_glow.set_emission(Color::from_rgb(0.95, 0.72, 0.14));
        trophy_vc_glow.set_emission_energy_multiplier(0.65);

        let mut stunt_ring_active = StandardMaterial3D::new_gd();
        stunt_ring_active.set_albedo(Color::WHITE);
        stunt_ring_active.set_flag(Flags::ALBEDO_FROM_VERTEX_COLOR, true);
        stunt_ring_active.set_metallic(0.35);
        stunt_ring_active.set_roughness(0.28);
        stunt_ring_active.set_feature(Feature::EMISSION, true);
        stunt_ring_active.set_emission(Color::from_rgb(1.0, 0.68, 0.12));
        stunt_ring_active.set_emission_energy_multiplier(1.15);

        Self {
            pedestal_base: mats.stone_dark.clone().upcast(),
            race_arch_vc: mats.vertex_color_lit.clone().upcast(),
            trophy_vc_glow: trophy_vc_glow.upcast(),
            trophy_halo: make_unshaded_alpha(1.0, 0.88, 0.28, 0.82, true),
            trophy_gem: make_unshaded_solid(1.0, 0.96, 0.52),
            stunt_ring_active: stunt_ring_active.upcast(),
            stunt_ring_inner_glow: make_unshaded_alpha(1.0, 0.82, 0.22, 0.42, true),
            stunt_ring_cleared: make_unshaded_alpha(0.32, 0.72, 0.56, 0.30, true),
            beacon_available_solid: make_unshaded_solid(1.0, 0.72, 0.16),
            beacon_available_beam: make_unshaded_alpha(1.0, 0.68, 0.14, 0.26, true),
            beacon_active_solid: make_unshaded_solid(1.0, 0.96, 0.42),
            beacon_active_beam: make_unshaded_alpha(1.0, 0.88, 0.24, 0.42, true),
            beacon_completed_solid: make_unshaded_solid(0.24, 0.92, 0.56),
            beacon_completed_beam: make_unshaded_alpha(0.20, 0.86, 0.52, 0.18, true),
            race_start_available_solid: make_unshaded_solid(0.16, 0.90, 1.0),
            race_start_available_beam: make_unshaded_alpha(0.14, 0.86, 1.0, 0.28, true),
            race_start_active_solid: make_unshaded_solid(0.68, 1.0, 1.0),
            race_start_active_beam: make_unshaded_alpha(0.24, 0.96, 1.0, 0.42, true),
            race_start_completed_solid: make_unshaded_solid(0.24, 0.92, 0.62),
            race_start_completed_beam: make_unshaded_alpha(0.22, 0.88, 0.60, 0.18, true),
            active_gate_solid: make_unshaded_solid(0.12, 0.96, 1.0),
            active_gate_inner: make_unshaded_alpha(0.36, 1.0, 1.0, 0.45, true),
            active_gate_beam: make_unshaded_alpha(0.12, 0.94, 1.0, 0.34, true),
            finish_gate_solid: make_unshaded_solid(1.0, 0.88, 0.20),
            finish_gate_inner: make_unshaded_alpha(1.0, 0.96, 0.42, 0.50, true),
            finish_gate_beam: make_unshaded_alpha(1.0, 0.86, 0.22, 0.38, true),
            preview_gate_hoop: make_unshaded_alpha(0.42, 0.86, 1.0, 0.34, true),
            preview_gate_beam: make_unshaded_alpha(0.36, 0.82, 1.0, 0.16, true),
            arrow_checkpoint: make_unshaded_solid(0.16, 0.96, 1.0),
            arrow_finish: make_unshaded_solid(1.0, 0.88, 0.20),
        }
    }
}

struct TrophyVisual {
    root: Gd<Node3D>,
    spin_group: Gd<Node3D>,
    halo: Gd<Node3D>,
    base_pos: Vector3,
    phase_rad: f32,
    visible: bool,
}

struct StuntRingVisual {
    root: Gd<Node3D>,
    ring_mesh: Gd<MeshInstance3D>,
    inner_glow: Gd<MeshInstance3D>,
    base_pos: Vector3,
    phase_rad: f32,
    cleared: bool,
    visible: bool,
}

struct ChallengeBeaconVisual {
    root: Gd<Node3D>,
    ring_mesh: Gd<MeshInstance3D>,
    emblem: Gd<MeshInstance3D>,
    beam: Gd<MeshInstance3D>,
    base_pos: Vector3,
    phase_rad: f32,
    state: BeaconVisualState,
    visible: bool,
}

struct RaceStartVisual {
    root: Gd<Node3D>,
    ring_mesh: Gd<MeshInstance3D>,
    beam: Gd<MeshInstance3D>,
    base_pos: Vector3,
    phase_rad: f32,
    state: BeaconVisualState,
    visible: bool,
}

struct ActiveGateVisual {
    root: Gd<Node3D>,
    ring_group: Gd<Node3D>,
    ring_mesh: Gd<MeshInstance3D>,
    inner_glow: Gd<MeshInstance3D>,
    beam: Gd<MeshInstance3D>,
    style: GateVisualStyle,
    visible: bool,
}

struct PreviewGateVisual {
    root: Gd<Node3D>,
    beam: Gd<MeshInstance3D>,
    visible: bool,
}

struct WaypointArrowVisual {
    root: Gd<Node3D>,
    shaft: Gd<MeshInstance3D>,
    tip: Gd<MeshInstance3D>,
    style: GateVisualStyle,
    visible: bool,
}

/// Manages all 3D world activity markers, beacons, and pooled race checkpoints across the island.
pub struct ActivityWorld {
    root: Option<Gd<Node3D>>,
    mats: ActivityMaterials,
    trophies: Vec<TrophyVisual>,
    rings: Vec<StuntRingVisual>,
    challenges: Vec<ChallengeBeaconVisual>,
    race_starts: Vec<RaceStartVisual>,
    active_gate: ActiveGateVisual,
    preview_gate: PreviewGateVisual,
    waypoint_arrow: WaypointArrowVisual,
}

impl ActivityWorld {
    /// Spawns all distance-culled activity visuals and pooled race markers under `parent`.
    pub fn new(
        parent: &mut Gd<Node3D>,
        layout: &WorldActivitiesLayout,
        mats: &MaterialPalette,
        mesh_cache: &MeshCache,
    ) -> Self {
        let mut root = Node3D::new_alloc();
        root.set_name("WorldActivities");
        root.set_physics_interpolation_mode(godot::classes::node::PhysicsInterpolationMode::OFF);
        parent.add_child(&root);

        let activity_mats = ActivityMaterials::new(mats);

        let trophies = build_trophy_visuals(&mut root, layout, &activity_mats, mesh_cache);
        let rings = build_stunt_ring_visuals(&mut root, layout, &activity_mats, mesh_cache);
        let challenges = build_challenge_visuals(&mut root, layout, &activity_mats, mesh_cache);
        let race_starts = build_race_start_visuals(&mut root, layout, &activity_mats, mesh_cache);
        let active_gate = build_active_gate_visual(&mut root, &activity_mats, mesh_cache);
        let preview_gate = build_preview_gate_visual(&mut root, &activity_mats, mesh_cache);
        let waypoint_arrow = build_waypoint_arrow_visual(&mut root, &activity_mats, mesh_cache);

        Self {
            root: Some(root),
            mats: activity_mats,
            trophies,
            rings,
            challenges,
            race_starts,
            active_gate,
            preview_gate,
            waypoint_arrow,
        }
    }

    /// Returns unique shader-pipeline material templates for startup prewarm.
    pub fn materials_for_prewarm(&self) -> Vec<Gd<Material>> {
        vec![
            self.mats.trophy_vc_glow.clone(),
            self.mats.stunt_ring_active.clone(),
            self.mats.stunt_ring_inner_glow.clone(),
            self.mats.stunt_ring_cleared.clone(),
            self.mats.beacon_available_solid.clone(),
            self.mats.beacon_available_beam.clone(),
            self.mats.active_gate_solid.clone(),
            self.mats.active_gate_inner.clone(),
            self.mats.active_gate_beam.clone(),
        ]
    }

    /// Updates distance culling, state tints, pooled race gates, and animations with zero heap allocs.
    pub fn update_visuals(
        &mut self,
        tracker: &ActivityTracker,
        player_pos: Vector3,
        world_secs: f32,
    ) {
        let Some(root) = &self.root else {
            return;
        };
        if !root.is_instance_valid() || !player_pos.is_finite() || !world_secs.is_finite() {
            return;
        }

        self.update_trophies(tracker, player_pos, world_secs);
        self.update_stunt_rings(tracker, player_pos, world_secs);
        self.update_challenge_beacons(tracker, player_pos, world_secs);
        self.update_race_starts(tracker, player_pos, world_secs);
        self.update_active_race_markers(tracker, player_pos, world_secs);
    }

    /// Frees the `"WorldActivities"` scene subtree cleanly during game teardown.
    pub fn shutdown(&mut self) {
        if let Some(mut root) = self.root.take() {
            if root.is_instance_valid() {
                root.queue_free();
            }
        }
        self.trophies.clear();
        self.rings.clear();
        self.challenges.clear();
        self.race_starts.clear();
    }

    fn update_trophies(
        &mut self,
        tracker: &ActivityTracker,
        player_pos: Vector3,
        world_secs: f32,
    ) {
        for (idx, trophy) in self.trophies.iter_mut().enumerate() {
            if !trophy.root.is_instance_valid() {
                continue;
            }
            let show = !tracker.is_trophy_found(idx)
                && is_within_distance(player_pos, trophy.base_pos, TROPHY_CULL_DIST_M);
            if trophy.visible != show {
                trophy.visible = show;
                trophy.root.set_visible(show);
            }
            if !show {
                continue;
            }

            let bob_y = (world_secs * TROPHY_BOB_SPEED_RAD_S + trophy.phase_rad).sin()
                * TROPHY_BOB_AMPLITUDE_M;
            trophy.root.set_position(Vector3::new(
                trophy.base_pos.x,
                trophy.base_pos.y + bob_y,
                trophy.base_pos.z,
            ));
            if trophy.spin_group.is_instance_valid() {
                trophy.spin_group.set_rotation(Vector3::new(
                    0.0,
                    world_secs * TROPHY_SPIN_SPEED_RAD_S + trophy.phase_rad,
                    0.0,
                ));
            }
            if trophy.halo.is_instance_valid() {
                trophy.halo.set_rotation(Vector3::new(
                    TROPHY_HALO_TILT_RAD,
                    -world_secs * TROPHY_HALO_SPIN_SPEED_RAD_S + trophy.phase_rad,
                    TROPHY_HALO_TILT_RAD * 0.5,
                ));
            }
        }
    }

    fn update_stunt_rings(
        &mut self,
        tracker: &ActivityTracker,
        player_pos: Vector3,
        world_secs: f32,
    ) {
        for (idx, ring) in self.rings.iter_mut().enumerate() {
            if !ring.root.is_instance_valid() {
                continue;
            }
            let cleared = tracker.is_ring_cleared(idx);
            if ring.cleared != cleared {
                ring.cleared = cleared;
                if cleared {
                    if ring.ring_mesh.is_instance_valid() {
                        ring.ring_mesh
                            .set_material_override(&self.mats.stunt_ring_cleared);
                    }
                    if ring.inner_glow.is_instance_valid() {
                        ring.inner_glow.set_visible(false);
                    }
                    ring.root.set_scale(Vector3::ONE);
                } else {
                    if ring.ring_mesh.is_instance_valid() {
                        ring.ring_mesh
                            .set_material_override(&self.mats.stunt_ring_active);
                    }
                    if ring.inner_glow.is_instance_valid() {
                        ring.inner_glow.set_visible(true);
                    }
                }
            }

            let show = is_within_distance(player_pos, ring.base_pos, STUNT_RING_CULL_DIST_M);
            if ring.visible != show {
                ring.visible = show;
                ring.root.set_visible(show);
            }
            if !show || cleared {
                continue;
            }

            let pulse = pulse_scale(
                world_secs,
                STUNT_RING_PULSE_SPEED_RAD_S,
                ring.phase_rad,
                STUNT_RING_PULSE_AMPLITUDE,
            );
            ring.root.set_scale(Vector3::splat(pulse));
        }
    }

    fn update_challenge_beacons(
        &mut self,
        tracker: &ActivityTracker,
        player_pos: Vector3,
        world_secs: f32,
    ) {
        for (idx, beacon) in self.challenges.iter_mut().enumerate() {
            if !beacon.root.is_instance_valid() {
                continue;
            }
            let desired_state = resolve_beacon_state(
                tracker.is_challenge_active(idx),
                tracker.is_challenge_completed(idx),
            );
            if beacon.state != desired_state {
                beacon.state = desired_state;
                apply_challenge_materials(beacon, desired_state, &self.mats);
            }

            let cull_dist_m = if desired_state == BeaconVisualState::Active {
                ACTIVE_BEACON_CULL_DIST_M
            } else {
                BEACON_CULL_DIST_M
            };
            let show = is_within_distance(player_pos, beacon.base_pos, cull_dist_m);
            if beacon.visible != show {
                beacon.visible = show;
                beacon.root.set_visible(show);
            }
            if !show {
                continue;
            }

            let spin_mult = match desired_state {
                BeaconVisualState::Active => CHALLENGE_ACTIVE_SPIN_MULT,
                BeaconVisualState::Available => 1.0,
                BeaconVisualState::Completed => 0.65,
            };
            let bob_y = (world_secs * CHALLENGE_PULSE_SPEED_RAD_S * 0.65 + beacon.phase_rad).sin()
                * CHALLENGE_EMBLEM_BOB_M;
            if beacon.emblem.is_instance_valid() {
                beacon.emblem.set_position(Vector3::new(
                    0.0,
                    CHALLENGE_EMBLEM_BASE_Y_M + bob_y,
                    0.0,
                ));
                beacon.emblem.set_rotation(Vector3::new(
                    FRAC_PI_4,
                    world_secs * CHALLENGE_EMBLEM_SPIN_RAD_S * spin_mult + beacon.phase_rad,
                    FRAC_PI_4,
                ));
            }

            let (base_width, pulse_amp) = match desired_state {
                BeaconVisualState::Active => (1.35, 0.16),
                BeaconVisualState::Available => (1.0, 0.08),
                BeaconVisualState::Completed => (0.72, 0.04),
            };
            let beam_w = CHALLENGE_BEAM_DIAMETER_M
                * base_width
                * pulse_scale(
                    world_secs,
                    CHALLENGE_PULSE_SPEED_RAD_S,
                    beacon.phase_rad,
                    pulse_amp,
                );
            if beacon.beam.is_instance_valid() {
                beacon
                    .beam
                    .set_scale(Vector3::new(beam_w, CHALLENGE_BEAM_HEIGHT_M, beam_w));
            }
        }
    }

    fn update_race_starts(
        &mut self,
        tracker: &ActivityTracker,
        player_pos: Vector3,
        world_secs: f32,
    ) {
        for (idx, start) in self.race_starts.iter_mut().enumerate() {
            if !start.root.is_instance_valid() {
                continue;
            }
            let desired_state =
                resolve_beacon_state(tracker.is_race_active(idx), tracker.is_race_completed(idx));
            if start.state != desired_state {
                start.state = desired_state;
                apply_race_start_materials(start, desired_state, &self.mats);
            }

            let show = is_within_distance(player_pos, start.base_pos, RACE_START_CULL_DIST_M);
            if start.visible != show {
                start.visible = show;
                start.root.set_visible(show);
            }
            if !show {
                continue;
            }

            let (base_width, pulse_amp) = match desired_state {
                BeaconVisualState::Active => (1.28, 0.14),
                BeaconVisualState::Available => (1.0, 0.08),
                BeaconVisualState::Completed => (0.72, 0.04),
            };
            let beam_w = RACE_START_BEAM_DIAMETER_M
                * base_width
                * pulse_scale(
                    world_secs,
                    CHALLENGE_PULSE_SPEED_RAD_S,
                    start.phase_rad,
                    pulse_amp,
                );
            if start.beam.is_instance_valid() {
                start
                    .beam
                    .set_scale(Vector3::new(beam_w, RACE_START_BEAM_HEIGHT_M, beam_w));
            }
        }
    }

    fn update_active_race_markers(
        &mut self,
        tracker: &ActivityTracker,
        player_pos: Vector3,
        world_secs: f32,
    ) {
        let Some(race) = tracker.active_race() else {
            set_active_gate_visible(&mut self.active_gate, false);
            set_preview_gate_visible(&mut self.preview_gate, false);
            set_waypoint_arrow_visible(&mut self.waypoint_arrow, false);
            return;
        };

        let is_finish_gate = race.next_gate_index + 1 >= race.total_gates;
        let gate_style = if is_finish_gate {
            GateVisualStyle::Finish
        } else {
            GateVisualStyle::Checkpoint
        };

        // 1. Pooled active target checkpoint gate.
        let gate_pos = vec3_from_array(race.next_gate_pos);
        let show_gate = is_within_distance(player_pos, gate_pos, ACTIVE_RACE_GATE_CULL_DIST_M);
        set_active_gate_visible(&mut self.active_gate, show_gate);
        if show_gate && self.active_gate.root.is_instance_valid() {
            if self.active_gate.style != gate_style {
                self.active_gate.style = gate_style;
                apply_active_gate_materials(&mut self.active_gate, gate_style, &self.mats);
            }
            self.active_gate.root.set_position(gate_pos);
            self.active_gate
                .root
                .set_rotation(Vector3::new(0.0, race.next_gate_yaw_rad, 0.0));

            let pulse = pulse_scale(world_secs, ACTIVE_GATE_PULSE_SPEED_RAD_S, 0.0, 0.075);
            if self.active_gate.ring_group.is_instance_valid() {
                self.active_gate.ring_group.set_scale(Vector3::splat(pulse));
            }

            let beam_w = ACTIVE_GATE_BEAM_DIAMETER_M
                * pulse_scale(world_secs, ACTIVE_GATE_PULSE_SPEED_RAD_S, 0.4, 0.18);
            if self.active_gate.beam.is_instance_valid() {
                self.active_gate
                    .beam
                    .set_scale(Vector3::new(beam_w, ACTIVE_GATE_BEAM_HEIGHT_M, beam_w));
            }
        }

        // 2. Pooled next-gate preview marker (shown whenever another gate follows).
        if let Some(preview_arr) = race.preview_gate_pos {
            let preview_pos = vec3_from_array(preview_arr);
            let show_preview =
                is_within_distance(player_pos, preview_pos, ACTIVE_RACE_GATE_CULL_DIST_M);
            set_preview_gate_visible(&mut self.preview_gate, show_preview);
            if show_preview && self.preview_gate.root.is_instance_valid() {
                self.preview_gate.root.set_position(preview_pos);
                self.preview_gate.root.set_rotation(Vector3::new(
                    0.0,
                    race.preview_gate_yaw_rad.unwrap_or(0.0),
                    0.0,
                ));
                let preview_w = PREVIEW_GATE_BEAM_DIAMETER_M
                    * pulse_scale(world_secs, CHALLENGE_PULSE_SPEED_RAD_S, 1.2, 0.08);
                if self.preview_gate.beam.is_instance_valid() {
                    self.preview_gate.beam.set_scale(Vector3::new(
                        preview_w,
                        PREVIEW_GATE_BEAM_HEIGHT_M,
                        preview_w,
                    ));
                }
            }
        } else {
            set_preview_gate_visible(&mut self.preview_gate, false);
        }

        // 3. Pooled 3D floating directional arrow above the ferret pointing horizontally to target gate.
        let yaw_opt = horizontal_yaw_to_target(
            [player_pos.x, player_pos.z],
            [gate_pos.x, gate_pos.z],
        );
        if let Some(yaw_rad) = yaw_opt {
            set_waypoint_arrow_visible(&mut self.waypoint_arrow, true);
            if self.waypoint_arrow.root.is_instance_valid() {
                if self.waypoint_arrow.style != gate_style {
                    self.waypoint_arrow.style = gate_style;
                    apply_arrow_materials(&mut self.waypoint_arrow, gate_style, &self.mats);
                }
                let bob_y = (world_secs * ARROW_BOB_SPEED_RAD_S).sin() * ARROW_BOB_AMPLITUDE_M;
                self.waypoint_arrow.root.set_position(Vector3::new(
                    player_pos.x,
                    player_pos.y + ARROW_HEIGHT_ABOVE_PLAYER_M + bob_y,
                    player_pos.z,
                ));
                self.waypoint_arrow
                    .root
                    .set_rotation(Vector3::new(0.0, yaw_rad, 0.0));
            }
        } else {
            set_waypoint_arrow_visible(&mut self.waypoint_arrow, false);
        }
    }
}

// ---- Visual builders (called once during ActivityWorld::new) ----

fn build_trophy_visuals(
    root: &mut Gd<Node3D>,
    layout: &WorldActivitiesLayout,
    mats: &ActivityMaterials,
    mesh_cache: &MeshCache,
) -> Vec<TrophyVisual> {
    let mut group = Node3D::new_alloc();
    group.set_name("Trophies");
    root.add_child(&group);

    let mut out = Vec::with_capacity(layout.trophies.len());
    for (idx, trophy) in layout.trophies.iter().enumerate() {
        let base_pos = vec3_from_array(trophy.pos);

        let mut node = Node3D::new_alloc();
        node.set_name(&format!("Trophy_{idx:02}"));
        node.set_position(base_pos);
        node.set_visible(false);

        let mut spin_group = Node3D::new_alloc();
        spin_group.set_name("SpinGroup");
        attach_mesh(
            &mut spin_group,
            "Figurine",
            &mesh_cache.golden_ferret_trophy,
            &mats.trophy_vc_glow,
            Vector3::new(0.0, -TROPHY_MESH_CENTER_Y_M * TROPHY_SCALE, 0.0),
            Vector3::ZERO,
            Vector3::splat(TROPHY_SCALE),
        );
        attach_mesh(
            &mut spin_group,
            "CrownGem",
            &mesh_cache.box_unit,
            &mats.trophy_gem,
            Vector3::new(0.0, 1.24, 0.0),
            Vector3::new(FRAC_PI_4, 0.0, FRAC_PI_4),
            Vector3::splat(0.32),
        );
        node.add_child(&spin_group);

        let mut halo = Node3D::new_alloc();
        halo.set_name("Halo");
        attach_mesh(
            &mut halo,
            "Ring",
            &mesh_cache.torus_12x6,
            &mats.trophy_halo,
            Vector3::ZERO,
            Vector3::ZERO,
            Vector3::new(2.9, 0.65, 2.9),
        );
        node.add_child(&halo);

        group.add_child(&node);
        out.push(TrophyVisual {
            root: node,
            spin_group,
            halo,
            base_pos,
            phase_rad: idx as f32 * TROPHY_PHASE_STEP_RAD,
            visible: false,
        });
    }
    out
}

fn build_stunt_ring_visuals(
    root: &mut Gd<Node3D>,
    layout: &WorldActivitiesLayout,
    mats: &ActivityMaterials,
    mesh_cache: &MeshCache,
) -> Vec<StuntRingVisual> {
    let mut group = Node3D::new_alloc();
    group.set_name("StuntRings");
    root.add_child(&group);

    let mut out = Vec::with_capacity(layout.rings.len());
    for (idx, ring) in layout.rings.iter().enumerate() {
        let base_pos = vec3_from_array(ring.pos);

        let mut node = Node3D::new_alloc();
        node.set_name(&format!("StuntRing_{idx:02}"));
        node.set_position(base_pos);
        node.set_rotation(Vector3::new(0.0, ring.yaw_rad, 0.0));
        node.set_visible(false);

        let ring_mesh = attach_mesh(
            &mut node,
            "OuterHoop",
            &mesh_cache.stunt_ring,
            &mats.stunt_ring_active,
            Vector3::new(0.0, -STUNT_RING_MESH_CENTER_Y_M * STUNT_RING_SCALE, 0.0),
            Vector3::ZERO,
            Vector3::splat(STUNT_RING_SCALE),
        );
        let inner_glow = attach_mesh(
            &mut node,
            "InnerGlow",
            &mesh_cache.torus_12x6,
            &mats.stunt_ring_inner_glow,
            Vector3::ZERO,
            Vector3::new(FRAC_PI_2, 0.0, 0.0),
            Vector3::new(6.3, 1.0, 6.3),
        );

        group.add_child(&node);
        out.push(StuntRingVisual {
            root: node,
            ring_mesh,
            inner_glow,
            base_pos,
            phase_rad: idx as f32 * STUNT_RING_PHASE_STEP_RAD,
            cleared: false,
            visible: false,
        });
    }
    out
}

fn build_challenge_visuals(
    root: &mut Gd<Node3D>,
    layout: &WorldActivitiesLayout,
    mats: &ActivityMaterials,
    mesh_cache: &MeshCache,
) -> Vec<ChallengeBeaconVisual> {
    let mut group = Node3D::new_alloc();
    group.set_name("ChallengeBeacons");
    root.add_child(&group);

    let mut out = Vec::with_capacity(layout.challenges.len());
    for (idx, ch) in layout.challenges.iter().enumerate() {
        let base_pos = vec3_from_array(ch.pos);

        let mut node = Node3D::new_alloc();
        node.set_name(&format!("ChallengeBeacon_{idx:02}"));
        node.set_position(base_pos);
        node.set_rotation(Vector3::new(0.0, ch.yaw_rad, 0.0));
        node.set_visible(false);

        attach_mesh(
            &mut node,
            "Pedestal",
            &mesh_cache.cyl_12,
            &mats.pedestal_base,
            Vector3::new(0.0, 0.14, 0.0),
            Vector3::ZERO,
            Vector3::new(3.6, 0.28, 3.6),
        );
        let ring_mesh = attach_mesh(
            &mut node,
            "GlowRing",
            &mesh_cache.torus_12x6,
            &mats.beacon_available_solid,
            Vector3::new(0.0, 0.30, 0.0),
            Vector3::ZERO,
            Vector3::new(4.8, 1.1, 4.8),
        );
        let emblem = attach_mesh(
            &mut node,
            "Emblem",
            &mesh_cache.box_unit,
            &mats.beacon_available_solid,
            Vector3::new(0.0, CHALLENGE_EMBLEM_BASE_Y_M, 0.0),
            Vector3::new(FRAC_PI_4, 0.0, FRAC_PI_4),
            Vector3::splat(0.76),
        );
        let beam = attach_mesh(
            &mut node,
            "LightBeam",
            &mesh_cache.cyl_8,
            &mats.beacon_available_beam,
            Vector3::new(0.0, CHALLENGE_BEAM_HEIGHT_M * 0.5, 0.0),
            Vector3::ZERO,
            Vector3::new(
                CHALLENGE_BEAM_DIAMETER_M,
                CHALLENGE_BEAM_HEIGHT_M,
                CHALLENGE_BEAM_DIAMETER_M,
            ),
        );

        group.add_child(&node);
        out.push(ChallengeBeaconVisual {
            root: node,
            ring_mesh,
            emblem,
            beam,
            base_pos,
            phase_rad: idx as f32 * 0.85,
            state: BeaconVisualState::Available,
            visible: false,
        });
    }
    out
}

fn build_race_start_visuals(
    root: &mut Gd<Node3D>,
    layout: &WorldActivitiesLayout,
    mats: &ActivityMaterials,
    mesh_cache: &MeshCache,
) -> Vec<RaceStartVisual> {
    let mut group = Node3D::new_alloc();
    group.set_name("RaceStarts");
    root.add_child(&group);

    let mut out = Vec::with_capacity(layout.races.len());
    for (idx, race) in layout.races.iter().enumerate() {
        let base_pos = vec3_from_array(race.start_pos);

        let mut node = Node3D::new_alloc();
        node.set_name(&format!("RaceStart_{idx:02}"));
        node.set_position(base_pos);
        node.set_rotation(Vector3::new(0.0, race.start_yaw_rad, 0.0));
        node.set_visible(false);

        attach_mesh(
            &mut node,
            "CheckeredArch",
            &mesh_cache.activity_beacon,
            &mats.race_arch_vc,
            Vector3::ZERO,
            Vector3::ZERO,
            Vector3::splat(1.15),
        );
        let ring_mesh = attach_mesh(
            &mut node,
            "StartRing",
            &mesh_cache.torus_12x6,
            &mats.race_start_available_solid,
            Vector3::new(0.0, 0.24, 0.0),
            Vector3::ZERO,
            Vector3::new(5.4, 0.9, 5.4),
        );
        let beam = attach_mesh(
            &mut node,
            "StartBeam",
            &mesh_cache.cyl_8,
            &mats.race_start_available_beam,
            Vector3::new(0.0, RACE_START_BEAM_HEIGHT_M * 0.5, 0.0),
            Vector3::ZERO,
            Vector3::new(
                RACE_START_BEAM_DIAMETER_M,
                RACE_START_BEAM_HEIGHT_M,
                RACE_START_BEAM_DIAMETER_M,
            ),
        );

        group.add_child(&node);
        out.push(RaceStartVisual {
            root: node,
            ring_mesh,
            beam,
            base_pos,
            phase_rad: idx as f32 * 1.05,
            state: BeaconVisualState::Available,
            visible: false,
        });
    }
    out
}

fn build_active_gate_visual(
    root: &mut Gd<Node3D>,
    mats: &ActivityMaterials,
    mesh_cache: &MeshCache,
) -> ActiveGateVisual {
    let mut node = Node3D::new_alloc();
    node.set_name("ActiveRaceGate");
    node.set_visible(false);

    let mut ring_group = Node3D::new_alloc();
    ring_group.set_name("RingGroup");
    ring_group.set_position(Vector3::new(
        0.0,
        RACE_GATE_GROUND_OFFSET_Y_M + STUNT_RING_MESH_CENTER_Y_M * ACTIVE_GATE_RING_SCALE,
        0.0,
    ));

    let ring_mesh = attach_mesh(
        &mut ring_group,
        "GateHoop",
        &mesh_cache.stunt_ring,
        &mats.active_gate_solid,
        Vector3::new(
            0.0,
            -STUNT_RING_MESH_CENTER_Y_M * ACTIVE_GATE_RING_SCALE,
            0.0,
        ),
        Vector3::ZERO,
        Vector3::splat(ACTIVE_GATE_RING_SCALE),
    );
    let inner_glow = attach_mesh(
        &mut ring_group,
        "GateInnerGlow",
        &mesh_cache.torus_12x6,
        &mats.active_gate_inner,
        Vector3::ZERO,
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(5.8, 1.0, 5.8),
    );
    node.add_child(&ring_group);

    let beam = attach_mesh(
        &mut node,
        "GateBeam",
        &mesh_cache.cyl_8,
        &mats.active_gate_beam,
        Vector3::new(
            0.0,
            RACE_GATE_GROUND_OFFSET_Y_M + ACTIVE_GATE_BEAM_HEIGHT_M * 0.5,
            0.0,
        ),
        Vector3::ZERO,
        Vector3::new(
            ACTIVE_GATE_BEAM_DIAMETER_M,
            ACTIVE_GATE_BEAM_HEIGHT_M,
            ACTIVE_GATE_BEAM_DIAMETER_M,
        ),
    );

    root.add_child(&node);
    ActiveGateVisual {
        root: node,
        ring_group,
        ring_mesh,
        inner_glow,
        beam,
        style: GateVisualStyle::Checkpoint,
        visible: false,
    }
}

fn build_preview_gate_visual(
    root: &mut Gd<Node3D>,
    mats: &ActivityMaterials,
    mesh_cache: &MeshCache,
) -> PreviewGateVisual {
    let mut node = Node3D::new_alloc();
    node.set_name("PreviewRaceGate");
    node.set_visible(false);

    attach_mesh(
        &mut node,
        "PreviewHoop",
        &mesh_cache.stunt_ring,
        &mats.preview_gate_hoop,
        Vector3::new(0.0, RACE_GATE_GROUND_OFFSET_Y_M, 0.0),
        Vector3::ZERO,
        Vector3::splat(PREVIEW_GATE_RING_SCALE),
    );
    let beam = attach_mesh(
        &mut node,
        "PreviewBeam",
        &mesh_cache.cyl_8,
        &mats.preview_gate_beam,
        Vector3::new(
            0.0,
            RACE_GATE_GROUND_OFFSET_Y_M + PREVIEW_GATE_BEAM_HEIGHT_M * 0.5,
            0.0,
        ),
        Vector3::ZERO,
        Vector3::new(
            PREVIEW_GATE_BEAM_DIAMETER_M,
            PREVIEW_GATE_BEAM_HEIGHT_M,
            PREVIEW_GATE_BEAM_DIAMETER_M,
        ),
    );

    root.add_child(&node);
    PreviewGateVisual {
        root: node,
        beam,
        visible: false,
    }
}

fn build_waypoint_arrow_visual(
    root: &mut Gd<Node3D>,
    mats: &ActivityMaterials,
    mesh_cache: &MeshCache,
) -> WaypointArrowVisual {
    let mut node = Node3D::new_alloc();
    node.set_name("RaceWaypointArrow");
    node.set_visible(false);

    // Arrow points along local `+Z` so `rotation.y = dx.atan2(dz)` faces the target checkpoint.
    let shaft = attach_mesh(
        &mut node,
        "ArrowShaft",
        &mesh_cache.cyl_8,
        &mats.arrow_checkpoint,
        Vector3::new(0.0, 0.0, -0.18),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.20, 0.62, 0.20),
    );
    let tip = attach_mesh(
        &mut node,
        "ArrowTip",
        &mesh_cache.cone_10,
        &mats.arrow_checkpoint,
        Vector3::new(0.0, 0.0, 0.34),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.56, 0.54, 0.56),
    );

    root.add_child(&node);
    WaypointArrowVisual {
        root: node,
        shaft,
        tip,
        style: GateVisualStyle::Checkpoint,
        visible: false,
    }
}

// ---- Material & visibility helpers ----

fn make_unshaded_solid(r: f32, g: f32, b: f32) -> Gd<Material> {
    let mut mat = StandardMaterial3D::new_gd();
    mat.set_albedo(Color::from_rgb(r, g, b));
    mat.set_shading_mode(ShadingMode::UNSHADED);
    mat.upcast()
}

fn make_unshaded_alpha(r: f32, g: f32, b: f32, a: f32, double_sided: bool) -> Gd<Material> {
    let mut mat = StandardMaterial3D::new_gd();
    mat.set_albedo(Color::from_rgba(r, g, b, a));
    mat.set_transparency(Transparency::ALPHA);
    mat.set_shading_mode(ShadingMode::UNSHADED);
    if double_sided {
        mat.set_cull_mode(CullMode::DISABLED);
    }
    mat.upcast()
}

fn attach_mesh(
    parent: &mut Gd<Node3D>,
    name: &str,
    mesh: &Gd<ArrayMesh>,
    mat: &Gd<Material>,
    pos: Vector3,
    rot: Vector3,
    scale: Vector3,
) -> Gd<MeshInstance3D> {
    let mut mi = MeshInstance3D::new_alloc();
    mi.set_name(name);
    let mesh_res: Gd<Mesh> = mesh.clone().upcast();
    mi.set_mesh(&mesh_res);
    mi.set_material_override(mat);
    mi.set_position(pos);
    mi.set_rotation(rot);
    mi.set_scale(scale);
    mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    parent.add_child(&mi);
    mi
}

fn apply_challenge_materials(
    beacon: &mut ChallengeBeaconVisual,
    state: BeaconVisualState,
    mats: &ActivityMaterials,
) {
    let (solid, beam) = match state {
        BeaconVisualState::Available => (&mats.beacon_available_solid, &mats.beacon_available_beam),
        BeaconVisualState::Active => (&mats.beacon_active_solid, &mats.beacon_active_beam),
        BeaconVisualState::Completed => (&mats.beacon_completed_solid, &mats.beacon_completed_beam),
    };
    if beacon.ring_mesh.is_instance_valid() {
        beacon.ring_mesh.set_material_override(solid);
    }
    if beacon.emblem.is_instance_valid() {
        beacon.emblem.set_material_override(solid);
    }
    if beacon.beam.is_instance_valid() {
        beacon.beam.set_material_override(beam);
    }
}

fn apply_race_start_materials(
    start: &mut RaceStartVisual,
    state: BeaconVisualState,
    mats: &ActivityMaterials,
) {
    let (solid, beam) = match state {
        BeaconVisualState::Available => (
            &mats.race_start_available_solid,
            &mats.race_start_available_beam,
        ),
        BeaconVisualState::Active => (&mats.race_start_active_solid, &mats.race_start_active_beam),
        BeaconVisualState::Completed => (
            &mats.race_start_completed_solid,
            &mats.race_start_completed_beam,
        ),
    };
    if start.ring_mesh.is_instance_valid() {
        start.ring_mesh.set_material_override(solid);
    }
    if start.beam.is_instance_valid() {
        start.beam.set_material_override(beam);
    }
}

fn apply_active_gate_materials(
    gate: &mut ActiveGateVisual,
    style: GateVisualStyle,
    mats: &ActivityMaterials,
) {
    let (solid, inner, beam) = match style {
        GateVisualStyle::Checkpoint => (
            &mats.active_gate_solid,
            &mats.active_gate_inner,
            &mats.active_gate_beam,
        ),
        GateVisualStyle::Finish => (
            &mats.finish_gate_solid,
            &mats.finish_gate_inner,
            &mats.finish_gate_beam,
        ),
    };
    if gate.ring_mesh.is_instance_valid() {
        gate.ring_mesh.set_material_override(solid);
    }
    if gate.inner_glow.is_instance_valid() {
        gate.inner_glow.set_material_override(inner);
    }
    if gate.beam.is_instance_valid() {
        gate.beam.set_material_override(beam);
    }
}

fn apply_arrow_materials(
    arrow: &mut WaypointArrowVisual,
    style: GateVisualStyle,
    mats: &ActivityMaterials,
) {
    let mat = match style {
        GateVisualStyle::Checkpoint => &mats.arrow_checkpoint,
        GateVisualStyle::Finish => &mats.arrow_finish,
    };
    if arrow.shaft.is_instance_valid() {
        arrow.shaft.set_material_override(mat);
    }
    if arrow.tip.is_instance_valid() {
        arrow.tip.set_material_override(mat);
    }
}

fn set_active_gate_visible(gate: &mut ActiveGateVisual, visible: bool) {
    if gate.visible != visible && gate.root.is_instance_valid() {
        gate.visible = visible;
        gate.root.set_visible(visible);
    }
}

fn set_preview_gate_visible(gate: &mut PreviewGateVisual, visible: bool) {
    if gate.visible != visible && gate.root.is_instance_valid() {
        gate.visible = visible;
        gate.root.set_visible(visible);
    }
}

fn set_waypoint_arrow_visible(arrow: &mut WaypointArrowVisual, visible: bool) {
    if arrow.visible != visible && arrow.root.is_instance_valid() {
        arrow.visible = visible;
        arrow.root.set_visible(visible);
    }
}

// ---- Pure math helpers (tested directly under `cargo test`) ----

#[inline]
fn vec3_from_array(p: [f32; 3]) -> Vector3 {
    Vector3::new(p[0], p[1], p[2])
}

#[inline]
fn is_within_distance(a: Vector3, b: Vector3, max_dist_m: f32) -> bool {
    let dx = a.x - b.x;
    let dy = a.y - b.y;
    let dz = a.z - b.z;
    dx * dx + dy * dy + dz * dz <= max_dist_m * max_dist_m
}

#[inline]
fn resolve_beacon_state(active: bool, completed: bool) -> BeaconVisualState {
    if active {
        BeaconVisualState::Active
    } else if completed {
        BeaconVisualState::Completed
    } else {
        BeaconVisualState::Available
    }
}

#[inline]
fn pulse_scale(world_secs: f32, speed_rad_s: f32, phase_rad: f32, amplitude: f32) -> f32 {
    1.0 + (world_secs * speed_rad_s + phase_rad).sin() * amplitude
}

#[inline]
fn horizontal_yaw_to_target(from_xz: [f32; 2], to_xz: [f32; 2]) -> Option<f32> {
    let dx = to_xz[0] - from_xz[0];
    let dz = to_xz[1] - from_xz[1];
    if dx * dx + dz * dz < ARROW_MIN_HORIZ_DIST_SQ_M2 {
        return None;
    }
    Some(dx.atan2(dz))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    #[test]
    fn beacon_state_prioritizes_active_over_completed() {
        assert_eq!(resolve_beacon_state(false, false), BeaconVisualState::Available);
        assert_eq!(resolve_beacon_state(false, true), BeaconVisualState::Completed);
        assert_eq!(resolve_beacon_state(true, false), BeaconVisualState::Active);
        assert_eq!(resolve_beacon_state(true, true), BeaconVisualState::Active);
    }

    #[test]
    fn horizontal_yaw_matches_local_plus_z_convention() {
        // Target straight along +Z => yaw == 0.
        let yaw_pos_z = horizontal_yaw_to_target([0.0, 0.0], [0.0, 20.0]).expect("valid yaw");
        assert!(yaw_pos_z.abs() < 1e-5);

        // Target straight along +X => yaw == +PI/2 (sin(PI/2)=1, cos(PI/2)=0).
        let yaw_pos_x = horizontal_yaw_to_target([0.0, 0.0], [20.0, 0.0]).expect("valid yaw");
        assert!((yaw_pos_x - FRAC_PI_2).abs() < 1e-5);

        // Target straight along -Z => |yaw| == PI.
        let yaw_neg_z = horizontal_yaw_to_target([0.0, 0.0], [0.0, -20.0]).expect("valid yaw");
        assert!((yaw_neg_z.abs() - PI).abs() < 1e-5);

        // Coincident target returns None to avoid NaN/jitter.
        assert_eq!(horizontal_yaw_to_target([10.0, -4.0], [10.1, -4.1]), None);
    }

    #[test]
    fn distance_culling_and_pulse_stay_within_bounds() {
        let origin = Vector3::ZERO;
        assert!(is_within_distance(origin, Vector3::new(TROPHY_CULL_DIST_M, 0.0, 0.0), TROPHY_CULL_DIST_M));
        assert!(!is_within_distance(origin, Vector3::new(TROPHY_CULL_DIST_M + 0.5, 0.0, 0.0), TROPHY_CULL_DIST_M));

        for step in 0..32 {
            let t = step as f32 * 0.25;
            let s = pulse_scale(t, STUNT_RING_PULSE_SPEED_RAD_S, 0.5, STUNT_RING_PULSE_AMPLITUDE);
            assert!(
                (1.0 - STUNT_RING_PULSE_AMPLITUDE - 1e-5..=1.0 + STUNT_RING_PULSE_AMPLITUDE + 1e-5)
                    .contains(&s)
            );
        }
    }
}
