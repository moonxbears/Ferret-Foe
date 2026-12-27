## Headless SceneTree test validating all 12 baked caves/secret areas, dynamic interior streaming,
## Jolt floor & ceiling collision inside caves, discovery + relic pickup state updates, and full
## ref-counted unload reclamation when teleporting far away.
extends SceneTree

const MAIN_SCENE_PATH: String = "res://scenes/main.tscn"
const EXPECTED_SECRET_COUNT: int = 12
const MAX_ACTIVE_CAVES: int = 3
const MAX_ACTIVE_CAVE_LIGHTS: int = 8
const INITIAL_WARMUP_FRAMES: int = 12
const STREAM_SETTLE_FRAMES: int = 24
const DISCOVERY_SETTLE_FRAMES: int = 12
const UNLOAD_SETTLE_FRAMES: int = 40
const EXIT_DRAIN_FRAMES: int = 2
const FAR_AWAY_XZ: Vector2 = Vector2(-1900.0, -980.0)
const CAVE_SYSTEM_INDICES: Array[int] = [0, 2, 5]
const SECRET_AREA_INDICES: Array[int] = [6, 8]
const RAY_FLOOR_SPAN_M: float = 12.0
const RAY_CEILING_SPAN_M: float = 16.0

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

	for method_name in [
		"get_cave_stream_stats",
		"get_secret_discovery_stats",
		"debug_teleport_to_secret",
		"debug_teleport_inside_secret",
		"debug_teleport_to_secret_relic",
		"debug_teleport_to_xz",
	]:
		if not game.has_method(method_name):
			_fail("FrizzyFoeGame is missing %s()" % method_name)
			game.queue_free()
			await _finish()
			return

	var caves_root: Node = game.get_node_or_null("IslandWorld/Caves")
	if caves_root == null:
		_fail("Missing baked node IslandWorld/Caves")
		game.queue_free()
		await _finish()
		return

	var cave_nodes: Array[Node3D] = []
	for child in caves_root.get_children():
		if child is Node3D and String(child.name).begins_with("Cave_"):
			cave_nodes.append(child as Node3D)

	if cave_nodes.size() != EXPECTED_SECRET_COUNT:
		_fail("Expected %d Cave_* nodes under IslandWorld/Caves, got %d" % [EXPECTED_SECRET_COUNT, cave_nodes.size()])

	var init_stream: Dictionary = _get_dict(game, "get_cave_stream_stats")
	var init_disc: Dictionary = _get_dict(game, "get_secret_discovery_stats")
	print("CAVE_INIT: stream=%s discovery=%s nodes=%d" % [str(init_stream), str(init_disc), cave_nodes.size()])
	_assert_stream_bounds(init_stream, "initial_spawn")

	if int(init_disc.get("total_secrets", 0)) != EXPECTED_SECRET_COUNT:
		_fail("Expected total_secrets == %d, got %s" % [EXPECTED_SECRET_COUNT, str(init_disc)])

	var space: PhysicsDirectSpaceState3D = (game as Node3D).get_world_3d().direct_space_state
	var checked_indices: Array[int] = []
	checked_indices.append_array(CAVE_SYSTEM_INDICES)
	checked_indices.append_array(SECRET_AREA_INDICES)

	var expected_discovered: int = int(init_disc.get("discovered_count", 0))
	var expected_relics: int = int(init_disc.get("relics_found_count", 0))

	for idx in checked_indices:
		var cave_node: Node3D = _find_cave_node_by_id(cave_nodes, idx)
		if cave_node == null:
			_fail("Missing Cave_* node with meta secret_site_id=%d" % idx)
			continue

		var tag: String = "secret_%d_%s" % [idx, String(cave_node.name)]
		var ok_ext: bool = bool(game.call("debug_teleport_to_secret", idx))
		if not ok_ext:
			_fail("%s: debug_teleport_to_secret(%d) returned false" % [tag, idx])
			continue
		await _pump_frames(STREAM_SETTLE_FRAMES)

		var stream_stats: Dictionary = _get_dict(game, "get_cave_stream_stats")
		_assert_stream_bounds(stream_stats, tag)
		if int(stream_stats.get("loaded_caves", 0)) <= 0:
			_fail("%s: expected loaded_caves > 0 near entrance, got %s" % [tag, str(stream_stats)])

		var mount: Node = cave_node.get_node_or_null("InteriorMount")
		if mount == null or mount.get_child_count() <= 0:
			_fail("%s: expected InteriorMount to have mounted interior geometry" % tag)
			continue

		# Move inside the chamber to verify Jolt floor & ceiling collision + discovery.
		var ok_in: bool = bool(game.call("debug_teleport_inside_secret", idx))
		if not ok_in:
			_fail("%s: debug_teleport_inside_secret(%d) returned false" % [tag, idx])
			continue
		await _pump_frames(DISCOVERY_SETTLE_FRAMES)

		var fstate: Dictionary = _get_dict(game, "debug_ferret_state")
		var fpos: Vector3 = fstate.get("pos", Vector3.ZERO) as Vector3
		_verify_floor_and_ceiling(space, fpos, tag)

		var disc_after_in: Dictionary = _get_dict(game, "get_secret_discovery_stats")
		expected_discovered += 1
		if int(disc_after_in.get("discovered_count", 0)) < expected_discovered:
			_fail("%s: expected discovered_count >= %d after entering, got %s" % [tag, expected_discovered, str(disc_after_in)])
		expected_discovered = int(disc_after_in.get("discovered_count", expected_discovered))

		# Move onto the relic pedestal and verify pickup + hidden visual.
		var ok_relic: bool = bool(game.call("debug_teleport_to_secret_relic", idx))
		if not ok_relic:
			_fail("%s: debug_teleport_to_secret_relic(%d) returned false" % [tag, idx])
			continue
		await _pump_frames(DISCOVERY_SETTLE_FRAMES)

		var disc_after_relic: Dictionary = _get_dict(game, "get_secret_discovery_stats")
		expected_relics += 1
		if int(disc_after_relic.get("relics_found_count", 0)) < expected_relics:
			_fail("%s: expected relics_found_count >= %d after pickup, got %s" % [tag, expected_relics, str(disc_after_relic)])
		expected_relics = int(disc_after_relic.get("relics_found_count", expected_relics))

		var relic_node: Node3D = mount.find_child("SecretRelic", true, false) as Node3D
		if relic_node == null:
			_fail("%s: could not find SecretRelic under InteriorMount" % tag)
		elif relic_node.visible:
			_fail("%s: SecretRelic should be hidden after pickup" % tag)

		print("CAVE_OK: %s stream=%s disc=%s" % [tag, str(stream_stats), str(disc_after_relic)])

	# Teleport far away from all caves and confirm full ref-counted scene cache reclamation.
	game.call("debug_teleport_to_xz", FAR_AWAY_XZ.x, FAR_AWAY_XZ.y)
	await _pump_frames(UNLOAD_SETTLE_FRAMES)

	var far_stats: Dictionary = _get_dict(game, "get_cave_stream_stats")
	print("CAVE_FAR_UNLOADED: %s" % str(far_stats))
	_assert_stream_bounds(far_stats, "far_unloaded")
	if int(far_stats.get("loaded_caves", -1)) != 0:
		_fail("far_unloaded: expected loaded_caves == 0, got %s" % str(far_stats))
	if int(far_stats.get("cached_scenes", -1)) != 0:
		_fail("far_unloaded: expected cached_scenes == 0, got %s" % str(far_stats))

	var final_disc: Dictionary = _get_dict(game, "get_secret_discovery_stats")
	game.queue_free()
	await _pump_frames(EXIT_DRAIN_FRAMES)

	if _failures.is_empty():
		print("PASS: test_caves_and_secrets (caves=%d discovered=%d relics=%d far_loaded=%d far_cached=%d failures=0)" % [
			cave_nodes.size(),
			int(final_disc.get("discovered_count", 0)),
			int(final_disc.get("relics_found_count", 0)),
			int(far_stats.get("loaded_caves", -1)),
			int(far_stats.get("cached_scenes", -1)),
		])
	else:
		push_error("FAIL: test_caves_and_secrets (failures=%d)" % _failures.size())

	await _finish()


func _verify_floor_and_ceiling(space: PhysicsDirectSpaceState3D, pos: Vector3, tag: String) -> void:
	var floor_q: PhysicsRayQueryParameters3D = PhysicsRayQueryParameters3D.create(
		pos + Vector3(0.0, 1.0, 0.0),
		pos - Vector3(0.0, RAY_FLOOR_SPAN_M, 0.0),
		1
	)
	var floor_hit: Dictionary = space.intersect_ray(floor_q)
	if floor_hit.is_empty():
		_fail("%s: downward floor raycast missed inside cave at %s" % [tag, str(pos)])

	var ceil_q: PhysicsRayQueryParameters3D = PhysicsRayQueryParameters3D.create(
		pos + Vector3(0.0, 0.4, 0.0),
		pos + Vector3(0.0, RAY_CEILING_SPAN_M, 0.0),
		1
	)
	var ceil_hit: Dictionary = space.intersect_ray(ceil_q)
	if ceil_hit.is_empty():
		_fail("%s: upward ceiling raycast missed inside cave at %s" % [tag, str(pos)])


func _assert_stream_bounds(stats: Dictionary, tag: String) -> void:
	var loaded: int = int(stats.get("loaded_caves", -1))
	var lights: int = int(stats.get("active_cave_lights", -1))
	if loaded < 0 or loaded > MAX_ACTIVE_CAVES:
		_fail("%s: loaded_caves=%d violates bound [0, %d]" % [tag, loaded, MAX_ACTIVE_CAVES])
	if lights < 0 or lights > MAX_ACTIVE_CAVE_LIGHTS:
		_fail("%s: active_cave_lights=%d violates bound [0, %d]" % [tag, lights, MAX_ACTIVE_CAVE_LIGHTS])


func _find_cave_node_by_id(nodes: Array[Node3D], target_id: int) -> Node3D:
	for node in nodes:
		if node.has_meta("secret_site_id") and int(node.get_meta("secret_site_id")) == target_id:
			return node
	return null


func _get_dict(target: Node, method_name: String) -> Dictionary:
	var raw: Variant = target.call(method_name)
	if raw is Dictionary:
		return raw as Dictionary
	_fail("%s() did not return Dictionary" % method_name)
	return {}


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
