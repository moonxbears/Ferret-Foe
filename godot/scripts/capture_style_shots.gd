## Captures deterministic 1280x720 Forward+ style or flow verification screenshots from main.tscn,
## allowing dynamic building interior streaming to settle before each shot.
## Usage:
##   DISPLAY=:0 Godot --path godot --windowed --resolution 1280x720 \
##     --script res://scripts/capture_style_shots.gd \
##     -- --out-dir=/abs/output/dir --prefix=after [--preset=style|flow]
extends SceneTree

const MAIN_SCENE_PATH: String = "res://scenes/main.tscn"
const VIEWPORT_WIDTH_PX: int = 1280
const VIEWPORT_HEIGHT_PX: int = 720
const CAMERA_FOV_DEG: float = 62.0
const CAMERA_NEAR_M: float = 0.1
const CAMERA_FAR_M: float = 1800.0
const GROUND_RAY_TOP_Y_M: float = 220.0
const GROUND_RAY_BOT_Y_M: float = -30.0
const MAX_GROUND_RAY_STEPS: int = 64
const WORLD_COLLISION_MASK: int = 1
const INITIAL_PREWARM_FRAMES: int = 20
const SHOT_WARMUP_FRAMES: int = 24
const EXIT_DRAIN_FRAMES: int = 2

var _started: bool = false
var _out_dir: String = ""
var _prefix: String = "after"
var _preset: String = "style"
var _failures: Array[String] = []


func _initialize() -> void:
	if _started:
		return
	_started = true
	call_deferred("_run_capture")


func _build_shot_specs() -> Array[Dictionary]:
	if _preset == "flow":
		return _build_flow_shot_specs()
	return [
		{
			"slug": "01_suburban_street",
			"teleport_xz": Vector2(310.0, -82.0),
			"cam_xz": Vector2(319.5, -75.5),
			"cam_h_m": 2.4,
			"look_xz": Vector2(307.5, -102.0),
			"look_h_m": 1.6,
			"fov_deg": CAMERA_FOV_DEG,
		},
		{
			"slug": "02_town_cafe_plaza",
			"teleport_xz": Vector2(260.0, 543.0),
			"cam_xz": Vector2(267.5, 550.5),
			"cam_h_m": 2.4,
			"look_xz": Vector2(258.5, 531.5),
			"look_h_m": 1.5,
			"fov_deg": CAMERA_FOV_DEG,
		},
		{
			"slug": "03_road_rail_town",
			"teleport_xz": Vector2(665.0, 218.0),
			"cam_xz": Vector2(662.0, 234.0),
			"cam_h_m": 6.5,
			"look_xz": Vector2(678.0, 132.0),
			"look_h_m": 2.5,
			"fov_deg": CAMERA_FOV_DEG,
		},
		{
			"slug": "04_bridge_bay_skyline",
			"teleport_xz": Vector2(1158.0, -198.7),
			"cam_pos_m": Vector3(1018.0, 38.0, -28.0),
			"look_at_m": Vector3(1275.0, 24.0, -170.0),
			"fov_deg": CAMERA_FOV_DEG,
		},
	]


func _build_flow_shot_specs() -> Array[Dictionary]:
	return [
		{
			"slug": "flow_01_rail_crossing_and_taper",
			"teleport_xz": Vector2(913.1, 196.6),
			"cam_xz": Vector2(928.0, 212.0),
			"cam_h_m": 3.8,
			"look_xz": Vector2(911.0, 194.0),
			"look_h_m": 0.4,
			"fov_deg": CAMERA_FOV_DEG,
		},
		{
			"slug": "flow_02_urban_corner",
			"teleport_xz": Vector2(741.4, -39.7),
			"cam_xz": Vector2(768.0, -12.0),
			"cam_h_m": 5.5,
			"look_xz": Vector2(741.4, -39.7),
			"look_h_m": 1.2,
			"fov_deg": CAMERA_FOV_DEG,
		},
		{
			"slug": "flow_03_suburban_junction",
			"teleport_xz": Vector2(48.0, 215.0),
			"cam_xz": Vector2(32.0, 228.0),
			"cam_h_m": 4.5,
			"look_xz": Vector2(52.0, 212.0),
			"look_h_m": 0.6,
			"fov_deg": CAMERA_FOV_DEG,
		},
		{
			"slug": "flow_04_mega_rail_north_bridge",
			"teleport_xz": Vector2(1015.0, -655.0),
			"cam_pos_m": Vector3(945.0, 48.0, -565.0),
			"look_at_m": Vector3(1065.0, 12.0, -605.0),
			"fov_deg": CAMERA_FOV_DEG,
		},
		{
			"slug": "flow_05_seawall_land",
			"teleport_xz": Vector2(1120.0, 200.0),
			"cam_pos_m": Vector3(1118.0, 8.0, 185.0),
			"look_at_m": Vector3(1148.0, 3.0, 260.0),
			"fov_deg": CAMERA_FOV_DEG,
		},
		{
			"slug": "flow_06_seawall_bay",
			"teleport_xz": Vector2(1120.0, 215.0),
			"cam_pos_m": Vector3(1195.0, 8.0, 200.0),
			"look_at_m": Vector3(1130.0, 3.5, 225.0),
			"fov_deg": CAMERA_FOV_DEG,
		},
		{
			"slug": "flow_07_urban_buildings",
			"teleport_xz": Vector2(685.0, 165.0),
			"cam_xz": Vector2(665.0, 200.0),
			"cam_h_m": 4.8,
			"look_xz": Vector2(705.0, 130.0),
			"look_h_m": 2.4,
			"fov_deg": CAMERA_FOV_DEG,
		},
		{
			"slug": "flow_08_highway_tjunction",
			"teleport_xz": Vector2(584.0, -155.0),
			"cam_xz": Vector2(578.0, -185.0),
			"cam_h_m": 4.5,
			"look_xz": Vector2(594.0, -145.0),
			"look_h_m": 1.0,
			"fov_deg": CAMERA_FOV_DEG,
		},
		{
			"slug": "flow_09_mega_buildings_and_tower",
			"teleport_xz": Vector2(1503.0, -68.7),
			"cam_xz": Vector2(1492.0, -56.0),
			"cam_h_m": 4.8,
			"look_xz": Vector2(1514.0, -88.0),
			"look_h_m": 4.0,
			"fov_deg": CAMERA_FOV_DEG,
		},
		{
			"slug": "flow_10_bridge_seam",
			"teleport_xz": Vector2(841.9, -86.7),
			"cam_xz": Vector2(820.0, -72.7),
			"cam_h_m": 4.6,
			"look_xz": Vector2(857.1, -96.5),
			"look_h_m": 1.6,
			"fov_deg": CAMERA_FOV_DEG,
		},
		{
			"slug": "flow_11_botanical_conservatory",
			"teleport_xz": Vector2(-115.0, -596.0),
			"cam_xz": Vector2(-101.0, -588.0),
			"cam_h_m": 6.5,
			"look_xz": Vector2(-115.0, -620.0),
			"look_h_m": 7.2,
			"fov_deg": CAMERA_FOV_DEG,
		},
		{
			"slug": "flow_12_observation_dome",
			"teleport_xz": Vector2(1527.3, -682.8),
			"cam_xz": Vector2(1491.3, -695.0),
			"cam_h_m": 12.0,
			"look_xz": Vector2(1550.0, -675.0),
			"look_h_m": 16.0,
			"fov_deg": CAMERA_FOV_DEG,
		},
		{
			"slug": "flow_13_south_bridge_east",
			"teleport_xz": Vector2(1298.0, 10.2),
			"cam_xz": Vector2(1279.2, 21.6),
			"cam_h_m": 4.8,
			"look_xz": Vector2(1320.2, -3.4),
			"look_h_m": 1.2,
			"fov_deg": CAMERA_FOV_DEG,
		},
		{
			"slug": "flow_14_rural_hwy_bridge",
			"teleport_xz": Vector2(-687.1, 6.5),
			"cam_xz": Vector2(-683.9, -19.3),
			"cam_h_m": 4.8,
			"look_xz": Vector2(-689.7, 28.3),
			"look_h_m": 1.4,
			"fov_deg": CAMERA_FOV_DEG,
		},
		{
			"slug": "flow_15_waterfall_bridge",
			"teleport_xz": Vector2(-1078.1, 488.7),
			"cam_xz": Vector2(-1058.2, 502.1),
			"cam_h_m": 4.8,
			"look_xz": Vector2(-1094.6, 477.5),
			"look_h_m": 1.4,
			"fov_deg": CAMERA_FOV_DEG,
		},
	]


func _parse_cli_args() -> bool:
	for arg in OS.get_cmdline_user_args():
		if arg.begins_with("--out-dir="):
			_out_dir = arg.substr("--out-dir=".length()).strip_edges()
		elif arg.begins_with("--prefix="):
			_prefix = arg.substr("--prefix=".length()).strip_edges()
		elif arg.begins_with("--preset="):
			_preset = arg.substr("--preset=".length()).strip_edges()

	if _out_dir.is_empty():
		_fail("Missing required CLI argument: -- --out-dir=<path>")
		return false
	if _prefix.is_empty():
		_fail("CLI argument --prefix cannot be empty")
		return false
	if _preset != "style" and _preset != "flow":
		_fail("Invalid --preset='%s' (expected 'style' or 'flow')" % _preset)
		return false
	return true


func _fail(msg: String) -> void:
	_failures.append(msg)
	push_error("FAIL: %s" % msg)


func _run_capture() -> void:
	if DisplayServer.get_name() == "headless":
		_fail("Cannot capture rendered PNGs under headless display server; run with DISPLAY=:0")
		await _finish()
		return

	if not _parse_cli_args():
		await _finish()
		return

	var mk_err: Error = DirAccess.make_dir_recursive_absolute(_out_dir)
	if mk_err != OK:
		_fail("Failed to create output directory '%s' (err=%d)" % [_out_dir, mk_err])
		await _finish()
		return

	root.size = Vector2i(VIEWPORT_WIDTH_PX, VIEWPORT_HEIGHT_PX)
	DisplayServer.window_set_size(Vector2i(VIEWPORT_WIDTH_PX, VIEWPORT_HEIGHT_PX))

	if not ResourceLoader.exists(MAIN_SCENE_PATH):
		_fail("Missing main scene: %s" % MAIN_SCENE_PATH)
		await _finish()
		return

	var packed: PackedScene = ResourceLoader.load(MAIN_SCENE_PATH) as PackedScene
	if packed == null:
		_fail("Failed to load main scene PackedScene: %s" % MAIN_SCENE_PATH)
		await _finish()
		return

	var game: Node = packed.instantiate()
	if game == null:
		_fail("Failed to instantiate main scene")
		await _finish()
		return

	root.add_child(game)
	for _i in range(INITIAL_PREWARM_FRAMES):
		await process_frame

	var hidden_layers: int = _hide_ui_overlays(game)
	var camera: Camera3D = _create_camera()
	root.add_child(camera)
	print("STYLE_CAPTURE_INIT: hidden_overlays=%d vp_size=%s" % [hidden_layers, str(root.get_visible_rect().size)])

	var specs: Array[Dictionary] = _build_shot_specs()
	var captured_count: int = 0
	for spec in specs:
		var ok: bool = await _capture_single_shot(game, camera, spec)
		if ok:
			captured_count += 1

	camera.queue_free()
	game.queue_free()
	print(
		"STYLE_CAPTURE_SUMMARY: captured=%d/%d prefix=%s out_dir=%s failures=%d"
		% [captured_count, specs.size(), _prefix, _out_dir, _failures.size()]
	)
	await _finish()


func _create_camera() -> Camera3D:
	var cam: Camera3D = Camera3D.new()
	cam.name = "StyleCaptureCamera"
	cam.fov = CAMERA_FOV_DEG
	cam.near = CAMERA_NEAR_M
	cam.far = CAMERA_FAR_M
	cam.current = true
	return cam


func _hide_ui_overlays(node: Node) -> int:
	var hidden: int = 0
	if node is CanvasLayer:
		var layer: CanvasLayer = node as CanvasLayer
		layer.visible = false
		hidden += 1
	elif node is Control:
		var ctrl: Control = node as Control
		ctrl.visible = false
		hidden += 1
	for child in node.get_children():
		hidden += _hide_ui_overlays(child)
	return hidden


func _is_ground_collider(obj: Object) -> bool:
	if not (obj is Node):
		return false
	var cur: Node = obj as Node
	var matched_ground: bool = false
	for _depth in range(5):
		if cur == null:
			break
		var low: String = String(cur.name).to_lower()
		if (
			"skyline" in low
			or "tower" in low
			or "building" in low
			or "house" in low
			or "midrise" in low
			or "megablock" in low
			or "silo" in low
			or "shed" in low
			or "gazebo" in low
			or "tree" in low
			or "pine" in low
			or "oak" in low
			or "grove" in low
			or "dressing" in low
			or "station" in low
			or "landmark" in low
			or "prop" in low
			or "interior" in low
			or "floor" in low
			or "roof" in low
		):
			return false
		if (
			low == "terrainbody"
			or low == "seawallcollision"
			or low == "boardwalkcollision"
			or "terrain" in low
			or "road" in low
			or "bridge" in low
			or "culdesac" in low
			or "turnaround" in low
		):
			matched_ground = true
		cur = cur.get_parent()
	return matched_ground


func _sample_ground_y(xz: Vector2) -> float:
	var w3d: World3D = root.get_world_3d()
	if w3d == null or w3d.direct_space_state == null:
		return 0.0
	var excluded: Array[RID] = []
	for _step in range(MAX_GROUND_RAY_STEPS):
		var query: PhysicsRayQueryParameters3D = PhysicsRayQueryParameters3D.create(
			Vector3(xz.x, GROUND_RAY_TOP_Y_M, xz.y),
			Vector3(xz.x, GROUND_RAY_BOT_Y_M, xz.y),
			WORLD_COLLISION_MASK,
			excluded
		)
		var hit: Dictionary = w3d.direct_space_state.intersect_ray(query)
		if hit.is_empty():
			return 0.0
		var collider: Object = hit.get("collider", null)
		if _is_ground_collider(collider):
			return (hit["position"] as Vector3).y
		var rid_val: Variant = hit.get("rid", null)
		if rid_val is RID:
			excluded.append(rid_val as RID)
		else:
			return 0.0
	push_warning("_sample_ground_y exceeded %d steps at (%f, %f); returning 0.0" % [MAX_GROUND_RAY_STEPS, xz.x, xz.y])
	return 0.0


func _capture_single_shot(game: Node, camera: Camera3D, spec: Dictionary) -> bool:
	var slug: String = String(spec["slug"])
	var teleport_xz: Vector2 = spec["teleport_xz"] as Vector2
	if game.has_method("debug_teleport_to_xz"):
		game.call("debug_teleport_to_xz", teleport_xz.x, teleport_xz.y)
	else:
		_fail("FrizzyFoeGame is missing debug_teleport_to_xz for %s" % slug)
		return false

	_hide_ui_overlays(game)

	for _i in range(4):
		await physics_frame

	var cam_pos_m: Vector3
	if spec.has("cam_pos_m"):
		cam_pos_m = spec["cam_pos_m"] as Vector3
	else:
		var cam_xz: Vector2 = spec["cam_xz"] as Vector2
		cam_pos_m = Vector3(cam_xz.x, _sample_ground_y(cam_xz) + float(spec["cam_h_m"]), cam_xz.y)

	var look_at_m: Vector3
	if spec.has("look_at_m"):
		look_at_m = spec["look_at_m"] as Vector3
	else:
		var look_xz: Vector2 = spec["look_xz"] as Vector2
		look_at_m = Vector3(look_xz.x, _sample_ground_y(look_xz) + float(spec["look_h_m"]), look_xz.y)

	camera.fov = float(spec["fov_deg"])
	camera.global_position = cam_pos_m
	camera.look_at(look_at_m, Vector3.UP)
	camera.make_current()

	for _i in range(SHOT_WARMUP_FRAMES):
		camera.global_position = cam_pos_m
		camera.look_at(look_at_m, Vector3.UP)
		camera.make_current()
		await process_frame

	await RenderingServer.frame_post_draw

	if game.has_method("debug_ferret_state"):
		var fstate: Dictionary = game.call("debug_ferret_state") as Dictionary
		print("SHOT_FERRET_STATE: slug=%s pos=%s" % [slug, str(fstate.get("pos", Vector3.ZERO))])

	var vp_tex: ViewportTexture = root.get_texture()
	if vp_tex == null:
		_fail("Root viewport texture is null for %s" % slug)
		return false

	var img: Image = vp_tex.get_image()
	if img == null or img.is_empty():
		_fail("Captured image is empty for %s" % slug)
		return false

	var out_path: String = _out_dir.path_join("%s_%s.png" % [_prefix, slug])
	var save_err: Error = img.save_png(out_path)
	if save_err != OK:
		_fail("Failed to save PNG '%s' (err=%d)" % [out_path, save_err])
		return false

	print("CAPTURED: %s (%dx%d)" % [out_path, img.get_width(), img.get_height()])
	return true


func _finish() -> void:
	for _i in range(EXIT_DRAIN_FRAMES):
		await process_frame
	if _failures.is_empty():
		quit(0)
	else:
		quit(1)
