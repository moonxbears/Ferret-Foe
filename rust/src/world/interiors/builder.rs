//! Thin Godot scene builder realizing pure-Rust `InteriorPlan` blueprints into separated
//! pure-architecture multi-surface `ArchMesh` + `InteriorCollision` (walls & stairs only),
//! individual standalone catalogue `Objects` (`ExtResource` `.tscn` instances), optional
//! `WorldStreamer`-managed interior lighting, and world-space `PropSpawn` descriptors.
//!
//! Single canonical realization owner for both streamable building floor scenes
//! (`res://scenes/world/interiors/`) and bespoke hero landmark room interiors (`builders/*.rs`).

use crate::world::baker::ensure_asset_dir;
use crate::world::buildings::elevator::{
    ElevatorMaterial, FloorElevatorPlan, build_floor_elevator,
    elevator_cutout_exclusion_in_tier_space, elevator_exclusion_box_in_tier_space,
};
use crate::world::buildings::stairwell::{
    FloorStairwellPlan, StairMaterial, build_floor_stairwell,
    stairwell_cutout_exclusion_in_tier_space, stairwell_exclusion_box_in_tier_space,
};
use crate::world::buildings::{BusinessBuildingStyle, MultiFloorBuildingSpec};
use crate::world::builders::{PropKind, PropSpawn, local_to_world};
use crate::world::catalog::mesh_util::{
    DOORWAY_GLOW_CARD_MESH_RES, bake_doorway_glow_card_mesh, batch_to_array_mesh,
    save_multi_surface_mesh,
};
use crate::world::catalog::{
    CatalogLibrary, CatalogMeshBatch, material_key_for_interior, push_oriented_tiled_box,
    save_packed_scene, uv_scale_for_material_key,
};
use crate::world::interiors::{
    BuildingArchetype, FLOOR_INLAY_TOP_M, InteriorMaterial, InteriorPlan, InteriorSpec, LightTone,
    PartShape, generate_interior,
};
use crate::world::landmarks::LandmarkId;
use crate::world::materials::{MaterialKey, MaterialPalette};
use godot::builtin::{PackedFloat32Array, PackedStringArray};
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::light_3d::Param as LightParam;
use godot::classes::reflection_probe::{AmbientMode, UpdateMode as ProbeUpdateMode};
use godot::classes::{
    ArrayMesh, BoxShape3D, CollisionShape3D, MeshInstance3D, Node3D, OmniLight3D, ReflectionProbe,
    ResourceLoader, StaticBody3D,
};
use godot::prelude::*;
use std::collections::HashMap;

pub use crate::world::catalog::{FLOOR_SCENES_DIR_RES, INTERIOR_MESHES_DIR_RES};

/// Visibility cull distance for district building interiors (~250+ island instances).
pub const DISTRICT_INTERIOR_VIS_RANGE_M: f32 = 85.0;
/// Visibility cull distance for hero landmark building interiors.
pub const LANDMARK_INTERIOR_VIS_RANGE_M: f32 = 150.0;

const INTERIOR_CYL_SEGS: usize = 10;
const INTERIOR_SPHERE_SEGS: usize = 14;
const INTERIOR_SPHERE_RINGS: usize = 8;
const LARGE_ROOM_LIGHT_SPLIT_M: f32 = 14.0;
const LARGE_ROOM_LIGHT_OFFSET_FRAC: f32 = 0.26;
const LARGE_ROOM_LIGHT_ENERGY_SCALE: f32 = 0.72;
const INTERIOR_LIGHT_HEIGHT_FRAC: f32 = 0.56;
const INTERIOR_LIGHT_ATTENUATION: f32 = 0.85;
const INTERIOR_LIGHT_SPECULAR: f32 = 0.12;
const INTERIOR_LIGHT_SIZE_M: f32 = 0.35;
const DOORWAY_GLOW_COLOR_RGB: [f32; 3] = [1.0, 0.74, 0.30];
const DOORWAY_GLOW_ENERGY: f32 = 1.85;
const DOORWAY_GLOW_RANGE_M: f32 = 9.5;
const DOORWAY_GLOW_ATTENUATION: f32 = 1.0;
const DOORWAY_GLOW_SPECULAR: f32 = 0.15;
const DOORWAY_GLOW_HEIGHT_FRAC: f32 = 0.72;
const DOORWAY_GLOW_INSET_M: f32 = 0.22;
const DOORWAY_GLOW_FADE_BEGIN_M: f32 = 55.0;
const DOORWAY_GLOW_FADE_LENGTH_M: f32 = 18.0;
const DOORWAY_GLOW_CARD_VIS_RANGE_M: f32 = DISTRICT_INTERIOR_VIS_RANGE_M;
/// Thin floor bounce card thickness (`[0.0125, 0.0145]`), strictly above `FLOOR_INLAY_TOP_M`
/// (`0.012 m`) and strictly below `FLOOR_MAT_BOTTOM_Y_M` (`0.015 m`).
const DOORWAY_GLOW_FLOOR_THICK_M: f32 = 0.002;
const DOORWAY_GLOW_FLOOR_Y_OFFSET_M: f32 =
    FLOOR_INLAY_TOP_M + 0.0005 + DOORWAY_GLOW_FLOOR_THICK_M * 0.5;
const MIN_COLLIDER_EXTENT_M: f32 = 0.04;
const PROP_SURFACE_PAD_M: f32 = 0.02;

/// Map a Godot-free `InteriorMaterial` token to its canonical `MaterialKey` palette slot.
pub const fn interior_material_key(mat: InteriorMaterial) -> MaterialKey {
    material_key_for_interior(mat)
}

/// Physical UV tile repeat length in meters for each interior material.
pub const fn uv_scale_for_material(mat: InteriorMaterial) -> f32 {
    uv_scale_for_material_key(material_key_for_interior(mat))
}

/// Pure-Rust lighting mood parameters derived from `LightTone` for `InteriorFillLight` & `InteriorProbe`.
#[derive(Debug, Clone, Copy, PartialEq)]
struct InteriorLightProfile {
    fill_rgb: [f32; 3],
    fill_energy: f32,
    probe_ambient_rgb: [f32; 3],
    probe_ambient_energy: f32,
    probe_intensity: f32,
}

const fn light_tone_profile(tone: LightTone) -> InteriorLightProfile {
    match tone {
        LightTone::WarmCozy => InteriorLightProfile {
            fill_rgb: [1.0, 0.78, 0.42],
            fill_energy: 0.88,
            probe_ambient_rgb: [1.0, 0.80, 0.44],
            probe_ambient_energy: 0.42,
            probe_intensity: 0.84,
        },
        LightTone::GoldenHearth => InteriorLightProfile {
            fill_rgb: [1.0, 0.74, 0.36],
            fill_energy: 0.96,
            probe_ambient_rgb: [1.0, 0.76, 0.40],
            probe_ambient_energy: 0.44,
            probe_intensity: 0.86,
        },
        LightTone::NeutralCommercial => InteriorLightProfile {
            fill_rgb: [1.0, 0.96, 0.90],
            fill_energy: 0.64,
            probe_ambient_rgb: [0.98, 0.95, 0.90],
            probe_ambient_energy: 0.32,
            probe_intensity: 0.78,
        },
        LightTone::CoolClean => InteriorLightProfile {
            fill_rgb: [0.90, 0.95, 1.0],
            fill_energy: 0.60,
            probe_ambient_rgb: [0.90, 0.94, 0.99],
            probe_ambient_energy: 0.30,
            probe_intensity: 0.76,
        },
    }
}

/// Compute local XZ fill-light positions and per-light energy scale for an interior hall.
/// Larger halls (`width >= 14 m` or `depth >= 14 m`) split into two balanced fill positions
/// along the longer axis so grand rooms stay evenly lit without blowing out the center.
fn fill_light_layout(plan: &InteriorPlan) -> (Vec<[f32; 2]>, f32) {
    if plan.inner_width_m >= LARGE_ROOM_LIGHT_SPLIT_M
        || plan.inner_depth_m >= LARGE_ROOM_LIGHT_SPLIT_M
    {
        if plan.inner_width_m >= plan.inner_depth_m {
            let dx = plan.inner_width_m * LARGE_ROOM_LIGHT_OFFSET_FRAC;
            (vec![[-dx, 0.0], [dx, 0.0]], LARGE_ROOM_LIGHT_ENERGY_SCALE)
        } else {
            let dz = plan.inner_depth_m * LARGE_ROOM_LIGHT_OFFSET_FRAC;
            (vec![[0.0, -dz], [0.0, dz]], LARGE_ROOM_LIGHT_ENERGY_SCALE)
        }
    } else {
        (vec![[0.0, 0.0]], 1.0)
    }
}

/// Map a Godot-free `StairMaterial` token to its canonical `MaterialKey` palette slot.
pub const fn stair_material_key(mat: StairMaterial) -> MaterialKey {
    match mat {
        StairMaterial::ConcreteSlab => MaterialKey::Stone,
        StairMaterial::WarmPlaster => MaterialKey::CreamWall,
        StairMaterial::TreadWood => MaterialKey::HardwoodFloor,
        StairMaterial::SteelStringer => MaterialKey::WainscotWood,
        StairMaterial::BrassRail => MaterialKey::BrassTrim,
        StairMaterial::ExpressGlow => MaterialKey::WarmLampGlow,
        StairMaterial::ExpressMetal => MaterialKey::Steel,
    }
}

/// Choose the canonical UV repeat scale in meters for a stairwell structural material.
pub const fn uv_scale_for_stair_material(mat: StairMaterial) -> f32 {
    match mat {
        StairMaterial::ConcreteSlab | StairMaterial::WarmPlaster => 2.2,
        StairMaterial::TreadWood | StairMaterial::SteelStringer => 1.6,
        StairMaterial::BrassRail | StairMaterial::ExpressMetal | StairMaterial::ExpressGlow => 1.0,
    }
}

/// Map a Godot-free `ElevatorMaterial` token to its canonical `MaterialKey` palette slot.
pub const fn elevator_material_key(mat: ElevatorMaterial) -> MaterialKey {
    match mat {
        ElevatorMaterial::ShaftConcrete => MaterialKey::CreamWall,
        ElevatorMaterial::ShaftMarble => MaterialKey::MarbleTile,
        ElevatorMaterial::ShaftDarkStone => MaterialKey::StoneDark,
        ElevatorMaterial::ShaftBrass => MaterialKey::BrassTrim,
        ElevatorMaterial::ShaftGlow => MaterialKey::WarmLampGlow,
    }
}

/// Choose the canonical UV repeat scale in meters for an elevator hoistway material.
pub const fn uv_scale_for_elevator_material(mat: ElevatorMaterial) -> f32 {
    match mat {
        ElevatorMaterial::ShaftConcrete => 2.2,
        ElevatorMaterial::ShaftMarble | ElevatorMaterial::ShaftDarkStone => 1.8,
        ElevatorMaterial::ShaftBrass | ElevatorMaterial::ShaftGlow => 1.0,
    }
}

/// Batch ONLY pure interior architecture (`partitions`, `floor_patches`, and `arch_trim`) into a
/// deterministic multi-surface `CatalogMeshBatch` (zero furniture, decor, or lighting fixtures).
pub fn batch_interior_meshes(plan: &InteriorPlan) -> CatalogMeshBatch {
    batch_interior_meshes_offset(plan, [0.0, 0.0], None, None)
}

/// Batch pure interior architecture shifted horizontally by `offset_xz` plus optional stairwell
/// slabs/stairs and elevator hoistway walls/trim (already in building-local XZ) into one batch.
pub fn batch_interior_meshes_offset(
    plan: &InteriorPlan,
    offset_xz: [f32; 2],
    stairwell: Option<&FloorStairwellPlan>,
    elevator: Option<&FloorElevatorPlan>,
) -> CatalogMeshBatch {
    let mut batch = CatalogMeshBatch::new();
    let [ox, oz] = offset_xz;

    for wall in &plan.partitions {
        let key = interior_material_key(wall.material);
        batch.push_tiled_box(
            key,
            [wall.pos[0] + ox, wall.pos[1], wall.pos[2] + oz],
            wall.size,
            [0.0, 0.0, 0.0],
        );
    }

    for patch in &plan.floor_patches {
        let key = interior_material_key(patch.material);
        batch.push_tiled_box(
            key,
            [patch.pos[0] + ox, patch.pos[1], patch.pos[2] + oz],
            patch.size,
            [0.0, 0.0, 0.0],
        );
    }

    for trim in &plan.arch_trim {
        let key = interior_material_key(trim.material);
        let pos = [trim.pos[0] + ox, trim.pos[1], trim.pos[2] + oz];
        match trim.shape {
            PartShape::Box => {
                batch.push_tiled_box(key, pos, trim.size, [0.0, trim.yaw_rad, 0.0]);
            }
            PartShape::Cylinder => {
                let radius = ((trim.size[0] + trim.size[2]) * 0.25).max(0.02);
                let height = trim.size[1].max(0.02);
                batch.standard(key).push_cylinder(
                    pos,
                    radius,
                    radius,
                    height,
                    INTERIOR_CYL_SEGS,
                    [0.0, trim.yaw_rad, 0.0],
                    true,
                    true,
                );
            }
            PartShape::Sphere => {
                let radius = ((trim.size[0] + trim.size[2]) * 0.25).max(0.02);
                let height = trim.size[1].max(0.02);
                batch.standard(key).push_sphere_colored(
                    pos,
                    radius,
                    height,
                    INTERIOR_SPHERE_SEGS,
                    INTERIOR_SPHERE_RINGS,
                    None,
                    None,
                );
            }
        }
    }

    if let Some(sw) = stairwell {
        for piece in sw.slab_panels.iter().chain(sw.stair_parts.iter()) {
            let key = stair_material_key(piece.material);
            let tile_m = uv_scale_for_stair_material(piece.material);
            let buf = batch.standard(key);
            push_oriented_tiled_box(buf, piece.pos, piece.size, piece.rot_yxz_rad, tile_m, false);
        }
    }

    if let Some(el) = elevator {
        for piece in &el.parts {
            let key = elevator_material_key(piece.material);
            let tile_m = uv_scale_for_elevator_material(piece.material);
            let buf = batch.standard(key);
            push_oriented_tiled_box(buf, piece.pos, piece.size, piece.rot_yxz_rad, tile_m, false);
        }
    }

    batch
}

fn append_box_collider(
    body: &mut Gd<StaticBody3D>,
    name: &str,
    pos: [f32; 3],
    size: [f32; 3],
    rot_yxz_rad: [f32; 3],
    collidable: bool,
) {
    if !collidable {
        return;
    }
    if size[0] < MIN_COLLIDER_EXTENT_M
        || size[1] < MIN_COLLIDER_EXTENT_M
        || size[2] < MIN_COLLIDER_EXTENT_M
    {
        return;
    }
    let mut shape = BoxShape3D::new_gd();
    shape.set_size(Vector3::new(size[0], size[1], size[2]));
    let mut cs = CollisionShape3D::new_alloc();
    cs.set_name(name);
    cs.set_position(Vector3::new(pos[0], pos[1], pos[2]));
    if rot_yxz_rad[0].abs() > 1e-4 || rot_yxz_rad[1].abs() > 1e-4 || rot_yxz_rad[2].abs() > 1e-4 {
        cs.set_rotation(Vector3::new(rot_yxz_rad[0], rot_yxz_rad[1], rot_yxz_rad[2]));
    }
    cs.set_shape(&shape);
    body.add_child(&cs);
}

fn append_compound_collision(arch_root: &mut Gd<Node3D>, plan: &InteriorPlan) {
    append_compound_collision_offset(arch_root, plan, [0.0, 0.0], None, None);
}

/// Attach `InteriorCollision` (`StaticBody3D`) holding ONLY pure architectural partition wall
/// (`WallCol_*`), stairwell (`StairCol_*`), and elevator hoistway (`ElevCol_*`) colliders —
/// never furniture colliders (`FurnCol_*`).
fn append_compound_collision_offset(
    arch_root: &mut Gd<Node3D>,
    plan: &InteriorPlan,
    offset_xz: [f32; 2],
    stairwell: Option<&FloorStairwellPlan>,
    elevator: Option<&FloorElevatorPlan>,
) {
    let mut body = StaticBody3D::new_alloc();
    body.set_name("InteriorCollision");
    let mut idx = 0usize;
    let [ox, oz] = offset_xz;

    if let Some(sw) = stairwell {
        for piece in sw.slab_panels.iter().chain(sw.stair_parts.iter()) {
            if piece.collidable {
                append_box_collider(
                    &mut body,
                    &piece.name,
                    piece.pos,
                    piece.size,
                    piece.rot_yxz_rad,
                    true,
                );
                idx += 1;
            }
        }
    }

    if let Some(el) = elevator {
        for piece in &el.parts {
            if piece.collidable {
                append_box_collider(
                    &mut body,
                    &piece.name,
                    piece.pos,
                    piece.size,
                    piece.rot_yxz_rad,
                    true,
                );
                idx += 1;
            }
        }
    }

    for wall in &plan.partitions {
        if !wall.collidable {
            continue;
        }
        if wall.size[0] < MIN_COLLIDER_EXTENT_M
            || wall.size[1] < MIN_COLLIDER_EXTENT_M
            || wall.size[2] < MIN_COLLIDER_EXTENT_M
        {
            continue;
        }
        idx += 1;
        let mut shape = BoxShape3D::new_gd();
        shape.set_size(Vector3::new(wall.size[0], wall.size[1], wall.size[2]));
        let mut cs = CollisionShape3D::new_alloc();
        cs.set_name(&format!("WallCol_{idx:02}"));
        cs.set_position(Vector3::new(wall.pos[0] + ox, wall.pos[1], wall.pos[2] + oz));
        cs.set_shape(&shape);
        body.add_child(&cs);
    }

    arch_root.add_child(&body);
}

fn make_interior_fill_light(
    pos: Vector3,
    color: Color,
    energy: f32,
    range_m: f32,
) -> Gd<OmniLight3D> {
    let mut fill = OmniLight3D::new_alloc();
    fill.set_name("InteriorFillLight");
    fill.set_position(pos);
    fill.set_color(color);
    fill.set_param(LightParam::ENERGY, energy);
    fill.set_param(LightParam::RANGE, range_m);
    fill.set_param(LightParam::ATTENUATION, INTERIOR_LIGHT_ATTENUATION);
    fill.set_param(LightParam::SPECULAR, INTERIOR_LIGHT_SPECULAR);
    fill.set_param(LightParam::SIZE, INTERIOR_LIGHT_SIZE_M);
    fill.set_shadow(false);
    fill
}

fn doorway_glow_light_pos(inner_depth_m: f32, floor_y_m: f32, door_h_m: f32) -> [f32; 3] {
    let z = (inner_depth_m * 0.5 - DOORWAY_GLOW_INSET_M).max(0.0);
    [0.0, floor_y_m + door_h_m * DOORWAY_GLOW_HEIGHT_FRAC, z]
}

fn make_doorway_glow_light(pos: Vector3) -> Gd<OmniLight3D> {
    let mut glow = OmniLight3D::new_alloc();
    glow.set_name("DoorwayGlowLight");
    glow.set_position(pos);
    glow.set_color(Color::from_rgb(
        DOORWAY_GLOW_COLOR_RGB[0],
        DOORWAY_GLOW_COLOR_RGB[1],
        DOORWAY_GLOW_COLOR_RGB[2],
    ));
    glow.set_param(LightParam::ENERGY, DOORWAY_GLOW_ENERGY);
    glow.set_param(LightParam::RANGE, DOORWAY_GLOW_RANGE_M);
    glow.set_param(LightParam::ATTENUATION, DOORWAY_GLOW_ATTENUATION);
    glow.set_param(LightParam::SPECULAR, DOORWAY_GLOW_SPECULAR);
    glow.set_shadow(false);
    glow.set_enable_distance_fade(true);
    glow.set_distance_fade_begin(DOORWAY_GLOW_FADE_BEGIN_M);
    glow.set_distance_fade_length(DOORWAY_GLOW_FADE_LENGTH_M);
    glow
}

fn load_or_bake_doorway_glow_card_mesh(mats: &MaterialPalette) -> Result<Gd<ArrayMesh>, String> {
    let mut loader = ResourceLoader::singleton();
    if loader.exists(DOORWAY_GLOW_CARD_MESH_RES)
        && let Some(mesh) = loader
            .load(DOORWAY_GLOW_CARD_MESH_RES)
            .and_then(|res| res.try_cast::<ArrayMesh>().ok())
    {
        return Ok(mesh);
    }
    bake_doorway_glow_card_mesh(mats)
}

/// Attach a zero-light-cost emissive `WarmLampGlow` doorway transom strip and soft entry floor
/// bounce card as a sibling `DoorwayGlow` node on district building shells using the shared
/// compressed `.res` unit card mesh (`res://assets/world/meshes/catalog/doorway_glow_card.res`)
/// with zero inline `PrimitiveMesh` sub-resources and zero `material_override`.
#[allow(clippy::too_many_arguments)]
pub fn attach_doorway_warm_glow_cards(
    parent: &mut Gd<Node3D>,
    floor_y_m: f32,
    depth_m: f32,
    door_w_m: f32,
    door_h_m: f32,
    wall_thick_m: f32,
    vis_range_end_m: f32,
    mats: &MaterialPalette,
) {
    let card_mesh = match load_or_bake_doorway_glow_card_mesh(mats) {
        Ok(mesh) => mesh,
        Err(err) => {
            godot_error!("Failed to load or bake doorway glow card mesh: {err}");
            return;
        }
    };
    let inner_front_z = depth_m * 0.5 - wall_thick_m;
    let vis_end = if vis_range_end_m > 0.0 {
        vis_range_end_m
    } else {
        DOORWAY_GLOW_CARD_VIS_RANGE_M
    };

    let mut glow_root = Node3D::new_alloc();
    glow_root.set_name("DoorwayGlow");

    let mut transom = MeshInstance3D::new_alloc();
    transom.set_name("DoorwayTransomGlow");
    transom.set_mesh(&card_mesh);
    transom.set_scale(Vector3::new((door_w_m * 0.80).max(1.0), 0.10, 0.24));
    transom.set_position(Vector3::new(
        0.0,
        floor_y_m + door_h_m - 0.08,
        inner_front_z - 0.20,
    ));
    transom.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    transom.set_visibility_range_end(vis_end);
    glow_root.add_child(&transom);

    let mut bounce = MeshInstance3D::new_alloc();
    bounce.set_name("DoorwayEntryBounce");
    bounce.set_mesh(&card_mesh);
    bounce.set_scale(Vector3::new(
        (door_w_m * 0.84).max(1.0),
        DOORWAY_GLOW_FLOOR_THICK_M,
        0.95,
    ));
    bounce.set_position(Vector3::new(
        0.0,
        floor_y_m + DOORWAY_GLOW_FLOOR_Y_OFFSET_M,
        inner_front_z - 0.58,
    ));
    bounce.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    bounce.set_visibility_range_end(vis_end);
    glow_root.add_child(&bounce);

    parent.add_child(&glow_root);
}

fn attach_room_lighting_offset(
    parent: &mut Gd<Node3D>,
    plan: &InteriorPlan,
    floor_y_m: f32,
    door_h_m: f32,
    offset_xz: [f32; 2],
    include_doorway_glow: bool,
) {
    let profile = light_tone_profile(plan.light_tone);
    let [ox, oz] = offset_xz;
    let probe_center = Vector3::new(ox, floor_y_m + plan.clear_height_m * 0.55, oz);
    let probe_size = Vector3::new(
        plan.inner_width_m + 0.6,
        plan.clear_height_m + 0.8,
        plan.inner_depth_m + 0.6,
    );

    let mut probe = ReflectionProbe::new_alloc();
    probe.set_name("InteriorProbe");
    probe.set_position(probe_center);
    probe.set_size(probe_size);
    probe.set_update_mode(ProbeUpdateMode::ONCE);
    probe.set_as_interior(true);
    probe.set_enable_box_projection(true);
    probe.set_ambient_mode(AmbientMode::COLOR);
    probe.set_ambient_color(Color::from_rgb(
        profile.probe_ambient_rgb[0],
        profile.probe_ambient_rgb[1],
        profile.probe_ambient_rgb[2],
    ));
    probe.set_ambient_color_energy(profile.probe_ambient_energy);
    probe.set_intensity(profile.probe_intensity);
    probe.set_enable_shadows(false);
    parent.add_child(&probe);

    let fill_color = Color::from_rgb(
        profile.fill_rgb[0],
        profile.fill_rgb[1],
        profile.fill_rgb[2],
    );
    let (offsets, energy_scale) = fill_light_layout(plan);
    let fill_y = floor_y_m + plan.clear_height_m * INTERIOR_LIGHT_HEIGHT_FRAC;
    let max_dim = probe_size.x.max(probe_size.y).max(probe_size.z);
    let range_m = if offsets.len() > 1 {
        (max_dim * 0.72).max(8.5)
    } else {
        max_dim * 0.95
    };
    let fill_energy = profile.fill_energy * energy_scale;

    for (idx, [lx, lz]) in offsets.into_iter().enumerate() {
        let light = make_interior_fill_light(
            Vector3::new(ox + lx, fill_y, oz + lz),
            fill_color,
            fill_energy,
            range_m,
        );
        if idx == 0 {
            parent.add_child(&light);
        } else {
            // Wrap secondary fill light so its exact node name stays "InteriorFillLight" for WorldStreamer.
            let mut wing = Node3D::new_alloc();
            wing.set_name(&format!("InteriorFillWing_{idx}"));
            wing.add_child(&light);
            parent.add_child(&wing);
        }
    }

    if include_doorway_glow {
        let glow_pos = doorway_glow_light_pos(plan.inner_depth_m, floor_y_m, door_h_m);
        let glow_light =
            make_doorway_glow_light(Vector3::new(ox + glow_pos[0], glow_pos[1], oz + glow_pos[2]));
        parent.add_child(&glow_light);
    }
}

fn attach_room_lighting(
    parent: &mut Gd<Node3D>,
    plan: &InteriorPlan,
    floor_y_m: f32,
    door_h_m: f32,
) {
    attach_room_lighting_offset(parent, plan, floor_y_m, door_h_m, [0.0, 0.0], true);
}

fn attach_arch_mesh_node(
    parent: &mut Gd<Node3D>,
    mesh: &Gd<ArrayMesh>,
    vis_range_end_m: f32,
) {
    let mut mi = MeshInstance3D::new_alloc();
    mi.set_name("ArchMesh");
    mi.set_mesh(mesh);
    mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    if vis_range_end_m > 0.0 {
        mi.set_visibility_range_end(vis_range_end_m);
    }
    parent.add_child(&mi);
}

fn build_interior_root(node_name: &str, floor_y_m: f32) -> Gd<Node3D> {
    let mut interior = Node3D::new_alloc();
    interior.set_name(node_name);
    interior.set_position(Vector3::new(0.0, floor_y_m, 0.0));
    interior
}

/// Realize a deterministic `InteriorPlan` for a bespoke hero landmark room with strict separation:
/// - Pure architecture (`ArchMesh` + `InteriorCollision` with `WallCol_*` only) lives under
///   `room/<interior_name>` at `y = floor_y_m`, with `ArchMesh` left unpathed so
///   `baker::externalize_subtree_resources` saves it alongside the landmark's `.res` bundle.
/// - Every furniture/appliance/electronics/lighting/decor object in `plan.placements` is
///   instantiated as its own standalone catalogue `.tscn` `ExtResource` directly under sibling
///   `landmark_root/<objects_name>` at the exact same world-equivalent transform.
#[allow(clippy::too_many_arguments)]
pub fn attach_landmark_room_interior(
    landmark_root: &mut Gd<Node3D>,
    room: &mut Gd<Node3D>,
    room_origin: Vector3,
    room_yaw: f32,
    interior_name: &str,
    objects_name: &str,
    spec: &InteriorSpec,
    floor_y_m: f32,
    add_lighting: bool,
    mats: &MaterialPalette,
    catalog: &CatalogLibrary,
) -> Result<InteriorPlan, String> {
    let plan = generate_interior(spec);
    let arch_batch = batch_interior_meshes(&plan);
    let arch_mesh = batch_to_array_mesh(&arch_batch, mats)?;

    let mut objects = Node3D::new_alloc();
    objects.set_name(objects_name);
    for (idx, pl) in plan.placements.iter().enumerate() {
        let local_pt = Vector3::new(pl.pos_m[0], floor_y_m + pl.pos_m[1], pl.pos_m[2]);
        let lm_pos = local_to_world(room_origin, room_yaw, local_pt);
        let mut world_pl = pl.clone();
        world_pl.pos_m = [lm_pos.x, lm_pos.y, lm_pos.z];
        world_pl.yaw_rad = room_yaw + pl.yaw_rad;
        let default_name = format!("{}_{:02}", pl.spec().node_class_name(), idx + 1);
        match catalog.instantiate(&world_pl, &default_name) {
            Ok(child) => objects.add_child(&child),
            Err(err) => {
                objects.free();
                return Err(err);
            }
        }
    }

    let mut interior = build_interior_root(interior_name, floor_y_m);
    attach_arch_mesh_node(&mut interior, &arch_mesh, LANDMARK_INTERIOR_VIS_RANGE_M);
    append_compound_collision(&mut interior, &plan);
    room.add_child(&interior);
    if add_lighting {
        attach_room_lighting(room, &plan, floor_y_m, spec.door_h_m);
    }
    landmark_root.add_child(&objects);

    Ok(plan)
}

/// Deterministic 64-bit FNV-1a seed derived from a building slug and floor tag.
/// Uses explicit fixed constants so seeds stay identical across Rust compiler versions.
fn floor_seed(slug: &str, floor_index: usize, variant_slot: usize) -> u64 {
    const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
    const FNV_PRIME: u64 = 0x0100_0000_01b3;
    let mut hash = FNV_OFFSET_BASIS;
    for &byte in slug.as_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash ^= 0xff;
    hash = hash.wrapping_mul(FNV_PRIME);
    for byte in (floor_index as u64).to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    for byte in (variant_slot as u64).to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash ^ 0xF0E5_F100_0000_0001
}

/// Choose the canonical interior archetype for a given business style, floor index, and total floor count.
pub fn business_floor_archetype(
    style: BusinessBuildingStyle,
    floor_index: usize,
    total_floors: usize,
) -> BuildingArchetype {
    let is_ground = floor_index == 0;
    let is_top = floor_index + 1 >= total_floors;
    match style {
        BusinessBuildingStyle::UrbanMidriseBrick => {
            if is_ground {
                BuildingArchetype::UrbanMidriseCafe
            } else if is_top {
                BuildingArchetype::BusinessExecutiveSuite
            } else {
                BuildingArchetype::BusinessLoftStudio
            }
        }
        BusinessBuildingStyle::UrbanMidriseEco => {
            if is_ground {
                BuildingArchetype::UrbanMidriseOffice
            } else if is_top {
                BuildingArchetype::BusinessPenthouseLounge
            } else {
                BuildingArchetype::BusinessEcoWorkspace
            }
        }
        BusinessBuildingStyle::UrbanMidriseCream => {
            if is_ground {
                BuildingArchetype::BusinessBankHall
            } else if is_top {
                BuildingArchetype::BusinessExecutiveSuite
            } else {
                BuildingArchetype::BusinessOfficeFloor
            }
        }
        BusinessBuildingStyle::MegaBlockArtDeco => {
            if is_ground {
                BuildingArchetype::MegaBlockCorporateLobby
            } else if is_top {
                BuildingArchetype::BusinessPenthouseLounge
            } else if floor_index % 3 == 0 {
                BuildingArchetype::BusinessExecutiveSuite
            } else {
                BuildingArchetype::BusinessOfficeFloor
            }
        }
        BusinessBuildingStyle::MegaBlockGlass => {
            if is_ground {
                BuildingArchetype::MegaBlockCommercialAtrium
            } else if is_top {
                BuildingArchetype::BusinessPenthouseLounge
            } else if floor_index % 2 == 0 {
                BuildingArchetype::BusinessEcoWorkspace
            } else {
                BuildingArchetype::BusinessOfficeFloor
            }
        }
        BusinessBuildingStyle::MegaBlockSlate => {
            if is_ground {
                BuildingArchetype::MegaBlockCorporateLobby
            } else if is_top {
                BuildingArchetype::BusinessPenthouseLounge
            } else if floor_index % 2 == 0 {
                BuildingArchetype::BusinessLoftStudio
            } else {
                BuildingArchetype::BusinessExecutiveSuite
            }
        }
    }
}

/// Attach canonical streaming metadata and an empty `"InteriorMount"` `Node3D` to a building shell.
///
/// Metadata matches `BuildingInteriorStreamer` exactly:
/// `"building_slug"`, `"floor_count"`, `"base_floor_y_m"`, `"floor_heights_m"`,
/// `"floor_scene_paths"`, `"footprint_radius_m"`, `"allow_interior_lights"`.
pub fn attach_building_streaming_metadata(
    parent: &mut Gd<Node3D>,
    building_slug: &str,
    base_floor_y_m: f32,
    floor_heights_m: &[f32],
    floor_scene_paths: &[String],
    footprint_radius_m: f32,
    allow_interior_lights: bool,
) {
    let mut heights = PackedFloat32Array::new();
    for &h in floor_heights_m {
        heights.push(h);
    }
    let mut paths = PackedStringArray::new();
    for p in floor_scene_paths {
        paths.push(&GString::from(p.as_str()));
    }

    parent.set_meta("building_slug", &GString::from(building_slug).to_variant());
    parent.set_meta("floor_count", &(floor_scene_paths.len() as i32).to_variant());
    parent.set_meta("base_floor_y_m", &base_floor_y_m.to_variant());
    parent.set_meta("floor_heights_m", &heights.to_variant());
    parent.set_meta("floor_scene_paths", &paths.to_variant());
    parent.set_meta("footprint_radius_m", &footprint_radius_m.to_variant());
    parent.set_meta("allow_interior_lights", &allow_interior_lights.to_variant());

    if !parent.has_node("InteriorMount") {
        let mut mount = Node3D::new_alloc();
        mount.set_name("InteriorMount");
        parent.add_child(&mount);
    }
}

/// Attach canonical streaming and elevator shaft metadata plus `"InteriorMount"` from `spec`.
///
/// Additive elevator metadata keys:
/// `"elevator_shaft_center_xz"` (`Vector2`), `"elevator_shaft_size_xz"` (`Vector2`),
/// `"elevator_door_facing_yaw_rad"` (`f32`, `0.0` = facing `+Z`).
pub fn attach_multi_floor_streaming_metadata(
    parent: &mut Gd<Node3D>,
    spec: &MultiFloorBuildingSpec,
    floor_scene_paths: &[String],
) {
    let heights = spec.floor_heights_m();
    attach_building_streaming_metadata(
        parent,
        &spec.slug,
        spec.base_floor_y_m,
        &heights,
        floor_scene_paths,
        spec.footprint_radius_m(),
        spec.allow_interior_lights,
    );
    let elev = spec.elevator_core;
    parent.set_meta(
        "elevator_shaft_center_xz",
        &Vector2::new(elev.center_x_m, elev.center_z_m).to_variant(),
    );
    parent.set_meta(
        "elevator_shaft_size_xz",
        &Vector2::new(elev.width_m, elev.depth_m).to_variant(),
    );
    parent.set_meta(
        "elevator_door_facing_yaw_rad",
        &elev.door_facing_yaw_rad.to_variant(),
    );
}

/// Bake a single standalone loadable floor `.tscn` scene under
/// `res://scenes/world/interiors/<slug>_floor_<tag>.tscn` separating:
/// - `Architecture`: 1 compressed multi-surface `ArchMesh` (`res://assets/world/meshes/interiors/{root_name}_arch.res`)
///   + `InteriorCollision` (`WallCol_*`, `StairCol_*`, and `ElevCol_*` only, zero `FurnCol_*`),
/// - `Objects`: every `plan.placements` item instantiated individually via `catalog.instantiate`,
/// - direct floor-root lighting (`InteriorProbe`, `InteriorFillLight`, optional `DoorwayGlowLight`)
///   for `BuildingInteriorStreamer`.
#[allow(clippy::too_many_arguments)]
pub fn bake_standalone_floor_scene(
    slug: &str,
    tag: &str,
    spec: &InteriorSpec,
    offset_xz: [f32; 2],
    stairwell: Option<&FloorStairwellPlan>,
    vis_range_end_m: f32,
    add_lighting: bool,
    include_doorway_glow: bool,
    mats: &MaterialPalette,
    catalog: &CatalogLibrary,
) -> Result<String, String> {
    bake_standalone_floor_scene_impl(
        slug,
        tag,
        spec,
        offset_xz,
        stairwell,
        None,
        vis_range_end_m,
        add_lighting,
        include_doorway_glow,
        mats,
        catalog,
    )
}

#[allow(clippy::too_many_arguments)]
fn bake_standalone_floor_scene_impl(
    slug: &str,
    tag: &str,
    spec: &InteriorSpec,
    offset_xz: [f32; 2],
    stairwell: Option<&FloorStairwellPlan>,
    elevator: Option<&FloorElevatorPlan>,
    vis_range_end_m: f32,
    add_lighting: bool,
    include_doorway_glow: bool,
    mats: &MaterialPalette,
    catalog: &CatalogLibrary,
) -> Result<String, String> {
    ensure_asset_dir(INTERIOR_MESHES_DIR_RES)?;
    ensure_asset_dir(FLOOR_SCENES_DIR_RES)?;

    let plan = generate_interior(spec);
    let arch_batch = batch_interior_meshes_offset(&plan, offset_xz, stairwell, elevator);
    let root_name = format!("{slug}_floor_{tag}");
    let arch_res_path = format!("{INTERIOR_MESHES_DIR_RES}/{root_name}_arch.res");
    let saved_arch_mesh = save_multi_surface_mesh(&arch_batch, &arch_res_path, mats)?;

    let mut root = build_interior_root(&root_name, 0.0);

    let mut arch = Node3D::new_alloc();
    arch.set_name("Architecture");
    attach_arch_mesh_node(&mut arch, &saved_arch_mesh, vis_range_end_m);
    append_compound_collision_offset(&mut arch, &plan, offset_xz, stairwell, elevator);
    root.add_child(&arch);

    let mut objects = Node3D::new_alloc();
    objects.set_name("Objects");
    for (idx, pl) in plan.placements.iter().enumerate() {
        let mut shifted = pl.clone();
        shifted.pos_m = [
            pl.pos_m[0] + offset_xz[0],
            pl.pos_m[1],
            pl.pos_m[2] + offset_xz[1],
        ];
        let default_name = format!("{}_{:02}", pl.spec().node_class_name(), idx + 1);
        match catalog.instantiate(&shifted, &default_name) {
            Ok(child) => objects.add_child(&child),
            Err(err) => {
                objects.free();
                root.free();
                return Err(err);
            }
        }
    }
    root.add_child(&objects);

    if add_lighting {
        attach_room_lighting_offset(
            &mut root,
            &plan,
            0.0,
            spec.door_h_m,
            offset_xz,
            include_doorway_glow,
        );
    }

    let scene_path = format!("{FLOOR_SCENES_DIR_RES}/{root_name}.tscn");
    let res = save_packed_scene(&mut root, &scene_path);
    root.free();
    res?;
    Ok(scene_path)
}

/// Bake every floor of a multi-floor business building or tall skyline spire into standalone
/// loadable `.tscn` scenes under `FLOOR_SCENES_DIR_RES`, returning one path per floor `0..N-1`.
///
/// Tall skyline spires (`is_skyline_spire == true` or `floor_count > 10`) reuse compact per-tier
/// floor template scenes (distinct ground, intermediate variants A/B, tier-transition, and crown)
/// so disk/bake cost stays small while every floor `0..N-1` remains individually realized and streamable.
pub fn bake_building_floor_scenes(
    spec: &MultiFloorBuildingSpec,
    mats: &MaterialPalette,
    catalog: &CatalogLibrary,
) -> Result<Vec<String>, String> {
    let total_floors = spec.floor_count();
    if total_floors == 0 {
        return Err(format!("Cannot bake zero-floor building '{}'", spec.slug));
    }
    let reuse_templates = spec.is_skyline_spire || total_floors > 10;
    let mut template_cache: HashMap<(usize, BuildingArchetype, bool, bool, usize), String> =
        HashMap::new();
    let mut paths = Vec::with_capacity(total_floors);

    for f in 0..total_floors {
        let Some(tier) = spec.tier_for_floor(f) else {
            return Err(format!("Missing FloorTierSpec for '{}' floor {f}", spec.slug));
        };
        let archetype = business_floor_archetype(spec.style, f, total_floors);
        let has_floor_slab = f >= 1;
        let has_ascending_stairs = f + 1 < total_floors;
        let variant_slot = if reuse_templates && f > 0 && has_ascending_stairs {
            f % 2
        } else if reuse_templates {
            0
        } else {
            f
        };
        let key = (
            tier.tier_index,
            archetype,
            has_floor_slab,
            has_ascending_stairs,
            variant_slot,
        );
        if let Some(existing) = template_cache.get(&key) {
            paths.push(existing.clone());
            continue;
        }

        let arch_tag = match archetype {
            BuildingArchetype::BusinessBankHall => "bank",
            BuildingArchetype::BusinessOfficeFloor => "off",
            BuildingArchetype::BusinessExecutiveSuite => "exec",
            BuildingArchetype::BusinessLoftStudio => "loft",
            BuildingArchetype::BusinessPenthouseLounge => "ph",
            BuildingArchetype::BusinessEcoWorkspace => "eco",
            BuildingArchetype::UrbanMidriseCafe => "cafe",
            BuildingArchetype::UrbanMidriseOffice => "uoff",
            BuildingArchetype::UrbanMidriseRetail => "ret",
            BuildingArchetype::MegaBlockCorporateLobby => "lobby",
            BuildingArchetype::MegaBlockCommercialAtrium => "atr",
            _ => "fl",
        };
        let tag = if reuse_templates {
            if f == 0 {
                "ground".to_owned()
            } else if !has_ascending_stairs {
                "crown".to_owned()
            } else {
                let letter = if variant_slot == 0 { 'a' } else { 'b' };
                format!("t{}_{arch_tag}_{letter}", tier.tier_index)
            }
        } else {
            format!("{f:02}")
        };

        let stair_ex = stairwell_exclusion_box_in_tier_space(spec, f);
        let elev_ex = elevator_exclusion_box_in_tier_space(spec, f);
        let cutout_ex = stairwell_cutout_exclusion_in_tier_space(spec, f);
        let elev_cutout_ex = elevator_cutout_exclusion_in_tier_space(spec, f);
        let interior_spec = InteriorSpec::new(
            archetype,
            tier.width_m,
            tier.clear_height_m,
            tier.depth_m,
            tier.wall_thick_m,
            spec.door_w_m,
            spec.door_h_m,
            f == 0,
            floor_seed(&spec.slug, f, variant_slot),
        )
        .with_exclusions(vec![stair_ex, elev_ex])
        .with_floor_cutouts(vec![cutout_ex, elev_cutout_ex]);

        let stair_plan = build_floor_stairwell(spec, f);
        let elev_plan = build_floor_elevator(spec, f);
        let path = bake_standalone_floor_scene_impl(
            &spec.slug,
            &tag,
            &interior_spec,
            [tier.offset_x_m, tier.offset_z_m],
            Some(&stair_plan),
            Some(&elev_plan),
            DISTRICT_INTERIOR_VIS_RANGE_M,
            spec.allow_interior_lights,
            f == 0,
            mats,
            catalog,
        )?;
        template_cache.insert(key, path.clone());
        paths.push(path);
    }

    Ok(paths)
}

/// Vertical lift (meters) from a supporting surface to a `RigidBody3D` chaos prop's origin so
/// props rest cleanly atop desks, tables, counters, and floors without initial Jolt penetration.
pub const fn prop_resting_offset_y_m(kind: PropKind) -> f32 {
    match kind {
        PropKind::MarbleBust => 0.42,
        PropKind::Painting => 0.65,
        PropKind::VelvetStanchion => 0.42,
        PropKind::GlassCase => 0.33,
        PropKind::CoffeeCup | PropKind::RedSoloCupProp => 0.14,
        PropKind::Apple => 0.22,
        PropKind::AppleBasket => 0.29,
        PropKind::CiderBarrel | PropKind::Barrel => 0.48,
        PropKind::HayBale => 0.36,
        PropKind::MilkCan => 0.39,
        PropKind::SeafoodCrate => 0.33,
        PropKind::FloppyFish => 0.32,
        PropKind::ShoppingCart => 0.32,
        PropKind::CanStack => 0.31,
        PropKind::BeachBall | PropKind::Balloon => 0.42,
        PropKind::GrillProp => 0.50,
        PropKind::PlanetOrb => 0.55,
        PropKind::ModelShip => 0.14,
        PropKind::Cannonball | PropKind::GolfBall | PropKind::SoccerBall => 0.28,
        PropKind::PottedPlant => 0.38,
        PropKind::Instrument => 0.22,
        PropKind::TrafficCone => 0.36,
        PropKind::TrashCan => 0.49,
        PropKind::PizzaBox => 0.06,
        PropKind::Pumpkin => 0.30,
        PropKind::PieTray => 0.09,
        PropKind::Skateboard => 0.08,
        PropKind::Suitcase => 0.37,
        PropKind::LogBundle => 0.32,
        PropKind::PicnicBasket => 0.26,
        PropKind::StoryRustyLadle => 0.23,
        PropKind::StoryCrackedTeacup => 0.12,
        PropKind::StoryOldPhoto => 0.21,
        PropKind::StoryGlowingTrophy => 0.28,
        PropKind::PuddleCone => 0.35,
        PropKind::ChecklistBoard => 0.42,
        PropKind::PinkFlamingo => 0.48,
        PropKind::BlankWhiteCube => 0.32,
        PropKind::LawnChair => 0.44,
        PropKind::PaperAirplane => 0.07,
    }
}

/// Convert `InteriorPlan::prop_slots` from room-local coordinates into world-space `PropSpawn`
/// entries ready for `LandmarkGameplaySpawns::props` (`LM_*/ChaosProps`).
pub fn collect_interior_prop_spawns(
    plan: &InteriorPlan,
    landmark: LandmarkId,
    landmark_origin: Vector3,
    landmark_yaw: f32,
    room_local_origin: Vector3,
    floor_y_m: f32,
    room_local_yaw: f32,
) -> Vec<PropSpawn> {
    let mut out = Vec::with_capacity(plan.prop_slots.len());
    for slot in &plan.prop_slots {
        let lift = prop_resting_offset_y_m(slot.kind) * slot.scale + PROP_SURFACE_PAD_M;
        let room_pt = Vector3::new(slot.pos[0], floor_y_m + slot.pos[1] + lift, slot.pos[2]);
        let lm_local = local_to_world(room_local_origin, room_local_yaw, room_pt);
        let world_pos = local_to_world(landmark_origin, landmark_yaw, lm_local);
        out.push(PropSpawn {
            kind: slot.kind,
            pos: world_pos,
            yaw: landmark_yaw + room_local_yaw + slot.yaw_rad,
            scale: slot.scale,
            landmark,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::catalog::CatalogSurfaceMat;
    use crate::world::interiors::{ALL_ARCHETYPES, BuildingArchetype, FLOOR_MAT_BOTTOM_Y_M};
    use crate::world::mesh_batch::MeshBuffer;

    #[test]
    fn doorway_bounce_card_sits_strictly_between_floor_inlay_and_mat() {
        let bounce_min = DOORWAY_GLOW_FLOOR_Y_OFFSET_M - DOORWAY_GLOW_FLOOR_THICK_M * 0.5;
        let bounce_max = DOORWAY_GLOW_FLOOR_Y_OFFSET_M + DOORWAY_GLOW_FLOOR_THICK_M * 0.5;
        assert!(
            bounce_min > FLOOR_INLAY_TOP_M && bounce_max < FLOOR_MAT_BOTTOM_Y_M,
            "DoorwayEntryBounce y=[{bounce_min:.4}, {bounce_max:.4}] must sit strictly in ({FLOOR_INLAY_TOP_M:.4}, {FLOOR_MAT_BOTTOM_Y_M:.4})"
        );
    }

    #[test]
    fn all_interior_materials_map_to_valid_material_keys() {
        for &m in InteriorMaterial::ALL {
            let key = interior_material_key(m);
            assert!(MaterialKey::from_slot(key as usize) == Some(key));
            let uv_m = uv_scale_for_material(m);
            assert!(
                uv_m.is_finite() && (0.5..=3.0).contains(&uv_m),
                "unexpected UV tile scale {uv_m} for {m:?}"
            );
        }
        assert_eq!(interior_material_key(InteriorMaterial::ScreenDark), MaterialKey::ScreenDark);
        assert_eq!(interior_material_key(InteriorMaterial::BrassTrim), MaterialKey::BrassTrim);
        assert_eq!(
            interior_material_key(InteriorMaterial::ChalkboardSlate),
            MaterialKey::ChalkboardSlate
        );
        assert_eq!(interior_material_key(InteriorMaterial::WainscotWood), MaterialKey::WainscotWood);
        assert_eq!(interior_material_key(InteriorMaterial::MirrorChrome), MaterialKey::MirrorChrome);
        assert_eq!(interior_material_key(InteriorMaterial::MarbleTile), MaterialKey::MarbleTile);
        assert_eq!(interior_material_key(InteriorMaterial::RugPattern), MaterialKey::RugPattern);
        assert_eq!(interior_material_key(InteriorMaterial::WarmLampGlow), MaterialKey::WarmLampGlow);
        assert_eq!(interior_material_key(InteriorMaterial::FoliageGreen), MaterialKey::FoliageApple);
    }

    #[test]
    fn rug_pattern_frames_top_uvs_zero_to_one() {
        let mut buf = MeshBuffer::default();
        push_oriented_tiled_box(
            &mut buf,
            [0.0, 0.006, 0.0],
            [3.4, 0.012, 2.6],
            [0.0, 0.0, 0.0],
            uv_scale_for_material(InteriorMaterial::RugPattern),
            true,
        );
        // Face index 4 (+Y top face) occupies vertices 16..20.
        let top_uvs = &buf.uvs[16..20];
        assert_eq!(top_uvs, &[[0.0, 1.0], [0.0, 0.0], [1.0, 0.0], [1.0, 1.0]]);
    }

    #[test]
    fn light_tone_profiles_and_large_hall_split_are_balanced() {
        for tone in [
            LightTone::WarmCozy,
            LightTone::GoldenHearth,
            LightTone::NeutralCommercial,
            LightTone::CoolClean,
        ] {
            let p = light_tone_profile(tone);
            assert!((0.60..=2.20).contains(&p.fill_energy));
            assert!((0.18..=0.58).contains(&p.probe_ambient_energy));
            assert!((0.70..=0.95).contains(&p.probe_intensity));
        }
        let warm = light_tone_profile(LightTone::WarmCozy);
        assert!((warm.fill_energy - 0.88).abs() < 1e-6);
        assert!(warm.fill_rgb[0] > warm.fill_rgb[1] && warm.fill_rgb[1] > warm.fill_rgb[2]);
        assert!(INTERIOR_LIGHT_HEIGHT_FRAC <= 0.60);
        assert!(INTERIOR_LIGHT_SPECULAR <= 0.20);
        let glow_pos = doorway_glow_light_pos(7.8, 0.24, 2.8);
        assert!((glow_pos[1] - (0.24 + 2.8 * 0.72)).abs() < 1e-5);
        assert!(glow_pos[2] > 0.0 && glow_pos[2] < 7.8 * 0.5);

        let small = InteriorPlan {
            archetype: BuildingArchetype::SuburbanHouse,
            light_tone: LightTone::WarmCozy,
            inner_width_m: 9.3,
            clear_height_m: 3.4,
            inner_depth_m: 7.8,
            rooms: Vec::new(),
            partitions: Vec::new(),
            floor_patches: Vec::new(),
            arch_trim: Vec::new(),
            placements: Vec::new(),
            prop_slots: Vec::new(),
        };
        let (small_pos, small_scale) = fill_light_layout(&small);
        assert_eq!(small_pos.len(), 1);
        assert!((small_scale - 1.0).abs() < 1e-6);

        let large = InteriorPlan {
            archetype: BuildingArchetype::WildernessLodge,
            light_tone: LightTone::GoldenHearth,
            inner_width_m: 18.0,
            clear_height_m: 5.0,
            inner_depth_m: 12.0,
            rooms: Vec::new(),
            partitions: Vec::new(),
            floor_patches: Vec::new(),
            arch_trim: Vec::new(),
            placements: Vec::new(),
            prop_slots: Vec::new(),
        };
        let (large_pos, large_scale) = fill_light_layout(&large);
        assert_eq!(large_pos.len(), 2);
        assert!(large_pos[0][0] < 0.0 && large_pos[1][0] > 0.0);
        assert!(large_scale < 0.85);
    }

    #[test]
    fn stair_materials_and_business_floor_archetypes_map_cleanly() {
        for mat in [
            StairMaterial::ConcreteSlab,
            StairMaterial::WarmPlaster,
            StairMaterial::TreadWood,
            StairMaterial::SteelStringer,
            StairMaterial::BrassRail,
            StairMaterial::ExpressGlow,
            StairMaterial::ExpressMetal,
        ] {
            let key = stair_material_key(mat);
            assert!(MaterialKey::from_slot(key as usize) == Some(key));
            assert!(uv_scale_for_stair_material(mat) >= 0.5);
        }
        for &style in BusinessBuildingStyle::ALL {
            let g = business_floor_archetype(style, 0, 8);
            let m = business_floor_archetype(style, 2, 8);
            let t = business_floor_archetype(style, 7, 8);
            assert_ne!(g, m, "{style:?}: ground and mid floors should differ");
            assert_ne!(g, t, "{style:?}: ground and top floors should differ");
        }
    }

    #[test]
    fn batch_interior_meshes_produces_pure_architecture_cw_batch_for_all_archetypes() {
        for (i, &arch) in ALL_ARCHETYPES.iter().enumerate() {
            let (w, h, d, door_w) = match arch {
                BuildingArchetype::LogCabin => (7.4, 3.16, 6.4, 2.2),
                BuildingArchetype::FarmSiloShed => (6.6, 3.4, 4.8, 2.4),
                BuildingArchetype::MegaBlockCorporateLobby
                | BuildingArchetype::MegaBlockCommercialAtrium => (22.0, 5.0, 19.0, 4.8),
                _ => (12.0, 4.0, 10.0, 3.0),
            };
            let spec = InteriorSpec::new(arch, w, h, d, 0.35, door_w, 2.5, true, 0xBEEF + i as u64);
            let plan = generate_interior(&spec);
            let batch = batch_interior_meshes(&plan);
            let surface_count = batch.surface_count();
            assert!(
                (1..=24).contains(&surface_count),
                "{arch:?}: expected 1..=24 pure-architecture surfaces, got {surface_count}"
            );
            for (mat, buf) in batch.iter_surfaces() {
                assert!(matches!(mat, CatalogSurfaceMat::Standard(_)));
                assert!(!buf.is_empty());
                assert_eq!(buf.positions.len(), buf.normals.len());
                assert_eq!(buf.positions.len(), buf.uvs.len());
                assert_eq!(buf.indices.len() % 3, 0);
            }
            // Stripping placements must leave the architecture mesh batch bit-for-bit identical.
            let mut arch_only = plan.clone();
            arch_only.placements.clear();
            arch_only.prop_slots.clear();
            let batch_no_objs = batch_interior_meshes(&arch_only);
            assert_eq!(batch.surface_count(), batch_no_objs.surface_count());
            for ((mat_a, buf_a), (mat_b, buf_b)) in
                batch.iter_surfaces().zip(batch_no_objs.iter_surfaces())
            {
                assert_eq!(mat_a, mat_b);
                assert_eq!(buf_a.positions.len(), buf_b.positions.len());
                assert_eq!(buf_a.indices.len(), buf_b.indices.len());
            }
        }
    }
}
