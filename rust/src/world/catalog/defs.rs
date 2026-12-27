//! Exhaustive canonical catalogue asset registry (`CatalogAssetId`) and static metadata specs.
//!
//! Pure-Rust (Godot-free). Every atomic asset across buildings, interiors, districts, landmarks,
//! caves, foliage, and gags lives in ONE canonical enum so zero dual registries or duplicate
//! paths exist anywhere in the codebase.

use crate::world::catalog::{
    CatalogAssetSpec, CatalogCategory, CatalogColliderSpec, CatalogOriginKind,
    INDOOR_LARGE_VIS_RANGE_M, INDOOR_MEDIUM_VIS_RANGE_M, INDOOR_SMALL_VIS_RANGE_M,
};

const NO_COL: &[CatalogColliderSpec] = &[];

// Shared building visibility tiers.
const VIS_HOUSE_M: f32 = 360.0;
const VIS_MIDRISE_M: f32 = 285.0;
const VIS_MEGABLOCK_M: f32 = 1250.0;
const VIS_SKYLINE_M: f32 = 1400.0;
const VIS_SILO_M: f32 = 420.0;

// Shared outdoor visibility tiers.
const VIS_OUTDOOR_SMALL_M: f32 = 76.0;
const VIS_OUTDOOR_MED_M: f32 = 120.0;
const VIS_OUTDOOR_LARGE_M: f32 = 220.0;
const VIS_TREE_M: f32 = 420.0;
const VIS_GAG_M: f32 = 190.0;

/// Helper macro to declare a `&'static CatalogAssetSpec` concisely without losing static typing.
macro_rules! spec {
    (
        $id:ident, $slug:literal, $cat:ident, $orig:ident, $indoor:expr,
        min: [$minx:expr, $miny:expr, $minz:expr],
        max: [$maxx:expr, $maxy:expr, $maxz:expr],
        cols: $cols:expr,
        vis: $vis:expr,
        shadow: $shadow:expr
    ) => {
        {
            const SPEC: CatalogAssetSpec = CatalogAssetSpec {
                id: CatalogAssetId::$id,
                slug: $slug,
                category: CatalogCategory::$cat,
                origin_kind: CatalogOriginKind::$orig,
                is_indoor: $indoor,
                local_bounds_min_m: [$minx, $miny, $minz],
                local_bounds_max_m: [$maxx, $maxy, $maxz],
                colliders: $cols,
                visibility_range_end_m: $vis,
                cast_shadow: $shadow && !$indoor,
            };
            &SPEC
        }
    };
}

/// Canonical identifier for every atomic standalone `.tscn` asset in `res://scenes/catalog/`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CatalogAssetId {
    // -----------------------------------------------------------------------
    // 1. Buildings (pure-architecture enterable shells, zero interior/exterior props)
    // -----------------------------------------------------------------------
    NeighborhoodHouseCream,
    NeighborhoodHouseYellow,
    NeighborhoodHouseBlue,
    NeighborhoodHouseMint,
    SuburbanHouseYellow,
    SuburbanHouseBlue,
    SuburbanHouseMint,
    LogCabin,
    StripShopBlue,
    StripShopYellow,
    StripShopCoral,
    FarmShed,
    FarmSilo,
    UrbanMidriseBrick,
    UrbanMidriseCream,
    UrbanMidriseEco,
    MegaBlockArtDeco,
    MegaBlockSlate,
    MegaBlockGlass,
    SkylineTower01,
    SkylineTower02,
    SkylineTower03,
    SkylineTower04,
    SkylineTower05,
    SkylineTower06,
    SkylineTower07,
    SkylineTower08,
    SkylineTower09,

    // -----------------------------------------------------------------------
    // 2. Furniture (standalone atomic interior & outdoor pieces)
    // -----------------------------------------------------------------------
    BedDoubleCoral,
    BedDoubleNavy,
    BedSingleSage,
    BunkBedBlue,
    BunkBedWarm,
    NightstandWood,
    NightstandDark,
    DresserWood,
    DresserDark,
    WardrobeWood,
    WardrobeDark,
    Footlocker,
    SofaNavy,
    SofaVelvet,
    SofaWarm,
    SofaFabric,
    SofaCabin,
    ArmchairFabric,
    ArmchairWarm,
    ArmchairNavy,
    ArmchairVelvet,
    CoffeeTableWood,
    CoffeeTableMarble,
    TvStandWood,
    TvStandDark,
    BookshelfMedium,
    BookshelfWide,
    HearthFireplace,
    DiningTableSmall,
    DiningTableLarge,
    DiningChair,
    KitchenSinkCabinet,
    KitchenBaseCabinet,
    KitchenWallCabinet,
    StainlessSinkStation,
    StainlessPrepCounter,
    Bathtub,
    BathroomVanity,
    Toilet,
    TowelRack,
    RetailGondola,
    RetailEndcap,
    RetailWallShelf,
    CheckoutCounterGrocery,
    CheckoutCounterWood,
    CheckoutCounterMarble,
    CheckoutCounterCoral,
    CheckoutCounterYellow,
    CafeCounter,
    BistroTableMarble,
    BistroTableWood,
    BistroChair,
    CafeBistroTable,
    CafeStool,
    BoutiqueDisplayTable,
    GarmentRack,
    StandingMirror,
    ProduceBin,
    SeafoodIceCounter,
    MarketStall,
    OfficeDeskWainscot,
    OfficeDeskDark,
    OfficeChair,
    FilingCabinet,
    ConferenceTableMedium,
    ConferenceTableLarge,
    ReceptionDeskStandard,
    ReceptionDeskGrand,
    ElevatorDoor,
    CommuterBench,
    TicketKiosk,
    StorageRack,
    CellarStorageShelfWood,
    CellarStorageShelfSteel,
    GymLocker,
    VanityTable,
    VanityStool,
    LivestockStall,
    Workbench,
    SawBench,
    LumberRack,
    PumpTurbine,
    KayakRack,
    PottingBench,
    MuseumDisplayCaseMarble,
    MuseumDisplayCaseDark,
    MuseumDisplayCaseVelvet,
    MuseumPedestal,
    FirefinderPedestal,
    ParkBench,
    SkateBench,
    PicnicTable,
    WoodenCiderVat,

    // -----------------------------------------------------------------------
    // 3. Appliances
    // -----------------------------------------------------------------------
    RefrigeratorWhite,
    RefrigeratorStainless,
    KitchenStove,
    RangeHood,
    Microwave,
    EspressoMachine,
    PastryDisplayCase,
    WaterCooler,
    ChilledCoolerCase,
    RooftopHvacUnit,
    RooftopHvacUnitSmall,

    // -----------------------------------------------------------------------
    // 4. Electronics
    // -----------------------------------------------------------------------
    FlatScreenTv,
    BookshelfSpeaker,
    ComputerMonitor,
    KeyboardMouseSet,
    PosRegister,
    ElevatorCallPanel,
    ControlConsole,
    ArcadeCabinetCoral,
    ArcadeCabinetBlue,
    ArcadeCabinetYellow,
    JukeboxAmp,
    StageSpeakerStack,
    RooftopAntenna,
    RooftopAntennaShort,

    // -----------------------------------------------------------------------
    // 5. Lighting
    // -----------------------------------------------------------------------
    TableLamp,
    DeskLamp,
    FloorLamp,
    VanityLightBar,
    WallSconceBrass,
    WallSconceIron,
    WallSconceGlobe,
    CeilingPendantBrass,
    CeilingPendantIron,
    CeilingLantern,
    CeilingTrofferSteel,
    CeilingTrofferBrass,
    CeilingRecessedSteel,
    CeilingRecessedBrass,
    StreetLamp,
    PlazaLightPole,
    RailStationLantern,
    HangingLanternWarm,
    HangingLanternCyan,
    HangingLanternShroom,

    // -----------------------------------------------------------------------
    // 6. Decor
    // -----------------------------------------------------------------------
    AreaRug,
    WelcomeMatRug,
    WelcomeMatOffice,
    WelcomeMatVelvet,
    WallArtLandscape01,
    WallArtLandscape02,
    WallArtLandscape03,
    WallArtLandscape04,
    WallArtPortrait01,
    WallArtPortrait02,
    WallArtPortrait03,
    WallArtPortrait04,
    WallMirror,
    HollywoodMirror,
    WindowCurtainsBlue,
    WindowCurtainsWarm,
    WindowCurtainsFabric,
    WallMenuBoard,
    WallMenuBoardLit,
    ShopMenuPlaque,
    PresentationBoard,
    BookStack,
    ServingTray,
    CenterpieceBowl,
    TableMenuTent,
    FoldedApparelStackRed,
    FoldedApparelStackBlue,
    FoldedApparelStackMint,
    StorageBoxCardboard,
    StorageCrateWood,
    StorageDrumSteel,
    HayManger,
    WaterBucket,
    BenchVise,
    ToolboxRed,
    StoredKayakYellow,
    StoredKayakCoral,
    TerracottaPotPlant,
    WateringCan,
    WindowFlowerBox,
    AwningStripedShop,
    AwningStripedTan,
    AwningStripedCoral,
    AwningStripedCoralSide,
    ShopNameplateSign,
    MarketDisplayJarCoral,
    MarketDisplayJarGold,
    MarketDisplayCrate,
    MuseumPainting,
    VelvetRope,
    CaveStashMarker,
    GolfFlagstick,

    // -----------------------------------------------------------------------
    // 7. Outdoor Infrastructure, Maritime, Farm, Rail & Cave Structures
    // -----------------------------------------------------------------------
    CafePatioUmbrella,
    FarmWagon,
    HayBaleBlock,
    HayBaleBlockSmall,
    HayBaleBlockLarge,
    RailStationPlatform,
    RailStationCanopy,
    RailGradeCrossing,
    FencePanel4m,
    FarmHedgerow,
    MailboxPost,
    FireHydrant,
    GraniteBollard,
    MooringBollard,
    TrailSignpost,
    CaveClueSignpost,
    CampTentBlue,
    CampTentYellow,
    CampfireStoneRing,
    CampfireEmbers,
    BackyardPool,
    MarinaFingerPier,
    SailboatMoored,
    FoodTruck,
    NewsstandKiosk,
    BoardwalkKiosk,
    RooftopWaterTower,
    FortCannon,
    MuseumColumn,
    VaultColumnBrass,
    VaultColumnStone,
    RelicPedestalStone,
    RelicPedestalWood,
    RelicPedestalBrass,
    RelicPedestalSteel,
    StoneMarkerCairnCyan,
    StoneMarkerCairnWarm,
    StoneMarkerCairnGold,
    StoneMarkerCairnSea,

    // -----------------------------------------------------------------------
    // 8. Foliage, Natural & Cave Flora/Minerals
    // -----------------------------------------------------------------------
    TreePine,
    TreeOak,
    TreePlanter,
    HangingApple,
    PottedMiniTree,
    PottedShrub,
    FlowerPlanter,
    FloorPlanterTerracotta,
    FloorPlanterMarble,
    FloorPlanterWood,
    BushCluster,
    WildflowerPatch,
    GrassTuft,
    CattailReeds,
    BoulderGranite,
    TimberLog,
    TimberChock,
    FallenLog,
    HaystackRick,
    CaveStalactiteRock,
    CaveStalactiteStone,
    CaveCrystalCyan,
    CaveCrystalAmethyst,
    GlowshroomCyan,
    GlowshroomAmber,

    // -----------------------------------------------------------------------
    // 9. Gags & Activity Markers
    // -----------------------------------------------------------------------
    TrampolinePad,
    GeyserPad,
    BounceMushroomPad,
    CaveGeyserPad,
    HoardDen,
    GoldenFerretTrophy,
    StuntRing,
    ActivityBeacon,
    SecretRelic,
    HighStrikerGame,
    PinballBumper,
    ExpressHornPost,
}

impl CatalogAssetId {
    /// Exhaustive list of every canonical catalogue asset in deterministic order.
    pub const ALL: &'static [Self] = &[
        // Buildings (28)
        Self::NeighborhoodHouseCream,
        Self::NeighborhoodHouseYellow,
        Self::NeighborhoodHouseBlue,
        Self::NeighborhoodHouseMint,
        Self::SuburbanHouseYellow,
        Self::SuburbanHouseBlue,
        Self::SuburbanHouseMint,
        Self::LogCabin,
        Self::StripShopBlue,
        Self::StripShopYellow,
        Self::StripShopCoral,
        Self::FarmShed,
        Self::FarmSilo,
        Self::UrbanMidriseBrick,
        Self::UrbanMidriseCream,
        Self::UrbanMidriseEco,
        Self::MegaBlockArtDeco,
        Self::MegaBlockSlate,
        Self::MegaBlockGlass,
        Self::SkylineTower01,
        Self::SkylineTower02,
        Self::SkylineTower03,
        Self::SkylineTower04,
        Self::SkylineTower05,
        Self::SkylineTower06,
        Self::SkylineTower07,
        Self::SkylineTower08,
        Self::SkylineTower09,
        // Furniture (93)
        Self::BedDoubleCoral,
        Self::BedDoubleNavy,
        Self::BedSingleSage,
        Self::BunkBedBlue,
        Self::BunkBedWarm,
        Self::NightstandWood,
        Self::NightstandDark,
        Self::DresserWood,
        Self::DresserDark,
        Self::WardrobeWood,
        Self::WardrobeDark,
        Self::Footlocker,
        Self::SofaNavy,
        Self::SofaVelvet,
        Self::SofaWarm,
        Self::SofaFabric,
        Self::SofaCabin,
        Self::ArmchairFabric,
        Self::ArmchairWarm,
        Self::ArmchairNavy,
        Self::ArmchairVelvet,
        Self::CoffeeTableWood,
        Self::CoffeeTableMarble,
        Self::TvStandWood,
        Self::TvStandDark,
        Self::BookshelfMedium,
        Self::BookshelfWide,
        Self::HearthFireplace,
        Self::DiningTableSmall,
        Self::DiningTableLarge,
        Self::DiningChair,
        Self::KitchenSinkCabinet,
        Self::KitchenBaseCabinet,
        Self::KitchenWallCabinet,
        Self::StainlessSinkStation,
        Self::StainlessPrepCounter,
        Self::Bathtub,
        Self::BathroomVanity,
        Self::Toilet,
        Self::TowelRack,
        Self::RetailGondola,
        Self::RetailEndcap,
        Self::RetailWallShelf,
        Self::CheckoutCounterGrocery,
        Self::CheckoutCounterWood,
        Self::CheckoutCounterMarble,
        Self::CheckoutCounterCoral,
        Self::CheckoutCounterYellow,
        Self::CafeCounter,
        Self::BistroTableMarble,
        Self::BistroTableWood,
        Self::BistroChair,
        Self::CafeBistroTable,
        Self::CafeStool,
        Self::BoutiqueDisplayTable,
        Self::GarmentRack,
        Self::StandingMirror,
        Self::ProduceBin,
        Self::SeafoodIceCounter,
        Self::MarketStall,
        Self::OfficeDeskWainscot,
        Self::OfficeDeskDark,
        Self::OfficeChair,
        Self::FilingCabinet,
        Self::ConferenceTableMedium,
        Self::ConferenceTableLarge,
        Self::ReceptionDeskStandard,
        Self::ReceptionDeskGrand,
        Self::ElevatorDoor,
        Self::CommuterBench,
        Self::TicketKiosk,
        Self::StorageRack,
        Self::CellarStorageShelfWood,
        Self::CellarStorageShelfSteel,
        Self::GymLocker,
        Self::VanityTable,
        Self::VanityStool,
        Self::LivestockStall,
        Self::Workbench,
        Self::SawBench,
        Self::LumberRack,
        Self::PumpTurbine,
        Self::KayakRack,
        Self::PottingBench,
        Self::MuseumDisplayCaseMarble,
        Self::MuseumDisplayCaseDark,
        Self::MuseumDisplayCaseVelvet,
        Self::MuseumPedestal,
        Self::FirefinderPedestal,
        Self::ParkBench,
        Self::SkateBench,
        Self::PicnicTable,
        Self::WoodenCiderVat,
        // Appliances (11)
        Self::RefrigeratorWhite,
        Self::RefrigeratorStainless,
        Self::KitchenStove,
        Self::RangeHood,
        Self::Microwave,
        Self::EspressoMachine,
        Self::PastryDisplayCase,
        Self::WaterCooler,
        Self::ChilledCoolerCase,
        Self::RooftopHvacUnit,
        Self::RooftopHvacUnitSmall,
        // Electronics (14)
        Self::FlatScreenTv,
        Self::BookshelfSpeaker,
        Self::ComputerMonitor,
        Self::KeyboardMouseSet,
        Self::PosRegister,
        Self::ElevatorCallPanel,
        Self::ControlConsole,
        Self::ArcadeCabinetCoral,
        Self::ArcadeCabinetBlue,
        Self::ArcadeCabinetYellow,
        Self::JukeboxAmp,
        Self::StageSpeakerStack,
        Self::RooftopAntenna,
        Self::RooftopAntennaShort,
        // Lighting (20)
        Self::TableLamp,
        Self::DeskLamp,
        Self::FloorLamp,
        Self::VanityLightBar,
        Self::WallSconceBrass,
        Self::WallSconceIron,
        Self::WallSconceGlobe,
        Self::CeilingPendantBrass,
        Self::CeilingPendantIron,
        Self::CeilingLantern,
        Self::CeilingTrofferSteel,
        Self::CeilingTrofferBrass,
        Self::CeilingRecessedSteel,
        Self::CeilingRecessedBrass,
        Self::StreetLamp,
        Self::PlazaLightPole,
        Self::RailStationLantern,
        Self::HangingLanternWarm,
        Self::HangingLanternCyan,
        Self::HangingLanternShroom,
        // Decor (51)
        Self::AreaRug,
        Self::WelcomeMatRug,
        Self::WelcomeMatOffice,
        Self::WelcomeMatVelvet,
        Self::WallArtLandscape01,
        Self::WallArtLandscape02,
        Self::WallArtLandscape03,
        Self::WallArtLandscape04,
        Self::WallArtPortrait01,
        Self::WallArtPortrait02,
        Self::WallArtPortrait03,
        Self::WallArtPortrait04,
        Self::WallMirror,
        Self::HollywoodMirror,
        Self::WindowCurtainsBlue,
        Self::WindowCurtainsWarm,
        Self::WindowCurtainsFabric,
        Self::WallMenuBoard,
        Self::WallMenuBoardLit,
        Self::ShopMenuPlaque,
        Self::PresentationBoard,
        Self::BookStack,
        Self::ServingTray,
        Self::CenterpieceBowl,
        Self::TableMenuTent,
        Self::FoldedApparelStackRed,
        Self::FoldedApparelStackBlue,
        Self::FoldedApparelStackMint,
        Self::StorageBoxCardboard,
        Self::StorageCrateWood,
        Self::StorageDrumSteel,
        Self::HayManger,
        Self::WaterBucket,
        Self::BenchVise,
        Self::ToolboxRed,
        Self::StoredKayakYellow,
        Self::StoredKayakCoral,
        Self::TerracottaPotPlant,
        Self::WateringCan,
        Self::WindowFlowerBox,
        Self::AwningStripedShop,
        Self::AwningStripedTan,
        Self::AwningStripedCoral,
        Self::AwningStripedCoralSide,
        Self::ShopNameplateSign,
        Self::MarketDisplayJarCoral,
        Self::MarketDisplayJarGold,
        Self::MarketDisplayCrate,
        Self::MuseumPainting,
        Self::VelvetRope,
        Self::CaveStashMarker,
        Self::GolfFlagstick,
        // Outdoor (38)
        Self::CafePatioUmbrella,
        Self::FarmWagon,
        Self::HayBaleBlock,
        Self::HayBaleBlockSmall,
        Self::HayBaleBlockLarge,
        Self::RailStationPlatform,
        Self::RailStationCanopy,
        Self::RailGradeCrossing,
        Self::FencePanel4m,
        Self::FarmHedgerow,
        Self::MailboxPost,
        Self::FireHydrant,
        Self::GraniteBollard,
        Self::MooringBollard,
        Self::TrailSignpost,
        Self::CaveClueSignpost,
        Self::CampTentBlue,
        Self::CampTentYellow,
        Self::CampfireStoneRing,
        Self::CampfireEmbers,
        Self::BackyardPool,
        Self::MarinaFingerPier,
        Self::SailboatMoored,
        Self::FoodTruck,
        Self::NewsstandKiosk,
        Self::BoardwalkKiosk,
        Self::RooftopWaterTower,
        Self::FortCannon,
        Self::MuseumColumn,
        Self::VaultColumnBrass,
        Self::VaultColumnStone,
        Self::RelicPedestalStone,
        Self::RelicPedestalWood,
        Self::RelicPedestalBrass,
        Self::RelicPedestalSteel,
        Self::StoneMarkerCairnCyan,
        Self::StoneMarkerCairnWarm,
        Self::StoneMarkerCairnGold,
        Self::StoneMarkerCairnSea,
        // Foliage (25)
        Self::TreePine,
        Self::TreeOak,
        Self::TreePlanter,
        Self::HangingApple,
        Self::PottedMiniTree,
        Self::PottedShrub,
        Self::FlowerPlanter,
        Self::FloorPlanterTerracotta,
        Self::FloorPlanterMarble,
        Self::FloorPlanterWood,
        Self::BushCluster,
        Self::WildflowerPatch,
        Self::GrassTuft,
        Self::CattailReeds,
        Self::BoulderGranite,
        Self::TimberLog,
        Self::TimberChock,
        Self::FallenLog,
        Self::HaystackRick,
        Self::CaveStalactiteRock,
        Self::CaveStalactiteStone,
        Self::CaveCrystalCyan,
        Self::CaveCrystalAmethyst,
        Self::GlowshroomCyan,
        Self::GlowshroomAmber,
        // Gags (12)
        Self::TrampolinePad,
        Self::GeyserPad,
        Self::BounceMushroomPad,
        Self::CaveGeyserPad,
        Self::HoardDen,
        Self::GoldenFerretTrophy,
        Self::StuntRing,
        Self::ActivityBeacon,
        Self::SecretRelic,
        Self::HighStrikerGame,
        Self::PinballBumper,
        Self::ExpressHornPost,
    ];

    /// Look up a `CatalogAssetId` by its canonical ASCII `snake_case` slug.
    pub fn from_slug(slug: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|&id| catalog_spec(id).slug == slug)
    }

    /// Return the static [`CatalogAssetSpec`] for this asset.
    pub const fn spec(self) -> &'static CatalogAssetSpec {
        catalog_spec(self)
    }
}

// Reusable static collider slices for assets sharing exact physical geometry.
const COL_BED_DOUBLE: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("MattressCol", 0.0, 0.26, 0.03, 1.60, 0.22, 1.86),
    CatalogColliderSpec::box_from_y("HeadboardCol", 0.0, 0.0, -0.95, 1.74, 1.12, 0.11),
];
const COL_BED_SINGLE: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("MattressCol", 0.0, 0.26, 0.03, 0.98, 0.22, 1.86),
    CatalogColliderSpec::box_from_y("HeadboardCol", 0.0, 0.0, -0.95, 1.12, 1.12, 0.11),
];
const COL_BUNK_BED: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("LowerBunkCol", 0.0, 0.18, 0.0, 1.06, 0.34, 1.98),
    CatalogColliderSpec::box_from_y("UpperBunkCol", 0.0, 1.18, 0.0, 1.06, 0.34, 1.98),
];
const COL_NIGHTSTAND: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("BodyCol", 0.0, 0.06, 0.0, 0.54, 0.50, 0.46),
];
const COL_DRESSER: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("BodyCol", 0.0, 0.08, 0.0, 1.34, 0.84, 0.50),
];
const COL_WARDROBE: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("BodyCol", 0.0, 0.08, 0.0, 1.12, 1.94, 0.56),
];
const COL_FOOTLOCKER: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("BodyCol", 0.0, 0.0, 0.0, 0.92, 0.44, 0.48),
];
const COL_SOFA: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("BaseCol", 0.0, 0.08, 0.02, 2.06, 0.20, 0.84),
    CatalogColliderSpec::box_from_y("BackCol", 0.0, 0.28, -0.34, 2.06, 0.56, 0.16),
];
const COL_ARMCHAIR: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("BaseCol", 0.0, 0.08, 0.02, 0.92, 0.20, 0.82),
    CatalogColliderSpec::box_from_y("BackCol", 0.0, 0.28, -0.33, 0.92, 0.54, 0.15),
];
const COL_COFFEE_TABLE: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("TopCol", 0.0, 0.40, 0.0, 1.26, 0.06, 0.68),
];
const COL_TV_STAND: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("BodyCol", 0.0, 0.06, 0.0, 1.56, 0.48, 0.46),
];
const COL_BOOKSHELF_MED: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("PlinthCol", 0.0, 0.0, 0.0, 1.50, 0.14, 0.42),
    CatalogColliderSpec::box_from_y("BackCol", 0.0, 0.14, -0.18, 1.50, 1.80, 0.06),
];
const COL_BOOKSHELF_WIDE: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("PlinthCol", 0.0, 0.0, 0.0, 2.00, 0.14, 0.42),
    CatalogColliderSpec::box_from_y("BackCol", 0.0, 0.14, -0.18, 2.00, 1.80, 0.06),
];
const COL_HEARTH: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("HearthCol", 0.0, 0.0, 0.08, 2.38, 0.16, 0.88),
    CatalogColliderSpec::box_from_y("FirebackCol", 0.0, 0.16, -0.14, 2.24, 1.32, 0.40),
];
const COL_DINING_SMALL: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("TopCol", 0.0, 0.70, 0.0, 1.26, 0.06, 0.92),
];
const COL_DINING_LARGE: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("TopCol", 0.0, 0.70, 0.0, 1.78, 0.06, 0.92),
];
const COL_DINING_CHAIR: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("SeatCol", 0.0, 0.40, 0.0, 0.44, 0.08, 0.44),
];
const COL_KITCHEN_90: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("BaseCol", 0.0, 0.08, 0.0, 0.90, 0.82, 0.68),
];
const COL_KITCHEN_70: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("BaseCol", 0.0, 0.08, 0.0, 0.70, 0.82, 0.68),
];
const COL_KITCHEN_STOVE: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("BodyCol", 0.0, 0.08, 0.0, 0.68, 0.82, 0.68),
];
const COL_BATHTUB: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("TubCol", 0.0, 0.0, 0.0, 1.62, 0.56, 0.76),
];
const COL_BATH_VANITY: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("CabinetCol", 0.0, 0.08, 0.0, 1.06, 0.76, 0.52),
];
const COL_TOILET: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::cyl_from_y("BowlCol", 0.0, 0.0, 0.08, 0.36, 0.34),
    CatalogColliderSpec::box_from_y("TankCol", 0.0, 0.36, -0.22, 0.44, 0.48, 0.22),
];
const COL_TOWEL_RACK: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("BaseCol", 0.0, 0.0, 0.0, 0.56, 0.06, 0.24),
];
const COL_RETAIL_GONDOLA: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("PlinthCol", 0.0, 0.0, 0.0, 2.20, 0.18, 0.86),
    CatalogColliderSpec::box_from_y("SpineCol", 0.0, 0.18, 0.0, 2.20, 1.74, 0.04),
];
const COL_RETAIL_ENDCAP: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("PlinthCol", 0.0, 0.0, 0.0, 0.82, 0.18, 0.30),
    CatalogColliderSpec::box_from_y("BackCol", 0.0, 0.18, -0.13, 0.82, 1.68, 0.04),
];
const COL_RETAIL_WALL: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("PlinthCol", 0.0, 0.0, 0.0, 2.20, 0.18, 0.50),
    CatalogColliderSpec::box_from_y("BackCol", 0.0, 0.18, -0.225, 2.20, 1.74, 0.04),
];
const COL_CHECKOUT_220: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("CounterCol", 0.0, 0.0, 0.0, 2.20, 0.90, 0.80),
];
const COL_CHECKOUT_240: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("CounterCol", 0.0, 0.0, 0.0, 2.40, 0.90, 0.80),
];
const COL_CAFE_COUNTER: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("CounterCol", 0.0, 0.0, 0.0, 2.40, 0.94, 0.84),
];
const COL_BISTRO_TABLE: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::cyl_from_y("TopCol", 0.0, 0.72, 0.0, 0.94, 0.055),
];
const COL_BISTRO_CHAIR: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::cyl_from_y("SeatCol", 0.0, 0.42, 0.0, 0.40, 0.06),
];
const COL_OUTDOOR_CAFE_TABLE: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::cyl_from_y("BaseFootCol", 0.0, 0.0, 0.0, 0.88, 0.14),
    CatalogColliderSpec::cyl_from_y("PedestalPoleCol", 0.0, 0.07, 0.0, 0.13, 0.77),
    CatalogColliderSpec::cyl_from_y("TabletopCol", 0.0, 0.785, 0.0, 1.56, 0.11),
];
const COL_CAFE_PATIO_UMBRELLA: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::cyl_from_y("PoleCol", 0.0, 0.0, 0.0, 0.11, 2.57),
    CatalogColliderSpec::cyl_from_y("CanopyCol", 0.0, 2.30, 0.0, 3.10, 0.44),
];
const COL_OUTDOOR_CAFE_STOOL: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::cyl_from_y("StoolCol", 0.0, 0.0, 0.0, 0.52, 0.58),
];
const COL_BOUTIQUE_TABLE: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("TableCol", 0.0, 0.0, 0.0, 1.62, 0.78, 0.92),
];
const COL_GARMENT_RACK: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("PlinthCol", 0.0, 0.0, 0.0, 1.75, 0.12, 0.56),
];
const COL_STANDING_MIRROR: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("BaseCol", 0.0, 0.0, 0.0, 0.76, 0.10, 0.36),
];
const COL_PRODUCE_BIN: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("BinCol", 0.0, 0.0, 0.0, 1.90, 0.80, 0.94),
];
const COL_SEAFOOD_COUNTER: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("TroughCol", 0.0, 0.0, 0.0, 3.00, 0.86, 1.06),
];
const COL_MARKET_STALL: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("CounterBaseCol", 0.0, 0.0, 0.04, 3.76, 1.18, 1.98),
    CatalogColliderSpec::box_from_y("PostNWCol", -1.66, 1.18, -0.78, 0.18, 1.58, 0.18),
    CatalogColliderSpec::box_from_y("PostNECol", 1.66, 1.18, -0.78, 0.18, 1.58, 0.18),
    CatalogColliderSpec::box_from_y("PostSWCol", -1.66, 1.18, 0.78, 0.18, 1.58, 0.18),
    CatalogColliderSpec::box_from_y("PostSECol", 1.66, 1.18, 0.78, 0.18, 1.58, 0.18),
    CatalogColliderSpec::box_from_y("CanopyRoofCol", 0.0, 2.62, 0.24, 3.74, 0.22, 2.48),
];
const COL_RAIL_STATION_CANOPY: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("PostNorthCol", 0.7, 1.05, -5.2, 0.30, 3.00, 0.30),
    CatalogColliderSpec::box_from_y("PostSouthCol", 0.7, 1.05, 5.2, 0.30, 3.00, 0.30),
    CatalogColliderSpec::box_from_y("CanopyRoofCol", 0.3, 3.91, 0.0, 4.20, 0.28, 14.30),
];
const COL_OFFICE_DESK: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("DeskCol", 0.0, 0.68, 0.0, 1.50, 0.08, 0.78),
];
const COL_OFFICE_CHAIR: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::cyl_from_y("SeatCol", 0.0, 0.42, 0.0, 0.46, 0.08),
];
const COL_FILING_CABINET: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("CabinetCol", 0.0, 0.0, 0.0, 0.52, 1.42, 0.62),
];
const COL_CONF_MED: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("TopCol", 0.0, 0.70, 0.0, 2.00, 0.07, 1.04),
];
const COL_CONF_LARGE: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("TopCol", 0.0, 0.70, 0.0, 2.60, 0.07, 1.04),
];
const COL_RECEPTION_STD: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("DeskCol", 0.0, 0.0, 0.0, 2.40, 0.94, 0.86),
];
const COL_RECEPTION_GRAND: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("DeskCol", 0.0, 0.0, 0.0, 3.60, 0.94, 0.86),
];
const COL_ELEVATOR_DOOR: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("SurroundCol", 0.0, 0.0, 0.0, 1.72, 2.75, 0.36),
];
const COL_COMMUTER_BENCH: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("SeatCol", 0.0, 0.40, 0.0, 2.50, 0.10, 0.62),
];
const COL_TICKET_KIOSK: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("KioskCol", 0.0, 0.0, 0.0, 0.84, 1.96, 0.58),
];
const COL_STORAGE_RACK: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("BottomShelfCol", 0.0, 0.18, 0.0, 1.80, 0.05, 0.68),
    CatalogColliderSpec::box_from_y("TopShelfCol", 0.0, 2.00, 0.0, 1.80, 0.05, 0.68),
];
const COL_CELLAR_SHELF: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("ShelfCol", 0.0, 0.0, 0.0, 0.95, 1.30, 2.80),
];
const COL_GYM_LOCKER: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("LockerCol", 0.0, 0.0, 0.0, 0.52, 1.94, 0.54),
];
const COL_VANITY_TABLE: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("TopCol", 0.0, 0.70, 0.0, 2.20, 0.10, 0.62),
];
const COL_VANITY_STOOL: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::cyl_from_y("SeatCol", 0.0, 0.36, 0.0, 0.44, 0.12),
];
const COL_LIVESTOCK_STALL: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("LeftWallCol", -1.22, 0.0, 0.0, 0.14, 1.32, 2.40),
    CatalogColliderSpec::box_from_y("RightWallCol", 1.22, 0.0, 0.0, 0.14, 1.32, 2.40),
];
const COL_WORKBENCH: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("TopCol", 0.0, 0.80, 0.0, 2.00, 0.09, 0.74),
];
const COL_SAW_BENCH: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("BedCol", 0.0, 0.0, 0.0, 3.20, 0.86, 1.16),
];
const COL_LUMBER_RACK: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("BaseCol", 0.0, 0.0, 0.0, 2.80, 0.24, 0.68),
];
const COL_PUMP_TURBINE: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("PlinthCol", 0.0, 0.0, 0.0, 1.46, 0.34, 0.96),
    CatalogColliderSpec::cyl_from_y("DrumCol", -0.28, 0.34, 0.0, 0.68, 1.20),
];
const COL_KAYAK_RACK: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("BaseCol", 0.0, 0.0, 0.0, 2.60, 0.22, 0.78),
];
const COL_POTTING_BENCH: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("TopCol", 0.0, 0.78, 0.0, 1.80, 0.08, 0.78),
];
const COL_MUSEUM_CASE: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("PlinthCol", 0.0, 0.0, 0.0, 1.12, 0.88, 1.12),
];
const COL_MUSEUM_PEDESTAL: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("PedestalCol", 0.0, 0.0, 0.0, 1.15, 1.20, 1.15),
];
const COL_FIREFINDER: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("PedestalCol", 0.0, 0.0, 0.0, 0.86, 0.96, 0.86),
];
const COL_PARK_BENCH: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("BenchCol", 0.0, 0.0, 0.0, 1.90, 0.88, 0.68),
];
const COL_SKATE_BENCH: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("BenchCol", 0.0, 0.0, 0.0, 2.80, 0.36, 0.76),
];
const COL_PICNIC_TABLE: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("TableCol", 0.0, 0.64, 0.0, 2.20, 0.14, 1.10),
    CatalogColliderSpec::box_from_y("BenchFrontCol", 0.0, 0.34, 0.72, 2.20, 0.12, 0.30),
    CatalogColliderSpec::box_from_y("BenchBackCol", 0.0, 0.34, -0.72, 2.20, 0.12, 0.30),
];
const COL_CIDER_VAT: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::cyl_from_y("VatCol", 0.0, 0.0, 0.0, 3.00, 3.00),
];
const COL_REFRIGERATOR: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("BodyCol", 0.0, 0.0, 0.0, 0.86, 1.86, 0.76),
];
const COL_WATER_COOLER: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("BodyCol", 0.0, 0.0, 0.0, 0.42, 0.96, 0.42),
];
const COL_CHILLED_COOLER: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("BaseCol", 0.0, 0.0, 0.0, 1.75, 0.30, 0.72),
    CatalogColliderSpec::box_from_y("BackCol", 0.0, 0.30, -0.32, 1.75, 1.72, 0.08),
];
const COL_ROOFTOP_HVAC: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("HvacCol", 0.0, 0.0, 0.0, 2.10, 1.10, 1.60),
];
const COL_ROOFTOP_HVAC_SMALL: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("HvacCol", 0.0, 0.0, 0.0, 1.60, 0.90, 1.40),
];
const COL_CONTROL_CONSOLE: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("ConsoleCol", 0.0, 0.0, 0.0, 2.20, 0.88, 0.80),
];
const COL_ARCADE_CABINET: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("CabinetCol", 0.0, 0.0, 0.0, 0.78, 1.80, 0.78),
];
const COL_JUKEBOX: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("JukeboxCol", 0.0, 0.0, 0.0, 1.35, 1.75, 0.85),
];
const COL_SPEAKER_STACK: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("SpeakerCol", 0.0, 0.0, 0.0, 2.60, 4.20, 2.20),
];
const COL_FLOOR_LAMP: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::cyl_from_y("BaseCol", 0.0, 0.0, 0.0, 0.34, 0.06),
];
const COL_STREET_LAMP: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::cyl_from_y("PoleCol", 0.0, 0.0, 0.0, 0.28, 4.60),
];
const COL_PLAZA_LIGHT_POLE: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::cyl_from_y("PoleCol", 0.0, 0.0, 0.0, 0.32, 5.60),
];
const COL_FLOOR_PLANTER: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::cyl_from_y("PotCol", 0.0, 0.14, 0.0, 0.46, 0.34),
];
const COL_FLOWER_PLANTER: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::cyl_from_y("PotCol", 0.0, 0.0, 0.0, 0.92, 0.74),
];
const COL_POTTED_MINI_TREE: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::cyl_from_y("PlanterCol", 0.0, 0.0, 0.0, 0.88, 0.76),
];
const COL_POTTED_SHRUB: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::cyl_from_y("PlanterCol", 0.0, 0.0, 0.0, 0.78, 0.62),
];
const COL_FARM_SILO: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::cyl_from_y("SiloCol", 0.0, 0.0, 0.0, 3.30, 11.70),
];
const COL_FARM_WAGON: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("DeckCol", 0.0, 0.0, 0.0, 2.40, 1.01, 4.60),
    CatalogColliderSpec::box_from_y("SideLeftCol", -1.14, 1.01, 0.0, 0.14, 0.49, 4.60),
    CatalogColliderSpec::box_from_y("SideRightCol", 1.14, 1.01, 0.0, 0.14, 0.49, 4.60),
];
const COL_HAY_BALE: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("BaleCol", 0.0, 0.0, 0.0, 2.00, 0.94, 1.95),
];
const COL_HAY_BALE_SMALL: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("BaleCol", 0.0, 0.0, 0.0, 1.72, 0.88, 2.20),
];
const COL_HAY_BALE_LARGE: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("BaleCol", 0.0, 0.0, 0.0, 2.40, 1.20, 2.20),
];
const COL_FENCE_4M: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("FenceCol", 0.0, 0.0, 0.0, 0.26, 1.15, 4.00),
];
const COL_HEDGEROW: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("HedgeCol", 0.0, 0.0, 0.0, 1.80, 1.65, 14.00),
];
const COL_MAILBOX: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::cyl_from_y("PostCol", 0.0, 0.0, 0.0, 0.24, 1.25),
];
const COL_HYDRANT: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::cyl_from_y("HydrantCol", 0.0, 0.0, 0.0, 0.42, 0.86),
];
const COL_BOLLARD: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::cyl_from_y("BollardCol", 0.0, 0.0, 0.0, 0.46, 0.95),
];
const COL_MOORING_BOLLARD: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::cyl_from_y("BollardCol", 0.0, 0.0, 0.0, 0.40, 0.65),
];
const COL_SIGNPOST: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::cyl_from_y("PostCol", 0.0, 0.0, 0.0, 0.22, 2.00),
];
const COL_CAMP_TENT: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("TentCol", 0.0, 0.0, 0.0, 2.80, 1.85, 3.20),
];
const COL_CAMPFIRE_RING: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::cyl_from_y("RingCol", 0.0, 0.0, 0.0, 1.70, 0.45),
];
const COL_FOOD_TRUCK: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("TruckCol", 0.0, 0.0, 0.0, 2.60, 2.90, 6.20),
];
const COL_NEWSSTAND: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("KioskCol", 0.0, 0.0, 0.0, 2.80, 2.65, 1.85),
];
const COL_BOARDWALK_KIOSK: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("KioskCol", 0.0, 0.0, 0.0, 3.20, 2.95, 2.20),
];
const COL_WATER_TOWER: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::cyl_from_y("TankCol", 0.0, 0.0, 0.0, 3.40, 5.40),
];
const COL_FORT_CANNON: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("CarriageCol", 0.0, 0.0, 0.0, 1.25, 1.20, 2.40),
];
const COL_MUSEUM_COLUMN: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::cyl_from_y("ShaftCol", 0.0, 0.0, 0.0, 1.20, 10.40),
];
const COL_RELIC_PEDESTAL: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::cyl_from_y("PedestalCol", 0.0, 0.0, 0.0, 2.30, 1.11),
];
/// Outer masonry wall width (meters) of the canonical [`CatalogAssetId::TreePlanter`] box.
pub const TREE_PLANTER_OUTER_W_M: f32 = 2.40;
/// Overhanging beveled limestone coping rim width (meters) of [`CatalogAssetId::TreePlanter`].
pub const TREE_PLANTER_RIM_W_M: f32 = 2.64;
/// Top Y (meters) of the coping rim above the plaza/sidewalk datum (`y = 0.0`).
pub const TREE_PLANTER_WALL_H_M: f32 = 0.52;
/// Deep sub-grade grounding skirt bottom Y (meters) so sloped plazas/hillsides never expose a gap.
pub const TREE_PLANTER_SKIRT_BOTTOM_M: f32 = -1.95;
/// Top Y (meters) of the recessed dark soil fill bed inside [`CatalogAssetId::TreePlanter`].
pub const TREE_PLANTER_SOIL_TOP_Y_M: f32 = 0.36;
/// Seating Y (meters) for a tree trunk root base inside [`CatalogAssetId::TreePlanter`]
/// (sunk `0.08 m` into the `0.36 m` soil bed so flared roots never float or bury).
pub const TREE_PLANTER_TRUNK_SEAT_Y_M: f32 = 0.28;

const COL_TREE_TRUNK: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::cyl_from_y("TrunkCol", 0.0, 0.0, 0.0, 0.72, 3.00),
];
const COL_TREE_PLANTER: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y(
        "PlanterCol",
        0.0,
        TREE_PLANTER_SKIRT_BOTTOM_M,
        0.0,
        TREE_PLANTER_OUTER_W_M,
        TREE_PLANTER_WALL_H_M - TREE_PLANTER_SKIRT_BOTTOM_M,
        TREE_PLANTER_OUTER_W_M,
    ),
];
const COL_BOULDER: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("BoulderCol", 0.0, 0.0, 0.0, 2.40, 1.75, 2.20),
];
const COL_TIMBER_LOG: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("LogCol", 0.0, 0.0, 0.0, 0.80, 0.80, 4.40),
];
const COL_FALLEN_LOG: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("LogCol", 0.0, 0.0, 0.0, 1.00, 0.90, 4.40),
];
const COL_HAYSTACK_RICK: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::cyl_from_y("HaystackCol", 0.0, 0.0, 0.0, 3.60, 2.80),
];
const COL_TRAMPOLINE: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::cyl_from_y("PadCol", 0.0, 0.0, 0.0, 4.80, 0.55),
];
const COL_GEYSER_PAD: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::cyl_from_y("PadCol", 0.0, 0.0, 0.0, 3.60, 0.35),
];
const COL_HIGH_STRIKER: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("TowerCol", 0.0, 0.0, 0.0, 1.40, 5.20, 1.40),
];
const COL_PINBALL_BUMPER: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::cyl_from_y("BumperCol", 0.0, 0.0, 0.0, 1.40, 0.85),
];
const COL_HORN_POST: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::cyl_from_y("PostCol", 0.0, 0.0, 0.0, 0.50, 1.40),
];
const COL_SAILBOAT: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("HullCol", 0.0, 0.0, 0.0, 2.20, 1.15, 5.80),
];
const COL_RAIL_PLATFORM: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("PlatformCol", 0.0, 0.0, 0.0, 4.60, 0.55, 16.00),
];
const COL_RAIL_CROSSING: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("DeckCol", 0.0, 0.0, 0.0, 4.60, 0.16, 9.00),
];
const COL_BACKYARD_POOL: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("CopingNorth", 0.0, 0.0, -2.60, 8.20, 0.36, 0.55),
    CatalogColliderSpec::box_from_y("CopingSouth", 0.0, 0.0, 2.60, 8.20, 0.36, 0.55),
];
const COL_MARINA_PIER: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("DeckCol", 0.0, 0.0, 0.0, 3.80, 0.45, 24.00),
];
// Enterable building shells mount their exact multi-wall hollow colliders during shell baking
// (`build_building_shell_colliders`); their catalog spec carries the shell footprint envelope.
const COL_SHELL_HOUSE: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("EnvelopeCol", 0.0, 0.0, 0.0, 9.80, 4.45, 8.60),
];
const COL_SHELL_SUBURBAN: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("EnvelopeCol", 0.0, 0.0, 0.0, 10.35, 4.20, 8.85),
];
const COL_SHELL_CABIN: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("EnvelopeCol", 0.0, 0.0, 0.0, 8.40, 3.80, 6.75),
];
const COL_SHELL_STRIP_SHOP: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("EnvelopeCol", 0.0, 0.0, 0.0, 12.60, 4.80, 11.85),
];
const COL_SHELL_FARM_SHED: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("EnvelopeCol", 0.0, 0.0, 0.0, 6.60, 4.80, 4.80),
];
const COL_SHELL_MIDRISE: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("EnvelopeCol", 0.0, 0.0, 0.0, 13.00, 16.50, 11.00),
];
const COL_SHELL_MEGABLOCK: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("EnvelopeCol", 0.0, 0.0, 0.0, 22.00, 34.00, 19.00),
];
const COL_SHELL_SKYLINE: &[CatalogColliderSpec] = &[
    CatalogColliderSpec::box_from_y("EnvelopeCol", 0.0, 0.0, 0.0, 26.00, 72.00, 24.00),
];

/// Look up the canonical static metadata specification for `id` in O(1) time.
pub const fn catalog_spec(id: CatalogAssetId) -> &'static CatalogAssetSpec {
    use CatalogAssetId::*;
    match id {
        // -------------------------------------------------------------------
        // 1. Buildings
        // -------------------------------------------------------------------
        NeighborhoodHouseCream => spec!(
            NeighborhoodHouseCream, "neighborhood_house_cream", Buildings, EmbeddedFoundation, false,
            min: [-5.4, -4.2, -4.8], max: [5.4, 7.6, 4.8], cols: COL_SHELL_HOUSE, vis: VIS_HOUSE_M, shadow: true
        ),
        NeighborhoodHouseYellow => spec!(
            NeighborhoodHouseYellow, "neighborhood_house_yellow", Buildings, EmbeddedFoundation, false,
            min: [-5.4, -4.2, -4.8], max: [5.4, 7.6, 4.8], cols: COL_SHELL_HOUSE, vis: VIS_HOUSE_M, shadow: true
        ),
        NeighborhoodHouseBlue => spec!(
            NeighborhoodHouseBlue, "neighborhood_house_blue", Buildings, EmbeddedFoundation, false,
            min: [-5.4, -4.2, -4.8], max: [5.4, 7.6, 4.8], cols: COL_SHELL_HOUSE, vis: VIS_HOUSE_M, shadow: true
        ),
        NeighborhoodHouseMint => spec!(
            NeighborhoodHouseMint, "neighborhood_house_mint", Buildings, EmbeddedFoundation, false,
            min: [-5.4, -4.2, -4.8], max: [5.4, 7.6, 4.8], cols: COL_SHELL_HOUSE, vis: VIS_HOUSE_M, shadow: true
        ),
        SuburbanHouseYellow => spec!(
            SuburbanHouseYellow, "suburban_house_yellow", Buildings, EmbeddedFoundation, false,
            min: [-5.6, -4.2, -4.8], max: [5.6, 7.4, 4.8], cols: COL_SHELL_SUBURBAN, vis: VIS_MIDRISE_M, shadow: true
        ),
        SuburbanHouseBlue => spec!(
            SuburbanHouseBlue, "suburban_house_blue", Buildings, EmbeddedFoundation, false,
            min: [-5.6, -4.2, -4.8], max: [5.6, 7.4, 4.8], cols: COL_SHELL_SUBURBAN, vis: VIS_MIDRISE_M, shadow: true
        ),
        SuburbanHouseMint => spec!(
            SuburbanHouseMint, "suburban_house_mint", Buildings, EmbeddedFoundation, false,
            min: [-5.6, -4.2, -4.8], max: [5.6, 7.4, 4.8], cols: COL_SHELL_SUBURBAN, vis: VIS_MIDRISE_M, shadow: true
        ),
        LogCabin => spec!(
            LogCabin, "log_cabin", Buildings, EmbeddedFoundation, false,
            min: [-4.6, -4.2, -3.8], max: [4.6, 6.2, 3.8], cols: COL_SHELL_CABIN, vis: VIS_MIDRISE_M, shadow: true
        ),
        StripShopBlue => spec!(
            StripShopBlue, "strip_shop_blue", Buildings, EmbeddedFoundation, false,
            min: [-6.5, -4.2, -6.1], max: [6.5, 5.8, 6.1], cols: COL_SHELL_STRIP_SHOP, vis: VIS_MIDRISE_M, shadow: true
        ),
        StripShopYellow => spec!(
            StripShopYellow, "strip_shop_yellow", Buildings, EmbeddedFoundation, false,
            min: [-6.5, -4.2, -6.1], max: [6.5, 5.8, 6.1], cols: COL_SHELL_STRIP_SHOP, vis: VIS_MIDRISE_M, shadow: true
        ),
        StripShopCoral => spec!(
            StripShopCoral, "strip_shop_coral", Buildings, EmbeddedFoundation, false,
            min: [-6.5, -4.2, -6.1], max: [6.5, 5.8, 6.1], cols: COL_SHELL_STRIP_SHOP, vis: VIS_MIDRISE_M, shadow: true
        ),
        FarmShed => spec!(
            FarmShed, "farm_shed", Buildings, EmbeddedFoundation, false,
            min: [-3.6, -4.2, -2.7], max: [3.6, 5.8, 2.7], cols: COL_SHELL_FARM_SHED, vis: VIS_SILO_M, shadow: true
        ),
        FarmSilo => spec!(
            FarmSilo, "farm_silo", Buildings, EmbeddedFoundation, false,
            min: [-1.75, -4.2, -1.75], max: [1.75, 11.7, 1.75], cols: COL_FARM_SILO, vis: VIS_SILO_M, shadow: true
        ),
        UrbanMidriseBrick => spec!(
            UrbanMidriseBrick, "urban_midrise_brick", Buildings, EmbeddedFoundation, false,
            min: [-6.8, -4.2, -5.8], max: [6.8, 17.0, 5.8], cols: COL_SHELL_MIDRISE, vis: VIS_MIDRISE_M, shadow: true
        ),
        UrbanMidriseCream => spec!(
            UrbanMidriseCream, "urban_midrise_cream", Buildings, EmbeddedFoundation, false,
            min: [-6.8, -4.2, -5.8], max: [6.8, 17.5, 5.8], cols: COL_SHELL_MIDRISE, vis: VIS_MIDRISE_M, shadow: true
        ),
        UrbanMidriseEco => spec!(
            UrbanMidriseEco, "urban_midrise_eco", Buildings, EmbeddedFoundation, false,
            min: [-6.8, -4.2, -5.8], max: [6.8, 17.2, 5.8], cols: COL_SHELL_MIDRISE, vis: VIS_MIDRISE_M, shadow: true
        ),
        MegaBlockArtDeco => spec!(
            MegaBlockArtDeco, "mega_block_art_deco", Buildings, EmbeddedFoundation, false,
            min: [-11.4, -4.2, -9.8], max: [11.4, 38.0, 9.8], cols: COL_SHELL_MEGABLOCK, vis: VIS_MEGABLOCK_M, shadow: true
        ),
        MegaBlockSlate => spec!(
            MegaBlockSlate, "mega_block_slate", Buildings, EmbeddedFoundation, false,
            min: [-11.4, -4.2, -9.8], max: [11.4, 34.0, 9.8], cols: COL_SHELL_MEGABLOCK, vis: VIS_MEGABLOCK_M, shadow: true
        ),
        MegaBlockGlass => spec!(
            MegaBlockGlass, "mega_block_glass", Buildings, EmbeddedFoundation, false,
            min: [-11.4, -4.2, -9.8], max: [11.4, 36.0, 9.8], cols: COL_SHELL_MEGABLOCK, vis: VIS_MEGABLOCK_M, shadow: true
        ),
        SkylineTower01 => spec!(
            SkylineTower01, "skyline_tower_01", Buildings, EmbeddedFoundation, false,
            min: [-14.0, -5.0, -13.0], max: [14.0, 82.0, 13.0], cols: COL_SHELL_SKYLINE, vis: VIS_SKYLINE_M, shadow: true
        ),
        SkylineTower02 => spec!(
            SkylineTower02, "skyline_tower_02", Buildings, EmbeddedFoundation, false,
            min: [-14.0, -5.0, -13.0], max: [14.0, 88.0, 13.0], cols: COL_SHELL_SKYLINE, vis: VIS_SKYLINE_M, shadow: true
        ),
        SkylineTower03 => spec!(
            SkylineTower03, "skyline_tower_03", Buildings, EmbeddedFoundation, false,
            min: [-14.0, -5.0, -13.0], max: [14.0, 78.0, 13.0], cols: COL_SHELL_SKYLINE, vis: VIS_SKYLINE_M, shadow: true
        ),
        SkylineTower04 => spec!(
            SkylineTower04, "skyline_tower_04", Buildings, EmbeddedFoundation, false,
            min: [-14.0, -5.0, -13.0], max: [14.0, 92.0, 13.0], cols: COL_SHELL_SKYLINE, vis: VIS_SKYLINE_M, shadow: true
        ),
        SkylineTower05 => spec!(
            SkylineTower05, "skyline_tower_05", Buildings, EmbeddedFoundation, false,
            min: [-14.0, -5.0, -13.0], max: [14.0, 96.0, 13.0], cols: COL_SHELL_SKYLINE, vis: VIS_SKYLINE_M, shadow: true
        ),
        SkylineTower06 => spec!(
            SkylineTower06, "skyline_tower_06", Buildings, EmbeddedFoundation, false,
            min: [-14.0, -5.0, -13.0], max: [14.0, 84.0, 13.0], cols: COL_SHELL_SKYLINE, vis: VIS_SKYLINE_M, shadow: true
        ),
        SkylineTower07 => spec!(
            SkylineTower07, "skyline_tower_07", Buildings, EmbeddedFoundation, false,
            min: [-14.0, -5.0, -13.0], max: [14.0, 90.0, 13.0], cols: COL_SHELL_SKYLINE, vis: VIS_SKYLINE_M, shadow: true
        ),
        SkylineTower08 => spec!(
            SkylineTower08, "skyline_tower_08", Buildings, EmbeddedFoundation, false,
            min: [-14.0, -5.0, -13.0], max: [14.0, 86.0, 13.0], cols: COL_SHELL_SKYLINE, vis: VIS_SKYLINE_M, shadow: true
        ),
        SkylineTower09 => spec!(
            SkylineTower09, "skyline_tower_09", Buildings, EmbeddedFoundation, false,
            min: [-14.0, -5.0, -13.0], max: [14.0, 80.0, 13.0], cols: COL_SHELL_SKYLINE, vis: VIS_SKYLINE_M, shadow: true
        ),

        // -------------------------------------------------------------------
        // 2. Furniture
        // -------------------------------------------------------------------
        BedDoubleCoral => spec!(
            BedDoubleCoral, "bed_double_coral", Furniture, FloorGrounded, true,
            min: [-0.90, 0.0, -1.03], max: [0.90, 1.24, 1.03], cols: COL_BED_DOUBLE, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        BedDoubleNavy => spec!(
            BedDoubleNavy, "bed_double_navy", Furniture, FloorGrounded, true,
            min: [-0.90, 0.0, -1.03], max: [0.90, 1.24, 1.03], cols: COL_BED_DOUBLE, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        BedSingleSage => spec!(
            BedSingleSage, "bed_single_sage", Furniture, FloorGrounded, true,
            min: [-0.59, 0.0, -1.03], max: [0.59, 1.24, 1.03], cols: COL_BED_SINGLE, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        BunkBedBlue => spec!(
            BunkBedBlue, "bunk_bed_blue", Furniture, FloorGrounded, true,
            min: [-0.56, 0.0, -1.00], max: [0.56, 1.92, 1.00], cols: COL_BUNK_BED, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        BunkBedWarm => spec!(
            BunkBedWarm, "bunk_bed_warm", Furniture, FloorGrounded, true,
            min: [-0.56, 0.0, -1.00], max: [0.56, 1.92, 1.00], cols: COL_BUNK_BED, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        NightstandWood => spec!(
            NightstandWood, "nightstand_wood", Furniture, FloorGrounded, true,
            min: [-0.29, 0.0, -0.25], max: [0.29, 0.60, 0.27], cols: COL_NIGHTSTAND, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: true
        ),
        NightstandDark => spec!(
            NightstandDark, "nightstand_dark", Furniture, FloorGrounded, true,
            min: [-0.29, 0.0, -0.25], max: [0.29, 0.60, 0.27], cols: COL_NIGHTSTAND, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: true
        ),
        DresserWood => spec!(
            DresserWood, "dresser_wood", Furniture, FloorGrounded, true,
            min: [-0.70, 0.0, -0.28], max: [0.70, 0.97, 0.29], cols: COL_DRESSER, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        DresserDark => spec!(
            DresserDark, "dresser_dark", Furniture, FloorGrounded, true,
            min: [-0.70, 0.0, -0.28], max: [0.70, 0.97, 0.29], cols: COL_DRESSER, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        WardrobeWood => spec!(
            WardrobeWood, "wardrobe_wood", Furniture, FloorGrounded, true,
            min: [-0.60, 0.0, -0.30], max: [0.60, 2.09, 0.33], cols: COL_WARDROBE, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        WardrobeDark => spec!(
            WardrobeDark, "wardrobe_dark", Furniture, FloorGrounded, true,
            min: [-0.60, 0.0, -0.30], max: [0.60, 2.09, 0.33], cols: COL_WARDROBE, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        Footlocker => spec!(
            Footlocker, "footlocker", Furniture, FloorGrounded, true,
            min: [-0.47, 0.0, -0.26], max: [0.47, 0.45, 0.27], cols: COL_FOOTLOCKER, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: true
        ),
        SofaNavy => spec!(
            SofaNavy, "sofa_navy", Furniture, FloorGrounded, true,
            min: [-1.04, 0.0, -0.44], max: [1.04, 0.88, 0.45], cols: COL_SOFA, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        SofaVelvet => spec!(
            SofaVelvet, "sofa_velvet", Furniture, FloorGrounded, true,
            min: [-1.04, 0.0, -0.44], max: [1.04, 0.88, 0.45], cols: COL_SOFA, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        SofaWarm => spec!(
            SofaWarm, "sofa_warm", Furniture, FloorGrounded, true,
            min: [-1.04, 0.0, -0.44], max: [1.04, 0.88, 0.45], cols: COL_SOFA, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        SofaFabric => spec!(
            SofaFabric, "sofa_fabric", Furniture, FloorGrounded, true,
            min: [-1.04, 0.0, -0.44], max: [1.04, 0.88, 0.45], cols: COL_SOFA, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        SofaCabin => spec!(
            SofaCabin, "sofa_cabin", Furniture, FloorGrounded, true,
            min: [-1.04, 0.0, -0.44], max: [1.04, 0.88, 0.45], cols: COL_SOFA, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        ArmchairFabric => spec!(
            ArmchairFabric, "armchair_fabric", Furniture, FloorGrounded, true,
            min: [-0.47, 0.0, -0.43], max: [0.47, 0.86, 0.44], cols: COL_ARMCHAIR, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: true
        ),
        ArmchairWarm => spec!(
            ArmchairWarm, "armchair_warm", Furniture, FloorGrounded, true,
            min: [-0.47, 0.0, -0.43], max: [0.47, 0.86, 0.44], cols: COL_ARMCHAIR, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: true
        ),
        ArmchairNavy => spec!(
            ArmchairNavy, "armchair_navy", Furniture, FloorGrounded, true,
            min: [-0.47, 0.0, -0.43], max: [0.47, 0.86, 0.44], cols: COL_ARMCHAIR, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: true
        ),
        ArmchairVelvet => spec!(
            ArmchairVelvet, "armchair_velvet", Furniture, FloorGrounded, true,
            min: [-0.47, 0.0, -0.43], max: [0.47, 0.86, 0.44], cols: COL_ARMCHAIR, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: true
        ),
        CoffeeTableWood => spec!(
            CoffeeTableWood, "coffee_table_wood", Furniture, FloorGrounded, true,
            min: [-0.63, 0.0, -0.34], max: [0.63, 0.46, 0.34], cols: COL_COFFEE_TABLE, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: true
        ),
        CoffeeTableMarble => spec!(
            CoffeeTableMarble, "coffee_table_marble", Furniture, FloorGrounded, true,
            min: [-0.63, 0.0, -0.34], max: [0.63, 0.46, 0.34], cols: COL_COFFEE_TABLE, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: true
        ),
        TvStandWood => spec!(
            TvStandWood, "tv_stand_wood", Furniture, FloorGrounded, true,
            min: [-0.80, 0.0, -0.24], max: [0.80, 0.58, 0.27], cols: COL_TV_STAND, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: true
        ),
        TvStandDark => spec!(
            TvStandDark, "tv_stand_dark", Furniture, FloorGrounded, true,
            min: [-0.80, 0.0, -0.24], max: [0.80, 0.58, 0.27], cols: COL_TV_STAND, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: true
        ),
        BookshelfMedium => spec!(
            BookshelfMedium, "bookshelf_medium", Furniture, FloorGrounded, true,
            min: [-0.78, 0.0, -0.23], max: [0.78, 2.00, 0.24], cols: COL_BOOKSHELF_MED, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        BookshelfWide => spec!(
            BookshelfWide, "bookshelf_wide", Furniture, FloorGrounded, true,
            min: [-1.03, 0.0, -0.23], max: [1.03, 2.00, 0.24], cols: COL_BOOKSHELF_WIDE, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        HearthFireplace => spec!(
            HearthFireplace, "hearth_fireplace", Furniture, FloorGrounded, true,
            min: [-1.19, 0.0, -0.36], max: [1.19, 2.24, 0.52], cols: COL_HEARTH, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        DiningTableSmall => spec!(
            DiningTableSmall, "dining_table_small", Furniture, FloorGrounded, true,
            min: [-0.63, 0.0, -0.46], max: [0.63, 0.78, 0.46], cols: COL_DINING_SMALL, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        DiningTableLarge => spec!(
            DiningTableLarge, "dining_table_large", Furniture, FloorGrounded, true,
            min: [-0.89, 0.0, -0.46], max: [0.89, 0.78, 0.46], cols: COL_DINING_LARGE, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        DiningChair => spec!(
            DiningChair, "dining_chair", Furniture, FloorGrounded, true,
            min: [-0.22, 0.0, -0.22], max: [0.22, 0.93, 0.22], cols: COL_DINING_CHAIR, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: true
        ),
        KitchenSinkCabinet => spec!(
            KitchenSinkCabinet, "kitchen_sink_cabinet", Furniture, FloorGrounded, true,
            min: [-0.47, 0.0, -0.36], max: [0.47, 1.17, 0.38], cols: COL_KITCHEN_90, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        KitchenBaseCabinet => spec!(
            KitchenBaseCabinet, "kitchen_base_cabinet", Furniture, FloorGrounded, true,
            min: [-0.37, 0.0, -0.36], max: [0.37, 1.00, 0.38], cols: COL_KITCHEN_70, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        KitchenWallCabinet => spec!(
            KitchenWallCabinet, "kitchen_wall_cabinet", Furniture, WallMounted, true,
            min: [-0.45, -0.04, -0.02], max: [0.45, 0.64, 0.38], cols: NO_COL, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: false
        ),
        StainlessSinkStation => spec!(
            StainlessSinkStation, "stainless_sink_station", Furniture, FloorGrounded, true,
            min: [-0.47, 0.0, -0.36], max: [0.47, 1.17, 0.38], cols: COL_KITCHEN_90, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        StainlessPrepCounter => spec!(
            StainlessPrepCounter, "stainless_prep_counter", Furniture, FloorGrounded, true,
            min: [-0.37, 0.0, -0.36], max: [0.37, 1.00, 0.38], cols: COL_KITCHEN_70, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        Bathtub => spec!(
            Bathtub, "bathtub", Furniture, FloorGrounded, true,
            min: [-0.82, 0.0, -0.39], max: [0.82, 1.96, 0.39], cols: COL_BATHTUB, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        BathroomVanity => spec!(
            BathroomVanity, "bathroom_vanity", Furniture, FloorGrounded, true,
            min: [-0.55, 0.0, -0.28], max: [0.55, 1.08, 0.30], cols: COL_BATH_VANITY, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: true
        ),
        Toilet => spec!(
            Toilet, "toilet", Furniture, FloorGrounded, true,
            min: [-0.28, 0.0, -0.35], max: [0.24, 0.88, 0.30], cols: COL_TOILET, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: true
        ),
        TowelRack => spec!(
            TowelRack, "towel_rack", Furniture, FloorGrounded, true,
            min: [-0.28, 0.0, -0.12], max: [0.28, 1.12, 0.12], cols: COL_TOWEL_RACK, vis: INDOOR_SMALL_VIS_RANGE_M, shadow: false
        ),
        RetailGondola => spec!(
            RetailGondola, "retail_gondola", Furniture, FloorGrounded, true,
            min: [-1.10, 0.0, -0.45], max: [1.10, 1.93, 0.45], cols: COL_RETAIL_GONDOLA, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        RetailEndcap => spec!(
            RetailEndcap, "retail_endcap", Furniture, FloorGrounded, true,
            min: [-0.41, 0.0, -0.15], max: [0.41, 1.86, 0.16], cols: COL_RETAIL_ENDCAP, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        RetailWallShelf => spec!(
            RetailWallShelf, "retail_wall_shelf", Furniture, FloorGrounded, true,
            min: [-1.10, 0.0, -0.25], max: [1.10, 1.93, 0.27], cols: COL_RETAIL_WALL, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        CheckoutCounterGrocery => spec!(
            CheckoutCounterGrocery, "checkout_counter_grocery", Furniture, FloorGrounded, true,
            min: [-1.22, 0.0, -0.42], max: [1.22, 1.04, 0.43], cols: COL_CHECKOUT_240, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        CheckoutCounterWood => spec!(
            CheckoutCounterWood, "checkout_counter_wood", Furniture, FloorGrounded, true,
            min: [-1.12, 0.0, -0.42], max: [1.12, 0.96, 0.43], cols: COL_CHECKOUT_220, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        CheckoutCounterMarble => spec!(
            CheckoutCounterMarble, "checkout_counter_marble", Furniture, FloorGrounded, true,
            min: [-1.12, 0.0, -0.42], max: [1.12, 0.96, 0.43], cols: COL_CHECKOUT_220, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        CheckoutCounterCoral => spec!(
            CheckoutCounterCoral, "checkout_counter_coral", Furniture, FloorGrounded, true,
            min: [-1.12, 0.0, -0.42], max: [1.12, 0.96, 0.43], cols: COL_CHECKOUT_220, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        CheckoutCounterYellow => spec!(
            CheckoutCounterYellow, "checkout_counter_yellow", Furniture, FloorGrounded, true,
            min: [-1.22, 0.0, -0.42], max: [1.22, 0.96, 0.43], cols: COL_CHECKOUT_240, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        CafeCounter => spec!(
            CafeCounter, "cafe_counter", Furniture, FloorGrounded, true,
            min: [-1.23, 0.0, -0.45], max: [1.23, 0.98, 0.46], cols: COL_CAFE_COUNTER, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        BistroTableMarble => spec!(
            BistroTableMarble, "bistro_table_marble", Furniture, FloorGrounded, true,
            min: [-0.48, 0.0, -0.48], max: [0.48, 0.78, 0.48], cols: COL_BISTRO_TABLE, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: true
        ),
        BistroTableWood => spec!(
            BistroTableWood, "bistro_table_wood", Furniture, FloorGrounded, true,
            min: [-0.48, 0.0, -0.48], max: [0.48, 0.78, 0.48], cols: COL_BISTRO_TABLE, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: true
        ),
        BistroChair => spec!(
            BistroChair, "bistro_chair", Furniture, FloorGrounded, true,
            min: [-0.20, 0.0, -0.20], max: [0.20, 0.90, 0.20], cols: COL_BISTRO_CHAIR, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: true
        ),
        CafeBistroTable => spec!(
            CafeBistroTable, "cafe_bistro_table", Furniture, FloorGrounded, false,
            min: [-0.78, 0.0, -0.78], max: [0.78, 0.88, 0.78], cols: COL_OUTDOOR_CAFE_TABLE, vis: VIS_OUTDOOR_SMALL_M, shadow: true
        ),
        CafeStool => spec!(
            CafeStool, "cafe_stool", Furniture, FloorGrounded, false,
            min: [-0.26, 0.0, -0.26], max: [0.26, 0.60, 0.26], cols: COL_OUTDOOR_CAFE_STOOL, vis: VIS_OUTDOOR_SMALL_M, shadow: true
        ),
        BoutiqueDisplayTable => spec!(
            BoutiqueDisplayTable, "boutique_display_table", Furniture, FloorGrounded, true,
            min: [-0.83, 0.0, -0.48], max: [0.83, 0.91, 0.48], cols: COL_BOUTIQUE_TABLE, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        GarmentRack => spec!(
            GarmentRack, "garment_rack", Furniture, FloorGrounded, true,
            min: [-0.88, 0.0, -0.28], max: [0.88, 1.64, 0.28], cols: COL_GARMENT_RACK, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        StandingMirror => spec!(
            StandingMirror, "standing_mirror", Furniture, FloorGrounded, true,
            min: [-0.38, 0.0, -0.18], max: [0.38, 1.80, 0.18], cols: COL_STANDING_MIRROR, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: true
        ),
        ProduceBin => spec!(
            ProduceBin, "produce_bin", Furniture, FloorGrounded, true,
            min: [-0.97, 0.0, -0.48], max: [0.97, 1.52, 0.48], cols: COL_PRODUCE_BIN, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        SeafoodIceCounter => spec!(
            SeafoodIceCounter, "seafood_ice_counter", Furniture, FloorGrounded, true,
            min: [-1.52, 0.0, -0.55], max: [1.52, 1.43, 0.55], cols: COL_SEAFOOD_COUNTER, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        MarketStall => spec!(
            MarketStall, "market_stall", Furniture, FloorGrounded, false,
            min: [-1.70, 0.0, -0.85], max: [1.70, 2.85, 0.85], cols: COL_MARKET_STALL, vis: VIS_OUTDOOR_MED_M, shadow: true
        ),
        OfficeDeskWainscot => spec!(
            OfficeDeskWainscot, "office_desk_wainscot", Furniture, FloorGrounded, true,
            min: [-0.75, 0.0, -0.39], max: [0.75, 0.76, 0.39], cols: COL_OFFICE_DESK, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        OfficeDeskDark => spec!(
            OfficeDeskDark, "office_desk_dark", Furniture, FloorGrounded, true,
            min: [-0.75, 0.0, -0.39], max: [0.75, 0.76, 0.39], cols: COL_OFFICE_DESK, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        OfficeChair => spec!(
            OfficeChair, "office_chair", Furniture, FloorGrounded, true,
            min: [-0.27, 0.0, -0.27], max: [0.27, 0.96, 0.27], cols: COL_OFFICE_CHAIR, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: true
        ),
        FilingCabinet => spec!(
            FilingCabinet, "filing_cabinet", Furniture, FloorGrounded, true,
            min: [-0.26, 0.0, -0.31], max: [0.26, 1.42, 0.35], cols: COL_FILING_CABINET, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: true
        ),
        ConferenceTableMedium => spec!(
            ConferenceTableMedium, "conference_table_medium", Furniture, FloorGrounded, true,
            min: [-1.00, 0.0, -0.52], max: [1.00, 0.80, 0.52], cols: COL_CONF_MED, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        ConferenceTableLarge => spec!(
            ConferenceTableLarge, "conference_table_large", Furniture, FloorGrounded, true,
            min: [-1.30, 0.0, -0.52], max: [1.30, 0.80, 0.52], cols: COL_CONF_LARGE, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        ReceptionDeskStandard => spec!(
            ReceptionDeskStandard, "reception_desk_standard", Furniture, FloorGrounded, true,
            min: [-1.23, 0.0, -0.44], max: [1.23, 1.14, 0.46], cols: COL_RECEPTION_STD, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        ReceptionDeskGrand => spec!(
            ReceptionDeskGrand, "reception_desk_grand", Furniture, FloorGrounded, true,
            min: [-1.83, 0.0, -0.44], max: [1.83, 1.14, 0.46], cols: COL_RECEPTION_GRAND, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        ElevatorDoor => spec!(
            ElevatorDoor, "elevator_door", Furniture, FloorGrounded, true,
            min: [-0.86, 0.0, -0.18], max: [0.86, 2.75, 0.22], cols: COL_ELEVATOR_DOOR, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        CommuterBench => spec!(
            CommuterBench, "commuter_bench", Furniture, FloorGrounded, true,
            min: [-1.25, 0.0, -0.31], max: [1.25, 0.97, 0.31], cols: COL_COMMUTER_BENCH, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        TicketKiosk => spec!(
            TicketKiosk, "ticket_kiosk", Furniture, FloorGrounded, true,
            min: [-0.42, 0.0, -0.29], max: [0.42, 1.96, 0.34], cols: COL_TICKET_KIOSK, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        StorageRack => spec!(
            StorageRack, "storage_rack", Furniture, FloorGrounded, true,
            min: [-0.90, 0.0, -0.34], max: [0.90, 2.08, 0.34], cols: COL_STORAGE_RACK, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        CellarStorageShelfWood => spec!(
            CellarStorageShelfWood, "cellar_storage_shelf_wood", Furniture, FloorGrounded, true,
            min: [-0.48, 0.0, -1.40], max: [0.48, 1.32, 1.40], cols: COL_CELLAR_SHELF, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        CellarStorageShelfSteel => spec!(
            CellarStorageShelfSteel, "cellar_storage_shelf_steel", Furniture, FloorGrounded, true,
            min: [-0.48, 0.0, -1.40], max: [0.48, 1.32, 1.40], cols: COL_CELLAR_SHELF, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        GymLocker => spec!(
            GymLocker, "gym_locker", Furniture, FloorGrounded, true,
            min: [-0.26, 0.0, -0.27], max: [0.26, 1.94, 0.31], cols: COL_GYM_LOCKER, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        VanityTable => spec!(
            VanityTable, "vanity_table", Furniture, FloorGrounded, true,
            min: [-1.10, 0.0, -0.31], max: [1.10, 0.80, 0.31], cols: COL_VANITY_TABLE, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        VanityStool => spec!(
            VanityStool, "vanity_stool", Furniture, FloorGrounded, true,
            min: [-0.23, 0.0, -0.23], max: [0.23, 0.48, 0.23], cols: COL_VANITY_STOOL, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: true
        ),
        LivestockStall => spec!(
            LivestockStall, "livestock_stall", Furniture, FloorGrounded, true,
            min: [-1.31, 0.0, -1.21], max: [1.31, 1.76, 1.21], cols: COL_LIVESTOCK_STALL, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        Workbench => spec!(
            Workbench, "workbench", Furniture, FloorGrounded, true,
            min: [-1.00, 0.0, -0.37], max: [1.00, 1.70, 0.37], cols: COL_WORKBENCH, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        SawBench => spec!(
            SawBench, "saw_bench", Furniture, FloorGrounded, true,
            min: [-1.60, 0.0, -0.58], max: [1.60, 1.30, 0.58], cols: COL_SAW_BENCH, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        LumberRack => spec!(
            LumberRack, "lumber_rack", Furniture, FloorGrounded, true,
            min: [-1.44, 0.0, -0.35], max: [1.44, 1.90, 0.35], cols: COL_LUMBER_RACK, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        PumpTurbine => spec!(
            PumpTurbine, "pump_turbine", Furniture, FloorGrounded, true,
            min: [-0.73, 0.0, -0.48], max: [0.73, 1.54, 0.48], cols: COL_PUMP_TURBINE, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        KayakRack => spec!(
            KayakRack, "kayak_rack", Furniture, FloorGrounded, true,
            min: [-1.30, 0.0, -0.39], max: [1.30, 1.68, 0.39], cols: COL_KAYAK_RACK, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        PottingBench => spec!(
            PottingBench, "potting_bench", Furniture, FloorGrounded, true,
            min: [-0.90, 0.0, -0.39], max: [0.90, 0.86, 0.39], cols: COL_POTTING_BENCH, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        MuseumDisplayCaseMarble => spec!(
            MuseumDisplayCaseMarble, "museum_display_case_marble", Furniture, FloorGrounded, true,
            min: [-0.59, 0.0, -0.59], max: [0.59, 1.78, 0.59], cols: COL_MUSEUM_CASE, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        MuseumDisplayCaseDark => spec!(
            MuseumDisplayCaseDark, "museum_display_case_dark", Furniture, FloorGrounded, true,
            min: [-0.59, 0.0, -0.59], max: [0.59, 1.78, 0.59], cols: COL_MUSEUM_CASE, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        MuseumDisplayCaseVelvet => spec!(
            MuseumDisplayCaseVelvet, "museum_display_case_velvet", Furniture, FloorGrounded, true,
            min: [-0.59, 0.0, -0.59], max: [0.59, 1.78, 0.59], cols: COL_MUSEUM_CASE, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        MuseumPedestal => spec!(
            MuseumPedestal, "museum_pedestal", Furniture, FloorGrounded, true,
            min: [-0.60, 0.0, -0.60], max: [0.60, 1.20, 0.60], cols: COL_MUSEUM_PEDESTAL, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        FirefinderPedestal => spec!(
            FirefinderPedestal, "firefinder_pedestal", Furniture, FloorGrounded, true,
            min: [-0.43, 0.0, -0.43], max: [0.43, 1.28, 0.47], cols: COL_FIREFINDER, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: true
        ),
        ParkBench => spec!(
            ParkBench, "park_bench", Furniture, FloorGrounded, false,
            min: [-0.95, 0.0, -0.34], max: [0.95, 0.88, 0.34], cols: COL_PARK_BENCH, vis: VIS_OUTDOOR_SMALL_M, shadow: true
        ),
        SkateBench => spec!(
            SkateBench, "skate_bench", Furniture, FloorGrounded, false,
            min: [-1.40, 0.0, -0.38], max: [1.40, 0.36, 0.38], cols: COL_SKATE_BENCH, vis: VIS_OUTDOOR_MED_M, shadow: true
        ),
        PicnicTable => spec!(
            PicnicTable, "picnic_table", Furniture, FloorGrounded, false,
            min: [-1.10, 0.0, -0.55], max: [1.10, 0.78, 0.55], cols: COL_PICNIC_TABLE, vis: VIS_OUTDOOR_SMALL_M, shadow: true
        ),
        WoodenCiderVat => spec!(
            WoodenCiderVat, "wooden_cider_vat", Furniture, FloorGrounded, false,
            min: [-1.60, 0.0, -1.60], max: [1.60, 3.00, 1.60], cols: COL_CIDER_VAT, vis: VIS_OUTDOOR_LARGE_M, shadow: true
        ),

        // -------------------------------------------------------------------
        // 3. Appliances
        // -------------------------------------------------------------------
        RefrigeratorWhite => spec!(
            RefrigeratorWhite, "refrigerator_white", Appliances, FloorGrounded, true,
            min: [-0.43, 0.0, -0.38], max: [0.43, 1.86, 0.43], cols: COL_REFRIGERATOR, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        RefrigeratorStainless => spec!(
            RefrigeratorStainless, "refrigerator_stainless", Appliances, FloorGrounded, true,
            min: [-0.43, 0.0, -0.38], max: [0.43, 1.86, 0.43], cols: COL_REFRIGERATOR, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        KitchenStove => spec!(
            KitchenStove, "kitchen_stove", Appliances, FloorGrounded, true,
            min: [-0.34, 0.0, -0.34], max: [0.34, 0.96, 0.38], cols: COL_KITCHEN_STOVE, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        RangeHood => spec!(
            RangeHood, "range_hood", Appliances, WallMounted, true,
            min: [-0.35, -0.02, -0.27], max: [0.35, 0.62, 0.27], cols: NO_COL, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: false
        ),
        Microwave => spec!(
            Microwave, "microwave", Appliances, FloorGrounded, true,
            min: [-0.25, 0.0, -0.17], max: [0.25, 0.30, 0.19], cols: NO_COL, vis: INDOOR_SMALL_VIS_RANGE_M, shadow: false
        ),
        EspressoMachine => spec!(
            EspressoMachine, "espresso_machine", Appliances, FloorGrounded, true,
            min: [-0.33, 0.0, -0.22], max: [0.33, 0.56, 0.26], cols: NO_COL, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: false
        ),
        PastryDisplayCase => spec!(
            PastryDisplayCase, "pastry_display_case", Appliances, FloorGrounded, true,
            min: [-0.50, 0.0, -0.29], max: [0.50, 0.46, 0.29], cols: NO_COL, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: false
        ),
        WaterCooler => spec!(
            WaterCooler, "water_cooler", Appliances, FloorGrounded, true,
            min: [-0.21, 0.0, -0.21], max: [0.21, 1.43, 0.24], cols: COL_WATER_COOLER, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: true
        ),
        ChilledCoolerCase => spec!(
            ChilledCoolerCase, "chilled_cooler_case", Appliances, FloorGrounded, true,
            min: [-0.88, 0.0, -0.36], max: [0.88, 2.02, 0.39], cols: COL_CHILLED_COOLER, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        RooftopHvacUnit => spec!(
            RooftopHvacUnit, "rooftop_hvac_unit", Appliances, FloorGrounded, false,
            min: [-1.05, 0.0, -0.80], max: [1.05, 1.15, 0.80], cols: COL_ROOFTOP_HVAC, vis: VIS_OUTDOOR_LARGE_M, shadow: true
        ),
        RooftopHvacUnitSmall => spec!(
            RooftopHvacUnitSmall, "rooftop_hvac_unit_small", Appliances, FloorGrounded, false,
            min: [-0.80, 0.0, -0.70], max: [0.80, 0.95, 0.70], cols: COL_ROOFTOP_HVAC_SMALL, vis: VIS_OUTDOOR_LARGE_M, shadow: true
        ),

        // -------------------------------------------------------------------
        // 4. Electronics
        // -------------------------------------------------------------------
        FlatScreenTv => spec!(
            FlatScreenTv, "flat_screen_tv", Electronics, FloorGrounded, true,
            min: [-0.62, 0.0, -0.10], max: [0.62, 0.82, 0.10], cols: NO_COL, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: false
        ),
        BookshelfSpeaker => spec!(
            BookshelfSpeaker, "bookshelf_speaker", Electronics, FloorGrounded, true,
            min: [-0.07, 0.0, -0.08], max: [0.07, 0.32, 0.10], cols: NO_COL, vis: INDOOR_SMALL_VIS_RANGE_M, shadow: false
        ),
        ComputerMonitor => spec!(
            ComputerMonitor, "computer_monitor", Electronics, FloorGrounded, true,
            min: [-0.27, 0.0, -0.06], max: [0.27, 0.46, 0.06], cols: NO_COL, vis: INDOOR_SMALL_VIS_RANGE_M, shadow: false
        ),
        KeyboardMouseSet => spec!(
            KeyboardMouseSet, "keyboard_mouse_set", Electronics, FloorGrounded, true,
            min: [-0.26, 0.0, -0.09], max: [0.36, 0.035, 0.09], cols: NO_COL, vis: INDOOR_SMALL_VIS_RANGE_M, shadow: false
        ),
        PosRegister => spec!(
            PosRegister, "pos_register", Electronics, FloorGrounded, true,
            min: [-0.22, 0.0, -0.18], max: [0.22, 0.48, 0.18], cols: NO_COL, vis: INDOOR_SMALL_VIS_RANGE_M, shadow: false
        ),
        ElevatorCallPanel => spec!(
            ElevatorCallPanel, "elevator_call_panel", Electronics, WallMounted, true,
            min: [-0.09, -0.17, 0.0], max: [0.09, 0.17, 0.05], cols: NO_COL, vis: INDOOR_SMALL_VIS_RANGE_M, shadow: false
        ),
        ControlConsole => spec!(
            ControlConsole, "control_console", Electronics, FloorGrounded, true,
            min: [-1.10, 0.0, -0.40], max: [1.10, 1.44, 0.40], cols: COL_CONTROL_CONSOLE, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        ArcadeCabinetCoral => spec!(
            ArcadeCabinetCoral, "arcade_cabinet_coral", Electronics, FloorGrounded, true,
            min: [-0.39, 0.0, -0.39], max: [0.39, 1.80, 0.48], cols: COL_ARCADE_CABINET, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        ArcadeCabinetBlue => spec!(
            ArcadeCabinetBlue, "arcade_cabinet_blue", Electronics, FloorGrounded, true,
            min: [-0.39, 0.0, -0.39], max: [0.39, 1.80, 0.48], cols: COL_ARCADE_CABINET, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        ArcadeCabinetYellow => spec!(
            ArcadeCabinetYellow, "arcade_cabinet_yellow", Electronics, FloorGrounded, true,
            min: [-0.39, 0.0, -0.39], max: [0.39, 1.80, 0.48], cols: COL_ARCADE_CABINET, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        JukeboxAmp => spec!(
            JukeboxAmp, "jukebox_amp", Electronics, FloorGrounded, false,
            min: [-0.68, 0.0, -0.43], max: [0.68, 1.75, 0.43], cols: COL_JUKEBOX, vis: VIS_OUTDOOR_MED_M, shadow: true
        ),
        StageSpeakerStack => spec!(
            StageSpeakerStack, "stage_speaker_stack", Electronics, FloorGrounded, false,
            min: [-1.30, 0.0, -1.10], max: [1.30, 4.20, 1.10], cols: COL_SPEAKER_STACK, vis: VIS_OUTDOOR_LARGE_M, shadow: true
        ),
        RooftopAntenna => spec!(
            RooftopAntenna, "rooftop_antenna", Electronics, FloorGrounded, false,
            min: [-0.40, 0.0, -0.40], max: [0.40, 5.60, 0.40], cols: NO_COL, vis: VIS_MEGABLOCK_M, shadow: false
        ),
        RooftopAntennaShort => spec!(
            RooftopAntennaShort, "rooftop_antenna_short", Electronics, FloorGrounded, false,
            min: [-0.35, 0.0, -0.35], max: [0.35, 3.60, 0.35], cols: NO_COL, vis: VIS_MEGABLOCK_M, shadow: false
        ),

        // -------------------------------------------------------------------
        // 5. Lighting
        // -------------------------------------------------------------------
        TableLamp => spec!(
            TableLamp, "table_lamp", Lighting, FloorGrounded, true,
            min: [-0.13, 0.0, -0.13], max: [0.13, 0.38, 0.13], cols: NO_COL, vis: INDOOR_SMALL_VIS_RANGE_M, shadow: false
        ),
        DeskLamp => spec!(
            DeskLamp, "desk_lamp", Lighting, FloorGrounded, true,
            min: [-0.10, 0.0, -0.10], max: [0.16, 0.36, 0.14], cols: NO_COL, vis: INDOOR_SMALL_VIS_RANGE_M, shadow: false
        ),
        FloorLamp => spec!(
            FloorLamp, "floor_lamp", Lighting, FloorGrounded, true,
            min: [-0.21, 0.0, -0.21], max: [0.21, 1.77, 0.21], cols: COL_FLOOR_LAMP, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: false
        ),
        VanityLightBar => spec!(
            VanityLightBar, "vanity_light_bar", Lighting, WallMounted, true,
            min: [-0.34, -0.04, 0.0], max: [0.34, 0.07, 0.10], cols: NO_COL, vis: INDOOR_SMALL_VIS_RANGE_M, shadow: false
        ),
        WallSconceBrass => spec!(
            WallSconceBrass, "wall_sconce_brass", Lighting, WallMounted, true,
            min: [-0.06, -0.11, 0.0], max: [0.06, 0.15, 0.14], cols: NO_COL, vis: INDOOR_SMALL_VIS_RANGE_M, shadow: false
        ),
        WallSconceIron => spec!(
            WallSconceIron, "wall_sconce_iron", Lighting, WallMounted, true,
            min: [-0.06, -0.11, 0.0], max: [0.06, 0.15, 0.14], cols: NO_COL, vis: INDOOR_SMALL_VIS_RANGE_M, shadow: false
        ),
        WallSconceGlobe => spec!(
            WallSconceGlobe, "wall_sconce_globe", Lighting, WallMounted, false,
            min: [-0.14, -0.18, 0.0], max: [0.14, 0.18, 0.28], cols: NO_COL, vis: VIS_OUTDOOR_MED_M, shadow: false
        ),
        CeilingPendantBrass => spec!(
            CeilingPendantBrass, "ceiling_pendant_brass", Lighting, CeilingMounted, true,
            min: [-0.22, -0.58, -0.22], max: [0.22, 0.0, 0.22], cols: NO_COL, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: false
        ),
        CeilingPendantIron => spec!(
            CeilingPendantIron, "ceiling_pendant_iron", Lighting, CeilingMounted, true,
            min: [-0.22, -0.58, -0.22], max: [0.22, 0.0, 0.22], cols: NO_COL, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: false
        ),
        CeilingLantern => spec!(
            CeilingLantern, "ceiling_lantern", Lighting, CeilingMounted, true,
            min: [-0.18, -0.66, -0.18], max: [0.18, 0.0, 0.18], cols: NO_COL, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: false
        ),
        CeilingTrofferSteel => spec!(
            CeilingTrofferSteel, "ceiling_troffer_steel", Lighting, CeilingMounted, true,
            min: [-0.62, -0.06, -0.32], max: [0.62, 0.0, 0.32], cols: NO_COL, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: false
        ),
        CeilingTrofferBrass => spec!(
            CeilingTrofferBrass, "ceiling_troffer_brass", Lighting, CeilingMounted, true,
            min: [-0.62, -0.06, -0.32], max: [0.62, 0.0, 0.32], cols: NO_COL, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: false
        ),
        CeilingRecessedSteel => spec!(
            CeilingRecessedSteel, "ceiling_recessed_steel", Lighting, CeilingMounted, true,
            min: [-0.24, -0.07, -0.24], max: [0.24, 0.0, 0.24], cols: NO_COL, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: false
        ),
        CeilingRecessedBrass => spec!(
            CeilingRecessedBrass, "ceiling_recessed_brass", Lighting, CeilingMounted, true,
            min: [-0.24, -0.07, -0.24], max: [0.24, 0.0, 0.24], cols: NO_COL, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: false
        ),
        StreetLamp => spec!(
            StreetLamp, "street_lamp", Lighting, FloorGrounded, false,
            min: [-0.45, 0.0, -0.45], max: [0.45, 4.75, 0.45], cols: COL_STREET_LAMP, vis: 82.0, shadow: true
        ),
        PlazaLightPole => spec!(
            PlazaLightPole, "plaza_light_pole", Lighting, FloorGrounded, false,
            min: [-0.50, 0.0, -0.50], max: [0.50, 5.75, 0.50], cols: COL_PLAZA_LIGHT_POLE, vis: VIS_OUTDOOR_MED_M, shadow: true
        ),
        RailStationLantern => spec!(
            RailStationLantern, "rail_station_lantern", Lighting, CeilingMounted, false,
            min: [-0.30, -0.42, -3.60], max: [0.30, 0.0, 3.60], cols: NO_COL, vis: VIS_OUTDOOR_MED_M, shadow: false
        ),
        HangingLanternWarm => spec!(
            HangingLanternWarm, "hanging_lantern_warm", Lighting, CeilingMounted, false,
            min: [-0.24, -0.78, -0.24], max: [0.24, 0.0, 0.24], cols: NO_COL, vis: VIS_OUTDOOR_MED_M, shadow: false
        ),
        HangingLanternCyan => spec!(
            HangingLanternCyan, "hanging_lantern_cyan", Lighting, CeilingMounted, false,
            min: [-0.24, -0.78, -0.24], max: [0.24, 0.0, 0.24], cols: NO_COL, vis: VIS_OUTDOOR_MED_M, shadow: false
        ),
        HangingLanternShroom => spec!(
            HangingLanternShroom, "hanging_lantern_shroom", Lighting, CeilingMounted, false,
            min: [-0.24, -0.78, -0.24], max: [0.24, 0.0, 0.24], cols: NO_COL, vis: VIS_OUTDOOR_MED_M, shadow: false
        ),

        // -------------------------------------------------------------------
        // 6. Decor (non-collidable tabletop, wall, floor & facade decor)
        // -------------------------------------------------------------------
        AreaRug => spec!(
            AreaRug, "area_rug", Decor, FloorGrounded, true,
            min: [-0.53, 0.0, -0.53], max: [0.53, 0.032, 0.53], cols: NO_COL, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: false
        ),
        WelcomeMatRug => spec!(
            WelcomeMatRug, "welcome_mat_rug", Decor, FloorGrounded, true,
            min: [-0.55, 0.0, -0.55], max: [0.55, 0.025, 0.55], cols: NO_COL, vis: INDOOR_SMALL_VIS_RANGE_M, shadow: false
        ),
        WelcomeMatOffice => spec!(
            WelcomeMatOffice, "welcome_mat_office", Decor, FloorGrounded, true,
            min: [-0.55, 0.0, -0.55], max: [0.55, 0.025, 0.55], cols: NO_COL, vis: INDOOR_SMALL_VIS_RANGE_M, shadow: false
        ),
        WelcomeMatVelvet => spec!(
            WelcomeMatVelvet, "welcome_mat_velvet", Decor, FloorGrounded, true,
            min: [-0.55, 0.0, -0.55], max: [0.55, 0.025, 0.55], cols: NO_COL, vis: INDOOR_SMALL_VIS_RANGE_M, shadow: false
        ),
        WallArtLandscape01 => spec!(
            WallArtLandscape01, "wall_art_landscape_01", Decor, WallMounted, true,
            min: [-0.56, -0.39, 0.0], max: [0.56, 0.39, 0.05], cols: NO_COL, vis: INDOOR_SMALL_VIS_RANGE_M, shadow: false
        ),
        WallArtLandscape02 => spec!(
            WallArtLandscape02, "wall_art_landscape_02", Decor, WallMounted, true,
            min: [-0.56, -0.39, 0.0], max: [0.56, 0.39, 0.05], cols: NO_COL, vis: INDOOR_SMALL_VIS_RANGE_M, shadow: false
        ),
        WallArtLandscape03 => spec!(
            WallArtLandscape03, "wall_art_landscape_03", Decor, WallMounted, true,
            min: [-0.56, -0.39, 0.0], max: [0.56, 0.39, 0.05], cols: NO_COL, vis: INDOOR_SMALL_VIS_RANGE_M, shadow: false
        ),
        WallArtLandscape04 => spec!(
            WallArtLandscape04, "wall_art_landscape_04", Decor, WallMounted, true,
            min: [-0.56, -0.39, 0.0], max: [0.56, 0.39, 0.05], cols: NO_COL, vis: INDOOR_SMALL_VIS_RANGE_M, shadow: false
        ),
        WallArtPortrait01 => spec!(
            WallArtPortrait01, "wall_art_portrait_01", Decor, WallMounted, true,
            min: [-0.33, -0.37, 0.0], max: [0.33, 0.37, 0.05], cols: NO_COL, vis: INDOOR_SMALL_VIS_RANGE_M, shadow: false
        ),
        WallArtPortrait02 => spec!(
            WallArtPortrait02, "wall_art_portrait_02", Decor, WallMounted, true,
            min: [-0.33, -0.37, 0.0], max: [0.33, 0.37, 0.05], cols: NO_COL, vis: INDOOR_SMALL_VIS_RANGE_M, shadow: false
        ),
        WallArtPortrait03 => spec!(
            WallArtPortrait03, "wall_art_portrait_03", Decor, WallMounted, true,
            min: [-0.33, -0.37, 0.0], max: [0.33, 0.37, 0.05], cols: NO_COL, vis: INDOOR_SMALL_VIS_RANGE_M, shadow: false
        ),
        WallArtPortrait04 => spec!(
            WallArtPortrait04, "wall_art_portrait_04", Decor, WallMounted, true,
            min: [-0.33, -0.37, 0.0], max: [0.33, 0.37, 0.05], cols: NO_COL, vis: INDOOR_SMALL_VIS_RANGE_M, shadow: false
        ),
        WallMirror => spec!(
            WallMirror, "wall_mirror", Decor, WallMounted, true,
            min: [-0.52, 0.0, -0.03], max: [0.52, 0.82, 0.04], cols: NO_COL, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: false
        ),
        HollywoodMirror => spec!(
            HollywoodMirror, "hollywood_mirror", Decor, WallMounted, true,
            min: [-1.02, 0.0, -0.03], max: [1.02, 1.04, 0.08], cols: NO_COL, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: false
        ),
        WindowCurtainsBlue => spec!(
            WindowCurtainsBlue, "window_curtains_blue", Decor, WallMounted, true,
            min: [-0.90, -0.74, 0.0], max: [0.90, 0.62, 0.08], cols: NO_COL, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: false
        ),
        WindowCurtainsWarm => spec!(
            WindowCurtainsWarm, "window_curtains_warm", Decor, WallMounted, true,
            min: [-0.90, -0.74, 0.0], max: [0.90, 0.62, 0.08], cols: NO_COL, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: false
        ),
        WindowCurtainsFabric => spec!(
            WindowCurtainsFabric, "window_curtains_fabric", Decor, WallMounted, true,
            min: [-0.90, -0.74, 0.0], max: [0.90, 0.62, 0.08], cols: NO_COL, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: false
        ),
        WallMenuBoard => spec!(
            WallMenuBoard, "wall_menu_board", Decor, WallMounted, true,
            min: [-0.90, -0.45, 0.0], max: [0.90, 0.43, 0.08], cols: NO_COL, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: false
        ),
        WallMenuBoardLit => spec!(
            WallMenuBoardLit, "wall_menu_board_lit", Decor, WallMounted, true,
            min: [-0.90, -0.45, 0.0], max: [0.90, 0.54, 0.12], cols: NO_COL, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: false
        ),
        ShopMenuPlaque => spec!(
            ShopMenuPlaque, "shop_menu_plaque", Decor, WallMounted, false,
            min: [-0.43, -0.62, 0.0], max: [0.43, 0.62, 0.14], cols: NO_COL, vis: VIS_OUTDOOR_SMALL_M, shadow: false
        ),
        PresentationBoard => spec!(
            PresentationBoard, "presentation_board", Decor, WallMounted, true,
            min: [-1.00, -0.55, 0.0], max: [1.00, 0.55, 0.12], cols: NO_COL, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: false
        ),
        BookStack => spec!(
            BookStack, "book_stack", Decor, FloorGrounded, true,
            min: [-0.15, 0.0, -0.12], max: [0.15, 0.09, 0.12], cols: NO_COL, vis: INDOOR_SMALL_VIS_RANGE_M, shadow: false
        ),
        ServingTray => spec!(
            ServingTray, "serving_tray", Decor, FloorGrounded, true,
            min: [-0.18, 0.0, -0.14], max: [0.18, 0.03, 0.14], cols: NO_COL, vis: INDOOR_SMALL_VIS_RANGE_M, shadow: false
        ),
        CenterpieceBowl => spec!(
            CenterpieceBowl, "centerpiece_bowl", Decor, FloorGrounded, true,
            min: [-0.11, 0.0, -0.11], max: [0.11, 0.07, 0.11], cols: NO_COL, vis: INDOOR_SMALL_VIS_RANGE_M, shadow: false
        ),
        TableMenuTent => spec!(
            TableMenuTent, "table_menu_tent", Decor, FloorGrounded, true,
            min: [-0.05, 0.0, -0.03], max: [0.05, 0.13, 0.04], cols: NO_COL, vis: INDOOR_SMALL_VIS_RANGE_M, shadow: false
        ),
        FoldedApparelStackRed => spec!(
            FoldedApparelStackRed, "folded_apparel_stack_red", Decor, FloorGrounded, true,
            min: [-0.12, 0.0, -0.15], max: [0.12, 0.16, 0.15], cols: NO_COL, vis: INDOOR_SMALL_VIS_RANGE_M, shadow: false
        ),
        FoldedApparelStackBlue => spec!(
            FoldedApparelStackBlue, "folded_apparel_stack_blue", Decor, FloorGrounded, true,
            min: [-0.12, 0.0, -0.15], max: [0.12, 0.16, 0.15], cols: NO_COL, vis: INDOOR_SMALL_VIS_RANGE_M, shadow: false
        ),
        FoldedApparelStackMint => spec!(
            FoldedApparelStackMint, "folded_apparel_stack_mint", Decor, FloorGrounded, true,
            min: [-0.12, 0.0, -0.15], max: [0.12, 0.16, 0.15], cols: NO_COL, vis: INDOOR_SMALL_VIS_RANGE_M, shadow: false
        ),
        StorageBoxCardboard => spec!(
            StorageBoxCardboard, "storage_box_cardboard", Decor, FloorGrounded, true,
            min: [-0.25, 0.0, -0.23], max: [0.25, 0.44, 0.23], cols: NO_COL, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: false
        ),
        StorageCrateWood => spec!(
            StorageCrateWood, "storage_crate_wood", Decor, FloorGrounded, true,
            min: [-0.21, 0.0, -0.20], max: [0.21, 0.38, 0.20], cols: NO_COL, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: false
        ),
        StorageDrumSteel => spec!(
            StorageDrumSteel, "storage_drum_steel", Decor, FloorGrounded, true,
            min: [-0.15, 0.0, -0.15], max: [0.15, 0.48, 0.15], cols: NO_COL, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: false
        ),
        HayManger => spec!(
            HayManger, "hay_manger", Decor, FloorGrounded, true,
            min: [-0.89, 0.0, -0.26], max: [0.89, 0.78, 0.26], cols: NO_COL, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: false
        ),
        WaterBucket => spec!(
            WaterBucket, "water_bucket", Decor, FloorGrounded, true,
            min: [-0.17, 0.0, -0.17], max: [0.17, 0.36, 0.17], cols: NO_COL, vis: INDOOR_SMALL_VIS_RANGE_M, shadow: false
        ),
        BenchVise => spec!(
            BenchVise, "bench_vise", Decor, FloorGrounded, true,
            min: [-0.11, 0.0, -0.09], max: [0.11, 0.16, 0.09], cols: NO_COL, vis: INDOOR_SMALL_VIS_RANGE_M, shadow: false
        ),
        ToolboxRed => spec!(
            ToolboxRed, "toolbox_red", Decor, FloorGrounded, true,
            min: [-0.20, 0.0, -0.10], max: [0.20, 0.18, 0.10], cols: NO_COL, vis: INDOOR_SMALL_VIS_RANGE_M, shadow: false
        ),
        StoredKayakYellow => spec!(
            StoredKayakYellow, "stored_kayak_yellow", Decor, FloorGrounded, true,
            min: [-1.39, 0.0, -0.28], max: [1.39, 0.29, 0.28], cols: NO_COL, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: false
        ),
        StoredKayakCoral => spec!(
            StoredKayakCoral, "stored_kayak_coral", Decor, FloorGrounded, true,
            min: [-1.39, 0.0, -0.28], max: [1.39, 0.29, 0.28], cols: NO_COL, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: false
        ),
        TerracottaPotPlant => spec!(
            TerracottaPotPlant, "terracotta_pot_plant", Decor, FloorGrounded, true,
            min: [-0.19, 0.0, -0.19], max: [0.19, 0.38, 0.19], cols: NO_COL, vis: INDOOR_SMALL_VIS_RANGE_M, shadow: false
        ),
        WateringCan => spec!(
            WateringCan, "watering_can", Decor, FloorGrounded, true,
            min: [-0.12, 0.0, -0.09], max: [0.15, 0.22, 0.09], cols: NO_COL, vis: INDOOR_SMALL_VIS_RANGE_M, shadow: false
        ),
        WindowFlowerBox => spec!(
            WindowFlowerBox, "window_flower_box", Decor, FloorGrounded, false,
            min: [-0.82, 0.0, 0.0], max: [0.82, 0.44, 0.36], cols: NO_COL, vis: VIS_OUTDOOR_SMALL_M, shadow: false
        ),
        AwningStripedShop => spec!(
            AwningStripedShop, "awning_striped_shop", Decor, WallMounted, false,
            min: [-3.00, -0.70, 0.0], max: [3.00, 0.45, 2.00], cols: NO_COL, vis: VIS_OUTDOOR_LARGE_M, shadow: true
        ),
        AwningStripedTan => spec!(
            AwningStripedTan, "awning_striped_tan", Decor, WallMounted, false,
            min: [-1.55, -0.45, 0.0], max: [1.55, 0.35, 1.45], cols: NO_COL, vis: VIS_OUTDOOR_MED_M, shadow: true
        ),
        AwningStripedCoral => spec!(
            AwningStripedCoral, "awning_striped_coral", Decor, WallMounted, false,
            min: [-3.30, -0.50, 0.0], max: [3.30, 0.40, 1.70], cols: NO_COL, vis: VIS_OUTDOOR_LARGE_M, shadow: true
        ),
        AwningStripedCoralSide => spec!(
            AwningStripedCoralSide, "awning_striped_coral_side", Decor, WallMounted, false,
            min: [-4.30, -0.50, 0.0], max: [4.30, 0.40, 1.60], cols: NO_COL, vis: VIS_OUTDOOR_LARGE_M, shadow: true
        ),
        ShopNameplateSign => spec!(
            ShopNameplateSign, "shop_nameplate_sign", Decor, WallMounted, false,
            min: [-0.64, -0.36, 0.0], max: [0.64, 0.36, 0.14], cols: NO_COL, vis: VIS_OUTDOOR_SMALL_M, shadow: false
        ),
        MarketDisplayJarCoral => spec!(
            MarketDisplayJarCoral, "market_display_jar_coral", Decor, FloorGrounded, false,
            min: [-0.12, 0.0, -0.12], max: [0.12, 0.30, 0.12], cols: NO_COL, vis: VIS_OUTDOOR_SMALL_M, shadow: false
        ),
        MarketDisplayJarGold => spec!(
            MarketDisplayJarGold, "market_display_jar_gold", Decor, FloorGrounded, false,
            min: [-0.12, 0.0, -0.12], max: [0.12, 0.30, 0.12], cols: NO_COL, vis: VIS_OUTDOOR_SMALL_M, shadow: false
        ),
        MarketDisplayCrate => spec!(
            MarketDisplayCrate, "market_display_crate", Decor, FloorGrounded, false,
            min: [-0.46, 0.0, -0.26], max: [0.46, 0.34, 0.26], cols: NO_COL, vis: VIS_OUTDOOR_SMALL_M, shadow: false
        ),
        MuseumPainting => spec!(
            MuseumPainting, "museum_painting", Decor, WallMounted, true,
            min: [-1.45, -1.10, -0.08], max: [1.45, 1.10, 0.10], cols: NO_COL, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: false
        ),
        VelvetRope => spec!(
            VelvetRope, "velvet_rope", Decor, FloorGrounded, true,
            min: [-0.62, 0.0, -0.04], max: [0.62, 0.18, 0.04], cols: NO_COL, vis: INDOOR_SMALL_VIS_RANGE_M, shadow: false
        ),
        CaveStashMarker => spec!(
            CaveStashMarker, "cave_stash_marker", Decor, FloorGrounded, true,
            min: [-0.40, 0.0, -0.40], max: [0.40, 0.85, 0.40], cols: NO_COL, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: false
        ),
        GolfFlagstick => spec!(
            GolfFlagstick, "golf_flagstick", Decor, FloorGrounded, false,
            min: [-0.08, 0.0, -0.08], max: [0.65, 2.80, 0.08], cols: NO_COL, vis: VIS_OUTDOOR_MED_M, shadow: false
        ),

        // -------------------------------------------------------------------
        // 7. Outdoor Infrastructure, Maritime, Farm, Rail & Cave Structures
        // -------------------------------------------------------------------
        CafePatioUmbrella => spec!(
            CafePatioUmbrella, "cafe_patio_umbrella", Outdoor, FloorGrounded, false,
            min: [-1.45, 0.0, -1.45], max: [1.45, 2.94, 1.45], cols: COL_CAFE_PATIO_UMBRELLA, vis: VIS_OUTDOOR_SMALL_M, shadow: true
        ),
        FarmWagon => spec!(
            FarmWagon, "farm_wagon", Outdoor, FloorGrounded, false,
            min: [-1.15, 0.0, -2.50], max: [1.15, 1.45, 2.50], cols: COL_FARM_WAGON, vis: 155.0, shadow: true
        ),
        HayBaleBlock => spec!(
            HayBaleBlock, "hay_bale_block", Outdoor, FloorGrounded, false,
            min: [-1.00, 0.0, -0.98], max: [1.00, 0.94, 0.98], cols: COL_HAY_BALE, vis: VIS_OUTDOOR_MED_M, shadow: true
        ),
        HayBaleBlockSmall => spec!(
            HayBaleBlockSmall, "hay_bale_block_small", Outdoor, FloorGrounded, false,
            min: [-0.86, 0.0, -1.10], max: [0.86, 0.88, 1.10], cols: COL_HAY_BALE_SMALL, vis: VIS_OUTDOOR_MED_M, shadow: true
        ),
        HayBaleBlockLarge => spec!(
            HayBaleBlockLarge, "hay_bale_block_large", Outdoor, FloorGrounded, false,
            min: [-1.20, 0.0, -1.10], max: [1.20, 1.20, 1.10], cols: COL_HAY_BALE_LARGE, vis: VIS_OUTDOOR_MED_M, shadow: true
        ),
        RailStationPlatform => spec!(
            RailStationPlatform, "rail_station_platform", Outdoor, EmbeddedFoundation, false,
            min: [-2.40, -4.20, -8.20], max: [2.40, 0.65, 8.20], cols: COL_RAIL_PLATFORM, vis: 360.0, shadow: true
        ),
        RailStationCanopy => spec!(
            RailStationCanopy, "rail_station_canopy", Outdoor, FloorGrounded, false,
            min: [-2.40, 0.0, -7.80], max: [2.40, 4.40, 7.80], cols: COL_RAIL_STATION_CANOPY, vis: 360.0, shadow: true
        ),
        RailGradeCrossing => spec!(
            RailGradeCrossing, "rail_grade_crossing", Outdoor, FloorGrounded, false,
            min: [-2.30, 0.0, -4.50], max: [2.30, 0.16, 4.50], cols: COL_RAIL_CROSSING, vis: 180.0, shadow: true
        ),
        FencePanel4m => spec!(
            FencePanel4m, "fence_panel_4m", Outdoor, FloorGrounded, false,
            min: [-0.15, 0.0, -2.00], max: [0.15, 1.18, 2.00], cols: COL_FENCE_4M, vis: 85.0, shadow: true
        ),
        FarmHedgerow => spec!(
            FarmHedgerow, "farm_hedgerow", Outdoor, FloorGrounded, false,
            min: [-1.00, 0.0, -7.00], max: [1.00, 1.75, 7.00], cols: COL_HEDGEROW, vis: VIS_OUTDOOR_LARGE_M, shadow: true
        ),
        MailboxPost => spec!(
            MailboxPost, "mailbox_post", Outdoor, FloorGrounded, false,
            min: [-0.22, 0.0, -0.28], max: [0.22, 1.32, 0.28], cols: COL_MAILBOX, vis: 62.0, shadow: true
        ),
        FireHydrant => spec!(
            FireHydrant, "fire_hydrant", Outdoor, FloorGrounded, false,
            min: [-0.24, 0.0, -0.24], max: [0.24, 0.88, 0.24], cols: COL_HYDRANT, vis: 58.0, shadow: true
        ),
        GraniteBollard => spec!(
            GraniteBollard, "granite_bollard", Outdoor, FloorGrounded, false,
            min: [-0.24, 0.0, -0.24], max: [0.24, 0.98, 0.24], cols: COL_BOLLARD, vis: 80.0, shadow: true
        ),
        MooringBollard => spec!(
            MooringBollard, "mooring_bollard", Outdoor, FloorGrounded, false,
            min: [-0.24, 0.0, -0.24], max: [0.24, 0.68, 0.24], cols: COL_MOORING_BOLLARD, vis: 80.0, shadow: true
        ),
        TrailSignpost => spec!(
            TrailSignpost, "trail_signpost", Outdoor, FloorGrounded, false,
            min: [-0.58, 0.0, -0.24], max: [0.58, 2.10, 0.24], cols: COL_SIGNPOST, vis: 110.0, shadow: true
        ),
        CaveClueSignpost => spec!(
            CaveClueSignpost, "cave_clue_signpost", Outdoor, FloorGrounded, false,
            min: [-0.52, 0.0, -0.20], max: [0.52, 1.98, 0.20], cols: COL_SIGNPOST, vis: 110.0, shadow: true
        ),
        CampTentBlue => spec!(
            CampTentBlue, "camp_tent_blue", Outdoor, FloorGrounded, false,
            min: [-1.45, 0.0, -1.65], max: [1.45, 1.92, 1.65], cols: COL_CAMP_TENT, vis: 320.0, shadow: true
        ),
        CampTentYellow => spec!(
            CampTentYellow, "camp_tent_yellow", Outdoor, FloorGrounded, false,
            min: [-1.45, 0.0, -1.65], max: [1.45, 1.92, 1.65], cols: COL_CAMP_TENT, vis: 320.0, shadow: true
        ),
        CampfireStoneRing => spec!(
            CampfireStoneRing, "campfire_stone_ring", Outdoor, FloorGrounded, false,
            min: [-0.90, 0.0, -0.90], max: [0.90, 0.48, 0.90], cols: COL_CAMPFIRE_RING, vis: 140.0, shadow: true
        ),
        CampfireEmbers => spec!(
            CampfireEmbers, "campfire_embers", Outdoor, FloorGrounded, false,
            min: [-0.52, 0.0, -0.52], max: [0.52, 0.45, 0.52], cols: NO_COL, vis: 140.0, shadow: false
        ),
        BackyardPool => spec!(
            BackyardPool, "backyard_pool", Outdoor, EmbeddedFoundation, false,
            min: [-4.20, -1.40, -2.80], max: [4.20, 0.95, 2.80], cols: COL_BACKYARD_POOL, vis: VIS_OUTDOOR_LARGE_M, shadow: false
        ),
        MarinaFingerPier => spec!(
            MarinaFingerPier, "marina_finger_pier", Outdoor, EmbeddedFoundation, false,
            min: [-2.00, -4.50, -12.00], max: [2.00, 0.95, 12.00], cols: COL_MARINA_PIER, vis: 480.0, shadow: true
        ),
        SailboatMoored => spec!(
            SailboatMoored, "sailboat_moored", Outdoor, EmbeddedFoundation, false,
            min: [-1.20, -0.45, -3.00], max: [1.20, 5.80, 3.00], cols: COL_SAILBOAT, vis: 380.0, shadow: true
        ),
        FoodTruck => spec!(
            FoodTruck, "food_truck", Outdoor, FloorGrounded, false,
            min: [-1.45, 0.0, -3.15], max: [1.45, 3.05, 3.15], cols: COL_FOOD_TRUCK, vis: 165.0, shadow: true
        ),
        NewsstandKiosk => spec!(
            NewsstandKiosk, "newsstand_kiosk", Outdoor, FloorGrounded, false,
            min: [-1.45, 0.0, -0.95], max: [1.45, 2.75, 0.95], cols: COL_NEWSSTAND, vis: VIS_OUTDOOR_MED_M, shadow: true
        ),
        BoardwalkKiosk => spec!(
            BoardwalkKiosk, "boardwalk_kiosk", Outdoor, FloorGrounded, false,
            min: [-1.65, 0.0, -1.15], max: [1.65, 3.05, 1.15], cols: COL_BOARDWALK_KIOSK, vis: VIS_OUTDOOR_LARGE_M, shadow: true
        ),
        RooftopWaterTower => spec!(
            RooftopWaterTower, "rooftop_water_tower", Outdoor, FloorGrounded, false,
            min: [-1.75, 0.0, -1.75], max: [1.75, 5.60, 1.75], cols: COL_WATER_TOWER, vis: VIS_MEGABLOCK_M, shadow: true
        ),
        FortCannon => spec!(
            FortCannon, "fort_cannon", Outdoor, FloorGrounded, false,
            min: [-0.70, 0.0, -1.25], max: [0.70, 1.30, 1.25], cols: COL_FORT_CANNON, vis: 320.0, shadow: true
        ),
        MuseumColumn => spec!(
            MuseumColumn, "museum_column", Outdoor, FloorGrounded, false,
            min: [-0.85, 0.0, -0.85], max: [0.85, 10.40, 0.85], cols: COL_MUSEUM_COLUMN, vis: 190.0, shadow: true
        ),
        VaultColumnBrass => spec!(
            VaultColumnBrass, "vault_column_brass", Outdoor, FloorGrounded, true,
            min: [-0.46, 0.0, -0.46], max: [0.46, 4.60, 0.46], cols: NO_COL, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        VaultColumnStone => spec!(
            VaultColumnStone, "vault_column_stone", Outdoor, FloorGrounded, true,
            min: [-0.46, 0.0, -0.46], max: [0.46, 4.60, 0.46], cols: NO_COL, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        RelicPedestalStone => spec!(
            RelicPedestalStone, "relic_pedestal_stone", Outdoor, FloorGrounded, true,
            min: [-1.15, 0.0, -1.15], max: [1.15, 1.11, 1.15], cols: COL_RELIC_PEDESTAL, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        RelicPedestalWood => spec!(
            RelicPedestalWood, "relic_pedestal_wood", Outdoor, FloorGrounded, true,
            min: [-1.15, 0.0, -1.15], max: [1.15, 1.11, 1.15], cols: COL_RELIC_PEDESTAL, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        RelicPedestalBrass => spec!(
            RelicPedestalBrass, "relic_pedestal_brass", Outdoor, FloorGrounded, true,
            min: [-1.15, 0.0, -1.15], max: [1.15, 1.11, 1.15], cols: COL_RELIC_PEDESTAL, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        RelicPedestalSteel => spec!(
            RelicPedestalSteel, "relic_pedestal_steel", Outdoor, FloorGrounded, true,
            min: [-1.15, 0.0, -1.15], max: [1.15, 1.11, 1.15], cols: COL_RELIC_PEDESTAL, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: true
        ),
        StoneMarkerCairnCyan => spec!(
            StoneMarkerCairnCyan, "stone_marker_cairn_cyan", Outdoor, FloorGrounded, false,
            min: [-0.64, 0.0, -0.64], max: [0.64, 1.12, 0.64], cols: NO_COL, vis: VIS_OUTDOOR_MED_M, shadow: true
        ),
        StoneMarkerCairnWarm => spec!(
            StoneMarkerCairnWarm, "stone_marker_cairn_warm", Outdoor, FloorGrounded, false,
            min: [-0.64, 0.0, -0.64], max: [0.64, 1.12, 0.64], cols: NO_COL, vis: VIS_OUTDOOR_MED_M, shadow: true
        ),
        StoneMarkerCairnGold => spec!(
            StoneMarkerCairnGold, "stone_marker_cairn_gold", Outdoor, FloorGrounded, false,
            min: [-0.64, 0.0, -0.64], max: [0.64, 1.12, 0.64], cols: NO_COL, vis: VIS_OUTDOOR_MED_M, shadow: true
        ),
        StoneMarkerCairnSea => spec!(
            StoneMarkerCairnSea, "stone_marker_cairn_sea", Outdoor, FloorGrounded, false,
            min: [-0.64, 0.0, -0.64], max: [0.64, 1.12, 0.64], cols: NO_COL, vis: VIS_OUTDOOR_MED_M, shadow: true
        ),

        // -------------------------------------------------------------------
        // 8. Foliage, Natural & Cave Flora/Minerals
        // -------------------------------------------------------------------
        TreePine => spec!(
            TreePine, "tree_pine", Foliage, FloorGrounded, false,
            min: [-3.20, 0.0, -3.20], max: [3.20, 12.20, 3.20], cols: COL_TREE_TRUNK, vis: VIS_TREE_M, shadow: true
        ),
        TreeOak => spec!(
            TreeOak, "tree_oak", Foliage, FloorGrounded, false,
            min: [-4.40, 0.0, -4.40], max: [4.40, 9.60, 4.40], cols: COL_TREE_TRUNK, vis: VIS_TREE_M, shadow: true
        ),
        TreePlanter => spec!(
            TreePlanter, "tree_planter", Foliage, EmbeddedFoundation, false,
            min: [-(TREE_PLANTER_RIM_W_M * 0.5), TREE_PLANTER_SKIRT_BOTTOM_M, -(TREE_PLANTER_RIM_W_M * 0.5)],
            max: [TREE_PLANTER_RIM_W_M * 0.5, TREE_PLANTER_WALL_H_M, TREE_PLANTER_RIM_W_M * 0.5],
            cols: COL_TREE_PLANTER, vis: VIS_TREE_M, shadow: true
        ),
        HangingApple => spec!(
            HangingApple, "hanging_apple", Foliage, FloorGrounded, false,
            min: [-0.24, 0.0, -0.24], max: [0.24, 0.44, 0.24], cols: NO_COL, vis: 95.0, shadow: false
        ),
        PottedMiniTree => spec!(
            PottedMiniTree, "potted_mini_tree", Foliage, FloorGrounded, false,
            min: [-0.85, 0.0, -0.85], max: [0.85, 2.45, 0.85], cols: COL_POTTED_MINI_TREE, vis: VIS_OUTDOOR_MED_M, shadow: true
        ),
        PottedShrub => spec!(
            PottedShrub, "potted_shrub", Foliage, FloorGrounded, false,
            min: [-0.62, 0.0, -0.62], max: [0.62, 1.25, 0.62], cols: COL_POTTED_SHRUB, vis: VIS_OUTDOOR_SMALL_M, shadow: true
        ),
        FlowerPlanter => spec!(
            FlowerPlanter, "flower_planter", Foliage, FloorGrounded, false,
            min: [-0.52, 0.0, -0.52], max: [0.52, 1.12, 0.52], cols: COL_FLOWER_PLANTER, vis: 66.0, shadow: true
        ),
        FloorPlanterTerracotta => spec!(
            FloorPlanterTerracotta, "floor_planter_terracotta", Foliage, FloorGrounded, true,
            min: [-0.36, 0.0, -0.36], max: [0.36, 1.12, 0.36], cols: COL_FLOOR_PLANTER, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: true
        ),
        FloorPlanterMarble => spec!(
            FloorPlanterMarble, "floor_planter_marble", Foliage, FloorGrounded, true,
            min: [-0.36, 0.0, -0.36], max: [0.36, 1.12, 0.36], cols: COL_FLOOR_PLANTER, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: true
        ),
        FloorPlanterWood => spec!(
            FloorPlanterWood, "floor_planter_wood", Foliage, FloorGrounded, true,
            min: [-0.36, 0.0, -0.36], max: [0.36, 1.12, 0.36], cols: COL_FLOOR_PLANTER, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: true
        ),
        BushCluster => spec!(
            BushCluster, "bush_cluster", Foliage, FloorGrounded, false,
            min: [-1.15, 0.0, -1.15], max: [1.15, 1.25, 1.15], cols: NO_COL, vis: VIS_OUTDOOR_MED_M, shadow: false
        ),
        WildflowerPatch => spec!(
            WildflowerPatch, "wildflower_patch", Foliage, FloorGrounded, false,
            min: [-0.90, 0.0, -0.90], max: [0.90, 0.52, 0.90], cols: NO_COL, vis: VIS_OUTDOOR_SMALL_M, shadow: false
        ),
        GrassTuft => spec!(
            GrassTuft, "grass_tuft", Foliage, FloorGrounded, false,
            min: [-0.45, 0.0, -0.45], max: [0.45, 0.65, 0.45], cols: NO_COL, vis: VIS_OUTDOOR_SMALL_M, shadow: false
        ),
        CattailReeds => spec!(
            CattailReeds, "cattail_reeds", Foliage, FloorGrounded, false,
            min: [-0.55, 0.0, -0.55], max: [0.55, 1.55, 0.55], cols: NO_COL, vis: VIS_OUTDOOR_MED_M, shadow: false
        ),
        BoulderGranite => spec!(
            BoulderGranite, "boulder_granite", Foliage, FloorGrounded, false,
            min: [-1.35, 0.0, -1.25], max: [1.35, 1.85, 1.25], cols: COL_BOULDER, vis: VIS_OUTDOOR_LARGE_M, shadow: true
        ),
        TimberLog => spec!(
            TimberLog, "timber_log", Foliage, FloorGrounded, false,
            min: [-0.55, 0.0, -2.30], max: [0.55, 1.10, 2.30], cols: COL_TIMBER_LOG, vis: 140.0, shadow: true
        ),
        TimberChock => spec!(
            TimberChock, "timber_chock", Foliage, FloorGrounded, false,
            min: [-1.10, 0.0, -0.14], max: [1.10, 0.24, 0.14], cols: NO_COL, vis: VIS_OUTDOOR_MED_M, shadow: false
        ),
        FallenLog => spec!(
            FallenLog, "fallen_log", Foliage, FloorGrounded, false,
            min: [-0.55, 0.0, -2.20], max: [0.55, 0.95, 2.20], cols: COL_FALLEN_LOG, vis: VIS_OUTDOOR_LARGE_M, shadow: true
        ),
        HaystackRick => spec!(
            HaystackRick, "haystack_rick", Foliage, FloorGrounded, false,
            min: [-1.85, 0.0, -1.85], max: [1.85, 2.90, 1.85], cols: COL_HAYSTACK_RICK, vis: VIS_OUTDOOR_LARGE_M, shadow: true
        ),
        CaveStalactiteRock => spec!(
            CaveStalactiteRock, "cave_stalactite_rock", Foliage, FloorGrounded, true,
            min: [-0.45, 0.0, -0.45], max: [0.45, 1.40, 0.45], cols: NO_COL, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: false
        ),
        CaveStalactiteStone => spec!(
            CaveStalactiteStone, "cave_stalactite_stone", Foliage, FloorGrounded, true,
            min: [-0.45, 0.0, -0.45], max: [0.45, 1.40, 0.45], cols: NO_COL, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: false
        ),
        CaveCrystalCyan => spec!(
            CaveCrystalCyan, "cave_crystal_cyan", Foliage, FloorGrounded, true,
            min: [-0.40, 0.0, -0.40], max: [0.40, 2.00, 0.40], cols: NO_COL, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: false
        ),
        CaveCrystalAmethyst => spec!(
            CaveCrystalAmethyst, "cave_crystal_amethyst", Foliage, FloorGrounded, true,
            min: [-0.40, 0.0, -0.40], max: [0.40, 2.00, 0.40], cols: NO_COL, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: false
        ),
        GlowshroomCyan => spec!(
            GlowshroomCyan, "glowshroom_cyan", Foliage, FloorGrounded, true,
            min: [-0.70, 0.0, -0.70], max: [0.70, 1.75, 0.70], cols: NO_COL, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: false
        ),
        GlowshroomAmber => spec!(
            GlowshroomAmber, "glowshroom_amber", Foliage, FloorGrounded, true,
            min: [-0.70, 0.0, -0.70], max: [0.70, 1.75, 0.70], cols: NO_COL, vis: INDOOR_MEDIUM_VIS_RANGE_M, shadow: false
        ),

        // -------------------------------------------------------------------
        // 9. Gags & Activity Markers
        // -------------------------------------------------------------------
        TrampolinePad => spec!(
            TrampolinePad, "trampoline_pad", Gags, FloorGrounded, false,
            min: [-2.45, 0.0, -2.45], max: [2.45, 0.58, 2.45], cols: COL_TRAMPOLINE, vis: VIS_GAG_M, shadow: true
        ),
        GeyserPad => spec!(
            GeyserPad, "geyser_pad", Gags, FloorGrounded, false,
            min: [-1.85, 0.0, -1.85], max: [1.85, 0.42, 1.85], cols: COL_GEYSER_PAD, vis: VIS_GAG_M, shadow: false
        ),
        BounceMushroomPad => spec!(
            BounceMushroomPad, "bounce_mushroom_pad", Gags, FloorGrounded, true,
            min: [-1.50, 0.0, -1.50], max: [1.50, 0.85, 1.50], cols: NO_COL, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: false
        ),
        CaveGeyserPad => spec!(
            CaveGeyserPad, "cave_geyser_pad", Gags, FloorGrounded, true,
            min: [-1.40, 0.0, -1.40], max: [1.40, 0.42, 1.40], cols: NO_COL, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: false
        ),
        HoardDen => spec!(
            HoardDen, "hoard_den", Gags, FloorGrounded, false,
            min: [-1.20, 0.0, -1.20], max: [1.20, 0.55, 1.20], cols: NO_COL, vis: 100.0, shadow: false
        ),
        GoldenFerretTrophy => spec!(
            GoldenFerretTrophy, "golden_ferret_trophy", Gags, FloorGrounded, false,
            min: [-0.55, 0.0, -0.55], max: [0.55, 1.55, 0.55], cols: NO_COL, vis: 110.0, shadow: false
        ),
        StuntRing => spec!(
            StuntRing, "stunt_ring", Gags, FloorGrounded, false,
            min: [-2.80, 0.0, -0.40], max: [2.80, 5.60, 0.40], cols: NO_COL, vis: 150.0, shadow: false
        ),
        ActivityBeacon => spec!(
            ActivityBeacon, "activity_beacon", Gags, FloorGrounded, false,
            min: [-0.90, 0.0, -0.90], max: [0.90, 4.20, 0.90], cols: NO_COL, vis: 155.0, shadow: false
        ),
        SecretRelic => spec!(
            SecretRelic, "secret_relic", Gags, CenterPivoted, true,
            min: [-0.45, -0.55, -0.45], max: [0.45, 0.55, 0.45], cols: NO_COL, vis: INDOOR_LARGE_VIS_RANGE_M, shadow: false
        ),
        HighStrikerGame => spec!(
            HighStrikerGame, "high_striker_game", Gags, FloorGrounded, false,
            min: [-0.75, 0.0, -0.75], max: [0.75, 5.30, 0.75], cols: COL_HIGH_STRIKER, vis: VIS_OUTDOOR_LARGE_M, shadow: true
        ),
        PinballBumper => spec!(
            PinballBumper, "pinball_bumper", Gags, FloorGrounded, false,
            min: [-0.72, 0.0, -0.72], max: [0.72, 0.92, 0.72], cols: COL_PINBALL_BUMPER, vis: VIS_OUTDOOR_MED_M, shadow: true
        ),
        ExpressHornPost => spec!(
            ExpressHornPost, "express_horn_post", Gags, FloorGrounded, false,
            min: [-0.30, 0.0, -0.30], max: [0.30, 1.48, 0.30], cols: COL_HORN_POST, vis: VIS_OUTDOOR_MED_M, shadow: true
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::catalog::{
        CATALOG_MESHES_DIR_RES, CATALOG_SCENES_ROOT_RES, CatalogColliderShape, CatalogMeshBatch,
        CatalogPlacement, INDOOR_MAX_VIS_RANGE_M,
    };
    use crate::world::materials::MaterialKey;
    use std::collections::HashSet;
    use std::f32::consts::FRAC_PI_2;

    fn is_valid_snake_case_slug(s: &str) -> bool {
        if s.is_empty() || s.starts_with('_') || s.ends_with('_') || s.contains("__") {
            return false;
        }
        s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    }

    #[test]
    fn catalog_asset_all_has_unique_ids_slugs_and_canonical_paths() {
        let mut seen_ids = HashSet::new();
        let mut seen_slugs = HashSet::new();
        let mut categories_seen = HashSet::new();

        for &id in CatalogAssetId::ALL {
            assert!(seen_ids.insert(id), "Duplicate CatalogAssetId in ALL: {id:?}");
            let spec = catalog_spec(id);
            assert_eq!(spec.id, id, "catalog_spec({id:?}).id mismatch");
            assert!(
                is_valid_snake_case_slug(spec.slug),
                "Invalid ASCII snake_case slug '{}' for {id:?}",
                spec.slug
            );
            assert!(
                seen_slugs.insert(spec.slug),
                "Duplicate catalogue slug '{}'",
                spec.slug
            );
            assert_eq!(
                CatalogAssetId::from_slug(spec.slug),
                Some(id),
                "from_slug roundtrip failed for '{}'",
                spec.slug
            );
            let scene_path = spec.scene_path();
            let expected_prefix =
                format!("{CATALOG_SCENES_ROOT_RES}/{}/", spec.category.dir_slug());
            assert!(
                scene_path.starts_with(&expected_prefix) && scene_path.ends_with(".tscn"),
                "Unexpected scene path '{scene_path}'"
            );
            let mesh_path = spec.mesh_path();
            assert!(
                mesh_path.starts_with(&format!("{CATALOG_MESHES_DIR_RES}/"))
                    && mesh_path.ends_with(".res"),
                "Unexpected mesh path '{mesh_path}'"
            );
            assert!(
                !spec.node_class_name().is_empty()
                    && spec
                        .node_class_name()
                        .chars()
                        .next()
                        .is_some_and(|c| c.is_ascii_uppercase()),
                "Invalid PascalCase node name for '{}'",
                spec.slug
            );
            categories_seen.insert(spec.category);
        }

        // All 9 canonical categories must be populated.
        for &cat in CatalogCategory::ALL {
            assert!(
                categories_seen.contains(&cat),
                "Category {cat:?} has zero catalogue assets"
            );
        }
    }

    #[test]
    fn catalog_asset_bounds_origins_visibility_and_colliders_are_valid() {
        for &id in CatalogAssetId::ALL {
            let spec = catalog_spec(id);
            for axis in 0..3 {
                assert!(
                    spec.local_bounds_min_m[axis].is_finite()
                        && spec.local_bounds_max_m[axis].is_finite(),
                    "Non-finite bounds on '{}'",
                    spec.slug
                );
                assert!(
                    spec.local_bounds_min_m[axis] < spec.local_bounds_max_m[axis],
                    "Degenerate bounds on '{}' axis {axis}: min={} max={}",
                    spec.slug,
                    spec.local_bounds_min_m[axis],
                    spec.local_bounds_max_m[axis]
                );
            }

            // Origin datum invariant.
            match spec.origin_kind {
                CatalogOriginKind::FloorGrounded => {
                    assert!(
                        spec.local_bounds_min_m[1].abs() <= 0.025,
                        "FloorGrounded '{}' must rest at y=0, got min_y={}",
                        spec.slug,
                        spec.local_bounds_min_m[1]
                    );
                }
                CatalogOriginKind::CeilingMounted => {
                    assert!(
                        spec.local_bounds_max_m[1].abs() <= 0.025
                            && spec.local_bounds_min_m[1] < 0.0,
                        "CeilingMounted '{}' must hang below y=0, got y=[{}, {}]",
                        spec.slug,
                        spec.local_bounds_min_m[1],
                        spec.local_bounds_max_m[1]
                    );
                }
                CatalogOriginKind::EmbeddedFoundation => {
                    assert!(
                        spec.local_bounds_min_m[1] < 0.0 && spec.local_bounds_max_m[1] > 0.0,
                        "EmbeddedFoundation '{}' must straddle y=0, got y=[{}, {}]",
                        spec.slug,
                        spec.local_bounds_min_m[1],
                        spec.local_bounds_max_m[1]
                    );
                }
                CatalogOriginKind::WallMounted => {
                    assert!(
                        spec.local_bounds_max_m[2] > 0.0,
                        "WallMounted '{}' must protrude into +Z, got max_z={}",
                        spec.slug,
                        spec.local_bounds_max_m[2]
                    );
                }
                CatalogOriginKind::CenterPivoted => {
                    assert!(
                        spec.local_bounds_min_m[1] < 0.0 && spec.local_bounds_max_m[1] > 0.0,
                        "CenterPivoted '{}' must straddle y=0, got y=[{}, {}]",
                        spec.slug,
                        spec.local_bounds_min_m[1],
                        spec.local_bounds_max_m[1]
                    );
                }
            }

            assert!(
                spec.visibility_range_end_m.is_finite() && spec.visibility_range_end_m > 0.0,
                "Invalid visibility_range_end_m={} on '{}'",
                spec.visibility_range_end_m,
                spec.slug
            );
            if spec.is_indoor {
                assert!(
                    spec.visibility_range_end_m <= INDOOR_MAX_VIS_RANGE_M,
                    "Indoor asset '{}' exceeds {INDOOR_MAX_VIS_RANGE_M}m vis cap: {}",
                    spec.slug,
                    spec.visibility_range_end_m
                );
            }

            let mut col_names = HashSet::new();
            for col in spec.colliders {
                assert!(
                    !col.name.is_empty() && col_names.insert(col.name),
                    "Duplicate or empty collider name '{}' on '{}'",
                    col.name,
                    spec.slug
                );
                assert!(
                    col.center_m.iter().all(|v| v.is_finite()),
                    "Non-finite collider center on '{}'",
                    spec.slug
                );
                match col.shape {
                    CatalogColliderShape::Box { half_extents_m } => {
                        assert!(
                            half_extents_m.iter().all(|&v| v.is_finite() && v > 0.0),
                            "Invalid box collider half extents on '{}'",
                            spec.slug
                        );
                    }
                    CatalogColliderShape::Cylinder { radius_m, height_m } => {
                        assert!(
                            radius_m.is_finite()
                                && radius_m > 0.0
                                && height_m.is_finite()
                                && height_m > 0.0,
                            "Invalid cylinder collider on '{}'",
                            spec.slug
                        );
                    }
                    CatalogColliderShape::Sphere { radius_m } => {
                        assert!(
                            radius_m.is_finite() && radius_m > 0.0,
                            "Invalid sphere collider on '{}'",
                            spec.slug
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn catalog_placement_world_colliders_rotate_accurately() {
        // Sofa at (2.0, 0.5, -1.0) rotated +90 deg (+PI/2) around +Y:
        // local (0, y, -0.34) rotates to (-0.34, y, 0) since wx = x*cos + z*sin, wz = -x*sin + z*cos.
        let p = CatalogPlacement::new(CatalogAssetId::SofaNavy, [2.0, 0.5, -1.0], FRAC_PI_2);
        assert!(p.has_unit_scale());
        let cols = p.world_colliders();
        assert_eq!(cols.len(), 2);

        // Back collider: local center (0, 0.56, -0.34), half extents (1.03, 0.28, 0.08).
        // After +PI/2 yaw: X half-extent becomes 0.08 around 2.0 - 0.34 = 1.66; Z half-extent becomes 1.03 around -1.0.
        let back = cols[1];
        assert!((back.min_m[0] - 1.58).abs() < 1e-4, "back.min_x={}", back.min_m[0]);
        assert!((back.max_m[0] - 1.74).abs() < 1e-4, "back.max_x={}", back.max_m[0]);
        assert!((back.min_m[1] - 0.78).abs() < 1e-4, "back.min_y={}", back.min_m[1]);
        assert!((back.max_m[1] - 1.34).abs() < 1e-4, "back.max_y={}", back.max_m[1]);
        assert!((back.min_m[2] - (-2.03)).abs() < 1e-4, "back.min_z={}", back.min_m[2]);
        assert!((back.max_m[2] - 0.03).abs() < 1e-4, "back.max_z={}", back.max_m[2]);

        // Non-collidable rug returns 0 colliders and scales world_aabb cleanly.
        let rug = CatalogPlacement::new(CatalogAssetId::AreaRug, [1.0, 0.0, 2.0], 0.0)
            .with_scale([3.0, 1.0, 2.0]);
        assert!(rug.world_colliders().is_empty());
        let (rmin, rmax) = rug.world_aabb();
        assert!((rmax[0] - rmin[0] - 3.18).abs() < 1e-3);
        assert!((rmax[2] - rmin[2] - 2.12).abs() < 1e-3);
    }

    #[test]
    fn catalog_mesh_batch_builds_deterministic_cw_surfaces() {
        let mut batch = CatalogMeshBatch::new();
        assert!(batch.is_empty());

        batch.push_box_from_y(MaterialKey::WainscotWood, 0.0, 0.0, 0.0, 1.2, 0.8, 0.6, 0.0);
        batch.push_cyl_from_y(MaterialKey::BrassTrim, 0.0, 0.8, 0.0, 0.2, 0.3, 10);
        batch.push_sphere_from_y(MaterialKey::FoliageApple, 0.0, 1.1, 0.0, 0.4, 0.3);

        assert!(!batch.is_empty());
        assert_eq!(batch.surface_count(), 3);
        assert!(batch.total_triangles() > 20);

        let (bmin, bmax) = batch.aabb().expect("non-empty batch has AABB");
        assert!((bmin[0] - (-0.6)).abs() < 1e-4);
        assert!((bmax[0] - 0.6).abs() < 1e-4);
        assert!(bmin[1].abs() < 1e-4);
        assert!((bmax[1] - 1.4).abs() < 1e-4);

        // Verify CW winding and finite normals on every triangle across all surfaces.
        for (_, buf) in batch.iter_surfaces() {
            assert_eq!(buf.indices.len() % 3, 0);
            for tri in buf.indices.chunks_exact(3) {
                let p0 = buf.positions[tri[0] as usize];
                let p1 = buf.positions[tri[1] as usize];
                let p2 = buf.positions[tri[2] as usize];
                let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
                let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
                let face = [
                    e1[1] * e2[2] - e1[2] * e2[1],
                    e1[2] * e2[0] - e1[0] * e2[2],
                    e1[0] * e2[1] - e1[1] * e2[0],
                ];
                let n0 = buf.normals[tri[0] as usize];
                let n1 = buf.normals[tri[1] as usize];
                let n2 = buf.normals[tri[2] as usize];
                let avg_n = [n0[0] + n1[0] + n2[0], n0[1] + n1[1] + n2[1], n0[2] + n1[2] + n2[2]];
                let dot = face[0] * avg_n[0] + face[1] * avg_n[1] + face[2] * avg_n[2];
                assert!(dot < -1e-6, "Triangle not Godot CW front-facing (dot={dot})");
            }
        }
    }
}
