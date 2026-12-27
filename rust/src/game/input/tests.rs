//! Pure Rust unit tests for input actions, smart-swap rebinding, presets, glyph families,
//! radial stick shaping, menu navigation repeat, and INI persistence.

use crate::game::input::actions::{
    BindingSlot, ControllerFamily, ControllerGlyphStyle, GameAction, GamepadBinding,
    InputDeviceKind, KeyCode, KeyMouseBinding, MouseBtn, PadAxis, PadButton,
    detect_controller_family,
};
use crate::game::input::bindings::{
    InputProfile, MAX_DEADZONE, MIN_DEADZONE, NAV_INITIAL_DELAY_SECS, NAV_REPEAT_INTERVAL_SECS,
    NavRepeater, shape_stick_2d,
};
use crate::game::input::persistence::{deserialize_profile, serialize_profile};
use crate::game::input::presets::ControllerPreset;
use std::collections::HashSet;

#[test]
fn actions_have_unique_ids_and_indices() {
    let mut ids = HashSet::new();
    for (i, action) in GameAction::ALL.iter().enumerate() {
        assert_eq!(action.index(), i);
        assert_eq!(GameAction::from_id(action.id()), Some(*action));
        assert!(ids.insert(action.id()), "duplicate id {}", action.id());
    }
    assert_eq!(GameAction::ALL.len(), GameAction::COUNT);
    assert_eq!(GameAction::from_id("nonexistent_action"), None);
}

#[test]
fn default_bindings_cover_actions_without_gameplay_conflicts() {
    let profile = InputProfile::default_profile();
    let mut kbm_seen = HashSet::new();
    let mut pad_seen = HashSet::new();

    for action in GameAction::ALL {
        let b = &profile.bindings[action.index()];
        assert!(
            b.kbm_primary.is_some() || b.gamepad.is_some(),
            "action {:?} has no default binding",
            action
        );
        if action.is_required_nav() {
            continue;
        }
        if let Some(p) = b.kbm_primary {
            assert!(
                kbm_seen.insert(p),
                "duplicate default KBM primary {:?} on {:?}",
                p,
                action
            );
        }
        if let Some(s) = b.kbm_secondary {
            assert!(
                kbm_seen.insert(s),
                "duplicate default KBM secondary {:?} on {:?}",
                s,
                action
            );
        }
        if let Some(g) = b.gamepad {
            assert!(
                pad_seen.insert(g),
                "duplicate default gamepad {:?} on {:?}",
                g,
                action
            );
        }
    }
}

#[test]
fn smart_swap_rebind_and_pause_back_protection() {
    let mut profile = InputProfile::default_profile();
    let prev_jump_kbm = profile.bindings[GameAction::Jump.index()].kbm_primary;
    let prev_interact_kbm = profile.bindings[GameAction::Interact.index()].kbm_primary;

    // Smart swap KBM primary between Jump (Space) and Interact (E).
    let res = profile.rebind_kbm(GameAction::Jump, KeyMouseBinding::Key(KeyCode::E));
    assert_eq!(res.action, GameAction::Jump);
    assert_eq!(res.swapped_with, Some(GameAction::Interact));
    assert_eq!(
        profile.bindings[GameAction::Jump.index()].kbm_primary,
        prev_interact_kbm
    );
    assert_eq!(
        profile.bindings[GameAction::Interact.index()].kbm_primary,
        prev_jump_kbm
    );

    // Smart swap KBM secondary (Interact secondary LMB -> Dook).
    let res_sec = profile.rebind_kbm(GameAction::Dook, KeyMouseBinding::Mouse(MouseBtn::Left));
    assert_eq!(res_sec.swapped_with, Some(GameAction::Interact));
    assert_eq!(
        profile.bindings[GameAction::Interact.index()].kbm_secondary,
        Some(KeyMouseBinding::Key(KeyCode::G))
    );

    // Rebinding another action onto PauseBack's Escape key must not steal PauseBack.
    let res_esc = profile.rebind_kbm(GameAction::Dook, KeyMouseBinding::Key(KeyCode::Escape));
    assert_eq!(res_esc.swapped_with, None);
    assert_eq!(
        profile.bindings[GameAction::PauseBack.index()].kbm_primary,
        Some(KeyMouseBinding::Key(KeyCode::Escape))
    );
    assert_eq!(
        profile.bindings[GameAction::Dook.index()].kbm_primary,
        Some(KeyMouseBinding::Mouse(MouseBtn::Left))
    );

    // Gamepad swap with East (shared with protected PauseBack) swaps with Crouch, never PauseBack.
    let res_pad = profile.rebind_gamepad(GameAction::Ragdoll, GamepadBinding::Button(PadButton::East));
    assert_eq!(res_pad.swapped_with, Some(GameAction::Crouch));
    assert_eq!(
        profile.bindings[GameAction::Crouch.index()].gamepad,
        Some(GamepadBinding::Button(PadButton::LeftShoulder))
    );
    assert_eq!(
        profile.bindings[GameAction::PauseBack.index()].gamepad,
        Some(GamepadBinding::Button(PadButton::East))
    );

    // Unbind refuses PauseBack and succeeds for regular actions.
    let rev_before = profile.revision;
    profile.unbind(GameAction::PauseBack, BindingSlot::KeyboardMouse);
    profile.unbind(GameAction::PauseBack, BindingSlot::Gamepad);
    assert_eq!(profile.revision, rev_before);
    assert!(profile.bindings[GameAction::PauseBack.index()].kbm_primary.is_some());
    assert!(profile.bindings[GameAction::PauseBack.index()].gamepad.is_some());

    profile.unbind(GameAction::Dook, BindingSlot::Gamepad);
    assert_eq!(profile.bindings[GameAction::Dook.index()].gamepad, None);
    assert!(profile.revision > rev_before);
}

#[test]
fn all_presets_are_conflict_free_and_preserve_kbm() {
    let mut profile = InputProfile::default_profile();
    profile.rebind_kbm(GameAction::Dook, KeyMouseBinding::Key(KeyCode::Z));
    let custom_dook = profile.bindings[GameAction::Dook.index()].kbm_primary;

    for preset in ControllerPreset::ALL {
        profile.apply_preset(preset);
        assert_eq!(profile.active_preset, preset);
        assert_eq!(
            profile.bindings[GameAction::Dook.index()].kbm_primary,
            custom_dook,
            "preset {:?} must preserve KBM bindings",
            preset
        );

        let mut pad_seen = HashSet::new();
        for action in GameAction::ALL {
            if action.is_required_nav() {
                continue;
            }
            if let Some(g) = profile.bindings[action.index()].gamepad {
                assert!(
                    pad_seen.insert(g),
                    "preset {:?} has conflicting gamepad binding {:?} on {:?}",
                    preset,
                    g,
                    action
                );
            }
        }
    }

    profile.apply_preset(ControllerPreset::GoatSim);
    assert_eq!(
        profile.bindings[GameAction::Ragdoll.index()].gamepad,
        Some(GamepadBinding::Button(PadButton::East))
    );
    assert_eq!(
        profile.bindings[GameAction::Interact.index()].gamepad,
        Some(GamepadBinding::Button(PadButton::LeftShoulder))
    );
    assert!(!profile.settings.southpaw_sticks);

    profile.apply_preset(ControllerPreset::BumperJumper);
    assert_eq!(
        profile.bindings[GameAction::Jump.index()].gamepad,
        Some(GamepadBinding::Button(PadButton::LeftShoulder))
    );
    assert_eq!(
        profile.bindings[GameAction::Ragdoll.index()].gamepad,
        Some(GamepadBinding::Button(PadButton::South))
    );

    profile.apply_preset(ControllerPreset::Southpaw);
    assert!(profile.settings.southpaw_sticks);
    assert_eq!(
        profile.bindings[GameAction::Sprint.index()].gamepad,
        Some(GamepadBinding::AxisPos(PadAxis::TriggerLeft))
    );
    assert_eq!(
        profile.bindings[GameAction::WearableAbility.index()].gamepad,
        Some(GamepadBinding::AxisPos(PadAxis::TriggerRight))
    );
}

#[test]
fn family_detection_and_glyph_badges() {
    assert_eq!(
        detect_controller_family("Sony DualSense Wireless Controller"),
        ControllerFamily::PlayStation
    );
    assert_eq!(
        detect_controller_family("Nintendo Switch Pro Controller"),
        ControllerFamily::Nintendo
    );
    assert_eq!(
        detect_controller_family("Xbox Series X Controller"),
        ControllerFamily::Xbox
    );
    assert_eq!(
        detect_controller_family("Generic USB Gamepad"),
        ControllerFamily::Generic
    );

    assert_eq!(
        ControllerGlyphStyle::Auto.resolve(ControllerFamily::PlayStation),
        ControllerFamily::PlayStation
    );
    assert_eq!(
        ControllerGlyphStyle::Nintendo.resolve(ControllerFamily::Xbox),
        ControllerFamily::Nintendo
    );

    let mut profile = InputProfile::default_profile();
    assert_eq!(
        profile.action_label(GameAction::Interact, InputDeviceKind::KeyboardMouse, ControllerFamily::Xbox),
        "[E]"
    );
    assert_eq!(
        profile.action_label(GameAction::Interact, InputDeviceKind::Gamepad, ControllerFamily::Xbox),
        "[X]"
    );
    assert_eq!(
        profile.action_label(GameAction::Interact, InputDeviceKind::Gamepad, ControllerFamily::PlayStation),
        "[□]"
    );
    assert_eq!(
        profile.action_label(GameAction::WearableAbility, InputDeviceKind::Gamepad, ControllerFamily::Xbox),
        "[LT]"
    );
    assert_eq!(
        profile.action_label(GameAction::WearableAbility, InputDeviceKind::Gamepad, ControllerFamily::PlayStation),
        "[L2]"
    );
    assert_eq!(
        profile.action_label(GameAction::WearableAbility, InputDeviceKind::Gamepad, ControllerFamily::Nintendo),
        "[ZL]"
    );

    profile.unbind(GameAction::Dook, BindingSlot::Gamepad);
    let mut buf = String::new();
    profile.write_action_badge(GameAction::Dook, InputDeviceKind::Gamepad, ControllerFamily::Xbox, &mut buf);
    assert_eq!(buf, "[Unbound]");
}

#[test]
fn shape_stick_2d_deadzone_curve_and_clamp() {
    assert_eq!(shape_stick_2d(0.05, 0.05, 0.15, 1.0), (0.0, 0.0));
    assert_eq!(shape_stick_2d(f32::NAN, 0.5, 0.15, 1.0), (0.0, 0.0));

    let (x, y) = shape_stick_2d(1.5, 1.5, 0.15, 1.0);
    let mag = (x * x + y * y).sqrt();
    assert!((mag - 1.0).abs() < 1e-4, "expected unit clamp, got {mag}");

    let (mid_lin, _) = shape_stick_2d(0.575, 0.0, 0.15, 1.0);
    assert!((mid_lin - 0.5).abs() < 1e-4, "expected ~0.5, got {mid_lin}");

    let (mid_curved, _) = shape_stick_2d(0.575, 0.0, 0.15, 2.0);
    assert!((mid_curved - 0.25).abs() < 1e-4, "expected ~0.25, got {mid_curved}");
}

#[test]
fn nav_repeater_edges_and_intervals() {
    let mut rep = NavRepeater::new();
    assert_eq!(rep.update(0, 0, 0.016), (0, 0));
    // Immediate fire on press.
    assert_eq!(rep.update(1, 0, 0.016), (1, 0));
    assert!(!rep.is_repeating());
    // Suppressed before initial delay.
    assert_eq!(rep.update(1, 0, NAV_INITIAL_DELAY_SECS - 0.05), (0, 0));
    // Fires once delay elapses.
    assert_eq!(rep.update(1, 0, 0.06), (1, 0));
    assert!(rep.is_repeating());
    // Fires again after repeat interval.
    assert_eq!(rep.update(1, 0, NAV_REPEAT_INTERVAL_SECS), (1, 0));
    // Direction change fires immediately.
    assert_eq!(rep.update(0, -1, 0.01), (0, -1));
    assert!(!rep.is_repeating());
    // Release resets state.
    assert_eq!(rep.update(0, 0, 0.016), (0, 0));
    assert_eq!(rep.update(1, 0, 0.016), (1, 0));
}

#[test]
fn persistence_round_trip_and_corrupt_input_resilience() {
    let mut profile = InputProfile::default_profile();
    profile.apply_preset(ControllerPreset::GoatSim);
    profile.settings.left_deadzone = 0.24;
    profile.settings.right_deadzone = 0.19;
    profile.settings.trigger_threshold = 0.50;
    profile.settings.look_sensitivity = 1.65;
    profile.settings.invert_look_y = true;
    profile.settings.invert_look_x = true;
    profile.settings.rumble_enabled = false;
    profile.settings.rumble_strength = 0.35;
    profile.settings.glyph_style = ControllerGlyphStyle::PlayStation;
    profile.rebind_kbm(GameAction::Interact, KeyMouseBinding::Key(KeyCode::F));

    let text = serialize_profile(&profile);
    let (loaded, warnings) = deserialize_profile(&text);
    assert!(warnings.is_empty(), "unexpected warnings: {warnings:?}");
    assert_eq!(loaded.active_preset, ControllerPreset::GoatSim);
    assert_eq!(loaded.bindings, profile.bindings);
    assert_eq!(loaded.settings, profile.settings);

    let corrupt = r#"
[unknown_section]
foo = bar

[settings]
left_deadzone = 99.0
right_deadzone = -5.0
look_sensitivity = not_a_number
invert_look_y = true

[kbm_primary]
pause_back = none
interact = key:Z
bad_action = key:Q
jump = invalid_token

[gamepad]
pause_back = none
"#;
    let (recovered, rec_warnings) = deserialize_profile(corrupt);
    assert!(!rec_warnings.is_empty());
    assert_eq!(recovered.settings.left_deadzone, MAX_DEADZONE);
    assert_eq!(recovered.settings.right_deadzone, MIN_DEADZONE);
    assert!(recovered.settings.invert_look_y);
    // Valid line preserved.
    assert_eq!(
        recovered.bindings[GameAction::Interact.index()].kbm_primary,
        Some(KeyMouseBinding::Key(KeyCode::Z))
    );
    // Invalid line kept default Jump.
    assert_eq!(
        recovered.bindings[GameAction::Jump.index()].kbm_primary,
        Some(KeyMouseBinding::Key(KeyCode::Space))
    );
    // Protected PauseBack restored.
    assert_eq!(
        recovered.bindings[GameAction::PauseBack.index()].kbm_primary,
        Some(KeyMouseBinding::Key(KeyCode::Escape))
    );
    assert_eq!(
        recovered.bindings[GameAction::PauseBack.index()].gamepad,
        Some(GamepadBinding::Button(PadButton::East))
    );
}
