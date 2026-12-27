//! Signature-deduplicated startup Forward+ Vulkan shader & pipeline prewarmer.
//!
//! Pure-Rust deduplication, mesh-layout routing, shadow/probe flag merging, and settle-gate
//! step classification live at the top of this module and run directly under `cargo test`.
//! The thin [`ShaderPrewarmRig`] Godot bridge consumes the canonical
//! [`crate::world::scene_batcher::material_shader_signature`] so all `118` `MaterialKey`s
//! collapse to `~16` unique `StandardMaterial3D` feature signatures (zero speculative
//! MultiMesh pipeline explosions and bounded NVIDIA Vulkan driver host RSS `< 2,048 MiB`),
//! while prewarming real `(TANGENT + COLOR)` layouts, `WorldDressing` `INSTANCE_CUSTOM`
//! foliage, `QuadMesh` story stickers/decals, elevator `Label3D`, and `ReflectionProbe`
//! `1x MSAA` interior cubemap surfaces.

use crate::game::VfxShaderPalette;
use crate::physics::people::{SkinnedPersonMesh, spawn_skinned_person_node};
use crate::physics::{PersonMaterialSet, VehicleMaterialSet};
use crate::player::ferret::FerretSharedAssets;
use crate::world::materials::{MaterialKey, MaterialPalette};
use crate::world::mesh_cache::MeshCache;
use crate::world::scene_batcher::{
    MaterialShaderSignature, MultiMeshPrewarmEntry, material_shader_signature,
};
use crate::world::story_decals::{make_story_decal_material, make_story_sticker_material};
use godot::classes::base_material_3d::ShadingMode;
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::label_3d::DrawFlags as LabelDrawFlags;
use godot::classes::light_3d::Param as LightParam;
use godot::classes::multi_mesh::TransformFormat;
use godot::classes::node::PhysicsInterpolationMode;
use godot::classes::reflection_probe::{AmbientMode, UpdateMode as ProbeUpdateMode};
use godot::classes::{
    ArrayMesh, BoxMesh, Camera3D, Label3D, Material, Mesh, MeshInstance3D, MultiMesh,
    MultiMeshInstance3D, Node3D, OmniLight3D, QuadMesh, ReflectionProbe,
};
use godot::global::{HorizontalAlignment, VerticalAlignment};
use godot::prelude::*;
use std::collections::HashMap;
use std::hash::Hash;

/// Number of `process()` ticks to keep [`ShaderPrewarmRig`] mounted with `OmniLight3D`
/// `SIZE = 0.0` (matching landmark `add_interior_lighting` and `VfxFlashLight`).
pub const PREWARM_POINT_LIGHT_TICKS: u32 = 5;
/// Total `process()` ticks to keep [`ShaderPrewarmRig`] mounted before teardown
/// (`5` ticks with `SIZE = 0.0` + `5` ticks with `SIZE = 0.35 m` matching `make_interior_fill_light`).
pub const PREWARM_WARM_TICKS: u32 = 10;
/// Minimum post-teardown settle ticks (`>= 4`) after freeing [`ShaderPrewarmRig`] so the
/// real landing view renders without the temporary cluster and in-flight async Vulkan
/// specializations finish before steady-state compile counters are baselined.
pub const PREWARM_SETTLE_TICKS: u32 = 4;
/// Hard ceiling on total prewarm `process()` ticks so startup never stalls.
pub const PREWARM_MAX_TICKS: u32 = 18;
/// Startup landing camera offset relative to the initial spawn point (meters).
pub const PREWARM_CAM_OFFSET: [f32; 3] = [-4.5, 3.6, 23.0];

const PREWARM_CLUSTER_SCALE: f32 = 0.004;
const PREWARM_FORWARD_DIST_M: f32 = 1.2;
const PREWARM_GRID_COLS: usize = 10;
const PREWARM_GRID_STEP_LOCAL: f32 = 1.1;
/// Distance between `PrewarmProbe` and the `PrewarmMeshes` grid along local `+Z` (meters).
/// Exceeds Godot's `0.05 m` cubemap `z_near` so prewarm meshes render face-on into the
/// `1x MSAA` `ReflectionProbe` cubemap pass alongside the real landing scene.
const PREWARM_PROBE_OFFSET_Z_M: f32 = 0.14;
const PREWARM_PROBE_WORLD_SIZE_M: f32 = 4.0;
const PREWARM_OMNI_RANGE_M: f32 = 5.0;
/// Matches `INTERIOR_LIGHT_SIZE_M` in `world/interiors/builder.rs` (`make_interior_fill_light`).
const PREWARM_OMNI_SIZE_M: f32 = 0.35;
const PREWARM_OMNI_ENERGY: f32 = 0.01;
const PREWARM_PROBE_AMBIENT_ENERGY: f32 = 0.35;
const PREWARM_PROBE_INTENSITY: f32 = 0.85;
const PREWARM_WARM_RGB: [f32; 3] = [1.0, 0.92, 0.78];
/// Sized to ~1.0 local grid unit inside `PrewarmMeshes` so `Label3D` rasterizes cleanly in
/// both main and cubemap passes while remaining sub-centimeter in world space.
const PREWARM_LABEL_PIXEL_SIZE_LOCAL: f32 = 0.02;
const PREWARM_LABEL_FONT_SIZE: i32 = 48;
const PREWARM_LABEL_OUTLINE_SIZE: i32 = 8;

/// Lifecycle transition computed from prewarm ticks elapsed and recent pipeline compile delta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrewarmStepAction {
    /// Keep the prewarm cluster mounted with point-source `OmniLight3D` (`SIZE = 0.0`).
    WarmPointLight,
    /// Switch `PrewarmOmniFill` to area-source `SIZE = 0.35 m` (`make_interior_fill_light`).
    WarmAreaLight,
    /// Free the temporary prewarm cluster and continue settling on the real landing scene.
    TeardownCluster,
    /// Wait for the post-teardown scene and in-flight async Vulkan specializations to settle.
    Settle,
    /// Baseline steady-state compile counters and start gameplay / benchmark recording.
    Finish,
}

/// Pure-Rust classifier driving the warm (point -> area) -> teardown -> settle -> finish sequence.
#[inline]
pub const fn classify_prewarm_step(frames_elapsed: u32, compile_delta: u32) -> PrewarmStepAction {
    if frames_elapsed < PREWARM_POINT_LIGHT_TICKS {
        PrewarmStepAction::WarmPointLight
    } else if frames_elapsed < PREWARM_WARM_TICKS {
        PrewarmStepAction::WarmAreaLight
    } else if frames_elapsed == PREWARM_WARM_TICKS {
        PrewarmStepAction::TeardownCluster
    } else if frames_elapsed < PREWARM_WARM_TICKS + PREWARM_SETTLE_TICKS {
        PrewarmStepAction::Settle
    } else if compile_delta == 0 || frames_elapsed >= PREWARM_MAX_TICKS {
        PrewarmStepAction::Finish
    } else {
        PrewarmStepAction::Settle
    }
}

/// Canonical mesh vertex-attribute layout classes used across Frizzy Foe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PrewarmMeshLayout {
    /// `ArrayMesh` with `VERTEX | NORMAL | TANGENT | TEX_UV | INDEX` (`MeshCache`, `CatalogMeshBatch`).
    ArrayBox,
    /// Native Godot `BoxMesh` / `CylinderMesh` / `PlaneMesh` (`world/builders` landmarks).
    PrimitiveBox,
    /// Native Godot `QuadMesh` (`story_sticker.gdshader`, `story_decal.gdshader`).
    PrimitiveQuad,
    /// `ArrayMesh` with `VERTEX | NORMAL | TANGENT | TEX_UV | COLOR | INDEX` (vertex-colored props/buildings/vehicles).
    ArrayVertexColor,
    /// `ArrayMesh` with `VERTEX | NORMAL | TANGENT | TEX_UV | COLOR | INDEX` foliage (`tree_pine`, `COLOR.a` wind mask).
    FoliageTree,
    /// `ArrayMesh` with `VERTEX | NORMAL | TEX_UV | COLOR | INDEX` (`grass_field.rs` GPU grass blades).
    GrassBlade,
    /// `ArrayMesh` low-poly sphere for pooled particle `MultiMeshInstance3D`s (`particle_8x4`).
    ParticleSphere,
}

/// Deduplication key for a single `MeshInstance3D` prewarm slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PrewarmMeshKey<S> {
    pub sig: S,
    pub layout: PrewarmMeshLayout,
}

/// Deduplication key for a `MultiMeshInstance3D` prewarm slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PrewarmMultiMeshKey<S> {
    pub sig: S,
    pub layout: PrewarmMeshLayout,
    pub use_colors: bool,
    pub use_custom_data: bool,
}

/// Planned single-mesh prewarm entry with merged shadow and reflection-probe flags.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedMesh<T> {
    pub layout: PrewarmMeshLayout,
    pub item: T,
    pub cast_shadow: bool,
    pub include_in_probe: bool,
}

/// Planned `MultiMesh` prewarm entry with merged shadow and reflection-probe flags.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedMultiMesh<T> {
    pub layout: PrewarmMeshLayout,
    pub item: T,
    pub use_colors: bool,
    pub use_custom_data: bool,
    pub cast_shadow: bool,
    pub include_in_probe: bool,
}

/// Pure-Rust deduplicating prewarm plan keyed by `(signature, mesh_layout, multimesh_flags)`.
///
/// Inserting a duplicate key never spawns a second node; instead it merges `cast_shadow`
/// (since `cast_shadow = true` compiles shadow, depth-prepass, and color pipelines while
/// `cast_shadow = false` is a strict subset) and `include_in_probe` via logical OR.
#[derive(Debug, Clone)]
pub struct PrewarmPlan<S, T> {
    mesh_index: HashMap<PrewarmMeshKey<S>, usize>,
    meshes: Vec<PlannedMesh<T>>,
    mm_index: HashMap<PrewarmMultiMeshKey<S>, usize>,
    multimeshes: Vec<PlannedMultiMesh<T>>,
}

impl<S: Eq + Hash + Clone, T> Default for PrewarmPlan<S, T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<S: Eq + Hash + Clone, T> PrewarmPlan<S, T> {
    /// Construct an empty prewarm plan.
    pub fn new() -> Self {
        Self {
            mesh_index: HashMap::new(),
            meshes: Vec::new(),
            mm_index: HashMap::new(),
            multimeshes: Vec::new(),
        }
    }

    /// Add or merge a single-mesh prewarm entry. Returns `true` when a new slot was added.
    pub fn add_mesh(
        &mut self,
        sig: S,
        layout: PrewarmMeshLayout,
        item: T,
        cast_shadow: bool,
        include_in_probe: bool,
    ) -> bool {
        let key = PrewarmMeshKey { sig, layout };
        if let Some(&idx) = self.mesh_index.get(&key) {
            self.meshes[idx].cast_shadow |= cast_shadow;
            self.meshes[idx].include_in_probe |= include_in_probe;
            return false;
        }
        let idx = self.meshes.len();
        self.mesh_index.insert(key, idx);
        self.meshes.push(PlannedMesh {
            layout,
            item,
            cast_shadow,
            include_in_probe,
        });
        true
    }

    /// Add or merge a `MultiMesh` prewarm entry. Returns `true` when a new slot was added.
    #[allow(clippy::too_many_arguments)]
    pub fn add_multimesh(
        &mut self,
        sig: S,
        layout: PrewarmMeshLayout,
        use_colors: bool,
        use_custom_data: bool,
        item: T,
        cast_shadow: bool,
        include_in_probe: bool,
    ) -> bool {
        let key = PrewarmMultiMeshKey {
            sig,
            layout,
            use_colors,
            use_custom_data,
        };
        if let Some(&idx) = self.mm_index.get(&key) {
            self.multimeshes[idx].cast_shadow |= cast_shadow;
            self.multimeshes[idx].include_in_probe |= include_in_probe;
            return false;
        }
        let idx = self.multimeshes.len();
        self.mm_index.insert(key, idx);
        self.multimeshes.push(PlannedMultiMesh {
            layout,
            item,
            use_colors,
            use_custom_data,
            cast_shadow,
            include_in_probe,
        });
        true
    }

    /// Planned deduplicated single-mesh entries in insertion order.
    pub fn mesh_entries(&self) -> &[PlannedMesh<T>] {
        &self.meshes
    }

    /// Planned deduplicated `MultiMesh` entries in insertion order.
    pub fn multimesh_entries(&self) -> &[PlannedMultiMesh<T>] {
        &self.multimeshes
    }
}

/// Whether `key` casts directional shadows in the canonical world scene.
#[inline]
pub const fn material_key_casts_shadow(key: MaterialKey) -> bool {
    !matches!(
        key,
        MaterialKey::ParticleUnshaded
            | MaterialKey::GlassCyan
            | MaterialKey::GlassDome
            | MaterialKey::FrostedGlass
            | MaterialKey::SpaceGlass
            | MaterialKey::SkyscraperGlass
            | MaterialKey::VertexColorGlass
            | MaterialKey::HoardGlow
            | MaterialKey::CrystalCyan
            | MaterialKey::LampGlow
    )
}

/// Whether a `MaterialShaderSignature` reads per-vertex `COLOR` (`ALBEDO_FROM_VERTEX_COLOR`).
#[inline]
pub const fn signature_uses_vertex_color(sig: MaterialShaderSignature) -> bool {
    matches!(
        sig,
        MaterialShaderSignature::Standard {
            vertex_color_albedo: true,
            ..
        }
    )
}

/// Whether a `StandardMaterial3D` signature should be rendered in `PrewarmProbe`'s `1x MSAA`
/// interior cubemap pass (excludes skyscraper exterior glass and pure particle/glow markers).
#[inline]
pub fn signature_include_in_interior_probe(sig: MaterialShaderSignature) -> bool {
    match sig {
        MaterialShaderSignature::Standard {
            shading_mode_ord,
            transparency_ord,
            vertex_color_albedo,
            has_metallic_tex,
            ..
        } => {
            let unshaded = shading_mode_ord == ShadingMode::UNSHADED.ord();
            let transparent = transparency_ord != 0;
            // Skip exterior skyscraper metallic glass and unshaded transparent glow/particles.
            if has_metallic_tex || (unshaded && (transparent || vertex_color_albedo)) {
                return false;
            }
            true
        }
        MaterialShaderSignature::Shader { .. } | MaterialShaderSignature::Other { .. } => false,
    }
}

/// Compute centered local-grid coordinates for slot `idx` inside `PrewarmMeshes`.
#[inline]
pub fn prewarm_grid_local_pos(idx: usize, row_center: f32) -> [f32; 3] {
    let col = (idx % PREWARM_GRID_COLS) as f32 - (PREWARM_GRID_COLS as f32 - 1.0) * 0.5;
    let row = (idx / PREWARM_GRID_COLS) as f32 - row_center;
    [
        col * PREWARM_GRID_STEP_LOCAL,
        row * PREWARM_GRID_STEP_LOCAL,
        0.0,
    ]
}

/// Diagnostic counts reported once startup shader prewarming completes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PrewarmClusterStats {
    pub unique_palette_signatures: usize,
    pub mesh_nodes: usize,
    pub multimesh_nodes: usize,
    pub special_nodes: usize,
}

impl PrewarmClusterStats {
    /// Total visual nodes spawned inside `PrewarmMeshes`.
    #[inline]
    pub const fn total_visual_nodes(self) -> usize {
        self.mesh_nodes + self.multimesh_nodes + self.special_nodes
    }
}

/// Live Godot startup prewarm cluster with two-stage light sizing and zero-orphan teardown.
pub struct ShaderPrewarmRig {
    root: Gd<Node3D>,
    omni_light: Gd<OmniLight3D>,
    area_light_enabled: bool,
    pub stats: PrewarmClusterStats,
}

impl ShaderPrewarmRig {
    /// Spawn a signature-deduplicated `ShaderPrewarmCluster` under `parent`.
    #[allow(clippy::too_many_arguments)]
    pub fn spawn(
        parent: &mut Gd<Node3D>,
        mats: &MaterialPalette,
        vehicle_mats: &VehicleMaterialSet,
        person_mats: &PersonMaterialSet,
        ferret_assets: &FerretSharedAssets,
        activity_mats: &[Gd<Material>],
        grass_mesh: &Gd<ArrayMesh>,
        grass_mats: &[Gd<Material>],
        world_mm_prewarm: &[MultiMeshPrewarmEntry],
        sample_skinned_person: &SkinnedPersonMesh,
        mesh_cache: &MeshCache,
        vfx_shaders: &VfxShaderPalette,
    ) -> Self {
        let mut plan: PrewarmPlan<MaterialShaderSignature, Gd<Material>> = PrewarmPlan::new();

        // 1. Canonical baked world ShaderMaterials (water_ocean/river/pool share 1 shader RID).
        let terrain_mat: Gd<Material> = mats.terrain.clone().upcast();
        plan.add_mesh(
            material_shader_signature(&terrain_mat),
            PrewarmMeshLayout::ArrayBox,
            terrain_mat,
            true,
            false,
        );
        for water_mat in [
            mats.water_ocean.clone().upcast::<Material>(),
            mats.water_waterfall.clone().upcast::<Material>(),
        ] {
            let sig = material_shader_signature(&water_mat);
            plan.add_mesh(sig, PrewarmMeshLayout::ArrayBox, water_mat.clone(), false, false);
            plan.add_mesh(sig, PrewarmMeshLayout::PrimitiveBox, water_mat, false, false);
        }

        // Foliage shader: single mesh (landmarks), `BatchMM_*` MultiMesh (`use_custom=false`),
        // and `WorldDressing` MultiMesh (`use_custom=true` for per-instance `INSTANCE_CUSTOM` tint).
        let foliage_mat: Gd<Material> = mats.foliage_shader_mat.clone().upcast();
        let foliage_sig = material_shader_signature(&foliage_mat);
        plan.add_mesh(
            foliage_sig,
            PrewarmMeshLayout::FoliageTree,
            foliage_mat.clone(),
            true,
            true,
        );
        plan.add_multimesh(
            foliage_sig,
            PrewarmMeshLayout::FoliageTree,
            false,
            false,
            foliage_mat.clone(),
            true,
            true,
        );
        plan.add_multimesh(
            foliage_sig,
            PrewarmMeshLayout::FoliageTree,
            false,
            true,
            foliage_mat,
            true,
            true,
        );

        // 2. MaterialPalette StandardMaterial3D keys collapsed strictly by MaterialShaderSignature
        //    (118 keys -> ~17 unique signatures; zero speculative MultiMesh explosion).
        let mut unique_palette_sigs = std::collections::HashSet::new();
        for &key in &MaterialKey::ALL {
            if key == MaterialKey::ParticleUnshaded {
                continue;
            }
            let mat: Gd<Material> = mats.material(key).clone().upcast();
            let sig = material_shader_signature(&mat);
            unique_palette_sigs.insert(sig);
            let cast_shadow = material_key_casts_shadow(key);
            let in_probe = signature_include_in_interior_probe(sig);
            if signature_uses_vertex_color(sig) {
                plan.add_mesh(
                    sig,
                    PrewarmMeshLayout::ArrayVertexColor,
                    mat,
                    cast_shadow,
                    in_probe,
                );
            } else {
                plan.add_mesh(
                    sig,
                    PrewarmMeshLayout::ArrayBox,
                    mat.clone(),
                    cast_shadow,
                    in_probe,
                );
                plan.add_mesh(
                    sig,
                    PrewarmMeshLayout::PrimitiveBox,
                    mat,
                    cast_shadow,
                    in_probe,
                );
            }
        }

        // 3. Activity markers (deduplicated by signature; VC mats on trophy mesh, non-VC on box).
        for mat in activity_mats {
            let sig = material_shader_signature(mat);
            let layout = if signature_uses_vertex_color(sig) {
                PrewarmMeshLayout::ArrayVertexColor
            } else {
                PrewarmMeshLayout::ArrayBox
            };
            plan.add_mesh(sig, layout, mat.clone(), false, false);
        }

        // 4. Vehicles, unskinned people/ferret StandardMaterial3D overlaps (all share ArrayVertexColor;
        //    live FerretRig in the landing view warms its own exact skinned fur/shell/eye layouts).
        for (_, mat, cast_shadow) in vehicle_mats.materials_for_prewarm() {
            plan.add_mesh(
                material_shader_signature(mat),
                PrewarmMeshLayout::ArrayVertexColor,
                mat.clone(),
                cast_shadow,
                false,
            );
        }
        for (_, mat, cast_shadow) in person_mats.materials_for_prewarm() {
            plan.add_mesh(
                material_shader_signature(mat),
                PrewarmMeshLayout::ArrayVertexColor,
                mat.clone(),
                cast_shadow,
                false,
            );
        }
        for (_, mat, cast_shadow) in ferret_assets.materials_for_prewarm() {
            let sig = material_shader_signature(mat);
            if matches!(sig, MaterialShaderSignature::Standard { .. }) {
                plan.add_mesh(
                    sig,
                    PrewarmMeshLayout::ArrayVertexColor,
                    mat.clone(),
                    cast_shadow,
                    false,
                );
            }
        }

        // 5. Ability VFX (1 spatial `ability_vfx.gdshader` + 1 `vfx_particle.gdshader` MultiMesh
        //    with exact `use_colors=true, use_custom_data=true` matching `WorldVfxJuice`).
        let particle_glow_rid = vfx_shaders.particle_glow.get_rid();
        for vmat in vfx_shaders.materials_for_prewarm() {
            if vmat.get_rid() == particle_glow_rid {
                continue;
            }
            plan.add_mesh(
                material_shader_signature(&vmat),
                PrewarmMeshLayout::ArrayBox,
                vmat,
                false,
                false,
            );
        }
        let particle_glow_mat: Gd<Material> = vfx_shaders.particle_glow.clone().upcast();
        plan.add_multimesh(
            material_shader_signature(&particle_glow_mat),
            PrewarmMeshLayout::ParticleSphere,
            true,
            true,
            particle_glow_mat,
            false,
            false,
        );

        // 6. Pooled ferret burst particles (`FerretParticles`: `use_colors=true, use_custom=false`),
        //    orchard apples, rail sleepers, and camera-snapped GPU grass (`grass.gdshader`).
        let particle_unshaded_mat: Gd<Material> = mats.particle_unshaded.clone().upcast();
        plan.add_multimesh(
            material_shader_signature(&particle_unshaded_mat),
            PrewarmMeshLayout::ParticleSphere,
            true,
            false,
            particle_unshaded_mat,
            false,
            false,
        );
        let apple_mat: Gd<Material> = mats.apple_red.clone().upcast();
        plan.add_multimesh(
            material_shader_signature(&apple_mat),
            PrewarmMeshLayout::ArrayBox,
            false,
            false,
            apple_mat,
            false,
            false,
        );
        let rail_tie_mat: Gd<Material> = mats.rail_tie.clone().upcast();
        plan.add_multimesh(
            material_shader_signature(&rail_tie_mat),
            PrewarmMeshLayout::ArrayBox,
            false,
            false,
            rail_tie_mat,
            false,
            false,
        );
        for gmat in grass_mats {
            plan.add_multimesh(
                material_shader_signature(gmat),
                PrewarmMeshLayout::GrassBlade,
                false,
                false,
                gmat.clone(),
                false,
                false,
            );
        }

        // 7. Signature-deduplicated real MultiMeshes mounted in `IslandWorld` (`WorldDressing`,
        //    `Rails`, `Bridges`, `BatchMM_*`) routed to exact `(COLOR / INSTANCE_CUSTOM)` layouts.
        for (mat, use_colors, casts_shadow) in world_mm_prewarm {
            let sig = material_shader_signature(mat);
            let is_foliage = sig == foliage_sig;
            let uses_vc = signature_uses_vertex_color(sig);
            let layout = if is_foliage {
                PrewarmMeshLayout::FoliageTree
            } else if uses_vc {
                PrewarmMeshLayout::ArrayVertexColor
            } else {
                PrewarmMeshLayout::ArrayBox
            };
            let use_custom = is_foliage;
            let in_probe = is_foliage || uses_vc;
            plan.add_multimesh(
                sig,
                layout,
                *use_colors,
                use_custom,
                mat.clone(),
                *casts_shadow,
                in_probe,
            );
        }

        // 8. Story sticker & print-atlas decal shaders on native `QuadMesh` (`story_decals.rs`).
        match make_story_sticker_material(0, Color::WHITE) {
            Ok(mat) => {
                let up: Gd<Material> = mat.upcast();
                plan.add_mesh(
                    material_shader_signature(&up),
                    PrewarmMeshLayout::PrimitiveQuad,
                    up,
                    false,
                    true,
                );
            }
            Err(err) => godot_warn!("Prewarm skipped story_sticker.gdshader: {err}"),
        }
        match make_story_decal_material([0.0, 0.0, 0.5, 0.25]) {
            Ok(mat) => {
                let up: Gd<Material> = mat.upcast();
                plan.add_mesh(
                    material_shader_signature(&up),
                    PrewarmMeshLayout::PrimitiveQuad,
                    up,
                    false,
                    true,
                );
            }
            Err(err) => godot_warn!("Prewarm skipped story_decal.gdshader: {err}"),
        }

        // Materialize the deduplicated plan into Godot nodes under an unscaled camera-aligned root.
        let mut root = Node3D::new_alloc();
        root.set_name("ShaderPrewarmCluster");
        root.set_physics_interpolation_mode(PhysicsInterpolationMode::OFF);

        let mut meshes_root = Node3D::new_alloc();
        meshes_root.set_name("PrewarmMeshes");
        meshes_root.set_scale(Vector3::splat(PREWARM_CLUSTER_SCALE));
        root.add_child(&meshes_root);

        let box_unit_mesh = mesh_cache.box_unit.clone().upcast::<Mesh>();
        let prim_box = BoxMesh::new_gd().upcast::<Mesh>();
        let prim_quad = QuadMesh::new_gd().upcast::<Mesh>();
        let trophy_mesh = mesh_cache.golden_ferret_trophy.clone().upcast::<Mesh>();
        let tree_pine_mesh = mesh_cache.tree_pine.clone().upcast::<Mesh>();
        let grass_mesh_up = grass_mesh.clone().upcast::<Mesh>();
        let particle_mesh_up = mesh_cache.particle_8x4.clone().upcast::<Mesh>();

        let special_nodes = 2usize; // Skinned person + elevator Label3D
        let total_slots =
            plan.mesh_entries().len() + plan.multimesh_entries().len() + special_nodes;
        let row_center = (total_slots.div_ceil(PREWARM_GRID_COLS) as f32 - 1.0) * 0.5;
        let mut slot_idx = 0usize;

        for entry in plan.mesh_entries() {
            let mesh_ref = match entry.layout {
                PrewarmMeshLayout::ArrayBox => &box_unit_mesh,
                PrewarmMeshLayout::PrimitiveBox => &prim_box,
                PrewarmMeshLayout::PrimitiveQuad => &prim_quad,
                PrewarmMeshLayout::ArrayVertexColor => &trophy_mesh,
                PrewarmMeshLayout::FoliageTree => &tree_pine_mesh,
                PrewarmMeshLayout::GrassBlade => &grass_mesh_up,
                PrewarmMeshLayout::ParticleSphere => &particle_mesh_up,
            };
            spawn_prewarm_mesh(
                &mut meshes_root,
                mesh_ref,
                &entry.item,
                entry.cast_shadow,
                entry.include_in_probe,
                row_center,
                &mut slot_idx,
            );
        }

        for entry in plan.multimesh_entries() {
            let arr_mesh = match entry.layout {
                PrewarmMeshLayout::ArrayBox
                | PrewarmMeshLayout::PrimitiveBox
                | PrewarmMeshLayout::PrimitiveQuad => &mesh_cache.box_unit,
                PrewarmMeshLayout::ArrayVertexColor => &mesh_cache.golden_ferret_trophy,
                PrewarmMeshLayout::FoliageTree => &mesh_cache.tree_pine,
                PrewarmMeshLayout::GrassBlade => grass_mesh,
                PrewarmMeshLayout::ParticleSphere => &mesh_cache.particle_8x4,
            };
            spawn_prewarm_multimesh(
                &mut meshes_root,
                arr_mesh,
                &entry.item,
                entry.cast_shadow,
                entry.use_colors,
                entry.use_custom_data,
                entry.include_in_probe,
                row_center,
                &mut slot_idx,
            );
        }

        // GPU-skinned Skeleton3D + Skin person covering all 4 person surfaces (main + interior probe).
        let mut skinned_prewarm = spawn_skinned_person_node(
            &sample_skinned_person.mesh,
            &sample_skinned_person.skin,
            &sample_skinned_person.skeleton_spec,
        );
        skinned_prewarm.root.set_name("PrewarmSkinnedPerson");
        skinned_prewarm
            .mesh_instance
            .set_cast_shadows_setting(ShadowCastingSetting::ON);
        let skinned_pos = prewarm_grid_local_pos(slot_idx, row_center);
        slot_idx += 1;
        skinned_prewarm
            .root
            .set_position(Vector3::new(skinned_pos[0], skinned_pos[1], skinned_pos[2]));
        meshes_root.add_child(&skinned_prewarm.root);

        // Elevator marquee Label3D (eliminates the +2 `pipeline_surface` stall on first interior floor).
        let label_pos = prewarm_grid_local_pos(slot_idx, row_center);
        let mut label = Label3D::new_alloc();
        label.set_name("PrewarmElevatorLabel");
        label.set_position(Vector3::new(label_pos[0], label_pos[1], label_pos[2]));
        label.set_pixel_size(PREWARM_LABEL_PIXEL_SIZE_LOCAL);
        label.set_font_size(PREWARM_LABEL_FONT_SIZE);
        label.set_horizontal_alignment(HorizontalAlignment::CENTER);
        label.set_vertical_alignment(VerticalAlignment::CENTER);
        label.set_draw_flag(LabelDrawFlags::SHADED, false);
        label.set_draw_flag(LabelDrawFlags::DOUBLE_SIDED, false);
        label.set_modulate(Color::from_rgb(1.0, 0.88, 0.58));
        label.set_outline_size(PREWARM_LABEL_OUTLINE_SIZE);
        label.set_outline_modulate(Color::from_rgb(0.10, 0.08, 0.06));
        label.set_cast_shadows_setting(ShadowCastingSetting::OFF);
        label.set_text("F1");
        meshes_root.add_child(&label);

        // Unscaled ReflectionProbe (default cull_mask matching interior probes) + OmniLight3D
        // positioned 14 cm in front of `PrewarmMeshes` along camera-facing +Z so prewarm meshes
        // sit beyond cubemap `z_near` (5 cm) and the real landing world warms in `1x MSAA` too.
        let warm = Color::from_rgb(
            PREWARM_WARM_RGB[0],
            PREWARM_WARM_RGB[1],
            PREWARM_WARM_RGB[2],
        );
        let mut probe = ReflectionProbe::new_alloc();
        probe.set_name("PrewarmProbe");
        probe.set_position(Vector3::new(0.0, 0.0, PREWARM_PROBE_OFFSET_Z_M));
        probe.set_size(Vector3::splat(PREWARM_PROBE_WORLD_SIZE_M));
        probe.set_update_mode(ProbeUpdateMode::ONCE);
        probe.set_as_interior(true);
        probe.set_enable_box_projection(true);
        probe.set_ambient_mode(AmbientMode::COLOR);
        probe.set_ambient_color(warm);
        probe.set_ambient_color_energy(PREWARM_PROBE_AMBIENT_ENERGY);
        probe.set_intensity(PREWARM_PROBE_INTENSITY);
        probe.set_enable_shadows(false);
        root.add_child(&probe);

        let mut omni_light = OmniLight3D::new_alloc();
        omni_light.set_name("PrewarmOmniFill");
        omni_light.set_position(Vector3::new(0.0, 0.0, PREWARM_PROBE_OFFSET_Z_M));
        omni_light.set_color(warm);
        omni_light.set_param(LightParam::ENERGY, PREWARM_OMNI_ENERGY);
        omni_light.set_param(LightParam::RANGE, PREWARM_OMNI_RANGE_M);
        omni_light.set_shadow(false);
        root.add_child(&omni_light);

        parent.add_child(&root);

        let stats = PrewarmClusterStats {
            unique_palette_signatures: unique_palette_sigs.len(),
            mesh_nodes: plan.mesh_entries().len(),
            multimesh_nodes: plan.multimesh_entries().len(),
            special_nodes,
        };
        Self {
            root,
            omni_light,
            area_light_enabled: false,
            stats,
        }
    }

    /// Position and orient the prewarm cluster directly in front of `cam` so `PrewarmMeshes`
    /// and `PrewarmProbe` face the camera squarely.
    pub fn align_to_camera(&mut self, cam: &Gd<Camera3D>) {
        if !self.root.is_instance_valid()
            || !self.root.is_inside_tree()
            || !cam.is_instance_valid()
            || !cam.is_inside_tree()
        {
            return;
        }
        let tf = cam.get_global_transform();
        let fwd = -tf.basis.col_c();
        let origin = tf.origin + fwd * PREWARM_FORWARD_DIST_M;
        self.root
            .set_global_transform(Transform3D::new(tf.basis, origin));
    }

    /// Switch `PrewarmOmniFill` from point-source (`SIZE = 0.0`) to area-source (`SIZE = 0.35 m`)
    /// matching `world/interiors/builder.rs::make_interior_fill_light` (idempotent).
    pub fn enable_area_omni_size(&mut self) {
        if self.area_light_enabled || !self.omni_light.is_instance_valid() {
            return;
        }
        self.area_light_enabled = true;
        self.omni_light
            .set_param(LightParam::SIZE, PREWARM_OMNI_SIZE_M);
    }

    /// Free the prewarm cluster and every child node cleanly (`0` orphans).
    pub fn shutdown(mut self) {
        if self.root.is_instance_valid() {
            self.root.queue_free();
        }
    }
}

fn spawn_prewarm_mesh(
    parent: &mut Gd<Node3D>,
    mesh: &Gd<Mesh>,
    mat: &Gd<Material>,
    cast_shadow: bool,
    _include_in_probe: bool,
    row_center: f32,
    slot_idx: &mut usize,
) {
    let pos = prewarm_grid_local_pos(*slot_idx, row_center);
    *slot_idx += 1;
    let mut mi = MeshInstance3D::new_alloc();
    mi.set_mesh(mesh);
    mi.set_material_override(mat);
    mi.set_position(Vector3::new(pos[0], pos[1], pos[2]));
    if !cast_shadow {
        mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    }
    parent.add_child(&mi);
}

#[allow(clippy::too_many_arguments)]
fn spawn_prewarm_multimesh(
    parent: &mut Gd<Node3D>,
    mesh: &Gd<ArrayMesh>,
    mat: &Gd<Material>,
    cast_shadow: bool,
    use_colors: bool,
    use_custom_data: bool,
    _include_in_probe: bool,
    row_center: f32,
    slot_idx: &mut usize,
) {
    let mut mm = MultiMesh::new_gd();
    mm.set_transform_format(TransformFormat::TRANSFORM_3D);
    if use_colors {
        mm.set_use_colors(true);
    }
    if use_custom_data {
        mm.set_use_custom_data(true);
    }
    mm.set_mesh(&mesh.clone().upcast::<Mesh>());
    mm.set_instance_count(1);
    mm.set_instance_transform(0, Transform3D::IDENTITY);
    if use_colors {
        mm.set_instance_color(0, Color::WHITE);
    }
    if use_custom_data {
        mm.set_instance_custom_data(0, Color::from_rgba(1.0, 1.0, 1.0, 0.0));
    }

    let pos = prewarm_grid_local_pos(*slot_idx, row_center);
    *slot_idx += 1;
    let mut mmi = MultiMeshInstance3D::new_alloc();
    mmi.set_multimesh(&mm);
    mmi.set_material_override(mat);
    mmi.set_position(Vector3::new(pos[0], pos[1], pos[2]));
    if !cast_shadow {
        mmi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    }
    parent.add_child(&mmi);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn standard_sig(
        transparency_ord: i32,
        shading_mode_ord: i32,
        vertex_color_albedo: bool,
        has_metallic_tex: bool,
        has_clearcoat: bool,
    ) -> MaterialShaderSignature {
        MaterialShaderSignature::Standard {
            transparency_ord,
            cull_mode_ord: 0,
            shading_mode_ord,
            blend_mode_ord: 0,
            vertex_color_albedo,
            vertex_color_srgb: vertex_color_albedo,
            no_depth_test: false,
            triplanar: false,
            has_albedo_tex: false,
            has_normal_map: false,
            has_roughness_tex: false,
            has_metallic_tex,
            has_emission: false,
            has_emission_tex: false,
            has_rim: false,
            has_clearcoat,
            has_backlight: false,
        }
    }

    #[test]
    fn prewarm_plan_deduplicates_signatures_and_upgrades_shadow_and_probe_flags() {
        let mut plan: PrewarmPlan<u32, &'static str> = PrewarmPlan::new();

        // First insert is shadow-OFF, probe-OFF; duplicate with same (sig, layout) upgrades flags.
        assert!(plan.add_mesh(1, PrewarmMeshLayout::ArrayBox, "crystal_cyan", false, false));
        assert!(!plan.add_mesh(
            1,
            PrewarmMeshLayout::ArrayBox,
            "ancient_relic_gold",
            true,
            true
        ));
        // Distinct layout for the same signature stays distinct.
        assert!(plan.add_mesh(
            1,
            PrewarmMeshLayout::PrimitiveBox,
            "ancient_relic_gold_box",
            true,
            true
        ));
        // Distinct signature on same layout stays distinct.
        assert!(plan.add_mesh(2, PrewarmMeshLayout::ArrayBox, "wood_plank", true, true));

        assert_eq!(plan.mesh_entries().len(), 3);
        assert_eq!(plan.mesh_entries()[0].item, "crystal_cyan");
        assert!(plan.mesh_entries()[0].cast_shadow);
        assert!(plan.mesh_entries()[0].include_in_probe);

        // MultiMesh dedup collapses shadow ON/OFF while keeping distinct use_colors/use_custom_data.
        assert!(plan.add_multimesh(
            10,
            PrewarmMeshLayout::FoliageTree,
            false,
            true,
            "shrub_noshadow",
            false,
            false
        ));
        assert!(!plan.add_multimesh(
            10,
            PrewarmMeshLayout::FoliageTree,
            false,
            true,
            "tree_shadow",
            true,
            true
        ));
        assert!(plan.add_multimesh(
            10,
            PrewarmMeshLayout::FoliageTree,
            true,
            true,
            "colored_foliage",
            false,
            false
        ));
        assert_eq!(plan.multimesh_entries().len(), 2);
        assert!(plan.multimesh_entries()[0].cast_shadow);
        assert!(plan.multimesh_entries()[0].include_in_probe);
    }

    #[test]
    fn prewarm_step_transitions_enforce_warm_teardown_settle_and_hard_cap() {
        for tick in 0..PREWARM_POINT_LIGHT_TICKS {
            assert_eq!(
                classify_prewarm_step(tick, 0),
                PrewarmStepAction::WarmPointLight
            );
        }
        for tick in PREWARM_POINT_LIGHT_TICKS..PREWARM_WARM_TICKS {
            assert_eq!(
                classify_prewarm_step(tick, 0),
                PrewarmStepAction::WarmAreaLight
            );
        }
        assert_eq!(
            classify_prewarm_step(PREWARM_WARM_TICKS, 0),
            PrewarmStepAction::TeardownCluster
        );
        for tick in (PREWARM_WARM_TICKS + 1)..(PREWARM_WARM_TICKS + PREWARM_SETTLE_TICKS) {
            assert_eq!(classify_prewarm_step(tick, 0), PrewarmStepAction::Settle);
        }
        assert_eq!(
            classify_prewarm_step(PREWARM_WARM_TICKS + PREWARM_SETTLE_TICKS, 0),
            PrewarmStepAction::Finish
        );
        assert_eq!(
            classify_prewarm_step(PREWARM_WARM_TICKS + PREWARM_SETTLE_TICKS, 4),
            PrewarmStepAction::Settle
        );
        assert_eq!(
            classify_prewarm_step(PREWARM_MAX_TICKS, 4),
            PrewarmStepAction::Finish
        );
    }

    #[test]
    fn probe_layer_filter_keeps_interiors_and_excludes_skyscrapers_and_particles() {
        let opaque_pbr = standard_sig(0, ShadingMode::PER_PIXEL.ord(), false, false, false);
        let glass_alpha = standard_sig(1, ShadingMode::PER_PIXEL.ord(), false, false, true);
        let vc_lit = standard_sig(0, ShadingMode::PER_PIXEL.ord(), true, false, false);
        let skyscraper_met = standard_sig(0, ShadingMode::PER_PIXEL.ord(), false, true, true);
        let particle_unshaded = standard_sig(1, ShadingMode::UNSHADED.ord(), true, false, false);
        let hoard_glow = standard_sig(1, ShadingMode::UNSHADED.ord(), false, false, false);

        assert!(signature_include_in_interior_probe(opaque_pbr));
        assert!(signature_include_in_interior_probe(glass_alpha));
        assert!(signature_include_in_interior_probe(vc_lit));
        assert!(!signature_include_in_interior_probe(skyscraper_met));
        assert!(!signature_include_in_interior_probe(particle_unshaded));
        assert!(!signature_include_in_interior_probe(hoard_glow));
        assert!(signature_uses_vertex_color(vc_lit));
        assert!(!signature_uses_vertex_color(opaque_pbr));
    }

    #[test]
    fn material_key_shadow_policy_matches_transparent_and_glow_keys() {
        assert!(material_key_casts_shadow(MaterialKey::WoodPlank));
        assert!(material_key_casts_shadow(MaterialKey::VertexColorLit));
        assert!(material_key_casts_shadow(MaterialKey::AncientRelicGold));
        assert!(!material_key_casts_shadow(MaterialKey::GlassCyan));
        assert!(!material_key_casts_shadow(MaterialKey::VertexColorGlass));
        assert!(!material_key_casts_shadow(MaterialKey::ParticleUnshaded));
        assert!(!material_key_casts_shadow(MaterialKey::LampGlow));
    }
}
