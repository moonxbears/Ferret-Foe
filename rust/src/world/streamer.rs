//! Lean static scene controller managing landmark activation/deactivation and live scene poses.
//!
//! Attaches directly to the baked `IslandWorld` tree (`IslandTerrain/Tile_*` and
//! `Landmarks/LM_<Id>`) with zero runtime procedural worldgen or background chunk threads.

use crate::game::activities::{GOLDEN_TROPHY_COUNT, STUNT_RING_COUNT};
use crate::physics::props::{ScenePropHandle, prop_collider_offset_y, prop_kind_from_slug};
use crate::physics::tuning::COLLISION_LAYER_WORLD;
use crate::world::builders::{self, HoardDenInfo, LandmarkGameplaySpawns, PropKind, SpinTarget};
use crate::world::buildings::streaming_policy::{BuildingStreamStats, FloorKey};
use crate::world::caves::registry::SecretSiteId;
use crate::world::caves::streamer::{CaveStreamEvent, CaveStreamStats, CaveStreamer};
use crate::world::interiors::streamer::BuildingInteriorStreamer;
use crate::world::landmarks::{LANDMARKS, LandmarkId};
use crate::world::map::IslandMap;
use crate::world::scene_batcher::{self, BatchSummary, MultiMeshPrewarmEntry};
use crate::world::terrain_chunk::STATIC_TILE_SIZE_M;
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::{
    AnimatableBody3D, CharacterBody3D, GeometryInstance3D, MeshInstance3D, MultiMeshInstance3D,
    Node, Node3D, OmniLight3D, ReflectionProbe, RigidBody3D,
};
use godot::prelude::*;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

const LANDMARK_ACTIVE_RADIUS_SYNC_M: f32 = 340.0;
const LANDMARK_ACTIVE_RADIUS_PLAY_M: f32 = 300.0;
const LANDMARK_DROP_RADIUS_M: f32 = 380.0;
const TROPHY_SPIN_SPEED_RAD_PS: f32 = 1.6;
const PROP_COLLISION_LAYER: u32 = COLLISION_LAYER_WORLD;
const PROP_COLLISION_MASK: u32 = COLLISION_LAYER_WORLD;
const PROP_SCALE_EPSILON: f32 = 0.001;

/// Half-extent in X and Z of every baked `400 × 400 m` terrain and dressing tile.
const TILE_HALF_EXTENT_M: f32 = STATIC_TILE_SIZE_M * 0.5;
/// Edge-to-player horizontal radius within which terrain tiles, dressing tree quadrants, and
/// shadow-casting static scene batches cast directional shadows (`directional_shadow_max_distance
/// = 150.0 m` + `CULL_UPDATE_MOVE_THRESHOLD_M = 10.0 m` + margin => zero pop-in at 150 m).
const TILE_SHADOW_CULL_DIST_M: f32 = 162.0;
/// Edge-to-player horizontal radius beyond which `DressingTile_*` visual `MultiMeshInstance3D`s
/// are hidden (leaving `SolidFillerBody` colliders intact for physics/tests).
const DRESSING_VISUAL_CULL_DIST_M: f32 = 950.0;
/// Coarse horizontal movement threshold (meters) before re-evaluating cached tile cull states.
const CULL_UPDATE_MOVE_THRESHOLD_M: f32 = 10.0;
/// Soft streaming frame time budget (milliseconds) for staggering landmark, interior, and cave
/// mounts across consecutive async frames (`sync_all == false`).
const ASYNC_STREAM_BUDGET_MS: f64 = 4.0;

/// Gameplay spawn payload, resolved spinner nodes, live hoard den, and active scene-owned props
/// emitted when a static landmark activates.
pub struct LandmarkActivation {
    pub id: LandmarkId,
    pub spawns: LandmarkGameplaySpawns,
    pub resolved_spinners: Vec<SpinTarget>,
    pub scene_props: Vec<ScenePropHandle>,
    pub hoard_den: HoardDenInfo,
}

/// Delta of hero landmarks and streamed cave interiors activated or deactivated during `WorldStreamer::update`.
pub struct StreamEvent {
    pub activated: Vec<LandmarkActivation>,
    pub deactivated: Vec<LandmarkId>,
    pub caves: CaveStreamEvent,
}

struct MountedSceneProp {
    body: Gd<RigidBody3D>,
    kind: PropKind,
    initial_transform: Transform3D,
}

struct MountedLandmark {
    origin: Vector3,
    yaw: f32,
    interior_probes: Vec<Gd<ReflectionProbe>>,
    interior_lights: Vec<Gd<OmniLight3D>>,
    cached_spinners: Vec<SpinTarget>,
    chaos_props_root: Option<Gd<Node3D>>,
    scene_props: Vec<MountedSceneProp>,
    hoard_den_node: Option<Gd<Node3D>>,
    active: bool,
}

struct TerrainTileCull {
    center_xz: [f32; 2],
    mesh: Gd<MeshInstance3D>,
    casts_shadow: bool,
}

struct ShadowNodeCull {
    center_xz: [f32; 2],
    half_extents_xz: [f32; 2],
    node: Gd<GeometryInstance3D>,
    enabled_shadow: ShadowCastingSetting,
    casts_shadow: bool,
}

struct DressingTileCull {
    center_xz: [f32; 2],
    /// Dressing `MultiMeshInstance3D`s whose shadows are permanently OFF (grass, bushes, groves, planters).
    visual_only_mmis: Vec<Gd<MultiMeshInstance3D>>,
    /// Per-MMI (incl. 2×2 `Pines`/`Oaks` quadrants) shadow-casting dressing handles with tight AABB bounds.
    shadow_mmis: Vec<ShadowNodeCull>,
    visible: bool,
}

#[inline]
fn aabb_edge_dist_sq_m(
    focus_x: f32,
    focus_z: f32,
    center_xz: [f32; 2],
    half_extents_xz: [f32; 2],
) -> f32 {
    let dx = ((focus_x - center_xz[0]).abs() - half_extents_xz[0]).max(0.0);
    let dz = ((focus_z - center_xz[1]).abs() - half_extents_xz[1]).max(0.0);
    dx * dx + dz * dz
}

#[inline]
fn tile_edge_dist_sq_m(focus_x: f32, focus_z: f32, tile_cx: f32, tile_cz: f32) -> f32 {
    aabb_edge_dist_sq_m(
        focus_x,
        focus_z,
        [tile_cx, tile_cz],
        [TILE_HALF_EXTENT_M, TILE_HALF_EXTENT_M],
    )
}

#[inline]
fn matches_dressing_kind_name(node_name: &str, base: &str) -> bool {
    node_name == base
        || node_name
            .strip_prefix(base)
            .is_some_and(|rest| rest.starts_with('_'))
}

#[inline]
fn is_always_no_shadow_dressing(node_name: &str) -> bool {
    const NO_SHADOW_KINDS: [&str; 7] = [
        "GrassTufts",
        "Bushes",
        "Wildflowers",
        "CattailReeds",
        "PineGroves",
        "OakGroves",
        "TreePlanters",
    ];
    NO_SHADOW_KINDS
        .iter()
        .any(|&base| matches_dressing_kind_name(node_name, base))
}

fn collect_dressing_tiles(island_world: &Gd<Node>) -> Vec<DressingTileCull> {
    let Some(dressing_root) = island_world.get_node_or_null("WorldDressing") else {
        return Vec::new();
    };
    let count = dressing_root.get_child_count();
    let mut tiles = Vec::with_capacity(count.max(0) as usize);
    for i in 0..count {
        let Some(child) = dressing_root.get_child(i) else {
            continue;
        };
        if !child.get_name().to_string().starts_with("DressingTile_") {
            continue;
        }
        let Ok(tile_n3d) = child.try_cast::<Node3D>() else {
            continue;
        };
        let tile_pos = if tile_n3d.is_inside_tree() {
            tile_n3d.get_global_position()
        } else {
            tile_n3d.get_position()
        };
        let mut visual_only_mmis = Vec::new();
        let mut shadow_mmis = Vec::new();
        let sub_count = tile_n3d.get_child_count();
        for si in 0..sub_count {
            let Some(sub) = tile_n3d.get_child(si) else {
                continue;
            };
            if sub.is_queued_for_deletion() {
                continue;
            }
            let sname = sub.get_name().to_string();
            let Ok(mut mmi) = sub.try_cast::<MultiMeshInstance3D>() else {
                // Intentionally skip `SolidFillerBody` and non-visual nodes so colliders stay live.
                continue;
            };
            if is_always_no_shadow_dressing(&sname)
                || mmi.get_cast_shadows_setting() == ShadowCastingSetting::OFF
            {
                mmi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
                visual_only_mmis.push(mmi);
            } else {
                let mmi_pos = mmi.get_position();
                let (half_x, half_z) = mmi
                    .get_multimesh()
                    .map(|mm| {
                        let sz = mm.get_custom_aabb().size;
                        (
                            (sz.x * 0.5).clamp(1.0, TILE_HALF_EXTENT_M),
                            (sz.z * 0.5).clamp(1.0, TILE_HALF_EXTENT_M),
                        )
                    })
                    .unwrap_or((TILE_HALF_EXTENT_M, TILE_HALF_EXTENT_M));
                let enabled_shadow = mmi.get_cast_shadows_setting();
                shadow_mmis.push(ShadowNodeCull {
                    center_xz: [tile_pos.x + mmi_pos.x, tile_pos.z + mmi_pos.z],
                    half_extents_xz: [half_x, half_z],
                    node: mmi.upcast(),
                    enabled_shadow,
                    casts_shadow: true,
                });
            }
        }
        if !visual_only_mmis.is_empty() || !shadow_mmis.is_empty() {
            tiles.push(DressingTileCull {
                center_xz: [tile_pos.x, tile_pos.z],
                visual_only_mmis,
                shadow_mmis,
                visible: true,
            });
        }
    }
    tiles
}

/// Collects all static shadow-casting geometry nodes (`BatchMM_*`, `MergedMesh_*`, and remaining
/// static unbatched meshes/spinners) under static world sections so distant shadow casters beyond
/// `TILE_SHADOW_CULL_DIST_M` skip 4-cascade directional shadow passes with zero pop-in at 150 m.
fn collect_shadow_batch_culls(island_world: &Gd<Node>) -> Vec<ShadowNodeCull> {
    const SECTIONS: [&str; 7] = [
        "Districts",
        "MegalopolisSkyline",
        "RailStations",
        "Bridges",
        "Roads",
        "Rails",
        "Landmarks",
    ];
    let mut out = Vec::new();
    for section_name in SECTIONS {
        if let Some(section) = island_world.get_node_or_null(section_name) {
            collect_shadow_batches_recursive(
                &section,
                Transform3D::IDENTITY,
                section_name == "Landmarks",
                &mut out,
            );
        }
    }
    out
}

/// Computes exact world-space XZ `(center_xz, half_extents_xz)` for a local `Aabb` transformed by
/// `xform` (including rotated `Landmarks/LM_*` yaw) so elongated rotated structures never pop
/// shadows early inside the directional shadow cascade distance.
fn world_xz_bounds_from_local_aabb(aabb: Aabb, xform: Transform3D) -> ([f32; 2], [f32; 2]) {
    let lmin = [aabb.position.x, aabb.position.y, aabb.position.z];
    let lmax = [
        aabb.position.x + aabb.size.x,
        aabb.position.y + aabb.size.y,
        aabb.position.z + aabb.size.z,
    ];
    let rows = [
        [xform.basis.rows[0].x, xform.basis.rows[0].y, xform.basis.rows[0].z],
        [xform.basis.rows[1].x, xform.basis.rows[1].y, xform.basis.rows[1].z],
        [xform.basis.rows[2].x, xform.basis.rows[2].y, xform.basis.rows[2].z],
    ];
    let (wmin, wmax) = scene_batcher::transform_aabb_corners(
        lmin,
        lmax,
        rows,
        [xform.origin.x, xform.origin.y, xform.origin.z],
    );
    (
        [(wmin[0] + wmax[0]) * 0.5, (wmin[2] + wmax[2]) * 0.5],
        [
            ((wmax[0] - wmin[0]) * 0.5).max(1.0),
            ((wmax[2] - wmin[2]) * 0.5).max(1.0),
        ],
    )
}

fn collect_shadow_batches_recursive(
    node: &Gd<Node>,
    parent_xform: Transform3D,
    in_landmarks: bool,
    out: &mut Vec<ShadowNodeCull>,
) {
    if node.is_queued_for_deletion() {
        return;
    }
    let name = node.get_name().to_string();
    if matches!(
        name.as_str(),
        "ChaosProps" | "InteriorMount" | "ElevatorRuntime" | "HoardDen"
    ) {
        return;
    }
    if node.clone().try_cast::<RigidBody3D>().is_ok()
        || node.clone().try_cast::<AnimatableBody3D>().is_ok()
        || node.clone().try_cast::<CharacterBody3D>().is_ok()
    {
        return;
    }
    let cur_xform = if let Ok(n3d) = node.clone().try_cast::<Node3D>() {
        parent_xform * n3d.get_transform()
    } else {
        parent_xform
    };

    let is_runtime_batch = name.starts_with("BatchMM_") || name.starts_with("MergedMesh_");
    if let Ok(mmi) = node.clone().try_cast::<MultiMeshInstance3D>() {
        let enabled_shadow = mmi.get_cast_shadows_setting();
        if enabled_shadow != ShadowCastingSetting::OFF
            && let Some(mm) = mmi.get_multimesh()
        {
            let custom = mm.get_custom_aabb();
            let aabb = if custom.size.length_squared() > 1.0e-4 {
                custom
            } else {
                mm.get_mesh().map(|m| m.get_aabb()).unwrap_or(custom)
            };
            let (center_xz, half_extents_xz) = world_xz_bounds_from_local_aabb(aabb, cur_xform);
            out.push(ShadowNodeCull {
                center_xz,
                half_extents_xz,
                node: mmi.upcast(),
                enabled_shadow,
                casts_shadow: true,
            });
        }
        if is_runtime_batch {
            return;
        }
    } else if let Ok(mi) = node.clone().try_cast::<MeshInstance3D>() {
        let enabled_shadow = mi.get_cast_shadows_setting();
        if enabled_shadow != ShadowCastingSetting::OFF
            && let Some(mesh) = mi.get_mesh()
        {
            let aabb = mesh.get_aabb();
            let (center_xz, mut half_extents_xz) = world_xz_bounds_from_local_aabb(aabb, cur_xform);
            // Non-merged landmark leaves may rotate as animated spinners (windmill blades, Ferris
            // wheel); inflate XZ half-extents conservatively to their 3D radius so shadows never pop.
            if in_landmarks && !is_runtime_batch {
                let half_diag = (aabb.size * 0.5).length();
                let s = cur_xform.basis.get_scale().abs();
                let max_scale = s.x.max(s.y).max(s.z);
                let safe_r = (half_diag * max_scale).max(1.0);
                half_extents_xz[0] = half_extents_xz[0].max(safe_r);
                half_extents_xz[1] = half_extents_xz[1].max(safe_r);
            }
            out.push(ShadowNodeCull {
                center_xz,
                half_extents_xz,
                node: mi.upcast(),
                enabled_shadow,
                casts_shadow: true,
            });
        }
        if is_runtime_batch {
            return;
        }
    }

    let count = node.get_child_count();
    for i in 0..count {
        if let Some(child) = node.get_child(i) {
            collect_shadow_batches_recursive(&child, cur_xform, in_landmarks, out);
        }
    }
}

fn collect_interior_lighting(
    node: &Gd<Node>,
    probes: &mut Vec<Gd<ReflectionProbe>>,
    lights: &mut Vec<Gd<OmniLight3D>>,
) {
    let name = node.get_name().to_string();
    if name == "InteriorProbe" {
        if let Ok(p) = node.clone().try_cast::<ReflectionProbe>() {
            probes.push(p);
        }
    } else if name == "InteriorFillLight" {
        if let Ok(l) = node.clone().try_cast::<OmniLight3D>() {
            lights.push(l);
        }
    }
    let count = node.get_child_count();
    for i in 0..count {
        if let Some(child) = node.get_child(i) {
            collect_interior_lighting(&child, probes, lights);
        }
    }
}

fn find_named_node3d(node: &Gd<Node>, target_name: &str) -> Option<Gd<Node3D>> {
    if node.get_name() == target_name {
        if let Ok(n3d) = node.clone().try_cast::<Node3D>() {
            return Some(n3d);
        }
    }
    let count = node.get_child_count();
    for i in 0..count {
        if let Some(child) = node.get_child(i) {
            if let Some(found) = find_named_node3d(&child, target_name) {
                return Some(found);
            }
        }
    }
    None
}

fn set_interior_lighting_enabled(lm: &mut MountedLandmark, enabled: bool) {
    for probe in &mut lm.interior_probes {
        if probe.is_instance_valid() {
            probe.set_visible(enabled);
        }
    }
    for light in &mut lm.interior_lights {
        if light.is_instance_valid() {
            light.set_visible(enabled);
        }
    }
}

fn set_scene_prop_inactive(body: &mut Gd<RigidBody3D>) {
    if !body.is_instance_valid() {
        return;
    }
    body.set_visible(false);
    body.set_freeze_enabled(true);
    body.set_collision_layer(0);
    body.set_collision_mask(0);
    body.set_linear_velocity(Vector3::ZERO);
    body.set_angular_velocity(Vector3::ZERO);
}

fn apply_prop_scale(body: &mut Gd<RigidBody3D>, kind: PropKind, scale: f32) {
    if (scale - 1.0).abs() <= PROP_SCALE_EPSILON {
        return;
    }
    if let Some(mut visuals) = body
        .get_node_or_null("Visuals")
        .and_then(|n| n.try_cast::<Node3D>().ok())
    {
        visuals.set_scale(Vector3::splat(scale));
    }
    if let Some(mut cs) = body
        .get_node_or_null("Collision")
        .and_then(|n| n.try_cast::<Node3D>().ok())
    {
        cs.set_position(Vector3::new(0.0, prop_collider_offset_y(kind) * scale, 0.0));
        cs.set_scale(Vector3::splat(scale));
    }
}

/// Collect baked `ChaosProps` children for one landmark.
/// `StoryState` and `StoryWorldOverlay` nodes are always excluded (they live as `IslandWorld`
/// siblings and are owned exclusively by the story subsystem).
fn collect_scene_props(lm_name: &str, lm_node: &Gd<Node3D>) -> (Option<Gd<Node3D>>, Vec<MountedSceneProp>) {
    let Some(mut chaos_root) = lm_node
        .get_node_or_null("ChaosProps")
        .and_then(|n| n.try_cast::<Node3D>().ok())
    else {
        return (None, Vec::new());
    };

    let count = chaos_root.get_child_count();
    let mut props = Vec::with_capacity(count as usize);
    for i in 0..count {
        let Some(child) = chaos_root.get_child(i) else {
            continue;
        };
        let child_name = child.get_name().to_string();
        if matches!(child_name.as_str(), "StoryState" | "StoryWorldOverlay") {
            continue;
        }
        let Ok(mut body) = child.try_cast::<RigidBody3D>() else {
            continue;
        };
        if !body.has_meta("prop_kind") {
            godot_error!("Landmark {lm_name}: ChaosProps child '{child_name}' missing metadata/prop_kind");
            continue;
        }
        let slug = match body.get_meta("prop_kind").try_to::<GString>() {
            Ok(s) => s.to_string(),
            Err(err) => {
                godot_error!("Landmark {lm_name}: ChaosProps child '{child_name}' invalid prop_kind meta: {err}");
                continue;
            }
        };
        let Some(kind) = prop_kind_from_slug(&slug) else {
            godot_error!("Landmark {lm_name}: ChaosProps child '{child_name}' unknown prop_kind '{slug}'");
            continue;
        };
        if body.has_meta("prop_scale") {
            match body.get_meta("prop_scale").try_to::<f32>() {
                Ok(scale) => apply_prop_scale(&mut body, kind, scale),
                Err(err) => {
                    godot_error!("Landmark {lm_name}: ChaosProps child '{child_name}' invalid prop_scale meta: {err}");
                }
            }
        }
        let initial_transform = body.get_transform();
        set_scene_prop_inactive(&mut body);
        props.push(MountedSceneProp {
            body,
            kind,
            initial_transform,
        });
    }
    chaos_root.set_visible(false);
    (Some(chaos_root), props)
}

/// Tracks baked static terrain tiles, activity visuals, runtime shadow/visibility culling, and
/// toggles gameplay/interior lighting for all 33 landmarks.
pub struct WorldStreamer {
    map: Arc<IslandMap>,
    terrain_tile_count: usize,
    terrain_tiles: Vec<TerrainTileCull>,
    dressing_tiles: Vec<DressingTileCull>,
    shadow_batch_culls: Vec<ShadowNodeCull>,
    batch_summary: BatchSummary,
    multimesh_prewarm_entries: Vec<MultiMeshPrewarmEntry>,
    tile_shadow_cull_dist_m: f32,
    dressing_visual_cull_dist_m: f32,
    terrain_shadows_enabled: bool,
    last_cull_focus_xz: [f32; 2],
    landmarks: HashMap<LandmarkId, MountedLandmark>,
    active_count: usize,
    trophy_nodes: Vec<Option<Gd<Node3D>>>,
    ring_nodes: Vec<Option<Gd<Node3D>>>,
    building_streamer: BuildingInteriorStreamer,
    cave_streamer: CaveStreamer,
}

impl WorldStreamer {
    /// Attach to the baked `IslandWorld` hierarchy mounted under `root`.
    pub fn attach(root: &Gd<Node3D>, map: Arc<IslandMap>) -> Result<Self, String> {
        let island_world = root
            .get_node_or_null("IslandWorld")
            .ok_or_else(|| "Missing baked node 'IslandWorld' under FrizzyFoeGame".to_string())?;
        let terrain_node = island_world
            .get_node_or_null("IslandTerrain")
            .ok_or_else(|| "Missing baked node 'IslandWorld/IslandTerrain'".to_string())?;
        let landmarks_root = island_world
            .get_node_or_null("Landmarks")
            .ok_or_else(|| "Missing baked node 'IslandWorld/Landmarks'".to_string())?;

        let mut terrain_tile_count = 0usize;
        let mut terrain_tiles = Vec::new();
        for i in 0..terrain_node.get_child_count() {
            if let Some(child) = terrain_node.get_child(i) {
                if child.get_name().to_string().starts_with("Tile_") {
                    terrain_tile_count += 1;
                    if let Ok(tile_n3d) = child.try_cast::<Node3D>() {
                        if let Some(mesh) = tile_n3d
                            .get_node_or_null("TerrainMesh")
                            .and_then(|n| n.try_cast::<MeshInstance3D>().ok())
                        {
                            let pos = if tile_n3d.is_inside_tree() {
                                tile_n3d.get_global_position()
                            } else {
                                tile_n3d.get_position()
                            };
                            let casts_shadow =
                                mesh.get_cast_shadows_setting() != ShadowCastingSetting::OFF;
                            terrain_tiles.push(TerrainTileCull {
                                center_xz: [pos.x, pos.z],
                                mesh,
                                casts_shadow,
                            });
                        }
                    }
                }
            }
        }
        if terrain_tile_count == 0 {
            return Err("Baked 'IslandWorld/IslandTerrain' contains zero Tile_* nodes".to_string());
        }

        // Pre-collect animated spinner node names per landmark so the runtime batcher leaves
        // every rotating hub subtree completely untouched.
        let mut landmark_spinner_names: HashMap<String, Vec<&'static str>> =
            HashMap::with_capacity(LandmarkId::COUNT);
        for spec in LANDMARKS.iter() {
            let spawns = builders::collect_landmark_spawns(spec.id, Vector3::ZERO, 0.0);
            if !spawns.spinners.is_empty() {
                landmark_spinner_names.insert(
                    format!("LM_{:?}", spec.id),
                    spawns.spinners.iter().map(|s| s.node_name).collect(),
                );
            }
        }

        // One-time attach pass: apply clutter shadow/vis rules, batch repeated static props &
        // building shells into spatial MultiMeshes, merge static bridge/road/rail/landmark meshes,
        // split 400 m Pines/Oaks dressing tiles into 2×2 shadow quadrants, and collect prewarm handles.
        let batch_summary =
            scene_batcher::optimize_and_batch_island_world(&island_world, &landmark_spinner_names);
        let dressing_tiles = collect_dressing_tiles(&island_world);
        let shadow_batch_culls = collect_shadow_batch_culls(&island_world);
        let multimesh_prewarm_entries =
            scene_batcher::collect_multimesh_prewarm_entries(&island_world);

        let mut landmarks = HashMap::with_capacity(LandmarkId::COUNT);
        for spec in LANDMARKS.iter() {
            let node_name = format!("LM_{:?}", spec.id);
            let Some(raw_node) = landmarks_root.get_node_or_null(node_name.as_str()) else {
                godot_warn!(
                    "WorldStreamer: skipping unbaked landmark node 'IslandWorld/Landmarks/{node_name}'"
                );
                continue;
            };
            let node = raw_node
                .try_cast::<Node3D>()
                .map_err(|_| format!("Node '{node_name}' is not a Node3D"))?;
            let origin = if node.is_inside_tree() {
                node.get_global_position()
            } else {
                node.get_position()
            };
            let yaw = node.get_rotation().y;
            let mut interior_probes = Vec::new();
            let mut interior_lights = Vec::new();
            let node_up = node.clone().upcast::<Node>();
            collect_interior_lighting(&node_up, &mut interior_probes, &mut interior_lights);

            // Cache resolved spinner node handles once at attach (avoids 368-node subtree walks).
            let init_spawns = builders::collect_landmark_spawns(spec.id, origin, yaw);
            let mut cached_spinners = Vec::with_capacity(init_spawns.spinners.len());
            for sp in &init_spawns.spinners {
                if let Some(target) = find_named_node3d(&node_up, sp.node_name) {
                    cached_spinners.push(SpinTarget {
                        node: target,
                        axis: sp.axis,
                        speed: sp.speed,
                    });
                } else {
                    godot_error!(
                        "Landmark {:?} missing spinner hub '{}'",
                        spec.id,
                        sp.node_name
                    );
                }
            }

            let (chaos_props_root, scene_props) = collect_scene_props(&node_name, &node);
            let hoard_den_node = node
                .get_node_or_null("HoardDen")
                .and_then(|n| n.try_cast::<Node3D>().ok());
            let mut mounted = MountedLandmark {
                origin,
                yaw,
                interior_probes,
                interior_lights,
                cached_spinners,
                chaos_props_root,
                scene_props,
                hoard_den_node,
                active: false,
            };
            set_interior_lighting_enabled(&mut mounted, false);
            landmarks.insert(spec.id, mounted);
        }
        if landmarks.is_empty() {
            return Err("Baked 'IslandWorld/Landmarks' contains zero mounted LM_* nodes".to_string());
        }

        let mut trophy_nodes = Vec::with_capacity(GOLDEN_TROPHY_COUNT);
        let mut ring_nodes = Vec::with_capacity(STUNT_RING_COUNT);
        if let Some(activities_root) = island_world.get_node_or_null("Activities") {
            for id in 0..GOLDEN_TROPHY_COUNT {
                let path = format!("Trophies/Trophy_{:02}", id + 1);
                let node = activities_root
                    .get_node_or_null(path.as_str())
                    .and_then(|n| n.try_cast::<Node3D>().ok());
                trophy_nodes.push(node);
            }
            for id in 0..STUNT_RING_COUNT {
                let path = format!("StuntRings/StuntRing_{:02}", id + 1);
                let node = activities_root
                    .get_node_or_null(path.as_str())
                    .and_then(|n| n.try_cast::<Node3D>().ok());
                ring_nodes.push(node);
            }
        } else {
            godot_warn!("WorldStreamer: skipping unbaked 'IslandWorld/Activities' node");
            trophy_nodes.resize(GOLDEN_TROPHY_COUNT, None);
            ring_nodes.resize(STUNT_RING_COUNT, None);
        }

        let building_streamer = BuildingInteriorStreamer::attach(&island_world);
        let cave_streamer = CaveStreamer::attach(&island_world);

        Ok(Self {
            map,
            terrain_tile_count,
            terrain_tiles,
            dressing_tiles,
            shadow_batch_culls,
            batch_summary,
            multimesh_prewarm_entries,
            tile_shadow_cull_dist_m: TILE_SHADOW_CULL_DIST_M,
            dressing_visual_cull_dist_m: DRESSING_VISUAL_CULL_DIST_M,
            terrain_shadows_enabled: true,
            last_cull_focus_xz: [f32::NAN, f32::NAN],
            landmarks,
            active_count: 0,
            trophy_nodes,
            ring_nodes,
            building_streamer,
            cave_streamer,
        })
    }

    /// Borrow all deduplicated `(Material, use_colors, casts_shadow)` entries referenced by baked
    /// and runtime-batched `MultiMeshInstance3D` nodes under `IslandWorld` for startup prewarming.
    #[inline]
    pub fn multimesh_prewarm_entries(&self) -> &[MultiMeshPrewarmEntry] {
        &self.multimesh_prewarm_entries
    }

    /// Summary of runtime static batching & merging performed during [`Self::attach`].
    #[inline]
    pub fn batch_summary(&self) -> BatchSummary {
        self.batch_summary
    }

    /// Pure distance check against live mounted landmark poses. Activates gameplay spawns,
    /// scene-owned chaos props, and interior lighting inside the active radius and disables them
    /// outside the drop radius. Also updates cached terrain/dressing shadow & visibility culling
    /// on coarse movement thresholds.
    pub fn update(&mut self, focus_pos: Vector3, sync_all: bool) -> StreamEvent {
        if !focus_pos.is_finite() {
            return StreamEvent {
                activated: Vec::new(),
                deactivated: Vec::new(),
                caves: CaveStreamEvent::default(),
            };
        }
        let tick_start = if sync_all { None } else { Some(Instant::now()) };
        self.update_tile_culling(focus_pos, sync_all);

        let active_r = if sync_all {
            LANDMARK_ACTIVE_RADIUS_SYNC_M
        } else {
            LANDMARK_ACTIVE_RADIUS_PLAY_M
        };
        let active_r_sq = active_r * active_r;
        let drop_r_sq = LANDMARK_DROP_RADIUS_M * LANDMARK_DROP_RADIUS_M;

        let mut activated = Vec::new();
        let mut deactivated = Vec::new();

        for &id in &LandmarkId::ALL {
            let Some(mounted) = self.landmarks.get_mut(&id) else {
                continue;
            };
            let dx = focus_pos.x - mounted.origin.x;
            let dz = focus_pos.z - mounted.origin.z;
            let dist_sq = dx * dx + dz * dz;

            if !mounted.active && dist_sq <= active_r_sq {
                mounted.active = true;
                self.active_count += 1;
                set_interior_lighting_enabled(mounted, true);

                let spawns = builders::collect_landmark_spawns(id, mounted.origin, mounted.yaw);
                let mut resolved_spinners = Vec::with_capacity(mounted.cached_spinners.len());
                for sp in &mounted.cached_spinners {
                    if sp.node.is_instance_valid() {
                        resolved_spinners.push(SpinTarget {
                            node: sp.node.clone(),
                            axis: sp.axis,
                            speed: sp.speed,
                        });
                    }
                }

                if let Some(cp) = &mut mounted.chaos_props_root {
                    if cp.is_instance_valid() {
                        cp.set_visible(true);
                    }
                }
                let mut scene_props = Vec::with_capacity(mounted.scene_props.len());
                for sp in &mut mounted.scene_props {
                    if !sp.body.is_instance_valid() || sp.body.has_meta("hoarded") {
                        continue;
                    }
                    sp.body.set_transform(sp.initial_transform);
                    sp.body.reset_physics_interpolation();
                    sp.body.set_linear_velocity(Vector3::ZERO);
                    sp.body.set_angular_velocity(Vector3::ZERO);
                    sp.body.set_collision_layer(PROP_COLLISION_LAYER);
                    sp.body.set_collision_mask(PROP_COLLISION_MASK);
                    sp.body.set_freeze_enabled(false);
                    sp.body.set_sleeping(true);
                    sp.body.set_visible(true);
                    scene_props.push(ScenePropHandle {
                        body: sp.body.clone(),
                        kind: sp.kind,
                        landmark: id,
                    });
                }

                let hoard_pos = match &mounted.hoard_den_node {
                    Some(den_node)
                        if den_node.is_instance_valid() && den_node.is_inside_tree() =>
                    {
                        den_node.get_global_position()
                    }
                    _ => {
                        godot_error!(
                            "Landmark {:?} missing mounted HoardDen node; using descriptor pos",
                            id
                        );
                        spawns.hoard_den.pos
                    }
                };
                let hoard_den = HoardDenInfo {
                    landmark: id,
                    pos: hoard_pos,
                };

                activated.push(LandmarkActivation {
                    id,
                    spawns,
                    resolved_spinners,
                    scene_props,
                    hoard_den,
                });
            } else if mounted.active && dist_sq > drop_r_sq {
                mounted.active = false;
                self.active_count = self.active_count.saturating_sub(1);
                set_interior_lighting_enabled(mounted, false);
                for sp in &mut mounted.scene_props {
                    set_scene_prop_inactive(&mut sp.body);
                }
                if let Some(cp) = &mut mounted.chaos_props_root {
                    if cp.is_instance_valid() {
                        cp.set_visible(false);
                    }
                }
                deactivated.push(id);
            }
        }

        let allow_bldg_mount = tick_start
            .map_or(true, |t| t.elapsed().as_secs_f64() * 1000.0 < ASYNC_STREAM_BUDGET_MS);
        self.building_streamer
            .update_with_budget(focus_pos, sync_all, allow_bldg_mount);

        let allow_cave_mount = tick_start
            .map_or(true, |t| t.elapsed().as_secs_f64() * 1000.0 < ASYNC_STREAM_BUDGET_MS);
        let caves = self
            .cave_streamer
            .update_with_budget(focus_pos, sync_all, allow_cave_mount);

        StreamEvent {
            activated,
            deactivated,
            caves,
        }
    }

    /// Return the live world `(origin, yaw)` of a mounted static landmark node, or the terrain
    /// fallback pose for an unbaked expansion landmark already warned during [`Self::attach`].
    pub fn landmark_world_pose(&self, id: LandmarkId) -> (Vector3, f32) {
        if let Some(mounted) = self.landmarks.get(&id) {
            return (mounted.origin, mounted.yaw);
        }
        let spec = id.spec();
        let y_m = self.map.height(spec.x, spec.z);
        (Vector3::new(spec.x, y_m, spec.z), spec.yaw)
    }

    /// Count of mounted static `Tile_*` terrain nodes under `IslandWorld/IslandTerrain`.
    pub fn loaded_chunk_count(&self) -> usize {
        self.terrain_tile_count
    }

    /// Count of currently active landmarks with active scene props/NPCs/interior lighting.
    pub fn loaded_landmark_count(&self) -> usize {
        self.active_count
    }

    /// Live telemetry snapshot for the multi-floor building interior streamer.
    pub fn building_stream_stats(&self) -> BuildingStreamStats {
        self.building_streamer.stats()
    }

    /// Borrow the underlying [`BuildingInteriorStreamer`] for elevator attachment and queries.
    #[inline]
    pub fn building_streamer(&self) -> &BuildingInteriorStreamer {
        &self.building_streamer
    }

    /// Mutably borrow the underlying [`BuildingInteriorStreamer`] for priority pinning & sync loads.
    #[inline]
    pub fn building_streamer_mut(&mut self) -> &mut BuildingInteriorStreamer {
        &mut self.building_streamer
    }

    /// Total number of registered streamable multi-floor buildings.
    #[inline]
    pub fn registered_building_count(&self) -> usize {
        self.building_streamer.registered_building_count()
    }

    /// Returns the building root `Node3D` for `building_idx`, if valid.
    #[inline]
    pub fn building_node(&self, building_idx: usize) -> Option<&Gd<Node3D>> {
        self.building_streamer.building_node(building_idx)
    }

    /// Returns the canonical slug for `building_idx`, if valid.
    #[inline]
    pub fn building_slug(&self, building_idx: usize) -> Option<&str> {
        self.building_streamer.building_slug(building_idx)
    }

    /// Returns local floor elevations (`floor_heights_m`) for `building_idx`, if valid.
    #[inline]
    pub fn building_floor_heights_m(&self, building_idx: usize) -> Option<&[f32]> {
        self.building_streamer
            .building_floor_heights_m(building_idx)
    }

    /// Returns `(shaft_center_xz, shaft_size_xz, door_facing_yaw_rad)` for buildings with elevators.
    #[inline]
    pub fn building_elevator_meta(
        &self,
        building_idx: usize,
    ) -> Option<([f32; 2], [f32; 2], f32)> {
        self.building_streamer.building_elevator_meta(building_idx)
    }

    /// Returns building indices currently having at least one mounted floor.
    #[inline]
    pub fn active_building_indices(&self) -> &[usize] {
        self.building_streamer.active_building_indices()
    }

    /// Returns sorted mounted floor indices under `building_idx`.
    #[inline]
    pub fn mounted_floors_for_building(&self, building_idx: usize) -> &[usize] {
        self.building_streamer
            .mounted_floors_for_building(building_idx)
    }

    /// Returns `true` if `(building_idx, floor_idx)` is currently mounted under `InteriorMount`.
    #[inline]
    pub fn is_floor_mounted(&self, building_idx: usize, floor_idx: usize) -> bool {
        self.building_streamer
            .is_floor_mounted(building_idx, floor_idx)
    }

    /// Pins or clears the active elevator destination floor inside `BuildingStreamingPolicy`.
    #[inline]
    pub fn set_elevator_priority_floor(&mut self, key: Option<FloorKey>) {
        self.building_streamer.set_elevator_priority_floor(key);
    }

    /// Synchronously ensures `(building_idx, floor_idx)` is mounted under `InteriorMount`.
    #[inline]
    pub fn ensure_floor_mounted_sync(&mut self, building_idx: usize, floor_idx: usize) -> bool {
        self.building_streamer
            .ensure_floor_mounted_sync(building_idx, floor_idx)
    }

    /// Returns `true` when world-space `pos` lies inside any registered cave or multi-floor building interior.
    #[inline]
    pub fn is_pos_in_cave_or_interior(&self, pos: Vector3) -> bool {
        self.cave_streamer.is_pos_in_cave(pos)
            || self.building_streamer.is_pos_in_building_interior(pos)
    }

    /// Live telemetry snapshot for the cave/secret area interior streamer.
    pub fn cave_stream_stats(&self) -> CaveStreamStats {
        self.cave_streamer.stats()
    }

    /// Hide a collected secret relic visual cleanly and remember collected state across reloads.
    pub fn hide_secret_relic(&mut self, id: SecretSiteId) {
        self.cave_streamer.hide_relic(id);
    }

    /// Gently rotate and bob all visible uncollected secret relic nodes (zero heap allocations).
    pub fn spin_visible_relics(&mut self, dt: f32) {
        self.cave_streamer.spin_visible_relics(dt);
    }

    /// Hide a collected Golden Ferret Trophy visual cleanly by 0-based `id`.
    pub fn hide_trophy(&mut self, id: usize) {
        if let Some(Some(node)) = self.trophy_nodes.get_mut(id) {
            if node.is_instance_valid() {
                node.set_visible(false);
            }
        }
    }

    /// Hide a cleared Stunt Ring visual cleanly by 0-based `id`.
    pub fn mark_ring_cleared(&mut self, id: usize) {
        if let Some(Some(node)) = self.ring_nodes.get_mut(id) {
            if node.is_instance_valid() {
                node.set_visible(false);
            }
        }
    }

    /// Gently rotate all visible uncollected trophy nodes around `+Y` (zero heap allocations).
    pub fn spin_visible_trophies(&mut self, dt: f32) {
        let step = dt * TROPHY_SPIN_SPEED_RAD_PS;
        for slot in &mut self.trophy_nodes {
            let Some(node) = slot.as_mut() else {
                continue;
            };
            if node.is_instance_valid() && node.is_visible() {
                node.rotate_y(step);
            }
        }
    }

    /// Unmounts all streamed building interior floors and cave interiors, releasing cached scenes.
    pub fn shutdown(&mut self) {
        self.cave_streamer.shutdown();
        self.building_streamer.shutdown();
    }

    /// Enables or disables directional shadow casting on static `TerrainMesh` tiles.
    /// Mobile profiles disable terrain self-shadowing to eliminate 2-split shadow acne striping
    /// and skip a redundant terrain shadow pass.
    pub fn set_terrain_shadow_casting(&mut self, enabled: bool) {
        if self.terrain_shadows_enabled == enabled {
            return;
        }
        self.terrain_shadows_enabled = enabled;
        self.last_cull_focus_xz = [f32::NAN, f32::NAN];
        if !enabled {
            for tile in &mut self.terrain_tiles {
                tile.casts_shadow = false;
                if tile.mesh.is_instance_valid() {
                    tile.mesh
                        .set_cast_shadows_setting(ShadowCastingSetting::OFF);
                }
            }
        }
    }

    /// Updates runtime shadow and dressing visibility cull radii (clamped to finite `>= 20.0 m`).
    /// Invalidates the cached focus position when either radius changes by more than `0.5 m` so
    /// the next [`Self::update`] immediately refreshes culling.
    pub fn set_cull_distances(&mut self, shadow_dist_m: f32, dressing_vis_dist_m: f32) {
        const MIN_CULL_DIST_M: f32 = 20.0;
        const CHANGE_EPS_M: f32 = 0.5;
        let next_shadow = if shadow_dist_m.is_finite() {
            shadow_dist_m.max(MIN_CULL_DIST_M)
        } else {
            self.tile_shadow_cull_dist_m
        };
        let next_vis = if dressing_vis_dist_m.is_finite() {
            dressing_vis_dist_m.max(MIN_CULL_DIST_M)
        } else {
            self.dressing_visual_cull_dist_m
        };
        if (next_shadow - self.tile_shadow_cull_dist_m).abs() > CHANGE_EPS_M
            || (next_vis - self.dressing_visual_cull_dist_m).abs() > CHANGE_EPS_M
        {
            self.tile_shadow_cull_dist_m = next_shadow;
            self.dressing_visual_cull_dist_m = next_vis;
            self.last_cull_focus_xz = [f32::NAN, f32::NAN];
        }
    }

    /// Updates cached terrain shadow casting and dressing visual/shadow culling when the player
    /// crosses a coarse `CULL_UPDATE_MOVE_THRESHOLD_M` step (zero tree traversals, zero allocs).
    fn update_tile_culling(&mut self, focus_pos: Vector3, force: bool) {
        let fx = focus_pos.x;
        let fz = focus_pos.z;
        let moved_sq = if self.last_cull_focus_xz[0].is_finite() {
            let dx = fx - self.last_cull_focus_xz[0];
            let dz = fz - self.last_cull_focus_xz[1];
            dx * dx + dz * dz
        } else {
            f32::INFINITY
        };
        if !force && moved_sq < CULL_UPDATE_MOVE_THRESHOLD_M * CULL_UPDATE_MOVE_THRESHOLD_M {
            return;
        }
        self.last_cull_focus_xz = [fx, fz];

        let shadow_r_sq = self.tile_shadow_cull_dist_m * self.tile_shadow_cull_dist_m;
        for tile in &mut self.terrain_tiles {
            let want_shadow = self.terrain_shadows_enabled
                && tile_edge_dist_sq_m(fx, fz, tile.center_xz[0], tile.center_xz[1]) <= shadow_r_sq;
            if tile.casts_shadow != want_shadow {
                tile.casts_shadow = want_shadow;
                if tile.mesh.is_instance_valid() {
                    tile.mesh.set_cast_shadows_setting(if want_shadow {
                        ShadowCastingSetting::ON
                    } else {
                        ShadowCastingSetting::OFF
                    });
                }
            }
        }

        let vis_r_sq = self.dressing_visual_cull_dist_m * self.dressing_visual_cull_dist_m;
        for tile in &mut self.dressing_tiles {
            let edge_d_sq = tile_edge_dist_sq_m(fx, fz, tile.center_xz[0], tile.center_xz[1]);
            let want_visible = edge_d_sq <= vis_r_sq;

            if tile.visible != want_visible {
                tile.visible = want_visible;
                for mmi in &mut tile.visual_only_mmis {
                    if mmi.is_instance_valid() {
                        mmi.set_visible(want_visible);
                    }
                }
                for snode in &mut tile.shadow_mmis {
                    if snode.node.is_instance_valid() {
                        snode.node.set_visible(want_visible);
                    }
                }
            }
            for snode in &mut tile.shadow_mmis {
                let want_shadow = want_visible
                    && aabb_edge_dist_sq_m(fx, fz, snode.center_xz, snode.half_extents_xz)
                        <= shadow_r_sq;
                if snode.casts_shadow != want_shadow {
                    snode.casts_shadow = want_shadow;
                    if snode.node.is_instance_valid() {
                        snode.node.set_cast_shadows_setting(if want_shadow {
                            snode.enabled_shadow
                        } else {
                            ShadowCastingSetting::OFF
                        });
                    }
                }
            }
        }

        for snode in &mut self.shadow_batch_culls {
            let want_shadow =
                aabb_edge_dist_sq_m(fx, fz, snode.center_xz, snode.half_extents_xz) <= shadow_r_sq;
            if snode.casts_shadow != want_shadow {
                snode.casts_shadow = want_shadow;
                if snode.node.is_instance_valid() {
                    snode.node.set_cast_shadows_setting(if want_shadow {
                        snode.enabled_shadow
                    } else {
                        ShadowCastingSetting::OFF
                    });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::scene_batcher::is_tiny_clutter_slug;

    #[test]
    fn tile_edge_distance_measures_nearest_point_on_400m_tile() {
        // Inside tile centered at (200, 200), covering [0..400] x [0..400].
        assert_eq!(tile_edge_dist_sq_m(200.0, 200.0, 200.0, 200.0), 0.0);
        assert_eq!(tile_edge_dist_sq_m(399.0, 1.0, 200.0, 200.0), 0.0);

        // 50 m outside east edge (x = 450, z = 200).
        let d_east = tile_edge_dist_sq_m(450.0, 200.0, 200.0, 200.0).sqrt();
        assert!((d_east - 50.0).abs() < 1e-4);

        // 30 m east and 40 m south of SE corner (x = 430, z = 440) => 50 m diagonal.
        let d_corner = tile_edge_dist_sq_m(430.0, 440.0, 200.0, 200.0).sqrt();
        assert!((d_corner - 50.0).abs() < 1e-4);
    }

    #[test]
    fn runtime_cull_classifiers_preserve_buildings_and_hero_trees() {
        assert!(is_tiny_clutter_slug("window_flower_box"));
        assert!(is_tiny_clutter_slug("potted_shrub"));
        assert!(is_tiny_clutter_slug("potted_mini_tree"));
        assert!(is_tiny_clutter_slug("cafe_stool"));
        assert!(is_tiny_clutter_slug("cafe_bistro_table"));
        assert!(is_tiny_clutter_slug("market_display_crate"));

        assert!(!is_tiny_clutter_slug("urban_midrise_brick"));
        assert!(!is_tiny_clutter_slug("mega_block_art_deco"));
        assert!(!is_tiny_clutter_slug("neighborhood_house_cream"));
        assert!(!is_tiny_clutter_slug("tree_oak"));
        assert!(!is_tiny_clutter_slug("tree_pine"));

        assert!(is_always_no_shadow_dressing("GrassTufts"));
        assert!(is_always_no_shadow_dressing("Bushes"));
        assert!(is_always_no_shadow_dressing("Bushes_0_0"));
        assert!(is_always_no_shadow_dressing("Bushes_1_1"));
        assert!(is_always_no_shadow_dressing("GrassTufts_0_1"));
        assert!(is_always_no_shadow_dressing("Wildflowers_1_0"));
        assert!(is_always_no_shadow_dressing("CattailReeds_0_0"));
        assert!(is_always_no_shadow_dressing("PineGroves"));
        assert!(is_always_no_shadow_dressing("OakGroves"));
        assert!(is_always_no_shadow_dressing("TreePlanters"));
        assert!(!is_always_no_shadow_dressing("BushesExtra"));
        assert!(!is_always_no_shadow_dressing("Pines"));
        assert!(!is_always_no_shadow_dressing("Oaks"));
        assert!(!is_always_no_shadow_dressing("SolidFillerBody"));
    }

    #[test]
    fn rotated_landmark_aabb_shadow_bounds_swap_elongated_extents_accurately() {
        // 80 m × 10 m pier centered locally at origin, rotated 90 deg around Y and shifted to (100, 0, -50).
        let local_aabb = Aabb::new(Vector3::new(-40.0, 0.0, -5.0), Vector3::new(80.0, 6.0, 10.0));
        let xf = Transform3D::new(
            Basis::from_euler(
                godot::builtin::EulerOrder::YXZ,
                Vector3::new(0.0, std::f32::consts::FRAC_PI_2, 0.0),
            ),
            Vector3::new(100.0, 0.0, -50.0),
        );
        let (center, half) = world_xz_bounds_from_local_aabb(local_aabb, xf);
        assert!((center[0] - 100.0).abs() < 1e-4 && (center[1] - (-50.0)).abs() < 1e-4);
        assert!((half[0] - 5.0).abs() < 1e-4 && (half[1] - 40.0).abs() < 1e-4);
        // Point 155 m south of center sits 115 m from the south edge (< 162 m shadow cull dist).
        let d_edge = aabb_edge_dist_sq_m(100.0, -205.0, center, half).sqrt();
        assert!((d_edge - 115.0).abs() < 1e-3);
    }
}
