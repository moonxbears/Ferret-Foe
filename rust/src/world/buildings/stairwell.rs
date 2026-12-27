//! Pure-Rust (Godot-free) continuous vertical switchback stairwell core and floor-slab cutout builder.
//!
//! Coordinate convention (building-local XZ, floor-local Y where `y = 0.0` is the walkable top
//! surface of the current floor slab):
//! - Stairwell shaft sits strictly inside the intersection of ALL tiers' usable interior bounds
//!   (`MultiFloorBuildingSpec::core_intersection_bounds_xz()`), stacking seamlessly from Floor `0`
//!   to `floor_count - 1` without piercing any setback wall.
//! - Flight 1 (west `-X` lane) climbs from the south (`+Z`) landing at `y = 0.0` northward (`-Z`)
//!   to the mid-landing at `y = floor_height_m * 0.5`.
//! - Mid-landing (north `-Z` end) spans the full shaft width at `y = floor_height_m * 0.5`.
//! - Flight 2 (east `+X` lane) climbs from the mid-landing southward (`+Z`) to `y = floor_height_m`,
//!   meeting Floor `f + 1`'s solid south slab edge flush with zero gap.
//! - Floor slabs for `f >= 1` are partitioned into 4 non-overlapping rectangular panels around the
//!   exact stairwell cutout (splitting the east panel further when tall towers add an express
//!   vertical ferret climb/launch core).

use crate::world::buildings::{
    FloorTierSpec, MultiFloorBuildingSpec, STAIR_DIVIDER_GAP_M, STAIR_FLIGHT_WIDTH_M,
    STAIR_LANDING_DEPTH_M, STAIR_MAX_SLOPE_DEG,
};
use crate::world::interiors::{CEILING_LINER_THICK_M, CEILING_LINER_TOP_GAP_M, ExclusionBox};

/// Structural thickness of inclined smooth ramp colliders beneath visual stair treads (meters).
pub const STAIR_RAMP_THICK_M: f32 = 0.22;
/// Structural thickness of the switchback mid-landing platform (meters).
pub const STAIR_LANDING_THICK_M: f32 = 0.24;
/// Safety guardrail height along open stairwell shaft edges (meters).
pub const STAIR_GUARDRAIL_HEIGHT_M: f32 = 0.96;
/// Safety guardrail thickness (meters).
pub const STAIR_GUARDRAIL_THICK_M: f32 = 0.08;
/// Center divider rail height separating opposing stair flights (meters).
pub const STAIR_DIVIDER_HEIGHT_M: f32 = 0.96;
/// Minimum required vertical headroom clearance on flights and landings (meters).
pub const STAIR_MIN_HEADROOM_M: f32 = 2.60;
/// Clear entry/exit apron depth south (`+Z`) of the stairwell core inside `InteriorSpec.exclusions`.
/// Combined with the `1.40..1.45 m` south landing already inside `stair_core`, this keeps
/// `1.85..1.90 m` of unobstructed entry/exit depth while staying clear of `+Z` front door keepouts.
pub const STAIR_LANDING_APRON_M: f32 = 0.45;
/// Clear side padding around the stairwell exclusion box so furniture never crowds rails (meters).
pub const STAIR_EXCLUSION_SIDE_PAD_M: f32 = 0.14;
/// Target vertical rise per visual stair step (meters).
pub const STAIR_TREAD_RISE_TARGET_M: f32 = 0.21;
/// Express vertical ferret climb/launch shaft X width on tall skyscrapers (`floor_count >= 12`).
pub const EXPRESS_CORE_WIDTH_M: f32 = 1.00;
/// Express vertical ferret climb/launch shaft Z depth on tall skyscrapers (`floor_count >= 12`).
pub const EXPRESS_CORE_DEPTH_M: f32 = 1.00;
/// Vertical spacing of climb rungs inside the express climb/launch core (meters).
pub const EXPRESS_RUNG_SPACING_M: f32 = 0.48;
/// Minimum panel span below which degenerate slab slivers are omitted (meters).
const MIN_SLAB_SPAN_M: f32 = 0.05;
/// Small horizontal tuck overlapping slab edges slightly into exterior wall thickness (meters).
const SLAB_WALL_TUCK_M: f32 = 0.08;

/// Structural material key used for stairwell divider spine, stringers, and open-frame balusters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StairMaterial {
    ConcreteSlab,
    WarmPlaster,
    TreadWood,
    SteelStringer,
    BrassRail,
    ExpressGlow,
    ExpressMetal,
}

/// Oriented box primitive in floor-local space (building-local XZ, `y = 0.0` at walkable floor top).
#[derive(Debug, Clone, PartialEq)]
pub struct StairBox {
    /// Descriptive node/collider name.
    pub name: String,
    /// Box center in meters.
    pub pos: [f32; 3],
    /// Full box dimensions `(size_x, size_y, size_z)` in meters.
    pub size: [f32; 3],
    /// Rotation in Godot `EulerOrder::YXZ` radians (`[rx, ry, rz]`).
    pub rot_yxz_rad: [f32; 3],
    /// Semantic material role mapped to `MaterialKey` by the Godot builder.
    pub material: StairMaterial,
    /// Whether this box emits a static Jolt `BoxShape3D` under `InteriorCollision`.
    pub collidable: bool,
}

impl StairBox {
    /// Axis-aligned `(min, max)` bounds for unrotated boxes (conservative AABB if rotated).
    pub fn aabb(&self) -> ([f32; 3], [f32; 3]) {
        let hx = self.size[0] * 0.5;
        let hy = self.size[1] * 0.5;
        let hz = self.size[2] * 0.5;
        let (sx, cx) = self.rot_yxz_rad[0].sin_cos();
        let ry = hy * cx.abs() + hz * sx.abs();
        let rz = hy * sx.abs() + hz * cx.abs();
        (
            [self.pos[0] - hx, self.pos[1] - ry, self.pos[2] - rz],
            [self.pos[0] + hx, self.pos[1] + ry, self.pos[2] + rz],
        )
    }
}

/// Axis-aligned XZ footprint of the optional express vertical ferret climb/launch core.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExpressCoreBounds {
    pub min_x_m: f32,
    pub max_x_m: f32,
    pub min_z_m: f32,
    pub max_z_m: f32,
    pub center_x_m: f32,
    pub center_z_m: f32,
}

/// Complete single-floor structural plan for slabs, cutout, switchback stairs, rails, and express core.
#[derive(Debug, Clone, PartialEq)]
pub struct FloorStairwellPlan {
    pub floor_index: usize,
    pub has_floor_slab: bool,
    pub has_ascending_stairs: bool,
    /// Exact stairwell cutout `(min_x, max_x, min_z, max_z)` in building-local XZ (when `has_floor_slab`).
    pub slab_cutout_xz: Option<(f32, f32, f32, f32)>,
    /// Optional express ferret climb/launch shaft on tall towers (`floor_count >= 12`).
    pub express_core: Option<ExpressCoreBounds>,
    /// Non-overlapping horizontal structural floor slab panels (for `floor_index >= 1`).
    pub slab_panels: Vec<StairBox>,
    /// Visual treads, smooth ramp colliders, mid-landing, stringers, guardrails, and express shaft parts.
    pub stair_parts: Vec<StairBox>,
    /// Flight inclination angle in degrees (`0.0` on top floor without ascending stairs).
    pub slope_deg: f32,
    /// Minimum vertical headroom clearance above walkable stairs/landings (meters).
    pub min_headroom_m: f32,
}

/// Exact XZ cutout rectangle `(min_x, max_x, min_z, max_z)` punched into Floor `f >= 1` slabs.
///
/// The cutout covers Flight 1, Flight 2, the divider gap, and the north mid-landing while leaving
/// the south entry/arrival landing (`[max_z - landing_depth_m, max_z]`) solid at floor level.
#[inline]
pub fn stairwell_cutout_xz(spec: &MultiFloorBuildingSpec) -> (f32, f32, f32, f32) {
    let (x0, x1, z0, z1) = spec.stair_core.bounds_xz();
    (x0, x1, z0, z1 - spec.stair_core.landing_depth_m)
}

/// Express vertical climb/launch shaft bounds for tall towers (`has_express_climb_core == true`),
/// positioned flush against the northeast edge of the stairwell cutout.
pub fn express_core_bounds(spec: &MultiFloorBuildingSpec) -> Option<ExpressCoreBounds> {
    if !spec.stair_core.has_express_climb_core {
        return None;
    }
    let (_, core_max_x, core_min_z, _) = spec.stair_core.bounds_xz();
    let min_x_m = core_max_x;
    let max_x_m = core_max_x + EXPRESS_CORE_WIDTH_M;
    let min_z_m = core_min_z;
    let max_z_m = core_min_z + EXPRESS_CORE_DEPTH_M;
    Some(ExpressCoreBounds {
        min_x_m,
        max_x_m,
        min_z_m,
        max_z_m,
        center_x_m: (min_x_m + max_x_m) * 0.5,
        center_z_m: (min_z_m + max_z_m) * 0.5,
    })
}

/// Exclusion box in **building-local** XZ covering the stairwell shaft, landing apron, and any
/// express climb core so partitions and furniture never block vertical circulation.
pub fn stairwell_exclusion_box(spec: &MultiFloorBuildingSpec, floor_index: usize) -> ExclusionBox {
    let (mut min_x, mut max_x, mut min_z, mut max_z) = spec.stair_core.bounds_xz();
    min_x -= STAIR_EXCLUSION_SIDE_PAD_M;
    max_x += STAIR_EXCLUSION_SIDE_PAD_M;
    min_z -= STAIR_EXCLUSION_SIDE_PAD_M;
    max_z = max_z.max(spec.stair_core.center_z_m + spec.stair_core.depth_m * 0.5)
        + STAIR_LANDING_APRON_M;

    if let Some(ex) = express_core_bounds(spec) {
        min_x = min_x.min(ex.min_x_m - STAIR_EXCLUSION_SIDE_PAD_M);
        max_x = max_x.max(ex.max_x_m + STAIR_EXCLUSION_SIDE_PAD_M);
        min_z = min_z.min(ex.min_z_m - STAIR_EXCLUSION_SIDE_PAD_M);
        max_z = max_z.max(ex.max_z_m + STAIR_LANDING_APRON_M * 0.6);
    }

    let clear_h = spec
        .tier_for_floor(floor_index)
        .map_or(3.45, |t| t.clear_height_m);
    // Block all partitions/furniture/props around the shaft and landing apron while staying
    // cleanly below the ceiling plane so `stairwell_cutout_exclusion_in_tier_space` owns the
    // exact ceiling-liner, beam/rib, and light cutout with zero oversized ceiling hole.
    let height_m = (clear_h - 0.50).max(1.80);
    ExclusionBox::from_xz(min_x, max_x, min_z, max_z, height_m)
}

/// Exclusion box translated into **tier-centered** `InteriorSpec` coordinates for `floor_index`.
pub fn stairwell_exclusion_box_in_tier_space(
    spec: &MultiFloorBuildingSpec,
    floor_index: usize,
) -> ExclusionBox {
    let ex = stairwell_exclusion_box(spec, floor_index);
    let (ox, oz) = spec
        .tier_for_floor(floor_index)
        .map_or((0.0, 0.0), |t| (t.offset_x_m, t.offset_z_m));
    ExclusionBox::new(
        [ex.min[0] - ox, ex.min[1], ex.min[2] - oz],
        [ex.max[0] - ox, ex.max[1], ex.max[2] - oz],
    )
}

/// Separate exclusion box for the floor-level stairwell cutout ONLY (used to clip floor inlays
/// when `has_floor_slab == true`, and ceiling liners & lights when `has_ascending_stairs == true`,
/// without clipping Floor 0's solid ground finish or south landing finishes).
pub fn stairwell_cutout_exclusion_in_tier_space(
    spec: &MultiFloorBuildingSpec,
    floor_index: usize,
) -> ExclusionBox {
    let (mut min_x, mut max_x, mut min_z, mut max_z) = stairwell_cutout_xz(spec);
    if let Some(ex) = express_core_bounds(spec) {
        min_x = min_x.min(ex.min_x_m);
        max_x = max_x.max(ex.max_x_m);
        min_z = min_z.min(ex.min_z_m);
        max_z = max_z.max(ex.max_z_m);
    }
    let (ox, oz) = spec
        .tier_for_floor(floor_index)
        .map_or((0.0, 0.0), |t| (t.offset_x_m, t.offset_z_m));
    let clear_h = spec
        .tier_for_floor(floor_index)
        .map_or(3.45, |t| t.clear_height_m);
    let has_floor_slab = floor_index >= 1;
    let has_ascending_stairs = floor_index + 1 < spec.floor_count();
    let min_y = if has_floor_slab {
        0.0
    } else {
        // Ground floor has a solid slab underneath Flight 1 & Flight 2: only cut ceiling/lights above.
        (clear_h - 0.50).max(1.80)
    };
    let max_y = if has_ascending_stairs {
        clear_h
    } else {
        // Top floor: clip floor inlays around the arriving shaft below, keeping ceiling continuous.
        1.0
    };
    ExclusionBox::new(
        [min_x - ox, min_y, min_z - oz],
        [max_x - ox, max_y, max_z - oz],
    )
}

/// Build the complete structural stairwell and floor-slab plan for a single floor `floor_index`.
pub fn build_floor_stairwell(
    spec: &MultiFloorBuildingSpec,
    floor_index: usize,
) -> FloorStairwellPlan {
    let total_floors = spec.floor_count();
    let tier = spec
        .tier_for_floor(floor_index)
        .unwrap_or_else(|| &spec.tiers[spec.tiers.len().saturating_sub(1)]);
    let has_floor_slab = floor_index >= 1;
    let has_ascending_stairs = floor_index + 1 < total_floors;
    let cutout = stairwell_cutout_xz(spec);
    let express = express_core_bounds(spec);

    let slab_panels = if has_floor_slab {
        let elevator_cutout = Some(spec.elevator_core.bounds_xz());
        build_floor_slab_panels(tier, cutout, express, elevator_cutout)
    } else {
        Vec::new()
    };

    let mut stair_parts = Vec::new();
    let mut slope_deg = 0.0_f32;
    let mut min_headroom_m = tier.clear_height_m;

    if has_ascending_stairs {
        let rise_total_m = tier.floor_height_m;
        let (flight_parts, computed_slope, headroom) = build_switchback_flights(
            spec,
            rise_total_m,
            tier.slab_thick_m,
            has_floor_slab,
        );
        stair_parts.extend(flight_parts);
        slope_deg = computed_slope;
        min_headroom_m = headroom;
        let ceiling_underside_y =
            (tier.clear_height_m - CEILING_LINER_THICK_M - CEILING_LINER_TOP_GAP_M).max(0.5);
        let ceiling_trim_h = (tier.clear_height_m - ceiling_underside_y).max(CEILING_LINER_THICK_M);
        // Seat the ceiling cutout fascia flush inside `[ceiling_underside_y, tier.clear_height_m]`
        // filling the `0.03 m` ceiling-liner cutout margin so it never hangs below the ceiling or
        // slices across the upper stair flight, divider wall, or express corner posts.
        let mut ceiling_trim = Vec::with_capacity(4);
        append_shaft_cutout_fascia(
            "CeilingCutoutTrim",
            cutout,
            ceiling_underside_y + ceiling_trim_h * 0.5,
            ceiling_trim_h,
            0.030,
            true,
            &mut ceiling_trim,
        );
        if let Some(ex) = express {
            if let Some(east) = ceiling_trim
                .iter_mut()
                .find(|p| p.name == "CeilingCutoutTrim_East")
            {
                let z_start = ex.max_z_m.min(cutout.3);
                let z_len = cutout.3 - z_start;
                if z_len >= 0.05 {
                    east.pos[2] = (z_start + cutout.3) * 0.5;
                    east.size[2] = z_len;
                } else {
                    east.size[2] = 0.0;
                }
            }
            ceiling_trim.retain(|p| p.size[2] >= 0.05);
        }
        stair_parts.extend(ceiling_trim);
    } else if has_floor_slab {
        // Top floor: guardrails wrap west, north, and east open cutout edges; south stays open for arrival.
        append_top_floor_cutout_rails(cutout, &mut stair_parts);
    }

    if has_floor_slab {
        // Crisp wood fascia lining the vertical inner walls of the slab cutout (zero z-fighting).
        append_shaft_cutout_fascia(
            "SlabCutoutTrim",
            cutout,
            -tier.slab_thick_m * 0.5,
            tier.slab_thick_m,
            0.032,
            false,
            &mut stair_parts,
        );
    }

    if has_floor_slab && has_ascending_stairs {
        // Intermediate floor: guardrail around open west/north/east shaft edges at floor level.
        append_cutout_perimeter_rails(cutout, &mut stair_parts);
    }

    if let Some(ex) = express {
        append_express_climb_core(ex, tier.floor_height_m, has_ascending_stairs, has_floor_slab, &mut stair_parts);
    }

    FloorStairwellPlan {
        floor_index,
        has_floor_slab,
        has_ascending_stairs,
        slab_cutout_xz: has_floor_slab.then_some(cutout),
        express_core: express,
        slab_panels,
        stair_parts,
        slope_deg,
        min_headroom_m,
    }
}

/// Split rectangular slab `[x0, x1] × [z0, z1]` around cutout `[cx0, cx1] × [cz0, cz1]` into
/// up to 4 non-overlapping panels (North, South, West, East).
fn split_rect_around_cutout(
    slab: (f32, f32, f32, f32),
    cut: (f32, f32, f32, f32),
) -> Vec<(f32, f32, f32, f32)> {
    let (sx0, sx1, sz0, sz1) = slab;
    let cx0 = cut.0.clamp(sx0, sx1);
    let cx1 = cut.1.clamp(sx0, sx1);
    let cz0 = cut.2.clamp(sz0, sz1);
    let cz1 = cut.3.clamp(sz0, sz1);

    let candidates = [
        (sx0, sx1, sz0, cz0), // North
        (sx0, sx1, cz1, sz1), // South
        (sx0, cx0, cz0, cz1), // West
        (cx1, sx1, cz0, cz1), // East
    ];
    candidates
        .into_iter()
        .filter(|&(x0, x1, z0, z1)| (x1 - x0) >= MIN_SLAB_SPAN_M && (z1 - z0) >= MIN_SLAB_SPAN_M)
        .collect()
}

/// Partition every rectangle in `rects` that strictly overlaps `cut` around `cut`.
fn split_rects_around_cutout(
    rects: Vec<(f32, f32, f32, f32)>,
    cut: (f32, f32, f32, f32),
) -> Vec<(f32, f32, f32, f32)> {
    let mut next = Vec::with_capacity(rects.len() + 3);
    for r in rects {
        let overlaps = r.0 < cut.1 && r.1 > cut.0 && r.2 < cut.3 && r.3 > cut.2;
        if overlaps {
            next.extend(split_rect_around_cutout(r, cut));
        } else {
            next.push(r);
        }
    }
    next
}

/// Build the exact non-overlapping floor slab panels around the stairwell cutout, optional express
/// climb core, and optional elevator hoistway shaft cutout.
pub fn build_floor_slab_panels(
    tier: &FloorTierSpec,
    cutout: (f32, f32, f32, f32),
    express: Option<ExpressCoreBounds>,
    elevator_cutout: Option<(f32, f32, f32, f32)>,
) -> Vec<StairBox> {
    let (ix0, ix1, iz0, iz1) = tier.inner_bounds_xz();
    let tuck = SLAB_WALL_TUCK_M.min(tier.wall_thick_m * 0.45);
    let slab_bounds = (ix0 - tuck, ix1 + tuck, iz0 - tuck, iz1 + tuck);
    let slab_t = tier.slab_thick_m.max(0.18);
    let cy = -slab_t * 0.5;

    let mut rects = split_rect_around_cutout(slab_bounds, cutout);
    if let Some(ex) = express {
        let ex_rect = (ex.min_x_m, ex.max_x_m, ex.min_z_m, ex.max_z_m);
        rects = split_rects_around_cutout(rects, ex_rect);
    }
    if let Some(elev) = elevator_cutout {
        rects = split_rects_around_cutout(rects, elev);
    }

    let labels = ["SlabNorth", "SlabSouth", "SlabWest", "SlabEast"];
    let use_cardinal = express.is_none() && elevator_cutout.is_none();
    rects
        .into_iter()
        .enumerate()
        .map(|(i, (x0, x1, z0, z1))| {
            let name = if i < labels.len() && use_cardinal {
                labels[i].to_owned()
            } else {
                format!("SlabPanel_{i:02}")
            };
            StairBox {
                name,
                pos: [(x0 + x1) * 0.5, cy, (z0 + z1) * 0.5],
                size: [x1 - x0, slab_t, z1 - z0],
                rot_yxz_rad: [0.0, 0.0, 0.0],
                material: StairMaterial::ConcreteSlab,
                collidable: true,
            }
        })
        .collect()
}

fn build_switchback_flights(
    spec: &MultiFloorBuildingSpec,
    rise_total_m: f32,
    _slab_thick_m: f32,
    _has_floor_slab: bool,
) -> (Vec<StairBox>, f32, f32) {
    let core = spec.stair_core;
    let (min_x, max_x, min_z, max_z) = core.bounds_xz();
    let flight_w = core.flight_width_m.max(STAIR_FLIGHT_WIDTH_M);
    let landing_d = core.landing_depth_m.max(STAIR_LANDING_DEPTH_M);
    let run_z_north = min_z + landing_d;
    let run_z_south = max_z - landing_d;
    let run_m = (run_z_south - run_z_north).max(1.0);
    let half_rise_m = rise_total_m * 0.5;
    let slope_rad = half_rise_m.atan2(run_m);
    let slope_deg = slope_rad.to_degrees();
    let ramp_len = run_m.hypot(half_rise_m);
    let (sin_s, cos_s) = slope_rad.sin_cos();

    let west_cx = min_x + flight_w * 0.5;
    let east_cx = max_x - flight_w * 0.5;
    let mid_z = (run_z_north + run_z_south) * 0.5;
    let mid_landing_z = (min_z + run_z_north) * 0.5;

    let mut parts = Vec::with_capacity(64);

    // 1. Flight 1 smooth ramp collider (west lane: y=0 at south -> y=H/2 at north).
    let f1_top_mid_y = half_rise_m * 0.5;
    let f1_center = [
        west_cx,
        f1_top_mid_y - STAIR_RAMP_THICK_M * 0.5 * cos_s,
        mid_z - STAIR_RAMP_THICK_M * 0.5 * sin_s,
    ];
    parts.push(StairBox {
        name: "StairRamp1".to_owned(),
        pos: f1_center,
        size: [flight_w, STAIR_RAMP_THICK_M, ramp_len],
        rot_yxz_rad: [slope_rad, 0.0, 0.0],
        material: StairMaterial::WarmPlaster,
        collidable: true,
    });

    // 2. Flight 2 smooth ramp collider (east lane: y=H/2 at north -> y=H at south).
    let f2_top_mid_y = half_rise_m + half_rise_m * 0.5;
    let f2_center = [
        east_cx,
        f2_top_mid_y - STAIR_RAMP_THICK_M * 0.5 * cos_s,
        mid_z + STAIR_RAMP_THICK_M * 0.5 * sin_s,
    ];
    parts.push(StairBox {
        name: "StairRamp2".to_owned(),
        pos: f2_center,
        size: [flight_w, STAIR_RAMP_THICK_M, ramp_len],
        rot_yxz_rad: [-slope_rad, 0.0, 0.0],
        material: StairMaterial::WarmPlaster,
        collidable: true,
    });

    // 3. Visual non-collidable treads seated strictly proud of ramp plane at step centerline.
    let step_count = (half_rise_m / STAIR_TREAD_RISE_TARGET_M).ceil().clamp(6.0, 18.0) as usize;
    let tread_d = (run_m / step_count as f32).max(0.18);
    let tread_h = 0.055;
    for s in 0..step_count {
        let t = (s as f32 + 0.5) / step_count as f32;
        let z1 = run_z_south - t * run_m;
        let y1_top = t * half_rise_m;
        parts.push(StairBox {
            name: format!("Stair1Tread_{s:02}"),
            pos: [west_cx, y1_top - tread_h * 0.5 + 0.012, z1],
            size: [flight_w - 0.04, tread_h, tread_d],
            rot_yxz_rad: [0.0, 0.0, 0.0],
            material: StairMaterial::TreadWood,
            collidable: false,
        });

        let z2 = run_z_north + t * run_m;
        let y2_top = half_rise_m + t * half_rise_m;
        parts.push(StairBox {
            name: format!("Stair2Tread_{s:02}"),
            pos: [east_cx, y2_top - tread_h * 0.5 + 0.012, z2],
            size: [flight_w - 0.04, tread_h, tread_d],
            rot_yxz_rad: [0.0, 0.0, 0.0],
            material: StairMaterial::TreadWood,
            collidable: false,
        });
    }

    // 4. Mid-landing platform connecting Flight 1 north exit to Flight 2 north entry at y = H/2,
    // topped with a thin wood finish deck resting strictly flush atop the concrete landing.
    parts.push(StairBox {
        name: "StairMidLanding".to_owned(),
        pos: [
            core.center_x_m,
            half_rise_m - STAIR_LANDING_THICK_M * 0.5,
            mid_landing_z,
        ],
        size: [core.width_m, STAIR_LANDING_THICK_M, landing_d],
        rot_yxz_rad: [0.0, 0.0, 0.0],
        material: StairMaterial::ConcreteSlab,
        collidable: true,
    });
    parts.push(StairBox {
        name: "StairMidLandingDeck".to_owned(),
        pos: [core.center_x_m, half_rise_m + 0.007, mid_landing_z],
        size: [core.width_m - 0.08, 0.014, landing_d - 0.06],
        rot_yxz_rad: [0.0, 0.0, 0.0],
        material: StairMaterial::TreadWood,
        collidable: false,
    });

    // 5. Center divider spine wall in warm cream plaster meeting its wood cap cleanly with zero overlap.
    let divider_w = STAIR_DIVIDER_GAP_M.min(0.12).max(0.06);
    let divider_cx = core.center_x_m;
    let divider_cap_h = 0.06;
    let divider_wall_h = (rise_total_m - divider_cap_h).max(0.20);
    parts.push(StairBox {
        name: "StairDividerWall".to_owned(),
        pos: [divider_cx, divider_wall_h * 0.5, mid_z],
        size: [divider_w, divider_wall_h, run_m * 0.96],
        rot_yxz_rad: [0.0, 0.0, 0.0],
        material: StairMaterial::WarmPlaster,
        collidable: true,
    });
    parts.push(StairBox {
        name: "StairDividerCap".to_owned(),
        pos: [divider_cx, rise_total_m - divider_cap_h * 0.5, mid_z],
        size: [divider_w + 0.05, divider_cap_h, run_m * 0.96],
        rot_yxz_rad: [0.0, 0.0, 0.0],
        material: StairMaterial::TreadWood,
        collidable: false,
    });
    for (tag, side, sy, sz) in [
        ("West", -1.0_f32, half_rise_m + 0.55, mid_z - run_m * 0.10),
        ("East", 1.0_f32, half_rise_m + 0.65, mid_z),
        ("UpperEast", 1.0_f32, rise_total_m - 0.65, mid_z + run_m * 0.25),
    ] {
        parts.push(StairBox {
            name: format!("StairSconcePlate_{tag}"),
            pos: [divider_cx + side * (divider_w * 0.5 + 0.009), sy, sz],
            size: [0.018, 0.30, 0.18],
            rot_yxz_rad: [0.0, 0.0, 0.0],
            material: StairMaterial::BrassRail,
            collidable: false,
        });
        parts.push(StairBox {
            name: format!("StairSconceGlow_{tag}"),
            pos: [divider_cx + side * (divider_w * 0.5 + 0.028), sy, sz],
            size: [0.020, 0.22, 0.11],
            rot_yxz_rad: [0.0, 0.0, 0.0],
            material: StairMaterial::ExpressGlow,
            collidable: false,
        });
    }

    // 6. Sloped brass handrails along Flight 1 & Flight 2 outer edges and center divider.
    let rail_y_off = STAIR_GUARDRAIL_HEIGHT_M;
    parts.push(StairBox {
        name: "Stair1OuterRail".to_owned(),
        pos: [min_x + STAIR_GUARDRAIL_THICK_M * 0.5, f1_top_mid_y + rail_y_off, mid_z],
        size: [STAIR_GUARDRAIL_THICK_M, 0.07, ramp_len],
        rot_yxz_rad: [slope_rad, 0.0, 0.0],
        material: StairMaterial::BrassRail,
        collidable: false,
    });
    parts.push(StairBox {
        name: "Stair2OuterRail".to_owned(),
        pos: [max_x - STAIR_GUARDRAIL_THICK_M * 0.5, f2_top_mid_y + rail_y_off, mid_z],
        size: [STAIR_GUARDRAIL_THICK_M, 0.07, ramp_len],
        rot_yxz_rad: [-slope_rad, 0.0, 0.0],
        material: StairMaterial::BrassRail,
        collidable: false,
    });

    // 7. Airy open-frame mid-landing balustrades (north, west, east) trimmed cleanly at corners
    // so perpendicular curbs, mid-rails, and top-rails butt flush with zero Z-fighting.
    let rail_t = STAIR_GUARDRAIL_THICK_M;
    let rail_north_inner_z = min_z + rail_t + 0.01;
    append_open_balustrade(
        "MidLandingRailNorth",
        [min_x - 0.01, half_rise_m, min_z + rail_t * 0.5],
        [max_x + 0.01, half_rise_m, min_z + rail_t * 0.5],
        rail_t,
        true,
        &mut parts,
    );
    append_open_balustrade(
        "MidLandingRailWest",
        [min_x + rail_t * 0.5, half_rise_m, rail_north_inner_z],
        [min_x + rail_t * 0.5, half_rise_m, run_z_north],
        rail_t,
        false,
        &mut parts,
    );
    append_open_balustrade(
        "MidLandingRailEast",
        [max_x - rail_t * 0.5, half_rise_m, rail_north_inner_z],
        [max_x - rail_t * 0.5, half_rise_m, run_z_north],
        rail_t,
        false,
        &mut parts,
    );

    // Headroom above any point on Flight 1 / Mid-landing / Flight 2 equals vertical pitch minus slab/ramp thickness.
    let min_headroom_m = (rise_total_m - STAIR_RAMP_THICK_M.max(STAIR_LANDING_THICK_M)).max(0.0);
    (parts, slope_deg, min_headroom_m)
}

/// Emit an airy open architectural balustrade (toe-kick curb, two slim mid-rails, brass top
/// handrail, and evenly spaced square balusters) between `start` and `end` (axis-aligned XZ).
/// Vertical gaps stay `<= 0.25 m` so a ferret capsule cannot slip through while sightlines stay open.
fn append_open_balustrade(
    prefix: &str,
    start: [f32; 3],
    end: [f32; 3],
    thick_m: f32,
    include_start_post: bool,
    out: &mut Vec<StairBox>,
) {
    let base_y = start[1];
    let dx = end[0] - start[0];
    let dz = end[2] - start[2];
    let along_x = dx.abs() >= dz.abs();
    let len = dx.abs().max(dz.abs()).max(0.10);
    let cx = (start[0] + end[0]) * 0.5;
    let cz = (start[2] + end[2]) * 0.5;
    let rail_h = STAIR_GUARDRAIL_HEIGHT_M;

    let size_horiz = |h: f32, t: f32| {
        if along_x {
            [len, h, t]
        } else {
            [t, h, len]
        }
    };

    // Toe-kick curb (base) + two slim horizontal mid-rails + brass top handrail.
    out.push(StairBox {
        name: format!("{prefix}_Curb"),
        pos: [cx, base_y + 0.05, cz],
        size: size_horiz(0.10, thick_m + 0.02),
        rot_yxz_rad: [0.0, 0.0, 0.0],
        material: StairMaterial::TreadWood,
        collidable: true,
    });
    for (idx, ry) in [0.36_f32, 0.64_f32].into_iter().enumerate() {
        out.push(StairBox {
            name: format!("{prefix}_Mid_{idx}"),
            pos: [cx, base_y + ry, cz],
            size: size_horiz(0.045, thick_m * 0.55),
            rot_yxz_rad: [0.0, 0.0, 0.0],
            material: StairMaterial::SteelStringer,
            collidable: true,
        });
    }
    out.push(StairBox {
        name: format!("{prefix}_Top"),
        pos: [cx, base_y + rail_h - 0.035, cz],
        size: size_horiz(0.07, thick_m + 0.02),
        rot_yxz_rad: [0.0, 0.0, 0.0],
        material: StairMaterial::BrassRail,
        collidable: true,
    });

    // Slender vertical balusters spaced roughly every 0.72 m, clamped inside bar ends so no post
    // protrudes past its rail into a perpendicular balustrade bar.
    let post_t = thick_m * 0.72;
    let post_h = rail_h - 0.07;
    let post_count = ((len / 0.72).ceil() as usize).max(1) + 1;
    let first_post = usize::from(!include_start_post);
    let min_x = start[0].min(end[0]) + post_t * 0.5;
    let max_x = start[0].max(end[0]) - post_t * 0.5;
    let min_z = start[2].min(end[2]) + post_t * 0.5;
    let max_z = start[2].max(end[2]) - post_t * 0.5;
    for i in first_post..post_count {
        let f = i as f32 / (post_count - 1) as f32;
        let px = if along_x && max_x >= min_x {
            (start[0] + dx * f).clamp(min_x, max_x)
        } else {
            start[0] + dx * f
        };
        let pz = if !along_x && max_z >= min_z {
            (start[2] + dz * f).clamp(min_z, max_z)
        } else {
            start[2] + dz * f
        };
        out.push(StairBox {
            name: format!("{prefix}_Post_{i}"),
            pos: [px, base_y + post_h * 0.5, pz],
            size: [post_t, post_h, post_t],
            rot_yxz_rad: [0.0, 0.0, 0.0],
            material: StairMaterial::SteelStringer,
            collidable: false,
        });
    }
}

fn append_shaft_cutout_fascia(
    prefix: &str,
    cutout: (f32, f32, f32, f32),
    center_y: f32,
    height_m: f32,
    thick_m: f32,
    outside_edge: bool,
    out: &mut Vec<StairBox>,
) {
    let (x0, x1, z0, z1) = cutout;
    let span_x = (x1 - x0).max(0.10);
    let span_z = (z1 - z0).max(0.10);
    let cx = (x0 + x1) * 0.5;
    let cz = (z0 + z1) * 0.5;
    let sign = if outside_edge { 1.0 } else { -1.0 };
    let half_t = thick_m * 0.5;

    let side_len_z = if outside_edge {
        span_z
    } else {
        (span_z - thick_m * 2.0).max(0.05)
    };
    let panels = [
        ("North", [cx, center_y, z0 - sign * half_t], [span_x + thick_m * 2.0 * sign.max(0.0), height_m, thick_m]),
        ("South", [cx, center_y, z1 + sign * half_t], [span_x + thick_m * 2.0 * sign.max(0.0), height_m, thick_m]),
        ("West", [x0 - sign * half_t, center_y, cz], [thick_m, height_m, side_len_z]),
        ("East", [x1 + sign * half_t, center_y, cz], [thick_m, height_m, side_len_z]),
    ];
    for (label, pos, size) in panels {
        out.push(StairBox {
            name: format!("{prefix}_{label}"),
            pos,
            size,
            rot_yxz_rad: [0.0, 0.0, 0.0],
            material: StairMaterial::TreadWood,
            collidable: false,
        });
    }
}

fn append_cutout_perimeter_rails(cutout: (f32, f32, f32, f32), out: &mut Vec<StairBox>) {
    let (x0, x1, z0, z1) = cutout;
    let rail_t = STAIR_GUARDRAIL_THICK_M;
    let side_start_z = z0 + 0.01;
    append_open_balustrade(
        "ShaftRailNorth",
        [x0 - rail_t - 0.01, 0.0, z0 - rail_t * 0.5],
        [x1 + rail_t + 0.01, 0.0, z0 - rail_t * 0.5],
        rail_t,
        true,
        out,
    );
    append_open_balustrade(
        "ShaftRailWest",
        [x0 - rail_t * 0.5, 0.0, side_start_z],
        [x0 - rail_t * 0.5, 0.0, z1],
        rail_t,
        false,
        out,
    );
    append_open_balustrade(
        "ShaftRailEast",
        [x1 + rail_t * 0.5, 0.0, side_start_z],
        [x1 + rail_t * 0.5, 0.0, z1],
        rail_t,
        false,
        out,
    );
}

fn append_top_floor_cutout_rails(cutout: (f32, f32, f32, f32), out: &mut Vec<StairBox>) {
    append_cutout_perimeter_rails(cutout, out);
    // On the top floor, also close the west half of the south cutout edge (no ascending Flight 1).
    let (x0, x1, _, z1) = cutout;
    let rail_t = STAIR_GUARDRAIL_THICK_M;
    let mid_x = (x0 + x1) * 0.5;
    append_open_balustrade(
        "ShaftRailTopWestCap",
        [x0 + 0.01, 0.0, z1 + rail_t * 0.5],
        [mid_x, 0.0, z1 + rail_t * 0.5],
        rail_t,
        false,
        out,
    );
}

fn append_express_climb_core(
    ex: ExpressCoreBounds,
    floor_height_m: f32,
    has_ascending: bool,
    has_floor_slab: bool,
    out: &mut Vec<StairBox>,
) {
    let post_t = 0.07;
    if has_ascending {
        // Vertical corner guide posts running full floor height.
        let corners = [
            (ex.min_x_m + post_t * 0.5, ex.min_z_m + post_t * 0.5),
            (ex.max_x_m - post_t * 0.5, ex.min_z_m + post_t * 0.5),
            (ex.min_x_m + post_t * 0.5, ex.max_z_m - post_t * 0.5),
            (ex.max_x_m - post_t * 0.5, ex.max_z_m - post_t * 0.5),
        ];
        for (i, (px, pz)) in corners.into_iter().enumerate() {
            out.push(StairBox {
                name: format!("ExpressPost_{i}"),
                pos: [px, floor_height_m * 0.5, pz],
                size: [post_t, floor_height_m, post_t],
                rot_yxz_rad: [0.0, 0.0, 0.0],
                material: StairMaterial::ExpressMetal,
                collidable: false,
            });
        }

        // Climbable horizontal ferret rungs along the north inner face of the express shaft.
        let rung_count = (floor_height_m / EXPRESS_RUNG_SPACING_M).floor().max(4.0) as usize;
        for r in 0..rung_count {
            let ry = (r as f32 + 0.5) * EXPRESS_RUNG_SPACING_M;
            out.push(StairBox {
                name: format!("ExpressRung_{r:02}"),
                pos: [ex.center_x_m, ry, ex.min_z_m + 0.12],
                size: [EXPRESS_CORE_WIDTH_M - 0.16, 0.05, 0.14],
                rot_yxz_rad: [0.0, 0.0, 0.0],
                material: if r % 2 == 0 {
                    StairMaterial::ExpressGlow
                } else {
                    StairMaterial::BrassRail
                },
                collidable: false,
            });
        }
    }

    // Glowing floor frame marker around the express shaft collar.
    if !has_floor_slab || has_ascending {
        out.push(StairBox {
            name: "ExpressLaunchPadTrim".to_owned(),
            pos: [ex.center_x_m, 0.03, ex.max_z_m + 0.06],
            size: [EXPRESS_CORE_WIDTH_M, 0.06, 0.12],
            rot_yxz_rad: [0.0, 0.0, 0.0],
            material: StairMaterial::ExpressGlow,
            collidable: false,
        });
    } else {
        // Top floor collar cap open balustrades around east/north edges trimmed cleanly against
        // ShaftRailNorth (x = ex.min_x_m + rail_t + 0.01) and at the NE corner.
        let rail_t = STAIR_GUARDRAIL_THICK_M;
        append_open_balustrade(
            "ExpressTopRailNorth",
            [ex.min_x_m + rail_t + 0.01, 0.0, ex.min_z_m - rail_t * 0.5],
            [ex.max_x_m + rail_t + 0.01, 0.0, ex.min_z_m - rail_t * 0.5],
            rail_t,
            false,
            out,
        );
        append_open_balustrade(
            "ExpressTopRailEast",
            [ex.max_x_m + rail_t * 0.5, 0.0, ex.min_z_m + 0.01],
            [ex.max_x_m + rail_t * 0.5, 0.0, ex.max_z_m],
            rail_t,
            false,
            out,
        );
    }
}

/// Pure-Rust sanity helper verifying two axis-aligned XZ rectangles do not strictly overlap.
#[cfg(test)]
fn rects_strictly_overlap(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
    const EPS: f32 = 1e-4;
    a.0 < b.1 - EPS && a.1 > b.0 + EPS && a.2 < b.3 - EPS && a.3 > b.2 + EPS
}

/// Pure-Rust assertion checking slope, headroom, containment, zero slab overlap, and floor continuity
/// for any `MultiFloorBuildingSpec`.
pub fn validate_building_stairwell(spec: &MultiFloorBuildingSpec) -> Result<(), String> {
    let floors = spec.floor_count();
    if floors == 0 {
        return Err(format!("{}: floor_count is zero", spec.slug));
    }
    let (ix0, ix1, iz0, iz1) = spec.core_intersection_bounds_xz();
    let (sx0, sx1, sz0, sz1) = spec.stair_core.bounds_xz();
    const EPS: f32 = 1e-3;
    if sx0 < ix0 - EPS || sx1 > ix1 + EPS || sz0 < iz0 - EPS || sz1 > iz1 + EPS {
        return Err(format!(
            "{}: stair core ({sx0:.2}..{sx1:.2}, {sz0:.2}..{sz1:.2}) escapes tier intersection ({ix0:.2}..{ix1:.2}, {iz0:.2}..{iz1:.2})",
            spec.slug
        ));
    }
    if spec.stair_core.flight_width_m < 1.35 {
        return Err(format!(
            "{}: flight_width_m {:.2} < 1.35",
            spec.slug, spec.stair_core.flight_width_m
        ));
    }
    if let Some(ex) = express_core_bounds(spec) {
        if ex.min_x_m < ix0 - EPS || ex.max_x_m > ix1 + EPS || ex.min_z_m < iz0 - EPS || ex.max_z_m > iz1 + EPS {
            return Err(format!(
                "{}: express core escapes tier intersection ({ix0:.2}..{ix1:.2}, {iz0:.2}..{iz1:.2})",
                spec.slug
            ));
        }
    }

    for f in 0..floors {
        let plan = build_floor_stairwell(spec, f);
        if f + 1 < floors {
            if !plan.has_ascending_stairs {
                return Err(format!("{}: floor {f} missing ascending stairs", spec.slug));
            }
            if plan.slope_deg > STAIR_MAX_SLOPE_DEG + EPS {
                return Err(format!(
                    "{}: floor {f} slope {:.2} deg exceeds {STAIR_MAX_SLOPE_DEG:.2} deg",
                    spec.slug, plan.slope_deg
                ));
            }
            if plan.min_headroom_m < STAIR_MIN_HEADROOM_M - EPS {
                return Err(format!(
                    "{}: floor {f} headroom {:.2} m < {STAIR_MIN_HEADROOM_M:.2} m",
                    spec.slug, plan.min_headroom_m
                ));
            }
        }
        if f >= 1 {
            if plan.slab_panels.len() < 4 {
                return Err(format!(
                    "{}: floor {f} expected >= 4 slab panels around cutout, got {}",
                    spec.slug,
                    plan.slab_panels.len()
                ));
            }
            for i in 0..plan.slab_panels.len() {
                let (amin, amax) = plan.slab_panels[i].aabb();
                if let Some(cut) = plan.slab_cutout_xz {
                    let overlap_cut = amin[0] < cut.1 - EPS
                        && amax[0] > cut.0 + EPS
                        && amin[2] < cut.3 - EPS
                        && amax[2] > cut.2 + EPS;
                    if overlap_cut {
                        return Err(format!(
                            "{}: floor {f} slab panel {} overlaps stairwell cutout",
                            spec.slug, plan.slab_panels[i].name
                        ));
                    }
                }
                for j in (i + 1)..plan.slab_panels.len() {
                    let (bmin, bmax) = plan.slab_panels[j].aabb();
                    let overlap = amin[0] < bmax[0] - EPS
                        && amax[0] > bmin[0] + EPS
                        && amin[2] < bmax[2] - EPS
                        && amax[2] > bmin[2] + EPS;
                    if overlap {
                        return Err(format!(
                            "{}: floor {f} slab panels {} and {} overlap",
                            spec.slug, plan.slab_panels[i].name, plan.slab_panels[j].name
                        ));
                    }
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::buildings::{
        BusinessBuildingStyle, business_building_spec, skyline_tower_spec,
    };

    #[test]
    fn all_business_buildings_and_skyline_towers_pass_stairwell_invariants() {
        for &style in BusinessBuildingStyle::ALL {
            let spec = business_building_spec(style);
            validate_building_stairwell(&spec)
                .unwrap_or_else(|e| panic!("business spec failed validation: {e}"));
        }

        // Test representative skyline towers across all 3 high-rise styles & sizes from SKYLINE_SPIRES.
        let cases = [
            (1, BusinessBuildingStyle::MegaBlockArtDeco, 24.0, 168.0),
            (2, BusinessBuildingStyle::MegaBlockGlass, 28.0, 122.0),
            (3, BusinessBuildingStyle::MegaBlockSlate, 26.0, 108.0),
            (4, BusinessBuildingStyle::MegaBlockArtDeco, 30.0, 148.0),
            (5, BusinessBuildingStyle::MegaBlockGlass, 24.0, 124.0),
            (6, BusinessBuildingStyle::MegaBlockSlate, 26.0, 96.0),
        ];
        for (idx, style, w, h) in cases {
            let spec = skyline_tower_spec(idx, style, w, h);
            assert!(
                spec.stair_core.has_express_climb_core,
                "{} should enable express climb core",
                spec.slug
            );
            validate_building_stairwell(&spec)
                .unwrap_or_else(|e| panic!("skyline tower failed validation: {e}"));
        }
    }

    #[test]
    fn floor_slab_panels_are_non_overlapping_and_leave_south_landing_solid() {
        for &style in BusinessBuildingStyle::ALL {
            let spec = business_building_spec(style);
            let cutout = stairwell_cutout_xz(&spec);
            let elev_cutout = spec.elevator_core.bounds_xz();
            let f1 = build_floor_stairwell(&spec, 1);
            assert!(
                f1.slab_panels.len() >= 4,
                "{} should have >= 4 slab panels around stairwell + elevator cutouts, got {}",
                spec.slug,
                f1.slab_panels.len()
            );

            for i in 0..f1.slab_panels.len() {
                let (amin, amax) = f1.slab_panels[i].aabb();
                let ar = (amin[0], amax[0], amin[2], amax[2]);
                assert!(!rects_strictly_overlap(ar, cutout));
                assert!(
                    !rects_strictly_overlap(ar, elev_cutout),
                    "{} slab panel {} overlaps elevator cutout",
                    spec.slug,
                    f1.slab_panels[i].name
                );
                for j in (i + 1)..f1.slab_panels.len() {
                    let (bmin, bmax) = f1.slab_panels[j].aabb();
                    let br = (bmin[0], bmax[0], bmin[2], bmax[2]);
                    assert!(!rects_strictly_overlap(ar, br));
                }
            }

            // Arrival point immediately south of Flight 2 top edge must rest on a solid slab panel.
            let arrival_x = spec.stair_core.center_x_m + spec.stair_core.width_m * 0.25;
            let arrival_z = cutout.3 + 0.35;
            let supported = f1.slab_panels.iter().any(|p| {
                let (min, max) = p.aabb();
                arrival_x >= min[0]
                    && arrival_x <= max[0]
                    && arrival_z >= min[2]
                    && arrival_z <= max[2]
                    && (max[1] - 0.0).abs() < 1e-3
            });
            assert!(supported, "{} arrival point ({arrival_x}, {arrival_z}) not supported by slab", spec.slug);
        }
    }

    #[test]
    fn stair_ramps_connect_exact_floor_elevations() {
        for &style in BusinessBuildingStyle::ALL {
            let spec = business_building_spec(style);
            let f0 = build_floor_stairwell(&spec, 0);
            let pitch = spec.tiers[0].floor_height_m;
            let ramp1 = f0.stair_parts.iter().find(|p| p.name == "StairRamp1").unwrap();
            let ramp2 = f0.stair_parts.iter().find(|p| p.name == "StairRamp2").unwrap();
            let landing = f0.stair_parts.iter().find(|p| p.name == "StairMidLanding").unwrap();

            let (r1_min, r1_max) = ramp1.aabb();
            let (r2_min, r2_max) = ramp2.aabb();
            let (_lm, lmax) = landing.aabb();
            assert!((lmax[1] - pitch * 0.5).abs() < 1e-3, "{} mid-landing top mismatch", spec.slug);
            assert!(r1_min[1] <= 0.02 && r1_max[1] >= pitch * 0.5 - 0.05);
            assert!(r2_min[1] <= pitch * 0.5 + 0.05 && r2_max[1] >= pitch - 0.05);
        }
    }

    #[test]
    fn stairwell_exclusion_clears_ground_door_and_vent_keepouts() {
        for &style in BusinessBuildingStyle::ALL {
            let spec = business_building_spec(style);
            let stair_ex = stairwell_exclusion_box(&spec, 0);
            let c = spec.cavity();
            let door_z_min = c.inner_depth_m() * 0.5 - 2.0;
            let door_overlap = stair_ex.min[0] < c.door_w_m * 0.5
                && stair_ex.max[0] > -c.door_w_m * 0.5
                && stair_ex.max[2] > door_z_min;
            assert!(
                !door_overlap,
                "{}: stairwell exclusion ({stair_ex:?}) overlaps front door keepout (z>{door_z_min})",
                spec.slug
            );
            let vent_x_max = -c.inner_width_m() * 0.5 + 1.6;
            let vent_overlap = stair_ex.min[0] < vent_x_max
                && stair_ex.min[2] < 0.9
                && stair_ex.max[2] > -0.9;
            assert!(
                !vent_overlap,
                "{}: stairwell exclusion overlaps -X vent keepout (x<{vent_x_max})",
                spec.slug
            );
        }
    }

    fn boxes_overlap_3d(a: &StairBox, b: &StairBox, eps: f32) -> bool {
        let (amin, amax) = a.aabb();
        let (bmin, bmax) = b.aabb();
        amin[0] < bmax[0] - eps
            && amax[0] > bmin[0] + eps
            && amin[1] < bmax[1] - eps
            && amax[1] > bmin[1] + eps
            && amin[2] < bmax[2] - eps
            && amax[2] > bmin[2] + eps
    }

    fn obb_overlaps_aabb(obb: &StairBox, aabb_box: &StairBox, eps: f32) -> bool {
        let rx = obb.rot_yxz_rad[0];
        if rx.abs() <= 1e-4 && obb.rot_yxz_rad[1].abs() <= 1e-4 && obb.rot_yxz_rad[2].abs() <= 1e-4 {
            return boxes_overlap_3d(obb, aabb_box, eps);
        }
        let (bmin, bmax) = aabb_box.aabb();
        let (s, c) = rx.sin_cos();
        // Inverse-rotate AABB corners around X into `obb`'s local space (rotation order is pure X).
        let (mut lmin_x, mut lmax_x) = (f32::INFINITY, f32::NEG_INFINITY);
        let (mut lmin_y, mut lmax_y) = (f32::INFINITY, f32::NEG_INFINITY);
        let (mut lmin_z, mut lmax_z) = (f32::INFINITY, f32::NEG_INFINITY);
        for &x in &[bmin[0], bmax[0]] {
            for &y in &[bmin[1], bmax[1]] {
                for &z in &[bmin[2], bmax[2]] {
                    let dx = x - obb.pos[0];
                    let dy = y - obb.pos[1];
                    let dz = z - obb.pos[2];
                    let ly = dy * c + dz * s;
                    let lz = -dy * s + dz * c;
                    lmin_x = lmin_x.min(dx);
                    lmax_x = lmax_x.max(dx);
                    lmin_y = lmin_y.min(ly);
                    lmax_y = lmax_y.max(ly);
                    lmin_z = lmin_z.min(lz);
                    lmax_z = lmax_z.max(lz);
                }
            }
        }
        let hx = obb.size[0] * 0.5;
        let hy = obb.size[1] * 0.5;
        let hz = obb.size[2] * 0.5;
        lmin_x < hx - eps
            && lmax_x > -hx + eps
            && lmin_y < hy - eps
            && lmax_y > -hy + eps
            && lmin_z < hz - eps
            && lmax_z > -hz + eps
    }

    fn is_balustrade_bar(name: &str) -> bool {
        name.ends_with("_Curb")
            || name.ends_with("_Mid_0")
            || name.ends_with("_Mid_1")
            || name.ends_with("_Top")
    }

    #[test]
    fn all_business_and_skyline_stairwells_have_zero_corner_divider_or_trim_overlaps() {
        use crate::world::districts::SKYLINE_SPIRES;

        let mut specs: Vec<MultiFloorBuildingSpec> = BusinessBuildingStyle::ALL
            .iter()
            .map(|&s| business_building_spec(s))
            .collect();
        for (i, &(_x, _z, w, h)) in SKYLINE_SPIRES.iter().enumerate() {
            let style = BusinessBuildingStyle::HIGHRISE_STYLES[i % 3];
            specs.push(skyline_tower_spec(i + 1, style, w, h));
        }

        const EPS: f32 = 0.002;
        for spec in &specs {
            let floors = spec.floor_count();
            for f in 0..floors {
                let tier = spec.tier_for_floor(f).expect("valid tier");
                let plan = build_floor_stairwell(spec, f);
                let ceiling_underside_y =
                    tier.clear_height_m - CEILING_LINER_THICK_M - CEILING_LINER_TOP_GAP_M;

                // Divider wall vs cap must not overlap.
                if let (Some(wall), Some(cap)) = (
                    plan.stair_parts.iter().find(|p| p.name == "StairDividerWall"),
                    plan.stair_parts.iter().find(|p| p.name == "StairDividerCap"),
                ) {
                    assert!(
                        !boxes_overlap_3d(wall, cap, EPS),
                        "{} floor {f}: StairDividerWall overlaps StairDividerCap",
                        spec.slug
                    );
                }

                // Mid-landing finish deck must rest strictly atop concrete landing.
                if let (Some(land), Some(deck)) = (
                    plan.stair_parts.iter().find(|p| p.name == "StairMidLanding"),
                    plan.stair_parts.iter().find(|p| p.name == "StairMidLandingDeck"),
                ) {
                    assert!(
                        !boxes_overlap_3d(land, deck, EPS),
                        "{} floor {f}: StairMidLandingDeck overlaps StairMidLanding",
                        spec.slug
                    );
                }

                // Visual treads must sit strictly proud of ramp plane at step centerline.
                if plan.has_ascending_stairs {
                    let core = spec.stair_core;
                    let (_min_x, _max_x, min_z, max_z) = core.bounds_xz();
                    let landing_d = core.landing_depth_m.max(STAIR_LANDING_DEPTH_M);
                    let run_z_north = min_z + landing_d;
                    let run_z_south = max_z - landing_d;
                    let run_m = (run_z_south - run_z_north).max(1.0);
                    let half_rise = tier.floor_height_m * 0.5;
                    for p in &plan.stair_parts {
                        if p.name.starts_with("Stair1Tread_") {
                            let ramp_y = ((run_z_south - p.pos[2]) / run_m) * half_rise;
                            let tread_top = p.pos[1] + p.size[1] * 0.5;
                            assert!(
                                tread_top > ramp_y + 0.004,
                                "{} floor {f} {}: top {tread_top:.4} not proud of StairRamp1 ({ramp_y:.4})",
                                spec.slug, p.name
                            );
                        } else if p.name.starts_with("Stair2Tread_") {
                            let ramp_y = half_rise + ((p.pos[2] - run_z_north) / run_m) * half_rise;
                            let tread_top = p.pos[1] + p.size[1] * 0.5;
                            assert!(
                                tread_top > ramp_y + 0.004,
                                "{} floor {f} {}: top {tread_top:.4} not proud of StairRamp2 ({ramp_y:.4})",
                                spec.slug, p.name
                            );
                        }
                    }
                }

                // All balustrade bars (curb/mid/top) and posts must not overlap perpendicular bars.
                let bars: Vec<&StairBox> = plan
                    .stair_parts
                    .iter()
                    .filter(|p| is_balustrade_bar(&p.name))
                    .collect();
                for i in 0..bars.len() {
                    for j in (i + 1)..bars.len() {
                        assert!(
                            !boxes_overlap_3d(bars[i], bars[j], EPS),
                            "{} floor {f}: balustrade bar '{}' overlaps '{}'",
                            spec.slug, bars[i].name, bars[j].name
                        );
                    }
                }
                for post in plan.stair_parts.iter().filter(|p| p.name.contains("_Post_")) {
                    let prefix = post.name.split("_Post_").next().unwrap_or("");
                    for bar in &bars {
                        let bar_prefix = bar.name.split('_').next().unwrap_or("");
                        if bar_prefix != prefix {
                            assert!(
                                !boxes_overlap_3d(post, bar, EPS),
                                "{} floor {f}: post '{}' overlaps perpendicular bar '{}'",
                                spec.slug, post.name, bar.name
                            );
                        }
                    }
                }

                // Exclusion box stays strictly below ceiling plane so `stairwell_cutout_exclusion_in_tier_space`
                // alone cuts ceiling liners, beams, and lights (preventing oversized sky holes).
                let stair_ex = stairwell_exclusion_box(spec, f);
                assert!(
                    stair_ex.max[1] < tier.clear_height_m - 0.05,
                    "{} floor {f}: stairwell_exclusion_box max_y {:.3} should stay below ceiling {:.3}",
                    spec.slug, stair_ex.max[1], tier.clear_height_m
                );

                // CeilingCutoutTrim sits flush inside `[ceiling_underside_y, tier.clear_height_m]`
                // and must never intersect any stair ramp, landing, divider wall/cap, or express part.
                // SlabCutoutTrim must avoid all slab panels.
                for p in &plan.stair_parts {
                    if p.name.starts_with("CeilingCutoutTrim_") {
                        let (pmin, pmax) = p.aabb();
                        assert!(
                            pmin[1] >= ceiling_underside_y - EPS
                                && pmax[1] <= tier.clear_height_m + EPS,
                            "{} floor {f} {}: y=[{:.4}, {:.4}] must sit flush in [{:.4}, {:.4}]",
                            spec.slug, p.name, pmin[1], pmax[1], ceiling_underside_y, tier.clear_height_m
                        );
                        for other in &plan.stair_parts {
                            let is_stair_or_express = other.name.starts_with("StairRamp")
                                || other.name.starts_with("StairDivider")
                                || other.name.starts_with("StairMidLanding")
                                || other.name.starts_with("ExpressPost_")
                                || other.name.starts_with("ExpressRung_");
                            if is_stair_or_express {
                                assert!(
                                    !obb_overlaps_aabb(other, p, EPS),
                                    "{} floor {f}: {} intersects '{}'",
                                    spec.slug, p.name, other.name
                                );
                            }
                        }
                    } else if p.name.starts_with("SlabCutoutTrim_") {
                        for slab in &plan.slab_panels {
                            assert!(
                                !boxes_overlap_3d(p, slab, EPS),
                                "{} floor {f}: {} overlaps slab panel {}",
                                spec.slug, p.name, slab.name
                            );
                        }
                    }
                }
            }
        }
    }
}
