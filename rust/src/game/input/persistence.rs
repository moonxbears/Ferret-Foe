//! INI persistence for player input profiles: pure Rust serializer/deserializer plus
//! thin Godot `user://` file helpers.

use crate::game::input::actions::{
    ControllerGlyphStyle, GameAction, GamepadBinding, KeyMouseBinding,
};
use crate::game::input::bindings::InputProfile;
use crate::game::input::presets::ControllerPreset;
use godot::classes::FileAccess;
use godot::classes::file_access::ModeFlags;
use godot::global::Error;
use godot::prelude::GString;

pub const CONTROLS_CONFIG_PATH: &str = "user://controls_config.cfg";
const CONFIG_SCHEMA_VERSION: u32 = 1;

fn push_kv(out: &mut String, key: &str, value: &str) {
    out.push_str(key);
    out.push_str(" = ");
    out.push_str(value);
    out.push('\n');
}

fn push_f32(out: &mut String, key: &str, value: f32) {
    use std::fmt::Write as _;
    out.push_str(key);
    out.push_str(" = ");
    if write!(out, "{value:.3}").is_err() {
        out.push_str("0.000");
    }
    out.push('\n');
}

fn push_bool(out: &mut String, key: &str, value: bool) {
    push_kv(out, key, if value { "true" } else { "false" });
}

/// Serialize an `InputProfile` to a deterministic, human-readable INI string.
pub fn serialize_profile(profile: &InputProfile) -> String {
    let mut out = String::with_capacity(2048);
    out.push_str("[meta]\n");
    push_kv(&mut out, "version", &CONFIG_SCHEMA_VERSION.to_string());
    push_kv(&mut out, "preset", profile.active_preset.id());
    out.push('\n');

    let s = &profile.settings;
    out.push_str("[settings]\n");
    push_f32(&mut out, "left_deadzone", s.left_deadzone);
    push_f32(&mut out, "right_deadzone", s.right_deadzone);
    push_f32(&mut out, "trigger_threshold", s.trigger_threshold);
    push_f32(&mut out, "look_sensitivity", s.look_sensitivity);
    push_bool(&mut out, "invert_look_y", s.invert_look_y);
    push_bool(&mut out, "invert_look_x", s.invert_look_x);
    push_bool(&mut out, "southpaw_sticks", s.southpaw_sticks);
    push_bool(&mut out, "rumble_enabled", s.rumble_enabled);
    push_f32(&mut out, "rumble_strength", s.rumble_strength);
    push_kv(&mut out, "glyph_style", s.glyph_style.id());
    out.push('\n');

    write_kbm_section(&mut out, "kbm_primary", profile, true);
    write_kbm_section(&mut out, "kbm_secondary", profile, false);

    out.push_str("[gamepad]\n");
    for action in GameAction::ALL {
        match profile.bindings[action.index()].gamepad {
            Some(pad) => {
                let encoded = pad.serialize();
                push_kv(&mut out, action.id(), &encoded);
            }
            None => push_kv(&mut out, action.id(), "none"),
        }
    }

    out
}

fn write_kbm_section(out: &mut String, name: &str, profile: &InputProfile, primary: bool) {
    out.push('[');
    out.push_str(name);
    out.push_str("]\n");
    for action in GameAction::ALL {
        let entry = if primary {
            profile.bindings[action.index()].kbm_primary
        } else {
            profile.bindings[action.index()].kbm_secondary
        };
        match entry {
            Some(km) => {
                let encoded = km.serialize();
                push_kv(out, action.id(), &encoded);
            }
            None => push_kv(out, action.id(), "none"),
        }
    }
    out.push('\n');
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    None,
    Meta,
    Settings,
    KbmPrimary,
    KbmSecondary,
    Gamepad,
    Unknown,
}

/// Deserialize an INI string into an `InputProfile` with non-fatal warnings.
/// Never panics, clamps all floats, preserves every valid line, and guarantees
/// `PauseBack` keeps valid bindings so menus cannot soft-lock.
pub fn deserialize_profile(text: &str) -> (InputProfile, Vec<String>) {
    let mut profile = InputProfile::default_profile();
    let mut warnings = Vec::new();
    let mut section = Section::None;

    for (line_idx, raw_line) in text.lines().enumerate() {
        let line_no = line_idx + 1;
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if let Some(sec_name) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            section = parse_section(sec_name.trim(), line_no, &mut warnings);
            continue;
        }
        let Some((raw_key, raw_val)) = line.split_once('=') else {
            warnings.push(format!("line {line_no}: expected 'key = value'"));
            continue;
        };
        let key = raw_key.trim();
        let val = raw_val.trim();

        match section {
            Section::Meta => parse_meta(key, val, line_no, &mut profile, &mut warnings),
            Section::Settings => parse_setting(key, val, line_no, &mut profile, &mut warnings),
            Section::KbmPrimary => parse_kbm(key, val, line_no, true, &mut profile, &mut warnings),
            Section::KbmSecondary => {
                parse_kbm(key, val, line_no, false, &mut profile, &mut warnings)
            }
            Section::Gamepad => parse_gamepad(key, val, line_no, &mut profile, &mut warnings),
            Section::None => warnings.push(format!("line {line_no}: key '{key}' outside section")),
            Section::Unknown => {}
        }
    }

    profile.settings.clamp();
    enforce_required_nav(&mut profile, &mut warnings);
    profile.bump_revision();
    (profile, warnings)
}

fn parse_section(name: &str, line_no: usize, warnings: &mut Vec<String>) -> Section {
    match name {
        "meta" => Section::Meta,
        "settings" => Section::Settings,
        "kbm_primary" => Section::KbmPrimary,
        "kbm_secondary" => Section::KbmSecondary,
        "gamepad" => Section::Gamepad,
        other => {
            warnings.push(format!("line {line_no}: unknown section '[{other}]'"));
            Section::Unknown
        }
    }
}

fn parse_meta(
    key: &str,
    val: &str,
    line_no: usize,
    profile: &mut InputProfile,
    warnings: &mut Vec<String>,
) {
    match key {
        "version" => {
            if let Ok(v) = val.parse::<u32>() {
                if v != CONFIG_SCHEMA_VERSION {
                    warnings.push(format!(
                        "line {line_no}: config version {v} differs from {CONFIG_SCHEMA_VERSION}"
                    ));
                }
            } else {
                warnings.push(format!("line {line_no}: invalid version '{val}'"));
            }
        }
        "preset" => match ControllerPreset::from_id(val) {
            Some(preset) => profile.active_preset = preset,
            None => warnings.push(format!("line {line_no}: unknown preset '{val}'")),
        },
        other => warnings.push(format!("line {line_no}: unknown meta key '{other}'")),
    }
}

fn parse_setting(
    key: &str,
    val: &str,
    line_no: usize,
    profile: &mut InputProfile,
    warnings: &mut Vec<String>,
) {
    let s = &mut profile.settings;
    match key {
        "left_deadzone" => assign_f32(&mut s.left_deadzone, key, val, line_no, warnings),
        "right_deadzone" => assign_f32(&mut s.right_deadzone, key, val, line_no, warnings),
        "trigger_threshold" => assign_f32(&mut s.trigger_threshold, key, val, line_no, warnings),
        "look_sensitivity" => assign_f32(&mut s.look_sensitivity, key, val, line_no, warnings),
        "rumble_strength" => assign_f32(&mut s.rumble_strength, key, val, line_no, warnings),
        "invert_look_y" => assign_bool(&mut s.invert_look_y, key, val, line_no, warnings),
        "invert_look_x" => assign_bool(&mut s.invert_look_x, key, val, line_no, warnings),
        "southpaw_sticks" => assign_bool(&mut s.southpaw_sticks, key, val, line_no, warnings),
        "rumble_enabled" => assign_bool(&mut s.rumble_enabled, key, val, line_no, warnings),
        "glyph_style" => match ControllerGlyphStyle::from_id(val) {
            Some(style) => s.glyph_style = style,
            None => warnings.push(format!("line {line_no}: invalid glyph_style '{val}'")),
        },
        other => warnings.push(format!("line {line_no}: unknown setting '{other}'")),
    }
}

fn assign_f32(target: &mut f32, key: &str, val: &str, line_no: usize, warnings: &mut Vec<String>) {
    match val.parse::<f32>() {
        Ok(parsed) if parsed.is_finite() => *target = parsed,
        _ => warnings.push(format!("line {line_no}: invalid float for '{key}': '{val}'")),
    }
}

fn assign_bool(target: &mut bool, key: &str, val: &str, line_no: usize, warnings: &mut Vec<String>) {
    match val.to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" => *target = true,
        "false" | "0" | "no" => *target = false,
        _ => warnings.push(format!("line {line_no}: invalid bool for '{key}': '{val}'")),
    }
}

fn parse_kbm(
    key: &str,
    val: &str,
    line_no: usize,
    primary: bool,
    profile: &mut InputProfile,
    warnings: &mut Vec<String>,
) {
    let Some(action) = GameAction::from_id(key) else {
        warnings.push(format!("line {line_no}: unknown action '{key}'"));
        return;
    };
    let parsed = if val.eq_ignore_ascii_case("none") {
        None
    } else {
        match KeyMouseBinding::parse(val) {
            Some(b) => Some(b),
            None => {
                warnings.push(format!(
                    "line {line_no}: invalid kbm binding '{val}' for '{key}'"
                ));
                return;
            }
        }
    };
    if primary {
        profile.bindings[action.index()].kbm_primary = parsed;
    } else {
        profile.bindings[action.index()].kbm_secondary = parsed;
    }
}

fn parse_gamepad(
    key: &str,
    val: &str,
    line_no: usize,
    profile: &mut InputProfile,
    warnings: &mut Vec<String>,
) {
    let Some(action) = GameAction::from_id(key) else {
        warnings.push(format!("line {line_no}: unknown action '{key}'"));
        return;
    };
    let parsed = if val.eq_ignore_ascii_case("none") {
        None
    } else {
        match GamepadBinding::parse(val) {
            Some(b) => Some(b),
            None => {
                warnings.push(format!(
                    "line {line_no}: invalid gamepad binding '{val}' for '{key}'"
                ));
                return;
            }
        }
    };
    profile.bindings[action.index()].gamepad = parsed;
}

fn enforce_required_nav(profile: &mut InputProfile, warnings: &mut Vec<String>) {
    let defaults = InputProfile::default_profile();
    let idx = GameAction::PauseBack.index();
    if profile.bindings[idx].kbm_primary.is_none() && profile.bindings[idx].kbm_secondary.is_none()
    {
        profile.bindings[idx].kbm_primary = defaults.bindings[idx].kbm_primary;
        warnings.push("restored missing pause_back keyboard binding".to_string());
    }
    if profile.bindings[idx].gamepad.is_none() {
        profile.bindings[idx].gamepad = defaults.bindings[idx].gamepad;
        warnings.push("restored missing pause_back gamepad binding".to_string());
    }
}

/// Write `profile` to `user://controls_config.cfg` using Godot's `FileAccess`.
pub fn save_profile_to_user_dir(profile: &InputProfile) -> Result<(), String> {
    let content = serialize_profile(profile);
    let path = GString::from(CONTROLS_CONFIG_PATH);
    let Some(mut file) = FileAccess::open(&path, ModeFlags::WRITE) else {
        return Err(format!("failed to open {CONTROLS_CONFIG_PATH} for writing"));
    };
    if !file.store_string(&GString::from(content.as_str())) {
        return Err(format!("failed to write {CONTROLS_CONFIG_PATH}"));
    }
    file.flush();
    let err = file.get_error();
    if err != Error::OK {
        return Err(format!("write error on {CONTROLS_CONFIG_PATH}: {err:?}"));
    }
    Ok(())
}

/// Load `user://controls_config.cfg` if present; otherwise return the default profile.
pub fn load_profile_from_user_dir() -> (InputProfile, Vec<String>) {
    let path = GString::from(CONTROLS_CONFIG_PATH);
    if !FileAccess::file_exists(&path) {
        return (InputProfile::default_profile(), Vec::new());
    }
    let Some(file) = FileAccess::open(&path, ModeFlags::READ) else {
        return (
            InputProfile::default_profile(),
            vec![format!("failed to open {CONTROLS_CONFIG_PATH} for reading")],
        );
    };
    let text = file.get_as_text().to_string();
    deserialize_profile(&text)
}
