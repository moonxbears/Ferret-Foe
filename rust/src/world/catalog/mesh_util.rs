//! Thin GDExtension bridge converting pure-Rust `CatalogMeshBatch` and `CatalogAssetSpec`
//! definitions into compressed multi-surface `.res` `ArrayMesh`es and standalone `.tscn` scenes.
//!
//! Invariants:
//! - Multi-surface `.res` `ArrayMesh`es bind shared `res://assets/world/materials/*.res` materials
//!   directly via `surface_set_material` (zero `material_override` on catalog `MeshInstance3D`s).
//! - Collidable catalogue scenes use a `StaticBody3D` root and reject non-unit instance scaling.
//! - Zero panics across FFI: all validation and Godot resource errors return typed `Result`.

use crate::world::baker::{ensure_asset_dir, save_resource};
use crate::world::catalog::{
    CATALOG_CATEGORY_META, CATALOG_ID_META, CATALOG_MESHES_DIR_RES, CatalogAssetSpec,
    CatalogColliderShape, CatalogMeshBatch, CatalogPlacement, CatalogSurfaceMat, save_packed_scene,
};
use crate::world::materials::{MaterialKey, MaterialPalette};
use crate::world::mesh_batch::MeshBuffer;
use godot::builtin::{
    Color, PackedColorArray, PackedFloat32Array, PackedInt32Array, PackedVector2Array,
    PackedVector3Array, VarArray, Variant, Vector2, Vector3,
};
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::mesh::{ArrayType, PrimitiveType};
use godot::classes::{
    ArrayMesh, BoxShape3D, CollisionShape3D, CylinderShape3D, Material, MeshInstance3D, Node3D,
    PackedScene, SphereShape3D, StaticBody3D,
};
use godot::meta::ToGodot;
use godot::obj::EngineEnum;
use godot::prelude::*;

/// Shared `.res` path for the unit emissive warm doorway glow card mesh (replaces inline `BoxMesh`es).
pub const DOORWAY_GLOW_CARD_MESH_RES: &str = "res://assets/world/meshes/catalog/doorway_glow_card.res";

/// Resolve a pure-Rust [`CatalogSurfaceMat`] to its shared Godot [`Material`] resource.
pub fn resolve_surface_material(mat: CatalogSurfaceMat, mats: &MaterialPalette) -> Gd<Material> {
    match mat {
        CatalogSurfaceMat::Standard(key) => mats.material(key).clone().upcast(),
        CatalogSurfaceMat::FoliageShader => mats.foliage_shader_mat.clone().upcast(),
        CatalogSurfaceMat::WaterPoolShader => mats.water_pool.clone().upcast(),
    }
}

/// Upload one pure-Rust [`MeshBuffer`] into a Godot `VarArray` formatted for `ArrayMesh::add_surface_from_arrays`.
fn mesh_buffer_to_surface_arrays(buf: &MeshBuffer) -> VarArray {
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
    if buf.colors.len() == buf.positions.len() {
        let cols: Vec<Color> = buf
            .colors
            .iter()
            .map(|c| Color::from_rgba(c[0], c[1], c[2], c[3]))
            .collect();
        arrays.set(
            ArrayType::COLOR.ord() as usize,
            &PackedColorArray::from(cols.as_slice()).to_variant(),
        );
    }
    arrays.set(
        ArrayType::INDEX.ord() as usize,
        &PackedInt32Array::from(buf.indices.as_slice()).to_variant(),
    );
    arrays
}

/// Convert a pure-Rust [`CatalogMeshBatch`] into a multi-surface Godot [`ArrayMesh`] with shared
/// external materials bound on each surface via `surface_set_material`.
pub fn batch_to_array_mesh(
    batch: &CatalogMeshBatch,
    mats: &MaterialPalette,
) -> Result<Gd<ArrayMesh>, String> {
    if batch.is_empty() {
        return Err("Cannot upload an empty CatalogMeshBatch to ArrayMesh".to_string());
    }
    let mut mesh = ArrayMesh::new_gd();
    for (surface_idx, (surface_mat, buf)) in batch.iter_surfaces().enumerate() {
        let arrays = mesh_buffer_to_surface_arrays(buf);
        mesh.add_surface_from_arrays(PrimitiveType::TRIANGLES, &arrays);
        let mat = resolve_surface_material(surface_mat, mats);
        mesh.surface_set_material(surface_idx as i32, &mat);
    }
    Ok(mesh)
}

/// Upload `batch` to a multi-surface `ArrayMesh` and save it compressed to `res_path`.
pub fn save_multi_surface_mesh(
    batch: &CatalogMeshBatch,
    res_path: &str,
    mats: &MaterialPalette,
) -> Result<Gd<ArrayMesh>, String> {
    if let Some((parent_dir, _)) = res_path.rsplit_once('/')
        && !parent_dir.is_empty()
    {
        ensure_asset_dir(parent_dir)?;
    }
    let mut mesh = batch_to_array_mesh(batch, mats)?;
    save_resource(&mut mesh, res_path)
}

/// Build and save the shared unit `1 x 1 x 1 m` `WarmLampGlow` doorway glow card `.res` mesh
/// so building shells emit zero inline `BoxMesh` sub-resources.
pub fn bake_doorway_glow_card_mesh(mats: &MaterialPalette) -> Result<Gd<ArrayMesh>, String> {
    ensure_asset_dir(CATALOG_MESHES_DIR_RES)?;
    let mut batch = CatalogMeshBatch::new();
    batch.push_tiled_box(MaterialKey::WarmLampGlow, [0.0, 0.0, 0.0], [1.0, 1.0, 1.0], [0.0; 3]);
    save_multi_surface_mesh(&batch, DOORWAY_GLOW_CARD_MESH_RES, mats)
}

/// Build an in-memory standalone catalogue scene tree (`StaticBody3D` when collidable, `Node3D`
/// otherwise) referencing `mesh` with zero `material_override` and canonical metadata.
pub fn build_catalog_scene(
    spec: &CatalogAssetSpec,
    mesh: &Gd<ArrayMesh>,
) -> Result<Gd<Node3D>, String> {
    if mesh.get_surface_count() <= 0 {
        return Err(format!(
            "Catalogue asset '{}' has an ArrayMesh with 0 surfaces",
            spec.slug
        ));
    }

    let mut root: Gd<Node3D> = if spec.is_collidable() {
        StaticBody3D::new_alloc().upcast()
    } else {
        Node3D::new_alloc()
    };
    root.set_name(&spec.node_class_name());
    root.set_meta("_edit_group_", &true.to_variant());
    root.set_meta(CATALOG_ID_META, &spec.slug.to_variant());
    root.set_meta(CATALOG_CATEGORY_META, &spec.category.dir_slug().to_variant());

    let mut mi = MeshInstance3D::new_alloc();
    mi.set_name("Mesh");
    mi.set_mesh(mesh);
    mi.set_visibility_range_end(spec.visibility_range_end_m);
    if !spec.cast_shadow {
        mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    }
    root.add_child(&mi);

    for col in spec.colliders {
        let mut cs = CollisionShape3D::new_alloc();
        cs.set_name(col.name);
        cs.set_position(Vector3::new(col.center_m[0], col.center_m[1], col.center_m[2]));
        match col.shape {
            CatalogColliderShape::Box { half_extents_m } => {
                let mut shape = BoxShape3D::new_gd();
                shape.set_size(Vector3::new(
                    half_extents_m[0] * 2.0,
                    half_extents_m[1] * 2.0,
                    half_extents_m[2] * 2.0,
                ));
                cs.set_shape(&shape);
            }
            CatalogColliderShape::Cylinder { radius_m, height_m } => {
                let mut shape = CylinderShape3D::new_gd();
                shape.set_radius(radius_m);
                shape.set_height(height_m);
                cs.set_shape(&shape);
            }
            CatalogColliderShape::Sphere { radius_m } => {
                let mut shape = SphereShape3D::new_gd();
                shape.set_radius(radius_m);
                cs.set_shape(&shape);
            }
        }
        root.add_child(&cs);
    }

    Ok(root)
}

/// Build, pack, save to `spec.scene_path()`, and free the temporary scene tree so zero orphan nodes remain.
pub fn save_catalog_scene(
    spec: &CatalogAssetSpec,
    mesh: &Gd<ArrayMesh>,
) -> Result<Gd<PackedScene>, String> {
    let scene_dir = spec.category.scene_dir_res();
    ensure_asset_dir(&scene_dir)?;
    let mut root = build_catalog_scene(spec, mesh)?;
    let res_path = spec.scene_path();
    let result = save_packed_scene(&mut root, &res_path);
    root.free();
    result
}

/// Instantiate a saved catalogue `.tscn` `PackedScene` for `placement`, enforcing unit scale and
/// upright orientation on collidable assets and verifying `scene_file_path` so downstream scenes
/// emit `ExtResource`s.
pub fn instantiate_catalog_scene(
    scene: &Gd<PackedScene>,
    placement: &CatalogPlacement,
    default_name: &str,
) -> Result<Gd<Node3D>, String> {
    let spec = placement.spec();
    if spec.is_collidable() && !placement.has_unit_scale() {
        return Err(format!(
            "Collidable catalogue asset '{}' requires unit scale [1, 1, 1], got {:?}",
            spec.slug, placement.scale
        ));
    }
    if spec.is_collidable() && !placement.is_upright() {
        return Err(format!(
            "Collidable catalogue asset '{}' must stay upright, got rot_xz={:?}",
            spec.slug, placement.rot_xz_rad
        ));
    }

    let node_name = placement
        .node_name_override
        .as_deref()
        .unwrap_or(default_name);
    let node = scene
        .instantiate()
        .ok_or_else(|| format!("Failed to instantiate catalogue scene '{}'", spec.slug))?;
    let mut n3d = match node.try_cast::<Node3D>() {
        Ok(n) => n,
        Err(orig) => {
            orig.free();
            return Err(format!(
                "Catalogue scene root for '{}' is not a Node3D",
                spec.slug
            ));
        }
    };
    if n3d.get_scene_file_path().is_empty() {
        n3d.free();
        return Err(format!(
            "Catalogue instance '{}' ('{}') is missing scene_file_path",
            node_name, spec.slug
        ));
    }
    n3d.set_name(node_name);
    n3d.set_position(Vector3::new(
        placement.pos_m[0],
        placement.pos_m[1],
        placement.pos_m[2],
    ));
    n3d.set_rotation(Vector3::new(
        placement.rot_xz_rad[0],
        placement.yaw_rad,
        placement.rot_xz_rad[1],
    ));
    if !placement.has_unit_scale() {
        n3d.set_scale(Vector3::new(
            placement.scale[0],
            placement.scale[1],
            placement.scale[2],
        ));
    }
    Ok(n3d)
}
