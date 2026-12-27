//! Unified pure-Rust [`ActivityTracker`] runtime state machine (Godot-free).
//!
//! Tracks collected trophies, cleared stunt rings, timed district challenges (with medal tiers and
//! replay support), sequential checkpoint sprint races (with best time/medal tracking), and all 24
//! persistent Island Mischief Tasks. Tick, pickup/gate checks, gameplay event ingestion, and HUD
//! view queries perform zero steady-state heap allocations.

use crate::game::activities::challenges::{
    ActiveChallengeView, CHALLENGE_COUNT, ChallengeGoalKind, ChallengeSpec, ChallengeStatusView,
    medal_for_challenge,
};
use crate::game::activities::races::{
    ActiveRaceView, RACE_COUNT, RaceGateOutcome, RaceSpec, RaceStatusView, medal_for_race,
};
use crate::game::activities::secrets::{SECRET_RELIC_PICKUP_RADIUS_M, SecretStatusView};
use crate::game::activities::tasks::{
    MAX_PINNED_TASKS, PinnedTasks, TASK_COUNT, TASK_SPECS, TaskCategory, TaskMetric, TaskView,
};
use crate::game::activities::trophies_rings::{
    GOLDEN_TROPHY_COUNT, RING_PASS_RADIUS_M, STUNT_RING_COUNT, STUNT_RING_REWARD_POINTS,
    TROPHY_PICKUP_RADIUS_M, TROPHY_REWARD_POINTS,
};
use crate::game::activities::{MedalTier, WorldActivitiesLayout, dist_sq_3d};
use crate::game::save::ActivitySaveData;
use crate::world::caves::{SECRET_SITE_COUNT, SecretSiteId, SecretSiteKind};

const NOTIFICATION_QUEUE_CAPACITY: usize = 32;

/// Identifies whether a nearby `[E]` beacon starts a Timed District Challenge or a Sprint Race.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InteractableKind {
    /// Timed District Challenge beacon index (`0..CHALLENGE_COUNT`).
    Challenge(usize),
    /// Timed Sprint Checkpoint Race start beacon index (`0..RACE_COUNT`).
    Race(usize),
}

/// Closest challenge beacon or race start gate within interaction range of the ferret.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NearestInteractable {
    /// Whether the interactable is a Challenge or Race and its index.
    pub kind: InteractableKind,
    /// Display title for the `[E] Start <title>` prompt.
    pub title: &'static str,
    /// Short objective or route subtitle.
    pub subtitle: &'static str,
    /// World-space `[x, y, z]` position of the beacon in meters.
    pub pos: [f32; 3],
    /// 3D distance from the query position in meters.
    pub dist_m: f32,
    /// Best medal previously earned (`MedalTier::None` if not yet completed).
    pub best_medal: MedalTier,
}

/// Event kind carried by [`ActivityNotification`] for scoring, toasts, and procedural SFX.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivityNotificationKind {
    /// Golden Ferret Trophy collected.
    TrophyFound,
    /// Aerial Stunt Ring cleared.
    StuntRingCleared,
    /// Timed District Challenge started.
    ChallengeStarted,
    /// Timed District Challenge completed.
    ChallengeCompleted {
        /// Medal earned on this run.
        medal: MedalTier,
        /// `true` on first completion or when beating the previous best medal.
        improved_medal: bool,
    },
    /// Timed District Challenge timer reached zero.
    ChallengeExpired,
    /// Timed District Challenge manually cancelled.
    ChallengeCancelled,
    /// Timed Sprint Checkpoint Race started.
    RaceStarted,
    /// Intermediate checkpoint gate passed during an active race.
    RaceGatePassed {
        /// Zero-based index of the cleared gate.
        gate_index: usize,
        /// Total gate count in the active race.
        total_gates: usize,
    },
    /// Timed Sprint Checkpoint Race completed through the finish gate.
    RaceCompleted {
        /// Medal earned on this run.
        medal: MedalTier,
        /// Final finish time in milliseconds (`(elapsed_secs * 1000.0).round() as u32`).
        elapsed_ms: u32,
        /// `true` when this run beat the previous best time (or was the first finish).
        is_new_best: bool,
    },
    /// Timed Sprint Checkpoint Race expired before the finish gate.
    RaceExpired,
    /// Timed Sprint Checkpoint Race manually cancelled.
    RaceCancelled,
    /// Persistent Island Mischief Task completed (one-shot).
    TaskCompleted {
        /// Category of the completed task.
        category: TaskCategory,
    },
    /// Secret cave system or hidden secret area discovered (one-shot).
    SecretAreaDiscovered {
        /// `true` for a multi-chamber `CaveSystem`, `false` for a compact `SecretArea`.
        is_cave_system: bool,
    },
    /// Unique Ancient Ferret Relic collected inside a secret site (one-shot).
    SecretRelicFound,
}

/// Lightweight, allocation-free notification emitted by [`ActivityTracker`] for `app.rs`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActivityNotification {
    /// Semantic notification variant for SFX and toast routing.
    pub kind: ActivityNotificationKind,
    /// Short headline (e.g. trophy label, challenge/race/task title).
    pub title: &'static str,
    /// Supporting subtitle or description.
    pub subtitle: &'static str,
    /// Chaos points to award via `ChaosManager::award_activity_milestone` (`0` when no score bonus).
    pub reward_points: u32,
}

#[derive(Debug, Clone, Copy)]
struct ActiveChallengeState {
    idx: usize,
    progress: u32,
    remaining_secs: f32,
    frac_accum: f32,
}

#[derive(Debug, Clone, Copy)]
struct ActiveRaceState {
    idx: usize,
    next_gate_idx: usize,
    elapsed_secs: f32,
}

#[derive(Debug, Clone, Copy)]
enum ActiveEventState {
    Challenge(ActiveChallengeState),
    Race(ActiveRaceState),
}

#[derive(Debug, Clone, Copy, Default)]
struct RaceRecord {
    best_medal: Option<MedalTier>,
    best_time_secs: Option<f32>,
}

impl RaceRecord {
    #[inline]
    fn medal(&self) -> MedalTier {
        self.best_medal.unwrap_or(MedalTier::None)
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct TaskState {
    progress: u32,
    completed: bool,
}

/// Unified runtime tracker for trophies, stunt rings, district challenges, sprint races, and tasks.
#[derive(Debug, Clone)]
pub struct ActivityTracker {
    layout: WorldActivitiesLayout,
    trophies_found: [bool; GOLDEN_TROPHY_COUNT],
    rings_cleared: [bool; STUNT_RING_COUNT],
    secrets_discovered: [bool; SECRET_SITE_COUNT],
    secret_relics_found: [bool; SECRET_SITE_COUNT],
    challenge_medals: [MedalTier; CHALLENGE_COUNT],
    race_records: [RaceRecord; RACE_COUNT],
    tasks: [TaskState; TASK_COUNT],
    active: Option<ActiveEventState>,
    task_vehicle_dist_frac_m: f32,
    task_air_time_frac_secs: f32,
    journal_revision: u64,
    notifications: Vec<ActivityNotification>,
}

impl ActivityTracker {
    /// Initializes runtime tracking from a precomputed [`WorldActivitiesLayout`].
    pub fn new(layout: WorldActivitiesLayout) -> Self {
        Self {
            layout,
            trophies_found: [false; GOLDEN_TROPHY_COUNT],
            rings_cleared: [false; STUNT_RING_COUNT],
            secrets_discovered: [false; SECRET_SITE_COUNT],
            secret_relics_found: [false; SECRET_SITE_COUNT],
            challenge_medals: [MedalTier::None; CHALLENGE_COUNT],
            race_records: [RaceRecord::default(); RACE_COUNT],
            tasks: [TaskState::default(); TASK_COUNT],
            active: None,
            task_vehicle_dist_frac_m: 0.0,
            task_air_time_frac_secs: 0.0,
            journal_revision: 1,
            notifications: Vec::with_capacity(NOTIFICATION_QUEUE_CAPACITY),
        }
    }

    /// Returns the immutable activity placement layout.
    #[inline]
    pub fn layout(&self) -> &WorldActivitiesLayout {
        &self.layout
    }

    /// Monotonic counter incremented whenever trophy, ring, challenge, race, or task state changes.
    ///
    /// Useful for O(1) dirty checking in `ActivityJournal::refresh`.
    #[inline]
    pub fn journal_revision(&self) -> u64 {
        self.journal_revision
    }

    /// Returns `true` if any notifications are queued for `app.rs` to consume.
    #[inline]
    pub fn has_notifications(&self) -> bool {
        !self.notifications.is_empty()
    }

    /// Drains all queued [`ActivityNotification`]s without freeing the backing buffer.
    #[inline]
    pub fn drain_notifications(&mut self) -> std::vec::Drain<'_, ActivityNotification> {
        self.notifications.drain(..)
    }

    /// Returns `true` when either a Timed District Challenge or a Sprint Race is currently running.
    #[inline]
    pub fn has_active_event(&self) -> bool {
        self.active.is_some()
    }

    /// Collects the first uncollected trophy within [`TROPHY_PICKUP_RADIUS_M`] of `pos`.
    ///
    /// Prevents double-awards, emits a [`ActivityNotificationKind::TrophyFound`] notification,
    /// and advances `TrophiesFound` mischief tasks automatically.
    pub fn check_trophy_pickup(&mut self, pos: [f32; 3]) -> Option<(usize, &'static str)> {
        let radius_sq = TROPHY_PICKUP_RADIUS_M * TROPHY_PICKUP_RADIUS_M;
        let mut found: Option<(usize, usize, &'static str)> = None;
        for (idx, trophy) in self.layout.trophies.iter().enumerate() {
            if idx >= GOLDEN_TROPHY_COUNT || self.trophies_found[idx] {
                continue;
            }
            if dist_sq_3d(pos, trophy.pos) <= radius_sq {
                found = Some((idx, trophy.id, trophy.label));
                break;
            }
        }
        let (idx, id, label) = found?;
        self.trophies_found[idx] = true;
        self.bump_revision();
        self.push_notification(ActivityNotification {
            kind: ActivityNotificationKind::TrophyFound,
            title: label,
            subtitle: "Golden Ferret Trophy Collected!",
            reward_points: TROPHY_REWARD_POINTS,
        });
        self.sync_task_metric_min(
            TaskMetric::TrophiesFound,
            self.trophies_found_count() as u32,
        );
        Some((id, label))
    }

    /// Clears the first uncleared stunt ring within [`RING_PASS_RADIUS_M`] of `pos`.
    ///
    /// Prevents double-awards, emits a [`ActivityNotificationKind::StuntRingCleared`] notification,
    /// and advances any active `StuntRings` challenge plus `StuntRings` mischief tasks automatically.
    pub fn check_ring_pass(&mut self, pos: [f32; 3]) -> Option<(usize, &'static str)> {
        let radius_sq = RING_PASS_RADIUS_M * RING_PASS_RADIUS_M;
        let mut cleared: Option<(usize, usize, &'static str)> = None;
        for (idx, ring) in self.layout.rings.iter().enumerate() {
            if idx >= STUNT_RING_COUNT || self.rings_cleared[idx] {
                continue;
            }
            if dist_sq_3d(pos, ring.pos) <= radius_sq {
                cleared = Some((idx, ring.id, ring.label));
                break;
            }
        }
        let (idx, id, label) = cleared?;
        self.rings_cleared[idx] = true;
        self.bump_revision();
        self.push_notification(ActivityNotification {
            kind: ActivityNotificationKind::StuntRingCleared,
            title: label,
            subtitle: "Aerial Stunt Ring Cleared!",
            reward_points: STUNT_RING_REWARD_POINTS,
        });
        self.advance_active_challenge(ChallengeGoalKind::StuntRings, 1);
        self.sync_task_metric_min(
            TaskMetric::StuntRings,
            self.rings_cleared_count() as u32,
        );
        Some((id, label))
    }

    /// Discovers the first undiscovered secret site whose discovery trigger encloses `pos`.
    ///
    /// Returns `(id, is_cave_system)` on first discovery, increments [`Self::journal_revision`],
    /// and emits a [`ActivityNotificationKind::SecretAreaDiscovered`] notification.
    pub fn check_secret_discovery(&mut self, pos: [f32; 3]) -> Option<(SecretSiteId, bool)> {
        let mut found: Option<(usize, SecretSiteId, bool, &'static str, u32)> = None;
        for (idx, site) in self.layout.secrets.iter().enumerate() {
            if idx >= SECRET_SITE_COUNT || self.secrets_discovered[idx] {
                continue;
            }
            let r_sq = site.discovery_radius_m * site.discovery_radius_m;
            if dist_sq_3d(pos, site.discovery_pos) <= r_sq {
                let is_cave_system = site.kind == SecretSiteKind::CaveSystem;
                found = Some((
                    idx,
                    site.id,
                    is_cave_system,
                    site.name,
                    site.discovery_reward_points,
                ));
                break;
            }
        }
        let (idx, id, is_cave_system, name, reward_points) = found?;
        self.secrets_discovered[idx] = true;
        self.bump_revision();
        self.push_notification(ActivityNotification {
            kind: ActivityNotificationKind::SecretAreaDiscovered { is_cave_system },
            title: name,
            subtitle: if is_cave_system {
                "Cave System Discovered!"
            } else {
                "Secret Area Discovered!"
            },
            reward_points,
        });
        Some((id, is_cave_system))
    }

    /// Collects the first uncollected Ancient Ferret Relic within [`SECRET_RELIC_PICKUP_RADIUS_M`] of `pos`.
    ///
    /// Auto-discovers the containing secret site if not already discovered, prevents double-awards,
    /// increments [`Self::journal_revision`], and emits [`ActivityNotificationKind::SecretRelicFound`].
    pub fn check_secret_relic_pickup(&mut self, pos: [f32; 3]) -> Option<(SecretSiteId, &'static str)> {
        let radius_sq = SECRET_RELIC_PICKUP_RADIUS_M * SECRET_RELIC_PICKUP_RADIUS_M;
        let mut found: Option<(usize, SecretSiteId, &'static str, &'static str, u32)> = None;
        for (idx, site) in self.layout.secrets.iter().enumerate() {
            if idx >= SECRET_SITE_COUNT || self.secret_relics_found[idx] {
                continue;
            }
            if dist_sq_3d(pos, site.relic_pos) <= radius_sq {
                found = Some((
                    idx,
                    site.id,
                    site.relic_name,
                    site.name,
                    site.relic_reward_points,
                ));
                break;
            }
        }
        let (idx, id, relic_name, site_name, reward_points) = found?;
        self.secrets_discovered[idx] = true;
        self.secret_relics_found[idx] = true;
        self.bump_revision();
        self.push_notification(ActivityNotification {
            kind: ActivityNotificationKind::SecretRelicFound,
            title: relic_name,
            subtitle: site_name,
            reward_points,
        });
        Some((id, relic_name))
    }

    /// Checks whether `pos` passes through the currently active Sprint Race's next sequential gate.
    ///
    /// Rejects out-of-order gates strictly; advances to the next gate or completes the race on the
    /// final gate, updating best time/medal and emitting notifications.
    pub fn check_race_gate(&mut self, pos: [f32; 3]) -> Option<RaceGateOutcome> {
        let ActiveEventState::Race(state) = self.active? else {
            return None;
        };
        let (race_id, title, subtitle, base_reward, total_gates, elapsed_secs, medal) = {
            let race = self.layout.races.get(state.idx)?;
            let gate = race.gates.get(state.next_gate_idx)?;
            let radius_sq = gate.radius_m * gate.radius_m;
            if dist_sq_3d(pos, gate.pos) > radius_sq {
                return None;
            }
            let elapsed = state.elapsed_secs.max(0.0);
            (
                race.id,
                race.title,
                race.subtitle,
                race.reward_points,
                race.gates.len(),
                elapsed,
                medal_for_race(elapsed, race),
            )
        };

        let cleared_idx = state.next_gate_idx;
        let next_idx = cleared_idx + 1;

        if next_idx < total_gates {
            self.active = Some(ActiveEventState::Race(ActiveRaceState {
                idx: state.idx,
                next_gate_idx: next_idx,
                elapsed_secs: state.elapsed_secs,
            }));
            self.push_notification(ActivityNotification {
                kind: ActivityNotificationKind::RaceGatePassed {
                    gate_index: cleared_idx,
                    total_gates,
                },
                title,
                subtitle: "Checkpoint Cleared!",
                reward_points: 0,
            });
            return Some(RaceGateOutcome::GatePassed {
                race_id,
                gate_index: cleared_idx,
                total_gates,
            });
        }

        // Final gate passed: complete the race.
        let elapsed_ms = (elapsed_secs * 1000.0).round().max(0.0) as u32;

        let record = &mut self.race_records[state.idx];
        let old_medal = record.medal();
        let is_first_finish = !old_medal.is_earned();
        let improved_medal = medal.rank() > old_medal.rank();
        let is_new_best = match record.best_time_secs {
            Some(prev) => elapsed_secs < prev,
            None => true,
        };
        if is_new_best {
            record.best_time_secs = Some(elapsed_secs);
        }
        if improved_medal {
            record.best_medal = Some(medal);
        }

        let reward_points = if is_first_finish {
            base_reward
        } else if improved_medal {
            base_reward / 2
        } else {
            0
        };

        self.active = None;
        self.bump_revision();
        self.push_notification(ActivityNotification {
            kind: ActivityNotificationKind::RaceCompleted {
                medal,
                elapsed_ms,
                is_new_best,
            },
            title,
            subtitle,
            reward_points,
        });
        self.sync_task_metric_min(
            TaskMetric::RacesCompleted,
            self.races_completed_count() as u32,
        );
        self.sync_task_metric_min(TaskMetric::GoldMedals, self.gold_medals_count() as u32);

        Some(RaceGateOutcome::RaceFinished {
            race_id,
            title,
            elapsed_secs,
            medal,
            reward_points,
            is_new_best,
        })
    }

    /// Returns the closest Challenge beacon or Sprint Race start gate within `max_dist_m`.
    ///
    /// Returns `None` while any challenge or race is active (preventing accidental `[E]` restarts).
    /// Completed challenges and races remain interactable so players can replay for Gold medals.
    pub fn nearest_interactable(
        &self,
        pos: [f32; 3],
        max_dist_m: f32,
    ) -> Option<NearestInteractable> {
        if self.active.is_some() || max_dist_m < 0.0 {
            return None;
        }
        let mut best_sq = max_dist_m * max_dist_m;
        let mut best: Option<NearestInteractable> = None;

        for (idx, ch) in self.layout.challenges.iter().enumerate() {
            let d_sq = dist_sq_3d(pos, ch.pos);
            if d_sq <= best_sq {
                best_sq = d_sq;
                best = Some(NearestInteractable {
                    kind: InteractableKind::Challenge(idx),
                    title: ch.title,
                    subtitle: ch.subtitle,
                    pos: ch.pos,
                    dist_m: d_sq.sqrt(),
                    best_medal: self.challenge_medal(idx),
                });
            }
        }

        for (idx, race) in self.layout.races.iter().enumerate() {
            let d_sq = dist_sq_3d(pos, race.start_pos);
            if d_sq <= best_sq {
                best_sq = d_sq;
                best = Some(NearestInteractable {
                    kind: InteractableKind::Race(idx),
                    title: race.title,
                    subtitle: race.subtitle,
                    pos: race.start_pos,
                    dist_m: d_sq.sqrt(),
                    best_medal: self.race_medal(idx),
                });
            }
        }

        best
    }

    /// Starts (or replays) the Timed District Challenge at `idx`.
    pub fn start_challenge(&mut self, idx: usize) -> Option<&ChallengeSpec> {
        if idx >= self.layout.challenges.len() || idx >= CHALLENGE_COUNT {
            return None;
        }
        let spec = self.layout.challenges[idx];
        self.active = Some(ActiveEventState::Challenge(ActiveChallengeState {
            idx,
            progress: 0,
            remaining_secs: spec.duration_secs,
            frac_accum: 0.0,
        }));
        self.push_notification(ActivityNotification {
            kind: ActivityNotificationKind::ChallengeStarted,
            title: spec.title,
            subtitle: spec.subtitle,
            reward_points: 0,
        });
        self.layout.challenges.get(idx)
    }

    /// Starts (or replays) the Timed Sprint Checkpoint Race at `idx`.
    pub fn start_race(&mut self, idx: usize) -> Option<&RaceSpec> {
        if idx >= self.layout.races.len() || idx >= RACE_COUNT {
            return None;
        }
        let title = self.layout.races[idx].title;
        let subtitle = self.layout.races[idx].subtitle;
        self.active = Some(ActiveEventState::Race(ActiveRaceState {
            idx,
            next_gate_idx: 0,
            elapsed_secs: 0.0,
        }));
        self.push_notification(ActivityNotification {
            kind: ActivityNotificationKind::RaceStarted,
            title,
            subtitle,
            reward_points: 0,
        });
        self.layout.races.get(idx)
    }

    /// Cancels whichever Timed Challenge or Sprint Race is currently active, returning its title.
    pub fn cancel_active(&mut self) -> Option<&'static str> {
        let active = self.active.take()?;
        match active {
            ActiveEventState::Challenge(state) => {
                let title = self.layout.challenges.get(state.idx)?.title;
                self.push_notification(ActivityNotification {
                    kind: ActivityNotificationKind::ChallengeCancelled,
                    title,
                    subtitle: "Challenge Cancelled",
                    reward_points: 0,
                });
                Some(title)
            }
            ActiveEventState::Race(state) => {
                let title = self.layout.races.get(state.idx)?.title;
                self.push_notification(ActivityNotification {
                    kind: ActivityNotificationKind::RaceCancelled,
                    title,
                    subtitle: "Sprint Race Cancelled",
                    reward_points: 0,
                });
                Some(title)
            }
        }
    }

    /// Advances the active timed challenge or sprint race timer by `dt` seconds.
    ///
    /// Returns the expired event's title when a timeout occurs this step.
    pub fn update(&mut self, dt: f32) -> Option<&'static str> {
        let dt_clamped = dt.max(0.0);
        match self.active? {
            ActiveEventState::Challenge(mut state) => {
                state.remaining_secs -= dt_clamped;
                if state.remaining_secs <= 0.0 {
                    self.active = None;
                    let title = self.layout.challenges.get(state.idx)?.title;
                    self.push_notification(ActivityNotification {
                        kind: ActivityNotificationKind::ChallengeExpired,
                        title,
                        subtitle: "Time Up! Return to beacon to retry.",
                        reward_points: 0,
                    });
                    return Some(title);
                }
                self.active = Some(ActiveEventState::Challenge(state));
                None
            }
            ActiveEventState::Race(mut state) => {
                state.elapsed_secs += dt_clamped;
                let (title, limit) = {
                    let spec = self.layout.races.get(state.idx)?;
                    (spec.title, spec.time_limit_secs)
                };
                if state.elapsed_secs >= limit {
                    self.active = None;
                    self.push_notification(ActivityNotification {
                        kind: ActivityNotificationKind::RaceExpired,
                        title,
                        subtitle: "Race Time Up! Return to start to retry.",
                        reward_points: 0,
                    });
                    return Some(title);
                }
                self.active = Some(ActiveEventState::Race(state));
                None
            }
        }
    }

    // ---- Gameplay event ingestion ----

    /// Records chaos points gained during gameplay; returns count of emitted notifications.
    pub fn on_chaos_points(&mut self, points: u32) -> usize {
        if points == 0 {
            return 0;
        }
        let before = self.notifications.len();
        self.advance_active_challenge(ChallengeGoalKind::ChaosPoints, points);
        self.add_task_metric(TaskMetric::ChaosPoints, points);
        self.notifications.len().saturating_sub(before)
    }

    /// Records `count` physics prop impacts; returns count of emitted notifications.
    pub fn on_prop_impact(&mut self, count: u32) -> usize {
        if count == 0 {
            return 0;
        }
        let before = self.notifications.len();
        self.advance_active_challenge(ChallengeGoalKind::PropImpacts, count);
        self.add_task_metric(TaskMetric::PropImpacts, count);
        self.notifications.len().saturating_sub(before)
    }

    /// Records `count` NPC ragdolls triggered; returns count of emitted notifications.
    pub fn on_ragdoll(&mut self, count: u32) -> usize {
        if count == 0 {
            return 0;
        }
        let before = self.notifications.len();
        self.advance_active_challenge(ChallengeGoalKind::Ragdolls, count);
        self.add_task_metric(TaskMetric::Ragdolls, count);
        self.notifications.len().saturating_sub(before)
    }

    /// Records a ferret dook burst; returns count of emitted notifications.
    pub fn on_dook_burst(&mut self) -> usize {
        let before = self.notifications.len();
        self.advance_active_challenge(ChallengeGoalKind::DookBursts, 1);
        self.add_task_metric(TaskMetric::DookBursts, 1);
        self.notifications.len().saturating_sub(before)
    }

    /// Records a stolen item delivered to a Hoard Den; returns count of emitted notifications.
    pub fn on_hoard_delivery(&mut self) -> usize {
        let before = self.notifications.len();
        self.advance_active_challenge(ChallengeGoalKind::HoardDeliveries, 1);
        self.add_task_metric(TaskMetric::HoardDeliveries, 1);
        self.notifications.len().saturating_sub(before)
    }

    /// Records a newly discovered Hero Chaos Zone landmark; returns count of emitted notifications.
    pub fn on_landmark_discovered(&mut self) -> usize {
        let before = self.notifications.len();
        self.add_task_metric(TaskMetric::LandmarksDiscovered, 1);
        self.notifications.len().saturating_sub(before)
    }

    /// Records a triggered landmark gag; returns count of emitted notifications.
    pub fn on_gag_triggered(&mut self) -> usize {
        let before = self.notifications.len();
        self.add_task_metric(TaskMetric::GagsTriggered, 1);
        self.notifications.len().saturating_sub(before)
    }

    /// Records mounting a vehicle; returns count of emitted notifications.
    pub fn on_vehicle_mounted(&mut self) -> usize {
        let before = self.notifications.len();
        self.add_task_metric(TaskMetric::VehiclesMounted, 1);
        self.notifications.len().saturating_sub(before)
    }

    /// Records vehicle travel distance in meters (accumulates fractional meters across 60 Hz ticks).
    pub fn on_vehicle_distance(&mut self, dist_m: f32) -> usize {
        if !dist_m.is_finite() || dist_m <= 0.0 {
            return 0;
        }
        let before = self.notifications.len();

        // Accumulate challenge distance independently so active challenges start cleanly at 0.
        let mut challenge_whole_m = 0_u32;
        if let Some(ActiveEventState::Challenge(mut state)) = self.active {
            if self
                .layout
                .challenges
                .get(state.idx)
                .is_some_and(|c| c.goal == ChallengeGoalKind::VehicleDistanceM)
            {
                state.frac_accum += dist_m;
                let whole_m = state.frac_accum.floor() as u32;
                if whole_m > 0 {
                    state.frac_accum -= whole_m as f32;
                    challenge_whole_m = whole_m;
                }
                self.active = Some(ActiveEventState::Challenge(state));
            }
        }
        if challenge_whole_m > 0 {
            self.advance_active_challenge(ChallengeGoalKind::VehicleDistanceM, challenge_whole_m);
        }

        self.task_vehicle_dist_frac_m += dist_m;
        let whole_task_m = self.task_vehicle_dist_frac_m.floor() as u32;
        if whole_task_m > 0 {
            self.task_vehicle_dist_frac_m -= whole_task_m as f32;
            self.add_task_metric(TaskMetric::VehicleDistanceM, whole_task_m);
        }

        self.notifications.len().saturating_sub(before)
    }

    /// Records equipping or toggling a ferret gear item; returns count of emitted notifications.
    pub fn on_gear_toggled(&mut self) -> usize {
        let before = self.notifications.len();
        self.add_task_metric(TaskMetric::GearToggled, 1);
        self.notifications.len().saturating_sub(before)
    }

    /// Records airborne ferret time in seconds (accumulates fractional seconds into `0.1 s` units).
    pub fn on_air_time(&mut self, dt_secs: f32) -> usize {
        if !dt_secs.is_finite() || dt_secs <= 0.0 {
            return 0;
        }
        let before = self.notifications.len();

        let mut challenge_decisecs = 0_u32;
        if let Some(ActiveEventState::Challenge(mut state)) = self.active {
            if self
                .layout
                .challenges
                .get(state.idx)
                .is_some_and(|c| c.goal == ChallengeGoalKind::AirTimeDecisecs)
            {
                state.frac_accum += dt_secs;
                let decisecs = (state.frac_accum * 10.0).floor() as u32;
                if decisecs > 0 {
                    state.frac_accum -= decisecs as f32 * 0.1;
                    challenge_decisecs = decisecs;
                }
                self.active = Some(ActiveEventState::Challenge(state));
            }
        }
        if challenge_decisecs > 0 {
            self.advance_active_challenge(ChallengeGoalKind::AirTimeDecisecs, challenge_decisecs);
        }

        self.task_air_time_frac_secs += dt_secs;
        let task_decisecs = (self.task_air_time_frac_secs * 10.0).floor() as u32;
        if task_decisecs > 0 {
            self.task_air_time_frac_secs -= task_decisecs as f32 * 0.1;
            self.add_task_metric(TaskMetric::AirTimeDecisecs, task_decisecs);
        }

        self.notifications.len().saturating_sub(before)
    }

    /// Records the current chaos combo multiplier (tracked as a high-water mark in tenths).
    pub fn on_combo_mult(&mut self, mult: f32) -> usize {
        if !mult.is_finite() || mult <= 0.0 {
            return 0;
        }
        let before = self.notifications.len();
        let tenths = (mult * 10.0).round().max(0.0) as u32;
        self.add_task_metric(TaskMetric::PeakComboTenths, tenths);
        self.notifications.len().saturating_sub(before)
    }

    /// Direct hook to record a cleared stunt ring when not routed through [`Self::check_ring_pass`].
    pub fn on_ring_cleared(&mut self) -> usize {
        let before = self.notifications.len();
        self.advance_active_challenge(ChallengeGoalKind::StuntRings, 1);
        self.add_task_metric(TaskMetric::StuntRings, 1);
        self.notifications.len().saturating_sub(before)
    }

    /// Direct hook to record a found trophy when not routed through [`Self::check_trophy_pickup`].
    pub fn on_trophy_found(&mut self) -> usize {
        let before = self.notifications.len();
        self.add_task_metric(TaskMetric::TrophiesFound, 1);
        self.notifications.len().saturating_sub(before)
    }

    // ---- Read-only status & view getters ----

    /// Returns `true` if Golden Ferret Trophy `idx` has been collected.
    #[inline]
    pub fn is_trophy_found(&self, idx: usize) -> bool {
        self.trophies_found.get(idx).copied().unwrap_or(false)
    }

    /// Number of Golden Ferret Trophies collected so far (`0..=GOLDEN_TROPHY_COUNT`).
    #[inline]
    pub fn trophies_found_count(&self) -> usize {
        self.trophies_found.iter().filter(|&&f| f).count()
    }

    /// Returns `true` if Aerial Stunt Ring `idx` has been cleared.
    #[inline]
    pub fn is_ring_cleared(&self, idx: usize) -> bool {
        self.rings_cleared.get(idx).copied().unwrap_or(false)
    }

    /// Number of Aerial Stunt Rings cleared so far (`0..=STUNT_RING_COUNT`).
    #[inline]
    pub fn rings_cleared_count(&self) -> usize {
        self.rings_cleared.iter().filter(|&&c| c).count()
    }

    /// Returns `true` if secret site `idx` has been discovered.
    #[inline]
    pub fn is_secret_discovered(&self, idx: usize) -> bool {
        self.secrets_discovered.get(idx).copied().unwrap_or(false)
    }

    /// Returns `true` if the Ancient Ferret Relic inside secret site `idx` has been collected.
    #[inline]
    pub fn is_secret_relic_found(&self, idx: usize) -> bool {
        self.secret_relics_found.get(idx).copied().unwrap_or(false)
    }

    /// Number of secret sites (caves + secret areas) discovered so far (`0..=SECRET_SITE_COUNT`).
    #[inline]
    pub fn secrets_discovered_count(&self) -> usize {
        self.secrets_discovered.iter().filter(|&&d| d).count()
    }

    /// Number of multi-chamber `CaveSystem`s discovered so far (`0..=CAVE_SYSTEM_COUNT`).
    #[inline]
    pub fn cave_systems_discovered_count(&self) -> usize {
        self.layout
            .secrets
            .iter()
            .enumerate()
            .filter(|(idx, site)| {
                site.kind == SecretSiteKind::CaveSystem && self.is_secret_discovered(*idx)
            })
            .count()
    }

    /// Number of Ancient Ferret Relics collected so far (`0..=SECRET_SITE_COUNT`).
    #[inline]
    pub fn secret_relics_found_count(&self) -> usize {
        self.secret_relics_found.iter().filter(|&&f| f).count()
    }

    /// Copyable read-only status snapshot for secret site `idx`.
    pub fn secret_status(&self, idx: usize) -> Option<SecretStatusView> {
        let site = self.layout.secrets.get(idx)?;
        Some(SecretStatusView {
            id: site.id,
            kind: site.kind,
            district: site.district,
            name: site.name,
            short_name: site.short_name,
            clue: site.clue,
            lore: site.lore,
            relic_name: site.relic_name,
            discovered: self.is_secret_discovered(idx),
            relic_found: self.is_secret_relic_found(idx),
            entrance_pos: site.entrance_pos,
            fast_travel_pos: site.fast_travel_pos,
        })
    }

    /// Best [`MedalTier`] earned for Timed District Challenge `idx`.
    #[inline]
    pub fn challenge_medal(&self, idx: usize) -> MedalTier {
        self.challenge_medals
            .get(idx)
            .copied()
            .unwrap_or(MedalTier::None)
    }

    /// Returns `true` if Timed District Challenge `idx` has been completed at least once.
    #[inline]
    pub fn is_challenge_completed(&self, idx: usize) -> bool {
        self.challenge_medal(idx).is_earned()
    }

    /// Returns `true` if Timed District Challenge `idx` is currently running.
    #[inline]
    pub fn is_challenge_active(&self, idx: usize) -> bool {
        matches!(self.active, Some(ActiveEventState::Challenge(s)) if s.idx == idx)
    }

    /// Number of unique Timed District Challenges completed (`0..=CHALLENGE_COUNT`).
    #[inline]
    pub fn challenges_completed_count(&self) -> usize {
        self.challenge_medals
            .iter()
            .filter(|m| m.is_earned())
            .count()
    }

    /// Read-only status view for Timed District Challenge `idx`.
    pub fn challenge_view(&self, idx: usize) -> Option<ChallengeStatusView> {
        let spec = self.layout.challenges.get(idx)?;
        let best_medal = self.challenge_medal(idx);
        Some(ChallengeStatusView {
            id: spec.id,
            title: spec.title,
            subtitle: spec.subtitle,
            district: spec.district,
            pos: spec.pos,
            goal: spec.goal,
            target: spec.target,
            duration_secs: spec.duration_secs,
            reward_points: spec.reward_points,
            best_medal,
            completed: best_medal.is_earned(),
            active: self.is_challenge_active(idx),
        })
    }

    /// Read-only view of the currently active Timed District Challenge, if any.
    pub fn active_challenge(&self) -> Option<ActiveChallengeView> {
        let ActiveEventState::Challenge(state) = self.active? else {
            return None;
        };
        let spec = self.layout.challenges.get(state.idx)?;
        Some(ActiveChallengeView {
            id: spec.id,
            title: spec.title,
            subtitle: spec.subtitle,
            district: spec.district,
            goal: spec.goal,
            progress: state.progress,
            target: spec.target,
            remaining_secs: state.remaining_secs.max(0.0),
            duration_secs: spec.duration_secs,
        })
    }

    /// Best [`MedalTier`] earned for Sprint Checkpoint Race `idx`.
    #[inline]
    pub fn race_medal(&self, idx: usize) -> MedalTier {
        self.race_records
            .get(idx)
            .map_or(MedalTier::None, RaceRecord::medal)
    }

    /// Fastest finish time (seconds) recorded for Sprint Checkpoint Race `idx`, if completed.
    #[inline]
    pub fn race_best_time_secs(&self, idx: usize) -> Option<f32> {
        self.race_records.get(idx).and_then(|r| r.best_time_secs)
    }

    /// Returns `true` if Sprint Checkpoint Race `idx` has been finished at least once.
    #[inline]
    pub fn is_race_completed(&self, idx: usize) -> bool {
        self.race_medal(idx).is_earned()
    }

    /// Returns `true` if Sprint Checkpoint Race `idx` is currently running.
    #[inline]
    pub fn is_race_active(&self, idx: usize) -> bool {
        matches!(self.active, Some(ActiveEventState::Race(s)) if s.idx == idx)
    }

    /// Number of unique Sprint Checkpoint Races completed (`0..=RACE_COUNT`).
    #[inline]
    pub fn races_completed_count(&self) -> usize {
        self.race_records
            .iter()
            .filter(|r| r.medal().is_earned())
            .count()
    }

    /// Read-only status view for Sprint Checkpoint Race `idx`.
    pub fn race_view(&self, idx: usize) -> Option<RaceStatusView> {
        let spec = self.layout.races.get(idx)?;
        let best_medal = self.race_medal(idx);
        Some(RaceStatusView {
            id: spec.id,
            title: spec.title,
            subtitle: spec.subtitle,
            district: spec.district,
            start_pos: spec.start_pos,
            gate_count: spec.gates.len(),
            gold_par_secs: spec.gold_par_secs,
            silver_par_secs: spec.silver_par_secs,
            bronze_par_secs: spec.bronze_par_secs,
            time_limit_secs: spec.time_limit_secs,
            reward_points: spec.reward_points,
            best_medal,
            best_time_secs: self.race_best_time_secs(idx),
            completed: best_medal.is_earned(),
            active: self.is_race_active(idx),
        })
    }

    /// Read-only view of the currently active Sprint Checkpoint Race (with next & preview gate).
    pub fn active_race(&self) -> Option<ActiveRaceView> {
        let ActiveEventState::Race(state) = self.active? else {
            return None;
        };
        let spec = self.layout.races.get(state.idx)?;
        let next_gate = spec.gates.get(state.next_gate_idx)?;
        let preview_gate = spec.gates.get(state.next_gate_idx + 1);
        Some(ActiveRaceView {
            id: spec.id,
            title: spec.title,
            subtitle: spec.subtitle,
            district: spec.district,
            next_gate_index: state.next_gate_idx,
            total_gates: spec.gates.len(),
            next_gate_pos: next_gate.pos,
            next_gate_yaw_rad: next_gate.yaw_rad,
            preview_gate_pos: preview_gate.map(|g| g.pos),
            preview_gate_yaw_rad: preview_gate.map(|g| g.yaw_rad),
            elapsed_secs: state.elapsed_secs.max(0.0),
            remaining_secs: (spec.time_limit_secs - state.elapsed_secs).max(0.0),
            time_limit_secs: spec.time_limit_secs,
            gold_par_secs: spec.gold_par_secs,
            silver_par_secs: spec.silver_par_secs,
        })
    }

    /// Total Gold medals earned across all Timed District Challenges and Sprint Checkpoint Races.
    #[inline]
    pub fn gold_medals_count(&self) -> usize {
        let ch_gold = self
            .challenge_medals
            .iter()
            .filter(|&&m| m == MedalTier::Gold)
            .count();
        let race_gold = self
            .race_records
            .iter()
            .filter(|r| r.medal() == MedalTier::Gold)
            .count();
        ch_gold + race_gold
    }

    /// Number of persistent Island Mischief Tasks completed (`0..=TASK_COUNT`).
    #[inline]
    pub fn tasks_completed_count(&self) -> usize {
        self.tasks.iter().filter(|t| t.completed).count()
    }

    /// Read-only view of persistent Island Mischief Task `idx`.
    pub fn task_view(&self, idx: usize) -> Option<TaskView> {
        let spec = *TASK_SPECS.get(idx)?;
        let state = *self.tasks.get(idx)?;
        Some(TaskView::from_spec(spec, state.progress, state.completed))
    }

    /// Returns all 24 Island Mischief Tasks as a zero-allocation stack array.
    pub fn all_task_views(&self) -> [TaskView; TASK_COUNT] {
        let mut out = [TaskView::empty(); TASK_COUNT];
        for i in 0..TASK_COUNT {
            out[i] = TaskView::from_spec(TASK_SPECS[i], self.tasks[i].progress, self.tasks[i].completed);
        }
        out
    }

    /// Selects up to `limit.min(MAX_PINNED_TASKS)` incomplete tasks for the compact HUD.
    ///
    /// Prioritizes in-progress tasks closest to completion, then fills remaining slots with
    /// fresh tasks from distinct categories for visual variety. Zero heap allocations.
    pub fn pinned_tasks(&self, limit: usize) -> PinnedTasks {
        let cap = limit.min(MAX_PINNED_TASKS);
        let mut pinned = PinnedTasks::new();
        if cap == 0 {
            return pinned;
        }

        let mut picked = [false; TASK_COUNT];
        let mut used_cats = [false; 6];

        // Pass 1: Incomplete tasks with progress > 0, highest completion ratio first.
        while pinned.len() < cap {
            let mut best_idx: Option<usize> = None;
            let mut best_ratio = -1.0_f32;
            for i in 0..TASK_COUNT {
                if picked[i] || self.tasks[i].completed || self.tasks[i].progress == 0 {
                    continue;
                }
                let ratio = self.tasks[i].progress as f32 / TASK_SPECS[i].target as f32;
                if ratio > best_ratio {
                    best_ratio = ratio;
                    best_idx = Some(i);
                }
            }
            let Some(idx) = best_idx else {
                break;
            };
            picked[idx] = true;
            used_cats[TASK_SPECS[idx].category as usize] = true;
            pinned.push(TaskView::from_spec(
                TASK_SPECS[idx],
                self.tasks[idx].progress,
                false,
            ));
        }

        // Pass 2: Distinct-category incomplete tasks first so the HUD shows varied mischief goals.
        while pinned.len() < cap {
            let mut chosen: Option<usize> = None;
            for cat in TaskCategory::ALL {
                if used_cats[cat as usize] {
                    continue;
                }
                for i in 0..TASK_COUNT {
                    if !picked[i] && !self.tasks[i].completed && TASK_SPECS[i].category == cat {
                        chosen = Some(i);
                        break;
                    }
                }
                if chosen.is_some() {
                    break;
                }
            }
            let Some(idx) = chosen else {
                break;
            };
            picked[idx] = true;
            used_cats[TASK_SPECS[idx].category as usize] = true;
            pinned.push(TaskView::from_spec(
                TASK_SPECS[idx],
                self.tasks[idx].progress,
                false,
            ));
        }

        // Pass 3: Any remaining incomplete task if fewer distinct categories remain.
        for i in 0..TASK_COUNT {
            if pinned.len() >= cap {
                break;
            }
            if !picked[i] && !self.tasks[i].completed {
                picked[i] = true;
                pinned.push(TaskView::from_spec(
                    TASK_SPECS[i],
                    self.tasks[i].progress,
                    false,
                ));
            }
        }

        pinned
    }

    /// Resets all trophies, stunt rings, secrets, medals, races, tasks, and active event state.
    pub fn reset(&mut self) {
        self.trophies_found = [false; GOLDEN_TROPHY_COUNT];
        self.rings_cleared = [false; STUNT_RING_COUNT];
        self.secrets_discovered = [false; SECRET_SITE_COUNT];
        self.secret_relics_found = [false; SECRET_SITE_COUNT];
        self.challenge_medals = [MedalTier::None; CHALLENGE_COUNT];
        self.race_records = [RaceRecord::default(); RACE_COUNT];
        self.tasks = [TaskState::default(); TASK_COUNT];
        self.active = None;
        self.task_vehicle_dist_frac_m = 0.0;
        self.task_air_time_frac_secs = 0.0;
        self.notifications.clear();
        self.bump_revision();
    }

    /// Snapshots all persistent activity progress for multi-slot saving.
    pub fn to_save_data(&self) -> ActivitySaveData {
        let mut challenge_medals = [0_u8; CHALLENGE_COUNT];
        for (dst, src) in challenge_medals.iter_mut().zip(self.challenge_medals.iter()) {
            *dst = src.rank();
        }
        let mut race_medals = [0_u8; RACE_COUNT];
        let mut race_best_times_secs = [None; RACE_COUNT];
        for idx in 0..RACE_COUNT {
            race_medals[idx] = self.race_records[idx].medal().rank();
            race_best_times_secs[idx] = self.race_records[idx].best_time_secs;
        }
        let mut task_progress = [0_u32; TASK_COUNT];
        let mut task_completed = [false; TASK_COUNT];
        for idx in 0..TASK_COUNT {
            task_progress[idx] = self.tasks[idx].progress;
            task_completed[idx] = self.tasks[idx].completed;
        }
        ActivitySaveData {
            trophies_found: self.trophies_found,
            rings_cleared: self.rings_cleared,
            secrets_discovered: self.secrets_discovered,
            secret_relics_found: self.secret_relics_found,
            challenge_medals,
            race_medals,
            race_best_times_secs,
            task_progress,
            task_completed,
        }
    }

    /// Restores persistent activity progress from a save snapshot and clears active event timers.
    pub fn apply_save_data(&mut self, data: &ActivitySaveData) {
        self.trophies_found = data.trophies_found;
        self.rings_cleared = data.rings_cleared;
        self.secrets_discovered = data.secrets_discovered;
        self.secret_relics_found = data.secret_relics_found;
        for (dst, &rank) in self.challenge_medals.iter_mut().zip(data.challenge_medals.iter()) {
            *dst = MedalTier::from_rank(rank);
        }
        for idx in 0..RACE_COUNT {
            let medal = MedalTier::from_rank(data.race_medals[idx]);
            self.race_records[idx] = RaceRecord {
                best_medal: medal.is_earned().then_some(medal),
                best_time_secs: data.race_best_times_secs[idx]
                    .filter(|t| t.is_finite() && *t >= 0.0),
            };
        }
        for idx in 0..TASK_COUNT {
            self.tasks[idx] = TaskState {
                progress: data.task_progress[idx],
                completed: data.task_completed[idx],
            };
        }
        self.active = None;
        self.task_vehicle_dist_frac_m = 0.0;
        self.task_air_time_frac_secs = 0.0;
        self.notifications.clear();
        self.bump_revision();
    }

    // ---- Internal helpers ----

    #[inline]
    fn bump_revision(&mut self) {
        self.journal_revision = self.journal_revision.wrapping_add(1);
    }

    #[inline]
    fn push_notification(&mut self, notif: ActivityNotification) {
        if self.notifications.len() < NOTIFICATION_QUEUE_CAPACITY {
            self.notifications.push(notif);
        }
    }

    fn advance_active_challenge(&mut self, goal: ChallengeGoalKind, delta: u32) {
        if delta == 0 {
            return;
        }
        let Some(ActiveEventState::Challenge(mut state)) = self.active else {
            return;
        };
        let Some(&spec) = self.layout.challenges.get(state.idx) else {
            return;
        };
        if spec.goal != goal {
            return;
        }
        state.progress = state.progress.saturating_add(delta).min(spec.target);
        if state.progress < spec.target {
            self.active = Some(ActiveEventState::Challenge(state));
            return;
        }

        // Challenge completed!
        let medal = medal_for_challenge(state.remaining_secs, spec.duration_secs);
        let old_medal = self.challenge_medals[state.idx];
        let is_first = !old_medal.is_earned();
        let improved_medal = medal.rank() > old_medal.rank();
        if improved_medal {
            self.challenge_medals[state.idx] = medal;
        }
        let reward_points = if is_first {
            spec.reward_points
        } else if improved_medal {
            spec.reward_points / 2
        } else {
            0
        };

        self.active = None;
        self.bump_revision();
        self.push_notification(ActivityNotification {
            kind: ActivityNotificationKind::ChallengeCompleted {
                medal,
                improved_medal,
            },
            title: spec.title,
            subtitle: spec.subtitle,
            reward_points,
        });
        self.sync_task_metric_min(
            TaskMetric::ChallengesCompleted,
            self.challenges_completed_count() as u32,
        );
        self.sync_task_metric_min(TaskMetric::GoldMedals, self.gold_medals_count() as u32);
    }

    fn add_task_metric(&mut self, metric: TaskMetric, amount: u32) {
        if amount == 0 {
            return;
        }
        let mut changed = false;
        let high_water = metric.is_high_water_mark();
        for i in 0..TASK_COUNT {
            let spec = TASK_SPECS[i];
            if spec.metric != metric || self.tasks[i].completed {
                continue;
            }
            let prev = self.tasks[i].progress;
            let next = if high_water {
                prev.max(amount).min(spec.target)
            } else {
                prev.saturating_add(amount).min(spec.target)
            };
            if next != prev {
                self.tasks[i].progress = next;
                changed = true;
            }
            if self.tasks[i].progress >= spec.target {
                self.tasks[i].completed = true;
                changed = true;
                self.push_notification(ActivityNotification {
                    kind: ActivityNotificationKind::TaskCompleted {
                        category: spec.category,
                    },
                    title: spec.title,
                    subtitle: spec.description,
                    reward_points: spec.reward_points,
                });
            }
        }
        if changed {
            self.bump_revision();
        }
    }

    fn sync_task_metric_min(&mut self, metric: TaskMetric, absolute_value: u32) {
        let mut changed = false;
        for i in 0..TASK_COUNT {
            let spec = TASK_SPECS[i];
            if spec.metric != metric || self.tasks[i].completed {
                continue;
            }
            let target_val = absolute_value.min(spec.target);
            if target_val > self.tasks[i].progress {
                self.tasks[i].progress = target_val;
                changed = true;
            }
            if self.tasks[i].progress >= spec.target {
                self.tasks[i].completed = true;
                changed = true;
                self.push_notification(ActivityNotification {
                    kind: ActivityNotificationKind::TaskCompleted {
                        category: spec.category,
                    },
                    title: spec.title,
                    subtitle: spec.description,
                    reward_points: spec.reward_points,
                });
            }
        }
        if changed {
            self.bump_revision();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::activities::compute_world_activities;
    use crate::world::map::IslandMap;
    use std::collections::HashSet;

    fn make_tracker() -> ActivityTracker {
        let map = IslandMap::new();
        let layout = compute_world_activities(&map);
        ActivityTracker::new(layout)
    }

    #[test]
    fn layout_is_deterministic_with_expected_counts() {
        let map = IslandMap::new();
        let a = compute_world_activities(&map);
        let b = compute_world_activities(&map);
        assert_eq!(a, b);
        assert_eq!(a.trophies.len(), GOLDEN_TROPHY_COUNT);
        assert_eq!(a.rings.len(), STUNT_RING_COUNT);
        assert_eq!(a.challenges.len(), CHALLENGE_COUNT);
        assert_eq!(a.races.len(), RACE_COUNT);
        assert_eq!(a.secrets.len(), SECRET_SITE_COUNT);
    }

    #[test]
    fn secret_discovery_no_double_awards_relic_auto_discovery_and_revision() {
        let mut tracker = make_tracker();
        let initial_rev = tracker.journal_revision();

        let cave = tracker.layout().secrets[0];
        assert_eq!(cave.kind, SecretSiteKind::CaveSystem);
        let area = tracker
            .layout()
            .secrets
            .iter()
            .copied()
            .find(|s| s.kind == SecretSiteKind::SecretArea)
            .unwrap();

        // Discover cave system: bumps revision, awards points, prevents double-award.
        assert_eq!(
            tracker.check_secret_discovery(cave.discovery_pos),
            Some((cave.id, true))
        );
        let rev_after_cave = tracker.journal_revision();
        assert!(rev_after_cave > initial_rev);
        assert!(tracker.is_secret_discovered(cave.id as usize));
        assert_eq!(tracker.secrets_discovered_count(), 1);
        assert_eq!(tracker.cave_systems_discovered_count(), 1);
        assert_eq!(tracker.check_secret_discovery(cave.discovery_pos), None);
        assert_eq!(tracker.journal_revision(), rev_after_cave);

        let notifs: Vec<_> = tracker.drain_notifications().collect();
        assert_eq!(notifs.len(), 1);
        assert_eq!(
            notifs[0].kind,
            ActivityNotificationKind::SecretAreaDiscovered {
                is_cave_system: true
            }
        );
        assert_eq!(notifs[0].reward_points, cave.discovery_reward_points);

        // Pick up secret area's relic directly before discovery: auto-discovers site, bumps revision, prevents double-award.
        assert!(!tracker.is_secret_discovered(area.id as usize));
        assert_eq!(
            tracker.check_secret_relic_pickup(area.relic_pos),
            Some((area.id, area.relic_name))
        );
        let rev_after_relic = tracker.journal_revision();
        assert!(rev_after_relic > rev_after_cave);
        assert!(tracker.is_secret_discovered(area.id as usize));
        assert!(tracker.is_secret_relic_found(area.id as usize));
        assert_eq!(tracker.secrets_discovered_count(), 2);
        assert_eq!(tracker.cave_systems_discovered_count(), 1);
        assert_eq!(tracker.secret_relics_found_count(), 1);
        assert_eq!(tracker.check_secret_relic_pickup(area.relic_pos), None);
        assert_eq!(tracker.check_secret_discovery(area.discovery_pos), None);
        assert_eq!(tracker.journal_revision(), rev_after_relic);

        let status = tracker.secret_status(area.id as usize).unwrap();
        assert!(status.discovered);
        assert!(status.relic_found);
        assert_eq!(status.name, area.name);
        assert_eq!(status.relic_name, area.relic_name);
        assert!(tracker.secret_status(SECRET_SITE_COUNT).is_none());

        let relic_notifs: Vec<_> = tracker.drain_notifications().collect();
        assert_eq!(relic_notifs.len(), 1);
        assert_eq!(relic_notifs[0].kind, ActivityNotificationKind::SecretRelicFound);
        assert_eq!(relic_notifs[0].reward_points, area.relic_reward_points);
        assert_eq!(relic_notifs[0].title, area.relic_name);
    }

    #[test]
    fn trophy_pickup_and_ring_pass_prevent_double_awards_and_advance_tasks() {
        let mut tracker = make_tracker();
        let t0 = tracker.layout().trophies[0];
        let r0 = tracker.layout().rings[0];

        assert_eq!(tracker.check_trophy_pickup(t0.pos), Some((t0.id, t0.label)));
        assert_eq!(tracker.check_trophy_pickup(t0.pos), None);
        assert!(tracker.is_trophy_found(t0.id));
        assert_eq!(tracker.trophies_found_count(), 1);
        assert_eq!(tracker.task_view(10).map(|t| t.progress), Some(1));

        assert_eq!(tracker.check_ring_pass(r0.pos), Some((r0.id, r0.label)));
        assert_eq!(tracker.check_ring_pass(r0.pos), None);
        assert!(tracker.is_ring_cleared(r0.id));
        assert_eq!(tracker.rings_cleared_count(), 1);
        assert_eq!(tracker.task_view(6).map(|t| t.progress), Some(1));

        let notifs: Vec<_> = tracker.drain_notifications().collect();
        assert_eq!(notifs.len(), 2);
        assert_eq!(notifs[0].kind, ActivityNotificationKind::TrophyFound);
        assert_eq!(notifs[0].reward_points, TROPHY_REWARD_POINTS);
        assert_eq!(notifs[1].kind, ActivityNotificationKind::StuntRingCleared);
        assert_eq!(notifs[1].reward_points, STUNT_RING_REWARD_POINTS);
    }

    #[test]
    fn challenge_lifecycle_medals_timeout_cancel_and_replay_upgrades() {
        let mut tracker = make_tracker();
        let ch0 = tracker.layout().challenges[0]; // PropImpacts, target 6, 60s

        // Interactable visible while idle.
        let near = tracker.nearest_interactable(ch0.pos, 10.0);
        assert_eq!(near.map(|n| n.kind), Some(InteractableKind::Challenge(0)));

        // Start hides interactable and supports timeout + retry.
        assert!(tracker.start_challenge(0).is_some());
        assert!(tracker.nearest_interactable(ch0.pos, 10.0).is_none());
        assert!(tracker.is_challenge_active(0));
        assert_eq!(tracker.update(ch0.duration_secs + 1.0), Some(ch0.title));
        assert!(tracker.active_challenge().is_none());
        assert_eq!(tracker.challenges_completed_count(), 0);

        // Start again and cancel cleanly.
        assert!(tracker.start_challenge(0).is_some());
        assert_eq!(tracker.cancel_active(), Some(ch0.title));
        assert!(!tracker.has_active_event());

        // Complete late for Bronze medal.
        assert!(tracker.start_challenge(0).is_some());
        let _ = tracker.drain_notifications();
        assert!(tracker.update(ch0.duration_secs * 0.90).is_none());
        tracker.on_dook_burst(); // Wrong goal must not advance PropImpacts challenge.
        assert_eq!(tracker.active_challenge().map(|v| v.progress), Some(0));
        tracker.on_prop_impact(ch0.target);
        assert_eq!(tracker.challenge_medal(0), MedalTier::Bronze);
        assert_eq!(tracker.challenges_completed_count(), 1);
        let notifs: Vec<_> = tracker.drain_notifications().collect();
        assert!(notifs.iter().any(|n| matches!(
            n.kind,
            ActivityNotificationKind::ChallengeCompleted {
                medal: MedalTier::Bronze,
                improved_medal: true,
            }
        ) && n.reward_points == ch0.reward_points));

        // Replay and finish fast for Gold medal upgrade (half reward bonus).
        assert!(tracker.start_challenge(0).is_some());
        let _ = tracker.drain_notifications();
        tracker.on_prop_impact(ch0.target);
        assert_eq!(tracker.challenge_medal(0), MedalTier::Gold);
        assert_eq!(tracker.gold_medals_count(), 1);
        let notifs: Vec<_> = tracker.drain_notifications().collect();
        assert!(notifs.iter().any(|n| matches!(
            n.kind,
            ActivityNotificationKind::ChallengeCompleted {
                medal: MedalTier::Gold,
                improved_medal: true,
            }
        ) && n.reward_points == ch0.reward_points / 2));

        // Replay again at same Gold medal awards 0 bonus points (no farming).
        assert!(tracker.start_challenge(0).is_some());
        let _ = tracker.drain_notifications();
        tracker.on_prop_impact(ch0.target);
        let notifs: Vec<_> = tracker.drain_notifications().collect();
        assert!(notifs.iter().any(|n| matches!(
            n.kind,
            ActivityNotificationKind::ChallengeCompleted {
                medal: MedalTier::Gold,
                improved_medal: false,
            }
        ) && n.reward_points == 0));
    }

    #[test]
    fn race_sequential_gates_timeout_cancel_retry_and_best_time() {
        let mut tracker = make_tracker();
        let race = tracker.layout().races[0].clone();

        // Start beacon appears in nearest_interactable.
        let near = tracker.nearest_interactable(race.start_pos, 10.0);
        assert_eq!(near.map(|n| n.kind), Some(InteractableKind::Race(0)));

        // Start race and verify out-of-order gate is rejected.
        assert!(tracker.start_race(0).is_some());
        assert!(tracker.is_race_active(0));
        assert!(tracker.check_race_gate(race.gates[1].pos).is_none());
        assert_eq!(
            tracker.active_race().map(|r| (r.next_gate_index, r.preview_gate_pos.is_some())),
            Some((0, true))
        );

        // Timeout clears race and allows retry.
        assert_eq!(tracker.update(race.time_limit_secs + 0.5), Some(race.title));
        assert!(tracker.active_race().is_none());
        assert_eq!(tracker.races_completed_count(), 0);

        // Cancel clears race cleanly.
        assert!(tracker.start_race(0).is_some());
        assert_eq!(tracker.cancel_active(), Some(race.title));
        assert!(tracker.active_race().is_none());

        // Complete all gates sequentially within Silver par.
        assert!(tracker.start_race(0).is_some());
        let _ = tracker.drain_notifications();
        assert!(tracker.update(race.gold_par_secs + 2.0).is_none());
        for i in 0..race.gates.len() - 1 {
            let outcome = tracker.check_race_gate(race.gates[i].pos);
            assert_eq!(
                outcome,
                Some(RaceGateOutcome::GatePassed {
                    race_id: 0,
                    gate_index: i,
                    total_gates: race.gates.len(),
                })
            );
        }
        // On last gate, preview_gate_pos must be None.
        assert_eq!(tracker.active_race().and_then(|r| r.preview_gate_pos), None);

        let finish = tracker.check_race_gate(race.gates[race.gates.len() - 1].pos);
        assert!(matches!(
            finish,
            Some(RaceGateOutcome::RaceFinished {
                race_id: 0,
                medal: MedalTier::Silver,
                is_new_best: true,
                reward_points,
                ..
            }) if reward_points == race.reward_points
        ));
        assert_eq!(tracker.race_medal(0), MedalTier::Silver);
        assert_eq!(tracker.races_completed_count(), 1);
        let first_best = tracker.race_best_time_secs(0).unwrap();

        // Retry faster for Gold medal upgrade & new personal best time.
        assert!(tracker.start_race(0).is_some());
        assert!(tracker.update(race.gold_par_secs * 0.5).is_none());
        for gate in &race.gates {
            assert!(tracker.check_race_gate(gate.pos).is_some());
        }
        assert_eq!(tracker.race_medal(0), MedalTier::Gold);
        assert!(tracker.race_best_time_secs(0).unwrap() < first_best);
    }

    #[test]
    fn fractional_air_time_and_vehicle_distance_accumulate_at_60hz() {
        let mut tracker = make_tracker();
        // Start Lookout Hangtime Leap (id 1, AirTimeDecisecs, target 35 = 3.5s)
        assert!(tracker.start_challenge(1).is_some());
        for _ in 0..216 {
            tracker.on_air_time(1.0 / 60.0);
        }
        assert!(tracker.is_challenge_completed(1));
        assert!(tracker.task_view(5).map_or(0, |t| t.progress) >= 35);

        // Start Beltway Turbo Cruise (id 9, VehicleDistanceM, target 160 m)
        assert!(tracker.start_challenge(9).is_some());
        for _ in 0..805 {
            tracker.on_vehicle_distance(0.2);
        }
        assert!(tracker.is_challenge_completed(9));
        assert!(tracker.task_view(17).map_or(0, |t| t.progress) >= 160);
    }

    #[test]
    fn mischief_tasks_complete_once_and_pinned_tasks_prioritize_progress_then_variety() {
        let mut tracker = make_tracker();

        // Initially 0 progress across all tasks: pinned_tasks(3) picks 3 distinct categories.
        let initial = tracker.pinned_tasks(3);
        assert_eq!(initial.len(), 3);
        let cats: HashSet<_> = initial.iter().map(|t| t.category).collect();
        assert_eq!(cats.len(), 3);

        // Advance Dook Shockwave (task 4, target 10) to 7/10 and Tactical Drip (task 19, target 4) to 2/4.
        for _ in 0..7 {
            tracker.on_dook_burst();
        }
        tracker.on_gear_toggled();
        tracker.on_gear_toggled();

        let pinned = tracker.pinned_tasks(3);
        assert_eq!(pinned.len(), 3);
        assert_eq!(pinned[0].id, 4); // 70% done
        assert_eq!(pinned[1].id, 19); // 50% done

        // Complete Tactical Drip (task 19); ensure one-shot completion notification & no double award.
        let _ = tracker.drain_notifications();
        tracker.on_gear_toggled();
        tracker.on_gear_toggled();
        assert!(tracker.task_view(19).is_some_and(|t| t.completed));
        assert_eq!(tracker.tasks_completed_count(), 1);
        let notifs: Vec<_> = tracker.drain_notifications().collect();
        assert_eq!(notifs.len(), 1);
        assert_eq!(
            notifs[0].kind,
            ActivityNotificationKind::TaskCompleted {
                category: TaskCategory::Gadgets
            }
        );

        // Further toggles must not re-complete task 19.
        assert_eq!(tracker.on_gear_toggled(), 0);
        assert_eq!(tracker.tasks_completed_count(), 1);

        // High-water-mark combo task (task 2, 4.0x = 40 tenths).
        tracker.on_combo_mult(2.5);
        assert_eq!(tracker.task_view(2).map(|t| t.progress), Some(25));
        tracker.on_combo_mult(1.5);
        assert_eq!(tracker.task_view(2).map(|t| t.progress), Some(25));
        tracker.on_combo_mult(4.2);
        assert!(tracker.task_view(2).is_some_and(|t| t.completed));
    }
}
