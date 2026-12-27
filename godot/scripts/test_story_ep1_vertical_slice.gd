## Headless vertical-slice verification suite for Milestone M3 Episode 1 (Frontier & Rural):
## MainHoardDen mount & dynamic Stage_1 visibility, 12-landmark Ep 1 overlay population,
## dog gate & Stray Dog FSM transitions, BiomeMood/shader/music/PA #5 resolution crack,
## Rusty Soup Ladle grab -> SniffSneeze anim, hoard deposit -> Stage 1, save round-trip,
## and clean teardown with zero orphan nodes.
extends SceneTree

const MAIN_SCENE := preload("res://scenes/main.tscn")

const STORY_SAVE_PATH: String = "user://story_save.cfg"
const SETTLE_PHYSICS_FRAMES: int = 8
const AUDIO_SETTLE_PHYSICS_FRAMES: int = 10
const ANIM_SETTLE_PHYSICS_FRAMES: int = 2
const EXIT_DRAIN_FRAMES: int = 4

const EXPECTED_DOG_CHASE_STATE: String = "echo_chase"
const EXPECTED_DOG_HAPPY_STATE: String = "happy_tail_wag"
const EXPECTED_SNEEZE_ANIM_ID: String = "SniffSneeze"
const EXPECTED_PA_CRACK_LINE_ID: int = 5
const MADNESS_FULL_WEIGHT: float = 1.0
const FLOAT_EPS: float = 0.001

var _failures: Array[String] = []
var _checks_passed: int = 0
var _started: bool = false
var _had_existing_save: bool = false
var _existing_save_bytes: PackedByteArray = PackedByteArray()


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


func _step_physics(count: int) -> void:
	for _i in range(count):
		await physics_frame


func _backup_and_clear_save() -> void:
	if not FileAccess.file_exists(STORY_SAVE_PATH):
		_had_existing_save = false
		_existing_save_bytes = PackedByteArray()
		return
	var file: FileAccess = FileAccess.open(STORY_SAVE_PATH, FileAccess.READ)
	if file != null:
		_had_existing_save = true
		_existing_save_bytes = file.get_buffer(file.get_length())
		file.close()
	else:
		_fail("Failed to back up pre-existing %s (err=%d)" % [
			STORY_SAVE_PATH, FileAccess.get_open_error(),
		])
	var abs_path: String = ProjectSettings.globalize_path(STORY_SAVE_PATH)
	var err: Error = DirAccess.remove_absolute(abs_path)
	if err != OK:
		_fail("Failed to clear pre-existing %s before test (err=%d)" % [abs_path, err])


func _restore_save_backup() -> void:
	var abs_path: String = ProjectSettings.globalize_path(STORY_SAVE_PATH)
	if _had_existing_save:
		var file: FileAccess = FileAccess.open(STORY_SAVE_PATH, FileAccess.WRITE)
		if file != null:
			file.store_buffer(_existing_save_bytes)
			file.close()
		else:
			_fail("Failed to restore backed-up %s (err=%d)" % [
				STORY_SAVE_PATH, FileAccess.get_open_error(),
			])
		return
	if FileAccess.file_exists(STORY_SAVE_PATH):
		var err: Error = DirAccess.remove_absolute(abs_path)
		if err != OK:
			_fail("Failed to remove test %s on cleanup (err=%d)" % [abs_path, err])


func _get_dict(game_root: Node3D, method_name: String) -> Dictionary:
	var raw: Variant = game_root.call(method_name)
	if raw is Dictionary:
		return raw as Dictionary
	return {}


func _check_initial_ep1_state(game_root: Node3D) -> void:
	var ok: bool = true
	var ep1: Dictionary = _get_dict(game_root, "debug_ep1_state")
	if ep1.is_empty():
		_fail("debug_ep1_state() returned empty or non-Dictionary")
		return

	if not bool(ep1.get("main_den_mounted", false)):
		_fail("Expected main_den_mounted == true")
		ok = false
	if int(ep1.get("main_den_stage", -1)) != 0:
		_fail("Expected main_den_stage == 0, got %d" % int(ep1.get("main_den_stage", -1)))
		ok = false
	if bool(ep1.get("stage_1_visible", true)):
		_fail("Expected stage_1_visible == false initially")
		ok = false
	var order_props: int = int(ep1.get("ep1_order_props", 0))
	var madness_props: int = int(ep1.get("ep1_madness_props", 0))
	if order_props <= 0:
		_fail("Expected ep1_order_props > 0, got %d" % order_props)
		ok = false
	if madness_props <= 0:
		_fail("Expected ep1_madness_props > 0, got %d" % madness_props)
		ok = false
	if bool(ep1.get("dog_gate_open", true)):
		_fail("Expected dog_gate_open == false initially")
		ok = false
	if bool(ep1.get("ep1_completed", true)):
		_fail("Expected ep1_completed == false initially")
		ok = false

	if ok:
		_pass(
			"initial_ep1_state",
			"den=mounted(0) order=%d madness=%d gate=closed dog=%s" % [
				order_props, madness_props, String(ep1.get("dog_state", "")),
			]
		)


func _check_foghorn_opens_dog_gate(game_root: Node3D) -> void:
	var ok: bool = true
	if not bool(game_root.call("debug_emit_story_trigger", "T_EP1_CLIPBOARD")):
		_fail("debug_emit_story_trigger('T_EP1_CLIPBOARD') returned false")
		ok = false
	if not bool(game_root.call("debug_emit_story_trigger", "T_EP1_FOGHORN_JAM")):
		_fail("debug_emit_story_trigger('T_EP1_FOGHORN_JAM') returned false")
		ok = false

	await _step_physics(ANIM_SETTLE_PHYSICS_FRAMES)

	var ep1: Dictionary = _get_dict(game_root, "debug_ep1_state")
	if not bool(ep1.get("dog_gate_open", false)):
		_fail("Expected dog_gate_open == true after T_EP1_FOGHORN_JAM")
		ok = false
	var dog_state: String = String(ep1.get("dog_state", ""))
	if dog_state != EXPECTED_DOG_CHASE_STATE:
		_fail("Expected dog_state == '%s' after foghorn jam, got '%s'" % [
			EXPECTED_DOG_CHASE_STATE, dog_state,
		])
		ok = false

	if ok:
		_pass("foghorn_opens_dog_gate", "dog_gate_open=true dog_state=%s" % dog_state)


func _check_dog_reunion_completes_ep1(game_root: Node3D) -> void:
	var ok: bool = true
	if not bool(game_root.call("debug_emit_story_trigger", "T_EP1_RURAL_TIEIN")):
		_fail("debug_emit_story_trigger('T_EP1_RURAL_TIEIN') returned false")
		ok = false
	if not bool(game_root.call("debug_emit_story_trigger", "T_EP1_DOG_REUNION")):
		_fail("debug_emit_story_trigger('T_EP1_DOG_REUNION') returned false")
		ok = false

	await _step_physics(AUDIO_SETTLE_PHYSICS_FRAMES)

	var ep1: Dictionary = _get_dict(game_root, "debug_ep1_state")
	if not bool(ep1.get("ep1_completed", false)):
		_fail("Expected ep1_completed == true after T_EP1_DOG_REUNION")
		ok = false
	var dog_state: String = String(ep1.get("dog_state", ""))
	if dog_state != EXPECTED_DOG_HAPPY_STATE:
		_fail("Expected dog_state == '%s' after reunion, got '%s'" % [
			EXPECTED_DOG_HAPPY_STATE, dog_state,
		])
		ok = false

	var overlay: Dictionary = _get_dict(game_root, "debug_story_overlay_state")
	var madness_raw: Variant = overlay.get("g_biome_madness", [])
	var ep1_madness: float = -1.0
	if madness_raw is Array and (madness_raw as Array).size() >= 1:
		ep1_madness = float((madness_raw as Array)[0])
	if absf(ep1_madness - MADNESS_FULL_WEIGHT) > FLOAT_EPS:
		_fail("Expected g_biome_madness[0] == %.1f, got %.4f" % [
			MADNESS_FULL_WEIGHT, ep1_madness,
		])
		ok = false

	var audio: Dictionary = _get_dict(game_root, "debug_story_audio_state")
	var weights_raw: Variant = audio.get("music_stem_weights", [])
	var stem_1: float = -1.0
	var stem_4: float = -1.0
	if weights_raw is Array and (weights_raw as Array).size() >= 5:
		var weights: Array = weights_raw as Array
		stem_1 = float(weights[1])
		stem_4 = float(weights[4])
	if stem_1 <= 0.0:
		_fail("Expected music_stem_weights[1] > 0.0 after Ep1 madness, got %.4f" % stem_1)
		ok = false
	if stem_4 <= 0.0:
		_fail("Expected music_stem_weights[4] > 0.0 after Ep1 madness, got %.4f" % stem_4)
		ok = false

	var pa: Dictionary = _get_dict(game_root, "debug_pa_queue_state")
	var audio_pa_id: int = int(audio.get("pa_active_line_id", 0))
	var queue_pa_id: int = int(pa.get("active_line_id", 0))
	var queued_count: int = int(pa.get("queued_count", 0))
	var pa5_active_or_queued: bool = (
		audio_pa_id == EXPECTED_PA_CRACK_LINE_ID
		or queue_pa_id == EXPECTED_PA_CRACK_LINE_ID
	)
	if not pa5_active_or_queued:
		_fail("Expected PA #%d active or queued (audio_id=%d queue_id=%d queued=%d)" % [
			EXPECTED_PA_CRACK_LINE_ID, audio_pa_id, queue_pa_id, queued_count,
		])
		ok = false

	if ok:
		_pass(
			"dog_reunion_completes_ep1",
			"ep1_completed=true madness[0]=%.2f dog=%s stems=[1]=%.3f,[4]=%.3f pa=%d" % [
				ep1_madness, dog_state, stem_1, stem_4, audio_pa_id,
			]
		)


func _check_ladle_grab_and_sneeze(game_root: Node3D) -> void:
	var ok: bool = true
	if not bool(game_root.call("debug_emit_story_trigger", "T_EP1_LADLE_GRAB")):
		_fail("debug_emit_story_trigger('T_EP1_LADLE_GRAB') returned false")
		ok = false

	await _step_physics(ANIM_SETTLE_PHYSICS_FRAMES)

	var ep1: Dictionary = _get_dict(game_root, "debug_ep1_state")
	if not bool(ep1.get("rusty_ladle_collected", false)):
		_fail("Expected rusty_ladle_collected == true after T_EP1_LADLE_GRAB")
		ok = false

	var actors: Dictionary = _get_dict(game_root, "debug_story_actors_state")
	var anim_id: String = String(actors.get("ferret_story_anim", ""))
	if anim_id != EXPECTED_SNEEZE_ANIM_ID:
		_fail("Expected ferret_story_anim == '%s' after ladle grab, got '%s'" % [
			EXPECTED_SNEEZE_ANIM_ID, anim_id,
		])
		ok = false

	if ok:
		_pass("ladle_grab_and_sneeze", "rusty_ladle_collected=true anim=%s" % anim_id)


func _check_den_stage_1_deposit(game_root: Node3D) -> void:
	var ok: bool = true
	if not bool(game_root.call("debug_emit_story_trigger", "T_EP1_DEN_1_4")):
		_fail("debug_emit_story_trigger('T_EP1_DEN_1_4') returned false")
		ok = false

	await _step_physics(ANIM_SETTLE_PHYSICS_FRAMES)

	var ep1: Dictionary = _get_dict(game_root, "debug_ep1_state")
	if int(ep1.get("main_den_stage", -1)) != 1:
		_fail("Expected main_den_stage == 1 after T_EP1_DEN_1_4, got %d" % int(ep1.get("main_den_stage", -1)))
		ok = false
	if not bool(ep1.get("stage_1_visible", false)):
		_fail("Expected stage_1_visible == true after T_EP1_DEN_1_4")
		ok = false
	if not bool(ep1.get("rusty_ladle_deposited", false)):
		_fail("Expected rusty_ladle_deposited == true after T_EP1_DEN_1_4")
		ok = false

	if ok:
		_pass("den_stage_1_deposit", "main_den_stage=1 stage_1_visible=true deposited=true")


func _check_save_reload_and_reset(game_root: Node3D) -> void:
	var ok: bool = true
	var reload_res: Dictionary = _get_dict(game_root, "debug_reload_story_save")
	if reload_res.is_empty():
		_fail("debug_reload_story_save() returned empty or non-Dictionary")
		return

	if not bool(reload_res.get("loaded", false)):
		_fail("Expected reload loaded == true, got %s" % str(reload_res))
		ok = false
	var warnings_raw: Variant = reload_res.get("warnings", [])
	if not (warnings_raw is Array) or not (warnings_raw as Array).is_empty():
		_fail("Expected empty reload warnings, got %s" % str(warnings_raw))
		ok = false
	if int(reload_res.get("hoard_den_stage", -1)) != 1:
		_fail("Expected reload hoard_den_stage == 1, got %d" % int(reload_res.get("hoard_den_stage", -1)))
		ok = false

	if not bool(game_root.call("debug_reset_story_save")):
		_fail("debug_reset_story_save() returned false on cleanup")
		ok = false

	if ok:
		_pass("save_reload_and_reset", "loaded=true warnings=0 hoard_den_stage=1 reset=ok")


func _run_checks() -> void:
	_backup_and_clear_save()

	var game_root: Node3D = MAIN_SCENE.instantiate() as Node3D
	if game_root == null:
		_fail("Failed to instantiate res://scenes/main.tscn as Node3D")
		_restore_save_backup()
		quit(1)
		return
	root.add_child(game_root)

	await _step_physics(SETTLE_PHYSICS_FRAMES)

	_check_initial_ep1_state(game_root)
	await _check_foghorn_opens_dog_gate(game_root)
	await _check_dog_reunion_completes_ep1(game_root)
	await _check_ladle_grab_and_sneeze(game_root)
	await _check_den_stage_1_deposit(game_root)
	_check_save_reload_and_reset(game_root)

	_finish(game_root)


func _finish(game_root: Node3D) -> void:
	game_root.queue_free()
	for _i in range(EXIT_DRAIN_FRAMES):
		await process_frame

	_restore_save_backup()

	var orphans: int = int(Performance.get_monitor(Performance.OBJECT_ORPHAN_NODE_COUNT))
	if orphans != 0:
		_fail("Orphan nodes detected after teardown: %d" % orphans)

	if _failures.is_empty():
		print("PASS: test_story_ep1_vertical_slice passed %d/%d checks with 0 orphan nodes" % [
			_checks_passed, _checks_passed,
		])
		quit(0)
	else:
		push_error("test_story_ep1_vertical_slice failed with %d error(s) (%d checks passed)" % [
			_failures.size(), _checks_passed,
		])
		quit(1)
