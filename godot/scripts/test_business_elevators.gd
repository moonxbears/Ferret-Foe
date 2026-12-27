## Headless SceneTree verification test for functional elevators across all three business
## building tiers (Urban mid-rises, Megalopolis high-rises, and SkylineTower_01).
## Validates shaft metadata, lazy ElevatorRuntime spawning/despawning, door cycles, rider carrying
## both up and down, closed hoistway door safety, streaming floor-mount ordering before doors open,
## absence of static fake elevator banks on mega-block concourses, express multi-tier bounds, and
## clean Frontier unload reclamation.
extends SceneTree

const MAIN_SCENE_PATH: String = "res://scenes/main.tscn"
const MAX_ACTIVE_FLOORS: int = 28
const MAX_ACTIVE_INTERIOR_LIGHTS: int = 8
const INITIAL_WARMUP_FRAMES: int = 12
const STREAM_SETTLE_MAX_FRAMES: int = 90
const BOARD_SETTLE_FRAMES: int = 8
const DOOR_WAIT_MAX_FRAMES: int = 240
const RIDE_WAIT_MAX_FRAMES: int = 1500
const UNLOAD_SETTLE_FRAMES: int = 60
const EXIT_DRAIN_FRAMES: int = 2

const CALL_OUTSIDE_OFFSET_M: float = 0.95
const CALL_OUTSIDE_SPAWN_Y_OFFSET_M: float = 0.35
const CAB_BOARD_Y_OFFSET_M: float = 0.30
const DOOR_OPEN_THRESHOLD: float = 0.95
const DOOR_CLOSED_THRESHOLD: float = 0.05
const ARRIVAL_FERRET_Y_TOLERANCE_M: float = 0.60
const ARRIVAL_CAB_Y_TOLERANCE_M: float = 0.15
const MEGA_TARGET_FLOOR_IDX: int = 4
const SKYLINE_TARGET_FLOOR_IDX: int = 12
const FAR_BUILDING_CHECK_DIST_M: float = 120.0
const FRONTIER_FAR_XZ: Vector2 = Vector2(-1450.0, -450.0)

var _started: bool = false
var _failures: Array[String] = []


func _initialize() -> void:
	if _started:
		return
	_started = true
	call_deferred("_run_checks")


func _fail(msg: String) -> void:
	_failures.append(msg)
	push_error("FAIL: %s" % msg)


func _run_checks() -> void:
	if not ResourceLoader.exists(MAIN_SCENE_PATH):
		_fail("Missing main scene: %s" % MAIN_SCENE_PATH)
		await _finish()
		return

	var packed: PackedScene = ResourceLoader.load(MAIN_SCENE_PATH) as PackedScene
	if packed == null:
		_fail("Failed to load main scene PackedScene")
		await _finish()
		return

	var game: Node = packed.instantiate()
	if game == null:
		_fail("Failed to instantiate main scene")
		await _finish()
		return

	root.add_child(game)
	await _pump_frames(INITIAL_WARMUP_FRAMES)

	if not _check_required_methods(game):
		game.queue_free()
		await _finish()
		return

	var urban_bldg: Node3D = _find_streamable_building(game, "IslandWorld/Districts/UrbanCityBlocks", "urban_midrise_")
	var mega_bldg: Node3D = _find_streamable_building(game, "IslandWorld/Districts/MegalopolisCityBlocks", "mega_block_")
	var skyline_bldg: Node3D = _find_skyline_tower(game, "SkylineTower_01")

	# 1. Boot registration, metadata validity, and lazy initial state.
	_verify_initial_registration_and_metadata(game, urban_bldg, mega_bldg, skyline_bldg)

	# 2. Urban midrise full round-trip (Floor 0 -> top -> Floor 0).
	if urban_bldg != null and _has_valid_elevator_meta(urban_bldg):
		await _verify_urban_round_trip(game, urban_bldg)
		# 3. Closed hoistway door safety at Floor 0 while cab is away at top floor.
		await _verify_closed_hoistway_safety(game, urban_bldg)

	# 4. Megalopolis high-rise ride (Floor 0 -> Floor 4) + no fake static elevator doors.
	if mega_bldg != null and _has_valid_elevator_meta(mega_bldg):
		await _verify_mega_block_ride(game, mega_bldg)

	# 5. Tall SkylineTower_01 express multi-tier ride (Floor 0 -> Floor 12).
	if skyline_bldg != null and _has_valid_elevator_meta(skyline_bldg):
		await _verify_skyline_express_ride(game, skyline_bldg)

	# 6. Teleport far away to Frontier and verify complete runtime + floor cleanup.
	await _verify_frontier_unload_cleanup(game, [
		["urban_midrise", urban_bldg],
		["mega_block", mega_bldg],
		["skyline_tower_01", skyline_bldg],
	])

	game.queue_free()
	await _pump_frames(EXIT_DRAIN_FRAMES)

	if _failures.is_empty():
		print("PASS: test_business_elevators (failures=0)")
	else:
		push_error("FAIL: test_business_elevators (failures=%d)" % _failures.size())

	await _finish()


func _check_required_methods(game: Node) -> bool:
	var required: PackedStringArray = [
		"get_building_stream_stats",
		"debug_teleport_to_xz",
		"debug_teleport_to_xyz",
		"debug_ferret_state",
		"debug_get_elevator_state",
		"debug_elevator_call_at_ferret",
		"debug_elevator_select_floor",
	]
	var all_ok: bool = true
	for method_name in required:
		if not game.has_method(method_name):
			_fail("FrizzyFoeGame is missing required method '%s'" % method_name)
			all_ok = false
	return all_ok


func _verify_initial_registration_and_metadata(
	game: Node,
	urban_bldg: Node3D,
	mega_bldg: Node3D,
	skyline_bldg: Node3D
) -> void:
	var init_state: Dictionary = _get_elevator_state(game)
	var init_stream: Dictionary = _get_stream_stats(game)
	print("ELEV_INIT: state=%s stream=%s" % [str(init_state), str(init_stream)])
	_assert_stream_bounds(init_stream, "initial_spawn")

	var reg_count: int = int(init_state.get("registered_count", 0))
	if reg_count <= 0:
		_fail("initial_spawn: expected registered_count > 0, got %d" % reg_count)

	if urban_bldg == null:
		_fail("Could not find streamable urban_midrise_* under IslandWorld/Districts/UrbanCityBlocks")
	else:
		_assert_elevator_metadata(urban_bldg, "urban_midrise")
		_assert_no_runtime_when_unmounted(urban_bldg, "initial_spawn/urban_midrise", true)

	if mega_bldg == null:
		_fail("Could not find streamable mega_block_* under IslandWorld/Districts/MegalopolisCityBlocks")
	else:
		_assert_elevator_metadata(mega_bldg, "mega_block")
		_assert_no_runtime_when_unmounted(mega_bldg, "initial_spawn/mega_block", true)

	if skyline_bldg == null:
		_fail("Could not find streamable SkylineTower_01 under IslandWorld/MegalopolisSkyline")
	else:
		_assert_elevator_metadata(skyline_bldg, "skyline_tower_01")
		_assert_no_runtime_when_unmounted(skyline_bldg, "initial_spawn/skyline_tower_01", false)


func _assert_elevator_metadata(bldg: Node3D, tag: String) -> void:
	if not bldg.has_meta("elevator_shaft_center_xz"):
		_fail("%s ('%s'): missing metadata 'elevator_shaft_center_xz'" % [tag, bldg.name])
	elif not (bldg.get_meta("elevator_shaft_center_xz") is Vector2):
		_fail("%s ('%s'): 'elevator_shaft_center_xz' must be Vector2" % [tag, bldg.name])
	else:
		var center: Vector2 = bldg.get_meta("elevator_shaft_center_xz") as Vector2
		if not center.is_finite():
			_fail("%s ('%s'): 'elevator_shaft_center_xz' is non-finite: %s" % [tag, bldg.name, str(center)])

	if not bldg.has_meta("elevator_shaft_size_xz"):
		_fail("%s ('%s'): missing metadata 'elevator_shaft_size_xz'" % [tag, bldg.name])
	elif not (bldg.get_meta("elevator_shaft_size_xz") is Vector2):
		_fail("%s ('%s'): 'elevator_shaft_size_xz' must be Vector2" % [tag, bldg.name])
	else:
		var sz: Vector2 = bldg.get_meta("elevator_shaft_size_xz") as Vector2
		if not sz.is_finite() or sz.x <= 0.0 or sz.y <= 0.0:
			_fail("%s ('%s'): 'elevator_shaft_size_xz' must have positive finite dimensions, got %s" % [tag, bldg.name, str(sz)])

	if bldg.has_meta("elevator_door_facing_yaw_rad"):
		var yaw_raw: Variant = bldg.get_meta("elevator_door_facing_yaw_rad")
		if typeof(yaw_raw) != TYPE_FLOAT and typeof(yaw_raw) != TYPE_INT:
			_fail("%s ('%s'): 'elevator_door_facing_yaw_rad' must be numeric" % [tag, bldg.name])
		elif not is_finite(float(yaw_raw)):
			_fail("%s ('%s'): 'elevator_door_facing_yaw_rad' is non-finite" % [tag, bldg.name])

	var heights: PackedFloat32Array = bldg.get_meta("floor_heights_m", PackedFloat32Array()) as PackedFloat32Array
	var floor_count: int = int(bldg.get_meta("floor_count", 0))
	if floor_count < 2 or heights.size() != floor_count:
		_fail("%s ('%s'): invalid floor metadata floor_count=%d heights_len=%d" % [tag, bldg.name, floor_count, heights.size()])


func _assert_no_runtime_when_unmounted(bldg: Node3D, tag: String, allow_if_near_origin: bool) -> void:
	if allow_if_near_origin and bldg.global_position.length() <= FAR_BUILDING_CHECK_DIST_M:
		return
	var mount: Node = bldg.get_node_or_null("InteriorMount")
	var rt: Node = bldg.get_node_or_null("ElevatorRuntime")
	if mount != null and mount.get_child_count() > 0:
		_fail("%s: distant building '%s' unexpectedly has %d mounted floor(s)" % [tag, bldg.name, mount.get_child_count()])
	if rt != null:
		_fail("%s: distant building '%s' unexpectedly spawned ElevatorRuntime at boot" % [tag, bldg.name])


func _verify_urban_round_trip(game: Node, bldg: Node3D) -> void:
	var floor_count: int = int(bldg.get_meta("floor_count", 0))
	var top_floor: int = floor_count - 1
	var tag: String = "urban_round_trip"

	if not await _approach_call_and_board(game, bldg, 0, tag):
		return

	# Upward ride to top floor.
	await _ride_and_verify(game, bldg, top_floor, tag + "_up")

	# Downward ride back to Floor 0.
	await _ride_and_verify(game, bldg, 0, tag + "_down")


func _verify_closed_hoistway_safety(game: Node, bldg: Node3D) -> void:
	var floor_count: int = int(bldg.get_meta("floor_count", 0))
	var top_floor: int = floor_count - 1
	var tag: String = "hoistway_safety"

	# Ensure ferret is inside cab at Floor 0 (or re-board if needed).
	var st: Dictionary = _get_elevator_state(game)
	if not bool(st.get("ferret_inside", false)) or int(st.get("cab_floor", -1)) != 0:
		if not await _approach_call_and_board(game, bldg, 0, tag + "_prep"):
			return

	var ok: bool = bool(game.call("debug_elevator_select_floor", top_floor))
	if not ok:
		_fail("%s: debug_elevator_select_floor(%d) returned false" % [tag, top_floor])
		return

	# Immediately place ferret back outside on Floor 0 apron while cab departs upward.
	var outside_pos: Vector3 = _compute_outside_call_world_pos(bldg, 0, CALL_OUTSIDE_OFFSET_M + 0.15)
	game.call("debug_teleport_to_xyz", outside_pos.x, outside_pos.y, outside_pos.z)

	var arrived: bool = false
	for _frame in range(RIDE_WAIT_MAX_FRAMES):
		await _pump_frames(1)
		st = _get_elevator_state(game)
		var cab_floor: int = int(st.get("cab_floor", -1))
		var door_frac: float = float(st.get("door_open_frac", 0.0))
		var hoist_frac: float = float(st.get("hoistway_door_open_at_ferret_floor", 1.0))
		if cab_floor > 0 and hoist_frac >= DOOR_CLOSED_THRESHOLD:
			_fail("%s: Floor 0 hoistway opened (%.3f) while cab was on Floor %d" % [tag, hoist_frac, cab_floor])
			break
		if cab_floor == top_floor and door_frac > DOOR_OPEN_THRESHOLD:
			arrived = true
			break

	if not arrived:
		_fail("%s: elevator did not reach top Floor %d while ferret waited on Floor 0 (state=%s)" % [tag, top_floor, str(st)])
		return

	st = _get_elevator_state(game)
	var final_hoist_frac: float = float(st.get("hoistway_door_open_at_ferret_floor", 1.0))
	if final_hoist_frac >= DOOR_CLOSED_THRESHOLD:
		_fail("%s: expected Floor 0 hoistway_door_open_at_ferret_floor < %.2f when cab is at Floor %d, got %.3f" % [tag, DOOR_CLOSED_THRESHOLD, top_floor, final_hoist_frac])

	_verify_hoistway_floor_colliders_active(bldg, 0, tag)
	print("ELEV_SAFETY: top_floor=%d f0_hoist_open=%.3f state=%s" % [top_floor, final_hoist_frac, str(st)])


func _verify_mega_block_ride(game: Node, bldg: Node3D) -> void:
	var floor_count: int = int(bldg.get_meta("floor_count", 0))
	if floor_count <= MEGA_TARGET_FLOOR_IDX:
		_fail("mega_block: expected floor_count > %d, got %d" % [MEGA_TARGET_FLOOR_IDX, floor_count])
		return

	var tag: String = "mega_block_ride"
	if not await _approach_call_and_board(game, bldg, 0, tag):
		return

	# Verify no fake static elevator doors exist on Floor 0 concourse.
	var mount: Node = bldg.get_node_or_null("InteriorMount")
	var floor_00: Node = mount.get_node_or_null("Floor_00") if mount != null else null
	if floor_00 == null:
		_fail("%s: Floor_00 not mounted when checking for fake static elevator doors" % tag)
	else:
		var objs: Node = floor_00.get_node_or_null("Objects")
		if objs != null:
			_assert_no_fake_static_elevator_props(objs, "%s/Floor_00/Objects" % tag)

	await _ride_and_verify(game, bldg, MEGA_TARGET_FLOOR_IDX, tag)


func _verify_skyline_express_ride(game: Node, bldg: Node3D) -> void:
	var floor_count: int = int(bldg.get_meta("floor_count", 0))
	if floor_count <= SKYLINE_TARGET_FLOOR_IDX:
		_fail("skyline_express: expected floor_count > %d, got %d" % [SKYLINE_TARGET_FLOOR_IDX, floor_count])
		return

	var tag: String = "skyline_express"
	if not await _approach_call_and_board(game, bldg, 0, tag):
		return

	await _ride_and_verify(game, bldg, SKYLINE_TARGET_FLOOR_IDX, tag)


func _approach_call_and_board(game: Node, bldg: Node3D, floor_idx: int, tag: String) -> bool:
	var outside_pos: Vector3 = _compute_outside_call_world_pos(bldg, floor_idx, CALL_OUTSIDE_OFFSET_M)
	game.call("debug_teleport_to_xyz", outside_pos.x, outside_pos.y, outside_pos.z)

	var floor_name: String = "Floor_%02d" % floor_idx
	var spawned: bool = false
	for _frame in range(STREAM_SETTLE_MAX_FRAMES):
		await _pump_frames(1)
		var mount: Node = bldg.get_node_or_null("InteriorMount")
		var rt: Node = bldg.get_node_or_null("ElevatorRuntime")
		if mount != null and mount.get_node_or_null(floor_name) != null and rt != null:
			spawned = true
			break

	if not spawned:
		_fail("%s: %s and/or ElevatorRuntime failed to spawn on '%s'" % [tag, floor_name, bldg.name])
		return false

	# Ensure ElevatorRuntime is a sibling of InteriorMount, never inside it, and has zero OmniLight3D.
	var mount_check: Node = bldg.get_node_or_null("InteriorMount")
	if mount_check != null and mount_check.get_node_or_null("ElevatorRuntime") != null:
		_fail("%s: ElevatorRuntime must be a sibling of InteriorMount, NOT a child of it" % tag)
	var rt_node: Node = bldg.get_node_or_null("ElevatorRuntime")
	if rt_node != null:
		_assert_no_omni_lights(rt_node, "%s/ElevatorRuntime" % tag)

	var called: bool = bool(game.call("debug_elevator_call_at_ferret"))
	if not called:
		_fail("%s: debug_elevator_call_at_ferret() returned false (state=%s)" % [tag, str(_get_elevator_state(game))])
		return false

	var doors_opened: bool = false
	var st: Dictionary = {}
	for _frame in range(DOOR_WAIT_MAX_FRAMES):
		await _pump_frames(1)
		st = _get_elevator_state(game)
		var door_frac: float = float(st.get("door_open_frac", 0.0))
		var hoist_frac: float = float(st.get("hoistway_door_open_at_ferret_floor", 0.0))
		if int(st.get("cab_floor", -1)) == floor_idx and door_frac > DOOR_OPEN_THRESHOLD and hoist_frac > DOOR_OPEN_THRESHOLD:
			doors_opened = true
			break

	if not doors_opened:
		_fail("%s: doors failed to open at Floor %d (state=%s)" % [tag, floor_idx, str(st)])
		return false

	var cab_pos: Vector3 = st.get("cab_world_pos", Vector3.ZERO) as Vector3
	var board_pos: Vector3 = cab_pos + Vector3(0.0, CAB_BOARD_Y_OFFSET_M, 0.0)
	game.call("debug_teleport_to_xyz", board_pos.x, board_pos.y, board_pos.z)
	await _pump_frames(BOARD_SETTLE_FRAMES)

	st = _get_elevator_state(game)
	if not bool(st.get("ferret_inside", false)):
		_fail("%s: expected ferret_inside==true after boarding at %s (state=%s)" % [tag, str(board_pos), str(st)])
		return false

	print("ELEV_BOARDED[%s]: slug=%s cab_pos=%s state=%s" % [tag, String(st.get("nearest_slug", "")), str(cab_pos), str(st)])
	return true


func _ride_and_verify(game: Node, bldg: Node3D, target_floor: int, tag: String) -> void:
	var heights: PackedFloat32Array = bldg.get_meta("floor_heights_m", PackedFloat32Array()) as PackedFloat32Array
	var shaft_center: Vector2 = bldg.get_meta("elevator_shaft_center_xz", Vector2.ZERO) as Vector2
	var target_world_y: float = (bldg.global_transform * Vector3(shaft_center.x, heights[target_floor], shaft_center.y)).y
	var dest_floor_name: String = "Floor_%02d" % target_floor
	var mount: Node = bldg.get_node_or_null("InteriorMount")

	var selected: bool = bool(game.call("debug_elevator_select_floor", target_floor))
	if not selected:
		_fail("%s: debug_elevator_select_floor(%d) returned false (state=%s)" % [tag, target_floor, str(_get_elevator_state(game))])
		return

	var saw_moving_closed: bool = false
	var checked_dest_before_open: bool = false
	var dest_mounted_before_open: bool = false
	var arrived: bool = false
	var peak_floors: int = 0
	var peak_lights: int = 0
	var st: Dictionary = {}

	for _frame in range(RIDE_WAIT_MAX_FRAMES):
		await _pump_frames(1)
		st = _get_elevator_state(game)
		var stream_stats: Dictionary = _get_stream_stats(game)
		var lf: int = int(stream_stats.get("loaded_floors", 0))
		var al: int = int(stream_stats.get("active_interior_lights", 0))
		peak_floors = maxi(peak_floors, lf)
		peak_lights = maxi(peak_lights, al)
		if lf > MAX_ACTIVE_FLOORS or al > MAX_ACTIVE_INTERIOR_LIGHTS:
			_fail("%s: stream bound exceeded during ride (loaded_floors=%d active_lights=%d)" % [tag, lf, al])
			break

		var phase: String = String(st.get("phase", ""))
		var door_frac: float = float(st.get("door_open_frac", 0.0))
		var cab_floor: int = int(st.get("cab_floor", -1))

		if phase == "moving":
			saw_moving_closed = true
			if door_frac >= DOOR_CLOSED_THRESHOLD:
				_fail("%s: doors not closed during moving phase (door_open_frac=%.3f cab_floor=%d)" % [tag, door_frac, cab_floor])

		if not checked_dest_before_open and cab_floor == target_floor and (phase == "doors_opening" or (phase == "doors_open" and door_frac > DOOR_CLOSED_THRESHOLD)):
			checked_dest_before_open = true
			dest_mounted_before_open = mount != null and mount.get_node_or_null(dest_floor_name) != null
			if not dest_mounted_before_open:
				_fail("%s: %s was NOT mounted under InteriorMount before doors started opening (state=%s)" % [tag, dest_floor_name, str(st)])

		if cab_floor == target_floor and phase == "doors_open" and door_frac > DOOR_OPEN_THRESHOLD:
			arrived = true
			break

	if not arrived:
		_fail("%s: elevator failed to arrive with open doors at Floor %d (state=%s)" % [tag, target_floor, str(st)])
		return

	if not saw_moving_closed:
		_fail("%s: never observed phase=='moving' during ride to Floor %d" % [tag, target_floor])
	if not checked_dest_before_open or not dest_mounted_before_open:
		_fail("%s: failed to verify %s mounted prior to door opening" % [tag, dest_floor_name])

	var ferret_state: Dictionary = _get_ferret_state(game)
	var ferret_pos: Vector3 = ferret_state.get("pos", Vector3.ZERO) as Vector3
	var cab_world_pos: Vector3 = st.get("cab_world_pos", Vector3.ZERO) as Vector3
	var ferret_inside: bool = bool(st.get("ferret_inside", false))
	var ferret_dy: float = absf(ferret_pos.y - target_world_y)
	var cab_dy: float = absf(cab_world_pos.y - target_world_y)

	if not ferret_inside:
		_fail("%s: ferret not inside cab on arrival at Floor %d (ferret_pos=%s cab_pos=%s)" % [tag, target_floor, str(ferret_pos), str(cab_world_pos)])
	if cab_dy > ARRIVAL_CAB_Y_TOLERANCE_M:
		_fail("%s: cab Y=%.3f differs from Floor %d Y=%.3f by %.3fm (> %.2fm)" % [tag, cab_world_pos.y, target_floor, target_world_y, cab_dy, ARRIVAL_CAB_Y_TOLERANCE_M])
	if ferret_dy > ARRIVAL_FERRET_Y_TOLERANCE_M:
		_fail("%s: ferret Y=%.3f differs from Floor %d Y=%.3f by %.3fm (> %.2fm)" % [tag, ferret_pos.y, target_floor, target_world_y, ferret_dy, ARRIVAL_FERRET_Y_TOLERANCE_M])

	print("ELEV_RIDE_OK[%s]: target=%d target_y=%.2f cab_y=%.2f ferret_y=%.2f peak_floors=%d peak_lights=%d" % [
		tag,
		target_floor,
		target_world_y,
		cab_world_pos.y,
		ferret_pos.y,
		peak_floors,
		peak_lights,
	])


func _verify_hoistway_floor_colliders_active(bldg: Node3D, floor_idx: int, tag: String) -> void:
	var rt: Node = bldg.get_node_or_null("ElevatorRuntime")
	if rt == null:
		_fail("%s: missing ElevatorRuntime on '%s'" % [tag, bldg.name])
		return
	var hoist_name: String = "HoistwayFloor_%02d" % floor_idx
	var hoist: Node = rt.get_node_or_null(hoist_name)
	if hoist == null:
		_fail("%s: missing %s under ElevatorRuntime" % [tag, hoist_name])
		return

	var active_leaves: int = 0
	for leaf_name in ["HoistDoorL", "HoistDoorR"]:
		var leaf: Node = hoist.get_node_or_null(leaf_name)
		if leaf == null or not (leaf is PhysicsBody3D):
			_fail("%s: %s missing PhysicsBody3D '%s'" % [tag, hoist_name, leaf_name])
			continue
		var body: PhysicsBody3D = leaf as PhysicsBody3D
		if body.collision_layer == 0:
			_fail("%s: %s/%s has collision_layer == 0" % [tag, hoist_name, leaf_name])
			continue
		var has_active_shape: bool = false
		for child in body.get_children():
			if child is CollisionShape3D:
				var cs: CollisionShape3D = child as CollisionShape3D
				if cs.shape != null and not cs.disabled:
					has_active_shape = true
					break
		if not has_active_shape:
			_fail("%s: %s/%s lacks enabled non-null CollisionShape3D" % [tag, hoist_name, leaf_name])
		else:
			active_leaves += 1

	if active_leaves < 2:
		_fail("%s: expected 2 active hoistway door colliders on %s, got %d" % [tag, hoist_name, active_leaves])


func _assert_no_fake_static_elevator_props(node: Node, label: String) -> void:
	var lower_name: String = String(node.name).to_lower()
	var lower_path: String = String(node.scene_file_path).to_lower()
	if (
		lower_path.contains("elevator_door")
		or lower_path.contains("elevator_call_panel")
		or lower_name.contains("elevatordoor")
		or lower_name.contains("elevatorcallpanel")
	):
		_fail("%s: found forbidden fake static elevator prop '%s' (scene='%s')" % [label, node.name, node.scene_file_path])
	for child in node.get_children():
		_assert_no_fake_static_elevator_props(child, label)


func _assert_no_omni_lights(node: Node, label: String) -> void:
	if node is OmniLight3D:
		_fail("%s: forbidden OmniLight3D '%s' found inside ElevatorRuntime" % [label, node.name])
	for child in node.get_children():
		_assert_no_omni_lights(child, label)


func _verify_frontier_unload_cleanup(game: Node, tested_buildings: Array) -> void:
	var far_xz: Vector2 = _pick_far_point(game, FRONTIER_FAR_XZ)
	game.call("debug_teleport_to_xz", far_xz.x, far_xz.y)
	await _pump_frames(UNLOAD_SETTLE_FRAMES)

	var elev_state: Dictionary = _get_elevator_state(game)
	var stream_stats: Dictionary = _get_stream_stats(game)
	print("ELEV_FRONTIER_UNLOADED: elev=%s stream=%s far_xz=%s" % [str(elev_state), str(stream_stats), str(far_xz)])
	_assert_stream_bounds(stream_stats, "frontier_unloaded")

	var active_count: int = int(elev_state.get("active_count", -1))
	if active_count != 0:
		_fail("frontier_unloaded: expected elevator active_count==0, got %d" % active_count)

	for pair in tested_buildings:
		var tag: String = String(pair[0])
		var bldg: Node3D = pair[1] as Node3D
		if bldg == null:
			continue
		var mount: Node = bldg.get_node_or_null("InteriorMount")
		if mount != null and mount.get_child_count() > 0:
			_fail("frontier_unloaded: %s ('%s') still has %d mounted floor(s)" % [tag, bldg.name, mount.get_child_count()])
		if bldg.get_node_or_null("ElevatorRuntime") != null:
			_fail("frontier_unloaded: %s ('%s') still has lingering ElevatorRuntime node" % [tag, bldg.name])


func _has_valid_elevator_meta(bldg: Node3D) -> bool:
	return (
		bldg.has_meta("elevator_shaft_center_xz")
		and bldg.get_meta("elevator_shaft_center_xz") is Vector2
		and bldg.has_meta("elevator_shaft_size_xz")
		and bldg.get_meta("elevator_shaft_size_xz") is Vector2
		and bldg.has_meta("floor_heights_m")
		and int(bldg.get_meta("floor_count", 0)) >= 2
	)


func _compute_outside_call_world_pos(bldg: Node3D, floor_idx: int, offset_z_m: float) -> Vector3:
	var center: Vector2 = bldg.get_meta("elevator_shaft_center_xz") as Vector2
	var sz: Vector2 = bldg.get_meta("elevator_shaft_size_xz") as Vector2
	var heights: PackedFloat32Array = bldg.get_meta("floor_heights_m") as PackedFloat32Array
	var door_z_local: float = center.y + sz.y * 0.5
	var local_pt: Vector3 = Vector3(center.x, heights[floor_idx] + CALL_OUTSIDE_SPAWN_Y_OFFSET_M, door_z_local + offset_z_m)
	return bldg.global_transform * local_pt


func _assert_stream_bounds(stats: Dictionary, tag: String) -> void:
	var loaded_floors: int = int(stats.get("loaded_floors", -1))
	var active_lights: int = int(stats.get("active_interior_lights", -1))
	if loaded_floors < 0 or loaded_floors > MAX_ACTIVE_FLOORS:
		_fail("%s: loaded_floors=%d violates bound [0, %d]" % [tag, loaded_floors, MAX_ACTIVE_FLOORS])
	if active_lights < 0 or active_lights > MAX_ACTIVE_INTERIOR_LIGHTS:
		_fail("%s: active_interior_lights=%d violates bound [0, %d]" % [tag, active_lights, MAX_ACTIVE_INTERIOR_LIGHTS])


func _get_elevator_state(game: Node) -> Dictionary:
	var raw: Variant = game.call("debug_get_elevator_state")
	if raw is Dictionary:
		return raw as Dictionary
	_fail("debug_get_elevator_state() did not return Dictionary")
	return {}


func _get_stream_stats(game: Node) -> Dictionary:
	var raw: Variant = game.call("get_building_stream_stats")
	if raw is Dictionary:
		return raw as Dictionary
	_fail("get_building_stream_stats() did not return Dictionary")
	return {}


func _get_ferret_state(game: Node) -> Dictionary:
	var raw: Variant = game.call("debug_ferret_state")
	if raw is Dictionary:
		return raw as Dictionary
	_fail("debug_ferret_state() did not return Dictionary")
	return {}


func _find_streamable_building(game: Node, container_path: String, slug_prefix: String) -> Node3D:
	var container: Node = game.get_node_or_null(container_path)
	if container == null:
		return null
	for child in container.get_children():
		if not (child is Node3D):
			continue
		if not child.has_meta("floor_scene_paths"):
			continue
		var slug: String = String(child.get_meta("building_slug", ""))
		if slug.begins_with(slug_prefix):
			return child as Node3D
	return null


func _find_skyline_tower(game: Node, tower_name: String) -> Node3D:
	var skyline: Node = game.get_node_or_null("IslandWorld/MegalopolisSkyline")
	if skyline != null:
		var node: Node = skyline.get_node_or_null(tower_name)
		if node is Node3D and node.has_meta("floor_scene_paths"):
			return node as Node3D
	var found: Node = game.find_child(tower_name, true, false)
	if found is Node3D and found.has_meta("floor_scene_paths"):
		return found as Node3D
	return null


func _pick_far_point(game: Node, preferred_xz: Vector2) -> Vector2:
	var candidates: Array[Vector2] = [
		preferred_xz,
		Vector2(-1550.0, -520.0),
		Vector2(-1600.0, 420.0),
		Vector2(-1380.0, -680.0),
	]
	var best_xz: Vector2 = preferred_xz
	var best_dist: float = -1.0
	var bldgs: Array[Node3D] = []
	for path in ["IslandWorld/Districts", "IslandWorld/MegalopolisSkyline", "IslandWorld/Landmarks"]:
		var grp: Node = game.get_node_or_null(path)
		if grp != null:
			_collect_registered_buildings(grp, bldgs)

	for c in candidates:
		var min_d: float = 1e9
		for b in bldgs:
			var bp: Vector3 = b.global_position
			var rad: float = float(b.get_meta("footprint_radius_m", 10.0))
			var d: float = Vector2(bp.x - c.x, bp.z - c.y).length() - rad
			if d < min_d:
				min_d = d
		if min_d > best_dist:
			best_dist = min_d
			best_xz = c
	print("ELEV_FAR_CANDIDATE: xz=%s min_edge_dist_m=%.1f checked_buildings=%d" % [str(best_xz), best_dist, bldgs.size()])
	return best_xz


func _collect_registered_buildings(node: Node, out: Array[Node3D]) -> void:
	if node is Node3D and node.has_meta("floor_scene_paths"):
		out.append(node as Node3D)
		return
	for child in node.get_children():
		_collect_registered_buildings(child, out)


func _pump_frames(count: int) -> void:
	for _i in range(count):
		await physics_frame
		await process_frame


func _finish() -> void:
	for _i in range(EXIT_DRAIN_FRAMES):
		await process_frame
	if _failures.is_empty():
		quit(0)
	else:
		quit(1)
