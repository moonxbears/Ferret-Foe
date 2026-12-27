//! Authored Timed Sprint Checkpoint Races across iconic island routes (Godot-free).
//!
//! Defines [`RACE_COUNT`] (`6`) sequential checkpoint sprint races spanning Frontier, Rural,
//! Suburban, Urban, Central Suspension Bridge, and Megalopolis routes. All race start beacons and
//! ground gates are guaranteed to sit on strictly dry land (`height > 0.8 m`), while bridge-span
//! gates sit cleanly above the authored bridge deck surface.

use crate::game::activities::{MedalTier, resolve_dry_pos};
use crate::world::map::{District, IslandMap};

/// Total number of Timed Sprint Checkpoint Races across the island.
pub const RACE_COUNT: usize = 6;
/// Maximum number of sequential checkpoint gates in any single sprint race.
pub const RACE_MAX_GATES: usize = 6;
/// Default 3D pass-through detection radius (meters) for sprint race checkpoint gates.
pub const RACE_GATE_PASS_RADIUS_M: f32 = 6.5;

const GATE_HOVER_Y_M: f32 = 1.6;
const BRIDGE_START_APPROACH_M: f32 = 42.0;

/// Single sequential checkpoint gate along a [`RaceSpec`] course.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RaceGateSpec {
    /// Zero-based gate sequence index (`0..gates.len()`).
    pub index: usize,
    /// World-space `[x, y, z]` center of the checkpoint gate in meters.
    pub pos: [f32; 3],
    /// Facing yaw around `+Y` in radians aligned along the race path.
    pub yaw_rad: f32,
    /// 3D pass-through detection radius in meters.
    pub radius_m: f32,
    /// `true` when this gate sits on an elevated bay bridge deck rather than natural terrain.
    pub on_bridge: bool,
}

/// Authored definition for one Timed Sprint Checkpoint Race.
#[derive(Debug, Clone, PartialEq)]
pub struct RaceSpec {
    /// Zero-based race index (`0..RACE_COUNT`).
    pub id: usize,
    /// Race title shown in beacons, banners, and journal.
    pub title: &'static str,
    /// Route summary line.
    pub subtitle: &'static str,
    /// Primary district where the race begins.
    pub district: District,
    /// Dry ground-level `[x, y, z]` start beacon position in meters.
    pub start_pos: [f32; 3],
    /// Initial facing yaw around `+Y` pointing toward gate 0.
    pub start_yaw_rad: f32,
    /// Ordered sequence of 4–6 checkpoint gates.
    pub gates: Vec<RaceGateSpec>,
    /// Maximum elapsed time (seconds) to earn a Gold medal.
    pub gold_par_secs: f32,
    /// Maximum elapsed time (seconds) to earn a Silver medal.
    pub silver_par_secs: f32,
    /// Maximum elapsed time (seconds) to earn a Bronze medal.
    pub bronze_par_secs: f32,
    /// Hard expiration limit in seconds.
    pub time_limit_secs: f32,
    /// Base chaos point reward on first completion (half awarded on medal upgrade).
    pub reward_points: u32,
}

/// Read-only status snapshot of a single Sprint Checkpoint Race for HUD/journal views.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RaceStatusView {
    /// Zero-based race index (`0..RACE_COUNT`).
    pub id: usize,
    /// Race title.
    pub title: &'static str,
    /// Route description.
    pub subtitle: &'static str,
    /// Starting district.
    pub district: District,
    /// Dry ground-level `[x, y, z]` start beacon position in meters.
    pub start_pos: [f32; 3],
    /// Number of sequential checkpoint gates in this race.
    pub gate_count: usize,
    /// Gold par time in seconds.
    pub gold_par_secs: f32,
    /// Silver par time in seconds.
    pub silver_par_secs: f32,
    /// Bronze par time in seconds.
    pub bronze_par_secs: f32,
    /// Hard time limit in seconds.
    pub time_limit_secs: f32,
    /// Base chaos point reward.
    pub reward_points: u32,
    /// Best medal earned so far (`MedalTier::None` if never finished).
    pub best_medal: MedalTier,
    /// Fastest recorded finish time in seconds, if completed at least once.
    pub best_time_secs: Option<f32>,
    /// Whether this race has been completed at least once.
    pub completed: bool,
    /// Whether this race is currently active.
    pub active: bool,
}

/// Read-only snapshot of the currently active Sprint Checkpoint Race for visuals & HUD.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ActiveRaceView {
    /// Zero-based index of the active race.
    pub id: usize,
    /// Race title.
    pub title: &'static str,
    /// Route subtitle.
    pub subtitle: &'static str,
    /// Starting district.
    pub district: District,
    /// Zero-based index of the next required checkpoint gate.
    pub next_gate_index: usize,
    /// Total number of gates in the active race.
    pub total_gates: usize,
    /// World-space `[x, y, z]` position of the next target checkpoint gate.
    pub next_gate_pos: [f32; 3],
    /// Facing yaw of the next target checkpoint gate in radians.
    pub next_gate_yaw_rad: f32,
    /// World-space `[x, y, z]` position of the gate after next (if any) for preview visuals.
    pub preview_gate_pos: Option<[f32; 3]>,
    /// Facing yaw of the preview gate (if any) in radians.
    pub preview_gate_yaw_rad: Option<f32>,
    /// Elapsed race time in seconds.
    pub elapsed_secs: f32,
    /// Remaining time before timeout in seconds (clamped `>= 0.0`).
    pub remaining_secs: f32,
    /// Full race time limit in seconds.
    pub time_limit_secs: f32,
    /// Gold medal par time in seconds.
    pub gold_par_secs: f32,
    /// Silver medal par time in seconds.
    pub silver_par_secs: f32,
}

/// Outcome returned when the ferret passes through the active race's next sequential checkpoint gate.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RaceGateOutcome {
    /// Intermediate checkpoint cleared; race continues to the next gate.
    GatePassed {
        /// Zero-based race index.
        race_id: usize,
        /// Zero-based index of the gate just cleared.
        gate_index: usize,
        /// Total number of gates in the race.
        total_gates: usize,
    },
    /// Final checkpoint cleared; race finished.
    RaceFinished {
        /// Zero-based race index.
        race_id: usize,
        /// Title of the completed race.
        title: &'static str,
        /// Final elapsed time in seconds.
        elapsed_secs: f32,
        /// Medal earned for this run.
        medal: MedalTier,
        /// Chaos points awarded for this finish (0 on non-improving replays).
        reward_points: u32,
        /// `true` when this run set a new personal best time.
        is_new_best: bool,
    },
}

/// Computes the [`MedalTier`] awarded for finishing `spec` in `elapsed_secs`.
#[inline]
pub fn medal_for_race(elapsed_secs: f32, spec: &RaceSpec) -> MedalTier {
    if elapsed_secs <= spec.gold_par_secs {
        MedalTier::Gold
    } else if elapsed_secs <= spec.silver_par_secs {
        MedalTier::Silver
    } else if elapsed_secs <= spec.bronze_par_secs.max(spec.time_limit_secs) {
        MedalTier::Bronze
    } else {
        MedalTier::None
    }
}

#[derive(Clone, Copy)]
enum GateAnchor {
    DryGround { x_m: f32, z_m: f32 },
    BridgeSpan { bridge_idx: usize, s: f32 },
}

struct GroundRaceDef {
    title: &'static str,
    subtitle: &'static str,
    district: District,
    start_xz: [f32; 2],
    gates: &'static [GateAnchor],
    gold_par_secs: f32,
    silver_par_secs: f32,
    time_limit_secs: f32,
    reward_points: u32,
}

const FRONTIER_GATES: &[GateAnchor] = &[
    GateAnchor::DryGround { x_m: -1056.0, z_m: -240.0 },
    GateAnchor::DryGround { x_m: -1170.0, z_m: -320.0 },
    GateAnchor::DryGround { x_m: -1290.0, z_m: -528.0 },
    GateAnchor::DryGround { x_m: -1050.0, z_m: -530.0 },
    GateAnchor::DryGround { x_m: -914.0, z_m: -535.0 },
];

const RURAL_GATES: &[GateAnchor] = &[
    GateAnchor::DryGround { x_m: -588.0, z_m: 20.0 },
    GateAnchor::DryGround { x_m: -595.0, z_m: 225.0 },
    GateAnchor::DryGround { x_m: -468.0, z_m: 225.0 },
    GateAnchor::DryGround { x_m: -382.0, z_m: 225.0 },
    GateAnchor::DryGround { x_m: -295.0, z_m: 225.0 },
    GateAnchor::DryGround { x_m: -145.0, z_m: 310.0 },
];

const SUBURBAN_GATES: &[GateAnchor] = &[
    GateAnchor::DryGround { x_m: 85.0, z_m: -180.0 },
    GateAnchor::DryGround { x_m: 148.0, z_m: 12.0 },
    GateAnchor::DryGround { x_m: 175.0, z_m: 160.0 },
    GateAnchor::DryGround { x_m: 320.0, z_m: 145.0 },
    GateAnchor::DryGround { x_m: 229.4, z_m: 307.8 },
];

const URBAN_GATES: &[GateAnchor] = &[
    GateAnchor::DryGround { x_m: 847.1, z_m: 292.0 },
    GateAnchor::DryGround { x_m: 899.2, z_m: 468.6 },
    GateAnchor::DryGround { x_m: 940.0, z_m: 440.0 },
    GateAnchor::DryGround { x_m: 971.4, z_m: 387.1 },
    GateAnchor::DryGround { x_m: 1003.8, z_m: 435.6 },
];

const BRIDGE_GATES: &[GateAnchor] = &[
    GateAnchor::BridgeSpan { bridge_idx: 1, s: 0.08 },
    GateAnchor::BridgeSpan { bridge_idx: 1, s: 0.50 },
    GateAnchor::BridgeSpan { bridge_idx: 1, s: 0.92 },
    GateAnchor::DryGround { x_m: 1368.4, z_m: -217.3 },
    GateAnchor::DryGround { x_m: 1434.3, z_m: -327.0 },
    GateAnchor::DryGround { x_m: 1520.0, z_m: -642.0 },
];

const MEGALOPOLIS_GATES: &[GateAnchor] = &[
    GateAnchor::DryGround { x_m: 1430.0, z_m: 60.0 },
    GateAnchor::DryGround { x_m: 1488.8, z_m: 265.7 },
    GateAnchor::DryGround { x_m: 1535.0, z_m: 245.0 },
    GateAnchor::DryGround { x_m: 1659.0, z_m: 106.7 },
    GateAnchor::DryGround { x_m: 1673.6, z_m: -5.6 },
];

fn yaw_between_xz(from: [f32; 3], to: [f32; 3]) -> f32 {
    let dx = to[0] - from[0];
    let dz = to[2] - from[2];
    if dx * dx + dz * dz < 1e-4 {
        0.0
    } else {
        dx.atan2(dz)
    }
}

fn resolve_gate_pos(map: &IslandMap, anchor: GateAnchor) -> ([f32; 3], bool) {
    match anchor {
        GateAnchor::DryGround { x_m, z_m } => {
            let (rx_m, ry_m, rz_m) = resolve_dry_pos(map, x_m, z_m);
            ([rx_m, ry_m + GATE_HOVER_Y_M, rz_m], false)
        }
        GateAnchor::BridgeSpan { bridge_idx, s } => {
            if let Some(spec) = map.bridges.get(bridge_idx) {
                let x_m = spec.start[0] + (spec.end[0] - spec.start[0]) * s;
                let z_m = spec.start[1] + (spec.end[1] - spec.start[1]) * s;
                let y_m = IslandMap::bridge_deck_y(spec, s) + GATE_HOVER_Y_M;
                ([x_m, y_m, z_m], true)
            } else {
                let (rx_m, ry_m, rz_m) = resolve_dry_pos(map, 0.0, 0.0);
                ([rx_m, ry_m + GATE_HOVER_Y_M, rz_m], false)
            }
        }
    }
}

fn build_race_from_def(map: &IslandMap, id: usize, def: &GroundRaceDef) -> RaceSpec {
    let (sx_m, sy_m, sz_m) = resolve_dry_pos(map, def.start_xz[0], def.start_xz[1]);
    let start_pos = [sx_m, sy_m, sz_m];

    let mut raw_gates: Vec<([f32; 3], bool)> = Vec::with_capacity(def.gates.len());
    for &anchor in def.gates {
        raw_gates.push(resolve_gate_pos(map, anchor));
    }

    let start_yaw_rad = raw_gates
        .first()
        .map(|&(p, _)| yaw_between_xz(start_pos, p))
        .unwrap_or(0.0);

    let mut gates = Vec::with_capacity(raw_gates.len());
    for i in 0..raw_gates.len() {
        let (pos, on_bridge) = raw_gates[i];
        let yaw_rad = if i + 1 < raw_gates.len() {
            yaw_between_xz(pos, raw_gates[i + 1].0)
        } else if i > 0 {
            yaw_between_xz(raw_gates[i - 1].0, pos)
        } else {
            start_yaw_rad
        };
        gates.push(RaceGateSpec {
            index: i,
            pos,
            yaw_rad,
            radius_m: RACE_GATE_PASS_RADIUS_M,
            on_bridge,
        });
    }

    RaceSpec {
        id,
        title: def.title,
        subtitle: def.subtitle,
        district: def.district,
        start_pos,
        start_yaw_rad,
        gates,
        gold_par_secs: def.gold_par_secs,
        silver_par_secs: def.silver_par_secs,
        bronze_par_secs: def.time_limit_secs,
        time_limit_secs: def.time_limit_secs,
        reward_points: def.reward_points,
    }
}

/// Computes the deterministic layout of all 6 Sprint Checkpoint Races across the island.
pub(crate) fn build_races(map: &IslandMap) -> Vec<RaceSpec> {
    // Align the Suspension Bay Bridge Blitz start cleanly behind Central Suspension Bridge's west abutment.
    let bridge = &map.bridges[1];
    let bdx = bridge.end[0] - bridge.start[0];
    let bdz = bridge.end[1] - bridge.start[1];
    let blen = (bdx * bdx + bdz * bdz).sqrt().max(1.0);
    let bridge_start_xz = [
        bridge.start[0] - (bdx / blen) * BRIDGE_START_APPROACH_M,
        bridge.start[1] - (bdz / blen) * BRIDGE_START_APPROACH_M,
    ];

    let defs: [GroundRaceDef; RACE_COUNT] = [
        GroundRaceDef {
            title: "Pine Valley Ridge Run",
            subtitle: "Wilderness Lodge via Fire Lookout to Campground",
            district: District::Frontier,
            start_xz: [-1000.0, -240.0],
            gates: FRONTIER_GATES,
            gold_par_secs: 28.0,
            silver_par_secs: 38.0,
            time_limit_secs: 54.0,
            reward_points: 1200,
        },
        GroundRaceDef {
            title: "Covered Bridge Harvest Dash",
            subtitle: "Red Barn through Covered Bridge to Golf Club",
            district: District::Rural,
            start_xz: [-616.0, -5.0],
            gates: RURAL_GATES,
            gold_par_secs: 28.0,
            silver_par_secs: 38.0,
            time_limit_secs: 55.0,
            reward_points: 1300,
        },
        GroundRaceDef {
            title: "Suburban Cul-de-Sac Circuit",
            subtitle: "Water Tower past Cul-de-Sac Pools to Skate Park",
            district: District::Suburban,
            start_xz: [110.9, -348.2],
            gates: SUBURBAN_GATES,
            gold_par_secs: 30.0,
            silver_par_secs: 42.0,
            time_limit_secs: 60.0,
            reward_points: 1350,
        },
        GroundRaceDef {
            title: "Downtown Museum to Marina",
            subtitle: "Art Museum past Clock Tower to Boardwalk Marina",
            district: District::Urban,
            start_xz: [767.7, 300.3],
            gates: URBAN_GATES,
            gold_par_secs: 30.0,
            silver_par_secs: 42.0,
            time_limit_secs: 60.0,
            reward_points: 1500,
        },
        GroundRaceDef {
            title: "Suspension Bay Bridge Blitz",
            subtitle: "Across Central Suspension Bridge to Obs. Dome",
            district: District::Urban,
            start_xz: bridge_start_xz,
            gates: BRIDGE_GATES,
            gold_par_secs: 38.0,
            silver_par_secs: 52.0,
            time_limit_secs: 72.0,
            reward_points: 1800,
        },
        GroundRaceDef {
            title: "Megalopolis Pier to Star Fort",
            subtitle: "Metro Skybridge via Carnival Pier to Star Fort",
            district: District::Megalopolis,
            start_xz: [1368.4, -217.3],
            gates: MEGALOPOLIS_GATES,
            gold_par_secs: 36.0,
            silver_par_secs: 48.0,
            time_limit_secs: 68.0,
            reward_points: 1700,
        },
    ];

    let mut races = Vec::with_capacity(RACE_COUNT);
    for (id, def) in defs.iter().enumerate() {
        races.push(build_race_from_def(map, id, def));
    }
    races
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::activities::MIN_DRY_HEIGHT_M;
    use std::collections::HashSet;

    #[test]
    fn races_have_valid_dry_starts_gates_and_monotonic_pars() {
        let map = IslandMap::new();
        let races = build_races(&map);
        assert_eq!(races.len(), RACE_COUNT);

        let mut titles = HashSet::new();
        for (i, race) in races.iter().enumerate() {
            assert_eq!(race.id, i);
            assert!(titles.insert(race.title), "Duplicate race {}", race.title);
            assert!(
                (4..=RACE_MAX_GATES).contains(&race.gates.len()),
                "Race {} gate count {} outside 4..={}",
                race.title,
                race.gates.len(),
                RACE_MAX_GATES
            );
            assert!(race.gold_par_secs < race.silver_par_secs);
            assert!(race.silver_par_secs < race.bronze_par_secs);
            assert!(race.bronze_par_secs <= race.time_limit_secs);

            let sh = map.height(race.start_pos[0], race.start_pos[2]);
            assert!(
                map.is_land(race.start_pos[0], race.start_pos[2]) && sh > MIN_DRY_HEIGHT_M,
                "Race {} start ({:?}) is not strictly dry (h={sh:.2})",
                race.title,
                race.start_pos
            );

            for (g_idx, gate) in race.gates.iter().enumerate() {
                assert_eq!(gate.index, g_idx);
                assert!(gate.radius_m > 0.0);
                if gate.on_bridge {
                    assert!(
                        gate.pos[1] > 10.0,
                        "Bridge gate {} of {} too low: {:.2}",
                        g_idx,
                        race.title,
                        gate.pos[1]
                    );
                } else {
                    let gh = map.height(gate.pos[0], gate.pos[2]);
                    assert!(
                        map.is_land(gate.pos[0], gate.pos[2]) && gh > MIN_DRY_HEIGHT_M,
                        "Race {} ground gate {} ({:?}) is not strictly dry (h={gh:.2})",
                        race.title,
                        g_idx,
                        gate.pos
                    );
                    assert!(gate.pos[1] > gh + 0.5);
                }
            }
        }
    }

    #[test]
    fn race_medal_thresholds_match_par_times() {
        let map = IslandMap::new();
        let races = build_races(&map);
        let race = &races[0];
        assert_eq!(medal_for_race(race.gold_par_secs, race), MedalTier::Gold);
        assert_eq!(
            medal_for_race(race.gold_par_secs + 1.0, race),
            MedalTier::Silver
        );
        assert_eq!(
            medal_for_race(race.silver_par_secs + 1.0, race),
            MedalTier::Bronze
        );
        assert_eq!(
            medal_for_race(race.time_limit_secs + 1.0, race),
            MedalTier::None
        );
    }
}
