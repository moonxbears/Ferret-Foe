//! Pure-Rust (Godot-free) elevator shaft core specification, floor enclosure builder,
//! exclusion/cutout generators, and architectural invariants for all multi-floor business
//! buildings and skyline spires.
//!
//! Coordinate convention (building-local XZ, floor-local Y where `y = 0.0` is the walkable top
//! surface of the current floor slab):
//! - Shaft sits immediately west (`-X`) of the switchback stairwell core with a `0.14 m` gap
//!   clearing `ShaftRailWest`'s outer curb (`sx0 - 0.09 m`) by `0.05 m`.
//! - Doorway (`1.36 × 2.30 m`) opens south (`+Z`, `door_facing_yaw_rad = 0.0`) onto an
//!   unobstructed `1.60 m` entry apron.
//! - Enclosure walls span `y = 0.0..floor_height_m` on intermediate floors (`f < floor_count - 1`)
//!   and `y = 0.0..clear_height_m` on the top floor with a closed cap under the roof.
//! - Decorative marble/brass doorway surround trim and call-button bezel plate mount strictly
//!   outside `+Z` (`max_z_m + 0.004..0.056 m`) with zero Z-fighting against walls or slabs.

use crate::world::buildings::{BusinessBuildingStyle, MultiFloorBuildingSpec, StairCoreSpec};
use crate::world::interiors::ExclusionBox;

/// Outer X width of the elevator hoistway shaft including side walls (meters).
pub const ELEVATOR_SHAFT_WIDTH_M: f32 = 2.00;
/// Outer Z depth of the elevator hoistway shaft including north/south walls (meters).
pub const ELEVATOR_SHAFT_DEPTH_M: f32 = 2.00;
/// Thickness of each reinforced elevator shaft wall (meters; clear interior = `1.72 × 1.72 m`).
pub const ELEVATOR_WALL_THICK_M: f32 = 0.14;
/// Clear horizontal width of the south (`+Z`) elevator doorway opening (meters).
pub const ELEVATOR_DOOR_WIDTH_M: f32 = 1.36;
/// Clear vertical height of the south (`+Z`) elevator doorway opening (meters).
pub const ELEVATOR_DOOR_HEIGHT_M: f32 = 2.30;
/// Horizontal gap separating the elevator shaft east face from `stair_core` west edge (meters).
/// Clears `ShaftRailWest` outer curb (`sx0 - 0.09 m`) by `0.05 m`.
pub const ELEVATOR_STAIR_GAP_M: f32 = 0.14;
/// Unobstructed lobby/landing clearance south of the `+Z` doorway opening (meters).
pub const ELEVATOR_ENTRY_APRON_M: f32 = 1.60;
/// Lift of cab floor deck top above `floor_y_m[f]` to avoid Z-fighting with Floor 0 `PlinthFloor` (meters).
pub const ELEVATOR_CAB_FLOOR_OFFSET_M: f32 = 0.024;
/// Side and rear clearance padding around the shaft inside `InteriorSpec.exclusions` (meters).
pub const ELEVATOR_EXCLUSION_SIDE_PAD_M: f32 = 0.12;
/// Canonical doorway facing yaw in building-local radians (`0.0` faces `+Z`).
pub const ELEVATOR_DOOR_FACING_YAW_RAD: f32 = 0.0;
/// Call-button bezel center height above the current floor surface (meters).
pub const ELEVATOR_CALL_PANEL_HEIGHT_M: f32 = 1.15;
/// Call-button bezel X inset from `max_x_m` onto the `+X` south jamb (meters).
pub const ELEVATOR_CALL_PANEL_OFFSET_X_M: f32 = 0.16;
/// Call-button interaction anchor Z offset proud of `max_z_m` (meters).
pub const ELEVATOR_CALL_PANEL_OFFSET_Z_M: f32 = 0.06;
/// Structural thickness of the closed shaft roof cap on the top floor (meters).
pub const ELEVATOR_ROOF_CAP_THICK_M: f32 = 0.14;
/// Thickness of the flush doorway threshold sill emitted on floors `f >= 1` (meters).
pub const ELEVATOR_DOOR_SILL_THICK_M: f32 = 0.08;

/// Outer south-facade doorway trim geometry constants (strictly proud of `max_z_m`).
const TRIM_WALL_GAP_M: f32 = 0.004;
const TRIM_MARBLE_DEPTH_M: f32 = 0.016;
const TRIM_BRASS_FRAME_W_M: f32 = 0.08;
const TRIM_BRASS_FRAME_DEPTH_M: f32 = 0.036;
const TRIM_LINTEL_HEIGHT_M: f32 = 0.10;
const TRIM_HEADER_BAND_H_M: f32 = 0.46;
const TRIM_HEADER_CAP_H_M: f32 = 0.05;
const TRIM_HEADER_CAP_DEPTH_M: f32 = 0.032;
const TRIM_CALL_PLATE_W_M: f32 = 0.12;
const TRIM_CALL_PLATE_H_M: f32 = 0.26;
const TRIM_CALL_PLATE_DEPTH_M: f32 = 0.020;
const TRIM_CALL_PLATE_GAP_M: f32 = 0.004;
const TRIM_CALL_BTN_SIZE_M: f32 = 0.04;
const TRIM_CALL_BTN_DEPTH_M: f32 = 0.010;
const TRIM_CALL_BTN_GAP_M: f32 = 0.002;
const MIN_EXCLUSION_HEIGHT_M: f32 = 1.80;
const EXCLUSION_CEILING_CLEAR_M: f32 = 0.50;
const TOP_FLOOR_CUTOUT_MAX_Y_M: f32 = 1.0;

/// Continuous vertical elevator shaft specification stacked identically across all building floors.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElevatorCoreSpec {
    /// Building-local X center of the elevator hoistway shaft (meters).
    pub center_x_m: f32,
    /// Building-local Z center of the elevator hoistway shaft (meters).
    pub center_z_m: f32,
    /// Total outer shaft X width including walls (meters).
    pub width_m: f32,
    /// Total outer shaft Z depth including walls (meters).
    pub depth_m: f32,
    /// Thickness of each shaft enclosure wall (meters).
    pub wall_thick_m: f32,
    /// Clear doorway width on the south (`+Z`) facade (meters).
    pub door_width_m: f32,
    /// Clear doorway height on the south (`+Z`) facade (meters).
    pub door_height_m: f32,
    /// Building-local facing yaw of the doorway opening in radians (`0.0` = `+Z`).
    pub door_facing_yaw_rad: f32,
}

impl ElevatorCoreSpec {
    /// Derive the canonical elevator core directly west of `stair_core`.
    pub fn from_stair_core(stair_core: &StairCoreSpec) -> Self {
        let (sx0, _sx1, sz0, _sz1) = stair_core.bounds_xz();
        let max_x_m = sx0 - ELEVATOR_STAIR_GAP_M;
        let min_x_m = max_x_m - ELEVATOR_SHAFT_WIDTH_M;
        let min_z_m = sz0;
        let max_z_m = min_z_m + ELEVATOR_SHAFT_DEPTH_M;
        Self {
            center_x_m: (min_x_m + max_x_m) * 0.5,
            center_z_m: (min_z_m + max_z_m) * 0.5,
            width_m: ELEVATOR_SHAFT_WIDTH_M,
            depth_m: ELEVATOR_SHAFT_DEPTH_M,
            wall_thick_m: ELEVATOR_WALL_THICK_M,
            door_width_m: ELEVATOR_DOOR_WIDTH_M,
            door_height_m: ELEVATOR_DOOR_HEIGHT_M,
            door_facing_yaw_rad: ELEVATOR_DOOR_FACING_YAW_RAD,
        }
    }

    /// Outer shaft XZ bounds `(min_x, max_x, min_z, max_z)` in building-local meters.
    #[inline]
    pub fn bounds_xz(&self) -> (f32, f32, f32, f32) {
        let hw = self.width_m * 0.5;
        let hd = self.depth_m * 0.5;
        (
            self.center_x_m - hw,
            self.center_x_m + hw,
            self.center_z_m - hd,
            self.center_z_m + hd,
        )
    }

    /// Clear interior shaft XZ bounds `(min_x, max_x, min_z, max_z)` inside the walls (meters).
    #[inline]
    pub fn inner_bounds_xz(&self) -> (f32, f32, f32, f32) {
        let (x0, x1, z0, z1) = self.bounds_xz();
        let t = self.wall_thick_m;
        (x0 + t, x1 - t, z0 + t, z1 - t)
    }

    /// Clear doorway horizontal span `(door_x0, door_x1)` centered on the south (`+Z`) wall.
    #[inline]
    pub fn doorway_bounds_x(&self) -> (f32, f32) {
        let hdw = self.door_width_m * 0.5;
        (self.center_x_m - hdw, self.center_x_m + hdw)
    }

    /// Shaft center `[center_x_m, center_z_m]` in building-local meters.
    #[inline]
    pub const fn center_xz(&self) -> [f32; 2] {
        [self.center_x_m, self.center_z_m]
    }

    /// Shaft outer footprint `[width_m, depth_m]` in meters.
    #[inline]
    pub const fn size_xz(&self) -> [f32; 2] {
        [self.width_m, self.depth_m]
    }
}

/// Semantic material roles for elevator hoistway walls, marble/brass trim, and call bezel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ElevatorMaterial {
    ShaftConcrete,
    ShaftMarble,
    ShaftDarkStone,
    ShaftBrass,
    ShaftGlow,
}

/// Axis-aligned box primitive in floor-local space (building-local XZ, `y = 0.0` at floor top).
#[derive(Debug, Clone, PartialEq)]
pub struct ElevatorBox {
    /// Descriptive node/collider name (`ElevCol_*` for colliders, `ElevTrim_*` for trim).
    pub name: String,
    /// Box center in meters.
    pub pos: [f32; 3],
    /// Full box dimensions `(size_x, size_y, size_z)` in meters.
    pub size: [f32; 3],
    /// Rotation in Godot `EulerOrder::YXZ` radians (`[rx, ry, rz]`).
    pub rot_yxz_rad: [f32; 3],
    /// Semantic material role mapped to `MaterialKey` by the interior scene builder.
    pub material: ElevatorMaterial,
    /// Whether this box emits a static Jolt `BoxShape3D` under `InteriorCollision`.
    pub collidable: bool,
}

impl ElevatorBox {
    /// Axis-aligned `(min, max)` bounds of this box in floor-local meters.
    #[inline]
    pub fn aabb(&self) -> ([f32; 3], [f32; 3]) {
        let hx = self.size[0] * 0.5;
        let hy = self.size[1] * 0.5;
        let hz = self.size[2] * 0.5;
        (
            [self.pos[0] - hx, self.pos[1] - hy, self.pos[2] - hz],
            [self.pos[0] + hx, self.pos[1] + hy, self.pos[2] + hz],
        )
    }
}

/// Complete single-floor structural and trim plan for the elevator hoistway shaft.
#[derive(Debug, Clone, PartialEq)]
pub struct FloorElevatorPlan {
    pub floor_index: usize,
    pub has_next_floor: bool,
    /// Collidable enclosure walls/cap/sill (`ElevCol_*`) plus non-collidable facade trim (`ElevTrim_*`).
    pub parts: Vec<ElevatorBox>,
}

/// Building-local anchor position of the exterior call-button panel on `floor_y_m`.
#[inline]
pub fn elevator_call_panel_local_pos(core: &ElevatorCoreSpec, floor_y_m: f32) -> [f32; 3] {
    let (_x0, max_x, _z0, max_z) = core.bounds_xz();
    [
        max_x - ELEVATOR_CALL_PANEL_OFFSET_X_M,
        floor_y_m + ELEVATOR_CALL_PANEL_HEIGHT_M,
        max_z + ELEVATOR_CALL_PANEL_OFFSET_Z_M,
    ]
}

/// Short human-readable floor label matching `business_floor_archetype` without Godot deps.
pub const fn floor_display_label(
    style: BusinessBuildingStyle,
    floor_idx: usize,
    total_floors: usize,
) -> &'static str {
    let is_ground = floor_idx == 0;
    let is_top = floor_idx + 1 >= total_floors;
    match style {
        BusinessBuildingStyle::UrbanMidriseBrick => {
            if is_ground {
                "Cafe"
            } else if is_top {
                "Executive"
            } else {
                "Loft Studio"
            }
        }
        BusinessBuildingStyle::UrbanMidriseEco => {
            if is_ground {
                "Office Lobby"
            } else if is_top {
                "Penthouse"
            } else {
                "Workspace"
            }
        }
        BusinessBuildingStyle::UrbanMidriseCream => {
            if is_ground {
                "Bank Hall"
            } else if is_top {
                "Executive"
            } else {
                "Office"
            }
        }
        BusinessBuildingStyle::MegaBlockArtDeco => {
            if is_ground {
                "Lobby"
            } else if is_top {
                "Penthouse"
            } else if floor_idx.is_multiple_of(3) {
                "Executive"
            } else {
                "Office"
            }
        }
        BusinessBuildingStyle::MegaBlockGlass => {
            if is_ground {
                "Atrium"
            } else if is_top {
                "Penthouse"
            } else if floor_idx.is_multiple_of(2) {
                "Workspace"
            } else {
                "Office"
            }
        }
        BusinessBuildingStyle::MegaBlockSlate => {
            if is_ground {
                "Lobby"
            } else if is_top {
                "Penthouse"
            } else if floor_idx.is_multiple_of(2) {
                "Loft Studio"
            } else {
                "Executive"
            }
        }
    }
}

/// Exclusion box in **building-local** XZ covering the elevator shaft and `+Z` entry apron.
pub fn elevator_exclusion_box(spec: &MultiFloorBuildingSpec, floor_index: usize) -> ExclusionBox {
    let (x0, x1, z0, z1) = spec.elevator_core.bounds_xz();
    let clear_h = spec
        .tier_for_floor(floor_index)
        .map_or(3.45, |t| t.clear_height_m);
    let height_m = (clear_h - EXCLUSION_CEILING_CLEAR_M).max(MIN_EXCLUSION_HEIGHT_M);
    ExclusionBox::from_xz(
        x0 - ELEVATOR_EXCLUSION_SIDE_PAD_M,
        x1 + ELEVATOR_EXCLUSION_SIDE_PAD_M,
        z0 - ELEVATOR_EXCLUSION_SIDE_PAD_M,
        z1 + ELEVATOR_ENTRY_APRON_M,
        height_m,
    )
}

/// Exclusion box translated into **tier-centered** `InteriorSpec` coordinates for `floor_index`.
pub fn elevator_exclusion_box_in_tier_space(
    spec: &MultiFloorBuildingSpec,
    floor_index: usize,
) -> ExclusionBox {
    let ex = elevator_exclusion_box(spec, floor_index);
    let (ox, oz) = spec
        .tier_for_floor(floor_index)
        .map_or((0.0, 0.0), |t| (t.offset_x_m, t.offset_z_m));
    ExclusionBox::new(
        [ex.min[0] - ox, ex.min[1], ex.min[2] - oz],
        [ex.max[0] - ox, ex.max[1], ex.max[2] - oz],
    )
}

/// Cutout exclusion box in **tier-centered** space covering the exact hoistway footprint.
///
/// Uses `min_y = 0.0` on ALL floors (including Floor 0 to remove floor inlays under the cab),
/// `max_y = clear_h` below the top floor (cutting ceilings/lights), and `max_y = 1.0` on the top
/// floor (keeping the roof ceiling continuous above the closed shaft cap).
pub fn elevator_cutout_exclusion_in_tier_space(
    spec: &MultiFloorBuildingSpec,
    floor_index: usize,
) -> ExclusionBox {
    let (x0, x1, z0, z1) = spec.elevator_core.bounds_xz();
    let (ox, oz) = spec
        .tier_for_floor(floor_index)
        .map_or((0.0, 0.0), |t| (t.offset_x_m, t.offset_z_m));
    let clear_h = spec
        .tier_for_floor(floor_index)
        .map_or(3.45, |t| t.clear_height_m);
    let has_next_floor = floor_index + 1 < spec.floor_count();
    let max_y = if has_next_floor {
        clear_h
    } else {
        TOP_FLOOR_CUTOUT_MAX_Y_M
    };
    ExclusionBox::new([x0 - ox, 0.0, z0 - oz], [x1 - ox, max_y, z1 - oz])
}

/// Push a non-rotated `ElevatorBox` defined by its exact axis-aligned `(min, max)` corners.
fn box_from_bounds(
    name: &str,
    min_xyz: [f32; 3],
    max_xyz: [f32; 3],
    material: ElevatorMaterial,
    collidable: bool,
) -> ElevatorBox {
    ElevatorBox {
        name: name.to_owned(),
        pos: [
            (min_xyz[0] + max_xyz[0]) * 0.5,
            (min_xyz[1] + max_xyz[1]) * 0.5,
            (min_xyz[2] + max_xyz[2]) * 0.5,
        ],
        size: [
            max_xyz[0] - min_xyz[0],
            max_xyz[1] - min_xyz[1],
            max_xyz[2] - min_xyz[2],
        ],
        rot_yxz_rad: [0.0, 0.0, 0.0],
        material,
        collidable,
    }
}

/// Build the complete elevator hoistway enclosure walls, optional top cap, upper-floor sill,
/// marble/brass doorway surround, and call-button bezel plate for `floor_index`.
pub fn build_floor_elevator(
    spec: &MultiFloorBuildingSpec,
    floor_index: usize,
) -> FloorElevatorPlan {
    let total_floors = spec.floor_count();
    let has_next_floor = floor_index + 1 < total_floors;
    let tier = spec
        .tier_for_floor(floor_index)
        .unwrap_or_else(|| &spec.tiers[spec.tiers.len().saturating_sub(1)]);
    let wall_h = if has_next_floor {
        tier.floor_height_m
    } else {
        tier.clear_height_m
    };

    let core = spec.elevator_core;
    let (x0, x1, z0, z1) = core.bounds_xz();
    let (ix0, ix1, iz0, iz1) = core.inner_bounds_xz();
    let (door_x0, door_x1) = core.doorway_bounds_x();
    let door_h = core.door_height_m;

    let mut parts = Vec::with_capacity(17);

    // 1. Structural enclosure walls (strictly non-overlapping, contained in [x0,x1] × [z0,z1]).
    parts.push(box_from_bounds(
        "ElevCol_West",
        [x0, 0.0, z0],
        [ix0, wall_h, z1],
        ElevatorMaterial::ShaftConcrete,
        true,
    ));
    parts.push(box_from_bounds(
        "ElevCol_East",
        [ix1, 0.0, z0],
        [x1, wall_h, z1],
        ElevatorMaterial::ShaftConcrete,
        true,
    ));
    parts.push(box_from_bounds(
        "ElevCol_North",
        [ix0, 0.0, z0],
        [ix1, wall_h, iz0],
        ElevatorMaterial::ShaftConcrete,
        true,
    ));
    parts.push(box_from_bounds(
        "ElevCol_SouthLeftJamb",
        [ix0, 0.0, iz1],
        [door_x0, wall_h, z1],
        ElevatorMaterial::ShaftConcrete,
        true,
    ));
    parts.push(box_from_bounds(
        "ElevCol_SouthRightJamb",
        [door_x1, 0.0, iz1],
        [ix1, wall_h, z1],
        ElevatorMaterial::ShaftConcrete,
        true,
    ));
    parts.push(box_from_bounds(
        "ElevCol_SouthHeader",
        [door_x0, door_h, iz1],
        [door_x1, wall_h, z1],
        ElevatorMaterial::ShaftConcrete,
        true,
    ));

    // Top-floor closed hoistway roof cap tucked cleanly inside the inner shaft walls.
    if !has_next_floor {
        parts.push(box_from_bounds(
            "ElevCol_RoofCap",
            [ix0, wall_h - ELEVATOR_ROOF_CAP_THICK_M, iz0],
            [ix1, wall_h, iz1],
            ElevatorMaterial::ShaftConcrete,
            true,
        ));
    }

    // Upper-floor flush doorway threshold sill bridging the south wall thickness (`y in [-0.08, 0.0]`).
    if floor_index >= 1 {
        parts.push(box_from_bounds(
            "ElevCol_DoorSill",
            [door_x0, -ELEVATOR_DOOR_SILL_THICK_M, iz1],
            [door_x1, 0.0, z1],
            ElevatorMaterial::ShaftDarkStone,
            true,
        ));
    }

    // 2. Non-collidable Art-Deco marble/brass doorway surround strictly proud of `max_z`.
    let trim_z0 = z1 + TRIM_WALL_GAP_M;
    let marble_z1 = trim_z0 + TRIM_MARBLE_DEPTH_M;
    let brass_z1 = trim_z0 + TRIM_BRASS_FRAME_DEPTH_M;
    let frame_x0 = door_x0 - TRIM_BRASS_FRAME_W_M;
    let frame_x1 = door_x1 + TRIM_BRASS_FRAME_W_M;
    let lintel_y1 = door_h + TRIM_LINTEL_HEIGHT_M;
    let header_y1 = (lintel_y1 + TRIM_HEADER_BAND_H_M).min(tier.clear_height_m - 0.14);
    let cap_y1 = (header_y1 + TRIM_HEADER_CAP_H_M).min(tier.clear_height_m - 0.08);

    parts.push(box_from_bounds(
        "ElevTrim_MarbleL",
        [x0, 0.0, trim_z0],
        [frame_x0, lintel_y1, marble_z1],
        ElevatorMaterial::ShaftMarble,
        false,
    ));
    parts.push(box_from_bounds(
        "ElevTrim_MarbleR",
        [frame_x1, 0.0, trim_z0],
        [x1, lintel_y1, marble_z1],
        ElevatorMaterial::ShaftMarble,
        false,
    ));
    parts.push(box_from_bounds(
        "ElevTrim_MarbleHeader",
        [x0, lintel_y1, trim_z0],
        [x1, header_y1, marble_z1],
        ElevatorMaterial::ShaftDarkStone,
        false,
    ));
    parts.push(box_from_bounds(
        "ElevTrim_HeaderCap",
        [x0, header_y1, trim_z0],
        [x1, cap_y1, trim_z0 + TRIM_HEADER_CAP_DEPTH_M],
        ElevatorMaterial::ShaftBrass,
        false,
    ));
    parts.push(box_from_bounds(
        "ElevTrim_DoorJambL",
        [frame_x0, 0.0, trim_z0],
        [door_x0, door_h, brass_z1],
        ElevatorMaterial::ShaftBrass,
        false,
    ));
    parts.push(box_from_bounds(
        "ElevTrim_DoorJambR",
        [door_x1, 0.0, trim_z0],
        [frame_x1, door_h, brass_z1],
        ElevatorMaterial::ShaftBrass,
        false,
    ));
    parts.push(box_from_bounds(
        "ElevTrim_DoorLintel",
        [frame_x0, door_h, trim_z0],
        [frame_x1, lintel_y1, brass_z1],
        ElevatorMaterial::ShaftBrass,
        false,
    ));

    // Call-button bezel plate and glowing button jewel on the `+X` south jamb at `y = 1.15 m`.
    let btn_cx = x1 - ELEVATOR_CALL_PANEL_OFFSET_X_M;
    let btn_cy = ELEVATOR_CALL_PANEL_HEIGHT_M;
    let plate_z0 = marble_z1 + TRIM_CALL_PLATE_GAP_M;
    let plate_z1 = plate_z0 + TRIM_CALL_PLATE_DEPTH_M;
    parts.push(box_from_bounds(
        "ElevTrim_CallPlate",
        [
            btn_cx - TRIM_CALL_PLATE_W_M * 0.5,
            btn_cy - TRIM_CALL_PLATE_H_M * 0.5,
            plate_z0,
        ],
        [
            btn_cx + TRIM_CALL_PLATE_W_M * 0.5,
            btn_cy + TRIM_CALL_PLATE_H_M * 0.5,
            plate_z1,
        ],
        ElevatorMaterial::ShaftBrass,
        false,
    ));
    let glow_z0 = plate_z1 + TRIM_CALL_BTN_GAP_M;
    let glow_z1 = glow_z0 + TRIM_CALL_BTN_DEPTH_M;
    let bh = TRIM_CALL_BTN_SIZE_M * 0.5;
    parts.push(box_from_bounds(
        "ElevTrim_CallBtnGlow",
        [btn_cx - bh, btn_cy - bh, glow_z0],
        [btn_cx + bh, btn_cy + bh, glow_z1],
        ElevatorMaterial::ShaftGlow,
        false,
    ));

    FloorElevatorPlan {
        floor_index,
        has_next_floor,
        parts,
    }
}

/// Validate shaft containment, clearance from stair/express/entry/vent zones, and enclosure
/// invariants for any `MultiFloorBuildingSpec`.
pub fn validate_building_elevator(spec: &MultiFloorBuildingSpec) -> Result<(), String> {
    let (ix0, ix1, iz0, iz1) = spec.core_intersection_bounds_xz();
    let (ex0, ex1, ez0, ez1) = spec.elevator_core.bounds_xz();
    let (sx0, sx1, sz0, sz1) = spec.stair_core.bounds_xz();
    const EPS: f32 = 1e-3;

    if ex0 < ix0 - EPS || ex1 > ix1 + EPS || ez0 < iz0 - EPS || ez1 > iz1 + EPS {
        return Err(format!(
            "{}: elevator shaft ({ex0:.2}..{ex1:.2}, {ez0:.2}..{ez1:.2}) escapes tier intersection ({ix0:.2}..{ix1:.2}, {iz0:.2}..{iz1:.2})",
            spec.slug
        ));
    }
    if ex1 > sx0 - 0.09 - 0.04 {
        return Err(format!(
            "{}: elevator shaft max_x {ex1:.3} too close to ShaftRailWest curb at {:.3}",
            spec.slug,
            sx0 - 0.09
        ));
    }
    let apron = (ex0, ex1, ez1, ez1 + ELEVATOR_ENTRY_APRON_M);
    if rects_strictly_overlap(apron, (sx0 - 0.09, sx1 + 0.09, sz0 - 0.09, sz1)) {
        return Err(format!("{}: elevator entry apron overlaps stairwell core", spec.slug));
    }

    let c = spec.cavity();
    let door_z_min = c.inner_depth_m() * 0.5 - 2.0;
    if apron.3 > door_z_min && ex0 < c.door_w_m * 0.5 && ex1 > -c.door_w_m * 0.5 {
        return Err(format!("{}: elevator entry apron overlaps Floor 0 +Z door keepout", spec.slug));
    }
    let vent_x_max = -c.inner_width_m() * 0.5 + 1.6;
    if ex0 < vent_x_max && ez0 < 0.9 && apron.3 > -0.9 {
        return Err(format!("{}: elevator shaft/apron overlaps Floor 0 -X vent keepout", spec.slug));
    }
    Ok(())
}

fn rects_strictly_overlap(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
    const EPS: f32 = 1e-4;
    a.0 < b.1 - EPS && a.1 > b.0 + EPS && a.2 < b.3 - EPS && a.3 > b.2 + EPS
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::buildings::stairwell::{
        build_floor_stairwell, express_core_bounds, stairwell_cutout_exclusion_in_tier_space,
        stairwell_exclusion_box_in_tier_space,
    };
    use crate::world::buildings::{business_building_spec, skyline_tower_spec};
    use crate::world::districts::SKYLINE_SPIRES;
    use crate::world::interiors::builder::business_floor_archetype;
    use crate::world::interiors::{InteriorSpec, generate_interior};

    fn all_15_building_specs() -> Vec<MultiFloorBuildingSpec> {
        let mut specs: Vec<MultiFloorBuildingSpec> = BusinessBuildingStyle::ALL
            .iter()
            .map(|&s| business_building_spec(s))
            .collect();
        for (i, &(_x, _z, w, h)) in SKYLINE_SPIRES.iter().enumerate() {
            let style = BusinessBuildingStyle::HIGHRISE_STYLES[i % 3];
            specs.push(skyline_tower_spec(i + 1, style, w, h));
        }
        assert_eq!(specs.len(), 15);
        specs
    }

    fn boxes_overlap_3d(a: &ElevatorBox, b: &ElevatorBox, eps: f32) -> bool {
        let (amin, amax) = a.aabb();
        let (bmin, bmax) = b.aabb();
        amin[0] < bmax[0] - eps
            && amax[0] > bmin[0] + eps
            && amin[1] < bmax[1] - eps
            && amax[1] > bmin[1] + eps
            && amin[2] < bmax[2] - eps
            && amax[2] > bmin[2] + eps
    }

    fn box_overlaps_aabb(a: &ElevatorBox, bmin: [f32; 3], bmax: [f32; 3], eps: f32) -> bool {
        let (amin, amax) = a.aabb();
        amin[0] < bmax[0] - eps
            && amax[0] > bmin[0] + eps
            && amin[1] < bmax[1] - eps
            && amax[1] > bmin[1] + eps
            && amin[2] < bmax[2] - eps
            && amax[2] > bmin[2] + eps
    }

    #[test]
    fn all_15_buildings_satisfy_shaft_containment_and_clearance() {
        for spec in all_15_building_specs() {
            validate_building_elevator(&spec)
                .unwrap_or_else(|e| panic!("elevator validation failed: {e}"));

            let (ex0, ex1, ez0, ez1) = spec.elevator_core.bounds_xz();
            let (sx0, sx1, sz0, sz1) = spec.stair_core.bounds_xz();
            assert!((ex1 - (sx0 - ELEVATOR_STAIR_GAP_M)).abs() < 1e-4);
            assert!((ex1 - ex0 - ELEVATOR_SHAFT_WIDTH_M).abs() < 1e-4);
            assert!((ez0 - sz0).abs() < 1e-4);
            assert!((ez1 - ez0 - ELEVATOR_SHAFT_DEPTH_M).abs() < 1e-4);
            assert_eq!(spec.elevator_core.door_facing_yaw_rad, 0.0);

            if let Some(ex) = express_core_bounds(&spec) {
                let shaft_and_apron = (ex0, ex1, ez0, ez1 + ELEVATOR_ENTRY_APRON_M);
                let ex_rect = (ex.min_x_m, ex.max_x_m, ex.min_z_m, ex.max_z_m);
                assert!(
                    !rects_strictly_overlap(shaft_and_apron, ex_rect),
                    "{}: elevator shaft/apron overlaps express core",
                    spec.slug
                );
            }
            let stair_rect = (sx0 - 0.09, sx1 + 0.09, sz0 - 0.09, sz1);
            assert!(!rects_strictly_overlap((ex0, ex1, ez0, ez1), stair_rect));
        }
    }

    #[test]
    fn enclosure_walls_trim_and_slab_panels_are_non_overlapping_across_all_15_buildings() {
        const EPS: f32 = 1e-3;
        for spec in all_15_building_specs() {
            let floors = spec.floor_count();
            let (ex0, ex1, ez0, ez1) = spec.elevator_core.bounds_xz();
            let (dx0, dx1) = spec.elevator_core.doorway_bounds_x();
            let sample_floors = [0usize, 1, floors - 1];

            for f in sample_floors {
                let tier = spec.tier_for_floor(f).expect("valid tier");
                let wall_h = if f + 1 < floors {
                    tier.floor_height_m
                } else {
                    tier.clear_height_m
                };
                let plan = build_floor_elevator(&spec, f);
                let stair = build_floor_stairwell(&spec, f);

                let required_walls = [
                    "ElevCol_West",
                    "ElevCol_North",
                    "ElevCol_East",
                    "ElevCol_SouthLeftJamb",
                    "ElevCol_SouthRightJamb",
                    "ElevCol_SouthHeader",
                ];
                for wname in required_walls {
                    let w = plan
                        .parts
                        .iter()
                        .find(|p| p.name == wname)
                        .unwrap_or_else(|| panic!("{} f{f} missing {wname}", spec.slug));
                    assert!(w.collidable);
                    let (wmin, wmax) = w.aabb();
                    assert!(
                        wmin[0] >= ex0 - EPS
                            && wmax[0] <= ex1 + EPS
                            && wmin[2] >= ez0 - EPS
                            && wmax[2] <= ez1 + EPS,
                        "{} f{f} {wname} escapes shaft XZ",
                        spec.slug
                    );
                    if wname == "ElevCol_SouthHeader" {
                        assert!((wmin[1] - ELEVATOR_DOOR_HEIGHT_M).abs() < EPS);
                        assert!((wmax[1] - wall_h).abs() < EPS);
                    } else {
                        assert!(wmin[1].abs() < EPS);
                        assert!((wmax[1] - wall_h).abs() < EPS);
                    }
                }

                // Doorway clear opening `[dx0, dx1] × [0.0, 2.30] × [iz1, z1]` stays unobstructed.
                let (_ix0, _ix1, _iz0, iz1) = spec.elevator_core.inner_bounds_xz();
                for p in &plan.parts {
                    if p.collidable {
                        assert!(
                            !box_overlaps_aabb(
                                p,
                                [dx0, 0.0, iz1],
                                [dx1, ELEVATOR_DOOR_HEIGHT_M, ez1],
                                EPS
                            ),
                            "{} f{f} collider {} blocks doorway opening",
                            spec.slug,
                            p.name
                        );
                    }
                }

                // Roof cap present on top floor only; door sill present on upper floors only.
                assert_eq!(
                    plan.parts.iter().any(|p| p.name == "ElevCol_RoofCap"),
                    f + 1 == floors
                );
                assert_eq!(
                    plan.parts.iter().any(|p| p.name == "ElevCol_DoorSill"),
                    f >= 1
                );

                // Call plate centered at `max_x - 0.16, y = 1.15`, facing `+Z`.
                let plate = plan
                    .parts
                    .iter()
                    .find(|p| p.name == "ElevTrim_CallPlate")
                    .expect("call plate");
                assert!(!plate.collidable);
                assert!((plate.pos[0] - (ex1 - ELEVATOR_CALL_PANEL_OFFSET_X_M)).abs() < EPS);
                assert!((plate.pos[1] - ELEVATOR_CALL_PANEL_HEIGHT_M).abs() < EPS);
                assert!(plate.pos[2] > ez1);

                // Pairwise non-overlap among all elevator parts.
                for i in 0..plan.parts.len() {
                    for j in (i + 1)..plan.parts.len() {
                        assert!(
                            !boxes_overlap_3d(&plan.parts[i], &plan.parts[j], EPS),
                            "{} f{f}: '{}' overlaps '{}'",
                            spec.slug,
                            plan.parts[i].name,
                            plan.parts[j].name
                        );
                    }
                }

                // Zero overlap against stairwell slab panels.
                for part in &plan.parts {
                    for slab in &stair.slab_panels {
                        let (smin, smax) = slab.aabb();
                        assert!(
                            !box_overlaps_aabb(part, smin, smax, EPS),
                            "{} f{f}: '{}' overlaps slab '{}'",
                            spec.slug,
                            part.name,
                            slab.name
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn generated_interiors_place_zero_walls_or_furniture_in_shaft_or_apron() {
        const EPS: f32 = 1e-3;
        for spec in all_15_building_specs() {
            let floors = spec.floor_count();
            let (ex0, ex1, ez0, ez1) = spec.elevator_core.bounds_xz();
            let blocked_min = [ex0, 0.0, ez0];
            let blocked_max = [ex1, 2.5, ez1 + ELEVATOR_ENTRY_APRON_M];

            for f in 0..floors {
                let tier = spec.tier_for_floor(f).expect("valid tier");
                let arch = business_floor_archetype(spec.style, f, floors);
                let ispec = InteriorSpec::new(
                    arch,
                    tier.width_m,
                    tier.clear_height_m,
                    tier.depth_m,
                    tier.wall_thick_m,
                    spec.door_w_m,
                    spec.door_h_m,
                    f == 0,
                    0xE1EC_0000 + f as u64,
                )
                .with_exclusions(vec![
                    stairwell_exclusion_box_in_tier_space(&spec, f),
                    elevator_exclusion_box_in_tier_space(&spec, f),
                ])
                .with_floor_cutouts(vec![
                    stairwell_cutout_exclusion_in_tier_space(&spec, f),
                    elevator_cutout_exclusion_in_tier_space(&spec, f),
                ]);

                let plan = generate_interior(&ispec);
                let ox = tier.offset_x_m;
                let oz = tier.offset_z_m;

                for wall in &plan.partitions {
                    let (mut wmin, mut wmax) = wall.aabb();
                    wmin[0] += ox;
                    wmax[0] += ox;
                    wmin[2] += oz;
                    wmax[2] += oz;
                    let overlaps = wmin[0] < blocked_max[0] - EPS
                        && wmax[0] > blocked_min[0] + EPS
                        && wmin[1] < blocked_max[1] - EPS
                        && wmax[1] > blocked_min[1] + EPS
                        && wmin[2] < blocked_max[2] - EPS
                        && wmax[2] > blocked_min[2] + EPS;
                    assert!(
                        !overlaps,
                        "{} f{f}: partition ({wmin:?}..{wmax:?}) enters shaft/apron",
                        spec.slug
                    );
                }

                for pl in &plan.placements {
                    let (mut pmin, mut pmax) = pl.world_aabb();
                    pmin[0] += ox;
                    pmax[0] += ox;
                    pmin[2] += oz;
                    pmax[2] += oz;
                    let overlaps = pmin[0] < blocked_max[0] - EPS
                        && pmax[0] > blocked_min[0] + EPS
                        && pmin[1] < blocked_max[1] - EPS
                        && pmax[1] > blocked_min[1] + EPS
                        && pmin[2] < blocked_max[2] - EPS
                        && pmax[2] > blocked_min[2] + EPS;
                    assert!(
                        !overlaps,
                        "{} f{f}: placement {:?} ({pmin:?}..{pmax:?}) enters shaft/apron",
                        spec.slug, pl.asset
                    );
                }
            }
        }
    }

    #[test]
    fn cutouts_exclusions_call_panel_and_floor_labels_match_contract() {
        let spec = business_building_spec(BusinessBuildingStyle::MegaBlockArtDeco);
        let floors = spec.floor_count();
        let c0 = elevator_cutout_exclusion_in_tier_space(&spec, 0);
        let ct = elevator_cutout_exclusion_in_tier_space(&spec, floors - 1);
        assert_eq!(c0.min[1], 0.0);
        assert!((c0.max[1] - spec.tier_for_floor(0).unwrap().clear_height_m).abs() < 1e-4);
        assert_eq!(ct.min[1], 0.0);
        assert!((ct.max[1] - 1.0).abs() < 1e-4);

        let ex = elevator_exclusion_box_in_tier_space(&spec, 0);
        let (x0, x1, z0, z1) = spec.elevator_core.bounds_xz();
        assert!((ex.min[0] - (x0 - ELEVATOR_EXCLUSION_SIDE_PAD_M)).abs() < 1e-4);
        assert!((ex.max[0] - (x1 + ELEVATOR_EXCLUSION_SIDE_PAD_M)).abs() < 1e-4);
        assert!((ex.min[2] - (z0 - ELEVATOR_EXCLUSION_SIDE_PAD_M)).abs() < 1e-4);
        assert!((ex.max[2] - (z1 + ELEVATOR_ENTRY_APRON_M)).abs() < 1e-4);

        let call = elevator_call_panel_local_pos(&spec.elevator_core, 5.2);
        assert!((call[0] - (x1 - 0.16)).abs() < 1e-4);
        assert!((call[1] - (5.2 + 1.15)).abs() < 1e-4);
        assert!((call[2] - (z1 + 0.06)).abs() < 1e-4);

        assert_eq!(floor_display_label(BusinessBuildingStyle::UrbanMidriseCream, 0, 4), "Bank Hall");
        assert_eq!(floor_display_label(BusinessBuildingStyle::UrbanMidriseCream, 1, 4), "Office");
        assert_eq!(floor_display_label(BusinessBuildingStyle::UrbanMidriseCream, 3, 4), "Executive");
        assert_eq!(floor_display_label(BusinessBuildingStyle::MegaBlockArtDeco, 0, 8), "Lobby");
        assert_eq!(floor_display_label(BusinessBuildingStyle::MegaBlockArtDeco, 7, 8), "Penthouse");
    }
}
