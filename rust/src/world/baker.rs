//! Static world scene and `.res` asset baker (`--bake-world`).
//!
//! Exports every terrain tile, ocean plane, standalone individually selectable road/river/rail/
//! bridge scenes (each with unique per-object external `.res` meshes/MultiMeshes), prefab-instanced
//! rail stations, standalone Megalopolis skyline tower prefabs, all 7 static district prefab scenes,
//! all 33 hero landmarks, and `world_activities.tscn` as editor-editable `.tscn` scenes.

use crate::game::activities::compute_world_activities;
use crate::world::builders::{self, add_box_part, mat_ref};
use crate::world::buildings::exterior_meshes::exterior_accessories_for_spec;
use crate::world::buildings::{BusinessBuildingStyle, MultiFloorBuildingSpec, skyline_tower_spec};
use crate::world::catalog::baker::{catalog_id_for_exterior_accessory, skyline_tower_catalog_id};
use crate::world::catalog::companions::{RAIL_STATION_RECIPE, compose_anchor_transform};
use crate::world::catalog::{
    CATALOG_MESHES_DIR_RES, CatalogAssetId, CatalogCategory, CatalogLibrary, FLOOR_SCENES_DIR_RES,
    INTERIOR_MESHES_DIR_RES, PROPS_SCENES_DIR_RES, catalog_spec, save_packed_scene,
};
use crate::world::caves::SECRET_SITES;
use crate::world::caves::builder::{
    CAVE_INTERIORS_DIR_RES, CAVES_ASSETS_DIR_RES, CAVES_SCENES_DIR_RES, bake_all_cave_scenes,
};
use crate::world::districts::{
    BuildingFootprintIndex, DistrictLayouts, RAMP_TOE_BURY_MIN_M, SKYLINE_SPIRES,
    build_district_scene, compute_district_layouts, for_each_rect_terrain_sample,
    ground_and_check_exterior_accessory,
};
use crate::world::dressing::{WorldDressingLayout, build_world_dressing_scene, compute_world_dressing};
use crate::world::grass_maps::{
    GRASS_MASK_H_PX, GRASS_MASK_W_PX, HEIGHT_MAP_H_PX, HEIGHT_MAP_W_PX, build_grass_bake_maps,
};
use crate::world::landmarks::{LANDMARKS, LandmarkId};
use crate::world::map::networks::{
    STATION_HALF_L_M, STATION_HALF_W_M, bridge_touchdown_points, bridge_unit_dir,
};
use crate::world::map::{
    BridgeSpec, IslandMap, RoadCorridorKind, SEA_LEVEL, SKYLINE_SPIRE_PLINTH_EXTRA_M,
    SKYLINE_SPIRE_YAW_RAD, corridor_profile, lerp, smoothstep,
};
use crate::world::materials::{
    GRASS_MASK_TEX_PATH, GRASS_MAT_PATH, HEIGHT_MAP_TEX_PATH, MaterialKey, MaterialPalette,
    SKY_MAT_PATH, TERRAIN_MAT_PATH, create_and_save_texture,
};
use crate::world::mesh_batch::MeshBuffer;
use crate::world::mesh_cache::{MeshCache, RAIL_STATION_SKIRT_BOTTOM_M};
use crate::world::rail_mesh::{build_cross_bay_rail_bridge_object, build_rail_loop_objects};
use crate::world::river_bridge_mesh::build_river_bridge_scene;
use crate::world::river_mesh::build_river_network_objects;
use crate::world::road_mesh::{
    BakedNetworkObject, build_road_network_objects, sample_terrain_mesh_y,
};
use crate::world::terrain_chunk::{
    STATIC_TILE_RES, STATIC_TILE_SIZE_M, build_static_terrain_tiles, upload_terrain_mesh,
};
use godot::builtin::{PackedFloat32Array, PackedVector3Array};
use godot::classes::directional_light_3d::ShadowMode;
use godot::classes::environment::{AmbientSource, BgMode, ToneMapper};
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::image::Format as ImageFormat;
use godot::classes::resource_saver::SaverFlags;
use godot::classes::{
    ArrayMesh, CollisionShape3D, ConcavePolygonShape3D, HeightMapShape3D, Material, Mesh,
    MeshInstance3D, MultiMeshInstance3D, Node, Node3D, PackedScene, PlaneMesh, ProjectSettings,
    Resource, ResourceSaver, StaticBody3D,
};
use godot::global::Error as GodotError;
use godot::prelude::*;
use std::collections::{BTreeMap, HashSet};
use std::f32::consts::FRAC_PI_2;
use std::fmt::Write as _;

const ASSETS_WORLD_DIRS: &[&str] = &[
    "res://assets/world/textures",
    "res://assets/world/materials",
    "res://assets/world/meshes",
    CATALOG_MESHES_DIR_RES,
    INTERIOR_MESHES_DIR_RES,
    "res://assets/world/terrain",
    "res://assets/world/networks",
    "res://assets/world/networks/roads",
    "res://assets/world/networks/rivers",
    "res://assets/world/networks/rails",
    "res://assets/world/networks/bridges",
    "res://assets/world/landmarks",
    "res://assets/world/dressing",
    PROPS_SCENES_DIR_RES,
    FLOOR_SCENES_DIR_RES,
    "res://scenes/world/roads",
    "res://scenes/world/rivers",
    "res://scenes/world/rails",
    "res://scenes/world/bridges",
    "res://scenes/world/districts",
    "res://scenes/world/landmarks",
    CAVES_ASSETS_DIR_RES,
    CAVES_SCENES_DIR_RES,
    CAVE_INTERIORS_DIR_RES,
];

const LEGACY_ITEMS_DIR_RES: &str = "res://scenes/items";
const TERRAIN_ASSETS_DIR: &str = "res://assets/world/terrain";
const NETWORK_ASSETS_DIR: &str = "res://assets/world/networks";
const ROADS_ASSETS_DIR: &str = "res://assets/world/networks/roads";
const RIVERS_ASSETS_DIR: &str = "res://assets/world/networks/rivers";
const RAILS_ASSETS_DIR: &str = "res://assets/world/networks/rails";
const BRIDGES_ASSETS_DIR: &str = "res://assets/world/networks/bridges";
const LANDMARK_ASSETS_DIR: &str = "res://assets/world/landmarks";
const DRESSING_ASSETS_DIR: &str = "res://assets/world/dressing";
const ROADS_SCENE_DIR: &str = "res://scenes/world/roads";
const RIVERS_SCENE_DIR: &str = "res://scenes/world/rivers";
const RAILS_SCENE_DIR: &str = "res://scenes/world/rails";
const BRIDGES_SCENE_DIR: &str = "res://scenes/world/bridges";
const DISTRICTS_SCENE_DIR: &str = "res://scenes/world/districts";

const SUPERSEDED_SCENES: &[&str] = &[
    "res://scenes/world/road_network.tscn",
    "res://scenes/world/river_network.tscn",
    "res://scenes/world/rail_network.tscn",
    "res://scenes/world/rail_stations.tscn",
    "res://scenes/world/bay_bridges.tscn",
    "res://scenes/world/megalopolis_skyline.tscn",
    "res://assets/world/textures/terrain_district_id_map.res",
    "res://assets/world/meshes/farm_silo_shed.res",
    "res://assets/world/meshes/tree_apples_cluster.res",
    "res://assets/world/meshes/cafe_umbrella_table.res",
    "res://assets/world/meshes/hay_wagon.res",
    "res://assets/world/meshes/log_pile.res",
];

const OCEAN_SCENE_PATH: &str = "res://scenes/world/ocean.tscn";
const TERRAIN_SCENE_PATH: &str = "res://scenes/world/island_terrain.tscn";
const DRESSING_SCENE_PATH: &str = "res://scenes/world/world_dressing.tscn";
const ACTIVITIES_SCENE_PATH: &str = "res://scenes/world/world_activities.tscn";
const ISLAND_WORLD_SCENE_PATH: &str = "res://scenes/world/island_world.tscn";
const MAIN_SCENE_PATH: &str = "res://scenes/main.tscn";

// Static ocean geometry covering [-6000, +6000] in X/Z around a 4800 x 3000 m inner grid.
const OCEAN_INNER_W_M: f32 = 4800.0;
const OCEAN_INNER_D_M: f32 = 3000.0;
const OCEAN_INNER_SUBDIV_W: i32 = 119; // 120 quads (40 m spacing)
const OCEAN_INNER_SUBDIV_D: i32 = 74; // 75 quads (40 m spacing)
const OCEAN_OUTER_HALF_M: f32 = 6000.0;
const OCEAN_SKIRT_SUBDIV_LONG: i32 = 15;
const OCEAN_SKIRT_SUBDIV_SHORT: i32 = 5;
const SEABED_W_M: f32 = 6000.0;
const SEABED_D_M: f32 = 4000.0;
const SEABED_Y_M: f32 = -14.5;

// Segmented bay bridge and embankment ramp constants.
const BRIDGE_MAIN_SEGS: usize = 8;
const BRIDGE_RAMP_SEGS: usize = 5;
const BRIDGE_CABLE_SEGS: usize = 24;
const BRIDGE_DECK_THICKNESS_M: f32 = 0.9;
const BRIDGE_DECK_HALF_THICK_M: f32 = BRIDGE_DECK_THICKNESS_M * 0.5;
const ROAD_SURFACE_OFFSET_M: f32 = corridor_profile(RoadCorridorKind::Highway).surface_offset_m;
const STRIPE_LIFT_M: f32 = 0.038;
const BRIDGE_CENTER_STRIPE_HALF_W_M: f32 = 0.18;
const BRIDGE_EDGE_STRIPE_HALF_W_M: f32 = 0.13;
const BRIDGE_EDGE_STRIPE_INSET_M: f32 = 1.65;
const BRIDGE_HIGHWAY_CARRIAGEWAY_HALF_W_M: f32 =
    corridor_profile(RoadCorridorKind::Highway).carriageway_half_w_m;
const BRIDGE_HIGHWAY_EDGE_STRIPE_INSET_M: f32 = 0.36;
const BRIDGE_SHOULDER_LIFT_M: f32 = 0.016;
const BRIDGE_SIDEWALK_W_M: f32 = 1.15;
const BRIDGE_SIDEWALK_H_M: f32 = 0.20;
const BRIDGE_RAIL_WIDTH_M: f32 = 0.56;
const BRIDGE_RAIL_HEIGHT_M: f32 = 1.45;
const BRIDGE_RAIL_Y_OFFSET_M: f32 = 0.72;
const BRIDGE_TRUSS_DEPTH_M: f32 = 3.2;
const BRIDGE_TRUSS_CHORD_M: f32 = 0.58;
const BRIDGE_TRUSS_STRUT_M: f32 = 0.36;
const BRIDGE_TRUSS_CYCLES_PER_BAY: usize = 4;
const BRIDGE_CABLE_RADIUS_M: f32 = 0.48;
const BRIDGE_SUSPENDER_RADIUS_M: f32 = 0.16;
const BRIDGE_TOWER_LAT_EXTRA_M: f32 = 1.85;
const BRIDGE_TOWER_HEIGHT_M: f32 = 68.0;
const BRIDGE_TOWER_SADDLE_HEIGHT_M: f32 = 56.0;
const BRIDGE_TOWER_T0: f32 = 0.28;
const BRIDGE_TOWER_T1: f32 = 0.72;
const BRIDGE_CABLE_BACKSTAY_SEGS: usize = 8;
const BRIDGE_CABLE_ANCHOR_BACK_M: f32 = 14.0;
const BRIDGE_CABLE_ANCHOR_EMBED_M: f32 = 1.4;
const BRIDGE_ANCHORAGE_WIDTH_M: f32 = 4.0;
const BRIDGE_ANCHORAGE_DEPTH_M: f32 = 7.6;
const BRIDGE_ANCHORAGE_DROP_M: f32 = 8.0;
const BRIDGE_ANCHORAGE_CAP_H_M: f32 = 0.85;
const BRIDGE_ANCHORAGE_DECK_OFFSET_M: f32 = 0.35;
const BRIDGE_ANCHORAGE_MIN_ABOVE_GROUND_M: f32 = 2.8;
const BRIDGE_ANCHORAGE_ENTRY_BELOW_TOP_M: f32 = 1.5;
const BRIDGE_ANCHORAGE_COLLAR_H_M: f32 = 1.35;
const BRIDGE_EMBANKMENT_BOTTOM_DROP_M: f32 = 5.0;
const BRIDGE_EMBANKMENT_WIDTH_MULT: f32 = 2.04;
const BRIDGE_PIER_BOTTOM_DROP_M: f32 = 8.0;
const BRIDGE_RAMP_DECK_VIS_RANGE_M: f32 = 520.0;
const BRIDGE_RAMP_SUBGIRDER_VIS_RANGE_M: f32 = 260.0;
const BRIDGE_RAMP_EMBANKMENT_VIS_RANGE_M: f32 = 480.0;
const BRIDGE_STRIPE_VIS_RANGE_M: f32 = 160.0;
const BRIDGE_RAILING_VIS_RANGE_M: f32 = 260.0;
const BRIDGE_TRUSS_VIS_RANGE_M: f32 = 680.0;
const BRIDGE_CABLE_VIS_RANGE_M: f32 = 1200.0;
const BRIDGE_SUSPENDER_VIS_RANGE_M: f32 = 520.0;

// Atmosphere and sun shadow settings authored into island_world.tscn.
const SHADOW_MAX_DISTANCE_M: f32 = 150.0;
const SHADOW_BLUR: f32 = 1.05;
const FOG_DENSITY: f32 = 0.00032;
const GLOW_INTENSITY: f32 = 0.16;
const GLOW_BLOOM: f32 = 0.015;
const GLOW_HDR_THRESHOLD: f32 = 1.65;
const GLOW_HDR_SCALE: f32 = 1.2;
const TONEMAP_EXPOSURE: f32 = 0.96;

// Skyline foundation sink verified by placement tests.
#[cfg(test)]
const SKYLINE_PODIUM_SINK_M: f32 = 8.0;

/// Ensure a `res://` directory exists on disk.
pub(crate) fn ensure_asset_dir(res_path: &str) -> Result<(), String> {
    let abs = ProjectSettings::singleton()
        .globalize_path(res_path)
        .to_string();
    std::fs::create_dir_all(&abs)
        .map_err(|e| format!("Failed to create asset directory '{res_path}' ({abs}): {e}"))
}

fn clear_files_with_ext_in_dir(abs: &std::path::Path, ext: &str, recursive: bool) -> Result<(), String> {
    let entries = std::fs::read_dir(abs)
        .map_err(|e| format!("Failed to read directory '{}': {e}", abs.display()))?;
    for entry in entries {
        let entry = entry
            .map_err(|e| format!("Failed to inspect entry in '{}': {e}", abs.display()))?;
        let path = entry.path();
        if path.is_dir() && recursive {
            clear_files_with_ext_in_dir(&path, ext, true)?;
        } else if path.is_file() && path.extension().and_then(|e| e.to_str()) == Some(ext) {
            std::fs::remove_file(&path).map_err(|e| {
                format!("Failed to delete stale file '{}': {e}", path.display())
            })?;
        }
    }
    Ok(())
}

fn clear_files_with_ext(res_path: &str, ext: &str) -> Result<(), String> {
    let abs = ProjectSettings::singleton()
        .globalize_path(res_path)
        .to_string();
    clear_files_with_ext_in_dir(std::path::Path::new(&abs), ext, false)
}

fn clear_files_with_ext_recursive(res_path: &str, ext: &str) -> Result<(), String> {
    let abs = ProjectSettings::singleton()
        .globalize_path(res_path)
        .to_string();
    clear_files_with_ext_in_dir(std::path::Path::new(&abs), ext, true)
}

fn prune_empty_subdirs_inner(abs: &std::path::Path, is_root: bool) -> Result<bool, String> {
    let entries = std::fs::read_dir(abs)
        .map_err(|e| format!("Failed to read directory '{}': {e}", abs.display()))?;
    let mut is_empty = true;
    for entry in entries {
        let entry = entry
            .map_err(|e| format!("Failed to inspect entry in '{}': {e}", abs.display()))?;
        let file_type = entry
            .file_type()
            .map_err(|e| format!("Failed to inspect type of '{}': {e}", entry.path().display()))?;
        if file_type.is_dir() {
            if !prune_empty_subdirs_inner(&entry.path(), false)? {
                is_empty = false;
            }
        } else {
            is_empty = false;
        }
    }
    if !is_root && is_empty {
        std::fs::remove_dir(abs)
            .map_err(|e| format!("Failed to remove empty directory '{}': {e}", abs.display()))?;
        return Ok(true);
    }
    Ok(is_empty)
}

/// Recursively remove empty subdirectories beneath `abs`, preserving `abs` itself.
fn prune_empty_subdirs(abs: &std::path::Path) -> Result<(), String> {
    prune_empty_subdirs_inner(abs, true)?;
    Ok(())
}

fn prune_empty_res_subdirs(res_path: &str) -> Result<(), String> {
    let abs = ProjectSettings::singleton()
        .globalize_path(res_path)
        .to_string();
    prune_empty_subdirs(std::path::Path::new(&abs))
}

fn remove_file_if_exists(res_path: &str) -> Result<(), String> {
    let abs = ProjectSettings::singleton()
        .globalize_path(res_path)
        .to_string();
    match std::fs::remove_file(&abs) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!(
            "Failed to delete superseded scene '{res_path}' ({abs}): {e}"
        )),
    }
}

fn remove_dir_all_if_exists(res_path: &str) -> Result<(), String> {
    let abs = ProjectSettings::singleton()
        .globalize_path(res_path)
        .to_string();
    match std::fs::remove_dir_all(&abs) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!(
            "Failed to remove legacy directory '{res_path}' ({abs}): {e}"
        )),
    }
}

/// Register `res` at `res_path` via `take_over_path` before saving compressed so re-bakes over an
/// already-loaded `IslandWorld` emit zero `set_path` cache collisions and packed scenes emit
/// `ExtResource` references instead of embedding inline buffers.
pub(crate) fn save_resource<T: Inherits<Resource>>(
    res: &mut Gd<T>,
    res_path: &str,
) -> Result<Gd<T>, String> {
    res.upcast_mut::<Resource>().take_over_path(res_path);
    let mut saver = ResourceSaver::singleton();
    let base = res.clone().upcast::<Resource>();
    let err = saver
        .save_ex(&base)
        .path(res_path)
        .flags(SaverFlags::COMPRESS)
        .done();
    if err != GodotError::OK {
        return Err(format!("Failed to save resource '{res_path}': {err:?}"));
    }
    Ok(res.clone())
}

fn write_text_res(res_path: &str, contents: &str) -> Result<(), String> {
    let abs = ProjectSettings::singleton()
        .globalize_path(res_path)
        .to_string();
    std::fs::write(&abs, contents)
        .map_err(|e| format!("Failed to write scene '{res_path}' ({abs}): {e}"))
}

fn to_snake_slug(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 6);
    let mut prev_underscore = true;
    let mut prev_lower_or_digit = false;
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            if ch.is_ascii_uppercase() && prev_lower_or_digit && !prev_underscore {
                out.push('_');
            }
            out.push(ch.to_ascii_lowercase());
            prev_underscore = false;
            prev_lower_or_digit = ch.is_ascii_lowercase() || ch.is_ascii_digit();
        } else if !prev_underscore {
            out.push('_');
            prev_underscore = true;
            prev_lower_or_digit = false;
        }
    }
    while out.ends_with('_') {
        out.pop();
    }
    if out.is_empty() {
        out.push_str("asset");
    }
    out
}

fn to_pascal_ident(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for token in name.split(|ch: char| !ch.is_ascii_alphanumeric()) {
        if token.is_empty() {
            continue;
        }
        let mut chars = token.chars();
        if let Some(first) = chars.next() {
            out.push(first.to_ascii_uppercase());
            out.extend(chars);
        }
    }
    if out.is_empty() {
        out.push_str("Item");
    }
    out
}

fn unique_res_path(
    res_dir: &str,
    slug_prefix: &str,
    node_name: &str,
    seen: &mut HashSet<String>,
) -> String {
    let stem = format!("{slug_prefix}_{}", to_snake_slug(node_name));
    let first = format!("{res_dir}/{stem}.res");
    if seen.insert(first.clone()) {
        return first;
    }
    let mut idx = 1usize;
    loop {
        let candidate = format!("{res_dir}/{stem}_{idx}.res");
        if seen.insert(candidate.clone()) {
            return candidate;
        }
        idx += 1;
    }
}

fn externalize_node_resources(
    node: &mut Gd<Node>,
    res_dir: &str,
    slug_prefix: &str,
    seen: &mut HashSet<String>,
    is_root: bool,
) -> Result<(), String> {
    if !is_root && !node.get_scene_file_path().is_empty() {
        return Ok(());
    }
    let node_name = node.get_name().to_string();
    if let Ok(mut mi) = node.clone().try_cast::<MeshInstance3D>() {
        if let Some(mesh) = mi.get_mesh() {
            if mesh.get_path().is_empty() {
                if let Ok(mut arr) = mesh.try_cast::<ArrayMesh>() {
                    let path = unique_res_path(res_dir, slug_prefix, &node_name, seen);
                    let saved = save_resource(&mut arr, &path)?;
                    mi.set_mesh(&saved);
                }
            }
        }
    }
    if let Ok(mut mmi) = node.clone().try_cast::<MultiMeshInstance3D>() {
        if let Some(mut mm) = mmi.get_multimesh() {
            if mm.get_path().is_empty() {
                let path = unique_res_path(res_dir, slug_prefix, &node_name, seen);
                let saved = save_resource(&mut mm, &path)?;
                mmi.set_multimesh(&saved);
            }
        }
    }
    let count = node.get_child_count();
    for i in 0..count {
        if let Some(mut child) = node.get_child(i) {
            externalize_node_resources(&mut child, res_dir, slug_prefix, seen, false)?;
        }
    }
    Ok(())
}

fn externalize_subtree_resources(
    root: &mut Gd<Node3D>,
    res_dir: &str,
    slug_prefix: &str,
) -> Result<(), String> {
    let mut seen = HashSet::new();
    let mut root_node = root.clone().upcast::<Node>();
    externalize_node_resources(&mut root_node, res_dir, slug_prefix, &mut seen, true)
}

fn add_ocean_plane(
    parent: &mut Gd<Node3D>,
    name: &str,
    size: Vector2,
    subdiv_w: i32,
    subdiv_d: i32,
    pos: Vector3,
    mat: &Gd<Material>,
) {
    let mut plane = PlaneMesh::new_gd();
    plane.set_size(size);
    plane.set_subdivide_width(subdiv_w);
    plane.set_subdivide_depth(subdiv_d);

    let mut mi = MeshInstance3D::new_alloc();
    mi.set_name(name);
    mi.set_mesh(&plane);
    mi.set_material_override(mat);
    mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    mi.set_position(pos);
    parent.add_child(&mi);
}

fn bake_ocean_scene(mats: &MaterialPalette) -> Result<(), String> {
    let mut root = Node3D::new_alloc();
    root.set_name("Ocean");
    root.set_position(Vector3::new(0.0, SEA_LEVEL, 0.0));

    let ocean_mat: Gd<Material> = mats.water_ocean.clone().upcast();
    let seabed_mat: Gd<Material> = mats.gravel_trail.clone().upcast();
    let inner_hw = OCEAN_INNER_W_M * 0.5;
    let inner_hd = OCEAN_INNER_D_M * 0.5;
    let ns_depth = OCEAN_OUTER_HALF_M - inner_hd;
    let ew_width = OCEAN_OUTER_HALF_M - inner_hw;
    let full_w = OCEAN_OUTER_HALF_M * 2.0;

    add_ocean_plane(
        &mut root,
        "OceanInner",
        Vector2::new(OCEAN_INNER_W_M, OCEAN_INNER_D_M),
        OCEAN_INNER_SUBDIV_W,
        OCEAN_INNER_SUBDIV_D,
        Vector3::ZERO,
        &ocean_mat,
    );
    add_ocean_plane(
        &mut root,
        "OceanNorth",
        Vector2::new(full_w, ns_depth),
        OCEAN_SKIRT_SUBDIV_LONG,
        OCEAN_SKIRT_SUBDIV_SHORT,
        Vector3::new(0.0, 0.0, -(inner_hd + ns_depth * 0.5)),
        &ocean_mat,
    );
    add_ocean_plane(
        &mut root,
        "OceanSouth",
        Vector2::new(full_w, ns_depth),
        OCEAN_SKIRT_SUBDIV_LONG,
        OCEAN_SKIRT_SUBDIV_SHORT,
        Vector3::new(0.0, 0.0, inner_hd + ns_depth * 0.5),
        &ocean_mat,
    );
    add_ocean_plane(
        &mut root,
        "OceanWest",
        Vector2::new(ew_width, OCEAN_INNER_D_M),
        OCEAN_SKIRT_SUBDIV_SHORT,
        OCEAN_SKIRT_SUBDIV_SHORT,
        Vector3::new(-(inner_hw + ew_width * 0.5), 0.0, 0.0),
        &ocean_mat,
    );
    add_ocean_plane(
        &mut root,
        "OceanEast",
        Vector2::new(ew_width, OCEAN_INNER_D_M),
        OCEAN_SKIRT_SUBDIV_SHORT,
        OCEAN_SKIRT_SUBDIV_SHORT,
        Vector3::new(inner_hw + ew_width * 0.5, 0.0, 0.0),
        &ocean_mat,
    );
    add_ocean_plane(
        &mut root,
        "SeabedPlane",
        Vector2::new(SEABED_W_M, SEABED_D_M),
        1,
        1,
        Vector3::new(0.0, SEABED_Y_M, 0.0),
        &seabed_mat,
    );

    let res = save_packed_scene(&mut root, OCEAN_SCENE_PATH).map(|_| ());
    root.free();
    res
}

fn bake_terrain_scene(map: &IslandMap, mats: &MaterialPalette) -> Result<usize, String> {
    let tiles = build_static_terrain_tiles(map);
    let tile_count = tiles.len();
    let step_m = STATIC_TILE_SIZE_M / STATIC_TILE_RES as f32;
    let dim = (STATIC_TILE_RES + 1) as i32;

    let mut root = Node3D::new_alloc();
    root.set_name("IslandTerrain");

    for tile in &tiles {
        let mut tile_node = Node3D::new_alloc();
        tile_node.set_name(&format!("Tile_{}_{}", tile.tx, tile.tz));
        tile_node.set_position(Vector3::new(tile.center_x, 0.0, tile.center_z));

        let mut mesh = upload_terrain_mesh(&tile.mesh, tile.center_x, tile.center_z);
        let mesh_path = format!("{TERRAIN_ASSETS_DIR}/tile_{}_{}_mesh.res", tile.tx, tile.tz);
        let saved_mesh = save_resource(&mut mesh, &mesh_path)?;

        let mut mi = MeshInstance3D::new_alloc();
        mi.set_name("TerrainMesh");
        mi.set_mesh(&saved_mesh);
        mi.set_material_override(&mats.terrain);
        mi.set_cast_shadows_setting(ShadowCastingSetting::ON);
        tile_node.add_child(&mi);

        let mut hm = HeightMapShape3D::new_gd();
        hm.set_map_width(dim);
        hm.set_map_depth(dim);
        hm.set_map_data(&PackedFloat32Array::from(tile.mesh.heights.as_slice()));
        let hm_path = format!("{TERRAIN_ASSETS_DIR}/tile_{}_{}_hm.res", tile.tx, tile.tz);
        let saved_hm = save_resource(&mut hm, &hm_path)?;

        let mut cs = CollisionShape3D::new_alloc();
        cs.set_name("TerrainShape");
        cs.set_shape(&saved_hm);
        cs.set_position(Vector3::ZERO);
        cs.set_scale(Vector3::new(step_m, 1.0, step_m));

        let mut body = StaticBody3D::new_alloc();
        body.set_name("TerrainBody");
        body.add_child(&cs);
        tile_node.add_child(&body);

        root.add_child(&tile_node);
    }

    let res = save_packed_scene(&mut root, TERRAIN_SCENE_PATH).map(|_| ());
    root.free();
    res?;
    Ok(tile_count)
}

struct PlacedNetworkScene {
    node_name: String,
    ext_id: String,
    scene_path: String,
    pos: Vector3,
}

fn bake_network_object_list(
    objects: Vec<BakedNetworkObject>,
    scene_dir: &str,
    assets_root: &str,
    ext_prefix: &str,
) -> Result<Vec<PlacedNetworkScene>, String> {
    let mut placed = Vec::with_capacity(objects.len());
    let mut seen_slugs = HashSet::new();
    let mut seen_names = HashSet::new();
    for mut obj in objects {
        if !seen_slugs.insert(obj.slug.clone()) {
            obj.root.free();
            return Err(format!("Duplicate network scene slug '{}'", obj.slug));
        }
        if !seen_names.insert(obj.node_name.clone()) {
            obj.root.free();
            return Err(format!("Duplicate network node name '{}'", obj.node_name));
        }
        let pos = obj.root.get_position();
        obj.root.set_position(Vector3::ZERO);
        let obj_assets_dir = format!("{assets_root}/{}", obj.slug);
        if let Err(err) = ensure_asset_dir(&obj_assets_dir) {
            obj.root.free();
            return Err(err);
        }
        let scene_path = format!("{scene_dir}/{}.tscn", obj.slug);
        let res = externalize_subtree_resources(&mut obj.root, &obj_assets_dir, &obj.slug)
            .and_then(|()| save_packed_scene(&mut obj.root, &scene_path).map(|_| ()));
        obj.root.free();
        res?;
        placed.push(PlacedNetworkScene {
            node_name: obj.node_name,
            ext_id: format!("{ext_prefix}_{}", obj.slug),
            scene_path,
            pos,
        });
    }
    Ok(placed)
}

fn bake_road_objects(
    map: &IslandMap,
    mats: &MaterialPalette,
    bollard_scene: &Gd<PackedScene>,
) -> Result<Vec<PlacedNetworkScene>, String> {
    let objects = build_road_network_objects(map, mats, bollard_scene)?;
    bake_network_object_list(objects, ROADS_SCENE_DIR, ROADS_ASSETS_DIR, "road")
}

fn bake_river_objects(
    map: &IslandMap,
    mats: &MaterialPalette,
) -> Result<Vec<PlacedNetworkScene>, String> {
    let objects = build_river_network_objects(map, mats);
    bake_network_object_list(objects, RIVERS_SCENE_DIR, RIVERS_ASSETS_DIR, "river")
}

fn bake_rail_objects(
    map: &IslandMap,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
    crossing_scene: &Gd<PackedScene>,
) -> Result<Vec<PlacedNetworkScene>, String> {
    let objects = build_rail_loop_objects(map, mats, mesh_cache, crossing_scene)?;
    bake_network_object_list(objects, RAILS_SCENE_DIR, RAILS_ASSETS_DIR, "rail")
}

/// Compute YXZ Euler rotation aligning a cylinder's local `+Y` axis along `dir`.
fn align_y_to_dir(dir: Vector3) -> Vector3 {
    let horiz = dir.x.hypot(dir.z);
    let yaw = dir.x.atan2(dir.z);
    let pitch = horiz.atan2(dir.y);
    Vector3::new(pitch, yaw, 0.0)
}

#[allow(clippy::too_many_arguments)]
fn add_span_warren_truss(
    bay: &mut Gd<Node3D>,
    name: &str,
    lat_x: f32,
    bay_len: f32,
    bridge_red_mat: &Gd<Material>,
) {
    let mut truss = Node3D::new_alloc();
    truss.set_name(name);
    let top_y = -BRIDGE_DECK_THICKNESS_M - BRIDGE_TRUSS_CHORD_M * 0.35;
    let bot_y = top_y - BRIDGE_TRUSS_DEPTH_M;
    add_box_part(
        &mut truss,
        "TopChord",
        Vector3::new(lat_x, top_y, 0.0),
        Vector3::new(BRIDGE_TRUSS_CHORD_M, BRIDGE_TRUSS_CHORD_M, bay_len),
        Vector3::ZERO,
        bridge_red_mat,
        false,
        false,
        BRIDGE_TRUSS_VIS_RANGE_M,
    );
    add_box_part(
        &mut truss,
        "BotChord",
        Vector3::new(lat_x, bot_y, 0.0),
        Vector3::new(BRIDGE_TRUSS_CHORD_M, BRIDGE_TRUSS_CHORD_M, bay_len),
        Vector3::ZERO,
        bridge_red_mat,
        false,
        false,
        BRIDGE_TRUSS_VIS_RANGE_M,
    );

    let diag_count = BRIDGE_TRUSS_CYCLES_PER_BAY * 2;
    let step_z = bay_len / diag_count as f32;
    let start_z = -bay_len * 0.5;
    let dy = top_y - bot_y;
    let diag_len = step_z.hypot(dy) + 0.12;
    for d in 0..diag_count {
        let z0 = start_z + d as f32 * step_z;
        let z1 = z0 + step_z;
        let (y0, y1) = if d % 2 == 0 {
            (bot_y, top_y)
        } else {
            (top_y, bot_y)
        };
        let pitch = -((y1 - y0).atan2(step_z));
        add_box_part(
            &mut truss,
            &format!("Diag_{:02}", d + 1),
            Vector3::new(lat_x, (y0 + y1) * 0.5, (z0 + z1) * 0.5),
            Vector3::new(BRIDGE_TRUSS_STRUT_M, BRIDGE_TRUSS_STRUT_M, diag_len),
            Vector3::new(pitch, 0.0, 0.0),
            bridge_red_mat,
            false,
            false,
            BRIDGE_TRUSS_VIS_RANGE_M,
        );
    }
    bay.add_child(&truss);
}

#[allow(clippy::too_many_arguments)]
fn add_rounded_pier_pedestal(
    parent: &mut Gd<Node3D>,
    name: &str,
    pos_xz: Vector3,
    top_y: f32,
    bot_y: f32,
    shaft_radius: f32,
    stone_mat: &Gd<Material>,
) {
    let mut ped = Node3D::new_alloc();
    ped.set_name(name);
    ped.set_position(Vector3::new(pos_xz.x, 0.0, pos_xz.z));

    let shaft_h = (top_y - bot_y).max(1.0);
    builders::add_cyl_part(
        &mut ped,
        "Shaft",
        Vector3::new(0.0, bot_y + shaft_h * 0.5, 0.0),
        shaft_radius * 0.94,
        shaft_radius * 1.04,
        shaft_h,
        16,
        Vector3::ZERO,
        stone_mat,
        true,
        true,
        0.0,
    );
    // Wide stepped water-level collar catching pale-aqua shoreline foam rings.
    let water_collar_top = (SEA_LEVEL + 2.2).min(top_y - 0.5);
    let water_collar_bot = (SEA_LEVEL - 2.4).max(bot_y);
    let water_collar_h = (water_collar_top - water_collar_bot).max(1.8);
    builders::add_cyl_part(
        &mut ped,
        "WaterCollar",
        Vector3::new(0.0, water_collar_bot + water_collar_h * 0.5, 0.0),
        shaft_radius + 1.55,
        shaft_radius + 1.85,
        water_collar_h,
        16,
        Vector3::ZERO,
        stone_mat,
        true,
        true,
        0.0,
    );
    builders::add_cyl_part(
        &mut ped,
        "CapCollar",
        Vector3::new(0.0, top_y - 0.45, 0.0),
        shaft_radius + 0.65,
        shaft_radius + 0.45,
        1.1,
        16,
        Vector3::ZERO,
        stone_mat,
        true,
        false,
        0.0,
    );
    parent.add_child(&ped);
}

#[allow(clippy::too_many_arguments)]
fn add_bridge_span_pier(
    parent: &mut Gd<Node3D>,
    name: &str,
    pos_xz: Vector3,
    yaw: f32,
    pier_w: f32,
    pier_top: f32,
    pier_bot: f32,
    stone_mat: &Gd<Material>,
) {
    let mut pier = Node3D::new_alloc();
    pier.set_name(name);
    pier.set_position(Vector3::new(pos_xz.x, 0.0, pos_xz.z));
    pier.set_rotation(Vector3::new(0.0, yaw, 0.0));

    let pier_h = (pier_top - pier_bot).max(1.0);
    add_box_part(
        &mut pier,
        "Shaft",
        Vector3::new(0.0, pier_bot + pier_h * 0.5, 0.0),
        Vector3::new(pier_w, pier_h, 4.0),
        Vector3::ZERO,
        stone_mat,
        true,
        true,
        0.0,
    );
    // Rounded pier ends for smooth matte-clay silhouette matching Image 4.
    for (end_name, side) in [("EndLeft", -1.0_f32), ("EndRight", 1.0_f32)] {
        builders::add_cyl_part(
            &mut pier,
            end_name,
            Vector3::new(side * pier_w * 0.5, pier_bot + pier_h * 0.5, 0.0),
            2.0,
            2.15,
            pier_h,
            12,
            Vector3::ZERO,
            stone_mat,
            true,
            false,
            0.0,
        );
    }
    // Stepped water-level plinth collar catching foam rings.
    let collar_top = (SEA_LEVEL + 2.1).min(pier_top - 0.6);
    let collar_bot = (SEA_LEVEL - 2.2).max(pier_bot);
    let collar_h = (collar_top - collar_bot).max(1.8);
    add_box_part(
        &mut pier,
        "WaterCollar",
        Vector3::new(0.0, collar_bot + collar_h * 0.5, 0.0),
        Vector3::new(pier_w + 2.2, collar_h, 5.8),
        Vector3::ZERO,
        stone_mat,
        true,
        true,
        0.0,
    );
    for (end_name, side) in [("WaterEndLeft", -1.0_f32), ("WaterEndRight", 1.0_f32)] {
        builders::add_cyl_part(
            &mut pier,
            end_name,
            Vector3::new(side * (pier_w + 2.2) * 0.5, collar_bot + collar_h * 0.5, 0.0),
            2.9,
            3.1,
            collar_h,
            12,
            Vector3::ZERO,
            stone_mat,
            true,
            false,
            0.0,
        );
    }
    // Beveled cap beam supporting deck girders cleanly.
    add_box_part(
        &mut pier,
        "CapBeam",
        Vector3::new(0.0, pier_top - 0.65, 0.0),
        Vector3::new(pier_w + 1.4, 1.3, 4.9),
        Vector3::ZERO,
        stone_mat,
        true,
        false,
        0.0,
    );
    parent.add_child(&pier);
}

/// Lateral cross-section stations (`[-hw, -s2, -s1, -road_hw, 0, +road_hw, +s1, +s2, +hw]`) for a bay bridge approach knot.
pub const BRIDGE_APPROACH_COLS: usize = 9;

const BRIDGE_APPROACH_HWY_SNAP_M: f32 = 4.0;
const BRIDGE_APPROACH_SEC_URBAN_LIFT_M: f32 = 0.003;
const BRIDGE_APPROACH_UV_TILE_M: f32 = 8.0;
const BRIDGE_EMBANKMENT_DECK_CLEAR_M: f32 = 0.02;
const BRIDGE_SUBGIRDER_TOP_TUCK_M: f32 = 0.02;
const BRIDGE_SUBGIRDER_DROP_M: f32 = 0.55;

/// Exact cross-section heights and summary `(center_y, roll_rad)` at one bay bridge approach knot.
///
/// With `yaw = atan2(deck_x - touch_x, deck_z - touch_z)`, local `+Z` points toward `deck_xz`
/// and local `+X = (cos(yaw), 0, -sin(yaw))` points to the driver's left. Positive `roll_rad`
/// lifts the local `+X` edge (`+spec.half_width`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BayBridgeApproachKnot {
    /// Lateral offsets in meters from centerline along `local +X`.
    pub lats_m: [f32; BRIDGE_APPROACH_COLS],
    /// Exact deck top elevations in meters matching each lateral offset in `lats_m`.
    pub tops_m: [f32; BRIDGE_APPROACH_COLS],
    /// Centerline deck top elevation (`tops_m[BRIDGE_APPROACH_COLS / 2]`).
    pub center_y: f32,
    /// Overall cross-slope roll (`atan2(tops_m[last] - tops_m[0], 2 * hw)`), `0.0` at main span.
    pub roll_rad: f32,
}

impl BayBridgeApproachKnot {
    /// Piecewise-linearly interpolated deck top elevation at lateral offset `lat_m` along `local +X`.
    pub fn top_at_lat(&self, lat_m: f32) -> f32 {
        if lat_m <= self.lats_m[0] {
            return self.tops_m[0];
        }
        let last = BRIDGE_APPROACH_COLS - 1;
        if lat_m >= self.lats_m[last] {
            return self.tops_m[last];
        }
        for i in 0..last {
            let l0 = self.lats_m[i];
            let l1 = self.lats_m[i + 1];
            if lat_m <= l1 {
                let t = (lat_m - l0) / (l1 - l0).max(1e-4);
                return lerp(self.tops_m[i], self.tops_m[i + 1], t);
            }
        }
        self.tops_m[last]
    }
}

fn point_to_polyline_min_dist(pts: &[[f32; 2]], p: [f32; 2]) -> f32 {
    let mut best_sq = f32::INFINITY;
    for w in pts.windows(2) {
        let abx = w[1][0] - w[0][0];
        let abz = w[1][1] - w[0][1];
        let len_sq = abx * abx + abz * abz;
        let t = if len_sq > 1e-6 {
            (((p[0] - w[0][0]) * abx + (p[1] - w[0][1]) * abz) / len_sq).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let dx = p[0] - (w[0][0] + abx * t);
        let dz = p[1] - (w[0][1] + abz * t);
        best_sq = best_sq.min(dx * dx + dz * dz);
    }
    best_sq.sqrt()
}

#[inline]
fn is_highway_bay_bridge(map: &IslandMap, touch_xz: [f32; 2]) -> bool {
    point_to_polyline_min_dist(&map.highway, touch_xz) <= BRIDGE_APPROACH_HWY_SNAP_M
}

#[inline]
fn bridge_edge_stripe_lat(spec: &BridgeSpec, is_highway: bool) -> f32 {
    if is_highway {
        BRIDGE_HIGHWAY_CARRIAGEWAY_HALF_W_M - BRIDGE_HIGHWAY_EDGE_STRIPE_INSET_M
    } else {
        (spec.half_width - BRIDGE_EDGE_STRIPE_INSET_M).max(1.0)
    }
}

#[inline]
fn bridge_shoulder_outer_lat(spec: &BridgeSpec) -> f32 {
    spec.half_width - BRIDGE_SIDEWALK_W_M
}

fn shoulder_lats(knot: &BayBridgeApproachKnot, inner: f32, outer: f32) -> Vec<f32> {
    let mut lats = Vec::with_capacity(BRIDGE_APPROACH_COLS);
    lats.push(inner);
    for &lat in &knot.lats_m {
        if lat > inner + 1e-4 && lat < outer - 1e-4 {
            lats.push(lat);
        }
    }
    lats.push(outer);
    lats
}

fn approach_road_profile(map: &IslandMap, touch_xz: [f32; 2], spec: &BridgeSpec) -> (f32, f32) {
    let is_highway = is_highway_bay_bridge(map, touch_xz);
    let prof = if is_highway {
        corridor_profile(RoadCorridorKind::Highway)
    } else {
        corridor_profile(RoadCorridorKind::SecondaryUrban)
    };
    let lift_extra = if is_highway {
        0.0
    } else {
        BRIDGE_APPROACH_SEC_URBAN_LIFT_M
    };
    let road_hw = prof.asphalt_half_w_m().min((spec.half_width - 0.5).max(1.0));
    (road_hw, prof.surface_offset_m + lift_extra)
}

#[inline]
fn sample_bank_y(map: &IslandMap, x: f32, z: f32) -> f32 {
    sample_terrain_mesh_y(map, x, z).max(map.height(x, z))
}

/// Compute the canonical rolled/lofted cross-section profile across `[-half_width, -s2, -s1, -road_hw, 0, +road_hw, +s1, +s2, +half_width]`
/// for one end of a bay bridge.
///
/// At `s = 0` (`touch_xz`), every station matches the approaching road surface exactly (zero
/// vertical step on either lane or shoulder). Across `s = 1..BRIDGE_RAMP_SEGS`, each station ramps
/// smoothly to the flat main span height `spec.deck_height + BRIDGE_DECK_HALF_THICK_M` (`roll_rad = 0.0`)
/// while clearing bank terrain and midpoint crests across the entire deck width.
pub fn bay_bridge_approach_profile(
    map: &IslandMap,
    touch_xz: [f32; 2],
    deck_xz: [f32; 2],
    spec: &BridgeSpec,
) -> [BayBridgeApproachKnot; BRIDGE_RAMP_SEGS + 1] {
    let (road_hw, road_offset_m) = approach_road_profile(map, touch_xz, spec);
    let shoulder_w = spec.half_width - road_hw;
    let s1 = road_hw + shoulder_w / 3.0;
    let s2 = road_hw + shoulder_w * (2.0 / 3.0);
    let lats_m = [
        -spec.half_width,
        -s2,
        -s1,
        -road_hw,
        0.0,
        road_hw,
        s1,
        s2,
        spec.half_width,
    ];
    let top_end = spec.deck_height + BRIDGE_DECK_HALF_THICK_M;
    let app_yaw = (deck_xz[0] - touch_xz[0]).atan2(deck_xz[1] - touch_xz[1]);
    let app_rx = app_yaw.cos();
    let app_rz = -app_yaw.sin();

    let mut cols = [[0.0_f32; BRIDGE_APPROACH_COLS]; BRIDGE_RAMP_SEGS + 1];
    // s = 0 matches rendered road surface across every lateral station (no uphill flattening step).
    for (j, &lat) in lats_m.iter().enumerate() {
        let px = touch_xz[0] + app_rx * lat;
        let pz = touch_xz[1] + app_rz * lat;
        cols[0][j] = sample_terrain_mesh_y(map, px, pz).max(SEA_LEVEL + 0.5) + road_offset_m;
    }

    // s = 1..=BRIDGE_RAMP_SEGS smoothly interpolates to flat main span with bank clearance.
    for s in 1..=BRIDGE_RAMP_SEGS {
        let t = s as f32 / BRIDGE_RAMP_SEGS as f32;
        let ease = smoothstep(0.0, 1.0, t);
        let x = lerp(touch_xz[0], deck_xz[0], t);
        let z = lerp(touch_xz[1], deck_xz[1], t);
        for (j, &lat) in lats_m.iter().enumerate() {
            let mut h = lerp(cols[0][j], top_end, ease);
            if s < BRIDGE_RAMP_SEGS {
                let bank = sample_bank_y(map, x + app_rx * lat, z + app_rz * lat);
                h = h.max(bank + ROAD_SURFACE_OFFSET_M + 0.05);
            }
            cols[s][j] = h;
        }
        // Check lateral midpoints between stations so convex ground never pokes inside a strip.
        if s < BRIDGE_RAMP_SEGS {
            for j in 0..(BRIDGE_APPROACH_COLS - 1) {
                let lm = 0.5 * (lats_m[j] + lats_m[j + 1]);
                let bank = sample_bank_y(map, x + app_rx * lm, z + app_rz * lm);
                let need = bank + ROAD_SURFACE_OFFSET_M + 0.05;
                let chord = 0.5 * (cols[s][j] + cols[s][j + 1]);
                if need > chord {
                    let lift = need - chord;
                    cols[s][j] += lift;
                    cols[s][j + 1] += lift;
                }
            }
        }
    }

    // Lift interior knots when a longitudinal midpoint crest pokes above the segment chord.
    for s in 0..BRIDGE_RAMP_SEGS {
        let tm = (s as f32 + 0.5) / BRIDGE_RAMP_SEGS as f32;
        let xm = lerp(touch_xz[0], deck_xz[0], tm);
        let zm = lerp(touch_xz[1], deck_xz[1], tm);
        for (j, &lat) in lats_m.iter().enumerate() {
            let bank = sample_bank_y(map, xm + app_rx * lat, zm + app_rz * lat);
            let need = bank + ROAD_SURFACE_OFFSET_M + 0.05;
            let chord = 0.5 * (cols[s][j] + cols[s + 1][j]);
            if need > chord {
                let lift = need - chord;
                if s > 0 {
                    cols[s][j] += lift;
                }
                if s + 1 < BRIDGE_RAMP_SEGS {
                    cols[s + 1][j] += lift;
                }
            }
        }
    }

    let last = BRIDGE_APPROACH_COLS - 1;
    let span_w = (spec.half_width * 2.0).max(0.1);
    std::array::from_fn(|s| {
        let tops_m = cols[s];
        BayBridgeApproachKnot {
            lats_m,
            tops_m,
            center_y: tops_m[BRIDGE_APPROACH_COLS / 2],
            roll_rad: (tops_m[last] - tops_m[0]).atan2(span_w),
        }
    })
}

/// Compute the canonical approach ramp centerline deck top elevations for one end of a bay bridge.
/// Prefer [`bay_bridge_approach_profile`] for full lateral cross-slope checks.
pub fn bay_bridge_approach_tops(
    map: &IslandMap,
    touch_xz: [f32; 2],
    deck_xz: [f32; 2],
    spec: &BridgeSpec,
) -> [f32; BRIDGE_RAMP_SEGS + 1] {
    bay_bridge_approach_profile(map, touch_xz, deck_xz, spec).map(|k| k.center_y)
}

#[inline]
fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[inline]
fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
fn normalize3(v: [f32; 3]) -> Option<[f32; 3]> {
    let len_sq = dot3(v, v);
    if len_sq <= 1e-10 {
        return None;
    }
    let inv = len_sq.sqrt().recip();
    Some([v[0] * inv, v[1] * inv, v[2] * inv])
}

/// Push a CW front-facing quad (`dot((p1 - p0) x (p2 - p0), normal) < 0`) matching `MeshBuffer`.
pub(crate) fn push_cw_quad(
    buf: &mut MeshBuffer,
    p0: [f32; 3],
    mut p1: [f32; 3],
    p2: [f32; 3],
    mut p3: [f32; 3],
    uv0: [f32; 2],
    mut uv1: [f32; 2],
    uv2: [f32; 2],
    mut uv3: [f32; 2],
    outward_hint: [f32; 3],
) {
    let raw_cross = cross3(sub3(p1, p0), sub3(p2, p0));
    let Some(unit_cross) = normalize3(raw_cross) else {
        return;
    };
    let normal = if dot3(unit_cross, outward_hint) > 0.0 {
        std::mem::swap(&mut p1, &mut p3);
        std::mem::swap(&mut uv1, &mut uv3);
        unit_cross
    } else {
        [-unit_cross[0], -unit_cross[1], -unit_cross[2]]
    };
    let base = buf.positions.len() as i32;
    buf.positions.extend_from_slice(&[p0, p1, p2, p3]);
    buf.normals.extend_from_slice(&[normal; 4]);
    buf.uvs.extend_from_slice(&[uv0, uv1, uv2, uv3]);
    buf.indices
        .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
}

#[inline]
fn world_xz_uv(p: [f32; 3]) -> [f32; 2] {
    [
        p[0] / BRIDGE_APPROACH_UV_TILE_M,
        p[2] / BRIDGE_APPROACH_UV_TILE_M,
    ]
}

/// Loft a watertight CW prism between two aligned cross-section polylines (`back` at `s0`, `front` at `s1`).
fn push_lofted_prism(
    buf: &mut MeshBuffer,
    back_top: &[[f32; 3]],
    front_top: &[[f32; 3]],
    back_bot: &[[f32; 3]],
    front_bot: &[[f32; 3]],
    right_hint: [f32; 3],
    fwd_hint: [f32; 3],
) {
    let cols = back_top.len();
    debug_assert!(cols >= 2 && front_top.len() == cols && back_bot.len() == cols && front_bot.len() == cols);
    let left_hint = [-right_hint[0], -right_hint[1], -right_hint[2]];
    let back_hint = [-fwd_hint[0], -fwd_hint[1], -fwd_hint[2]];

    for i in 0..(cols - 1) {
        let bt0 = back_top[i];
        let bt1 = back_top[i + 1];
        let ft0 = front_top[i];
        let ft1 = front_top[i + 1];
        let bb0 = back_bot[i];
        let bb1 = back_bot[i + 1];
        let fb0 = front_bot[i];
        let fb1 = front_bot[i + 1];

        push_cw_quad(
            buf,
            bt0,
            ft0,
            ft1,
            bt1,
            world_xz_uv(bt0),
            world_xz_uv(ft0),
            world_xz_uv(ft1),
            world_xz_uv(bt1),
            [0.0, 1.0, 0.0],
        );
        push_cw_quad(
            buf,
            bb0,
            bb1,
            fb1,
            fb0,
            world_xz_uv(bb0),
            world_xz_uv(bb1),
            world_xz_uv(fb1),
            world_xz_uv(fb0),
            [0.0, -1.0, 0.0],
        );
        push_cw_quad(
            buf,
            bt0,
            bt1,
            bb1,
            bb0,
            [i as f32, bt0[1] / BRIDGE_APPROACH_UV_TILE_M],
            [(i + 1) as f32, bt1[1] / BRIDGE_APPROACH_UV_TILE_M],
            [(i + 1) as f32, bb1[1] / BRIDGE_APPROACH_UV_TILE_M],
            [i as f32, bb0[1] / BRIDGE_APPROACH_UV_TILE_M],
            back_hint,
        );
        push_cw_quad(
            buf,
            ft0,
            fb0,
            fb1,
            ft1,
            [i as f32, ft0[1] / BRIDGE_APPROACH_UV_TILE_M],
            [i as f32, fb0[1] / BRIDGE_APPROACH_UV_TILE_M],
            [(i + 1) as f32, fb1[1] / BRIDGE_APPROACH_UV_TILE_M],
            [(i + 1) as f32, ft1[1] / BRIDGE_APPROACH_UV_TILE_M],
            fwd_hint,
        );
    }

    let last = cols - 1;
    let seg_len = (front_top[0][0] - back_top[0][0])
        .hypot(front_top[0][2] - back_top[0][2])
        .max(0.1)
        / BRIDGE_APPROACH_UV_TILE_M;
    // Station 0 is `-half_width` (local -X -> left_hint); station `last` is `+half_width` (local +X -> right_hint).
    push_cw_quad(
        buf,
        back_top[0],
        back_bot[0],
        front_bot[0],
        front_top[0],
        [0.0, back_top[0][1] / BRIDGE_APPROACH_UV_TILE_M],
        [0.0, back_bot[0][1] / BRIDGE_APPROACH_UV_TILE_M],
        [seg_len, front_bot[0][1] / BRIDGE_APPROACH_UV_TILE_M],
        [seg_len, front_top[0][1] / BRIDGE_APPROACH_UV_TILE_M],
        left_hint,
    );
    push_cw_quad(
        buf,
        back_top[last],
        front_top[last],
        front_bot[last],
        back_bot[last],
        [0.0, back_top[last][1] / BRIDGE_APPROACH_UV_TILE_M],
        [seg_len, front_top[last][1] / BRIDGE_APPROACH_UV_TILE_M],
        [seg_len, front_bot[last][1] / BRIDGE_APPROACH_UV_TILE_M],
        [0.0, back_bot[last][1] / BRIDGE_APPROACH_UV_TILE_M],
        right_hint,
    );
}

fn push_lofted_ribbon(
    buf: &mut MeshBuffer,
    back_pts: &[[f32; 3]],
    front_pts: &[[f32; 3]],
) {
    for i in 0..(back_pts.len() - 1) {
        push_cw_quad(
            buf,
            back_pts[i],
            front_pts[i],
            front_pts[i + 1],
            back_pts[i + 1],
            world_xz_uv(back_pts[i]),
            world_xz_uv(front_pts[i]),
            world_xz_uv(front_pts[i + 1]),
            world_xz_uv(back_pts[i + 1]),
            [0.0, 1.0, 0.0],
        );
    }
}

struct ApproachSectionBuffers {
    deck: MeshBuffer,
    sub_girder: MeshBuffer,
    embankment: MeshBuffer,
    left_curb: MeshBuffer,
    right_curb: MeshBuffer,
    left_rail: MeshBuffer,
    right_rail: MeshBuffer,
    edge_left: MeshBuffer,
    edge_right: MeshBuffer,
    shoulder_left: MeshBuffer,
    shoulder_right: MeshBuffer,
    center_stripe: MeshBuffer,
}

fn build_approach_section_buffers(
    map: &IslandMap,
    mid_xz: [f32; 2],
    touch_xz: [f32; 2],
    deck_xz: [f32; 2],
    spec: &BridgeSpec,
    k0: &BayBridgeApproachKnot,
    k1: &BayBridgeApproachKnot,
    s: usize,
) -> ApproachSectionBuffers {
    let t0 = s as f32 / BRIDGE_RAMP_SEGS as f32;
    let t1 = (s + 1) as f32 / BRIDGE_RAMP_SEGS as f32;
    let x0 = lerp(touch_xz[0], deck_xz[0], t0);
    let z0 = lerp(touch_xz[1], deck_xz[1], t0);
    let x1 = lerp(touch_xz[0], deck_xz[0], t1);
    let z1 = lerp(touch_xz[1], deck_xz[1], t1);
    let app_yaw = (deck_xz[0] - touch_xz[0]).atan2(deck_xz[1] - touch_xz[1]);
    let fwd_xz = [app_yaw.sin(), app_yaw.cos()];
    let rx = app_yaw.cos();
    let rz = -app_yaw.sin();
    let right_hint = [rx, 0.0, rz];
    let fwd_hint = [fwd_xz[0], 0.0, fwd_xz[1]];

    let pt = |base_x: f32, base_z: f32, lat: f32, y: f32| {
        [base_x + rx * lat - mid_xz[0], y, base_z + rz * lat - mid_xz[1]]
    };
    let strip_pts = |k: &BayBridgeApproachKnot, bx: f32, bz: f32, lat_a: f32, lat_b: f32, dy: f32| {
        [
            pt(bx, bz, lat_a, k.top_at_lat(lat_a) + dy),
            pt(bx, bz, lat_b, k.top_at_lat(lat_b) + dy),
        ]
    };

    // 1. Lofted road deck matching all lateral stations across [s, s+1].
    let mut deck = MeshBuffer::new();
    let bt: Vec<[f32; 3]> = (0..BRIDGE_APPROACH_COLS)
        .map(|j| pt(x0, z0, k0.lats_m[j], k0.tops_m[j]))
        .collect();
    let ft: Vec<[f32; 3]> = (0..BRIDGE_APPROACH_COLS)
        .map(|j| pt(x1, z1, k1.lats_m[j], k1.tops_m[j]))
        .collect();
    let bb: Vec<[f32; 3]> = (0..BRIDGE_APPROACH_COLS)
        .map(|j| pt(x0, z0, k0.lats_m[j], k0.tops_m[j] - BRIDGE_DECK_THICKNESS_M))
        .collect();
    let fb: Vec<[f32; 3]> = (0..BRIDGE_APPROACH_COLS)
        .map(|j| pt(x1, z1, k1.lats_m[j], k1.tops_m[j] - BRIDGE_DECK_THICKNESS_M))
        .collect();
    push_lofted_prism(&mut deck, &bt, &ft, &bb, &fb, right_hint, fwd_hint);

    // 2. SubGirder collar tucked strictly inside the deck width and underside.
    let mut sub_girder = MeshBuffer::new();
    let sg_hw = (spec.half_width - 0.04).max(1.0);
    let sg_top_dy = -BRIDGE_DECK_THICKNESS_M + BRIDGE_SUBGIRDER_TOP_TUCK_M;
    let sg_bot_dy = -BRIDGE_DECK_THICKNESS_M - BRIDGE_SUBGIRDER_DROP_M;
    push_lofted_prism(
        &mut sub_girder,
        &strip_pts(k0, x0, z0, -sg_hw, sg_hw, sg_top_dy),
        &strip_pts(k1, x1, z1, -sg_hw, sg_hw, sg_top_dy),
        &strip_pts(k0, x0, z0, -sg_hw, sg_hw, sg_bot_dy),
        &strip_pts(k1, x1, z1, -sg_hw, sg_hw, sg_bot_dy),
        right_hint,
        fwd_hint,
    );

    // 3. Plumb EmbankmentWall kept strictly below the rolled deck underside on both sides,
    //    densely sampled and rooted below both local terrain and seabed so no gap opens at shorelines.
    let mut embankment = MeshBuffer::new();
    let emb_hw = spec.half_width * BRIDGE_EMBANKMENT_WIDTH_MULT * 0.5;
    let mut min_g = SEA_LEVEL;
    for long_u in [0.0_f32, 0.5, 1.0] {
        let bx = lerp(x0, x1, long_u);
        let bz = lerp(z0, z1, long_u);
        for lat_i in -2..=2 {
            let lat = (lat_i as f32 * 0.5) * emb_hw;
            let px = bx + rx * lat;
            let pz = bz + rz * lat;
            min_g = min_g.min(sample_terrain_mesh_y(map, px, pz)).min(map.height(px, pz));
        }
    }
    let wall_top_dy = -BRIDGE_DECK_THICKNESS_M - BRIDGE_EMBANKMENT_DECK_CLEAR_M;
    let raw_bot = min_g - BRIDGE_EMBANKMENT_BOTTOM_DROP_M;
    let emb_bt = [
        pt(x0, z0, -emb_hw, k0.tops_m[0] + wall_top_dy),
        pt(x0, z0, emb_hw, k0.tops_m[BRIDGE_APPROACH_COLS - 1] + wall_top_dy),
    ];
    let emb_ft = [
        pt(x1, z1, -emb_hw, k1.tops_m[0] + wall_top_dy),
        pt(x1, z1, emb_hw, k1.tops_m[BRIDGE_APPROACH_COLS - 1] + wall_top_dy),
    ];
    let emb_bb = [
        pt(x0, z0, -emb_hw, raw_bot.min(emb_bt[0][1] - 1.0)),
        pt(x0, z0, emb_hw, raw_bot.min(emb_bt[1][1] - 1.0)),
    ];
    let emb_fb = [
        pt(x1, z1, -emb_hw, raw_bot.min(emb_ft[0][1] - 1.0)),
        pt(x1, z1, emb_hw, raw_bot.min(emb_ft[1][1] - 1.0)),
    ];
    push_lofted_prism(
        &mut embankment,
        &emb_bt,
        &emb_ft,
        &emb_bb,
        &emb_fb,
        right_hint,
        fwd_hint,
    );

    // 4. Sidewalk curbs, parapets, and edge lines following exact deck cross-slope.
    let build_side = |lat_a: f32, lat_b: f32, bot_dy: f32, top_dy: f32| {
        let mut buf = MeshBuffer::new();
        push_lofted_prism(
            &mut buf,
            &strip_pts(k0, x0, z0, lat_a, lat_b, top_dy),
            &strip_pts(k1, x1, z1, lat_a, lat_b, top_dy),
            &strip_pts(k0, x0, z0, lat_a, lat_b, bot_dy),
            &strip_pts(k1, x1, z1, lat_a, lat_b, bot_dy),
            right_hint,
            fwd_hint,
        );
        buf
    };
    let build_ribbon = |lats: &[f32], u0: f32, u1: f32, lift: f32| {
        let mut buf = MeshBuffer::new();
        let bx = lerp(x0, x1, u0);
        let bz = lerp(z0, z1, u0);
        let fx = lerp(x0, x1, u1);
        let fz = lerp(z0, z1, u1);
        let b_pts: Vec<[f32; 3]> = lats
            .iter()
            .map(|&lat| pt(bx, bz, lat, lerp(k0.top_at_lat(lat), k1.top_at_lat(lat), u0) + lift))
            .collect();
        let f_pts: Vec<[f32; 3]> = lats
            .iter()
            .map(|&lat| pt(fx, fz, lat, lerp(k0.top_at_lat(lat), k1.top_at_lat(lat), u1) + lift))
            .collect();
        push_lofted_ribbon(&mut buf, &b_pts, &f_pts);
        buf
    };

    let is_highway = is_highway_bay_bridge(map, touch_xz);
    let rail_lat = spec.half_width - 0.35;
    let rail_half_w = BRIDGE_RAIL_WIDTH_M * 0.5;
    let rail_top_dy = BRIDGE_RAIL_Y_OFFSET_M + BRIDGE_RAIL_HEIGHT_M * 0.5;
    let edge_lat = bridge_edge_stripe_lat(spec, is_highway);
    let stripe_lift = STRIPE_LIFT_M + 0.02;

    // Local +X = driver's left (`+side`), local -X = driver's right (`-side`).
    let left_curb = build_side(spec.half_width - BRIDGE_SIDEWALK_W_M, spec.half_width, -0.02, BRIDGE_SIDEWALK_H_M);
    let right_curb = build_side(-spec.half_width, -spec.half_width + BRIDGE_SIDEWALK_W_M, -0.02, BRIDGE_SIDEWALK_H_M);
    let left_rail = build_side(rail_lat - rail_half_w, rail_lat + rail_half_w, BRIDGE_SIDEWALK_H_M - 0.02, rail_top_dy);
    let right_rail = build_side(-rail_lat - rail_half_w, -rail_lat + rail_half_w, BRIDGE_SIDEWALK_H_M - 0.02, rail_top_dy);
    let edge_left = build_ribbon(
        &[edge_lat - BRIDGE_EDGE_STRIPE_HALF_W_M, edge_lat + BRIDGE_EDGE_STRIPE_HALF_W_M],
        0.0,
        1.0,
        stripe_lift,
    );
    let edge_right = build_ribbon(
        &[-edge_lat - BRIDGE_EDGE_STRIPE_HALF_W_M, -edge_lat + BRIDGE_EDGE_STRIPE_HALF_W_M],
        0.0,
        1.0,
        stripe_lift,
    );
    let shoulder_outer = bridge_shoulder_outer_lat(spec);
    let (shoulder_left, shoulder_right) = if is_highway && shoulder_outer > BRIDGE_HIGHWAY_CARRIAGEWAY_HALF_W_M {
        let left_lats = shoulder_lats(k0, BRIDGE_HIGHWAY_CARRIAGEWAY_HALF_W_M, shoulder_outer);
        let right_lats = shoulder_lats(k0, -shoulder_outer, -BRIDGE_HIGHWAY_CARRIAGEWAY_HALF_W_M);
        (
            build_ribbon(&left_lats, 0.0, 1.0, BRIDGE_SHOULDER_LIFT_M),
            build_ribbon(&right_lats, 0.0, 1.0, BRIDGE_SHOULDER_LIFT_M),
        )
    } else {
        (MeshBuffer::new(), MeshBuffer::new())
    };
    let center_stripe = if s % 2 == 0 {
        build_ribbon(
            &[-BRIDGE_CENTER_STRIPE_HALF_W_M, BRIDGE_CENTER_STRIPE_HALF_W_M],
            0.14,
            0.86,
            stripe_lift,
        )
    } else {
        MeshBuffer::new()
    };

    ApproachSectionBuffers {
        deck,
        sub_girder,
        embankment,
        left_curb,
        right_curb,
        left_rail,
        right_rail,
        edge_left,
        edge_right,
        shoulder_left,
        shoulder_right,
        center_stripe,
    }
}

fn buffer_to_concave_shape(buf: &MeshBuffer) -> Gd<ConcavePolygonShape3D> {
    let mut faces = PackedVector3Array::new();
    for tri in buf.indices.chunks_exact(3) {
        for &idx in tri {
            let p = buf.positions[idx as usize];
            faces.push(Vector3::new(p[0], p[1], p[2]));
        }
    }
    let mut shape = ConcavePolygonShape3D::new_gd();
    shape.set_faces(&faces);
    shape
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn attach_mesh_buffer_part(
    parent: &mut Gd<Node3D>,
    name: &str,
    mut buf: MeshBuffer,
    mat: &Gd<Material>,
    cast_shadow: bool,
    collide: bool,
    vis_range_end_m: f32,
) {
    if buf.is_empty() {
        return;
    }
    let center = buf.recenter_to_origin();
    let pos = Vector3::new(center[0], center[1], center[2]);
    let mesh: Gd<Mesh> = buf.to_array_mesh().upcast();

    let mut mi = MeshInstance3D::new_alloc();
    mi.set_name(if collide { "Mesh" } else { name });
    mi.set_mesh(&mesh);
    mi.set_material_override(mat);
    if !cast_shadow {
        mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    }
    if vis_range_end_m > 0.0 {
        mi.set_visibility_range_end(vis_range_end_m);
    }

    if collide {
        let mut body = StaticBody3D::new_alloc();
        body.set_name(name);
        body.set_position(pos);
        body.set_meta("_edit_group_", &true.to_variant());
        body.add_child(&mi);
        let mut cs = CollisionShape3D::new_alloc();
        cs.set_name("Collision");
        cs.set_shape(&buffer_to_concave_shape(&buf));
        body.add_child(&cs);
        parent.add_child(&body);
    } else {
        mi.set_position(pos);
        parent.add_child(&mi);
    }
}

#[allow(clippy::too_many_arguments)]
fn attach_bridge_approach(
    bridge_node: &mut Gd<Node3D>,
    node_name: &str,
    map: &IslandMap,
    mid_xz: [f32; 2],
    touch_xz: [f32; 2],
    deck_xz: [f32; 2],
    spec: &BridgeSpec,
    asphalt_mat: &Gd<Material>,
    highway_orange_mat: &Gd<Material>,
    stone_mat: &Gd<Material>,
    sidewalk_mat: &Gd<Material>,
    rail_mat: &Gd<Material>,
    yellow_mat: &Gd<Material>,
    white_mat: &Gd<Material>,
) {
    let profile = bay_bridge_approach_profile(map, touch_xz, deck_xz, spec);

    let mut approach = Node3D::new_alloc();
    approach.set_name(node_name);

    for s in 0..BRIDGE_RAMP_SEGS {
        let bufs = build_approach_section_buffers(
            map,
            mid_xz,
            touch_xz,
            deck_xz,
            spec,
            &profile[s],
            &profile[s + 1],
            s,
        );
        let mut ramp = Node3D::new_alloc();
        ramp.set_name(&format!("RampSection_{:02}", s + 1));

        attach_mesh_buffer_part(
            &mut ramp,
            "Deck",
            bufs.deck,
            asphalt_mat,
            true,
            true,
            BRIDGE_RAMP_DECK_VIS_RANGE_M,
        );
        attach_mesh_buffer_part(
            &mut ramp,
            "SubGirder",
            bufs.sub_girder,
            stone_mat,
            false,
            false,
            BRIDGE_RAMP_SUBGIRDER_VIS_RANGE_M,
        );
        attach_mesh_buffer_part(
            &mut ramp,
            "EmbankmentWall",
            bufs.embankment,
            stone_mat,
            true,
            true,
            BRIDGE_RAMP_EMBANKMENT_VIS_RANGE_M,
        );
        attach_mesh_buffer_part(
            &mut ramp,
            "LeftCurb",
            bufs.left_curb,
            sidewalk_mat,
            false,
            true,
            BRIDGE_RAMP_DECK_VIS_RANGE_M,
        );
        attach_mesh_buffer_part(
            &mut ramp,
            "RightCurb",
            bufs.right_curb,
            sidewalk_mat,
            false,
            true,
            BRIDGE_RAMP_DECK_VIS_RANGE_M,
        );
        attach_mesh_buffer_part(
            &mut ramp,
            "LeftRailing",
            bufs.left_rail,
            rail_mat,
            false,
            true,
            BRIDGE_RAILING_VIS_RANGE_M,
        );
        attach_mesh_buffer_part(
            &mut ramp,
            "RightRailing",
            bufs.right_rail,
            rail_mat,
            false,
            true,
            BRIDGE_RAILING_VIS_RANGE_M,
        );
        attach_mesh_buffer_part(
            &mut ramp,
            "OrangeShoulderLeft",
            bufs.shoulder_left,
            highway_orange_mat,
            false,
            false,
            BRIDGE_RAMP_DECK_VIS_RANGE_M,
        );
        attach_mesh_buffer_part(
            &mut ramp,
            "OrangeShoulderRight",
            bufs.shoulder_right,
            highway_orange_mat,
            false,
            false,
            BRIDGE_RAMP_DECK_VIS_RANGE_M,
        );
        attach_mesh_buffer_part(
            &mut ramp,
            "EdgeLineLeft",
            bufs.edge_left,
            white_mat,
            false,
            false,
            BRIDGE_STRIPE_VIS_RANGE_M,
        );
        attach_mesh_buffer_part(
            &mut ramp,
            "EdgeLineRight",
            bufs.edge_right,
            white_mat,
            false,
            false,
            BRIDGE_STRIPE_VIS_RANGE_M,
        );
        attach_mesh_buffer_part(
            &mut ramp,
            "CenterStripe",
            bufs.center_stripe,
            yellow_mat,
            false,
            false,
            BRIDGE_STRIPE_VIS_RANGE_M,
        );

        approach.add_child(&ramp);
    }

    bridge_node.add_child(&approach);
}

fn attach_suspension_towers_and_cables(
    bridge_node: &mut Gd<Node3D>,
    map: &IslandMap,
    mid_xz: [f32; 2],
    spec: &BridgeSpec,
    yaw: f32,
    bridge_red_mat: &Gd<Material>,
    stone_mat: &Gd<Material>,
) {
    let sx = spec.start[0];
    let sz = spec.start[1];
    let dir_x = spec.end[0] - sx;
    let dir_z = spec.end[1] - sz;
    let rx = (yaw + FRAC_PI_2).sin();
    let rz = (yaw + FRAC_PI_2).cos();
    let tower_lat = spec.half_width + BRIDGE_TOWER_LAT_EXTRA_M;
    let tower_h = BRIDGE_TOWER_HEIGHT_M;
    let yaw_rot = Vector3::new(0.0, yaw, 0.0);

    for (tower_name, t) in [("WestTower", BRIDGE_TOWER_T0), ("EastTower", BRIDGE_TOWER_T1)] {
        let tx = sx + dir_x * t;
        let tz = sz + dir_z * t;
        let deck_y = IslandMap::bridge_deck_y(spec, t);
        let mut tower_node = Node3D::new_alloc();
        tower_node.set_name(tower_name);
        tower_node.set_position(Vector3::new(tx - mid_xz[0], 0.0, tz - mid_xz[1]));

        let base_top_y = SEA_LEVEL + 6.5;
        let pylon_bot_y = base_top_y - 0.8;
        let pylon_top_y = deck_y + tower_h - 6.0;
        let total_pylon_h = (pylon_top_y - pylon_bot_y).max(20.0);
        let lower_h = total_pylon_h * 0.44;
        let mid_h = total_pylon_h * 0.34;
        let upper_h = total_pylon_h * 0.22;

        for (pylon_name, side) in [("LeftPylon", -1.0_f32), ("RightPylon", 1.0_f32)] {
            let px = rx * side * tower_lat;
            let pz = rz * side * tower_lat;
            let ped_bot = map.height(tx + px, tz + pz).min(SEA_LEVEL) - BRIDGE_PIER_BOTTOM_DROP_M;
            add_rounded_pier_pedestal(
                &mut tower_node,
                &format!("{pylon_name}Pedestal"),
                Vector3::new(px, 0.0, pz),
                base_top_y,
                ped_bot,
                3.65,
                stone_mat,
            );

            // Stepped chunky terracotta-red pylon tiers with beveled collar bands + tapered finial.
            let y1 = pylon_bot_y + lower_h * 0.5;
            add_box_part(
                &mut tower_node,
                &format!("{pylon_name}Lower"),
                Vector3::new(px, y1, pz),
                Vector3::new(4.4, lower_h, 4.9),
                yaw_rot,
                bridge_red_mat,
                true,
                true,
                0.0,
            );
            add_box_part(
                &mut tower_node,
                &format!("{pylon_name}BaseCollar"),
                Vector3::new(px, pylon_bot_y + 0.9, pz),
                Vector3::new(5.1, 1.8, 5.6),
                yaw_rot,
                bridge_red_mat,
                true,
                false,
                0.0,
            );
            let collar1_y = pylon_bot_y + lower_h;
            add_box_part(
                &mut tower_node,
                &format!("{pylon_name}MidCollar"),
                Vector3::new(px, collar1_y, pz),
                Vector3::new(4.75, 1.6, 5.25),
                yaw_rot,
                bridge_red_mat,
                true,
                false,
                0.0,
            );
            let y2 = collar1_y + mid_h * 0.5;
            add_box_part(
                &mut tower_node,
                &format!("{pylon_name}Mid"),
                Vector3::new(px, y2, pz),
                Vector3::new(3.85, mid_h, 4.35),
                yaw_rot,
                bridge_red_mat,
                true,
                true,
                0.0,
            );
            let collar2_y = collar1_y + mid_h;
            add_box_part(
                &mut tower_node,
                &format!("{pylon_name}UpperCollar"),
                Vector3::new(px, collar2_y, pz),
                Vector3::new(4.2, 1.4, 4.7),
                yaw_rot,
                bridge_red_mat,
                true,
                false,
                0.0,
            );
            let y3 = collar2_y + upper_h * 0.5;
            add_box_part(
                &mut tower_node,
                &format!("{pylon_name}Upper"),
                Vector3::new(px, y3, pz),
                Vector3::new(3.35, upper_h, 3.85),
                yaw_rot,
                bridge_red_mat,
                true,
                true,
                0.0,
            );
            add_box_part(
                &mut tower_node,
                &format!("{pylon_name}CrownCap"),
                Vector3::new(px, pylon_top_y + 0.5, pz),
                Vector3::new(4.1, 1.35, 4.6),
                yaw_rot,
                bridge_red_mat,
                true,
                false,
                0.0,
            );
            builders::add_cyl_part(
                &mut tower_node,
                &format!("{pylon_name}Finial"),
                Vector3::new(px, pylon_top_y + 3.2, pz),
                0.45,
                1.35,
                4.2,
                10,
                Vector3::ZERO,
                bridge_red_mat,
                true,
                false,
                0.0,
            );
        }

        // Low water-level concrete tie beam uniting the twin tower pedestals.
        add_box_part(
            &mut tower_node,
            "PedestalTie",
            Vector3::new(0.0, SEA_LEVEL + 0.9, 0.0),
            Vector3::new(tower_lat * 1.9, 4.6, 3.8),
            yaw_rot,
            stone_mat,
            true,
            false,
            0.0,
        );

        // Three sculpted cross-beams with beveled top/bottom flange collars.
        for (bi, (by, h_beam, d_beam)) in [
            (20.0_f32, 3.4_f32, 3.1_f32),
            (39.0_f32, 3.2_f32, 2.9_f32),
            (54.5_f32, 3.8_f32, 3.2_f32),
        ]
        .into_iter()
        .enumerate()
        {
            add_box_part(
                &mut tower_node,
                &format!("CrossBeam_{:02}", bi + 1),
                Vector3::new(0.0, deck_y + by, 0.0),
                Vector3::new(tower_lat * 2.08, h_beam, d_beam),
                yaw_rot,
                bridge_red_mat,
                true,
                false,
                0.0,
            );
            add_box_part(
                &mut tower_node,
                &format!("CrossBeamTopCap_{:02}", bi + 1),
                Vector3::new(0.0, deck_y + by + h_beam * 0.5 + 0.35, 0.0),
                Vector3::new(tower_lat * 2.0, 0.72, d_beam + 0.75),
                yaw_rot,
                bridge_red_mat,
                false,
                false,
                0.0,
            );
            add_box_part(
                &mut tower_node,
                &format!("CrossBeamBotCap_{:02}", bi + 1),
                Vector3::new(0.0, deck_y + by - h_beam * 0.5 - 0.35, 0.0),
                Vector3::new(tower_lat * 2.0, 0.72, d_beam + 0.75),
                yaw_rot,
                bridge_red_mat,
                false,
                false,
                0.0,
            );
        }
        bridge_node.add_child(&tower_node);
    }

    // Continuous catenary main cables touching each tower saddle smoothly and sweeping into
    // grounded concrete/stone shore anchorage blocks beyond both bridge abutments.
    let anchor_h = BRIDGE_RAIL_Y_OFFSET_M + 1.4;
    let mid_sag_h = 13.5_f32;
    let saddle_h = BRIDGE_TOWER_SADDLE_HEIGHT_M;
    let cable_y = |s: f32| -> f32 {
        let base = IslandMap::bridge_deck_y(spec, s);
        if s < BRIDGE_TOWER_T0 {
            let u = ((BRIDGE_TOWER_T0 - s) / BRIDGE_TOWER_T0).clamp(0.0, 1.0);
            base + anchor_h + (saddle_h - anchor_h) * (1.0 - u).powf(1.55)
        } else if s > BRIDGE_TOWER_T1 {
            let u = ((s - BRIDGE_TOWER_T1) / (1.0 - BRIDGE_TOWER_T1)).clamp(0.0, 1.0);
            base + anchor_h + (saddle_h - anchor_h) * (1.0 - u).powf(1.55)
        } else {
            let half_span = (BRIDGE_TOWER_T1 - BRIDGE_TOWER_T0) * 0.5;
            let u = (s - 0.5) / half_span;
            base + mid_sag_h + u * u * (saddle_h - mid_sag_h)
        }
    };

    let anchorages = suspension_cable_anchorage_layout(map, spec);
    for anc in &anchorages {
        let mut anc_node = Node3D::new_alloc();
        anc_node.set_name(&format!("{}{}Anchorage", anc.end_label, anc.side_label));
        anc_node.set_position(Vector3::new(
            anc.center_xz[0] - mid_xz[0],
            0.0,
            anc.center_xz[1] - mid_xz[1],
        ));
        let body_h = (anc.top_y - anc.bot_y).max(2.0);
        add_box_part(
            &mut anc_node,
            "Pier",
            Vector3::new(0.0, anc.bot_y + body_h * 0.5, 0.0),
            Vector3::new(BRIDGE_ANCHORAGE_WIDTH_M, body_h, BRIDGE_ANCHORAGE_DEPTH_M),
            yaw_rot,
            stone_mat,
            true,
            true,
            0.0,
        );
        // Wide stepped footing collar grounded into terrain/seabed.
        let footing_top = anc.ground_y.max(SEA_LEVEL + 0.8) + 0.9;
        let footing_h = (footing_top - anc.bot_y).max(2.2);
        add_box_part(
            &mut anc_node,
            "Footing",
            Vector3::new(0.0, anc.bot_y + footing_h * 0.5, 0.0),
            Vector3::new(
                BRIDGE_ANCHORAGE_WIDTH_M + 1.0,
                footing_h,
                BRIDGE_ANCHORAGE_DEPTH_M + 1.0,
            ),
            yaw_rot,
            stone_mat,
            true,
            true,
            0.0,
        );
        // Beveled masonry crown cap crowning the anchorage block.
        add_box_part(
            &mut anc_node,
            "CapLower",
            Vector3::new(0.0, anc.top_y + BRIDGE_ANCHORAGE_CAP_H_M * 0.3, 0.0),
            Vector3::new(
                BRIDGE_ANCHORAGE_WIDTH_M + 0.55,
                BRIDGE_ANCHORAGE_CAP_H_M * 0.6,
                BRIDGE_ANCHORAGE_DEPTH_M + 0.55,
            ),
            yaw_rot,
            stone_mat,
            true,
            true,
            0.0,
        );
        add_box_part(
            &mut anc_node,
            "CapTop",
            Vector3::new(0.0, anc.top_y + BRIDGE_ANCHORAGE_CAP_H_M * 0.85, 0.0),
            Vector3::new(
                BRIDGE_ANCHORAGE_WIDTH_M + 0.15,
                BRIDGE_ANCHORAGE_CAP_H_M * 0.5,
                BRIDGE_ANCHORAGE_DEPTH_M + 0.15,
            ),
            yaw_rot,
            stone_mat,
            true,
            false,
            0.0,
        );
        // Terracotta-red cable saddle collar framing where the main cable enters the pier face.
        let face_local = Vector3::new(
            anc.face_xz[0] - anc.center_xz[0],
            anc.entry_y,
            anc.face_xz[1] - anc.center_xz[1],
        );
        add_box_part(
            &mut anc_node,
            "CableSaddleCollar",
            face_local,
            Vector3::new(
                BRIDGE_CABLE_RADIUS_M * 3.4,
                BRIDGE_ANCHORAGE_COLLAR_H_M,
                1.05,
            ),
            yaw_rot,
            bridge_red_mat,
            true,
            true,
            BRIDGE_CABLE_VIS_RANGE_M,
        );
        bridge_node.add_child(&anc_node);
    }

    for (cable_name, side) in [("LeftCable", -1.0_f32), ("RightCable", 1.0_f32)] {
        let mut cable_node = Node3D::new_alloc();
        cable_node.set_name(cable_name);
        for i in 0..BRIDGE_CABLE_SEGS {
            let s0 = i as f32 / BRIDGE_CABLE_SEGS as f32;
            let s1 = (i + 1) as f32 / BRIDGE_CABLE_SEGS as f32;
            let p0 = Vector3::new(
                sx + dir_x * s0 + rx * side * tower_lat - mid_xz[0],
                cable_y(s0),
                sz + dir_z * s0 + rz * side * tower_lat - mid_xz[1],
            );
            let p1 = Vector3::new(
                sx + dir_x * s1 + rx * side * tower_lat - mid_xz[0],
                cable_y(s1),
                sz + dir_z * s1 + rz * side * tower_lat - mid_xz[1],
            );
            let diff = p1 - p0;
            let clen = diff.length();
            if clen > 0.05 {
                builders::add_cyl_part(
                    &mut cable_node,
                    &format!("CableSeg_{:02}", i + 1),
                    (p0 + p1) * 0.5,
                    BRIDGE_CABLE_RADIUS_M,
                    BRIDGE_CABLE_RADIUS_M,
                    clen + 0.35,
                    8,
                    align_y_to_dir(diff),
                    bridge_red_mat,
                    false,
                    false,
                    BRIDGE_CABLE_VIS_RANGE_M,
                );
            }

            // Vertical suspender rods linking main cable straight down to bridge rail edge.
            if i > 0
                && (s0 - BRIDGE_TOWER_T0).abs() > 0.025
                && (s0 - BRIDGE_TOWER_T1).abs() > 0.025
            {
                let rail_y = IslandMap::bridge_deck_y(spec, s0) - 0.45;
                let top_y = cable_y(s0);
                let rod_h = top_y - rail_y;
                if rod_h > 1.0 {
                    builders::add_cyl_part(
                        &mut cable_node,
                        &format!("Suspender_{:02}", i),
                        Vector3::new(p0.x, rail_y + rod_h * 0.5, p0.z),
                        BRIDGE_SUSPENDER_RADIUS_M,
                        BRIDGE_SUSPENDER_RADIUS_M,
                        rod_h,
                        6,
                        Vector3::ZERO,
                        bridge_red_mat,
                        false,
                        false,
                        BRIDGE_SUSPENDER_VIS_RANGE_M,
                    );
                }
            }
        }

        // Extend both backstays continuously from deck ends down into the concrete shore anchorages.
        for anc in anchorages.iter().filter(|a| (a.side - side).abs() < 0.01) {
            let s_end = if anc.is_start_end { 0.0 } else { 1.0 };
            let p_start = Vector3::new(
                sx + dir_x * s_end + rx * side * tower_lat - mid_xz[0],
                cable_y(s_end),
                sz + dir_z * s_end + rz * side * tower_lat - mid_xz[1],
            );
            let p_embed = Vector3::new(
                anc.embed_xz[0] - mid_xz[0],
                anc.entry_y,
                anc.embed_xz[1] - mid_xz[1],
            );
            for bi in 0..BRIDGE_CABLE_BACKSTAY_SEGS {
                let u0 = bi as f32 / BRIDGE_CABLE_BACKSTAY_SEGS as f32;
                let u1 = (bi + 1) as f32 / BRIDGE_CABLE_BACKSTAY_SEGS as f32;
                let b0 = p_start.lerp(p_embed, u0);
                let b1 = p_start.lerp(p_embed, u1);
                let diff = b1 - b0;
                let clen = diff.length();
                if clen > 0.05 {
                    builders::add_cyl_part(
                        &mut cable_node,
                        &format!("{}Backstay_{:02}", anc.end_label, bi + 1),
                        (b0 + b1) * 0.5,
                        BRIDGE_CABLE_RADIUS_M,
                        BRIDGE_CABLE_RADIUS_M,
                        clen + 0.35,
                        8,
                        align_y_to_dir(diff),
                        bridge_red_mat,
                        false,
                        false,
                        BRIDGE_CABLE_VIS_RANGE_M,
                    );
                }
            }
        }
        bridge_node.add_child(&cable_node);
    }
}

/// Pure-Rust geometric descriptor for one suspension bridge concrete cable anchorage pier.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SuspensionAnchorageLayout {
    pub end_label: &'static str,
    pub side_label: &'static str,
    pub is_start_end: bool,
    pub side: f32,
    pub center_xz: [f32; 2],
    pub face_xz: [f32; 2],
    pub embed_xz: [f32; 2],
    pub ground_y: f32,
    pub top_y: f32,
    pub bot_y: f32,
    pub entry_y: f32,
}

/// Compute grounded masonry anchorage layouts for all 4 main-cable ends on a suspension bridge.
pub fn suspension_cable_anchorage_layout(
    map: &IslandMap,
    spec: &BridgeSpec,
) -> Vec<SuspensionAnchorageLayout> {
    let u = bridge_unit_dir(spec);
    let rx = -u[1];
    let rz = u[0];
    let tower_lat = spec.half_width + BRIDGE_TOWER_LAT_EXTRA_M;
    let (start_touch, end_touch) = bridge_touchdown_points(spec);
    let approach_t = (crate::world::map::networks::BRIDGE_APPROACH_LEN_M
        - BRIDGE_CABLE_ANCHOR_BACK_M)
        / crate::world::map::networks::BRIDGE_APPROACH_LEN_M;
    let deck_sample_idx = (approach_t * BRIDGE_RAMP_SEGS as f32)
        .round()
        .clamp(0.0, BRIDGE_RAMP_SEGS as f32) as usize;

    let mut out = Vec::with_capacity(4);
    for (end_label, is_start_end, origin, touch, out_sign) in [
        ("West", true, spec.start, start_touch, -1.0_f32),
        ("East", false, spec.end, end_touch, 1.0_f32),
    ] {
        let out_x = u[0] * out_sign;
        let out_z = u[1] * out_sign;
        let profile = bay_bridge_approach_profile(map, touch, origin, spec);
        let deck_y_at_anchor = profile[deck_sample_idx].center_y;

        let cx = origin[0] + out_x * BRIDGE_CABLE_ANCHOR_BACK_M;
        let cz = origin[1] + out_z * BRIDGE_CABLE_ANCHOR_BACK_M;
        let g_l = map.height(cx - rx * tower_lat, cz - rz * tower_lat);
        let g_r = map.height(cx + rx * tower_lat, cz + rz * tower_lat);
        let max_g = g_l.max(g_r);
        let min_g = g_l.min(g_r);
        let top_y = (deck_y_at_anchor - BRIDGE_ANCHORAGE_DECK_OFFSET_M)
            .max(max_g + BRIDGE_ANCHORAGE_MIN_ABOVE_GROUND_M);
        let entry_y = top_y - BRIDGE_ANCHORAGE_ENTRY_BELOW_TOP_M;
        let bot_y = min_g.min(SEA_LEVEL) - BRIDGE_ANCHORAGE_DROP_M;
        let front_off = BRIDGE_ANCHORAGE_DEPTH_M * 0.5;

        for (side_label, side, ground_y) in [("Left", -1.0_f32, g_l), ("Right", 1.0_f32, g_r)] {
            let ax = cx + rx * side * tower_lat;
            let az = cz + rz * side * tower_lat;
            out.push(SuspensionAnchorageLayout {
                end_label,
                side_label,
                is_start_end,
                side,
                center_xz: [ax, az],
                face_xz: [ax - out_x * front_off, az - out_z * front_off],
                embed_xz: [
                    ax - out_x * (front_off - BRIDGE_CABLE_ANCHOR_EMBED_M),
                    az - out_z * (front_off - BRIDGE_CABLE_ANCHOR_EMBED_M),
                ],
                ground_y,
                top_y,
                bot_y,
                entry_y,
            });
        }
    }
    out
}

/// Canonical world-space placement elevation (meters) for a hero landmark.
///
/// `CoveredBridge` spans the carved `river_main` channel bed, so it uses its dry bank pad height
/// rather than the submerged riverbed height at its center.
pub fn landmark_placement_y(map: &IslandMap, id: LandmarkId) -> f32 {
    match id {
        LandmarkId::CoveredBridge => map.landmark_pad_heights[id as usize],
        _ => {
            let spec = id.spec();
            map.height(spec.x, spec.z)
        }
    }
}

fn build_bridge_node(
    map: &IslandMap,
    node_name: &str,
    mid_xz: [f32; 2],
    spec: &BridgeSpec,
    mats: &MaterialPalette,
) -> Gd<Node3D> {
    let sx = spec.start[0];
    let sz = spec.start[1];
    let ex = spec.end[0];
    let ez = spec.end[1];
    let end_yaw = (ex - sx).atan2(ez - sz);

    let asphalt_mat = mat_ref(mats, MaterialKey::Asphalt);
    let highway_orange_mat = mat_ref(mats, MaterialKey::HighwayOrange);
    let stone_mat = mat_ref(mats, MaterialKey::Stone);
    let sidewalk_mat = mat_ref(mats, MaterialKey::Sidewalk);
    let bridge_red_mat = mat_ref(mats, MaterialKey::BridgeRed);
    let yellow_mat = mat_ref(mats, MaterialKey::RoadStripeYellow);
    let white_mat = mat_ref(mats, MaterialKey::RoadEdgeWhite);
    let rail_mat = if spec.has_suspension_towers {
        bridge_red_mat.clone()
    } else {
        stone_mat.clone()
    };

    let (start_touch, end_touch) = bridge_touchdown_points(spec);
    let is_highway = is_highway_bay_bridge(map, start_touch) || is_highway_bay_bridge(map, end_touch);

    let mut bridge_node = Node3D::new_alloc();
    bridge_node.set_name(node_name);

    let deck_w = spec.half_width * 2.0;
    let edge_lat = bridge_edge_stripe_lat(spec, is_highway);
    let shoulder_outer = bridge_shoulder_outer_lat(spec);
    let sidewalk_lat = spec.half_width - BRIDGE_SIDEWALK_W_M * 0.5;
    let rail_lat = spec.half_width - 0.35;
    let truss_lat = spec.half_width - 0.48;
    let mut pier_idx = 0usize;

    let mut main_span = Node3D::new_alloc();
    main_span.set_name("MainSpan");

    for i in 0..BRIDGE_MAIN_SEGS {
        let t0 = i as f32 / BRIDGE_MAIN_SEGS as f32;
        let t1 = (i + 1) as f32 / BRIDGE_MAIN_SEGS as f32;
        let tm = (t0 + t1) * 0.5;
        let x0 = lerp(sx, ex, t0);
        let z0 = lerp(sz, ez, t0);
        let x1 = lerp(sx, ex, t1);
        let z1 = lerp(sz, ez, t1);
        let y0 = IslandMap::bridge_deck_y(spec, t0);
        let y1 = IslandMap::bridge_deck_y(spec, t1);
        let ym = (y0 + y1) * 0.5;
        let horiz = (x1 - x0).hypot(z1 - z0);
        let len = horiz + 0.6;
        let yaw = (x1 - x0).atan2(z1 - z0);
        let pitch = -((y1 - y0).atan2(len.max(0.1)));
        let local_cx = (x0 + x1) * 0.5 - mid_xz[0];
        let local_cz = (z0 + z1) * 0.5 - mid_xz[1];

        let mut bay = Node3D::new_alloc();
        bay.set_name(&format!("SpanBay_{:02}", i + 1));
        bay.set_position(Vector3::new(
            local_cx,
            ym + BRIDGE_DECK_HALF_THICK_M,
            local_cz,
        ));
        bay.set_rotation(Vector3::new(pitch, yaw, 0.0));

        add_box_part(
            &mut bay,
            "Deck",
            Vector3::new(0.0, -BRIDGE_DECK_HALF_THICK_M, 0.0),
            Vector3::new(deck_w, BRIDGE_DECK_THICKNESS_M, len),
            Vector3::ZERO,
            &asphalt_mat,
            true,
            true,
            0.0,
        );
        for (side, curb_name, rail_name, shoulder_name, edge_name, truss_name) in [
            (-1.0_f32, "LeftCurb", "LeftRailing", "OrangeShoulderLeft", "EdgeLineLeft", "LeftTruss"),
            (1.0_f32, "RightCurb", "RightRailing", "OrangeShoulderRight", "EdgeLineRight", "RightTruss"),
        ] {
            add_box_part(
                &mut bay,
                curb_name,
                Vector3::new(side * sidewalk_lat, BRIDGE_SIDEWALK_H_M * 0.5, 0.0),
                Vector3::new(BRIDGE_SIDEWALK_W_M, BRIDGE_SIDEWALK_H_M, len),
                Vector3::ZERO,
                &sidewalk_mat,
                false,
                true,
                0.0,
            );
            add_box_part(
                &mut bay,
                rail_name,
                Vector3::new(side * rail_lat, BRIDGE_RAIL_Y_OFFSET_M, 0.0),
                Vector3::new(BRIDGE_RAIL_WIDTH_M, BRIDGE_RAIL_HEIGHT_M, len),
                Vector3::ZERO,
                &rail_mat,
                false,
                true,
                BRIDGE_RAILING_VIS_RANGE_M,
            );
            if is_highway && shoulder_outer > BRIDGE_HIGHWAY_CARRIAGEWAY_HALF_W_M {
                let shoulder_w = shoulder_outer - BRIDGE_HIGHWAY_CARRIAGEWAY_HALF_W_M;
                let shoulder_lat = BRIDGE_HIGHWAY_CARRIAGEWAY_HALF_W_M + shoulder_w * 0.5;
                add_box_part(
                    &mut bay,
                    shoulder_name,
                    Vector3::new(side * shoulder_lat, BRIDGE_SHOULDER_LIFT_M * 0.5, 0.0),
                    Vector3::new(shoulder_w, BRIDGE_SHOULDER_LIFT_M, len),
                    Vector3::ZERO,
                    &highway_orange_mat,
                    false,
                    false,
                    0.0,
                );
            }
            add_box_part(
                &mut bay,
                edge_name,
                Vector3::new(side * edge_lat, STRIPE_LIFT_M, 0.0),
                Vector3::new(BRIDGE_EDGE_STRIPE_HALF_W_M * 2.0, 0.04, len),
                Vector3::ZERO,
                &white_mat,
                false,
                false,
                BRIDGE_STRIPE_VIS_RANGE_M,
            );
            if spec.has_suspension_towers {
                add_span_warren_truss(&mut bay, truss_name, side * truss_lat, len, &bridge_red_mat);
            }
        }
        if i % 2 == 0 {
            add_box_part(
                &mut bay,
                "CenterStripe",
                Vector3::new(0.0, STRIPE_LIFT_M, 0.0),
                Vector3::new(BRIDGE_CENTER_STRIPE_HALF_W_M * 2.0, 0.04, len * 0.72),
                Vector3::ZERO,
                &yellow_mat,
                false,
                false,
                BRIDGE_STRIPE_VIS_RANGE_M,
            );
        }
        main_span.add_child(&bay);

        let emit_pier = if spec.has_suspension_towers {
            i == 4
        } else {
            i == 2 || i == 4 || i == 6
        };
        if emit_pier {
            pier_idx += 1;
            let px = lerp(sx, ex, tm);
            let pz = lerp(sz, ez, tm);
            let truss_off = if spec.has_suspension_towers {
                BRIDGE_TRUSS_DEPTH_M + BRIDGE_TRUSS_CHORD_M * 0.5
            } else {
                0.0
            };
            let pier_top = ym - BRIDGE_DECK_HALF_THICK_M - truss_off;
            let pier_bot = map.height(px, pz).min(SEA_LEVEL) - BRIDGE_PIER_BOTTOM_DROP_M;
            add_bridge_span_pier(
                &mut bridge_node,
                &format!("Pier_{pier_idx:02}"),
                Vector3::new(px - mid_xz[0], 0.0, pz - mid_xz[1]),
                yaw,
                deck_w * 0.78,
                pier_top,
                pier_bot,
                &stone_mat,
            );
        }
    }
    bridge_node.add_child(&main_span);

    attach_bridge_approach(
        &mut bridge_node,
        "WestApproach",
        map,
        mid_xz,
        start_touch,
        spec.start,
        spec,
        &asphalt_mat,
        &highway_orange_mat,
        &stone_mat,
        &sidewalk_mat,
        &rail_mat,
        &yellow_mat,
        &white_mat,
    );
    attach_bridge_approach(
        &mut bridge_node,
        "EastApproach",
        map,
        mid_xz,
        end_touch,
        spec.end,
        spec,
        &asphalt_mat,
        &highway_orange_mat,
        &stone_mat,
        &sidewalk_mat,
        &rail_mat,
        &yellow_mat,
        &white_mat,
    );

    for (abut_name, ax, az) in [("WestAbutment", sx, sz), ("EastAbutment", ex, ez)] {
        let abut_top = spec.deck_height - BRIDGE_DECK_HALF_THICK_M;
        let abut_bot = map.height(ax, az).min(SEA_LEVEL) - BRIDGE_PIER_BOTTOM_DROP_M;
        let abut_h = (abut_top - abut_bot).max(1.0);
        add_box_part(
            &mut bridge_node,
            abut_name,
            Vector3::new(ax - mid_xz[0], abut_bot + abut_h * 0.5, az - mid_xz[1]),
            Vector3::new(spec.half_width * 2.15, abut_h, 6.0),
            Vector3::new(0.0, end_yaw, 0.0),
            &stone_mat,
            true,
            true,
            0.0,
        );
    }

    if spec.has_suspension_towers {
        attach_suspension_towers_and_cables(
            &mut bridge_node,
            map,
            mid_xz,
            spec,
            end_yaw,
            &bridge_red_mat,
            &stone_mat,
        );
    }
    bridge_node
}

fn bake_all_bridge_scenes(
    map: &IslandMap,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
    crossing_scene: &Gd<PackedScene>,
) -> Result<Vec<PlacedNetworkScene>, String> {
    let mut placed = Vec::with_capacity(map.bridges.len() + 1 + map.river_bridges.len());
    let mut seen_names = HashSet::new();

    for spec in &map.bridges {
        let node_name = to_pascal_ident(spec.name);
        if !seen_names.insert(node_name.clone()) {
            return Err(format!("Duplicate bridge node name '{node_name}'"));
        }
        let slug = to_snake_slug(spec.name);
        let mid_xz = [
            (spec.start[0] + spec.end[0]) * 0.5,
            (spec.start[1] + spec.end[1]) * 0.5,
        ];
        let scene_path = format!("{BRIDGES_SCENE_DIR}/{slug}.tscn");
        let mut bridge_node = build_bridge_node(map, &node_name, mid_xz, spec, mats);
        let res = save_packed_scene(&mut bridge_node, &scene_path).map(|_| ());
        bridge_node.free();
        res?;
        placed.push(PlacedNetworkScene {
            node_name,
            ext_id: format!("bridge_{slug}"),
            scene_path,
            pos: Vector3::new(mid_xz[0], 0.0, mid_xz[1]),
        });
    }

    let rail_bridge = build_cross_bay_rail_bridge_object(map, mats, mesh_cache, crossing_scene)?;
    if !seen_names.insert(rail_bridge.node_name.clone()) {
        rail_bridge.root.free();
        return Err(format!("Duplicate bridge node name '{}'", rail_bridge.node_name));
    }
    placed.extend(bake_network_object_list(
        vec![rail_bridge],
        BRIDGES_SCENE_DIR,
        BRIDGES_ASSETS_DIR,
        "bridge",
    )?);

    let mut river_objs: Vec<BakedNetworkObject> = Vec::with_capacity(map.river_bridges.len());
    for spec in &map.river_bridges {
        let node_name = to_pascal_ident(spec.name);
        if !seen_names.insert(node_name.clone()) {
            for prev in river_objs {
                prev.root.free();
            }
            return Err(format!("Duplicate bridge node name '{node_name}'"));
        }
        match build_river_bridge_scene(map, spec, mats) {
            Ok(root) => river_objs.push(BakedNetworkObject {
                node_name,
                slug: spec.slug.to_string(),
                root,
            }),
            Err(err) => {
                for prev in river_objs {
                    prev.root.free();
                }
                return Err(err);
            }
        }
    }
    placed.extend(bake_network_object_list(
        river_objs,
        BRIDGES_SCENE_DIR,
        BRIDGES_ASSETS_DIR,
        "bridge",
    )?);
    Ok(placed)
}

struct PlacedSkylineTower {
    node_name: String,
    ext_id: String,
    scene_path: String,
    pos: Vector3,
    yaw_rad: f32,
    spec: MultiFloorBuildingSpec,
}

#[cfg(test)]
fn rotated_plinth_corners(x: f32, z: f32, full_w: f32, yaw_rad: f32) -> [[f32; 2]; 5] {
    let hw = full_w * 0.5;
    let (sy, cy) = yaw_rad.sin_cos();
    let pt = |lx: f32, lz: f32| [x + lx * cy + lz * sy, z - lx * sy + lz * cy];
    [
        [x, z],
        pt(-hw, -hw),
        pt(hw, -hw),
        pt(-hw, hw),
        pt(hw, hw),
    ]
}

fn sample_footprint_heights(map: &IslandMap, x: f32, z: f32, full_w: f32, yaw_rad: f32) -> (f32, f32) {
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    let hw = full_w * 0.5;
    for_each_rect_terrain_sample(x, z, yaw_rad, [hw, hw], 1.0, |px, pz| {
        let h = sample_terrain_mesh_y(map, px, pz).max(map.height(px, pz));
        min_y = min_y.min(h);
        max_y = max_y.max(h);
        true
    });
    (min_y, max_y)
}

fn sample_skyline_footprint_and_ramp_heights(
    map: &IslandMap,
    x: f32,
    z: f32,
    spec: &MultiFloorBuildingSpec,
    plinth_w: f32,
    yaw_rad: f32,
) -> (f32, f32) {
    let (mut min_y, mut max_y) = sample_footprint_heights(map, x, z, plinth_w, yaw_rad);
    let (sy, cy) = yaw_rad.sin_cos();
    let ramp_center_lz = spec.base_depth_m * 0.5 + spec.ramp_depth_m * 0.5;
    let rx = x + ramp_center_lz * sy;
    let rz = z + ramp_center_lz * cy;
    let ramp_hw = spec.door_w_m * 0.5 + 0.40;
    let ramp_hd = spec.ramp_depth_m * 0.5;
    for_each_rect_terrain_sample(rx, rz, yaw_rad, [ramp_hw, ramp_hd], 1.0, |px, pz| {
        let h = sample_terrain_mesh_y(map, px, pz).max(map.height(px, pz));
        min_y = min_y.min(h);
        max_y = max_y.max(h);
        true
    });
    (min_y, max_y)
}

/// Compute canonical skyline tower origin Y and sampled terrain `(min_gy, max_gy)` across the
/// full rotated podium plinth, front entry ramp, and enclosed `6.25 m` terrain grid vertices.
pub fn skyline_tower_placement_y(
    map: &IslandMap,
    spec: &MultiFloorBuildingSpec,
    x: f32,
    z: f32,
    plinth_w: f32,
    yaw_rad: f32,
) -> (f32, f32, f32) {
    let (min_gy, max_gy) =
        sample_skyline_footprint_and_ramp_heights(map, x, z, spec, plinth_w, yaw_rad);
    let tower_y = max_gy - spec.base_floor_y_m + 0.22;
    (tower_y, min_gy, max_gy)
}

/// Compute canonical rail station anchor Y and sampled terrain `(min_plat_gy, max_plat_gy)`
/// across the full rotated platform OBB and adjacent track centerline cross-section.
pub fn rail_station_anchor_y(
    map: &IslandMap,
    station: &crate::world::map::RailStation,
) -> (f32, f32, f32) {
    let mut min_plat_gy = f32::INFINITY;
    let mut max_plat_gy = f32::NEG_INFINITY;
    let mut sample_pt = |px: f32, pz: f32| {
        let h = sample_terrain_mesh_y(map, px, pz).max(map.height(px, pz));
        min_plat_gy = min_plat_gy.min(h);
        max_plat_gy = max_plat_gy.max(h);
        true
    };
    for_each_rect_terrain_sample(
        station.plat_x,
        station.plat_z,
        station.plat_yaw_rad,
        [STATION_HALF_W_M, STATION_HALF_L_M],
        2.5,
        &mut sample_pt,
    );
    let (sy, cy) = station.plat_yaw_rad.sin_cos();
    for step in -3..=3 {
        let lz = (step as f32 / 3.0) * STATION_HALF_L_M;
        sample_pt(station.x + lz * sy, station.z + lz * cy);
    }
    let anchor_y = (max_plat_gy + 0.10 - 0.87).max(SEA_LEVEL + 1.0);
    (anchor_y, min_plat_gy, max_plat_gy)
}

fn skyline_ramp_toe_min_gy(
    map: &IslandMap,
    x: f32,
    z: f32,
    spec: &MultiFloorBuildingSpec,
    yaw_rad: f32,
) -> f32 {
    let (sy, cy) = yaw_rad.sin_cos();
    let toe_lz = spec.base_depth_m * 0.5 + spec.ramp_depth_m;
    let hw_door = spec.door_w_m * 0.5;
    let mut toe_min_gy = f32::INFINITY;
    for lx in [-hw_door, 0.0, hw_door] {
        let tx = x + lx * cy + toe_lz * sy;
        let tz = z - lx * sy + toe_lz * cy;
        toe_min_gy = toe_min_gy.min(sample_terrain_mesh_y(map, tx, tz));
    }
    toe_min_gy
}

fn compute_skyline_tower_placements(map: &IslandMap) -> Result<Vec<PlacedSkylineTower>, String> {
    let mut placed = Vec::with_capacity(SKYLINE_SPIRES.len());
    for (i, &(x, z, w, h)) in SKYLINE_SPIRES.iter().enumerate() {
        let idx = i + 1;
        let id = skyline_tower_catalog_id(idx)
            .ok_or_else(|| format!("Unexpected skyline spire index {idx}"))?;
        let style = BusinessBuildingStyle::HIGHRISE_STYLES[i % 3];
        let spec = skyline_tower_spec(idx, style, w, h);
        let plinth_w = w + SKYLINE_SPIRE_PLINTH_EXTRA_M;
        let (tower_y, min_gy, max_gy) =
            skyline_tower_placement_y(map, &spec, x, z, plinth_w, SKYLINE_SPIRE_YAW_RAD);
        let skirt_bot = tower_y + spec.foundation_bottom_y_m;
        if skirt_bot > min_gy - 0.25 {
            return Err(format!(
                "SkylineTower_{idx:02} foundation skirt {skirt_bot:.2}m floats above min_gy={min_gy:.2}m (max_gy={max_gy:.2}m)"
            ));
        }
        let toe_min_gy = skyline_ramp_toe_min_gy(map, x, z, &spec, SKYLINE_SPIRE_YAW_RAD);
        let ramp_toe_y = tower_y + spec.ramp_bottom_y_m;
        if ramp_toe_y > toe_min_gy - RAMP_TOE_BURY_MIN_M {
            return Err(format!(
                "SkylineTower_{idx:02} ramp toe {ramp_toe_y:.2}m fails grounding against toe_min_gy={toe_min_gy:.2}m"
            ));
        }
        let cspec = catalog_spec(id);

        placed.push(PlacedSkylineTower {
            node_name: format!("SkylineTower_{idx:02}"),
            ext_id: spec.slug.clone(),
            scene_path: cspec.scene_path(),
            pos: Vector3::new(x, tower_y, z),
            yaw_rad: SKYLINE_SPIRE_YAW_RAD,
            spec,
        });
    }
    Ok(placed)
}

struct PlacedDistrict {
    node_name: &'static str,
    ext_id: String,
    scene_path: String,
    item_count: usize,
}

fn bake_district_scenes(
    layouts: &DistrictLayouts,
    catalog: &CatalogLibrary,
    map: &IslandMap,
    buildings: &BuildingFootprintIndex,
) -> Result<Vec<PlacedDistrict>, String> {
    let mut placed = Vec::with_capacity(7);
    for (slug, node_name, items) in layouts.as_scenes() {
        let scene_path = format!("{DISTRICTS_SCENE_DIR}/{slug}.tscn");
        let mut root = build_district_scene(node_name, items, catalog, map, buildings)?;
        let res = save_packed_scene(&mut root, &scene_path).map(|_| ());
        root.free();
        res?;
        placed.push(PlacedDistrict {
            node_name,
            ext_id: format!("district_{slug}"),
            scene_path,
            item_count: items.len(),
        });
    }
    Ok(placed)
}

fn bake_world_dressing_scene(
    dressing: &WorldDressingLayout,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Result<usize, String> {
    let total = dressing.total_instances();
    let mut root = build_world_dressing_scene(dressing, mats, mesh_cache);
    let res = externalize_subtree_resources(&mut root, DRESSING_ASSETS_DIR, "dressing")
        .and_then(|()| save_packed_scene(&mut root, DRESSING_SCENE_PATH).map(|_| ()));
    root.free();
    res?;
    Ok(total)
}

fn bake_grass_textures_and_bind(
    map: &IslandMap,
    layouts: &DistrictLayouts,
    dressing: &WorldDressingLayout,
    mats: &mut MaterialPalette,
) -> Result<u128, String> {
    let t0 = std::time::Instant::now();
    let grass_maps = build_grass_bake_maps(map, layouts, dressing);
    let height_tex = create_and_save_texture(
        &grass_maps.height_f32_le,
        HEIGHT_MAP_W_PX,
        HEIGHT_MAP_H_PX,
        ImageFormat::RF,
        false,
        "terrain_height_map",
        HEIGHT_MAP_TEX_PATH,
    )?;
    let grass_mask_tex = create_and_save_texture(
        &grass_maps.mask_rgba,
        GRASS_MASK_W_PX,
        GRASS_MASK_H_PX,
        ImageFormat::RGBA8,
        false,
        "terrain_grass_mask",
        GRASS_MASK_TEX_PATH,
    )?;
    mats.grass_shader_mat
        .set_shader_parameter("height_tex", &height_tex.to_variant());
    mats.grass_shader_mat
        .set_shader_parameter("grass_mask_tex", &grass_mask_tex.to_variant());
    mats.terrain
        .set_shader_parameter("grass_mask_tex", &grass_mask_tex.to_variant());
    save_resource(&mut mats.grass_shader_mat, GRASS_MAT_PATH)?;
    save_resource(&mut mats.terrain, TERRAIN_MAT_PATH)?;
    Ok(t0.elapsed().as_millis())
}

fn bake_landmark_scenes(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
    catalog: &CatalogLibrary,
) -> Result<usize, String> {
    for &id in &LandmarkId::ALL {
        let slug = id.slug();
        let mut root = builders::build_landmark_static_scene(id, mats, mesh_cache, catalog)?;
        let res = externalize_subtree_resources(&mut root, LANDMARK_ASSETS_DIR, slug).and_then(
            |()| {
                let scene_path = format!("res://scenes/world/landmarks/{slug}.tscn");
                save_packed_scene(&mut root, &scene_path).map(|_| ())
            },
        );
        root.free();
        res?;
    }
    Ok(LandmarkId::COUNT)
}

fn bake_world_activities_scene(
    map: &IslandMap,
    catalog: &CatalogLibrary,
) -> Result<(usize, usize, usize), String> {
    let layout = compute_world_activities(map);
    let mut root = Node3D::new_alloc();
    root.set_name("WorldActivities");

    let mut trophies_root = Node3D::new_alloc();
    trophies_root.set_name("Trophies");
    for trophy in &layout.trophies {
        let name = format!("Trophy_{:02}", trophy.id + 1);
        let pos = Vector3::new(trophy.pos[0], trophy.pos[1], trophy.pos[2]);
        let node = catalog.instantiate_at(
            CatalogAssetId::GoldenFerretTrophy,
            &name,
            pos,
            Vector3::ZERO,
            Vector3::ONE,
        )?;
        trophies_root.add_child(&node);
    }
    root.add_child(&trophies_root);

    let mut rings_root = Node3D::new_alloc();
    rings_root.set_name("StuntRings");
    for ring in &layout.rings {
        let name = format!("StuntRing_{:02}", ring.id + 1);
        let pos = Vector3::new(ring.pos[0], ring.pos[1], ring.pos[2]);
        let rot = Vector3::new(0.0, ring.yaw_rad, 0.0);
        let node =
            catalog.instantiate_at(CatalogAssetId::StuntRing, &name, pos, rot, Vector3::ONE)?;
        rings_root.add_child(&node);
    }
    root.add_child(&rings_root);

    let mut beacons_root = Node3D::new_alloc();
    beacons_root.set_name("Beacons");
    for challenge in &layout.challenges {
        let name = format!("Beacon_{:02}", challenge.id + 1);
        let pos = Vector3::new(challenge.pos[0], challenge.pos[1], challenge.pos[2]);
        let rot = Vector3::new(0.0, challenge.yaw_rad, 0.0);
        let node =
            catalog.instantiate_at(CatalogAssetId::ActivityBeacon, &name, pos, rot, Vector3::ONE)?;
        beacons_root.add_child(&node);
    }
    root.add_child(&beacons_root);

    let res = save_packed_scene(&mut root, ACTIVITIES_SCENE_PATH).map(|_| ());
    root.free();
    res?;
    Ok((
        layout.trophies.len(),
        layout.rings.len(),
        layout.challenges.len(),
    ))
}

#[allow(clippy::too_many_arguments)]
fn write_scene_fmt(out: &mut String, args: std::fmt::Arguments<'_>) -> Result<(), String> {
    out.write_fmt(args)
        .map_err(|e| format!("Failed to format scene text: {e}"))
}

#[allow(clippy::too_many_arguments)]
fn write_island_world_scene(
    map: &IslandMap,
    roads: &[PlacedNetworkScene],
    rivers: &[PlacedNetworkScene],
    rails: &[PlacedNetworkScene],
    bridges: &[PlacedNetworkScene],
    skyline_towers: &[PlacedSkylineTower],
    districts: &[PlacedDistrict],
    buildings: &BuildingFootprintIndex,
) -> Result<usize, String> {
    let mut out = String::with_capacity(32768);
    write_scene_fmt(&mut out, format_args!("[gd_scene format=3]\n\n"))?;

    let layers: &[(&str, &str, &str)] = &[
        ("layer_ocean", "Ocean", OCEAN_SCENE_PATH),
        ("layer_terrain", "IslandTerrain", TERRAIN_SCENE_PATH),
        ("layer_dressing", "WorldDressing", DRESSING_SCENE_PATH),
        ("layer_activities", "Activities", ACTIVITIES_SCENE_PATH),
    ];

    for &(ext_id, _, path) in layers {
        write_scene_fmt(
            &mut out,
            format_args!("[ext_resource type=\"PackedScene\" path=\"{path}\" id=\"{ext_id}\"]\n"),
        )?;
    }
    for group in [roads, rivers, rails, bridges] {
        for item in group {
            write_scene_fmt(
                &mut out,
                format_args!(
                    "[ext_resource type=\"PackedScene\" path=\"{}\" id=\"{}\"]\n",
                    item.scene_path, item.ext_id
                ),
            )?;
        }
    }
    // Collect every distinct standalone catalogue asset needed by decomposed rail stations
    // and skyline tower exterior accessories (sorted deterministically by slug).
    let mut world_catalog_ext: BTreeMap<&'static str, String> = BTreeMap::new();
    for off in RAIL_STATION_RECIPE {
        let cspec = catalog_spec(off.asset);
        world_catalog_ext.insert(cspec.slug, cspec.scene_path());
    }
    for tower in skyline_towers {
        for acc in exterior_accessories_for_spec(&tower.spec) {
            let cspec = catalog_spec(catalog_id_for_exterior_accessory(acc.kind));
            world_catalog_ext.insert(cspec.slug, cspec.scene_path());
        }
    }
    for (slug, path) in &world_catalog_ext {
        write_scene_fmt(
            &mut out,
            format_args!("[ext_resource type=\"PackedScene\" path=\"{path}\" id=\"cat_{slug}\"]\n"),
        )?;
    }
    for tower in skyline_towers {
        write_scene_fmt(
            &mut out,
            format_args!(
                "[ext_resource type=\"PackedScene\" path=\"{}\" id=\"{}\"]\n",
                tower.scene_path, tower.ext_id
            ),
        )?;
    }
    for district in districts {
        write_scene_fmt(
            &mut out,
            format_args!(
                "[ext_resource type=\"PackedScene\" path=\"{}\" id=\"{}\"]\n",
                district.scene_path, district.ext_id
            ),
        )?;
    }
    write_scene_fmt(
        &mut out,
        format_args!("[ext_resource type=\"ShaderMaterial\" path=\"{SKY_MAT_PATH}\" id=\"sky_mat\"]\n"),
    )?;
    for &id in &LandmarkId::ALL {
        let slug = id.slug();
        write_scene_fmt(
            &mut out,
            format_args!(
                "[ext_resource type=\"PackedScene\" path=\"res://scenes/world/landmarks/{slug}.tscn\" id=\"lm_{slug}\"]\n"
            ),
        )?;
    }
    for spec in SECRET_SITES.iter() {
        let slug = spec.id.slug();
        write_scene_fmt(
            &mut out,
            format_args!(
                "[ext_resource type=\"PackedScene\" path=\"{CAVES_SCENES_DIR_RES}/{slug}.tscn\" id=\"cave_{slug}\"]\n"
            ),
        )?;
    }

    write_scene_fmt(
        &mut out,
        format_args!(
            "\n[sub_resource type=\"Sky\" id=\"Sky_island\"]\nsky_material = ExtResource(\"sky_mat\")\n\n"
        ),
    )?;
    write_scene_fmt(
        &mut out,
        format_args!(
            "[sub_resource type=\"Environment\" id=\"Environment_island\"]\n\
             background_mode = {}\n\
             sky = SubResource(\"Sky_island\")\n\
             ambient_light_source = {}\n\
             ambient_light_color = Color(0.56, 0.76, 0.97, 1)\n\
             ambient_light_sky_contribution = 0.78\n\
             ambient_light_energy = 0.36\n\
             tonemap_mode = {}\n\
             tonemap_exposure = {TONEMAP_EXPOSURE}\n\
             tonemap_agx_white = 14.0\n\
             tonemap_agx_contrast = 1.28\n\
             ssao_enabled = true\n\
             ssao_radius = 1.15\n\
             ssao_intensity = 2.15\n\
             ssao_power = 1.5\n\
             ssao_detail = 0.35\n\
             ssao_horizon = 0.06\n\
             ssil_enabled = false\n\
             ssil_radius = 2.8\n\
             ssil_intensity = 0.42\n\
             ssil_sharpness = 0.85\n\
             ssil_normal_rejection = 1.0\n\
             glow_enabled = true\n\
             glow_normalized = true\n\
             glow_intensity = {GLOW_INTENSITY}\n\
             glow_strength = 0.9\n\
             glow_bloom = {GLOW_BLOOM}\n\
             glow_hdr_threshold = {GLOW_HDR_THRESHOLD}\n\
             glow_hdr_scale = {GLOW_HDR_SCALE}\n\
             fog_enabled = true\n\
             fog_light_color = Color(0.62, 0.85, 0.97, 1)\n\
             fog_light_energy = 1.0\n\
             fog_sun_scatter = 0.26\n\
             fog_density = {FOG_DENSITY}\n\
             fog_aerial_perspective = 0.45\n\
             fog_sky_affect = 0.06\n\
             adjustment_enabled = true\n\
             adjustment_brightness = 1.01\n\
             adjustment_contrast = 1.04\n\
             adjustment_saturation = 1.1\n\n",
            BgMode::SKY.ord(),
            AmbientSource::SKY.ord(),
            ToneMapper::AGX.ord(),
        ),
    )?;

    write_scene_fmt(&mut out, format_args!("[node name=\"IslandWorld\" type=\"Node3D\"]\n\n"))?;
    write_scene_fmt(
        &mut out,
        format_args!(
            "[node name=\"WorldEnvironment\" type=\"WorldEnvironment\" parent=\".\"]\nenvironment = SubResource(\"Environment_island\")\n\n"
        ),
    )?;
    write_scene_fmt(
        &mut out,
        format_args!(
            "[node name=\"SunLight\" type=\"DirectionalLight3D\" parent=\".\"]\n\
             rotation = Vector3(-0.6, 0.7, 0)\n\
             light_color = Color(1, 0.935, 0.79, 1)\n\
             light_energy = 1.68\n\
             light_angular_distance = 0.55\n\
             shadow_enabled = true\n\
             shadow_bias = 0.04\n\
             shadow_normal_bias = 1.2\n\
             shadow_blur = {SHADOW_BLUR}\n\
             directional_shadow_mode = {}\n\
             directional_shadow_split_1 = 0.08\n\
             directional_shadow_split_2 = 0.22\n\
             directional_shadow_split_3 = 0.5\n\
             directional_shadow_blend_splits = true\n\
             directional_shadow_max_distance = {SHADOW_MAX_DISTANCE_M:.1}\n\n",
            ShadowMode::PARALLEL_4_SPLITS.ord(),
        ),
    )?;

    for &(ext_id, node_name, _) in layers {
        write_scene_fmt(
            &mut out,
            format_args!(
                "[node name=\"{node_name}\" parent=\".\" instance=ExtResource(\"{ext_id}\")]\n\n"
            ),
        )?;
    }

    for (group_name, items) in [
        ("Roads", roads),
        ("Rivers", rivers),
        ("Rails", rails),
        ("Bridges", bridges),
    ] {
        write_scene_fmt(
            &mut out,
            format_args!("[node name=\"{group_name}\" type=\"Node3D\" parent=\".\"]\n\n"),
        )?;
        for item in items {
            write_scene_fmt(
                &mut out,
                format_args!(
                    "[node name=\"{}\" parent=\"{group_name}\" instance=ExtResource(\"{}\")]\n\
                     position = Vector3({:.3}, {:.3}, {:.3})\n\n",
                    item.node_name, item.ext_id, item.pos.x, item.pos.y, item.pos.z
                ),
            )?;
        }
    }

    write_scene_fmt(
        &mut out,
        format_args!("[node name=\"RailStations\" type=\"Node3D\" parent=\".\"]\n\n"),
    )?;
    let mut seen_station_names = HashSet::new();
    for station in &map.stations {
        let base_name = format!("Station_{}", to_pascal_ident(station.name));
        if !seen_station_names.insert(base_name.clone()) {
            return Err(format!("Duplicate rail station node name '{base_name}'"));
        }
        // Sample full rotated platform OBB + adjacent track centerline so deck (+0.87 m) clears uphill
        // terrain (>= max_plat_gy + 0.10 m) and deepened skirt buries downhill terrain.
        let (anchor_y, min_plat_gy, _max_plat_gy) = rail_station_anchor_y(map, station);
        if anchor_y + RAIL_STATION_SKIRT_BOTTOM_M > min_plat_gy - 0.15 {
            return Err(format!(
                "Rail station '{}' skirt floats ({:.2}m > {:.2}m)",
                station.name,
                anchor_y + RAIL_STATION_SKIRT_BOTTOM_M,
                min_plat_gy - 0.15
            ));
        }
        let anchor = [station.plat_x, anchor_y, station.plat_z];
        for (part_idx, off) in RAIL_STATION_RECIPE.iter().enumerate() {
            let cspec = catalog_spec(off.asset);
            let (wpos, wyaw, wscale) = compose_anchor_transform(
                anchor,
                station.plat_yaw_rad,
                [1.0, 1.0, 1.0],
                off.local_pos_m,
                off.local_yaw_rad,
                off.local_scale,
            );
            let node_name = if part_idx == 0 {
                base_name.clone()
            } else {
                format!("{base_name}_{}", off.label)
            };
            write_scene_fmt(
                &mut out,
                format_args!(
                    "[node name=\"{node_name}\" parent=\"RailStations\" instance=ExtResource(\"cat_{}\")]\n\
                     position = Vector3({:.3}, {:.3}, {:.3})\n\
                     rotation = Vector3(0, {:.6}, 0)\n",
                    cspec.slug, wpos[0], wpos[1], wpos[2], wyaw
                ),
            )?;
            if !cspec.is_collidable()
                && ((wscale[0] - 1.0).abs() > 1e-4
                    || (wscale[1] - 1.0).abs() > 1e-4
                    || (wscale[2] - 1.0).abs() > 1e-4)
            {
                write_scene_fmt(
                    &mut out,
                    format_args!(
                        "scale = Vector3({:.4}, {:.4}, {:.4})\n",
                        wscale[0], wscale[1], wscale[2]
                    ),
                )?;
            }
            write_scene_fmt(&mut out, format_args!("\n"))?;
        }
    }

    write_scene_fmt(
        &mut out,
        format_args!("[node name=\"MegalopolisSkyline\" type=\"Node3D\" parent=\".\"]\n\n"),
    )?;
    for tower in skyline_towers {
        write_scene_fmt(
            &mut out,
            format_args!(
                "[node name=\"{}\" parent=\"MegalopolisSkyline\" instance=ExtResource(\"{}\")]\n\
                 position = Vector3({:.3}, {:.3}, {:.3})\n\
                 rotation = Vector3(0, {:.6}, 0)\n\n",
                tower.node_name, tower.ext_id, tower.pos.x, tower.pos.y, tower.pos.z, tower.yaw_rad
            ),
        )?;
        let anchor = [tower.pos.x, tower.pos.y, tower.pos.z];
        let owner_xz = [tower.pos.x, tower.pos.z];
        for (acc_idx, acc) in exterior_accessories_for_spec(&tower.spec).iter().enumerate() {
            let cspec = catalog_spec(catalog_id_for_exterior_accessory(acc.kind));
            let (mut wpos, wyaw, mut wscale) = compose_anchor_transform(
                anchor,
                tower.yaw_rad,
                [1.0, 1.0, 1.0],
                acc.pos_m,
                acc.yaw_rad,
                [acc.scale; 3],
            );
            let is_ground_level = acc.pos_m[1].abs() < 0.05;
            let Some(final_y) = ground_and_check_exterior_accessory(
                map,
                buildings,
                owner_xz,
                is_ground_level,
                wpos[0],
                wpos[2],
                wpos[1],
            ) else {
                continue;
            };
            wpos[1] = final_y;
            if cspec.is_collidable() {
                wscale = [1.0, 1.0, 1.0];
            }
            let acc_name = format!(
                "{}_Acc{:02}_{}",
                tower.node_name,
                acc_idx + 1,
                cspec.node_class_name()
            );
            write_scene_fmt(
                &mut out,
                format_args!(
                    "[node name=\"{acc_name}\" parent=\"MegalopolisSkyline\" instance=ExtResource(\"cat_{}\")]\n\
                     position = Vector3({:.3}, {:.3}, {:.3})\n\
                     rotation = Vector3(0, {:.6}, 0)\n",
                    cspec.slug, wpos[0], wpos[1], wpos[2], wyaw
                ),
            )?;
            if (wscale[0] - 1.0).abs() > 1e-4
                || (wscale[1] - 1.0).abs() > 1e-4
                || (wscale[2] - 1.0).abs() > 1e-4
            {
                write_scene_fmt(
                    &mut out,
                    format_args!(
                        "scale = Vector3({:.4}, {:.4}, {:.4})\n",
                        wscale[0], wscale[1], wscale[2]
                    ),
                )?;
            }
            write_scene_fmt(&mut out, format_args!("\n"))?;
        }
    }

    write_scene_fmt(
        &mut out,
        format_args!("[node name=\"Districts\" type=\"Node3D\" parent=\".\"]\n\n"),
    )?;
    for district in districts {
        write_scene_fmt(
            &mut out,
            format_args!(
                "[node name=\"{}\" parent=\"Districts\" instance=ExtResource(\"{}\")]\n\n",
                district.node_name, district.ext_id
            ),
        )?;
    }

    write_scene_fmt(
        &mut out,
        format_args!("[node name=\"Landmarks\" type=\"Node3D\" parent=\".\"]\n\n"),
    )?;
    for spec in LANDMARKS.iter() {
        let gy = landmark_placement_y(map, spec.id);
        let slug = spec.id.slug();
        write_scene_fmt(
            &mut out,
            format_args!(
                "[node name=\"LM_{:?}\" parent=\"Landmarks\" instance=ExtResource(\"lm_{slug}\")]\n\
                 position = Vector3({:.3}, {:.3}, {:.3})\n\
                 rotation = Vector3(0, {:.6}, 0)\n\n",
                spec.id, spec.x, gy, spec.z, spec.yaw
            ),
        )?;
    }

    write_scene_fmt(
        &mut out,
        format_args!("[node name=\"Caves\" type=\"Node3D\" parent=\".\"]\n\n"),
    )?;
    for spec in SECRET_SITES.iter() {
        let gy = map.height(spec.x_m, spec.z_m);
        let slug = spec.id.slug();
        write_scene_fmt(
            &mut out,
            format_args!(
                "[node name=\"Cave_{:?}\" parent=\"Caves\" instance=ExtResource(\"cave_{slug}\")]\n\
                 position = Vector3({:.3}, {:.3}, {:.3})\n\
                 rotation = Vector3(0, {:.6}, 0)\n\n",
                spec.id, spec.x_m, gy, spec.z_m, spec.yaw_rad
            ),
        )?;
    }

    write_text_res(ISLAND_WORLD_SCENE_PATH, &out)?;
    Ok(map.stations.len())
}

fn write_main_scene() -> Result<(), String> {
    let mut out = String::with_capacity(512);
    write_scene_fmt(
        &mut out,
        format_args!(
            "[gd_scene format=3 uid=\"uid://frizzy_foe_main\"]\n\n\
             [ext_resource type=\"PackedScene\" path=\"{ISLAND_WORLD_SCENE_PATH}\" id=\"1_world\"]\n\n\
             [node name=\"FrizzyFoeGame\" type=\"FrizzyFoeGame\"]\n\n\
             [node name=\"IslandWorld\" parent=\".\" instance=ExtResource(\"1_world\")]\n"
        ),
    )?;
    write_text_res(MAIN_SCENE_PATH, &out)
}

/// Bake all world textures, materials, shared meshes, standalone asset catalogue scenes,
/// chaos props, segmented layer/bridge scenes, all 7 static district scenes, all 33 landmark
/// scenes, 12 cave scenes, `world_activities.tscn`, `island_world.tscn`, and `main.tscn`.
pub fn bake_all_world_scenes() -> Result<(), String> {
    remove_dir_all_if_exists(LEGACY_ITEMS_DIR_RES)?;
    for &dir in ASSETS_WORLD_DIRS {
        ensure_asset_dir(dir)?;
    }
    for &cat in CatalogCategory::ALL {
        let cat_dir = cat.scene_dir_res();
        ensure_asset_dir(&cat_dir)?;
        clear_files_with_ext(&cat_dir, "tscn")?;
    }
    clear_files_with_ext(CATALOG_MESHES_DIR_RES, "res")?;
    clear_files_with_ext(LANDMARK_ASSETS_DIR, "res")?;
    clear_files_with_ext_recursive(NETWORK_ASSETS_DIR, "res")?;
    for &dir in &[
        ROADS_ASSETS_DIR,
        RIVERS_ASSETS_DIR,
        RAILS_ASSETS_DIR,
        BRIDGES_ASSETS_DIR,
    ] {
        prune_empty_res_subdirs(dir)?;
    }
    clear_files_with_ext(DRESSING_ASSETS_DIR, "res")?;
    clear_files_with_ext(INTERIOR_MESHES_DIR_RES, "res")?;
    clear_files_with_ext(FLOOR_SCENES_DIR_RES, "tscn")?;
    clear_files_with_ext(ROADS_SCENE_DIR, "tscn")?;
    clear_files_with_ext(RIVERS_SCENE_DIR, "tscn")?;
    clear_files_with_ext(RAILS_SCENE_DIR, "tscn")?;
    clear_files_with_ext(BRIDGES_SCENE_DIR, "tscn")?;
    clear_files_with_ext(DISTRICTS_SCENE_DIR, "tscn")?;
    clear_files_with_ext_recursive(CAVES_ASSETS_DIR_RES, "res")?;
    clear_files_with_ext(CAVES_SCENES_DIR_RES, "tscn")?;
    clear_files_with_ext(CAVE_INTERIORS_DIR_RES, "tscn")?;
    for &superseded in SUPERSEDED_SCENES {
        remove_file_if_exists(superseded)?;
    }

    let map = IslandMap::new();
    let mut mats = MaterialPalette::save_all_assets(&map)?;
    let mut mesh_cache = MeshCache::new();
    mesh_cache.save_shared_meshes()?;
    let catalog = CatalogLibrary::bake_all(&mats, &mesh_cache)?;

    bake_ocean_scene(&mats)?;
    let tile_count = bake_terrain_scene(&map, &mats)?;
    let roads = bake_road_objects(&map, &mats, catalog.scene(CatalogAssetId::GraniteBollard)?)?;
    let rivers = bake_river_objects(&map, &mats)?;
    let crossing_scene = catalog.scene(CatalogAssetId::RailGradeCrossing)?;
    let rails = bake_rail_objects(&map, &mats, &mesh_cache, crossing_scene)?;
    let bridges = bake_all_bridge_scenes(&map, &mats, &mesh_cache, crossing_scene)?;
    let skyline_towers = compute_skyline_tower_placements(&map)?;
    let district_layouts = compute_district_layouts(&map);
    let building_index = BuildingFootprintIndex::from_world(&district_layouts);
    let districts = bake_district_scenes(&district_layouts, &catalog, &map, &building_index)?;
    let dressing = compute_world_dressing(&map, &district_layouts);
    let grass_bake_ms = bake_grass_textures_and_bind(&map, &district_layouts, &dressing, &mut mats)?;
    let dressing_count = bake_world_dressing_scene(&dressing, &mats, &mesh_cache)?;
    let landmark_count = bake_landmark_scenes(&mats, &mesh_cache, &catalog)?;
    let cave_count = bake_all_cave_scenes(&mats, &catalog)?;
    crate::world::main_hoard_den::bake_main_hoard_den_scene(&map, &mats, &mesh_cache)?;
    let (trophy_count, ring_count, beacon_count) = bake_world_activities_scene(&map, &catalog)?;
    let station_count = write_island_world_scene(
        &map,
        &roads,
        &rivers,
        &rails,
        &bridges,
        &skyline_towers,
        &districts,
        &building_index,
    )?;
    write_main_scene()?;

    // Keep helper referenced so bridge_unit_dir stays checked alongside bridge_touchdown_points.
    debug_assert!(bridge_unit_dir(&map.bridges[0])[0].is_finite());

    let district_items_total: usize = districts.iter().map(|d| d.item_count).sum();
    let district_summary = districts
        .iter()
        .map(|d| format!("{}={}", d.node_name, d.item_count))
        .collect::<Vec<_>>()
        .join(",");
    godot_print!(
        "WORLD BAKE COMPLETE: terrain_tiles={tile_count} roads={} rivers={} rails={} bridges={} stations={station_count} skyline_towers={} districts={} district_items={district_items_total} [{district_summary}] dressing_instances={dressing_count} grass_bake_ms={grass_bake_ms} landmarks={landmark_count} caves={cave_count} activities={trophy_count}t/{ring_count}r/{beacon_count}c main={MAIN_SCENE_PATH}",
        roads.len(),
        rivers.len(),
        rails.len(),
        bridges.len(),
        skyline_towers.len(),
        districts.len(),
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::map::District;
    use crate::world::terrain_chunk::in_museum_bay_sightline_wedge;

    #[test]
    fn skyline_spires_clear_roads_rails_bridges_landmarks_and_sit_dry() {
        let map = IslandMap::new();
        let mut issues = Vec::new();
        for (i, &(x, z, w, h)) in SKYLINE_SPIRES.iter().enumerate() {
            let plinth_w = w + SKYLINE_SPIRE_PLINTH_EXTRA_M;
            let hw = plinth_w * 0.5;
            for [cx, cz] in rotated_plinth_corners(x, z, plinth_w, SKYLINE_SPIRE_YAW_RAD) {
                let mask = map.land_mask(cx, cz);
                if mask <= 0.12 {
                    issues.push(format!("Spire{i} ({x},{z}) w={w} plinth corner ({cx:.1},{cz:.1}) mask={mask:.3}"));
                }
                if map.district_at(cx, cz) != District::Megalopolis {
                    issues.push(format!("Spire{i} ({x},{z}) plinth corner ({cx:.1},{cz:.1}) outside Megalopolis"));
                }
                if in_museum_bay_sightline_wedge(cx, cz) {
                    issues.push(format!("Spire{i} ({x},{z}) plinth corner ({cx:.1},{cz:.1}) in Museum->Dome wedge"));
                }
                let (corridor_clr, kind) = map.road_corridor.query_outer_clearance(cx, cz, 4.0);
                if corridor_clr < 0.0 {
                    issues.push(format!(
                        "Spire{i} ({x},{z}) plinth corner ({cx:.1},{cz:.1}) overlaps {kind:?} corridor (clr={corridor_clr:.2})"
                    ));
                }
            }

            let (min_gy, max_gy) = sample_footprint_heights(&map, x, z, plinth_w, SKYLINE_SPIRE_YAW_RAD);
            let podium_bot = min_gy - SKYLINE_PODIUM_SINK_M;
            if podium_bot > min_gy - 4.0 || max_gy + h <= max_gy + 50.0 {
                issues.push(format!("Spire{i} ({x},{z}) bad elevation bounds"));
            }

            let road_clear = hw + 8.0;
            let hd = map.highway_dist(x, z);
            if hd <= road_clear {
                issues.push(format!("Spire{i} ({x},{z}) hwy_dist={hd:.1} <= {road_clear:.1}"));
            }
            let sd = map.secondary_road_dist(x, z);
            if sd <= road_clear {
                issues.push(format!("Spire{i} ({x},{z}) sec_dist={sd:.1} <= {road_clear:.1}"));
            }
            let rd = map.rail_dist(x, z);
            if rd <= road_clear {
                issues.push(format!("Spire{i} ({x},{z}) rail_dist={rd:.1} <= {road_clear:.1}"));
            }
            if map.near_bridge(x, z, hw + 10.0) {
                issues.push(format!("Spire{i} ({x},{z}) near bridge"));
            }

            for spec in LANDMARKS.iter() {
                let d = (x - spec.x).hypot(z - spec.z);
                let min_d = spec.id.building_clear_radius_m() + hw + 10.0;
                if d < min_d {
                    issues.push(format!("Spire{i} ({x},{z}) near {:?}: {d:.1} < {min_d:.1}", spec.id));
                }
            }
        }
        assert!(issues.is_empty(), "Skyline spire placement issues:\n{}", issues.join("\n"));
    }

    #[test]
    fn to_snake_slug_normalizes_camel_and_symbols() {
        assert_eq!(to_snake_slug("RoadsAsphalt"), "roads_asphalt");
        assert_eq!(to_snake_slug("Bridge_M5_S"), "bridge_m5_s");
        assert_eq!(to_snake_slug("OrchardApples"), "orchard_apples");
        assert_eq!(to_snake_slug("Northern Highway Bridge"), "northern_highway_bridge");
    }

    #[test]
    fn to_pascal_ident_generates_unique_station_and_bridge_names() {
        assert_eq!(
            to_pascal_ident("Rurban North (Botanical)"),
            "RurbanNorthBotanical"
        );
        assert_eq!(to_pascal_ident("Peri-Urban Art Museum"), "PeriUrbanArtMuseum");
        assert_eq!(
            to_pascal_ident("Northern Highway Bridge"),
            "NorthernHighwayBridge"
        );
        let map = IslandMap::new();
        let mut seen = HashSet::new();
        for st in &map.stations {
            let name = to_pascal_ident(st.name);
            assert!(seen.insert(name.clone()), "Duplicate station ident '{name}'");
        }
        assert_eq!(seen.len(), 10);
    }

    #[test]
    fn prune_empty_subdirs_removes_empty_nested_dirs_and_preserves_root_and_files() {
        let unique = format!(
            "frizzy_foe_prune_test_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock valid")
                .as_nanos()
        );
        let root = std::env::temp_dir().join(unique);
        let empty_leaf = root.join("old_road");
        let empty_nested = root.join("empty_parent").join("nested_leaf");
        let kept_dir = root.join("active_road");
        let kept_mixed = root.join("mixed_parent");
        let kept_mixed_empty_child = kept_mixed.join("stale_child");
        std::fs::create_dir_all(&empty_leaf).expect("create empty_leaf");
        std::fs::create_dir_all(&empty_nested).expect("create empty_nested");
        std::fs::create_dir_all(&kept_dir).expect("create kept_dir");
        std::fs::create_dir_all(&kept_mixed_empty_child).expect("create kept_mixed_empty_child");
        std::fs::write(kept_dir.join("mesh.res"), b"ok").expect("write active file");
        std::fs::write(kept_mixed.join("keep.res"), b"ok").expect("write mixed file");

        prune_empty_subdirs(&root).expect("prune_empty_subdirs should succeed");

        assert!(root.is_dir(), "root directory must be preserved");
        assert!(!empty_leaf.exists(), "empty leaf dir should be removed");
        assert!(!empty_nested.exists(), "empty nested dir should be removed");
        assert!(
            !root.join("empty_parent").exists(),
            "parent made empty by child pruning should be removed"
        );
        assert!(kept_dir.is_dir(), "non-empty dir must be preserved");
        assert!(kept_dir.join("mesh.res").is_file(), "file must be preserved");
        assert!(kept_mixed.is_dir(), "mixed parent dir must be preserved");
        assert!(
            !kept_mixed_empty_child.exists(),
            "empty child inside mixed parent should be removed"
        );

        std::fs::remove_dir_all(&root).expect("cleanup temp dir");
    }

    #[test]
    fn all_stations_skyline_towers_and_bay_approaches_clear_terrain() {
        let map = IslandMap::new();

        // 1. All 9 skyline towers: floor clears max_gy + 0.15 m, skirt buries min_gy - 0.25 m,
        //    and front ramp toe buries toe_min_gy - RAMP_TOE_BURY_MIN_M.
        let mut spire_errs = Vec::new();
        for (i, &(x, z, w, h)) in SKYLINE_SPIRES.iter().enumerate() {
            let idx = i + 1;
            let style = BusinessBuildingStyle::HIGHRISE_STYLES[i % 3];
            let spec = skyline_tower_spec(idx, style, w, h);
            let plinth_w = w + SKYLINE_SPIRE_PLINTH_EXTRA_M;
            let (tower_y, min_gy, max_gy) =
                skyline_tower_placement_y(&map, &spec, x, z, plinth_w, SKYLINE_SPIRE_YAW_RAD);
            let toe_min_gy = skyline_ramp_toe_min_gy(&map, x, z, &spec, SKYLINE_SPIRE_YAW_RAD);
            let ramp_toe_y = tower_y + spec.ramp_bottom_y_m;
            let bury_m = toe_min_gy - ramp_toe_y;
            println!(
                "SKYLINE_RAMP_TOE {idx:02} xz=({x:.1},{z:.1}) w={w:.1} gy=[{min_gy:.3}..{max_gy:.3}] d={:.3} tower_y={tower_y:.3} ramp_toe_y={ramp_toe_y:.3} toe_min_gy={toe_min_gy:.3} bury={bury_m:.3}m",
                max_gy - min_gy
            );
            if tower_y + spec.base_floor_y_m < max_gy + 0.15 - 1e-4 {
                spire_errs.push(format!("SkylineTower_{idx:02} floor below max_gy ({min_gy:.2}..{max_gy:.2})"));
            }
            if tower_y + spec.foundation_bottom_y_m > min_gy - 0.25 + 1e-4 {
                spire_errs.push(format!("SkylineTower_{idx:02} skirt floats above min_gy ({min_gy:.2}..{max_gy:.2})"));
            }
            if ramp_toe_y > toe_min_gy - RAMP_TOE_BURY_MIN_M + 1e-4 {
                spire_errs.push(format!("SkylineTower_{idx:02} ramp toe {ramp_toe_y:.3} above toe_min_gy={toe_min_gy:.3} (bury={bury_m:.3}m)"));
            }
        }
        assert!(spire_errs.is_empty(), "{}", spire_errs.join("\n"));

        // 2. All 10 rail stations: deck (+0.87 m) clears max_plat_gy + 0.10 m and skirt buries min_plat_gy - 0.15 m.
        assert_eq!(map.stations.len(), 10);
        for st in &map.stations {
            let (anchor_y, min_gy, max_gy) = rail_station_anchor_y(&map, st);
            assert!(
                anchor_y + 0.87 >= max_gy + 0.10 - 1e-4,
                "station {} deck buried (anchor={anchor_y:.2}, max_gy={max_gy:.2})",
                st.name
            );
            assert!(
                anchor_y + RAIL_STATION_SKIRT_BOTTOM_M <= min_gy - 0.15 + 1e-4,
                "station {} skirt floats (anchor={anchor_y:.2}, skirt={:.2}, min_gy={min_gy:.2})",
                st.name,
                anchor_y + RAIL_STATION_SKIRT_BOTTOM_M
            );
        }

        // 3. All 3 bay bridges (6 approaches):
        //    - s = 0 matches approach road surface across all lateral stations within <= 0.05 m;
        //    - s = BRIDGE_RAMP_SEGS flattens cleanly to main span (roll_rad == 0.0);
        //    - every knot, lateral sample (1.0 m step), and segment midpoint clears bank terrain;
        //    - emitted approach meshes have CW winding and EmbankmentWall stays below deck underside.
        for b in &map.bridges {
            let mid_xz = [(b.start[0] + b.end[0]) * 0.5, (b.start[1] + b.end[1]) * 0.5];
            let (ts, te) = bridge_touchdown_points(b);
            for (end_name, touch, deck) in [("start", ts, b.start), ("end", te, b.end)] {
                let profile = bay_bridge_approach_profile(&map, touch, deck, b);
                let (_, road_offset_m) = approach_road_profile(&map, touch, b);
                let yaw = (deck[0] - touch[0]).atan2(deck[1] - touch[1]);
                let rx = yaw.cos();
                let rz = -yaw.sin();

                // Main span seam must be dead-flat at spec.deck_height + BRIDGE_DECK_HALF_THICK_M.
                let end_knot = &profile[BRIDGE_RAMP_SEGS];
                assert!(
                    end_knot.roll_rad.abs() <= 1e-6,
                    "bay bridge {} ({end_name}) s={BRIDGE_RAMP_SEGS} roll_rad={:.6} != 0",
                    b.name,
                    end_knot.roll_rad
                );
                for (j, &top_y) in end_knot.tops_m.iter().enumerate() {
                    let expected = b.deck_height + BRIDGE_DECK_HALF_THICK_M;
                    assert!(
                        (top_y - expected).abs() <= 1e-4,
                        "bay bridge {} ({end_name}) main seam col {j}: {top_y:.4} != {expected:.4}",
                        b.name
                    );
                }

                // Touchdown s = 0 matches approach road surface across every station within 0.05 m.
                let start_knot = &profile[0];
                for (j, &lat) in start_knot.lats_m.iter().enumerate() {
                    let px = touch[0] + rx * lat;
                    let pz = touch[1] + rz * lat;
                    let road_y = sample_terrain_mesh_y(&map, px, pz).max(SEA_LEVEL + 0.5) + road_offset_m;
                    let deck_y = start_knot.top_at_lat(lat);
                    assert!(
                        (deck_y - road_y).abs() <= 0.05,
                        "bay bridge {} ({end_name}) s=0 col {j} lat={lat:.1}: deck={deck_y:.3} vs road={road_y:.3}",
                        b.name
                    );
                }

                // Verify terrain clearance across every 1.0 m laterally on knots and midpoints,
                // plus CW winding and EmbankmentWall tuck below deck underside.
                for s in 0..BRIDGE_RAMP_SEGS {
                    let k0 = &profile[s];
                    let k1 = &profile[s + 1];
                    let t0 = s as f32 / BRIDGE_RAMP_SEGS as f32;
                    let tm = (s as f32 + 0.5) / BRIDGE_RAMP_SEGS as f32;
                    let x0 = lerp(touch[0], deck[0], t0);
                    let z0 = lerp(touch[1], deck[1], t0);
                    let xm = lerp(touch[0], deck[0], tm);
                    let zm = lerp(touch[1], deck[1], tm);

                    let steps = (b.half_width * 2.0).round() as usize;
                    for step in 0..=steps {
                        let lat = -b.half_width + (step as f32 / steps as f32) * (b.half_width * 2.0);
                        let p0x = x0 + rx * lat;
                        let p0z = z0 + rz * lat;
                        if map.land_mask(p0x, p0z) > 0.02 {
                            let terr = sample_terrain_mesh_y(&map, p0x, p0z);
                            let deck_y = k0.top_at_lat(lat);
                            assert!(
                                deck_y >= terr - 0.01,
                                "bay bridge {} ({end_name}) knot s={s} lat={lat:.1}: deck={deck_y:.3} < terr={terr:.3}",
                                b.name
                            );
                        }
                        let pmx = xm + rx * lat;
                        let pmz = zm + rz * lat;
                        if map.land_mask(pmx, pmz) > 0.02 {
                            let terr = sample_terrain_mesh_y(&map, pmx, pmz);
                            let chord = 0.5 * (k0.top_at_lat(lat) + k1.top_at_lat(lat));
                            assert!(
                                chord >= terr - 0.01,
                                "bay bridge {} ({end_name}) mid s={s} lat={lat:.1}: chord={chord:.3} < terr={terr:.3}",
                                b.name
                            );
                        }
                    }

                    let bufs = build_approach_section_buffers(&map, mid_xz, touch, deck, b, k0, k1, s);
                    let is_hwy = is_highway_bay_bridge(&map, touch);
                    if b.name == "Northern Highway Bridge" {
                        assert!(
                            is_hwy,
                            "Northern Highway Bridge ({end_name}) must snap to map.highway"
                        );
                    }
                    if is_hwy {
                        let outer = bridge_shoulder_outer_lat(b);
                        assert!(
                            !bufs.shoulder_left.is_empty() && !bufs.shoulder_right.is_empty(),
                            "highway bridge {} ({end_name}) s={s} missing orange shoulders",
                            b.name
                        );
                        assert!(
                            (bridge_edge_stripe_lat(b, true)
                                - (BRIDGE_HIGHWAY_CARRIAGEWAY_HALF_W_M - BRIDGE_HIGHWAY_EDGE_STRIPE_INSET_M))
                                .abs()
                                <= 1e-5
                        );
                        for (s_name, s_buf) in [
                            ("shoulder_left", &bufs.shoulder_left),
                            ("shoulder_right", &bufs.shoulder_right),
                        ] {
                            for p in &s_buf.positions {
                                let wx = p[0] + mid_xz[0];
                                let wz = p[2] + mid_xz[1];
                                let lat_abs = ((wx - touch[0]) * rx + (wz - touch[1]) * rz).abs();
                                assert!(
                                    lat_abs >= BRIDGE_HIGHWAY_CARRIAGEWAY_HALF_W_M - 1e-4
                                        && lat_abs <= outer + 1e-4,
                                    "highway bridge {} ({end_name}) s={s} {s_name} lat={lat_abs:.3} outside [{:.2}, {outer:.2}]",
                                    b.name,
                                    BRIDGE_HIGHWAY_CARRIAGEWAY_HALF_W_M
                                );
                            }
                        }
                    } else {
                        assert!(
                            bufs.shoulder_left.is_empty() && bufs.shoulder_right.is_empty(),
                            "non-highway bridge {} ({end_name}) s={s} should not emit highway shoulders",
                            b.name
                        );
                    }
                    if b.has_suspension_towers {
                        let tower_lat = b.half_width + BRIDGE_TOWER_LAT_EXTRA_M;
                        let lower_inner_lat = tower_lat - 2.2;
                        let carriageway_edge = b.half_width - BRIDGE_SIDEWALK_W_M;
                        assert!(
                            lower_inner_lat >= b.half_width - 0.35 - 1e-4
                                && lower_inner_lat > carriageway_edge + 0.5,
                            "suspension bridge {} tower lower inner face {lower_inner_lat:.2} intrudes into carriageway edge {carriageway_edge:.2}",
                            b.name
                        );
                    }
                    for (part_name, buf) in [
                        ("deck", &bufs.deck),
                        ("sub_girder", &bufs.sub_girder),
                        ("embankment", &bufs.embankment),
                        ("left_curb", &bufs.left_curb),
                        ("right_curb", &bufs.right_curb),
                        ("left_rail", &bufs.left_rail),
                        ("right_rail", &bufs.right_rail),
                        ("edge_left", &bufs.edge_left),
                        ("edge_right", &bufs.edge_right),
                        ("shoulder_left", &bufs.shoulder_left),
                        ("shoulder_right", &bufs.shoulder_right),
                        ("center_stripe", &bufs.center_stripe),
                    ] {
                        for tri in buf.indices.chunks_exact(3) {
                            let a = buf.positions[tri[0] as usize];
                            let c = buf.positions[tri[1] as usize];
                            let d = buf.positions[tri[2] as usize];
                            let n = buf.normals[tri[0] as usize];
                            assert!(
                                dot3(cross3(sub3(c, a), sub3(d, a)), n) < 0.0,
                                "bay bridge {} ({end_name}) s={s} {part_name} non-CW triangle",
                                b.name
                            );
                        }
                    }
                    let t1 = (s + 1) as f32 / BRIDGE_RAMP_SEGS as f32;
                    let x1 = lerp(touch[0], deck[0], t1);
                    let z1 = lerp(touch[1], deck[1], t1);
                    // Verify every EmbankmentWall top vertex sits strictly below the deck underside on its own side/end.
                    for p in &bufs.embankment.positions {
                        let wx = p[0] + mid_xz[0];
                        let wz = p[2] + mid_xz[1];
                        let d0 = (wx - x0).hypot(wz - z0);
                        let d1 = (wx - x1).hypot(wz - z1);
                        let (knot, bx, bz) = if d0 <= d1 { (k0, x0, z0) } else { (k1, x1, z1) };
                        let side_lat = (wx - bx) * rx + (wz - bz) * rz;
                        let edge_top = if side_lat < 0.0 {
                            knot.tops_m[0]
                        } else {
                            knot.tops_m[BRIDGE_APPROACH_COLS - 1]
                        };
                        assert!(
                            p[1] <= edge_top - BRIDGE_DECK_THICKNESS_M + 1e-4,
                            "bay bridge {} ({end_name}) s={s} EmbankmentWall vertex y={:.3} > underside {:.3} (lat={side_lat:.1})",
                            b.name,
                            p[1],
                            edge_top - BRIDGE_DECK_THICKNESS_M
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn covered_bridge_placement_clears_river_and_aligns_with_banks() {
        let map = IslandMap::new();
        let cb = LandmarkId::CoveredBridge.spec();
        let y = landmark_placement_y(&map, LandmarkId::CoveredBridge);
        let pad_y = map.landmark_pad_heights[LandmarkId::CoveredBridge as usize];
        assert!((y - pad_y).abs() <= 1e-4, "CoveredBridge must place at pad_y={pad_y:.3}, got {y:.3}");
        let river_y = map.river_water_y(cb.x, cb.z);
        assert!(
            y > river_y + 0.8,
            "CoveredBridge origin {y:.3} must clear river_water_y {river_y:.3} by >0.8 m"
        );
        // Deck top (+2.15 m) clears water generously while ±36 m ramp toes meet dry banks flush.
        assert!(y + 2.15 > river_y + 2.8, "CoveredBridge deck top too close to water");
        for dx in [-36.0_f32, 36.0_f32] {
            let bank_h = map.height(cb.x + dx, cb.z);
            let bank_wy = map.river_water_y(cb.x + dx, cb.z);
            assert!(
                bank_h > bank_wy + 0.5 && (bank_h - y).abs() <= 0.15,
                "CoveredBridge bank at dx={dx:+.0} h={bank_h:.3} mismatches pad_y={y:.3} (water={bank_wy:.3})"
            );
        }
    }

    #[test]
    fn suspension_bridge_cable_anchorages_are_grounded_and_solid() {
        let map = IslandMap::new();
        let mut suspension_count = 0usize;
        for b in &map.bridges {
            if !b.has_suspension_towers {
                continue;
            }
            suspension_count += 1;
            let anchorages = suspension_cable_anchorage_layout(&map, b);
            assert_eq!(anchorages.len(), 4, "{} must emit 4 cable anchorages", b.name);
            let u = bridge_unit_dir(b);
            let rx = -u[1];
            let rz = u[0];
            for anc in &anchorages {
                let mask = map.land_mask(anc.center_xz[0], anc.center_xz[1]);
                assert!(
                    mask > 0.05,
                    "{} {}{} anchorage ({:.1},{:.1}) off dry land (mask={mask:.3})",
                    b.name,
                    anc.end_label,
                    anc.side_label,
                    anc.center_xz[0],
                    anc.center_xz[1]
                );
                assert!(
                    anc.bot_y <= anc.ground_y.min(SEA_LEVEL) - 4.0,
                    "{} {}{} anchorage bot_y={:.2} not deeply grounded (ground={:.2})",
                    b.name,
                    anc.end_label,
                    anc.side_label,
                    anc.bot_y,
                    anc.ground_y
                );
                assert!(
                    anc.entry_y > anc.ground_y + 0.5 && anc.entry_y < anc.top_y - 0.5,
                    "{} {}{} entry_y={:.2} outside pier face [{:.2}, {:.2}]",
                    b.name,
                    anc.end_label,
                    anc.side_label,
                    anc.entry_y,
                    anc.ground_y,
                    anc.top_y
                );
                let ref_end = if anc.is_start_end { b.start } else { b.end };
                let lat_abs = ((anc.center_xz[0] - ref_end[0]) * rx
                    + (anc.center_xz[1] - ref_end[1]) * rz)
                    .abs();
                assert!(
                    lat_abs - BRIDGE_ANCHORAGE_WIDTH_M * 0.5 >= b.half_width - 0.25,
                    "{} {}{} anchorage encroaches onto deck (inner_lat={:.2} < hw={:.2})",
                    b.name,
                    anc.end_label,
                    anc.side_label,
                    lat_abs - BRIDGE_ANCHORAGE_WIDTH_M * 0.5,
                    b.half_width
                );
                let embed_d = (anc.embed_xz[0] - anc.center_xz[0])
                    .hypot(anc.embed_xz[1] - anc.center_xz[1]);
                assert!(
                    embed_d < BRIDGE_ANCHORAGE_DEPTH_M * 0.5 - 0.2,
                    "{} {}{} cable embed point not inside anchorage depth ({embed_d:.2})",
                    b.name,
                    anc.end_label,
                    anc.side_label
                );
            }
        }
        assert!(suspension_count >= 1, "Expected at least one suspension bridge");
    }

    #[test]
    fn bay_bridge_embankment_walls_are_watertight_to_seabed() {
        let map = IslandMap::new();
        for b in &map.bridges {
            let mid_xz = [(b.start[0] + b.end[0]) * 0.5, (b.start[1] + b.end[1]) * 0.5];
            let (ts, te) = bridge_touchdown_points(b);
            for (end_name, touch, deck) in [("start", ts, b.start), ("end", te, b.end)] {
                let profile = bay_bridge_approach_profile(&map, touch, deck, b);
                let yaw = (deck[0] - touch[0]).atan2(deck[1] - touch[1]);
                let rx = yaw.cos();
                let rz = -yaw.sin();
                for s in 0..BRIDGE_RAMP_SEGS {
                    let bufs = build_approach_section_buffers(
                        &map,
                        mid_xz,
                        touch,
                        deck,
                        b,
                        &profile[s],
                        &profile[s + 1],
                        s,
                    );
                    let mut min_y = f32::INFINITY;
                    let mut max_lat = 0.0_f32;
                    let mut min_lat = f32::INFINITY;
                    let t0 = s as f32 / BRIDGE_RAMP_SEGS as f32;
                    let x0 = lerp(touch[0], deck[0], t0);
                    let z0 = lerp(touch[1], deck[1], t0);
                    for p in &bufs.embankment.positions {
                        min_y = min_y.min(p[1]);
                        let lat = (p[0] + mid_xz[0] - x0) * rx + (p[2] + mid_xz[1] - z0) * rz;
                        min_lat = min_lat.min(lat);
                        max_lat = max_lat.max(lat);
                    }
                    assert!(
                        min_y <= SEA_LEVEL - BRIDGE_EMBANKMENT_BOTTOM_DROP_M + 1e-3,
                        "{} ({end_name}) s={s} EmbankmentWall min_y={min_y:.2} fails seabed seal",
                        b.name
                    );
                    assert!(
                        min_lat <= -b.half_width && max_lat >= b.half_width,
                        "{} ({end_name}) s={s} EmbankmentWall lat [{min_lat:.2}..{max_lat:.2}] narrower than ±{:.2}",
                        b.name,
                        b.half_width
                    );
                }
            }
        }
    }
}
