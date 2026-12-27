## Headless SceneTree check verifying every WorldDressing MultiMeshInstance3D has a centered
## custom_aabb, guaranteed minimum edge visibility for every instance, and 2x2 sub-cell bucketing
## with shadows disabled for ground cover (Bushes, GrassTufts, Wildflowers, CattailReeds).
extends SceneTree

const DRESSING_SCENE_PATH := "res://scenes/world/world_dressing.tscn"
const AABB_CENTER_TOL_M: float = 0.05
const VIS_RANGE_TOL_M: float = 0.5
const SUB_CELL_MAX_SIZE_M: float = 215.0
const MIN_BUSH_COUNT: int = 3600

const EXPECTED_MIN_VIS_M: Dictionary = {
	"Bushes": 145.0,
	"GrassTufts": 62.0,
	"Wildflowers": 105.0,
	"CattailReeds": 135.0,
	"Boulders": 250.0,
	"FallenLogs": 320.0,
	"GardenTrellisBeds": 340.0,
	"Oaks": 340.0,
	"HedgerowBelts": 360.0,
	"SplitRailFenceRuns": 400.0,
	"HaystackMounds": 420.0,
	"TreePlanters": 420.0,
	"Pines": 430.0,
	"CoastalBoats": 440.0,
	"HarborCargoClusters": 500.0,
	"CoastalDriftwoodDocks": 520.0,
	"WoodlandTimberCamps": 520.0,
	"PlazaKioskFountains": 600.0,
	"ParkGazeboPavilions": 680.0,
	"OrchardRowClusters": 720.0,
	"CoastalCrags": 740.0,
	"OakGroves": 800.0,
	"RockOutcrops": 800.0,
	"PineGroves": 950.0,
}

const SUB_BUCKETED_KINDS: PackedStringArray = [
	"Bushes",
	"GrassTufts",
	"Wildflowers",
	"CattailReeds",
]

const VALID_QUADRANT_SUFFIXES: PackedStringArray = [
	"_0_0",
	"_1_0",
	"_0_1",
	"_1_1",
]

var _failures: PackedStringArray = PackedStringArray()


func _init() -> void:
	var packed: PackedScene = load(DRESSING_SCENE_PATH) as PackedScene
	if packed == null:
		_fail("Failed to load %s" % DRESSING_SCENE_PATH)
		_finish(null)
		return

	var root_node: Node = packed.instantiate()
	if root_node == null:
		_fail("Failed to instantiate %s" % DRESSING_SCENE_PATH)
		_finish(null)
		return

	var checked_mmis: int = 0
	var total_bushes: int = 0
	var dead_instances_total: int = 0
	var uncentered_count: int = 0
	var sub_cell_violations: int = 0

	for tile in root_node.get_children():
		var tile_name: String = String(tile.name)
		if not tile_name.begins_with("DressingTile_"):
			continue
		for child in tile.get_children():
			var mmi: MultiMeshInstance3D = child as MultiMeshInstance3D
			if mmi == null:
				continue
			checked_mmis += 1
			var node_name: String = String(mmi.name)
			var base_kind: String = _base_kind_name(node_name)
			if not EXPECTED_MIN_VIS_M.has(base_kind):
				_fail("%s/%s: unknown dressing kind '%s'" % [tile_name, node_name, base_kind])
				continue
			var expected_min_vis: float = float(EXPECTED_MIN_VIS_M[base_kind])

			var mm: MultiMesh = mmi.multimesh
			if mm == null:
				_fail("%s/%s: null multimesh" % [tile_name, node_name])
				continue
			var count: int = mm.instance_count
			if count <= 0:
				_fail("%s/%s: empty multimesh (instance_count=%d)" % [tile_name, node_name, count])
				continue
			if base_kind == "Bushes":
				total_bushes += count

			var aabb: AABB = mm.custom_aabb
			if aabb.size.x <= 0.0 and aabb.size.y <= 0.0 and aabb.size.z <= 0.0:
				_fail("%s/%s: degenerate custom_aabb %s" % [tile_name, node_name, str(aabb)])
				continue
			var center_err: float = aabb.get_center().length()
			if center_err > AABB_CENTER_TOL_M:
				uncentered_count += 1
				if uncentered_count <= 8:
					_fail("%s/%s: custom_aabb not centered at origin (center=%s, err=%.2f m)" % [
						tile_name, node_name, str(aabb.get_center()), center_err
					])

			if base_kind in SUB_BUCKETED_KINDS:
				if not _has_valid_quadrant_suffix(node_name, base_kind):
					sub_cell_violations += 1
					if sub_cell_violations <= 8:
						_fail("%s/%s: missing 2x2 quadrant suffix (_0_0.._1_1)" % [tile_name, node_name])
				if aabb.size.x > SUB_CELL_MAX_SIZE_M or aabb.size.z > SUB_CELL_MAX_SIZE_M:
					sub_cell_violations += 1
					if sub_cell_violations <= 8:
						_fail("%s/%s: sub-cell AABB exceeds %.1f m (size=%s)" % [
							tile_name, node_name, SUB_CELL_MAX_SIZE_M, str(aabb.size)
						])
				if mmi.cast_shadow != GeometryInstance3D.SHADOW_CASTING_SETTING_OFF:
					sub_cell_violations += 1
					if sub_cell_violations <= 8:
						_fail("%s/%s: expected cast_shadow=OFF, got %d" % [
							tile_name, node_name, int(mmi.cast_shadow)
						])

			var vis_end: float = mmi.visibility_range_end
			if vis_end > 0.0:
				var buf: PackedFloat32Array = mm.buffer
				var stride: int = 16 if mm.use_custom_data else 12
				if buf.size() < count * stride:
					_fail("%s/%s: buffer too small (%d < %d)" % [tile_name, node_name, buf.size(), count * stride])
					continue
				var dead_here: int = 0
				var worst_deficit: float = 0.0
				for i in range(count):
					var base: int = i * stride
					var origin: Vector3 = Vector3(buf[base + 3], buf[base + 7], buf[base + 11])
					var req_vis: float = origin.length() + expected_min_vis - VIS_RANGE_TOL_M
					if vis_end < req_vis:
						dead_here += 1
						var deficit: float = req_vis - vis_end
						if deficit > worst_deficit:
							worst_deficit = deficit
				if dead_here > 0:
					dead_instances_total += dead_here
					if _failures.size() < 24:
						_fail("%s/%s: %d/%d instances short of min vis %.1f m (vis_end=%.1f, worst_deficit=%.1f m)" % [
							tile_name, node_name, dead_here, count, expected_min_vis, vis_end, worst_deficit
						])

	if uncentered_count > 8:
		_fail("... plus %d more uncentered MultiMeshInstance3D nodes" % (uncentered_count - 8))
	if sub_cell_violations > 8:
		_fail("... plus %d more sub-cell violations" % (sub_cell_violations - 8))
	if checked_mmis <= 0:
		_fail("Zero MultiMeshInstance3D nodes checked under DressingTile_*")
	if total_bushes < MIN_BUSH_COUNT:
		_fail("Expected >= %d total Bushes instances, got %d" % [MIN_BUSH_COUNT, total_bushes])
	if dead_instances_total > 0:
		_fail("Total instances missing guaranteed min visibility: %d" % dead_instances_total)

	if _failures.is_empty():
		print("PASS: test_world_dressing_visibility checked %d MultiMeshInstance3D nodes (%d bushes), 0 uncentered, 0 dead-zone" % [
			checked_mmis, total_bushes
		])

	_finish(root_node)


func _base_kind_name(node_name: String) -> String:
	for candidate in EXPECTED_MIN_VIS_M.keys():
		var base: String = String(candidate)
		if node_name == base:
			return base
		if node_name.begins_with(base + "_"):
			return base
	return node_name


func _has_valid_quadrant_suffix(node_name: String, base_kind: String) -> bool:
	for suffix in VALID_QUADRANT_SUFFIXES:
		if node_name == base_kind + String(suffix):
			return true
	return false


func _fail(msg: String) -> void:
	_failures.append(msg)
	push_error("FAIL: %s" % msg)


func _finish(root_node: Node) -> void:
	if root_node != null:
		root_node.free()
	if _failures.is_empty():
		quit(0)
	else:
		push_error("test_world_dressing_visibility failed with %d error(s)" % _failures.size())
		quit(1)
