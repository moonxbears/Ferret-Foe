## Headless verification suite for the canonical input & controller system: synthetic analog
## joypad motion (ferret movement + camera yaw orbit), dynamic KBM/Gamepad HUD badge switching,
## joypad button actions & mutually exclusive modal toggles (Controls, Map, Wardrobe, Journal),
## smart conflict-swap remapping, controller presets, INI persistence reload round-trip, and clean
## switch-back to Keyboard & Mouse with pristine teardown and zero orphan nodes.
extends SceneTree

const MAIN_SCENE := preload("res://scenes/main.tscn")

const JOY_DEVICE_ID: int = 0
const SETTLE_PHYSICS_FRAMES: int = 16
const HUD_REFRESH_FRAMES: int = 10
const STICK_MOVE_FRAMES: int = 24
const STICK_LOOK_FRAMES: int = 20
const BUTTON_HOLD_FRAMES: int = 4
const BUTTON_RELEASE_FRAMES: int = 4
const JUMP_SAMPLE_FRAMES: int = 14
const RAGDOLL_SETTLE_FRAMES: int = 8
const EXIT_DRAIN_FRAMES: int = 4

const STICK_FORWARD_AXIS: float = -0.95
const STICK_LOOK_RIGHT_AXIS: float = 0.85
const MIN_ANALOG_MOVE_M: float = 1.0
const MIN_CAMERA_YAW_DELTA_RAD: float = 0.15
const MIN_JUMP_RISE_M: float = 0.35

const EXPECTED_PRESETS: Array[String] = [
	"goat_sim",
	"bumper_jumper",
	"southpaw",
	"default",
]

var _failures: Array[String] = []
var _checks_passed: int = 0
var _started: bool = false


func _initialize() -> void:
	if _started:
		return
	_started = true
	call_deferred("_run_checks")


func _fail(msg: String) -> void:
	_failures.append(msg)
	push_error("FAIL: %s" % msg)


func _pass(label: String, detail: String) -> void:
	_checks_passed += 1
	print("OK [%s]: %s" % [label, detail])


func _is_finite_vec3(v: Vector3) -> bool:
	return is_finite(v.x) and is_finite(v.y) and is_finite(v.z)


func _step_physics(count: int) -> void:
	for _i in range(count):
		await physics_frame


func _step_hud(count: int) -> void:
	for _i in range(count):
		await process_frame


func _get_input_state(game_root: Node3D) -> Dictionary:
	var raw: Variant = game_root.call("debug_input_state")
	if raw is Dictionary:
		return raw as Dictionary
	return {}


func _get_ferret_state(game_root: Node3D) -> Dictionary:
	var raw: Variant = game_root.call("debug_ferret_state")
	if raw is Dictionary:
		return raw as Dictionary
	return {}


func _send_joy_axis(axis: JoyAxis, value: float) -> void:
	var ev := InputEventJoypadMotion.new()
	ev.device = JOY_DEVICE_ID
	ev.axis = axis
	ev.axis_value = value
	Input.parse_input_event(ev)


func _send_joy_button(button: JoyButton, pressed: bool) -> void:
	var ev := InputEventJoypadButton.new()
	ev.device = JOY_DEVICE_ID
	ev.button_index = button
	ev.pressed = pressed
	Input.parse_input_event(ev)


func _tap_joy_button(button: JoyButton) -> void:
	_send_joy_button(button, true)
	await _step_physics(BUTTON_HOLD_FRAMES)
	_send_joy_button(button, false)
	await _step_physics(BUTTON_RELEASE_FRAMES)


func _send_key(keycode: Key, pressed: bool) -> void:
	var ev := InputEventKey.new()
	ev.keycode = keycode
	ev.physical_keycode = keycode
	ev.pressed = pressed
	ev.echo = false
	Input.parse_input_event(ev)


func _release_all_synthetic_inputs() -> void:
	_send_joy_axis(JOY_AXIS_LEFT_X, 0.0)
	_send_joy_axis(JOY_AXIS_LEFT_Y, 0.0)
	_send_joy_axis(JOY_AXIS_RIGHT_X, 0.0)
	_send_joy_axis(JOY_AXIS_RIGHT_Y, 0.0)
	_send_joy_axis(JOY_AXIS_TRIGGER_LEFT, 0.0)
	_send_joy_axis(JOY_AXIS_TRIGGER_RIGHT, 0.0)
	_send_joy_button(JOY_BUTTON_A, false)
	_send_joy_button(JOY_BUTTON_B, false)
	_send_joy_button(JOY_BUTTON_X, false)
	_send_joy_button(JOY_BUTTON_Y, false)
	_send_joy_button(JOY_BUTTON_LEFT_SHOULDER, false)
	_send_joy_button(JOY_BUTTON_RIGHT_SHOULDER, false)
	_send_joy_button(JOY_BUTTON_START, false)
	_send_joy_button(JOY_BUTTON_BACK, false)
	_send_joy_button(JOY_BUTTON_DPAD_UP, false)
	_send_joy_button(JOY_BUTTON_DPAD_DOWN, false)
	_send_key(KEY_W, false)


func _find_controls_hud_text(node: Node) -> String:
	if node is Label:
		var lbl_text: String = (node as Label).text
		if lbl_text.contains("Move |") and (lbl_text.contains("Controls") or lbl_text.contains("Pause")):
			return lbl_text
	for child in node.get_children():
		var found: String = _find_controls_hud_text(child)
		if not found.is_empty():
			return found
	return ""


func _get_menu_state(game_root: Node3D) -> Dictionary:
	var raw: Variant = game_root.call("debug_menu_state")
	if raw is Dictionary:
		return raw as Dictionary
	return {}


func _get_controls_hud_text(game_root: Node3D) -> String:
	var hud_layer: Node = game_root.find_child("HudLayer", true, false)
	if hud_layer == null:
		return ""
	return _find_controls_hud_text(hud_layer)


func _check_initial_kbm_hud(game_root: Node3D) -> void:
	var ok: bool = true
	await _step_hud(HUD_REFRESH_FRAMES)
	var st: Dictionary = _get_input_state(game_root)
	var device: String = String(st.get("active_device", ""))
	if device != "KeyboardMouse":
		_fail("Expected initial active_device == 'KeyboardMouse', got '%s'" % device)
		ok = false

	var hud_text: String = _get_controls_hud_text(game_root)
	if not hud_text.contains("WASD") or not hud_text.contains("[E]"):
		_fail("Expected initial KBM HUD hint with 'WASD' and '[E]', got: '%s'" % hud_text)
		ok = false

	if ok:
		_pass("initial_kbm_hud", "device=%s hud='%s'" % [device, hud_text.replace("\n", " / ")])


func _check_analog_stick_motion_and_gamepad_hud(game_root: Node3D) -> void:
	var ok: bool = true
	var fs0: Dictionary = _get_ferret_state(game_root)
	var st0: Dictionary = _get_input_state(game_root)
	var pos0: Vector3 = fs0.get("pos", Vector3.ZERO) as Vector3
	var yaw0: float = float(st0.get("camera_yaw", 0.0))

	# Drive Left Stick forward and assert analog ferret displacement + Gamepad switch.
	_send_joy_axis(JOY_AXIS_LEFT_Y, STICK_FORWARD_AXIS)
	await _step_physics(STICK_MOVE_FRAMES)
	_send_joy_axis(JOY_AXIS_LEFT_Y, 0.0)
	await _step_physics(2)

	var fs1: Dictionary = _get_ferret_state(game_root)
	var pos1: Vector3 = fs1.get("pos", Vector3.ZERO) as Vector3
	var move_dist_m: float = Vector2(pos1.x - pos0.x, pos1.z - pos0.z).length()
	if not _is_finite_vec3(pos0) or not _is_finite_vec3(pos1) or move_dist_m < MIN_ANALOG_MOVE_M:
		_fail("Left Stick forward did not move ferret enough: dist=%.3f m (min=%.2f m)" % [
			move_dist_m, MIN_ANALOG_MOVE_M,
		])
		ok = false

	# Drive Right Stick right and assert camera yaw orbit.
	_send_joy_axis(JOY_AXIS_RIGHT_X, STICK_LOOK_RIGHT_AXIS)
	await _step_physics(STICK_LOOK_FRAMES)
	_send_joy_axis(JOY_AXIS_RIGHT_X, 0.0)
	await _step_hud(HUD_REFRESH_FRAMES)

	var st1: Dictionary = _get_input_state(game_root)
	var device: String = String(st1.get("active_device", ""))
	if device != "Gamepad":
		_fail("Expected active_device == 'Gamepad' after stick motion, got '%s'" % device)
		ok = false

	var yaw1: float = float(st1.get("camera_yaw", yaw0))
	var yaw_delta_rad: float = absf(yaw1 - yaw0)
	if not is_finite(yaw1) or yaw_delta_rad < MIN_CAMERA_YAW_DELTA_RAD:
		_fail("Right Stick look did not orbit camera enough: delta=%.3f rad (min=%.2f rad)" % [
			yaw_delta_rad, MIN_CAMERA_YAW_DELTA_RAD,
		])
		ok = false

	var hud_text: String = _get_controls_hud_text(game_root)
	var debug_hint: String = String(st1.get("controls_hint_text", ""))
	if hud_text != debug_hint:
		_fail("Live HUD label '%s' diverged from controls_hint_text '%s'" % [hud_text, debug_hint])
		ok = false
	var required_tokens: Array[String] = ["LS Move", "[A]", "[X]", "[RB]", "[LT]", "[Menu] Pause"]
	for token in required_tokens:
		if not hud_text.contains(token):
			_fail("Gamepad HUD hint missing '%s': '%s'" % [token, hud_text])
			ok = false
	if String(st1.get("respawn_badge", "")) != "[Hold L3]":
		_fail("Expected Hold L3 Respawn badge '[Hold L3]', got '%s'" % String(st1.get("respawn_badge", "")))
		ok = false
	if String(st1.get("cancel_event_badge", "")) != "[Hold D-Left]":
		_fail("Expected Hold D-Left CancelEvent badge '[Hold D-Left]', got '%s'" % String(st1.get("cancel_event_badge", "")))
		ok = false

	if ok:
		_pass(
			"analog_sticks_and_gamepad_hud",
			"device=%s move=%.2fm yaw_delta=%.2frad badges=%s/%s/%s/%s" % [
				device,
				move_dist_m,
				yaw_delta_rad,
				String(st1.get("jump_badge", "")),
				String(st1.get("interact_badge", "")),
				String(st1.get("attack_badge", "")),
				String(st1.get("ability_badge", "")),
			]
		)


func _check_joypad_actions_and_modals(game_root: Node3D) -> void:
	var ok: bool = true

	# A -> Jump (measure peak vertical height increase).
	var fs_pre_jump: Dictionary = _get_ferret_state(game_root)
	var base_y_m: float = (fs_pre_jump.get("pos", Vector3.ZERO) as Vector3).y
	var max_y_m: float = base_y_m
	_send_joy_button(JOY_BUTTON_A, true)
	for _tick in range(JUMP_SAMPLE_FRAMES):
		await physics_frame
		var fs_j: Dictionary = _get_ferret_state(game_root)
		max_y_m = maxf(max_y_m, (fs_j.get("pos", Vector3.ZERO) as Vector3).y)
	_send_joy_button(JOY_BUTTON_A, false)
	await _step_physics(SETTLE_PHYSICS_FRAMES)

	var jump_rise_m: float = max_y_m - base_y_m
	if jump_rise_m < MIN_JUMP_RISE_M:
		_fail("Joypad A jump rise too small: %.3f m (min=%.2f m)" % [jump_rise_m, MIN_JUMP_RISE_M])
		ok = false

	# LB -> Enter Ragdoll.
	await _tap_joy_button(JOY_BUTTON_LEFT_SHOULDER)
	await _step_physics(RAGDOLL_SETTLE_FRAMES)
	var fs_rag: Dictionary = _get_ferret_state(game_root)
	if not bool(fs_rag.get("is_ragdolled", false)):
		_fail("Joypad LB did not enter ragdoll state")
		ok = false

	# A -> Recover from Ragdoll.
	await _tap_joy_button(JOY_BUTTON_A)
	await _step_physics(RAGDOLL_SETTLE_FRAMES)
	var fs_rec: Dictionary = _get_ferret_state(game_root)
	if bool(fs_rec.get("is_ragdolled", true)):
		_fail("Joypad A did not recover from ragdoll state")
		ok = false

	# Start -> Escape Menu open (canonical PauseMenu); B -> Escape Menu close.
	await _tap_joy_button(JOY_BUTTON_START)
	var ms_esc_open: Dictionary = _get_menu_state(game_root)
	if not bool(ms_esc_open.get("escape_menu_visible", false)) or not bool(ms_esc_open.get("physics_paused", false)):
		_fail("Joypad Start did not open paused Escape Menu: %s" % str(ms_esc_open))
		ok = false
	await _tap_joy_button(JOY_BUTTON_B)
	var ms_esc_closed: Dictionary = _get_menu_state(game_root)
	if bool(ms_esc_closed.get("escape_menu_visible", true)) or bool(ms_esc_closed.get("physics_paused", true)):
		_fail("Joypad B did not close Escape Menu cleanly: %s" % str(ms_esc_closed))
		ok = false

	# K -> ControlsMenu open; Joypad B -> ControlsMenu close.
	_send_key(KEY_K, true)
	await _step_physics(BUTTON_HOLD_FRAMES)
	_send_key(KEY_K, false)
	await _step_physics(BUTTON_RELEASE_FRAMES)
	var st_ctrl_open: Dictionary = _get_input_state(game_root)
	if not bool(st_ctrl_open.get("controls_menu_visible", false)):
		_fail("Key K did not open ControlsMenu")
		ok = false
	await _tap_joy_button(JOY_BUTTON_B)
	var st_ctrl_closed: Dictionary = _get_input_state(game_root)
	if bool(st_ctrl_closed.get("controls_menu_visible", true)):
		_fail("Joypad B did not close ControlsMenu")
		ok = false

	# Back -> Master Map open.
	await _tap_joy_button(JOY_BUTTON_BACK)
	var st_map: Dictionary = _get_input_state(game_root)
	if not bool(st_map.get("map_visible", false)):
		_fail("Joypad Back did not open Master Map")
		ok = false

	# D-Pad Up -> Wardrobe open (mutually exclusive closes Map).
	await _tap_joy_button(JOY_BUTTON_DPAD_UP)
	var st_wardrobe: Dictionary = _get_input_state(game_root)
	if not bool(st_wardrobe.get("wardrobe_visible", false)) or bool(st_wardrobe.get("map_visible", true)):
		_fail("Joypad D-Pad Up did not switch exclusively to Wardrobe: %s" % str(st_wardrobe))
		ok = false

	# D-Pad Down -> Activity Journal open (mutually exclusive closes Wardrobe).
	await _tap_joy_button(JOY_BUTTON_DPAD_DOWN)
	var st_journal: Dictionary = _get_input_state(game_root)
	if not bool(st_journal.get("journal_visible", false)) or bool(st_journal.get("wardrobe_visible", true)):
		_fail("Joypad D-Pad Down did not switch exclusively to Activity Journal: %s" % str(st_journal))
		ok = false

	# B -> Close active modal cleanly.
	await _tap_joy_button(JOY_BUTTON_B)
	var st_clear: Dictionary = _get_input_state(game_root)
	if (
		bool(st_clear.get("controls_menu_visible", true))
		or bool(st_clear.get("map_visible", true))
		or bool(st_clear.get("wardrobe_visible", true))
		or bool(st_clear.get("journal_visible", true))
	):
		_fail("Joypad B did not close active modal cleanly: %s" % str(st_clear))
		ok = false

	if ok:
		_pass(
			"joypad_actions_and_modals",
			"jump_rise=%.2fm ragdoll/recover ok; Start/Back/D-PadUp/D-PadDown/B transitions clean" % jump_rise_m
		)


func _check_remap_smart_swap_and_hud_update(game_root: Node3D) -> void:
	var ok: bool = true
	var raw_res: Variant = game_root.call("debug_rebind_gamepad_action", "interact", "PadA")
	if not (raw_res is Dictionary):
		_fail("debug_rebind_gamepad_action did not return Dictionary")
		return
	var res: Dictionary = raw_res as Dictionary
	if not bool(res.get("ok", false)) or not bool(res.get("saved", false)):
		_fail("Rebind interact -> PadA failed: %s" % str(res))
		ok = false
	if String(res.get("swapped_with", "")) != "jump":
		_fail("Expected smart conflict swap with 'jump', got: %s" % str(res))
		ok = false
	if String(res.get("interact_gamepad_label", "")) != "A" or String(res.get("jump_gamepad_label", "")) != "X":
		_fail("Unexpected labels after swap (expected interact=A, jump=X): %s" % str(res))
		ok = false

	await _step_hud(HUD_REFRESH_FRAMES)
	var st: Dictionary = _get_input_state(game_root)
	var hud_text: String = _get_controls_hud_text(game_root)
	if String(st.get("interact_badge", "")) != "[A]" or String(st.get("jump_badge", "")) != "[X]":
		_fail("debug_input_state badges did not reflect swap: interact='%s' jump='%s'" % [
			String(st.get("interact_badge", "")), String(st.get("jump_badge", "")),
		])
		ok = false
	if not hud_text.contains("[A] Bite") or not hud_text.contains("[X] Jump"):
		_fail("HUD controls hint did not update after smart swap: '%s'" % hud_text)
		ok = false

	if ok:
		_pass("remap_smart_swap_and_hud", "interact=A swapped_with=jump -> jump=X; HUD updated immediately")


func _check_presets_and_persistence_roundtrip(game_root: Node3D) -> void:
	var ok: bool = true

	# Cycle all 4 presets and verify active preset matches.
	for preset_id in EXPECTED_PRESETS:
		var applied: bool = bool(game_root.call("debug_apply_controller_preset", preset_id))
		if not applied:
			_fail("debug_apply_controller_preset('%s') returned false" % preset_id)
			ok = false
			continue
		var st_p: Dictionary = _get_input_state(game_root)
		if String(st_p.get("preset", "")) != preset_id:
			_fail("Expected active preset '%s', got '%s'" % [preset_id, String(st_p.get("preset", ""))])
			ok = false
		if preset_id == "southpaw":
			await _step_hud(HUD_REFRESH_FRAMES)
			var st_sp: Dictionary = _get_input_state(game_root)
			var sp_hud: String = _get_controls_hud_text(game_root)
			if not bool(st_sp.get("southpaw_sticks", false)) or String(st_sp.get("move_stick_label", "")) != "RS Move":
				_fail("Southpaw preset did not enable southpaw_sticks/RS Move: %s" % str(st_sp))
				ok = false
			if not sp_hud.contains("RS Move"):
				_fail("Southpaw HUD hint missing 'RS Move': '%s'" % sp_hud)
				ok = false
			# Verify Right Stick moves ferret in Southpaw while Left Stick orbits camera.
			var sp_pos0: Vector3 = _get_ferret_state(game_root).get("pos", Vector3.ZERO) as Vector3
			var sp_yaw0: float = float(st_sp.get("camera_yaw", 0.0))
			_send_joy_axis(JOY_AXIS_RIGHT_Y, STICK_FORWARD_AXIS)
			await _step_physics(STICK_MOVE_FRAMES)
			_send_joy_axis(JOY_AXIS_RIGHT_Y, 0.0)
			_send_joy_axis(JOY_AXIS_LEFT_X, STICK_LOOK_RIGHT_AXIS)
			await _step_physics(STICK_LOOK_FRAMES)
			_send_joy_axis(JOY_AXIS_LEFT_X, 0.0)
			await _step_physics(2)
			var sp_pos1: Vector3 = _get_ferret_state(game_root).get("pos", Vector3.ZERO) as Vector3
			var sp_yaw1: float = float(_get_input_state(game_root).get("camera_yaw", sp_yaw0))
			var sp_move_m: float = Vector2(sp_pos1.x - sp_pos0.x, sp_pos1.z - sp_pos0.z).length()
			var sp_yaw_delta: float = absf(sp_yaw1 - sp_yaw0)
			if sp_move_m < MIN_ANALOG_MOVE_M:
				_fail("Southpaw Right Stick did not move ferret enough: %.3f m" % sp_move_m)
				ok = false
			if sp_yaw_delta < MIN_CAMERA_YAW_DELTA_RAD:
				_fail("Southpaw Left Stick did not orbit camera enough: %.3f rad" % sp_yaw_delta)
				ok = false

	# Verify PlayStation & Nintendo glyph family live HUD switching.
	game_root.call("debug_set_glyph_style", "playstation")
	await _step_hud(HUD_REFRESH_FRAMES)
	var ps_hud: String = _get_controls_hud_text(game_root)
	if not ps_hud.contains("[✕]") or not ps_hud.contains("[□]") or not ps_hud.contains("[Options] Pause"):
		_fail("PlayStation glyph HUD mismatch: '%s'" % ps_hud)
		ok = false
	game_root.call("debug_set_glyph_style", "nintendo")
	await _step_hud(HUD_REFRESH_FRAMES)
	var nin_hud: String = _get_controls_hud_text(game_root)
	if not nin_hud.contains("[B] Jump") or not nin_hud.contains("[Y] Bite") or not nin_hud.contains("[+] Pause"):
		_fail("Nintendo glyph HUD mismatch: '%s'" % nin_hud)
		ok = false
	game_root.call("debug_set_glyph_style", "auto")
	await _step_hud(HUD_REFRESH_FRAMES)

	# Rebind custom action, reload config from disk, and verify persistence survives reload.
	var rebind_raw: Variant = game_root.call("debug_rebind_gamepad_action", "interact", "PadA")
	if not (rebind_raw is Dictionary) or not bool((rebind_raw as Dictionary).get("saved", false)):
		_fail("Failed to persist custom interact -> PadA binding before reload check")
		ok = false

	var reload_raw: Variant = game_root.call("debug_reload_controls")
	if not (reload_raw is Dictionary):
		_fail("debug_reload_controls did not return Dictionary")
		return
	var reload_st: Dictionary = reload_raw as Dictionary
	if not bool(reload_st.get("ok", false)) or int(reload_st.get("warning_count", -1)) != 0:
		_fail("Reload returned errors/warnings: %s" % str(reload_st))
		ok = false
	if (
		String(reload_st.get("interact_gamepad_label", "")) != "A"
		or String(reload_st.get("jump_gamepad_label", "")) != "X"
	):
		_fail("Custom binding did not survive reload: %s" % str(reload_st))
		ok = false

	# Leave user://controls_config.cfg pristine.
	game_root.call("debug_reset_controls")
	await _step_hud(HUD_REFRESH_FRAMES)

	if ok:
		_pass("presets_and_persistence_roundtrip", "all 4 presets applied; interact=A / jump=X survived reload with 0 warnings")


func _check_switch_back_to_kbm(game_root: Node3D) -> void:
	var ok: bool = true
	_send_key(KEY_W, true)
	await _step_physics(BUTTON_HOLD_FRAMES)
	_send_key(KEY_W, false)
	await _step_hud(HUD_REFRESH_FRAMES)

	var st: Dictionary = _get_input_state(game_root)
	var device: String = String(st.get("active_device", ""))
	if device != "KeyboardMouse":
		_fail("Expected active_device == 'KeyboardMouse' after KEY_W, got '%s'" % device)
		ok = false

	var hud_text: String = _get_controls_hud_text(game_root)
	if not hud_text.contains("WASD") or not hud_text.contains("[E]"):
		_fail("Expected HUD hint to revert to KBM ('WASD', '[E]'), got: '%s'" % hud_text)
		ok = false

	if ok:
		_pass("switch_back_to_kbm", "device=%s hud='%s'" % [device, hud_text.replace("\n", " / ")])


func _run_checks() -> void:
	var game_root: Node3D = MAIN_SCENE.instantiate() as Node3D
	if game_root == null:
		_fail("Failed to instantiate res://scenes/main.tscn as Node3D")
		quit(1)
		return
	root.add_child(game_root)

	game_root.call("debug_reset_controls")
	await _step_physics(SETTLE_PHYSICS_FRAMES)

	await _check_initial_kbm_hud(game_root)
	await _check_analog_stick_motion_and_gamepad_hud(game_root)
	await _check_joypad_actions_and_modals(game_root)
	await _check_remap_smart_swap_and_hud_update(game_root)
	await _check_presets_and_persistence_roundtrip(game_root)
	await _check_switch_back_to_kbm(game_root)

	_finish(game_root)


func _finish(game_root: Node3D) -> void:
	_release_all_synthetic_inputs()
	game_root.call("debug_reset_controls")
	game_root.call("debug_clear_input")
	game_root.queue_free()
	for _i in range(EXIT_DRAIN_FRAMES):
		await process_frame

	var orphans: int = int(Performance.get_monitor(Performance.OBJECT_ORPHAN_NODE_COUNT))
	if orphans != 0:
		_fail("Orphan nodes detected after teardown: %d" % orphans)

	if _failures.is_empty():
		print("PASS: test_controller_input passed %d/%d checks with 0 orphan nodes" % [_checks_passed, _checks_passed])
		quit(0)
	else:
		push_error("test_controller_input failed with %d error(s) (%d checks passed)" % [_failures.size(), _checks_passed])
		quit(1)
