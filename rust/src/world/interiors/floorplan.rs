//! Deterministic room partitioning, doorway carving, floor inlays, architectural finishes,
//! and doorway apron generation.
//!
//! Pure Rust (Godot-free). Every structural partition wall and lintel is mathematically clipped
//! against interior bounds, front-door and `-X` vent keep-outs, and custom exclusions so no wall
//! can ever block an entrance, trap the ferret, or intersect pre-existing landmark structures.
//! Thin non-collidable architectural finishes (interior wall liners, ceilings, exposed beams,
//! baseboards, crown molding, framed doorways, wainscoting, tile surrounds, glass office
//! partitions, framed windows/art/chalkboards, welcome mats, and floor transitions) are emitted
//! cleanly inside interior bounds for every archetype.

use crate::world::catalog::{CatalogAssetId, CatalogPlacement};
use crate::world::interiors::{
    ARCHWAY_CEILING_THRESHOLD_M, BuildingArchetype, CEILING_LINER_THICK_M,
    CEILING_LINER_TOP_GAP_M, ExclusionBox, FLOOR_INLAY_THICK_M, FLOOR_INLAY_Y_M,
    FLOOR_MAT_BOTTOM_Y_M, FLOOR_THRESHOLD_THICK_M, FLOOR_THRESHOLD_Y_M, FloorPatch, FurniturePart,
    HALF_WALL_HEIGHT_M, InteriorMaterial, InteriorSpec, MIN_DOORWAY_HEIGHT_M, MIN_DOORWAY_WIDTH_M,
    MIN_ENCLOSED_ROOM_SPAN_M, PARTITION_THICK_M, PREFERRED_DOORWAY_WIDTH_M, PartShape, RoomKind,
    RoomZone, WALL_MARGIN_M, WallBox,
};
use rand::Rng;
use rand::rngs::StdRng;
use std::f32::consts::{FRAC_PI_2, PI};

/// Association between a faux-window curtain placement in `decor_placements` and its frame/glazing
/// entries inside `arch_trim`, enabling `generate_interior` to prune the frame if obstructed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FauxWindowRef {
    pub decor_index: usize,
    pub trim_start: usize,
    pub trim_end: usize,
    pub zone_min: [f32; 3],
    pub zone_max: [f32; 3],
}

/// Intermediate floorplan layout consumed by `furniture::populate_interior` and `generate_interior`.
#[derive(Debug, Clone)]
pub struct FloorplanLayout {
    pub rooms: Vec<RoomZone>,
    pub partitions: Vec<WallBox>,
    pub floor_patches: Vec<FloorPatch>,
    /// Keep-out aprons around interior doorways so furniture never blocks room-to-room movement.
    pub doorway_aprons: Vec<ExclusionBox>,
    /// Pure non-collidable architectural finishes ONLY (wall/ceiling liners, trim, beams, glazing, window frames).
    pub arch_trim: Vec<FurniturePart>,
    /// Separated standalone wall/floor decor catalogue objects (wall art, sconces, menu boards, curtains, welcome mats).
    pub decor_placements: Vec<CatalogPlacement>,
    /// Faux window trim ranges linked to their curtain placement index in `decor_placements`.
    pub faux_windows: Vec<FauxWindowRef>,
}

const DOORWAY_APRON_DEPTH_M: f32 = 1.15;
const DOORWAY_APRON_SIDE_PAD_M: f32 = 0.15;
const MIN_WALL_SEGMENT_M: f32 = 0.30;
const KEEPOUT_EPS_M: f32 = 0.03;

const WALL_LINER_THICK_M: f32 = 0.020;
const WALL_LINER_INSET_M: f32 = 0.008;
const WALL_LINER_INNER_FACE_M: f32 = WALL_LINER_INSET_M + WALL_LINER_THICK_M;
const BASEBOARD_HEIGHT_M: f32 = 0.14;
const BASEBOARD_DEPTH_M: f32 = 0.028;
const CROWN_HEIGHT_M: f32 = 0.11;
const CROWN_DEPTH_M: f32 = 0.030;
const DADO_THICK_M: f32 = 0.016;
const DOOR_CASING_WIDTH_M: f32 = 0.10;
const DOOR_CASING_DEPTH_M: f32 = 0.22;
const DOOR_JAMB_TUCK_M: f32 = 0.008;
const DOOR_HEADER_HEIGHT_M: f32 = 0.11;
const OFFICE_KNEE_WALL_H_M: f32 = 1.05;
const VENT_OPENING_HALF_Z_M: f32 = 0.72;
const VENT_OPENING_TOP_Y_M: f32 = 1.18;

/// Build the room zones, partition walls, doorway aprons, floor inlays, and architectural finishes.
pub fn build_floorplan(
    spec: &InteriorSpec,
    keepouts: &[ExclusionBox],
    rng: &mut StdRng,
) -> FloorplanLayout {
    let mut ctx = PlanBuilder::new(spec, keepouts);
    dispatch_archetype(&mut ctx, rng);
    ctx.finish()
}

/// Choose canonical default flooring material for a room kind and building archetype.
pub fn floor_material_for(kind: RoomKind, archetype: BuildingArchetype) -> InteriorMaterial {
    match kind {
        RoomKind::LivingRoom | RoomKind::DiningHall => InteriorMaterial::HardwoodFloor,
        RoomKind::HearthLounge => match archetype {
            BuildingArchetype::LogCabin | BuildingArchetype::WildernessLodge => {
                InteriorMaterial::WoodPlank
            }
            _ => InteriorMaterial::HardwoodFloor,
        },
        RoomKind::Kitchen | RoomKind::ServiceCounter | RoomKind::BreakRoom => match archetype {
            BuildingArchetype::BusinessPenthouseLounge => InteriorMaterial::HardwoodFloor,
            BuildingArchetype::BusinessBankHall => InteriorMaterial::MarbleTile,
            _ => InteriorMaterial::CeramicTile,
        },
        RoomKind::Bathroom | RoomKind::LockerRoom => InteriorMaterial::BathroomTile,
        RoomKind::Bedroom | RoomKind::GreenRoom => match archetype {
            BuildingArchetype::LogCabin | BuildingArchetype::LookoutCab => {
                InteriorMaterial::WoodPlank
            }
            _ => InteriorMaterial::CarpetBeige,
        },
        RoomKind::BunkRoom => InteriorMaterial::WoodPlank,
        RoomKind::Office
        | RoomKind::ConferenceRoom
        | RoomKind::ArcadeFloor
        | RoomKind::ControlRoom
        | RoomKind::ArchiveRoom => InteriorMaterial::CarpetOffice,
        RoomKind::Reception | RoomKind::Lobby | RoomKind::Atrium => match archetype {
            BuildingArchetype::MegaBlockCorporateLobby
            | BuildingArchetype::MegaBlockCommercialAtrium
            | BuildingArchetype::BusinessBankHall => InteriorMaterial::MarbleTile,
            BuildingArchetype::WildernessLodge | BuildingArchetype::HarborOffice => {
                InteriorMaterial::HardwoodFloor
            }
            _ => InteriorMaterial::MuseumFloor,
        },
        RoomKind::RetailFloor | RoomKind::Checkout | RoomKind::ProShop => match archetype {
            BuildingArchetype::FarmMarket | BuildingArchetype::BoatHouse => {
                InteriorMaterial::WoodPlank
            }
            BuildingArchetype::StripShopBoutique => InteriorMaterial::HardwoodFloor,
            _ => InteriorMaterial::CeramicTile,
        },
        RoomKind::CafeSeating | RoomKind::DressingRoom => InteriorMaterial::HardwoodFloor,
        RoomKind::MessHall | RoomKind::LookoutDeck | RoomKind::BoatBay | RoomKind::TackRoom => {
            InteriorMaterial::WoodPlank
        }
        RoomKind::Concourse | RoomKind::ExhibitHall => InteriorMaterial::MuseumFloor,
        RoomKind::BarnStalls | RoomKind::FeedStorage => InteriorMaterial::WoodPlank,
        RoomKind::StorageRoom
        | RoomKind::Workshop
        | RoomKind::Armory
        | RoomKind::PumpRoom
        | RoomKind::ConservatoryZone => InteriorMaterial::Stone,
    }
}

/// Choose canonical default interior partition wall material for a building archetype.
pub fn wall_material_for(archetype: BuildingArchetype, rng: &mut StdRng) -> InteriorMaterial {
    match archetype {
        BuildingArchetype::LogCabin | BuildingArchetype::WildernessLodge => {
            InteriorMaterial::WainscotWood
        }
        BuildingArchetype::RedBarn | BuildingArchetype::StableBarn => InteriorMaterial::WoodPlank,
        BuildingArchetype::SawmillHall
        | BuildingArchetype::FarmSiloShed
        | BuildingArchetype::FarmMarket
        | BuildingArchetype::BoatHouse
        | BuildingArchetype::LookoutCab => InteriorMaterial::WoodPlank,
        BuildingArchetype::PumpHouse | BuildingArchetype::Barracks => InteriorMaterial::Stone,
        BuildingArchetype::MegaBlockCorporateLobby
        | BuildingArchetype::MegaBlockCommercialAtrium
        | BuildingArchetype::BusinessBankHall => InteriorMaterial::Marble,
        BuildingArchetype::BusinessExecutiveSuite
        | BuildingArchetype::BusinessPenthouseLounge => InteriorMaterial::HardwoodFloor,
        BuildingArchetype::BusinessLoftStudio => InteriorMaterial::WoodPlank,
        BuildingArchetype::BusinessEcoWorkspace => InteriorMaterial::HardwoodFloor,
        BuildingArchetype::BusinessOfficeFloor => InteriorMaterial::CarpetOffice,
        BuildingArchetype::AquariumHall
        | BuildingArchetype::PlanetariumHall
        | BuildingArchetype::ObservatoryCore => InteriorMaterial::StoneDark,
        BuildingArchetype::SuburbanHouse | BuildingArchetype::NeighborhoodHouse => {
            let options = [
                InteriorMaterial::DrywallWhite,
                InteriorMaterial::CreamWall,
                InteriorMaterial::PastelBlue,
                InteriorMaterial::PastelMint,
            ];
            options[rng.gen_range(0..options.len())]
        }
        BuildingArchetype::StripShopCafe
        | BuildingArchetype::UrbanMidriseCafe
        | BuildingArchetype::GolfClubhouse => InteriorMaterial::CreamWall,
        _ => InteriorMaterial::DrywallWhite,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CeilingBeamStyle {
    None,
    TimberRafters(InteriorMaterial),
    AcousticGrid(InteriorMaterial),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WallDecorStyle {
    None,
    ResidentialArtAndWindows,
    CabinWindowsAndArt,
    CafeMenuAndWindows,
    RetailSignage,
    MarketSignage,
    OfficeArtAndBoards,
    GalleryArt,
    SignageAndArt,
}

#[derive(Debug, Clone, Copy)]
struct ArchFinishStyle {
    wall_liner: InteriorMaterial,
    accent_wall: InteriorMaterial,
    skip_upper_wall_liner: bool,
    ceiling_mat: InteriorMaterial,
    trim_mat: InteriorMaterial,
    dado: Option<(InteriorMaterial, f32)>,
    ceiling_beams: CeilingBeamStyle,
    office_glass_partitions: bool,
    wall_decor: WallDecorStyle,
    welcome_mat: Option<InteriorMaterial>,
    threshold_mat: InteriorMaterial,
}

fn arch_finish_style_for(archetype: BuildingArchetype, seed: u64) -> ArchFinishStyle {
    let pick = (seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 56) as usize;
    match archetype {
        BuildingArchetype::SuburbanHouse | BuildingArchetype::NeighborhoodHouse => {
            let accents = [
                InteriorMaterial::CreamWall,
                InteriorMaterial::PastelMint,
                InteriorMaterial::PastelBlue,
                InteriorMaterial::PastelYellow,
            ];
            ArchFinishStyle {
                wall_liner: InteriorMaterial::DrywallWhite,
                accent_wall: accents[pick % accents.len()],
                skip_upper_wall_liner: false,
                ceiling_mat: InteriorMaterial::DrywallWhite,
                trim_mat: InteriorMaterial::WainscotWood,
                dado: None,
                ceiling_beams: CeilingBeamStyle::None,
                office_glass_partitions: false,
                wall_decor: WallDecorStyle::ResidentialArtAndWindows,
                welcome_mat: Some(InteriorMaterial::RugPattern),
                threshold_mat: InteriorMaterial::WainscotWood,
            }
        }
        BuildingArchetype::LogCabin => ArchFinishStyle {
            wall_liner: InteriorMaterial::WainscotWood,
            accent_wall: InteriorMaterial::WoodPlank,
            skip_upper_wall_liner: false,
            ceiling_mat: InteriorMaterial::WoodPlank,
            trim_mat: InteriorMaterial::WoodDark,
            dado: Some((InteriorMaterial::WoodDark, 0.90)),
            ceiling_beams: CeilingBeamStyle::TimberRafters(InteriorMaterial::WoodDark),
            office_glass_partitions: false,
            wall_decor: WallDecorStyle::CabinWindowsAndArt,
            welcome_mat: Some(InteriorMaterial::RugPattern),
            threshold_mat: InteriorMaterial::WoodDark,
        },
        BuildingArchetype::Barracks => ArchFinishStyle {
            wall_liner: InteriorMaterial::Stone,
            accent_wall: InteriorMaterial::Brick,
            skip_upper_wall_liner: false,
            ceiling_mat: InteriorMaterial::WoodPlank,
            trim_mat: InteriorMaterial::WoodDark,
            dado: Some((InteriorMaterial::WainscotWood, 1.00)),
            ceiling_beams: CeilingBeamStyle::TimberRafters(InteriorMaterial::WoodDark),
            office_glass_partitions: false,
            wall_decor: WallDecorStyle::SignageAndArt,
            welcome_mat: Some(InteriorMaterial::CarpetOffice),
            threshold_mat: InteriorMaterial::SteelDark,
        },
        BuildingArchetype::StripShopGrocery => ArchFinishStyle {
            wall_liner: InteriorMaterial::DrywallWhite,
            accent_wall: InteriorMaterial::PastelMint,
            skip_upper_wall_liner: false,
            ceiling_mat: InteriorMaterial::DrywallWhite,
            trim_mat: InteriorMaterial::SteelDark,
            dado: Some((InteriorMaterial::WainscotWood, 0.90)),
            ceiling_beams: CeilingBeamStyle::AcousticGrid(InteriorMaterial::Steel),
            office_glass_partitions: false,
            wall_decor: WallDecorStyle::RetailSignage,
            welcome_mat: Some(InteriorMaterial::CarpetOffice),
            threshold_mat: InteriorMaterial::Steel,
        },
        BuildingArchetype::StripShopCafe | BuildingArchetype::UrbanMidriseCafe => ArchFinishStyle {
            wall_liner: InteriorMaterial::CreamWall,
            accent_wall: if archetype == BuildingArchetype::UrbanMidriseCafe {
                InteriorMaterial::Brick
            } else {
                InteriorMaterial::PastelYellow
            },
            skip_upper_wall_liner: false,
            ceiling_mat: InteriorMaterial::DrywallWhite,
            trim_mat: InteriorMaterial::WainscotWood,
            dado: Some((InteriorMaterial::WainscotWood, 1.10)),
            ceiling_beams: CeilingBeamStyle::TimberRafters(InteriorMaterial::WoodDark),
            office_glass_partitions: false,
            wall_decor: WallDecorStyle::CafeMenuAndWindows,
            welcome_mat: Some(InteriorMaterial::RugPattern),
            threshold_mat: InteriorMaterial::BrassTrim,
        },
        BuildingArchetype::StripShopBoutique => ArchFinishStyle {
            wall_liner: InteriorMaterial::DrywallWhite,
            accent_wall: if pick % 2 == 0 {
                InteriorMaterial::PastelCoral
            } else {
                InteriorMaterial::CreamWall
            },
            skip_upper_wall_liner: false,
            ceiling_mat: InteriorMaterial::DrywallWhite,
            trim_mat: InteriorMaterial::BrassTrim,
            dado: Some((InteriorMaterial::MarbleTile, 0.95)),
            ceiling_beams: CeilingBeamStyle::None,
            office_glass_partitions: false,
            wall_decor: WallDecorStyle::GalleryArt,
            welcome_mat: Some(InteriorMaterial::RugPattern),
            threshold_mat: InteriorMaterial::BrassTrim,
        },
        BuildingArchetype::UrbanMidriseRetail => ArchFinishStyle {
            wall_liner: InteriorMaterial::DrywallWhite,
            accent_wall: InteriorMaterial::CreamWall,
            skip_upper_wall_liner: true,
            ceiling_mat: InteriorMaterial::DrywallWhite,
            trim_mat: InteriorMaterial::WainscotWood,
            dado: None,
            ceiling_beams: CeilingBeamStyle::AcousticGrid(InteriorMaterial::Steel),
            office_glass_partitions: false,
            wall_decor: WallDecorStyle::None,
            welcome_mat: Some(InteriorMaterial::CarpetOffice),
            threshold_mat: InteriorMaterial::BrassTrim,
        },
        BuildingArchetype::UrbanMidriseOffice => ArchFinishStyle {
            wall_liner: InteriorMaterial::DrywallWhite,
            accent_wall: InteriorMaterial::WainscotWood,
            skip_upper_wall_liner: true,
            ceiling_mat: InteriorMaterial::DrywallWhite,
            trim_mat: InteriorMaterial::SteelDark,
            dado: None,
            ceiling_beams: CeilingBeamStyle::AcousticGrid(InteriorMaterial::Steel),
            office_glass_partitions: true,
            wall_decor: WallDecorStyle::None,
            welcome_mat: Some(InteriorMaterial::CarpetOffice),
            threshold_mat: InteriorMaterial::Steel,
        },
        BuildingArchetype::MegaBlockCorporateLobby
        | BuildingArchetype::MegaBlockCommercialAtrium => ArchFinishStyle {
            wall_liner: InteriorMaterial::CreamWall,
            accent_wall: InteriorMaterial::MarbleTile,
            skip_upper_wall_liner: true,
            ceiling_mat: InteriorMaterial::DrywallWhite,
            trim_mat: InteriorMaterial::BrassTrim,
            dado: None,
            ceiling_beams: CeilingBeamStyle::AcousticGrid(InteriorMaterial::BrassTrim),
            office_glass_partitions: true,
            wall_decor: WallDecorStyle::None,
            welcome_mat: Some(InteriorMaterial::RugPattern),
            threshold_mat: InteriorMaterial::BrassTrim,
        },
        BuildingArchetype::BusinessBankHall => ArchFinishStyle {
            wall_liner: InteriorMaterial::CreamWall,
            accent_wall: InteriorMaterial::MarbleTile,
            skip_upper_wall_liner: true,
            ceiling_mat: InteriorMaterial::CreamWall,
            trim_mat: InteriorMaterial::BrassTrim,
            dado: None,
            ceiling_beams: CeilingBeamStyle::AcousticGrid(InteriorMaterial::BrassTrim),
            office_glass_partitions: false,
            wall_decor: WallDecorStyle::None,
            welcome_mat: Some(InteriorMaterial::VelvetRed),
            threshold_mat: InteriorMaterial::BrassTrim,
        },
        BuildingArchetype::BusinessOfficeFloor => ArchFinishStyle {
            wall_liner: InteriorMaterial::DrywallWhite,
            accent_wall: InteriorMaterial::WainscotWood,
            skip_upper_wall_liner: true,
            ceiling_mat: InteriorMaterial::DrywallWhite,
            trim_mat: InteriorMaterial::SteelDark,
            dado: None,
            ceiling_beams: CeilingBeamStyle::AcousticGrid(InteriorMaterial::Steel),
            office_glass_partitions: true,
            wall_decor: WallDecorStyle::None,
            welcome_mat: None,
            threshold_mat: InteriorMaterial::Steel,
        },
        BuildingArchetype::BusinessExecutiveSuite => ArchFinishStyle {
            wall_liner: InteriorMaterial::CreamWall,
            accent_wall: InteriorMaterial::WainscotWood,
            skip_upper_wall_liner: true,
            ceiling_mat: InteriorMaterial::CreamWall,
            trim_mat: InteriorMaterial::BrassTrim,
            dado: None,
            ceiling_beams: CeilingBeamStyle::TimberRafters(InteriorMaterial::WoodDark),
            office_glass_partitions: true,
            wall_decor: WallDecorStyle::None,
            welcome_mat: None,
            threshold_mat: InteriorMaterial::BrassTrim,
        },
        BuildingArchetype::BusinessLoftStudio => ArchFinishStyle {
            wall_liner: InteriorMaterial::Brick,
            accent_wall: InteriorMaterial::WoodPlank,
            skip_upper_wall_liner: true,
            ceiling_mat: InteriorMaterial::WoodPlank,
            trim_mat: InteriorMaterial::WoodDark,
            dado: None,
            ceiling_beams: CeilingBeamStyle::TimberRafters(InteriorMaterial::WoodDark),
            office_glass_partitions: false,
            wall_decor: WallDecorStyle::None,
            welcome_mat: None,
            threshold_mat: InteriorMaterial::WoodDark,
        },
        BuildingArchetype::BusinessPenthouseLounge => ArchFinishStyle {
            wall_liner: InteriorMaterial::CreamWall,
            accent_wall: InteriorMaterial::MarbleTile,
            skip_upper_wall_liner: true,
            ceiling_mat: InteriorMaterial::CreamWall,
            trim_mat: InteriorMaterial::BrassTrim,
            dado: None,
            ceiling_beams: CeilingBeamStyle::AcousticGrid(InteriorMaterial::BrassTrim),
            office_glass_partitions: false,
            wall_decor: WallDecorStyle::None,
            welcome_mat: None,
            threshold_mat: InteriorMaterial::BrassTrim,
        },
        BuildingArchetype::BusinessEcoWorkspace => ArchFinishStyle {
            wall_liner: InteriorMaterial::PastelMint,
            accent_wall: InteriorMaterial::WoodPlank,
            skip_upper_wall_liner: true,
            ceiling_mat: InteriorMaterial::DrywallWhite,
            trim_mat: InteriorMaterial::WainscotWood,
            dado: None,
            ceiling_beams: CeilingBeamStyle::TimberRafters(InteriorMaterial::WainscotWood),
            office_glass_partitions: true,
            wall_decor: WallDecorStyle::None,
            welcome_mat: None,
            threshold_mat: InteriorMaterial::WainscotWood,
        },
        BuildingArchetype::FarmMarket => ArchFinishStyle {
            wall_liner: InteriorMaterial::WoodPlank,
            accent_wall: InteriorMaterial::WainscotWood,
            skip_upper_wall_liner: false,
            ceiling_mat: InteriorMaterial::WoodPlank,
            trim_mat: InteriorMaterial::WoodDark,
            dado: Some((InteriorMaterial::WainscotWood, 1.00)),
            ceiling_beams: CeilingBeamStyle::TimberRafters(InteriorMaterial::WoodDark),
            office_glass_partitions: false,
            wall_decor: WallDecorStyle::MarketSignage,
            welcome_mat: Some(InteriorMaterial::RugPattern),
            threshold_mat: InteriorMaterial::WoodDark,
        },
        BuildingArchetype::SeafoodMarket => ArchFinishStyle {
            wall_liner: InteriorMaterial::DrywallWhite,
            accent_wall: InteriorMaterial::PastelBlue,
            skip_upper_wall_liner: false,
            ceiling_mat: InteriorMaterial::DrywallWhite,
            trim_mat: InteriorMaterial::Steel,
            dado: Some((InteriorMaterial::CeramicTile, 1.25)),
            ceiling_beams: CeilingBeamStyle::AcousticGrid(InteriorMaterial::Steel),
            office_glass_partitions: false,
            wall_decor: WallDecorStyle::MarketSignage,
            welcome_mat: Some(InteriorMaterial::CarpetOffice),
            threshold_mat: InteriorMaterial::Steel,
        },
        BuildingArchetype::MidwayBooth => ArchFinishStyle {
            wall_liner: InteriorMaterial::CreamWall,
            accent_wall: InteriorMaterial::PastelYellow,
            skip_upper_wall_liner: false,
            ceiling_mat: InteriorMaterial::DrywallWhite,
            trim_mat: InteriorMaterial::BrassTrim,
            dado: Some((InteriorMaterial::WainscotWood, 1.00)),
            ceiling_beams: CeilingBeamStyle::None,
            office_glass_partitions: false,
            wall_decor: WallDecorStyle::RetailSignage,
            welcome_mat: Some(InteriorMaterial::VelvetRed),
            threshold_mat: InteriorMaterial::BrassTrim,
        },
        BuildingArchetype::ArcadeHall => ArchFinishStyle {
            wall_liner: InteriorMaterial::StoneDark,
            accent_wall: InteriorMaterial::PastelBlue,
            skip_upper_wall_liner: false,
            ceiling_mat: InteriorMaterial::StoneDark,
            trim_mat: InteriorMaterial::BrassTrim,
            dado: Some((InteriorMaterial::SteelDark, 0.95)),
            ceiling_beams: CeilingBeamStyle::AcousticGrid(InteriorMaterial::SteelDark),
            office_glass_partitions: false,
            wall_decor: WallDecorStyle::RetailSignage,
            welcome_mat: Some(InteriorMaterial::CarpetOffice),
            threshold_mat: InteriorMaterial::BrassTrim,
        },
        BuildingArchetype::WildernessLodge => ArchFinishStyle {
            wall_liner: InteriorMaterial::WainscotWood,
            accent_wall: InteriorMaterial::WoodPlank,
            skip_upper_wall_liner: false,
            ceiling_mat: InteriorMaterial::WoodPlank,
            trim_mat: InteriorMaterial::WoodDark,
            dado: Some((InteriorMaterial::WoodDark, 1.10)),
            ceiling_beams: CeilingBeamStyle::TimberRafters(InteriorMaterial::WoodDark),
            office_glass_partitions: false,
            wall_decor: WallDecorStyle::CabinWindowsAndArt,
            welcome_mat: Some(InteriorMaterial::RugPattern),
            threshold_mat: InteriorMaterial::BrassTrim,
        },
        BuildingArchetype::GolfClubhouse => ArchFinishStyle {
            wall_liner: InteriorMaterial::CreamWall,
            accent_wall: InteriorMaterial::WainscotWood,
            skip_upper_wall_liner: false,
            ceiling_mat: InteriorMaterial::DrywallWhite,
            trim_mat: InteriorMaterial::WainscotWood,
            dado: Some((InteriorMaterial::WainscotWood, 1.15)),
            ceiling_beams: CeilingBeamStyle::TimberRafters(InteriorMaterial::WoodDark),
            office_glass_partitions: false,
            wall_decor: WallDecorStyle::GalleryArt,
            welcome_mat: Some(InteriorMaterial::RugPattern),
            threshold_mat: InteriorMaterial::BrassTrim,
        },
        BuildingArchetype::BackstageHall => ArchFinishStyle {
            wall_liner: InteriorMaterial::Brick,
            accent_wall: InteriorMaterial::VelvetRed,
            skip_upper_wall_liner: false,
            ceiling_mat: InteriorMaterial::StoneDark,
            trim_mat: InteriorMaterial::WoodDark,
            dado: Some((InteriorMaterial::WainscotWood, 1.05)),
            ceiling_beams: CeilingBeamStyle::None,
            office_glass_partitions: false,
            wall_decor: WallDecorStyle::GalleryArt,
            welcome_mat: Some(InteriorMaterial::VelvetRed),
            threshold_mat: InteriorMaterial::BrassTrim,
        },
        BuildingArchetype::HarborOffice => ArchFinishStyle {
            wall_liner: InteriorMaterial::DrywallWhite,
            accent_wall: InteriorMaterial::PastelBlue,
            skip_upper_wall_liner: false,
            ceiling_mat: InteriorMaterial::DrywallWhite,
            trim_mat: InteriorMaterial::WainscotWood,
            dado: Some((InteriorMaterial::WainscotWood, 1.05)),
            ceiling_beams: CeilingBeamStyle::None,
            office_glass_partitions: true,
            wall_decor: WallDecorStyle::OfficeArtAndBoards,
            welcome_mat: Some(InteriorMaterial::CarpetOffice),
            threshold_mat: InteriorMaterial::BrassTrim,
        },
        BuildingArchetype::MetroConcourse => ArchFinishStyle {
            wall_liner: InteriorMaterial::MarbleTile,
            accent_wall: InteriorMaterial::CeramicTile,
            skip_upper_wall_liner: false,
            ceiling_mat: InteriorMaterial::DrywallWhite,
            trim_mat: InteriorMaterial::SteelDark,
            dado: Some((InteriorMaterial::CeramicTile, 1.25)),
            ceiling_beams: CeilingBeamStyle::AcousticGrid(InteriorMaterial::Steel),
            office_glass_partitions: true,
            wall_decor: WallDecorStyle::RetailSignage,
            welcome_mat: Some(InteriorMaterial::CarpetOffice),
            threshold_mat: InteriorMaterial::Steel,
        },
        BuildingArchetype::FairPavilion => ArchFinishStyle {
            wall_liner: InteriorMaterial::CreamWall,
            accent_wall: InteriorMaterial::PastelMint,
            skip_upper_wall_liner: false,
            ceiling_mat: InteriorMaterial::WoodPlank,
            trim_mat: InteriorMaterial::WainscotWood,
            dado: Some((InteriorMaterial::WainscotWood, 1.05)),
            ceiling_beams: CeilingBeamStyle::TimberRafters(InteriorMaterial::WoodDark),
            office_glass_partitions: false,
            wall_decor: WallDecorStyle::MarketSignage,
            welcome_mat: Some(InteriorMaterial::RugPattern),
            threshold_mat: InteriorMaterial::BrassTrim,
        },
        BuildingArchetype::RedBarn | BuildingArchetype::StableBarn => ArchFinishStyle {
            wall_liner: InteriorMaterial::WoodPlank,
            accent_wall: InteriorMaterial::RedBarn,
            skip_upper_wall_liner: false,
            ceiling_mat: InteriorMaterial::WoodPlank,
            trim_mat: InteriorMaterial::WoodDark,
            dado: Some((InteriorMaterial::WainscotWood, 1.15)),
            ceiling_beams: CeilingBeamStyle::TimberRafters(InteriorMaterial::WoodLog),
            office_glass_partitions: false,
            wall_decor: WallDecorStyle::None,
            welcome_mat: None,
            threshold_mat: InteriorMaterial::WoodDark,
        },
        BuildingArchetype::SawmillHall => ArchFinishStyle {
            wall_liner: InteriorMaterial::WoodPlank,
            accent_wall: InteriorMaterial::WoodDark,
            skip_upper_wall_liner: false,
            ceiling_mat: InteriorMaterial::WoodPlank,
            trim_mat: InteriorMaterial::SteelDark,
            dado: None,
            ceiling_beams: CeilingBeamStyle::TimberRafters(InteriorMaterial::WoodDark),
            office_glass_partitions: true,
            wall_decor: WallDecorStyle::SignageAndArt,
            welcome_mat: None,
            threshold_mat: InteriorMaterial::SteelDark,
        },
        BuildingArchetype::FarmSiloShed => ArchFinishStyle {
            wall_liner: InteriorMaterial::WoodPlank,
            accent_wall: InteriorMaterial::WoodPlank,
            skip_upper_wall_liner: false,
            ceiling_mat: InteriorMaterial::WoodPlank,
            trim_mat: InteriorMaterial::WoodDark,
            dado: None,
            ceiling_beams: CeilingBeamStyle::TimberRafters(InteriorMaterial::WoodDark),
            office_glass_partitions: false,
            wall_decor: WallDecorStyle::None,
            welcome_mat: None,
            threshold_mat: InteriorMaterial::WoodDark,
        },
        BuildingArchetype::PumpHouse => ArchFinishStyle {
            wall_liner: InteriorMaterial::Stone,
            accent_wall: InteriorMaterial::Brick,
            skip_upper_wall_liner: false,
            ceiling_mat: InteriorMaterial::StoneDark,
            trim_mat: InteriorMaterial::SteelDark,
            dado: Some((InteriorMaterial::SteelDark, 0.90)),
            ceiling_beams: CeilingBeamStyle::AcousticGrid(InteriorMaterial::SteelDark),
            office_glass_partitions: false,
            wall_decor: WallDecorStyle::SignageAndArt,
            welcome_mat: None,
            threshold_mat: InteriorMaterial::SteelDark,
        },
        BuildingArchetype::BoatHouse => ArchFinishStyle {
            wall_liner: InteriorMaterial::WoodPlank,
            accent_wall: InteriorMaterial::PastelBlue,
            skip_upper_wall_liner: false,
            ceiling_mat: InteriorMaterial::WoodPlank,
            trim_mat: InteriorMaterial::WoodDark,
            dado: Some((InteriorMaterial::WainscotWood, 1.00)),
            ceiling_beams: CeilingBeamStyle::TimberRafters(InteriorMaterial::WoodDark),
            office_glass_partitions: false,
            wall_decor: WallDecorStyle::MarketSignage,
            welcome_mat: Some(InteriorMaterial::CarpetBeige),
            threshold_mat: InteriorMaterial::WoodDark,
        },
        BuildingArchetype::MaritimeMuseum => ArchFinishStyle {
            wall_liner: InteriorMaterial::CreamWall,
            accent_wall: InteriorMaterial::PastelBlue,
            skip_upper_wall_liner: false,
            ceiling_mat: InteriorMaterial::DrywallWhite,
            trim_mat: InteriorMaterial::BrassTrim,
            dado: Some((InteriorMaterial::WainscotWood, 1.10)),
            ceiling_beams: CeilingBeamStyle::None,
            office_glass_partitions: false,
            wall_decor: WallDecorStyle::GalleryArt,
            welcome_mat: Some(InteriorMaterial::VelvetRed),
            threshold_mat: InteriorMaterial::BrassTrim,
        },
        BuildingArchetype::ObservatoryCore => ArchFinishStyle {
            wall_liner: InteriorMaterial::StoneDark,
            accent_wall: InteriorMaterial::MarbleTile,
            skip_upper_wall_liner: false,
            ceiling_mat: InteriorMaterial::StoneDark,
            trim_mat: InteriorMaterial::BrassTrim,
            dado: Some((InteriorMaterial::SteelDark, 1.00)),
            ceiling_beams: CeilingBeamStyle::None,
            office_glass_partitions: true,
            wall_decor: WallDecorStyle::OfficeArtAndBoards,
            welcome_mat: Some(InteriorMaterial::CarpetOffice),
            threshold_mat: InteriorMaterial::BrassTrim,
        },
        BuildingArchetype::AquariumHall => ArchFinishStyle {
            wall_liner: InteriorMaterial::StoneDark,
            accent_wall: InteriorMaterial::PastelBlue,
            skip_upper_wall_liner: false,
            ceiling_mat: InteriorMaterial::StoneDark,
            trim_mat: InteriorMaterial::Steel,
            dado: Some((InteriorMaterial::CeramicTile, 1.15)),
            ceiling_beams: CeilingBeamStyle::AcousticGrid(InteriorMaterial::SteelDark),
            office_glass_partitions: false,
            wall_decor: WallDecorStyle::RetailSignage,
            welcome_mat: Some(InteriorMaterial::CarpetOffice),
            threshold_mat: InteriorMaterial::Steel,
        },
        BuildingArchetype::PlanetariumHall => ArchFinishStyle {
            wall_liner: InteriorMaterial::StoneDark,
            accent_wall: InteriorMaterial::MarbleDark,
            skip_upper_wall_liner: false,
            ceiling_mat: InteriorMaterial::StoneDark,
            trim_mat: InteriorMaterial::BrassTrim,
            dado: Some((InteriorMaterial::SteelDark, 1.00)),
            ceiling_beams: CeilingBeamStyle::None,
            office_glass_partitions: false,
            wall_decor: WallDecorStyle::GalleryArt,
            welcome_mat: Some(InteriorMaterial::CarpetOffice),
            threshold_mat: InteriorMaterial::BrassTrim,
        },
        BuildingArchetype::BotanicalConservatory => ArchFinishStyle {
            wall_liner: InteriorMaterial::GlassCyan,
            accent_wall: InteriorMaterial::Stone,
            skip_upper_wall_liner: true,
            ceiling_mat: InteriorMaterial::GlassCyan,
            trim_mat: InteriorMaterial::SteelDark,
            dado: Some((InteriorMaterial::Stone, 0.95)),
            ceiling_beams: CeilingBeamStyle::AcousticGrid(InteriorMaterial::SteelDark),
            office_glass_partitions: false,
            wall_decor: WallDecorStyle::None,
            welcome_mat: Some(InteriorMaterial::RugPattern),
            threshold_mat: InteriorMaterial::BrassTrim,
        },
        BuildingArchetype::LookoutCab => ArchFinishStyle {
            wall_liner: InteriorMaterial::WoodPlank,
            accent_wall: InteriorMaterial::WainscotWood,
            skip_upper_wall_liner: false,
            ceiling_mat: InteriorMaterial::WoodPlank,
            trim_mat: InteriorMaterial::WoodDark,
            dado: Some((InteriorMaterial::WainscotWood, 0.95)),
            ceiling_beams: CeilingBeamStyle::TimberRafters(InteriorMaterial::WoodDark),
            office_glass_partitions: false,
            wall_decor: WallDecorStyle::CabinWindowsAndArt,
            welcome_mat: Some(InteriorMaterial::RugPattern),
            threshold_mat: InteriorMaterial::WoodDark,
        },
        BuildingArchetype::ClockTowerGround => ArchFinishStyle {
            wall_liner: InteriorMaterial::Stone,
            accent_wall: InteriorMaterial::Brick,
            skip_upper_wall_liner: false,
            ceiling_mat: InteriorMaterial::WoodPlank,
            trim_mat: InteriorMaterial::BrassTrim,
            dado: Some((InteriorMaterial::WainscotWood, 1.10)),
            ceiling_beams: CeilingBeamStyle::TimberRafters(InteriorMaterial::WoodDark),
            office_glass_partitions: false,
            wall_decor: WallDecorStyle::GalleryArt,
            welcome_mat: Some(InteriorMaterial::RugPattern),
            threshold_mat: InteriorMaterial::BrassTrim,
        },
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WallAxis {
    AlongX,
    AlongZ,
}

#[derive(Debug, Clone, Copy)]
struct RecordedDoorway {
    axis: WallAxis,
    /// Constant axis position (`z` for `AlongX`, `x` for `AlongZ`).
    fixed_coord: f32,
    /// Clear opening interval `[d0, d1]` along the running axis.
    span: (f32, f32),
    /// Clear doorway height (`door_h` for lintel doorways, or `wall_top_y` for open archways).
    clear_h_m: f32,
    is_half_wall: bool,
}

#[derive(Debug, Clone, Copy)]
struct PartitionRun {
    axis: WallAxis,
    fixed_coord: f32,
    span: (f32, f32),
    height_m: f32,
    is_half_wall: bool,
    has_glass_panel: bool,
}

struct PlanBuilder<'a> {
    spec: &'a InteriorSpec,
    keepouts: &'a [ExclusionBox],
    style: ArchFinishStyle,
    half_w: f32,
    half_d: f32,
    rooms: Vec<RoomZone>,
    partitions: Vec<WallBox>,
    doorway_aprons: Vec<ExclusionBox>,
    recorded_doorways: Vec<RecordedDoorway>,
    partition_runs: Vec<PartitionRun>,
    arch_trim: Vec<FurniturePart>,
    decor_placements: Vec<CatalogPlacement>,
    faux_windows: Vec<FauxWindowRef>,
    /// Optional central floor inlay filling the open stairwell-surround gap left by perimeter rooms.
    central_floor_fill: Option<(f32, f32, f32, f32, InteriorMaterial)>,
}

impl<'a> PlanBuilder<'a> {
    fn new(spec: &'a InteriorSpec, keepouts: &'a [ExclusionBox]) -> Self {
        Self {
            spec,
            keepouts,
            style: arch_finish_style_for(spec.archetype, spec.seed),
            half_w: spec.inner_half_w_m(),
            half_d: spec.inner_half_d_m(),
            rooms: Vec::new(),
            partitions: Vec::new(),
            doorway_aprons: Vec::new(),
            recorded_doorways: Vec::new(),
            partition_runs: Vec::new(),
            arch_trim: Vec::new(),
            decor_placements: Vec::new(),
            faux_windows: Vec::new(),
            central_floor_fill: None,
        }
    }

    #[inline]
    fn wall_top_y(&self) -> f32 {
        (self.spec.clear_height_m - CEILING_LINER_THICK_M - CEILING_LINER_TOP_GAP_M).max(0.5)
    }

    #[inline]
    fn custom_exclusions(&self) -> &[ExclusionBox] {
        &self.spec.exclusions
    }

    /// Push a non-collidable decorative box if it lies strictly inside interior bounds.
    #[allow(clippy::too_many_arguments)]
    fn push_trim_box(
        &mut self,
        x: f32,
        y: f32,
        z: f32,
        w: f32,
        h: f32,
        d: f32,
        material: InteriorMaterial,
    ) {
        if w < 0.01 || h < 0.01 || d < 0.01 {
            return;
        }
        let part = FurniturePart {
            shape: PartShape::Box,
            pos: [x, y, z],
            size: [w, h, d],
            yaw_rad: 0.0,
            material,
            collidable: false,
        };
        let (min, max) = part.aabb();
        if min[0] < -self.half_w
            || max[0] > self.half_w
            || min[1] < 0.0
            || max[1] > self.spec.clear_height_m
            || min[2] < -self.half_d
            || max[2] > self.half_d
        {
            return;
        }
        self.arch_trim.push(part);
    }

    /// Push a non-collidable decorative box only if inside bounds AND free of custom exclusions.
    #[allow(clippy::too_many_arguments)]
    fn push_trim_box_checked(
        &mut self,
        x: f32,
        y: f32,
        z: f32,
        w: f32,
        h: f32,
        d: f32,
        material: InteriorMaterial,
    ) {
        if w < 0.01 || h < 0.01 || d < 0.01 {
            return;
        }
        let part = FurniturePart {
            shape: PartShape::Box,
            pos: [x, y, z],
            size: [w, h, d],
            yaw_rad: 0.0,
            material,
            collidable: false,
        };
        let (min, max) = part.aabb();
        if min[0] < -self.half_w
            || max[0] > self.half_w
            || min[1] < 0.0
            || max[1] > self.spec.clear_height_m
            || min[2] < -self.half_d
            || max[2] > self.half_d
        {
            return;
        }
        if self
            .custom_exclusions()
            .iter()
            .any(|ex| ex.intersects_aabb(min, max))
        {
            return;
        }
        self.arch_trim.push(part);
    }

    /// Push a separated catalogue decor placement only if strictly inside interior bounds AND free
    /// of custom exclusions. Returns `Some(index)` when accepted.
    fn push_decor_placement(&mut self, pl: CatalogPlacement) -> Option<usize> {
        let (min, max) = pl.world_aabb();
        if min[0] < -self.half_w
            || max[0] > self.half_w
            || min[1] < 0.0
            || max[1] > self.spec.clear_height_m
            || min[2] < -self.half_d
            || max[2] > self.half_d
        {
            return None;
        }
        if self
            .custom_exclusions()
            .iter()
            .any(|ex| ex.intersects_aabb(min, max))
        {
            return None;
        }
        let idx = self.decor_placements.len();
        self.decor_placements.push(pl);
        Some(idx)
    }

    fn add_room(
        &mut self,
        name: &str,
        kind: RoomKind,
        min_x: f32,
        max_x: f32,
        min_z: f32,
        max_z: f32,
        wall_mat: InteriorMaterial,
    ) {
        let x0 = min_x.clamp(-self.half_w, self.half_w);
        let x1 = max_x.clamp(-self.half_w, self.half_w);
        let z0 = min_z.clamp(-self.half_d, self.half_d);
        let z1 = max_z.clamp(-self.half_d, self.half_d);
        if x1 - x0 < 0.8 || z1 - z0 < 0.8 {
            return;
        }
        let floor_material = floor_material_for(kind, self.spec.archetype);
        self.rooms.push(RoomZone {
            name: name.to_string(),
            kind,
            min_x_m: x0,
            max_x_m: x1,
            min_z_m: z0,
            max_z_m: z1,
            floor_material,
            wall_material: wall_mat,
        });
    }

    /// Emit a partition wall running along X (constant `z`) with doorways and keep-out clipping.
    fn add_wall_x(
        &mut self,
        z: f32,
        x_start: f32,
        x_end: f32,
        doors: &[(f32, f32)],
        is_half_wall: bool,
        material: InteriorMaterial,
    ) {
        let t = PARTITION_THICK_M;
        let z_clamped = z.clamp(-self.half_d + t * 0.5 + 0.01, self.half_d - t * 0.5 - 0.01);
        let a = x_start.min(x_end).clamp(-self.half_w + 0.01, self.half_w - 0.01);
        let b = x_start.max(x_end).clamp(-self.half_w + 0.01, self.half_w - 0.01);
        if b - a < MIN_WALL_SEGMENT_M {
            return;
        }

        let clear_h = self.spec.clear_height_m;
        let wall_h = if is_half_wall {
            HALF_WALL_HEIGHT_M.min((clear_h - 0.1).max(0.5))
        } else {
            clear_h
        };
        let door_h = (MIN_DOORWAY_HEIGHT_M + 0.25)
            .min(clear_h - 0.25)
            .max(MIN_DOORWAY_HEIGHT_M);
        let use_glass_vision = self.style.office_glass_partitions
            && !is_half_wall
            && clear_h > ARCHWAY_CEILING_THRESHOLD_M
            && door_h >= MIN_DOORWAY_HEIGHT_M + 0.05;

        let mut cuts = Vec::new();
        for &(dc, raw_w) in doors {
            let dw = raw_w.max(MIN_DOORWAY_WIDTH_M);
            let d0 = (dc - dw * 0.5).max(a);
            let d1 = (dc + dw * 0.5).min(b);
            if d1 > d0 {
                cuts.push((d0 - DOOR_JAMB_TUCK_M, d1 + DOOR_JAMB_TUCK_M));
                self.doorway_aprons.push(ExclusionBox::from_xz(
                    d0 - DOORWAY_APRON_SIDE_PAD_M,
                    d1 + DOORWAY_APRON_SIDE_PAD_M,
                    z_clamped - DOORWAY_APRON_DEPTH_M,
                    z_clamped + DOORWAY_APRON_DEPTH_M,
                    clear_h,
                ));
                let frame_h = if !is_half_wall && clear_h > ARCHWAY_CEILING_THRESHOLD_M {
                    door_h
                } else {
                    self.wall_top_y()
                };
                self.recorded_doorways.push(RecordedDoorway {
                    axis: WallAxis::AlongX,
                    fixed_coord: z_clamped,
                    span: (d0, d1),
                    clear_h_m: frame_h,
                    is_half_wall,
                });
            }
        }

        let z_min = z_clamped - t * 0.5 - KEEPOUT_EPS_M;
        let z_max = z_clamped + t * 0.5 + KEEPOUT_EPS_M;
        for k in self.keepouts {
            if k.min[2] < z_max && k.max[2] > z_min && k.min[1] < wall_h && k.max[1] > 0.0 {
                cuts.push((k.min[0] - KEEPOUT_EPS_M, k.max[0] + KEEPOUT_EPS_M));
            }
        }
        // Trim T/L/cross junctions against already-emitted perpendicular AlongZ partitions.
        for p in &self.partitions {
            if p.size[0] <= t + 0.01 && p.size[2] > t + 0.01 {
                let (pmin, pmax) = p.aabb();
                if pmin[2] < z_clamped + t * 0.5
                    && pmax[2] > z_clamped - t * 0.5
                    && pmin[1] < wall_h
                    && pmax[1] > 0.0
                {
                    cuts.push((pmin[0], pmax[0]));
                }
            }
        }

        for (seg_a, seg_b) in subtract_intervals((a, b), &cuts) {
            if seg_b - seg_a < MIN_WALL_SEGMENT_M {
                continue;
            }
            let seg_len = seg_b - seg_a;
            let seg_cx = (seg_a + seg_b) * 0.5;
            if use_glass_vision && seg_len >= 1.25 {
                // Solid knee wall + solid upper transom framing a sleek transparent glass vision band!
                self.partitions.push(WallBox {
                    pos: [seg_cx, OFFICE_KNEE_WALL_H_M * 0.5, z_clamped],
                    size: [seg_len, OFFICE_KNEE_WALL_H_M, t],
                    material,
                    collidable: true,
                });
                let transom_h = clear_h - door_h;
                if transom_h >= 0.12 {
                    self.partitions.push(WallBox {
                        pos: [seg_cx, door_h + transom_h * 0.5, z_clamped],
                        size: [seg_len, transom_h, t],
                        material,
                        collidable: true,
                    });
                }
                self.emit_glass_vision_band_x(
                    z_clamped,
                    seg_a,
                    seg_b,
                    OFFICE_KNEE_WALL_H_M,
                    door_h,
                );
                self.partition_runs.push(PartitionRun {
                    axis: WallAxis::AlongX,
                    fixed_coord: z_clamped,
                    span: (seg_a, seg_b),
                    height_m: wall_h,
                    is_half_wall: false,
                    has_glass_panel: true,
                });
            } else {
                self.partitions.push(WallBox {
                    pos: [seg_cx, wall_h * 0.5, z_clamped],
                    size: [seg_len, wall_h, t],
                    material,
                    collidable: true,
                });
                self.partition_runs.push(PartitionRun {
                    axis: WallAxis::AlongX,
                    fixed_coord: z_clamped,
                    span: (seg_a, seg_b),
                    height_m: wall_h,
                    is_half_wall,
                    has_glass_panel: false,
                });
            }
        }

        // Add doorway lintels only when ceiling height exceeds the open-archway threshold.
        if !is_half_wall && clear_h > ARCHWAY_CEILING_THRESHOLD_M {
            let lintel_h = clear_h - door_h;
            if lintel_h >= 0.18 {
                let mut lintel_cuts = Vec::new();
                for k in self.keepouts {
                    if k.min[2] < z_max
                        && k.max[2] > z_min
                        && k.min[1] < clear_h
                        && k.max[1] > door_h
                    {
                        lintel_cuts.push((k.min[0] - KEEPOUT_EPS_M, k.max[0] + KEEPOUT_EPS_M));
                    }
                }
                for &(dc, raw_w) in doors {
                    let dw = raw_w.max(MIN_DOORWAY_WIDTH_M);
                    let d0 = (dc - dw * 0.5).max(a);
                    let d1 = (dc + dw * 0.5).min(b);
                    for (la, lb) in subtract_intervals((d0, d1), &lintel_cuts) {
                        if lb - la >= 0.20 {
                            self.partitions.push(WallBox {
                                pos: [(la + lb) * 0.5, door_h + lintel_h * 0.5, z_clamped],
                                size: [lb - la, lintel_h, t],
                                material,
                                collidable: true,
                            });
                        }
                    }
                }
            }
        }
    }

    /// Emit a partition wall running along Z (constant `x`) with doorways and keep-out clipping.
    fn add_wall_z(
        &mut self,
        x: f32,
        z_start: f32,
        z_end: f32,
        doors: &[(f32, f32)],
        is_half_wall: bool,
        material: InteriorMaterial,
    ) {
        let t = PARTITION_THICK_M;
        let x_clamped = x.clamp(-self.half_w + t * 0.5 + 0.01, self.half_w - t * 0.5 - 0.01);
        let a = z_start.min(z_end).clamp(-self.half_d + 0.01, self.half_d - 0.01);
        let b = z_start.max(z_end).clamp(-self.half_d + 0.01, self.half_d - 0.01);
        if b - a < MIN_WALL_SEGMENT_M {
            return;
        }

        let clear_h = self.spec.clear_height_m;
        let wall_h = if is_half_wall {
            HALF_WALL_HEIGHT_M.min((clear_h - 0.1).max(0.5))
        } else {
            clear_h
        };
        let door_h = (MIN_DOORWAY_HEIGHT_M + 0.25)
            .min(clear_h - 0.25)
            .max(MIN_DOORWAY_HEIGHT_M);
        let use_glass_vision = self.style.office_glass_partitions
            && !is_half_wall
            && clear_h > ARCHWAY_CEILING_THRESHOLD_M
            && door_h >= MIN_DOORWAY_HEIGHT_M + 0.05;

        let mut cuts = Vec::new();
        for &(dc, raw_w) in doors {
            let dw = raw_w.max(MIN_DOORWAY_WIDTH_M);
            let d0 = (dc - dw * 0.5).max(a);
            let d1 = (dc + dw * 0.5).min(b);
            if d1 > d0 {
                cuts.push((d0 - DOOR_JAMB_TUCK_M, d1 + DOOR_JAMB_TUCK_M));
                self.doorway_aprons.push(ExclusionBox::from_xz(
                    x_clamped - DOORWAY_APRON_DEPTH_M,
                    x_clamped + DOORWAY_APRON_DEPTH_M,
                    d0 - DOORWAY_APRON_SIDE_PAD_M,
                    d1 + DOORWAY_APRON_SIDE_PAD_M,
                    clear_h,
                ));
                let frame_h = if !is_half_wall && clear_h > ARCHWAY_CEILING_THRESHOLD_M {
                    door_h
                } else {
                    self.wall_top_y()
                };
                self.recorded_doorways.push(RecordedDoorway {
                    axis: WallAxis::AlongZ,
                    fixed_coord: x_clamped,
                    span: (d0, d1),
                    clear_h_m: frame_h,
                    is_half_wall,
                });
            }
        }

        let x_min = x_clamped - t * 0.5 - KEEPOUT_EPS_M;
        let x_max = x_clamped + t * 0.5 + KEEPOUT_EPS_M;
        for k in self.keepouts {
            if k.min[0] < x_max && k.max[0] > x_min && k.min[1] < wall_h && k.max[1] > 0.0 {
                cuts.push((k.min[2] - KEEPOUT_EPS_M, k.max[2] + KEEPOUT_EPS_M));
            }
        }
        // Trim T/L/cross junctions against already-emitted perpendicular AlongX partitions.
        for p in &self.partitions {
            if p.size[2] <= t + 0.01 && p.size[0] > t + 0.01 {
                let (pmin, pmax) = p.aabb();
                if pmin[0] < x_clamped + t * 0.5
                    && pmax[0] > x_clamped - t * 0.5
                    && pmin[1] < wall_h
                    && pmax[1] > 0.0
                {
                    cuts.push((pmin[2], pmax[2]));
                }
            }
        }

        for (seg_a, seg_b) in subtract_intervals((a, b), &cuts) {
            if seg_b - seg_a < MIN_WALL_SEGMENT_M {
                continue;
            }
            let seg_len = seg_b - seg_a;
            let seg_cz = (seg_a + seg_b) * 0.5;
            if use_glass_vision && seg_len >= 1.25 {
                self.partitions.push(WallBox {
                    pos: [x_clamped, OFFICE_KNEE_WALL_H_M * 0.5, seg_cz],
                    size: [t, OFFICE_KNEE_WALL_H_M, seg_len],
                    material,
                    collidable: true,
                });
                let transom_h = clear_h - door_h;
                if transom_h >= 0.12 {
                    self.partitions.push(WallBox {
                        pos: [x_clamped, door_h + transom_h * 0.5, seg_cz],
                        size: [t, transom_h, seg_len],
                        material,
                        collidable: true,
                    });
                }
                self.emit_glass_vision_band_z(
                    x_clamped,
                    seg_a,
                    seg_b,
                    OFFICE_KNEE_WALL_H_M,
                    door_h,
                );
                self.partition_runs.push(PartitionRun {
                    axis: WallAxis::AlongZ,
                    fixed_coord: x_clamped,
                    span: (seg_a, seg_b),
                    height_m: wall_h,
                    is_half_wall: false,
                    has_glass_panel: true,
                });
            } else {
                self.partitions.push(WallBox {
                    pos: [x_clamped, wall_h * 0.5, seg_cz],
                    size: [t, wall_h, seg_len],
                    material,
                    collidable: true,
                });
                self.partition_runs.push(PartitionRun {
                    axis: WallAxis::AlongZ,
                    fixed_coord: x_clamped,
                    span: (seg_a, seg_b),
                    height_m: wall_h,
                    is_half_wall,
                    has_glass_panel: false,
                });
            }
        }

        if !is_half_wall && clear_h > ARCHWAY_CEILING_THRESHOLD_M {
            let lintel_h = clear_h - door_h;
            if lintel_h >= 0.18 {
                let mut lintel_cuts = Vec::new();
                for k in self.keepouts {
                    if k.min[0] < x_max
                        && k.max[0] > x_min
                        && k.min[1] < clear_h
                        && k.max[1] > door_h
                    {
                        lintel_cuts.push((k.min[2] - KEEPOUT_EPS_M, k.max[2] + KEEPOUT_EPS_M));
                    }
                }
                for &(dc, raw_w) in doors {
                    let dw = raw_w.max(MIN_DOORWAY_WIDTH_M);
                    let d0 = (dc - dw * 0.5).max(a);
                    let d1 = (dc + dw * 0.5).min(b);
                    for (la, lb) in subtract_intervals((d0, d1), &lintel_cuts) {
                        if lb - la >= 0.20 {
                            self.partitions.push(WallBox {
                                pos: [x_clamped, door_h + lintel_h * 0.5, (la + lb) * 0.5],
                                size: [t, lintel_h, lb - la],
                                material,
                                collidable: true,
                            });
                        }
                    }
                }
            }
        }
    }

    fn emit_glass_vision_band_x(&mut self, z: f32, x0: f32, x1: f32, y0: f32, y1: f32) {
        let len = x1 - x0;
        let band_h = y1 - y0;
        if len < 0.6 || band_h < 0.4 {
            return;
        }
        let frame_mat = InteriorMaterial::SteelDark;
        let cx = (x0 + x1) * 0.5;
        let cy = (y0 + y1) * 0.5;
        // Sill & head rails spanning the partition thickness cleanly.
        self.push_trim_box(cx, y0 + 0.025, z, len, 0.05, PARTITION_THICK_M + 0.03, frame_mat);
        self.push_trim_box(cx, y1 - 0.025, z, len, 0.05, PARTITION_THICK_M + 0.03, frame_mat);
        // End jamb posts + evenly spaced interior mullions (~1.1 m spacing).
        let bays = (len / 1.15).round().clamp(1.0, 5.0) as usize;
        for i in 0..=bays {
            let mx = x0 + len * (i as f32 / bays as f32);
            let mx_clamped = mx.clamp(x0 + 0.03, x1 - 0.03);
            self.push_trim_box(
                mx_clamped,
                cy,
                z,
                0.055,
                band_h,
                PARTITION_THICK_M + 0.015,
                frame_mat,
            );
        }
        // Sleek glazing pane centered inside the mullions.
        self.push_trim_box(
            cx,
            cy,
            z,
            (len - 0.08).max(0.2),
            (band_h - 0.08).max(0.2),
            0.036,
            InteriorMaterial::GlassCyan,
        );
    }

    fn emit_glass_vision_band_z(&mut self, x: f32, z0: f32, z1: f32, y0: f32, y1: f32) {
        let len = z1 - z0;
        let band_h = y1 - y0;
        if len < 0.6 || band_h < 0.4 {
            return;
        }
        let frame_mat = InteriorMaterial::SteelDark;
        let cz = (z0 + z1) * 0.5;
        let cy = (y0 + y1) * 0.5;
        self.push_trim_box(x, y0 + 0.025, cz, PARTITION_THICK_M + 0.03, 0.05, len, frame_mat);
        self.push_trim_box(x, y1 - 0.025, cz, PARTITION_THICK_M + 0.03, 0.05, len, frame_mat);
        let bays = (len / 1.15).round().clamp(1.0, 5.0) as usize;
        for i in 0..=bays {
            let mz = z0 + len * (i as f32 / bays as f32);
            let mz_clamped = mz.clamp(z0 + 0.03, z1 - 0.03);
            self.push_trim_box(
                x,
                cy,
                mz_clamped,
                PARTITION_THICK_M + 0.015,
                band_h,
                0.055,
                frame_mat,
            );
        }
        self.push_trim_box(
            x,
            cy,
            cz,
            0.036,
            (band_h - 0.08).max(0.2),
            (len - 0.08).max(0.2),
            InteriorMaterial::GlassCyan,
        );
    }

    fn finish(mut self) -> FloorplanLayout {
        let mut floor_patches = Vec::with_capacity(self.rooms.len() + 6);
        let active_floor_cutouts: Vec<ExclusionBox> = self
            .spec
            .floor_cutouts
            .iter()
            .copied()
            .filter(|ex| ex.min[1] <= FLOOR_INLAY_THICK_M + 0.05)
            .collect();
        let inset = WALL_MARGIN_M * 0.5;
        for room in &self.rooms {
            let x0 = (room.min_x_m + inset).max(-self.half_w + 0.01);
            let x1 = (room.max_x_m - inset).min(self.half_w - 0.01);
            let z0 = (room.min_z_m + inset).max(-self.half_d + 0.01);
            let z1 = (room.max_z_m - inset).min(self.half_d - 0.01);
            for (px0, px1, pz0, pz1) in
                subtract_rect_exclusions((x0, x1, z0, z1), &active_floor_cutouts)
            {
                let w = px1 - px0;
                let d = pz1 - pz0;
                if w >= 0.2 && d >= 0.2 {
                    floor_patches.push(FloorPatch {
                        pos: [(px0 + px1) * 0.5, FLOOR_INLAY_Y_M, (pz0 + pz1) * 0.5],
                        size: [w, FLOOR_INLAY_THICK_M, d],
                        material: room.floor_material,
                    });
                }
            }
        }
        if let Some((cx0, cx1, cz0, cz1, mat)) = self.central_floor_fill {
            // Extend to meet the surrounding inset room patches edge-to-edge with zero gap or overlap.
            let x0 = (cx0 - inset).max(-self.half_w + 0.01);
            let x1 = (cx1 + inset).min(self.half_w - 0.01);
            let z0 = (cz0 - inset).max(-self.half_d + 0.01);
            let z1 = (cz1 + inset).min(self.half_d - 0.01);
            if x1 > x0 && z1 > z0 {
                for (px0, px1, pz0, pz1) in
                    subtract_rect_exclusions((x0, x1, z0, z1), &active_floor_cutouts)
                {
                    let w = px1 - px0;
                    let d = pz1 - pz0;
                    if w >= 0.05 && d >= 0.05 {
                        floor_patches.push(FloorPatch {
                            pos: [(px0 + px1) * 0.5, FLOOR_INLAY_Y_M, (pz0 + pz1) * 0.5],
                            size: [w, FLOOR_INLAY_THICK_M, d],
                            material: mat,
                        });
                    }
                }
            }
        }

        self.emit_architectural_finishes(&mut floor_patches);

        FloorplanLayout {
            rooms: self.rooms,
            partitions: self.partitions,
            floor_patches,
            doorway_aprons: self.doorway_aprons,
            arch_trim: self.arch_trim,
            decor_placements: self.decor_placements,
            faux_windows: self.faux_windows,
        }
    }

    fn emit_architectural_finishes(&mut self, floor_patches: &mut Vec<FloorPatch>) {
        self.emit_perimeter_wall_liners();
        self.emit_ceiling_and_beams();
        self.emit_perimeter_molding_and_dado();
        self.emit_partition_molding();
        self.emit_room_wall_treatments();
        self.emit_doorway_casings();
        self.emit_wall_decor();
        self.emit_welcome_mat_and_thresholds(floor_patches);
    }

    /// Collect custom exclusion 1D cuts along X for a slab occupying `[z_min, z_max]` × `[y_min, y_max]`.
    fn custom_cuts_x(&self, z_min: f32, z_max: f32, y_min: f32, y_max: f32) -> Vec<(f32, f32)> {
        self.custom_exclusions()
            .iter()
            .filter(|ex| {
                ex.min[2] < z_max && ex.max[2] > z_min && ex.min[1] < y_max && ex.max[1] > y_min
            })
            .map(|ex| (ex.min[0] - KEEPOUT_EPS_M, ex.max[0] + KEEPOUT_EPS_M))
            .collect()
    }

    /// Collect custom exclusion 1D cuts along Z for a slab occupying `[x_min, x_max]` × `[y_min, y_max]`.
    fn custom_cuts_z(&self, x_min: f32, x_max: f32, y_min: f32, y_max: f32) -> Vec<(f32, f32)> {
        self.custom_exclusions()
            .iter()
            .filter(|ex| {
                ex.min[0] < x_max && ex.max[0] > x_min && ex.min[1] < y_max && ex.max[1] > y_min
            })
            .map(|ex| (ex.min[2] - KEEPOUT_EPS_M, ex.max[2] + KEEPOUT_EPS_M))
            .collect()
    }

    /// Collect ceiling-level 1D cuts along X combining custom exclusions and open `floor_cutouts`.
    fn ceiling_cuts_x(&self, z_min: f32, z_max: f32, y_min: f32, y_max: f32) -> Vec<(f32, f32)> {
        let mut cuts = self.custom_cuts_x(z_min, z_max, y_min, y_max);
        for ex in &self.spec.floor_cutouts {
            if ex.min[2] < z_max && ex.max[2] > z_min && ex.min[1] < y_max && ex.max[1] > y_min {
                cuts.push((ex.min[0] - KEEPOUT_EPS_M, ex.max[0] + KEEPOUT_EPS_M));
            }
        }
        cuts
    }

    /// Collect ceiling-level 1D cuts along Z combining custom exclusions and open `floor_cutouts`.
    fn ceiling_cuts_z(&self, x_min: f32, x_max: f32, y_min: f32, y_max: f32) -> Vec<(f32, f32)> {
        let mut cuts = self.custom_cuts_z(x_min, x_max, y_min, y_max);
        for ex in &self.spec.floor_cutouts {
            if ex.min[0] < x_max && ex.max[0] > x_min && ex.min[1] < y_max && ex.max[1] > y_min {
                cuts.push((ex.min[2] - KEEPOUT_EPS_M, ex.max[2] + KEEPOUT_EPS_M));
            }
        }
        cuts
    }

    /// Effective `+Z` front doorway opening half-width and height clamped to interior bounds.
    fn front_door_opening(&self) -> (f32, f32) {
        let half_dw = (self.spec.door_w_m.max(MIN_DOORWAY_WIDTH_M) * 0.5)
            .min(self.half_w - 0.25)
            .max(0.5);
        let dh = self.spec.door_h_m.min(self.wall_top_y()).max(1.8);
        (half_dw, dh)
    }

    /// Thin finished interior wall liners (`0.03 m`, `collidable: false`) on all 4 perimeter walls,
    /// cleanly clipped around the `+Z` front doorway, `-X` ferret vent, and custom exclusions.
    fn emit_perimeter_wall_liners(&mut self) {
        if self.style.skip_upper_wall_liner {
            return;
        }
        let hw = self.half_w;
        let hd = self.half_d;
        let top_y = self.wall_top_y();
        let t = WALL_LINER_THICK_M;
        let off = WALL_LINER_INSET_M + t * 0.5;
        let x_span = (-hw + WALL_LINER_INSET_M, hw - WALL_LINER_INSET_M);
        let z_span = (-hd + off + t * 0.5, hd - off - t * 0.5);

        // 1. Back wall (-Z): feature accent wall.
        let back_z = -hd + off;
        let back_cuts = self.custom_cuts_x(back_z - t, back_z + t, 0.0, top_y);
        for (a, b) in subtract_intervals(x_span, &back_cuts) {
            if b - a >= 0.15 {
                self.push_trim_box((a + b) * 0.5, top_y * 0.5, back_z, b - a, top_y, t, self.style.accent_wall);
            }
        }

        // 2. Front wall (+Z): clipped around front doorway opening + header above door.
        let front_z = hd - off;
        let (door_hw, door_h) = self.front_door_opening();
        let mut front_cuts = self.custom_cuts_x(front_z - t, front_z + t, 0.0, top_y);
        front_cuts.push((-door_hw, door_hw));
        for (a, b) in subtract_intervals(x_span, &front_cuts) {
            if b - a >= 0.15 {
                self.push_trim_box((a + b) * 0.5, top_y * 0.5, front_z, b - a, top_y, t, self.style.wall_liner);
            }
        }
        let header_h = top_y - door_h;
        if header_h >= 0.10 {
            let h_cuts = self.custom_cuts_x(front_z - t, front_z + t, door_h, top_y);
            for (a, b) in subtract_intervals((-door_hw, door_hw), &h_cuts) {
                if b - a >= 0.15 {
                    self.push_trim_box(
                        (a + b) * 0.5,
                        door_h + header_h * 0.5,
                        front_z,
                        b - a,
                        header_h,
                        t,
                        self.style.wall_liner,
                    );
                }
            }
        }

        // 3. Left wall (-X): clipped around optional -X ferret vent opening + upper band above vent.
        let left_x = -hw + off;
        let mut left_cuts = self.custom_cuts_z(left_x - t, left_x + t, 0.0, top_y);
        if self.spec.has_left_vent {
            left_cuts.push((-VENT_OPENING_HALF_Z_M, VENT_OPENING_HALF_Z_M));
        }
        for (a, b) in subtract_intervals(z_span, &left_cuts) {
            if b - a >= 0.15 {
                self.push_trim_box(left_x, top_y * 0.5, (a + b) * 0.5, t, top_y, b - a, self.style.wall_liner);
            }
        }
        if self.spec.has_left_vent && top_y > VENT_OPENING_TOP_Y_M + 0.12 {
            let above_h = top_y - VENT_OPENING_TOP_Y_M;
            let v_span = (
                (-VENT_OPENING_HALF_Z_M).max(z_span.0),
                VENT_OPENING_HALF_Z_M.min(z_span.1),
            );
            let v_cuts = self.custom_cuts_z(left_x - t, left_x + t, VENT_OPENING_TOP_Y_M, top_y);
            for (a, b) in subtract_intervals(v_span, &v_cuts) {
                if b - a >= 0.15 {
                    self.push_trim_box(
                        left_x,
                        VENT_OPENING_TOP_Y_M + above_h * 0.5,
                        (a + b) * 0.5,
                        t,
                        above_h,
                        b - a,
                        self.style.wall_liner,
                    );
                }
            }
        }

        // 4. Right wall (+X).
        let right_x = hw - off;
        let right_cuts = self.custom_cuts_z(right_x - t, right_x + t, 0.0, top_y);
        for (a, b) in subtract_intervals(z_span, &right_cuts) {
            if b - a >= 0.15 {
                self.push_trim_box(right_x, top_y * 0.5, (a + b) * 0.5, t, top_y, b - a, self.style.wall_liner);
            }
        }
    }

    /// Finished ceiling plane + exposed timber rafters or acoustic ceiling grid ribs.
    fn emit_ceiling_and_beams(&mut self) {
        let hw = self.half_w;
        let hd = self.half_d;
        let top_y = self.wall_top_y();
        let ceil_cy = top_y + CEILING_LINER_THICK_M * 0.5;
        let span_x = (-hw + 0.015, hw - 0.015);
        let span_z = (-hd + 0.015, hd - 0.015);

        // Emit ceiling liner strips clipped around tall custom exclusions AND full-height shaft cutouts.
        if self.spec.archetype != BuildingArchetype::BotanicalConservatory {
            let mut ceil_ex: Vec<&ExclusionBox> = self
                .custom_exclusions()
                .iter()
                .filter(|ex| ex.max[1] > top_y - 0.05)
                .collect();
            ceil_ex.extend(
                self.spec
                    .floor_cutouts
                    .iter()
                    .filter(|ex| ex.max[1] > top_y - 0.05),
            );
            if ceil_ex.is_empty() {
                self.push_trim_box(
                    0.0,
                    ceil_cy,
                    0.0,
                    span_x.1 - span_x.0,
                    CEILING_LINER_THICK_M,
                    span_z.1 - span_z.0,
                    self.style.ceiling_mat,
                );
            } else {
                // Split ceiling into Z bands around tall exclusions, then clip X per band.
                let mut z_breaks = vec![span_z.0, span_z.1];
                for ex in &ceil_ex {
                    let z0 = (ex.min[2] - KEEPOUT_EPS_M).clamp(span_z.0, span_z.1);
                    let z1 = (ex.max[2] + KEEPOUT_EPS_M).clamp(span_z.0, span_z.1);
                    z_breaks.push(z0);
                    z_breaks.push(z1);
                }
                z_breaks.sort_by(|a, b| a.total_cmp(b));
                for w in z_breaks.windows(2) {
                    let (za, zb) = (w[0], w[1]);
                    if zb - za < 0.12 {
                        continue;
                    }
                    let x_cuts = self.ceiling_cuts_x(za, zb, top_y - 0.05, self.spec.clear_height_m);
                    for (xa, xb) in subtract_intervals(span_x, &x_cuts) {
                        if xb - xa >= 0.12 {
                            self.push_trim_box(
                                (xa + xb) * 0.5,
                                ceil_cy,
                                (za + zb) * 0.5,
                                xb - xa,
                                CEILING_LINER_THICK_M,
                                zb - za,
                                self.style.ceiling_mat,
                            );
                        }
                    }
                }
            }
        }

        // Exposed timber ceiling beams or modern acoustic ceiling grid ribs, clipped against both
        // custom exclusions and stairwell `floor_cutouts`. Crossing members are offset slightly
        // in Y so top/bottom faces never coplanarly Z-fight.
        match self.style.ceiling_beams {
            CeilingBeamStyle::None => {}
            CeilingBeamStyle::TimberRafters(beam_mat) => {
                let beam_h = if self.spec.clear_height_m <= ARCHWAY_CEILING_THRESHOLD_M {
                    0.12
                } else {
                    0.18
                };
                let beam_w = 0.16;
                let beam_y = top_y - beam_h * 0.5;
                let spine_h = beam_h + 0.012;
                let spine_y = top_y - 0.003 - spine_h * 0.5;
                let inner_w = self.spec.inner_width_m();
                let inner_d = self.spec.inner_depth_m();
                let x_trim = (-hw + 0.04, hw - 0.04);
                let z_trim = (-hd + 0.04, hd - 0.04);

                if inner_d >= inner_w {
                    // Cross-beams running along X, spaced along Z.
                    let count = (inner_d / 2.75).round().clamp(2.0, 7.0) as usize;
                    for i in 1..=count {
                        let f = i as f32 / (count as f32 + 1.0);
                        let bz = -hd + inner_d * f;
                        let cuts = self.ceiling_cuts_x(bz - beam_w * 0.6, bz + beam_w * 0.6, top_y - beam_h, top_y);
                        for (xa, xb) in subtract_intervals(x_trim, &cuts) {
                            if xb - xa >= 0.4 {
                                self.push_trim_box((xa + xb) * 0.5, beam_y, bz, xb - xa, beam_h, beam_w, beam_mat);
                            }
                        }
                    }
                    // Center spine beam along Z in tall rooms (offset in Y to prevent Z-fighting).
                    if self.spec.clear_height_m >= 4.0 {
                        let cuts = self.ceiling_cuts_z(-beam_w, beam_w, top_y - spine_h - 0.003, top_y);
                        for (za, zb) in subtract_intervals(z_trim, &cuts) {
                            if zb - za >= 0.5 {
                                self.push_trim_box(0.0, spine_y, (za + zb) * 0.5, beam_w * 1.15, spine_h, zb - za, beam_mat);
                            }
                        }
                    }
                } else {
                    // Cross-beams running along Z, spaced along X.
                    let count = (inner_w / 2.75).round().clamp(2.0, 7.0) as usize;
                    for i in 1..=count {
                        let f = i as f32 / (count as f32 + 1.0);
                        let bx = -hw + inner_w * f;
                        let cuts = self.ceiling_cuts_z(bx - beam_w * 0.6, bx + beam_w * 0.6, top_y - beam_h, top_y);
                        for (za, zb) in subtract_intervals(z_trim, &cuts) {
                            if zb - za >= 0.4 {
                                self.push_trim_box(bx, beam_y, (za + zb) * 0.5, beam_w, beam_h, zb - za, beam_mat);
                            }
                        }
                    }
                    if self.spec.clear_height_m >= 4.0 {
                        let cuts = self.ceiling_cuts_x(-beam_w, beam_w, top_y - spine_h - 0.003, top_y);
                        for (xa, xb) in subtract_intervals(x_trim, &cuts) {
                            if xb - xa >= 0.5 {
                                self.push_trim_box((xa + xb) * 0.5, spine_y, 0.0, xb - xa, spine_h, beam_w * 1.15, beam_mat);
                            }
                        }
                    }
                }
            }
            CeilingBeamStyle::AcousticGrid(rib_mat) => {
                let rib_h = 0.055;
                let rib_w = 0.065;
                let rib_y_x = top_y - rib_h * 0.5;
                let rib_y_z = rib_y_x - 0.003;
                let inner_w = self.spec.inner_width_m();
                let inner_d = self.spec.inner_depth_m();
                let x_trim = (-hw + 0.05, hw - 0.05);
                let z_trim = (-hd + 0.05, hd - 0.05);

                let z_lines = (inner_d / 3.4).round().clamp(1.0, 5.0) as usize;
                for i in 1..=z_lines {
                    let bz = -hd + inner_d * (i as f32 / (z_lines as f32 + 1.0));
                    let cuts = self.ceiling_cuts_x(bz - rib_w, bz + rib_w, top_y - rib_h, top_y);
                    for (xa, xb) in subtract_intervals(x_trim, &cuts) {
                        if xb - xa >= 0.4 {
                            self.push_trim_box((xa + xb) * 0.5, rib_y_x, bz, xb - xa, rib_h, rib_w, rib_mat);
                        }
                    }
                }
                let x_lines = (inner_w / 3.4).round().clamp(1.0, 5.0) as usize;
                for i in 1..=x_lines {
                    let bx = -hw + inner_w * (i as f32 / (x_lines as f32 + 1.0));
                    let cuts = self.ceiling_cuts_z(bx - rib_w, bx + rib_w, top_y - rib_h - 0.003, top_y);
                    for (za, zb) in subtract_intervals(z_trim, &cuts) {
                        if zb - za >= 0.4 {
                            self.push_trim_box(bx, rib_y_z, (za + zb) * 0.5, rib_w, rib_h, zb - za, rib_mat);
                        }
                    }
                }
            }
        }
    }

    /// Baseboards (`0.14 m` H × `0.028 m` D -> `[0.028, 0.056]`), crown molding
    /// (`0.11 m` H × `0.030 m` D -> `[0.028, 0.058]`), and archetype lower wainscoting/dado
    /// (`0.016 m` D -> `[0.028, 0.044]`) seated strictly in front of wall liners (`[0.008, 0.028]`)
    /// and cut wherever perpendicular interior partitions meet perimeter walls.
    fn emit_perimeter_molding_and_dado(&mut self) {
        let hw = self.half_w;
        let hd = self.half_d;
        let top_y = self.wall_top_y();
        let trim = self.style.trim_mat;
        let (door_hw, door_h) = self.front_door_opening();

        let bb_y = BASEBOARD_HEIGHT_M * 0.5;
        let bb_off = WALL_LINER_INNER_FACE_M + BASEBOARD_DEPTH_M * 0.5;
        let cr_y = top_y - CROWN_HEIGHT_M * 0.5;
        let cr_off = WALL_LINER_INNER_FACE_M + CROWN_DEPTH_M * 0.5;
        let dado_off = WALL_LINER_INNER_FACE_M + DADO_THICK_M * 0.5;
        let chair_rail_d = DADO_THICK_M + 0.012;
        let chair_rail_off = WALL_LINER_INNER_FACE_M + chair_rail_d * 0.5;
        let x_span = (-hw + WALL_LINER_INNER_FACE_M, hw - WALL_LINER_INNER_FACE_M);
        let z_span = (
            -hd + WALL_LINER_INNER_FACE_M + CROWN_DEPTH_M,
            hd - WALL_LINER_INNER_FACE_M - CROWN_DEPTH_M,
        );
        let part_half_t = PARTITION_THICK_M * 0.5 + 0.03;

        // Horizontal wall moldings (-Z and +Z).
        for &(is_front, wall_z, dir_in) in &[
            (false, -hd, 1.0_f32),
            (true, hd, -1.0_f32),
        ] {
            let bz = wall_z + dir_in * bb_off;
            let mut bb_cuts = self.custom_cuts_x(bz - BASEBOARD_DEPTH_M, bz + BASEBOARD_DEPTH_M, 0.0, BASEBOARD_HEIGHT_M);
            if is_front {
                bb_cuts.push((-door_hw - DOOR_CASING_WIDTH_M, door_hw + DOOR_CASING_WIDTH_M));
            }
            let cz = wall_z + dir_in * cr_off;
            let mut cr_cuts = self.custom_cuts_x(cz - CROWN_DEPTH_M, cz + CROWN_DEPTH_M, top_y - CROWN_HEIGHT_M, top_y);
            if is_front && door_h >= top_y - CROWN_HEIGHT_M - 0.04 {
                cr_cuts.push((-door_hw, door_hw));
            }
            for run in &self.partition_runs {
                if run.axis == WallAxis::AlongZ
                    && run.span.0 <= wall_z + 0.25
                    && run.span.1 >= wall_z - 0.25
                {
                    let c = (run.fixed_coord - part_half_t, run.fixed_coord + part_half_t);
                    bb_cuts.push(c);
                    if !run.is_half_wall {
                        cr_cuts.push(c);
                    }
                }
            }
            for (a, b) in subtract_intervals(x_span, &bb_cuts) {
                if b - a >= 0.15 {
                    self.push_trim_box((a + b) * 0.5, bb_y, bz, b - a, BASEBOARD_HEIGHT_M, BASEBOARD_DEPTH_M, trim);
                }
            }
            for (a, b) in subtract_intervals(x_span, &cr_cuts) {
                if b - a >= 0.15 {
                    self.push_trim_box((a + b) * 0.5, cr_y, cz, b - a, CROWN_HEIGHT_M, CROWN_DEPTH_M, trim);
                }
            }

            if let Some((dado_mat, dado_h)) = self.style.dado {
                let d_h = (dado_h - BASEBOARD_HEIGHT_M).max(0.20);
                let dz = wall_z + dir_in * dado_off;
                let rail_z = wall_z + dir_in * chair_rail_off;
                let mut d_cuts = self.custom_cuts_x(dz - 0.03, dz + 0.03, BASEBOARD_HEIGHT_M, dado_h + 0.06);
                if is_front {
                    d_cuts.push((-door_hw - DOOR_CASING_WIDTH_M, door_hw + DOOR_CASING_WIDTH_M));
                }
                for run in &self.partition_runs {
                    if run.axis == WallAxis::AlongZ
                        && run.span.0 <= wall_z + 0.25
                        && run.span.1 >= wall_z - 0.25
                    {
                        d_cuts.push((run.fixed_coord - part_half_t, run.fixed_coord + part_half_t));
                    }
                }
                // Exclude bathroom/kitchen segments that receive specialized tile wall treatments.
                for r in &self.rooms {
                    if matches!(r.kind, RoomKind::Bathroom | RoomKind::LockerRoom | RoomKind::Kitchen)
                        && ((is_front && (r.max_z_m - hd).abs() < 0.25)
                            || (!is_front && (r.min_z_m + hd).abs() < 0.25))
                    {
                        d_cuts.push((r.min_x_m, r.max_x_m));
                    }
                }
                for (a, b) in subtract_intervals(x_span, &d_cuts) {
                    if b - a >= 0.20 {
                        self.push_trim_box((a + b) * 0.5, BASEBOARD_HEIGHT_M + d_h * 0.5, dz, b - a, d_h, DADO_THICK_M, dado_mat);
                        self.push_trim_box((a + b) * 0.5, dado_h + 0.022, rail_z, b - a, 0.044, chair_rail_d, trim);
                    }
                }
            }
        }

        // Side walls (-X and +X).
        for &(is_left, wall_x, dir_in) in &[
            (true, -hw, 1.0_f32),
            (false, hw, -1.0_f32),
        ] {
            let bx = wall_x + dir_in * bb_off;
            let mut bb_cuts = self.custom_cuts_z(bx - BASEBOARD_DEPTH_M, bx + BASEBOARD_DEPTH_M, 0.0, BASEBOARD_HEIGHT_M);
            if is_left && self.spec.has_left_vent {
                bb_cuts.push((-VENT_OPENING_HALF_Z_M, VENT_OPENING_HALF_Z_M));
            }
            let cx = wall_x + dir_in * cr_off;
            let mut cr_cuts = self.custom_cuts_z(cx - CROWN_DEPTH_M, cx + CROWN_DEPTH_M, top_y - CROWN_HEIGHT_M, top_y);
            for run in &self.partition_runs {
                if run.axis == WallAxis::AlongX
                    && run.span.0 <= wall_x + 0.25
                    && run.span.1 >= wall_x - 0.25
                {
                    let c = (run.fixed_coord - part_half_t, run.fixed_coord + part_half_t);
                    bb_cuts.push(c);
                    if !run.is_half_wall {
                        cr_cuts.push(c);
                    }
                }
            }
            for (a, b) in subtract_intervals(z_span, &bb_cuts) {
                if b - a >= 0.15 {
                    self.push_trim_box(bx, bb_y, (a + b) * 0.5, BASEBOARD_DEPTH_M, BASEBOARD_HEIGHT_M, b - a, trim);
                }
            }
            for (a, b) in subtract_intervals(z_span, &cr_cuts) {
                if b - a >= 0.15 {
                    self.push_trim_box(cx, cr_y, (a + b) * 0.5, CROWN_DEPTH_M, CROWN_HEIGHT_M, b - a, trim);
                }
            }

            if let Some((dado_mat, dado_h)) = self.style.dado {
                let d_h = (dado_h - BASEBOARD_HEIGHT_M).max(0.20);
                let dx = wall_x + dir_in * dado_off;
                let rail_x = wall_x + dir_in * chair_rail_off;
                let mut d_cuts = self.custom_cuts_z(dx - 0.03, dx + 0.03, BASEBOARD_HEIGHT_M, dado_h + 0.06);
                if is_left && self.spec.has_left_vent {
                    d_cuts.push((-VENT_OPENING_HALF_Z_M, VENT_OPENING_HALF_Z_M));
                }
                for run in &self.partition_runs {
                    if run.axis == WallAxis::AlongX
                        && run.span.0 <= wall_x + 0.25
                        && run.span.1 >= wall_x - 0.25
                    {
                        d_cuts.push((run.fixed_coord - part_half_t, run.fixed_coord + part_half_t));
                    }
                }
                for r in &self.rooms {
                    if matches!(r.kind, RoomKind::Bathroom | RoomKind::LockerRoom | RoomKind::Kitchen)
                        && ((is_left && (r.min_x_m + hw).abs() < 0.25)
                            || (!is_left && (r.max_x_m - hw).abs() < 0.25))
                    {
                        d_cuts.push((r.min_z_m, r.max_z_m));
                    }
                }
                for (a, b) in subtract_intervals(z_span, &d_cuts) {
                    if b - a >= 0.20 {
                        self.push_trim_box(dx, BASEBOARD_HEIGHT_M + d_h * 0.5, (a + b) * 0.5, DADO_THICK_M, d_h, b - a, dado_mat);
                        self.push_trim_box(rail_x, dado_h + 0.022, (a + b) * 0.5, chair_rail_d, 0.044, b - a, trim);
                    }
                }
            }
        }
    }

    /// Baseboards, continuous crown molding (including over doorway lintels), and half-wall top caps.
    fn emit_partition_molding(&mut self) {
        let top_y = self.wall_top_y();
        let trim = self.style.trim_mat;
        let runs = self.partition_runs.clone();
        let bb_d = PARTITION_THICK_M + 0.045;
        let cr_d = PARTITION_THICK_M + 0.06;

        for run in runs {
            let len = run.span.1 - run.span.0;
            if len < 0.25 {
                continue;
            }
            let mid = (run.span.0 + run.span.1) * 0.5;

            match run.axis {
                WallAxis::AlongX => {
                    self.push_trim_box_checked(mid, BASEBOARD_HEIGHT_M * 0.5, run.fixed_coord, len, BASEBOARD_HEIGHT_M, bb_d, trim);
                    if run.is_half_wall {
                        self.push_trim_box_checked(
                            mid,
                            run.height_m + 0.022,
                            run.fixed_coord,
                            len,
                            0.044,
                            PARTITION_THICK_M + 0.07,
                            trim,
                        );
                    } else {
                        self.push_trim_box_checked(mid, top_y - CROWN_HEIGHT_M * 0.5, run.fixed_coord, len, CROWN_HEIGHT_M, cr_d, trim);
                    }
                }
                WallAxis::AlongZ => {
                    self.push_trim_box_checked(run.fixed_coord, BASEBOARD_HEIGHT_M * 0.5, mid, bb_d, BASEBOARD_HEIGHT_M, len, trim);
                    if run.is_half_wall {
                        self.push_trim_box_checked(
                            run.fixed_coord,
                            run.height_m + 0.022,
                            mid,
                            PARTITION_THICK_M + 0.07,
                            0.044,
                            len,
                            trim,
                        );
                    } else {
                        self.push_trim_box_checked(run.fixed_coord, top_y - CROWN_HEIGHT_M * 0.5, mid, cr_d, CROWN_HEIGHT_M, len, trim);
                    }
                }
            }
        }

        // Bridge crown molding cleanly across interior doorway lintels so ceiling trim runs edge-to-edge.
        if self.spec.clear_height_m > ARCHWAY_CEILING_THRESHOLD_M {
            let doorways = self.recorded_doorways.clone();
            for dw in doorways {
                if dw.is_half_wall {
                    continue;
                }
                let span_len = dw.span.1 - dw.span.0;
                if span_len < 0.20 {
                    continue;
                }
                let mid = (dw.span.0 + dw.span.1) * 0.5;
                match dw.axis {
                    WallAxis::AlongX => {
                        self.push_trim_box_checked(mid, top_y - CROWN_HEIGHT_M * 0.5, dw.fixed_coord, span_len, CROWN_HEIGHT_M, cr_d, trim);
                    }
                    WallAxis::AlongZ => {
                        self.push_trim_box_checked(dw.fixed_coord, top_y - CROWN_HEIGHT_M * 0.5, mid, cr_d, CROWN_HEIGHT_M, span_len, trim);
                    }
                }
            }
        }
    }

    /// Bathroom `BathroomTile` lower wall surround (`1.30 m` tall + crisp trim cap) and
    /// Kitchen `CeramicTile` backsplash band (`0.85..1.50 m` + edge trim).
    fn emit_room_wall_treatments(&mut self) {
        let hw = self.half_w;
        let hd = self.half_d;
        let (door_hw, _) = self.front_door_opening();
        let tile_off = WALL_LINER_INNER_FACE_M + DADO_THICK_M * 0.5;
        let tile_cap_d = DADO_THICK_M + 0.010;
        let tile_cap_off = WALL_LINER_INNER_FACE_M + tile_cap_d * 0.5;
        let part_half_t = PARTITION_THICK_M * 0.5 + 0.03;
        let rooms = self.rooms.clone();

        for room in &rooms {
            let (y0, y1, tile_mat, cap_mat) = match room.kind {
                RoomKind::Bathroom | RoomKind::LockerRoom => (
                    BASEBOARD_HEIGHT_M,
                    1.30_f32.min(self.wall_top_y() - 0.15),
                    InteriorMaterial::BathroomTile,
                    InteriorMaterial::PorcelainWhite,
                ),
                RoomKind::Kitchen | RoomKind::BreakRoom => (
                    0.85,
                    1.50_f32.min(self.wall_top_y() - 0.15),
                    InteriorMaterial::CeramicTile,
                    InteriorMaterial::BrassTrim,
                ),
                _ => continue,
            };
            let band_h = y1 - y0;
            if band_h < 0.25 {
                continue;
            }
            let cy = (y0 + y1) * 0.5;

            // Back perimeter (-Z)
            if (room.min_z_m + hd).abs() < 0.25 {
                let z = -hd + tile_off;
                let cap_z = -hd + tile_cap_off;
                let mut cuts = self.custom_cuts_x(z - 0.03, z + 0.03, y0, y1 + 0.05);
                for run in &self.partition_runs {
                    if run.axis == WallAxis::AlongZ && run.span.0 <= -hd + 0.25 {
                        cuts.push((run.fixed_coord - part_half_t, run.fixed_coord + part_half_t));
                    }
                }
                for (a, b) in subtract_intervals((room.min_x_m + 0.08, room.max_x_m - 0.08), &cuts) {
                    if b - a >= 0.30 {
                        self.push_trim_box((a + b) * 0.5, cy, z, b - a, band_h, DADO_THICK_M, tile_mat);
                        self.push_trim_box((a + b) * 0.5, y1 + 0.018, cap_z, b - a, 0.036, tile_cap_d, cap_mat);
                    }
                }
            }
            // Front perimeter (+Z)
            if (room.max_z_m - hd).abs() < 0.25 {
                let z = hd - tile_off;
                let cap_z = hd - tile_cap_off;
                let mut cuts = self.custom_cuts_x(z - 0.03, z + 0.03, y0, y1 + 0.05);
                cuts.push((-door_hw - DOOR_CASING_WIDTH_M, door_hw + DOOR_CASING_WIDTH_M));
                for run in &self.partition_runs {
                    if run.axis == WallAxis::AlongZ && run.span.1 >= hd - 0.25 {
                        cuts.push((run.fixed_coord - part_half_t, run.fixed_coord + part_half_t));
                    }
                }
                for (a, b) in subtract_intervals((room.min_x_m + 0.08, room.max_x_m - 0.08), &cuts) {
                    if b - a >= 0.30 {
                        self.push_trim_box((a + b) * 0.5, cy, z, b - a, band_h, DADO_THICK_M, tile_mat);
                        self.push_trim_box((a + b) * 0.5, y1 + 0.018, cap_z, b - a, 0.036, tile_cap_d, cap_mat);
                    }
                }
            }
            // Left perimeter (-X)
            if (room.min_x_m + hw).abs() < 0.25 {
                let x = -hw + tile_off;
                let cap_x = -hw + tile_cap_off;
                let mut cuts = self.custom_cuts_z(x - 0.03, x + 0.03, y0, y1 + 0.05);
                if self.spec.has_left_vent && y0 < VENT_OPENING_TOP_Y_M {
                    cuts.push((-VENT_OPENING_HALF_Z_M, VENT_OPENING_HALF_Z_M));
                }
                for run in &self.partition_runs {
                    if run.axis == WallAxis::AlongX && run.span.0 <= -hw + 0.25 {
                        cuts.push((run.fixed_coord - part_half_t, run.fixed_coord + part_half_t));
                    }
                }
                for (a, b) in subtract_intervals((room.min_z_m + 0.08, room.max_z_m - 0.08), &cuts) {
                    if b - a >= 0.30 {
                        self.push_trim_box(x, cy, (a + b) * 0.5, DADO_THICK_M, band_h, b - a, tile_mat);
                        self.push_trim_box(cap_x, y1 + 0.018, (a + b) * 0.5, tile_cap_d, 0.036, b - a, cap_mat);
                    }
                }
            }
            // Right perimeter (+X)
            if (room.max_x_m - hw).abs() < 0.25 {
                let x = hw - tile_off;
                let cap_x = hw - tile_cap_off;
                let mut cuts = self.custom_cuts_z(x - 0.03, x + 0.03, y0, y1 + 0.05);
                for run in &self.partition_runs {
                    if run.axis == WallAxis::AlongX && run.span.1 >= hw - 0.25 {
                        cuts.push((run.fixed_coord - part_half_t, run.fixed_coord + part_half_t));
                    }
                }
                for (a, b) in subtract_intervals((room.min_z_m + 0.08, room.max_z_m - 0.08), &cuts) {
                    if b - a >= 0.30 {
                        self.push_trim_box(x, cy, (a + b) * 0.5, DADO_THICK_M, band_h, b - a, tile_mat);
                        self.push_trim_box(cap_x, y1 + 0.018, (a + b) * 0.5, tile_cap_d, 0.036, b - a, cap_mat);
                    }
                }
            }
        }
    }

    /// Carpenter-framed jamb casings (`0.10 m` W × `0.20 m` D) and header casings on every
    /// interior partition doorway AND on the interior face of the `+Z` main entrance.
    fn emit_doorway_casings(&mut self) {
        let trim = self.style.trim_mat;
        let top_y = self.wall_top_y();

        // 1. Interior partition doorways.
        let doorways = self.recorded_doorways.clone();
        for dw in doorways {
            if dw.is_half_wall {
                // End-cap pilasters on half-wall openings.
                let h = HALF_WALL_HEIGHT_M.min((self.spec.clear_height_m - 0.1).max(0.5));
                match dw.axis {
                    WallAxis::AlongX => {
                        self.push_trim_box_checked(dw.span.0 - 0.04, h * 0.5, dw.fixed_coord, 0.08, h, DOOR_CASING_DEPTH_M, trim);
                        self.push_trim_box_checked(dw.span.1 + 0.04, h * 0.5, dw.fixed_coord, 0.08, h, DOOR_CASING_DEPTH_M, trim);
                    }
                    WallAxis::AlongZ => {
                        self.push_trim_box_checked(dw.fixed_coord, h * 0.5, dw.span.0 - 0.04, DOOR_CASING_DEPTH_M, h, 0.08, trim);
                        self.push_trim_box_checked(dw.fixed_coord, h * 0.5, dw.span.1 + 0.04, DOOR_CASING_DEPTH_M, h, 0.08, trim);
                    }
                }
                continue;
            }

            let jamb_h = dw.clear_h_m.min(top_y);
            let header_y = (jamb_h + DOOR_HEADER_HEIGHT_M * 0.5).min(top_y - DOOR_HEADER_HEIGHT_M * 0.5);

            match dw.axis {
                WallAxis::AlongX => {
                    let h0 = (dw.span.0 - DOOR_CASING_WIDTH_M - 0.01).max(-self.half_w + 0.005);
                    let h1 = (dw.span.1 + DOOR_CASING_WIDTH_M + 0.01).min(self.half_w - 0.005);
                    self.push_trim_box_checked(
                        dw.span.0 - DOOR_CASING_WIDTH_M * 0.5,
                        jamb_h * 0.5,
                        dw.fixed_coord,
                        DOOR_CASING_WIDTH_M,
                        jamb_h,
                        DOOR_CASING_DEPTH_M,
                        trim,
                    );
                    self.push_trim_box_checked(
                        dw.span.1 + DOOR_CASING_WIDTH_M * 0.5,
                        jamb_h * 0.5,
                        dw.fixed_coord,
                        DOOR_CASING_WIDTH_M,
                        jamb_h,
                        DOOR_CASING_DEPTH_M,
                        trim,
                    );
                    self.push_trim_box_checked(
                        (h0 + h1) * 0.5,
                        header_y,
                        dw.fixed_coord,
                        (h1 - h0).max(0.2),
                        DOOR_HEADER_HEIGHT_M,
                        DOOR_CASING_DEPTH_M + 0.02,
                        trim,
                    );
                }
                WallAxis::AlongZ => {
                    let h0 = (dw.span.0 - DOOR_CASING_WIDTH_M - 0.01).max(-self.half_d + 0.005);
                    let h1 = (dw.span.1 + DOOR_CASING_WIDTH_M + 0.01).min(self.half_d - 0.005);
                    self.push_trim_box_checked(
                        dw.fixed_coord,
                        jamb_h * 0.5,
                        dw.span.0 - DOOR_CASING_WIDTH_M * 0.5,
                        DOOR_CASING_DEPTH_M,
                        jamb_h,
                        DOOR_CASING_WIDTH_M,
                        trim,
                    );
                    self.push_trim_box_checked(
                        dw.fixed_coord,
                        jamb_h * 0.5,
                        dw.span.1 + DOOR_CASING_WIDTH_M * 0.5,
                        DOOR_CASING_DEPTH_M,
                        jamb_h,
                        DOOR_CASING_WIDTH_M,
                        trim,
                    );
                    self.push_trim_box_checked(
                        dw.fixed_coord,
                        header_y,
                        (h0 + h1) * 0.5,
                        DOOR_CASING_DEPTH_M + 0.02,
                        DOOR_HEADER_HEIGHT_M,
                        (h1 - h0).max(0.2),
                        trim,
                    );
                }
            }
        }

        // 2. Interior face casing around the +Z main entrance (ground-floor entrances only).
        if is_upper_business_floor(self.spec.archetype) {
            return;
        }
        let (door_hw, door_h) = self.front_door_opening();
        let casing_d = 0.040;
        let cz = self.half_d - WALL_LINER_INNER_FACE_M - casing_d * 0.5;
        let jamb_h = door_h.min(top_y);
        self.push_trim_box_checked(
            -door_hw - DOOR_CASING_WIDTH_M * 0.5,
            jamb_h * 0.5,
            cz,
            DOOR_CASING_WIDTH_M,
            jamb_h,
            casing_d,
            trim,
        );
        self.push_trim_box_checked(
            door_hw + DOOR_CASING_WIDTH_M * 0.5,
            jamb_h * 0.5,
            cz,
            DOOR_CASING_WIDTH_M,
            jamb_h,
            casing_d,
            trim,
        );
        let header_y = (jamb_h + DOOR_HEADER_HEIGHT_M * 0.5).min(top_y - DOOR_HEADER_HEIGHT_M * 0.5);
        self.push_trim_box_checked(
            0.0,
            header_y,
            cz - 0.006,
            (door_hw * 2.0 + DOOR_CASING_WIDTH_M * 2.0).min(self.spec.inner_width_m() - 0.04),
            DOOR_HEADER_HEIGHT_M + 0.01,
            casing_d + 0.012,
            trim,
        );
    }

    /// Framed faux interior windows with sills & curtains, framed painted wall art,
    /// `ChalkboardSlate` menu/price/schedule boards, and glowing wall sconces on open perimeter
    /// AND central interior partition faces.
    fn emit_wall_decor(&mut self) {
        if self.style.wall_decor == WallDecorStyle::None || self.wall_top_y() < 2.35 {
            return;
        }
        let hw = self.half_w;
        let hd = self.half_d;
        let top_y = self.wall_top_y();
        let mid_y = 1.78_f32.min(top_y - 0.55).max(1.45);
        let face_off = WALL_LINER_INSET_M + WALL_LINER_THICK_M;

        // Collect clear segments on -Z back wall (partitioned by Z-running partitions & exclusions).
        let back_cuts = self.decor_cuts_along_x(-hd + 0.15, 1.1, top_y - 0.2);
        let back_segs = subtract_intervals((-hw + 0.45, hw - 0.45), &back_cuts);

        // Collect clear segments on +X right wall and -X left wall.
        let right_cuts = self.decor_cuts_along_z(hw - 0.15, 1.1, top_y - 0.2, false);
        let right_segs = subtract_intervals((-hd + 0.45, hd - 0.45), &right_cuts);
        let left_cuts = self.decor_cuts_along_z(-hw + 0.15, 1.1, top_y - 0.2, self.spec.has_left_vent);
        let left_segs = subtract_intervals((-hd + 0.45, hd - 0.45), &left_cuts);

        let seed_pick = (self.spec.seed as usize) % 4;
        match self.style.wall_decor {
            WallDecorStyle::None => {}
            WallDecorStyle::ResidentialArtAndWindows | WallDecorStyle::CabinWindowsAndArt => {
                let curtain_mat = if self.style.wall_decor == WallDecorStyle::CabinWindowsAndArt {
                    InteriorMaterial::BeddingWarm
                } else if seed_pick % 2 == 0 {
                    InteriorMaterial::PastelBlue
                } else {
                    InteriorMaterial::FabricUpholstery
                };
                // Faux side windows with sills & curtains ONLY on living/dining/lounge spans
                // (never behind bedroom dresser mirrors, bathroom vanity mirrors, or kitchen upper cabinets).
                for &(a, b) in right_segs.iter().take(2) {
                    let cz = (a + b) * 0.5;
                    if b - a >= 2.0 && self.allows_faux_window_at(hw - 0.35, cz) {
                        self.emit_faux_window_z(hw - face_off, -1.0, cz, mid_y, curtain_mat);
                    }
                }
                for &(a, b) in left_segs.iter().take(2) {
                    let cz = (a + b) * 0.5;
                    if b - a >= 2.0 && self.allows_faux_window_at(-hw + 0.35, cz) {
                        self.emit_faux_window_z(-hw + face_off, 1.0, cz, mid_y, curtain_mat);
                    }
                }
                // Framed wall art + flanking sconces on clear -Z back wall segments.
                for (i, &(a, b)) in back_segs.iter().enumerate().take(2) {
                    if b - a >= 1.5 {
                        let cx = (a + b) * 0.5;
                        self.emit_wall_art_x(-hd + face_off, 1.0, cx, mid_y, seed_pick + i);
                        if b - a >= 2.3 {
                            self.emit_wall_sconce_x(-hd + face_off, 1.0, cx - 0.85, mid_y + 0.08);
                            self.emit_wall_sconce_x(-hd + face_off, 1.0, cx + 0.85, mid_y + 0.08);
                        }
                    }
                }
            }
            WallDecorStyle::CafeMenuAndWindows => {
                for &(a, b) in back_segs.iter().take(2) {
                    if b - a >= 2.0 {
                        let cx = (a + b) * 0.5;
                        let bw = (b - a - 0.6).clamp(1.3, 2.2);
                        self.emit_chalkboard_x(-hd + face_off, 1.0, cx, mid_y, bw);
                        if b - a >= bw + 0.75 {
                            self.emit_wall_sconce_x(-hd + face_off, 1.0, cx - bw * 0.5 - 0.24, mid_y + 0.12);
                            self.emit_wall_sconce_x(-hd + face_off, 1.0, cx + bw * 0.5 + 0.24, mid_y + 0.12);
                        }
                    } else if b - a >= 1.3 {
                        self.emit_wall_art_x(-hd + face_off, 1.0, (a + b) * 0.5, mid_y, seed_pick);
                    }
                }
                for &(a, b) in right_segs.iter().take(2) {
                    let cz = (a + b) * 0.5;
                    if b - a >= 2.0 && self.allows_faux_window_at(hw - 0.35, cz) {
                        self.emit_faux_window_z(hw - face_off, -1.0, cz, mid_y, InteriorMaterial::BeddingWarm);
                    }
                }
                for &(a, b) in left_segs.iter().take(1) {
                    if b - a >= 1.6 {
                        self.emit_wall_art_z(-hw + face_off, 1.0, (a + b) * 0.5, mid_y, seed_pick + 1);
                    }
                }
            }
            WallDecorStyle::RetailSignage | WallDecorStyle::MarketSignage => {
                for &(a, b) in back_segs.iter().take(2) {
                    if b - a >= 1.8 {
                        self.emit_chalkboard_x(-hd + face_off, 1.0, (a + b) * 0.5, mid_y, (b - a - 0.5).clamp(1.3, 2.4));
                    }
                }
                for &(a, b) in right_segs.iter().take(1) {
                    if b - a >= 1.9 {
                        self.emit_chalkboard_z(hw - face_off, -1.0, (a + b) * 0.5, mid_y, (b - a - 0.5).clamp(1.3, 2.1));
                    }
                }
            }
            WallDecorStyle::OfficeArtAndBoards => {
                for (i, &(a, b)) in back_segs.iter().enumerate().take(2) {
                    if b - a >= 2.0 && i == 0 {
                        self.emit_chalkboard_x(-hd + face_off, 1.0, (a + b) * 0.5, mid_y, (b - a - 0.6).clamp(1.4, 2.3));
                    } else if b - a >= 1.4 {
                        self.emit_wall_art_x(-hd + face_off, 1.0, (a + b) * 0.5, mid_y, seed_pick + i);
                    }
                }
                for (i, &(a, b)) in right_segs.iter().enumerate().take(2) {
                    if b - a >= 1.6 {
                        self.emit_wall_art_z(hw - face_off, -1.0, (a + b) * 0.5, mid_y, seed_pick + i + 1);
                    }
                }
            }
            WallDecorStyle::GalleryArt => {
                for (i, &(a, b)) in back_segs.iter().enumerate().take(3) {
                    if b - a >= 1.5 {
                        let cx = (a + b) * 0.5;
                        self.emit_wall_art_x(-hd + face_off, 1.0, cx, mid_y, seed_pick + i);
                        if b - a >= 2.3 {
                            self.emit_wall_sconce_x(-hd + face_off, 1.0, cx - 0.85, mid_y + 0.08);
                            self.emit_wall_sconce_x(-hd + face_off, 1.0, cx + 0.85, mid_y + 0.08);
                        }
                    }
                }
                for (i, &(a, b)) in right_segs.iter().enumerate().take(2) {
                    let span = b - a;
                    if span >= 5.2 {
                        for (j, frac) in [0.30_f32, 0.70_f32].iter().enumerate() {
                            let cz = a + span * frac;
                            self.emit_wall_art_z(hw - face_off, -1.0, cz, mid_y, seed_pick + i + j + 2);
                            self.emit_wall_sconce_z(hw - face_off, -1.0, cz - 0.85, mid_y + 0.08);
                            self.emit_wall_sconce_z(hw - face_off, -1.0, cz + 0.85, mid_y + 0.08);
                        }
                    } else if span >= 1.6 {
                        self.emit_wall_art_z(hw - face_off, -1.0, (a + b) * 0.5, mid_y, seed_pick + i + 2);
                    }
                }
                for (i, &(a, b)) in left_segs.iter().enumerate().take(2) {
                    let span = b - a;
                    if span >= 5.2 {
                        for (j, frac) in [0.30_f32, 0.70_f32].iter().enumerate() {
                            let cz = a + span * frac;
                            self.emit_wall_art_z(-hw + face_off, 1.0, cz, mid_y, seed_pick + i + j + 3);
                            self.emit_wall_sconce_z(-hw + face_off, 1.0, cz - 0.85, mid_y + 0.08);
                            self.emit_wall_sconce_z(-hw + face_off, 1.0, cz + 0.85, mid_y + 0.08);
                        }
                    } else if span >= 1.6 {
                        self.emit_wall_art_z(-hw + face_off, 1.0, (a + b) * 0.5, mid_y, seed_pick + i + 3);
                    }
                }
            }
            WallDecorStyle::SignageAndArt => {
                for &(a, b) in back_segs.iter().take(1) {
                    if b - a >= 1.8 {
                        self.emit_chalkboard_x(-hd + face_off, 1.0, (a + b) * 0.5, mid_y, (b - a - 0.6).clamp(1.2, 2.0));
                    }
                }
                for &(a, b) in right_segs.iter().take(1) {
                    if b - a >= 1.5 {
                        self.emit_wall_art_z(hw - face_off, -1.0, (a + b) * 0.5, mid_y, seed_pick);
                    }
                }
            }
        }

        // Dress prominent central solid interior partition faces (directly facing the entrance!).
        self.emit_partition_wall_decor(mid_y, seed_pick);
    }

    /// Add framed artwork, cafe/shop menu boards, and warm glowing wall sconces onto solid
    /// full-height interior partition faces between doorways so focal walls are never bare.
    fn emit_partition_wall_decor(&mut self, mid_y: f32, seed_pick: usize) {
        let runs = self.partition_runs.clone();
        let half_t = PARTITION_THICK_M * 0.5;
        let prefer_menu_board = matches!(
            self.style.wall_decor,
            WallDecorStyle::CafeMenuAndWindows
                | WallDecorStyle::RetailSignage
                | WallDecorStyle::MarketSignage
        );

        for (idx, run) in runs.iter().enumerate() {
            if run.is_half_wall || run.has_glass_panel {
                continue;
            }
            let len = run.span.1 - run.span.0;
            let mid = (run.span.0 + run.span.1) * 0.5;
            match run.axis {
                WallAxis::AlongX => {
                    // Dress the +Z face looking toward the front entrance.
                    let face_z = run.fixed_coord + half_t;
                    if len >= 1.85 {
                        if prefer_menu_board {
                            let bw = (len - 0.55).clamp(1.25, 2.05);
                            self.emit_chalkboard_x(face_z, 1.0, mid, mid_y, bw);
                            if len >= bw + 0.72 {
                                self.emit_wall_sconce_x(face_z, 1.0, mid - bw * 0.5 - 0.24, mid_y + 0.12);
                                self.emit_wall_sconce_x(face_z, 1.0, mid + bw * 0.5 + 0.24, mid_y + 0.12);
                            }
                        } else {
                            self.emit_wall_art_x(face_z, 1.0, mid, mid_y, seed_pick + idx);
                            if len >= 2.05 {
                                self.emit_wall_sconce_x(face_z, 1.0, mid - 0.82, mid_y + 0.08);
                                self.emit_wall_sconce_x(face_z, 1.0, mid + 0.82, mid_y + 0.08);
                            }
                        }
                    } else if len >= 1.05 {
                        // Medium central pier between doorways: crisp framed vertical piece + overhead sconce!
                        self.emit_compact_art_x(face_z, 1.0, mid, mid_y - 0.05, seed_pick + idx);
                        self.emit_wall_sconce_x(face_z, 1.0, mid, (mid_y + 0.48).min(self.wall_top_y() - 0.25));
                    } else if len >= 0.48 {
                        // Narrow doorway pier: single warm architectural wall sconce!
                        self.emit_wall_sconce_x(face_z, 1.0, mid, mid_y + 0.08);
                    }
                }
                WallAxis::AlongZ => {
                    // Dress the side facing inward toward the building centerline (`x = 0`).
                    let dir_in = if run.fixed_coord <= 0.0 { 1.0_f32 } else { -1.0_f32 };
                    let face_x = run.fixed_coord + dir_in * half_t;
                    if len >= 2.1 {
                        self.emit_wall_art_z(face_x, dir_in, mid, mid_y, seed_pick + idx + 1);
                        if len >= 2.6 {
                            self.emit_wall_sconce_z(face_x, dir_in, mid - 0.85, mid_y + 0.08);
                            self.emit_wall_sconce_z(face_x, dir_in, mid + 0.85, mid_y + 0.08);
                        }
                    } else if len >= 0.70 {
                        self.emit_wall_sconce_z(face_x, dir_in, mid, mid_y + 0.08);
                    }
                }
            }
        }
    }

    /// Compact framed vertical artwork sized for central piers between interior doorways.
    fn emit_compact_art_x(&mut self, wall_face_z: f32, dir_in: f32, cx: f32, cy: f32, variant: usize) {
        let asset = match variant % 4 {
            0 => CatalogAssetId::WallArtPortrait01,
            1 => CatalogAssetId::WallArtPortrait02,
            2 => CatalogAssetId::WallArtPortrait03,
            _ => CatalogAssetId::WallArtPortrait04,
        };
        let yaw = if dir_in >= 0.0 { 0.0 } else { PI };
        self.push_decor_placement(CatalogPlacement::new(asset, [cx, cy, wall_face_z], yaw));
    }

    /// Sculpted brass-and-amber wall sconce on a Z-facing wall.
    fn emit_wall_sconce_x(&mut self, wall_face_z: f32, dir_in: f32, cx: f32, cy: f32) {
        let asset = match self.spec.archetype {
            BuildingArchetype::WildernessLodge
            | BuildingArchetype::LogCabin
            | BuildingArchetype::Barracks => CatalogAssetId::WallSconceIron,
            _ => CatalogAssetId::WallSconceBrass,
        };
        let yaw = if dir_in >= 0.0 { 0.0 } else { PI };
        self.push_decor_placement(CatalogPlacement::new(asset, [cx, cy, wall_face_z], yaw));
    }

    /// Sculpted brass-and-amber wall sconce on an X-facing wall.
    fn emit_wall_sconce_z(&mut self, wall_face_x: f32, dir_in: f32, cz: f32, cy: f32) {
        let asset = match self.spec.archetype {
            BuildingArchetype::WildernessLodge
            | BuildingArchetype::LogCabin
            | BuildingArchetype::Barracks => CatalogAssetId::WallSconceIron,
            _ => CatalogAssetId::WallSconceBrass,
        };
        let yaw = if dir_in >= 0.0 { FRAC_PI_2 } else { -FRAC_PI_2 };
        self.push_decor_placement(CatalogPlacement::new(asset, [wall_face_x, cy, cz], yaw));
    }

    /// Return whether a perimeter wall point belongs to a social/living room where a faux window
    /// will not collide with bedroom dresser mirrors, bathroom vanity mirrors, or kitchen cabinets.
    fn allows_faux_window_at(&self, x: f32, z: f32) -> bool {
        let Some(room) = self.rooms.iter().find(|r| r.contains_xz(x, z)) else {
            return true;
        };
        !matches!(
            room.kind,
            RoomKind::Bedroom
                | RoomKind::Bathroom
                | RoomKind::LockerRoom
                | RoomKind::Kitchen
                | RoomKind::BreakRoom
                | RoomKind::StorageRoom
        )
    }

    fn decor_cuts_along_x(&self, near_z: f32, y_min: f32, y_max: f32) -> Vec<(f32, f32)> {
        let mut cuts = self.custom_cuts_x(near_z - 0.25, near_z + 0.25, y_min, y_max);
        for run in &self.partition_runs {
            if run.axis == WallAxis::AlongZ && run.span.0 <= near_z + 0.25 && run.span.1 >= near_z - 0.25 {
                cuts.push((run.fixed_coord - 0.30, run.fixed_coord + 0.30));
            }
        }
        cuts
    }

    fn decor_cuts_along_z(&self, near_x: f32, y_min: f32, y_max: f32, clip_vent: bool) -> Vec<(f32, f32)> {
        let mut cuts = self.custom_cuts_z(near_x - 0.25, near_x + 0.25, y_min, y_max);
        if clip_vent {
            cuts.push((-VENT_OPENING_HALF_Z_M - 0.25, VENT_OPENING_HALF_Z_M + 0.25));
        }
        for run in &self.partition_runs {
            if run.axis == WallAxis::AlongX && run.span.0 <= near_x + 0.25 && run.span.1 >= near_x - 0.25 {
                cuts.push((run.fixed_coord - 0.30, run.fixed_coord + 0.30));
            }
        }
        cuts
    }

    /// Framed faux interior window with muntins, projecting sill, rod, and curtains on an X-facing wall.
    fn emit_faux_window_z(
        &mut self,
        wall_face_x: f32,
        dir_in: f32,
        cz: f32,
        cy: f32,
        curtain_mat: InteriorMaterial,
    ) {
        let win_w = 1.24;
        let win_h = 1.02;
        let trim = self.style.trim_mat;
        let trim_start = self.arch_trim.len();
        let fx = wall_face_x + dir_in * 0.016;
        // Bright glazed pane
        self.push_trim_box_checked(fx, cy, cz, 0.014, win_h - 0.08, win_w - 0.08, InteriorMaterial::GlassCyan);
        // Outer casing frame (top, bottom, left, right)
        let f_off = wall_face_x + dir_in * 0.022;
        self.push_trim_box_checked(f_off, cy + win_h * 0.5, cz, 0.032, 0.06, win_w + 0.08, trim);
        self.push_trim_box_checked(f_off, cy, cz - win_w * 0.5, 0.032, win_h, 0.06, trim);
        self.push_trim_box_checked(f_off, cy, cz + win_w * 0.5, 0.032, win_h, 0.06, trim);
        // Projecting windowsill ledge
        self.push_trim_box_checked(wall_face_x + dir_in * 0.036, cy - win_h * 0.5 - 0.02, cz, 0.068, 0.048, win_w + 0.16, trim);
        // Cross muntins (architectural window casing stays in arch_trim).
        self.push_trim_box_checked(f_off, cy, cz, 0.024, win_h - 0.08, 0.03, InteriorMaterial::DrywallWhite);
        self.push_trim_box_checked(f_off, cy, cz, 0.024, 0.03, win_w - 0.08, InteriorMaterial::DrywallWhite);
        let trim_end = self.arch_trim.len();
        // Curtain rod & flanking drape panels emitted as separate standalone catalogue asset.
        let curtain_asset = match curtain_mat {
            InteriorMaterial::BeddingWarm => CatalogAssetId::WindowCurtainsWarm,
            InteriorMaterial::PastelBlue => CatalogAssetId::WindowCurtainsBlue,
            _ => CatalogAssetId::WindowCurtainsFabric,
        };
        let yaw = if dir_in >= 0.0 { FRAC_PI_2 } else { -FRAC_PI_2 };
        let curtain_pl = CatalogPlacement::new(curtain_asset, [wall_face_x, cy, cz], yaw);
        let (cmin, cmax) = curtain_pl.world_aabb();
        let x_far = wall_face_x + dir_in * 0.08;
        let zone_min = [
            cmin[0].min(wall_face_x.min(x_far)),
            cmin[1].min(cy - win_h * 0.5 - 0.05),
            cmin[2].min(cz - win_w * 0.5 - 0.08),
        ];
        let zone_max = [
            cmax[0].max(wall_face_x.max(x_far)),
            cmax[1].max(cy + win_h * 0.5 + 0.04),
            cmax[2].max(cz + win_w * 0.5 + 0.08),
        ];
        if let Some(decor_index) = self.push_decor_placement(curtain_pl) {
            if trim_end > trim_start {
                self.faux_windows.push(FauxWindowRef {
                    decor_index,
                    trim_start,
                    trim_end,
                    zone_min,
                    zone_max,
                });
            }
        } else {
            self.arch_trim.truncate(trim_start);
        }
    }

    /// Framed painted wall art on a Z-facing wall (`-Z`).
    fn emit_wall_art_x(&mut self, wall_face_z: f32, dir_in: f32, cx: f32, cy: f32, variant: usize) {
        let asset = match variant % 4 {
            0 => CatalogAssetId::WallArtLandscape01,
            1 => CatalogAssetId::WallArtLandscape02,
            2 => CatalogAssetId::WallArtLandscape03,
            _ => CatalogAssetId::WallArtLandscape04,
        };
        let yaw = if dir_in >= 0.0 { 0.0 } else { PI };
        self.push_decor_placement(CatalogPlacement::new(asset, [cx, cy, wall_face_z], yaw));
    }

    /// Framed painted wall art on an X-facing wall (`-X` or `+X`).
    fn emit_wall_art_z(&mut self, wall_face_x: f32, dir_in: f32, cz: f32, cy: f32, variant: usize) {
        let asset = match variant % 4 {
            0 => CatalogAssetId::WallArtLandscape01,
            1 => CatalogAssetId::WallArtLandscape02,
            2 => CatalogAssetId::WallArtLandscape03,
            _ => CatalogAssetId::WallArtLandscape04,
        };
        let yaw = if dir_in >= 0.0 { FRAC_PI_2 } else { -FRAC_PI_2 };
        self.push_decor_placement(CatalogPlacement::new(asset, [wall_face_x, cy, cz], yaw));
    }

    /// Framed `ChalkboardSlate` menu/price/schedule board on a Z-facing wall.
    fn emit_chalkboard_x(&mut self, wall_face_z: f32, dir_in: f32, cx: f32, cy: f32, board_w: f32) {
        let yaw = if dir_in >= 0.0 { 0.0 } else { PI };
        let sx = (board_w / 1.80).clamp(0.55, 1.35);
        self.push_decor_placement(
            CatalogPlacement::new(CatalogAssetId::WallMenuBoard, [cx, cy, wall_face_z], yaw)
                .with_scale([sx, 1.0, 1.0]),
        );
    }

    /// Framed `ChalkboardSlate` menu/price/schedule board on an X-facing wall.
    fn emit_chalkboard_z(&mut self, wall_face_x: f32, dir_in: f32, cz: f32, cy: f32, board_w: f32) {
        let yaw = if dir_in >= 0.0 { FRAC_PI_2 } else { -FRAC_PI_2 };
        let sx = (board_w / 1.80).clamp(0.55, 1.35);
        self.push_decor_placement(
            CatalogPlacement::new(CatalogAssetId::WallMenuBoard, [wall_face_x, cy, cz], yaw)
                .with_scale([sx, 1.0, 1.0]),
        );
    }

    /// Entry welcome mat (separate catalogue decor) + floor transition strips (floor architecture).
    fn emit_welcome_mat_and_thresholds(&mut self, floor_patches: &mut Vec<FloorPatch>) {
        let hw = self.half_w;
        let hd = self.half_d;

        // 1. Entry welcome mat inside the +Z doorway emitted as a standalone catalogue asset.
        if let Some(mat_material) = self.style.welcome_mat {
            let (door_hw, _) = self.front_door_opening();
            let mat_w = (door_hw * 1.45).clamp(1.10, 2.20).min(self.spec.inner_width_m() - 0.4);
            let mat_d = 0.86_f32.min(self.spec.inner_depth_m() * 0.24);
            let mat_z = hd - 0.16 - mat_d * 0.5;
            if mat_w >= 0.6 && mat_d >= 0.4 && mat_z - mat_d * 0.5 > -hd + 0.1 {
                let asset = match mat_material {
                    InteriorMaterial::CarpetOffice => CatalogAssetId::WelcomeMatOffice,
                    InteriorMaterial::VelvetRed => CatalogAssetId::WelcomeMatVelvet,
                    _ => CatalogAssetId::WelcomeMatRug,
                };
                self.push_decor_placement(
                    CatalogPlacement::new(asset, [0.0, FLOOR_MAT_BOTTOM_Y_M, mat_z], 0.0)
                        .with_scale([mat_w, 1.0, mat_d]),
                );
            }
        }

        // 2. Floor transition strips at interior doorways (strictly atop floor inlays: y = 0.012..0.020 m).
        for dw in &self.recorded_doorways {
            let span_w = (dw.span.1 - dw.span.0 - 0.004).max(0.1);
            if span_w < 0.4 {
                continue;
            }
            let mid = (dw.span.0 + dw.span.1) * 0.5;
            let strip = match dw.axis {
                WallAxis::AlongX => FloorPatch {
                    pos: [mid, FLOOR_THRESHOLD_Y_M, dw.fixed_coord],
                    size: [span_w, FLOOR_THRESHOLD_THICK_M, PARTITION_THICK_M + 0.06],
                    material: self.style.threshold_mat,
                },
                WallAxis::AlongZ => FloorPatch {
                    pos: [dw.fixed_coord, FLOOR_THRESHOLD_Y_M, mid],
                    size: [PARTITION_THICK_M + 0.06, FLOOR_THRESHOLD_THICK_M, span_w],
                    material: self.style.threshold_mat,
                },
            };
            let (smin, smax) = strip.aabb();
            if smin[0] >= -hw
                && smax[0] <= hw
                && smin[2] >= -hd
                && smax[2] <= hd
                && !self.custom_exclusions().iter().any(|ex| ex.intersects_aabb(smin, smax))
                && !self.spec.floor_cutouts.iter().any(|ex| ex.intersects_aabb(smin, smax))
            {
                floor_patches.push(strip);
            }
        }
    }
}

/// Subtract a set of 1D intervals from `span`, returning sorted remaining segments.
fn subtract_intervals(span: (f32, f32), cuts: &[(f32, f32)]) -> Vec<(f32, f32)> {
    let mut segments = vec![span];
    for &(c0, c1) in cuts {
        if c1 <= c0 {
            continue;
        }
        let mut next = Vec::with_capacity(segments.len() + 1);
        for (s0, s1) in segments {
            if c1 <= s0 || c0 >= s1 {
                next.push((s0, s1));
            } else {
                if c0 > s0 {
                    next.push((s0, c0));
                }
                if c1 < s1 {
                    next.push((c1, s1));
                }
            }
        }
        segments = next;
    }
    segments
}

/// Subtract a slice of XZ exclusion boxes from rectangle `(x0, x1, z0, z1)` into
/// non-overlapping sub-rectangles using Z-band splitting and 1D X interval subtraction.
fn subtract_rect_exclusions(
    rect: (f32, f32, f32, f32),
    exclusions: &[ExclusionBox],
) -> Vec<(f32, f32, f32, f32)> {
    let (x0, x1, z0, z1) = rect;
    if exclusions.is_empty() {
        return vec![rect];
    }
    let relevant: Vec<&ExclusionBox> = exclusions
        .iter()
        .filter(|ex| ex.intersects_xz(x0, x1, z0, z1))
        .collect();
    if relevant.is_empty() {
        return vec![rect];
    }
    let mut z_breaks = vec![z0, z1];
    for ex in &relevant {
        z_breaks.push(ex.min[2].clamp(z0, z1));
        z_breaks.push(ex.max[2].clamp(z0, z1));
    }
    z_breaks.sort_by(|a, b| a.total_cmp(b));
    z_breaks.dedup_by(|a, b| (*a - *b).abs() < 1e-4);

    let mut out = Vec::new();
    for w in z_breaks.windows(2) {
        let (za, zb) = (w[0], w[1]);
        if zb - za < 0.05 {
            continue;
        }
        let x_cuts: Vec<(f32, f32)> = relevant
            .iter()
            .filter(|ex| ex.min[2] < zb && ex.max[2] > za)
            .map(|ex| (ex.min[0], ex.max[0]))
            .collect();
        for (xa, xb) in subtract_intervals((x0, x1), &x_cuts) {
            if xb - xa >= 0.05 {
                out.push((xa, xb, za, zb));
            }
        }
    }
    out
}

/// Returns `true` for upper-story business floor archetypes without an exterior `+Z` entrance door.
const fn is_upper_business_floor(archetype: BuildingArchetype) -> bool {
    matches!(
        archetype,
        BuildingArchetype::BusinessOfficeFloor
            | BuildingArchetype::BusinessExecutiveSuite
            | BuildingArchetype::BusinessLoftStudio
            | BuildingArchetype::BusinessPenthouseLounge
            | BuildingArchetype::BusinessEcoWorkspace
    )
}

fn dispatch_archetype(ctx: &mut PlanBuilder<'_>, rng: &mut StdRng) {
    let wall_mat = wall_material_for(ctx.spec.archetype, rng);
    match ctx.spec.archetype {
        // Residential
        BuildingArchetype::SuburbanHouse => build_suburban_house(ctx, wall_mat, rng, false),
        BuildingArchetype::NeighborhoodHouse => build_suburban_house(ctx, wall_mat, rng, true),
        BuildingArchetype::LogCabin => build_log_cabin(ctx, wall_mat),
        BuildingArchetype::Barracks => build_barracks(ctx, wall_mat),
        // Retail & Businesses
        BuildingArchetype::StripShopGrocery => build_retail_back_split(
            ctx,
            wall_mat,
            ("GroceryAisles", RoomKind::RetailFloor),
            ("Checkout", RoomKind::Checkout),
            ("BackStorage", RoomKind::StorageRoom),
            ("ManagerOffice", RoomKind::Office),
            rng,
        ),
        BuildingArchetype::StripShopCafe | BuildingArchetype::UrbanMidriseCafe => {
            build_retail_back_split(
                ctx,
                wall_mat,
                ("CafeSeating", RoomKind::CafeSeating),
                ("EspressoBar", RoomKind::ServiceCounter),
                ("CafeKitchen", RoomKind::Kitchen),
                ("PantryStorage", RoomKind::StorageRoom),
                rng,
            )
        }
        BuildingArchetype::StripShopBoutique | BuildingArchetype::UrbanMidriseRetail => {
            build_retail_back_split(
                ctx,
                wall_mat,
                ("SalesFloor", RoomKind::RetailFloor),
                ("Checkout", RoomKind::Checkout),
                ("Stockroom", RoomKind::StorageRoom),
                ("BackOffice", RoomKind::Office),
                rng,
            )
        }
        BuildingArchetype::UrbanMidriseOffice => build_urban_office(ctx, wall_mat, rng),
        BuildingArchetype::MegaBlockCorporateLobby => build_megablock_lobby(ctx, wall_mat),
        BuildingArchetype::MegaBlockCommercialAtrium => build_megablock_atrium(ctx, wall_mat),
        BuildingArchetype::BusinessBankHall => build_business_bank_hall(ctx, wall_mat),
        BuildingArchetype::BusinessOfficeFloor => build_business_perimeter_floor(
            ctx,
            wall_mat,
            ("WestWorkstations", RoomKind::Office),
            ("EastWorkstations", RoomKind::Office),
            ("ConferenceBay", RoomKind::ConferenceRoom),
            ("BreakLounge", RoomKind::BreakRoom),
            true,
        ),
        BuildingArchetype::BusinessExecutiveSuite => build_business_perimeter_floor(
            ctx,
            wall_mat,
            ("ExecutiveDesk", RoomKind::Office),
            ("Boardroom", RoomKind::ConferenceRoom),
            ("ExecutiveLounge", RoomKind::LivingRoom),
            ("PrivateReception", RoomKind::Reception),
            true,
        ),
        BuildingArchetype::BusinessLoftStudio => build_business_perimeter_floor(
            ctx,
            wall_mat,
            ("DesignStudio", RoomKind::Office),
            ("CollaborativeLounge", RoomKind::CafeSeating),
            ("ReadingGallery", RoomKind::ExhibitHall),
            ("Kitchenette", RoomKind::BreakRoom),
            false,
        ),
        BuildingArchetype::BusinessPenthouseLounge => build_business_perimeter_floor(
            ctx,
            wall_mat,
            ("SkyLounge", RoomKind::HearthLounge),
            ("PenthouseBar", RoomKind::ServiceCounter),
            ("ViewingSeating", RoomKind::CafeSeating),
            ("SkyDining", RoomKind::DiningHall),
            false,
        ),
        BuildingArchetype::BusinessEcoWorkspace => build_business_perimeter_floor(
            ctx,
            wall_mat,
            ("EcoStudioWest", RoomKind::Office),
            ("GreenAtrium", RoomKind::ConservatoryZone),
            ("TeamHuddle", RoomKind::ConferenceRoom),
            ("TeaCorner", RoomKind::BreakRoom),
            false,
        ),
        BuildingArchetype::FarmMarket => build_front_back_shop(
            ctx,
            wall_mat,
            ("ProduceFloor", RoomKind::RetailFloor),
            ("FarmCheckout", RoomKind::Checkout),
            ("CrateStorage", RoomKind::StorageRoom),
        ),
        BuildingArchetype::SeafoodMarket => build_seafood_market(ctx, wall_mat),
        BuildingArchetype::MidwayBooth => build_midway_booth(ctx, wall_mat),
        BuildingArchetype::ArcadeHall => build_arcade_hall(ctx, wall_mat),
        // Hospitality / Civic / Transit
        BuildingArchetype::WildernessLodge => build_wilderness_lodge(ctx, wall_mat),
        BuildingArchetype::GolfClubhouse => build_golf_clubhouse(ctx, wall_mat),
        BuildingArchetype::BackstageHall => build_backstage_hall(ctx, wall_mat),
        BuildingArchetype::HarborOffice => build_harbor_office(ctx, wall_mat),
        BuildingArchetype::MetroConcourse => build_metro_concourse(ctx, wall_mat),
        BuildingArchetype::FairPavilion => build_fair_pavilion(ctx, wall_mat),
        // Farm / Industrial / Utility
        BuildingArchetype::RedBarn => build_red_barn(ctx, wall_mat),
        BuildingArchetype::StableBarn => build_stable_barn(ctx, wall_mat),
        BuildingArchetype::SawmillHall => build_sawmill_hall(ctx, wall_mat),
        BuildingArchetype::FarmSiloShed => build_farm_silo_shed(ctx, wall_mat),
        BuildingArchetype::PumpHouse => build_pump_house(ctx, wall_mat),
        BuildingArchetype::BoatHouse => build_boat_house(ctx, wall_mat),
        // Exhibition / Observatory / Special
        BuildingArchetype::MaritimeMuseum => build_maritime_museum(ctx, wall_mat),
        BuildingArchetype::ObservatoryCore => build_observatory_core(ctx, wall_mat),
        BuildingArchetype::AquariumHall => build_aquarium_hall(ctx, wall_mat),
        BuildingArchetype::PlanetariumHall => build_planetarium_hall(ctx, wall_mat),
        BuildingArchetype::BotanicalConservatory => build_botanical_conservatory(ctx, wall_mat),
        BuildingArchetype::LookoutCab => build_lookout_cab(ctx, wall_mat),
        BuildingArchetype::ClockTowerGround => build_clock_tower_ground(ctx, wall_mat),
    }
}

/// Residential 4-zone house with open-plan front Living/Kitchen and walled back Bedroom/Bathroom.
/// Keeps the `-X` vent side clear (`z <= -1.02`) and avoids the `+Z` front door landing zone.
fn build_suburban_house(
    ctx: &mut PlanBuilder<'_>,
    wall_mat: InteriorMaterial,
    rng: &mut StdRng,
    allow_study_variant: bool,
) {
    let hw = ctx.half_w;
    let hd = ctx.half_d;
    let variant = if allow_study_variant {
        rng.gen_range(0..3)
    } else {
        rng.gen_range(0..2)
    };
    let mirror = variant == 1;

    // Back partition sits cleanly behind the -X vent keep-out (z = -0.9) while preserving >= 2.8 m back depth.
    let split_z = (-hd + MIN_ENCLOSED_ROOM_SPAN_M + 0.12).max(-1.05).min(-0.98);
    let split_x = if mirror { -0.25 } else { 0.25 } + rng.gen_range(-0.15..0.15);

    let (fl_name, fl_kind, fr_name, fr_kind) = if mirror {
        ("Kitchen", RoomKind::Kitchen, "LivingRoom", RoomKind::LivingRoom)
    } else {
        ("LivingRoom", RoomKind::LivingRoom, "Kitchen", RoomKind::Kitchen)
    };

    let (bl_name, bl_kind, br_name, br_kind) = match variant {
        1 => ("Bathroom", RoomKind::Bathroom, "Bedroom", RoomKind::Bedroom),
        2 => ("Bedroom", RoomKind::Bedroom, "StudyBathroom", RoomKind::Bathroom),
        _ => ("Bedroom", RoomKind::Bedroom, "Bathroom", RoomKind::Bathroom),
    };

    ctx.add_room(fl_name, fl_kind, -hw, split_x, split_z, hd, wall_mat);
    ctx.add_room(fr_name, fr_kind, split_x, hw, split_z, hd, wall_mat);
    ctx.add_room(bl_name, bl_kind, -hw, split_x, -hd, split_z, wall_mat);
    ctx.add_room(br_name, br_kind, split_x, hw, -hd, split_z, wall_mat);

    let use_full_walls =
        (split_z + hd) >= MIN_ENCLOSED_ROOM_SPAN_M && (hw - split_x.abs()) >= MIN_ENCLOSED_ROOM_SPAN_M;

    let left_door_x = (-hw + split_x) * 0.5;
    let right_door_x = (split_x + hw) * 0.5;
    ctx.add_wall_x(
        split_z,
        -hw,
        hw,
        &[
            (left_door_x, PREFERRED_DOORWAY_WIDTH_M),
            (right_door_x, PREFERRED_DOORWAY_WIDTH_M),
        ],
        !use_full_walls,
        wall_mat,
    );
    // Solid wall between back Bedroom and Bathroom.
    ctx.add_wall_z(split_x, -hd, split_z, &[], !use_full_walls, wall_mat);
    // Subtle breakfast-bar half-wall between front Living and Kitchen, stopping well short of +Z door.
    let bar_z_end = (hd - 2.35).max(split_z + 0.5);
    if bar_z_end > split_z + 0.7 {
        ctx.add_wall_z(split_x, split_z, bar_z_end, &[], true, wall_mat);
    }
}

/// Compact rustic cabin: open-plan layout with low half-walls so the orbit camera never clips.
fn build_log_cabin(ctx: &mut PlanBuilder<'_>, wall_mat: InteriorMaterial) {
    let hw = ctx.half_w;
    let hd = ctx.half_d;
    let split_z = -0.55;
    let split_x = 0.25;

    ctx.add_room("HearthLounge", RoomKind::HearthLounge, -hw, split_x, split_z, hd, wall_mat);
    ctx.add_room("Kitchenette", RoomKind::Kitchen, split_x, hw, split_z, hd, wall_mat);
    ctx.add_room("SleepingNook", RoomKind::Bedroom, -hw, split_x, -hd, split_z, wall_mat);
    ctx.add_room("BathCorner", RoomKind::Bathroom, split_x, hw, -hd, split_z, wall_mat);

    // Low half-walls with generous 2.2 m openings for airy camera movement.
    ctx.add_wall_x(
        split_z,
        -hw,
        hw,
        &[(-hw * 0.45, 2.2), (hw * 0.55, 2.0)],
        true,
        wall_mat,
    );
    ctx.add_wall_z(split_x, -hd, split_z, &[], true, wall_mat);
}

/// Military barracks: bunk room + mess hall + armory/supply storage.
fn build_barracks(ctx: &mut PlanBuilder<'_>, wall_mat: InteriorMaterial) {
    let hw = ctx.half_w;
    let hd = ctx.half_d;
    // Wide X layout (inner ~11.3 x 6.8 m): split along X so every room is >= 3.2 x 6.8 m!
    let left_x = -hw * 0.22;
    let right_x = hw * 0.42;

    ctx.add_room("BunkRoom", RoomKind::BunkRoom, -hw, left_x, -hd, hd, wall_mat);
    ctx.add_room("MessHall", RoomKind::MessHall, left_x, right_x, -hd, hd, wall_mat);
    ctx.add_room("Armory", RoomKind::Armory, right_x, hw, -hd, hd, wall_mat);

    ctx.add_wall_z(left_x, -hd, hd, &[(0.3, 2.2)], false, wall_mat);
    ctx.add_wall_z(right_x, -hd, hd, &[(0.3, 2.0)], false, wall_mat);
}

/// Commercial shop layout: spacious open front (2 zones) + partitioned back Storage + Office/Kitchen.
#[allow(clippy::too_many_arguments)]
fn build_retail_back_split(
    ctx: &mut PlanBuilder<'_>,
    wall_mat: InteriorMaterial,
    front_left: (&str, RoomKind),
    front_right: (&str, RoomKind),
    back_left: (&str, RoomKind),
    back_right: (&str, RoomKind),
    rng: &mut StdRng,
) {
    let hw = ctx.half_w;
    let hd = ctx.half_d;
    let back_d = (ctx.spec.inner_depth_m() * 0.32).clamp(MIN_ENCLOSED_ROOM_SPAN_M + 0.2, 4.2);
    let split_z = -hd + back_d;
    let front_split_x = (hw * 0.30) + rng.gen_range(-0.25..0.25);
    let back_split_x = rng.gen_range(-0.35..0.35);

    ctx.add_room(front_left.0, front_left.1, -hw, front_split_x, split_z, hd, wall_mat);
    ctx.add_room(front_right.0, front_right.1, front_split_x, hw, split_z, hd, wall_mat);
    ctx.add_room(back_left.0, back_left.1, -hw, back_split_x, -hd, split_z, wall_mat);
    ctx.add_room(back_right.0, back_right.1, back_split_x, hw, -hd, split_z, wall_mat);

    let full_walls = back_d >= MIN_ENCLOSED_ROOM_SPAN_M;
    let dl = (-hw + back_split_x) * 0.5;
    let dr = (back_split_x + hw) * 0.5;
    ctx.add_wall_x(
        split_z,
        -hw,
        hw,
        &[(dl, PREFERRED_DOORWAY_WIDTH_M), (dr, PREFERRED_DOORWAY_WIDTH_M)],
        !full_walls,
        wall_mat,
    );
    ctx.add_wall_z(back_split_x, -hd, split_z, &[], !full_walls, wall_mat);
}

/// Urban midrise ground-floor corporate office: reception, open desks, conference room, break/supply.
fn build_urban_office(ctx: &mut PlanBuilder<'_>, wall_mat: InteriorMaterial, rng: &mut StdRng) {
    let hw = ctx.half_w;
    let hd = ctx.half_d;
    let back_d = (ctx.spec.inner_depth_m() * 0.34).clamp(MIN_ENCLOSED_ROOM_SPAN_M + 0.2, 4.2);
    let split_z = -hd + back_d;
    let front_x = hw * 0.25;
    let back_x = rng.gen_range(-0.3..0.3);

    ctx.add_room("OpenOffice", RoomKind::Office, -hw, front_x, split_z, hd, wall_mat);
    ctx.add_room("Reception", RoomKind::Reception, front_x, hw, split_z, hd, wall_mat);
    ctx.add_room("ConferenceRoom", RoomKind::ConferenceRoom, -hw, back_x, -hd, split_z, wall_mat);
    ctx.add_room("BreakRoom", RoomKind::BreakRoom, back_x, hw, -hd, split_z, wall_mat);

    ctx.add_wall_x(
        split_z,
        -hw,
        hw,
        &[((-hw + back_x) * 0.5, 2.2), ((back_x + hw) * 0.5, 2.0)],
        false,
        wall_mat,
    );
    ctx.add_wall_z(back_x, -hd, split_z, &[], false, wall_mat);
}

/// Megablock corporate HQ lobby (~21 x 18 m inner): grand lobby/reception, elevator core,
/// side office + conference suite, mailroom/storage + break room.
fn build_megablock_lobby(ctx: &mut PlanBuilder<'_>, wall_mat: InteriorMaterial) {
    let hw = ctx.half_w;
    let hd = ctx.half_d;
    let side_w = (ctx.spec.inner_width_m() * 0.27).max(4.4);
    let left_x = -hw + side_w;
    let right_x = hw - side_w;
    let back_z = -hd * 0.28;

    ctx.add_room("GrandLobby", RoomKind::Lobby, left_x, right_x, back_z, hd, wall_mat);
    ctx.add_room("ElevatorConcourse", RoomKind::Concourse, left_x, right_x, -hd, back_z, wall_mat);
    ctx.add_room("ExecutiveOffice", RoomKind::Office, -hw, left_x, back_z, hd, wall_mat);
    ctx.add_room("ConferenceSuite", RoomKind::ConferenceRoom, -hw, left_x, -hd, back_z, wall_mat);
    ctx.add_room("LobbyReception", RoomKind::Reception, right_x, hw, back_z, hd, wall_mat);
    ctx.add_room("MailroomStorage", RoomKind::StorageRoom, right_x, hw, -hd, back_z, wall_mat);

    // Partition left office/conference wing and right back storage wing, keeping grand lobby airy.
    ctx.add_wall_z(left_x, -hd, hd, &[(hd * 0.45, 2.4), ((-hd + back_z) * 0.5, 2.4)], false, wall_mat);
    ctx.add_wall_x(back_z, -hw, left_x, &[((-hw + left_x) * 0.5, 2.0)], false, wall_mat);
    ctx.add_wall_z(right_x, -hd, back_z, &[((-hd + back_z) * 0.5, 2.2)], false, wall_mat);
    ctx.add_wall_x(back_z, right_x, hw, &[((right_x + hw) * 0.5, 2.2)], false, wall_mat);
}

/// Megablock commercial atrium (~21 x 18 m inner): central atrium, retail wing, cafe wing, back rooms.
fn build_megablock_atrium(ctx: &mut PlanBuilder<'_>, wall_mat: InteriorMaterial) {
    let hw = ctx.half_w;
    let hd = ctx.half_d;
    let wing_w = (ctx.spec.inner_width_m() * 0.26).max(4.4);
    let left_x = -hw + wing_w;
    let right_x = hw - wing_w;
    let back_z = -hd + 4.4;

    ctx.add_room("CentralAtrium", RoomKind::Atrium, left_x, right_x, back_z, hd, wall_mat);
    ctx.add_room("AtriumRetail", RoomKind::RetailFloor, -hw, left_x, back_z, hd, wall_mat);
    ctx.add_room("AtriumCafe", RoomKind::CafeSeating, right_x, hw, back_z, hd, wall_mat);
    ctx.add_room("AtriumOffice", RoomKind::Office, -hw, 0.0, -hd, back_z, wall_mat);
    ctx.add_room("AtriumStorage", RoomKind::StorageRoom, 0.0, hw, -hd, back_z, wall_mat);

    ctx.add_wall_x(back_z, -hw, hw, &[(-hw * 0.48, 2.4), (hw * 0.48, 2.4)], false, wall_mat);
    ctx.add_wall_z(0.0, -hd, back_z, &[], false, wall_mat);
    // Low sculptural half-walls framing the retail & cafe wings without closing off the atrium.
    ctx.add_wall_z(left_x, back_z, hd - 2.6, &[(0.5, 3.0)], true, wall_mat);
    ctx.add_wall_z(right_x, back_z, hd - 2.6, &[(0.5, 3.0)], true, wall_mat);
}

/// Grand neoclassical limestone bank hall: marble lobby, teller counter, reception, and vault archive.
fn build_business_bank_hall(ctx: &mut PlanBuilder<'_>, wall_mat: InteriorMaterial) {
    let hw = ctx.half_w;
    let hd = ctx.half_d;
    let back_z = (-hd + 3.2).min(-1.0);
    let side_x = hw * 0.25;

    ctx.add_room("BankMainHall", RoomKind::Reception, -hw, side_x, back_z, hd, wall_mat);
    ctx.add_room("TellerCounter", RoomKind::ServiceCounter, side_x, hw, back_z, hd, wall_mat);
    ctx.add_room("VaultArchive", RoomKind::ArchiveRoom, -hw, 0.0, -hd, back_z, wall_mat);
    ctx.add_room("ManagerSuite", RoomKind::Office, 0.0, hw, -hd, back_z, wall_mat);

    // Keep circulation generous around any central stairwell exclusion; low sculptural divider only.
    ctx.add_wall_x(
        back_z,
        -hw,
        hw,
        &[(-hw * 0.55, 2.2), (hw * 0.55, 2.2)],
        true,
        InteriorMaterial::MarbleTile,
    );
}

/// Open-perimeter multi-floor business layout adapting cleanly around a central stairwell core
/// on both mid-rise (`12.2 × 10.2 m`, attic `9.8 × 8.4 m`) and high-rise (`21 × 18 m`) footprints.
fn build_business_perimeter_floor(
    ctx: &mut PlanBuilder<'_>,
    wall_mat: InteriorMaterial,
    west: (&str, RoomKind),
    east: (&str, RoomKind),
    north: (&str, RoomKind),
    south: (&str, RoomKind),
    add_side_partitions: bool,
) {
    let hw = ctx.half_w;
    let hd = ctx.half_d;
    let inner_w = ctx.spec.inner_width_m();
    let wing_w = (inner_w * 0.34).clamp(2.8, 6.4);
    let north_z = (-hd + (ctx.spec.inner_depth_m() * 0.28).clamp(2.2, 4.4)).min(0.0);
    let south_z = (hd - (ctx.spec.inner_depth_m() * 0.26).clamp(2.0, 4.0)).max(north_z + 1.0);

    ctx.add_room(west.0, west.1, -hw, -hw + wing_w, north_z, south_z, wall_mat);
    ctx.add_room(east.0, east.1, hw - wing_w, hw, north_z, south_z, wall_mat);
    ctx.add_room(north.0, north.1, -hw, hw, -hd, north_z, wall_mat);
    ctx.add_room(south.0, south.1, -hw, hw, south_z, hd, wall_mat);

    // Fill the open central landing surrounding the stairwell shaft with matching textured flooring
    // instead of exposing bare structural ConcreteSlab (MaterialKey::Stone) around the railing.
    let center_floor_mat = match ctx.spec.archetype {
        BuildingArchetype::BusinessPenthouseLounge
        | BuildingArchetype::BusinessExecutiveSuite
        | BuildingArchetype::BusinessLoftStudio => InteriorMaterial::HardwoodFloor,
        _ => InteriorMaterial::CarpetOffice,
    };
    ctx.central_floor_fill = Some((-hw + wing_w, hw - wing_w, north_z, south_z, center_floor_mat));

    // Optional glass-partitioned back corner offices ONLY on wide podium floors so mid-rises stay airy.
    if add_side_partitions && inner_w >= 16.0 {
        let mid_wing_z = (north_z + south_z) * 0.5;
        ctx.add_wall_x(
            north_z,
            -hw,
            -hw + wing_w,
            &[(-hw + wing_w * 0.5, PREFERRED_DOORWAY_WIDTH_M)],
            false,
            wall_mat,
        );
        ctx.add_wall_x(
            north_z,
            hw - wing_w,
            hw,
            &[(hw - wing_w * 0.5, PREFERRED_DOORWAY_WIDTH_M)],
            false,
            wall_mat,
        );
        ctx.add_wall_z(
            -hw + wing_w,
            -hd,
            mid_wing_z,
            &[((-hd + north_z) * 0.5, PREFERRED_DOORWAY_WIDTH_M)],
            true,
            wall_mat,
        );
        ctx.add_wall_z(
            hw - wing_w,
            -hd,
            mid_wing_z,
            &[((-hd + north_z) * 0.5, PREFERRED_DOORWAY_WIDTH_M)],
            true,
            wall_mat,
        );
    }
}

fn build_front_back_shop(
    ctx: &mut PlanBuilder<'_>,
    wall_mat: InteriorMaterial,
    front_left: (&str, RoomKind),
    front_right: (&str, RoomKind),
    back: (&str, RoomKind),
) {
    let hw = ctx.half_w;
    let hd = ctx.half_d;
    let back_d = (ctx.spec.inner_depth_m() * 0.34).clamp(MIN_ENCLOSED_ROOM_SPAN_M + 0.1, 3.6);
    let split_z = -hd + back_d;
    let split_x = hw * 0.32;

    ctx.add_room(front_left.0, front_left.1, -hw, split_x, split_z, hd, wall_mat);
    ctx.add_room(front_right.0, front_right.1, split_x, hw, split_z, hd, wall_mat);
    ctx.add_room(back.0, back.1, -hw, hw, -hd, split_z, wall_mat);

    ctx.add_wall_x(split_z, -hw, hw, &[(0.0, 2.2)], back_d < MIN_ENCLOSED_ROOM_SPAN_M, wall_mat);
}

fn build_seafood_market(ctx: &mut PlanBuilder<'_>, wall_mat: InteriorMaterial) {
    let hw = ctx.half_w;
    let hd = ctx.half_d;
    let split_z = -hd + 3.2;
    let front_x = hw * 0.42;

    ctx.add_room("FishDisplayFloor", RoomKind::RetailFloor, -hw, front_x, split_z, hd, wall_mat);
    ctx.add_room("SeafoodCheckout", RoomKind::Checkout, front_x, hw, split_z, hd, wall_mat);
    ctx.add_room("FilletPrep", RoomKind::Kitchen, -hw, 0.0, -hd, split_z, wall_mat);
    ctx.add_room("ColdStorage", RoomKind::StorageRoom, 0.0, hw, -hd, split_z, wall_mat);

    ctx.add_wall_x(split_z, -hw, hw, &[(-hw * 0.45, 2.2), (hw * 0.45, 2.2)], false, wall_mat);
    ctx.add_wall_z(0.0, -hd, split_z, &[], false, wall_mat);
}

fn build_midway_booth(ctx: &mut PlanBuilder<'_>, wall_mat: InteriorMaterial) {
    let hw = ctx.half_w;
    let hd = ctx.half_d;
    let split_z = -hd + 2.95;

    ctx.add_room("PrizeCounter", RoomKind::Checkout, -hw, hw, split_z, hd, wall_mat);
    ctx.add_room("PrizeStockroom", RoomKind::StorageRoom, -hw, hw, -hd, split_z, wall_mat);

    ctx.add_wall_x(split_z, -hw, hw, &[(hw * 0.25, 2.0)], false, wall_mat);
}

fn build_arcade_hall(ctx: &mut PlanBuilder<'_>, wall_mat: InteriorMaterial) {
    let hw = ctx.half_w;
    let hd = ctx.half_d;
    let split_z = -hd + 3.1;
    let front_x = hw * 0.42;

    ctx.add_room("ArcadeFloor", RoomKind::ArcadeFloor, -hw, front_x, split_z, hd, wall_mat);
    ctx.add_room("PrizeRedemption", RoomKind::Checkout, front_x, hw, split_z, hd, wall_mat);
    ctx.add_room("RepairStorage", RoomKind::StorageRoom, -hw, 0.0, -hd, split_z, wall_mat);
    ctx.add_room("ArcadeOffice", RoomKind::Office, 0.0, hw, -hd, split_z, wall_mat);

    ctx.add_wall_x(split_z, -hw, hw, &[(-hw * 0.45, 2.0), (hw * 0.45, 2.0)], false, wall_mat);
    ctx.add_wall_z(0.0, -hd, split_z, &[], false, wall_mat);
}

fn build_wilderness_lodge(ctx: &mut PlanBuilder<'_>, wall_mat: InteriorMaterial) {
    let hw = ctx.half_w;
    let hd = ctx.half_d;
    let left_x = -hw * 0.34;
    let right_x = hw * 0.34;
    let split_z = -hd * 0.12;

    ctx.add_room("HearthLounge", RoomKind::HearthLounge, left_x, right_x, -hd, hd, wall_mat);
    ctx.add_room("DiningHall", RoomKind::DiningHall, -hw, left_x, split_z, hd, wall_mat);
    ctx.add_room("LodgeKitchen", RoomKind::Kitchen, -hw, left_x, -hd, split_z, wall_mat);
    ctx.add_room("LodgeReception", RoomKind::Reception, right_x, hw, split_z, hd, wall_mat);
    ctx.add_room("GuestBunkRoom", RoomKind::Bedroom, right_x, hw, -hd, split_z, wall_mat);

    ctx.add_wall_z(left_x, -hd, split_z, &[((-hd + split_z) * 0.5, 2.2)], false, wall_mat);
    ctx.add_wall_x(split_z, -hw, left_x, &[((-hw + left_x) * 0.5, 2.0)], false, wall_mat);
    ctx.add_wall_z(right_x, -hd, split_z, &[((-hd + split_z) * 0.5, 2.2)], false, wall_mat);
    ctx.add_wall_x(split_z, right_x, hw, &[((right_x + hw) * 0.5, 2.0)], false, wall_mat);
}

fn build_golf_clubhouse(ctx: &mut PlanBuilder<'_>, wall_mat: InteriorMaterial) {
    let hw = ctx.half_w;
    let hd = ctx.half_d;
    let split_z = -hd + 3.4;
    let front_x = hw * 0.25;

    ctx.add_room("ClubLounge", RoomKind::DiningHall, -hw, front_x, split_z, hd, wall_mat);
    ctx.add_room("ProShop", RoomKind::ProShop, front_x, hw, split_z, hd, wall_mat);
    ctx.add_room("LockerRoom", RoomKind::LockerRoom, -hw, hw, -hd, split_z, wall_mat);

    ctx.add_wall_x(split_z, -hw, hw, &[(0.0, 2.2)], false, wall_mat);
}

fn build_backstage_hall(ctx: &mut PlanBuilder<'_>, wall_mat: InteriorMaterial) {
    let hw = ctx.half_w;
    let hd = ctx.half_d;
    // Inner ~15.3 x 6.8 m: split into 3 wide side-by-side wings so depth stays full 6.8 m.
    let left_x = -hw * 0.34;
    let right_x = hw * 0.34;

    ctx.add_room("GreenRoom", RoomKind::GreenRoom, -hw, left_x, -hd, hd, wall_mat);
    ctx.add_room("DressingRoom", RoomKind::DressingRoom, left_x, right_x, -hd, hd, wall_mat);
    ctx.add_room("PropsStorage", RoomKind::StorageRoom, right_x, hw, -hd, hd, wall_mat);

    ctx.add_wall_z(left_x, -hd, hd, &[(0.2, 2.2)], false, wall_mat);
    ctx.add_wall_z(right_x, -hd, hd, &[(0.2, 2.2)], false, wall_mat);
}

fn build_harbor_office(ctx: &mut PlanBuilder<'_>, wall_mat: InteriorMaterial) {
    let hw = ctx.half_w;
    let hd = ctx.half_d;
    let split_z = -hd + 3.0;
    let back_x = 0.2;

    ctx.add_room("HarborReception", RoomKind::Reception, -hw, hw, split_z, hd, wall_mat);
    ctx.add_room("ChartOffice", RoomKind::Office, -hw, back_x, -hd, split_z, wall_mat);
    ctx.add_room("MarineGearStorage", RoomKind::StorageRoom, back_x, hw, -hd, split_z, wall_mat);

    ctx.add_wall_x(
        split_z,
        -hw,
        hw,
        &[((-hw + back_x) * 0.5, 2.0), ((back_x + hw) * 0.5, 2.0)],
        false,
        wall_mat,
    );
    ctx.add_wall_z(back_x, -hd, split_z, &[], false, wall_mat);
}

fn build_metro_concourse(ctx: &mut PlanBuilder<'_>, wall_mat: InteriorMaterial) {
    let hw = ctx.half_w;
    let hd = ctx.half_d;
    let split_z = -hd + 3.3;
    let front_x = hw * 0.36;

    ctx.add_room("CommuterConcourse", RoomKind::Concourse, -hw, front_x, split_z, hd, wall_mat);
    ctx.add_room("NewsstandCafe", RoomKind::ServiceCounter, front_x, hw, split_z, hd, wall_mat);
    ctx.add_room("TransitOffice", RoomKind::Office, -hw, hw, -hd, split_z, wall_mat);

    ctx.add_wall_x(split_z, -hw, hw, &[(0.0, 2.2)], false, wall_mat);
}

fn build_fair_pavilion(ctx: &mut PlanBuilder<'_>, wall_mat: InteriorMaterial) {
    let hw = ctx.half_w;
    let hd = ctx.half_d;
    let split_z = -hd + 3.2;

    ctx.add_room("ExhibitionHall", RoomKind::ExhibitHall, -hw, hw, split_z, hd, wall_mat);
    ctx.add_room("FairStorage", RoomKind::StorageRoom, -hw, hw, -hd, split_z, wall_mat);

    ctx.add_wall_x(split_z, -hw, hw, &[(0.0, 2.4)], false, wall_mat);
}

fn build_red_barn(ctx: &mut PlanBuilder<'_>, wall_mat: InteriorMaterial) {
    let hw = ctx.half_w;
    let hd = ctx.half_d;
    // Left side livestock stalls, wide open central aisle, back-left tack room, back-right feed storage
    // (automatically clipped around existing hayloft ramp exclusion at x ~ +5.2).
    let stall_x = -hw * 0.25;
    let back_z = -hd + 4.8;

    ctx.add_room("LivestockStalls", RoomKind::BarnStalls, -hw, stall_x, back_z, hd, wall_mat);
    ctx.add_room("BarnAisle", RoomKind::Concourse, stall_x, hw, back_z, hd, wall_mat);
    ctx.add_room("TackRoom", RoomKind::TackRoom, -hw, 0.0, -hd, back_z, wall_mat);
    ctx.add_room("FeedStorage", RoomKind::FeedStorage, 0.0, hw, -hd, back_z, wall_mat);

    // Low half-walls for back tack/feed rooms so the soaring barn timber loft stays open & readable.
    ctx.add_wall_x(back_z, -hw, 0.0, &[(-hw * 0.5, 2.2)], false, wall_mat);
    ctx.add_wall_z(0.0, -hd, back_z, &[], false, wall_mat);
}

fn build_stable_barn(ctx: &mut PlanBuilder<'_>, wall_mat: InteriorMaterial) {
    let hw = ctx.half_w;
    let hd = ctx.half_d;
    let right_x = hw * 0.30;
    let split_z = -0.2;

    ctx.add_room("HorseStalls", RoomKind::BarnStalls, -hw, right_x, -hd, hd, wall_mat);
    ctx.add_room("TackRoom", RoomKind::TackRoom, right_x, hw, split_z, hd, wall_mat);
    ctx.add_room("FeedStorage", RoomKind::FeedStorage, right_x, hw, -hd, split_z, wall_mat);

    ctx.add_wall_z(right_x, -hd, split_z, &[((-hd + split_z) * 0.5, 2.0)], false, wall_mat);
    ctx.add_wall_x(split_z, right_x, hw, &[((right_x + hw) * 0.5, 2.0)], false, wall_mat);
}

fn build_sawmill_hall(ctx: &mut PlanBuilder<'_>, wall_mat: InteriorMaterial) {
    let hw = ctx.half_w;
    let hd = ctx.half_d;
    let split_z = -hd + 3.5;

    ctx.add_room("SawmillFloor", RoomKind::Workshop, -hw, hw, split_z, hd, wall_mat);
    ctx.add_room("ToolStorage", RoomKind::StorageRoom, -hw, 0.0, -hd, split_z, wall_mat);
    ctx.add_room("ForemanOffice", RoomKind::Office, 0.0, hw, -hd, split_z, wall_mat);

    ctx.add_wall_x(split_z, -hw, hw, &[(-hw * 0.45, 2.2), (hw * 0.45, 2.0)], false, wall_mat);
    ctx.add_wall_z(0.0, -hd, split_z, &[], false, wall_mat);
}

/// Small farm shed (~6.0 x 4.2 m inner): completely open-plan for camera safety.
fn build_farm_silo_shed(ctx: &mut PlanBuilder<'_>, wall_mat: InteriorMaterial) {
    let hw = ctx.half_w;
    let hd = ctx.half_d;
    ctx.add_room("WorkbenchZone", RoomKind::Workshop, -hw, 0.0, -hd, hd, wall_mat);
    ctx.add_room("FeedBay", RoomKind::FeedStorage, 0.0, hw, -hd, hd, wall_mat);
}

/// Compact pump house (~6.9 x 6.1 m inner): open-plan with machinery & gauge desk.
fn build_pump_house(ctx: &mut PlanBuilder<'_>, wall_mat: InteriorMaterial) {
    let hw = ctx.half_w;
    let hd = ctx.half_d;
    ctx.add_room("PumpFloor", RoomKind::PumpRoom, -hw, hw * 0.2, -hd, hd, wall_mat);
    ctx.add_room("GaugeControl", RoomKind::ControlRoom, hw * 0.2, hw, -hd, hd, wall_mat);
}

fn build_boat_house(ctx: &mut PlanBuilder<'_>, wall_mat: InteriorMaterial) {
    let hw = ctx.half_w;
    let hd = ctx.half_d;
    let split_z = -hd + 3.0;
    let split_x = hw * 0.25;

    ctx.add_room("KayakBay", RoomKind::BoatBay, -hw, split_x, -hd, hd, wall_mat);
    ctx.add_room("RentalCounter", RoomKind::Checkout, split_x, hw, split_z, hd, wall_mat);
    ctx.add_room("GearStorage", RoomKind::StorageRoom, split_x, hw, -hd, split_z, wall_mat);

    // Low half-wall for gear storage nook so the boathouse stays spacious.
    ctx.add_wall_x(split_z, split_x, hw, &[((split_x + hw) * 0.5, 2.0)], true, wall_mat);
}

fn build_maritime_museum(ctx: &mut PlanBuilder<'_>, wall_mat: InteriorMaterial) {
    let hw = ctx.half_w;
    let hd = ctx.half_d;
    let split_z = -hd + 3.0;
    let front_x = hw * 0.35;

    ctx.add_room("ArtifactGallery", RoomKind::ExhibitHall, -hw, front_x, split_z, hd, wall_mat);
    ctx.add_room("MuseumTickets", RoomKind::Reception, front_x, hw, split_z, hd, wall_mat);
    ctx.add_room("MaritimeArchive", RoomKind::ArchiveRoom, -hw, hw, -hd, split_z, wall_mat);

    ctx.add_wall_x(split_z, -hw, hw, &[(0.0, 2.2)], false, wall_mat);
}

fn build_observatory_core(ctx: &mut PlanBuilder<'_>, wall_mat: InteriorMaterial) {
    let hw = ctx.half_w;
    let hd = ctx.half_d;
    let split_z = -hd + 4.0;

    ctx.add_room("ControlDeck", RoomKind::ControlRoom, -hw, hw, split_z, hd, wall_mat);
    ctx.add_room("ResearchOffice", RoomKind::Office, -hw, 0.0, -hd, split_z, wall_mat);
    ctx.add_room("StarChartArchive", RoomKind::ArchiveRoom, 0.0, hw, -hd, split_z, wall_mat);

    ctx.add_wall_x(split_z, -hw, hw, &[(-hw * 0.48, 2.2), (hw * 0.48, 2.2)], false, wall_mat);
    ctx.add_wall_z(0.0, -hd, split_z, &[], false, wall_mat);
}

fn build_aquarium_hall(ctx: &mut PlanBuilder<'_>, wall_mat: InteriorMaterial) {
    let hw = ctx.half_w;
    let hd = ctx.half_d;
    // Perimeter layout surrounding central tank exclusion (~10 x 4.4 m at z = -2.5).
    let wing_x = hw * 0.48;
    let front_z = hd * 0.22;
    let back_z = -hd + 3.8;

    ctx.add_room("GiftShop", RoomKind::RetailFloor, -hw, -wing_x * 0.5, front_z, hd, wall_mat);
    ctx.add_room("TicketDesk", RoomKind::Reception, wing_x * 0.5, hw, front_z, hd, wall_mat);
    ctx.add_room("ViewingGallery", RoomKind::ExhibitHall, -hw, hw, back_z, front_z, wall_mat);
    ctx.add_room("FilterPumpRoom", RoomKind::PumpRoom, -hw, hw, -hd, back_z, wall_mat);

    // Back filter room partitions clipped cleanly if tank exclusion extends near back_z.
    ctx.add_wall_x(back_z, -hw, -wing_x * 0.4, &[(-hw * 0.72, 2.2)], false, wall_mat);
    ctx.add_wall_x(back_z, wing_x * 0.4, hw, &[(hw * 0.72, 2.2)], false, wall_mat);
}

fn build_planetarium_hall(ctx: &mut PlanBuilder<'_>, wall_mat: InteriorMaterial) {
    let hw = ctx.half_w;
    let hd = ctx.half_d;
    // Perimeter wings + back control booth surrounding central MoonBounce exclusion at (0, +2).
    let wing_x = hw * 0.48;
    let back_z = -hd + 3.8;

    ctx.add_room("SpaceExhibitWest", RoomKind::ExhibitHall, -hw, -wing_x, back_z, hd, wall_mat);
    ctx.add_room("TicketLobbyEast", RoomKind::Reception, wing_x, hw, back_z, hd, wall_mat);
    ctx.add_room("CenterDomeFloor", RoomKind::Atrium, -wing_x, wing_x, back_z, hd, wall_mat);
    ctx.add_room("ProjectionBooth", RoomKind::ControlRoom, -hw, hw, -hd, back_z, wall_mat);

    ctx.add_wall_x(back_z, -hw, hw, &[(-hw * 0.55, 2.2), (hw * 0.55, 2.2)], false, wall_mat);
}

fn build_botanical_conservatory(ctx: &mut PlanBuilder<'_>, wall_mat: InteriorMaterial) {
    let hw = ctx.half_w;
    let hd = ctx.half_d;
    // Open glass conservatory with perimeter potting/planter zones around center sprinkler.
    let back_z = -hd + 4.2;

    ctx.add_room("PottingGallery", RoomKind::ConservatoryZone, -hw, hw, back_z, hd, wall_mat);
    ctx.add_room("GardenToolNook", RoomKind::StorageRoom, 0.0, hw, -hd, back_z, wall_mat);
    ctx.add_room("SeedlingBeds", RoomKind::ConservatoryZone, -hw, 0.0, -hd, back_z, wall_mat);

    ctx.add_wall_x(back_z, 0.5, hw, &[(hw * 0.55, 2.2)], true, wall_mat);
}

/// Compact elevated lookout cab (~6.9 x 6.9 m inner): open-plan around central firefinder pedestal.
fn build_lookout_cab(ctx: &mut PlanBuilder<'_>, wall_mat: InteriorMaterial) {
    let hw = ctx.half_w;
    let hd = ctx.half_d;
    let split_z = -0.8;

    ctx.add_room("FirefinderDeck", RoomKind::LookoutDeck, -hw, hw, split_z, hd, wall_mat);
    ctx.add_room("RadioLogDesk", RoomKind::ControlRoom, -hw, 0.0, -hd, split_z, wall_mat);
    ctx.add_room("LookoutBunk", RoomKind::Bedroom, 0.0, hw, -hd, split_z, wall_mat);
}

/// Clock tower ground floor (~9.3 x 9.3 m inner): open-plan perimeter respecting existing stairs.
fn build_clock_tower_ground(ctx: &mut PlanBuilder<'_>, wall_mat: InteriorMaterial) {
    let hw = ctx.half_w;
    let hd = ctx.half_d;
    let split_z = -0.6;

    ctx.add_room("HorologyWorkshop", RoomKind::Workshop, -hw, 0.0, -hd, hd, wall_mat);
    ctx.add_room("GearExhibit", RoomKind::ExhibitHall, 0.0, hw, split_z, hd, wall_mat);
    ctx.add_room("ClockArchive", RoomKind::ArchiveRoom, 0.0, hw, -hd, split_z, wall_mat);
}
