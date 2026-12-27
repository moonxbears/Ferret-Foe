//! Pure-Rust hollow multi-floor exterior mesh and `ShellCollision` box builders for all 6
//! canonical business buildings and parameterized `SKYLINE_SPIRES`.
//!
//! Architecture & invariants:
//! - Godot-free pure Rust: unit-tested directly under `cargo test` for CW winding, AABB bounds,
//!   hollow cavity clearance, doorway/`-X` vent preservation, and triangle budgets.
//! - Separated surfaces: opaque matte-clay architectural shell (`BusinessShellBuffers::opaque`,
//!   rendered with `VertexColorLit`) and translucent glazing (`BusinessShellBuffers::glass`,
//!   rendered with a translucent glass material).
//! - Hollow on every floor: perimeter walls are punched with real recessed window openings on
//!   upper floors so players inside can see out; NO interior floor/ceiling slab spans the interior
//!   shaft between consecutive tiers (interior floor scenes own slabs with stairwell cutouts).
//! - Single collision source of truth: [`build_building_shell_colliders`] emits hollow per-tier
//!   perimeter wall boxes, Floor 0 plinth/ramp with `+Z` doorway and `-X` vent openings,
//!   non-overlapping setback terrace decks/parapets, and the final solid roof cap (NO `UpperSolid`).
//! - Winding follows Godot CW viewed from outside: `dot((p1 - p0) x (p2 - p0), outward_n) < 0`.

use crate::world::buildings::{
    BusinessBuildingStyle, BuildingColliderBox, BusinessShellBuffers, FloorTierSpec,
    MultiFloorBuildingSpec,
};
use crate::world::mesh_batch::MeshBuffer;
use std::f32::consts::{FRAC_PI_2, TAU};

/// Ground-floor slab thickness matching `mesh_cache::SHELL_FLOOR_CAP_THICK_M` (meters).
const FLOOR_CAP_THICK_M: f32 = 0.12;
/// Front entry ramp collider box thickness (meters).
const RAMP_COLLIDER_THICK_M: f32 = 0.25;
/// Extra ramp width added beyond `door_w_m` for flanking stone cheek curbs (meters).
pub(crate) const RAMP_WIDTH_EXTRA_M: f32 = 0.40;
/// Stone cheek curb width on each outer edge of a dressed entry ramp (meters).
const RAMP_CURB_WIDTH_M: f32 = 0.16;
/// Height of sloped stone cheek curbs proud of the ramp walking deck (meters).
const RAMP_CURB_PROUD_M: f32 = 0.10;
/// Horizontal water-table stone belt molding height (meters).
const WATER_TABLE_BELT_HEIGHT_M: f32 = 0.12;
/// Outward projection of the water-table belt beyond plinth wall faces (meters).
const WATER_TABLE_BELT_OUT_M: f32 = 0.06;
/// Slight inward embed of the water-table belt into plinth faces to prevent seam gaps (meters).
const WATER_TABLE_BELT_IN_M: f32 = 0.02;
/// Vertical center offset of the water-table belt relative to `floor_y_m` (meters).
const WATER_TABLE_BELT_Y_OFFSET_M: f32 = -0.14;
/// Exterior roof/terrace parapet wall height (meters).
const PARAPET_HEIGHT_M: f32 = 0.62;
/// Exterior roof/terrace parapet wall thickness (meters).
const PARAPET_THICK_M: f32 = 0.22;
/// Glass terrace guardrail height (meters).
const GLASS_RAIL_HEIGHT_M: f32 = 1.02;
/// Minimum strip width before emitting a setback terrace/parapet panel (meters).
const MIN_SETBACK_STRIP_M: f32 = 0.14;
/// Curved glass corner arc tessellation count for `MegaBlockGlass`.
const CURVE_ARC_SEGS: usize = 8;
/// High-contrast mint-steel ferret vent header affordance color (RGBA).
const VENT_TRIM_RGBA: [f32; 4] = [0.36, 0.72, 0.76, 1.0];

// Shared matte-clay palette accents harmonized with Frizzy Foe's toy-box world.
const CONCRETE_FOUNDATION: [f32; 4] = [0.66, 0.64, 0.60, 1.0];
const CONCRETE_STEPS: [f32; 4] = [0.76, 0.74, 0.69, 1.0];
const LOBBY_FLOOR_STONE: [f32; 4] = [0.84, 0.81, 0.75, 1.0];
const WALNUT_DARK: [f32; 4] = [0.34, 0.23, 0.16, 1.0];
const BRONZE_DARK: [f32; 4] = [0.27, 0.24, 0.21, 1.0];
const CHARCOAL_FRAME: [f32; 4] = [0.25, 0.28, 0.32, 1.0];
const ROOF_GRAVEL: [f32; 4] = [0.55, 0.53, 0.51, 1.0];
const GLASS_BLUE: [f32; 4] = [0.13, 0.28, 0.42, 0.46];
const GLASS_TEAL: [f32; 4] = [0.10, 0.27, 0.39, 0.48];
const GLASS_CUPOLA: [f32; 4] = [0.14, 0.33, 0.50, 0.48];
const GLASS_RAIL: [f32; 4] = [0.34, 0.58, 0.72, 0.32];
const LAMP_WARM: [f32; 4] = [0.99, 0.90, 0.56, 1.0];

// Style 1: UrbanMidriseBrick (Ref Top-Right)
const BRICK_BODY: [f32; 4] = [0.66, 0.30, 0.20, 1.0];
const BRICK_DARK: [f32; 4] = [0.53, 0.23, 0.15, 1.0];
const BRICK_LIMESTONE: [f32; 4] = [0.80, 0.74, 0.62, 1.0];
const BRICK_LIMESTONE_BAND: [f32; 4] = [0.69, 0.63, 0.52, 1.0];

// Style 2: UrbanMidriseEco (Ref Bottom-Left)
const ECO_SAGE: [f32; 4] = [0.42, 0.64, 0.49, 1.0];
const ECO_SAGE_LIGHT: [f32; 4] = [0.50, 0.70, 0.55, 1.0];
const ECO_CREAM: [f32; 4] = [0.84, 0.81, 0.75, 1.0];
const ECO_TERRACE_DECK: [f32; 4] = [0.71, 0.69, 0.63, 1.0];

// Style 3: UrbanMidriseCream (Ref Bottom-Middle)
const NEOCLASS_STONE: [f32; 4] = [0.78, 0.67, 0.47, 1.0];
const NEOCLASS_TRIM: [f32; 4] = [0.86, 0.79, 0.63, 1.0];
const NEOCLASS_ACCENT: [f32; 4] = [0.64, 0.53, 0.35, 1.0];

// Style 4: MegaBlockArtDeco (Ref Top-Left)
const DECO_CREAM: [f32; 4] = [0.83, 0.75, 0.57, 1.0];
const DECO_SAND: [f32; 4] = [0.70, 0.59, 0.40, 1.0];
const DECO_TRIM: [f32; 4] = [0.56, 0.45, 0.29, 1.0];

// Style 5: MegaBlockGlass (Ref Top-Middle)
const GLASS_TOWER_WHITE: [f32; 4] = [0.86, 0.85, 0.81, 1.0];
const GLASS_TOWER_MULLION: [f32; 4] = [0.31, 0.39, 0.47, 1.0];
const GLASS_TOWER_SILVER: [f32; 4] = [0.68, 0.73, 0.78, 1.0];

// Style 6: MegaBlockSlate (Ref Bottom-Right)
const SLATE_BODY: [f32; 4] = [0.30, 0.42, 0.53, 1.0];
const SLATE_FRAME: [f32; 4] = [0.20, 0.27, 0.35, 1.0];
const SLATE_CORAL: [f32; 4] = [0.79, 0.45, 0.32, 1.0];
const SLATE_TAN_BASE: [f32; 4] = [0.76, 0.69, 0.57, 1.0];
const HELIPAD_DECK: [f32; 4] = [0.43, 0.45, 0.49, 1.0];
const HELIPAD_MARK: [f32; 4] = [0.90, 0.87, 0.79, 1.0];

/// Standalone exterior object asset kind separated out of business building & skyline spire shells.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ExteriorAccessoryKind {
    PottedMiniTree,
    PottedShrub,
    CafeBistroTable,
    AwningStripedTan,
    AwningStripedCoralFront,
    AwningStripedCoralSide,
    WallSconceGlobe,
    RooftopHvacUnit,
    RooftopHvacUnitSmall,
    RooftopWaterTower,
    RooftopAntenna,
    RooftopAntennaShort,
}

/// Exact building-local transform of one separated exterior accessory relative to its building origin.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExteriorAccessoryPlacement {
    pub kind: ExteriorAccessoryKind,
    pub pos_m: [f32; 3],
    pub yaw_rad: f32,
    pub scale: f32,
}

/// Returns every non-architectural exterior object (sidewalk/terrace trees & shrubs, outdoor patio
/// tables, striped awnings, entry wall sconces, rooftop HVAC units, rooftop water towers, and
/// rooftop antennas) belonging around `spec`, at exact building-local positions, yaws, and scales.
///
/// Every collidable (`StaticBody3D`) accessory keeps strict unit scale (`1.0`) for Jolt stability;
/// distinct HVAC and antenna sizes use dedicated variants (`RooftopHvacUnitSmall`,
/// `RooftopAntennaShort`). Wall-mounted sconces and awnings use wall-mount centerline datums.
pub fn exterior_accessories_for_spec(
    spec: &MultiFloorBuildingSpec,
) -> Vec<ExteriorAccessoryPlacement> {
    let mut out = Vec::new();
    let hw = spec.base_width_m * 0.5;
    let hd = spec.base_depth_m * 0.5;
    let fy = spec.base_floor_y_m;
    let push = |out: &mut Vec<ExteriorAccessoryPlacement>,
                kind: ExteriorAccessoryKind,
                pos_m: [f32; 3],
                yaw_rad: f32,
                scale: f32| {
        out.push(ExteriorAccessoryPlacement {
            kind,
            pos_m,
            yaw_rad,
            scale,
        });
    };

    match spec.style {
        BusinessBuildingStyle::UrbanMidriseBrick => {
            for sx in [-1.0_f32, 1.0] {
                push(
                    &mut out,
                    ExteriorAccessoryKind::WallSconceGlobe,
                    [sx * (spec.door_w_m * 0.5 + 0.48), fy + 2.15, hd + 0.02],
                    0.0,
                    1.0,
                );
                push(
                    &mut out,
                    ExteriorAccessoryKind::PottedMiniTree,
                    [sx * (hw + 0.95), 0.0, hd + 0.65],
                    0.0,
                    1.0,
                );
            }
            for az in [-2.10_f32, 2.10] {
                push(
                    &mut out,
                    ExteriorAccessoryKind::AwningStripedTan,
                    [hw + 0.04, fy + 3.10, az],
                    FRAC_PI_2,
                    1.0,
                );
            }
            let roof_y = spec.roof_top_y_m;
            push(
                &mut out,
                ExteriorAccessoryKind::RooftopHvacUnit,
                [-2.8, roof_y, 1.6],
                0.0,
                1.0,
            );
            push(
                &mut out,
                ExteriorAccessoryKind::RooftopHvacUnitSmall,
                [-2.6, roof_y, -1.6],
                0.0,
                1.0,
            );
        }
        BusinessBuildingStyle::UrbanMidriseEco => {
            for sx in [-1.0_f32, 1.0] {
                push(
                    &mut out,
                    ExteriorAccessoryKind::PottedMiniTree,
                    [sx * (hw + 0.95), 0.0, hd + 0.55],
                    0.0,
                    1.0,
                );
                push(
                    &mut out,
                    ExteriorAccessoryKind::PottedShrub,
                    [sx * 4.3, 0.0, hd + 0.60],
                    0.0,
                    1.0,
                );
            }
            let mut y_cursor = fy + spec.tiers[0].floor_height_m;
            for idx in 1..spec.tiers.len() {
                let tier = &spec.tiers[idx];
                let prev = &spec.tiers[idx - 1];
                let (lx0, lx1, lz0, lz1) = prev.outer_bounds_xz();
                let (ux0, ux1, _, uz1) = tier.outer_bounds_xz();
                if ux0 - lx0 > 0.65 {
                    push(
                        &mut out,
                        ExteriorAccessoryKind::PottedMiniTree,
                        [lx0 + 0.45, y_cursor, lz1 - 1.2],
                        0.0,
                        1.0,
                    );
                    push(
                        &mut out,
                        ExteriorAccessoryKind::PottedShrub,
                        [lx0 + 0.45, y_cursor, lz0 + 1.4],
                        0.0,
                        1.0,
                    );
                }
                if lx1 - ux1 > 0.65 {
                    push(
                        &mut out,
                        ExteriorAccessoryKind::PottedMiniTree,
                        [lx1 - 0.45, y_cursor, lz1 - 1.4],
                        0.0,
                        1.0,
                    );
                    push(
                        &mut out,
                        ExteriorAccessoryKind::PottedShrub,
                        [lx1 - 0.45, y_cursor, lz1 - 3.0],
                        0.0,
                        1.0,
                    );
                }
                if lz1 - uz1 > 0.35 {
                    push(
                        &mut out,
                        ExteriorAccessoryKind::PottedShrub,
                        [(ux0 + ux1) * 0.5, y_cursor, lz1 - 0.35],
                        0.0,
                        1.0,
                    );
                }
                y_cursor += tier.floor_count as f32 * tier.floor_height_m;
            }
            let top = spec.tiers.last().unwrap_or(&spec.tiers[0]);
            push(
                &mut out,
                ExteriorAccessoryKind::RooftopHvacUnitSmall,
                [top.offset_x_m + 2.6, y_cursor, top.offset_z_m + 1.2],
                0.0,
                1.0,
            );
            push(
                &mut out,
                ExteriorAccessoryKind::PottedShrub,
                [top.offset_x_m + 3.8, y_cursor, top.offset_z_m - 2.6],
                0.0,
                1.0,
            );
        }
        BusinessBuildingStyle::UrbanMidriseCream => {
            for sx in [-1.0_f32, 1.0] {
                push(
                    &mut out,
                    ExteriorAccessoryKind::PottedShrub,
                    [sx * (spec.door_w_m * 0.5 + 3.25), 0.0, hd + 0.95],
                    0.0,
                    1.0,
                );
                push(
                    &mut out,
                    ExteriorAccessoryKind::PottedMiniTree,
                    [sx * (hw + 0.95), 0.0, hd + 0.45],
                    0.0,
                    1.0,
                );
            }
        }
        BusinessBuildingStyle::MegaBlockArtDeco => {
            for sx in [-1.0_f32, 1.0] {
                push(
                    &mut out,
                    ExteriorAccessoryKind::PottedShrub,
                    [sx * (spec.door_w_m * 0.5 + 1.65), 0.0, hd + 0.85],
                    0.0,
                    1.0,
                );
            }
            let mut y_cursor = fy + spec.tiers[0].floor_height_m;
            for tier in spec.tiers.iter().skip(1) {
                y_cursor += tier.floor_count as f32 * tier.floor_height_m;
            }
            let top = spec.tiers.last().unwrap_or(&spec.tiers[0]);
            push(
                &mut out,
                ExteriorAccessoryKind::RooftopWaterTower,
                [top.offset_x_m, y_cursor, top.offset_z_m],
                0.0,
                1.0,
            );
        }
        BusinessBuildingStyle::MegaBlockGlass => {
            for sx in [-1.0_f32, 1.0] {
                push(
                    &mut out,
                    ExteriorAccessoryKind::PottedMiniTree,
                    [sx * (hw + 1.20), 0.0, hd - 0.50],
                    0.0,
                    1.0,
                );
            }
            push(
                &mut out,
                ExteriorAccessoryKind::PottedShrub,
                [hw - 0.8, 0.0, hd + 0.85],
                0.0,
                1.0,
            );
            let mut y_cursor = fy + spec.tiers[0].floor_height_m;
            for idx in 1..spec.tiers.len() {
                let tier = &spec.tiers[idx];
                let prev = &spec.tiers[idx - 1];
                if idx > 1 {
                    let (lx0, lx1, lz0, lz1) = prev.outer_bounds_xz();
                    let (_ux0, ux1, _uz0, uz1) = tier.outer_bounds_xz();
                    if lx1 - ux1 > 1.0 {
                        for z_off in [-4.5_f32, -2.5, -0.5, 1.5, 3.5] {
                            push(
                                &mut out,
                                ExteriorAccessoryKind::PottedShrub,
                                [lx1 - 1.35, y_cursor, (lz0 + lz1) * 0.5 + z_off],
                                0.0,
                                1.0,
                            );
                        }
                    }
                    if lz1 - uz1 > 1.0 {
                        push(
                            &mut out,
                            ExteriorAccessoryKind::PottedMiniTree,
                            [lx1 - 2.6, y_cursor, lz1 - 1.6],
                            0.0,
                            1.0,
                        );
                        push(
                            &mut out,
                            ExteriorAccessoryKind::PottedShrub,
                            [lx1 - 4.4, y_cursor, lz1 - 1.2],
                            0.0,
                            1.0,
                        );
                        push(
                            &mut out,
                            ExteriorAccessoryKind::PottedShrub,
                            [(lx0 + lx1) * 0.5, y_cursor, lz1 - 1.1],
                            0.0,
                            1.0,
                        );
                    }
                }
                y_cursor += tier.floor_count as f32 * tier.floor_height_m;
            }
        }
        BusinessBuildingStyle::MegaBlockSlate => {
            push(
                &mut out,
                ExteriorAccessoryKind::AwningStripedCoralFront,
                [0.0, fy + spec.door_h_m + 0.45, hd + 0.04],
                0.0,
                1.0,
            );
            push(
                &mut out,
                ExteriorAccessoryKind::AwningStripedCoralSide,
                [hw + 0.04, fy + 3.25, 0.0],
                FRAC_PI_2,
                1.0,
            );
            for tz in [-2.6_f32, 0.0, 2.6] {
                push(
                    &mut out,
                    ExteriorAccessoryKind::CafeBistroTable,
                    [hw + 1.35, 0.0, tz],
                    0.0,
                    1.0,
                );
            }
            for sx in [-1.0_f32, 1.0] {
                push(
                    &mut out,
                    ExteriorAccessoryKind::PottedMiniTree,
                    [sx * (hw + 1.05), 0.0, hd + 0.65],
                    0.0,
                    1.0,
                );
            }
            let mut y_cursor = fy + spec.tiers[0].floor_height_m;
            for idx in 1..spec.tiers.len() {
                let tier = &spec.tiers[idx];
                let prev = &spec.tiers[idx - 1];
                if idx > 1 {
                    let (lx0, lx1, _lz0, lz1) = prev.outer_bounds_xz();
                    let (ux0, ux1, _uz0, _uz1) = tier.outer_bounds_xz();
                    if ux0 - lx0 > 1.4 {
                        push(
                            &mut out,
                            ExteriorAccessoryKind::PottedMiniTree,
                            [lx0 + 1.3, y_cursor, lz1 - 2.0],
                            0.0,
                            1.0,
                        );
                        push(
                            &mut out,
                            ExteriorAccessoryKind::PottedShrub,
                            [lx0 + 1.3, y_cursor, lz1 - 4.4],
                            0.0,
                            1.0,
                        );
                        push(
                            &mut out,
                            ExteriorAccessoryKind::PottedShrub,
                            [lx0 + 1.3, y_cursor, 0.0],
                            0.0,
                            1.0,
                        );
                    }
                    if lx1 - ux1 > 1.4 {
                        push(
                            &mut out,
                            ExteriorAccessoryKind::PottedMiniTree,
                            [lx1 - 1.3, y_cursor, lz1 - 2.0],
                            0.0,
                            1.0,
                        );
                        push(
                            &mut out,
                            ExteriorAccessoryKind::PottedShrub,
                            [lx1 - 1.3, y_cursor, lz1 - 4.4],
                            0.0,
                            1.0,
                        );
                        push(
                            &mut out,
                            ExteriorAccessoryKind::PottedShrub,
                            [lx1 - 1.3, y_cursor, 0.0],
                            0.0,
                            1.0,
                        );
                    }
                }
                y_cursor += tier.floor_count as f32 * tier.floor_height_m;
            }
            let top = spec.tiers.last().unwrap_or(&spec.tiers[0]);
            let hx = top.offset_x_m;
            let ph_z = top.offset_z_m - top.depth_m * 0.26;
            let ant_scale = if spec.is_skyline_spire { 1.5 } else { 1.0 };
            push(
                &mut out,
                ExteriorAccessoryKind::RooftopAntenna,
                [hx - 2.6, y_cursor + 2.48, ph_z],
                0.0,
                ant_scale,
            );
            push(
                &mut out,
                ExteriorAccessoryKind::RooftopAntennaShort,
                [hx - 1.2, y_cursor + 2.48, ph_z],
                0.0,
                ant_scale,
            );
        }
    }

    out
}

/// Builds the opaque + translucent glass exterior `MeshBuffer`s for any canonical building spec.
pub fn build_business_shell_buffers(spec: &MultiFloorBuildingSpec) -> BusinessShellBuffers {
    match spec.style {
        BusinessBuildingStyle::UrbanMidriseBrick => build_urban_midrise_brick(spec),
        BusinessBuildingStyle::UrbanMidriseEco => build_urban_midrise_eco(spec),
        BusinessBuildingStyle::UrbanMidriseCream => build_urban_midrise_cream(spec),
        BusinessBuildingStyle::MegaBlockArtDeco => build_mega_block_art_deco(spec),
        BusinessBuildingStyle::MegaBlockGlass => build_mega_block_glass(spec),
        BusinessBuildingStyle::MegaBlockSlate => build_mega_block_slate(spec),
    }
}

/// Returns canonical hollow `ShellCollision` boxes matching `build_business_shell_buffers(spec)`.
///
/// Guarantees:
/// - Solid `PlinthFloor` and sloped `EntryRamp` on Floor 0.
/// - Split `+Z` wall around `door_w_m × door_h_m` and split `-X` wall around `vent_w_m × vent_h_m`.
/// - Hollow perimeter walls for every upper tier (ZERO `UpperSolid` blocks!).
/// - Non-overlapping setback terrace floor panels and low parapet guards on tier transitions.
/// - Solid final `RoofCap` strictly above the top floor's clear height.
pub fn build_building_shell_colliders(spec: &MultiFloorBuildingSpec) -> Vec<BuildingColliderBox> {
    let mut boxes = Vec::new();
    let Some(ground) = spec.tiers.first() else {
        return boxes;
    };

    let hw0 = spec.base_width_m * 0.5;
    let hd0 = spec.base_depth_m * 0.5;
    let t0 = ground.wall_thick_m;
    let fy = spec.base_floor_y_m;
    let h0 = ground.clear_height_m;
    let cy0 = fy + h0 * 0.5;
    let inner_d0 = spec.base_depth_m - 2.0 * t0;

    // 1. Foundation plinth & ground floor walkable slab (top flush at base_floor_y_m).
    let plinth_h = fy - spec.foundation_bottom_y_m;
    push_cbox(
        &mut boxes,
        "PlinthFloor",
        [0.0, spec.foundation_bottom_y_m + plinth_h * 0.5, 0.0],
        [spec.base_width_m, plinth_h, spec.base_depth_m],
        [0.0; 3],
    );

    // 2. Gently sloped front entry ramp outside the +Z doorway.
    let rise = fy - spec.ramp_bottom_y_m;
    let run = spec.ramp_depth_m;
    let ramp_len = rise.hypot(run);
    let pitch = rise.atan2(run);
    let (sin_p, cos_p) = pitch.sin_cos();
    push_cbox(
        &mut boxes,
        "EntryRamp",
        [
            0.0,
            (fy + spec.ramp_bottom_y_m) * 0.5 - 0.5 * RAMP_COLLIDER_THICK_M * cos_p,
            hd0 + run * 0.5 - 0.5 * RAMP_COLLIDER_THICK_M * sin_p,
        ],
        [spec.door_w_m + 0.40, RAMP_COLLIDER_THICK_M, ramp_len],
        [pitch, 0.0, 0.0],
    );

    // 3. Floor 0 perimeter walls preserving +Z doorway and -X ferret crawl vent.
    push_cbox(
        &mut boxes,
        "F0_BackWall",
        [0.0, cy0, -hd0 + t0 * 0.5],
        [spec.base_width_m, h0, t0],
        [0.0; 3],
    );
    push_cbox(
        &mut boxes,
        "F0_RightWall",
        [hw0 - t0 * 0.5, cy0, 0.0],
        [t0, h0, inner_d0],
        [0.0; 3],
    );

    let side_w = (spec.base_width_m - spec.door_w_m) * 0.5;
    let side_cx = (spec.door_w_m + side_w) * 0.5;
    push_cbox(
        &mut boxes,
        "F0_FrontWallLeft",
        [-side_cx, cy0, hd0 - t0 * 0.5],
        [side_w, h0, t0],
        [0.0; 3],
    );
    push_cbox(
        &mut boxes,
        "F0_FrontWallRight",
        [side_cx, cy0, hd0 - t0 * 0.5],
        [side_w, h0, t0],
        [0.0; 3],
    );
    let door_lintel_h = h0 - spec.door_h_m;
    if door_lintel_h > 0.02 {
        push_cbox(
            &mut boxes,
            "F0_FrontLintel",
            [0.0, fy + spec.door_h_m + door_lintel_h * 0.5, hd0 - t0 * 0.5],
            [spec.door_w_m, door_lintel_h, t0],
            [0.0; 3],
        );
    }

    let lw_seg = (inner_d0 - spec.vent_w_m) * 0.5;
    let lw_cz = (spec.vent_w_m + lw_seg) * 0.5;
    push_cbox(
        &mut boxes,
        "F0_LeftWallFront",
        [-hw0 + t0 * 0.5, cy0, lw_cz],
        [t0, h0, lw_seg],
        [0.0; 3],
    );
    push_cbox(
        &mut boxes,
        "F0_LeftWallBack",
        [-hw0 + t0 * 0.5, cy0, -lw_cz],
        [t0, h0, lw_seg],
        [0.0; 3],
    );
    let vent_lintel_h = h0 - spec.vent_h_m;
    if vent_lintel_h > 0.02 {
        push_cbox(
            &mut boxes,
            "F0_LeftVentLintel",
            [-hw0 + t0 * 0.5, fy + spec.vent_h_m + vent_lintel_h * 0.5, 0.0],
            [t0, vent_lintel_h, spec.vent_w_m],
            [0.0; 3],
        );
    }

    // 4. Upper tiers: hollow perimeter wall shells + non-overlapping setback terrace decks.
    let mut y_cursor = fy + ground.floor_count as f32 * ground.floor_height_m;
    for (idx, tier) in spec.tiers.iter().enumerate() {
        let prev = if idx > 0 { Some(&spec.tiers[idx - 1]) } else { None };
        let tier_y_bot = if idx == 0 {
            fy + ground.floor_height_m
        } else {
            y_cursor
        };
        let tier_h = if idx == 0 {
            (tier.floor_count.saturating_sub(1)) as f32 * tier.floor_height_m
        } else {
            tier.floor_count as f32 * tier.floor_height_m
        };

        if let Some(p) = prev {
            // Terrace deck covers lower outer minus upper outer (strictly outside upper interior!).
            append_setback_colliders(
                &mut boxes,
                &format!("Setback_T{}", idx),
                p.outer_bounds_xz(),
                tier.outer_bounds_xz(),
                tier_y_bot - tier.slab_thick_m,
                tier.slab_thick_m,
            );
        }

        if tier_h > 0.05 {
            let t = tier.wall_thick_m;
            let hw = tier.width_m * 0.5;
            let hd = tier.depth_m * 0.5;
            let ox = tier.offset_x_m;
            let oz = tier.offset_z_m;
            let inner_d = tier.inner_depth_m();
            let cy = tier_y_bot + tier_h * 0.5;
            let pfx = format!("T{idx}");
            push_cbox(&mut boxes, &format!("{pfx}_BackWall"), [ox, cy, oz - hd + t * 0.5], [tier.width_m, tier_h, t], [0.0; 3]);
            push_cbox(&mut boxes, &format!("{pfx}_FrontWall"), [ox, cy, oz + hd - t * 0.5], [tier.width_m, tier_h, t], [0.0; 3]);
            push_cbox(&mut boxes, &format!("{pfx}_LeftWall"), [ox - hw + t * 0.5, cy, oz], [t, tier_h, inner_d], [0.0; 3]);
            push_cbox(&mut boxes, &format!("{pfx}_RightWall"), [ox + hw - t * 0.5, cy, oz], [t, tier_h, inner_d], [0.0; 3]);
        }

        if idx > 0 {
            y_cursor += tier_h;
        }
    }

    // 5. Final solid roof cap + perimeter parapet walls above top tier.
    if let Some(top) = spec.tiers.last() {
        let roof_slab_h = top.slab_thick_m;
        let roof_cy = y_cursor - roof_slab_h * 0.5;
        push_cbox(
            &mut boxes,
            "RoofCap",
            [top.offset_x_m, roof_cy, top.offset_z_m],
            [top.width_m, roof_slab_h, top.depth_m],
            [0.0; 3],
        );
        let par_y = y_cursor + PARAPET_HEIGHT_M * 0.5;
        let hw = top.width_m * 0.5;
        let hd = top.depth_m * 0.5;
        let ox = top.offset_x_m;
        let oz = top.offset_z_m;
        let inner_d = (top.depth_m - 2.0 * PARAPET_THICK_M).max(0.2);
        push_cbox(&mut boxes, "RoofParapetBack", [ox, par_y, oz - hd + PARAPET_THICK_M * 0.5], [top.width_m, PARAPET_HEIGHT_M, PARAPET_THICK_M], [0.0; 3]);
        push_cbox(&mut boxes, "RoofParapetFront", [ox, par_y, oz + hd - PARAPET_THICK_M * 0.5], [top.width_m, PARAPET_HEIGHT_M, PARAPET_THICK_M], [0.0; 3]);
        push_cbox(&mut boxes, "RoofParapetLeft", [ox - hw + PARAPET_THICK_M * 0.5, par_y, oz], [PARAPET_THICK_M, PARAPET_HEIGHT_M, inner_d], [0.0; 3]);
        push_cbox(&mut boxes, "RoofParapetRight", [ox + hw - PARAPET_THICK_M * 0.5, par_y, oz], [PARAPET_THICK_M, PARAPET_HEIGHT_M, inner_d], [0.0; 3]);
    }

    boxes
}

#[inline]
fn push_cbox(
    out: &mut Vec<BuildingColliderBox>,
    name: &str,
    center_m: [f32; 3],
    size_m: [f32; 3],
    rot_yxz_rad: [f32; 3],
) {
    if size_m[0] <= 1e-4 || size_m[1] <= 1e-4 || size_m[2] <= 1e-4 {
        return;
    }
    out.push(BuildingColliderBox {
        name: name.to_owned(),
        center_m,
        size_m,
        rot_yxz_rad,
    });
}

/// Emits up to 4 non-overlapping rectangular strips covering `outer \ inner` in XZ.
fn diff_rect_strips(
    outer: (f32, f32, f32, f32),
    inner: (f32, f32, f32, f32),
) -> Vec<(f32, f32, f32, f32)> {
    let (ox0, ox1, oz0, oz1) = outer;
    let ix0 = inner.0.clamp(ox0, ox1);
    let ix1 = inner.1.clamp(ox0, ox1);
    let iz0 = inner.2.clamp(oz0, oz1);
    let iz1 = inner.3.clamp(oz0, oz1);
    let mut strips = Vec::with_capacity(4);
    if ix0 - ox0 > MIN_SETBACK_STRIP_M {
        strips.push((ox0, ix0, oz0, oz1));
    }
    if ox1 - ix1 > MIN_SETBACK_STRIP_M {
        strips.push((ix1, ox1, oz0, oz1));
    }
    if iz0 - oz0 > MIN_SETBACK_STRIP_M {
        strips.push((ix0, ix1, oz0, iz0));
    }
    if oz1 - iz1 > MIN_SETBACK_STRIP_M {
        strips.push((ix0, ix1, iz1, oz1));
    }
    strips
}

fn append_setback_colliders(
    boxes: &mut Vec<BuildingColliderBox>,
    prefix: &str,
    lower_outer: (f32, f32, f32, f32),
    upper_outer: (f32, f32, f32, f32),
    y_bot: f32,
    slab_thick_m: f32,
) {
    let strips = diff_rect_strips(lower_outer, upper_outer);
    for (si, (x0, x1, z0, z1)) in strips.into_iter().enumerate() {
        let sx = x1 - x0;
        let sz = z1 - z0;
        let cx = (x0 + x1) * 0.5;
        let cz = (z0 + z1) * 0.5;
        push_cbox(
            boxes,
            &format!("{prefix}_Deck_{si}"),
            [cx, y_bot + slab_thick_m * 0.5, cz],
            [sx, slab_thick_m, sz],
            [0.0; 3],
        );
    }
    // Emit thin guard parapets along the exposed outer perimeter edges of lower_outer.
    let (ox0, ox1, oz0, oz1) = lower_outer;
    let py = y_bot + slab_thick_m + PARAPET_HEIGHT_M * 0.5;
    if upper_outer.0 - ox0 > MIN_SETBACK_STRIP_M {
        push_cbox(boxes, &format!("{prefix}_RailL"), [ox0 + PARAPET_THICK_M * 0.5, py, (oz0 + oz1) * 0.5], [PARAPET_THICK_M, PARAPET_HEIGHT_M, oz1 - oz0], [0.0; 3]);
    }
    if ox1 - upper_outer.1 > MIN_SETBACK_STRIP_M {
        push_cbox(boxes, &format!("{prefix}_RailR"), [ox1 - PARAPET_THICK_M * 0.5, py, (oz0 + oz1) * 0.5], [PARAPET_THICK_M, PARAPET_HEIGHT_M, oz1 - oz0], [0.0; 3]);
    }
    if upper_outer.2 - oz0 > MIN_SETBACK_STRIP_M {
        push_cbox(boxes, &format!("{prefix}_RailB"), [(ox0 + ox1) * 0.5, py, oz0 + PARAPET_THICK_M * 0.5], [ox1 - ox0, PARAPET_HEIGHT_M, PARAPET_THICK_M], [0.0; 3]);
    }
    if oz1 - upper_outer.3 > MIN_SETBACK_STRIP_M {
        push_cbox(boxes, &format!("{prefix}_RailF"), [(ox0 + ox1) * 0.5, py, oz1 - PARAPET_THICK_M * 0.5], [ox1 - ox0, PARAPET_HEIGHT_M, PARAPET_THICK_M], [0.0; 3]);
    }
}

/// Pushes a CW-wound quad `(bl, tl, tr, br)` verified against `outward_hint`.
fn push_oriented_quad_colored(
    b: &mut MeshBuffer,
    bl: [f32; 3],
    tl: [f32; 3],
    tr: [f32; 3],
    br: [f32; 3],
    outward_hint: [f32; 3],
    color: [f32; 4],
) {
    b.push_prism_triangle(bl, tl, tr, outward_hint, color);
    b.push_prism_triangle(bl, tr, br, outward_hint, color);
}

/// Number of alternating stone tread bands subdivided along a dressed entry ramp slope.
const RAMP_TREAD_COURSES: usize = 8;
/// Horizontal depth of the contrasting stone threshold sill strip flush at `y_top` (meters).
const RAMP_THRESHOLD_RUN_M: f32 = 0.16;

#[inline]
fn tint_rgb_keep_alpha(c: [f32; 4], mul: f32) -> [f32; 4] {
    [
        (c[0] * mul).clamp(0.0, 1.0),
        (c[1] * mul).clamp(0.0, 1.0),
        (c[2] * mul).clamp(0.0, 1.0),
        c[3],
    ]
}

/// Pushes a watertight sloped entry ramp wedge along `+Z` with a flush threshold sill, alternating
/// stone tread paver courses, masonry foundation skirts, and contrasting flanking stone cheek curbs
/// strictly outside `±door_w_m / 2`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn push_dressed_ramp_with_curbs(
    b: &mut MeshBuffer,
    door_w_m: f32,
    z_top: f32,
    z_bot: f32,
    y_top: f32,
    y_slope_bot: f32,
    y_skirt_bot: f32,
    deck_col: [f32; 4],
    skirt_col: [f32; 4],
    curb_col: [f32; 4],
) {
    let hw = (door_w_m + RAMP_WIDTH_EXTRA_M) * 0.5;
    let dz = z_bot - z_top;
    let dy = y_top - y_slope_bot;
    let inv_len = dz.hypot(dy).recip();
    let slope_n = [0.0, dz * inv_len, dy * inv_len];

    let tl = [-hw, y_top, z_top];
    let tr = [hw, y_top, z_top];
    let fl = [-hw, y_slope_bot, z_bot];
    let fr = [hw, y_slope_bot, z_bot];
    let b_tl = [-hw, y_skirt_bot, z_top];
    let b_tr = [hw, y_skirt_bot, z_top];
    let b_fl = [-hw, y_skirt_bot, z_bot];
    let b_fr = [hw, y_skirt_bot, z_bot];

    // Flush threshold sill + alternating dressed stone tread bands strictly on the ramp plane so
    // partially buried hillside ramps read unmistakably as walkable ramps rather than flat white walls.
    let sill_t = (RAMP_THRESHOLD_RUN_M / dz.max(0.01)).clamp(0.0, 0.20);
    let lerp_ramp_y = |t: f32| y_top - dy * t;
    let lerp_ramp_z = |t: f32| z_top + dz * t;
    if sill_t > 1e-4 {
        let z0 = z_top;
        let z1 = lerp_ramp_z(sill_t);
        let y0 = y_top;
        let y1 = lerp_ramp_y(sill_t);
        push_oriented_quad_colored(
            b,
            [-hw, y0, z0],
            [hw, y0, z0],
            [hw, y1, z1],
            [-hw, y1, z1],
            slope_n,
            tint_rgb_keep_alpha(skirt_col, 0.86),
        );
    }
    let course_a = tint_rgb_keep_alpha(deck_col, 0.86);
    let course_b = tint_rgb_keep_alpha(deck_col, 0.68);
    let span_t = 1.0 - sill_t;
    for i in 0..RAMP_TREAD_COURSES {
        let t0 = sill_t + span_t * (i as f32 / RAMP_TREAD_COURSES as f32);
        let t1 = sill_t + span_t * ((i + 1) as f32 / RAMP_TREAD_COURSES as f32);
        let z0 = lerp_ramp_z(t0);
        let z1 = lerp_ramp_z(t1);
        let y0 = lerp_ramp_y(t0);
        let y1 = lerp_ramp_y(t1);
        let col = if i % 2 == 0 { course_a } else { course_b };
        push_oriented_quad_colored(
            b,
            [-hw, y0, z0],
            [hw, y0, z0],
            [hw, y1, z1],
            [-hw, y1, z1],
            slope_n,
            col,
        );
    }

    // Darker masonry foundation skirts and front riser.
    push_oriented_quad_colored(b, b_fl, fl, fr, b_fr, [0.0, 0.0, 1.0], skirt_col);
    push_oriented_quad_colored(b, b_tl, tl, fl, b_fl, [-1.0, 0.0, 0.0], skirt_col);
    push_oriented_quad_colored(b, b_fr, fr, tr, b_tr, [1.0, 0.0, 0.0], skirt_col);

    // Contrasting flanking sloped stone cheek curbs (`0.16 m` wide, `0.10 m` proud) outside `±door_w_m/2`.
    let curb_top_col = tint_rgb_keep_alpha(curb_col, 0.76);
    let curb_side_col = tint_rgb_keep_alpha(curb_col, 0.66);
    let curb_inner = door_w_m * 0.5 + 0.04;
    let curb_outer = curb_inner + RAMP_CURB_WIDTH_M;
    for side in [-1.0_f32, 1.0] {
        let (xl, xr) = if side < 0.0 {
            (-curb_outer, -curb_inner)
        } else {
            (curb_inner, curb_outer)
        };
        let tl_top = [xl, y_top + RAMP_CURB_PROUD_M, z_top];
        let tr_top = [xr, y_top + RAMP_CURB_PROUD_M, z_top];
        let fl_top = [xl, y_slope_bot + RAMP_CURB_PROUD_M, z_bot];
        let fr_top = [xr, y_slope_bot + RAMP_CURB_PROUD_M, z_bot];
        let tl_bot = [xl, y_top, z_top];
        let tr_bot = [xr, y_top, z_top];
        let fl_bot = [xl, y_slope_bot, z_bot];
        let fr_bot = [xr, y_slope_bot, z_bot];

        push_oriented_quad_colored(b, tl_top, tr_top, fr_top, fl_top, slope_n, curb_top_col);
        push_oriented_quad_colored(b, fl_bot, fl_top, fr_top, fr_bot, [0.0, 0.0, 1.0], curb_side_col);
        push_oriented_quad_colored(b, tr_bot, tr_top, tl_top, tl_bot, [0.0, 0.0, -1.0], curb_side_col);
        push_oriented_quad_colored(b, tl_bot, tl_top, fl_top, fl_bot, [-1.0, 0.0, 0.0], curb_side_col);
        push_oriented_quad_colored(b, fr_bot, fr_top, tr_top, tr_bot, [1.0, 0.0, 0.0], curb_side_col);
        push_oriented_quad_colored(b, fl_bot, fr_bot, tr_bot, tl_bot, [0.0, -1.0, 0.0], curb_side_col);
    }
}

/// Pushes a crisp horizontal architectural water-table stone belt molding course (`0.12 m` tall,
/// protruding `0.06 m`) around `-Z`, `-X`, `+X`, and flanking `+Z` outside the front entry ramp.
#[allow(clippy::too_many_arguments)]
pub(crate) fn push_water_table_belt(
    b: &mut MeshBuffer,
    width_m: f32,
    depth_m: f32,
    floor_y_m: f32,
    ramp_half_w_m: f32,
    plinth_out_x_m: f32,
    plinth_out_back_z_m: f32,
    plinth_out_front_z_m: f32,
    color: [f32; 4],
) {
    let belt_y = floor_y_m + WATER_TABLE_BELT_Y_OFFSET_M;
    let belt_d = WATER_TABLE_BELT_OUT_M + WATER_TABLE_BELT_IN_M;
    let ox = width_m * 0.5 + plinth_out_x_m;
    let oz_back = -(depth_m * 0.5 + plinth_out_back_z_m);
    let oz_front = depth_m * 0.5 + plinth_out_front_z_m;
    let shift = (WATER_TABLE_BELT_OUT_M - WATER_TABLE_BELT_IN_M) * 0.5;

    // Back (-Z) full span covering rear corners.
    b.push_box_colored(
        [0.0, belt_y, oz_back - shift],
        [2.0 * (ox + WATER_TABLE_BELT_OUT_M), WATER_TABLE_BELT_HEIGHT_M, belt_d],
        [0.0; 3],
        color,
    );
    // Left (-X) and right (+X) spans strictly in front of back belt's inner face.
    let side_z0 = oz_back + WATER_TABLE_BELT_IN_M;
    let side_z1 = oz_front + WATER_TABLE_BELT_OUT_M;
    let side_len = side_z1 - side_z0;
    if side_len > 0.02 {
        let side_cz = (side_z0 + side_z1) * 0.5;
        b.push_box_colored([-(ox + shift), belt_y, side_cz], [belt_d, WATER_TABLE_BELT_HEIGHT_M, side_len], [0.0; 3], color);
        b.push_box_colored([ox + shift, belt_y, side_cz], [belt_d, WATER_TABLE_BELT_HEIGHT_M, side_len], [0.0; 3], color);
    }
    // Front (+Z) flanking strips strictly outside the entry ramp and inside side belts.
    let flank_w = (ox - WATER_TABLE_BELT_IN_M) - ramp_half_w_m;
    if flank_w > 0.02 {
        let flank_cx = ramp_half_w_m + flank_w * 0.5;
        let front_cz = oz_front + shift;
        b.push_box_colored([-flank_cx, belt_y, front_cz], [flank_w, WATER_TABLE_BELT_HEIGHT_M, belt_d], [0.0; 3], color);
        b.push_box_colored([flank_cx, belt_y, front_cz], [flank_w, WATER_TABLE_BELT_HEIGHT_M, belt_d], [0.0; 3], color);
    }
}

/// Pushes foundation plinth, Floor 0 slab, dressed front entry ramp with cheek curbs,
/// water-table stone belt molding, and cyan `-X` vent affordance bar.
fn push_base_plinth_and_ramp(
    b: &mut MeshBuffer,
    spec: &MultiFloorBuildingSpec,
    foundation_col: [f32; 4],
    floor_col: [f32; 4],
) {
    let fy = spec.base_floor_y_m;
    let hd = spec.base_depth_m * 0.5;
    let plinth_top = fy - FLOOR_CAP_THICK_M;
    let plinth_h = plinth_top - spec.foundation_bottom_y_m;
    // Keep +Z plinth face flush with z = +hd so the ledge never overlaps the front entry ramp wedge.
    b.push_box_colored(
        [0.0, spec.foundation_bottom_y_m + plinth_h * 0.5, -0.07],
        [spec.base_width_m + 0.28, plinth_h, spec.base_depth_m + 0.14],
        [0.0; 3],
        foundation_col,
    );
    b.push_box_colored(
        [0.0, fy - FLOOR_CAP_THICK_M * 0.5, 0.0],
        [spec.base_width_m, FLOOR_CAP_THICK_M, spec.base_depth_m],
        [0.0; 3],
        floor_col,
    );
    push_dressed_ramp_with_curbs(
        b,
        spec.door_w_m,
        hd,
        hd + spec.ramp_depth_m,
        fy,
        spec.ramp_bottom_y_m,
        spec.foundation_bottom_y_m,
        floor_col,
        foundation_col,
        CONCRETE_STEPS,
    );
    push_water_table_belt(
        b,
        spec.base_width_m,
        spec.base_depth_m,
        fy,
        (spec.door_w_m + RAMP_WIDTH_EXTRA_M) * 0.5,
        0.14,
        0.14,
        0.0,
        CONCRETE_STEPS,
    );
    let hw = spec.base_width_m * 0.5;
    b.push_box_colored(
        [-hw - 0.04, fy + spec.vent_h_m + 0.06, 0.0],
        [0.10, 0.12, spec.vent_w_m + 0.24],
        [0.0; 3],
        VENT_TRIM_RGBA,
    );
}

/// Optional horizontal rustication trim bands emitted strictly across solid masonry piers
/// (never crossing window panes or doorway openings).
#[derive(Clone, Copy)]
struct RusticationBandSpec<'a> {
    ys_m: &'a [f32],
    height_m: f32,
    color: [f32; 4],
}

/// Pushes a Floor 0 ground perimeter wall preserving the `+Z` doorway and `-X` ferret crawl vent.
#[allow(clippy::too_many_arguments)]
fn push_ground_wall_with_openings(
    b: &mut MeshBuffer,
    glass: &mut MeshBuffer,
    spec: &MultiFloorBuildingSpec,
    wall_col: [f32; 4],
    frame_col: [f32; 4],
    sill_col: [f32; 4],
    glass_col: [f32; 4],
    shopfront_windows: bool,
    arched: bool,
    skip_front_right_curve_r: f32,
    rustication: Option<RusticationBandSpec<'_>>,
) {
    let Some(ground) = spec.tiers.first() else {
        return;
    };
    let hw = spec.base_width_m * 0.5;
    let hd = spec.base_depth_m * 0.5;
    let t = ground.wall_thick_m;
    let fy = spec.base_floor_y_m;
    let h = ground.clear_height_m + ground.slab_thick_m;
    let cy = fy + h * 0.5;
    let inner_d = spec.base_depth_m - 2.0 * t;

    // Back wall (-Z)
    if shopfront_windows {
        let bays = if spec.base_width_m >= 18.0 { 4 } else { 3 };
        push_windowed_wall(
            b, glass, [0.0, -hd + t * 0.5], [0.0, -1.0], [-1.0, 0.0],
            spec.base_width_m, t, fy, fy + h, bays,
            if spec.base_width_m >= 18.0 { 2.8 } else { 1.9 },
            (h * 0.56).min(2.6), (h * 0.20).min(0.85),
            wall_col, frame_col, sill_col, glass_col, arched, sill_col, None,
        );
    } else {
        b.push_box_colored([0.0, cy, -hd + t * 0.5], [spec.base_width_m, h, t], [0.0; 3], wall_col);
    }

    // Right wall (+X), shortened if front-right corner curves.
    let rx_z_max = if skip_front_right_curve_r > 0.0 {
        hd - skip_front_right_curve_r
    } else {
        hd - t
    };
    let rx_z_min = -hd + t;
    let rx_len = (rx_z_max - rx_z_min).max(0.4);
    let rx_cz = (rx_z_min + rx_z_max) * 0.5;
    if shopfront_windows && rx_len >= 4.0 {
        let bays = ((rx_len / 4.2).round() as usize).clamp(2, 4);
        push_windowed_wall(
            b, glass, [hw - t * 0.5, rx_cz], [1.0, 0.0], [0.0, -1.0],
            rx_len, t, fy, fy + h, bays,
            (rx_len / bays as f32 * 0.62).min(2.6),
            (h * 0.58).min(2.6), (h * 0.18).min(0.82),
            wall_col, frame_col, sill_col, glass_col, arched, sill_col, rustication,
        );
        if let Some(band) = rustication {
            // Corner masonry caps flush over the solid wall thickness outside `rx_z_min..rx_z_max`.
            for &ry in band.ys_m {
                for cz in [-hd + t * 0.5, hd - t * 0.5] {
                    if skip_front_right_curve_r <= 0.0 || cz < 0.0 {
                        b.push_box_colored([hw + 0.04, ry, cz], [0.14, band.height_m, t + 0.14], [0.0; 3], band.color);
                    }
                }
            }
        }
    } else {
        b.push_box_colored([hw - t * 0.5, cy, rx_cz], [t, h, rx_len], [0.0; 3], wall_col);
    }

    // Front wall (+Z) left side & right side (shortened for curve if active) around doorway.
    let fx_left_w = (spec.base_width_m - spec.door_w_m) * 0.5;
    let fx_left_cx = -(spec.door_w_m * 0.5 + fx_left_w * 0.5);
    if shopfront_windows && fx_left_w >= 2.6 {
        let bays = if fx_left_w >= 6.5 { 2 } else { 1 };
        push_windowed_wall(
            b, glass, [fx_left_cx, hd - t * 0.5], [0.0, 1.0], [1.0, 0.0],
            fx_left_w, t, fy, fy + h, bays,
            (fx_left_w / bays as f32 * 0.62).min(2.6),
            (h * 0.58).min(2.5), (h * 0.20).min(0.85),
            wall_col, frame_col, sill_col, glass_col, arched, sill_col, rustication,
        );
    } else {
        b.push_box_colored([fx_left_cx, cy, hd - t * 0.5], [fx_left_w, h, t], [0.0; 3], wall_col);
    }

    let fx_right_x0 = spec.door_w_m * 0.5;
    let fx_right_x1 = hw - skip_front_right_curve_r.max(0.0);
    let fx_right_w = (fx_right_x1 - fx_right_x0).max(0.3);
    let fx_right_cx = (fx_right_x0 + fx_right_x1) * 0.5;
    if shopfront_windows && fx_right_w >= 2.6 {
        let bays = if fx_right_w >= 6.5 { 2 } else { 1 };
        push_windowed_wall(
            b, glass, [fx_right_cx, hd - t * 0.5], [0.0, 1.0], [1.0, 0.0],
            fx_right_w, t, fy, fy + h, bays,
            (fx_right_w / bays as f32 * 0.62).min(2.6),
            (h * 0.58).min(2.5), (h * 0.20).min(0.85),
            wall_col, frame_col, sill_col, glass_col, arched, sill_col, rustication,
        );
    } else {
        b.push_box_colored([fx_right_cx, cy, hd - t * 0.5], [fx_right_w, h, t], [0.0; 3], wall_col);
    }

    // Door lintel above +Z doorway (strictly above door_h_m).
    let door_lintel_h = h - spec.door_h_m;
    if door_lintel_h > 0.02 {
        b.push_box_colored(
            [0.0, fy + spec.door_h_m + door_lintel_h * 0.5, hd - t * 0.5],
            [spec.door_w_m, door_lintel_h, t],
            [0.0; 3],
            wall_col,
        );
    }
    // Crisp doorway jambs & lintel surround strictly outside clear opening.
    for sx in [-1.0_f32, 1.0] {
        b.push_box_colored(
            [sx * (spec.door_w_m * 0.5 + 0.14), fy + spec.door_h_m * 0.5, hd + 0.06],
            [0.24, spec.door_h_m + 0.10, 0.18],
            [0.0; 3],
            frame_col,
        );
    }
    b.push_box_colored(
        [0.0, fy + spec.door_h_m + 0.14, hd + 0.08],
        [spec.door_w_m + 0.56, 0.24, 0.22],
        [0.0; 3],
        frame_col,
    );

    // Left wall (-X) split cleanly around ferret crawl vent at z = 0.
    let lw_seg = (inner_d - spec.vent_w_m) * 0.5;
    let lw_cz = (spec.vent_w_m + lw_seg) * 0.5;
    if shopfront_windows && lw_seg >= 3.2 {
        push_windowed_wall(
            b, glass, [-hw + t * 0.5, lw_cz], [-1.0, 0.0], [0.0, 1.0],
            lw_seg, t, fy, fy + h, 1,
            (lw_seg * 0.56).min(2.2), (h * 0.56).min(2.4), (h * 0.22).min(0.85),
            wall_col, frame_col, sill_col, glass_col, arched, sill_col, None,
        );
        push_windowed_wall(
            b, glass, [-hw + t * 0.5, -lw_cz], [-1.0, 0.0], [0.0, 1.0],
            lw_seg, t, fy, fy + h, 1,
            (lw_seg * 0.56).min(2.2), (h * 0.56).min(2.4), (h * 0.22).min(0.85),
            wall_col, frame_col, sill_col, glass_col, arched, sill_col, None,
        );
    } else {
        b.push_box_colored([-hw + t * 0.5, cy, lw_cz], [t, h, lw_seg], [0.0; 3], wall_col);
        b.push_box_colored([-hw + t * 0.5, cy, -lw_cz], [t, h, lw_seg], [0.0; 3], wall_col);
    }
    let vent_lintel_h = h - spec.vent_h_m;
    if vent_lintel_h > 0.02 {
        b.push_box_colored(
            [-hw + t * 0.5, fy + spec.vent_h_m + vent_lintel_h * 0.5, 0.0],
            [t, vent_lintel_h, spec.vent_w_m],
            [0.0; 3],
            wall_col,
        );
    }
}

/// Pushes a single hollow exterior wall slab punched with `bay_count` real see-through recessed
/// window openings, dark window frames, pale exterior sills, optional arch keystones, optional
/// rustication bands trimmed strictly onto solid piers, and translucent panes added to `glass`.
#[allow(clippy::too_many_arguments)]
fn push_windowed_wall(
    b: &mut MeshBuffer,
    glass: &mut MeshBuffer,
    center_xz: [f32; 2],
    out_n_xz: [f32; 2],
    tan_xz: [f32; 2],
    wall_len_m: f32,
    wall_thick_m: f32,
    y_bot: f32,
    y_top: f32,
    bay_count: usize,
    win_w_m: f32,
    win_h_m: f32,
    sill_rel_y: f32,
    wall_col: [f32; 4],
    frame_col: [f32; 4],
    sill_col: [f32; 4],
    glass_col: [f32; 4],
    arched: bool,
    arch_col: [f32; 4],
    rustication: Option<RusticationBandSpec<'_>>,
) {
    let rot_y = out_n_xz[0].atan2(out_n_xz[1]);
    let rot = [0.0, rot_y, 0.0];
    let total_h = (y_top - y_bot).max(0.1);
    let place = |u: f32, y: f32, n_off: f32| -> [f32; 3] {
        [
            center_xz[0] + tan_xz[0] * u + out_n_xz[0] * n_off,
            y,
            center_xz[1] + tan_xz[1] * u + out_n_xz[1] * n_off,
        ]
    };
    let ext_face = wall_thick_m * 0.5;
    let push_band_span = |b: &mut MeshBuffer, band: RusticationBandSpec<'_>, u0: f32, u1: f32, ry: f32| {
        let span = u1 - u0;
        if span > 0.02 {
            b.push_box_colored(
                place(0.5 * (u0 + u1), ry, ext_face + 0.04),
                [span, band.height_m, 0.14],
                rot,
                band.color,
            );
        }
    };

    if bay_count == 0 || wall_len_m < 1.2 || total_h < 1.2 {
        b.push_box_colored(place(0.0, (y_bot + y_top) * 0.5, 0.0), [wall_len_m, total_h, wall_thick_m], rot, wall_col);
        if let Some(band) = rustication {
            for &ry in band.ys_m {
                push_band_span(b, band, -wall_len_m * 0.5, wall_len_m * 0.5, ry);
            }
        }
        return;
    }

    let bay_step = wall_len_m / bay_count as f32;
    let w_win = win_w_m.min(bay_step * 0.72).max(0.4);
    let y_sill = (y_bot + sill_rel_y).clamp(y_bot + 0.12, y_top - 0.5);
    let y_head = (y_sill + win_h_m).clamp(y_sill + 0.35, y_top - 0.18);
    let h_bot = y_sill - y_bot;
    let h_mid = y_head - y_sill;
    let h_top = y_top - y_head;
    let mid_y = (y_sill + y_head) * 0.5;

    // Continuous spandrel & header bands.
    b.push_box_colored(place(0.0, y_bot + h_bot * 0.5, 0.0), [wall_len_m, h_bot, wall_thick_m], rot, wall_col);
    b.push_box_colored(place(0.0, y_head + h_top * 0.5, 0.0), [wall_len_m, h_top, wall_thick_m], rot, wall_col);

    // Piers between windows + frames, sills, optional arches, and translucent glass panes.
    let mut cursor = -wall_len_m * 0.5;
    for i in 0..bay_count {
        let u_center = -wall_len_m * 0.5 + (i as f32 + 0.5) * bay_step;
        let u_left = u_center - w_win * 0.5;
        let u_right = u_center + w_win * 0.5;

        let pier_w = u_left - cursor;
        if pier_w > 0.02 {
            b.push_box_colored(place(cursor + pier_w * 0.5, mid_y, 0.0), [pier_w, h_mid, wall_thick_m], rot, wall_col);
            if let Some(band) = rustication {
                for &ry in band.ys_m {
                    if ry + band.height_m * 0.5 > y_sill - 0.02 && ry - band.height_m * 0.5 < y_head + 0.30 {
                        push_band_span(b, band, cursor, u_left, ry);
                    }
                }
            }
        }

        // Translucent recessed glass pane + thin mullion cross inside the opening.
        glass.push_box_colored(place(u_center, mid_y, 0.02), [w_win, h_mid, 0.05], rot, glass_col);
        b.push_box_colored(place(u_center, mid_y, 0.05), [0.06, h_mid, 0.06], rot, frame_col);
        b.push_box_colored(place(u_center, mid_y + h_mid * 0.08, 0.05), [w_win, 0.06, 0.06], rot, frame_col);

        // Pale exterior sill & head trim (protruding cleanly from outer face).
        b.push_box_colored(place(u_center, y_sill - 0.05, ext_face + 0.06), [w_win + 0.22, 0.12, 0.18], rot, sill_col);
        if arched {
            // Open 3-piece arch voussoir hood + keystone strictly above y_head so glass stays see-through.
            let arch_r = w_win * 0.5 + 0.08;
            for seg in 0..3 {
                let a = -0.78 + seg as f32 * 0.78;
                let (sa, ca) = a.sin_cos();
                b.push_box_colored(
                    place(u_center + sa * arch_r * 0.78, y_head + 0.04 + ca * 0.22, ext_face + 0.06),
                    [w_win * 0.42, 0.16, 0.16],
                    [0.0, rot_y, -a * 0.55],
                    arch_col,
                );
            }
            b.push_box_colored(place(u_center, y_head + 0.28, ext_face + 0.09), [0.22, 0.26, 0.14], rot, sill_col);
        } else {
            b.push_box_colored(place(u_center, y_head + 0.05, ext_face + 0.04), [w_win + 0.18, 0.11, 0.12], rot, sill_col);
        }
        cursor = u_right;
    }
    let tail_w = wall_len_m * 0.5 - cursor;
    if tail_w > 0.02 {
        b.push_box_colored(place(cursor + tail_w * 0.5, mid_y, 0.0), [tail_w, h_mid, wall_thick_m], rot, wall_col);
        if let Some(band) = rustication {
            for &ry in band.ys_m {
                if ry + band.height_m * 0.5 > y_sill - 0.02 && ry - band.height_m * 0.5 < y_head + 0.30 {
                    push_band_span(b, band, cursor, wall_len_m * 0.5, ry);
                }
            }
        }
    }
    if let Some(band) = rustication {
        for &ry in band.ys_m {
            if ry + band.height_m * 0.5 <= y_sill - 0.02 || ry - band.height_m * 0.5 >= y_head + 0.30 {
                push_band_span(b, band, -wall_len_m * 0.5, wall_len_m * 0.5, ry);
            }
        }
    }
}

/// Pushes a flat roof deck + parapet wall coping over `tier` at elevation `roof_y`.
fn push_roof_deck_and_parapet(
    b: &mut MeshBuffer,
    tier: &FloorTierSpec,
    roof_y: f32,
    deck_col: [f32; 4],
    parapet_col: [f32; 4],
    coping_col: [f32; 4],
) {
    let ox = tier.offset_x_m;
    let oz = tier.offset_z_m;
    let hw = tier.width_m * 0.5;
    let hd = tier.depth_m * 0.5;
    b.push_box_colored([ox, roof_y - tier.slab_thick_m * 0.5, oz], [tier.width_m, tier.slab_thick_m, tier.depth_m], [0.0; 3], deck_col);
    let py = roof_y + PARAPET_HEIGHT_M * 0.5;
    let inner_d = (tier.depth_m - 2.0 * PARAPET_THICK_M).max(0.2);
    b.push_box_colored([ox, py, oz - hd + PARAPET_THICK_M * 0.5], [tier.width_m, PARAPET_HEIGHT_M, PARAPET_THICK_M], [0.0; 3], parapet_col);
    b.push_box_colored([ox, py, oz + hd - PARAPET_THICK_M * 0.5], [tier.width_m, PARAPET_HEIGHT_M, PARAPET_THICK_M], [0.0; 3], parapet_col);
    b.push_box_colored([ox - hw + PARAPET_THICK_M * 0.5, py, oz], [PARAPET_THICK_M, PARAPET_HEIGHT_M, inner_d], [0.0; 3], parapet_col);
    b.push_box_colored([ox + hw - PARAPET_THICK_M * 0.5, py, oz], [PARAPET_THICK_M, PARAPET_HEIGHT_M, inner_d], [0.0; 3], parapet_col);
    let cy = roof_y + PARAPET_HEIGHT_M + 0.08;
    let coping_w = PARAPET_THICK_M + 0.18;
    // Trim left/right copings strictly inside back/front copings so corners never Z-fight.
    let coping_inner_d = (tier.depth_m - 2.0 * PARAPET_THICK_M - 0.18).max(0.1);
    b.push_box_colored([ox, cy, oz - hd + PARAPET_THICK_M * 0.5], [tier.width_m + 0.24, 0.16, coping_w], [0.0; 3], coping_col);
    b.push_box_colored([ox, cy, oz + hd - PARAPET_THICK_M * 0.5], [tier.width_m + 0.24, 0.16, coping_w], [0.0; 3], coping_col);
    b.push_box_colored([ox - hw + PARAPET_THICK_M * 0.5, cy, oz], [coping_w, 0.16, coping_inner_d], [0.0; 3], coping_col);
    b.push_box_colored([ox + hw - PARAPET_THICK_M * 0.5, cy, oz], [coping_w, 0.16, coping_inner_d], [0.0; 3], coping_col);
}

/// Pushes non-overlapping setback terrace floor decks and optional parapet/glass railings around `upper`.
#[allow(clippy::too_many_arguments)]
fn push_setback_terrace_decks(
    b: &mut MeshBuffer,
    glass: &mut MeshBuffer,
    lower_outer: (f32, f32, f32, f32),
    upper_outer: (f32, f32, f32, f32),
    deck_top_y: f32,
    slab_thick_m: f32,
    deck_col: [f32; 4],
    trim_col: [f32; 4],
    use_glass_rail: bool,
) {
    let strips = diff_rect_strips(lower_outer, upper_outer);
    for (x0, x1, z0, z1) in strips {
        b.push_box_colored(
            [(x0 + x1) * 0.5, deck_top_y - slab_thick_m * 0.5, (z0 + z1) * 0.5],
            [x1 - x0, slab_thick_m, z1 - z0],
            [0.0; 3],
            deck_col,
        );
    }
    let (ox0, ox1, oz0, oz1) = lower_outer;
    let rail_h = if use_glass_rail { GLASS_RAIL_HEIGHT_M } else { PARAPET_HEIGHT_M };
    let rail_t = if use_glass_rail { 0.08 } else { PARAPET_THICK_M };
    let ry = deck_top_y + rail_h * 0.5;
    let top_y = deck_top_y + rail_h;
    let has_w = upper_outer.0 - ox0 > MIN_SETBACK_STRIP_M;
    let has_e = ox1 - upper_outer.1 > MIN_SETBACK_STRIP_M;
    let has_n = upper_outer.2 - oz0 > MIN_SETBACK_STRIP_M;
    let has_s = oz1 - upper_outer.3 > MIN_SETBACK_STRIP_M;
    let cap_extra = if use_glass_rail { 0.04 } else { 0.14 };
    let cap_h = if use_glass_rail { 0.09 } else { 0.12 };
    let cap_cy = if use_glass_rail { top_y } else { top_y + 0.06 };
    let cap_in = cap_extra * 0.5;
    let push_ns = |b: &mut MeshBuffer, glass: &mut MeshBuffer, cz: f32| {
        let len_x = ox1 - ox0;
        let cx = (ox0 + ox1) * 0.5;
        if use_glass_rail {
            glass.push_box_colored([cx, ry, cz], [len_x, rail_h, rail_t], [0.0; 3], GLASS_RAIL);
        } else {
            b.push_box_colored([cx, ry, cz], [len_x, rail_h, rail_t], [0.0; 3], deck_col);
        }
        b.push_box_colored([cx, cap_cy, cz], [len_x + cap_extra, cap_h, rail_t + cap_extra], [0.0; 3], trim_col);
    };
    let push_we = |b: &mut MeshBuffer, glass: &mut MeshBuffer, cx: f32| {
        // Trim left/right setback rails and copings strictly inside front/back edges to avoid corner Z-fighting.
        let rz0 = oz0 + if has_n { rail_t } else { 0.0 };
        let rz1 = oz1 - if has_s { rail_t } else { 0.0 };
        let cz0 = oz0 + if has_n { rail_t + cap_in } else { 0.0 };
        let cz1 = oz1 - if has_s { rail_t + cap_in } else { 0.0 };
        if rz1 - rz0 > 0.04 {
            let rlen = rz1 - rz0;
            let rcz = (rz0 + rz1) * 0.5;
            if use_glass_rail {
                glass.push_box_colored([cx, ry, rcz], [rail_t, rail_h, rlen], [0.0; 3], GLASS_RAIL);
            } else {
                b.push_box_colored([cx, ry, rcz], [rail_t, rail_h, rlen], [0.0; 3], deck_col);
            }
        }
        if cz1 - cz0 > 0.04 {
            b.push_box_colored(
                [cx, cap_cy, (cz0 + cz1) * 0.5],
                [rail_t + cap_extra, cap_h, cz1 - cz0],
                [0.0; 3],
                trim_col,
            );
        }
    };
    if has_n {
        push_ns(b, glass, oz0 + rail_t * 0.5);
    }
    if has_s {
        push_ns(b, glass, oz1 - rail_t * 0.5);
    }
    if has_w {
        push_we(b, glass, ox0 + rail_t * 0.5);
    }
    if has_e {
        push_we(b, glass, ox1 - rail_t * 0.5);
    }
}

/// Pushes a continuous sleek glass curtain wall with thin floor spandrel bands and slim mullions,
/// matching the modern curved glass office tower reference silhouette.
#[allow(clippy::too_many_arguments)]
fn push_curtain_wall(
    b: &mut MeshBuffer,
    glass: &mut MeshBuffer,
    center_xz: [f32; 2],
    out_n_xz: [f32; 2],
    tan_xz: [f32; 2],
    wall_len_m: f32,
    wall_thick_m: f32,
    y_bot: f32,
    y_top: f32,
    mullion_bays: usize,
    band_col: [f32; 4],
    mullion_col: [f32; 4],
    glass_col: [f32; 4],
) {
    let spandrel_h = 0.52;
    let rot_y = out_n_xz[0].atan2(out_n_xz[1]);
    let rot = [0.0, rot_y, 0.0];
    let place = |u: f32, y: f32, n_off: f32| -> [f32; 3] {
        [
            center_xz[0] + tan_xz[0] * u + out_n_xz[0] * n_off,
            y,
            center_xz[1] + tan_xz[1] * u + out_n_xz[1] * n_off,
        ]
    };
    let g0 = y_bot + spandrel_h * 0.5;
    let g1 = (y_top - spandrel_h * 0.5).max(g0 + 0.4);
    let gh = g1 - g0;
    let gmid = (g0 + g1) * 0.5;

    // Continuous bottom & top spandrel bands matching curved corner spandrel height (0.52 m total).
    b.push_box_colored(place(0.0, y_bot + spandrel_h * 0.25, 0.0), [wall_len_m, spandrel_h * 0.5, wall_thick_m], rot, band_col);
    b.push_box_colored(place(0.0, y_top - spandrel_h * 0.25, 0.0), [wall_len_m, spandrel_h * 0.5, wall_thick_m], rot, band_col);

    // Continuous translucent sky-teal glass curtain sheet across the full bay span.
    glass.push_box_colored(place(0.0, gmid, wall_thick_m * 0.36), [wall_len_m, gh, 0.06], rot, glass_col);

    // Slim vertical mullions dividing glass bays crisply.
    let bays = mullion_bays.max(2);
    for i in 0..=bays {
        let u = -wall_len_m * 0.5 + (i as f32 / bays as f32) * wall_len_m;
        let mw = if i == 0 || i == bays { 0.14 } else { 0.09 };
        b.push_box_colored(place(u, gmid, wall_thick_m * 0.42), [mw, gh, 0.14], rot, mullion_col);
    }
}

/// Pushes a curved `+X, +Z` corner curtain wall with thick outer spandrels, glass panes, and mullions.
#[allow(clippy::too_many_arguments)]
fn push_curved_front_right_corner(
    b: &mut MeshBuffer,
    glass: &mut MeshBuffer,
    tier: &FloorTierSpec,
    y_bot: f32,
    floor_count: usize,
    band_col: [f32; 4],
    mullion_col: [f32; 4],
    glass_col: [f32; 4],
) {
    let r = tier.rounded_front_right_radius_m.min(tier.width_m * 0.4).min(tier.depth_m * 0.4);
    if r <= 0.1 {
        return;
    }
    let cx = tier.offset_x_m + tier.width_m * 0.5 - r;
    let cz = tier.offset_z_m + tier.depth_m * 0.5 - r;
    let r_in = (r - tier.wall_thick_m).max(0.1);
    let spandrel_h = 0.52;

    for fi in 0..floor_count {
        let fy0 = y_bot + fi as f32 * tier.floor_height_m;
        let fy1 = fy0 + tier.floor_height_m;
        let g0 = fy0 + spandrel_h * 0.5;
        let g1 = fy1 - spandrel_h * 0.5;

        for s in 0..CURVE_ARC_SEGS {
            let a0 = (s as f32 / CURVE_ARC_SEGS as f32) * FRAC_PI_2;
            let a1 = ((s + 1) as f32 / CURVE_ARC_SEGS as f32) * FRAC_PI_2;
            let (sa0, ca0) = a0.sin_cos();
            let (sa1, ca1) = a1.sin_cos();
            let mid_n = [(ca0 + ca1) * 0.5, 0.0, (sa0 + sa1) * 0.5];
            let p0_out = [cx + ca0 * r, 0.0, cz + sa0 * r];
            let p1_out = [cx + ca1 * r, 0.0, cz + sa1 * r];
            let p0_in = [cx + ca0 * r_in, 0.0, cz + sa0 * r_in];
            let p1_in = [cx + ca1 * r_in, 0.0, cz + sa1 * r_in];

            // Outer & inner glass pane.
            glass.push_prism_triangle(
                [p0_out[0], g0, p0_out[2]], [p0_out[0], g1, p0_out[2]], [p1_out[0], g1, p1_out[2]], mid_n, glass_col,
            );
            glass.push_prism_triangle(
                [p0_out[0], g0, p0_out[2]], [p1_out[0], g1, p1_out[2]], [p1_out[0], g0, p1_out[2]], mid_n, glass_col,
            );

            // White horizontal floor spandrel bands (outer + inner + top/bottom caps).
            let band_ranges = [(fy0, g0), (g1, fy1)];
            for (by0, by1) in band_ranges {
                push_oriented_quad_colored(
                    b,
                    [p0_out[0], by0, p0_out[2]], [p0_out[0], by1, p0_out[2]],
                    [p1_out[0], by1, p1_out[2]], [p1_out[0], by0, p1_out[2]],
                    mid_n, band_col,
                );
                let in_n = [-mid_n[0], 0.0, -mid_n[2]];
                push_oriented_quad_colored(
                    b,
                    [p1_in[0], by0, p1_in[2]], [p1_in[0], by1, p1_in[2]],
                    [p0_in[0], by1, p0_in[2]], [p0_in[0], by0, p0_in[2]],
                    in_n, band_col,
                );
                push_oriented_quad_colored(
                    b,
                    [p0_in[0], by1, p0_in[2]], [p0_out[0], by1, p0_out[2]],
                    [p1_out[0], by1, p1_out[2]], [p1_in[0], by1, p1_in[2]],
                    [0.0, 1.0, 0.0], band_col,
                );
                push_oriented_quad_colored(
                    b,
                    [p0_out[0], by0, p0_out[2]], [p0_in[0], by0, p0_in[2]],
                    [p1_in[0], by0, p1_in[2]], [p1_out[0], by0, p1_out[2]],
                    [0.0, -1.0, 0.0], band_col,
                );
            }

            // Crisp vertical mullion post at each arc seam.
            if s % 2 == 0 {
                let mx = cx + ca0 * (r + 0.02);
                let mz = cz + sa0 * (r + 0.02);
                b.push_box_colored([mx, (g0 + g1) * 0.5, mz], [0.10, g1 - g0, 0.14], [0.0, -a0 + FRAC_PI_2, 0.0], mullion_col);
            }
        }
    }
}

/// Pushes a 4-sided row of subtle dentil blocks or corbel brackets under a cornice overhang.
#[allow(clippy::too_many_arguments)]
fn push_cornice_brackets(
    b: &mut MeshBuffer,
    ox: f32,
    oz: f32,
    w: f32,
    d: f32,
    y_m: f32,
    step_m: f32,
    col: [f32; 4],
) {
    let hw = w * 0.5;
    let hd = d * 0.5;
    let nx = ((w / step_m).floor() as i32).max(2);
    let nz = ((d / step_m).floor() as i32).max(2);
    for i in 0..=nx {
        let x = ox - hw + 0.4 + (i as f32 / nx as f32) * (w - 0.8);
        b.push_box_colored([x, y_m, oz + hd + 0.16], [0.22, 0.30, 0.28], [0.0; 3], col);
        b.push_box_colored([x, y_m, oz - hd - 0.16], [0.22, 0.30, 0.28], [0.0; 3], col);
    }
    for i in 1..nz {
        let z = oz - hd + (i as f32 / nz as f32) * d;
        b.push_box_colored([ox + hw + 0.16, y_m, z], [0.28, 0.30, 0.22], [0.0; 3], col);
        b.push_box_colored([ox - hw - 0.16, y_m, z], [0.28, 0.30, 0.22], [0.0; 3], col);
    }
}

/// Pushes a hollow 4-wall floor story for standard rectangular buildings.
#[allow(clippy::too_many_arguments)]
fn push_rect_windowed_story(
    b: &mut MeshBuffer,
    glass: &mut MeshBuffer,
    tier: &FloorTierSpec,
    y0: f32,
    y1: f32,
    bays_xz: (usize, usize),
    win_w_m: f32,
    win_h_m: f32,
    sill_rel_y: f32,
    wall_col: [f32; 4],
    frame_col: [f32; 4],
    sill_col: [f32; 4],
    glass_col: [f32; 4],
    arched: bool,
    arch_col: [f32; 4],
) {
    let hw = tier.width_m * 0.5;
    let hd = tier.depth_m * 0.5;
    let t = tier.wall_thick_m;
    let ox = tier.offset_x_m;
    let oz = tier.offset_z_m;
    let inner_d = tier.inner_depth_m();

    push_windowed_wall(b, glass, [ox, oz + hd - t * 0.5], [0.0, 1.0], [1.0, 0.0], tier.width_m, t, y0, y1, bays_xz.0, win_w_m, win_h_m, sill_rel_y, wall_col, frame_col, sill_col, glass_col, arched, arch_col, None);
    push_windowed_wall(b, glass, [ox, oz - hd + t * 0.5], [0.0, -1.0], [-1.0, 0.0], tier.width_m, t, y0, y1, bays_xz.0, win_w_m, win_h_m, sill_rel_y, wall_col, frame_col, sill_col, glass_col, arched, arch_col, None);
    push_windowed_wall(b, glass, [ox + hw - t * 0.5, oz], [1.0, 0.0], [0.0, -1.0], inner_d, t, y0, y1, bays_xz.1, win_w_m, win_h_m, sill_rel_y, wall_col, frame_col, sill_col, glass_col, arched, arch_col, None);
    push_windowed_wall(b, glass, [ox - hw + t * 0.5, oz], [-1.0, 0.0], [0.0, 1.0], inner_d, t, y0, y1, bays_xz.1, win_w_m, win_h_m, sill_rel_y, wall_col, frame_col, sill_col, glass_col, arched, arch_col, None);
}

// =================================================================================================
// 1. UrbanMidriseBrick — Ref Top-Right: Classic Red Brick Loft (4 floors)
// =================================================================================================
fn build_urban_midrise_brick(spec: &MultiFloorBuildingSpec) -> BusinessShellBuffers {
    let mut b = MeshBuffer::new();
    let mut glass = MeshBuffer::new();
    let hw = spec.base_width_m * 0.5;
    let hd = spec.base_depth_m * 0.5;
    let fy = spec.base_floor_y_m;

    push_base_plinth_and_ramp(&mut b, spec, CONCRETE_FOUNDATION, LOBBY_FLOOR_STONE);
    // Rusticated limestone ground bands trimmed strictly onto solid masonry piers flanking the
    // +Z doorway and +Z/+X ground-floor windows via `push_windowed_wall`.
    let rustication_ys = [fy + 1.05, fy + 2.05, fy + 3.05];
    push_ground_wall_with_openings(
        &mut b, &mut glass, spec,
        BRICK_LIMESTONE, WALNUT_DARK, BRICK_LIMESTONE_BAND, GLASS_BLUE,
        true, true, 0.0,
        Some(RusticationBandSpec {
            ys_m: &rustication_ys,
            height_m: 0.10,
            color: BRICK_LIMESTONE_BAND,
        }),
    );

    // Limestone belt course between ground arcade and brick middle stories.
    let upper = &spec.tiers[1];
    let y1_start = fy + spec.tiers[0].floor_height_m;
    b.push_box_colored([0.0, y1_start, 0.0], [spec.base_width_m + 0.44, 0.34, spec.base_depth_m + 0.44], [0.0; 3], BRICK_LIMESTONE);

    // Floors 1..2: red brick loft masonry; Floor 3: cream limestone arched arcade frieze.
    for fi in 0..upper.floor_count {
        let y0 = y1_start + fi as f32 * upper.floor_height_m;
        let y1 = y0 + upper.floor_height_m;
        let is_top = fi + 1 == upper.floor_count;
        let wall_c = if is_top { BRICK_LIMESTONE } else { BRICK_BODY };
        let sill_c = if is_top { BRICK_LIMESTONE_BAND } else { BRICK_LIMESTONE };
        push_rect_windowed_story(
            &mut b, &mut glass, upper, y0, y1, (4, 3), 1.55, 1.95, 0.85,
            wall_c, CHARCOAL_FRAME, sill_c, GLASS_BLUE, is_top, BRICK_LIMESTONE_BAND,
        );
        // Subtle horizontal trim band separating top cream frieze from red brick.
        if is_top {
            b.push_box_colored([0.0, y0, 0.0], [spec.base_width_m + 0.34, 0.24, spec.base_depth_m + 0.34], [0.0; 3], BRICK_LIMESTONE);
        }
    }
    // Corner brick quoins up middle stories.
    let mid_h = 2.0 * upper.floor_height_m;
    let mid_cy = y1_start + mid_h * 0.5;
    for (sx, sz) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        b.push_box_colored([sx * (hw - 0.14), mid_cy, sz * (hd - 0.14)], [0.54, mid_h, 0.54], [0.0; 3], BRICK_DARK);
    }

    // Bold projecting bracketed cornice + gravel roof + brick stair bulkhead (rooftop HVAC units
    // are emitted separately via `exterior_accessories_for_spec`).
    let roof_y = spec.roof_top_y_m;
    b.push_box_colored([0.0, roof_y - 0.24, 0.0], [spec.base_width_m + 0.90, 0.44, spec.base_depth_m + 0.90], [0.0; 3], BRICK_LIMESTONE);
    push_cornice_brackets(&mut b, 0.0, 0.0, spec.base_width_m + 0.30, spec.base_depth_m + 0.30, roof_y - 0.58, 1.15, BRICK_LIMESTONE_BAND);
    push_roof_deck_and_parapet(&mut b, upper, roof_y, ROOF_GRAVEL, BRICK_LIMESTONE, BRICK_LIMESTONE_BAND);
    b.push_box_colored([3.1, roof_y + 1.05, -1.8], [3.2, 2.10, 3.0], [0.0; 3], BRICK_BODY);
    b.push_box_colored([3.1, roof_y + 2.18, -1.8], [3.5, 0.20, 3.3], [0.0; 3], BRICK_LIMESTONE);

    BusinessShellBuffers { opaque: b, glass }
}

// =================================================================================================
// 2. UrbanMidriseEco — Ref Bottom-Left: Eco-Modern Cantilevered Green Terrace Office (4 floors)
// =================================================================================================
fn build_urban_midrise_eco(spec: &MultiFloorBuildingSpec) -> BusinessShellBuffers {
    let mut b = MeshBuffer::new();
    let mut glass = MeshBuffer::new();
    let hd = spec.base_depth_m * 0.5;
    let fy = spec.base_floor_y_m;

    push_base_plinth_and_ramp(&mut b, spec, CONCRETE_FOUNDATION, LOBBY_FLOOR_STONE);
    push_ground_wall_with_openings(
        &mut b, &mut glass, spec,
        ECO_CREAM, CHARCOAL_FRAME, ECO_SAGE, GLASS_TEAL,
        true, false, 0.0, None,
    );
    // Ground-floor modern canopy over +Z entrance (ground/terrace plants and rooftop HVAC are
    // emitted separately via `exterior_accessories_for_spec`).
    b.push_box_colored([0.0, fy + spec.door_h_m + 0.45, hd + 0.85], [spec.door_w_m + 1.60, 0.22, 1.75], [0.0; 3], ECO_SAGE);
    b.push_box_colored([0.0, fy + spec.door_h_m + 0.58, hd + 0.85], [spec.door_w_m + 1.70, 0.08, 1.85], [0.0; 3], ECO_CREAM);

    // Staggered cantilevered sage-mint & cream ribbon-glass volumes per tier!
    let mut y_cursor = fy + spec.tiers[0].floor_height_m;
    for idx in 1..spec.tiers.len() {
        let tier = &spec.tiers[idx];
        let prev = &spec.tiers[idx - 1];
        let y0 = y_cursor;
        let y1 = y0 + tier.floor_height_m;
        let wall_c = if idx % 2 == 1 { ECO_SAGE } else { ECO_SAGE_LIGHT };

        // Crisp cream horizontal floor slab band wrapping full cantilevered tier footprint.
        b.push_box_colored(
            [tier.offset_x_m, y0 - tier.slab_thick_m * 0.5, tier.offset_z_m],
            [tier.width_m + 0.34, tier.slab_thick_m + 0.14, tier.depth_m + 0.34],
            [0.0; 3],
            ECO_CREAM,
        );
        // Setback terrace deck & glass railings on exposed ledges of the lower tier.
        push_setback_terrace_decks(
            &mut b, &mut glass,
            prev.outer_bounds_xz(), tier.outer_bounds_xz(),
            y0, tier.slab_thick_m, ECO_TERRACE_DECK, ECO_CREAM, true,
        );

        // Wrap-around continuous teal-blue ribbon window story.
        push_rect_windowed_story(
            &mut b, &mut glass, tier, y0, y1, (2, 2), 4.80, 2.15, 0.68,
            wall_c, CHARCOAL_FRAME, ECO_CREAM, GLASS_TEAL, false, ECO_CREAM,
        );
        y_cursor = y1;
    }

    // Roof cap & offset sage rooftop penthouse.
    let top = spec.tiers.last().unwrap_or(&spec.tiers[0]);
    b.push_box_colored([top.offset_x_m, y_cursor - 0.22, top.offset_z_m], [top.width_m + 0.36, 0.32, top.depth_m + 0.36], [0.0; 3], ECO_CREAM);
    push_roof_deck_and_parapet(&mut b, top, y_cursor, ECO_TERRACE_DECK, ECO_SAGE, ECO_CREAM);
    b.push_box_colored([top.offset_x_m - 1.4, y_cursor + 1.05, top.offset_z_m - 1.0], [5.4, 2.10, 4.2], [0.0; 3], ECO_SAGE);
    b.push_box_colored([top.offset_x_m - 1.4, y_cursor + 2.18, top.offset_z_m - 1.0], [5.7, 0.18, 4.5], [0.0; 3], ECO_CREAM);

    BusinessShellBuffers { opaque: b, glass }
}

// =================================================================================================
// 3. UrbanMidriseCream — Ref Bottom-Middle: Neoclassical Limestone Bank / Civic HQ + Cupola
// =================================================================================================
fn build_urban_midrise_cream(spec: &MultiFloorBuildingSpec) -> BusinessShellBuffers {
    let mut b = MeshBuffer::new();
    let mut glass = MeshBuffer::new();
    let hw = spec.base_width_m * 0.5;
    let hd = spec.base_depth_m * 0.5;
    let fy = spec.base_floor_y_m;

    push_base_plinth_and_ramp(&mut b, spec, CONCRETE_FOUNDATION, LOBBY_FLOOR_STONE);
    push_ground_wall_with_openings(
        &mut b, &mut glass, spec,
        NEOCLASS_STONE, BRONZE_DARK, NEOCLASS_TRIM, GLASS_BLUE,
        true, true, 0.0, None,
    );

    // Wide limestone front portico steps (portico shrubs & corner mini trees are emitted
    // separately via `exterior_accessories_for_spec`).
    b.push_box_colored([0.0, fy - 0.18, hd + 0.90], [spec.door_w_m + 5.6, 0.28, 1.80], [0.0; 3], CONCRETE_STEPS);
    b.push_box_colored([0.0, fy - 0.44, hd + 1.40], [spec.door_w_m + 6.0, 0.28, 1.10], [0.0; 3], CONCRETE_STEPS);

    // 4 fluted columns + triangular classical pediment portico on +Z (strictly outside ±2.0 m ramp!).
    let col_z = hd + 1.50;
    let col_h = spec.door_h_m + 0.80;
    let col_xs = [-4.15_f32, -2.35, 2.35, 4.15];
    for &cx in &col_xs {
        b.push_box_colored([cx, fy + 0.16, col_z], [0.68, 0.32, 0.68], [0.0; 3], NEOCLASS_TRIM);
        b.push_cylinder_colored([cx, fy + 0.32 + col_h * 0.5, col_z], 0.24, 0.29, col_h, 12, [0.0; 3], true, true, NEOCLASS_STONE, NEOCLASS_TRIM, 0.0);
        b.push_box_colored([cx, fy + 0.32 + col_h + 0.14, col_z], [0.72, 0.28, 0.72], [0.0; 3], NEOCLASS_TRIM);
    }
    let entab_y = fy + 0.32 + col_h + 0.52;
    b.push_box_colored([0.0, entab_y, hd + 0.95], [9.4, 0.52, 2.0], [0.0; 3], NEOCLASS_TRIM);
    let ped_base = entab_y + 0.26;
    let ped_peak = ped_base + 1.85;
    // Triangular pediment front & back faces + sloped roof caps.
    b.push_prism_triangle([-4.85, ped_base, hd + 1.98], [0.0, ped_peak, hd + 1.98], [4.85, ped_base, hd + 1.98], [0.0, 0.0, 1.0], NEOCLASS_STONE);
    b.push_prism_triangle([4.85, ped_base, hd - 0.04], [0.0, ped_peak, hd - 0.04], [-4.85, ped_base, hd - 0.04], [0.0, 0.0, -1.0], NEOCLASS_STONE);
    for side in [-1.0_f32, 1.0] {
        let ang = -side * (1.85_f32).atan2(4.85);
        b.push_box_colored([side * 2.48, (ped_base + ped_peak) * 0.5 + 0.06, hd + 0.97], [5.32, 0.22, 2.18], [0.0, 0.0, ang], NEOCLASS_TRIM);
    }

    // Main body upper stories (Floors 1 & 2).
    let main_tier = &spec.tiers[1];
    let y1_start = fy + spec.tiers[0].floor_height_m;
    b.push_box_colored([0.0, y1_start, 0.0], [spec.base_width_m + 0.48, 0.34, spec.base_depth_m + 0.48], [0.0; 3], NEOCLASS_TRIM);
    for fi in 0..main_tier.floor_count {
        let y0 = y1_start + fi as f32 * main_tier.floor_height_m;
        let y1 = y0 + main_tier.floor_height_m;
        push_rect_windowed_story(
            &mut b, &mut glass, main_tier, y0, y1, (5, 4), 1.25, 1.85, 0.85,
            NEOCLASS_STONE, BRONZE_DARK, NEOCLASS_TRIM, GLASS_BLUE, false, NEOCLASS_TRIM,
        );
    }
    // Corner pilasters & bold dentil cornice crowning Floor 2.
    let main_h = main_tier.floor_count as f32 * main_tier.floor_height_m;
    let main_top = y1_start + main_h;
    for (sx, sz) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        b.push_box_colored([sx * (hw - 0.12), y1_start + main_h * 0.5, sz * (hd - 0.12)], [0.68, main_h, 0.68], [0.0; 3], NEOCLASS_TRIM);
    }
    b.push_box_colored([0.0, main_top - 0.18, 0.0], [spec.base_width_m + 0.96, 0.46, spec.base_depth_m + 0.96], [0.0; 3], NEOCLASS_TRIM);
    push_cornice_brackets(&mut b, 0.0, 0.0, spec.base_width_m + 0.34, spec.base_depth_m + 0.34, main_top - 0.50, 0.95, NEOCLASS_ACCENT);

    // Stepped attic story (Floor 3) + balustrade ledge.
    let attic = &spec.tiers[2];
    push_setback_terrace_decks(
        &mut b, &mut glass, main_tier.outer_bounds_xz(), attic.outer_bounds_xz(),
        main_top, attic.slab_thick_m, NEOCLASS_STONE, NEOCLASS_TRIM, false,
    );
    push_rect_windowed_story(
        &mut b, &mut glass, attic, main_top, spec.roof_top_y_m, (4, 3), 1.30, 1.65, 0.85,
        NEOCLASS_STONE, BRONZE_DARK, NEOCLASS_TRIM, GLASS_BLUE, false, NEOCLASS_TRIM,
    );
    push_roof_deck_and_parapet(&mut b, attic, spec.roof_top_y_m, ROOF_GRAVEL, NEOCLASS_STONE, NEOCLASS_TRIM);

    // Ribbed blue domed glass skylight cupola seated strictly ABOVE the attic roof (zero ceiling clip!).
    let cup_x = attic.offset_x_m;
    let cup_z = attic.offset_z_m;
    let cup_y = spec.roof_top_y_m;
    let dome_base_y = cup_y + 0.80;
    let dome_r = 3.12;
    let dome_h = 2.28;
    b.push_cylinder_colored([cup_x, cup_y + 0.42, cup_z], 3.35, 3.55, 0.84, 12, [0.0; 3], true, true, NEOCLASS_STONE, NEOCLASS_TRIM, 0.0);
    glass.push_hemisphere_colored(
        [cup_x, dome_base_y, cup_z],
        dome_r,
        dome_h,
        12,
        5,
        Some(GLASS_CUPOLA),
        Some([0.24, 0.48, 0.68, 0.50]),
    );
    // Structural cream-bronze dome ribs (8 meridian arches + equatorial ring + finial).
    for i in 0..8 {
        let a = (i as f32 / 8.0) * TAU;
        let (sa, ca) = a.sin_cos();
        for seg in 0..4 {
            let p0 = (seg as f32 / 4.0) * FRAC_PI_2;
            let p1 = ((seg + 1) as f32 / 4.0) * FRAC_PI_2;
            let pm = (p0 + p1) * 0.5;
            let rx = cup_x + ca * (dome_r + 0.04) * pm.cos();
            let rz = cup_z + sa * (dome_r + 0.04) * pm.cos();
            let ry = dome_base_y + (dome_h + 0.02) * pm.sin();
            b.push_box_colored([rx, ry, rz], [0.16, 0.96, 0.16], [0.0, -a, pm], NEOCLASS_ACCENT);
        }
    }
    b.push_cylinder_colored([cup_x, dome_base_y + dome_h + 0.10, cup_z], 0.34, 0.54, 0.28, 10, [0.0; 3], true, true, NEOCLASS_TRIM, NEOCLASS_ACCENT, 0.0);

    BusinessShellBuffers { opaque: b, glass }
}

// =================================================================================================
// 4. MegaBlockArtDeco — Ref Top-Left: Art Deco Stepped Cream Sandstone Tower + Water Tower
// =================================================================================================
fn build_mega_block_art_deco(spec: &MultiFloorBuildingSpec) -> BusinessShellBuffers {
    let mut b = MeshBuffer::new();
    let mut glass = MeshBuffer::new();
    let hd = spec.base_depth_m * 0.5;
    let fy = spec.base_floor_y_m;

    push_base_plinth_and_ramp(&mut b, spec, CONCRETE_FOUNDATION, LOBBY_FLOOR_STONE);
    push_ground_wall_with_openings(
        &mut b, &mut glass, spec,
        DECO_SAND, BRONZE_DARK, DECO_CREAM, GLASS_BLUE,
        true, false, 0.0, None,
    );
    // Projecting cream Art Deco lobby marquee canopy above +Z entrance (entry shrubs and rooftop
    // wooden water tower are emitted separately via `exterior_accessories_for_spec`).
    let marq_y = fy + spec.door_h_m + 0.52;
    b.push_box_colored([0.0, marq_y, hd + 1.35], [spec.door_w_m + 2.6, 0.42, 2.75], [0.0; 3], DECO_CREAM);
    b.push_box_colored([0.0, marq_y + 0.25, hd + 1.35], [spec.door_w_m + 2.8, 0.12, 2.95], [0.0; 3], DECO_TRIM);
    b.push_box_colored([0.0, marq_y - 0.22, hd + 1.35], [spec.door_w_m + 2.1, 0.08, 2.25], [0.0; 3], LAMP_WARM);

    // Stepped ziggurat upper tiers with strong vertical Art Deco fluted pilasters.
    let mut y_cursor = fy + spec.tiers[0].floor_height_m;
    for idx in 1..spec.tiers.len() {
        let tier = &spec.tiers[idx];
        let prev = &spec.tiers[idx - 1];
        if idx > 1 {
            push_setback_terrace_decks(
                &mut b, &mut glass, prev.outer_bounds_xz(), tier.outer_bounds_xz(),
                y_cursor, tier.slab_thick_m, DECO_SAND, DECO_CREAM, false,
            );
        }
        let tier_y0 = y_cursor;
        let bays_x = ((tier.width_m / 3.1).round() as usize).clamp(3, 7);
        let bays_z = ((tier.depth_m / 3.1).round() as usize).clamp(3, 6);
        let win_w = (tier.width_m / bays_x as f32 * 0.50).clamp(1.0, 2.2);
        let win_h = (tier.clear_height_m * 0.62).clamp(1.6, 2.6);

        for fi in 0..tier.floor_count {
            let y0 = tier_y0 + fi as f32 * tier.floor_height_m;
            let y1 = y0 + tier.floor_height_m;
            push_rect_windowed_story(
                &mut b, &mut glass, tier, y0, y1, (bays_x, bays_z), win_w, win_h, 0.72,
                DECO_CREAM, BRONZE_DARK, DECO_SAND, GLASS_BLUE, false, DECO_SAND,
            );
        }
        let tier_h = tier.floor_count as f32 * tier.floor_height_m;
        let tier_cy = tier_y0 + tier_h * 0.5;
        let thw = tier.width_m * 0.5;
        let thd = tier.depth_m * 0.5;
        // Bold Art Deco vertical corner & bay pilasters giving signature stepped ribs.
        for (sx, sz) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            b.push_box_colored([tier.offset_x_m + sx * thw, tier_cy, tier.offset_z_m + sz * thd], [0.78, tier_h + 0.30, 0.78], [0.0; 3], DECO_TRIM);
        }
        for i in 1..bays_x {
            let px = tier.offset_x_m - thw + (i as f32 / bays_x as f32) * tier.width_m;
            for sz in [-1.0_f32, 1.0] {
                b.push_box_colored([px, tier_cy, tier.offset_z_m + sz * (thd + 0.14)], [0.46, tier_h, 0.30], [0.0; 3], DECO_SAND);
            }
        }
        for i in 1..bays_z {
            let pz = tier.offset_z_m - thd + (i as f32 / bays_z as f32) * tier.depth_m;
            for sx in [-1.0_f32, 1.0] {
                b.push_box_colored([tier.offset_x_m + sx * (thw + 0.14), tier_cy, pz], [0.30, tier_h, 0.46], [0.0; 3], DECO_SAND);
            }
        }
        // Stepped parapet belt trim crowning each tier.
        b.push_box_colored([tier.offset_x_m, tier_y0 + tier_h + 0.08, tier.offset_z_m], [tier.width_m + 0.55, 0.36, tier.depth_m + 0.55], [0.0; 3], DECO_TRIM);
        y_cursor += tier_h;
    }

    let top = spec.tiers.last().unwrap_or(&spec.tiers[0]);
    push_roof_deck_and_parapet(&mut b, top, y_cursor, DECO_SAND, DECO_CREAM, DECO_TRIM);

    BusinessShellBuffers { opaque: b, glass }
}

// =================================================================================================
// 5. MegaBlockGlass — Ref Top-Middle: Modern Curved Glass Office Tower + Garden Terrace
// =================================================================================================
fn build_mega_block_glass(spec: &MultiFloorBuildingSpec) -> BusinessShellBuffers {
    let mut b = MeshBuffer::new();
    let mut glass = MeshBuffer::new();
    let hd = spec.base_depth_m * 0.5;
    let fy = spec.base_floor_y_m;
    let ground = &spec.tiers[0];
    let r0 = ground.rounded_front_right_radius_m;

    push_base_plinth_and_ramp(&mut b, spec, CONCRETE_FOUNDATION, LOBBY_FLOOR_STONE);
    push_ground_wall_with_openings(
        &mut b, &mut glass, spec,
        GLASS_TOWER_WHITE, GLASS_TOWER_MULLION, GLASS_TOWER_SILVER, GLASS_TEAL,
        true, false, r0, None,
    );
    push_curved_front_right_corner(&mut b, &mut glass, ground, fy, 1, GLASS_TOWER_WHITE, GLASS_TOWER_MULLION, GLASS_TEAL);

    // Crisp projecting white lobby entrance canopy over +Z doorway (ground & terrace greenery
    // are emitted separately via `exterior_accessories_for_spec`).
    let can_y = fy + spec.door_h_m + 0.52;
    b.push_box_colored([0.0, can_y, hd + 1.20], [spec.door_w_m + 2.4, 0.24, 2.45], [0.0; 3], GLASS_TOWER_WHITE);

    let mut y_cursor = fy + ground.floor_height_m;
    for idx in 1..spec.tiers.len() {
        let tier = &spec.tiers[idx];
        let prev = &spec.tiers[idx - 1];
        if idx > 1 {
            // Iconic upper setback rooftop garden terrace deck & glass railings.
            push_setback_terrace_decks(
                &mut b, &mut glass, prev.outer_bounds_xz(), tier.outer_bounds_xz(),
                y_cursor, tier.slab_thick_m, ECO_TERRACE_DECK, GLASS_TOWER_WHITE, true,
            );
        }

        let r = tier.rounded_front_right_radius_m;
        let t = tier.wall_thick_m;
        let thw = tier.width_m * 0.5;
        let thd = tier.depth_m * 0.5;
        let ox = tier.offset_x_m;
        let oz = tier.offset_z_m;

        let front_len = (tier.width_m - r).max(2.0);
        let right_len = (tier.depth_m - r).max(2.0);
        let front_cx = ox - r * 0.5;
        let right_cz = oz - r * 0.5;

        for fi in 0..tier.floor_count {
            let y0 = y_cursor + fi as f32 * tier.floor_height_m;
            let y1 = y0 + tier.floor_height_m;
            let bays_f = ((front_len / 2.8).round() as usize).clamp(3, 7);
            let bays_r = ((right_len / 2.8).round() as usize).clamp(3, 7);
            let bays_b = ((tier.width_m / 2.8).round() as usize).clamp(4, 8);
            let bays_l = ((tier.depth_m / 2.8).round() as usize).clamp(4, 8);

            // Continuous glass curtain wall with crisp horizontal white spandrel bands & slim mullions.
            push_curtain_wall(&mut b, &mut glass, [front_cx, oz + thd - t * 0.5], [0.0, 1.0], [1.0, 0.0], front_len, t, y0, y1, bays_f, GLASS_TOWER_WHITE, GLASS_TOWER_MULLION, GLASS_TEAL);
            push_curtain_wall(&mut b, &mut glass, [ox, oz - thd + t * 0.5], [0.0, -1.0], [-1.0, 0.0], tier.width_m, t, y0, y1, bays_b, GLASS_TOWER_WHITE, GLASS_TOWER_MULLION, GLASS_TEAL);
            push_curtain_wall(&mut b, &mut glass, [ox + thw - t * 0.5, right_cz], [1.0, 0.0], [0.0, -1.0], right_len, t, y0, y1, bays_r, GLASS_TOWER_WHITE, GLASS_TOWER_MULLION, GLASS_TEAL);
            push_curtain_wall(&mut b, &mut glass, [ox - thw + t * 0.5, oz], [-1.0, 0.0], [0.0, 1.0], tier.depth_m - 2.0 * t, t, y0, y1, bays_l, GLASS_TOWER_WHITE, GLASS_TOWER_MULLION, GLASS_TEAL);
        }
        // Subtle vertical structural corner piers on the 3 square corners only (curved +X,+Z stays pure glass).
        let tier_h = tier.floor_count as f32 * tier.floor_height_m;
        let tier_cy = y_cursor + tier_h * 0.5;
        for (sx, sz) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (-1.0, 1.0)] {
            b.push_box_colored([ox + sx * (thw - 0.14), tier_cy, oz + sz * (thd - 0.14)], [0.56, tier_h, 0.56], [0.0; 3], GLASS_TOWER_WHITE);
        }
        push_curved_front_right_corner(&mut b, &mut glass, tier, y_cursor, tier.floor_count, GLASS_TOWER_WHITE, GLASS_TOWER_MULLION, GLASS_TEAL);
        y_cursor += tier.floor_count as f32 * tier.floor_height_m;
    }

    // White-trimmed roof deck & mechanical penthouse.
    let top = spec.tiers.last().unwrap_or(&spec.tiers[0]);
    push_roof_deck_and_parapet(&mut b, top, y_cursor, ROOF_GRAVEL, GLASS_TOWER_WHITE, GLASS_TOWER_SILVER);
    b.push_box_colored([top.offset_x_m - 1.2, y_cursor + 1.25, top.offset_z_m - 1.0], [7.2, 2.50, 5.8], [0.0; 3], GLASS_TOWER_WHITE);
    b.push_box_colored([top.offset_x_m - 1.2, y_cursor + 2.58, top.offset_z_m - 1.0], [7.6, 0.20, 6.2], [0.0; 3], GLASS_TOWER_SILVER);

    BusinessShellBuffers { opaque: b, glass }
}

// =================================================================================================
// 6. MegaBlockSlate — Ref Bottom-Right: Retro Slate-Blue & Terracotta-Trim Setback Tower + Helipad
// =================================================================================================
fn build_mega_block_slate(spec: &MultiFloorBuildingSpec) -> BusinessShellBuffers {
    let mut b = MeshBuffer::new();
    let mut glass = MeshBuffer::new();
    let fy = spec.base_floor_y_m;

    push_base_plinth_and_ramp(&mut b, spec, CONCRETE_FOUNDATION, LOBBY_FLOOR_STONE);
    push_ground_wall_with_openings(
        &mut b, &mut glass, spec,
        SLATE_TAN_BASE, SLATE_FRAME, SLATE_CORAL, GLASS_BLUE,
        true, false, 0.0, None,
    );

    // Lower podium body (Tier 1) + twin setback shoulder terraces + narrower upper shaft (Tier 2).
    // Entrance/cafe awnings, patio tables, ground/shoulder trees & shrubs, and rooftop antennas are
    // emitted separately via `exterior_accessories_for_spec`.
    let mut y_cursor = fy + spec.tiers[0].floor_height_m;
    b.push_box_colored([0.0, y_cursor, 0.0], [spec.base_width_m + 0.56, 0.36, spec.base_depth_m + 0.56], [0.0; 3], SLATE_CORAL);

    for idx in 1..spec.tiers.len() {
        let tier = &spec.tiers[idx];
        let prev = &spec.tiers[idx - 1];
        if idx > 1 {
            // Symmetric left & right shoulder terraces with terracotta coping.
            push_setback_terrace_decks(
                &mut b, &mut glass, prev.outer_bounds_xz(), tier.outer_bounds_xz(),
                y_cursor, tier.slab_thick_m, SLATE_BODY, SLATE_CORAL, false,
            );
        }

        let bays_x = ((tier.width_m / 3.4).round() as usize).clamp(3, 6);
        let bays_z = ((tier.depth_m / 3.4).round() as usize).clamp(3, 5);
        for fi in 0..tier.floor_count {
            let y0 = y_cursor + fi as f32 * tier.floor_height_m;
            let y1 = y0 + tier.floor_height_m;
            push_rect_windowed_story(
                &mut b, &mut glass, tier, y0, y1, (bays_x, bays_z),
                (tier.width_m / bays_x as f32 * 0.50).clamp(1.0, 2.0),
                (tier.clear_height_m * 0.58).clamp(1.6, 2.5),
                0.78, SLATE_BODY, SLATE_FRAME, SLATE_CORAL, GLASS_BLUE, false, SLATE_CORAL,
            );
        }
        let tier_top = y_cursor + tier.floor_count as f32 * tier.floor_height_m;
        // Bold warm terracotta/coral horizontal trim cornice band crowning each tier.
        b.push_box_colored([tier.offset_x_m, tier_top - 0.14, tier.offset_z_m], [tier.width_m + 0.68, 0.42, tier.depth_m + 0.68], [0.0; 3], SLATE_CORAL);
        y_cursor = tier_top;
    }

    let top = spec.tiers.last().unwrap_or(&spec.tiers[0]);
    push_roof_deck_and_parapet(&mut b, top, y_cursor, HELIPAD_DECK, SLATE_BODY, SLATE_CORAL);

    // Rooftop helipad ring + crisp 'H' marking + penthouse + twin thin antennas!
    let hx = top.offset_x_m;
    let hz = top.offset_z_m + 1.2;
    let heli_r = (top.width_m.min(top.depth_m) * 0.25).clamp(2.4, 4.0);
    let segs = 16usize;
    for s in 0..segs {
        let a = (s as f32 / segs as f32) * TAU;
        let (sa, ca) = a.sin_cos();
        b.push_box_colored([hx + ca * heli_r, y_cursor + 0.04, hz + sa * heli_r], [0.36, 0.06, (TAU * heli_r / segs as f32) * 1.12], [0.0, -a, 0.0], HELIPAD_MARK);
    }
    b.push_box_colored([hx - 0.95, y_cursor + 0.04, hz], [0.36, 0.06, 2.55], [0.0; 3], HELIPAD_MARK);
    b.push_box_colored([hx + 0.95, y_cursor + 0.04, hz], [0.36, 0.06, 2.55], [0.0; 3], HELIPAD_MARK);
    b.push_box_colored([hx, y_cursor + 0.04, hz], [2.25, 0.06, 0.36], [0.0; 3], HELIPAD_MARK);

    // Penthouse behind helipad (twin antennas emitted separately via `exterior_accessories_for_spec`).
    let ph_z = top.offset_z_m - top.depth_m * 0.26;
    b.push_box_colored([hx - 1.6, y_cursor + 1.15, ph_z], [4.6, 2.30, 3.6], [0.0; 3], SLATE_BODY);
    b.push_box_colored([hx - 1.6, y_cursor + 2.38, ph_z], [4.9, 0.20, 3.9], [0.0; 3], SLATE_CORAL);

    BusinessShellBuffers { opaque: b, glass }
}

// =================================================================================================
// Pure-Rust Unit Tests
// =================================================================================================
#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::buildings::{business_building_spec, skyline_tower_spec};

    fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
        [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
    }
    fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
        [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
    }
    fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
        a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
    }
    fn add3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
        [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
    }

    fn assert_cw_winding(label: &str, buf: &MeshBuffer) {
        assert!(!buf.indices.is_empty(), "{label} should not be empty");
        assert_eq!(buf.indices.len() % 3, 0, "{label} indices must be multiple of 3");
        for (ti, tri) in buf.indices.chunks_exact(3).enumerate() {
            let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
            let p0 = buf.positions[i0];
            let p1 = buf.positions[i1];
            let p2 = buf.positions[i2];
            let face = cross3(sub3(p1, p0), sub3(p2, p0));
            let avg_n = add3(add3(buf.normals[i0], buf.normals[i1]), buf.normals[i2]);
            let d = dot3(face, avg_n);
            assert!(d < -1e-6, "{label} tri {ti} not CW outward (dot={d})");
        }
    }

    #[test]
    fn all_six_business_specs_have_valid_stair_containment_and_slope() {
        for &style in BusinessBuildingStyle::ALL {
            let spec = business_building_spec(style);
            let (ix0, ix1, iz0, iz1) = spec.core_intersection_bounds_xz();
            let (sx0, sx1, sz0, sz1) = spec.stair_core.bounds_xz();
            assert!(
                sx0 >= ix0 + 0.05 && sx1 <= ix1 - 0.05 && sz0 >= iz0 + 0.05 && sz1 <= iz1 - 0.05,
                "{:?} stairwell {:?} escapes tier intersection {:?}",
                style,
                (sx0, sx1, sz0, sz1),
                (ix0, ix1, iz0, iz1)
            );
            for f in 0..spec.floor_count() {
                let slope = spec.stair_slope_deg(f);
                assert!(slope <= 32.0, "{:?} floor {f} slope {slope:.2} > 32 deg", style);
            }
            assert!(spec.floor_count() >= 4);
        }
    }

    /// Exact triangle-vs-AABB overlap test via Akenine-Möller Separating Axis Theorem.
    fn tri_overlaps_aabb(p0: [f32; 3], p1: [f32; 3], p2: [f32; 3], bmin: [f32; 3], bmax: [f32; 3]) -> bool {
        let center = [
            0.5 * (bmin[0] + bmax[0]),
            0.5 * (bmin[1] + bmax[1]),
            0.5 * (bmin[2] + bmax[2]),
        ];
        let ext = [
            0.5 * (bmax[0] - bmin[0]),
            0.5 * (bmax[1] - bmin[1]),
            0.5 * (bmax[2] - bmin[2]),
        ];
        let v0 = sub3(p0, center);
        let v1 = sub3(p1, center);
        let v2 = sub3(p2, center);
        // 3 box face axes.
        for k in 0..3 {
            let lo = v0[k].min(v1[k]).min(v2[k]);
            let hi = v0[k].max(v1[k]).max(v2[k]);
            if lo > ext[k] || hi < -ext[k] {
                return false;
            }
        }
        // 9 edge cross-product axes.
        let edges = [sub3(v1, v0), sub3(v2, v1), sub3(v0, v2)];
        let axes = [[1.0_f32, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        for e in &edges {
            for a in &axes {
                let axis = cross3(*e, *a);
                let len_sq = dot3(axis, axis);
                if len_sq < 1e-10 {
                    continue;
                }
                let q0 = dot3(v0, axis);
                let q1 = dot3(v1, axis);
                let q2 = dot3(v2, axis);
                let r = ext[0] * axis[0].abs() + ext[1] * axis[1].abs() + ext[2] * axis[2].abs();
                if q0.min(q1).min(q2) > r || q0.max(q1).max(q2) < -r {
                    return false;
                }
            }
        }
        // Triangle plane axis.
        let n = cross3(edges[0], edges[1]);
        let r = ext[0] * n[0].abs() + ext[1] * n[1].abs() + ext[2] * n[2].abs();
        let d = dot3(n, v0);
        d.abs() <= r
    }

    fn assert_buffer_clear_of_aabb(label: &str, buf: &MeshBuffer, bmin: [f32; 3], bmax: [f32; 3]) {
        for (ti, tri) in buf.indices.chunks_exact(3).enumerate() {
            let p0 = buf.positions[tri[0] as usize];
            let p1 = buf.positions[tri[1] as usize];
            let p2 = buf.positions[tri[2] as usize];
            assert!(
                !tri_overlaps_aabb(p0, p1, p2, bmin, bmax),
                "{label} tri {ti} ({p0:?}, {p1:?}, {p2:?}) blocks opening {bmin:?}..{bmax:?}"
            );
        }
    }

    fn assert_spec_visual_openings_clear(label: &str, spec: &MultiFloorBuildingSpec, bufs: &BusinessShellBuffers) {
        let eps = 0.05_f32;
        let hw = spec.base_width_m * 0.5;
        let hd = spec.base_depth_m * 0.5;
        let fy = spec.base_floor_y_m;
        let wt = spec.tiers[0].wall_thick_m;
        let door_min = [-spec.door_w_m * 0.5 + eps, fy + eps, hd - wt];
        let door_max = [spec.door_w_m * 0.5 - eps, fy + spec.door_h_m - eps, hd + 0.30];
        let vent_min = [-hw - 0.30, fy + eps, -spec.vent_w_m * 0.5 + eps];
        let vent_max = [-hw + wt, fy + spec.vent_h_m - eps, spec.vent_w_m * 0.5 - eps];

        assert_buffer_clear_of_aabb(&format!("{label}/opaque/door"), &bufs.opaque, door_min, door_max);
        assert_buffer_clear_of_aabb(&format!("{label}/glass/door"), &bufs.glass, door_min, door_max);
        assert_buffer_clear_of_aabb(&format!("{label}/opaque/vent"), &bufs.opaque, vent_min, vent_max);
        assert_buffer_clear_of_aabb(&format!("{label}/glass/vent"), &bufs.glass, vent_min, vent_max);

        // Verify zero opaque exterior trim bands cross in front of UrbanMidriseBrick's +Z or +X glass panes
        // (window outer face is hd / hw; mullions sit recessed at -0.18..-0.12 while bands sit at -0.03..+0.11).
        if spec.style == BusinessBuildingStyle::UrbanMidriseBrick {
            let ground_h = spec.tiers[0].clear_height_m + spec.tiers[0].slab_thick_m;
            let fx_left_w = (spec.base_width_m - spec.door_w_m) * 0.5;
            let fx_win_w = (fx_left_w * 0.62).min(2.6);
            let fx_sill = fy + (ground_h * 0.20).min(0.85);
            let fx_head = fx_sill + (ground_h * 0.58).min(2.5);
            let eps = 0.12_f32;
            for sx in [-1.0_f32, 1.0] {
                let cx = sx * (spec.door_w_m * 0.5 + fx_left_w * 0.5);
                assert_buffer_clear_of_aabb(
                    &format!("{label}/opaque/front_window_band"),
                    &bufs.opaque,
                    [cx - fx_win_w * 0.5 + eps, fx_sill + eps, hd - 0.05],
                    [cx + fx_win_w * 0.5 - eps, fx_head - eps, hd + 0.20],
                );
            }
            let inner_d = spec.base_depth_m - 2.0 * wt;
            let rx_step = inner_d / 2.0;
            let rx_win_w = (rx_step * 0.62).min(2.6);
            let rx_sill = fy + (ground_h * 0.18).min(0.82);
            let rx_head = rx_sill + (ground_h * 0.58).min(2.6);
            for i in 0..2 {
                let cz = -inner_d * 0.5 + (i as f32 + 0.5) * rx_step;
                assert_buffer_clear_of_aabb(
                    &format!("{label}/opaque/right_window_band_{i}"),
                    &bufs.opaque,
                    [hw - 0.05, rx_sill + eps, cz - rx_win_w * 0.5 + eps],
                    [hw + 0.20, rx_head - eps, cz + rx_win_w * 0.5 - eps],
                );
            }
        }
    }

    #[test]
    fn all_business_and_spire_visual_meshes_have_clear_doorway_and_vent() {
        for &style in BusinessBuildingStyle::ALL {
            let spec = business_building_spec(style);
            let bufs = build_business_shell_buffers(&spec);
            assert_spec_visual_openings_clear(&format!("{style:?}"), &spec, &bufs);
        }
        for (idx, style, w, h) in [
            (1, BusinessBuildingStyle::MegaBlockArtDeco, 24.0, 168.0),
            (2, BusinessBuildingStyle::MegaBlockGlass, 28.0, 122.0),
            (3, BusinessBuildingStyle::MegaBlockSlate, 26.0, 96.0),
        ] {
            let spec = skyline_tower_spec(idx, style, w, h);
            let bufs = build_business_shell_buffers(&spec);
            assert_spec_visual_openings_clear(&format!("spire_{idx}_{style:?}"), &spec, &bufs);
        }
    }

    #[test]
    fn all_six_business_shells_have_cw_winding_glass_and_reasonable_budgets() {
        for &style in BusinessBuildingStyle::ALL {
            let spec = business_building_spec(style);
            let bufs = build_business_shell_buffers(&spec);
            assert_cw_winding(&format!("{style:?}/opaque"), &bufs.opaque);
            assert_cw_winding(&format!("{style:?}/glass"), &bufs.glass);
            let tris = bufs.opaque.triangle_count();
            let max_tris = if style.is_midrise() { 14_000 } else { 28_000 };
            assert!(tris > 400 && tris <= max_tris, "{style:?} opaque tris {tris} out of budget [400..={max_tris}]");
            assert!(bufs.glass.triangle_count() >= 100, "{style:?} missing glass glazing");

            let (amin, amax) = bufs.opaque.aabb().expect("opaque aabb");
            assert!(amin[1] <= spec.foundation_bottom_y_m + 0.05, "{style:?} foundation too shallow");
            assert!(amax[1] >= spec.roof_top_y_m, "{style:?} roof shorter than spec");
            let ramp_slope_deg = (spec.base_floor_y_m - spec.ramp_bottom_y_m)
                .atan2(spec.ramp_depth_m)
                .to_degrees();
            assert!(ramp_slope_deg < 31.0, "{style:?} ramp slope {ramp_slope_deg:.2} deg >= 31 deg");
            let cols = build_building_shell_colliders(&spec);
            let ramp_col = cols.iter().find(|c| c.name == "EntryRamp").expect("EntryRamp collider");
            let expected_pitch = (spec.base_floor_y_m - spec.ramp_bottom_y_m).atan2(spec.ramp_depth_m);
            assert!(
                (ramp_col.rot_yxz_rad[0] - expected_pitch).abs() < 1e-4,
                "{style:?} EntryRamp pitch mismatch"
            );
            assert!(
                (ramp_col.size_m[2] - (spec.base_floor_y_m - spec.ramp_bottom_y_m).hypot(spec.ramp_depth_m)).abs() < 1e-4,
                "{style:?} EntryRamp length mismatch"
            );

            if style == BusinessBuildingStyle::UrbanMidriseCream {
                // Cupola skylight glass above the attic ceiling must never poke into Floor 3.
                for p in &bufs.glass.positions {
                    let r = p[0].hypot(p[2] + 0.20);
                    if r < 3.2 && p[1] > spec.floor_y_m(3) + 2.2 {
                        assert!(
                            p[1] >= spec.roof_top_y_m + 0.70,
                            "bank cupola glass vertex {p:?} clips below roof_top_y_m={}",
                            spec.roof_top_y_m
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn shell_colliders_are_hollow_with_no_upper_solid_and_open_door_vent() {
        for &style in BusinessBuildingStyle::ALL {
            let spec = business_building_spec(style);
            let cols = build_building_shell_colliders(&spec);
            assert!(cols.iter().any(|c| c.name == "PlinthFloor"));
            assert!(cols.iter().any(|c| c.name == "EntryRamp"));
            assert!(cols.iter().any(|c| c.name == "RoofCap"));
            assert!(cols.iter().all(|c| !c.name.contains("UpperSolid")), "{style:?} contains forbidden UpperSolid");

            // Probe center of Floor 0 doorway (+Z) and -X vent and every floor's interior center:
            let hd = spec.base_depth_m * 0.5;
            let hw = spec.base_width_m * 0.5;
            let door_pt = [0.0, spec.base_floor_y_m + 1.0, hd - 0.20];
            let vent_pt = [-hw + 0.20, spec.base_floor_y_m + 0.45, 0.0];
            for c in &cols {
                if c.rot_yxz_rad != [0.0; 3] {
                    continue;
                }
                let hits = |pt: [f32; 3]| -> bool {
                    (0..3).all(|k| (pt[k] - c.center_m[k]).abs() < c.size_m[k] * 0.5 - 0.01)
                };
                assert!(!hits(door_pt), "{style:?} collider {} blocks +Z doorway", c.name);
                assert!(!hits(vent_pt), "{style:?} collider {} blocks -X vent", c.name);
                for f in 0..spec.floor_count() {
                    let pt = [spec.stair_core.center_x_m, spec.floor_y_m(f) + 1.2, spec.stair_core.center_z_m];
                    assert!(!hits(pt), "{style:?} collider {} blocks interior stairwell on floor {f}", c.name);
                }
            }
        }
    }

    #[test]
    fn skyline_spire_specs_scale_and_build_cleanly() {
        let samples = [
            (1, BusinessBuildingStyle::MegaBlockArtDeco, 24.0, 168.0),
            (2, BusinessBuildingStyle::MegaBlockGlass, 28.0, 122.0),
            (3, BusinessBuildingStyle::MegaBlockSlate, 26.0, 96.0),
        ];
        for (idx, style, w, h) in samples {
            let spec = skyline_tower_spec(idx, style, w, h);
            assert!(spec.is_skyline_spire);
            assert!(spec.stair_core.has_express_climb_core);
            assert!(spec.floor_count() >= 18);
            assert!((spec.roof_top_y_m - h).abs() <= 4.0, "{style:?} roof {} far from target {h}", spec.roof_top_y_m);

            let (ix0, ix1, iz0, iz1) = spec.core_intersection_bounds_xz();
            let (sx0, sx1, sz0, sz1) = spec.stair_core.bounds_xz();
            assert!(sx0 >= ix0 + 0.05 && sx1 <= ix1 - 0.05 && sz0 >= iz0 + 0.05 && sz1 <= iz1 - 0.05);

            let bufs = build_business_shell_buffers(&spec);
            assert_cw_winding(&format!("spire_{idx}/opaque"), &bufs.opaque);
            assert_cw_winding(&format!("spire_{idx}/glass"), &bufs.glass);
            let cols = build_building_shell_colliders(&spec);
            assert!(cols.iter().all(|c| !c.name.contains("UpperSolid")));
            let ramp_slope_deg = (spec.base_floor_y_m - spec.ramp_bottom_y_m)
                .atan2(spec.ramp_depth_m)
                .to_degrees();
            assert!(ramp_slope_deg < 31.0, "spire_{idx} ramp slope {ramp_slope_deg:.2} deg >= 31 deg");
            let ramp_col = cols.iter().find(|c| c.name == "EntryRamp").expect("spire EntryRamp");
            assert!(
                (ramp_col.rot_yxz_rad[0] - (spec.base_floor_y_m - spec.ramp_bottom_y_m).atan2(spec.ramp_depth_m)).abs() < 1e-4
            );
        }
    }

    #[test]
    fn exterior_accessories_cover_every_business_style_and_skyline_spire_with_valid_bounds() {
        let count_kind = |accs: &[ExteriorAccessoryPlacement], k: ExteriorAccessoryKind| -> usize {
            accs.iter().filter(|a| a.kind == k).count()
        };

        let expected: [(BusinessBuildingStyle, usize); 6] = [
            (BusinessBuildingStyle::UrbanMidriseBrick, 8),
            (BusinessBuildingStyle::UrbanMidriseEco, 13),
            (BusinessBuildingStyle::UrbanMidriseCream, 4),
            (BusinessBuildingStyle::MegaBlockArtDeco, 3),
            (BusinessBuildingStyle::MegaBlockGlass, 11),
            (BusinessBuildingStyle::MegaBlockSlate, 15),
        ];

        for (style, expected_len) in expected {
            let spec = business_building_spec(style);
            let accs = exterior_accessories_for_spec(&spec);
            assert_eq!(
                accs.len(),
                expected_len,
                "{style:?} expected {expected_len} exterior accessories, got {}",
                accs.len()
            );
            for (idx, a) in accs.iter().enumerate() {
                assert!(
                    a.pos_m.iter().all(|v| v.is_finite())
                        && a.yaw_rad.is_finite()
                        && a.scale.is_finite()
                        && a.scale > 0.0,
                    "{style:?}[{idx}] invalid accessory {a:?}"
                );
                assert!(
                    a.pos_m[1] >= -1e-4 && a.pos_m[1] <= spec.roof_top_y_m + 3.0,
                    "{style:?}[{idx}] y={} outside [0, {}]",
                    a.pos_m[1],
                    spec.roof_top_y_m + 3.0
                );
                assert!(
                    a.pos_m[0].abs() <= spec.base_width_m * 0.5 + 2.5
                        && a.pos_m[2].abs() <= spec.base_depth_m * 0.5 + 2.5,
                    "{style:?}[{idx}] pos {:?} outside lot envelope",
                    a.pos_m
                );
            }
        }

        // Exact key-item spot checks matching previously baked geometry:
        let brick = exterior_accessories_for_spec(&business_building_spec(
            BusinessBuildingStyle::UrbanMidriseBrick,
        ));
        assert_eq!(count_kind(&brick, ExteriorAccessoryKind::WallSconceGlobe), 2);
        assert_eq!(count_kind(&brick, ExteriorAccessoryKind::PottedMiniTree), 2);
        assert_eq!(count_kind(&brick, ExteriorAccessoryKind::AwningStripedTan), 2);
        assert_eq!(count_kind(&brick, ExteriorAccessoryKind::RooftopHvacUnit), 1);
        assert_eq!(count_kind(&brick, ExteriorAccessoryKind::RooftopHvacUnitSmall), 1);

        let deco = exterior_accessories_for_spec(&business_building_spec(
            BusinessBuildingStyle::MegaBlockArtDeco,
        ));
        assert_eq!(count_kind(&deco, ExteriorAccessoryKind::RooftopWaterTower), 1);
        assert_eq!(count_kind(&deco, ExteriorAccessoryKind::PottedShrub), 2);

        let slate = exterior_accessories_for_spec(&business_building_spec(
            BusinessBuildingStyle::MegaBlockSlate,
        ));
        assert_eq!(count_kind(&slate, ExteriorAccessoryKind::CafeBistroTable), 3);
        assert_eq!(count_kind(&slate, ExteriorAccessoryKind::AwningStripedCoralFront), 1);
        assert_eq!(count_kind(&slate, ExteriorAccessoryKind::AwningStripedCoralSide), 1);
        assert_eq!(count_kind(&slate, ExteriorAccessoryKind::RooftopAntenna), 1);
        assert_eq!(count_kind(&slate, ExteriorAccessoryKind::RooftopAntennaShort), 1);

        // Verify all 9 skyline spire configurations keep unit scale on collidables and 1.5x on non-collidable antennas.
        for i in 1..=9 {
            let style = match (i - 1) % 3 {
                0 => BusinessBuildingStyle::MegaBlockArtDeco,
                1 => BusinessBuildingStyle::MegaBlockGlass,
                _ => BusinessBuildingStyle::MegaBlockSlate,
            };
            let spec = skyline_tower_spec(i, style, 26.0, 120.0);
            let accs = exterior_accessories_for_spec(&spec);
            assert!(!accs.is_empty(), "spire {i} ({style:?}) should emit exterior accessories");
            for a in &accs {
                assert!(
                    a.pos_m.iter().all(|v| v.is_finite())
                        && a.yaw_rad.is_finite()
                        && a.scale > 0.0
                        && a.pos_m[1] >= -1e-4
                        && a.pos_m[1] <= spec.roof_top_y_m + 3.0
                );
            }
            if style == BusinessBuildingStyle::MegaBlockArtDeco {
                let wt = accs
                    .iter()
                    .find(|a| a.kind == ExteriorAccessoryKind::RooftopWaterTower)
                    .expect("art deco spire must emit rooftop water tower");
                assert!((wt.scale - 1.0).abs() < 1e-5);
                assert!((wt.pos_m[1] - spec.roof_top_y_m).abs() < 1e-4);
            }
            if style == BusinessBuildingStyle::MegaBlockSlate {
                let tall = accs
                    .iter()
                    .find(|a| a.kind == ExteriorAccessoryKind::RooftopAntenna)
                    .expect("slate spire tall antenna");
                let short = accs
                    .iter()
                    .find(|a| a.kind == ExteriorAccessoryKind::RooftopAntennaShort)
                    .expect("slate spire short antenna");
                assert!((tall.scale - 1.5).abs() < 1e-5);
                assert!((short.scale - 1.5).abs() < 1e-5);
            }
        }
    }
}
