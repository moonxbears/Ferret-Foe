//! Thin Godot GDExtension bridge owning `StoryRuntime`, CLI stage/config/reset handling,
//! save flushing, and `debug_*` dictionary helpers for `FrizzyFoeGame` (zero FFI panics).

use crate::game::story::config::StoryConfig;
use crate::game::story::events::{StoryEvent, StoryEventQueue};
use crate::game::story::pa_script::{PaLineId, PaLineSpec, PaQueueState, render_line_text};
use crate::game::story::persistence::{
    DEFAULT_STORY_CONFIG_PATH, delete_story_save_in_user_dir, load_story_config_from_path,
    load_story_from_user_dir, save_story_to_user_dir,
};
use crate::game::story::state::{
    BiomeMood, ClimaxBeat, EPISODE_COUNT, EpisodeId, ShinyKind, StoryPhase, StoryStageJump,
    StoryState,
};
use crate::game::story::triggers::{
    StoryTriggerEvaluator, find_trigger_by_id, is_climax_console_shattered, is_climax_drawer_open,
    is_climax_vent_dumped, is_ep1_dog_gate_open, is_ep2_cloche_popped,
    is_ep2_skate_barricade_open, is_ep3_photo_taken, is_ep3_vault_open, is_ep4_rail_derailed,
    is_ep4_trophy_taken, is_ep4_turnstile_jammed, is_postgame_sandbox, is_preclimax_dome_locked,
};
use crate::world::LandmarkId;
use crate::world::builders::GagKind;
use crate::world::caves::SecretSiteId;
use godot::prelude::{Array, GString, VarDictionary, godot_error, godot_warn};
use std::vec::Drain;

/// CLI options parsed by `FrizzyFoeGame::ready` for story jumps, resets, and config overrides.
#[derive(Debug, Clone, Default)]
pub struct StoryCliOpts {
    pub stage: Option<String>,
    pub reset: bool,
    pub config_path: Option<String>,
    pub skip_cinematics: bool,
}

/// Top-level story runtime composed inside `GameState` (`rust/src/game/app.rs`).
pub struct StoryRuntime {
    config: StoryConfig,
    state: StoryState,
    events: StoryEventQueue,
    pa: PaQueueState,
    triggers: StoryTriggerEvaluator,
    dirty: bool,
    automated_run: bool,
    is_script_run: bool,
    mp_save_isolated: bool,
}

impl StoryRuntime {
    /// Construct the runtime, loading `story_config.cfg` and `user://story_save.cfg`.
    /// Logs errors without panicking across the GDExtension boundary.
    pub fn new(cli: StoryCliOpts, automated_run: bool) -> Self {
        let config_path = cli
            .config_path
            .as_deref()
            .unwrap_or(DEFAULT_STORY_CONFIG_PATH);
        let config = match load_story_config_from_path(config_path) {
            Ok(cfg) => cfg,
            Err(err) => {
                godot_error!("StoryConfig load failed: {err}; continuing with canonical defaults");
                StoryConfig::default()
            }
        };

        let mut state = if cli.reset {
            if let Err(err) = delete_story_save_in_user_dir() {
                godot_error!("Story save reset failed: {err}");
            }
            StoryState::new_onboarding(cli.skip_cinematics)
        } else {
            match load_story_from_user_dir() {
                Ok(Some((loaded_state, warnings))) => {
                    for warning in warnings {
                        godot_warn!("story_save.cfg: {warning}");
                    }
                    loaded_state
                }
                Ok(None) => StoryState::new_onboarding(cli.skip_cinematics),
                Err(err) => {
                    godot_error!(
                        "story_save.cfg load failed: {err}; starting fresh onboarding state"
                    );
                    StoryState::new_onboarding(cli.skip_cinematics)
                }
            }
        };

        if cli.skip_cinematics {
            state.skip_cinematics = true;
        }

        let mut dirty = false;
        if let Some(stage_str) = cli.stage.as_deref() {
            match StoryStageJump::parse_stage_id(stage_str) {
                Some(jump) => {
                    state.apply_stage_jump(jump);
                    dirty = true;
                }
                None => {
                    godot_error!("Invalid --story-stage value '{stage_str}'");
                }
            }
        }

        Self {
            config,
            state,
            events: StoryEventQueue::new(),
            pa: PaQueueState::new(),
            triggers: StoryTriggerEvaluator::new(),
            dirty,
            automated_run,
            is_script_run: false,
            mp_save_isolated: false,
        }
    }

    /// Fixed-tick (`60 Hz`) story update. Zero heap allocations in steady state.
    /// Call [`Self::drain_events`] immediately afterward to consume newly emitted events.
    pub fn step(&mut self, dt_secs: f32, ferret_pos: [f32; 3], automated_run: bool) {
        self.automated_run = automated_run;
        self.pa.tick(dt_secs);
        if self.triggers.step_timers_and_spatial(
            dt_secs,
            ferret_pos,
            automated_run,
            &mut self.state,
            &mut self.events,
            &mut self.pa,
        ) {
            self.dirty = true;
        }
    }

    /// Drain pending story events in FIFO order while keeping `total_events` monotonic.
    pub fn drain_events(&mut self) -> Drain<'_, StoryEvent> {
        self.events.drain_events()
    }

    /// Target values for `(g_biome_madness, g_dome_frost, g_story_celebration)` shader globals.
    pub fn shader_global_targets(&self) -> ([f32; EPISODE_COUNT], f32, f32) {
        let mut madness = [0.0_f32; EPISODE_COUNT];
        for ep in EpisodeId::ALL {
            let idx = ep.index();
            madness[idx] = match self.state.biome_moods[idx] {
                BiomeMood::Order => 0.0,
                BiomeMood::Madness | BiomeMood::Celebration => 1.0,
            };
        }
        let dome_frost = if matches!(
            self.state.phase,
            StoryPhase::PreClimaxReveal | StoryPhase::Climax(_)
        ) && !self.state.dome_console_shattered
        {
            1.0
        } else {
            0.0
        };
        let celebration = if self.in_celebration() {
            1.0
        } else {
            self.triggers.unlock_wave_progress(&self.state)
        };
        (madness, dome_frost, celebration)
    }

    /// Current biome moods indexed by `EpisodeId`.
    pub const fn biome_moods(&self) -> &[BiomeMood; EPISODE_COUNT] {
        &self.state.biome_moods
    }

    /// Whether the world is in celebratory finale or post-game sandbox state.
    pub const fn in_celebration(&self) -> bool {
        matches!(
            self.state.phase,
            StoryPhase::PostGameSandbox | StoryPhase::Climax(ClimaxBeat::Beat8)
        )
    }

    /// Active PA line metadata and zero-alloc rendered copy for `PaSystem::update`.
    pub const fn active_pa_line(&self) -> Option<(PaLineId, &'static str, &'static PaLineSpec)> {
        let Some(id) = self.pa.active_line_id() else {
            return None;
        };
        let text = render_line_text(id, self.config.faction, self.config.relationship);
        Some((id, text, id.spec()))
    }

    /// Hook invoked when `PropTetherResult::Hoarded` completes.
    pub fn on_hoard_delivery(&mut self, lm: LandmarkId, item_label: &str) {
        if self.triggers.on_hoard_delivery(
            lm,
            item_label,
            &mut self.state,
            &mut self.events,
            &mut self.pa,
        ) {
            self.dirty = true;
        }
    }

    /// Hook invoked when either passive or interactive `GagKind` triggers complete.
    pub fn on_gag_completed(&mut self, lm: LandmarkId, kind: GagKind) {
        if self
            .triggers
            .on_gag_completed(lm, kind, &mut self.state, &mut self.events, &mut self.pa)
        {
            self.dirty = true;
        }
    }

    /// Hook invoked when the player grabs a story keepsake prop.
    pub fn on_item_grabbed(&mut self, shiny: ShinyKind) {
        if self
            .triggers
            .on_item_grabbed(shiny, &mut self.state, &mut self.events, &mut self.pa)
        {
            self.dirty = true;
        }
    }

    /// Hook invoked when the Ep 2 velvet cloche pops (`T_EP2_CLOCHE_POP`).
    pub fn on_cloche_popped(&mut self) {
        if self
            .triggers
            .on_cloche_popped(&mut self.state, &mut self.events, &mut self.pa)
        {
            self.dirty = true;
        }
    }

    /// Hook invoked when the ferret enters `CityArtMuseum`'s east air vent (`T_EP3_VENT_ENTER`).
    pub fn on_vent_entered(&mut self) {
        if self
            .triggers
            .on_vent_entered(&mut self.state, &mut self.events, &mut self.pa)
        {
            self.dirty = true;
        }
    }

    /// Hook invoked when a museum cube or decoy is swapped (`T_EP3_CUBE_SWAP`).
    pub fn on_cube_swapped(&mut self) {
        if self
            .triggers
            .on_cube_swapped(&mut self.state, &mut self.events, &mut self.pa)
        {
            self.dirty = true;
        }
    }

    /// Hook invoked when the Museum Curator laughs after `Old Photo` is grabbed (`T_EP3_CURATOR_LAUGH`).
    pub fn on_curator_laugh(&mut self) {
        if self
            .triggers
            .on_curator_laugh(&mut self.state, &mut self.events, &mut self.pa)
        {
            self.dirty = true;
        }
    }

    /// Hook invoked when the Ep 4 metro turnstile bank jams (`T_EP4_TURNSTILE_JAM`).
    pub fn on_turnstile_jammed(&mut self) {
        if self
            .triggers
            .on_turnstile_jammed(&mut self.state, &mut self.events, &mut self.pa)
        {
            self.dirty = true;
        }
    }

    /// Hook invoked when a `MegalopolisLoop` rail switch flips festive (`T_EP4_RAIL_DERAIL`).
    pub fn on_rail_derailed(&mut self) {
        if self
            .triggers
            .on_rail_derailed(&mut self.state, &mut self.events, &mut self.pa)
        {
            self.dirty = true;
        }
    }

    /// Hook invoked when the Stray Dog reaches the Lookout Ranger post-foghorn.
    pub fn on_dog_reunion_reached(&mut self) {
        if self
            .triggers
            .on_dog_reunion_reached(&mut self.state, &mut self.events, &mut self.pa)
        {
            self.dirty = true;
        }
    }

    /// Hook invoked when a secret cave/area relic is collected.
    pub fn on_secret_relic_collected(&mut self, site: SecretSiteId) {
        if self
            .triggers
            .on_secret_relic_collected(site, &mut self.state, &mut self.events)
        {
            self.dirty = true;
        }
    }

    /// Hook invoked when the ferret enters the `ObservationDome` SW intake vent (Beat 1).
    pub fn on_climax_vent_entered(&mut self) {
        if self
            .triggers
            .on_climax_vent_entered(&mut self.state, &mut self.events, &mut self.pa)
        {
            self.dirty = true;
        }
    }

    /// Hook invoked when the ferret exits into the `ObservationDome` `UpperGallery` ring (Beat 2).
    pub fn on_climax_ring_entered(&mut self) {
        if self
            .triggers
            .on_climax_ring_entered(&mut self.state, &mut self.events, &mut self.pa)
        {
            self.dirty = true;
        }
    }

    /// Hook invoked when the overhead ceiling vent-dump grate dumps the hoard avalanche (Beat 3).
    pub fn on_climax_vent_dumped(&mut self) {
        if self
            .triggers
            .on_climax_vent_dumped(&mut self.state, &mut self.events, &mut self.pa)
        {
            self.dirty = true;
        }
    }

    /// Hook invoked when the Founder's glass desk drawer slides open (Beat 4).
    pub fn on_climax_drawer_bumped(&mut self) {
        if self
            .triggers
            .on_climax_drawer_bumped(&mut self.state, &mut self.events, &mut self.pa)
        {
            self.dirty = true;
        }
    }

    /// Hook invoked when the ferret launches off the makeshift skate ramp (Beat 5).
    pub fn on_climax_ramp_launched(&mut self) {
        if self
            .triggers
            .on_climax_ramp_launched(&mut self.state, &mut self.events, &mut self.pa)
        {
            self.dirty = true;
        }
    }

    /// Hook invoked when the ferret enters the bullet-time hang sphere approaching the console (Beat 6).
    pub fn on_climax_hang_entered(&mut self) {
        if self
            .triggers
            .on_climax_hang_entered(&mut self.state, &mut self.events, &mut self.pa)
        {
            self.dirty = true;
        }
    }

    /// Hook invoked when the `ObservationDome` control console shatters (Beat 7).
    pub fn on_climax_console_shattered(&mut self) {
        if self
            .triggers
            .on_climax_console_shattered(&mut self.state, &mut self.events, &mut self.pa)
        {
            self.dirty = true;
        }
    }

    /// Hook invoked when the post-game sandbox transition is ready (Beat 8).
    pub fn on_climax_postgame_ready(&mut self) {
        if self
            .triggers
            .on_climax_postgame_ready(&mut self.state, &mut self.events, &mut self.pa)
        {
            self.dirty = true;
        }
    }

    /// Whether Beat 3's overhead vent dump has occurred.
    pub fn is_climax_vent_dumped(&self) -> bool {
        is_climax_vent_dumped(&self.state)
    }

    /// Whether Beat 4's Founder desk drawer is open.
    pub fn is_climax_drawer_open(&self) -> bool {
        is_climax_drawer_open(&self.state)
    }

    /// Whether Beat 7's `ObservationDome` control console is shattered.
    pub fn is_climax_console_shattered(&self) -> bool {
        is_climax_console_shattered(&self.state)
    }

    /// Whether the story is in Beat 8 / `PostGameSandbox`.
    pub fn is_postgame_sandbox(&self) -> bool {
        is_postgame_sandbox(&self.state)
    }

    /// Progress of the `2.4 s` radial unlock wave (`0.0` before shatter, `1.0` in post-game).
    pub fn unlock_wave_progress(&self) -> f32 {
        self.triggers.unlock_wave_progress(&self.state)
    }

    /// Updates `skip_cinematics` preference and marks the story state dirty when changed.
    pub fn set_skip_cinematics(&mut self, skip: bool) {
        if self.state.skip_cinematics != skip {
            self.state.skip_cinematics = skip;
            self.dirty = true;
        }
    }

    /// Enables or disables script-run persistence protection (matching autosave behavior).
    pub fn set_script_run(&mut self, is_script_run: bool) {
        self.is_script_run = is_script_run;
    }

    /// Isolates `user://story_save.cfg` writes while connected to a multiplayer session.
    pub fn set_mp_save_isolated(&mut self, isolated: bool) {
        self.mp_save_isolated = isolated;
    }

    /// Returns `true` when disk writes to `user://story_save.cfg` must be skipped.
    #[inline]
    pub const fn is_persistence_blocked(&self) -> bool {
        self.automated_run || self.is_script_run || self.mp_save_isolated
    }

    /// Exports a cloned [`StoryState`] snapshot for Host-to-Client multiplayer replication.
    pub fn export_sync_state(&self) -> StoryState {
        self.state.clone()
    }

    /// Applies an authoritative Host [`StoryState`] mirror on a Client without writing SP saves.
    pub fn apply_remote_sync_state(&mut self, state: StoryState) {
        self.replace_state(state, false);
    }

    /// Replaces the live [`StoryState`] (e.g. when loading a save slot), clears transient PA/event
    /// queues, reconciles `hoard_den_stage`, and optionally persists `user://story_save.cfg`.
    pub fn replace_state(&mut self, mut state: StoryState, sync_legacy_file: bool) {
        state.reconcile_hoard_den_stage();
        self.state = state;
        self.pa.reset_all();
        self.triggers.reset_timers();
        self.events.clear();
        if sync_legacy_file && !self.is_persistence_blocked() {
            if let Err(err) = save_story_to_user_dir(&self.state) {
                godot_error!("Story save sync on load failed: {err}");
                self.dirty = true;
            } else {
                self.dirty = false;
            }
        } else {
            self.dirty = false;
        }
    }

    /// Resets live story progression to a fresh `Onboarding` run without deleting manual save slots.
    pub fn reset_for_new_game(&mut self, skip_cinematics: bool) {
        self.state = StoryState::new_onboarding(skip_cinematics);
        self.pa.reset_all();
        self.triggers.reset_timers();
        self.events.clear();
        self.dirty = false;
    }

    /// Flush dirty story state immediately to `user://story_save.cfg` (skipped in automated runs).
    pub fn flush_save(&mut self) {
        self.shutdown();
    }

    /// Whether the Episode 1 Fire Lookout stray-dog treeline gate is open.
    pub fn is_ep1_dog_gate_open(&self) -> bool {
        is_ep1_dog_gate_open(&self.state)
    }

    /// Count of distinct Episode 1 secret relic nods triggered (`0..=5`).
    pub fn ep1_secret_nods_count(&self) -> u8 {
        self.state.ep1_secret_nods_count()
    }

    /// Whether the Episode 2 Suburban Skate Park symmetry barricade is open.
    pub fn is_ep2_skate_barricade_open(&self) -> bool {
        is_ep2_skate_barricade_open(&self.state)
    }

    /// Whether the Episode 2 velvet cloche has popped, exposing or collecting `CrackedTeacup`.
    pub fn is_ep2_cloche_popped(&self) -> bool {
        is_ep2_cloche_popped(&self.state)
    }

    /// Count of distinct Episode 2 secret relic nods triggered (`0..=2`).
    pub fn ep2_secret_nods_count(&self) -> u8 {
        self.state.ep2_secret_nods_count()
    }

    /// Whether the Episode 3 `CityArtMuseum` breakaway vault grate is open.
    pub fn is_ep3_vault_open(&self) -> bool {
        is_ep3_vault_open(&self.state)
    }

    /// Whether the Episode 3 `Old Photo` has been taken from the museum vault pedestal.
    pub fn is_ep3_photo_taken(&self) -> bool {
        is_ep3_photo_taken(&self.state)
    }

    /// Count of distinct Episode 3 secret relic nods triggered (`0..=2`).
    pub fn ep3_secret_nods_count(&self) -> u8 {
        self.state.ep3_secret_nods_count()
    }

    /// Whether the Episode 4 metro turnstile barrier is jammed open.
    pub fn is_ep4_turnstile_jammed(&self) -> bool {
        is_ep4_turnstile_jammed(&self.state)
    }

    /// Whether the Episode 4 `MegalopolisLoop` rail schedule is derailed/festive.
    pub fn is_ep4_rail_derailed(&self) -> bool {
        is_ep4_rail_derailed(&self.state)
    }

    /// Whether the Episode 4 `GlowingKidsTrophy` has been taken from the Dome atrium display.
    pub fn is_ep4_trophy_taken(&self) -> bool {
        is_ep4_trophy_taken(&self.state)
    }

    /// Whether the Pre-Climax Observation Dome frosted shutter lockdown is active.
    pub fn is_preclimax_dome_locked(&self) -> bool {
        is_preclimax_dome_locked(&self.state)
    }

    /// Count of distinct Episode 4 secret relic nods triggered (`0..=3`).
    pub fn ep4_secret_nods_count(&self) -> u8 {
        self.state.ep4_secret_nods_count()
    }

    /// Returns `true` if a canonical trigger ID has already fired in `StoryState::fired_triggers`.
    pub fn was_trigger_fired(&self, trigger_id: &str) -> bool {
        find_trigger_by_id(trigger_id)
            .is_some_and(|spec| self.state.is_trigger_fired(spec.bit_index))
    }

    /// Flush dirty state to disk on `exit_tree` unless running in automated/script/MP-isolated mode.
    pub fn shutdown(&mut self) {
        if !self.dirty || self.is_persistence_blocked() {
            return;
        }
        if let Err(err) = save_story_to_user_dir(&self.state) {
            godot_error!("Story save flush on shutdown failed: {err}");
        } else {
            self.dirty = false;
        }
    }

    pub const fn config(&self) -> &StoryConfig {
        &self.config
    }

    pub const fn state(&self) -> &StoryState {
        &self.state
    }

    pub const fn pa(&self) -> &PaQueueState {
        &self.pa
    }

    /// Snapshot story progression and active creative config gates for headless verification.
    pub fn debug_story_state(&self) -> VarDictionary {
        let mut dict = VarDictionary::new();
        dict.set("phase", self.state.phase.id());
        dict.set("hoard_den_stage", i64::from(self.state.hoard_den_stage));
        dict.set(
            "episodes_completed",
            i64::from(self.state.episodes_completed_count()),
        );
        dict.set(
            "shinies_collected",
            i64::from(self.state.shinies_collected_count()),
        );
        dict.set(
            "shinies_deposited",
            i64::from(self.state.shinies_deposited_count()),
        );
        dict.set("derailed_loops", i64::from(self.state.derailed_loops));
        dict.set("dome_console_shattered", self.state.dome_console_shattered);
        dict.set(
            "fired_trigger_count",
            i64::from(self.state.fired_trigger_count()),
        );
        dict.set("skip_cinematics", self.state.skip_cinematics);
        dict.set("relationship", self.config.relationship.id());
        dict.set("faction", self.config.faction.id());
        dict.set("clue_mark", self.config.clue_mark.id());

        let mut moods = Array::<GString>::new();
        for ep in EpisodeId::ALL {
            moods.push(&GString::from(self.state.biome_moods[ep.index()].id()));
        }
        dict.set("biome_moods", &moods);
        dict.set("total_events", self.events.total_emitted() as i64);
        dict
    }

    /// Jump to a canonical stage ID and persist immediately to `user://story_save.cfg`.
    pub fn debug_set_story_stage(&mut self, stage: &str) -> bool {
        let Some(jump) = StoryStageJump::parse_stage_id(stage) else {
            return false;
        };
        self.state.apply_stage_jump(jump);
        self.pa.clear();
        self.triggers.reset_timers();
        if let Err(err) = save_story_to_user_dir(&self.state) {
            godot_error!("debug_set_story_stage save failed: {err}");
            return false;
        }
        self.dirty = false;
        true
    }

    /// Fire a canonical trigger ID once (idempotent via `u128` mask) and persist on change.
    pub fn debug_emit_story_trigger(&mut self, trigger_id: &str) -> bool {
        let fired = self.triggers.try_fire_by_id(
            trigger_id,
            &mut self.state,
            &mut self.events,
            &mut self.pa,
        );
        if !fired {
            return false;
        }
        if let Err(err) = save_story_to_user_dir(&self.state) {
            godot_error!("debug_emit_story_trigger save failed: {err}");
        } else {
            self.dirty = false;
        }
        true
    }

    /// Explicitly persist the live [`StoryState`] to `user://story_save.cfg` for headless
    /// verification scripts that back up and restore the file (bypasses `is_script_run` guard).
    pub fn debug_flush_story_save(&mut self) -> bool {
        if let Err(err) = save_story_to_user_dir(&self.state) {
            godot_error!("debug_flush_story_save failed: {err}");
            return false;
        }
        self.dirty = false;
        true
    }

    /// Reload `user://story_save.cfg` from disk and return load status, warnings, and summary.
    pub fn debug_reload_story_save(&mut self) -> VarDictionary {
        let (loaded, warnings) = match load_story_from_user_dir() {
            Ok(Some((loaded_state, warnings))) => {
                self.state = loaded_state;
                self.dirty = false;
                (true, warnings)
            }
            Ok(None) => (false, Vec::new()),
            Err(err) => (false, vec![err]),
        };
        let mut dict = VarDictionary::new();
        dict.set("loaded", loaded);
        let mut warn_array = Array::<GString>::new();
        for warning in warnings {
            warn_array.push(&GString::from(warning.as_str()));
        }
        dict.set("warnings", &warn_array);
        dict.set("phase", self.state.phase.id());
        dict.set("hoard_den_stage", i64::from(self.state.hoard_den_stage));
        dict
    }

    /// Reset story state to `Onboarding` and delete `user://story_save.cfg`.
    pub fn debug_reset_story_save(&mut self) -> bool {
        self.state = StoryState::new_onboarding(self.state.skip_cinematics);
        self.pa.reset_all();
        self.triggers.reset_timers();
        self.events.clear();
        self.dirty = false;
        match delete_story_save_in_user_dir() {
            Ok(_) => true,
            Err(err) => {
                godot_error!("debug_reset_story_save failed: {err}");
                false
            }
        }
    }

    /// Snapshot active PA loudspeaker line and queue counters.
    pub fn debug_pa_queue_state(&self) -> VarDictionary {
        let mut dict = VarDictionary::new();
        let active_id = self
            .pa
            .active_line_id()
            .map_or(0_i64, |id| i64::from(id.number()));
        let active_text = self
            .pa
            .active_text(self.config.faction, self.config.relationship);
        dict.set("active_line_id", active_id);
        dict.set("active_text", active_text);
        dict.set("queued_count", self.pa.queued_count() as i64);
        dict.set("total_queued", self.pa.total_queued() as i64);
        dict.set("line_count", PaLineId::COUNT as i64);
        dict
    }
}
