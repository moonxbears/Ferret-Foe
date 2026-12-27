//! O(1) CSR spatial-hashed building lot pad index for smooth hillside terracing (Godot-free).
//!
//! Blends flat leveled plateaus beneath enterable district buildings and their front entry ramps
//! while respecting road, rail, river, coastline, landmark, and spire pad gates. Units: meters (`_M`),
//! radians (`_RAD`). Zero per-query heap allocations.

use crate::world::map::coastline::{WORLD_D, WORLD_HALF_D, WORLD_HALF_W, WORLD_W, smoothstep};

const PAD_CELL_M: f32 = 40.0;
const PAD_SIDE_MARGIN_M: f32 = 1.6;
const PAD_BACK_MARGIN_M: f32 = 1.6;
const PAD_FRONT_MARGIN_M: f32 = 1.2;
const PAD_FEATHER_M: f32 = 5.5;

/// Pure authored/layout terrace target for one enterable building and its front `+Z` entry ramp.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BuildingPadSpec {
    /// World X center of the building shell in meters.
    pub x: f32,
    /// World Z center of the building shell in meters.
    pub z: f32,
    /// Facing yaw around `+Y` in radians (local `+Z` faces `(sin(yaw), 0, cos(yaw))`).
    pub yaw_rad: f32,
    /// Building shell half-width along local `X` in meters (scaled).
    pub half_w_m: f32,
    /// Building shell half-depth along local `Z` in meters (scaled).
    pub half_d_m: f32,
    /// Front entry ramp horizontal projection along local `+Z` in meters (scaled).
    pub ramp_depth_m: f32,
    /// Desired flat terrace elevation in meters.
    pub target_y_m: f32,
}

#[derive(Debug, Clone, Copy)]
struct IndexedPad {
    x: f32,
    z: f32,
    sin_yaw: f32,
    cos_yaw: f32,
    min_lx: f32,
    max_lx: f32,
    min_lz: f32,
    max_lz: f32,
    max_r_sq: f32,
    target_y_m: f32,
}

/// Compact CSR uniform spatial hash over all enterable building lot pads (`O(1)` lookup).
#[derive(Debug, Clone)]
pub struct BuildingPadIndex {
    cols: usize,
    rows: usize,
    pads: Vec<IndexedPad>,
    cell_offsets: Vec<u32>,
    cell_items: Vec<u32>,
}

impl BuildingPadIndex {
    /// Construct an empty index used before building layouts are collected or in isolated unit tests.
    pub fn empty() -> Self {
        let cols = (WORLD_W / PAD_CELL_M).ceil() as usize;
        let rows = (WORLD_D / PAD_CELL_M).ceil() as usize;
        Self {
            cols,
            rows,
            pads: Vec::new(),
            cell_offsets: vec![0; cols * rows + 1],
            cell_items: Vec::new(),
        }
    }

    /// Pack building lot pad specs into a flat CSR spatial hash grid.
    pub fn build(specs: Vec<BuildingPadSpec>) -> Self {
        let cols = (WORLD_W / PAD_CELL_M).ceil() as usize;
        let rows = (WORLD_D / PAD_CELL_M).ceil() as usize;
        let cell_count = cols * rows;
        let mut buckets: Vec<Vec<u32>> = vec![Vec::new(); cell_count];
        let mut pads = Vec::with_capacity(specs.len());

        let cell_bounds = |min_x: f32, min_z: f32, max_x: f32, max_z: f32| {
            let c0 = (((min_x + WORLD_HALF_W) / PAD_CELL_M).floor() as isize)
                .clamp(0, cols as isize - 1) as usize;
            let c1 = (((max_x + WORLD_HALF_W) / PAD_CELL_M).floor() as isize)
                .clamp(0, cols as isize - 1) as usize;
            let r0 = (((min_z + WORLD_HALF_D) / PAD_CELL_M).floor() as isize)
                .clamp(0, rows as isize - 1) as usize;
            let r1 = (((max_z + WORLD_HALF_D) / PAD_CELL_M).floor() as isize)
                .clamp(0, rows as isize - 1) as usize;
            (c0, c1, r0, r1)
        };

        for (i, s) in specs.into_iter().enumerate() {
            let (sin_yaw, cos_yaw) = s.yaw_rad.sin_cos();
            let min_lx = -(s.half_w_m + PAD_SIDE_MARGIN_M);
            let max_lx = s.half_w_m + PAD_SIDE_MARGIN_M;
            let min_lz = -(s.half_d_m + PAD_BACK_MARGIN_M);
            let max_lz = s.half_d_m + s.ramp_depth_m + PAD_FRONT_MARGIN_M;
            let max_abs_z = max_lz.abs().max(min_lz.abs());
            let reach = max_lx.hypot(max_abs_z) + PAD_FEATHER_M;
            pads.push(IndexedPad {
                x: s.x,
                z: s.z,
                sin_yaw,
                cos_yaw,
                min_lx,
                max_lx,
                min_lz,
                max_lz,
                max_r_sq: reach * reach,
                target_y_m: s.target_y_m,
            });
            let (c0, c1, r0, r1) = cell_bounds(s.x - reach, s.z - reach, s.x + reach, s.z + reach);
            let idx = i as u32;
            for r in r0..=r1 {
                let row = r * cols;
                for c in c0..=c1 {
                    buckets[row + c].push(idx);
                }
            }
        }

        let mut cell_offsets = Vec::with_capacity(cell_count + 1);
        let total_items: usize = buckets.iter().map(Vec::len).sum();
        let mut cell_items = Vec::with_capacity(total_items);
        let mut cursor = 0_u32;
        for bucket in buckets {
            cell_offsets.push(cursor);
            cursor += bucket.len() as u32;
            cell_items.extend_from_slice(&bucket);
        }
        cell_offsets.push(cursor);

        Self {
            cols,
            rows,
            pads,
            cell_offsets,
            cell_items,
        }
    }

    /// Number of indexed building lot pads.
    #[inline]
    pub fn len(&self) -> usize {
        self.pads.len()
    }

    /// Whether the index contains zero pads.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.pads.is_empty()
    }

    #[inline]
    fn cell_slice(&self, x: f32, z: f32) -> &[u32] {
        let c = (((x + WORLD_HALF_W) / PAD_CELL_M).floor() as isize)
            .clamp(0, self.cols as isize - 1) as usize;
        let r = (((z + WORLD_HALF_D) / PAD_CELL_M).floor() as isize)
            .clamp(0, self.rows as isize - 1) as usize;
        let idx = r * self.cols + c;
        let start = self.cell_offsets[idx] as usize;
        let end = self.cell_offsets[idx + 1] as usize;
        &self.cell_items[start..end]
    }

    /// Fast O(1) check returning `true` when at least one building pad bucket overlaps `(x, z)`.
    #[inline]
    pub fn has_nearby(&self, x: f32, z: f32) -> bool {
        !self.cell_items.is_empty() && !self.cell_slice(x, z).is_empty()
    }

    /// Blend terrain elevation `base_h` smoothly onto any nearby building lot plateaus scaled by `lot_gate`.
    pub fn grade_terrain_height(&self, x: f32, z: f32, base_h: f32, lot_gate: f32) -> f32 {
        if lot_gate <= 0.001 || self.cell_items.is_empty() {
            return base_h;
        }
        let items = self.cell_slice(x, z);
        if items.is_empty() {
            return base_h;
        }

        let mut max_w = 0.0_f32;
        let mut weighted_y = 0.0_f32;
        let mut sum_w = 0.0_f32;

        for &idx in items {
            let pad = &self.pads[idx as usize];
            let dx = x - pad.x;
            let dz = z - pad.z;
            if dx * dx + dz * dz >= pad.max_r_sq {
                continue;
            }
            // Exact inverse of `local_to_world_xz(ox, oz, yaw, lx, lz)`.
            let lx = dx * pad.cos_yaw - dz * pad.sin_yaw;
            let lz = dx * pad.sin_yaw + dz * pad.cos_yaw;
            let ox = (pad.min_lx - lx).max(lx - pad.max_lx).max(0.0);
            let oz = (pad.min_lz - lz).max(lz - pad.max_lz).max(0.0);
            let box_d = ox.hypot(oz);
            if box_d >= PAD_FEATHER_M {
                continue;
            }
            let w = smoothstep(PAD_FEATHER_M, 0.0, box_d);
            if w > 0.001 {
                let ew = w * w * w * w;
                weighted_y += pad.target_y_m * ew;
                sum_w += ew;
                if w > max_w {
                    max_w = w;
                }
            }
        }

        if sum_w <= 1.0e-6 || max_w <= 0.001 {
            return base_h;
        }
        let target_y = weighted_y / sum_w;
        base_h + (target_y - base_h) * (max_w * lot_gate)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn local_to_world_xz(ox: f32, oz: f32, yaw_rad: f32, lx: f32, lz: f32) -> [f32; 2] {
        let (s, c) = yaw_rad.sin_cos();
        [ox + lx * c + lz * s, oz - lx * s + lz * c]
    }

    #[test]
    fn flat_plateau_feather_and_lot_gate_match_spec() {
        let yaw = 0.72_f32;
        let pad = BuildingPadSpec {
            x: 100.0,
            z: 200.0,
            yaw_rad: yaw,
            half_w_m: 6.0,
            half_d_m: 5.0,
            ramp_depth_m: 3.0,
            target_y_m: 14.0,
        };
        let index = BuildingPadIndex::build(vec![pad]);
        assert_eq!(index.len(), 1);
        assert!(index.has_nearby(100.0, 200.0));
        assert!(!index.has_nearby(-500.0, -500.0));

        // Center, back margin corner, and front ramp toe margin all hit exact target_y_m.
        for [lx, lz] in [
            [0.0, 0.0],
            [-7.5, -6.5],
            [7.5, 9.1],
            [0.0, 8.0],
        ] {
            let [wx, wz] = local_to_world_xz(pad.x, pad.z, yaw, lx, lz);
            let h = index.grade_terrain_height(wx, wz, 22.0, 1.0);
            assert!((h - 14.0).abs() < 1e-4, "local ({lx},{lz}) h={h} != 14.0");
        }

        // Mid-feather blends smoothly strictly between base_h and target_y_m.
        let [fx, fz] = local_to_world_xz(pad.x, pad.z, yaw, 0.0, 5.0 + 3.0 + PAD_FRONT_MARGIN_M + PAD_FEATHER_M * 0.5);
        let hf = index.grade_terrain_height(fx, fz, 22.0, 1.0);
        assert!(hf > 14.5 && hf < 21.5, "mid-feather hf={hf}");

        // Outside feather preserves base_h untouched.
        let [ox, oz] = local_to_world_xz(pad.x, pad.z, yaw, 0.0, 5.0 + 3.0 + PAD_FRONT_MARGIN_M + PAD_FEATHER_M + 1.0);
        assert!((index.grade_terrain_height(ox, oz, 22.0, 1.0) - 22.0).abs() < 1e-6);

        // lot_gate = 0.0 preserves base_h even at the pad center.
        assert!((index.grade_terrain_height(100.0, 200.0, 22.0, 0.0) - 22.0).abs() < 1e-6);
    }

    #[test]
    fn overlapping_pads_blend_smoothly_and_empty_is_noop() {
        let empty = BuildingPadIndex::empty();
        assert!(empty.is_empty());
        assert!(!empty.has_nearby(0.0, 0.0));
        assert!((empty.grade_terrain_height(0.0, 0.0, 9.5, 1.0) - 9.5).abs() < 1e-6);

        let a = BuildingPadSpec {
            x: 0.0,
            z: 0.0,
            yaw_rad: 0.0,
            half_w_m: 4.0,
            half_d_m: 4.0,
            ramp_depth_m: 2.0,
            target_y_m: 10.0,
        };
        let b = BuildingPadSpec {
            x: 15.0,
            z: 0.0,
            yaw_rad: 0.0,
            half_w_m: 4.0,
            half_d_m: 4.0,
            ramp_depth_m: 2.0,
            target_y_m: 20.0,
        };
        let index = BuildingPadIndex::build(vec![a, b]);
        // At x=7.5 (symmetric 1.9 m outside both 5.6 m plateaus), weighted target_y is 15.0,
        // blended over base_h by smoothstep(5.5, 0.0, 1.9).
        let expected_w = smoothstep(PAD_FEATHER_M, 0.0, 1.9);
        let h_mid_zero = index.grade_terrain_height(7.5, 0.0, 0.0, 1.0);
        assert!(
            (h_mid_zero - 15.0 * expected_w).abs() < 1e-4,
            "expected {}, got {h_mid_zero}",
            15.0 * expected_w
        );
        let h_mid_15 = index.grade_terrain_height(7.5, 0.0, 15.0, 1.0);
        assert!((h_mid_15 - 15.0).abs() < 1e-4, "expected 15.0, got {h_mid_15}");
        assert!((index.grade_terrain_height(0.0, 0.0, 0.0, 1.0) - 10.0).abs() < 1e-4);
        assert!((index.grade_terrain_height(15.0, 0.0, 0.0, 1.0) - 20.0).abs() < 1e-4);
    }
}
