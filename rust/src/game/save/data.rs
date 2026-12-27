//! Pure-Rust multi-slot save data structures, slot metadata, and summary formatting (Godot-free).

use crate::game::activities::{
    CHALLENGE_COUNT, GOLDEN_TROPHY_COUNT, RACE_COUNT, SECRET_SITE_COUNT, STUNT_RING_COUNT,
    TASK_COUNT,
};
use crate::game::story::{ClimaxBeat, StoryPhase, StoryState};
use crate::world::landmarks::LandmarkId;

/// Total save slots (`Autosave` + 3 manual slots).
pub const SAVE_SLOT_COUNT: usize = 4;
/// Number of player-writable manual save slots (`Slot 1`, `Slot 2`, `Slot 3`).
pub const MANUAL_SAVE_SLOT_COUNT: usize = 3;

/// Canonical save slot identifiers for multi-slot persistence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(usize)]
pub enum SaveSlotId {
    Autosave = 0,
    Slot1 = 1,
    Slot2 = 2,
    Slot3 = 3,
}

impl SaveSlotId {
    /// All four slots in Load-screen display order.
    pub const ALL: [Self; SAVE_SLOT_COUNT] = [Self::Autosave, Self::Slot1, Self::Slot2, Self::Slot3];
    /// Manual slots shown on the Save screen (Autosave cannot be manually overwritten).
    pub const MANUAL: [Self; MANUAL_SAVE_SLOT_COUNT] = [Self::Slot1, Self::Slot2, Self::Slot3];

    /// Zero-based array index (`0..SAVE_SLOT_COUNT`).
    #[inline]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Stable CLI/INI slot identifier.
    pub const fn id(self) -> &'static str {
        match self {
            Self::Autosave => "autosave",
            Self::Slot1 => "slot_1",
            Self::Slot2 => "slot_2",
            Self::Slot3 => "slot_3",
        }
    }

    /// Parses a stable slot identifier (case-insensitive).
    pub fn from_id(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "autosave" | "auto" => Some(Self::Autosave),
            "slot_1" | "slot1" | "1" => Some(Self::Slot1),
            "slot_2" | "slot2" | "2" => Some(Self::Slot2),
            "slot_3" | "slot3" | "3" => Some(Self::Slot3),
            _ => None,
        }
    }

    /// Human-readable display title shown on slot cards.
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Autosave => "Autosave",
            Self::Slot1 => "Save Slot 1",
            Self::Slot2 => "Save Slot 2",
            Self::Slot3 => "Save Slot 3",
        }
    }

    /// Compact pill tag for slot cards.
    pub const fn short_badge(self) -> &'static str {
        match self {
            Self::Autosave => "AUTO",
            Self::Slot1 => "SLOT 1",
            Self::Slot2 => "SLOT 2",
            Self::Slot3 => "SLOT 3",
        }
    }

    /// Godot `user://` file path storing this slot's full save snapshot.
    pub const fn file_path(self) -> &'static str {
        match self {
            Self::Autosave => "user://save_autosave.cfg",
            Self::Slot1 => "user://save_slot_1.cfg",
            Self::Slot2 => "user://save_slot_2.cfg",
            Self::Slot3 => "user://save_slot_3.cfg",
        }
    }

    /// Returns `true` for player-writable manual slots (`Slot1..=Slot3`).
    #[inline]
    pub const fn is_manual(self) -> bool {
        !matches!(self, Self::Autosave)
    }
}

/// Serializable player transform, camera pose, and nearest landmark metadata.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerSaveData {
    pub pos_m: [f32; 3],
    pub ferret_yaw_rad: f32,
    pub camera_yaw_rad: f32,
    pub camera_pitch_rad: f32,
    pub camera_distance_m: f32,
    pub nearest_landmark: LandmarkId,
}

impl Default for PlayerSaveData {
    fn default() -> Self {
        Self {
            pos_m: [0.0, 2.0, 0.0],
            ferret_yaw_rad: 0.0,
            camera_yaw_rad: 0.0,
            camera_pitch_rad: 0.28,
            camera_distance_m: 6.2,
            nearest_landmark: LandmarkId::AppleOrchardMarket,
        }
    }
}

/// Serializable persistent snapshot of `ChaosManager`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChaosSaveData {
    pub total_score: u64,
    pub total_hoarded: u32,
    pub total_ragdolls: u32,
    pub discovered: [bool; LandmarkId::COUNT],
    pub hoard_counts: [u32; LandmarkId::COUNT],
    pub quest_progress: [u32; LandmarkId::COUNT],
    pub quest_completed: [bool; LandmarkId::COUNT],
}

impl Default for ChaosSaveData {
    fn default() -> Self {
        Self {
            total_score: 0,
            total_hoarded: 0,
            total_ragdolls: 0,
            discovered: [false; LandmarkId::COUNT],
            hoard_counts: [0; LandmarkId::COUNT],
            quest_progress: [0; LandmarkId::COUNT],
            quest_completed: [false; LandmarkId::COUNT],
        }
    }
}

/// Serializable persistent snapshot of `ActivityTracker`.
#[derive(Debug, Clone, PartialEq)]
pub struct ActivitySaveData {
    pub trophies_found: [bool; GOLDEN_TROPHY_COUNT],
    pub rings_cleared: [bool; STUNT_RING_COUNT],
    pub secrets_discovered: [bool; SECRET_SITE_COUNT],
    pub secret_relics_found: [bool; SECRET_SITE_COUNT],
    pub challenge_medals: [u8; CHALLENGE_COUNT],
    pub race_medals: [u8; RACE_COUNT],
    pub race_best_times_secs: [Option<f32>; RACE_COUNT],
    pub task_progress: [u32; TASK_COUNT],
    pub task_completed: [bool; TASK_COUNT],
}

impl Default for ActivitySaveData {
    fn default() -> Self {
        Self {
            trophies_found: [false; GOLDEN_TROPHY_COUNT],
            rings_cleared: [false; STUNT_RING_COUNT],
            secrets_discovered: [false; SECRET_SITE_COUNT],
            secret_relics_found: [false; SECRET_SITE_COUNT],
            challenge_medals: [0; CHALLENGE_COUNT],
            race_medals: [0; RACE_COUNT],
            race_best_times_secs: [None; RACE_COUNT],
            task_progress: [0; TASK_COUNT],
            task_completed: [false; TASK_COUNT],
        }
    }
}

/// Serializable equipped wearable bitmask and active `[V]` ability index.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GearSaveData {
    pub equipped_mask_words: [u64; 3],
    pub active_ability_index: Option<u16>,
}

/// Full save-slot snapshot spanning player pose, chaos score, activities, gear, and story state.
#[derive(Debug, Clone, PartialEq)]
pub struct GameSaveData {
    pub timestamp: String,
    pub play_time_secs: u64,
    pub world_secs: f64,
    pub player: PlayerSaveData,
    pub chaos: ChaosSaveData,
    pub activities: ActivitySaveData,
    pub gear: GearSaveData,
    pub story: StoryState,
}

impl Default for GameSaveData {
    fn default() -> Self {
        Self {
            timestamp: String::new(),
            play_time_secs: 0,
            world_secs: 0.0,
            player: PlayerSaveData::default(),
            chaos: ChaosSaveData::default(),
            activities: ActivitySaveData::default(),
            gear: GearSaveData::default(),
            story: StoryState::new_onboarding(false),
        }
    }
}

/// Lightweight metadata displayed on Main Menu / Save / Load cards.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveSlotSummary {
    pub slot: SaveSlotId,
    pub occupied: bool,
    pub corrupt: bool,
    pub is_legacy_story_only: bool,
    pub timestamp: String,
    pub play_time_secs: u64,
    pub landmark_name: &'static str,
    pub chaos_score: u64,
    pub story_phase_label: &'static str,
    pub shinies_deposited: u8,
    pub trophies_found: usize,
}

impl SaveSlotSummary {
    /// Constructs an empty summary card for `slot`.
    pub const fn empty(slot: SaveSlotId) -> Self {
        Self {
            slot,
            occupied: false,
            corrupt: false,
            is_legacy_story_only: false,
            timestamp: String::new(),
            play_time_secs: 0,
            landmark_name: "",
            chaos_score: 0,
            story_phase_label: "",
            shinies_deposited: 0,
            trophies_found: 0,
        }
    }

    /// Constructs a corrupt-file summary card so unreadable saves are surfaced rather than masked.
    pub const fn corrupt(slot: SaveSlotId) -> Self {
        Self {
            slot,
            occupied: true,
            corrupt: true,
            is_legacy_story_only: false,
            timestamp: String::new(),
            play_time_secs: 0,
            landmark_name: "Corrupt Save File",
            chaos_score: 0,
            story_phase_label: "Unreadable — Overwrite or Delete",
            shinies_deposited: 0,
            trophies_found: 0,
        }
    }

    /// Builds a summary card from a loaded [`GameSaveData`] snapshot.
    pub fn from_save_data(slot: SaveSlotId, data: &GameSaveData, is_legacy_story_only: bool) -> Self {
        let trophies_found = data.activities.trophies_found.iter().filter(|&&v| v).count();
        Self {
            slot,
            occupied: true,
            corrupt: false,
            is_legacy_story_only,
            timestamp: data.timestamp.clone(),
            play_time_secs: data.play_time_secs,
            landmark_name: data.player.nearest_landmark.spec().short_name,
            chaos_score: data.chaos.total_score,
            story_phase_label: story_phase_display_label(data.story.phase),
            shinies_deposited: data.story.shinies_deposited_count(),
            trophies_found,
        }
    }
}

/// Friendly UI display label for a [`StoryPhase`].
pub const fn story_phase_display_label(phase: StoryPhase) -> &'static str {
    match phase {
        StoryPhase::Onboarding => "Prologue",
        StoryPhase::EpisodePlay => "Island Capers",
        StoryPhase::PreClimaxReveal => "Dome Lockdown",
        StoryPhase::Climax(ClimaxBeat::Beat1) => "Finale: Intake Vent",
        StoryPhase::Climax(ClimaxBeat::Beat2) => "Finale: Upper Gallery",
        StoryPhase::Climax(ClimaxBeat::Beat3) => "Finale: Hoard Avalanche",
        StoryPhase::Climax(ClimaxBeat::Beat4) => "Finale: Founder's Desk",
        StoryPhase::Climax(ClimaxBeat::Beat5) => "Finale: Ramp Launch",
        StoryPhase::Climax(ClimaxBeat::Beat6) => "Finale: Final Leap",
        StoryPhase::Climax(ClimaxBeat::Beat7) => "Finale: Console Shatter",
        StoryPhase::Climax(ClimaxBeat::Beat8) => "Finale: Celebration",
        StoryPhase::PostGameSandbox => "Post-Game Sandbox",
    }
}

/// Formats elapsed play time seconds into compact human-readable text (`42s`, `12m 34s`, `1h 05m`).
pub fn format_play_time(secs: u64) -> String {
    if secs < 60 {
        return format!("{secs}s");
    }
    let total_mins = secs / 60;
    let rem_secs = secs % 60;
    if total_mins < 60 {
        return format!("{total_mins}m {rem_secs:02}s");
    }
    let hours = total_mins / 60;
    let rem_mins = total_mins % 60;
    format!("{hours}h {rem_mins:02}m")
}
