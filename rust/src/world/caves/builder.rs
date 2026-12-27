//! Thin Godot scene builder realizing pure-Rust cave exterior and interior blueprints into
//! editor-editable `.tscn` scenes backed by shared `MaterialPalette` PBR/emissive materials and
//! standalone `CatalogLibrary` `.tscn` `ExtResource` object instances.
//!
//! Single canonical realization owner for all 12 authored cave systems and secret areas.
//! Exterior shells hold pure rock/vault architecture (`StaticBody3D` collision on layer 1),
//! separated `ExteriorObjects` catalogue instances, an empty `"InteriorMount"` node, and streaming
//! metadata; streamable interiors mount dynamically via [`crate::world::caves::streamer::CaveStreamer`]
//! with separated `InteriorObjects` (including `"SecretRelic"`) and `ChaosProps`.

use crate::world::baker::ensure_asset_dir;
use crate::world::builders::{add_box_part, add_cyl_part, mat_ref};
use crate::world::catalog::{CatalogLibrary, save_packed_scene};
use crate::world::caves::geometry::{
    CaveBoxPart, CaveCylPart, CaveLightSpec, CaveMaterial, CaveObjectPlacement,
    generate_cave_exterior, generate_cave_interior,
};
use crate::world::caves::registry::{SECRET_SITES, SecretSiteId, SecretSiteSpec};
use crate::world::materials::{MaterialKey, MaterialPalette};
use godot::classes::light_3d::Param as LightParam;
use godot::classes::reflection_probe::{AmbientMode, UpdateMode as ProbeUpdateMode};
use godot::classes::{Material, Node3D, OmniLight3D, ReflectionProbe};
use godot::prelude::*;

/// Directory holding baked cave exterior shell `.tscn` scenes placed under `IslandWorld/Caves`.
pub const CAVES_SCENES_DIR_RES: &str = "res://scenes/world/caves";
/// Directory holding streamable cave interior `.tscn` scenes mounted into `InteriorMount`.
pub const CAVE_INTERIORS_DIR_RES: &str = "res://scenes/world/caves/interiors";
/// Shared directory reserved for cave assets during static world baking and cleanup.
pub const CAVES_ASSETS_DIR_RES: &str = "res://assets/world/caves";

/// Metadata key storing `SecretSiteId as i32` on baked cave exterior roots.
pub const META_SECRET_SITE_ID: &str = "secret_site_id";
/// Metadata key storing `SecretSiteId::slug()` on baked cave exterior roots.
pub const META_CAVE_SLUG: &str = "cave_slug";
/// Metadata key storing the streamable interior `.tscn` path on baked cave exterior roots.
pub const META_INTERIOR_SCENE_PATH: &str = "interior_scene_path";
/// Metadata key storing `exterior_radius_m: f32` on baked cave exterior roots.
pub const META_EXTERIOR_RADIUS_M: &str = "exterior_radius_m";

/// Child `Node3D` name under each cave exterior receiving streamed interior scenes.
pub const CAVE_INTERIOR_MOUNT_NAME: &str = "InteriorMount";
/// Child `ReflectionProbe` node name inside each cave interior scene.
pub const CAVE_PROBE_NODE_NAME: &str = "CaveProbe";
/// Node name prefix for shadowless `OmniLight3D` nodes inside each cave interior scene.
pub const CAVE_FILL_LIGHT_PREFIX: &str = "CaveFillLight_";
/// Child `Node3D` name for the collectible spinning relic inside each cave interior scene.
pub const SECRET_RELIC_NODE_NAME: &str = "SecretRelic";
/// Child `Node3D` name holding separated exterior catalogue objects under each cave shell.
pub const CAVE_EXTERIOR_OBJECTS_NODE_NAME: &str = "ExteriorObjects";
/// Child `Node3D` name holding separated interior catalogue objects under each cave interior.
pub const CAVE_INTERIOR_OBJECTS_NODE_NAME: &str = "InteriorObjects";
/// Child `Node3D` name holding baked chaos props inside each cave interior scene.
pub const CAVE_CHAOS_PROPS_NODE_NAME: &str = "ChaosProps";

const CAVE_LIGHT_ATTENUATION: f32 = 1.15;
const CAVE_PROBE_AMBIENT_RGB: [f32; 3] = [0.08, 0.10, 0.15];
const CAVE_PROBE_AMBIENT_ENERGY: f32 = 0.24;
const CAVE_PROBE_INTENSITY: f32 = 0.65;

/// Canonical resource path for a baked cave exterior shell scene.
pub fn cave_scene_path(id: SecretSiteId) -> String {
    format!("{CAVES_SCENES_DIR_RES}/{}.tscn", id.slug())
}

/// Canonical resource path for a baked streamable cave interior scene.
pub fn cave_interior_scene_path(id: SecretSiteId) -> String {
    format!("{CAVE_INTERIORS_DIR_RES}/{}_interior.tscn", id.slug())
}

/// Map a Godot-free `CaveMaterial` token to its canonical `MaterialPalette` Godot material.
pub fn map_cave_material(mat: CaveMaterial, mats: &MaterialPalette) -> Gd<Material> {
    match mat {
        CaveMaterial::CaveRockDark => mat_ref(mats, MaterialKey::CaveRockDark),
        CaveMaterial::CaveRockMoss => mat_ref(mats, MaterialKey::CaveRockMoss),
        CaveMaterial::Stone => mat_ref(mats, MaterialKey::Stone),
        CaveMaterial::StoneDark => mat_ref(mats, MaterialKey::StoneDark),
        CaveMaterial::WoodDark => mat_ref(mats, MaterialKey::WoodDark),
        CaveMaterial::WoodPlank => mat_ref(mats, MaterialKey::WoodPlank),
        CaveMaterial::WoodLog => mat_ref(mats, MaterialKey::WoodLog),
        CaveMaterial::Steel => mat_ref(mats, MaterialKey::Steel),
        CaveMaterial::BrassTrim => mat_ref(mats, MaterialKey::BrassTrim),
        CaveMaterial::CrystalCyan => mat_ref(mats, MaterialKey::CrystalCyan),
        CaveMaterial::CrystalAmethyst => mat_ref(mats, MaterialKey::CrystalAmethyst),
        CaveMaterial::GlowMushroomCyan => mat_ref(mats, MaterialKey::GlowMushroomCyan),
        CaveMaterial::GlowMushroomAmber => mat_ref(mats, MaterialKey::GlowMushroomAmber),
        CaveMaterial::LampGlow => mat_ref(mats, MaterialKey::LampGlow),
        CaveMaterial::WarmLampGlow => mat_ref(mats, MaterialKey::WarmLampGlow),
        CaveMaterial::AncientRelicGold => mat_ref(mats, MaterialKey::AncientRelicGold),
        CaveMaterial::WaterPool => mats.water_pool.clone().upcast(),
        CaveMaterial::Gold => mat_ref(mats, MaterialKey::Gold),
        CaveMaterial::Brick => mat_ref(mats, MaterialKey::Brick),
        CaveMaterial::HayGold => mat_ref(mats, MaterialKey::HayGold),
    }
}

/// Bake exterior shell and streamable interior `.tscn` scenes for all 12 `SECRET_SITES`.
pub fn bake_all_cave_scenes(
    mats: &MaterialPalette,
    catalog: &CatalogLibrary,
) -> Result<usize, String> {
    ensure_asset_dir(CAVES_SCENES_DIR_RES)?;
    ensure_asset_dir(CAVE_INTERIORS_DIR_RES)?;
    ensure_asset_dir(CAVES_ASSETS_DIR_RES)?;

    for spec in &SECRET_SITES {
        bake_cave_exterior_scene(spec, mats, catalog)?;
        bake_cave_interior_scene(spec, mats, catalog)?;
    }

    Ok(SECRET_SITES.len())
}

fn attach_box_part(parent: &mut Gd<Node3D>, part: &CaveBoxPart, mats: &MaterialPalette) {
    let mat = map_cave_material(part.material, mats);
    add_box_part(
        parent,
        &part.name,
        Vector3::new(part.center[0], part.center[1], part.center[2]),
        Vector3::new(part.size[0], part.size[1], part.size[2]),
        Vector3::new(part.rot_euler[0], part.rot_euler[1], part.rot_euler[2]),
        &mat,
        part.cast_shadow,
        part.collider,
        part.vis_range_m,
    );
}

fn attach_cyl_part(parent: &mut Gd<Node3D>, part: &CaveCylPart, mats: &MaterialPalette) {
    let mat = map_cave_material(part.material, mats);
    add_cyl_part(
        parent,
        &part.name,
        Vector3::new(part.center[0], part.center[1], part.center[2]),
        part.top_r_m,
        part.bot_r_m,
        part.height_m,
        part.segments as i32,
        Vector3::new(part.rot_euler[0], part.rot_euler[1], part.rot_euler[2]),
        &mat,
        part.cast_shadow,
        part.collider,
        part.vis_range_m,
    );
}

fn attach_fill_light(parent: &mut Gd<Node3D>, idx: usize, spec: &CaveLightSpec) {
    let mut light = OmniLight3D::new_alloc();
    light.set_name(&format!("{CAVE_FILL_LIGHT_PREFIX}{:02}", idx + 1));
    light.set_position(Vector3::new(spec.pos[0], spec.pos[1], spec.pos[2]));
    light.set_color(Color::from_rgb(
        spec.color_rgb[0],
        spec.color_rgb[1],
        spec.color_rgb[2],
    ));
    light.set_param(LightParam::ENERGY, spec.energy);
    light.set_param(LightParam::RANGE, spec.range_m);
    light.set_param(LightParam::ATTENUATION, CAVE_LIGHT_ATTENUATION);
    light.set_shadow(false);
    parent.add_child(&light);
}

fn attach_cave_probe(parent: &mut Gd<Node3D>, center: [f32; 3], size: [f32; 3]) {
    let mut probe = ReflectionProbe::new_alloc();
    probe.set_name(CAVE_PROBE_NODE_NAME);
    probe.set_position(Vector3::new(center[0], center[1], center[2]));
    probe.set_size(Vector3::new(size[0], size[1], size[2]));
    probe.set_update_mode(ProbeUpdateMode::ONCE);
    probe.set_as_interior(true);
    probe.set_enable_box_projection(true);
    probe.set_ambient_mode(AmbientMode::COLOR);
    probe.set_ambient_color(Color::from_rgb(
        CAVE_PROBE_AMBIENT_RGB[0],
        CAVE_PROBE_AMBIENT_RGB[1],
        CAVE_PROBE_AMBIENT_RGB[2],
    ));
    probe.set_ambient_color_energy(CAVE_PROBE_AMBIENT_ENERGY);
    probe.set_intensity(CAVE_PROBE_INTENSITY);
    probe.set_enable_shadows(false);
    parent.add_child(&probe);
}

/// Instantiate a separated [`CaveObjectPlacement`] as a standalone `ExtResource` `.tscn` child.
fn attach_cave_object(
    parent: &mut Gd<Node3D>,
    idx: usize,
    placement: &CaveObjectPlacement,
    catalog: &CatalogLibrary,
) -> Result<(), String> {
    let cat_placement = placement.to_catalog_placement();
    let default_name = format!("{:?}_{:02}", placement.kind, idx + 1);
    let node = catalog.instantiate(&cat_placement, &default_name)?;
    parent.add_child(&node);
    Ok(())
}

fn bake_cave_exterior_scene(
    spec: &SecretSiteSpec,
    mats: &MaterialPalette,
    catalog: &CatalogLibrary,
) -> Result<(), String> {
    let plan = generate_cave_exterior(spec);
    let mut root = Node3D::new_alloc();
    root.set_name(&format!("Cave_{:?}", spec.id));
    root.set_meta(META_SECRET_SITE_ID, &(spec.id as i32).to_variant());
    root.set_meta(META_CAVE_SLUG, &spec.id.slug().to_variant());
    root.set_meta(
        META_INTERIOR_SCENE_PATH,
        &cave_interior_scene_path(spec.id).to_variant(),
    );
    root.set_meta(META_EXTERIOR_RADIUS_M, &spec.exterior_radius_m.to_variant());

    for part in &plan.boxes {
        attach_box_part(&mut root, part, mats);
    }
    for part in &plan.cyls {
        attach_cyl_part(&mut root, part, mats);
    }

    let mut ext_objects = Node3D::new_alloc();
    ext_objects.set_name(CAVE_EXTERIOR_OBJECTS_NODE_NAME);
    root.add_child(&ext_objects);
    for (idx, placement) in plan.objects.iter().enumerate() {
        if let Err(err) = attach_cave_object(&mut ext_objects, idx, placement, catalog) {
            root.free();
            return Err(format!(
                "Cave {:?} exterior failed to instantiate {:?}: {err}",
                spec.id, placement.kind
            ));
        }
    }

    let mut mount = Node3D::new_alloc();
    mount.set_name(CAVE_INTERIOR_MOUNT_NAME);
    root.add_child(&mount);

    let out_path = cave_scene_path(spec.id);
    let result = save_packed_scene(&mut root, &out_path);
    root.free();
    result.map(|_| ())
}

fn bake_cave_interior_scene(
    spec: &SecretSiteSpec,
    mats: &MaterialPalette,
    catalog: &CatalogLibrary,
) -> Result<(), String> {
    let plan = generate_cave_interior(spec);
    let mut root = Node3D::new_alloc();
    root.set_name(&format!("CaveInterior_{:?}", spec.id));

    for part in &plan.boxes {
        attach_box_part(&mut root, part, mats);
    }
    for part in &plan.cyls {
        attach_cyl_part(&mut root, part, mats);
    }

    let mut int_objects = Node3D::new_alloc();
    int_objects.set_name(CAVE_INTERIOR_OBJECTS_NODE_NAME);
    root.add_child(&int_objects);
    for (idx, placement) in plan.objects.iter().enumerate() {
        if let Err(err) = attach_cave_object(&mut int_objects, idx, placement, catalog) {
            root.free();
            return Err(format!(
                "Cave {:?} interior failed to instantiate {:?}: {err}",
                spec.id, placement.kind
            ));
        }
    }

    for (idx, light) in plan.lights.iter().enumerate() {
        attach_fill_light(&mut root, idx, light);
    }

    attach_cave_probe(&mut root, plan.probe_center, plan.probe_size);

    let mut chaos_props = Node3D::new_alloc();
    chaos_props.set_name(CAVE_CHAOS_PROPS_NODE_NAME);
    root.add_child(&chaos_props);
    for (idx, sp) in plan.props.iter().enumerate() {
        let prop = match catalog.instantiate_prop(
            sp.kind,
            &format!("{:?}_{:02}", sp.kind, idx + 1),
            Vector3::new(sp.pos[0], sp.pos[1], sp.pos[2]),
            sp.yaw_rad,
            sp.scale,
        ) {
            Ok(p) => p,
            Err(err) => {
                root.free();
                return Err(format!(
                    "Cave {:?} failed to instantiate prop {:?}: {err}",
                    spec.id, sp.kind
                ));
            }
        };
        chaos_props.add_child(&prop);
    }

    let out_path = cave_interior_scene_path(spec.id);
    let result = save_packed_scene(&mut root, &out_path);
    root.free();
    result.map(|_| ())
}
