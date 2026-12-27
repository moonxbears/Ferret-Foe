//! Unified deterministic ambient crowd specification facade backed by [`crate::world::pedestrian_paths`] (Godot-free).
//!
//! Routes all island-wide outdoor ambient crowd generation through the single canonical
//! [`PedestrianTrafficSim`] so zero duplicate crowd placement paths exist.

use crate::world::builders::{NpcActivity, NpcRole};
use crate::world::map::{District, IslandMap};
use crate::world::pedestrian_paths::{PEDESTRIAN_TRAFFIC_SEED, PedestrianTrafficSim};

/// Canonical RNG seed shared with [`PedestrianTrafficSim`].
pub const AMBIENT_CROWD_SEED: u64 = PEDESTRIAN_TRAFFIC_SEED;

/// Pure-Rust snapshot descriptor for one spatially-streamed outdoor ambient pedestrian.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AmbientNpcSpec {
    /// Stable unique identifier matching `SimPedestrian::id`.
    pub id: usize,
    /// Visual archetype and ragdoll material role.
    pub role: NpcRole,
    /// Owning district used to apply Order-vs-Madness crowd animation multipliers.
    pub district: District,
    /// Default outdoor traversal behavior (`NpcActivity::PathWalk`).
    pub activity: NpcActivity,
    /// Whether this pedestrian starts in disciplined Order-mode marching.
    pub order_mode: bool,
    /// Initial world-space walking surface coordinate `[x, y, z]` in meters.
    pub pos: [f32; 3],
    /// Initial facing yaw around `+Y` in radians (`forward = (sin(yaw), 0, cos(yaw))`).
    pub yaw: f32,
}

/// Compute deterministic initial outdoor pedestrian specs across all 7 districts directly from
/// the canonical [`PedestrianTrafficSim`].
pub fn compute_ambient_crowd_spawns(map: &IslandMap) -> Vec<AmbientNpcSpec> {
    compute_ambient_crowd_spawns_for_order(map, &[false; 8])
}

/// Compute deterministic outdoor pedestrian specs with per-district `order_mode` flags applied.
pub fn compute_ambient_crowd_spawns_for_order(
    map: &IslandMap,
    order_districts: &[bool; 8],
) -> Vec<AmbientNpcSpec> {
    let sim = PedestrianTrafficSim::new(map);
    sim.pedestrians
        .iter()
        .map(|p| AmbientNpcSpec {
            id: p.id,
            role: p.role,
            district: p.district,
            activity: NpcActivity::PathWalk,
            order_mode: order_districts[p.district as usize],
            pos: p.pos,
            yaw: p.yaw_rad,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::map::{District, SEA_LEVEL};
    use std::collections::HashMap;

    #[test]
    fn ambient_crowds_are_deterministic_and_unique_ids() {
        let map = IslandMap::new();
        let a = compute_ambient_crowd_spawns(&map);
        let b = compute_ambient_crowd_spawns(&map);
        assert_eq!(a, b);
        for (idx, sp) in a.iter().enumerate() {
            assert_eq!(sp.id, idx);
            assert_eq!(sp.activity, NpcActivity::PathWalk);
            assert!(sp.yaw.is_finite());
            assert!(sp.pos.iter().all(|v| v.is_finite()));
            assert!(sp.pos[1] > SEA_LEVEL + 0.5);
        }
    }

    #[test]
    fn ambient_crowd_count_and_all_seven_districts_populated() {
        let map = IslandMap::new();
        let sim = PedestrianTrafficSim::new(&map);
        let specs = compute_ambient_crowd_spawns(&map);
        assert_eq!(specs.len(), sim.pedestrians.len());
        assert!(
            (235..=285).contains(&specs.len()),
            "expected 235..=285 unified path pedestrians, got {}",
            specs.len()
        );

        let mut counts: HashMap<District, usize> = HashMap::new();
        for p in &sim.pedestrians {
            *counts.entry(p.district).or_insert(0) += 1;
        }
        for d in [
            District::Frontier,
            District::Rural,
            District::Rurban,
            District::Suburban,
            District::PeriUrban,
            District::Urban,
            District::Megalopolis,
        ] {
            let n = counts.get(&d).copied().unwrap_or(0);
            assert!(n >= 15, "district {d:?} under-populated: {n}");
        }
    }
}
