## Headless SceneTree verification suite asserting baked water-vs-terrain containment across all
## 9 IslandWorld/Rivers water bodies (6 streams/waterfalls + 3 ponds/tarns) against live Jolt
## TerrainBody raycasts: zero overhanging/floating outer water edges, recessed beds/basins, zero
## legacy floating RiverBed meshes, unobstructed coastal outlets (zero grass dams), and clean
## landmark water structure checks.
## Usage:
##   Godot --headless --path godot --script res://scripts/test_water_containment.gd
extends SceneTree

const MAIN_SCENE_PATH: String = "res://scenes/main.tscn"
const SETTLE_PHYSICS_FRAMES: int = 8
const EXIT_DRAIN_FRAMES: int = 2
const RAY_TOP_Y_M: float = 260.0
const RAY_BOT_Y_M: float = -60.0
const MAX_RAY_BYPASS_STEPS: int = 16

const SEA_LEVEL_M: float = 0.0
const OCEAN_MOUTH_Y_M: float = 0.35
const OCEAN_POOL_MAX_Y_M: float = 0.18
const MAX_EDGE_OVERHANG_M: float = 0.08
const CONFLUENCE_MATCH_TOL_M: float = 0.45
const MIN_STREAM_BED_DEPTH_M: float = 0.15
const MIN_POOL_CENTER_DEPTH_M: float = 0.40
const MIN_POND_CENTER_DEPTH_M: float = 0.65
const COASTAL_OUTLET_WALK_M: float = 64.0
const COASTAL_OUTLET_STEP_M: float = 4.0
const COASTAL_OUTLET_MAX_TERR_Y_M: float = 0.05

const EXPECTED_WATER_BODIES: Array[String] = [
	"RiverMain",
	"RiverBranchNorth",
	"RiverBranchSouth",
	"WaterfallWest",
	"WaterfallEast",
	"RidgeCascade",
	"FrontierAlpineTarn",
	"SuburbanNorthPond",
	"SuburbanCentralParkPond",
]

const POND_BODIES: Array[String] = [
	"FrontierAlpineTarn",
	"SuburbanNorthPond",
	"SuburbanCentralParkPond",
]

const COASTAL_OUTLET_BODIES: Array[String] = [
	"RiverMain",
	"WaterfallWest",
	"WaterfallEast",
]

var _started: bool = false
var _failures: Array[String] = []
var _terrain_rids: Dictionary = {}
var _water_tris: Array[Dictionary] = []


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
		await _finish(null)
		return

	var packed: PackedScene = ResourceLoader.load(MAIN_SCENE_PATH) as PackedScene
	if packed == null:
		_fail("Failed to load PackedScene: %s" % MAIN_SCENE_PATH)
		await _finish(null)
		return

	var game: Node3D = packed.instantiate() as Node3D
	if game == null:
		_fail("Failed to instantiate main scene as Node3D")
		await _finish(null)
		return

	root.add_child(game)
	for _i in range(SETTLE_PHYSICS_FRAMES):
		await physics_frame

	var terrain_root: Node = game.get_node_or_null("IslandWorld/IslandTerrain")
	if terrain_root == null:
		_fail("Missing baked IslandWorld/IslandTerrain")
		await _finish(game)
		return
	_collect_terrain_rids(terrain_root)
	if _terrain_rids.is_empty():
		_fail("No TerrainBody StaticBody3D colliders found under IslandWorld/IslandTerrain")
		await _finish(game)
		return

	var rivers_root: Node = game.get_node_or_null("IslandWorld/Rivers")
	if rivers_root == null:
		_fail("Missing baked IslandWorld/Rivers")
		await _finish(game)
		return

	for body_name in EXPECTED_WATER_BODIES:
		if rivers_root.get_node_or_null(body_name) == null:
			_fail("Missing expected water body node IslandWorld/Rivers/%s" % body_name)

	_index_all_water_surface_triangles(rivers_root)
	var space: PhysicsDirectSpaceState3D = game.get_world_3d().direct_space_state

	for body_name in EXPECTED_WATER_BODIES:
		var body_node: Node = rivers_root.get_node_or_null(body_name)
		if body_node == null:
			continue
		if POND_BODIES.has(body_name):
			_verify_pond_body(body_node, body_name, space)
		else:
			_verify_stream_body(body_node, body_name, space)

	for outlet_name in COASTAL_OUTLET_BODIES:
		var outlet_node: Node = rivers_root.get_node_or_null(outlet_name)
		if outlet_node != null:
			_verify_coastal_outlet_open(outlet_node, outlet_name, space)

	_verify_landmark_water_hygiene(game)

	print(
		"WATER_CONTAINMENT_SUMMARY: bodies=%d terrain_tiles=%d water_tris=%d failures=%d"
		% [EXPECTED_WATER_BODIES.size(), _terrain_rids.size(), _water_tris.size(), _failures.size()]
	)
	await _finish(game)


func _collect_terrain_rids(terrain_root: Node) -> void:
	for tile in terrain_root.get_children():
		var body: StaticBody3D = tile.get_node_or_null("TerrainBody") as StaticBody3D
		if body != null:
			_terrain_rids[body.get_rid()] = true


func _raycast_terrain_y(space: PhysicsDirectSpaceState3D, wx: float, wz: float) -> float:
	var exclude: Array[RID] = []
	for _attempt in range(MAX_RAY_BYPASS_STEPS):
		var query: PhysicsRayQueryParameters3D = PhysicsRayQueryParameters3D.create(
			Vector3(wx, RAY_TOP_Y_M, wz),
			Vector3(wx, RAY_BOT_Y_M, wz),
			1,
			exclude
		)
		var hit: Dictionary = space.intersect_ray(query)
		if hit.is_empty():
			return NAN
		var rid: RID = hit["rid"] as RID
		if _terrain_rids.has(rid):
			return (hit["position"] as Vector3).y
		exclude.append(rid)
	return NAN


func _index_all_water_surface_triangles(rivers_root: Node) -> void:
	_water_tris.clear()
	for body_node in rivers_root.get_children():
		var bname: String = String(body_node.name)
		for child in body_node.get_children():
			if not (child is MeshInstance3D):
				continue
			var mi: MeshInstance3D = child as MeshInstance3D
			var cname: String = String(mi.name)
			if not (
				cname.begins_with("StreamSeg_")
				or cname.begins_with("PlungePool_")
				or cname == "WaterSheet"
			):
				continue
			var arr_mesh: ArrayMesh = mi.mesh as ArrayMesh
			if arr_mesh == null or arr_mesh.get_surface_count() == 0:
				continue
			var arrays: Array = arr_mesh.surface_get_arrays(0)
			var verts: PackedVector3Array = arrays[Mesh.ARRAY_VERTEX]
			var indices: PackedInt32Array = arrays[Mesh.ARRAY_INDEX]
			var xf: Transform3D = mi.global_transform
			var tri_count: int = indices.size() / 3
			for t in range(tri_count):
				var a: Vector3 = xf * verts[indices[t * 3]]
				var b: Vector3 = xf * verts[indices[t * 3 + 1]]
				var c: Vector3 = xf * verts[indices[t * 3 + 2]]
				_water_tris.append({
					"body": bname,
					"mesh": cname,
					"a": a,
					"b": b,
					"c": c,
					"min_x": minf(a.x, minf(b.x, c.x)) - 0.5,
					"max_x": maxf(a.x, maxf(b.x, c.x)) + 0.5,
					"min_z": minf(a.z, minf(b.z, c.z)) - 0.5,
					"max_z": maxf(a.z, maxf(b.z, c.z)) + 0.5,
				})


func _tri_bary_y_xz(a: Vector3, b: Vector3, c: Vector3, wx: float, wz: float) -> float:
	var v0x: float = b.x - a.x
	var v0z: float = b.z - a.z
	var v1x: float = c.x - a.x
	var v1z: float = c.z - a.z
	var det: float = v0x * v1z - v1x * v0z
	if absf(det) < 1.0e-5:
		return NAN
	var px: float = wx - a.x
	var pz: float = wz - a.z
	var u: float = (px * v1z - v1x * pz) / det
	var v: float = (v0x * pz - px * v0z) / det
	var w: float = 1.0 - u - v
	if u >= -0.02 and v >= -0.02 and w >= -0.02:
		return w * a.y + u * b.y + v * c.y
	return NAN


func _is_covered_by_flush_connecting_water(
	src_body: String,
	src_mesh: String,
	w: Vector3
) -> bool:
	for tri in _water_tris:
		var tri_body: String = String(tri["body"])
		var tri_mesh: String = String(tri["mesh"])
		if tri_body == src_body and tri_mesh == src_mesh:
			continue
		# Same-body StreamSeg <-> PlungePool transitions are valid junctions;
		# adjacent StreamSeg <-> StreamSeg seams are already shared edges.
		if tri_body == src_body and tri_mesh.begins_with("StreamSeg_") and src_mesh.begins_with("StreamSeg_"):
			continue
		if w.x < float(tri["min_x"]) or w.x > float(tri["max_x"]) or w.z < float(tri["min_z"]) or w.z > float(tri["max_z"]):
			continue
		var other_y: float = _tri_bary_y_xz(
			tri["a"] as Vector3,
			tri["b"] as Vector3,
			tri["c"] as Vector3,
			w.x,
			w.z
		)
		if not is_nan(other_y) and absf(other_y - w.y) <= CONFLUENCE_MATCH_TOL_M:
			return true
	return false


func _quant_xz_key(v: Vector3) -> Vector2i:
	return Vector2i(int(round(v.x * 10.0)), int(round(v.z * 10.0)))


func _extract_boundary_world_vertices(verts: PackedVector3Array, indices: PackedInt32Array, xf: Transform3D) -> Array[Vector3]:
	var world_by_key: Dictionary = {}
	var edge_counts: Dictionary = {}
	var tri_count: int = indices.size() / 3
	for t in range(tri_count):
		var p0: Vector3 = xf * verts[indices[t * 3]]
		var p1: Vector3 = xf * verts[indices[t * 3 + 1]]
		var p2: Vector3 = xf * verts[indices[t * 3 + 2]]
		var k0: Vector2i = _quant_xz_key(p0)
		var k1: Vector2i = _quant_xz_key(p1)
		var k2: Vector2i = _quant_xz_key(p2)
		world_by_key[k0] = p0
		world_by_key[k1] = p1
		world_by_key[k2] = p2
		for pair in [[k0, k1], [k1, k2], [k2, k0]]:
			var ka: Vector2i = pair[0] as Vector2i
			var kb: Vector2i = pair[1] as Vector2i
			if ka == kb:
				continue
			var ekey: String = _ordered_edge_key(ka, kb)
			edge_counts[ekey] = int(edge_counts.get(ekey, 0)) + 1

	var boundary_keys: Dictionary = {}
	for ekey_var in edge_counts.keys():
		if int(edge_counts[ekey_var]) == 1:
			var parts: PackedStringArray = String(ekey_var).split("|")
			if parts.size() == 2:
				boundary_keys[parts[0]] = true
				boundary_keys[parts[1]] = true

	var out: Array[Vector3] = []
	for k_var in world_by_key.keys():
		var k: Vector2i = k_var as Vector2i
		if boundary_keys.has("%d,%d" % [k.x, k.y]):
			out.append(world_by_key[k] as Vector3)
	return out


func _ordered_edge_key(a: Vector2i, b: Vector2i) -> String:
	var sa: String = "%d,%d" % [a.x, a.y]
	var sb: String = "%d,%d" % [b.x, b.y]
	if sa < sb:
		return "%s|%s" % [sa, sb]
	return "%s|%s" % [sb, sa]


func _verify_stream_body(body_node: Node, body_name: String, space: PhysicsDirectSpaceState3D) -> void:
	var stream_seg_count: int = 0
	var edge_checked: int = 0
	var edge_violations: int = 0
	var max_overhang: float = -999.0
	var worst_edge_pt: Vector3 = Vector3.ZERO
	var worst_edge_mesh: String = ""

	var bed_checked: int = 0
	var bed_violations: int = 0
	var min_bed_clearance: float = 999.0
	var worst_bed_pt: Vector3 = Vector3.ZERO

	for child in body_node.get_children():
		if not (child is MeshInstance3D):
			continue
		var mi: MeshInstance3D = child as MeshInstance3D
		var cname: String = String(mi.name)
		if cname.begins_with("RiverBed_"):
			_fail("%s still contains legacy floating RiverBed mesh '%s'" % [body_name, cname])
			continue
		var arr_mesh: ArrayMesh = mi.mesh as ArrayMesh
		if arr_mesh == null or arr_mesh.get_surface_count() == 0:
			continue
		var arrays: Array = arr_mesh.surface_get_arrays(0)
		var verts: PackedVector3Array = arrays[Mesh.ARRAY_VERTEX]
		var indices: PackedInt32Array = arrays[Mesh.ARRAY_INDEX]
		var xf: Transform3D = mi.global_transform

		if cname.begins_with("StreamSeg_"):
			stream_seg_count += 1
			var seen_edges: Dictionary = {}
			for v in verts:
				var w: Vector3 = xf * v
				var vkey: Vector2i = Vector2i(int(round(w.x * 2.0)), int(round(w.z * 2.0)))
				if seen_edges.has(vkey):
					continue
				seen_edges[vkey] = true
				var ty: float = _raycast_terrain_y(space, w.x, w.z)
				if is_nan(ty):
					continue
				if w.y <= OCEAN_MOUTH_Y_M and ty <= SEA_LEVEL_M + 0.05:
					continue
				edge_checked += 1
				var overhang: float = w.y - ty
				if overhang > MAX_EDGE_OVERHANG_M:
					if _is_covered_by_flush_connecting_water(body_name, cname, w):
						continue
					edge_violations += 1
					if overhang > max_overhang:
						max_overhang = overhang
						worst_edge_pt = w
						worst_edge_mesh = cname

			# Check centerline bed depth across every stream quad.
			if verts.size() >= 4 and verts.size() % 4 == 0:
				var quad_count: int = verts.size() / 4
				for q in range(quad_count):
					var qbase: int = q * 4
					var center_w: Vector3 = (
						(xf * verts[qbase])
						+ (xf * verts[qbase + 1])
						+ (xf * verts[qbase + 2])
						+ (xf * verts[qbase + 3])
					) * 0.25
					var ty_c: float = _raycast_terrain_y(space, center_w.x, center_w.z)
					if is_nan(ty_c):
						continue
					bed_checked += 1
					var depth_m: float = center_w.y - ty_c
					if depth_m < min_bed_clearance:
						min_bed_clearance = depth_m
						worst_bed_pt = center_w
					if depth_m < MIN_STREAM_BED_DEPTH_M:
						bed_violations += 1
		elif cname.begins_with("PlungePool_"):
			_verify_plunge_pool(body_name, cname, verts, indices, xf, space)

	if stream_seg_count == 0:
		_fail("%s has zero StreamSeg_* meshes" % body_name)
	if edge_violations > 0:
		_fail(
			"%s has %d/%d overhanging stream edge verts (max water-terr=%+.2fm at %s in %s)"
			% [body_name, edge_violations, edge_checked, max_overhang, str(worst_edge_pt), worst_edge_mesh]
		)
	else:
		print("PASS: %s stream edges contained (%d checked, 0 overhangs)" % [body_name, edge_checked])

	if bed_violations > 0:
		_fail(
			"%s has %d/%d centerline samples with terrain poking into water (min depth=%+.2fm < %.2fm at %s)"
			% [body_name, bed_violations, bed_checked, min_bed_clearance, MIN_STREAM_BED_DEPTH_M, str(worst_bed_pt)]
		)
	else:
		print("PASS: %s stream bed recessed (%d quads, min depth=%+.2fm)" % [body_name, bed_checked, min_bed_clearance])


func _verify_plunge_pool(
	body_name: String,
	pool_name: String,
	verts: PackedVector3Array,
	indices: PackedInt32Array,
	xf: Transform3D,
	space: PhysicsDirectSpaceState3D
) -> void:
	if verts.is_empty():
		return
	var sum_w: Vector3 = Vector3.ZERO
	for v in verts:
		sum_w += xf * v
	var center: Vector3 = sum_w / float(verts.size())
	var pool_y: float = (xf * verts[0]).y
	var ty_center: float = _raycast_terrain_y(space, center.x, center.z)
	var is_ocean_pool: bool = pool_y <= OCEAN_MOUTH_Y_M

	if is_ocean_pool:
		if pool_y > OCEAN_POOL_MAX_Y_M:
			_fail(
				"%s/%s ocean plunge pool hovers at y=%.2fm (> %.2fm)"
				% [body_name, pool_name, pool_y, OCEAN_POOL_MAX_Y_M]
			)
	else:
		if not is_nan(ty_center) and (pool_y - ty_center) < MIN_POOL_CENTER_DEPTH_M:
			_fail(
				"%s/%s center not recessed (pool_y=%.2fm terr_y=%.2fm depth=%.2fm < %.2fm)"
				% [body_name, pool_name, pool_y, ty_center, pool_y - ty_center, MIN_POOL_CENTER_DEPTH_M]
			)

	var rim_verts: Array[Vector3] = _extract_boundary_world_vertices(verts, indices, xf)
	var rim_violations: int = 0
	var max_rim_over: float = -999.0
	var worst_rim_pt: Vector3 = Vector3.ZERO
	for rw in rim_verts:
		var ty: float = _raycast_terrain_y(space, rw.x, rw.z)
		if is_nan(ty):
			continue
		if is_ocean_pool and ty <= SEA_LEVEL_M + 0.05:
			continue
		var over: float = rw.y - ty
		if over > MAX_EDGE_OVERHANG_M:
			if _is_covered_by_flush_connecting_water(body_name, pool_name, rw):
				continue
			rim_violations += 1
			if over > max_rim_over:
				max_rim_over = over
				worst_rim_pt = rw

	if rim_violations > 0:
		_fail(
			"%s/%s has %d/%d floating rim verts (max water-terr=%+.2fm at %s)"
			% [body_name, pool_name, rim_violations, rim_verts.size(), max_rim_over, str(worst_rim_pt)]
		)
	else:
		print("PASS: %s/%s contained (y=%.2fm, %d rim verts checked)" % [body_name, pool_name, pool_y, rim_verts.size()])


func _verify_pond_body(body_node: Node, body_name: String, space: PhysicsDirectSpaceState3D) -> void:
	var sheet: MeshInstance3D = body_node.get_node_or_null("WaterSheet") as MeshInstance3D
	if sheet == null:
		_fail("%s missing WaterSheet MeshInstance3D" % body_name)
		return
	var arr_mesh: ArrayMesh = sheet.mesh as ArrayMesh
	if arr_mesh == null or arr_mesh.get_surface_count() == 0:
		_fail("%s WaterSheet has empty ArrayMesh" % body_name)
		return
	var arrays: Array = arr_mesh.surface_get_arrays(0)
	var verts: PackedVector3Array = arrays[Mesh.ARRAY_VERTEX]
	var indices: PackedInt32Array = arrays[Mesh.ARRAY_INDEX]
	var xf: Transform3D = sheet.global_transform

	var sum_w: Vector3 = Vector3.ZERO
	for v in verts:
		sum_w += xf * v
	var center: Vector3 = sum_w / float(max(verts.size(), 1))
	var water_y: float = (xf * verts[0]).y
	var ty_center: float = _raycast_terrain_y(space, center.x, center.z)
	if is_nan(ty_center) or (water_y - ty_center) < MIN_POND_CENTER_DEPTH_M:
		_fail(
			"%s center basin too shallow (water_y=%.2fm terr_y=%.2fm depth=%.2fm < %.2fm)"
			% [body_name, water_y, ty_center, water_y - ty_center, MIN_POND_CENTER_DEPTH_M]
		)

	var rim_verts: Array[Vector3] = _extract_boundary_world_vertices(verts, indices, xf)
	if rim_verts.is_empty():
		_fail("%s could not extract outer boundary vertices from WaterSheet" % body_name)
		return

	var rim_violations: int = 0
	var max_rim_over: float = -999.0
	var worst_rim_pt: Vector3 = Vector3.ZERO
	for rw in rim_verts:
		var ty: float = _raycast_terrain_y(space, rw.x, rw.z)
		if is_nan(ty):
			continue
		var over: float = rw.y - ty
		if over > MAX_EDGE_OVERHANG_M:
			if _is_covered_by_flush_connecting_water(body_name, "WaterSheet", rw):
				continue
			rim_violations += 1
			if over > max_rim_over:
				max_rim_over = over
				worst_rim_pt = rw

	if rim_violations > 0:
		_fail(
			"%s has %d/%d exposed pond rim verts above terrain (max water-terr=%+.2fm at %s)"
			% [body_name, rim_violations, rim_verts.size(), max_rim_over, str(worst_rim_pt)]
		)
	else:
		print(
			"PASS: %s pond bowl contained (water_y=%.2fm center_depth=%.2fm rim_verts=%d)"
			% [body_name, water_y, water_y - ty_center, rim_verts.size()]
		)


func _verify_coastal_outlet_open(body_node: Node, body_name: String, space: PhysicsDirectSpaceState3D) -> void:
	# Locate southernmost (highest +Z) centerline/pool-center point on this outlet body.
	var mouth_pt: Vector3 = Vector3(0.0, 0.0, -99999.0)
	var found: bool = false
	for child in body_node.get_children():
		if not (child is MeshInstance3D):
			continue
		var mi: MeshInstance3D = child as MeshInstance3D
		var cname: String = String(mi.name)
		if not (cname.begins_with("StreamSeg_") or cname.begins_with("PlungePool_")):
			continue
		var arr_mesh: ArrayMesh = mi.mesh as ArrayMesh
		if arr_mesh == null or arr_mesh.get_surface_count() == 0:
			continue
		var verts: PackedVector3Array = arr_mesh.surface_get_arrays(0)[Mesh.ARRAY_VERTEX]
		var xf: Transform3D = mi.global_transform
		if cname.begins_with("StreamSeg_") and verts.size() >= 4 and verts.size() % 4 == 0:
			var qcount: int = verts.size() / 4
			for q in range(qcount):
				var qb: int = q * 4
				var qcenter: Vector3 = (
					(xf * verts[qb])
					+ (xf * verts[qb + 1])
					+ (xf * verts[qb + 2])
					+ (xf * verts[qb + 3])
				) * 0.25
				if qcenter.z > mouth_pt.z:
					mouth_pt = qcenter
					found = true
		else:
			var csum: Vector3 = Vector3.ZERO
			for v in verts:
				csum += xf * v
			var centroid: Vector3 = csum / float(max(verts.size(), 1))
			if centroid.z > mouth_pt.z:
				mouth_pt = centroid
				found = true
	if not found:
		_fail("%s could not locate coastal outlet mouth point" % body_name)
		return

	var max_berm_y: float = -999.0
	var worst_z: float = mouth_pt.z
	var steps: int = int(COASTAL_OUTLET_WALK_M / COASTAL_OUTLET_STEP_M)
	for s in range(steps + 1):
		var z_sample: float = mouth_pt.z + float(s) * COASTAL_OUTLET_STEP_M
		var ty: float = _raycast_terrain_y(space, mouth_pt.x, z_sample)
		if is_nan(ty):
			continue
		if ty > max_berm_y:
			max_berm_y = ty
			worst_z = z_sample

	if max_berm_y > COASTAL_OUTLET_MAX_TERR_Y_M:
		_fail(
			"%s coastal outlet blocked by land berm (terr_y=%+.2fm > %.2fm at x=%.1f z=%.1f)"
			% [body_name, max_berm_y, COASTAL_OUTLET_MAX_TERR_Y_M, mouth_pt.x, worst_z]
		)
	else:
		print(
			"PASS: %s coastal outlet open to ocean (mouth=(%.1f,%.1f) max_terr_y=%+.2fm)"
			% [body_name, mouth_pt.x, mouth_pt.z, max_berm_y]
		)


func _verify_landmark_water_hygiene(game: Node3D) -> void:
	var sfv: Node = game.get_node_or_null("IslandWorld/Landmarks/LM_ScenicFallsViewpoint")
	if sfv != null:
		var sfv_clean: bool = true
		for forbidden in ["PlungePool", "CliffWallWest", "CliffWallEast", "WaterfallWest", "WaterfallEast"]:
			if sfv.get_node_or_null(forbidden) != null:
				sfv_clean = false
				_fail("LM_ScenicFallsViewpoint still contains removed fake/floating node '%s'" % forbidden)
		if sfv_clean:
			print("PASS: LM_ScenicFallsViewpoint clean of floating PlungePool and duplicate box waterfalls")

	var csp: Node = game.get_node_or_null("IslandWorld/Landmarks/LM_CulDeSacsPools")
	if csp != null and csp.get_node_or_null("PoolWater") == null:
		_fail("LM_CulDeSacsPools missing PoolWater node")

	var fsq: Node = game.get_node_or_null("IslandWorld/Landmarks/LM_FountainSquare")
	if fsq != null and fsq.get_node_or_null("FountainWater") == null:
		_fail("LM_FountainSquare missing FountainWater node")


func _finish(game: Node3D) -> void:
	if game != null:
		game.queue_free()
	for _i in range(EXIT_DRAIN_FRAMES):
		await process_frame
	if _failures.is_empty():
		quit(0)
	else:
		push_error("test_water_containment failed with %d error(s)" % _failures.size())
		quit(1)
