## Headless verification suite for Milestone M1 StoryWorldOverlay mounting, ChaosProps
## exclusion, 33 landmark group toggling, biome mood transitions, shader global targets
## (`g_biome_madness`, `g_dome_frost`, `g_story_celebration`), and clean zero-orphan teardown.
extends SceneTree

const MAIN_SCENE := preload("res://scenes/main.tscn")

const STORY_SAVE_PATH: String = "user://story_save.cfg"
const SETTLE_PHYSICS_FRAMES: int = 10
const EXIT_DRAIN_FRAMES: int = 4

const EXPECTED_LANDMARK_GROUPS: int = 33
const EXPECTED_BIOME_COUNT: int = 4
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


func _get_overlay_state(game_root: Node3D) -> Dictionary:
	var raw: Variant = game_root.call("debug_story_overlay_state")
	if raw is Dictionary:
		return raw as Dictionary
	return {}


func _validate_biome_madness_array(state: Dictionary, label: String) -> Array[float]:
	var result: Array[float] = []
	var raw: Variant = state.get("g_biome_madness", [])
	if not (raw is Array):
		_fail("[%s] Expected g_biome_madness to be Array, got %s" % [label, str(raw)])
		return result
	var arr: Array = raw as Array
	if arr.size() != EXPECTED_BIOME_COUNT:
		_fail("[%s] Expected g_biome_madness.size() == %d, got %d" % [
			label, EXPECTED_BIOME_COUNT, arr.size(),
		])
		return result
	for idx in range(arr.size()):
		var v: float = float(arr[idx])
		if is_nan(v) or is_inf(v) or v < -MIN_FLOAT_EPS or v > 1.0 + MIN_FLOAT_EPS:
			_fail("[%s] g_biome_madness[%d] out of [0.0, 1.0]: %f" % [label, idx, v])
		result.append(v)
	return result


func _validate_unit_float(state: Dictionary, key: String, label: String) -> float:
	var v: float = float(state.get(key, -1.0))
	if is_nan(v) or is_inf(v) or v < -MIN_FLOAT_EPS or v > 1.0 + MIN_FLOAT_EPS:
		_fail("[%s] %s out of [0.0, 1.0]: %f" % [label, key, v])
	return v


func _check_overlay_scene_hierarchy(game_root: Node3D) -> void:
	var ok: bool = true
	var island_world: Node = game_root.get_node_or_null("IslandWorld")
	if island_world == null:
		_fail("Expected IslandWorld node under main scene root")
		return

	var overlay: Node = island_world.get_node_or_null("StoryWorldOverlay")
	if overlay == null:
		_fail("Expected IslandWorld/StoryWorldOverlay sibling node")
		return

	var chaos_props: Node = island_world.get_node_or_null("ChaosProps")
	if chaos_props != null:
		if chaos_props.is_ancestor_of(overlay):
			_fail("StoryWorldOverlay must NOT be parented under IslandWorld/ChaosProps")
			ok = false
		if chaos_props.get_node_or_null("StoryWorldOverlay") != null:
			_fail("Found StoryWorldOverlay inside IslandWorld/ChaosProps")
			ok = false

	var lm_count: int = 0
	for child in overlay.get_children():
		if not String(child.name).begins_with("LM_"):
			continue
		lm_count += 1
		if child.get_node_or_null("OrderGroup") == null:
			_fail("Landmark overlay '%s' missing OrderGroup child" % String(child.name))
			ok = false
		if child.get_node_or_null("MadnessGroup") == null:
			_fail("Landmark overlay '%s' missing MadnessGroup child" % String(child.name))
			ok = false

	if lm_count != EXPECTED_LANDMARK_GROUPS:
		_fail("Expected %d LM_* groups under StoryWorldOverlay, got %d" % [
			EXPECTED_LANDMARK_GROUPS, lm_count,
		])
		ok = false

	if ok:
		_pass(
			"overlay_scene_hierarchy",
			"path=IslandWorld/StoryWorldOverlay chaos_props_excluded=true lm_groups=%d" % lm_count
		)


func _check_initial_overlay_state(game_root: Node3D) -> void:
	var ok: bool = true
	var st: Dictionary = _get_overlay_state(game_root)
	if st.is_empty():
		_fail("debug_story_overlay_state() returned empty or non-Dictionary")
		return

	if not bool(st.get("mounted", false)):
		_fail("Expected mounted == true in initial overlay state")
		ok = false
	var lm_groups: int = int(st.get("landmark_groups", -1))
	if lm_groups != EXPECTED_LANDMARK_GROUPS:
		_fail("Expected landmark_groups == %d, got %d" % [EXPECTED_LANDMARK_GROUPS, lm_groups])
		ok = false

	var madness: Array[float] = _validate_biome_madness_array(st, "initial")
	var dome_frost: float = _validate_unit_float(st, "g_dome_frost", "initial")
	var celebration: float = _validate_unit_float(st, "g_story_celebration", "initial")
	var order_cnt: int = int(st.get("order_active_count", -1))
	var mad_cnt: int = int(st.get("madness_active_count", -1))

	if order_cnt != EXPECTED_LANDMARK_GROUPS:
		_fail("Expected initial order_active_count == %d, got %d" % [
			EXPECTED_LANDMARK_GROUPS, order_cnt,
		])
		ok = false
	if mad_cnt != 0:
		_fail("Expected initial madness_active_count == 0, got %d" % mad_cnt)
		ok = false
	for idx in range(madness.size()):
		if madness[idx] > MIN_FLOAT_EPS:
			_fail("Expected initial g_biome_madness[%d] == 0.0, got %f" % [idx, madness[idx]])
			ok = false
	if dome_frost > MIN_FLOAT_EPS:
		_fail("Expected initial g_dome_frost == 0.0, got %f" % dome_frost)
		ok = false
	if celebration > MIN_FLOAT_EPS:
		_fail("Expected initial g_story_celebration == 0.0, got %f" % celebration)
		ok = false

	if ok:
		_pass(
			"initial_overlay_state",
			"mounted=true lm=%d order=%d mad=%d frost=%.2f cel=%.2f" % [
				lm_groups, order_cnt, mad_cnt, dome_frost, celebration,
			]
		)


func _check_ep1_and_trigger_biome_shift(game_root: Node3D) -> void:
	var ok: bool = true
	if not bool(game_root.call("debug_set_story_stage", "ep1")):
		_fail("debug_set_story_stage('ep1') returned false")
		return
	await _step_physics(SETTLE_PHYSICS_FRAMES)

	var ep1_st: Dictionary = _get_overlay_state(game_root)
	var ep1_order: int = int(ep1_st.get("order_active_count", -1))
	var ep1_mad: int = int(ep1_st.get("madness_active_count", -1))
	if ep1_order != EXPECTED_LANDMARK_GROUPS or ep1_mad != 0:
		_fail("Stage 'ep1' expected order=%d mad=0, got order=%d mad=%d" % [
			EXPECTED_LANDMARK_GROUPS, ep1_order, ep1_mad,
		])
		ok = false

	if not bool(game_root.call("debug_emit_story_trigger", "T_EP1_DOG_REUNION")):
		_fail("debug_emit_story_trigger('T_EP1_DOG_REUNION') returned false")
		ok = false
	await _step_physics(SETTLE_PHYSICS_FRAMES)

	var after_st: Dictionary = _get_overlay_state(game_root)
	var after_order: int = int(after_st.get("order_active_count", -1))
	var after_mad: int = int(after_st.get("madness_active_count", -1))
	var after_madness: Array[float] = _validate_biome_madness_array(after_st, "ep1_madness")
	var after_cel: float = _validate_unit_float(after_st, "g_story_celebration", "ep1_madness")

	if after_mad <= 0:
		_fail("After T_EP1_DOG_REUNION expected madness_active_count > 0, got %d" % after_mad)
		ok = false
	if after_order >= ep1_order:
		_fail("After T_EP1_DOG_REUNION expected order_active_count < %d, got %d" % [
			ep1_order, after_order,
		])
		ok = false
	if after_order + after_mad != EXPECTED_LANDMARK_GROUPS:
		_fail("Expected order+mad == %d, got %d+%d" % [
			EXPECTED_LANDMARK_GROUPS, after_order, after_mad,
		])
		ok = false
	if after_madness.size() == EXPECTED_BIOME_COUNT and after_madness[0] <= MIN_FLOAT_EPS:
		_fail("Expected g_biome_madness[0] > 0.0 after Ep1 shift, got %f" % after_madness[0])
		ok = false
	if after_cel > MIN_FLOAT_EPS:
		_fail("Expected g_story_celebration == 0.0 in Ep1, got %f" % after_cel)
		ok = false

	if ok:
		_pass(
			"ep1_and_trigger_biome_shift",
			"ep1 order=%d->%d mad=%d->%d g_biome_madness=%s" % [
				ep1_order, after_order, ep1_mad, after_mad, str(after_madness),
			]
		)


func _check_preclimax_and_postgame_globals(game_root: Node3D) -> void:
	var ok: bool = true
	if not bool(game_root.call("debug_set_story_stage", "preclimax")):
		_fail("debug_set_story_stage('preclimax') returned false")
		return
	await _step_physics(SETTLE_PHYSICS_FRAMES)

	var pre_st: Dictionary = _get_overlay_state(game_root)
	var pre_order: int = int(pre_st.get("order_active_count", -1))
	var pre_mad: int = int(pre_st.get("madness_active_count", -1))
	var pre_madness: Array[float] = _validate_biome_madness_array(pre_st, "preclimax")
	var pre_frost: float = _validate_unit_float(pre_st, "g_dome_frost", "preclimax")

	if pre_order != 0 or pre_mad != EXPECTED_LANDMARK_GROUPS:
		_fail("Stage 'preclimax' expected order=0 mad=%d, got order=%d mad=%d" % [
			EXPECTED_LANDMARK_GROUPS, pre_order, pre_mad,
		])
		ok = false
	for idx in range(pre_madness.size()):
		if pre_madness[idx] <= MIN_FLOAT_EPS:
			_fail("Stage 'preclimax' expected g_biome_madness[%d] > 0.0, got %f" % [
				idx, pre_madness[idx],
			])
			ok = false
	if pre_frost <= MIN_FLOAT_EPS:
		_fail("Stage 'preclimax' expected g_dome_frost > 0.0, got %f" % pre_frost)
		ok = false

	if not bool(game_root.call("debug_set_story_stage", "postgame")):
		_fail("debug_set_story_stage('postgame') returned false")
		return
	await _step_physics(SETTLE_PHYSICS_FRAMES)

	var post_st: Dictionary = _get_overlay_state(game_root)
	var post_order: int = int(post_st.get("order_active_count", -1))
	var post_mad: int = int(post_st.get("madness_active_count", -1))
	var post_madness: Array[float] = _validate_biome_madness_array(post_st, "postgame")
	var post_frost: float = _validate_unit_float(post_st, "g_dome_frost", "postgame")
	var post_cel: float = _validate_unit_float(post_st, "g_story_celebration", "postgame")

	if post_order != 0 or post_mad != EXPECTED_LANDMARK_GROUPS:
		_fail("Stage 'postgame' expected order=0 mad=%d, got order=%d mad=%d" % [
			EXPECTED_LANDMARK_GROUPS, post_order, post_mad,
		])
		ok = false
	for idx in range(post_madness.size()):
		if post_madness[idx] <= MIN_FLOAT_EPS:
			_fail("Stage 'postgame' expected g_biome_madness[%d] > 0.0, got %f" % [
				idx, post_madness[idx],
			])
			ok = false
	if post_frost > MIN_FLOAT_EPS:
		_fail("Stage 'postgame' expected g_dome_frost == 0.0, got %f" % post_frost)
		ok = false
	if post_cel <= MIN_FLOAT_EPS:
		_fail("Stage 'postgame' expected g_story_celebration > 0.0, got %f" % post_cel)
		ok = false

	if ok:
		_pass(
			"preclimax_and_postgame_globals",
			"pre_frost=%.2f post_frost=%.2f post_cel=%.2f post_order=%d post_mad=%d" % [
				pre_frost, post_frost, post_cel, post_order, post_mad,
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

	_check_overlay_scene_hierarchy(game_root)
	_check_initial_overlay_state(game_root)
	await _check_ep1_and_trigger_biome_shift(game_root)
	await _check_preclimax_and_postgame_globals(game_root)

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
		print("PASS: test_story_triggers_and_biomes passed %d/%d checks with 0 orphan nodes" % [
			_checks_passed, _checks_passed,
		])
		quit(0)
	else:
		push_error("test_story_triggers_and_biomes failed with %d error(s) (%d checks passed)" % [
			_failures.size(), _checks_passed,
		])
		quit(1)
