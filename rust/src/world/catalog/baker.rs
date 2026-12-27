//! Canonical Asset Catalogue scene baker (`CatalogLibrary`) superseding `world::prefabs`.
//!
//! Bakes all 293 standalone `.tscn` catalogue assets under `res://scenes/catalog/<category>/`,
//! all 45 dynamic `RigidBody3D` chaos props under `res://scenes/props/prop_<slug>.tscn`, and
//! all streamable per-floor interior scenes under `res://scenes/world/interiors/` in a strict
//! 3-step dependency order:
//! 1. All 266 atomic non-enterable-building catalogue assets (interior, outdoor, foliage, gags,
//!    facade/rooftop accessories, landmark/cave objects, and standalone `farm_silo`).
//! 2. All 45 dynamic chaos props (`ALL_PROP_KINDS`, with `VelvetStanchion` cleaned of its floating
//!    rope and `GlassCase` cleaned to a movable glass hood without a fused marble pedestal).
//! 3. All 27 pure-architecture enterable building shells (4 neighborhood houses, `farm_shed`,
//!    3 suburban houses, `log_cabin`, 3 strip shops, 3 urban midrises, 3 megablocks, and 9
//!    skyline towers) with streamed floor scenes referencing Step 1 catalogue `.tscn`s.

use crate::physics::props::{
    ALL_PROP_KINDS, apply_prop_physics_profile, build_prop_physics_material,
    prop_collider_offset_y, prop_gravity_scale, prop_kind_meta, prop_kind_slug,
    story_shiny_from_prop_kind,
};
use crate::physics::tuning::{PropMaterialKey, prop_physics_profile};
use crate::world::baker::{ensure_asset_dir, save_resource};
use crate::world::builders::{PropKind, mat_ref};
use crate::world::buildings::exterior_meshes::{
    ExteriorAccessoryKind, build_building_shell_colliders, build_business_shell_buffers,
    exterior_accessories_for_spec,
};
use crate::world::buildings::{
    BuildingColliderBox, BusinessBuildingStyle, MultiFloorBuildingSpec, business_building_spec,
    skyline_tower_spec,
};
use crate::world::catalog::companions::{
    CompanionOffset, compose_anchor_transform, expand_companion_placements_named,
};
use crate::world::catalog::interior_meshes::build_interior_catalog_mesh;
use crate::world::catalog::landmark_cave_meshes::build_landmark_cave_catalog_mesh;
use crate::world::catalog::mesh_util::{
    bake_doorway_glow_card_mesh, instantiate_catalog_scene, save_catalog_scene,
    save_multi_surface_mesh,
};
use crate::world::catalog::outdoor_meshes::{
    build_landmark_building_shell_colliders, build_landmark_building_shell_mesh,
    build_outdoor_catalog_mesh, landmark_building_shell_spec,
};
use crate::world::catalog::{
    CATALOG_CATEGORY_META, CATALOG_ID_META, CATALOG_MESHES_DIR_RES, CatalogAssetId,
    CatalogCategory, CatalogMeshBatch, CatalogPlacement, FLOOR_SCENES_DIR_RES,
    INTERIOR_MESHES_DIR_RES, PROPS_SCENES_DIR_RES, catalog_spec,
};
use crate::world::districts::{
    BuildingFootprintIndex, SKYLINE_SPIRES, ground_and_check_exterior_accessory,
};
use crate::world::map::IslandMap;
use crate::world::interiors::builder::{
    DISTRICT_INTERIOR_VIS_RANGE_M, LANDMARK_INTERIOR_VIS_RANGE_M,
    attach_building_streaming_metadata, attach_doorway_warm_glow_cards,
    attach_multi_floor_streaming_metadata, bake_building_floor_scenes,
    bake_standalone_floor_scene,
};
use crate::world::interiors::{BuildingArchetype, ExclusionBox, InteriorSpec};
use crate::world::materials::{MaterialKey, MaterialPalette};
use crate::world::mesh_cache::{
    DistrictShellCavity, FARM_SHED_CAVITY, MeshCache, NEIGHBORHOOD_HOUSE_CAVITY,
};
use crate::world::story_meshes::populate_story_prop_visuals;
use godot::builtin::Vector3;
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::resource_saver::SaverFlags;
use godot::classes::{
    ArrayMesh, BoxShape3D, CollisionShape3D, MeshInstance3D, Node, Node3D, PackedScene,
    PhysicsMaterial, Resource, ResourceSaver, RigidBody3D, StaticBody3D,
};
use godot::global::Error as GodotError;
use godot::prelude::*;
use std::collections::HashMap;

const PROP_VIS_RANGE_M: f32 = 85.0;
const PROP_SCALE_EPSILON: f32 = 0.005;
const SHELL_CEILING_SLAB_THICK_M: f32 = 0.30;
const SHELL_RAMP_COLLIDER_THICK_M: f32 = 0.25;
const ROOM_FLOOR_TOP_Y_M: f32 = 0.24;
const ROOM_WALL_THICK_M: f32 = 0.35;
const SKYLINE_EXTERIOR_VIS_RANGE_M: f32 = 0.0;
const SKYLINE_INTERIOR_GLOW_VIS_RANGE_M: f32 = 135.0;

/// Canonical registry of all 293 baked standalone catalogue `.tscn` assets and 45 dynamic chaos props.
pub struct CatalogLibrary {
    assets: HashMap<CatalogAssetId, Gd<PackedScene>>,
    props: HashMap<PropKind, Gd<PackedScene>>,
}

/// Set `owner` recursively on every descendant that does not belong to a nested instanced scene
/// so `PackedScene::pack` serializes local nodes while preserving `ExtResource` links on sub-instances.
fn set_owner_recursive(node: &mut Gd<Node>, owner: &Gd<Node>, is_root: bool) {
    if !is_root {
        node.set_owner(owner);
        if !node.get_scene_file_path().is_empty() {
            return;
        }
    }
    let count = node.get_child_count();
    for i in 0..count {
        if let Some(mut child) = node.get_child(i) {
            set_owner_recursive(&mut child, owner, false);
        }
    }
}

/// Pack `root` into a `PackedScene`, save it to `res_path`, and assign `take_over_path` so any
/// parent scene instantiating the returned `PackedScene` emits an `ExtResource` reference.
pub fn save_packed_scene(root: &mut Gd<Node3D>, res_path: &str) -> Result<Gd<PackedScene>, String> {
    let owner = root.clone().upcast::<Node>();
    let mut root_node = root.clone().upcast::<Node>();
    set_owner_recursive(&mut root_node, &owner, true);

    let mut packed = PackedScene::new_gd();
    let pack_err = packed.pack(&owner);
    if pack_err != GodotError::OK {
        return Err(format!("Failed to pack scene '{res_path}': {pack_err:?}"));
    }

    packed.upcast_mut::<Resource>().take_over_path(res_path);
    let mut saver = ResourceSaver::singleton();
    let res = packed.clone().upcast::<Resource>();
    let save_err = saver
        .save_ex(&res)
        .path(res_path)
        .flags(SaverFlags::COMPRESS)
        .done();
    if save_err != GodotError::OK {
        return Err(format!("Failed to save scene '{res_path}': {save_err:?}"));
    }
    Ok(packed)
}

fn save_and_free(mut root: Gd<Node3D>, res_path: &str) -> Result<Gd<PackedScene>, String> {
    let res = save_packed_scene(&mut root, res_path);
    root.free();
    res
}

/// Instantiate a saved `.tscn` `PackedScene` with an explicit transform, verifying `scene_file_path`
/// so downstream scenes serialize an `ExtResource` reference instead of inlining child trees.
pub fn instantiate_scene(
    scene: &Gd<PackedScene>,
    name: &str,
    pos: Vector3,
    rot: Vector3,
    scale: Vector3,
) -> Result<Gd<Node3D>, String> {
    let node = scene
        .instantiate()
        .ok_or_else(|| format!("Failed to instantiate scene for '{name}'"))?;
    let mut n3d = match node.try_cast::<Node3D>() {
        Ok(n) => n,
        Err(orig) => {
            orig.free();
            return Err(format!("Scene root for '{name}' is not a Node3D"));
        }
    };
    if n3d.get_scene_file_path().is_empty() {
        n3d.free();
        return Err(format!(
            "Scene instance '{name}' has empty scene_file_path; ensure it was saved first"
        ));
    }
    n3d.set_name(name);
    n3d.set_position(pos);
    n3d.set_rotation(rot);
    n3d.set_scale(scale);
    Ok(n3d)
}

/// Canonical mapping from a pure-Rust [`ExteriorAccessoryKind`] to its standalone [`CatalogAssetId`].
pub const fn catalog_id_for_exterior_accessory(kind: ExteriorAccessoryKind) -> CatalogAssetId {
    match kind {
        ExteriorAccessoryKind::PottedMiniTree => CatalogAssetId::PottedMiniTree,
        ExteriorAccessoryKind::PottedShrub => CatalogAssetId::PottedShrub,
        ExteriorAccessoryKind::CafeBistroTable => CatalogAssetId::CafeBistroTable,
        ExteriorAccessoryKind::AwningStripedTan => CatalogAssetId::AwningStripedTan,
        ExteriorAccessoryKind::AwningStripedCoralFront => CatalogAssetId::AwningStripedCoral,
        ExteriorAccessoryKind::AwningStripedCoralSide => CatalogAssetId::AwningStripedCoralSide,
        ExteriorAccessoryKind::WallSconceGlobe => CatalogAssetId::WallSconceGlobe,
        ExteriorAccessoryKind::RooftopHvacUnit => CatalogAssetId::RooftopHvacUnit,
        ExteriorAccessoryKind::RooftopHvacUnitSmall => CatalogAssetId::RooftopHvacUnitSmall,
        ExteriorAccessoryKind::RooftopWaterTower => CatalogAssetId::RooftopWaterTower,
        ExteriorAccessoryKind::RooftopAntenna => CatalogAssetId::RooftopAntenna,
        ExteriorAccessoryKind::RooftopAntennaShort => CatalogAssetId::RooftopAntennaShort,
    }
}

/// Canonical 1-based lookup (`1..=9`) for `SkylineTower01..SkylineTower09`.
pub const fn skyline_tower_catalog_id(index_one_based: usize) -> Option<CatalogAssetId> {
    match index_one_based {
        1 => Some(CatalogAssetId::SkylineTower01),
        2 => Some(CatalogAssetId::SkylineTower02),
        3 => Some(CatalogAssetId::SkylineTower03),
        4 => Some(CatalogAssetId::SkylineTower04),
        5 => Some(CatalogAssetId::SkylineTower05),
        6 => Some(CatalogAssetId::SkylineTower06),
        7 => Some(CatalogAssetId::SkylineTower07),
        8 => Some(CatalogAssetId::SkylineTower08),
        9 => Some(CatalogAssetId::SkylineTower09),
        _ => None,
    }
}

/// Returns `true` for the 27 enterable building shells baked in Step 3 (excludes `FarmSilo`,
/// which is a standalone non-enterable structure baked in Step 1).
pub const fn is_enterable_building_shell(id: CatalogAssetId) -> bool {
    matches!(
        id,
        CatalogAssetId::NeighborhoodHouseCream
            | CatalogAssetId::NeighborhoodHouseYellow
            | CatalogAssetId::NeighborhoodHouseBlue
            | CatalogAssetId::NeighborhoodHouseMint
            | CatalogAssetId::SuburbanHouseYellow
            | CatalogAssetId::SuburbanHouseBlue
            | CatalogAssetId::SuburbanHouseMint
            | CatalogAssetId::LogCabin
            | CatalogAssetId::StripShopBlue
            | CatalogAssetId::StripShopYellow
            | CatalogAssetId::StripShopCoral
            | CatalogAssetId::FarmShed
            | CatalogAssetId::UrbanMidriseBrick
            | CatalogAssetId::UrbanMidriseCream
            | CatalogAssetId::UrbanMidriseEco
            | CatalogAssetId::MegaBlockArtDeco
            | CatalogAssetId::MegaBlockSlate
            | CatalogAssetId::MegaBlockGlass
            | CatalogAssetId::SkylineTower01
            | CatalogAssetId::SkylineTower02
            | CatalogAssetId::SkylineTower03
            | CatalogAssetId::SkylineTower04
            | CatalogAssetId::SkylineTower05
            | CatalogAssetId::SkylineTower06
            | CatalogAssetId::SkylineTower07
            | CatalogAssetId::SkylineTower08
            | CatalogAssetId::SkylineTower09
    )
}

fn append_box_collider(
    body: &mut Gd<StaticBody3D>,
    name: &str,
    pos: Vector3,
    size: Vector3,
    rot: Vector3,
) {
    let mut shape = BoxShape3D::new_gd();
    shape.set_size(size);
    let mut cs = CollisionShape3D::new_alloc();
    cs.set_name(name);
    cs.set_position(pos);
    if rot != Vector3::ZERO {
        cs.set_rotation(rot);
    }
    cs.set_shape(&shape);
    body.add_child(&cs);
}

/// Append canonical hollow `BuildingColliderBox` shapes under a `StaticBody3D` (`ShellCollision`).
pub(crate) fn append_shell_collider_boxes(
    body: &mut Gd<StaticBody3D>,
    boxes: &[BuildingColliderBox],
) {
    for b in boxes {
        append_box_collider(
            body,
            &b.name,
            Vector3::new(b.center_m[0], b.center_m[1], b.center_m[2]),
            Vector3::new(b.size_m[0], b.size_m[1], b.size_m[2]),
            Vector3::new(b.rot_yxz_rad[0], b.rot_yxz_rad[1], b.rot_yxz_rad[2]),
        );
    }
}

fn append_district_shell_colliders(
    body: &mut Gd<StaticBody3D>,
    c: DistrictShellCavity,
    upper_solid: Option<(Vector3, Vector3)>,
) {
    let hw = c.width_m * 0.5;
    let hd = c.depth_m * 0.5;
    let t = c.wall_thick_m;
    let fy = c.floor_y_m;
    let h = c.clear_height_m;
    let cy = fy + h * 0.5;
    let inner_d = c.inner_depth_m();

    let plinth_h = fy - c.foundation_bottom_y_m;
    append_box_collider(
        body,
        "PlinthFloor",
        Vector3::new(0.0, c.foundation_bottom_y_m + plinth_h * 0.5, 0.0),
        Vector3::new(c.width_m, plinth_h, c.depth_m),
        Vector3::ZERO,
    );

    let rise = fy - c.ramp_bottom_y_m;
    let run = c.ramp_depth_m;
    let ramp_len = rise.hypot(run);
    let pitch = rise.atan2(run);
    let (sin_p, cos_p) = pitch.sin_cos();
    let ramp_center = Vector3::new(
        0.0,
        (fy + c.ramp_bottom_y_m) * 0.5 - 0.5 * SHELL_RAMP_COLLIDER_THICK_M * cos_p,
        hd + run * 0.5 - 0.5 * SHELL_RAMP_COLLIDER_THICK_M * sin_p,
    );
    append_box_collider(
        body,
        "EntryRamp",
        ramp_center,
        Vector3::new(c.door_w_m + 0.40, SHELL_RAMP_COLLIDER_THICK_M, ramp_len),
        Vector3::new(pitch, 0.0, 0.0),
    );

    append_box_collider(
        body,
        "BackWall",
        Vector3::new(0.0, cy, -hd + t * 0.5),
        Vector3::new(c.width_m, h, t),
        Vector3::ZERO,
    );
    append_box_collider(
        body,
        "RightWall",
        Vector3::new(hw - t * 0.5, cy, 0.0),
        Vector3::new(t, h, inner_d),
        Vector3::ZERO,
    );

    let side_w = (c.width_m - c.door_w_m) * 0.5;
    let side_cx = (c.door_w_m + side_w) * 0.5;
    append_box_collider(
        body,
        "FrontWallLeft",
        Vector3::new(-side_cx, cy, hd - t * 0.5),
        Vector3::new(side_w, h, t),
        Vector3::ZERO,
    );
    append_box_collider(
        body,
        "FrontWallRight",
        Vector3::new(side_cx, cy, hd - t * 0.5),
        Vector3::new(side_w, h, t),
        Vector3::ZERO,
    );
    let door_lintel_h = h - c.door_h_m;
    if door_lintel_h > 0.02 {
        append_box_collider(
            body,
            "FrontLintel",
            Vector3::new(0.0, fy + c.door_h_m + door_lintel_h * 0.5, hd - t * 0.5),
            Vector3::new(c.door_w_m, door_lintel_h, t),
            Vector3::ZERO,
        );
    }

    let lw_seg = (inner_d - c.vent_w_m) * 0.5;
    let lw_cz = (c.vent_w_m + lw_seg) * 0.5;
    append_box_collider(
        body,
        "LeftWallFront",
        Vector3::new(-hw + t * 0.5, cy, lw_cz),
        Vector3::new(t, h, lw_seg),
        Vector3::ZERO,
    );
    append_box_collider(
        body,
        "LeftWallBack",
        Vector3::new(-hw + t * 0.5, cy, -lw_cz),
        Vector3::new(t, h, lw_seg),
        Vector3::ZERO,
    );
    let vent_lintel_h = h - c.vent_h_m;
    if vent_lintel_h > 0.02 {
        append_box_collider(
            body,
            "LeftVentLintel",
            Vector3::new(-hw + t * 0.5, fy + c.vent_h_m + vent_lintel_h * 0.5, 0.0),
            Vector3::new(t, vent_lintel_h, c.vent_w_m),
            Vector3::ZERO,
        );
    }

    append_box_collider(
        body,
        "CeilingSlab",
        Vector3::new(0.0, c.ceiling_y_m() + SHELL_CEILING_SLAB_THICK_M * 0.5, 0.0),
        Vector3::new(c.width_m, SHELL_CEILING_SLAB_THICK_M, c.depth_m),
        Vector3::ZERO,
    );

    if let Some((pos, size)) = upper_solid {
        append_box_collider(body, "UpperSolid", pos, size, Vector3::ZERO);
    }
}

fn tag_building_catalog_meta(root: &mut Gd<Node3D>, id: CatalogAssetId) {
    let spec = catalog_spec(id);
    root.set_meta("_edit_group_", &true.to_variant());
    root.set_meta(CATALOG_ID_META, &spec.slug.to_variant());
    root.set_meta(CATALOG_CATEGORY_META, &spec.category.dir_slug().to_variant());
}

#[allow(clippy::too_many_arguments)]
fn bake_enterable_district_building_shell(
    id: CatalogAssetId,
    shell_mesh: &Gd<ArrayMesh>,
    cavity: DistrictShellCavity,
    upper_solid: Option<(Vector3, Vector3)>,
    archetype: BuildingArchetype,
    seed: u64,
    cast_shadow: bool,
    mats: &MaterialPalette,
    catalog: &CatalogLibrary,
) -> Result<Gd<PackedScene>, String> {
    let spec = catalog_spec(id);
    let mut root = Node3D::new_alloc();
    root.set_name(&spec.node_class_name());
    tag_building_catalog_meta(&mut root, id);

    let mut mi = MeshInstance3D::new_alloc();
    mi.set_name("ShellMesh");
    mi.set_mesh(shell_mesh);
    mi.set_material_override(&mats.vertex_color_lit);
    if !cast_shadow {
        mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    }
    mi.set_visibility_range_end(spec.visibility_range_end_m);
    root.add_child(&mi);

    let mut shell_col = StaticBody3D::new_alloc();
    shell_col.set_name("ShellCollision");
    append_district_shell_colliders(&mut shell_col, cavity, upper_solid);
    root.add_child(&shell_col);

    let interior_spec = InteriorSpec::new(
        archetype,
        cavity.width_m,
        cavity.clear_height_m,
        cavity.depth_m,
        cavity.wall_thick_m,
        cavity.door_w_m,
        cavity.door_h_m,
        true,
        seed,
    );
    let floor_path = bake_standalone_floor_scene(
        spec.slug,
        "00",
        &interior_spec,
        [0.0, 0.0],
        None,
        DISTRICT_INTERIOR_VIS_RANGE_M,
        false,
        false,
        mats,
        catalog,
    )?;
    let footprint_radius_m = (cavity.width_m * 0.5).hypot(cavity.depth_m * 0.5);
    attach_building_streaming_metadata(
        &mut root,
        spec.slug,
        cavity.floor_y_m,
        &[cavity.floor_y_m],
        &[floor_path],
        footprint_radius_m,
        false,
    );
    attach_doorway_warm_glow_cards(
        &mut root,
        cavity.floor_y_m,
        cavity.depth_m,
        cavity.door_w_m,
        cavity.door_h_m,
        cavity.wall_thick_m,
        DISTRICT_INTERIOR_VIS_RANGE_M,
        mats,
    );

    save_and_free(root, &spec.scene_path())
}

#[allow(clippy::too_many_arguments)]
fn bake_landmark_building_shell(
    id: CatalogAssetId,
    archetype: BuildingArchetype,
    seed: u64,
    exclusions: Vec<ExclusionBox>,
    mats: &MaterialPalette,
    catalog: &CatalogLibrary,
) -> Result<Gd<PackedScene>, String> {
    let spec = catalog_spec(id);
    let shell_spec = landmark_building_shell_spec(id)
        .ok_or_else(|| format!("Missing LandmarkBuildingShellSpec for '{id:?}'"))?;
    let batch = build_landmark_building_shell_mesh(id)
        .ok_or_else(|| format!("Missing landmark building shell mesh for '{id:?}'"))?;
    let saved_mesh = save_multi_surface_mesh(&batch, &spec.mesh_path(), mats)?;
    let colliders = build_landmark_building_shell_colliders(id)
        .ok_or_else(|| format!("Missing landmark building shell colliders for '{id:?}'"))?;

    let mut root = Node3D::new_alloc();
    root.set_name(&spec.node_class_name());
    tag_building_catalog_meta(&mut root, id);

    let mut mi = MeshInstance3D::new_alloc();
    mi.set_name("ShellMesh");
    mi.set_mesh(&saved_mesh);
    mi.set_visibility_range_end(spec.visibility_range_end_m);
    if !spec.cast_shadow {
        mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    }
    root.add_child(&mi);

    let mut shell_col = StaticBody3D::new_alloc();
    shell_col.set_name("ShellCollision");
    append_shell_collider_boxes(&mut shell_col, &colliders);
    root.add_child(&shell_col);

    let interior_spec = InteriorSpec::new(
        archetype,
        shell_spec.width_m,
        (shell_spec.height_m - ROOM_FLOOR_TOP_Y_M).max(2.6),
        shell_spec.depth_m,
        ROOM_WALL_THICK_M,
        shell_spec.door_w_m,
        shell_spec.door_h_m,
        true,
        seed,
    )
    .with_exclusions(exclusions);
    let floor_path = bake_standalone_floor_scene(
        spec.slug,
        "00",
        &interior_spec,
        [0.0, 0.0],
        None,
        LANDMARK_INTERIOR_VIS_RANGE_M,
        true,
        true,
        mats,
        catalog,
    )?;
    let footprint_radius_m = (shell_spec.width_m * 0.5).hypot(shell_spec.depth_m * 0.5);
    attach_building_streaming_metadata(
        &mut root,
        spec.slug,
        ROOM_FLOOR_TOP_Y_M,
        &[ROOM_FLOOR_TOP_Y_M],
        &[floor_path],
        footprint_radius_m,
        true,
    );

    save_and_free(root, &spec.scene_path())
}

#[allow(clippy::too_many_arguments)]
fn bake_multi_floor_building_shell(
    id: CatalogAssetId,
    building_spec: &MultiFloorBuildingSpec,
    shell_mesh: &Gd<ArrayMesh>,
    glass_mesh: Option<&Gd<ArrayMesh>>,
    cast_shadow: bool,
    exterior_vis_range_m: f32,
    glow_vis_range_m: f32,
    mats: &MaterialPalette,
    catalog: &CatalogLibrary,
) -> Result<Gd<PackedScene>, String> {
    let spec = catalog_spec(id);
    let floor_paths = bake_building_floor_scenes(building_spec, mats, catalog)?;

    let mut root = Node3D::new_alloc();
    root.set_name(&spec.node_class_name());
    tag_building_catalog_meta(&mut root, id);

    let mut mi = MeshInstance3D::new_alloc();
    mi.set_name("ShellMesh");
    mi.set_mesh(shell_mesh);
    mi.set_material_override(&mats.vertex_color_lit);
    if !cast_shadow {
        mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    }
    mi.set_visibility_range_end(exterior_vis_range_m);
    root.add_child(&mi);

    if let Some(glass) = glass_mesh
        && glass.get_surface_count() > 0
    {
        let mut gmi = MeshInstance3D::new_alloc();
        gmi.set_name("ShellGlassMesh");
        gmi.set_mesh(glass);
        gmi.set_material_override(&mats.vertex_color_glass);
        gmi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
        gmi.set_visibility_range_end(exterior_vis_range_m);
        root.add_child(&gmi);
    }

    let mut shell_col = StaticBody3D::new_alloc();
    shell_col.set_name("ShellCollision");
    let colliders = build_building_shell_colliders(building_spec);
    append_shell_collider_boxes(&mut shell_col, &colliders);
    root.add_child(&shell_col);

    attach_doorway_warm_glow_cards(
        &mut root,
        building_spec.base_floor_y_m,
        building_spec.base_depth_m,
        building_spec.door_w_m,
        building_spec.door_h_m,
        building_spec.tiers[0].wall_thick_m,
        glow_vis_range_m,
        mats,
    );
    attach_multi_floor_streaming_metadata(&mut root, building_spec, &floor_paths);

    save_and_free(root, &spec.scene_path())
}

// ===========================================================================
// Pure-Rust Consolidated Chaos Prop Mesh Batches (Zero Inline Primitives)
// ===========================================================================

fn push_prop_box(b: &mut CatalogMeshBatch, mat: MaterialKey, pos: [f32; 3], size: [f32; 3]) {
    b.push_tiled_box(mat, pos, size, [0.0; 3]);
}

fn push_prop_cyl(
    b: &mut CatalogMeshBatch,
    mat: MaterialKey,
    pos: [f32; 3],
    diam_m: f32,
    height_m: f32,
    segs: usize,
) {
    let r = diam_m * 0.5;
    b.standard(mat)
        .push_cylinder(pos, r, r, height_m, segs, [0.0; 3], true, true);
}

fn push_prop_sphere(
    b: &mut CatalogMeshBatch,
    mat: MaterialKey,
    pos: [f32; 3],
    diam_xz_m: f32,
    height_y_m: f32,
    segs: usize,
    rings: usize,
) {
    b.standard(mat).push_sphere_colored(
        pos,
        diam_xz_m * 0.5,
        height_y_m,
        segs,
        rings,
        None,
        None,
    );
}

/// Consolidates primitive-built dynamic chaos props into one multi-surface [`CatalogMeshBatch`]
/// per prop so every prop `.tscn` renders in 1 `MeshInstance3D` with zero inline sub-resources.
///
/// Notable atomic decompositions:
/// - `VelvetStanchion`: post + base + finial ONLY (floating side rope stripped; use `VelvetRope`).
/// - `GlassCase`: movable `0.88 × 0.65 × 0.88` glass hood centered at `y = 0` + enclosed relic at
///   `y = -0.10` ONLY (marble pedestal stripped; placed separately via `MuseumPedestal`).
pub fn build_chaos_prop_batch(kind: PropKind) -> Option<(CatalogMeshBatch, bool)> {
    let mut b = CatalogMeshBatch::new();
    let cast_shadow = match kind {
        PropKind::MarbleBust => {
            push_prop_box(&mut b, MaterialKey::Marble, [0.0, -0.32, 0.0], [0.56, 0.18, 0.52]);
            push_prop_box(&mut b, MaterialKey::Marble, [0.0, 0.0, 0.0], [0.62, 0.44, 0.36]);
            push_prop_sphere(&mut b, MaterialKey::Marble, [0.0, 0.42, 0.02], 0.48, 0.52, 16, 8);
            push_prop_box(&mut b, MaterialKey::MarbleDark, [0.0, 0.34, 0.22], [0.28, 0.07, 0.08]);
            true
        }
        PropKind::VelvetStanchion => {
            push_prop_cyl(&mut b, MaterialKey::Gold, [0.0, -0.38, 0.0], 0.38, 0.08, 12);
            push_prop_cyl(&mut b, MaterialKey::Gold, [0.0, 0.05, 0.0], 0.09, 0.85, 8);
            push_prop_sphere(&mut b, MaterialKey::Gold, [0.0, 0.50, 0.0], 0.15, 0.15, 12, 6);
            true
        }
        PropKind::GlassCase => {
            push_prop_box(&mut b, MaterialKey::GlassCyan, [0.0, 0.0, 0.0], [0.88, 0.65, 0.88]);
            push_prop_sphere(&mut b, MaterialKey::MarbleDark, [0.0, -0.10, 0.0], 0.44, 0.32, 12, 6);
            false
        }
        PropKind::Apple => {
            push_prop_sphere(&mut b, MaterialKey::AppleRed, [0.0, 0.0, 0.0], 0.44, 0.42, 12, 6);
            push_prop_box(&mut b, MaterialKey::WoodDark, [0.0, 0.22, 0.0], [0.05, 0.12, 0.05]);
            false
        }
        PropKind::AppleBasket => {
            push_prop_cyl(&mut b, MaterialKey::WoodPlank, [0.0, 0.0, 0.0], 0.88, 0.58, 12);
            for (ax, az) in [(-0.16, -0.10), (0.16, -0.10), (0.0, 0.16), (0.0, 0.0)] {
                push_prop_sphere(&mut b, MaterialKey::AppleRed, [ax, 0.30, az], 0.34, 0.32, 12, 6);
            }
            true
        }
        PropKind::CiderBarrel | PropKind::Barrel => {
            push_prop_cyl(&mut b, MaterialKey::WoodDark, [0.0, 0.0, 0.0], 0.84, 0.96, 12);
            push_prop_cyl(&mut b, MaterialKey::SteelDark, [0.0, 0.28, 0.0], 0.88, 0.08, 12);
            push_prop_cyl(&mut b, MaterialKey::SteelDark, [0.0, -0.28, 0.0], 0.88, 0.08, 12);
            true
        }
        PropKind::HayBale => {
            push_prop_box(&mut b, MaterialKey::HayGold, [0.0, 0.0, 0.0], [1.15, 0.72, 0.78]);
            true
        }
        PropKind::MilkCan => {
            push_prop_cyl(&mut b, MaterialKey::Steel, [0.0, 0.0, 0.0], 0.46, 0.78, 12);
            true
        }
        PropKind::SeafoodCrate => {
            push_prop_box(&mut b, MaterialKey::WoodPlank, [0.0, 0.0, 0.0], [1.0, 0.65, 0.75]);
            true
        }
        PropKind::FloppyFish => {
            push_prop_sphere(&mut b, MaterialKey::PastelBlue, [0.0, 0.0, 0.0], 0.40, 0.64, 12, 6);
            push_prop_box(&mut b, MaterialKey::PastelCoral, [0.0, 0.0, -0.36], [0.06, 0.32, 0.22]);
            false
        }
        PropKind::ShoppingCart => {
            for (rx, ry, rz, sx, sy, sz) in [
                (-0.28, -0.14, 0.0, 0.04, 0.04, 0.94),
                (0.28, -0.14, 0.0, 0.04, 0.04, 0.94),
                (0.0, -0.14, 0.45, 0.60, 0.04, 0.04),
                (0.0, -0.14, -0.45, 0.60, 0.04, 0.04),
                (0.0, -0.14, 0.0, 0.56, 0.03, 0.03),
            ] {
                push_prop_box(&mut b, MaterialKey::Steel, [rx, ry, rz], [sx, sy, sz]);
            }
            for (wx, wz) in [(-0.28, 0.36), (0.28, 0.36), (-0.28, -0.36), (0.28, -0.36)] {
                push_prop_sphere(&mut b, MaterialKey::SteelDark, [wx, -0.24, wz], 0.16, 0.16, 10, 5);
                push_prop_box(&mut b, MaterialKey::SteelDark, [wx, -0.04, wz], [0.04, 0.20, 0.04]);
            }
            for bx in [-0.26_f32, -0.13, 0.0, 0.13, 0.26] {
                push_prop_box(&mut b, MaterialKey::Steel, [bx, 0.05, 0.04], [0.035, 0.035, 0.86]);
            }
            for (cx, cz) in [(-0.32, 0.46), (0.32, 0.46), (-0.32, -0.38), (0.32, -0.38)] {
                push_prop_box(&mut b, MaterialKey::Steel, [cx, 0.24, cz], [0.045, 0.42, 0.045]);
            }
            for ry in [0.06_f32, 0.24, 0.42] {
                push_prop_box(&mut b, MaterialKey::Steel, [0.0, ry, 0.46], [0.68, 0.035, 0.035]);
                push_prop_box(&mut b, MaterialKey::Steel, [0.0, ry, -0.38], [0.68, 0.035, 0.035]);
                push_prop_box(&mut b, MaterialKey::Steel, [-0.32, ry, 0.04], [0.035, 0.035, 0.86]);
                push_prop_box(&mut b, MaterialKey::Steel, [0.32, ry, 0.04], [0.035, 0.035, 0.86]);
            }
            for bz in [-0.20_f32, -0.04, 0.12, 0.28] {
                push_prop_box(&mut b, MaterialKey::Steel, [-0.32, 0.24, bz], [0.025, 0.36, 0.025]);
                push_prop_box(&mut b, MaterialKey::Steel, [0.32, 0.24, bz], [0.025, 0.36, 0.025]);
            }
            for bx in [-0.16_f32, 0.0, 0.16] {
                push_prop_box(&mut b, MaterialKey::Steel, [bx, 0.24, 0.46], [0.025, 0.36, 0.025]);
                push_prop_box(&mut b, MaterialKey::Steel, [bx, 0.24, -0.38], [0.025, 0.36, 0.025]);
            }
            push_prop_box(&mut b, MaterialKey::AppleRed, [0.0, 0.44, 0.46], [0.72, 0.05, 0.06]);
            push_prop_box(&mut b, MaterialKey::SteelDark, [-0.30, 0.28, -0.44], [0.045, 0.54, 0.045]);
            push_prop_box(&mut b, MaterialKey::SteelDark, [0.30, 0.28, -0.44], [0.045, 0.54, 0.045]);
            push_prop_box(&mut b, MaterialKey::AppleRed, [0.0, 0.52, -0.50], [0.72, 0.075, 0.085]);
            true
        }
        PropKind::CanStack => {
            push_prop_cyl(&mut b, MaterialKey::AppleRed, [0.0, 0.0, 0.0], 0.56, 0.62, 12);
            true
        }
        PropKind::CoffeeCup | PropKind::RedSoloCupProp => {
            let mat = if kind == PropKind::RedSoloCupProp {
                MaterialKey::CupRed
            } else {
                MaterialKey::CreamWall
            };
            push_prop_cyl(&mut b, mat, [0.0, 0.0, 0.0], 0.24, 0.28, 8);
            false
        }
        PropKind::BeachBall | PropKind::Balloon => {
            let mat = if kind == PropKind::Balloon {
                MaterialKey::PastelCoral
            } else {
                MaterialKey::PastelYellow
            };
            push_prop_sphere(&mut b, mat, [0.0, 0.0, 0.0], 0.84, 0.84, 12, 6);
            false
        }
        PropKind::GrillProp => {
            push_prop_sphere(&mut b, MaterialKey::SteelDark, [0.0, 0.18, 0.0], 0.84, 0.56, 12, 6);
            push_prop_cyl(&mut b, MaterialKey::Steel, [0.0, -0.22, 0.0], 0.16, 0.55, 8);
            true
        }
        PropKind::PlanetOrb => {
            push_prop_sphere(&mut b, MaterialKey::PastelBlue, [0.0, 0.0, 0.0], 1.10, 1.10, 16, 8);
            push_prop_cyl(&mut b, MaterialKey::Gold, [0.0, 0.0, 0.0], 1.84, 0.06, 12);
            true
        }
        PropKind::ModelShip => {
            push_prop_box(&mut b, MaterialKey::WoodDark, [0.0, 0.0, 0.0], [0.48, 0.26, 1.10]);
            push_prop_box(&mut b, MaterialKey::CreamWall, [0.0, 0.48, 0.0], [0.08, 0.85, 0.45]);
            true
        }
        PropKind::Cannonball => {
            push_prop_sphere(&mut b, MaterialKey::SteelDark, [0.0, 0.0, 0.0], 0.56, 0.56, 12, 6);
            true
        }
        PropKind::GolfBall => {
            push_prop_sphere(&mut b, MaterialKey::CreamWall, [0.0, 0.0, 0.0], 0.56, 0.56, 12, 6);
            false
        }
        PropKind::PottedPlant => {
            push_prop_cyl(&mut b, MaterialKey::BridgeRed, [0.0, -0.16, 0.0], 0.52, 0.44, 12);
            push_prop_cyl(&mut b, MaterialKey::BridgeRed, [0.0, 0.04, 0.0], 0.62, 0.10, 12);
            push_prop_cyl(&mut b, MaterialKey::WoodDark, [0.0, 0.08, 0.0], 0.50, 0.04, 12);
            push_prop_sphere(&mut b, MaterialKey::FoliagePine, [0.0, 0.30, 0.0], 0.76, 0.58, 12, 6);
            push_prop_sphere(&mut b, MaterialKey::FoliageApple, [0.0, 0.48, 0.0], 0.54, 0.42, 12, 6);
            push_prop_sphere(&mut b, MaterialKey::FoliagePine, [0.18, 0.28, -0.12], 0.46, 0.40, 10, 5);
            push_prop_sphere(&mut b, MaterialKey::PastelCoral, [-0.22, 0.42, 0.22], 0.15, 0.14, 8, 4);
            push_prop_sphere(&mut b, MaterialKey::PastelYellow, [0.20, 0.46, 0.18], 0.14, 0.13, 8, 4);
            push_prop_sphere(&mut b, MaterialKey::CreamWall, [0.02, 0.56, 0.16], 0.14, 0.13, 8, 4);
            push_prop_sphere(&mut b, MaterialKey::PastelCoral, [-0.10, 0.48, -0.22], 0.13, 0.12, 8, 4);
            true
        }
        PropKind::Instrument => {
            push_prop_cyl(&mut b, MaterialKey::Gold, [0.0, 0.0, 0.0], 0.76, 0.44, 12);
            true
        }
        PropKind::Painting => {
            push_prop_box(&mut b, MaterialKey::Gold, [0.0, 0.0, 0.0], [1.10, 1.30, 0.12]);
            true
        }
        _ => return None,
    };
    Some((b, cast_shadow))
}

fn prebaked_prop_mesh_and_y(kind: PropKind, mc: &MeshCache) -> Option<(&Gd<ArrayMesh>, f32)> {
    Some(match kind {
        PropKind::TrafficCone => (&mc.prop_traffic_cone, -0.36),
        PropKind::TrashCan => (&mc.prop_trash_can, -0.49),
        PropKind::PizzaBox => (&mc.prop_pizza_box, -0.06),
        PropKind::Pumpkin => (&mc.prop_pumpkin, -0.29),
        PropKind::PieTray => (&mc.prop_pie_tray, -0.09),
        PropKind::Skateboard => (&mc.prop_skateboard, -0.08),
        PropKind::Suitcase => (&mc.prop_suitcase, -0.37),
        PropKind::LogBundle => (&mc.prop_log_bundle, -0.32),
        PropKind::SoccerBall => (&mc.prop_soccer_ball, -0.28),
        PropKind::PicnicBasket => (&mc.prop_picnic_basket, -0.26),
        _ => return None,
    })
}

fn bake_prop_scene(
    kind: PropKind,
    mats: &MaterialPalette,
    meshes: &MeshCache,
    phys_mat_cache: &mut HashMap<PropMaterialKey, Gd<PhysicsMaterial>>,
) -> Result<Gd<PackedScene>, String> {
    let slug = prop_kind_slug(kind);
    let (_label, _stunt, _points, mass_kg, _hoardable) = prop_kind_meta(kind);
    let profile = prop_physics_profile(kind);
    let phys_mat = phys_mat_cache
        .entry(profile.material_key())
        .or_insert_with(|| build_prop_physics_material(profile));

    let mut rb = RigidBody3D::new_alloc();
    rb.set_name(&format!("Prop_{kind:?}"));
    rb.set_mass(mass_kg);
    rb.set_gravity_scale(prop_gravity_scale(kind));
    apply_prop_physics_profile(&mut rb, profile, phys_mat);
    rb.set_meta("prop_kind", &slug.to_variant());
    if let Some(shiny) = story_shiny_from_prop_kind(kind) {
        rb.set_meta("story_shiny_id", &shiny.id().to_variant());
    }
    rb.set_meta("_edit_group_", &true.to_variant());

    let (_template_mesh, template_shape) = meshes.prop_template(kind);
    let mut cs = CollisionShape3D::new_alloc();
    cs.set_name("Collision");
    cs.set_shape(&template_shape);
    cs.set_position(Vector3::new(0.0, prop_collider_offset_y(kind), 0.0));
    rb.add_child(&cs);

    let mut visuals = Node3D::new_alloc();
    visuals.set_name("Visuals");
    if let Some((batch, cast_shadow)) = build_chaos_prop_batch(kind) {
        let mesh_path = format!("{CATALOG_MESHES_DIR_RES}/prop_{slug}.res");
        let saved_mesh = save_multi_surface_mesh(&batch, &mesh_path, mats)?;
        let mut mi = MeshInstance3D::new_alloc();
        mi.set_name("Mesh");
        mi.set_mesh(&saved_mesh);
        if !cast_shadow {
            mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
        }
        mi.set_visibility_range_end(PROP_VIS_RANGE_M);
        visuals.add_child(&mi);
    } else if let Some((mesh, y_off)) = prebaked_prop_mesh_and_y(kind, meshes) {
        let mut mi = MeshInstance3D::new_alloc();
        mi.set_name("Mesh");
        mi.set_mesh(mesh);
        mi.set_material_override(&mat_ref(mats, MaterialKey::VertexColorLit));
        mi.set_position(Vector3::new(0.0, y_off, 0.0));
        mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
        mi.set_visibility_range_end(PROP_VIS_RANGE_M);
        visuals.add_child(&mi);
    } else {
        populate_story_prop_visuals(kind, &mut visuals, mats, meshes);
    }
    rb.add_child(&visuals);

    let root: Gd<Node3D> = rb.upcast();
    save_and_free(root, &format!("{PROPS_SCENES_DIR_RES}/prop_{slug}.tscn"))
}

impl CatalogLibrary {
    /// Look up a baked standalone catalogue `.tscn` `PackedScene` by [`CatalogAssetId`].
    pub fn scene(&self, id: CatalogAssetId) -> Result<&Gd<PackedScene>, String> {
        self.assets
            .get(&id)
            .ok_or_else(|| format!("CatalogLibrary: missing baked scene for '{id:?}'"))
    }

    /// Look up a baked standalone chaos prop `.tscn` `PackedScene` by [`PropKind`].
    pub fn prop_scene(&self, kind: PropKind) -> Result<&Gd<PackedScene>, String> {
        self.props
            .get(&kind)
            .ok_or_else(|| format!("CatalogLibrary: missing baked chaos prop for '{kind:?}'"))
    }

    /// Instantiate a catalogue asset from a pure-Rust [`CatalogPlacement`], enforcing strict unit
    /// scale and upright orientation on collidable (`StaticBody3D`) assets.
    pub fn instantiate(
        &self,
        placement: &CatalogPlacement,
        default_name: &str,
    ) -> Result<Gd<Node3D>, String> {
        let scene = self.scene(placement.asset)?;
        instantiate_catalog_scene(scene, placement, default_name)
    }

    /// Instantiate a catalogue asset at an explicit `(pos, rot, scale)` transform (used for outdoor
    /// district trees/boulders and landmark gag pads/pedestals that require authored scale).
    pub fn instantiate_at(
        &self,
        id: CatalogAssetId,
        name: &str,
        pos: Vector3,
        rot: Vector3,
        scale: Vector3,
    ) -> Result<Gd<Node3D>, String> {
        let scene = self.scene(id)?;
        instantiate_scene(scene, name, pos, rot, scale)
    }

    /// Instantiate a chaos prop keeping `RigidBody3D.scale == Vector3::ONE` for Jolt Physics;
    /// non-unit scales are stored in `metadata/prop_scale` for child scaling on attach.
    pub fn instantiate_prop(
        &self,
        kind: PropKind,
        name: &str,
        pos: Vector3,
        yaw: f32,
        scale: f32,
    ) -> Result<Gd<Node3D>, String> {
        let scene = self.prop_scene(kind)?;
        let mut node = instantiate_scene(
            scene,
            name,
            pos,
            Vector3::new(0.0, yaw, 0.0),
            Vector3::ONE,
        )?;
        if (scale - 1.0).abs() > PROP_SCALE_EPSILON {
            node.set_meta("prop_scale", &scale.to_variant());
        }
        Ok(node)
    }

    /// Expand a composite [`CompanionOffset`] recipe around `(anchor_pos, anchor_yaw, anchor_scale)`
    /// into independent sibling `ExtResource` catalogue instances attached directly to `parent`.
    pub fn instantiate_companions(
        &self,
        parent: &mut Gd<Node3D>,
        prefix: &str,
        anchor_pos: Vector3,
        anchor_yaw: f32,
        anchor_scale: f32,
        recipe: &[CompanionOffset],
    ) -> Result<(), String> {
        let named = expand_companion_placements_named(
            prefix,
            [anchor_pos.x, anchor_pos.y, anchor_pos.z],
            anchor_yaw,
            [anchor_scale; 3],
            recipe,
        );
        for (node_name, placement) in &named {
            let child = self.instantiate(placement, node_name)?;
            parent.add_child(&child);
        }
        Ok(())
    }

    /// Expand every separated exterior accessory of a multi-floor business building (`spec`) into
    /// independent sibling `ExtResource` catalogue instances attached directly to `parent`,
    /// grounding ground-level items to the terrain mesh and skipping any that clip roads, rails,
    /// stations, seawalls/boardwalks, water, or neighboring buildings.
    #[allow(clippy::too_many_arguments)]
    pub fn instantiate_exterior_accessories(
        &self,
        parent: &mut Gd<Node3D>,
        prefix: &str,
        anchor_pos: Vector3,
        anchor_yaw: f32,
        spec: &MultiFloorBuildingSpec,
        map: &IslandMap,
        buildings: &BuildingFootprintIndex,
    ) -> Result<(), String> {
        let accessories = exterior_accessories_for_spec(spec);
        let anchor = [anchor_pos.x, anchor_pos.y, anchor_pos.z];
        let owner_xz = [anchor_pos.x, anchor_pos.z];
        for (idx, acc) in accessories.iter().enumerate() {
            let id = catalog_id_for_exterior_accessory(acc.kind);
            let asset_spec = catalog_spec(id);
            let (mut world_pos, world_yaw, mut world_scale) = compose_anchor_transform(
                anchor,
                anchor_yaw,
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
                world_pos[0],
                world_pos[2],
                world_pos[1],
            ) else {
                continue;
            };
            world_pos[1] = final_y;
            if asset_spec.is_collidable() {
                world_scale = [1.0, 1.0, 1.0];
            }
            let placement = CatalogPlacement::new(id, world_pos, world_yaw).with_scale(world_scale);
            let node_name = format!("{prefix}_Acc{:02}_{}", idx + 1, asset_spec.node_class_name());
            let child = self.instantiate(&placement, &node_name)?;
            parent.add_child(&child);
        }
        Ok(())
    }

    /// Bake all 293 standalone catalogue scenes, 45 chaos prop scenes, and all streamable floor
    /// interior scenes in canonical 3-step dependency order.
    pub fn bake_all(mats: &MaterialPalette, meshes: &MeshCache) -> Result<Self, String> {
        for &cat in CatalogCategory::ALL {
            ensure_asset_dir(&cat.scene_dir_res())?;
        }
        ensure_asset_dir(PROPS_SCENES_DIR_RES)?;
        ensure_asset_dir(FLOOR_SCENES_DIR_RES)?;
        ensure_asset_dir(CATALOG_MESHES_DIR_RES)?;
        ensure_asset_dir(INTERIOR_MESHES_DIR_RES)?;

        // Bake shared unit doorway glow card mesh before building shells reference it.
        bake_doorway_glow_card_mesh(mats)?;

        // Step 1: Bake all 266 atomic non-enterable-building catalogue assets.
        let mut assets = HashMap::with_capacity(CatalogAssetId::ALL.len());
        for &id in CatalogAssetId::ALL {
            if is_enterable_building_shell(id) {
                continue;
            }
            let spec = catalog_spec(id);
            let batch = build_interior_catalog_mesh(id)
                .or_else(|| build_outdoor_catalog_mesh(id, meshes))
                .or_else(|| build_landmark_cave_catalog_mesh(id))
                .ok_or_else(|| {
                    format!(
                        "CatalogLibrary: no mesh builder registered for '{id:?}' ('{}')",
                        spec.slug
                    )
                })?;
            let saved_mesh = save_multi_surface_mesh(&batch, &spec.mesh_path(), mats)?;
            let scene = save_catalog_scene(spec, &saved_mesh)?;
            assets.insert(id, scene);
        }

        // Step 2: Bake all 45 dynamic RigidBody3D chaos props.
        let mut props = HashMap::with_capacity(ALL_PROP_KINDS.len());
        let mut phys_mat_cache = HashMap::with_capacity(24);
        for kind in ALL_PROP_KINDS {
            let scene = bake_prop_scene(kind, mats, meshes, &mut phys_mat_cache)?;
            props.insert(kind, scene);
        }

        // Step 3: Bake all 27 enterable building shells and their streamable floor scenes
        // (referencing Step 1 catalogue scenes for every floor's separated `Objects` container).
        let mut catalog = Self { assets, props };
        let mut building_scenes = HashMap::with_capacity(27);

        let house_ceiling_top = NEIGHBORHOOD_HOUSE_CAVITY.ceiling_y_m() + SHELL_CEILING_SLAB_THICK_M;
        let house_upper = Some((
            Vector3::new(0.0, house_ceiling_top + 1.15, 0.0),
            Vector3::new(
                NEIGHBORHOOD_HOUSE_CAVITY.width_m,
                2.30,
                NEIGHBORHOOD_HOUSE_CAVITY.depth_m,
            ),
        ));
        for (id, mesh, seed) in [
            (CatalogAssetId::NeighborhoodHouseCream, &meshes.sub_house, 0xD157_0101_u64),
            (CatalogAssetId::NeighborhoodHouseYellow, &meshes.sub_house_yellow, 0xD157_0102),
            (CatalogAssetId::NeighborhoodHouseBlue, &meshes.sub_house_blue, 0xD157_0103),
            (CatalogAssetId::NeighborhoodHouseMint, &meshes.sub_house_mint, 0xD157_0104),
        ] {
            let scene = bake_enterable_district_building_shell(
                id,
                mesh,
                NEIGHBORHOOD_HOUSE_CAVITY,
                house_upper,
                BuildingArchetype::NeighborhoodHouse,
                seed,
                true,
                mats,
                &catalog,
            )?;
            building_scenes.insert(id, scene);
        }

        let shed_ceiling_top = FARM_SHED_CAVITY.ceiling_y_m() + SHELL_CEILING_SLAB_THICK_M;
        let farm_shed = bake_enterable_district_building_shell(
            CatalogAssetId::FarmShed,
            &meshes.farm_shed,
            FARM_SHED_CAVITY,
            Some((
                Vector3::new(0.0, shed_ceiling_top + 0.80, 0.0),
                Vector3::new(FARM_SHED_CAVITY.width_m, 1.60, FARM_SHED_CAVITY.depth_m),
            )),
            BuildingArchetype::FarmSiloShed,
            0xD157_0401,
            true,
            mats,
            &catalog,
        )?;
        building_scenes.insert(CatalogAssetId::FarmShed, farm_shed);

        let center_hoard = ExclusionBox::from_center_size([0.0, 0.9, 0.0], [2.4, 2.2, 2.4]);
        let landmark_shells: [(CatalogAssetId, BuildingArchetype, u64, Vec<ExclusionBox>); 7] = [
            (
                CatalogAssetId::SuburbanHouseYellow,
                BuildingArchetype::SuburbanHouse,
                0x5052_0101,
                vec![center_hoard],
            ),
            (
                CatalogAssetId::SuburbanHouseBlue,
                BuildingArchetype::SuburbanHouse,
                0x5052_0102,
                Vec::new(),
            ),
            (
                CatalogAssetId::SuburbanHouseMint,
                BuildingArchetype::SuburbanHouse,
                0x5052_0103,
                Vec::new(),
            ),
            (
                CatalogAssetId::LogCabin,
                BuildingArchetype::LogCabin,
                0x5052_0001,
                vec![center_hoard],
            ),
            (
                CatalogAssetId::StripShopBlue,
                BuildingArchetype::StripShopGrocery,
                0x5052_0201,
                vec![
                    ExclusionBox::from_center_size([-3.0, 1.2, 0.5], [1.4, 2.4, 1.4]),
                    ExclusionBox::from_center_size([2.0, 1.2, 0.5], [1.4, 2.4, 1.4]),
                    ExclusionBox::from_center_size([0.0, 0.9, 2.0], [1.6, 1.8, 1.8]),
                ],
            ),
            (
                CatalogAssetId::StripShopYellow,
                BuildingArchetype::StripShopCafe,
                0x5052_0202,
                vec![
                    ExclusionBox::from_center_size([-2.0, 1.2, 0.5], [1.4, 2.4, 1.4]),
                    ExclusionBox::from_center_size([2.0, 1.2, 0.5], [1.4, 2.4, 1.4]),
                ],
            ),
            (
                CatalogAssetId::StripShopCoral,
                BuildingArchetype::StripShopBoutique,
                0x5052_0203,
                vec![
                    ExclusionBox::from_center_size([0.5, 0.9, -2.0], [2.6, 2.2, 2.6]),
                    ExclusionBox::from_center_size([-1.0, 1.2, 0.5], [1.4, 2.4, 1.4]),
                ],
            ),
        ];
        for (id, arch, seed, exclusions) in landmark_shells {
            let scene = bake_landmark_building_shell(id, arch, seed, exclusions, mats, &catalog)?;
            building_scenes.insert(id, scene);
        }

        let business_shells: [(&MultiFloorBuildingSpec, CatalogAssetId, &Gd<ArrayMesh>, &Gd<ArrayMesh>, bool); 6] = [
            (
                &business_building_spec(BusinessBuildingStyle::UrbanMidriseBrick),
                CatalogAssetId::UrbanMidriseBrick,
                &meshes.urban_midrise_brick,
                &meshes.urban_midrise_brick_glass,
                true,
            ),
            (
                &business_building_spec(BusinessBuildingStyle::UrbanMidriseCream),
                CatalogAssetId::UrbanMidriseCream,
                &meshes.urban_midrise_cream,
                &meshes.urban_midrise_cream_glass,
                true,
            ),
            (
                &business_building_spec(BusinessBuildingStyle::UrbanMidriseEco),
                CatalogAssetId::UrbanMidriseEco,
                &meshes.urban_midrise_eco,
                &meshes.urban_midrise_eco_glass,
                true,
            ),
            (
                &business_building_spec(BusinessBuildingStyle::MegaBlockArtDeco),
                CatalogAssetId::MegaBlockArtDeco,
                &meshes.mega_block_art_deco,
                &meshes.mega_block_art_deco_glass,
                false,
            ),
            (
                &business_building_spec(BusinessBuildingStyle::MegaBlockSlate),
                CatalogAssetId::MegaBlockSlate,
                &meshes.mega_block_slate,
                &meshes.mega_block_slate_glass,
                false,
            ),
            (
                &business_building_spec(BusinessBuildingStyle::MegaBlockGlass),
                CatalogAssetId::MegaBlockGlass,
                &meshes.mega_block_glass,
                &meshes.mega_block_glass_glass,
                false,
            ),
        ];
        for (bspec, id, opaque_mesh, glass_mesh, cast_shadow) in business_shells {
            let vis = catalog_spec(id).visibility_range_end_m;
            let scene = bake_multi_floor_building_shell(
                id,
                bspec,
                opaque_mesh,
                Some(glass_mesh),
                cast_shadow,
                vis,
                DISTRICT_INTERIOR_VIS_RANGE_M,
                mats,
                &catalog,
            )?;
            building_scenes.insert(id, scene);
        }

        for (i, &(_x, _z, w, h)) in SKYLINE_SPIRES.iter().enumerate() {
            let idx = i + 1;
            let id = skyline_tower_catalog_id(idx)
                .ok_or_else(|| format!("Unexpected skyline spire index {idx}"))?;
            let style = BusinessBuildingStyle::HIGHRISE_STYLES[i % 3];
            let bspec = skyline_tower_spec(idx, style, w, h);
            let bufs = build_business_shell_buffers(&bspec);
            let mut shell_mesh = bufs.opaque.to_array_mesh();
            let saved_shell = save_resource(
                &mut shell_mesh,
                &format!("{CATALOG_MESHES_DIR_RES}/{}_shell.res", bspec.slug),
            )?;
            let saved_glass = if bufs.glass.is_empty() {
                None
            } else {
                let mut glass_mesh = bufs.glass.to_array_mesh();
                Some(save_resource(
                    &mut glass_mesh,
                    &format!("{CATALOG_MESHES_DIR_RES}/{}_glass.res", bspec.slug),
                )?)
            };
            let scene = bake_multi_floor_building_shell(
                id,
                &bspec,
                &saved_shell,
                saved_glass.as_ref(),
                false,
                SKYLINE_EXTERIOR_VIS_RANGE_M,
                SKYLINE_INTERIOR_GLOW_VIS_RANGE_M,
                mats,
                &catalog,
            )?;
            building_scenes.insert(id, scene);
        }

        catalog.assets.extend(building_scenes);
        if catalog.assets.len() != CatalogAssetId::ALL.len() {
            return Err(format!(
                "CatalogLibrary baked {} scenes, expected {}",
                catalog.assets.len(),
                CatalogAssetId::ALL.len()
            ));
        }

        Ok(catalog)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::catalog::outdoor_meshes::build_outdoor_catalog_mesh_pure;

    #[test]
    fn every_catalog_asset_id_has_exactly_one_canonical_mesh_or_shell_owner() {
        let mut interior_n = 0usize;
        let mut outdoor_n = 0usize;
        let mut landmark_cave_n = 0usize;
        let mut building_n = 0usize;

        for &id in CatalogAssetId::ALL {
            let is_bldg = is_enterable_building_shell(id);
            let has_int = build_interior_catalog_mesh(id).is_some();
            let has_out = build_outdoor_catalog_mesh_pure(id).is_some();
            let has_lc = build_landmark_cave_catalog_mesh(id).is_some();
            let owners = usize::from(is_bldg)
                + usize::from(has_int)
                + usize::from(has_out)
                + usize::from(has_lc);
            assert_eq!(
                owners, 1,
                "CatalogAssetId::{id:?} must have exactly 1 owner (bldg={is_bldg}, int={has_int}, out={has_out}, lc={has_lc})"
            );
            if is_bldg {
                building_n += 1;
            } else if has_int {
                interior_n += 1;
            } else if has_out {
                outdoor_n += 1;
            } else {
                landmark_cave_n += 1;
            }
        }
        assert_eq!(building_n, 27);
        assert_eq!(interior_n + outdoor_n + landmark_cave_n + building_n, CatalogAssetId::ALL.len());
    }

    #[test]
    fn exterior_accessories_map_cleanly_and_keep_unit_scale_on_collidables() {
        for &style in BusinessBuildingStyle::ALL {
            let spec = business_building_spec(style);
            for acc in exterior_accessories_for_spec(&spec) {
                let id = catalog_id_for_exterior_accessory(acc.kind);
                let cspec = catalog_spec(id);
                if cspec.is_collidable() {
                    assert!(
                        (acc.scale - 1.0).abs() < 1e-4,
                        "{style:?} collidable accessory {id:?} must have unit scale, got {}",
                        acc.scale
                    );
                }
            }
        }
    }

    #[test]
    fn chaos_prop_consolidated_batches_have_valid_geometry_and_clean_decompositions() {
        // GlassCase must be base-free 0.88 x 0.65 x 0.88 centered at y = 0.
        let (glass_batch, glass_shadow) =
            build_chaos_prop_batch(PropKind::GlassCase).expect("GlassCase batch");
        assert!(!glass_shadow);
        let (gmin, gmax) = glass_batch.aabb().expect("GlassCase AABB");
        assert!((gmax[0] - gmin[0] - 0.88).abs() < 1e-3);
        assert!((gmax[1] - gmin[1] - 0.65).abs() < 1e-3);
        assert!((gmax[2] - gmin[2] - 0.88).abs() < 1e-3);
        assert!((gmin[1] - (-0.325)).abs() < 1e-3);

        // VelvetStanchion must have no horizontal floating rope protruding past x = ±0.25.
        let (stanchion_batch, _) =
            build_chaos_prop_batch(PropKind::VelvetStanchion).expect("VelvetStanchion batch");
        let (smin, smax) = stanchion_batch.aabb().expect("VelvetStanchion AABB");
        assert!(
            smin[0] >= -0.25 && smax[0] <= 0.25,
            "VelvetStanchion must not include floating rope: x=[{}, {}]",
            smin[0],
            smax[0]
        );

        // All 25 primitive-consolidated props build valid non-empty batches.
        let mut count = 0usize;
        for kind in ALL_PROP_KINDS {
            if let Some((batch, _)) = build_chaos_prop_batch(kind) {
                assert!(!batch.is_empty(), "Empty chaos prop batch for {kind:?}");
                assert!(batch.aabb().is_some(), "Missing AABB for {kind:?}");
                count += 1;
            }
        }
        assert_eq!(count, 25);
    }
}
