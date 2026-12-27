//! Lean static scene controller managing landmark activation/deactivation and live scene poses.
//!
//! Attaches directly to the baked `IslandWorld` tree (`IslandTerrain/Tile_*` and
//! `Landmarks/LM_<Id>`) with zero runtime procedural worldgen or background chunk threads.

use crate::game::activities::{GOLDEN_TROPHY_COUNT, STUNT_RING_COUNT};
use crate::physics::props::{ScenePropHandle, prop_collider_offset_y, prop_kind_from_slug};
use crate::world::builders::{self, HoardDenInfo, LandmarkGameplaySpawns, PropKind, SpinTarget};
use crate::world::buildings::streaming_policy::BuildingStreamStats;
use crate::world::caves::registry::SecretSiteId;
use crate::world::caves::streamer::{CaveStreamEvent, CaveStreamStats, CaveStreamer};
use crate::world::interiors::streamer::BuildingInteriorStreamer;
use crate::world::landmarks::{LANDMARKS, LandmarkId};
use crate::world::map::IslandMap;
use crate::world::terrain_chunk::STATIC_TILE_SIZE_M;
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::{
    MeshInstance3D, MultiMeshInstance3D, Node, Node3D, OmniLight3D, ReflectionProbe, RigidBody3D,
};
use godot::prelude::*;
use std::collections::HashMap;
use std::sync::Arc;

const LANDMARK_ACTIVE_RADIUS_SYNC_M: f32 = 340.0;
const LANDMARK_ACTIVE_RADIUS_PLAY_M: f32 = 300.0;
const LANDMARK_DROP_RADIUS_M: f32 = 380.0;
const TROPHY_SPIN_SPEED_RAD_PS: f32 = 1.6;
const PROP_COLLISION_LAYER: u32 = 1;
const PROP_COLLISION_MASK: u32 = 1;
const PROP_SCALE_EPSILON: f32 = 0.001;

/// Half-extent in X and Z of every baked `400 × 400 m` terrain and dressing tile.
const TILE_HALF_EXTENT_M: f32 = STATIC_TILE_SIZE_M * 0.5;
/// Edge-to-player horizontal radius within which terrain tiles and shadow-casting dressing tiles
/// cast directional shadows (covers `directional_shadow_max_distance <= 210 m` with margin).
const TILE_SHADOW_CULL_DIST_M: f32 = 230.0;
/// Edge-to-player horizontal radius beyond which `DressingTile_*` visual `MultiMeshInstance3D`s
/// are hidden (leaving `SolidFillerBody` colliders intact for physics/tests).
const DRESSING_VISUAL_CULL_DIST_M: f32 = 950.0;
/// Tightened visibility range cap (meters) for tiny outdoor district clutter meshes.
const TINY_CLUTTER_MAX_VIS_RANGE_M: f32 = 105.0;
/// Coarse horizontal movement threshold (meters) before re-evaluating cached tile cull states.
const CULL_UPDATE_MOVE_THRESHOLD_M: f32 = 20.0;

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
    node: Gd<Node3D>,
    origin: Vector3,
    yaw: f32,
    interior_probes: Vec<Gd<ReflectionProbe>>,
    interior_lights: Vec<Gd<OmniLight3D>>,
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

struct DressingTileCull {
    center_xz: [f32; 2],
    /// Dressing `MultiMeshInstance3D`s whose shadows are permanently OFF (grass, bushes, groves).
    visual_only_mmis: Vec<Gd<MultiMeshInstance3D>>,
    /// Dressing `MultiMeshInstance3D`s whose shadows toggle ON within `TILE_SHADOW_CULL_DIST_M`.
    shadow_mmis: Vec<Gd<MultiMeshInstance3D>>,
    visible: bool,
    casts_shadow: bool,
}

#[inline]
fn tile_edge_dist_sq_m(focus_x: f32, focus_z: f32, tile_cx: f32, tile_cz: f32) -> f32 {
    let dx = ((focus_x - tile_cx).abs() - TILE_HALF_EXTENT_M).max(0.0);
    let dz = ((focus_z - tile_cz).abs() - TILE_HALF_EXTENT_M).max(0.0);
    dx * dx + dz * dz
}

#[inline]
fn is_always_no_shadow_dressing(node_name: &str) -> bool {
    matches!(
        node_name,
        "GrassTufts" | "Bushes" | "Wildflowers" | "CattailReeds" | "PineGroves" | "OakGroves"
    )
}

#[inline]
fn is_tiny_district_clutter(catalog_id: &str) -> bool {
    matches!(
        catalog_id,
        "window_flower_box"
            | "potted_shrub"
            | "potted_mini_tree"
            | "cafe_stool"
            | "cafe_bistro_table"
            | "market_display_jar_coral"
            | "market_display_jar_gold"
            | "market_display_crate"
            | "wall_sconce_globe"
            | "flower_planter"
            | "mailbox_post"
            | "fire_hydrant"
            | "trail_signpost"
            | "hanging_apple"
            | "campfire_stone_ring"
            | "campfire_embers"
            | "timber_chock"
            | "shop_menu_plaque"
            | "shop_nameplate_sign"
            | "rooftop_antenna"
            | "rooftop_antenna_short"
            | "rooftop_hvac_unit_small"
    )
}

fn disable_clutter_shadows_and_tighten_vis(node: &Gd<Node>) {
    if let Ok(mut mi) = node.clone().try_cast::<MeshInstance3D>() {
        mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
        let cur_vis = mi.get_visibility_range_end();
        if cur_vis <= 0.0 || cur_vis > TINY_CLUTTER_MAX_VIS_RANGE_M {
            mi.set_visibility_range_end(TINY_CLUTTER_MAX_VIS_RANGE_M);
        }
    }
    let count = node.get_child_count();
    for i in 0..count {
        if let Some(child) = node.get_child(i) {
            disable_clutter_shadows_and_tighten_vis(&child);
        }
    }
}

fn optimize_district_clutter_once(island_world: &Gd<Node>) {
    let Some(districts_root) = island_world.get_node_or_null("Districts") else {
        return;
    };
    let d_count = districts_root.get_child_count();
    for di in 0..d_count {
        let Some(district) = districts_root.get_child(di) else {
            continue;
        };
        let item_count = district.get_child_count();
        for ii in 0..item_count {
            let Some(item) = district.get_child(ii) else {
                continue;
            };
            if !item.has_meta("catalog_id") {
                continue;
            }
            let Ok(slug) = item.get_meta("catalog_id").try_to::<GString>() else {
                continue;
            };
            if is_tiny_district_clutter(&slug.to_string()) {
                disable_clutter_shadows_and_tighten_vis(&item);
            }
        }
    }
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
        let pos = if tile_n3d.is_inside_tree() {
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
            let sname = sub.get_name().to_string();
            let Ok(mut mmi) = sub.try_cast::<MultiMeshInstance3D>() else {
                // Intentionally skip `SolidFillerBody` and non-visual nodes so colliders stay live.
                continue;
            };
            if is_always_no_shadow_dressing(&sname) {
                mmi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
                visual_only_mmis.push(mmi);
            } else {
                shadow_mmis.push(mmi);
            }
        }
        if !visual_only_mmis.is_empty() || !shadow_mmis.is_empty() {
            tiles.push(DressingTileCull {
                center_xz: [pos.x, pos.z],
                visual_only_mmis,
                shadow_mmis,
                visible: true,
                casts_shadow: true,
            });
        }
    }
    tiles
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

        // One-time attach pass: disable shadows on grass/bushes/groves & tiny district clutter,
        // tighten tiny clutter visibility ranges, and cache dressing visual handles (zero runtime traversal).
        let dressing_tiles = collect_dressing_tiles(&island_world);
        optimize_district_clutter_once(&island_world);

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
            collect_interior_lighting(
                &node.clone().upcast::<Node>(),
                &mut interior_probes,
                &mut interior_lights,
            );
            let (chaos_props_root, scene_props) = collect_scene_props(&node_name, &node);
            let hoard_den_node = node
                .get_node_or_null("HoardDen")
                .and_then(|n| n.try_cast::<Node3D>().ok());
            let mut mounted = MountedLandmark {
                node,
                origin,
                yaw,
                interior_probes,
                interior_lights,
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
            last_cull_focus_xz: [f32::NAN, f32::NAN],
            landmarks,
            active_count: 0,
            trophy_nodes,
            ring_nodes,
            building_streamer,
            cave_streamer,
        })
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
                let mounted_node = mounted.node.clone().upcast::<Node>();
                let mut resolved_spinners = Vec::with_capacity(spawns.spinners.len());
                for sp in &spawns.spinners {
                    if let Some(target) = find_named_node3d(&mounted_node, sp.node_name) {
                        resolved_spinners.push(SpinTarget {
                            node: target,
                            axis: sp.axis,
                            speed: sp.speed,
                        });
                    } else {
                        godot_error!(
                            "Landmark {:?} missing spinner hub '{}'",
                            id,
                            sp.node_name
                        );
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

        self.building_streamer.update(focus_pos, sync_all);
        let caves = self.cave_streamer.update(focus_pos, sync_all);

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

        let shadow_r_sq = TILE_SHADOW_CULL_DIST_M * TILE_SHADOW_CULL_DIST_M;
        for tile in &mut self.terrain_tiles {
            let want_shadow =
                tile_edge_dist_sq_m(fx, fz, tile.center_xz[0], tile.center_xz[1]) <= shadow_r_sq;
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

        let vis_r_sq = DRESSING_VISUAL_CULL_DIST_M * DRESSING_VISUAL_CULL_DIST_M;
        for tile in &mut self.dressing_tiles {
            let edge_d_sq = tile_edge_dist_sq_m(fx, fz, tile.center_xz[0], tile.center_xz[1]);
            let want_visible = edge_d_sq <= vis_r_sq;
            let want_shadow = want_visible && edge_d_sq <= shadow_r_sq;

            if tile.visible != want_visible {
                tile.visible = want_visible;
                for mmi in &mut tile.visual_only_mmis {
                    if mmi.is_instance_valid() {
                        mmi.set_visible(want_visible);
                    }
                }
                for mmi in &mut tile.shadow_mmis {
                    if mmi.is_instance_valid() {
                        mmi.set_visible(want_visible);
                    }
                }
            }
            if tile.casts_shadow != want_shadow {
                tile.casts_shadow = want_shadow;
                let setting = if want_shadow {
                    ShadowCastingSetting::ON
                } else {
                    ShadowCastingSetting::OFF
                };
                for mmi in &mut tile.shadow_mmis {
                    if mmi.is_instance_valid() {
                        mmi.set_cast_shadows_setting(setting);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert!(is_tiny_district_clutter("window_flower_box"));
        assert!(is_tiny_district_clutter("potted_shrub"));
        assert!(is_tiny_district_clutter("potted_mini_tree"));
        assert!(is_tiny_district_clutter("cafe_stool"));
        assert!(is_tiny_district_clutter("cafe_bistro_table"));
        assert!(is_tiny_district_clutter("market_display_crate"));

        assert!(!is_tiny_district_clutter("urban_midrise_brick"));
        assert!(!is_tiny_district_clutter("mega_block_art_deco"));
        assert!(!is_tiny_district_clutter("neighborhood_house_cream"));
        assert!(!is_tiny_district_clutter("tree_oak"));
        assert!(!is_tiny_district_clutter("tree_pine"));

        assert!(is_always_no_shadow_dressing("GrassTufts"));
        assert!(is_always_no_shadow_dressing("Bushes"));
        assert!(is_always_no_shadow_dressing("PineGroves"));
        assert!(is_always_no_shadow_dressing("OakGroves"));
        assert!(!is_always_no_shadow_dressing("Pines"));
        assert!(!is_always_no_shadow_dressing("Oaks"));
        assert!(!is_always_no_shadow_dressing("SolidFillerBody"));
    }
}
