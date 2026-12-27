## Headless verification suite for Milestone M0 story state, config, PA queue, trigger
## idempotency/free-order progression, `user://story_save.cfg` persistence round-trip, reset,
## and clean teardown with zero orphan nodes.
extends SceneTree

const MAIN_SCENE := preload("res://scenes/main.tscn")

const STORY_SAVE_PATH: String = "user://story_save.cfg"
const SETTLE_PHYSICS_FRAMES: int = 8
const EXIT_DRAIN_FRAMES: int = 4

const EXPECTED_RELATIONSHIP: String = "OptionB"
const EXPECTED_FACTION: String = "TidyCorp"
const EXPECTED_CLUE_MARK: String = "ChippedGoldStar"
const EXPECTED_PA_LINE_COUNT: int = 20
const EXPECTED_BIOME_MOOD_COUNT: int = 4
const VALID_BIOME_MOODS: Array[String] = ["Order", "Madness", "Celebration"]

const STAGE_TRANSITIONS: Array[Array] = [
	["onboarding", "Onboarding"],
	["ep1", "EpisodePlay"],
	["ep2", "EpisodePlay"],
	["ep3", "EpisodePlay"],
	["ep4", "EpisodePlay"],
	["preclimax", "PreClimaxReveal"],
	["climax1", "ClimaxBeat1"],
	["climax6", "ClimaxBeat6"],
	["climax8", "ClimaxBeat8"],
	["postgame", "PostGameSandbox"],
]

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


func _get_story_state(game_root: Node3D) -> Dictionary:
	var raw: Variant = game_root.call("debug_story_state")
	if raw is Dictionary:
		return raw as Dictionary
	return {}


func _get_pa_state(game_root: Node3D) -> Dictionary:
	var raw: Variant = game_root.call("debug_pa_queue_state")
	if raw is Dictionary:
		return raw as Dictionary
	return {}


func _check_initial_config_and_state(game_root: Node3D) -> void:
	var ok: bool = true
	var st: Dictionary = _get_story_state(game_root)
	if st.is_empty():
		_fail("debug_story_state() returned empty or non-Dictionary")
		return

	var relationship: String = String(st.get("relationship", ""))
	var faction: String = String(st.get("faction", ""))
	var clue_mark: String = String(st.get("clue_mark", ""))
	if relationship != EXPECTED_RELATIONSHIP:
		_fail("Expected relationship == '%s', got '%s'" % [EXPECTED_RELATIONSHIP, relationship])
		ok = false
	if faction != EXPECTED_FACTION:
		_fail("Expected faction == '%s', got '%s'" % [EXPECTED_FACTION, faction])
		ok = false
	if clue_mark != EXPECTED_CLUE_MARK:
		_fail("Expected clue_mark == '%s', got '%s'" % [EXPECTED_CLUE_MARK, clue_mark])
		ok = false

	var moods_raw: Variant = st.get("biome_moods", [])
	if not (moods_raw is Array):
		_fail("Expected biome_moods to be Array, got %s" % str(moods_raw))
		ok = false
	else:
		var moods: Array = moods_raw as Array
		if moods.size() != EXPECTED_BIOME_MOOD_COUNT:
			_fail("Expected biome_moods.size() == %d, got %d" % [
				EXPECTED_BIOME_MOOD_COUNT, moods.size(),
			])
			ok = false
		for idx in range(moods.size()):
			var mood: String = String(moods[idx])
			if not VALID_BIOME_MOODS.has(mood):
				_fail("Invalid biome_moods[%d] == '%s'" % [idx, mood])
				ok = false

	if String(st.get("phase", "")) != "Onboarding":
		_fail("Expected initial phase == 'Onboarding', got '%s'" % String(st.get("phase", "")))
		ok = false
	if int(st.get("hoard_den_stage", -1)) != 0:
		_fail("Expected initial hoard_den_stage == 0, got %d" % int(st.get("hoard_den_stage", -1)))
		ok = false

	if ok:
		_pass(
			"initial_config_and_state",
			"phase=%s rel=%s faction=%s clue=%s moods=%s" % [
				String(st.get("phase", "")), relationship, faction, clue_mark, str(moods_raw),
			]
		)


func _check_pa_line_catalog(game_root: Node3D) -> void:
	var ok: bool = true
	var pa: Dictionary = _get_pa_state(game_root)
	if pa.is_empty():
		_fail("debug_pa_queue_state() returned empty or non-Dictionary")
		return

	var line_count: int = int(pa.get("line_count", -1))
	if line_count != EXPECTED_PA_LINE_COUNT:
		_fail("Expected PA line_count == %d, got %d" % [EXPECTED_PA_LINE_COUNT, line_count])
		ok = false

	if ok:
		_pass("pa_line_catalog", "line_count=%d" % line_count)


func _check_stage_transitions(game_root: Node3D) -> void:
	var ok: bool = true
	for entry in STAGE_TRANSITIONS:
		var stage_id: String = String(entry[0])
		var expected_phase: String = String(entry[1])
		var applied: bool = bool(game_root.call("debug_set_story_stage", stage_id))
		if not applied:
			_fail("debug_set_story_stage('%s') returned false" % stage_id)
			ok = false
			continue
		var st: Dictionary = _get_story_state(game_root)
		var actual_phase: String = String(st.get("phase", ""))
		if actual_phase != expected_phase:
			_fail("Stage '%s' expected phase '%s', got '%s'" % [
				stage_id, expected_phase, actual_phase,
			])
			ok = false
		if stage_id == "postgame":
			if not bool(st.get("dome_console_shattered", false)):
				_fail("Stage 'postgame' expected dome_console_shattered == true")
				ok = false
			var moods: Array = st.get("biome_moods", []) as Array
			for idx in range(moods.size()):
				if String(moods[idx]) != "Celebration":
					_fail("Stage 'postgame' expected biome_moods[%d] == 'Celebration', got '%s'" % [
						idx, String(moods[idx]),
					])
					ok = false

	var invalid_applied: bool = bool(game_root.call("debug_set_story_stage", "not_a_real_stage"))
	if invalid_applied:
		_fail("debug_set_story_stage('not_a_real_stage') unexpectedly returned true")
		ok = false

	if ok:
		_pass("stage_transitions", "verified %d stage jumps + invalid rejection" % STAGE_TRANSITIONS.size())


func _check_triggers_free_order_dedup_and_pa(game_root: Node3D) -> void:
	var ok: bool = true
	if not bool(game_root.call("debug_reset_story_save")):
		_fail("debug_reset_story_save() returned false before trigger test")
		return

	var pa_before: Dictionary = _get_pa_state(game_root)
	var total_pa_before: int = int(pa_before.get("total_queued", 0))

	# Onboarding trigger queues PA lines #1 and #2 and deduplicates on repeat emit.
	if not bool(game_root.call("debug_emit_story_trigger", "T_ONB_ENTER")):
		_fail("First emit of T_ONB_ENTER returned false")
		ok = false
	if bool(game_root.call("debug_emit_story_trigger", "T_ONB_ENTER")):
		_fail("Duplicate emit of T_ONB_ENTER unexpectedly returned true")
		ok = false

	var pa_after: Dictionary = _get_pa_state(game_root)
	var total_pa_after: int = int(pa_after.get("total_queued", 0))
	if total_pa_after <= total_pa_before:
		_fail("Expected T_ONB_ENTER to enqueue PA lines (before=%d after=%d)" % [
			total_pa_before, total_pa_after,
		])
		ok = false

	# Free-order deposit sequence: Ep3 -> Ep1 -> Ep2 -> PreClimax 4/4.
	var deposit_sequence: Array[Array] = [
		["T_EP3_DEN_3_4", 1],
		["T_EP1_DEN_1_4", 2],
		["T_EP2_DEN_2_4", 3],
		["T_PRECLIMAX_DEN_4_4", 4],
	]
	for entry in deposit_sequence:
		var trig_id: String = String(entry[0])
		var expected_den_stage: int = int(entry[1])
		if not bool(game_root.call("debug_emit_story_trigger", trig_id)):
			_fail("First emit of '%s' returned false" % trig_id)
			ok = false
			continue
		if bool(game_root.call("debug_emit_story_trigger", trig_id)):
			_fail("Duplicate emit of '%s' unexpectedly returned true" % trig_id)
			ok = false
		var st_step: Dictionary = _get_story_state(game_root)
		var actual_den_stage: int = int(st_step.get("hoard_den_stage", -1))
		if actual_den_stage != expected_den_stage:
			_fail("After '%s' expected hoard_den_stage == %d, got %d" % [
				trig_id, expected_den_stage, actual_den_stage,
			])
			ok = false

	var st_final: Dictionary = _get_story_state(game_root)
	if String(st_final.get("phase", "")) != "PreClimaxReveal":
		_fail("Expected 4/4 deposit to enter 'PreClimaxReveal', got '%s'" % String(st_final.get("phase", "")))
		ok = false

	if bool(game_root.call("debug_emit_story_trigger", "T_DOES_NOT_EXIST")):
		_fail("Unknown trigger 'T_DOES_NOT_EXIST' unexpectedly returned true")
		ok = false

	if ok:
		_pass(
			"triggers_free_order_dedup_pa",
			"den=0->1->2->3->4 phase=%s pa_queued=%d->%d dedup=ok" % [
				String(st_final.get("phase", "")), total_pa_before, total_pa_after,
			]
		)


func _check_save_reload_roundtrip(game_root: Node3D) -> void:
	var ok: bool = true
	if not FileAccess.file_exists(STORY_SAVE_PATH):
		_fail("Expected %s to exist after trigger progression" % STORY_SAVE_PATH)
		ok = false

	var before: Dictionary = _get_story_state(game_root)
	var before_phase: String = String(before.get("phase", ""))
	var before_den_stage: int = int(before.get("hoard_den_stage", -1))

	var reload_raw: Variant = game_root.call("debug_reload_story_save")
	if not (reload_raw is Dictionary):
		_fail("debug_reload_story_save() did not return Dictionary")
		return
	var reload_res: Dictionary = reload_raw as Dictionary
	if not bool(reload_res.get("loaded", false)):
		_fail("debug_reload_story_save() returned loaded == false: %s" % str(reload_res))
		ok = false
	var warnings_raw: Variant = reload_res.get("warnings", [])
	if not (warnings_raw is Array) or not (warnings_raw as Array).is_empty():
		_fail("debug_reload_story_save() returned unexpected warnings: %s" % str(warnings_raw))
		ok = false
	if String(reload_res.get("phase", "")) != before_phase:
		_fail("Reload phase mismatch: expected '%s', got '%s'" % [
			before_phase, String(reload_res.get("phase", "")),
		])
		ok = false
	if int(reload_res.get("hoard_den_stage", -1)) != before_den_stage:
		_fail("Reload hoard_den_stage mismatch: expected %d, got %d" % [
			before_den_stage, int(reload_res.get("hoard_den_stage", -1)),
		])
		ok = false

	if ok:
		_pass(
			"save_reload_roundtrip",
			"loaded=true warnings=0 phase=%s den=%d" % [before_phase, before_den_stage]
		)


func _check_reset_clears_save(game_root: Node3D) -> void:
	var ok: bool = true
	if not bool(game_root.call("debug_reset_story_save")):
		_fail("debug_reset_story_save() returned false")
		ok = false

	var st: Dictionary = _get_story_state(game_root)
	if String(st.get("phase", "")) != "Onboarding":
		_fail("After reset expected phase == 'Onboarding', got '%s'" % String(st.get("phase", "")))
		ok = false
	if int(st.get("hoard_den_stage", -1)) != 0:
		_fail("After reset expected hoard_den_stage == 0, got %d" % int(st.get("hoard_den_stage", -1)))
		ok = false
	if FileAccess.file_exists(STORY_SAVE_PATH):
		_fail("Expected %s to be deleted after debug_reset_story_save()" % STORY_SAVE_PATH)
		ok = false

	if ok:
		_pass("reset_clears_save", "phase=Onboarding den=0 save_exists=false")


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

	_check_initial_config_and_state(game_root)
	_check_pa_line_catalog(game_root)
	_check_stage_transitions(game_root)
	_check_triggers_free_order_dedup_and_pa(game_root)
	_check_save_reload_roundtrip(game_root)
	_check_reset_clears_save(game_root)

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
		print("PASS: test_story_state_and_save passed %d/%d checks with 0 orphan nodes" % [
			_checks_passed, _checks_passed,
		])
		quit(0)
	else:
		push_error("test_story_state_and_save failed with %d error(s) (%d checks passed)" % [
			_failures.size(), _checks_passed,
		])
		quit(1)
