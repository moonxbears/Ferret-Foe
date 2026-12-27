//! Stylized 3-ring camera-snapped GPU grass blade-clump geometry (pure Rust) and thin Godot controller.
//!
//! Renders a lush, far-reaching (`240 m` radius) opaque grass carpet in exactly 3 `MultiMeshInstance3D`
//! draw calls (`ShadowCastingSetting::OFF`, ZERO alpha-test/blend overdraw, ZERO per-frame buffer
//! uploads, ZERO per-frame heap allocations).

use crate::world::grass_maps::{HEIGHT_MAP_H_PX, HEIGHT_MAP_STEP_M, HEIGHT_MAP_W_PX};
use crate::world::map::{SEA_LEVEL, WORLD_HALF_D, WORLD_HALF_W};
use crate::world::materials::MaterialPalette;
use godot::builtin::{
    Aabb, Color, PackedColorArray, PackedFloat32Array, PackedInt32Array, PackedVector2Array,
    PackedVector3Array, StringName, VarArray, Variant, Vector2, Vector3,
};
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::mesh::{ArrayType, PrimitiveType};
use godot::classes::multi_mesh::TransformFormat;
use godot::classes::{
    ArrayMesh, Material, MultiMesh, MultiMeshInstance3D, Node3D, RenderingServer, ShaderMaterial,
};
use godot::meta::ToGodot;
use godot::obj::{EngineEnum, Gd, NewAlloc, NewGd, Singleton};

/// SQRT(3) used to align hex-staggered ring snap periods so world lattice cells never swim.
const SQRT_3: f32 = 1.732_050_8;

// Interlocking ring fade bands, organic warp/jitter margins, explicit lattice spans, and hex snap steps (meters).
const RING0_LATTICE_M: [f32; 2] = [0.0, 40.0];
const RING0_INNER_M: [f32; 2] = [0.0, 0.0];
const RING0_INNER_WARP_M: f32 = 0.0;
const RING0_INNER_JITTER_M: f32 = 0.0;
const RING0_OUTER_M: [f32; 2] = [19.0, 31.0];
const RING0_OUTER_WARP_M: f32 = 4.5;
const RING0_OUTER_JITTER_M: f32 = 4.5;
const RING0_SNAP_X_M: f32 = 0.62;
const RING0_BLADE_SCALE: f32 = 1.00;
const RING0_REJECT_BACK_M: f32 = 6.5;

const RING1_LATTICE_M: [f32; 2] = [10.0, 112.0];
const RING1_INNER_M: [f32; 2] = [18.0, 30.0];
const RING1_INNER_WARP_M: f32 = 4.5;
const RING1_INNER_JITTER_M: f32 = 4.5;
const RING1_OUTER_M: [f32; 2] = [64.0, 92.0];
const RING1_OUTER_WARP_M: f32 = 10.0;
const RING1_OUTER_JITTER_M: f32 = 10.0;
const RING1_SNAP_X_M: f32 = 1.60;
const RING1_BLADE_SCALE: f32 = 1.08;
const RING1_REJECT_BACK_M: f32 = 12.0;

const RING2_LATTICE_M: [f32; 2] = [42.0, 255.0];
const RING2_INNER_M: [f32; 2] = [62.0, 90.0];
const RING2_INNER_WARP_M: f32 = 10.0;
const RING2_INNER_JITTER_M: f32 = 10.0;
const RING2_OUTER_M: [f32; 2] = [145.0, 215.0];
const RING2_OUTER_WARP_M: f32 = 20.0;
const RING2_OUTER_JITTER_M: f32 = 20.0;
const RING2_SNAP_X_M: f32 = 3.40;
const RING2_BLADE_SCALE: f32 = 1.24;
const RING2_REJECT_BACK_M: f32 = 18.0;

const RING_AABB_MIN_Y_M: f32 = -80.0;
const RING_AABB_MAX_Y_M: f32 = 220.0;
const RING_AABB_PAD_XZ_M: f32 = 12.0;

/// Godot-free indexed clump mesh buffer for one stylized grass LOD ring.
#[derive(Debug, Clone)]
pub struct GrassClumpMeshData {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    /// `(blade_var, is_wildflower_candidate, stiffness, 1.0)`.
    pub colors: Vec<[f32; 4]>,
    pub indices: Vec<i32>,
}

/// Pure-Rust descriptor for one hex-staggered concentric grass ring.
#[derive(Debug, Clone, Copy)]
pub struct GrassRingSpec {
    pub name: &'static str,
    pub lattice_inner_m: f32,
    pub lattice_outer_m: f32,
    pub inner_start_m: f32,
    pub inner_end_m: f32,
    pub inner_warp_m: f32,
    pub inner_jitter_m: f32,
    pub outer_start_m: f32,
    pub outer_end_m: f32,
    pub outer_warp_m: f32,
    pub outer_jitter_m: f32,
    pub snap_x_m: f32,
    pub snap_z_m: f32,
    pub blade_scale: f32,
    pub reject_back_m: f32,
}

impl GrassRingSpec {
    /// Canonical 3-ring configuration with interlocking warped transitions up to `255 m`.
    pub const ALL: [Self; 3] = [
        Self {
            name: "GrassRing0_Near",
            lattice_inner_m: RING0_LATTICE_M[0],
            lattice_outer_m: RING0_LATTICE_M[1],
            inner_start_m: RING0_INNER_M[0],
            inner_end_m: RING0_INNER_M[1],
            inner_warp_m: RING0_INNER_WARP_M,
            inner_jitter_m: RING0_INNER_JITTER_M,
            outer_start_m: RING0_OUTER_M[0],
            outer_end_m: RING0_OUTER_M[1],
            outer_warp_m: RING0_OUTER_WARP_M,
            outer_jitter_m: RING0_OUTER_JITTER_M,
            snap_x_m: RING0_SNAP_X_M,
            snap_z_m: RING0_SNAP_X_M * SQRT_3,
            blade_scale: RING0_BLADE_SCALE,
            reject_back_m: RING0_REJECT_BACK_M,
        },
        Self {
            name: "GrassRing1_Mid",
            lattice_inner_m: RING1_LATTICE_M[0],
            lattice_outer_m: RING1_LATTICE_M[1],
            inner_start_m: RING1_INNER_M[0],
            inner_end_m: RING1_INNER_M[1],
            inner_warp_m: RING1_INNER_WARP_M,
            inner_jitter_m: RING1_INNER_JITTER_M,
            outer_start_m: RING1_OUTER_M[0],
            outer_end_m: RING1_OUTER_M[1],
            outer_warp_m: RING1_OUTER_WARP_M,
            outer_jitter_m: RING1_OUTER_JITTER_M,
            snap_x_m: RING1_SNAP_X_M,
            snap_z_m: RING1_SNAP_X_M * SQRT_3,
            blade_scale: RING1_BLADE_SCALE,
            reject_back_m: RING1_REJECT_BACK_M,
        },
        Self {
            name: "GrassRing2_Far",
            lattice_inner_m: RING2_LATTICE_M[0],
            lattice_outer_m: RING2_LATTICE_M[1],
            inner_start_m: RING2_INNER_M[0],
            inner_end_m: RING2_INNER_M[1],
            inner_warp_m: RING2_INNER_WARP_M,
            inner_jitter_m: RING2_INNER_JITTER_M,
            outer_start_m: RING2_OUTER_M[0],
            outer_end_m: RING2_OUTER_M[1],
            outer_warp_m: RING2_OUTER_WARP_M,
            outer_jitter_m: RING2_OUTER_JITTER_M,
            snap_x_m: RING2_SNAP_X_M,
            snap_z_m: RING2_SNAP_X_M * SQRT_3,
            blade_scale: RING2_BLADE_SCALE,
            reject_back_m: RING2_REJECT_BACK_M,
        },
    ];
}

#[allow(clippy::too_many_arguments)]
fn push_arched_blade_3tri(
    out: &mut GrassClumpMeshData,
    offset_xz: [f32; 2],
    yaw_rad: f32,
    base_half_w_m: f32,
    mid_half_w_m: f32,
    height_m: f32,
    arch_m: f32,
    blade_var: f32,
    is_flower: bool,
    stiffness: f32,
) {
    let (sy, cy) = yaw_rad.sin_cos();
    let xform = |lx: f32, ly: f32, lz: f32| -> [f32; 3] {
        [
            offset_xz[0] + lx * cy + lz * sy,
            ly,
            offset_xz[1] - lx * sy + lz * cy,
        ]
    };
    let xform_n = |nx: f32, ny: f32, nz: f32| -> [f32; 3] {
        let rx = nx * cy + nz * sy;
        let rz = -nx * sy + nz * cy;
        let inv = 1.0 / (rx * rx + ny * ny + rz * rz).sqrt().max(1e-5);
        [rx * inv, ny * inv, rz * inv]
    };

    let base_idx = out.positions.len() as i32;
    let mid_y = height_m * 0.54;
    let mid_z = arch_m * 0.34;
    out.positions.push(xform(-base_half_w_m, 0.0, 0.0));
    out.positions.push(xform(base_half_w_m, 0.0, 0.0));
    out.positions.push(xform(-mid_half_w_m, mid_y, mid_z));
    out.positions.push(xform(mid_half_w_m, mid_y, mid_z));
    out.positions.push(xform(0.0, height_m, arch_m));

    let n_root = xform_n(0.0, 0.42, 0.91);
    let n_mid = xform_n(0.0, 0.28, 0.96);
    let n_tip = xform_n(0.0, 0.15, 0.99);
    out.normals.push(n_root);
    out.normals.push(n_root);
    out.normals.push(n_mid);
    out.normals.push(n_mid);
    out.normals.push(n_tip);

    out.uvs.push([0.0, 0.0]);
    out.uvs.push([1.0, 0.0]);
    out.uvs.push([0.0, 0.54]);
    out.uvs.push([1.0, 0.54]);
    out.uvs.push([0.5, 1.0]);

    let flower_flag = if is_flower { 1.0 } else { 0.0 };
    let col = [blade_var, flower_flag, stiffness, 1.0];
    for _ in 0..5 {
        out.colors.push(col);
    }

    // Godot CW front-facing triangles facing +Z local.
    out.indices.extend_from_slice(&[
        base_idx,
        base_idx + 3,
        base_idx + 1,
        base_idx,
        base_idx + 2,
        base_idx + 3,
        base_idx + 2,
        base_idx + 4,
        base_idx + 3,
    ]);
}

#[allow(clippy::too_many_arguments)]
fn push_tapered_blade_1tri(
    out: &mut GrassClumpMeshData,
    offset_xz: [f32; 2],
    yaw_rad: f32,
    base_half_w_m: f32,
    height_m: f32,
    arch_m: f32,
    blade_var: f32,
    is_flower: bool,
    stiffness: f32,
) {
    let (sy, cy) = yaw_rad.sin_cos();
    let xform = |lx: f32, ly: f32, lz: f32| -> [f32; 3] {
        [
            offset_xz[0] + lx * cy + lz * sy,
            ly,
            offset_xz[1] - lx * sy + lz * cy,
        ]
    };
    let n = {
        // Exact outward front-face normal for a blade sloping along (0, height_m, arch_m).
        let ny = -arch_m;
        let nz = height_m;
        let inv_l = 1.0 / ny.hypot(nz).max(1e-5);
        let ly = ny * inv_l;
        let lz = nz * inv_l;
        [lz * sy, ly, lz * cy]
    };

    let base_idx = out.positions.len() as i32;
    out.positions.push(xform(-base_half_w_m, 0.0, 0.0));
    out.positions.push(xform(base_half_w_m, 0.0, 0.0));
    out.positions.push(xform(0.0, height_m, arch_m));
    out.normals.push(n);
    out.normals.push(n);
    out.normals.push(n);
    out.uvs.push([0.0, 0.0]);
    out.uvs.push([1.0, 0.0]);
    out.uvs.push([0.5, 1.0]);

    let col = [blade_var, if is_flower { 1.0 } else { 0.0 }, stiffness, 1.0];
    for _ in 0..3 {
        out.colors.push(col);
    }
    out.indices.extend_from_slice(&[base_idx, base_idx + 2, base_idx + 1]);
}

/// Build the near hero clump mesh: 5 fanned arched tapered blades (15 tris, ~0.58 m footprint).
pub fn build_near_clump_mesh() -> GrassClumpMeshData {
    let mut out = GrassClumpMeshData {
        positions: Vec::with_capacity(25),
        normals: Vec::with_capacity(25),
        uvs: Vec::with_capacity(25),
        colors: Vec::with_capacity(25),
        indices: Vec::with_capacity(45),
    };
    let blades: [([f32; 2], f32, f32, f32, f32, f32, f32, bool, f32); 5] = [
        // Blade 0 is the dainty wildflower stem standing slightly proud above plush turf.
        ([0.00, 0.00], 0.15, 0.056, 0.044, 0.38, 0.11, 0.82, true, 0.88),
        ([-0.17, 0.09], 1.18, 0.072, 0.052, 0.28, 0.13, 0.36, false, 1.04),
        ([0.18, 0.11], -1.05, 0.070, 0.050, 0.31, 0.14, 0.60, false, 0.96),
        ([-0.15, -0.16], 2.38, 0.066, 0.048, 0.26, 0.11, 0.24, false, 1.10),
        ([0.16, -0.15], -2.25, 0.074, 0.054, 0.33, 0.15, 0.92, false, 0.86),
    ];
    for (off, yaw, bw, mw, h, arch, var, flw, stiff) in blades {
        push_arched_blade_3tri(&mut out, off, yaw, bw, mw, h, arch, var, flw, stiff);
    }
    out
}

/// Build the mid meadow clump mesh: 4 fanned tapered 1-tri blades (4 tris, ~0.80 m spread).
pub fn build_mid_clump_mesh() -> GrassClumpMeshData {
    let mut out = GrassClumpMeshData {
        positions: Vec::with_capacity(12),
        normals: Vec::with_capacity(12),
        uvs: Vec::with_capacity(12),
        colors: Vec::with_capacity(12),
        indices: Vec::with_capacity(12),
    };
    let blades: [([f32; 2], f32, f32, f32, f32, f32, bool, f32); 4] = [
        ([-0.22, 0.13], 0.30, 0.112, 0.35, 0.10, 0.78, true, 0.94),
        ([0.22, 0.11], 1.85, 0.122, 0.30, 0.11, 0.34, false, 1.04),
        ([0.07, -0.22], -2.10, 0.118, 0.37, 0.12, 0.92, false, 0.88),
        ([-0.19, -0.17], -0.95, 0.108, 0.28, 0.10, 0.52, false, 1.00),
    ];
    for (off, yaw, bw, h, arch, var, flw, stiff) in blades {
        push_tapered_blade_1tri(&mut out, off, yaw, bw, h, arch, var, flw, stiff);
    }
    out
}

/// Build the far horizon clump mesh: 3 soft fanned 1-tri blades (3 tris, ~1.40 m spread).
pub fn build_far_clump_mesh() -> GrassClumpMeshData {
    let mut out = GrassClumpMeshData {
        positions: Vec::with_capacity(9),
        normals: Vec::with_capacity(9),
        uvs: Vec::with_capacity(9),
        colors: Vec::with_capacity(9),
        indices: Vec::with_capacity(9),
    };
    let blades: [([f32; 2], f32, f32, f32, f32, f32, bool, f32); 3] = [
        ([0.00, 0.22], 0.22, 0.44, 0.34, 0.16, 0.60, false, 0.95),
        ([0.26, -0.18], 2.32, 0.48, 0.36, 0.18, 0.84, false, 0.90),
        ([-0.26, -0.14], -1.88, 0.42, 0.30, 0.15, 0.40, false, 0.98),
    ];
    for (off, yaw, bw, h, arch, var, flw, stiff) in blades {
        push_tapered_blade_1tri(&mut out, off, yaw, bw, h, arch, var, flw, stiff);
    }
    out
}

/// Generate hex-staggered `(x, z)` lattice offsets covering `[lattice_inner_m, lattice_outer_m]`.
/// Snap period along Z is `snap_z = snap_x * sqrt(3)` (2 hex rows) so cell parity stays world-locked.
pub fn build_ring_lattice(spec: GrassRingSpec) -> Vec<[f32; 2]> {
    let pad_outer = spec.lattice_outer_m + spec.snap_x_m;
    let pad_inner = (spec.lattice_inner_m - spec.snap_x_m).max(0.0);
    let r_out_sq = pad_outer * pad_outer;
    let r_in_sq = pad_inner * pad_inner;
    let half_row_z = spec.snap_z_m * 0.5;
    let max_ix = (pad_outer / spec.snap_x_m).ceil() as i32;
    let max_iz = (pad_outer / half_row_z).ceil() as i32;

    let mut pts = Vec::new();
    for iz in -max_iz..=max_iz {
        let z = iz as f32 * half_row_z;
        let stagger = if iz & 1 != 0 { spec.snap_x_m * 0.5 } else { 0.0 };
        for ix in -max_ix..=max_ix {
            let x = ix as f32 * spec.snap_x_m + stagger;
            let d_sq = x * x + z * z;
            if d_sq <= r_out_sq && (spec.lattice_inner_m <= 0.0 || d_sq >= r_in_sq) {
                pts.push([x, z]);
            }
        }
    }
    pts
}

fn upload_clump_mesh(data: &GrassClumpMeshData) -> Gd<ArrayMesh> {
    let mut arr = VarArray::new();
    arr.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
    let verts: PackedVector3Array = data
        .positions
        .iter()
        .map(|p| Vector3::new(p[0], p[1], p[2]))
        .collect();
    let norms: PackedVector3Array = data
        .normals
        .iter()
        .map(|n| Vector3::new(n[0], n[1], n[2]))
        .collect();
    let uvs: PackedVector2Array = data.uvs.iter().map(|u| Vector2::new(u[0], u[1])).collect();
    let cols: PackedColorArray = data
        .colors
        .iter()
        .map(|c| Color::from_rgba(c[0], c[1], c[2], c[3]))
        .collect();
    let idxs: PackedInt32Array = data.indices.iter().copied().collect();

    arr.set(ArrayType::VERTEX.ord() as usize, &verts.to_variant());
    arr.set(ArrayType::NORMAL.ord() as usize, &norms.to_variant());
    arr.set(ArrayType::TEX_UV.ord() as usize, &uvs.to_variant());
    arr.set(ArrayType::COLOR.ord() as usize, &cols.to_variant());
    arr.set(ArrayType::INDEX.ord() as usize, &idxs.to_variant());

    let mut mesh = ArrayMesh::new_gd();
    mesh.add_surface_from_arrays(PrimitiveType::TRIANGLES, &arr);
    mesh
}

fn build_ring_material(base_mat: &Gd<ShaderMaterial>, spec: GrassRingSpec) -> Gd<ShaderMaterial> {
    let mut mat = base_mat.duplicate_resource();
    mat.set_shader_parameter(
        "world_half_size",
        &Vector2::new(WORLD_HALF_W, WORLD_HALF_D).to_variant(),
    );
    mat.set_shader_parameter(
        "height_map_size",
        &Vector2::new(HEIGHT_MAP_W_PX as f32, HEIGHT_MAP_H_PX as f32).to_variant(),
    );
    mat.set_shader_parameter("height_map_step_m", &HEIGHT_MAP_STEP_M.to_variant());
    mat.set_shader_parameter(
        "snap_step_xz",
        &Vector2::new(spec.snap_x_m, spec.snap_z_m).to_variant(),
    );
    mat.set_shader_parameter("ring_inner_start", &spec.inner_start_m.to_variant());
    mat.set_shader_parameter("ring_inner_end", &spec.inner_end_m.to_variant());
    mat.set_shader_parameter("ring_inner_warp_m", &spec.inner_warp_m.to_variant());
    mat.set_shader_parameter("ring_inner_jitter_m", &spec.inner_jitter_m.to_variant());
    mat.set_shader_parameter("ring_outer_start", &spec.outer_start_m.to_variant());
    mat.set_shader_parameter("ring_outer_end", &spec.outer_end_m.to_variant());
    mat.set_shader_parameter("ring_outer_warp_m", &spec.outer_warp_m.to_variant());
    mat.set_shader_parameter("ring_outer_jitter_m", &spec.outer_jitter_m.to_variant());
    mat.set_shader_parameter("blade_scale", &spec.blade_scale.to_variant());
    mat.set_shader_parameter("reject_back_m", &spec.reject_back_m.to_variant());
    mat.set_shader_parameter("sea_level", &SEA_LEVEL.to_variant());
    mat
}

/// Thin Godot 3-ring camera-snapped stylized grass controller (3 draw calls total, zero runtime allocs).
pub struct GrassField {
    root: Gd<Node3D>,
    rings: [(Gd<MultiMeshInstance3D>, f32, f32, i32); 3],
    last_snap_xz: [[f32; 2]; 3],
    materials: [Gd<ShaderMaterial>; 3],
    near_mesh: Gd<ArrayMesh>,
    ferret_pos_global: StringName,
    last_ferret_pos: Vector3,
}

impl GrassField {
    /// Mount all 3 concentric grass rings beneath `parent`.
    /// Leaves ring rendering skipped safely only if `base` shader is missing; returns cleanly in headless too.
    pub fn mount(parent: &mut Gd<Node3D>, mats: &MaterialPalette) -> Self {
        let mut root = Node3D::new_alloc();
        root.set_name("GrassField");
        root.set_physics_interpolation_mode(godot::classes::node::PhysicsInterpolationMode::OFF);

        let near_mesh = upload_clump_mesh(&build_near_clump_mesh());
        let mid_mesh = upload_clump_mesh(&build_mid_clump_mesh());
        let far_mesh = upload_clump_mesh(&build_far_clump_mesh());
        let meshes = [near_mesh.clone(), mid_mesh, far_mesh];

        let m0 = build_ring_material(&mats.grass_shader_mat, GrassRingSpec::ALL[0]);
        let m1 = build_ring_material(&mats.grass_shader_mat, GrassRingSpec::ALL[1]);
        let m2 = build_ring_material(&mats.grass_shader_mat, GrassRingSpec::ALL[2]);
        let materials = [m0, m1, m2];

        let build_ring = |spec: GrassRingSpec, mesh: &Gd<ArrayMesh>, mat: &Gd<ShaderMaterial>| {
            let pts = build_ring_lattice(spec);
            let mut buffer = Vec::<f32>::with_capacity(pts.len() * 12);
            for p in &pts {
                // Row-major 3x4 affine identity with (x, 0, z) offset (safe in --headless too).
                buffer.extend_from_slice(&[
                    1.0, 0.0, 0.0, p[0],
                    0.0, 1.0, 0.0, 0.0,
                    0.0, 0.0, 1.0, p[1],
                ]);
            }
            let instance_count = pts.len() as i32;
            let mut mm = MultiMesh::new_gd();
            mm.set_transform_format(TransformFormat::TRANSFORM_3D);
            mm.set_mesh(mesh);
            mm.set_instance_count(instance_count);
            mm.set_buffer(&PackedFloat32Array::from(buffer.as_slice()));

            let r_pad = spec.lattice_outer_m + RING_AABB_PAD_XZ_M;
            mm.set_custom_aabb(Aabb::new(
                Vector3::new(-r_pad, RING_AABB_MIN_Y_M, -r_pad),
                Vector3::new(r_pad * 2.0, RING_AABB_MAX_Y_M - RING_AABB_MIN_Y_M, r_pad * 2.0),
            ));

            let mut mmi = MultiMeshInstance3D::new_alloc();
            mmi.set_name(spec.name);
            mmi.set_multimesh(&mm);
            mmi.set_material_override(mat);
            mmi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
            (mmi, spec.snap_x_m, spec.snap_z_m, instance_count)
        };

        let r0 = build_ring(GrassRingSpec::ALL[0], &meshes[0], &materials[0]);
        let r1 = build_ring(GrassRingSpec::ALL[1], &meshes[1], &materials[1]);
        let r2 = build_ring(GrassRingSpec::ALL[2], &meshes[2], &materials[2]);
        root.add_child(&r0.0);
        root.add_child(&r1.0);
        root.add_child(&r2.0);
        parent.add_child(&root);

        Self {
            root,
            rings: [r0, r1, r2],
            last_snap_xz: [[f32::NAN; 2]; 3],
            materials,
            near_mesh,
            ferret_pos_global: StringName::from("g_ferret_pos"),
            last_ferret_pos: Vector3::new(f32::NAN, f32::NAN, f32::NAN),
        }
    }

    /// Snap all 3 rings onto exact world-locked hex lattice multiples around `cam_pos` and update `g_ferret_pos`.
    pub fn update(&mut self, cam_pos: Vector3, ferret_pos: Vector3) {
        if cam_pos.is_finite() {
            for (idx, (mmi, snap_x, snap_z, _)) in self.rings.iter_mut().enumerate() {
                if !mmi.is_instance_valid() {
                    continue;
                }
                let sx = (cam_pos.x / *snap_x).floor() * *snap_x;
                let sz = (cam_pos.z / *snap_z).floor() * *snap_z;
                let prev = self.last_snap_xz[idx];
                if prev[0] != sx || prev[1] != sz {
                    self.last_snap_xz[idx] = [sx, sz];
                    mmi.set_position(Vector3::new(sx, 0.0, sz));
                }
            }
        }
        if ferret_pos.is_finite()
            && ((ferret_pos - self.last_ferret_pos).length_squared() > 1e-4
                || !self.last_ferret_pos.is_finite())
        {
            self.last_ferret_pos = ferret_pos;
            RenderingServer::singleton()
                .global_shader_parameter_set(&self.ferret_pos_global, &ferret_pos.to_variant());
        }
    }

    /// Adjust visible instance density across the 3 grass rings for mobile/desktop quality tiers.
    pub fn apply_quality_ratios(&mut self, ratios: [f32; 3]) {
        for (idx, (mmi, _, _, base_count)) in self.rings.iter_mut().enumerate() {
            if !mmi.is_instance_valid() {
                continue;
            }
            let ratio = ratios[idx].clamp(0.0, 1.0);
            if ratio <= 0.001 {
                mmi.set_visible(false);
                continue;
            }
            mmi.set_visible(true);
            if let Some(mut mm) = mmi.get_multimesh() {
                if ratio >= 0.999 {
                    mm.set_visible_instance_count(-1);
                } else {
                    let vis = ((*base_count as f32) * ratio).round().clamp(1.0, *base_count as f32)
                        as i32;
                    mm.set_visible_instance_count(vis);
                }
            }
        }
    }

    /// Return the 3 ring materials and near clump mesh so boot prewarm compiles all GPU variants upfront.
    pub fn prewarm_handles(&self) -> (&Gd<ArrayMesh>, [Gd<Material>; 3]) {
        (
            &self.near_mesh,
            [
                self.materials[0].clone().upcast(),
                self.materials[1].clone().upcast(),
                self.materials[2].clone().upcast(),
            ],
        )
    }

    /// Detach and queue-free the grass ring hierarchy during clean shutdown.
    pub fn shutdown(&mut self) {
        if self.root.is_instance_valid() {
            self.root.queue_free();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grass_clump_meshes_match_triangle_budgets_and_flags() {
        let near = build_near_clump_mesh();
        assert_eq!(near.indices.len() / 3, 15);
        assert_eq!(near.positions.len(), 25);
        assert_eq!(near.colors.iter().filter(|c| c[1] > 0.5).count(), 5); // 1 flower blade (5 verts)

        let mid = build_mid_clump_mesh();
        assert_eq!(mid.indices.len() / 3, 4);
        assert_eq!(mid.positions.len(), 12);
        assert_eq!(mid.colors.iter().filter(|c| c[1] > 0.5).count(), 3); // 1 flower blade (3 verts)

        let far = build_far_clump_mesh();
        assert_eq!(far.indices.len() / 3, 3);
        assert_eq!(far.positions.len(), 9);

        // Verify front-face CW winding matches authored blade normals.
        for (name, m) in [("near", &near), ("mid", &mid), ("far", &far)] {
            for tri in m.indices.chunks_exact(3) {
                let a = m.positions[tri[0] as usize];
                let b = m.positions[tri[1] as usize];
                let c = m.positions[tri[2] as usize];
                let na = m.normals[tri[0] as usize];
                let ca = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
                let ba = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                let cross = [
                    ca[1] * ba[2] - ca[2] * ba[1],
                    ca[2] * ba[0] - ca[0] * ba[2],
                    ca[0] * ba[1] - ca[1] * ba[0],
                ];
                let dot = cross[0] * na[0] + cross[1] * na[1] + cross[2] * na[2];
                assert!(dot > 0.0, "{name} triangle failed CW outward winding: dot={dot}");
            }
        }
    }

    #[test]
    fn grass_ring_lattices_cover_240m_with_reasonable_instance_counts() {
        let r0 = build_ring_lattice(GrassRingSpec::ALL[0]);
        let r1 = build_ring_lattice(GrassRingSpec::ALL[1]);
        let r2 = build_ring_lattice(GrassRingSpec::ALL[2]);

        assert!(
            (13_500..=18_000).contains(&r0.len()),
            "ring0 count out of expected band: {}",
            r0.len()
        );
        assert!(
            (16_000..=21_000).contains(&r1.len()),
            "ring1 count out of expected band: {}",
            r1.len()
        );
        assert!(
            (18_000..=24_000).contains(&r2.len()),
            "ring2 count out of expected band: {}",
            r2.len()
        );
        let max_r2 = r2
            .iter()
            .map(|p| p[0].hypot(p[1]))
            .fold(0.0_f32, f32::max);
        assert!(max_r2 >= 253.0, "ring2 must reach full warped 255 m lattice, got {max_r2:.1}");
    }
}
