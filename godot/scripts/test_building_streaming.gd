## Headless SceneTree test validating dynamic per-floor building interior streaming in main.tscn.
## Asserts bounded loaded floors/lights, dynamic Floor_00+ mounting under InteriorMount across Urban,
## Megalopolis, and SkylineTower_01, vertical sliding floor window inside tall towers, and full
## ref-counted unloading/scene cache reclamation when teleporting away to Frontier.
extends SceneTree

const MAIN_SCENE_PATH: String = "res://scenes/main.tscn"
const CATALOG_SCENES_PREFIX_RES: String = "res://scenes/catalog/"
const MAX_ACTIVE_FLOORS: int = 28
const MAX_ACTIVE_INTERIOR_LIGHTS: int = 8
const INITIAL_WARMUP_FRAMES: int = 12
const STREAM_SETTLE_FRAMES: int = 36
const UNLOAD_SETTLE_FRAMES: int = 60
const TOWER_VERTICAL_ELEVATE_FLOOR_IDX: int = 6
const FRONTIER_FAR_XZ: Vector2 = Vector2(-1450.0, -450.0)
const EXIT_DRAIN_FRAMES: int = 2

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

	if not game.has_method("get_building_stream_stats"):
		_fail("FrizzyFoeGame is missing get_building_stream_stats()")
		game.queue_free()
		await _finish()
		return

	if not game.has_method("debug_teleport_to_xz"):
		_fail("FrizzyFoeGame is missing debug_teleport_to_xz()")
		game.queue_free()
		await _finish()
		return

	var init_stats: Dictionary = _get_stats(game)
	print("STREAM_INIT: %s" % str(init_stats))
	_assert_stat_bounds(init_stats, "initial_spawn")
	if int(init_stats.get("registered_buildings", 0)) <= 0:
		_fail("initial_spawn: expected registered_buildings > 0, got %s" % str(init_stats))
	if int(init_stats.get("total_realized_floors", 0)) <= 0:
		_fail("initial_spawn: expected total_realized_floors > 0, got %s" % str(init_stats))

	var urban_bldg: Node3D = _find_streamable_building(game, "IslandWorld/Districts/UrbanCityBlocks", "urban_midrise_")
	var mega_bldg: Node3D = _find_streamable_building(game, "IslandWorld/Districts/MegalopolisCityBlocks", "mega_block_")
	var skyline_bldg: Node3D = _find_skyline_tower(game, "SkylineTower_01")

	if urban_bldg == null:
		_fail("Could not find streamable urban_midrise_* under IslandWorld/Districts/UrbanCityBlocks")
	if mega_bldg == null:
		_fail("Could not find streamable mega_block_* under IslandWorld/Districts/MegalopolisCityBlocks")
	if skyline_bldg == null:
		_fail("Could not find streamable SkylineTower_01 under IslandWorld/MegalopolisSkyline")

	# 1. Verify distant districts are NOT loaded at initial spawn (unless spawn is right next to them).
	if urban_bldg != null:
		var u_mount: Node = urban_bldg.get_node_or_null("InteriorMount")
		var u_pos: Vector3 = urban_bldg.global_position
		if u_pos.length() > 120.0 and u_mount != null and u_mount.get_child_count() > 0:
			_fail("initial_spawn: distant Urban building '%s' unexpectedly has %d mounted floor(s)" % [urban_bldg.name, u_mount.get_child_count()])
	if skyline_bldg != null:
		var s_mount: Node = skyline_bldg.get_node_or_null("InteriorMount")
		if s_mount != null and s_mount.get_child_count() > 0:
			_fail("initial_spawn: distant SkylineTower_01 unexpectedly has %d mounted floor(s)" % s_mount.get_child_count())

	# 2. Teleport to Urban midrise and verify dynamic Floor_00+ mounting with active InteriorCollision.
	if urban_bldg != null:
		await _verify_ground_arrival(game, urban_bldg, "urban_midrise")

	# 3. Teleport to Megalopolis block tower and verify mounting.
	if mega_bldg != null:
		await _verify_ground_arrival(game, mega_bldg, "mega_block")

	# 4. Teleport to SkylineTower_01, verify ground floors mount, then elevate vertically to test sliding window.
	if skyline_bldg != null:
		await _verify_ground_arrival(game, skyline_bldg, "skyline_ground")
		await _verify_vertical_window(game, skyline_bldg)

	# 5. Record peak cache/loaded counts before fleeing to Frontier.
	var peak_stats: Dictionary = _get_stats(game)
	print("STREAM_PEAK_NEAR_SKYLINE: %s" % str(peak_stats))

	# 6. Teleport far away to Frontier and verify complete unloading + cache refcount reclamation.
	var far_xz: Vector2 = _pick_far_point(game, FRONTIER_FAR_XZ)
	game.call("debug_teleport_to_xz", far_xz.x, far_xz.y)
	await _pump_frames(UNLOAD_SETTLE_FRAMES)

	var far_stats: Dictionary = _get_stats(game)
	print("STREAM_FRONTIER_UNLOADED: %s (far_xz=%s)" % [str(far_stats), str(far_xz)])
	_assert_stat_bounds(far_stats, "frontier_unloaded")

	for pair in [
		["urban_midrise", urban_bldg],
		["mega_block", mega_bldg],
		["skyline_tower_01", skyline_bldg],
	]:
		var tag: String = String(pair[0])
		var bldg: Node3D = pair[1] as Node3D
		if bldg == null:
			continue
		var mount: Node = bldg.get_node_or_null("InteriorMount")
		if mount != null and mount.get_child_count() > 0:
			_fail("frontier_unloaded: %s ('%s') still has %d mounted floor(s)" % [tag, bldg.name, mount.get_child_count()])

	if int(far_stats.get("loaded_floors", 0)) >= int(peak_stats.get("loaded_floors", 0)) and int(peak_stats.get("loaded_floors", 0)) > 0:
		_fail("frontier_unloaded: loaded_floors did not drop (%d -> %d)" % [int(peak_stats.get("loaded_floors", 0)), int(far_stats.get("loaded_floors", 0))])
	if int(far_stats.get("cached_floor_scenes", 0)) >= int(peak_stats.get("cached_floor_scenes", 0)) and int(peak_stats.get("cached_floor_scenes", 0)) > 0:
		_fail("frontier_unloaded: cached_floor_scenes did not reclaim (%d -> %d)" % [int(peak_stats.get("cached_floor_scenes", 0)), int(far_stats.get("cached_floor_scenes", 0))])

	# Ensure zero leftover loaded floors when truly far from all registered buildings.
	if int(far_stats.get("loaded_buildings", 0)) != 0:
		_fail("frontier_unloaded: expected loaded_buildings==0 at %s, got %d" % [str(far_xz), int(far_stats.get("loaded_buildings", 0))])
	if int(far_stats.get("cached_floor_scenes", 0)) != 0:
		_fail("frontier_unloaded: expected cached_floor_scenes==0 when loaded_buildings==0, got %d" % int(far_stats.get("cached_floor_scenes", 0)))

	game.queue_free()
	await _pump_frames(EXIT_DRAIN_FRAMES)

	if _failures.is_empty():
		print("PASS: test_building_streaming (registered=%d realized_floors=%d peak_floors=%d far_floors=%d failures=0)" % [
			int(init_stats.get("registered_buildings", 0)),
			int(init_stats.get("total_realized_floors", 0)),
			int(peak_stats.get("loaded_floors", 0)),
			int(far_stats.get("loaded_floors", 0)),
		])
	else:
		push_error("FAIL: test_building_streaming (failures=%d)" % _failures.size())

	await _finish()


func _verify_ground_arrival(game: Node, bldg: Node3D, tag: String) -> void:
	var bpos: Vector3 = bldg.global_position
	var front_dir: Vector3 = (bldg.global_transform.basis.z).normalized()
	var arrive_xz: Vector2 = Vector2(bpos.x + front_dir.x * 16.0, bpos.z + front_dir.z * 16.0)
	game.call("debug_teleport_to_xz", arrive_xz.x, arrive_xz.y)
	await _pump_frames(STREAM_SETTLE_FRAMES)

	var stats: Dictionary = _get_stats(game)
	print("STREAM_%s: stats=%s" % [tag.to_upper(), str(stats)])
	_assert_stat_bounds(stats, tag)

	var mount: Node = bldg.get_node_or_null("InteriorMount")
	if mount == null:
		_fail("%s: missing InteriorMount on '%s'" % [tag, bldg.name])
		return
	var floor_00: Node = mount.get_node_or_null("Floor_00")
	if floor_00 == null:
		_fail("%s: expected Floor_00 mounted under %s/InteriorMount (children=%s)" % [tag, bldg.name, str(_child_names(mount))])
		return

	var arch_node: Node = floor_00.get_node_or_null("Architecture")
	if arch_node == null or not (arch_node is Node3D):
		_fail("%s: Floor_00 missing Architecture container Node3D on '%s'" % [tag, bldg.name])
		return
	var arch_mesh: Node = arch_node.get_node_or_null("ArchMesh")
	if arch_mesh == null or not (arch_mesh is MeshInstance3D):
		_fail("%s: Floor_00 missing Architecture/ArchMesh MeshInstance3D on '%s'" % [tag, bldg.name])
	var col_body: Node = arch_node.get_node_or_null("InteriorCollision")
	if col_body == null or not (col_body is StaticBody3D):
		_fail("%s: Floor_00 missing active Architecture/InteriorCollision StaticBody3D on '%s'" % [tag, bldg.name])
		return
	if col_body.get_child_count() <= 0:
		_fail("%s: Floor_00 Architecture/InteriorCollision has 0 CollisionShape3D children on '%s'" % [tag, bldg.name])
	for col_child in col_body.get_children():
		if String(col_child.name).begins_with("FurnCol_"):
			_fail("%s: Floor_00 Architecture/InteriorCollision contains forbidden furniture collider '%s' on '%s'" % [tag, col_child.name, bldg.name])

	var objects_node: Node = floor_00.get_node_or_null("Objects")
	if objects_node == null or not (objects_node is Node3D):
		_fail("%s: Floor_00 missing Objects container Node3D on '%s'" % [tag, bldg.name])
		return
	var catalog_instances: int = 0
	for obj_child in objects_node.get_children():
		if obj_child is Node3D and String(obj_child.scene_file_path).begins_with(CATALOG_SCENES_PREFIX_RES):
			catalog_instances += 1
	if catalog_instances < 1:
		_fail("%s: Floor_00 Objects has %d instanced catalogue .tscn children (expected >= 1) on '%s'" % [tag, catalog_instances, bldg.name])


func _verify_vertical_window(game: Node, tower: Node3D) -> void:
	if not game.has_method("debug_teleport_to_xyz"):
		_fail("skyline_vertical: FrizzyFoeGame is missing debug_teleport_to_xyz(x, y, z) helper")
		return

	var heights: PackedFloat32Array = tower.get_meta("floor_heights_m", PackedFloat32Array()) as PackedFloat32Array
	var floor_count: int = int(tower.get_meta("floor_count", 0))
	if floor_count < 8 or heights.size() != floor_count:
		_fail("skyline_vertical: unexpected floor_count=%d heights_len=%d on SkylineTower_01" % [floor_count, heights.size()])
		return

	var target_floor: int = mini(TOWER_VERTICAL_ELEVATE_FLOOR_IDX, floor_count - 2)
	var tpos: Vector3 = tower.global_position
	var target_y: float = tpos.y + heights[target_floor] + 1.0
	var mount: Node = tower.get_node_or_null("InteriorMount")
	var low_before: PackedStringArray = _child_names(mount) if mount != null else PackedStringArray()

	game.call("debug_teleport_to_xyz", tpos.x, target_y, tpos.z)
	await _pump_frames(STREAM_SETTLE_FRAMES)

	var stats: Dictionary = _get_stats(game)
	var high_after: PackedStringArray = _child_names(mount) if mount != null else PackedStringArray()
	print("STREAM_SKYLINE_VERTICAL: target_floor=%d y=%.2f before=%s after=%s stats=%s" % [
		target_floor,
		target_y,
		str(low_before),
		str(high_after),
		str(stats),
	])
	_assert_stat_bounds(stats, "skyline_vertical")

	var expected_name: String = "Floor_%02d" % target_floor
	var elevated_floor: Node = mount.get_node_or_null(expected_name) if mount != null else null
	if elevated_floor == null:
		_fail("skyline_vertical: expected '%s' mounted after elevating to y=%.2f (mounted=%s)" % [expected_name, target_y, str(high_after)])
	else:
		var elev_objects: Node = elevated_floor.get_node_or_null("Objects")
		if elev_objects == null or elev_objects.get_child_count() <= 0:
			_fail("skyline_vertical: %s missing populated Objects container" % expected_name)
	if mount != null and target_floor >= 5 and mount.get_node_or_null("Floor_00") != null:
		_fail("skyline_vertical: expected distant Floor_00 to unload when player is on Floor_%02d (mounted=%s)" % [target_floor, str(high_after)])


func _assert_stat_bounds(stats: Dictionary, tag: String) -> void:
	var loaded_floors: int = int(stats.get("loaded_floors", -1))
	var active_lights: int = int(stats.get("active_interior_lights", -1))
	if loaded_floors < 0 or loaded_floors > MAX_ACTIVE_FLOORS:
		_fail("%s: loaded_floors=%d violates bound [0, %d]" % [tag, loaded_floors, MAX_ACTIVE_FLOORS])
	if active_lights < 0 or active_lights > MAX_ACTIVE_INTERIOR_LIGHTS:
		_fail("%s: active_interior_lights=%d violates bound [0, %d]" % [tag, active_lights, MAX_ACTIVE_INTERIOR_LIGHTS])


func _get_stats(game: Node) -> Dictionary:
	var raw: Variant = game.call("get_building_stream_stats")
	if raw is Dictionary:
		return raw as Dictionary
	_fail("get_building_stream_stats() did not return Dictionary")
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
	# Fallback search by slug in case parent container differs.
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
	print("STREAM_FAR_CANDIDATE: xz=%s min_edge_dist_m=%.1f checked_buildings=%d" % [str(best_xz), best_dist, bldgs.size()])
	return best_xz


func _collect_registered_buildings(node: Node, out: Array[Node3D]) -> void:
	if node is Node3D and node.has_meta("floor_scene_paths"):
		out.append(node as Node3D)
		return
	for child in node.get_children():
		_collect_registered_buildings(child, out)


func _child_names(node: Node) -> PackedStringArray:
	var names: PackedStringArray = PackedStringArray()
	for child in node.get_children():
		names.append(String(child.name))
	return names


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
