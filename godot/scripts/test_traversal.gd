## Headless verification check asserting autonomous road vehicle traffic, outdoor path pedestrians,
## and building-roaming landmark NPCs spawn, stay grounded with finite coordinates, visibly traverse
## across 30+ physics ticks, and tear down cleanly without errors.
extends SceneTree

const MAIN_SCENE := preload("res://scenes/main.tscn")

const SETTLE_PHYSICS_FRAMES: int = 12
const TELEPORT_SETTLE_FRAMES: int = 10
const MEASURE_PHYSICS_FRAMES: int = 45
const EXIT_DRAIN_FRAMES: int = 3

const SEA_LEVEL_M: float = 0.0
const MIN_GROUNDED_Y_M: float = -0.25
const MAX_REASONABLE_Y_M: float = 220.0
const MIN_VEHICLE_MOVE_M: float = 0.75
const MIN_NPC_MOVE_M: float = 0.20
const MIN_MOVING_NPCS_REQUIRED: int = 2

var _failures: Array[String] = []
var _started: bool = false


func _initialize() -> void:
	if _started:
		return
	_started = true
	call_deferred("_run_checks")


func _fail(msg: String) -> void:
	_failures.append(msg)
	push_error("FAIL: %s" % msg)


func _is_finite_vec3(v: Vector3) -> bool:
	return is_finite(v.x) and is_finite(v.y) and is_finite(v.z)


func _snapshot_prefixed(container: Node3D, prefix: String) -> Dictionary:
	var snap: Dictionary = {}
	for child in container.get_children():
		if not (child is Node3D):
			continue
		var node_name: String = String(child.name)
		if not node_name.begins_with(prefix):
			continue
		var n3d: Node3D = child as Node3D
		if not n3d.visible:
			continue
		snap[child.get_instance_id()] = {
			"node": n3d,
			"name": node_name,
			"pos": n3d.global_position,
		}
	return snap


func _measure_movement(
	snap: Dictionary,
	min_move_m: float,
	label: String
) -> Dictionary:
	var tracked: int = 0
	var moved: int = 0
	var max_disp_m: float = 0.0
	for id_key in snap.keys():
		var entry: Dictionary = snap[id_key] as Dictionary
		var n3d: Node3D = entry["node"] as Node3D
		var node_name: String = entry["name"] as String
		var start_pos: Vector3 = entry["pos"] as Vector3
		if not is_instance_valid(n3d) or not n3d.is_inside_tree():
			continue
		tracked += 1
		var end_pos: Vector3 = n3d.global_position
		if not _is_finite_vec3(start_pos) or not _is_finite_vec3(end_pos):
			_fail("%s %s has non-finite coordinates: start=%s end=%s" % [label, node_name, str(start_pos), str(end_pos)])
			continue
		if end_pos.y < SEA_LEVEL_M + MIN_GROUNDED_Y_M or end_pos.y > MAX_REASONABLE_Y_M:
			_fail("%s %s has invalid grounded Y=%.3f at %s" % [label, node_name, end_pos.y, str(end_pos)])
		var disp_m: float = start_pos.distance_to(end_pos)
		if disp_m > max_disp_m:
			max_disp_m = disp_m
		if disp_m >= min_move_m:
			moved += 1
	return {
		"tracked": tracked,
		"moved": moved,
		"max_disp_m": max_disp_m,
	}


func _sample_zone(
	vehicles_root: Node3D,
	npcs_root: Node3D,
	zone_label: String
) -> Dictionary:
	var traffic_snap: Dictionary = _snapshot_prefixed(vehicles_root, "Traffic_")
	var ped_snap: Dictionary = _snapshot_prefixed(npcs_root, "Ped_")
	var npc_snap: Dictionary = _snapshot_prefixed(npcs_root, "Npc_")

	for _i in range(MEASURE_PHYSICS_FRAMES):
		await physics_frame

	var traffic_res: Dictionary = _measure_movement(traffic_snap, MIN_VEHICLE_MOVE_M, "%s Traffic" % zone_label)
	var ped_res: Dictionary = _measure_movement(ped_snap, MIN_NPC_MOVE_M, "%s PathPed" % zone_label)
	var npc_res: Dictionary = _measure_movement(npc_snap, MIN_NPC_MOVE_M, "%s LandmarkNpc" % zone_label)

	return {
		"traffic_tracked": traffic_res["tracked"],
		"traffic_moved": traffic_res["moved"],
		"traffic_max_m": traffic_res["max_disp_m"],
		"ped_tracked": ped_res["tracked"],
		"ped_moved": ped_res["moved"],
		"ped_max_m": ped_res["max_disp_m"],
		"npc_tracked": npc_res["tracked"],
		"npc_moved": npc_res["moved"],
		"npc_max_m": npc_res["max_disp_m"],
	}


func _run_checks() -> void:
	var game_root: Node3D = MAIN_SCENE.instantiate() as Node3D
	if game_root == null:
		_fail("Failed to instantiate res://scenes/main.tscn as Node3D")
		quit(1)
		return
	root.add_child(game_root)

	for _i in range(SETTLE_PHYSICS_FRAMES):
		await physics_frame

	var vehicles_root: Node3D = game_root.get_node_or_null("Vehicles") as Node3D
	if vehicles_root == null:
		_fail("Missing Vehicles node under FrizzyFoeGame")
		_finish(game_root)
		return

	var npcs_root: Node3D = game_root.get_node_or_null("ChaosNpcs") as Node3D
	if npcs_root == null:
		_fail("Missing ChaosNpcs node under FrizzyFoeGame")
		_finish(game_root)
		return

	# Phase 1: Landing Rural zone (AppleOrchardMarket) — building/yard roamers + rural paths + nearby traffic.
	var rural: Dictionary = await _sample_zone(vehicles_root, npcs_root, "RuralOrchard")

	# Phase 2: Urban hub (CityArtMuseum / FountainSquare) — dense road traffic, sidewalks, and museum interior roamers.
	var urban: Dictionary = {
		"traffic_tracked": 0,
		"traffic_moved": 0,
		"traffic_max_m": 0.0,
		"ped_tracked": 0,
		"ped_moved": 0,
		"ped_max_m": 0.0,
		"npc_tracked": 0,
		"npc_moved": 0,
		"npc_max_m": 0.0,
	}
	if game_root.has_method("teleport_to_landmark_slug"):
		var ok: bool = bool(game_root.call("teleport_to_landmark_slug", "city_art_museum"))
		if not ok:
			_fail("teleport_to_landmark_slug('city_art_museum') returned false")
		else:
			for _i in range(TELEPORT_SETTLE_FRAMES):
				await physics_frame
			urban = await _sample_zone(vehicles_root, npcs_root, "UrbanMuseum")
	else:
		_fail("FrizzyFoeGame missing teleport_to_landmark_slug helper for multi-zone traversal verification")

	var total_traffic_tracked: int = int(rural["traffic_tracked"]) + int(urban["traffic_tracked"])
	var total_traffic_moved: int = int(rural["traffic_moved"]) + int(urban["traffic_moved"])
	var total_ped_tracked: int = int(rural["ped_tracked"]) + int(urban["ped_tracked"])
	var total_ped_moved: int = int(rural["ped_moved"]) + int(urban["ped_moved"])
	var total_npc_tracked: int = int(rural["npc_tracked"]) + int(urban["npc_tracked"])
	var total_npc_moved: int = int(rural["npc_moved"]) + int(urban["npc_moved"])

	if total_traffic_tracked == 0:
		_fail("No streamed Traffic_* road vehicles found under Vehicles in Rural or Urban zones")
	if total_traffic_moved == 0:
		_fail("No Traffic_* road vehicle visibly moved (>= %.2fm) across %d physics ticks" % [MIN_VEHICLE_MOVE_M, MEASURE_PHYSICS_FRAMES])

	if total_ped_tracked == 0:
		_fail("No streamed Ped_* outdoor path pedestrians found under ChaosNpcs in Rural or Urban zones")
	if total_ped_moved == 0:
		_fail("No Ped_* outdoor path pedestrian visibly moved (>= %.2fm) across %d physics ticks" % [MIN_NPC_MOVE_M, MEASURE_PHYSICS_FRAMES])

	if total_npc_tracked == 0:
		_fail("No Npc_* landmark/building roamers found under ChaosNpcs in Rural or Urban zones")
	if total_npc_moved == 0:
		_fail("No Npc_* landmark/building roamer visibly moved (>= %.2fm) across %d physics ticks" % [MIN_NPC_MOVE_M, MEASURE_PHYSICS_FRAMES])

	if total_ped_moved + total_npc_moved < MIN_MOVING_NPCS_REQUIRED:
		_fail(
			"Expected at least %d moving NPCs total, observed %d (path=%d, landmark=%d)"
			% [MIN_MOVING_NPCS_REQUIRED, total_ped_moved + total_npc_moved, total_ped_moved, total_npc_moved]
		)

	if _failures.is_empty():
		print(
			"PASS: test_traversal verified road traffic (tracked=%d moved=%d max=%.2fm), path peds (tracked=%d moved=%d max=%.2fm), landmark roamers (tracked=%d moved=%d max=%.2fm)"
			% [
				total_traffic_tracked,
				total_traffic_moved,
				maxf(float(rural["traffic_max_m"]), float(urban["traffic_max_m"])),
				total_ped_tracked,
				total_ped_moved,
				maxf(float(rural["ped_max_m"]), float(urban["ped_max_m"])),
				total_npc_tracked,
				total_npc_moved,
				maxf(float(rural["npc_max_m"]), float(urban["npc_max_m"])),
			]
		)

	_finish(game_root)


func _finish(game_root: Node3D) -> void:
	game_root.queue_free()
	for _i in range(EXIT_DRAIN_FRAMES):
		await process_frame
	if _failures.is_empty():
		quit(0)
	else:
		push_error("test_traversal failed with %d error(s)" % _failures.size())
		quit(1)
