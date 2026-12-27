//! Canonical registry of all 33 Hero Chaos Zone landmarks, hoard dens, and district quests (Godot-free).

use crate::world::map::District;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(usize)]
pub enum LandmarkId {
    // Frontier (5)
    FireLookout = 0,
    PineRidgeCampground = 1,
    WildernessLodge = 2,
    HistoricCaveMine = 3,
    ScenicFallsViewpoint = 4,
    // Rural (5)
    RedBarnWindmill = 5,
    AppleOrchardMarket = 6,
    EquestrianRanch = 7,
    RiverKayakPicnic = 8,
    CoveredBridge = 9,
    // Rurban (3)
    BotanicalGarden = 10,
    HeritageAmphitheater = 11,
    GolfCourseClubhouse = 12,
    // Suburban (3)
    WaterTower = 13,
    CulDeSacsPools = 14,
    StripMall = 15,
    // Urban (7)
    Planetarium = 16,
    CityArtMuseum = 17,
    FountainSquare = 18,
    ClockTowerPlaza = 19,
    SeafoodMarket = 20,
    BoardwalkMarina = 21,
    Aquarium = 22,
    // Megalopolis (4)
    CoastalLighthouse = 23,
    ObservationDome = 24,
    HistoricFort = 25,
    CarnivalPier = 26,
    // Expansion Hero Chaos Zones (6)
    TimberMill = 27,
    CountryFairground = 28,
    SuburbanSkatePark = 29,
    FoodTruckPlaza = 30,
    ArcadeBazaar = 31,
    MetroSkybridgePlaza = 32,
}

impl LandmarkId {
    pub const COUNT: usize = 33;

    pub const ALL: [LandmarkId; 33] = [
        Self::FireLookout,
        Self::PineRidgeCampground,
        Self::WildernessLodge,
        Self::HistoricCaveMine,
        Self::ScenicFallsViewpoint,
        Self::RedBarnWindmill,
        Self::AppleOrchardMarket,
        Self::EquestrianRanch,
        Self::RiverKayakPicnic,
        Self::CoveredBridge,
        Self::BotanicalGarden,
        Self::HeritageAmphitheater,
        Self::GolfCourseClubhouse,
        Self::WaterTower,
        Self::CulDeSacsPools,
        Self::StripMall,
        Self::Planetarium,
        Self::CityArtMuseum,
        Self::FountainSquare,
        Self::ClockTowerPlaza,
        Self::SeafoodMarket,
        Self::BoardwalkMarina,
        Self::Aquarium,
        Self::CoastalLighthouse,
        Self::ObservationDome,
        Self::HistoricFort,
        Self::CarnivalPier,
        Self::TimberMill,
        Self::CountryFairground,
        Self::SuburbanSkatePark,
        Self::FoodTruckPlaza,
        Self::ArcadeBazaar,
        Self::MetroSkybridgePlaza,
    ];

    pub fn from_index(idx: usize) -> Option<Self> {
        Self::ALL.get(idx).copied()
    }

    pub fn spec(self) -> &'static LandmarkSpec {
        &LANDMARKS[self as usize]
    }

    /// Unique `snake_case` filename stem for this landmark's baked static scene and mesh bundle.
    pub fn slug(self) -> &'static str {
        match self {
            Self::FireLookout => "fire_lookout",
            Self::PineRidgeCampground => "pine_ridge_campground",
            Self::WildernessLodge => "wilderness_lodge",
            Self::HistoricCaveMine => "historic_cave_mine",
            Self::ScenicFallsViewpoint => "scenic_falls_viewpoint",
            Self::RedBarnWindmill => "red_barn_windmill",
            Self::AppleOrchardMarket => "apple_orchard_market",
            Self::EquestrianRanch => "equestrian_ranch",
            Self::RiverKayakPicnic => "river_kayak_picnic",
            Self::CoveredBridge => "covered_bridge",
            Self::BotanicalGarden => "botanical_garden",
            Self::HeritageAmphitheater => "heritage_amphitheater",
            Self::GolfCourseClubhouse => "golf_course_clubhouse",
            Self::WaterTower => "water_tower",
            Self::CulDeSacsPools => "cul_de_sacs_pools",
            Self::StripMall => "strip_mall",
            Self::Planetarium => "planetarium",
            Self::CityArtMuseum => "city_art_museum",
            Self::FountainSquare => "fountain_square",
            Self::ClockTowerPlaza => "clock_tower_plaza",
            Self::SeafoodMarket => "seafood_market",
            Self::BoardwalkMarina => "boardwalk_marina",
            Self::Aquarium => "aquarium",
            Self::CoastalLighthouse => "coastal_lighthouse",
            Self::ObservationDome => "observation_dome",
            Self::HistoricFort => "historic_fort",
            Self::CarnivalPier => "carnival_pier",
            Self::TimberMill => "timber_mill",
            Self::CountryFairground => "country_fairground",
            Self::SuburbanSkatePark => "suburban_skate_park",
            Self::FoodTruckPlaza => "food_truck_plaza",
            Self::ArcadeBazaar => "arcade_bazaar",
            Self::MetroSkybridgePlaza => "metro_skybridge_plaza",
        }
    }

    /// Exclusion radius (meters) keeping generic district buildings and roads clear of this hero landmark's true built extent.
    pub fn building_clear_radius_m(self) -> f32 {
        match self {
            Self::CoveredBridge => 0.0,
            Self::ObservationDome => 28.0,
            Self::Planetarium => 24.0,
            Self::CoastalLighthouse => 26.0,
            Self::CityArtMuseum => 24.0,
            Self::FountainSquare => 26.0,
            Self::ClockTowerPlaza => 22.0,
            Self::SeafoodMarket => 22.0,
            Self::BoardwalkMarina => 23.0,
            Self::Aquarium => 22.0,
            Self::HistoricFort => 24.0,
            Self::CarnivalPier => 26.0,
            Self::StripMall => 32.0,
            Self::CulDeSacsPools => 32.0,
            Self::WaterTower => 18.0,
            Self::BotanicalGarden => 20.0,
            Self::HeritageAmphitheater => 28.0,
            Self::GolfCourseClubhouse => 29.0,
            Self::AppleOrchardMarket => 35.0,
            Self::RedBarnWindmill => 24.0,
            Self::EquestrianRanch => 27.0,
            Self::RiverKayakPicnic => 20.0,
            Self::FireLookout => 19.5,
            Self::PineRidgeCampground => 26.5,
            Self::WildernessLodge => 20.0,
            Self::HistoricCaveMine => 22.0,
            Self::ScenicFallsViewpoint => 24.5,
            Self::TimberMill => 22.0,
            Self::CountryFairground => 24.0,
            Self::SuburbanSkatePark => 23.5,
            Self::FoodTruckPlaza => 22.0,
            Self::ArcadeBazaar => 23.5,
            Self::MetroSkybridgePlaza => 24.0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct LandmarkSpec {
    pub id: LandmarkId,
    pub name: &'static str,
    pub short_name: &'static str,
    pub district: District,
    pub x: f32,
    pub z: f32,
    /// Facing yaw in radians; forward = (sin(yaw), 0, cos(yaw)).
    pub yaw: f32,
    pub flatten_radius: f32,
    pub spawn_offset: [f32; 3],
    pub hoard_offset: [f32; 3],
    pub gag_label: &'static str,
    pub quest_title: &'static str,
    pub quest_target: u32,
}

pub const LANDMARKS: [LandmarkSpec; 33] = [
    // ---- FRONTIER (5) ----
    LandmarkSpec {
        id: LandmarkId::FireLookout,
        name: "Fire Lookout",
        short_name: "Lookout",
        district: District::Frontier,
        x: -1290.0,
        z: -560.0,
        yaw: 1.9,
        flatten_radius: 26.0,
        spawn_offset: [0.0, 0.5, 16.0],
        hoard_offset: [-1.5, 11.28, -1.5],
        gag_label: "Trigger flare alarm & launch ramp!",
        quest_title: "Firework Frenzy",
        quest_target: 3,
    },
    LandmarkSpec {
        id: LandmarkId::PineRidgeCampground,
        name: "Pine Ridge Campground & Cabins",
        short_name: "Campground",
        district: District::Frontier,
        x: -880.0,
        z: -540.0,
        yaw: 2.35,
        flatten_radius: 40.0,
        spawn_offset: [0.0, 0.5, 22.0],
        hoard_offset: [-12.0, 0.28, -8.0],
        gag_label: "Explode camp stoves & raid cabins!",
        quest_title: "Cabin Chaos",
        quest_target: 5,
    },
    LandmarkSpec {
        id: LandmarkId::WildernessLodge,
        name: "Wilderness Lodge & Trailhead",
        short_name: "Lodge",
        district: District::Frontier,
        x: -1020.0,
        z: -240.0,
        yaw: 1.57,
        flatten_radius: 36.0,
        spawn_offset: [0.0, 0.5, 20.0],
        hoard_offset: [4.5, 0.28, -4.0],
        gag_label: "Topple trophy antlers & logs!",
        quest_title: "Lodge Wreckage",
        quest_target: 5,
    },
    LandmarkSpec {
        id: LandmarkId::HistoricCaveMine,
        name: "Historic Cave & Mine Tour",
        short_name: "Mine Tour",
        district: District::Frontier,
        x: -1580.0,
        z: 30.0,
        yaw: 1.57,
        flatten_radius: 34.0,
        spawn_offset: [0.0, 0.5, 28.0],
        hoard_offset: [-2.8, 0.28, -13.5],
        gag_label: "Ride the sloped Mine Cart!",
        quest_title: "Crystal Bandit",
        quest_target: 4,
    },
    LandmarkSpec {
        id: LandmarkId::ScenicFallsViewpoint,
        name: "Scenic Falls Viewpoint",
        short_name: "Scenic Falls",
        district: District::Frontier,
        x: -1165.0,
        z: 495.0,
        yaw: 0.2,
        flatten_radius: 32.0,
        spawn_offset: [0.0, 0.5, 16.0],
        hoard_offset: [-12.0, 0.3, -10.5],
        gag_label: "Launch barrels off twin waterfalls!",
        quest_title: "Barrel Plunge",
        quest_target: 4,
    },
    // ---- RURAL (5) ----
    LandmarkSpec {
        id: LandmarkId::RedBarnWindmill,
        name: "Red Barn & Windmill",
        short_name: "Red Barn",
        district: District::Rural,
        x: -640.0,
        z: -5.0,
        yaw: 1.57,
        flatten_radius: 42.0,
        spawn_offset: [0.0, 0.5, 24.0],
        hoard_offset: [-6.0, 5.2, -5.0],
        gag_label: "Scatter chickens & raid the hayloft!",
        quest_title: "Barnyard Mayhem",
        quest_target: 6,
    },
    LandmarkSpec {
        id: LandmarkId::AppleOrchardMarket,
        name: "Apple Orchard & Farm Market",
        short_name: "Orchard",
        district: District::Rural,
        x: -365.0,
        z: -135.0,
        yaw: 0.9,
        flatten_radius: 44.0,
        spawn_offset: [10.0, 0.5, 22.0],
        hoard_offset: [-9.0, 0.28, -7.2],
        gag_label: "Rollerskate through apple baskets!",
        quest_title: "Apple Bandit",
        quest_target: 8,
    },
    LandmarkSpec {
        id: LandmarkId::EquestrianRanch,
        name: "Equestrian Center & Ranch",
        short_name: "Ranch",
        district: District::Rural,
        x: -630.0,
        z: 470.0,
        yaw: 1.2,
        flatten_radius: 42.0,
        spawn_offset: [0.0, 0.5, 24.0],
        hoard_offset: [-8.0, 0.28, -8.5],
        gag_label: "Smash hurdle jumps & hay pyramids!",
        quest_title: "Ranch Rampage",
        quest_target: 5,
    },
    LandmarkSpec {
        id: LandmarkId::RiverKayakPicnic,
        name: "River Kayak & Picnic Site",
        short_name: "Kayak Site",
        district: District::Rural,
        x: -317.0,
        z: 690.0,
        yaw: 1.57,
        flatten_radius: 34.0,
        spawn_offset: [-14.0, 0.5, 10.0],
        hoard_offset: [-10.0, 0.28, -5.2],
        gag_label: "Hijack a buoyant river kayak!",
        quest_title: "Rapid Escape",
        quest_target: 4,
    },
    LandmarkSpec {
        id: LandmarkId::CoveredBridge,
        name: "Covered Bridge",
        short_name: "Bridge",
        district: District::Rural,
        x: -425.0,
        z: 225.0,
        yaw: std::f32::consts::FRAC_PI_2,
        flatten_radius: 26.0,
        spawn_offset: [-26.0, 2.2, 4.0],
        hoard_offset: [0.0, 6.2, 2.2],
        gag_label: "Ambush travelers from bridge rafters!",
        quest_title: "Bridge Gremlin",
        quest_target: 4,
    },
    // ---- RURBAN (3) ----
    LandmarkSpec {
        id: LandmarkId::BotanicalGarden,
        name: "Botanical Garden & Conservatory",
        short_name: "Conservatory",
        district: District::Rurban,
        x: -115.0,
        z: -620.0,
        yaw: 0.0,
        flatten_radius: 38.0,
        spawn_offset: [0.0, 0.5, 24.0],
        hoard_offset: [6.0, 0.3, -7.0],
        gag_label: "Shatter planters & blast sprinklers!",
        quest_title: "Greenhouse Havoc",
        quest_target: 6,
    },
    LandmarkSpec {
        id: LandmarkId::HeritageAmphitheater,
        name: "Heritage Park & Amphitheater",
        short_name: "Amphitheater",
        district: District::Rurban,
        x: -185.0,
        z: -145.0,
        yaw: 1.57,
        flatten_radius: 40.0,
        spawn_offset: [0.0, 0.5, 22.0],
        hoard_offset: [0.0, 0.28, -10.5],
        gag_label: "Blast the mega-amp sonic shockwave!",
        quest_title: "Concert Crasher",
        quest_target: 5,
    },
    LandmarkSpec {
        id: LandmarkId::GolfCourseClubhouse,
        name: "Community Golf Course & Clubhouse",
        short_name: "Golf Club",
        district: District::Rurban,
        x: -145.0,
        z: 335.0,
        yaw: 1.2,
        flatten_radius: 46.0,
        spawn_offset: [0.0, 0.5, 22.0],
        hoard_offset: [-8.0, 0.3, -9.0],
        gag_label: "Race the Golf Cart through ball pyramids!",
        quest_title: "Cart Chaos",
        quest_target: 6,
    },
    // ---- SUBURBAN (3) ----
    LandmarkSpec {
        id: LandmarkId::WaterTower,
        name: "Water Tower",
        short_name: "Water Tower",
        district: District::Suburban,
        x: 135.0,
        z: -335.0,
        yaw: 0.0,
        flatten_radius: 30.0,
        spawn_offset: [0.0, 0.5, 18.0],
        hoard_offset: [10.0, 0.28, -5.0],
        gag_label: "Trigger the roof-high pressure geyser!",
        quest_title: "Geyser Rider",
        quest_target: 3,
    },
    LandmarkSpec {
        id: LandmarkId::CulDeSacsPools,
        name: "Cul-de-Sacs & Pools",
        short_name: "Cul-de-Sacs",
        district: District::Suburban,
        x: 225.0,
        z: 20.0,
        yaw: 0.0,
        flatten_radius: 48.0,
        spawn_offset: [0.0, 0.5, 14.0],
        hoard_offset: [-19.0, 0.28, -14.0],
        gag_label: "Crash backyard BBQs, pools & trampolines!",
        quest_title: "Pool Party Crasher",
        quest_target: 7,
    },
    LandmarkSpec {
        id: LandmarkId::StripMall,
        name: "Strip Mall",
        short_name: "Strip Mall",
        district: District::Suburban,
        x: 225.0,
        z: 565.0,
        yaw: 0.0,
        flatten_radius: 46.0,
        spawn_offset: [0.0, 0.5, 22.0],
        hoard_offset: [15.5, 0.3, -10.0],
        gag_label: "Bowling with shopping carts & cakes!",
        quest_title: "Aisle Five Cleanup",
        quest_target: 8,
    },
    // ---- URBAN (7) ----
    LandmarkSpec {
        id: LandmarkId::Planetarium,
        name: "Planetarium & Science Center",
        short_name: "Planetarium",
        district: District::Urban,
        // Snapped to Urban 41.5 deg, 70 m grid block (7, -8) center and facing +u (yaw = -URBAN_GRID_ANGLE_RAD + FRAC_PI_2).
        x: 741.423,
        z: -39.680,
        yaw: 0.846485,
        flatten_radius: 26.0,
        spawn_offset: [0.0, 0.5, 22.0],
        hoard_offset: [-5.8, 0.28, -5.8],
        gag_label: "Bowl swinging planets & grab Space Helmet!",
        quest_title: "Orbital Outlaw",
        quest_target: 5,
    },
    LandmarkSpec {
        id: LandmarkId::CityArtMuseum,
        name: "City Art Museum",
        short_name: "Art Museum",
        district: District::Urban,
        x: 808.0,
        z: 332.0,
        yaw: 2.620,
        flatten_radius: 34.0,
        spawn_offset: [-2.0, 0.5, 18.0],
        hoard_offset: [-9.0, 4.7, -8.0],
        gag_label: "Topple marble busts with the Golden Ladle!",
        quest_title: "Art Critic",
        quest_target: 6,
    },
    LandmarkSpec {
        id: LandmarkId::FountainSquare,
        name: "Fountain Square",
        short_name: "Fountain",
        district: District::Urban,
        x: 835.0,
        z: 285.0,
        yaw: 2.620,
        flatten_radius: 30.0,
        spawn_offset: [-14.0, 0.5, 0.0],
        hoard_offset: [0.0, 0.3, -13.0],
        gag_label: "Ride the plaza fountain geyser!",
        quest_title: "Splash Zone",
        quest_target: 4,
    },
    LandmarkSpec {
        id: LandmarkId::ClockTowerPlaza,
        name: "Historic Clock Tower Plaza",
        short_name: "Clock Tower",
        district: District::Urban,
        // Snapped to Urban 41.5 deg, 70 m grid block (13, -4) center and facing +u.
        x: 870.450,
        z: 448.328,
        yaw: 0.846485,
        flatten_radius: 26.0,
        spawn_offset: [0.0, 0.5, 18.0],
        hoard_offset: [0.0, 12.15, -2.4],
        gag_label: "Ring the belfry bell shockwave!",
        quest_title: "Bell Ringer",
        quest_target: 4,
    },
    LandmarkSpec {
        id: LandmarkId::SeafoodMarket,
        name: "Waterfront Promenade & Seafood Market",
        short_name: "Seafood Mkt",
        district: District::Urban,
        x: 795.0,
        z: 615.0,
        yaw: 0.4,
        flatten_radius: 32.0,
        spawn_offset: [0.0, 0.5, 18.0],
        hoard_offset: [-6.5, 0.55, -5.5],
        gag_label: "Tip seafood crates for a fish avalanche!",
        quest_title: "Fish Avalanche",
        quest_target: 7,
    },
    LandmarkSpec {
        id: LandmarkId::BoardwalkMarina,
        name: "Boardwalk Marina",
        short_name: "Marina",
        district: District::Urban,
        x: 1005.0,
        z: 420.0,
        yaw: 0.8,
        flatten_radius: 32.0,
        spawn_offset: [-12.0, 0.5, 10.0],
        hoard_offset: [-8.0, 0.65, -5.0],
        gag_label: "Raid the harbor office & springboard!",
        quest_title: "Dockside Menace",
        quest_target: 5,
    },
    LandmarkSpec {
        id: LandmarkId::Aquarium,
        name: "Aquarium & Marine Center",
        short_name: "Aquarium",
        district: District::Urban,
        x: 1010.0,
        z: 95.0,
        yaw: -1.57,
        flatten_radius: 30.0,
        spawn_offset: [-16.0, 0.5, 8.0],
        hoard_offset: [7.2, 0.28, -5.8],
        gag_label: "Burst the showcase tank valve!",
        quest_title: "Tank Breaker",
        quest_target: 6,
    },
    // ---- MEGALOPOLIS (4) ----
    LandmarkSpec {
        id: LandmarkId::CoastalLighthouse,
        name: "Coastal Lighthouse & Maritime Museum",
        short_name: "Lighthouse",
        district: District::Megalopolis,
        x: 1035.0,
        z: -760.0,
        yaw: 2.35,
        flatten_radius: 32.0,
        spawn_offset: [0.0, 0.5, 18.0],
        hoard_offset: [0.0, 22.35, 4.3],
        gag_label: "Sneak up the lantern vent & sink ships!",
        quest_title: "Beacon Bandit",
        quest_target: 4,
    },
    LandmarkSpec {
        id: LandmarkId::ObservationDome,
        name: "Observation Dome",
        short_name: "Obs. Dome",
        district: District::Megalopolis,
        x: 1550.0,
        z: -675.0,
        yaw: -1.9,
        flatten_radius: 40.0,
        spawn_offset: [0.0, 0.5, 24.0],
        hoard_offset: [0.0, 9.2, -13.0],
        gag_label: "Zip through vents & spin the telescope!",
        quest_title: "Dome Intruder",
        quest_target: 5,
    },
    LandmarkSpec {
        id: LandmarkId::HistoricFort,
        name: "Historic Fort & Coastal Overlook",
        short_name: "Star Fort",
        district: District::Megalopolis,
        x: 1735.0,
        z: -10.0,
        yaw: -1.57,
        flatten_radius: 40.0,
        spawn_offset: [-24.0, 0.5, 0.0],
        hoard_offset: [0.0, 0.65, -8.5],
        gag_label: "Fire coastal cannons across the bay!",
        quest_title: "Cannonball Ferret",
        quest_target: 4,
    },
    LandmarkSpec {
        id: LandmarkId::CarnivalPier,
        name: "Carnival Pier",
        short_name: "Carnival",
        district: District::Megalopolis,
        x: 1520.0,
        z: 285.0,
        yaw: 0.0,
        flatten_radius: 38.0,
        spawn_offset: [0.0, 0.5, 24.0],
        hoard_offset: [-12.0, 0.65, 4.0],
        gag_label: "Bounce near the Ferris Wheel & dunk tank!",
        quest_title: "Pier Pressure",
        quest_target: 6,
    },
    // ---- EXPANSION HERO CHAOS ZONES (6) ----
    LandmarkSpec {
        id: LandmarkId::TimberMill,
        name: "Timber Mill & Log Flume",
        short_name: "Timber Mill",
        district: District::Frontier,
        x: -1030.0,
        z: 350.0,
        yaw: 1.2,
        flatten_radius: 34.0,
        spawn_offset: [0.0, 0.5, 20.0],
        hoard_offset: [-8.5, 0.28, -6.5],
        gag_label: "Launch off the Sawmill Log Chute!",
        quest_title: "Timber Terror",
        quest_target: 5,
    },
    LandmarkSpec {
        id: LandmarkId::CountryFairground,
        name: "Country Fairground & Tractor Pull",
        short_name: "Fairground",
        district: District::Rural,
        x: -465.0,
        z: -465.0,
        yaw: 0.4,
        flatten_radius: 38.0,
        spawn_offset: [0.0, 0.5, 22.0],
        hoard_offset: [-10.0, 0.28, -8.5],
        gag_label: "Ring the High-Striker & bounce on hay!",
        quest_title: "Blue Ribbon Bandit",
        quest_target: 6,
    },
    LandmarkSpec {
        id: LandmarkId::SuburbanSkatePark,
        name: "Suburban Skate Park & Splash Pad",
        short_name: "Skate Park",
        district: District::Suburban,
        x: 240.0,
        z: 270.0,
        yaw: 0.0,
        flatten_radius: 32.0,
        spawn_offset: [0.0, 0.5, 20.0],
        hoard_offset: [-11.0, 0.28, -9.5],
        gag_label: "Hit the halfpipe ramps & splash pad!",
        quest_title: "Kickflip Chaos",
        quest_target: 6,
    },
    LandmarkSpec {
        id: LandmarkId::FoodTruckPlaza,
        name: "Peri-Urban Food Truck Park",
        short_name: "Food Trucks",
        district: District::PeriUrban,
        x: 505.0,
        z: -120.0,
        yaw: -1.57,
        flatten_radius: 28.0,
        spawn_offset: [0.0, 0.5, 18.0],
        hoard_offset: [9.5, 0.28, -9.0],
        gag_label: "Pop the soda geyser & raid food trucks!",
        quest_title: "Lunch Rush Havoc",
        quest_target: 7,
    },
    LandmarkSpec {
        id: LandmarkId::ArcadeBazaar,
        name: "Midtown Street Market & Arcade",
        short_name: "Arcade Plaza",
        district: District::Urban,
        // Snapped to Urban 41.5 deg, 70 m grid block (11, -2) center and facing +u.
        x: 672.830,
        z: 460.415,
        yaw: 0.846485,
        flatten_radius: 26.0,
        spawn_offset: [0.0, 0.5, 18.0],
        hoard_offset: [-7.5, 0.28, -7.5],
        gag_label: "Blast the jukebox & pinball bumper!",
        quest_title: "High Score Havoc",
        quest_target: 6,
    },
    LandmarkSpec {
        id: LandmarkId::MetroSkybridgePlaza,
        name: "Metro Skybridge Plaza & Helipad",
        short_name: "Metro Plaza",
        district: District::Megalopolis,
        // Snapped to Megalopolis 31.0 deg, 64 m grid block (16, -15) center and facing -u (yaw = -MEGA_GRID_ANGLE_RAD - FRAC_PI_2).
        x: 1384.835,
        z: -244.710,
        yaw: -2.111848,
        flatten_radius: 26.0,
        spawn_offset: [0.0, 0.5, 20.0],
        hoard_offset: [-8.0, 0.28, -8.5],
        gag_label: "Launch off the helipad updraft!",
        quest_title: "Rush Hour Riot",
        quest_target: 6,
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::map::IslandMap;
    use std::collections::HashSet;

    fn dist_to_open_water(map: &IslandMap, x: f32, z: f32, max_r: f32) -> f32 {
        let mut best = max_r + 1.0;
        let step = 4.0_f32;
        let mut dy = -max_r;
        while dy <= max_r {
            let mut dx = -max_r;
            while dx <= max_r {
                let d_sq = dx * dx + dy * dy;
                if d_sq < best * best && !map.is_land(x + dx, z + dy) {
                    best = d_sq.sqrt();
                }
                dx += step;
            }
            dy += step;
        }
        best
    }

    #[test]
    fn all_landmarks_unique_and_ordered() {
        let mut names = HashSet::new();
        for (i, spec) in LANDMARKS.iter().enumerate() {
            assert_eq!(spec.id as usize, i);
            assert!(names.insert(spec.name), "Duplicate landmark name {}", spec.name);
        }
        assert_eq!(names.len(), LandmarkId::COUNT);
    }

    #[test]
    fn all_landmark_slugs_unique_and_valid_snake_case() {
        let mut slugs = HashSet::new();
        for id in LandmarkId::ALL {
            let slug = id.slug();
            assert!(!slug.is_empty(), "Empty slug for {id:?}");
            assert!(!slug.starts_with('_') && !slug.ends_with('_'), "Leading/trailing underscore in '{slug}'");
            assert!(!slug.contains("__"), "Double underscore in '{slug}'");
            assert!(
                slug.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_'),
                "Invalid snake_case char in '{slug}'"
            );
            assert!(slugs.insert(slug), "Duplicate landmark slug '{slug}'");
        }
        assert_eq!(slugs.len(), LandmarkId::COUNT);
    }

    #[test]
    fn all_landmarks_sit_above_water_and_in_district() {
        let map = IslandMap::new();
        for spec in LANDMARKS.iter() {
            let h = map.height(spec.x, spec.z);
            assert!(
                h > 2.5,
                "Landmark {} ({}, {}) height too low: {h}",
                spec.name,
                spec.x,
                spec.z
            );
            let d = map.district_at(spec.x, spec.z);
            assert_eq!(
                d, spec.district,
                "Landmark {} expected {:?} got {:?} at ({}, {})",
                spec.name, spec.district, d, spec.x, spec.z
            );
        }
    }

    #[test]
    fn river_kayak_picnic_and_spawn_sit_on_river_main() {
        let map = IslandMap::new();
        let kp = LandmarkId::RiverKayakPicnic.spec();
        let (rd, rw, is_main) = map.river_dist(kp.x, kp.z);
        assert!(is_main, "RiverKayakPicnic should sit beside river_main");
        assert!(rd <= 30.0, "RiverKayakPicnic too far from river_main: {rd:.1} m (rw={rw:.1})");

        // Kayak spawn point in river_main channel right beside the picnic bank.
        let kayak_x = -292.0;
        let kayak_z = 690.0;
        let (krd, krw, k_main) = map.river_dist(kayak_x, kayak_z);
        assert!(k_main && krd < krw * 0.5, "Kayak spawn not centered in river_main: {krd:.1} m");
        let water_y = map.river_water_y(kayak_x, kayak_z);
        let bed_y = map.height(kayak_x, kayak_z);
        assert!(
            bed_y < water_y,
            "Kayak spawn bed ({bed_y:.2}) must sit below river water ({water_y:.2})"
        );
    }

    #[test]
    fn coastal_bayfront_landmarks_hug_waterline() {
        let map = IslandMap::new();
        for id in [
            LandmarkId::SeafoodMarket,
            LandmarkId::BoardwalkMarina,
            LandmarkId::Aquarium,
            LandmarkId::CarnivalPier,
        ] {
            let sp = id.spec();
            let dist = dist_to_open_water(&map, sp.x, sp.z, 70.0);
            assert!(
                dist <= 55.0,
                "{:?} ({}, {}) too far from open bay/harbor water: {dist:.1} m",
                id,
                sp.x,
                sp.z
            );
        }
    }

    #[test]
    fn rural_valley_pocket_forms_cohesive_sightline() {
        let orch = LandmarkId::AppleOrchardMarket.spec();
        let barn = LandmarkId::RedBarnWindmill.spec();
        let br = LandmarkId::CoveredBridge.spec();
        for (a, b) in [(orch, barn), (orch, br), (barn, br)] {
            let d = (a.x - b.x).hypot(a.z - b.z);
            assert!(
                (280.0..=450.0).contains(&d),
                "{:?} <-> {:?} distance {d:.1} m outside Rural valley pocket 280..450 m",
                a.id,
                b.id
            );
        }
    }

    #[test]
    fn landmark_pads_clear_024m_floor_margin_on_terrain_mesh() {
        let map = IslandMap::new();
        for spec in LANDMARKS.iter() {
            if spec.id == LandmarkId::CoveredBridge {
                continue;
            }
            let pad_y = map.landmark_pad_heights[spec.id as usize];
            let r = spec.flatten_radius * 0.80;
            let steps = ((r * 2.0) / 2.5).ceil().max(2.0) as usize;
            let mut worst = 0.0_f32;
            for iz in 0..=steps {
                let dz = -r + (iz as f32 / steps as f32) * (r * 2.0);
                for ix in 0..=steps {
                    let dx = -r + (ix as f32 / steps as f32) * (r * 2.0);
                    if dx.hypot(dz) > r {
                        continue;
                    }
                    let h = crate::world::road_mesh::sample_terrain_mesh_y(
                        &map,
                        spec.x + dx,
                        spec.z + dz,
                    );
                    worst = worst.max(h - (pad_y + 0.24));
                }
            }
            assert!(
                worst <= 0.005,
                "landmark {:?} pad terrain exceeds pad+0.24m by +{worst:.3}m (r={r:.1})",
                spec.id
            );
        }
    }
}
