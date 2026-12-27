//! Pure-Rust (Godot-free), deterministic building interior generator.
//!
//! Coordinate convention (room-local space, meters and radians):
//! - X spans `[-inner_width_m / 2, +inner_width_m / 2]`
//! - Z spans `[-inner_depth_m / 2, +inner_depth_m / 2]`
//! - Y spans `[0.0, clear_height_m]` where `y = 0.0` is the walkable interior floor surface
//! - Front exterior entrance is centered on `+Z` (`x = 0.0, z = +inner_depth_m / 2`)
//! - Optional ferret crawl vent is centered on `-X` (`x = -inner_width_m / 2, z = 0.0`)
//!
//! All randomness is driven exclusively by `StdRng::seed_from_u64(spec.seed)` so layouts,
//! furniture placements, and unit tests are 100% reproducible.

pub mod builder;
pub mod elevators;
pub mod floorplan;
pub mod furniture;
pub mod streamer;

#[cfg(test)]
mod tests;

use crate::world::builders::PropKind;
use crate::world::catalog::{CatalogAssetId, CatalogPlacement};
use rand::SeedableRng;
use rand::rngs::StdRng;

/// Minimum interior doorway clear width (ferret + orbit camera safety).
pub const MIN_DOORWAY_WIDTH_M: f32 = 1.8;
/// Default interior doorway clear width for comfortable camera pull-in and ragdoll clearance.
pub const PREFERRED_DOORWAY_WIDTH_M: f32 = 2.0;
/// Minimum interior doorway clear height above floor surface.
pub const MIN_DOORWAY_HEIGHT_M: f32 = 2.4;
/// Ceiling height at or below which interior doorways stay full open archways (no lintel).
pub const ARCHWAY_CEILING_THRESHOLD_M: f32 = 3.5;
/// Standard interior partition wall thickness.
pub const PARTITION_THICK_M: f32 = 0.16;
/// Height of low open-plan divider half-walls used in compact interiors.
pub const HALF_WALL_HEIGHT_M: f32 = 1.15;
/// Minimum clear width and depth for fully walled sub-rooms (prevents orbit camera `d <= 0.8 m` clip).
pub const MIN_ENCLOSED_ROOM_SPAN_M: f32 = 2.8;
/// Depth of the automatic keep-out landing zone inside the `+Z` front entrance.
pub const DOOR_KEEPOUT_DEPTH_M: f32 = 2.0;
/// Width (along +X inward) of the automatic keep-out zone inside the `-X` ferret vent.
pub const VENT_KEEPOUT_WIDTH_M: f32 = 1.6;
/// Depth (along Z centered at 0) of the automatic keep-out zone inside the `-X` ferret vent.
pub const VENT_KEEPOUT_DEPTH_M: f32 = 1.8;
/// Safety inset from interior walls so geometry never z-fights exterior shells.
pub const WALL_MARGIN_M: f32 = 0.06;
/// Bottom Y lift of thin room-specific floor inlays above the structural slab (`y = 0.0`).
pub const FLOOR_INLAY_BOTTOM_M: f32 = 0.002;
/// Thickness of thin room-specific floor inlays (`[0.002, 0.012]`).
pub const FLOOR_INLAY_THICK_M: f32 = 0.010;
/// Center Y of thin room-specific floor inlays (`[0.002, 0.012]`).
pub const FLOOR_INLAY_Y_M: f32 = FLOOR_INLAY_BOTTOM_M + FLOOR_INLAY_THICK_M * 0.5;
/// Top Y of thin room-specific floor inlays (`0.012`).
pub const FLOOR_INLAY_TOP_M: f32 = FLOOR_INLAY_BOTTOM_M + FLOOR_INLAY_THICK_M;
/// Thickness of interior doorway floor threshold strips (`[0.012, 0.020]`).
pub const FLOOR_THRESHOLD_THICK_M: f32 = 0.008;
/// Center Y of interior doorway floor threshold strips (`[0.012, 0.020]`).
pub const FLOOR_THRESHOLD_Y_M: f32 = FLOOR_INLAY_TOP_M + FLOOR_THRESHOLD_THICK_M * 0.5;
/// Bottom Y of floor welcome mats and area rugs (strictly above `FLOOR_INLAY_TOP_M = 0.012`).
pub const FLOOR_MAT_BOTTOM_Y_M: f32 = 0.015;
/// Ceiling light panel thickness.
pub const CEILING_LIGHT_THICK_M: f32 = 0.05;
/// Thin ceiling liner thickness mounted just beneath `clear_height_m`.
pub const CEILING_LINER_THICK_M: f32 = 0.024;
/// Vertical gap between top of ceiling liner and `clear_height_m`.
pub const CEILING_LINER_TOP_GAP_M: f32 = 0.006;

/// Functional lighting color-temperature mood for an interior archetype.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LightTone {
    WarmCozy,
    NeutralCommercial,
    CoolClean,
    GoldenHearth,
}

/// Architectural ceiling light fixture style matched to building function.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LightFixtureStyle {
    Recessed,
    Pendant,
    Troffer,
    Lantern,
    Sconce,
}

/// Semantic material identifiers decoupled from Godot's `MaterialKey` palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InteriorMaterial {
    DrywallWhite,
    CeramicTile,
    BathroomTile,
    CarpetBeige,
    CarpetOffice,
    HardwoodFloor,
    PorcelainWhite,
    CounterGranite,
    FabricUpholstery,
    BeddingBlue,
    BeddingWarm,
    CardboardBox,
    WoodPlank,
    WoodDark,
    WoodLog,
    RedBarn,
    CreamWall,
    PastelBlue,
    PastelMint,
    PastelYellow,
    PastelCoral,
    Brick,
    Stone,
    StoneDark,
    Marble,
    MarbleDark,
    MuseumFloor,
    Steel,
    SteelDark,
    Gold,
    GlassCyan,
    LampGlow,
    VelvetRed,
    HayGold,
    RoofSlate,
    CupRed,
    CupWhite,
    VentMetal,
    ScreenDark,
    BrassTrim,
    ChalkboardSlate,
    WainscotWood,
    MirrorChrome,
    MarbleTile,
    RugPattern,
    WarmLampGlow,
    FoliageGreen,
}

impl InteriorMaterial {
    /// Exhaustive list of all `InteriorMaterial` variants for validation and tests.
    pub const ALL: &'static [Self] = &[
        Self::DrywallWhite,
        Self::CeramicTile,
        Self::BathroomTile,
        Self::CarpetBeige,
        Self::CarpetOffice,
        Self::HardwoodFloor,
        Self::PorcelainWhite,
        Self::CounterGranite,
        Self::FabricUpholstery,
        Self::BeddingBlue,
        Self::BeddingWarm,
        Self::CardboardBox,
        Self::WoodPlank,
        Self::WoodDark,
        Self::WoodLog,
        Self::RedBarn,
        Self::CreamWall,
        Self::PastelBlue,
        Self::PastelMint,
        Self::PastelYellow,
        Self::PastelCoral,
        Self::Brick,
        Self::Stone,
        Self::StoneDark,
        Self::Marble,
        Self::MarbleDark,
        Self::MuseumFloor,
        Self::Steel,
        Self::SteelDark,
        Self::Gold,
        Self::GlassCyan,
        Self::LampGlow,
        Self::VelvetRed,
        Self::HayGold,
        Self::RoofSlate,
        Self::CupRed,
        Self::CupWhite,
        Self::VentMetal,
        Self::ScreenDark,
        Self::BrassTrim,
        Self::ChalkboardSlate,
        Self::WainscotWood,
        Self::MirrorChrome,
        Self::MarbleTile,
        Self::RugPattern,
        Self::WarmLampGlow,
        Self::FoliageGreen,
    ];
}

/// Canonical building archetypes across all residential, commercial, hospitality,
/// farm/industrial, and exhibition interiors on the island.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BuildingArchetype {
    // Residential
    SuburbanHouse,
    NeighborhoodHouse,
    LogCabin,
    Barracks,
    // Retail & Businesses
    StripShopGrocery,
    StripShopCafe,
    StripShopBoutique,
    UrbanMidriseRetail,
    UrbanMidriseOffice,
    UrbanMidriseCafe,
    MegaBlockCorporateLobby,
    MegaBlockCommercialAtrium,
    // Multi-floor business interiors
    BusinessBankHall,
    BusinessOfficeFloor,
    BusinessExecutiveSuite,
    BusinessLoftStudio,
    BusinessPenthouseLounge,
    BusinessEcoWorkspace,
    FarmMarket,
    SeafoodMarket,
    MidwayBooth,
    ArcadeHall,
    // Hospitality / Civic / Transit
    WildernessLodge,
    GolfClubhouse,
    BackstageHall,
    HarborOffice,
    MetroConcourse,
    FairPavilion,
    // Farm / Industrial / Utility
    RedBarn,
    StableBarn,
    SawmillHall,
    FarmSiloShed,
    PumpHouse,
    BoatHouse,
    // Exhibition / Observatory / Special
    MaritimeMuseum,
    ObservatoryCore,
    AquariumHall,
    PlanetariumHall,
    BotanicalConservatory,
    LookoutCab,
    ClockTowerGround,
}

/// Complete slice of all 41 supported `BuildingArchetype` variants for exhaustive validation.
pub const ALL_ARCHETYPES: &[BuildingArchetype] = &[
    BuildingArchetype::SuburbanHouse,
    BuildingArchetype::NeighborhoodHouse,
    BuildingArchetype::LogCabin,
    BuildingArchetype::Barracks,
    BuildingArchetype::StripShopGrocery,
    BuildingArchetype::StripShopCafe,
    BuildingArchetype::StripShopBoutique,
    BuildingArchetype::UrbanMidriseRetail,
    BuildingArchetype::UrbanMidriseOffice,
    BuildingArchetype::UrbanMidriseCafe,
    BuildingArchetype::MegaBlockCorporateLobby,
    BuildingArchetype::MegaBlockCommercialAtrium,
    BuildingArchetype::BusinessBankHall,
    BuildingArchetype::BusinessOfficeFloor,
    BuildingArchetype::BusinessExecutiveSuite,
    BuildingArchetype::BusinessLoftStudio,
    BuildingArchetype::BusinessPenthouseLounge,
    BuildingArchetype::BusinessEcoWorkspace,
    BuildingArchetype::FarmMarket,
    BuildingArchetype::SeafoodMarket,
    BuildingArchetype::MidwayBooth,
    BuildingArchetype::ArcadeHall,
    BuildingArchetype::WildernessLodge,
    BuildingArchetype::GolfClubhouse,
    BuildingArchetype::BackstageHall,
    BuildingArchetype::HarborOffice,
    BuildingArchetype::MetroConcourse,
    BuildingArchetype::FairPavilion,
    BuildingArchetype::RedBarn,
    BuildingArchetype::StableBarn,
    BuildingArchetype::SawmillHall,
    BuildingArchetype::FarmSiloShed,
    BuildingArchetype::PumpHouse,
    BuildingArchetype::BoatHouse,
    BuildingArchetype::MaritimeMuseum,
    BuildingArchetype::ObservatoryCore,
    BuildingArchetype::AquariumHall,
    BuildingArchetype::PlanetariumHall,
    BuildingArchetype::BotanicalConservatory,
    BuildingArchetype::LookoutCab,
    BuildingArchetype::ClockTowerGround,
];

/// Semantic room function governing flooring, furniture clusters, and chaos-prop selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RoomKind {
    LivingRoom,
    Kitchen,
    Bedroom,
    Bathroom,
    BunkRoom,
    MessHall,
    Armory,
    RetailFloor,
    Checkout,
    CafeSeating,
    ServiceCounter,
    Office,
    Reception,
    ConferenceRoom,
    BreakRoom,
    StorageRoom,
    Lobby,
    Atrium,
    ArcadeFloor,
    HearthLounge,
    DiningHall,
    ProShop,
    LockerRoom,
    GreenRoom,
    DressingRoom,
    Concourse,
    BarnStalls,
    TackRoom,
    FeedStorage,
    Workshop,
    PumpRoom,
    BoatBay,
    ExhibitHall,
    ControlRoom,
    ArchiveRoom,
    ConservatoryZone,
    LookoutDeck,
}

/// Axis-aligned keep-out volume in room-local space (`y = 0.0` at interior floor surface).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExclusionBox {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

impl ExclusionBox {
    /// Create a normalized axis-aligned exclusion box from minimum and maximum corners.
    pub fn new(min: [f32; 3], max: [f32; 3]) -> Self {
        Self {
            min: [min[0].min(max[0]), min[1].min(max[1]), min[2].min(max[2])],
            max: [min[0].max(max[0]), min[1].max(max[1]), min[2].max(max[2])],
        }
    }

    /// Create an exclusion box from center position and full XYZ extents.
    pub fn from_center_size(center: [f32; 3], size: [f32; 3]) -> Self {
        let hx = size[0].abs() * 0.5;
        let hy = size[1].abs() * 0.5;
        let hz = size[2].abs() * 0.5;
        Self {
            min: [center[0] - hx, center[1] - hy, center[2] - hz],
            max: [center[0] + hx, center[1] + hy, center[2] + hz],
        }
    }

    /// Create a floor-to-ceiling exclusion box spanning `[min_x, max_x]` × `[0, height_m]` × `[min_z, max_z]`.
    pub fn from_xz(min_x: f32, max_x: f32, min_z: f32, max_z: f32, height_m: f32) -> Self {
        Self::new([min_x, 0.0, min_z], [max_x, height_m.max(0.1), max_z])
    }

    /// Test strict 3D AABB intersection (touching faces do not count as overlap).
    #[inline]
    pub fn intersects_aabb(&self, min: [f32; 3], max: [f32; 3]) -> bool {
        self.min[0] < max[0]
            && self.max[0] > min[0]
            && self.min[1] < max[1]
            && self.max[1] > min[1]
            && self.min[2] < max[2]
            && self.max[2] > min[2]
    }

    /// Test XZ footprint intersection ignoring Y.
    #[inline]
    pub fn intersects_xz(&self, min_x: f32, max_x: f32, min_z: f32, max_z: f32) -> bool {
        self.min[0] < max_x && self.max[0] > min_x && self.min[2] < max_z && self.max[2] > min_z
    }

    /// Test whether an XZ point lies inside this exclusion box.
    #[inline]
    pub fn contains_xz(&self, x: f32, z: f32) -> bool {
        x >= self.min[0] && x <= self.max[0] && z >= self.min[2] && z <= self.max[2]
    }

    /// Return a copy padded outward along X and Z by `pad_m`.
    #[inline]
    pub fn expanded_xz(&self, pad_m: f32) -> Self {
        Self {
            min: [self.min[0] - pad_m, self.min[1], self.min[2] - pad_m],
            max: [self.max[0] + pad_m, self.max[1], self.max[2] + pad_m],
        }
    }
}

/// Input specification describing an enterable building shell and generation constraints.
#[derive(Debug, Clone, PartialEq)]
pub struct InteriorSpec {
    pub archetype: BuildingArchetype,
    /// Outer shell width (X) in meters (or inner width if `wall_thick_m == 0.0`).
    pub width_m: f32,
    /// Clear ceiling height above interior floor surface (`y = 0.0`) in meters.
    pub clear_height_m: f32,
    /// Outer shell depth (Z) in meters (or inner depth if `wall_thick_m == 0.0`).
    pub depth_m: f32,
    /// Exterior wall thickness subtracted per side (`inner = outer - 2 * wall_thick_m`).
    pub wall_thick_m: f32,
    /// Front (`+Z`) exterior doorway width in meters.
    pub door_w_m: f32,
    /// Front (`+Z`) exterior doorway height in meters.
    pub door_h_m: f32,
    /// Whether a ferret crawl vent exists centered on the `-X` wall (`z = 0`).
    pub has_left_vent: bool,
    /// Deterministic PRNG seed.
    pub seed: u64,
    /// Additional room-local keep-out volumes (chimneys, ramps, central tanks, hoard dens, stairwells).
    pub exclusions: Vec<ExclusionBox>,
    /// Structural slab/ceiling cutout volumes (e.g., open stairwell shaft) excluded from floor inlays,
    /// ceiling liners, and ceiling light fixtures while keeping surrounding floor finishes intact.
    pub floor_cutouts: Vec<ExclusionBox>,
}

impl InteriorSpec {
    /// Construct a new `InteriorSpec` with no custom exclusions.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        archetype: BuildingArchetype,
        width_m: f32,
        clear_height_m: f32,
        depth_m: f32,
        wall_thick_m: f32,
        door_w_m: f32,
        door_h_m: f32,
        has_left_vent: bool,
        seed: u64,
    ) -> Self {
        Self {
            archetype,
            width_m,
            clear_height_m,
            depth_m,
            wall_thick_m,
            door_w_m,
            door_h_m,
            has_left_vent,
            seed,
            exclusions: Vec::new(),
            floor_cutouts: Vec::new(),
        }
    }

    /// Attach room-local exclusion boxes to this specification.
    pub fn with_exclusions(mut self, exclusions: Vec<ExclusionBox>) -> Self {
        self.exclusions = exclusions;
        self
    }

    /// Attach open vertical shaft cutout boxes (clipped out of floor inlays, ceilings, and lights).
    pub fn with_floor_cutouts(mut self, floor_cutouts: Vec<ExclusionBox>) -> Self {
        self.floor_cutouts = floor_cutouts;
        self
    }

    /// Usable interior clear width along X (`width_m - 2 * wall_thick_m`).
    #[inline]
    pub fn inner_width_m(&self) -> f32 {
        (self.width_m - 2.0 * self.wall_thick_m.max(0.0)).max(2.0)
    }

    /// Usable interior clear depth along Z (`depth_m - 2 * wall_thick_m`).
    #[inline]
    pub fn inner_depth_m(&self) -> f32 {
        (self.depth_m - 2.0 * self.wall_thick_m.max(0.0)).max(2.0)
    }

    /// Half of usable interior clear width along X.
    #[inline]
    pub fn inner_half_w_m(&self) -> f32 {
        self.inner_width_m() * 0.5
    }

    /// Half of usable interior clear depth along Z.
    #[inline]
    pub fn inner_half_d_m(&self) -> f32 {
        self.inner_depth_m() * 0.5
    }

    /// Automatic keep-out landing zone directly inside the `+Z` front doorway.
    pub fn door_keepout(&self) -> ExclusionBox {
        let half_w = self.inner_half_w_m();
        let half_d = self.inner_half_d_m();
        let dw = self.door_w_m.max(MIN_DOORWAY_WIDTH_M).min(self.inner_width_m());
        let depth = DOOR_KEEPOUT_DEPTH_M.min(self.inner_depth_m() * 0.45);
        ExclusionBox::from_xz(
            (-dw * 0.5).max(-half_w),
            (dw * 0.5).min(half_w),
            (half_d - depth).max(-half_d),
            half_d,
            self.clear_height_m,
        )
    }

    /// Automatic keep-out landing zone inside the `-X` ferret vent (if enabled).
    pub fn vent_keepout(&self) -> Option<ExclusionBox> {
        if !self.has_left_vent {
            return None;
        }
        let half_w = self.inner_half_w_m();
        let half_d = self.inner_half_d_m();
        let vw = VENT_KEEPOUT_WIDTH_M.min(self.inner_width_m() * 0.45);
        let half_vz = (VENT_KEEPOUT_DEPTH_M * 0.5).min(half_d);
        Some(ExclusionBox::from_xz(
            -half_w,
            (-half_w + vw).min(half_w),
            -half_vz,
            half_vz,
            self.clear_height_m,
        ))
    }

    /// Combined keep-out volumes: front door landing, optional `-X` vent landing, and custom exclusions.
    pub fn all_keepouts(&self) -> Vec<ExclusionBox> {
        let mut out = Vec::with_capacity(self.exclusions.len() + 2);
        out.push(self.door_keepout());
        if let Some(vent) = self.vent_keepout() {
            out.push(vent);
        }
        out.extend_from_slice(&self.exclusions);
        out
    }
}

/// Logical rectangular room or open-plan zone inside the interior bounds.
#[derive(Debug, Clone, PartialEq)]
pub struct RoomZone {
    pub name: String,
    pub kind: RoomKind,
    pub min_x_m: f32,
    pub max_x_m: f32,
    pub min_z_m: f32,
    pub max_z_m: f32,
    pub floor_material: InteriorMaterial,
    pub wall_material: InteriorMaterial,
}

impl RoomZone {
    /// Width of the zone along X in meters.
    #[inline]
    pub fn width_m(&self) -> f32 {
        (self.max_x_m - self.min_x_m).max(0.0)
    }

    /// Depth of the zone along Z in meters.
    #[inline]
    pub fn depth_m(&self) -> f32 {
        (self.max_z_m - self.min_z_m).max(0.0)
    }

    /// Center `[x, z]` of the zone in meters.
    #[inline]
    pub fn center_xz(&self) -> [f32; 2] {
        [
            (self.min_x_m + self.max_x_m) * 0.5,
            (self.min_z_m + self.max_z_m) * 0.5,
        ]
    }

    /// Whether an XZ point lies inside the zone rectangle.
    #[inline]
    pub fn contains_xz(&self, x: f32, z: f32) -> bool {
        x >= self.min_x_m && x <= self.max_x_m && z >= self.min_z_m && z <= self.max_z_m
    }
}

/// Solid interior partition wall segment (full wall, half-wall, or doorway lintel).
#[derive(Debug, Clone, PartialEq)]
pub struct WallBox {
    pub pos: [f32; 3],
    pub size: [f32; 3],
    pub material: InteriorMaterial,
    pub collidable: bool,
}

impl WallBox {
    /// Axis-aligned `(min, max)` bounds of this wall segment.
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

/// Thin room-specific floor inlay differentiating rooms visually (`y ~ 0.01 m`).
#[derive(Debug, Clone, PartialEq)]
pub struct FloorPatch {
    pub pos: [f32; 3],
    pub size: [f32; 3],
    pub material: InteriorMaterial,
}

impl FloorPatch {
    /// Axis-aligned `(min, max)` bounds of this floor patch.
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

/// Primitive geometry shape for a multi-part furniture element.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PartShape {
    Box,
    Cylinder,
    Sphere,
}

/// Single box, cylinder, or ellipsoid primitive belonging to a multi-part furniture cluster.
///
/// For `PartShape::Cylinder` and `PartShape::Sphere`, `size` stores
/// `[diameter_x_m, height_y_m, diameter_z_m]` (horizontal radius = `(size[0] + size[2]) * 0.25`).
#[derive(Debug, Clone, PartialEq)]
pub struct FurniturePart {
    pub shape: PartShape,
    pub pos: [f32; 3],
    pub size: [f32; 3],
    pub yaw_rad: f32,
    pub material: InteriorMaterial,
    pub collidable: bool,
}

impl FurniturePart {
    /// Conservative world-aligned `(min, max)` AABB accounting for `yaw_rad`.
    #[inline]
    pub fn aabb(&self) -> ([f32; 3], [f32; 3]) {
        let hx = self.size[0] * 0.5;
        let hy = self.size[1] * 0.5;
        let hz = self.size[2] * 0.5;
        let c = self.yaw_rad.cos().abs();
        let s = self.yaw_rad.sin().abs();
        let rx = hx * c + hz * s;
        let rz = hx * s + hz * c;
        (
            [self.pos[0] - rx, self.pos[1] - hy, self.pos[2] - rz],
            [self.pos[0] + rx, self.pos[1] + hy, self.pos[2] + rz],
        )
    }
}

/// Logical spawn anchor for a physics chaos prop on a tabletop, counter, or floor.
#[derive(Debug, Clone, PartialEq)]
pub struct PropSlot {
    pub pos: [f32; 3],
    pub yaw_rad: f32,
    pub kind: PropKind,
    pub scale: f32,
}

/// Complete deterministic interior blueprint for a single building, strictly separating
/// pure architectural geometry (`partitions`, `floor_patches`, `arch_trim`) from independent
/// standalone catalogue objects (`placements`) and dynamic chaos props (`prop_slots`).
#[derive(Debug, Clone, PartialEq)]
pub struct InteriorPlan {
    pub archetype: BuildingArchetype,
    pub light_tone: LightTone,
    pub inner_width_m: f32,
    pub clear_height_m: f32,
    pub inner_depth_m: f32,
    pub rooms: Vec<RoomZone>,
    pub partitions: Vec<WallBox>,
    pub floor_patches: Vec<FloorPatch>,
    /// Pure non-collidable architectural finishes ONLY (wall/ceiling liners, beams, molding,
    /// dado, tile surrounds, door casings, vision glass, architectural window frames).
    pub arch_trim: Vec<FurniturePart>,
    /// Independent atomic catalogue `.tscn` instances (furniture, appliances, electronics,
    /// ceiling/wall lights, artwork, curtains, welcome mats, rugs, and tabletop decor).
    pub placements: Vec<CatalogPlacement>,
    pub prop_slots: Vec<PropSlot>,
}

/// Choose the canonical functional lighting tone for a building archetype.
pub const fn light_tone_for(archetype: BuildingArchetype) -> LightTone {
    match archetype {
        BuildingArchetype::LogCabin
        | BuildingArchetype::WildernessLodge
        | BuildingArchetype::RedBarn
        | BuildingArchetype::StableBarn
        | BuildingArchetype::SawmillHall
        | BuildingArchetype::BoatHouse
        | BuildingArchetype::LookoutCab => LightTone::GoldenHearth,
        BuildingArchetype::SuburbanHouse
        | BuildingArchetype::NeighborhoodHouse
        | BuildingArchetype::StripShopCafe
        | BuildingArchetype::UrbanMidriseCafe
        | BuildingArchetype::BusinessLoftStudio
        | BuildingArchetype::BusinessPenthouseLounge
        | BuildingArchetype::BusinessExecutiveSuite
        | BuildingArchetype::GolfClubhouse
        | BuildingArchetype::BackstageHall
        | BuildingArchetype::FarmSiloShed
        | BuildingArchetype::ClockTowerGround => LightTone::WarmCozy,
        BuildingArchetype::StripShopGrocery
        | BuildingArchetype::StripShopBoutique
        | BuildingArchetype::UrbanMidriseRetail
        | BuildingArchetype::BusinessBankHall
        | BuildingArchetype::BusinessEcoWorkspace
        | BuildingArchetype::FarmMarket
        | BuildingArchetype::SeafoodMarket
        | BuildingArchetype::MidwayBooth
        | BuildingArchetype::ArcadeHall
        | BuildingArchetype::FairPavilion
        | BuildingArchetype::MaritimeMuseum
        | BuildingArchetype::BotanicalConservatory
        | BuildingArchetype::Barracks => LightTone::NeutralCommercial,
        BuildingArchetype::UrbanMidriseOffice
        | BuildingArchetype::MegaBlockCorporateLobby
        | BuildingArchetype::MegaBlockCommercialAtrium
        | BuildingArchetype::BusinessOfficeFloor
        | BuildingArchetype::HarborOffice
        | BuildingArchetype::MetroConcourse
        | BuildingArchetype::PumpHouse
        | BuildingArchetype::ObservatoryCore
        | BuildingArchetype::AquariumHall
        | BuildingArchetype::PlanetariumHall => LightTone::CoolClean,
    }
}

/// Choose the canonical architectural ceiling light fixture style for a building archetype.
pub const fn light_fixture_style_for(archetype: BuildingArchetype) -> LightFixtureStyle {
    match archetype {
        BuildingArchetype::SuburbanHouse
        | BuildingArchetype::NeighborhoodHouse
        | BuildingArchetype::StripShopCafe
        | BuildingArchetype::UrbanMidriseCafe
        | BuildingArchetype::StripShopBoutique
        | BuildingArchetype::BusinessLoftStudio
        | BuildingArchetype::BusinessPenthouseLounge
        | BuildingArchetype::BusinessExecutiveSuite
        | BuildingArchetype::WildernessLodge
        | BuildingArchetype::GolfClubhouse
        | BuildingArchetype::BackstageHall => LightFixtureStyle::Pendant,
        BuildingArchetype::LogCabin
        | BuildingArchetype::RedBarn
        | BuildingArchetype::StableBarn
        | BuildingArchetype::SawmillHall
        | BuildingArchetype::FarmSiloShed
        | BuildingArchetype::BoatHouse
        | BuildingArchetype::Barracks
        | BuildingArchetype::LookoutCab
        | BuildingArchetype::ClockTowerGround => LightFixtureStyle::Lantern,
        BuildingArchetype::StripShopGrocery
        | BuildingArchetype::UrbanMidriseRetail
        | BuildingArchetype::UrbanMidriseOffice
        | BuildingArchetype::MegaBlockCorporateLobby
        | BuildingArchetype::MegaBlockCommercialAtrium
        | BuildingArchetype::BusinessBankHall
        | BuildingArchetype::BusinessOfficeFloor
        | BuildingArchetype::BusinessEcoWorkspace
        | BuildingArchetype::FarmMarket
        | BuildingArchetype::SeafoodMarket
        | BuildingArchetype::HarborOffice
        | BuildingArchetype::MetroConcourse => LightFixtureStyle::Troffer,
        BuildingArchetype::MidwayBooth
        | BuildingArchetype::ArcadeHall
        | BuildingArchetype::FairPavilion
        | BuildingArchetype::PumpHouse
        | BuildingArchetype::MaritimeMuseum
        | BuildingArchetype::ObservatoryCore
        | BuildingArchetype::AquariumHall
        | BuildingArchetype::PlanetariumHall
        | BuildingArchetype::BotanicalConservatory => LightFixtureStyle::Recessed,
    }
}

/// Generate a complete, deterministic, ferret- and camera-safe `InteriorPlan` from `spec`.
pub fn generate_interior(spec: &InteriorSpec) -> InteriorPlan {
    let mut rng = StdRng::seed_from_u64(spec.seed);
    let keepouts = spec.all_keepouts();
    let layout = floorplan::build_floorplan(spec, &keepouts, &mut rng);

    let (mut furn_placements, prop_slots) = furniture::populate_interior(
        spec,
        &layout.rooms,
        &layout.partitions,
        &keepouts,
        &layout.doorway_aprons,
        &mut rng,
    );

    let (mut decor_placements, arch_trim) = filter_decor_placements(
        spec,
        layout.decor_placements,
        layout.arch_trim,
        &layout.faux_windows,
        &furn_placements,
        &layout.partitions,
        &keepouts,
    );

    let mut light_placements = generate_ceiling_lights(
        spec,
        &layout.rooms,
        &layout.partitions,
        &arch_trim,
        &keepouts,
    );
    let mut placements = Vec::with_capacity(
        furn_placements.len() + decor_placements.len() + light_placements.len(),
    );
    placements.append(&mut furn_placements);
    placements.append(&mut decor_placements);
    placements.append(&mut light_placements);

    InteriorPlan {
        archetype: spec.archetype,
        light_tone: light_tone_for(spec.archetype),
        inner_width_m: spec.inner_width_m(),
        clear_height_m: spec.clear_height_m,
        inner_depth_m: spec.inner_depth_m(),
        rooms: layout.rooms,
        partitions: layout.partitions,
        floor_patches: layout.floor_patches,
        arch_trim,
        placements,
        prop_slots,
    }
}

const DECOR_FURN_PAD_M: f32 = 0.04;
const DECOR_TOUCH_EPS_M: f32 = 0.002;
const LIGHT_PART_PAD_M: f32 = 0.08;
const LIGHT_BEAM_BAND_M: f32 = 0.35;
const LIGHT_NUDGE_M: f32 = 0.35;

/// True when `asset` is a thin floor-resting welcome mat or area rug.
#[inline]
pub(crate) const fn is_floor_mat_or_rug(asset: CatalogAssetId) -> bool {
    matches!(
        asset,
        CatalogAssetId::AreaRug
            | CatalogAssetId::WelcomeMatRug
            | CatalogAssetId::WelcomeMatOffice
            | CatalogAssetId::WelcomeMatVelvet
    )
}

#[inline]
fn is_welcome_mat(asset: CatalogAssetId) -> bool {
    matches!(
        asset,
        CatalogAssetId::WelcomeMatRug
            | CatalogAssetId::WelcomeMatOffice
            | CatalogAssetId::WelcomeMatVelvet
    )
}

#[inline]
fn aabbs_overlap_3d(
    a_min: [f32; 3],
    a_max: [f32; 3],
    b_min: [f32; 3],
    b_max: [f32; 3],
    pad_xz: f32,
    eps: f32,
) -> bool {
    a_min[0] < b_max[0] + pad_xz - eps
        && a_max[0] > b_min[0] - pad_xz + eps
        && a_min[1] < b_max[1] - eps
        && a_max[1] > b_min[1] + eps
        && a_min[2] < b_max[2] + pad_xz - eps
        && a_max[2] > b_min[2] - pad_xz + eps
}

/// Filter wall decor against placed 3D furniture visuals (+0.04 m), keepouts, floor cutouts,
/// partitions, and previously accepted decor, removing associated faux-window `arch_trim`
/// whenever a faux window's curtain or window zone is obstructed. Welcome mats are validated
/// separately against bounds, non-door keepouts, floor cutouts, partitions, and furniture.
fn filter_decor_placements(
    spec: &InteriorSpec,
    decor_placements: Vec<CatalogPlacement>,
    arch_trim: Vec<FurniturePart>,
    faux_windows: &[floorplan::FauxWindowRef],
    furn_placements: &[CatalogPlacement],
    partitions: &[WallBox],
    keepouts: &[ExclusionBox],
) -> (Vec<CatalogPlacement>, Vec<FurniturePart>) {
    let hw = spec.inner_half_w_m();
    let hd = spec.inner_half_d_m();
    let non_door_keepouts = if keepouts.len() > 1 { &keepouts[1..] } else { &[] };

    let furn_visuals: Vec<([f32; 3], [f32; 3])> = furn_placements
        .iter()
        .filter(|p| !is_floor_mat_or_rug(p.asset))
        .map(CatalogPlacement::world_aabb)
        .collect();
    let furn_colliders: Vec<([f32; 3], [f32; 3])> = furn_placements
        .iter()
        .flat_map(|p| p.world_colliders().into_iter().map(|c| (c.min_m, c.max_m)))
        .collect();
    let part_aabbs: Vec<([f32; 3], [f32; 3])> = partitions
        .iter()
        .filter(|w| w.collidable)
        .map(WallBox::aabb)
        .collect();

    let mut trim_keep = vec![true; arch_trim.len()];
    let mut accepted = Vec::with_capacity(decor_placements.len());
    let mut accepted_aabbs: Vec<([f32; 3], [f32; 3])> = Vec::with_capacity(decor_placements.len());

    let window_by_idx = |idx: usize| faux_windows.iter().find(|fw| fw.decor_index == idx);

    for (idx, pl) in decor_placements.into_iter().enumerate() {
        let (min, max) = pl.world_aabb();
        let in_bounds = min[0] >= -hw
            && max[0] <= hw
            && min[1] >= 0.0
            && max[1] <= spec.clear_height_m
            && min[2] >= -hd
            && max[2] <= hd;
        if !in_bounds {
            if let Some(fw) = window_by_idx(idx) {
                for slot in &mut trim_keep[fw.trim_start.min(arch_trim.len())..fw.trim_end.min(arch_trim.len())] {
                    *slot = false;
                }
            }
            continue;
        }

        if is_welcome_mat(pl.asset) {
            let blocked_by_keepout = non_door_keepouts
                .iter()
                .any(|k| aabbs_overlap_3d(min, max, k.min, k.max, 0.0, DECOR_TOUCH_EPS_M))
                || spec
                    .floor_cutouts
                    .iter()
                    .any(|k| aabbs_overlap_3d(min, max, k.min, k.max, 0.0, DECOR_TOUCH_EPS_M));
            let blocked_by_part = part_aabbs
                .iter()
                .any(|&(pmin, pmax)| aabbs_overlap_3d(min, max, pmin, pmax, 0.0, DECOR_TOUCH_EPS_M));
            let blocked_by_furn = furn_colliders
                .iter()
                .any(|&(fmin, fmax)| aabbs_overlap_3d(min, max, fmin, fmax, 0.0, DECOR_TOUCH_EPS_M));
            if !blocked_by_keepout && !blocked_by_part && !blocked_by_furn {
                accepted.push(pl);
            }
            continue;
        }

        let fw_opt = window_by_idx(idx);
        let is_obstructed = |bmin: [f32; 3], bmax: [f32; 3]| -> bool {
            furn_visuals
                .iter()
                .any(|&(fmin, fmax)| aabbs_overlap_3d(bmin, bmax, fmin, fmax, DECOR_FURN_PAD_M, 0.0))
                || keepouts
                    .iter()
                    .any(|k| aabbs_overlap_3d(bmin, bmax, k.min, k.max, 0.0, DECOR_TOUCH_EPS_M))
                || spec
                    .floor_cutouts
                    .iter()
                    .any(|k| aabbs_overlap_3d(bmin, bmax, k.min, k.max, 0.0, DECOR_TOUCH_EPS_M))
                || part_aabbs
                    .iter()
                    .any(|&(pmin, pmax)| aabbs_overlap_3d(bmin, bmax, pmin, pmax, 0.0, DECOR_TOUCH_EPS_M))
                || accepted_aabbs
                    .iter()
                    .any(|&(dmin, dmax)| aabbs_overlap_3d(bmin, bmax, dmin, dmax, 0.0, DECOR_TOUCH_EPS_M))
        };

        let obstructed = is_obstructed(min, max)
            || fw_opt.is_some_and(|fw| is_obstructed(fw.zone_min, fw.zone_max));
        if obstructed {
            if let Some(fw) = fw_opt {
                for slot in &mut trim_keep[fw.trim_start.min(arch_trim.len())..fw.trim_end.min(arch_trim.len())] {
                    *slot = false;
                }
            }
            continue;
        }

        accepted.push(pl);
        accepted_aabbs.push((min, max));
    }

    let kept_trim = arch_trim
        .into_iter()
        .enumerate()
        .filter_map(|(i, part)| trim_keep[i].then_some(part))
        .collect();
    (accepted, kept_trim)
}

fn generate_ceiling_lights(
    spec: &InteriorSpec,
    rooms: &[RoomZone],
    partitions: &[WallBox],
    arch_trim: &[FurniturePart],
    keepouts: &[ExclusionBox],
) -> Vec<CatalogPlacement> {
    let half_w = spec.inner_half_w_m();
    let half_d = spec.inner_half_d_m();
    let style = light_fixture_style_for(spec.archetype);
    let ceiling_underside_y =
        (spec.clear_height_m - CEILING_LINER_THICK_M - CEILING_LINER_TOP_GAP_M).max(0.4);
    let custom_skip = if spec.has_left_vent { 2 } else { 1 };
    let mut light_keepouts = Vec::with_capacity(
        keepouts.len().saturating_sub(custom_skip) + spec.floor_cutouts.len(),
    );
    light_keepouts.extend_from_slice(&keepouts[custom_skip.min(keepouts.len())..]);
    for ex in &spec.floor_cutouts {
        if ex.max[1] > ceiling_underside_y - 0.15 {
            light_keepouts.push(*ex);
        }
    }
    let part_aabbs: Vec<([f32; 3], [f32; 3])> = partitions
        .iter()
        .filter(|w| w.collidable)
        .map(WallBox::aabb)
        .collect();
    // Collect ceiling beams, rafters, acoustic grid ribs, and upper crown trim hanging beneath
    // the ceiling liner plane (`min_y >= clear_height_m - 0.35 && min_y < ceiling_underside_y - 0.005`).
    let beam_min_threshold_y = spec.clear_height_m - LIGHT_BEAM_BAND_M;
    let beam_aabbs: Vec<([f32; 3], [f32; 3])> = arch_trim
        .iter()
        .filter_map(|p| {
            let (pmin, pmax) = p.aabb();
            (pmin[1] >= beam_min_threshold_y && pmin[1] < ceiling_underside_y - 0.005)
                .then_some((pmin, pmax))
        })
        .collect();

    let mut placements = Vec::new();

    for room in rooms {
        let w = room.width_m();
        let d = room.depth_m();
        if w < 1.2 || d < 1.2 {
            continue;
        }
        let cols = (w / 7.0).ceil().clamp(1.0, 3.0) as usize;
        let rows = (d / 7.0).ceil().clamp(1.0, 3.0) as usize;
        let panel_w = (w / (cols as f32 * 3.5)).clamp(0.55, 1.50);
        let panel_d = (d / (rows as f32 * 4.5)).clamp(0.30, 0.65);

        for r in 0..rows {
            for c in 0..cols {
                let fx = (c as f32 + 0.5) / cols as f32;
                let fz = (r as f32 + 0.5) / rows as f32;
                let cx = room.min_x_m + w * fx;
                let cz = room.min_z_m + d * fz;
                try_emit_ceiling_fixture(
                    spec,
                    style,
                    cx,
                    cz,
                    ceiling_underside_y,
                    panel_w,
                    panel_d,
                    half_w,
                    half_d,
                    &light_keepouts,
                    &part_aabbs,
                    &beam_aabbs,
                    &mut placements,
                );
            }
        }
    }

    if placements.is_empty() {
        let fallback_z = (half_d - 1.0).max(-half_d + 0.5);
        for &(dx, dz) in &[
            (0.0_f32, 0.0_f32),
            (LIGHT_NUDGE_M, 0.0),
            (-LIGHT_NUDGE_M, 0.0),
            (0.0, LIGHT_NUDGE_M),
            (0.0, -LIGHT_NUDGE_M),
        ] {
            let cand = CatalogPlacement::new(
                CatalogAssetId::CeilingRecessedSteel,
                [dx, ceiling_underside_y, fallback_z + dz],
                0.0,
            );
            if ceiling_fixture_is_clear(
                &cand,
                half_w,
                half_d,
                spec.clear_height_m,
                &light_keepouts,
                &part_aabbs,
                &beam_aabbs,
            ) {
                placements.push(cand);
                break;
            }
        }
        if placements.is_empty() {
            placements.push(CatalogPlacement::new(
                CatalogAssetId::CeilingRecessedSteel,
                [0.0, ceiling_underside_y, fallback_z],
                0.0,
            ));
        }
    }

    placements
}

fn ceiling_fixture_is_clear(
    placement: &CatalogPlacement,
    half_w: f32,
    half_d: f32,
    clear_h: f32,
    custom_keepouts: &[ExclusionBox],
    part_aabbs: &[([f32; 3], [f32; 3])],
    beam_aabbs: &[([f32; 3], [f32; 3])],
) -> bool {
    let (min, max) = placement.world_aabb();
    let in_bounds = min[0] >= -half_w + 0.02
        && max[0] <= half_w - 0.02
        && min[1] >= 0.0
        && max[1] <= clear_h
        && min[2] >= -half_d + 0.02
        && max[2] <= half_d - 0.02;
    if !in_bounds {
        return false;
    }
    if custom_keepouts.iter().any(|k| k.intersects_aabb(min, max)) {
        return false;
    }
    if part_aabbs
        .iter()
        .any(|&(pmin, pmax)| aabbs_overlap_3d(min, max, pmin, pmax, LIGHT_PART_PAD_M, 0.0))
    {
        return false;
    }
    if beam_aabbs
        .iter()
        .any(|&(bmin, bmax)| aabbs_overlap_3d(min, max, bmin, bmax, 0.01, 0.0))
    {
        return false;
    }
    true
}

#[allow(clippy::too_many_arguments)]
fn try_emit_ceiling_fixture(
    spec: &InteriorSpec,
    style: LightFixtureStyle,
    cx: f32,
    cz: f32,
    ceiling_y: f32,
    panel_w: f32,
    panel_d: f32,
    half_w: f32,
    half_d: f32,
    custom_keepouts: &[ExclusionBox],
    part_aabbs: &[([f32; 3], [f32; 3])],
    beam_aabbs: &[([f32; 3], [f32; 3])],
    placements: &mut Vec<CatalogPlacement>,
) {
    let (asset, scale) = match style {
        LightFixtureStyle::Pendant => {
            let asset = match spec.archetype {
                BuildingArchetype::WildernessLodge | BuildingArchetype::StripShopCafe => {
                    CatalogAssetId::CeilingPendantIron
                }
                _ => CatalogAssetId::CeilingPendantBrass,
            };
            (asset, [1.0, 1.0, 1.0])
        }
        LightFixtureStyle::Lantern => (CatalogAssetId::CeilingLantern, [1.0, 1.0, 1.0]),
        LightFixtureStyle::Troffer => {
            let asset = match spec.archetype {
                BuildingArchetype::MegaBlockCorporateLobby
                | BuildingArchetype::MegaBlockCommercialAtrium => CatalogAssetId::CeilingTrofferBrass,
                _ => CatalogAssetId::CeilingTrofferSteel,
            };
            let sx = (panel_w / 1.12).clamp(0.50, 1.30);
            let sz = (panel_d / 0.52).clamp(0.55, 1.20);
            (asset, [sx, 1.0, sz])
        }
        LightFixtureStyle::Recessed | LightFixtureStyle::Sconce => {
            let asset = match spec.archetype {
                BuildingArchetype::MaritimeMuseum | BuildingArchetype::BotanicalConservatory => {
                    CatalogAssetId::CeilingRecessedBrass
                }
                _ => CatalogAssetId::CeilingRecessedSteel,
            };
            (asset, [1.0, 1.0, 1.0])
        }
    };

    let nudges = [
        (0.0_f32, 0.0_f32),
        (LIGHT_NUDGE_M, 0.0),
        (-LIGHT_NUDGE_M, 0.0),
        (0.0, LIGHT_NUDGE_M),
        (0.0, -LIGHT_NUDGE_M),
        (LIGHT_NUDGE_M, LIGHT_NUDGE_M),
        (-LIGHT_NUDGE_M, LIGHT_NUDGE_M),
        (LIGHT_NUDGE_M, -LIGHT_NUDGE_M),
        (-LIGHT_NUDGE_M, -LIGHT_NUDGE_M),
    ];
    for &(dx, dz) in &nudges {
        let placement = CatalogPlacement::new(asset, [cx + dx, ceiling_y, cz + dz], 0.0)
            .with_scale(scale);
        if ceiling_fixture_is_clear(
            &placement,
            half_w,
            half_d,
            spec.clear_height_m,
            custom_keepouts,
            part_aabbs,
            beam_aabbs,
        ) {
            placements.push(placement);
            return;
        }
    }
}
