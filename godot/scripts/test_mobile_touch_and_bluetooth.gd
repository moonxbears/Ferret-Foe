## Headless verification suite for mobile Android/iOS on-screen touch controls, Bluetooth
## controller connect/disconnect hotplug switching, multi-touch virtual joystick + camera drag +
## action buttons, modal auto-hide/restore, PlayStation/Nintendo/Xbox glyph families + Southpaw,
## dynamic KBM <-> Gamepad <-> Touch main-input switching, TouchControlsMode INI persistence,
## and pristine zero-orphan teardown.
extends SceneTree

const MAIN_SCENE := preload("res://scenes/main.tscn")

const CONTROLS_CFG_PATH: String = "user://controls_config.cfg"
const VIEWPORT_WIDTH_PX: int = 1280
const VIEWPORT_HEIGHT_PX: int = 720

const JOY_DEVICE_ID: int = 0
const SETTLE_PHYSICS_FRAMES: int = 16
const HUD_REFRESH_FRAMES: int = 8
const TOUCH_MOVE_FRAMES: int = 24
const TOUCH_LOOK_FRAMES: int = 10
const JUMP_SAMPLE_FRAMES: int = 16
const RAGDOLL_SETTLE_FRAMES: int = 8
const DISCONNECT_DAMP_FRAMES: int = 100
const DISCONNECT_STILL_FRAMES: int = 24
const EXIT_DRAIN_FRAMES: int = 4

const MIN_TOUCH_MOVE_M: float = 0.85
const MIN_CAMERA_YAW_DELTA_RAD: float = 0.12
const MIN_JUMP_RISE_M: float = 0.35
const MAX_POST_DISCONNECT_SPEED_MPS: float = 0.50
const MAX_POST_DISCONNECT_JUMP_M: float = 0.05

var _failures: Array[String] = []
var _checks_passed: int = 0
var _started: bool = false
var _saved_cfg_bytes: Variant = null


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


func _step_frames(count: int) -> void:
	for _i in range(count):
		await physics_frame
		await process_frame


func _backup_controls_cfg() -> void:
	if FileAccess.file_exists(CONTROLS_CFG_PATH):
		var f: FileAccess = FileAccess.open(CONTROLS_CFG_PATH, FileAccess.READ)
		if f != null:
			_saved_cfg_bytes = f.get_buffer(f.get_length())
			f.close()


func _restore_controls_cfg() -> void:
	if _saved_cfg_bytes is PackedByteArray:
		var f: FileAccess = FileAccess.open(CONTROLS_CFG_PATH, FileAccess.WRITE)
		if f != null:
			f.store_buffer(_saved_cfg_bytes as PackedByteArray)
			f.close()
	elif FileAccess.file_exists(CONTROLS_CFG_PATH):
		var abs_path: String = ProjectSettings.globalize_path(CONTROLS_CFG_PATH)
		var err: Error = DirAccess.remove_absolute(abs_path)
		if err != OK:
			_fail("Failed to remove test controls config %s (err=%d)" % [abs_path, err])


func _input_state(game_root: Node3D) -> Dictionary:
	var raw: Variant = game_root.call("debug_input_state")
	if raw is Dictionary:
		return raw as Dictionary
	return {}


func _touch_state(game_root: Node3D) -> Dictionary:
	var raw: Variant = game_root.call("debug_touch_controls_state")
	if raw is Dictionary:
		return raw as Dictionary
	return {}


func _ferret_state(game_root: Node3D) -> Dictionary:
	var raw: Variant = game_root.call("debug_ferret_state")
	if raw is Dictionary:
		return raw as Dictionary
	return {}


func _menu_state(game_root: Node3D) -> Dictionary:
	var raw: Variant = game_root.call("debug_menu_state")
	if raw is Dictionary:
		return raw as Dictionary
	return {}


func _send_key(keycode: Key, pressed: bool) -> void:
	var ev := InputEventKey.new()
	ev.keycode = keycode
	ev.physical_keycode = keycode
	ev.pressed = pressed
	ev.echo = false
	Input.parse_input_event(ev)


func _tap_key(keycode: Key) -> void:
	_send_key(keycode, true)
	await _step_physics(3)
	_send_key(keycode, false)
	await _step_physics(4)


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


func _release_all_synthetic_inputs() -> void:
	_send_joy_axis(JOY_AXIS_LEFT_X, 0.0)
	_send_joy_axis(JOY_AXIS_LEFT_Y, 0.0)
	_send_joy_axis(JOY_AXIS_RIGHT_X, 0.0)
	_send_joy_axis(JOY_AXIS_RIGHT_Y, 0.0)
	_send_joy_button(JOY_BUTTON_A, false)
	_send_joy_button(JOY_BUTTON_B, false)
	_send_joy_button(JOY_BUTTON_START, false)
	_send_key(KEY_W, false)
	_send_key(KEY_ESCAPE, false)


func _tap_touch_button(game_root: Node3D, action_id: String, finger_id: int) -> bool:
	var ts: Dictionary = _touch_state(game_root)
	var centers_raw: Variant = ts.get("button_centers", {})
	if not (centers_raw is Dictionary):
		_fail("button_centers missing from debug_touch_controls_state")
		return false
	var centers: Dictionary = centers_raw as Dictionary
	if not centers.has(action_id):
		_fail("Touch button center missing for action '%s'" % action_id)
		return false
	var pos: Vector2 = centers[action_id] as Vector2
	var claimed_down: bool = bool(game_root.call("debug_inject_screen_touch", finger_id, pos.x, pos.y, true))
	await _step_physics(3)
	game_root.call("debug_inject_screen_touch", finger_id, pos.x, pos.y, false)
	await _step_physics(4)
	return claimed_down


func _check_mobile_startup_and_hud(game_root: Node3D) -> void:
	var ok: bool = true
	game_root.call("debug_set_mobile_platform", true, true)
	await _step_physics(4)
	await _step_hud(HUD_REFRESH_FRAMES)

	var st: Dictionary = _input_state(game_root)
	var ts: Dictionary = _touch_state(game_root)
	var hint: String = String(st.get("controls_hint_text", ""))

	if not bool(st.get("is_mobile_os", false)) or not bool(st.get("has_touchscreen", false)):
		_fail("Expected mobile platform flags true: %s" % str(st))
		ok = false
	if String(st.get("active_device", "")) != "Touch":
		_fail("Expected mobile startup active_device == 'Touch', got '%s'" % String(st.get("active_device", "")))
		ok = false
	if not bool(st.get("should_show_touch_controls", false)) or not bool(st.get("touch_overlay_visible", false)):
		_fail("Expected mobile touch overlay visible with no controller: %s" % str(st))
		ok = false
	if not bool(ts.get("visible", false)):
		_fail("debug_touch_controls_state.visible was false on mobile startup")
		ok = false
	if bool(st.get("desktop_bottom_hud_visible", true)):
		_fail("Desktop bottom HUD dock must hide while mobile touch overlay is visible")
		ok = false
	if hint.contains("WASD") or hint.contains("LS Move") or hint.contains("RS Move"):
		_fail("Touch HUD hint must not contain desktop/gamepad hints: '%s'" % hint)
		ok = false
	var touch_layer: CanvasLayer = game_root.find_child("TouchControlsLayer", true, false) as CanvasLayer
	if touch_layer == null or not touch_layer.visible:
		_fail("TouchControlsLayer node missing or hidden on mobile startup")
		ok = false
	var centers: Dictionary = ts.get("button_centers", {}) as Dictionary
	for req in ["jump", "interact", "attack", "ragdoll", "pause_menu", "toggle_map", "toggle_wardrobe", "toggle_journal"]:
		if not centers.has(req):
			_fail("Missing expected touch button center '%s'" % req)
			ok = false

	if ok:
		_pass(
			"mobile_startup_and_hud",
			"device=Touch overlay=ON desktop_hud=OFF buttons=%d hint='%s'" % [centers.size(), hint]
		)


func _check_multitouch_joystick_look_and_buttons(game_root: Node3D) -> void:
	var ok: bool = true
	var ts0: Dictionary = _touch_state(game_root)
	var stick_center: Vector2 = ts0.get("stick_rest_center", Vector2(144.0, 564.0)) as Vector2
	var look_center: Vector2 = ts0.get("look_zone_center", Vector2(760.0, 300.0)) as Vector2

	# 1. Multi-touch: Finger 0 drives virtual stick forward while Finger 1 drags right look zone.
	var pos0: Vector3 = _ferret_state(game_root).get("pos", Vector3.ZERO) as Vector3
	var yaw0: float = float(_input_state(game_root).get("camera_yaw", 0.0))

	var stick_claimed: bool = bool(game_root.call("debug_inject_screen_touch", 0, stick_center.x, stick_center.y, true))
	var look_claimed: bool = bool(game_root.call("debug_inject_screen_touch", 1, look_center.x, look_center.y, true))
	if not stick_claimed or not look_claimed:
		_fail("Failed to claim simultaneous stick (%s) and look (%s) touches" % [str(stick_claimed), str(look_claimed)])
		ok = false

	game_root.call("debug_inject_screen_drag", 0, stick_center.x, stick_center.y - 58.0, 0.0, -58.0)
	for step_i in range(TOUCH_LOOK_FRAMES):
		var lx: float = look_center.x + float(step_i + 1) * 14.0
		game_root.call("debug_inject_screen_drag", 1, lx, look_center.y, 14.0, 0.0)
		await _step_physics(1)

	var ts_mid: Dictionary = _touch_state(game_root)
	if not bool(ts_mid.get("stick_active", false)) or float(ts_mid.get("stick_z", 0.0)) > -0.5:
		_fail("Virtual stick did not deflect forward during drag: %s" % str(ts_mid))
		ok = false
	if int(ts_mid.get("active_touch_count", 0)) != 2:
		_fail("Expected 2 active simultaneous touches, got %d" % int(ts_mid.get("active_touch_count", 0)))
		ok = false

	await _step_physics(TOUCH_MOVE_FRAMES - TOUCH_LOOK_FRAMES)
	game_root.call("debug_inject_screen_touch", 0, stick_center.x, stick_center.y - 58.0, false)
	game_root.call("debug_inject_screen_touch", 1, look_center.x + 140.0, look_center.y, false)
	await _step_physics(3)

	var pos1: Vector3 = _ferret_state(game_root).get("pos", Vector3.ZERO) as Vector3
	var yaw1: float = float(_input_state(game_root).get("camera_yaw", yaw0))
	var move_dist_m: float = Vector2(pos1.x - pos0.x, pos1.z - pos0.z).length()
	var yaw_delta_rad: float = absf(yaw1 - yaw0)
	if not _is_finite_vec3(pos1) or move_dist_m < MIN_TOUCH_MOVE_M:
		_fail("Virtual touch stick moved ferret too little: %.3f m (min=%.2f m)" % [move_dist_m, MIN_TOUCH_MOVE_M])
		ok = false
	if not is_finite(yaw1) or yaw_delta_rad < MIN_CAMERA_YAW_DELTA_RAD:
		_fail("Touch-drag camera look orbited too little: %.3f rad (min=%.2f rad)" % [yaw_delta_rad, MIN_CAMERA_YAW_DELTA_RAD])
		ok = false

	# 2. Touch Jump button rises ferret cleanly.
	var jump_pos: Vector2 = (_touch_state(game_root).get("button_centers", {}) as Dictionary).get("jump", Vector2.ZERO) as Vector2
	var base_y_m: float = (_ferret_state(game_root).get("pos", Vector3.ZERO) as Vector3).y
	var max_y_m: float = base_y_m
	game_root.call("debug_inject_screen_touch", 2, jump_pos.x, jump_pos.y, true)
	for _tick in range(JUMP_SAMPLE_FRAMES):
		await physics_frame
		max_y_m = maxf(max_y_m, (_ferret_state(game_root).get("pos", Vector3.ZERO) as Vector3).y)
	game_root.call("debug_inject_screen_touch", 2, jump_pos.x, jump_pos.y, false)
	await _step_physics(SETTLE_PHYSICS_FRAMES)
	var jump_rise_m: float = max_y_m - base_y_m
	if jump_rise_m < MIN_JUMP_RISE_M:
		_fail("Touch Jump button rise too small: %.3f m (min=%.2f m)" % [jump_rise_m, MIN_JUMP_RISE_M])
		ok = false

	# 3. Touch Ragdoll button toggles flop & Jump recovers.
	await _tap_touch_button(game_root, "ragdoll", 3)
	await _step_physics(RAGDOLL_SETTLE_FRAMES)
	if not bool(_ferret_state(game_root).get("is_ragdolled", false)):
		_fail("Touch Ragdoll button did not enter ragdoll state")
		ok = false
	await _tap_touch_button(game_root, "jump", 3)
	await _step_physics(RAGDOLL_SETTLE_FRAMES)
	if bool(_ferret_state(game_root).get("is_ragdolled", true)):
		_fail("Touch Jump button did not recover from ragdoll state")
		ok = false

	# 4. Touch modal buttons (Map, Wardrobe, Journal, Pause) open modals, auto-hide overlay, and restore on close.
	var modal_checks: Array[Array] = [
		["toggle_map", "map_visible"],
		["toggle_wardrobe", "wardrobe_visible"],
		["toggle_journal", "journal_visible"],
	]
	for item in modal_checks:
		var action_id: String = String(item[0])
		var flag_key: String = String(item[1])
		await _tap_touch_button(game_root, action_id, 4)
		var st_open: Dictionary = _input_state(game_root)
		if not bool(st_open.get(flag_key, false)):
			_fail("Touch button '%s' did not open modal ('%s' == false)" % [action_id, flag_key])
			ok = false
		if bool(st_open.get("touch_overlay_visible", true)):
			_fail("Touch controls did not auto-hide while modal '%s' was open" % flag_key)
			ok = false
		await _tap_key(KEY_ESCAPE)
		await _step_physics(3)
		var st_closed: Dictionary = _input_state(game_root)
		if bool(st_closed.get(flag_key, true)):
			_fail("Escape did not close modal '%s'" % flag_key)
			ok = false
		# Switch back to Touch after Escape (Escape is a desktop key event in test harness) and confirm overlay returns.
		game_root.call("debug_inject_screen_touch", 4, look_center.x, look_center.y, true)
		await _step_physics(2)
		game_root.call("debug_inject_screen_touch", 4, look_center.x, look_center.y, false)
		await _step_physics(3)
		if not bool(_input_state(game_root).get("touch_overlay_visible", false)):
			_fail("Touch controls did not return after closing modal '%s'" % flag_key)
			ok = false

	# Touch Pause button opens Escape Menu and hides touch overlay; Continue button restores touch overlay without keyboard!
	await _tap_touch_button(game_root, "pause_menu", 5)
	var ms_pause: Dictionary = _menu_state(game_root)
	if not bool(ms_pause.get("escape_menu_visible", false)):
		_fail("Touch Pause button did not open Escape Menu")
		ok = false
	if bool(_input_state(game_root).get("touch_overlay_visible", true)):
		_fail("Touch controls did not auto-hide when Escape Menu opened")
		ok = false
	# Tap Continue button with a REAL InputEventScreenTouch (exercises Godot's emulate_mouse_from_touch + device=-1 filter!).
	var cont_btn: Button = game_root.find_child("EscapeContinueBtn", true, false) as Button
	if cont_btn == null:
		_fail("Missing EscapeContinueBtn")
		ok = false
	else:
		await _step_frames(2)
		var cpos: Vector2 = cont_btn.get_global_rect().get_center()
		var t_down := InputEventScreenTouch.new()
		t_down.index = 0
		t_down.pressed = true
		t_down.position = cpos
		Input.parse_input_event(t_down)
		await _step_frames(3)

		var t_up := InputEventScreenTouch.new()
		t_up.index = 0
		t_up.pressed = false
		t_up.position = cpos
		Input.parse_input_event(t_up)
		await _step_frames(4)
		var st_after_tap: Dictionary = _input_state(game_root)
		if bool(_menu_state(game_root).get("escape_menu_visible", true)):
			_fail("ScreenTouch tap on EscapeContinueBtn did not resume gameplay")
			ok = false
		if String(st_after_tap.get("active_device", "")) != "Touch":
			_fail("ScreenTouch tap (with emulated mouse device=-1) flipped active_device away from Touch: '%s'" % String(st_after_tap.get("active_device", "")))
			ok = false
		if not bool(st_after_tap.get("touch_overlay_visible", false)):
			_fail("Touch controls did not immediately return after closing Escape Menu via touch tap")
			ok = false

	if ok:
		_pass(
			"multitouch_joystick_look_and_buttons",
			"move=%.2fm yaw_delta=%.2frad jump=%.2fm ragdoll/recover + Map/Wardrobe/Journal/Pause modal auto-hide ok" % [
				move_dist_m, yaw_delta_rad, jump_rise_m,
			]
		)


func _check_bluetooth_connect_glyphs_and_disconnect(game_root: Node3D) -> void:
	var ok: bool = true
	var ts0: Dictionary = _touch_state(game_root)
	var stick_center: Vector2 = ts0.get("stick_rest_center", Vector2(144.0, 564.0)) as Vector2

	# Hold virtual stick active right before Bluetooth controller connects.
	game_root.call("debug_inject_screen_touch", 0, stick_center.x, stick_center.y, true)
	game_root.call("debug_inject_screen_drag", 0, stick_center.x + 50.0, stick_center.y, 50.0, 0.0)
	await _step_physics(2)

	# 1. Simulated Bluetooth PlayStation DualSense CONNECT on mobile.
	var st_conn: Dictionary = game_root.call(
		"debug_simulate_controller_connection",
		JOY_DEVICE_ID,
		true,
		"DualSense Wireless Controller",
	) as Dictionary
	await _step_hud(HUD_REFRESH_FRAMES)
	st_conn = _input_state(game_root)
	var ts_conn: Dictionary = _touch_state(game_root)

	if String(st_conn.get("active_device", "")) != "Gamepad":
		_fail("Expected active_device == 'Gamepad' on BT connect, got '%s'" % String(st_conn.get("active_device", "")))
		ok = false
	if bool(st_conn.get("touch_overlay_visible", true)) or bool(st_conn.get("should_show_touch_controls", true)):
		_fail("Touch overlay did not turn OFF immediately on BT controller connect: %s" % str(st_conn))
		ok = false
	if int(ts_conn.get("active_touch_count", -1)) != 0:
		_fail("Active touch pointers were not cleared on BT connect: %d" % int(ts_conn.get("active_touch_count", -1)))
		ok = false
	if not bool(st_conn.get("desktop_bottom_hud_visible", false)):
		_fail("Bottom HUD should reappear once touch controls hide for BT Gamepad")
		ok = false
	if String(st_conn.get("toast_title", "")) != "CONTROLLER CONNECTED" or not String(st_conn.get("toast_subtitle", "")).contains("Touch controls off"):
		_fail("Unexpected BT connect toast: title='%s' subtitle='%s'" % [
			String(st_conn.get("toast_title", "")), String(st_conn.get("toast_subtitle", "")),
		])
		ok = false
	var ps_hint: String = String(st_conn.get("controls_hint_text", ""))
	if String(st_conn.get("controller_family", "")) != "PlayStation" or not ps_hint.contains("[✕]") or not ps_hint.contains("[□]") or not ps_hint.contains("[Options] Pause"):
		_fail("Expected PlayStation glyphs on mobile BT connect, got family='%s' hint='%s'" % [
			String(st_conn.get("controller_family", "")), ps_hint,
		])
		ok = false

	# Accidental screen tap while BT controller is connected in Auto mode must NOT turn touch controls back on.
	game_root.call("debug_inject_screen_touch", 6, 400.0, 400.0, true)
	await _step_physics(2)
	game_root.call("debug_inject_screen_touch", 6, 400.0, 400.0, false)
	await _step_physics(2)
	var st_accidental: Dictionary = _input_state(game_root)
	if String(st_accidental.get("active_device", "")) != "Gamepad" or bool(st_accidental.get("touch_overlay_visible", true)):
		_fail("Accidental screen tap re-enabled touch while BT controller connected: %s" % str(st_accidental))
		ok = false

	# Verify Nintendo glyph family + Southpaw RS Move while BT connected.
	game_root.call("debug_set_glyph_style", "nintendo")
	game_root.call("debug_apply_controller_preset", "southpaw")
	await _step_hud(HUD_REFRESH_FRAMES)
	var st_nin_sp: Dictionary = _input_state(game_root)
	var nin_sp_hint: String = String(st_nin_sp.get("controls_hint_text", ""))
	if not nin_sp_hint.contains("RS Move") or not nin_sp_hint.contains("[B] Jump") or not nin_sp_hint.contains("[+] Pause"):
		_fail("Expected Nintendo + Southpaw RS Move glyphs, got: '%s'" % nin_sp_hint)
		ok = false

	game_root.call("debug_set_glyph_style", "auto")
	game_root.call("debug_apply_controller_preset", "default")
	await _step_hud(HUD_REFRESH_FRAMES)

	# 2. Hold gamepad stick + button, then simulate Bluetooth DISCONNECT -> stuck inputs cleared, Touch ON!
	_send_joy_axis(JOY_AXIS_LEFT_Y, -0.95)
	_send_joy_button(JOY_BUTTON_A, true)
	await _step_physics(6)

	var st_disc: Dictionary = game_root.call(
		"debug_simulate_controller_connection",
		JOY_DEVICE_ID,
		false,
		"",
	) as Dictionary
	await _step_hud(HUD_REFRESH_FRAMES)
	st_disc = _input_state(game_root)

	if String(st_disc.get("active_device", "")) != "Touch":
		_fail("Expected active_device == 'Touch' after BT disconnect on mobile, got '%s'" % String(st_disc.get("active_device", "")))
		ok = false
	if int(st_disc.get("connected_controller_count", -1)) != 0:
		_fail("Expected 0 connected controllers after disconnect, got %d" % int(st_disc.get("connected_controller_count", -1)))
		ok = false
	if not bool(st_disc.get("should_show_touch_controls", false)) or not bool(st_disc.get("touch_overlay_visible", false)):
		_fail("Touch overlay did not turn BACK ON immediately after BT disconnect: %s" % str(st_disc))
		ok = false
	if bool(st_disc.get("desktop_bottom_hud_visible", true)):
		_fail("Desktop bottom HUD should hide again when touch controls return after BT disconnect")
		ok = false
	if String(st_disc.get("toast_title", "")) != "CONTROLLER DISCONNECTED" or not String(st_disc.get("toast_subtitle", "")).contains("Touch controls on"):
		_fail("Unexpected BT disconnect toast: title='%s' subtitle='%s'" % [
			String(st_disc.get("toast_title", "")), String(st_disc.get("toast_subtitle", "")),
		])
		ok = false
	var disc_hint: String = String(st_disc.get("controls_hint_text", ""))
	if disc_hint.contains("WASD") or disc_hint.contains("LS Move"):
		_fail("HUD did not return to Touch hint after BT disconnect: '%s'" % disc_hint)
		ok = false

	# Even with synthetic joy axis & A button still un-released in Godot Input, InputManager ignores the disconnected device (zero stuck drive or repeated jump!).
	var v_pre_disc: Vector3 = _ferret_state(game_root).get("vel", Vector3.ZERO) as Vector3
	var speed_pre_mps: float = Vector2(v_pre_disc.x, v_pre_disc.z).length()
	await _step_physics(DISCONNECT_DAMP_FRAMES)
	var fs_still0: Dictionary = _ferret_state(game_root)
	var p_still0: Vector3 = fs_still0.get("pos", Vector3.ZERO) as Vector3
	var v0: Vector3 = fs_still0.get("vel", Vector3.ZERO) as Vector3
	var speed0_mps: float = Vector2(v0.x, v0.z).length()
	var max_y_still: float = p_still0.y
	for _tick in range(DISCONNECT_STILL_FRAMES):
		await physics_frame
		max_y_still = maxf(max_y_still, (_ferret_state(game_root).get("pos", Vector3.ZERO) as Vector3).y)
	var fs_still1: Dictionary = _ferret_state(game_root)
	var v1: Vector3 = fs_still1.get("vel", Vector3.ZERO) as Vector3
	var speed1_mps: float = Vector2(v1.x, v1.z).length()
	var stuck_jump_m: float = max_y_still - p_still0.y
	if speed1_mps > MAX_POST_DISCONNECT_SPEED_MPS or (speed0_mps > 0.05 and speed1_mps >= speed0_mps):
		_fail("Stuck controller movement detected after BT disconnect: speed pre=%.2f -> mid=%.2f -> end=%.2f m/s" % [
			speed_pre_mps, speed0_mps, speed1_mps,
		])
		ok = false
	if stuck_jump_m > MAX_POST_DISCONNECT_JUMP_M:
		_fail("Stuck controller jump detected after BT disconnect: rose %.3f m" % stuck_jump_m)
		ok = false

	_release_all_synthetic_inputs()
	await _step_physics(2)

	if ok:
		_pass(
			"bluetooth_connect_glyphs_and_disconnect",
			"BT connect->Gamepad(PS/Nintendo/Southpaw, overlay=OFF); disconnect->Touch(overlay=ON, speed %.2f->%.2f m/s, stuck_jump=%.3fm)" % [
				speed_pre_mps, speed1_mps, stuck_jump_m,
			]
		)


func _check_main_input_switching_and_touch_modes(game_root: Node3D) -> void:
	var ok: bool = true

	# 1. Desktop mode: KBM <-> Gamepad <-> Touch dynamic main-input switching.
	game_root.call("debug_set_mobile_platform", false, false)
	await _step_physics(3)
	await _step_hud(HUD_REFRESH_FRAMES)
	var st_kbm: Dictionary = _input_state(game_root)
	if String(st_kbm.get("active_device", "")) != "KeyboardMouse" or bool(st_kbm.get("touch_overlay_visible", true)):
		_fail("Expected desktop KBM with touch overlay OFF: %s" % str(st_kbm))
		ok = false
	if not String(st_kbm.get("controls_hint_text", "")).contains("WASD"):
		_fail("Expected KBM HUD hint with WASD, got '%s'" % String(st_kbm.get("controls_hint_text", "")))
		ok = false

	# Switch Desktop -> Gamepad via synthetic joy button.
	_send_joy_button(JOY_BUTTON_Y, true)
	await _step_physics(2)
	_send_joy_button(JOY_BUTTON_Y, false)
	await _step_hud(HUD_REFRESH_FRAMES)
	var st_pad: Dictionary = _input_state(game_root)
	if String(st_pad.get("active_device", "")) != "Gamepad" or bool(st_pad.get("touch_overlay_visible", true)):
		_fail("Expected desktop Gamepad with touch overlay OFF: %s" % str(st_pad))
		ok = false
	if not String(st_pad.get("controls_hint_text", "")).contains("LS Move"):
		_fail("Expected Gamepad HUD hint with LS Move, got '%s'" % String(st_pad.get("controls_hint_text", "")))
		ok = false

	# Switch Desktop -> Touch via explicit screen touch (no hardware BT controller connected).
	game_root.call("debug_inject_screen_touch", 0, 640.0, 360.0, true)
	await _step_physics(3)
	game_root.call("debug_inject_screen_touch", 0, 640.0, 360.0, false)
	await _step_physics(2)
	await _step_hud(HUD_REFRESH_FRAMES)
	var st_touch: Dictionary = _input_state(game_root)
	if String(st_touch.get("active_device", "")) != "Touch" or not bool(st_touch.get("touch_overlay_visible", false)):
		_fail("Expected explicit touch to switch main input to Touch with overlay ON: %s" % str(st_touch))
		ok = false

	# Switch Touch -> KeyboardMouse via KEY_W.
	await _tap_key(KEY_W)
	await _step_hud(HUD_REFRESH_FRAMES)
	var st_kbm2: Dictionary = _input_state(game_root)
	if String(st_kbm2.get("active_device", "")) != "KeyboardMouse" or bool(st_kbm2.get("touch_overlay_visible", true)):
		_fail("Expected KEY_W to switch main input back to KeyboardMouse with overlay OFF: %s" % str(st_kbm2))
		ok = false

	# 2. TouchControlsMode: AlwaysOn / Off / Auto + INI persistence round-trip.
	if not bool(game_root.call("debug_set_touch_controls_mode", "always_on")):
		_fail("debug_set_touch_controls_mode('always_on') returned false")
		ok = false
	await _step_physics(2)
	var st_always: Dictionary = _input_state(game_root)
	if String(st_always.get("touch_controls_mode", "")) != "always_on" or not bool(st_always.get("touch_overlay_visible", false)):
		_fail("TouchControlsMode::AlwaysOn did not force touch overlay ON on desktop: %s" % str(st_always))
		ok = false
	var reload_always: Dictionary = game_root.call("debug_reload_controls") as Dictionary
	await _step_physics(2)
	if int(reload_always.get("warning_count", -1)) != 0 or String(_input_state(game_root).get("touch_controls_mode", "")) != "always_on":
		_fail("TouchControlsMode 'always_on' did not survive INI reload cleanly: %s" % str(reload_always))
		ok = false

	# Switch to Mobile + Off -> touch overlay must remain OFF even on mobile with no controller.
	game_root.call("debug_set_mobile_platform", true, true)
	if not bool(game_root.call("debug_set_touch_controls_mode", "off")):
		_fail("debug_set_touch_controls_mode('off') returned false")
		ok = false
	await _step_physics(2)
	var st_off: Dictionary = _input_state(game_root)
	if String(st_off.get("touch_controls_mode", "")) != "off" or bool(st_off.get("touch_overlay_visible", true)):
		_fail("TouchControlsMode::Off did not keep touch overlay OFF on mobile: %s" % str(st_off))
		ok = false
	var reload_off: Dictionary = game_root.call("debug_reload_controls") as Dictionary
	await _step_physics(2)
	if int(reload_off.get("warning_count", -1)) != 0 or String(_input_state(game_root).get("touch_controls_mode", "")) != "off":
		_fail("TouchControlsMode 'off' did not survive INI reload cleanly: %s" % str(reload_off))
		ok = false

	# Restore Auto on mobile -> touch overlay turns back ON.
	game_root.call("debug_set_touch_controls_mode", "auto")
	await _step_physics(2)
	var st_auto: Dictionary = _input_state(game_root)
	if String(st_auto.get("touch_controls_mode", "")) != "auto" or not bool(st_auto.get("touch_overlay_visible", false)):
		_fail("TouchControlsMode::Auto did not restore mobile touch overlay: %s" % str(st_auto))
		ok = false

	if ok:
		_pass(
			"main_input_switching_and_touch_modes",
			"KBM<->Gamepad<->Touch dynamic switching + AlwaysOn/Off/Auto INI persistence (0 warnings) ok"
		)


func _run_checks() -> void:
	_backup_controls_cfg()
	root.size = Vector2i(VIEWPORT_WIDTH_PX, VIEWPORT_HEIGHT_PX)

	var game_root: Node3D = MAIN_SCENE.instantiate() as Node3D
	if game_root == null:
		_fail("Failed to instantiate res://scenes/main.tscn as Node3D")
		_restore_controls_cfg()
		quit(1)
		return
	root.add_child(game_root)

	game_root.call("debug_set_intercept_quit", true)
	game_root.call("debug_reset_controls")
	await _step_physics(SETTLE_PHYSICS_FRAMES)

	await _check_mobile_startup_and_hud(game_root)
	await _check_multitouch_joystick_look_and_buttons(game_root)
	await _check_bluetooth_connect_glyphs_and_disconnect(game_root)
	await _check_main_input_switching_and_touch_modes(game_root)

	await _finish(game_root)


func _finish(game_root: Node3D) -> void:
	_release_all_synthetic_inputs()
	game_root.call("debug_clear_simulated_controllers")
	game_root.call("debug_set_touch_controls_mode", "auto")
	game_root.call("debug_set_mobile_platform", false, false)
	game_root.call("debug_reset_controls")
	game_root.call("debug_clear_input")
	game_root.queue_free()
	for _i in range(EXIT_DRAIN_FRAMES):
		await process_frame

	_restore_controls_cfg()

	var orphans: int = int(Performance.get_monitor(Performance.OBJECT_ORPHAN_NODE_COUNT))
	if orphans != 0:
		_fail("Orphan nodes detected after teardown: %d" % orphans)

	if _failures.is_empty():
		print("PASS: test_mobile_touch_and_bluetooth passed %d/%d checks with 0 orphan nodes" % [
			_checks_passed, _checks_passed,
		])
		quit(0)
	else:
		push_error("test_mobile_touch_and_bluetooth failed with %d error(s) (%d checks passed)" % [
			_failures.size(), _checks_passed,
		])
		quit(1)
