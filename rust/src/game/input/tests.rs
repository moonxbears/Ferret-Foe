//! Pure Rust unit tests for input actions, smart-swap rebinding, presets, Southpaw sync,
//! Xbox/PS/Nintendo UI glyph families, `HoldButton` bindings, `TouchFrameInput`, mobile &
//! Bluetooth controller hotplug state machine, radial stick shaping, menu nav repeat, and
//! INI persistence.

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
use crate::game::input::touch_input::TouchFrameInput;
use crate::game::input::touch_policy::{
    DeviceSessionState, InputNotice, PlatformInputCaps, TouchControlsMode,
    should_show_touch_controls,
};
use std::collections::HashSet;

#[test]
fn actions_have_unique_ids_indices_and_touch_labels() {
    let mut ids = HashSet::new();
    for (i, action) in GameAction::ALL.iter().enumerate() {
        assert_eq!(action.index(), i);
        assert_eq!(GameAction::from_id(action.id()), Some(*action));
        assert!(ids.insert(action.id()), "duplicate id {}", action.id());
        assert!(
            !action.touch_label().is_empty(),
            "empty touch label on {:?}",
            action
        );
    }
    assert_eq!(GameAction::ALL.len(), GameAction::COUNT);
    assert_eq!(GameAction::from_id("pause_menu"), Some(GameAction::PauseMenu));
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

    // Verify ergonomic default improvements: Start -> PauseMenu, Hold L3 -> Respawn, Hold D-Left -> CancelEvent.
    assert_eq!(
        profile.bindings[GameAction::PauseMenu.index()].gamepad,
        Some(GamepadBinding::Button(PadButton::Start))
    );
    assert_eq!(
        profile.bindings[GameAction::PauseMenu.index()].kbm_primary,
        Some(KeyMouseBinding::Key(KeyCode::P))
    );
    assert_eq!(
        profile.bindings[GameAction::ToggleControls.index()].gamepad,
        None
    );
    assert_eq!(
        profile.bindings[GameAction::Respawn.index()].gamepad,
        Some(GamepadBinding::HoldButton(PadButton::LeftStick))
    );
    assert_eq!(
        profile.bindings[GameAction::CancelEvent.index()].gamepad,
        Some(GamepadBinding::HoldButton(PadButton::DpadLeft))
    );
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
fn all_presets_are_conflict_free_preserve_kbm_and_sync_southpaw() {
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
    assert_eq!(profile.move_stick_label(), "LS Move");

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
    assert_eq!(profile.move_stick_label(), "RS Move");
    assert_eq!(profile.look_stick_label(), "LS Look");
    assert_eq!(
        profile.bindings[GameAction::MoveForward.index()].gamepad,
        Some(GamepadBinding::AxisNeg(PadAxis::RightY))
    );
    assert_eq!(
        profile.bindings[GameAction::MoveRight.index()].gamepad,
        Some(GamepadBinding::AxisPos(PadAxis::RightX))
    );
    assert_eq!(
        profile.bindings[GameAction::Sprint.index()].gamepad,
        Some(GamepadBinding::AxisPos(PadAxis::TriggerLeft))
    );
    assert_eq!(
        profile.bindings[GameAction::WearableAbility.index()].gamepad,
        Some(GamepadBinding::AxisPos(PadAxis::TriggerRight))
    );

    // Toggling southpaw back off synchronizes Move actions back to Left Stick.
    profile.set_southpaw_sticks(false);
    assert_eq!(profile.move_stick_label(), "LS Move");
    assert_eq!(
        profile.bindings[GameAction::MoveForward.index()].gamepad,
        Some(GamepadBinding::AxisNeg(PadAxis::LeftY))
    );
}

#[test]
fn family_detection_glyph_badges_nintendo_ui_and_touch_labels() {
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

    // ControllerFamily UI confirm/cancel semantics per platform TRC.
    assert_eq!(ControllerFamily::Xbox.ui_confirm_label(), "A");
    assert_eq!(ControllerFamily::Xbox.ui_cancel_label(), "B");
    assert_eq!(ControllerFamily::PlayStation.ui_confirm_label(), "✕");
    assert_eq!(ControllerFamily::PlayStation.ui_cancel_label(), "○");
    assert_eq!(ControllerFamily::Nintendo.ui_confirm_button(), PadButton::East);
    assert_eq!(ControllerFamily::Nintendo.ui_cancel_button(), PadButton::South);
    assert_eq!(ControllerFamily::Nintendo.ui_confirm_label(), "A");
    assert_eq!(ControllerFamily::Nintendo.ui_cancel_label(), "B");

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
        profile.action_label(GameAction::Interact, InputDeviceKind::Touch, ControllerFamily::Xbox),
        "[Bite]"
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
    assert_eq!(
        profile.action_label(GameAction::Respawn, InputDeviceKind::Gamepad, ControllerFamily::Xbox),
        "[Hold L3]"
    );
    assert_eq!(
        profile.action_label(GameAction::Respawn, InputDeviceKind::Gamepad, ControllerFamily::Nintendo),
        "[Hold LS]"
    );
    assert_eq!(
        profile.action_label(GameAction::CancelEvent, InputDeviceKind::Gamepad, ControllerFamily::Xbox),
        "[Hold D-Left]"
    );
    // PauseBack resolves to Switch B (South) on Nintendo.
    assert_eq!(
        profile.action_label(GameAction::PauseBack, InputDeviceKind::Gamepad, ControllerFamily::Nintendo),
        "[B]"
    );
    assert_eq!(
        profile.action_label(GameAction::PauseMenu, InputDeviceKind::Gamepad, ControllerFamily::PlayStation),
        "[Options]"
    );
    assert_eq!(
        profile.action_label(GameAction::PauseMenu, InputDeviceKind::Touch, ControllerFamily::Xbox),
        "[Pause]"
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
fn nav_repeater_edges_intervals_and_reset() {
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
    // Reset clears latched repeat state immediately (e.g. on BT disconnect).
    rep.reset();
    assert!(!rep.is_repeating());
    assert_eq!(rep.update(1, 0, 0.016), (1, 0));
    // Direction change fires immediately.
    assert_eq!(rep.update(0, -1, 0.01), (0, -1));
    assert!(!rep.is_repeating());
}

#[test]
fn touch_frame_input_accumulates_pulses_and_look_deltas_and_clears() {
    let mut state = TouchFrameInput::ZERO;
    let mut frame_a = TouchFrameInput::ZERO;
    frame_a.move_x = 0.75;
    frame_a.move_z = -0.5;
    frame_a.look_delta_x_px = 12.0;
    frame_a.look_delta_y_px = -4.0;
    frame_a.set_held(GameAction::Sprint, true);
    frame_a.trigger_pulse(GameAction::Jump);
    state.apply_frame(frame_a);

    // Second update before physics tick: must preserve Jump pulse and accumulate look delta.
    let mut frame_b = TouchFrameInput::ZERO;
    frame_b.move_x = 0.8;
    frame_b.move_z = -0.6;
    frame_b.look_delta_x_px = 8.0;
    frame_b.look_delta_y_px = 1.5;
    frame_b.set_held(GameAction::Sprint, true);
    frame_b.trigger_pulse(GameAction::Dook);
    state.apply_frame(frame_b);

    assert!(state.is_held(GameAction::Sprint));
    assert!(state.has_pulse(GameAction::Jump));
    assert!(state.has_pulse(GameAction::Dook));
    let mask = state.effective_held_mask();
    assert_ne!(mask & (1u32 << GameAction::Jump.index()), 0);
    assert_ne!(mask & (1u32 << GameAction::Dook.index()), 0);
    assert_ne!(mask & (1u32 << GameAction::Sprint.index()), 0);

    let (dx, dy, pulses) = state.drain_transients();
    assert!((dx - 20.0).abs() < 1e-4);
    assert!((dy - (-2.5)).abs() < 1e-4);
    assert_ne!(pulses & (1u32 << GameAction::Jump.index()), 0);
    assert_ne!(pulses & (1u32 << GameAction::Dook.index()), 0);
    // Continuous state remains while transients are zeroed.
    assert!(state.is_held(GameAction::Sprint));
    assert!(!state.has_pulse(GameAction::Jump));
    assert_eq!(state.look_delta_x_px, 0.0);

    // NaN/Inf inputs sanitize to 0 and clear wipes everything.
    state.add_look_delta(f32::NAN, f32::INFINITY);
    assert_eq!(state.look_delta_x_px, 0.0);
    assert_eq!(state.look_delta_y_px, 0.0);
    state.clear();
    assert_eq!(state, TouchFrameInput::ZERO);
}

#[test]
fn mobile_startup_bluetooth_connect_disconnect_and_multi_controller_flow() {
    let mode = TouchControlsMode::Auto;
    let mut session = DeviceSessionState::new(PlatformInputCaps::MOBILE, mode);

    // 1. Mobile Android/iOS with no controller starts in Touch with screen controls ON.
    assert_eq!(session.active_device(), InputDeviceKind::Touch);
    assert!(session.should_show_touch_controls(mode));
    assert_eq!(session.connected_controller_count(), 0);

    // 2. Bluetooth controller connects -> switches to Gamepad, turns screen controls OFF, emits notice.
    let rev0 = session.device_revision();
    let t_conn = session.on_controller_connected(
        0,
        "DualSense Wireless Controller",
        true,
        mode,
        true,
    );
    assert!(t_conn.clear_touch_state);
    assert_eq!(session.active_device(), InputDeviceKind::Gamepad);
    assert_eq!(session.detected_family(), ControllerFamily::PlayStation);
    assert!(!session.should_show_touch_controls(mode));
    assert!(session.device_revision() > rev0);
    let notice = session.take_pending_notice().expect("expected connect notice");
    assert_eq!(
        notice,
        InputNotice::ControllerConnected {
            controller_name: "DualSense Wireless Controller".to_string(),
            family: ControllerFamily::PlayStation,
            touch_controls_hidden: true,
        }
    );
    assert!(notice.subtitle().contains("Touch controls off"));

    // 3. Accidental touch tap while BT controller is connected in Auto mode must NOT switch to Touch.
    assert!(!session.notify_touch_activity(mode));
    assert_eq!(session.active_device(), InputDeviceKind::Gamepad);
    assert!(!session.should_show_touch_controls(mode));

    // 4. Periodic empty hardware scan must NOT wipe simulated BT controller.
    let t_scan = session.reconcile_hardware_pads(&[], mode, true);
    assert!(!t_scan.clear_gamepad_state);
    assert_eq!(session.connected_controller_count(), 1);
    assert_eq!(session.active_device(), InputDeviceKind::Gamepad);

    // 5. Second BT controller connects -> disconnecting first fails over to second seamlessly.
    session.on_controller_connected(1, "Nintendo Switch Pro Controller", true, mode, true);
    assert_eq!(session.connected_controller_count(), 2);
    let _ = session.take_pending_notice();

    let t_disc_first = session.on_controller_disconnected(1, mode, true);
    assert!(t_disc_first.clear_gamepad_state);
    assert_eq!(session.connected_controller_count(), 1);
    assert_eq!(session.active_joy_device(), Some(0));
    assert_eq!(session.active_device(), InputDeviceKind::Gamepad);
    assert!(!session.should_show_touch_controls(mode));

    // 6. Disconnecting last BT controller on mobile clears stuck inputs, returns to Touch, turns ON screen controls.
    let t_disc_last = session.on_controller_disconnected(0, mode, true);
    assert!(t_disc_last.clear_gamepad_state);
    assert_eq!(session.connected_controller_count(), 0);
    assert_eq!(session.active_joy_device(), None);
    assert_eq!(session.active_device(), InputDeviceKind::Touch);
    assert!(session.should_show_touch_controls(mode));
    let disc_notice = session
        .take_pending_notice()
        .expect("expected disconnect notice");
    assert_eq!(
        disc_notice,
        InputNotice::ControllerDisconnected {
            previous_name: "DualSense Wireless Controller".to_string(),
            touch_controls_restored: true,
        }
    );
    assert!(disc_notice.subtitle().contains("Touch controls on"));
}

#[test]
fn desktop_main_input_switching_and_touch_controls_modes() {
    let mut mode = TouchControlsMode::Auto;
    let mut session = DeviceSessionState::new(PlatformInputCaps::DESKTOP, mode);
    assert_eq!(session.active_device(), InputDeviceKind::KeyboardMouse);
    assert!(!session.should_show_touch_controls(mode));

    // Connect Xbox controller on desktop -> Gamepad; disconnect -> returns to KeyboardMouse.
    session.on_controller_connected(0, "Xbox Series X Controller", true, mode, true);
    assert_eq!(session.active_device(), InputDeviceKind::Gamepad);
    assert!(!session.should_show_touch_controls(mode));
    let _ = session.take_pending_notice();

    // KBM activity switches main input dynamically to KeyboardMouse even while controller is plugged in.
    assert!(session.notify_kbm_activity());
    assert_eq!(session.active_device(), InputDeviceKind::KeyboardMouse);

    // Gamepad activity switches back to Gamepad.
    assert!(session.notify_gamepad_activity(0, "Xbox Series X Controller"));
    assert_eq!(session.active_device(), InputDeviceKind::Gamepad);

    // Disconnect on desktop -> KeyboardMouse, touch_controls_restored == false.
    session.on_controller_disconnected(0, mode, true);
    assert_eq!(session.active_device(), InputDeviceKind::KeyboardMouse);
    assert_eq!(
        session.take_pending_notice(),
        Some(InputNotice::ControllerDisconnected {
            previous_name: "Xbox Series X Controller".to_string(),
            touch_controls_restored: false,
        })
    );

    // TouchControlsMode::AlwaysOn shows touch controls even on desktop.
    mode = TouchControlsMode::AlwaysOn;
    session.on_touch_controls_mode_changed(mode);
    assert_eq!(session.active_device(), InputDeviceKind::Touch);
    assert!(session.should_show_touch_controls(mode));

    // TouchControlsMode::Off hides touch controls and switches back off Touch.
    mode = TouchControlsMode::Off;
    let t_off = session.on_touch_controls_mode_changed(mode);
    assert!(t_off.clear_touch_state);
    assert!(!session.should_show_touch_controls(mode));
    assert_eq!(session.active_device(), InputDeviceKind::KeyboardMouse);
    assert!(!session.notify_touch_activity(mode));

    // Verify helper cycling & pure visibility function.
    assert_eq!(TouchControlsMode::Auto.step(1), TouchControlsMode::AlwaysOn);
    assert_eq!(TouchControlsMode::AlwaysOn.step(1), TouchControlsMode::Off);
    assert_eq!(TouchControlsMode::Off.step(1), TouchControlsMode::Auto);
    assert_eq!(TouchControlsMode::Auto.step(-1), TouchControlsMode::Off);
    assert!(should_show_touch_controls(
        TouchControlsMode::AlwaysOn,
        InputDeviceKind::Gamepad,
        true
    ));
    assert!(!should_show_touch_controls(
        TouchControlsMode::Auto,
        InputDeviceKind::Touch,
        true
    ));

    // Touchscreen laptop (is_mobile_os == false, has_touchscreen == true) starts in KBM and
    // falls back to KBM on USB controller disconnect, while still allowing explicit touch taps.
    let laptop_caps = PlatformInputCaps {
        is_mobile_os: false,
        has_touchscreen: true,
    };
    let mut laptop = DeviceSessionState::new(laptop_caps, TouchControlsMode::Auto);
    assert_eq!(laptop.active_device(), InputDeviceKind::KeyboardMouse);
    assert!(!laptop.should_show_touch_controls(TouchControlsMode::Auto));
    laptop.on_controller_connected(0, "Xbox Series X Controller", true, TouchControlsMode::Auto, false);
    laptop.on_controller_disconnected(0, TouchControlsMode::Auto, false);
    assert_eq!(laptop.active_device(), InputDeviceKind::KeyboardMouse);
    assert!(!laptop.should_show_touch_controls(TouchControlsMode::Auto));
    assert!(laptop.notify_touch_activity(TouchControlsMode::Auto));
    assert_eq!(laptop.active_device(), InputDeviceKind::Touch);
    assert!(laptop.should_show_touch_controls(TouchControlsMode::Auto));

    // Verify that on mobile with 0 hardware/BT controllers (even after a prior synthetic joypad
    // event), toggling TouchControlsMode Off -> Auto / AlwaysOn never gets stuck on Gamepad.
    let mut mobile_synth = DeviceSessionState::new(PlatformInputCaps::MOBILE, TouchControlsMode::Auto);
    assert_eq!(mobile_synth.active_device(), InputDeviceKind::Touch);
    mobile_synth.notify_gamepad_activity(0, "");
    assert_eq!(mobile_synth.connected_controller_count(), 0);
    assert_eq!(mobile_synth.active_device(), InputDeviceKind::Gamepad);
    // Switch back to Touch, then toggle Off -> should go to KBM (not Gamepad since 0 connected pads).
    assert!(mobile_synth.notify_touch_activity(TouchControlsMode::Auto));
    mobile_synth.on_touch_controls_mode_changed(TouchControlsMode::Off);
    assert_eq!(mobile_synth.active_device(), InputDeviceKind::KeyboardMouse);
    assert!(!mobile_synth.should_show_touch_controls(TouchControlsMode::Off));
    // Toggle back to Auto on mobile with 0 connected controllers -> restores Touch + screen controls ON.
    mobile_synth.on_touch_controls_mode_changed(TouchControlsMode::Auto);
    assert_eq!(mobile_synth.active_device(), InputDeviceKind::Touch);
    assert!(mobile_synth.should_show_touch_controls(TouchControlsMode::Auto));
    // Even if currently on synthetic Gamepad, switching to Auto or AlwaysOn on mobile with 0 HW pads restores Touch.
    mobile_synth.notify_gamepad_activity(0, "");
    mobile_synth.on_touch_controls_mode_changed(TouchControlsMode::Auto);
    assert_eq!(mobile_synth.active_device(), InputDeviceKind::Touch);
    assert!(mobile_synth.should_show_touch_controls(TouchControlsMode::Auto));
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
    profile.settings.touch_controls_mode = TouchControlsMode::AlwaysOn;
    profile.rebind_kbm(GameAction::Interact, KeyMouseBinding::Key(KeyCode::F));

    let text = serialize_profile(&profile);
    assert!(text.contains("hold_btn:left_stick"));
    assert!(text.contains("touch_controls_mode = always_on"));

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
touch_controls_mode = bogus_mode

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
    assert_eq!(
        recovered.settings.touch_controls_mode,
        TouchControlsMode::Auto
    );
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
