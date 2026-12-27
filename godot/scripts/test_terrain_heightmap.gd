## Headless verification check asserting static 400 m terrain tile HeightMapShape3D alignment, scale, perimeter skirts, axis orientation, and Jolt raycasts.
extends SceneTree

const MAIN_SCENE := preload("res://scenes/main.tscn")

const STATIC_TILE_SIZE_M: float = 400.0
const STATIC_TILE_RES: int = 64
const EXPECTED_GRID_DIM: int = STATIC_TILE_RES + 1
const EXPECTED_STEP_M: float = STATIC_TILE_SIZE_M / float(STATIC_TILE_RES)
const SKIRT_DEPTH_M: float = 2.5
const SETTLE_PHYSICS_FRAMES: int = 10
const RAY_HALF_SPAN_M: float = 80.0
const HEIGHT_TOLERANCE_M: float = 0.08
const MESH_TOLERANCE_M: float = 0.02
const MAX_RAY_BYPASS_STEPS: int = 12
const MIN_SLOPE_DELTA_M: float = 0.15
const EXIT_DRAIN_FRAMES: int = 3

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

	if game_root.get_node_or_null("TerrainChunks") != null:
		_fail("Legacy runtime TerrainChunks node should not exist under FrizzyFoeGame")

	var terrain_root: Node3D = game_root.get_node_or_null("IslandWorld/IslandTerrain") as Node3D
	if terrain_root == null:
		_fail("Missing baked node IslandWorld/IslandTerrain")
		_finish(game_root)
		return

	var ferret: CharacterBody3D = game_root.get_node_or_null("FerretPlayer") as CharacterBody3D
	if ferret == null:
		_fail("Missing FerretPlayer node after boot")
		_finish(game_root)
		return

	var fpos: Vector3 = ferret.global_position
	var tx: int = int(floor(fpos.x / STATIC_TILE_SIZE_M))
	var tz: int = int(floor(fpos.z / STATIC_TILE_SIZE_M))
	var tile_path: String = "IslandWorld/IslandTerrain/Tile_%d_%d" % [tx, tz]
	var tile: Node3D = game_root.get_node_or_null(tile_path) as Node3D
	if tile == null:
		_fail("Missing landing static tile %s for ferret at %s" % [tile_path, str(fpos)])
		_finish(game_root)
		return

	var body: StaticBody3D = tile.get_node_or_null("TerrainBody") as StaticBody3D
	var mesh_inst: MeshInstance3D = tile.get_node_or_null("TerrainMesh") as MeshInstance3D
	if body == null or mesh_inst == null:
		_fail("Landing tile %s missing TerrainBody or TerrainMesh" % tile_path)
		_finish(game_root)
		return

	var col_shape: CollisionShape3D = _find_collision_shape(body)
	if col_shape == null:
		_fail("TerrainBody missing CollisionShape3D in %s" % tile_path)
		_finish(game_root)
		return

	var hm: HeightMapShape3D = col_shape.shape as HeightMapShape3D
	if hm == null:
		_fail("TerrainBody CollisionShape3D is not a HeightMapShape3D in %s" % tile_path)
		_finish(game_root)
		return

	var width: int = hm.map_width
	var depth: int = hm.map_depth
	if width != EXPECTED_GRID_DIM or depth != EXPECTED_GRID_DIM:
		_fail("Expected static HeightMapShape3D %dx%d, got %dx%d" % [EXPECTED_GRID_DIM, EXPECTED_GRID_DIM, width, depth])

	var x0: float = float(tx) * STATIC_TILE_SIZE_M
	var z0: float = float(tz) * STATIC_TILE_SIZE_M
	var expected_center: Vector3 = Vector3(x0 + STATIC_TILE_SIZE_M * 0.5, 0.0, z0 + STATIC_TILE_SIZE_M * 0.5)
	if tile.position.distance_to(expected_center) > 0.01:
		_fail("Tile node position %s != expected center %s in %s" % [str(tile.position), str(expected_center), tile_path])
	if col_shape.position.length() > 0.01:
		_fail("HeightMapShape3D local position %s should be centered at origin in %s" % [str(col_shape.position), tile_path])

	var expected_scale: Vector3 = Vector3(EXPECTED_STEP_M, 1.0, EXPECTED_STEP_M)
	if col_shape.scale.distance_to(expected_scale) > 0.001:
		_fail("HeightMapShape3D scale %s != expected %s" % [str(col_shape.scale), str(expected_scale)])

	var map_data: PackedFloat32Array = hm.map_data
	if map_data.size() != width * depth:
		_fail("HeightMapShape3D map_data size %d != %d" % [map_data.size(), width * depth])
		_finish(game_root)
		return

	_verify_tile_mesh(mesh_inst, map_data, tile_path, x0, z0, width, depth)

	var space: PhysicsDirectSpaceState3D = game_root.get_world_3d().direct_space_state
	var body_rid: RID = body.get_rid()
	var sample_coords: Array[Vector2i] = [
		Vector2i(32, 32),
		Vector2i(6, 32),
		Vector2i(58, 32),
		Vector2i(32, 6),
		Vector2i(32, 58),
		Vector2i(10, 10),
		Vector2i(54, 10),
		Vector2i(10, 54),
		Vector2i(54, 54),
	]
	for cell in sample_coords:
		var wx: float = x0 + float(cell.x) * EXPECTED_STEP_M
		var wz: float = z0 + float(cell.y) * EXPECTED_STEP_M
		var expected_y: float = map_data[cell.x + cell.y * width]
		var hit: Dictionary = _raycast_for_body(space, body_rid, wx, wz, expected_y)
		if hit.is_empty():
			_fail("Raycast missed TerrainBody at (%d,%d) world=(%.2f,%.2f) expected_y=%.3f" % [cell.x, cell.y, wx, wz, expected_y])
			continue
		var hit_y: float = (hit["position"] as Vector3).y
		if absf(hit_y - expected_y) > HEIGHT_TOLERANCE_M:
			_fail("Raycast height mismatch at (%d,%d) world=(%.2f,%.2f): hit_y=%.3f expected_y=%.3f" % [cell.x, cell.y, wx, wz, hit_y, expected_y])

	# Verify ferret rests cleanly on landing tile ground.
	var ferret_ground_hit: Dictionary = _raycast_for_body(space, body_rid, fpos.x, fpos.z, fpos.y)
	if ferret_ground_hit.is_empty():
		_fail("Raycast below FerretPlayer at %s missed TerrainBody" % str(fpos))
	else:
		var ground_y: float = (ferret_ground_hit["position"] as Vector3).y
		var delta_y: float = fpos.y - ground_y
		if delta_y < -0.25 or delta_y > 4.0:
			_fail("FerretPlayer Y=%0.3f invalid relative to ground Y=%0.3f (delta=%0.3f)" % [fpos.y, ground_y, delta_y])

	# Verify at least one sloped Frontier tile (tx <= -3) matches mesh and Jolt raycasts.
	var sloped_tile_name: String = _verify_sloped_frontier_tile(terrain_root, space)
	if sloped_tile_name.is_empty():
		_fail("No sloped Frontier static tile verified under IslandWorld/IslandTerrain")

	if _failures.is_empty():
		print(
			"PASS: test_terrain_heightmap verified %s + sloped %s (%d raycasts, vertex parity, skirts, zero TerrainChunks)"
			% [tile_path, sloped_tile_name, sample_coords.size() + 2]
		)

	_finish(game_root)


func _find_collision_shape(body: StaticBody3D) -> CollisionShape3D:
	for child in body.get_children():
		if child is CollisionShape3D:
			return child as CollisionShape3D
	return null


func _verify_tile_mesh(
	mesh_inst: MeshInstance3D,
	map_data: PackedFloat32Array,
	tile_path: String,
	x0: float,
	z0: float,
	width: int,
	depth: int
) -> void:
	var arr_mesh: ArrayMesh = mesh_inst.mesh as ArrayMesh
	if arr_mesh == null or arr_mesh.get_surface_count() == 0:
		_fail("TerrainMesh missing ArrayMesh surface in %s" % tile_path)
		return
	var arrays: Array = arr_mesh.surface_get_arrays(0)
	var verts: PackedVector3Array = arrays[Mesh.ARRAY_VERTEX]
	var expected_vert_count: int = width * depth + 2 * width + 2 * depth
	if verts.size() != expected_vert_count:
		_fail("Expected skirted TerrainMesh with %d vertices, got %d in %s" % [expected_vert_count, verts.size(), tile_path])
		return
	var xform: Transform3D = mesh_inst.global_transform
	for iz in range(depth):
		for ix in range(width):
			var idx: int = ix + iz * width
			var v: Vector3 = xform * verts[idx]
			var ex: float = x0 + float(ix) * EXPECTED_STEP_M
			var ez: float = z0 + float(iz) * EXPECTED_STEP_M
			var ey: float = map_data[idx]
			if absf(v.x - ex) > MESH_TOLERANCE_M or absf(v.z - ez) > MESH_TOLERANCE_M or absf(v.y - ey) > MESH_TOLERANCE_M:
				_fail("Vertex/heightmap mismatch in %s at (%d,%d): world_mesh=%s expected=(%.3f,%.3f,%.3f)" % [tile_path, ix, iz, str(v), ex, ey, ez])
				return
	_verify_perimeter_skirts(verts, xform, width, depth)


func _verify_perimeter_skirts(verts: PackedVector3Array, xform: Transform3D, width: int, depth: int) -> void:
	var skirt_base: int = width * depth
	var south_top_base: int = (depth - 1) * width
	for ix in range(width):
		_check_skirt_vert(xform * verts[ix], xform * verts[skirt_base + ix], "north", ix)
		_check_skirt_vert(xform * verts[south_top_base + ix], xform * verts[skirt_base + width + ix], "south", ix)
	for iz in range(depth):
		_check_skirt_vert(xform * verts[iz * width], xform * verts[skirt_base + 2 * width + iz], "west", iz)
		_check_skirt_vert(xform * verts[iz * width + (width - 1)], xform * verts[skirt_base + 2 * width + depth + iz], "east", iz)


func _check_skirt_vert(top_v: Vector3, bot_v: Vector3, edge: String, idx: int) -> void:
	if absf(bot_v.x - top_v.x) > MESH_TOLERANCE_M or absf(bot_v.z - top_v.z) > MESH_TOLERANCE_M or absf((top_v.y - bot_v.y) - SKIRT_DEPTH_M) > MESH_TOLERANCE_M:
		_fail("Skirt vertex mismatch on %s[%d]: top=%s bot=%s expected_drop=%.2f" % [edge, idx, str(top_v), str(bot_v), SKIRT_DEPTH_M])


func _find_sloped_cell(map_data: PackedFloat32Array, width: int, depth: int) -> Vector2i:
	var best: Vector2i = Vector2i(-1, -1)
	var best_grad: float = 0.0
	for iz in range(1, depth - 1):
		for ix in range(1, width - 1):
			var dx: float = absf(map_data[(ix + 1) + iz * width] - map_data[(ix - 1) + iz * width])
			var dz: float = absf(map_data[ix + (iz + 1) * width] - map_data[ix + (iz - 1) * width])
			var grad: float = dx + dz
			if grad > best_grad and dx > MIN_SLOPE_DELTA_M and dz > MIN_SLOPE_DELTA_M:
				best_grad = grad
				best = Vector2i(ix, iz)
	return best


func _raycast_for_body(
	space: PhysicsDirectSpaceState3D,
	target_rid: RID,
	wx: float,
	wz: float,
	ref_y: float
) -> Dictionary:
	var exclude: Array[RID] = []
	for _attempt in range(MAX_RAY_BYPASS_STEPS):
		var query: PhysicsRayQueryParameters3D = PhysicsRayQueryParameters3D.create(
			Vector3(wx, ref_y + RAY_HALF_SPAN_M, wz),
			Vector3(wx, ref_y - RAY_HALF_SPAN_M, wz),
			1,
			exclude
		)
		var hit: Dictionary = space.intersect_ray(query)
		if hit.is_empty():
			return {}
		var rid: RID = hit["rid"] as RID
		if rid == target_rid:
			return hit
		exclude.append(rid)
	return {}


func _verify_sloped_frontier_tile(terrain_root: Node3D, space: PhysicsDirectSpaceState3D) -> String:
	var best_tile: Node3D = null
	var best_grad: float = 0.0
	var best_cell: Vector2i = Vector2i(-1, -1)
	var best_tx: int = 0
	var best_tz: int = 0

	for child in terrain_root.get_children():
		var parts: PackedStringArray = child.name.split("_")
		if parts.size() != 3 or parts[0] != "Tile":
			continue
		var tx: int = int(parts[1])
		var tz: int = int(parts[2])
		if tx > -3:
			continue
		var body: StaticBody3D = child.get_node_or_null("TerrainBody") as StaticBody3D
		if body == null:
			continue
		var col_shape: CollisionShape3D = _find_collision_shape(body)
		if col_shape == null or not (col_shape.shape is HeightMapShape3D):
			continue
		var hm: HeightMapShape3D = col_shape.shape as HeightMapShape3D
		if hm.map_width != EXPECTED_GRID_DIM or hm.map_depth != EXPECTED_GRID_DIM:
			_fail("Unexpected Frontier tile dimensions %dx%d on %s" % [hm.map_width, hm.map_depth, child.name])
			return ""
		var cell: Vector2i = _find_sloped_cell(hm.map_data, hm.map_width, hm.map_depth)
		if cell.x < 0:
			continue
		var dx: float = absf(hm.map_data[(cell.x + 1) + cell.y * hm.map_width] - hm.map_data[(cell.x - 1) + cell.y * hm.map_width])
		var dz: float = absf(hm.map_data[cell.x + (cell.y + 1) * hm.map_width] - hm.map_data[cell.x + (cell.y - 1) * hm.map_width])
		if dx + dz > best_grad:
			best_grad = dx + dz
			best_tile = child as Node3D
			best_cell = cell
			best_tx = tx
			best_tz = tz

	if best_tile == null:
		return ""

	var body: StaticBody3D = best_tile.get_node_or_null("TerrainBody") as StaticBody3D
	var mesh_inst: MeshInstance3D = best_tile.get_node_or_null("TerrainMesh") as MeshInstance3D
	var col_shape: CollisionShape3D = _find_collision_shape(body)
	var hm: HeightMapShape3D = col_shape.shape as HeightMapShape3D
	var x0: float = float(best_tx) * STATIC_TILE_SIZE_M
	var z0: float = float(best_tz) * STATIC_TILE_SIZE_M
	var expected_center: Vector3 = Vector3(x0 + STATIC_TILE_SIZE_M * 0.5, 0.0, z0 + STATIC_TILE_SIZE_M * 0.5)
	if best_tile.position.distance_to(expected_center) > 0.01:
		_fail("Frontier tile %s position %s != expected center %s" % [best_tile.name, str(best_tile.position), str(expected_center)])
	if col_shape.position.length() > 0.01:
		_fail("Frontier tile %s HeightMapShape3D local position %s should be centered at origin" % [best_tile.name, str(col_shape.position)])
	var expected_scale: Vector3 = Vector3(EXPECTED_STEP_M, 1.0, EXPECTED_STEP_M)
	if col_shape.scale.distance_to(expected_scale) > 0.001:
		_fail("Frontier tile %s scale %s != expected %s" % [best_tile.name, str(col_shape.scale), str(expected_scale)])
	_verify_tile_mesh(mesh_inst, hm.map_data, best_tile.name, x0, z0, hm.map_width, hm.map_depth)

	var wx: float = x0 + float(best_cell.x) * EXPECTED_STEP_M
	var wz: float = z0 + float(best_cell.y) * EXPECTED_STEP_M
	var expected_y: float = hm.map_data[best_cell.x + best_cell.y * hm.map_width]
	var hit: Dictionary = _raycast_for_body(space, body.get_rid(), wx, wz, expected_y)
	if hit.is_empty():
		_fail("Sloped Frontier tile %s raycast missed at (%d,%d)" % [best_tile.name, best_cell.x, best_cell.y])
	else:
		var hit_y: float = (hit["position"] as Vector3).y
		if absf(hit_y - expected_y) > HEIGHT_TOLERANCE_M:
			_fail("Sloped Frontier tile %s height mismatch: hit_y=%.3f expected_y=%.3f" % [best_tile.name, hit_y, expected_y])
	return best_tile.name


func _finish(game_root: Node3D) -> void:
	game_root.queue_free()
	for _i in range(EXIT_DRAIN_FRAMES):
		await process_frame
	if _failures.is_empty():
		quit(0)
	else:
		push_error("test_terrain_heightmap failed with %d error(s)" % _failures.size())
		quit(1)
