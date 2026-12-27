//! Canonical multi-floor business building specifications and shared subsystem registry.
//!
//! Pure-Rust (Godot-free) data specs drive all three building subsystems from a single source of
//! truth:
//! - [`exterior_meshes`]: hollow multi-floor exterior `MeshBuffer`s and `ShellCollision` boxes.
//! - [`elevator`]: continuous vertical elevator hoistway shafts, cutouts, and doorway facades.
//! - [`elevator_sim`]: fixed-tick elevator cab kinematics, doors, safety sensor, and requests.
//! - [`stairwell`]: continuous switchback stairwell cores stacked inside the tier intersection.
//! - [`streaming_policy`]: distance + vertical sliding-window floor streaming scheduler.
//!
//! Coordinate convention (building-local meters):
//! - `X` spans `[-base_width_m / 2, +base_width_m / 2]`, `Z` spans `[-base_depth_m / 2, +base_depth_m / 2]`.
//! - `+Z` holds the main ground-floor entrance doorway; `-X` holds the ferret crawl vent at `z = 0`.
//! - `Y = 0.0` sits at nominal lot terrain grade; plinth skirts sink to `foundation_bottom_y_m`.

pub mod elevator;
pub mod elevator_sim;
pub mod exterior_meshes;
pub mod stairwell;
pub mod streaming_policy;

pub use elevator::ElevatorCoreSpec;

use crate::world::mesh_batch::MeshBuffer;
use crate::world::mesh_cache::{DistrictShellCavity, MEGA_BLOCK_CAVITY, URBAN_MIDRISE_CAVITY};

/// Ground-floor wall-to-slab thickness for all mid-rise commercial buildings (meters).
pub const MIDRISE_SLAB_THICK_M: f32 = 0.30;
/// Upper-story clear ceiling height for all mid-rise commercial buildings (meters).
pub const MIDRISE_UPPER_CLEAR_H_M: f32 = 3.45;
/// Realized floor count for `UrbanMidrise*` business buildings.
pub const MIDRISE_FLOOR_COUNT: usize = 4;

/// Slab thickness for `MegaBlock*` and `SkylineTower` buildings (meters).
pub const HIGHRISE_SLAB_THICK_M: f32 = 0.35;
/// Default floor-to-floor height for upper tiers on parameterized skyline spires (meters).
pub const SPIRE_UPPER_FLOOR_H_M: f32 = 4.40;
/// Upper-story clear ceiling height for `MegaBlockArtDeco` and `MegaBlockSlate` (meters).
pub const MEGA_UPPER_CLEAR_H_M: f32 = 4.10;
/// Upper-story clear ceiling height for `MegaBlockGlass` (meters).
pub const MEGA_GLASS_UPPER_CLEAR_H_M: f32 = 4.00;
/// Minimum floor count at which a building includes an express vertical ferret climb core.
pub const EXPRESS_CORE_FLOOR_THRESHOLD: usize = 12;

/// Minimum clear width of a single stairwell flight (meters).
pub const STAIR_FLIGHT_WIDTH_M: f32 = 1.40;
/// Divider gap separating opposing flights in a switchback stairwell core (meters).
pub const STAIR_DIVIDER_GAP_M: f32 = 0.20;
/// Minimum landing depth at both ends of a switchback stairwell core (meters).
pub const STAIR_LANDING_DEPTH_M: f32 = 1.40;
/// Maximum allowed stairwell flight slope (degrees) for smooth ferret traversal.
pub const STAIR_MAX_SLOPE_DEG: f32 = 32.0;

/// Minimum exterior foundation sink below local `y = 0` grade (meters).
pub const DEFAULT_FOUNDATION_BOTTOM_Y_M: f32 = -4.20;
/// Deeper podium foundation sink for tall skyline spires resting on sloped blocks (meters).
pub const SPIRE_FOUNDATION_BOTTOM_Y_M: f32 = -5.00;

/// Canonical architectural styles for all 6 multi-floor business buildings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BusinessBuildingStyle {
    /// Ref Top-Right: Classic Red Brick Loft (4 realized floors, ~16.5 m).
    UrbanMidriseBrick,
    /// Ref Bottom-Left: Eco-Modern Cantilevered Green Terrace Office (4 realized floors, ~16.2 m).
    UrbanMidriseEco,
    /// Ref Bottom-Middle: Neoclassical Limestone Bank / Civic HQ (4 realized floors + glass cupola).
    UrbanMidriseCream,
    /// Ref Top-Left: Art Deco Stepped Cream Sandstone Tower (8 floors on MegaBlock; ziggurat spire).
    MegaBlockArtDeco,
    /// Ref Top-Middle: Modern Curved Glass Office Tower (9 floors on MegaBlock; curved glass spire).
    MegaBlockGlass,
    /// Ref Bottom-Right: Retro Slate-Blue & Terracotta-Trim Setback Tower (8 floors; helipad spire).
    MegaBlockSlate,
}

impl BusinessBuildingStyle {
    /// Exhaustive list of all 6 canonical business building styles.
    pub const ALL: &'static [Self] = &[
        Self::UrbanMidriseBrick,
        Self::UrbanMidriseEco,
        Self::UrbanMidriseCream,
        Self::MegaBlockArtDeco,
        Self::MegaBlockGlass,
        Self::MegaBlockSlate,
    ];

    /// The 3 mid-rise styles (`13.0 × 11.0 m` footprint).
    pub const MIDRISE_STYLES: &'static [Self] = &[
        Self::UrbanMidriseBrick,
        Self::UrbanMidriseEco,
        Self::UrbanMidriseCream,
    ];

    /// The 3 high-rise / skyline styles (`22.0 × 19.0 m` podium or parameterized spire).
    pub const HIGHRISE_STYLES: &'static [Self] = &[
        Self::MegaBlockArtDeco,
        Self::MegaBlockGlass,
        Self::MegaBlockSlate,
    ];

    /// Stable snake_case asset slug matching `.tscn` and interior floor template filenames.
    pub const fn slug(self) -> &'static str {
        match self {
            Self::UrbanMidriseBrick => "urban_midrise_brick",
            Self::UrbanMidriseEco => "urban_midrise_eco",
            Self::UrbanMidriseCream => "urban_midrise_cream",
            Self::MegaBlockArtDeco => "mega_block_art_deco",
            Self::MegaBlockGlass => "mega_block_glass",
            Self::MegaBlockSlate => "mega_block_slate",
        }
    }

    /// Stable PascalCase root node name for baked building prefabs.
    pub const fn node_name(self) -> &'static str {
        match self {
            Self::UrbanMidriseBrick => "UrbanMidriseBrick",
            Self::UrbanMidriseEco => "UrbanMidriseEco",
            Self::UrbanMidriseCream => "UrbanMidriseCream",
            Self::MegaBlockArtDeco => "MegaBlockArtDeco",
            Self::MegaBlockGlass => "MegaBlockGlass",
            Self::MegaBlockSlate => "MegaBlockSlate",
        }
    }

    /// Baked catalogue shell resource path under `res://scenes/catalog/buildings/`.
    pub const fn scene_path_res(self) -> &'static str {
        match self {
            Self::UrbanMidriseBrick => "res://scenes/catalog/buildings/urban_midrise_brick.tscn",
            Self::UrbanMidriseEco => "res://scenes/catalog/buildings/urban_midrise_eco.tscn",
            Self::UrbanMidriseCream => "res://scenes/catalog/buildings/urban_midrise_cream.tscn",
            Self::MegaBlockArtDeco => "res://scenes/catalog/buildings/mega_block_art_deco.tscn",
            Self::MegaBlockGlass => "res://scenes/catalog/buildings/mega_block_glass.tscn",
            Self::MegaBlockSlate => "res://scenes/catalog/buildings/mega_block_slate.tscn",
        }
    }

    /// Returns `true` for `13.0 × 11.0 m` mid-rise commercial styles.
    pub const fn is_midrise(self) -> bool {
        matches!(
            self,
            Self::UrbanMidriseBrick | Self::UrbanMidriseEco | Self::UrbanMidriseCream
        )
    }

    /// Returns `true` for `22.0 × 19.0 m` high-rise styles.
    pub const fn is_megablock(self) -> bool {
        !self.is_midrise()
    }

    /// Returns `true` for styles that scale to full `SKYLINE_SPIRES` dimensions.
    pub const fn supports_skyline_spire(self) -> bool {
        self.is_megablock()
    }

    /// Returns the canonical non-spire `MultiFloorBuildingSpec` for this style.
    pub fn base_spec(self) -> MultiFloorBuildingSpec {
        business_building_spec(self)
    }
}

/// Geometry and floor stacking specification for one contiguous exterior footprint tier.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FloorTierSpec {
    /// Zero-based index into `MultiFloorBuildingSpec::tiers`.
    pub tier_index: usize,
    /// First floor index (inclusive, 0-based) belonging to this tier.
    pub start_floor: usize,
    /// Number of realized floors stacked inside this tier.
    pub floor_count: usize,
    /// Outer X width of this tier (meters).
    pub width_m: f32,
    /// Outer Z depth of this tier (meters).
    pub depth_m: f32,
    /// Local X center offset of this tier relative to the building origin (meters).
    pub offset_x_m: f32,
    /// Local Z center offset of this tier relative to the building origin (meters).
    pub offset_z_m: f32,
    /// Perimeter wall thickness of this tier (meters).
    pub wall_thick_m: f32,
    /// Floor-to-floor vertical pitch (`clear_height_m + slab_thick_m`, meters).
    pub floor_height_m: f32,
    /// Usable interior clear ceiling height inside each floor of this tier (meters).
    pub clear_height_m: f32,
    /// Structural slab thickness separating consecutive floors in this tier (meters).
    pub slab_thick_m: f32,
    /// Corner curve radius on the front-right (`+X, +Z`) corner in meters (`0.0` for square corners).
    pub rounded_front_right_radius_m: f32,
}

impl FloorTierSpec {
    /// Exclusive upper floor index (`start_floor + floor_count`).
    #[inline]
    pub const fn end_floor(&self) -> usize {
        self.start_floor + self.floor_count
    }

    /// Clear interior X span between left and right inner wall faces (meters).
    #[inline]
    pub fn inner_width_m(&self) -> f32 {
        self.width_m - 2.0 * self.wall_thick_m
    }

    /// Clear interior Z span between back and front inner wall faces (meters).
    #[inline]
    pub fn inner_depth_m(&self) -> f32 {
        self.depth_m - 2.0 * self.wall_thick_m
    }

    /// Outer axis-aligned XZ bounds `(min_x, max_x, min_z, max_z)` in building-local meters.
    #[inline]
    pub fn outer_bounds_xz(&self) -> (f32, f32, f32, f32) {
        let hw = self.width_m * 0.5;
        let hd = self.depth_m * 0.5;
        (
            self.offset_x_m - hw,
            self.offset_x_m + hw,
            self.offset_z_m - hd,
            self.offset_z_m + hd,
        )
    }

    /// Usable interior axis-aligned XZ bounds `(min_x, max_x, min_z, max_z)` in building-local meters.
    #[inline]
    pub fn inner_bounds_xz(&self) -> (f32, f32, f32, f32) {
        let hw = self.inner_width_m() * 0.5;
        let hd = self.inner_depth_m() * 0.5;
        (
            self.offset_x_m - hw,
            self.offset_x_m + hw,
            self.offset_z_m - hd,
            self.offset_z_m + hd,
        )
    }
}

/// Vertical switchback stairwell shaft specification shared across all floors of a building.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StairCoreSpec {
    /// Building-local X center of the stairwell shaft (meters).
    pub center_x_m: f32,
    /// Building-local Z center of the stairwell shaft (meters).
    pub center_z_m: f32,
    /// Total outer shaft X width including both flights and divider gap (meters).
    pub width_m: f32,
    /// Total outer shaft Z depth including flight run and both end landings (meters).
    pub depth_m: f32,
    /// Clear traversable width per stair flight (meters, `>= STAIR_FLIGHT_WIDTH_M`).
    pub flight_width_m: f32,
    /// Clear depth of lower entry and upper mid-landing platforms (meters).
    pub landing_depth_m: f32,
    /// Whether the building also houses an express vertical ferret climb/launch shaft.
    pub has_express_climb_core: bool,
}

impl StairCoreSpec {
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

    /// Horizontal run length of a single flight between landings (meters).
    #[inline]
    pub fn flight_run_m(&self) -> f32 {
        (self.depth_m - 2.0 * self.landing_depth_m).max(0.0)
    }
}

/// Axis-aligned or YXZ-rotated collider box emitted by the canonical shell collider builder.
#[derive(Debug, Clone, PartialEq)]
pub struct BuildingColliderBox {
    /// Descriptive collider child node name under `ShellCollision`.
    pub name: String,
    /// Box center in building-local meters.
    pub center_m: [f32; 3],
    /// Full box dimensions `(size_x, size_y, size_z)` in meters.
    pub size_m: [f32; 3],
    /// Rotation in Godot `EulerOrder::YXZ` radians (`[rx, ry, rz]`).
    pub rot_yxz_rad: [f32; 3],
}

/// Separated opaque and translucent glass exterior mesh buffers for a business building shell.
#[derive(Debug, Clone, Default)]
pub struct BusinessShellBuffers {
    /// Opaque `VertexColorLit` architectural shell (`ShellMesh`).
    pub opaque: MeshBuffer,
    /// Translucent glazed windows, curtain walls, and skylights (`ShellGlassMesh`).
    pub glass: MeshBuffer,
}

/// Complete canonical specification for a hollow multi-floor business building or skyline spire.
#[derive(Debug, Clone, PartialEq)]
pub struct MultiFloorBuildingSpec {
    /// Architectural style variant.
    pub style: BusinessBuildingStyle,
    /// Unique asset/metadata slug (`"urban_midrise_brick"`, `"skyline_tower_01"`, ...).
    pub slug: String,
    /// `true` when parameterized from `SKYLINE_SPIRES` rather than a standard district prefab.
    pub is_skyline_spire: bool,
    /// Ground-tier outer X width (meters).
    pub base_width_m: f32,
    /// Ground-tier outer Z depth (meters).
    pub base_depth_m: f32,
    /// Walkable elevation of Floor 0 interior surface in local space (meters).
    pub base_floor_y_m: f32,
    /// Bottom elevation of foundation plinth skirt (meters, negative to seat on slopes).
    pub foundation_bottom_y_m: f32,
    /// Elevation of the top main roof deck (excluding ornaments, meters).
    pub roof_top_y_m: f32,
    /// Maximum height including cupola, water tower, penthouse, or antennas (meters).
    pub ornament_top_y_m: f32,
    /// Front `+Z` doorway clear width on Floor 0 (meters).
    pub door_w_m: f32,
    /// Front `+Z` doorway clear height on Floor 0 (meters).
    pub door_h_m: f32,
    /// Left `-X` ferret crawl vent clear width on Floor 0 (meters).
    pub vent_w_m: f32,
    /// Left `-X` ferret crawl vent clear height on Floor 0 (meters).
    pub vent_h_m: f32,
    /// Horizontal depth of the sloped front entry ramp outside `+Z` (meters).
    pub ramp_depth_m: f32,
    /// Bottom elevation of the front entry ramp toe (meters).
    pub ramp_bottom_y_m: f32,
    /// Ordered floor footprint tiers from ground (`0`) to crown.
    pub tiers: Vec<FloorTierSpec>,
    /// Continuous stairwell core stacked identically through every floor.
    pub stair_core: StairCoreSpec,
    /// Continuous vertical elevator hoistway core stacked identically through every floor.
    pub elevator_core: ElevatorCoreSpec,
    /// Whether this building allows dynamic `InteriorFillLight` / `InteriorProbe` activation.
    pub allow_interior_lights: bool,
}

impl MultiFloorBuildingSpec {
    /// Total number of realized floors stacked across all tiers.
    #[inline]
    pub fn floor_count(&self) -> usize {
        self.tiers.iter().map(|t| t.floor_count).sum()
    }

    /// Returns the `FloorTierSpec` owning `floor_index`, or `None` if out of range.
    pub fn tier_for_floor(&self, floor_index: usize) -> Option<&FloorTierSpec> {
        self.tiers
            .iter()
            .find(|t| floor_index >= t.start_floor && floor_index < t.end_floor())
    }

    /// Returns the walkable interior floor surface Y elevation of `floor_index` in local meters.
    pub fn floor_y_m(&self, floor_index: usize) -> f32 {
        let mut y = self.base_floor_y_m;
        for tier in &self.tiers {
            if floor_index < tier.start_floor {
                break;
            }
            if floor_index < tier.end_floor() {
                return y + (floor_index - tier.start_floor) as f32 * tier.floor_height_m;
            }
            y += tier.floor_count as f32 * tier.floor_height_m;
        }
        y
    }

    /// Returns local Y floor elevations for every realized floor `0..floor_count()`.
    pub fn floor_heights_m(&self) -> Vec<f32> {
        let count = self.floor_count();
        let mut out = Vec::with_capacity(count);
        let mut y = self.base_floor_y_m;
        for tier in &self.tiers {
            for _ in 0..tier.floor_count {
                out.push(y);
                y += tier.floor_height_m;
            }
        }
        out
    }

    /// Returns the underside ceiling elevation (`floor_y + clear_height_m`) of `floor_index`.
    pub fn floor_ceiling_y_m(&self, floor_index: usize) -> f32 {
        let clear = self
            .tier_for_floor(floor_index)
            .map_or(MIDRISE_UPPER_CLEAR_H_M, |t| t.clear_height_m);
        self.floor_y_m(floor_index) + clear
    }

    /// Returns the bounding circle radius of the ground footprint in XZ meters.
    #[inline]
    pub fn footprint_radius_m(&self) -> f32 {
        0.5 * self.base_width_m.hypot(self.base_depth_m)
    }

    /// Returns the intersection `(min_x, max_x, min_z, max_z)` of every tier's usable interior.
    pub fn core_intersection_bounds_xz(&self) -> (f32, f32, f32, f32) {
        let mut iter = self.tiers.iter();
        let Some(first) = iter.next() else {
            return (0.0, 0.0, 0.0, 0.0);
        };
        let (mut min_x, mut max_x, mut min_z, mut max_z) = first.inner_bounds_xz();
        for tier in iter {
            let (tx0, tx1, tz0, tz1) = tier.inner_bounds_xz();
            min_x = min_x.max(tx0);
            max_x = max_x.min(tx1);
            min_z = min_z.max(tz0);
            max_z = max_z.min(tz1);
        }
        (min_x, max_x, min_z, max_z)
    }

    /// Returns the ground-floor `DistrictShellCavity` matching this building's Floor 0 shell.
    pub fn cavity(&self) -> DistrictShellCavity {
        let ground = self.tiers.first();
        let wall_thick_m = ground.map_or(URBAN_MIDRISE_CAVITY.wall_thick_m, |t| t.wall_thick_m);
        let clear_height_m = ground.map_or(URBAN_MIDRISE_CAVITY.clear_height_m, |t| t.clear_height_m);
        DistrictShellCavity {
            width_m: self.base_width_m,
            depth_m: self.base_depth_m,
            wall_thick_m,
            floor_y_m: self.base_floor_y_m,
            clear_height_m,
            door_w_m: self.door_w_m,
            door_h_m: self.door_h_m,
            vent_w_m: self.vent_w_m,
            vent_h_m: self.vent_h_m,
            ramp_depth_m: self.ramp_depth_m,
            ramp_bottom_y_m: self.ramp_bottom_y_m,
            foundation_bottom_y_m: self.foundation_bottom_y_m,
        }
    }

    /// Returns the flight slope angle in degrees for a 2-flight switchback stair on `floor_index`.
    pub fn stair_slope_deg(&self, floor_index: usize) -> f32 {
        let pitch = self
            .tier_for_floor(floor_index)
            .map_or(MIDRISE_UPPER_CLEAR_H_M + MIDRISE_SLAB_THICK_M, |t| t.floor_height_m);
        let run = self.stair_core.flight_run_m().max(0.01);
        (pitch * 0.5).atan2(run).to_degrees()
    }
}

fn midrise_stair_core(center_x_m: f32, center_z_m: f32) -> StairCoreSpec {
    // Ground floor pitch = 4.10 m -> half-rise 2.05 m; run = 3.55 m -> slope = 30.0 deg (<= 32 deg).
    const FLIGHT_RUN_M: f32 = 3.55;
    StairCoreSpec {
        center_x_m,
        center_z_m,
        width_m: STAIR_FLIGHT_WIDTH_M * 2.0 + STAIR_DIVIDER_GAP_M,
        depth_m: FLIGHT_RUN_M + STAIR_LANDING_DEPTH_M * 2.0,
        flight_width_m: STAIR_FLIGHT_WIDTH_M,
        landing_depth_m: STAIR_LANDING_DEPTH_M,
        has_express_climb_core: false,
    }
}

fn highrise_stair_core(
    center_x_m: f32,
    center_z_m: f32,
    has_express_climb_core: bool,
) -> StairCoreSpec {
    // Ground floor pitch = 5.35 m -> half-rise 2.675 m; run = 4.60 m -> slope = 30.18 deg (<= 32 deg).
    const FLIGHT_RUN_M: f32 = 4.60;
    const HIGHRISE_FLIGHT_W_M: f32 = 1.45;
    const HIGHRISE_LANDING_D_M: f32 = 1.45;
    StairCoreSpec {
        center_x_m,
        center_z_m,
        width_m: HIGHRISE_FLIGHT_W_M * 2.0 + STAIR_DIVIDER_GAP_M,
        depth_m: FLIGHT_RUN_M + HIGHRISE_LANDING_D_M * 2.0,
        flight_width_m: HIGHRISE_FLIGHT_W_M,
        landing_depth_m: HIGHRISE_LANDING_D_M,
        has_express_climb_core,
    }
}

fn make_midrise_base(
    style: BusinessBuildingStyle,
    tiers: Vec<FloorTierSpec>,
    stair_core: StairCoreSpec,
    ornament_extra_m: f32,
) -> MultiFloorBuildingSpec {
    let c = URBAN_MIDRISE_CAVITY;
    let roof_top_y_m = tiers
        .iter()
        .fold(c.floor_y_m, |acc, t| acc + t.floor_count as f32 * t.floor_height_m);
    MultiFloorBuildingSpec {
        style,
        slug: style.slug().to_owned(),
        is_skyline_spire: false,
        base_width_m: c.width_m,
        base_depth_m: c.depth_m,
        base_floor_y_m: c.floor_y_m,
        foundation_bottom_y_m: c.foundation_bottom_y_m,
        roof_top_y_m,
        ornament_top_y_m: roof_top_y_m + ornament_extra_m,
        door_w_m: c.door_w_m,
        door_h_m: c.door_h_m,
        vent_w_m: c.vent_w_m,
        vent_h_m: c.vent_h_m,
        ramp_depth_m: c.ramp_depth_m,
        ramp_bottom_y_m: c.ramp_bottom_y_m,
        tiers,
        stair_core,
        elevator_core: ElevatorCoreSpec::from_stair_core(&stair_core),
        allow_interior_lights: true,
    }
}

fn make_megablock_base(
    style: BusinessBuildingStyle,
    tiers: Vec<FloorTierSpec>,
    stair_core: StairCoreSpec,
    ornament_extra_m: f32,
) -> MultiFloorBuildingSpec {
    let c = MEGA_BLOCK_CAVITY;
    let roof_top_y_m = tiers
        .iter()
        .fold(c.floor_y_m, |acc, t| acc + t.floor_count as f32 * t.floor_height_m);
    MultiFloorBuildingSpec {
        style,
        slug: style.slug().to_owned(),
        is_skyline_spire: false,
        base_width_m: c.width_m,
        base_depth_m: c.depth_m,
        base_floor_y_m: c.floor_y_m,
        foundation_bottom_y_m: c.foundation_bottom_y_m,
        roof_top_y_m,
        ornament_top_y_m: roof_top_y_m + ornament_extra_m,
        door_w_m: c.door_w_m,
        door_h_m: c.door_h_m,
        vent_w_m: c.vent_w_m,
        vent_h_m: c.vent_h_m,
        ramp_depth_m: c.ramp_depth_m,
        ramp_bottom_y_m: c.ramp_bottom_y_m,
        tiers,
        stair_core,
        elevator_core: ElevatorCoreSpec::from_stair_core(&stair_core),
        allow_interior_lights: true,
    }
}

fn make_tier(
    tier_index: usize,
    start_floor: usize,
    floor_count: usize,
    width_m: f32,
    depth_m: f32,
    offset_x_m: f32,
    offset_z_m: f32,
    wall_thick_m: f32,
    clear_height_m: f32,
    slab_thick_m: f32,
    rounded_front_right_radius_m: f32,
) -> FloorTierSpec {
    FloorTierSpec {
        tier_index,
        start_floor,
        floor_count,
        width_m,
        depth_m,
        offset_x_m,
        offset_z_m,
        wall_thick_m,
        floor_height_m: clear_height_m + slab_thick_m,
        clear_height_m,
        slab_thick_m,
        rounded_front_right_radius_m,
    }
}

/// Returns the canonical district `MultiFloorBuildingSpec` for any of the 6 business styles.
pub fn business_building_spec(style: BusinessBuildingStyle) -> MultiFloorBuildingSpec {
    let mc = URBAN_MIDRISE_CAVITY;
    let hc = MEGA_BLOCK_CAVITY;
    match style {
        BusinessBuildingStyle::UrbanMidriseBrick => {
            // 4 realized floors: F0 (4.10 m) + F1..F3 (3 * 3.75 m) => roof at 16.25 m (+ bulkhead 2.1 m).
            let tiers = vec![
                make_tier(0, 0, 1, mc.width_m, mc.depth_m, 0.0, 0.0, mc.wall_thick_m, mc.clear_height_m, MIDRISE_SLAB_THICK_M, 0.0),
                make_tier(1, 1, 3, mc.width_m, mc.depth_m, 0.0, 0.0, mc.wall_thick_m, MIDRISE_UPPER_CLEAR_H_M, MIDRISE_SLAB_THICK_M, 0.0),
            ];
            make_midrise_base(style, tiers, midrise_stair_core(0.0, -1.05), 2.10)
        }
        BusinessBuildingStyle::UrbanMidriseEco => {
            // 4 staggered cantilevered floor volumes; intersection XZ safely contains stairwell at (0.0, -0.75).
            let tiers = vec![
                make_tier(0, 0, 1, mc.width_m, mc.depth_m, 0.0, 0.0, mc.wall_thick_m, mc.clear_height_m, MIDRISE_SLAB_THICK_M, 0.0),
                make_tier(1, 1, 1, 12.6, 10.6, -0.75, 0.15, mc.wall_thick_m, MIDRISE_UPPER_CLEAR_H_M, MIDRISE_SLAB_THICK_M, 0.0),
                make_tier(2, 2, 1, 12.6, 10.6, 0.75, -0.15, mc.wall_thick_m, MIDRISE_UPPER_CLEAR_H_M, MIDRISE_SLAB_THICK_M, 0.0),
                make_tier(3, 3, 1, 11.4, 10.0, -0.55, -0.25, mc.wall_thick_m, MIDRISE_UPPER_CLEAR_H_M, MIDRISE_SLAB_THICK_M, 0.0),
            ];
            make_midrise_base(style, tiers, midrise_stair_core(0.0, -0.75), 2.25)
        }
        BusinessBuildingStyle::UrbanMidriseCream => {
            // 4 classical stories (main cornice over F2, stepped attic story F3 + blue domed glass cupola).
            let tiers = vec![
                make_tier(0, 0, 1, mc.width_m, mc.depth_m, 0.0, 0.0, mc.wall_thick_m, mc.clear_height_m, MIDRISE_SLAB_THICK_M, 0.0),
                make_tier(1, 1, 2, mc.width_m, mc.depth_m, 0.0, 0.0, mc.wall_thick_m, MIDRISE_UPPER_CLEAR_H_M, MIDRISE_SLAB_THICK_M, 0.0),
                make_tier(2, 3, 1, 10.6, 9.2, 0.0, -0.20, mc.wall_thick_m, MIDRISE_UPPER_CLEAR_H_M, MIDRISE_SLAB_THICK_M, 0.0),
            ];
            make_midrise_base(style, tiers, midrise_stair_core(0.0, -0.80), 3.60)
        }
        BusinessBuildingStyle::MegaBlockArtDeco => {
            // 8 realized floors across 4 stepped ziggurat tiers -> roof 38.05 m (+ water tower ~45.2 m).
            let tiers = vec![
                make_tier(0, 0, 1, hc.width_m, hc.depth_m, 0.0, 0.0, hc.wall_thick_m, hc.clear_height_m, HIGHRISE_SLAB_THICK_M, 0.0),
                make_tier(1, 1, 1, hc.width_m, hc.depth_m, 0.0, 0.0, hc.wall_thick_m, MEGA_UPPER_CLEAR_H_M, HIGHRISE_SLAB_THICK_M, 0.0),
                make_tier(2, 2, 2, 18.2, 15.8, 0.0, 0.0, hc.wall_thick_m, MEGA_UPPER_CLEAR_H_M, HIGHRISE_SLAB_THICK_M, 0.0),
                make_tier(3, 4, 2, 14.4, 13.0, 0.0, 0.0, hc.wall_thick_m, MEGA_UPPER_CLEAR_H_M, HIGHRISE_SLAB_THICK_M, 0.0),
                make_tier(4, 6, 2, 11.0, 10.8, 0.0, 0.0, hc.wall_thick_m, MEGA_UPPER_CLEAR_H_M, HIGHRISE_SLAB_THICK_M, 0.0),
            ];
            make_megablock_base(style, tiers, highrise_stair_core(0.0, -0.10, false), 7.20)
        }
        BusinessBuildingStyle::MegaBlockGlass => {
            // 9 realized floors: curved front-right glass curtain wall + upper garden terrace setback.
            let tiers = vec![
                make_tier(0, 0, 1, hc.width_m, hc.depth_m, 0.0, 0.0, hc.wall_thick_m, hc.clear_height_m, HIGHRISE_SLAB_THICK_M, 4.8),
                make_tier(1, 1, 5, hc.width_m, hc.depth_m, 0.0, 0.0, hc.wall_thick_m, MEGA_GLASS_UPPER_CLEAR_H_M, HIGHRISE_SLAB_THICK_M, 4.8),
                make_tier(2, 6, 3, 17.6, 15.4, -1.8, -1.2, hc.wall_thick_m, MEGA_GLASS_UPPER_CLEAR_H_M, HIGHRISE_SLAB_THICK_M, 2.2),
            ];
            make_megablock_base(style, tiers, highrise_stair_core(-1.8, -1.6, false), 2.80)
        }
        BusinessBuildingStyle::MegaBlockSlate => {
            // 8 realized floors: wide podium shoulders (F0..F4) + central upper shaft (F5..F7) + helipad.
            let tiers = vec![
                make_tier(0, 0, 1, hc.width_m, hc.depth_m, 0.0, 0.0, hc.wall_thick_m, hc.clear_height_m, HIGHRISE_SLAB_THICK_M, 0.0),
                make_tier(1, 1, 4, hc.width_m, hc.depth_m, 0.0, 0.0, hc.wall_thick_m, MEGA_UPPER_CLEAR_H_M, HIGHRISE_SLAB_THICK_M, 0.0),
                make_tier(2, 5, 3, 14.0, 14.0, 0.0, 0.0, hc.wall_thick_m, MEGA_UPPER_CLEAR_H_M, HIGHRISE_SLAB_THICK_M, 0.0),
            ];
            make_megablock_base(style, tiers, highrise_stair_core(0.0, -1.10, false), 7.40)
        }
    }
}

/// Returns a parameterized tall skyline spire `MultiFloorBuildingSpec` matching a `SKYLINE_SPIRES` entry.
///
/// Only high-rise styles (`MegaBlockArtDeco`, `MegaBlockGlass`, `MegaBlockSlate`) are intended;
/// mid-rise styles are mapped deterministically to high-rise equivalents if passed.
pub fn skyline_tower_spec(
    index_one_based: usize,
    style: BusinessBuildingStyle,
    width_m: f32,
    height_m: f32,
) -> MultiFloorBuildingSpec {
    let style = match style {
        BusinessBuildingStyle::UrbanMidriseBrick => BusinessBuildingStyle::MegaBlockArtDeco,
        BusinessBuildingStyle::UrbanMidriseEco => BusinessBuildingStyle::MegaBlockGlass,
        BusinessBuildingStyle::UrbanMidriseCream => BusinessBuildingStyle::MegaBlockSlate,
        other => other,
    };
    let hc = MEGA_BLOCK_CAVITY;
    let base_floor_y_m = hc.floor_y_m;
    let ground_clear_h_m = hc.clear_height_m;
    let ground_floor_h_m = ground_clear_h_m + HIGHRISE_SLAB_THICK_M;
    let upper_clear_h_m = SPIRE_UPPER_FLOOR_H_M - HIGHRISE_SLAB_THICK_M;
    let upper_span_m = (height_m - base_floor_y_m - ground_floor_h_m).max(SPIRE_UPPER_FLOOR_H_M * 16.0);
    let upper_floors = (upper_span_m / SPIRE_UPPER_FLOOR_H_M).round().max(16.0) as usize;
    let total_floors = 1 + upper_floors;
    let w = width_m.max(20.0);

    let (tiers, stair_core, ornament_extra_m) = match style {
        BusinessBuildingStyle::MegaBlockArtDeco => {
            let t1_n = (upper_floors * 36 / 100).max(4);
            let t2_n = (upper_floors * 30 / 100).max(4);
            let t3_n = (upper_floors * 20 / 100).max(3);
            let t4_n = upper_floors.saturating_sub(t1_n + t2_n + t3_n).max(2);
            let tiers = vec![
                make_tier(0, 0, 1, w, w, 0.0, 0.0, hc.wall_thick_m, ground_clear_h_m, HIGHRISE_SLAB_THICK_M, 0.0),
                make_tier(1, 1, t1_n, w, w, 0.0, 0.0, hc.wall_thick_m, upper_clear_h_m, HIGHRISE_SLAB_THICK_M, 0.0),
                make_tier(2, 1 + t1_n, t2_n, w * 0.84, w * 0.84, 0.0, 0.0, hc.wall_thick_m, upper_clear_h_m, HIGHRISE_SLAB_THICK_M, 0.0),
                make_tier(3, 1 + t1_n + t2_n, t3_n, w * 0.68, w * 0.68, 0.0, 0.0, hc.wall_thick_m, upper_clear_h_m, HIGHRISE_SLAB_THICK_M, 0.0),
                make_tier(4, 1 + t1_n + t2_n + t3_n, t4_n, w * 0.54, w * 0.54, 0.0, 0.0, hc.wall_thick_m, upper_clear_h_m, HIGHRISE_SLAB_THICK_M, 0.0),
            ];
            (tiers, highrise_stair_core(0.0, -0.5, total_floors >= EXPRESS_CORE_FLOOR_THRESHOLD), 9.0)
        }
        BusinessBuildingStyle::MegaBlockGlass => {
            let t1_n = (upper_floors * 72 / 100).max(8);
            let t2_n = upper_floors.saturating_sub(t1_n).max(4);
            let r_outer = w * 0.24;
            let tiers = vec![
                make_tier(0, 0, 1, w, w, 0.0, 0.0, hc.wall_thick_m, ground_clear_h_m, HIGHRISE_SLAB_THICK_M, r_outer),
                make_tier(1, 1, t1_n, w, w, 0.0, 0.0, hc.wall_thick_m, upper_clear_h_m, HIGHRISE_SLAB_THICK_M, r_outer),
                make_tier(2, 1 + t1_n, t2_n, w * 0.78, w * 0.78, -w * 0.08, -w * 0.06, hc.wall_thick_m, upper_clear_h_m, HIGHRISE_SLAB_THICK_M, w * 0.10),
            ];
            (tiers, highrise_stair_core(-w * 0.08, -w * 0.10, total_floors >= EXPRESS_CORE_FLOOR_THRESHOLD), 4.0)
        }
        _ => {
            let t1_n = (upper_floors * 62 / 100).max(8);
            let t2_n = upper_floors.saturating_sub(t1_n).max(4);
            let tiers = vec![
                make_tier(0, 0, 1, w, w, 0.0, 0.0, hc.wall_thick_m, ground_clear_h_m, HIGHRISE_SLAB_THICK_M, 0.0),
                make_tier(1, 1, t1_n, w, w, 0.0, 0.0, hc.wall_thick_m, upper_clear_h_m, HIGHRISE_SLAB_THICK_M, 0.0),
                make_tier(2, 1 + t1_n, t2_n, w * 0.64, w * 0.74, 0.0, 0.0, hc.wall_thick_m, upper_clear_h_m, HIGHRISE_SLAB_THICK_M, 0.0),
            ];
            (tiers, highrise_stair_core(0.0, -0.8, total_floors >= EXPRESS_CORE_FLOOR_THRESHOLD), 11.5)
        }
    };

    let roof_top_y_m = tiers
        .iter()
        .fold(base_floor_y_m, |acc, t| acc + t.floor_count as f32 * t.floor_height_m);

    MultiFloorBuildingSpec {
        style,
        slug: format!("skyline_tower_{index_one_based:02}"),
        is_skyline_spire: true,
        base_width_m: w,
        base_depth_m: w,
        base_floor_y_m,
        foundation_bottom_y_m: SPIRE_FOUNDATION_BOTTOM_Y_M,
        roof_top_y_m,
        ornament_top_y_m: roof_top_y_m + ornament_extra_m,
        door_w_m: hc.door_w_m,
        door_h_m: hc.door_h_m,
        vent_w_m: hc.vent_w_m,
        vent_h_m: hc.vent_h_m,
        ramp_depth_m: hc.ramp_depth_m,
        ramp_bottom_y_m: hc.ramp_bottom_y_m,
        tiers,
        stair_core,
        elevator_core: ElevatorCoreSpec::from_stair_core(&stair_core),
        allow_interior_lights: true,
    }
}
