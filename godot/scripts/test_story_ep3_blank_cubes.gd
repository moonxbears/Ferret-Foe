## Headless verification suite for Milestone M5 Episode 3 (Urban — Blank Cubes):
## 9-landmark Ep 3 overlay population, east vent intake activating 2 lobby cleaning bots & PA #9,
## pedestal cube swap opening the recessed vault grate & PA #10, Old Photo grab auto-triggering
## Curator Laugh (Ep 3 completion, lobby bot stand-down, g_biome_madness[2], TubaGroove stem[3],
## PA #11 crack), free-order hoard deposit (0 -> 1 before Ep 1/Ep 2, then 1 -> 3 Stage_3),
## save reload round-trip persistence, and clean teardown with zero orphan nodes.
extends SceneTree

const MAIN_SCENE := preload("res://scenes/main.tscn")

const STORY_SAVE_PATH: String = "user://story_save.cfg"
const SETTLE_PHYSICS_FRAMES: int = 8
const AUDIO_SETTLE_PHYSICS_FRAMES: int = 10
const ANIM_SETTLE_PHYSICS_FRAMES: int = 2
const EXIT_DRAIN_FRAMES: int = 4

const EXPECTED_PA_VENT_LINE_ID: int = 9
const EXPECTED_PA_SWAP_LINE_ID: int = 10
const EXPECTED_PA_CRACK_LINE_ID: int = 11
const EXPECTED_EP3_MADNESS_INDEX: int = 2
const EXPECTED_EP3_STEM_INDEX: int = 3
const EXPECTED_LOBBY_BOTS_ACTIVE: int = 2
const EXPECTED_FREE_ORDER_DEN_STAGE: int = 1
const EXPECTED_COMBINED_DEN_STAGE: int = 3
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


func _check_initial_ep3_state(game_root: Node3D) -> void:
	var ok: bool = true
	var ep3: Dictionary = _get_dict(game_root, "debug_ep3_state")
	if ep3.is_empty():
		_fail("debug_ep3_state() returned empty or non-Dictionary")
		return

	if int(ep3.get("main_den_stage", -1)) != 0:
		_fail("Expected main_den_stage == 0, got %d" % int(ep3.get("main_den_stage", -1)))
		ok = false
	if bool(ep3.get("stage_3_visible", true)):
		_fail("Expected stage_3_visible == false initially")
		ok = false
	var order_props: int = int(ep3.get("ep3_order_props", 0))
	var madness_props: int = int(ep3.get("ep3_madness_props", 0))
	if order_props <= 0:
		_fail("Expected ep3_order_props > 0, got %d" % order_props)
		ok = false
	if madness_props <= 0:
		_fail("Expected ep3_madness_props > 0, got %d" % madness_props)
		ok = false
	if bool(ep3.get("vent_entered", true)):
		_fail("Expected vent_entered == false initially")
		ok = false
	if bool(ep3.get("vault_open", true)):
		_fail("Expected vault_open == false initially")
		ok = false
	if bool(ep3.get("photo_taken", true)):
		_fail("Expected photo_taken == false initially")
		ok = false
	if bool(ep3.get("ep3_completed", true)):
		_fail("Expected ep3_completed == false initially")
		ok = false
	var lobby_bots: int = int(ep3.get("lobby_bots_active", -1))
	if lobby_bots != 0:
		_fail("Expected lobby_bots_active == 0 initially, got %d" % lobby_bots)
		ok = false

	if ok:
		_pass(
			"initial_ep3_state",
			"den=0 order=%d madness=%d vent=false vault=closed photo=false bots=0" % [
				order_props, madness_props,
			]
		)


func _check_vent_enter_activates_bots_and_pa9(game_root: Node3D) -> void:
	var ok: bool = true
	var pa_before: Dictionary = _get_dict(game_root, "debug_pa_queue_state")
	var total_before: int = int(pa_before.get("total_queued", 0))

	if not bool(game_root.call("debug_emit_story_trigger", "T_EP3_VENT_ENTER")):
		_fail("debug_emit_story_trigger('T_EP3_VENT_ENTER') returned false")
		ok = false

	await _step_physics(ANIM_SETTLE_PHYSICS_FRAMES)

	var ep3: Dictionary = _get_dict(game_root, "debug_ep3_state")
	if not bool(ep3.get("vent_entered", false)):
		_fail("Expected vent_entered == true after T_EP3_VENT_ENTER")
		ok = false
	var lobby_bots: int = int(ep3.get("lobby_bots_active", -1))
	if lobby_bots != EXPECTED_LOBBY_BOTS_ACTIVE:
		_fail("Expected lobby_bots_active == %d after T_EP3_VENT_ENTER, got %d" % [
			EXPECTED_LOBBY_BOTS_ACTIVE, lobby_bots,
		])
		ok = false
	if bool(ep3.get("vault_open", true)):
		_fail("Expected vault_open == false after T_EP3_VENT_ENTER")
		ok = false

	var audio: Dictionary = _get_dict(game_root, "debug_story_audio_state")
	var pa: Dictionary = _get_dict(game_root, "debug_pa_queue_state")
	var audio_pa_id: int = int(audio.get("pa_active_line_id", 0))
	var queue_pa_id: int = int(pa.get("active_line_id", 0))
	var queued_count: int = int(pa.get("queued_count", 0))
	var total_after: int = int(pa.get("total_queued", 0))
	var pa9_active_or_queued: bool = (
		audio_pa_id == EXPECTED_PA_VENT_LINE_ID
		or queue_pa_id == EXPECTED_PA_VENT_LINE_ID
		or (queued_count >= 1 and total_after > total_before)
	)
	if not pa9_active_or_queued:
		_fail("Expected PA #%d active or queued (audio_id=%d queue_id=%d queued=%d total=%d->%d)" % [
			EXPECTED_PA_VENT_LINE_ID, audio_pa_id, queue_pa_id, queued_count, total_before, total_after,
		])
		ok = false

	if ok:
		_pass(
			"vent_enter_activates_bots_and_pa9",
			"vent_entered=true bots=%d vault=closed pa=%d queued=%d total=%d" % [
				lobby_bots, queue_pa_id, queued_count, total_after,
			]
		)


func _check_cube_swap_opens_vault_and_pa10(game_root: Node3D) -> void:
	var ok: bool = true
	var pa_before: Dictionary = _get_dict(game_root, "debug_pa_queue_state")
	var total_before: int = int(pa_before.get("total_queued", 0))

	if not bool(game_root.call("debug_emit_story_trigger", "T_EP3_CUBE_SWAP")):
		_fail("debug_emit_story_trigger('T_EP3_CUBE_SWAP') returned false")
		ok = false

	await _step_physics(ANIM_SETTLE_PHYSICS_FRAMES)

	var ep3: Dictionary = _get_dict(game_root, "debug_ep3_state")
	if not bool(ep3.get("vault_open", false)):
		_fail("Expected vault_open == true after T_EP3_CUBE_SWAP")
		ok = false
	if bool(ep3.get("photo_taken", true)):
		_fail("Expected photo_taken == false after T_EP3_CUBE_SWAP")
		ok = false

	var audio: Dictionary = _get_dict(game_root, "debug_story_audio_state")
	var pa: Dictionary = _get_dict(game_root, "debug_pa_queue_state")
	var audio_pa_id: int = int(audio.get("pa_active_line_id", 0))
	var queue_pa_id: int = int(pa.get("active_line_id", 0))
	var queued_count: int = int(pa.get("queued_count", 0))
	var total_after: int = int(pa.get("total_queued", 0))
	# Line 9 and Line 10 are both PaPriority::Ambient (0), so Line 10 queues behind active Line 9.
	var pa10_active_or_queued: bool = (
		audio_pa_id == EXPECTED_PA_SWAP_LINE_ID
		or queue_pa_id == EXPECTED_PA_SWAP_LINE_ID
		or (queue_pa_id > 0 and queued_count >= 1 and total_after > total_before)
	)
	if not pa10_active_or_queued:
		_fail("Expected PA #%d active or queued (audio_id=%d queue_id=%d queued=%d total=%d->%d)" % [
			EXPECTED_PA_SWAP_LINE_ID, audio_pa_id, queue_pa_id, queued_count, total_before, total_after,
		])
		ok = false

	if ok:
		_pass(
			"cube_swap_opens_vault_and_pa10",
			"vault=open photo=false pa_active=%d queued=%d total=%d" % [
				queue_pa_id, queued_count, total_after,
			]
		)


func _check_photo_grab_triggers_curator_laugh_and_ep3_madness(game_root: Node3D) -> void:
	var ok: bool = true
	if not bool(game_root.call("debug_emit_story_trigger", "T_EP3_PHOTO_GRAB")):
		_fail("debug_emit_story_trigger('T_EP3_PHOTO_GRAB') returned false")
		ok = false

	# Stepping physics auto-fires the StateGate T_EP3_CURATOR_LAUGH (RequiresTrigger(BIT_EP3_PHOTO_GRAB)).
	await _step_physics(AUDIO_SETTLE_PHYSICS_FRAMES)

	var ep3: Dictionary = _get_dict(game_root, "debug_ep3_state")
	if not bool(ep3.get("old_photo_collected", false)):
		_fail("Expected old_photo_collected == true after T_EP3_PHOTO_GRAB")
		ok = false
	if not bool(ep3.get("photo_taken", false)):
		_fail("Expected photo_taken == true after T_EP3_PHOTO_GRAB")
		ok = false
	if not bool(ep3.get("ep3_completed", false)):
		_fail("Expected ep3_completed == true via auto-gated T_EP3_CURATOR_LAUGH")
		ok = false
	var lobby_bots: int = int(ep3.get("lobby_bots_active", -1))
	if lobby_bots != 0:
		_fail("Expected lobby_bots_active == 0 after Ep3 completion, got %d" % lobby_bots)
		ok = false

	var overlay: Dictionary = _get_dict(game_root, "debug_story_overlay_state")
	var madness_raw: Variant = overlay.get("g_biome_madness", [])
	var ep3_madness: float = -1.0
	if madness_raw is Array and (madness_raw as Array).size() > EXPECTED_EP3_MADNESS_INDEX:
		ep3_madness = float((madness_raw as Array)[EXPECTED_EP3_MADNESS_INDEX])
	if absf(ep3_madness - MADNESS_FULL_WEIGHT) > FLOAT_EPS:
		_fail("Expected g_biome_madness[%d] == %.1f, got %.4f" % [
			EXPECTED_EP3_MADNESS_INDEX, MADNESS_FULL_WEIGHT, ep3_madness,
		])
		ok = false

	var audio: Dictionary = _get_dict(game_root, "debug_story_audio_state")
	var weights_raw: Variant = audio.get("music_stem_weights", [])
	var stem_3: float = -1.0
	if weights_raw is Array and (weights_raw as Array).size() > EXPECTED_EP3_STEM_INDEX:
		stem_3 = float((weights_raw as Array)[EXPECTED_EP3_STEM_INDEX])
	if stem_3 <= 0.0:
		_fail("Expected music_stem_weights[%d] (TubaGroove) > 0.0 after Ep3 madness, got %.4f" % [
			EXPECTED_EP3_STEM_INDEX, stem_3,
		])
		ok = false

	# Line 11 is PaPriority::ResolutionCrack (1), so it preempts Ambient Line 9/10.
	var pa: Dictionary = _get_dict(game_root, "debug_pa_queue_state")
	var audio_pa_id: int = int(audio.get("pa_active_line_id", 0))
	var queue_pa_id: int = int(pa.get("active_line_id", 0))
	var queued_count: int = int(pa.get("queued_count", 0))
	var pa11_active: bool = (
		audio_pa_id == EXPECTED_PA_CRACK_LINE_ID
		or queue_pa_id == EXPECTED_PA_CRACK_LINE_ID
	)
	if not pa11_active:
		_fail("Expected PA #%d active (audio_id=%d queue_id=%d queued=%d)" % [
			EXPECTED_PA_CRACK_LINE_ID, audio_pa_id, queue_pa_id, queued_count,
		])
		ok = false

	if ok:
		_pass(
			"photo_grab_triggers_curator_laugh_and_ep3_madness",
			"ep3_completed=true bots=0 madness[2]=%.2f stem[3]=%.3f pa=%d" % [
				ep3_madness, stem_3, audio_pa_id,
			]
		)


func _check_free_order_ep3_den_deposit(game_root: Node3D) -> void:
	var ok: bool = true
	if not bool(game_root.call("debug_emit_story_trigger", "T_EP3_DEN_3_4")):
		_fail("debug_emit_story_trigger('T_EP3_DEN_3_4') returned false")
		ok = false

	await _step_physics(ANIM_SETTLE_PHYSICS_FRAMES)

	var ep3: Dictionary = _get_dict(game_root, "debug_ep3_state")
	var stage: int = int(ep3.get("main_den_stage", -1))
	if stage != EXPECTED_FREE_ORDER_DEN_STAGE:
		_fail("Expected main_den_stage == %d after free-order T_EP3_DEN_3_4, got %d" % [
			EXPECTED_FREE_ORDER_DEN_STAGE, stage,
		])
		ok = false
	if not bool(ep3.get("old_photo_deposited", false)):
		_fail("Expected old_photo_deposited == true after T_EP3_DEN_3_4")
		ok = false
	if bool(ep3.get("stage_3_visible", true)):
		_fail("Expected stage_3_visible == false at main_den_stage == %d" % EXPECTED_FREE_ORDER_DEN_STAGE)
		ok = false

	if ok:
		_pass(
			"free_order_ep3_den_deposit",
			"main_den_stage=%d old_photo_deposited=true stage_3_visible=false" % stage
		)


func _check_combined_ep1_ep2_ep3_stage_3(game_root: Node3D) -> void:
	var ok: bool = true
	if not bool(game_root.call("debug_emit_story_trigger", "T_EP1_DEN_1_4")):
		_fail("debug_emit_story_trigger('T_EP1_DEN_1_4') returned false")
		ok = false
	if not bool(game_root.call("debug_emit_story_trigger", "T_EP2_DEN_2_4")):
		_fail("debug_emit_story_trigger('T_EP2_DEN_2_4') returned false")
		ok = false

	await _step_physics(ANIM_SETTLE_PHYSICS_FRAMES)

	var ep3: Dictionary = _get_dict(game_root, "debug_ep3_state")
	var stage: int = int(ep3.get("main_den_stage", -1))
	if stage != EXPECTED_COMBINED_DEN_STAGE:
		_fail("Expected main_den_stage == %d after combined Ep3+Ep1+Ep2 deposit, got %d" % [
			EXPECTED_COMBINED_DEN_STAGE, stage,
		])
		ok = false
	if not bool(ep3.get("stage_3_visible", false)):
		_fail("Expected stage_3_visible == true at main_den_stage == %d" % EXPECTED_COMBINED_DEN_STAGE)
		ok = false

	if ok:
		_pass(
			"combined_ep1_ep2_ep3_stage_3",
			"main_den_stage=%d stage_3_visible=true" % stage
		)


func _check_save_reload_round_trip(game_root: Node3D) -> void:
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

	var ep3: Dictionary = _get_dict(game_root, "debug_ep3_state")
	var reloaded_stage: int = int(ep3.get("main_den_stage", -1))
	if reloaded_stage != EXPECTED_COMBINED_DEN_STAGE:
		_fail("Expected reloaded main_den_stage == %d, got %d" % [
			EXPECTED_COMBINED_DEN_STAGE, reloaded_stage,
		])
		ok = false
	if not bool(ep3.get("stage_3_visible", false)):
		_fail("Expected reloaded stage_3_visible == true")
		ok = false
	if not bool(ep3.get("vault_open", false)):
		_fail("Expected reloaded vault_open == true")
		ok = false
	if not bool(ep3.get("photo_taken", false)):
		_fail("Expected reloaded photo_taken == true")
		ok = false
	if not bool(ep3.get("ep3_completed", false)):
		_fail("Expected reloaded ep3_completed == true")
		ok = false
	if not bool(ep3.get("old_photo_collected", false)):
		_fail("Expected reloaded old_photo_collected == true")
		ok = false
	if not bool(ep3.get("old_photo_deposited", false)):
		_fail("Expected reloaded old_photo_deposited == true")
		ok = false
	if int(ep3.get("lobby_bots_active", -1)) != 0:
		_fail("Expected reloaded lobby_bots_active == 0, got %d" % int(ep3.get("lobby_bots_active", -1)))
		ok = false

	if not bool(game_root.call("debug_reset_story_save")):
		_fail("debug_reset_story_save() returned false on cleanup")
		ok = false

	if ok:
		_pass(
			"save_reload_round_trip",
			"loaded=true warnings=0 den=%d vault=open photo=true ep3=done bots=0 reset=ok" % reloaded_stage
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

	_check_initial_ep3_state(game_root)
	await _check_vent_enter_activates_bots_and_pa9(game_root)
	await _check_cube_swap_opens_vault_and_pa10(game_root)
	await _check_photo_grab_triggers_curator_laugh_and_ep3_madness(game_root)
	await _check_free_order_ep3_den_deposit(game_root)
	await _check_combined_ep1_ep2_ep3_stage_3(game_root)
	_check_save_reload_round_trip(game_root)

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
		print("PASS: test_story_ep3_blank_cubes passed %d/%d checks with 0 orphan nodes" % [
			_checks_passed, _checks_passed,
		])
		quit(0)
	else:
		push_error("test_story_ep3_blank_cubes failed with %d error(s) (%d checks passed)" % [
			_failures.size(), _checks_passed,
		])
		quit(1)
