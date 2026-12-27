//! Pure-Rust canonical registry of all 28 story triggers (`docs/story-milestone-plan.md` §7)
//! and zero-allocation evaluator using squared-distance checks and a `u128` dedup bitmask
//! (Godot-free).

use crate::game::story::events::{CameraBeatKind, StoryEvent, StoryEventQueue};
use crate::game::story::pa_script::{PaLineId, PaQueueState};
use crate::game::story::state::{BiomeMood, ClimaxBeat, EpisodeId, ShinyKind, StoryPhase, StoryState};
use crate::world::LandmarkId;
use crate::world::builders::GagKind;
use crate::world::caves::SecretSiteId;

/// Total number of canonical story triggers (`docs/story-milestone-plan.md` §7).
pub const TRIGGER_COUNT: usize = 28;
/// Duration of the radial post-shatter island unlock wave (`s`).
pub const CLIMAX_UNLOCK_WAVE_SECS: f32 = 2.4;
/// Approximate radial speed of the post-shatter unlock wave across the island (`m/s`).
pub const CLIMAX_UNLOCK_WAVE_SPEED_MPS: f32 = 1400.0;

const ONBOARDING_DELAY_SECS: f32 = 0.25;
const FIRE_LOOKOUT_POS_M: [f32; 3] = [-1290.0, 12.0, -560.0];
const CITY_ART_MUSEUM_EAST_VENT_M: [f32; 3] = [822.0, 1.5, 332.0];
const OBSERVATION_DOME_POS_M: [f32; 3] = [1550.0, 9.0, -675.0];
const DOG_REUNION_RADIUS_M: f32 = 4.0;
const MUSEUM_VENT_RADIUS_M: f32 = 5.0;
const DOME_INTAKE_RADIUS_M: f32 = 6.0;
const DOME_RING_RADIUS_M: f32 = 16.0;
const DOME_RAMP_RADIUS_M: f32 = 6.0;
const DOME_HANG_RADIUS_M: f32 = 5.0;

// Stable bit indices inside `StoryState::fired_triggers: u128` (never reuse or reorder).
const BIT_ONB_ENTER: u8 = 0;
const BIT_EP1_CLIPBOARD: u8 = 1;
const BIT_EP1_FOGHORN_JAM: u8 = 2;
const BIT_EP1_RURAL_TIEIN: u8 = 3;
const BIT_EP1_DOG_REUNION: u8 = 4;
const BIT_EP1_LADLE_GRAB: u8 = 5;
const BIT_EP1_DEN_1_4: u8 = 6;
const BIT_EP2_CLOCHE_POP: u8 = 7;
const BIT_EP2_DECIBEL_POP: u8 = 8;
const BIT_EP2_DEN_2_4: u8 = 9;
const BIT_EP3_VENT_ENTER: u8 = 10;
const BIT_EP3_CUBE_SWAP: u8 = 11;
const BIT_EP3_PHOTO_GRAB: u8 = 12;
const BIT_EP3_CURATOR_LAUGH: u8 = 13;
const BIT_EP3_DEN_3_4: u8 = 14;
const BIT_EP4_TURNSTILE_JAM: u8 = 15;
const BIT_EP4_RAIL_DERAIL: u8 = 16;
const BIT_EP4_TROPHY_GRAB: u8 = 17;
const BIT_PRECLIMAX_DEN_4_4: u8 = 18;
const BIT_PRECLIMAX_DOME_LOCK: u8 = 19;
const BIT_CLIMAX_B1_VENT: u8 = 20;
const BIT_CLIMAX_B2_RING: u8 = 21;
const BIT_CLIMAX_B3_VENT_DUMP: u8 = 22;
const BIT_CLIMAX_B4_DRAWER: u8 = 23;
const BIT_CLIMAX_B5_LAUNCH: u8 = 24;
const BIT_CLIMAX_B6_HANG: u8 = 25;
const BIT_CLIMAX_B7_SHATTER: u8 = 26;
const BIT_CLIMAX_B8_POSTGAME: u8 = 27;

/// Trigger source classification (`docs/story-milestone-plan.md` §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StoryTriggerKind {
    SpatialVolume,
    PhysicsImpulse,
    ItemGrabbed,
    HoardDeposit,
    GagCompleted,
    RailDerail,
    TimerElapsed,
    StateGate,
}

/// Zero-allocation predicate checked during automatic trigger evaluation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StoryPredicate {
    Always,
    OnboardingElapsed {
        min_elapsed_secs: f32,
    },
    SpatialSphere {
        center: [f32; 3],
        radius_sq_m: f32,
        requires_trigger_bit: Option<u8>,
    },
    HoardStageGate {
        min_stage: u8,
        requires_trigger_bit: u8,
    },
    RequiresTrigger(u8),
}

impl StoryPredicate {
    pub fn is_satisfied(
        self,
        elapsed_secs: f32,
        ferret_pos: [f32; 3],
        automated_run: bool,
        state: &StoryState,
    ) -> bool {
        match self {
            Self::Always => true,
            Self::OnboardingElapsed { min_elapsed_secs } => {
                !automated_run && elapsed_secs >= min_elapsed_secs
            }
            Self::SpatialSphere {
                center,
                radius_sq_m,
                requires_trigger_bit,
            } => {
                if let Some(bit) = requires_trigger_bit
                    && !state.is_trigger_fired(bit)
                {
                    return false;
                }
                dist_sq_3d(ferret_pos, center) <= radius_sq_m
            }
            Self::HoardStageGate {
                min_stage,
                requires_trigger_bit,
            } => state.hoard_den_stage >= min_stage && state.is_trigger_fired(requires_trigger_bit),
            Self::RequiresTrigger(bit) => state.is_trigger_fired(bit),
        }
    }
}

/// Immutable descriptor for a canonical story trigger.
#[derive(Debug, Clone, Copy)]
pub struct StoryTriggerSpec {
    pub id: &'static str,
    pub bit_index: u8,
    pub kind: StoryTriggerKind,
    pub predicate: StoryPredicate,
}

const fn sq(v: f32) -> f32 {
    v * v
}

/// Canonical registry of all 28 story triggers (`docs/story-milestone-plan.md` §7).
pub const STORY_TRIGGERS: [StoryTriggerSpec; TRIGGER_COUNT] = [
    StoryTriggerSpec {
        id: "T_ONB_ENTER",
        bit_index: BIT_ONB_ENTER,
        kind: StoryTriggerKind::TimerElapsed,
        predicate: StoryPredicate::OnboardingElapsed {
            min_elapsed_secs: ONBOARDING_DELAY_SECS,
        },
    },
    StoryTriggerSpec {
        id: "T_EP1_CLIPBOARD",
        bit_index: BIT_EP1_CLIPBOARD,
        kind: StoryTriggerKind::PhysicsImpulse,
        predicate: StoryPredicate::Always,
    },
    StoryTriggerSpec {
        id: "T_EP1_FOGHORN_JAM",
        bit_index: BIT_EP1_FOGHORN_JAM,
        kind: StoryTriggerKind::GagCompleted,
        predicate: StoryPredicate::Always,
    },
    StoryTriggerSpec {
        id: "T_EP1_RURAL_TIEIN",
        bit_index: BIT_EP1_RURAL_TIEIN,
        kind: StoryTriggerKind::GagCompleted,
        predicate: StoryPredicate::Always,
    },
    StoryTriggerSpec {
        id: "T_EP1_DOG_REUNION",
        bit_index: BIT_EP1_DOG_REUNION,
        kind: StoryTriggerKind::SpatialVolume,
        predicate: StoryPredicate::SpatialSphere {
            center: FIRE_LOOKOUT_POS_M,
            radius_sq_m: sq(DOG_REUNION_RADIUS_M),
            requires_trigger_bit: Some(BIT_EP1_FOGHORN_JAM),
        },
    },
    StoryTriggerSpec {
        id: "T_EP1_LADLE_GRAB",
        bit_index: BIT_EP1_LADLE_GRAB,
        kind: StoryTriggerKind::ItemGrabbed,
        predicate: StoryPredicate::Always,
    },
    StoryTriggerSpec {
        id: "T_EP1_DEN_1_4",
        bit_index: BIT_EP1_DEN_1_4,
        kind: StoryTriggerKind::HoardDeposit,
        predicate: StoryPredicate::Always,
    },
    StoryTriggerSpec {
        id: "T_EP2_CLOCHE_POP",
        bit_index: BIT_EP2_CLOCHE_POP,
        kind: StoryTriggerKind::PhysicsImpulse,
        predicate: StoryPredicate::Always,
    },
    StoryTriggerSpec {
        id: "T_EP2_DECIBEL_POP",
        bit_index: BIT_EP2_DECIBEL_POP,
        kind: StoryTriggerKind::GagCompleted,
        predicate: StoryPredicate::Always,
    },
    StoryTriggerSpec {
        id: "T_EP2_DEN_2_4",
        bit_index: BIT_EP2_DEN_2_4,
        kind: StoryTriggerKind::HoardDeposit,
        predicate: StoryPredicate::Always,
    },
    StoryTriggerSpec {
        id: "T_EP3_VENT_ENTER",
        bit_index: BIT_EP3_VENT_ENTER,
        kind: StoryTriggerKind::SpatialVolume,
        predicate: StoryPredicate::SpatialSphere {
            center: CITY_ART_MUSEUM_EAST_VENT_M,
            radius_sq_m: sq(MUSEUM_VENT_RADIUS_M),
            requires_trigger_bit: None,
        },
    },
    StoryTriggerSpec {
        id: "T_EP3_CUBE_SWAP",
        bit_index: BIT_EP3_CUBE_SWAP,
        kind: StoryTriggerKind::PhysicsImpulse,
        predicate: StoryPredicate::Always,
    },
    StoryTriggerSpec {
        id: "T_EP3_PHOTO_GRAB",
        bit_index: BIT_EP3_PHOTO_GRAB,
        kind: StoryTriggerKind::ItemGrabbed,
        predicate: StoryPredicate::Always,
    },
    StoryTriggerSpec {
        id: "T_EP3_CURATOR_LAUGH",
        bit_index: BIT_EP3_CURATOR_LAUGH,
        kind: StoryTriggerKind::StateGate,
        predicate: StoryPredicate::RequiresTrigger(BIT_EP3_PHOTO_GRAB),
    },
    StoryTriggerSpec {
        id: "T_EP3_DEN_3_4",
        bit_index: BIT_EP3_DEN_3_4,
        kind: StoryTriggerKind::HoardDeposit,
        predicate: StoryPredicate::Always,
    },
    StoryTriggerSpec {
        id: "T_EP4_TURNSTILE_JAM",
        bit_index: BIT_EP4_TURNSTILE_JAM,
        kind: StoryTriggerKind::PhysicsImpulse,
        predicate: StoryPredicate::Always,
    },
    StoryTriggerSpec {
        id: "T_EP4_RAIL_DERAIL",
        bit_index: BIT_EP4_RAIL_DERAIL,
        kind: StoryTriggerKind::RailDerail,
        predicate: StoryPredicate::Always,
    },
    StoryTriggerSpec {
        id: "T_EP4_TROPHY_GRAB",
        bit_index: BIT_EP4_TROPHY_GRAB,
        kind: StoryTriggerKind::ItemGrabbed,
        predicate: StoryPredicate::Always,
    },
    StoryTriggerSpec {
        id: "T_PRECLIMAX_DEN_4_4",
        bit_index: BIT_PRECLIMAX_DEN_4_4,
        kind: StoryTriggerKind::HoardDeposit,
        predicate: StoryPredicate::Always,
    },
    StoryTriggerSpec {
        id: "T_PRECLIMAX_DOME_LOCK",
        bit_index: BIT_PRECLIMAX_DOME_LOCK,
        kind: StoryTriggerKind::StateGate,
        predicate: StoryPredicate::HoardStageGate {
            min_stage: 4,
            requires_trigger_bit: BIT_PRECLIMAX_DEN_4_4,
        },
    },
    StoryTriggerSpec {
        id: "T_CLIMAX_B1_VENT",
        bit_index: BIT_CLIMAX_B1_VENT,
        kind: StoryTriggerKind::SpatialVolume,
        predicate: StoryPredicate::SpatialSphere {
            center: OBSERVATION_DOME_POS_M,
            radius_sq_m: sq(DOME_INTAKE_RADIUS_M),
            requires_trigger_bit: Some(BIT_PRECLIMAX_DOME_LOCK),
        },
    },
    StoryTriggerSpec {
        id: "T_CLIMAX_B2_RING",
        bit_index: BIT_CLIMAX_B2_RING,
        kind: StoryTriggerKind::SpatialVolume,
        predicate: StoryPredicate::SpatialSphere {
            center: OBSERVATION_DOME_POS_M,
            radius_sq_m: sq(DOME_RING_RADIUS_M),
            requires_trigger_bit: Some(BIT_CLIMAX_B1_VENT),
        },
    },
    StoryTriggerSpec {
        id: "T_CLIMAX_B3_VENT_DUMP",
        bit_index: BIT_CLIMAX_B3_VENT_DUMP,
        kind: StoryTriggerKind::PhysicsImpulse,
        predicate: StoryPredicate::Always,
    },
    StoryTriggerSpec {
        id: "T_CLIMAX_B4_DRAWER",
        bit_index: BIT_CLIMAX_B4_DRAWER,
        kind: StoryTriggerKind::PhysicsImpulse,
        predicate: StoryPredicate::Always,
    },
    StoryTriggerSpec {
        id: "T_CLIMAX_B5_LAUNCH",
        bit_index: BIT_CLIMAX_B5_LAUNCH,
        kind: StoryTriggerKind::SpatialVolume,
        predicate: StoryPredicate::SpatialSphere {
            center: OBSERVATION_DOME_POS_M,
            radius_sq_m: sq(DOME_RAMP_RADIUS_M),
            requires_trigger_bit: Some(BIT_CLIMAX_B4_DRAWER),
        },
    },
    StoryTriggerSpec {
        id: "T_CLIMAX_B6_HANG",
        bit_index: BIT_CLIMAX_B6_HANG,
        kind: StoryTriggerKind::SpatialVolume,
        predicate: StoryPredicate::SpatialSphere {
            center: OBSERVATION_DOME_POS_M,
            radius_sq_m: sq(DOME_HANG_RADIUS_M),
            requires_trigger_bit: Some(BIT_CLIMAX_B5_LAUNCH),
        },
    },
    StoryTriggerSpec {
        id: "T_CLIMAX_B7_SHATTER",
        bit_index: BIT_CLIMAX_B7_SHATTER,
        kind: StoryTriggerKind::PhysicsImpulse,
        predicate: StoryPredicate::Always,
    },
    StoryTriggerSpec {
        id: "T_CLIMAX_B8_POSTGAME",
        bit_index: BIT_CLIMAX_B8_POSTGAME,
        kind: StoryTriggerKind::TimerElapsed,
        predicate: StoryPredicate::RequiresTrigger(BIT_CLIMAX_B7_SHATTER),
    },
];

/// Look up a canonical trigger specification by exact ID string.
pub fn find_trigger_by_id(id: &str) -> Option<&'static StoryTriggerSpec> {
    STORY_TRIGGERS.iter().find(|spec| spec.id == id)
}

/// Whether the Ep 1 Fire Lookout treeline stray-dog gate is open.
/// Returns `true` once `T_EP1_FOGHORN_JAM` has fired or Ep 1 is marked completed.
pub fn is_ep1_dog_gate_open(state: &StoryState) -> bool {
    state.is_trigger_fired(BIT_EP1_FOGHORN_JAM)
        || state.episodes_completed[EpisodeId::Ep1.index()]
}

/// Whether the Ep 2 Suburban Skate Park symmetry barricade is open.
/// Returns `true` once `T_EP2_DECIBEL_POP` has fired or Ep 2 is marked completed.
pub fn is_ep2_skate_barricade_open(state: &StoryState) -> bool {
    state.is_trigger_fired(BIT_EP2_DECIBEL_POP)
        || state.episodes_completed[EpisodeId::Ep2.index()]
}

/// Whether the Ep 2 velvet cloche has popped, exposing or taking `CrackedTeacup`.
/// Returns `true` once `T_EP2_CLOCHE_POP` has fired or `CrackedTeacup` is collected/deposited.
pub fn is_ep2_cloche_popped(state: &StoryState) -> bool {
    state.is_trigger_fired(BIT_EP2_CLOCHE_POP)
        || state.shinies_collected[ShinyKind::CrackedTeacup.index()]
        || state.shinies_deposited[ShinyKind::CrackedTeacup.index()]
}

/// Whether the Ep 3 City Art Museum vault grate is open.
/// Returns `true` once `T_EP3_CUBE_SWAP` or `T_EP3_PHOTO_GRAB` has fired, or Ep 3 is completed.
pub fn is_ep3_vault_open(state: &StoryState) -> bool {
    state.is_trigger_fired(BIT_EP3_CUBE_SWAP)
        || state.is_trigger_fired(BIT_EP3_PHOTO_GRAB)
        || state.episodes_completed[EpisodeId::Ep3.index()]
}

/// Whether the Ep 3 `OldPhoto` Shiny has been taken from the museum vault.
/// Returns `true` once `T_EP3_PHOTO_GRAB` has fired or `OldPhoto` is collected/deposited.
pub fn is_ep3_photo_taken(state: &StoryState) -> bool {
    state.is_trigger_fired(BIT_EP3_PHOTO_GRAB)
        || state.shinies_collected[ShinyKind::OldPhoto.index()]
        || state.shinies_deposited[ShinyKind::OldPhoto.index()]
}

/// Whether the Ep 4 Metro Skybridge Plaza turnstile barrier has been jammed open.
/// Returns `true` once `T_EP4_TURNSTILE_JAM` has fired or Ep 4 is marked completed.
pub fn is_ep4_turnstile_jammed(state: &StoryState) -> bool {
    state.is_trigger_fired(BIT_EP4_TURNSTILE_JAM)
        || state.episodes_completed[EpisodeId::Ep4.index()]
}

/// Whether the Ep 4 Megalopolis Loop rail has derailed into festive variable-schedule mode.
/// Returns `true` once `T_EP4_RAIL_DERAIL` has fired, `derailed_loops > 0`, or Ep 4 is completed.
pub fn is_ep4_rail_derailed(state: &StoryState) -> bool {
    state.is_trigger_fired(BIT_EP4_RAIL_DERAIL)
        || state.derailed_loops > 0
        || state.episodes_completed[EpisodeId::Ep4.index()]
}

/// Whether the Ep 4 `GlowingKidsTrophy` Shiny has been taken from the Observation Dome atrium.
/// Returns `true` once `T_EP4_TROPHY_GRAB` has fired or `GlowingKidsTrophy` is collected/deposited.
pub fn is_ep4_trophy_taken(state: &StoryState) -> bool {
    state.is_trigger_fired(BIT_EP4_TROPHY_GRAB)
        || state.shinies_collected[ShinyKind::GlowingKidsTrophy.index()]
        || state.shinies_deposited[ShinyKind::GlowingKidsTrophy.index()]
}

/// Whether the Observation Dome frosted shutters are locked down ahead of the climax breach.
/// Returns `true` once `T_PRECLIMAX_DOME_LOCK` has fired or phase is `PreClimaxReveal`/`Climax(_)`,
/// until `dome_console_shattered` becomes `true`.
pub fn is_preclimax_dome_locked(state: &StoryState) -> bool {
    (state.is_trigger_fired(BIT_PRECLIMAX_DOME_LOCK)
        || matches!(state.phase, StoryPhase::PreClimaxReveal | StoryPhase::Climax(_)))
        && !state.dome_console_shattered
}

/// Whether the Beat 3 overhead vent-dump grate has dumped onto `UpperGallery`.
pub fn is_climax_vent_dumped(state: &StoryState) -> bool {
    state.is_trigger_fired(BIT_CLIMAX_B3_VENT_DUMP)
        || matches!(state.phase, StoryPhase::Climax(beat) if beat >= ClimaxBeat::Beat3)
        || state.phase == StoryPhase::PostGameSandbox
}

/// Whether the Beat 4 founder's desk top drawer has slid open.
pub fn is_climax_drawer_open(state: &StoryState) -> bool {
    state.is_trigger_fired(BIT_CLIMAX_B4_DRAWER)
        || matches!(state.phase, StoryPhase::Climax(beat) if beat >= ClimaxBeat::Beat4)
        || state.phase == StoryPhase::PostGameSandbox
}

/// Whether the Beat 7 Observation Dome glass control console has shattered.
pub fn is_climax_console_shattered(state: &StoryState) -> bool {
    state.dome_console_shattered
        || state.is_trigger_fired(BIT_CLIMAX_B7_SHATTER)
        || state.phase == StoryPhase::PostGameSandbox
}

/// Whether the game has reached the joyful post-game sandbox state.
pub fn is_postgame_sandbox(state: &StoryState) -> bool {
    state.phase == StoryPhase::PostGameSandbox || state.is_trigger_fired(BIT_CLIMAX_B8_POSTGAME)
}

const fn ep1_secret_nod_bit(site: SecretSiteId) -> Option<u8> {
    match site {
        SecretSiteId::WhisperingCrystalCaverns => Some(0),
        SecretSiteId::TwinFallsGrotto => Some(1),
        SecretSiteId::AlpineTarnShrine => Some(2),
        SecretSiteId::BluffHollowSmugglerDen => Some(3),
        SecretSiteId::OrchardRootCellar => Some(4),
        _ => None,
    }
}

const fn ep2_secret_nod_bit(site: SecretSiteId) -> Option<u8> {
    match site {
        SecretSiteId::GlowshroomWarren => Some(0),
        SecretSiteId::CulDeSacBunkerHideout => Some(1),
        _ => None,
    }
}

const fn ep3_secret_nod_bit(site: SecretSiteId) -> Option<u8> {
    match site {
        SecretSiteId::FreightYardHiddenVault => Some(0),
        SecretSiteId::SeawallSmugglerArch => Some(1),
        _ => None,
    }
}

const fn ep4_secret_nod_bit(site: SecretSiteId) -> Option<u8> {
    match site {
        SecretSiteId::BasaltTideVault => Some(0),
        SecretSiteId::StarFortCatacombs => Some(1),
        SecretSiteId::StargazerSubVault => Some(2),
        _ => None,
    }
}

/// Zero-allocation trigger evaluator running inside the `60 Hz` fixed tick.
#[derive(Debug, Clone, Default)]
pub struct StoryTriggerEvaluator {
    elapsed_secs: f32,
    unlock_wave_elapsed_secs: f32,
}

impl StoryTriggerEvaluator {
    pub const fn new() -> Self {
        Self {
            elapsed_secs: 0.0,
            unlock_wave_elapsed_secs: 0.0,
        }
    }

    pub fn reset_timers(&mut self) {
        self.elapsed_secs = 0.0;
        self.unlock_wave_elapsed_secs = 0.0;
    }

    /// Normalized progress `[0.0, 1.0]` of the Beat 7 -> Beat 8 radial unlock wave.
    pub fn unlock_wave_progress(&self, state: &StoryState) -> f32 {
        if is_postgame_sandbox(state) {
            return 1.0;
        }
        if !is_climax_console_shattered(state) {
            return 0.0;
        }
        (self.unlock_wave_elapsed_secs / CLIMAX_UNLOCK_WAVE_SECS).clamp(0.0, 1.0)
    }

    /// Evaluate time, spatial-volume, and state-gate triggers with zero heap allocations.
    /// Returns `true` iff any trigger fired this tick.
    pub fn step_timers_and_spatial(
        &mut self,
        dt_secs: f32,
        ferret_pos: [f32; 3],
        automated_run: bool,
        state: &mut StoryState,
        events: &mut StoryEventQueue,
        pa: &mut PaQueueState,
    ) -> bool {
        if dt_secs.is_finite() && dt_secs > 0.0 && !automated_run {
            self.elapsed_secs += dt_secs;
        }
        let mut any_fired = false;
        for spec in &STORY_TRIGGERS {
            if !matches!(
                spec.kind,
                StoryTriggerKind::TimerElapsed
                    | StoryTriggerKind::SpatialVolume
                    | StoryTriggerKind::StateGate
            ) {
                continue;
            }
            // Post-game timer is driven explicitly by M7's 2.4s unlock wave.
            if spec.bit_index == BIT_CLIMAX_B8_POSTGAME {
                continue;
            }
            if state.is_trigger_fired(spec.bit_index) {
                continue;
            }
            if !spec
                .predicate
                .is_satisfied(self.elapsed_secs, ferret_pos, automated_run, state)
            {
                continue;
            }
            if fire_spec(spec, state, events, pa) {
                any_fired = true;
            }
        }
        if is_climax_console_shattered(state)
            && !is_postgame_sandbox(state)
            && dt_secs.is_finite()
            && dt_secs > 0.0
        {
            self.unlock_wave_elapsed_secs =
                (self.unlock_wave_elapsed_secs + dt_secs).min(CLIMAX_UNLOCK_WAVE_SECS);
            if self.unlock_wave_elapsed_secs >= CLIMAX_UNLOCK_WAVE_SECS
                && fire_spec(&STORY_TRIGGERS[BIT_CLIMAX_B8_POSTGAME as usize], state, events, pa)
            {
                any_fired = true;
            }
        }
        any_fired
    }

    /// Explicitly fire a canonical trigger ID once (used by debug harness and M1–M7 hooks).
    /// Returns `false` for unknown IDs or triggers already recorded in `fired_triggers`.
    pub fn try_fire_by_id(
        &mut self,
        trigger_id: &str,
        state: &mut StoryState,
        events: &mut StoryEventQueue,
        pa: &mut PaQueueState,
    ) -> bool {
        let Some(spec) = find_trigger_by_id(trigger_id) else {
            return false;
        };
        fire_spec(spec, state, events, pa)
    }

    /// Handle canonical `PropTetherResult::Hoarded` deliveries for the 4 story Shinies.
    pub fn on_hoard_delivery(
        &mut self,
        _lm: LandmarkId,
        item_label: &str,
        state: &mut StoryState,
        events: &mut StoryEventQueue,
        pa: &mut PaQueueState,
    ) -> bool {
        let Some(shiny) = ShinyKind::from_item_label(item_label) else {
            return false;
        };
        let bit = match shiny {
            ShinyKind::RustySoupLadle => BIT_EP1_DEN_1_4,
            ShinyKind::CrackedTeacup => BIT_EP2_DEN_2_4,
            ShinyKind::OldPhoto => BIT_EP3_DEN_3_4,
            ShinyKind::GlowingKidsTrophy => BIT_PRECLIMAX_DEN_4_4,
        };
        fire_spec(&STORY_TRIGGERS[bit as usize], state, events, pa)
    }

    /// Handle grabbing any of the four locked story Shiny props:
    /// `RustySoupLadle` (`T_EP1_LADLE_GRAB`), `CrackedTeacup` (`T_EP2_CLOCHE_POP`),
    /// `OldPhoto` (`T_EP3_PHOTO_GRAB`), and `GlowingKidsTrophy` (`T_EP4_TROPHY_GRAB`).
    pub fn on_item_grabbed(
        &mut self,
        shiny: ShinyKind,
        state: &mut StoryState,
        events: &mut StoryEventQueue,
        pa: &mut PaQueueState,
    ) -> bool {
        let bit = match shiny {
            ShinyKind::RustySoupLadle => BIT_EP1_LADLE_GRAB,
            ShinyKind::CrackedTeacup => BIT_EP2_CLOCHE_POP,
            ShinyKind::OldPhoto => BIT_EP3_PHOTO_GRAB,
            ShinyKind::GlowingKidsTrophy => BIT_EP4_TROPHY_GRAB,
        };
        fire_spec(&STORY_TRIGGERS[bit as usize], state, events, pa)
    }

    /// Handle popping the Ep 2 velvet cloche (`T_EP2_CLOCHE_POP`), collecting `CrackedTeacup`.
    pub fn on_cloche_popped(
        &mut self,
        state: &mut StoryState,
        events: &mut StoryEventQueue,
        pa: &mut PaQueueState,
    ) -> bool {
        fire_spec(&STORY_TRIGGERS[BIT_EP2_CLOCHE_POP as usize], state, events, pa)
    }

    /// Handle entering the Ep 3 City Art Museum east air vent (`T_EP3_VENT_ENTER`, PA `#9`).
    pub fn on_vent_entered(
        &mut self,
        state: &mut StoryState,
        events: &mut StoryEventQueue,
        pa: &mut PaQueueState,
    ) -> bool {
        fire_spec(&STORY_TRIGGERS[BIT_EP3_VENT_ENTER as usize], state, events, pa)
    }

    /// Handle swapping or knocking a gallery blank cube (`T_EP3_CUBE_SWAP`, PA `#10`).
    pub fn on_cube_swapped(
        &mut self,
        state: &mut StoryState,
        events: &mut StoryEventQueue,
        pa: &mut PaQueueState,
    ) -> bool {
        fire_spec(&STORY_TRIGGERS[BIT_EP3_CUBE_SWAP as usize], state, events, pa)
    }

    /// Handle the Museum Curator's laugh (`T_EP3_CURATOR_LAUGH`), completing Ep 3.
    /// Blocked until `T_EP3_PHOTO_GRAB` has fired.
    pub fn on_curator_laugh(
        &mut self,
        state: &mut StoryState,
        events: &mut StoryEventQueue,
        pa: &mut PaQueueState,
    ) -> bool {
        if !state.is_trigger_fired(BIT_EP3_PHOTO_GRAB) {
            return false;
        }
        fire_spec(&STORY_TRIGGERS[BIT_EP3_CURATOR_LAUGH as usize], state, events, pa)
    }

    /// Handle jamming the Ep 4 Metro Skybridge Plaza turnstile (`T_EP4_TURNSTILE_JAM`, PA `#12`).
    pub fn on_turnstile_jammed(
        &mut self,
        state: &mut StoryState,
        events: &mut StoryEventQueue,
        pa: &mut PaQueueState,
    ) -> bool {
        fire_spec(&STORY_TRIGGERS[BIT_EP4_TURNSTILE_JAM as usize], state, events, pa)
    }

    /// Handle derailing the Ep 4 Megalopolis Loop rail (`T_EP4_RAIL_DERAIL`, PA `#13` & `#14`).
    pub fn on_rail_derailed(
        &mut self,
        state: &mut StoryState,
        events: &mut StoryEventQueue,
        pa: &mut PaQueueState,
    ) -> bool {
        fire_spec(&STORY_TRIGGERS[BIT_EP4_RAIL_DERAIL as usize], state, events, pa)
    }

    /// Handle entering the Observation Dome SW intake vent (`T_CLIMAX_B1_VENT`, PA `#17`).
    pub fn on_climax_vent_entered(
        &mut self,
        state: &mut StoryState,
        events: &mut StoryEventQueue,
        pa: &mut PaQueueState,
    ) -> bool {
        if !is_preclimax_dome_locked(state)
            && !matches!(state.phase, StoryPhase::PreClimaxReveal | StoryPhase::Climax(_))
        {
            return false;
        }
        fire_spec(&STORY_TRIGGERS[BIT_CLIMAX_B1_VENT as usize], state, events, pa)
    }

    /// Handle entering the `UpperGallery` ring (`T_CLIMAX_B2_RING`).
    pub fn on_climax_ring_entered(
        &mut self,
        state: &mut StoryState,
        events: &mut StoryEventQueue,
        pa: &mut PaQueueState,
    ) -> bool {
        if !state.is_trigger_fired(BIT_CLIMAX_B1_VENT)
            && !matches!(state.phase, StoryPhase::Climax(_))
        {
            return false;
        }
        fire_spec(&STORY_TRIGGERS[BIT_CLIMAX_B2_RING as usize], state, events, pa)
    }

    /// Handle dumping the overhead vent-dump grate (`T_CLIMAX_B3_VENT_DUMP`).
    pub fn on_climax_vent_dumped(
        &mut self,
        state: &mut StoryState,
        events: &mut StoryEventQueue,
        pa: &mut PaQueueState,
    ) -> bool {
        fire_spec(&STORY_TRIGGERS[BIT_CLIMAX_B3_VENT_DUMP as usize], state, events, pa)
    }

    /// Handle bumping the Founder's glass desk drawer open (`T_CLIMAX_B4_DRAWER`).
    pub fn on_climax_drawer_bumped(
        &mut self,
        state: &mut StoryState,
        events: &mut StoryEventQueue,
        pa: &mut PaQueueState,
    ) -> bool {
        fire_spec(&STORY_TRIGGERS[BIT_CLIMAX_B4_DRAWER as usize], state, events, pa)
    }

    /// Handle launching off the makeshift skate ramp (`T_CLIMAX_B5_LAUNCH`, PA `#18`).
    pub fn on_climax_ramp_launched(
        &mut self,
        state: &mut StoryState,
        events: &mut StoryEventQueue,
        pa: &mut PaQueueState,
    ) -> bool {
        fire_spec(&STORY_TRIGGERS[BIT_CLIMAX_B5_LAUNCH as usize], state, events, pa)
    }

    /// Handle entering the Beat 6 bullet-time hang sphere (`T_CLIMAX_B6_HANG`).
    pub fn on_climax_hang_entered(
        &mut self,
        state: &mut StoryState,
        events: &mut StoryEventQueue,
        pa: &mut PaQueueState,
    ) -> bool {
        fire_spec(&STORY_TRIGGERS[BIT_CLIMAX_B6_HANG as usize], state, events, pa)
    }

    /// Handle shattering the Dome glass control console (`T_CLIMAX_B7_SHATTER`).
    /// Resets the Beat 7 -> Beat 8 radial unlock wave timer to `0.0`.
    pub fn on_climax_console_shattered(
        &mut self,
        state: &mut StoryState,
        events: &mut StoryEventQueue,
        pa: &mut PaQueueState,
    ) -> bool {
        if !fire_spec(&STORY_TRIGGERS[BIT_CLIMAX_B7_SHATTER as usize], state, events, pa) {
            return false;
        }
        self.unlock_wave_elapsed_secs = 0.0;
        true
    }

    /// Explicitly complete Beat 8 post-game transition (`T_CLIMAX_B8_POSTGAME`, PA `#19` & `#20`).
    /// Blocked until [`is_climax_console_shattered`] holds.
    pub fn on_climax_postgame_ready(
        &mut self,
        state: &mut StoryState,
        events: &mut StoryEventQueue,
        pa: &mut PaQueueState,
    ) -> bool {
        if !is_climax_console_shattered(state) {
            return false;
        }
        if !fire_spec(&STORY_TRIGGERS[BIT_CLIMAX_B8_POSTGAME as usize], state, events, pa) {
            return false;
        }
        self.unlock_wave_elapsed_secs = CLIMAX_UNLOCK_WAVE_SECS;
        true
    }

    /// Handle the stray dog reuniting with the Fire Lookout ranger (`T_EP1_DOG_REUNION`).
    /// Blocked until [`is_ep1_dog_gate_open`] holds.
    pub fn on_dog_reunion_reached(
        &mut self,
        state: &mut StoryState,
        events: &mut StoryEventQueue,
        pa: &mut PaQueueState,
    ) -> bool {
        if !is_ep1_dog_gate_open(state) {
            return false;
        }
        fire_spec(&STORY_TRIGGERS[BIT_EP1_DOG_REUNION as usize], state, events, pa)
    }

    /// Record an Ep 1, Ep 2, Ep 3, or Ep 4 secret relic pickup nod in `state.ep1_secret_nods`
    /// (`bits 0..5`), `state.ep2_secret_nods` (`bits 0..2`), `state.ep3_secret_nods`
    /// (`bits 0..2`), or `state.ep4_secret_nods` (`bits 0..3`).
    /// Emits [`StoryEvent::SecretRelicNod`] once per supported secret site with zero lore menus.
    pub fn on_secret_relic_collected(
        &mut self,
        site: SecretSiteId,
        state: &mut StoryState,
        events: &mut StoryEventQueue,
    ) -> bool {
        let (target, bit) = if let Some(bit) = ep1_secret_nod_bit(site) {
            (&mut state.ep1_secret_nods, bit)
        } else if let Some(bit) = ep2_secret_nod_bit(site) {
            (&mut state.ep2_secret_nods, bit)
        } else if let Some(bit) = ep3_secret_nod_bit(site) {
            (&mut state.ep3_secret_nods, bit)
        } else if let Some(bit) = ep4_secret_nod_bit(site) {
            (&mut state.ep4_secret_nods, bit)
        } else {
            return false;
        };
        let mask = 1_u8 << bit;
        if (*target & mask) != 0 {
            return false;
        }
        *target |= mask;
        events.push(StoryEvent::SecretRelicNod(site));
        true
    }

    /// Handle canonical passive and interactive `GagKind` completions.
    pub fn on_gag_completed(
        &mut self,
        lm: LandmarkId,
        kind: GagKind,
        state: &mut StoryState,
        events: &mut StoryEventQueue,
        pa: &mut PaQueueState,
    ) -> bool {
        let bit = match (lm, kind) {
            (LandmarkId::FireLookout, GagKind::FireAlarm | GagKind::Trampoline) => {
                BIT_EP1_FOGHORN_JAM
            }
            (
                LandmarkId::CountryFairground
                | LandmarkId::RedBarnWindmill
                | LandmarkId::AppleOrchardMarket,
                _,
            ) => BIT_EP1_RURAL_TIEIN,
            (LandmarkId::HeritageAmphitheater, GagKind::SonicAmp)
            | (LandmarkId::CulDeSacsPools | LandmarkId::SuburbanSkatePark, _) => {
                BIT_EP2_DECIBEL_POP
            }
            (LandmarkId::CityArtMuseum, _) => BIT_EP3_CUBE_SWAP,
            (LandmarkId::MetroSkybridgePlaza, GagKind::BellShockwave) => BIT_EP4_TURNSTILE_JAM,
            _ => return false,
        };
        fire_spec(&STORY_TRIGGERS[bit as usize], state, events, pa)
    }
}

fn dist_sq_3d(a: [f32; 3], b: [f32; 3]) -> f32 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = a[2] - b[2];
    dx * dx + dy * dy + dz * dz
}

fn queue_pa(line: PaLineId, events: &mut StoryEventQueue, pa: &mut PaQueueState) {
    if pa.enqueue(line) {
        events.push(StoryEvent::PaLineQueued(line));
    }
}

fn apply_den_deposit(
    shiny: ShinyKind,
    state: &mut StoryState,
    events: &mut StoryEventQueue,
) {
    if let Some(stage) = state.deposit_shiny(shiny) {
        events.push(StoryEvent::HoardDenStageAdvanced(stage));
        let beat = if stage >= 4 {
            CameraBeatKind::DenTreehouseReveal
        } else {
            CameraBeatKind::DenDepositFraming
        };
        events.push(StoryEvent::CameraBeatRequested(beat));
    }
}

fn apply_episode_madness(
    episode: EpisodeId,
    state: &mut StoryState,
    events: &mut StoryEventQueue,
) {
    if state.mark_episode_completed(episode) {
        events.push(StoryEvent::EpisodeCompleted(episode));
    }
    if state.shift_biome_mood(episode, BiomeMood::Madness) {
        events.push(StoryEvent::BiomeShifted {
            episode,
            mood: BiomeMood::Madness,
        });
        events.push(StoryEvent::CameraBeatRequested(
            CameraBeatKind::BiomeBloomPostcard,
        ));
    }
}

fn fire_spec(
    spec: &StoryTriggerSpec,
    state: &mut StoryState,
    events: &mut StoryEventQueue,
    pa: &mut PaQueueState,
) -> bool {
    if !state.mark_trigger_fired(spec.bit_index) {
        return false;
    }
    apply_trigger_effect(spec.bit_index, state, events, pa);
    true
}

fn apply_trigger_effect(
    bit_index: u8,
    state: &mut StoryState,
    events: &mut StoryEventQueue,
    pa: &mut PaQueueState,
) {
    match bit_index {
        BIT_ONB_ENTER => {
            queue_pa(PaLineId::Line1, events, pa);
            queue_pa(PaLineId::Line2, events, pa);
        }
        BIT_EP1_CLIPBOARD => queue_pa(PaLineId::Line3, events, pa),
        BIT_EP1_FOGHORN_JAM => queue_pa(PaLineId::Line4, events, pa),
        BIT_EP1_RURAL_TIEIN => {}
        BIT_EP1_DOG_REUNION => {
            apply_episode_madness(EpisodeId::Ep1, state, events);
            queue_pa(PaLineId::Line5, events, pa);
        }
        BIT_EP1_LADLE_GRAB => {
            if state.collect_shiny(ShinyKind::RustySoupLadle) {
                events.push(StoryEvent::ShinyCollected(ShinyKind::RustySoupLadle));
            }
        }
        BIT_EP1_DEN_1_4 => apply_den_deposit(ShinyKind::RustySoupLadle, state, events),
        BIT_EP2_CLOCHE_POP => {
            if state.collect_shiny(ShinyKind::CrackedTeacup) {
                events.push(StoryEvent::ShinyCollected(ShinyKind::CrackedTeacup));
            }
        }
        BIT_EP2_DECIBEL_POP => {
            apply_episode_madness(EpisodeId::Ep2, state, events);
            queue_pa(PaLineId::Line6, events, pa);
            queue_pa(PaLineId::Line7, events, pa);
            queue_pa(PaLineId::Line8, events, pa);
        }
        BIT_EP2_DEN_2_4 => apply_den_deposit(ShinyKind::CrackedTeacup, state, events),
        BIT_EP3_VENT_ENTER => queue_pa(PaLineId::Line9, events, pa),
        BIT_EP3_CUBE_SWAP => queue_pa(PaLineId::Line10, events, pa),
        BIT_EP3_PHOTO_GRAB => {
            if state.collect_shiny(ShinyKind::OldPhoto) {
                events.push(StoryEvent::ShinyCollected(ShinyKind::OldPhoto));
            }
        }
        BIT_EP3_CURATOR_LAUGH => {
            apply_episode_madness(EpisodeId::Ep3, state, events);
            queue_pa(PaLineId::Line11, events, pa);
        }
        BIT_EP3_DEN_3_4 => apply_den_deposit(ShinyKind::OldPhoto, state, events),
        BIT_EP4_TURNSTILE_JAM => queue_pa(PaLineId::Line12, events, pa),
        BIT_EP4_RAIL_DERAIL => {
            state.derailed_loops = state.derailed_loops.saturating_add(1);
            if state.shift_biome_mood(EpisodeId::Ep4, BiomeMood::Madness) {
                events.push(StoryEvent::BiomeShifted {
                    episode: EpisodeId::Ep4,
                    mood: BiomeMood::Madness,
                });
                events.push(StoryEvent::CameraBeatRequested(
                    CameraBeatKind::BiomeBloomPostcard,
                ));
            }
            queue_pa(PaLineId::Line13, events, pa);
            queue_pa(PaLineId::Line14, events, pa);
        }
        BIT_EP4_TROPHY_GRAB => {
            if state.collect_shiny(ShinyKind::GlowingKidsTrophy) {
                events.push(StoryEvent::ShinyCollected(ShinyKind::GlowingKidsTrophy));
            }
            if state.mark_episode_completed(EpisodeId::Ep4) {
                events.push(StoryEvent::EpisodeCompleted(EpisodeId::Ep4));
            }
        }
        BIT_PRECLIMAX_DEN_4_4 => apply_den_deposit(ShinyKind::GlowingKidsTrophy, state, events),
        BIT_PRECLIMAX_DOME_LOCK => {
            queue_pa(PaLineId::Line15, events, pa);
            queue_pa(PaLineId::Line16, events, pa);
        }
        BIT_CLIMAX_B1_VENT => {
            state.enter_climax_beat(ClimaxBeat::Beat1);
            events.push(StoryEvent::ClimaxBeatEntered(ClimaxBeat::Beat1));
            queue_pa(PaLineId::Line17, events, pa);
        }
        BIT_CLIMAX_B2_RING => {
            state.enter_climax_beat(ClimaxBeat::Beat2);
            events.push(StoryEvent::ClimaxBeatEntered(ClimaxBeat::Beat2));
        }
        BIT_CLIMAX_B3_VENT_DUMP => {
            state.enter_climax_beat(ClimaxBeat::Beat3);
            events.push(StoryEvent::ClimaxBeatEntered(ClimaxBeat::Beat3));
        }
        BIT_CLIMAX_B4_DRAWER => {
            state.enter_climax_beat(ClimaxBeat::Beat4);
            events.push(StoryEvent::ClimaxBeatEntered(ClimaxBeat::Beat4));
        }
        BIT_CLIMAX_B5_LAUNCH => {
            state.enter_climax_beat(ClimaxBeat::Beat5);
            events.push(StoryEvent::ClimaxBeatEntered(ClimaxBeat::Beat5));
            queue_pa(PaLineId::Line18, events, pa);
        }
        BIT_CLIMAX_B6_HANG => {
            state.enter_climax_beat(ClimaxBeat::Beat6);
            events.push(StoryEvent::ClimaxBeatEntered(ClimaxBeat::Beat6));
            events.push(StoryEvent::CameraBeatRequested(
                CameraBeatKind::ClimaxBulletTimeOrbit,
            ));
        }
        BIT_CLIMAX_B7_SHATTER => {
            state.enter_climax_beat(ClimaxBeat::Beat7);
            state.shatter_dome_console();
            events.push(StoryEvent::ClimaxBeatEntered(ClimaxBeat::Beat7));
            events.push(StoryEvent::DomeConsoleShattered);
        }
        BIT_CLIMAX_B8_POSTGAME => {
            state.enter_climax_beat(ClimaxBeat::Beat8);
            state.enter_post_game();
            events.push(StoryEvent::ClimaxBeatEntered(ClimaxBeat::Beat8));
            events.push(StoryEvent::PostGameStarted);
            queue_pa(PaLineId::Line19, events, pa);
            queue_pa(PaLineId::Line20, events, pa);
        }
        _ => {}
    }
}
