## Headless verification suite for Main Menu (`NEW GAME`, `LOAD`, `MULTIPLAYER`, `SETTINGS`, `QUIT`),
## Escape Menu (`CONTINUE`, `MULTIPLAYER`, `SAVE`, `LOAD`, `SETTINGS`, `MAIN MENU`, `QUIT`), multi-slot
## Save/Load (`Autosave` + `Slot 1..3`) with two-step overwrite/delete confirmations, live
## Settings persistence & `AudioServer` bus application, `ControlsMenu` return-to-Settings flow,
## Quit interception, and clean zero-orphan teardown.
extends SceneTree

const MAIN_SCENE := preload("res://scenes/main.tscn")

const BACKUP_PATHS: Array[String] = [
	"user://save_autosave.cfg",
	"user://save_slot_1.cfg",
	"user://save_slot_2.cfg",
	"user://save_slot_3.cfg",
	"user://story_save.cfg",
	"user://game_settings.cfg",
	"user://controls_config.cfg",
]
const SAVE_SLOT_1_PATH: String = "user://save_slot_1.cfg"
const SAVE_SLOT_2_PATH: String = "user://save_slot_2.cfg"
const SETTINGS_PATH: String = "user://game_settings.cfg"

const VIEWPORT_WIDTH_PX: int = 1280
const VIEWPORT_HEIGHT_PX: int = 720
const SETTLE_PHYSICS_FRAMES: int = 8
const MOVE_TEST_FRAMES: int = 20
const KEY_HOLD_FRAMES: int = 3
const KEY_RELEASE_FRAMES: int = 4
const EXIT_DRAIN_FRAMES: int = 4

const MIN_MOVE_DIST_M: float = 0.5
const MAX_PAUSED_DRIFT_M: float = 0.01
const EXPECTED_MAIN_LABELS: Array[String] = [
	"NEW GAME",
	"LOAD",
	"MULTIPLAYER",
	"SETTINGS",
	"QUIT",
]
const EXPECTED_ESCAPE_LABELS: Array[String] = [
	"CONTINUE",
	"MULTIPLAYER",
	"SAVE",
	"LOAD",
	"SETTINGS",
	"MAIN MENU",
	"QUIT",
]

var _failures: Array[String] = []
var _checks_passed: int = 0
var _started: bool = false
var _backups: Dictionary = {}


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


func _step_frames(count: int) -> void:
	for _i in range(count):
		await physics_frame
		await process_frame


func _backup_and_clear_files() -> void:
	_backups.clear()
	for path in BACKUP_PATHS:
		if not FileAccess.file_exists(path):
			_backups[path] = null
			continue
		var file: FileAccess = FileAccess.open(path, FileAccess.READ)
		if file != null:
			_backups[path] = file.get_buffer(file.get_length())
			file.close()
		else:
			_backups[path] = null
			_fail("Failed to read backup for %s" % path)
		var abs_path: String = ProjectSettings.globalize_path(path)
		var err: Error = DirAccess.remove_absolute(abs_path)
		if err != OK:
			_fail("Failed to clear %s (err=%d)" % [abs_path, err])


func _restore_files() -> void:
	for path in BACKUP_PATHS:
		var abs_path: String = ProjectSettings.globalize_path(path)
		var saved: Variant = _backups.get(path, null)
		if saved is PackedByteArray:
			var file: FileAccess = FileAccess.open(path, FileAccess.WRITE)
			if file != null:
				file.store_buffer(saved as PackedByteArray)
				file.close()
			else:
				_fail("Failed to restore %s" % path)
		elif FileAccess.file_exists(path):
			var err: Error = DirAccess.remove_absolute(abs_path)
			if err != OK:
				_fail("Failed to remove test artifact %s (err=%d)" % [abs_path, err])


func _tap_key(keycode: Key) -> void:
	var down := InputEventKey.new()
	down.keycode = keycode
	down.physical_keycode = keycode
	down.pressed = true
	down.echo = false
	Input.parse_input_event(down)
	await _step_frames(KEY_HOLD_FRAMES)

	var up := InputEventKey.new()
	up.keycode = keycode
	up.physical_keycode = keycode
	up.pressed = false
	up.echo = false
	Input.parse_input_event(up)
	await _step_frames(KEY_RELEASE_FRAMES)


func _press_button_by_name(game_root: Node3D, node_name: String) -> bool:
	var node: Node = game_root.find_child(node_name, true, false)
	if not (node is Button):
		_fail("Missing button node '%s'" % node_name)
		return false
	var btn: Button = node as Button
	if not btn.is_visible_in_tree():
		_fail("Button '%s' is not visible" % node_name)
		return false
	if btn.disabled:
		_fail("Button '%s' is unexpectedly disabled" % node_name)
		return false
	var pos: Vector2 = btn.get_global_rect().get_center()
	var motion := InputEventMouseMotion.new()
	motion.position = pos
	motion.global_position = pos
	Input.parse_input_event(motion)
	await _step_frames(2)

	var down := InputEventMouseButton.new()
	down.button_index = MOUSE_BUTTON_LEFT
	down.pressed = true
	down.position = pos
	down.global_position = pos
	Input.parse_input_event(down)
	await _step_frames(3)

	var up := InputEventMouseButton.new()
	up.button_index = MOUSE_BUTTON_LEFT
	up.pressed = false
	up.position = pos
	up.global_position = pos
	Input.parse_input_event(up)
	await _step_frames(4)
	return true


func _menu_state(game_root: Node3D) -> Dictionary:
	var raw: Variant = game_root.call("debug_menu_state")
	if raw is Dictionary:
		return raw as Dictionary
	return {}


func _ferret_pos(game_root: Node3D) -> Vector3:
	var raw: Variant = game_root.call("debug_ferret_state")
	if raw is Dictionary:
		return (raw as Dictionary).get("pos", Vector3.ZERO) as Vector3
	return Vector3.ZERO


func _check_main_menu_and_new_game(game_root: Node3D) -> void:
	var ok: bool = true
	game_root.call("debug_open_main_menu")
	await _step_frames(4)

	var st: Dictionary = _menu_state(game_root)
	if not bool(st.get("main_menu_visible", false)):
		_fail("Expected main_menu_visible == true, got %s" % str(st))
		ok = false
	if bool(st.get("hud_visible", true)):
		_fail("Expected HUD hidden on Main Menu")
		ok = false
	if not bool(st.get("physics_paused", false)):
		_fail("Expected physics_paused == true on Main Menu")
		ok = false

	var main_btn_names: Array[String] = [
		"MainMenuNewGameBtn",
		"MainMenuLoadBtn",
		"MainMenuMultiplayerBtn",
		"MainMenuSettingsBtn",
		"MainMenuQuitBtn",
	]
	for idx in range(main_btn_names.size()):
		var b: Button = game_root.find_child(main_btn_names[idx], true, false) as Button
		if b == null or not b.is_visible_in_tree() or b.text != EXPECTED_MAIN_LABELS[idx]:
			_fail("Main Menu button %s invalid (expected '%s')" % [
				main_btn_names[idx], EXPECTED_MAIN_LABELS[idx],
			])
			ok = false

	var pos_before: Vector3 = _ferret_pos(game_root)
	game_root.call("debug_set_ferret_input", 0.0, 1.0, true, false, false, false)
	await _step_frames(MOVE_TEST_FRAMES)
	game_root.call("debug_clear_input")
	var pos_after_paused: Vector3 = _ferret_pos(game_root)
	if pos_before.distance_to(pos_after_paused) > MAX_PAUSED_DRIFT_M:
		_fail("Ferret moved while Main Menu was open: %.3f m" % pos_before.distance_to(pos_after_paused))
		ok = false

	await _press_button_by_name(game_root, "MainMenuNewGameBtn")
	var st_play: Dictionary = _menu_state(game_root)
	if String(st_play.get("screen", "")) != "none" or bool(st_play.get("physics_paused", true)):
		_fail("New Game did not resume gameplay cleanly: %s" % str(st_play))
		ok = false
	if not bool(st_play.get("hud_visible", false)):
		_fail("Expected HUD visible after New Game")
		ok = false

	var pos_move0: Vector3 = _ferret_pos(game_root)
	game_root.call("debug_set_ferret_input", 0.0, 1.0, true, false, false, false)
	await _step_frames(MOVE_TEST_FRAMES)
	game_root.call("debug_clear_input")
	var pos_move1: Vector3 = _ferret_pos(game_root)
	var dist_m: float = Vector2(pos_move1.x - pos_move0.x, pos_move1.z - pos_move0.z).length()
	if dist_m < MIN_MOVE_DIST_M:
		_fail("Ferret did not move after starting New Game: %.3f m" % dist_m)
		ok = false

	if ok:
		_pass("main_menu_and_new_game", "labels ok, paused drift=0, moved %.2fm after New Game" % dist_m)


func _check_escape_menu_pause_and_resume(game_root: Node3D) -> void:
	var ok: bool = true
	await _tap_key(KEY_ESCAPE)
	var st_open: Dictionary = _menu_state(game_root)
	if not bool(st_open.get("escape_menu_visible", false)):
		_fail("Escape did not open Escape Menu: %s" % str(st_open))
		ok = false
	if not bool(st_open.get("physics_paused", false)):
		_fail("Escape Menu did not pause physics")
		ok = false
	if bool(st_open.get("hud_visible", true)):
		_fail("Expected HUD hidden while Escape Menu is open")
		ok = false

	var esc_btn_names: Array[String] = [
		"EscapeContinueBtn",
		"EscapeMultiplayerBtn",
		"EscapeSaveBtn",
		"EscapeLoadBtn",
		"EscapeSettingsBtn",
		"EscapeMainMenuBtn",
		"EscapeQuitBtn",
	]
	for idx in range(esc_btn_names.size()):
		var b: Button = game_root.find_child(esc_btn_names[idx], true, false) as Button
		if b == null or not b.is_visible_in_tree() or b.text != EXPECTED_ESCAPE_LABELS[idx]:
			_fail("Escape Menu button %s invalid (expected '%s')" % [
				esc_btn_names[idx], EXPECTED_ESCAPE_LABELS[idx],
			])
			ok = false

	var p0: Vector3 = _ferret_pos(game_root)
	game_root.call("debug_set_ferret_input", 0.0, 1.0, true, false, false, false)
	await _step_frames(MOVE_TEST_FRAMES)
	game_root.call("debug_clear_input")
	var p1: Vector3 = _ferret_pos(game_root)
	if p0.distance_to(p1) > MAX_PAUSED_DRIFT_M:
		_fail("Ferret moved while Escape Menu was open: %.3f m" % p0.distance_to(p1))
		ok = false

	await _tap_key(KEY_ESCAPE)
	var st_resumed: Dictionary = _menu_state(game_root)
	if String(st_resumed.get("screen", "")) != "none" or bool(st_resumed.get("physics_paused", true)):
		_fail("Second Escape did not resume gameplay: %s" % str(st_resumed))
		ok = false

	if ok:
		_pass("escape_menu_pause_resume", "all 7 labels verified, physics frozen while paused, Escape resumes")


func _check_multi_slot_save_load_overwrite_and_delete(game_root: Node3D) -> void:
	var ok: bool = true

	# Create distinctive State A at CityArtMuseum (ep2).
	game_root.call("teleport_to_landmark_slug", "city_art_museum")
	game_root.call("debug_set_story_stage", "ep2")
	game_root.call("debug_emit_story_trigger", "T_EP2_CLOCHE_POP")
	await _step_frames(4)
	var score_a: int = int(_menu_state(game_root).get("chaos_score", 0))
	var pos_a: Vector3 = _ferret_pos(game_root)
	var story_a: Dictionary = game_root.call("debug_story_state") as Dictionary

	# Open Escape Menu -> Save -> write Slot 1 via UI button.
	await _tap_key(KEY_ESCAPE)
	await _press_button_by_name(game_root, "EscapeSaveBtn")
	if String(_menu_state(game_root).get("screen", "")) != "save":
		_fail("Expected screen == 'save' after clicking SAVE")
		ok = false
	await _press_button_by_name(game_root, "SaveSlotPrimaryBtn0")
	if not FileAccess.file_exists(SAVE_SLOT_1_PATH):
		_fail("Expected %s to exist after saving Slot 1" % SAVE_SLOT_1_PATH)
		ok = false

	# Clicking occupied Slot 1 once must prompt OVERWRITE? instead of saving immediately.
	await _press_button_by_name(game_root, "SaveSlotPrimaryBtn0")
	var slot1_btn: Button = game_root.find_child("SaveSlotPrimaryBtn0", true, false) as Button
	if slot1_btn == null or slot1_btn.text != "OVERWRITE?":
		_fail("Expected occupied Slot 1 button to ask 'OVERWRITE?', got '%s'" % (
			"" if slot1_btn == null else slot1_btn.text
		))
		ok = false
	# Confirm overwrite with second click.
	await _press_button_by_name(game_root, "SaveSlotPrimaryBtn0")

	# Switch to distinctive State B at FireLookout and save to Slot 2.
	await _tap_key(KEY_ESCAPE)
	await _tap_key(KEY_ESCAPE)
	game_root.call("teleport_to_landmark_slug", "fire_lookout")
	game_root.call("debug_set_story_stage", "postgame")
	await _step_frames(4)
	var score_b: int = int(_menu_state(game_root).get("chaos_score", 0))
	if not bool(game_root.call("debug_save_slot", "slot_2")):
		_fail("debug_save_slot('slot_2') failed")
		ok = false
	if not FileAccess.file_exists(SAVE_SLOT_2_PATH):
		_fail("Expected %s to exist after saving Slot 2" % SAVE_SLOT_2_PATH)
		ok = false

	# Return to Main Menu -> Load -> load Slot 1 (row 1 because row 0 is Autosave in Load mode).
	await _tap_key(KEY_ESCAPE)
	await _press_button_by_name(game_root, "EscapeMainMenuBtn")
	if not bool(_menu_state(game_root).get("main_menu_visible", false)):
		_fail("MAIN MENU button did not open Main Menu")
		ok = false
	await _press_button_by_name(game_root, "MainMenuLoadBtn")
	if String(_menu_state(game_root).get("screen", "")) != "load":
		_fail("Expected screen == 'load' after clicking LOAD")
		ok = false
	await _press_button_by_name(game_root, "SaveSlotPrimaryBtn1")

	var loaded_a_menu: Dictionary = _menu_state(game_root)
	var loaded_a_story: Dictionary = game_root.call("debug_story_state") as Dictionary
	var loaded_a_pos: Vector3 = _ferret_pos(game_root)
	if int(loaded_a_menu.get("chaos_score", -1)) != score_a:
		_fail("Slot 1 chaos score mismatch: expected %d, got %d" % [
			score_a, int(loaded_a_menu.get("chaos_score", -1)),
		])
		ok = false
	if String(loaded_a_story.get("phase", "")) != String(story_a.get("phase", "")):
		_fail("Slot 1 story phase mismatch: expected '%s', got '%s'" % [
			String(story_a.get("phase", "")), String(loaded_a_story.get("phase", "")),
		])
		ok = false
	if Vector2(loaded_a_pos.x - pos_a.x, loaded_a_pos.z - pos_a.z).length() > 1.5:
		_fail("Slot 1 position mismatch: expected %s, got %s" % [str(pos_a), str(loaded_a_pos)])
		ok = false

	# From Escape Menu -> Load -> switch to Slot 2 (row 2), then reopen Load and two-step delete Slot 2.
	await _tap_key(KEY_ESCAPE)
	await _press_button_by_name(game_root, "EscapeLoadBtn")
	await _press_button_by_name(game_root, "SaveSlotPrimaryBtn2")
	var loaded_b_story: Dictionary = game_root.call("debug_story_state") as Dictionary
	if String(loaded_b_story.get("phase", "")) != "PostGameSandbox":
		_fail("Slot 2 load expected PostGameSandbox, got '%s'" % String(loaded_b_story.get("phase", "")))
		ok = false
	if int(_menu_state(game_root).get("chaos_score", -1)) != score_b:
		_fail("Slot 2 chaos score mismatch: expected %d" % score_b)
		ok = false

	await _tap_key(KEY_ESCAPE)
	await _press_button_by_name(game_root, "EscapeLoadBtn")
	await _press_button_by_name(game_root, "SaveSlotDeleteBtn2")
	var del_btn: Button = game_root.find_child("SaveSlotDeleteBtn2", true, false) as Button
	if del_btn == null or del_btn.text != "CONFIRM?":
		_fail("Expected delete button to ask 'CONFIRM?', got '%s'" % (
			"" if del_btn == null else del_btn.text
		))
		ok = false
	await _press_button_by_name(game_root, "SaveSlotDeleteBtn2")
	if FileAccess.file_exists(SAVE_SLOT_2_PATH):
		_fail("Expected %s to be deleted after confirmation" % SAVE_SLOT_2_PATH)
		ok = false

	await _tap_key(KEY_ESCAPE)
	await _tap_key(KEY_ESCAPE)

	if ok:
		_pass("multi_slot_save_load", "Slot 1 & Slot 2 round-tripped, overwrite & delete 2-step confirms passed")


func _check_settings_audio_and_controls_return(game_root: Node3D) -> void:
	var ok: bool = true

	var applied: bool = bool(game_root.call("debug_apply_game_settings", {
		"master_volume": 0.5,
		"sfx_volume": 0.6,
		"music_volume": 0.4,
		"pa_volume": 0.75,
		"mute_all": true,
		"window_mode": "windowed",
		"vsync_enabled": false,
		"ui_scale": 1.15,
		"base_fov_deg": 76.0,
		"screen_shake_enabled": false,
		"skip_cinematics": true,
	}))
	if not applied:
		_fail("debug_apply_game_settings returned false")
		ok = false
	if not FileAccess.file_exists(SETTINGS_PATH):
		_fail("Expected %s to exist after applying settings" % SETTINGS_PATH)
		ok = false

	var master_idx: int = AudioServer.get_bus_index("Master")
	if master_idx >= 0 and not AudioServer.is_bus_mute(master_idx):
		_fail("Expected AudioServer Master bus muted when mute_all == true")
		ok = false

	var reloaded: Dictionary = game_root.call("debug_reload_game_settings") as Dictionary
	if not bool(reloaded.get("ok", false)) or int(reloaded.get("warning_count", -1)) != 0:
		_fail("debug_reload_game_settings returned errors/warnings: %s" % str(reloaded))
		ok = false
	if absf(float(reloaded.get("ui_scale", 0.0)) - 1.15) > 0.01:
		_fail("Reloaded ui_scale mismatch: %s" % str(reloaded))
		ok = false
	var win: Window = game_root.get_window()
	if win != null and absf(win.content_scale_factor - 1.15) > 0.01:
		_fail("Expected window content_scale_factor ~= 1.15, got %.3f" % win.content_scale_factor)
		ok = false
	if absf(float(reloaded.get("base_fov_deg", 0.0)) - 76.0) > 0.05:
		_fail("Reloaded base_fov_deg mismatch: %s" % str(reloaded))
		ok = false
	if not bool(reloaded.get("skip_cinematics", false)):
		_fail("Reloaded skip_cinematics mismatch: %s" % str(reloaded))
		ok = false

	# Reset settings cleanly before verifying UI navigation.
	game_root.call("debug_reset_game_settings")
	if win != null and absf(win.content_scale_factor - 1.0) > 0.01:
		_fail("Expected window content_scale_factor reset to 1.0, got %.3f" % win.content_scale_factor)
		ok = false

	# Escape -> Settings -> Controls tab -> Open Keybinds -> Escape returns to Settings -> Escape returns to Escape Menu -> Escape resumes.
	await _tap_key(KEY_ESCAPE)
	await _press_button_by_name(game_root, "EscapeSettingsBtn")
	if not bool(_menu_state(game_root).get("settings_visible", false)):
		_fail("Expected Settings modal open")
		ok = false
	await _press_button_by_name(game_root, "SettingsTabBtn2")
	await _press_button_by_name(game_root, "SettingsWideBtn4")
	var st_ctrl: Dictionary = _menu_state(game_root)
	if not bool(st_ctrl.get("controls_menu_visible", false)):
		_fail("OPEN KEYBINDS & REMAPPING did not open ControlsMenu: %s" % str(st_ctrl))
		ok = false
	await _tap_key(KEY_ESCAPE)
	var st_back_settings: Dictionary = _menu_state(game_root)
	if not bool(st_back_settings.get("settings_visible", false)) or bool(st_back_settings.get("controls_menu_visible", true)):
		_fail("Escape from ControlsMenu did not return to Settings: %s" % str(st_back_settings))
		ok = false
	await _tap_key(KEY_ESCAPE)
	if not bool(_menu_state(game_root).get("escape_menu_visible", false)):
		_fail("Escape from Settings did not return to Escape Menu")
		ok = false
	await _tap_key(KEY_ESCAPE)
	if String(_menu_state(game_root).get("screen", "")) != "none":
		_fail("Escape from Escape Menu did not resume gameplay")
		ok = false

	if ok:
		_pass("settings_and_controls_return", "live audio mute + INI reload 0 warnings + Controls->Settings->Escape->Play flow clean")


func _check_quit_interception(game_root: Node3D) -> void:
	var ok: bool = true

	game_root.call("debug_set_intercept_quit", true)
	await _tap_key(KEY_ESCAPE)
	await _press_button_by_name(game_root, "EscapeQuitBtn")
	if not bool(_menu_state(game_root).get("quit_requested", false)):
		_fail("Escape Menu QUIT button did not request quit")
		ok = false

	game_root.call("debug_set_intercept_quit", true)
	game_root.call("debug_open_main_menu")
	await _step_frames(3)
	await _press_button_by_name(game_root, "MainMenuQuitBtn")
	if not bool(_menu_state(game_root).get("quit_requested", false)):
		_fail("Main Menu QUIT button did not request quit")
		ok = false

	if ok:
		_pass("quit_interception", "QUIT verified on both Escape Menu and Main Menu")


func _run_checks() -> void:
	_backup_and_clear_files()
	root.size = Vector2i(VIEWPORT_WIDTH_PX, VIEWPORT_HEIGHT_PX)

	var game_root: Node3D = MAIN_SCENE.instantiate() as Node3D
	if game_root == null:
		_fail("Failed to instantiate res://scenes/main.tscn as Node3D")
		_restore_files()
		quit(1)
		return
	root.add_child(game_root)
	await _step_frames(SETTLE_PHYSICS_FRAMES)

	await _check_main_menu_and_new_game(game_root)
	await _check_escape_menu_pause_and_resume(game_root)
	await _check_multi_slot_save_load_overwrite_and_delete(game_root)
	await _check_settings_audio_and_controls_return(game_root)
	await _check_quit_interception(game_root)

	await _finish(game_root)


func _finish(game_root: Node3D) -> void:
	game_root.call("debug_clear_input")
	game_root.queue_free()
	for _i in range(EXIT_DRAIN_FRAMES):
		await process_frame

	_restore_files()

	var orphans: int = int(Performance.get_monitor(Performance.OBJECT_ORPHAN_NODE_COUNT))
	if orphans != 0:
		_fail("Orphan nodes detected after teardown: %d" % orphans)

	if _failures.is_empty():
		print("PASS: test_menus_and_saves passed %d/%d checks with 0 orphan nodes" % [
			_checks_passed, _checks_passed,
		])
		quit(0)
	else:
		push_error("test_menus_and_saves failed with %d error(s) (%d checks passed)" % [
			_failures.size(), _checks_passed,
		])
		quit(1)
