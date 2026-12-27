## Headless Jolt physics verification for world dressing, rail bridges, seawalls/boardwalks, prefabs, and finite positive collider invariants.
extends SceneTree

const MAIN_SCENE := preload("res://scenes/main.tscn")

const SETTLE_PHYSICS_FRAMES: int = 10
const EXIT_DRAIN_FRAMES: int = 3
const MAX_RAY_BYPASS_STEPS: int = 16
const DECK_HIT_TOLERANCE_M: float = 0.45
const PROMENADE_HIT_TOLERANCE_M: float = 0.45
const GAZEBO_FLOOR_LOCAL_Y_M: float = 0.58
const GAZEBO_BLOCKING_CUBE_Y_M: float = 2.0
const DOCK_DECK_TOP_LOCAL_Y_M: float = 0.755
const CAMP_DECK_TOP_LOCAL_Y_M: float = 0.33
const FOUNTAIN_TOP_LOCAL_Y_M: float = 2.90
const RAIL_DECK_MIN_WIDTH_M: float = 4.5
const RAIL_DECK_MAX_WIDTH_M: float = 6.0
const LAND_RAIL_SAMPLE_COUNT: int = 5
const CROSSING_MAX_COL_HEIGHT_M: float = 0.40
const CROSSING_DECK_MIN_LEN_M: float = 8.0

const REQUIRED_DRESSING_COLLIDER_PREFIXES: Array[String] = [
	"Pines_",
	"Oaks_",
	"PineGroves_",
	"OakGroves_",
	"Boulders_",
	"HedgerowBelts_",
	"GardenTrellisBeds_",
	"OrchardRowClusters_",
	"WoodlandTimberCamps_",
	"ParkGazeboPavilions_",
	"PlazaKioskFountains_",
	"CoastalDriftwoodDocks_",
]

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


func _run_checks() -> void:
	var game_root: Node3D = MAIN_SCENE.instantiate() as Node3D
	if game_root == null:
		_fail("Failed to instantiate res://scenes/main.tscn as Node3D")
		quit(1)
		return
	root.add_child(game_root)

	for _i in range(SETTLE_PHYSICS_FRAMES):
		await physics_frame

	var island: Node3D = game_root.get_node_or_null("IslandWorld") as Node3D
	if island == null:
		_fail("Missing IslandWorld root node")
		_finish(game_root)
		return

	var space: PhysicsDirectSpaceState3D = game_root.get_world_3d().direct_space_state
	_verify_world_dressing_colliders(island, space)
	_verify_cross_bay_rail_bridge(island, space)
	_verify_land_rail_loops_and_grade_crossings(island, space)
	_verify_seawall_and_boardwalk(island, space)
	_verify_prefab_colliders(island)
	var checked_shapes: int = _verify_all_island_collision_shapes(island)

	if _failures.is_empty():
		print("PASS: test_world_collisions verified dressing, rail bridge, seawall/boardwalk, prefabs, and %d IslandWorld CollisionShape3D nodes" % checked_shapes)

	_finish(game_root)


func _verify_world_dressing_colliders(island: Node3D, space: PhysicsDirectSpaceState3D) -> void:
	var dressing: Node3D = island.get_node_or_null("WorldDressing") as Node3D
	if dressing == null:
		_fail("Missing IslandWorld/WorldDressing")
		return

	var solid_body_count: int = 0
	var prefix_counts: Dictionary = {}
	for prefix in REQUIRED_DRESSING_COLLIDER_PREFIXES:
		prefix_counts[prefix] = 0

	var gazebo_sample: Dictionary = {}
	var camp_sample: Dictionary = {}
	var fountain_sample: Dictionary = {}
	var dock_sample: Dictionary = {}

	for tile_node in dressing.get_children():
		var tile: Node3D = tile_node as Node3D
		if tile == null:
			continue
		var body: StaticBody3D = tile.get_node_or_null("SolidFillerBody") as StaticBody3D
		if body != null:
			solid_body_count += 1
			for child in body.get_children():
				var cname: String = String(child.name)
				for prefix in REQUIRED_DRESSING_COLLIDER_PREFIXES:
					if cname.begins_with(prefix):
						prefix_counts[prefix] = int(prefix_counts[prefix]) + 1
						break
		if body == null:
			continue
		if gazebo_sample.is_empty():
			gazebo_sample = _first_multimesh_sample(tile, body, "ParkGazeboPavilions")
		if camp_sample.is_empty():
			camp_sample = _first_multimesh_sample(tile, body, "WoodlandTimberCamps")
		if fountain_sample.is_empty():
			fountain_sample = _first_multimesh_sample(tile, body, "PlazaKioskFountains")
		if dock_sample.is_empty():
			dock_sample = _first_multimesh_sample(tile, body, "CoastalDriftwoodDocks")

	if solid_body_count == 0:
		_fail("No SolidFillerBody nodes found under IslandWorld/WorldDressing")
		return

	for prefix in REQUIRED_DRESSING_COLLIDER_PREFIXES:
		var count: int = int(prefix_counts[prefix])
		if count <= 0:
			_fail("SolidFillerBody missing colliders with prefix '%s'" % prefix)

	_verify_gazebo_interior_raycast(space, gazebo_sample)
	_verify_macro_structure_raycast(
		space,
		camp_sample,
		"WoodlandTimberCamp",
		Vector3(-0.55, 0.0, -1.55),
		CAMP_DECK_TOP_LOCAL_Y_M,
		2.0
	)
	_verify_macro_structure_raycast(
		space,
		fountain_sample,
		"PlazaKioskFountain",
		Vector3(0.0, 0.0, 0.0),
		FOUNTAIN_TOP_LOCAL_Y_M,
		4.0
	)
	_verify_macro_structure_raycast(
		space,
		dock_sample,
		"CoastalDriftwoodDock",
		Vector3(0.0, 0.0, 0.0),
		DOCK_DECK_TOP_LOCAL_Y_M,
		2.5
	)


func _first_multimesh_sample(tile: Node3D, body: StaticBody3D, mmi_name: String) -> Dictionary:
	var mmi: MultiMeshInstance3D = tile.get_node_or_null(mmi_name) as MultiMeshInstance3D
	if mmi == null or mmi.multimesh == null or mmi.multimesh.instance_count <= 0:
		return {}
	var local_xf: Transform3D = _read_multimesh_transform(mmi.multimesh, 0)
	var world_xf: Transform3D = mmi.global_transform * local_xf
	return {
		"world_xf": world_xf,
		"body_rid": body.get_rid(),
		"tile": String(tile.name),
	}


func _read_multimesh_transform(mm: MultiMesh, index: int) -> Transform3D:
	var stride: int = 16 if mm.use_custom_data else 12
	var buf: PackedFloat32Array = mm.buffer
	var base: int = index * stride
	if buf.size() >= base + 12:
		var bx: Vector3 = Vector3(buf[base + 0], buf[base + 4], buf[base + 8])
		var by: Vector3 = Vector3(buf[base + 1], buf[base + 5], buf[base + 9])
		var bz: Vector3 = Vector3(buf[base + 2], buf[base + 6], buf[base + 10])
		var origin: Vector3 = Vector3(buf[base + 3], buf[base + 7], buf[base + 11])
		return Transform3D(Basis(bx, by, bz), origin)
	return mm.get_instance_transform(index)


func _verify_gazebo_interior_raycast(space: PhysicsDirectSpaceState3D, sample: Dictionary) -> void:
	if sample.is_empty():
		_fail("No ParkGazeboPavilions instance found for doorway/interior raycast")
		return
	var xf: Transform3D = sample["world_xf"] as Transform3D
	var body_rid: RID = sample["body_rid"] as RID
	var scale_y: float = xf.basis.y.length()
	var center_start: Vector3 = xf * Vector3(0.0, 2.5, 0.0)
	var center_end: Vector3 = xf * Vector3(0.0, -0.5, 0.0)
	var hit: Dictionary = _raycast_for_body(space, body_rid, center_start, center_end)
	if hit.is_empty():
		_fail("ParkGazeboPavilion interior downward raycast missed SolidFillerBody in %s" % String(sample["tile"]))
		return
	var local_hit_y: float = (xf.affine_inverse() * (hit["position"] as Vector3)).y
	if local_hit_y > GAZEBO_BLOCKING_CUBE_Y_M:
		_fail("ParkGazeboPavilion interior hit blocking volume at local_y=%.2f (expected floor ~%.2f)" % [local_hit_y, GAZEBO_FLOOR_LOCAL_Y_M])
	elif absf(local_hit_y - GAZEBO_FLOOR_LOCAL_Y_M) > 0.35 / maxf(scale_y, 0.5):
		_fail("ParkGazeboPavilion floor mismatch: local_hit_y=%.2f expected~%.2f" % [local_hit_y, GAZEBO_FLOOR_LOCAL_Y_M])

	# Verify +Z doorway bay stays open below roof height.
	var door_start: Vector3 = xf * Vector3(0.0, 2.2, 2.15)
	var door_end: Vector3 = xf * Vector3(0.0, -0.3, 2.15)
	var door_hit: Dictionary = _raycast_for_body(space, body_rid, door_start, door_end)
	if door_hit.is_empty():
		_fail("ParkGazeboPavilion +Z doorway downward raycast missed floor/steps in %s" % String(sample["tile"]))
		return
	var door_local_y: float = (xf.affine_inverse() * (door_hit["position"] as Vector3)).y
	if door_local_y > 1.2:
		_fail("ParkGazeboPavilion +Z doorway appears blocked at local_y=%.2f" % door_local_y)


func _verify_macro_structure_raycast(
	space: PhysicsDirectSpaceState3D,
	sample: Dictionary,
	label: String,
	local_xz: Vector3,
	expected_local_y_m: float,
	probe_above_local_y_m: float
) -> void:
	if sample.is_empty():
		_fail("No %s instance found for downward raycast" % label)
		return
	var xf: Transform3D = sample["world_xf"] as Transform3D
	var body_rid: RID = sample["body_rid"] as RID
	var start: Vector3 = xf * Vector3(local_xz.x, expected_local_y_m + probe_above_local_y_m, local_xz.z)
	var end: Vector3 = xf * Vector3(local_xz.x, -1.0, local_xz.z)
	var hit: Dictionary = _raycast_for_body(space, body_rid, start, end)
	if hit.is_empty():
		_fail("%s downward raycast missed SolidFillerBody in %s" % [label, String(sample["tile"])])
		return
	var local_hit_y: float = (xf.affine_inverse() * (hit["position"] as Vector3)).y
	if absf(local_hit_y - expected_local_y_m) > 0.35:
		_fail("%s hit height mismatch in %s: local_y=%.2f expected~%.2f" % [label, String(sample["tile"]), local_hit_y, expected_local_y_m])


func _verify_cross_bay_rail_bridge(island: Node3D, space: PhysicsDirectSpaceState3D) -> void:
	var bridge: Node3D = island.get_node_or_null("Bridges/CrossBayRailBridge") as Node3D
	if bridge == null:
		_fail("Missing IslandWorld/Bridges/CrossBayRailBridge")
		return
	var body: StaticBody3D = bridge.get_node_or_null("BridgeCollision") as StaticBody3D
	if body == null:
		_fail("CrossBayRailBridge missing BridgeCollision StaticBody3D")
		return
	var deck_shapes: Array[CollisionShape3D] = []
	for child in body.get_children():
		var cs: CollisionShape3D = child as CollisionShape3D
		if cs != null and cs.shape is BoxShape3D:
			var bx: BoxShape3D = cs.shape as BoxShape3D
			if bx.size.x >= RAIL_DECK_MIN_WIDTH_M and bx.size.x <= RAIL_DECK_MAX_WIDTH_M:
				deck_shapes.append(cs)
	if deck_shapes.is_empty():
		_fail("CrossBayRailBridge BridgeCollision has zero deck CollisionShape3D slabs")
		return
	var mid_cs: CollisionShape3D = deck_shapes[deck_shapes.size() / 2]
	var mid_box: BoxShape3D = mid_cs.shape as BoxShape3D
	var top_pt: Vector3 = mid_cs.global_transform * Vector3(0.0, mid_box.size.y * 0.5, 0.0)
	var hit: Dictionary = _raycast_for_body(
		space,
		body.get_rid(),
		top_pt + Vector3(0.0, 5.0, 0.0),
		top_pt - Vector3(0.0, 5.0, 0.0)
	)
	if hit.is_empty():
		_fail("Downward raycast at CrossBayRailBridge midpoint %s missed BridgeCollision" % str(top_pt))
		return
	var hit_y: float = (hit["position"] as Vector3).y
	if absf(hit_y - top_pt.y) > DECK_HIT_TOLERANCE_M:
		_fail("CrossBayRailBridge midpoint height mismatch: hit_y=%.2f expected_y=%.2f" % [hit_y, top_pt.y])


func _verify_land_rail_loops_and_grade_crossings(island: Node3D, space: PhysicsDirectSpaceState3D) -> void:
	for rel_path in ["Rails/MainRailLoop", "Rails/MegalopolisRailLoop"]:
		var track: Node3D = island.get_node_or_null(rel_path) as Node3D
		if track == null:
			_fail("Missing IslandWorld/%s" % rel_path)
			continue
		var body: StaticBody3D = track.get_node_or_null("TrackCollision") as StaticBody3D
		if body == null:
			_fail("%s missing TrackCollision StaticBody3D" % rel_path)
			continue
		var boxes: Array[CollisionShape3D] = []
		for child in body.get_children():
			var cs: CollisionShape3D = child as CollisionShape3D
			if cs != null and cs.shape is BoxShape3D:
				boxes.append(cs)
		if boxes.is_empty():
			_fail("%s TrackCollision has zero BoxShape3D slabs" % rel_path)
			continue
		var count: int = boxes.size()
		for k in range(LAND_RAIL_SAMPLE_COUNT):
			var idx: int = mini(count - 1, int(round(float(k) * float(count - 1) / float(maxi(1, LAND_RAIL_SAMPLE_COUNT - 1)))))
			var cs: CollisionShape3D = boxes[idx]
			var bx: BoxShape3D = cs.shape as BoxShape3D
			var top_pt: Vector3 = cs.global_transform * Vector3(0.0, bx.size.y * 0.5, 0.0)
			var hit: Dictionary = _raycast_for_body(
				space,
				body.get_rid(),
				top_pt + Vector3(0.0, 5.0, 0.0),
				top_pt - Vector3(0.0, 5.0, 0.0)
			)
			if hit.is_empty():
				_fail("Downward raycast missed %s/TrackCollision sample %d (%s)" % [rel_path, idx, str(top_pt)])
				continue
			var hit_y: float = (hit["position"] as Vector3).y
			if absf(hit_y - top_pt.y) > DECK_HIT_TOLERANCE_M:
				_fail("%s/TrackCollision sample %d height mismatch: hit_y=%.2f expected_y=%.2f" % [rel_path, idx, hit_y, top_pt.y])

	var checked_crossings: int = 0
	for rel_path in ["Rails/MainRailLoop", "Rails/MegalopolisRailLoop", "Bridges/CrossBayRailBridge"]:
		var track: Node3D = island.get_node_or_null(rel_path) as Node3D
		if track == null:
			continue
		var crossings_root: Node3D = track.get_node_or_null("GradeCrossings") as Node3D
		if crossings_root == null:
			continue
		for child in crossings_root.get_children():
			var crossing: Node3D = child as Node3D
			if crossing == null:
				continue
			checked_crossings += 1
			var deck_found: bool = false
			var stack: Array[Node] = [crossing]
			while not stack.is_empty():
				var cur: Node = stack.pop_back()
				if cur is CollisionShape3D:
					var cs: CollisionShape3D = cur as CollisionShape3D
					if cs.shape is CylinderShape3D:
						var cyl: CylinderShape3D = cs.shape as CylinderShape3D
						if cyl.height > CROSSING_MAX_COL_HEIGHT_M:
							_fail("Grade crossing %s/%s has invisible pole CylinderShape3D height=%.2f" % [rel_path, String(crossing.name), cyl.height])
					elif cs.shape is BoxShape3D:
						var bx: BoxShape3D = cs.shape as BoxShape3D
						if bx.size.y > CROSSING_MAX_COL_HEIGHT_M:
							_fail("Grade crossing %s/%s has tall blocking BoxShape3D height=%.2f" % [rel_path, String(crossing.name), bx.size.y])
						elif bx.size.x >= 4.0 and bx.size.z >= CROSSING_DECK_MIN_LEN_M:
							deck_found = true
							var body: StaticBody3D = cs.get_parent() as StaticBody3D
							if body != null:
								var top_pt: Vector3 = cs.global_transform * Vector3(0.0, bx.size.y * 0.5, 0.0)
								var hit: Dictionary = _raycast_for_body(
									space,
									body.get_rid(),
									top_pt + Vector3(0.0, 4.0, 0.0),
									top_pt - Vector3(0.0, 4.0, 0.0)
								)
								if hit.is_empty():
									_fail("Downward raycast missed DeckCol on %s/%s" % [rel_path, String(crossing.name)])
				for sub in cur.get_children():
					stack.append(sub)
			if not deck_found:
				_fail("Grade crossing %s/%s missing flat DeckCol BoxShape3D" % [rel_path, String(crossing.name)])
	if checked_crossings == 0:
		_fail("Found zero GradeCrossings nodes across rail tracks")


func _verify_seawall_and_boardwalk(island: Node3D, space: PhysicsDirectSpaceState3D) -> void:
	for entry in [
		["Roads/UrbanSeawall", "SeawallCollision"],
		["Roads/UrbanBoardwalk", "BoardwalkCollision"],
	]:
		var rel_path: String = String(entry[0])
		var body_name: String = String(entry[1])
		var node: Node3D = island.get_node_or_null(rel_path) as Node3D
		if node == null:
			_fail("Missing IslandWorld/%s" % rel_path)
			continue
		var body: StaticBody3D = node.get_node_or_null(body_name) as StaticBody3D
		if body == null:
			_fail("%s missing %s StaticBody3D" % [rel_path, body_name])
			continue
		var shapes: Array[CollisionShape3D] = []
		for child in body.get_children():
			var cs: CollisionShape3D = child as CollisionShape3D
			if cs != null and cs.shape is BoxShape3D:
				shapes.append(cs)
		if shapes.is_empty():
			_fail("%s/%s has zero BoxShape3D colliders" % [rel_path, body_name])
			continue
		var sample_indices: Array[int] = [0, shapes.size() / 2, shapes.size() - 1]
		for idx in sample_indices:
			var cs: CollisionShape3D = shapes[idx]
			var bx: BoxShape3D = cs.shape as BoxShape3D
			var top_pt: Vector3 = cs.global_transform * Vector3(0.0, bx.size.y * 0.5, 0.0)
			var hit: Dictionary = _raycast_for_body(
				space,
				body.get_rid(),
				top_pt + Vector3(0.0, 4.0, 0.0),
				top_pt - Vector3(0.0, 4.0, 0.0)
			)
			if hit.is_empty():
				_fail("Downward raycast missed %s/%s[%d] at %s" % [rel_path, body_name, idx, str(top_pt)])
				continue
			var hit_y: float = (hit["position"] as Vector3).y
			if absf(hit_y - top_pt.y) > PROMENADE_HIT_TOLERANCE_M:
				_fail("%s/%s[%d] height mismatch: hit_y=%.2f expected_y=%.2f" % [rel_path, body_name, idx, hit_y, top_pt.y])


func _verify_prefab_colliders(island: Node3D) -> void:
	var stations_root: Node = island.get_node_or_null("RailStations")
	var station_canopy_count: int = 0
	if stations_root == null or stations_root.get_child_count() == 0:
		_fail("Missing IslandWorld/RailStations instances")
	else:
		for station in stations_root.get_children():
			var sname: String = String(station.name)
			if station.scene_file_path.ends_with("/rail_station_canopy.tscn") or sname.ends_with("_Canopy"):
				station_canopy_count += 1
				var count: int = _count_active_collision_shapes(station)
				if count < 3:
					_fail("RailStationCanopy '%s' expected posts + roof colliders (>=3), got %d" % [sname, count])
		if station_canopy_count == 0:
			_fail("Missing Station_*_Canopy instances under IslandWorld/RailStations")

	var tent_blue_count: int = 0
	var tent_yellow_count: int = 0
	var cafe_table_count: int = 0
	var cafe_umbrella_count: int = 0
	var cafe_stool_count: int = 0
	var stall_count: int = 0
	var picnic_count: int = 0

	var stack: Array[Node] = [island]
	while not stack.is_empty():
		var cur: Node = stack.pop_back()
		var sname: String = String(cur.name)
		var scene_path: String = cur.scene_file_path
		if scene_path.ends_with("/camp_tent_blue.tscn") or sname.begins_with("CampTentBlue"):
			tent_blue_count += 1
			if _count_active_collision_shapes(cur) <= 0:
				_fail("CampTentBlue '%s' missing active CollisionShape3D" % String(cur.get_path()))
		elif scene_path.ends_with("/camp_tent_yellow.tscn") or sname.begins_with("CampTentYellow"):
			tent_yellow_count += 1
			if _count_active_collision_shapes(cur) <= 0:
				_fail("CampTentYellow '%s' missing active CollisionShape3D" % String(cur.get_path()))
		elif scene_path.ends_with("/cafe_bistro_table.tscn"):
			cafe_table_count += 1
			var count: int = _count_active_collision_shapes(cur)
			if count < 3:
				_fail("CafeBistroTable '%s' expected compound colliders (>=3), got %d" % [String(cur.get_path()), count])
		elif scene_path.ends_with("/cafe_patio_umbrella.tscn"):
			cafe_umbrella_count += 1
			var count: int = _count_active_collision_shapes(cur)
			if count < 2:
				_fail("CafePatioUmbrella '%s' expected pole + canopy disc colliders (>=2), got %d" % [String(cur.get_path()), count])
		elif scene_path.ends_with("/cafe_stool.tscn"):
			cafe_stool_count += 1
			if _count_active_collision_shapes(cur) <= 0:
				_fail("CafeStool '%s' missing active CollisionShape3D" % String(cur.get_path()))
		elif scene_path.ends_with("/market_stall.tscn"):
			stall_count += 1
			var count: int = _count_active_collision_shapes(cur)
			if count < 6:
				_fail("MarketStall '%s' expected compound colliders (>=6), got %d" % [String(cur.get_path()), count])
		elif scene_path.ends_with("/picnic_table.tscn"):
			picnic_count += 1
			var count: int = _count_active_collision_shapes(cur)
			if count < 3:
				_fail("PicnicTable '%s' expected tabletop + flanking bench colliders (>=3), got %d" % [String(cur.get_path()), count])
		for child in cur.get_children():
			stack.append(child)

	if tent_blue_count == 0 or tent_yellow_count == 0:
		_fail("Expected CampTentBlue (%d) and CampTentYellow (%d) instances in IslandWorld" % [tent_blue_count, tent_yellow_count])
	if cafe_table_count == 0 or cafe_umbrella_count == 0 or cafe_stool_count == 0:
		_fail("Expected CafeBistroTable (%d), CafePatioUmbrella (%d), and CafeStool (%d) instances in IslandWorld" % [cafe_table_count, cafe_umbrella_count, cafe_stool_count])
	if stall_count == 0 or picnic_count == 0:
		_fail("Expected MarketStall (%d) and PicnicTable (%d) instances in IslandWorld" % [stall_count, picnic_count])


func _count_active_collision_shapes(root_node: Node) -> int:
	var count: int = 0
	var stack: Array[Node] = [root_node]
	while not stack.is_empty():
		var cur: Node = stack.pop_back()
		if cur is CollisionShape3D:
			var cs: CollisionShape3D = cur as CollisionShape3D
			if not cs.disabled and cs.shape != null:
				count += 1
		for child in cur.get_children():
			stack.append(child)
	return count


func _verify_all_island_collision_shapes(island: Node3D) -> int:
	var checked: int = 0
	var stack: Array[Node] = [island]
	while not stack.is_empty():
		var cur: Node = stack.pop_back()
		if cur is CollisionShape3D:
			checked += 1
			var cs: CollisionShape3D = cur as CollisionShape3D
			if not _is_transform_finite(cs.global_transform):
				_fail("Non-finite global_transform on %s" % String(cs.get_path()))
			if cs.shape != null and not _is_shape_valid(cs.shape):
				_fail("Zero/negative/non-finite dimensions on %s (%s)" % [String(cs.get_path()), cs.shape.get_class()])
		for child in cur.get_children():
			stack.append(child)
	if checked == 0:
		_fail("Found zero CollisionShape3D nodes under IslandWorld")
	return checked


func _is_transform_finite(xf: Transform3D) -> bool:
	return (
		xf.origin.is_finite()
		and xf.basis.x.is_finite()
		and xf.basis.y.is_finite()
		and xf.basis.z.is_finite()
	)


func _is_shape_valid(shape: Shape3D) -> bool:
	if shape is BoxShape3D:
		var s: Vector3 = (shape as BoxShape3D).size
		return s.is_finite() and s.x > 0.0 and s.y > 0.0 and s.z > 0.0
	if shape is CylinderShape3D:
		var c: CylinderShape3D = shape as CylinderShape3D
		return is_finite(c.radius) and is_finite(c.height) and c.radius > 0.0 and c.height > 0.0
	if shape is SphereShape3D:
		var r: float = (shape as SphereShape3D).radius
		return is_finite(r) and r > 0.0
	if shape is CapsuleShape3D:
		var cap: CapsuleShape3D = shape as CapsuleShape3D
		return is_finite(cap.radius) and is_finite(cap.height) and cap.radius > 0.0 and cap.height > 0.0
	if shape is HeightMapShape3D:
		var hm: HeightMapShape3D = shape as HeightMapShape3D
		return hm.map_width > 0 and hm.map_depth > 0 and hm.map_data.size() == hm.map_width * hm.map_depth
	return true


func _raycast_for_body(
	space: PhysicsDirectSpaceState3D,
	target_rid: RID,
	from_pos: Vector3,
	to_pos: Vector3
) -> Dictionary:
	var exclude: Array[RID] = []
	for _attempt in range(MAX_RAY_BYPASS_STEPS):
		var query: PhysicsRayQueryParameters3D = PhysicsRayQueryParameters3D.create(from_pos, to_pos, 1, exclude)
		var hit: Dictionary = space.intersect_ray(query)
		if hit.is_empty():
			return {}
		var rid: RID = hit["rid"] as RID
		if rid == target_rid:
			return hit
		exclude.append(rid)
	return {}


func _finish(game_root: Node3D) -> void:
	game_root.queue_free()
	for _i in range(EXIT_DRAIN_FRAMES):
		await process_frame
	if _failures.is_empty():
		quit(0)
	else:
		push_error("test_world_collisions failed with %d error(s)" % _failures.size())
		quit(1)
