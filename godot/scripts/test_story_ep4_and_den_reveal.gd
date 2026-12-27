## Headless verification suite for Milestone M6 Episode 4 (Megalopolis — Rail Derail & Trophy)
## and Pre-Climax 4/4 Den Reveal & Dome Lockdown:
## 5-landmark + 4-station Ep 4 overlay population, turnstile jam & PA #12, rail derail unlocking
## the atrium lock + RailScheduleState::DerailedFestive + g_biome_madness[3] + KazooLead stem[4]
## + PA #13/#14 crack, GlowingKidsTrophy grab completing Ep 4, free-order Trophy-first hoard
## deposit (stage 1, NOT PreClimaxReveal), all 4 deposits triggering Stage_4 Treehouse Reveal
## + FrostedShutters + g_dome_frost=1.0 + PA #15/#16 lockdown, save reload round-trip persistence,
## and clean teardown with zero orphan nodes.
extends SceneTree

const MAIN_SCENE := preload("res://scenes/main.tscn")

const STORY_SAVE_PATH: String = "user://story_save.cfg"
const SETTLE_PHYSICS_FRAMES: int = 8
const AUDIO_SETTLE_PHYSICS_FRAMES: int = 10
const ANIM_SETTLE_PHYSICS_FRAMES: int = 2
const EXIT_DRAIN_FRAMES: int = 4

const EXPECTED_PA_TURNSTILE_LINE_ID: int = 12
const EXPECTED_PA_DERAIL_CRACK_LINE_ID: int = 13
const EXPECTED_PA_DERAIL_PIER_LINE_ID: int = 14
const EXPECTED_PA_REVEAL_LINE_ID: int = 15
const EXPECTED_PA_LOCK_LINE_ID: int = 16
const EXPECTED_EP4_MADNESS_INDEX: int = 3
const EXPECTED_EP4_STEM_INDEX: int = 4
const EXPECTED_EP4_STATION_COUNT: int = 4
const EXPECTED_FREE_ORDER_DEN_STAGE: int = 1
const EXPECTED_FINAL_DEN_STAGE: int = 4
const EXPECTED_PRECLIMAX_PHASE: String = "PreClimaxReveal"
const EXPECTED_RAIL_ON_TIME: String = "on_time"
const EXPECTED_RAIL_DERAILED: String = "derailed_festive"
const MADNESS_FULL_WEIGHT: float = 1.0
const DOME_FROST_LOCKED: float = 1.0
const DOME_FROST_CLEAR: float = 0.0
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


func _check_initial_ep4_state(game_root: Node3D) -> void:
	var ok: bool = true
	var ep4: Dictionary = _get_dict(game_root, "debug_ep4_state")
	if ep4.is_empty():
		_fail("debug_ep4_state() returned empty or non-Dictionary")
		return

	if int(ep4.get("main_den_stage", -1)) != 0:
		_fail("Expected main_den_stage == 0, got %d" % int(ep4.get("main_den_stage", -1)))
		ok = false
	if bool(ep4.get("stage_4_visible", true)):
		_fail("Expected stage_4_visible == false initially")
		ok = false
	var order_props: int = int(ep4.get("ep4_order_props", 0))
	var madness_props: int = int(ep4.get("ep4_madness_props", 0))
	var station_count: int = int(ep4.get("ep4_station_count", 0))
	if order_props <= 0:
		_fail("Expected ep4_order_props > 0, got %d" % order_props)
		ok = false
	if madness_props <= 0:
		_fail("Expected ep4_madness_props > 0, got %d" % madness_props)
		ok = false
	if station_count != EXPECTED_EP4_STATION_COUNT:
		_fail("Expected ep4_station_count == %d, got %d" % [EXPECTED_EP4_STATION_COUNT, station_count])
		ok = false
	if bool(ep4.get("turnstile_jammed", true)):
		_fail("Expected turnstile_jammed == false initially")
		ok = false
	if bool(ep4.get("rail_derailed", true)):
		_fail("Expected rail_derailed == false initially")
		ok = false
	var rail_state: String = str(ep4.get("rail_schedule_state", ""))
	if rail_state != EXPECTED_RAIL_ON_TIME:
		_fail("Expected rail_schedule_state == '%s', got '%s'" % [EXPECTED_RAIL_ON_TIME, rail_state])
		ok = false
	if bool(ep4.get("atrium_unlocked", true)):
		_fail("Expected atrium_unlocked == false initially")
		ok = false
	if bool(ep4.get("trophy_taken", true)):
		_fail("Expected trophy_taken == false initially")
		ok = false
	if bool(ep4.get("ep4_completed", true)):
		_fail("Expected ep4_completed == false initially")
		ok = false
	if bool(ep4.get("trophy_collected", true)):
		_fail("Expected trophy_collected == false initially")
		ok = false
	if bool(ep4.get("trophy_deposited", true)):
		_fail("Expected trophy_deposited == false initially")
		ok = false
	if bool(ep4.get("dome_frosted_shutters", true)):
		_fail("Expected dome_frosted_shutters == false initially")
		ok = false
	var frost: float = float(ep4.get("g_dome_frost", -1.0))
	if absf(frost - DOME_FROST_CLEAR) > FLOAT_EPS:
		_fail("Expected g_dome_frost == %.1f initially, got %.4f" % [DOME_FROST_CLEAR, frost])
		ok = false

	if ok:
		_pass(
			"initial_ep4_state",
			"den=0 order=%d madness=%d stations=%d rail=%s atrium=locked shutters=false frost=%.1f" % [
				order_props, madness_props, station_count, rail_state, frost,
			]
		)


func _check_turnstile_jam_and_pa12(game_root: Node3D) -> void:
	var ok: bool = true
	var pa_before: Dictionary = _get_dict(game_root, "debug_pa_queue_state")
	var total_before: int = int(pa_before.get("total_queued", 0))

	if not bool(game_root.call("debug_emit_story_trigger", "T_EP4_TURNSTILE_JAM")):
		_fail("debug_emit_story_trigger('T_EP4_TURNSTILE_JAM') returned false")
		ok = false

	await _step_physics(ANIM_SETTLE_PHYSICS_FRAMES)

	var ep4: Dictionary = _get_dict(game_root, "debug_ep4_state")
	if not bool(ep4.get("turnstile_jammed", false)):
		_fail("Expected turnstile_jammed == true after T_EP4_TURNSTILE_JAM")
		ok = false
	if bool(ep4.get("rail_derailed", true)):
		_fail("Expected rail_derailed == false after turnstile jam only")
		ok = false
	if bool(ep4.get("atrium_unlocked", true)):
		_fail("Expected atrium_unlocked == false after turnstile jam only")
		ok = false

	var audio: Dictionary = _get_dict(game_root, "debug_story_audio_state")
	var pa: Dictionary = _get_dict(game_root, "debug_pa_queue_state")
	var audio_pa_id: int = int(audio.get("pa_active_line_id", 0))
	var queue_pa_id: int = int(pa.get("active_line_id", 0))
	var queued_count: int = int(pa.get("queued_count", 0))
	var total_after: int = int(pa.get("total_queued", 0))
	var pa12_active_or_queued: bool = (
		audio_pa_id == EXPECTED_PA_TURNSTILE_LINE_ID
		or queue_pa_id == EXPECTED_PA_TURNSTILE_LINE_ID
		or (queued_count >= 1 and total_after > total_before)
	)
	if not pa12_active_or_queued:
		_fail("Expected PA #%d active or queued (audio_id=%d queue_id=%d queued=%d total=%d->%d)" % [
			EXPECTED_PA_TURNSTILE_LINE_ID, audio_pa_id, queue_pa_id, queued_count, total_before, total_after,
		])
		ok = false

	if ok:
		_pass(
			"turnstile_jam_and_pa12",
			"turnstile_jammed=true rail=on_time atrium=locked pa=%d queued=%d total=%d" % [
				queue_pa_id, queued_count, total_after,
			]
		)


func _check_rail_derail_unlocks_atrium_and_ep4_madness(game_root: Node3D) -> void:
	var ok: bool = true
	var pa_before: Dictionary = _get_dict(game_root, "debug_pa_queue_state")
	var total_before: int = int(pa_before.get("total_queued", 0))

	if not bool(game_root.call("debug_emit_story_trigger", "T_EP4_RAIL_DERAIL")):
		_fail("debug_emit_story_trigger('T_EP4_RAIL_DERAIL') returned false")
		ok = false

	await _step_physics(AUDIO_SETTLE_PHYSICS_FRAMES)

	var ep4: Dictionary = _get_dict(game_root, "debug_ep4_state")
	if not bool(ep4.get("rail_derailed", false)):
		_fail("Expected rail_derailed == true after T_EP4_RAIL_DERAIL")
		ok = false
	var rail_state: String = str(ep4.get("rail_schedule_state", ""))
	if rail_state != EXPECTED_RAIL_DERAILED:
		_fail("Expected rail_schedule_state == '%s', got '%s'" % [EXPECTED_RAIL_DERAILED, rail_state])
		ok = false
	if not bool(ep4.get("atrium_unlocked", false)):
		_fail("Expected atrium_unlocked == true after T_EP4_RAIL_DERAIL")
		ok = false
	if bool(ep4.get("ep4_completed", true)):
		_fail("Expected ep4_completed == false before trophy grab")
		ok = false

	var overlay: Dictionary = _get_dict(game_root, "debug_story_overlay_state")
	var madness_raw: Variant = overlay.get("g_biome_madness", [])
	var ep4_madness: float = -1.0
	if madness_raw is Array and (madness_raw as Array).size() > EXPECTED_EP4_MADNESS_INDEX:
		ep4_madness = float((madness_raw as Array)[EXPECTED_EP4_MADNESS_INDEX])
	if absf(ep4_madness - MADNESS_FULL_WEIGHT) > FLOAT_EPS:
		_fail("Expected g_biome_madness[%d] == %.1f, got %.4f" % [
			EXPECTED_EP4_MADNESS_INDEX, MADNESS_FULL_WEIGHT, ep4_madness,
		])
		ok = false

	var audio: Dictionary = _get_dict(game_root, "debug_story_audio_state")
	var weights_raw: Variant = audio.get("music_stem_weights", [])
	var stem_4: float = -1.0
	if weights_raw is Array and (weights_raw as Array).size() > EXPECTED_EP4_STEM_INDEX:
		stem_4 = float((weights_raw as Array)[EXPECTED_EP4_STEM_INDEX])
	if stem_4 <= 0.0:
		_fail("Expected music_stem_weights[%d] (KazooLead) > 0.0 after Ep4 madness, got %.4f" % [
			EXPECTED_EP4_STEM_INDEX, stem_4,
		])
		ok = false

	# Lines #13 and #14 are PaPriority::ResolutionCrack (1), so they preempt Ambient Line #12.
	var pa: Dictionary = _get_dict(game_root, "debug_pa_queue_state")
	var audio_pa_id: int = int(audio.get("pa_active_line_id", 0))
	var queue_pa_id: int = int(pa.get("active_line_id", 0))
	var queued_count: int = int(pa.get("queued_count", 0))
	var total_after: int = int(pa.get("total_queued", 0))
	var crack_active: bool = (
		audio_pa_id == EXPECTED_PA_DERAIL_CRACK_LINE_ID
		or queue_pa_id == EXPECTED_PA_DERAIL_CRACK_LINE_ID
		or audio_pa_id == EXPECTED_PA_DERAIL_PIER_LINE_ID
		or queue_pa_id == EXPECTED_PA_DERAIL_PIER_LINE_ID
	)
	if not crack_active or total_after <= total_before:
		_fail("Expected PA #%d/#%d active (audio_id=%d queue_id=%d queued=%d total=%d->%d)" % [
			EXPECTED_PA_DERAIL_CRACK_LINE_ID, EXPECTED_PA_DERAIL_PIER_LINE_ID,
			audio_pa_id, queue_pa_id, queued_count, total_before, total_after,
		])
		ok = false

	if ok:
		_pass(
			"rail_derail_unlocks_atrium_and_ep4_madness",
			"rail=%s atrium=unlocked madness[3]=%.2f stem[4]=%.3f pa=%d queued=%d" % [
				rail_state, ep4_madness, stem_4, queue_pa_id, queued_count,
			]
		)


func _check_trophy_grab_completes_ep4(game_root: Node3D) -> void:
	var ok: bool = true
	if not bool(game_root.call("debug_emit_story_trigger", "T_EP4_TROPHY_GRAB")):
		_fail("debug_emit_story_trigger('T_EP4_TROPHY_GRAB') returned false")
		ok = false

	await _step_physics(ANIM_SETTLE_PHYSICS_FRAMES)

	var ep4: Dictionary = _get_dict(game_root, "debug_ep4_state")
	if not bool(ep4.get("trophy_collected", false)):
		_fail("Expected trophy_collected == true after T_EP4_TROPHY_GRAB")
		ok = false
	if not bool(ep4.get("trophy_taken", false)):
		_fail("Expected trophy_taken == true after T_EP4_TROPHY_GRAB")
		ok = false
	if not bool(ep4.get("atrium_unlocked", false)):
		_fail("Expected atrium_unlocked == true after T_EP4_TROPHY_GRAB")
		ok = false
	if not bool(ep4.get("ep4_completed", false)):
		_fail("Expected ep4_completed == true after T_EP4_TROPHY_GRAB")
		ok = false

	if ok:
		_pass(
			"trophy_grab_completes_ep4",
			"trophy_collected=true trophy_taken=true ep4_completed=true"
		)


func _check_free_order_trophy_first_deposit(game_root: Node3D) -> void:
	var ok: bool = true
	if not bool(game_root.call("debug_emit_story_trigger", "T_PRECLIMAX_DEN_4_4")):
		_fail("debug_emit_story_trigger('T_PRECLIMAX_DEN_4_4') returned false")
		ok = false

	await _step_physics(ANIM_SETTLE_PHYSICS_FRAMES)

	var ep4: Dictionary = _get_dict(game_root, "debug_ep4_state")
	var stage: int = int(ep4.get("main_den_stage", -1))
	var phase: String = str(ep4.get("phase", ""))
	if stage != EXPECTED_FREE_ORDER_DEN_STAGE:
		_fail("Expected main_den_stage == %d after Trophy-first T_PRECLIMAX_DEN_4_4, got %d" % [
			EXPECTED_FREE_ORDER_DEN_STAGE, stage,
		])
		ok = false
	if not bool(ep4.get("trophy_deposited", false)):
		_fail("Expected trophy_deposited == true after T_PRECLIMAX_DEN_4_4")
		ok = false
	if phase == EXPECTED_PRECLIMAX_PHASE:
		_fail("Expected phase != '%s' with only 1/4 deposits" % EXPECTED_PRECLIMAX_PHASE)
		ok = false
	if bool(ep4.get("stage_4_visible", true)):
		_fail("Expected stage_4_visible == false at main_den_stage == %d" % EXPECTED_FREE_ORDER_DEN_STAGE)
		ok = false
	if bool(ep4.get("dome_frosted_shutters", true)):
		_fail("Expected dome_frosted_shutters == false at main_den_stage == %d" % EXPECTED_FREE_ORDER_DEN_STAGE)
		ok = false

	if ok:
		_pass(
			"free_order_trophy_first_deposit",
			"main_den_stage=%d phase=%s trophy_deposited=true shutters=false" % [stage, phase]
		)


func _check_all_4_deposits_trigger_treehouse_reveal_and_dome_lock(game_root: Node3D) -> void:
	var ok: bool = true
	var pa_before: Dictionary = _get_dict(game_root, "debug_pa_queue_state")
	var total_before: int = int(pa_before.get("total_queued", 0))

	if not bool(game_root.call("debug_emit_story_trigger", "T_EP1_DEN_1_4")):
		_fail("debug_emit_story_trigger('T_EP1_DEN_1_4') returned false")
		ok = false
	if not bool(game_root.call("debug_emit_story_trigger", "T_EP2_DEN_2_4")):
		_fail("debug_emit_story_trigger('T_EP2_DEN_2_4') returned false")
		ok = false
	if not bool(game_root.call("debug_emit_story_trigger", "T_EP3_DEN_3_4")):
		_fail("debug_emit_story_trigger('T_EP3_DEN_3_4') returned false")
		ok = false

	# Stepping physics auto-fires T_PRECLIMAX_DOME_LOCK (PA #15 & #16) and syncs FrostedShutters.
	await _step_physics(AUDIO_SETTLE_PHYSICS_FRAMES)

	var ep4: Dictionary = _get_dict(game_root, "debug_ep4_state")
	var stage: int = int(ep4.get("main_den_stage", -1))
	var phase: String = str(ep4.get("phase", ""))
	if stage != EXPECTED_FINAL_DEN_STAGE:
		_fail("Expected main_den_stage == %d after all 4 deposits, got %d" % [
			EXPECTED_FINAL_DEN_STAGE, stage,
		])
		ok = false
	if not bool(ep4.get("stage_4_visible", false)):
		_fail("Expected stage_4_visible == true at main_den_stage == %d" % EXPECTED_FINAL_DEN_STAGE)
		ok = false
	if phase != EXPECTED_PRECLIMAX_PHASE:
		_fail("Expected phase == '%s' after all 4 deposits, got '%s'" % [EXPECTED_PRECLIMAX_PHASE, phase])
		ok = false
	if not bool(ep4.get("dome_frosted_shutters", false)):
		_fail("Expected dome_frosted_shutters == true in PreClimaxReveal")
		ok = false
	var frost: float = float(ep4.get("g_dome_frost", -1.0))
	if absf(frost - DOME_FROST_LOCKED) > FLOAT_EPS:
		_fail("Expected g_dome_frost == %.1f in PreClimaxReveal, got %.4f" % [DOME_FROST_LOCKED, frost])
		ok = false

	# Lines #15 and #16 are PaPriority::PreClimaxOrPostGame (2), preempting ResolutionCrack (1).
	var audio: Dictionary = _get_dict(game_root, "debug_story_audio_state")
	var pa: Dictionary = _get_dict(game_root, "debug_pa_queue_state")
	var audio_pa_id: int = int(audio.get("pa_active_line_id", 0))
	var queue_pa_id: int = int(pa.get("active_line_id", 0))
	var queued_count: int = int(pa.get("queued_count", 0))
	var total_after: int = int(pa.get("total_queued", 0))
	var preclimax_pa_active: bool = (
		audio_pa_id == EXPECTED_PA_REVEAL_LINE_ID
		or queue_pa_id == EXPECTED_PA_REVEAL_LINE_ID
		or audio_pa_id == EXPECTED_PA_LOCK_LINE_ID
		or queue_pa_id == EXPECTED_PA_LOCK_LINE_ID
	)
	if not preclimax_pa_active or total_after <= total_before:
		_fail("Expected PA #%d/#%d active (audio_id=%d queue_id=%d queued=%d total=%d->%d)" % [
			EXPECTED_PA_REVEAL_LINE_ID, EXPECTED_PA_LOCK_LINE_ID,
			audio_pa_id, queue_pa_id, queued_count, total_before, total_after,
		])
		ok = false

	if ok:
		_pass(
			"all_4_deposits_trigger_treehouse_reveal_and_dome_lock",
			"den=%d stage_4=true phase=%s shutters=true frost=%.1f pa=%d queued=%d" % [
				stage, phase, frost, queue_pa_id, queued_count,
			]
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

	var ep4: Dictionary = _get_dict(game_root, "debug_ep4_state")
	var reloaded_stage: int = int(ep4.get("main_den_stage", -1))
	var reloaded_phase: String = str(ep4.get("phase", ""))
	if reloaded_stage != EXPECTED_FINAL_DEN_STAGE:
		_fail("Expected reloaded main_den_stage == %d, got %d" % [
			EXPECTED_FINAL_DEN_STAGE, reloaded_stage,
		])
		ok = false
	if not bool(ep4.get("stage_4_visible", false)):
		_fail("Expected reloaded stage_4_visible == true")
		ok = false
	if not bool(ep4.get("turnstile_jammed", false)):
		_fail("Expected reloaded turnstile_jammed == true")
		ok = false
	if not bool(ep4.get("rail_derailed", false)):
		_fail("Expected reloaded rail_derailed == true")
		ok = false
	if str(ep4.get("rail_schedule_state", "")) != EXPECTED_RAIL_DERAILED:
		_fail("Expected reloaded rail_schedule_state == '%s', got '%s'" % [
			EXPECTED_RAIL_DERAILED, str(ep4.get("rail_schedule_state", "")),
		])
		ok = false
	if not bool(ep4.get("atrium_unlocked", false)):
		_fail("Expected reloaded atrium_unlocked == true")
		ok = false
	if not bool(ep4.get("trophy_taken", false)):
		_fail("Expected reloaded trophy_taken == true")
		ok = false
	if not bool(ep4.get("ep4_completed", false)):
		_fail("Expected reloaded ep4_completed == true")
		ok = false
	if not bool(ep4.get("trophy_collected", false)):
		_fail("Expected reloaded trophy_collected == true")
		ok = false
	if not bool(ep4.get("trophy_deposited", false)):
		_fail("Expected reloaded trophy_deposited == true")
		ok = false
	if not bool(ep4.get("dome_frosted_shutters", false)):
		_fail("Expected reloaded dome_frosted_shutters == true")
		ok = false
	var frost: float = float(ep4.get("g_dome_frost", -1.0))
	if absf(frost - DOME_FROST_LOCKED) > FLOAT_EPS:
		_fail("Expected reloaded g_dome_frost == %.1f, got %.4f" % [DOME_FROST_LOCKED, frost])
		ok = false
	if reloaded_phase != EXPECTED_PRECLIMAX_PHASE:
		_fail("Expected reloaded phase == '%s', got '%s'" % [EXPECTED_PRECLIMAX_PHASE, reloaded_phase])
		ok = false

	if not bool(game_root.call("debug_reset_story_save")):
		_fail("debug_reset_story_save() returned false on cleanup")
		ok = false

	if ok:
		_pass(
			"save_reload_round_trip",
			"loaded=true warnings=0 den=%d rail=%s shutters=true frost=%.1f phase=%s reset=ok" % [
				reloaded_stage, EXPECTED_RAIL_DERAILED, frost, reloaded_phase,
			]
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

	_check_initial_ep4_state(game_root)
	await _check_turnstile_jam_and_pa12(game_root)
	await _check_rail_derail_unlocks_atrium_and_ep4_madness(game_root)
	await _check_trophy_grab_completes_ep4(game_root)
	await _check_free_order_trophy_first_deposit(game_root)
	await _check_all_4_deposits_trigger_treehouse_reveal_and_dome_lock(game_root)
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
		print("PASS: test_story_ep4_and_den_reveal passed %d/%d checks with 0 orphan nodes" % [
			_checks_passed, _checks_passed,
		])
		quit(0)
	else:
		push_error("test_story_ep4_and_den_reveal failed with %d error(s) (%d checks passed)" % [
			_failures.size(), _checks_passed,
		])
		quit(1)
