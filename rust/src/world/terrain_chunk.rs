//! Pure-Rust static `400 × 400 m` (`6.25 m` spacing) terrain tile builder and Godot `ArrayMesh` uploader.
//!
//! Replaces procedural chunk-LOD streaming with deterministic static terrain tiles whose padded
//! central-difference normals stay seamless across tile boundaries and whose `2.5 m` downward edge
//! skirts seal every coast and horizon seam.

use crate::world::landmarks::LandmarkId;
use crate::world::map::{IslandMap, WORLD_D, WORLD_HALF_D, WORLD_HALF_W, WORLD_W};
use godot::builtin::{
    PackedInt32Array, PackedVector2Array, PackedVector3Array, VarArray, Vector2, Vector3,
};
use godot::classes::mesh::{ArrayType, PrimitiveType};
use godot::classes::ArrayMesh;
use godot::prelude::*;

/// Width/depth of one static terrain tile in meters.
pub const STATIC_TILE_SIZE_M: f32 = 400.0;
/// Quads per side for each static terrain tile (`64 × 64` quads => `6.25 m` spacing, `65 × 65` samples).
pub const STATIC_TILE_RES: usize = 64;
/// Downward skirt depth in meters hiding seams along static tile boundaries and coastlines.
pub const CHUNK_SKIRT_DEPTH_M: f32 = 2.5;

const TILE_LAND_MAX_HEIGHT_THRESHOLD_M: f32 = -2.5;
const TILE_GRID_X_RANGE: std::ops::Range<i32> = -5..5;
const TILE_GRID_Z_RANGE: std::ops::Range<i32> = -3..3;
const TILE_GRID_W: usize = 10;
const TILE_GRID_D: usize = 6;

const MUSEUM_WEDGE_MIN_FWD_M: f32 = -16.0;
const MUSEUM_WEDGE_MAX_FWD_M: f32 = 1200.0;
const MUSEUM_WEDGE_MIN_AZ_DEG: f32 = -28.0;
const MUSEUM_WEDGE_MAX_AZ_DEG: f32 = 13.5;
const MUSEUM_WEDGE_FAR_FWD_M: f32 = 700.0;
const MUSEUM_WEDGE_FAR_MIN_AZ_DEG: f32 = 2.5;
const MUSEUM_WEDGE_FAR_MAX_AZ_DEG: f32 = 10.5;

/// Godot-free indexed terrain mesh (including optional perimeter skirts) and row-major
/// `HeightMapShape3D` height payload (strictly top-grid samples, excluding skirt vertices).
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

/// Static `400 × 400 m` baked terrain tile ready to save as mesh + `HeightMapShape3D` resources.
#[derive(Debug, Clone)]
pub struct StaticTerrainTile {
    pub tx: i32,
    pub tz: i32,
    pub x0: f32,
    pub z0: f32,
    pub center_x: f32,
    pub center_z: f32,
    pub mesh: TerrainMeshData,
}

/// Canonical two-stage City Art Museum sightline exclusion corridor: preserves the wide
/// `-28.0..+13.5 deg` fan across Urban/Fountain Square/Central Suspension Bridge (`fwd <= 700 m`),
/// then narrows to `+2.5..+10.5 deg` (`700 < fwd < 1200 m`) framing `ObservationDome` (`+6.5 deg`)
/// so NW Megalopolis city blocks remain buildable.
#[inline]
pub fn in_museum_bay_sightline_wedge(x: f32, z: f32) -> bool {
    let mu = LandmarkId::CityArtMuseum.spec();
    let dx = x - mu.x;
    let dz = z - mu.z;
    let fx = mu.yaw.sin();
    let fz = mu.yaw.cos();
    let rx = -mu.yaw.cos();
    let rz = mu.yaw.sin();
    let fwd = dx * fx + dz * fz;
    if fwd <= MUSEUM_WEDGE_MIN_FWD_M || fwd >= MUSEUM_WEDGE_MAX_FWD_M {
        return false;
    }
    let lat = dx * rx + dz * rz;
    let az_deg = lat.atan2(fwd.max(0.01)).to_degrees();
    if fwd <= MUSEUM_WEDGE_FAR_FWD_M {
        az_deg > MUSEUM_WEDGE_MIN_AZ_DEG && az_deg < MUSEUM_WEDGE_MAX_AZ_DEG
    } else {
        az_deg > MUSEUM_WEDGE_FAR_MIN_AZ_DEG && az_deg < MUSEUM_WEDGE_FAR_MAX_AZ_DEG
    }
}

/// Append a downward skirt strip along one ordered edge of top-grid vertex indices.
/// When `flip_winding` is false, `(top0, top1, bot1), (top0, bot1, bot0)` emits Godot CW faces;
/// when true, `(top0, bot1, top1), (top0, bot0, bot1)` flips to face the opposite outward normal.
fn append_skirt_edge(
    positions: &mut Vec<[f32; 3]>,
    normals: &mut Vec<[f32; 3]>,
    uvs: &mut Vec<[f32; 2]>,
    indices: &mut Vec<i32>,
    edge_top_indices: impl IntoIterator<Item = usize>,
    skirt_depth_m: f32,
    flip_winding: bool,
) {
    let mut prev_pair: Option<(i32, i32)> = None;
    for top_idx in edge_top_indices {
        let p = positions[top_idx];
        let n = normals[top_idx];
        let uv = uvs[top_idx];
        let bot_idx = positions.len() as i32;
        positions.push([p[0], p[1] - skirt_depth_m, p[2]]);
        normals.push(n);
        uvs.push(uv);
        let top_i32 = top_idx as i32;
        if let Some((pt, pb)) = prev_pair {
            if flip_winding {
                indices.extend_from_slice(&[pt, bot_idx, top_i32, pt, pb, bot_idx]);
            } else {
                indices.extend_from_slice(&[pt, top_i32, bot_idx, pt, bot_idx, pb]);
            }
        }
        prev_pair = Some((top_i32, bot_idx));
    }
}

/// Sample a `(res_x + 3) x (res_z + 3)` padded height grid so central-difference normals stay
/// seamless across tile borders, emitting indexed CW triangles plus optional downward edge skirts.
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
    skirt_depth_m: f32,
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

    let top_vert_count = gw * gh;
    let skirt_vert_count = if skirt_depth_m > 0.0 {
        2 * gw + 2 * gh
    } else {
        0
    };
    let mut positions = Vec::with_capacity(top_vert_count + skirt_vert_count);
    let mut normals = Vec::with_capacity(top_vert_count + skirt_vert_count);
    let mut uvs = Vec::with_capacity(top_vert_count + skirt_vert_count);
    let mut heights = Vec::with_capacity(top_vert_count);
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

    let skirt_idx_count = if skirt_depth_m > 0.0 {
        (res_x * 2 + res_z * 2) * 6
    } else {
        0
    };
    let mut indices = Vec::with_capacity(res_x * res_z * 6 + skirt_idx_count);
    for iz in 0..res_z {
        for ix in 0..res_x {
            let i00 = (iz * gw + ix) as i32;
            let i10 = i00 + 1;
            let i01 = ((iz + 1) * gw + ix) as i32;
            let i11 = i01 + 1;
            // Godot CW front-face winding viewed from +Y: (p00, p10, p11) and (p00, p11, p01).
            indices.extend_from_slice(&[i00, i10, i11, i00, i11, i01]);
        }
    }

    if skirt_depth_m > 0.0 {
        // North edge (iz = 0, outward -Z), South edge (iz = res_z, outward +Z),
        // West edge (ix = 0, outward -X), East edge (ix = res_x, outward +X).
        append_skirt_edge(
            &mut positions,
            &mut normals,
            &mut uvs,
            &mut indices,
            0..gw,
            skirt_depth_m,
            true,
        );
        let south_base = res_z * gw;
        append_skirt_edge(
            &mut positions,
            &mut normals,
            &mut uvs,
            &mut indices,
            south_base..south_base + gw,
            skirt_depth_m,
            false,
        );
        append_skirt_edge(
            &mut positions,
            &mut normals,
            &mut uvs,
            &mut indices,
            (0..gh).map(|iz| iz * gw),
            skirt_depth_m,
            false,
        );
        append_skirt_edge(
            &mut positions,
            &mut normals,
            &mut uvs,
            &mut indices,
            (0..gh).map(|iz| iz * gw + res_x),
            skirt_depth_m,
            true,
        );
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

/// Build all static `400 × 400 m` (`6.25 m` spacing) terrain tiles covering the island landmass
/// plus a 1-tile coastal collar around every land tile so shorelines have zero edge holes.
pub fn build_static_terrain_tiles(map: &IslandMap) -> Vec<StaticTerrainTile> {
    let mut candidates: Vec<Option<StaticTerrainTile>> =
        Vec::with_capacity(TILE_GRID_W * TILE_GRID_D);
    let mut has_land = [false; TILE_GRID_W * TILE_GRID_D];

    for tz in TILE_GRID_Z_RANGE {
        let iz = (tz - TILE_GRID_Z_RANGE.start) as usize;
        for tx in TILE_GRID_X_RANGE {
            let ix = (tx - TILE_GRID_X_RANGE.start) as usize;
            let x0 = tx as f32 * STATIC_TILE_SIZE_M;
            let z0 = tz as f32 * STATIC_TILE_SIZE_M;
            let mesh = build_terrain_mesh_data(
                map,
                x0,
                z0,
                STATIC_TILE_SIZE_M,
                STATIC_TILE_SIZE_M,
                STATIC_TILE_RES,
                STATIC_TILE_RES,
                0.0,
                CHUNK_SKIRT_DEPTH_M,
            );
            let max_h = mesh
                .heights
                .iter()
                .copied()
                .fold(f32::NEG_INFINITY, f32::max);
            has_land[iz * TILE_GRID_W + ix] = max_h > TILE_LAND_MAX_HEIGHT_THRESHOLD_M;
            candidates.push(Some(StaticTerrainTile {
                tx,
                tz,
                x0,
                z0,
                center_x: x0 + STATIC_TILE_SIZE_M * 0.5,
                center_z: z0 + STATIC_TILE_SIZE_M * 0.5,
                mesh,
            }));
        }
    }

    let mut tiles = Vec::with_capacity(candidates.len());
    for iz in 0..TILE_GRID_D {
        for ix in 0..TILE_GRID_W {
            let keep = has_land_in_neighborhood(&has_land, ix, iz);
            if keep
                && let Some(tile) = candidates[iz * TILE_GRID_W + ix].take()
            {
                tiles.push(tile);
            }
        }
    }
    tiles
}

fn has_land_in_neighborhood(has_land: &[bool; TILE_GRID_W * TILE_GRID_D], ix: usize, iz: usize) -> bool {
    let z0 = iz.saturating_sub(1);
    let z1 = (iz + 1).min(TILE_GRID_D - 1);
    let x0 = ix.saturating_sub(1);
    let x1 = (ix + 1).min(TILE_GRID_W - 1);
    for nz in z0..=z1 {
        for nx in x0..=x1 {
            if has_land[nz * TILE_GRID_W + nx] {
                return true;
            }
        }
    }
    false
}

/// Upload a pure-Rust indexed `TerrainMeshData` buffer into a local-centered Godot `ArrayMesh`.
/// Subtracts `(center_x, 0.0, center_z)` from vertex X/Z so `Tile_{tx}_{tz}` sits at the tile center.
pub fn upload_terrain_mesh(
    data: &TerrainMeshData,
    center_x: f32,
    center_z: f32,
) -> Gd<ArrayMesh> {
    let verts: Vec<Vector3> = data
        .positions
        .iter()
        .map(|p| Vector3::new(p[0] - center_x, p[1], p[2] - center_z))
        .collect();
    let norms: Vec<Vector3> = data
        .normals
        .iter()
        .map(|n| Vector3::new(n[0], n[1], n[2]))
        .collect();
    let uvs: Vec<Vector2> = data
        .uvs
        .iter()
        .map(|uv| Vector2::new(uv[0], uv[1]))
        .collect();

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::landmarks::LANDMARKS;
    use std::collections::HashMap;

    fn tri_cross(a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> [f32; 3] {
        let e1 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let e2 = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        [
            e1[1] * e2[2] - e1[2] * e2[1],
            e1[2] * e2[0] - e1[0] * e2[2],
            e1[0] * e2[1] - e1[1] * e2[0],
        ]
    }

    #[test]
    fn static_tiles_cover_all_landmarks_and_have_valid_heights_normals_and_cw_winding() {
        let map = IslandMap::new();
        let tiles = build_static_terrain_tiles(&map);
        assert!(!tiles.is_empty());

        let gw = STATIC_TILE_RES + 1;
        let expected_heights = gw * gw;
        let expected_verts = expected_heights + 4 * gw;
        let expected_indices = (STATIC_TILE_RES * STATIC_TILE_RES + 4 * STATIC_TILE_RES) * 6;

        let expected_step = STATIC_TILE_SIZE_M / STATIC_TILE_RES as f32;

        for tile in &tiles {
            let m = &tile.mesh;
            assert!((tile.center_x - (tile.x0 + STATIC_TILE_SIZE_M * 0.5)).abs() < 1e-5);
            assert!((tile.center_z - (tile.z0 + STATIC_TILE_SIZE_M * 0.5)).abs() < 1e-5);
            assert!((m.step_x - expected_step).abs() < 1e-5 && (m.step_z - expected_step).abs() < 1e-5);
            assert_eq!(m.heights.len(), expected_heights);
            assert_eq!(m.positions.len(), expected_verts);
            assert_eq!(m.indices.len(), expected_indices);

            for (i, &h) in m.heights.iter().enumerate() {
                assert!(h.is_finite() && (m.positions[i][1] - h).abs() < 1e-6);
                let n = m.normals[i];
                assert!(n[0].is_finite() && n[1].is_finite() && n[2].is_finite());
                let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                assert!((len - 1.0).abs() < 1e-4 && n[1] > 0.0);
            }

            // Check CW upward winding on top grid and CW outward winding on all 4 skirts.
            let top_c = tri_cross(
                m.positions[m.indices[0] as usize],
                m.positions[m.indices[1] as usize],
                m.positions[m.indices[2] as usize],
            );
            assert!(top_c[1] < 0.0, "Tile ({},{}) top tri not CW upward", tile.tx, tile.tz);

            let top_tris = STATIC_TILE_RES * STATIC_TILE_RES;
            let skirt_edges: [(usize, [f32; 3]); 4] = [
                (0, [0.0, 0.0, -1.0]),
                (STATIC_TILE_RES, [0.0, 0.0, 1.0]),
                (STATIC_TILE_RES * 2, [-1.0, 0.0, 0.0]),
                (STATIC_TILE_RES * 3, [1.0, 0.0, 0.0]),
            ];
            for (quad_off, outward) in skirt_edges {
                let base = (top_tris + quad_off) * 6;
                let c = tri_cross(
                    m.positions[m.indices[base] as usize],
                    m.positions[m.indices[base + 1] as usize],
                    m.positions[m.indices[base + 2] as usize],
                );
                let dot = c[0] * outward[0] + c[1] * outward[1] + c[2] * outward[2];
                assert!(dot < 0.0, "Skirt edge outward {outward:?} has CCW winding (dot={dot})");
            }
        }

        // Every one of the 33 landmarks must lie inside a baked static tile.
        for spec in LANDMARKS.iter() {
            let covered = tiles.iter().any(|t| {
                spec.x >= t.x0
                    && spec.x <= t.x0 + STATIC_TILE_SIZE_M
                    && spec.z >= t.z0
                    && spec.z <= t.z0 + STATIC_TILE_SIZE_M
            });
            assert!(
                covered,
                "Landmark {:?} ({}, {}) not covered by any static tile",
                spec.id, spec.x, spec.z
            );
        }
    }

    #[test]
    fn adjacent_static_tiles_share_exact_border_heights_and_normals() {
        let map = IslandMap::new();
        let tiles = build_static_terrain_tiles(&map);
        let by_coord: HashMap<(i32, i32), &StaticTerrainTile> =
            tiles.iter().map(|t| ((t.tx, t.tz), t)).collect();
        let gw = STATIC_TILE_RES + 1;

        for tile in &tiles {
            if let Some(east) = by_coord.get(&(tile.tx + 1, tile.tz)) {
                for iz in 0..gw {
                    let ia = iz * gw + STATIC_TILE_RES;
                    let ib = iz * gw;
                    assert!((tile.mesh.heights[ia] - east.mesh.heights[ib]).abs() < 1e-4);
                    for c in 0..3 {
                        assert!((tile.mesh.normals[ia][c] - east.mesh.normals[ib][c]).abs() < 1e-4);
                    }
                }
            }
            if let Some(south) = by_coord.get(&(tile.tx, tile.tz + 1)) {
                for ix in 0..gw {
                    let ia = STATIC_TILE_RES * gw + ix;
                    let ib = ix;
                    assert!((tile.mesh.heights[ia] - south.mesh.heights[ib]).abs() < 1e-4);
                    for c in 0..3 {
                        assert!((tile.mesh.normals[ia][c] - south.mesh.normals[ib][c]).abs() < 1e-4);
                    }
                }
            }
        }
    }
}
