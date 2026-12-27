//! INI persistence for `user://story_save.cfg`: pure-Rust serializer/deserializer plus
//! thin Godot `FileAccess` helpers for save/load/delete and `story_config.cfg` loading.

use crate::game::story::config::{StoryConfig, parse_story_config};
use crate::game::story::state::{BiomeMood, EPISODE_COUNT, EpisodeId, SHINY_COUNT, StoryPhase, StoryState};
use godot::classes::file_access::ModeFlags;
use godot::classes::{FileAccess, ProjectSettings};
use godot::global::Error;
use godot::obj::Singleton;
use godot::prelude::GString;

/// Default `user://` save file path for story progression.
pub const STORY_SAVE_PATH: &str = "user://story_save.cfg";
/// Default `res://` creative-decisions config file path.
pub const DEFAULT_STORY_CONFIG_PATH: &str = "res://data/story_config.cfg";
const SAVE_SCHEMA_VERSION: u32 = 1;

fn push_kv(out: &mut String, key: &str, value: &str) {
    out.push_str(key);
    out.push_str(" = ");
    out.push_str(value);
    out.push('\n');
}

fn push_bool(out: &mut String, key: &str, value: bool) {
    push_kv(out, key, if value { "true" } else { "false" });
}

/// Serialize `StoryState` into a deterministic, human-readable INI string.
pub fn serialize_story_save(state: &StoryState) -> String {
    let mut out = String::with_capacity(512);
    out.push_str("[meta]\n");
    push_kv(&mut out, "version", &SAVE_SCHEMA_VERSION.to_string());
    out.push('\n');

    out.push_str("[state]\n");
    push_kv(&mut out, "phase", state.phase.id());
    push_kv(&mut out, "hoard_den_stage", &state.hoard_den_stage.to_string());
    push_kv(&mut out, "derailed_loops", &state.derailed_loops.to_string());
    push_bool(&mut out, "dome_console_shattered", state.dome_console_shattered);
    push_bool(&mut out, "skip_cinematics", state.skip_cinematics);
    push_kv(&mut out, "fired_triggers", &format!("0x{:x}", state.fired_triggers));
    out.push('\n');

    out.push_str("[episodes]\n");
    for ep in EpisodeId::ALL {
        let idx = ep.index();
        push_bool(&mut out, &format!("{}_completed", ep.id()), state.episodes_completed[idx]);
    }
    for ep in EpisodeId::ALL {
        let idx = ep.index();
        push_kv(&mut out, &format!("{}_mood", ep.id()), state.biome_moods[idx].id());
    }
    out.push('\n');

    out.push_str("[shinies]\n");
    for idx in 0..SHINY_COUNT {
        let ep_id = EpisodeId::ALL[idx].id();
        push_bool(&mut out, &format!("{ep_id}_collected"), state.shinies_collected[idx]);
    }
    for idx in 0..SHINY_COUNT {
        let ep_id = EpisodeId::ALL[idx].id();
        push_bool(&mut out, &format!("{ep_id}_deposited"), state.shinies_deposited[idx]);
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SaveSection {
    None,
    Meta,
    State,
    Episodes,
    Shinies,
    Unknown,
}

/// Deserialize `story_save.cfg` text without panicking, preserving valid lines, collecting
/// corrupt-line warnings, and reconciling `hoard_den_stage` to distinct deposited Shinies.
pub fn deserialize_story_save(text: &str) -> (StoryState, Vec<String>) {
    let mut state = StoryState::new_onboarding(false);
    let mut warnings = Vec::new();
    let mut section = SaveSection::None;
    let mut saved_hoard_stage: Option<u8> = None;

    for (line_idx, raw_line) in text.lines().enumerate() {
        let line_no = line_idx + 1;
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') {
            section = parse_save_section(line, line_no, &mut warnings);
            continue;
        }
        let Some((raw_key, raw_val)) = line.split_once('=') else {
            warnings.push(format!("line {line_no}: expected 'key = value'"));
            continue;
        };
        let key = raw_key.trim();
        let val = raw_val.trim();
        match section {
            SaveSection::Meta => parse_save_meta(key, val, line_no, &mut warnings),
            SaveSection::State => {
                parse_save_state(key, val, line_no, &mut state, &mut saved_hoard_stage, &mut warnings)
            }
            SaveSection::Episodes => parse_save_episodes(key, val, line_no, &mut state, &mut warnings),
            SaveSection::Shinies => parse_save_shinies(key, val, line_no, &mut state, &mut warnings),
            SaveSection::None => {
                warnings.push(format!("line {line_no}: key '{key}' outside section"));
            }
            SaveSection::Unknown => {}
        }
    }

    let reconciled = state.reconcile_hoard_den_stage();
    if let Some(saved) = saved_hoard_stage
        && saved != reconciled
    {
        warnings.push(format!(
            "reconciled hoard_den_stage from {saved} to {reconciled} based on deposited shinies"
        ));
    }
    (state, warnings)
}

fn parse_save_section(line: &str, line_no: usize, warnings: &mut Vec<String>) -> SaveSection {
    let Some(name) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) else {
        warnings.push(format!("line {line_no}: malformed section header '{line}'"));
        return SaveSection::Unknown;
    };
    match name.trim() {
        "meta" => SaveSection::Meta,
        "state" => SaveSection::State,
        "episodes" => SaveSection::Episodes,
        "shinies" => SaveSection::Shinies,
        other => {
            warnings.push(format!("line {line_no}: unknown section '[{other}]'"));
            SaveSection::Unknown
        }
    }
}

fn parse_save_meta(key: &str, val: &str, line_no: usize, warnings: &mut Vec<String>) {
    match key {
        "version" => match val.parse::<u32>() {
            Ok(v) if v == SAVE_SCHEMA_VERSION => {}
            Ok(v) => warnings.push(format!(
                "line {line_no}: save version {v} differs from {SAVE_SCHEMA_VERSION}"
            )),
            Err(_) => warnings.push(format!("line {line_no}: invalid version '{val}'")),
        },
        other => warnings.push(format!("line {line_no}: unknown meta key '{other}'")),
    }
}

fn parse_save_state(
    key: &str,
    val: &str,
    line_no: usize,
    state: &mut StoryState,
    saved_hoard_stage: &mut Option<u8>,
    warnings: &mut Vec<String>,
) {
    match key {
        "phase" => match StoryPhase::from_id(val) {
            Some(phase) => state.phase = phase,
            None => warnings.push(format!("line {line_no}: invalid phase '{val}'")),
        },
        "hoard_den_stage" => match val.parse::<u8>() {
            Ok(stage) if stage <= SHINY_COUNT as u8 => {
                *saved_hoard_stage = Some(stage);
                state.hoard_den_stage = stage;
            }
            _ => warnings.push(format!("line {line_no}: invalid hoard_den_stage '{val}'")),
        },
        "derailed_loops" => match val.parse::<u8>() {
            Ok(n) => state.derailed_loops = n,
            Err(_) => warnings.push(format!("line {line_no}: invalid derailed_loops '{val}'")),
        },
        "dome_console_shattered" => {
            assign_bool(&mut state.dome_console_shattered, key, val, line_no, warnings);
        }
        "skip_cinematics" => {
            assign_bool(&mut state.skip_cinematics, key, val, line_no, warnings);
        }
        "fired_triggers" => match parse_u128_mask(val) {
            Some(mask) => state.fired_triggers = mask,
            None => warnings.push(format!("line {line_no}: invalid fired_triggers mask '{val}'")),
        },
        other => warnings.push(format!("line {line_no}: unknown state key '{other}'")),
    }
}

fn parse_save_episodes(
    key: &str,
    val: &str,
    line_no: usize,
    state: &mut StoryState,
    warnings: &mut Vec<String>,
) {
    for idx in 0..EPISODE_COUNT {
        let ep_id = EpisodeId::ALL[idx].id();
        if let Some(prefix) = key.strip_suffix("_completed")
            && prefix == ep_id
        {
            assign_bool(&mut state.episodes_completed[idx], key, val, line_no, warnings);
            return;
        }
        if let Some(prefix) = key.strip_suffix("_mood")
            && prefix == ep_id
        {
            match BiomeMood::from_id(val) {
                Some(mood) => state.biome_moods[idx] = mood,
                None => warnings.push(format!("line {line_no}: invalid mood '{val}' for '{key}'")),
            }
            return;
        }
    }
    warnings.push(format!("line {line_no}: unknown episodes key '{key}'"));
}

fn parse_save_shinies(
    key: &str,
    val: &str,
    line_no: usize,
    state: &mut StoryState,
    warnings: &mut Vec<String>,
) {
    for idx in 0..SHINY_COUNT {
        let ep_id = EpisodeId::ALL[idx].id();
        if let Some(prefix) = key.strip_suffix("_collected")
            && prefix == ep_id
        {
            assign_bool(&mut state.shinies_collected[idx], key, val, line_no, warnings);
            return;
        }
        if let Some(prefix) = key.strip_suffix("_deposited")
            && prefix == ep_id
        {
            assign_bool(&mut state.shinies_deposited[idx], key, val, line_no, warnings);
            return;
        }
    }
    warnings.push(format!("line {line_no}: unknown shinies key '{key}'"));
}

fn assign_bool(target: &mut bool, key: &str, val: &str, line_no: usize, warnings: &mut Vec<String>) {
    match val.to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" => *target = true,
        "false" | "0" | "no" => *target = false,
        _ => warnings.push(format!("line {line_no}: invalid bool for '{key}': '{val}'")),
    }
}

fn parse_u128_mask(raw: &str) -> Option<u128> {
    if let Some(hex) = raw.strip_prefix("0x").or_else(|| raw.strip_prefix("0X")) {
        u128::from_str_radix(hex, 16).ok()
    } else {
        raw.parse::<u128>().ok()
    }
}

/// Write `state` to `user://story_save.cfg` using Godot's `FileAccess`.
pub fn save_story_to_user_dir(state: &StoryState) -> Result<(), String> {
    let content = serialize_story_save(state);
    let path = GString::from(STORY_SAVE_PATH);
    let Some(mut file) = FileAccess::open(&path, ModeFlags::WRITE) else {
        return Err(format!("failed to open {STORY_SAVE_PATH} for writing"));
    };
    if !file.store_string(&GString::from(content.as_str())) {
        return Err(format!("failed to write {STORY_SAVE_PATH}"));
    }
    file.flush();
    let err = file.get_error();
    if err != Error::OK {
        return Err(format!("write error on {STORY_SAVE_PATH}: {err:?}"));
    }
    Ok(())
}

/// Load `user://story_save.cfg` if present. Returns `(state, loaded_from_disk, warnings)`.
pub fn load_story_from_user_dir() -> (StoryState, bool, Vec<String>) {
    let path = GString::from(STORY_SAVE_PATH);
    if !FileAccess::file_exists(&path) {
        return (StoryState::new_onboarding(false), false, Vec::new());
    }
    let Some(file) = FileAccess::open(&path, ModeFlags::READ) else {
        return (
            StoryState::new_onboarding(false),
            false,
            vec![format!("failed to open {STORY_SAVE_PATH} for reading")],
        );
    };
    let text = file.get_as_text().to_string();
    let (state, warnings) = deserialize_story_save(&text);
    (state, true, warnings)
}

/// Remove `user://story_save.cfg` if it exists. Returns `Ok(true)` if a file was deleted.
pub fn delete_story_save_in_user_dir() -> Result<bool, String> {
    let path = GString::from(STORY_SAVE_PATH);
    if !FileAccess::file_exists(&path) {
        return Ok(false);
    }
    let global_path = ProjectSettings::singleton().globalize_path(&path).to_string();
    match std::fs::remove_file(&global_path) {
        Ok(()) => Ok(true),
        Err(err) => Err(format!("failed to delete {STORY_SAVE_PATH} ({global_path}): {err}")),
    }
}

/// Load and strictly validate `story_config.cfg` from a `res://`, `user://`, or absolute path.
pub fn load_story_config_from_path(path: &str) -> Result<StoryConfig, String> {
    let gpath = GString::from(path);
    if !FileAccess::file_exists(&gpath) {
        return Err(format!("story config file not found: {path}"));
    }
    let Some(file) = FileAccess::open(&gpath, ModeFlags::READ) else {
        return Err(format!("failed to open story config: {path}"));
    };
    let text = file.get_as_text().to_string();
    parse_story_config(&text).map_err(|err| format!("{path}: {err}"))
}
