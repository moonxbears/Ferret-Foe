//! Canonical registry of all 12 authored secret caves and hidden areas across the island (Godot-free).
//!
//! Coordinates are authored and unit-tested against [`IslandMap::new`] and
//! [`compute_district_layouts`] so every site sits on dry land inside its declared district,
//! clears all roads, rails, bridges, rivers, ponds, landmarks, skyline spires, sightline wedges,
//! and district building OBBs, and keeps its fast-travel landing pad dry just outside `+Z`.

use crate::world::caves::geometry::{
    CAVE_SYSTEM_DISCOVERY_OFFSET_LOCAL, CAVE_SYSTEM_FAST_TRAVEL_OFFSET_LOCAL,
    CAVE_SYSTEM_RELIC_OFFSET_LOCAL, SECRET_AREA_DISCOVERY_OFFSET_LOCAL,
    SECRET_AREA_FAST_TRAVEL_OFFSET_LOCAL, SECRET_AREA_RELIC_OFFSET_LOCAL,
};
use crate::world::map::District;

/// Total number of authored secret sites (6 `CaveSystem`s + 6 `SecretArea`s).
pub const SECRET_SITE_COUNT: usize = 12;
/// Number of large multi-chamber cave systems.
pub const CAVE_SYSTEM_COUNT: usize = 6;
/// Number of compact hidden grottos, cellars, bunkers, and vaults.
pub const SECRET_AREA_COUNT: usize = 6;

/// Size and structural archetype of a secret site.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SecretSiteKind {
    CaveSystem,
    SecretArea,
}

/// Visual, architectural, and prop theme for a cave or secret area.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CaveTheme {
    CrystalMine,
    WaterfallGrotto,
    SmugglerDen,
    Glowshroom,
    SeaCave,
    AncientVault,
    MaintenanceTunnel,
}

/// Canonical identifier for all 12 secret caves and hidden areas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(usize)]
pub enum SecretSiteId {
    // CaveSystems (6)
    WhisperingCrystalCaverns = 0,
    TwinFallsGrotto = 1,
    BluffHollowSmugglerDen = 2,
    GlowshroomWarren = 3,
    BasaltTideVault = 4,
    StarFortCatacombs = 5,
    // SecretAreas (6)
    AlpineTarnShrine = 6,
    OrchardRootCellar = 7,
    CulDeSacBunkerHideout = 8,
    FreightYardHiddenVault = 9,
    SeawallSmugglerArch = 10,
    StargazerSubVault = 11,
}

impl SecretSiteId {
    /// Total number of secret sites.
    pub const COUNT: usize = SECRET_SITE_COUNT;

    /// Ordered catalog of every secret site identifier matching [`SECRET_SITES`].
    pub const ALL: [SecretSiteId; SECRET_SITE_COUNT] = [
        Self::WhisperingCrystalCaverns,
        Self::TwinFallsGrotto,
        Self::BluffHollowSmugglerDen,
        Self::GlowshroomWarren,
        Self::BasaltTideVault,
        Self::StarFortCatacombs,
        Self::AlpineTarnShrine,
        Self::OrchardRootCellar,
        Self::CulDeSacBunkerHideout,
        Self::FreightYardHiddenVault,
        Self::SeawallSmugglerArch,
        Self::StargazerSubVault,
    ];

    /// Resolve a `SecretSiteId` from its `0..SECRET_SITE_COUNT` index.
    pub fn from_index(idx: usize) -> Option<Self> {
        Self::ALL.get(idx).copied()
    }

    /// Unique `snake_case` identifier slug used for save state, baking, and debug UI.
    pub fn slug(self) -> &'static str {
        match self {
            Self::WhisperingCrystalCaverns => "whispering_crystal_caverns",
            Self::TwinFallsGrotto => "twin_falls_grotto",
            Self::BluffHollowSmugglerDen => "bluff_hollow_smuggler_den",
            Self::GlowshroomWarren => "glowshroom_warren",
            Self::BasaltTideVault => "basalt_tide_vault",
            Self::StarFortCatacombs => "star_fort_catacombs",
            Self::AlpineTarnShrine => "alpine_tarn_shrine",
            Self::OrchardRootCellar => "orchard_root_cellar",
            Self::CulDeSacBunkerHideout => "cul_de_sac_bunker_hideout",
            Self::FreightYardHiddenVault => "freight_yard_hidden_vault",
            Self::SeawallSmugglerArch => "seawall_smuggler_arch",
            Self::StargazerSubVault => "stargazer_sub_vault",
        }
    }

    /// Static authored specification for this site.
    pub fn spec(self) -> &'static SecretSiteSpec {
        &SECRET_SITES[self as usize]
    }
}

/// Authored world placement, lore, reward, and geometry metadata for one secret site.
#[derive(Debug, Clone, Copy)]
pub struct SecretSiteSpec {
    pub id: SecretSiteId,
    pub kind: SecretSiteKind,
    pub theme: CaveTheme,
    pub name: &'static str,
    pub short_name: &'static str,
    pub clue: &'static str,
    pub lore: &'static str,
    pub district: District,
    pub x_m: f32,
    pub z_m: f32,
    /// Facing yaw in radians; local `+Z` entrance faces `(sin(yaw), 0, cos(yaw))`.
    pub yaw_rad: f32,
    pub exterior_radius_m: f32,
    pub discovery_radius_m: f32,
    pub discovery_offset_local: [f32; 3],
    pub relic_offset_local: [f32; 3],
    pub relic_name: &'static str,
    pub fast_travel_offset_local: [f32; 3],
    pub seed: u64,
    pub discovery_reward_points: u32,
    pub relic_reward_points: u32,
}

/// Transform a local offset relative to `origin` and `yaw_rad` into world space.
/// Matches `world::builders::local_to_world` where local `+Z` faces `(sin(yaw), 0, cos(yaw))`.
#[inline]
pub fn local_to_world_arr(origin: [f32; 3], yaw_rad: f32, local: [f32; 3]) -> [f32; 3] {
    let (s, c) = yaw_rad.sin_cos();
    [
        origin[0] + local[0] * c + local[2] * s,
        origin[1] + local[1],
        origin[2] - local[0] * s + local[2] * c,
    ]
}

/// Canonical authored catalog of all 12 secret sites covering all 7 land districts.
pub const SECRET_SITES: [SecretSiteSpec; SECRET_SITE_COUNT] = [
    // ---- CAVE SYSTEMS (6) ----
    SecretSiteSpec {
        id: SecretSiteId::WhisperingCrystalCaverns,
        kind: SecretSiteKind::CaveSystem,
        theme: CaveTheme::CrystalMine,
        name: "Whispering Crystal Caverns",
        short_name: "Crystal Caverns",
        clue: "Look for glowing cyan shards tucked into the high NW Frontier ridge.",
        lore: "An abandoned prospector drift humming with resonant quartz veins and old timber props.",
        district: District::Frontier,
        x_m: -1585.0,
        z_m: -320.0,
        yaw_rad: 1.57,
        exterior_radius_m: 16.0,
        discovery_radius_m: 6.5,
        discovery_offset_local: CAVE_SYSTEM_DISCOVERY_OFFSET_LOCAL,
        relic_offset_local: CAVE_SYSTEM_RELIC_OFFSET_LOCAL,
        relic_name: "Prism Ferret Idol",
        fast_travel_offset_local: CAVE_SYSTEM_FAST_TRAVEL_OFFSET_LOCAL,
        seed: 0xCA7E_0001,
        discovery_reward_points: 250,
        relic_reward_points: 600,
    },
    SecretSiteSpec {
        id: SecretSiteId::TwinFallsGrotto,
        kind: SecretSiteKind::CaveSystem,
        theme: CaveTheme::WaterfallGrotto,
        name: "Twin Falls Grotto",
        short_name: "Falls Grotto",
        clue: "Search the mossy cliffs overlooking the southwest twin waterfall cove.",
        lore: "Mist-cooled limestone chambers carved behind the Frontier amphitheater shelf.",
        district: District::Frontier,
        x_m: -1420.0,
        z_m: 440.0,
        yaw_rad: 0.65,
        exterior_radius_m: 16.0,
        discovery_radius_m: 6.5,
        discovery_offset_local: CAVE_SYSTEM_DISCOVERY_OFFSET_LOCAL,
        relic_offset_local: CAVE_SYSTEM_RELIC_OFFSET_LOCAL,
        relic_name: "Cascade Shell Relic",
        fast_travel_offset_local: CAVE_SYSTEM_FAST_TRAVEL_OFFSET_LOCAL,
        seed: 0xCA7E_0002,
        discovery_reward_points: 250,
        relic_reward_points: 600,
    },
    SecretSiteSpec {
        id: SecretSiteId::BluffHollowSmugglerDen,
        kind: SecretSiteKind::CaveSystem,
        theme: CaveTheme::SmugglerDen,
        name: "Bluff Hollow Smuggler Den",
        short_name: "Smuggler Den",
        clue: "Check the tree-lined western Rural hillside south of the highway bridge.",
        lore: "Lantern-lit timber galleries where island cider runners stashed their brightest shiny loot.",
        district: District::Rural,
        x_m: -510.0,
        z_m: 305.0,
        yaw_rad: 1.57,
        exterior_radius_m: 16.0,
        discovery_radius_m: 6.5,
        discovery_offset_local: CAVE_SYSTEM_DISCOVERY_OFFSET_LOCAL,
        relic_offset_local: CAVE_SYSTEM_RELIC_OFFSET_LOCAL,
        relic_name: "Cider Baron Medallion",
        fast_travel_offset_local: CAVE_SYSTEM_FAST_TRAVEL_OFFSET_LOCAL,
        seed: 0xCA7E_0003,
        discovery_reward_points: 250,
        relic_reward_points: 600,
    },
    SecretSiteSpec {
        id: SecretSiteId::GlowshroomWarren,
        kind: SecretSiteKind::CaveSystem,
        theme: CaveTheme::Glowshroom,
        name: "Glowshroom Warren",
        short_name: "Glowshroom",
        clue: "Follow teal mushroom caps hiding along the rolling Rurban ridge.",
        lore: "Bioluminescent fungal tunnels where giant amber caps bounce unruly ferrets skyward.",
        district: District::Rurban,
        x_m: -185.0,
        z_m: -360.0,
        yaw_rad: 1.57,
        exterior_radius_m: 16.0,
        discovery_radius_m: 6.5,
        discovery_offset_local: CAVE_SYSTEM_DISCOVERY_OFFSET_LOCAL,
        relic_offset_local: CAVE_SYSTEM_RELIC_OFFSET_LOCAL,
        relic_name: "Spore Lantern Crown",
        fast_travel_offset_local: CAVE_SYSTEM_FAST_TRAVEL_OFFSET_LOCAL,
        seed: 0xCA7E_0004,
        discovery_reward_points: 250,
        relic_reward_points: 600,
    },
    SecretSiteSpec {
        id: SecretSiteId::BasaltTideVault,
        kind: SecretSiteKind::CaveSystem,
        theme: CaveTheme::SeaCave,
        name: "Basalt Tide Vault",
        short_name: "Tide Vault",
        clue: "Explore the rugged southeast Megalopolis basalt cliffs east of Carnival Pier.",
        lore: "A sea-carved basalt chamber echoing with surf and ringed by ancient harbor brass.",
        district: District::Megalopolis,
        x_m: 1685.0,
        z_m: 240.0,
        yaw_rad: 2.35,
        exterior_radius_m: 16.0,
        discovery_radius_m: 6.5,
        discovery_offset_local: CAVE_SYSTEM_DISCOVERY_OFFSET_LOCAL,
        relic_offset_local: CAVE_SYSTEM_RELIC_OFFSET_LOCAL,
        relic_name: "Tidekeeper Compass",
        fast_travel_offset_local: CAVE_SYSTEM_FAST_TRAVEL_OFFSET_LOCAL,
        seed: 0xCA7E_0005,
        discovery_reward_points: 300,
        relic_reward_points: 700,
    },
    SecretSiteSpec {
        id: SecretSiteId::StarFortCatacombs,
        kind: SecretSiteKind::CaveSystem,
        theme: CaveTheme::AncientVault,
        name: "Star Fort Catacombs",
        short_name: "Fort Catacombs",
        clue: "Inspect the coastal bastion ridge just south of Historic Fort.",
        lore: "Vaulted stone ammunition tunnels repurposed as a glittering secret archive.",
        district: District::Megalopolis,
        x_m: 1725.0,
        z_m: 95.0,
        yaw_rad: 1.57,
        exterior_radius_m: 16.0,
        discovery_radius_m: 6.5,
        discovery_offset_local: CAVE_SYSTEM_DISCOVERY_OFFSET_LOCAL,
        relic_offset_local: CAVE_SYSTEM_RELIC_OFFSET_LOCAL,
        relic_name: "Bastion Signet",
        fast_travel_offset_local: CAVE_SYSTEM_FAST_TRAVEL_OFFSET_LOCAL,
        seed: 0xCA7E_0006,
        discovery_reward_points: 300,
        relic_reward_points: 700,
    },
    // ---- SECRET AREAS (6) ----
    SecretSiteSpec {
        id: SecretSiteId::AlpineTarnShrine,
        kind: SecretSiteKind::SecretArea,
        theme: CaveTheme::AncientVault,
        name: "Alpine Tarn Shrine",
        short_name: "Tarn Shrine",
        clue: "Circle the quiet slopes overlooking Frontier Alpine Tarn.",
        lore: "A mossy stone recess built by early island cartographers to guard a golden paw charm.",
        district: District::Frontier,
        x_m: -1350.0,
        z_m: 210.0,
        yaw_rad: 0.75,
        exterior_radius_m: 10.5,
        discovery_radius_m: 5.5,
        discovery_offset_local: SECRET_AREA_DISCOVERY_OFFSET_LOCAL,
        relic_offset_local: SECRET_AREA_RELIC_OFFSET_LOCAL,
        relic_name: "Tarn Pilgrim Charm",
        fast_travel_offset_local: SECRET_AREA_FAST_TRAVEL_OFFSET_LOCAL,
        seed: 0xA2EA_0007,
        discovery_reward_points: 150,
        relic_reward_points: 400,
    },
    SecretSiteSpec {
        id: SecretSiteId::OrchardRootCellar,
        kind: SecretSiteKind::SecretArea,
        theme: CaveTheme::SmugglerDen,
        name: "Orchard Root Cellar",
        short_name: "Root Cellar",
        clue: "Peek behind the rolling meadows northeast of Apple Orchard Market.",
        lore: "A cool earth-banked cellar bursting with cider barrels, pumpkins, and a tucked-away relic.",
        district: District::Rural,
        x_m: -420.0,
        z_m: -290.0,
        yaw_rad: 0.9,
        exterior_radius_m: 10.5,
        discovery_radius_m: 5.5,
        discovery_offset_local: SECRET_AREA_DISCOVERY_OFFSET_LOCAL,
        relic_offset_local: SECRET_AREA_RELIC_OFFSET_LOCAL,
        relic_name: "Golden Apple Core",
        fast_travel_offset_local: SECRET_AREA_FAST_TRAVEL_OFFSET_LOCAL,
        seed: 0xA2EA_0008,
        discovery_reward_points: 150,
        relic_reward_points: 400,
    },
    SecretSiteSpec {
        id: SecretSiteId::CulDeSacBunkerHideout,
        kind: SecretSiteKind::SecretArea,
        theme: CaveTheme::MaintenanceTunnel,
        name: "Cul-de-Sac Bunker Hideout",
        short_name: "Bunker Hideout",
        clue: "Scout the grassy park hills on the quiet edge of Suburban neighborhoods.",
        lore: "A forgotten retro utility bunker outfitted with warm bulbs and pilfered backyard treasures.",
        district: District::Suburban,
        x_m: 140.0,
        z_m: -120.0,
        yaw_rad: 0.0,
        exterior_radius_m: 10.5,
        discovery_radius_m: 5.5,
        discovery_offset_local: SECRET_AREA_DISCOVERY_OFFSET_LOCAL,
        relic_offset_local: SECRET_AREA_RELIC_OFFSET_LOCAL,
        relic_name: "Gnome Syndicate Key",
        fast_travel_offset_local: SECRET_AREA_FAST_TRAVEL_OFFSET_LOCAL,
        seed: 0xA2EA_0009,
        discovery_reward_points: 150,
        relic_reward_points: 400,
    },
    SecretSiteSpec {
        id: SecretSiteId::FreightYardHiddenVault,
        kind: SecretSiteKind::SecretArea,
        theme: CaveTheme::MaintenanceTunnel,
        name: "Freight Yard Hidden Vault",
        short_name: "Freight Vault",
        clue: "Check the embankment pockets along the Peri-Urban commercial belt.",
        lore: "A steel-braced drainage vault lined with hazard cones and a locked brass keepsake.",
        district: District::PeriUrban,
        x_m: 500.0,
        z_m: -340.0,
        yaw_rad: 1.57,
        exterior_radius_m: 10.5,
        discovery_radius_m: 5.5,
        discovery_offset_local: SECRET_AREA_DISCOVERY_OFFSET_LOCAL,
        relic_offset_local: SECRET_AREA_RELIC_OFFSET_LOCAL,
        relic_name: "Brass Dispatch Whistle",
        fast_travel_offset_local: SECRET_AREA_FAST_TRAVEL_OFFSET_LOCAL,
        seed: 0xA2EA_000A,
        discovery_reward_points: 150,
        relic_reward_points: 400,
    },
    SecretSiteSpec {
        id: SecretSiteId::SeawallSmugglerArch,
        kind: SecretSiteKind::SecretArea,
        theme: CaveTheme::SeaCave,
        name: "Seawall Smuggler Arch",
        short_name: "Seawall Arch",
        clue: "Look between southern Urban blocks west of the Seafood Market.",
        lore: "A half-hidden masonry arch tucked behind the harbor embankment with fish crates galore.",
        district: District::Urban,
        x_m: 720.0,
        z_m: 595.0,
        yaw_rad: 0.4,
        exterior_radius_m: 10.5,
        discovery_radius_m: 5.5,
        discovery_offset_local: SECRET_AREA_DISCOVERY_OFFSET_LOCAL,
        relic_offset_local: SECRET_AREA_RELIC_OFFSET_LOCAL,
        relic_name: "Harbor Master Seal",
        fast_travel_offset_local: SECRET_AREA_FAST_TRAVEL_OFFSET_LOCAL,
        seed: 0xA2EA_000B,
        discovery_reward_points: 175,
        relic_reward_points: 450,
    },
    SecretSiteSpec {
        id: SecretSiteId::StargazerSubVault,
        kind: SecretSiteKind::SecretArea,
        theme: CaveTheme::AncientVault,
        name: "Stargazer Sub-Vault",
        short_name: "Stargazer Vault",
        clue: "Inspect the quiet coastal terrace just east of Carnival Pier.",
        lore: "A brass-inlaid meridian cellar aligned with the Observation Dome skyline.",
        district: District::Megalopolis,
        x_m: 1590.0,
        z_m: 268.0,
        yaw_rad: 2.35,
        exterior_radius_m: 10.5,
        discovery_radius_m: 5.5,
        discovery_offset_local: SECRET_AREA_DISCOVERY_OFFSET_LOCAL,
        relic_offset_local: SECRET_AREA_RELIC_OFFSET_LOCAL,
        relic_name: "Astrolabe Ferret Medallion",
        fast_travel_offset_local: SECRET_AREA_FAST_TRAVEL_OFFSET_LOCAL,
        seed: 0xA2EA_000C,
        discovery_reward_points: 175,
        relic_reward_points: 450,
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::districts::{SKYLINE_SPIRES, compute_district_layouts};
    use crate::world::dressing::spatial::{Obb2, in_any_pond, near_any_bridge_or_approach};
    use crate::world::landmarks::LANDMARKS;
    use crate::world::map::{IslandMap, SKYLINE_SPIRE_PLINTH_EXTRA_M, SKYLINE_SPIRE_YAW_RAD};
    use crate::world::terrain_chunk::in_museum_bay_sightline_wedge;
    use std::collections::HashSet;
    use std::f32::consts::TAU;

    fn site_check_errors(
        spec: &SecretSiteSpec,
        map: &IslandMap,
        building_obbs: &[Obb2],
    ) -> Vec<String> {
        let mut errs = Vec::new();
        let x = spec.x_m;
        let z = spec.z_m;
        let r = spec.exterior_radius_m;

        let d = map.district_at(x, z);
        if d != spec.district {
            errs.push(format!("district expected {:?}, got {d:?}", spec.district));
        }
        let h = map.height(x, z);
        if !map.is_land(x, z) || h <= 2.2 {
            errs.push(format!("center not dry land >2.2m: land={} h={h:.2}", map.is_land(x, z)));
        }

        let ring_min_h = if spec.theme == CaveTheme::SeaCave {
            0.8
        } else {
            0.01
        };
        for i in 0..16 {
            let a = (i as f32 / 16.0) * TAU;
            let px = x + a.cos() * r;
            let pz = z + a.sin() * r;
            let ph = map.height(px, pz);
            if !map.is_land(px, pz) || ph <= ring_min_h {
                errs.push(format!("ring[{i}] ({px:.1},{pz:.1}) low/wet: land={} h={ph:.2}", map.is_land(px, pz)));
                break;
            }
        }

        let (road_clr, road_kind) = map.road_corridor.query_outer_clearance(x, z, r + 3.0);
        if road_clr < r + 3.0 {
            errs.push(format!("road {road_kind:?} clr={road_clr:.2} < {:.1}", r + 3.0));
        }
        let rail_d = map.rail_dist(x, z);
        if rail_d <= r + 8.0 {
            errs.push(format!("rail_dist={rail_d:.2} <= {:.1}", r + 8.0));
        }
        if map.near_bridge(x, z, r + 12.0) || near_any_bridge_or_approach(map, x, z, r + 12.0) {
            errs.push("too close to bridge/approach".into());
        }
        let (riv_d, riv_w, _) = map.river_dist(x, z);
        if riv_d <= riv_w + r + 4.0 {
            errs.push(format!("river_dist={riv_d:.2} <= {:.1}", riv_w + r + 4.0));
        }
        if in_any_pond(map, x, z, r) {
            errs.push("overlaps pond".into());
        }
        for lm in LANDMARKS.iter() {
            let dist = (x - lm.x).hypot(z - lm.z);
            let min_d = lm.id.building_clear_radius_m() + r + 6.0;
            if dist <= min_d {
                errs.push(format!("landmark {:?} dist={dist:.1} <= {min_d:.1}", lm.id));
            }
        }
        for (i, &(sx, sz, sw, _)) in SKYLINE_SPIRES.iter().enumerate() {
            let half = sw * 0.5 + SKYLINE_SPIRE_PLINTH_EXTRA_M * 0.5;
            let spire_obb = Obb2 {
                cx: sx,
                cz: sz,
                hx: half,
                hz: half,
                yaw: SKYLINE_SPIRE_YAW_RAD,
            };
            if spire_obb.contains_point_within(x, z, r + 6.0) {
                errs.push(format!("skyline spire {i} overlap"));
            }
        }
        if in_museum_bay_sightline_wedge(x, z) {
            errs.push("inside museum bay sightline wedge".into());
        }
        for obb in building_obbs {
            if obb.contains_point_within(x, z, r + 1.0) {
                errs.push(format!("overlaps district building at ({:.1},{:.1})", obb.cx, obb.cz));
                break;
            }
        }

        let ft = local_to_world_arr([x, h, z], spec.yaw_rad, spec.fast_travel_offset_local);
        let ft_h = map.height(ft[0], ft[2]);
        if !map.is_land(ft[0], ft[2]) || ft_h <= ring_min_h.max(0.5) {
            errs.push(format!("fast travel ({:.1},{:.1}) low/wet: land={} h={ft_h:.2}", ft[0], ft[2], map.is_land(ft[0], ft[2])));
        }
        let ft_local_dist = spec.fast_travel_offset_local[0].hypot(spec.fast_travel_offset_local[2]);
        if ft_local_dist < r - 1.5 {
            errs.push(format!("fast travel inside exterior shell: {ft_local_dist:.1} < {r:.1}"));
        }
        let (ft_road_clr, _) = map.road_corridor.query_outer_clearance(ft[0], ft[2], 3.0);
        if ft_road_clr < 0.0 {
            errs.push(format!("fast travel inside road: clr={ft_road_clr:.2}"));
        }

        errs
    }

    fn collect_building_obbs(map: &IslandMap) -> Vec<Obb2> {
        let layouts = compute_district_layouts(map);
        let mut out = Vec::new();
        for (_, _, items) in layouts.as_scenes() {
            for it in items {
                if it.kind.is_building() {
                    let he = it.kind.footprint_half_extents();
                    out.push(Obb2 {
                        cx: it.x,
                        cz: it.z,
                        hx: he[0] * it.scale,
                        hz: he[1] * it.scale,
                        yaw: it.yaw_rad,
                    });
                }
            }
        }
        out
    }

    #[test]
    fn registry_ids_slugs_and_counts_are_valid() {
        assert_eq!(SECRET_SITES.len(), SECRET_SITE_COUNT);
        let mut slugs = HashSet::new();
        let mut names = HashSet::new();
        let mut districts = HashSet::new();
        let mut caves = 0;
        let mut areas = 0;
        for (i, spec) in SECRET_SITES.iter().enumerate() {
            assert_eq!(spec.id as usize, i);
            assert_eq!(SecretSiteId::from_index(i), Some(spec.id));
            let slug = spec.id.slug();
            assert!(!slug.is_empty());
            assert!(slug.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_'));
            assert!(slugs.insert(slug), "duplicate slug {slug}");
            assert!(names.insert(spec.name), "duplicate name {}", spec.name);
            districts.insert(spec.district);
            match spec.kind {
                SecretSiteKind::CaveSystem => caves += 1,
                SecretSiteKind::SecretArea => areas += 1,
            }
        }
        assert_eq!(caves, CAVE_SYSTEM_COUNT);
        assert_eq!(areas, SECRET_AREA_COUNT);
        assert_eq!(districts.len(), 7, "must cover all 7 land districts");
        assert!(SecretSiteId::from_index(SECRET_SITE_COUNT).is_none());
    }

    #[test]
    fn all_secret_sites_clear_terrain_networks_landmarks_and_buildings() {
        let map = IslandMap::new();
        let building_obbs = collect_building_obbs(&map);

        let mut failures = Vec::new();
        for spec in &SECRET_SITES {
            let errs = site_check_errors(spec, &map, &building_obbs);
            if !errs.is_empty() {
                failures.push(format!("{:?} ({:.1},{:.1}): {}", spec.id, spec.x_m, spec.z_m, errs.join("; ")));
            }
        }
        // Check pairwise spacing so no two caves overlap.
        for i in 0..SECRET_SITES.len() {
            for j in (i + 1)..SECRET_SITES.len() {
                let a = &SECRET_SITES[i];
                let b = &SECRET_SITES[j];
                let d = (a.x_m - b.x_m).hypot(a.z_m - b.z_m);
                let min_d = a.exterior_radius_m + b.exterior_radius_m + 12.0;
                if d <= min_d {
                    failures.push(format!("Pair {:?} & {:?} too close: {d:.1} <= {min_d:.1}", a.id, b.id));
                }
            }
        }
        assert!(failures.is_empty(), "Invalid secret site placements:\n{}", failures.join("\n"));
    }

    #[test]
    fn local_to_world_arr_matches_forward_plus_z_convention() {
        let origin = [10.0, 2.0, 20.0];
        let p0 = local_to_world_arr(origin, 0.0, [0.0, 1.0, 5.0]);
        assert!((p0[0] - 10.0).abs() < 1e-4 && (p0[1] - 3.0).abs() < 1e-4 && (p0[2] - 25.0).abs() < 1e-4);

        let p90 = local_to_world_arr(origin, std::f32::consts::FRAC_PI_2, [0.0, 0.0, 5.0]);
        assert!((p90[0] - 15.0).abs() < 1e-4 && (p90[2] - 20.0).abs() < 1e-4);
    }
}
