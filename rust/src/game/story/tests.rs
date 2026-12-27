//! Pure-Rust unit and integration tests for the M0 story core (`config`, `state`, `events`,
//! `pa_script`, `triggers`, and `persistence`).

use super::config::{
    ClueMarkVariant, FactionVariant, RelationshipVariant, StoryConfig, parse_story_config,
};
use super::events::{CameraBeatKind, STORY_EVENT_QUEUE_CAPACITY, StoryEvent, StoryEventQueue};
use super::pa_script::{
    PA_LINE_SPECS, PaLineId, PaPriority, PaQueueState, PaToneProfile, render_line_text,
};
use super::persistence::{deserialize_story_save, serialize_story_save};
use super::state::{
    BiomeMood, ClimaxBeat, EpisodeId, ShinyKind, StoryPhase, StoryStageJump, StoryState,
};
use super::triggers::{
    CLIMAX_UNLOCK_WAVE_SECS, CLIMAX_UNLOCK_WAVE_SPEED_MPS, STORY_TRIGGERS, StoryTriggerEvaluator,
    TRIGGER_COUNT, find_trigger_by_id, is_climax_console_shattered, is_climax_drawer_open,
    is_climax_vent_dumped, is_ep1_dog_gate_open, is_ep2_cloche_popped, is_ep2_skate_barricade_open,
    is_ep3_photo_taken, is_ep3_vault_open, is_ep4_rail_derailed, is_ep4_trophy_taken,
    is_ep4_turnstile_jammed, is_postgame_sandbox, is_preclimax_dome_locked,
};
use crate::world::LandmarkId;
use crate::world::builders::GagKind;
use crate::world::caves::SecretSiteId;

const LIVE_STORY_CONFIG_TEXT: &str = include_str!("../../../../godot/data/story_config.cfg");

#[test]
fn live_story_config_parses_to_canonical_defaults() {
    let cfg = parse_story_config(LIVE_STORY_CONFIG_TEXT).expect("live story_config.cfg must parse");
    assert_eq!(cfg, StoryConfig::default());
    assert_eq!(cfg.relationship, RelationshipVariant::OptionB);
    assert_eq!(cfg.relationship.id(), "OptionB");
    assert_eq!(cfg.faction, FactionVariant::TidyCorp);
    assert_eq!(cfg.faction.id(), "TidyCorp");
    assert_eq!(cfg.clue_mark, ClueMarkVariant::ChippedGoldStar);
    assert_eq!(cfg.clue_mark.id(), "ChippedGoldStar");
}

#[test]
fn story_config_accepts_every_enum_permutation() {
    for rel in RelationshipVariant::ALL {
        for fac in FactionVariant::ALL {
            for mark in ClueMarkVariant::ALL {
                let text = format!(
                    "[meta]\nversion = 1\n\n[decisions]\nrelationship = {}\nfaction = {}\nclue_mark = {}\n",
                    rel.id(),
                    fac.id(),
                    mark.id(),
                );
                let parsed = parse_story_config(&text).expect("valid permutation must parse");
                assert_eq!(parsed.relationship, rel);
                assert_eq!(parsed.faction, fac);
                assert_eq!(parsed.clue_mark, mark);
            }
        }
    }
}

#[test]
fn story_config_rejects_invalid_inputs_with_line_numbers() {
    let bad_section = "[meta]\nversion = 1\n[bogus]\nfoo = bar\n";
    assert!(parse_story_config(bad_section).unwrap_err().contains("line 3"));

    let bad_key = "[meta]\nversion = 1\n[decisions]\nextra = 1\nrelationship = OptionB\nfaction = TidyCorp\nclue_mark = ChippedGoldStar\n";
    assert!(parse_story_config(bad_key).unwrap_err().contains("line 4"));

    let bad_version = "[meta]\nversion = 2\n[decisions]\nrelationship = OptionB\nfaction = TidyCorp\nclue_mark = ChippedGoldStar\n";
    assert!(parse_story_config(bad_version).unwrap_err().contains("line 2"));

    let bad_enum = "[meta]\nversion = 1\n[decisions]\nrelationship = OptionZ\nfaction = TidyCorp\nclue_mark = ChippedGoldStar\n";
    assert!(parse_story_config(bad_enum).unwrap_err().contains("line 4"));

    let malformed = "[meta]\nversion = 1\nnot_a_kv_pair\n";
    assert!(parse_story_config(malformed).unwrap_err().contains("line 3"));

    let missing_key = "[meta]\nversion = 1\n[decisions]\nrelationship = OptionB\nfaction = TidyCorp\n";
    assert!(parse_story_config(missing_key).unwrap_err().contains("clue_mark"));
}

#[test]
fn free_order_deposits_and_climax_progression() {
    let mut state = StoryState::new_onboarding(false);
    assert_eq!(state.phase, StoryPhase::Onboarding);
    assert_eq!(state.hoard_den_stage, 0);

    // Ep 3 -> Ep 1 -> Ep 2 -> Ep 4 out of order
    assert_eq!(state.deposit_shiny(ShinyKind::OldPhoto), Some(1));
    assert_eq!(state.deposit_shiny(ShinyKind::OldPhoto), None);
    assert_eq!(state.phase, StoryPhase::EpisodePlay);
    assert_eq!(state.hoard_den_stage, 1);

    assert_eq!(state.deposit_shiny(ShinyKind::RustySoupLadle), Some(2));
    assert_eq!(state.deposit_shiny(ShinyKind::CrackedTeacup), Some(3));
    assert_eq!(state.phase, StoryPhase::EpisodePlay);
    assert_eq!(state.hoard_den_stage, 3);

    assert_eq!(state.deposit_shiny(ShinyKind::GlowingKidsTrophy), Some(4));
    assert_eq!(state.phase, StoryPhase::PreClimaxReveal);
    assert_eq!(state.hoard_den_stage, 4);

    for beat in ClimaxBeat::ALL {
        let next = state.advance_climax();
        assert_eq!(next, StoryPhase::Climax(beat));
        if beat == ClimaxBeat::Beat7 {
            assert!(state.dome_console_shattered);
        }
    }
    assert_eq!(state.advance_climax(), StoryPhase::PostGameSandbox);
    assert!(state.dome_console_shattered);
    assert_eq!(state.biome_moods, [BiomeMood::Celebration; 4]);
}

#[test]
fn stage_jump_parser_covers_all_canonical_ids() {
    let cases = [
        ("onboarding", StoryPhase::Onboarding, 0),
        ("ep1", StoryPhase::EpisodePlay, 0),
        ("ep2", StoryPhase::EpisodePlay, 1),
        ("ep3", StoryPhase::EpisodePlay, 2),
        ("ep4", StoryPhase::EpisodePlay, 3),
        ("preclimax", StoryPhase::PreClimaxReveal, 4),
        ("climax1", StoryPhase::Climax(ClimaxBeat::Beat1), 4),
        ("climax6", StoryPhase::Climax(ClimaxBeat::Beat6), 4),
        ("climax7", StoryPhase::Climax(ClimaxBeat::Beat7), 4),
        ("climax8", StoryPhase::Climax(ClimaxBeat::Beat8), 4),
        ("postgame", StoryPhase::PostGameSandbox, 4),
    ];
    for (raw, expected_phase, expected_stage) in cases {
        let jump = StoryStageJump::parse_stage_id(raw).expect("stage id must parse");
        let mut st = StoryState::new_onboarding(true);
        st.apply_stage_jump(jump);
        assert_eq!(st.phase, expected_phase);
        assert_eq!(st.hoard_den_stage, expected_stage);
        assert!(st.skip_cinematics);
    }
    assert_eq!(StoryStageJump::parse_stage_id("unknown_stage"), None);
}

#[test]
fn triggers_have_28_unique_bits_and_deduplicate_idempotently() {
    assert_eq!(STORY_TRIGGERS.len(), TRIGGER_COUNT);
    assert_eq!(TRIGGER_COUNT, 28);
    let mut seen = 0_u128;
    for spec in &STORY_TRIGGERS {
        assert!(spec.bit_index < 128);
        let mask = 1_u128 << spec.bit_index;
        assert_eq!(seen & mask, 0, "duplicate trigger bit index {}", spec.bit_index);
        seen |= mask;
        assert!(find_trigger_by_id(spec.id).is_some());
    }

    let mut state = StoryState::new_onboarding(false);
    let mut events = StoryEventQueue::new();
    let mut pa = PaQueueState::new();
    let mut eval = StoryTriggerEvaluator::new();

    // Automated run suppresses onboarding timer auto-fire.
    assert!(!eval.step_timers_and_spatial(1.0, [0.0, 0.0, 0.0], true, &mut state, &mut events, &mut pa));
    assert_eq!(state.fired_trigger_count(), 0);

    // Non-automated run fires T_ONB_ENTER once after 0.25s.
    assert!(eval.step_timers_and_spatial(0.3, [0.0, 0.0, 0.0], false, &mut state, &mut events, &mut pa));
    assert!(!eval.step_timers_and_spatial(1.0, [0.0, 0.0, 0.0], false, &mut state, &mut events, &mut pa));
    assert_eq!(pa.active_line_id(), Some(PaLineId::Line1));
    assert_eq!(pa.queued_count(), 1);

    // Free-order hoard deposits via on_hoard_delivery & dedup.
    assert!(eval.on_hoard_delivery(LandmarkId::FireLookout, "Old Photo", &mut state, &mut events, &mut pa));
    assert!(!eval.on_hoard_delivery(LandmarkId::FireLookout, "Old Photo", &mut state, &mut events, &mut pa));
    assert_eq!(state.hoard_den_stage, 1);

    // Gag completion hook.
    assert!(eval.on_gag_completed(LandmarkId::FireLookout, GagKind::FireAlarm, &mut state, &mut events, &mut pa));
    assert!(!eval.on_gag_completed(LandmarkId::FireLookout, GagKind::FireAlarm, &mut state, &mut events, &mut pa));

    // Remaining deposits reach 4/4 -> PreClimaxReveal + DenTreehouseReveal.
    assert!(eval.try_fire_by_id("T_EP1_DEN_1_4", &mut state, &mut events, &mut pa));
    assert!(eval.try_fire_by_id("T_EP2_DEN_2_4", &mut state, &mut events, &mut pa));
    assert!(eval.try_fire_by_id("T_PRECLIMAX_DEN_4_4", &mut state, &mut events, &mut pa));
    assert_eq!(state.hoard_den_stage, 4);
    assert_eq!(state.phase, StoryPhase::PreClimaxReveal);
    assert!(
        events
            .drain_events()
            .any(|ev| ev == StoryEvent::CameraBeatRequested(CameraBeatKind::DenTreehouseReveal))
    );

    // StateGate trigger T_PRECLIMAX_DOME_LOCK auto-fires once 4/4 is deposited.
    assert!(eval.step_timers_and_spatial(0.016, [0.0, 0.0, 0.0], true, &mut state, &mut events, &mut pa));
    assert!(state.is_trigger_fired(find_trigger_by_id("T_PRECLIMAX_DOME_LOCK").unwrap().bit_index));

    // Climax shatter & post-game trigger.
    assert!(eval.try_fire_by_id("T_CLIMAX_B7_SHATTER", &mut state, &mut events, &mut pa));
    assert!(state.dome_console_shattered);
    assert!(eval.try_fire_by_id("T_CLIMAX_B8_POSTGAME", &mut state, &mut events, &mut pa));
    assert_eq!(state.phase, StoryPhase::PostGameSandbox);
    assert_eq!(state.biome_moods, [BiomeMood::Celebration; 4]);
}

#[test]
fn event_queue_is_preallocated_and_bounded() {
    let mut q = StoryEventQueue::new();
    assert_eq!(q.capacity(), STORY_EVENT_QUEUE_CAPACITY);
    for _ in 0..(STORY_EVENT_QUEUE_CAPACITY + 10) {
        q.push(StoryEvent::DomeConsoleShattered);
    }
    assert_eq!(q.len(), STORY_EVENT_QUEUE_CAPACITY);
    assert_eq!(q.capacity(), STORY_EVENT_QUEUE_CAPACITY);
    assert_eq!(q.total_emitted(), (STORY_EVENT_QUEUE_CAPACITY + 10) as u64);
    assert_eq!(q.drain_events().count(), STORY_EVENT_QUEUE_CAPACITY);
    assert!(q.is_empty());
}

#[test]
fn pa_script_covers_all_20_lines_variants_prosody_and_priority_queue() {
    assert_eq!(PA_LINE_SPECS.len(), PaLineId::COUNT);
    assert_eq!(PaLineId::COUNT, 20);

    // Exact verbatim line #2 across every creative decision permutation.
    for fac in FactionVariant::ALL {
        for rel in RelationshipVariant::ALL {
            assert_eq!(
                render_line_text(PaLineId::Line2, fac, rel),
                "Puddle splashing is paused until further notice."
            );
        }
    }

    // Faction swaps.
    assert_ne!(
        render_line_text(PaLineId::Line1, FactionVariant::TidyCorp, RelationshipVariant::OptionB),
        render_line_text(PaLineId::Line1, FactionVariant::MinistryOfStillness, RelationshipVariant::OptionB),
    );
    assert_ne!(
        render_line_text(PaLineId::Line15, FactionVariant::TidyCorp, RelationshipVariant::OptionB),
        render_line_text(PaLineId::Line15, FactionVariant::MinistryOfStillness, RelationshipVariant::OptionB),
    );

    // Relationship swaps on #16-#18.
    for line in [PaLineId::Line16, PaLineId::Line17, PaLineId::Line18] {
        assert_ne!(
            render_line_text(line, FactionVariant::TidyCorp, RelationshipVariant::OptionB),
            render_line_text(line, FactionVariant::TidyCorp, RelationshipVariant::OptionA),
        );
    }

    // Ep 4 trailing-off prosody flags on #13 and #14.
    for line in [PaLineId::Line13, PaLineId::Line14] {
        let spec = line.spec();
        assert!(spec.pause_at_ms.is_some());
        assert!(spec.fade_tail_db < 0.0);
    }
    assert_eq!(PaLineId::Line14.spec().tone_profile, PaToneProfile::Whispering);
    assert_eq!(PaLineId::Line19.spec().tone_profile, PaToneProfile::Celebratory);
    assert_eq!(PaLineId::Line17.spec().priority, PaPriority::Climax);

    // Priority preemption & cooldown dedup.
    let mut queue = PaQueueState::new();
    assert!(queue.enqueue(PaLineId::Line1));
    assert!(!queue.enqueue(PaLineId::Line1)); // dedup active
    assert_eq!(queue.active_line_id(), Some(PaLineId::Line1));
    assert!(queue.enqueue(PaLineId::Line17)); // Climax preempts Ambient
    assert_eq!(queue.active_line_id(), Some(PaLineId::Line17));
    assert_eq!(queue.queued_count(), 1);
    assert_eq!(queue.total_queued(), 2);

    // Advance past Line17 duration -> Line1 resumes.
    queue.tick(PaLineId::Line17.spec().duration_secs + 0.1);
    assert_eq!(queue.active_line_id(), Some(PaLineId::Line1));
    assert_eq!(queue.queued_count(), 0);
}

#[test]
fn story_save_round_trips_and_recovers_from_corrupt_lines() {
    let mut original = StoryState::new_onboarding(true);
    original.episodes_completed[EpisodeId::Ep2.index()] = true;
    original.biome_moods[EpisodeId::Ep2.index()] = BiomeMood::Madness;
    original.deposit_shiny(ShinyKind::CrackedTeacup);
    original.deposit_shiny(ShinyKind::OldPhoto);
    original.mark_trigger_fired(7);
    original.mark_trigger_fired(27);
    original.derailed_loops = 2;

    let text = serialize_story_save(&original);
    let (loaded, warnings) = deserialize_story_save(&text).expect("valid story save");
    assert!(warnings.is_empty(), "unexpected warnings: {warnings:?}");
    assert_eq!(loaded, original);

    assert!(deserialize_story_save("").is_err());
    assert!(deserialize_story_save("[state]\nphase = EpisodePlay\n").is_err());

    let corrupt = "\
[meta]
version = 99
[unknown_sec]
skip = me
[state]
phase = EpisodePlay
hoard_den_stage = 4
not_valid_line
fired_triggers = not_hex
skip_cinematics = true
[shinies]
ep1_deposited = true
";
    let (repaired, corrupt_warnings) = deserialize_story_save(corrupt).expect("partial story load");
    assert!(!corrupt_warnings.is_empty());
    assert_eq!(repaired.phase, StoryPhase::EpisodePlay);
    assert!(repaired.skip_cinematics);
    assert!(repaired.shinies_deposited[0]);
    // Reconciled from corrupt hoard_den_stage=4 down to distinct deposited count=1.
    assert_eq!(repaired.hoard_den_stage, 1);
    assert!(
        corrupt_warnings
            .iter()
            .any(|w| w.contains("reconciled hoard_den_stage from 4 to 1"))
    );
}

#[test]
fn ep1_vertical_slice_full_trigger_chain() {
    let mut state = StoryState::new_onboarding(false);
    let mut events = StoryEventQueue::new();
    let mut pa = PaQueueState::new();
    let mut eval = StoryTriggerEvaluator::new();

    assert!(!is_ep1_dog_gate_open(&state));
    assert_eq!(state.ep1_secret_nods_count(), 0);

    // 1. Ranger clipboard knock -> Line3.
    assert!(eval.try_fire_by_id("T_EP1_CLIPBOARD", &mut state, &mut events, &mut pa));
    assert!(!eval.try_fire_by_id("T_EP1_CLIPBOARD", &mut state, &mut events, &mut pa));
    let evs: Vec<_> = events.drain_events().collect();
    assert_eq!(evs, vec![StoryEvent::PaLineQueued(PaLineId::Line3)]);

    // 2. Foghorn jam -> opens dog gate + Line4.
    assert!(eval.on_gag_completed(
        LandmarkId::FireLookout,
        GagKind::FireAlarm,
        &mut state,
        &mut events,
        &mut pa
    ));
    assert!(!eval.on_gag_completed(
        LandmarkId::FireLookout,
        GagKind::FireAlarm,
        &mut state,
        &mut events,
        &mut pa
    ));
    assert!(is_ep1_dog_gate_open(&state));
    let evs: Vec<_> = events.drain_events().collect();
    assert_eq!(evs, vec![StoryEvent::PaLineQueued(PaLineId::Line4)]);

    // 3. Dog reunion -> Ep1 complete, Madness shift, BiomeBloomPostcard, Line5.
    assert!(eval.on_dog_reunion_reached(&mut state, &mut events, &mut pa));
    assert!(!eval.on_dog_reunion_reached(&mut state, &mut events, &mut pa));
    assert!(state.episodes_completed[EpisodeId::Ep1.index()]);
    assert_eq!(state.biome_moods[EpisodeId::Ep1.index()], BiomeMood::Madness);
    let evs: Vec<_> = events.drain_events().collect();
    assert_eq!(
        evs,
        vec![
            StoryEvent::EpisodeCompleted(EpisodeId::Ep1),
            StoryEvent::BiomeShifted {
                episode: EpisodeId::Ep1,
                mood: BiomeMood::Madness,
            },
            StoryEvent::CameraBeatRequested(CameraBeatKind::BiomeBloomPostcard),
            StoryEvent::PaLineQueued(PaLineId::Line5),
        ]
    );

    // 4. Grab Rusty Soup Ladle -> ShinyCollected(RustySoupLadle).
    assert!(eval.on_item_grabbed(ShinyKind::RustySoupLadle, &mut state, &mut events, &mut pa));
    assert!(!eval.on_item_grabbed(ShinyKind::RustySoupLadle, &mut state, &mut events, &mut pa));
    assert!(state.shinies_collected[ShinyKind::RustySoupLadle.index()]);
    let evs: Vec<_> = events.drain_events().collect();
    assert_eq!(evs, vec![StoryEvent::ShinyCollected(ShinyKind::RustySoupLadle)]);

    // 5. Deliver Rusty Soup Ladle via StoryRustyLadle label -> stage 1 + DenDepositFraming.
    assert!(eval.on_hoard_delivery(
        LandmarkId::FireLookout,
        "StoryRustyLadle",
        &mut state,
        &mut events,
        &mut pa
    ));
    assert!(!eval.on_hoard_delivery(
        LandmarkId::FireLookout,
        "Rusty Soup Ladle",
        &mut state,
        &mut events,
        &mut pa
    ));
    assert!(state.shinies_deposited[ShinyKind::RustySoupLadle.index()]);
    assert_eq!(state.hoard_den_stage, 1);
    let evs: Vec<_> = events.drain_events().collect();
    assert_eq!(
        evs,
        vec![
            StoryEvent::HoardDenStageAdvanced(1),
            StoryEvent::CameraBeatRequested(CameraBeatKind::DenDepositFraming),
        ]
    );

    // Free-order stage counting when Ep 3 photo was deposited before Ep 1 ladle.
    let mut free_state = StoryState::new_onboarding(false);
    let mut free_events = StoryEventQueue::new();
    let mut free_pa = PaQueueState::new();
    let mut free_eval = StoryTriggerEvaluator::new();
    assert!(free_eval.on_hoard_delivery(
        LandmarkId::FireLookout,
        "Old Photo",
        &mut free_state,
        &mut free_events,
        &mut free_pa
    ));
    free_events.clear();
    assert!(free_eval.on_hoard_delivery(
        LandmarkId::FireLookout,
        "Rusty Soup Ladle",
        &mut free_state,
        &mut free_events,
        &mut free_pa
    ));
    assert_eq!(free_state.hoard_den_stage, 2);
    let evs: Vec<_> = free_events.drain_events().collect();
    assert_eq!(
        evs,
        vec![
            StoryEvent::HoardDenStageAdvanced(2),
            StoryEvent::CameraBeatRequested(CameraBeatKind::DenDepositFraming),
        ]
    );
}

#[test]
fn ep1_foghorn_gate_blocks_reunion_until_jammed() {
    let mut state = StoryState::new_onboarding(false);
    let mut events = StoryEventQueue::new();
    let mut pa = PaQueueState::new();
    let mut eval = StoryTriggerEvaluator::new();

    assert!(!is_ep1_dog_gate_open(&state));
    assert!(!eval.on_dog_reunion_reached(&mut state, &mut events, &mut pa));
    assert!(!eval.step_timers_and_spatial(
        0.016,
        [-1290.0, 12.0, -560.0],
        true,
        &mut state,
        &mut events,
        &mut pa
    ));
    assert!(!state.episodes_completed[EpisodeId::Ep1.index()]);
    assert!(events.is_empty());

    // Trampoline gag at FireLookout also jams the foghorn and opens the dog gate.
    assert!(eval.on_gag_completed(
        LandmarkId::FireLookout,
        GagKind::Trampoline,
        &mut state,
        &mut events,
        &mut pa
    ));
    assert!(is_ep1_dog_gate_open(&state));
    assert!(eval.on_dog_reunion_reached(&mut state, &mut events, &mut pa));
    assert!(state.episodes_completed[EpisodeId::Ep1.index()]);
    assert_eq!(state.biome_moods[EpisodeId::Ep1.index()], BiomeMood::Madness);

    // Gate also reads open when Ep 1 is already completed via stage jump.
    let mut jumped = StoryState::new_onboarding(false);
    jumped.apply_stage_jump(StoryStageJump::Ep2);
    assert!(is_ep1_dog_gate_open(&jumped));
}

#[test]
fn ep1_rural_tiein_and_secret_relic_nods() {
    let rural_landmarks = [
        LandmarkId::RedBarnWindmill,
        LandmarkId::AppleOrchardMarket,
        LandmarkId::CountryFairground,
    ];
    for (idx, lm) in rural_landmarks.iter().copied().enumerate() {
        let mut state = StoryState::new_onboarding(false);
        let mut events = StoryEventQueue::new();
        let mut pa = PaQueueState::new();
        let mut eval = StoryTriggerEvaluator::new();
        assert!(eval.on_gag_completed(lm, GagKind::BellShockwave, &mut state, &mut events, &mut pa));
        let other = rural_landmarks[(idx + 1) % rural_landmarks.len()];
        assert!(!eval.on_gag_completed(other, GagKind::Trampoline, &mut state, &mut events, &mut pa));
        assert!(state.is_trigger_fired(find_trigger_by_id("T_EP1_RURAL_TIEIN").unwrap().bit_index));
    }

    let mut state = StoryState::new_onboarding(false);
    let mut events = StoryEventQueue::new();
    let mut eval = StoryTriggerEvaluator::new();

    let ep1_secrets = [
        SecretSiteId::WhisperingCrystalCaverns,
        SecretSiteId::TwinFallsGrotto,
        SecretSiteId::AlpineTarnShrine,
        SecretSiteId::BluffHollowSmugglerDen,
        SecretSiteId::OrchardRootCellar,
    ];
    for (idx, site) in ep1_secrets.iter().copied().enumerate() {
        assert!(eval.on_secret_relic_collected(site, &mut state, &mut events));
        assert!(!eval.on_secret_relic_collected(site, &mut state, &mut events));
        assert_eq!(state.ep1_secret_nods_count(), (idx + 1) as u8);
    }
    assert_eq!(state.ep1_secret_nods, 0x1F);
    let evs: Vec<_> = events.drain_events().collect();
    assert_eq!(
        evs,
        ep1_secrets
            .iter()
            .copied()
            .map(StoryEvent::SecretRelicNod)
            .collect::<Vec<_>>()
    );

    let ep4_secrets = [
        SecretSiteId::BasaltTideVault,
        SecretSiteId::StarFortCatacombs,
        SecretSiteId::StargazerSubVault,
    ];
    for site in ep4_secrets {
        assert!(eval.on_secret_relic_collected(site, &mut state, &mut events));
    }
    assert_eq!(state.ep1_secret_nods, 0x1F);
    assert_eq!(state.ep2_secret_nods, 0);
    assert_eq!(state.ep3_secret_nods, 0);
    assert_eq!(state.ep4_secret_nods, 0b111);
    events.clear();
}

#[test]
fn ep2_full_trigger_chain_and_barricade() {
    let mut state = StoryState::new_onboarding(false);
    let mut events = StoryEventQueue::new();
    let mut pa = PaQueueState::new();
    let mut eval = StoryTriggerEvaluator::new();

    assert!(!is_ep2_cloche_popped(&state));
    assert!(!is_ep2_skate_barricade_open(&state));
    assert_eq!(state.ep2_secret_nods_count(), 0);

    // 1. Pop velvet cloche -> collects CrackedTeacup; dedups against item grab.
    assert!(eval.on_cloche_popped(&mut state, &mut events, &mut pa));
    assert!(!eval.on_cloche_popped(&mut state, &mut events, &mut pa));
    assert!(!eval.on_item_grabbed(ShinyKind::CrackedTeacup, &mut state, &mut events, &mut pa));
    assert!(is_ep2_cloche_popped(&state));
    assert!(state.shinies_collected[ShinyKind::CrackedTeacup.index()]);
    let evs: Vec<_> = events.drain_events().collect();
    assert_eq!(evs, vec![StoryEvent::ShinyCollected(ShinyKind::CrackedTeacup)]);

    // Grabbing CrackedTeacup directly on a fresh state also fires T_EP2_CLOCHE_POP.
    let mut grab_state = StoryState::new_onboarding(false);
    let mut grab_events = StoryEventQueue::new();
    let mut grab_pa = PaQueueState::new();
    let mut grab_eval = StoryTriggerEvaluator::new();
    assert!(grab_eval.on_item_grabbed(
        ShinyKind::CrackedTeacup,
        &mut grab_state,
        &mut grab_events,
        &mut grab_pa
    ));
    assert!(is_ep2_cloche_popped(&grab_state));
    assert!(grab_state.is_trigger_fired(find_trigger_by_id("T_EP2_CLOCHE_POP").unwrap().bit_index));

    // 2. Decibel redline hooks across all three Ep 2 gag landmarks.
    let decibel_hooks = [
        (LandmarkId::HeritageAmphitheater, GagKind::SonicAmp),
        (LandmarkId::CulDeSacsPools, GagKind::BellShockwave),
        (LandmarkId::SuburbanSkatePark, GagKind::Trampoline),
    ];
    for (lm, kind) in decibel_hooks {
        let mut s = StoryState::new_onboarding(false);
        let mut e = StoryEventQueue::new();
        let mut p = PaQueueState::new();
        let mut ev = StoryTriggerEvaluator::new();
        assert!(ev.on_gag_completed(lm, kind, &mut s, &mut e, &mut p));
        assert!(!ev.on_gag_completed(lm, kind, &mut s, &mut e, &mut p));
        assert!(is_ep2_skate_barricade_open(&s));
        assert!(s.episodes_completed[EpisodeId::Ep2.index()]);
        assert_eq!(s.biome_moods[EpisodeId::Ep2.index()], BiomeMood::Madness);
        // ResolutionCrack priority puts PA #8 (Curb C chalk dragon) active ahead of #6/#7.
        assert_eq!(p.active_line_id(), Some(PaLineId::Line8));
        assert_eq!(p.queued_count(), 2);
        let drained: Vec<_> = e.drain_events().collect();
        assert_eq!(
            drained,
            vec![
                StoryEvent::EpisodeCompleted(EpisodeId::Ep2),
                StoryEvent::BiomeShifted {
                    episode: EpisodeId::Ep2,
                    mood: BiomeMood::Madness,
                },
                StoryEvent::CameraBeatRequested(CameraBeatKind::BiomeBloomPostcard),
                StoryEvent::PaLineQueued(PaLineId::Line6),
                StoryEvent::PaLineQueued(PaLineId::Line7),
                StoryEvent::PaLineQueued(PaLineId::Line8),
            ]
        );
    }
    // Non-SonicAmp gag at HeritageAmphitheater does not fire T_EP2_DECIBEL_POP.
    assert!(!eval.on_gag_completed(
        LandmarkId::HeritageAmphitheater,
        GagKind::Trampoline,
        &mut state,
        &mut events,
        &mut pa
    ));
    assert!(!is_ep2_skate_barricade_open(&state));

    // Fire via try_fire_by_id as well (Ep 1 already deposited -> Ep 2 advances den 1 -> 2).
    assert!(eval.try_fire_by_id("T_EP2_DECIBEL_POP", &mut state, &mut events, &mut pa));
    assert!(is_ep2_skate_barricade_open(&state));
    events.clear();
    assert!(eval.try_fire_by_id("T_EP1_DEN_1_4", &mut state, &mut events, &mut pa));
    events.clear();
    assert!(eval.on_hoard_delivery(
        LandmarkId::CulDeSacsPools,
        "StoryCrackedTeacup",
        &mut state,
        &mut events,
        &mut pa
    ));
    assert!(!eval.on_hoard_delivery(
        LandmarkId::CulDeSacsPools,
        "Cracked Teacup",
        &mut state,
        &mut events,
        &mut pa
    ));
    assert_eq!(state.hoard_den_stage, 2);
    let evs: Vec<_> = events.drain_events().collect();
    assert_eq!(
        evs,
        vec![
            StoryEvent::HoardDenStageAdvanced(2),
            StoryEvent::CameraBeatRequested(CameraBeatKind::DenDepositFraming),
        ]
    );

    // Helpers also report open/popped after stage jump past Ep 2.
    let mut jumped = StoryState::new_onboarding(false);
    jumped.apply_stage_jump(StoryStageJump::Ep3);
    assert!(is_ep2_skate_barricade_open(&jumped));
    assert!(is_ep2_cloche_popped(&jumped));
}

#[test]
fn ep2_free_order_before_ep1_increments_den_stage_cleanly() {
    let mut state = StoryState::new_onboarding(false);
    let mut events = StoryEventQueue::new();
    let mut pa = PaQueueState::new();
    let mut eval = StoryTriggerEvaluator::new();

    assert_eq!(state.phase, StoryPhase::Onboarding);
    assert_eq!(state.hoard_den_stage, 0);
    assert!(!state.episodes_completed[EpisodeId::Ep1.index()]);
    assert!(!state.shinies_deposited[ShinyKind::RustySoupLadle.index()]);

    // Deposit Ep 2 Cracked Teacup before Ep 1 -> stage 0 -> 1.
    assert!(eval.on_hoard_delivery(
        LandmarkId::CulDeSacsPools,
        "Cracked Teacup",
        &mut state,
        &mut events,
        &mut pa
    ));
    assert!(!eval.on_hoard_delivery(
        LandmarkId::CulDeSacsPools,
        "StoryCrackedTeacup",
        &mut state,
        &mut events,
        &mut pa
    ));
    assert_eq!(state.phase, StoryPhase::EpisodePlay);
    assert_eq!(state.hoard_den_stage, 1);
    assert!(state.shinies_deposited[ShinyKind::CrackedTeacup.index()]);
    assert!(is_ep2_cloche_popped(&state));
    let evs: Vec<_> = events.drain_events().collect();
    assert_eq!(
        evs,
        vec![
            StoryEvent::HoardDenStageAdvanced(1),
            StoryEvent::CameraBeatRequested(CameraBeatKind::DenDepositFraming),
        ]
    );

    // Deposit Ep 1 Rusty Soup Ladle afterward -> stage 1 -> 2.
    assert!(eval.on_hoard_delivery(
        LandmarkId::FireLookout,
        "StoryRustyLadle",
        &mut state,
        &mut events,
        &mut pa
    ));
    assert_eq!(state.hoard_den_stage, 2);
    let evs: Vec<_> = events.drain_events().collect();
    assert_eq!(
        evs,
        vec![
            StoryEvent::HoardDenStageAdvanced(2),
            StoryEvent::CameraBeatRequested(CameraBeatKind::DenDepositFraming),
        ]
    );
}

#[test]
fn ep2_secret_relic_nods_dedup() {
    let mut state = StoryState::new_onboarding(false);
    let mut events = StoryEventQueue::new();
    let mut eval = StoryTriggerEvaluator::new();

    assert_eq!(state.ep2_secret_nods, 0);
    assert_eq!(state.ep2_secret_nods_count(), 0);

    let ep2_secrets = [
        SecretSiteId::GlowshroomWarren,
        SecretSiteId::CulDeSacBunkerHideout,
    ];
    for (idx, site) in ep2_secrets.iter().copied().enumerate() {
        assert!(eval.on_secret_relic_collected(site, &mut state, &mut events));
        assert!(!eval.on_secret_relic_collected(site, &mut state, &mut events));
        assert_eq!(state.ep2_secret_nods_count(), (idx + 1) as u8);
    }
    assert_eq!(state.ep2_secret_nods, 0x03);
    assert_eq!(state.ep1_secret_nods, 0);
    let evs: Vec<_> = events.drain_events().collect();
    assert_eq!(
        evs,
        vec![
            StoryEvent::SecretRelicNod(SecretSiteId::GlowshroomWarren),
            StoryEvent::SecretRelicNod(SecretSiteId::CulDeSacBunkerHideout),
        ]
    );

    let ep4_secrets = [
        SecretSiteId::BasaltTideVault,
        SecretSiteId::StarFortCatacombs,
        SecretSiteId::StargazerSubVault,
    ];
    for site in ep4_secrets {
        assert!(eval.on_secret_relic_collected(site, &mut state, &mut events));
    }
    assert_eq!(state.ep2_secret_nods, 0x03);
    assert_eq!(state.ep3_secret_nods, 0);
    assert_eq!(state.ep4_secret_nods, 0b111);
    events.clear();
}

#[test]
fn ep3_full_trigger_chain_and_vault() {
    let mut state = StoryState::new_onboarding(false);
    let mut events = StoryEventQueue::new();
    let mut pa = PaQueueState::new();
    let mut eval = StoryTriggerEvaluator::new();

    assert!(!is_ep3_vault_open(&state));
    assert!(!is_ep3_photo_taken(&state));
    assert_eq!(state.ep3_secret_nods_count(), 0);

    // 1. Enter east museum air vent -> PA #9, vault remains closed.
    assert!(eval.on_vent_entered(&mut state, &mut events, &mut pa));
    assert!(!eval.on_vent_entered(&mut state, &mut events, &mut pa));
    assert!(!is_ep3_vault_open(&state));
    assert!(!is_ep3_photo_taken(&state));
    assert_eq!(pa.active_line_id(), Some(PaLineId::Line9));
    let evs: Vec<_> = events.drain_events().collect();
    assert_eq!(evs, vec![StoryEvent::PaLineQueued(PaLineId::Line9)]);

    // 2. Swap/knock a blank cube -> PA #10, opens vault grate, photo still not taken.
    assert!(eval.on_cube_swapped(&mut state, &mut events, &mut pa));
    assert!(!eval.on_cube_swapped(&mut state, &mut events, &mut pa));
    assert!(is_ep3_vault_open(&state));
    assert!(!is_ep3_photo_taken(&state));
    let evs: Vec<_> = events.drain_events().collect();
    assert_eq!(evs, vec![StoryEvent::PaLineQueued(PaLineId::Line10)]);

    // CityArtMuseum gag completion also triggers T_EP3_CUBE_SWAP on a fresh state.
    let mut gag_state = StoryState::new_onboarding(false);
    let mut gag_events = StoryEventQueue::new();
    let mut gag_pa = PaQueueState::new();
    let mut gag_eval = StoryTriggerEvaluator::new();
    assert!(gag_eval.on_gag_completed(
        LandmarkId::CityArtMuseum,
        GagKind::BellShockwave,
        &mut gag_state,
        &mut gag_events,
        &mut gag_pa
    ));
    assert!(!gag_eval.on_gag_completed(
        LandmarkId::CityArtMuseum,
        GagKind::Trampoline,
        &mut gag_state,
        &mut gag_events,
        &mut gag_pa
    ));
    assert!(is_ep3_vault_open(&gag_state));
    assert!(gag_state.is_trigger_fired(find_trigger_by_id("T_EP3_CUBE_SWAP").unwrap().bit_index));

    // 3. Grab Old Photo -> collects Shiny, sets photo taken.
    assert!(eval.on_item_grabbed(ShinyKind::OldPhoto, &mut state, &mut events, &mut pa));
    assert!(!eval.on_item_grabbed(ShinyKind::OldPhoto, &mut state, &mut events, &mut pa));
    assert!(is_ep3_photo_taken(&state));
    assert!(state.shinies_collected[ShinyKind::OldPhoto.index()]);
    let evs: Vec<_> = events.drain_events().collect();
    assert_eq!(evs, vec![StoryEvent::ShinyCollected(ShinyKind::OldPhoto)]);

    // 4. Curator laugh -> Ep 3 completed, Madness shift, PA #11 preempts ambient #9/#10.
    assert!(eval.on_curator_laugh(&mut state, &mut events, &mut pa));
    assert!(!eval.on_curator_laugh(&mut state, &mut events, &mut pa));
    assert!(state.episodes_completed[EpisodeId::Ep3.index()]);
    assert_eq!(state.biome_moods[EpisodeId::Ep3.index()], BiomeMood::Madness);
    assert_eq!(pa.active_line_id(), Some(PaLineId::Line11));
    assert_eq!(pa.queued_count(), 2);
    let evs: Vec<_> = events.drain_events().collect();
    assert_eq!(
        evs,
        vec![
            StoryEvent::EpisodeCompleted(EpisodeId::Ep3),
            StoryEvent::BiomeShifted {
                episode: EpisodeId::Ep3,
                mood: BiomeMood::Madness,
            },
            StoryEvent::CameraBeatRequested(CameraBeatKind::BiomeBloomPostcard),
            StoryEvent::PaLineQueued(PaLineId::Line11),
        ]
    );

    // 5. Deliver Old Photo -> hoard_den_stage == 1.
    assert!(eval.on_hoard_delivery(
        LandmarkId::CityArtMuseum,
        "Old Photo",
        &mut state,
        &mut events,
        &mut pa
    ));
    assert!(!eval.on_hoard_delivery(
        LandmarkId::CityArtMuseum,
        "StoryOldPhoto",
        &mut state,
        &mut events,
        &mut pa
    ));
    assert!(state.shinies_deposited[ShinyKind::OldPhoto.index()]);
    assert_eq!(state.hoard_den_stage, 1);
    let evs: Vec<_> = events.drain_events().collect();
    assert_eq!(
        evs,
        vec![
            StoryEvent::HoardDenStageAdvanced(1),
            StoryEvent::CameraBeatRequested(CameraBeatKind::DenDepositFraming),
        ]
    );

    // Helpers also report open/taken after stage jump past Ep 3.
    let mut jumped = StoryState::new_onboarding(false);
    jumped.apply_stage_jump(StoryStageJump::Ep4);
    assert!(is_ep3_vault_open(&jumped));
    assert!(is_ep3_photo_taken(&jumped));
}

#[test]
fn ep3_curator_laugh_blocked_before_photo_grab() {
    let mut state = StoryState::new_onboarding(false);
    let mut events = StoryEventQueue::new();
    let mut pa = PaQueueState::new();
    let mut eval = StoryTriggerEvaluator::new();

    assert!(!eval.on_curator_laugh(&mut state, &mut events, &mut pa));
    assert!(eval.on_vent_entered(&mut state, &mut events, &mut pa));
    assert!(eval.on_cube_swapped(&mut state, &mut events, &mut pa));
    assert!(!eval.on_curator_laugh(&mut state, &mut events, &mut pa));
    assert!(!eval.step_timers_and_spatial(
        0.016,
        [822.0, 1.5, 332.0],
        true,
        &mut state,
        &mut events,
        &mut pa
    ));
    assert!(!state.episodes_completed[EpisodeId::Ep3.index()]);
    assert_eq!(state.biome_moods[EpisodeId::Ep3.index()], BiomeMood::Order);

    // Collecting OldPhoto without T_EP3_PHOTO_GRAB still blocks on_curator_laugh.
    assert!(state.collect_shiny(ShinyKind::OldPhoto));
    assert!(!eval.on_curator_laugh(&mut state, &mut events, &mut pa));
    assert!(!state.episodes_completed[EpisodeId::Ep3.index()]);

    // Firing T_EP3_PHOTO_GRAB unlocks on_curator_laugh.
    assert!(eval.on_item_grabbed(ShinyKind::OldPhoto, &mut state, &mut events, &mut pa));
    assert!(eval.on_curator_laugh(&mut state, &mut events, &mut pa));
    assert!(state.episodes_completed[EpisodeId::Ep3.index()]);
}

#[test]
fn ep3_free_order_before_ep1_ep2_increments_den_stage_cleanly() {
    let mut state = StoryState::new_onboarding(false);
    let mut events = StoryEventQueue::new();
    let mut pa = PaQueueState::new();
    let mut eval = StoryTriggerEvaluator::new();

    // Forward out-of-order: Ep 3 -> Ep 1 -> Ep 2.
    assert!(eval.on_hoard_delivery(
        LandmarkId::CityArtMuseum,
        "Old Photo",
        &mut state,
        &mut events,
        &mut pa
    ));
    assert_eq!(state.hoard_den_stage, 1);
    assert_eq!(state.phase, StoryPhase::EpisodePlay);
    assert!(eval.on_hoard_delivery(
        LandmarkId::FireLookout,
        "Rusty Soup Ladle",
        &mut state,
        &mut events,
        &mut pa
    ));
    assert_eq!(state.hoard_den_stage, 2);
    assert!(eval.on_hoard_delivery(
        LandmarkId::CulDeSacsPools,
        "Cracked Teacup",
        &mut state,
        &mut events,
        &mut pa
    ));
    assert_eq!(state.hoard_den_stage, 3);
    assert_eq!(state.phase, StoryPhase::EpisodePlay);

    // Reverse order: Ep 2 -> Ep 1 -> Ep 3.
    let mut rev_state = StoryState::new_onboarding(false);
    let mut rev_events = StoryEventQueue::new();
    let mut rev_pa = PaQueueState::new();
    let mut rev_eval = StoryTriggerEvaluator::new();
    assert!(rev_eval.on_hoard_delivery(
        LandmarkId::CulDeSacsPools,
        "Cracked Teacup",
        &mut rev_state,
        &mut rev_events,
        &mut rev_pa
    ));
    assert_eq!(rev_state.hoard_den_stage, 1);
    assert!(rev_eval.on_hoard_delivery(
        LandmarkId::FireLookout,
        "Rusty Soup Ladle",
        &mut rev_state,
        &mut rev_events,
        &mut rev_pa
    ));
    assert_eq!(rev_state.hoard_den_stage, 2);
    assert!(rev_eval.on_hoard_delivery(
        LandmarkId::CityArtMuseum,
        "Old Photo",
        &mut rev_state,
        &mut rev_events,
        &mut rev_pa
    ));
    assert_eq!(rev_state.hoard_den_stage, 3);
    assert_eq!(rev_state.phase, StoryPhase::EpisodePlay);
}

#[test]
fn ep3_secret_relic_nods_dedup() {
    let mut state = StoryState::new_onboarding(false);
    let mut events = StoryEventQueue::new();
    let mut eval = StoryTriggerEvaluator::new();

    assert_eq!(state.ep3_secret_nods, 0);
    assert_eq!(state.ep3_secret_nods_count(), 0);

    let ep3_secrets = [
        SecretSiteId::FreightYardHiddenVault,
        SecretSiteId::SeawallSmugglerArch,
    ];
    for (idx, site) in ep3_secrets.iter().copied().enumerate() {
        assert!(eval.on_secret_relic_collected(site, &mut state, &mut events));
        assert!(!eval.on_secret_relic_collected(site, &mut state, &mut events));
        assert_eq!(state.ep3_secret_nods_count(), (idx + 1) as u8);
    }
    assert_eq!(state.ep3_secret_nods, 0b11);
    assert_eq!(state.ep1_secret_nods, 0);
    assert_eq!(state.ep2_secret_nods, 0);
    let evs: Vec<_> = events.drain_events().collect();
    assert_eq!(
        evs,
        vec![
            StoryEvent::SecretRelicNod(SecretSiteId::FreightYardHiddenVault),
            StoryEvent::SecretRelicNod(SecretSiteId::SeawallSmugglerArch),
        ]
    );

    let ep4_secrets = [
        SecretSiteId::BasaltTideVault,
        SecretSiteId::StarFortCatacombs,
        SecretSiteId::StargazerSubVault,
    ];
    for site in ep4_secrets {
        assert!(eval.on_secret_relic_collected(site, &mut state, &mut events));
    }
    assert_eq!(state.ep3_secret_nods, 0b11);
    assert_eq!(state.ep4_secret_nods, 0b111);
    events.clear();

    // Stage jump resets in-memory ep3_secret_nods and ep4_secret_nods cleanly.
    state.apply_stage_jump(StoryStageJump::Ep3);
    assert_eq!(state.ep3_secret_nods, 0);
    assert_eq!(state.ep3_secret_nods_count(), 0);
    assert_eq!(state.ep4_secret_nods, 0);
    assert_eq!(state.ep4_secret_nods_count(), 0);
}

#[test]
fn ep4_full_trigger_chain_and_derail() {
    let mut state = StoryState::new_onboarding(false);
    let mut events = StoryEventQueue::new();
    let mut pa = PaQueueState::new();
    let mut eval = StoryTriggerEvaluator::new();

    assert!(!is_ep4_turnstile_jammed(&state));
    assert!(!is_ep4_rail_derailed(&state));
    assert!(!is_ep4_trophy_taken(&state));
    assert!(!is_preclimax_dome_locked(&state));
    assert_eq!(state.ep4_secret_nods_count(), 0);

    // 1. Jam Metro turnstile -> PA #12, rail & trophy still clean.
    assert!(eval.on_turnstile_jammed(&mut state, &mut events, &mut pa));
    assert!(!eval.on_turnstile_jammed(&mut state, &mut events, &mut pa));
    assert!(is_ep4_turnstile_jammed(&state));
    assert!(!is_ep4_rail_derailed(&state));
    assert!(!is_ep4_trophy_taken(&state));
    assert_eq!(pa.active_line_id(), Some(PaLineId::Line12));
    let evs: Vec<_> = events.drain_events().collect();
    assert_eq!(evs, vec![StoryEvent::PaLineQueued(PaLineId::Line12)]);

    // MetroSkybridgePlaza BellShockwave gag also fires T_EP4_TURNSTILE_JAM on a fresh state.
    let mut gag_state = StoryState::new_onboarding(false);
    let mut gag_events = StoryEventQueue::new();
    let mut gag_pa = PaQueueState::new();
    let mut gag_eval = StoryTriggerEvaluator::new();
    assert!(!gag_eval.on_gag_completed(
        LandmarkId::MetroSkybridgePlaza,
        GagKind::Trampoline,
        &mut gag_state,
        &mut gag_events,
        &mut gag_pa
    ));
    assert!(gag_eval.on_gag_completed(
        LandmarkId::MetroSkybridgePlaza,
        GagKind::BellShockwave,
        &mut gag_state,
        &mut gag_events,
        &mut gag_pa
    ));
    assert!(!gag_eval.on_gag_completed(
        LandmarkId::MetroSkybridgePlaza,
        GagKind::BellShockwave,
        &mut gag_state,
        &mut gag_events,
        &mut gag_pa
    ));
    assert!(is_ep4_turnstile_jammed(&gag_state));

    // 2. Rail derail -> derailed_loops += 1, Ep 4 Madness, BiomeBloomPostcard, PA #13 & #14.
    assert!(eval.on_rail_derailed(&mut state, &mut events, &mut pa));
    assert!(!eval.on_rail_derailed(&mut state, &mut events, &mut pa));
    assert!(is_ep4_rail_derailed(&state));
    assert_eq!(state.derailed_loops, 1);
    assert_eq!(state.biome_moods[EpisodeId::Ep4.index()], BiomeMood::Madness);
    assert!(!state.episodes_completed[EpisodeId::Ep4.index()]);
    let evs: Vec<_> = events.drain_events().collect();
    assert_eq!(
        evs,
        vec![
            StoryEvent::BiomeShifted {
                episode: EpisodeId::Ep4,
                mood: BiomeMood::Madness,
            },
            StoryEvent::CameraBeatRequested(CameraBeatKind::BiomeBloomPostcard),
            StoryEvent::PaLineQueued(PaLineId::Line13),
            StoryEvent::PaLineQueued(PaLineId::Line14),
        ]
    );

    // 3. Grab Glowing Kid's Trophy -> collects Shiny + completes Ep 4.
    assert!(eval.on_item_grabbed(
        ShinyKind::GlowingKidsTrophy,
        &mut state,
        &mut events,
        &mut pa
    ));
    assert!(!eval.on_item_grabbed(
        ShinyKind::GlowingKidsTrophy,
        &mut state,
        &mut events,
        &mut pa
    ));
    assert!(is_ep4_trophy_taken(&state));
    assert!(state.shinies_collected[ShinyKind::GlowingKidsTrophy.index()]);
    assert!(state.episodes_completed[EpisodeId::Ep4.index()]);
    let evs: Vec<_> = events.drain_events().collect();
    assert_eq!(
        evs,
        vec![
            StoryEvent::ShinyCollected(ShinyKind::GlowingKidsTrophy),
            StoryEvent::EpisodeCompleted(EpisodeId::Ep4),
        ]
    );

    // Helpers also report expected state after stage jump to PreClimax and PostGame.
    let mut pre = StoryState::new_onboarding(false);
    pre.apply_stage_jump(StoryStageJump::PreClimax);
    assert!(is_ep4_turnstile_jammed(&pre));
    assert!(is_ep4_rail_derailed(&pre));
    assert!(is_ep4_trophy_taken(&pre));
    assert!(is_preclimax_dome_locked(&pre));

    let mut post = StoryState::new_onboarding(false);
    post.apply_stage_jump(StoryStageJump::PostGame);
    assert!(!is_preclimax_dome_locked(&post));
}

#[test]
fn ep4_free_order_4_of_4_triggers_treehouse_reveal_and_dome_lock() {
    let mut state = StoryState::new_onboarding(false);
    let mut events = StoryEventQueue::new();
    let mut pa = PaQueueState::new();
    let mut eval = StoryTriggerEvaluator::new();

    // Deposit Glowing Kid's Trophy FIRST -> stage 1, NOT PreClimaxReveal, dome unlocked.
    assert!(eval.on_hoard_delivery(
        LandmarkId::ObservationDome,
        "Glowing Kid's Trophy",
        &mut state,
        &mut events,
        &mut pa
    ));
    assert!(!eval.on_hoard_delivery(
        LandmarkId::ObservationDome,
        "StoryGlowingTrophy",
        &mut state,
        &mut events,
        &mut pa
    ));
    assert_eq!(state.hoard_den_stage, 1);
    assert_eq!(state.phase, StoryPhase::EpisodePlay);
    assert!(is_ep4_trophy_taken(&state));
    assert!(!is_preclimax_dome_locked(&state));
    let evs: Vec<_> = events.drain_events().collect();
    assert_eq!(
        evs,
        vec![
            StoryEvent::HoardDenStageAdvanced(1),
            StoryEvent::CameraBeatRequested(CameraBeatKind::DenDepositFraming),
        ]
    );

    // Deposit remaining 3 Shinies -> stage 4, PreClimaxReveal, emits DenTreehouseReveal.
    assert!(eval.on_hoard_delivery(
        LandmarkId::CityArtMuseum,
        "Old Photo",
        &mut state,
        &mut events,
        &mut pa
    ));
    assert!(eval.on_hoard_delivery(
        LandmarkId::CulDeSacsPools,
        "Cracked Teacup",
        &mut state,
        &mut events,
        &mut pa
    ));
    events.clear();
    assert!(eval.on_hoard_delivery(
        LandmarkId::FireLookout,
        "Rusty Soup Ladle",
        &mut state,
        &mut events,
        &mut pa
    ));
    assert_eq!(state.hoard_den_stage, 4);
    assert_eq!(state.phase, StoryPhase::PreClimaxReveal);
    assert!(is_preclimax_dome_locked(&state));
    let evs: Vec<_> = events.drain_events().collect();
    assert_eq!(
        evs,
        vec![
            StoryEvent::HoardDenStageAdvanced(4),
            StoryEvent::CameraBeatRequested(CameraBeatKind::DenTreehouseReveal),
        ]
    );

    // step_timers_and_spatial auto-fires T_PRECLIMAX_DOME_LOCK, queuing PA #15 & #16.
    assert!(eval.step_timers_and_spatial(
        0.016,
        [0.0, 0.0, 0.0],
        true,
        &mut state,
        &mut events,
        &mut pa
    ));
    assert!(state.is_trigger_fired(find_trigger_by_id("T_PRECLIMAX_DOME_LOCK").unwrap().bit_index));
    assert!(is_preclimax_dome_locked(&state));
    let evs: Vec<_> = events.drain_events().collect();
    assert_eq!(
        evs,
        vec![
            StoryEvent::PaLineQueued(PaLineId::Line15),
            StoryEvent::PaLineQueued(PaLineId::Line16),
        ]
    );

    // Shattering the dome console clears is_preclimax_dome_locked.
    assert!(state.shatter_dome_console());
    assert!(!is_preclimax_dome_locked(&state));
}

#[test]
fn ep4_secret_relic_nods_dedup() {
    let mut state = StoryState::new_onboarding(false);
    let mut events = StoryEventQueue::new();
    let mut eval = StoryTriggerEvaluator::new();

    assert_eq!(state.ep4_secret_nods, 0);
    assert_eq!(state.ep4_secret_nods_count(), 0);

    let ep4_secrets = [
        SecretSiteId::BasaltTideVault,
        SecretSiteId::StarFortCatacombs,
        SecretSiteId::StargazerSubVault,
    ];
    for (idx, site) in ep4_secrets.iter().copied().enumerate() {
        assert!(eval.on_secret_relic_collected(site, &mut state, &mut events));
        assert!(!eval.on_secret_relic_collected(site, &mut state, &mut events));
        assert_eq!(state.ep4_secret_nods_count(), (idx + 1) as u8);
    }
    assert_eq!(state.ep4_secret_nods, 0b111);
    assert_eq!(state.ep1_secret_nods, 0);
    assert_eq!(state.ep2_secret_nods, 0);
    assert_eq!(state.ep3_secret_nods, 0);
    let evs: Vec<_> = events.drain_events().collect();
    assert_eq!(
        evs,
        vec![
            StoryEvent::SecretRelicNod(SecretSiteId::BasaltTideVault),
            StoryEvent::SecretRelicNod(SecretSiteId::StarFortCatacombs),
            StoryEvent::SecretRelicNod(SecretSiteId::StargazerSubVault),
        ]
    );

    // Stage jump resets in-memory ep4_secret_nods cleanly.
    state.apply_stage_jump(StoryStageJump::Ep4);
    assert_eq!(state.ep4_secret_nods, 0);
    assert_eq!(state.ep4_secret_nods_count(), 0);
}

#[test]
fn climax_beats_1_through_8_and_2_4s_unlock_wave() {
    assert_eq!(CLIMAX_UNLOCK_WAVE_SECS, 2.4);
    assert_eq!(CLIMAX_UNLOCK_WAVE_SPEED_MPS, 1400.0);

    let mut state = StoryState::new_onboarding(false);
    let mut events = StoryEventQueue::new();
    let mut pa = PaQueueState::new();
    let mut eval = StoryTriggerEvaluator::new();

    state.apply_stage_jump(StoryStageJump::PreClimax);
    assert!(is_preclimax_dome_locked(&state));
    assert!(!is_climax_vent_dumped(&state));
    assert!(!is_climax_drawer_open(&state));
    assert!(!is_climax_console_shattered(&state));
    assert!(!is_postgame_sandbox(&state));
    assert_eq!(eval.unlock_wave_progress(&state), 0.0);

    // Beat 1: SW intake vent -> Climax(Beat1) + PA #17.
    assert!(eval.on_climax_vent_entered(&mut state, &mut events, &mut pa));
    assert!(!eval.on_climax_vent_entered(&mut state, &mut events, &mut pa));
    assert_eq!(state.phase, StoryPhase::Climax(ClimaxBeat::Beat1));
    assert_eq!(
        events.drain_events().collect::<Vec<_>>(),
        vec![
            StoryEvent::ClimaxBeatEntered(ClimaxBeat::Beat1),
            StoryEvent::PaLineQueued(PaLineId::Line17),
        ]
    );

    // Beat 2: UpperGallery ring -> Climax(Beat2).
    assert!(eval.on_climax_ring_entered(&mut state, &mut events, &mut pa));
    assert!(!eval.on_climax_ring_entered(&mut state, &mut events, &mut pa));
    assert_eq!(state.phase, StoryPhase::Climax(ClimaxBeat::Beat2));
    assert_eq!(
        events.drain_events().collect::<Vec<_>>(),
        vec![StoryEvent::ClimaxBeatEntered(ClimaxBeat::Beat2)]
    );

    // Beat 3: Overhead vent dump -> Climax(Beat3).
    assert!(eval.on_climax_vent_dumped(&mut state, &mut events, &mut pa));
    assert!(!eval.on_climax_vent_dumped(&mut state, &mut events, &mut pa));
    assert!(is_climax_vent_dumped(&state));
    assert_eq!(state.phase, StoryPhase::Climax(ClimaxBeat::Beat3));
    assert_eq!(
        events.drain_events().collect::<Vec<_>>(),
        vec![StoryEvent::ClimaxBeatEntered(ClimaxBeat::Beat3)]
    );

    // Beat 4: Founder's desk drawer -> Climax(Beat4).
    assert!(eval.on_climax_drawer_bumped(&mut state, &mut events, &mut pa));
    assert!(!eval.on_climax_drawer_bumped(&mut state, &mut events, &mut pa));
    assert!(is_climax_drawer_open(&state));
    assert_eq!(state.phase, StoryPhase::Climax(ClimaxBeat::Beat4));
    assert_eq!(
        events.drain_events().collect::<Vec<_>>(),
        vec![StoryEvent::ClimaxBeatEntered(ClimaxBeat::Beat4)]
    );

    // Beat 5: Skate ramp launch -> Climax(Beat5) + PA #18.
    assert!(eval.on_climax_ramp_launched(&mut state, &mut events, &mut pa));
    assert!(!eval.on_climax_ramp_launched(&mut state, &mut events, &mut pa));
    assert_eq!(state.phase, StoryPhase::Climax(ClimaxBeat::Beat5));
    assert_eq!(
        events.drain_events().collect::<Vec<_>>(),
        vec![
            StoryEvent::ClimaxBeatEntered(ClimaxBeat::Beat5),
            StoryEvent::PaLineQueued(PaLineId::Line18),
        ]
    );

    // Beat 6: Bullet-time hang -> Climax(Beat6) + ClimaxBulletTimeOrbit.
    assert!(eval.on_climax_hang_entered(&mut state, &mut events, &mut pa));
    assert!(!eval.on_climax_hang_entered(&mut state, &mut events, &mut pa));
    assert_eq!(state.phase, StoryPhase::Climax(ClimaxBeat::Beat6));
    assert_eq!(
        events.drain_events().collect::<Vec<_>>(),
        vec![
            StoryEvent::ClimaxBeatEntered(ClimaxBeat::Beat6),
            StoryEvent::CameraBeatRequested(CameraBeatKind::ClimaxBulletTimeOrbit),
        ]
    );

    // Beat 7: Console shatter -> dome_console_shattered = true, progress = 0.0.
    assert!(eval.on_climax_console_shattered(&mut state, &mut events, &mut pa));
    assert!(!eval.on_climax_console_shattered(&mut state, &mut events, &mut pa));
    assert!(is_climax_console_shattered(&state));
    assert!(!is_preclimax_dome_locked(&state));
    assert!(!is_postgame_sandbox(&state));
    assert_eq!(eval.unlock_wave_progress(&state), 0.0);
    assert_eq!(
        events.drain_events().collect::<Vec<_>>(),
        vec![
            StoryEvent::ClimaxBeatEntered(ClimaxBeat::Beat7),
            StoryEvent::DomeConsoleShattered,
        ]
    );

    // Halfway through 2.4s radial unlock wave -> ~0.5 progress, Beat 8 not yet fired.
    assert!(!eval.step_timers_and_spatial(1.2, [0.0, 0.0, 0.0], true, &mut state, &mut events, &mut pa));
    assert!((eval.unlock_wave_progress(&state) - 0.5).abs() < 1e-4);
    assert!(!is_postgame_sandbox(&state));
    assert!(!state.is_trigger_fired(find_trigger_by_id("T_CLIMAX_B8_POSTGAME").unwrap().bit_index));

    // Re-calling shatter hook while wave is running does not reset elapsed wave time.
    assert!(!eval.on_climax_console_shattered(&mut state, &mut events, &mut pa));
    assert!((eval.unlock_wave_progress(&state) - 0.5).abs() < 1e-4);

    // Remaining 1.2s completes the wave -> auto-fires T_CLIMAX_B8_POSTGAME.
    assert!(eval.step_timers_and_spatial(1.2, [0.0, 0.0, 0.0], true, &mut state, &mut events, &mut pa));
    assert_eq!(eval.unlock_wave_progress(&state), 1.0);
    assert!(is_postgame_sandbox(&state));
    assert_eq!(state.phase, StoryPhase::PostGameSandbox);
    assert_eq!(state.biome_moods, [BiomeMood::Celebration; 4]);
    assert!(state.is_trigger_fired(find_trigger_by_id("T_CLIMAX_B8_POSTGAME").unwrap().bit_index));
    assert_eq!(
        events.drain_events().collect::<Vec<_>>(),
        vec![
            StoryEvent::ClimaxBeatEntered(ClimaxBeat::Beat8),
            StoryEvent::PostGameStarted,
            StoryEvent::PaLineQueued(PaLineId::Line19),
            StoryEvent::PaLineQueued(PaLineId::Line20),
        ]
    );

    // Dedup after Beat 8 completes.
    assert!(!eval.step_timers_and_spatial(1.0, [0.0, 0.0, 0.0], true, &mut state, &mut events, &mut pa));
    assert!(!eval.on_climax_postgame_ready(&mut state, &mut events, &mut pa));

    // Verify PostGameSandbox persists across INI save/load round-trip.
    let saved = serialize_story_save(&state);
    let (loaded, warnings) = deserialize_story_save(&saved).expect("valid postgame story save");
    assert!(warnings.is_empty(), "unexpected warnings: {warnings:?}");
    assert_eq!(loaded, state);
    assert!(is_postgame_sandbox(&loaded));
    assert!(is_climax_vent_dumped(&loaded));
    assert!(is_climax_drawer_open(&loaded));
    assert!(is_climax_console_shattered(&loaded));
    assert_eq!(loaded.biome_moods, [BiomeMood::Celebration; 4]);
}

#[test]
fn climax_b8_blocked_before_shatter_and_before_wave_complete() {
    let mut state = StoryState::new_onboarding(false);
    let mut events = StoryEventQueue::new();
    let mut pa = PaQueueState::new();
    let mut eval = StoryTriggerEvaluator::new();

    // Before PreClimaxReveal/lock, Beat 1 and Beat 2 are blocked.
    assert!(!eval.on_climax_vent_entered(&mut state, &mut events, &mut pa));
    assert!(!eval.on_climax_ring_entered(&mut state, &mut events, &mut pa));
    assert!(!eval.on_climax_postgame_ready(&mut state, &mut events, &mut pa));
    assert_eq!(eval.unlock_wave_progress(&state), 0.0);

    // Even after stepping long durations, Beat 8 stays blocked until console shatters.
    assert!(!eval.step_timers_and_spatial(10.0, [0.0, 0.0, 0.0], true, &mut state, &mut events, &mut pa));
    assert!(!is_postgame_sandbox(&state));

    // Jumping to Climax6 leaves Beat 8 blocked.
    state.apply_stage_jump(StoryStageJump::Climax6);
    assert!(!eval.on_climax_postgame_ready(&mut state, &mut events, &mut pa));
    assert!(!eval.step_timers_and_spatial(10.0, [0.0, 0.0, 0.0], true, &mut state, &mut events, &mut pa));
    assert!(!is_postgame_sandbox(&state));
    assert_eq!(eval.unlock_wave_progress(&state), 0.0);

    // Shattering enables the wave timer; non-finite/negative dt does not advance it.
    assert!(eval.on_climax_console_shattered(&mut state, &mut events, &mut pa));
    events.clear();
    assert!(!eval.step_timers_and_spatial(f32::NAN, [0.0, 0.0, 0.0], true, &mut state, &mut events, &mut pa));
    assert!(!eval.step_timers_and_spatial(-1.0, [0.0, 0.0, 0.0], true, &mut state, &mut events, &mut pa));
    assert_eq!(eval.unlock_wave_progress(&state), 0.0);

    // Just short of 2.4s -> still Beat 7, not PostGameSandbox.
    assert!(!eval.step_timers_and_spatial(2.35, [0.0, 0.0, 0.0], true, &mut state, &mut events, &mut pa));
    assert!(!is_postgame_sandbox(&state));
    assert!(eval.unlock_wave_progress(&state) > 0.95 && eval.unlock_wave_progress(&state) < 1.0);

    // Explicitly calling on_climax_postgame_ready succeeds once console is shattered.
    assert!(eval.on_climax_postgame_ready(&mut state, &mut events, &mut pa));
    assert!(is_postgame_sandbox(&state));
    assert_eq!(eval.unlock_wave_progress(&state), 1.0);

    // Resetting timers clears elapsed wave counter cleanly.
    eval.reset_timers();
    let fresh_shattered = {
        let mut s = StoryState::new_onboarding(false);
        s.apply_stage_jump(StoryStageJump::Climax7);
        s
    };
    assert_eq!(eval.unlock_wave_progress(&fresh_shattered), 0.0);
    // Stage jump directly to PostGame does not spuriously re-fire Beat 8 after 2.4s.
    let mut post_jump = StoryState::new_onboarding(false);
    post_jump.apply_stage_jump(StoryStageJump::PostGame);
    events.clear();
    assert!(!eval.step_timers_and_spatial(5.0, [0.0, 0.0, 0.0], true, &mut post_jump, &mut events, &mut pa));
    assert!(events.is_empty());
}
