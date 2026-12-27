## Headless SceneTree verification suite for canonical water queries, 3D ocean/river/pond swimming,
## diving, sprint boost, surface breach, camera underwater factor, seabed floor clamp, river drift,
## and 5-body Jolt ragdoll water buoyancy.
## Usage:
##   Godot --headless --path godot --script res://scripts/test_water_underwater.gd
extends SceneTree

const MAIN_SCENE_PATH: String = "res://scenes/main.tscn"
const PREWARM_TICKS: int = 20
const SETTLE_TICKS: int = 45
const SWIM_MOVE_TICKS: int = 50
const DIVE_TICKS: int = 90
const DEEP_CLAMP_TICKS: int = 180
const ASCEND_TICKS: int = 90
const RIVER_DRIFT_TICKS: int = 90
const RAGDOLL_TICKS: int = 90
const EXIT_DRAIN_FRAMES: int = 2

const OPEN_BAY_XZ: Vector2 = Vector2(1055.0, -135.0)
const SEA_LEVEL_M: float = 0.0
const SEABED_MIN_SAFE_Y_M: float = -15.0
const POND_CENTER_XZ: Vector2 = Vector2(225.0, -195.0)
const RIVER_MAIN_XZ: Vector2 = Vector2(-415.0, 275.0)

var _started: bool = false
var _failures: Array[String] = []
var _game: Node = null


func _initialize() -> void:
	if _started:
		return
	_started = true
	call_deferred("_run_all_checks")


func _check(cond: bool, label: String, detail: String = "") -> void:
	if cond:
		print("PASS: %s%s" % [label, (" (%s)" % detail) if not detail.is_empty() else ""])
	else:
		var msg: String = "%s%s" % [label, (" (%s)" % detail) if not detail.is_empty() else ""]
		_failures.append(msg)
		push_error("FAIL: %s" % msg)


func _is_vec3_finite(v: Vector3) -> bool:
	return is_finite(v.x) and is_finite(v.y) and is_finite(v.z)


func _step_ticks(count: int) -> void:
	for _i in range(count):
		await physics_frame


func _state() -> Dictionary:
	return _game.call("debug_ferret_state") as Dictionary


func _teleport_pos(pos: Vector3) -> void:
	if _game.has_method("debug_teleport_to_pos"):
		_game.call("debug_teleport_to_pos", pos.x, pos.y, pos.z)
	else:
		_game.call("debug_teleport_to_xyz", pos.x, pos.y, pos.z)


func _set_input(move_x: float, move_z: float, sprint: bool, jump_just: bool, jump_held: bool, crouch: bool) -> void:
	_game.call("debug_set_ferret_input", move_x, move_z, sprint, jump_just, jump_held, crouch)


func _clear_input() -> void:
	_game.call("debug_clear_input")


func _run_all_checks() -> void:
	if not ResourceLoader.exists(MAIN_SCENE_PATH):
		_check(false, "main scene exists", MAIN_SCENE_PATH)
		await _finish()
		return

	var packed: PackedScene = ResourceLoader.load(MAIN_SCENE_PATH) as PackedScene
	if packed == null:
		_check(false, "main scene loads", MAIN_SCENE_PATH)
		await _finish()
		return

	_game = packed.instantiate()
	if _game == null:
		_check(false, "main scene instantiates")
		await _finish()
		return

	root.add_child(_game)
	await _step_ticks(PREWARM_TICKS)

	var required_methods: Array[String] = [
		"debug_ferret_state",
		"debug_set_ferret_input",
		"debug_clear_input",
		"debug_enter_ferret_ragdoll",
		"debug_recover_ferret_ragdoll",
	]
	for method_name in required_methods:
		if not _game.has_method(method_name):
			_check(false, "required debug API present", method_name)
			await _finish()
			return

	await _test_ocean_surface_swim()
	await _test_dive_boost_and_camera_factor()
	await _test_ascent_and_breach()
	await _test_seabed_floor_clamp()
	await _test_freshwater_pond_swim()
	await _test_river_current_drift()
	await _test_ragdoll_water_buoyancy()

	_clear_input()
	_game.queue_free()
	print("WATER_UNDERWATER_TEST_SUMMARY: failures=%d" % _failures.size())
	await _finish()


func _test_ocean_surface_swim() -> void:
	print("\n--- Test 1: Ocean Surface Swim ---")
	_clear_input()
	_teleport_pos(Vector3(OPEN_BAY_XZ.x, SEA_LEVEL_M + 0.2, OPEN_BAY_XZ.y))
	await _step_ticks(SETTLE_TICKS)

	var s0: Dictionary = _state()
	var pos0: Vector3 = s0.get("pos", Vector3.ZERO) as Vector3
	var in_water: bool = bool(s0.get("in_water", false))
	var is_underwater: bool = bool(s0.get("is_underwater", false))
	var body_kind: String = String(s0.get("water_body_kind", ""))
	_check(in_water, "ocean surface detects in_water", "pos=%s body=%s" % [str(pos0), body_kind])
	_check(body_kind == "ocean", "ocean surface body kind is 'ocean'", "got=%s" % body_kind)
	_check(not is_underwater, "ocean surface stays above underwater threshold", "y=%.3f" % pos0.y)
	_check(
		absf(pos0.y - SEA_LEVEL_M) < 1.25,
		"ocean surface floats near SEA_LEVEL",
		"y=%.3f" % pos0.y
	)

	_set_input(0.0, -1.0, false, false, false, false)
	await _step_ticks(SWIM_MOVE_TICKS)
	_clear_input()

	var s1: Dictionary = _state()
	var pos1: Vector3 = s1.get("pos", Vector3.ZERO) as Vector3
	var disp_xz: float = Vector2(pos1.x - pos0.x, pos1.z - pos0.z).length()
	_check(
		_is_vec3_finite(pos1) and disp_xz > 1.5,
		"ocean horizontal swim displaces cleanly",
		"disp_xz=%.2f m" % disp_xz
	)


func _test_dive_boost_and_camera_factor() -> void:
	print("\n--- Test 2: Dive, 3D Underwater Swim, Sprint Boost & Camera Factor ---")
	_clear_input()
	_teleport_pos(Vector3(OPEN_BAY_XZ.x, SEA_LEVEL_M + 0.1, OPEN_BAY_XZ.y))
	await _step_ticks(20)

	_set_input(0.0, 0.0, false, false, false, true)
	await _step_ticks(DIVE_TICKS)
	_clear_input()

	var s_dive: Dictionary = _state()
	var pos_dive: Vector3 = s_dive.get("pos", Vector3.ZERO) as Vector3
	var depth_m: float = float(s_dive.get("water_depth_m", 0.0))
	var is_under: bool = bool(s_dive.get("is_underwater", false))
	var cam_uw: float = float(s_dive.get("camera_underwater_factor", 0.0))
	_check(
		pos_dive.y < SEA_LEVEL_M - 1.5,
		"holding crouch dives below SEA_LEVEL - 1.5m",
		"y=%.3f depth=%.2f" % [pos_dive.y, depth_m]
	)
	_check(is_under, "dive marks is_underwater == true", "depth=%.2f" % depth_m)
	_check(depth_m > 1.5, "water_depth_m > 1.5m while diving", "depth=%.2f" % depth_m)
	_check(
		cam_uw > 0.3,
		"camera_underwater_factor > 0.3 when camera submerged",
		"factor=%.3f" % cam_uw
	)

	# Compare normal underwater swim displacement vs sprint boost displacement from same depth.
	_teleport_pos(Vector3(OPEN_BAY_XZ.x, -4.5, OPEN_BAY_XZ.y))
	await _step_ticks(12)
	var p_n0: Vector3 = (_state().get("pos", Vector3.ZERO)) as Vector3
	_set_input(0.0, -1.0, false, false, false, false)
	await _step_ticks(SWIM_MOVE_TICKS)
	_clear_input()
	var p_n1: Vector3 = (_state().get("pos", Vector3.ZERO)) as Vector3
	var normal_dist: float = (p_n1 - p_n0).length()

	_teleport_pos(Vector3(OPEN_BAY_XZ.x, -4.5, OPEN_BAY_XZ.y))
	await _step_ticks(12)
	var p_b0: Vector3 = (_state().get("pos", Vector3.ZERO)) as Vector3
	_set_input(0.0, -1.0, true, false, false, false)
	await _step_ticks(SWIM_MOVE_TICKS)
	_clear_input()
	var p_b1: Vector3 = (_state().get("pos", Vector3.ZERO)) as Vector3
	var boost_dist: float = (p_b1 - p_b0).length()

	_check(
		boost_dist > normal_dist * 1.15,
		"underwater sprint boost moves faster than normal swim",
		"normal=%.2f m boost=%.2f m" % [normal_dist, boost_dist]
	)


func _test_ascent_and_breach() -> void:
	print("\n--- Test 3: Ascent & Surface Breach ---")
	_clear_input()
	_teleport_pos(Vector3(OPEN_BAY_XZ.x, -3.5, OPEN_BAY_XZ.y))
	await _step_ticks(10)

	var max_y: float = -100.0
	for tick in range(ASCEND_TICKS):
		_set_input(0.0, 0.0, false, tick == 0, true, false)
		await physics_frame
		var y_now: float = ((_state().get("pos", Vector3.ZERO)) as Vector3).y
		if y_now > max_y:
			max_y = y_now
	_clear_input()

	_check(
		max_y > SEA_LEVEL_M + 0.5,
		"holding jump ascends and breaches above SEA_LEVEL + 0.5m",
		"max_y=%.3f" % max_y
	)


func _test_seabed_floor_clamp() -> void:
	print("\n--- Test 4: Seabed Floor Protection ---")
	_clear_input()
	_teleport_pos(Vector3(OPEN_BAY_XZ.x, -5.0, OPEN_BAY_XZ.y))
	await _step_ticks(10)

	_set_input(0.0, 0.0, true, false, false, true)
	await _step_ticks(DEEP_CLAMP_TICKS)
	_clear_input()

	var s_floor: Dictionary = _state()
	var pos_floor: Vector3 = s_floor.get("pos", Vector3.ZERO) as Vector3
	_check(
		_is_vec3_finite(pos_floor) and pos_floor.y >= SEABED_MIN_SAFE_Y_M,
		"deep dive stays finite and above seabed floor clamp",
		"pos=%s min=%.2f" % [str(pos_floor), SEABED_MIN_SAFE_Y_M]
	)


func _test_freshwater_pond_swim() -> void:
	print("\n--- Test 5: Freshwater Pond Swimming ---")
	_clear_input()
	# Drop gently into Suburban Central Park Pond (225, -195).
	_teleport_pos(Vector3(POND_CENTER_XZ.x, 22.0, POND_CENTER_XZ.y))
	await _step_ticks(65)

	var s_pond: Dictionary = _state()
	var pos_pond: Vector3 = s_pond.get("pos", Vector3.ZERO) as Vector3
	var surf_y: float = float(s_pond.get("water_surface_y_m", 0.0))
	var in_water: bool = bool(s_pond.get("in_water", false))
	var body_kind: String = String(s_pond.get("water_body_kind", ""))
	_check(in_water, "central park pond detects in_water", "pos=%s body=%s surf=%.2f" % [str(pos_pond), body_kind, surf_y])
	_check(body_kind == "pond", "central park pond body kind is 'pond'", "got=%s" % body_kind)
	_check(
		surf_y > 10.0 and absf(pos_pond.y - surf_y) < 1.5,
		"pond swim floats near elevated pond surface (not sea level)",
		"pos_y=%.2f surf_y=%.2f" % [pos_pond.y, surf_y]
	)


func _test_river_current_drift() -> void:
	print("\n--- Test 6: River Current Drift ---")
	_clear_input()
	_teleport_pos(Vector3(RIVER_MAIN_XZ.x, 5.5, RIVER_MAIN_XZ.y))
	await _step_ticks(40)

	var s0: Dictionary = _state()
	var pos0: Vector3 = s0.get("pos", Vector3.ZERO) as Vector3
	var in_water: bool = bool(s0.get("in_water", false))
	var body_kind: String = String(s0.get("water_body_kind", ""))
	var surf_y: float = float(s0.get("water_surface_y_m", 0.0))
	_check(in_water, "river main detects in_water", "pos=%s body=%s surf=%.2f" % [str(pos0), body_kind, surf_y])
	_check(body_kind == "river", "river main body kind is 'river'", "got=%s" % body_kind)

	# Zero input: river current must drift ferret downstream cleanly.
	_clear_input()
	await _step_ticks(RIVER_DRIFT_TICKS)
	var s1: Dictionary = _state()
	var pos1: Vector3 = s1.get("pos", Vector3.ZERO) as Vector3
	var drift_xz: float = Vector2(pos1.x - pos0.x, pos1.z - pos0.z).length()
	_check(
		_is_vec3_finite(pos1) and drift_xz > 0.35,
		"zero-input ferret drifts gently downstream in river current",
		"drift_xz=%.2f m from=%s to=%s" % [drift_xz, str(pos0), str(pos1)]
	)


func _test_ragdoll_water_buoyancy() -> void:
	print("\n--- Test 7: Ragdoll Water Buoyancy ---")
	_clear_input()
	_teleport_pos(Vector3(OPEN_BAY_XZ.x, 2.5, OPEN_BAY_XZ.y))
	await _step_ticks(12)
	_game.call("debug_enter_ferret_ragdoll", 1.5, -2.5, 0.0)
	await _step_ticks(RAGDOLL_TICKS)

	var s_rag: Dictionary = _state()
	var pos_rag: Vector3 = s_rag.get("pos", Vector3.ZERO) as Vector3
	var is_rag: bool = bool(s_rag.get("is_ragdolled", false))
	_check(is_rag, "ferret remains in ragdoll mode over water")
	_check(
		_is_vec3_finite(pos_rag) and pos_rag.y > -4.5 and pos_rag.y < 5.0,
		"ragdoll over ocean stays buoyed near surface",
		"pos=%s" % str(pos_rag)
	)
	_game.call("debug_recover_ferret_ragdoll")
	await _step_ticks(10)


func _finish() -> void:
	for _i in range(EXIT_DRAIN_FRAMES):
		await process_frame
	if _failures.is_empty():
		quit(0)
	else:
		quit(1)
