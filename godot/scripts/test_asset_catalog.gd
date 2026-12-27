## Headless SceneTree verification suite asserting the canonical standalone asset catalogue contract:
##   1. Every .tscn under res://scenes/catalog/<category>/ loads as a valid standalone Node3D/StaticBody3D
##      scene input with catalog_id & catalog_category metadata, externalized .res ArrayMeshes and .res
##      materials, 0 inline PrimitiveMeshes, valid visibility_range_end (<= 100 m for indoor assets),
##      and non-null CollisionShape3D shapes.
##   2. Zero legacy res://scenes/items/ directory or superseded composite .tscn files remain on disk.
##   3. Building shells in res://scenes/catalog/buildings/ contain pure exterior architecture only
##      (0 furniture/props, 0 FurnCol_*, 0 *Interior, 0 RigidBody3D).
##   4. All dynamic chaos props under res://scenes/props/prop_*.tscn load cleanly with RigidBody3D roots,
##      unit scale, non-null PhysicsMaterial overrides, and valid colliders/meshes.
##   5. All streamable floor scenes under res://scenes/world/interiors/ separate Architecture/ArchMesh +
##      Architecture/InteriorCollision (0 FurnCol_*) from Objects (>= 1 direct ExtResource catalogue .tscn
##      instance, unit scale on collidable StaticBody3D instances).
##   6. All 33 landmarks, 7 districts, 12 cave exteriors, and 12 cave interiors separate objects from
##      architecture via individual ExtResource catalogue instances (preserving SecretRelic in all 12 caves).
##   7. Zero orphan nodes remain on teardown.
extends SceneTree

const CATALOG_ROOT_RES: String = "res://scenes/catalog"
const CATALOG_PREFIX_RES: String = "res://scenes/catalog/"
const CATALOG_MESH_PREFIX_RES: String = "res://assets/world/meshes/catalog/"
const WORLD_MESH_PREFIX_RES: String = "res://assets/world/meshes/"
const INTERIOR_MESH_PREFIX_RES: String = "res://assets/world/meshes/interiors/"
const LANDMARK_ASSETS_PREFIX_RES: String = "res://assets/world/landmarks/"
const MATERIALS_PREFIX_RES: String = "res://assets/world/materials/"
const PROPS_DIR_RES: String = "res://scenes/props"
const FLOOR_SCENES_DIR_RES: String = "res://scenes/world/interiors"
const LANDMARKS_DIR_RES: String = "res://scenes/world/landmarks"
const DISTRICTS_DIR_RES: String = "res://scenes/world/districts"
const CAVES_DIR_RES: String = "res://scenes/world/caves"
const CAVE_INTERIORS_DIR_RES: String = "res://scenes/world/caves/interiors"
const LEGACY_ITEMS_DIR_RES: String = "res://scenes/items"

const INDOOR_MAX_VIS_RANGE_M: float = 100.0
const MAX_CATALOG_VIS_RANGE_M: float = 2000.0
const UNIT_SCALE_EPSILON: float = 0.01
const MIN_FLOOR_SCENE_COUNT: int = 100
const MIN_CHAOS_PROP_COUNT: int = 35
const MIN_DISTRICT_CATALOG_INSTANCES: int = 10
const EXIT_DRAIN_FRAMES: int = 2

const CANONICAL_CATEGORIES: PackedStringArray = [
	"buildings",
	"furniture",
	"appliances",
	"electronics",
	"lighting",
	"decor",
	"outdoor",
	"foliage",
	"gags",
]

const INDOOR_LEANING_CATEGORIES: PackedStringArray = [
	"furniture",
	"appliances",
	"electronics",
	"lighting",
	"decor",
]

# Explicit outdoor/rooftop assets filed in furniture/appliances/electronics/lighting/decor (is_indoor == false in defs.rs).
const OUTDOOR_SLUGS_IN_INDOOR_CATEGORIES: PackedStringArray = [
	"cafe_bistro_table",
	"cafe_stool",
	"market_stall",
	"park_bench",
	"skate_bench",
	"picnic_table",
	"wooden_cider_vat",
	"rooftop_hvac_unit",
	"rooftop_hvac_unit_small",
	"jukebox_amp",
	"stage_speaker_stack",
	"rooftop_antenna",
	"rooftop_antenna_short",
	"wall_sconce_globe",
	"street_lamp",
	"plaza_light_pole",
	"rail_station_lantern",
	"hanging_lantern_warm",
	"hanging_lantern_cyan",
	"hanging_lantern_shroom",
	"shop_menu_plaque",
	"window_flower_box",
	"awning_striped_shop",
	"awning_striped_tan",
	"awning_striped_coral",
	"awning_striped_coral_side",
	"shop_nameplate_sign",
	"market_display_jar_coral",
	"market_display_jar_gold",
	"market_display_crate",
	"golf_flagstick",
]

const SUPERSEDED_CATALOG_SLUGS: PackedStringArray = [
	"urban_midrise_terracotta",
	"farm_silo_shed",
	"tree_oak_park",
	"tree_pine_forest",
	"cafe_umbrella_table",
	"hay_wagon",
	"log_pile",
	"campfire_ring",
	"rail_station",
	"tree_apple",
]

const ALL_LANDMARK_SLUGS: PackedStringArray = [
	"fire_lookout",
	"pine_ridge_campground",
	"wilderness_lodge",
	"historic_cave_mine",
	"scenic_falls_viewpoint",
	"red_barn_windmill",
	"apple_orchard_market",
	"equestrian_ranch",
	"river_kayak_picnic",
	"covered_bridge",
	"botanical_garden",
	"heritage_amphitheater",
	"golf_course_clubhouse",
	"water_tower",
	"cul_de_sacs_pools",
	"strip_mall",
	"planetarium",
	"city_art_museum",
	"fountain_square",
	"clock_tower_plaza",
	"seafood_market",
	"boardwalk_marina",
	"aquarium",
	"coastal_lighthouse",
	"observation_dome",
	"historic_fort",
	"carnival_pier",
	"timber_mill",
	"country_fairground",
	"suburban_skate_park",
	"food_truck_plaza",
	"arcade_bazaar",
	"metro_skybridge_plaza",
]

const ROOM_INTERIOR_LANDMARK_SLUGS: PackedStringArray = [
	"fire_lookout",
	"wilderness_lodge",
	"timber_mill",
	"red_barn_windmill",
	"apple_orchard_market",
	"equestrian_ranch",
	"river_kayak_picnic",
	"country_fairground",
	"botanical_garden",
	"heritage_amphitheater",
	"golf_course_clubhouse",
	"water_tower",
	"planetarium",
	"clock_tower_plaza",
	"seafood_market",
	"boardwalk_marina",
	"aquarium",
	"arcade_bazaar",
	"coastal_lighthouse",
	"observation_dome",
	"historic_fort",
	"carnival_pier",
	"metro_skybridge_plaza",
]

const ALL_DISTRICT_SLUGS: PackedStringArray = [
	"frontier_forest",
	"rural_farmland",
	"rurban_estates",
	"suburban_neighborhood",
	"peri_urban_strip",
	"urban_city_blocks",
	"megalopolis_city_blocks",
]

const ALL_CAVE_SLUGS: PackedStringArray = [
	"whispering_crystal_caverns",
	"twin_falls_grotto",
	"bluff_hollow_smuggler_den",
	"glowshroom_warren",
	"basalt_tide_vault",
	"star_fort_catacombs",
	"alpine_tarn_shrine",
	"orchard_root_cellar",
	"cul_de_sac_bunker_hideout",
	"freight_yard_hidden_vault",
	"seawall_smuggler_arch",
	"stargazer_sub_vault",
]

var _started: bool = false
var _failures: Array[String] = []
var _catalog_assets_verified: int = 0
var _building_shells_verified: int = 0
var _props_verified: int = 0
var _floors_verified: int = 0
var _landmarks_verified: int = 0
var _districts_verified: int = 0
var _caves_verified: int = 0
var _cave_interiors_verified: int = 0


func _initialize() -> void:
	if _started:
		return
	_started = true
	call_deferred("_run_checks")


func _fail(msg: String) -> void:
	_failures.append(msg)
	push_error("FAIL: %s" % msg)


func _run_checks() -> void:
	_verify_legacy_absent()
	_verify_catalog_scenes()
	_verify_chaos_props()
	_verify_floor_scenes()
	_verify_landmarks()
	_verify_districts()
	_verify_caves_and_interiors()

	await _finish()


func _verify_legacy_absent() -> void:
	var legacy_abs: String = ProjectSettings.globalize_path(LEGACY_ITEMS_DIR_RES)
	if DirAccess.dir_exists_absolute(legacy_abs):
		_fail("Legacy res://scenes/items directory still exists at %s" % legacy_abs)

	for category in CANONICAL_CATEGORIES:
		for stale_slug in SUPERSEDED_CATALOG_SLUGS:
			var stale_path: String = "%s/%s/%s.tscn" % [CATALOG_ROOT_RES, category, stale_slug]
			if ResourceLoader.exists(stale_path) or FileAccess.file_exists(stale_path):
				_fail("Superseded composite/stale scene still exists: %s" % stale_path)


func _verify_catalog_scenes() -> void:
	var root_abs: String = ProjectSettings.globalize_path(CATALOG_ROOT_RES)
	var root_dir: DirAccess = DirAccess.open(root_abs)
	if root_dir == null:
		_fail("Missing canonical catalogue root directory: %s" % CATALOG_ROOT_RES)
		return

	# Ensure zero unexpected subdirectories live under res://scenes/catalog/.
	root_dir.list_dir_begin()
	var entry: String = root_dir.get_next()
	while not entry.is_empty():
		if not entry.begins_with(".") and root_dir.current_is_dir():
			if not CANONICAL_CATEGORIES.has(entry):
				_fail("Unexpected non-canonical category directory under %s: %s" % [CATALOG_ROOT_RES, entry])
		entry = root_dir.get_next()
	root_dir.list_dir_end()

	for category in CANONICAL_CATEGORIES:
		var cat_dir_res: String = "%s/%s" % [CATALOG_ROOT_RES, category]
		var tscn_files: PackedStringArray = _list_tscn_files(cat_dir_res)
		if tscn_files.is_empty():
			_fail("Catalogue category directory '%s' has 0 .tscn assets" % cat_dir_res)
			continue
		for file_name in tscn_files:
			var slug: String = file_name.get_basename()
			var scene_path: String = "%s/%s" % [cat_dir_res, file_name]
			_verify_single_catalog_asset(category, slug, scene_path)


func _verify_single_catalog_asset(category: String, slug: String, scene_path: String) -> void:
	var label: String = "catalog:%s/%s" % [category, slug]
	var inst: Node3D = _load_scene_root(scene_path, label)
	if inst == null:
		return

	if not _is_snake_case_slug(slug):
		_fail("%s: filename slug '%s' is not valid ASCII snake_case" % [label, slug])

	if not inst.has_meta("catalog_id"):
		_fail("%s: missing required metadata 'catalog_id'" % label)
	else:
		var meta_id: String = String(inst.get_meta("catalog_id"))
		if meta_id != slug:
			_fail("%s: metadata catalog_id='%s' does not match filename slug '%s'" % [label, meta_id, slug])

	if not inst.has_meta("catalog_category"):
		_fail("%s: missing required metadata 'catalog_category'" % label)
	else:
		var meta_cat: String = String(inst.get_meta("catalog_category"))
		if meta_cat != category:
			_fail("%s: metadata catalog_category='%s' does not match folder '%s'" % [label, meta_cat, category])

	var is_building: bool = category == "buildings"
	var is_indoor_asset: bool = (
		INDOOR_LEANING_CATEGORIES.has(category)
		and not OUTDOOR_SLUGS_IN_INDOOR_CATEGORIES.has(slug)
	)
	var is_skyline: bool = is_building and slug.begins_with("skyline_tower_")

	var scan: Dictionary = {
		"meshes": 0,
		"colliders": 0,
		"furn_cols": 0,
		"interior_nodes": 0,
		"rigid_bodies": 0,
		"embedded_instances": 0,
	}
	_scan_catalog_asset_node(inst, true, is_building, is_indoor_asset, is_skyline, label, scan)

	if int(scan["meshes"]) < 1:
		_fail("%s: catalogue scene has 0 MeshInstance3D nodes" % label)
	if int(scan["rigid_bodies"]) > 0:
		_fail("%s: static catalogue scene contains %d RigidBody3D(s)" % [label, int(scan["rigid_bodies"])])
	if int(scan["embedded_instances"]) > 0:
		_fail("%s: atomic catalogue asset embeds %d child scene instance(s)" % [label, int(scan["embedded_instances"])])

	if is_building:
		if int(scan["furn_cols"]) > 0:
			_fail("%s: building shell contains %d forbidden FurnCol_* collider(s)" % [label, int(scan["furn_cols"])])
		if int(scan["interior_nodes"]) > 0:
			_fail("%s: building shell contains %d forbidden *Interior node(s)" % [label, int(scan["interior_nodes"])])
		if slug != "farm_silo":
			var mount: Node = inst.get_node_or_null("InteriorMount")
			if mount == null or not (mount is Node3D) or mount.get_child_count() != 0:
				_fail("%s: enterable building shell must have an empty Node3D 'InteriorMount'" % label)
			if not inst.has_meta("floor_scene_paths"):
				_fail("%s: enterable building shell missing 'floor_scene_paths' metadata" % label)
		_building_shells_verified += 1

	_catalog_assets_verified += 1
	inst.free()


func _scan_catalog_asset_node(
	node: Node,
	is_root: bool,
	is_building: bool,
	is_indoor_asset: bool,
	is_skyline: bool,
	label: String,
	scan: Dictionary
) -> void:
	var nname: String = String(node.name)
	if not is_root:
		var child_scene_path: String = String(node.scene_file_path)
		if not child_scene_path.is_empty():
			scan["embedded_instances"] = int(scan["embedded_instances"]) + 1
		if nname.ends_with("Interior") or nname == "Objects" or nname.begins_with("InteriorCollision"):
			scan["interior_nodes"] = int(scan["interior_nodes"]) + 1
	if node is RigidBody3D:
		scan["rigid_bodies"] = int(scan["rigid_bodies"]) + 1

	if node is MeshInstance3D:
		var mi: MeshInstance3D = node as MeshInstance3D
		scan["meshes"] = int(scan["meshes"]) + 1
		_verify_catalog_mesh(mi, is_building, is_indoor_asset, is_skyline, label)

	if node is CollisionShape3D:
		var cs: CollisionShape3D = node as CollisionShape3D
		if nname.begins_with("FurnCol_"):
			scan["furn_cols"] = int(scan["furn_cols"]) + 1
		if cs.shape == null:
			_fail("%s: CollisionShape3D '%s' has null shape" % [label, cs.name])
		else:
			scan["colliders"] = int(scan["colliders"]) + 1

	for child in node.get_children():
		_scan_catalog_asset_node(child, false, is_building, is_indoor_asset, is_skyline, label, scan)


func _verify_catalog_mesh(
	mi: MeshInstance3D,
	is_building: bool,
	is_indoor_asset: bool,
	is_skyline: bool,
	label: String
) -> void:
	var mesh: Mesh = mi.mesh
	if mesh == null:
		_fail("%s: MeshInstance3D '%s' has null mesh" % [label, mi.name])
		return
	if mesh is PrimitiveMesh:
		_fail("%s: MeshInstance3D '%s' uses inline PrimitiveMesh (%s); must use externalized .res ArrayMesh" % [
			label, mi.name, mesh.get_class(),
		])
		return

	var mesh_path: String = mesh.resource_path
	var allowed_prefix: String = WORLD_MESH_PREFIX_RES if is_building else CATALOG_MESH_PREFIX_RES
	if not mesh_path.begins_with(allowed_prefix) or not mesh_path.ends_with(".res"):
		_fail("%s: MeshInstance3D '%s' mesh path '%s' must be externalized .res under %s" % [
			label, mi.name, mesh_path, allowed_prefix,
		])
	elif not ResourceLoader.exists(mesh_path):
		_fail("%s: MeshInstance3D '%s' mesh resource missing on disk: %s" % [label, mi.name, mesh_path])

	var surface_count: int = mesh.get_surface_count()
	if surface_count <= 0:
		_fail("%s: MeshInstance3D '%s' has 0 surfaces" % [label, mi.name])
	for s in range(surface_count):
		if mesh is ArrayMesh and (mesh as ArrayMesh).surface_get_array_len(s) <= 0:
			_fail("%s: MeshInstance3D '%s' surface %d has 0 vertices" % [label, mi.name, s])
		var mat: Material = mi.material_override
		if mat == null:
			mat = mi.get_surface_override_material(s)
		if mat == null:
			mat = mesh.surface_get_material(s)
		if mat == null:
			_fail("%s: MeshInstance3D '%s' surface %d has null material" % [label, mi.name, s])
		else:
			var mat_path: String = mat.resource_path
			if not mat_path.begins_with(MATERIALS_PREFIX_RES) or not mat_path.ends_with(".res"):
				_fail("%s: MeshInstance3D '%s' surface %d material '%s' must be externalized .res under %s" % [
					label, mi.name, s, mat_path, MATERIALS_PREFIX_RES,
				])

	var vis_m: float = mi.visibility_range_end
	if is_indoor_asset:
		if vis_m <= 0.0 or vis_m > INDOOR_MAX_VIS_RANGE_M:
			_fail("%s: indoor MeshInstance3D '%s' visibility_range_end=%.1f outside (0.0, %.1f]" % [
				label, mi.name, vis_m, INDOOR_MAX_VIS_RANGE_M,
			])
	elif is_skyline:
		if vis_m < 0.0 or vis_m > MAX_CATALOG_VIS_RANGE_M:
			_fail("%s: skyline MeshInstance3D '%s' visibility_range_end=%.1f outside [0.0, %.1f]" % [
				label, mi.name, vis_m, MAX_CATALOG_VIS_RANGE_M,
			])
	else:
		if vis_m <= 0.0 or vis_m > MAX_CATALOG_VIS_RANGE_M:
			_fail("%s: MeshInstance3D '%s' visibility_range_end=%.1f outside (0.0, %.1f]" % [
				label, mi.name, vis_m, MAX_CATALOG_VIS_RANGE_M,
			])


func _verify_chaos_props() -> void:
	var files: PackedStringArray = _list_tscn_files(PROPS_DIR_RES)
	if files.size() < MIN_CHAOS_PROP_COUNT:
		_fail("Expected >= %d chaos props under %s, found %d" % [MIN_CHAOS_PROP_COUNT, PROPS_DIR_RES, files.size()])
		return

	for file_name in files:
		if not file_name.begins_with("prop_"):
			continue
		var prop_path: String = "%s/%s" % [PROPS_DIR_RES, file_name]
		var label: String = "prop:%s" % file_name.get_basename()
		var inst: Node3D = _load_scene_root(prop_path, label)
		if inst == null:
			continue
		var rb: RigidBody3D = inst as RigidBody3D
		if rb == null:
			_fail("%s: chaos prop root is %s, expected RigidBody3D" % [label, inst.get_class()])
		else:
			if (rb.scale - Vector3.ONE).length() > UNIT_SCALE_EPSILON:
				_fail("%s: chaos prop root scale=%s must be Vector3.ONE" % [label, str(rb.scale)])
			if rb.physics_material_override == null:
				_fail("%s: chaos prop missing physics_material_override" % label)
		var prop_stats: Dictionary = {"meshes": 0, "colliders": 0}
		_scan_prop_node(inst, label, prop_stats)
		if int(prop_stats["meshes"]) < 1:
			_fail("%s: chaos prop has 0 MeshInstance3D nodes" % label)
		if int(prop_stats["colliders"]) < 1:
			_fail("%s: chaos prop has 0 valid CollisionShape3D nodes" % label)
		_props_verified += 1
		inst.free()


func _scan_prop_node(node: Node, label: String, stats: Dictionary) -> void:
	if node is MeshInstance3D:
		var mi: MeshInstance3D = node as MeshInstance3D
		stats["meshes"] = int(stats["meshes"]) + 1
		if mi.mesh == null or mi.mesh.get_surface_count() <= 0:
			_fail("%s: MeshInstance3D '%s' has null or empty mesh" % [label, mi.name])
	if node is CollisionShape3D:
		var cs: CollisionShape3D = node as CollisionShape3D
		if cs.shape == null:
			_fail("%s: CollisionShape3D '%s' has null shape" % [label, cs.name])
		else:
			stats["colliders"] = int(stats["colliders"]) + 1
	for child in node.get_children():
		_scan_prop_node(child, label, stats)


func _verify_floor_scenes() -> void:
	var files: PackedStringArray = _list_tscn_files(FLOOR_SCENES_DIR_RES)
	if files.size() < MIN_FLOOR_SCENE_COUNT:
		_fail("Expected >= %d floor scenes under %s, found %d" % [MIN_FLOOR_SCENE_COUNT, FLOOR_SCENES_DIR_RES, files.size()])
		return

	for file_name in files:
		var floor_path: String = "%s/%s" % [FLOOR_SCENES_DIR_RES, file_name]
		var label: String = "floor:%s" % file_name.get_basename()
		var inst: Node3D = _load_scene_root(floor_path, label)
		if inst == null:
			continue

		var arch: Node = inst.get_node_or_null("Architecture")
		if arch == null or not (arch is Node3D):
			_fail("%s: missing Architecture container" % label)
		else:
			var arch_mesh: MeshInstance3D = arch.get_node_or_null("ArchMesh") as MeshInstance3D
			if arch_mesh == null or arch_mesh.mesh == null:
				_fail("%s: missing Architecture/ArchMesh" % label)
			elif not arch_mesh.mesh.resource_path.begins_with(INTERIOR_MESH_PREFIX_RES):
				_fail("%s: Architecture/ArchMesh path '%s' does not start with %s" % [
					label, arch_mesh.mesh.resource_path, INTERIOR_MESH_PREFIX_RES,
				])
			var int_col: StaticBody3D = arch.get_node_or_null("InteriorCollision") as StaticBody3D
			if int_col == null:
				_fail("%s: missing Architecture/InteriorCollision StaticBody3D" % label)
			else:
				for col_child in int_col.get_children():
					if String(col_child.name).begins_with("FurnCol_"):
						_fail("%s: Architecture/InteriorCollision contains forbidden '%s'" % [label, col_child.name])

		var objects: Node = inst.get_node_or_null("Objects")
		if objects == null or not (objects is Node3D):
			_fail("%s: missing Objects container" % label)
		else:
			var cat_count: int = 0
			for obj_child in objects.get_children():
				var spath: String = String(obj_child.scene_file_path)
				if not spath.begins_with(CATALOG_PREFIX_RES):
					_fail("%s: Objects/%s has scene_file_path='%s', expected %s" % [label, obj_child.name, spath, CATALOG_PREFIX_RES])
				else:
					cat_count += 1
				if obj_child is StaticBody3D:
					var s: Vector3 = (obj_child as Node3D).scale
					if (s - Vector3.ONE).length() > UNIT_SCALE_EPSILON:
						_fail("%s: collidable Objects/%s has non-unit scale %s" % [label, obj_child.name, str(s)])
			if cat_count < 1:
				_fail("%s: Objects has %d catalogue instances, expected >= 1" % [label, cat_count])

		_floors_verified += 1
		inst.free()


func _verify_landmarks() -> void:
	for slug in ALL_LANDMARK_SLUGS:
		var path: String = "%s/%s.tscn" % [LANDMARKS_DIR_RES, slug]
		var label: String = "landmark:%s" % slug
		var inst: Node3D = _load_scene_root(path, label)
		if inst == null:
			continue

		var stats: Dictionary = {
			"catalog_instances": 0,
			"legacy_instances": 0,
			"furn_cols": 0,
			"objects_containers": 0,
			"objects_container_instances": 0,
		}
		_scan_world_scene_node(inst, true, label, stats)

		if int(stats["legacy_instances"]) > 0:
			_fail("%s: references %d legacy res://scenes/items/ instance(s)" % [label, int(stats["legacy_instances"])])
		if int(stats["furn_cols"]) > 0:
			_fail("%s: contains %d forbidden FurnCol_* collider(s)" % [label, int(stats["furn_cols"])])
		if int(stats["catalog_instances"]) < 1:
			_fail("%s: contains 0 ExtResource catalogue instances" % label)

		if ROOM_INTERIOR_LANDMARK_SLUGS.has(slug):
			if int(stats["objects_containers"]) < 1 or int(stats["objects_container_instances"]) < 1:
				_fail("%s: room-interior landmark missing populated sibling *Objects container with catalogue instances" % label)

		if slug == "city_art_museum":
			var arch: Node = inst.get_node_or_null("MuseumArchitecture")
			var objs: Node = inst.get_node_or_null("MuseumObjects")
			if arch == null or objs == null:
				_fail("%s: expected separated MuseumArchitecture and MuseumObjects sibling containers" % label)
			elif objs.get_child_count() < 10:
				_fail("%s: MuseumObjects expected >= 10 separated display fixtures (paintings/pedestals/ropes), found %d" % [label, objs.get_child_count()])

		_landmarks_verified += 1
		inst.free()


func _verify_districts() -> void:
	for slug in ALL_DISTRICT_SLUGS:
		var path: String = "%s/%s.tscn" % [DISTRICTS_DIR_RES, slug]
		var label: String = "district:%s" % slug
		var inst: Node3D = _load_scene_root(path, label)
		if inst == null:
			continue

		var stats: Dictionary = {
			"catalog_instances": 0,
			"legacy_instances": 0,
			"furn_cols": 0,
			"objects_containers": 0,
			"objects_container_instances": 0,
		}
		var seen_paths: Dictionary = {}
		_scan_world_scene_node(inst, true, label, stats, seen_paths)

		if int(stats["legacy_instances"]) > 0:
			_fail("%s: references %d legacy res://scenes/items/ instance(s)" % [label, int(stats["legacy_instances"])])
		if int(stats["furn_cols"]) > 0:
			_fail("%s: contains %d forbidden FurnCol_* collider(s)" % [label, int(stats["furn_cols"])])
		if int(stats["catalog_instances"]) < MIN_DISTRICT_CATALOG_INSTANCES:
			_fail("%s: expected >= %d catalogue instances, found %d" % [
				label, MIN_DISTRICT_CATALOG_INSTANCES, int(stats["catalog_instances"]),
			])

		if slug == "rural_farmland":
			if not seen_paths.has("res://scenes/catalog/buildings/farm_shed.tscn"):
				_fail("%s: missing decomposed farm_shed.tscn sibling instances" % label)
			if not seen_paths.has("res://scenes/catalog/buildings/farm_silo.tscn"):
				_fail("%s: missing decomposed farm_silo.tscn sibling instances" % label)
		elif slug == "suburban_neighborhood":
			if not seen_paths.has("res://scenes/catalog/decor/window_flower_box.tscn"):
				_fail("%s: missing separated window_flower_box.tscn sibling instances" % label)
		elif slug == "urban_city_blocks":
			if not seen_paths.has("res://scenes/catalog/furniture/cafe_bistro_table.tscn"):
				_fail("%s: missing decomposed cafe_bistro_table.tscn instances" % label)
			if not seen_paths.has("res://scenes/catalog/outdoor/cafe_patio_umbrella.tscn"):
				_fail("%s: missing decomposed cafe_patio_umbrella.tscn instances" % label)
		elif slug == "megalopolis_city_blocks":
			if not seen_paths.has("res://scenes/catalog/foliage/potted_mini_tree.tscn"):
				_fail("%s: missing separated potted_mini_tree.tscn building accessories" % label)

		_districts_verified += 1
		inst.free()


func _verify_caves_and_interiors() -> void:
	for slug in ALL_CAVE_SLUGS:
		var ext_path: String = "%s/%s.tscn" % [CAVES_DIR_RES, slug]
		var ext_label: String = "cave_ext:%s" % slug
		var ext_inst: Node3D = _load_scene_root(ext_path, ext_label)
		if ext_inst != null:
			var ext_objs: Node = ext_inst.get_node_or_null("ExteriorObjects")
			if ext_objs == null or not (ext_objs is Node3D):
				_fail("%s: missing ExteriorObjects container" % ext_label)
			else:
				_verify_cave_objects_container(ext_objs as Node3D, ext_label)
			var mount: Node = ext_inst.get_node_or_null("InteriorMount")
			if mount == null or mount.get_child_count() != 0:
				_fail("%s: expected empty InteriorMount on cave exterior" % ext_label)
			_caves_verified += 1
			ext_inst.free()

		var int_path: String = "%s/%s_interior.tscn" % [CAVE_INTERIORS_DIR_RES, slug]
		var int_label: String = "cave_int:%s" % slug
		var int_inst: Node3D = _load_scene_root(int_path, int_label)
		if int_inst != null:
			var int_objs: Node = int_inst.get_node_or_null("InteriorObjects")
			if int_objs == null or not (int_objs is Node3D):
				_fail("%s: missing InteriorObjects container" % int_label)
			else:
				_verify_cave_objects_container(int_objs as Node3D, int_label)
			var relic: Node = int_inst.find_child("SecretRelic", true, false)
			if relic == null or not (relic is Node3D):
				_fail("%s: missing required 'SecretRelic' Node3D" % int_label)
			elif String(relic.scene_file_path) != "res://scenes/catalog/gags/secret_relic.tscn":
				_fail("%s: SecretRelic must be instanced from res://scenes/catalog/gags/secret_relic.tscn, got '%s'" % [
					int_label, String(relic.scene_file_path),
				])
			_cave_interiors_verified += 1
			int_inst.free()


func _verify_cave_objects_container(container: Node3D, label: String) -> void:
	var count: int = 0
	for child in container.get_children():
		var spath: String = String(child.scene_file_path)
		if not spath.begins_with(CATALOG_PREFIX_RES):
			_fail("%s: %s/%s has scene_file_path='%s', expected %s" % [
				label, container.name, child.name, spath, CATALOG_PREFIX_RES,
			])
		else:
			count += 1
		if child is StaticBody3D:
			var s: Vector3 = (child as Node3D).scale
			if (s - Vector3.ONE).length() > UNIT_SCALE_EPSILON:
				_fail("%s: collidable cave object '%s' has non-unit scale %s" % [label, child.name, str(s)])
	if count < 1:
		_fail("%s: %s has 0 ExtResource catalogue instances" % [label, container.name])


func _scan_world_scene_node(
	node: Node,
	is_root: bool,
	label: String,
	stats: Dictionary,
	seen_paths: Dictionary = {}
) -> void:
	var nname: String = String(node.name)
	if not is_root:
		var spath: String = String(node.scene_file_path)
		if spath.begins_with(CATALOG_PREFIX_RES):
			stats["catalog_instances"] = int(stats["catalog_instances"]) + 1
			seen_paths[spath] = true
			return
		if spath.begins_with(LEGACY_ITEMS_DIR_RES + "/"):
			stats["legacy_instances"] = int(stats["legacy_instances"]) + 1
			return
		if node is Node3D and nname.ends_with("Objects") and node.get_parent() != null and node.get_parent().get_parent() == null:
			stats["objects_containers"] = int(stats["objects_containers"]) + 1
			for obj_child in node.get_children():
				if String(obj_child.scene_file_path).begins_with(CATALOG_PREFIX_RES):
					stats["objects_container_instances"] = int(stats["objects_container_instances"]) + 1
	if node is CollisionShape3D and nname.begins_with("FurnCol_"):
		stats["furn_cols"] = int(stats["furn_cols"]) + 1
	for child in node.get_children():
		_scan_world_scene_node(child, false, label, stats, seen_paths)


func _list_tscn_files(dir_res: String) -> PackedStringArray:
	var files: PackedStringArray = PackedStringArray()
	var abs_path: String = ProjectSettings.globalize_path(dir_res)
	var dir: DirAccess = DirAccess.open(abs_path)
	if dir == null:
		return files
	dir.list_dir_begin()
	var name: String = dir.get_next()
	while not name.is_empty():
		if not dir.current_is_dir() and name.ends_with(".tscn"):
			files.append(name)
		name = dir.get_next()
	dir.list_dir_end()
	files.sort()
	return files


func _is_snake_case_slug(s: String) -> bool:
	if s.is_empty() or s.begins_with("_") or s.ends_with("_") or s.contains("__"):
		return false
	for i in range(s.length()):
		var c: int = s.unicode_at(i)
		var is_lower: bool = c >= 97 and c <= 122
		var is_digit: bool = c >= 48 and c <= 57
		var is_under: bool = c == 95
		if not (is_lower or is_digit or is_under):
			return false
	return true


func _load_scene_root(scene_path: String, label: String) -> Node3D:
	if not ResourceLoader.exists(scene_path):
		_fail("%s: missing scene file %s" % [label, scene_path])
		return null
	var packed: PackedScene = ResourceLoader.load(scene_path) as PackedScene
	if packed == null:
		_fail("%s: failed to load PackedScene %s" % [label, scene_path])
		return null
	var inst: Node = packed.instantiate()
	if inst == null:
		_fail("%s: PackedScene.instantiate() returned null for %s" % [label, scene_path])
		return null
	var n3d: Node3D = inst as Node3D
	if n3d == null:
		_fail("%s: root node of %s is %s, expected Node3D" % [label, scene_path, inst.get_class()])
		inst.free()
		return null
	return n3d


func _finish() -> void:
	for _i in range(EXIT_DRAIN_FRAMES):
		await process_frame

	var orphans: int = int(Performance.get_monitor(Performance.OBJECT_ORPHAN_NODE_COUNT))
	if orphans != 0:
		_fail("Orphan nodes detected after teardown: %d" % orphans)

	var summary: String = (
		"catalog=%d buildings=%d props=%d floors=%d landmarks=%d/%d districts=%d/%d caves=%d/%d cave_int=%d/%d orphans=%d failures=%d"
		% [
			_catalog_assets_verified,
			_building_shells_verified,
			_props_verified,
			_floors_verified,
			_landmarks_verified,
			ALL_LANDMARK_SLUGS.size(),
			_districts_verified,
			ALL_DISTRICT_SLUGS.size(),
			_caves_verified,
			ALL_CAVE_SLUGS.size(),
			_cave_interiors_verified,
			ALL_CAVE_SLUGS.size(),
			orphans,
			_failures.size(),
		]
	)
	if _failures.is_empty():
		print("PASS: test_asset_catalog (%s)" % summary)
		quit(0)
	else:
		push_error("FAIL: test_asset_catalog (%s)" % summary)
		quit(1)
