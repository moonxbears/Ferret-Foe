## Headless verification suite for Milestone M2 cinematography director beats,
## story time-scale/HUD invariants, ferret nose socket & expressive story animations,
## stray dog mount, cleaning bot pool initialization, and zero-orphan teardown.
extends SceneTree

const MAIN_SCENE := preload("res://scenes/main.tscn")

const STORY_SAVE_PATH: String = "user://story_save.cfg"
const SETTLE_PHYSICS_FRAMES: int = 8
const EXIT_DRAIN_FRAMES: int = 4

const EXPECTED_FOV_MIN_CEIL_DEG: float = 50.0
const EXPECTED_CLEANING_BOT_POOL_CAP: int = 10
const EXPECTED_STORY_ANIM_ID: String = "SniffSneeze"
const FLOAT_EPS: float = 0.001

const BYPASS_BEAT_IDS: Array[String] = [
	"BiomeBloomPostcard",
	"DenDepositFraming",
	"DenTreehouseReveal",
	"ClimaxBulletTimeOrbit",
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


func _get_cine_state(game_root: Node3D) -> Dictionary:
	var raw: Variant = game_root.call("debug_cinematography_state")
	if raw is Dictionary:
		return raw as Dictionary
	return {}


func _get_actors_state(game_root: Node3D) -> Dictionary:
	var raw: Variant = game_root.call("debug_story_actors_state")
	if raw is Dictionary:
		return raw as Dictionary
	return {}


func _check_initial_cinematography_state(game_root: Node3D) -> void:
	var ok: bool = true
	var st: Dictionary = _get_cine_state(game_root)
	if st.is_empty():
		_fail("debug_cinematography_state() returned empty or non-Dictionary")
		return

	var required_keys: Array[String] = [
		"mode",
		"story_time_scale",
		"hud_suppressed",
		"fov_deg",
		"fov_min_deg",
		"completed_beats",
	]
	for key in required_keys:
		if not st.has(key):
			_fail("debug_cinematography_state() missing key '%s'" % key)
			ok = false

	var mode: String = String(st.get("mode", ""))
	var time_scale: float = float(st.get("story_time_scale", -1.0))
	var hud_suppressed: bool = bool(st.get("hud_suppressed", true))
	var fov_deg: float = float(st.get("fov_deg", 0.0))
	var fov_min_deg: float = float(st.get("fov_min_deg", 999.0))
	var completed_beats: int = int(st.get("completed_beats", -1))

	if mode.is_empty():
		_fail("Expected non-empty initial mode")
		ok = false
	if absf(time_scale - 1.0) > FLOAT_EPS:
		_fail("Expected initial story_time_scale == 1.0, got %.4f" % time_scale)
		ok = false
	if hud_suppressed:
		_fail("Expected initial hud_suppressed == false")
		ok = false
	if fov_min_deg > EXPECTED_FOV_MIN_CEIL_DEG + FLOAT_EPS:
		_fail("Expected fov_min_deg <= %.1f, got %.2f" % [EXPECTED_FOV_MIN_CEIL_DEG, fov_min_deg])
		ok = false
	if fov_deg < fov_min_deg - FLOAT_EPS or not is_finite(fov_deg):
		_fail("Expected finite fov_deg >= fov_min_deg (fov=%.2f min=%.2f)" % [fov_deg, fov_min_deg])
		ok = false
	if completed_beats < 0:
		_fail("Expected completed_beats >= 0, got %d" % completed_beats)
		ok = false

	if ok:
		_pass(
			"initial_cinematography_state",
			"mode=%s scale=%.2f hud_suppressed=%s fov=%.1f min=%.1f completed=%d" % [
				mode, time_scale, str(hud_suppressed), fov_deg, fov_min_deg, completed_beats,
			]
		)


func _check_bypass_camera_beats(game_root: Node3D) -> void:
	var ok: bool = true
	var before: Dictionary = _get_cine_state(game_root)
	var expected_completed: int = int(before.get("completed_beats", 0))

	for beat_id in BYPASS_BEAT_IDS:
		var accepted: bool = bool(game_root.call("debug_request_camera_beat", beat_id, true))
		if not accepted:
			_fail("debug_request_camera_beat('%s', true) returned false" % beat_id)
			ok = false
			continue
		expected_completed += 1
		var after: Dictionary = _get_cine_state(game_root)
		var actual_completed: int = int(after.get("completed_beats", -1))
		var time_scale: float = float(after.get("story_time_scale", -1.0))
		var hud_suppressed: bool = bool(after.get("hud_suppressed", true))

		if actual_completed != expected_completed:
			_fail("Beat '%s' bypass expected completed_beats == %d, got %d" % [
				beat_id, expected_completed, actual_completed,
			])
			ok = false
		if absf(time_scale - 1.0) > FLOAT_EPS:
			_fail("Beat '%s' bypass expected story_time_scale == 1.0, got %.4f" % [
				beat_id, time_scale,
			])
			ok = false
		if hud_suppressed:
			_fail("Beat '%s' bypass expected hud_suppressed == false" % beat_id)
			ok = false

	var invalid_accepted: bool = bool(game_root.call("debug_request_camera_beat", "NotARealBeat", true))
	if invalid_accepted:
		_fail("debug_request_camera_beat('NotARealBeat', true) unexpectedly returned true")
		ok = false

	if ok:
		_pass(
			"bypass_camera_beats",
			"verified %d bypass beats in 0 frames + invalid rejection (completed=%d)" % [
				BYPASS_BEAT_IDS.size(), expected_completed,
			]
		)


func _check_story_actors_state(game_root: Node3D) -> void:
	var ok: bool = true
	var st: Dictionary = _get_actors_state(game_root)
	if st.is_empty():
		_fail("debug_story_actors_state() returned empty or non-Dictionary")
		return

	var has_nose: bool = bool(st.get("ferret_has_nose_socket", false))
	var dog_mounted: bool = bool(st.get("dog_mounted", false))
	var bot_cap: int = int(st.get("cleaning_bot_pool_cap", -1))
	var bot_active: int = int(st.get("cleaning_bot_active", -1))

	if not has_nose:
		_fail("Expected ferret_has_nose_socket == true")
		ok = false
	if not dog_mounted:
		_fail("Expected dog_mounted == true")
		ok = false
	if bot_cap != EXPECTED_CLEANING_BOT_POOL_CAP:
		_fail("Expected cleaning_bot_pool_cap == %d, got %d" % [
			EXPECTED_CLEANING_BOT_POOL_CAP, bot_cap,
		])
		ok = false
	if bot_active != 0:
		_fail("Expected cleaning_bot_active == 0 at startup, got %d" % bot_active)
		ok = false

	if ok:
		_pass(
			"story_actors_state",
			"nose=%s dog_mounted=%s dog_state=%s bots=%d/%d" % [
				str(has_nose),
				str(dog_mounted),
				String(st.get("dog_state", "")),
				bot_active,
				bot_cap,
			]
		)


func _check_ferret_story_anim(game_root: Node3D) -> void:
	var ok: bool = true
	var triggered: bool = bool(game_root.call("debug_trigger_ferret_story_anim", EXPECTED_STORY_ANIM_ID))
	if not triggered:
		_fail("debug_trigger_ferret_story_anim('%s') returned false" % EXPECTED_STORY_ANIM_ID)
		ok = false
	else:
		var st: Dictionary = _get_actors_state(game_root)
		var active_anim: String = String(st.get("ferret_story_anim", ""))
		if active_anim != EXPECTED_STORY_ANIM_ID:
			_fail("Expected ferret_story_anim == '%s', got '%s'" % [
				EXPECTED_STORY_ANIM_ID, active_anim,
			])
			ok = false

	var invalid_triggered: bool = bool(game_root.call("debug_trigger_ferret_story_anim", "NotARealAnim"))
	if invalid_triggered:
		_fail("debug_trigger_ferret_story_anim('NotARealAnim') unexpectedly returned true")
		ok = false

	if ok:
		_pass("ferret_story_anim", "triggered=%s invalid_rejected=true" % EXPECTED_STORY_ANIM_ID)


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

	_check_initial_cinematography_state(game_root)
	_check_bypass_camera_beats(game_root)
	_check_story_actors_state(game_root)
	_check_ferret_story_anim(game_root)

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
		print("PASS: test_story_cinematography_and_anims passed %d/%d checks with 0 orphan nodes" % [
			_checks_passed, _checks_passed,
		])
		quit(0)
	else:
		push_error("test_story_cinematography_and_anims failed with %d error(s) (%d checks passed)" % [
			_failures.size(), _checks_passed,
		])
		quit(1)
