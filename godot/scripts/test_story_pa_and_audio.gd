## Headless verification suite for Milestone M1 audio bus layout (`Master`, `SFX`, `Music`,
## `PA`), underwater Master LPF integrity, 6-stem music mixer bounds, PA speaker registry,
## live PA line preemption/subtitle updates, and dummy-audio zero-orphan teardown.
extends SceneTree

const MAIN_SCENE := preload("res://scenes/main.tscn")

const STORY_SAVE_PATH: String = "user://story_save.cfg"
const SETTLE_PHYSICS_FRAMES: int = 10
const EXIT_DRAIN_FRAMES: int = 4

const REQUIRED_BUSES: Array[String] = ["Master", "SFX", "Music", "PA"]
const EXPECTED_STEM_COUNT: int = 6
const MIN_FLOAT_EPS: float = 0.0001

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


func _get_audio_state(game_root: Node3D) -> Dictionary:
	var raw: Variant = game_root.call("debug_story_audio_state")
	if raw is Dictionary:
		return raw as Dictionary
	return {}


func _validate_stem_weights(state: Dictionary, label: String) -> Array[float]:
	var result: Array[float] = []
	var raw: Variant = state.get("music_stem_weights", [])
	if not (raw is Array):
		_fail("[%s] Expected music_stem_weights to be Array, got %s" % [label, str(raw)])
		return result
	var arr: Array = raw as Array
	if arr.size() != EXPECTED_STEM_COUNT:
		_fail("[%s] Expected music_stem_weights.size() == %d, got %d" % [
			label, EXPECTED_STEM_COUNT, arr.size(),
		])
		return result
	for idx in range(arr.size()):
		var w: float = float(arr[idx])
		if is_nan(w) or is_inf(w) or w < -MIN_FLOAT_EPS or w > 1.0 + MIN_FLOAT_EPS:
			_fail("[%s] music_stem_weights[%d] out of [0.0, 1.0]: %f" % [label, idx, w])
		result.append(w)
	return result


func _check_buses_and_lpf(game_root: Node3D) -> void:
	var ok: bool = true
	var st: Dictionary = _get_audio_state(game_root)
	if st.is_empty():
		_fail("debug_story_audio_state() returned empty or non-Dictionary")
		return

	var buses_raw: Variant = st.get("bus_names", [])
	var bus_list: Array[String] = []
	if not (buses_raw is Array):
		_fail("Expected bus_names to be Array, got %s" % str(buses_raw))
		ok = false
	else:
		for item in (buses_raw as Array):
			bus_list.append(String(item))
		for required_name in REQUIRED_BUSES:
			if not bus_list.has(required_name):
				_fail("Missing required audio bus '%s' in %s" % [required_name, str(bus_list)])
				ok = false

	var sfx_idx: int = int(st.get("sfx_bus_idx", -1))
	var music_idx: int = int(st.get("music_bus_idx", -1))
	var pa_idx: int = int(st.get("pa_bus_idx", -1))
	if sfx_idx < 0:
		_fail("Expected sfx_bus_idx >= 0, got %d" % sfx_idx)
		ok = false
	if music_idx < 0:
		_fail("Expected music_bus_idx >= 0, got %d" % music_idx)
		ok = false
	if pa_idx < 0:
		_fail("Expected pa_bus_idx >= 0, got %d" % pa_idx)
		ok = false

	var lpf_valid: bool = bool(st.get("underwater_lpf_valid", false))
	if not lpf_valid:
		_fail("Expected underwater_lpf_valid == true")
		ok = false

	var speaker_count: int = int(st.get("pa_speaker_count", 0))
	if speaker_count <= 0:
		_fail("Expected pa_speaker_count > 0, got %d" % speaker_count)
		ok = false

	var weights: Array[float] = _validate_stem_weights(st, "initial")
	if weights.size() != EXPECTED_STEM_COUNT:
		ok = false

	if ok:
		_pass(
			"buses_and_lpf",
			"buses=%s idx=(sfx:%d,music:%d,pa:%d) lpf=true speakers=%d stems=%d" % [
				str(bus_list), sfx_idx, music_idx, pa_idx, speaker_count, weights.size(),
			]
		)


func _check_pa_triggers_and_preemption(game_root: Node3D) -> void:
	var ok: bool = true
	if not bool(game_root.call("debug_reset_story_save")):
		_fail("debug_reset_story_save() returned false before PA test")
		return
	await _step_physics(SETTLE_PHYSICS_FRAMES)

	var before_st: Dictionary = _get_audio_state(game_root)
	var before_line: int = int(before_st.get("pa_active_line_id", -1))
	if before_line != 0:
		_fail("Expected idle pa_active_line_id == 0 in headless run, got %d" % before_line)
		ok = false

	if not bool(game_root.call("debug_emit_story_trigger", "T_ONB_ENTER")):
		_fail("debug_emit_story_trigger('T_ONB_ENTER') returned false")
		ok = false
	await _step_physics(SETTLE_PHYSICS_FRAMES)

	var onb_st: Dictionary = _get_audio_state(game_root)
	var onb_line: int = int(onb_st.get("pa_active_line_id", 0))
	var onb_sub: String = String(onb_st.get("pa_subtitle", ""))
	if onb_line != 1:
		_fail("After T_ONB_ENTER expected pa_active_line_id == 1, got %d" % onb_line)
		ok = false
	if onb_sub.is_empty():
		_fail("After T_ONB_ENTER expected non-empty pa_subtitle")
		ok = false
	var _onb_weights: Array[float] = _validate_stem_weights(onb_st, "pa_onboarding")

	# T_EP1_DOG_REUNION enqueues Line 5 (ResolutionCrack priority > Ambient Line 1).
	if not bool(game_root.call("debug_emit_story_trigger", "T_EP1_DOG_REUNION")):
		_fail("debug_emit_story_trigger('T_EP1_DOG_REUNION') returned false")
		ok = false
	await _step_physics(SETTLE_PHYSICS_FRAMES)

	var dog_st: Dictionary = _get_audio_state(game_root)
	var dog_line: int = int(dog_st.get("pa_active_line_id", 0))
	var dog_sub: String = String(dog_st.get("pa_subtitle", ""))
	if dog_line != 5:
		_fail("After T_EP1_DOG_REUNION expected pa_active_line_id == 5, got %d" % dog_line)
		ok = false
	if dog_sub.is_empty():
		_fail("After T_EP1_DOG_REUNION expected non-empty pa_subtitle")
		ok = false
	if dog_sub == onb_sub:
		_fail("Expected pa_subtitle to change after T_EP1_DOG_REUNION preemption")
		ok = false
	var _dog_weights: Array[float] = _validate_stem_weights(dog_st, "pa_dog_reunion")

	if ok:
		_pass(
			"pa_triggers_and_preemption",
			"line=%d->%d->%d subtitle_len=(%d,%d)" % [
				before_line, onb_line, dog_line, onb_sub.length(), dog_sub.length(),
			]
		)


func _check_postgame_music_weights(game_root: Node3D) -> void:
	var ok: bool = true
	if not bool(game_root.call("debug_set_story_stage", "postgame")):
		_fail("debug_set_story_stage('postgame') returned false")
		return
	await _step_physics(SETTLE_PHYSICS_FRAMES)

	var post_st: Dictionary = _get_audio_state(game_root)
	var weights: Array[float] = _validate_stem_weights(post_st, "postgame")
	if weights.size() != EXPECTED_STEM_COUNT:
		ok = false
	else:
		var energy: float = 0.0
		for w in weights:
			energy += w
		if energy <= MIN_FLOAT_EPS:
			_fail("Expected positive total music stem weight in postgame, got %f" % energy)
			ok = false

	if ok:
		_pass("postgame_music_weights", "weights=%s" % str(weights))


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

	_check_buses_and_lpf(game_root)
	await _check_pa_triggers_and_preemption(game_root)
	await _check_postgame_music_weights(game_root)

	game_root.call("debug_reset_story_save")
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
		print("PASS: test_story_pa_and_audio passed %d/%d checks with 0 orphan nodes" % [
			_checks_passed, _checks_passed,
		])
		quit(0)
	else:
		push_error("test_story_pa_and_audio failed with %d error(s) (%d checks passed)" % [
			_failures.size(), _checks_passed,
		])
		quit(1)
