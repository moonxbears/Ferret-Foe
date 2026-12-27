## Captures deterministic 1280x720 Forward+ water verification screenshots from main.tscn.
## Supports `--prefix=<before|after>` and optional `--include-dive-shot` to capture a 7th live
## diving ferret frame with HUD and underwater post-FX enabled.
## Usage:
##   DISPLAY=:0 Godot --path godot --windowed --resolution 1280x720 \
##     --script res://scripts/capture_water_shots.gd \
##     -- --out-dir=/abs/output/dir --prefix=before [--include-dive-shot]
extends SceneTree

const MAIN_SCENE_PATH: String = "res://scenes/main.tscn"
const VIEWPORT_WIDTH_PX: int = 1280
const VIEWPORT_HEIGHT_PX: int = 720
const CAMERA_FOV_DEG: float = 62.0
const CAMERA_NEAR_M: float = 0.1
const CAMERA_FAR_M: float = 1800.0
const INITIAL_PREWARM_FRAMES: int = 22
const SHOT_WARMUP_FRAMES: int = 26
const DIVE_HOLD_TICKS: int = 45
const DIVE_SETTLE_FRAMES: int = 12
const EXIT_DRAIN_FRAMES: int = 2

var _started: bool = false
var _out_dir: String = ""
var _prefix: String = "before"
var _include_dive_shot: bool = false
var _failures: Array[String] = []
var _saved_overlay_vis: Dictionary = {}


func _initialize() -> void:
	if _started:
		return
	_started = true
	call_deferred("_run_capture")


func _build_shot_specs() -> Array[Dictionary]:
	return [
		{
			"slug": "01_bay_bridge_water",
			"teleport_xz": Vector2(1070.0, -80.0),
			"cam_pos_m": Vector3(1095.0, 14.0, -15.0),
			"look_at_m": Vector3(1015.0, 6.0, -210.0),
			"fov_deg": CAMERA_FOV_DEG,
		},
		{
			"slug": "02_shoreline_beach",
			"teleport_xz": Vector2(340.0, 860.0),
			"cam_pos_m": Vector3(415.0, 11.0, 925.0),
			"look_at_m": Vector3(335.0, 0.5, 840.0),
			"fov_deg": CAMERA_FOV_DEG,
		},
		{
			"slug": "03_river_covered_bridge",
			"teleport_xz": Vector2(-425.0, 225.0),
			"cam_pos_m": Vector3(-404.0, 11.5, 316.0),
			"look_at_m": Vector3(-425.0, 3.8, 225.0),
			"fov_deg": CAMERA_FOV_DEG,
		},
		{
			"slug": "04_twin_waterfalls",
			"teleport_xz": Vector2(-1165.0, 495.0),
			"cam_pos_m": Vector3(-1390.0, 22.0, 900.0),
			"look_at_m": Vector3(-1400.0, 12.0, 620.0),
			"fov_deg": CAMERA_FOV_DEG,
		},
		{
			"slug": "05_central_park_pond",
			"teleport_xz": Vector2(225.0, -195.0),
			"cam_pos_m": Vector3(242.0, 38.0, -156.0),
			"look_at_m": Vector3(225.0, 18.0, -195.0),
			"fov_deg": CAMERA_FOV_DEG,
		},
		{
			"slug": "06_underwater_bay",
			"teleport_xz": Vector2(1055.0, -135.0),
			"cam_pos_m": Vector3(1055.0, -2.5, -135.0),
			"look_at_m": Vector3(1015.0, 2.5, -210.0),
			"fov_deg": 68.0,
		},
	]


func _parse_cli_args() -> bool:
	for arg in OS.get_cmdline_user_args():
		if arg.begins_with("--out-dir="):
			_out_dir = arg.substr("--out-dir=".length()).strip_edges()
		elif arg.begins_with("--prefix="):
			_prefix = arg.substr("--prefix=".length()).strip_edges()
		elif arg == "--include-dive-shot":
			_include_dive_shot = true

	if _out_dir.is_empty():
		_fail("Missing required CLI argument: -- --out-dir=<path>")
		return false
	if _prefix.is_empty():
		_fail("CLI argument --prefix cannot be empty")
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
	print(
		"WATER_CAPTURE_INIT: hidden_overlays=%d vp_size=%s include_dive=%s"
		% [hidden_layers, str(root.get_visible_rect().size), str(_include_dive_shot)]
	)

	var specs: Array[Dictionary] = _build_shot_specs()
	var total_shots: int = specs.size() + (1 if _include_dive_shot else 0)
	var captured_count: int = 0
	for spec in specs:
		var ok: bool = await _capture_single_shot(game, camera, spec)
		if ok:
			captured_count += 1

	if _include_dive_shot:
		var ok_dive: bool = await _capture_dive_shot(game, camera)
		if ok_dive:
			captured_count += 1

	camera.queue_free()
	game.queue_free()
	print(
		"WATER_CAPTURE_SUMMARY: captured=%d/%d prefix=%s out_dir=%s failures=%d"
		% [captured_count, total_shots, _prefix, _out_dir, _failures.size()]
	)
	await _finish()


func _create_camera() -> Camera3D:
	var cam: Camera3D = Camera3D.new()
	cam.name = "WaterCaptureCamera"
	cam.fov = CAMERA_FOV_DEG
	cam.near = CAMERA_NEAR_M
	cam.far = CAMERA_FAR_M
	cam.current = true
	return cam


func _is_underwater_post_layer(node: Node) -> bool:
	return node.name == "UnderwaterPostLayer"


func _hide_ui_overlays(node: Node) -> int:
	if _is_underwater_post_layer(node):
		return 0
	var hidden: int = 0
	if node is CanvasLayer:
		var layer: CanvasLayer = node as CanvasLayer
		if not _saved_overlay_vis.has(layer.get_instance_id()):
			_saved_overlay_vis[layer.get_instance_id()] = layer.visible
		layer.visible = false
		hidden += 1
	elif node is Control:
		var ctrl: Control = node as Control
		if not _saved_overlay_vis.has(ctrl.get_instance_id()):
			_saved_overlay_vis[ctrl.get_instance_id()] = ctrl.visible
		ctrl.visible = false
		hidden += 1
	for child in node.get_children():
		hidden += _hide_ui_overlays(child)
	return hidden


func _restore_ui_overlays(node: Node) -> void:
	var id: int = node.get_instance_id()
	if _saved_overlay_vis.has(id):
		var vis: bool = bool(_saved_overlay_vis[id])
		if node is CanvasLayer:
			(node as CanvasLayer).visible = vis
		elif node is Control:
			(node as Control).visible = vis
	for child in node.get_children():
		_restore_ui_overlays(child)


func _find_game_camera(node: Node, exclude: Camera3D) -> Camera3D:
	if node is Camera3D and node != exclude:
		return node as Camera3D
	for child in node.get_children():
		var found: Camera3D = _find_game_camera(child, exclude)
		if found != null:
			return found
	return null


func _capture_single_shot(game: Node, camera: Camera3D, spec: Dictionary) -> bool:
	var slug: String = String(spec["slug"])
	var teleport_xz: Vector2 = spec["teleport_xz"] as Vector2
	if game.has_method("debug_teleport_to_xz"):
		game.call("debug_teleport_to_xz", teleport_xz.x, teleport_xz.y)
	else:
		_fail("FrizzyFoeGame is missing debug_teleport_to_xz for %s" % slug)
		return false

	_hide_ui_overlays(game)

	var cam_pos_m: Vector3 = spec["cam_pos_m"] as Vector3
	var look_at_m: Vector3 = spec["look_at_m"] as Vector3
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

	return _save_viewport_png(slug)


func _capture_dive_shot(game: Node, capture_camera: Camera3D) -> bool:
	var slug: String = "07_ferret_diving_hud"
	_restore_ui_overlays(game)

	var game_cam: Camera3D = _find_game_camera(game, capture_camera)
	if game_cam != null:
		capture_camera.current = false
		game_cam.make_current()
	else:
		_fail("Could not find live game Camera3D for %s" % slug)
		return false

	var dive_pos: Vector3 = Vector3(1055.0, -3.0, -135.0)
	if game.has_method("debug_teleport_to_pos"):
		game.call("debug_teleport_to_pos", dive_pos.x, dive_pos.y, dive_pos.z)
	elif game.has_method("debug_teleport_to_xyz"):
		game.call("debug_teleport_to_xyz", dive_pos.x, dive_pos.y, dive_pos.z)
	else:
		_fail("FrizzyFoeGame is missing teleport method for %s" % slug)
		return false

	if game.has_method("debug_set_ferret_input"):
		game.call("debug_set_ferret_input", 0.0, -1.0, false, false, false, true)
		for _i in range(DIVE_HOLD_TICKS):
			await physics_frame
		game.call("debug_clear_input")
	else:
		_set_action_pressed("crouch", true)
		_set_action_pressed("move_forward", true)
		for _i in range(DIVE_HOLD_TICKS):
			await physics_frame
		_set_action_pressed("crouch", false)
		_set_action_pressed("move_forward", false)

	for _i in range(DIVE_SETTLE_FRAMES):
		await process_frame

	await RenderingServer.frame_post_draw

	if game.has_method("debug_ferret_state"):
		var fstate: Dictionary = game.call("debug_ferret_state") as Dictionary
		print(
			"SHOT_FERRET_STATE: slug=%s pos=%s in_water=%s is_underwater=%s depth=%s body=%s"
			% [
				slug,
				str(fstate.get("pos", Vector3.ZERO)),
				str(fstate.get("in_water", false)),
				str(fstate.get("is_underwater", false)),
				str(fstate.get("water_depth_m", 0.0)),
				str(fstate.get("water_body_kind", "unknown")),
			]
		)

	return _save_viewport_png(slug)


func _set_action_pressed(action_name: String, pressed: bool) -> void:
	if not InputMap.has_action(action_name):
		return
	var ev: InputEventAction = InputEventAction.new()
	ev.action = action_name
	ev.pressed = pressed
	Input.parse_input_event(ev)


func _save_viewport_png(slug: String) -> bool:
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
