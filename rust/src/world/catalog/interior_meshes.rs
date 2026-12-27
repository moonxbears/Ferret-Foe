//! Pure-Rust multi-surface geometry builders for every atomic interior catalogue asset
//! (`Furniture`, `Appliances`, `Electronics`, `Lighting`, `Decor`, and indoor `FloorPlanter`s).
//!
//! Pure Rust (Godot-free). Every builder outputs a deterministic [`CatalogMeshBatch`] with Godot
//! CW outward winding, calibrated PBR UV tiling, and local origin/bounds matching `catalog::defs`.
//! Zero composite "big items" exist here: every real-world piece (table, chair, lamp, monitor,
//! mirror, speaker, vase/bowl, tray, cabinet, stove, hood, kayak, pot) is its own atomic asset.

use crate::world::catalog::{CatalogAssetId, CatalogMeshBatch};
use crate::world::materials::MaterialKey;

const CYL_SEGS: usize = 10;

/// Build the pure-Rust multi-surface [`CatalogMeshBatch`] for any atomic interior catalogue asset.
///
/// Returns `None` for non-interior assets (buildings, outdoor/foliage/gag/landmark/cave meshes)
/// handled by `outdoor_meshes`, `landmark_cave_meshes`, or `catalog::baker`.
pub fn build_interior_catalog_mesh(id: CatalogAssetId) -> Option<CatalogMeshBatch> {
    use CatalogAssetId::*;
    let batch = match id {
        // -------------------------------------------------------------------
        // Residential & Hospitality Furniture
        // -------------------------------------------------------------------
        BedDoubleCoral => build_bed(true, MaterialKey::BeddingWarm, MaterialKey::VelvetRed, MaterialKey::WainscotWood),
        BedDoubleNavy => build_bed(true, MaterialKey::BeddingBlue, MaterialKey::CreamWall, MaterialKey::WainscotWood),
        BedSingleSage => build_bed(false, MaterialKey::PastelMint, MaterialKey::CreamWall, MaterialKey::WainscotWood),
        BunkBedBlue => build_bunk_bed(MaterialKey::BeddingBlue),
        BunkBedWarm => build_bunk_bed(MaterialKey::BeddingWarm),
        NightstandWood => build_nightstand(MaterialKey::WainscotWood),
        NightstandDark => build_nightstand(MaterialKey::WoodDark),
        DresserWood => build_dresser(MaterialKey::WainscotWood),
        DresserDark => build_dresser(MaterialKey::WoodDark),
        WardrobeWood => build_wardrobe(MaterialKey::WainscotWood),
        WardrobeDark => build_wardrobe(MaterialKey::WoodDark),
        Footlocker => build_footlocker(),
        SofaNavy => build_sofa(MaterialKey::BeddingBlue, MaterialKey::WoodDark, MaterialKey::CreamWall),
        SofaVelvet => build_sofa(MaterialKey::VelvetRed, MaterialKey::WoodDark, MaterialKey::Gold),
        SofaWarm => build_sofa(MaterialKey::BeddingWarm, MaterialKey::WainscotWood, MaterialKey::CreamWall),
        SofaFabric => build_sofa(MaterialKey::FabricUpholstery, MaterialKey::WoodDark, MaterialKey::VelvetRed),
        SofaCabin => build_sofa(MaterialKey::BeddingWarm, MaterialKey::WoodLog, MaterialKey::PastelMint),
        ArmchairFabric => build_armchair(MaterialKey::FabricUpholstery, MaterialKey::WainscotWood, MaterialKey::CreamWall),
        ArmchairWarm => build_armchair(MaterialKey::BeddingWarm, MaterialKey::WoodDark, MaterialKey::CreamWall),
        ArmchairNavy => build_armchair(MaterialKey::BeddingBlue, MaterialKey::WoodDark, MaterialKey::BeddingWarm),
        ArmchairVelvet => build_armchair(MaterialKey::VelvetRed, MaterialKey::WoodDark, MaterialKey::CreamWall),
        CoffeeTableWood => build_coffee_table(MaterialKey::WainscotWood, false),
        CoffeeTableMarble => build_coffee_table(MaterialKey::MarbleTile, true),
        TvStandWood => build_tv_stand(MaterialKey::WainscotWood),
        TvStandDark => build_tv_stand(MaterialKey::WoodDark),
        BookshelfMedium => build_bookshelf(1.50),
        BookshelfWide => build_bookshelf(2.00),
        HearthFireplace => build_hearth_fireplace(),
        DiningTableSmall => build_dining_table(1.26, MaterialKey::WainscotWood),
        DiningTableLarge => build_dining_table(1.78, MaterialKey::WainscotWood),
        DiningChair => build_dining_chair(MaterialKey::WainscotWood),
        KitchenSinkCabinet => build_kitchen_cabinet(0.90, true, false),
        KitchenBaseCabinet => build_kitchen_cabinet(0.70, false, false),
        KitchenWallCabinet => build_kitchen_wall_cabinet(0.90),
        StainlessSinkStation => build_kitchen_cabinet(0.90, true, true),
        StainlessPrepCounter => build_kitchen_cabinet(0.70, false, true),
        Bathtub => build_bathtub(),
        BathroomVanity => build_bathroom_vanity(),
        Toilet => build_toilet(),
        TowelRack => build_towel_rack(),

        // -------------------------------------------------------------------
        // Retail, Cafe, Boutique & Market Furniture
        // -------------------------------------------------------------------
        RetailGondola => build_retail_gondola(2.20),
        RetailEndcap => build_retail_endcap(),
        RetailWallShelf => build_retail_wall_shelf(2.20),
        CheckoutCounterGrocery => build_checkout_counter(2.40, MaterialKey::PastelBlue, true),
        CheckoutCounterWood => build_checkout_counter(2.20, MaterialKey::WainscotWood, false),
        CheckoutCounterMarble => build_checkout_counter(2.20, MaterialKey::MarbleTile, false),
        CheckoutCounterCoral => build_checkout_counter(2.20, MaterialKey::PastelCoral, false),
        CheckoutCounterYellow => build_checkout_counter(2.40, MaterialKey::PastelYellow, false),
        CafeCounter => build_cafe_counter(2.40),
        BistroTableMarble => build_bistro_table(MaterialKey::MarbleTile),
        BistroTableWood => build_bistro_table(MaterialKey::WainscotWood),
        BistroChair => build_bistro_chair(),
        BoutiqueDisplayTable => build_boutique_display_table(),
        GarmentRack => build_garment_rack(1.75),
        StandingMirror => build_standing_mirror(),
        ProduceBin => build_produce_bin(1.90),
        SeafoodIceCounter => build_seafood_ice_counter(3.00),

        // -------------------------------------------------------------------
        // Office, Lobby, Transit, Storage, Industrial & Museum Furniture
        // -------------------------------------------------------------------
        OfficeDeskWainscot => build_office_desk(MaterialKey::WainscotWood),
        OfficeDeskDark => build_office_desk(MaterialKey::WoodDark),
        OfficeChair => build_office_chair(),
        FilingCabinet => build_filing_cabinet(),
        ConferenceTableMedium => build_conference_table(2.00),
        ConferenceTableLarge => build_conference_table(2.60),
        ReceptionDeskStandard => build_reception_desk(2.40, false),
        ReceptionDeskGrand => build_reception_desk(3.60, true),
        ElevatorDoor => build_elevator_door(1.72),
        CommuterBench => build_commuter_bench(2.50),
        TicketKiosk => build_ticket_kiosk(),
        StorageRack => build_storage_rack(1.80),
        GymLocker => build_gym_locker(),
        VanityTable => build_vanity_table(2.20),
        VanityStool => build_vanity_stool(),
        LivestockStall => build_livestock_stall(2.60, 2.40),
        Workbench => build_workbench(2.00),
        SawBench => build_saw_bench(3.20),
        LumberRack => build_lumber_rack(2.80),
        PumpTurbine => build_pump_turbine(),
        KayakRack => build_kayak_rack(2.60),
        PottingBench => build_potting_bench(1.80),
        MuseumDisplayCaseMarble => build_museum_display_case(MaterialKey::MarbleTile),
        MuseumDisplayCaseDark => build_museum_display_case(MaterialKey::MarbleDark),
        MuseumDisplayCaseVelvet => build_museum_display_case(MaterialKey::VelvetRed),
        FirefinderPedestal => build_firefinder_pedestal(),

        // -------------------------------------------------------------------
        // Interior Appliances
        // -------------------------------------------------------------------
        RefrigeratorWhite => build_refrigerator(false),
        RefrigeratorStainless => build_refrigerator(true),
        KitchenStove => build_kitchen_stove(),
        RangeHood => build_range_hood(),
        Microwave => build_microwave(),
        EspressoMachine => build_espresso_machine(),
        PastryDisplayCase => build_pastry_display_case(),
        WaterCooler => build_water_cooler(),
        ChilledCoolerCase => build_chilled_cooler_case(1.75),

        // -------------------------------------------------------------------
        // Interior Electronics
        // -------------------------------------------------------------------
        FlatScreenTv => build_flat_screen_tv(),
        BookshelfSpeaker => build_bookshelf_speaker(),
        ComputerMonitor => build_computer_monitor(),
        KeyboardMouseSet => build_keyboard_mouse_set(),
        PosRegister => build_pos_register(),
        ElevatorCallPanel => build_elevator_call_panel(),
        ControlConsole => build_control_console(2.20),
        ArcadeCabinetCoral => build_arcade_cabinet(MaterialKey::PastelCoral),
        ArcadeCabinetBlue => build_arcade_cabinet(MaterialKey::PastelBlue),
        ArcadeCabinetYellow => build_arcade_cabinet(MaterialKey::PastelYellow),

        // -------------------------------------------------------------------
        // Interior Lighting
        // -------------------------------------------------------------------
        TableLamp => build_table_lamp(),
        DeskLamp => build_desk_lamp(),
        FloorLamp => build_floor_lamp(),
        VanityLightBar => build_vanity_light_bar(),
        WallSconceBrass => build_wall_sconce(MaterialKey::BrassTrim),
        WallSconceIron => build_wall_sconce(MaterialKey::SteelDark),
        CeilingPendantBrass => build_ceiling_pendant(MaterialKey::BrassTrim),
        CeilingPendantIron => build_ceiling_pendant(MaterialKey::SteelDark),
        CeilingLantern => build_ceiling_lantern(),
        CeilingTrofferSteel => build_ceiling_troffer(MaterialKey::Steel),
        CeilingTrofferBrass => build_ceiling_troffer(MaterialKey::BrassTrim),
        CeilingRecessedSteel => build_ceiling_recessed(MaterialKey::SteelDark),
        CeilingRecessedBrass => build_ceiling_recessed(MaterialKey::BrassTrim),

        // -------------------------------------------------------------------
        // Interior Decor
        // -------------------------------------------------------------------
        AreaRug => build_area_rug(),
        WelcomeMatRug => build_welcome_mat(MaterialKey::RugPattern, MaterialKey::WainscotWood),
        WelcomeMatOffice => build_welcome_mat(MaterialKey::CarpetOffice, MaterialKey::SteelDark),
        WelcomeMatVelvet => build_welcome_mat(MaterialKey::VelvetRed, MaterialKey::BrassTrim),
        WallArtLandscape01 => build_wall_art_landscape(0),
        WallArtLandscape02 => build_wall_art_landscape(1),
        WallArtLandscape03 => build_wall_art_landscape(2),
        WallArtLandscape04 => build_wall_art_landscape(3),
        WallArtPortrait01 => build_wall_art_portrait(0),
        WallArtPortrait02 => build_wall_art_portrait(1),
        WallArtPortrait03 => build_wall_art_portrait(2),
        WallArtPortrait04 => build_wall_art_portrait(3),
        WallMirror => build_wall_mirror(),
        HollywoodMirror => build_hollywood_mirror(2.04),
        WindowCurtainsBlue => build_window_curtains(MaterialKey::PastelBlue),
        WindowCurtainsWarm => build_window_curtains(MaterialKey::BeddingWarm),
        WindowCurtainsFabric => build_window_curtains(MaterialKey::FabricUpholstery),
        WallMenuBoard => build_wall_menu_board(1.80, false),
        WallMenuBoardLit => build_wall_menu_board(1.80, true),
        PresentationBoard => build_presentation_board(2.00),
        BookStack => build_book_stack(),
        ServingTray => build_serving_tray(),
        CenterpieceBowl => build_centerpiece_bowl(),
        TableMenuTent => build_table_menu_tent(),
        FoldedApparelStackRed => build_folded_apparel_stack(MaterialKey::VelvetRed, MaterialKey::CreamWall),
        FoldedApparelStackBlue => build_folded_apparel_stack(MaterialKey::PastelBlue, MaterialKey::BeddingWarm),
        FoldedApparelStackMint => build_folded_apparel_stack(MaterialKey::PastelMint, MaterialKey::PastelYellow),
        StorageBoxCardboard => build_storage_box_cardboard(),
        StorageCrateWood => build_storage_crate_wood(),
        StorageDrumSteel => build_storage_drum_steel(),
        HayManger => build_hay_manger(),
        WaterBucket => build_water_bucket(),
        BenchVise => build_bench_vise(),
        ToolboxRed => build_toolbox_red(),
        StoredKayakYellow => build_stored_kayak(MaterialKey::PastelYellow),
        StoredKayakCoral => build_stored_kayak(MaterialKey::PastelCoral),
        TerracottaPotPlant => build_terracotta_pot_plant(),
        WateringCan => build_watering_can(),

        // -------------------------------------------------------------------
        // Indoor Planters
        // -------------------------------------------------------------------
        FloorPlanterTerracotta => build_floor_planter(MaterialKey::BeddingWarm),
        FloorPlanterMarble => build_floor_planter(MaterialKey::MarbleTile),
        FloorPlanterWood => build_floor_planter(MaterialKey::WoodDark),

        _ => return None,
    };
    Some(batch)
}

// ===========================================================================
// Residential & Hospitality Builders
// ===========================================================================

fn build_bed(
    double: bool,
    bedding: MaterialKey,
    throw_mat: MaterialKey,
    wood: MaterialKey,
) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    let w = if double { 1.68 } else { 1.06 };
    let d = 2.02;

    b.push_box_from_y(MaterialKey::PorcelainWhite, 0.0, 0.26, 0.03, w - 0.08, 0.22, d - 0.16, 0.0);
    b.push_box_from_y(wood, 0.0, 0.0, -d * 0.5 + 0.06, w + 0.06, 1.12, 0.11, 0.0);
    b.push_box_from_y(wood, 0.0, 0.10, 0.02, w, 0.17, d - 0.06, 0.0);
    b.push_four_legs(w * 0.47, d * 0.47, 0.0, 0.12, 0.09, MaterialKey::WoodDark);
    b.push_box_from_y(wood, 0.0, 0.08, d * 0.5 - 0.04, w + 0.04, 0.44, 0.07, 0.0);
    b.push_box_from_y(MaterialKey::WoodDark, 0.0, 0.52, d * 0.5 - 0.04, w + 0.08, 0.05, 0.09, 0.0);
    b.push_box_from_y(MaterialKey::WoodDark, 0.0, 1.10, -d * 0.5 + 0.06, w + 0.12, 0.06, 0.14, 0.0);

    let slat_count: i32 = if double { 5 } else { 3 };
    for i in 0..slat_count {
        let fx = (i as f32 + 0.5) / slat_count as f32 - 0.5;
        b.push_box_from_y(
            MaterialKey::WoodDark,
            fx * (w - 0.24),
            0.56,
            -d * 0.5 + 0.12,
            0.16,
            0.46,
            0.02,
            0.0,
        );
    }
    for sx in [-(w * 0.5 + 0.01), w * 0.5 + 0.01] {
        b.push_cyl_from_y(MaterialKey::BrassTrim, sx, 1.16, -d * 0.5 + 0.06, 0.08, 0.07, CYL_SEGS);
    }

    b.push_box_from_y(bedding, 0.0, 0.46, 0.18, w - 0.02, 0.10, d * 0.68, 0.0);
    b.push_box_from_y(throw_mat, 0.0, 0.55, 0.62, w + 0.02, 0.07, 0.46, 0.0);
    if double {
        for sx in [-0.38_f32, 0.38] {
            b.push_box_from_y(MaterialKey::DrywallWhite, sx, 0.49, -0.66, 0.58, 0.14, 0.36, 0.0);
            b.push_box_from_y(throw_mat, sx * 0.85, 0.53, -0.44, 0.34, 0.12, 0.22, sx.signum() * 0.12);
        }
    } else {
        b.push_box_from_y(MaterialKey::DrywallWhite, 0.0, 0.49, -0.66, 0.66, 0.14, 0.36, 0.0);
        b.push_box_from_y(throw_mat, 0.0, 0.53, -0.42, 0.38, 0.11, 0.20, 0.0);
    }
    b
}

fn build_bunk_bed(bedding: MaterialKey) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    let w = 1.06;
    let d = 1.98;
    b.push_box_from_y(MaterialKey::WainscotWood, 0.0, 0.18, 0.0, w, 0.34, d, 0.0);
    b.push_box_from_y(MaterialKey::WainscotWood, 0.0, 1.18, 0.0, w, 0.34, d, 0.0);
    b.push_four_legs(0.49, 0.95, 0.0, 1.92, 0.085, MaterialKey::WoodDark);
    b.push_box_from_y(MaterialKey::WoodDark, 0.0, 1.52, -0.10, 0.05, 0.26, d - 0.32, 0.0);
    b.push_box_from_y(MaterialKey::WoodDark, 0.50, 1.52, 0.0, 0.05, 0.24, d - 0.16, 0.0);
    for lz in [0.42_f32, 0.82] {
        b.push_box_from_y(MaterialKey::WoodDark, 0.52, 0.0, lz, 0.04, 1.72, 0.05, 0.0);
    }
    for ry in [0.34_f32, 0.66, 0.98, 1.30, 1.60] {
        b.push_box_from_y(MaterialKey::WainscotWood, 0.52, ry, 0.62, 0.04, 0.04, 0.40, 0.0);
    }
    for y_base in [0.24_f32, 1.24] {
        b.push_box_from_y(MaterialKey::PorcelainWhite, 0.0, y_base, 0.0, w - 0.10, 0.22, d - 0.12, 0.0);
        b.push_box_from_y(bedding, 0.0, y_base + 0.18, 0.16, w - 0.06, 0.09, d * 0.68, 0.0);
        b.push_box_from_y(MaterialKey::DrywallWhite, 0.0, y_base + 0.24, -0.70, 0.60, 0.11, 0.32, 0.0);
    }
    b
}

fn build_nightstand(wood: MaterialKey) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(wood, 0.0, 0.06, 0.0, 0.54, 0.50, 0.46, 0.0);
    b.push_four_legs(0.22, 0.18, 0.0, 0.08, 0.05, MaterialKey::WoodDark);
    b.push_box_from_y(MaterialKey::WoodDark, 0.0, 0.56, 0.0, 0.58, 0.04, 0.50, 0.0);
    for dy in [0.11_f32, 0.34] {
        b.push_box_from_y(wood, 0.0, dy, 0.235, 0.46, 0.18, 0.02, 0.0);
        b.push_box_from_y(MaterialKey::BrassTrim, 0.0, dy + 0.075, 0.252, 0.14, 0.028, 0.024, 0.0);
    }
    b
}

fn build_dresser(wood: MaterialKey) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(wood, 0.0, 0.08, 0.0, 1.34, 0.84, 0.50, 0.0);
    b.push_box_from_y(MaterialKey::WoodDark, 0.0, 0.0, -0.02, 1.26, 0.08, 0.44, 0.0);
    b.push_box_from_y(MaterialKey::WoodDark, 0.0, 0.92, 0.0, 1.40, 0.05, 0.55, 0.0);
    for row_y in [0.13_f32, 0.40, 0.67] {
        for col_x in [-0.32_f32, 0.32] {
            b.push_box_from_y(wood, col_x, row_y, 0.255, 0.58, 0.22, 0.02, 0.0);
            b.push_cyl_from_y(MaterialKey::BrassTrim, col_x, row_y + 0.10, 0.275, 0.045, 0.03, 8);
        }
    }
    b
}

fn build_wardrobe(wood: MaterialKey) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(wood, 0.0, 0.08, 0.0, 1.12, 1.94, 0.56, 0.0);
    b.push_box_from_y(MaterialKey::WoodDark, 0.0, 0.0, -0.02, 1.04, 0.08, 0.50, 0.0);
    b.push_box_from_y(MaterialKey::WoodDark, 0.0, 2.02, 0.01, 1.20, 0.07, 0.62, 0.0);
    for sx in [-0.27_f32, 0.27] {
        b.push_box_from_y(wood, sx, 0.14, 0.285, 0.50, 1.82, 0.02, 0.0);
        b.push_box_from_y(MaterialKey::WoodDark, sx, 0.26, 0.298, 0.36, 0.68, 0.015, 0.0);
        b.push_box_from_y(MaterialKey::WoodDark, sx, 1.08, 0.298, 0.36, 0.74, 0.015, 0.0);
    }
    b.push_box_from_y(MaterialKey::WoodDark, 0.0, 0.14, 0.295, 0.022, 1.82, 0.022, 0.0);
    for hx in [-0.06_f32, 0.06] {
        b.push_box_from_y(MaterialKey::BrassTrim, hx, 0.92, 0.312, 0.026, 0.24, 0.032, 0.0);
    }
    b
}

fn build_footlocker() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(MaterialKey::WoodDark, 0.0, 0.0, 0.0, 0.92, 0.44, 0.48, 0.0);
    b.push_box_from_y(MaterialKey::WainscotWood, 0.0, 0.36, 0.0, 0.94, 0.08, 0.50, 0.0);
    for sx in [-0.36_f32, 0.36] {
        b.push_box_from_y(MaterialKey::BrassTrim, sx, 0.02, 0.0, 0.05, 0.43, 0.505, 0.0);
    }
    b.push_box_from_y(MaterialKey::BrassTrim, 0.0, 0.30, 0.255, 0.14, 0.10, 0.03, 0.0);
    b
}

fn build_sofa(fabric: MaterialKey, wood: MaterialKey, accent_pillow: MaterialKey) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(wood, 0.0, 0.08, 0.02, 2.06, 0.20, 0.84, 0.0);
    b.push_box_from_y(fabric, 0.0, 0.28, -0.34, 2.06, 0.56, 0.16, 0.0);
    b.push_four_legs(0.92, 0.34, 0.0, 0.10, 0.07, wood);
    for sx in [-0.93_f32, 0.93] {
        b.push_box_from_y(fabric, sx, 0.26, 0.04, 0.20, 0.36, 0.80, 0.0);
        b.push_box_from_y(fabric, sx, 0.61, 0.04, 0.22, 0.06, 0.82, 0.0);
    }
    for sx in [-0.55_f32, 0.0, 0.55] {
        b.push_box_from_y(fabric, sx, 0.28, 0.08, 0.51, 0.18, 0.66, 0.0);
        b.push_box_from_y(fabric, sx, 0.46, -0.20, 0.51, 0.42, 0.16, 0.0);
    }
    b.push_box_from_y(accent_pillow, -0.68, 0.46, -0.05, 0.34, 0.32, 0.13, 0.34);
    b.push_box_from_y(accent_pillow, 0.68, 0.46, -0.05, 0.34, 0.32, 0.13, -0.34);
    b
}

fn build_armchair(fabric: MaterialKey, wood: MaterialKey, accent_pillow: MaterialKey) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(wood, 0.0, 0.08, 0.02, 0.92, 0.20, 0.82, 0.0);
    b.push_box_from_y(fabric, 0.0, 0.28, -0.33, 0.92, 0.54, 0.15, 0.0);
    b.push_four_legs(0.38, 0.33, 0.0, 0.10, 0.065, wood);
    for sx in [-0.38_f32, 0.38] {
        b.push_box_from_y(fabric, sx, 0.26, 0.04, 0.16, 0.34, 0.78, 0.0);
    }
    b.push_box_from_y(fabric, 0.0, 0.28, 0.08, 0.58, 0.18, 0.64, 0.0);
    b.push_box_from_y(fabric, 0.0, 0.46, -0.19, 0.58, 0.40, 0.16, 0.0);
    b.push_box_from_y(accent_pillow, 0.14, 0.46, -0.05, 0.28, 0.26, 0.11, -0.26);
    b
}

fn build_coffee_table(wood: MaterialKey, luxury_marble: bool) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    let top_mat = if luxury_marble { MaterialKey::MarbleTile } else { wood };
    let leg_mat = if luxury_marble { MaterialKey::BrassTrim } else { MaterialKey::WoodDark };
    let shelf_mat = if luxury_marble { MaterialKey::WoodDark } else { wood };
    b.push_box_from_y(top_mat, 0.0, 0.40, 0.0, 1.26, 0.06, 0.68, 0.0);
    b.push_box_from_y(leg_mat, 0.0, 0.36, 0.0, 1.16, 0.04, 0.58, 0.0);
    b.push_four_legs(0.54, 0.26, 0.0, 0.40, 0.065, leg_mat);
    b.push_box_from_y(shelf_mat, 0.0, 0.14, 0.0, 1.12, 0.035, 0.54, 0.0);
    b
}

fn build_tv_stand(wood: MaterialKey) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(wood, 0.0, 0.06, 0.0, 1.56, 0.48, 0.46, 0.0);
    b.push_four_legs(0.70, 0.18, 0.0, 0.08, 0.06, MaterialKey::WoodDark);
    b.push_box_from_y(MaterialKey::WoodDark, 0.0, 0.54, 0.0, 1.60, 0.04, 0.48, 0.0);
    for sx in [-0.50_f32, 0.50] {
        b.push_box_from_y(wood, sx, 0.12, 0.235, 0.44, 0.36, 0.02, 0.0);
        b.push_box_from_y(MaterialKey::BrassTrim, sx, 0.30, 0.252, 0.14, 0.025, 0.024, 0.0);
    }
    b.push_box_from_y(MaterialKey::SteelDark, 0.0, 0.14, 0.22, 0.46, 0.32, 0.04, 0.0);
    b.push_box_from_y(MaterialKey::ScreenDark, 0.0, 0.26, 0.242, 0.36, 0.07, 0.02, 0.0);
    b.push_box_from_y(MaterialKey::WarmLampGlow, 0.12, 0.28, 0.255, 0.04, 0.02, 0.01, 0.0);
    b
}

fn build_bookshelf(length_m: f32) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(MaterialKey::WoodDark, 0.0, 0.0, 0.0, length_m, 0.14, 0.42, 0.0);
    b.push_box_from_y(MaterialKey::WainscotWood, 0.0, 0.14, -0.18, length_m, 1.80, 0.06, 0.0);
    for sx in [-(length_m * 0.5 - 0.03), length_m * 0.5 - 0.03] {
        b.push_box_from_y(MaterialKey::WainscotWood, sx, 0.14, 0.0, 0.06, 1.80, 0.42, 0.0);
    }
    b.push_box_from_y(MaterialKey::WoodDark, 0.0, 1.94, 0.01, length_m + 0.06, 0.06, 0.46, 0.0);

    let book_mats = [
        MaterialKey::VelvetRed,
        MaterialKey::BeddingBlue,
        MaterialKey::BeddingWarm,
        MaterialKey::PastelMint,
        MaterialKey::Gold,
        MaterialKey::CreamWall,
    ];
    let slots = ((length_m - 0.20) / 0.21).floor().clamp(4.0, 9.0) as usize;
    let step_x = (length_m - 0.20) / slots as f32;
    for (row, &y) in [0.16_f32, 0.60, 1.04, 1.48].iter().enumerate() {
        b.push_box_from_y(MaterialKey::WainscotWood, 0.0, y, 0.025, length_m - 0.10, 0.035, 0.35, 0.0);
        b.push_box_from_y(MaterialKey::BrassTrim, 0.0, y + 0.006, 0.205, 0.14, 0.022, 0.012, 0.0);
        for s in 0..slots {
            if (row + s) % 5 == 3 {
                continue;
            }
            let bx = -(length_m - 0.20) * 0.5 + (s as f32 + 0.5) * step_x;
            let bh = 0.24 + ((row * 3 + s * 5) % 4) as f32 * 0.035;
            let bw = (step_x * 0.82).min(0.17);
            let mat = book_mats[(row * 2 + s) % book_mats.len()];
            b.push_box_from_y(mat, bx, y + 0.035, 0.03, bw, bh, 0.24, 0.0);
        }
    }
    b
}

fn build_hearth_fireplace() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(MaterialKey::StoneDark, 0.0, 0.0, 0.08, 2.38, 0.16, 0.88, 0.0);
    b.push_box_from_y(MaterialKey::Stone, 0.0, 0.16, -0.14, 2.24, 1.32, 0.40, 0.0);
    for sx in [-0.86_f32, 0.86] {
        b.push_box_from_y(MaterialKey::Stone, sx, 0.16, 0.21, 0.52, 1.30, 0.30, 0.0);
    }
    b.push_box_from_y(MaterialKey::Stone, 0.0, 1.02, 0.21, 1.20, 0.44, 0.30, 0.0);
    b.push_box_from_y(MaterialKey::Stone, 0.0, 1.56, -0.06, 1.72, 0.68, 0.52, 0.0);
    b.push_box_from_y(MaterialKey::StoneDark, 0.0, 0.16, 0.08, 1.18, 0.86, 0.04, 0.0);
    b.push_box_from_y(MaterialKey::SteelDark, 0.0, 0.16, 0.22, 0.84, 0.05, 0.24, 0.0);
    b.push_box_from_y(MaterialKey::WoodLog, -0.12, 0.21, 0.23, 0.56, 0.11, 0.12, 0.20);
    b.push_box_from_y(MaterialKey::WoodLog, 0.12, 0.24, 0.22, 0.52, 0.10, 0.11, -0.24);
    b.push_box_from_y(MaterialKey::WarmLampGlow, 0.0, 0.20, 0.24, 0.64, 0.09, 0.20, 0.0);
    b.push_cyl_from_y(MaterialKey::WarmLampGlow, 0.0, 0.28, 0.23, 0.28, 0.28, CYL_SEGS);
    b.push_box_from_y(MaterialKey::WainscotWood, 0.0, 1.44, 0.06, 2.38, 0.13, 0.80, 0.0);
    b
}

fn build_dining_table(w: f32, wood: MaterialKey) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    let d = 0.92;
    b.push_box_from_y(wood, 0.0, 0.70, 0.0, w, 0.06, d, 0.0);
    b.push_box_from_y(MaterialKey::WoodDark, 0.0, 0.64, 0.0, w - 0.16, 0.06, d - 0.16, 0.0);
    b.push_four_legs(w * 0.43, d * 0.39, 0.0, 0.70, 0.075, MaterialKey::WoodDark);
    b.push_box_from_y(MaterialKey::RugPattern, 0.0, 0.76, 0.0, w - 0.12, 0.014, 0.28, 0.0);
    b
}

/// Atomic dining chair facing `+Z` (backrest sits on `-Z` at `z = -0.19`).
fn build_dining_chair(wood: MaterialKey) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(MaterialKey::WoodDark, 0.0, 0.40, 0.0, 0.44, 0.08, 0.44, 0.0);
    b.push_box_from_y(MaterialKey::FabricUpholstery, 0.0, 0.46, 0.0, 0.38, 0.045, 0.38, 0.0);
    b.push_four_legs(0.18, 0.18, 0.0, 0.42, 0.048, MaterialKey::WoodDark);
    let back_z = -0.19;
    for lx in [-0.19_f32, 0.19] {
        b.push_box_from_y(wood, lx, 0.46, back_z, 0.05, 0.46, 0.05, 0.0);
    }
    b.push_box_from_y(wood, 0.0, 0.86, back_z, 0.44, 0.07, 0.055, 0.0);
    for slat_x in [-0.09_f32, 0.0, 0.09] {
        b.push_box_from_y(wood, slat_x, 0.50, back_z, 0.04, 0.36, 0.03, 0.0);
    }
    b
}

fn build_kitchen_cabinet(width_m: f32, has_sink: bool, is_stainless: bool) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    let d = 0.68;
    let base_mat = if is_stainless { MaterialKey::Steel } else { MaterialKey::WainscotWood };
    let top_mat = if is_stainless { MaterialKey::MirrorChrome } else { MaterialKey::CounterGranite };
    let pull_mat = if is_stainless { MaterialKey::MirrorChrome } else { MaterialKey::BrassTrim };

    b.push_box_from_y(base_mat, 0.0, 0.08, 0.0, width_m, 0.82, d, 0.0);
    b.push_box_from_y(MaterialKey::SteelDark, 0.0, 0.0, -0.04, width_m - 0.04, 0.08, d - 0.08, 0.0);
    b.push_box_from_y(top_mat, 0.0, 0.84, 0.01, width_m + 0.04, 0.06, d + 0.05, 0.0);
    b.push_box_from_y(top_mat, 0.0, 0.90, -d * 0.5 + 0.02, width_m + 0.04, 0.10, 0.04, 0.0);

    let doors = if width_m >= 0.85 { 2 } else { 1 };
    let door_w = (width_m - 0.06) / doors as f32;
    for i in 0..doors {
        let dx = -width_m * 0.5 + 0.03 + (i as f32 + 0.5) * door_w;
        b.push_box_from_y(base_mat, dx, 0.12, d * 0.5 + 0.008, door_w - 0.03, 0.68, 0.018, 0.0);
        b.push_box_from_y(pull_mat, dx + door_w * 0.28, 0.54, d * 0.5 + 0.025, 0.022, 0.16, 0.024, 0.0);
    }

    if has_sink {
        b.push_box_from_y(MaterialKey::PorcelainWhite, 0.0, 0.895, 0.02, 0.60, 0.03, 0.46, 0.0);
        b.push_box_from_y(MaterialKey::SteelDark, 0.0, 0.912, 0.02, 0.50, 0.016, 0.36, 0.0);
        b.push_cyl_from_y(MaterialKey::MirrorChrome, 0.0, 0.90, -0.22, 0.045, 0.26, 8);
        b.push_box_from_y(MaterialKey::MirrorChrome, 0.0, 1.13, -0.15, 0.04, 0.035, 0.16, 0.0);
        b.push_cyl_from_y(MaterialKey::MirrorChrome, 0.0, 1.07, -0.08, 0.035, 0.07, 8);
        for hx in [-0.10_f32, 0.10] {
            b.push_cyl_from_y(MaterialKey::MirrorChrome, hx, 0.90, -0.22, 0.04, 0.06, 8);
        }
    }
    b
}

/// Wall-mounted upper kitchen cabinet (back plane flush at `z = 0.0`, projects to `+0.36 m`).
fn build_kitchen_wall_cabinet(width_m: f32) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    let d = 0.34;
    b.push_box_from_y(MaterialKey::WainscotWood, 0.0, 0.0, d * 0.5, width_m, 0.64, d, 0.0);
    b.push_box_from_y(MaterialKey::WarmLampGlow, 0.0, -0.025, d * 0.5 + 0.04, width_m - 0.08, 0.022, 0.06, 0.0);
    for sx in [-width_m * 0.22, width_m * 0.22] {
        b.push_box_from_y(MaterialKey::BrassTrim, sx, 0.08, d + 0.018, 0.02, 0.14, 0.022, 0.0);
    }
    b
}

fn build_bathtub() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(MaterialKey::PorcelainWhite, 0.0, 0.0, 0.0, 1.62, 0.56, 0.76, 0.0);
    b.push_box_from_y(MaterialKey::PorcelainWhite, 0.0, 0.54, 0.0, 1.64, 0.04, 0.78, 0.0);
    b.push_box_from_y(MaterialKey::GlassCyan, 0.0, 0.57, 0.0, 1.36, 0.02, 0.54, 0.0);
    b.push_box_from_y(MaterialKey::MirrorChrome, -0.68, 0.58, 0.0, 0.14, 0.05, 0.06, 0.0);
    for kz in [-0.12_f32, 0.12] {
        b.push_cyl_from_y(MaterialKey::MirrorChrome, -0.74, 0.58, kz, 0.05, 0.06, 8);
    }
    b.push_cyl_from_y(MaterialKey::MirrorChrome, -0.76, 0.58, 0.0, 0.035, 1.38, 8);
    b.push_box_from_y(MaterialKey::MirrorChrome, -0.66, 1.92, 0.0, 0.22, 0.035, 0.035, 0.0);
    b.push_cyl_from_y(MaterialKey::MirrorChrome, -0.56, 1.86, 0.0, 0.14, 0.06, 8);
    b.push_box_from_y(MaterialKey::GlassCyan, -0.34, 0.58, 0.34, 0.78, 1.28, 0.03, 0.0);
    b.push_box_from_y(MaterialKey::MirrorChrome, -0.74, 0.58, 0.34, 0.04, 1.30, 0.045, 0.0);
    b.push_box_from_y(MaterialKey::MirrorChrome, -0.34, 1.86, 0.34, 0.80, 0.035, 0.045, 0.0);
    b
}

fn build_bathroom_vanity() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(MaterialKey::WainscotWood, 0.0, 0.08, 0.0, 1.06, 0.76, 0.52, 0.0);
    b.push_box_from_y(MaterialKey::WoodDark, 0.0, 0.0, -0.02, 0.98, 0.08, 0.46, 0.0);
    b.push_box_from_y(MaterialKey::MarbleTile, 0.0, 0.82, 0.01, 1.10, 0.06, 0.56, 0.0);
    for sx in [-0.25_f32, 0.25] {
        b.push_box_from_y(MaterialKey::WainscotWood, sx, 0.14, 0.268, 0.44, 0.62, 0.018, 0.0);
        b.push_box_from_y(MaterialKey::BrassTrim, sx * 0.28, 0.52, 0.286, 0.024, 0.14, 0.024, 0.0);
    }
    b.push_cyl_from_y(MaterialKey::PorcelainWhite, 0.0, 0.87, 0.04, 0.42, 0.06, CYL_SEGS);
    b.push_cyl_from_y(MaterialKey::SteelDark, 0.0, 0.92, 0.04, 0.32, 0.018, CYL_SEGS);
    b.push_cyl_from_y(MaterialKey::MirrorChrome, 0.0, 0.88, -0.17, 0.04, 0.18, 8);
    b.push_box_from_y(MaterialKey::MirrorChrome, 0.0, 1.04, -0.11, 0.035, 0.03, 0.13, 0.0);
    b
}

fn build_toilet() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_cyl_from_y(MaterialKey::PorcelainWhite, 0.0, 0.0, 0.08, 0.36, 0.34, CYL_SEGS);
    b.push_box_from_y(MaterialKey::PorcelainWhite, 0.0, 0.36, -0.22, 0.44, 0.48, 0.22, 0.0);
    b.push_cyl_from_y(MaterialKey::PorcelainWhite, 0.0, 0.32, 0.08, 0.43, 0.10, CYL_SEGS);
    b.push_cyl_from_y(MaterialKey::DrywallWhite, 0.0, 0.42, 0.08, 0.41, 0.045, CYL_SEGS);
    b.push_box_from_y(MaterialKey::DrywallWhite, 0.0, 0.84, -0.22, 0.48, 0.04, 0.25, 0.0);
    b.push_box_from_y(MaterialKey::MirrorChrome, -0.24, 0.74, -0.18, 0.07, 0.028, 0.03, 0.0);
    b
}

fn build_towel_rack() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(MaterialKey::BrassTrim, 0.0, 0.0, 0.0, 0.56, 0.06, 0.24, 0.0);
    for sx in [-0.24_f32, 0.24] {
        b.push_cyl_from_y(MaterialKey::MirrorChrome, sx, 0.06, 0.0, 0.032, 1.06, 8);
    }
    b.push_box_from_y(MaterialKey::MirrorChrome, 0.0, 0.64, 0.0, 0.50, 0.028, 0.028, 0.0);
    b.push_box_from_y(MaterialKey::MirrorChrome, 0.0, 1.02, 0.0, 0.50, 0.028, 0.028, 0.0);
    b.push_box_from_y(MaterialKey::PastelBlue, -0.08, 0.36, 0.0, 0.26, 0.32, 0.09, 0.0);
    b.push_box_from_y(MaterialKey::BeddingWarm, 0.08, 0.72, 0.0, 0.28, 0.34, 0.09, 0.0);
    b
}

// ===========================================================================
// Commercial, Retail, Cafe, Boutique & Market Builders
// ===========================================================================

const PRODUCT_MATS: [MaterialKey; 8] = [
    MaterialKey::CupRed,
    MaterialKey::PastelYellow,
    MaterialKey::PastelMint,
    MaterialKey::PastelBlue,
    MaterialKey::BeddingWarm,
    MaterialKey::CardboardBox,
    MaterialKey::Gold,
    MaterialKey::CupWhite,
];

fn build_retail_gondola(length_m: f32) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    let d = 0.86;
    b.push_box_from_y(MaterialKey::SteelDark, 0.0, 0.0, 0.0, length_m, 0.18, d, 0.0);
    b.push_box_from_y(MaterialKey::SteelDark, 0.0, 0.18, 0.0, length_m, 1.74, 0.04, 0.0);
    b.push_box_from_y(MaterialKey::Steel, 0.0, 1.88, 0.0, length_m, 0.05, 0.08, 0.0);

    let cols = ((length_m - 0.12) / 0.32).floor().clamp(3.0, 9.0) as usize;
    let step_x = (length_m - 0.12) / cols as f32;
    for (tier, &y) in [0.18_f32, 0.72, 1.26, 1.78].iter().enumerate() {
        b.push_box_from_y(MaterialKey::Steel, 0.0, y, 0.0, length_m, 0.04, d, 0.0);
        for &side_z in &[-0.22_f32, 0.22] {
            let lip_z = side_z.signum() * (d * 0.5 + 0.012);
            b.push_box_from_y(MaterialKey::PastelYellow, 0.0, y + 0.008, lip_z, length_m, 0.028, 0.014, 0.0);
        }
        if tier < 3 {
            for col in 0..cols {
                let px = -(length_m - 0.12) * 0.5 + (col as f32 + 0.5) * step_x;
                for (si, &sz) in [-0.22_f32, 0.22].iter().enumerate() {
                    let seed_i = tier * 13 + col * 5 + si * 3;
                    let mat = PRODUCT_MATS[seed_i % PRODUCT_MATS.len()];
                    let ph = 0.22 + (seed_i % 4) as f32 * 0.055;
                    let pw = (step_x * 0.76).min(0.24);
                    if seed_i % 3 == 0 {
                        b.push_cyl_from_y(mat, px, y + 0.04, sz, pw * 0.85, ph, 8);
                    } else {
                        b.push_box_from_y(mat, px, y + 0.04, sz, pw, ph, 0.26, 0.0);
                    }
                }
            }
        }
    }
    b
}

/// Atomic retail endcap facing `+Z` (`0.82 m` wide along X, `0.30 m` deep along Z).
fn build_retail_endcap() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    let w = 0.82;
    let d = 0.30;
    b.push_box_from_y(MaterialKey::SteelDark, 0.0, 0.0, 0.0, w, 0.18, d, 0.0);
    b.push_box_from_y(MaterialKey::SteelDark, 0.0, 0.18, -0.13, w, 1.68, 0.035, 0.0);
    for (tier, &y) in [0.18_f32, 0.72, 1.26, 1.78].iter().enumerate() {
        b.push_box_from_y(MaterialKey::Steel, 0.0, y, 0.01, w, 0.04, 0.26, 0.0);
        b.push_box_from_y(MaterialKey::PastelYellow, 0.0, y + 0.008, 0.145, w - 0.02, 0.028, 0.014, 0.0);
        if tier < 3 {
            for (bi, &bx) in [-0.26_f32, 0.0, 0.26].iter().enumerate() {
                let mat = PRODUCT_MATS[(tier * 5 + bi * 2) % PRODUCT_MATS.len()];
                if (tier + bi) % 2 == 0 {
                    b.push_box_from_y(mat, bx, y + 0.04, 0.01, 0.20, 0.28, 0.20, 0.0);
                } else {
                    b.push_cyl_from_y(mat, bx, y + 0.04, 0.01, 0.18, 0.26, 8);
                }
            }
        }
    }
    b
}

fn build_retail_wall_shelf(length_m: f32) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    let d = 0.50;
    b.push_box_from_y(MaterialKey::SteelDark, 0.0, 0.0, 0.0, length_m, 0.18, d, 0.0);
    b.push_box_from_y(MaterialKey::SteelDark, 0.0, 0.18, -d * 0.5 + 0.025, length_m, 1.74, 0.04, 0.0);
    b.push_box_from_y(MaterialKey::Steel, 0.0, 1.88, -d * 0.5 + 0.025, length_m, 0.05, 0.08, 0.0);

    let cols = ((length_m - 0.12) / 0.32).floor().clamp(3.0, 9.0) as usize;
    let step_x = (length_m - 0.12) / cols as f32;
    for (tier, &y) in [0.18_f32, 0.72, 1.26, 1.78].iter().enumerate() {
        b.push_box_from_y(MaterialKey::Steel, 0.0, y, 0.0, length_m, 0.04, d, 0.0);
        b.push_box_from_y(MaterialKey::PastelYellow, 0.0, y + 0.008, d * 0.5 + 0.012, length_m, 0.028, 0.014, 0.0);
        if tier < 3 {
            for col in 0..cols {
                let px = -(length_m - 0.12) * 0.5 + (col as f32 + 0.5) * step_x;
                let seed_i = tier * 13 + col * 5;
                let mat = PRODUCT_MATS[seed_i % PRODUCT_MATS.len()];
                let ph = 0.22 + (seed_i % 4) as f32 * 0.055;
                let pw = (step_x * 0.76).min(0.24);
                if seed_i % 3 == 0 {
                    b.push_cyl_from_y(mat, px, y + 0.04, 0.06, pw * 0.85, ph, 8);
                } else {
                    b.push_box_from_y(mat, px, y + 0.04, 0.06, pw, ph, 0.26, 0.0);
                }
            }
        }
    }
    b
}

fn build_checkout_counter(length_m: f32, accent: MaterialKey, with_conveyor: bool) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(accent, 0.0, 0.0, 0.0, length_m, 0.90, 0.80, 0.0);
    b.push_box_from_y(MaterialKey::CounterGranite, 0.0, 0.88, 0.0, length_m + 0.04, 0.06, 0.84, 0.0);
    b.push_box_from_y(MaterialKey::SteelDark, 0.0, 0.0, 0.02, length_m - 0.04, 0.08, 0.80, 0.0);
    b.push_box_from_y(MaterialKey::BrassTrim, 0.0, 0.72, 0.405, length_m - 0.08, 0.035, 0.02, 0.0);
    if with_conveyor {
        b.push_box_from_y(MaterialKey::ScreenDark, length_m * 0.16, 0.94, 0.04, length_m * 0.54, 0.024, 0.48, 0.0);
        b.push_box_from_y(MaterialKey::MirrorChrome, -length_m * 0.16, 0.94, 0.04, 0.28, 0.026, 0.32, 0.0);
        b.push_box_from_y(MaterialKey::Steel, -length_m * 0.40, 0.94, 0.04, 0.26, 0.09, 0.52, 0.0);
    }
    b
}

fn build_cafe_counter(length_m: f32) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(MaterialKey::WainscotWood, 0.0, 0.0, 0.0, length_m, 0.94, 0.84, 0.0);
    b.push_box_from_y(MaterialKey::CounterGranite, 0.0, 0.92, 0.01, length_m + 0.06, 0.06, 0.90, 0.0);
    b.push_box_from_y(MaterialKey::WoodDark, 0.0, 0.0, 0.02, length_m - 0.04, 0.09, 0.84, 0.0);
    let slats = ((length_m - 0.12) / 0.16).floor().clamp(8.0, 22.0) as usize;
    let step = (length_m - 0.12) / slats as f32;
    for i in 0..slats {
        let sx = -(length_m - 0.12) * 0.5 + (i as f32 + 0.5) * step;
        b.push_box_from_y(MaterialKey::WoodDark, sx, 0.10, 0.425, 0.055, 0.80, 0.025, 0.0);
    }
    b.push_box_from_y(MaterialKey::WarmLampGlow, 0.0, 0.895, 0.435, length_m - 0.10, 0.02, 0.02, 0.0);
    b
}

fn build_bistro_table(top_mat: MaterialKey) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_cyl_from_y(top_mat, 0.0, 0.72, 0.0, 0.94, 0.055, CYL_SEGS);
    b.push_cyl_from_y(MaterialKey::BrassTrim, 0.0, 0.70, 0.0, 0.96, 0.025, CYL_SEGS);
    b.push_cyl_from_y(MaterialKey::SteelDark, 0.0, 0.0, 0.0, 0.52, 0.05, CYL_SEGS);
    b.push_cyl_from_y(MaterialKey::SteelDark, 0.0, 0.05, 0.0, 0.11, 0.67, CYL_SEGS);
    b
}

/// Atomic bistro chair facing `+Z` (backrest on `-Z` at `z = -0.17`).
fn build_bistro_chair() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_cyl_from_y(MaterialKey::WainscotWood, 0.0, 0.42, 0.0, 0.40, 0.06, CYL_SEGS);
    b.push_cyl_from_y(MaterialKey::FabricUpholstery, 0.0, 0.48, 0.0, 0.34, 0.03, CYL_SEGS);
    for lx in [-0.14_f32, 0.14] {
        for lz in [-0.14_f32, 0.14] {
            b.push_cyl_from_y(MaterialKey::SteelDark, lx, 0.0, lz, 0.04, 0.43, 8);
        }
    }
    b.push_box_from_y(MaterialKey::SteelDark, -0.15, 0.46, -0.17, 0.04, 0.42, 0.04, 0.0);
    b.push_box_from_y(MaterialKey::SteelDark, 0.15, 0.46, -0.17, 0.04, 0.42, 0.04, 0.0);
    b.push_box_from_y(MaterialKey::WainscotWood, 0.0, 0.74, -0.17, 0.36, 0.16, 0.05, 0.0);
    b
}

fn build_boutique_display_table() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(MaterialKey::MarbleTile, 0.0, 0.0, 0.0, 1.62, 0.78, 0.92, 0.0);
    b.push_box_from_y(MaterialKey::BrassTrim, 0.0, 0.04, 0.0, 1.66, 0.04, 0.96, 0.0);
    b.push_box_from_y(MaterialKey::BrassTrim, 0.0, 0.76, 0.0, 1.66, 0.035, 0.96, 0.0);
    b.push_box_from_y(MaterialKey::MarbleTile, -0.36, 0.79, -0.06, 0.64, 0.12, 0.54, 0.0);
    b
}

fn build_garment_rack(length_m: f32) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(MaterialKey::MarbleTile, 0.0, 0.0, 0.0, length_m, 0.12, 0.56, 0.0);
    for sx in [-(length_m * 0.45), length_m * 0.45] {
        b.push_cyl_from_y(MaterialKey::MirrorChrome, sx, 0.12, 0.0, 0.04, 1.50, 8);
    }
    b.push_box_from_y(MaterialKey::MirrorChrome, 0.0, 1.60, 0.0, length_m - 0.06, 0.04, 0.04, 0.0);
    let garment_mats = [
        MaterialKey::VelvetRed,
        MaterialKey::PastelBlue,
        MaterialKey::BeddingWarm,
        MaterialKey::PastelYellow,
        MaterialKey::PastelMint,
        MaterialKey::CreamWall,
    ];
    let count = ((length_m - 0.26) / 0.20).floor().clamp(5.0, 9.0) as usize;
    let step = (length_m - 0.26) / count as f32;
    for i in 0..count {
        let gx = -(length_m - 0.26) * 0.5 + (i as f32 + 0.5) * step;
        let gh = 0.74 + (i % 3) as f32 * 0.10;
        let mat = garment_mats[i % garment_mats.len()];
        b.push_box_from_y(mat, gx, 1.54 - gh, 0.0, 0.075, gh, 0.42, 0.0);
        b.push_box_from_y(MaterialKey::BrassTrim, gx, 1.54, 0.0, 0.02, 0.06, 0.30, 0.0);
    }
    b
}

fn build_standing_mirror() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(MaterialKey::WainscotWood, 0.0, 0.0, 0.0, 0.76, 0.10, 0.36, 0.0);
    b.push_framed_panel(0.0, 0.10, 0.0, 0.72, 1.70, 0.05, MaterialKey::BrassTrim, MaterialKey::MirrorChrome);
    b
}

fn build_produce_bin(length_m: f32) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(MaterialKey::WainscotWood, 0.0, 0.0, 0.0, length_m, 0.80, 0.94, 0.0);
    b.push_box_from_y(MaterialKey::WoodDark, 0.0, 0.78, 0.44, length_m + 0.04, 0.12, 0.05, 0.0);
    b.push_box_from_y(MaterialKey::WoodDark, 0.0, 0.78, -0.44, length_m + 0.04, 0.20, 0.05, 0.0);
    b.push_box_from_y(MaterialKey::WoodDark, 0.0, 0.78, 0.0, 0.05, 0.16, 0.88, 0.0);
    let bins = [
        (-length_m * 0.30, MaterialKey::CupRed, 0.18),
        (0.0, MaterialKey::PastelMint, 0.16),
        (length_m * 0.30, MaterialKey::PastelYellow, 0.19),
    ];
    for (bx, mat, bh) in bins {
        b.push_box_from_y(mat, bx, 0.76, 0.02, length_m * 0.28, bh, 0.74, 0.0);
        for ox in [-0.14_f32, 0.14] {
            b.push_cyl_from_y(mat, bx + ox, 0.76 + bh, -0.10, 0.16, 0.10, 8);
            b.push_cyl_from_y(mat, bx - ox * 0.6, 0.76 + bh, 0.14, 0.15, 0.09, 8);
        }
    }
    for sx in [-0.32_f32, 0.32] {
        b.push_box_from_y(MaterialKey::WoodDark, sx, 0.90, -0.40, 0.045, 0.62, 0.045, 0.0);
    }
    b.push_framed_panel(0.0, 1.14, -0.40, 0.86, 0.38, 0.035, MaterialKey::WoodDark, MaterialKey::ChalkboardSlate);
    b
}

fn build_seafood_ice_counter(length_m: f32) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(MaterialKey::CeramicTile, 0.0, 0.0, 0.0, length_m, 0.86, 1.06, 0.0);
    b.push_box_from_y(MaterialKey::MirrorChrome, 0.0, 0.84, 0.0, length_m + 0.04, 0.04, 1.10, 0.0);
    b.push_box_from_y(MaterialKey::PorcelainWhite, 0.0, 0.86, 0.0, length_m - 0.12, 0.14, 0.92, 0.0);
    let fish_mats = [
        MaterialKey::PastelBlue,
        MaterialKey::PastelCoral,
        MaterialKey::Steel,
        MaterialKey::CupRed,
    ];
    let cols = ((length_m - 0.40) / 0.42).floor().clamp(3.0, 7.0) as usize;
    let step = (length_m - 0.40) / cols as f32;
    for i in 0..cols {
        let fx = -(length_m - 0.40) * 0.5 + (i as f32 + 0.5) * step;
        b.push_box_from_y(fish_mats[i % fish_mats.len()], fx, 0.99, 0.06, 0.28, 0.07, 0.14, 0.15);
        b.push_box_from_y(fish_mats[(i + 1) % fish_mats.len()], fx, 0.99, -0.20, 0.24, 0.06, 0.13, -0.12);
    }
    b.push_box_from_y(MaterialKey::GlassCyan, 0.0, 1.00, 0.45, length_m, 0.40, 0.04, 0.0);
    b.push_box_from_y(MaterialKey::GlassCyan, 0.0, 1.39, 0.36, length_m, 0.035, 0.24, 0.0);
    for sx in [-length_m * 0.45, 0.0, length_m * 0.45] {
        b.push_cyl_from_y(MaterialKey::MirrorChrome, sx, 0.88, 0.45, 0.035, 0.52, 8);
    }
    b
}

// ===========================================================================
// Office, Lobby, Transit, Storage, Industrial & Museum Furniture
// ===========================================================================

fn build_office_desk(wood: MaterialKey) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(wood, 0.0, 0.68, 0.0, 1.50, 0.08, 0.78, 0.0);
    b.push_four_legs(0.68, 0.32, 0.0, 0.68, 0.06, MaterialKey::SteelDark);
    b.push_box_from_y(wood, 0.0, 0.24, -0.34, 1.38, 0.44, 0.035, 0.0);
    b.push_box_from_y(wood, -0.46, 0.04, 0.02, 0.40, 0.64, 0.62, 0.0);
    for dy in [0.16_f32, 0.36, 0.54] {
        b.push_box_from_y(MaterialKey::MirrorChrome, -0.46, dy, 0.34, 0.14, 0.024, 0.02, 0.0);
    }
    b
}

/// Atomic ergonomic swivel office chair facing `+Z` (backrest sits on `-Z` at `z = -0.20`).
fn build_office_chair() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_cyl_from_y(MaterialKey::SteelDark, 0.0, 0.0, 0.0, 0.52, 0.05, CYL_SEGS);
    b.push_cyl_from_y(MaterialKey::MirrorChrome, 0.0, 0.05, 0.0, 0.08, 0.37, 8);
    b.push_cyl_from_y(MaterialKey::FabricUpholstery, 0.0, 0.42, 0.0, 0.46, 0.08, CYL_SEGS);
    b.push_box_from_y(MaterialKey::FabricUpholstery, 0.0, 0.50, -0.20, 0.44, 0.46, 0.075, 0.0);
    for ax in [-0.24_f32, 0.24] {
        b.push_box_from_y(MaterialKey::SteelDark, ax, 0.48, 0.0, 0.05, 0.18, 0.34, 0.0);
    }
    b
}

fn build_filing_cabinet() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(MaterialKey::Steel, 0.0, 0.0, 0.0, 0.52, 1.42, 0.62, 0.0);
    for dy in [0.08_f32, 0.41, 0.74, 1.07] {
        b.push_box_from_y(MaterialKey::Steel, 0.0, dy, 0.315, 0.46, 0.29, 0.018, 0.0);
        b.push_box_from_y(MaterialKey::BrassTrim, 0.0, dy + 0.19, 0.332, 0.12, 0.05, 0.014, 0.0);
        b.push_box_from_y(MaterialKey::MirrorChrome, 0.0, dy + 0.10, 0.336, 0.20, 0.028, 0.028, 0.0);
    }
    b
}

fn build_conference_table(length_m: f32) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(MaterialKey::WoodDark, 0.0, 0.70, 0.0, length_m, 0.07, 1.04, 0.0);
    b.push_box_from_y(MaterialKey::MarbleTile, 0.0, 0.77, 0.0, length_m - 0.32, 0.012, 0.40, 0.0);
    b.push_box_from_y(MaterialKey::BrassTrim, 0.0, 0.782, 0.0, length_m - 0.56, 0.010, 0.07, 0.0);
    for px in [-length_m * 0.34, length_m * 0.34] {
        b.push_box_from_y(MaterialKey::SteelDark, px, 0.0, 0.0, 0.22, 0.70, 0.60, 0.0);
        b.push_box_from_y(MaterialKey::BrassTrim, px, 0.0, 0.0, 0.36, 0.04, 0.74, 0.0);
    }
    b
}

fn build_reception_desk(length_m: f32, grand: bool) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    let body = if grand { MaterialKey::MarbleTile } else { MaterialKey::WainscotWood };
    b.push_box_from_y(body, 0.0, 0.0, 0.0, length_m, 0.94, 0.86, 0.0);
    b.push_box_from_y(MaterialKey::SteelDark, 0.0, 0.0, 0.03, length_m - 0.06, 0.08, 0.84, 0.0);
    b.push_box_from_y(MaterialKey::WarmLampGlow, 0.0, 0.085, 0.435, length_m - 0.14, 0.024, 0.02, 0.0);
    b.push_box_from_y(MaterialKey::MarbleTile, 0.0, 0.92, 0.22, length_m + 0.06, 0.22, 0.38, 0.0);
    b.push_box_from_y(MaterialKey::WarmLampGlow, 0.0, 0.90, 0.435, length_m - 0.10, 0.022, 0.02, 0.0);
    for by in [0.36_f32, 0.62] {
        b.push_box_from_y(MaterialKey::BrassTrim, 0.0, by, 0.438, length_m - 0.14, 0.038, 0.02, 0.0);
    }
    b.push_box_from_y(MaterialKey::BrassTrim, 0.0, 0.44, 0.445, 0.44, 0.14, 0.025, 0.0);
    b
}

fn build_elevator_door(width_m: f32) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(MaterialKey::MarbleDark, 0.0, 0.0, 0.0, width_m, 2.75, 0.36, 0.0);
    let door_w = (width_m - 0.30).min(1.42);
    b.push_box_from_y(MaterialKey::SteelDark, 0.0, 0.0, 0.16, door_w + 0.16, 2.42, 0.06, 0.0);
    b.push_box_from_y(MaterialKey::MirrorChrome, -door_w * 0.25, 0.0, 0.185, door_w * 0.49, 2.34, 0.04, 0.0);
    b.push_box_from_y(MaterialKey::MirrorChrome, door_w * 0.25, 0.0, 0.185, door_w * 0.49, 2.34, 0.04, 0.0);
    b.push_box_from_y(MaterialKey::SteelDark, 0.0, 0.0, 0.208, 0.022, 2.34, 0.015, 0.0);
    b.push_box_from_y(MaterialKey::BrassTrim, 0.0, 2.45, 0.18, 0.54, 0.18, 0.045, 0.0);
    b.push_box_from_y(MaterialKey::WarmLampGlow, 0.0, 2.48, 0.202, 0.46, 0.12, 0.02, 0.0);
    b
}

fn build_commuter_bench(length_m: f32) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(MaterialKey::WainscotWood, 0.0, 0.40, 0.0, length_m, 0.10, 0.62, 0.0);
    for sz in [-0.20_f32, 0.0, 0.20] {
        b.push_box_from_y(MaterialKey::WoodDark, 0.0, 0.48, sz, length_m, 0.035, 0.14, 0.0);
    }
    for by in [0.56_f32, 0.72, 0.86] {
        b.push_box_from_y(MaterialKey::WainscotWood, 0.0, by, -0.26, length_m, 0.11, 0.05, 0.0);
    }
    for lx in [-length_m * 0.42, 0.0, length_m * 0.42] {
        b.push_box_from_y(MaterialKey::SteelDark, lx, 0.0, 0.0, 0.08, 0.42, 0.54, 0.0);
        b.push_box_from_y(MaterialKey::SteelDark, lx, 0.46, -0.26, 0.07, 0.48, 0.07, 0.0);
        b.push_box_from_y(MaterialKey::SteelDark, lx, 0.50, 0.02, 0.06, 0.16, 0.54, 0.0);
    }
    b
}

fn build_ticket_kiosk() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(MaterialKey::SteelDark, 0.0, 0.0, 0.0, 0.84, 1.96, 0.58, 0.0);
    b.push_box_from_y(MaterialKey::ScreenDark, 0.0, 1.02, 0.295, 0.60, 0.50, 0.03, 0.0);
    b.push_box_from_y(MaterialKey::LampGlow, 0.0, 1.44, 0.308, 0.52, 0.04, 0.015, 0.0);
    b.push_box_from_y(MaterialKey::MirrorChrome, 0.20, 0.80, 0.30, 0.14, 0.14, 0.05, 0.0);
    b.push_box_from_y(MaterialKey::Steel, -0.14, 0.78, 0.30, 0.28, 0.10, 0.06, 0.0);
    b.push_box_from_y(MaterialKey::WarmLampGlow, 0.0, 1.70, 0.295, 0.76, 0.20, 0.05, 0.0);
    b
}

fn build_storage_rack(length_m: f32) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    let d = 0.68;
    b.push_four_legs(length_m * 0.47, 0.31, 0.0, 2.08, 0.075, MaterialKey::SteelDark);
    for sx in [-length_m * 0.47, length_m * 0.47] {
        b.push_box_from_y(MaterialKey::SteelDark, sx, 0.82, 0.0, 0.05, 0.05, d - 0.04, 0.0);
        b.push_box_from_y(MaterialKey::SteelDark, sx, 1.46, 0.0, 0.05, 0.05, d - 0.04, 0.0);
    }
    for y in [0.18_f32, 0.82, 1.46, 2.00] {
        b.push_box_from_y(MaterialKey::WoodPlank, 0.0, y, 0.0, length_m, 0.05, d, 0.0);
    }
    b
}

fn build_gym_locker() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    let w = 0.52;
    b.push_box_from_y(MaterialKey::PastelBlue, 0.0, 0.0, 0.0, w, 1.94, 0.54, 0.0);
    b.push_box_from_y(MaterialKey::SteelDark, 0.0, 0.0, 0.01, w, 0.08, 0.54, 0.0);
    b.push_box_from_y(MaterialKey::PastelBlue, 0.0, 0.10, 0.275, w - 0.03, 1.78, 0.018, 0.0);
    for vy in [1.62_f32, 1.68, 1.74] {
        b.push_box_from_y(MaterialKey::SteelDark, 0.0, vy, 0.288, w * 0.56, 0.022, 0.014, 0.0);
    }
    b.push_box_from_y(MaterialKey::BrassTrim, 0.0, 1.46, 0.288, 0.10, 0.06, 0.014, 0.0);
    b.push_box_from_y(MaterialKey::MirrorChrome, w * 0.32, 0.98, 0.292, 0.035, 0.16, 0.03, 0.0);
    b
}

fn build_vanity_table(length_m: f32) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(MaterialKey::CreamWall, 0.0, 0.70, 0.0, length_m, 0.10, 0.62, 0.0);
    b.push_four_legs(length_m * 0.44, 0.25, 0.0, 0.70, 0.075, MaterialKey::WainscotWood);
    b.push_box_from_y(MaterialKey::WainscotWood, 0.0, 0.58, 0.0, length_m - 0.14, 0.12, 0.54, 0.0);
    for dx in [-length_m * 0.26, length_m * 0.26] {
        b.push_cyl_from_y(MaterialKey::BrassTrim, dx, 0.63, 0.285, 0.04, 0.025, 8);
    }
    b
}

fn build_vanity_stool() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_cyl_from_y(MaterialKey::VelvetRed, 0.0, 0.36, 0.0, 0.44, 0.12, CYL_SEGS);
    b.push_cyl_from_y(MaterialKey::BrassTrim, 0.0, 0.34, 0.0, 0.46, 0.035, CYL_SEGS);
    for lx in [-0.14_f32, 0.14] {
        for lz in [-0.14_f32, 0.14] {
            b.push_cyl_from_y(MaterialKey::BrassTrim, lx, 0.0, lz, 0.036, 0.36, 8);
        }
    }
    b
}

fn build_livestock_stall(width_m: f32, depth_m: f32) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(MaterialKey::WoodPlank, -width_m * 0.5 + 0.08, 0.0, 0.0, 0.14, 1.32, depth_m, 0.0);
    b.push_box_from_y(MaterialKey::WoodPlank, width_m * 0.5 - 0.08, 0.0, 0.0, 0.14, 1.32, depth_m, 0.0);
    for sx in [-width_m * 0.5 + 0.08, width_m * 0.5 - 0.08] {
        for sz in [-depth_m * 0.5 + 0.08, depth_m * 0.5 - 0.08] {
            b.push_box_from_y(MaterialKey::WoodDark, sx, 0.0, sz, 0.18, 1.76, 0.18, 0.0);
        }
        b.push_box_from_y(MaterialKey::WoodDark, sx, 1.30, 0.0, 0.16, 0.06, depth_m, 0.0);
        b.push_box_from_y(MaterialKey::WoodDark, sx, 1.70, 0.0, 0.16, 0.06, depth_m, 0.0);
        for gz in [-0.75_f32, -0.38, 0.0, 0.38, 0.75] {
            b.push_cyl_from_y(MaterialKey::SteelDark, sx, 1.34, gz, 0.032, 0.36, 8);
        }
    }
    b
}

fn build_workbench(length_m: f32) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(MaterialKey::WoodPlank, 0.0, 0.80, 0.0, length_m, 0.09, 0.74, 0.0);
    b.push_four_legs(length_m * 0.44, 0.30, 0.0, 0.80, 0.08, MaterialKey::SteelDark);
    b.push_box_from_y(MaterialKey::WoodDark, 0.0, 0.20, 0.0, length_m - 0.12, 0.05, 0.62, 0.0);
    b.push_box_from_y(MaterialKey::WoodDark, 0.0, 0.89, -0.34, length_m, 0.80, 0.05, 0.0);
    b.push_box_from_y(MaterialKey::MirrorChrome, 0.18, 1.18, -0.30, 0.06, 0.34, 0.03, 0.0);
    b.push_box_from_y(MaterialKey::BrassTrim, 0.32, 1.22, -0.30, 0.08, 0.28, 0.03, 0.0);
    b.push_box_from_y(MaterialKey::SteelDark, 0.0, 1.66, -0.24, length_m * 0.55, 0.04, 0.16, 0.0);
    b.push_box_from_y(MaterialKey::WarmLampGlow, 0.0, 1.64, -0.24, length_m * 0.48, 0.022, 0.08, 0.0);
    b
}

fn build_saw_bench(length_m: f32) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(MaterialKey::SteelDark, 0.0, 0.0, 0.0, length_m, 0.86, 1.16, 0.0);
    let rollers = 6;
    for i in 0..rollers {
        let rx = -(length_m * 0.42) + (i as f32) * (length_m * 0.84 / (rollers - 1) as f32);
        b.push_box_from_y(MaterialKey::Steel, rx, 0.86, 0.0, 0.08, 0.06, 0.96, 0.0);
    }
    b.push_box_from_y(MaterialKey::WoodPlank, -0.15, 0.92, 0.08, length_m - 0.36, 0.14, 0.44, 0.0);
    b.push_cyl_from_y(MaterialKey::MirrorChrome, 0.18, 0.88, -0.20, 0.62, 0.05, CYL_SEGS);
    b.push_box_from_y(MaterialKey::CupRed, 0.18, 0.96, -0.22, 0.70, 0.32, 0.14, 0.0);
    b
}

fn build_lumber_rack(length_m: f32) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(MaterialKey::SteelDark, 0.0, 0.0, 0.0, length_m, 0.24, 0.68, 0.0);
    for sx in [-length_m * 0.38, length_m * 0.38] {
        b.push_box_from_y(MaterialKey::SteelDark, sx, 0.24, 0.0, 0.12, 1.66, 0.70, 0.0);
    }
    for (idx, &y) in [0.36_f32, 0.92, 1.48].iter().enumerate() {
        let mat = if idx == 0 { MaterialKey::WoodLog } else { MaterialKey::WoodPlank };
        b.push_box_from_y(mat, 0.0, y, 0.0, length_m + 0.08, 0.24, 0.58, 0.0);
    }
    b
}

fn build_pump_turbine() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(MaterialKey::StoneDark, 0.0, 0.0, 0.0, 1.46, 0.34, 0.96, 0.0);
    b.push_cyl_from_y(MaterialKey::Steel, -0.28, 0.34, 0.0, 0.68, 1.20, CYL_SEGS);
    b.push_cyl_from_y(MaterialKey::SteelDark, -0.28, 0.82, 0.0, 0.76, 0.08, CYL_SEGS);
    b.push_cyl_from_y(MaterialKey::SteelDark, 0.38, 0.34, 0.0, 0.44, 0.96, CYL_SEGS);
    b.push_cyl_from_y(MaterialKey::BrassTrim, 0.38, 1.30, 0.0, 0.36, 0.08, CYL_SEGS);
    b.push_box_from_y(MaterialKey::MirrorChrome, 0.05, 1.38, 0.0, 0.76, 0.12, 0.12, 0.0);
    b.push_cyl_from_y(MaterialKey::CupRed, -0.28, 1.12, 0.38, 0.26, 0.06, CYL_SEGS);
    b.push_cyl_from_y(MaterialKey::PorcelainWhite, 0.38, 1.02, 0.26, 0.16, 0.04, CYL_SEGS);
    b
}

fn build_kayak_rack(length_m: f32) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(MaterialKey::WainscotWood, 0.0, 0.0, 0.0, length_m, 0.22, 0.78, 0.0);
    for sx in [-length_m * 0.40, length_m * 0.40] {
        b.push_box_from_y(MaterialKey::WoodDark, sx, 0.22, 0.0, 0.12, 1.46, 0.78, 0.0);
        for ry in [0.48_f32, 1.12] {
            b.push_box_from_y(MaterialKey::WainscotWood, sx, ry, 0.0, 0.14, 0.06, 0.74, 0.0);
        }
    }
    b
}

fn build_potting_bench(length_m: f32) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(MaterialKey::WainscotWood, 0.0, 0.78, 0.0, length_m, 0.08, 0.78, 0.0);
    b.push_four_legs(length_m * 0.44, 0.32, 0.0, 0.78, 0.08, MaterialKey::WoodDark);
    b.push_box_from_y(MaterialKey::WoodPlank, 0.0, 0.22, 0.0, length_m - 0.12, 0.04, 0.64, 0.0);
    b
}

fn build_museum_display_case(plinth_mat: MaterialKey) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(plinth_mat, 0.0, 0.0, 0.0, 1.12, 0.88, 1.12, 0.0);
    b.push_box_from_y(MaterialKey::BrassTrim, 0.0, 0.0, 0.0, 1.18, 0.08, 1.18, 0.0);
    b.push_box_from_y(MaterialKey::BrassTrim, 0.0, 0.86, 0.0, 1.18, 0.06, 1.18, 0.0);
    b.push_box_from_y(MaterialKey::BrassTrim, 0.0, 0.62, 0.575, 0.34, 0.14, 0.025, 0.0);
    b.push_four_legs(0.54, 0.54, 0.92, 0.84, 0.035, MaterialKey::BrassTrim);
    b.push_box_from_y(MaterialKey::BrassTrim, 0.0, 1.74, 0.0, 1.14, 0.04, 1.14, 0.0);
    b.push_box_from_y(MaterialKey::WarmLampGlow, 0.0, 1.72, 0.0, 0.56, 0.02, 0.56, 0.0);
    b.push_box_from_y(MaterialKey::GlassCyan, 0.0, 0.92, -0.54, 1.04, 0.82, 0.02, 0.0);
    b.push_box_from_y(MaterialKey::GlassCyan, -0.54, 0.92, 0.0, 0.02, 0.82, 1.04, 0.0);
    b.push_box_from_y(MaterialKey::GlassCyan, 0.54, 0.92, 0.0, 0.02, 0.82, 1.04, 0.0);
    b
}

fn build_firefinder_pedestal() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(MaterialKey::WainscotWood, 0.0, 0.0, 0.0, 0.86, 0.96, 0.86, 0.0);
    b.push_box_from_y(MaterialKey::WoodDark, 0.0, 0.64, 0.44, 0.64, 0.18, 0.02, 0.0);
    b.push_box_from_y(MaterialKey::BrassTrim, 0.0, 0.72, 0.46, 0.16, 0.03, 0.025, 0.0);
    b.push_cyl_from_y(MaterialKey::BrassTrim, 0.0, 0.96, 0.0, 0.80, 0.07, CYL_SEGS);
    b.push_cyl_from_y(MaterialKey::MarbleTile, 0.0, 1.03, 0.0, 0.68, 0.03, CYL_SEGS);
    b.push_box_from_y(MaterialKey::MirrorChrome, 0.0, 1.06, 0.0, 0.72, 0.04, 0.05, 0.45);
    b.push_box_from_y(MaterialKey::BrassTrim, -0.30, 1.10, -0.14, 0.03, 0.18, 0.04, 0.45);
    b.push_box_from_y(MaterialKey::BrassTrim, 0.30, 1.10, 0.14, 0.03, 0.18, 0.04, 0.45);
    b
}

// ===========================================================================
// Interior Appliances
// ===========================================================================

fn build_refrigerator(stainless: bool) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    let body_mat = if stainless { MaterialKey::MirrorChrome } else { MaterialKey::PorcelainWhite };
    b.push_box_from_y(body_mat, 0.0, 0.0, 0.0, 0.86, 1.86, 0.76, 0.0);
    b.push_box_from_y(MaterialKey::SteelDark, 0.0, 0.62, 0.388, 0.84, 0.024, 0.02, 0.0);
    b.push_box_from_y(MaterialKey::SteelDark, 0.0, 0.65, 0.388, 0.022, 1.18, 0.02, 0.0);
    for hx in [-0.06_f32, 0.06] {
        b.push_box_from_y(MaterialKey::MirrorChrome, hx, 0.98, 0.408, 0.03, 0.52, 0.04, 0.0);
    }
    b.push_box_from_y(MaterialKey::MirrorChrome, 0.0, 0.52, 0.408, 0.56, 0.03, 0.04, 0.0);
    b.push_box_from_y(MaterialKey::ScreenDark, -0.22, 1.16, 0.385, 0.20, 0.28, 0.022, 0.0);
    b.push_box_from_y(MaterialKey::LampGlow, -0.22, 1.38, 0.398, 0.14, 0.025, 0.012, 0.0);
    b
}

fn build_kitchen_stove() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    let w = 0.68;
    let d = 0.68;
    b.push_box_from_y(MaterialKey::SteelDark, 0.0, 0.0, -0.02, w - 0.04, 0.08, d - 0.04, 0.0);
    b.push_box_from_y(MaterialKey::Steel, 0.0, 0.08, 0.0, w, 0.82, d, 0.0);
    b.push_box_from_y(MaterialKey::ScreenDark, 0.0, 0.90, 0.0, 0.64, 0.025, 0.54, 0.0);
    for ox in [-0.16_f32, 0.16] {
        for oz in [-0.13_f32, 0.13] {
            b.push_cyl_from_y(MaterialKey::StoneDark, ox, 0.925, oz, 0.17, 0.016, 8);
            b.push_cyl_from_y(MaterialKey::BrassTrim, ox, 0.940, oz, 0.09, 0.008, 8);
        }
    }
    b.push_box_from_y(MaterialKey::SteelDark, 0.0, 0.14, d * 0.5 + 0.012, 0.62, 0.66, 0.024, 0.0);
    b.push_box_from_y(MaterialKey::ScreenDark, 0.0, 0.26, d * 0.5 + 0.026, 0.46, 0.34, 0.016, 0.0);
    b.push_box_from_y(MaterialKey::MirrorChrome, 0.0, 0.66, d * 0.5 + 0.042, 0.48, 0.028, 0.032, 0.0);
    for kx in [-0.20_f32, -0.07, 0.07, 0.20] {
        b.push_cyl_from_y(MaterialKey::MirrorChrome, kx, 0.74, d * 0.5 + 0.032, 0.045, 0.028, 8);
    }
    b
}

fn build_range_hood() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(MaterialKey::MirrorChrome, 0.0, 0.0, 0.0, 0.70, 0.14, 0.54, 0.0);
    b.push_box_from_y(MaterialKey::Steel, 0.0, 0.14, -0.10, 0.34, 0.48, 0.32, 0.0);
    b.push_box_from_y(MaterialKey::WarmLampGlow, 0.0, -0.015, -0.04, 0.56, 0.018, 0.12, 0.0);
    b
}

fn build_microwave() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(MaterialKey::SteelDark, 0.0, 0.0, 0.0, 0.50, 0.30, 0.34, 0.0);
    b.push_box_from_y(MaterialKey::ScreenDark, -0.03, 0.05, 0.175, 0.32, 0.20, 0.016, 0.0);
    b.push_box_from_y(MaterialKey::MirrorChrome, 0.18, 0.08, 0.178, 0.04, 0.14, 0.018, 0.0);
    b
}

fn build_espresso_machine() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(MaterialKey::MirrorChrome, 0.0, 0.0, 0.0, 0.66, 0.44, 0.44, 0.0);
    b.push_box_from_y(MaterialKey::SteelDark, 0.0, 0.02, 0.225, 0.56, 0.22, 0.04, 0.0);
    for gx in [-0.14_f32, 0.14] {
        b.push_cyl_from_y(MaterialKey::MirrorChrome, gx, 0.20, 0.24, 0.09, 0.08, 8);
        b.push_cyl_from_y(MaterialKey::CupWhite, gx, 0.44, -0.02, 0.11, 0.10, 8);
    }
    b.push_cyl_from_y(MaterialKey::CupWhite, 0.0, 0.44, -0.02, 0.11, 0.13, 8);
    b
}

fn build_pastry_display_case() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(MaterialKey::GlassCyan, 0.0, 0.0, 0.0, 0.98, 0.46, 0.56, 0.0);
    b.push_box_from_y(MaterialKey::BrassTrim, 0.0, 0.0, 0.0, 1.00, 0.03, 0.58, 0.0);
    b.push_box_from_y(MaterialKey::BrassTrim, 0.0, 0.45, 0.0, 1.00, 0.025, 0.58, 0.0);
    b.push_box_from_y(MaterialKey::MarbleTile, 0.0, 0.22, -0.02, 0.88, 0.025, 0.44, 0.0);
    b.push_cyl_from_y(MaterialKey::BeddingWarm, -0.26, 0.03, 0.0, 0.24, 0.11, 8);
    b.push_cyl_from_y(MaterialKey::PastelCoral, 0.04, 0.03, 0.0, 0.22, 0.13, 8);
    b.push_cyl_from_y(MaterialKey::PastelYellow, 0.30, 0.03, 0.0, 0.20, 0.10, 8);
    b.push_cyl_from_y(MaterialKey::VelvetRed, -0.20, 0.245, -0.02, 0.20, 0.12, 8);
    b.push_cyl_from_y(MaterialKey::CreamWall, 0.16, 0.245, -0.02, 0.22, 0.10, 8);
    b
}

fn build_water_cooler() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(MaterialKey::PorcelainWhite, 0.0, 0.0, 0.0, 0.42, 0.96, 0.42, 0.0);
    b.push_box_from_y(MaterialKey::SteelDark, 0.0, 0.62, 0.20, 0.30, 0.22, 0.04, 0.0);
    b.push_box_from_y(MaterialKey::PastelBlue, -0.07, 0.78, 0.22, 0.05, 0.05, 0.04, 0.0);
    b.push_box_from_y(MaterialKey::CupRed, 0.07, 0.78, 0.22, 0.05, 0.05, 0.04, 0.0);
    b.push_cyl_from_y(MaterialKey::GlassCyan, 0.0, 0.96, 0.0, 0.32, 0.42, CYL_SEGS);
    b.push_cyl_from_y(MaterialKey::GlassCyan, 0.0, 1.38, 0.0, 0.26, 0.05, CYL_SEGS);
    b
}

fn build_chilled_cooler_case(length_m: f32) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(MaterialKey::Steel, 0.0, 0.0, 0.0, length_m, 0.30, 0.72, 0.0);
    b.push_box_from_y(MaterialKey::SteelDark, 0.0, 0.30, -0.32, length_m, 1.72, 0.08, 0.0);
    for sx in [-(length_m * 0.5 - 0.04), length_m * 0.5 - 0.04] {
        b.push_box_from_y(MaterialKey::Steel, sx, 0.30, 0.0, 0.08, 1.72, 0.72, 0.0);
    }
    b.push_box_from_y(MaterialKey::Steel, 0.0, 1.80, 0.0, length_m, 0.22, 0.72, 0.0);
    b.push_box_from_y(MaterialKey::LampGlow, 0.0, 1.76, 0.10, length_m - 0.16, 0.04, 0.44, 0.0);
    let bottle_mats = [
        MaterialKey::PastelBlue,
        MaterialKey::PastelMint,
        MaterialKey::CupRed,
        MaterialKey::PastelYellow,
        MaterialKey::CupWhite,
    ];
    let cols = ((length_m - 0.24) / 0.24).floor().clamp(4.0, 7.0) as usize;
    let step_x = (length_m - 0.24) / cols as f32;
    for (ti, &y) in [0.34_f32, 0.82, 1.30].iter().enumerate() {
        b.push_box_from_y(MaterialKey::Steel, 0.0, y, 0.02, length_m - 0.16, 0.03, 0.54, 0.0);
        for ci in 0..cols {
            let bx = -(length_m - 0.24) * 0.5 + (ci as f32 + 0.5) * step_x;
            let mat = bottle_mats[(ti * 3 + ci) % bottle_mats.len()];
            b.push_cyl_from_y(mat, bx, y + 0.03, 0.08, 0.12, 0.28, 8);
        }
    }
    let door_w = (length_m - 0.18) * 0.48;
    for sx in [-length_m * 0.24, length_m * 0.24] {
        b.push_box_from_y(MaterialKey::GlassCyan, sx, 0.30, 0.35, door_w, 1.48, 0.02, 0.0);
        b.push_box_from_y(MaterialKey::MirrorChrome, sx * 0.25, 0.86, 0.375, 0.028, 0.44, 0.035, 0.0);
    }
    b
}

// ===========================================================================
// Interior Electronics
// ===========================================================================

fn build_flat_screen_tv() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(MaterialKey::SteelDark, 0.0, 0.0, 0.0, 0.46, 0.03, 0.20, 0.0);
    b.push_box_from_y(MaterialKey::SteelDark, 0.0, 0.03, -0.02, 0.14, 0.10, 0.06, 0.0);
    b.push_box_from_y(MaterialKey::SteelDark, 0.0, 0.10, -0.02, 1.24, 0.72, 0.055, 0.0);
    b.push_box_from_y(MaterialKey::ScreenDark, 0.0, 0.13, 0.008, 1.18, 0.66, 0.018, 0.0);
    b
}

fn build_bookshelf_speaker() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(MaterialKey::SteelDark, 0.0, 0.0, 0.0, 0.14, 0.32, 0.16, 0.0);
    b.push_cyl_from_y(MaterialKey::BrassTrim, 0.0, 0.06, 0.06, 0.08, 0.04, 8);
    b.push_cyl_from_y(MaterialKey::BrassTrim, 0.0, 0.20, 0.06, 0.055, 0.03, 8);
    b
}

fn build_computer_monitor() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(MaterialKey::SteelDark, 0.0, 0.0, 0.0, 0.14, 0.14, 0.10, 0.0);
    b.push_box_from_y(MaterialKey::SteelDark, 0.0, 0.12, 0.0, 0.54, 0.34, 0.045, 0.0);
    b.push_box_from_y(MaterialKey::ScreenDark, 0.0, 0.14, 0.025, 0.50, 0.30, 0.015, 0.0);
    b.push_box_from_y(MaterialKey::LampGlow, 0.0, 0.145, 0.035, 0.44, 0.022, 0.010, 0.0);
    b
}

fn build_keyboard_mouse_set() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(MaterialKey::SteelDark, -0.04, 0.0, 0.0, 0.44, 0.022, 0.15, 0.0);
    b.push_box_from_y(MaterialKey::ScreenDark, 0.28, 0.0, 0.0, 0.16, 0.01, 0.18, 0.0);
    b.push_box_from_y(MaterialKey::SteelDark, 0.28, 0.01, 0.0, 0.06, 0.025, 0.10, 0.0);
    b
}

fn build_pos_register() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(MaterialKey::SteelDark, 0.0, 0.0, 0.0, 0.44, 0.14, 0.36, 0.0);
    b.push_box_from_y(MaterialKey::SteelDark, 0.0, 0.14, -0.04, 0.10, 0.14, 0.10, 0.0);
    b.push_box_from_y(MaterialKey::SteelDark, 0.0, 0.24, -0.02, 0.36, 0.24, 0.045, 0.0);
    b.push_box_from_y(MaterialKey::ScreenDark, 0.0, 0.26, 0.005, 0.32, 0.20, 0.016, 0.0);
    b.push_box_from_y(MaterialKey::LampGlow, 0.0, 0.42, 0.008, 0.26, 0.03, 0.012, 0.0);
    b
}

fn build_elevator_call_panel() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(MaterialKey::BrassTrim, 0.0, -0.17, 0.02, 0.18, 0.34, 0.04, 0.0);
    b.push_cyl_from_y(MaterialKey::WarmLampGlow, 0.0, 0.03, 0.042, 0.055, 0.02, 8);
    b.push_cyl_from_y(MaterialKey::WarmLampGlow, 0.0, -0.09, 0.042, 0.055, 0.02, 8);
    b
}

fn build_control_console(length_m: f32) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(MaterialKey::SteelDark, 0.0, 0.0, 0.0, length_m, 0.88, 0.80, 0.0);
    b.push_box_from_y(MaterialKey::Steel, 0.0, 0.88, -0.20, length_m - 0.08, 0.56, 0.30, 0.0);
    let screen_w = ((length_m - 0.36) / 3.0).clamp(0.42, 0.88);
    for (si, &ox) in [-screen_w - 0.06, 0.0, screen_w + 0.06].iter().enumerate() {
        let yaw = if si == 0 { 0.14 } else if si == 2 { -0.14 } else { 0.0 };
        b.push_box_from_y(MaterialKey::ScreenDark, ox, 0.96, -0.04, screen_w, 0.36, 0.04, yaw);
        let accent = match si {
            0 => MaterialKey::GlassCyan,
            1 => MaterialKey::WarmLampGlow,
            _ => MaterialKey::PastelMint,
        };
        b.push_box_from_y(accent, ox, 1.24, -0.015, screen_w * 0.76, 0.04, 0.014, yaw);
    }
    let led_mats = [
        MaterialKey::PastelMint,
        MaterialKey::WarmLampGlow,
        MaterialKey::CupRed,
        MaterialKey::PastelBlue,
    ];
    for (li, &mat) in led_mats.iter().enumerate() {
        let lx = -length_m * 0.30 + li as f32 * (length_m * 0.20);
        b.push_box_from_y(mat, lx, 0.885, 0.18, 0.16, 0.025, 0.10, 0.0);
    }
    b
}

fn build_arcade_cabinet(accent: MaterialKey) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(accent, 0.0, 0.0, 0.0, 0.78, 1.80, 0.78, 0.0);
    b.push_box_from_y(MaterialKey::SteelDark, 0.0, 0.18, 0.395, 0.42, 0.46, 0.03, 0.0);
    for cx in [-0.08_f32, 0.08] {
        b.push_box_from_y(MaterialKey::WarmLampGlow, cx, 0.44, 0.412, 0.07, 0.09, 0.015, 0.0);
    }
    b.push_box_from_y(MaterialKey::SteelDark, 0.0, 0.82, 0.30, 0.74, 0.12, 0.34, 0.0);
    b.push_cyl_from_y(MaterialKey::MirrorChrome, -0.18, 0.94, 0.33, 0.03, 0.09, 8);
    b.push_cyl_from_y(MaterialKey::CupRed, -0.18, 1.01, 0.33, 0.08, 0.07, 8);
    let btn_mats = [
        MaterialKey::PastelYellow,
        MaterialKey::PastelMint,
        MaterialKey::PastelBlue,
        MaterialKey::CupRed,
    ];
    for (bi, &mat) in btn_mats.iter().enumerate() {
        b.push_cyl_from_y(mat, 0.02 + bi as f32 * 0.08, 0.94, 0.34 - (bi % 2) as f32 * 0.05, 0.055, 0.03, 8);
    }
    b.push_box_from_y(MaterialKey::SteelDark, 0.0, 1.00, 0.36, 0.64, 0.48, 0.06, 0.0);
    b.push_box_from_y(MaterialKey::ScreenDark, 0.0, 1.04, 0.392, 0.56, 0.40, 0.018, 0.0);
    b.push_box_from_y(MaterialKey::GlassCyan, 0.0, 1.18, 0.404, 0.42, 0.12, 0.010, 0.0);
    b.push_box_from_y(MaterialKey::WarmLampGlow, 0.0, 1.56, 0.38, 0.72, 0.20, 0.08, 0.0);
    b.push_box_from_y(MaterialKey::SteelDark, 0.0, 1.76, 0.38, 0.76, 0.04, 0.10, 0.0);
    b
}

// ===========================================================================
// Interior Lighting Fixtures
// ===========================================================================

fn build_table_lamp() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_cyl_from_y(MaterialKey::BrassTrim, 0.0, 0.0, 0.0, 0.14, 0.03, CYL_SEGS);
    b.push_cyl_from_y(MaterialKey::BrassTrim, 0.0, 0.03, 0.0, 0.04, 0.16, 8);
    b.push_cyl_from_y(MaterialKey::WarmLampGlow, 0.0, 0.16, 0.0, 0.26, 0.21, CYL_SEGS);
    b
}

fn build_desk_lamp() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_cyl_from_y(MaterialKey::BrassTrim, 0.0, 0.0, 0.0, 0.12, 0.025, 8);
    b.push_cyl_from_y(MaterialKey::BrassTrim, 0.0, 0.025, 0.0, 0.03, 0.28, 8);
    b.push_cyl_from_y(MaterialKey::WarmLampGlow, 0.06, 0.24, 0.04, 0.18, 0.12, CYL_SEGS);
    b
}

fn build_floor_lamp() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_cyl_from_y(MaterialKey::BrassTrim, 0.0, 0.0, 0.0, 0.34, 0.06, CYL_SEGS);
    b.push_cyl_from_y(MaterialKey::BrassTrim, 0.0, 0.06, 0.0, 0.045, 1.38, 8);
    b.push_cyl_from_y(MaterialKey::WarmLampGlow, 0.0, 1.40, 0.0, 0.42, 0.34, CYL_SEGS);
    b.push_cyl_from_y(MaterialKey::BrassTrim, 0.0, 1.74, 0.0, 0.12, 0.03, 8);
    b
}

fn build_vanity_light_bar() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(MaterialKey::BrassTrim, 0.0, 0.0, 0.03, 0.68, 0.05, 0.06, 0.0);
    b.push_box_from_y(MaterialKey::WarmLampGlow, 0.0, 0.01, 0.065, 0.60, 0.06, 0.055, 0.0);
    b
}

fn build_wall_sconce(metal: MaterialKey) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(metal, 0.0, -0.11, 0.014, 0.10, 0.22, 0.024, 0.0);
    b.push_box_from_y(metal, 0.0, -0.034, 0.055, 0.028, 0.028, 0.08, 0.0);
    b.push_cyl_from_y(MaterialKey::WarmLampGlow, 0.0, -0.025, 0.085, 0.11, 0.17, 8);
    b.push_cyl_from_y(metal, 0.0, -0.045, 0.085, 0.08, 0.03, 8);
    b
}

/// Ceiling-mounted pendant light (`y = 0` at ceiling underside, hangs downward to `y = -0.56 m`).
fn build_ceiling_pendant(metal: MaterialKey) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    let canopy_h = 0.04;
    let rod_h = 0.35;
    let shade_h = 0.17;
    let shade_d = 0.44;
    let rod_top = -canopy_h;
    let shade_top = rod_top - rod_h;
    b.push_cyl_from_y(metal, 0.0, -canopy_h, 0.0, 0.16, canopy_h, CYL_SEGS);
    b.push_cyl_from_y(metal, 0.0, shade_top, 0.0, 0.032, rod_h, 8);
    b.push_cyl_from_y(metal, 0.0, shade_top - 0.06, 0.0, shade_d * 0.58, 0.06, CYL_SEGS);
    b.push_cyl_from_y(
        MaterialKey::BrassTrim,
        0.0,
        shade_top - shade_h * 0.86,
        0.0,
        shade_d,
        shade_h * 0.62,
        CYL_SEGS,
    );
    b.push_box_from_y(
        MaterialKey::WarmLampGlow,
        0.0,
        shade_top - shade_h,
        0.0,
        0.22,
        0.08,
        0.22,
        0.0,
    );
    b
}

/// Ceiling-mounted rustic iron lantern (`y = 0` at ceiling underside, hangs to `y = -0.64 m`).
fn build_ceiling_lantern() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    let iron = MaterialKey::SteelDark;
    let canopy_h = 0.04;
    let rod_h = 0.32;
    let cage_h = 0.28;
    let cage_top = -canopy_h - rod_h;
    let cage_bot = cage_top - cage_h;
    let cage_w = 0.30;
    let bar_off = cage_w * 0.42;

    b.push_box_from_y(iron, 0.0, -canopy_h, 0.0, 0.18, canopy_h, 0.18, 0.0);
    b.push_cyl_from_y(iron, 0.0, cage_top, 0.0, 0.035, rod_h, 8);
    b.push_box_from_y(iron, 0.0, cage_top - 0.05, 0.0, cage_w + 0.06, 0.05, cage_w + 0.06, 0.0);
    b.push_box_from_y(iron, 0.0, cage_bot, 0.0, cage_w, 0.04, cage_w, 0.0);
    for (sx, sz) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        b.push_box_from_y(iron, sx * bar_off, cage_bot + 0.02, sz * bar_off, 0.028, cage_h - 0.04, 0.028, 0.0);
    }
    b.push_box_from_y(MaterialKey::WarmLampGlow, 0.0, cage_bot + 0.05, 0.0, 0.16, 0.18, 0.16, 0.0);
    b
}

/// Ceiling-mounted commercial fluorescent/LED troffer (`y = 0` at ceiling underside).
fn build_ceiling_troffer(frame_mat: MaterialKey) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    let panel_w = 1.12;
    let panel_d = 0.52;
    let frame_h = 0.055;
    let frame_t = 0.05;
    let outer_w = panel_w + frame_t * 2.0;

    b.push_box_from_y(frame_mat, 0.0, -frame_h, -(panel_d + frame_t) * 0.5, outer_w, frame_h, frame_t, 0.0);
    b.push_box_from_y(frame_mat, 0.0, -frame_h, (panel_d + frame_t) * 0.5, outer_w, frame_h, frame_t, 0.0);
    b.push_box_from_y(frame_mat, -(panel_w + frame_t) * 0.5, -frame_h, 0.0, frame_t, frame_h, panel_d, 0.0);
    b.push_box_from_y(frame_mat, (panel_w + frame_t) * 0.5, -frame_h, 0.0, frame_t, frame_h, panel_d, 0.0);
    b.push_box_from_y(frame_mat, 0.0, -frame_h - 0.004, 0.0, 0.03, frame_h * 0.7, panel_d, 0.0);
    b.push_box_from_y(MaterialKey::LampGlow, 0.0, -0.05, 0.0, panel_w, 0.05, panel_d, 0.0);
    b
}

/// Ceiling-mounted recessed downlight (`y = 0` at ceiling underside).
fn build_ceiling_recessed(trim_mat: MaterialKey) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    let rim_h = 0.05;
    let rim_d = 0.38;
    b.push_cyl_from_y(trim_mat, 0.0, -rim_h, 0.0, rim_d + 0.08, rim_h, CYL_SEGS);
    b.push_box_from_y(MaterialKey::LampGlow, 0.0, -rim_h - 0.02, 0.0, rim_d * 0.72, 0.03, rim_d * 0.72, 0.0);
    b
}

// ===========================================================================
// Interior Decor & Indoor Planters
// ===========================================================================

/// Unit `1.0 x 1.0 m` non-collidable woven area rug (scalable cleanly in XZ at placement time).
fn build_area_rug() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(MaterialKey::WoodDark, 0.0, 0.0, 0.0, 1.06, 0.008, 1.06, 0.0);
    b.push_box_from_y(MaterialKey::RugPattern, 0.0, 0.006, 0.0, 1.00, 0.014, 1.00, 0.0);
    b
}

/// Unit `1.0 x 1.0 m` non-collidable welcome mat (scalable cleanly in XZ at placement time).
fn build_welcome_mat(mat: MaterialKey, border_mat: MaterialKey) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(border_mat, 0.0, 0.0, 0.0, 1.10, 0.010, 1.10, 0.0);
    b.push_box_from_y(mat, 0.0, 0.006, 0.0, 1.00, 0.012, 1.00, 0.0);
    b
}

fn wall_art_palette(variant: usize) -> (MaterialKey, MaterialKey) {
    match variant % 4 {
        0 => (MaterialKey::PastelBlue, MaterialKey::BeddingWarm),
        1 => (MaterialKey::PastelMint, MaterialKey::PastelYellow),
        2 => (MaterialKey::PastelCoral, MaterialKey::PastelBlue),
        _ => (MaterialKey::BeddingBlue, MaterialKey::PastelCoral),
    }
}

fn build_wall_art_landscape(variant: usize) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    let (canvas_a, canvas_b) = wall_art_palette(variant);
    let frame_mat = if variant % 2 == 0 { MaterialKey::BrassTrim } else { MaterialKey::WoodDark };
    let art_w = 1.12;
    let art_h = 0.78;
    b.push_tiled_box(frame_mat, [0.0, 0.0, 0.018], [art_w, art_h, 0.030], [0.0; 3]);
    b.push_tiled_box(MaterialKey::CreamWall, [0.0, 0.0, 0.030], [art_w - 0.10, art_h - 0.10, 0.014], [0.0; 3]);
    b.push_tiled_box(canvas_a, [0.0, 0.06, 0.036], [art_w - 0.22, (art_h - 0.22) * 0.62, 0.010], [0.0; 3]);
    b.push_tiled_box(canvas_b, [0.0, -0.14, 0.037], [art_w - 0.22, (art_h - 0.22) * 0.38, 0.010], [0.0; 3]);
    b
}

fn build_wall_art_portrait(variant: usize) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    let (canvas_a, canvas_b) = wall_art_palette(variant);
    let art_w = 0.66;
    let art_h = 0.74;
    b.push_tiled_box(MaterialKey::BrassTrim, [0.0, 0.0, 0.018], [art_w, art_h, 0.028], [0.0; 3]);
    b.push_tiled_box(MaterialKey::CreamWall, [0.0, 0.0, 0.030], [art_w - 0.09, art_h - 0.09, 0.014], [0.0; 3]);
    b.push_tiled_box(canvas_a, [0.0, 0.07, 0.036], [art_w - 0.18, (art_h - 0.20) * 0.60, 0.010], [0.0; 3]);
    b.push_tiled_box(canvas_b, [0.0, -0.13, 0.037], [art_w - 0.18, (art_h - 0.20) * 0.36, 0.010], [0.0; 3]);
    b
}

fn build_wall_mirror() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_framed_panel(0.0, 0.0, 0.0, 1.00, 0.78, 0.05, MaterialKey::BrassTrim, MaterialKey::MirrorChrome);
    b
}

fn build_hollywood_mirror(width_m: f32) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_framed_panel(0.0, 0.0, 0.0, width_m, 1.04, 0.055, MaterialKey::BrassTrim, MaterialKey::MirrorChrome);
    let top_bulbs = ((width_m - 0.16) / 0.26).floor().clamp(4.0, 8.0) as usize;
    for i in 0..top_bulbs {
        let bx = -(width_m - 0.16) * 0.5 + (i as f32 + 0.5) * ((width_m - 0.16) / top_bulbs as f32);
        b.push_cyl_from_y(MaterialKey::WarmLampGlow, bx, 0.96, 0.04, 0.07, 0.06, 8);
    }
    for by in [0.20_f32, 0.44, 0.68] {
        b.push_cyl_from_y(MaterialKey::WarmLampGlow, -width_m * 0.46, by, 0.04, 0.065, 0.06, 8);
        b.push_cyl_from_y(MaterialKey::WarmLampGlow, width_m * 0.46, by, 0.04, 0.065, 0.06, 8);
    }
    b
}

fn build_window_curtains(curtain_mat: MaterialKey) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    let win_w = 1.24;
    let win_h = 1.02;
    let drape_h = win_h + 0.34;
    b.push_tiled_box(MaterialKey::BrassTrim, [0.0, win_h * 0.5 + 0.08, 0.042], [win_w + 0.56, 0.024, 0.024], [0.0; 3]);
    b.push_tiled_box(curtain_mat, [-win_w * 0.5 - 0.15, -0.07, 0.042], [0.22, drape_h, 0.036], [0.0; 3]);
    b.push_tiled_box(curtain_mat, [win_w * 0.5 + 0.15, -0.07, 0.042], [0.22, drape_h, 0.036], [0.0; 3]);
    b
}

fn build_wall_menu_board(width_m: f32, warm_light: bool) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    let board_h = 0.84;
    b.push_tiled_box(MaterialKey::WainscotWood, [0.0, 0.0, 0.018], [width_m, board_h, 0.030], [0.0; 3]);
    b.push_tiled_box(MaterialKey::ChalkboardSlate, [0.0, 0.0, 0.032], [width_m - 0.10, board_h - 0.10, 0.014], [0.0; 3]);
    b.push_tiled_box(MaterialKey::WainscotWood, [0.0, -board_h * 0.5 - 0.015, 0.040], [width_m + 0.04, 0.034, 0.055], [0.0; 3]);

    let inner_w = width_m - 0.28;
    b.push_tiled_box(MaterialKey::PastelYellow, [0.0, 0.24, 0.042], [inner_w * 0.56, 0.042, 0.012], [0.0; 3]);
    for &(dy, frac) in &[(0.10_f32, 0.66_f32), (-0.04, 0.58), (-0.18, 0.64)] {
        let row_w = inner_w * frac;
        let row_x = -inner_w * 0.5 + row_w * 0.5;
        b.push_tiled_box(MaterialKey::DrywallWhite, [row_x, dy, 0.042], [row_w, 0.028, 0.012], [0.0; 3]);
        b.push_tiled_box(MaterialKey::PastelYellow, [inner_w * 0.5 - 0.08, dy, 0.042], [0.16, 0.028, 0.012], [0.0; 3]);
    }
    if warm_light {
        b.push_tiled_box(MaterialKey::BrassTrim, [0.0, board_h * 0.5 + 0.07, 0.055], [width_m * 0.65, 0.035, 0.08], [0.0; 3]);
        b.push_tiled_box(MaterialKey::WarmLampGlow, [0.0, board_h * 0.5 + 0.05, 0.065], [width_m * 0.56, 0.022, 0.04], [0.0; 3]);
    }
    b
}

fn build_presentation_board(width_m: f32) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    let h = 1.06;
    b.push_tiled_box(MaterialKey::SteelDark, [0.0, 0.0, 0.025], [width_m, h, 0.04], [0.0; 3]);
    b.push_tiled_box(MaterialKey::DrywallWhite, [0.0, 0.0, 0.042], [width_m - 0.10, h - 0.10, 0.02], [0.0; 3]);
    b.push_tiled_box(MaterialKey::MirrorChrome, [0.0, -h * 0.5 - 0.015, 0.060], [width_m - 0.10, 0.035, 0.09], [0.0; 3]);
    b.push_tiled_box(MaterialKey::CupRed, [-0.22, -h * 0.5 + 0.015, 0.075], [0.14, 0.025, 0.025], [0.0; 3]);
    b.push_tiled_box(MaterialKey::PastelBlue, [0.0, -h * 0.5 + 0.015, 0.075], [0.14, 0.025, 0.025], [0.0; 3]);
    b
}

fn build_book_stack() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(MaterialKey::VelvetRed, 0.0, 0.0, 0.0, 0.28, 0.045, 0.22, 0.0);
    b.push_box_from_y(MaterialKey::BeddingBlue, 0.02, 0.045, -0.01, 0.24, 0.040, 0.19, 0.16);
    b
}

fn build_serving_tray() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(MaterialKey::BrassTrim, 0.0, 0.0, 0.0, 0.36, 0.022, 0.28, 0.0);
    b.push_box_from_y(MaterialKey::MarbleTile, 0.0, 0.016, 0.0, 0.32, 0.010, 0.24, 0.0);
    b
}

fn build_centerpiece_bowl() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_cyl_from_y(MaterialKey::PorcelainWhite, 0.0, 0.0, 0.0, 0.22, 0.07, CYL_SEGS);
    b
}

fn build_table_menu_tent() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(MaterialKey::BrassTrim, 0.0, 0.0, 0.0, 0.10, 0.13, 0.05, 0.0);
    b.push_box_from_y(MaterialKey::CreamWall, 0.0, 0.015, 0.03, 0.08, 0.10, 0.015, 0.0);
    b
}

fn build_folded_apparel_stack(mat_a: MaterialKey, mat_b: MaterialKey) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(mat_a, 0.0, 0.0, 0.0, 0.24, 0.055, 0.30, 0.0);
    b.push_box_from_y(mat_b, 0.0, 0.055, 0.0, 0.23, 0.055, 0.29, 0.0);
    b.push_box_from_y(mat_a, 0.0, 0.11, 0.0, 0.22, 0.05, 0.28, 0.0);
    b
}

fn build_storage_box_cardboard() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(MaterialKey::CardboardBox, 0.0, 0.0, 0.0, 0.48, 0.44, 0.44, 0.0);
    b.push_box_from_y(MaterialKey::WoodDark, 0.0, 0.435, 0.0, 0.48, 0.008, 0.05, 0.0);
    b
}

fn build_storage_crate_wood() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(MaterialKey::WoodPlank, 0.0, 0.0, 0.0, 0.42, 0.38, 0.40, 0.0);
    b.push_box_from_y(MaterialKey::WoodDark, 0.0, 0.0, 0.0, 0.43, 0.05, 0.41, 0.0);
    b.push_box_from_y(MaterialKey::WoodDark, 0.0, 0.33, 0.0, 0.43, 0.05, 0.41, 0.0);
    b
}

fn build_storage_drum_steel() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_cyl_from_y(MaterialKey::Steel, 0.0, 0.0, 0.0, 0.30, 0.48, CYL_SEGS);
    b.push_cyl_from_y(MaterialKey::SteelDark, 0.0, 0.14, 0.0, 0.315, 0.03, CYL_SEGS);
    b.push_cyl_from_y(MaterialKey::SteelDark, 0.0, 0.32, 0.0, 0.315, 0.03, CYL_SEGS);
    b
}

fn build_hay_manger() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(MaterialKey::WoodDark, 0.0, 0.0, 0.0, 1.78, 0.58, 0.52, 0.0);
    b.push_box_from_y(MaterialKey::HayGold, 0.0, 0.54, 0.0, 1.64, 0.24, 0.42, 0.0);
    b
}

fn build_water_bucket() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_cyl_from_y(MaterialKey::Steel, 0.0, 0.0, 0.0, 0.34, 0.36, CYL_SEGS);
    b.push_cyl_from_y(MaterialKey::GlassCyan, 0.0, 0.32, 0.0, 0.28, 0.03, CYL_SEGS);
    b
}

fn build_bench_vise() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(MaterialKey::SteelDark, 0.0, 0.0, 0.0, 0.22, 0.16, 0.18, 0.0);
    b.push_cyl_from_y(MaterialKey::MirrorChrome, 0.0, 0.06, 0.10, 0.04, 0.06, 8);
    b
}

fn build_toolbox_red() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_box_from_y(MaterialKey::CupRed, 0.0, 0.0, 0.0, 0.38, 0.14, 0.18, 0.0);
    b.push_box_from_y(MaterialKey::SteelDark, 0.0, 0.14, 0.0, 0.22, 0.04, 0.03, 0.0);
    b
}

fn build_stored_kayak(hull_mat: MaterialKey) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    let len = 2.78;
    b.push_box_from_y(hull_mat, 0.0, 0.0, 0.0, len, 0.24, 0.56, 0.0);
    b.push_box_from_y(MaterialKey::SteelDark, 0.0, 0.22, 0.0, 0.74, 0.04, 0.34, 0.0);
    b.push_box_from_y(MaterialKey::WoodPlank, 0.0, 0.25, 0.22, len - 0.28, 0.035, 0.05, 0.0);
    b
}

fn build_terracotta_pot_plant() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_cyl_from_y(MaterialKey::BeddingWarm, 0.0, 0.0, 0.0, 0.26, 0.22, CYL_SEGS);
    b.push_sphere_from_y(MaterialKey::FoliageApple, 0.0, 0.16, 0.0, 0.36, 0.22);
    b.push_sphere_from_y(MaterialKey::FoliageApple, -0.08, 0.20, 0.06, 0.20, 0.16);
    b.push_sphere_from_y(MaterialKey::FoliageApple, 0.07, 0.22, -0.05, 0.20, 0.16);
    b
}

fn build_watering_can() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_cyl_from_y(MaterialKey::MirrorChrome, 0.0, 0.0, 0.0, 0.18, 0.20, CYL_SEGS);
    b.push_box_from_y(MaterialKey::MirrorChrome, 0.11, 0.10, 0.0, 0.08, 0.03, 0.03, 0.0);
    b.push_box_from_y(MaterialKey::MirrorChrome, -0.09, 0.06, 0.0, 0.04, 0.12, 0.03, 0.0);
    b
}

fn build_floor_planter(pot_mat: MaterialKey) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    b.push_cyl_from_y(MaterialKey::WoodDark, 0.0, 0.0, 0.0, 0.36, 0.14, CYL_SEGS);
    b.push_cyl_from_y(pot_mat, 0.0, 0.14, 0.0, 0.46, 0.34, CYL_SEGS);
    b.push_cyl_from_y(pot_mat, 0.0, 0.48, 0.0, 0.54, 0.07, CYL_SEGS);
    b.push_cyl_from_y(MaterialKey::BrassTrim, 0.0, 0.49, 0.0, 0.56, 0.025, CYL_SEGS);
    b.push_cyl_from_y(MaterialKey::WoodDark, 0.0, 0.53, 0.0, 0.44, 0.03, CYL_SEGS);
    b.push_cyl_from_y(MaterialKey::WoodLog, 0.0, 0.55, 0.0, 0.075, 0.34, 8);
    b.push_sphere_from_y(MaterialKey::FoliageApple, 0.0, 0.72, 0.0, 0.56, 0.36);
    b.push_sphere_from_y(MaterialKey::FoliageApple, -0.18, 0.74, 0.13, 0.34, 0.28);
    b.push_sphere_from_y(MaterialKey::FoliageApple, 0.17, 0.78, -0.11, 0.33, 0.28);
    b.push_sphere_from_y(MaterialKey::FoliageApple, 0.14, 0.75, 0.16, 0.28, 0.24);
    b.push_sphere_from_y(MaterialKey::FoliageApple, -0.14, 0.80, -0.15, 0.30, 0.25);
    b.push_sphere_from_y(MaterialKey::FoliageApple, 0.0, 0.84, 0.0, 0.38, 0.28);
    b
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::catalog::{CatalogOriginKind, catalog_spec};

    #[test]
    fn every_interior_catalog_asset_builds_cw_geometry_matching_spec_bounds() {
        let mut built_count = 0usize;
        for &id in CatalogAssetId::ALL {
            let Some(batch) = build_interior_catalog_mesh(id) else {
                continue;
            };
            built_count += 1;
            let spec = catalog_spec(id);
            assert!(
                !batch.is_empty() && batch.total_triangles() >= 12,
                "Interior asset '{}' has too few triangles ({})",
                spec.slug,
                batch.total_triangles()
            );

            let (amin, amax) = batch.aabb().expect("non-empty batch has AABB");
            let pad = 0.08_f32;
            for axis in 0..3 {
                assert!(
                    amin[axis] >= spec.local_bounds_min_m[axis] - pad
                        && amax[axis] <= spec.local_bounds_max_m[axis] + pad,
                    "Asset '{}' AABB axis {axis} [{:.3}, {:.3}] exceeds spec [{:.3}, {:.3}]",
                    spec.slug,
                    amin[axis],
                    amax[axis],
                    spec.local_bounds_min_m[axis],
                    spec.local_bounds_max_m[axis]
                );
            }

            match spec.origin_kind {
                CatalogOriginKind::FloorGrounded => {
                    assert!(
                        amin[1] >= -0.025 && amin[1] <= 0.025,
                        "FloorGrounded '{}' actual min_y={:.4} not grounded",
                        spec.slug,
                        amin[1]
                    );
                }
                CatalogOriginKind::CeilingMounted => {
                    assert!(
                        amax[1] >= -0.025 && amax[1] <= 0.025 && amin[1] < -0.04,
                        "CeilingMounted '{}' actual y=[{:.4}, {:.4}]",
                        spec.slug,
                        amin[1],
                        amax[1]
                    );
                }
                CatalogOriginKind::WallMounted => {
                    assert!(
                        amax[2] > 0.01,
                        "WallMounted '{}' actual max_z={:.4} must protrude into +Z",
                        spec.slug,
                        amax[2]
                    );
                }
                CatalogOriginKind::EmbeddedFoundation | CatalogOriginKind::CenterPivoted => {}
            }

            // Verify CW winding and finite vertices/normals across all surfaces.
            for (_, buf) in batch.iter_surfaces() {
                assert_eq!(buf.indices.len() % 3, 0);
                for p in &buf.positions {
                    assert!(p.iter().all(|v| v.is_finite()));
                }
                for n in &buf.normals {
                    assert!(n.iter().all(|v| v.is_finite()));
                }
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
                    assert!(
                        dot < -1e-6,
                        "Interior asset '{}' has non-CW triangle (dot={dot})",
                        spec.slug
                    );
                }
            }
        }
        assert_eq!(built_count, 156, "Expected all 156 atomic interior assets to be built");
    }
}
