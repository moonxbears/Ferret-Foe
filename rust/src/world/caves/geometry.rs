//! Deterministic pure-Rust exterior massif and multi-chamber interior geometry planner for caves and secret areas (Godot-free).
//!
//! Coordinate convention: local origin `(0, 0, 0)` sits at the ground anchor near the geometric
//! center of the footprint, walkable interior floor top is raised to `CAVE_FLOOR_TOP_Y_M`
//! (`0.56 m`) above the flattened `y = 0.0 m` terrain pad so `6.25 m` terrain triangles (even near
//! adjacent roadbed grading skirts) never poke through any chamber floor or centerpiece pool, a
//! beveled entrance ramp grades smoothly down to the pad at `+Z`, and every outer wall carries a
//! `-8.0 m` downward foundation skirt so sloped island terrain never exposes floating gaps.

use crate::world::builders::PropKind;
use crate::world::catalog::{CatalogAssetId, CatalogPlacement};
use crate::world::caves::registry::{CaveTheme, SecretSiteKind, SecretSiteSpec};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Raised walkable cave floor top above the flattened local `y = 0.0 m` terrain pad so
/// `6.25 m` terrain mesh triangles (including adjacent urban roadbed grading skirts) never
/// intrude or z-fight with interior floors or pools.
pub const CAVE_FLOOR_TOP_Y_M: f32 = 0.56;

// Shared placement offsets keeping `registry.rs` and generated geometry locked together.
pub const CAVE_SYSTEM_DISCOVERY_OFFSET_LOCAL: [f32; 3] = [0.0, 1.4, 5.5];
pub const CAVE_SYSTEM_RELIC_OFFSET_LOCAL: [f32; 3] = [0.0, 1.65 + CAVE_FLOOR_TOP_Y_M, -10.8];
pub const CAVE_SYSTEM_FAST_TRAVEL_OFFSET_LOCAL: [f32; 3] = [0.0, 0.6, 15.0];

pub const SECRET_AREA_DISCOVERY_OFFSET_LOCAL: [f32; 3] = [0.0, 1.4, 3.8];
pub const SECRET_AREA_RELIC_OFFSET_LOCAL: [f32; 3] = [0.0, 1.55 + CAVE_FLOOR_TOP_Y_M, -4.0];
pub const SECRET_AREA_FAST_TRAVEL_OFFSET_LOCAL: [f32; 3] = [0.0, 0.6, 10.2];

// Visibility cull ranges matching `world::builders` conventions.
const VIS_RANGE_EXTERIOR_M: f32 = 285.0;
const VIS_RANGE_INTERIOR_M: f32 = 130.0;
const VIS_RANGE_DETAIL_M: f32 = 72.0;

// Canonical base dimensions for scalable non-collidable cave catalogue assets (meters).
pub const CAVE_CRYSTAL_BASE_BOT_R_M: f32 = 0.40;
pub const CAVE_CRYSTAL_BASE_HEIGHT_M: f32 = 2.0;
pub const CAVE_GLOWSHROOM_BASE_CAP_R_M: f32 = 0.70;
pub const CAVE_GLOWSHROOM_BASE_HEIGHT_M: f32 = 1.50;
pub const CAVE_CAIRN_BASE_R_M: f32 = 0.64;
pub const CAVE_STALACTITE_BASE_HEIGHT_M: f32 = 1.40;

/// Canonical node name override for the collectible spinning relic inside every cave interior.
pub const CAVE_SECRET_RELIC_NODE_NAME: &str = "SecretRelic";

/// Structural dimensions (meters).
const SKIRT_DEPTH_M: f32 = 8.0;
const FLOOR_THICK_M: f32 = 1.36;
const WALL_THICK_M: f32 = 1.2;
const CEIL_THICK_M: f32 = 1.4;
const ENTRY_RAMP_LEN_M: f32 = 2.8;
const ENTRY_RAMP_THICK_M: f32 = 0.30;
const ENTRY_RAMP_END_Y_M: f32 = -0.02;

// Hollow centerpiece rock-rimmed pool dimensions for WaterfallGrotto & SeaCave main caverns.
const CAVE_POOL_CENTER_Z_M: f32 = -1.8;
const CAVE_POOL_INNER_R_M: f32 = 2.40;
const CAVE_POOL_OUTER_R_M: f32 = 2.95;
const CAVE_POOL_RIM_HEIGHT_M: f32 = 0.34;
const CAVE_POOL_BED_HEIGHT_M: f32 = 0.04;
const CAVE_POOL_WATER_TOP_OFFSET_M: f32 = 0.18;
const CAVE_POOL_RIM_SEGS: usize = 16;

// `CaveSystem` layout bounds (all inside `exterior_radius_m = 16.0`).
const CS_PORTAL_Z_M: f32 = 9.5;
const CS_PORTAL_CLEAR_W_M: f32 = 5.0;
const CS_PORTAL_CLEAR_H_M: f32 = 4.2;
const CS_ENTRY_HALF_W_M: f32 = 3.4;
const CS_ENTRY_Z_MIN_M: f32 = 2.4;
const CS_ENTRY_H_M: f32 = 4.8;
const CS_MAIN_HALF_W_M: f32 = 6.8;
const CS_MAIN_Z_MAX_M: f32 = 2.4;
const CS_MAIN_Z_MIN_M: f32 = -6.0;
const CS_MAIN_H_M: f32 = 6.2;
const CS_THROAT_W_M: f32 = 4.4;
const CS_THROAT_H_M: f32 = 3.9;
const CS_SIDE_INNER_X_M: f32 = 6.8;
const CS_SIDE_OUTER_X_M: f32 = 10.6;
const CS_SIDE_Z_MAX_M: f32 = 0.4;
const CS_SIDE_Z_MIN_M: f32 = -4.4;
const CS_SIDE_H_M: f32 = 4.6;
const CS_SANCTUM_HALF_W_M: f32 = 4.8;
const CS_SANCTUM_Z_MAX_M: f32 = -6.0;
const CS_SANCTUM_Z_MIN_M: f32 = -13.0;
const CS_SANCTUM_H_M: f32 = 6.4;

// `SecretArea` layout bounds (all inside `exterior_radius_m = 10.5`).
const SA_PORTAL_Z_M: f32 = 6.5;
const SA_PORTAL_CLEAR_W_M: f32 = 4.6;
const SA_PORTAL_CLEAR_H_M: f32 = 3.8;
const SA_VEST_HALF_W_M: f32 = 2.8;
const SA_VEST_Z_MIN_M: f32 = 2.0;
const SA_VEST_H_M: f32 = 4.0;
const SA_ROOM_HALF_W_M: f32 = 4.6;
const SA_ROOM_Z_MAX_M: f32 = 2.0;
const SA_ROOM_Z_MIN_M: f32 = -5.8;
const SA_ROOM_H_M: f32 = 4.6;

/// Semantic material slot mapped to Godot `MaterialPalette` by the scene builder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CaveMaterial {
    CaveRockDark,
    CaveRockMoss,
    Stone,
    StoneDark,
    WoodDark,
    WoodPlank,
    WoodLog,
    Steel,
    BrassTrim,
    CrystalCyan,
    CrystalAmethyst,
    GlowMushroomCyan,
    GlowMushroomAmber,
    LampGlow,
    WarmLampGlow,
    AncientRelicGold,
    WaterPool,
    Gold,
    Brick,
    HayGold,
}

/// Box primitive descriptor for cave exterior or interior geometry.
#[derive(Debug, Clone, PartialEq)]
pub struct CaveBoxPart {
    pub name: String,
    pub center: [f32; 3],
    pub size: [f32; 3],
    pub rot_euler: [f32; 3],
    pub material: CaveMaterial,
    pub collider: bool,
    pub cast_shadow: bool,
    pub vis_range_m: f32,
}

/// Tapered cylinder/cone primitive descriptor for stalactites, pillars, crystals, mushrooms, and pedestals.
#[derive(Debug, Clone, PartialEq)]
pub struct CaveCylPart {
    pub name: String,
    pub center: [f32; 3],
    pub top_r_m: f32,
    pub bot_r_m: f32,
    pub height_m: f32,
    pub segments: u8,
    pub rot_euler: [f32; 3],
    pub material: CaveMaterial,
    pub collider: bool,
    pub cast_shadow: bool,
    pub vis_range_m: f32,
}

/// Shadowless interior `OmniLight3D` descriptor.
#[derive(Debug, Clone, PartialEq)]
pub struct CaveLightSpec {
    pub name: String,
    pub pos: [f32; 3],
    pub color_rgb: [f32; 3],
    pub range_m: f32,
    pub energy: f32,
}

/// Chaos prop placement descriptor inside a cave or secret area.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CavePropSpec {
    pub kind: PropKind,
    pub pos: [f32; 3],
    pub yaw_rad: f32,
    pub scale: f32,
}

/// Interactive launch gag kind native to secret caves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CaveGagKind {
    Geyser,
    BounceMushroom,
}

/// Launch gag pad descriptor inside a deep cave sanctum.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CaveGagSpec {
    pub kind: CaveGagKind,
    pub pos: [f32; 3],
    pub dir: [f32; 3],
    pub radius_m: f32,
    pub power: f32,
    pub label: &'static str,
}

/// Atomic catalogue object archetype placed inside a cave exterior or interior scene.
///
/// All collidable variants (`is_collidable() == true`) are fixed-size assets that MUST be placed
/// with unit scale `[1.0, 1.0, 1.0]` and zero X/Z tilt (`rot_xz_rad == [0.0, 0.0]`). Non-collidable
/// natural/decorative variants (`CaveCrystal*`, `Glowshroom*`, `StoneMarkerCairn*`, `CaveStalactite*`)
/// may scale safely per instance. Origin datums match `catalog_spec(kind.catalog_asset_id())`:
/// `FloorGrounded` for most objects, `CeilingMounted` (`y <= 0`) for `HangingLantern*`, and
/// `CenterPivoted` for `SecretRelic` (for spin/bob animation).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CaveObjectKind {
    /// Ceiling-mounted warm-lit cave entrance lantern (`CeilingMounted`, `y` in `[-0.78, 0.0]`, non-collidable).
    HangingLanternWarm,
    /// Ceiling-mounted cyan crystal cave entrance lantern (`CeilingMounted`, `y` in `[-0.78, 0.0]`, non-collidable).
    HangingLanternCyan,
    /// Ceiling-mounted bioluminescent mushroom cave entrance lantern (`CeilingMounted`, `y` in `[-0.78, 0.0]`, non-collidable).
    HangingLanternShroom,
    /// Stacked mossy threshold marker cairn with cyan crystal cap (base radius `0.64 m`, non-collidable).
    StoneMarkerCairnCyan,
    /// Stacked mossy threshold marker cairn with warm lantern cap (base radius `0.64 m`, non-collidable).
    StoneMarkerCairnWarm,
    /// Stacked mossy threshold marker cairn with golden relic cap (base radius `0.64 m`, non-collidable).
    StoneMarkerCairnGold,
    /// Stacked mossy threshold marker cairn with sea-teal cap (base radius `0.64 m`, non-collidable).
    StoneMarkerCairnSea,
    /// Upright wooden entrance clue signpost (`1.98 m` tall, collidable, jaunty board baked in mesh).
    CaveClueSignpost,
    /// Tapered hexagonal cyan quartz crystal spire (base `r = 0.40 m`, `h = 2.0 m`, non-collidable).
    CaveCrystalCyan,
    /// Tapered hexagonal amethyst crystal spire (base `r = 0.40 m`, `h = 2.0 m`, non-collidable).
    CaveCrystalAmethyst,
    /// Bioluminescent cyan glowshroom with stem + cap (base `cap_r = 0.70 m`, `stem_h = 1.50 m`, non-collidable).
    GlowshroomCyan,
    /// Bioluminescent amber glowshroom with stem + cap (base `cap_r = 0.70 m`, `stem_h = 1.50 m`, non-collidable).
    GlowshroomAmber,
    /// Hanging dark-rock ceiling stalactite (tip at `y = 0`, ceiling anchor at `y = 1.40 m`, non-collidable).
    CaveStalactiteRock,
    /// Hanging dark-stone ceiling stalactite (tip at `y = 0`, ceiling anchor at `y = 1.40 m`, non-collidable).
    CaveStalactiteStone,
    /// Sanctum relic pedestal with timber-trimmed column (`r = 1.15 m`, `h = 1.11 m`, collidable).
    RelicPedestalWood,
    /// Sanctum relic pedestal with stone-trimmed column (`r = 1.15 m`, `h = 1.11 m`, collidable).
    RelicPedestalStone,
    /// Sanctum relic pedestal with brass-trimmed column (`r = 1.15 m`, `h = 1.11 m`, collidable).
    RelicPedestalBrass,
    /// Sanctum relic pedestal with steel-trimmed column (`r = 1.15 m`, `h = 1.11 m`, collidable).
    RelicPedestalSteel,
    /// Collectible spinning golden/amethyst cave relic (center-pivoted, non-collidable).
    SecretRelic,
    /// Interior decorative vault column in brass trim (`r = 0.42 m`, `h = 4.6 m`, non-collidable).
    VaultColumnBrass,
    /// Interior decorative vault column in carved stone (`r = 0.42 m`, `h = 4.6 m`, non-collidable).
    VaultColumnStone,
    /// Heavy timber cellar storage shelf (`0.95 × 1.30 × 2.80 m`, collidable).
    CellarStorageShelfWood,
    /// Heavy steel utility vault storage shelf (`0.95 × 1.30 × 2.80 m`, collidable).
    CellarStorageShelfSteel,
    /// Glowing side-branch stash marker spire (`r = 0.55 m`, `h = 1.80 m`, non-collidable).
    CaveStashMarker,
    /// Bioluminescent amber bounce-mushroom launch pad (`r = 1.32 m`, `h = 0.24 m`, non-collidable).
    BounceMushroomPad,
    /// Thermal crystal geyser launch pad (`r = 1.32 m`, `h = 0.24 m`, non-collidable).
    CaveGeyserPad,
}

impl CaveObjectKind {
    /// Map this cave object archetype to its canonical standalone [`CatalogAssetId`].
    #[inline]
    pub const fn catalog_asset_id(self) -> CatalogAssetId {
        match self {
            Self::HangingLanternWarm => CatalogAssetId::HangingLanternWarm,
            Self::HangingLanternCyan => CatalogAssetId::HangingLanternCyan,
            Self::HangingLanternShroom => CatalogAssetId::HangingLanternShroom,
            Self::StoneMarkerCairnCyan => CatalogAssetId::StoneMarkerCairnCyan,
            Self::StoneMarkerCairnWarm => CatalogAssetId::StoneMarkerCairnWarm,
            Self::StoneMarkerCairnGold => CatalogAssetId::StoneMarkerCairnGold,
            Self::StoneMarkerCairnSea => CatalogAssetId::StoneMarkerCairnSea,
            Self::CaveClueSignpost => CatalogAssetId::CaveClueSignpost,
            Self::CaveCrystalCyan => CatalogAssetId::CaveCrystalCyan,
            Self::CaveCrystalAmethyst => CatalogAssetId::CaveCrystalAmethyst,
            Self::GlowshroomCyan => CatalogAssetId::GlowshroomCyan,
            Self::GlowshroomAmber => CatalogAssetId::GlowshroomAmber,
            Self::CaveStalactiteRock => CatalogAssetId::CaveStalactiteRock,
            Self::CaveStalactiteStone => CatalogAssetId::CaveStalactiteStone,
            Self::RelicPedestalWood => CatalogAssetId::RelicPedestalWood,
            Self::RelicPedestalStone => CatalogAssetId::RelicPedestalStone,
            Self::RelicPedestalBrass => CatalogAssetId::RelicPedestalBrass,
            Self::RelicPedestalSteel => CatalogAssetId::RelicPedestalSteel,
            Self::SecretRelic => CatalogAssetId::SecretRelic,
            Self::VaultColumnBrass => CatalogAssetId::VaultColumnBrass,
            Self::VaultColumnStone => CatalogAssetId::VaultColumnStone,
            Self::CellarStorageShelfWood => CatalogAssetId::CellarStorageShelfWood,
            Self::CellarStorageShelfSteel => CatalogAssetId::CellarStorageShelfSteel,
            Self::CaveStashMarker => CatalogAssetId::CaveStashMarker,
            Self::BounceMushroomPad => CatalogAssetId::BounceMushroomPad,
            Self::CaveGeyserPad => CatalogAssetId::CaveGeyserPad,
        }
    }

    /// Returns `true` if this catalogue asset owns a `StaticBody3D` physics collider.
    #[inline]
    pub const fn is_collidable(self) -> bool {
        matches!(
            self,
            Self::CaveClueSignpost
                | Self::RelicPedestalWood
                | Self::RelicPedestalStone
                | Self::RelicPedestalBrass
                | Self::RelicPedestalSteel
                | Self::CellarStorageShelfWood
                | Self::CellarStorageShelfSteel
        )
    }

    /// Grounded local collider AABB `(min, max)` in meters for collidable cave catalogue assets.
    #[inline]
    pub const fn collider_local_aabb(self) -> Option<([f32; 3], [f32; 3])> {
        match self {
            Self::CaveClueSignpost => Some(([-0.11, 0.0, -0.11], [0.11, 2.0, 0.11])),
            Self::RelicPedestalWood
            | Self::RelicPedestalStone
            | Self::RelicPedestalBrass
            | Self::RelicPedestalSteel => Some(([-1.15, 0.0, -1.15], [1.15, 1.11, 1.15])),
            Self::CellarStorageShelfWood | Self::CellarStorageShelfSteel => {
                Some(([-0.475, 0.0, -1.4], [0.475, 1.3, 1.4]))
            }
            _ => None,
        }
    }
}

/// Independent catalogue object placement separated from pure cave rock/chamber architecture.
#[derive(Debug, Clone, PartialEq)]
pub struct CaveObjectPlacement {
    pub kind: CaveObjectKind,
    pub pos_m: [f32; 3],
    pub yaw_rad: f32,
    /// Additional `[pitch_x, roll_z]` tilt in radians for non-collidable crystals, shrooms, and signs.
    pub rot_xz_rad: [f32; 2],
    pub scale: [f32; 3],
    /// Optional explicit Godot node name (e.g. `Some("SecretRelic")` for `CaveStreamer` lookup).
    pub node_name_override: Option<&'static str>,
}

impl CaveObjectPlacement {
    /// Convert this cave object descriptor into a canonical [`CatalogPlacement`] ready for
    /// `CatalogLibrary::instantiate`.
    pub fn to_catalog_placement(&self) -> CatalogPlacement {
        let mut p = CatalogPlacement::new(self.kind.catalog_asset_id(), self.pos_m, self.yaw_rad)
            .with_tilt(self.rot_xz_rad[0], self.rot_xz_rad[1])
            .with_scale(self.scale);
        if let Some(name) = self.node_name_override {
            p = p.with_name(name);
        }
        p
    }

    /// Full `[x, y, z]` Euler rotation in radians matching Godot's default YXZ order.
    #[inline]
    pub const fn rot_euler(&self) -> [f32; 3] {
        [self.rot_xz_rad[0], self.yaw_rad, self.rot_xz_rad[1]]
    }

    /// World-space (cave-local) AABB `(min, max)` for collidable placements, accounting for `yaw_rad`.
    pub fn world_collider_aabb(&self) -> Option<([f32; 3], [f32; 3])> {
        let (lmin, lmax) = self.kind.collider_local_aabb()?;
        let hx = (lmax[0] - lmin[0]) * 0.5 * self.scale[0];
        let hz = (lmax[2] - lmin[2]) * 0.5 * self.scale[2];
        let cx_local = (lmin[0] + lmax[0]) * 0.5 * self.scale[0];
        let cz_local = (lmin[2] + lmax[2]) * 0.5 * self.scale[2];
        let (s, c) = self.yaw_rad.sin_cos();
        let rx = hx * c.abs() + hz * s.abs();
        let rz = hx * s.abs() + hz * c.abs();
        let cx = self.pos_m[0] + cx_local * c + cz_local * s;
        let cz = self.pos_m[2] - cx_local * s + cz_local * c;
        let min_y = self.pos_m[1] + lmin[1] * self.scale[1];
        let max_y = self.pos_m[1] + lmax[1] * self.scale[1];
        Some(([cx - rx, min_y, cz - rz], [cx + rx, max_y, cz + rz]))
    }
}

/// Exterior shell, massif boulders, portal frame, and separated exterior catalogue objects.
#[derive(Debug, Clone, PartialEq)]
pub struct CaveExteriorPlan {
    pub boxes: Vec<CaveBoxPart>,
    pub cyls: Vec<CaveCylPart>,
    pub objects: Vec<CaveObjectPlacement>,
    pub entrance_portal_center: [f32; 3],
    pub entrance_clear_width_m: f32,
    pub entrance_clear_height_m: f32,
}

/// Interior chamber architecture, separated catalogue objects, lights, props, gags, and relic anchor.
#[derive(Debug, Clone, PartialEq)]
pub struct CaveInteriorPlan {
    pub boxes: Vec<CaveBoxPart>,
    pub cyls: Vec<CaveCylPart>,
    pub objects: Vec<CaveObjectPlacement>,
    pub lights: Vec<CaveLightSpec>,
    pub props: Vec<CavePropSpec>,
    pub gags: Vec<CaveGagSpec>,
    pub probe_center: [f32; 3],
    pub probe_size: [f32; 3],
    pub relic_pos: [f32; 3],
}

#[derive(Clone, Copy)]
struct ThemePalette {
    wall: CaveMaterial,
    floor: CaveMaterial,
    trim: CaveMaterial,
    cap: CaveMaterial,
    light_rgb: [f32; 3],
    accent_rgb: [f32; 3],
}

fn theme_palette(theme: CaveTheme) -> ThemePalette {
    match theme {
        CaveTheme::CrystalMine => ThemePalette {
            wall: CaveMaterial::CaveRockDark,
            floor: CaveMaterial::StoneDark,
            trim: CaveMaterial::WoodDark,
            cap: CaveMaterial::CaveRockMoss,
            light_rgb: [0.42, 0.88, 1.0],
            accent_rgb: [0.76, 0.45, 1.0],
        },
        CaveTheme::WaterfallGrotto => ThemePalette {
            wall: CaveMaterial::CaveRockDark,
            floor: CaveMaterial::CaveRockMoss,
            trim: CaveMaterial::StoneDark,
            cap: CaveMaterial::CaveRockMoss,
            light_rgb: [0.46, 0.90, 0.96],
            accent_rgb: [0.55, 0.95, 0.82],
        },
        CaveTheme::SmugglerDen => ThemePalette {
            wall: CaveMaterial::CaveRockDark,
            floor: CaveMaterial::WoodPlank,
            trim: CaveMaterial::WoodLog,
            cap: CaveMaterial::CaveRockMoss,
            light_rgb: [1.0, 0.72, 0.36],
            accent_rgb: [1.0, 0.84, 0.48],
        },
        CaveTheme::Glowshroom => ThemePalette {
            wall: CaveMaterial::CaveRockDark,
            floor: CaveMaterial::CaveRockMoss,
            trim: CaveMaterial::WoodDark,
            cap: CaveMaterial::CaveRockMoss,
            light_rgb: [0.32, 0.95, 0.82],
            accent_rgb: [1.0, 0.70, 0.28],
        },
        CaveTheme::SeaCave => ThemePalette {
            wall: CaveMaterial::StoneDark,
            floor: CaveMaterial::CaveRockDark,
            trim: CaveMaterial::Stone,
            cap: CaveMaterial::CaveRockMoss,
            light_rgb: [0.38, 0.82, 0.96],
            accent_rgb: [1.0, 0.76, 0.42],
        },
        CaveTheme::AncientVault => ThemePalette {
            wall: CaveMaterial::StoneDark,
            floor: CaveMaterial::Stone,
            trim: CaveMaterial::BrassTrim,
            cap: CaveMaterial::CaveRockMoss,
            light_rgb: [1.0, 0.82, 0.44],
            accent_rgb: [0.96, 0.72, 0.28],
        },
        CaveTheme::MaintenanceTunnel => ThemePalette {
            wall: CaveMaterial::StoneDark,
            floor: CaveMaterial::Stone,
            trim: CaveMaterial::Steel,
            cap: CaveMaterial::Brick,
            light_rgb: [1.0, 0.76, 0.38],
            accent_rgb: [0.95, 0.60, 0.26],
        },
    }
}

fn push_box(
    out: &mut Vec<CaveBoxPart>,
    name: impl Into<String>,
    center: [f32; 3],
    size: [f32; 3],
    rot_euler: [f32; 3],
    material: CaveMaterial,
    collider: bool,
    cast_shadow: bool,
    vis_range_m: f32,
) {
    out.push(CaveBoxPart {
        name: name.into(),
        center,
        size,
        rot_euler,
        material,
        collider,
        cast_shadow,
        vis_range_m,
    });
}

fn push_cyl(
    out: &mut Vec<CaveCylPart>,
    name: impl Into<String>,
    center: [f32; 3],
    top_r_m: f32,
    bot_r_m: f32,
    height_m: f32,
    segments: u8,
    rot_euler: [f32; 3],
    material: CaveMaterial,
    collider: bool,
    cast_shadow: bool,
    vis_range_m: f32,
) {
    out.push(CaveCylPart {
        name: name.into(),
        center,
        top_r_m,
        bot_r_m,
        height_m,
        segments,
        rot_euler,
        material,
        collider,
        cast_shadow,
        vis_range_m,
    });
}

/// Emit a solid wall segment spanning `y = -SKIRT_DEPTH_M .. height_m` along an X or Z edge.
#[allow(clippy::too_many_arguments)]
fn push_skirted_wall(
    out: &mut Vec<CaveBoxPart>,
    name: &str,
    x_center: f32,
    z_center: f32,
    sx: f32,
    sz: f32,
    top_y_m: f32,
    material: CaveMaterial,
) {
    let total_h = top_y_m + SKIRT_DEPTH_M;
    let cy = top_y_m - total_h * 0.5;
    push_box(
        out,
        name,
        [x_center, cy, z_center],
        [sx, total_h, sz],
        [0.0, 0.0, 0.0],
        material,
        true,
        true,
        VIS_RANGE_EXTERIOR_M,
    );
}

/// Emit a front wall with a centered open doorway/portal (`clear_w` × `clear_h`) and `-6 m` skirts.
#[allow(clippy::too_many_arguments)]
fn push_portal_wall(
    out: &mut Vec<CaveBoxPart>,
    prefix: &str,
    z_center: f32,
    total_half_w: f32,
    wall_h: f32,
    clear_w: f32,
    clear_h: f32,
    material: CaveMaterial,
) {
    let side_w = ((total_half_w * 2.0 - clear_w) * 0.5).max(0.8);
    let side_x = clear_w * 0.5 + side_w * 0.5;
    push_skirted_wall(
        out,
        &format!("{prefix}_Left"),
        -side_x,
        z_center,
        side_w,
        WALL_THICK_M,
        wall_h,
        material,
    );
    push_skirted_wall(
        out,
        &format!("{prefix}_Right"),
        side_x,
        z_center,
        side_w,
        WALL_THICK_M,
        wall_h,
        material,
    );
    let lintel_h = (wall_h - clear_h).max(0.6);
    push_box(
        out,
        &format!("{prefix}_Lintel"),
        [0.0, clear_h + lintel_h * 0.5, z_center],
        [clear_w + 0.4, lintel_h, WALL_THICK_M],
        [0.0, 0.0, 0.0],
        material,
        true,
        true,
        VIS_RANGE_EXTERIOR_M,
    );
}

/// Build the exterior rock massif/vault shell, portal frame, and entrance clues for `spec`.
pub fn generate_cave_exterior(spec: &SecretSiteSpec) -> CaveExteriorPlan {
    let mut rng = StdRng::seed_from_u64(spec.seed ^ 0xE77E_5EED);
    let pal = theme_palette(spec.theme);
    match spec.kind {
        SecretSiteKind::CaveSystem => build_cave_system_exterior(spec, pal, &mut rng),
        SecretSiteKind::SecretArea => build_secret_area_exterior(spec, pal, &mut rng),
    }
}

/// Build the multi-chamber interior, lights, props, launch gags, and relic pedestal for `spec`.
pub fn generate_cave_interior(spec: &SecretSiteSpec) -> CaveInteriorPlan {
    let mut rng = StdRng::seed_from_u64(spec.seed ^ 0x1A7E_5EED);
    let pal = theme_palette(spec.theme);
    match spec.kind {
        SecretSiteKind::CaveSystem => build_cave_system_interior(spec, pal, &mut rng),
        SecretSiteKind::SecretArea => build_secret_area_interior(spec, pal, &mut rng),
    }
}

/// Choose the side branch direction (`-1.0` west, `+1.0` east) deterministically from the site seed.
fn side_branch_sign(spec: &SecretSiteSpec) -> f32 {
    if spec.seed & 1 == 0 { 1.0 } else { -1.0 }
}

/// Canonical cave-local XZ bounds `(min_xz, max_xz)` of the interior chamber floor and outer
/// perimeter walls (shared by `heightfield.rs` pad flattening, `grass_maps.rs` exclusions, and tests).
pub fn cave_interior_floor_local_bounds(spec: &SecretSiteSpec) -> ([f32; 2], [f32; 2]) {
    match spec.kind {
        SecretSiteKind::CaveSystem => {
            let branch_s = side_branch_sign(spec);
            let min_x = if branch_s < 0.0 {
                -(CS_SIDE_OUTER_X_M + 0.7)
            } else {
                -(CS_MAIN_HALF_W_M + 0.6)
            };
            let max_x = if branch_s > 0.0 {
                CS_SIDE_OUTER_X_M + 0.7
            } else {
                CS_MAIN_HALF_W_M + 0.6
            };
            ([min_x, CS_SANCTUM_Z_MIN_M - 0.4], [max_x, CS_PORTAL_Z_M + 0.5])
        }
        SecretSiteKind::SecretArea => (
            [-(SA_ROOM_HALF_W_M + 0.6), SA_ROOM_Z_MIN_M - 0.4],
            [SA_ROOM_HALF_W_M + 0.6, SA_PORTAL_Z_M + 0.5],
        ),
    }
}

/// Emit a smooth beveled threshold ramp descending from `(z_top, CAVE_FLOOR_TOP_Y_M)` to
/// `(z_top + ENTRY_RAMP_LEN_M, ENTRY_RAMP_END_Y_M)` so the raised cave floor meets the flattened
/// terrain pad with zero step or gap.
fn push_entry_ramp(
    out: &mut Vec<CaveBoxPart>,
    z_top: f32,
    width_m: f32,
    material: CaveMaterial,
) {
    let drop_m = CAVE_FLOOR_TOP_Y_M - ENTRY_RAMP_END_Y_M;
    let slant_len = ENTRY_RAMP_LEN_M.hypot(drop_m);
    let pitch_x = drop_m.atan2(ENTRY_RAMP_LEN_M);
    let (sp, cp) = pitch_x.sin_cos();
    let mid_y = 0.5 * (CAVE_FLOOR_TOP_Y_M + ENTRY_RAMP_END_Y_M);
    let mid_z = z_top + ENTRY_RAMP_LEN_M * 0.5;
    let half_t = ENTRY_RAMP_THICK_M * 0.5;
    // Offset along inward face normal `(0, -cp, -sp)` so the top face connects flush at `z_top`.
    push_box(
        out,
        "Floor_EntryRamp",
        [0.0, mid_y - half_t * cp, mid_z - half_t * sp],
        [width_m, ENTRY_RAMP_THICK_M, slant_len],
        [pitch_x, 0.0, 0.0],
        material,
        true,
        false,
        VIS_RANGE_INTERIOR_M,
    );
}

fn push_object(
    out: &mut Vec<CaveObjectPlacement>,
    kind: CaveObjectKind,
    pos_m: [f32; 3],
    yaw_rad: f32,
    rot_xz_rad: [f32; 2],
    scale: [f32; 3],
    node_name_override: Option<&'static str>,
) {
    out.push(CaveObjectPlacement {
        kind,
        pos_m,
        yaw_rad,
        rot_xz_rad,
        scale,
        node_name_override,
    });
}

fn relic_pedestal_kind(theme: CaveTheme) -> CaveObjectKind {
    match theme {
        CaveTheme::CrystalMine | CaveTheme::Glowshroom | CaveTheme::SmugglerDen => {
            CaveObjectKind::RelicPedestalWood
        }
        CaveTheme::WaterfallGrotto | CaveTheme::SeaCave => CaveObjectKind::RelicPedestalStone,
        CaveTheme::AncientVault => CaveObjectKind::RelicPedestalBrass,
        CaveTheme::MaintenanceTunnel => CaveObjectKind::RelicPedestalSteel,
    }
}

fn mouth_lantern_kind(theme: CaveTheme) -> CaveObjectKind {
    match theme {
        CaveTheme::CrystalMine => CaveObjectKind::HangingLanternCyan,
        CaveTheme::Glowshroom => CaveObjectKind::HangingLanternShroom,
        _ => CaveObjectKind::HangingLanternWarm,
    }
}

fn mouth_cairn_kind(theme: CaveTheme) -> CaveObjectKind {
    match theme {
        CaveTheme::WaterfallGrotto => CaveObjectKind::StoneMarkerCairnCyan,
        CaveTheme::SeaCave => CaveObjectKind::StoneMarkerCairnSea,
        CaveTheme::AncientVault => CaveObjectKind::StoneMarkerCairnGold,
        _ => CaveObjectKind::StoneMarkerCairnWarm,
    }
}

fn build_portal_storytelling(
    boxes: &mut Vec<CaveBoxPart>,
    objects: &mut Vec<CaveObjectPlacement>,
    theme: CaveTheme,
    pal: ThemePalette,
    portal_z: f32,
    clear_w: f32,
    clear_h: f32,
    rng: &mut StdRng,
) {
    let half_w = clear_w * 0.5;
    let frame_z = portal_z + 0.65;
    let frame_mat = match theme {
        CaveTheme::CrystalMine | CaveTheme::SmugglerDen | CaveTheme::Glowshroom => pal.trim,
        CaveTheme::MaintenanceTunnel => CaveMaterial::Steel,
        _ => CaveMaterial::Stone,
    };

    // Heavy portal posts, structural lantern brackets, and separated entrance catalogue objects.
    for (label, sx) in [("Left", -1.0_f32), ("Right", 1.0_f32)] {
        let px = sx * (half_w + 0.42);
        push_box(
            boxes,
            format!("PortalPost_{label}"),
            [px, clear_h * 0.5, frame_z],
            [0.62, clear_h + 0.5, 0.72],
            [0.0, 0.0, 0.0],
            frame_mat,
            false,
            true,
            VIS_RANGE_EXTERIOR_M,
        );
        // Structural timber hook pegged onto each portal post, carrying a standalone hanging lantern.
        let clue_x = sx * (half_w + 1.05);
        push_box(
            boxes,
            format!("PortalLanternBracket_{label}"),
            [px + sx * 0.45, clear_h - 0.55, frame_z + 0.25],
            [0.7, 0.14, 0.14],
            [0.0, 0.0, 0.0],
            CaveMaterial::WoodDark,
            false,
            false,
            VIS_RANGE_DETAIL_M,
        );
        push_object(
            objects,
            mouth_lantern_kind(theme),
            [px + sx * 0.72, clear_h - 0.58, frame_z + 0.25],
            if sx < 0.0 { PI } else { 0.0 },
            [0.0, 0.0],
            [1.0, 1.0, 1.0],
            None,
        );

        // Environmental clue cluster outside each side of the mouth.
        match theme {
            CaveTheme::CrystalMine => {
                for j in 0..2 {
                    let h = rng.gen_range(1.1..2.0);
                    let tilt = rng.gen_range(-0.35..0.35);
                    let bot_r = rng.gen_range(0.24..0.38);
                    let rx = rng.gen_range(-0.2..0.2);
                    let yaw = rng.gen_range(0.0..TAU);
                    let r_scale = bot_r / CAVE_CRYSTAL_BASE_BOT_R_M;
                    push_object(
                        objects,
                        if j == 0 {
                            CaveObjectKind::CaveCrystalCyan
                        } else {
                            CaveObjectKind::CaveCrystalAmethyst
                        },
                        [
                            clue_x + sx * (j as f32 * 0.55),
                            -0.05 * h,
                            frame_z + 0.4 + j as f32 * 0.45,
                        ],
                        yaw,
                        [rx, tilt],
                        [r_scale, h / CAVE_CRYSTAL_BASE_HEIGHT_M, r_scale],
                        None,
                    );
                }
            }
            CaveTheme::Glowshroom => {
                for j in 0..2 {
                    let h = rng.gen_range(0.65..1.25);
                    let lean = rng.gen_range(-0.12..0.12);
                    let cap_r = rng.gen_range(0.42..0.62);
                    let r_scale = cap_r / CAVE_GLOWSHROOM_BASE_CAP_R_M;
                    push_object(
                        objects,
                        if j == 0 {
                            CaveObjectKind::GlowshroomCyan
                        } else {
                            CaveObjectKind::GlowshroomAmber
                        },
                        [
                            clue_x + sx * (j as f32 * 0.5),
                            0.0,
                            frame_z + 0.55 + j as f32 * 0.35,
                        ],
                        0.0,
                        [0.0, lean],
                        [r_scale, h / CAVE_GLOWSHROOM_BASE_HEIGHT_M, r_scale],
                        None,
                    );
                }
            }
            _ => {
                // Mossy marker cairn flanking the entrance threshold.
                let base_r = rng.gen_range(0.55..0.72);
                let yaw = rng.gen_range(0.0..TAU);
                let r_scale = base_r / CAVE_CAIRN_BASE_R_M;
                push_object(
                    objects,
                    mouth_cairn_kind(theme),
                    [clue_x + sx * 0.25, 0.0, frame_z + 0.55],
                    yaw,
                    [0.0, 0.0],
                    [r_scale, 1.0, r_scale],
                    None,
                );
            }
        }
    }

    // Overhead lintel beam / keystone arch cap (pure portal architecture).
    push_box(
        boxes,
        "PortalLintelBeam",
        [0.0, clear_h + 0.38, frame_z],
        [clear_w + 1.55, 0.72, 0.88],
        [0.0, 0.0, 0.0],
        frame_mat,
        false,
        true,
        VIS_RANGE_EXTERIOR_M,
    );
    push_box(
        boxes,
        "PortalKeystone",
        [0.0, clear_h + 0.58, frame_z + 0.22],
        [0.95, 0.92, 0.62],
        [0.0, 0.0, 0.0],
        if matches!(theme, CaveTheme::AncientVault) {
            CaveMaterial::BrassTrim
        } else {
            pal.cap
        },
        false,
        true,
        VIS_RANGE_EXTERIOR_M,
    );

    // Subtle wooden warning/clue signpost on the right side outside the entrance apron.
    // Keep StaticBody3D strictly upright (jaunty board angle is baked into `CaveClueSignpost`'s mesh).
    let sign_yaw_jitter = rng.gen_range(-0.08..0.08);
    push_object(
        objects,
        CaveObjectKind::CaveClueSignpost,
        [half_w + 1.85, 0.0, frame_z + 1.1],
        -0.22 + sign_yaw_jitter,
        [0.0, 0.0],
        [1.0, 1.0, 1.0],
        None,
    );
}

fn build_cave_system_exterior(
    spec: &SecretSiteSpec,
    pal: ThemePalette,
    rng: &mut StdRng,
) -> CaveExteriorPlan {
    let mut boxes = Vec::new();
    let mut cyls = Vec::new();
    let mut objects = Vec::new();
    let branch_s = side_branch_sign(spec);

    // Outer skirted perimeter walls sealing all chambers down to `y = -6.0 m`.
    push_portal_wall(
        &mut boxes,
        "ExtEntryFront",
        CS_PORTAL_Z_M,
        CS_ENTRY_HALF_W_M + WALL_THICK_M * 0.5,
        CS_ENTRY_H_M + CEIL_THICK_M,
        CS_PORTAL_CLEAR_W_M,
        CS_PORTAL_CLEAR_H_M,
        pal.wall,
    );
    for (label, sx) in [("Left", -1.0_f32), ("Right", 1.0_f32)] {
        push_skirted_wall(
            &mut boxes,
            &format!("ExtEntrySide_{label}"),
            sx * (CS_ENTRY_HALF_W_M + WALL_THICK_M * 0.5),
            (CS_PORTAL_Z_M + CS_ENTRY_Z_MIN_M) * 0.5,
            WALL_THICK_M,
            (CS_PORTAL_Z_M - CS_ENTRY_Z_MIN_M) + WALL_THICK_M,
            CS_ENTRY_H_M + CEIL_THICK_M,
            pal.wall,
        );
    }

    // Shoulders closing the transition from Entry Gallery to wider Main Cavern.
    for (label, sx) in [("Left", -1.0_f32), ("Right", 1.0_f32)] {
        let shoulder_w = (CS_MAIN_HALF_W_M - CS_ENTRY_HALF_W_M) + WALL_THICK_M;
        push_skirted_wall(
            &mut boxes,
            &format!("ExtMainFrontShoulder_{label}"),
            sx * (CS_ENTRY_HALF_W_M + shoulder_w * 0.5),
            CS_MAIN_Z_MAX_M,
            shoulder_w,
            WALL_THICK_M,
            CS_MAIN_H_M + CEIL_THICK_M,
            pal.wall,
        );
    }

    // Main Cavern solid side wall on non-branch side, and partial cheeks on branch side.
    let solid_sx = -branch_s;
    push_skirted_wall(
        &mut boxes,
        "ExtMainSolidWall",
        solid_sx * (CS_MAIN_HALF_W_M + WALL_THICK_M * 0.5),
        (CS_MAIN_Z_MAX_M + CS_MAIN_Z_MIN_M) * 0.5,
        WALL_THICK_M,
        (CS_MAIN_Z_MAX_M - CS_MAIN_Z_MIN_M) + WALL_THICK_M,
        CS_MAIN_H_M + CEIL_THICK_M,
        pal.wall,
    );
    // Branch-side main cheeks leaving the full open side-branch doorway (`z = -4.4 .. +0.4`, width `4.8 m`).
    let cheek_f_len = (CS_MAIN_Z_MAX_M + WALL_THICK_M * 0.5) - CS_SIDE_Z_MAX_M;
    push_skirted_wall(
        &mut boxes,
        "ExtMainBranchCheek_F",
        branch_s * (CS_MAIN_HALF_W_M + WALL_THICK_M * 0.5),
        CS_SIDE_Z_MAX_M + cheek_f_len * 0.5,
        WALL_THICK_M,
        cheek_f_len,
        CS_MAIN_H_M + CEIL_THICK_M,
        pal.wall,
    );
    let cheek_b_len = CS_SIDE_Z_MIN_M - (CS_MAIN_Z_MIN_M - WALL_THICK_M * 0.5);
    push_skirted_wall(
        &mut boxes,
        "ExtMainBranchCheek_B",
        branch_s * (CS_MAIN_HALF_W_M + WALL_THICK_M * 0.5),
        CS_SIDE_Z_MIN_M - cheek_b_len * 0.5,
        WALL_THICK_M,
        cheek_b_len,
        CS_MAIN_H_M + CEIL_THICK_M,
        pal.wall,
    );
    // Seal the vertical step between Side Branch ceiling (`CS_SIDE_H_M`) and Main Cavern roof.
    let branch_lintel_h = (CS_MAIN_H_M + CEIL_THICK_M) - CS_SIDE_H_M;
    push_box(
        &mut boxes,
        "ExtMainBranchLintel",
        [
            branch_s * (CS_MAIN_HALF_W_M + WALL_THICK_M * 0.5),
            CS_SIDE_H_M + branch_lintel_h * 0.5,
            (CS_SIDE_Z_MAX_M + CS_SIDE_Z_MIN_M) * 0.5,
        ],
        [
            WALL_THICK_M,
            branch_lintel_h,
            (CS_SIDE_Z_MAX_M - CS_SIDE_Z_MIN_M) + WALL_THICK_M,
        ],
        [0.0, 0.0, 0.0],
        pal.wall,
        true,
        true,
        VIS_RANGE_EXTERIOR_M,
    );

    // Side Branch outer walls wrapping `(CS_SIDE_INNER_X_M .. CS_SIDE_OUTER_X_M)`.
    let side_depth_x = CS_SIDE_OUTER_X_M - CS_SIDE_INNER_X_M;
    let side_mid_x = branch_s * (CS_SIDE_INNER_X_M + side_depth_x * 0.5);
    push_skirted_wall(
        &mut boxes,
        "ExtSideEndWall",
        branch_s * (CS_SIDE_OUTER_X_M + WALL_THICK_M * 0.5),
        (CS_SIDE_Z_MAX_M + CS_SIDE_Z_MIN_M) * 0.5,
        WALL_THICK_M,
        (CS_SIDE_Z_MAX_M - CS_SIDE_Z_MIN_M) + WALL_THICK_M * 2.0,
        CS_SIDE_H_M + CEIL_THICK_M,
        pal.wall,
    );
    for (label, z_edge) in [("Front", CS_SIDE_Z_MAX_M), ("Back", CS_SIDE_Z_MIN_M)] {
        let z_sign = if z_edge > -2.0 { 1.0 } else { -1.0 };
        push_skirted_wall(
            &mut boxes,
            &format!("ExtSideWall_{label}"),
            side_mid_x,
            z_edge + z_sign * WALL_THICK_M * 0.5,
            side_depth_x + WALL_THICK_M,
            WALL_THICK_M,
            CS_SIDE_H_M + CEIL_THICK_M,
            pal.wall,
        );
    }

    // Shoulders narrowing Main Cavern into Deep Sanctum, plus Sanctum side & rear walls.
    for (label, sx) in [("Left", -1.0_f32), ("Right", 1.0_f32)] {
        let shoulder_w = (CS_MAIN_HALF_W_M - CS_SANCTUM_HALF_W_M) + WALL_THICK_M;
        push_skirted_wall(
            &mut boxes,
            &format!("ExtSanctumShoulder_{label}"),
            sx * (CS_SANCTUM_HALF_W_M + shoulder_w * 0.5),
            CS_SANCTUM_Z_MAX_M,
            shoulder_w,
            WALL_THICK_M,
            CS_MAIN_H_M + CEIL_THICK_M,
            pal.wall,
        );
        push_skirted_wall(
            &mut boxes,
            &format!("ExtSanctumSide_{label}"),
            sx * (CS_SANCTUM_HALF_W_M + WALL_THICK_M * 0.5),
            (CS_SANCTUM_Z_MAX_M + CS_SANCTUM_Z_MIN_M) * 0.5,
            WALL_THICK_M,
            (CS_SANCTUM_Z_MAX_M - CS_SANCTUM_Z_MIN_M) + WALL_THICK_M,
            CS_SANCTUM_H_M + CEIL_THICK_M,
            pal.wall,
        );
    }
    push_skirted_wall(
        &mut boxes,
        "ExtSanctumBackWall",
        0.0,
        CS_SANCTUM_Z_MIN_M - WALL_THICK_M * 0.5,
        (CS_SANCTUM_HALF_W_M + WALL_THICK_M) * 2.0,
        WALL_THICK_M,
        CS_SANCTUM_H_M + CEIL_THICK_M,
        pal.wall,
    );

    // Structural ceiling roofs (solid collider so cave never leaks sunlight/player).
    push_box(
        &mut boxes,
        "ExtEntryRoof",
        [0.0, CS_ENTRY_H_M + CEIL_THICK_M * 0.5, (CS_PORTAL_Z_M + CS_ENTRY_Z_MIN_M) * 0.5],
        [(CS_ENTRY_HALF_W_M + WALL_THICK_M) * 2.0, CEIL_THICK_M, CS_PORTAL_Z_M - CS_ENTRY_Z_MIN_M + WALL_THICK_M],
        [0.0, 0.0, 0.0],
        pal.wall,
        true,
        true,
        VIS_RANGE_EXTERIOR_M,
    );
    push_box(
        &mut boxes,
        "ExtMainRoof",
        [0.0, CS_MAIN_H_M + CEIL_THICK_M * 0.5, (CS_MAIN_Z_MAX_M + CS_MAIN_Z_MIN_M) * 0.5],
        [(CS_MAIN_HALF_W_M + WALL_THICK_M) * 2.0, CEIL_THICK_M, CS_MAIN_Z_MAX_M - CS_MAIN_Z_MIN_M + WALL_THICK_M],
        [0.0, 0.0, 0.0],
        pal.wall,
        true,
        true,
        VIS_RANGE_EXTERIOR_M,
    );
    push_box(
        &mut boxes,
        "ExtSideRoof",
        [side_mid_x, CS_SIDE_H_M + CEIL_THICK_M * 0.5, (CS_SIDE_Z_MAX_M + CS_SIDE_Z_MIN_M) * 0.5],
        [side_depth_x + WALL_THICK_M * 1.4, CEIL_THICK_M, (CS_SIDE_Z_MAX_M - CS_SIDE_Z_MIN_M) + WALL_THICK_M * 1.4],
        [0.0, 0.0, 0.0],
        pal.wall,
        true,
        true,
        VIS_RANGE_EXTERIOR_M,
    );
    // Sanctum roof split around a central skylight chimney opening (`2.2 × 2.2 m` at `z = -10.8`).
    let sky_z = -10.8_f32;
    let sky_h = 1.1_f32;
    push_box(
        &mut boxes,
        "ExtSanctumRoof_Front",
        [0.0, CS_SANCTUM_H_M + CEIL_THICK_M * 0.5, (CS_SANCTUM_Z_MAX_M + (sky_z + sky_h)) * 0.5],
        [(CS_SANCTUM_HALF_W_M + WALL_THICK_M) * 2.0, CEIL_THICK_M, CS_SANCTUM_Z_MAX_M - (sky_z + sky_h)],
        [0.0, 0.0, 0.0],
        pal.wall,
        true,
        true,
        VIS_RANGE_EXTERIOR_M,
    );
    push_box(
        &mut boxes,
        "ExtSanctumRoof_Back",
        [0.0, CS_SANCTUM_H_M + CEIL_THICK_M * 0.5, ((sky_z - sky_h) + CS_SANCTUM_Z_MIN_M) * 0.5],
        [(CS_SANCTUM_HALF_W_M + WALL_THICK_M) * 2.0, CEIL_THICK_M, (sky_z - sky_h) - CS_SANCTUM_Z_MIN_M + WALL_THICK_M],
        [0.0, 0.0, 0.0],
        pal.wall,
        true,
        true,
        VIS_RANGE_EXTERIOR_M,
    );
    for (label, sx) in [("Left", -1.0_f32), ("Right", 1.0_f32)] {
        let side_w = CS_SANCTUM_HALF_W_M + WALL_THICK_M - sky_h;
        push_box(
            &mut boxes,
            &format!("ExtSanctumRoof_{label}"),
            [sx * (sky_h + side_w * 0.5), CS_SANCTUM_H_M + CEIL_THICK_M * 0.5, sky_z],
            [side_w, CEIL_THICK_M, sky_h * 2.0 + 0.1],
            [0.0, 0.0, 0.0],
            pal.wall,
            true,
            true,
            VIS_RANGE_EXTERIOR_M,
        );
    }

    // Organic sculpted rock massif lobes & mossy crown cap boulders hiding the rectangular shell.
    let crown_lobes = [
        ([0.0, CS_MAIN_H_M + 2.2, -1.8], [13.5, 4.2, 8.8], pal.cap),
        ([-4.2, CS_MAIN_H_M + 1.5, -5.2], [7.8, 3.8, 6.2], pal.wall),
        ([4.0, CS_MAIN_H_M + 1.6, -4.6], [7.4, 3.6, 5.8], pal.cap),
        ([0.0, CS_ENTRY_H_M + 1.8, 5.6], [8.2, 3.0, 6.8], pal.cap),
        ([branch_s * 8.6, CS_SIDE_H_M + 1.4, -2.0], [5.8, 3.0, 6.2], pal.cap),
        ([0.0, CS_SANCTUM_H_M + 1.6, -12.8], [8.6, 3.2, 2.2], pal.wall),
    ];
    for (i, (pos, sz, mat)) in crown_lobes.into_iter().enumerate() {
        push_box(
            &mut boxes,
            format!("MassifCrown_{i:02}"),
            pos,
            sz,
            [
                rng.gen_range(-0.08..0.08),
                rng.gen_range(-0.18..0.18),
                rng.gen_range(-0.08..0.08),
            ],
            mat,
            false,
            true,
            VIS_RANGE_EXTERIOR_M,
        );
    }

    // Sculpted flanking rock buttresses tapering outward while staying strictly inside `r = 15.8 m`.
    for i in 0..8 {
        let frac = i as f32 / 8.0;
        let angle = PI * 0.16 + frac * PI * 1.68; // Skip front `+Z` portal mouth.
        let r = if angle > FRAC_PI_2 && angle < PI * 1.5 {
            10.2
        } else {
            9.2
        };
        let cx = angle.sin() * r * 0.92;
        let cz = angle.cos() * r - 1.8;
        let h = rng.gen_range(8.8..12.2);
        push_cyl(
            &mut cyls,
            format!("MassifButtress_{i:02}"),
            [cx, h * 0.5 - 5.0, cz],
            rng.gen_range(1.6..2.8),
            rng.gen_range(3.1..4.2),
            h,
            7,
            [rng.gen_range(-0.08..0.08), rng.gen_range(0.0..TAU), rng.gen_range(-0.08..0.08)],
            if i % 2 == 0 { pal.wall } else { pal.cap },
            false,
            true,
            VIS_RANGE_EXTERIOR_M,
        );
    }

    build_portal_storytelling(
        &mut boxes,
        &mut objects,
        spec.theme,
        pal,
        CS_PORTAL_Z_M,
        CS_PORTAL_CLEAR_W_M,
        CS_PORTAL_CLEAR_H_M,
        rng,
    );

    CaveExteriorPlan {
        boxes,
        cyls,
        objects,
        entrance_portal_center: [0.0, CS_PORTAL_CLEAR_H_M * 0.5, CS_PORTAL_Z_M],
        entrance_clear_width_m: CS_PORTAL_CLEAR_W_M,
        entrance_clear_height_m: CS_PORTAL_CLEAR_H_M,
    }
}

fn build_secret_area_exterior(
    spec: &SecretSiteSpec,
    pal: ThemePalette,
    rng: &mut StdRng,
) -> CaveExteriorPlan {
    let mut boxes = Vec::new();
    let mut cyls = Vec::new();
    let mut objects = Vec::new();

    push_portal_wall(
        &mut boxes,
        "ExtVestFront",
        SA_PORTAL_Z_M,
        SA_VEST_HALF_W_M + WALL_THICK_M * 0.5,
        SA_VEST_H_M + CEIL_THICK_M,
        SA_PORTAL_CLEAR_W_M,
        SA_PORTAL_CLEAR_H_M,
        pal.wall,
    );
    for (label, sx) in [("Left", -1.0_f32), ("Right", 1.0_f32)] {
        push_skirted_wall(
            &mut boxes,
            &format!("ExtVestSide_{label}"),
            sx * (SA_VEST_HALF_W_M + WALL_THICK_M * 0.5),
            (SA_PORTAL_Z_M + SA_VEST_Z_MIN_M) * 0.5,
            WALL_THICK_M,
            (SA_PORTAL_Z_M - SA_VEST_Z_MIN_M) + WALL_THICK_M,
            SA_VEST_H_M + CEIL_THICK_M,
            pal.wall,
        );
        let shoulder_w = (SA_ROOM_HALF_W_M - SA_VEST_HALF_W_M) + WALL_THICK_M;
        push_skirted_wall(
            &mut boxes,
            &format!("ExtRoomShoulder_{label}"),
            sx * (SA_VEST_HALF_W_M + shoulder_w * 0.5),
            SA_ROOM_Z_MAX_M,
            shoulder_w,
            WALL_THICK_M,
            SA_ROOM_H_M + CEIL_THICK_M,
            pal.wall,
        );
        push_skirted_wall(
            &mut boxes,
            &format!("ExtRoomSide_{label}"),
            sx * (SA_ROOM_HALF_W_M + WALL_THICK_M * 0.5),
            (SA_ROOM_Z_MAX_M + SA_ROOM_Z_MIN_M) * 0.5,
            WALL_THICK_M,
            (SA_ROOM_Z_MAX_M - SA_ROOM_Z_MIN_M) + WALL_THICK_M,
            SA_ROOM_H_M + CEIL_THICK_M,
            pal.wall,
        );
    }
    push_skirted_wall(
        &mut boxes,
        "ExtRoomBack",
        0.0,
        SA_ROOM_Z_MIN_M - WALL_THICK_M * 0.5,
        (SA_ROOM_HALF_W_M + WALL_THICK_M) * 2.0,
        WALL_THICK_M,
        SA_ROOM_H_M + CEIL_THICK_M,
        pal.wall,
    );

    // Roofs.
    push_box(
        &mut boxes,
        "ExtVestRoof",
        [0.0, SA_VEST_H_M + CEIL_THICK_M * 0.5, (SA_PORTAL_Z_M + SA_VEST_Z_MIN_M) * 0.5],
        [(SA_VEST_HALF_W_M + WALL_THICK_M) * 2.0, CEIL_THICK_M, (SA_PORTAL_Z_M - SA_VEST_Z_MIN_M) + WALL_THICK_M],
        [0.0, 0.0, 0.0],
        pal.wall,
        true,
        true,
        VIS_RANGE_EXTERIOR_M,
    );
    push_box(
        &mut boxes,
        "ExtRoomRoof",
        [0.0, SA_ROOM_H_M + CEIL_THICK_M * 0.5, (SA_ROOM_Z_MAX_M + SA_ROOM_Z_MIN_M) * 0.5],
        [(SA_ROOM_HALF_W_M + WALL_THICK_M) * 2.0, CEIL_THICK_M, (SA_ROOM_Z_MAX_M - SA_ROOM_Z_MIN_M) + WALL_THICK_M],
        [0.0, 0.0, 0.0],
        pal.wall,
        true,
        true,
        VIS_RANGE_EXTERIOR_M,
    );

    // Turf-covered mound or rock cap hiding the box silhouette.
    let cap_mat = match spec.theme {
        CaveTheme::MaintenanceTunnel => CaveMaterial::CaveRockMoss,
        _ => pal.cap,
    };
    push_box(
        &mut boxes,
        "AreaCrownMain",
        [0.0, SA_ROOM_H_M + 1.45, -1.8],
        [9.8, 2.2, 8.2],
        [rng.gen_range(-0.06..0.06), rng.gen_range(-0.14..0.14), rng.gen_range(-0.06..0.06)],
        cap_mat,
        false,
        true,
        VIS_RANGE_EXTERIOR_M,
    );
    for (i, (cx, cz, top_r, bot_r, h)) in [
        (-5.2, -3.2, 1.4, 2.6, 7.9),
        (5.2, -3.0, 1.5, 2.5, 7.7),
        (-4.6, 1.5, 1.1, 2.2, 7.1),
        (4.6, 1.6, 1.1, 2.2, 7.3),
        (0.0, -6.2, 1.8, 2.8, 8.1),
    ]
    .into_iter()
    .enumerate()
    {
        push_cyl(
            &mut cyls,
            format!("AreaFlank_{i:02}"),
            [cx, h * 0.5 - 4.5, cz],
            top_r,
            bot_r,
            h,
            7,
            [0.0, rng.gen_range(0.0..TAU), 0.0],
            if i % 2 == 0 { pal.wall } else { cap_mat },
            false,
            true,
            VIS_RANGE_EXTERIOR_M,
        );
    }

    build_portal_storytelling(
        &mut boxes,
        &mut objects,
        spec.theme,
        pal,
        SA_PORTAL_Z_M,
        SA_PORTAL_CLEAR_W_M,
        SA_PORTAL_CLEAR_H_M,
        rng,
    );

    CaveExteriorPlan {
        boxes,
        cyls,
        objects,
        entrance_portal_center: [0.0, SA_PORTAL_CLEAR_H_M * 0.5, SA_PORTAL_Z_M],
        entrance_clear_width_m: SA_PORTAL_CLEAR_W_M,
        entrance_clear_height_m: SA_PORTAL_CLEAR_H_M,
    }
}

fn push_relic_and_pedestal(
    objects: &mut Vec<CaveObjectPlacement>,
    relic_pos: [f32; 3],
    theme: CaveTheme,
) {
    push_object(
        objects,
        relic_pedestal_kind(theme),
        [relic_pos[0], CAVE_FLOOR_TOP_Y_M, relic_pos[2]],
        0.0,
        [0.0, 0.0],
        [1.0, 1.0, 1.0],
        None,
    );
    push_object(
        objects,
        CaveObjectKind::SecretRelic,
        relic_pos,
        0.0,
        [0.0, 0.0],
        [1.0, 1.0, 1.0],
        Some(CAVE_SECRET_RELIC_NODE_NAME),
    );
}

fn build_cave_system_interior(
    spec: &SecretSiteSpec,
    pal: ThemePalette,
    rng: &mut StdRng,
) -> CaveInteriorPlan {
    let mut boxes = Vec::new();
    let mut cyls = Vec::new();
    let mut objects = Vec::new();
    let mut lights = Vec::new();
    let mut props = Vec::new();
    let mut gags = Vec::new();
    let branch_s = side_branch_sign(spec);
    let fy = CAVE_FLOOR_TOP_Y_M;
    let floor_cy = fy - FLOOR_THICK_M * 0.5;

    // Continuous walkable floors (`top y = CAVE_FLOOR_TOP_Y_M`) spanning entry through sanctum + side branch.
    let entry_z_min = CS_ENTRY_Z_MIN_M - 0.4;
    let entry_z_max = CS_PORTAL_Z_M + 0.4;
    push_box(
        &mut boxes,
        "Floor_EntryAndApron",
        [0.0, floor_cy, (entry_z_min + entry_z_max) * 0.5],
        [(CS_ENTRY_HALF_W_M + 0.6) * 2.0, FLOOR_THICK_M, entry_z_max - entry_z_min],
        [0.0, 0.0, 0.0],
        pal.floor,
        true,
        false,
        VIS_RANGE_INTERIOR_M,
    );
    push_entry_ramp(&mut boxes, CS_PORTAL_Z_M + 0.35, CS_PORTAL_CLEAR_W_M, pal.floor);
    push_box(
        &mut boxes,
        "Floor_MainCavern",
        [0.0, floor_cy, (CS_MAIN_Z_MAX_M + CS_MAIN_Z_MIN_M) * 0.5],
        [(CS_MAIN_HALF_W_M + 0.6) * 2.0, FLOOR_THICK_M, (CS_MAIN_Z_MAX_M - CS_MAIN_Z_MIN_M) + 0.8],
        [0.0, 0.0, 0.0],
        pal.floor,
        true,
        false,
        VIS_RANGE_INTERIOR_M,
    );
    let side_depth_x = CS_SIDE_OUTER_X_M - CS_SIDE_INNER_X_M;
    let side_mid_x = branch_s * (CS_SIDE_INNER_X_M + side_depth_x * 0.5);
    push_box(
        &mut boxes,
        "Floor_SideBranch",
        [side_mid_x, floor_cy, (CS_SIDE_Z_MAX_M + CS_SIDE_Z_MIN_M) * 0.5],
        [side_depth_x + 1.4, FLOOR_THICK_M, (CS_SIDE_Z_MAX_M - CS_SIDE_Z_MIN_M) + 0.8],
        [0.0, 0.0, 0.0],
        pal.floor,
        true,
        false,
        VIS_RANGE_INTERIOR_M,
    );
    push_box(
        &mut boxes,
        "Floor_Sanctum",
        [0.0, floor_cy, (CS_SANCTUM_Z_MAX_M + CS_SANCTUM_Z_MIN_M) * 0.5],
        [(CS_SANCTUM_HALF_W_M + 0.6) * 2.0, FLOOR_THICK_M, (CS_SANCTUM_Z_MAX_M - CS_SANCTUM_Z_MIN_M) + 0.8],
        [0.0, 0.0, 0.0],
        pal.floor,
        true,
        false,
        VIS_RANGE_INTERIOR_M,
    );

    // Interior throat lintels framing transitions (leaving full `4.4 × 3.66 m` clear walkway!).
    for (name, z_pos, total_w, h) in [
        ("ThroatArch_Entry", CS_ENTRY_Z_MIN_M, CS_ENTRY_HALF_W_M * 2.0, CS_ENTRY_H_M),
        ("ThroatArch_Sanctum", CS_SANCTUM_Z_MAX_M, CS_SANCTUM_HALF_W_M * 2.0, CS_SANCTUM_H_M),
    ] {
        let lintel_h = (h - CS_THROAT_H_M).max(0.6);
        push_box(
            &mut boxes,
            name,
            [0.0, CS_THROAT_H_M + lintel_h * 0.5, z_pos],
            [total_w, lintel_h, 0.65],
            [0.0, 0.0, 0.0],
            pal.trim,
            false,
            false,
            VIS_RANGE_INTERIOR_M,
        );
        let pillar_w = ((total_w - CS_THROAT_W_M) * 0.5).max(0.5);
        let post_h = CS_THROAT_H_M - fy;
        for (side, sx) in [("L", -1.0_f32), ("R", 1.0_f32)] {
            push_box(
                &mut boxes,
                format!("{name}_Post_{side}"),
                [sx * (CS_THROAT_W_M * 0.5 + pillar_w * 0.5), fy + post_h * 0.5, z_pos],
                [pillar_w * 0.72, post_h, 0.62],
                [0.0, 0.0, 0.0],
                pal.trim,
                false,
                false,
                VIS_RANGE_INTERIOR_M,
            );
        }
    }

    // Centerpiece in Main Cavern (pushed slightly off the central runway `-branch_s * 3.8` so the
    // main ferret + OrbitCamera path down `x = 0` stays wide open).
    let feature_x = -branch_s * 3.8;
    match spec.theme {
        CaveTheme::WaterfallGrotto | CaveTheme::SeaCave => {
            // Recessed wet stone floor bed beneath the centerpiece pool water.
            push_cyl(
                &mut cyls,
                "CenterpiecePoolBed",
                [feature_x, fy + CAVE_POOL_BED_HEIGHT_M * 0.5, CAVE_POOL_CENTER_Z_M],
                CAVE_POOL_INNER_R_M + 0.06,
                CAVE_POOL_INNER_R_M + 0.06,
                CAVE_POOL_BED_HEIGHT_M,
                CAVE_POOL_RIM_SEGS as u8,
                [0.0, 0.0, 0.0],
                CaveMaterial::CaveRockDark,
                false,
                false,
                VIS_RANGE_INTERIOR_M,
            );
            // Visible water disc recessed strictly below the hollow mossy stone rim (`0.16 m` freeboard).
            let water_h = CAVE_POOL_WATER_TOP_OFFSET_M - CAVE_POOL_BED_HEIGHT_M;
            push_cyl(
                &mut cyls,
                "CenterpiecePool",
                [
                    feature_x,
                    fy + CAVE_POOL_BED_HEIGHT_M + water_h * 0.5,
                    CAVE_POOL_CENTER_Z_M,
                ],
                CAVE_POOL_INNER_R_M + 0.04,
                CAVE_POOL_INNER_R_M + 0.04,
                water_h,
                CAVE_POOL_RIM_SEGS as u8,
                [0.0, 0.0, 0.0],
                CaveMaterial::WaterPool,
                false,
                false,
                VIS_RANGE_INTERIOR_M,
            );
            // 16-segment hollow mossy rock ring enclosing the water pool without capping over it.
            let wall_thick = CAVE_POOL_OUTER_R_M - CAVE_POOL_INNER_R_M;
            let mid_r = (CAVE_POOL_OUTER_R_M + CAVE_POOL_INNER_R_M) * 0.5;
            let seg_len =
                2.0 * CAVE_POOL_OUTER_R_M * (PI / CAVE_POOL_RIM_SEGS as f32).tan() + 0.06;
            for seg_i in 0..CAVE_POOL_RIM_SEGS {
                let ang = (seg_i as f32 / CAVE_POOL_RIM_SEGS as f32) * TAU;
                let (sa, ca) = ang.sin_cos();
                push_box(
                    &mut boxes,
                    format!("CenterpiecePoolRim_{:02}", seg_i + 1),
                    [
                        feature_x + ca * mid_r,
                        fy + CAVE_POOL_RIM_HEIGHT_M * 0.5,
                        CAVE_POOL_CENTER_Z_M + sa * mid_r,
                    ],
                    [wall_thick, CAVE_POOL_RIM_HEIGHT_M, seg_len],
                    [0.0, -ang, 0.0],
                    CaveMaterial::CaveRockMoss,
                    false,
                    false,
                    VIS_RANGE_INTERIOR_M,
                );
            }
        }
        CaveTheme::CrystalMine => {
            for j in 0..4 {
                let ang = j as f32 * (TAU / 4.0) + rng.gen_range(-0.2..0.2);
                let h = rng.gen_range(1.6..3.2);
                let bot_r = rng.gen_range(0.32..0.52);
                let rx = rng.gen_range(-0.25..0.25);
                let rz = rng.gen_range(-0.25..0.25);
                let r_scale = bot_r / CAVE_CRYSTAL_BASE_BOT_R_M;
                push_object(
                    &mut objects,
                    if j % 2 == 0 {
                        CaveObjectKind::CaveCrystalCyan
                    } else {
                        CaveObjectKind::CaveCrystalAmethyst
                    },
                    [feature_x + ang.cos() * 0.8, fy - 0.05 * h, -1.8 + ang.sin() * 0.8],
                    ang,
                    [rx, rz],
                    [r_scale, h / CAVE_CRYSTAL_BASE_HEIGHT_M, r_scale],
                    None,
                );
            }
        }
        CaveTheme::Glowshroom => {
            for j in 0..4 {
                let ox = feature_x + rng.gen_range(-1.3..1.3);
                let oz = -1.8 + rng.gen_range(-1.4..1.4);
                let h = rng.gen_range(0.95..2.05);
                let lean = rng.gen_range(-0.1..0.1);
                let cap_r = rng.gen_range(0.68..1.05);
                let r_scale = cap_r / CAVE_GLOWSHROOM_BASE_CAP_R_M;
                push_object(
                    &mut objects,
                    if j % 2 == 0 {
                        CaveObjectKind::GlowshroomCyan
                    } else {
                        CaveObjectKind::GlowshroomAmber
                    },
                    [ox, fy, oz],
                    0.0,
                    [0.0, lean],
                    [r_scale, h / CAVE_GLOWSHROOM_BASE_HEIGHT_M, r_scale],
                    None,
                );
            }
        }
        CaveTheme::SmugglerDen | CaveTheme::AncientVault | CaveTheme::MaintenanceTunnel => {
            // Solid elevated platform/deck along the far side wall for jumping & chaos props.
            push_box(
                &mut boxes,
                "CenterpieceLedge",
                [feature_x - branch_s * 0.8, fy + 0.55, -1.8],
                [3.4, 1.1, 4.4],
                [0.0, 0.0, 0.0],
                pal.trim,
                true,
                false,
                VIS_RANGE_INTERIOR_M,
            );
            push_box(
                &mut boxes,
                "CenterpieceRamp",
                [feature_x - branch_s * 0.8, fy + 0.50, 1.35],
                [2.2, 0.28, 2.5],
                [-0.42, 0.0, 0.0],
                CaveMaterial::WoodPlank,
                true,
                false,
                VIS_RANGE_INTERIOR_M,
            );
        }
    }

    // Hanging decorative stalactites (non-colliding so OrbitCamera never snags).
    let stalactite_kind = match pal.wall {
        CaveMaterial::StoneDark => CaveObjectKind::CaveStalactiteStone,
        _ => CaveObjectKind::CaveStalactiteRock,
    };
    for _ in 0..8 {
        let sx: f32 = rng.gen_range(-5.4..5.4);
        let sz: f32 = rng.gen_range(-11.4..7.2);
        if sx.abs() < 1.6 && sz > 2.0 {
            continue;
        }
        let h = rng.gen_range(0.9..1.8);
        let ceil_y = if sz > CS_ENTRY_Z_MIN_M {
            CS_ENTRY_H_M
        } else if sz > CS_MAIN_Z_MIN_M {
            CS_MAIN_H_M
        } else {
            CS_SANCTUM_H_M
        };
        let yaw = rng.gen_range(0.0..TAU);
        push_object(
            &mut objects,
            stalactite_kind,
            [sx, ceil_y - h, sz],
            yaw,
            [0.0, 0.0],
            [1.0, h / CAVE_STALACTITE_BASE_HEIGHT_M, 1.0],
            None,
        );
    }

    // Relic pedestal & spinning collectible relic in Deep Secret Sanctum matching `CAVE_SYSTEM_RELIC_OFFSET_LOCAL`.
    let relic_pos = CAVE_SYSTEM_RELIC_OFFSET_LOCAL;
    push_relic_and_pedestal(&mut objects, relic_pos, spec.theme);

    // Side Branch stash shimmer & accent marker.
    let sb_rx = rng.gen_range(-0.15..0.15);
    let sb_yaw = rng.gen_range(0.0..TAU);
    let sb_rz = rng.gen_range(-0.15..0.15);
    let (sb_kind, sb_scale) = match spec.theme {
        CaveTheme::CrystalMine => (
            CaveObjectKind::CaveCrystalCyan,
            [
                0.55 / CAVE_CRYSTAL_BASE_BOT_R_M,
                1.8 / CAVE_CRYSTAL_BASE_HEIGHT_M,
                0.55 / CAVE_CRYSTAL_BASE_BOT_R_M,
            ],
        ),
        CaveTheme::Glowshroom => (
            CaveObjectKind::GlowshroomCyan,
            [
                0.55 / CAVE_GLOWSHROOM_BASE_CAP_R_M,
                1.8 / CAVE_GLOWSHROOM_BASE_HEIGHT_M,
                0.55 / CAVE_GLOWSHROOM_BASE_CAP_R_M,
            ],
        ),
        _ => (CaveObjectKind::CaveStashMarker, [1.0, 1.0, 1.0]),
    };
    push_object(
        &mut objects,
        sb_kind,
        [side_mid_x + branch_s * 0.7, fy, -2.0],
        sb_yaw,
        [sb_rx, sb_rz],
        sb_scale,
        None,
    );

    // Launch gag pad inside Deep Sanctum blasting ferret up/toward skylight/exit.
    let (gag_kind, gag_label, gag_obj_kind) = match spec.theme {
        CaveTheme::Glowshroom => (
            CaveGagKind::BounceMushroom,
            "BounceMushroom launch back toward surface!",
            CaveObjectKind::BounceMushroomPad,
        ),
        _ => (
            CaveGagKind::Geyser,
            "Thermal geyser launch!",
            CaveObjectKind::CaveGeyserPad,
        ),
    };
    let gag_pos = [-branch_s * 2.5, fy, -9.2];
    push_object(
        &mut objects,
        gag_obj_kind,
        gag_pos,
        0.0,
        [0.0, 0.0],
        [1.0, 1.0, 1.0],
        None,
    );
    gags.push(CaveGagSpec {
        kind: gag_kind,
        pos: [gag_pos[0], fy + 0.25, gag_pos[2]],
        dir: [branch_s * 0.12, 0.92, 0.37],
        radius_m: 1.55,
        power: 24.0,
        label: gag_label,
    });

    // Chaos props tucked around edges (keeping central path unobstructed).
    let theme_props = match spec.theme {
        CaveTheme::SmugglerDen => [PropKind::Barrel, PropKind::CiderBarrel, PropKind::SeafoodCrate, PropKind::TrashCan],
        CaveTheme::CrystalMine | CaveTheme::AncientVault => [PropKind::Barrel, PropKind::GlassCase, PropKind::PottedPlant, PropKind::MarbleBust],
        CaveTheme::Glowshroom => [PropKind::Pumpkin, PropKind::Barrel, PropKind::PottedPlant, PropKind::BeachBall],
        CaveTheme::WaterfallGrotto | CaveTheme::SeaCave => [PropKind::Barrel, PropKind::SeafoodCrate, PropKind::FloppyFish, PropKind::Cannonball],
        CaveTheme::MaintenanceTunnel => [PropKind::TrafficCone, PropKind::TrashCan, PropKind::Barrel, PropKind::CanStack],
    };
    for (i, pos) in [
        [branch_s * 2.6, fy + 0.35, 5.2],
        [branch_s * 4.8, fy + 0.35, 0.8],
        [side_mid_x - branch_s * 0.2, fy + 0.35, -3.2],
        [side_mid_x + branch_s * 0.6, fy + 0.35, -0.6],
        [branch_s * 3.1, fy + 0.35, -10.2],
        [-branch_s * 3.2, fy + 0.35, -11.4],
    ]
    .into_iter()
    .enumerate()
    {
        props.push(CavePropSpec {
            kind: theme_props[i % theme_props.len()],
            pos,
            yaw_rad: rng.gen_range(0.0..TAU),
            scale: rng.gen_range(0.9..1.18),
        });
    }

    // Strictly `<= 4` shadowless `OmniLight3D`s for moody interior lighting.
    lights.push(CaveLightSpec {
        name: "EntryLight".into(),
        pos: [0.0, 3.6, 6.2],
        color_rgb: pal.light_rgb,
        range_m: 10.5,
        energy: 1.9,
    });
    lights.push(CaveLightSpec {
        name: "MainCavernLight".into(),
        pos: [feature_x * 0.45, 4.6, -1.6],
        color_rgb: pal.light_rgb,
        range_m: 15.0,
        energy: 2.8,
    });
    lights.push(CaveLightSpec {
        name: "SideBranchLight".into(),
        pos: [side_mid_x, 3.4, -2.0],
        color_rgb: pal.accent_rgb,
        range_m: 9.0,
        energy: 2.2,
    });
    lights.push(CaveLightSpec {
        name: "SanctumRelicLight".into(),
        pos: [0.0, 4.2, relic_pos[2] + 0.6],
        color_rgb: [1.0, 0.84, 0.42],
        range_m: 11.5,
        energy: 3.1,
    });

    CaveInteriorPlan {
        boxes,
        cyls,
        objects,
        lights,
        props,
        gags,
        probe_center: [branch_s * 1.4, 3.0, -1.8],
        probe_size: [22.5, 8.2, 24.5],
        relic_pos,
    }
}

fn build_secret_area_interior(
    spec: &SecretSiteSpec,
    pal: ThemePalette,
    rng: &mut StdRng,
) -> CaveInteriorPlan {
    let mut boxes = Vec::new();
    let cyls = Vec::new();
    let mut objects = Vec::new();
    let mut lights = Vec::new();
    let mut props = Vec::new();

    let fy = CAVE_FLOOR_TOP_Y_M;
    let floor_cy = fy - FLOOR_THICK_M * 0.5;

    // Continuous walkable floors (`top y = CAVE_FLOOR_TOP_Y_M`).
    let vest_z_min = SA_VEST_Z_MIN_M - 0.2;
    let vest_z_max = SA_PORTAL_Z_M + 0.4;
    push_box(
        &mut boxes,
        "Floor_VestibuleAndApron",
        [0.0, floor_cy, (vest_z_min + vest_z_max) * 0.5],
        [(SA_VEST_HALF_W_M + 0.6) * 2.0, FLOOR_THICK_M, vest_z_max - vest_z_min],
        [0.0, 0.0, 0.0],
        pal.floor,
        true,
        false,
        VIS_RANGE_INTERIOR_M,
    );
    push_entry_ramp(&mut boxes, SA_PORTAL_Z_M + 0.35, SA_PORTAL_CLEAR_W_M, pal.floor);
    push_box(
        &mut boxes,
        "Floor_MainChamber",
        [0.0, floor_cy, (SA_ROOM_Z_MAX_M + SA_ROOM_Z_MIN_M) * 0.5],
        [(SA_ROOM_HALF_W_M + 0.6) * 2.0, FLOOR_THICK_M, (SA_ROOM_Z_MAX_M - SA_ROOM_Z_MIN_M) + 0.8],
        [0.0, 0.0, 0.0],
        pal.floor,
        true,
        false,
        VIS_RANGE_INTERIOR_M,
    );

    // Subtle interior threshold beam between vestibule and main secret room.
    push_box(
        &mut boxes,
        "VestibuleArchBeam",
        [0.0, SA_VEST_H_M - 0.25, SA_VEST_Z_MIN_M],
        [SA_VEST_HALF_W_M * 2.0, 0.5, 0.45],
        [0.0, 0.0, 0.0],
        pal.trim,
        false,
        false,
        VIS_RANGE_INTERIOR_M,
    );

    // Themed wall accents & furnishings flanking the chamber (separated catalogue objects).
    for sx in [-1.0_f32, 1.0_f32] {
        let ax = sx * (SA_ROOM_HALF_W_M - 0.8);
        match spec.theme {
            CaveTheme::AncientVault => {
                push_object(
                    &mut objects,
                    CaveObjectKind::VaultColumnBrass,
                    [ax, fy, -1.6],
                    0.0,
                    [0.0, 0.0],
                    [1.0, 1.0, 1.0],
                    None,
                );
            }
            CaveTheme::SeaCave => {
                push_object(
                    &mut objects,
                    CaveObjectKind::VaultColumnStone,
                    [ax, fy, -1.6],
                    0.0,
                    [0.0, 0.0],
                    [1.0, 1.0, 1.0],
                    None,
                );
            }
            CaveTheme::CrystalMine => {
                let r_scale = 0.38 / CAVE_CRYSTAL_BASE_BOT_R_M;
                push_object(
                    &mut objects,
                    CaveObjectKind::CaveCrystalCyan,
                    [ax, fy, -1.8],
                    rng.gen_range(0.0..TAU),
                    [0.0, sx * 0.22],
                    [r_scale, 1.7 / CAVE_CRYSTAL_BASE_HEIGHT_M, r_scale],
                    None,
                );
            }
            CaveTheme::Glowshroom => {
                let r_scale = 0.38 / CAVE_GLOWSHROOM_BASE_CAP_R_M;
                push_object(
                    &mut objects,
                    CaveObjectKind::GlowshroomCyan,
                    [ax, fy, -1.8],
                    rng.gen_range(0.0..TAU),
                    [0.0, sx * 0.22],
                    [r_scale, 1.7 / CAVE_GLOWSHROOM_BASE_HEIGHT_M, r_scale],
                    None,
                );
            }
            CaveTheme::SmugglerDen => {
                push_object(
                    &mut objects,
                    CaveObjectKind::CellarStorageShelfWood,
                    [ax, fy, -1.8],
                    0.0,
                    [0.0, 0.0],
                    [1.0, 1.0, 1.0],
                    None,
                );
            }
            _ => {
                push_object(
                    &mut objects,
                    CaveObjectKind::CellarStorageShelfSteel,
                    [ax, fy, -1.8],
                    0.0,
                    [0.0, 0.0],
                    [1.0, 1.0, 1.0],
                    None,
                );
            }
        }
    }

    let relic_pos = SECRET_AREA_RELIC_OFFSET_LOCAL;
    push_relic_and_pedestal(&mut objects, relic_pos, spec.theme);

    let prop_kinds = match spec.theme {
        CaveTheme::SmugglerDen => [PropKind::AppleBasket, PropKind::CiderBarrel, PropKind::Pumpkin, PropKind::Barrel],
        CaveTheme::MaintenanceTunnel => [PropKind::TrafficCone, PropKind::TrashCan, PropKind::Barrel, PropKind::CanStack],
        CaveTheme::SeaCave => [PropKind::SeafoodCrate, PropKind::Barrel, PropKind::FloppyFish, PropKind::Cannonball],
        _ => [PropKind::GlassCase, PropKind::PottedPlant, PropKind::Barrel, PropKind::MarbleBust],
    };
    for (i, pos) in [
        [-2.8, fy + 0.35, 0.6],
        [2.8, fy + 0.35, 0.6],
        [-2.9, fy + 0.35, -3.9],
        [2.9, fy + 0.35, -3.9],
    ]
    .into_iter()
    .enumerate()
    {
        props.push(CavePropSpec {
            kind: prop_kinds[i % prop_kinds.len()],
            pos,
            yaw_rad: rng.gen_range(0.0..TAU),
            scale: rng.gen_range(0.88..1.14),
        });
    }

    // Strictly `<= 2` shadowless `OmniLight3D`s for `SecretArea`.
    lights.push(CaveLightSpec {
        name: "AreaFillLight".into(),
        pos: [0.0, 3.2, 0.8],
        color_rgb: pal.light_rgb,
        range_m: 11.0,
        energy: 2.0,
    });
    lights.push(CaveLightSpec {
        name: "AreaRelicLight".into(),
        pos: [0.0, 3.1, relic_pos[2] + 0.3],
        color_rgb: [1.0, 0.84, 0.42],
        range_m: 8.5,
        energy: 2.7,
    });

    CaveInteriorPlan {
        boxes,
        cyls,
        objects,
        lights,
        props,
        gags: Vec::new(),
        probe_center: [0.0, 2.3, 0.2],
        probe_size: [10.6, 5.6, 13.4],
        relic_pos,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::caves::registry::SECRET_SITES;

    fn aabb_overlaps(a_min: [f32; 3], a_max: [f32; 3], b_min: [f32; 3], b_max: [f32; 3]) -> bool {
        a_min[0] < b_max[0]
            && a_max[0] > b_min[0]
            && a_min[1] < b_max[1]
            && a_max[1] > b_min[1]
            && a_min[2] < b_max[2]
            && a_max[2] > b_min[2]
    }

    fn aabb_overlaps_point_box(box_part: &CaveBoxPart, p_min: [f32; 3], p_max: [f32; 3]) -> bool {
        if box_part.rot_euler.iter().any(|&r| r.abs() > 0.01) {
            return false;
        }
        let b_min = [
            box_part.center[0] - box_part.size[0] * 0.5,
            box_part.center[1] - box_part.size[1] * 0.5,
            box_part.center[2] - box_part.size[2] * 0.5,
        ];
        let b_max = [
            box_part.center[0] + box_part.size[0] * 0.5,
            box_part.center[1] + box_part.size[1] * 0.5,
            box_part.center[2] + box_part.size[2] * 0.5,
        ];
        aabb_overlaps(b_min, b_max, p_min, p_max)
    }

    #[test]
    fn geometry_is_deterministic_finite_and_within_light_caps() {
        for spec in &SECRET_SITES {
            let ext_a = generate_cave_exterior(spec);
            let ext_b = generate_cave_exterior(spec);
            assert_eq!(ext_a, ext_b, "exterior not deterministic for {:?}", spec.id);

            let int_a = generate_cave_interior(spec);
            let int_b = generate_cave_interior(spec);
            assert_eq!(int_a, int_b, "interior not deterministic for {:?}", spec.id);

            let max_lights = match spec.kind {
                SecretSiteKind::CaveSystem => 4,
                SecretSiteKind::SecretArea => 2,
            };
            assert!(
                int_a.lights.len() <= max_lights,
                "{:?} exceeded light cap: {} > {}",
                spec.id,
                int_a.lights.len(),
                max_lights
            );
            if spec.kind == SecretSiteKind::CaveSystem {
                assert!(!int_a.gags.is_empty(), "{:?} missing launch gag", spec.id);
            }

            // All transforms and dimensions must be finite and positive.
            for b in ext_a.boxes.iter().chain(int_a.boxes.iter()) {
                assert!(b.center.iter().all(|v| v.is_finite()), "bad box center {:?}", b.name);
                assert!(b.size.iter().all(|v| v.is_finite() && *v > 0.0), "bad box size {:?}", b.name);
                assert!(b.rot_euler.iter().all(|v| v.is_finite()), "bad box rot {:?}", b.name);
            }
            for c in ext_a.cyls.iter().chain(int_a.cyls.iter()) {
                assert!(c.center.iter().all(|v| v.is_finite()), "bad cyl center {:?}", c.name);
                assert!(c.height_m.is_finite() && c.height_m > 0.0, "bad cyl height {:?}", c.name);
                assert!(c.top_r_m.is_finite() && c.top_r_m >= 0.0, "bad cyl top_r {:?}", c.name);
                assert!(c.bot_r_m.is_finite() && c.bot_r_m > 0.0, "bad cyl bot_r {:?}", c.name);
            }
            for obj in ext_a.objects.iter().chain(int_a.objects.iter()) {
                assert!(obj.pos_m.iter().all(|v| v.is_finite()), "bad object pos {:?}", obj.kind);
                assert!(obj.yaw_rad.is_finite(), "bad object yaw {:?}", obj.kind);
                assert!(obj.rot_xz_rad.iter().all(|v| v.is_finite()), "bad object rot_xz {:?}", obj.kind);
                assert!(
                    obj.scale.iter().all(|v| v.is_finite() && *v > 0.0),
                    "bad object scale {:?}",
                    obj.kind
                );
                if obj.kind.is_collidable() {
                    assert_eq!(
                        obj.scale, [1.0, 1.0, 1.0],
                        "{:?}: collidable object {:?} must use unit scale",
                        spec.id, obj.kind
                    );
                    assert_eq!(
                        obj.rot_xz_rad, [0.0, 0.0],
                        "{:?}: collidable object {:?} must stay upright",
                        spec.id, obj.kind
                    );
                }
            }
            for l in &int_a.lights {
                assert!(l.pos.iter().all(|v| v.is_finite()));
                assert!(l.range_m > 0.0 && l.energy > 0.0);
            }
            assert_eq!(int_a.relic_pos, spec.relic_offset_local, "relic pos mismatch {:?}", spec.id);
        }
    }

    #[test]
    fn cave_architecture_contains_zero_embedded_objects_and_relic_is_named() {
        const FORBIDDEN_ARCH_PREFIXES: &[&str] = &[
            "MouthLantern_",
            "MouthCrystal_",
            "MouthShroom",
            "MouthCairn",
            "ClueSign",
            "MainCrystal",
            "MainShroom",
            "Stalactite_",
            "RelicPedestal",
            "SideBranchFeature",
            "SanctumGagPad",
            "AreaColumn_",
            "AreaAccent_",
            "AreaShelf_",
        ];

        for spec in &SECRET_SITES {
            let ext = generate_cave_exterior(spec);
            let intr = generate_cave_interior(spec);

            assert!(!ext.objects.is_empty(), "{:?}: missing exterior objects", spec.id);
            assert!(!intr.objects.is_empty(), "{:?}: missing interior objects", spec.id);

            for name in ext
                .boxes
                .iter()
                .map(|b| b.name.as_str())
                .chain(ext.cyls.iter().map(|c| c.name.as_str()))
                .chain(intr.boxes.iter().map(|b| b.name.as_str()))
                .chain(intr.cyls.iter().map(|c| c.name.as_str()))
            {
                for prefix in FORBIDDEN_ARCH_PREFIXES {
                    assert!(
                        !name.starts_with(prefix),
                        "{:?}: separable object '{}' leaked into architecture buffers",
                        spec.id,
                        name
                    );
                }
            }

            let relics: Vec<&CaveObjectPlacement> = intr
                .objects
                .iter()
                .filter(|o| o.kind == CaveObjectKind::SecretRelic)
                .collect();
            assert_eq!(relics.len(), 1, "{:?}: expected exactly 1 SecretRelic object", spec.id);
            assert_eq!(relics[0].node_name_override, Some(CAVE_SECRET_RELIC_NODE_NAME));
            assert_eq!(relics[0].pos_m, spec.relic_offset_local);

            let pedestals: Vec<&CaveObjectPlacement> = intr
                .objects
                .iter()
                .filter(|o| {
                    matches!(
                        o.kind,
                        CaveObjectKind::RelicPedestalWood
                            | CaveObjectKind::RelicPedestalStone
                            | CaveObjectKind::RelicPedestalBrass
                            | CaveObjectKind::RelicPedestalSteel
                    )
                })
                .collect();
            assert_eq!(pedestals.len(), 1, "{:?}: expected exactly 1 RelicPedestal", spec.id);
            assert_eq!(
                pedestals[0].pos_m,
                [
                    spec.relic_offset_local[0],
                    CAVE_FLOOR_TOP_Y_M,
                    spec.relic_offset_local[2]
                ]
            );

            // Verify every separated cave object converts cleanly to a valid CatalogPlacement.
            for obj in ext.objects.iter().chain(intr.objects.iter()) {
                let cp = obj.to_catalog_placement();
                assert_eq!(
                    cp.spec().is_collidable(),
                    obj.kind.is_collidable(),
                    "{:?}: collidable flag mismatch for {:?}",
                    spec.id,
                    obj.kind
                );
                if cp.spec().is_collidable() {
                    assert!(
                        cp.has_unit_scale() && cp.is_upright(),
                        "{:?}: collidable {:?} must stay upright with unit scale",
                        spec.id,
                        obj.kind
                    );
                }
            }
        }
    }

    #[test]
    fn entrance_portals_and_passages_are_clear_of_colliders() {
        for spec in &SECRET_SITES {
            let ext = generate_cave_exterior(spec);
            let intr = generate_cave_interior(spec);

            let (min_pw, min_ph) = (4.4_f32, 3.6_f32);
            assert!(
                ext.entrance_clear_width_m >= min_pw && ext.entrance_clear_height_m >= min_ph,
                "{:?} portal too small",
                spec.id
            );

            // Check no colliding box or catalogue object blocks the entrance portal opening.
            let pz = ext.entrance_portal_center[2];
            let p_min = [-min_pw * 0.48, CAVE_FLOOR_TOP_Y_M + 0.05, pz - 1.5];
            let p_max = [min_pw * 0.48, min_ph - 0.1, pz + 1.5];
            for b in ext.boxes.iter().chain(intr.boxes.iter()).filter(|b| b.collider) {
                assert!(
                    !aabb_overlaps_point_box(b, p_min, p_max),
                    "{:?} collider '{}' blocks entrance portal",
                    spec.id,
                    b.name
                );
            }
            for obj in ext.objects.iter().chain(intr.objects.iter()) {
                if let Some((omin, omax)) = obj.world_collider_aabb() {
                    assert!(
                        !aabb_overlaps(omin, omax, p_min, p_max),
                        "{:?} object {:?} blocks entrance portal",
                        spec.id,
                        obj.kind
                    );
                }
            }

            // Check interior runway clearance (3.6 m wide × ~3.0 m high) down the central corridor.
            let z_start = if spec.kind == SecretSiteKind::CaveSystem {
                -9.2
            } else {
                -2.6
            };
            let run_min = [-1.8, CAVE_FLOOR_TOP_Y_M + 0.05, z_start];
            let run_max = [1.8, 3.2, pz - 0.5];
            for b in ext.boxes.iter().chain(intr.boxes.iter()).filter(|b| b.collider) {
                assert!(
                    !aabb_overlaps_point_box(b, run_min, run_max),
                    "{:?} collider '{}' blocks central corridor",
                    spec.id,
                    b.name
                );
            }
            for obj in ext.objects.iter().chain(intr.objects.iter()) {
                if let Some((omin, omax)) = obj.world_collider_aabb() {
                    assert!(
                        !aabb_overlaps(omin, omax, run_min, run_max),
                        "{:?} object {:?} blocks central corridor",
                        spec.id,
                        obj.kind
                    );
                }
            }

            // Check CaveSystem side-branch doorway clearance (3.6 m wide × ~3.0 m high).
            if spec.kind == SecretSiteKind::CaveSystem {
                let s = side_branch_sign(spec);
                let x_lo = (s * 5.8).min(s * 9.0);
                let x_hi = (s * 5.8).max(s * 9.0);
                let sb_min = [x_lo, CAVE_FLOOR_TOP_Y_M + 0.05, -3.8];
                let sb_max = [x_hi, 3.25, -0.2];
                for b in ext.boxes.iter().chain(intr.boxes.iter()).filter(|b| b.collider) {
                    assert!(
                        !aabb_overlaps_point_box(b, sb_min, sb_max),
                        "{:?} collider '{}' blocks side-branch doorway",
                        spec.id,
                        b.name
                    );
                }
                for obj in ext.objects.iter().chain(intr.objects.iter()) {
                    if let Some((omin, omax)) = obj.world_collider_aabb() {
                        assert!(
                            !aabb_overlaps(omin, omax, sb_min, sb_max),
                            "{:?} object {:?} blocks side-branch doorway",
                            spec.id,
                            obj.kind
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn exterior_skirts_reach_below_terrain_and_fit_radius() {
        for spec in &SECRET_SITES {
            let ext = generate_cave_exterior(spec);
            let deepest_y = ext
                .boxes
                .iter()
                .filter(|b| b.collider)
                .map(|b| b.center[1] - b.size[1] * 0.5)
                .fold(f32::INFINITY, f32::min);
            assert!(
                deepest_y <= -7.5,
                "{:?} missing deep foundation skirt (deepest={deepest_y:.2})",
                spec.id
            );

            for b in &ext.boxes {
                let hx = b.size[0] * 0.5;
                let hz = b.size[2] * 0.5;
                // Check center stays within radius and structural collider outer edges stay near radius.
                let dist = b.center[0].hypot(b.center[2]);
                assert!(
                    dist <= spec.exterior_radius_m,
                    "{:?} ext box '{}' center dist {dist:.1} > radius {:.1}",
                    spec.id,
                    b.name,
                    spec.exterior_radius_m
                );
                if b.collider {
                    let far = (b.center[0].abs() + hx).hypot(b.center[2].abs() + hz);
                    assert!(
                        far <= spec.exterior_radius_m + 1.5,
                        "{:?} ext collider '{}' corner {far:.1} exceeds radius {:.1}",
                        spec.id,
                        b.name,
                        spec.exterior_radius_m
                    );
                }
            }
            for obj in &ext.objects {
                let dist = obj.pos_m[0].hypot(obj.pos_m[2]);
                assert!(
                    dist <= spec.exterior_radius_m,
                    "{:?} ext object {:?} dist {dist:.1} > radius {:.1}",
                    spec.id,
                    obj.kind,
                    spec.exterior_radius_m
                );
            }
        }
    }

    #[test]
    fn waterfall_grotto_and_sea_cave_pools_are_visible_and_recessed_below_hollow_rims() {
        let mut checked = 0usize;
        for spec in &SECRET_SITES {
            if spec.kind != SecretSiteKind::CaveSystem
                || !matches!(spec.theme, CaveTheme::WaterfallGrotto | CaveTheme::SeaCave)
            {
                continue;
            }
            checked += 1;
            let intr = generate_cave_interior(spec);
            let pool = intr
                .cyls
                .iter()
                .find(|c| c.name == "CenterpiecePool")
                .unwrap_or_else(|| panic!("{:?}: missing CenterpiecePool", spec.id));
            assert_eq!(pool.material, CaveMaterial::WaterPool);
            let water_top = pool.center[1] + pool.height_m * 0.5;
            let water_bot = pool.center[1] - pool.height_m * 0.5;
            assert!(
                water_bot >= CAVE_FLOOR_TOP_Y_M,
                "{:?}: pool bottom {water_bot:.3} below floor",
                spec.id
            );

            // Zero solid non-water cylinders may cap over the water surface.
            for c in &intr.cyls {
                if c.name == "CenterpiecePool" || c.material == CaveMaterial::WaterPool {
                    continue;
                }
                let c_top = c.center[1] + c.height_m * 0.5;
                let dist_xz = (c.center[0] - pool.center[0]).hypot(c.center[2] - pool.center[2]);
                if dist_xz < pool.top_r_m {
                    assert!(
                        c_top <= water_bot + 1e-3,
                        "{:?}: cylinder '{}' (top={c_top:.3}) entombs CenterpiecePool (water={water_bot:.3}..{water_top:.3})",
                        spec.id,
                        c.name
                    );
                }
            }

            // Hollow mossy rim segments must surround the pool strictly above water_top.
            let rim_segs: Vec<&CaveBoxPart> = intr
                .boxes
                .iter()
                .filter(|b| b.name.starts_with("CenterpiecePoolRim_"))
                .collect();
            assert_eq!(
                rim_segs.len(),
                CAVE_POOL_RIM_SEGS,
                "{:?}: expected {CAVE_POOL_RIM_SEGS} hollow rim segments",
                spec.id
            );
            for seg in rim_segs {
                let seg_top = seg.center[1] + seg.size[1] * 0.5;
                assert!(
                    seg_top - water_top >= 0.14,
                    "{:?}: rim '{}' top ({seg_top:.3}) must clear water ({water_top:.3}) by >= 0.14 m",
                    spec.id,
                    seg.name
                );
                let dist_xz = (seg.center[0] - pool.center[0]).hypot(seg.center[2] - pool.center[2]);
                let inner_face_r = dist_xz - seg.size[0] * 0.5;
                assert!(
                    inner_face_r >= CAVE_POOL_INNER_R_M - 0.02,
                    "{:?}: rim '{}' intrudes into open pool interior (r={inner_face_r:.3})",
                    spec.id,
                    seg.name
                );
            }
        }
        assert_eq!(checked, 2, "expected TwinFallsGrotto and BasaltTideVault verified");
    }
}
