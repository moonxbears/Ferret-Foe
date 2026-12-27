//! Canonical Asset Catalogue registry, pure-Rust geometry batching, and placement descriptors.
//!
//! Pure-Rust core (`mod.rs`, `defs.rs`, `companions.rs`) is completely Godot-free so registry
//! invariants, collision bounds, companion decompositions, and CW mesh buffers test directly
//! under `cargo test`. Thin GDExtension scene/mesh realization lives in [`mesh_util`].
//!
//! Coordinate & scale invariants:
//! - Units are meters (`_M`) and radians (`_RAD`).
//! - Rotations follow Godot `Node3D` `EulerOrder::YXZ` (`+Y` yaw: forward = `(sin y, 0, cos y)`).
//! - Collidable (`StaticBody3D`) catalogue assets MUST always be instanced at `scale == [1, 1, 1]`;
//!   distinct sizes are authored as separate canonical `CatalogAssetId` variants.
//! - Every indoor catalogue asset obeys `visibility_range_end_m <= INDOOR_MAX_VIS_RANGE_M` (`100 m`).

pub mod baker;
pub mod companions;
pub mod defs;
pub mod interior_meshes;
pub mod landmark_cave_meshes;
pub mod mesh_util;
pub mod outdoor_meshes;

pub use baker::{CatalogLibrary, instantiate_scene, save_packed_scene};
pub use companions::{
    CompanionOffset, compose_anchor_transform, expand_companion_placements,
    expand_companion_placements_named,
};
pub use defs::{CatalogAssetId, catalog_spec};
pub use mesh_util::{
    batch_to_array_mesh, build_catalog_scene, instantiate_catalog_scene, resolve_surface_material,
    save_catalog_scene, save_multi_surface_mesh,
};

use crate::world::interiors::InteriorMaterial;
use crate::world::materials::MaterialKey;
use crate::world::mesh_batch::{MeshBuffer, rotate_yxz, transform_point_yxz};
use std::collections::BTreeMap;

/// Canonical root directory for all standalone scene-input catalogue `.tscn` assets.
pub const CATALOG_SCENES_ROOT_RES: &str = "res://scenes/catalog";
/// Canonical directory holding shared compressed multi-surface `.res` `ArrayMesh`es for catalogue assets.
pub const CATALOG_MESHES_DIR_RES: &str = "res://assets/world/meshes/catalog";
/// Canonical directory holding standalone dynamic `RigidBody3D` chaos props (`prop_*.tscn`).
pub const PROPS_SCENES_DIR_RES: &str = "res://scenes/props";
/// Canonical directory holding assembled streamable per-floor interior `.tscn` scenes.
pub const FLOOR_SCENES_DIR_RES: &str = "res://scenes/world/interiors";
/// Canonical directory holding pure-architecture per-floor `.res` interior meshes.
pub const INTERIOR_MESHES_DIR_RES: &str = "res://assets/world/meshes/interiors";

/// Visibility cull tier for small indoor tabletop/wall decor, lamps, and electronics.
pub const INDOOR_SMALL_VIS_RANGE_M: f32 = 55.0;
/// Visibility cull tier for medium indoor furniture, rugs, curtains, and ceiling fixtures.
pub const INDOOR_MEDIUM_VIS_RANGE_M: f32 = 75.0;
/// Visibility cull tier for large indoor furniture, appliances, and architectural fixtures.
pub const INDOOR_LARGE_VIS_RANGE_M: f32 = 95.0;
/// Hard ceiling for indoor catalogue asset `visibility_range_end_m` (stays strictly below 120 m test cap).
pub const INDOOR_MAX_VIS_RANGE_M: f32 = 100.0;

/// Metadata key storing the canonical snake_case catalogue slug on every catalogue scene root.
pub const CATALOG_ID_META: &str = "catalog_id";
/// Metadata key storing the canonical category slug on every catalogue scene root.
pub const CATALOG_CATEGORY_META: &str = "catalog_category";

const UNIT_SCALE_EPSILON: f32 = 1e-4;
const DEFAULT_INTERIOR_UV_TILE_M: f32 = 2.0;
const DEFAULT_CATALOG_CYL_SEGS: usize = 10;
const DEFAULT_CATALOG_SPHERE_SEGS: usize = 14;
const DEFAULT_CATALOG_SPHERE_RINGS: usize = 8;

/// Top-level directory category under `res://scenes/catalog/<category>/<slug>.tscn`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CatalogCategory {
    Buildings,
    Furniture,
    Appliances,
    Electronics,
    Lighting,
    Decor,
    Outdoor,
    Foliage,
    Gags,
}

impl CatalogCategory {
    /// Exhaustive list of all canonical catalogue categories in deterministic order.
    pub const ALL: &'static [Self] = &[
        Self::Buildings,
        Self::Furniture,
        Self::Appliances,
        Self::Electronics,
        Self::Lighting,
        Self::Decor,
        Self::Outdoor,
        Self::Foliage,
        Self::Gags,
    ];

    /// Subdirectory slug beneath `res://scenes/catalog/`.
    pub const fn dir_slug(self) -> &'static str {
        match self {
            Self::Buildings => "buildings",
            Self::Furniture => "furniture",
            Self::Appliances => "appliances",
            Self::Electronics => "electronics",
            Self::Lighting => "lighting",
            Self::Decor => "decor",
            Self::Outdoor => "outdoor",
            Self::Foliage => "foliage",
            Self::Gags => "gags",
        }
    }

    /// Full `res://` directory path for scenes in this category.
    pub fn scene_dir_res(self) -> String {
        format!("{CATALOG_SCENES_ROOT_RES}/{}", self.dir_slug())
    }
}

/// Mounting datum contract defining how an asset's local origin (`[0, 0, 0]`) aligns to its host surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CatalogOriginKind {
    /// Floor- or tabletop-standing object whose resting base lies at `y = 0` (`min_y ~ 0`).
    FloorGrounded,
    /// Wall-mounted fixture/frame/sign/awning whose mounting face lies near `z = 0` facing `+Z`.
    WallMounted,
    /// Ceiling-mounted light/stalactite whose anchor sits at `y = 0` with geometry hanging into `-Y`.
    CeilingMounted,
    /// Structure/foundation with deliberate sub-grade skirt (`min_y < 0`) and datum plane at `y = 0`.
    EmbeddedFoundation,
    /// Center-pivoted floating/spinning object whose pivot sits at its geometric center `(0, 0, 0)`.
    CenterPivoted,
}

/// Primitive Jolt collision shape descriptor authored on a collidable catalogue `StaticBody3D`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CatalogColliderShape {
    Box { half_extents_m: [f32; 3] },
    Cylinder { radius_m: f32, height_m: f32 },
    Sphere { radius_m: f32 },
}

/// One `CollisionShape3D` child descriptor in local asset space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CatalogColliderSpec {
    pub name: &'static str,
    pub center_m: [f32; 3],
    pub shape: CatalogColliderShape,
}

impl CatalogColliderSpec {
    /// Construct a box collider from its center and full `(width, height, depth)` extents in meters.
    pub const fn box_centered(
        name: &'static str,
        cx: f32,
        cy: f32,
        cz: f32,
        w: f32,
        h: f32,
        d: f32,
    ) -> Self {
        Self {
            name,
            center_m: [cx, cy, cz],
            shape: CatalogColliderShape::Box {
                half_extents_m: [w * 0.5, h * 0.5, d * 0.5],
            },
        }
    }

    /// Construct a box collider resting on `y0` with full `(width, height, depth)` extents in meters.
    pub const fn box_from_y(
        name: &'static str,
        cx: f32,
        y0: f32,
        cz: f32,
        w: f32,
        h: f32,
        d: f32,
    ) -> Self {
        Self::box_centered(name, cx, y0 + h * 0.5, cz, w, h, d)
    }

    /// Construct a vertical cylinder collider resting on `y0` with given `diameter_m` and `height_m`.
    pub const fn cyl_from_y(
        name: &'static str,
        cx: f32,
        y0: f32,
        cz: f32,
        diameter_m: f32,
        height_m: f32,
    ) -> Self {
        Self {
            name,
            center_m: [cx, y0 + height_m * 0.5, cz],
            shape: CatalogColliderShape::Cylinder {
                radius_m: diameter_m * 0.5,
                height_m,
            },
        }
    }

    /// Local-space axis-aligned bounding box `(min_m, max_m)` enclosing this collider.
    pub fn local_aabb(&self) -> ([f32; 3], [f32; 3]) {
        let [cx, cy, cz] = self.center_m;
        let [hx, hy, hz] = match self.shape {
            CatalogColliderShape::Box { half_extents_m } => half_extents_m,
            CatalogColliderShape::Cylinder { radius_m, height_m } => {
                [radius_m, height_m * 0.5, radius_m]
            }
            CatalogColliderShape::Sphere { radius_m } => [radius_m, radius_m, radius_m],
        };
        ([cx - hx, cy - hy, cz - hz], [cx + hx, cy + hy, cz + hz])
    }
}

/// Canonical pure-Rust metadata contract for one atomic catalogue asset.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CatalogAssetSpec {
    pub id: CatalogAssetId,
    pub slug: &'static str,
    pub category: CatalogCategory,
    pub origin_kind: CatalogOriginKind,
    pub is_indoor: bool,
    pub local_bounds_min_m: [f32; 3],
    pub local_bounds_max_m: [f32; 3],
    pub colliders: &'static [CatalogColliderSpec],
    pub visibility_range_end_m: f32,
    pub cast_shadow: bool,
}

impl CatalogAssetSpec {
    /// Canonical `.tscn` scene path: `res://scenes/catalog/<category>/<slug>.tscn`.
    pub fn scene_path(&self) -> String {
        format!(
            "{CATALOG_SCENES_ROOT_RES}/{}/{}.tscn",
            self.category.dir_slug(),
            self.slug
        )
    }

    /// Canonical shared `.res` multi-surface `ArrayMesh` path: `res://assets/world/meshes/catalog/<slug>.res`.
    pub fn mesh_path(&self) -> String {
        format!("{CATALOG_MESHES_DIR_RES}/{}.res", self.slug)
    }

    /// Returns `true` when the standalone `.tscn` uses a `StaticBody3D` root with colliders.
    pub const fn is_collidable(&self) -> bool {
        !self.colliders.is_empty()
    }

    /// PascalCase node name derived deterministically from `self.slug`.
    pub fn node_class_name(&self) -> String {
        let mut out = String::with_capacity(self.slug.len());
        let mut cap_next = true;
        for ch in self.slug.chars() {
            if ch == '_' {
                cap_next = true;
            } else if cap_next {
                out.push(ch.to_ascii_uppercase());
                cap_next = false;
            } else {
                out.push(ch);
            }
        }
        out
    }
}

/// Parent-space axis-aligned bounding box derived from a placed catalogue collider.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorldColliderAabb {
    pub min_m: [f32; 3],
    pub max_m: [f32; 3],
}

impl WorldColliderAabb {
    /// True when this AABB strictly overlaps `[other_min, other_max]` in all 3 axes.
    pub fn intersects(&self, other_min: [f32; 3], other_max: [f32; 3]) -> bool {
        self.min_m[0] < other_max[0]
            && self.max_m[0] > other_min[0]
            && self.min_m[1] < other_max[1]
            && self.max_m[1] > other_min[1]
            && self.min_m[2] < other_max[2]
            && self.max_m[2] > other_min[2]
    }

    /// True when this AABB overlaps the horizontal `[min_x..max_x, min_z..max_z]` rectangle.
    pub fn intersects_xz(&self, min_x: f32, max_x: f32, min_z: f32, max_z: f32) -> bool {
        self.min_m[0] < max_x
            && self.max_m[0] > min_x
            && self.min_m[2] < max_z
            && self.max_m[2] > min_z
    }
}

/// Single independent instance of an atomic catalogue `.tscn` placed in an interior, landmark, cave, or district.
#[derive(Debug, Clone, PartialEq)]
pub struct CatalogPlacement {
    pub asset: CatalogAssetId,
    pub pos_m: [f32; 3],
    pub yaw_rad: f32,
    /// Optional X/Z tilt in radians (EulerOrder::YXZ); MUST remain `[0.0, 0.0]` for collidable assets.
    pub rot_xz_rad: [f32; 2],
    /// Instance scale; MUST remain `[1.0, 1.0, 1.0]` for collidable (`StaticBody3D`) assets.
    pub scale: [f32; 3],
    /// Optional explicit Godot node name (e.g., `Some("SecretRelic")` for cave pickup contracts).
    pub node_name_override: Option<String>,
}

impl CatalogPlacement {
    /// Create a unit-scaled, upright placement at `(pos_m, yaw_rad)` with default generated node name.
    pub fn new(asset: CatalogAssetId, pos_m: [f32; 3], yaw_rad: f32) -> Self {
        Self {
            asset,
            pos_m,
            yaw_rad,
            rot_xz_rad: [0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            node_name_override: None,
        }
    }

    /// Override X/Z tilt in radians (intended strictly for non-collidable organic/cave decor).
    pub fn with_tilt(mut self, rot_x_rad: f32, rot_z_rad: f32) -> Self {
        self.rot_xz_rad = [rot_x_rad, rot_z_rad];
        self
    }

    /// Full Godot `EulerOrder::YXZ` rotation `[rot_x, yaw, rot_z]` in radians.
    pub const fn rot_yxz_rad(&self) -> [f32; 3] {
        [self.rot_xz_rad[0], self.yaw_rad, self.rot_xz_rad[1]]
    }

    /// True when `self.rot_xz_rad` is within `1e-4` rad of `[0.0, 0.0]`.
    pub fn is_upright(&self) -> bool {
        self.rot_xz_rad[0].abs() <= UNIT_SCALE_EPSILON
            && self.rot_xz_rad[1].abs() <= UNIT_SCALE_EPSILON
    }

    /// Override scale (intended strictly for non-collidable decor/foliage such as rugs or stalactites).
    pub fn with_scale(mut self, scale: [f32; 3]) -> Self {
        self.scale = scale;
        self
    }

    /// Override the instantiated Godot node name.
    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.node_name_override = Some(name.into());
        self
    }

    /// Look up the canonical static asset specification for this placement.
    pub fn spec(&self) -> &'static CatalogAssetSpec {
        catalog_spec(self.asset)
    }

    /// True when `self.scale` is within `1e-4` of `[1.0, 1.0, 1.0]`.
    pub fn has_unit_scale(&self) -> bool {
        (self.scale[0] - 1.0).abs() <= UNIT_SCALE_EPSILON
            && (self.scale[1] - 1.0).abs() <= UNIT_SCALE_EPSILON
            && (self.scale[2] - 1.0).abs() <= UNIT_SCALE_EPSILON
    }

    /// Parent-space AABB enclosing this placement's visual bounds after scaling and YXZ `+Y` yaw rotation.
    pub fn world_aabb(&self) -> ([f32; 3], [f32; 3]) {
        let spec = self.spec();
        transform_local_aabb(
            spec.local_bounds_min_m,
            spec.local_bounds_max_m,
            self.pos_m,
            self.yaw_rad,
            self.scale,
        )
    }

    /// Parent-space AABBs for every `CollisionShape3D` belonging to this placement.
    ///
    /// Returns an empty `Vec` for non-collidable decor/lighting assets.
    pub fn world_colliders(&self) -> Vec<WorldColliderAabb> {
        let spec = self.spec();
        let mut out = Vec::with_capacity(spec.colliders.len());
        for col in spec.colliders {
            let (lmin, lmax) = col.local_aabb();
            let (min_m, max_m) =
                transform_local_aabb(lmin, lmax, self.pos_m, self.yaw_rad, self.scale);
            out.push(WorldColliderAabb { min_m, max_m });
        }
        out
    }
}

/// Transform a local AABB by `(scale, yaw_rad around +Y, translation)` into parent space.
pub fn transform_local_aabb(
    local_min_m: [f32; 3],
    local_max_m: [f32; 3],
    pos_m: [f32; 3],
    yaw_rad: f32,
    scale: [f32; 3],
) -> ([f32; 3], [f32; 3]) {
    let sx0 = local_min_m[0] * scale[0];
    let sx1 = local_max_m[0] * scale[0];
    let sy0 = local_min_m[1] * scale[1];
    let sy1 = local_max_m[1] * scale[1];
    let sz0 = local_min_m[2] * scale[2];
    let sz1 = local_max_m[2] * scale[2];

    let (min_x_s, max_x_s) = (sx0.min(sx1), sx0.max(sx1));
    let (min_y_s, max_y_s) = (sy0.min(sy1), sy0.max(sy1));
    let (min_z_s, max_z_s) = (sz0.min(sz1), sz0.max(sz1));

    let (s, c) = yaw_rad.sin_cos();
    let corners_xz = [
        (min_x_s, min_z_s),
        (max_x_s, min_z_s),
        (min_x_s, max_z_s),
        (max_x_s, max_z_s),
    ];

    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut min_z = f32::INFINITY;
    let mut max_z = f32::NEG_INFINITY;

    for (lx, lz) in corners_xz {
        let wx = pos_m[0] + lx * c + lz * s;
        let wz = pos_m[2] - lx * s + lz * c;
        min_x = min_x.min(wx);
        max_x = max_x.max(wx);
        min_z = min_z.min(wz);
        max_z = max_z.max(wz);
    }

    (
        [min_x, pos_m[1] + min_y_s, min_z],
        [max_x, pos_m[1] + max_y_s, max_z],
    )
}

/// Shared surface material identifier for multi-surface `.res` `ArrayMesh`es.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CatalogSurfaceMat {
    Standard(MaterialKey),
    FoliageShader,
    WaterPoolShader,
}

impl CatalogSurfaceMat {
    /// Deterministic surface ordering key matching `MaterialKey` discriminants.
    pub const fn sort_key(self) -> usize {
        match self {
            Self::Standard(key) => key as usize,
            Self::FoliageShader => 10_000,
            Self::WaterPoolShader => 10_001,
        }
    }
}

/// Map a Godot-free `InteriorMaterial` token to its canonical `MaterialKey` palette slot.
pub const fn material_key_for_interior(mat: InteriorMaterial) -> MaterialKey {
    match mat {
        InteriorMaterial::DrywallWhite => MaterialKey::DrywallWhite,
        InteriorMaterial::CeramicTile => MaterialKey::CeramicTile,
        InteriorMaterial::BathroomTile => MaterialKey::BathroomTile,
        InteriorMaterial::CarpetBeige => MaterialKey::CarpetBeige,
        InteriorMaterial::CarpetOffice => MaterialKey::CarpetOffice,
        InteriorMaterial::HardwoodFloor => MaterialKey::HardwoodFloor,
        InteriorMaterial::PorcelainWhite => MaterialKey::PorcelainWhite,
        InteriorMaterial::CounterGranite => MaterialKey::CounterGranite,
        InteriorMaterial::FabricUpholstery => MaterialKey::FabricUpholstery,
        InteriorMaterial::BeddingBlue => MaterialKey::BeddingBlue,
        InteriorMaterial::BeddingWarm => MaterialKey::BeddingWarm,
        InteriorMaterial::CardboardBox => MaterialKey::CardboardBox,
        InteriorMaterial::WoodPlank => MaterialKey::WoodPlank,
        InteriorMaterial::WoodDark => MaterialKey::WoodDark,
        InteriorMaterial::WoodLog => MaterialKey::WoodLog,
        InteriorMaterial::RedBarn => MaterialKey::RedBarn,
        InteriorMaterial::CreamWall => MaterialKey::CreamWall,
        InteriorMaterial::PastelBlue => MaterialKey::PastelBlue,
        InteriorMaterial::PastelMint => MaterialKey::PastelMint,
        InteriorMaterial::PastelYellow => MaterialKey::PastelYellow,
        InteriorMaterial::PastelCoral => MaterialKey::PastelCoral,
        InteriorMaterial::Brick => MaterialKey::Brick,
        InteriorMaterial::Stone => MaterialKey::Stone,
        InteriorMaterial::StoneDark => MaterialKey::StoneDark,
        InteriorMaterial::Marble => MaterialKey::Marble,
        InteriorMaterial::MarbleDark => MaterialKey::MarbleDark,
        InteriorMaterial::MuseumFloor => MaterialKey::MuseumFloor,
        InteriorMaterial::Steel => MaterialKey::Steel,
        InteriorMaterial::SteelDark => MaterialKey::SteelDark,
        InteriorMaterial::Gold => MaterialKey::Gold,
        InteriorMaterial::GlassCyan => MaterialKey::GlassCyan,
        InteriorMaterial::LampGlow => MaterialKey::LampGlow,
        InteriorMaterial::VelvetRed => MaterialKey::VelvetRed,
        InteriorMaterial::HayGold => MaterialKey::HayGold,
        InteriorMaterial::RoofSlate => MaterialKey::RoofSlate,
        InteriorMaterial::CupRed => MaterialKey::CupRed,
        InteriorMaterial::CupWhite => MaterialKey::CupWhite,
        InteriorMaterial::VentMetal => MaterialKey::VentMetal,
        InteriorMaterial::ScreenDark => MaterialKey::ScreenDark,
        InteriorMaterial::BrassTrim => MaterialKey::BrassTrim,
        InteriorMaterial::ChalkboardSlate => MaterialKey::ChalkboardSlate,
        InteriorMaterial::WainscotWood => MaterialKey::WainscotWood,
        InteriorMaterial::MirrorChrome => MaterialKey::MirrorChrome,
        InteriorMaterial::MarbleTile => MaterialKey::MarbleTile,
        InteriorMaterial::RugPattern => MaterialKey::RugPattern,
        InteriorMaterial::WarmLampGlow => MaterialKey::WarmLampGlow,
        InteriorMaterial::FoliageGreen => MaterialKey::FoliageApple,
    }
}

/// Physical UV tile repeat scale in meters for standard PBR materials.
pub const fn uv_scale_for_material_key(key: MaterialKey) -> f32 {
    match key {
        MaterialKey::MarbleTile => 1.0,
        MaterialKey::CeramicTile | MaterialKey::BathroomTile => 1.1,
        MaterialKey::PorcelainWhite => 1.2,
        MaterialKey::WainscotWood | MaterialKey::CounterGranite => 1.4,
        MaterialKey::HardwoodFloor => 1.8,
        MaterialKey::DrywallWhite
        | MaterialKey::CarpetBeige
        | MaterialKey::CarpetOffice
        | MaterialKey::FabricUpholstery
        | MaterialKey::BeddingBlue
        | MaterialKey::BeddingWarm => 2.2,
        MaterialKey::CardboardBox => 0.9,
        MaterialKey::ScreenDark
        | MaterialKey::BrassTrim
        | MaterialKey::ChalkboardSlate
        | MaterialKey::MirrorChrome
        | MaterialKey::RugPattern
        | MaterialKey::WarmLampGlow
        | MaterialKey::Steel
        | MaterialKey::SteelDark
        | MaterialKey::Gold
        | MaterialKey::GlassCyan
        | MaterialKey::LampGlow
        | MaterialKey::CupRed
        | MaterialKey::CupWhite
        | MaterialKey::VentMetal
        | MaterialKey::FoliageApple => 1.0,
        _ => DEFAULT_INTERIOR_UV_TILE_M,
    }
}

/// Pure-Rust multi-surface mesh accumulator exporting to one compressed `.res` `ArrayMesh`.
///
/// Surfaces are keyed deterministically by [`CatalogSurfaceMat::sort_key`] so identical builds
/// always emit bit-identical surface orderings.
#[derive(Debug, Clone, Default)]
pub struct CatalogMeshBatch {
    surfaces: BTreeMap<usize, (CatalogSurfaceMat, MeshBuffer)>,
}

impl CatalogMeshBatch {
    /// Create an empty multi-surface mesh batch.
    pub fn new() -> Self {
        Self {
            surfaces: BTreeMap::new(),
        }
    }

    /// Borrow or create the `MeshBuffer` for `mat`.
    pub fn surface(&mut self, mat: CatalogSurfaceMat) -> &mut MeshBuffer {
        let entry = self
            .surfaces
            .entry(mat.sort_key())
            .or_insert_with(|| (mat, MeshBuffer::new()));
        &mut entry.1
    }

    /// Borrow or create the `MeshBuffer` for a standard `MaterialKey` palette slot.
    pub fn standard(&mut self, key: MaterialKey) -> &mut MeshBuffer {
        self.surface(CatalogSurfaceMat::Standard(key))
    }

    /// Borrow or create the `MeshBuffer` for a Godot-free `InteriorMaterial`.
    pub fn interior(&mut self, mat: InteriorMaterial) -> &mut MeshBuffer {
        self.standard(material_key_for_interior(mat))
    }

    /// Append a box centered at `center_m` with calibrated PBR UV tiling and arbitrary YXZ rotation.
    pub fn push_tiled_box(
        &mut self,
        key: MaterialKey,
        center_m: [f32; 3],
        size_m: [f32; 3],
        rot_yxz_rad: [f32; 3],
    ) {
        let tile_m = uv_scale_for_material_key(key);
        let frame_top_01 = key == MaterialKey::RugPattern;
        let buf = self.standard(key);
        push_oriented_tiled_box(buf, center_m, size_m, rot_yxz_rad, tile_m, frame_top_01);
    }

    /// Append a box resting at `y0` with full `(w, h, d)` extents and Y-axis yaw rotation.
    #[allow(clippy::too_many_arguments)]
    pub fn push_box_from_y(
        &mut self,
        key: MaterialKey,
        cx: f32,
        y0: f32,
        cz: f32,
        w: f32,
        h: f32,
        d: f32,
        yaw_rad: f32,
    ) {
        self.push_tiled_box(key, [cx, y0 + h * 0.5, cz], [w, h, d], [0.0, yaw_rad, 0.0]);
    }

    /// Append a vertical cylinder resting at `y0` with `diameter_m`, `height_m`, and `segments`.
    #[allow(clippy::too_many_arguments)]
    pub fn push_cyl_from_y(
        &mut self,
        key: MaterialKey,
        cx: f32,
        y0: f32,
        cz: f32,
        diameter_m: f32,
        height_m: f32,
        segments: usize,
    ) {
        let r = diameter_m * 0.5;
        self.standard(key).push_cylinder(
            [cx, y0 + height_m * 0.5, cz],
            r,
            r,
            height_m,
            segments.max(DEFAULT_CATALOG_CYL_SEGS.min(6)),
            [0.0, 0.0, 0.0],
            true,
            true,
        );
    }

    /// Append a tapered vertical cylinder/frustum resting at `y0`.
    #[allow(clippy::too_many_arguments)]
    pub fn push_tapered_cyl_from_y(
        &mut self,
        key: MaterialKey,
        cx: f32,
        y0: f32,
        cz: f32,
        radius_top_m: f32,
        radius_bot_m: f32,
        height_m: f32,
        segments: usize,
    ) {
        self.standard(key).push_cylinder(
            [cx, y0 + height_m * 0.5, cz],
            radius_top_m,
            radius_bot_m,
            height_m,
            segments.max(6),
            [0.0, 0.0, 0.0],
            radius_top_m > 1e-4,
            radius_bot_m > 1e-4,
        );
    }

    /// Append a rounded sphere/ellipsoid resting at `y0` with horizontal `diameter_m` and vertical `height_m`.
    #[allow(clippy::too_many_arguments)]
    pub fn push_sphere_from_y(
        &mut self,
        key: MaterialKey,
        cx: f32,
        y0: f32,
        cz: f32,
        diameter_m: f32,
        height_m: f32,
    ) {
        self.standard(key).push_sphere_colored(
            [cx, y0 + height_m * 0.5, cz],
            diameter_m * 0.5,
            height_m,
            DEFAULT_CATALOG_SPHERE_SEGS,
            DEFAULT_CATALOG_SPHERE_RINGS,
            None,
            None,
        );
    }

    /// Append a thin framed panel (e.g., mirror, artwork, chalkboard, whiteboard) resting at `y0`.
    #[allow(clippy::too_many_arguments)]
    pub fn push_framed_panel(
        &mut self,
        cx: f32,
        y0: f32,
        cz: f32,
        w: f32,
        h: f32,
        thickness_m: f32,
        frame_key: MaterialKey,
        face_key: MaterialKey,
    ) {
        let rim = 0.06_f32.min(w * 0.14).min(h * 0.14);
        self.push_box_from_y(frame_key, cx, y0, cz, w, rim, thickness_m, 0.0);
        self.push_box_from_y(frame_key, cx, y0 + h - rim, cz, w, rim, thickness_m, 0.0);
        self.push_box_from_y(
            frame_key,
            cx - w * 0.5 + rim * 0.5,
            y0 + rim,
            cz,
            rim,
            h - rim * 2.0,
            thickness_m,
            0.0,
        );
        self.push_box_from_y(
            frame_key,
            cx + w * 0.5 - rim * 0.5,
            y0 + rim,
            cz,
            rim,
            h - rim * 2.0,
            thickness_m,
            0.0,
        );
        self.push_box_from_y(
            face_key,
            cx,
            y0 + rim * 0.85,
            cz - thickness_m * 0.08,
            w - rim * 1.7,
            h - rim * 1.7,
            thickness_m * 0.65,
            0.0,
        );
    }

    /// Append four symmetrical legs at `(±dx, ±dz)` resting at `y0`.
    #[allow(clippy::too_many_arguments)]
    pub fn push_four_legs(
        &mut self,
        dx: f32,
        dz: f32,
        y0: f32,
        height_m: f32,
        leg_thick_m: f32,
        key: MaterialKey,
    ) {
        for sx in [-dx, dx] {
            for sz in [-dz, dz] {
                self.push_box_from_y(key, sx, y0, sz, leg_thick_m, height_m, leg_thick_m, 0.0);
            }
        }
    }

    /// True when no non-empty surface geometry has been appended.
    pub fn is_empty(&self) -> bool {
        self.surfaces.values().all(|(_, buf)| buf.is_empty())
    }

    /// Count of non-empty surfaces in this batch.
    pub fn surface_count(&self) -> usize {
        self.surfaces
            .values()
            .filter(|(_, buf)| !buf.is_empty())
            .count()
    }

    /// Total triangle count summed across all surfaces.
    pub fn total_triangles(&self) -> usize {
        self.surfaces
            .values()
            .map(|(_, buf)| buf.triangle_count())
            .sum()
    }

    /// Combined local-space AABB `(min_m, max_m)` across all non-empty surfaces.
    pub fn aabb(&self) -> Option<([f32; 3], [f32; 3])> {
        let mut bounds: Option<([f32; 3], [f32; 3])> = None;
        for (_, buf) in self.surfaces.values() {
            let Some((bmin, bmax)) = buf.aabb() else {
                continue;
            };
            bounds = Some(match bounds {
                None => (bmin, bmax),
                Some((mut min, mut max)) => {
                    for k in 0..3 {
                        min[k] = min[k].min(bmin[k]);
                        max[k] = max[k].max(bmax[k]);
                    }
                    (min, max)
                }
            });
        }
        bounds
    }

    /// Deterministic iterator over every non-empty `(CatalogSurfaceMat, &MeshBuffer)`.
    pub fn iter_surfaces(&self) -> impl Iterator<Item = (CatalogSurfaceMat, &MeshBuffer)> {
        self.surfaces
            .values()
            .filter(|(_, buf)| !buf.is_empty())
            .map(|(mat, buf)| (*mat, buf))
    }
}

#[inline]
fn add3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[inline]
fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
fn normalize3(v: [f32; 3]) -> [f32; 3] {
    let len_sq = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
    if len_sq <= 1e-12 {
        return [0.0, 1.0, 0.0];
    }
    let inv = len_sq.sqrt().recip();
    [v[0] * inv, v[1] * inv, v[2] * inv]
}

/// Append a box with material-calibrated UVs, arbitrary YXZ rotation, and Godot CW outward winding.
pub fn push_oriented_tiled_box(
    buf: &mut MeshBuffer,
    pos: [f32; 3],
    size: [f32; 3],
    rot_yxz: [f32; 3],
    tile_size_m: f32,
    frame_top_uv_01: bool,
) {
    let hx = size[0] * 0.5;
    let hy = size[1] * 0.5;
    let hz = size[2] * 0.5;
    let tile_m = tile_size_m.max(0.1);

    let faces: [([f32; 3], [f32; 3], [f32; 3], [f32; 3], f32, f32, bool); 6] = [
        ([0.0, 0.0, hz], [hx, 0.0, 0.0], [0.0, hy, 0.0], [0.0, 0.0, 1.0], size[0], size[1], false),
        ([0.0, 0.0, -hz], [-hx, 0.0, 0.0], [0.0, hy, 0.0], [0.0, 0.0, -1.0], size[0], size[1], false),
        ([hx, 0.0, 0.0], [0.0, 0.0, -hz], [0.0, hy, 0.0], [1.0, 0.0, 0.0], size[2], size[1], false),
        ([-hx, 0.0, 0.0], [0.0, 0.0, hz], [0.0, hy, 0.0], [-1.0, 0.0, 0.0], size[2], size[1], false),
        ([0.0, hy, 0.0], [hx, 0.0, 0.0], [0.0, 0.0, -hz], [0.0, 1.0, 0.0], size[0], size[2], true),
        ([0.0, -hy, 0.0], [hx, 0.0, 0.0], [0.0, 0.0, hz], [0.0, -1.0, 0.0], size[0], size[2], true),
    ];

    for (fc, u, v, n, fw, fh, is_horizontal) in faces {
        let wn = normalize3(rotate_yxz(rot_yxz, n));
        let bl = transform_point_yxz(pos, rot_yxz, sub3(sub3(fc, u), v));
        let tl = transform_point_yxz(pos, rot_yxz, add3(sub3(fc, u), v));
        let tr = transform_point_yxz(pos, rot_yxz, add3(add3(fc, u), v));
        let br = transform_point_yxz(pos, rot_yxz, sub3(add3(fc, u), v));
        let (su, sv) = if frame_top_uv_01 {
            if is_horizontal {
                (1.0, 1.0)
            } else {
                (1.0, 0.03)
            }
        } else {
            ((fw / tile_m).max(0.25), (fh / tile_m).max(0.25))
        };

        let base = buf.positions.len() as i32;
        buf.positions.extend_from_slice(&[bl, tl, tr, br]);
        buf.normals.extend_from_slice(&[wn, wn, wn, wn]);
        buf.uvs
            .extend_from_slice(&[[0.0, sv], [0.0, 0.0], [su, 0.0], [su, sv]]);
        buf.indices
            .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
}
