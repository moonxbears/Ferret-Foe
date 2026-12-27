//! Thin Godot bridge building the baked `WorldDressing` tile scene and deduplicated compound
//! Jolt `StaticBody3D` colliders (`SolidFillerBody`, `COLLISION_LAYER_WORLD`).
//!
//! Uploads distance-culled `MultiMeshInstance3D` batches per `400 × 400 m` tile (`2×2` sub-tile
//! cells for ground cover, `1×1` for trees/rocks/macro filler), recentering each batch's
//! `custom_aabb` at local origin and expanding `visibility_range_end` by the batch 3D bounding
//! radius. Casts shadows only on single trees (`Pine`/`Oak`); bushes, ground cover, and macro
//! filler stay `ShadowCastingSetting::OFF`. Also emits one consolidated `StaticBody3D`
//! (`SolidFillerBody`) per tile containing unscaled quantized `BoxShape3D`/`CylinderShape3D`
//! primitives matching exact mesh geometry (walkable decks flush, gazebo `+Z` doorway open,
//! shared sub-resource pool across the whole island).

use crate::physics::tuning::COLLISION_LAYER_WORLD;
use crate::world::catalog::defs::{
    TREE_PLANTER_OUTER_W_M, TREE_PLANTER_SKIRT_BOTTOM_M, TREE_PLANTER_WALL_H_M,
};
use crate::world::catalog::outdoor_meshes::build_tree_planter_buffer;
use crate::world::dressing::spatial::is_natural_tree_ground;
use crate::world::dressing::{DressingInstance, DressingKind, WorldDressingLayout};
use crate::world::map::IslandMap;
use crate::world::materials::MaterialPalette;
use crate::world::mesh_cache::MeshCache;
use crate::world::terrain_chunk::STATIC_TILE_SIZE_M;
use godot::builtin::{Aabb, Basis, EulerOrder, PackedFloat32Array, Vector3};
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::multi_mesh::TransformFormat;
use godot::classes::{
    ArrayMesh, BoxShape3D, CollisionShape3D, CylinderShape3D, Material, MultiMesh,
    MultiMeshInstance3D, Node3D, Shape3D, StaticBody3D,
};
use godot::obj::{Gd, NewAlloc, NewGd};
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, FRAC_PI_8, TAU};
use std::sync::OnceLock;

/// Quantization bucket step (meters) for deduplicating `Shape3D` sub-resources across tiles.
const SHAPE_QUANT_STEP_M: f32 = 0.05;
const TREE_PLANTER_VIS_RANGE_M: f32 = 420.0;

/// Canonical unscaled box collider matching [`CatalogAssetId::TreePlanter`] masonry bounds.
pub const TREE_PLANTER_COLLIDER: LocalColliderSpec = LocalColliderSpec {
    pos: [0.0, (TREE_PLANTER_WALL_H_M + TREE_PLANTER_SKIRT_BOTTOM_M) * 0.5, 0.0],
    yaw_rad: 0.0,
    shape: LocalColliderShape::Box([
        TREE_PLANTER_OUTER_W_M,
        TREE_PLANTER_WALL_H_M - TREE_PLANTER_SKIRT_BOTTOM_M,
        TREE_PLANTER_OUTER_W_M,
    ]),
};

/// Pure-Rust primitive shape specification emitted for solid dressing colliders.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LocalColliderShape {
    /// Full unscaled `[sx, sy, sz]` dimensions in meters.
    Box([f32; 3]),
    /// Upright cylinder radius `r` and total height `h` in meters.
    Cylinder { r: f32, h: f32 },
}

/// Single primitive collider in unscaled dressing-local space matching `macro_filler_meshes.rs`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LocalColliderSpec {
    pub pos: [f32; 3],
    pub yaw_rad: f32,
    pub shape: LocalColliderShape,
}

const PINE_COLLIDERS: &[LocalColliderSpec] = &[LocalColliderSpec {
    pos: [0.0, 1.4, 0.0],
    yaw_rad: 0.0,
    shape: LocalColliderShape::Cylinder { r: 0.38, h: 3.2 },
}];

const OAK_COLLIDERS: &[LocalColliderSpec] = &[LocalColliderSpec {
    pos: [0.0, 1.5, 0.0],
    yaw_rad: 0.0,
    shape: LocalColliderShape::Cylinder { r: 0.44, h: 3.4 },
}];

const PINE_GROVE_COLLIDERS: &[LocalColliderSpec] = &[
    LocalColliderSpec {
        pos: [-0.30, 1.75, -0.40],
        yaw_rad: 0.0,
        shape: LocalColliderShape::Cylinder { r: 0.46, h: 3.9 },
    },
    LocalColliderSpec {
        pos: [2.65, 1.65, 1.50],
        yaw_rad: 0.0,
        shape: LocalColliderShape::Cylinder { r: 0.40, h: 3.7 },
    },
    LocalColliderSpec {
        pos: [-2.75, 1.55, 1.85],
        yaw_rad: 0.0,
        shape: LocalColliderShape::Cylinder { r: 0.38, h: 3.5 },
    },
    LocalColliderSpec {
        pos: [0.45, 1.45, -2.70],
        yaw_rad: 0.0,
        shape: LocalColliderShape::Cylinder { r: 0.35, h: 3.3 },
    },
];

const OAK_GROVE_COLLIDERS: &[LocalColliderSpec] = &[
    LocalColliderSpec {
        pos: [0.0, 1.95, -0.35],
        yaw_rad: 0.0,
        shape: LocalColliderShape::Cylinder { r: 0.56, h: 4.3 },
    },
    LocalColliderSpec {
        pos: [2.85, 1.75, 1.25],
        yaw_rad: 0.0,
        shape: LocalColliderShape::Cylinder { r: 0.44, h: 3.9 },
    },
    LocalColliderSpec {
        pos: [-2.75, 1.65, 1.05],
        yaw_rad: 0.0,
        shape: LocalColliderShape::Cylinder { r: 0.42, h: 3.7 },
    },
];

const ORCHARD_ROW_COLLIDERS: &[LocalColliderSpec] = &[
    // Tree 0: (-0.08, -4.60, scale 1.00) + harvest crate (+0.92, +0.52, yaw 0.24)
    LocalColliderSpec {
        pos: [-0.08, 1.45, -4.60],
        yaw_rad: 0.0,
        shape: LocalColliderShape::Cylinder { r: 0.31, h: 3.3 },
    },
    LocalColliderSpec {
        pos: [0.84, 0.08, -4.08],
        yaw_rad: 0.24,
        shape: LocalColliderShape::Box([0.84, 0.72, 0.64]),
    },
    // Tree 1: (0.10, 0.0, scale 1.06) + harvest crate (-0.92, -0.52, yaw -0.32)
    LocalColliderSpec {
        pos: [0.10, 1.55, 0.0],
        yaw_rad: 0.0,
        shape: LocalColliderShape::Cylinder { r: 0.31, h: 3.5 },
    },
    LocalColliderSpec {
        pos: [-0.82, 0.08, -0.52],
        yaw_rad: -0.32,
        shape: LocalColliderShape::Box([0.84, 0.72, 0.64]),
    },
    // Tree 2: (-0.06, 4.60, scale 0.96) + harvest crate (+0.92, +0.52, yaw 0.24)
    LocalColliderSpec {
        pos: [-0.06, 1.40, 4.60],
        yaw_rad: 0.0,
        shape: LocalColliderShape::Cylinder { r: 0.31, h: 3.2 },
    },
    LocalColliderSpec {
        pos: [0.86, 0.08, 5.12],
        yaw_rad: 0.24,
        shape: LocalColliderShape::Box([0.84, 0.72, 0.64]),
    },
];

const BOULDER_COLLIDERS: &[LocalColliderSpec] = &[LocalColliderSpec {
    pos: [0.0, 0.8, 0.0],
    yaw_rad: 0.0,
    shape: LocalColliderShape::Box([2.6, 1.6, 2.3]),
}];

const HEDGEROW_COLLIDERS: &[LocalColliderSpec] = &[LocalColliderSpec {
    pos: [0.0, 1.4, 0.0],
    yaw_rad: 0.0,
    shape: LocalColliderShape::Box([2.8, 2.8, 13.8]),
}];

const GARDEN_BED_COLLIDERS: &[LocalColliderSpec] = &[
    // Raised stone planter bed top flush at +0.68 m (`0.205 + 0.475`).
    LocalColliderSpec {
        pos: [0.0, 0.205, 0.0],
        yaw_rad: 0.0,
        shape: LocalColliderShape::Box([6.10, 0.95, 2.90]),
    },
    // 4 thin trellis posts leaving the overhead arch open.
    LocalColliderSpec {
        pos: [-1.72, 1.22, -0.56],
        yaw_rad: 0.0,
        shape: LocalColliderShape::Box([0.18, 1.50, 0.18]),
    },
    LocalColliderSpec {
        pos: [-1.72, 1.22, 0.56],
        yaw_rad: 0.0,
        shape: LocalColliderShape::Box([0.18, 1.50, 0.18]),
    },
    LocalColliderSpec {
        pos: [1.72, 1.22, -0.56],
        yaw_rad: 0.0,
        shape: LocalColliderShape::Box([0.18, 1.50, 0.18]),
    },
    LocalColliderSpec {
        pos: [1.72, 1.22, 0.56],
        yaw_rad: 0.0,
        shape: LocalColliderShape::Box([0.18, 1.50, 0.18]),
    },
];

const COASTAL_BOAT_COLLIDERS: &[LocalColliderSpec] = &[LocalColliderSpec {
    pos: [0.0, 0.70, 0.0],
    yaw_rad: 0.0,
    shape: LocalColliderShape::Box([2.5, 1.4, 7.6]),
}];

const ROCK_OUTCROP_COLLIDERS: &[LocalColliderSpec] = &[
    LocalColliderSpec {
        pos: [0.0, 0.60, 0.0],
        yaw_rad: 0.0,
        shape: LocalColliderShape::Box([7.6, 3.2, 7.0]),
    },
    LocalColliderSpec {
        pos: [-0.20, 3.40, -0.25],
        yaw_rad: 0.0,
        shape: LocalColliderShape::Cylinder { r: 3.1, h: 2.8 },
    },
];

const COASTAL_CRAG_COLLIDERS: &[LocalColliderSpec] = &[
    LocalColliderSpec {
        pos: [0.0, 0.50, 0.0],
        yaw_rad: 0.0,
        shape: LocalColliderShape::Box([7.2, 3.0, 6.8]),
    },
    LocalColliderSpec {
        pos: [-0.15, 3.05, -0.20],
        yaw_rad: 0.0,
        shape: LocalColliderShape::Cylinder { r: 2.85, h: 2.3 },
    },
];

const HAYSTACK_COLLIDERS: &[LocalColliderSpec] = &[
    LocalColliderSpec {
        pos: [-0.35, 2.0, 0.0],
        yaw_rad: 0.0,
        shape: LocalColliderShape::Box([4.6, 4.0, 3.3]),
    },
    LocalColliderSpec {
        pos: [2.85, 0.85, 0.30],
        yaw_rad: 0.0,
        shape: LocalColliderShape::Box([1.9, 1.7, 3.1]),
    },
    LocalColliderSpec {
        pos: [-3.10, 0.78, -1.15],
        yaw_rad: 0.0,
        shape: LocalColliderShape::Box([1.8, 1.56, 1.8]),
    },
];

const FALLEN_LOG_COLLIDERS: &[LocalColliderSpec] = &[LocalColliderSpec {
    pos: [0.0, 0.55, 0.0],
    yaw_rad: 0.0,
    shape: LocalColliderShape::Box([2.4, 2.3, 9.5]),
}];

const SPLIT_RAIL_FENCE_COLLIDERS: &[LocalColliderSpec] = &[LocalColliderSpec {
    pos: [0.0, 0.72, 0.0],
    yaw_rad: 0.0,
    shape: LocalColliderShape::Box([1.05, 1.56, 13.7]),
}];

const WOODLAND_CAMP_COLLIDERS: &[LocalColliderSpec] = &[
    // Walkable earth base top flush at +0.15 m.
    LocalColliderSpec {
        pos: [0.0, -0.10, 0.0],
        yaw_rad: 0.0,
        shape: LocalColliderShape::Box([8.00, 0.50, 6.00]),
    },
    // Walkable rear timber deck top flush at +0.33 m.
    LocalColliderSpec {
        pos: [-0.55, 0.21, -1.55],
        yaw_rad: 0.0,
        shape: LocalColliderShape::Box([5.80, 0.24, 2.20]),
    },
    // Sheltered firewood rack.
    LocalColliderSpec {
        pos: [-2.45, 0.98, -1.55],
        yaw_rad: 0.0,
        shape: LocalColliderShape::Box([2.05, 1.32, 1.18]),
    },
    // Stone fire ring.
    LocalColliderSpec {
        pos: [0.45, 0.28, 0.72],
        yaw_rad: 0.0,
        shape: LocalColliderShape::Cylinder { r: 1.05, h: 0.50 },
    },
    // Two rustic log benches facing the fire ring.
    LocalColliderSpec {
        pos: [0.45, 0.45, -1.18],
        yaw_rad: 0.0,
        shape: LocalColliderShape::Box([2.10, 0.60, 0.54]),
    },
    LocalColliderSpec {
        pos: [2.35, 0.45, 0.85],
        yaw_rad: -1.25,
        shape: LocalColliderShape::Box([2.10, 0.60, 0.54]),
    },
    // Trail signpost.
    LocalColliderSpec {
        pos: [3.05, 1.38, -1.80],
        yaw_rad: 0.0,
        shape: LocalColliderShape::Box([0.50, 2.50, 0.50]),
    },
];

const HARBOR_CARGO_COLLIDERS: &[LocalColliderSpec] = &[
    // Concrete pad top flush at +0.20 m.
    LocalColliderSpec {
        pos: [0.0, -0.05, 0.0],
        yaw_rad: 0.0,
        shape: LocalColliderShape::Box([7.55, 0.50, 5.15]),
    },
    // Corrugated shipping container.
    LocalColliderSpec {
        pos: [-1.25, 1.48, -0.95],
        yaw_rad: 0.0,
        shape: LocalColliderShape::Box([4.45, 2.56, 2.30]),
    },
    // Stacked wooden crate pallet.
    LocalColliderSpec {
        pos: [2.35, 1.15, -0.92],
        yaw_rad: 0.0,
        shape: LocalColliderShape::Box([2.15, 1.95, 2.15]),
    },
    // Ribbed steel cargo drums.
    LocalColliderSpec {
        pos: [2.52, 0.72, 1.38],
        yaw_rad: 0.0,
        shape: LocalColliderShape::Box([1.70, 1.04, 1.65]),
    },
    // Tarped pallet bundle.
    LocalColliderSpec {
        pos: [-2.12, 0.78, 1.32],
        yaw_rad: 0.0,
        shape: LocalColliderShape::Box([2.25, 1.16, 1.65]),
    },
];

const DRIFTWOOD_DOCK_COLLIDERS: &[LocalColliderSpec] = &[
    // Walkable plank deck slab top flush at +0.755 m (`0.615 + 0.14`).
    LocalColliderSpec {
        pos: [0.0, 0.615, 0.0],
        yaw_rad: 0.0,
        shape: LocalColliderShape::Box([3.92, 0.28, 8.12]),
    },
    // Landward shore abutment.
    LocalColliderSpec {
        pos: [0.0, -0.15, -3.72],
        yaw_rad: 0.0,
        shape: LocalColliderShape::Box([3.95, 1.50, 0.86]),
    },
    // Side wheel-guard curbs.
    LocalColliderSpec {
        pos: [-1.74, 0.84, 0.0],
        yaw_rad: 0.0,
        shape: LocalColliderShape::Box([0.24, 0.18, 7.80]),
    },
    LocalColliderSpec {
        pos: [1.74, 0.84, 0.0],
        yaw_rad: 0.0,
        shape: LocalColliderShape::Box([0.24, 0.18, 7.80]),
    },
    // Harbor lantern post.
    LocalColliderSpec {
        pos: [1.46, 1.60, -2.95],
        yaw_rad: 0.0,
        shape: LocalColliderShape::Box([0.26, 2.00, 0.26]),
    },
    // Waterside mooring bollards.
    LocalColliderSpec {
        pos: [-1.12, 0.98, 3.45],
        yaw_rad: 0.0,
        shape: LocalColliderShape::Cylinder { r: 0.20, h: 0.44 },
    },
    LocalColliderSpec {
        pos: [1.12, 0.98, 3.45],
        yaw_rad: 0.0,
        shape: LocalColliderShape::Cylinder { r: 0.20, h: 0.44 },
    },
];

fn park_gazebo_colliders() -> &'static [LocalColliderSpec] {
    static SPECS: OnceLock<Vec<LocalColliderSpec>> = OnceLock::new();
    SPECS.get_or_init(|| {
        let mut out = Vec::with_capacity(22);
        // Walkable octagonal floor plinth top flush at +0.58 m (`0.13 + 0.45`).
        out.push(LocalColliderSpec {
            pos: [0.0, 0.13, 0.0],
            yaw_rad: 0.0,
            shape: LocalColliderShape::Cylinder { r: 2.95, h: 0.90 },
        });
        // +Z entry steps matching `macro_filler_meshes.rs:731-732`.
        out.push(LocalColliderSpec {
            pos: [0.0, 0.26, 2.86],
            yaw_rad: 0.0,
            shape: LocalColliderShape::Box([1.65, 0.24, 0.52]),
        });
        out.push(LocalColliderSpec {
            pos: [0.0, 0.44, 2.58],
            yaw_rad: 0.0,
            shape: LocalColliderShape::Box([1.55, 0.16, 0.44]),
        });

        let post_r = 2.38_f32;
        let mut corners = [[0.0_f32; 2]; 8];
        for (i, corner) in corners.iter_mut().enumerate() {
            let a = FRAC_PI_8 + (i as f32 / 8.0) * TAU;
            let px = a.cos() * post_r;
            let pz = a.sin() * post_r;
            *corner = [px, pz];
            out.push(LocalColliderSpec {
                pos: [px, 1.91, pz],
                yaw_rad: 0.0,
                shape: LocalColliderShape::Cylinder { r: 0.13, h: 2.66 },
            });
        }

        // 7 balustrade railings; bay i=1 (centered on +Z) remains completely open doorway.
        for i in 0..8 {
            if i == 1 {
                continue;
            }
            let p0 = corners[i];
            let p1 = corners[(i + 1) % 8];
            let mid_x = (p0[0] + p1[0]) * 0.5;
            let mid_z = (p0[1] + p1[1]) * 0.5;
            let dx = p1[0] - p0[0];
            let dz = p1[1] - p0[1];
            let span = dx.hypot(dz);
            let yaw = (-dz).atan2(dx);
            out.push(LocalColliderSpec {
                pos: [mid_x, 1.05, mid_z],
                yaw_rad: yaw,
                shape: LocalColliderShape::Box([span - 0.14, 0.94, 0.18]),
            });
            if matches!(i, 4 | 5 | 6) {
                let len = mid_x.hypot(mid_z).max(1e-4);
                let in_x = mid_x - (mid_x / len) * 0.34;
                let in_z = mid_z - (mid_z / len) * 0.34;
                out.push(LocalColliderSpec {
                    pos: [in_x, 0.81, in_z],
                    yaw_rad: yaw,
                    shape: LocalColliderShape::Box([span - 0.36, 0.46, 0.42]),
                });
            }
        }

        // Overhead roof slab (`y = 3.16..5.60`) leaving generous headroom inside.
        out.push(LocalColliderSpec {
            pos: [0.0, 4.38, 0.0],
            yaw_rad: 0.0,
            shape: LocalColliderShape::Cylinder { r: 3.10, h: 2.44 },
        });
        out
    })
}

fn plaza_fountain_colliders() -> &'static [LocalColliderSpec] {
    static SPECS: OnceLock<Vec<LocalColliderSpec>> = OnceLock::new();
    SPECS.get_or_init(|| {
        let mut out = Vec::with_capacity(7);
        // Stepped lower plinth top flush at +0.18 m (`-0.32 + 0.50`).
        out.push(LocalColliderSpec {
            pos: [0.0, -0.32, 0.0],
            yaw_rad: 0.0,
            shape: LocalColliderShape::Cylinder { r: 3.58, h: 1.00 },
        });
        // 4 perimeter stone benches matching `macro_filler_meshes.rs:982-988`.
        for i in 0..4 {
            let a = FRAC_PI_4 + (i as f32) * FRAC_PI_2;
            out.push(LocalColliderSpec {
                pos: [a.cos() * 2.94, 0.42, a.sin() * 2.94],
                yaw_rad: -a,
                shape: LocalColliderShape::Box([0.56, 0.48, 1.78]),
            });
        }
        // Outer basin drum (`y = 0.18..1.05`) + central tiered pedestal (`y = 1.05..2.90`).
        out.push(LocalColliderSpec {
            pos: [0.0, 0.615, 0.0],
            yaw_rad: 0.0,
            shape: LocalColliderShape::Cylinder { r: 2.52, h: 0.87 },
        });
        out.push(LocalColliderSpec {
            pos: [0.0, 1.975, 0.0],
            yaw_rad: 0.0,
            shape: LocalColliderShape::Cylinder { r: 1.22, h: 1.85 },
        });
        out
    })
}

/// Pure-Rust list of compound collider primitives matching the visual mesh of `kind`.
pub fn local_collider_specs(kind: DressingKind) -> &'static [LocalColliderSpec] {
    match kind {
        DressingKind::Pine => PINE_COLLIDERS,
        DressingKind::Oak => OAK_COLLIDERS,
        DressingKind::PineGrove => PINE_GROVE_COLLIDERS,
        DressingKind::OakGrove => OAK_GROVE_COLLIDERS,
        DressingKind::OrchardRowCluster => ORCHARD_ROW_COLLIDERS,
        DressingKind::Boulder => BOULDER_COLLIDERS,
        DressingKind::HedgerowBelt => HEDGEROW_COLLIDERS,
        DressingKind::GardenTrellisBed => GARDEN_BED_COLLIDERS,
        DressingKind::CoastalBoat => COASTAL_BOAT_COLLIDERS,
        DressingKind::RockOutcrop => ROCK_OUTCROP_COLLIDERS,
        DressingKind::CoastalCrag => COASTAL_CRAG_COLLIDERS,
        DressingKind::HaystackMound => HAYSTACK_COLLIDERS,
        DressingKind::FallenLog => FALLEN_LOG_COLLIDERS,
        DressingKind::SplitRailFenceRun => SPLIT_RAIL_FENCE_COLLIDERS,
        DressingKind::WoodlandTimberCamp => WOODLAND_CAMP_COLLIDERS,
        DressingKind::ParkGazeboPavilion => park_gazebo_colliders(),
        DressingKind::HarborCargoCluster => HARBOR_CARGO_COLLIDERS,
        DressingKind::PlazaKioskFountain => plaza_fountain_colliders(),
        DressingKind::CoastalDriftwoodDock => DRIFTWOOD_DOCK_COLLIDERS,
        DressingKind::Bush
        | DressingKind::GrassTuft
        | DressingKind::Wildflower
        | DressingKind::CattailReed => &[],
    }
}

#[derive(Default)]
struct ShapePool {
    boxes: HashMap<(u32, u32, u32), Gd<BoxShape3D>>,
    cylinders: HashMap<(u32, u32), Gd<CylinderShape3D>>,
}

#[inline]
fn quantize_dim(v: f32) -> (u32, f32) {
    let q = (v / SHAPE_QUANT_STEP_M).round().max(1.0) as u32;
    (q, q as f32 * SHAPE_QUANT_STEP_M)
}

impl ShapePool {
    fn get_box(&mut self, sx: f32, sy: f32, sz: f32) -> (Gd<Shape3D>, f32) {
        let (qx, rx) = quantize_dim(sx);
        let (qy, ry) = quantize_dim(sy);
        let (qz, rz) = quantize_dim(sz);
        let shape = self.boxes.entry((qx, qy, qz)).or_insert_with(|| {
            let mut b = BoxShape3D::new_gd();
            b.set_size(Vector3::new(rx, ry, rz));
            b
        });
        (shape.clone().upcast(), (sy - ry) * 0.5)
    }

    fn get_cylinder(&mut self, r: f32, h: f32) -> (Gd<Shape3D>, f32) {
        let (qr, rr) = quantize_dim(r);
        let (qh, rh) = quantize_dim(h);
        let shape = self.cylinders.entry((qr, qh)).or_insert_with(|| {
            let mut c = CylinderShape3D::new_gd();
            c.set_radius(rr);
            c.set_height(rh);
            c
        });
        (shape.clone().upcast(), (h - rh) * 0.5)
    }
}

fn dressing_mesh_and_mat(
    kind: DressingKind,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<ArrayMesh>, Gd<Material>) {
    let mesh = match kind {
        DressingKind::PineGrove => mesh_cache.macro_pine_grove.clone(),
        DressingKind::OakGrove => mesh_cache.macro_oak_grove.clone(),
        DressingKind::RockOutcrop => mesh_cache.macro_rock_outcrop.clone(),
        DressingKind::CoastalCrag => mesh_cache.macro_coastal_crag.clone(),
        DressingKind::HedgerowBelt => mesh_cache.macro_hedgerow_belt.clone(),
        DressingKind::HaystackMound => mesh_cache.macro_haystack_mound.clone(),
        DressingKind::FallenLog => mesh_cache.macro_fallen_log.clone(),
        DressingKind::SplitRailFenceRun => mesh_cache.macro_split_rail_fence.clone(),
        DressingKind::OrchardRowCluster => mesh_cache.macro_orchard_row.clone(),
        DressingKind::WoodlandTimberCamp => mesh_cache.macro_woodland_camp.clone(),
        DressingKind::ParkGazeboPavilion => mesh_cache.macro_park_gazebo.clone(),
        DressingKind::GardenTrellisBed => mesh_cache.macro_garden_bed.clone(),
        DressingKind::HarborCargoCluster => mesh_cache.macro_harbor_cargo.clone(),
        DressingKind::PlazaKioskFountain => mesh_cache.macro_plaza_fountain.clone(),
        DressingKind::CoastalDriftwoodDock => mesh_cache.macro_driftwood_dock.clone(),
        DressingKind::Pine => mesh_cache.tree_pine.clone(),
        DressingKind::Oak => mesh_cache.tree_oak.clone(),
        DressingKind::Boulder => mesh_cache.boulder_granite.clone(),
        DressingKind::Bush => mesh_cache.bush_cluster.clone(),
        DressingKind::GrassTuft => mesh_cache.grass_tuft.clone(),
        DressingKind::Wildflower => mesh_cache.wildflower_patch.clone(),
        DressingKind::CattailReed => mesh_cache.cattail_reeds.clone(),
        DressingKind::CoastalBoat => mesh_cache.sailboat_moored.clone(),
    };
    let mat: Gd<Material> = if kind.uses_foliage_shader() {
        mats.foliage_shader_mat.clone().upcast()
    } else {
        mats.vertex_color_lit.clone().upcast()
    };
    (mesh, mat)
}

fn append_solid_colliders(
    body: &mut Gd<StaticBody3D>,
    shape_pool: &mut ShapePool,
    inst: &DressingInstance,
    tile_center_x: f32,
    tile_center_z: f32,
    solid_idx: &mut usize,
) {
    let specs = local_collider_specs(inst.kind);
    if specs.is_empty() {
        return;
    }
    let (sy, cy) = inst.yaw_rad.sin_cos();
    for spec in specs {
        let lx = spec.pos[0] * inst.scale_xz;
        let ly = spec.pos[1] * inst.scale_y;
        let lz = spec.pos[2] * inst.scale_xz;
        // Matches Godot YXZ yaw: local +X = (cy, -sy), local +Z = (sy, cy).
        let wx = inst.x + lx * cy + lz * sy;
        let wz = inst.z - lx * sy + lz * cy;
        let (shape, top_align_dy) = match spec.shape {
            LocalColliderShape::Box([bx, by, bz]) => shape_pool.get_box(
                bx * inst.scale_xz,
                by * inst.scale_y,
                bz * inst.scale_xz,
            ),
            LocalColliderShape::Cylinder { r, h } => {
                shape_pool.get_cylinder(r * inst.scale_xz, h * inst.scale_y)
            }
        };

        let mut col = CollisionShape3D::new_alloc();
        col.set_name(&format!("{}_{}", inst.kind.node_name(), *solid_idx));
        col.set_shape(&shape);
        col.set_position(Vector3::new(
            wx - tile_center_x,
            inst.y + ly + top_align_dy,
            wz - tile_center_z,
        ));
        col.set_rotation(Vector3::new(0.0, inst.yaw_rad + spec.yaw_rad, 0.0));
        body.add_child(&col);
        *solid_idx += 1;
    }
}

fn append_tree_planter_collider(
    body: &mut Gd<StaticBody3D>,
    shape_pool: &mut ShapePool,
    inst: &DressingInstance,
    ground_y: f32,
    tile_center_x: f32,
    tile_center_z: f32,
    solid_idx: &mut usize,
) {
    let spec = TREE_PLANTER_COLLIDER;
    let LocalColliderShape::Box([bx, by, bz]) = spec.shape else {
        return;
    };
    let (shape, top_align_dy) = shape_pool.get_box(bx * inst.scale_xz, by, bz * inst.scale_xz);
    let mut col = CollisionShape3D::new_alloc();
    col.set_name(&format!("TreePlanter_{}", *solid_idx));
    col.set_shape(&shape);
    col.set_position(Vector3::new(
        inst.x - tile_center_x,
        ground_y + spec.pos[1] + top_align_dy,
        inst.z - tile_center_z,
    ));
    col.set_rotation(Vector3::new(0.0, inst.yaw_rad, 0.0));
    body.add_child(&col);
    *solid_idx += 1;
}

/// Centered local bounds and bounding-radius-compensated `visibility_range_end` for one batch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CenteredBatchBounds {
    pub local_center: [f32; 3],
    pub half_extents: [f32; 3],
    pub bounding_radius_m: f32,
    pub effective_vis_range_end_m: f32,
}

/// Compute a symmetric origin-centered AABB, 3D bounding radius, and effective
/// `visibility_range_end` so every instance in the batch retains at least `desired_vis_range_m`
/// visibility under Godot 4's AABB-center distance check.
pub fn compute_centered_batch_bounds(
    instance_aabbs: &[([f32; 3], [f32; 3])],
    desired_vis_range_m: f32,
) -> Option<CenteredBatchBounds> {
    if instance_aabbs.is_empty() {
        return None;
    }
    let mut min_pt = [f32::INFINITY; 3];
    let mut max_pt = [f32::NEG_INFINITY; 3];
    for &(imin, imax) in instance_aabbs {
        for axis in 0..3 {
            if !imin[axis].is_finite() || !imax[axis].is_finite() {
                return None;
            }
            min_pt[axis] = min_pt[axis].min(imin[axis]).min(imax[axis]);
            max_pt[axis] = max_pt[axis].max(imin[axis]).max(imax[axis]);
        }
    }
    let local_center = [
        (min_pt[0] + max_pt[0]) * 0.5,
        (min_pt[1] + max_pt[1]) * 0.5,
        (min_pt[2] + max_pt[2]) * 0.5,
    ];
    let half_extents = [
        (max_pt[0] - min_pt[0]) * 0.5,
        (max_pt[1] - min_pt[1]) * 0.5,
        (max_pt[2] - min_pt[2]) * 0.5,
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
    let effective_vis_range_end_m = if desired_vis_range_m > 0.0 {
        desired_vis_range_m + bounding_radius_m
    } else {
        0.0
    };
    Some(CenteredBatchBounds {
        local_center,
        half_extents,
        bounding_radius_m,
        effective_vis_range_end_m,
    })
}

/// Map a world `(x_m, z_m)` position inside tile `(tile_x, tile_z)` to a clamped sub-cell `(qx, qz)`.
pub fn dressing_sub_cell_coords(
    x_m: f32,
    z_m: f32,
    tile_x: i32,
    tile_z: i32,
    divs: usize,
) -> (usize, usize) {
    if divs <= 1 {
        return (0, 0);
    }
    let tile_min_x = tile_x as f32 * STATIC_TILE_SIZE_M;
    let tile_min_z = tile_z as f32 * STATIC_TILE_SIZE_M;
    let cell_size_m = STATIC_TILE_SIZE_M / divs as f32;
    let max_idx = divs as isize - 1;
    let qx = (((x_m - tile_min_x) / cell_size_m).floor() as isize).clamp(0, max_idx) as usize;
    let qz = (((z_m - tile_min_z) / cell_size_m).floor() as isize).clamp(0, max_idx) as usize;
    (qx, qz)
}

/// Emit the canonical `MultiMeshInstance3D` node name for `(kind, qx, qz)`.
pub fn dressing_batch_node_name(kind: DressingKind, qx: usize, qz: usize) -> String {
    if kind.sub_grid_divs() <= 1 {
        kind.node_name().to_string()
    } else {
        format!("{}_{qx}_{qz}", kind.node_name())
    }
}

fn push_tree_planter_instance(
    buffer: &mut Vec<f32>,
    instance_aabbs: &mut Vec<([f32; 3], [f32; 3])>,
    mesh_aabb: Aabb,
    mesh_max_r_xz: f32,
    inst: &DressingInstance,
    ground_y: f32,
    tile_center_x: f32,
    tile_center_z: f32,
) {
    let basis = Basis::from_euler(EulerOrder::YXZ, Vector3::new(0.0, inst.yaw_rad, 0.0))
        .scaled(Vector3::new(inst.scale_xz, 1.0, inst.scale_xz));
    let origin = Vector3::new(inst.x - tile_center_x, ground_y, inst.z - tile_center_z);
    let r0 = basis.rows[0];
    let r1 = basis.rows[1];
    let r2 = basis.rows[2];
    buffer.extend_from_slice(&[
        r0.x, r0.y, r0.z, origin.x, r1.x, r1.y, r1.z, origin.y, r2.x, r2.y, r2.z, origin.z,
    ]);
    let pad_xz = mesh_max_r_xz * inst.scale_xz;
    let imin = [
        origin.x - pad_xz,
        origin.y + mesh_aabb.position.y,
        origin.z - pad_xz,
    ];
    let imax = [
        origin.x + pad_xz,
        origin.y + mesh_aabb.position.y + mesh_aabb.size.y,
        origin.z + pad_xz,
    ];
    instance_aabbs.push((imin, imax));
}

#[allow(clippy::too_many_arguments)]
fn emit_multimesh_node(
    tile_node: &mut Gd<Node3D>,
    name: &str,
    mesh: &Gd<ArrayMesh>,
    mat: &Gd<Material>,
    instance_count: usize,
    use_custom: bool,
    buffer: &mut [f32],
    instance_aabbs: &[([f32; 3], [f32; 3])],
    shadow_setting: ShadowCastingSetting,
    desired_vis_range_m: f32,
) {
    let Some(bounds) = compute_centered_batch_bounds(instance_aabbs, desired_vis_range_m) else {
        return;
    };
    let stride = if use_custom { 16 } else { 12 };
    let [cx, cy, cz] = bounds.local_center;
    for i in 0..instance_count {
        let base = i * stride;
        buffer[base + 3] -= cx;
        buffer[base + 7] -= cy;
        buffer[base + 11] -= cz;
    }

    let [hx, hy, hz] = bounds.half_extents;
    let mut mm = MultiMesh::new_gd();
    mm.set_transform_format(TransformFormat::TRANSFORM_3D);
    mm.set_use_custom_data(use_custom);
    mm.set_mesh(mesh);
    mm.set_instance_count(instance_count as i32);
    mm.set_buffer(&PackedFloat32Array::from(&*buffer));
    mm.set_custom_aabb(Aabb::new(
        Vector3::new(-hx, -hy, -hz),
        Vector3::new(hx * 2.0, hy * 2.0, hz * 2.0),
    ));

    let mut mmi = MultiMeshInstance3D::new_alloc();
    mmi.set_name(name);
    mmi.set_position(Vector3::new(cx, cy, cz));
    mmi.set_multimesh(&mm);
    mmi.set_material_override(mat);
    mmi.set_cast_shadows_setting(shadow_setting);
    mmi.set_visibility_range_end(bounds.effective_vis_range_end_m);
    tile_node.add_child(&mmi);
}

#[allow(clippy::too_many_arguments)]
fn pack_and_emit_batch(
    tile_node: &mut Gd<Node3D>,
    node_name: &str,
    mesh: &Gd<ArrayMesh>,
    mat: &Gd<Material>,
    instances: &[&DressingInstance],
    use_custom: bool,
    mesh_max_r_xz: f32,
    mesh_min_y: f32,
    mesh_max_y: f32,
    center_x: f32,
    center_z: f32,
    shadow_setting: ShadowCastingSetting,
    desired_vis_range_m: f32,
) {
    if instances.is_empty() {
        return;
    }
    let stride = if use_custom { 16 } else { 12 };
    let mut buffer = Vec::<f32>::with_capacity(instances.len() * stride);
    let mut instance_aabbs = Vec::<([f32; 3], [f32; 3])>::with_capacity(instances.len());
    for inst in instances {
        let basis = Basis::from_euler(EulerOrder::YXZ, Vector3::new(0.0, inst.yaw_rad, 0.0))
            .scaled(Vector3::new(inst.scale_xz, inst.scale_y, inst.scale_xz));
        let origin = Vector3::new(inst.x - center_x, inst.y, inst.z - center_z);
        // Pack 3x4 row-major affine matrix matching Godot 4 MultiMesh.buffer so --headless
        // dummy RenderingServer persists transforms (set_instance_transform leaves buffer empty).
        let r0 = basis.rows[0];
        let r1 = basis.rows[1];
        let r2 = basis.rows[2];
        buffer.extend_from_slice(&[
            r0.x, r0.y, r0.z, origin.x, r1.x, r1.y, r1.z, origin.y, r2.x, r2.y, r2.z, origin.z,
        ]);
        if use_custom {
            let c = inst.custom_tint;
            buffer.extend_from_slice(&[c[0], c[1], c[2], c[3]]);
        }
        let pad_xz = mesh_max_r_xz * inst.scale_xz;
        instance_aabbs.push((
            [
                origin.x - pad_xz,
                origin.y + mesh_min_y * inst.scale_y,
                origin.z - pad_xz,
            ],
            [
                origin.x + pad_xz,
                origin.y + mesh_max_y * inst.scale_y,
                origin.z + pad_xz,
            ],
        ));
    }
    emit_multimesh_node(
        tile_node,
        node_name,
        mesh,
        mat,
        instances.len(),
        use_custom,
        &mut buffer,
        &instance_aabbs,
        shadow_setting,
        desired_vis_range_m,
    );
}

#[allow(clippy::too_many_arguments)]
fn emit_kind_batches(
    tile_node: &mut Gd<Node3D>,
    kind: DressingKind,
    tx: i32,
    tz: i32,
    center_x: f32,
    center_z: f32,
    instances: &[DressingInstance],
    mesh: &Gd<ArrayMesh>,
    mat: &Gd<Material>,
) {
    let use_custom = kind.uses_foliage_shader();
    let mesh_aabb = mesh.get_aabb();
    let mesh_max_r_xz = mesh_aabb
        .position
        .x
        .abs()
        .max((mesh_aabb.position.x + mesh_aabb.size.x).abs())
        .hypot(
            mesh_aabb
                .position
                .z
                .abs()
                .max((mesh_aabb.position.z + mesh_aabb.size.z).abs()),
        );
    let mesh_min_y = mesh_aabb.position.y;
    let mesh_max_y = mesh_aabb.position.y + mesh_aabb.size.y;
    // Matches runtime `WorldStreamer::is_always_no_shadow_dressing`.
    let shadow_setting = if matches!(kind, DressingKind::Pine | DressingKind::Oak) {
        ShadowCastingSetting::ON
    } else {
        ShadowCastingSetting::OFF
    };
    let divs = kind.sub_grid_divs();
    let desired_vis_range_m = kind.vis_range_end_m();
    if divs <= 1 {
        let refs: Vec<&DressingInstance> = instances.iter().collect();
        pack_and_emit_batch(
            tile_node,
            kind.node_name(),
            mesh,
            mat,
            &refs,
            use_custom,
            mesh_max_r_xz,
            mesh_min_y,
            mesh_max_y,
            center_x,
            center_z,
            shadow_setting,
            desired_vis_range_m,
        );
        return;
    }

    let mut buckets: Vec<Vec<&DressingInstance>> = vec![Vec::new(); divs * divs];
    for inst in instances {
        let (qx, qz) = dressing_sub_cell_coords(inst.x, inst.z, tx, tz, divs);
        buckets[qz * divs + qx].push(inst);
    }
    for qz in 0..divs {
        for qx in 0..divs {
            let bucket = &buckets[qz * divs + qx];
            if bucket.is_empty() {
                continue;
            }
            let node_name = dressing_batch_node_name(kind, qx, qz);
            pack_and_emit_batch(
                tile_node,
                &node_name,
                mesh,
                mat,
                bucket,
                use_custom,
                mesh_max_r_xz,
                mesh_min_y,
                mesh_max_y,
                center_x,
                center_z,
                shadow_setting,
                desired_vis_range_m,
            );
        }
    }
}

/// Build the tile-bucketed `WorldDressing` `Node3D` containing distance-culled `MultiMeshInstance3D`
/// batches and consolidated `SolidFillerBody` colliders sharing a deduplicated `Shape3D` pool.
pub fn build_world_dressing_scene(
    layout: &WorldDressingLayout,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("WorldDressing");
    let mut shape_pool = ShapePool::default();
    let mut island_map: Option<IslandMap> = None;
    let mut planter_mesh_opt: Option<Gd<ArrayMesh>> = None;

    for (&(tx, tz), kinds) in &layout.tiles {
        let center_x = (tx as f32 + 0.5) * STATIC_TILE_SIZE_M;
        let center_z = (tz as f32 + 0.5) * STATIC_TILE_SIZE_M;

        let mut tile_node = Node3D::new_alloc();
        tile_node.set_name(&format!("DressingTile_{tx}_{tz}"));
        tile_node.set_position(Vector3::new(center_x, 0.0, center_z));

        let mut solid_body: Option<Gd<StaticBody3D>> = None;
        let mut solid_idx = 0usize;
        let mut planter_buffer = Vec::<f32>::new();
        let mut planter_aabbs = Vec::<([f32; 3], [f32; 3])>::new();
        let mut planter_count = 0usize;

        for &kind in &DressingKind::ALL {
            let Some(instances) = kinds.get(&kind) else {
                continue;
            };
            if instances.is_empty() {
                continue;
            }
            let (mesh, mat) = dressing_mesh_and_mat(kind, mats, mesh_cache);
            let add_solid = kind.has_solid_collider();
            if add_solid {
                let is_single_tree = matches!(kind, DressingKind::Pine | DressingKind::Oak);
                let map_ref: Option<&IslandMap> = if is_single_tree {
                    Some(&*island_map.get_or_insert_with(IslandMap::new))
                } else {
                    None
                };
                for inst in instances {
                    let body = solid_body.get_or_insert_with(|| {
                        let mut b = StaticBody3D::new_alloc();
                        b.set_name("SolidFillerBody");
                        b.set_collision_layer(COLLISION_LAYER_WORLD);
                        b
                    });
                    append_solid_colliders(
                        body,
                        &mut shape_pool,
                        inst,
                        center_x,
                        center_z,
                        &mut solid_idx,
                    );
                    if let Some(map) = map_ref
                        && !is_natural_tree_ground(map, inst.x, inst.z)
                    {
                        let pmesh = planter_mesh_opt
                            .get_or_insert_with(|| build_tree_planter_buffer().to_array_mesh());
                        let paabb = pmesh.get_aabb();
                        let p_max_r = paabb
                            .position
                            .x
                            .abs()
                            .max((paabb.position.x + paabb.size.x).abs())
                            .hypot(
                                paabb
                                    .position
                                    .z
                                    .abs()
                                    .max((paabb.position.z + paabb.size.z).abs()),
                            );
                        let ground_y = map.height(inst.x, inst.z);
                        push_tree_planter_instance(
                            &mut planter_buffer,
                            &mut planter_aabbs,
                            paabb,
                            p_max_r,
                            inst,
                            ground_y,
                            center_x,
                            center_z,
                        );
                        planter_count += 1;
                        append_tree_planter_collider(
                            body,
                            &mut shape_pool,
                            inst,
                            ground_y,
                            center_x,
                            center_z,
                            &mut solid_idx,
                        );
                    }
                }
            }

            emit_kind_batches(
                &mut tile_node,
                kind,
                tx,
                tz,
                center_x,
                center_z,
                instances,
                &mesh,
                &mat,
            );
        }

        if planter_count > 0
            && let Some(pmesh) = planter_mesh_opt.as_ref()
        {
            let pmat: Gd<Material> = mats.vertex_color_lit.clone().upcast();
            emit_multimesh_node(
                &mut tile_node,
                "TreePlanters",
                pmesh,
                &pmat,
                planter_count,
                false,
                &mut planter_buffer,
                &planter_aabbs,
                ShadowCastingSetting::OFF,
                TREE_PLANTER_VIS_RANGE_M,
            );
        }

        if let Some(body) = solid_body {
            tile_node.add_child(&body);
        }
        root.add_child(&tile_node);
    }

    root
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec_contains_xz_y(spec: &LocalColliderSpec, x: f32, y: f32, z: f32) -> bool {
        let dx = x - spec.pos[0];
        let dy = y - spec.pos[1];
        let dz = z - spec.pos[2];
        let (sy, cy) = spec.yaw_rad.sin_cos();
        let lx = dx * cy - dz * sy;
        let lz = dx * sy + dz * cy;
        match spec.shape {
            LocalColliderShape::Box([sx, h, sz]) => {
                lx.abs() < sx * 0.5 && dy.abs() < h * 0.5 && lz.abs() < sz * 0.5
            }
            LocalColliderShape::Cylinder { r, h } => lx.hypot(lz) < r && dy.abs() < h * 0.5,
        }
    }

    #[test]
    fn every_solid_dressing_kind_emits_finite_positive_compound_colliders() {
        for &kind in &DressingKind::ALL {
            let specs = local_collider_specs(kind);
            if kind.has_solid_collider() {
                assert!(!specs.is_empty(), "{kind:?} marked solid but has no collider specs");
            } else {
                assert!(specs.is_empty(), "{kind:?} marked non-solid but has collider specs");
            }
            for (i, spec) in specs.iter().enumerate() {
                assert!(
                    spec.pos.iter().all(|v| v.is_finite()) && spec.yaw_rad.is_finite(),
                    "{kind:?}[{i}] non-finite transform"
                );
                match spec.shape {
                    LocalColliderShape::Box(s) => {
                        assert!(
                            s.iter().all(|&v| v.is_finite() && v > 0.0),
                            "{kind:?}[{i}] invalid box size {s:?}"
                        );
                    }
                    LocalColliderShape::Cylinder { r, h } => {
                        assert!(
                            r.is_finite() && r > 0.0 && h.is_finite() && h > 0.0,
                            "{kind:?}[{i}] invalid cylinder r={r} h={h}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn gazebo_doorway_is_open_and_decks_are_walkable_and_flush() {
        let gazebo = local_collider_specs(DressingKind::ParkGazeboPavilion);
        // Floor plinth top sits flush at +0.58 m.
        let floor_top = gazebo[0].pos[1]
            + match gazebo[0].shape {
                LocalColliderShape::Cylinder { h, .. } => h * 0.5,
                LocalColliderShape::Box([_, h, _]) => h * 0.5,
            };
        assert!((floor_top - 0.58).abs() < 1e-4, "gazebo floor top={floor_top}");
        // Walking straight through +Z doorway (x=0, y=1.0..2.2, z=2.2) & interior (0, 1.4, 0) must be clear.
        for &(x, y, z) in &[
            (0.0_f32, 1.2_f32, 2.20_f32),
            (0.0, 1.2, 1.50),
            (0.0, 1.5, 0.0),
            (0.4, 1.2, 2.20),
            (-0.4, 1.2, 2.20),
        ] {
            assert!(
                gazebo.iter().all(|s| !spec_contains_xz_y(s, x, y, z)),
                "gazebo blocked at ({x}, {y}, {z})"
            );
        }
        // Rear railings must still block at y=1.0, z=-2.2.
        assert!(
            gazebo.iter().any(|s| spec_contains_xz_y(s, 0.0, 1.0, -2.20)),
            "gazebo rear railing missing"
        );

        // WoodlandTimberCamp earth pad top = +0.15, rear timber deck top = +0.33, open fire-side air above deck.
        let camp = local_collider_specs(DressingKind::WoodlandTimberCamp);
        assert!((camp[0].pos[1] + 0.25 - 0.15).abs() < 1e-4);
        assert!((camp[1].pos[1] + 0.12 - 0.33).abs() < 1e-4);
        assert!(
            camp.iter().all(|s| !spec_contains_xz_y(s, -0.55, 1.2, -1.55)),
            "camp deck interior blocked"
        );

        // CoastalDriftwoodDock plank deck top sits flush at +0.755 m.
        let dock = local_collider_specs(DressingKind::CoastalDriftwoodDock);
        let dock_top = dock[0].pos[1]
            + match dock[0].shape {
                LocalColliderShape::Box([_, h, _]) => h * 0.5,
                LocalColliderShape::Cylinder { h, .. } => h * 0.5,
            };
        assert!((dock_top - 0.755).abs() < 1e-4, "dock deck top={dock_top}");
        assert!(
            dock.iter().all(|s| !spec_contains_xz_y(s, 0.0, 1.4, 0.0)),
            "dock walkway blocked"
        );
    }

    #[test]
    fn tree_planter_collider_matches_skirt_and_rim_datum() {
        let LocalColliderShape::Box([sx, sy, sz]) = TREE_PLANTER_COLLIDER.shape else {
            panic!("expected Box collider for TreePlanter");
        };
        let min_y = TREE_PLANTER_COLLIDER.pos[1] - sy * 0.5;
        let max_y = TREE_PLANTER_COLLIDER.pos[1] + sy * 0.5;
        assert!((min_y - TREE_PLANTER_SKIRT_BOTTOM_M).abs() < 1e-4);
        assert!((max_y - TREE_PLANTER_WALL_H_M).abs() < 1e-4);
        assert!((sx - TREE_PLANTER_OUTER_W_M).abs() < 1e-4);
        assert!((sz - TREE_PLANTER_OUTER_W_M).abs() < 1e-4);
    }

    #[test]
    fn centered_batch_bounds_guarantees_edge_visibility_for_every_instance() {
        let aabbs = [
            ([10.0, 2.0, -40.0], [14.0, 6.0, -36.0]),
            ([170.0, 12.0, 80.0], [174.0, 18.0, 84.0]),
        ];
        let desired = 145.0_f32;
        let bounds = compute_centered_batch_bounds(&aabbs, desired).expect("valid bounds");
        assert!((bounds.local_center[0] - 92.0).abs() < 1e-4);
        assert!((bounds.local_center[1] - 10.0).abs() < 1e-4);
        assert!((bounds.local_center[2] - 22.0).abs() < 1e-4);
        assert!((bounds.half_extents[0] - 82.0).abs() < 1e-4);
        assert!((bounds.half_extents[1] - 8.0).abs() < 1e-4);
        assert!((bounds.half_extents[2] - 62.0).abs() < 1e-4);

        let expected_r = 82.0_f32.hypot(8.0).hypot(62.0);
        assert!((bounds.bounding_radius_m - expected_r).abs() < 1e-4);
        assert!((bounds.effective_vis_range_end_m - (desired + expected_r)).abs() < 1e-4);
        for &(imin, imax) in &aabbs {
            for &x in &[imin[0], imax[0]] {
                for &y in &[imin[1], imax[1]] {
                    for &z in &[imin[2], imax[2]] {
                        let d = (x - bounds.local_center[0])
                            .hypot(y - bounds.local_center[1])
                            .hypot(z - bounds.local_center[2]);
                        assert!(
                            bounds.effective_vis_range_end_m >= desired + d - 1e-4,
                            "corner dist {d} exceeded compensated visibility range"
                        );
                    }
                }
            }
        }
        let unlimited = compute_centered_batch_bounds(&aabbs, 0.0).expect("valid bounds");
        assert_eq!(unlimited.effective_vis_range_end_m, 0.0);
        assert!(compute_centered_batch_bounds(&[], desired).is_none());
    }

    #[test]
    fn sub_cell_partitioning_covers_full_island_with_tight_radii_and_zero_drops() {
        use crate::world::districts::compute_district_layouts;
        use crate::world::dressing::compute_world_dressing;

        let map = IslandMap::new();
        let districts = compute_district_layouts(&map);
        let layout = compute_world_dressing(&map, &districts);
        let mut emitted_total = 0usize;
        let mut max_ground_cover_r = 0.0_f32;

        for (&(tx, tz), kinds) in &layout.tiles {
            for (&kind, instances) in kinds {
                let divs = kind.sub_grid_divs();
                let mut buckets: Vec<Vec<([f32; 3], [f32; 3])>> = vec![Vec::new(); divs * divs];
                let [hx, hz] = kind.footprint_half_extents_m();
                for inst in instances {
                    let (qx, qz) = dressing_sub_cell_coords(inst.x, inst.z, tx, tz, divs);
                    assert!(qx < divs && qz < divs);
                    let pad_x = hx * inst.scale_xz;
                    let pad_z = hz * inst.scale_xz;
                    buckets[qz * divs + qx].push((
                        [inst.x - pad_x, inst.y, inst.z - pad_z],
                        [inst.x + pad_x, inst.y + 2.0 * inst.scale_y, inst.z + pad_z],
                    ));
                }
                let desired = kind.vis_range_end_m();
                for bucket in &buckets {
                    if bucket.is_empty() {
                        continue;
                    }
                    emitted_total += bucket.len();
                    let bounds = compute_centered_batch_bounds(bucket, desired)
                        .expect("non-empty bucket bounds");
                    assert!(
                        bounds.effective_vis_range_end_m
                            >= desired + bounds.bounding_radius_m - 1e-4,
                        "{kind:?} batch short of guaranteed visibility"
                    );
                    if divs > 1 {
                        max_ground_cover_r = max_ground_cover_r.max(bounds.bounding_radius_m);
                        assert!(
                            bounds.bounding_radius_m <= 165.0,
                            "{kind:?} sub-cell radius too large: {:.1} m",
                            bounds.bounding_radius_m
                        );
                    }
                }
            }
        }
        assert_eq!(emitted_total, layout.total_instances());
        assert!(max_ground_cover_r > 0.0);
    }
}
