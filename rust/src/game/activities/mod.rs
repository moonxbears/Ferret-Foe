//! Pure-Rust world activities layout and runtime tracker facade (Godot-free).
//!
//! Coordinates deterministic placement and progress tracking across the `4.0 × 2.2 km` master
//! island (`+Y` up, `SEA_LEVEL = 0.0`, world coordinates in meters) for:
//! - [`trophies_rings`]: 30 Golden Ferret Trophies and 24 Aerial Stunt Rings.
//! - [`challenges`]: 14 Timed District Challenges (2 per land district) with medal tiers.
//! - [`races`]: 6 Timed Sprint Checkpoint Races with sequential gates and par times.
//! - [`tasks`]: 24 persistent Island Mischief Tasks across 6 categories.
//! - [`secrets`]: 12 authored secret caves and hidden areas with unique relics.
//! - [`tracker`]: Unified zero-allocation [`ActivityTracker`] state machine.

pub mod challenges;
pub mod races;
pub mod secrets;
pub mod tasks;
pub mod tracker;
pub mod trophies_rings;

pub use crate::world::caves::{SECRET_SITE_COUNT, SecretSiteId, SecretSiteKind};
pub use challenges::{
    CHALLENGE_COUNT, CHALLENGE_GOLD_REMAINING_RATIO, CHALLENGE_SILVER_REMAINING_RATIO,
    ActiveChallengeView, ChallengeGoalKind, ChallengeSpec, ChallengeStatusView,
    medal_for_challenge,
};
pub use races::{
    ActiveRaceView, RACE_COUNT, RACE_GATE_PASS_RADIUS_M, RACE_MAX_GATES, RaceGateOutcome,
    RaceGateSpec, RaceSpec, RaceStatusView, medal_for_race,
};
pub use secrets::{SECRET_RELIC_PICKUP_RADIUS_M, SecretSiteWorldPlacement, SecretStatusView};
pub use tasks::{
    MAX_PINNED_TASKS, PinnedTasks, TASK_COUNT, TASK_SPECS, TaskCategory, TaskMetric, TaskSpec,
    TaskView,
};
pub use tracker::{
    ActivityNotification, ActivityNotificationKind, ActivityTracker, InteractableKind,
    NearestInteractable,
};
pub use trophies_rings::{
    ACTIVITIES_SEED, GOLDEN_TROPHY_COUNT, RING_PASS_RADIUS_M, STUNT_RING_COUNT,
    STUNT_RING_REWARD_POINTS, StuntRingPlacement, TROPHY_PICKUP_RADIUS_M, TROPHY_REWARD_POINTS,
    TrophyPlacement,
};

use crate::world::map::{District, IslandMap};

/// Minimum terrain height above sea level (meters) required for dry-land activity placements.
pub const MIN_DRY_HEIGHT_M: f32 = 0.8;

const DRY_SEARCH_STEP_M: f32 = 8.0;
const DRY_SEARCH_MAX_RINGS: usize = 16;
const DRY_SEARCH_DIRS: usize = 16;

/// Medal tier awarded for completing timed district challenges and sprint checkpoint races.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum MedalTier {
    /// Not yet completed.
    None = 0,
    /// Completed within the base time limit.
    Bronze = 1,
    /// Completed within the Silver par threshold.
    Silver = 2,
    /// Completed within the Gold par threshold.
    Gold = 3,
}

impl MedalTier {
    /// Numeric ordering rank (`0` = None, `1` = Bronze, `2` = Silver, `3` = Gold).
    #[inline]
    pub const fn rank(self) -> u8 {
        self as u8
    }

    /// Converts a persisted numeric rank back into a [`MedalTier`].
    #[inline]
    pub const fn from_rank(rank: u8) -> Self {
        match rank {
            1 => Self::Bronze,
            2 => Self::Silver,
            3 => Self::Gold,
            _ => Self::None,
        }
    }

    /// Returns `true` when at least Bronze has been earned.
    #[inline]
    pub const fn is_earned(self) -> bool {
        !matches!(self, Self::None)
    }

    /// Returns the higher of two medal tiers.
    #[inline]
    pub const fn best(self, other: Self) -> Self {
        if self.rank() >= other.rank() {
            self
        } else {
            other
        }
    }

    /// Title-case display label for HUD/journal text.
    #[inline]
    pub const fn label(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Bronze => "Bronze",
            Self::Silver => "Silver",
            Self::Gold => "Gold",
        }
    }

    /// Compact uppercase badge label for HUD/journal UI.
    #[inline]
    pub const fn short_label(self) -> &'static str {
        match self {
            Self::None => "NONE",
            Self::Bronze => "BRONZE",
            Self::Silver => "SILVER",
            Self::Gold => "GOLD",
        }
    }
}

/// Complete deterministic layout of all trophies, stunt rings, district challenges, sprint races, and secret sites.
#[derive(Debug, Clone, PartialEq)]
pub struct WorldActivitiesLayout {
    /// All 30 Golden Ferret Trophies placed on strictly dry land.
    pub trophies: Vec<TrophyPlacement>,
    /// All 24 Aerial Stunt Rings above ramps, geysers, landmarks, coasts, and bay bridges.
    pub rings: Vec<StuntRingPlacement>,
    /// All 14 Timed District Challenges (2 per land district) on strictly dry land.
    pub challenges: Vec<ChallengeSpec>,
    /// All 6 Timed Sprint Checkpoint Races across iconic island routes.
    pub races: Vec<RaceSpec>,
    /// All 12 authored secret caves and hidden areas with world-space anchors.
    pub secrets: Vec<SecretSiteWorldPlacement>,
}

/// Computes the deterministic layout of all 30 trophies, 24 stunt rings, 14 challenges, 6 races, and 12 secret sites.
pub fn compute_world_activities(map: &IslandMap) -> WorldActivitiesLayout {
    WorldActivitiesLayout {
        trophies: trophies_rings::build_trophies(map),
        rings: trophies_rings::build_stunt_rings(map),
        challenges: challenges::build_challenges(map),
        races: races::build_races(map),
        secrets: secrets::build_secret_sites(map),
    }
}

/// Returns `true` when `(x_m, z_m)` is on land strictly above [`MIN_DRY_HEIGHT_M`].
#[inline]
pub(crate) fn is_strictly_dry(map: &IslandMap, x_m: f32, z_m: f32) -> bool {
    map.is_land(x_m, z_m) && map.height(x_m, z_m) > MIN_DRY_HEIGHT_M
}

/// Snaps `(x_m, z_m)` to the nearest strictly dry ground point `(x, ground_y, z)`.
pub(crate) fn resolve_dry_pos(map: &IslandMap, x_m: f32, z_m: f32) -> (f32, f32, f32) {
    if is_strictly_dry(map, x_m, z_m) {
        return (x_m, map.height(x_m, z_m), z_m);
    }
    for ring in 1..=DRY_SEARCH_MAX_RINGS {
        let radius_m = ring as f32 * DRY_SEARCH_STEP_M;
        for step in 0..DRY_SEARCH_DIRS {
            let ang_rad = (step as f32 / DRY_SEARCH_DIRS as f32) * std::f32::consts::TAU;
            let cx_m = x_m + ang_rad.cos() * radius_m;
            let cz_m = z_m + ang_rad.sin() * radius_m;
            if is_strictly_dry(map, cx_m, cz_m) {
                return (cx_m, map.height(cx_m, cz_m), cz_m);
            }
        }
    }
    (x_m, map.height(x_m, z_m).max(MIN_DRY_HEIGHT_M + 0.1), z_m)
}

/// Snaps `(x_m, z_m)` to the nearest strictly dry ground point inside `expected_district`.
pub(crate) fn resolve_dry_pos_in_district(
    map: &IslandMap,
    x_m: f32,
    z_m: f32,
    expected_district: District,
) -> (f32, f32, f32) {
    if is_strictly_dry(map, x_m, z_m) && map.district_at(x_m, z_m) == expected_district {
        return (x_m, map.height(x_m, z_m), z_m);
    }
    for ring in 1..=DRY_SEARCH_MAX_RINGS {
        let radius_m = ring as f32 * DRY_SEARCH_STEP_M;
        for step in 0..DRY_SEARCH_DIRS {
            let ang_rad = (step as f32 / DRY_SEARCH_DIRS as f32) * std::f32::consts::TAU;
            let cx_m = x_m + ang_rad.cos() * radius_m;
            let cz_m = z_m + ang_rad.sin() * radius_m;
            if is_strictly_dry(map, cx_m, cz_m) && map.district_at(cx_m, cz_m) == expected_district
            {
                return (cx_m, map.height(cx_m, cz_m), cz_m);
            }
        }
    }
    resolve_dry_pos(map, x_m, z_m)
}

/// Squared 3D Euclidean distance in square meters between two world-space positions.
#[inline]
pub(crate) fn dist_sq_3d(a: [f32; 3], b: [f32; 3]) -> f32 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = a[2] - b[2];
    dx * dx + dy * dy + dz * dz
}
