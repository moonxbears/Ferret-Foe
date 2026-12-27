//! Pure-Rust story progression state machine, stage jump mappings, and invariants (Godot-free).
//! Free-order invariant: Episodes 1–3 may complete or deposit in any order; `hoard_den_stage`
//! always equals the count of distinct deposited Shinies (`0..=4`).

/// Number of episodic biome pairs.
pub const EPISODE_COUNT: usize = 4;
/// Number of locked story Shinies (one per episode).
pub const SHINY_COUNT: usize = 4;
/// Number of playable climax beats inside the Observation Dome.
pub const CLIMAX_BEAT_COUNT: usize = 8;

/// Four episodic biome pairs spanning the island west to east.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(usize)]
pub enum EpisodeId {
    Ep1 = 0,
    Ep2 = 1,
    Ep3 = 2,
    Ep4 = 3,
}

impl EpisodeId {
    pub const ALL: [Self; EPISODE_COUNT] = [Self::Ep1, Self::Ep2, Self::Ep3, Self::Ep4];

    pub const fn index(self) -> usize {
        self as usize
    }

    pub const fn from_index(idx: usize) -> Option<Self> {
        match idx {
            0 => Some(Self::Ep1),
            1 => Some(Self::Ep2),
            2 => Some(Self::Ep3),
            3 => Some(Self::Ep4),
            _ => None,
        }
    }

    pub const fn id(self) -> &'static str {
        match self {
            Self::Ep1 => "ep1",
            Self::Ep2 => "ep2",
            Self::Ep3 => "ep3",
            Self::Ep4 => "ep4",
        }
    }
}

/// Four locked childhood keepsakes stolen across the four episodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(usize)]
pub enum ShinyKind {
    RustySoupLadle = 0,
    CrackedTeacup = 1,
    OldPhoto = 2,
    GlowingKidsTrophy = 3,
}

impl ShinyKind {
    pub const ALL: [Self; SHINY_COUNT] = [
        Self::RustySoupLadle,
        Self::CrackedTeacup,
        Self::OldPhoto,
        Self::GlowingKidsTrophy,
    ];

    pub const fn index(self) -> usize {
        self as usize
    }

    pub const fn from_index(idx: usize) -> Option<Self> {
        match idx {
            0 => Some(Self::RustySoupLadle),
            1 => Some(Self::CrackedTeacup),
            2 => Some(Self::OldPhoto),
            3 => Some(Self::GlowingKidsTrophy),
            _ => None,
        }
    }

    pub const fn episode(self) -> EpisodeId {
        match self {
            Self::RustySoupLadle => EpisodeId::Ep1,
            Self::CrackedTeacup => EpisodeId::Ep2,
            Self::OldPhoto => EpisodeId::Ep3,
            Self::GlowingKidsTrophy => EpisodeId::Ep4,
        }
    }

    pub const fn id(self) -> &'static str {
        match self {
            Self::RustySoupLadle => "rusty_soup_ladle",
            Self::CrackedTeacup => "cracked_teacup",
            Self::OldPhoto => "old_photo",
            Self::GlowingKidsTrophy => "glowing_kids_trophy",
        }
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::RustySoupLadle => "The Rusty Soup Ladle",
            Self::CrackedTeacup => "The Cracked Teacup",
            Self::OldPhoto => "The Old Photo",
            Self::GlowingKidsTrophy => "The Glowing Kid's Trophy",
        }
    }

    pub fn from_id(raw: &str) -> Option<Self> {
        match raw {
            "rusty_soup_ladle" => Some(Self::RustySoupLadle),
            "cracked_teacup" => Some(Self::CrackedTeacup),
            "old_photo" => Some(Self::OldPhoto),
            "glowing_kids_trophy" => Some(Self::GlowingKidsTrophy),
            _ => None,
        }
    }

    /// Match a prop label or slug emitted by `PropTetherResult::Hoarded` (case-insensitive).
    pub fn from_item_label(raw: &str) -> Option<Self> {
        let lower = raw.trim().to_ascii_lowercase();
        if lower.contains("rusty") && lower.contains("ladle")
            || lower == "storyrustyladle"
            || lower == "story_rusty_ladle"
            || lower == "rusty_soup_ladle"
        {
            return Some(Self::RustySoupLadle);
        }
        if lower.contains("teacup")
            || lower == "storycrackedteacup"
            || lower == "story_cracked_teacup"
        {
            return Some(Self::CrackedTeacup);
        }
        if lower.contains("old photo")
            || lower.contains("old_photo")
            || lower == "storyoldphoto"
            || lower == "story_old_photo"
        {
            return Some(Self::OldPhoto);
        }
        if lower.contains("trophy")
            && (lower.contains("glowing") || lower.contains("kid") || lower.contains("story"))
        {
            return Some(Self::GlowingKidsTrophy);
        }
        None
    }
}

/// Visual, prop, crowd, and audio mood per episode biome pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum BiomeMood {
    #[default]
    Order,
    Madness,
    Celebration,
}

impl BiomeMood {
    pub const fn id(self) -> &'static str {
        match self {
            Self::Order => "Order",
            Self::Madness => "Madness",
            Self::Celebration => "Celebration",
        }
    }

    pub fn from_id(raw: &str) -> Option<Self> {
        match raw {
            "Order" => Some(Self::Order),
            "Madness" => Some(Self::Madness),
            "Celebration" => Some(Self::Celebration),
            _ => None,
        }
    }
}

/// Eight sequential beats of the playable Observation Dome climax heist.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum ClimaxBeat {
    Beat1 = 1,
    Beat2 = 2,
    Beat3 = 3,
    Beat4 = 4,
    Beat5 = 5,
    Beat6 = 6,
    Beat7 = 7,
    Beat8 = 8,
}

impl ClimaxBeat {
    pub const ALL: [Self; CLIMAX_BEAT_COUNT] = [
        Self::Beat1,
        Self::Beat2,
        Self::Beat3,
        Self::Beat4,
        Self::Beat5,
        Self::Beat6,
        Self::Beat7,
        Self::Beat8,
    ];

    pub const fn number(self) -> u8 {
        self as u8
    }

    pub const fn index(self) -> usize {
        (self as usize) - 1
    }

    pub const fn from_number(num: u8) -> Option<Self> {
        match num {
            1 => Some(Self::Beat1),
            2 => Some(Self::Beat2),
            3 => Some(Self::Beat3),
            4 => Some(Self::Beat4),
            5 => Some(Self::Beat5),
            6 => Some(Self::Beat6),
            7 => Some(Self::Beat7),
            8 => Some(Self::Beat8),
            _ => None,
        }
    }

    pub const fn next(self) -> Option<Self> {
        Self::from_number(self.number() + 1)
    }

    pub const fn id(self) -> &'static str {
        match self {
            Self::Beat1 => "Beat1",
            Self::Beat2 => "Beat2",
            Self::Beat3 => "Beat3",
            Self::Beat4 => "Beat4",
            Self::Beat5 => "Beat5",
            Self::Beat6 => "Beat6",
            Self::Beat7 => "Beat7",
            Self::Beat8 => "Beat8",
        }
    }
}

/// Macro story phase persisted in `user://story_save.cfg`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum StoryPhase {
    #[default]
    Onboarding,
    EpisodePlay,
    PreClimaxReveal,
    Climax(ClimaxBeat),
    PostGameSandbox,
}

impl StoryPhase {
    pub const fn id(self) -> &'static str {
        match self {
            Self::Onboarding => "Onboarding",
            Self::EpisodePlay => "EpisodePlay",
            Self::PreClimaxReveal => "PreClimaxReveal",
            Self::Climax(ClimaxBeat::Beat1) => "ClimaxBeat1",
            Self::Climax(ClimaxBeat::Beat2) => "ClimaxBeat2",
            Self::Climax(ClimaxBeat::Beat3) => "ClimaxBeat3",
            Self::Climax(ClimaxBeat::Beat4) => "ClimaxBeat4",
            Self::Climax(ClimaxBeat::Beat5) => "ClimaxBeat5",
            Self::Climax(ClimaxBeat::Beat6) => "ClimaxBeat6",
            Self::Climax(ClimaxBeat::Beat7) => "ClimaxBeat7",
            Self::Climax(ClimaxBeat::Beat8) => "ClimaxBeat8",
            Self::PostGameSandbox => "PostGameSandbox",
        }
    }

    pub fn from_id(raw: &str) -> Option<Self> {
        match raw {
            "Onboarding" => Some(Self::Onboarding),
            "EpisodePlay" => Some(Self::EpisodePlay),
            "PreClimaxReveal" => Some(Self::PreClimaxReveal),
            "ClimaxBeat1" => Some(Self::Climax(ClimaxBeat::Beat1)),
            "ClimaxBeat2" => Some(Self::Climax(ClimaxBeat::Beat2)),
            "ClimaxBeat3" => Some(Self::Climax(ClimaxBeat::Beat3)),
            "ClimaxBeat4" => Some(Self::Climax(ClimaxBeat::Beat4)),
            "ClimaxBeat5" => Some(Self::Climax(ClimaxBeat::Beat5)),
            "ClimaxBeat6" => Some(Self::Climax(ClimaxBeat::Beat6)),
            "ClimaxBeat7" => Some(Self::Climax(ClimaxBeat::Beat7)),
            "ClimaxBeat8" => Some(Self::Climax(ClimaxBeat::Beat8)),
            "PostGameSandbox" => Some(Self::PostGameSandbox),
            _ => None,
        }
    }
}

/// Canonical CLI and debug jump targets across the entire story arc.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StoryStageJump {
    Onboarding,
    Ep1,
    Ep2,
    Ep3,
    Ep4,
    PreClimax,
    Climax1,
    Climax2,
    Climax3,
    Climax4,
    Climax5,
    Climax6,
    Climax7,
    Climax8,
    PostGame,
}

impl StoryStageJump {
    pub fn parse_stage_id(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "onboarding" => Some(Self::Onboarding),
            "ep1" => Some(Self::Ep1),
            "ep2" => Some(Self::Ep2),
            "ep3" => Some(Self::Ep3),
            "ep4" => Some(Self::Ep4),
            "preclimax" => Some(Self::PreClimax),
            "climax1" => Some(Self::Climax1),
            "climax2" => Some(Self::Climax2),
            "climax3" => Some(Self::Climax3),
            "climax4" => Some(Self::Climax4),
            "climax5" => Some(Self::Climax5),
            "climax6" => Some(Self::Climax6),
            "climax7" => Some(Self::Climax7),
            "climax8" => Some(Self::Climax8),
            "postgame" => Some(Self::PostGame),
            _ => None,
        }
    }

    pub const fn stage_id(self) -> &'static str {
        match self {
            Self::Onboarding => "onboarding",
            Self::Ep1 => "ep1",
            Self::Ep2 => "ep2",
            Self::Ep3 => "ep3",
            Self::Ep4 => "ep4",
            Self::PreClimax => "preclimax",
            Self::Climax1 => "climax1",
            Self::Climax2 => "climax2",
            Self::Climax3 => "climax3",
            Self::Climax4 => "climax4",
            Self::Climax5 => "climax5",
            Self::Climax6 => "climax6",
            Self::Climax7 => "climax7",
            Self::Climax8 => "climax8",
            Self::PostGame => "postgame",
        }
    }
}

/// Complete serializable narrative progression state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoryState {
    pub phase: StoryPhase,
    pub episodes_completed: [bool; EPISODE_COUNT],
    pub biome_moods: [BiomeMood; EPISODE_COUNT],
    pub shinies_collected: [bool; SHINY_COUNT],
    pub shinies_deposited: [bool; SHINY_COUNT],
    pub hoard_den_stage: u8,
    pub fired_triggers: u128,
    /// Five-bit mask recording Ep 1 secret relic nods (`bits 0..5`).
    pub ep1_secret_nods: u8,
    /// Two-bit mask recording Ep 2 secret relic nods (`bits 0..2`).
    pub ep2_secret_nods: u8,
    /// Three-bit mask recording Ep 3 secret relic nods (`bits 0..2`).
    pub ep3_secret_nods: u8,
    /// Three-bit mask recording Ep 4 secret relic nods (`bits 0..3`).
    pub ep4_secret_nods: u8,
    pub derailed_loops: u8,
    pub dome_console_shattered: bool,
    pub skip_cinematics: bool,
}

impl Default for StoryState {
    fn default() -> Self {
        Self::new_onboarding(false)
    }
}

impl StoryState {
    pub const fn new_onboarding(skip_cinematics: bool) -> Self {
        Self {
            phase: StoryPhase::Onboarding,
            episodes_completed: [false; EPISODE_COUNT],
            biome_moods: [BiomeMood::Order; EPISODE_COUNT],
            shinies_collected: [false; SHINY_COUNT],
            shinies_deposited: [false; SHINY_COUNT],
            hoard_den_stage: 0,
            fired_triggers: 0,
            ep1_secret_nods: 0,
            ep2_secret_nods: 0,
            ep3_secret_nods: 0,
            ep4_secret_nods: 0,
            derailed_loops: 0,
            dome_console_shattered: false,
            skip_cinematics,
        }
    }

    pub fn episodes_completed_count(&self) -> u8 {
        self.episodes_completed.iter().filter(|&&done| done).count() as u8
    }

    pub fn shinies_collected_count(&self) -> u8 {
        self.shinies_collected.iter().filter(|&&has| has).count() as u8
    }

    pub fn shinies_deposited_count(&self) -> u8 {
        self.shinies_deposited.iter().filter(|&&has| has).count() as u8
    }

    pub fn fired_trigger_count(&self) -> u32 {
        self.fired_triggers.count_ones()
    }

    /// Number of distinct Ep 1 secret relic nods recorded (`0..=5`).
    pub fn ep1_secret_nods_count(&self) -> u8 {
        (self.ep1_secret_nods & 0x1F).count_ones() as u8
    }

    /// Number of distinct Ep 2 secret relic nods recorded (`0..=2`).
    pub fn ep2_secret_nods_count(&self) -> u8 {
        (self.ep2_secret_nods & 0x03).count_ones() as u8
    }

    /// Number of distinct Ep 3 secret relic nods recorded (`0..=2`).
    pub const fn ep3_secret_nods_count(&self) -> u8 {
        (self.ep3_secret_nods & 0b11).count_ones() as u8
    }

    /// Number of distinct Ep 4 secret relic nods recorded (`0..=3`).
    pub const fn ep4_secret_nods_count(&self) -> u8 {
        (self.ep4_secret_nods & 0b111).count_ones() as u8
    }

    /// Reconcile `hoard_den_stage` to match the distinct count of deposited Shinies (`0..=4`).
    pub fn reconcile_hoard_den_stage(&mut self) -> u8 {
        let count = self.shinies_deposited_count();
        self.hoard_den_stage = count;
        count
    }

    pub fn is_trigger_fired(&self, bit_index: u8) -> bool {
        if bit_index >= 128 {
            return false;
        }
        (self.fired_triggers & (1_u128 << bit_index)) != 0
    }

    /// Mark a trigger bit as fired; returns `true` iff it was not previously set.
    pub fn mark_trigger_fired(&mut self, bit_index: u8) -> bool {
        if bit_index >= 128 {
            return false;
        }
        let mask = 1_u128 << bit_index;
        if (self.fired_triggers & mask) != 0 {
            return false;
        }
        self.fired_triggers |= mask;
        true
    }

    /// Mark an episode completed, advancing `Onboarding -> EpisodePlay` if needed.
    /// Does not require Episodes 1–3 to be completed in sequence.
    pub fn mark_episode_completed(&mut self, episode: EpisodeId) -> bool {
        let idx = episode.index();
        let newly_completed = !self.episodes_completed[idx];
        self.episodes_completed[idx] = true;
        if self.phase == StoryPhase::Onboarding {
            self.phase = StoryPhase::EpisodePlay;
        }
        newly_completed
    }

    /// Shift a biome mood without ever downgrading `Celebration` back to `Order`/`Madness`.
    pub fn shift_biome_mood(&mut self, episode: EpisodeId, mood: BiomeMood) -> bool {
        let idx = episode.index();
        let current = self.biome_moods[idx];
        if current == mood || (current == BiomeMood::Celebration && mood != BiomeMood::Celebration) {
            return false;
        }
        self.biome_moods[idx] = mood;
        true
    }

    /// Record collecting a Shiny; returns `true` if newly collected.
    pub fn collect_shiny(&mut self, shiny: ShinyKind) -> bool {
        let idx = shiny.index();
        let newly_collected = !self.shinies_collected[idx];
        self.shinies_collected[idx] = true;
        if self.phase == StoryPhase::Onboarding {
            self.phase = StoryPhase::EpisodePlay;
        }
        newly_collected
    }

    /// Deposit a Shiny at the hoard den. Returns `Some(new_stage)` iff newly deposited.
    /// Reaching `4/4` deposited Shinies transitions `Onboarding`/`EpisodePlay` -> `PreClimaxReveal`.
    pub fn deposit_shiny(&mut self, shiny: ShinyKind) -> Option<u8> {
        let idx = shiny.index();
        self.shinies_collected[idx] = true;
        if self.shinies_deposited[idx] {
            return None;
        }
        self.shinies_deposited[idx] = true;
        let stage = self.reconcile_hoard_den_stage();
        if stage == SHINY_COUNT as u8
            && matches!(self.phase, StoryPhase::Onboarding | StoryPhase::EpisodePlay)
        {
            self.phase = StoryPhase::PreClimaxReveal;
        } else if self.phase == StoryPhase::Onboarding {
            self.phase = StoryPhase::EpisodePlay;
        }
        Some(stage)
    }

    /// Enter a climax beat (`Beat1..Beat8`); `Beat7` shatters the console and `Beat8` celebrates.
    pub fn enter_climax_beat(&mut self, beat: ClimaxBeat) -> bool {
        let prev_phase = self.phase;
        let prev_shattered = self.dome_console_shattered;
        let prev_moods = self.biome_moods;

        self.phase = StoryPhase::Climax(beat);
        if beat == ClimaxBeat::Beat7 {
            self.dome_console_shattered = true;
        } else if beat == ClimaxBeat::Beat8 {
            self.dome_console_shattered = true;
            self.biome_moods = [BiomeMood::Celebration; EPISODE_COUNT];
        }

        prev_phase != self.phase
            || prev_shattered != self.dome_console_shattered
            || prev_moods != self.biome_moods
    }

    pub fn shatter_dome_console(&mut self) -> bool {
        if self.dome_console_shattered {
            return false;
        }
        self.dome_console_shattered = true;
        true
    }

    /// Transition into the joyful post-game sandbox with all 4 biomes celebrating.
    pub fn enter_post_game(&mut self) -> bool {
        let changed = self.phase != StoryPhase::PostGameSandbox
            || !self.dome_console_shattered
            || self.biome_moods != [BiomeMood::Celebration; EPISODE_COUNT];
        self.phase = StoryPhase::PostGameSandbox;
        self.dome_console_shattered = true;
        self.biome_moods = [BiomeMood::Celebration; EPISODE_COUNT];
        changed
    }

    /// Advance climax monotonically (`Beat1 -> ... -> Beat8 -> PostGameSandbox`).
    pub fn advance_climax(&mut self) -> StoryPhase {
        match self.phase {
            StoryPhase::Climax(beat) => match beat.next() {
                Some(next_beat) => {
                    self.enter_climax_beat(next_beat);
                }
                None => {
                    self.enter_post_game();
                }
            },
            StoryPhase::PreClimaxReveal => {
                self.enter_climax_beat(ClimaxBeat::Beat1);
            }
            _ => {}
        }
        self.phase
    }

    /// Jump deterministically to a canonical debug/CLI stage while preserving `skip_cinematics`.
    pub fn apply_stage_jump(&mut self, jump: StoryStageJump) {
        let skip = self.skip_cinematics;
        *self = Self::new_onboarding(skip);
        match jump {
            StoryStageJump::Onboarding => {}
            StoryStageJump::Ep1 => {
                self.phase = StoryPhase::EpisodePlay;
            }
            StoryStageJump::Ep2 => {
                self.seed_completed_prefix(1);
                self.phase = StoryPhase::EpisodePlay;
            }
            StoryStageJump::Ep3 => {
                self.seed_completed_prefix(2);
                self.phase = StoryPhase::EpisodePlay;
            }
            StoryStageJump::Ep4 => {
                self.seed_completed_prefix(3);
                self.phase = StoryPhase::EpisodePlay;
            }
            StoryStageJump::PreClimax => {
                self.seed_completed_prefix(4);
                self.derailed_loops = 1;
                self.phase = StoryPhase::PreClimaxReveal;
            }
            StoryStageJump::Climax1 => self.seed_climax(ClimaxBeat::Beat1),
            StoryStageJump::Climax2 => self.seed_climax(ClimaxBeat::Beat2),
            StoryStageJump::Climax3 => self.seed_climax(ClimaxBeat::Beat3),
            StoryStageJump::Climax4 => self.seed_climax(ClimaxBeat::Beat4),
            StoryStageJump::Climax5 => self.seed_climax(ClimaxBeat::Beat5),
            StoryStageJump::Climax6 => self.seed_climax(ClimaxBeat::Beat6),
            StoryStageJump::Climax7 => self.seed_climax(ClimaxBeat::Beat7),
            StoryStageJump::Climax8 => self.seed_climax(ClimaxBeat::Beat8),
            StoryStageJump::PostGame => {
                self.seed_completed_prefix(4);
                self.derailed_loops = 1;
                self.enter_post_game();
            }
        }
    }

    fn seed_completed_prefix(&mut self, count: usize) {
        for idx in 0..count.min(EPISODE_COUNT) {
            self.episodes_completed[idx] = true;
            self.biome_moods[idx] = BiomeMood::Madness;
            self.shinies_collected[idx] = true;
            self.shinies_deposited[idx] = true;
        }
        self.reconcile_hoard_den_stage();
    }

    fn seed_climax(&mut self, beat: ClimaxBeat) {
        self.seed_completed_prefix(4);
        self.derailed_loops = 1;
        self.enter_climax_beat(beat);
    }
}
