## Headless verification check asserting all 27 enterable building shells (3 midrises, 3 megablocks,
## 9 skyline towers, 4 neighborhood houses, farm shed, 3 suburban houses, log cabin, 3 strip shops),
## all standalone streamable floor scenes under res://scenes/world/interiors/, all 23 furnished
## landmarks, and all 20 interior PBR materials load cleanly with pure-architecture shells,
## Architecture/InteriorCollision (zero FurnCol_*), separated Objects with ExtResource catalogue
## instances, canonical streaming metadata, hollow ShellCollision, unobstructed +Z doorways,
## stairwell continuity, and valid visibility cull tiers.
extends SceneTree

const BUILDINGS_DIR_RES: String = "res://scenes/catalog/buildings"
const INTERIORS_DIR_RES: String = "res://scenes/world/interiors"
const LANDMARKS_DIR_RES: String = "res://scenes/world/landmarks"
const MATERIALS_DIR_RES: String = "res://assets/world/materials"
const CATALOG_SCENES_PREFIX_RES: String = "res://scenes/catalog/"
const CATALOG_MESH_PREFIX_RES: String = "res://assets/world/meshes/catalog/"
const INTERIOR_MESH_PREFIX_RES: String = "res://assets/world/meshes/interiors/"
const LANDMARK_ASSETS_PREFIX_RES: String = "res://assets/world/landmarks/"
const LEGACY_ITEMS_DIR_RES: String = "res://scenes/items"
const STALE_SCENES_RES: PackedStringArray = [
	"res://scenes/catalog/buildings/urban_midrise_terracotta.tscn",
	"res://scenes/catalog/buildings/farm_silo_shed.tscn",
	"res://scenes/items/buildings/urban_midrise_terracotta.tscn",
]

const DISTRICT_MAX_INTERIOR_VIS_RANGE_M: float = 120.0
const LANDMARK_MAX_INTERIOR_VIS_RANGE_M: float = 195.0
const SKYLINE_MAX_INTERIOR_VIS_RANGE_M: float = 220.0
const DOOR_PROBE_HEIGHT_ABOVE_FLOOR_M: float = 1.0
const DOOR_INSIDE_OFFSET_M: float = 0.65
const FOOTPRINT_SPAN_MARGIN_M: float = 0.5
const FULL_BOX_MIN_HEIGHT_M: float = 2.0
const UNIT_SCALE_EPSILON: float = 0.01
const MIN_INTERIOR_COLLIDERS_PER_FLOOR: int = 1
const MIN_INTERIOR_COLLIDERS_PER_LANDMARK: int = 2
const MIN_BUSINESS_FLOOR_COUNT: int = 4
const COLLIDER_OVERLAP_TOLERANCE_M: float = 0.01
const FLOOR_INLAY_TOP_Y_M: float = 0.012
const FLOOR_MAT_MIN_Y_M: float = 0.0145
const EXIT_DRAIN_FRAMES: int = 2

const REQUIRED_STREAM_META_KEYS: PackedStringArray = [
	"building_slug",
	"floor_count",
	"base_floor_y_m",
	"floor_heights_m",
	"floor_scene_paths",
	"footprint_radius_m",
	"allow_interior_lights",
]

const INTERIOR_MATERIAL_SLUGS: PackedStringArray = [
	"drywall_white",
	"ceramic_tile",
	"bathroom_tile",
	"carpet_beige",
	"carpet_office",
	"hardwood_floor",
	"porcelain_white",
	"counter_granite",
	"fabric_upholstery",
	"bedding_blue",
	"bedding_warm",
	"cardboard_box",
	"screen_dark",
	"brass_trim",
	"chalkboard_slate",
	"wainscot_wood",
	"mirror_chrome",
	"marble_tile",
	"rug_pattern",
	"warm_lamp_glow",
]

const FURNISHED_LANDMARK_SLUGS: PackedStringArray = [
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
	"seafood_market",
	"boardwalk_marina",
	"arcade_bazaar",
	"coastal_lighthouse",
	"observation_dome",
	"historic_fort",
	"carnival_pier",
	"metro_skybridge_plaza",
	"planetarium",
	"aquarium",
	"clock_tower_plaza",
]

const SKYLINE_TOWER_COUNT: int = 9
const SKYLINE_TOWER_WIDTHS_M: PackedFloat32Array = [
	24.0, 28.0, 26.0, 30.0, 26.0, 24.0, 28.0, 28.0, 26.0,
]

var _failures: Array[String] = []
var _started: bool = false
var _prefabs_verified: int = 0
var _floor_scenes_verified: int = 0
var _landmarks_verified: int = 0
var _materials_verified: int = 0
var _total_interior_meshes: int = 0
var _total_interior_colliders: int = 0
var _total_catalog_objects: int = 0
var _verified_floor_scene_cache: Dictionary = {}


func _initialize() -> void:
	if _started:
		return
	_started = true
	call_deferred("_run_checks")


func _fail(msg: String) -> void:
	_failures.append(msg)
	push_error("FAIL: %s" % msg)


func _build_prefab_specs() -> Array[Dictionary]:
	var specs: Array[Dictionary] = [
		# 7 landmark-instanced building shells (floor top y = 0.24 m, front wall centered at +depth/2).
		{
			"slug": "suburban_house_yellow",
			"category": "landmark_prefab",
			"is_business": false,
			"width_m": 10.0,
			"depth_m": 8.5,
			"floor_y_m": 0.24,
			"door_z_m": 4.25,
			"max_vis_m": LANDMARK_MAX_INTERIOR_VIS_RANGE_M,
		},
		{
			"slug": "suburban_house_blue",
			"category": "landmark_prefab",
			"is_business": false,
			"width_m": 10.0,
			"depth_m": 8.5,
			"floor_y_m": 0.24,
			"door_z_m": 4.25,
			"max_vis_m": LANDMARK_MAX_INTERIOR_VIS_RANGE_M,
		},
		{
			"slug": "suburban_house_mint",
			"category": "landmark_prefab",
			"is_business": false,
			"width_m": 10.0,
			"depth_m": 8.5,
			"floor_y_m": 0.24,
			"door_z_m": 4.25,
			"max_vis_m": LANDMARK_MAX_INTERIOR_VIS_RANGE_M,
		},
		{
			"slug": "log_cabin",
			"category": "landmark_prefab",
			"is_business": false,
			"width_m": 7.4,
			"depth_m": 6.4,
			"floor_y_m": 0.24,
			"door_z_m": 3.20,
			"max_vis_m": LANDMARK_MAX_INTERIOR_VIS_RANGE_M,
		},
		{
			"slug": "strip_shop_blue",
			"category": "landmark_prefab",
			"is_business": false,
			"width_m": 13.5,
			"depth_m": 11.5,
			"floor_y_m": 0.24,
			"door_z_m": 5.75,
			"max_vis_m": LANDMARK_MAX_INTERIOR_VIS_RANGE_M,
		},
		{
			"slug": "strip_shop_yellow",
			"category": "landmark_prefab",
			"is_business": false,
			"width_m": 13.5,
			"depth_m": 11.5,
			"floor_y_m": 0.24,
			"door_z_m": 5.75,
			"max_vis_m": LANDMARK_MAX_INTERIOR_VIS_RANGE_M,
		},
		{
			"slug": "strip_shop_coral",
			"category": "landmark_prefab",
			"is_business": false,
			"width_m": 13.5,
			"depth_m": 11.5,
			"floor_y_m": 0.24,
			"door_z_m": 5.75,
			"max_vis_m": LANDMARK_MAX_INTERIOR_VIS_RANGE_M,
		},
		# 11 district building shells (canonical hollow shell dimensions; farm_shed separated from farm_silo).
		{
			"slug": "neighborhood_house_cream",
			"category": "district",
			"is_business": false,
			"width_m": 9.8,
			"depth_m": 8.6,
			"floor_y_m": 0.85,
			"door_z_m": 4.125,
			"max_vis_m": DISTRICT_MAX_INTERIOR_VIS_RANGE_M,
		},
		{
			"slug": "neighborhood_house_yellow",
			"category": "district",
			"is_business": false,
			"width_m": 9.8,
			"depth_m": 8.6,
			"floor_y_m": 0.85,
			"door_z_m": 4.125,
			"max_vis_m": DISTRICT_MAX_INTERIOR_VIS_RANGE_M,
		},
		{
			"slug": "neighborhood_house_blue",
			"category": "district",
			"is_business": false,
			"width_m": 9.8,
			"depth_m": 8.6,
			"floor_y_m": 0.85,
			"door_z_m": 4.125,
			"max_vis_m": DISTRICT_MAX_INTERIOR_VIS_RANGE_M,
		},
		{
			"slug": "neighborhood_house_mint",
			"category": "district",
			"is_business": false,
			"width_m": 9.8,
			"depth_m": 8.6,
			"floor_y_m": 0.85,
			"door_z_m": 4.125,
			"max_vis_m": DISTRICT_MAX_INTERIOR_VIS_RANGE_M,
		},
		{
			"slug": "farm_shed",
			"category": "district",
			"is_business": false,
			"width_m": 6.6,
			"depth_m": 4.8,
			"floor_y_m": 0.85,
			"door_z_m": 2.25,
			"max_vis_m": DISTRICT_MAX_INTERIOR_VIS_RANGE_M,
		},
		{
			"slug": "urban_midrise_brick",
			"category": "business_midrise",
			"is_business": true,
			"width_m": 13.0,
			"depth_m": 11.0,
			"floor_y_m": 0.90,
			"door_z_m": 5.30,
			"max_vis_m": DISTRICT_MAX_INTERIOR_VIS_RANGE_M,
		},
		{
			"slug": "urban_midrise_eco",
			"category": "business_midrise",
			"is_business": true,
			"width_m": 13.0,
			"depth_m": 11.0,
			"floor_y_m": 0.90,
			"door_z_m": 5.30,
			"max_vis_m": DISTRICT_MAX_INTERIOR_VIS_RANGE_M,
		},
		{
			"slug": "urban_midrise_cream",
			"category": "business_midrise",
			"is_business": true,
			"width_m": 13.0,
			"depth_m": 11.0,
			"floor_y_m": 0.90,
			"door_z_m": 5.30,
			"max_vis_m": DISTRICT_MAX_INTERIOR_VIS_RANGE_M,
		},
		{
			"slug": "mega_block_art_deco",
			"category": "business_highrise",
			"is_business": true,
			"width_m": 22.0,
			"depth_m": 19.0,
			"floor_y_m": 1.20,
			"door_z_m": 9.25,
			"max_vis_m": DISTRICT_MAX_INTERIOR_VIS_RANGE_M,
		},
		{
			"slug": "mega_block_glass",
			"category": "business_highrise",
			"is_business": true,
			"width_m": 22.0,
			"depth_m": 19.0,
			"floor_y_m": 1.20,
			"door_z_m": 9.25,
			"max_vis_m": DISTRICT_MAX_INTERIOR_VIS_RANGE_M,
		},
		{
			"slug": "mega_block_slate",
			"category": "business_highrise",
			"is_business": true,
			"width_m": 22.0,
			"depth_m": 19.0,
			"floor_y_m": 1.20,
			"door_z_m": 9.25,
			"max_vis_m": DISTRICT_MAX_INTERIOR_VIS_RANGE_M,
		},
	]

	for i in range(SKYLINE_TOWER_COUNT):
		var w_m: float = SKYLINE_TOWER_WIDTHS_M[i]
		specs.append({
			"slug": "skyline_tower_%02d" % (i + 1),
			"category": "skyline_tower",
			"is_business": true,
			"width_m": w_m,
			"depth_m": w_m,
			"floor_y_m": -1.0,
			"door_z_m": -1.0,
			"max_vis_m": SKYLINE_MAX_INTERIOR_VIS_RANGE_M,
		})

	return specs


func _run_checks() -> void:
	_verify_stale_scenes_absent()
	_verify_materials()
	_verify_building_prefabs()
	_verify_landmarks()

	var total_prefabs: int = _build_prefab_specs().size()
	var summary: String = (
		"prefabs=%d/%d floor_scenes=%d landmarks=%d/%d materials=%d/%d interior_meshes=%d interior_colliders=%d catalog_objects=%d failures=%d"
		% [
			_prefabs_verified,
			total_prefabs,
			_floor_scenes_verified,
			_landmarks_verified,
			FURNISHED_LANDMARK_SLUGS.size(),
			_materials_verified,
			INTERIOR_MATERIAL_SLUGS.size(),
			_total_interior_meshes,
			_total_interior_colliders,
			_total_catalog_objects,
			_failures.size(),
		]
	)
	if _failures.is_empty():
		print("PASS: test_building_interiors (%s)" % summary)
	else:
		push_error("FAIL: test_building_interiors (%s)" % summary)

	await _finish()


func _verify_stale_scenes_absent() -> void:
	var legacy_abs: String = ProjectSettings.globalize_path(LEGACY_ITEMS_DIR_RES)
	if DirAccess.dir_exists_absolute(legacy_abs):
		_fail("Legacy directory must be deleted: %s" % LEGACY_ITEMS_DIR_RES)
	for stale_path in STALE_SCENES_RES:
		if ResourceLoader.exists(stale_path) or FileAccess.file_exists(stale_path):
			_fail("Stale superseded scene must be deleted: %s" % stale_path)


func _verify_materials() -> void:
	for slug in INTERIOR_MATERIAL_SLUGS:
		var mat_path: String = "%s/%s.res" % [MATERIALS_DIR_RES, slug]
		if not ResourceLoader.exists(mat_path):
			_fail("Missing interior PBR material resource: %s" % mat_path)
			continue
		var res: Resource = ResourceLoader.load(mat_path)
		if res == null:
			_fail("Failed to load interior PBR material resource: %s" % mat_path)
			continue
		var std_mat: StandardMaterial3D = res as StandardMaterial3D
		if std_mat == null:
			_fail("Expected StandardMaterial3D at %s, got %s" % [mat_path, res.get_class()])
			continue
		if std_mat.albedo_texture == null:
			_fail("Interior PBR material %s has null albedo_texture" % mat_path)
			continue
		if std_mat.albedo_texture.get_width() <= 0 or std_mat.albedo_texture.get_height() <= 0:
			_fail("Interior PBR material %s has empty albedo_texture dimensions" % mat_path)
			continue
		_materials_verified += 1


func _verify_building_prefabs() -> void:
	var specs: Array[Dictionary] = _build_prefab_specs()
	for spec in specs:
		_verify_prefab_scene(spec)


func _verify_prefab_scene(spec: Dictionary) -> void:
	var slug: String = String(spec["slug"])
	var category: String = String(spec["category"])
	var is_business: bool = bool(spec["is_business"])
	var max_vis_m: float = float(spec["max_vis_m"])
	var scene_path: String = "%s/%s.tscn" % [BUILDINGS_DIR_RES, slug]
	var label: String = "prefab:%s" % slug

	var inst: Node3D = _load_scene_root(scene_path, label)
	if inst == null:
		return

	var stream_meta: Dictionary = _verify_streaming_metadata(inst, spec, label)
	_verify_empty_interior_mount(inst, label)

	var stats: Dictionary = _new_scan_stats()
	var colliders: Array[Dictionary] = []
	_scan_shell_tree(inst, Transform3D.IDENTITY, true, label, stats, colliders)

	# Building shells must be pure architecture: zero inline interiors, zero furniture colliders, zero props.
	if int(stats["interior_nodes"]) > 0:
		_fail("%s: building shell contains %d inline Interior node(s); interiors must be streamed from %s" % [label, int(stats["interior_nodes"]), INTERIORS_DIR_RES])
	if int(stats["interior_collision_bodies"]) > 0:
		_fail("%s: building shell contains %d inline InteriorCollision body(s)" % [label, int(stats["interior_collision_bodies"])])
	if int(stats["furn_col_shapes"]) > 0:
		_fail("%s: building shell contains %d forbidden FurnCol_* shape(s)" % [label, int(stats["furn_col_shapes"])])
	if int(stats["embedded_catalog_nodes"]) > 0:
		_fail("%s: building shell embeds %d child catalogue/prop instance(s); objects must be siblings" % [label, int(stats["embedded_catalog_nodes"])])
	if int(stats["rigid_bodies"]) > 0:
		_fail("%s: building shell contains %d RigidBody3D(s), expected 0" % [label, int(stats["rigid_bodies"])])
	if category != "landmark_prefab" and int(stats["omni_lights"]) > 0:
		_fail("%s: district/skyline shell has %d OmniLight3D(s), expected 0" % [label, int(stats["omni_lights"])])
	if category != "landmark_prefab" and int(stats["reflection_probes"]) > 0:
		_fail("%s: district/skyline shell has %d ReflectionProbe(s), expected 0" % [label, int(stats["reflection_probes"])])

	if is_business:
		_verify_hollow_business_shell(spec, stats, colliders, stream_meta, label)

	var floor_y_m: float = float(spec["floor_y_m"])
	var door_z_m: float = float(spec["door_z_m"])
	if floor_y_m < 0.0 and stream_meta.has("base_floor_y_m"):
		floor_y_m = float(stream_meta["base_floor_y_m"])
	if door_z_m > 0.0:
		_check_prefab_doorway_clear(float(spec["width_m"]), float(spec["depth_m"]), floor_y_m, door_z_m, colliders, label)

	if stream_meta.has("floor_scene_paths"):
		var floor_paths: PackedStringArray = stream_meta["floor_scene_paths"] as PackedStringArray
		var floor_heights: PackedFloat32Array = stream_meta["floor_heights_m"] as PackedFloat32Array
		_verify_prefab_floor_scenes(slug, is_business, max_vis_m, floor_paths, floor_heights, label)

	_prefabs_verified += 1
	inst.free()


func _verify_streaming_metadata(inst: Node3D, spec: Dictionary, label: String) -> Dictionary:
	var slug: String = String(spec["slug"])
	var is_business: bool = bool(spec["is_business"])
	var out: Dictionary = {}

	for key in REQUIRED_STREAM_META_KEYS:
		if not inst.has_meta(key):
			_fail("%s: missing required streaming metadata '%s'" % [label, key])

	if inst.has_meta("building_slug"):
		var meta_slug: Variant = inst.get_meta("building_slug")
		if typeof(meta_slug) != TYPE_STRING or String(meta_slug).is_empty():
			_fail("%s: metadata 'building_slug' must be non-empty String, got %s" % [label, str(meta_slug)])
		elif String(meta_slug) != slug:
			_fail("%s: metadata 'building_slug'='%s' does not match prefab slug '%s'" % [label, String(meta_slug), slug])
		out["building_slug"] = String(meta_slug)

	var floor_count: int = 0
	if inst.has_meta("floor_count"):
		var meta_fc: Variant = inst.get_meta("floor_count")
		if typeof(meta_fc) != TYPE_INT or int(meta_fc) < 1:
			_fail("%s: metadata 'floor_count' must be int >= 1, got %s" % [label, str(meta_fc)])
		else:
			floor_count = int(meta_fc)
			if is_business and floor_count < MIN_BUSINESS_FLOOR_COUNT:
				_fail("%s: business building has floor_count=%d, expected >= %d" % [label, floor_count, MIN_BUSINESS_FLOOR_COUNT])
			out["floor_count"] = floor_count

	if inst.has_meta("base_floor_y_m"):
		var meta_by: Variant = inst.get_meta("base_floor_y_m")
		if typeof(meta_by) != TYPE_FLOAT and typeof(meta_by) != TYPE_INT:
			_fail("%s: metadata 'base_floor_y_m' must be float, got %s" % [label, str(meta_by)])
		else:
			out["base_floor_y_m"] = float(meta_by)

	if inst.has_meta("footprint_radius_m"):
		var meta_fr: Variant = inst.get_meta("footprint_radius_m")
		if (typeof(meta_fr) != TYPE_FLOAT and typeof(meta_fr) != TYPE_INT) or float(meta_fr) <= 0.0:
			_fail("%s: metadata 'footprint_radius_m' must be float > 0.0, got %s" % [label, str(meta_fr)])
		else:
			out["footprint_radius_m"] = float(meta_fr)

	if inst.has_meta("allow_interior_lights"):
		var meta_al: Variant = inst.get_meta("allow_interior_lights")
		if typeof(meta_al) != TYPE_BOOL:
			_fail("%s: metadata 'allow_interior_lights' must be bool, got %s" % [label, str(meta_al)])
		else:
			out["allow_interior_lights"] = bool(meta_al)

	if inst.has_meta("floor_heights_m"):
		var raw_fh: Variant = inst.get_meta("floor_heights_m")
		if raw_fh is PackedFloat32Array:
			var fh: PackedFloat32Array = raw_fh as PackedFloat32Array
			if floor_count > 0 and fh.size() != floor_count:
				_fail("%s: floor_heights_m len=%d != floor_count=%d" % [label, fh.size(), floor_count])
			for i in range(1, fh.size()):
				if fh[i] <= fh[i - 1]:
					_fail("%s: floor_heights_m not strictly increasing at index %d (%.3f <= %.3f)" % [label, i, fh[i], fh[i - 1]])
			out["floor_heights_m"] = fh
		else:
			_fail("%s: metadata 'floor_heights_m' must be PackedFloat32Array, got type %d" % [label, typeof(raw_fh)])

	if inst.has_meta("floor_scene_paths"):
		var raw_fp: Variant = inst.get_meta("floor_scene_paths")
		if raw_fp is PackedStringArray:
			var fp: PackedStringArray = raw_fp as PackedStringArray
			if floor_count > 0 and fp.size() != floor_count:
				_fail("%s: floor_scene_paths len=%d != floor_count=%d" % [label, fp.size(), floor_count])
			var expected_dir_prefix: String = INTERIORS_DIR_RES + "/"
			for i in range(fp.size()):
				var p: String = fp[i]
				if p.is_empty():
					_fail("%s: floor_scene_paths[%d] is empty" % [label, i])
				elif not p.begins_with(expected_dir_prefix):
					_fail("%s: floor_scene_paths[%d]='%s' must reside under %s" % [label, i, p, expected_dir_prefix])
				elif not ResourceLoader.exists(p):
					_fail("%s: floor_scene_paths[%d] missing scene: %s" % [label, i, p])
			out["floor_scene_paths"] = fp
		else:
			_fail("%s: metadata 'floor_scene_paths' must be PackedStringArray, got type %d" % [label, typeof(raw_fp)])

	return out


func _verify_empty_interior_mount(inst: Node3D, label: String) -> void:
	var mount: Node = inst.get_node_or_null("InteriorMount")
	if mount == null:
		_fail("%s: missing required child Node3D 'InteriorMount'" % label)
		return
	if not (mount is Node3D):
		_fail("%s: 'InteriorMount' must be Node3D, got %s" % [label, mount.get_class()])
		return
	if mount.get_child_count() != 0:
		_fail("%s: 'InteriorMount' must start empty, found %d child(ren)" % [label, mount.get_child_count()])


func _verify_hollow_business_shell(
	spec: Dictionary,
	stats: Dictionary,
	colliders: Array[Dictionary],
	stream_meta: Dictionary,
	label: String
) -> void:
	if int(stats["upper_solid_nodes"]) > 0:
		_fail("%s: business building shell contains %d forbidden 'UpperSolid' node(s)" % [label, int(stats["upper_solid_nodes"])])

	var width_m: float = float(spec["width_m"])
	var depth_m: float = float(spec["depth_m"])
	var floor_heights: PackedFloat32Array = stream_meta.get("floor_heights_m", PackedFloat32Array()) as PackedFloat32Array
	var base_y_m: float = float(stream_meta.get("base_floor_y_m", float(spec["floor_y_m"])))

	for entry in colliders:
		var col_name: String = "%s/%s" % [String(entry["parent_name"]), String(entry["name"])]
		var shape: Shape3D = entry["shape"] as Shape3D
		if not (shape is BoxShape3D):
			continue
		var xform: Transform3D = entry["xform"] as Transform3D
		var box: BoxShape3D = shape as BoxShape3D
		var scaled_size: Vector3 = box.size * xform.basis.get_scale().abs()
		var min_y: float = xform.origin.y - scaled_size.y * 0.5
		var max_y: float = xform.origin.y + scaled_size.y * 0.5

		# Foundation plinth is allowed to be full-footprint ONLY strictly below/flush with base_floor_y_m.
		if String(entry["name"]) == "PlinthFloor":
			if max_y > base_y_m + 0.05:
				_fail(
					"%s: ShellCollision/PlinthFloor top y=%.2f rises above base_floor_y_m=%.2f"
					% [label, max_y, base_y_m]
				)
			continue

		if (
			scaled_size.x >= width_m - FOOTPRINT_SPAN_MARGIN_M
			and scaled_size.z >= depth_m - FOOTPRINT_SPAN_MARGIN_M
			and scaled_size.y >= FULL_BOX_MIN_HEIGHT_M
			and max_y > base_y_m + 0.05
		):
			_fail(
				"%s: hollow business ShellCollision contains full-footprint solid block '%s' (size=%s, y=[%.2f, %.2f])"
				% [label, col_name, str(scaled_size), min_y, max_y]
			)
			continue

		# Check no slab-like box blocks the upper-floor interior volume center at chest height.
		if scaled_size.x >= width_m * 0.7 and scaled_size.z >= depth_m * 0.7 and scaled_size.y >= 1.5:
			if max_y > base_y_m + 0.5 and min_y < base_y_m + 200.0:
				for fi in range(floor_heights.size()):
					var probe_y: float = floor_heights[fi] + 1.2
					if probe_y >= min_y and probe_y <= max_y:
						_fail(
							"%s: ShellCollision '%s' (y=[%.2f, %.2f]) blocks interior of Floor_%02d (probe y=%.2f)"
							% [label, col_name, min_y, max_y, fi, probe_y]
						)
						break


func _verify_prefab_floor_scenes(
	_slug: String,
	is_business: bool,
	max_vis_m: float,
	floor_paths: PackedStringArray,
	floor_heights: PackedFloat32Array,
	label: String
) -> void:
	var floor_count: int = floor_paths.size()
	for fi in range(floor_count):
		var floor_path: String = floor_paths[fi]
		if floor_path.is_empty() or not ResourceLoader.exists(floor_path):
			continue
		var cache_key: String = "%s|%d" % [floor_path, 1 if is_business else 0]
		var floor_info: Dictionary = {}
		if _verified_floor_scene_cache.has(cache_key):
			floor_info = _verified_floor_scene_cache[cache_key] as Dictionary
		else:
			floor_info = _verify_single_floor_scene(floor_path, max_vis_m, label + ("/Floor_%02d" % fi))
			_verified_floor_scene_cache[cache_key] = floor_info

		if is_business and floor_count >= 2 and fi < floor_count - 1 and bool(floor_info.get("valid", false)):
			var has_stair: bool = bool(floor_info.get("has_stair_geometry", false))
			var has_stair_col: bool = bool(floor_info.get("has_stair_collider", false))
			if not has_stair and not has_stair_col:
				_fail(
					"%s/Floor_%02d (%s): multi-floor business floor lacks stairwell ramp/landing geometry or collider connecting toward Floor_%02d (y=%.2f)"
					% [label, fi, floor_path, fi + 1, floor_heights[fi + 1] if fi + 1 < floor_heights.size() else 0.0]
				)


func _verify_single_floor_scene(floor_path: String, max_vis_m: float, label: String) -> Dictionary:
	var inst: Node3D = _load_scene_root(floor_path, label)
	if inst == null:
		return {"valid": false}

	var stats: Dictionary = _new_scan_stats()
	var colliders: Array[Dictionary] = []

	var arch_node: Node = inst.get_node_or_null("Architecture")
	if arch_node == null or not (arch_node is Node3D):
		_fail("%s: standalone floor missing required 'Architecture' container Node3D" % label)
	else:
		var arch_mesh: Node = arch_node.get_node_or_null("ArchMesh")
		if arch_mesh == null or not (arch_mesh is MeshInstance3D):
			_fail("%s: standalone floor missing Architecture/ArchMesh MeshInstance3D" % label)
		_scan_scene_tree(
			arch_node,
			Transform3D.IDENTITY,
			false,
			label,
			max_vis_m,
			INTERIOR_MESH_PREFIX_RES,
			true,
			false,
			stats,
			colliders,
			true
		)

	var objects_node: Node = inst.get_node_or_null("Objects")
	var object_colliders: Array[Dictionary] = []
	if objects_node == null or not (objects_node is Node3D):
		_fail("%s: standalone floor missing required 'Objects' container Node3D" % label)
	else:
		_verify_separated_objects_container(objects_node as Node3D, max_vis_m, label + "/Objects", stats, true)
		_verify_floor_object_layering_and_overlaps(
			objects_node as Node3D,
			colliders,
			object_colliders,
			label
		)

	# Check any direct siblings (probes/lights/stray bodies) on the floor root.
	for child in inst.get_children():
		var cname: String = String(child.name)
		if cname == "Architecture" or cname == "Objects":
			continue
		if child is RigidBody3D:
			stats["rigid_bodies"] = int(stats["rigid_bodies"]) + 1
		elif child is StaticBody3D and cname.begins_with("InteriorCollision"):
			_fail("%s: InteriorCollision must live under Architecture/InteriorCollision, not floor root" % label)

	if int(stats["interior_meshes"]) < 1:
		_fail("%s: standalone floor missing externalized ArchMesh under %s" % [label, INTERIOR_MESH_PREFIX_RES])
	if int(stats["interior_collision_bodies"]) < 1:
		_fail("%s: standalone floor missing Architecture/InteriorCollision StaticBody3D" % label)
	if int(stats["furn_col_shapes"]) > 0:
		_fail("%s: Architecture/InteriorCollision contains %d forbidden FurnCol_* shape(s)" % [label, int(stats["furn_col_shapes"])])
	if int(stats["catalog_object_instances"]) < 1:
		_fail("%s: Objects container has %d ExtResource catalogue instance(s), expected >= 1" % [label, int(stats["catalog_object_instances"])])

	var combined_colliders: int = int(stats["arch_colliders"]) + int(stats["object_colliders"])
	if combined_colliders < MIN_INTERIOR_COLLIDERS_PER_FLOOR:
		_fail("%s: combined interior colliders=%d (arch=%d objects=%d), expected >= %d" % [
			label,
			combined_colliders,
			int(stats["arch_colliders"]),
			int(stats["object_colliders"]),
			MIN_INTERIOR_COLLIDERS_PER_FLOOR,
		])
	if int(stats["rigid_bodies"]) > 0:
		_fail("%s: standalone floor contains %d RigidBody3D(s), expected 0" % [label, int(stats["rigid_bodies"])])

	var has_stair_col: bool = int(stats["stair_colliders"]) > 0
	var has_stair_node: bool = int(stats["stair_nodes"]) > 0

	_total_interior_meshes += int(stats["interior_meshes"])
	_total_interior_colliders += combined_colliders
	_total_catalog_objects += int(stats["catalog_object_instances"])
	_floor_scenes_verified += 1
	inst.free()
	return {
		"valid": true,
		"has_stair_geometry": has_stair_node,
		"has_stair_collider": has_stair_col,
	}


func _verify_landmarks() -> void:
	for slug in FURNISHED_LANDMARK_SLUGS:
		_verify_landmark_scene(slug)


func _verify_landmark_scene(slug: String) -> void:
	var scene_path: String = "%s/%s.tscn" % [LANDMARKS_DIR_RES, slug]
	var label: String = "landmark:%s" % slug

	var inst: Node3D = _load_scene_root(scene_path, label)
	if inst == null:
		return

	var stats: Dictionary = _new_scan_stats()
	var unused_colliders: Array[Dictionary] = []
	_scan_scene_tree(
		inst,
		Transform3D.IDENTITY,
		true,
		label,
		LANDMARK_MAX_INTERIOR_VIS_RANGE_M,
		LANDMARK_ASSETS_PREFIX_RES,
		false,
		false,
		stats,
		unused_colliders,
		false
	)

	# Verify separated sibling *Objects containers directly under LM_<Id>.
	var objects_containers: int = 0
	for child in inst.get_children():
		if child is Node3D and String(child.name).ends_with("Objects"):
			objects_containers += 1
			_verify_separated_objects_container(
				child as Node3D,
				LANDMARK_MAX_INTERIOR_VIS_RANGE_M,
				"%s/%s" % [label, child.name],
				stats,
				true
			)

	if int(stats["interior_meshes"]) < 1:
		_fail("%s: missing externalized interior architecture MeshInstance3D under %s" % [label, LANDMARK_ASSETS_PREFIX_RES])
	if int(stats["interior_collision_bodies"]) < 1:
		_fail("%s: missing InteriorCollision StaticBody3D" % label)
	if int(stats["furn_col_shapes"]) > 0:
		_fail("%s: InteriorCollision contains %d forbidden FurnCol_* shape(s)" % [label, int(stats["furn_col_shapes"])])
	if objects_containers < 1:
		_fail("%s: missing separated sibling *Objects container under %s" % [label, inst.name])
	if int(stats["catalog_object_instances"]) < 1:
		_fail("%s: separated *Objects container(s) contain 0 ExtResource catalogue instances" % label)

	var combined_colliders: int = int(stats["arch_colliders"]) + int(stats["object_colliders"])
	if combined_colliders < MIN_INTERIOR_COLLIDERS_PER_LANDMARK:
		_fail("%s: combined interior colliders=%d (arch=%d objects=%d), expected >= %d" % [
			label,
			combined_colliders,
			int(stats["arch_colliders"]),
			int(stats["object_colliders"]),
			MIN_INTERIOR_COLLIDERS_PER_LANDMARK,
		])
	if int(stats["interior_probes"]) < 1:
		_fail("%s: missing InteriorProbe (ReflectionProbe)" % label)
	if int(stats["interior_fill_lights"]) < 1:
		_fail("%s: missing InteriorFillLight (OmniLight3D)" % label)

	_total_interior_meshes += int(stats["interior_meshes"])
	_total_interior_colliders += combined_colliders
	_total_catalog_objects += int(stats["catalog_object_instances"])
	_landmarks_verified += 1
	inst.free()


func _verify_separated_objects_container(
	container: Node3D,
	max_vis_m: float,
	label: String,
	stats: Dictionary,
	require_unit_scale_on_collidables: bool
) -> void:
	for child in container.get_children():
		if child is RigidBody3D:
			stats["rigid_bodies"] = int(stats["rigid_bodies"]) + 1
		var scene_path: String = String(child.scene_file_path)
		if not scene_path.begins_with(CATALOG_SCENES_PREFIX_RES):
			_fail("%s: child '%s' has scene_file_path='%s', expected direct ExtResource under %s" % [
				label, child.name, scene_path, CATALOG_SCENES_PREFIX_RES,
			])
			continue
		stats["catalog_object_instances"] = int(stats["catalog_object_instances"]) + 1
		if require_unit_scale_on_collidables and child is StaticBody3D:
			var s: Vector3 = (child as Node3D).scale
			if (s - Vector3.ONE).length() > UNIT_SCALE_EPSILON:
				_fail("%s: collidable catalogue instance '%s' (%s) has non-unit scale %s" % [
					label, child.name, scene_path, str(s),
				])
		_scan_catalog_instance_subtree(child, max_vis_m, "%s/%s" % [label, child.name], stats)


func _scan_catalog_instance_subtree(
	node: Node,
	max_vis_m: float,
	label: String,
	stats: Dictionary
) -> void:
	if node is RigidBody3D:
		stats["rigid_bodies"] = int(stats["rigid_bodies"]) + 1
	if node is MeshInstance3D:
		var mi: MeshInstance3D = node as MeshInstance3D
		_check_mesh_surfaces(mi, label)
		if mi.mesh != null:
			var mesh_path: String = mi.mesh.resource_path
			if not mesh_path.begins_with(CATALOG_MESH_PREFIX_RES):
				_fail("%s: catalogue mesh '%s' resource_path '%s' does not start with %s" % [
					label, mi.name, mesh_path, CATALOG_MESH_PREFIX_RES,
				])
			elif not ResourceLoader.exists(mesh_path):
				_fail("%s: catalogue mesh resource missing: %s" % [label, mesh_path])
			if mi.visibility_range_end <= 0.0 or mi.visibility_range_end > max_vis_m:
				_fail("%s: catalogue mesh '%s' visibility_range_end=%.1f outside (0.0, %.1f]" % [
					label, mi.name, mi.visibility_range_end, max_vis_m,
				])
	if node is CollisionShape3D:
		var cs: CollisionShape3D = node as CollisionShape3D
		if cs.shape == null:
			_fail("%s: catalogue CollisionShape3D '%s' has null shape" % [label, cs.name])
		elif not cs.disabled:
			stats["object_colliders"] = int(stats["object_colliders"]) + 1
	for child in node.get_children():
		_scan_catalog_instance_subtree(child, max_vis_m, label, stats)


func _verify_floor_object_layering_and_overlaps(
	objects_node: Node3D,
	arch_colliders: Array[Dictionary],
	object_colliders: Array[Dictionary],
	label: String
) -> void:
	for child in objects_node.get_children():
		if not (child is Node3D):
			continue
		var obj: Node3D = child as Node3D
		var scene_path: String = String(obj.scene_file_path)
		if scene_path.contains("welcome_mat") or scene_path.contains("area_rug"):
			if obj.position.y < FLOOR_MAT_MIN_Y_M or obj.position.y <= FLOOR_INLAY_TOP_Y_M:
				_fail("%s/Objects/%s: floor mat/rug y=%.4f must sit strictly above floor inlay top %.3f m" % [
					label, obj.name, obj.position.y, FLOOR_INLAY_TOP_Y_M,
				])
		_collect_owner_colliders(obj, obj.transform, String(obj.name), object_colliders)

	var arch_aabbs: Array[Dictionary] = []
	for entry in arch_colliders:
		var aabb: AABB = _collider_world_aabb(entry["xform"] as Transform3D, entry["shape"] as Shape3D)
		arch_aabbs.append({
			"label": "%s/%s" % [String(entry["parent_name"]), String(entry["name"])],
			"aabb": aabb,
		})

	var obj_aabbs: Array[Dictionary] = []
	for entry in object_colliders:
		var aabb: AABB = _collider_world_aabb(entry["xform"] as Transform3D, entry["shape"] as Shape3D)
		obj_aabbs.append({
			"owner": String(entry["owner"]),
			"label": "%s/%s" % [String(entry["owner"]), String(entry["name"])],
			"aabb": aabb,
		})

	for obj_entry in obj_aabbs:
		var oa: AABB = obj_entry["aabb"] as AABB
		for arch_entry in arch_aabbs:
			var aa: AABB = arch_entry["aabb"] as AABB
			var depth: float = _aabb_overlap_depth(oa, aa)
			if depth > COLLIDER_OVERLAP_TOLERANCE_M:
				_fail("%s: object collider '%s' overlaps architecture collider '%s' by %.4f m" % [
					label, String(obj_entry["label"]), String(arch_entry["label"]), depth,
				])

	for i in range(obj_aabbs.size()):
		var a_entry: Dictionary = obj_aabbs[i]
		var a_owner: String = String(a_entry["owner"])
		var aa: AABB = a_entry["aabb"] as AABB
		for j in range(i + 1, obj_aabbs.size()):
			var b_entry: Dictionary = obj_aabbs[j]
			if a_owner == String(b_entry["owner"]):
				continue
			var ba: AABB = b_entry["aabb"] as AABB
			var depth: float = _aabb_overlap_depth(aa, ba)
			if depth > COLLIDER_OVERLAP_TOLERANCE_M:
				_fail("%s: object collider '%s' overlaps sibling collider '%s' by %.4f m" % [
					label, String(a_entry["label"]), String(b_entry["label"]), depth,
				])


func _collect_owner_colliders(
	node: Node,
	current_xform: Transform3D,
	owner_name: String,
	out: Array[Dictionary]
) -> void:
	if node is CollisionShape3D:
		var cs: CollisionShape3D = node as CollisionShape3D
		if cs.shape != null and not cs.disabled:
			out.append({
				"owner": owner_name,
				"name": String(cs.name),
				"xform": current_xform,
				"shape": cs.shape,
			})
	for child in node.get_children():
		var child_xform: Transform3D = current_xform
		if child is Node3D:
			child_xform = current_xform * (child as Node3D).transform
		_collect_owner_colliders(child, child_xform, owner_name, out)


func _collider_world_aabb(xform: Transform3D, shape: Shape3D) -> AABB:
	var half: Vector3 = Vector3.ZERO
	if shape is BoxShape3D:
		half = (shape as BoxShape3D).size * 0.5
	elif shape is CylinderShape3D:
		var cyl: CylinderShape3D = shape as CylinderShape3D
		half = Vector3(cyl.radius, cyl.height * 0.5, cyl.radius)
	elif shape is SphereShape3D:
		var r: float = (shape as SphereShape3D).radius
		half = Vector3(r, r, r)
	var min_pt: Vector3 = Vector3(INF, INF, INF)
	var max_pt: Vector3 = Vector3(-INF, -INF, -INF)
	for sx in [-1.0, 1.0]:
		for sy in [-1.0, 1.0]:
			for sz in [-1.0, 1.0]:
				var world_pt: Vector3 = xform * Vector3(sx * half.x, sy * half.y, sz * half.z)
				min_pt.x = minf(min_pt.x, world_pt.x)
				min_pt.y = minf(min_pt.y, world_pt.y)
				min_pt.z = minf(min_pt.z, world_pt.z)
				max_pt.x = maxf(max_pt.x, world_pt.x)
				max_pt.y = maxf(max_pt.y, world_pt.y)
				max_pt.z = maxf(max_pt.z, world_pt.z)
	return AABB(min_pt, max_pt - min_pt)


func _aabb_overlap_depth(a: AABB, b: AABB) -> float:
	var a_end: Vector3 = a.end
	var b_end: Vector3 = b.end
	if a.position.y >= b_end.y - COLLIDER_OVERLAP_TOLERANCE_M or b.position.y >= a_end.y - COLLIDER_OVERLAP_TOLERANCE_M:
		return 0.0
	var ox: float = minf(a_end.x, b_end.x) - maxf(a.position.x, b.position.x)
	var oy: float = minf(a_end.y, b_end.y) - maxf(a.position.y, b.position.y)
	var oz: float = minf(a_end.z, b_end.z) - maxf(a.position.z, b.position.z)
	return minf(minf(ox, oy), oz)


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


func _new_scan_stats() -> Dictionary:
	return {
		"interior_nodes": 0,
		"interior_meshes": 0,
		"interior_collision_bodies": 0,
		"arch_colliders": 0,
		"object_colliders": 0,
		"furn_col_shapes": 0,
		"catalog_object_instances": 0,
		"embedded_catalog_nodes": 0,
		"omni_lights": 0,
		"reflection_probes": 0,
		"rigid_bodies": 0,
		"interior_probes": 0,
		"interior_fill_lights": 0,
		"upper_solid_nodes": 0,
		"stair_nodes": 0,
		"stair_colliders": 0,
	}


func _scan_shell_tree(
	node: Node,
	parent_xform: Transform3D,
	is_root: bool,
	label: String,
	stats: Dictionary,
	colliders: Array[Dictionary]
) -> void:
	var current_xform: Transform3D = parent_xform
	if not is_root and node is Node3D:
		current_xform = parent_xform * (node as Node3D).transform

	var node_name: String = String(node.name)
	if not is_root:
		var child_scene_path: String = String(node.scene_file_path)
		if child_scene_path.begins_with(CATALOG_SCENES_PREFIX_RES) or child_scene_path.begins_with("res://scenes/props/"):
			stats["embedded_catalog_nodes"] = int(stats["embedded_catalog_nodes"]) + 1
	if not is_root and node_name.contains("UpperSolid"):
		stats["upper_solid_nodes"] = int(stats["upper_solid_nodes"]) + 1
	if not is_root and node_name.ends_with("Interior"):
		stats["interior_nodes"] = int(stats["interior_nodes"]) + 1
	if node is StaticBody3D and node_name.begins_with("InteriorCollision"):
		stats["interior_collision_bodies"] = int(stats["interior_collision_bodies"]) + 1
	if node is OmniLight3D:
		stats["omni_lights"] = int(stats["omni_lights"]) + 1
	if node is ReflectionProbe:
		stats["reflection_probes"] = int(stats["reflection_probes"]) + 1
	if node is RigidBody3D:
		stats["rigid_bodies"] = int(stats["rigid_bodies"]) + 1

	if node is MeshInstance3D:
		_check_mesh_surfaces(node as MeshInstance3D, label)

	if node is CollisionShape3D:
		var cs: CollisionShape3D = node as CollisionShape3D
		if node_name.begins_with("FurnCol_"):
			stats["furn_col_shapes"] = int(stats["furn_col_shapes"]) + 1
		if cs.shape == null:
			_fail("%s: CollisionShape3D '%s' has null shape" % [label, cs.name])
		elif not cs.disabled:
			var parent_name: String = String(cs.get_parent().name) if cs.get_parent() != null else ""
			colliders.append({
				"name": String(cs.name),
				"parent_name": parent_name,
				"xform": current_xform,
				"shape": cs.shape,
			})

	for child in node.get_children():
		_scan_shell_tree(child, current_xform, false, label, stats, colliders)


func _scan_scene_tree(
	node: Node,
	parent_xform: Transform3D,
	is_root: bool,
	label: String,
	max_interior_vis_m: float,
	expected_interior_prefix: String,
	in_interior_subtree: bool,
	in_catalog_subtree: bool,
	stats: Dictionary,
	colliders: Array[Dictionary],
	collect_colliders: bool = true
) -> void:
	var current_xform: Transform3D = parent_xform
	if not is_root and node is Node3D:
		current_xform = parent_xform * (node as Node3D).transform

	var node_name: String = String(node.name)
	var name_lower: String = node_name.to_lower()
	if name_lower.contains("stair") or name_lower.contains("ramp") or name_lower.contains("landing"):
		stats["stair_nodes"] = int(stats["stair_nodes"]) + 1

	var child_in_catalog: bool = in_catalog_subtree or (
		not is_root and String(node.scene_file_path).begins_with(CATALOG_SCENES_PREFIX_RES)
	)
	var child_in_interior: bool = in_interior_subtree or (
		not is_root and not child_in_catalog and node is Node3D and node_name.ends_with("Interior")
	)

	if node is MeshInstance3D:
		_check_mesh_instance(
			node as MeshInstance3D,
			label,
			max_interior_vis_m,
			expected_interior_prefix,
			in_interior_subtree,
			child_in_catalog,
			stats
		)

	if node is StaticBody3D and node_name.begins_with("InteriorCollision"):
		_check_interior_collision(node as StaticBody3D, label, stats)

	if node is OmniLight3D:
		stats["omni_lights"] = int(stats["omni_lights"]) + 1
		if node_name.begins_with("InteriorFillLight"):
			stats["interior_fill_lights"] = int(stats["interior_fill_lights"]) + 1

	if node is ReflectionProbe:
		stats["reflection_probes"] = int(stats["reflection_probes"]) + 1
		if node_name.begins_with("InteriorProbe"):
			stats["interior_probes"] = int(stats["interior_probes"]) + 1

	if node is RigidBody3D:
		stats["rigid_bodies"] = int(stats["rigid_bodies"]) + 1

	if collect_colliders and node is CollisionShape3D:
		var cs: CollisionShape3D = node as CollisionShape3D
		if cs.shape == null:
			_fail("%s: CollisionShape3D '%s' has null shape" % [label, cs.name])
		elif not cs.disabled:
			var parent_name: String = String(cs.get_parent().name) if cs.get_parent() != null else ""
			var cs_lower: String = node_name.to_lower()
			var rot_euler: Vector3 = current_xform.basis.get_euler().abs()
			var is_tilted_ramp: bool = rot_euler.x > 0.12 or rot_euler.z > 0.12
			if is_tilted_ramp or cs_lower.contains("stair") or cs_lower.contains("ramp") or cs_lower.contains("landing"):
				stats["stair_colliders"] = int(stats["stair_colliders"]) + 1
			colliders.append({
				"name": node_name,
				"parent_name": parent_name,
				"xform": current_xform,
				"shape": cs.shape,
			})

	for child in node.get_children():
		_scan_scene_tree(
			child,
			current_xform,
			false,
			label,
			max_interior_vis_m,
			expected_interior_prefix,
			child_in_interior,
			child_in_catalog,
			stats,
			colliders,
			collect_colliders
		)


func _check_mesh_surfaces(mi: MeshInstance3D, label: String) -> void:
	var mesh: Mesh = mi.mesh
	if mesh == null:
		_fail("%s: MeshInstance3D '%s' has null mesh" % [label, mi.name])
		return
	var surface_count: int = mesh.get_surface_count()
	if surface_count <= 0:
		_fail("%s: MeshInstance3D '%s' has 0 surfaces" % [label, mi.name])
		return
	var has_override: bool = mi.material_override != null
	for s in range(surface_count):
		if mesh is ArrayMesh and (mesh as ArrayMesh).surface_get_array_len(s) <= 0:
			_fail("%s: MeshInstance3D '%s' surface %d has 0 vertices" % [label, mi.name, s])
		var has_surface_mat: bool = (
			mi.get_surface_override_material(s) != null
			or mesh.surface_get_material(s) != null
		)
		if not has_override and not has_surface_mat:
			_fail("%s: MeshInstance3D '%s' surface %d has null material" % [label, mi.name, s])


func _check_mesh_instance(
	mi: MeshInstance3D,
	label: String,
	max_interior_vis_m: float,
	expected_interior_prefix: String,
	in_interior_subtree: bool,
	in_catalog_subtree: bool,
	stats: Dictionary
) -> void:
	_check_mesh_surfaces(mi, label)
	var mesh: Mesh = mi.mesh
	if mesh == null:
		return

	var mesh_path: String = mesh.resource_path
	if in_interior_subtree and not in_catalog_subtree:
		if not mesh_path.begins_with(expected_interior_prefix):
			_fail(
				"%s: interior architecture mesh '%s' resource_path '%s' does not start with %s"
				% [label, mi.name, mesh_path, expected_interior_prefix]
			)
		elif not ResourceLoader.exists(mesh_path):
			_fail("%s: interior architecture mesh resource does not exist: %s" % [label, mesh_path])
		if mi.visibility_range_end <= 0.0 or mi.visibility_range_end > max_interior_vis_m:
			_fail(
				"%s: interior architecture mesh '%s' visibility_range_end=%.1f outside (0.0, %.1f]"
				% [label, mi.name, mi.visibility_range_end, max_interior_vis_m]
			)
		stats["interior_meshes"] = int(stats["interior_meshes"]) + 1


func _check_interior_collision(body: StaticBody3D, label: String, stats: Dictionary) -> void:
	stats["interior_collision_bodies"] = int(stats["interior_collision_bodies"]) + 1
	var shape_count: int = 0
	for child in body.get_children():
		if child is CollisionShape3D:
			var cs: CollisionShape3D = child as CollisionShape3D
			if String(cs.name).begins_with("FurnCol_"):
				stats["furn_col_shapes"] = int(stats["furn_col_shapes"]) + 1
			if cs.shape == null:
				_fail("%s: %s/%s has null shape" % [label, body.name, cs.name])
			else:
				shape_count += 1
	stats["arch_colliders"] = int(stats["arch_colliders"]) + shape_count


func _check_prefab_doorway_clear(
	width_m: float,
	depth_m: float,
	floor_y_m: float,
	door_z_m: float,
	colliders: Array[Dictionary],
	label: String
) -> void:
	var probe_y_m: float = floor_y_m + DOOR_PROBE_HEIGHT_ABOVE_FLOOR_M
	var threshold_pt: Vector3 = Vector3(0.0, probe_y_m, door_z_m)
	var inside_pt: Vector3 = Vector3(0.0, probe_y_m, door_z_m - DOOR_INSIDE_OFFSET_M)

	for entry in colliders:
		var col_name: String = "%s/%s" % [String(entry["parent_name"]), String(entry["name"])]
		var xform: Transform3D = entry["xform"] as Transform3D
		var shape: Shape3D = entry["shape"] as Shape3D

		if shape is BoxShape3D:
			var box: BoxShape3D = shape as BoxShape3D
			var scaled_size: Vector3 = box.size * xform.basis.get_scale().abs()
			var half_y: float = scaled_size.y * 0.5
			var min_y: float = xform.origin.y - half_y
			var max_y: float = xform.origin.y + half_y
			if (
				scaled_size.x >= width_m - FOOTPRINT_SPAN_MARGIN_M
				and scaled_size.z >= depth_m - FOOTPRINT_SPAN_MARGIN_M
				and scaled_size.y >= FULL_BOX_MIN_HEIGHT_M
				and min_y <= probe_y_m
				and max_y >= probe_y_m
			):
				_fail(
					"%s: full-footprint solid BoxShape3D '%s' (size=%s) blocks ground-floor doorway at y=%.2f"
					% [label, col_name, str(scaled_size), probe_y_m]
				)

		if _collider_contains_point(xform, shape, threshold_pt):
			_fail(
				"%s: collider '%s' blocks +Z doorway center at %s"
				% [label, col_name, str(threshold_pt)]
			)
		elif _collider_contains_point(xform, shape, inside_pt):
			_fail(
				"%s: collider '%s' blocks +Z doorway interior entry at %s"
				% [label, col_name, str(inside_pt)]
			)


func _collider_contains_point(xform: Transform3D, shape: Shape3D, point: Vector3) -> bool:
	var local_pt: Vector3 = xform.affine_inverse() * point
	if shape is BoxShape3D:
		var half: Vector3 = (shape as BoxShape3D).size * 0.5
		return (
			absf(local_pt.x) <= half.x
			and absf(local_pt.y) <= half.y
			and absf(local_pt.z) <= half.z
		)
	if shape is CylinderShape3D:
		var cyl: CylinderShape3D = shape as CylinderShape3D
		return (
			absf(local_pt.y) <= cyl.height * 0.5
			and Vector2(local_pt.x, local_pt.z).length() <= cyl.radius
		)
	return false


func _finish() -> void:
	for _i in range(EXIT_DRAIN_FRAMES):
		await process_frame
	if _failures.is_empty():
		quit(0)
	else:
		quit(1)
