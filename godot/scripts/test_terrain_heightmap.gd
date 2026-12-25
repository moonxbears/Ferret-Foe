## Headless verification check asserting terrain HeightMapShape3D alignment, scale, axis orientation, and Jolt raycasts.
extends SceneTree

const MAIN_SCENE := preload("res://scenes/main.tscn")

const CHUNK_SIZE_M: float = 160.0
const EXPECTED_CHUNK_RES: int = 20
const EXPECTED_GRID_DIM: int = EXPECTED_CHUNK_RES + 1
const EXPECTED_STEP_M: float = CHUNK_SIZE_M / float(EXPECTED_CHUNK_RES)
const SETTLE_PHYSICS_FRAMES: int = 10
const MAX_STREAM_WAIT_FRAMES: int = 90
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

	var ferret: CharacterBody3D = game_root.get_node_or_null("FerretPlayer") as CharacterBody3D
	if ferret == null:
		_fail("Missing FerretPlayer node after boot")
		_finish(game_root)
		return

	var fpos: Vector3 = ferret.global_position
	var cx: int = int(floor(fpos.x / CHUNK_SIZE_M))
	var cz: int = int(floor(fpos.z / CHUNK_SIZE_M))
	var chunk_path: String = "TerrainChunks/Chunk_%d_%d" % [cx, cz]
	var chunk: Node3D = game_root.get_node_or_null(chunk_path) as Node3D
	if chunk == null:
		_fail("Missing landing chunk node %s for ferret at %s" % [chunk_path, str(fpos)])
		_finish(game_root)
		return

	var body: StaticBody3D = chunk.get_node_or_null("TerrainBody") as StaticBody3D
	var mesh_inst: MeshInstance3D = chunk.get_node_or_null("TerrainMesh") as MeshInstance3D
	if body == null or mesh_inst == null:
		_fail("Landing chunk %s missing TerrainBody or TerrainMesh" % chunk_path)
		_finish(game_root)
		return

	var col_shape: CollisionShape3D = null
	for child in body.get_children():
		if child is CollisionShape3D:
			col_shape = child as CollisionShape3D
			break
	if col_shape == null:
		_fail("TerrainBody missing CollisionShape3D in %s" % chunk_path)
		_finish(game_root)
		return

	var hm: HeightMapShape3D = col_shape.shape as HeightMapShape3D
	if hm == null:
		_fail("TerrainBody CollisionShape3D is not a HeightMapShape3D in %s" % chunk_path)
		_finish(game_root)
		return

	var width: int = hm.map_width
	var depth: int = hm.map_depth
	if width != EXPECTED_GRID_DIM or depth != EXPECTED_GRID_DIM:
		_fail("Expected HeightMapShape3D %dx%d, got %dx%d" % [EXPECTED_GRID_DIM, EXPECTED_GRID_DIM, width, depth])

	var x0: float = float(cx) * CHUNK_SIZE_M
	var z0: float = float(cz) * CHUNK_SIZE_M
	var expected_center: Vector3 = Vector3(x0 + CHUNK_SIZE_M * 0.5, 0.0, z0 + CHUNK_SIZE_M * 0.5)
	if col_shape.position.distance_to(expected_center) > 0.01:
		_fail("HeightMapShape3D position %s != expected center %s" % [str(col_shape.position), str(expected_center)])

	var expected_scale: Vector3 = Vector3(EXPECTED_STEP_M, 1.0, EXPECTED_STEP_M)
	if col_shape.scale.distance_to(expected_scale) > 0.001:
		_fail("HeightMapShape3D scale %s != expected %s" % [str(col_shape.scale), str(expected_scale)])

	var map_data: PackedFloat32Array = hm.map_data
	if map_data.size() != width * depth:
		_fail("HeightMapShape3D map_data size %d != %d" % [map_data.size(), width * depth])
		_finish(game_root)
		return

	# Cross-check indexed TerrainMesh vertices against row-major HeightMapShape3D data (x + z * width).
	var arr_mesh: ArrayMesh = mesh_inst.mesh as ArrayMesh
	if arr_mesh == null or arr_mesh.get_surface_count() == 0:
		_fail("TerrainMesh missing ArrayMesh surface in %s" % chunk_path)
	else:
		var arrays: Array = arr_mesh.surface_get_arrays(0)
		var verts: PackedVector3Array = arrays[Mesh.ARRAY_VERTEX]
		if verts.size() != width * depth:
			_fail("Expected indexed TerrainMesh with %d vertices, got %d" % [width * depth, verts.size()])
		else:
			for iz in range(depth):
				for ix in range(width):
					var idx: int = ix + iz * width
					var v: Vector3 = verts[idx]
					var ex: float = x0 + float(ix) * EXPECTED_STEP_M
					var ez: float = z0 + float(iz) * EXPECTED_STEP_M
					var ey: float = map_data[idx]
					if absf(v.x - ex) > MESH_TOLERANCE_M or absf(v.z - ez) > MESH_TOLERANCE_M or absf(v.y - ey) > MESH_TOLERANCE_M:
						_fail("Vertex/heightmap mismatch at (%d,%d): mesh=%s expected=(%.3f,%.3f,%.3f)" % [ix, iz, str(v), ex, ey, ez])
						break

	var space: PhysicsDirectSpaceState3D = game_root.get_world_3d().direct_space_state
	var body_rid: RID = body.get_rid()
	var sample_coords: Array[Vector2i] = [
		Vector2i(10, 10),
		Vector2i(2, 10),
		Vector2i(18, 10),
		Vector2i(10, 2),
		Vector2i(10, 18),
		Vector2i(3, 3),
		Vector2i(17, 3),
		Vector2i(3, 17),
		Vector2i(17, 17),
	]

	# Ensure at least one sloped cell is raycasted across the loaded chunk ring
	# (landing pad around Apple Orchard is intentionally flat).
	var verified_slope: bool = _verify_sloped_cell_across_loaded_chunks(game_root, space, chunk_path)
	var waited_frames: int = SETTLE_PHYSICS_FRAMES
	while not verified_slope and waited_frames < MAX_STREAM_WAIT_FRAMES:
		await physics_frame
		waited_frames += 1
		verified_slope = _verify_sloped_cell_across_loaded_chunks(game_root, space, chunk_path)
	if not verified_slope:
		_fail("No sloped cell found across loaded chunks after %d frames; cannot confirm axis orientation" % waited_frames)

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

	# Verify the ferret stands cleanly on the landing chunk ground without falling through.
	var ferret_ground_hit: Dictionary = _raycast_for_body(space, body_rid, fpos.x, fpos.z, fpos.y)
	if ferret_ground_hit.is_empty():
		_fail("Raycast below FerretPlayer at %s missed TerrainBody" % str(fpos))
	else:
		var ground_y: float = (ferret_ground_hit["position"] as Vector3).y
		var delta_y: float = fpos.y - ground_y
		if delta_y < -0.25 or delta_y > 4.0:
			_fail("FerretPlayer Y=%0.3f invalid relative to ground Y=%0.3f (delta=%0.3f)" % [fpos.y, ground_y, delta_y])

	if _failures.is_empty():
		print("PASS: test_terrain_heightmap verified %s (%d raycasts + vertex parity + sloped chunk check + ferret ground)" % [chunk_path, sample_coords.size() + 2])

	_finish(game_root)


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
	if best.x >= 0:
		return best
	# Fallback to any cell sloped along at least one axis.
	for iz in range(1, depth - 1):
		for ix in range(1, width - 1):
			var dx: float = absf(map_data[(ix + 1) + iz * width] - map_data[(ix - 1) + iz * width])
			var dz: float = absf(map_data[ix + (iz + 1) * width] - map_data[ix + (iz - 1) * width])
			var grad: float = maxf(dx, dz)
			if grad > best_grad and grad > MIN_SLOPE_DELTA_M:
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


func _verify_sloped_cell_across_loaded_chunks(
	game_root: Node3D,
	space: PhysicsDirectSpaceState3D,
	landing_path: String
) -> bool:
	var chunks_root: Node3D = game_root.get_node_or_null("TerrainChunks") as Node3D
	if chunks_root == null:
		return false
	# Check landing chunk first, then any streamed neighbor chunks.
	var ordered: Array[Node] = []
	var landing: Node = game_root.get_node_or_null(landing_path)
	if landing != null:
		ordered.append(landing)
	for child in chunks_root.get_children():
		if child != landing:
			ordered.append(child)
	for child in ordered:
		var body: StaticBody3D = child.get_node_or_null("TerrainBody") as StaticBody3D
		if body == null:
			continue
		var col_shape: CollisionShape3D = null
		for bc in body.get_children():
			if bc is CollisionShape3D:
				col_shape = bc as CollisionShape3D
				break
		if col_shape == null or not (col_shape.shape is HeightMapShape3D):
			continue
		var hm: HeightMapShape3D = col_shape.shape as HeightMapShape3D
		var parts: PackedStringArray = child.name.split("_")
		if parts.size() != 3:
			continue
		var cx: int = int(parts[1])
		var cz: int = int(parts[2])
		var cell: Vector2i = _find_sloped_cell(hm.map_data, hm.map_width, hm.map_depth)
		if cell.x < 0:
			continue
		var wx: float = float(cx) * CHUNK_SIZE_M + float(cell.x) * EXPECTED_STEP_M
		var wz: float = float(cz) * CHUNK_SIZE_M + float(cell.y) * EXPECTED_STEP_M
		var expected_y: float = hm.map_data[cell.x + cell.y * hm.map_width]
		var hit: Dictionary = _raycast_for_body(space, body.get_rid(), wx, wz, expected_y)
		if hit.is_empty():
			_fail("Sloped chunk %s raycast missed at (%d,%d)" % [child.name, cell.x, cell.y])
		else:
			var hit_y: float = (hit["position"] as Vector3).y
			if absf(hit_y - expected_y) > HEIGHT_TOLERANCE_M:
				_fail("Sloped chunk %s height mismatch: hit_y=%.3f expected_y=%.3f" % [child.name, hit_y, expected_y])
		return true
	return false


func _finish(game_root: Node3D) -> void:
	game_root.queue_free()
	for _i in range(EXIT_DRAIN_FRAMES):
		await process_frame
	if _failures.is_empty():
		quit(0)
	else:
		push_error("test_terrain_heightmap failed with %d error(s)" % _failures.size())
		quit(1)
