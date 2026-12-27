//! Runtime static scene batcher, mesh merger, and shadow-cull optimizer for baked `IslandWorld`.
//!
//! Operates once at boot in `WorldStreamer::attach` (plus lightweight shadow/vis setup on
//! `BuildingInteriorStreamer` mount) without mutating baked `.tscn` assets on disk. Preserves
//! 100% of `StaticBody3D` / `CollisionShape3D` colliders, streaming metadata, gameplay nodes
//! (`ChaosProps`, `HoardDen`, spinners, `InteriorMount`, `ElevatorRuntime`), materials, tangents,
//! and visual fidelity while collapsing thousands of individual `MeshInstance3D` draw calls into
//! spatial-chunked material-merged `ArrayMesh`es (and `MultiMeshInstance3D`s for high-poly dense
//! repeated foliage), splitting huge `400 × 400 m` dressing tree tiles into `200 × 200 m` shadow
//! quadrants, and collecting shader-signature-deduplicated `MultiMesh` prewarm entries.

use godot::builtin::{
    Aabb, Basis, Color, GString, PackedColorArray, PackedFloat32Array, PackedInt32Array,
    PackedVector2Array, PackedVector3Array, Rid, Transform3D, VarArray, Variant, Vector2, Vector3,
};
use godot::classes::base_material_3d::{Feature, Flags, TextureParam};
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::mesh::{ArrayType, PrimitiveType};
use godot::classes::multi_mesh::TransformFormat;
use godot::classes::{
    AnimatableBody3D, ArrayMesh, BaseMaterial3D, CharacterBody3D, CollisionObject3D,
    CollisionShape3D, Light3D, Material, Mesh, MeshInstance3D, MultiMesh, MultiMeshInstance3D,
    Node, Node3D, PrimitiveMesh, ReflectionProbe, RenderingServer, RigidBody3D, ShaderMaterial,
};
use godot::meta::ToGodot;
use godot::obj::{EngineEnum, Gd, NewAlloc, NewGd, Singleton};
use std::collections::{HashMap, HashSet};

/// Tightened visibility range cap (meters) for tiny outdoor catalog clutter meshes.
pub const TINY_CLUTTER_MAX_VIS_RANGE_M: f32 = 105.0;
/// Visibility range cap (meters) for mounted interior floor furniture (`> LOAD_RADIUS_M = 62 m`).
pub const INTERIOR_FURNITURE_MAX_VIS_RANGE_M: f32 = 65.0;
/// Visibility cutoff (meters) separating compact near clutter from mid-range structures.
const NEAR_TIER_MAX_VIS_M: f32 = 125.0;
/// Visibility cutoff (meters) separating mid-range structures from far/vista landmarks & skylines.
const MID_TIER_MAX_VIS_M: f32 = 450.0;
/// Spatial cell size (meters) for compact near-clutter batches (`0 < vis <= 125 m`).
const NEAR_CLUTTER_CELL_M: f32 = 160.0;
/// Spatial cell size (meters) for mid-range buildings, houses & props (`125 < vis <= 450 m`).
const MID_STRUCT_CELL_M: f32 = 240.0;
/// Spatial cell size (meters) for far vistas, megablocks, skyline towers & networks (`vis > 450 m` or infinite).
const FAR_VISTA_CELL_M: f32 = 360.0;
/// Spatial cell size (meters) for merged static bridge visual geometry.
const BRIDGE_MERGE_CELL_M: f32 = 250.0;
/// Spatial cell size (meters) for merged static road & rail visual geometry.
const NETWORK_MERGE_CELL_M: f32 = 360.0;
/// Minimum total replicated vertex count in a spatial cell before preferring GPU `MultiMesh`
/// instancing over static material merging (keeps dense high-poly trees instanced to save VRAM
/// while collapsing small/medium clutter and buildings across shared materials into minimal draws).
const MULTIMESH_MIN_TOTAL_VERTS: usize = 24_000;
/// Minimum repeated instance count in a cell required to emit a `MultiMesh` instead of merging.
const MULTIMESH_MIN_INSTANCES: usize = 4;
/// Minimum dressing tree instance count in a `400 × 400 m` tile before 2×2 quadrant splitting.
const DRESSING_TREE_SPLIT_MIN_INSTANCES: usize = 16;
/// Half-extent (meters) of a 2×2 quadrant inside a `400 × 400 m` dressing tile.
pub const DRESSING_QUADRANT_HALF_EXTENT_M: f32 = 100.0;

/// Coarse 3-tier visibility grouping that prevents fragmentation into dozens of 10 m buckets
/// without ever shortening any source mesh's visibility range (each tier uses `max(vis_end)`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VisTier {
    /// `0 < vis <= 125 m` (clutter, street lamps, flower boxes, doorway glows).
    NearClutter = 0,
    /// `125 < vis <= 450 m` (houses, midrises, trees, stalls, gazebos).
    MidStruct = 1,
    /// `vis > 450 m` or infinite (`<= 0.0`) (megablocks, skyline towers, bridges, roads).
    FarVista = 2,
}

impl VisTier {
    /// Classify a source `visibility_range_end` (meters) into one of the 3 zero-sacrifice tiers.
    #[inline]
    pub fn from_vis_end_m(vis_end_m: f32) -> Self {
        if !vis_end_m.is_finite() || vis_end_m <= 0.0 || vis_end_m > MID_TIER_MAX_VIS_M {
            Self::FarVista
        } else if vis_end_m <= NEAR_TIER_MAX_VIS_M {
            Self::NearClutter
        } else {
            Self::MidStruct
        }
    }

    /// Default spatial cell width (meters) for this visibility tier.
    #[inline]
    pub const fn default_cell_size_m(self) -> f32 {
        match self {
            Self::NearClutter => NEAR_CLUTTER_CELL_M,
            Self::MidStruct => MID_STRUCT_CELL_M,
            Self::FarVista => FAR_VISTA_CELL_M,
        }
    }
}

/// Canonical shader-pipeline feature signature for a Godot [`Material`].
///
/// Godot Forward+ compiles one Vulkan pipeline per unique custom `Shader` RID or unique
/// `BaseMaterial3D` feature-flag combination — distinct `StandardMaterial3D` instances with
/// matching feature flags share the exact same compiled pipeline. Deduplicating prewarm entries
/// by this signature avoids compiling dozens of redundant pipelines and saves hundreds of MiB of
/// host Vulkan driver memory while warming 100% of active shader permutations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MaterialShaderSignature {
    /// Custom `.gdshader` material keyed by its underlying `Shader` RID.
    Shader { shader_rid: Rid },
    /// Built-in `StandardMaterial3D` / `BaseMaterial3D` keyed strictly by shader-defining flags.
    Standard {
        transparency_ord: i32,
        cull_mode_ord: i32,
        shading_mode_ord: i32,
        blend_mode_ord: i32,
        vertex_color_albedo: bool,
        vertex_color_srgb: bool,
        no_depth_test: bool,
        triplanar: bool,
        has_albedo_tex: bool,
        has_normal_map: bool,
        has_roughness_tex: bool,
        has_metallic_tex: bool,
        has_emission: bool,
        has_emission_tex: bool,
        has_rim: bool,
        has_clearcoat: bool,
        has_backlight: bool,
    },
    /// Fallback for any other custom `Material` subclass.
    Other { mat_rid: Rid },
}

/// Compute the canonical Forward+ shader-pipeline signature for `mat`.
pub fn material_shader_signature(mat: &Gd<Material>) -> MaterialShaderSignature {
    if let Ok(sm) = mat.clone().try_cast::<ShaderMaterial>()
        && let Some(shader) = sm.get_shader()
    {
        return MaterialShaderSignature::Shader {
            shader_rid: shader.get_rid(),
        };
    }
    if let Ok(bm) = mat.clone().try_cast::<BaseMaterial3D>() {
        return MaterialShaderSignature::Standard {
            transparency_ord: bm.get_transparency().ord(),
            cull_mode_ord: bm.get_cull_mode().ord(),
            shading_mode_ord: bm.get_shading_mode().ord(),
            blend_mode_ord: bm.get_blend_mode().ord(),
            vertex_color_albedo: bm.get_flag(Flags::ALBEDO_FROM_VERTEX_COLOR),
            vertex_color_srgb: bm.get_flag(Flags::SRGB_VERTEX_COLOR),
            no_depth_test: bm.get_flag(Flags::DISABLE_DEPTH_TEST),
            triplanar: bm.get_flag(Flags::UV1_USE_TRIPLANAR),
            has_albedo_tex: bm.get_texture(TextureParam::ALBEDO).is_some(),
            has_normal_map: bm.get_feature(Feature::NORMAL_MAPPING)
                && bm.get_texture(TextureParam::NORMAL).is_some(),
            has_roughness_tex: bm.get_texture(TextureParam::ROUGHNESS).is_some(),
            has_metallic_tex: bm.get_texture(TextureParam::METALLIC).is_some(),
            has_emission: bm.get_feature(Feature::EMISSION),
            has_emission_tex: bm.get_feature(Feature::EMISSION)
                && bm.get_texture(TextureParam::EMISSION).is_some(),
            has_rim: bm.get_feature(Feature::RIM),
            has_clearcoat: bm.get_feature(Feature::CLEARCOAT),
            has_backlight: bm.get_feature(Feature::BACKLIGHT),
        };
    }
    MaterialShaderSignature::Other {
        mat_rid: mat.get_rid(),
    }
}

/// Aggregate counters reported by runtime batching passes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BatchSummary {
    pub multimesh_nodes_created: usize,
    pub merged_mesh_nodes_created: usize,
    pub source_meshes_replaced: usize,
    pub wrapper_nodes_freed: usize,
    pub dressing_quadrants_created: usize,
}

impl BatchSummary {
    fn accumulate(&mut self, other: Self) {
        self.multimesh_nodes_created += other.multimesh_nodes_created;
        self.merged_mesh_nodes_created += other.merged_mesh_nodes_created;
        self.source_meshes_replaced += other.source_meshes_replaced;
        self.wrapper_nodes_freed += other.wrapper_nodes_freed;
        self.dressing_quadrants_created += other.dressing_quadrants_created;
    }
}

/// Pure-Rust centered AABB and radius-compensated visibility range for a spatial batch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BatchBounds {
    pub local_center: [f32; 3],
    pub half_extents: [f32; 3],
    pub bounding_radius_m: f32,
    pub effective_vis_range_end_m: f32,
}

/// Pure-Rust `MultiMesh` prewarm signature: `(material, use_colors, casts_shadow)`.
pub type MultiMeshPrewarmEntry = (Gd<Material>, bool, bool);

/// Returns `true` for tiny outdoor catalog clutter whose shadows are disabled and visibility
/// range is capped at [`TINY_CLUTTER_MAX_VIS_RANGE_M`].
#[inline]
pub fn is_tiny_clutter_slug(catalog_id: &str) -> bool {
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

/// Returns `true` for small/low street furniture and facade trim whose directional shadows can be
/// disabled with zero perceptible quality loss (preserving hero tree, stall, and building shadows).
#[inline]
pub fn is_no_shadow_clutter_slug(catalog_id: &str) -> bool {
    is_tiny_clutter_slug(catalog_id)
        || matches!(
            catalog_id,
            "tree_planter"
                | "park_bench"
                | "picnic_table"
                | "cafe_patio_umbrella"
                | "street_lamp"
                | "rooftop_hvac_unit"
                | "awning_striped_tan"
                | "awning_striped_coral"
                | "awning_striped_coral_side"
                | "awning_striped_blue"
                | "awning_striped_green"
                | "awning_striped_mint"
                | "awning_striped_red"
                | "timber_log"
                | "newsstand_kiosk"
                | "farm_hedgerow"
                | "fence_post"
                | "wooden_fence"
                | "rail_station_lantern"
                | "boulder_granite"
                | "hay_bale_block"
                | "hay_bale_block_small"
        )
}

/// Prefab filenames explicitly asserted by `godot/scripts/test_world_collisions.gd` — never free
/// their wrapper root nodes even if their visual leaf `MeshInstance3D` is replaced by a batch.
#[inline]
fn is_collision_test_protected_scene_path(scene_path: &str) -> bool {
    const PROTECTED_SUFFIXES: [&str; 8] = [
        "/camp_tent_blue.tscn",
        "/camp_tent_yellow.tscn",
        "/cafe_bistro_table.tscn",
        "/cafe_patio_umbrella.tscn",
        "/cafe_stool.tscn",
        "/market_stall.tscn",
        "/picnic_table.tscn",
        "/rail_station_canopy.tscn",
    ];
    PROTECTED_SUFFIXES
        .iter()
        .any(|suffix| scene_path.ends_with(suffix))
}

/// Compute quantized spatial cell coordinates `(cx, cz)` for `(x_m, z_m)` with cell width `cell_size_m`.
/// Returns `(0, 0)` when `cell_size_m <= 0.0` (single-cell mode for per-landmark batches).
#[inline]
pub fn spatial_cell_xz(x_m: f32, z_m: f32, cell_size_m: f32) -> (i32, i32) {
    if !cell_size_m.is_finite() || cell_size_m <= 0.0 || !x_m.is_finite() || !z_m.is_finite() {
        return (0, 0);
    }
    (
        (x_m / cell_size_m).floor() as i32,
        (z_m / cell_size_m).floor() as i32,
    )
}

/// Transform all 8 corners of a local AABB `(min, max)` by an affine `(basis_rows, origin)`
/// and return the enclosing axis-aligned `(out_min, out_max)` bounds.
pub fn transform_aabb_corners(
    min: [f32; 3],
    max: [f32; 3],
    basis_rows: [[f32; 3]; 3],
    origin: [f32; 3],
) -> ([f32; 3], [f32; 3]) {
    let mut out_min = [f32::INFINITY; 3];
    let mut out_max = [f32::NEG_INFINITY; 3];
    for ix in 0..2 {
        let lx = if ix == 0 { min[0] } else { max[0] };
        for iy in 0..2 {
            let ly = if iy == 0 { min[1] } else { max[1] };
            for iz in 0..2 {
                let lz = if iz == 0 { min[2] } else { max[2] };
                let wx = basis_rows[0][0] * lx
                    + basis_rows[0][1] * ly
                    + basis_rows[0][2] * lz
                    + origin[0];
                let wy = basis_rows[1][0] * lx
                    + basis_rows[1][1] * ly
                    + basis_rows[1][2] * lz
                    + origin[1];
                let wz = basis_rows[2][0] * lx
                    + basis_rows[2][1] * ly
                    + basis_rows[2][2] * lz
                    + origin[2];
                out_min[0] = out_min[0].min(wx);
                out_min[1] = out_min[1].min(wy);
                out_min[2] = out_min[2].min(wz);
                out_max[0] = out_max[0].max(wx);
                out_max[1] = out_max[1].max(wy);
                out_max[2] = out_max[2].max(wz);
            }
        }
    }
    (out_min, out_max)
}

/// Compute centered AABB bounds and bounding-radius-compensated `visibility_range_end` from
/// per-instance AABBs so edge instances never pop out earlier than their original `desired_vis_range_m`.
pub fn compute_batch_bounds(
    instance_aabbs: &[([f32; 3], [f32; 3])],
    desired_vis_range_m: f32,
) -> Option<BatchBounds> {
    if instance_aabbs.is_empty() {
        return None;
    }
    let mut min_pt = [f32::INFINITY; 3];
    let mut max_pt = [f32::NEG_INFINITY; 3];
    for &(imin, imax) in instance_aabbs {
        for k in 0..3 {
            if !imin[k].is_finite() || !imax[k].is_finite() {
                return None;
            }
            min_pt[k] = min_pt[k].min(imin[k]);
            max_pt[k] = max_pt[k].max(imax[k]);
        }
    }
    let local_center = [
        (min_pt[0] + max_pt[0]) * 0.5,
        (min_pt[1] + max_pt[1]) * 0.5,
        (min_pt[2] + max_pt[2]) * 0.5,
    ];
    let half_extents = [
        ((max_pt[0] - min_pt[0]) * 0.5).max(0.05),
        ((max_pt[1] - min_pt[1]) * 0.5).max(0.05),
        ((max_pt[2] - min_pt[2]) * 0.5).max(0.05),
    ];
    let mut max_r_sq = 0.0_f32;
    for &(imin, imax) in instance_aabbs {
        let dx = (local_center[0] - imin[0])
            .abs()
            .max((imax[0] - local_center[0]).abs());
        let dy = (local_center[1] - imin[1])
            .abs()
            .max((imax[1] - local_center[1]).abs());
        let dz = (local_center[2] - imin[2])
            .abs()
            .max((imax[2] - local_center[2]).abs());
        max_r_sq = max_r_sq.max(dx * dx + dy * dy + dz * dz);
    }
    let bounding_radius_m = max_r_sq.sqrt();
    let effective_vis_range_end_m = if desired_vis_range_m.is_finite() && desired_vis_range_m > 0.0
    {
        desired_vis_range_m + bounding_radius_m
    } else {
        0.0
    };
    Some(BatchBounds {
        local_center,
        half_extents,
        bounding_radius_m,
        effective_vis_range_end_m,
    })
}

/// Pure-Rust vertex accumulator for merging static surfaces sharing a material and attribute layout,
/// including full `ArrayType::TANGENT` (`[tx, ty, tz, sign]`) support for normal-mapped PBR assets.
#[derive(Default)]
pub struct MergedSurfaceBuf {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    /// Flat `4 * positions.len()` Godot tangent floats `[tx, ty, tz, sign]` when `has_tangents`.
    pub tangents: Vec<f32>,
    pub uvs: Vec<[f32; 2]>,
    pub colors: Vec<[f32; 4]>,
    pub indices: Vec<i32>,
    pub has_normals: bool,
    pub has_tangents: bool,
    pub has_uvs: bool,
    pub has_colors: bool,
}

impl MergedSurfaceBuf {
    /// Append transformed vertices and triangle indices into `self`, using `normal_basis_rows`
    /// (inverse-transpose of `basis_rows`) for normals, `basis_rows` for tangent `xyz` (flipping
    /// bitangent sign `w` on negative determinant), and reversing triangle winding when
    /// `flip_winding` is true.
    #[allow(clippy::too_many_arguments)]
    pub fn push_transformed(
        &mut self,
        positions: &[[f32; 3]],
        normals: Option<&[[f32; 3]]>,
        tangents: Option<&[f32]>,
        uvs: Option<&[[f32; 2]]>,
        colors: Option<&[[f32; 4]]>,
        indices: &[i32],
        basis_rows: [[f32; 3]; 3],
        normal_basis_rows: [[f32; 3]; 3],
        origin: [f32; 3],
        flip_winding: bool,
    ) -> bool {
        if positions.is_empty() || indices.is_empty() || !indices.len().is_multiple_of(3) {
            return false;
        }
        let n_verts = positions.len();
        if let Some(t) = tangents
            && t.len() != n_verts * 4
        {
            return false;
        }
        let base_idx = self.positions.len() as i32;
        if self.positions.is_empty() {
            self.has_normals = normals.is_some();
            self.has_tangents = tangents.is_some();
            self.has_uvs = uvs.is_some();
            self.has_colors = colors.is_some();
        } else if self.has_normals != normals.is_some()
            || self.has_tangents != tangents.is_some()
            || self.has_uvs != uvs.is_some()
            || self.has_colors != colors.is_some()
        {
            return false;
        }

        self.positions.reserve(n_verts);
        for p in positions {
            let wx = basis_rows[0][0] * p[0]
                + basis_rows[0][1] * p[1]
                + basis_rows[0][2] * p[2]
                + origin[0];
            let wy = basis_rows[1][0] * p[0]
                + basis_rows[1][1] * p[1]
                + basis_rows[1][2] * p[2]
                + origin[1];
            let wz = basis_rows[2][0] * p[0]
                + basis_rows[2][1] * p[1]
                + basis_rows[2][2] * p[2]
                + origin[2];
            self.positions.push([wx, wy, wz]);
        }

        if let Some(norms) = normals {
            self.normals.reserve(n_verts);
            for n in norms {
                let nx = normal_basis_rows[0][0] * n[0]
                    + normal_basis_rows[0][1] * n[1]
                    + normal_basis_rows[0][2] * n[2];
                let ny = normal_basis_rows[1][0] * n[0]
                    + normal_basis_rows[1][1] * n[1]
                    + normal_basis_rows[1][2] * n[2];
                let nz = normal_basis_rows[2][0] * n[0]
                    + normal_basis_rows[2][1] * n[1]
                    + normal_basis_rows[2][2] * n[2];
                let len_sq = nx * nx + ny * ny + nz * nz;
                if len_sq > 1.0e-12 && len_sq.is_finite() {
                    let inv = len_sq.sqrt().recip();
                    self.normals.push([nx * inv, ny * inv, nz * inv]);
                } else {
                    self.normals.push([0.0, 1.0, 0.0]);
                }
            }
        }

        if let Some(tangs) = tangents {
            self.tangents.reserve(n_verts * 4);
            let sign_mul = if flip_winding { -1.0_f32 } else { 1.0_f32 };
            for t in tangs.as_chunks::<4>().0 {
                let tx = basis_rows[0][0] * t[0] + basis_rows[0][1] * t[1] + basis_rows[0][2] * t[2];
                let ty = basis_rows[1][0] * t[0] + basis_rows[1][1] * t[1] + basis_rows[1][2] * t[2];
                let tz = basis_rows[2][0] * t[0] + basis_rows[2][1] * t[1] + basis_rows[2][2] * t[2];
                let len_sq = tx * tx + ty * ty + tz * tz;
                let w = if t[3].is_finite() && t[3] != 0.0 {
                    t[3].signum() * sign_mul
                } else {
                    sign_mul
                };
                if len_sq > 1.0e-12 && len_sq.is_finite() {
                    let inv = len_sq.sqrt().recip();
                    self.tangents
                        .extend_from_slice(&[tx * inv, ty * inv, tz * inv, w]);
                } else {
                    self.tangents.extend_from_slice(&[1.0, 0.0, 0.0, w]);
                }
            }
        }

        if let Some(uv_slice) = uvs {
            self.uvs.extend_from_slice(uv_slice);
        }
        if let Some(col_slice) = colors {
            self.colors.extend_from_slice(col_slice);
        }

        self.indices.reserve(indices.len());
        for tri in indices.as_chunks::<3>().0 {
            let i0 = base_idx + tri[0];
            let i1 = base_idx + tri[1];
            let i2 = base_idx + tri[2];
            if flip_winding {
                self.indices.extend_from_slice(&[i0, i2, i1]);
            } else {
                self.indices.extend_from_slice(&[i0, i1, i2]);
            }
        }
        true
    }

    /// Shift all accumulated positions by `-center`.
    pub fn shift_positions(&mut self, center: [f32; 3]) {
        for p in &mut self.positions {
            p[0] -= center[0];
            p[1] -= center[1];
            p[2] -= center[2];
        }
    }
}

#[inline]
fn basis_to_rows(b: Basis) -> [[f32; 3]; 3] {
    [
        [b.rows[0].x, b.rows[0].y, b.rows[0].z],
        [b.rows[1].x, b.rows[1].y, b.rows[1].z],
        [b.rows[2].x, b.rows[2].y, b.rows[2].z],
    ]
}

#[inline]
fn transform_is_finite(xf: Transform3D) -> bool {
    xf.origin.is_finite()
        && xf.basis.rows[0].is_finite()
        && xf.basis.rows[1].is_finite()
        && xf.basis.rows[2].is_finite()
}

#[inline]
fn push_xform_to_mm_buffer(buf: &mut Vec<f32>, xf: Transform3D) {
    let r0 = xf.basis.rows[0];
    let r1 = xf.basis.rows[1];
    let r2 = xf.basis.rows[2];
    let o = xf.origin;
    buf.extend_from_slice(&[
        r0.x, r0.y, r0.z, o.x, r1.x, r1.y, r1.z, o.y, r2.x, r2.y, r2.z, o.z,
    ]);
}

#[inline]
fn mesh_has_surface_overrides(mi: &Gd<MeshInstance3D>) -> bool {
    let count = mi.get_surface_override_material_count();
    for s in 0..count {
        if mi.get_surface_override_material(s).is_some() {
            return true;
        }
    }
    false
}

#[inline]
fn array_mesh_total_vertices(mesh: &Gd<ArrayMesh>) -> usize {
    let mut total = 0usize;
    let sc = mesh.get_surface_count();
    for s in 0..sc {
        total += mesh.surface_get_array_len(s).max(0) as usize;
    }
    total
}

/// Apply canonical shadow-disable and tiny-clutter visibility range rules across catalog instances
/// in `root` (skipping `ChaosProps`, `InteriorMount`, `ElevatorRuntime`, and dynamic physics bodies).
pub fn apply_clutter_shadow_policy(root: &Gd<Node>) {
    apply_clutter_policy_recursive(root, false, false);
}

fn apply_clutter_policy_recursive(node: &Gd<Node>, force_no_shadow: bool, force_tiny_vis: bool) {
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

    let mut no_shadow = force_no_shadow;
    let mut tiny_vis = force_tiny_vis;
    if node.has_meta("catalog_id")
        && let Ok(slug_g) = node.get_meta("catalog_id").try_to::<GString>()
    {
        let slug = slug_g.to_string();
        if is_no_shadow_clutter_slug(&slug) {
            no_shadow = true;
        }
        if is_tiny_clutter_slug(&slug) {
            tiny_vis = true;
        }
    }

    if (no_shadow || tiny_vis)
        && let Ok(mut mi) = node.clone().try_cast::<MeshInstance3D>()
    {
        if no_shadow {
            mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
        }
        if tiny_vis {
            let cur_vis = mi.get_visibility_range_end();
            if cur_vis <= 0.0 || cur_vis > TINY_CLUTTER_MAX_VIS_RANGE_M {
                mi.set_visibility_range_end(TINY_CLUTTER_MAX_VIS_RANGE_M);
            }
        }
    }

    let count = node.get_child_count();
    for i in 0..count {
        if let Some(child) = node.get_child(i) {
            apply_clutter_policy_recursive(&child, no_shadow, tiny_vis);
        }
    }
}

struct MultiMeshCandidate {
    mi: Gd<MeshInstance3D>,
    parent: Option<Gd<Node>>,
    rel_xform: Transform3D,
    aabb_min: [f32; 3],
    aabb_max: [f32; 3],
    vis_end_m: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct MultiMeshGroupKey {
    cell_x: i32,
    cell_z: i32,
    mesh_rid: Rid,
    mat_override_rid: Option<Rid>,
    shadow_ord: i32,
    vis_tier: VisTier,
}

struct MultiMeshGroup {
    mesh: Gd<ArrayMesh>,
    mesh_verts: usize,
    uses_shader_material: bool,
    mat_override: Option<Gd<Material>>,
    shadow: ShadowCastingSetting,
    items: Vec<MultiMeshCandidate>,
}

/// Batch dense high-poly repeated static `MeshInstance3D` nodes (`items >= min_instances` and
/// `mesh_verts * items >= min_total_verts`) beneath `container` into spatial-chunked
/// `MultiMeshInstance3D` nodes so heavy repeated foliage stays GPU-instanced with minimal VRAM,
/// while lighter/varied clutter falls through to [`merge_static_meshes_in_container`] to collapse
/// across shared materials into minimal draw calls.
#[allow(clippy::too_many_arguments)]
pub fn batch_repeated_meshes_in_container(
    container: &mut Gd<Node3D>,
    cell_size_override_m: Option<f32>,
    excluded_names: &HashSet<&str>,
    allow_free_pure_visual_wrappers: bool,
    min_instances: usize,
    min_total_verts: usize,
) -> BatchSummary {
    let mut groups: HashMap<MultiMeshGroupKey, MultiMeshGroup> = HashMap::new();
    let container_node: Gd<Node> = container.clone().upcast();

    let count = container_node.get_child_count();
    for i in 0..count {
        if let Some(child) = container_node.get_child(i) {
            collect_mm_candidates(
                &child,
                Transform3D::IDENTITY,
                cell_size_override_m,
                excluded_names,
                &mut groups,
            );
        }
    }

    let mut summary = BatchSummary::default();
    let mut freed_parents_check: Vec<Gd<Node>> = Vec::new();
    let mut freed_mi_ids: HashSet<i64> = HashSet::new();
    let mut batch_idx = 0usize;

    for (key, group) in groups {
        let qualifies = if group.uses_shader_material {
            group.items.len() >= 2
        } else {
            group.items.len() >= min_instances.max(2)
                && group.mesh_verts.saturating_mul(group.items.len()) >= min_total_verts
        };
        if !qualifies {
            continue;
        }
        let mut aabbs = Vec::with_capacity(group.items.len());
        let mut max_vis = 0.0_f32;
        let mut has_infinite_vis = false;
        for item in &group.items {
            aabbs.push((item.aabb_min, item.aabb_max));
            if item.vis_end_m <= 0.0 {
                has_infinite_vis = true;
            } else {
                max_vis = max_vis.max(item.vis_end_m);
            }
        }
        let desired_vis = if has_infinite_vis { 0.0 } else { max_vis };
        let Some(bounds) = compute_batch_bounds(&aabbs, desired_vis) else {
            continue;
        };

        let center_v = Vector3::new(
            bounds.local_center[0],
            bounds.local_center[1],
            bounds.local_center[2],
        );
        let mut buffer = Vec::<f32>::with_capacity(group.items.len() * 12);
        for item in &group.items {
            let mut local_xf = item.rel_xform;
            local_xf.origin -= center_v;
            push_xform_to_mm_buffer(&mut buffer, local_xf);
        }

        let mut mm = MultiMesh::new_gd();
        mm.set_transform_format(TransformFormat::TRANSFORM_3D);
        mm.set_mesh(&group.mesh);
        mm.set_instance_count(group.items.len() as i32);
        mm.set_buffer(&PackedFloat32Array::from(buffer.as_slice()));
        let half = Vector3::new(
            bounds.half_extents[0],
            bounds.half_extents[1],
            bounds.half_extents[2],
        );
        mm.set_custom_aabb(Aabb::new(-half, half * 2.0));

        let mut mmi = MultiMeshInstance3D::new_alloc();
        mmi.set_name(&format!(
            "BatchMM_{:03}_{}_{}",
            batch_idx, key.cell_x, key.cell_z
        ));
        batch_idx += 1;
        mmi.set_position(center_v);
        mmi.set_multimesh(&mm);
        mmi.set_cast_shadows_setting(group.shadow);
        if let Some(mat) = group.mat_override.as_ref() {
            mmi.set_material_override(mat);
        }
        if bounds.effective_vis_range_end_m > 0.0 {
            mmi.set_visibility_range_end(bounds.effective_vis_range_end_m);
        }
        container.add_child(&mmi);
        summary.multimesh_nodes_created += 1;

        for mut item in group.items {
            if item.mi.get_child_count() == 0 {
                freed_mi_ids.insert(item.mi.instance_id().to_i64());
                item.mi.queue_free();
                if allow_free_pure_visual_wrappers
                    && let Some(parent) = item.parent
                {
                    freed_parents_check.push(parent);
                }
            } else {
                item.mi.set_visible(false);
                item.mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
            }
            summary.source_meshes_replaced += 1;
        }
    }

    if allow_free_pure_visual_wrappers && !freed_parents_check.is_empty() {
        free_empty_visual_wrappers(freed_parents_check, &freed_mi_ids, &mut summary);
    }

    summary
}

fn free_empty_visual_wrappers(
    candidates: Vec<Gd<Node>>,
    freed_child_ids: &HashSet<i64>,
    summary: &mut BatchSummary,
) {
    let mut seen_parents: HashSet<i64> = HashSet::new();
    for mut parent in candidates {
        let pid = parent.instance_id().to_i64();
        if !seen_parents.insert(pid) || !parent.is_instance_valid() || parent.is_queued_for_deletion()
        {
            continue;
        }
        if can_free_pure_visual_wrapper(&parent, freed_child_ids) {
            parent.queue_free();
            summary.wrapper_nodes_freed += 1;
        }
    }
}

fn can_free_pure_visual_wrapper(node: &Gd<Node>, freed_child_ids: &HashSet<i64>) -> bool {
    if !node.has_meta("catalog_id") || node.has_meta("floor_scene_paths") {
        return false;
    }
    if node.clone().try_cast::<CollisionObject3D>().is_ok()
        || node.clone().try_cast::<Light3D>().is_ok()
        || node.clone().try_cast::<ReflectionProbe>().is_ok()
    {
        return false;
    }
    let scene_path = node.get_scene_file_path().to_string();
    if is_collision_test_protected_scene_path(&scene_path) {
        return false;
    }
    let count = node.get_child_count();
    if count <= 0 {
        return false;
    }
    for i in 0..count {
        let Some(child) = node.get_child(i) else {
            return false;
        };
        if !freed_child_ids.contains(&child.instance_id().to_i64()) {
            return false;
        }
    }
    true
}

fn collect_mm_candidates(
    node: &Gd<Node>,
    parent_xform: Transform3D,
    cell_size_override_m: Option<f32>,
    excluded_names: &HashSet<&str>,
    groups: &mut HashMap<MultiMeshGroupKey, MultiMeshGroup>,
) {
    let name = node.get_name().to_string();
    if matches!(
        name.as_str(),
        "ChaosProps" | "InteriorMount" | "ElevatorRuntime" | "HoardDen" | "FrostedShutters"
    ) || name.starts_with("BatchMM_")
        || name.starts_with("MergedMesh_")
        || excluded_names.contains(name.as_str())
    {
        return;
    }
    if node.clone().try_cast::<RigidBody3D>().is_ok()
        || node.clone().try_cast::<AnimatableBody3D>().is_ok()
        || node.clone().try_cast::<CharacterBody3D>().is_ok()
    {
        return;
    }

    let cur_xform = if let Ok(n3d) = node.clone().try_cast::<Node3D>() {
        if !n3d.is_visible() {
            return;
        }
        parent_xform * n3d.get_transform()
    } else {
        parent_xform
    };

    if let Ok(mi) = node.clone().try_cast::<MeshInstance3D>()
        && !mi.is_queued_for_deletion()
        && transform_is_finite(cur_xform)
        && mi.get_visibility_range_begin() <= 0.0
        && mi.get_transparency() <= 0.001
        && mi.get_layer_mask() == 1
        && mi.get_material_overlay().is_none()
        && !mesh_has_surface_overrides(&mi)
        && let Some(raw_mesh) = mi.get_mesh()
        && let Ok(array_mesh) = raw_mesh.try_cast::<ArrayMesh>()
        && array_mesh.get_surface_count() > 0
    {
        let local_aabb = array_mesh.get_aabb();
        let lmin = [
            local_aabb.position.x,
            local_aabb.position.y,
            local_aabb.position.z,
        ];
        let lmax = [
            local_aabb.position.x + local_aabb.size.x,
            local_aabb.position.y + local_aabb.size.y,
            local_aabb.position.z + local_aabb.size.z,
        ];
        let (aabb_min, aabb_max) = transform_aabb_corners(
            lmin,
            lmax,
            basis_to_rows(cur_xform.basis),
            [cur_xform.origin.x, cur_xform.origin.y, cur_xform.origin.z],
        );
        let vis_end_m = mi.get_visibility_range_end();
        let vis_tier = VisTier::from_vis_end_m(vis_end_m);
        let cell_size = cell_size_override_m.unwrap_or_else(|| vis_tier.default_cell_size_m());
        let cx_mid = (aabb_min[0] + aabb_max[0]) * 0.5;
        let cz_mid = (aabb_min[2] + aabb_max[2]) * 0.5;
        let (cell_x, cell_z) = spatial_cell_xz(cx_mid, cz_mid, cell_size);
        let mat_override = mi.get_material_override();
        let shadow = mi.get_cast_shadows_setting();
        let key = MultiMeshGroupKey {
            cell_x,
            cell_z,
            mesh_rid: array_mesh.get_rid(),
            mat_override_rid: mat_override.as_ref().map(|m| m.get_rid()),
            shadow_ord: shadow.ord(),
            vis_tier,
        };
        let group = groups.entry(key).or_insert_with(|| {
            let mesh_verts = array_mesh_total_vertices(&array_mesh);
            let uses_shader_material = array_mesh_uses_shader_material(&array_mesh, &mat_override);
            MultiMeshGroup {
                mesh: array_mesh,
                mesh_verts,
                uses_shader_material,
                mat_override,
                shadow,
                items: Vec::new(),
            }
        });
        group.items.push(MultiMeshCandidate {
            parent: mi.get_parent(),
            mi,
            rel_xform: cur_xform,
            aabb_min,
            aabb_max,
            vis_end_m,
        });
    }

    let count = node.get_child_count();
    for i in 0..count {
        if let Some(child) = node.get_child(i) {
            collect_mm_candidates(
                &child,
                cur_xform,
                cell_size_override_m,
                excluded_names,
                groups,
            );
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct MergeNodeKey {
    cell_x: i32,
    cell_z: i32,
    shadow_ord: i32,
    vis_tier: VisTier,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct MergeSurfaceKey {
    mat_rid: Option<Rid>,
    has_normals: bool,
    has_tangents: bool,
    has_uvs: bool,
    has_colors: bool,
}

struct MergeSurfaceBucket {
    material: Option<Gd<Material>>,
    buf: MergedSurfaceBuf,
}

struct MergeNodeBucket {
    shadow: ShadowCastingSetting,
    source_mis: Vec<(Gd<MeshInstance3D>, Option<Gd<Node>>)>,
    aabbs: Vec<([f32; 3], [f32; 3])>,
    max_vis_m: f32,
    has_infinite_vis: bool,
    surfaces: HashMap<MergeSurfaceKey, MergeSurfaceBucket>,
}

enum MergeSourceMesh {
    Array(Gd<ArrayMesh>),
    Primitive(Gd<PrimitiveMesh>),
}

struct MergeCandidate {
    mi: Gd<MeshInstance3D>,
    parent: Option<Gd<Node>>,
    mesh: MergeSourceMesh,
    rel_xform: Transform3D,
    aabb_min: [f32; 3],
    aabb_max: [f32; 3],
    vis_end_m: f32,
    vis_tier: VisTier,
    shadow: ShadowCastingSetting,
    mat_override: Option<Gd<Material>>,
}

/// Merge static `MeshInstance3D` geometry beneath `container` by spatial cell, shadow setting,
/// coarse visibility tier, and surface material into compact recentered `ArrayMesh` nodes (with
/// full `ArrayType::TANGENT` transform support), leaving all `StaticBody3D`/`CollisionShape3D`
/// and `MultiMeshInstance3D` siblings untouched.
pub fn merge_static_meshes_in_container(
    container: &mut Gd<Node3D>,
    cell_size_override_m: Option<f32>,
    excluded_names: &HashSet<&str>,
    allow_free_pure_visual_wrappers: bool,
    min_group_sources: usize,
) -> BatchSummary {
    let mut candidates = Vec::new();
    let container_node: Gd<Node> = container.clone().upcast();
    let count = container_node.get_child_count();
    for i in 0..count {
        if let Some(child) = container_node.get_child(i) {
            collect_merge_candidates(
                &child,
                Transform3D::IDENTITY,
                excluded_names,
                &mut candidates,
            );
        }
    }

    let mut buckets: HashMap<MergeNodeKey, Vec<MergeCandidate>> = HashMap::new();
    for cand in candidates {
        let cell_size =
            cell_size_override_m.unwrap_or_else(|| cand.vis_tier.default_cell_size_m());
        let cx_mid = (cand.aabb_min[0] + cand.aabb_max[0]) * 0.5;
        let cz_mid = (cand.aabb_min[2] + cand.aabb_max[2]) * 0.5;
        let (cell_x, cell_z) = spatial_cell_xz(cx_mid, cz_mid, cell_size);
        let key = MergeNodeKey {
            cell_x,
            cell_z,
            shadow_ord: cand.shadow.ord(),
            vis_tier: cand.vis_tier,
        };
        buckets.entry(key).or_default().push(cand);
    }

    let mut summary = BatchSummary::default();
    let mut freed_parents_check: Vec<Gd<Node>> = Vec::new();
    let mut freed_mi_ids: HashSet<i64> = HashSet::new();
    let mut merged_idx = 0usize;

    for (key, cands) in buckets {
        if cands.len() < min_group_sources.max(2) {
            continue;
        }
        let mut node_bucket = MergeNodeBucket {
            shadow: cands[0].shadow,
            source_mis: Vec::with_capacity(cands.len()),
            aabbs: Vec::with_capacity(cands.len()),
            max_vis_m: 0.0,
            has_infinite_vis: false,
            surfaces: HashMap::new(),
        };

        for cand in cands {
            if !append_candidate_to_bucket(&cand, &mut node_bucket) {
                continue;
            }
            if cand.vis_end_m <= 0.0 {
                node_bucket.has_infinite_vis = true;
            } else {
                node_bucket.max_vis_m = node_bucket.max_vis_m.max(cand.vis_end_m);
            }
            node_bucket.aabbs.push((cand.aabb_min, cand.aabb_max));
            node_bucket.source_mis.push((cand.mi, cand.parent));
        }

        if node_bucket.source_mis.len() < min_group_sources.max(2) || node_bucket.surfaces.is_empty()
        {
            continue;
        }
        let desired_vis = if node_bucket.has_infinite_vis {
            0.0
        } else {
            node_bucket.max_vis_m
        };
        let Some(bounds) = compute_batch_bounds(&node_bucket.aabbs, desired_vis) else {
            continue;
        };

        let mut merged_mesh = ArrayMesh::new_gd();
        let mut surface_idx = 0i32;
        for (_, mut surf) in node_bucket.surfaces {
            if surf.buf.positions.is_empty() || surf.buf.indices.is_empty() {
                continue;
            }
            surf.buf.shift_positions(bounds.local_center);
            let mut arr = VarArray::new();
            arr.resize(ArrayType::MAX.ord() as usize, &Variant::nil());

            let verts: PackedVector3Array = surf
                .buf
                .positions
                .iter()
                .map(|p| Vector3::new(p[0], p[1], p[2]))
                .collect();
            arr.set(ArrayType::VERTEX.ord() as usize, &verts.to_variant());

            if surf.buf.has_normals {
                let norms: PackedVector3Array = surf
                    .buf
                    .normals
                    .iter()
                    .map(|n| Vector3::new(n[0], n[1], n[2]))
                    .collect();
                arr.set(ArrayType::NORMAL.ord() as usize, &norms.to_variant());
            }
            if surf.buf.has_tangents {
                let tangs = PackedFloat32Array::from(surf.buf.tangents.as_slice());
                arr.set(ArrayType::TANGENT.ord() as usize, &tangs.to_variant());
            }
            if surf.buf.has_uvs {
                let uvs: PackedVector2Array = surf
                    .buf
                    .uvs
                    .iter()
                    .map(|u| Vector2::new(u[0], u[1]))
                    .collect();
                arr.set(ArrayType::TEX_UV.ord() as usize, &uvs.to_variant());
            }
            if surf.buf.has_colors {
                let cols: PackedColorArray = surf
                    .buf
                    .colors
                    .iter()
                    .map(|c| Color::from_rgba(c[0], c[1], c[2], c[3]))
                    .collect();
                arr.set(ArrayType::COLOR.ord() as usize, &cols.to_variant());
            }
            let idxs: PackedInt32Array = surf.buf.indices.iter().copied().collect();
            arr.set(ArrayType::INDEX.ord() as usize, &idxs.to_variant());

            merged_mesh.add_surface_from_arrays(PrimitiveType::TRIANGLES, &arr);
            if let Some(mat) = surf.material.as_ref() {
                merged_mesh.surface_set_material(surface_idx, mat);
            }
            surface_idx += 1;
        }

        if surface_idx == 0 {
            continue;
        }

        let mut mi_out = MeshInstance3D::new_alloc();
        mi_out.set_name(&format!(
            "MergedMesh_{:03}_{}_{}",
            merged_idx, key.cell_x, key.cell_z
        ));
        merged_idx += 1;
        mi_out.set_position(Vector3::new(
            bounds.local_center[0],
            bounds.local_center[1],
            bounds.local_center[2],
        ));
        mi_out.set_mesh(&merged_mesh);
        mi_out.set_cast_shadows_setting(node_bucket.shadow);
        if bounds.effective_vis_range_end_m > 0.0 {
            mi_out.set_visibility_range_end(bounds.effective_vis_range_end_m);
        }
        container.add_child(&mi_out);
        summary.merged_mesh_nodes_created += 1;

        for (mut src, parent) in node_bucket.source_mis {
            if src.get_child_count() == 0 {
                freed_mi_ids.insert(src.instance_id().to_i64());
                src.queue_free();
                if allow_free_pure_visual_wrappers
                    && let Some(p) = parent
                {
                    freed_parents_check.push(p);
                }
            } else {
                src.set_visible(false);
                src.set_cast_shadows_setting(ShadowCastingSetting::OFF);
            }
            summary.source_meshes_replaced += 1;
        }
    }

    if allow_free_pure_visual_wrappers && !freed_parents_check.is_empty() {
        free_empty_visual_wrappers(freed_parents_check, &freed_mi_ids, &mut summary);
    }

    summary
}

#[inline]
fn material_is_shader_material(mat: &Option<Gd<Material>>) -> bool {
    mat.as_ref()
        .is_some_and(|m| m.clone().try_cast::<ShaderMaterial>().is_ok())
}

fn array_mesh_uses_shader_material(
    mesh: &Gd<ArrayMesh>,
    mat_override: &Option<Gd<Material>>,
) -> bool {
    if material_is_shader_material(mat_override) {
        return true;
    }
    for s in 0..mesh.get_surface_count() {
        if material_is_shader_material(&mesh.surface_get_material(s)) {
            return true;
        }
    }
    false
}

fn is_surface_mergeable(arr: &VarArray) -> bool {
    let max_idx = ArrayType::MAX.ord() as usize;
    if arr.len() < max_idx {
        return false;
    }
    // Tangents are fully transformed & merged; only skip lightmapped/skinned/custom-shader streams.
    for forbidden in [
        ArrayType::TEX_UV2,
        ArrayType::BONES,
        ArrayType::WEIGHTS,
        ArrayType::CUSTOM0,
    ] {
        let idx = forbidden.ord() as usize;
        if idx < arr.len() && !arr.at(idx).is_nil() {
            return false;
        }
    }
    true
}

fn collect_merge_candidates(
    node: &Gd<Node>,
    parent_xform: Transform3D,
    excluded_names: &HashSet<&str>,
    out: &mut Vec<MergeCandidate>,
) {
    let name = node.get_name().to_string();
    if matches!(
        name.as_str(),
        "ChaosProps"
            | "InteriorMount"
            | "ElevatorRuntime"
            | "HoardDen"
            | "FrostedShutters"
            | "PoolWater"
            | "FountainWater"
            | "MainTankWater"
    ) || name.starts_with("BatchMM_")
        || name.starts_with("MergedMesh_")
        || excluded_names.contains(name.as_str())
    {
        return;
    }
    if node.clone().try_cast::<RigidBody3D>().is_ok()
        || node.clone().try_cast::<AnimatableBody3D>().is_ok()
        || node.clone().try_cast::<CharacterBody3D>().is_ok()
    {
        return;
    }
    let cur_xform = if let Ok(n3d) = node.clone().try_cast::<Node3D>() {
        if !n3d.is_visible() {
            return;
        }
        parent_xform * n3d.get_transform()
    } else {
        parent_xform
    };

    if let Ok(mi) = node.clone().try_cast::<MeshInstance3D>()
        && !mi.is_queued_for_deletion()
        && transform_is_finite(cur_xform)
        && mi.get_visibility_range_begin() <= 0.0
        && mi.get_transparency() <= 0.001
        && mi.get_layer_mask() == 1
        && mi.get_material_overlay().is_none()
        && let Some(raw_mesh) = mi.get_mesh()
    {
        let mat_override = mi.get_material_override();
        // Custom ShaderMaterials (foliage, water, waterfall) rely on per-instance local origin /
        // MODEL_MATRIX[3]; keep them GPU-instanced via MultiMesh or unmerged rather than static-merging.
        if !material_is_shader_material(&mat_override)
            && let Some((source_mesh, local_aabb)) =
                resolve_merge_source_mesh(&mi, &raw_mesh, &mat_override)
        {
            let lmin = [
                local_aabb.position.x,
                local_aabb.position.y,
                local_aabb.position.z,
            ];
            let lmax = [
                local_aabb.position.x + local_aabb.size.x,
                local_aabb.position.y + local_aabb.size.y,
                local_aabb.position.z + local_aabb.size.z,
            ];
            let (aabb_min, aabb_max) = transform_aabb_corners(
                lmin,
                lmax,
                basis_to_rows(cur_xform.basis),
                [cur_xform.origin.x, cur_xform.origin.y, cur_xform.origin.z],
            );
            let vis_end_m = mi.get_visibility_range_end();
            let vis_tier = VisTier::from_vis_end_m(vis_end_m);
            let shadow = mi.get_cast_shadows_setting();
            out.push(MergeCandidate {
                parent: mi.get_parent(),
                mi,
                mesh: source_mesh,
                rel_xform: cur_xform,
                aabb_min,
                aabb_max,
                vis_end_m,
                vis_tier,
                shadow,
                mat_override,
            });
        }
    }

    let count = node.get_child_count();
    for i in 0..count {
        if let Some(child) = node.get_child(i) {
            collect_merge_candidates(&child, cur_xform, excluded_names, out);
        }
    }
}

fn is_triangle_primitive_mesh(pm: &Gd<PrimitiveMesh>) -> bool {
    matches!(
        pm.get_class().to_string().as_str(),
        "BoxMesh"
            | "CylinderMesh"
            | "SphereMesh"
            | "CapsuleMesh"
            | "PrismMesh"
            | "PlaneMesh"
            | "QuadMesh"
            | "TorusMesh"
    )
}

fn resolve_merge_source_mesh(
    mi: &Gd<MeshInstance3D>,
    raw_mesh: &Gd<Mesh>,
    mat_override: &Option<Gd<Material>>,
) -> Option<(MergeSourceMesh, Aabb)> {
    if let Ok(mesh) = raw_mesh.clone().try_cast::<ArrayMesh>() {
        let surf_count = mesh.get_surface_count();
        if surf_count <= 0 {
            return None;
        }
        for s in 0..surf_count {
            if mesh.surface_get_primitive_type(s) != PrimitiveType::TRIANGLES {
                return None;
            }
            let effective_mat = mat_override
                .clone()
                .or_else(|| mi.get_surface_override_material(s))
                .or_else(|| mesh.surface_get_material(s));
            if material_is_shader_material(&effective_mat) {
                return None;
            }
            let arr = mesh.surface_get_arrays(s);
            if !is_surface_mergeable(&arr) {
                return None;
            }
        }
        let aabb = mesh.get_aabb();
        return Some((MergeSourceMesh::Array(mesh), aabb));
    }

    if let Ok(pm) = raw_mesh.clone().try_cast::<PrimitiveMesh>() {
        if !is_triangle_primitive_mesh(&pm) {
            return None;
        }
        let effective_mat = mat_override
            .clone()
            .or_else(|| mi.get_surface_override_material(0))
            .or_else(|| pm.get_material());
        if material_is_shader_material(&effective_mat) {
            return None;
        }
        let arr = pm.get_mesh_arrays();
        if !is_surface_mergeable(&arr) {
            return None;
        }
        let has_verts = arr
            .at(ArrayType::VERTEX.ord() as usize)
            .try_to::<PackedVector3Array>()
            .is_ok_and(|v| !v.is_empty());
        if !has_verts {
            return None;
        }
        let aabb = pm.get_aabb();
        return Some((MergeSourceMesh::Primitive(pm), aabb));
    }

    None
}

struct ExtractedSurface {
    material: Option<Gd<Material>>,
    positions: Vec<[f32; 3]>,
    normals: Option<Vec<[f32; 3]>>,
    tangents: Option<Vec<f32>>,
    uvs: Option<Vec<[f32; 2]>>,
    colors: Option<Vec<[f32; 4]>>,
    indices: Vec<i32>,
}

fn extract_surface_arrays(
    arr: &VarArray,
    material: Option<Gd<Material>>,
) -> Option<Option<ExtractedSurface>> {
    let Ok(v_packed) = arr
        .at(ArrayType::VERTEX.ord() as usize)
        .try_to::<PackedVector3Array>()
    else {
        return None;
    };
    let n_verts = v_packed.len();
    if n_verts == 0 {
        return Some(None);
    }
    let positions: Vec<[f32; 3]> = v_packed
        .as_slice()
        .iter()
        .map(|v| [v.x, v.y, v.z])
        .collect();

    let normals: Option<Vec<[f32; 3]>> = {
        let var = arr.at(ArrayType::NORMAL.ord() as usize);
        if var.is_nil() {
            None
        } else if let Ok(p) = var.try_to::<PackedVector3Array>()
            && p.len() == n_verts
        {
            Some(p.as_slice().iter().map(|v| [v.x, v.y, v.z]).collect())
        } else {
            return None;
        }
    };
    let tangents: Option<Vec<f32>> = {
        let var = arr.at(ArrayType::TANGENT.ord() as usize);
        if var.is_nil() {
            None
        } else if let Ok(p) = var.try_to::<PackedFloat32Array>()
            && p.len() == n_verts * 4
        {
            Some(p.as_slice().to_vec())
        } else {
            return None;
        }
    };
    let uvs: Option<Vec<[f32; 2]>> = {
        let var = arr.at(ArrayType::TEX_UV.ord() as usize);
        if var.is_nil() {
            None
        } else if let Ok(p) = var.try_to::<PackedVector2Array>()
            && p.len() == n_verts
        {
            Some(p.as_slice().iter().map(|v| [v.x, v.y]).collect())
        } else {
            return None;
        }
    };
    let colors: Option<Vec<[f32; 4]>> = {
        let var = arr.at(ArrayType::COLOR.ord() as usize);
        if var.is_nil() {
            None
        } else if let Ok(p) = var.try_to::<PackedColorArray>()
            && p.len() == n_verts
        {
            Some(p.as_slice().iter().map(|c| [c.r, c.g, c.b, c.a]).collect())
        } else {
            return None;
        }
    };
    let indices: Vec<i32> = {
        let var = arr.at(ArrayType::INDEX.ord() as usize);
        if var.is_nil() {
            (0..n_verts as i32).collect()
        } else if let Ok(p) = var.try_to::<PackedInt32Array>() {
            p.as_slice().to_vec()
        } else {
            return None;
        }
    };
    if !indices.len().is_multiple_of(3) {
        return None;
    }
    Some(Some(ExtractedSurface {
        material,
        positions,
        normals,
        tangents,
        uvs,
        colors,
        indices,
    }))
}

fn append_candidate_to_bucket(cand: &MergeCandidate, bucket: &mut MergeNodeBucket) -> bool {
    let det = cand.rel_xform.basis.determinant();
    if !det.is_finite() || det.abs() < 1.0e-7 {
        return false;
    }
    let normal_basis = cand.rel_xform.basis.inverse().transposed();
    if !normal_basis.rows[0].is_finite()
        || !normal_basis.rows[1].is_finite()
        || !normal_basis.rows[2].is_finite()
    {
        return false;
    }
    let basis_rows = basis_to_rows(cand.rel_xform.basis);
    let normal_rows = basis_to_rows(normal_basis);
    let origin = [
        cand.rel_xform.origin.x,
        cand.rel_xform.origin.y,
        cand.rel_xform.origin.z,
    ];
    let flip_winding = det < 0.0;

    let mut extracted = Vec::new();
    match &cand.mesh {
        MergeSourceMesh::Array(mesh) => {
            let surf_count = mesh.get_surface_count();
            extracted.reserve(surf_count as usize);
            for s in 0..surf_count {
                let arr = mesh.surface_get_arrays(s);
                let mat = cand
                    .mat_override
                    .clone()
                    .or_else(|| cand.mi.get_surface_override_material(s))
                    .or_else(|| mesh.surface_get_material(s));
                let Some(maybe_surf) = extract_surface_arrays(&arr, mat) else {
                    return false;
                };
                if let Some(surf) = maybe_surf {
                    extracted.push(surf);
                }
            }
        }
        MergeSourceMesh::Primitive(pm) => {
            let arr = pm.get_mesh_arrays();
            let mat = cand
                .mat_override
                .clone()
                .or_else(|| cand.mi.get_surface_override_material(0))
                .or_else(|| pm.get_material());
            let Some(maybe_surf) = extract_surface_arrays(&arr, mat) else {
                return false;
            };
            if let Some(surf) = maybe_surf {
                extracted.push(surf);
            }
        }
    }

    for surf in extracted {
        let skey = MergeSurfaceKey {
            mat_rid: surf.material.as_ref().map(|m| m.get_rid()),
            has_normals: surf.normals.is_some(),
            has_tangents: surf.tangents.is_some(),
            has_uvs: surf.uvs.is_some(),
            has_colors: surf.colors.is_some(),
        };
        let entry = bucket
            .surfaces
            .entry(skey)
            .or_insert_with(|| MergeSurfaceBucket {
                material: surf.material,
                buf: MergedSurfaceBuf::default(),
            });
        entry.buf.push_transformed(
            &surf.positions,
            surf.normals.as_deref(),
            surf.tangents.as_deref(),
            surf.uvs.as_deref(),
            surf.colors.as_deref(),
            &surf.indices,
            basis_rows,
            normal_rows,
            origin,
            flip_winding,
        );
    }
    true
}

/// Split large `400 × 400 m` `Pines` and `Oaks` `MultiMeshInstance3D` nodes inside
/// `IslandWorld/WorldDressing/DressingTile_*` into `2×2` (`200 × 200 m`) quadrant sub-cells so
/// shadow culling tracks the `150 m` directional shadow distance without replaying distant trees
/// across all 4 cascades.
pub fn split_dressing_tree_tiles_into_quadrants(island_world: &Gd<Node>) -> usize {
    let Some(dressing_root) = island_world.get_node_or_null("WorldDressing") else {
        return 0;
    };
    let mut created = 0usize;
    let tile_count = dressing_root.get_child_count();
    for ti in 0..tile_count {
        let Some(tile_raw) = dressing_root.get_child(ti) else {
            continue;
        };
        if !tile_raw.get_name().to_string().starts_with("DressingTile_") {
            continue;
        }
        let Ok(mut tile) = tile_raw.try_cast::<Node3D>() else {
            continue;
        };

        let mut targets: Vec<(Gd<MultiMeshInstance3D>, String)> = Vec::new();
        let sub_count = tile.get_child_count();
        for si in 0..sub_count {
            let Some(sub) = tile.get_child(si) else {
                continue;
            };
            let sname = sub.get_name().to_string();
            if (sname == "Pines" || sname == "Oaks")
                && let Ok(mmi) = sub.try_cast::<MultiMeshInstance3D>()
            {
                targets.push((mmi, sname));
            }
        }

        for (mut mmi, base_name) in targets {
            let Some(mm) = mmi.get_multimesh() else {
                continue;
            };
            let inst_count = mm.get_instance_count().max(0) as usize;
            if inst_count < DRESSING_TREE_SPLIT_MIN_INSTANCES
                || mm.get_transform_format() != TransformFormat::TRANSFORM_3D
            {
                continue;
            }
            let Some(mesh) = mm.get_mesh() else {
                continue;
            };
            let use_colors = mm.is_using_colors();
            let use_custom = mm.is_using_custom_data();
            let stride = 12 + usize::from(use_colors) * 4 + usize::from(use_custom) * 4;
            let raw_buf = mm.get_buffer();
            let slice = raw_buf.as_slice();
            if slice.len() < inst_count * stride {
                continue;
            }

            let mmi_pos = mmi.get_position();
            let local_aabb = mesh.get_aabb();
            let lmin = [
                local_aabb.position.x,
                local_aabb.position.y,
                local_aabb.position.z,
            ];
            let lmax = [
                local_aabb.position.x + local_aabb.size.x,
                local_aabb.position.y + local_aabb.size.y,
                local_aabb.position.z + local_aabb.size.z,
            ];

            // Recover desired per-instance visibility range from original AABB bounding radius.
            let orig_aabb = mm.get_custom_aabb();
            let orig_radius_m = (orig_aabb.size * 0.5).length();
            let orig_vis = mmi.get_visibility_range_end();
            let desired_vis = if orig_vis > 0.0 {
                (orig_vis - orig_radius_m).max(340.0)
            } else {
                0.0
            };

            let mut quad_slices: [Vec<usize>; 4] = Default::default();
            let mut inst_tile_origins: Vec<[f32; 3]> = Vec::with_capacity(inst_count);
            let mut inst_aabbs: Vec<([f32; 3], [f32; 3])> = Vec::with_capacity(inst_count);

            for idx in 0..inst_count {
                let b = idx * stride;
                let tx = slice[b + 3] + mmi_pos.x;
                let ty = slice[b + 7] + mmi_pos.y;
                let tz = slice[b + 11] + mmi_pos.z;
                let rows = [
                    [slice[b], slice[b + 1], slice[b + 2]],
                    [slice[b + 4], slice[b + 5], slice[b + 6]],
                    [slice[b + 8], slice[b + 9], slice[b + 10]],
                ];
                inst_tile_origins.push([tx, ty, tz]);
                inst_aabbs.push(transform_aabb_corners(lmin, lmax, rows, [tx, ty, tz]));
                let qx = usize::from(tx >= 0.0);
                let qz = usize::from(tz >= 0.0);
                quad_slices[qz * 2 + qx].push(idx);
            }

            let non_empty_quads = quad_slices.iter().filter(|q| !q.is_empty()).count();
            if non_empty_quads <= 1 {
                continue;
            }

            let mat_override = mmi.get_material_override();
            let shadow = mmi.get_cast_shadows_setting();
            let mut quad_nodes_ok = 0usize;

            for (qi, indices) in quad_slices.iter().enumerate() {
                if indices.is_empty() {
                    continue;
                }
                let q_aabbs: Vec<([f32; 3], [f32; 3])> =
                    indices.iter().map(|&idx| inst_aabbs[idx]).collect();
                let Some(bounds) = compute_batch_bounds(&q_aabbs, desired_vis) else {
                    continue;
                };
                let cx = bounds.local_center[0];
                let cy = bounds.local_center[1];
                let cz = bounds.local_center[2];

                let mut q_buf = Vec::<f32>::with_capacity(indices.len() * stride);
                for &idx in indices {
                    let b = idx * stride;
                    let orig = inst_tile_origins[idx];
                    q_buf.extend_from_slice(&[
                        slice[b],
                        slice[b + 1],
                        slice[b + 2],
                        orig[0] - cx,
                        slice[b + 4],
                        slice[b + 5],
                        slice[b + 6],
                        orig[1] - cy,
                        slice[b + 8],
                        slice[b + 9],
                        slice[b + 10],
                        orig[2] - cz,
                    ]);
                    if stride > 12 {
                        q_buf.extend_from_slice(&slice[b + 12..b + stride]);
                    }
                }

                let mut q_mm = MultiMesh::new_gd();
                q_mm.set_transform_format(TransformFormat::TRANSFORM_3D);
                q_mm.set_use_colors(use_colors);
                q_mm.set_use_custom_data(use_custom);
                q_mm.set_mesh(&mesh);
                q_mm.set_instance_count(indices.len() as i32);
                q_mm.set_buffer(&PackedFloat32Array::from(q_buf.as_slice()));
                let half = Vector3::new(
                    bounds.half_extents[0],
                    bounds.half_extents[1],
                    bounds.half_extents[2],
                );
                q_mm.set_custom_aabb(Aabb::new(-half, half * 2.0));

                let qx = qi % 2;
                let qz = qi / 2;
                let mut q_mmi = MultiMeshInstance3D::new_alloc();
                q_mmi.set_name(&format!("{base_name}_{qx}_{qz}"));
                q_mmi.set_position(Vector3::new(cx, cy, cz));
                q_mmi.set_multimesh(&q_mm);
                q_mmi.set_cast_shadows_setting(shadow);
                if let Some(mat) = mat_override.as_ref() {
                    q_mmi.set_material_override(mat);
                }
                if bounds.effective_vis_range_end_m > 0.0 {
                    q_mmi.set_visibility_range_end(bounds.effective_vis_range_end_m);
                }
                tile.add_child(&q_mmi);
                quad_nodes_ok += 1;
            }

            if quad_nodes_ok > 0 {
                mmi.queue_free();
                created += quad_nodes_ok;
            }
        }
    }
    created
}

/// Optimize and batch static visuals across `IslandWorld` (`Districts`, `MegalopolisSkyline`,
/// `RailStations`, `Bridges`, `Roads`, `Rails`, `Landmarks`, and `WorldDressing` tree quadrants).
pub fn optimize_and_batch_island_world(
    island_world: &Gd<Node>,
    landmark_spinner_names: &HashMap<String, Vec<&'static str>>,
) -> BatchSummary {
    let mut summary = BatchSummary::default();
    let empty_excl: HashSet<&str> = HashSet::new();

    // 1. Districts: shadow policy -> GPU MultiMesh for heavy repeated meshes -> spatial material
    // merge across all remaining static buildings & street clutter (collapses across shared materials).
    if let Some(districts_root) = island_world.get_node_or_null("Districts") {
        let count = districts_root.get_child_count();
        for i in 0..count {
            if let Some(child) = districts_root.get_child(i)
                && let Ok(mut district) = child.try_cast::<Node3D>()
            {
                apply_clutter_shadow_policy(&district.clone().upcast());
                summary.accumulate(batch_repeated_meshes_in_container(
                    &mut district,
                    None,
                    &empty_excl,
                    true,
                    MULTIMESH_MIN_INSTANCES,
                    MULTIMESH_MIN_TOTAL_VERTS,
                ));
                summary.accumulate(merge_static_meshes_in_container(
                    &mut district,
                    None,
                    &empty_excl,
                    true,
                    2,
                ));
            }
        }
    }

    // 2. MegalopolisSkyline & RailStations: shadow policy -> heavy MultiMesh -> static material merge.
    for (root_name, allow_free_wrappers) in [("MegalopolisSkyline", true), ("RailStations", false)]
    {
        if let Some(raw) = island_world.get_node_or_null(root_name)
            && let Ok(mut container) = raw.try_cast::<Node3D>()
        {
            apply_clutter_shadow_policy(&container.clone().upcast());
            summary.accumulate(batch_repeated_meshes_in_container(
                &mut container,
                None,
                &empty_excl,
                allow_free_wrappers,
                MULTIMESH_MIN_INSTANCES,
                MULTIMESH_MIN_TOTAL_VERTS,
            ));
            summary.accumulate(merge_static_meshes_in_container(
                &mut container,
                None,
                &empty_excl,
                allow_free_wrappers,
                2,
            ));
        }
    }

    // 3. Bridges, Roads, and Rails: static material merging (full TANGENT support).
    for (root_name, cell_m) in [
        ("Bridges", BRIDGE_MERGE_CELL_M),
        ("Roads", NETWORK_MERGE_CELL_M),
        ("Rails", NETWORK_MERGE_CELL_M),
    ] {
        if let Some(raw) = island_world.get_node_or_null(root_name)
            && let Ok(mut container) = raw.try_cast::<Node3D>()
        {
            summary.accumulate(merge_static_meshes_in_container(
                &mut container,
                Some(cell_m),
                &empty_excl,
                false,
                2,
            ));
        }
    }

    // 4. Landmarks: clutter shadow policy -> static material merging across all non-spinner,
    // non-ChaosProps static landmark visuals (zero MultiMesh pipeline fragmentation).
    if let Some(landmarks_root) = island_world.get_node_or_null("Landmarks") {
        let count = landmarks_root.get_child_count();
        for i in 0..count {
            if let Some(raw) = landmarks_root.get_child(i)
                && let Ok(mut lm) = raw.try_cast::<Node3D>()
            {
                let lm_name = lm.get_name().to_string();
                let excl: HashSet<&str> = landmark_spinner_names
                    .get(&lm_name)
                    .map(|v| v.iter().copied().collect())
                    .unwrap_or_default();
                apply_clutter_shadow_policy(&lm.clone().upcast());
                summary.accumulate(merge_static_meshes_in_container(
                    &mut lm,
                    Some(0.0),
                    &excl,
                    true,
                    2,
                ));
            }
        }
    }

    // 5. Split large 400 × 400 m WorldDressing Pines/Oaks tiles into 2×2 shadow quadrants.
    summary.dressing_quadrants_created = split_dressing_tree_tiles_into_quadrants(island_world);

    // 6. Work around Godot 4.8 GLES3 MultiMesh vertex-color aliasing when use_custom_data && !use_colors.
    if RenderingServer::singleton()
        .get_current_rendering_method()
        .to_string()
        .eq_ignore_ascii_case("gl_compatibility")
    {
        sanitize_gles3_custom_data_multimeshes(island_world);
    }

    summary
}

/// Repacks a 16-float `TRANSFORM_3D + use_custom_data` MultiMesh buffer down to a pure 12-float
/// `TRANSFORM_3D` buffer (workaround for Godot 4.8 GLES3 `use_custom_data && !use_colors`
/// vertex-color aliasing). Returns `None` if `instance_count == 0` or length != `instance_count * 16`.
fn strip_multimesh_custom_data_stride(old_buf: &[f32], instance_count: usize) -> Option<Vec<f32>> {
    if instance_count == 0 || old_buf.len() != instance_count * 16 {
        return None;
    }
    let mut out = Vec::with_capacity(instance_count * 12);
    for i in 0..instance_count {
        let base = i * 16;
        out.extend_from_slice(&old_buf[base..base + 12]);
    }
    Some(out)
}

/// Replaces `TRANSFORM_3D` MultiMeshes under `root` that enable `use_custom_data` without
/// `use_colors` with pure 12-float transform-only MultiMeshes on GLES3 (`gl_compatibility`).
fn sanitize_gles3_custom_data_multimeshes(root: &Gd<Node>) -> usize {
    let mut fixed = 0usize;
    let mut stack: Vec<Gd<Node>> = vec![root.clone()];
    while let Some(cur) = stack.pop() {
        if let Ok(mut mmi) = cur.clone().try_cast::<MultiMeshInstance3D>()
            && let Some(mm) = mmi.get_multimesh()
            && mm.is_using_custom_data()
            && !mm.is_using_colors()
            && mm.get_transform_format() == TransformFormat::TRANSFORM_3D
            && mm.get_instance_count() > 0
            && let Some(mesh) = mm.get_mesh()
        {
            let count = mm.get_instance_count() as usize;
            let old_buf = mm.get_buffer();
            if let Some(new_vec) = strip_multimesh_custom_data_stride(old_buf.as_slice(), count) {
                let mut new_mm = MultiMesh::new_gd();
                new_mm.set_transform_format(TransformFormat::TRANSFORM_3D);
                new_mm.set_use_colors(false);
                new_mm.set_use_custom_data(false);
                new_mm.set_mesh(&mesh);
                new_mm.set_instance_count(count as i32);
                new_mm.set_buffer(&PackedFloat32Array::from(new_vec.as_slice()));
                new_mm.set_custom_aabb(mm.get_custom_aabb());
                mmi.set_multimesh(&new_mm);
                fixed += 1;
            }
        }
        let child_count = cur.get_child_count();
        for i in 0..child_count {
            if let Some(child) = cur.get_child(i) {
                stack.push(child);
            }
        }
    }
    fixed
}

/// Lightweight, allocation-free optimization for a freshly mounted interior floor
/// (`InteriorMount/Floor_XX`): disables directional shadows across all interior geometry inside
/// closed opaque building shells and caps furniture `Objects` visibility range at
/// [`INTERIOR_FURNITURE_MAX_VIS_RANGE_M`] (avoids synchronous runtime MultiMesh allocation stalls).
pub fn optimize_mounted_interior_floor(floor_node: &mut Gd<Node3D>) {
    prepare_interior_floor_visuals(&floor_node.clone().upcast(), false);
}

fn prepare_interior_floor_visuals(node: &Gd<Node>, cap_vis: bool) {
    let in_objects = cap_vis || node.get_name() == "Objects";
    if let Ok(mut mi) = node.clone().try_cast::<MeshInstance3D>() {
        mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
        if in_objects {
            let cur = mi.get_visibility_range_end();
            if cur <= 0.0 || cur > INTERIOR_FURNITURE_MAX_VIS_RANGE_M {
                mi.set_visibility_range_end(INTERIOR_FURNITURE_MAX_VIS_RANGE_M);
            }
        }
    } else if let Ok(mut mmi) = node.clone().try_cast::<MultiMeshInstance3D>() {
        mmi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
        if in_objects {
            let cur = mmi.get_visibility_range_end();
            if cur <= 0.0 || cur > INTERIOR_FURNITURE_MAX_VIS_RANGE_M {
                mmi.set_visibility_range_end(INTERIOR_FURNITURE_MAX_VIS_RANGE_M);
            }
        }
    }
    let count = node.get_child_count();
    for i in 0..count {
        if let Some(child) = node.get_child(i) {
            prepare_interior_floor_visuals(&child, in_objects);
        }
    }
}

/// Disable directional shadow casting on every `MeshInstance3D` and `MultiMeshInstance3D`
/// descendant beneath `node` (used for enclosed building floors and underground caves).
pub fn disable_all_shadows_recursive(node: &Gd<Node>) {
    if let Ok(mut mi) = node.clone().try_cast::<MeshInstance3D>() {
        mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    } else if let Ok(mut mmi) = node.clone().try_cast::<MultiMeshInstance3D>() {
        mmi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    }
    let count = node.get_child_count();
    for i in 0..count {
        if let Some(child) = node.get_child(i) {
            disable_all_shadows_recursive(&child);
        }
    }
}

/// Collect shader-signature-deduplicated `(Material, use_colors, casts_shadow)` representatives
/// referenced by every `MultiMeshInstance3D` currently mounted under `island_world` (baked
/// `WorldDressing`, `Rails`, `Bridges`, and runtime `BatchMM_*` nodes).
///
/// Deduplicating by [`material_shader_signature`] ensures startup prewarm warms 100% of distinct
/// Forward+ MultiMesh shader permutations with only ~4–10 representative entries instead of
/// compiling dozens of duplicate `StandardMaterial3D` pipelines.
pub fn collect_multimesh_prewarm_entries(island_world: &Gd<Node>) -> Vec<MultiMeshPrewarmEntry> {
    let mut seen: HashSet<(MaterialShaderSignature, bool, bool)> = HashSet::new();
    let mut entries: Vec<MultiMeshPrewarmEntry> = Vec::new();
    collect_mm_prewarm_recursive(island_world, &mut seen, &mut entries);
    entries
}

fn collect_mm_prewarm_recursive(
    node: &Gd<Node>,
    seen: &mut HashSet<(MaterialShaderSignature, bool, bool)>,
    out: &mut Vec<MultiMeshPrewarmEntry>,
) {
    if let Ok(mmi) = node.clone().try_cast::<MultiMeshInstance3D>()
        && !mmi.is_queued_for_deletion()
        && let Some(mm) = mmi.get_multimesh()
    {
        let use_colors = mm.is_using_colors();
        let casts_shadow = mmi.get_cast_shadows_setting() != ShadowCastingSetting::OFF;
        if let Some(mat) = mmi.get_material_override() {
            let key = (material_shader_signature(&mat), use_colors, casts_shadow);
            if seen.insert(key) {
                out.push((mat, use_colors, casts_shadow));
            }
        } else if let Some(raw_mesh) = mm.get_mesh() {
            let surf_count = raw_mesh.get_surface_count();
            for s in 0..surf_count {
                if let Some(mat) = raw_mesh.surface_get_material(s) {
                    let key = (material_shader_signature(&mat), use_colors, casts_shadow);
                    if seen.insert(key) {
                        out.push((mat, use_colors, casts_shadow));
                    }
                }
            }
        }
    }
    let count = node.get_child_count();
    for i in 0..count {
        if let Some(child) = node.get_child(i) {
            collect_mm_prewarm_recursive(&child, seen, out);
        }
    }
}

/// Returns `true` if `node` has any `CollisionShape3D` descendant (helper for safety diagnostics).
#[allow(dead_code)]
pub fn has_collision_shape_descendant(node: &Gd<Node>) -> bool {
    if node.clone().try_cast::<CollisionShape3D>().is_ok() {
        return true;
    }
    let count = node.get_child_count();
    for i in 0..count {
        if let Some(child) = node.get_child(i)
            && has_collision_shape_descendant(&child)
        {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clutter_shadow_policy_preserves_hero_buildings_and_trees() {
        assert!(is_tiny_clutter_slug("window_flower_box"));
        assert!(is_tiny_clutter_slug("potted_shrub"));
        assert!(is_no_shadow_clutter_slug("window_flower_box"));
        assert!(is_no_shadow_clutter_slug("street_lamp"));
        assert!(is_no_shadow_clutter_slug("park_bench"));
        assert!(is_no_shadow_clutter_slug("tree_planter"));

        // Hero structures and trees must retain shadows.
        assert!(!is_no_shadow_clutter_slug("tree_oak"));
        assert!(!is_no_shadow_clutter_slug("tree_pine"));
        assert!(!is_no_shadow_clutter_slug("urban_midrise_brick"));
        assert!(!is_no_shadow_clutter_slug("neighborhood_house_cream"));
        assert!(!is_no_shadow_clutter_slug("market_stall"));
    }

    #[test]
    fn spatial_cell_and_vis_tiers_handle_edge_cases() {
        assert_eq!(spatial_cell_xz(0.0, 0.0, 160.0), (0, 0));
        assert_eq!(spatial_cell_xz(-1.0, 165.0, 160.0), (-1, 1));
        assert_eq!(spatial_cell_xz(500.0, -300.0, 0.0), (0, 0));
        assert_eq!(spatial_cell_xz(f32::NAN, 10.0, 160.0), (0, 0));

        assert_eq!(VisTier::from_vis_end_m(0.0), VisTier::FarVista);
        assert_eq!(VisTier::from_vis_end_m(-5.0), VisTier::FarVista);
        assert_eq!(VisTier::from_vis_end_m(f32::NAN), VisTier::FarVista);
        assert_eq!(VisTier::from_vis_end_m(76.0), VisTier::NearClutter);
        assert_eq!(VisTier::from_vis_end_m(120.0), VisTier::NearClutter);
        assert_eq!(VisTier::from_vis_end_m(285.0), VisTier::MidStruct);
        assert_eq!(VisTier::from_vis_end_m(420.0), VisTier::MidStruct);
        assert_eq!(VisTier::from_vis_end_m(1250.0), VisTier::FarVista);
    }

    #[test]
    fn batch_bounds_recenter_and_compensate_visibility_range() {
        let aabbs = vec![
            ([100.0, 0.0, 200.0], [102.0, 4.0, 202.0]),
            ([140.0, 0.0, 200.0], [142.0, 4.0, 202.0]),
        ];
        let b = compute_batch_bounds(&aabbs, 80.0).expect("valid bounds");
        assert!((b.local_center[0] - 121.0).abs() < 1e-4);
        assert!((b.local_center[1] - 2.0).abs() < 1e-4);
        assert!((b.local_center[2] - 201.0).abs() < 1e-4);
        assert!(b.bounding_radius_m >= 21.0);
        assert!((b.effective_vis_range_end_m - (80.0 + b.bounding_radius_m)).abs() < 1e-4);

        let inf_b = compute_batch_bounds(&aabbs, 0.0).expect("infinite vis bounds");
        assert_eq!(inf_b.effective_vis_range_end_m, 0.0);
        assert!(compute_batch_bounds(&[], 80.0).is_none());
    }

    #[test]
    fn transform_aabb_corners_handles_90deg_rotation_and_offset() {
        // 90 deg CCW around Y: x' = z, z' = -x
        let basis = [[0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]];
        let (mn, mx) =
            transform_aabb_corners([-2.0, 0.0, -1.0], [2.0, 3.0, 1.0], basis, [10.0, 5.0, 20.0]);
        assert!((mn[0] - 9.0).abs() < 1e-5 && (mx[0] - 11.0).abs() < 1e-5);
        assert!((mn[1] - 5.0).abs() < 1e-5 && (mx[1] - 8.0).abs() < 1e-5);
        assert!((mn[2] - 18.0).abs() < 1e-5 && (mx[2] - 22.0).abs() < 1e-5);
    }

    #[test]
    fn merged_surface_buf_transforms_normals_tangents_and_flips_mirrored_winding() {
        let mut buf = MergedSurfaceBuf::default();
        let pos = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];
        let norm = [[0.0, 1.0, 0.0]; 3];
        // +X tangent with right-handed sign +1.0 for all 3 vertices.
        let tang = [1.0_f32, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0];
        let uv = [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]];
        let idx = [0, 1, 2];

        // 90 deg rotation around Y: +X maps to -Z, handedness stays +1.0.
        let rot90 = [[0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]];
        assert!(buf.push_transformed(
            &pos,
            Some(&norm),
            Some(&tang),
            Some(&uv),
            None,
            &idx,
            rot90,
            rot90,
            [10.0, 2.0, -4.0],
            false
        ));
        assert!(buf.has_tangents);
        assert_eq!(buf.tangents.len(), 12);
        assert!(buf.tangents[0].abs() < 1e-5);
        assert!(buf.tangents[1].abs() < 1e-5);
        assert!((buf.tangents[2] - (-1.0)).abs() < 1e-5);
        assert!((buf.tangents[3] - 1.0).abs() < 1e-5);

        // Mirrored X scale -> winding flips (i0, i2, i1), tangent X flips to -1.0, sign flips to -1.0.
        let mirror = [[-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        assert!(buf.push_transformed(
            &pos,
            Some(&norm),
            Some(&tang),
            Some(&uv),
            None,
            &idx,
            mirror,
            mirror,
            [0.0, 0.0, 0.0],
            true
        ));
        assert_eq!(buf.indices, vec![0, 1, 2, 3, 5, 4]);
        assert_eq!(buf.tangents.len(), 24);
        assert!((buf.tangents[12] - (-1.0)).abs() < 1e-5);
        assert!((buf.tangents[15] - (-1.0)).abs() < 1e-5);
        assert!((buf.positions[4][0] - (-1.0)).abs() < 1e-5);
        assert!((buf.normals[4][1] - 1.0).abs() < 1e-5);

        // Reject malformed tangent slice lengths cleanly.
        assert!(!buf.push_transformed(
            &pos,
            Some(&norm),
            Some(&[1.0, 0.0, 0.0]),
            Some(&uv),
            None,
            &idx,
            rot90,
            rot90,
            [0.0; 3],
            false
        ));

        buf.shift_positions([5.0, 1.0, -2.0]);
        assert!((buf.positions[0][0] - 5.0).abs() < 1e-5);
    }

    #[test]
    fn strip_multimesh_custom_data_stride_repacks_16_to_12_and_guards_mismatch() {
        let mut raw = Vec::with_capacity(32);
        for inst in 0..2 {
            for k in 0..12 {
                raw.push((inst * 100 + k) as f32);
            }
            // Trailing 4 custom_data floats to drop.
            raw.extend_from_slice(&[999.0, 998.0, 997.0, 0.5]);
        }
        let stripped = strip_multimesh_custom_data_stride(&raw, 2).expect("valid 2x16 buffer");
        assert_eq!(stripped.len(), 24);
        assert_eq!(&stripped[0..12], &(0..12).map(|k| k as f32).collect::<Vec<_>>()[..]);
        assert_eq!(
            &stripped[12..24],
            &(100..112).map(|k| k as f32).collect::<Vec<_>>()[..]
        );
        // Reject zero instances and mismatched buffer lengths cleanly.
        assert!(strip_multimesh_custom_data_stride(&[], 0).is_none());
        assert!(strip_multimesh_custom_data_stride(&raw, 3).is_none());
        assert!(strip_multimesh_custom_data_stride(&raw[..24], 2).is_none());
    }
}
