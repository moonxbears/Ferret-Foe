//! Pure-Rust padded-grid indexed terrain mesh/scatter builder and GDExtension chunk committer.
//!
//! `ChunkBuildData` generation runs strictly on `IslandMap` with zero Godot calls so it executes
//! safely on the background chunk worker thread and tests directly under `cargo test`.

use crate::world::island_map::{
    District, IslandMap, RailTiePlacement, SEA_LEVEL, TERRAIN_CHUNK_SIZE_M, WORLD_D, WORLD_HALF_D,
    WORLD_HALF_W, WORLD_W,
};
use crate::world::materials::MaterialPalette;
use crate::world::mesh_cache::MeshCache;
use godot::builtin::{
    PackedFloat32Array, PackedInt32Array, PackedVector2Array, PackedVector3Array, Transform3D,
    VarArray, Vector2, Vector3,
};
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::mesh::{ArrayType, PrimitiveType};
use godot::classes::multi_mesh::TransformFormat;
use godot::classes::{
    ArrayMesh, CollisionShape3D, HeightMapShape3D, Material, Mesh, MeshInstance3D, MultiMesh,
    MultiMeshInstance3D, Node3D, StaticBody3D,
};
use godot::prelude::*;

/// Width/depth of one terrain chunk in meters (re-exported from `island_map` single source).
pub const CHUNK_SIZE: f32 = TERRAIN_CHUNK_SIZE_M;
/// Quads per chunk side (`20 x 20` quads => `8 m` spacing, `21 x 21` height samples).
pub const CHUNK_RES: usize = 20;

const SCATTER_STEP_M: f32 = 24.0;
const SUBURBAN_HOUSE_HEIGHT_M: f32 = 7.6;
const RAIL_TIE_WIDTH_M: f32 = 4.8;
const RAIL_TIE_HEIGHT_M: f32 = 0.28;
const RAIL_TIE_LENGTH_M: f32 = 12.0;
const TREE_SINK_M: f32 = 0.20;
const HOUSE_SINK_M: f32 = 0.15;

/// Godot-free indexed terrain mesh and row-major `HeightMapShape3D` height payload.
#[derive(Debug, Clone)]
pub struct TerrainMeshData {
    pub res_x: usize,
    pub res_z: usize,
    pub x0: f32,
    pub z0: f32,
    pub step_x: f32,
    pub step_z: f32,
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<i32>,
    /// Row-major `(res_x + 1) * (res_z + 1)` heights ordered `ix + iz * (res_x + 1)`.
    pub heights: Vec<f32>,
}

/// Godot-free transform + optional shader tint for one `MultiMeshInstance3D` scatter item.
#[derive(Debug, Clone, Copy)]
pub struct ScatterInstance {
    pub pos: [f32; 3],
    pub scale: [f32; 3],
    pub yaw_rad: f32,
    pub custom_rgba: [f32; 4],
}

/// Complete Godot-free terrain chunk payload produced off-thread and committed on the main thread.
#[derive(Debug, Clone)]
pub struct ChunkBuildData {
    pub cx: i32,
    pub cz: i32,
    pub mesh: Option<TerrainMeshData>,
    pub pines: Vec<ScatterInstance>,
    pub oaks: Vec<ScatterInstance>,
    pub sub_houses: Vec<ScatterInstance>,
    pub urban_blocks: Vec<ScatterInstance>,
    pub mega_towers: Vec<ScatterInstance>,
    pub rail_ties: Vec<RailTiePlacement>,
}

#[inline]
pub fn world_to_chunk(x: f32, z: f32) -> (i32, i32) {
    let cx = (x / CHUNK_SIZE).floor() as i32;
    let cz = (z / CHUNK_SIZE).floor() as i32;
    (cx, cz)
}

#[inline]
fn hash_f(ix: i32, iz: i32, salt: i32) -> f32 {
    let mut n = ix
        .wrapping_mul(374_761_393)
        .wrapping_add(iz.wrapping_mul(668_265_263))
        .wrapping_add(salt.wrapping_mul(2_246_822_519_u32 as i32));
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    n ^= n >> 16;
    ((n as u32) as f32) / (u32::MAX as f32)
}

/// Sample a `(res_x + 3) x (res_z + 3)` padded height grid so central-difference normals stay
/// seamless across chunk borders with ~76% fewer `IslandMap::height` calls, emitting indexed CW triangles.
#[allow(clippy::too_many_arguments)]
pub fn build_terrain_mesh_data(
    map: &IslandMap,
    x0: f32,
    z0: f32,
    size_x: f32,
    size_z: f32,
    res_x: usize,
    res_z: usize,
    y_offset: f32,
) -> TerrainMeshData {
    let step_x = size_x / res_x as f32;
    let step_z = size_z / res_z as f32;
    let gw = res_x + 1;
    let gh = res_z + 1;
    let pw = res_x + 3;
    let ph = res_z + 3;

    // Padded ring extends one cell outside [x0, x0 + size_x] x [z0, z0 + size_z] on all 4 sides.
    let mut padded = vec![0.0_f32; pw * ph];
    for pz in 0..ph {
        let z = z0 + (pz as f32 - 1.0) * step_z;
        let row = pz * pw;
        for px in 0..pw {
            let x = x0 + (px as f32 - 1.0) * step_x;
            padded[row + px] = map.height(x, z) + y_offset;
        }
    }

    let vert_count = gw * gh;
    let mut positions = Vec::with_capacity(vert_count);
    let mut normals = Vec::with_capacity(vert_count);
    let mut uvs = Vec::with_capacity(vert_count);
    let mut heights = Vec::with_capacity(vert_count);
    let inv_2dx = 1.0 / (2.0 * step_x).max(0.0001);
    let inv_2dz = 1.0 / (2.0 * step_z).max(0.0001);

    for iz in 0..gh {
        let z = z0 + iz as f32 * step_z;
        let v = ((z + WORLD_HALF_D) / WORLD_D).clamp(0.0, 1.0);
        let p_row = (iz + 1) * pw;
        let p_row_d = iz * pw;
        let p_row_u = (iz + 2) * pw;
        for ix in 0..gw {
            let x = x0 + ix as f32 * step_x;
            let u = ((x + WORLD_HALF_W) / WORLD_W).clamp(0.0, 1.0);
            let h = padded[p_row + ix + 1];
            let hl = padded[p_row + ix];
            let hr = padded[p_row + ix + 2];
            let hd = padded[p_row_d + ix + 1];
            let hu = padded[p_row_u + ix + 1];

            let nx = (hl - hr) * inv_2dx;
            let ny = 1.0_f32;
            let nz = (hd - hu) * inv_2dz;
            let inv_len = 1.0 / (nx * nx + ny * ny + nz * nz).sqrt().max(0.0001);

            positions.push([x, h, z]);
            normals.push([nx * inv_len, ny * inv_len, nz * inv_len]);
            uvs.push([u, v]);
            heights.push(h);
        }
    }

    let mut indices = Vec::with_capacity(res_x * res_z * 6);
    for iz in 0..res_z {
        for ix in 0..res_x {
            let i00 = (iz * gw + ix) as i32;
            let i10 = i00 + 1;
            let i01 = ((iz + 1) * gw + ix) as i32;
            let i11 = i01 + 1;
            // Godot CW front-face winding viewed from +Y: (p00, p10, p11) and (p00, p11, p01)
            indices.extend_from_slice(&[i00, i10, i11, i00, i11, i01]);
        }
    }

    TerrainMeshData {
        res_x,
        res_z,
        x0,
        z0,
        step_x,
        step_z,
        positions,
        normals,
        uvs,
        indices,
        heights,
    }
}

/// Build pure-Rust terrain geometry, heightmap data, scatter lists, and pre-bucketed rail ties.
pub fn build_terrain_chunk_data(map: &IslandMap, cx: i32, cz: i32) -> ChunkBuildData {
    let x0 = cx as f32 * CHUNK_SIZE;
    let z0 = cz as f32 * CHUNK_SIZE;

    // Skip far out-of-bounds ocean chunks cleanly.
    if x0 > WORLD_HALF_W + CHUNK_SIZE
        || x0 + CHUNK_SIZE < -WORLD_HALF_W - CHUNK_SIZE
        || z0 > WORLD_HALF_D + CHUNK_SIZE
        || z0 + CHUNK_SIZE < -WORLD_HALF_D - CHUNK_SIZE
    {
        return ChunkBuildData {
            cx,
            cz,
            mesh: None,
            pines: Vec::new(),
            oaks: Vec::new(),
            sub_houses: Vec::new(),
            urban_blocks: Vec::new(),
            mega_towers: Vec::new(),
            rail_ties: Vec::new(),
        };
    }

    let mesh = build_terrain_mesh_data(map, x0, z0, CHUNK_SIZE, CHUNK_SIZE, CHUNK_RES, CHUNK_RES, 0.0);

    let mut pines = Vec::new();
    let mut oaks = Vec::new();
    let mut sub_houses = Vec::new();
    let mut urban_blocks = Vec::new();
    let mut mega_towers = Vec::new();

    let count = (CHUNK_SIZE / SCATTER_STEP_M) as i32;
    for lz in 0..count {
        for lx in 0..count {
            let gx = cx * 100 + lx;
            let gz = cz * 100 + lz;
            let jx = (hash_f(gx, gz, 1) - 0.5) * 16.0;
            let jz = (hash_f(gx, gz, 2) - 0.5) * 16.0;
            let px = x0 + (lx as f32 + 0.5) * SCATTER_STEP_M + jx;
            let pz = z0 + (lz as f32 + 0.5) * SCATTER_STEP_M + jz;

            if !map.is_land(px, pz) {
                continue;
            }
            let h = map.height(px, pz);
            if h < SEA_LEVEL + 2.4 {
                continue;
            }
            let (rd, rw, _) = map.river_dist(px, pz);
            if rd < rw + 9.0 {
                continue;
            }
            if map.highway_dist(px, pz) < 16.5
                || map.secondary_road_dist(px, pz) < 10.5
                || map.rail_dist(px, pz) < 10.0
                || map.near_landmark_pad(px, pz, 11.0)
                || map.near_bridge(px, pz, 18.0)
                || (px > 810.0 && px < 1260.0 && pz > 60.0 && pz < 290.0)
            {
                continue;
            }

            let roll = hash_f(gx, gz, 3);
            let scale = 0.8 + hash_f(gx, gz, 4) * 0.65;
            let dist = map.district_at(px, pz);

            match dist {
                District::Frontier => {
                    if roll < 0.62 && h < 118.0 {
                        let yaw = hash_f(gx, gz, 11) * std::f32::consts::TAU;
                        let height_var = 0.94 + hash_f(gx, gz, 12) * 0.24;
                        let tint = 0.90 + hash_f(gx, gz, 13) * 0.18;
                        pines.push(ScatterInstance {
                            pos: [px, h - TREE_SINK_M, pz],
                            scale: [scale, scale * height_var, scale],
                            yaw_rad: yaw,
                            custom_rgba: [tint, 0.96 + (tint - 0.99) * 0.5, 0.92, 0.45],
                        });
                    }
                }
                District::Rural | District::Rurban => {
                    if roll < 0.24 {
                        let yaw = hash_f(gx, gz, 11) * std::f32::consts::TAU;
                        let tint = 0.92 + hash_f(gx, gz, 13) * 0.16;
                        oaks.push(ScatterInstance {
                            pos: [px, h - TREE_SINK_M, pz],
                            scale: [scale, scale, scale],
                            yaw_rad: yaw,
                            custom_rgba: [tint, 1.0, 0.90, 0.40],
                        });
                    }
                }
                District::Suburban => {
                    if roll < 0.22 {
                        let w = 8.5 * (0.85 + hash_f(gx, gz, 5) * 0.35);
                        let d = 7.5 * (0.85 + hash_f(gx, gz, 6) * 0.35);
                        let yaw = (hash_f(gx, gz, 7) * 4.0).floor() * std::f32::consts::FRAC_PI_2;
                        sub_houses.push(ScatterInstance {
                            pos: [px, h - HOUSE_SINK_M, pz],
                            scale: [w, SUBURBAN_HOUSE_HEIGHT_M, d],
                            yaw_rad: yaw,
                            custom_rgba: [1.0; 4],
                        });
                    } else if roll > 0.72 {
                        let yaw = hash_f(gx, gz, 11) * std::f32::consts::TAU;
                        let s = scale * 0.9;
                        oaks.push(ScatterInstance {
                            pos: [px, h - TREE_SINK_M, pz],
                            scale: [s, s, s],
                            yaw_rad: yaw,
                            custom_rgba: [0.98, 1.02, 0.92, 0.35],
                        });
                    }
                }
                District::PeriUrban => {
                    if roll < 0.26 {
                        let bh = 7.5 + hash_f(gx, gz, 8) * 6.5;
                        urban_blocks.push(ScatterInstance {
                            pos: [px, h + bh * 0.5, pz],
                            scale: [13.0, bh, 12.0],
                            yaw_rad: 0.0,
                            custom_rgba: [1.0; 4],
                        });
                    }
                }
                District::Urban => {
                    let gx_m = px.rem_euclid(82.0);
                    let gz_m = pz.rem_euclid(82.0);
                    if gx_m > 21.0 && gx_m < 78.0 && gz_m > 21.0 && gz_m < 78.0 && roll < 0.48 {
                        let bh = 12.0 + hash_f(gx, gz, 9) * 20.0;
                        urban_blocks.push(ScatterInstance {
                            pos: [px, h + bh * 0.5, pz],
                            scale: [18.0, bh, 17.0],
                            yaw_rad: 0.0,
                            custom_rgba: [1.0; 4],
                        });
                    }
                }
                District::Megalopolis => {
                    let gx_m = px.rem_euclid(68.0);
                    let gz_m = pz.rem_euclid(68.0);
                    if gx_m > 18.0 && gx_m < 64.0 && gz_m > 18.0 && gz_m < 64.0 && roll < 0.58 {
                        let bh = 32.0 + hash_f(gx, gz, 10) * 68.0;
                        mega_towers.push(ScatterInstance {
                            pos: [px, h + bh * 0.5, pz],
                            scale: [19.0, bh, 19.0],
                            yaw_rad: 0.0,
                            custom_rgba: [1.0; 4],
                        });
                    }
                }
                District::Ocean => {}
            }
        }
    }

    let rail_ties = map.rail_ties_in_chunk(cx, cz).to_vec();

    ChunkBuildData {
        cx,
        cz,
        mesh: Some(mesh),
        pines,
        oaks,
        sub_houses,
        urban_blocks,
        mega_towers,
        rail_ties,
    }
}

/// Upload a pure-Rust indexed `TerrainMeshData` buffer into a Godot `ArrayMesh`.
pub fn upload_terrain_mesh(data: &TerrainMeshData) -> Gd<ArrayMesh> {
    let verts: Vec<Vector3> = data
        .positions
        .iter()
        .map(|p| Vector3::new(p[0], p[1], p[2]))
        .collect();
    let norms: Vec<Vector3> = data
        .normals
        .iter()
        .map(|n| Vector3::new(n[0], n[1], n[2]))
        .collect();
    let uvs: Vec<Vector2> = data.uvs.iter().map(|uv| Vector2::new(uv[0], uv[1])).collect();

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
        ArrayType::TEX_UV.ord() as usize,
        &PackedVector2Array::from(uvs.as_slice()).to_variant(),
    );
    arrays.set(
        ArrayType::INDEX.ord() as usize,
        &PackedInt32Array::from(data.indices.as_slice()).to_variant(),
    );

    let mut mesh = ArrayMesh::new_gd();
    mesh.add_surface_from_arrays(PrimitiveType::TRIANGLES, &arrays);
    mesh
}

fn spawn_scatter_multimesh(
    parent: &mut Gd<Node3D>,
    name: &str,
    mesh: Gd<Mesh>,
    mat: Gd<Material>,
    instances: &[ScatterInstance],
    cast_shadow: bool,
    use_custom_data: bool,
) {
    if instances.is_empty() {
        return;
    }
    let mut mm = MultiMesh::new_gd();
    mm.set_transform_format(TransformFormat::TRANSFORM_3D);
    if use_custom_data {
        mm.set_use_custom_data(true);
    }
    mm.set_mesh(&mesh);
    mm.set_instance_count(instances.len() as i32);
    for (i, inst) in instances.iter().enumerate() {
        let basis = Basis::from_euler(EulerOrder::YXZ, Vector3::new(0.0, inst.yaw_rad, 0.0))
            * Basis::from_scale(Vector3::new(inst.scale[0], inst.scale[1], inst.scale[2]));
        let tf = Transform3D::new(basis, Vector3::new(inst.pos[0], inst.pos[1], inst.pos[2]));
        mm.set_instance_transform(i as i32, tf);
        if use_custom_data {
            let c = inst.custom_rgba;
            mm.set_instance_custom_data(i as i32, Color::from_rgba(c[0], c[1], c[2], c[3]));
        }
    }
    let mut mmi = MultiMeshInstance3D::new_alloc();
    mmi.set_name(name);
    mmi.set_multimesh(&mm);
    mmi.set_material_override(&mat);
    if !cast_shadow {
        mmi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    }
    parent.add_child(&mmi);
}

fn spawn_rail_ties_multimesh(
    parent: &mut Gd<Node3D>,
    mesh: Gd<Mesh>,
    mat: Gd<Material>,
    ties: &[RailTiePlacement],
) {
    if ties.is_empty() {
        return;
    }
    let mut mm = MultiMesh::new_gd();
    mm.set_transform_format(TransformFormat::TRANSFORM_3D);
    mm.set_mesh(&mesh);
    mm.set_instance_count(ties.len() as i32);
    let tie_scale = Vector3::new(RAIL_TIE_WIDTH_M, RAIL_TIE_HEIGHT_M, RAIL_TIE_LENGTH_M);
    for (i, tie) in ties.iter().enumerate() {
        let basis = Basis::from_euler(EulerOrder::YXZ, Vector3::new(0.0, tie.yaw_rad, 0.0))
            * Basis::from_scale(tie_scale);
        let tf = Transform3D::new(basis, Vector3::new(tie.x, tie.y, tie.z));
        mm.set_instance_transform(i as i32, tf);
    }
    let mut mmi = MultiMeshInstance3D::new_alloc();
    mmi.set_name("RailTrackBed");
    mmi.set_multimesh(&mm);
    mmi.set_material_override(&mat);
    mmi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    parent.add_child(&mmi);
}

/// Commit a worker-generated `ChunkBuildData` into Godot nodes on the main thread using cached meshes
/// and shared canonical shaders/materials (`HeightMapShape3D` centered at chunk midpoint).
pub fn commit_terrain_chunk(
    data: &ChunkBuildData,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name(&format!("Chunk_{}_{}", data.cx, data.cz));

    let Some(mesh_data) = data.mesh.as_ref() else {
        return root;
    };

    let mesh = upload_terrain_mesh(mesh_data);
    let mut mi = MeshInstance3D::new_alloc();
    mi.set_name("TerrainMesh");
    mi.set_mesh(&mesh);
    mi.set_material_override(&mats.terrain);
    root.add_child(&mi);

    let mut body = StaticBody3D::new_alloc();
    body.set_name("TerrainBody");
    let mut shape = HeightMapShape3D::new_gd();
    shape.set_map_width((mesh_data.res_x + 1) as i32);
    shape.set_map_depth((mesh_data.res_z + 1) as i32);
    shape.set_map_data(&PackedFloat32Array::from(mesh_data.heights.as_slice()));
    let mut col = CollisionShape3D::new_alloc();
    col.set_shape(&shape);
    col.set_position(Vector3::new(
        mesh_data.x0 + CHUNK_SIZE * 0.5,
        0.0,
        mesh_data.z0 + CHUNK_SIZE * 0.5,
    ));
    col.set_scale(Vector3::new(mesh_data.step_x, 1.0, mesh_data.step_z));
    body.add_child(&col);
    root.add_child(&body);

    let foliage_mat: Gd<Material> = mats.foliage_shader_mat.clone().upcast();
    spawn_scatter_multimesh(
        &mut root,
        "PineTrees",
        mesh_cache.tree_pine.clone().upcast(),
        foliage_mat.clone(),
        &data.pines,
        false,
        true,
    );
    spawn_scatter_multimesh(
        &mut root,
        "OakTrees",
        mesh_cache.tree_oak.clone().upcast(),
        foliage_mat,
        &data.oaks,
        false,
        true,
    );
    spawn_scatter_multimesh(
        &mut root,
        "SubHouses",
        mesh_cache.sub_house.clone().upcast(),
        mats.vertex_color_lit.clone().upcast(),
        &data.sub_houses,
        true,
        false,
    );
    spawn_scatter_multimesh(
        &mut root,
        "UrbanMidrises",
        mesh_cache.box_unit.clone().upcast(),
        mats.brick.clone().upcast(),
        &data.urban_blocks,
        true,
        false,
    );
    spawn_scatter_multimesh(
        &mut root,
        "MegaTowers",
        mesh_cache.box_unit.clone().upcast(),
        mats.skyscraper_glass.clone().upcast(),
        &data.mega_towers,
        true,
        false,
    );
    spawn_rail_ties_multimesh(
        &mut root,
        mesh_cache.box_unit.clone().upcast(),
        mats.steel_dark.clone().upcast(),
        &data.rail_ties,
    );

    root
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn padded_grid_mesh_counts_winding_and_border_parity() {
        let map = IslandMap::new();
        let x0 = -3.0 * CHUNK_SIZE;
        let z0 = -2.0 * CHUNK_SIZE;
        let a = build_terrain_mesh_data(&map, x0, z0, CHUNK_SIZE, CHUNK_SIZE, CHUNK_RES, CHUNK_RES, 0.0);
        let b = build_terrain_mesh_data(
            &map,
            x0 + CHUNK_SIZE,
            z0,
            CHUNK_SIZE,
            CHUNK_SIZE,
            CHUNK_RES,
            CHUNK_RES,
            0.0,
        );

        let gw = CHUNK_RES + 1;
        assert_eq!(a.positions.len(), gw * gw);
        assert_eq!(a.normals.len(), gw * gw);
        assert_eq!(a.uvs.len(), gw * gw);
        assert_eq!(a.heights.len(), gw * gw);
        assert_eq!(a.indices.len(), CHUNK_RES * CHUNK_RES * 6);

        for (i, pos) in a.positions.iter().enumerate() {
            assert!((pos[1] - a.heights[i]).abs() < 1e-6);
            let n = a.normals[i];
            let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            assert!((len - 1.0).abs() < 1e-4 && n[1] > 0.0);
        }

        // Verify shared seam vertices and normals match between adjacent chunks.
        for iz in 0..gw {
            let ia = iz * gw + CHUNK_RES;
            let ib = iz * gw;
            assert!((a.heights[ia] - b.heights[ib]).abs() < 1e-5);
            for c in 0..3 {
                assert!((a.normals[ia][c] - b.normals[ib][c]).abs() < 1e-5);
            }
        }
    }

    #[test]
    fn chunk_build_data_uses_rail_buckets_and_skips_oob() {
        let map = IslandMap::new();
        let oob = build_terrain_chunk_data(&map, 50, 50);
        assert!(oob.mesh.is_none());
        assert!(oob.rail_ties.is_empty());

        let (&(cx, cz), expected_ties) = map
            .rail_tie_buckets
            .iter()
            .next()
            .expect("Expected at least one rail tie bucket");
        let chunk = build_terrain_chunk_data(&map, cx, cz);
        assert!(chunk.mesh.is_some());
        assert_eq!(chunk.rail_ties.len(), expected_ties.len());
    }
}
