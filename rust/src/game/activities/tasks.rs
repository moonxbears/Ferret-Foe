//! Authored Island Mischief Tasks checklist across 6 sandbox categories (Godot-free).
//!
//! Defines [`TASK_COUNT`] (`24`) persistent mischief objectives (4 per [`TaskCategory`]) with
//! incremental progress, one-shot completion rewards, and a zero-allocation [`PinnedTasks`]
//! fixed-capacity selection container for the compact HUD.

use std::ops::Deref;

/// Total number of persistent Island Mischief Tasks.
pub const TASK_COUNT: usize = 24;
/// Maximum number of pinned tasks returned by [`crate::game::activities::ActivityTracker::pinned_tasks`].
pub const MAX_PINNED_TASKS: usize = 4;

/// Thematic category grouping the 24 Island Mischief Tasks (4 tasks per category).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum TaskCategory {
    /// Prop smashing, NPC ragdolls, combos, and raw chaos points.
    Mayhem = 0,
    /// Dook bursts, airborne hangtime, and aerial stunt rings.
    Acrobatics = 1,
    /// Hoard den deliveries and Golden Ferret Trophy collection.
    Heist = 2,
    /// Landmark discovery and landmark gag sabotage.
    Explorer = 3,
    /// Vehicle joyrides and ferret gear gadgets.
    Gadgets = 4,
    /// Timed district challenges, sprint races, and Gold medals.
    Champion = 5,
}

impl TaskCategory {
    /// All 6 categories in canonical display order.
    pub const ALL: [Self; 6] = [
        Self::Mayhem,
        Self::Acrobatics,
        Self::Heist,
        Self::Explorer,
        Self::Gadgets,
        Self::Champion,
    ];

    /// Title-case display label.
    #[inline]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Mayhem => "Mayhem",
            Self::Acrobatics => "Acrobatics",
            Self::Heist => "Heist",
            Self::Explorer => "Explorer",
            Self::Gadgets => "Gadgets",
            Self::Champion => "Champion",
        }
    }

    /// Compact uppercase category tag for HUD/journal rows.
    #[inline]
    pub const fn short_tag(self) -> &'static str {
        match self {
            Self::Mayhem => "MAYHEM",
            Self::Acrobatics => "STUNTS",
            Self::Heist => "HEIST",
            Self::Explorer => "EXPLORE",
            Self::Gadgets => "GADGETS",
            Self::Champion => "CHAMP",
        }
    }
}

/// Gameplay metric tracked by a persistent Island Mischief Task.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TaskMetric {
    /// Cumulative chaos points earned.
    ChaosPoints,
    /// Cumulative physics prop impacts.
    PropImpacts,
    /// Cumulative NPC ragdolls triggered.
    Ragdolls,
    /// Peak combo multiplier in tenths (`40` = `4.0x`, tracked as high-water mark).
    PeakComboTenths,
    /// Cumulative airborne hangtime in tenths of a second (`150` = `15.0s`).
    AirTimeDecisecs,
    /// Cumulative aerial Stunt Rings cleared.
    StuntRings,
    /// Cumulative ferret dook bursts unleashed.
    DookBursts,
    /// Cumulative stolen items delivered to Hoard Dens.
    HoardDeliveries,
    /// Cumulative Golden Ferret Trophies collected.
    TrophiesFound,
    /// Cumulative unique Hero Chaos Zones discovered.
    LandmarksDiscovered,
    /// Cumulative landmark gags triggered.
    GagsTriggered,
    /// Cumulative vehicle mounts.
    VehiclesMounted,
    /// Cumulative vehicle travel distance in whole meters.
    VehicleDistanceM,
    /// Cumulative ferret gear swaps or toggles.
    GearToggled,
    /// Unique Timed District Challenges completed.
    ChallengesCompleted,
    /// Unique Timed Sprint Checkpoint Races completed.
    RacesCompleted,
    /// Total Gold medals earned across challenges and races.
    GoldMedals,
}

impl TaskMetric {
    /// Returns `true` for high-water-mark metrics that keep the maximum value rather than summing.
    #[inline]
    pub const fn is_high_water_mark(self) -> bool {
        matches!(self, Self::PeakComboTenths)
    }
}

/// Immutable specification for one persistent Island Mischief Task.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TaskSpec {
    /// Zero-based task index (`0..TASK_COUNT`).
    pub id: usize,
    /// Thematic category.
    pub category: TaskCategory,
    /// Short punchy task name.
    pub title: &'static str,
    /// Concise objective description.
    pub description: &'static str,
    /// Gameplay metric that advances this task.
    pub metric: TaskMetric,
    /// Target value required to complete this task.
    pub target: u32,
    /// One-shot chaos score bonus awarded on completion.
    pub reward_points: u32,
}

/// Read-only copyable snapshot of a single Island Mischief Task with live progress.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TaskView {
    /// Zero-based task index (`0..TASK_COUNT`).
    pub id: usize,
    /// Thematic category.
    pub category: TaskCategory,
    /// Task title.
    pub title: &'static str,
    /// Task description.
    pub description: &'static str,
    /// Current progress clamped to `0..=target`.
    pub progress: u32,
    /// Target value required for completion.
    pub target: u32,
    /// `true` once completed.
    pub completed: bool,
    /// Chaos point reward granted on completion.
    pub reward_points: u32,
}

impl TaskView {
    /// Constructs a blank placeholder view used internally to initialize fixed arrays.
    pub(crate) const fn empty() -> Self {
        Self {
            id: 0,
            category: TaskCategory::Mayhem,
            title: "",
            description: "",
            progress: 0,
            target: 1,
            completed: false,
            reward_points: 0,
        }
    }

    /// Constructs a view from a static [`TaskSpec`] and runtime progress state.
    #[inline]
    pub(crate) const fn from_spec(spec: TaskSpec, progress: u32, completed: bool) -> Self {
        let clamped = if progress > spec.target {
            spec.target
        } else {
            progress
        };
        Self {
            id: spec.id,
            category: spec.category,
            title: spec.title,
            description: spec.description,
            progress: clamped,
            target: spec.target,
            completed,
            reward_points: spec.reward_points,
        }
    }
}

/// Zero-allocation stack-backed list of up to [`MAX_PINNED_TASKS`] pinned HUD mischief tasks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PinnedTasks {
    items: [TaskView; MAX_PINNED_TASKS],
    len: usize,
}

impl PinnedTasks {
    /// Creates an empty pinned task collection.
    #[inline]
    pub(crate) const fn new() -> Self {
        Self {
            items: [TaskView::empty(); MAX_PINNED_TASKS],
            len: 0,
        }
    }

    /// Appends a task if below [`MAX_PINNED_TASKS`].
    #[inline]
    pub(crate) fn push(&mut self, view: TaskView) {
        if self.len < MAX_PINNED_TASKS {
            self.items[self.len] = view;
            self.len += 1;
        }
    }

    /// Returns the active pinned tasks as a slice.
    #[inline]
    pub fn as_slice(&self) -> &[TaskView] {
        &self.items[..self.len]
    }

    /// Number of pinned tasks (`0..=MAX_PINNED_TASKS`).
    #[inline]
    pub const fn len(&self) -> usize {
        self.len
    }

    /// Returns `true` when no incomplete tasks remain to pin.
    #[inline]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Iterates over the pinned tasks without heap allocation.
    #[inline]
    pub fn iter(&self) -> std::slice::Iter<'_, TaskView> {
        self.as_slice().iter()
    }
}

impl Deref for PinnedTasks {
    type Target = [TaskView];

    #[inline]
    fn deref(&self) -> &Self::Target {
        self.as_slice()
    }
}

impl<'a> IntoIterator for &'a PinnedTasks {
    type Item = &'a TaskView;
    type IntoIter = std::slice::Iter<'a, TaskView>;

    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// Canonical registry of all 24 persistent Island Mischief Tasks (4 per category).
pub const TASK_SPECS: [TaskSpec; TASK_COUNT] = [
    // Mayhem (4)
    TaskSpec {
        id: 0,
        category: TaskCategory::Mayhem,
        title: "Glass & Crate Gremlin",
        description: "Smash 15 physics props across the island",
        metric: TaskMetric::PropImpacts,
        target: 15,
        reward_points: 300,
    },
    TaskSpec {
        id: 1,
        category: TaskCategory::Mayhem,
        title: "Bowling With Locals",
        description: "Send 10 islanders tumbling into ragdolls",
        metric: TaskMetric::Ragdolls,
        target: 10,
        reward_points: 450,
    },
    TaskSpec {
        id: 2,
        category: TaskCategory::Mayhem,
        title: "Combo Ferret 4x",
        description: "Reach a 4.0x chaos combo multiplier",
        metric: TaskMetric::PeakComboTenths,
        target: 40,
        reward_points: 500,
    },
    TaskSpec {
        id: 3,
        category: TaskCategory::Mayhem,
        title: "Ten Thousand Terror",
        description: "Rack up 10,000 total chaos points",
        metric: TaskMetric::ChaosPoints,
        target: 10_000,
        reward_points: 900,
    },
    // Acrobatics (4)
    TaskSpec {
        id: 4,
        category: TaskCategory::Acrobatics,
        title: "Dook Shockwave",
        description: "Unleash 10 ferret dook bursts",
        metric: TaskMetric::DookBursts,
        target: 10,
        reward_points: 300,
    },
    TaskSpec {
        id: 5,
        category: TaskCategory::Acrobatics,
        title: "Hangtime Houdini",
        description: "Log 15.0s of cumulative airborne hangtime",
        metric: TaskMetric::AirTimeDecisecs,
        target: 150,
        reward_points: 450,
    },
    TaskSpec {
        id: 6,
        category: TaskCategory::Acrobatics,
        title: "Ring Leader",
        description: "Fly through 6 aerial Stunt Rings",
        metric: TaskMetric::StuntRings,
        target: 6,
        reward_points: 600,
    },
    TaskSpec {
        id: 7,
        category: TaskCategory::Acrobatics,
        title: "Sky Ace",
        description: "Clear 16 aerial Stunt Rings",
        metric: TaskMetric::StuntRings,
        target: 16,
        reward_points: 1200,
    },
    // Heist (4)
    TaskSpec {
        id: 8,
        category: TaskCategory::Heist,
        title: "First Shiny Stash",
        description: "Deliver 3 stolen items to Hoard Dens",
        metric: TaskMetric::HoardDeliveries,
        target: 3,
        reward_points: 400,
    },
    TaskSpec {
        id: 9,
        category: TaskCategory::Heist,
        title: "Master Klepto",
        description: "Deliver 12 stolen items to Hoard Dens",
        metric: TaskMetric::HoardDeliveries,
        target: 12,
        reward_points: 800,
    },
    TaskSpec {
        id: 10,
        category: TaskCategory::Heist,
        title: "Golden Nose",
        description: "Collect 5 Golden Ferret Trophies",
        metric: TaskMetric::TrophiesFound,
        target: 5,
        reward_points: 500,
    },
    TaskSpec {
        id: 11,
        category: TaskCategory::Heist,
        title: "Treasure Baron",
        description: "Collect 15 Golden Ferret Trophies",
        metric: TaskMetric::TrophiesFound,
        target: 15,
        reward_points: 1100,
    },
    // Explorer (4)
    TaskSpec {
        id: 12,
        category: TaskCategory::Explorer,
        title: "Island Tourist",
        description: "Discover 6 Hero Chaos Zones",
        metric: TaskMetric::LandmarksDiscovered,
        target: 6,
        reward_points: 400,
    },
    TaskSpec {
        id: 13,
        category: TaskCategory::Explorer,
        title: "Grand Cartographer",
        description: "Discover 18 Hero Chaos Zones",
        metric: TaskMetric::LandmarksDiscovered,
        target: 18,
        reward_points: 900,
    },
    TaskSpec {
        id: 14,
        category: TaskCategory::Explorer,
        title: "Button Pusher",
        description: "Trigger 5 landmark gags",
        metric: TaskMetric::GagsTriggered,
        target: 5,
        reward_points: 450,
    },
    TaskSpec {
        id: 15,
        category: TaskCategory::Explorer,
        title: "Sabotage Specialist",
        description: "Trigger 15 landmark gags",
        metric: TaskMetric::GagsTriggered,
        target: 15,
        reward_points: 950,
    },
    // Gadgets (4)
    TaskSpec {
        id: 16,
        category: TaskCategory::Gadgets,
        title: "Grand Theft Ferret",
        description: "Mount 3 vehicles around the island",
        metric: TaskMetric::VehiclesMounted,
        target: 3,
        reward_points: 350,
    },
    TaskSpec {
        id: 17,
        category: TaskCategory::Gadgets,
        title: "Road Rash Rascal",
        description: "Drive or ride 600m in vehicles",
        metric: TaskMetric::VehicleDistanceM,
        target: 600,
        reward_points: 600,
    },
    TaskSpec {
        id: 18,
        category: TaskCategory::Gadgets,
        title: "Cross-Island Cruiser",
        description: "Travel 2,000m in vehicles",
        metric: TaskMetric::VehicleDistanceM,
        target: 2000,
        reward_points: 1100,
    },
    TaskSpec {
        id: 19,
        category: TaskCategory::Gadgets,
        title: "Tactical Drip",
        description: "Equip or swap 4 ferret gear toys",
        metric: TaskMetric::GearToggled,
        target: 4,
        reward_points: 350,
    },
    // Champion (4)
    TaskSpec {
        id: 20,
        category: TaskCategory::Champion,
        title: "District Challenger",
        description: "Complete 3 Timed District Challenges",
        metric: TaskMetric::ChallengesCompleted,
        target: 3,
        reward_points: 600,
    },
    TaskSpec {
        id: 21,
        category: TaskCategory::Champion,
        title: "Island Nemesis",
        description: "Complete 8 Timed District Challenges",
        metric: TaskMetric::ChallengesCompleted,
        target: 8,
        reward_points: 1200,
    },
    TaskSpec {
        id: 22,
        category: TaskCategory::Champion,
        title: "Checkpoint Speedster",
        description: "Finish 2 Sprint Checkpoint Races",
        metric: TaskMetric::RacesCompleted,
        target: 2,
        reward_points: 700,
    },
    TaskSpec {
        id: 23,
        category: TaskCategory::Champion,
        title: "Gold Standard",
        description: "Earn 5 Gold Medals in challenges or races",
        metric: TaskMetric::GoldMedals,
        target: 5,
        reward_points: 1500,
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashMap, HashSet};

    #[test]
    fn task_registry_has_24_unique_balanced_tasks() {
        let mut titles = HashSet::new();
        let mut per_cat: HashMap<TaskCategory, usize> = HashMap::new();
        for (i, spec) in TASK_SPECS.iter().enumerate() {
            assert_eq!(spec.id, i);
            assert!(titles.insert(spec.title), "Duplicate task {}", spec.title);
            assert!(spec.target > 0);
            assert!(spec.reward_points > 0);
            *per_cat.entry(spec.category).or_insert(0) += 1;
        }
        assert_eq!(titles.len(), TASK_COUNT);
        for cat in TaskCategory::ALL {
            assert_eq!(
                per_cat.get(&cat).copied().unwrap_or(0),
                4,
                "Category {cat:?} must have exactly 4 tasks"
            );
        }
    }
}
