//! World-space placement and read-only status views for the 12 authored secret caves and hidden areas (Godot-free).
//!
//! Coordinates are in Godot world meters (`+Y` up, `SEA_LEVEL = 0.0`). World positions are
//! computed deterministically from the canonical [`SECRET_SITES`] registry anchored at
//! `map.height(spec.x_m, spec.z_m)` via [`local_to_world_arr`].

use crate::world::caves::{
    SECRET_SITES, SecretSiteId, SecretSiteKind, local_to_world_arr,
};
use crate::world::map::{District, IslandMap};

/// 3D sphere pickup radius (meters) for collecting an Ancient Ferret Relic inside a secret site.
pub const SECRET_RELIC_PICKUP_RADIUS_M: f32 = 2.6;

/// Precomputed world-space anchors, lore, and reward data for one secret cave or hidden area.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SecretSiteWorldPlacement {
    /// Canonical identifier (`0..SECRET_SITE_COUNT`).
    pub id: SecretSiteId,
    /// Structural archetype (`CaveSystem` vs `SecretArea`).
    pub kind: SecretSiteKind,
    /// Full display name (shown once discovered).
    pub name: &'static str,
    /// Compact label for map pins and HUD badges.
    pub short_name: &'static str,
    /// Spoiler-free clue shown in the Journal before discovery.
    pub clue: &'static str,
    /// Flavor lore revealed in the Journal after discovery.
    pub lore: &'static str,
    /// Display name of the unique relic hidden inside this site.
    pub relic_name: &'static str,
    /// Island district containing the site.
    pub district: District,
    /// World-space `[x, y, z]` ground anchor of the secret site exterior/interior origin.
    pub entrance_pos: [f32; 3],
    /// World-space `[x, y, z]` center of the discovery trigger sphere.
    pub discovery_pos: [f32; 3],
    /// Radius in meters of the discovery trigger sphere.
    pub discovery_radius_m: f32,
    /// World-space `[x, y, z]` position of the Ancient Ferret Relic.
    pub relic_pos: [f32; 3],
    /// World-space `[x, y, z]` safe landing point just outside the `+Z` entrance mouth.
    pub fast_travel_pos: [f32; 3],
    /// Chaos score bonus awarded on first discovery.
    pub discovery_reward_points: u32,
    /// Chaos score bonus awarded when collecting the relic.
    pub relic_reward_points: u32,
}

/// Copyable, allocation-free status snapshot for UI, Activity Journal, and Master Map pins.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SecretStatusView {
    /// Canonical identifier (`0..SECRET_SITE_COUNT`).
    pub id: SecretSiteId,
    /// Structural archetype (`CaveSystem` vs `SecretArea`).
    pub kind: SecretSiteKind,
    /// Island district containing the site.
    pub district: District,
    /// Full display name.
    pub name: &'static str,
    /// Compact label for map pins and badges.
    pub short_name: &'static str,
    /// Spoiler-free clue for undiscovered Journal cards.
    pub clue: &'static str,
    /// Lore blurb revealed after discovery.
    pub lore: &'static str,
    /// Unique hidden relic name.
    pub relic_name: &'static str,
    /// Whether the player has discovered this site.
    pub discovered: bool,
    /// Whether the player has collected this site's relic.
    pub relic_found: bool,
    /// World-space `[x, y, z]` ground anchor of the site.
    pub entrance_pos: [f32; 3],
    /// World-space `[x, y, z]` safe fast-travel landing position outside the entrance.
    pub fast_travel_pos: [f32; 3],
}

/// Builds deterministic world-space placements for all 12 secret sites from [`SECRET_SITES`].
pub fn build_secret_sites(map: &IslandMap) -> Vec<SecretSiteWorldPlacement> {
    SECRET_SITES
        .iter()
        .map(|spec| {
            let ground_y_m = map.height(spec.x_m, spec.z_m);
            let origin = [spec.x_m, ground_y_m, spec.z_m];
            let discovery_pos =
                local_to_world_arr(origin, spec.yaw_rad, spec.discovery_offset_local);
            let relic_pos = local_to_world_arr(origin, spec.yaw_rad, spec.relic_offset_local);
            let mut fast_travel_pos =
                local_to_world_arr(origin, spec.yaw_rad, spec.fast_travel_offset_local);
            // Snap fast-travel pad Y to local terrain height so sloped mouths never sink/float.
            fast_travel_pos[1] =
                map.height(fast_travel_pos[0], fast_travel_pos[2]) + spec.fast_travel_offset_local[1];

            SecretSiteWorldPlacement {
                id: spec.id,
                kind: spec.kind,
                name: spec.name,
                short_name: spec.short_name,
                clue: spec.clue,
                lore: spec.lore,
                relic_name: spec.relic_name,
                district: spec.district,
                entrance_pos: origin,
                discovery_pos,
                discovery_radius_m: spec.discovery_radius_m,
                relic_pos,
                fast_travel_pos,
                discovery_reward_points: spec.discovery_reward_points,
                relic_reward_points: spec.relic_reward_points,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::caves::SECRET_SITE_COUNT;
    use std::collections::HashSet;

    fn is_finite_vec3(v: [f32; 3]) -> bool {
        v.iter().all(|c| c.is_finite())
    }

    #[test]
    fn secret_sites_match_count_are_finite_above_water_and_distinct() {
        let map = IslandMap::new();
        let sites_a = build_secret_sites(&map);
        let sites_b = build_secret_sites(&map);

        assert_eq!(sites_a.len(), SECRET_SITE_COUNT);
        assert_eq!(sites_a, sites_b);

        let mut names = HashSet::new();
        let mut relic_names = HashSet::new();
        for (idx, site) in sites_a.iter().enumerate() {
            assert_eq!(site.id as usize, idx);
            assert!(names.insert(site.name), "Duplicate site name: {}", site.name);
            assert!(
                relic_names.insert(site.relic_name),
                "Duplicate relic name: {}",
                site.relic_name
            );
            assert!(is_finite_vec3(site.entrance_pos));
            assert!(is_finite_vec3(site.discovery_pos));
            assert!(is_finite_vec3(site.relic_pos));
            assert!(is_finite_vec3(site.fast_travel_pos));
            assert!(site.discovery_radius_m > 0.0);
            assert!(site.discovery_reward_points > 0);
            assert!(site.relic_reward_points > 0);
            assert!(
                site.entrance_pos[1] > 0.0,
                "Site {} entrance not above water: y={}",
                site.name,
                site.entrance_pos[1]
            );
            assert!(
                site.fast_travel_pos[1] > 0.0,
                "Site {} fast_travel_pos not above water: y={}",
                site.name,
                site.fast_travel_pos[1]
            );
        }

        for i in 0..sites_a.len() {
            for j in (i + 1)..sites_a.len() {
                let dx = sites_a[i].entrance_pos[0] - sites_a[j].entrance_pos[0];
                let dz = sites_a[i].entrance_pos[2] - sites_a[j].entrance_pos[2];
                assert!(
                    dx.hypot(dz) > 10.0,
                    "Sites {} and {} are too close",
                    sites_a[i].name,
                    sites_a[j].name
                );
            }
        }
    }
}
