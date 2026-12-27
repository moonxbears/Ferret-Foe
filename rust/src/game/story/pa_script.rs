//! Pure-Rust canonical 20-line PA voice script (`docs/story.md` §5.3) and zero-alloc
//! priority/cooldown queue scheduler (Godot-free).

use crate::game::story::config::{FactionVariant, RelationshipVariant};

/// Fixed capacity of pending PA lines waiting behind the active line.
pub const PA_QUEUE_CAPACITY: usize = 16;

/// Canonical identifiers for all 20 loudspeaker lines from `docs/story.md` §5.3.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum PaLineId {
    Line1 = 1,
    Line2 = 2,
    Line3 = 3,
    Line4 = 4,
    Line5 = 5,
    Line6 = 6,
    Line7 = 7,
    Line8 = 8,
    Line9 = 9,
    Line10 = 10,
    Line11 = 11,
    Line12 = 12,
    Line13 = 13,
    Line14 = 14,
    Line15 = 15,
    Line16 = 16,
    Line17 = 17,
    Line18 = 18,
    Line19 = 19,
    Line20 = 20,
}

impl PaLineId {
    pub const COUNT: usize = 20;

    pub const ALL: [Self; Self::COUNT] = [
        Self::Line1,
        Self::Line2,
        Self::Line3,
        Self::Line4,
        Self::Line5,
        Self::Line6,
        Self::Line7,
        Self::Line8,
        Self::Line9,
        Self::Line10,
        Self::Line11,
        Self::Line12,
        Self::Line13,
        Self::Line14,
        Self::Line15,
        Self::Line16,
        Self::Line17,
        Self::Line18,
        Self::Line19,
        Self::Line20,
    ];

    pub const fn number(self) -> u8 {
        self as u8
    }

    pub const fn index(self) -> usize {
        (self as usize) - 1
    }

    pub const fn from_number(num: u8) -> Option<Self> {
        match num {
            1 => Some(Self::Line1),
            2 => Some(Self::Line2),
            3 => Some(Self::Line3),
            4 => Some(Self::Line4),
            5 => Some(Self::Line5),
            6 => Some(Self::Line6),
            7 => Some(Self::Line7),
            8 => Some(Self::Line8),
            9 => Some(Self::Line9),
            10 => Some(Self::Line10),
            11 => Some(Self::Line11),
            12 => Some(Self::Line12),
            13 => Some(Self::Line13),
            14 => Some(Self::Line14),
            15 => Some(Self::Line15),
            16 => Some(Self::Line16),
            17 => Some(Self::Line17),
            18 => Some(Self::Line18),
            19 => Some(Self::Line19),
            20 => Some(Self::Line20),
            _ => None,
        }
    }

    pub const fn spec(self) -> &'static PaLineSpec {
        &PA_LINE_SPECS[self.index()]
    }
}

/// Delivery tone profile guiding loudspeaker EQ, pitch drift, and subtitle styling.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PaToneProfile {
    Polite,
    Cracked,
    Whispering,
    Celebratory,
}

/// Queue preemption priority (higher wins).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum PaPriority {
    Ambient = 0,
    ResolutionCrack = 1,
    PreClimaxOrPostGame = 2,
    Climax = 3,
}

/// Static metadata for one canonical PA announcement line.
#[derive(Debug, Clone, Copy)]
pub struct PaLineSpec {
    pub id: PaLineId,
    pub stage_label: &'static str,
    pub priority: PaPriority,
    pub tone_profile: PaToneProfile,
    pub cooldown_secs: f32,
    pub duration_secs: f32,
    pub pause_at_ms: Option<u32>,
    pub fade_tail_db: f32,
    pub vo_res_path: Option<&'static str>,
}

/// Metadata table for all 20 canonical PA lines (`docs/story.md` §5.3).
/// Lines `#13` and `#14` carry Ep 4 trailing-off prosody flags (`pause_at_ms.is_some()` and
/// `fade_tail_db < 0.0`).
pub const PA_LINE_SPECS: [PaLineSpec; PaLineId::COUNT] = [
    PaLineSpec {
        id: PaLineId::Line1,
        stage_label: "Onboarding",
        priority: PaPriority::Ambient,
        tone_profile: PaToneProfile::Polite,
        cooldown_secs: 60.0,
        duration_secs: 5.5,
        pause_at_ms: None,
        fade_tail_db: 0.0,
        vo_res_path: None,
    },
    PaLineSpec {
        id: PaLineId::Line2,
        stage_label: "Onboarding",
        priority: PaPriority::Ambient,
        tone_profile: PaToneProfile::Polite,
        cooldown_secs: 45.0,
        duration_secs: 3.5,
        pause_at_ms: None,
        fade_tail_db: 0.0,
        vo_res_path: None,
    },
    PaLineSpec {
        id: PaLineId::Line3,
        stage_label: "Ep 1 — Frontier",
        priority: PaPriority::Ambient,
        tone_profile: PaToneProfile::Polite,
        cooldown_secs: 45.0,
        duration_secs: 5.0,
        pause_at_ms: None,
        fade_tail_db: 0.0,
        vo_res_path: None,
    },
    PaLineSpec {
        id: PaLineId::Line4,
        stage_label: "Ep 1 — Frontier",
        priority: PaPriority::Ambient,
        tone_profile: PaToneProfile::Polite,
        cooldown_secs: 45.0,
        duration_secs: 5.0,
        pause_at_ms: None,
        fade_tail_db: 0.0,
        vo_res_path: None,
    },
    PaLineSpec {
        id: PaLineId::Line5,
        stage_label: "Ep 1 — Resolution crack",
        priority: PaPriority::ResolutionCrack,
        tone_profile: PaToneProfile::Cracked,
        cooldown_secs: 60.0,
        duration_secs: 6.5,
        pause_at_ms: Some(3600),
        fade_tail_db: -2.0,
        vo_res_path: None,
    },
    PaLineSpec {
        id: PaLineId::Line6,
        stage_label: "Ep 2 — Suburban",
        priority: PaPriority::Ambient,
        tone_profile: PaToneProfile::Polite,
        cooldown_secs: 45.0,
        duration_secs: 5.5,
        pause_at_ms: None,
        fade_tail_db: 0.0,
        vo_res_path: None,
    },
    PaLineSpec {
        id: PaLineId::Line7,
        stage_label: "Ep 2 — Suburban",
        priority: PaPriority::Ambient,
        tone_profile: PaToneProfile::Polite,
        cooldown_secs: 45.0,
        duration_secs: 4.5,
        pause_at_ms: None,
        fade_tail_db: 0.0,
        vo_res_path: None,
    },
    PaLineSpec {
        id: PaLineId::Line8,
        stage_label: "Ep 2 — Resolution crack",
        priority: PaPriority::ResolutionCrack,
        tone_profile: PaToneProfile::Cracked,
        cooldown_secs: 60.0,
        duration_secs: 6.5,
        pause_at_ms: Some(2900),
        fade_tail_db: -2.5,
        vo_res_path: None,
    },
    PaLineSpec {
        id: PaLineId::Line9,
        stage_label: "Ep 3 — Urban",
        priority: PaPriority::Ambient,
        tone_profile: PaToneProfile::Polite,
        cooldown_secs: 45.0,
        duration_secs: 5.5,
        pause_at_ms: None,
        fade_tail_db: 0.0,
        vo_res_path: None,
    },
    PaLineSpec {
        id: PaLineId::Line10,
        stage_label: "Ep 3 — Urban",
        priority: PaPriority::Ambient,
        tone_profile: PaToneProfile::Polite,
        cooldown_secs: 45.0,
        duration_secs: 4.5,
        pause_at_ms: None,
        fade_tail_db: 0.0,
        vo_res_path: None,
    },
    PaLineSpec {
        id: PaLineId::Line11,
        stage_label: "Ep 3 — Resolution crack",
        priority: PaPriority::ResolutionCrack,
        tone_profile: PaToneProfile::Cracked,
        cooldown_secs: 60.0,
        duration_secs: 6.0,
        pause_at_ms: Some(2700),
        fade_tail_db: -2.0,
        vo_res_path: None,
    },
    PaLineSpec {
        id: PaLineId::Line12,
        stage_label: "Ep 4 — Megalopolis",
        priority: PaPriority::Ambient,
        tone_profile: PaToneProfile::Polite,
        cooldown_secs: 45.0,
        duration_secs: 5.5,
        pause_at_ms: None,
        fade_tail_db: 0.0,
        vo_res_path: None,
    },
    PaLineSpec {
        id: PaLineId::Line13,
        stage_label: "Ep 4 — Megalopolis crack",
        priority: PaPriority::ResolutionCrack,
        tone_profile: PaToneProfile::Cracked,
        cooldown_secs: 60.0,
        duration_secs: 6.5,
        pause_at_ms: Some(4100),
        fade_tail_db: -6.0,
        vo_res_path: None,
    },
    PaLineSpec {
        id: PaLineId::Line14,
        stage_label: "Ep 4 — Megalopolis pier slip",
        priority: PaPriority::ResolutionCrack,
        tone_profile: PaToneProfile::Whispering,
        cooldown_secs: 60.0,
        duration_secs: 7.5,
        pause_at_ms: Some(5400),
        fade_tail_db: -9.5,
        vo_res_path: None,
    },
    PaLineSpec {
        id: PaLineId::Line15,
        stage_label: "Pre-Climax — 4/4 Den Reveal",
        priority: PaPriority::PreClimaxOrPostGame,
        tone_profile: PaToneProfile::Cracked,
        cooldown_secs: 30.0,
        duration_secs: 5.5,
        pause_at_ms: None,
        fade_tail_db: 0.0,
        vo_res_path: None,
    },
    PaLineSpec {
        id: PaLineId::Line16,
        stage_label: "Pre-Climax — Dome Lockdown",
        priority: PaPriority::PreClimaxOrPostGame,
        tone_profile: PaToneProfile::Whispering,
        cooldown_secs: 30.0,
        duration_secs: 6.0,
        pause_at_ms: Some(2500),
        fade_tail_db: -7.5,
        vo_res_path: None,
    },
    PaLineSpec {
        id: PaLineId::Line17,
        stage_label: "Climax — Vent Entry",
        priority: PaPriority::Climax,
        tone_profile: PaToneProfile::Cracked,
        cooldown_secs: 20.0,
        duration_secs: 6.5,
        pause_at_ms: Some(4300),
        fade_tail_db: -8.0,
        vo_res_path: None,
    },
    PaLineSpec {
        id: PaLineId::Line18,
        stage_label: "Climax — Console Approach",
        priority: PaPriority::Climax,
        tone_profile: PaToneProfile::Whispering,
        cooldown_secs: 20.0,
        duration_secs: 7.0,
        pause_at_ms: Some(4800),
        fade_tail_db: -6.5,
        vo_res_path: None,
    },
    PaLineSpec {
        id: PaLineId::Line19,
        stage_label: "Post-Game Celebration",
        priority: PaPriority::PreClimaxOrPostGame,
        tone_profile: PaToneProfile::Celebratory,
        cooldown_secs: 60.0,
        duration_secs: 6.0,
        pause_at_ms: None,
        fade_tail_db: 0.0,
        vo_res_path: None,
    },
    PaLineSpec {
        id: PaLineId::Line20,
        stage_label: "Post-Game Celebration",
        priority: PaPriority::PreClimaxOrPostGame,
        tone_profile: PaToneProfile::Celebratory,
        cooldown_secs: 60.0,
        duration_secs: 5.0,
        pause_at_ms: None,
        fade_tail_db: 0.0,
        vo_res_path: None,
    },
];

/// Render the exact line copy for `(id, faction, relationship)` with zero heap allocation.
/// Canonical `TidyCorp` + `OptionB` matches `docs/story.md` §5.3 verbatim.
pub const fn render_line_text(
    id: PaLineId,
    faction: FactionVariant,
    relationship: RelationshipVariant,
) -> &'static str {
    match id {
        PaLineId::Line1 => match faction {
            FactionVariant::TidyCorp => {
                "Welcome to Island Standard Harmony. Please keep elbows inside your smile and feelings on silent."
            }
            FactionVariant::MinistryOfStillness => {
                "Welcome to the Ministry of Stillness. Please keep elbows inside your smile and feelings on silent."
            }
        },
        PaLineId::Line2 => "Puddle splashing is paused until further notice.",
        PaLineId::Line3 => {
            "Reminder: Foghorns are for scheduled fog only. Unscheduled honesty will be logged."
        }
        PaLineId::Line4 => {
            "Crooked pine trees are currently undergoing straightening. Thank you for remaining perpendicular."
        }
        PaLineId::Line5 => {
            "Attention Frontier Sector: A stray dog has breached checklist perimeter. Do not pet. Repeat, do—oh, fine, he has very soft ears."
        }
        PaLineId::Line6 => {
            "Lawn inspection at 08:00. Blades exceeding forty-five degrees of personality will be trimmed with extreme politeness."
        }
        PaLineId::Line7 => {
            "Giggling on cul-de-sacs is now capped at two polite chuckles per household."
        }
        PaLineId::Line8 => {
            "Noise complaint logged at the skate park. Also... someone drew a chalk dragon on Curb C. It is... surprisingly well proportioned."
        }
        PaLineId::Line9 => {
            "The Art Museum reminds guests that blank cubes require zero dusting and never break anyone's heart."
        }
        PaLineId::Line10 => match faction {
            FactionVariant::TidyCorp => {
                "Confiscated crayons may be reclaimed in thirty-five business years."
            }
            FactionVariant::MinistryOfStillness => {
                "Confiscated crayons may be reclaimed after thirty-five quiet winters."
            }
        },
        PaLineId::Line11 => {
            "Please report any loose photographs to Lost & Forgotten. Wait—who put macaroni glitter on the museum floor?"
        }
        PaLineId::Line12 => {
            "Commuters: walk in single file, blink every four seconds, and avoid making eye contact with nostalgia."
        }
        PaLineId::Line13 => {
            "Notice: Nostalgic daydreaming delays the skybridge by six seconds. I used to—ahem—trains depart on schedule."
        }
        PaLineId::Line14 => {
            "Reminder: The carnival pier is... quiet today. I miss how loud it used to be when the ferris wheel squeaked. ...Resume walking, please."
        }
        PaLineId::Line15 => match faction {
            FactionVariant::TidyCorp => {
                "Alert: Unauthorized treehouse geometry detected on Frontier-edge soil. Initiating Frosted Glass Mode."
            }
            FactionVariant::MinistryOfStillness => {
                "Alert: Unauthorized treehouse geometry detected on Frontier-edge soil. Initiating Stillness Glass Mode."
            }
        },
        PaLineId::Line16 => match relationship {
            RelationshipVariant::OptionB => {
                "Nothing breaks if nobody plays with it. ...Right? Someone please keep everything right where it is."
            }
            RelationshipVariant::OptionA => {
                "Nothing breaks if nobody plays with it. ...Right? Whoever is listening, please leave it untouched."
            }
        },
        PaLineId::Line17 => match relationship {
            RelationshipVariant::OptionB => {
                "Excuse me, small noodle intruder—please stop putting the soup ladle in the vent—that one still smells like..."
            }
            RelationshipVariant::OptionA => {
                "Excuse me, unfamiliar noodle intruder—please stop putting that old soup ladle in the vent—I don't know how you found..."
            }
        },
        PaLineId::Line18 => match relationship {
            RelationshipVariant::OptionB => {
                "Wait. Don't drop that! If you crack the console, everything gets messy again and I can't... I can't hold it all still by myself."
            }
            RelationshipVariant::OptionA => {
                "Wait. Don't drop that! If a stranger cracks the console, everything gets messy again and I can't... I can't hold it all still by myself."
            }
        },
        PaLineId::Line19 => {
            "Island Update: All checklists have been converted into paper airplanes. Puddle splashing is permanently unpaused."
        }
        PaLineId::Line20 => {
            "Attention everyone: that ferret stole my best trophy. Somebody hand him a kazoo."
        }
    }
}

/// Zero-allocation priority queue and cooldown tracker for PA loudspeaker lines.
#[derive(Debug, Clone)]
pub struct PaQueueState {
    active: Option<PaLineId>,
    active_remaining_secs: f32,
    pending: [Option<PaLineId>; PA_QUEUE_CAPACITY],
    pending_len: usize,
    cooldowns_secs: [f32; PaLineId::COUNT],
    total_queued: u64,
}

impl Default for PaQueueState {
    fn default() -> Self {
        Self::new()
    }
}

impl PaQueueState {
    pub const fn new() -> Self {
        Self {
            active: None,
            active_remaining_secs: 0.0,
            pending: [None; PA_QUEUE_CAPACITY],
            pending_len: 0,
            cooldowns_secs: [0.0; PaLineId::COUNT],
            total_queued: 0,
        }
    }

    /// Enqueue a line respecting cooldown deduplication and priority preemption.
    /// Returns `true` iff the line was accepted.
    pub fn enqueue(&mut self, id: PaLineId) -> bool {
        let idx = id.index();
        if self.cooldowns_secs[idx] > 0.0 {
            return false;
        }
        if self.active == Some(id) || self.is_pending(id) {
            return false;
        }
        let spec = id.spec();
        match self.active {
            None => {
                self.activate(id);
                self.total_queued = self.total_queued.saturating_add(1);
                true
            }
            Some(current) if spec.priority > current.spec().priority => {
                self.insert_sorted(current);
                self.activate(id);
                self.total_queued = self.total_queued.saturating_add(1);
                true
            }
            Some(_) => {
                if !self.insert_sorted(id) {
                    return false;
                }
                self.cooldowns_secs[idx] = spec.cooldown_secs;
                self.total_queued = self.total_queued.saturating_add(1);
                true
            }
        }
    }

    /// Advance active timer and cooldowns with zero heap allocations.
    pub fn tick(&mut self, dt_secs: f32) {
        if !dt_secs.is_finite() || dt_secs <= 0.0 {
            return;
        }
        for cd in &mut self.cooldowns_secs {
            if *cd > 0.0 {
                *cd = (*cd - dt_secs).max(0.0);
            }
        }
        if self.active.is_some() {
            self.active_remaining_secs -= dt_secs;
            if self.active_remaining_secs <= 0.0 {
                self.active = None;
                self.active_remaining_secs = 0.0;
                self.promote_next_pending();
            }
        } else if self.pending_len > 0 {
            self.promote_next_pending();
        }
    }

    pub const fn active_line_id(&self) -> Option<PaLineId> {
        self.active
    }

    pub const fn active_text(
        &self,
        faction: FactionVariant,
        relationship: RelationshipVariant,
    ) -> &'static str {
        match self.active {
            Some(id) => render_line_text(id, faction, relationship),
            None => "",
        }
    }

    pub const fn queued_count(&self) -> usize {
        self.pending_len
    }

    pub const fn total_queued(&self) -> u64 {
        self.total_queued
    }

    pub fn clear(&mut self) {
        self.active = None;
        self.active_remaining_secs = 0.0;
        self.pending = [None; PA_QUEUE_CAPACITY];
        self.pending_len = 0;
        self.cooldowns_secs = [0.0; PaLineId::COUNT];
    }

    pub fn reset_all(&mut self) {
        self.clear();
        self.total_queued = 0;
    }

    fn activate(&mut self, id: PaLineId) {
        let spec = id.spec();
        self.active = Some(id);
        self.active_remaining_secs = spec.duration_secs;
        self.cooldowns_secs[id.index()] = spec.cooldown_secs;
    }

    fn is_pending(&self, id: PaLineId) -> bool {
        self.pending[..self.pending_len]
            .iter()
            .any(|slot| *slot == Some(id))
    }

    fn insert_sorted(&mut self, id: PaLineId) -> bool {
        let incoming_prio = id.spec().priority;
        let mut insert_at = self.pending_len;
        for (i, slot) in self.pending[..self.pending_len].iter().enumerate() {
            if let Some(existing) = *slot
                && incoming_prio > existing.spec().priority
            {
                insert_at = i;
                break;
            }
        }
        if self.pending_len == PA_QUEUE_CAPACITY {
            if insert_at >= PA_QUEUE_CAPACITY {
                return false;
            }
            self.pending_len -= 1;
        }
        let mut shift = self.pending_len;
        while shift > insert_at {
            self.pending[shift] = self.pending[shift - 1];
            shift -= 1;
        }
        self.pending[insert_at] = Some(id);
        self.pending_len += 1;
        true
    }

    fn promote_next_pending(&mut self) {
        let Some(next) = self.pending[0] else {
            self.pending_len = 0;
            return;
        };
        for i in 1..self.pending_len {
            self.pending[i - 1] = self.pending[i];
        }
        self.pending_len -= 1;
        self.pending[self.pending_len] = None;
        self.active = Some(next);
        self.active_remaining_secs = next.spec().duration_secs;
    }
}
