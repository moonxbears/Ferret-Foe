//! Story subsystem: pure-Rust config, progression state, events, PA script,
//! trigger evaluator, INI save persistence, and thin Godot `StoryRuntime` bridge.

pub mod bridge;
pub mod config;
pub mod events;
pub mod pa_script;
pub mod persistence;
pub mod state;
pub mod triggers;

#[cfg(test)]
mod tests;

pub use bridge::{StoryCliOpts, StoryRuntime};
pub use config::{
    ClueMarkVariant, FactionVariant, RelationshipVariant, STORY_CONFIG_SCHEMA_VERSION, StoryConfig,
    parse_story_config,
};
pub use events::{CameraBeatKind, STORY_EVENT_QUEUE_CAPACITY, StoryEvent, StoryEventQueue};
pub use pa_script::{
    PA_LINE_SPECS, PA_QUEUE_CAPACITY, PaLineId, PaLineSpec, PaPriority, PaQueueState,
    PaToneProfile, render_line_text,
};
pub use persistence::{
    DEFAULT_STORY_CONFIG_PATH, STORY_SAVE_PATH, delete_story_save_in_user_dir,
    deserialize_story_save, load_story_config_from_path, load_story_from_user_dir,
    save_story_to_user_dir, serialize_story_save,
};
pub use state::{
    BiomeMood, CLIMAX_BEAT_COUNT, ClimaxBeat, EPISODE_COUNT, EpisodeId, SHINY_COUNT, ShinyKind,
    StoryPhase, StoryStageJump, StoryState,
};
pub use triggers::{
    STORY_TRIGGERS, StoryPredicate, StoryTriggerEvaluator, StoryTriggerKind, StoryTriggerSpec,
    TRIGGER_COUNT, find_trigger_by_id,
};
