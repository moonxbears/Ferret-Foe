//! Shared procedural textures, shader materials, and stylized PBR palette (GDExtension bridge).
//!
//! Single canonical owner for all `StandardMaterial3D` and `ShaderMaterial` instances across the
//! master island, physics gyms, player rig, gear, props, NPCs, and pooled particle bursts.

use crate::world::baker::save_resource;
use crate::world::map::{IslandMap, SEA_LEVEL, WORLD_HALF_D, WORLD_HALF_W};
use crate::world::procedural_textures::{
    PBR_TEX_SIZE_PX, PbrTextureSet, gen_aggregate_pbr, gen_asphalt_pbr, gen_brick_pbr,
    gen_brushed_brass_pbr, gen_cardboard_pbr, gen_carpet_pbr, gen_ceramic_tile_pbr,
    gen_chalkboard_slate_pbr, gen_checker_marble_pbr, gen_cliff_rock_pbr, gen_cobble_pbr,
    gen_dressed_stone_pbr, gen_drywall_pbr, gen_granite_counter_pbr, gen_granite_seawall_pbr,
    gen_hardwood_floor_pbr, gen_hay_straw_pbr, gen_marble_tile_pbr, gen_marble_vein_pbr,
    gen_matte_clay_micro_pbr, gen_mirror_chrome_pbr, gen_painted_metal_pbr, gen_plaster_stucco_pbr,
    gen_porcelain_pbr, gen_roof_shingles_pbr, gen_rug_pattern_pbr, gen_screen_dark_pbr,
    gen_sidewalk_pbr, gen_skyscraper_windows_metallic, gen_skyscraper_windows_pbr, gen_stripes_pbr,
    gen_terrain_detail_maps, gen_tree_bark_pbr, gen_wainscot_wood_pbr, gen_warm_lamp_glow_pbr,
    gen_wood_planks_pbr, gen_woven_fabric_pbr,
};
use godot::builtin::PackedByteArray;
use godot::classes::base_material_3d::{
    CullMode, DiffuseMode, Feature, Flags, ShadingMode, TextureFilter, TextureParam, Transparency,
};
use godot::classes::image::Format as ImageFormat;
use godot::classes::{
    Image, ImageTexture, ProjectSettings, Resource, ResourceLoader, Shader, ShaderMaterial,
    StandardMaterial3D, Texture2D,
};
use godot::global::Error as GodotError;
use godot::prelude::*;

const TEXTURES_DIR_RES: &str = "res://assets/world/textures";
const MATERIALS_DIR_RES: &str = "res://assets/world/materials";
const CONTROL_MAP_TEX_PATH: &str = "res://assets/world/textures/terrain_control_map.res";
const BIOME_WEIGHTS_A_TEX_PATH: &str = "res://assets/world/textures/terrain_biome_weights_a.res";
const BIOME_WEIGHTS_B_TEX_PATH: &str = "res://assets/world/textures/terrain_biome_weights_b.res";
const SHORE_WEIGHTS_TEX_PATH: &str = "res://assets/world/textures/terrain_shore_weights.res";
const DETAIL_ORGANIC_TEX_PATH: &str = "res://assets/world/textures/terrain_detail_organic.res";
const DETAIL_ROCK_TEX_PATH: &str = "res://assets/world/textures/terrain_detail_rock.res";
const DETAIL_PAVE_TEX_PATH: &str = "res://assets/world/textures/terrain_detail_pave.res";
const CONTROL_MAP_W_PX: u32 = 1024;
const CONTROL_MAP_H_PX: u32 = 563;
const MASTER_MAP_W_PX: u32 = 1024;
const MASTER_MAP_H_PX: u32 = 563;

/// Canonical asset path for the baked `1024x563 RGBA8` master map texture.
pub const MASTER_MAP_TEX_PATH: &str = "res://assets/world/textures/master_map.res";
/// Canonical asset path for the baked `641x353 RF` world terrain heightmap matching static tiles.
pub const HEIGHT_MAP_TEX_PATH: &str = "res://assets/world/textures/terrain_height_map.res";
/// Canonical asset path for the baked `2048x1126 RGBA8` linear grass mask (`density, height, flowers, canopy_ao`).
pub const GRASS_MASK_TEX_PATH: &str = "res://assets/world/textures/terrain_grass_mask.res";
/// Canonical asset path for the baked terrain `ShaderMaterial`.
pub const TERRAIN_MAT_PATH: &str = "res://assets/world/materials/terrain.res";
/// Canonical asset path for the baked sky `ShaderMaterial`.
pub const SKY_MAT_PATH: &str = "res://assets/world/materials/sky.res";
/// Canonical asset path for the baked foliage `ShaderMaterial`.
pub const FOLIAGE_MAT_PATH: &str = "res://assets/world/materials/foliage.res";
/// Canonical asset path for the baked stylized GPU grass `ShaderMaterial`.
pub const GRASS_MAT_PATH: &str = "res://assets/world/materials/grass.res";
/// Canonical asset path for the baked ocean water `ShaderMaterial`.
pub const WATER_OCEAN_MAT_PATH: &str = "res://assets/world/materials/water_ocean.res";
/// Canonical asset path for the baked river water `ShaderMaterial`.
pub const WATER_RIVER_MAT_PATH: &str = "res://assets/world/materials/water_river.res";
/// Canonical asset path for the baked waterfall `ShaderMaterial`.
pub const WATER_WATERFALL_MAT_PATH: &str = "res://assets/world/materials/water_waterfall.res";
/// Canonical asset path for the baked plunge pool water `ShaderMaterial`.
pub const WATER_POOL_MAT_PATH: &str = "res://assets/world/materials/water_pool.res";

/// Canonical slot identifier backed by `MaterialPalette`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(usize)]
pub enum MaterialKey {
    Marble = 0,
    MarbleDark,
    MuseumFloor,
    Stone,
    StoneDark,
    Brick,
    RedBarn,
    WoodPlank,
    WoodDark,
    WoodLog,
    Gold,
    VelvetRed,
    Steel,
    SteelDark,
    Asphalt,
    GlassCyan,
    GlassDome,
    RoofSlate,
    RoofRed,
    FoliagePine,
    FoliageApple,
    FoliageMeadow,
    TrunkBrown,
    AppleRed,
    HayGold,
    CreamWall,
    PastelBlue,
    PastelYellow,
    PastelCoral,
    PastelMint,
    SkyscraperGlass,
    BridgeRed,
    LighthouseStripe,
    VentMetal,
    HoardGlow,
    CrystalCyan,
    CarnivalStripe,
    RailTie,
    LampGlow,
    TrampolineBlue,
    ParticleUnshaded,
    FurBrown,
    FurCream,
    FurDark,
    PinkNose,
    EyeBlack,
    EyeWhite,
    CupRed,
    CupWhite,
    SkateYellow,
    SkateWheel,
    HardHatYellow,
    SpaceGlass,
    CollarSilver,
    JetpackRed,
    CaptainNavy,
    Skin,
    GuardBlue,
    GuardPants,
    GuardCap,
    FarmerRed,
    FarmerOveralls,
    StrawHat,
    MustacheDark,
    MusicianPurple,
    MusicianPants,
    ShopperPink,
    ShopperTeal,
    PatronBlue,
    PatronPants,
    TouristYellow,
    TouristPants,
    ChickenWhite,
    ChickenComb,
    ChickenBeak,
    CliffRock,
    Bark,
    Cobble,
    Sidewalk,
    VertexColorLit,
    VertexColorGlass,
    RoadStripeYellow,
    RoadEdgeWhite,
    HighwayOrange,
    RailBallast,
    SeawallGranite,
    GravelTrail,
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
    ScreenDark,
    BrassTrim,
    ChalkboardSlate,
    WainscotWood,
    MirrorChrome,
    MarbleTile,
    RugPattern,
    WarmLampGlow,
    CaveRockDark,
    CaveRockMoss,
    CrystalAmethyst,
    GlowMushroomCyan,
    GlowMushroomAmber,
    AncientRelicGold,
    RustIron,
    CrackedPorcelain,
    FrostedGlass,
    FlamingoPink,
    StoryPrintAtlas,
}

impl MaterialKey {
    /// Total number of standard PBR slots in `MaterialPalette`.
    pub const COUNT: usize = MaterialKey::StoryPrintAtlas as usize + 1;

    /// Canonical ordered list of every `MaterialKey` slot.
    pub const ALL: [MaterialKey; MaterialKey::COUNT] = [
        MaterialKey::Marble,
        MaterialKey::MarbleDark,
        MaterialKey::MuseumFloor,
        MaterialKey::Stone,
        MaterialKey::StoneDark,
        MaterialKey::Brick,
        MaterialKey::RedBarn,
        MaterialKey::WoodPlank,
        MaterialKey::WoodDark,
        MaterialKey::WoodLog,
        MaterialKey::Gold,
        MaterialKey::VelvetRed,
        MaterialKey::Steel,
        MaterialKey::SteelDark,
        MaterialKey::Asphalt,
        MaterialKey::GlassCyan,
        MaterialKey::GlassDome,
        MaterialKey::RoofSlate,
        MaterialKey::RoofRed,
        MaterialKey::FoliagePine,
        MaterialKey::FoliageApple,
        MaterialKey::FoliageMeadow,
        MaterialKey::TrunkBrown,
        MaterialKey::AppleRed,
        MaterialKey::HayGold,
        MaterialKey::CreamWall,
        MaterialKey::PastelBlue,
        MaterialKey::PastelYellow,
        MaterialKey::PastelCoral,
        MaterialKey::PastelMint,
        MaterialKey::SkyscraperGlass,
        MaterialKey::BridgeRed,
        MaterialKey::LighthouseStripe,
        MaterialKey::VentMetal,
        MaterialKey::HoardGlow,
        MaterialKey::CrystalCyan,
        MaterialKey::CarnivalStripe,
        MaterialKey::RailTie,
        MaterialKey::LampGlow,
        MaterialKey::TrampolineBlue,
        MaterialKey::ParticleUnshaded,
        MaterialKey::FurBrown,
        MaterialKey::FurCream,
        MaterialKey::FurDark,
        MaterialKey::PinkNose,
        MaterialKey::EyeBlack,
        MaterialKey::EyeWhite,
        MaterialKey::CupRed,
        MaterialKey::CupWhite,
        MaterialKey::SkateYellow,
        MaterialKey::SkateWheel,
        MaterialKey::HardHatYellow,
        MaterialKey::SpaceGlass,
        MaterialKey::CollarSilver,
        MaterialKey::JetpackRed,
        MaterialKey::CaptainNavy,
        MaterialKey::Skin,
        MaterialKey::GuardBlue,
        MaterialKey::GuardPants,
        MaterialKey::GuardCap,
        MaterialKey::FarmerRed,
        MaterialKey::FarmerOveralls,
        MaterialKey::StrawHat,
        MaterialKey::MustacheDark,
        MaterialKey::MusicianPurple,
        MaterialKey::MusicianPants,
        MaterialKey::ShopperPink,
        MaterialKey::ShopperTeal,
        MaterialKey::PatronBlue,
        MaterialKey::PatronPants,
        MaterialKey::TouristYellow,
        MaterialKey::TouristPants,
        MaterialKey::ChickenWhite,
        MaterialKey::ChickenComb,
        MaterialKey::ChickenBeak,
        MaterialKey::CliffRock,
        MaterialKey::Bark,
        MaterialKey::Cobble,
        MaterialKey::Sidewalk,
        MaterialKey::VertexColorLit,
        MaterialKey::VertexColorGlass,
        MaterialKey::RoadStripeYellow,
        MaterialKey::RoadEdgeWhite,
        MaterialKey::HighwayOrange,
        MaterialKey::RailBallast,
        MaterialKey::SeawallGranite,
        MaterialKey::GravelTrail,
        MaterialKey::DrywallWhite,
        MaterialKey::CeramicTile,
        MaterialKey::BathroomTile,
        MaterialKey::CarpetBeige,
        MaterialKey::CarpetOffice,
        MaterialKey::HardwoodFloor,
        MaterialKey::PorcelainWhite,
        MaterialKey::CounterGranite,
        MaterialKey::FabricUpholstery,
        MaterialKey::BeddingBlue,
        MaterialKey::BeddingWarm,
        MaterialKey::CardboardBox,
        MaterialKey::ScreenDark,
        MaterialKey::BrassTrim,
        MaterialKey::ChalkboardSlate,
        MaterialKey::WainscotWood,
        MaterialKey::MirrorChrome,
        MaterialKey::MarbleTile,
        MaterialKey::RugPattern,
        MaterialKey::WarmLampGlow,
        MaterialKey::CaveRockDark,
        MaterialKey::CaveRockMoss,
        MaterialKey::CrystalAmethyst,
        MaterialKey::GlowMushroomCyan,
        MaterialKey::GlowMushroomAmber,
        MaterialKey::AncientRelicGold,
        MaterialKey::RustIron,
        MaterialKey::CrackedPorcelain,
        MaterialKey::FrostedGlass,
        MaterialKey::FlamingoPink,
        MaterialKey::StoryPrintAtlas,
    ];

    /// Convert a raw slot index back into a `MaterialKey`, if valid.
    pub fn from_slot(slot: usize) -> Option<Self> {
        Self::ALL.get(slot).copied()
    }

    /// Unique `snake_case` filename stem for this material's saved `.res` asset.
    pub fn asset_slug(self) -> &'static str {
        match self {
            MaterialKey::Marble => "marble",
            MaterialKey::MarbleDark => "marble_dark",
            MaterialKey::MuseumFloor => "museum_floor",
            MaterialKey::Stone => "stone",
            MaterialKey::StoneDark => "stone_dark",
            MaterialKey::Brick => "brick",
            MaterialKey::RedBarn => "red_barn",
            MaterialKey::WoodPlank => "wood_plank",
            MaterialKey::WoodDark => "wood_dark",
            MaterialKey::WoodLog => "wood_log",
            MaterialKey::Gold => "gold",
            MaterialKey::VelvetRed => "velvet_red",
            MaterialKey::Steel => "steel",
            MaterialKey::SteelDark => "steel_dark",
            MaterialKey::Asphalt => "asphalt",
            MaterialKey::GlassCyan => "glass_cyan",
            MaterialKey::GlassDome => "glass_dome",
            MaterialKey::RoofSlate => "roof_slate",
            MaterialKey::RoofRed => "roof_red",
            MaterialKey::FoliagePine => "foliage_pine",
            MaterialKey::FoliageApple => "foliage_apple",
            MaterialKey::FoliageMeadow => "foliage_meadow",
            MaterialKey::TrunkBrown => "trunk_brown",
            MaterialKey::AppleRed => "apple_red",
            MaterialKey::HayGold => "hay_gold",
            MaterialKey::CreamWall => "cream_wall",
            MaterialKey::PastelBlue => "pastel_blue",
            MaterialKey::PastelYellow => "pastel_yellow",
            MaterialKey::PastelCoral => "pastel_coral",
            MaterialKey::PastelMint => "pastel_mint",
            MaterialKey::SkyscraperGlass => "skyscraper_glass",
            MaterialKey::BridgeRed => "bridge_red",
            MaterialKey::LighthouseStripe => "lighthouse_stripe",
            MaterialKey::VentMetal => "vent_metal",
            MaterialKey::HoardGlow => "hoard_glow",
            MaterialKey::CrystalCyan => "crystal_cyan",
            MaterialKey::CarnivalStripe => "carnival_stripe",
            MaterialKey::RailTie => "rail_tie",
            MaterialKey::LampGlow => "lamp_glow",
            MaterialKey::TrampolineBlue => "trampoline_blue",
            MaterialKey::ParticleUnshaded => "particle_unshaded",
            MaterialKey::FurBrown => "fur_brown",
            MaterialKey::FurCream => "fur_cream",
            MaterialKey::FurDark => "fur_dark",
            MaterialKey::PinkNose => "pink_nose",
            MaterialKey::EyeBlack => "eye_black",
            MaterialKey::EyeWhite => "eye_white",
            MaterialKey::CupRed => "cup_red",
            MaterialKey::CupWhite => "cup_white",
            MaterialKey::SkateYellow => "skate_yellow",
            MaterialKey::SkateWheel => "skate_wheel",
            MaterialKey::HardHatYellow => "hard_hat_yellow",
            MaterialKey::SpaceGlass => "space_glass",
            MaterialKey::CollarSilver => "collar_silver",
            MaterialKey::JetpackRed => "jetpack_red",
            MaterialKey::CaptainNavy => "captain_navy",
            MaterialKey::Skin => "skin",
            MaterialKey::GuardBlue => "guard_blue",
            MaterialKey::GuardPants => "guard_pants",
            MaterialKey::GuardCap => "guard_cap",
            MaterialKey::FarmerRed => "farmer_red",
            MaterialKey::FarmerOveralls => "farmer_overalls",
            MaterialKey::StrawHat => "straw_hat",
            MaterialKey::MustacheDark => "mustache_dark",
            MaterialKey::MusicianPurple => "musician_purple",
            MaterialKey::MusicianPants => "musician_pants",
            MaterialKey::ShopperPink => "shopper_pink",
            MaterialKey::ShopperTeal => "shopper_teal",
            MaterialKey::PatronBlue => "patron_blue",
            MaterialKey::PatronPants => "patron_pants",
            MaterialKey::TouristYellow => "tourist_yellow",
            MaterialKey::TouristPants => "tourist_pants",
            MaterialKey::ChickenWhite => "chicken_white",
            MaterialKey::ChickenComb => "chicken_comb",
            MaterialKey::ChickenBeak => "chicken_beak",
            MaterialKey::CliffRock => "cliff_rock",
            MaterialKey::Bark => "bark",
            MaterialKey::Cobble => "cobble",
            MaterialKey::Sidewalk => "sidewalk",
            MaterialKey::VertexColorLit => "vertex_color_lit",
            MaterialKey::VertexColorGlass => "vertex_color_glass",
            MaterialKey::RoadStripeYellow => "road_stripe_yellow",
            MaterialKey::RoadEdgeWhite => "road_edge_white",
            MaterialKey::HighwayOrange => "highway_orange",
            MaterialKey::RailBallast => "rail_ballast",
            MaterialKey::SeawallGranite => "seawall_granite",
            MaterialKey::GravelTrail => "gravel_trail",
            MaterialKey::DrywallWhite => "drywall_white",
            MaterialKey::CeramicTile => "ceramic_tile",
            MaterialKey::BathroomTile => "bathroom_tile",
            MaterialKey::CarpetBeige => "carpet_beige",
            MaterialKey::CarpetOffice => "carpet_office",
            MaterialKey::HardwoodFloor => "hardwood_floor",
            MaterialKey::PorcelainWhite => "porcelain_white",
            MaterialKey::CounterGranite => "counter_granite",
            MaterialKey::FabricUpholstery => "fabric_upholstery",
            MaterialKey::BeddingBlue => "bedding_blue",
            MaterialKey::BeddingWarm => "bedding_warm",
            MaterialKey::CardboardBox => "cardboard_box",
            MaterialKey::ScreenDark => "screen_dark",
            MaterialKey::BrassTrim => "brass_trim",
            MaterialKey::ChalkboardSlate => "chalkboard_slate",
            MaterialKey::WainscotWood => "wainscot_wood",
            MaterialKey::MirrorChrome => "mirror_chrome",
            MaterialKey::MarbleTile => "marble_tile",
            MaterialKey::RugPattern => "rug_pattern",
            MaterialKey::WarmLampGlow => "warm_lamp_glow",
            MaterialKey::CaveRockDark => "cave_rock_dark",
            MaterialKey::CaveRockMoss => "cave_rock_moss",
            MaterialKey::CrystalAmethyst => "crystal_amethyst",
            MaterialKey::GlowMushroomCyan => "glow_mushroom_cyan",
            MaterialKey::GlowMushroomAmber => "glow_mushroom_amber",
            MaterialKey::AncientRelicGold => "ancient_relic_gold",
            MaterialKey::RustIron => "rust_iron",
            MaterialKey::CrackedPorcelain => "cracked_porcelain",
            MaterialKey::FrostedGlass => "frosted_glass",
            MaterialKey::FlamingoPink => "flamingo_pink",
            MaterialKey::StoryPrintAtlas => "story_print_atlas",
        }
    }
}

/// Shared registry of all shader and PBR materials used across Frizzy Foe.
#[derive(Clone)]
pub struct MaterialPalette {
    // Shader materials
    pub terrain: Gd<ShaderMaterial>,
    pub sky_shader_mat: Gd<ShaderMaterial>,
    pub foliage_shader_mat: Gd<ShaderMaterial>,
    pub grass_shader_mat: Gd<ShaderMaterial>,
    pub water_ocean: Gd<ShaderMaterial>,
    pub water_river: Gd<ShaderMaterial>,
    pub water_waterfall: Gd<ShaderMaterial>,
    pub water_pool: Gd<ShaderMaterial>,

    // Core architecture & props
    pub marble: Gd<StandardMaterial3D>,
    pub marble_dark: Gd<StandardMaterial3D>,
    pub museum_floor: Gd<StandardMaterial3D>,
    pub stone: Gd<StandardMaterial3D>,
    pub stone_dark: Gd<StandardMaterial3D>,
    pub brick: Gd<StandardMaterial3D>,
    pub red_barn: Gd<StandardMaterial3D>,
    pub wood_plank: Gd<StandardMaterial3D>,
    pub wood_dark: Gd<StandardMaterial3D>,
    pub wood_log: Gd<StandardMaterial3D>,
    pub gold: Gd<StandardMaterial3D>,
    pub velvet_red: Gd<StandardMaterial3D>,
    pub steel: Gd<StandardMaterial3D>,
    pub steel_dark: Gd<StandardMaterial3D>,
    pub asphalt: Gd<StandardMaterial3D>,
    pub glass_cyan: Gd<StandardMaterial3D>,
    pub glass_dome: Gd<StandardMaterial3D>,
    pub roof_slate: Gd<StandardMaterial3D>,
    pub roof_red: Gd<StandardMaterial3D>,
    pub foliage_pine: Gd<StandardMaterial3D>,
    pub foliage_apple: Gd<StandardMaterial3D>,
    pub foliage_meadow: Gd<StandardMaterial3D>,
    pub trunk_brown: Gd<StandardMaterial3D>,
    pub apple_red: Gd<StandardMaterial3D>,
    pub hay_gold: Gd<StandardMaterial3D>,
    pub cream_wall: Gd<StandardMaterial3D>,
    pub pastel_blue: Gd<StandardMaterial3D>,
    pub pastel_yellow: Gd<StandardMaterial3D>,
    pub pastel_coral: Gd<StandardMaterial3D>,
    pub pastel_mint: Gd<StandardMaterial3D>,
    pub skyscraper_glass: Gd<StandardMaterial3D>,
    pub bridge_red: Gd<StandardMaterial3D>,
    pub lighthouse_stripe: Gd<StandardMaterial3D>,
    pub vent_metal: Gd<StandardMaterial3D>,
    pub hoard_glow: Gd<StandardMaterial3D>,
    pub crystal_cyan: Gd<StandardMaterial3D>,
    pub carnival_stripe: Gd<StandardMaterial3D>,
    pub rail_tie: Gd<StandardMaterial3D>,
    pub lamp_glow: Gd<StandardMaterial3D>,
    pub trampoline_blue: Gd<StandardMaterial3D>,
    pub particle_unshaded: Gd<StandardMaterial3D>,

    // Ferret fur & face
    pub fur_brown: Gd<StandardMaterial3D>,
    pub fur_cream: Gd<StandardMaterial3D>,
    pub fur_dark: Gd<StandardMaterial3D>,
    pub pink_nose: Gd<StandardMaterial3D>,
    pub eye_black: Gd<StandardMaterial3D>,
    pub eye_white: Gd<StandardMaterial3D>,

    // Ferret gear
    pub cup_red: Gd<StandardMaterial3D>,
    pub cup_white: Gd<StandardMaterial3D>,
    pub skate_yellow: Gd<StandardMaterial3D>,
    pub skate_wheel: Gd<StandardMaterial3D>,
    pub hard_hat_yellow: Gd<StandardMaterial3D>,
    pub space_glass: Gd<StandardMaterial3D>,
    pub collar_silver: Gd<StandardMaterial3D>,
    pub jetpack_red: Gd<StandardMaterial3D>,
    pub captain_navy: Gd<StandardMaterial3D>,

    // NPCs & chickens
    pub skin: Gd<StandardMaterial3D>,
    pub guard_blue: Gd<StandardMaterial3D>,
    pub guard_pants: Gd<StandardMaterial3D>,
    pub guard_cap: Gd<StandardMaterial3D>,
    pub farmer_red: Gd<StandardMaterial3D>,
    pub farmer_overalls: Gd<StandardMaterial3D>,
    pub straw_hat: Gd<StandardMaterial3D>,
    pub mustache_dark: Gd<StandardMaterial3D>,
    pub musician_purple: Gd<StandardMaterial3D>,
    pub musician_pants: Gd<StandardMaterial3D>,
    pub shopper_pink: Gd<StandardMaterial3D>,
    pub shopper_teal: Gd<StandardMaterial3D>,
    pub patron_blue: Gd<StandardMaterial3D>,
    pub patron_pants: Gd<StandardMaterial3D>,
    pub tourist_yellow: Gd<StandardMaterial3D>,
    pub tourist_pants: Gd<StandardMaterial3D>,
    pub chicken_white: Gd<StandardMaterial3D>,
    pub chicken_comb: Gd<StandardMaterial3D>,
    pub chicken_beak: Gd<StandardMaterial3D>,

    // Terrain-adjacent & paving detail
    pub cliff_rock: Gd<StandardMaterial3D>,
    pub bark: Gd<StandardMaterial3D>,
    pub cobble: Gd<StandardMaterial3D>,
    pub sidewalk: Gd<StandardMaterial3D>,
    pub vertex_color_lit: Gd<StandardMaterial3D>,
    pub vertex_color_glass: Gd<StandardMaterial3D>,

    // Phase 1 road, rail, trail & waterfront ribbons (all default CullMode::BACK)
    pub road_stripe_yellow: Gd<StandardMaterial3D>,
    pub road_edge_white: Gd<StandardMaterial3D>,
    pub highway_orange: Gd<StandardMaterial3D>,
    pub rail_ballast: Gd<StandardMaterial3D>,
    pub seawall_granite: Gd<StandardMaterial3D>,
    pub gravel_trail: Gd<StandardMaterial3D>,

    // Interior walls, flooring, fixtures, textiles & storage
    pub drywall_white: Gd<StandardMaterial3D>,
    pub ceramic_tile: Gd<StandardMaterial3D>,
    pub bathroom_tile: Gd<StandardMaterial3D>,
    pub carpet_beige: Gd<StandardMaterial3D>,
    pub carpet_office: Gd<StandardMaterial3D>,
    pub hardwood_floor: Gd<StandardMaterial3D>,
    pub porcelain_white: Gd<StandardMaterial3D>,
    pub counter_granite: Gd<StandardMaterial3D>,
    pub fabric_upholstery: Gd<StandardMaterial3D>,
    pub bedding_blue: Gd<StandardMaterial3D>,
    pub bedding_warm: Gd<StandardMaterial3D>,
    pub cardboard_box: Gd<StandardMaterial3D>,
    pub screen_dark: Gd<StandardMaterial3D>,
    pub brass_trim: Gd<StandardMaterial3D>,
    pub chalkboard_slate: Gd<StandardMaterial3D>,
    pub wainscot_wood: Gd<StandardMaterial3D>,
    pub mirror_chrome: Gd<StandardMaterial3D>,
    pub marble_tile: Gd<StandardMaterial3D>,
    pub rug_pattern: Gd<StandardMaterial3D>,
    pub warm_lamp_glow: Gd<StandardMaterial3D>,

    // Underground caves, bioluminescence & ancient relics
    pub cave_rock_dark: Gd<StandardMaterial3D>,
    pub cave_rock_moss: Gd<StandardMaterial3D>,
    pub crystal_amethyst: Gd<StandardMaterial3D>,
    pub glow_mushroom_cyan: Gd<StandardMaterial3D>,
    pub glow_mushroom_amber: Gd<StandardMaterial3D>,
    pub ancient_relic_gold: Gd<StandardMaterial3D>,

    // Story keepsakes, Order/Madness overlays & printed decals
    pub rust_iron: Gd<StandardMaterial3D>,
    pub cracked_porcelain: Gd<StandardMaterial3D>,
    pub frosted_glass: Gd<StandardMaterial3D>,
    pub flamingo_pink: Gd<StandardMaterial3D>,
    pub story_print_atlas: Gd<StandardMaterial3D>,
}

fn ensure_asset_dir(res_path: &str) -> Result<(), String> {
    let abs = ProjectSettings::singleton()
        .globalize_path(res_path)
        .to_string();
    std::fs::create_dir_all(&abs)
        .map_err(|e| format!("Failed to create asset directory '{res_path}' ({abs}): {e}"))
}

fn load_resource<T: Inherits<Resource>>(path: &str) -> Result<Gd<T>, String> {
    let mut loader = ResourceLoader::singleton();
    let res = loader
        .load(path)
        .ok_or_else(|| format!("Missing required asset '{path}'"))?;
    res.try_cast::<T>()
        .map_err(|_| format!("Asset '{path}' has unexpected resource type"))
}

fn load_story_print_atlas_texture(res_path: &str) -> Result<Gd<Texture2D>, String> {
    let mut loader = ResourceLoader::singleton();
    if loader.exists(res_path) {
        if let Some(res) = loader.load(res_path) {
            if let Ok(tex) = res.try_cast::<Texture2D>() {
                return Ok(tex);
            }
        }
    }
    let abs = ProjectSettings::singleton().globalize_path(res_path);
    let mut img = Image::load_from_file(&abs)
        .ok_or_else(|| format!("Missing or unreadable story print atlas texture '{res_path}'"))?;
    let mip_err = img.generate_mipmaps();
    if mip_err != GodotError::OK {
        return Err(format!(
            "Failed to generate mipmaps for story print atlas '{res_path}': {mip_err:?}"
        ));
    }
    let mut tex = ImageTexture::create_from_image(&img)
        .ok_or_else(|| format!("Failed to upload story print atlas texture '{res_path}'"))?;
    save_resource(&mut tex, &format!("{TEXTURES_DIR_RES}/story_print_atlas.res"))?;
    Ok(tex.upcast::<Texture2D>())
}

fn material_asset_path(key: MaterialKey) -> String {
    format!("{MATERIALS_DIR_RES}/{}.res", key.asset_slug())
}

/// Save an arbitrary procedural `ImageTexture` resource to `res_path`.
pub(crate) fn create_and_save_texture(
    bytes: &[u8],
    w: u32,
    h: u32,
    format: ImageFormat,
    generate_mipmaps: bool,
    label: &str,
    path: &str,
) -> Result<Gd<ImageTexture>, String> {
    let data = PackedByteArray::from(bytes);
    let mut img = Image::create_from_data(w as i32, h as i32, false, format, &data)
        .ok_or_else(|| format!("Failed to build procedural image '{label}' ({w}x{h})"))?;
    if generate_mipmaps {
        let err = img.generate_mipmaps();
        if err != GodotError::OK {
            return Err(format!("Failed to generate mipmaps for '{label}': {err:?}"));
        }
    }
    let mut tex = ImageTexture::create_from_image(&img)
        .ok_or_else(|| format!("Failed to build procedural texture '{label}' ({w}x{h})"))?;
    save_resource(&mut tex, path)?;
    Ok(tex)
}

fn apply_clearcoat(m: &mut Gd<StandardMaterial3D>, strength: f32, roughness: f32) {
    m.set_feature(Feature::CLEARCOAT, true);
    m.set_clearcoat(strength);
    m.set_clearcoat_roughness(roughness);
}

fn default_dielectric_specular(rough: f32) -> f32 {
    if rough <= 0.25 {
        0.64
    } else if rough <= 0.50 {
        0.44
    } else {
        0.22
    }
}

fn make_solid(r: f32, g: f32, b: f32, rough: f32, metal: f32) -> Gd<StandardMaterial3D> {
    let mut m = StandardMaterial3D::new_gd();
    m.set_albedo(Color::from_rgb(r, g, b));
    m.set_roughness(rough);
    m.set_metallic(metal);
    m.set_diffuse_mode(DiffuseMode::BURLEY);
    if metal < 0.20 {
        m.set_specular(default_dielectric_specular(rough));
    }
    m
}

fn make_transparent(r: f32, g: f32, b: f32, a: f32, rough: f32, metal: f32) -> Gd<StandardMaterial3D> {
    let mut m = StandardMaterial3D::new_gd();
    m.set_albedo(Color::from_rgba(r, g, b, a));
    m.set_transparency(Transparency::ALPHA);
    m.set_roughness(rough);
    m.set_metallic(metal);
    m
}

/// Baked Godot `ImageTexture` handles for one seamlessly tileable PBR surface set.
struct BakedPbrTextures {
    albedo: Gd<ImageTexture>,
    normal: Gd<ImageTexture>,
    roughness: Gd<ImageTexture>,
}

fn save_pbr_texture_set(set: &PbrTextureSet, label: &str) -> Result<BakedPbrTextures, String> {
    let albedo_path = format!("{TEXTURES_DIR_RES}/{label}.res");
    let normal_path = format!("{TEXTURES_DIR_RES}/{label}_nrm.res");
    let rough_path = format!("{TEXTURES_DIR_RES}/{label}_rgh.res");
    let albedo = create_and_save_texture(
        &set.albedo_rgba,
        set.width,
        set.height,
        ImageFormat::RGBA8,
        true,
        label,
        &albedo_path,
    )?;
    let normal = create_and_save_texture(
        &set.normal_rgba,
        set.width,
        set.height,
        ImageFormat::RGBA8,
        true,
        &format!("{label}_nrm"),
        &normal_path,
    )?;
    let roughness = create_and_save_texture(
        &set.roughness_rgba,
        set.width,
        set.height,
        ImageFormat::RGBA8,
        true,
        &format!("{label}_rgh"),
        &rough_path,
    )?;
    Ok(BakedPbrTextures {
        albedo,
        normal,
        roughness,
    })
}

fn make_pbr_from_baked(
    tex: &BakedPbrTextures,
    tint: Color,
    rough_mul: f32,
    metal: f32,
    normal_scale: f32,
    uv_scale: f32,
) -> Gd<StandardMaterial3D> {
    let mut m = StandardMaterial3D::new_gd();
    m.set_albedo(tint);
    m.set_texture(TextureParam::ALBEDO, &tex.albedo);
    m.set_feature(Feature::NORMAL_MAPPING, true);
    m.set_texture(TextureParam::NORMAL, &tex.normal);
    m.set_normal_scale(normal_scale);
    m.set_texture(TextureParam::ROUGHNESS, &tex.roughness);
    m.set_roughness(rough_mul);
    m.set_metallic(metal);
    m.set_diffuse_mode(DiffuseMode::BURLEY);
    if metal < 0.20 {
        m.set_specular(0.22);
    }
    m.set_texture_filter(TextureFilter::LINEAR_WITH_MIPMAPS_ANISOTROPIC);
    m.set_uv1_scale(Vector3::new(uv_scale, uv_scale, 1.0));
    m
}

/// Build a PBR material using object-space triplanar mapping so large `BoxMesh` slabs, aprons,
/// plazas, and sidewalks never stretch UVs.
fn make_triplanar_from_baked(
    tex: &BakedPbrTextures,
    tint: Color,
    rough_mul: f32,
    metal: f32,
    normal_scale: f32,
    tiles_per_m: f32,
    sharpness: f32,
) -> Gd<StandardMaterial3D> {
    let mut m = make_pbr_from_baked(tex, tint, rough_mul, metal, normal_scale, tiles_per_m);
    m.set_flag(Flags::UV1_USE_TRIPLANAR, true);
    m.set_uv1_scale(Vector3::new(tiles_per_m, tiles_per_m, tiles_per_m));
    m.set_uv1_triplanar_blend_sharpness(sharpness);
    m
}

fn make_triplanar_textured(
    set: &PbrTextureSet,
    rough_mul: f32,
    metal: f32,
    normal_scale: f32,
    tiles_per_m: f32,
    sharpness: f32,
    label: &str,
) -> Result<Gd<StandardMaterial3D>, String> {
    let baked = save_pbr_texture_set(set, label)?;
    Ok(make_triplanar_from_baked(
        &baked,
        Color::WHITE,
        rough_mul,
        metal,
        normal_scale,
        tiles_per_m,
        sharpness,
    ))
}

fn make_pbr_textured(
    set: &PbrTextureSet,
    rough_mul: f32,
    metal: f32,
    normal_scale: f32,
    uv_scale: f32,
    label: &str,
) -> Result<Gd<StandardMaterial3D>, String> {
    let baked = save_pbr_texture_set(set, label)?;
    Ok(make_pbr_from_baked(
        &baked,
        Color::WHITE,
        rough_mul,
        metal,
        normal_scale,
        uv_scale,
    ))
}

fn make_water_mat(
    shader: &Gd<Shader>,
    shallow: Color,
    deep: Color,
    scale: f32,
    height: f32,
    speed: f32,
    flow_y: f32,
    flow_dir: Vector2,
) -> Gd<ShaderMaterial> {
    let mut mat = ShaderMaterial::new_gd();
    mat.set_shader(shader);
    mat.set_shader_parameter("shallow_color", &shallow.to_variant());
    mat.set_shader_parameter("deep_color", &deep.to_variant());
    mat.set_shader_parameter("wave_scale", &scale.to_variant());
    mat.set_shader_parameter("wave_height", &height.to_variant());
    mat.set_shader_parameter("wave_speed", &speed.to_variant());
    mat.set_shader_parameter("flow_speed_y", &flow_y.to_variant());
    mat.set_shader_parameter("flow_dir", &flow_dir.to_variant());
    mat
}

fn make_terrain_mat(
    map: &IslandMap,
) -> Result<(Gd<ShaderMaterial>, Gd<ImageTexture>, Gd<ImageTexture>), String> {
    let maps = map.render_terrain_control_maps(CONTROL_MAP_W_PX, CONTROL_MAP_H_PX);
    let control_tex = create_and_save_texture(
        &maps.control_rgba,
        CONTROL_MAP_W_PX,
        CONTROL_MAP_H_PX,
        ImageFormat::RGBA8,
        false,
        "terrain_control_map",
        CONTROL_MAP_TEX_PATH,
    )?;
    let biome_weights_a = create_and_save_texture(
        &maps.biome_weights_a_rgba,
        CONTROL_MAP_W_PX,
        CONTROL_MAP_H_PX,
        ImageFormat::RGBA8,
        false,
        "terrain_biome_weights_a",
        BIOME_WEIGHTS_A_TEX_PATH,
    )?;
    let biome_weights_b = create_and_save_texture(
        &maps.biome_weights_b_rgba,
        CONTROL_MAP_W_PX,
        CONTROL_MAP_H_PX,
        ImageFormat::RGBA8,
        false,
        "terrain_biome_weights_b",
        BIOME_WEIGHTS_B_TEX_PATH,
    )?;
    let shore_weights = create_and_save_texture(
        &maps.shore_weights_rgba,
        CONTROL_MAP_W_PX,
        CONTROL_MAP_H_PX,
        ImageFormat::RGBA8,
        false,
        "terrain_shore_weights",
        SHORE_WEIGHTS_TEX_PATH,
    )?;

    let details = gen_terrain_detail_maps(PBR_TEX_SIZE_PX);
    let detail_organic = create_and_save_texture(
        &details.organic_rgba,
        details.width,
        details.height,
        ImageFormat::RGBA8,
        true,
        "terrain_detail_organic",
        DETAIL_ORGANIC_TEX_PATH,
    )?;
    let detail_rock = create_and_save_texture(
        &details.rock_rgba,
        details.width,
        details.height,
        ImageFormat::RGBA8,
        true,
        "terrain_detail_rock",
        DETAIL_ROCK_TEX_PATH,
    )?;
    let detail_pave = create_and_save_texture(
        &details.pave_rgba,
        details.width,
        details.height,
        ImageFormat::RGBA8,
        true,
        "terrain_detail_pave",
        DETAIL_PAVE_TEX_PATH,
    )?;

    let shader = load_resource::<Shader>("res://shaders/terrain.gdshader")?;
    let mut mat = ShaderMaterial::new_gd();
    mat.set_shader(&shader);
    mat.set_shader_parameter("control_tex", &control_tex.to_variant());
    mat.set_shader_parameter("biome_weights_a", &biome_weights_a.to_variant());
    mat.set_shader_parameter("biome_weights_b", &biome_weights_b.to_variant());
    mat.set_shader_parameter("shore_weights_tex", &shore_weights.to_variant());
    mat.set_shader_parameter("detail_organic_tex", &detail_organic.to_variant());
    mat.set_shader_parameter("detail_rock_tex", &detail_rock.to_variant());
    mat.set_shader_parameter("detail_pave_tex", &detail_pave.to_variant());
    mat.set_shader_parameter(
        "world_half_size",
        &Vector2::new(WORLD_HALF_W, WORLD_HALF_D).to_variant(),
    );
    mat.set_shader_parameter("sea_level", &SEA_LEVEL.to_variant());
    Ok((mat, biome_weights_a, biome_weights_b))
}

fn make_waterfall_mat() -> Result<Gd<ShaderMaterial>, String> {
    let shader = load_resource::<Shader>("res://shaders/waterfall.gdshader")?;
    let mut mat = ShaderMaterial::new_gd();
    mat.set_shader(&shader);
    mat.set_shader_parameter("top_color", &Color::from_rgba(0.32, 0.84, 0.90, 0.92).to_variant());
    mat.set_shader_parameter("deep_color", &Color::from_rgba(0.02, 0.42, 0.62, 0.94).to_variant());
    mat.set_shader_parameter("foam_color", &Color::from_rgba(0.96, 0.99, 1.0, 0.98).to_variant());
    mat.set_shader_parameter("flow_speed", &2.35_f32.to_variant());
    mat.set_shader_parameter("streak_scale", &6.2_f32.to_variant());
    mat.set_shader_parameter("wobble_amp", &0.18_f32.to_variant());
    mat.set_shader_parameter("billow_strength", &0.62_f32.to_variant());
    Ok(mat)
}

impl MaterialPalette {
    /// Bake and save all textures, shader materials, and PBR materials as `.res` assets.
    pub fn save_all_assets(map: &IslandMap) -> Result<Self, String> {
        ensure_asset_dir(TEXTURES_DIR_RES)?;
        ensure_asset_dir(MATERIALS_DIR_RES)?;

        let master_rgba = map.render_master_map_rgba(MASTER_MAP_W_PX, MASTER_MAP_H_PX);
        create_and_save_texture(
            &master_rgba,
            MASTER_MAP_W_PX,
            MASTER_MAP_H_PX,
            ImageFormat::RGBA8,
            false,
            "master_map",
            MASTER_MAP_TEX_PATH,
        )?;

        let mut palette = Self::build_palette(map)?;
        save_resource(&mut palette.terrain, TERRAIN_MAT_PATH)?;
        save_resource(&mut palette.sky_shader_mat, SKY_MAT_PATH)?;
        save_resource(&mut palette.foliage_shader_mat, FOLIAGE_MAT_PATH)?;
        save_resource(&mut palette.grass_shader_mat, GRASS_MAT_PATH)?;
        save_resource(&mut palette.water_ocean, WATER_OCEAN_MAT_PATH)?;
        save_resource(&mut palette.water_river, WATER_RIVER_MAT_PATH)?;
        save_resource(&mut palette.water_waterfall, WATER_WATERFALL_MAT_PATH)?;
        save_resource(&mut palette.water_pool, WATER_POOL_MAT_PATH)?;

        for &key in &MaterialKey::ALL {
            let path = material_asset_path(key);
            let mut mat = palette.material(key).clone();
            save_resource(&mut mat, &path)?;
        }
        Ok(palette)
    }

    /// Load all 8 `ShaderMaterial`s and all 118 `StandardMaterial3D`s from baked `.res` assets.
    pub fn load_from_assets() -> Result<Self, String> {
        let load_std = |key: MaterialKey| -> Result<Gd<StandardMaterial3D>, String> {
            load_resource::<StandardMaterial3D>(&material_asset_path(key))
        };

        Ok(Self {
            terrain: load_resource::<ShaderMaterial>(TERRAIN_MAT_PATH)?,
            sky_shader_mat: load_resource::<ShaderMaterial>(SKY_MAT_PATH)?,
            foliage_shader_mat: load_resource::<ShaderMaterial>(FOLIAGE_MAT_PATH)?,
            grass_shader_mat: load_resource::<ShaderMaterial>(GRASS_MAT_PATH)?,
            water_ocean: load_resource::<ShaderMaterial>(WATER_OCEAN_MAT_PATH)?,
            water_river: load_resource::<ShaderMaterial>(WATER_RIVER_MAT_PATH)?,
            water_waterfall: load_resource::<ShaderMaterial>(WATER_WATERFALL_MAT_PATH)?,
            water_pool: load_resource::<ShaderMaterial>(WATER_POOL_MAT_PATH)?,
            marble: load_std(MaterialKey::Marble)?,
            marble_dark: load_std(MaterialKey::MarbleDark)?,
            museum_floor: load_std(MaterialKey::MuseumFloor)?,
            stone: load_std(MaterialKey::Stone)?,
            stone_dark: load_std(MaterialKey::StoneDark)?,
            brick: load_std(MaterialKey::Brick)?,
            red_barn: load_std(MaterialKey::RedBarn)?,
            wood_plank: load_std(MaterialKey::WoodPlank)?,
            wood_dark: load_std(MaterialKey::WoodDark)?,
            wood_log: load_std(MaterialKey::WoodLog)?,
            gold: load_std(MaterialKey::Gold)?,
            velvet_red: load_std(MaterialKey::VelvetRed)?,
            steel: load_std(MaterialKey::Steel)?,
            steel_dark: load_std(MaterialKey::SteelDark)?,
            asphalt: load_std(MaterialKey::Asphalt)?,
            glass_cyan: load_std(MaterialKey::GlassCyan)?,
            glass_dome: load_std(MaterialKey::GlassDome)?,
            roof_slate: load_std(MaterialKey::RoofSlate)?,
            roof_red: load_std(MaterialKey::RoofRed)?,
            foliage_pine: load_std(MaterialKey::FoliagePine)?,
            foliage_apple: load_std(MaterialKey::FoliageApple)?,
            foliage_meadow: load_std(MaterialKey::FoliageMeadow)?,
            trunk_brown: load_std(MaterialKey::TrunkBrown)?,
            apple_red: load_std(MaterialKey::AppleRed)?,
            hay_gold: load_std(MaterialKey::HayGold)?,
            cream_wall: load_std(MaterialKey::CreamWall)?,
            pastel_blue: load_std(MaterialKey::PastelBlue)?,
            pastel_yellow: load_std(MaterialKey::PastelYellow)?,
            pastel_coral: load_std(MaterialKey::PastelCoral)?,
            pastel_mint: load_std(MaterialKey::PastelMint)?,
            skyscraper_glass: load_std(MaterialKey::SkyscraperGlass)?,
            bridge_red: load_std(MaterialKey::BridgeRed)?,
            lighthouse_stripe: load_std(MaterialKey::LighthouseStripe)?,
            vent_metal: load_std(MaterialKey::VentMetal)?,
            hoard_glow: load_std(MaterialKey::HoardGlow)?,
            crystal_cyan: load_std(MaterialKey::CrystalCyan)?,
            carnival_stripe: load_std(MaterialKey::CarnivalStripe)?,
            rail_tie: load_std(MaterialKey::RailTie)?,
            lamp_glow: load_std(MaterialKey::LampGlow)?,
            trampoline_blue: load_std(MaterialKey::TrampolineBlue)?,
            particle_unshaded: load_std(MaterialKey::ParticleUnshaded)?,
            fur_brown: load_std(MaterialKey::FurBrown)?,
            fur_cream: load_std(MaterialKey::FurCream)?,
            fur_dark: load_std(MaterialKey::FurDark)?,
            pink_nose: load_std(MaterialKey::PinkNose)?,
            eye_black: load_std(MaterialKey::EyeBlack)?,
            eye_white: load_std(MaterialKey::EyeWhite)?,
            cup_red: load_std(MaterialKey::CupRed)?,
            cup_white: load_std(MaterialKey::CupWhite)?,
            skate_yellow: load_std(MaterialKey::SkateYellow)?,
            skate_wheel: load_std(MaterialKey::SkateWheel)?,
            hard_hat_yellow: load_std(MaterialKey::HardHatYellow)?,
            space_glass: load_std(MaterialKey::SpaceGlass)?,
            collar_silver: load_std(MaterialKey::CollarSilver)?,
            jetpack_red: load_std(MaterialKey::JetpackRed)?,
            captain_navy: load_std(MaterialKey::CaptainNavy)?,
            skin: load_std(MaterialKey::Skin)?,
            guard_blue: load_std(MaterialKey::GuardBlue)?,
            guard_pants: load_std(MaterialKey::GuardPants)?,
            guard_cap: load_std(MaterialKey::GuardCap)?,
            farmer_red: load_std(MaterialKey::FarmerRed)?,
            farmer_overalls: load_std(MaterialKey::FarmerOveralls)?,
            straw_hat: load_std(MaterialKey::StrawHat)?,
            mustache_dark: load_std(MaterialKey::MustacheDark)?,
            musician_purple: load_std(MaterialKey::MusicianPurple)?,
            musician_pants: load_std(MaterialKey::MusicianPants)?,
            shopper_pink: load_std(MaterialKey::ShopperPink)?,
            shopper_teal: load_std(MaterialKey::ShopperTeal)?,
            patron_blue: load_std(MaterialKey::PatronBlue)?,
            patron_pants: load_std(MaterialKey::PatronPants)?,
            tourist_yellow: load_std(MaterialKey::TouristYellow)?,
            tourist_pants: load_std(MaterialKey::TouristPants)?,
            chicken_white: load_std(MaterialKey::ChickenWhite)?,
            chicken_comb: load_std(MaterialKey::ChickenComb)?,
            chicken_beak: load_std(MaterialKey::ChickenBeak)?,
            cliff_rock: load_std(MaterialKey::CliffRock)?,
            bark: load_std(MaterialKey::Bark)?,
            cobble: load_std(MaterialKey::Cobble)?,
            sidewalk: load_std(MaterialKey::Sidewalk)?,
            vertex_color_lit: load_std(MaterialKey::VertexColorLit)?,
            vertex_color_glass: load_std(MaterialKey::VertexColorGlass)?,
            road_stripe_yellow: load_std(MaterialKey::RoadStripeYellow)?,
            road_edge_white: load_std(MaterialKey::RoadEdgeWhite)?,
            highway_orange: load_std(MaterialKey::HighwayOrange)?,
            rail_ballast: load_std(MaterialKey::RailBallast)?,
            seawall_granite: load_std(MaterialKey::SeawallGranite)?,
            gravel_trail: load_std(MaterialKey::GravelTrail)?,
            drywall_white: load_std(MaterialKey::DrywallWhite)?,
            ceramic_tile: load_std(MaterialKey::CeramicTile)?,
            bathroom_tile: load_std(MaterialKey::BathroomTile)?,
            carpet_beige: load_std(MaterialKey::CarpetBeige)?,
            carpet_office: load_std(MaterialKey::CarpetOffice)?,
            hardwood_floor: load_std(MaterialKey::HardwoodFloor)?,
            porcelain_white: load_std(MaterialKey::PorcelainWhite)?,
            counter_granite: load_std(MaterialKey::CounterGranite)?,
            fabric_upholstery: load_std(MaterialKey::FabricUpholstery)?,
            bedding_blue: load_std(MaterialKey::BeddingBlue)?,
            bedding_warm: load_std(MaterialKey::BeddingWarm)?,
            cardboard_box: load_std(MaterialKey::CardboardBox)?,
            screen_dark: load_std(MaterialKey::ScreenDark)?,
            brass_trim: load_std(MaterialKey::BrassTrim)?,
            chalkboard_slate: load_std(MaterialKey::ChalkboardSlate)?,
            wainscot_wood: load_std(MaterialKey::WainscotWood)?,
            mirror_chrome: load_std(MaterialKey::MirrorChrome)?,
            marble_tile: load_std(MaterialKey::MarbleTile)?,
            rug_pattern: load_std(MaterialKey::RugPattern)?,
            warm_lamp_glow: load_std(MaterialKey::WarmLampGlow)?,
            cave_rock_dark: load_std(MaterialKey::CaveRockDark)?,
            cave_rock_moss: load_std(MaterialKey::CaveRockMoss)?,
            crystal_amethyst: load_std(MaterialKey::CrystalAmethyst)?,
            glow_mushroom_cyan: load_std(MaterialKey::GlowMushroomCyan)?,
            glow_mushroom_amber: load_std(MaterialKey::GlowMushroomAmber)?,
            ancient_relic_gold: load_std(MaterialKey::AncientRelicGold)?,
            rust_iron: load_std(MaterialKey::RustIron)?,
            cracked_porcelain: load_std(MaterialKey::CrackedPorcelain)?,
            frosted_glass: load_std(MaterialKey::FrostedGlass)?,
            flamingo_pink: load_std(MaterialKey::FlamingoPink)?,
            story_print_atlas: load_std(MaterialKey::StoryPrintAtlas)?,
        })
    }

    fn build_palette(map: &IslandMap) -> Result<Self, String> {
        let (terrain, biome_weights_a, biome_weights_b) = make_terrain_mat(map)?;

        let sky_shader = load_resource::<Shader>("res://shaders/sky.gdshader")?;
        let mut sky_shader_mat = ShaderMaterial::new_gd();
        sky_shader_mat.set_shader(&sky_shader);

        let foliage_shader = load_resource::<Shader>("res://shaders/foliage.gdshader")?;
        let mut foliage_shader_mat = ShaderMaterial::new_gd();
        foliage_shader_mat.set_shader(&foliage_shader);

        let grass_shader = load_resource::<Shader>("res://shaders/grass.gdshader")?;
        let mut grass_shader_mat = ShaderMaterial::new_gd();
        grass_shader_mat.set_shader(&grass_shader);
        grass_shader_mat.set_shader_parameter(
            "world_half_size",
            &Vector2::new(WORLD_HALF_W, WORLD_HALF_D).to_variant(),
        );
        grass_shader_mat.set_shader_parameter("biome_weights_a", &biome_weights_a.to_variant());
        grass_shader_mat.set_shader_parameter("biome_weights_b", &biome_weights_b.to_variant());

        let water_shader = load_resource::<Shader>("res://shaders/water.gdshader")?;
        let mut water_ocean = make_water_mat(
            &water_shader,
            Color::from_rgba(0.08, 0.72, 0.76, 0.82),
            Color::from_rgba(0.02, 0.34, 0.56, 0.94),
            0.036,
            0.18,
            0.78,
            0.0,
            Vector2::new(0.0, 1.0),
        );
        water_ocean.set_shader_parameter("absorption_depth", &6.4_f32.to_variant());
        water_ocean.set_shader_parameter("foam_distance", &1.45_f32.to_variant());
        water_ocean.set_shader_parameter("specular_intensity", &0.78_f32.to_variant());
        let mut water_river = make_water_mat(
            &water_shader,
            Color::from_rgba(0.12, 0.78, 0.82, 0.84),
            Color::from_rgba(0.04, 0.44, 0.64, 0.92),
            0.12,
            0.045,
            1.28,
            1.25,
            Vector2::new(0.0, 1.0),
        );
        water_river.set_shader_parameter("absorption_depth", &3.8_f32.to_variant());
        water_river.set_shader_parameter("foam_distance", &0.95_f32.to_variant());
        water_river.set_shader_parameter("specular_intensity", &0.72_f32.to_variant());
        let water_waterfall = make_waterfall_mat()?;
        let mut water_pool = make_water_mat(
            &water_shader,
            Color::from_rgba(0.12, 0.84, 0.84, 0.80),
            Color::from_rgba(0.03, 0.52, 0.72, 0.90),
            0.24,
            0.025,
            1.05,
            0.0,
            Vector2::new(0.0, 1.0),
        );
        water_pool.set_shader_parameter("absorption_depth", &4.2_f32.to_variant());

        let mut glass_cyan = make_transparent(0.16, 0.34, 0.50, 0.34, 0.04, 0.18);
        glass_cyan.set_specular(0.92);
        apply_clearcoat(&mut glass_cyan, 1.0, 0.03);
        let mut glass_dome = make_transparent(0.14, 0.32, 0.48, 0.42, 0.04, 0.20);
        glass_dome.set_cull_mode(CullMode::DISABLED);
        glass_dome.set_specular(0.92);
        apply_clearcoat(&mut glass_dome, 1.0, 0.03);

        let mut hoard_glow = make_transparent(1.0, 0.84, 0.24, 0.88, 1.0, 0.0);
        hoard_glow.set_shading_mode(ShadingMode::UNSHADED);

        let mut crystal_cyan = make_solid(0.26, 0.92, 0.98, 0.14, 0.10);
        crystal_cyan.set_feature(Feature::EMISSION, true);
        crystal_cyan.set_emission(Color::from_rgb(0.20, 0.82, 0.98));
        crystal_cyan.set_emission_energy_multiplier(1.6);

        let mut lamp_glow = make_solid(1.0, 0.96, 0.78, 1.0, 0.0);
        lamp_glow.set_shading_mode(ShadingMode::UNSHADED);

        let mut particle_unshaded = make_transparent(1.0, 1.0, 1.0, 1.0, 1.0, 0.0);
        particle_unshaded.set_shading_mode(ShadingMode::UNSHADED);
        particle_unshaded.set_flag(Flags::ALBEDO_FROM_VERTEX_COLOR, true);

        let sz = PBR_TEX_SIZE_PX;
        let clay_micro_tex = save_pbr_texture_set(&gen_matte_clay_micro_pbr(sz), "matte_clay_micro")?;
        let mut vertex_color_lit = make_triplanar_from_baked(
            &clay_micro_tex,
            Color::WHITE,
            1.0,
            0.0,
            0.46,
            0.68,
            2.5,
        );
        vertex_color_lit.set_flag(Flags::ALBEDO_FROM_VERTEX_COLOR, true);
        // Mesh builders author vertex colors in sRGB; convert to linear in Godot so matte-clay
        // props, streetlamps, mailboxes, planters, and buildings stay rich instead of washed out.
        vertex_color_lit.set_flag(Flags::SRGB_VERTEX_COLOR, true);
        vertex_color_lit.set_specular(0.18);

        // Translucent vertex-colored building glass (curved curtain walls, ribbons, cupola domes).
        let mut vertex_color_glass = make_transparent(1.0, 1.0, 1.0, 1.0, 0.04, 0.18);
        vertex_color_glass.set_flag(Flags::ALBEDO_FROM_VERTEX_COLOR, true);
        vertex_color_glass.set_flag(Flags::SRGB_VERTEX_COLOR, true);
        vertex_color_glass.set_cull_mode(CullMode::DISABLED);
        vertex_color_glass.set_specular(0.92);
        apply_clearcoat(&mut vertex_color_glass, 1.0, 0.03);

        let mut cup_red = make_solid(0.80, 0.13, 0.12, 0.42, 0.02);
        cup_red.set_specular(0.36);
        apply_clearcoat(&mut cup_red, 0.24, 0.24);

        let mut space_glass = make_transparent(0.24, 0.48, 0.68, 0.34, 0.04, 0.18);
        space_glass.set_specular(0.92);
        apply_clearcoat(&mut space_glass, 1.0, 0.03);

        let plaster_tex = save_pbr_texture_set(&gen_plaster_stucco_pbr(sz), "plaster_stucco")?;
        let shingles_tex = save_pbr_texture_set(&gen_roof_shingles_pbr(sz), "roof_shingles")?;
        let stone_tex = save_pbr_texture_set(&gen_dressed_stone_pbr(sz), "dressed_stone")?;
        let marble_tex = save_pbr_texture_set(&gen_marble_vein_pbr(sz), "marble_vein")?;
        let bark_tex = save_pbr_texture_set(&gen_tree_bark_pbr(sz), "tree_bark")?;
        let metal_tex = save_pbr_texture_set(&gen_painted_metal_pbr(sz), "painted_metal")?;
        // Industrial galvanized mint-steel duct material: PBR brushed/painted metal texture with
        // cool mint-teal tint, subtle clearcoat, and restrained glow so ducts stay clearly
        // readable as playable crawl vents without looking like untextured neon cyan blocks.
        let mut vent_metal = make_pbr_from_baked(
            &metal_tex,
            Color::from_rgb(0.46, 0.68, 0.72),
            0.38,
            0.68,
            0.30,
            2.5,
        );
        vent_metal.set_specular(0.62);
        apply_clearcoat(&mut vent_metal, 0.32, 0.24);
        vent_metal.set_feature(Feature::EMISSION, true);
        vent_metal.set_emission(Color::from_rgb(0.12, 0.36, 0.40));
        vent_metal.set_emission_energy_multiplier(0.14);
        let upholstery_tex = save_pbr_texture_set(
            &gen_woven_fabric_pbr(sz, 32.0, 0.88, 2371),
            "upholstery_weave",
        )?;
        let linen_tex = save_pbr_texture_set(
            &gen_woven_fabric_pbr(sz, 48.0, 0.86, 2389),
            "linen_weave",
        )?;

        let mut screen_dark = make_pbr_textured(
            &gen_screen_dark_pbr(sz),
            1.0,
            0.18,
            0.06,
            1.0,
            "screen_dark",
        )?;
        screen_dark.set_specular(0.90);
        apply_clearcoat(&mut screen_dark, 0.95, 0.04);

        let mut mirror_chrome = make_pbr_textured(
            &gen_mirror_chrome_pbr(sz),
            1.0,
            0.96,
            0.05,
            1.5,
            "mirror_chrome",
        )?;
        mirror_chrome.set_specular(0.96);

        let mut skyscraper_glass = make_pbr_textured(
            &gen_skyscraper_windows_pbr(sz),
            1.0,
            1.0,
            0.46,
            2.0,
            "skyscraper_glass",
        )?;
        let sky_met_bytes = gen_skyscraper_windows_metallic(sz);
        let sky_met_tex = create_and_save_texture(
            &sky_met_bytes,
            sz,
            sz,
            ImageFormat::RGBA8,
            true,
            "skyscraper_glass_met",
            &format!("{TEXTURES_DIR_RES}/skyscraper_glass_met.res"),
        )?;
        skyscraper_glass.set_texture(TextureParam::METALLIC, &sky_met_tex);
        skyscraper_glass.set_specular(0.94);
        apply_clearcoat(&mut skyscraper_glass, 0.90, 0.035);

        let mut marble = make_pbr_from_baked(&marble_tex, Color::from_rgb(0.84, 0.80, 0.74), 1.0, 0.02, 0.30, 2.0);
        marble.set_specular(0.52);
        apply_clearcoat(&mut marble, 0.25, 0.22);
        let mut marble_dark = make_pbr_from_baked(&marble_tex, Color::from_rgb(0.68, 0.64, 0.59), 1.0, 0.02, 0.32, 2.0);
        marble_dark.set_specular(0.52);
        apply_clearcoat(&mut marble_dark, 0.25, 0.22);
        let mut museum_floor = make_pbr_textured(&gen_checker_marble_pbr(sz), 1.0, 0.03, 0.38, 3.0, "museum_floor")?;
        museum_floor.set_specular(0.64);
        apply_clearcoat(&mut museum_floor, 0.50, 0.12);

        let mut roof_slate = make_pbr_from_baked(&shingles_tex, Color::from_rgb(0.30, 0.35, 0.43), 1.0, 0.0, 0.66, 2.2);
        roof_slate.set_specular(0.18);
        let mut roof_red = make_pbr_from_baked(&shingles_tex, Color::from_rgb(0.66, 0.27, 0.18), 1.0, 0.0, 0.72, 2.0);
        roof_red.set_specular(0.14);

        let mut brick = make_triplanar_textured(&gen_brick_pbr(sz), 1.0, 0.0, 0.78, 0.62, 4.0, "brick")?;
        brick.set_specular(0.18);
        let mut asphalt = make_triplanar_textured(&gen_asphalt_pbr(sz), 1.0, 0.0, 0.52, 0.36, 2.5, "asphalt")?;
        asphalt.set_specular(0.30);
        let mut cobble = make_triplanar_textured(&gen_cobble_pbr(sz), 1.0, 0.0, 0.68, 0.30, 4.0, "cobble")?;
        cobble.set_specular(0.22);
        let mut sidewalk = make_triplanar_textured(&gen_sidewalk_pbr(sz), 1.0, 0.0, 0.58, 0.42, 4.0, "sidewalk")?;
        sidewalk.set_specular(0.20);
        let mut seawall_granite = make_triplanar_textured(
            &gen_granite_seawall_pbr(sz),
            1.0,
            0.0,
            0.68,
            0.32,
            4.0,
            "seawall_granite",
        )?;
        seawall_granite.set_specular(0.22);

        let mut ceramic_tile = make_pbr_textured(
            &gen_ceramic_tile_pbr(sz, [0.68, 0.65, 0.60], [0.44, 0.42, 0.38], 4.0, 0.16, 2053),
            1.0,
            0.02,
            0.56,
            1.6,
            "ceramic_tile",
        )?;
        ceramic_tile.set_specular(0.62);
        apply_clearcoat(&mut ceramic_tile, 0.45, 0.12);
        let mut bathroom_tile = make_pbr_textured(
            &gen_ceramic_tile_pbr(sz, [0.56, 0.69, 0.72], [0.39, 0.50, 0.53], 8.0, 0.14, 2081),
            1.0,
            0.02,
            0.52,
            1.5,
            "bathroom_tile",
        )?;
        bathroom_tile.set_specular(0.62);
        apply_clearcoat(&mut bathroom_tile, 0.45, 0.12);
        let mut hardwood_floor = make_pbr_textured(
            &gen_hardwood_floor_pbr(sz),
            1.0,
            0.02,
            0.46,
            1.6,
            "hardwood_floor",
        )?;
        hardwood_floor.set_specular(0.52);
        apply_clearcoat(&mut hardwood_floor, 0.28, 0.24);
        let mut porcelain_white = make_pbr_textured(
            &gen_porcelain_pbr(sz),
            1.0,
            0.04,
            0.22,
            1.5,
            "porcelain_white",
        )?;
        porcelain_white.set_specular(0.72);
        apply_clearcoat(&mut porcelain_white, 0.75, 0.08);
        let mut counter_granite = make_pbr_textured(
            &gen_granite_counter_pbr(sz),
            1.0,
            0.06,
            0.36,
            2.5,
            "counter_granite",
        )?;
        counter_granite.set_specular(0.68);
        apply_clearcoat(&mut counter_granite, 0.55, 0.10);
        let mut wainscot_wood = make_pbr_textured(
            &gen_wainscot_wood_pbr(sz),
            1.0,
            0.02,
            0.44,
            1.5,
            "wainscot_wood",
        )?;
        wainscot_wood.set_specular(0.46);
        apply_clearcoat(&mut wainscot_wood, 0.20, 0.28);
        let mut marble_tile = make_pbr_textured(
            &gen_marble_tile_pbr(sz),
            1.0,
            0.04,
            0.42,
            1.0,
            "marble_tile",
        )?;
        marble_tile.set_specular(0.68);
        apply_clearcoat(&mut marble_tile, 0.55, 0.10);

        let mut apple_red = make_solid(0.86, 0.16, 0.14, 0.20, 0.0);
        apply_clearcoat(&mut apple_red, 0.65, 0.09);
        let mut hard_hat_yellow = make_solid(0.95, 0.74, 0.08, 0.22, 0.05);
        apply_clearcoat(&mut hard_hat_yellow, 0.55, 0.12);
        let mut skate_yellow = make_solid(0.92, 0.74, 0.14, 0.30, 0.04);
        skate_yellow.set_specular(0.50);
        apply_clearcoat(&mut skate_yellow, 0.38, 0.18);
        let mut jetpack_red = make_solid(0.86, 0.13, 0.16, 0.22, 0.30);
        apply_clearcoat(&mut jetpack_red, 0.55, 0.10);

        let mut foliage_pine = make_solid(0.20, 0.44, 0.25, 0.88, 0.0);
        foliage_pine.set_specular(0.16);
        let mut foliage_apple = make_solid(0.29, 0.56, 0.19, 0.86, 0.0);
        foliage_apple.set_specular(0.16);
        let mut foliage_meadow = make_solid(0.36, 0.61, 0.21, 0.88, 0.0);
        foliage_meadow.set_specular(0.16);

        let mut warm_lamp_glow = make_pbr_textured(
            &gen_warm_lamp_glow_pbr(sz),
            1.0,
            0.0,
            0.20,
            2.0,
            "warm_lamp_glow",
        )?;
        warm_lamp_glow.set_feature(Feature::EMISSION, true);
        warm_lamp_glow.set_emission(Color::from_rgb(1.0, 0.84, 0.56));
        warm_lamp_glow.set_emission_energy_multiplier(1.35);

        let cliff_rock_tex = save_pbr_texture_set(&gen_cliff_rock_pbr(sz), "cliff_rock")?;
        let cave_rock_dark = make_triplanar_from_baked(
            &cliff_rock_tex,
            Color::from_rgb(0.28, 0.27, 0.31),
            0.96,
            0.02,
            0.56,
            0.28,
            3.0,
        );
        let cave_rock_moss = make_triplanar_from_baked(
            &cliff_rock_tex,
            Color::from_rgb(0.32, 0.42, 0.33),
            0.88,
            0.0,
            0.48,
            0.26,
            3.0,
        );

        let mut crystal_amethyst = make_solid(0.66, 0.32, 0.96, 0.14, 0.12);
        crystal_amethyst.set_feature(Feature::EMISSION, true);
        crystal_amethyst.set_emission(Color::from_rgb(0.58, 0.22, 0.98));
        crystal_amethyst.set_emission_energy_multiplier(1.8);

        let mut glow_mushroom_cyan = make_solid(0.22, 0.92, 0.84, 0.38, 0.0);
        glow_mushroom_cyan.set_feature(Feature::EMISSION, true);
        glow_mushroom_cyan.set_emission(Color::from_rgb(0.14, 0.88, 0.82));
        glow_mushroom_cyan.set_emission_energy_multiplier(1.5);

        let mut glow_mushroom_amber = make_solid(0.98, 0.68, 0.20, 0.42, 0.0);
        glow_mushroom_amber.set_feature(Feature::EMISSION, true);
        glow_mushroom_amber.set_emission(Color::from_rgb(0.96, 0.56, 0.12));
        glow_mushroom_amber.set_emission_energy_multiplier(1.45);

        let mut ancient_relic_gold = make_solid(1.0, 0.84, 0.26, 0.18, 0.90);
        ancient_relic_gold.set_feature(Feature::EMISSION, true);
        ancient_relic_gold.set_emission(Color::from_rgb(1.0, 0.72, 0.16));
        ancient_relic_gold.set_emission_energy_multiplier(1.9);

        let mut rust_iron = make_pbr_from_baked(
            &metal_tex,
            Color::from_rgb(0.50, 0.25, 0.14),
            0.92,
            0.42,
            0.46,
            2.0,
        );
        rust_iron.set_specular(0.28);

        let mut cracked_porcelain = make_pbr_from_baked(
            &plaster_tex,
            Color::from_rgb(0.92, 0.89, 0.83),
            0.34,
            0.0,
            0.22,
            2.0,
        );
        cracked_porcelain.set_specular(0.68);
        apply_clearcoat(&mut cracked_porcelain, 0.58, 0.14);

        let mut frosted_glass = make_transparent(0.82, 0.90, 0.94, 0.62, 0.48, 0.04);
        frosted_glass.set_cull_mode(CullMode::DISABLED);
        frosted_glass.set_specular(0.72);
        apply_clearcoat(&mut frosted_glass, 0.42, 0.24);

        let mut flamingo_pink = make_solid(0.98, 0.36, 0.62, 0.28, 0.0);
        flamingo_pink.set_specular(0.56);
        apply_clearcoat(&mut flamingo_pink, 0.45, 0.16);

        let mut story_print_atlas = make_solid(0.97, 0.95, 0.92, 0.72, 0.0);
        story_print_atlas.set_texture_filter(TextureFilter::LINEAR_WITH_MIPMAPS_ANISOTROPIC);
        let story_atlas_png = "res://assets/world/textures/story_print_atlas.png";
        let story_atlas_tex = load_story_print_atlas_texture(story_atlas_png)?;
        story_print_atlas.set_texture(TextureParam::ALBEDO, &story_atlas_tex);

        let mut lighthouse_stripe = make_pbr_textured(
            &gen_stripes_pbr(sz, [0.78, 0.28, 0.22], [0.86, 0.83, 0.77], 4, true, false),
            1.0,
            0.0,
            0.28,
            1.0,
            "lighthouse_stripe",
        )?;
        lighthouse_stripe.set_specular(0.18);
        // Godot CylinderMesh maps side-wall V to 0..0.5 (caps occupy 0.5..1.0), so double V to show all 4 bands.
        lighthouse_stripe.set_uv1_scale(Vector3::new(1.0, 2.0, 1.0));

        let mut carnival_stripe = make_pbr_textured(
            &gen_stripes_pbr(sz, [0.64, 0.22, 0.16], [0.76, 0.69, 0.56], 8, false, true),
            1.0,
            0.0,
            0.44,
            1.0,
            "carnival_stripe",
        )?;
        carnival_stripe.set_specular(0.12);

        let mut carpet_beige = make_pbr_textured(
            &gen_carpet_pbr(sz, [0.64, 0.57, 0.47], false, 0.93, 2089),
            1.0,
            0.0,
            0.60,
            3.0,
            "carpet_beige",
        )?;
        carpet_beige.set_specular(0.12);
        let mut carpet_office = make_pbr_textured(
            &gen_carpet_pbr(sz, [0.26, 0.33, 0.42], true, 0.93, 2099),
            1.0,
            0.0,
            0.56,
            2.5,
            "carpet_office",
        )?;
        carpet_office.set_specular(0.14);

        Ok(Self {
            terrain,
            sky_shader_mat,
            foliage_shader_mat,
            grass_shader_mat,
            water_ocean,
            water_river,
            water_waterfall,
            water_pool,
            marble,
            marble_dark,
            museum_floor,
            stone: make_triplanar_from_baked(&stone_tex, Color::from_rgb(0.67, 0.64, 0.59), 1.0, 0.0, 0.60, 0.28, 3.5),
            stone_dark: make_triplanar_from_baked(&stone_tex, Color::from_rgb(0.39, 0.38, 0.37), 1.0, 0.0, 0.60, 0.28, 3.5),
            brick,
            red_barn: make_pbr_textured(
                &gen_wood_planks_pbr(sz, [0.64, 0.21, 0.16], [0.36, 0.11, 0.08], false, 201),
                1.0,
                0.0,
                0.52,
                2.0,
                "red_barn",
            )?,
            wood_plank: make_pbr_textured(
                &gen_wood_planks_pbr(sz, [0.56, 0.37, 0.21], [0.34, 0.21, 0.12], true, 211),
                1.0,
                0.0,
                0.48,
                2.0,
                "wood_plank",
            )?,
            wood_dark: make_pbr_textured(
                &gen_wood_planks_pbr(sz, [0.32, 0.19, 0.11], [0.18, 0.10, 0.06], true, 223),
                1.0,
                0.0,
                0.50,
                2.0,
                "wood_dark",
            )?,
            wood_log: make_pbr_from_baked(&bark_tex, Color::from_rgb(0.45, 0.29, 0.17), 1.0, 0.0, 0.62, 2.0),
            gold: make_solid(0.97, 0.80, 0.26, 0.20, 0.90),
            velvet_red: make_solid(0.76, 0.18, 0.20, 0.88, 0.0),
            steel: make_pbr_from_baked(&metal_tex, Color::from_rgb(0.56, 0.57, 0.59), 0.52, 0.62, 0.24, 2.0),
            steel_dark: make_pbr_from_baked(&metal_tex, Color::from_rgb(0.22, 0.21, 0.21), 0.72, 0.36, 0.24, 2.0),
            asphalt,
            glass_cyan,
            glass_dome,
            roof_slate,
            roof_red,
            foliage_pine,
            foliage_apple,
            foliage_meadow,
            trunk_brown: make_pbr_from_baked(&bark_tex, Color::from_rgb(0.40, 0.25, 0.15), 1.0, 0.0, 0.52, 2.0),
            apple_red,
            hay_gold: make_pbr_textured(&gen_hay_straw_pbr(sz), 1.0, 0.0, 0.44, 2.0, "hay_gold")?,
            cream_wall: make_triplanar_from_baked(&plaster_tex, Color::from_rgb(0.87, 0.79, 0.65), 1.0, 0.0, 0.42, 0.24, 2.0),
            pastel_blue: make_triplanar_from_baked(&plaster_tex, Color::from_rgb(0.45, 0.64, 0.80), 1.0, 0.0, 0.42, 0.24, 2.0),
            pastel_yellow: make_triplanar_from_baked(&plaster_tex, Color::from_rgb(0.88, 0.75, 0.42), 1.0, 0.0, 0.42, 0.24, 2.0),
            pastel_coral: make_triplanar_from_baked(&plaster_tex, Color::from_rgb(0.79, 0.44, 0.35), 1.0, 0.0, 0.42, 0.24, 2.0),
            pastel_mint: make_triplanar_from_baked(&plaster_tex, Color::from_rgb(0.43, 0.71, 0.59), 1.0, 0.0, 0.42, 0.24, 2.0),
            skyscraper_glass,
            bridge_red: make_pbr_from_baked(&metal_tex, Color::from_rgb(0.68, 0.24, 0.17), 0.78, 0.14, 0.26, 2.0),
            lighthouse_stripe,
            vent_metal,
            hoard_glow,
            crystal_cyan,
            carnival_stripe,
            rail_tie: make_pbr_from_baked(&bark_tex, Color::from_rgb(0.32, 0.20, 0.12), 1.0, 0.0, 0.52, 2.0),
            lamp_glow,
            trampoline_blue: make_solid(0.14, 0.56, 0.88, 0.36, 0.05),
            particle_unshaded,
            fur_brown: make_solid(0.49, 0.31, 0.19, 0.85, 0.0),
            fur_cream: make_solid(0.84, 0.78, 0.67, 0.86, 0.0),
            fur_dark: make_solid(0.24, 0.13, 0.08, 0.85, 0.0),
            pink_nose: make_solid(0.94, 0.56, 0.62, 0.45, 0.0),
            eye_black: make_solid(0.06, 0.06, 0.08, 0.08, 0.0),
            eye_white: make_solid(0.86, 0.86, 0.88, 0.18, 0.0),
            cup_red,
            cup_white: make_solid(0.82, 0.81, 0.78, 0.52, 0.0),
            skate_yellow,
            skate_wheel: make_solid(0.92, 0.42, 0.14, 0.45, 0.10),
            hard_hat_yellow,
            space_glass,
            collar_silver: make_solid(0.92, 0.94, 0.96, 0.26, 0.72),
            jetpack_red,
            captain_navy: make_solid(0.10, 0.16, 0.34, 0.40, 0.10),
            skin: make_solid(0.94, 0.76, 0.62, 0.65, 0.0),
            guard_blue: make_solid(0.22, 0.44, 0.78, 0.75, 0.0),
            guard_pants: make_solid(0.14, 0.20, 0.34, 0.80, 0.0),
            guard_cap: make_solid(0.12, 0.22, 0.46, 0.65, 0.0),
            farmer_red: make_solid(0.84, 0.26, 0.22, 0.75, 0.0),
            farmer_overalls: make_solid(0.20, 0.42, 0.74, 0.80, 0.0),
            straw_hat: make_solid(0.92, 0.78, 0.34, 0.65, 0.0),
            mustache_dark: make_solid(0.22, 0.14, 0.09, 0.90, 0.0),
            musician_purple: make_solid(0.54, 0.28, 0.78, 0.75, 0.0),
            musician_pants: make_solid(0.16, 0.16, 0.20, 0.80, 0.0),
            shopper_pink: make_solid(0.96, 0.54, 0.62, 0.75, 0.0),
            shopper_teal: make_solid(0.24, 0.56, 0.48, 0.80, 0.0),
            patron_blue: make_solid(0.38, 0.68, 0.90, 0.75, 0.0),
            patron_pants: make_solid(0.34, 0.36, 0.42, 0.80, 0.0),
            tourist_yellow: make_solid(0.98, 0.76, 0.26, 0.75, 0.0),
            tourist_pants: make_solid(0.22, 0.46, 0.66, 0.80, 0.0),
            chicken_white: make_solid(0.86, 0.84, 0.80, 0.74, 0.0),
            chicken_comb: make_solid(0.92, 0.16, 0.16, 0.55, 0.0),
            chicken_beak: make_solid(0.98, 0.56, 0.12, 0.45, 0.0),
            cliff_rock: make_triplanar_from_baked(&cliff_rock_tex, Color::WHITE, 1.0, 0.0, 0.74, 0.26, 2.5),
            bark: make_pbr_from_baked(&bark_tex, Color::from_rgb(0.37, 0.23, 0.14), 1.0, 0.0, 0.62, 2.0),
            cobble,
            sidewalk,
            vertex_color_lit,
            vertex_color_glass,
            road_stripe_yellow: make_solid(0.92, 0.74, 0.20, 0.84, 0.0),
            road_edge_white: make_solid(0.80, 0.78, 0.72, 0.86, 0.0),
            highway_orange: make_triplanar_from_baked(
                &plaster_tex,
                Color::from_rgb(0.72, 0.43, 0.28),
                1.0,
                0.0,
                0.24,
                0.30,
                3.0,
            ),
            rail_ballast: make_triplanar_textured(
                &gen_aggregate_pbr(sz, [0.56, 0.49, 0.40], 0.22, 14, 0.90, 317),
                1.0,
                0.0,
                0.72,
                0.60,
                3.0,
                "rail_ballast",
            )?,
            seawall_granite,
            gravel_trail: make_triplanar_textured(
                &gen_aggregate_pbr(sz, [0.60, 0.49, 0.36], 0.16, 16, 0.90, 337),
                1.0,
                0.0,
                0.52,
                0.52,
                3.0,
                "gravel_trail",
            )?,
            drywall_white: make_pbr_textured(
                &gen_drywall_pbr(sz),
                1.0,
                0.0,
                0.28,
                2.0,
                "drywall_white",
            )?,
            ceramic_tile,
            bathroom_tile,
            carpet_beige,
            carpet_office,
            hardwood_floor,
            porcelain_white,
            counter_granite,
            fabric_upholstery: make_pbr_from_baked(
                &upholstery_tex,
                Color::from_rgb(0.64, 0.51, 0.42),
                1.0,
                0.0,
                0.50,
                3.0,
            ),
            bedding_blue: make_pbr_from_baked(
                &linen_tex,
                Color::from_rgb(0.41, 0.58, 0.76),
                1.0,
                0.0,
                0.44,
                3.0,
            ),
            bedding_warm: make_pbr_from_baked(
                &linen_tex,
                Color::from_rgb(0.79, 0.50, 0.31),
                1.0,
                0.0,
                0.44,
                3.0,
            ),
            cardboard_box: make_pbr_textured(
                &gen_cardboard_pbr(sz),
                1.0,
                0.0,
                0.48,
                1.5,
                "cardboard_box",
            )?,
            screen_dark,
            brass_trim: make_pbr_textured(
                &gen_brushed_brass_pbr(sz),
                1.0,
                0.90,
                0.28,
                2.0,
                "brass_trim",
            )?,
            chalkboard_slate: make_pbr_textured(
                &gen_chalkboard_slate_pbr(sz),
                1.0,
                0.0,
                0.30,
                1.5,
                "chalkboard_slate",
            )?,
            wainscot_wood,
            mirror_chrome,
            marble_tile,
            rug_pattern: make_pbr_textured(
                &gen_rug_pattern_pbr(sz),
                1.0,
                0.0,
                0.52,
                1.0,
                "rug_pattern",
            )?,
            warm_lamp_glow,
            cave_rock_dark,
            cave_rock_moss,
            crystal_amethyst,
            glow_mushroom_cyan,
            glow_mushroom_amber,
            ancient_relic_gold,
            rust_iron,
            cracked_porcelain,
            frosted_glass,
            flamingo_pink,
            story_print_atlas,
        })
    }

    /// Borrow a canonical `StandardMaterial3D` by `MaterialKey`.
    pub fn material(&self, key: MaterialKey) -> &Gd<StandardMaterial3D> {
        match key {
            MaterialKey::Marble => &self.marble,
            MaterialKey::MarbleDark => &self.marble_dark,
            MaterialKey::MuseumFloor => &self.museum_floor,
            MaterialKey::Stone => &self.stone,
            MaterialKey::StoneDark => &self.stone_dark,
            MaterialKey::Brick => &self.brick,
            MaterialKey::RedBarn => &self.red_barn,
            MaterialKey::WoodPlank => &self.wood_plank,
            MaterialKey::WoodDark => &self.wood_dark,
            MaterialKey::WoodLog => &self.wood_log,
            MaterialKey::Gold => &self.gold,
            MaterialKey::VelvetRed => &self.velvet_red,
            MaterialKey::Steel => &self.steel,
            MaterialKey::SteelDark => &self.steel_dark,
            MaterialKey::Asphalt => &self.asphalt,
            MaterialKey::GlassCyan => &self.glass_cyan,
            MaterialKey::GlassDome => &self.glass_dome,
            MaterialKey::RoofSlate => &self.roof_slate,
            MaterialKey::RoofRed => &self.roof_red,
            MaterialKey::FoliagePine => &self.foliage_pine,
            MaterialKey::FoliageApple => &self.foliage_apple,
            MaterialKey::FoliageMeadow => &self.foliage_meadow,
            MaterialKey::TrunkBrown => &self.trunk_brown,
            MaterialKey::AppleRed => &self.apple_red,
            MaterialKey::HayGold => &self.hay_gold,
            MaterialKey::CreamWall => &self.cream_wall,
            MaterialKey::PastelBlue => &self.pastel_blue,
            MaterialKey::PastelYellow => &self.pastel_yellow,
            MaterialKey::PastelCoral => &self.pastel_coral,
            MaterialKey::PastelMint => &self.pastel_mint,
            MaterialKey::SkyscraperGlass => &self.skyscraper_glass,
            MaterialKey::BridgeRed => &self.bridge_red,
            MaterialKey::LighthouseStripe => &self.lighthouse_stripe,
            MaterialKey::VentMetal => &self.vent_metal,
            MaterialKey::HoardGlow => &self.hoard_glow,
            MaterialKey::CrystalCyan => &self.crystal_cyan,
            MaterialKey::CarnivalStripe => &self.carnival_stripe,
            MaterialKey::RailTie => &self.rail_tie,
            MaterialKey::LampGlow => &self.lamp_glow,
            MaterialKey::TrampolineBlue => &self.trampoline_blue,
            MaterialKey::ParticleUnshaded => &self.particle_unshaded,
            MaterialKey::FurBrown => &self.fur_brown,
            MaterialKey::FurCream => &self.fur_cream,
            MaterialKey::FurDark => &self.fur_dark,
            MaterialKey::PinkNose => &self.pink_nose,
            MaterialKey::EyeBlack => &self.eye_black,
            MaterialKey::EyeWhite => &self.eye_white,
            MaterialKey::CupRed => &self.cup_red,
            MaterialKey::CupWhite => &self.cup_white,
            MaterialKey::SkateYellow => &self.skate_yellow,
            MaterialKey::SkateWheel => &self.skate_wheel,
            MaterialKey::HardHatYellow => &self.hard_hat_yellow,
            MaterialKey::SpaceGlass => &self.space_glass,
            MaterialKey::CollarSilver => &self.collar_silver,
            MaterialKey::JetpackRed => &self.jetpack_red,
            MaterialKey::CaptainNavy => &self.captain_navy,
            MaterialKey::Skin => &self.skin,
            MaterialKey::GuardBlue => &self.guard_blue,
            MaterialKey::GuardPants => &self.guard_pants,
            MaterialKey::GuardCap => &self.guard_cap,
            MaterialKey::FarmerRed => &self.farmer_red,
            MaterialKey::FarmerOveralls => &self.farmer_overalls,
            MaterialKey::StrawHat => &self.straw_hat,
            MaterialKey::MustacheDark => &self.mustache_dark,
            MaterialKey::MusicianPurple => &self.musician_purple,
            MaterialKey::MusicianPants => &self.musician_pants,
            MaterialKey::ShopperPink => &self.shopper_pink,
            MaterialKey::ShopperTeal => &self.shopper_teal,
            MaterialKey::PatronBlue => &self.patron_blue,
            MaterialKey::PatronPants => &self.patron_pants,
            MaterialKey::TouristYellow => &self.tourist_yellow,
            MaterialKey::TouristPants => &self.tourist_pants,
            MaterialKey::ChickenWhite => &self.chicken_white,
            MaterialKey::ChickenComb => &self.chicken_comb,
            MaterialKey::ChickenBeak => &self.chicken_beak,
            MaterialKey::CliffRock => &self.cliff_rock,
            MaterialKey::Bark => &self.bark,
            MaterialKey::Cobble => &self.cobble,
            MaterialKey::Sidewalk => &self.sidewalk,
            MaterialKey::VertexColorLit => &self.vertex_color_lit,
            MaterialKey::VertexColorGlass => &self.vertex_color_glass,
            MaterialKey::RoadStripeYellow => &self.road_stripe_yellow,
            MaterialKey::RoadEdgeWhite => &self.road_edge_white,
            MaterialKey::HighwayOrange => &self.highway_orange,
            MaterialKey::RailBallast => &self.rail_ballast,
            MaterialKey::SeawallGranite => &self.seawall_granite,
            MaterialKey::GravelTrail => &self.gravel_trail,
            MaterialKey::DrywallWhite => &self.drywall_white,
            MaterialKey::CeramicTile => &self.ceramic_tile,
            MaterialKey::BathroomTile => &self.bathroom_tile,
            MaterialKey::CarpetBeige => &self.carpet_beige,
            MaterialKey::CarpetOffice => &self.carpet_office,
            MaterialKey::HardwoodFloor => &self.hardwood_floor,
            MaterialKey::PorcelainWhite => &self.porcelain_white,
            MaterialKey::CounterGranite => &self.counter_granite,
            MaterialKey::FabricUpholstery => &self.fabric_upholstery,
            MaterialKey::BeddingBlue => &self.bedding_blue,
            MaterialKey::BeddingWarm => &self.bedding_warm,
            MaterialKey::CardboardBox => &self.cardboard_box,
            MaterialKey::ScreenDark => &self.screen_dark,
            MaterialKey::BrassTrim => &self.brass_trim,
            MaterialKey::ChalkboardSlate => &self.chalkboard_slate,
            MaterialKey::WainscotWood => &self.wainscot_wood,
            MaterialKey::MirrorChrome => &self.mirror_chrome,
            MaterialKey::MarbleTile => &self.marble_tile,
            MaterialKey::RugPattern => &self.rug_pattern,
            MaterialKey::WarmLampGlow => &self.warm_lamp_glow,
            MaterialKey::CaveRockDark => &self.cave_rock_dark,
            MaterialKey::CaveRockMoss => &self.cave_rock_moss,
            MaterialKey::CrystalAmethyst => &self.crystal_amethyst,
            MaterialKey::GlowMushroomCyan => &self.glow_mushroom_cyan,
            MaterialKey::GlowMushroomAmber => &self.glow_mushroom_amber,
            MaterialKey::AncientRelicGold => &self.ancient_relic_gold,
            MaterialKey::RustIron => &self.rust_iron,
            MaterialKey::CrackedPorcelain => &self.cracked_porcelain,
            MaterialKey::FrostedGlass => &self.frosted_glass,
            MaterialKey::FlamingoPink => &self.flamingo_pink,
            MaterialKey::StoryPrintAtlas => &self.story_print_atlas,
        }
    }

    /// Look up a canonical `StandardMaterial3D` by raw `MaterialKey as usize` slot.
    pub fn material_by_slot(&self, slot: usize) -> Option<&Gd<StandardMaterial3D>> {
        MaterialKey::from_slot(slot).map(|k| self.material(k))
    }
}

#[cfg(test)]
mod tests {
    use super::MaterialKey;
    use std::collections::HashSet;

    #[test]
    fn material_key_slugs_are_unique_and_valid_filenames() {
        let reserved: HashSet<&str> = [
            "terrain",
            "sky",
            "foliage",
            "grass",
            "water_ocean",
            "water_river",
            "water_waterfall",
            "water_pool",
        ]
        .into_iter()
        .collect();
        let mut seen = HashSet::with_capacity(MaterialKey::COUNT);

        for (slot, &key) in MaterialKey::ALL.iter().enumerate() {
            assert_eq!(key as usize, slot, "slot order mismatch for {key:?}");
            assert_eq!(MaterialKey::from_slot(slot), Some(key));

            let slug = key.asset_slug();
            assert!(!slug.is_empty(), "empty slug for {key:?}");
            assert!(
                slug.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'),
                "invalid filename char in slug '{slug}' for {key:?}"
            );
            assert!(
                !slug.starts_with('_') && !slug.ends_with('_') && !slug.contains("__"),
                "malformed snake_case slug '{slug}' for {key:?}"
            );
            assert!(
                !reserved.contains(slug),
                "slug '{slug}' collides with shader material asset"
            );
            assert!(seen.insert(slug), "duplicate material slug '{slug}'");
        }

        assert_eq!(seen.len(), MaterialKey::COUNT);
        assert_eq!(MaterialKey::ALL.len(), 118);
        assert_eq!(MaterialKey::from_slot(MaterialKey::COUNT), None);
    }
}
