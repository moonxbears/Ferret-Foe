## Headless verification suite for Milestone M4 Episode 2 (Suburban & Rurban):
## 7-landmark Ep 2 overlay population, velvet cloche pop & Cracked Teacup collection,
## decibel meter redline & skate barricade opening, BiomeMood/shader/music/PA #8 crack,
## true free-order hoard deposit (0 -> 1 before Ep 1, then 1 -> 2 with Ep 1 Stage_2),
## save round-trip persistence, and clean teardown with zero orphan nodes.
extends SceneTree

const MAIN_SCENE := preload("res://scenes/main.tscn")

const STORY_SAVE_PATH: String = "user://story_save.cfg"
const SETTLE_PHYSICS_FRAMES: int = 8
const AUDIO_SETTLE_PHYSICS_FRAMES: int = 10
const ANIM_SETTLE_PHYSICS_FRAMES: int = 2
const EXIT_DRAIN_FRAMES: int = 4

const EXPECTED_PA_CRACK_LINE_ID: int = 8
const EXPECTED_EP2_MADNESS_INDEX: int = 1
const EXPECTED_EP2_STEM_INDEX: int = 2
const EXPECTED_FREE_ORDER_DEN_STAGE: int = 1
const EXPECTED_COMBINED_DEN_STAGE: int = 2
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


func _check_initial_ep2_state(game_root: Node3D) -> void:
	var ok: bool = true
	var ep2: Dictionary = _get_dict(game_root, "debug_ep2_state")
	if ep2.is_empty():
		_fail("debug_ep2_state() returned empty or non-Dictionary")
		return

	if int(ep2.get("main_den_stage", -1)) != 0:
		_fail("Expected main_den_stage == 0, got %d" % int(ep2.get("main_den_stage", -1)))
		ok = false
	if bool(ep2.get("stage_2_visible", true)):
		_fail("Expected stage_2_visible == false initially")
		ok = false
	var order_props: int = int(ep2.get("ep2_order_props", 0))
	var madness_props: int = int(ep2.get("ep2_madness_props", 0))
	if order_props <= 0:
		_fail("Expected ep2_order_props > 0, got %d" % order_props)
		ok = false
	if madness_props <= 0:
		_fail("Expected ep2_madness_props > 0, got %d" % madness_props)
		ok = false
	if bool(ep2.get("cloche_popped", true)):
		_fail("Expected cloche_popped == false initially")
		ok = false
	if bool(ep2.get("skate_barricade_open", true)):
		_fail("Expected skate_barricade_open == false initially")
		ok = false
	if bool(ep2.get("ep2_completed", true)):
		_fail("Expected ep2_completed == false initially")
		ok = false

	if ok:
		_pass(
			"initial_ep2_state",
			"den=0 order=%d madness=%d cloche=closed barricade=closed" % [
				order_props, madness_props,
			]
		)


func _check_cloche_pop_collects_teacup(game_root: Node3D) -> void:
	var ok: bool = true
	if not bool(game_root.call("debug_emit_story_trigger", "T_EP2_CLOCHE_POP")):
		_fail("debug_emit_story_trigger('T_EP2_CLOCHE_POP') returned false")
		ok = false

	await _step_physics(ANIM_SETTLE_PHYSICS_FRAMES)

	var ep2: Dictionary = _get_dict(game_root, "debug_ep2_state")
	if not bool(ep2.get("cloche_popped", false)):
		_fail("Expected cloche_popped == true after T_EP2_CLOCHE_POP")
		ok = false
	if not bool(ep2.get("cracked_teacup_collected", false)):
		_fail("Expected cracked_teacup_collected == true after T_EP2_CLOCHE_POP")
		ok = false

	if ok:
		_pass("cloche_pop_collects_teacup", "cloche_popped=true cracked_teacup_collected=true")


func _check_decibel_pop_completes_ep2(game_root: Node3D) -> void:
	var ok: bool = true
	if not bool(game_root.call("debug_emit_story_trigger", "T_EP2_DECIBEL_POP")):
		_fail("debug_emit_story_trigger('T_EP2_DECIBEL_POP') returned false")
		ok = false

	await _step_physics(AUDIO_SETTLE_PHYSICS_FRAMES)

	var ep2: Dictionary = _get_dict(game_root, "debug_ep2_state")
	if not bool(ep2.get("ep2_completed", false)):
		_fail("Expected ep2_completed == true after T_EP2_DECIBEL_POP")
		ok = false
	if not bool(ep2.get("skate_barricade_open", false)):
		_fail("Expected skate_barricade_open == true after T_EP2_DECIBEL_POP")
		ok = false

	var overlay: Dictionary = _get_dict(game_root, "debug_story_overlay_state")
	var madness_raw: Variant = overlay.get("g_biome_madness", [])
	var ep2_madness: float = -1.0
	if madness_raw is Array and (madness_raw as Array).size() > EXPECTED_EP2_MADNESS_INDEX:
		ep2_madness = float((madness_raw as Array)[EXPECTED_EP2_MADNESS_INDEX])
	if absf(ep2_madness - MADNESS_FULL_WEIGHT) > FLOAT_EPS:
		_fail("Expected g_biome_madness[%d] == %.1f, got %.4f" % [
			EXPECTED_EP2_MADNESS_INDEX, MADNESS_FULL_WEIGHT, ep2_madness,
		])
		ok = false

	var audio: Dictionary = _get_dict(game_root, "debug_story_audio_state")
	var weights_raw: Variant = audio.get("music_stem_weights", [])
	var stem_2: float = -1.0
	if weights_raw is Array and (weights_raw as Array).size() > EXPECTED_EP2_STEM_INDEX:
		stem_2 = float((weights_raw as Array)[EXPECTED_EP2_STEM_INDEX])
	if stem_2 <= 0.0:
		_fail("Expected music_stem_weights[%d] > 0.0 after Ep2 madness, got %.4f" % [
			EXPECTED_EP2_STEM_INDEX, stem_2,
		])
		ok = false

	var pa: Dictionary = _get_dict(game_root, "debug_pa_queue_state")
	var audio_pa_id: int = int(audio.get("pa_active_line_id", 0))
	var queue_pa_id: int = int(pa.get("active_line_id", 0))
	var queued_count: int = int(pa.get("queued_count", 0))
	var pa8_active_or_queued: bool = (
		audio_pa_id == EXPECTED_PA_CRACK_LINE_ID
		or queue_pa_id == EXPECTED_PA_CRACK_LINE_ID
	)
	if not pa8_active_or_queued:
		_fail("Expected PA #%d active or queued (audio_id=%d queue_id=%d queued=%d)" % [
			EXPECTED_PA_CRACK_LINE_ID, audio_pa_id, queue_pa_id, queued_count,
		])
		ok = false

	if ok:
		_pass(
			"decibel_pop_completes_ep2",
			"ep2_completed=true barricade=open madness[1]=%.2f stem[2]=%.3f pa=%d" % [
				ep2_madness, stem_2, audio_pa_id,
			]
		)


func _check_free_order_den_deposit(game_root: Node3D) -> void:
	var ok: bool = true
	if not bool(game_root.call("debug_emit_story_trigger", "T_EP2_DEN_2_4")):
		_fail("debug_emit_story_trigger('T_EP2_DEN_2_4') returned false")
		ok = false

	await _step_physics(ANIM_SETTLE_PHYSICS_FRAMES)

	var ep2: Dictionary = _get_dict(game_root, "debug_ep2_state")
	var stage: int = int(ep2.get("main_den_stage", -1))
	if stage != EXPECTED_FREE_ORDER_DEN_STAGE:
		_fail("Expected main_den_stage == %d after free-order T_EP2_DEN_2_4, got %d" % [
			EXPECTED_FREE_ORDER_DEN_STAGE, stage,
		])
		ok = false
	if not bool(ep2.get("cracked_teacup_deposited", false)):
		_fail("Expected cracked_teacup_deposited == true after T_EP2_DEN_2_4")
		ok = false

	if ok:
		_pass(
			"free_order_ep2_den_deposit",
			"main_den_stage=%d cracked_teacup_deposited=true" % stage
		)


func _check_combined_ep1_plus_ep2_stage_2(game_root: Node3D) -> void:
	var ok: bool = true
	if not bool(game_root.call("debug_emit_story_trigger", "T_EP1_DEN_1_4")):
		_fail("debug_emit_story_trigger('T_EP1_DEN_1_4') returned false")
		ok = false

	await _step_physics(ANIM_SETTLE_PHYSICS_FRAMES)

	var ep2: Dictionary = _get_dict(game_root, "debug_ep2_state")
	var stage: int = int(ep2.get("main_den_stage", -1))
	if stage != EXPECTED_COMBINED_DEN_STAGE:
		_fail("Expected main_den_stage == %d after combined Ep2+Ep1 deposit, got %d" % [
			EXPECTED_COMBINED_DEN_STAGE, stage,
		])
		ok = false
	if not bool(ep2.get("stage_2_visible", false)):
		_fail("Expected stage_2_visible == true at main_den_stage == %d" % EXPECTED_COMBINED_DEN_STAGE)
		ok = false

	if ok:
		_pass(
			"combined_ep1_plus_ep2_stage_2",
			"main_den_stage=%d stage_2_visible=true" % stage
		)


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
	var reloaded_stage: int = int(reload_res.get("hoard_den_stage", -1))
	if reloaded_stage != EXPECTED_COMBINED_DEN_STAGE:
		_fail("Expected reload hoard_den_stage == %d, got %d" % [
			EXPECTED_COMBINED_DEN_STAGE, reloaded_stage,
		])
		ok = false

	if not bool(game_root.call("debug_reset_story_save")):
		_fail("debug_reset_story_save() returned false on cleanup")
		ok = false

	if ok:
		_pass(
			"save_reload_and_reset",
			"loaded=true warnings=0 hoard_den_stage=%d reset=ok" % reloaded_stage
		)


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

	_check_initial_ep2_state(game_root)
	await _check_cloche_pop_collects_teacup(game_root)
	await _check_decibel_pop_completes_ep2(game_root)
	await _check_free_order_den_deposit(game_root)
	await _check_combined_ep1_plus_ep2_stage_2(game_root)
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
		print("PASS: test_story_ep2_crooked_flamingo passed %d/%d checks with 0 orphan nodes" % [
			_checks_passed, _checks_passed,
		])
		quit(0)
	else:
		push_error("test_story_ep2_crooked_flamingo failed with %d error(s) (%d checks passed)" % [
			_failures.size(), _checks_passed,
		])
		quit(1)
