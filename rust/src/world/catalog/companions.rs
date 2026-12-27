//! Canonical pure-Rust companion expansion engine and atomic decomposition recipes.
//!
//! Single source of truth for expanding composite real-world assemblies (e.g., dining table +
//! chairs, office desk + chair + monitors + lamp, neighborhood house + window flower boxes,
//! farm shed + grain silo, outdoor cafe table + umbrella + stools, market stall + jars + crate,
//! hay wagon + bales, rail station + canopy + lantern) into independent sibling
//! [`CatalogPlacement`] instances at exact original world/room transforms.
//!
//! Rotation convention matches Godot `Node3D` `EulerOrder::YXZ` `+Y` yaw (`districts.rs` &
//! `builders/mod.rs::local_to_world`):
//! `wx = ax + (lx * cos(yaw) + lz * sin(yaw)) * sx`
//! `wy = ay + ly * sy`
//! `wz = az + (-lx * sin(yaw) + lz * cos(yaw)) * sz`

use crate::world::catalog::{CatalogAssetId, CatalogPlacement, catalog_spec};
use std::f32::consts::{FRAC_PI_2, PI};

/// One atomic member inside a composite placement recipe in anchor-local coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompanionOffset {
    pub asset: CatalogAssetId,
    pub local_pos_m: [f32; 3],
    pub local_yaw_rad: f32,
    pub local_scale: [f32; 3],
    /// Short PascalCase label suffix used to generate deterministic sibling node names.
    pub label: &'static str,
}

impl CompanionOffset {
    /// Unit-scaled companion at `(lx, ly, lz)` with local yaw `local_yaw_rad`.
    pub const fn new(
        asset: CatalogAssetId,
        lx: f32,
        ly: f32,
        lz: f32,
        local_yaw_rad: f32,
        label: &'static str,
    ) -> Self {
        Self {
            asset,
            local_pos_m: [lx, ly, lz],
            local_yaw_rad,
            local_scale: [1.0, 1.0, 1.0],
            label,
        }
    }

    /// Scaled companion (only valid for non-collidable decor/foliage assets).
    pub const fn scaled(
        asset: CatalogAssetId,
        lx: f32,
        ly: f32,
        lz: f32,
        local_yaw_rad: f32,
        scale: [f32; 3],
        label: &'static str,
    ) -> Self {
        Self {
            asset,
            local_pos_m: [lx, ly, lz],
            local_yaw_rad,
            local_scale: scale,
            label,
        }
    }
}

/// Transform a local `(pos, yaw, scale)` offset by an anchor `(pos, yaw, scale)` using Godot
/// `EulerOrder::YXZ` `+Y` yaw convention.
#[inline]
pub fn compose_anchor_transform(
    anchor_pos_m: [f32; 3],
    anchor_yaw_rad: f32,
    anchor_scale: [f32; 3],
    local_pos_m: [f32; 3],
    local_yaw_rad: f32,
    local_scale: [f32; 3],
) -> ([f32; 3], f32, [f32; 3]) {
    let (s, c) = anchor_yaw_rad.sin_cos();
    let sx = local_pos_m[0] * anchor_scale[0];
    let sy = local_pos_m[1] * anchor_scale[1];
    let sz = local_pos_m[2] * anchor_scale[2];
    let wx = anchor_pos_m[0] + sx * c + sz * s;
    let wy = anchor_pos_m[1] + sy;
    let wz = anchor_pos_m[2] - sx * s + sz * c;
    (
        [wx, wy, wz],
        anchor_yaw_rad + local_yaw_rad,
        [
            local_scale[0] * anchor_scale[0],
            local_scale[1] * anchor_scale[1],
            local_scale[2] * anchor_scale[2],
        ],
    )
}

/// Expand `offsets` around `(anchor_pos_m, anchor_yaw_rad, anchor_scale)` into flat, independent
/// [`CatalogPlacement`]s preserving exact world/room transforms.
pub fn expand_companion_placements(
    anchor_pos_m: [f32; 3],
    anchor_yaw_rad: f32,
    anchor_scale: [f32; 3],
    offsets: &[CompanionOffset],
) -> Vec<CatalogPlacement> {
    let mut out = Vec::with_capacity(offsets.len());
    for off in offsets {
        let (pos_m, yaw_rad, mut scale) = compose_anchor_transform(
            anchor_pos_m,
            anchor_yaw_rad,
            anchor_scale,
            off.local_pos_m,
            off.local_yaw_rad,
            off.local_scale,
        );
        // Collidable StaticBody3D companions keep unit scale for Jolt stability.
        if catalog_spec(off.asset).is_collidable() {
            scale = [1.0, 1.0, 1.0];
        }
        out.push(CatalogPlacement {
            asset: off.asset,
            pos_m,
            yaw_rad,
            rot_xz_rad: [0.0, 0.0],
            scale,
            node_name_override: None,
        });
    }
    out
}

/// Expand `offsets` into `(deterministic_node_name, CatalogPlacement)` pairs prefixed by `base_name`.
pub fn expand_companion_placements_named(
    base_name: &str,
    anchor_pos_m: [f32; 3],
    anchor_yaw_rad: f32,
    anchor_scale: [f32; 3],
    offsets: &[CompanionOffset],
) -> Vec<(String, CatalogPlacement)> {
    let placements = expand_companion_placements(anchor_pos_m, anchor_yaw_rad, anchor_scale, offsets);
    offsets
        .iter()
        .zip(placements)
        .enumerate()
        .map(|(idx, (off, pl))| {
            let name = if off.label.is_empty() {
                format!("{base_name}_{:02}", idx + 1)
            } else {
                format!("{base_name}_{}", off.label)
            };
            (name, pl)
        })
        .collect()
}

// ===========================================================================
// Exterior Building Shell & Street-Life Companion Decomposition Recipes
// ===========================================================================

/// 6 window flower boxes stripped from `neighborhood_house_{cream,yellow,blue,mint}` shells
/// (matches `mesh_cache::NEIGHBORHOOD_HOUSE_FLOWER_BOX_OFFSETS` with `window_flower_box` grounded at `y=0`, back flush at `z=0`).
pub const NEIGHBORHOOD_HOUSE_COMPANIONS: &[CompanionOffset] = &[
    CompanionOffset::new(CatalogAssetId::WindowFlowerBox, -3.05, 1.58, 4.35, 0.0, "FlowerBox01"),
    CompanionOffset::new(CatalogAssetId::WindowFlowerBox, 3.05, 1.58, 4.35, 0.0, "FlowerBox02"),
    CompanionOffset::new(CatalogAssetId::WindowFlowerBox, 4.95, 1.58, 1.85, FRAC_PI_2, "FlowerBox03"),
    CompanionOffset::new(CatalogAssetId::WindowFlowerBox, 4.95, 1.58, -1.85, FRAC_PI_2, "FlowerBox04"),
    CompanionOffset::new(CatalogAssetId::WindowFlowerBox, -4.95, 1.58, 2.15, -FRAC_PI_2, "FlowerBox05"),
    CompanionOffset::new(CatalogAssetId::WindowFlowerBox, -4.95, 1.58, -2.15, -FRAC_PI_2, "FlowerBox06"),
];

/// 6 window flower boxes stripped from `suburban_house_{yellow,blue,mint}` landmark shells.
pub const SUBURBAN_HOUSE_COMPANIONS: &[CompanionOffset] = &[
    CompanionOffset::new(CatalogAssetId::WindowFlowerBox, -3.15, 1.265, 4.645, 0.0, "FlowerBox01"),
    CompanionOffset::new(CatalogAssetId::WindowFlowerBox, 3.15, 1.265, 4.645, 0.0, "FlowerBox02"),
    CompanionOffset::new(CatalogAssetId::WindowFlowerBox, 5.395, 1.29, 2.10, FRAC_PI_2, "FlowerBox03"),
    CompanionOffset::new(CatalogAssetId::WindowFlowerBox, 5.395, 1.29, -2.10, FRAC_PI_2, "FlowerBox04"),
    CompanionOffset::new(CatalogAssetId::WindowFlowerBox, -5.395, 1.315, 2.20, -FRAC_PI_2, "FlowerBox05"),
    CompanionOffset::new(CatalogAssetId::WindowFlowerBox, -5.395, 1.315, -2.20, -FRAC_PI_2, "FlowerBox06"),
];

/// 2 window flower boxes stripped from `log_cabin` shells.
pub const LOG_CABIN_COMPANIONS: &[CompanionOffset] = &[
    CompanionOffset::new(CatalogAssetId::WindowFlowerBox, -2.45, 1.165, 3.595, 0.0, "FlowerBox01"),
    CompanionOffset::new(CatalogAssetId::WindowFlowerBox, 2.45, 1.165, 3.595, 0.0, "FlowerBox02"),
];

/// Storefront planters, menu plaque, wall sign, and awning stripped from `strip_shop_*` shells.
pub const STRIP_SHOP_COMPANIONS: &[CompanionOffset] = &[
    CompanionOffset::new(CatalogAssetId::FlowerPlanter, -3.15, 0.0, 6.545, 0.0, "DoorPlanterLeft"),
    CompanionOffset::new(CatalogAssetId::FlowerPlanter, 3.15, 0.0, 6.545, 0.0, "DoorPlanterRight"),
    CompanionOffset::new(CatalogAssetId::ShopMenuPlaque, -3.02, 2.05, 5.975, 0.0, "MenuPlaque"),
    CompanionOffset::new(CatalogAssetId::ShopNameplateSign, 3.22, 2.25, 5.975, 0.0, "NameplateSign"),
    CompanionOffset::new(CatalogAssetId::AwningStripedShop, 0.0, 3.92, 5.925, 0.0, "StorefrontAwning"),
];

/// Detached grain silo sibling for `farm_shed` (replaces fused `farm_silo_shed`).
pub const FARM_SHED_SILO_COMPANIONS: &[CompanionOffset] = &[
    CompanionOffset::new(CatalogAssetId::FarmSilo, 5.05, 0.0, -0.40, 0.0, "FarmSilo"),
];

/// Decomposed outdoor `cafe_umbrella_table` -> bistro table + patio umbrella + 2 stools.
pub const OUTDOOR_CAFE_TABLE_RECIPE: &[CompanionOffset] = &[
    CompanionOffset::new(CatalogAssetId::CafeBistroTable, 0.0, 0.0, 0.0, 0.0, "Table"),
    CompanionOffset::new(CatalogAssetId::CafePatioUmbrella, 0.0, 0.0, 0.0, 0.0, "Umbrella"),
    CompanionOffset::new(CatalogAssetId::CafeStool, -0.98, 0.0, 0.0, 0.0, "Stool01"),
    CompanionOffset::new(CatalogAssetId::CafeStool, 0.98, 0.0, 0.0, 0.0, "Stool02"),
];

/// Decomposed `market_stall` -> empty stall + 4 display jars + 1 produce crate on counter.
pub const MARKET_STALL_RECIPE: &[CompanionOffset] = &[
    CompanionOffset::new(CatalogAssetId::MarketStall, 0.0, 0.0, 0.0, 0.0, "Stall"),
    CompanionOffset::new(CatalogAssetId::MarketDisplayJarCoral, -1.12, 1.17, 0.42, 0.0, "Jar01"),
    CompanionOffset::new(CatalogAssetId::MarketDisplayJarGold, -0.78, 1.17, 0.42, 0.0, "Jar02"),
    CompanionOffset::new(CatalogAssetId::MarketDisplayJarCoral, 0.86, 1.17, 0.42, 0.0, "Jar03"),
    CompanionOffset::new(CatalogAssetId::MarketDisplayJarGold, 1.16, 1.17, 0.42, 0.0, "Jar04"),
    CompanionOffset::new(CatalogAssetId::MarketDisplayCrate, 0.0, 1.17, 0.28, 0.0, "DisplayCrate"),
];

/// Decomposed `hay_wagon` -> empty farm wagon + 3 stacked static hay bales.
pub const HAY_WAGON_RECIPE: &[CompanionOffset] = &[
    CompanionOffset::new(CatalogAssetId::FarmWagon, 0.0, 0.0, 0.0, 0.0, "Wagon"),
    CompanionOffset::new(CatalogAssetId::HayBaleBlock, 0.0, 1.01, -0.80, 0.0, "HayBale01"),
    CompanionOffset::new(CatalogAssetId::HayBaleBlock, 0.0, 1.01, 1.25, 0.0, "HayBale02"),
    CompanionOffset::new(CatalogAssetId::HayBaleBlockSmall, 0.0, 1.95, -0.10, 0.0, "HayBale03"),
];

/// Decomposed `rail_station` -> platform + shelter canopy + overhead lantern strip.
pub const RAIL_STATION_RECIPE: &[CompanionOffset] = &[
    CompanionOffset::new(CatalogAssetId::RailStationPlatform, 0.0, 0.0, 0.0, 0.0, "Platform"),
    CompanionOffset::new(CatalogAssetId::RailStationCanopy, 0.0, 0.0, 0.0, 0.0, "Canopy"),
    CompanionOffset::new(CatalogAssetId::RailStationLantern, 0.10, 3.85, 0.0, 0.0, "Lantern"),
];

/// Decomposed `tree_apple` -> `tree_oak` + 6 hanging apples at `OAK_APPLE_OFFSETS_M`.
pub const APPLE_TREE_RECIPE: &[CompanionOffset] = &[
    CompanionOffset::new(CatalogAssetId::TreeOak, 0.0, 0.0, 0.0, 0.0, "Oak"),
    CompanionOffset::new(CatalogAssetId::HangingApple, 3.52, 4.62, 0.72, 0.0, "Apple01"),
    CompanionOffset::new(CatalogAssetId::HangingApple, -3.48, 4.78, 0.80, 0.0, "Apple02"),
    CompanionOffset::new(CatalogAssetId::HangingApple, 0.18, 4.44, 3.22, 0.0, "Apple03"),
    CompanionOffset::new(CatalogAssetId::HangingApple, 0.28, 4.54, -3.34, 0.0, "Apple04"),
    CompanionOffset::new(CatalogAssetId::HangingApple, -2.20, 6.32, -1.78, 0.0, "Apple05"),
    CompanionOffset::new(CatalogAssetId::HangingApple, 2.32, 6.26, -1.52, 0.0, "Apple06"),
];

/// Decomposed `campfire_ring` -> stone ring + glowing embers.
pub const CAMPFIRE_RECIPE: &[CompanionOffset] = &[
    CompanionOffset::new(CatalogAssetId::CampfireStoneRing, 0.0, 0.0, 0.0, 0.0, "StoneRing"),
    CompanionOffset::new(CatalogAssetId::CampfireEmbers, 0.0, 0.35, 0.0, 0.0, "Embers"),
];

/// Decomposed `log_pile` -> 2 timber chocks + 4 stacked milled timber logs.
pub const LOG_PILE_RECIPE: &[CompanionOffset] = &[
    CompanionOffset::new(CatalogAssetId::TimberChock, 0.0, 0.0, -1.40, 0.0, "Chock01"),
    CompanionOffset::new(CatalogAssetId::TimberChock, 0.0, 0.0, 1.40, 0.0, "Chock02"),
    CompanionOffset::new(CatalogAssetId::TimberLog, -0.85, 0.0, 0.0, 0.0, "Log01"),
    CompanionOffset::new(CatalogAssetId::TimberLog, 0.0, 0.0, 0.0, 0.0, "Log02"),
    CompanionOffset::new(CatalogAssetId::TimberLog, 0.85, 0.0, 0.0, 0.0, "Log03"),
    CompanionOffset::new(CatalogAssetId::TimberLog, -0.425, 0.68, 0.0, 0.0, "Log04"),
];

// ===========================================================================
// Interior Composite Furniture Decomposition Recipes (All 24 from furniture.rs)
// ===========================================================================

/// 1. `nightstand` -> nightstand + bedside `table_lamp`.
pub fn nightstand_recipe(wood_dark: bool) -> [CompanionOffset; 2] {
    let base = if wood_dark {
        CatalogAssetId::NightstandDark
    } else {
        CatalogAssetId::NightstandWood
    };
    [
        CompanionOffset::new(base, 0.0, 0.0, 0.0, 0.0, "Nightstand"),
        CompanionOffset::new(CatalogAssetId::TableLamp, -0.08, 0.60, -0.06, 0.0, "Lamp"),
    ]
}

/// 2. `dresser` -> dresser + wall mirror above.
pub fn dresser_recipe(wood_dark: bool) -> [CompanionOffset; 2] {
    let base = if wood_dark {
        CatalogAssetId::DresserDark
    } else {
        CatalogAssetId::DresserWood
    };
    [
        CompanionOffset::new(base, 0.0, 0.0, 0.0, 0.0, "Dresser"),
        CompanionOffset::new(CatalogAssetId::WallMirror, 0.0, 1.08, -0.21, 0.0, "Mirror"),
    ]
}

/// 3. `coffee_table` -> coffee table + book stack + brass serving tray.
pub fn coffee_table_recipe(luxury_marble: bool) -> [CompanionOffset; 3] {
    let table = if luxury_marble {
        CatalogAssetId::CoffeeTableMarble
    } else {
        CatalogAssetId::CoffeeTableWood
    };
    [
        CompanionOffset::new(table, 0.0, 0.0, 0.0, 0.0, "Table"),
        CompanionOffset::new(CatalogAssetId::BookStack, -0.26, 0.175, 0.02, 0.0, "Books"),
        CompanionOffset::new(CatalogAssetId::ServingTray, -0.28, 0.46, 0.0, 0.0, "Tray"),
    ]
}

/// 4. `tv_console` -> TV stand + flat-screen TV + twin bookshelf speakers.
pub fn tv_console_recipe(wood_dark: bool) -> [CompanionOffset; 4] {
    let stand = if wood_dark {
        CatalogAssetId::TvStandDark
    } else {
        CatalogAssetId::TvStandWood
    };
    [
        CompanionOffset::new(stand, 0.0, 0.0, 0.0, 0.0, "Stand"),
        CompanionOffset::new(CatalogAssetId::FlatScreenTv, 0.0, 0.58, -0.04, 0.0, "Tv"),
        CompanionOffset::new(CatalogAssetId::BookshelfSpeaker, -0.71, 0.58, 0.02, 0.0, "SpeakerL"),
        CompanionOffset::new(CatalogAssetId::BookshelfSpeaker, 0.71, 0.58, 0.02, 0.0, "SpeakerR"),
    ]
}

/// 5. `dining_table_set` -> dining table + 2 or 4 dining chairs + centerpiece bowl.
pub fn dining_table_recipe(four_seats: bool) -> Vec<CompanionOffset> {
    let table = if four_seats {
        CatalogAssetId::DiningTableLarge
    } else {
        CatalogAssetId::DiningTableSmall
    };
    let mut out = vec![
        CompanionOffset::new(table, 0.0, 0.0, 0.0, 0.0, "Table"),
        CompanionOffset::new(CatalogAssetId::CenterpieceBowl, 0.0, 0.775, 0.0, 0.0, "Bowl"),
    ];
    let chair_xs: &[f32] = if four_seats { &[-0.46, 0.46] } else { &[0.0] };
    let labels = ["Chair01", "Chair02", "Chair03", "Chair04"];
    let mut idx = 0usize;
    for &cx in chair_xs {
        // Chair at -0.62 sits on -Z facing +Z (yaw 0); chair at +0.62 sits on +Z facing -Z (yaw PI).
        out.push(CompanionOffset::new(
            CatalogAssetId::DiningChair,
            cx,
            0.0,
            -0.62,
            0.0,
            labels[idx],
        ));
        idx += 1;
        out.push(CompanionOffset::new(
            CatalogAssetId::DiningChair,
            cx,
            0.0,
            0.62,
            PI,
            labels[idx],
        ));
        idx += 1;
    }
    out
}

/// 6. `kitchen_counter_unit` -> modular atomic sink cabinet, base cabinet, stove, range hood,
/// wall cabinets, and microwave (or stainless seafood prep units).
pub fn kitchen_counter_recipe(
    has_sink: bool,
    has_stove: bool,
    is_seafood: bool,
    has_upper_cabinets: bool,
) -> Vec<CompanionOffset> {
    let mut out = Vec::with_capacity(6);
    if is_seafood {
        if has_sink {
            out.push(CompanionOffset::new(
                CatalogAssetId::StainlessSinkStation,
                -0.47,
                0.0,
                0.0,
                0.0,
                "SinkStation",
            ));
            out.push(CompanionOffset::new(
                CatalogAssetId::StainlessPrepCounter,
                0.37,
                0.0,
                0.0,
                0.0,
                "PrepCounter",
            ));
        } else {
            out.push(CompanionOffset::new(
                CatalogAssetId::StainlessPrepCounter,
                0.0,
                0.0,
                0.0,
                0.0,
                "PrepCounter",
            ));
        }
        return out;
    }

    if has_sink && has_stove {
        // Full 2.36 m residential kitchen run: sink (0.94 vis) + base (0.74 vis) + stove (0.68 vis).
        out.push(CompanionOffset::new(
            CatalogAssetId::KitchenSinkCabinet,
            -0.73,
            0.0,
            0.0,
            0.0,
            "SinkCabinet",
        ));
        out.push(CompanionOffset::new(
            CatalogAssetId::KitchenBaseCabinet,
            0.11,
            0.0,
            0.0,
            0.0,
            "BaseCabinet",
        ));
        out.push(CompanionOffset::new(
            CatalogAssetId::KitchenStove,
            0.82,
            0.0,
            0.0,
            0.0,
            "Stove",
        ));
        if has_upper_cabinets {
            out.push(CompanionOffset::new(
                CatalogAssetId::KitchenWallCabinet,
                -0.73,
                1.54,
                -0.34,
                0.0,
                "WallCabinet01",
            ));
            out.push(CompanionOffset::new(
                CatalogAssetId::RangeHood,
                0.82,
                1.56,
                -0.04,
                0.0,
                "RangeHood",
            ));
        }
    } else if has_sink {
        // Break-room 1.68 m counter run: sink (0.94 vis) + base (0.74 vis) + microwave + upper wall cabinets.
        out.push(CompanionOffset::new(
            CatalogAssetId::KitchenSinkCabinet,
            -0.37,
            0.0,
            0.0,
            0.0,
            "SinkCabinet",
        ));
        out.push(CompanionOffset::new(
            CatalogAssetId::KitchenBaseCabinet,
            0.47,
            0.0,
            0.0,
            0.0,
            "BaseCabinet",
        ));
        if has_upper_cabinets {
            out.push(CompanionOffset::new(
                CatalogAssetId::KitchenWallCabinet,
                -0.37,
                1.54,
                -0.34,
                0.0,
                "WallCabinet01",
            ));
            out.push(CompanionOffset::new(
                CatalogAssetId::Microwave,
                0.47,
                0.90,
                -0.06,
                0.0,
                "Microwave",
            ));
        }
    } else if has_stove {
        // Compact cabin stove + prep cabinet (1.42 m visual run).
        out.push(CompanionOffset::new(
            CatalogAssetId::KitchenBaseCabinet,
            -0.35,
            0.0,
            0.0,
            0.0,
            "BaseCabinet",
        ));
        out.push(CompanionOffset::new(
            CatalogAssetId::KitchenStove,
            0.36,
            0.0,
            0.0,
            0.0,
            "Stove",
        ));
    } else {
        out.push(CompanionOffset::new(
            CatalogAssetId::KitchenBaseCabinet,
            0.0,
            0.0,
            0.0,
            0.0,
            "BaseCabinet",
        ));
    }
    out
}

/// 7. `bathroom_vanity` -> vanity cabinet + wall mirror + vanity light bar.
pub const BATHROOM_VANITY_RECIPE: &[CompanionOffset] = &[
    CompanionOffset::new(CatalogAssetId::BathroomVanity, 0.0, 0.0, 0.0, 0.0, "Vanity"),
    CompanionOffset::new(CatalogAssetId::WallMirror, 0.0, 1.10, -0.22, 0.0, "Mirror"),
    CompanionOffset::new(CatalogAssetId::VanityLightBar, 0.0, 1.96, -0.21, 0.0, "LightBar"),
];

/// 8. `hearth_fireplace` -> stone hearth + mantel landscape painting.
pub const HEARTH_FIREPLACE_RECIPE: &[CompanionOffset] = &[
    CompanionOffset::new(CatalogAssetId::HearthFireplace, 0.0, 0.0, 0.0, 0.0, "Hearth"),
    CompanionOffset::new(CatalogAssetId::WallArtLandscape02, 0.0, 1.91, 0.21, 0.0, "MantelArt"),
];

/// 9. `retail_shelf_aisle` -> double-sided gondola + 2 outward endcaps (or single wall shelf).
pub fn retail_aisle_recipe(double_sided: bool) -> Vec<CompanionOffset> {
    if double_sided {
        vec![
            CompanionOffset::new(CatalogAssetId::RetailGondola, 0.0, 0.0, 0.0, 0.0, "Gondola"),
            CompanionOffset::new(
                CatalogAssetId::RetailEndcap,
                -1.25,
                0.0,
                0.0,
                -FRAC_PI_2,
                "EndcapWest",
            ),
            CompanionOffset::new(
                CatalogAssetId::RetailEndcap,
                1.25,
                0.0,
                0.0,
                FRAC_PI_2,
                "EndcapEast",
            ),
        ]
    } else {
        vec![CompanionOffset::new(
            CatalogAssetId::RetailWallShelf,
            0.0,
            0.0,
            0.0,
            0.0,
            "WallShelf",
        )]
    }
}

/// 10. `checkout_counter` -> counter unit + POS cash register.
pub fn checkout_counter_recipe(counter_asset: CatalogAssetId) -> [CompanionOffset; 2] {
    let reg_x = match counter_asset {
        CatalogAssetId::CheckoutCounterGrocery | CatalogAssetId::CheckoutCounterYellow => -0.58,
        _ => -0.53,
    };
    [
        CompanionOffset::new(counter_asset, 0.0, 0.0, 0.0, 0.0, "Counter"),
        CompanionOffset::new(CatalogAssetId::PosRegister, reg_x, 0.94, -0.14, 0.0, "PosRegister"),
    ]
}

/// 11. `cafe_service_bar` -> cafe counter + pastry display case + commercial espresso machine.
pub const CAFE_SERVICE_BAR_RECIPE: &[CompanionOffset] = &[
    CompanionOffset::new(CatalogAssetId::CafeCounter, 0.0, 0.0, 0.0, 0.0, "Counter"),
    CompanionOffset::new(CatalogAssetId::PastryDisplayCase, -0.58, 0.98, 0.06, 0.0, "PastryCase"),
    CompanionOffset::new(CatalogAssetId::EspressoMachine, 0.60, 0.98, -0.08, 0.0, "Espresso"),
];

/// 12. `cafe_table` (indoor) -> bistro table + 2 facing bistro chairs + tabletop menu tent.
pub fn bistro_table_recipe(marble_top: bool) -> [CompanionOffset; 4] {
    let table = if marble_top {
        CatalogAssetId::BistroTableMarble
    } else {
        CatalogAssetId::BistroTableWood
    };
    [
        CompanionOffset::new(table, 0.0, 0.0, 0.0, 0.0, "Table"),
        CompanionOffset::new(CatalogAssetId::BistroChair, -0.66, 0.0, 0.0, FRAC_PI_2, "ChairL"),
        CompanionOffset::new(CatalogAssetId::BistroChair, 0.66, 0.0, 0.0, -FRAC_PI_2, "ChairR"),
        CompanionOffset::new(CatalogAssetId::TableMenuTent, 0.24, 0.775, -0.14, 0.0, "MenuTent"),
    ]
}

/// 13. `boutique_display_table` -> display table + 3 folded apparel stacks.
pub const BOUTIQUE_DISPLAY_RECIPE: &[CompanionOffset] = &[
    CompanionOffset::new(CatalogAssetId::BoutiqueDisplayTable, 0.0, 0.0, 0.0, 0.0, "DisplayTable"),
    CompanionOffset::new(CatalogAssetId::FoldedApparelStackRed, -0.52, 0.91, -0.06, 0.0, "Apparel01"),
    CompanionOffset::new(CatalogAssetId::FoldedApparelStackBlue, -0.20, 0.91, -0.06, 0.0, "Apparel02"),
    CompanionOffset::new(CatalogAssetId::FoldedApparelStackMint, 0.18, 0.79, 0.16, 0.0, "Apparel03"),
];

/// 14. `office_desk_station` -> office desk + swivel chair + 2 angled monitors + keyboard/mouse + lamp.
pub fn office_desk_station_recipe(wood_dark: bool) -> [CompanionOffset; 6] {
    let desk = if wood_dark {
        CatalogAssetId::OfficeDeskDark
    } else {
        CatalogAssetId::OfficeDeskWainscot
    };
    [
        CompanionOffset::new(desk, 0.0, 0.0, 0.0, 0.0, "Desk"),
        CompanionOffset::new(CatalogAssetId::OfficeChair, 0.0, 0.0, 0.60, PI, "Chair"),
        CompanionOffset::new(CatalogAssetId::ComputerMonitor, -0.29, 0.76, -0.22, 0.18, "MonitorL"),
        CompanionOffset::new(CatalogAssetId::ComputerMonitor, 0.29, 0.76, -0.22, -0.18, "MonitorR"),
        CompanionOffset::new(CatalogAssetId::KeyboardMouseSet, 0.0, 0.76, 0.12, 0.0, "KeyboardMouse"),
        CompanionOffset::new(CatalogAssetId::DeskLamp, -0.62, 0.76, 0.10, 0.0, "DeskLamp"),
    ]
}

/// 15. `conference_table` -> medium (4 chairs) or large (6 chairs) conference table + swivel chairs.
pub fn conference_table_recipe(large: bool) -> Vec<CompanionOffset> {
    let table = if large {
        CatalogAssetId::ConferenceTableLarge
    } else {
        CatalogAssetId::ConferenceTableMedium
    };
    let chair_xs: &[f32] = if large {
        &[-0.78, 0.0, 0.78]
    } else {
        &[-0.55, 0.55]
    };
    let labels = ["Chair01", "Chair02", "Chair03", "Chair04", "Chair05", "Chair06"];
    let mut out = vec![CompanionOffset::new(table, 0.0, 0.0, 0.0, 0.0, "Table")];
    let mut idx = 0usize;
    for &ox in chair_xs {
        out.push(CompanionOffset::new(
            CatalogAssetId::OfficeChair,
            ox,
            0.0,
            -0.68,
            0.0,
            labels[idx],
        ));
        idx += 1;
        out.push(CompanionOffset::new(
            CatalogAssetId::OfficeChair,
            ox,
            0.0,
            0.68,
            PI,
            labels[idx],
        ));
        idx += 1;
    }
    out
}

/// 16. `reception_desk` -> reception desk + dual staff monitors facing staff (-Z).
pub fn reception_desk_recipe(grand: bool) -> [CompanionOffset; 3] {
    let desk = if grand {
        CatalogAssetId::ReceptionDeskGrand
    } else {
        CatalogAssetId::ReceptionDeskStandard
    };
    [
        CompanionOffset::new(desk, 0.0, 0.0, 0.0, 0.0, "Desk"),
        CompanionOffset::new(CatalogAssetId::ComputerMonitor, -0.30, 0.94, -0.18, PI, "MonitorL"),
        CompanionOffset::new(CatalogAssetId::ComputerMonitor, 0.30, 0.94, -0.18, PI, "MonitorR"),
    ]
}

/// 17. `elevator_bank` -> 2 adjacent `elevator_door` units + central brass `elevator_call_panel`.
pub const ELEVATOR_BANK_RECIPE: &[CompanionOffset] = &[
    CompanionOffset::new(CatalogAssetId::ElevatorDoor, -1.04, 0.0, 0.0, 0.0, "ShaftL"),
    CompanionOffset::new(CatalogAssetId::ElevatorDoor, 1.04, 0.0, 0.0, 0.0, "ShaftR"),
    CompanionOffset::new(CatalogAssetId::ElevatorCallPanel, 0.0, 1.23, 0.18, 0.0, "CallPanel"),
];

/// 18. `storage_rack` -> open rack frame + 3 cardboard boxes + 2 wooden crates + 1 steel drum.
pub const STORAGE_RACK_RECIPE: &[CompanionOffset] = &[
    CompanionOffset::new(CatalogAssetId::StorageRack, 0.0, 0.0, 0.0, 0.0, "Rack"),
    CompanionOffset::new(CatalogAssetId::StorageBoxCardboard, -0.47, 0.23, 0.02, 0.0, "Box01"),
    CompanionOffset::new(CatalogAssetId::StorageCrateWood, 0.18, 0.23, -0.02, 0.14, "Crate01"),
    CompanionOffset::new(CatalogAssetId::StorageDrumSteel, 0.63, 0.23, 0.0, 0.0, "Drum01"),
    CompanionOffset::new(CatalogAssetId::StorageBoxCardboard, -0.32, 0.87, 0.0, 0.0, "Box02"),
    CompanionOffset::new(CatalogAssetId::StorageBoxCardboard, 0.40, 0.87, 0.02, -0.10, "Box03"),
    CompanionOffset::new(CatalogAssetId::StorageCrateWood, 0.40, 1.51, 0.0, 0.0, "Crate02"),
];

/// 19. `locker_bank` -> `count` individual side-by-side `gym_locker` units (`0.52 m` pitch).
pub fn locker_bank_recipe(count: usize) -> Vec<CompanionOffset> {
    let n = count.clamp(1, 6);
    const PITCH_M: f32 = 0.52;
    const LABELS: [&str; 6] = [
        "Locker01", "Locker02", "Locker03", "Locker04", "Locker05", "Locker06",
    ];
    let total_w = n as f32 * PITCH_M;
    (0..n)
        .map(|i| {
            let x = -total_w * 0.5 + (i as f32 + 0.5) * PITCH_M;
            CompanionOffset::new(CatalogAssetId::GymLocker, x, 0.0, 0.0, 0.0, LABELS[i])
        })
        .collect()
}

/// 20. `dressing_vanity` -> vanity table + Hollywood lighted mirror + velvet vanity stool.
pub const DRESSING_VANITY_RECIPE: &[CompanionOffset] = &[
    CompanionOffset::new(CatalogAssetId::VanityTable, 0.0, 0.0, 0.0, 0.0, "Table"),
    CompanionOffset::new(CatalogAssetId::HollywoodMirror, 0.0, 0.84, -0.25, 0.0, "Mirror"),
    CompanionOffset::new(CatalogAssetId::VanityStool, 0.0, 0.0, 0.56, 0.0, "Stool"),
];

/// 21. `livestock_stall` -> timber stall pen + hay manger + water bucket.
pub const LIVESTOCK_STALL_RECIPE: &[CompanionOffset] = &[
    CompanionOffset::new(CatalogAssetId::LivestockStall, 0.0, 0.0, 0.0, 0.0, "Stall"),
    CompanionOffset::new(CatalogAssetId::HayManger, -0.22, 0.0, -0.86, 0.0, "HayManger"),
    CompanionOffset::new(CatalogAssetId::WaterBucket, 0.92, 0.0, -0.86, 0.0, "WaterBucket"),
];

/// 22. `workbench` -> industrial workbench + bench vise + red toolbox.
pub const WORKBENCH_RECIPE: &[CompanionOffset] = &[
    CompanionOffset::new(CatalogAssetId::Workbench, 0.0, 0.0, 0.0, 0.0, "Bench"),
    CompanionOffset::new(CatalogAssetId::BenchVise, -0.72, 0.89, 0.26, 0.0, "Vise"),
    CompanionOffset::new(CatalogAssetId::ToolboxRed, 0.52, 0.89, -0.14, 0.0, "Toolbox"),
];

/// 23. `kayak_rack` -> timber rack + lower yellow kayak + upper coral kayak.
pub const KAYAK_RACK_RECIPE: &[CompanionOffset] = &[
    CompanionOffset::new(CatalogAssetId::KayakRack, 0.0, 0.0, 0.0, 0.0, "Rack"),
    CompanionOffset::new(CatalogAssetId::StoredKayakYellow, 0.0, 0.54, 0.0, 0.0, "KayakYellow"),
    CompanionOffset::new(CatalogAssetId::StoredKayakCoral, 0.0, 1.18, 0.0, 0.0, "KayakCoral"),
];

/// 24. `potting_bench` -> wooden potting bench + 2 terracotta potted plants + watering can.
pub const POTTING_BENCH_RECIPE: &[CompanionOffset] = &[
    CompanionOffset::new(CatalogAssetId::PottingBench, 0.0, 0.0, 0.0, 0.0, "Bench"),
    CompanionOffset::new(CatalogAssetId::TerracottaPotPlant, -0.54, 0.86, -0.10, 0.0, "Pot01"),
    CompanionOffset::new(CatalogAssetId::TerracottaPotPlant, 0.54, 0.86, -0.10, 0.0, "Pot02"),
    CompanionOffset::new(CatalogAssetId::WateringCan, 0.14, 0.86, 0.18, 0.0, "WateringCan"),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::mesh_batch::rotate_yxz;

    fn assert_all_recipes_valid(name: &str, offsets: &[CompanionOffset]) {
        assert!(!offsets.is_empty(), "Recipe '{name}' is empty");
        for off in offsets {
            assert!(
                off.local_pos_m.iter().all(|v| v.is_finite())
                    && off.local_yaw_rad.is_finite()
                    && off.local_scale.iter().all(|v| v.is_finite() && *v > 0.0),
                "Non-finite transform in recipe '{name}' ({:?})",
                off.asset
            );
            if catalog_spec(off.asset).is_collidable() {
                for s in off.local_scale {
                    assert!(
                        (s - 1.0).abs() <= 1e-4,
                        "Collidable companion {:?} in recipe '{name}' must have unit local_scale, got {:?}",
                        off.asset,
                        off.local_scale
                    );
                }
            }
        }
    }

    #[test]
    fn compose_anchor_transform_matches_godot_yxz_yaw() {
        let anchor_pos = [12.5_f32, 3.25, -8.0];
        let local = [1.8_f32, 0.76, -0.65];

        for yaw in [0.0_f32, FRAC_PI_2, PI, -FRAC_PI_2, 0.73] {
            let (world_pos, world_yaw, world_scale) = compose_anchor_transform(
                anchor_pos,
                yaw,
                [1.0, 1.0, 1.0],
                local,
                0.25,
                [1.0, 1.0, 1.0],
            );
            let rotated = rotate_yxz([0.0, yaw, 0.0], local);
            for k in 0..3 {
                let expected = anchor_pos[k] + rotated[k];
                assert!(
                    (world_pos[k] - expected).abs() < 1e-5,
                    "yaw={yaw} axis={k}: got={} expected={expected}",
                    world_pos[k]
                );
            }
            assert!((world_yaw - (yaw + 0.25)).abs() < 1e-5);
            assert_eq!(world_scale, [1.0, 1.0, 1.0]);
        }
    }

    #[test]
    fn all_exterior_and_interior_decomposition_recipes_are_valid() {
        assert_all_recipes_valid("neighborhood_house", NEIGHBORHOOD_HOUSE_COMPANIONS);
        assert_all_recipes_valid("suburban_house", SUBURBAN_HOUSE_COMPANIONS);
        assert_all_recipes_valid("log_cabin", LOG_CABIN_COMPANIONS);
        assert_all_recipes_valid("strip_shop", STRIP_SHOP_COMPANIONS);
        assert_all_recipes_valid("farm_shed_silo", FARM_SHED_SILO_COMPANIONS);
        assert_all_recipes_valid("outdoor_cafe", OUTDOOR_CAFE_TABLE_RECIPE);
        assert_all_recipes_valid("market_stall", MARKET_STALL_RECIPE);
        assert_all_recipes_valid("hay_wagon", HAY_WAGON_RECIPE);
        assert_all_recipes_valid("rail_station", RAIL_STATION_RECIPE);
        assert_all_recipes_valid("apple_tree", APPLE_TREE_RECIPE);
        assert_all_recipes_valid("campfire", CAMPFIRE_RECIPE);
        assert_all_recipes_valid("log_pile", LOG_PILE_RECIPE);

        assert_all_recipes_valid("nightstand", &nightstand_recipe(false));
        assert_all_recipes_valid("dresser", &dresser_recipe(true));
        assert_all_recipes_valid("coffee_table", &coffee_table_recipe(false));
        assert_all_recipes_valid("tv_console", &tv_console_recipe(false));
        assert_all_recipes_valid("dining_2", &dining_table_recipe(false));
        assert_all_recipes_valid("dining_4", &dining_table_recipe(true));
        assert_all_recipes_valid("kitchen_full", &kitchen_counter_recipe(true, true, false, true));
        assert_all_recipes_valid("kitchen_break", &kitchen_counter_recipe(true, false, false, true));
        assert_all_recipes_valid("kitchen_seafood", &kitchen_counter_recipe(true, false, true, false));
        assert_all_recipes_valid("bathroom_vanity", BATHROOM_VANITY_RECIPE);
        assert_all_recipes_valid("hearth_fireplace", HEARTH_FIREPLACE_RECIPE);
        assert_all_recipes_valid("retail_double", &retail_aisle_recipe(true));
        assert_all_recipes_valid("retail_wall", &retail_aisle_recipe(false));
        assert_all_recipes_valid(
            "checkout",
            &checkout_counter_recipe(CatalogAssetId::CheckoutCounterGrocery),
        );
        assert_all_recipes_valid("cafe_service_bar", CAFE_SERVICE_BAR_RECIPE);
        assert_all_recipes_valid("bistro_table", &bistro_table_recipe(true));
        assert_all_recipes_valid("boutique_display", BOUTIQUE_DISPLAY_RECIPE);
        assert_all_recipes_valid("office_desk_station", &office_desk_station_recipe(false));
        assert_all_recipes_valid("conference_med", &conference_table_recipe(false));
        assert_all_recipes_valid("conference_large", &conference_table_recipe(true));
        assert_all_recipes_valid("reception_std", &reception_desk_recipe(false));
        assert_all_recipes_valid("reception_grand", &reception_desk_recipe(true));
        assert_all_recipes_valid("elevator_bank", ELEVATOR_BANK_RECIPE);
        assert_all_recipes_valid("storage_rack", STORAGE_RACK_RECIPE);
        assert_all_recipes_valid("locker_bank_5", &locker_bank_recipe(5));
        assert_all_recipes_valid("dressing_vanity", DRESSING_VANITY_RECIPE);
        assert_all_recipes_valid("livestock_stall", LIVESTOCK_STALL_RECIPE);
        assert_all_recipes_valid("workbench", WORKBENCH_RECIPE);
        assert_all_recipes_valid("kayak_rack", KAYAK_RACK_RECIPE);
        assert_all_recipes_valid("potting_bench", POTTING_BENCH_RECIPE);
    }

    #[test]
    fn key_decompositions_preserve_exact_world_positions_and_names() {
        // FarmShed + FarmSilo rotated +90 deg around (100, 2, -50).
        let named = expand_companion_placements_named(
            "FarmShed_01",
            [100.0, 2.0, -50.0],
            FRAC_PI_2,
            [1.0, 1.0, 1.0],
            FARM_SHED_SILO_COMPANIONS,
        );
        assert_eq!(named.len(), 1);
        assert_eq!(named[0].0, "FarmShed_01_FarmSilo");
        assert_eq!(named[0].1.asset, CatalogAssetId::FarmSilo);
        // Local (5.05, 0, -0.40) rotated +PI/2 -> (-0.40, 0, -5.05).
        assert!((named[0].1.pos_m[0] - 99.60).abs() < 1e-4);
        assert!((named[0].1.pos_m[1] - 2.0).abs() < 1e-4);
        assert!((named[0].1.pos_m[2] - (-55.05)).abs() < 1e-4);
        assert!(named[0].1.has_unit_scale());

        // Office desk station emits 6 independent atomic items.
        let desk_items = expand_companion_placements(
            [1.0, 0.0, -2.0],
            PI,
            [1.0, 1.0, 1.0],
            &office_desk_station_recipe(false),
        );
        assert_eq!(desk_items.len(), 6);
        assert_eq!(desk_items[0].asset, CatalogAssetId::OfficeDeskWainscot);
        assert_eq!(desk_items[1].asset, CatalogAssetId::OfficeChair);
        assert!((desk_items[1].pos_m[2] - (-2.60)).abs() < 1e-4);

        // Dining 4-seat emits table + bowl + 4 chairs = 6 items.
        let dining_items = expand_companion_placements(
            [0.0, 0.0, 0.0],
            0.0,
            [1.0, 1.0, 1.0],
            &dining_table_recipe(true),
        );
        assert_eq!(dining_items.len(), 6);
        assert_eq!(dining_items[0].asset, CatalogAssetId::DiningTableLarge);
    }

    fn overlap_depth_3d(a_min: [f32; 3], a_max: [f32; 3], b_min: [f32; 3], b_max: [f32; 3]) -> f32 {
        let ox = a_max[0].min(b_max[0]) - a_min[0].max(b_min[0]);
        let oy = a_max[1].min(b_max[1]) - a_min[1].max(b_min[1]);
        let oz = a_max[2].min(b_max[2]) - a_min[2].max(b_min[2]);
        ox.min(oy).min(oz)
    }

    fn assert_no_collider_self_interpenetration(
        name: &str,
        offsets: &[CompanionOffset],
        allowed_pairs: &[(CatalogAssetId, CatalogAssetId)],
    ) {
        let expanded = expand_companion_placements([0.0, 0.0, 0.0], 0.0, [1.0, 1.0, 1.0], offsets);
        for i in 0..expanded.len() {
            for j in (i + 1)..expanded.len() {
                let (ai, aj) = (expanded[i].asset, expanded[j].asset);
                if allowed_pairs
                    .iter()
                    .any(|&(p, q)| (p == ai && q == aj) || (p == aj && q == ai))
                {
                    continue;
                }
                for ca in expanded[i].world_colliders() {
                    for cb in expanded[j].world_colliders() {
                        let depth = overlap_depth_3d(ca.min_m, ca.max_m, cb.min_m, cb.max_m);
                        assert!(
                            depth <= 0.01,
                            "Recipe '{name}': collider self-interpenetration {depth:.4} m between {:?} and {:?}",
                            ai, aj
                        );
                    }
                }
            }
        }
    }

    fn assert_no_non_supporting_visual_overlap(
        name: &str,
        offsets: &[CompanionOffset],
        allowed_pairs: &[(CatalogAssetId, CatalogAssetId)],
    ) {
        let expanded = expand_companion_placements([0.0, 0.0, 0.0], 0.0, [1.0, 1.0, 1.0], offsets);
        for i in 0..expanded.len() {
            let (amin, amax) = expanded[i].world_aabb();
            for j in (i + 1)..expanded.len() {
                let (ai, aj) = (expanded[i].asset, expanded[j].asset);
                if allowed_pairs
                    .iter()
                    .any(|&(p, q)| (p == ai && q == aj) || (p == aj && q == ai))
                {
                    continue;
                }
                let (bmin, bmax) = expanded[j].world_aabb();
                // Allow resting-on-top contact where either item starts at or above the other's top (-1 cm).
                if amin[1] >= bmax[1] - 0.01 || bmin[1] >= amax[1] - 0.01 {
                    continue;
                }
                let depth = overlap_depth_3d(amin, amax, bmin, bmax);
                assert!(
                    depth <= 0.01,
                    "Recipe '{name}': visual overlap {depth:.4} m between {:?} ({amin:?}..{amax:?}) and {:?} ({bmin:?}..{bmax:?})",
                    ai, aj
                );
            }
        }
    }

    #[test]
    fn all_interior_and_exterior_recipes_have_zero_unexpected_interpenetration() {
        let interior_cases: Vec<(&str, Vec<CompanionOffset>, Vec<(CatalogAssetId, CatalogAssetId)>)> = vec![
            ("nightstand_light", nightstand_recipe(false).to_vec(), vec![]),
            ("nightstand_dark", nightstand_recipe(true).to_vec(), vec![]),
            ("dresser_light", dresser_recipe(false).to_vec(), vec![]),
            ("dresser_dark", dresser_recipe(true).to_vec(), vec![]),
            // BookStack intentionally sits on lower shelf inside CoffeeTable outer bounds.
            ("coffee_table_wood", coffee_table_recipe(false).to_vec(), vec![(CatalogAssetId::CoffeeTableWood, CatalogAssetId::BookStack)]),
            ("coffee_table_marble", coffee_table_recipe(true).to_vec(), vec![(CatalogAssetId::CoffeeTableMarble, CatalogAssetId::BookStack)]),
            ("tv_console_light", tv_console_recipe(false).to_vec(), vec![]),
            ("tv_console_dark", tv_console_recipe(true).to_vec(), vec![]),
            // Chairs intentionally tuck under table overhang (zero collider overlap!).
            ("dining_2", dining_table_recipe(false), vec![(CatalogAssetId::DiningTableSmall, CatalogAssetId::DiningChair)]),
            ("dining_4", dining_table_recipe(true), vec![(CatalogAssetId::DiningTableLarge, CatalogAssetId::DiningChair)]),
            ("kitchen_full", kitchen_counter_recipe(true, true, false, true), vec![]),
            // Microwave sits flush at counter top inside BaseCabinet backsplash height.
            ("kitchen_break", kitchen_counter_recipe(true, false, false, true), vec![(CatalogAssetId::KitchenBaseCabinet, CatalogAssetId::Microwave)]),
            ("kitchen_seafood_sink", kitchen_counter_recipe(true, false, true, false), vec![]),
            ("kitchen_seafood_prep", kitchen_counter_recipe(false, false, true, false), vec![]),
            ("kitchen_stove", kitchen_counter_recipe(false, true, false, false), vec![]),
            ("bathroom_vanity", BATHROOM_VANITY_RECIPE.to_vec(), vec![]),
            // Mantel painting hangs on the stone chimney breast.
            ("hearth_fireplace", HEARTH_FIREPLACE_RECIPE.to_vec(), vec![(CatalogAssetId::HearthFireplace, CatalogAssetId::WallArtLandscape02)]),
            ("retail_double", retail_aisle_recipe(true), vec![]),
            ("retail_wall", retail_aisle_recipe(false), vec![]),
            // PosRegister sits behind raised checkout transaction hood envelope.
            ("checkout_grocery", checkout_counter_recipe(CatalogAssetId::CheckoutCounterGrocery).to_vec(), vec![(CatalogAssetId::CheckoutCounterGrocery, CatalogAssetId::PosRegister)]),
            ("checkout_wood", checkout_counter_recipe(CatalogAssetId::CheckoutCounterWood).to_vec(), vec![(CatalogAssetId::CheckoutCounterWood, CatalogAssetId::PosRegister)]),
            ("checkout_marble", checkout_counter_recipe(CatalogAssetId::CheckoutCounterMarble).to_vec(), vec![(CatalogAssetId::CheckoutCounterMarble, CatalogAssetId::PosRegister)]),
            ("checkout_coral", checkout_counter_recipe(CatalogAssetId::CheckoutCounterCoral).to_vec(), vec![(CatalogAssetId::CheckoutCounterCoral, CatalogAssetId::PosRegister)]),
            ("checkout_yellow", checkout_counter_recipe(CatalogAssetId::CheckoutCounterYellow).to_vec(), vec![(CatalogAssetId::CheckoutCounterYellow, CatalogAssetId::PosRegister)]),
            ("cafe_service_bar", CAFE_SERVICE_BAR_RECIPE.to_vec(), vec![]),
            ("bistro_marble", bistro_table_recipe(true).to_vec(), vec![(CatalogAssetId::BistroTableMarble, CatalogAssetId::BistroChair)]),
            ("bistro_wood", bistro_table_recipe(false).to_vec(), vec![(CatalogAssetId::BistroTableWood, CatalogAssetId::BistroChair)]),
            // Apparel03 sits on lower table tier inside riser max_y envelope.
            ("boutique_display", BOUTIQUE_DISPLAY_RECIPE.to_vec(), vec![(CatalogAssetId::BoutiqueDisplayTable, CatalogAssetId::FoldedApparelStackMint)]),
            ("office_desk_light", office_desk_station_recipe(false).to_vec(), vec![(CatalogAssetId::OfficeDeskWainscot, CatalogAssetId::OfficeChair)]),
            ("office_desk_dark", office_desk_station_recipe(true).to_vec(), vec![(CatalogAssetId::OfficeDeskDark, CatalogAssetId::OfficeChair)]),
            ("conference_med", conference_table_recipe(false), vec![(CatalogAssetId::ConferenceTableMedium, CatalogAssetId::OfficeChair)]),
            ("conference_large", conference_table_recipe(true), vec![(CatalogAssetId::ConferenceTableLarge, CatalogAssetId::OfficeChair)]),
            // Monitors sit behind raised reception customer ledge.
            ("reception_std", reception_desk_recipe(false).to_vec(), vec![(CatalogAssetId::ReceptionDeskStandard, CatalogAssetId::ComputerMonitor)]),
            ("reception_grand", reception_desk_recipe(true).to_vec(), vec![(CatalogAssetId::ReceptionDeskGrand, CatalogAssetId::ComputerMonitor)]),
            ("elevator_bank", ELEVATOR_BANK_RECIPE.to_vec(), vec![]),
            // Storage items rest on shelves inside open rack envelope (zero sibling box/crate/drum overlap!).
            ("storage_rack", STORAGE_RACK_RECIPE.to_vec(), vec![
                (CatalogAssetId::StorageRack, CatalogAssetId::StorageBoxCardboard),
                (CatalogAssetId::StorageRack, CatalogAssetId::StorageCrateWood),
                (CatalogAssetId::StorageRack, CatalogAssetId::StorageDrumSteel),
            ]),
            ("locker_bank_1", locker_bank_recipe(1), vec![]),
            ("locker_bank_5", locker_bank_recipe(5), vec![]),
            ("locker_bank_6", locker_bank_recipe(6), vec![]),
            ("dressing_vanity", DRESSING_VANITY_RECIPE.to_vec(), vec![]),
            // HayManger and WaterBucket sit inside open stall pen; they must NOT overlap each other!
            ("livestock_stall", LIVESTOCK_STALL_RECIPE.to_vec(), vec![
                (CatalogAssetId::LivestockStall, CatalogAssetId::HayManger),
                (CatalogAssetId::LivestockStall, CatalogAssetId::WaterBucket),
            ]),
            // Vise and toolbox rest on desktop below Workbench overhead pegboard/light.
            ("workbench", WORKBENCH_RECIPE.to_vec(), vec![
                (CatalogAssetId::Workbench, CatalogAssetId::BenchVise),
                (CatalogAssetId::Workbench, CatalogAssetId::ToolboxRed),
            ]),
            // Kayaks rest horizontally on rack cradles inside outer uprights AABB.
            ("kayak_rack", KAYAK_RACK_RECIPE.to_vec(), vec![
                (CatalogAssetId::KayakRack, CatalogAssetId::StoredKayakYellow),
                (CatalogAssetId::KayakRack, CatalogAssetId::StoredKayakCoral),
            ]),
            ("potting_bench", POTTING_BENCH_RECIPE.to_vec(), vec![]),
        ];

        for (name, offsets, vis_allowed) in &interior_cases {
            // Every single interior recipe has ZERO collider self-interpenetration!
            assert_no_collider_self_interpenetration(name, offsets, &[]);
            assert_no_non_supporting_visual_overlap(name, offsets, vis_allowed);
        }

        // Exterior companion recipes: verify zero unexpected collider overlaps (flagging only the
        // 3 known shared catalog/defs.rs envelope limitations: umbrella pole inside bistro hole,
        // hay bales inside wagon bed envelope, and oversized COL_TIMBER_LOG 1.10 vs 0.80 m mesh).
        assert_no_collider_self_interpenetration("neighborhood_house", NEIGHBORHOOD_HOUSE_COMPANIONS, &[]);
        assert_no_collider_self_interpenetration("suburban_house", SUBURBAN_HOUSE_COMPANIONS, &[]);
        assert_no_collider_self_interpenetration("log_cabin", LOG_CABIN_COMPANIONS, &[]);
        assert_no_collider_self_interpenetration("strip_shop", STRIP_SHOP_COMPANIONS, &[]);
        assert_no_collider_self_interpenetration("farm_shed_silo", FARM_SHED_SILO_COMPANIONS, &[]);
        assert_no_collider_self_interpenetration(
            "outdoor_cafe",
            OUTDOOR_CAFE_TABLE_RECIPE,
            &[(CatalogAssetId::CafeBistroTable, CatalogAssetId::CafePatioUmbrella)],
        );
        assert_no_collider_self_interpenetration("market_stall", MARKET_STALL_RECIPE, &[]);
        assert_no_collider_self_interpenetration(
            "hay_wagon",
            HAY_WAGON_RECIPE,
            &[(CatalogAssetId::FarmWagon, CatalogAssetId::HayBaleBlock)],
        );
        assert_no_collider_self_interpenetration("rail_station", RAIL_STATION_RECIPE, &[]);
        assert_no_collider_self_interpenetration("apple_tree", APPLE_TREE_RECIPE, &[]);
        assert_no_collider_self_interpenetration("campfire", CAMPFIRE_RECIPE, &[]);
        assert_no_collider_self_interpenetration(
            "log_pile",
            LOG_PILE_RECIPE,
            &[(CatalogAssetId::TimberLog, CatalogAssetId::TimberLog)],
        );
    }
}
