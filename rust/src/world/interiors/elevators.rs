//! Thin GDExtension bridge managing lazy runtime elevator cabs, sliding cab/hoistway doors,
//! floor marquees, call dots, rider carrying, and streaming priority pins across all registered
//! multi-floor business buildings.
//!
//! Invariants:
//! - `"ElevatorRuntime"` is spawned lazily as a **sibling** of `"InteriorMount"` directly on the
//!   building root node (never inside `"InteriorMount"`), and fully `queue_free()`d whenever a
//!   building has zero mounted floors.
//! - Zero `OmniLight3D` nodes are created inside cabs or hoistways so `MAX_ACTIVE_INTERIOR_LIGHTS`
//!   is never exceeded; cabs are lit solely by emissive `WarmLampGlow` ceiling panels.
//! - Shared `ArrayMesh` and `BoxShape3D` resources are built once at initialization and reused
//!   across every active elevator.
//! - Zero panics across FFI boundaries and zero unnecessary per-frame heap allocations on hot paths.

use crate::physics::props::PropWorld;
use crate::physics::tuning::COLLISION_LAYER_WORLD;
use crate::world::buildings::BusinessBuildingStyle;
use crate::world::buildings::elevator::{
    ELEVATOR_CALL_PANEL_HEIGHT_M, ELEVATOR_CALL_PANEL_OFFSET_X_M, floor_display_label,
};
pub use crate::world::buildings::elevator_sim::ElevatorSyncSample;
use crate::world::buildings::elevator_sim::{
    ELEVATOR_CAB_CLEAR_H_M, ELEVATOR_CAB_FLOOR_OFFSET_M, ELEVATOR_CAB_INNER_HALF_D_M,
    ELEVATOR_CAB_INNER_HALF_W_M, ELEVATOR_DOOR_HEIGHT_M, ElevatorPhase, ElevatorShaftSim,
};
use crate::world::buildings::streaming_policy::{FloorKey, UNLOAD_RADIUS_M};
use crate::world::catalog::{CatalogMeshBatch, batch_to_array_mesh};
use crate::world::interiors::streamer::BuildingInteriorStreamer;
use crate::world::materials::{MaterialKey, MaterialPalette};
use godot::builtin::Transform3D;
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::label_3d::DrawFlags;
use godot::classes::{
    AnimatableBody3D, ArrayMesh, BoxShape3D, CollisionShape3D, Label3D, MeshInstance3D, Node3D,
};
use godot::global::{HorizontalAlignment, VerticalAlignment};
use godot::prelude::*;
use std::collections::HashMap;
use std::fmt::Write as _;

const RUNTIME_NODE_NAME: &str = "ElevatorRuntime";
const UNLOADING_RUNTIME_NAME: &str = "_Unloading_ElevatorRuntime";
const CAB_NODE_NAME: &str = "ElevatorCab";
const CAB_DOOR_LEFT_NAME: &str = "CabDoorL";
const CAB_DOOR_RIGHT_NAME: &str = "CabDoorR";
const HOIST_DOOR_LEFT_NAME: &str = "HoistDoorL";
const HOIST_DOOR_RIGHT_NAME: &str = "HoistDoorR";

const CAB_DECK_SPAN_M: f32 = 1.64;
const CAB_DECK_THICK_M: f32 = 0.12;
const CAB_CEIL_BOTTOM_M: f32 = 2.42;
const CAB_WALL_THICK_M: f32 = 0.08;
const CAB_WALL_HEIGHT_M: f32 = CAB_CEIL_BOTTOM_M - ELEVATOR_CAB_FLOOR_OFFSET_M;
const CAB_WALL_CENTER_OFFSET_M: f32 = CAB_DECK_SPAN_M * 0.5 - CAB_WALL_THICK_M * 0.5;
const CAB_DOOR_Z_LOCAL_M: f32 = 0.830;
const HOIST_DOOR_Z_FROM_MAX_M: f32 = -0.05;
const DOOR_PANEL_COUNT: usize = 3;
const DOOR_PANEL_WIDTH_M: f32 = 0.23;
const DOOR_PANEL_HEIGHT_M: f32 = ELEVATOR_DOOR_HEIGHT_M;
const DOOR_PANEL_THICK_M: f32 = 0.016;
const DOOR_PANEL_Z_STEP_M: f32 = 0.021;
/// Closed centers (from shaft X=0) span `[0.00..0.68]` seamlessly with `5 mm` overlaps.
const DOOR_PANEL_CLOSED_X_M: [f32; DOOR_PANEL_COUNT] = [0.115, 0.340, 0.565];
/// Open centers stack strictly inside the `[0.690..0.920]` jamb pocket (`0.08 m` inside `±1.00 m`).
const DOOR_PANEL_OPEN_X_M: f32 = 0.805;
const MARQUEE_Y_LOCAL_M: f32 = 2.63;
const MARQUEE_Z_PAD_M: f32 = 0.028;
const CALL_DOT_Z_PAD_M: f32 = 0.062;
const CALL_DOT_SIZE_M: [f32; 3] = [0.055, 0.055, 0.016];
const PRIORITY_RELEASE_MARGIN_M: f32 = 12.0;
const PROP_CAB_FLOOR_CLEARANCE_M: f32 = 0.08;
const CAB_VIS_RANGE_END_M: f32 = 58.0;
const SYNC_LOAD_MAX_RETRIES: u8 = 3;
const SYNC_LOAD_RETRY_BACKOFF_SECS: f32 = 0.5;
const REMOTE_INTERP_RATE_PER_S: f32 = 12.0;

/// Shared `ArrayMesh` and `BoxShape3D` assets reused by every live elevator instance.
struct SharedElevatorAssets {
    cab_mesh: Gd<ArrayMesh>,
    door_panel_mesh: Gd<ArrayMesh>,
    call_dot_mesh: Gd<ArrayMesh>,
    deck_shape: Gd<BoxShape3D>,
    side_wall_shape: Gd<BoxShape3D>,
    back_wall_shape: Gd<BoxShape3D>,
    door_panel_shape: Gd<BoxShape3D>,
}

impl SharedElevatorAssets {
    fn build(mats: &MaterialPalette) -> Result<Self, String> {
        let cab_mesh = build_cab_mesh(mats)?;
        let door_panel_mesh = build_door_panel_mesh(mats)?;
        let call_dot_mesh = build_call_dot_mesh(mats)?;

        let deck_shape = make_box_shape(CAB_DECK_SPAN_M, CAB_DECK_THICK_M, CAB_DECK_SPAN_M);
        let side_wall_shape = make_box_shape(CAB_WALL_THICK_M, CAB_WALL_HEIGHT_M, CAB_DECK_SPAN_M);
        let back_wall_shape = make_box_shape(
            CAB_DECK_SPAN_M - CAB_WALL_THICK_M * 2.0,
            CAB_WALL_HEIGHT_M,
            CAB_WALL_THICK_M,
        );
        let door_panel_shape =
            make_box_shape(DOOR_PANEL_WIDTH_M, DOOR_PANEL_HEIGHT_M, DOOR_PANEL_THICK_M);

        Ok(Self {
            cab_mesh,
            door_panel_mesh,
            call_dot_mesh,
            deck_shape,
            side_wall_shape,
            back_wall_shape,
            door_panel_shape,
        })
    }
}

struct HoistwayFloorNode {
    root: Gd<Node3D>,
    door_left: [Gd<AnimatableBody3D>; DOOR_PANEL_COUNT],
    door_right: [Gd<AnimatableBody3D>; DOOR_PANEL_COUNT],
    marquee: Gd<Label3D>,
    call_dot: Gd<MeshInstance3D>,
    last_open_frac: f32,
    last_marquee_key: (usize, i8),
    last_call_lit: bool,
}

struct ElevatorRuntimeNodes {
    root: Gd<Node3D>,
    cab_body: Gd<AnimatableBody3D>,
    cab_door_left: [Gd<AnimatableBody3D>; DOOR_PANEL_COUNT],
    cab_door_right: [Gd<AnimatableBody3D>; DOOR_PANEL_COUNT],
    cab_marquee: Gd<Label3D>,
    hoistways: HashMap<usize, HoistwayFloorNode>,
    building_xform: Transform3D,
    building_inv_xform: Transform3D,
    last_cab_y_m: f32,
    last_vel_y_mps: f32,
    last_door_frac: f32,
    last_marquee_key: (usize, i8),
}

struct ManagedElevator {
    building_idx: usize,
    slug: String,
    title: String,
    floor_labels: Vec<&'static str>,
    sim: ElevatorShaftSim,
    runtime: Option<ElevatorRuntimeNodes>,
    footprint_radius_m: f32,
    remote_target: Option<ElevatorSyncSample>,
    sync_load_failed_floor: Option<usize>,
    sync_load_retries: u8,
    sync_load_backoff_secs: f32,
}

/// Vertical displacement info for a moving cab so `app.rs` can carry standing/ragdolled ferrets.
#[derive(Debug, Clone, Copy)]
pub struct ElevatorCabRideDelta {
    pub building_idx: usize,
    pub building_xform: Transform3D,
    pub building_inv_xform: Transform3D,
    pub shaft_center_xz: [f32; 2],
    pub old_cab_floor_top_y_m: f32,
    pub new_cab_floor_top_y_m: f32,
    pub dy_m: f32,
    pub vel_y_mps: f32,
}

/// Summary of events and moving cabs produced by one `60 Hz` [`ElevatorRuntimeController::step`].
#[derive(Debug, Clone, Copy, Default)]
pub struct ElevatorStepSummary {
    pub ding: bool,
    pub door_sfx: bool,
    pub active_ride: Option<ElevatorCabRideDelta>,
}

/// Contextual player interaction state around the nearest elevator.
#[derive(Debug, Clone, Copy)]
pub enum ElevatorInteractTarget {
    OutsideCall {
        elev_idx: usize,
        floor_idx: usize,
        cab_floor_idx: usize,
        phase: ElevatorPhase,
    },
    InsideCab {
        elev_idx: usize,
        cab_floor_idx: usize,
        target_floor_idx: usize,
        floor_count: usize,
        is_moving: bool,
    },
}

/// Outcome of pressing `[E]` on an elevator call panel or inside a cab.
#[derive(Debug, Clone, Copy)]
pub enum ElevatorInteractOutcome {
    None,
    Called,
    OpenedPicker { elev_idx: usize },
}

/// Debug snapshot matching `FrizzyFoeGame::debug_get_elevator_state()`.
#[derive(Debug, Clone)]
pub struct ElevatorDebugSnapshot {
    pub registered_count: i32,
    pub active_count: i32,
    pub nearest_slug: String,
    pub cab_floor: i32,
    pub target_floor: i32,
    pub floor_count: i32,
    pub phase: &'static str,
    pub door_open_frac: f32,
    pub cab_world_pos: Vector3,
    pub call_world_pos: Vector3,
    pub ferret_inside: bool,
    pub hoistway_door_open_at_ferret_floor: f32,
}

/// Canonical runtime controller for all business-building elevators on the island.
pub struct ElevatorRuntimeController {
    assets: SharedElevatorAssets,
    elevators: Vec<ManagedElevator>,
    building_to_elev: Vec<Option<usize>>,
    active_indices: Vec<usize>,
    moving_deltas_scratch: Vec<ElevatorCabRideDelta>,
    hoist_keys_scratch: Vec<usize>,
    marquee_buf: String,
    last_priority_key: Option<FloorKey>,
    remote_controlled: bool,
}

impl ElevatorRuntimeController {
    /// Builds shared cab/door assets once and registers every streamable building with elevator metadata.
    pub fn attach(
        streamer: &BuildingInteriorStreamer,
        mats: &MaterialPalette,
    ) -> Result<Self, String> {
        let assets = SharedElevatorAssets::build(mats)?;
        let count = streamer.registered_building_count();
        let mut building_to_elev = vec![None; count];
        let mut elevators = Vec::new();

        for bidx in 0..count {
            let Some((center_xz, size_xz, _door_yaw)) = streamer.building_elevator_meta(bidx)
            else {
                continue;
            };
            let Some(heights) = streamer.building_floor_heights_m(bidx) else {
                continue;
            };
            let Some(slug) = streamer.building_slug(bidx) else {
                continue;
            };
            let Some(sim) = ElevatorShaftSim::new(center_xz, size_xz, heights.to_vec()) else {
                godot_error!(
                    "ElevatorRuntimeController: invalid shaft spec on building '{slug}' (bidx={bidx})"
                );
                continue;
            };
            let (style, title) = style_and_title_for_slug(slug);
            let total = sim.floor_count();
            let floor_labels: Vec<&'static str> = (0..total)
                .map(|fi| floor_display_label(style, fi, total))
                .collect();
            let footprint_radius_m = 0.5 * size_xz[0].hypot(size_xz[1]) + 16.0;
            let eidx = elevators.len();
            building_to_elev[bidx] = Some(eidx);
            elevators.push(ManagedElevator {
                building_idx: bidx,
                slug: slug.to_owned(),
                title,
                floor_labels,
                sim,
                runtime: None,
                footprint_radius_m,
                remote_target: None,
                sync_load_failed_floor: None,
                sync_load_retries: 0,
                sync_load_backoff_secs: 0.0,
            });
        }

        Ok(Self {
            assets,
            elevators,
            building_to_elev,
            active_indices: Vec::with_capacity(8),
            moving_deltas_scratch: Vec::with_capacity(4),
            hoist_keys_scratch: Vec::with_capacity(16),
            marquee_buf: String::with_capacity(16),
            last_priority_key: None,
            remote_controlled: false,
        })
    }

    /// Number of buildings registered with functional elevator shafts.
    #[inline]
    pub fn registered_count(&self) -> usize {
        self.elevators.len()
    }

    /// Number of buildings with a live spawned `"ElevatorRuntime"` node right now.
    #[inline]
    pub fn active_count(&self) -> usize {
        self.active_indices.len()
    }

    /// Returns metadata for opening [`crate::game::ElevatorFloorPicker`] on `elev_idx`.
    pub fn picker_payload(&self, elev_idx: usize) -> Option<(&str, &[&'static str], usize, Option<usize>)> {
        let elev = self.elevators.get(elev_idx)?;
        let target = if elev.sim.target_floor_idx != elev.sim.cab_floor_idx
            || matches!(
                elev.sim.phase,
                ElevatorPhase::Moving
                    | ElevatorPhase::DoorsClosing
                    | ElevatorPhase::WaitingForFloorLoad
            )
        {
            Some(elev.sim.target_floor_idx)
        } else {
            None
        };
        Some((
            elev.title.as_str(),
            elev.floor_labels.as_slice(),
            elev.sim.cab_floor_idx,
            target,
        ))
    }

    /// Live floor readout for dirty-checking an already open floor picker.
    pub fn live_floor_state(&self, elev_idx: usize) -> Option<(usize, Option<usize>, i8)> {
        let elev = self.elevators.get(elev_idx)?;
        let target = if elev.sim.phase == ElevatorPhase::Moving
            || elev.sim.phase == ElevatorPhase::WaitingForFloorLoad
            || elev.sim.target_floor_idx != elev.sim.cab_floor_idx
        {
            Some(elev.sim.target_floor_idx)
        } else {
            None
        };
        let move_dir = if elev.sim.phase == ElevatorPhase::Moving {
            elev.sim.last_move_dir
        } else {
            0
        };
        Some((elev.sim.cab_floor_idx, target, move_dir))
    }

    /// Returns the elevator index containing `ferret_world_pos`, if the ferret is inside any active cab.
    pub fn ferret_cab_index(
        &self,
        ferret_world_pos: Vector3,
        streamer: &BuildingInteriorStreamer,
    ) -> Option<usize> {
        for &eidx in &self.active_indices {
            let elev = &self.elevators[eidx];
            let Some(local) = world_to_building_local(streamer, elev.building_idx, ferret_world_pos)
            else {
                continue;
            };
            if elev.sim.is_point_inside_cab_local([local.x, local.y, local.z]) {
                return Some(eidx);
            }
        }
        None
    }

    /// Finds the contextual interact target (inside-cab picker or outside call panel) at `ferret_world_pos`.
    pub fn find_interact_target(
        &self,
        ferret_world_pos: Vector3,
        streamer: &BuildingInteriorStreamer,
    ) -> Option<ElevatorInteractTarget> {
        let mut best_outside: Option<(f32, ElevatorInteractTarget)> = None;
        for &eidx in &self.active_indices {
            let elev = &self.elevators[eidx];
            let Some(local) = world_to_building_local(streamer, elev.building_idx, ferret_world_pos)
            else {
                continue;
            };
            let lp = [local.x, local.y, local.z];
            if elev.sim.is_point_inside_cab_local(lp) {
                return Some(ElevatorInteractTarget::InsideCab {
                    elev_idx: eidx,
                    cab_floor_idx: elev.sim.cab_floor_idx,
                    target_floor_idx: elev.sim.target_floor_idx,
                    floor_count: elev.sim.floor_count(),
                    is_moving: elev.sim.phase == ElevatorPhase::Moving,
                });
            }
            if let Some(floor_idx) = elev.sim.is_point_near_call_panel_local(lp) {
                let Some(panel_pos) = elev.sim.call_panel_local_pos(floor_idx) else {
                    continue;
                };
                let dx = lp[0] - panel_pos[0];
                let dy = lp[1] - panel_pos[1];
                let dz = lp[2] - panel_pos[2];
                let d_sq = dx * dx + dy * dy + dz * dz;
                if best_outside.is_none_or(|(best_d, _)| d_sq < best_d) {
                    best_outside = Some((
                        d_sq,
                        ElevatorInteractTarget::OutsideCall {
                            elev_idx: eidx,
                            floor_idx,
                            cab_floor_idx: elev.sim.cab_floor_idx,
                            phase: elev.sim.phase,
                        },
                    ));
                }
            }
        }
        best_outside.map(|(_, t)| t)
    }

    /// Executes the canonical `[E]` interaction for `target`.
    pub fn interact(&mut self, target: ElevatorInteractTarget) -> ElevatorInteractOutcome {
        match target {
            ElevatorInteractTarget::InsideCab { elev_idx, .. } => {
                ElevatorInteractOutcome::OpenedPicker { elev_idx }
            }
            ElevatorInteractTarget::OutsideCall {
                elev_idx,
                floor_idx,
                ..
            } => {
                if let Some(elev) = self.elevators.get_mut(elev_idx)
                    && elev.sim.call_to_floor(floor_idx)
                {
                    return ElevatorInteractOutcome::Called;
                }
                ElevatorInteractOutcome::None
            }
        }
    }

    /// Switch between local/Host simulation (`false`) and Client mirror mode (`true`).
    /// Leaving remote mode clears cached targets so SP/Host resumes cleanly.
    pub fn set_remote_controlled(&mut self, remote: bool) {
        self.remote_controlled = remote;
        if !remote {
            for elev in &mut self.elevators {
                elev.remote_target = None;
            }
        }
    }

    /// Returns the canonical `building_idx` owning elevator `elev_idx`, if valid.
    pub fn building_idx(&self, elev_idx: usize) -> Option<u16> {
        self.elevators
            .get(elev_idx)
            .and_then(|elev| u16::try_from(elev.building_idx).ok())
    }

    /// Export Host-authoritative sync samples for all currently active elevator shafts.
    pub fn export_net_states(&self, out: &mut Vec<ElevatorSyncSample>) {
        out.clear();
        for &eidx in &self.active_indices {
            let elev = &self.elevators[eidx];
            out.push(elev.sim.export_sync_sample(elev.building_idx));
        }
    }

    /// Buffer incoming Host elevator sync samples for smooth `60 Hz` interpolation on Clients.
    pub fn apply_net_states(&mut self, states: &[ElevatorSyncSample]) {
        for &sample in states {
            let Some(Some(eidx)) = self
                .building_to_elev
                .get(usize::from(sample.building_idx))
                .copied()
            else {
                continue;
            };
            self.elevators[eidx].remote_target = Some(sample);
        }
    }

    /// Execute a remote Client floor call (`is_select == false`) or cab selection (`is_select == true`)
    /// on the Host using canonical shaft simulation rules.
    pub fn apply_remote_call(&mut self, building_idx: u16, floor_idx: u8, is_select: bool) -> bool {
        let Some(Some(eidx)) = self
            .building_to_elev
            .get(usize::from(building_idx))
            .copied()
        else {
            return false;
        };
        let elev = &mut self.elevators[eidx];
        let floor = usize::from(floor_idx);
        let ok = if is_select {
            elev.sim.select_floor(floor)
        } else {
            elev.sim.call_to_floor(floor)
        };
        if ok {
            elev.sync_load_failed_floor = None;
            elev.sync_load_retries = 0;
            elev.sync_load_backoff_secs = 0.0;
        }
        ok
    }

    /// Commands elevator `elev_idx` to travel to `floor_idx` (canonical floor selection).
    pub fn select_floor(&mut self, elev_idx: usize, floor_idx: usize) -> bool {
        let Some(elev) = self.elevators.get_mut(elev_idx) else {
            return false;
        };
        let ok = elev.sim.select_floor(floor_idx);
        if ok {
            elev.sync_load_failed_floor = None;
            elev.sync_load_retries = 0;
            elev.sync_load_backoff_secs = 0.0;
        }
        ok
    }

    /// Canonical call helper for headless verification: calls the nearest active elevator to the
    /// ferret's current floor (even if slightly outside the call panel radius on that floor).
    pub fn debug_call_at_ferret(
        &mut self,
        ferret_world_pos: Vector3,
        streamer: &BuildingInteriorStreamer,
    ) -> bool {
        let Some((eidx, local)) = self.nearest_active_elevator_local(ferret_world_pos, streamer)
        else {
            return false;
        };
        let elev = &mut self.elevators[eidx];
        let floor_idx = elev
            .sim
            .is_point_near_call_panel_local([local.x, local.y, local.z])
            .unwrap_or_else(|| nearest_floor_index(&elev.sim.floor_heights_m, local.y));
        elev.sim.call_to_floor(floor_idx)
    }

    /// Canonical floor selection helper for headless verification.
    pub fn debug_select_floor_at_ferret(
        &mut self,
        floor_idx: usize,
        ferret_world_pos: Vector3,
        streamer: &BuildingInteriorStreamer,
    ) -> bool {
        let Some(eidx) = self.ferret_cab_index(ferret_world_pos, streamer) else {
            return false;
        };
        self.select_floor(eidx, floor_idx)
    }

    /// Synchronizes lazy runtime spawning/despawning immediately (e.g. after teleporting away).
    pub fn sync_runtime_lifecycle(&mut self, streamer: &mut BuildingInteriorStreamer) {
        self.despawn_inactive_runtimes(streamer);
        self.spawn_newly_active_runtimes(streamer);
        self.sync_all_hoistways(streamer);
    }

    /// Fixed `60 Hz` tick: updates lazy spawns, steps every active `ElevatorShaftSim`, syncs
    /// priority floor pins & synchronous arrival mounts, updates `AnimatableBody3D` transforms,
    /// and collects moving cab deltas for rider/prop carrying.
    pub fn step(
        &mut self,
        dt_secs: f32,
        ferret_world_pos: Vector3,
        streamer: &mut BuildingInteriorStreamer,
    ) -> ElevatorStepSummary {
        self.despawn_inactive_runtimes(streamer);
        self.spawn_newly_active_runtimes(streamer);
        self.sync_all_hoistways(streamer);

        self.moving_deltas_scratch.clear();
        let mut summary = ElevatorStepSummary::default();
        let mut chosen_priority: Option<FloorKey> = None;
        let mut chosen_priority_dist_sq = f32::INFINITY;

        for idx_pos in 0..self.active_indices.len() {
            let eidx = self.active_indices[idx_pos];
            let (bidx, b_xform, b_inv_xform, local_ferret, dist_sq_xz) = {
                let elev = &self.elevators[eidx];
                let bidx = elev.building_idx;
                let Some(rt) = elev.runtime.as_ref() else {
                    continue;
                };
                let xform = rt.building_xform;
                let inv = rt.building_inv_xform;
                let lf = inv * ferret_world_pos;
                let origin = xform.origin;
                let dx = ferret_world_pos.x - origin.x;
                let dz = ferret_world_pos.z - origin.z;
                (bidx, xform, inv, lf, dx * dx + dz * dz)
            };

            let (target_floor_idx, ferret_in_doorway, ferret_in_cab) = {
                let elev = &self.elevators[eidx];
                let lp = [local_ferret.x, local_ferret.y, local_ferret.z];
                (
                    elev.sim.target_floor_idx,
                    elev.sim.is_point_in_doorway_local(lp),
                    elev.sim.is_point_inside_cab_local(lp),
                )
            };

            if self.remote_controlled {
                let Some(sample) = self.elevators[eidx].remote_target else {
                    self.apply_runtime_visuals_and_physics(eidx, 0.0);
                    continue;
                };
                let old_cab_y_m = self.elevators[eidx].sim.cab_y_m;
                let alpha = if dt_secs.is_finite() && dt_secs > 0.0 {
                    1.0 - (-REMOTE_INTERP_RATE_PER_S * dt_secs.min(0.5)).exp()
                } else {
                    1.0
                };
                let dy_m = self.elevators[eidx].sim.apply_sync_sample(sample, alpha);
                let vel_y_mps = if dt_secs.is_finite() && dt_secs > 1.0e-5 {
                    dy_m / dt_secs
                } else {
                    0.0
                };
                if dy_m.abs() > 1.0e-6 {
                    let shaft_center_xz = self.elevators[eidx].sim.shaft_center_xz;
                    let new_cab_y_m = self.elevators[eidx].sim.cab_y_m;
                    let delta = ElevatorCabRideDelta {
                        building_idx: bidx,
                        building_xform: b_xform,
                        building_inv_xform: b_inv_xform,
                        shaft_center_xz,
                        old_cab_floor_top_y_m: old_cab_y_m + ELEVATOR_CAB_FLOOR_OFFSET_M,
                        new_cab_floor_top_y_m: new_cab_y_m + ELEVATOR_CAB_FLOOR_OFFSET_M,
                        dy_m,
                        vel_y_mps,
                    };
                    if ferret_in_cab {
                        summary.active_ride = Some(delta);
                    }
                    self.moving_deltas_scratch.push(delta);
                }
                if let Some(pfloor) = self.elevators[eidx].sim.priority_floor() {
                    let release_r = UNLOAD_RADIUS_M
                        + self.elevators[eidx].footprint_radius_m
                        + PRIORITY_RELEASE_MARGIN_M;
                    if (ferret_in_cab || dist_sq_xz <= release_r * release_r)
                        && dist_sq_xz < chosen_priority_dist_sq
                    {
                        chosen_priority_dist_sq = dist_sq_xz;
                        chosen_priority = Some(FloorKey {
                            building_idx: bidx,
                            floor_idx: pfloor,
                        });
                    }
                }
                self.apply_runtime_visuals_and_physics(eidx, vel_y_mps);
                continue;
            }

            let target_mounted = streamer.is_floor_mounted(bidx, target_floor_idx);
            let res = self.elevators[eidx]
                .sim
                .step(dt_secs, target_mounted, ferret_in_doorway);

            if res.ding {
                summary.ding = true;
            }
            if res.door_sfx {
                summary.door_sfx = true;
            }

            if let Some(need_floor) = res.need_sync_load_floor {
                let elev = &mut self.elevators[eidx];
                if elev.sync_load_failed_floor != Some(need_floor) {
                    elev.sync_load_failed_floor = Some(need_floor);
                    elev.sync_load_retries = 0;
                    elev.sync_load_backoff_secs = 0.0;
                }
                if elev.sync_load_backoff_secs > 0.0 {
                    elev.sync_load_backoff_secs =
                        (elev.sync_load_backoff_secs - dt_secs.max(0.0)).max(0.0);
                } else {
                    let pkey = FloorKey {
                        building_idx: bidx,
                        floor_idx: need_floor,
                    };
                    streamer.set_elevator_priority_floor(Some(pkey));
                    self.last_priority_key = Some(pkey);
                    if streamer.ensure_floor_mounted_sync(bidx, need_floor) {
                        elev.sync_load_failed_floor = None;
                        elev.sync_load_retries = 0;
                        elev.sync_load_backoff_secs = 0.0;
                        self.sync_hoistway_nodes_for_elevator(eidx, streamer);
                    } else {
                        elev.sync_load_retries = elev.sync_load_retries.saturating_add(1);
                        elev.sync_load_backoff_secs = SYNC_LOAD_RETRY_BACKOFF_SECS;
                        if elev.sync_load_retries >= SYNC_LOAD_MAX_RETRIES {
                            let fallback = nearest_mounted_floor(
                                streamer.mounted_floors_for_building(bidx),
                                elev.sim.cab_floor_idx,
                            );
                            godot_error!(
                                "Elevator '{}': failed to sync-load floor {} after {} retries; aborting wait (fallback={:?})",
                                elev.slug,
                                need_floor,
                                elev.sync_load_retries,
                                fallback
                            );
                            elev.sync_load_failed_floor = None;
                            elev.sync_load_retries = 0;
                            elev.sync_load_backoff_secs = 0.0;
                            elev.sim.abort_waiting_for_floor_load(fallback);
                        }
                    }
                }
            } else if self.elevators[eidx].sync_load_failed_floor.is_some() {
                let elev = &mut self.elevators[eidx];
                elev.sync_load_failed_floor = None;
                elev.sync_load_retries = 0;
                elev.sync_load_backoff_secs = 0.0;
            }

            if let Some(pfloor) = res.priority_floor {
                let release_r = UNLOAD_RADIUS_M
                    + self.elevators[eidx].footprint_radius_m
                    + PRIORITY_RELEASE_MARGIN_M;
                if ferret_in_cab || dist_sq_xz <= release_r * release_r {
                    if dist_sq_xz < chosen_priority_dist_sq {
                        chosen_priority_dist_sq = dist_sq_xz;
                        chosen_priority = Some(FloorKey {
                            building_idx: bidx,
                            floor_idx: pfloor,
                        });
                    }
                }
            }

            if res.dy_m.abs() > 1.0e-6 {
                let shaft_center_xz = self.elevators[eidx].sim.shaft_center_xz;
                let delta = ElevatorCabRideDelta {
                    building_idx: bidx,
                    building_xform: b_xform,
                    building_inv_xform: b_inv_xform,
                    shaft_center_xz,
                    old_cab_floor_top_y_m: res.old_cab_y_m + ELEVATOR_CAB_FLOOR_OFFSET_M,
                    new_cab_floor_top_y_m: res.new_cab_y_m + ELEVATOR_CAB_FLOOR_OFFSET_M,
                    dy_m: res.dy_m,
                    vel_y_mps: res.vel_y_mps,
                };
                if ferret_in_cab {
                    summary.active_ride = Some(delta);
                }
                self.moving_deltas_scratch.push(delta);
            }

            self.apply_runtime_visuals_and_physics(eidx, res.vel_y_mps);
        }

        if chosen_priority != self.last_priority_key {
            streamer.set_elevator_priority_floor(chosen_priority);
            self.last_priority_key = chosen_priority;
        }

        summary
    }

    /// Returns `true` if any active elevator cab moved during the latest [`Self::step`].
    #[inline]
    pub fn has_moving_cabs(&self) -> bool {
        !self.moving_deltas_scratch.is_empty()
    }

    /// Carries loose, non-frozen dynamic chaos props located inside any moving elevator cab.
    pub fn carry_props_in_moving_cabs(&self, props: &mut PropWorld) {
        if self.moving_deltas_scratch.is_empty() {
            return;
        }
        for p in &mut props.props {
            if !p.body.is_instance_valid() || !p.body.is_inside_tree() || p.body.is_freeze_enabled()
            {
                continue;
            }
            let world_pos = p.body.get_global_position();
            for ride in &self.moving_deltas_scratch {
                let lp = ride.building_inv_xform * world_pos;
                let dx = (lp.x - ride.shaft_center_xz[0]).abs();
                let dz = (lp.z - ride.shaft_center_xz[1]).abs();
                if dx > ELEVATOR_CAB_INNER_HALF_W_M || dz > ELEVATOR_CAB_INNER_HALF_D_M {
                    continue;
                }
                if lp.y < ride.old_cab_floor_top_y_m - 0.15
                    || lp.y > ride.old_cab_floor_top_y_m + ELEVATOR_CAB_CLEAR_H_M
                {
                    continue;
                }
                let next_y =
                    (lp.y + ride.dy_m).max(ride.new_cab_floor_top_y_m + PROP_CAB_FLOOR_CLEARANCE_M);
                let next_world = ride.building_xform * Vector3::new(lp.x, next_y, lp.z);
                p.body.set_global_position(next_world);
                p.body.set_sleeping(false);
                let mut vel = p.body.get_linear_velocity();
                if ride.dy_m > 0.0 {
                    vel.y = vel.y.max(ride.vel_y_mps);
                } else {
                    vel.y = vel.y.min(ride.vel_y_mps.max(-0.5));
                }
                p.body.set_linear_velocity(vel);
                break;
            }
        }
    }

    /// Builds a diagnostic snapshot for `FrizzyFoeGame::debug_get_elevator_state()`.
    pub fn debug_snapshot(
        &self,
        ferret_world_pos: Vector3,
        streamer: &BuildingInteriorStreamer,
    ) -> ElevatorDebugSnapshot {
        let registered_count = self.elevators.len() as i32;
        let active_count = self.active_indices.len() as i32;
        let Some((eidx, local_ferret)) =
            self.nearest_active_elevator_local(ferret_world_pos, streamer)
        else {
            return ElevatorDebugSnapshot {
                registered_count,
                active_count,
                nearest_slug: String::new(),
                cab_floor: -1,
                target_floor: -1,
                floor_count: 0,
                phase: ElevatorPhase::IdleClosed.as_str(),
                door_open_frac: 0.0,
                cab_world_pos: Vector3::ZERO,
                call_world_pos: Vector3::ZERO,
                ferret_inside: false,
                hoistway_door_open_at_ferret_floor: 0.0,
            };
        };

        let elev = &self.elevators[eidx];
        let b_xform = streamer
            .building_node(elev.building_idx)
            .filter(|n| n.is_instance_valid() && n.is_inside_tree())
            .map_or(Transform3D::IDENTITY, |n| n.get_global_transform());
        let cab_local = Vector3::new(
            elev.sim.shaft_center_xz[0],
            elev.sim.cab_y_m + ELEVATOR_CAB_FLOOR_OFFSET_M,
            elev.sim.shaft_center_xz[1],
        );
        let ferret_floor = nearest_floor_index(&elev.sim.floor_heights_m, local_ferret.y);
        let call_local_arr = elev
            .sim
            .call_panel_local_pos(ferret_floor)
            .unwrap_or([elev.sim.shaft_center_xz[0], elev.sim.cab_y_m, elev.sim.door_z_m()]);
        let call_local = Vector3::new(call_local_arr[0], call_local_arr[1], call_local_arr[2]);
        let ferret_inside = elev
            .sim
            .is_point_inside_cab_local([local_ferret.x, local_ferret.y, local_ferret.z]);
        let hoist_open = elev.sim.floor_door_open_frac(ferret_floor);

        ElevatorDebugSnapshot {
            registered_count,
            active_count,
            nearest_slug: elev.slug.clone(),
            cab_floor: elev.sim.cab_floor_idx as i32,
            target_floor: elev.sim.target_floor_idx as i32,
            floor_count: elev.sim.floor_count() as i32,
            phase: elev.sim.phase.as_str(),
            door_open_frac: elev.sim.door_open_frac,
            cab_world_pos: b_xform * cab_local,
            call_world_pos: b_xform * call_local,
            ferret_inside,
            hoistway_door_open_at_ferret_floor: hoist_open,
        }
    }

    /// Frees every live `"ElevatorRuntime"` node and clears priority pins.
    pub fn shutdown(&mut self) {
        let active: Vec<usize> = std::mem::take(&mut self.active_indices);
        for eidx in active {
            if let Some(elev) = self.elevators.get_mut(eidx) {
                despawn_runtime(elev);
            }
        }
        self.moving_deltas_scratch.clear();
        self.hoist_keys_scratch.clear();
        self.last_priority_key = None;
    }

    fn nearest_active_elevator_local(
        &self,
        world_pos: Vector3,
        streamer: &BuildingInteriorStreamer,
    ) -> Option<(usize, Vector3)> {
        let mut best: Option<(f32, usize, Vector3)> = None;
        for &eidx in &self.active_indices {
            let elev = &self.elevators[eidx];
            let Some(local) = world_to_building_local(streamer, elev.building_idx, world_pos)
            else {
                continue;
            };
            let cx = elev.sim.shaft_center_xz[0];
            let cz = elev.sim.shaft_center_xz[1];
            let d_sq = (local.x - cx) * (local.x - cx) + (local.z - cz) * (local.z - cz);
            if best.is_none_or(|(bd, _, _)| d_sq < bd) {
                best = Some((d_sq, eidx, local));
            }
        }
        best.map(|(_, eidx, local)| (eidx, local))
    }

    fn despawn_inactive_runtimes(&mut self, streamer: &BuildingInteriorStreamer) {
        let mut i = 0;
        while i < self.active_indices.len() {
            let eidx = self.active_indices[i];
            let bidx = self.elevators[eidx].building_idx;
            if streamer.mounted_floors_for_building(bidx).is_empty() {
                despawn_runtime(&mut self.elevators[eidx]);
                self.active_indices.swap_remove(i);
            } else {
                i += 1;
            }
        }
    }

    fn spawn_newly_active_runtimes(&mut self, streamer: &BuildingInteriorStreamer) {
        for &bidx in streamer.active_building_indices() {
            let Some(Some(eidx)) = self.building_to_elev.get(bidx).copied() else {
                continue;
            };
            if self.elevators[eidx].runtime.is_some() {
                continue;
            }
            let Some(bldg_node) = streamer.building_node(bidx) else {
                continue;
            };
            if !bldg_node.is_instance_valid() {
                continue;
            }
            let mut host = bldg_node.clone();
            let runtime = spawn_elevator_runtime(&mut host, &self.elevators[eidx], &self.assets);
            self.elevators[eidx].runtime = Some(runtime);
            self.active_indices.push(eidx);
        }
    }

    fn sync_all_hoistways(&mut self, streamer: &BuildingInteriorStreamer) {
        for idx_pos in 0..self.active_indices.len() {
            let eidx = self.active_indices[idx_pos];
            self.sync_hoistway_nodes_for_elevator(eidx, streamer);
        }
    }

    fn sync_hoistway_nodes_for_elevator(
        &mut self,
        eidx: usize,
        streamer: &BuildingInteriorStreamer,
    ) {
        let elev = &mut self.elevators[eidx];
        let mounted = streamer.mounted_floors_for_building(elev.building_idx);
        let Some(rt) = elev.runtime.as_mut() else {
            return;
        };

        self.hoist_keys_scratch.clear();
        for &ff in rt.hoistways.keys() {
            if !mounted.contains(&ff) {
                self.hoist_keys_scratch.push(ff);
            }
        }
        for ff in self.hoist_keys_scratch.drain(..) {
            if let Some(mut hf) = rt.hoistways.remove(&ff)
                && hf.root.is_instance_valid()
            {
                hf.root.set_name(&format!("_Unloading_Hoistway_{ff:02}"));
                hf.root.set_visible(false);
                hf.root.queue_free();
            }
        }

        for &ff in mounted {
            if rt.hoistways.contains_key(&ff) {
                continue;
            }
            let Some(floor_y_m) = elev.sim.floor_y_m(ff) else {
                continue;
            };
            let node = spawn_hoistway_floor_node(
                &mut rt.root,
                ff,
                floor_y_m,
                &elev.sim,
                &self.assets,
            );
            rt.hoistways.insert(ff, node);
        }
    }

    fn apply_runtime_visuals_and_physics(&mut self, eidx: usize, vel_y_mps: f32) {
        let elev = &mut self.elevators[eidx];
        let Some(rt) = elev.runtime.as_mut() else {
            return;
        };
        let sim = &elev.sim;
        let cx = sim.shaft_center_xz[0];
        let cz = sim.shaft_center_xz[1];

        if rt.cab_body.is_instance_valid() {
            if (sim.cab_y_m - rt.last_cab_y_m).abs() > 1.0e-5 {
                rt.cab_body.set_position(Vector3::new(cx, sim.cab_y_m, cz));
                rt.last_cab_y_m = sim.cab_y_m;
            }
            if (vel_y_mps - rt.last_vel_y_mps).abs() > 1.0e-4 {
                rt.cab_body
                    .set_constant_linear_velocity(Vector3::new(0.0, vel_y_mps, 0.0));
                rt.last_vel_y_mps = vel_y_mps;
            }
        }

        if (sim.door_open_frac - rt.last_door_frac).abs() > 1.0e-4 {
            update_telescoping_door_positions(
                &mut rt.cab_door_left,
                &mut rt.cab_door_right,
                CAB_DOOR_Z_LOCAL_M,
                sim.door_open_frac,
            );
            rt.last_door_frac = sim.door_open_frac;
        }

        let move_dir = if sim.phase == ElevatorPhase::Moving {
            sim.last_move_dir
        } else {
            0
        };
        let marquee_key = (sim.cab_floor_idx, move_dir);
        let marquee_changed = marquee_key != rt.last_marquee_key;
        if marquee_changed {
            format_marquee_text(sim.cab_floor_idx, move_dir, &mut self.marquee_buf);
            if rt.cab_marquee.is_instance_valid() {
                rt.cab_marquee.set_text(self.marquee_buf.as_str());
            }
            rt.last_marquee_key = marquee_key;
        }

        for (&ff, hf) in &mut rt.hoistways {
            let frac = sim.floor_door_open_frac(ff);
            if (frac - hf.last_open_frac).abs() > 1.0e-4 {
                update_telescoping_door_positions(
                    &mut hf.door_left,
                    &mut hf.door_right,
                    0.0,
                    frac,
                );
                hf.last_open_frac = frac;
            }
            if hf.last_marquee_key != marquee_key {
                if marquee_changed || hf.last_marquee_key.0 == usize::MAX {
                    format_marquee_text(sim.cab_floor_idx, move_dir, &mut self.marquee_buf);
                }
                if hf.marquee.is_instance_valid() {
                    hf.marquee.set_text(self.marquee_buf.as_str());
                }
                hf.last_marquee_key = marquee_key;
            }
            let call_lit = sim.call_lit_floor == Some(ff);
            if call_lit != hf.last_call_lit {
                if hf.call_dot.is_instance_valid() {
                    hf.call_dot.set_visible(call_lit);
                }
                hf.last_call_lit = call_lit;
            }
        }
    }
}

/// Returns `true` when the player should see the "keep doors open / arriving" wording on `[E]`.
pub fn format_elevator_prompt(target: ElevatorInteractTarget, picker_open: bool, out: &mut String) -> bool {
    if picker_open {
        return false;
    }
    match target {
        ElevatorInteractTarget::OutsideCall {
            floor_idx,
            cab_floor_idx,
            phase,
            ..
        } => {
            let cab_num = cab_floor_idx + 1;
            if cab_floor_idx == floor_idx
                && matches!(phase, ElevatorPhase::IdleClosed | ElevatorPhase::DoorsClosing)
            {
                out.push_str("[E] Open Elevator");
            } else if matches!(phase, ElevatorPhase::Moving | ElevatorPhase::WaitingForFloorLoad) {
                let _ = write!(out, "Elevator Arriving... (F{cab_num})  |  [E] Call");
            } else if cab_floor_idx == floor_idx
                && matches!(phase, ElevatorPhase::DoorsOpen | ElevatorPhase::DoorsOpening)
            {
                out.push_str("[E] Hold Elevator Doors");
            } else {
                let _ = write!(out, "[E] Call Elevator (At F{cab_num})");
            }
            true
        }
        ElevatorInteractTarget::InsideCab {
            cab_floor_idx,
            target_floor_idx,
            floor_count,
            is_moving,
            ..
        } => {
            let cur_num = cab_floor_idx + 1;
            if is_moving {
                let target_num = target_floor_idx + 1;
                let _ = write!(
                    out,
                    "Riding to F{target_num} (F{cur_num})  |  [E] Change Floor"
                );
            } else {
                let _ = write!(out, "[E] Select Floor (F{cur_num} / F{floor_count})");
            }
            true
        }
    }
}

/// Returns whether a standing/crouching player inside a moving cab is still riding with the floor.
#[inline]
pub fn should_carry_standing_ferret(
    local_y_m: f32,
    old_cab_floor_top_y_m: f32,
    on_floor: bool,
    vel_y_mps: f32,
) -> bool {
    if vel_y_mps > 3.0 {
        return false;
    }
    let rel = local_y_m - old_cab_floor_top_y_m;
    if (-0.15..=0.45).contains(&rel) {
        return true;
    }
    on_floor && rel >= -0.15 && rel <= ELEVATOR_CAB_CLEAR_H_M
}

fn spawn_elevator_runtime(
    building_node: &mut Gd<Node3D>,
    elev: &ManagedElevator,
    assets: &SharedElevatorAssets,
) -> ElevatorRuntimeNodes {
    let mut root = Node3D::new_alloc();
    root.set_name(RUNTIME_NODE_NAME);

    let cx = elev.sim.shaft_center_xz[0];
    let cz = elev.sim.shaft_center_xz[1];

    let mut cab_body = AnimatableBody3D::new_alloc();
    cab_body.set_name(CAB_NODE_NAME);
    cab_body.set_sync_to_physics(false);
    cab_body.set_collision_layer(COLLISION_LAYER_WORLD);
    cab_body.set_collision_mask(COLLISION_LAYER_WORLD);
    cab_body.set_position(Vector3::new(cx, elev.sim.cab_y_m, cz));

    add_box_collider(
        &mut cab_body,
        "CabFloorCol",
        &assets.deck_shape,
        Vector3::new(0.0, ELEVATOR_CAB_FLOOR_OFFSET_M - CAB_DECK_THICK_M * 0.5, 0.0),
    );
    add_box_collider(
        &mut cab_body,
        "CabCeilCol",
        &assets.deck_shape,
        Vector3::new(0.0, CAB_CEIL_BOTTOM_M + CAB_DECK_THICK_M * 0.5, 0.0),
    );
    let wall_mid_y = ELEVATOR_CAB_FLOOR_OFFSET_M + CAB_WALL_HEIGHT_M * 0.5;
    add_box_collider(
        &mut cab_body,
        "CabWallWestCol",
        &assets.side_wall_shape,
        Vector3::new(-CAB_WALL_CENTER_OFFSET_M, wall_mid_y, 0.0),
    );
    add_box_collider(
        &mut cab_body,
        "CabWallEastCol",
        &assets.side_wall_shape,
        Vector3::new(CAB_WALL_CENTER_OFFSET_M, wall_mid_y, 0.0),
    );
    add_box_collider(
        &mut cab_body,
        "CabWallNorthCol",
        &assets.back_wall_shape,
        Vector3::new(0.0, wall_mid_y, -CAB_WALL_CENTER_OFFSET_M),
    );

    let mut cab_mesh_node = MeshInstance3D::new_alloc();
    cab_mesh_node.set_name("CabVisual");
    cab_mesh_node.set_mesh(&assets.cab_mesh);
    cab_mesh_node.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    cab_mesh_node.set_visibility_range_end(CAB_VIS_RANGE_END_M);
    cab_body.add_child(&cab_mesh_node);

    let mut cab_marquee = make_floor_marquee_label(
        "CabMarquee",
        Vector3::new(0.0, 2.26, CAB_WALL_CENTER_OFFSET_M - 0.06),
        std::f32::consts::PI,
        0.0024,
        48,
    );
    let mut initial_text = String::with_capacity(12);
    format_marquee_text(elev.sim.cab_floor_idx, 0, &mut initial_text);
    cab_marquee.set_text(initial_text.as_str());
    cab_body.add_child(&cab_marquee);

    let (cab_door_left, cab_door_right) = spawn_telescoping_door_pair(
        &mut cab_body.clone().upcast::<Node3D>(),
        CAB_DOOR_LEFT_NAME,
        CAB_DOOR_RIGHT_NAME,
        &assets.door_panel_mesh,
        &assets.door_panel_shape,
        CAB_DOOR_Z_LOCAL_M,
        elev.sim.door_open_frac,
    );

    root.add_child(&cab_body);
    // Attach as a direct sibling of `InteriorMount` on the building root node.
    building_node.add_child(&root);

    let building_xform = if building_node.is_inside_tree() {
        building_node.get_global_transform()
    } else {
        building_node.get_transform()
    };
    let building_inv_xform = building_xform.affine_inverse();

    ElevatorRuntimeNodes {
        root,
        cab_body,
        cab_door_left,
        cab_door_right,
        cab_marquee,
        hoistways: HashMap::new(),
        building_xform,
        building_inv_xform,
        last_cab_y_m: elev.sim.cab_y_m,
        last_vel_y_mps: f32::NAN,
        last_door_frac: elev.sim.door_open_frac,
        last_marquee_key: (elev.sim.cab_floor_idx, 0),
    }
}

fn spawn_hoistway_floor_node(
    runtime_root: &mut Gd<Node3D>,
    floor_idx: usize,
    floor_y_m: f32,
    sim: &ElevatorShaftSim,
    assets: &SharedElevatorAssets,
) -> HoistwayFloorNode {
    let mut node = Node3D::new_alloc();
    node.set_name(&format!("HoistwayFloor_{floor_idx:02}"));

    let cx = sim.shaft_center_xz[0];
    let max_z = sim.shaft_center_xz[1] + sim.shaft_size_xz[1] * 0.5;
    let max_x = cx + sim.shaft_size_xz[0] * 0.5;
    node.set_position(Vector3::new(cx, floor_y_m, max_z + HOIST_DOOR_Z_FROM_MAX_M));

    let open_frac = sim.floor_door_open_frac(floor_idx);
    let (door_left, door_right) = spawn_telescoping_door_pair(
        &mut node,
        HOIST_DOOR_LEFT_NAME,
        HOIST_DOOR_RIGHT_NAME,
        &assets.door_panel_mesh,
        &assets.door_panel_shape,
        0.0,
        open_frac,
    );

    let marquee = make_floor_marquee_label(
        "FloorMarquee",
        Vector3::new(
            0.0,
            MARQUEE_Y_LOCAL_M,
            -HOIST_DOOR_Z_FROM_MAX_M + MARQUEE_Z_PAD_M,
        ),
        0.0,
        0.0030,
        44,
    );
    node.add_child(&marquee);

    let mut call_dot = MeshInstance3D::new_alloc();
    call_dot.set_name("CallLitDot");
    call_dot.set_mesh(&assets.call_dot_mesh);
    call_dot.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    call_dot.set_visibility_range_end(CAB_VIS_RANGE_END_M);
    call_dot.set_position(Vector3::new(
        (max_x - ELEVATOR_CALL_PANEL_OFFSET_X_M) - cx,
        ELEVATOR_CALL_PANEL_HEIGHT_M,
        -HOIST_DOOR_Z_FROM_MAX_M + CALL_DOT_Z_PAD_M,
    ));
    let call_lit = sim.call_lit_floor == Some(floor_idx);
    call_dot.set_visible(call_lit);
    node.add_child(&call_dot);

    runtime_root.add_child(&node);

    HoistwayFloorNode {
        root: node,
        door_left,
        door_right,
        marquee,
        call_dot,
        last_open_frac: open_frac,
        last_marquee_key: (usize::MAX, 0),
        last_call_lit: call_lit,
    }
}

fn despawn_runtime(elev: &mut ManagedElevator) {
    let Some(mut rt) = elev.runtime.take() else {
        return;
    };
    rt.hoistways.clear();
    if rt.root.is_instance_valid() {
        rt.root.set_name(UNLOADING_RUNTIME_NAME);
        rt.root.set_visible(false);
        rt.root.queue_free();
    }
}

#[inline]
fn door_panel_z_offset(base_z_m: f32, panel_idx: usize) -> f32 {
    base_z_m + (panel_idx as f32 - 1.0) * DOOR_PANEL_Z_STEP_M
}

#[inline]
fn door_panel_x_offset(panel_idx: usize, open_frac: f32) -> f32 {
    lerp_f32(
        DOOR_PANEL_CLOSED_X_M[panel_idx],
        DOOR_PANEL_OPEN_X_M,
        open_frac,
    )
}

fn spawn_telescoping_door_pair(
    parent: &mut Gd<Node3D>,
    left_prefix: &str,
    right_prefix: &str,
    mesh: &Gd<ArrayMesh>,
    shape: &Gd<BoxShape3D>,
    base_z_m: f32,
    open_frac: f32,
) -> (
    [Gd<AnimatableBody3D>; DOOR_PANEL_COUNT],
    [Gd<AnimatableBody3D>; DOOR_PANEL_COUNT],
) {
    let left: [Gd<AnimatableBody3D>; DOOR_PANEL_COUNT] = std::array::from_fn(|i| {
        let name = if i == 0 {
            left_prefix.to_owned()
        } else {
            format!("{left_prefix}_{i}")
        };
        let pos = Vector3::new(
            -door_panel_x_offset(i, open_frac),
            0.0,
            door_panel_z_offset(base_z_m, i),
        );
        let leaf = spawn_door_panel(&name, mesh, shape, pos);
        parent.add_child(&leaf);
        leaf
    });
    let right: [Gd<AnimatableBody3D>; DOOR_PANEL_COUNT] = std::array::from_fn(|i| {
        let name = if i == 0 {
            right_prefix.to_owned()
        } else {
            format!("{right_prefix}_{i}")
        };
        let pos = Vector3::new(
            door_panel_x_offset(i, open_frac),
            0.0,
            door_panel_z_offset(base_z_m, i),
        );
        let leaf = spawn_door_panel(&name, mesh, shape, pos);
        parent.add_child(&leaf);
        leaf
    });
    (left, right)
}

fn update_telescoping_door_positions(
    left: &mut [Gd<AnimatableBody3D>; DOOR_PANEL_COUNT],
    right: &mut [Gd<AnimatableBody3D>; DOOR_PANEL_COUNT],
    base_z_m: f32,
    open_frac: f32,
) {
    for i in 0..DOOR_PANEL_COUNT {
        let x = door_panel_x_offset(i, open_frac);
        let z = door_panel_z_offset(base_z_m, i);
        if left[i].is_instance_valid() {
            left[i].set_position(Vector3::new(-x, 0.0, z));
        }
        if right[i].is_instance_valid() {
            right[i].set_position(Vector3::new(x, 0.0, z));
        }
    }
}

fn spawn_door_panel(
    name: &str,
    mesh: &Gd<ArrayMesh>,
    shape: &Gd<BoxShape3D>,
    pos: Vector3,
) -> Gd<AnimatableBody3D> {
    let mut leaf = AnimatableBody3D::new_alloc();
    leaf.set_name(name);
    leaf.set_sync_to_physics(false);
    leaf.set_collision_layer(COLLISION_LAYER_WORLD);
    leaf.set_collision_mask(COLLISION_LAYER_WORLD);
    leaf.set_position(pos);

    let mut col = CollisionShape3D::new_alloc();
    col.set_name("Col");
    col.set_shape(shape);
    col.set_position(Vector3::new(0.0, DOOR_PANEL_HEIGHT_M * 0.5, 0.0));
    leaf.add_child(&col);

    let mut mi = MeshInstance3D::new_alloc();
    mi.set_name("Mesh");
    mi.set_mesh(mesh);
    mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    mi.set_visibility_range_end(CAB_VIS_RANGE_END_M);
    leaf.add_child(&mi);

    leaf
}

fn add_box_collider(
    body: &mut Gd<AnimatableBody3D>,
    name: &str,
    shape: &Gd<BoxShape3D>,
    pos: Vector3,
) {
    let mut col = CollisionShape3D::new_alloc();
    col.set_name(name);
    col.set_shape(shape);
    col.set_position(pos);
    body.add_child(&col);
}

fn make_box_shape(sx: f32, sy: f32, sz: f32) -> Gd<BoxShape3D> {
    let mut shape = BoxShape3D::new_gd();
    shape.set_size(Vector3::new(sx, sy, sz));
    shape
}

fn make_floor_marquee_label(
    name: &str,
    pos: Vector3,
    yaw_rad: f32,
    pixel_size: f32,
    font_size: i32,
) -> Gd<Label3D> {
    let mut label = Label3D::new_alloc();
    label.set_name(name);
    label.set_position(pos);
    label.set_rotation(Vector3::new(0.0, yaw_rad, 0.0));
    label.set_pixel_size(pixel_size);
    label.set_font_size(font_size);
    label.set_horizontal_alignment(HorizontalAlignment::CENTER);
    label.set_vertical_alignment(VerticalAlignment::CENTER);
    label.set_draw_flag(DrawFlags::DOUBLE_SIDED, false);
    label.set_modulate(Color::from_rgb(1.0, 0.88, 0.58));
    label.set_outline_size(8);
    label.set_outline_modulate(Color::from_rgb(0.10, 0.08, 0.06));
    label.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    label.set_visibility_range_end(CAB_VIS_RANGE_END_M);
    label.set_text("F1");
    label
}

fn build_cab_mesh(mats: &MaterialPalette) -> Result<Gd<ArrayMesh>, String> {
    let mut batch = CatalogMeshBatch::new();
    let deck_y = ELEVATOR_CAB_FLOOR_OFFSET_M - CAB_DECK_THICK_M * 0.5;
    // Marble floor deck with flush brass threshold strip on +Z entry edge.
    batch.push_tiled_box(
        MaterialKey::MarbleTile,
        [0.0, deck_y, -0.04],
        [CAB_DECK_SPAN_M, CAB_DECK_THICK_M, CAB_DECK_SPAN_M - 0.08],
        [0.0, 0.0, 0.0],
    );
    batch.push_tiled_box(
        MaterialKey::BrassTrim,
        [0.0, deck_y, CAB_DECK_SPAN_M * 0.5 - 0.04],
        [CAB_DECK_SPAN_M, CAB_DECK_THICK_M, 0.08],
        [0.0, 0.0, 0.0],
    );

    // Ceiling slab + recessed glowing warm panel (NO OmniLight3D inside cab!).
    batch.push_tiled_box(
        MaterialKey::CreamWall,
        [0.0, CAB_CEIL_BOTTOM_M + CAB_DECK_THICK_M * 0.5, 0.0],
        [CAB_DECK_SPAN_M, CAB_DECK_THICK_M, CAB_DECK_SPAN_M],
        [0.0, 0.0, 0.0],
    );
    batch.push_tiled_box(
        MaterialKey::WarmLampGlow,
        [0.0, CAB_CEIL_BOTTOM_M - 0.008, 0.0],
        [1.04, 0.016, 1.04],
        [0.0, 0.0, 0.0],
    );
    for (cx, cz, sx, sz) in [
        (0.0, -0.54, 1.12, 0.04),
        (0.0, 0.54, 1.12, 0.04),
        (-0.54, 0.0, 0.04, 1.04),
        (0.54, 0.0, 0.04, 1.04),
    ] {
        batch.push_tiled_box(
            MaterialKey::BrassTrim,
            [cx, CAB_CEIL_BOTTOM_M - 0.009, cz],
            [sx, 0.018, sz],
            [0.0, 0.0, 0.0],
        );
    }

    // Wainscot lower walls + cream upper walls on West, East, and North sides.
    let wain_h = 1.04;
    let upper_h = CAB_WALL_HEIGHT_M - wain_h;
    let wain_cy = ELEVATOR_CAB_FLOOR_OFFSET_M + wain_h * 0.5;
    let upper_cy = ELEVATOR_CAB_FLOOR_OFFSET_M + wain_h + upper_h * 0.5;
    let inner_w = CAB_DECK_SPAN_M - CAB_WALL_THICK_M * 2.0;

    for side in [-1.0_f32, 1.0_f32] {
        let wx = side * CAB_WALL_CENTER_OFFSET_M;
        batch.push_tiled_box(
            MaterialKey::WainscotWood,
            [wx, wain_cy, 0.0],
            [CAB_WALL_THICK_M, wain_h, CAB_DECK_SPAN_M],
            [0.0, 0.0, 0.0],
        );
        batch.push_tiled_box(
            MaterialKey::CreamWall,
            [wx, upper_cy, 0.0],
            [CAB_WALL_THICK_M, upper_h, CAB_DECK_SPAN_M],
            [0.0, 0.0, 0.0],
        );
        // Brass handrail along interior side wall.
        batch.push_tiled_box(
            MaterialKey::BrassTrim,
            [side * (CAB_WALL_CENTER_OFFSET_M - CAB_WALL_THICK_M * 0.5 - 0.03), 0.90, 0.0],
            [0.035, 0.035, 1.18],
            [0.0, 0.0, 0.0],
        );
    }
    batch.push_tiled_box(
        MaterialKey::WainscotWood,
        [0.0, wain_cy, -CAB_WALL_CENTER_OFFSET_M],
        [inner_w, wain_h, CAB_WALL_THICK_M],
        [0.0, 0.0, 0.0],
    );
    batch.push_tiled_box(
        MaterialKey::CreamWall,
        [0.0, upper_cy, -CAB_WALL_CENTER_OFFSET_M],
        [inner_w, upper_h, CAB_WALL_THICK_M],
        [0.0, 0.0, 0.0],
    );
    batch.push_tiled_box(
        MaterialKey::BrassTrim,
        [0.0, 0.90, -(CAB_WALL_CENTER_OFFSET_M - CAB_WALL_THICK_M * 0.5 - 0.03)],
        [1.18, 0.035, 0.035],
        [0.0, 0.0, 0.0],
    );

    // Front portal return trim framing the sliding doors + interior floor-selector button plate.
    for side in [-1.0_f32, 1.0_f32] {
        batch.push_tiled_box(
            MaterialKey::BrassTrim,
            [side * 0.71, ELEVATOR_CAB_FLOOR_OFFSET_M + CAB_WALL_HEIGHT_M * 0.5, CAB_WALL_CENTER_OFFSET_M],
            [0.06, CAB_WALL_HEIGHT_M, 0.08],
            [0.0, 0.0, 0.0],
        );
    }
    batch.push_tiled_box(
        MaterialKey::BrassTrim,
        [0.0, 2.36, CAB_WALL_CENTER_OFFSET_M],
        [CAB_DECK_SPAN_M, 0.12, 0.08],
        [0.0, 0.0, 0.0],
    );
    let panel_x = CAB_WALL_CENTER_OFFSET_M - CAB_WALL_THICK_M * 0.5 - 0.015;
    batch.push_tiled_box(
        MaterialKey::BrassTrim,
        [panel_x, 1.15, 0.52],
        [0.03, 0.42, 0.16],
        [0.0, 0.0, 0.0],
    );
    batch.push_tiled_box(
        MaterialKey::WarmLampGlow,
        [panel_x - 0.016, 1.18, 0.52],
        [0.01, 0.24, 0.08],
        [0.0, 0.0, 0.0],
    );

    batch_to_array_mesh(&batch, mats)
}

fn build_door_panel_mesh(mats: &MaterialPalette) -> Result<Gd<ArrayMesh>, String> {
    let mut batch = CatalogMeshBatch::new();
    let cy = DOOR_PANEL_HEIGHT_M * 0.5;
    batch.push_tiled_box(
        MaterialKey::MirrorChrome,
        [0.0, cy, 0.0],
        [DOOR_PANEL_WIDTH_M, DOOR_PANEL_HEIGHT_M, DOOR_PANEL_THICK_M],
        [0.0, 0.0, 0.0],
    );
    // Decorative brass horizontal waist rail and lower kick plate.
    batch.push_tiled_box(
        MaterialKey::BrassTrim,
        [0.0, 1.05, 0.0],
        [DOOR_PANEL_WIDTH_M, 0.06, DOOR_PANEL_THICK_M + 0.002],
        [0.0, 0.0, 0.0],
    );
    batch.push_tiled_box(
        MaterialKey::BrassTrim,
        [0.0, 0.05, 0.0],
        [DOOR_PANEL_WIDTH_M, 0.09, DOOR_PANEL_THICK_M + 0.002],
        [0.0, 0.0, 0.0],
    );
    batch_to_array_mesh(&batch, mats)
}

fn build_call_dot_mesh(mats: &MaterialPalette) -> Result<Gd<ArrayMesh>, String> {
    let mut batch = CatalogMeshBatch::new();
    batch.push_tiled_box(
        MaterialKey::WarmLampGlow,
        [0.0, 0.0, 0.0],
        CALL_DOT_SIZE_M,
        [0.0, 0.0, 0.0],
    );
    batch_to_array_mesh(&batch, mats)
}

fn format_marquee_text(floor_idx: usize, move_dir: i8, out: &mut String) {
    out.clear();
    let num = floor_idx + 1;
    match move_dir {
        d if d > 0 => {
            let _ = write!(out, "▲ F{num}");
        }
        d if d < 0 => {
            let _ = write!(out, "▼ F{num}");
        }
        _ => {
            let _ = write!(out, "F{num}");
        }
    }
}

fn world_to_building_local(
    streamer: &BuildingInteriorStreamer,
    bidx: usize,
    world_pos: Vector3,
) -> Option<Vector3> {
    let node = streamer.building_node(bidx)?;
    if !node.is_instance_valid() || !node.is_inside_tree() {
        return None;
    }
    Some(node.get_global_transform().affine_inverse() * world_pos)
}

fn nearest_mounted_floor(mounted_floors: &[usize], current_floor: usize) -> Option<usize> {
    mounted_floors
        .iter()
        .copied()
        .min_by_key(|&f| f.abs_diff(current_floor))
}

fn nearest_floor_index(floor_heights_m: &[f32], local_y_m: f32) -> usize {
    let mut best_idx = 0usize;
    let mut best_err = f32::INFINITY;
    for (idx, &fy) in floor_heights_m.iter().enumerate() {
        let err = (local_y_m - fy).abs();
        if err < best_err {
            best_err = err;
            best_idx = idx;
        }
    }
    best_idx
}

fn style_and_title_for_slug(slug: &str) -> (BusinessBuildingStyle, String) {
    match slug {
        "urban_midrise_brick" => (BusinessBuildingStyle::UrbanMidriseBrick, "Brick Lofts".to_owned()),
        "urban_midrise_eco" => (BusinessBuildingStyle::UrbanMidriseEco, "Eco Terrace".to_owned()),
        "urban_midrise_cream" => (BusinessBuildingStyle::UrbanMidriseCream, "Civic Bank".to_owned()),
        "mega_block_art_deco" => (
            BusinessBuildingStyle::MegaBlockArtDeco,
            "Art Deco Tower".to_owned(),
        ),
        "mega_block_glass" => (BusinessBuildingStyle::MegaBlockGlass, "Glass Tower".to_owned()),
        "mega_block_slate" => (BusinessBuildingStyle::MegaBlockSlate, "Slate Tower".to_owned()),
        other => {
            if let Some(num_str) = other.strip_prefix("skyline_tower_")
                && let Ok(n) = num_str.parse::<usize>()
                && n >= 1
            {
                let style = BusinessBuildingStyle::HIGHRISE_STYLES[(n - 1) % 3];
                return (style, format!("Skyline Tower {n:02}"));
            }
            (
                BusinessBuildingStyle::MegaBlockArtDeco,
                "Elevator Tower".to_owned(),
            )
        }
    }
}

#[inline]
fn lerp_f32(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn telescoping_doors_seal_closed_clear_open_and_stay_inside_shaft() {
        let half_w = DOOR_PANEL_WIDTH_M * 0.5;
        let rail_half_z = (DOOR_PANEL_THICK_M + 0.002) * 0.5;

        // Closed (`frac = 0.0`): panels overlap cleanly across [0.0..=0.68].
        let mut prev_outer = 0.0_f32;
        for i in 0..DOOR_PANEL_COUNT {
            let cx = door_panel_x_offset(i, 0.0);
            let inner = cx - half_w;
            let outer = cx + half_w;
            assert!(inner <= prev_outer + 1.0e-5, "gap before panel {i}: {inner} > {prev_outer}");
            prev_outer = outer;
        }
        assert!(prev_outer >= 0.68 - 1.0e-5, "closed span {prev_outer} < 0.68");

        // All states `0.0..=1.0`: outer edges stay strictly inside ±1.00 m outer shaft wall.
        for step in 0..=10 {
            let frac = step as f32 / 10.0;
            for i in 0..DOOR_PANEL_COUNT {
                let outer = door_panel_x_offset(i, frac) + half_w;
                assert!(outer <= 0.94, "panel {i} at frac={frac} exceeds shaft margin: {outer}");
            }
        }

        // Open (`frac = 1.0`): full 1.36 m doorway clear, zero protrusion past ±1.00 m.
        for i in 0..DOOR_PANEL_COUNT {
            let cx = door_panel_x_offset(i, 1.0);
            assert!(cx - half_w >= 0.68, "open panel {i} encroaches doorway");
            assert!(cx + half_w <= 0.94, "open panel {i} protrudes past pocket");
        }

        // Adjacent stacked panels (including raised brass rails) keep positive Z separation.
        for i in 0..(DOOR_PANEL_COUNT - 1) {
            let z0 = door_panel_z_offset(0.0, i) + rail_half_z;
            let z1 = door_panel_z_offset(0.0, i + 1) - rail_half_z;
            assert!(z1 - z0 > 0.001, "panels {i}/{} brass rails too close: {}", i + 1, z1 - z0);
        }
    }
}
