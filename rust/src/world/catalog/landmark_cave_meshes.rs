//! Pure-Rust multi-surface mesh builders for all landmark-specific and cave-specific
//! [`CatalogAssetId`] entries.
//!
//! Godot-free: every asset outputs a deterministic [`CatalogMeshBatch`] in local space
//! matching its canonical [`crate::world::catalog::defs::catalog_spec`] origin datum
//! (`FloorGrounded`, `CeilingMounted`, or `CenterPivoted`) and AABB bounds.

use crate::world::catalog::{CatalogAssetId, CatalogMeshBatch, CatalogSurfaceMat};
use crate::world::materials::MaterialKey;
use std::f32::consts::{FRAC_PI_2, TAU};

const STALACTITE_SEGS: usize = 6;
const CRYSTAL_SEGS: usize = 6;
const CAIRN_SEGS: usize = 7;
const COLUMN_SEGS: usize = 8;
const LANTERN_SEGS: usize = 8;
const ROUND_DETAIL_SEGS: usize = 10;
const WIDE_DRUM_SEGS: usize = 12;

/// Exhaustive list of [`CatalogAssetId`]s authored in this module.
pub const LANDMARK_CAVE_ASSET_IDS: &[CatalogAssetId] = &[
    // Cave stalactites, lanterns, cairns, signage, minerals, flora, relics, structures & gags (26)
    CatalogAssetId::CaveStalactiteRock,
    CatalogAssetId::CaveStalactiteStone,
    CatalogAssetId::HangingLanternWarm,
    CatalogAssetId::HangingLanternCyan,
    CatalogAssetId::HangingLanternShroom,
    CatalogAssetId::StoneMarkerCairnCyan,
    CatalogAssetId::StoneMarkerCairnWarm,
    CatalogAssetId::StoneMarkerCairnGold,
    CatalogAssetId::StoneMarkerCairnSea,
    CatalogAssetId::CaveClueSignpost,
    CatalogAssetId::CaveCrystalCyan,
    CatalogAssetId::CaveCrystalAmethyst,
    CatalogAssetId::GlowshroomCyan,
    CatalogAssetId::GlowshroomAmber,
    CatalogAssetId::SecretRelic,
    CatalogAssetId::RelicPedestalStone,
    CatalogAssetId::RelicPedestalWood,
    CatalogAssetId::RelicPedestalBrass,
    CatalogAssetId::RelicPedestalSteel,
    CatalogAssetId::VaultColumnBrass,
    CatalogAssetId::VaultColumnStone,
    CatalogAssetId::CellarStorageShelfWood,
    CatalogAssetId::CellarStorageShelfSteel,
    CatalogAssetId::CaveStashMarker,
    CatalogAssetId::BounceMushroomPad,
    CatalogAssetId::CaveGeyserPad,
    // Landmark-specific objects, kiosks, lighting, benches, audio & carnival/arcade gags (11)
    CatalogAssetId::MooringBollard,
    CatalogAssetId::BoardwalkKiosk,
    CatalogAssetId::PlazaLightPole,
    CatalogAssetId::SkateBench,
    CatalogAssetId::StageSpeakerStack,
    CatalogAssetId::WoodenCiderVat,
    CatalogAssetId::HighStrikerGame,
    CatalogAssetId::GolfFlagstick,
    CatalogAssetId::PinballBumper,
    CatalogAssetId::JukeboxAmp,
    CatalogAssetId::ExpressHornPost,
];

/// Build the canonical multi-surface [`CatalogMeshBatch`] for a landmark- or cave-specific
/// [`CatalogAssetId`], or return `None` if `id` belongs to another catalogue mesh module.
pub fn build_landmark_cave_catalog_mesh(id: CatalogAssetId) -> Option<CatalogMeshBatch> {
    use CatalogAssetId::*;
    let batch = match id {
        CaveStalactiteRock => build_cave_stalactite(MaterialKey::CaveRockDark, MaterialKey::CaveRockMoss),
        CaveStalactiteStone => build_cave_stalactite(MaterialKey::StoneDark, MaterialKey::Stone),
        HangingLanternWarm => build_hanging_lantern(MaterialKey::WarmLampGlow, MaterialKey::SteelDark),
        HangingLanternCyan => build_hanging_lantern(MaterialKey::CrystalCyan, MaterialKey::SteelDark),
        HangingLanternShroom => build_hanging_lantern(MaterialKey::GlowMushroomCyan, MaterialKey::BrassTrim),
        StoneMarkerCairnCyan => build_stone_marker_cairn(CatalogSurfaceMat::Standard(MaterialKey::CrystalCyan)),
        StoneMarkerCairnWarm => build_stone_marker_cairn(CatalogSurfaceMat::Standard(MaterialKey::WarmLampGlow)),
        StoneMarkerCairnGold => build_stone_marker_cairn(CatalogSurfaceMat::Standard(MaterialKey::AncientRelicGold)),
        StoneMarkerCairnSea => build_stone_marker_cairn(CatalogSurfaceMat::WaterPoolShader),
        CaveClueSignpost => build_cave_clue_signpost(),
        CaveCrystalCyan => build_cave_crystal(MaterialKey::CrystalCyan),
        CaveCrystalAmethyst => build_cave_crystal(MaterialKey::CrystalAmethyst),
        GlowshroomCyan => build_glowshroom(MaterialKey::GlowMushroomCyan),
        GlowshroomAmber => build_glowshroom(MaterialKey::GlowMushroomAmber),
        SecretRelic => build_secret_relic(),
        RelicPedestalStone => build_relic_pedestal(MaterialKey::Stone, MaterialKey::StoneDark),
        RelicPedestalWood => build_relic_pedestal(MaterialKey::WoodDark, MaterialKey::WoodPlank),
        RelicPedestalBrass => build_relic_pedestal(MaterialKey::BrassTrim, MaterialKey::SteelDark),
        RelicPedestalSteel => build_relic_pedestal(MaterialKey::Steel, MaterialKey::SteelDark),
        VaultColumnBrass => build_vault_column(MaterialKey::BrassTrim, MaterialKey::Gold),
        VaultColumnStone => build_vault_column(MaterialKey::Stone, MaterialKey::BrassTrim),
        CellarStorageShelfWood => build_cellar_storage_shelf(MaterialKey::WoodDark, MaterialKey::WoodLog, MaterialKey::WoodPlank),
        CellarStorageShelfSteel => build_cellar_storage_shelf(MaterialKey::SteelDark, MaterialKey::Steel, MaterialKey::BrassTrim),
        CaveStashMarker => build_cave_stash_marker(),
        BounceMushroomPad => build_bounce_mushroom_pad(),
        CaveGeyserPad => build_cave_geyser_pad(),
        MooringBollard => build_mooring_bollard(),
        BoardwalkKiosk => build_boardwalk_kiosk(),
        PlazaLightPole => build_plaza_light_pole(),
        SkateBench => build_skate_bench(),
        StageSpeakerStack => build_stage_speaker_stack(),
        WoodenCiderVat => build_wooden_cider_vat(),
        HighStrikerGame => build_high_striker_game(),
        GolfFlagstick => build_golf_flagstick(),
        PinballBumper => build_pinball_bumper(),
        JukeboxAmp => build_jukebox_amp(),
        ExpressHornPost => build_express_horn_post(),
        _ => return None,
    };
    Some(batch)
}

// ---------------------------------------------------------------------------
// Cave assets (26)
// ---------------------------------------------------------------------------

fn build_cave_stalactite(body_mat: MaterialKey, collar_mat: MaterialKey) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    // Main downward-pointing spire (tip at y=0, ceiling root at y=1.40).
    b.push_tapered_cyl_from_y(body_mat, 0.0, 0.0, 0.0, 0.36, 0.045, 1.40, STALACTITE_SEGS);
    // Flared ceiling mineral collar.
    b.push_tapered_cyl_from_y(collar_mat, 0.0, 1.14, 0.0, 0.44, 0.30, 0.26, STALACTITE_SEGS);
    // Secondary twin side icicle spur for an organic silhouette.
    b.push_tapered_cyl_from_y(body_mat, 0.16, 0.56, 0.10, 0.16, 0.025, 0.84, STALACTITE_SEGS);
    b.push_tapered_cyl_from_y(body_mat, -0.14, 0.78, -0.12, 0.13, 0.02, 0.62, STALACTITE_SEGS);
    b
}

fn build_hanging_lantern(glow_mat: MaterialKey, trim_mat: MaterialKey) -> CatalogMeshBatch {
    // CeilingMounted: mount plate at y=0.0, lantern body hanging down to y=-0.78.
    let mut b = CatalogMeshBatch::new();
    b.push_cyl_from_y(MaterialKey::SteelDark, 0.0, -0.04, 0.0, 0.18, 0.04, LANTERN_SEGS);
    b.push_cyl_from_y(MaterialKey::SteelDark, 0.0, -0.18, 0.0, 0.04, 0.14, LANTERN_SEGS);
    // Flared lantern hood cap.
    b.push_tapered_cyl_from_y(trim_mat, 0.0, -0.28, 0.0, 0.08, 0.23, 0.10, LANTERN_SEGS);
    // Emissive glass core.
    b.push_tapered_cyl_from_y(glow_mat, 0.0, -0.68, 0.0, 0.17, 0.14, 0.40, LANTERN_SEGS);
    // Four slim iron protective cage bars around the glass core.
    for (rx, rz) in [(0.175_f32, 0.0_f32), (-0.175, 0.0), (0.0, 0.175), (0.0, -0.175)] {
        b.push_box_from_y(MaterialKey::SteelDark, rx, -0.68, rz, 0.026, 0.40, 0.026, 0.0);
    }
    // Lower saucer ring & decorative drop finial.
    b.push_tapered_cyl_from_y(trim_mat, 0.0, -0.74, 0.0, 0.17, 0.11, 0.06, LANTERN_SEGS);
    b.push_tapered_cyl_from_y(MaterialKey::SteelDark, 0.0, -0.78, 0.0, 0.055, 0.015, 0.04, LANTERN_SEGS);
    b
}

fn build_stone_marker_cairn(cap_surface: CatalogSurfaceMat) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    // Stepped mossy cairn stone stack.
    b.push_tapered_cyl_from_y(MaterialKey::CaveRockMoss, 0.0, 0.0, 0.0, 0.50, 0.62, 0.38, CAIRN_SEGS);
    b.push_tapered_cyl_from_y(MaterialKey::StoneDark, 0.0, 0.36, 0.0, 0.38, 0.48, 0.32, CAIRN_SEGS);
    b.push_tapered_cyl_from_y(MaterialKey::CaveRockMoss, 0.0, 0.66, 0.0, 0.30, 0.36, 0.16, CAIRN_SEGS);
    // Glowing beacon capstone.
    b.surface(cap_surface).push_cylinder(
        [0.0, 0.95, 0.0],
        0.14,
        0.28,
        0.34,
        CAIRN_SEGS,
        [0.0, 0.0, 0.0],
        true,
        true,
    );
    b
}

fn build_cave_clue_signpost() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    // Stone anchor collar at ground datum.
    b.push_tapered_cyl_from_y(MaterialKey::StoneDark, 0.0, 0.0, 0.0, 0.14, 0.19, 0.16, COLUMN_SEGS);
    // Upright timber post + bevel cap.
    b.push_box_from_y(MaterialKey::WoodDark, 0.0, 0.0, 0.0, 0.16, 1.92, 0.16, 0.0);
    b.push_box_from_y(MaterialKey::WoodDark, 0.0, 1.92, 0.0, 0.20, 0.06, 0.20, 0.0);
    // Jaunty tilted wooden clue board baked into mesh so StaticBody3D remains strictly upright.
    b.push_tiled_box(
        MaterialKey::WoodPlank,
        [0.0, 1.54, 0.08],
        [0.92, 0.40, 0.08],
        [0.0, -0.10, 0.06],
    );
    // Decorative brass nail heads flush on the jaunty front face of the board.
    for sx in [-0.34_f32, 0.34] {
        b.push_tiled_box(
            MaterialKey::BrassTrim,
            [sx, 1.54 + sx * 0.06, 0.125 + sx * 0.10],
            [0.05, 0.05, 0.03],
            [0.0, -0.10, 0.06],
        );
    }
    b
}

fn build_cave_crystal(crystal_mat: MaterialKey) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    // Dark rock matrix base.
    b.push_tapered_cyl_from_y(MaterialKey::CaveRockDark, 0.0, 0.0, 0.0, 0.32, 0.39, 0.18, CAIRN_SEGS);
    // Main faceted hexagonal spire + sharp crown tip.
    b.push_tapered_cyl_from_y(crystal_mat, 0.0, 0.08, 0.0, 0.08, 0.28, 1.66, CRYSTAL_SEGS);
    b.push_tapered_cyl_from_y(crystal_mat, 0.0, 1.74, 0.0, 0.008, 0.08, 0.26, CRYSTAL_SEGS);
    // Two angled secondary crystal shards emerging from the rock base (strictly y >= 0).
    b.standard(crystal_mat).push_cylinder(
        [0.14, 0.54, 0.08],
        0.02,
        0.12,
        0.92,
        CRYSTAL_SEGS,
        [0.14, 0.35, -0.18],
        true,
        true,
    );
    b.standard(crystal_mat).push_cylinder(
        [-0.13, 0.44, -0.09],
        0.02,
        0.10,
        0.74,
        CRYSTAL_SEGS,
        [-0.14, 1.80, 0.16],
        true,
        true,
    );
    b
}

fn build_glowshroom(cap_mat: MaterialKey) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    // Bulbous mycelial stem foot & slender shaft.
    b.push_tapered_cyl_from_y(MaterialKey::Stone, 0.0, 0.0, 0.0, 0.22, 0.29, 0.28, COLUMN_SEGS);
    b.push_tapered_cyl_from_y(MaterialKey::Stone, 0.0, 0.28, 0.0, 0.15, 0.22, 1.08, COLUMN_SEGS);
    // Underside glowing gill flare.
    b.push_tapered_cyl_from_y(MaterialKey::WarmLampGlow, 0.0, 1.30, 0.0, 0.62, 0.20, 0.14, ROUND_DETAIL_SEGS);
    // Bioluminescent domed cap + crown.
    b.push_tapered_cyl_from_y(cap_mat, 0.0, 1.42, 0.0, 0.28, 0.68, 0.24, ROUND_DETAIL_SEGS);
    b.push_tapered_cyl_from_y(cap_mat, 0.0, 1.66, 0.0, 0.06, 0.28, 0.09, ROUND_DETAIL_SEGS);
    b
}

fn build_secret_relic() -> CatalogMeshBatch {
    // CenterPivoted within [-0.45, -0.55, -0.45]..[0.45, 0.55, 0.45].
    let mut b = CatalogMeshBatch::new();
    // Twin golden octahedron halves.
    b.standard(MaterialKey::AncientRelicGold).push_cylinder(
        [0.0, 0.26, 0.0],
        0.02,
        0.28,
        0.52,
        CRYSTAL_SEGS,
        [0.0, 0.0, 0.0],
        true,
        true,
    );
    b.standard(MaterialKey::AncientRelicGold).push_cylinder(
        [0.0, -0.26, 0.0],
        0.28,
        0.02,
        0.52,
        CRYSTAL_SEGS,
        [0.0, 0.0, 0.0],
        true,
        true,
    );
    // Equatorial crown collar.
    b.standard(MaterialKey::Gold).push_cylinder(
        [0.0, 0.0, 0.0],
        0.31,
        0.31,
        0.07,
        COLUMN_SEGS,
        [0.0, 0.0, 0.0],
        true,
        true,
    );
    // Intersecting diagonal relic bands.
    b.push_tiled_box(
        MaterialKey::AncientRelicGold,
        [0.0, 0.0, 0.0],
        [0.74, 0.06, 0.06],
        [0.0, 0.0, 0.78],
    );
    b.push_tiled_box(
        MaterialKey::AncientRelicGold,
        [0.0, 0.0, 0.0],
        [0.06, 0.06, 0.74],
        [0.78, 0.0, 0.0],
    );
    // Four orbiting amethyst crystal shards.
    for (center, rot) in [
        ([0.31_f32, 0.04, 0.0], [0.0, 0.0, -0.42]),
        ([-0.31, -0.04, 0.0], [0.0, 0.0, 0.42]),
        ([0.0, 0.04, 0.31], [0.42, 0.0, 0.0]),
        ([0.0, -0.04, -0.31], [-0.42, 0.0, 0.0]),
    ] {
        b.standard(MaterialKey::CrystalAmethyst).push_cylinder(
            center,
            0.015,
            0.065,
            0.28,
            CRYSTAL_SEGS,
            rot,
            true,
            true,
        );
    }
    b
}

fn build_relic_pedestal(column_mat: MaterialKey, capital_mat: MaterialKey) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    // Stepped dark-stone octagonal plinth base.
    b.push_tapered_cyl_from_y(MaterialKey::StoneDark, 0.0, 0.0, 0.0, 0.95, 1.14, 0.36, COLUMN_SEGS);
    // Tapered central pedestal column.
    b.push_tapered_cyl_from_y(column_mat, 0.0, 0.34, 0.0, 0.58, 0.72, 0.66, COLUMN_SEGS);
    // Molded capital collar.
    b.push_tapered_cyl_from_y(capital_mat, 0.0, 0.98, 0.0, 0.68, 0.60, 0.06, COLUMN_SEGS);
    // Emissive golden relic cradle ring at y=1.03..1.11.
    b.push_cyl_from_y(MaterialKey::AncientRelicGold, 0.0, 1.03, 0.0, 1.28, 0.08, ROUND_DETAIL_SEGS);
    b
}

fn build_vault_column(shaft_mat: MaterialKey, band_mat: MaterialKey) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    // Square masonry plinth & abacus.
    b.push_box_from_y(MaterialKey::StoneDark, 0.0, 0.0, 0.0, 0.86, 0.34, 0.86, 0.0);
    b.push_tapered_cyl_from_y(shaft_mat, 0.0, 0.34, 0.0, 0.38, 0.44, 0.18, COLUMN_SEGS);
    // Tall tapered shaft with central ornamental band.
    b.push_tapered_cyl_from_y(shaft_mat, 0.0, 0.52, 0.0, 0.32, 0.38, 3.60, COLUMN_SEGS);
    b.push_cyl_from_y(band_mat, 0.0, 2.22, 0.0, 0.78, 0.16, COLUMN_SEGS);
    // Flared capital & top abacus slab.
    b.push_tapered_cyl_from_y(shaft_mat, 0.0, 4.12, 0.0, 0.44, 0.33, 0.24, COLUMN_SEGS);
    b.push_box_from_y(MaterialKey::StoneDark, 0.0, 4.36, 0.0, 0.90, 0.24, 0.90, 0.0);
    b
}

fn build_cellar_storage_shelf(
    frame_mat: MaterialKey,
    deck_mat: MaterialKey,
    trim_mat: MaterialKey,
) -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    // Six upright posts along the 2.8 m depth.
    for sx in [-0.42_f32, 0.42] {
        for sz in [-1.34_f32, 0.0, 1.34] {
            b.push_box_from_y(frame_mat, sx, 0.0, sz, 0.09, 1.32, 0.09, 0.0);
        }
    }
    // Three deep storage shelf decks.
    for y0 in [0.14_f32, 0.68, 1.22] {
        b.push_box_from_y(deck_mat, 0.0, y0, 0.0, 0.92, 0.08, 2.76, 0.0);
    }
    // Side & rear bracing rails.
    for y0 in [0.40_f32, 0.94] {
        b.push_box_from_y(trim_mat, -0.43, y0, 0.0, 0.04, 0.08, 2.70, 0.0);
    }
    b
}

fn build_cave_stash_marker() -> CatalogMeshBatch {
    // Compact golden stash obelisk marker fitting [-0.40, 0.0, -0.40]..[0.40, 0.85, 0.40].
    let mut b = CatalogMeshBatch::new();
    b.push_tapered_cyl_from_y(MaterialKey::StoneDark, 0.0, 0.0, 0.0, 0.33, 0.39, 0.14, COLUMN_SEGS);
    b.push_tapered_cyl_from_y(MaterialKey::AncientRelicGold, 0.0, 0.14, 0.0, 0.14, 0.28, 0.54, CRYSTAL_SEGS);
    b.push_cyl_from_y(MaterialKey::BrassTrim, 0.0, 0.38, 0.0, 0.52, 0.06, COLUMN_SEGS);
    b.push_tapered_cyl_from_y(MaterialKey::Gold, 0.0, 0.68, 0.0, 0.015, 0.15, 0.17, CRYSTAL_SEGS);
    b
}

fn build_bounce_mushroom_pad() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    // Sturdy stem & glowing gill cone.
    b.push_tapered_cyl_from_y(MaterialKey::Stone, 0.0, 0.0, 0.0, 0.56, 0.72, 0.38, ROUND_DETAIL_SEGS);
    b.push_tapered_cyl_from_y(MaterialKey::WarmLampGlow, 0.0, 0.34, 0.0, 1.36, 0.54, 0.18, WIDE_DRUM_SEGS);
    // Wide bouncy amber cap cushion + dome crown.
    b.push_tapered_cyl_from_y(MaterialKey::GlowMushroomAmber, 0.0, 0.48, 0.0, 1.18, 1.46, 0.30, WIDE_DRUM_SEGS);
    b.push_tapered_cyl_from_y(MaterialKey::GlowMushroomAmber, 0.0, 0.76, 0.0, 0.58, 1.18, 0.09, WIDE_DRUM_SEGS);
    // Six golden spots ringing the bouncy top.
    for i in 0..6 {
        let ang = (i as f32 / 6.0) * TAU;
        let sx = ang.cos() * 0.72;
        let sz = ang.sin() * 0.72;
        b.push_cyl_from_y(MaterialKey::AncientRelicGold, sx, 0.78, sz, 0.26, 0.06, LANTERN_SEGS);
    }
    b
}

fn build_cave_geyser_pad() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    // Volcanic basalt crater rim.
    b.push_tapered_cyl_from_y(MaterialKey::CaveRockDark, 0.0, 0.0, 0.0, 1.24, 1.38, 0.28, WIDE_DRUM_SEGS);
    // Glowing cyan crystal vent bed & inner updraft nozzle.
    b.push_tapered_cyl_from_y(MaterialKey::CrystalCyan, 0.0, 0.14, 0.0, 0.94, 1.02, 0.22, WIDE_DRUM_SEGS);
    b.push_tapered_cyl_from_y(MaterialKey::LampGlow, 0.0, 0.32, 0.0, 0.48, 0.62, 0.10, ROUND_DETAIL_SEGS);
    // Four radial stone vent buttresses.
    for (rx, rz, w, d) in [
        (1.04_f32, 0.0_f32, 0.42_f32, 0.26_f32),
        (-1.04, 0.0, 0.42, 0.26),
        (0.0, 1.04, 0.26, 0.42),
        (0.0, -1.04, 0.26, 0.42),
    ] {
        b.push_box_from_y(MaterialKey::StoneDark, rx, 0.22, rz, w, 0.14, d, 0.0);
    }
    b
}

// ---------------------------------------------------------------------------
// Landmark-specific assets (11)
// ---------------------------------------------------------------------------

fn build_mooring_bollard() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    // Cast-iron dock flange, barrel, coiled hemp rope collar, cross horn, and mushroom cap.
    b.push_tapered_cyl_from_y(MaterialKey::SteelDark, 0.0, 0.0, 0.0, 0.21, 0.24, 0.08, ROUND_DETAIL_SEGS);
    b.push_tapered_cyl_from_y(MaterialKey::SteelDark, 0.0, 0.08, 0.0, 0.15, 0.17, 0.48, ROUND_DETAIL_SEGS);
    b.push_cyl_from_y(MaterialKey::HayGold, 0.0, 0.18, 0.0, 0.37, 0.18, ROUND_DETAIL_SEGS);
    b.push_box_from_y(MaterialKey::SteelDark, 0.0, 0.46, 0.0, 0.44, 0.08, 0.09, 0.0);
    b.push_tapered_cyl_from_y(MaterialKey::Steel, 0.0, 0.56, 0.0, 0.14, 0.21, 0.12, ROUND_DETAIL_SEGS);
    b
}

fn build_boardwalk_kiosk() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    // Timber base plinth & striped carnival concession counter.
    b.push_box_from_y(MaterialKey::WoodDark, 0.0, 0.0, 0.0, 3.20, 0.14, 2.20, 0.0);
    b.push_box_from_y(MaterialKey::CarnivalStripe, 0.0, 0.14, 0.0, 3.08, 1.00, 2.08, 0.0);
    b.push_box_from_y(MaterialKey::WoodPlank, 0.0, 1.14, 0.0, 3.26, 0.10, 2.24, 0.0);
    // Back panel wall & four canopy support posts.
    b.push_box_from_y(MaterialKey::WoodPlank, 0.0, 1.24, -0.96, 3.04, 1.24, 0.14, 0.0);
    for sx in [-1.46_f32, 1.46] {
        for sz in [-0.96_f32, 0.96] {
            b.push_box_from_y(MaterialKey::WoodDark, sx, 1.24, sz, 0.14, 1.26, 0.14, 0.0);
        }
    }
    // Warm menu light bar beneath front fascia.
    b.push_box_from_y(MaterialKey::WarmLampGlow, 0.0, 2.36, 0.96, 2.20, 0.10, 0.08, 0.0);
    // Striped fascia & stepped pitched canopy roof.
    b.push_box_from_y(MaterialKey::CarnivalStripe, 0.0, 2.46, 0.0, 3.26, 0.22, 2.24, 0.0);
    b.push_box_from_y(MaterialKey::RoofRed, 0.0, 2.68, 0.0, 3.26, 0.20, 2.26, 0.0);
    b.push_box_from_y(MaterialKey::RoofRed, 0.0, 2.88, 0.0, 2.80, 0.17, 1.40, 0.0);
    b
}

fn build_plaza_light_pole() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    // Cast stone plinth, fluted iron collar, tall tapered shaft.
    b.push_tapered_cyl_from_y(MaterialKey::StoneDark, 0.0, 0.0, 0.0, 0.24, 0.34, 0.52, COLUMN_SEGS);
    b.push_tapered_cyl_from_y(MaterialKey::SteelDark, 0.0, 0.52, 0.0, 0.15, 0.22, 0.38, COLUMN_SEGS);
    b.push_tapered_cyl_from_y(MaterialKey::SteelDark, 0.0, 0.90, 0.0, 0.09, 0.14, 4.20, COLUMN_SEGS);
    // Crossbar & brass center finial.
    b.push_box_from_y(MaterialKey::SteelDark, 0.0, 5.02, 0.0, 0.86, 0.12, 0.12, 0.0);
    b.push_tapered_cyl_from_y(MaterialKey::BrassTrim, 0.0, 5.14, 0.0, 0.02, 0.08, 0.61, COLUMN_SEGS);
    // Twin emissive lantern globes & caps.
    for sx in [-0.34_f32, 0.34] {
        b.push_sphere_from_y(MaterialKey::LampGlow, sx, 5.14, 0.0, 0.30, 0.38);
        b.push_tapered_cyl_from_y(MaterialKey::SteelDark, sx, 5.50, 0.0, 0.02, 0.14, 0.12, LANTERN_SEGS);
    }
    b
}

fn build_skate_bench() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    // Two concrete support piers.
    for sx in [-0.98_f32, 0.98] {
        b.push_box_from_y(MaterialKey::Sidewalk, sx, 0.0, 0.0, 0.56, 0.24, 0.62, 0.0);
    }
    // Concrete bench slab + brushed steel grind coping edges along front/back.
    b.push_box_from_y(MaterialKey::Stone, 0.0, 0.24, 0.0, 2.76, 0.11, 0.72, 0.0);
    for sz in [-0.355_f32, 0.355] {
        b.push_box_from_y(MaterialKey::Steel, 0.0, 0.30, sz, 2.80, 0.06, 0.05, 0.0);
    }
    b
}

fn build_stage_speaker_stack() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    // Lower subwoofer enclosure & upper mid/high concert cabinet.
    b.push_box_from_y(MaterialKey::SteelDark, 0.0, 0.0, 0.0, 2.56, 2.00, 2.10, 0.0);
    b.push_box_from_y(MaterialKey::Steel, 0.0, 1.98, 0.0, 2.60, 0.08, 2.14, 0.0);
    b.push_box_from_y(MaterialKey::SteelDark, 0.0, 2.06, 0.0, 2.48, 2.08, 2.02, 0.0);
    b.push_box_from_y(MaterialKey::Steel, 0.0, 4.14, 0.0, 2.54, 0.06, 2.08, 0.0);
    // Front acoustic grilles.
    b.push_box_from_y(MaterialKey::ScreenDark, 0.0, 0.16, 1.03, 2.24, 1.68, 0.06, 0.0);
    b.push_box_from_y(MaterialKey::ScreenDark, 0.0, 2.22, 0.99, 2.16, 1.76, 0.06, 0.0);
    // Concentric woofer cones facing +Z (rotated 90° around X).
    for (wx, wy, wz, r) in [
        (-0.58_f32, 1.00_f32, 1.06_f32, 0.44_f32),
        (0.58, 1.00, 1.06, 0.44),
        (-0.54, 2.74, 1.02, 0.38),
        (0.54, 2.74, 1.02, 0.38),
    ] {
        b.standard(MaterialKey::Steel).push_cylinder(
            [wx, wy, wz],
            r,
            r,
            0.06,
            ROUND_DETAIL_SEGS,
            [FRAC_PI_2, 0.0, 0.0],
            true,
            true,
        );
        b.standard(MaterialKey::BrassTrim).push_cylinder(
            [wx, wy, wz + 0.02],
            r * 0.34,
            r * 0.34,
            0.04,
            LANTERN_SEGS,
            [FRAC_PI_2, 0.0, 0.0],
            true,
            true,
        );
    }
    // Upper tweeter horn bar.
    b.push_box_from_y(MaterialKey::BrassTrim, 0.0, 3.48, 1.02, 1.66, 0.32, 0.08, 0.0);
    b
}

fn build_wooden_cider_vat() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    // Heavy timber chock sleepers.
    for sz in [-0.78_f32, 0.78] {
        b.push_box_from_y(MaterialKey::WoodDark, 0.0, 0.0, sz, 2.36, 0.24, 0.36, 0.0);
    }
    // Tapered wooden stave barrel tub & top rim collar.
    b.push_tapered_cyl_from_y(MaterialKey::WoodLog, 0.0, 0.16, 0.0, 1.56, 1.38, 2.76, WIDE_DRUM_SEGS);
    b.push_tapered_cyl_from_y(MaterialKey::WoodPlank, 0.0, 2.90, 0.0, 1.59, 1.56, 0.10, WIDE_DRUM_SEGS);
    // Three cast-iron tension hoops (diameters in meters along barrel taper; 3.14 m is not PI).
    #[allow(clippy::approx_constant)]
    let hoops: [(f32, f32); 3] = [(0.62, 2.88), (1.52, 3.00), (2.46, 3.14)];
    for (y0, diam) in hoops {
        b.push_cyl_from_y(MaterialKey::SteelDark, 0.0, y0, 0.0, diam, 0.12, WIDE_DRUM_SEGS);
    }
    // Front brass cider spigot tap.
    b.push_box_from_y(MaterialKey::BrassTrim, 0.0, 0.64, 1.44, 0.14, 0.14, 0.28, 0.0);
    b.push_box_from_y(MaterialKey::BrassTrim, 0.0, 0.46, 1.54, 0.09, 0.20, 0.09, 0.0);
    b
}

fn build_high_striker_game() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    // Carnival wooden base deck & front striker lever pad.
    b.push_box_from_y(MaterialKey::WoodDark, 0.0, 0.0, 0.0, 1.46, 0.24, 1.46, 0.0);
    b.push_box_from_y(MaterialKey::BridgeRed, 0.0, 0.24, 0.40, 0.54, 0.20, 0.54, 0.0);
    b.push_box_from_y(MaterialKey::Gold, 0.0, 0.44, 0.40, 0.44, 0.06, 0.44, 0.0);
    // Tall red carnival tower + front meter face + chrome rail + sliding puck.
    b.push_box_from_y(MaterialKey::BridgeRed, 0.0, 0.24, -0.10, 0.64, 4.44, 0.50, 0.0);
    b.push_box_from_y(MaterialKey::CreamWall, 0.0, 0.44, 0.16, 0.36, 4.10, 0.06, 0.0);
    b.push_box_from_y(MaterialKey::Steel, 0.0, 0.44, 0.21, 0.08, 4.30, 0.06, 0.0);
    b.push_box_from_y(MaterialKey::SteelDark, 0.0, 0.52, 0.22, 0.24, 0.20, 0.14, 0.0);
    // Golden top bell & finial cap.
    b.push_tapered_cyl_from_y(MaterialKey::Gold, 0.0, 4.66, -0.04, 0.28, 0.52, 0.54, WIDE_DRUM_SEGS);
    b.push_tapered_cyl_from_y(MaterialKey::BrassTrim, 0.0, 5.20, -0.04, 0.03, 0.14, 0.10, LANTERN_SEGS);
    b
}

fn build_golf_flagstick() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    // White cup ferrule ring at putting-green surface.
    b.push_cyl_from_y(MaterialKey::PorcelainWhite, 0.0, 0.0, 0.0, 0.15, 0.05, ROUND_DETAIL_SEGS);
    // Slender flagstick pole + gold finial tip.
    b.push_cyl_from_y(MaterialKey::Steel, 0.0, 0.0, 0.0, 0.055, 2.74, LANTERN_SEGS);
    b.push_tapered_cyl_from_y(MaterialKey::Gold, 0.0, 2.74, 0.0, 0.02, 0.045, 0.06, LANTERN_SEGS);
    // Velvet red pennant flag extending in +X with golden trim stripe.
    b.push_box_from_y(MaterialKey::VelvetRed, 0.33, 2.16, 0.0, 0.62, 0.52, 0.04, 0.0);
    b.push_box_from_y(MaterialKey::Gold, 0.33, 2.39, 0.0, 0.60, 0.06, 0.05, 0.0);
    b
}

fn build_pinball_bumper() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    // Chrome base flange, neon bumper skirt, wide red cap, and golden crown.
    b.push_tapered_cyl_from_y(MaterialKey::Steel, 0.0, 0.0, 0.0, 0.56, 0.66, 0.14, WIDE_DRUM_SEGS);
    b.push_tapered_cyl_from_y(MaterialKey::LampGlow, 0.0, 0.14, 0.0, 0.44, 0.52, 0.32, WIDE_DRUM_SEGS);
    b.push_tapered_cyl_from_y(MaterialKey::VelvetRed, 0.0, 0.46, 0.0, 0.64, 0.71, 0.32, WIDE_DRUM_SEGS);
    b.push_tapered_cyl_from_y(MaterialKey::Gold, 0.0, 0.78, 0.0, 0.32, 0.60, 0.14, WIDE_DRUM_SEGS);
    b
}

fn build_jukebox_amp() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    // Heavy mahogany base plinth, main cabinet, and stepped arched crown.
    b.push_box_from_y(MaterialKey::WoodDark, 0.0, 0.0, 0.0, 1.34, 0.18, 0.84, 0.0);
    b.push_box_from_y(MaterialKey::WoodDark, 0.0, 0.18, 0.0, 1.28, 1.20, 0.78, 0.0);
    b.push_box_from_y(MaterialKey::WoodDark, 0.0, 1.38, 0.0, 1.12, 0.22, 0.74, 0.0);
    b.push_box_from_y(MaterialKey::WoodDark, 0.0, 1.60, 0.0, 0.82, 0.15, 0.68, 0.0);
    // Neon pilaster light tubes & top arch bar on front (+Z) face.
    for sx in [-0.56_f32, 0.56] {
        b.push_box_from_y(MaterialKey::WarmLampGlow, sx, 0.22, 0.37, 0.10, 1.16, 0.08, 0.0);
    }
    b.push_box_from_y(MaterialKey::Gold, 0.0, 1.54, 0.35, 0.86, 0.12, 0.08, 0.0);
    // Brass-framed lower speaker grille & illuminated track selector window.
    b.push_framed_panel(0.0, 0.26, 0.38, 0.88, 0.58, 0.08, MaterialKey::BrassTrim, MaterialKey::ScreenDark);
    b.push_framed_panel(0.0, 0.92, 0.38, 0.84, 0.40, 0.08, MaterialKey::BrassTrim, MaterialKey::GlassCyan);
    b
}

fn build_express_horn_post() -> CatalogMeshBatch {
    let mut b = CatalogMeshBatch::new();
    // Cast steel base plinth & upright signal post.
    b.push_tapered_cyl_from_y(MaterialKey::SteelDark, 0.0, 0.0, 0.0, 0.22, 0.28, 0.22, ROUND_DETAIL_SEGS);
    b.push_tapered_cyl_from_y(MaterialKey::Steel, 0.0, 0.22, 0.0, 0.10, 0.13, 0.88, ROUND_DETAIL_SEGS);
    // Brass horn housing + twin flared trumpet bells pointing +Z and -Z.
    b.push_box_from_y(MaterialKey::BrassTrim, 0.0, 1.06, 0.0, 0.26, 0.28, 0.26, 0.0);
    b.standard(MaterialKey::Gold).push_cylinder(
        [0.0, 1.20, 0.195],
        0.135,
        0.045,
        0.19,
        ROUND_DETAIL_SEGS,
        [FRAC_PI_2, 0.0, 0.0],
        true,
        true,
    );
    b.standard(MaterialKey::Gold).push_cylinder(
        [0.0, 1.20, -0.195],
        0.135,
        0.045,
        0.19,
        ROUND_DETAIL_SEGS,
        [-FRAC_PI_2, 0.0, 0.0],
        true,
        true,
    );
    // Top red signal dome.
    b.push_tapered_cyl_from_y(MaterialKey::VelvetRed, 0.0, 1.34, 0.0, 0.06, 0.12, 0.14, ROUND_DETAIL_SEGS);
    b
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::catalog::defs::catalog_spec;
    use crate::world::catalog::CatalogOriginKind;
    use std::collections::HashSet;

    fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
        [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
    }

    fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    }

    fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
        a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
    }

    #[test]
    fn all_landmark_cave_catalog_meshes_are_valid_cw_wound_and_within_spec_bounds() {
        const BOUNDS_TOL_M: f32 = 0.025;
        let mut seen = HashSet::new();

        for &id in LANDMARK_CAVE_ASSET_IDS {
            assert!(seen.insert(id), "Duplicate asset in LANDMARK_CAVE_ASSET_IDS: {id:?}");
            let spec = catalog_spec(id);
            let batch = build_landmark_cave_catalog_mesh(id)
                .unwrap_or_else(|| panic!("Missing mesh builder for {id:?} ('{}')", spec.slug));

            assert!(!batch.is_empty(), "Empty mesh batch for '{}'", spec.slug);
            assert!(batch.total_triangles() > 0, "Zero triangles for '{}'", spec.slug);

            for (_mat, buf) in batch.iter_surfaces() {
                assert_eq!(buf.positions.len(), buf.normals.len(), "Norm count mismatch on '{}'", spec.slug);
                assert_eq!(buf.positions.len(), buf.uvs.len(), "UV count mismatch on '{}'", spec.slug);
                for (p, n) in buf.positions.iter().zip(buf.normals.iter()) {
                    assert!(p.iter().all(|v| v.is_finite()), "Non-finite pos on '{}'", spec.slug);
                    assert!(n.iter().all(|v| v.is_finite()), "Non-finite normal on '{}'", spec.slug);
                    let n_len = dot3(*n, *n).sqrt();
                    assert!(
                        (n_len - 1.0).abs() < 1e-2,
                        "Non-unit normal (len={n_len}) on '{}'",
                        spec.slug
                    );
                }
                for tri in buf.indices.chunks_exact(3) {
                    let p0 = buf.positions[tri[0] as usize];
                    let p1 = buf.positions[tri[1] as usize];
                    let p2 = buf.positions[tri[2] as usize];
                    let n0 = buf.normals[tri[0] as usize];
                    let n1 = buf.normals[tri[1] as usize];
                    let n2 = buf.normals[tri[2] as usize];
                    let n_sum = [n0[0] + n1[0] + n2[0], n0[1] + n1[1] + n2[1], n0[2] + n1[2] + n2[2]];
                    let face_cross = cross3(sub3(p1, p0), sub3(p2, p0));
                    let winding = dot3(face_cross, n_sum);
                    assert!(
                        winding < 0.0,
                        "Expected Godot CW outward winding (<0) on '{}', got {winding}",
                        spec.slug
                    );
                }
            }

            let (min_m, max_m) = batch.aabb().expect("non-empty batch has AABB");
            for axis in 0..3 {
                assert!(
                    min_m[axis] >= spec.local_bounds_min_m[axis] - BOUNDS_TOL_M,
                    "'{}' axis {axis} min_m {} < spec min {}",
                    spec.slug,
                    min_m[axis],
                    spec.local_bounds_min_m[axis]
                );
                assert!(
                    max_m[axis] <= spec.local_bounds_max_m[axis] + BOUNDS_TOL_M,
                    "'{}' axis {axis} max_m {} > spec max {}",
                    spec.slug,
                    max_m[axis],
                    spec.local_bounds_max_m[axis]
                );
            }

            match spec.origin_kind {
                CatalogOriginKind::FloorGrounded => {
                    assert!(
                        min_m[1].abs() <= BOUNDS_TOL_M,
                        "FloorGrounded '{}' should rest at y=0, got min_y={}",
                        spec.slug,
                        min_m[1]
                    );
                }
                CatalogOriginKind::CeilingMounted => {
                    assert!(
                        max_m[1].abs() <= BOUNDS_TOL_M && min_m[1] < 0.0,
                        "CeilingMounted '{}' should hang below y=0, got y=[{}, {}]",
                        spec.slug,
                        min_m[1],
                        max_m[1]
                    );
                }
                CatalogOriginKind::CenterPivoted => {
                    assert!(
                        min_m[1] < 0.0 && max_m[1] > 0.0,
                        "CenterPivoted '{}' should straddle y=0, got y=[{}, {}]",
                        spec.slug,
                        min_m[1],
                        max_m[1]
                    );
                }
                other => panic!("Unexpected origin kind {other:?} in landmark_cave_meshes for '{}'", spec.slug),
            }
        }
    }

    #[test]
    fn non_landmark_cave_assets_return_none() {
        for id in [
            CatalogAssetId::LogCabin,
            CatalogAssetId::BedDoubleCoral,
            CatalogAssetId::TreeOak,
            CatalogAssetId::TrampolinePad,
            CatalogAssetId::HayBaleBlock,
        ] {
            assert!(
                build_landmark_cave_catalog_mesh(id).is_none(),
                "Expected None for non-landmark/cave asset {id:?}"
            );
        }
    }
}
