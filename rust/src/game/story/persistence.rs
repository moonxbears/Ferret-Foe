//! INI persistence for `user://story_save.cfg`: pure-Rust serializer/deserializer plus
//! thin Godot `FileAccess` helpers for save/load/delete and `story_config.cfg` loading.

use crate::game::save::atomic_io::{remove_user_file_if_exists, write_user_file_atomically};
use crate::game::story::config::{StoryConfig, parse_story_config};
use crate::game::story::state::{BiomeMood, EPISODE_COUNT, EpisodeId, SHINY_COUNT, StoryPhase, StoryState};
use godot::classes::FileAccess;
use godot::classes::file_access::ModeFlags;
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
    push_kv(&mut out, "ep1_secret_nods", &format!("0x{:x}", state.ep1_secret_nods));
    push_kv(&mut out, "ep2_secret_nods", &format!("0x{:x}", state.ep2_secret_nods));
    push_kv(&mut out, "ep3_secret_nods", &format!("0x{:x}", state.ep3_secret_nods));
    push_kv(&mut out, "ep4_secret_nods", &format!("0x{:x}", state.ep4_secret_nods));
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

/// Deserialize `story_save.cfg` text without panicking, rejecting empty files or missing `[meta]`
/// headers, preserving valid lines, collecting corrupt-line warnings, and reconciling
/// `hoard_den_stage` to distinct deposited Shinies.
pub fn deserialize_story_save(text: &str) -> Result<(StoryState, Vec<String>), String> {
    if text.trim().is_empty() {
        return Err("story save file is empty".to_string());
    }
    let mut state = StoryState::new_onboarding(false);
    let mut warnings = Vec::new();
    let mut section = SaveSection::None;
    let mut saw_meta = false;
    let mut saved_hoard_stage: Option<u8> = None;

    for (line_idx, raw_line) in text.lines().enumerate() {
        let line_no = line_idx + 1;
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') {
            section = parse_save_section(line, line_no, &mut warnings);
            if section == SaveSection::Meta {
                saw_meta = true;
            }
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

    if !saw_meta {
        return Err("missing required [meta] header".to_string());
    }

    let reconciled = state.reconcile_hoard_den_stage();
    if let Some(saved) = saved_hoard_stage
        && saved != reconciled
    {
        warnings.push(format!(
            "reconciled hoard_den_stage from {saved} to {reconciled} based on deposited shinies"
        ));
    }
    Ok((state, warnings))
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
        "ep1_secret_nods" => assign_u8_mask(&mut state.ep1_secret_nods, key, val, line_no, warnings),
        "ep2_secret_nods" => assign_u8_mask(&mut state.ep2_secret_nods, key, val, line_no, warnings),
        "ep3_secret_nods" => assign_u8_mask(&mut state.ep3_secret_nods, key, val, line_no, warnings),
        "ep4_secret_nods" => assign_u8_mask(&mut state.ep4_secret_nods, key, val, line_no, warnings),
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

fn assign_u8_mask(target: &mut u8, key: &str, val: &str, line_no: usize, warnings: &mut Vec<String>) {
    match parse_u128_mask(val) {
        Some(mask) => *target = (mask & 0xFF) as u8,
        None => warnings.push(format!("line {line_no}: invalid mask for '{key}': '{val}'")),
    }
}

/// Atomically write `state` to `user://story_save.cfg`.
pub fn save_story_to_user_dir(state: &StoryState) -> Result<(), String> {
    let content = serialize_story_save(state);
    write_user_file_atomically(STORY_SAVE_PATH, &content)
}

/// Load `user://story_save.cfg` if present.
/// Returns `Ok(None)` when absent, `Ok(Some((state, warnings)))` when valid, or `Err` if unreadable/corrupt.
pub fn load_story_from_user_dir() -> Result<Option<(StoryState, Vec<String>)>, String> {
    let path = GString::from(STORY_SAVE_PATH);
    if !FileAccess::file_exists(&path) {
        return Ok(None);
    }
    let Some(file) = FileAccess::open(&path, ModeFlags::READ) else {
        return Err(format!("failed to open {STORY_SAVE_PATH} for reading"));
    };
    let text = file.get_as_text().to_string();
    deserialize_story_save(&text).map(Some)
}

/// Remove `user://story_save.cfg` if it exists. Returns `Ok(true)` if a file was deleted.
pub fn delete_story_save_in_user_dir() -> Result<bool, String> {
    remove_user_file_if_exists(STORY_SAVE_PATH)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_story_save_roundtrips_secret_nods_and_state() {
        let mut state = StoryState::new_onboarding(true);
        state.phase = StoryPhase::EpisodePlay;
        state.ep1_secret_nods = 0b0101;
        state.ep2_secret_nods = 0b1010;
        state.ep3_secret_nods = 0b0011;
        state.ep4_secret_nods = 0b1111;
        state.shinies_collected[0] = true;
        state.shinies_deposited[0] = true;
        state.reconcile_hoard_den_stage();

        let encoded = serialize_story_save(&state);
        let (decoded, warnings) = deserialize_story_save(&encoded).expect("valid legacy story save");
        assert!(warnings.is_empty(), "unexpected warnings: {warnings:?}");
        assert_eq!(decoded.ep1_secret_nods, 0b0101);
        assert_eq!(decoded.ep2_secret_nods, 0b1010);
        assert_eq!(decoded.ep3_secret_nods, 0b0011);
        assert_eq!(decoded.ep4_secret_nods, 0b1111);
        assert_eq!(decoded.hoard_den_stage, 1);

        assert!(deserialize_story_save("").is_err());
        assert!(deserialize_story_save("[state]\nphase = EpisodePlay\n").is_err());
    }
}
