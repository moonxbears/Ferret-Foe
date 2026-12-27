//! Collision-aware room population emitting independent atomic [`CatalogPlacement`] instances
//! and tabletop/floor [`PropSlot`] anchors.
//!
//! Pure Rust (Godot-free). Validates every atomic asset and composite real-world arrangement
//! (e.g., dining table + chairs, office desk + chair + monitors + lamp, modular kitchen run)
//! against interior bounds, keep-out exclusions, partitions, doorway aprons, and previously
//! placed colliders via `catalog_spec(asset)`, then emits flat, completely independent
//! [`CatalogPlacement`]s so zero furniture is ever fused together or baked into architecture.

use crate::world::builders::PropKind;
use crate::world::catalog::companions::{
    BATHROOM_VANITY_RECIPE, BOUTIQUE_DISPLAY_RECIPE, CAFE_SERVICE_BAR_RECIPE,
    DRESSING_VANITY_RECIPE, HEARTH_FIREPLACE_RECIPE, KAYAK_RACK_RECIPE,
    LIVESTOCK_STALL_RECIPE, POTTING_BENCH_RECIPE, STORAGE_RACK_RECIPE, WORKBENCH_RECIPE,
    bistro_table_recipe, checkout_counter_recipe, coffee_table_recipe, conference_table_recipe,
    dining_table_recipe, dresser_recipe, expand_companion_placements, kitchen_counter_recipe,
    locker_bank_recipe, nightstand_recipe, office_desk_station_recipe, reception_desk_recipe,
    retail_aisle_recipe, tv_console_recipe,
};
use crate::world::catalog::{CatalogAssetId, CatalogOriginKind, CatalogPlacement, CompanionOffset};
use crate::world::interiors::{
    BuildingArchetype, ExclusionBox, FLOOR_MAT_BOTTOM_Y_M, InteriorSpec, PropSlot, RoomKind,
    RoomZone, WALL_MARGIN_M, WallBox, is_floor_mat_or_rug,
};
use rand::Rng;
use rand::rngs::StdRng;
use std::f32::consts::{FRAC_PI_2, PI};

const PART_WALL_PAD_M: f32 = 0.06;
const PART_SELF_PAD_M: f32 = 0.08;
const PROP_WALL_PAD_M: f32 = 0.20;
const PROP_CEIL_PAD_M: f32 = 0.35;
const CEILING_CLEARANCE_M: f32 = 0.08;
const RUG_BOTTOM_Y_M: f32 = FLOOR_MAT_BOTTOM_Y_M;
const MAX_PROPS_PER_BUILDING: usize = 24;
const SIBLING_PENETRATION_EPS_M: f32 = 0.01;
const WALL_MOUNT_TOUCH_EPS_M: f32 = 0.002;
const FLOOR_PROP_MIN_SPACING_M: f32 = 0.45;

/// Ephemeral validation group of atomic catalogue assets + optional tabletop/counter prop slots.
///
/// Validated atomically against bounds/keepouts/partitions/doorway aprons/existing colliders,
/// then flattened into completely independent [`CatalogPlacement`] instances.
#[derive(Debug, Clone)]
struct PlacementGroup {
    items: Vec<CompanionOffset>,
    props: Vec<PropSlot>,
}

impl PlacementGroup {
    fn single(asset: CatalogAssetId) -> Self {
        Self {
            items: vec![CompanionOffset::new(asset, 0.0, 0.0, 0.0, 0.0, "")],
            props: Vec::new(),
        }
    }

    fn single_scaled(asset: CatalogAssetId, pos_m: [f32; 3], scale: [f32; 3]) -> Self {
        Self {
            items: vec![CompanionOffset::scaled(
                asset,
                pos_m[0],
                pos_m[1],
                pos_m[2],
                0.0,
                scale,
                "",
            )],
            props: Vec::new(),
        }
    }

    fn from_recipe(offsets: &[CompanionOffset]) -> Self {
        Self {
            items: offsets.to_vec(),
            props: Vec::new(),
        }
    }

    fn with_prop(mut self, x: f32, surface_y: f32, z: f32, kind: PropKind, scale: f32) -> Self {
        self.props.push(PropSlot {
            pos: [x, surface_y, z],
            yaw_rad: 0.0,
            kind,
            scale,
        });
        self
    }
}

/// Populate all rooms of an interior with independent atomic catalogue instances and prop slots.
pub fn populate_interior(
    spec: &InteriorSpec,
    rooms: &[RoomZone],
    partitions: &[WallBox],
    keepouts: &[ExclusionBox],
    doorway_aprons: &[ExclusionBox],
    rng: &mut StdRng,
) -> (Vec<CatalogPlacement>, Vec<PropSlot>) {
    let mut placer = Placer::new(spec, partitions, keepouts, doorway_aprons);

    for room in rooms {
        populate_room(&mut placer, spec.archetype, room, rng);
    }

    // Fallback guarantee: if heavy custom exclusions rejected everything, place one safe accent piece.
    if placer.placements.is_empty() {
        let accent = PlacementGroup::single(CatalogAssetId::FloorPlanterTerracotta);
        let fallback_pts = [
            (-placer.half_w + 0.9, -placer.half_d + 0.9),
            (placer.half_w - 0.9, -placer.half_d + 0.9),
            (placer.half_w - 0.9, placer.half_d - 0.9),
            (-placer.half_w + 0.9, placer.half_d - 0.9),
        ];
        for (fx, fz) in fallback_pts {
            if placer.try_place(&accent, fx, fz, 0.0) {
                break;
            }
        }
    }

    (placer.placements, placer.props)
}

/// Collision-aware placer guaranteeing bounds, keep-out, partition, and doorway-apron invariants.
struct Placer<'a> {
    half_w: f32,
    half_d: f32,
    clear_h: f32,
    partitions: &'a [WallBox],
    keepouts: &'a [ExclusionBox],
    doorway_aprons: &'a [ExclusionBox],
    placed_colliders: Vec<([f32; 3], [f32; 3])>,
    placed_visuals: Vec<([f32; 3], [f32; 3])>,
    placed_rugs: Vec<([f32; 3], [f32; 3])>,
    placed_props: Vec<[f32; 3]>,
    placements: Vec<CatalogPlacement>,
    props: Vec<PropSlot>,
}

impl<'a> Placer<'a> {
    fn new(
        spec: &'a InteriorSpec,
        partitions: &'a [WallBox],
        keepouts: &'a [ExclusionBox],
        doorway_aprons: &'a [ExclusionBox],
    ) -> Self {
        Self {
            half_w: spec.inner_half_w_m(),
            half_d: spec.inner_half_d_m(),
            clear_h: spec.clear_height_m,
            partitions,
            keepouts,
            doorway_aprons,
            placed_colliders: Vec::new(),
            placed_visuals: Vec::new(),
            placed_rugs: Vec::new(),
            placed_props: Vec::new(),
            placements: Vec::new(),
            props: Vec::new(),
        }
    }

    /// Expand a local placement group into room-local coordinates and commit all atomic items
    /// iff every item satisfies bounds, keepouts, partitions, doorway aprons, sibling collider
    /// non-interpenetration, non-collidable 3D clearance, and collider spacing.
    fn try_place(&mut self, group: &PlacementGroup, wx: f32, wz: f32, yaw_rad: f32) -> bool {
        let expanded =
            expand_companion_placements([wx, 0.0, wz], yaw_rad, [1.0, 1.0, 1.0], &group.items);
        let mut new_colliders: Vec<([f32; 3], [f32; 3])> = Vec::with_capacity(expanded.len());
        let mut new_visuals: Vec<([f32; 3], [f32; 3])> = Vec::with_capacity(expanded.len());
        let mut new_rugs: Vec<([f32; 3], [f32; 3])> = Vec::new();
        let mut item_colliders: Vec<Vec<([f32; 3], [f32; 3])>> = Vec::with_capacity(expanded.len());
        let mut item_visuals: Vec<(CatalogAssetId, [f32; 3], [f32; 3])> =
            Vec::with_capacity(expanded.len());

        for pl in &expanded {
            let spec = pl.spec();
            let (vmin, vmax) = pl.world_aabb();
            let is_rug = is_floor_mat_or_rug(pl.asset);
            let is_collidable = spec.is_collidable();
            let is_wall_mounted = spec.origin_kind == CatalogOriginKind::WallMounted;

            if !self.visual_in_room_and_clear(vmin, vmax, is_rug, is_collidable, is_wall_mounted) {
                return false;
            }

            let cols: Vec<([f32; 3], [f32; 3])> = pl
                .world_colliders()
                .into_iter()
                .map(|c| (c.min_m, c.max_m))
                .collect();
            for &(cmin, cmax) in &cols {
                if !self.collider_in_room_and_clear(cmin, cmax) {
                    return false;
                }
                new_colliders.push((cmin, cmax));
            }
            if is_rug {
                new_rugs.push((vmin, vmax));
            } else {
                new_visuals.push((vmin, vmax));
            }
            item_visuals.push((pl.asset, vmin, vmax));
            item_colliders.push(cols);
        }

        // Reject strict intra-group sibling collider interpenetration (> 0.01 m along all 3 axes),
        // while allowing resting-on-top contact where `a_min_y >= b_max_y - 0.01`.
        for i in 0..item_colliders.len() {
            for j in (i + 1)..item_colliders.len() {
                for &(amin, amax) in &item_colliders[i] {
                    for &(bmin, bmax) in &item_colliders[j] {
                        if colliders_interpenetrate(amin, amax, bmin, bmax, SIBLING_PENETRATION_EPS_M)
                        {
                            return false;
                        }
                    }
                }
            }
        }

        self.placed_colliders.extend(new_colliders);
        self.placed_visuals.extend(new_visuals);
        self.placed_rugs.extend(new_rugs);
        self.placements.extend(expanded);

        let (s, c) = yaw_rad.sin_cos();
        for prop in &group.props {
            if self.props.len() >= MAX_PROPS_PER_BUILDING {
                break;
            }
            let rx = prop.pos[0] * c + prop.pos[2] * s;
            let rz = -prop.pos[0] * s + prop.pos[2] * c;
            let px = wx + rx;
            let py = prop.pos[1];
            let pz = wz + rz;
            let (p_rad, p_h) = prop_footprint_radius_height(prop.kind, prop.scale);
            let pmin = [px - p_rad, py, pz - p_rad];
            let pmax = [px + p_rad, py + p_h, pz + p_rad];
            if !self.prop_pos_is_valid(px, py, pz) {
                continue;
            }
            let hits_sibling = item_visuals.iter().any(|&(asset, vmin, vmax)| {
                if is_floor_mat_or_rug(asset) {
                    return false;
                }
                // Supporting furniture/counter/table sits well below `py` (`vmin[1] < py - 0.08`),
                // while sibling tabletop items/mirrors/appliances start at or above the tabletop.
                let is_supporting = vmax[1] <= py + 0.015
                    || vmin[1] < py - 0.08
                    || (asset == CatalogAssetId::ServingTray && py >= vmax[1] - 0.01);
                if is_supporting {
                    return false;
                }
                colliders_interpenetrate(pmin, pmax, vmin, vmax, SIBLING_PENETRATION_EPS_M)
            });
            if hits_sibling || self.overlaps_existing_prop([px, py, pz], 0.25) {
                continue;
            }
            self.placed_props.push([px, py, pz]);
            self.props.push(PropSlot {
                pos: [px, py, pz],
                yaw_rad: prop.yaw_rad + yaw_rad,
                kind: prop.kind,
                scale: prop.scale,
            });
        }
        true
    }

    /// Try a prioritized list of `(x, z, yaw_rad)` candidate poses, stopping at the first valid fit.
    fn try_place_any(&mut self, group: &PlacementGroup, candidates: &[(f32, f32, f32)]) -> bool {
        for &(x, z, yaw) in candidates {
            if self.try_place(group, x, z, yaw) {
                return true;
            }
        }
        false
    }

    /// Try placing a non-collidable woven rug sized gracefully inside the given room center.
    fn try_place_rug(&mut self, cx: f32, cz: f32, max_w: f32, max_d: f32) -> bool {
        let sizes = [
            (max_w.clamp(1.2, 3.6), max_d.clamp(1.0, 2.8)),
            ((max_w * 0.75).clamp(1.0, 2.6), (max_d * 0.75).clamp(0.9, 2.0)),
        ];
        for (rw, rd) in sizes {
            let rug = PlacementGroup::single_scaled(
                CatalogAssetId::AreaRug,
                [0.0, RUG_BOTTOM_Y_M, 0.0],
                [rw, 1.0, rd],
            );
            if self.try_place(&rug, cx, cz, 0.0) {
                return true;
            }
        }
        false
    }

    /// Place a standalone floor prop if clear of keep-outs, walls, doorway aprons, collidable
    /// furniture, floor-level visuals, and previously placed floor props (`>= 0.45 m` apart).
    fn try_floor_prop(&mut self, x: f32, z: f32, yaw_rad: f32, kind: PropKind, scale: f32) -> bool {
        if self.props.len() >= MAX_PROPS_PER_BUILDING {
            return false;
        }
        if !self.prop_pos_is_valid(x, 0.0, z) {
            return false;
        }
        let (p_rad, p_h) = prop_footprint_radius_height(kind, scale);
        let r = p_rad.max(0.32);
        let min = [x - r, 0.0, z - r];
        let max = [x + r, p_h.max(0.8), z + r];
        if self.doorway_aprons.iter().any(|apron| apron.intersects_aabb(min, max)) {
            return false;
        }
        if self.overlaps_existing_collider(min, max, 0.04) {
            return false;
        }
        if self.overlaps_existing_prop([x, 0.0, z], FLOOR_PROP_MIN_SPACING_M) {
            return false;
        }
        self.placed_props.push([x, 0.0, z]);
        self.props.push(PropSlot {
            pos: [x, 0.0, z],
            yaw_rad,
            kind,
            scale,
        });
        true
    }

    fn visual_in_room_and_clear(
        &self,
        min: [f32; 3],
        max: [f32; 3],
        is_rug: bool,
        is_collidable: bool,
        is_wall_mounted: bool,
    ) -> bool {
        let perimeter_pad = WALL_MARGIN_M;
        if min[0] < -self.half_w + perimeter_pad
            || max[0] > self.half_w - perimeter_pad
            || min[1] < 0.0
            || max[1] > self.clear_h - CEILING_CLEARANCE_M
            || min[2] < -self.half_d + perimeter_pad
            || max[2] > self.half_d - perimeter_pad
        {
            return false;
        }
        for k in self.keepouts {
            if k.intersects_aabb(min, max) {
                return false;
            }
        }
        if is_rug {
            // Rugs check partitions strictly and avoid overlapping other rugs, while allowing
            // furniture to sit on top of them.
            for p in self.partitions {
                if !p.collidable {
                    continue;
                }
                let (pmin, pmax) = p.aabb();
                if aabb_overlaps_padded(min, max, pmin, pmax, PART_WALL_PAD_M) {
                    return false;
                }
            }
            return !self.placed_rugs.iter().any(|&(rmin, rmax)| {
                min[0] < rmax[0] - 0.01
                    && max[0] > rmin[0] + 0.01
                    && min[2] < rmax[2] - 0.01
                    && max[2] > rmin[2] + 0.01
            });
        }
        let wall_pad = if is_wall_mounted { -WALL_MOUNT_TOUCH_EPS_M } else { PART_WALL_PAD_M };
        for p in self.partitions {
            if !p.collidable {
                continue;
            }
            let (pmin, pmax) = p.aabb();
            if aabb_overlaps_padded(min, max, pmin, pmax, wall_pad) {
                return false;
            }
        }
        if !is_collidable {
            for apron in self.doorway_aprons {
                if apron.intersects_aabb(min, max) {
                    return false;
                }
            }
            if self
                .placed_colliders
                .iter()
                .any(|&(cmin, cmax)| colliders_interpenetrate(min, max, cmin, cmax, SIBLING_PENETRATION_EPS_M))
            {
                return false;
            }
            if self
                .placed_visuals
                .iter()
                .any(|&(vmin, vmax)| colliders_interpenetrate(min, max, vmin, vmax, SIBLING_PENETRATION_EPS_M))
            {
                return false;
            }
        }
        true
    }

    fn collider_in_room_and_clear(&self, min: [f32; 3], max: [f32; 3]) -> bool {
        let perimeter_pad = WALL_MARGIN_M;
        if min[0] < -self.half_w + perimeter_pad
            || max[0] > self.half_w - perimeter_pad
            || min[1] < 0.0
            || max[1] > self.clear_h - CEILING_CLEARANCE_M
            || min[2] < -self.half_d + perimeter_pad
            || max[2] > self.half_d - perimeter_pad
        {
            return false;
        }
        for k in self.keepouts {
            if k.intersects_aabb(min, max) {
                return false;
            }
        }
        for p in self.partitions {
            if !p.collidable {
                continue;
            }
            let (pmin, pmax) = p.aabb();
            if aabb_overlaps_padded(min, max, pmin, pmax, PART_WALL_PAD_M) {
                return false;
            }
        }
        for apron in self.doorway_aprons {
            if apron.intersects_aabb(min, max) {
                return false;
            }
        }
        !self.overlaps_existing_collider(min, max, PART_SELF_PAD_M)
    }

    fn prop_pos_is_valid(&self, x: f32, y: f32, z: f32) -> bool {
        if x < -self.half_w + PROP_WALL_PAD_M
            || x > self.half_w - PROP_WALL_PAD_M
            || z < -self.half_d + PROP_WALL_PAD_M
            || z > self.half_d - PROP_WALL_PAD_M
            || y < 0.0
            || y > self.clear_h - PROP_CEIL_PAD_M
        {
            return false;
        }
        let min = [x - 0.14, y, z - 0.14];
        let max = [x + 0.14, y + 0.30, z + 0.14];
        for k in self.keepouts {
            if k.intersects_aabb(min, max) {
                return false;
            }
        }
        for p in self.partitions {
            if !p.collidable {
                continue;
            }
            let (pmin, pmax) = p.aabb();
            if aabb_overlaps_padded(min, max, pmin, pmax, 0.04) {
                return false;
            }
        }
        true
    }

    fn overlaps_existing_collider(&self, min: [f32; 3], max: [f32; 3], pad: f32) -> bool {
        self.placed_colliders
            .iter()
            .any(|&(cmin, cmax)| aabb_overlaps_padded(min, max, cmin, cmax, pad))
    }

    fn overlaps_existing_prop(&self, pos: [f32; 3], min_dist_xz: f32) -> bool {
        let min_d2 = min_dist_xz * min_dist_xz;
        self.placed_props.iter().any(|&p| {
            if (p[1] - pos[1]).abs() > 0.55 {
                return false;
            }
            let dx = p[0] - pos[0];
            let dz = p[2] - pos[2];
            dx * dx + dz * dz < min_d2
        })
    }
}

#[inline]
fn colliders_interpenetrate(
    a_min: [f32; 3],
    a_max: [f32; 3],
    b_min: [f32; 3],
    b_max: [f32; 3],
    eps: f32,
) -> bool {
    a_min[0] < b_max[0] - eps
        && a_max[0] > b_min[0] + eps
        && a_min[1] < b_max[1] - eps
        && a_max[1] > b_min[1] + eps
        && a_min[2] < b_max[2] - eps
        && a_max[2] > b_min[2] + eps
}

/// Conservative `(radius_m, height_m)` envelope for interior tabletop and floor chaos props.
fn prop_footprint_radius_height(kind: PropKind, scale: f32) -> (f32, f32) {
    let (r, h) = match kind {
        PropKind::CoffeeCup | PropKind::RedSoloCupProp => (0.12, 0.28),
        PropKind::PieTray => (0.15, 0.18),
        PropKind::PizzaBox => (0.28, 0.10),
        PropKind::Apple => (0.22, 0.42),
        PropKind::GolfBall => (0.28, 0.56),
        PropKind::FloppyFish => (0.22, 0.64),
        PropKind::PottedPlant => (0.31, 0.84),
        PropKind::CanStack => (0.28, 0.62),
        PropKind::LogBundle => (0.39, 0.64),
        PropKind::Barrel | PropKind::CiderBarrel => (0.44, 0.96),
        PropKind::HayBale => (0.58, 0.72),
        PropKind::MilkCan => (0.28, 0.78),
        PropKind::AppleBasket => (0.44, 0.58),
        PropKind::SeafoodCrate => (0.50, 0.65),
        PropKind::TrashCan => (0.34, 0.94),
        PropKind::VelvetStanchion => (0.20, 0.92),
        PropKind::MarbleBust => (0.31, 1.02),
        PropKind::GlassCase => (0.44, 0.65),
        PropKind::ModelShip => (0.55, 0.90),
        PropKind::Cannonball => (0.28, 0.56),
        PropKind::PlanetOrb => (0.55, 1.10),
        PropKind::Suitcase => (0.28, 0.74),
        PropKind::Pumpkin => (0.30, 0.60),
        PropKind::ShoppingCart => (0.52, 0.62),
        PropKind::Balloon | PropKind::BeachBall => (0.42, 0.84),
        PropKind::Instrument => (0.38, 0.44),
        _ => (0.25, 0.50),
    };
    (r * scale, h * scale)
}

#[inline]
fn aabb_overlaps_padded(
    a_min: [f32; 3],
    a_max: [f32; 3],
    b_min: [f32; 3],
    b_max: [f32; 3],
    pad: f32,
) -> bool {
    a_min[0] < b_max[0] + pad
        && a_max[0] > b_min[0] - pad
        && a_min[1] < b_max[1]
        && a_max[1] > b_min[1]
        && a_min[2] < b_max[2] + pad
        && a_max[2] > b_min[2] - pad
}

// ---------------------------------------------------------------------------
// Palette & Group Helpers
// ---------------------------------------------------------------------------

fn pick_sofa_asset(rng: &mut StdRng) -> CatalogAssetId {
    let opts = [
        CatalogAssetId::SofaFabric,
        CatalogAssetId::SofaNavy,
        CatalogAssetId::SofaVelvet,
        CatalogAssetId::SofaWarm,
    ];
    opts[rng.gen_range(0..opts.len())]
}

fn pick_armchair_asset(rng: &mut StdRng) -> CatalogAssetId {
    let opts = [
        CatalogAssetId::ArmchairFabric,
        CatalogAssetId::ArmchairNavy,
        CatalogAssetId::ArmchairVelvet,
        CatalogAssetId::ArmchairWarm,
    ];
    opts[rng.gen_range(0..opts.len())]
}

fn coffee_table_group(luxury_marble: bool, pizza: bool) -> PlacementGroup {
    PlacementGroup::from_recipe(&coffee_table_recipe(luxury_marble))
        .with_prop(-0.28, 0.49, 0.0, PropKind::CoffeeCup, 1.0)
        .with_prop(
            0.26,
            0.46,
            0.04,
            if pizza {
                PropKind::PizzaBox
            } else {
                PropKind::RedSoloCupProp
            },
            1.0,
        )
}

fn dining_table_group(four_seats: bool) -> PlacementGroup {
    PlacementGroup::from_recipe(&dining_table_recipe(four_seats))
        .with_prop(-0.26, 0.78, 0.0, PropKind::PieTray, 1.0)
        .with_prop(0.32, 0.78, 0.08, PropKind::CoffeeCup, 1.0)
}

fn nightstand_group(wood_dark: bool) -> PlacementGroup {
    PlacementGroup::from_recipe(&nightstand_recipe(wood_dark))
        .with_prop(0.17, 0.60, 0.13, PropKind::CoffeeCup, 1.0)
}

fn dresser_group(wood_dark: bool) -> PlacementGroup {
    PlacementGroup::from_recipe(&dresser_recipe(wood_dark))
        .with_prop(-0.38, 0.97, 0.10, PropKind::PottedPlant, 0.72)
}

fn kitchen_group(
    has_sink: bool,
    has_stove: bool,
    is_seafood: bool,
    has_upper_cabinets: bool,
) -> PlacementGroup {
    let prop_kind = if is_seafood {
        PropKind::FloppyFish
    } else {
        PropKind::Apple
    };
    PlacementGroup::from_recipe(&kitchen_counter_recipe(
        has_sink,
        has_stove,
        is_seafood,
        has_upper_cabinets,
    ))
    .with_prop(0.0, 0.90, 0.06, prop_kind, 1.0)
}

fn compact_kitchen_group(is_seafood: bool) -> PlacementGroup {
    let offsets = if is_seafood {
        vec![CompanionOffset::new(
            CatalogAssetId::StainlessSinkStation,
            0.0,
            0.0,
            0.0,
            0.0,
            "SinkStation",
        )]
    } else {
        vec![
            CompanionOffset::new(CatalogAssetId::KitchenSinkCabinet, -0.37, 0.0, 0.0, 0.0, "Sink"),
            CompanionOffset::new(CatalogAssetId::KitchenStove, 0.47, 0.0, 0.0, 0.0, "Stove"),
        ]
    };
    let (prop_x, prop_kind) = if is_seafood {
        (0.0, PropKind::FloppyFish)
    } else {
        (0.47, PropKind::Apple)
    };
    PlacementGroup::from_recipe(&offsets).with_prop(prop_x, 0.90, 0.12, prop_kind, 1.0)
}

fn bistro_table_group(marble_top: bool, pie: bool) -> PlacementGroup {
    PlacementGroup::from_recipe(&bistro_table_recipe(marble_top)).with_prop(
        -0.06,
        0.775,
        0.02,
        if pie {
            PropKind::PieTray
        } else {
            PropKind::CoffeeCup
        },
        1.0,
    )
}

fn office_desk_group(wood_dark: bool) -> PlacementGroup {
    PlacementGroup::from_recipe(&office_desk_station_recipe(wood_dark))
        .with_prop(0.52, 0.76, 0.10, PropKind::CoffeeCup, 1.0)
}

fn conference_table_group(large: bool) -> PlacementGroup {
    PlacementGroup::from_recipe(&conference_table_recipe(large))
        .with_prop(-0.35, 0.79, 0.0, PropKind::CoffeeCup, 1.0)
        .with_prop(0.40, 0.79, 0.0, PropKind::CoffeeCup, 1.0)
}

fn reception_desk_group(grand: bool) -> PlacementGroup {
    let prop_x = if grand { 1.15 } else { 0.76 };
    PlacementGroup::from_recipe(&reception_desk_recipe(grand))
        .with_prop(prop_x, 1.14, 0.22, PropKind::CoffeeCup, 1.0)
}

fn checkout_group(counter: CatalogAssetId) -> PlacementGroup {
    let prop_x = match counter {
        CatalogAssetId::CheckoutCounterGrocery | CatalogAssetId::CheckoutCounterYellow => 0.62,
        _ => 0.56,
    };
    PlacementGroup::from_recipe(&checkout_counter_recipe(counter))
        .with_prop(prop_x, 0.96, 0.06, PropKind::CoffeeCup, 1.0)
}

fn wall_menu_group(width_m: f32, warm_light: bool) -> PlacementGroup {
    let asset = if warm_light {
        CatalogAssetId::WallMenuBoardLit
    } else {
        CatalogAssetId::WallMenuBoard
    };
    let sx = (width_m / 1.80).clamp(0.55, 1.35);
    PlacementGroup::single_scaled(asset, [0.0, 1.83, 0.0], [sx, 1.0, 1.0])
}

fn presentation_board_group(width_m: f32) -> PlacementGroup {
    let sx = (width_m / 2.00).clamp(0.65, 1.35);
    PlacementGroup::single_scaled(
        CatalogAssetId::PresentationBoard,
        [0.0, 1.63, 0.0],
        [sx, 1.0, 1.0],
    )
}

fn storage_rack_group(prop_kind: PropKind) -> PlacementGroup {
    PlacementGroup::from_recipe(STORAGE_RACK_RECIPE)
        .with_prop(-0.40, 1.52, 0.0, prop_kind, 1.0)
}

fn museum_case_group(asset: CatalogAssetId, prop_kind: PropKind) -> PlacementGroup {
    PlacementGroup::single(asset).with_prop(0.0, 0.92, 0.0, prop_kind, 1.0)
}

// ---------------------------------------------------------------------------
// Room-kind population recipes (preserves exact coordinates & candidate priority)
// ---------------------------------------------------------------------------

fn populate_room(
    placer: &mut Placer<'_>,
    archetype: BuildingArchetype,
    room: &RoomZone,
    rng: &mut StdRng,
) {
    match room.kind {
        RoomKind::LivingRoom => fill_living_room(placer, room, rng),
        RoomKind::HearthLounge => fill_hearth_lounge(placer, room, rng),
        RoomKind::Kitchen => fill_kitchen(placer, archetype, room, rng),
        RoomKind::Bedroom => fill_bedroom(placer, room, rng),
        RoomKind::Bathroom => fill_bathroom(placer, room),
        RoomKind::BunkRoom => fill_bunk_room(placer, room, rng),
        RoomKind::MessHall | RoomKind::DiningHall => fill_dining_hall(placer, room),
        RoomKind::Armory => fill_armory(placer, room),
        RoomKind::RetailFloor => fill_retail_floor(placer, archetype, room, rng),
        RoomKind::Checkout => fill_checkout(placer, archetype, room),
        RoomKind::CafeSeating => fill_cafe_seating(placer, room, rng),
        RoomKind::ServiceCounter => fill_service_counter(placer, archetype, room),
        RoomKind::Office => fill_office(placer, room, rng),
        RoomKind::Reception => fill_reception(placer, archetype, room),
        RoomKind::ConferenceRoom => fill_conference_room(placer, room),
        RoomKind::BreakRoom => fill_break_room(placer, room),
        RoomKind::StorageRoom => fill_storage_room(placer, archetype, room),
        RoomKind::Lobby => fill_lobby(placer, room, rng),
        RoomKind::Atrium => fill_atrium(placer, room, rng),
        RoomKind::ArcadeFloor => fill_arcade_floor(placer, room, rng),
        RoomKind::ProShop => fill_pro_shop(placer, room),
        RoomKind::LockerRoom => fill_locker_room(placer, room),
        RoomKind::GreenRoom => fill_green_room(placer, room),
        RoomKind::DressingRoom => fill_dressing_room(placer, room),
        RoomKind::Concourse => fill_concourse(placer, archetype, room),
        RoomKind::BarnStalls => fill_barn_stalls(placer, room),
        RoomKind::TackRoom => fill_tack_room(placer, room),
        RoomKind::FeedStorage => fill_feed_storage(placer, room),
        RoomKind::Workshop => fill_workshop(placer, archetype, room),
        RoomKind::PumpRoom => fill_pump_room(placer, room),
        RoomKind::BoatBay => fill_boat_bay(placer, room),
        RoomKind::ExhibitHall => fill_exhibit_hall(placer, archetype, room),
        RoomKind::ControlRoom => fill_control_room(placer, room),
        RoomKind::ArchiveRoom => fill_archive_room(placer, room),
        RoomKind::ConservatoryZone => fill_conservatory_zone(placer, room),
        RoomKind::LookoutDeck => fill_lookout_deck(placer, room),
    }
}

fn fill_living_room(placer: &mut Placer<'_>, room: &RoomZone, rng: &mut StdRng) {
    let sofa_asset = pick_sofa_asset(rng);
    let chair_asset = pick_armchair_asset(rng);
    let wood_dark = rng.gen_bool(0.35);
    let [cx, cz] = room.center_xz();

    let _ = placer.try_place_rug(cx, cz + 0.35, room.width_m() - 1.3, room.depth_m() - 1.5);

    let couch = PlacementGroup::single(sofa_asset);
    let _ = placer.try_place_any(
        &couch,
        &[
            (room.min_x_m + 0.65, cz + 0.85, FRAC_PI_2),
            (room.max_x_m - 0.65, cz + 0.85, -FRAC_PI_2),
            (cx, room.min_z_m + 0.65, 0.0),
        ],
    );

    let table = coffee_table_group(false, rng.gen_bool(0.5));
    let _ = placer.try_place_any(
        &table,
        &[
            (cx, cz + 0.55, 0.0),
            (cx - 0.35, cz - 0.25, 0.0),
            (cx + 0.35, cz + 0.20, 0.0),
        ],
    );

    let tv = PlacementGroup::from_recipe(&tv_console_recipe(wood_dark));
    let _ = placer.try_place_any(
        &tv,
        &[
            (room.max_x_m - 0.50, cz + 0.60, -FRAC_PI_2),
            (cx, room.max_z_m - 0.50, PI),
            (room.min_x_m + 0.50, room.max_z_m - 0.90, FRAC_PI_2),
        ],
    );

    let chair = PlacementGroup::single(chair_asset);
    let _ = placer.try_place_any(
        &chair,
        &[
            (cx - 0.2, room.min_z_m + 0.68, 0.0),
            (room.max_x_m - 0.72, room.min_z_m + 0.85, -FRAC_PI_2),
            (room.min_x_m + 0.72, room.min_z_m + 0.85, FRAC_PI_2),
        ],
    );

    let shelf = PlacementGroup::single(CatalogAssetId::BookshelfMedium);
    let _ = placer.try_place_any(
        &shelf,
        &[
            (room.min_x_m + 0.42, room.min_z_m + 1.05, FRAC_PI_2),
            (room.max_x_m - 0.42, room.min_z_m + 1.05, -FRAC_PI_2),
            (cx + 0.85, room.min_z_m + 0.42, 0.0),
        ],
    );

    let lamp = PlacementGroup::single(CatalogAssetId::FloorLamp);
    let _ = placer.try_place_any(
        &lamp,
        &[
            (room.min_x_m + 0.45, room.max_z_m - 0.48, 0.0),
            (room.max_x_m - 0.45, room.min_z_m + 0.48, 0.0),
            (room.min_x_m + 0.45, room.min_z_m + 0.48, 0.0),
        ],
    );

    let plant = PlacementGroup::single(CatalogAssetId::FloorPlanterTerracotta);
    let _ = placer.try_place_any(
        &plant,
        &[
            (room.max_x_m - 0.52, room.max_z_m - 0.52, 0.0),
            (room.min_x_m + 0.52, room.max_z_m - 0.52, 0.0),
            (room.max_x_m - 0.52, room.min_z_m + 0.52, 0.0),
            (room.min_x_m + 0.52, room.min_z_m + 0.52, 0.0),
        ],
    );
    placer.try_floor_prop(cx + 0.9, cz - 0.7, 0.3, PropKind::PottedPlant, 1.0);
}

fn fill_hearth_lounge(placer: &mut Placer<'_>, room: &RoomZone, rng: &mut StdRng) {
    let _ = rng.gen_bool(0.5); // preserve deterministic RNG progression
    let [cx, cz] = room.center_xz();

    let _ = placer.try_place_rug(cx, cz - 0.15, room.width_m() - 1.4, room.depth_m() - 1.6);

    let hearth = PlacementGroup::from_recipe(HEARTH_FIREPLACE_RECIPE);
    let _ = placer.try_place_any(
        &hearth,
        &[
            (cx, room.min_z_m + 0.52, 0.0),
            (room.min_x_m + 0.52, cz + 0.80, FRAC_PI_2),
        ],
    );

    let couch = PlacementGroup::single(CatalogAssetId::SofaCabin);
    let _ = placer.try_place_any(
        &couch,
        &[
            (cx, cz + 0.25, PI),
            (room.min_x_m + 0.70, cz + 0.50, FRAC_PI_2),
            (room.max_x_m - 0.70, cz + 0.50, -FRAC_PI_2),
        ],
    );

    let table = coffee_table_group(false, false);
    let _ = placer.try_place_any(
        &table,
        &[(cx, cz - 0.85, 0.0), (cx + 0.6, cz, 0.0), (cx - 0.6, cz, 0.0)],
    );

    let chair = PlacementGroup::single(CatalogAssetId::ArmchairWarm);
    let _ = placer.try_place_any(
        &chair,
        &[
            (room.min_x_m + 0.75, cz - 0.60, FRAC_PI_2),
            (room.max_x_m - 0.75, cz - 0.60, -FRAC_PI_2),
        ],
    );
    let _ = placer.try_place_any(
        &chair,
        &[
            (room.max_x_m - 0.75, cz - 0.60, -FRAC_PI_2),
            (room.min_x_m + 0.75, cz + 0.85, FRAC_PI_2),
        ],
    );

    let lamp = PlacementGroup::single(CatalogAssetId::FloorLamp);
    let _ = placer.try_place_any(
        &lamp,
        &[
            (room.min_x_m + 0.50, room.min_z_m + 0.55, 0.0),
            (room.max_x_m - 0.50, room.min_z_m + 0.55, 0.0),
        ],
    );

    let shelf = PlacementGroup::single(CatalogAssetId::BookshelfMedium);
    let _ = placer.try_place_any(
        &shelf,
        &[
            (room.max_x_m - 0.42, cz + 1.15, -FRAC_PI_2),
            (room.min_x_m + 0.42, cz + 1.15, FRAC_PI_2),
        ],
    );

    placer.try_floor_prop(cx - 1.1, room.min_z_m + 1.0, 0.4, PropKind::LogBundle, 1.0);
}

fn fill_kitchen(
    placer: &mut Placer<'_>,
    archetype: BuildingArchetype,
    room: &RoomZone,
    rng: &mut StdRng,
) {
    let [cx, cz] = room.center_xz();
    let is_seafood = archetype == BuildingArchetype::SeafoodMarket;

    let main_counter = kitchen_group(true, !is_seafood, is_seafood, true);
    let placed_counter = placer.try_place_any(
        &main_counter,
        &[
            (room.max_x_m - 0.52, cz, -FRAC_PI_2),
            (cx, room.min_z_m + 0.52, 0.0),
            (room.min_x_m + 0.52, cz + 0.60, FRAC_PI_2),
        ],
    );
    if !placed_counter {
        let compact = compact_kitchen_group(is_seafood);
        let _ = placer.try_place_any(
            &compact,
            &[
                (room.max_x_m - 0.52, cz, -FRAC_PI_2),
                (cx, room.min_z_m + 0.52, 0.0),
                (room.min_x_m + 0.52, cz + 0.60, FRAC_PI_2),
            ],
        );
    }

    let fridge_asset = if is_seafood {
        CatalogAssetId::RefrigeratorWhite
    } else {
        CatalogAssetId::RefrigeratorStainless
    };
    let fridge = PlacementGroup::single(fridge_asset);
    let _ = placer.try_place_any(
        &fridge,
        &[
            (room.max_x_m - 0.55, room.min_z_m + 0.60, -FRAC_PI_2),
            (room.min_x_m + 0.55, room.min_z_m + 0.60, 0.0),
            (room.max_x_m - 0.55, room.max_z_m - 0.65, -FRAC_PI_2),
        ],
    );

    if room.width_m() >= 3.2 && room.depth_m() >= 3.0 {
        let _ = rng.gen_bool(0.5);
        let dining = dining_table_group(false);
        let _ = placer.try_place_any(
            &dining,
            &[
                (cx - 0.35, cz + 0.35, 0.0),
                (cx + 0.35, cz + 0.35, 0.0),
                (cx, cz - 0.20, 0.0),
            ],
        );
    }

    placer.try_floor_prop(
        room.max_x_m - 0.55,
        room.max_z_m - 0.70,
        0.0,
        PropKind::TrashCan,
        1.0,
    );
}

fn fill_bedroom(placer: &mut Placer<'_>, room: &RoomZone, rng: &mut StdRng) {
    let blue_bedding = rng.gen_bool(0.5);
    let [cx, cz] = room.center_xz();
    let double = room.width_m() >= 3.4;

    let _ = placer.try_place_rug(cx - 0.15, room.min_z_m + 1.35, room.width_m() - 1.0, 2.15);

    let bed_asset = if !double {
        CatalogAssetId::BedSingleSage
    } else if blue_bedding {
        CatalogAssetId::BedDoubleNavy
    } else {
        CatalogAssetId::BedDoubleCoral
    };
    let bed_group = PlacementGroup::single(bed_asset);
    let _ = placer.try_place_any(
        &bed_group,
        &[
            (room.min_x_m + 1.12, room.min_z_m + 1.04, FRAC_PI_2),
            (room.max_x_m - 1.12, room.min_z_m + 1.04, -FRAC_PI_2),
            (cx - 0.35, room.min_z_m + 1.12, 0.0),
            (room.min_x_m + 1.12, cz, FRAC_PI_2),
            (room.max_x_m - 1.12, cz, -FRAC_PI_2),
        ],
    );

    let stand = nightstand_group(false);
    let _ = placer.try_place_any(
        &stand,
        &[
            (room.min_x_m + 0.45, room.max_z_m - 0.58, FRAC_PI_2),
            (room.min_x_m + 0.48, room.min_z_m + 0.48, 0.0),
            (room.max_x_m - 0.48, room.min_z_m + 0.48, 0.0),
        ],
    );
    let _ = placer.try_place_any(
        &stand,
        &[
            (room.max_x_m - 0.48, room.min_z_m + 0.48, 0.0),
            (cx + 0.85, room.min_z_m + 0.48, 0.0),
        ],
    );

    let chest = dresser_group(false);
    let _ = placer.try_place_any(
        &chest,
        &[
            (room.max_x_m - 0.46, cz - 0.15, -FRAC_PI_2),
            (room.min_x_m + 0.46, cz - 0.15, FRAC_PI_2),
            (cx + 0.70, room.min_z_m + 0.44, 0.0),
            (cx + 0.80, room.max_z_m - 0.48, PI),
        ],
    );

    let armoire = PlacementGroup::single(CatalogAssetId::WardrobeWood);
    let _ = placer.try_place_any(
        &armoire,
        &[
            (room.max_x_m - 0.44, room.max_z_m - 0.85, -FRAC_PI_2),
            (room.min_x_m + 0.44, room.max_z_m - 0.85, FRAC_PI_2),
            (room.max_x_m - 0.78, room.min_z_m + 0.44, 0.0),
        ],
    );
}

fn fill_bathroom(placer: &mut Placer<'_>, room: &RoomZone) {
    let [cx, cz] = room.center_xz();

    let tub = PlacementGroup::single(CatalogAssetId::Bathtub);
    let _ = placer.try_place_any(
        &tub,
        &[
            (cx, room.min_z_m + 0.52, 0.0),
            (room.max_x_m - 0.52, cz, -FRAC_PI_2),
            (room.min_x_m + 0.52, cz, FRAC_PI_2),
        ],
    );

    let vanity = PlacementGroup::from_recipe(BATHROOM_VANITY_RECIPE);
    let _ = placer.try_place_any(
        &vanity,
        &[
            (room.max_x_m - 0.48, cz + 0.20, -FRAC_PI_2),
            (room.min_x_m + 0.48, cz + 0.20, FRAC_PI_2),
            (cx + 0.60, room.min_z_m + 0.48, 0.0),
        ],
    );

    let loo = PlacementGroup::single(CatalogAssetId::Toilet);
    let _ = placer.try_place_any(
        &loo,
        &[
            (room.min_x_m + 0.50, room.min_z_m + 0.52, 0.0),
            (room.max_x_m - 0.50, room.max_z_m - 0.55, PI),
            (room.min_x_m + 0.50, cz - 0.40, FRAC_PI_2),
        ],
    );

    let rack = PlacementGroup::single(CatalogAssetId::TowelRack);
    let _ = placer.try_place_any(
        &rack,
        &[
            (room.min_x_m + 0.28, room.max_z_m - 0.70, FRAC_PI_2),
            (room.max_x_m - 0.28, room.min_z_m + 0.70, -FRAC_PI_2),
            (cx, room.max_z_m - 0.28, PI),
        ],
    );
}

fn fill_bunk_room(placer: &mut Placer<'_>, room: &RoomZone, rng: &mut StdRng) {
    let bunk_asset = if rng.gen_bool(0.5) {
        CatalogAssetId::BunkBedBlue
    } else {
        CatalogAssetId::BunkBedWarm
    };
    let bunk = PlacementGroup::single(bunk_asset);
    let locker = PlacementGroup::single(CatalogAssetId::Footlocker);

    let z_positions = [room.min_z_m + 1.15, room.max_z_m - 1.35];
    for &z in &z_positions {
        let _ = placer.try_place(&bunk, room.min_x_m + 1.15, z, FRAC_PI_2);
        let _ = placer.try_place(&locker, room.min_x_m + 2.45, z, FRAC_PI_2);
    }
    let _ = placer.try_place(&bunk, room.max_x_m - 1.15, room.min_z_m + 1.15, -FRAC_PI_2);
    let stand = nightstand_group(false);
    let _ = placer.try_place(&stand, room.max_x_m - 0.48, room.max_z_m - 0.65, -FRAC_PI_2);
    placer.try_floor_prop(room.center_xz()[0], room.min_z_m + 0.8, 0.2, PropKind::Suitcase, 1.0);
}

fn fill_dining_hall(placer: &mut Placer<'_>, room: &RoomZone) {
    let [cx, cz] = room.center_xz();
    if room.kind == RoomKind::DiningHall {
        let _ = placer.try_place_rug(cx, cz, room.width_m() - 1.2, room.depth_m() - 1.4);
    }
    let table_a = dining_table_group(true);

    if room.depth_m() >= 5.2 {
        let _ = placer.try_place(&table_a, cx, cz - 1.35, 0.0);
        let _ = placer.try_place(&table_a, cx, cz + 1.25, 0.0);
    } else {
        let _ = placer.try_place_any(&table_a, &[(cx, cz, 0.0), (cx - 0.60, cz, 0.0)]);
    }

    let shelf = PlacementGroup::single(CatalogAssetId::BookshelfMedium);
    let _ = placer.try_place_any(
        &shelf,
        &[
            (room.min_x_m + 0.42, cz, FRAC_PI_2),
            (cx, room.min_z_m + 0.42, 0.0),
        ],
    );
    let plant = PlacementGroup::single(CatalogAssetId::FloorPlanterWood);
    let _ = placer.try_place(&plant, room.max_x_m - 0.55, room.min_z_m + 0.55, 0.0);
}

fn fill_armory(placer: &mut Placer<'_>, room: &RoomZone) {
    let [cx, cz] = room.center_xz();
    let rack = storage_rack_group(PropKind::Cannonball);
    let _ = placer.try_place(&rack, room.max_x_m - 0.55, cz - 1.30, -FRAC_PI_2);
    let _ = placer.try_place(&rack, room.max_x_m - 0.55, cz + 1.30, -FRAC_PI_2);
    let bench = PlacementGroup::from_recipe(WORKBENCH_RECIPE)
        .with_prop(-0.18, 0.89, 0.08, PropKind::CanStack, 1.0);
    let _ = placer.try_place_any(
        &bench,
        &[(cx, room.min_z_m + 0.55, 0.0), (cx, room.max_z_m - 0.55, PI)],
    );
    let locker = PlacementGroup::single(CatalogAssetId::Footlocker);
    let _ = placer.try_place(&locker, room.min_x_m + 0.65, room.min_z_m + 0.65, FRAC_PI_2);
    placer.try_floor_prop(cx, cz, 0.0, PropKind::Barrel, 1.0);
}

fn fill_retail_floor(
    placer: &mut Placer<'_>,
    archetype: BuildingArchetype,
    room: &RoomZone,
    rng: &mut StdRng,
) {
    let [cx, cz] = room.center_xz();
    match archetype {
        BuildingArchetype::FarmMarket => {
            let bin = PlacementGroup::single(CatalogAssetId::ProduceBin)
                .with_prop(0.0, 0.94, 0.05, PropKind::Apple, 1.0);
            let _ = placer.try_place(&bin, cx - 1.5, cz - 0.3, 0.0);
            let _ = placer.try_place(&bin, cx + 1.2, cz - 0.3, 0.0);
            let _ = placer.try_place(&bin, room.min_x_m + 0.68, cz + 0.9, FRAC_PI_2);
            let sign = wall_menu_group(1.5, true);
            let _ = placer.try_place(&sign, cx, room.min_z_m + 0.22, 0.0);
            placer.try_floor_prop(cx, room.min_z_m + 0.9, 0.2, PropKind::AppleBasket, 1.0);
            placer.try_floor_prop(cx - 1.0, cz + 1.4, 0.5, PropKind::Pumpkin, 1.0);
        }
        BuildingArchetype::SeafoodMarket => {
            let ice = PlacementGroup::single(CatalogAssetId::SeafoodIceCounter)
                .with_prop(-0.75, 1.00, 0.0, PropKind::FloppyFish, 1.0)
                .with_prop(0.75, 1.00, 0.0, PropKind::FloppyFish, 1.0);
            let _ = placer.try_place(&ice, cx - 2.4, cz - 0.2, 0.0);
            let _ = placer.try_place(&ice, cx + 1.8, cz - 0.2, 0.0);
            let _ = placer.try_place(&ice, room.min_x_m + 0.70, cz + 0.8, FRAC_PI_2);
            let sign = wall_menu_group(1.8, true);
            let _ = placer.try_place(&sign, cx, room.min_z_m + 0.22, 0.0);
            placer.try_floor_prop(cx, cz + 1.2, 0.1, PropKind::SeafoodCrate, 1.0);
        }
        BuildingArchetype::StripShopBoutique => {
            let _ = placer.try_place_rug(cx, cz, 3.2, 2.2);
            let display = PlacementGroup::from_recipe(BOUTIQUE_DISPLAY_RECIPE)
                .with_prop(0.56, 0.795, -0.14, PropKind::PottedPlant, 0.65);
            let _ = placer.try_place(&display, cx - 1.35, cz, 0.0);
            let _ = placer.try_place(&display, cx + 1.35, cz, 0.0);
            let rack = PlacementGroup::single(CatalogAssetId::GarmentRack);
            let _ = placer.try_place(&rack, room.min_x_m + 0.55, cz + 1.25, FRAC_PI_2);
            let _ = placer.try_place(&rack, room.min_x_m + 0.55, cz - 1.40, FRAC_PI_2);
            let mirror = PlacementGroup::single(CatalogAssetId::StandingMirror);
            let _ = placer.try_place_any(
                &mirror,
                &[
                    (room.max_x_m - 0.45, room.min_z_m + 0.85, -FRAC_PI_2),
                    (cx, room.min_z_m + 0.45, 0.0),
                ],
            );
            let plant = PlacementGroup::single(CatalogAssetId::FloorPlanterMarble);
            let _ = placer.try_place(&plant, room.min_x_m + 0.60, room.max_z_m - 0.60, 0.0);
        }
        _ => {
            let aisle_full = PlacementGroup::from_recipe(&retail_aisle_recipe(true))
                .with_prop(0.0, 1.83, 0.0, PropKind::CanStack, 1.0);
            let aisle_gondola = PlacementGroup::single(CatalogAssetId::RetailGondola)
                .with_prop(0.0, 1.83, 0.0, PropKind::CanStack, 1.0);
            let aisle_xs = [
                room.min_x_m + 1.65,
                room.min_x_m + 3.95,
                room.min_x_m + 6.25,
            ];
            for &x in &aisle_xs {
                if x + 0.65 >= room.max_x_m {
                    continue;
                }
                let placed = placer.try_place_any(
                    &aisle_full,
                    &[
                        (x, cz + 0.20, FRAC_PI_2),
                        (x, cz + 0.85, FRAC_PI_2),
                        (x, cz - 0.45, FRAC_PI_2),
                        (x + 0.45, cz + 0.45, FRAC_PI_2),
                    ],
                );
                if !placed {
                    let _ = placer.try_place_any(
                        &aisle_gondola,
                        &[
                            (x, room.max_z_m - 1.65, FRAC_PI_2),
                            (x, cz + 0.45, FRAC_PI_2),
                            (x, room.min_z_m + 1.65, FRAC_PI_2),
                            (x + 0.45, room.max_z_m - 1.65, FRAC_PI_2),
                        ],
                    );
                }
            }
            let endcap = PlacementGroup::single(CatalogAssetId::ProduceBin)
                .with_prop(0.0, 0.94, 0.05, PropKind::Apple, 1.0);
            let _ = placer.try_place_any(
                &endcap,
                &[
                    (room.min_x_m + 1.85, room.max_z_m - 1.25, 0.0),
                    (room.min_x_m + 2.85, room.max_z_m - 1.35, 0.0),
                    (cx - 1.60, room.max_z_m - 1.35, 0.0),
                ],
            );
            let cooler = PlacementGroup::single(CatalogAssetId::ChilledCoolerCase);
            let _ = placer.try_place_any(
                &cooler,
                &[
                    (room.min_x_m + 0.52, room.max_z_m - 1.75, FRAC_PI_2),
                    (cx - 0.85, room.min_z_m + 0.52, 0.0),
                ],
            );
            let _ = placer.try_place_any(
                &cooler,
                &[
                    (cx + 1.10, room.min_z_m + 0.52, 0.0),
                    (room.min_x_m + 0.52, room.min_z_m + 1.55, FRAC_PI_2),
                ],
            );
            if rng.gen_bool(0.75) {
                placer.try_floor_prop(cx + 0.8, room.max_z_m - 1.3, 0.3, PropKind::ShoppingCart, 1.0);
            }
        }
    }
}

fn fill_checkout(placer: &mut Placer<'_>, archetype: BuildingArchetype, room: &RoomZone) {
    let [cx, cz] = room.center_xz();
    let counter_asset = match archetype {
        BuildingArchetype::MidwayBooth | BuildingArchetype::ArcadeHall => {
            CatalogAssetId::CheckoutCounterCoral
        }
        BuildingArchetype::FarmMarket | BuildingArchetype::BoatHouse => {
            CatalogAssetId::CheckoutCounterWood
        }
        BuildingArchetype::StripShopBoutique => CatalogAssetId::CheckoutCounterMarble,
        BuildingArchetype::StripShopGrocery | BuildingArchetype::UrbanMidriseRetail => {
            CatalogAssetId::CheckoutCounterGrocery
        }
        _ => CatalogAssetId::CheckoutCounterWood,
    };
    let counter = checkout_group(counter_asset);
    let _ = placer.try_place_any(
        &counter,
        &[
            (cx, cz - 0.35, 0.0),
            (room.max_x_m - 0.95, cz, -FRAC_PI_2),
            (cx, room.min_z_m + 0.95, 0.0),
        ],
    );
    let back_shelf = PlacementGroup::from_recipe(&retail_aisle_recipe(false))
        .with_prop(0.0, 1.83, 0.0, PropKind::CanStack, 1.0);
    let _ = placer.try_place_any(
        &back_shelf,
        &[
            (room.max_x_m - 0.45, cz, -FRAC_PI_2),
            (cx, room.min_z_m + 0.45, 0.0),
        ],
    );
    if matches!(archetype, BuildingArchetype::MidwayBooth | BuildingArchetype::ArcadeHall) {
        placer.try_floor_prop(room.min_x_m + 0.8, cz + 0.8, 0.0, PropKind::Balloon, 1.0);
    }
}

fn fill_cafe_seating(placer: &mut Placer<'_>, room: &RoomZone, rng: &mut StdRng) {
    let use_marble = rng.gen_bool(0.5);
    let table_pie = bistro_table_group(use_marble, true);
    let table_cup = bistro_table_group(use_marble, false);
    let [cx, cz] = room.center_xz();

    if room.width_m() >= 5.0 && room.depth_m() >= 4.5 {
        let banquette = PlacementGroup::single(CatalogAssetId::SofaWarm);
        let _ = placer.try_place_any(
            &banquette,
            &[
                (room.min_x_m + 0.65, room.max_z_m - 1.55, FRAC_PI_2),
                (room.min_x_m + 1.45, room.max_z_m - 0.65, PI),
            ],
        );
    }

    let cols = ((room.width_m() - 0.6) / 2.25).floor().clamp(1.0, 3.0) as usize;
    let rows = ((room.depth_m() - 0.6) / 2.20).floor().clamp(1.0, 3.0) as usize;
    let mut placed_tables = 0usize;
    for r in 0..rows {
        for c in 0..cols {
            if placed_tables >= 5 {
                break;
            }
            let x = room.min_x_m + room.width_m() * ((c as f32 + 0.5) / cols as f32);
            let z = room.min_z_m + room.depth_m() * ((r as f32 + 0.5) / rows as f32);
            let tbl = if (r + c) % 2 == 0 { &table_pie } else { &table_cup };
            if placer.try_place_any(
                tbl,
                &[
                    (x, z, 0.0),
                    (x, z, FRAC_PI_2),
                    (x + 0.45, z, 0.0),
                    (x - 0.45, z, 0.0),
                    (x, z + 0.45, 0.0),
                    (x, z - 0.45, 0.0),
                ],
            ) {
                placed_tables += 1;
            }
        }
    }
    if placed_tables < 2 {
        let _ = placer.try_place_any(
            &table_cup,
            &[
                (cx - 1.1, cz + 0.6, 0.0),
                (cx + 0.8, cz - 0.4, FRAC_PI_2),
                (room.min_x_m + 1.5, room.max_z_m - 1.4, 0.0),
            ],
        );
    }

    let planter = PlacementGroup::single(CatalogAssetId::FloorPlanterTerracotta);
    let _ = placer.try_place_any(
        &planter,
        &[
            (room.min_x_m + 0.55, room.max_z_m - 0.55, 0.0),
            (room.max_x_m - 0.55, room.max_z_m - 0.55, 0.0),
        ],
    );
    let lamp = PlacementGroup::single(CatalogAssetId::FloorLamp);
    let _ = placer.try_place_any(
        &lamp,
        &[
            (room.min_x_m + 0.48, room.min_z_m + 0.48, 0.0),
            (room.min_x_m + 0.48, room.max_z_m - 0.48, 0.0),
        ],
    );
}

fn fill_service_counter(
    placer: &mut Placer<'_>,
    archetype: BuildingArchetype,
    room: &RoomZone,
) {
    let [cx, cz] = room.center_xz();
    if archetype == BuildingArchetype::BusinessBankHall {
        let teller_grand = reception_desk_group(true);
        let teller_std = reception_desk_group(false);
        let placed = placer.try_place_any(
            &teller_grand,
            &[
                (cx, room.min_z_m + 1.05, 0.0),
                (room.max_x_m - 1.05, cz, -FRAC_PI_2),
            ],
        );
        if !placed {
            let _ = placer.try_place_any(
                &teller_std,
                &[
                    (cx, room.min_z_m + 1.05, 0.0),
                    (room.max_x_m - 1.05, cz, -FRAC_PI_2),
                ],
            );
        }
        let planter = PlacementGroup::single(CatalogAssetId::FloorPlanterMarble);
        let _ = placer.try_place_any(
            &planter,
            &[
                (room.max_x_m - 0.60, room.max_z_m - 0.70, 0.0),
                (room.max_x_m - 0.60, room.min_z_m + 0.70, 0.0),
            ],
        );
        placer.try_floor_prop(
            room.max_x_m - 0.90,
            cz + 0.60,
            0.0,
            PropKind::VelvetStanchion,
            1.0,
        );
        return;
    }

    let bar = PlacementGroup::from_recipe(CAFE_SERVICE_BAR_RECIPE)
        .with_prop(0.09, 0.98, -0.10, PropKind::CoffeeCup, 1.0)
        .with_prop(0.09, 0.98, 0.24, PropKind::PieTray, 1.0);
    let _ = placer.try_place_any(
        &bar,
        &[
            (room.max_x_m - 1.15, cz, -FRAC_PI_2),
            (cx, room.min_z_m + 1.05, 0.0),
        ],
    );
    let menu = wall_menu_group(((room.depth_m() - 2.2) * 0.72).clamp(1.4, 2.2), true);
    let _ = placer.try_place_any(
        &menu,
        &[
            (room.max_x_m - 0.22, cz, -FRAC_PI_2),
            (cx, room.min_z_m + 0.22, 0.0),
        ],
    );
    placer.try_floor_prop(room.max_x_m - 0.55, room.max_z_m - 0.75, 0.0, PropKind::TrashCan, 1.0);
}

fn fill_office(placer: &mut Placer<'_>, room: &RoomZone, rng: &mut StdRng) {
    let wood_dark = !rng.gen_bool(0.6);
    let desk = office_desk_group(wood_dark);
    let [cx, cz] = room.center_xz();

    if room.width_m() >= 4.8 && room.depth_m() >= 4.2 {
        let station_groups: &[&[(f32, f32, f32)]] = &[
            &[
                (room.min_x_m + 1.40, room.max_z_m - 1.40, PI),
                (room.min_x_m + 1.40, cz + 1.35, 0.0),
                (room.min_x_m + 2.25, room.max_z_m - 1.40, PI),
            ],
            &[
                (room.min_x_m + 2.35, cz - 0.55, 0.0),
                (room.min_x_m + 1.45, cz - 1.05, 0.0),
                (room.min_x_m + 2.35, cz + 0.25, FRAC_PI_2),
            ],
            &[
                (room.max_x_m - 1.35, cz - 0.85, 0.0),
                (room.max_x_m - 1.25, cz - 0.25, -FRAC_PI_2),
            ],
            &[
                (room.max_x_m - 1.35, cz + 1.15, 0.0),
                (cx + 0.25, cz + 1.15, PI),
                (room.max_x_m - 1.25, room.max_z_m - 1.55, -FRAC_PI_2),
            ],
        ];
        for group in station_groups {
            let _ = placer.try_place_any(&desk, group);
        }
    } else {
        let _ = placer.try_place_any(
            &desk,
            &[
                (cx, room.min_z_m + 1.05, 0.0),
                (room.max_x_m - 1.05, cz, -FRAC_PI_2),
                (room.min_x_m + 1.05, cz, FRAC_PI_2),
            ],
        );
    }

    let cab = PlacementGroup::single(CatalogAssetId::FilingCabinet);
    let _ = placer.try_place_any(
        &cab,
        &[
            (room.max_x_m - 0.45, room.min_z_m + 0.55, -FRAC_PI_2),
            (room.min_x_m + 0.45, room.min_z_m + 0.55, FRAC_PI_2),
            (room.min_x_m + 0.45, room.max_z_m - 0.55, FRAC_PI_2),
        ],
    );
    let cooler = PlacementGroup::single(CatalogAssetId::WaterCooler);
    let _ = placer.try_place_any(
        &cooler,
        &[
            (room.max_x_m - 0.45, room.min_z_m + 1.35, -FRAC_PI_2),
            (room.min_x_m + 0.45, room.max_z_m - 0.55, 0.0),
            (room.max_x_m - 0.45, room.max_z_m - 0.55, -FRAC_PI_2),
        ],
    );
    let shelf = PlacementGroup::single(CatalogAssetId::BookshelfMedium);
    let _ = placer.try_place_any(
        &shelf,
        &[
            (room.min_x_m + 0.42, room.max_z_m - 1.15, FRAC_PI_2),
            (room.max_x_m - 0.42, room.min_z_m + 1.35, -FRAC_PI_2),
            (cx, room.min_z_m + 0.42, 0.0),
        ],
    );
    let plant = PlacementGroup::single(CatalogAssetId::FloorPlanterWood);
    let _ = placer.try_place_any(
        &plant,
        &[
            (room.min_x_m + 0.55, room.max_z_m - 0.55, 0.0),
            (room.max_x_m - 0.55, room.max_z_m - 0.55, 0.0),
            (room.max_x_m - 0.55, room.min_z_m + 0.55, 0.0),
        ],
    );
    placer.try_floor_prop(room.max_x_m - 0.55, room.max_z_m - 0.65, 0.0, PropKind::TrashCan, 1.0);
}

fn fill_reception(placer: &mut Placer<'_>, archetype: BuildingArchetype, room: &RoomZone) {
    let [cx, cz] = room.center_xz();
    if archetype == BuildingArchetype::MegaBlockCorporateLobby {
        let _ = placer.try_place_rug(cx, cz, room.width_m() - 1.2, room.depth_m() - 1.8);
        let lounge_sofa = PlacementGroup::single(CatalogAssetId::SofaNavy);
        let _ = placer.try_place(&lounge_sofa, room.max_x_m - 0.72, cz, -FRAC_PI_2);
        let chair = PlacementGroup::single(CatalogAssetId::ArmchairFabric);
        let _ = placer.try_place(&chair, cx, room.min_z_m + 0.90, 0.0);
        let _ = placer.try_place(&chair, cx, room.max_z_m - 1.15, PI);
        let tbl = coffee_table_group(true, false);
        let _ = placer.try_place(&tbl, cx - 0.25, cz, FRAC_PI_2);
        let lamp = PlacementGroup::single(CatalogAssetId::FloorLamp);
        let _ = placer.try_place(&lamp, room.max_x_m - 0.55, room.min_z_m + 0.65, 0.0);
        let planter = PlacementGroup::single(CatalogAssetId::FloorPlanterMarble);
        let _ = placer.try_place(&planter, room.max_x_m - 0.60, room.max_z_m - 0.70, 0.0);
        return;
    }

    let grand = matches!(
        archetype,
        BuildingArchetype::WildernessLodge | BuildingArchetype::BusinessBankHall
    );
    let desk_primary = reception_desk_group(grand);
    let desk_fallback = reception_desk_group(false);
    let candidates = [
        (cx, cz - 0.35, 0.0),
        (room.max_x_m - 1.10, cz, -FRAC_PI_2),
        (cx, room.min_z_m + 1.05, 0.0),
    ];
    if !placer.try_place_any(&desk_primary, &candidates) && grand {
        let _ = placer.try_place_any(&desk_fallback, &candidates);
    }

    let chair = PlacementGroup::single(CatalogAssetId::ArmchairFabric);
    let _ = placer.try_place(&chair, room.max_x_m - 0.72, room.max_z_m - 0.85, -FRAC_PI_2);
    let planter_asset = if archetype == BuildingArchetype::BusinessBankHall {
        CatalogAssetId::FloorPlanterMarble
    } else if grand {
        CatalogAssetId::FloorPlanterWood
    } else {
        CatalogAssetId::FloorPlanterTerracotta
    };
    let planter = PlacementGroup::single(planter_asset);
    let _ = placer.try_place(&planter, room.min_x_m + 0.60, room.min_z_m + 0.60, 0.0);
    if archetype == BuildingArchetype::BusinessBankHall {
        placer.try_floor_prop(
            room.min_x_m + 1.05,
            room.min_z_m + 1.25,
            0.0,
            PropKind::VelvetStanchion,
            1.0,
        );
    }
}

fn fill_conference_room(placer: &mut Placer<'_>, room: &RoomZone) {
    let [cx, cz] = room.center_xz();
    let table_large = conference_table_group(room.width_m() >= 4.6);
    let compact_table = conference_table_group(false);
    let placed = placer.try_place_any(
        &table_large,
        &[
            (cx, room.min_z_m + 1.15, 0.0),
            (cx, cz, 0.0),
            (cx, cz - 0.35, 0.0),
            (cx, cz - 0.20, FRAC_PI_2),
        ],
    );
    if !placed {
        let _ = placer.try_place_any(
            &compact_table,
            &[
                (cx, room.min_z_m + 1.10, 0.0),
                (room.min_x_m + 1.35, room.min_z_m + 1.10, 0.0),
                (cx, cz, FRAC_PI_2),
            ],
        );
    }
    let board = presentation_board_group((room.width_m() * 0.55).clamp(1.6, 2.6));
    let _ = placer.try_place_any(
        &board,
        &[
            (cx, room.min_z_m + 0.22, 0.0),
            (room.max_x_m - 0.22, cz, -FRAC_PI_2),
        ],
    );
    let shelf = PlacementGroup::single(CatalogAssetId::BookshelfMedium);
    let _ = placer.try_place_any(
        &shelf,
        &[
            (room.min_x_m + 0.42, cz, FRAC_PI_2),
            (room.max_x_m - 0.42, cz, -FRAC_PI_2),
        ],
    );
}

fn fill_break_room(placer: &mut Placer<'_>, room: &RoomZone) {
    let [cx, cz] = room.center_xz();
    let counter = kitchen_group(true, false, false, true);
    let _ = placer.try_place_any(
        &counter,
        &[(cx, room.min_z_m + 0.52, 0.0), (room.max_x_m - 0.52, cz, -FRAC_PI_2)],
    );
    let fridge = PlacementGroup::single(CatalogAssetId::RefrigeratorStainless);
    let _ = placer.try_place(&fridge, room.max_x_m - 0.55, room.min_z_m + 0.60, -FRAC_PI_2);
    let table = bistro_table_group(false, true);
    let _ = placer.try_place(&table, cx - 0.40, cz + 0.55, 0.0);
}

fn fill_storage_room(placer: &mut Placer<'_>, archetype: BuildingArchetype, room: &RoomZone) {
    let [cx, cz] = room.center_xz();
    let prop_kind = match archetype {
        BuildingArchetype::FarmMarket | BuildingArchetype::BotanicalConservatory => {
            PropKind::AppleBasket
        }
        BuildingArchetype::SeafoodMarket => PropKind::SeafoodCrate,
        BuildingArchetype::BackstageHall => PropKind::Instrument,
        _ => PropKind::CanStack,
    };
    let rack = storage_rack_group(prop_kind);
    let _ = placer.try_place(&rack, cx, room.min_z_m + 0.55, 0.0);
    let side_rack = storage_rack_group(PropKind::Barrel);
    let _ = placer.try_place(&side_rack, room.min_x_m + 0.55, cz, FRAC_PI_2);
    let _ = placer.try_place(&side_rack, room.max_x_m - 0.55, cz, -FRAC_PI_2);
    placer.try_floor_prop(cx + 0.6, cz + 0.4, 0.2, PropKind::Barrel, 1.0);
}

fn fill_lobby(placer: &mut Placer<'_>, room: &RoomZone, rng: &mut StdRng) {
    let [cx, cz] = room.center_xz();
    let desk = reception_desk_group(true);
    let _ = placer.try_place(&desk, cx, cz - 1.4, 0.0);

    let _ = placer.try_place_rug(room.min_x_m + 1.85, cz + 1.2, 2.4, 2.4);
    let _ = placer.try_place_rug(room.max_x_m - 1.85, cz + 1.2, 2.4, 2.4);

    let couch = PlacementGroup::single(pick_sofa_asset(rng));
    let _ = placer.try_place(&couch, room.min_x_m + 1.05, cz + 1.2, FRAC_PI_2);
    let _ = placer.try_place(&couch, room.max_x_m - 1.05, cz + 1.2, -FRAC_PI_2);

    let table = coffee_table_group(true, false);
    let _ = placer.try_place(&table, room.min_x_m + 2.35, cz + 1.2, FRAC_PI_2);
    let _ = placer.try_place(&table, room.max_x_m - 2.35, cz + 1.2, -FRAC_PI_2);

    let planter = PlacementGroup::single(CatalogAssetId::FloorPlanterMarble);
    let _ = placer.try_place(&planter, cx - 2.4, cz - 1.4, 0.0);
    let _ = placer.try_place(&planter, cx + 2.4, cz - 1.4, 0.0);

    let lamp = PlacementGroup::single(CatalogAssetId::FloorLamp);
    let _ = placer.try_place(&lamp, room.min_x_m + 0.60, cz - 0.2, 0.0);
    let _ = placer.try_place(&lamp, room.max_x_m - 0.60, cz - 0.2, 0.0);
}

fn fill_atrium(placer: &mut Placer<'_>, room: &RoomZone, rng: &mut StdRng) {
    let [cx, cz] = room.center_xz();
    let bench = PlacementGroup::single(CatalogAssetId::CommuterBench);
    let _ = placer.try_place(&bench, cx - 2.3, cz, FRAC_PI_2);
    let _ = placer.try_place(&bench, cx + 2.3, cz, -FRAC_PI_2);
    let kiosk = PlacementGroup::from_recipe(BOUTIQUE_DISPLAY_RECIPE)
        .with_prop(0.56, 0.795, -0.14, PropKind::PottedPlant, 0.65);
    let _ = placer.try_place(&kiosk, cx, cz - 1.8, 0.0);
    let planter = PlacementGroup::single(CatalogAssetId::FloorPlanterMarble);
    let _ = placer.try_place(&planter, room.min_x_m + 0.85, room.min_z_m + 0.85, 0.0);
    let _ = placer.try_place(&planter, room.max_x_m - 0.85, room.min_z_m + 0.85, 0.0);
    let lamp = PlacementGroup::single(CatalogAssetId::FloorLamp);
    let _ = placer.try_place(&lamp, cx - 2.3, cz - 1.6, 0.0);
    let _ = placer.try_place(&lamp, cx + 2.3, cz - 1.6, 0.0);
    if rng.gen_bool(0.6) {
        placer.try_floor_prop(cx + 1.5, cz + 1.4, 0.0, PropKind::PottedPlant, 1.0);
    }
}

fn fill_arcade_floor(placer: &mut Placer<'_>, room: &RoomZone, rng: &mut StdRng) {
    let variants = [
        CatalogAssetId::ArcadeCabinetBlue,
        CatalogAssetId::ArcadeCabinetCoral,
        CatalogAssetId::ArcadeCabinetYellow,
    ];
    let mut idx = rng.gen_range(0..variants.len());

    let mut z = room.min_z_m + 1.0;
    while z <= room.max_z_m - 0.9 {
        let cab = PlacementGroup::single(variants[idx % variants.len()]);
        let _ = placer.try_place(&cab, room.min_x_m + 0.55, z, FRAC_PI_2);
        idx += 1;
        z += 1.15;
    }

    let [cx, cz] = room.center_xz();
    for dz in [-0.65_f32, 0.65] {
        let cab_a = PlacementGroup::single(variants[idx % variants.len()]);
        let _ = placer.try_place(&cab_a, cx - 0.50, cz + dz, -FRAC_PI_2);
        idx += 1;
        let cab_b = PlacementGroup::single(variants[idx % variants.len()]);
        let _ = placer.try_place(&cab_b, cx + 0.50, cz + dz, FRAC_PI_2);
        idx += 1;
    }
    placer.try_floor_prop(cx, room.max_z_m - 1.2, 0.0, PropKind::RedSoloCupProp, 1.0);
}

fn fill_pro_shop(placer: &mut Placer<'_>, room: &RoomZone) {
    let [cx, cz] = room.center_xz();
    let counter = checkout_group(CatalogAssetId::CheckoutCounterWood);
    let _ = placer.try_place(&counter, cx, cz - 0.2, 0.0);
    let display = PlacementGroup::from_recipe(&retail_aisle_recipe(false))
        .with_prop(0.0, 1.83, 0.0, PropKind::GolfBall, 1.0);
    let _ = placer.try_place(&display, room.max_x_m - 0.48, cz, -FRAC_PI_2);
    let rack = PlacementGroup::single(CatalogAssetId::GarmentRack);
    let _ = placer.try_place(&rack, room.min_x_m + 0.55, cz - 0.4, FRAC_PI_2);
    placer.try_floor_prop(cx - 0.7, cz + 1.1, 0.2, PropKind::GolfBall, 1.0);
}

fn fill_locker_room(placer: &mut Placer<'_>, room: &RoomZone) {
    let [cx, cz] = room.center_xz();
    let lockers = PlacementGroup::from_recipe(&locker_bank_recipe(5));
    let _ = placer.try_place(&lockers, cx - 2.6, room.min_z_m + 0.45, 0.0);
    let _ = placer.try_place(&lockers, cx + 2.6, room.min_z_m + 0.45, 0.0);
    let bench = PlacementGroup::single(CatalogAssetId::CommuterBench);
    let _ = placer.try_place(&bench, cx - 2.4, cz + 0.55, 0.0);
    let _ = placer.try_place(&bench, cx + 2.4, cz + 0.55, 0.0);
    let towels = PlacementGroup::single(CatalogAssetId::TowelRack);
    let _ = placer.try_place(&towels, room.max_x_m - 0.30, cz, -FRAC_PI_2);
}

fn fill_green_room(placer: &mut Placer<'_>, room: &RoomZone) {
    let [cx, cz] = room.center_xz();
    let _ = placer.try_place_rug(cx, cz + 0.25, room.width_m() - 1.2, room.depth_m() - 1.4);
    let couch = PlacementGroup::single(CatalogAssetId::SofaVelvet);
    let _ = placer.try_place(&couch, room.min_x_m + 0.68, cz + 1.2, FRAC_PI_2);
    let _ = placer.try_place(&couch, cx, room.min_z_m + 0.68, 0.0);
    let table = coffee_table_group(false, true);
    let _ = placer.try_place(&table, cx, cz + 0.4, 0.0);
    let lamp = PlacementGroup::single(CatalogAssetId::FloorLamp);
    let _ = placer.try_place(&lamp, room.min_x_m + 0.50, room.min_z_m + 0.50, 0.0);
    placer.try_floor_prop(cx + 0.8, cz - 0.6, 0.3, PropKind::Instrument, 1.0);
}

fn fill_dressing_room(placer: &mut Placer<'_>, room: &RoomZone) {
    let [cx, cz] = room.center_xz();
    let vanity = PlacementGroup::from_recipe(DRESSING_VANITY_RECIPE)
        .with_prop(-0.45, 0.80, 0.06, PropKind::CoffeeCup, 1.0);
    let _ = placer.try_place(&vanity, cx, room.min_z_m + 0.62, 0.0);
    let _ = placer.try_place(&vanity, room.max_x_m - 0.62, cz - 0.8, -FRAC_PI_2);
    let rack = PlacementGroup::single(CatalogAssetId::GarmentRack);
    let _ = placer.try_place(&rack, room.min_x_m + 0.55, cz + 0.6, FRAC_PI_2);
    placer.try_floor_prop(room.min_x_m + 0.8, cz - 0.5, 0.0, PropKind::Suitcase, 1.0);
}

fn fill_concourse(placer: &mut Placer<'_>, archetype: BuildingArchetype, room: &RoomZone) {
    let [cx, cz] = room.center_xz();
    match archetype {
        BuildingArchetype::MegaBlockCorporateLobby => {
            // Functional hoistway elevators replace the legacy fake elevator-door bank; furnish
            // the concourse focal wall with a directory board, seating bench, and marble planters.
            let bench = PlacementGroup::single(CatalogAssetId::CommuterBench);
            let _ = placer.try_place_any(
                &bench,
                &[
                    (cx, room.min_z_m + 0.85, 0.0),
                    (cx + 2.2, room.min_z_m + 0.85, 0.0),
                    (cx - 2.2, room.min_z_m + 0.85, 0.0),
                    (room.max_x_m - 1.2, cz, -FRAC_PI_2),
                ],
            );
            let board = presentation_board_group(2.2);
            let _ = placer.try_place_any(
                &board,
                &[
                    (cx, room.min_z_m + 0.22, 0.0),
                    (cx + 2.2, room.min_z_m + 0.22, 0.0),
                    (room.max_x_m - 0.22, cz, -FRAC_PI_2),
                ],
            );
            let planter = PlacementGroup::single(CatalogAssetId::FloorPlanterMarble);
            let _ = placer.try_place(&planter, room.min_x_m + 0.8, room.min_z_m + 0.8, 0.0);
            let _ = placer.try_place(&planter, room.max_x_m - 0.8, room.min_z_m + 0.8, 0.0);
            let _ = placer.try_place(&planter, room.max_x_m - 0.8, room.max_z_m - 0.8, 0.0);
        }
        BuildingArchetype::RedBarn => {
            placer.try_floor_prop(cx - 0.8, cz, 0.2, PropKind::HayBale, 1.0);
            placer.try_floor_prop(cx - 1.2, cz - 2.2, 0.5, PropKind::MilkCan, 1.0);
            placer.try_floor_prop(cx + 0.4, cz - 2.5, 0.1, PropKind::CiderBarrel, 1.0);
        }
        _ => {
            let bench = PlacementGroup::single(CatalogAssetId::CommuterBench);
            let _ = placer.try_place(&bench, cx, cz - 0.8, 0.0);
            let _ = placer.try_place(&bench, cx, cz + 1.1, 0.0);
            let kiosk = PlacementGroup::single(CatalogAssetId::TicketKiosk);
            let _ = placer.try_place(&kiosk, room.min_x_m + 0.55, cz - 1.4, FRAC_PI_2);
            let _ = placer.try_place(&kiosk, room.min_x_m + 0.55, cz + 1.4, FRAC_PI_2);
            let board = wall_menu_group(2.2, false);
            let _ = placer.try_place(&board, cx, room.min_z_m + 0.22, 0.0);
            placer.try_floor_prop(room.min_x_m + 0.65, room.max_z_m - 0.9, 0.0, PropKind::TrashCan, 1.0);
        }
    }
}

fn fill_barn_stalls(placer: &mut Placer<'_>, room: &RoomZone) {
    let stall = PlacementGroup::from_recipe(LIVESTOCK_STALL_RECIPE);
    let mut z = room.min_z_m + 1.5;
    while z <= room.max_z_m - 1.5 {
        let _ = placer.try_place(&stall, room.min_x_m + 1.45, z, FRAC_PI_2);
        z += 3.0;
    }
    placer.try_floor_prop(room.max_x_m - 0.8, room.min_z_m + 1.2, 0.2, PropKind::HayBale, 1.0);
    placer.try_floor_prop(room.max_x_m - 0.8, room.center_xz()[1], 0.0, PropKind::MilkCan, 1.0);
}

fn fill_tack_room(placer: &mut Placer<'_>, room: &RoomZone) {
    let [cx, cz] = room.center_xz();
    let bench = PlacementGroup::from_recipe(WORKBENCH_RECIPE)
        .with_prop(-0.18, 0.89, 0.08, PropKind::CanStack, 1.0);
    let _ = placer.try_place_any(
        &bench,
        &[(cx, room.min_z_m + 0.55, 0.0), (room.max_x_m - 0.55, cz, -FRAC_PI_2)],
    );
    let rack = storage_rack_group(PropKind::MilkCan);
    let _ = placer.try_place_any(
        &rack,
        &[(room.min_x_m + 0.55, cz, FRAC_PI_2), (cx, room.max_z_m - 0.55, PI)],
    );
    let locker = PlacementGroup::single(CatalogAssetId::Footlocker);
    let _ = placer.try_place(&locker, room.max_x_m - 0.65, room.max_z_m - 0.65, PI);
    placer.try_floor_prop(cx, cz + 0.6, 0.0, PropKind::CiderBarrel, 1.0);
}

fn fill_feed_storage(placer: &mut Placer<'_>, room: &RoomZone) {
    let [cx, cz] = room.center_xz();
    let rack = storage_rack_group(PropKind::HayBale);
    let _ = placer.try_place_any(
        &rack,
        &[(cx, room.min_z_m + 0.55, 0.0), (room.max_x_m - 0.55, cz, -FRAC_PI_2)],
    );
    placer.try_floor_prop(cx - 0.6, cz, 0.3, PropKind::HayBale, 1.0);
    placer.try_floor_prop(cx + 0.7, cz + 0.4, 0.1, PropKind::Barrel, 1.0);
    placer.try_floor_prop(cx, cz - 0.6, 0.4, PropKind::AppleBasket, 1.0);
}

fn fill_workshop(placer: &mut Placer<'_>, archetype: BuildingArchetype, room: &RoomZone) {
    let [cx, cz] = room.center_xz();
    if archetype == BuildingArchetype::SawmillHall {
        let saw = PlacementGroup::single(CatalogAssetId::SawBench)
            .with_prop(-0.96, 1.06, 0.08, PropKind::LogBundle, 0.85);
        let _ = placer.try_place(&saw, cx - 1.2, cz - 0.2, 0.0);
        let lumber = PlacementGroup::single(CatalogAssetId::LumberRack);
        let _ = placer.try_place(&lumber, room.max_x_m - 0.65, cz, -FRAC_PI_2);
        let _ = placer.try_place(&lumber, room.min_x_m + 0.65, cz + 1.4, FRAC_PI_2);
        placer.try_floor_prop(cx + 2.2, cz + 0.8, 0.2, PropKind::LogBundle, 1.0);
        return;
    }

    let bench = PlacementGroup::from_recipe(WORKBENCH_RECIPE)
        .with_prop(-0.18, 0.89, 0.08, PropKind::CanStack, 1.0);
    let _ = placer.try_place_any(
        &bench,
        &[
            (cx, room.min_z_m + 0.55, 0.0),
            (room.min_x_m + 0.55, cz + 0.8, FRAC_PI_2),
            (room.max_x_m - 0.55, cz, -FRAC_PI_2),
        ],
    );
    let rack = storage_rack_group(PropKind::Barrel);
    let _ = placer.try_place_any(
        &rack,
        &[
            (room.min_x_m + 0.55, room.min_z_m + 1.2, FRAC_PI_2),
            (room.min_x_m + 0.55, room.max_z_m - 1.0, FRAC_PI_2),
        ],
    );
    placer.try_floor_prop(cx + 0.5, cz + 0.5, 0.0, PropKind::Barrel, 1.0);
}

fn fill_pump_room(placer: &mut Placer<'_>, room: &RoomZone) {
    let [cx, cz] = room.center_xz();
    let turbine = PlacementGroup::single(CatalogAssetId::PumpTurbine);
    let _ = placer.try_place_any(
        &turbine,
        &[
            (room.min_x_m + 1.15, room.min_z_m + 1.15, 0.0),
            (cx - 2.2, cz, 0.0),
            (cx, room.min_z_m + 1.05, 0.0),
        ],
    );
    let _ = placer.try_place_any(
        &turbine,
        &[
            (room.max_x_m - 1.15, room.min_z_m + 1.15, 0.0),
            (cx + 2.2, cz, 0.0),
            (room.min_x_m + 1.15, room.max_z_m - 1.15, 0.0),
        ],
    );
    placer.try_floor_prop(cx, cz + 0.6, 0.0, PropKind::Barrel, 1.0);
}

fn fill_boat_bay(placer: &mut Placer<'_>, room: &RoomZone) {
    let [cx, cz] = room.center_xz();
    let rack = PlacementGroup::from_recipe(KAYAK_RACK_RECIPE);
    let _ = placer.try_place(&rack, room.min_x_m + 0.85, cz - 1.4, FRAC_PI_2);
    let _ = placer.try_place(&rack, cx, room.min_z_m + 0.85, 0.0);
    placer.try_floor_prop(cx + 0.6, cz + 0.5, 0.2, PropKind::BeachBall, 1.0);
    placer.try_floor_prop(cx - 0.5, cz + 1.2, 0.0, PropKind::Barrel, 1.0);
}

fn fill_exhibit_hall(placer: &mut Placer<'_>, archetype: BuildingArchetype, room: &RoomZone) {
    let [cx, cz] = room.center_xz();
    match archetype {
        BuildingArchetype::AquariumHall => {
            let bench = PlacementGroup::single(CatalogAssetId::CommuterBench);
            let _ = placer.try_place(&bench, cx, room.max_z_m - 1.1, 0.0);
            let _ = placer.try_place(&bench, room.min_x_m + 1.4, cz, FRAC_PI_2);
            let _ = placer.try_place(&bench, room.max_x_m - 1.4, cz, -FRAC_PI_2);
            let case = museum_case_group(CatalogAssetId::MuseumDisplayCaseMarble, PropKind::ModelShip);
            let _ = placer.try_place(&case, room.min_x_m + 0.85, room.max_z_m - 1.2, FRAC_PI_2);
            let _ = placer.try_place(&case, room.max_x_m - 0.85, room.max_z_m - 1.2, -FRAC_PI_2);
        }
        BuildingArchetype::PlanetariumHall => {
            let orb_case = museum_case_group(CatalogAssetId::MuseumDisplayCaseDark, PropKind::PlanetOrb);
            let _ = placer.try_place(&orb_case, room.min_x_m + 0.95, cz - 1.8, FRAC_PI_2);
            let _ = placer.try_place(&orb_case, room.min_x_m + 0.95, cz + 1.6, FRAC_PI_2);
            let console = PlacementGroup::single(CatalogAssetId::ControlConsole)
                .with_prop(0.0, 0.88, 0.22, PropKind::CoffeeCup, 1.0);
            let _ = placer.try_place(&console, room.min_x_m + 0.75, room.min_z_m + 1.4, FRAC_PI_2);
        }
        BuildingArchetype::FairPavilion => {
            let booth = checkout_group(CatalogAssetId::CheckoutCounterYellow);
            let _ = placer.try_place(&booth, room.min_x_m + 1.0, cz + 1.4, FRAC_PI_2);
            let _ = placer.try_place(&booth, room.max_x_m - 1.0, cz + 1.4, -FRAC_PI_2);
            let _ = placer.try_place(&booth, room.max_x_m - 1.0, cz - 1.5, -FRAC_PI_2);
            let judge_tbl = conference_table_group(true);
            let _ = placer.try_place(&judge_tbl, cx, room.min_z_m + 1.5, 0.0);
            placer.try_floor_prop(cx - 1.6, cz, 0.2, PropKind::Pumpkin, 1.0);
        }
        _ => {
            let prop_a = if archetype == BuildingArchetype::MaritimeMuseum {
                PropKind::ModelShip
            } else {
                PropKind::MarbleBust
            };
            let prop_b = if archetype == BuildingArchetype::MaritimeMuseum {
                PropKind::Cannonball
            } else {
                PropKind::GlassCase
            };
            let case_a = museum_case_group(CatalogAssetId::MuseumDisplayCaseVelvet, prop_a);
            let case_b = museum_case_group(CatalogAssetId::MuseumDisplayCaseMarble, prop_b);
            let _ = placer.try_place_any(
                &case_a,
                &[(cx - 1.3, cz, 0.0), (room.max_x_m - 0.9, cz, -FRAC_PI_2)],
            );
            let _ = placer.try_place_any(
                &case_b,
                &[(cx + 1.2, cz - 0.4, 0.0), (cx, room.min_z_m + 1.0, 0.0)],
            );
            placer.try_floor_prop(cx, cz + 1.2, 0.0, PropKind::VelvetStanchion, 1.0);
        }
    }
}

fn fill_control_room(placer: &mut Placer<'_>, room: &RoomZone) {
    let [cx, cz] = room.center_xz();
    let console = PlacementGroup::single(CatalogAssetId::ControlConsole)
        .with_prop(0.0, 0.88, 0.22, PropKind::CoffeeCup, 1.0);
    let _ = placer.try_place_any(
        &console,
        &[
            (cx, room.min_z_m + 0.72, 0.0),
            (room.max_x_m - 0.72, cz, -FRAC_PI_2),
            (room.min_x_m + 0.72, cz, FRAC_PI_2),
        ],
    );
    let _ = placer.try_place(&console, room.min_x_m + 0.72, cz + 0.8, FRAC_PI_2);
    let _ = placer.try_place(&console, room.max_x_m - 0.72, cz + 0.8, -FRAC_PI_2);
    let shelf = PlacementGroup::single(CatalogAssetId::BookshelfMedium);
    let _ = placer.try_place(&shelf, room.max_x_m - 0.42, room.min_z_m + 1.0, -FRAC_PI_2);
}

fn fill_archive_room(placer: &mut Placer<'_>, room: &RoomZone) {
    let [cx, cz] = room.center_xz();
    let _ = placer.try_place_rug(cx, cz + 0.25, room.width_m() - 1.4, room.depth_m() - 1.6);
    let shelf = PlacementGroup::single(CatalogAssetId::BookshelfWide);
    let _ = placer.try_place(&shelf, cx - 1.3, room.min_z_m + 0.42, 0.0);
    let _ = placer.try_place(&shelf, cx + 1.3, room.min_z_m + 0.42, 0.0);
    let _ = placer.try_place(&shelf, room.max_x_m - 0.42, cz, -FRAC_PI_2);
    let desk = office_desk_group(true);
    let _ = placer.try_place(&desk, cx, cz + 0.35, 0.0);
}

fn fill_conservatory_zone(placer: &mut Placer<'_>, room: &RoomZone) {
    let [cx, cz] = room.center_xz();
    let bench = PlacementGroup::from_recipe(POTTING_BENCH_RECIPE)
        .with_prop(0.0, 0.86, 0.04, PropKind::PottedPlant, 0.95);
    let _ = placer.try_place_any(
        &bench,
        &[
            (room.min_x_m + 0.65, cz - 1.6, FRAC_PI_2),
            (room.min_x_m + 0.65, cz, FRAC_PI_2),
        ],
    );
    let _ = placer.try_place(&bench, room.min_x_m + 0.65, cz + 2.0, FRAC_PI_2);
    let _ = placer.try_place_any(
        &bench,
        &[
            (room.max_x_m - 0.65, cz - 1.6, -FRAC_PI_2),
            (room.max_x_m - 0.65, cz, -FRAC_PI_2),
        ],
    );
    let _ = placer.try_place(&bench, room.max_x_m - 0.65, cz + 2.0, -FRAC_PI_2);
    let _ = placer.try_place(&bench, cx, room.min_z_m + 0.65, 0.0);
    let planter = PlacementGroup::single(CatalogAssetId::FloorPlanterTerracotta);
    let _ = placer.try_place_any(
        &planter,
        &[
            (room.min_x_m + 2.2, room.max_z_m - 1.4, 0.0),
            (room.min_x_m + 0.60, room.max_z_m - 0.65, 0.0),
        ],
    );
    let _ = placer.try_place_any(
        &planter,
        &[
            (room.max_x_m - 2.2, room.max_z_m - 1.4, 0.0),
            (room.max_x_m - 0.60, room.max_z_m - 0.65, 0.0),
        ],
    );
}

fn fill_lookout_deck(placer: &mut Placer<'_>, room: &RoomZone) {
    let [cx, cz] = room.center_xz();
    let ped = PlacementGroup::single(CatalogAssetId::FirefinderPedestal);
    let _ = placer.try_place_any(&ped, &[(0.0, 0.0, 0.0), (cx, cz, 0.0)]);
    let stove = kitchen_group(false, true, false, false);
    let _ = placer.try_place(&stove, room.max_x_m - 0.50, cz + 0.4, -FRAC_PI_2);
}
