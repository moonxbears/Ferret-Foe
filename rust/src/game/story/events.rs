//! Pure-Rust bounded story event queue (Godot-free).
//! Backed by a pre-allocated `Vec<StoryEvent>` so steady-state ticks perform zero allocations.

use crate::game::story::pa_script::PaLineId;
use crate::game::story::state::{BiomeMood, ClimaxBeat, EpisodeId, ShinyKind};
use crate::world::caves::SecretSiteId;
use std::vec::Drain;

/// Pre-allocated capacity of the story event ring/buffer.
pub const STORY_EVENT_QUEUE_CAPACITY: usize = 64;

/// Camera beat modes requested by the story director (consumed by `OrbitCamera` in M2+).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CameraBeatKind {
    SoftLookAtBias,
    BiomeBloomPostcard,
    DenDepositFraming,
    DenTreehouseReveal,
    ClimaxBulletTimeOrbit,
}

/// Canonical story events emitted by trigger evaluation and progression transitions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoryEvent {
    EpisodeCompleted(EpisodeId),
    ShinyCollected(ShinyKind),
    HoardDenStageAdvanced(u8),
    BiomeShifted { episode: EpisodeId, mood: BiomeMood },
    PaLineQueued(PaLineId),
    CameraBeatRequested(CameraBeatKind),
    SecretRelicNod(SecretSiteId),
    ClimaxBeatEntered(ClimaxBeat),
    DomeConsoleShattered,
    PostGameStarted,
}

/// Fixed-capacity event queue mirroring `ActivityTracker::drain_notifications()`.
#[derive(Debug, Clone)]
pub struct StoryEventQueue {
    events: Vec<StoryEvent>,
    total_emitted: u64,
}

impl Default for StoryEventQueue {
    fn default() -> Self {
        Self::new()
    }
}

impl StoryEventQueue {
    pub fn new() -> Self {
        Self {
            events: Vec::with_capacity(STORY_EVENT_QUEUE_CAPACITY),
            total_emitted: 0,
        }
    }

    /// Push an event without reallocating past `STORY_EVENT_QUEUE_CAPACITY`.
    /// When full, drops the oldest unconsumed event so memory stays strictly bounded.
    pub fn push(&mut self, event: StoryEvent) {
        if self.events.len() == STORY_EVENT_QUEUE_CAPACITY {
            self.events.remove(0);
        }
        self.events.push(event);
        self.total_emitted = self.total_emitted.saturating_add(1);
    }

    /// Drain all queued events in FIFO order while retaining the backing allocation.
    pub fn drain_events(&mut self) -> Drain<'_, StoryEvent> {
        self.events.drain(..)
    }

    pub fn len(&self) -> usize {
        self.events.len()
    }

    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    pub fn capacity(&self) -> usize {
        self.events.capacity()
    }

    pub fn total_emitted(&self) -> u64 {
        self.total_emitted
    }

    pub fn clear(&mut self) {
        self.events.clear();
    }
}
