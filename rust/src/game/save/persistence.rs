//! INI persistence for multi-slot `user://save_*.cfg` snapshots with legacy `user://story_save.cfg`
//! autosave fallback. Pure serialization/deserialization is Godot-free and unit-tested under `cargo test`.

use crate::game::activities::{
    CHALLENGE_COUNT, GOLDEN_TROPHY_COUNT, RACE_COUNT, SECRET_SITE_COUNT, STUNT_RING_COUNT,
    TASK_COUNT,
};
use crate::game::save::atomic_io::{remove_user_file_if_exists, write_user_file_atomically};
use crate::game::save::data::{
    ActivitySaveData, ChaosSaveData, GameSaveData, GearSaveData, PlayerSaveData, SAVE_SLOT_COUNT,
    SaveSlotId, SaveSlotSummary,
};
use crate::game::story::persistence::{
    STORY_SAVE_PATH, delete_story_save_in_user_dir, load_story_from_user_dir,
};
use crate::game::story::{BiomeMood, EPISODE_COUNT, EpisodeId, SHINY_COUNT, StoryPhase};
use crate::world::landmarks::LandmarkId;
use godot::classes::file_access::ModeFlags;
use godot::classes::{FileAccess, Time};
use godot::global::godot_error;
use godot::obj::Singleton as _;
use godot::prelude::GString;
use std::fmt::Write as _;

const SAVE_SCHEMA_VERSION: u32 = 1;
const MIN_CAMERA_DIST_M: f32 = 3.2;
const MAX_CAMERA_DIST_M: f32 = 16.0;
const MIN_CAMERA_PITCH_RAD: f32 = -0.85;
const MAX_CAMERA_PITCH_RAD: f32 = 1.15;

fn push_kv(out: &mut String, key: &str, value: &str) {
    out.push_str(key);
    out.push_str(" = ");
    out.push_str(value);
    out.push('\n');
}

fn push_bool(out: &mut String, key: &str, value: bool) {
    push_kv(out, key, if value { "true" } else { "false" });
}

fn push_f32(out: &mut String, key: &str, value: f32) {
    let safe = if value.is_finite() { value } else { 0.0 };
    out.push_str(key);
    out.push_str(" = ");
    if write!(out, "{safe:.4}").is_err() {
        out.push_str("0.0000");
    }
    out.push('\n');
}

fn encode_bool_mask(flags: &[bool]) -> String {
    let mut mask = 0_u64;
    for (idx, &flag) in flags.iter().enumerate() {
        if flag && idx < 64 {
            mask |= 1_u64 << idx;
        }
    }
    format!("0x{mask:x}")
}

fn decode_bool_mask<const N: usize>(raw: &str) -> Option<[bool; N]> {
    let mask = parse_u64_maybe_hex(raw)?;
    let mut out = [false; N];
    for (idx, slot) in out.iter_mut().enumerate() {
        if idx < 64 {
            *slot = (mask & (1_u64 << idx)) != 0;
        }
    }
    Some(out)
}

fn encode_u32_list(values: &[u32]) -> String {
    let mut out = String::with_capacity(values.len() * 3);
    for (idx, val) in values.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        if write!(out, "{val}").is_err() {
            out.push('0');
        }
    }
    out
}

fn decode_u32_list<const N: usize>(raw: &str) -> Option<[u32; N]> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mut out = [0_u32; N];
    for (idx, part) in trimmed.split(',').enumerate() {
        if idx >= N {
            break;
        }
        out[idx] = part.trim().parse::<u32>().ok()?;
    }
    Some(out)
}

fn encode_u8_list(values: &[u8]) -> String {
    let mut out = String::with_capacity(values.len() * 2);
    for (idx, val) in values.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        if write!(out, "{val}").is_err() {
            out.push('0');
        }
    }
    out
}

fn decode_u8_list<const N: usize>(raw: &str) -> Option<[u8; N]> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mut out = [0_u8; N];
    for (idx, part) in trimmed.split(',').enumerate() {
        if idx >= N {
            break;
        }
        out[idx] = part.trim().parse::<u8>().ok()?;
    }
    Some(out)
}

fn encode_opt_f32_list(values: &[Option<f32>]) -> String {
    let mut out = String::with_capacity(values.len() * 8);
    for (idx, val) in values.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        match val {
            Some(v) if v.is_finite() && *v >= 0.0 => {
                if write!(out, "{v:.3}").is_err() {
                    out.push_str("none");
                }
            }
            _ => out.push_str("none"),
        }
    }
    out
}

fn decode_opt_f32_list<const N: usize>(raw: &str) -> Option<[Option<f32>; N]> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mut out = [None; N];
    for (idx, part) in trimmed.split(',').enumerate() {
        if idx >= N {
            break;
        }
        let token = part.trim();
        if token.eq_ignore_ascii_case("none") {
            out[idx] = None;
        } else {
            let parsed = token.parse::<f32>().ok()?;
            out[idx] = (parsed.is_finite() && parsed >= 0.0).then_some(parsed);
        }
    }
    Some(out)
}

fn parse_u64_maybe_hex(raw: &str) -> Option<u64> {
    let t = raw.trim();
    if let Some(hex) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        u64::from_str_radix(hex, 16).ok()
    } else {
        t.parse::<u64>().ok()
    }
}

fn parse_u128_maybe_hex(raw: &str) -> Option<u128> {
    let t = raw.trim();
    if let Some(hex) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        u128::from_str_radix(hex, 16).ok()
    } else {
        t.parse::<u128>().ok()
    }
}

fn landmark_from_slug(raw: &str) -> Option<LandmarkId> {
    let slug = raw.trim();
    LandmarkId::ALL.iter().copied().find(|id| id.slug() == slug)
}

/// Serializes a full [`GameSaveData`] snapshot into a deterministic INI string.
pub fn serialize_game_save(data: &GameSaveData) -> String {
    let mut out = String::with_capacity(1536);

    out.push_str("[meta]\n");
    push_kv(&mut out, "version", &SAVE_SCHEMA_VERSION.to_string());
    push_kv(&mut out, "timestamp", data.timestamp.replace('\n', " ").trim());
    push_kv(&mut out, "play_time_secs", &data.play_time_secs.to_string());
    let safe_world_secs = if data.world_secs.is_finite() && data.world_secs >= 0.0 {
        data.world_secs
    } else {
        0.0
    };
    push_kv(&mut out, "world_secs", &format!("{safe_world_secs:.4}"));
    out.push('\n');

    out.push_str("[player]\n");
    push_f32(&mut out, "pos_x", data.player.pos_m[0]);
    push_f32(&mut out, "pos_y", data.player.pos_m[1]);
    push_f32(&mut out, "pos_z", data.player.pos_m[2]);
    push_f32(&mut out, "ferret_yaw_rad", data.player.ferret_yaw_rad);
    push_f32(&mut out, "camera_yaw_rad", data.player.camera_yaw_rad);
    push_f32(&mut out, "camera_pitch_rad", data.player.camera_pitch_rad);
    push_f32(&mut out, "camera_distance_m", data.player.camera_distance_m);
    push_kv(&mut out, "nearest_landmark", data.player.nearest_landmark.slug());
    out.push('\n');

    out.push_str("[chaos]\n");
    push_kv(&mut out, "total_score", &data.chaos.total_score.to_string());
    push_kv(&mut out, "total_hoarded", &data.chaos.total_hoarded.to_string());
    push_kv(&mut out, "total_ragdolls", &data.chaos.total_ragdolls.to_string());
    push_kv(&mut out, "discovered_mask", &encode_bool_mask(&data.chaos.discovered));
    push_kv(&mut out, "hoard_counts", &encode_u32_list(&data.chaos.hoard_counts));
    push_kv(&mut out, "quest_progress", &encode_u32_list(&data.chaos.quest_progress));
    push_kv(
        &mut out,
        "quest_completed_mask",
        &encode_bool_mask(&data.chaos.quest_completed),
    );
    out.push('\n');

    out.push_str("[activities]\n");
    push_kv(
        &mut out,
        "trophies_mask",
        &encode_bool_mask(&data.activities.trophies_found),
    );
    push_kv(
        &mut out,
        "rings_mask",
        &encode_bool_mask(&data.activities.rings_cleared),
    );
    push_kv(
        &mut out,
        "secrets_mask",
        &encode_bool_mask(&data.activities.secrets_discovered),
    );
    push_kv(
        &mut out,
        "relics_mask",
        &encode_bool_mask(&data.activities.secret_relics_found),
    );
    push_kv(
        &mut out,
        "challenge_medals",
        &encode_u8_list(&data.activities.challenge_medals),
    );
    push_kv(
        &mut out,
        "race_medals",
        &encode_u8_list(&data.activities.race_medals),
    );
    push_kv(
        &mut out,
        "race_best_times_secs",
        &encode_opt_f32_list(&data.activities.race_best_times_secs),
    );
    push_kv(
        &mut out,
        "task_progress",
        &encode_u32_list(&data.activities.task_progress),
    );
    push_kv(
        &mut out,
        "task_completed_mask",
        &encode_bool_mask(&data.activities.task_completed),
    );
    out.push('\n');

    out.push_str("[gear]\n");
    push_kv(
        &mut out,
        "gear_mask_0",
        &format!("0x{:x}", data.gear.equipped_mask_words[0]),
    );
    push_kv(
        &mut out,
        "gear_mask_1",
        &format!("0x{:x}", data.gear.equipped_mask_words[1]),
    );
    push_kv(
        &mut out,
        "gear_mask_2",
        &format!("0x{:x}", data.gear.equipped_mask_words[2]),
    );
    match data.gear.active_ability_index {
        Some(idx) => push_kv(&mut out, "active_ability_index", &idx.to_string()),
        None => push_kv(&mut out, "active_ability_index", "none"),
    }
    out.push('\n');

    out.push_str("[story_state]\n");
    push_kv(&mut out, "phase", data.story.phase.id());
    push_kv(&mut out, "hoard_den_stage", &data.story.hoard_den_stage.to_string());
    push_kv(&mut out, "derailed_loops", &data.story.derailed_loops.to_string());
    push_bool(&mut out, "dome_console_shattered", data.story.dome_console_shattered);
    push_bool(&mut out, "skip_cinematics", data.story.skip_cinematics);
    push_kv(&mut out, "fired_triggers", &format!("0x{:x}", data.story.fired_triggers));
    push_kv(&mut out, "ep1_secret_nods", &format!("0x{:x}", data.story.ep1_secret_nods));
    push_kv(&mut out, "ep2_secret_nods", &format!("0x{:x}", data.story.ep2_secret_nods));
    push_kv(&mut out, "ep3_secret_nods", &format!("0x{:x}", data.story.ep3_secret_nods));
    push_kv(&mut out, "ep4_secret_nods", &format!("0x{:x}", data.story.ep4_secret_nods));
    out.push('\n');

    out.push_str("[story_episodes]\n");
    for ep in EpisodeId::ALL {
        let idx = ep.index();
        push_bool(
            &mut out,
            &format!("{}_completed", ep.id()),
            data.story.episodes_completed[idx],
        );
    }
    for ep in EpisodeId::ALL {
        let idx = ep.index();
        push_kv(&mut out, &format!("{}_mood", ep.id()), data.story.biome_moods[idx].id());
    }
    out.push('\n');

    out.push_str("[story_shinies]\n");
    for idx in 0..SHINY_COUNT {
        let ep_id = EpisodeId::ALL[idx].id();
        push_bool(
            &mut out,
            &format!("{ep_id}_collected"),
            data.story.shinies_collected[idx],
        );
    }
    for idx in 0..SHINY_COUNT {
        let ep_id = EpisodeId::ALL[idx].id();
        push_bool(
            &mut out,
            &format!("{ep_id}_deposited"),
            data.story.shinies_deposited[idx],
        );
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SaveSection {
    None,
    Meta,
    Player,
    Chaos,
    Activities,
    Gear,
    StoryState,
    StoryEpisodes,
    StoryShinies,
    Unknown,
}

/// Deserializes a multi-slot save INI string. Returns `Err` if input is empty or missing `[meta]`.
pub fn deserialize_game_save(text: &str) -> Result<(GameSaveData, Vec<String>), String> {
    if text.trim().is_empty() {
        return Err("save file is empty".to_string());
    }

    let mut data = GameSaveData::default();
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
            section = parse_section(line, line_no, &mut warnings);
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
            SaveSection::Meta => parse_meta(key, val, line_no, &mut data, &mut warnings),
            SaveSection::Player => parse_player(key, val, line_no, &mut data.player, &mut warnings),
            SaveSection::Chaos => parse_chaos(key, val, line_no, &mut data.chaos, &mut warnings),
            SaveSection::Activities => {
                parse_activities(key, val, line_no, &mut data.activities, &mut warnings);
            }
            SaveSection::Gear => parse_gear(key, val, line_no, &mut data.gear, &mut warnings),
            SaveSection::StoryState => parse_story_state(
                key,
                val,
                line_no,
                &mut data.story,
                &mut saved_hoard_stage,
                &mut warnings,
            ),
            SaveSection::StoryEpisodes => {
                parse_story_episodes(key, val, line_no, &mut data.story, &mut warnings);
            }
            SaveSection::StoryShinies => {
                parse_story_shinies(key, val, line_no, &mut data.story, &mut warnings);
            }
            SaveSection::None => {
                warnings.push(format!("line {line_no}: key '{key}' outside section"));
            }
            SaveSection::Unknown => {}
        }
    }

    if !saw_meta {
        return Err("missing required [meta] header".to_string());
    }

    clamp_player_save(&mut data.player);
    let reconciled = data.story.reconcile_hoard_den_stage();
    if let Some(saved) = saved_hoard_stage
        && saved != reconciled
    {
        warnings.push(format!(
            "reconciled hoard_den_stage from {saved} to {reconciled}"
        ));
    }
    Ok((data, warnings))
}

fn clamp_player_save(player: &mut PlayerSaveData) {
    for coord in &mut player.pos_m {
        if !coord.is_finite() {
            *coord = 0.0;
        }
    }
    if !player.ferret_yaw_rad.is_finite() {
        player.ferret_yaw_rad = 0.0;
    }
    if !player.camera_yaw_rad.is_finite() {
        player.camera_yaw_rad = 0.0;
    }
    player.camera_pitch_rad = if player.camera_pitch_rad.is_finite() {
        player
            .camera_pitch_rad
            .clamp(MIN_CAMERA_PITCH_RAD, MAX_CAMERA_PITCH_RAD)
    } else {
        0.28
    };
    player.camera_distance_m = if player.camera_distance_m.is_finite() {
        player
            .camera_distance_m
            .clamp(MIN_CAMERA_DIST_M, MAX_CAMERA_DIST_M)
    } else {
        6.2
    };
}

fn parse_section(line: &str, line_no: usize, warnings: &mut Vec<String>) -> SaveSection {
    let Some(name) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) else {
        warnings.push(format!("line {line_no}: malformed section header '{line}'"));
        return SaveSection::Unknown;
    };
    match name.trim() {
        "meta" => SaveSection::Meta,
        "player" => SaveSection::Player,
        "chaos" => SaveSection::Chaos,
        "activities" => SaveSection::Activities,
        "gear" => SaveSection::Gear,
        "story_state" => SaveSection::StoryState,
        "story_episodes" => SaveSection::StoryEpisodes,
        "story_shinies" => SaveSection::StoryShinies,
        other => {
            warnings.push(format!("line {line_no}: unknown section '[{other}]'"));
            SaveSection::Unknown
        }
    }
}

fn parse_meta(
    key: &str,
    val: &str,
    line_no: usize,
    data: &mut GameSaveData,
    warnings: &mut Vec<String>,
) {
    match key {
        "version" => match val.parse::<u32>() {
            Ok(v) if v == SAVE_SCHEMA_VERSION => {}
            Ok(v) => warnings.push(format!(
                "line {line_no}: save version {v} differs from {SAVE_SCHEMA_VERSION}"
            )),
            Err(_) => warnings.push(format!("line {line_no}: invalid version '{val}'")),
        },
        "timestamp" => {
            data.timestamp.clear();
            data.timestamp.push_str(val);
        }
        "play_time_secs" => match val.parse::<u64>() {
            Ok(secs) => data.play_time_secs = secs,
            Err(_) => warnings.push(format!("line {line_no}: invalid play_time_secs '{val}'")),
        },
        "world_secs" => match val.parse::<f64>() {
            Ok(secs) if secs.is_finite() && secs >= 0.0 => data.world_secs = secs,
            _ => warnings.push(format!("line {line_no}: invalid world_secs '{val}'")),
        },
        other => warnings.push(format!("line {line_no}: unknown meta key '{other}'")),
    }
}

fn parse_player(
    key: &str,
    val: &str,
    line_no: usize,
    player: &mut PlayerSaveData,
    warnings: &mut Vec<String>,
) {
    match key {
        "pos_x" => assign_f32(&mut player.pos_m[0], key, val, line_no, warnings),
        "pos_y" => assign_f32(&mut player.pos_m[1], key, val, line_no, warnings),
        "pos_z" => assign_f32(&mut player.pos_m[2], key, val, line_no, warnings),
        "ferret_yaw_rad" => assign_f32(&mut player.ferret_yaw_rad, key, val, line_no, warnings),
        "camera_yaw_rad" => assign_f32(&mut player.camera_yaw_rad, key, val, line_no, warnings),
        "camera_pitch_rad" => assign_f32(&mut player.camera_pitch_rad, key, val, line_no, warnings),
        "camera_distance_m" => {
            assign_f32(&mut player.camera_distance_m, key, val, line_no, warnings);
        }
        "nearest_landmark" => match landmark_from_slug(val) {
            Some(lm) => player.nearest_landmark = lm,
            None => warnings.push(format!("line {line_no}: unknown landmark '{val}'")),
        },
        other => warnings.push(format!("line {line_no}: unknown player key '{other}'")),
    }
}

fn parse_chaos(
    key: &str,
    val: &str,
    line_no: usize,
    chaos: &mut ChaosSaveData,
    warnings: &mut Vec<String>,
) {
    match key {
        "total_score" => match val.parse::<u64>() {
            Ok(v) => chaos.total_score = v,
            Err(_) => warnings.push(format!("line {line_no}: invalid total_score '{val}'")),
        },
        "total_hoarded" => match val.parse::<u32>() {
            Ok(v) => chaos.total_hoarded = v,
            Err(_) => warnings.push(format!("line {line_no}: invalid total_hoarded '{val}'")),
        },
        "total_ragdolls" => match val.parse::<u32>() {
            Ok(v) => chaos.total_ragdolls = v,
            Err(_) => warnings.push(format!("line {line_no}: invalid total_ragdolls '{val}'")),
        },
        "discovered_mask" => match decode_bool_mask::<{ LandmarkId::COUNT }>(val) {
            Some(mask) => chaos.discovered = mask,
            None => warnings.push(format!("line {line_no}: invalid discovered_mask '{val}'")),
        },
        "hoard_counts" => match decode_u32_list::<{ LandmarkId::COUNT }>(val) {
            Some(arr) => chaos.hoard_counts = arr,
            None => warnings.push(format!("line {line_no}: invalid hoard_counts '{val}'")),
        },
        "quest_progress" => match decode_u32_list::<{ LandmarkId::COUNT }>(val) {
            Some(arr) => chaos.quest_progress = arr,
            None => warnings.push(format!("line {line_no}: invalid quest_progress '{val}'")),
        },
        "quest_completed_mask" => match decode_bool_mask::<{ LandmarkId::COUNT }>(val) {
            Some(mask) => chaos.quest_completed = mask,
            None => warnings.push(format!(
                "line {line_no}: invalid quest_completed_mask '{val}'"
            )),
        },
        other => warnings.push(format!("line {line_no}: unknown chaos key '{other}'")),
    }
}

fn parse_activities(
    key: &str,
    val: &str,
    line_no: usize,
    act: &mut ActivitySaveData,
    warnings: &mut Vec<String>,
) {
    match key {
        "trophies_mask" => match decode_bool_mask::<GOLDEN_TROPHY_COUNT>(val) {
            Some(mask) => act.trophies_found = mask,
            None => warnings.push(format!("line {line_no}: invalid trophies_mask '{val}'")),
        },
        "rings_mask" => match decode_bool_mask::<STUNT_RING_COUNT>(val) {
            Some(mask) => act.rings_cleared = mask,
            None => warnings.push(format!("line {line_no}: invalid rings_mask '{val}'")),
        },
        "secrets_mask" => match decode_bool_mask::<SECRET_SITE_COUNT>(val) {
            Some(mask) => act.secrets_discovered = mask,
            None => warnings.push(format!("line {line_no}: invalid secrets_mask '{val}'")),
        },
        "relics_mask" => match decode_bool_mask::<SECRET_SITE_COUNT>(val) {
            Some(mask) => act.secret_relics_found = mask,
            None => warnings.push(format!("line {line_no}: invalid relics_mask '{val}'")),
        },
        "challenge_medals" => match decode_u8_list::<CHALLENGE_COUNT>(val) {
            Some(arr) => act.challenge_medals = arr,
            None => warnings.push(format!("line {line_no}: invalid challenge_medals '{val}'")),
        },
        "race_medals" => match decode_u8_list::<RACE_COUNT>(val) {
            Some(arr) => act.race_medals = arr,
            None => warnings.push(format!("line {line_no}: invalid race_medals '{val}'")),
        },
        "race_best_times_secs" => match decode_opt_f32_list::<RACE_COUNT>(val) {
            Some(arr) => act.race_best_times_secs = arr,
            None => warnings.push(format!(
                "line {line_no}: invalid race_best_times_secs '{val}'"
            )),
        },
        "task_progress" => match decode_u32_list::<TASK_COUNT>(val) {
            Some(arr) => act.task_progress = arr,
            None => warnings.push(format!("line {line_no}: invalid task_progress '{val}'")),
        },
        "task_completed_mask" => match decode_bool_mask::<TASK_COUNT>(val) {
            Some(mask) => act.task_completed = mask,
            None => warnings.push(format!("line {line_no}: invalid task_completed_mask '{val}'")),
        },
        other => warnings.push(format!("line {line_no}: unknown activities key '{other}'")),
    }
}

fn parse_gear(
    key: &str,
    val: &str,
    line_no: usize,
    gear: &mut GearSaveData,
    warnings: &mut Vec<String>,
) {
    match key {
        "gear_mask_0" => match parse_u64_maybe_hex(val) {
            Some(v) => gear.equipped_mask_words[0] = v,
            None => warnings.push(format!("line {line_no}: invalid gear_mask_0 '{val}'")),
        },
        "gear_mask_1" => match parse_u64_maybe_hex(val) {
            Some(v) => gear.equipped_mask_words[1] = v,
            None => warnings.push(format!("line {line_no}: invalid gear_mask_1 '{val}'")),
        },
        "gear_mask_2" => match parse_u64_maybe_hex(val) {
            Some(v) => gear.equipped_mask_words[2] = v,
            None => warnings.push(format!("line {line_no}: invalid gear_mask_2 '{val}'")),
        },
        "active_ability_index" => {
            if val.eq_ignore_ascii_case("none") {
                gear.active_ability_index = None;
            } else {
                match val.parse::<u16>() {
                    Ok(idx) => gear.active_ability_index = Some(idx),
                    Err(_) => warnings.push(format!(
                        "line {line_no}: invalid active_ability_index '{val}'"
                    )),
                }
            }
        }
        other => warnings.push(format!("line {line_no}: unknown gear key '{other}'")),
    }
}

fn parse_story_state(
    key: &str,
    val: &str,
    line_no: usize,
    story: &mut crate::game::story::StoryState,
    saved_hoard_stage: &mut Option<u8>,
    warnings: &mut Vec<String>,
) {
    match key {
        "phase" => match StoryPhase::from_id(val) {
            Some(phase) => story.phase = phase,
            None => warnings.push(format!("line {line_no}: invalid phase '{val}'")),
        },
        "hoard_den_stage" => match val.parse::<u8>() {
            Ok(stage) if stage <= SHINY_COUNT as u8 => {
                *saved_hoard_stage = Some(stage);
                story.hoard_den_stage = stage;
            }
            _ => warnings.push(format!("line {line_no}: invalid hoard_den_stage '{val}'")),
        },
        "derailed_loops" => match val.parse::<u8>() {
            Ok(n) => story.derailed_loops = n,
            Err(_) => warnings.push(format!("line {line_no}: invalid derailed_loops '{val}'")),
        },
        "dome_console_shattered" => {
            assign_bool(&mut story.dome_console_shattered, key, val, line_no, warnings);
        }
        "skip_cinematics" => {
            assign_bool(&mut story.skip_cinematics, key, val, line_no, warnings);
        }
        "fired_triggers" => match parse_u128_maybe_hex(val) {
            Some(mask) => story.fired_triggers = mask,
            None => warnings.push(format!("line {line_no}: invalid fired_triggers '{val}'")),
        },
        "ep1_secret_nods" => assign_u8_hex(&mut story.ep1_secret_nods, key, val, line_no, warnings),
        "ep2_secret_nods" => assign_u8_hex(&mut story.ep2_secret_nods, key, val, line_no, warnings),
        "ep3_secret_nods" => assign_u8_hex(&mut story.ep3_secret_nods, key, val, line_no, warnings),
        "ep4_secret_nods" => assign_u8_hex(&mut story.ep4_secret_nods, key, val, line_no, warnings),
        other => warnings.push(format!("line {line_no}: unknown story_state key '{other}'")),
    }
}

fn parse_story_episodes(
    key: &str,
    val: &str,
    line_no: usize,
    story: &mut crate::game::story::StoryState,
    warnings: &mut Vec<String>,
) {
    for idx in 0..EPISODE_COUNT {
        let ep_id = EpisodeId::ALL[idx].id();
        if let Some(prefix) = key.strip_suffix("_completed")
            && prefix == ep_id
        {
            assign_bool(
                &mut story.episodes_completed[idx],
                key,
                val,
                line_no,
                warnings,
            );
            return;
        }
        if let Some(prefix) = key.strip_suffix("_mood")
            && prefix == ep_id
        {
            match BiomeMood::from_id(val) {
                Some(mood) => story.biome_moods[idx] = mood,
                None => warnings.push(format!("line {line_no}: invalid mood '{val}'")),
            }
            return;
        }
    }
    warnings.push(format!("line {line_no}: unknown story_episodes key '{key}'"));
}

fn parse_story_shinies(
    key: &str,
    val: &str,
    line_no: usize,
    story: &mut crate::game::story::StoryState,
    warnings: &mut Vec<String>,
) {
    for idx in 0..SHINY_COUNT {
        let ep_id = EpisodeId::ALL[idx].id();
        if let Some(prefix) = key.strip_suffix("_collected")
            && prefix == ep_id
        {
            assign_bool(
                &mut story.shinies_collected[idx],
                key,
                val,
                line_no,
                warnings,
            );
            return;
        }
        if let Some(prefix) = key.strip_suffix("_deposited")
            && prefix == ep_id
        {
            assign_bool(
                &mut story.shinies_deposited[idx],
                key,
                val,
                line_no,
                warnings,
            );
            return;
        }
    }
    warnings.push(format!("line {line_no}: unknown story_shinies key '{key}'"));
}

fn assign_f32(target: &mut f32, key: &str, val: &str, line_no: usize, warnings: &mut Vec<String>) {
    match val.parse::<f32>() {
        Ok(parsed) if parsed.is_finite() => *target = parsed,
        _ => warnings.push(format!("line {line_no}: invalid float for '{key}': '{val}'")),
    }
}

fn assign_u8_hex(target: &mut u8, key: &str, val: &str, line_no: usize, warnings: &mut Vec<String>) {
    match parse_u64_maybe_hex(val) {
        Some(v) => *target = (v & 0xFF) as u8,
        None => warnings.push(format!("line {line_no}: invalid mask for '{key}': '{val}'")),
    }
}

fn assign_bool(target: &mut bool, key: &str, val: &str, line_no: usize, warnings: &mut Vec<String>) {
    match val.to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" => *target = true,
        "false" | "0" | "no" => *target = false,
        _ => warnings.push(format!("line {line_no}: invalid bool for '{key}': '{val}'")),
    }
}

/// Returns a local wall-clock timestamp formatted as `"YYYY-MM-DD HH:MM"`.
pub fn current_timestamp_label() -> String {
    let raw = Time::singleton()
        .get_datetime_string_from_system_ex()
        .utc(false)
        .use_space(true)
        .done()
        .to_string();
    raw.chars().take(16).collect()
}

/// Atomically writes a full [`GameSaveData`] snapshot to `slot`'s `user://save_*.cfg` file.
pub fn save_slot_to_user_dir(slot: SaveSlotId, data: &GameSaveData) -> Result<(), String> {
    let content = serialize_game_save(data);
    write_user_file_atomically(slot.file_path(), &content)
}

/// Loads `slot` from `user://`. For [`SaveSlotId::Autosave`], falls back gracefully to legacy
/// `user://story_save.cfg` when `user://save_autosave.cfg` is not yet present.
pub fn load_slot_from_user_dir(slot: SaveSlotId) -> Result<(GameSaveData, Vec<String>), String> {
    let path_str = slot.file_path();
    let path = GString::from(path_str);
    if FileAccess::file_exists(&path) {
        let Some(file) = FileAccess::open(&path, ModeFlags::READ) else {
            return Err(format!("failed to open {path_str} for reading"));
        };
        let text = file.get_as_text().to_string();
        return deserialize_game_save(&text).map_err(|err| format!("{path_str}: {err}"));
    }

    if slot == SaveSlotId::Autosave {
        match load_story_from_user_dir() {
            Ok(Some((story, warnings))) => {
                let mut data = GameSaveData::default();
                data.timestamp = "Legacy Story Save".to_string();
                data.story = story;
                return Ok((data, warnings));
            }
            Ok(None) => {}
            Err(err) => {
                return Err(format!("{STORY_SAVE_PATH}: {err}"));
            }
        }
    }

    Err(format!("save slot '{}' is empty", slot.display_name()))
}

/// Deletes `slot`'s file from `user://` (plus legacy `user://story_save.cfg` when deleting Autosave).
pub fn delete_slot_in_user_dir(slot: SaveSlotId) -> Result<bool, String> {
    let mut removed = remove_user_file_if_exists(slot.file_path())?;
    if slot == SaveSlotId::Autosave && delete_story_save_in_user_dir()? {
        removed = true;
    }
    Ok(removed)
}

/// Reads lightweight summary metadata across all 4 save slots (`Autosave`, `Slot 1..3`).
pub fn list_save_slot_summaries() -> [SaveSlotSummary; SAVE_SLOT_COUNT] {
    std::array::from_fn(|idx| {
        let slot = SaveSlotId::ALL[idx];
        let path = GString::from(slot.file_path());
        if FileAccess::file_exists(&path) {
            return match load_slot_from_user_dir(slot) {
                Ok((data, _)) => SaveSlotSummary::from_save_data(slot, &data, false),
                Err(err) => {
                    godot_error!(
                        "Corrupt save file for {} ({}): {err}",
                        slot.display_name(),
                        slot.file_path()
                    );
                    SaveSlotSummary::corrupt(slot)
                }
            };
        }
        if slot == SaveSlotId::Autosave {
            return match load_story_from_user_dir() {
                Ok(Some((story, _))) => {
                    let mut data = GameSaveData::default();
                    data.timestamp = "Legacy Story Save".to_string();
                    data.story = story;
                    SaveSlotSummary::from_save_data(slot, &data, true)
                }
                Ok(None) => SaveSlotSummary::empty(slot),
                Err(err) => {
                    godot_error!("Corrupt legacy story save ({STORY_SAVE_PATH}): {err}");
                    SaveSlotSummary::corrupt(slot)
                }
            };
        }
        SaveSlotSummary::empty(slot)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::save::data::format_play_time;
    use crate::game::story::ClimaxBeat;

    #[test]
    fn game_save_roundtrips_every_subsystem_field() {
        let mut save = GameSaveData {
            timestamp: "2026-12-26 21:30".to_string(),
            play_time_secs: 3725,
            world_secs: 142.25,
            player: PlayerSaveData {
                pos_m: [-345.25, 14.5, 122.75],
                ferret_yaw_rad: 1.25,
                camera_yaw_rad: -0.75,
                camera_pitch_rad: 0.42,
                camera_distance_m: 8.5,
                nearest_landmark: LandmarkId::CityArtMuseum,
            },
            chaos: ChaosSaveData {
                total_score: 42_500,
                total_hoarded: 7,
                total_ragdolls: 19,
                discovered: [false; LandmarkId::COUNT],
                hoard_counts: [0; LandmarkId::COUNT],
                quest_progress: [0; LandmarkId::COUNT],
                quest_completed: [false; LandmarkId::COUNT],
            },
            activities: ActivitySaveData::default(),
            gear: GearSaveData {
                equipped_mask_words: [0b1011, 0b100, 0],
                active_ability_index: Some(3),
            },
            story: crate::game::story::StoryState::new_onboarding(true),
        };
        save.chaos.discovered[0] = true;
        save.chaos.discovered[17] = true;
        save.chaos.hoard_counts[17] = 3;
        save.chaos.quest_progress[6] = 4;
        save.chaos.quest_completed[6] = true;
        save.activities.trophies_found[2] = true;
        save.activities.trophies_found[29] = true;
        save.activities.rings_cleared[11] = true;
        save.activities.secrets_discovered[5] = true;
        save.activities.secret_relics_found[5] = true;
        save.activities.challenge_medals[1] = 3;
        save.activities.race_medals[0] = 2;
        save.activities.race_best_times_secs[0] = Some(31.425);
        save.activities.task_progress[4] = 8;
        save.activities.task_completed[19] = true;
        save.story.phase = StoryPhase::Climax(ClimaxBeat::Beat3);
        save.story.episodes_completed[0] = true;
        save.story.biome_moods[0] = BiomeMood::Madness;
        save.story.shinies_collected[0] = true;
        save.story.shinies_deposited[0] = true;
        save.story.reconcile_hoard_den_stage();
        save.story.fired_triggers = 0x1234_ABCD_0000_0005;
        save.story.ep1_secret_nods = 0b01011;
        save.story.ep4_secret_nods = 0b101;
        save.story.derailed_loops = 2;

        let encoded = serialize_game_save(&save);
        let (decoded, warnings) = deserialize_game_save(&encoded).expect("valid round-trip");
        assert!(warnings.is_empty(), "unexpected warnings: {warnings:?}");
        assert_eq!(decoded, save);

        let summary = SaveSlotSummary::from_save_data(SaveSlotId::Slot1, &decoded, false);
        assert!(summary.occupied);
        assert_eq!(summary.landmark_name, LandmarkId::CityArtMuseum.spec().short_name);
        assert_eq!(summary.chaos_score, 42_500);
        assert_eq!(summary.shinies_deposited, 1);
        assert_eq!(summary.trophies_found, 2);
        assert_eq!(format_play_time(decoded.play_time_secs), "1h 02m");
        assert_eq!(format_play_time(45), "45s");
        assert_eq!(format_play_time(125), "2m 05s");
    }

    #[test]
    fn deserialize_rejects_empty_and_missing_meta_and_warns_on_corruption() {
        assert!(deserialize_game_save("").is_err());
        assert!(deserialize_game_save("[player]\npos_x = 1.0\n").is_err());

        let raw = "\
[meta]
version = 1
timestamp = 2026-12-26 22:00
[player]
pos_x = NaN
camera_distance_m = 999.0
[story_state]
phase = PostGameSandbox
hoard_den_stage = 3
bogus
";
        let (decoded, warnings) = deserialize_game_save(raw).expect("partial load");
        assert!(warnings.len() >= 3, "expected warnings, got {warnings:?}");
        assert_eq!(decoded.player.pos_m[0], 0.0);
        assert_eq!(decoded.player.camera_distance_m, MAX_CAMERA_DIST_M);
        assert_eq!(decoded.story.phase, StoryPhase::PostGameSandbox);
        assert_eq!(decoded.story.hoard_den_stage, 0);
        assert_eq!(decoded.world_secs, 0.0);

        let corrupt_summary = SaveSlotSummary::corrupt(SaveSlotId::Slot2);
        assert!(corrupt_summary.occupied);
        assert!(corrupt_summary.corrupt);
        assert!(!corrupt_summary.is_legacy_story_only);
        assert_eq!(corrupt_summary.slot, SaveSlotId::Slot2);
    }
}
