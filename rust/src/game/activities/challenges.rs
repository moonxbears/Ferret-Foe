//! Authored Timed District Challenges across all 7 land districts (Godot-free).
//!
//! Defines [`CHALLENGE_COUNT`] (`14`) challenges — exactly 2 distinct challenges per land district
//! (`Frontier`, `Rural`, `Rurban`, `Suburban`, `PeriUrban`, `Urban`, `Megalopolis`) — with diverse
//! [`ChallengeGoalKind`] objectives and time-remaining [`MedalTier`] awards. All challenge beacons
//! are placed on strictly dry land (`height > 0.8 m`) in Godot world meters.

use crate::game::activities::{MedalTier, resolve_dry_pos_in_district};
use crate::world::map::{District, IslandMap};

/// Total number of Timed District Challenges (2 per each of the 7 land districts).
pub const CHALLENGE_COUNT: usize = 14;

/// Minimum fraction of `duration_secs` remaining on completion to earn a Gold medal.
pub const CHALLENGE_GOLD_REMAINING_RATIO: f32 = 0.45;
/// Minimum fraction of `duration_secs` remaining on completion to earn a Silver medal.
pub const CHALLENGE_SILVER_REMAINING_RATIO: f32 = 0.20;

/// Metric tracked while a Timed District Challenge is active.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChallengeGoalKind {
    /// Chaos points earned during the timer window.
    ChaosPoints,
    /// Islander NPC ragdolls triggered during the timer window.
    Ragdolls,
    /// Physics prop impacts registered during the timer window.
    PropImpacts,
    /// Aerial Stunt Rings cleared during the timer window.
    StuntRings,
    /// Ferret dook bursts unleashed during the timer window.
    DookBursts,
    /// Stolen items delivered to Hoard Dens during the timer window.
    HoardDeliveries,
    /// Distance traveled while mounted on a vehicle, in whole meters.
    VehicleDistanceM,
    /// Airborne ferret hangtime accumulated in tenths of a second (`0.1 s` units).
    AirTimeDecisecs,
}

impl ChallengeGoalKind {
    /// Short unit suffix for HUD/journal objective formatting.
    #[inline]
    pub const fn unit_label(self) -> &'static str {
        match self {
            Self::ChaosPoints => "pts",
            Self::Ragdolls => "ragdolls",
            Self::PropImpacts => "hits",
            Self::StuntRings => "rings",
            Self::DookBursts => "dooks",
            Self::HoardDeliveries => "hoards",
            Self::VehicleDistanceM => "m",
            Self::AirTimeDecisecs => "0.1s air",
        }
    }
}

/// Authored definition and dry world-space beacon position for a Timed District Challenge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChallengeSpec {
    /// Zero-based challenge index (`0..CHALLENGE_COUNT`).
    pub id: usize,
    /// Challenge title shown in beacons, banners, and journal.
    pub title: &'static str,
    /// Short playful objective line.
    pub subtitle: &'static str,
    /// Land district owning this challenge.
    pub district: District,
    /// Dry ground-level `[x, y, z]` beacon position in meters.
    pub pos: [f32; 3],
    /// Facing yaw around `+Y` in radians.
    pub yaw_rad: f32,
    /// Gameplay metric required to finish the challenge.
    pub goal: ChallengeGoalKind,
    /// Numeric target in units of `goal`.
    pub target: u32,
    /// Time limit in seconds.
    pub duration_secs: f32,
    /// Chaos points rewarded on first completion (half awarded on medal upgrade).
    pub reward_points: u32,
}

/// Read-only status snapshot of a single Timed District Challenge for HUD/journal views.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChallengeStatusView {
    /// Zero-based challenge index (`0..CHALLENGE_COUNT`).
    pub id: usize,
    /// Challenge title.
    pub title: &'static str,
    /// Objective subtitle.
    pub subtitle: &'static str,
    /// District owning this challenge.
    pub district: District,
    /// Dry ground-level `[x, y, z]` beacon position in meters.
    pub pos: [f32; 3],
    /// Goal metric kind.
    pub goal: ChallengeGoalKind,
    /// Goal target value.
    pub target: u32,
    /// Total duration limit in seconds.
    pub duration_secs: f32,
    /// Base chaos point reward.
    pub reward_points: u32,
    /// Best medal earned so far (`MedalTier::None` if not yet completed).
    pub best_medal: MedalTier,
    /// Whether the challenge has been completed at least once.
    pub completed: bool,
    /// Whether this challenge is currently active.
    pub active: bool,
}

/// Read-only snapshot of the currently running Timed District Challenge for HUD rendering.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ActiveChallengeView {
    /// Zero-based index of the active challenge.
    pub id: usize,
    /// Challenge title.
    pub title: &'static str,
    /// Challenge subtitle.
    pub subtitle: &'static str,
    /// District owning this challenge.
    pub district: District,
    /// Metric being tracked.
    pub goal: ChallengeGoalKind,
    /// Current progress toward `target`.
    pub progress: u32,
    /// Goal target value.
    pub target: u32,
    /// Remaining time in seconds (clamped `>= 0.0`).
    pub remaining_secs: f32,
    /// Full challenge time limit in seconds.
    pub duration_secs: f32,
}

/// Computes the [`MedalTier`] awarded for completing a timed challenge with `remaining_secs` left.
#[inline]
pub fn medal_for_challenge(remaining_secs: f32, duration_secs: f32) -> MedalTier {
    if duration_secs <= 0.0 {
        return MedalTier::Bronze;
    }
    let ratio = (remaining_secs / duration_secs).clamp(0.0, 1.0);
    if ratio >= CHALLENGE_GOLD_REMAINING_RATIO {
        MedalTier::Gold
    } else if ratio >= CHALLENGE_SILVER_REMAINING_RATIO {
        MedalTier::Silver
    } else {
        MedalTier::Bronze
    }
}

struct ChallengeDef {
    title: &'static str,
    subtitle: &'static str,
    district: District,
    x_m: f32,
    z_m: f32,
    yaw_rad: f32,
    goal: ChallengeGoalKind,
    target: u32,
    duration_secs: f32,
    reward_points: u32,
}

const CHALLENGE_DEFS: [ChallengeDef; CHALLENGE_COUNT] = [
    // Frontier (2)
    ChallengeDef {
        title: "Waterfall Barrel Dash",
        subtitle: "Smash 6 props around Scenic Falls!",
        district: District::Frontier,
        x_m: -1162.0,
        z_m: 511.0,
        yaw_rad: 0.2,
        goal: ChallengeGoalKind::PropImpacts,
        target: 6,
        duration_secs: 60.0,
        reward_points: 1000,
    },
    ChallengeDef {
        title: "Lookout Hangtime Leap",
        subtitle: "Hold 3.5s of wild airtime off Lookout Ridge!",
        district: District::Frontier,
        x_m: -1275.0,
        z_m: -565.0,
        yaw_rad: 1.9,
        goal: ChallengeGoalKind::AirTimeDecisecs,
        target: 35,
        duration_secs: 55.0,
        reward_points: 1150,
    },
    // Rural (2)
    ChallengeDef {
        title: "Orchard Apple Blitz",
        subtitle: "Smash 8 crates at the Apple Orchard!",
        district: District::Rural,
        x_m: -353.0,
        z_m: -119.0,
        yaw_rad: 0.9,
        goal: ChallengeGoalKind::PropImpacts,
        target: 8,
        duration_secs: 55.0,
        reward_points: 1000,
    },
    ChallengeDef {
        title: "Barnyard Dook Stampede",
        subtitle: "Unleash 5 ferret dook bursts at Red Barn!",
        district: District::Rural,
        x_m: -626.0,
        z_m: 10.0,
        yaw_rad: 1.57,
        goal: ChallengeGoalKind::DookBursts,
        target: 5,
        duration_secs: 50.0,
        reward_points: 1100,
    },
    // Rurban (2)
    ChallengeDef {
        title: "Golf Cart Slalom",
        subtitle: "Rack up 900 chaos points on the green!",
        district: District::Rurban,
        x_m: -125.0,
        z_m: 343.0,
        yaw_rad: 1.2,
        goal: ChallengeGoalKind::ChaosPoints,
        target: 900,
        duration_secs: 60.0,
        reward_points: 1200,
    },
    ChallengeDef {
        title: "Amphitheater Hoard Heist",
        subtitle: "Stash 2 stolen items into a Hoard Den!",
        district: District::Rurban,
        x_m: -163.0,
        z_m: -145.0,
        yaw_rad: 1.57,
        goal: ChallengeGoalKind::HoardDeliveries,
        target: 2,
        duration_secs: 75.0,
        reward_points: 1300,
    },
    // Suburban (2)
    ChallengeDef {
        title: "Pool Party Pinball",
        subtitle: "Score 1,000 chaos points around the pools!",
        district: District::Suburban,
        x_m: 225.0,
        z_m: 34.0,
        yaw_rad: 0.0,
        goal: ChallengeGoalKind::ChaosPoints,
        target: 1000,
        duration_secs: 60.0,
        reward_points: 1200,
    },
    ChallengeDef {
        title: "Skate Park Air Jam",
        subtitle: "Catch 4.0s of airtime off the skate ramps!",
        district: District::Suburban,
        x_m: 240.0,
        z_m: 290.0,
        yaw_rad: 0.0,
        goal: ChallengeGoalKind::AirTimeDecisecs,
        target: 40,
        duration_secs: 60.0,
        reward_points: 1300,
    },
    // Peri-Urban (2)
    ChallengeDef {
        title: "Lunch Rush Mayhem",
        subtitle: "Smash 7 props across Food Truck Plaza!",
        district: District::PeriUrban,
        x_m: 487.0,
        z_m: -120.0,
        yaw_rad: -1.57,
        goal: ChallengeGoalKind::PropImpacts,
        target: 7,
        duration_secs: 55.0,
        reward_points: 1250,
    },
    ChallengeDef {
        title: "Beltway Turbo Cruise",
        subtitle: "Ride 160m in a vehicle along the beltway!",
        district: District::PeriUrban,
        x_m: 487.2,
        z_m: 407.8,
        yaw_rad: 0.25,
        goal: ChallengeGoalKind::VehicleDistanceM,
        target: 160,
        duration_secs: 65.0,
        reward_points: 1350,
    },
    // Urban (2)
    ChallengeDef {
        title: "Boardwalk Ragdoll Rampage",
        subtitle: "Launch 5 ragdolls along the marina!",
        district: District::Urban,
        x_m: 1003.8,
        z_m: 435.6,
        yaw_rad: 0.8,
        goal: ChallengeGoalKind::Ragdolls,
        target: 5,
        duration_secs: 65.0,
        reward_points: 1500,
    },
    ChallengeDef {
        title: "Fountain Plaza Dook Storm",
        subtitle: "Trigger 6 dook bursts around Fountain Square!",
        district: District::Urban,
        x_m: 847.1,
        z_m: 292.0,
        yaw_rad: 2.62,
        goal: ChallengeGoalKind::DookBursts,
        target: 6,
        duration_secs: 55.0,
        reward_points: 1450,
    },
    // Megalopolis (2)
    ChallengeDef {
        title: "Skybridge Stunt Sprint",
        subtitle: "Clear 2 aerial stunt rings fast!",
        district: District::Megalopolis,
        x_m: 1367.7,
        z_m: -255.0,
        yaw_rad: -2.11,
        goal: ChallengeGoalKind::StuntRings,
        target: 2,
        duration_secs: 70.0,
        reward_points: 1800,
    },
    ChallengeDef {
        title: "Carnival Pier Ragdoll Riot",
        subtitle: "Send 6 pier-goers flying in ragdoll chaos!",
        district: District::Megalopolis,
        x_m: 1520.0,
        z_m: 309.0,
        yaw_rad: 0.0,
        goal: ChallengeGoalKind::Ragdolls,
        target: 6,
        duration_secs: 65.0,
        reward_points: 1750,
    },
];

/// Builds all 14 Timed District Challenges snapped to strictly dry ground in their owning district.
pub(crate) fn build_challenges(map: &IslandMap) -> Vec<ChallengeSpec> {
    let mut challenges = Vec::with_capacity(CHALLENGE_COUNT);
    for (id, def) in CHALLENGE_DEFS.iter().enumerate() {
        let (x_m, ground_y_m, z_m) =
            resolve_dry_pos_in_district(map, def.x_m, def.z_m, def.district);
        challenges.push(ChallengeSpec {
            id,
            title: def.title,
            subtitle: def.subtitle,
            district: def.district,
            pos: [x_m, ground_y_m, z_m],
            yaw_rad: def.yaw_rad,
            goal: def.goal,
            target: def.target,
            duration_secs: def.duration_secs,
            reward_points: def.reward_points,
        });
    }
    challenges
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::activities::MIN_DRY_HEIGHT_M;
    use std::collections::{HashMap, HashSet};

    #[test]
    fn challenges_cover_two_per_land_district_on_dry_land() {
        let map = IslandMap::new();
        let challenges = build_challenges(&map);
        assert_eq!(challenges.len(), CHALLENGE_COUNT);

        let mut titles = HashSet::new();
        let mut by_district: HashMap<District, usize> = HashMap::new();

        for (i, ch) in challenges.iter().enumerate() {
            assert_eq!(ch.id, i);
            assert!(titles.insert(ch.title), "Duplicate challenge {}", ch.title);
            let h = map.height(ch.pos[0], ch.pos[2]);
            assert!(
                map.is_land(ch.pos[0], ch.pos[2]) && h > MIN_DRY_HEIGHT_M,
                "Challenge {} ({:?}) is not strictly dry (h={h:.2})",
                ch.title,
                ch.pos
            );
            let actual_district = map.district_at(ch.pos[0], ch.pos[2]);
            assert_eq!(
                actual_district, ch.district,
                "Challenge {} expected {:?} got {:?} at ({:.1}, {:.1})",
                ch.title, ch.district, actual_district, ch.pos[0], ch.pos[2]
            );
            *by_district.entry(ch.district).or_insert(0) += 1;
        }

        for district in [
            District::Frontier,
            District::Rural,
            District::Rurban,
            District::Suburban,
            District::PeriUrban,
            District::Urban,
            District::Megalopolis,
        ] {
            assert_eq!(
                by_district.get(&district).copied().unwrap_or(0),
                2,
                "District {district:?} must have exactly 2 challenges"
            );
        }
    }

    #[test]
    fn challenge_medal_thresholds_award_gold_silver_bronze() {
        assert_eq!(medal_for_challenge(30.0, 60.0), MedalTier::Gold);
        assert_eq!(medal_for_challenge(27.0, 60.0), MedalTier::Gold);
        assert_eq!(medal_for_challenge(20.0, 60.0), MedalTier::Silver);
        assert_eq!(medal_for_challenge(12.0, 60.0), MedalTier::Silver);
        assert_eq!(medal_for_challenge(5.0, 60.0), MedalTier::Bronze);
        assert_eq!(medal_for_challenge(0.0, 60.0), MedalTier::Bronze);
    }
}
