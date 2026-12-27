## Captures deterministic 1280x720 Forward+ water verification screenshots from main.tscn covering
## all 9 core island water bodies (ocean/bay/beach, RiverMain, RiverBranchNorth/South, RidgeCascade,
## WaterfallWest/East + SW Cove, FrontierAlpineTarn, SuburbanNorthPond, SuburbanCentralParkPond),
## fixed secondary water landmarks (ScenicFallsViewpoint, CulDeSacsPools, FountainSquare, GeyserPad),
## underwater camera, and optional live diving ferret HUD frame (`--include-dive-shot`).
## Usage:
##   DISPLAY=:0 Godot --path godot --windowed --resolution 1280x720 \
##     --script res://scripts/capture_water_shots.gd \
##     -- --out-dir=/abs/output/dir --prefix=after [--include-dive-shot] [--filter=<substr>]
extends SceneTree

const MAIN_SCENE_PATH: String = "res://scenes/main.tscn"
const VIEWPORT_WIDTH_PX: int = 1280
const VIEWPORT_HEIGHT_PX: int = 720
const CAMERA_FOV_DEG: float = 62.0
const CAMERA_NEAR_M: float = 0.1
const CAMERA_FAR_M: float = 1800.0
const INITIAL_PREWARM_FRAMES: int = 22
const SHOT_WARMUP_FRAMES: int = 20
const DIVE_HOLD_TICKS: int = 45
const DIVE_SETTLE_FRAMES: int = 12
const EXIT_DRAIN_FRAMES: int = 2
const RAY_TOP_Y_M: float = 260.0
const RAY_BOT_Y_M: float = -60.0
const MAX_RAY_BYPASS_STEPS: int = 16
const OCCLUSION_CHECK_DIST_M: float = 18.0

var _started: bool = false
var _out_dir: String = ""
var _prefix: String = "after"
var _filter: String = ""
var _include_dive_shot: bool = false
var _failures: Array[String] = []
var _saved_overlay_vis: Dictionary = {}
var _terrain_rids: Dictionary = {}


func _initialize() -> void:
	if _started:
		return
	_started = true
	call_deferred("_run_capture")


func _collect_terrain_rids(terrain_root: Node) -> void:
	if terrain_root == null:
		return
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
			return 0.0
		var rid: RID = hit["rid"] as RID
		if _terrain_rids.has(rid):
			return (hit["position"] as Vector3).y
		exclude.append(rid)
	return 0.0


func _sample_water_body_y(game: Node, body_name: String, xz: Vector2) -> float:
	var body_node: Node = game.get_node_or_null("IslandWorld/Rivers/%s" % body_name)
	if body_node == null:
		return NAN
	var best_dist_sq: float = INF
	var best_y: float = NAN
	for child in body_node.get_children():
		if not (child is MeshInstance3D):
			continue
		var mi: MeshInstance3D = child as MeshInstance3D
		var cname: String = String(mi.name)
		if not (cname.begins_with("StreamSeg_") or cname == "WaterSheet" or cname.begins_with("PlungePool_")):
			continue
		var arr_mesh: ArrayMesh = mi.mesh as ArrayMesh
		if arr_mesh == null or arr_mesh.get_surface_count() == 0:
			continue
		var verts: PackedVector3Array = arr_mesh.surface_get_arrays(0)[Mesh.ARRAY_VERTEX]
		var xf: Transform3D = mi.global_transform
		for v in verts:
			var w: Vector3 = xf * v
			var d_sq: float = Vector2(w.x - xz.x, w.z - xz.y).length_squared()
			if d_sq < best_dist_sq:
				best_dist_sq = d_sq
				best_y = w.y
	return best_y


func _clear_near_occlusion(space: PhysicsDirectSpaceState3D, cam_pos: Vector3, look_at: Vector3) -> Vector3:
	var dir: Vector3 = look_at - cam_pos
	var dist: float = dir.length()
	if dist < 2.0:
		return cam_pos
	var unit_dir: Vector3 = dir / dist
	var probe_dist: float = minf(dist * 0.55, OCCLUSION_CHECK_DIST_M)
	var candidate: Vector3 = cam_pos
	for _lift in range(4):
		var q: PhysicsRayQueryParameters3D = PhysicsRayQueryParameters3D.create(
			candidate,
			candidate + unit_dir * probe_dist,
			1
		)
		var hit: Dictionary = space.intersect_ray(q)
		if hit.is_empty():
			return candidate
		candidate.y += 3.5
	return candidate


func _make_terrain_shot(
	game: Node,
	space: PhysicsDirectSpaceState3D,
	slug: String,
	body_name: String,
	look_xz: Vector2,
	look_y_off: float,
	cam_xz: Vector2,
	cam_h_above_m: float,
	fov_deg: float = CAMERA_FOV_DEG
) -> Dictionary:
	var water_y: float = _sample_water_body_y(game, body_name, look_xz)
	var look_base_y: float = water_y if not is_nan(water_y) else _raycast_terrain_y(space, look_xz.x, look_xz.y)
	var cam_terr_y: float = _raycast_terrain_y(space, cam_xz.x, cam_xz.y)
	var cam_pos: Vector3 = Vector3(cam_xz.x, maxf(cam_terr_y + cam_h_above_m, look_base_y + 2.5), cam_xz.y)
	var look_at: Vector3 = Vector3(look_xz.x, look_base_y + look_y_off, look_xz.y)
	cam_pos = _clear_near_occlusion(space, cam_pos, look_at)
	return {
		"slug": slug,
		"teleport_xz": look_xz,
		"cam_pos_m": cam_pos,
		"look_at_m": look_at,
		"fov_deg": fov_deg,
	}


func _make_landmark_shot(
	game: Node,
	space: PhysicsDirectSpaceState3D,
	slug: String,
	landmark_node_name: String,
	local_target: Vector3,
	local_cam_offset: Vector3,
	fallback_xz: Vector2,
	fov_deg: float = CAMERA_FOV_DEG
) -> Dictionary:
	var lm: Node3D = game.get_node_or_null("IslandWorld/Landmarks/%s" % landmark_node_name) as Node3D
	if lm != null:
		var xf: Transform3D = lm.global_transform
		var look_at: Vector3 = xf * local_target
		var cam_pos: Vector3 = xf * (local_target + local_cam_offset)
		var cam_terr_y: float = _raycast_terrain_y(space, cam_pos.x, cam_pos.z)
		cam_pos.y = maxf(cam_pos.y, cam_terr_y + 2.0)
		return {
			"slug": slug,
			"teleport_xz": Vector2(look_at.x, look_at.z),
			"cam_pos_m": cam_pos,
			"look_at_m": look_at,
			"fov_deg": fov_deg,
		}
	var ty: float = _raycast_terrain_y(space, fallback_xz.x, fallback_xz.y)
	return {
		"slug": slug,
		"teleport_xz": fallback_xz,
		"cam_pos_m": Vector3(fallback_xz.x + 14.0, ty + 8.0, fallback_xz.y + 14.0),
		"look_at_m": Vector3(fallback_xz.x, ty + 1.0, fallback_xz.y),
		"fov_deg": fov_deg,
	}


func _build_shot_specs(game: Node, space: PhysicsDirectSpaceState3D) -> Array[Dictionary]:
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
		_make_terrain_shot(
			game, space, "03_river_covered_bridge", "RiverMain",
			Vector2(-425.0, 225.0), 1.0, Vector2(-404.0, 316.0), 7.5
		),
		{
			"slug": "04_twin_waterfalls_cove",
			"teleport_xz": Vector2(-1165.0, 560.0),
			"cam_pos_m": Vector3(-1168.0, 28.0, 815.0),
			"look_at_m": Vector3(-1170.0, 12.0, 535.0),
			"fov_deg": 66.0,
		},
		_make_terrain_shot(
			game, space, "05_waterfall_west_mid", "WaterfallWest",
			Vector2(-1240.0, 535.0), 4.0, Vector2(-1220.0, 610.0), 9.0
		),
		_make_terrain_shot(
			game, space, "06_waterfall_east_mid", "WaterfallEast",
			Vector2(-1120.0, 535.0), 4.0, Vector2(-1134.0, 612.0), 9.0
		),
		_make_terrain_shot(
			game, space, "07_frontier_alpine_tarn", "FrontierAlpineTarn",
			Vector2(-1285.0, 290.0), 0.0, Vector2(-1235.0, 355.0), 14.0
		),
		_make_terrain_shot(
			game, space, "08_ridge_cascade_upper", "RidgeCascade",
			Vector2(-1020.0, -322.0), 6.0, Vector2(-978.0, -275.0), 12.0
		),
		_make_terrain_shot(
			game, space, "09_ridge_cascade_lower", "RidgeCascade",
			Vector2(-1045.0, -90.0), 0.5, Vector2(-998.0, -42.0), 8.0
		),
		_make_terrain_shot(
			game, space, "10_river_branch_north", "RiverBranchNorth",
			Vector2(-1165.0, -175.0), 0.5, Vector2(-1105.0, -210.0), 12.0
		),
		_make_terrain_shot(
			game, space, "11_river_branch_south", "RiverBranchSouth",
			Vector2(-1095.0, 62.0), 0.5, Vector2(-1085.0, 122.0), 14.0
		),
		_make_terrain_shot(
			game, space, "12_river_confluence", "RiverMain",
			Vector2(-910.0, 48.0), 0.5, Vector2(-845.0, 118.0), 14.0
		),
		_make_terrain_shot(
			game, space, "13_river_main_upper_bridge", "RiverMain",
			Vector2(-695.0, 72.0), 1.0, Vector2(-625.0, 130.0), 14.0
		),
		_make_terrain_shot(
			game, space, "14_river_main_lower_estuary", "RiverMain",
			Vector2(-288.0, 685.0), 0.0, Vector2(-220.0, 775.0), 16.0
		),
		_make_terrain_shot(
			game, space, "15_suburban_north_pond", "SuburbanNorthPond",
			Vector2(398.0, -618.0), 0.0, Vector2(352.0, -562.0), 10.0
		),
		_make_terrain_shot(
			game, space, "16_central_park_pond", "SuburbanCentralParkPond",
			Vector2(225.0, -195.0), 0.0, Vector2(225.0, -142.0), 5.5
		),
		_make_landmark_shot(
			game, space, "17_scenic_falls_viewpoint", "LM_ScenicFallsViewpoint",
			Vector3(0.0, 1.5, 0.0), Vector3(14.0, 6.5, 16.0), Vector2(-1165.0, 495.0)
		),
		_make_landmark_shot(
			game, space, "18_cul_de_sacs_pools", "LM_CulDeSacsPools",
			Vector3(2.0, 0.4, 18.5), Vector3(11.0, 4.5, 11.5), Vector2(225.0, 39.0)
		),
		_make_landmark_shot(
			game, space, "19_fountain_square", "LM_FountainSquare",
			Vector3(0.0, 1.2, 0.0), Vector3(11.5, 5.2, 11.5), Vector2(835.0, 285.0)
		),
		_make_landmark_shot(
			game, space, "20_geyser_pad_water_tower", "LM_WaterTower",
			Vector3(0.0, 0.4, 6.0), Vector3(5.2, 2.8, 6.2), Vector2(135.0, -329.0)
		),
		{
			"slug": "21_underwater_bay",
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
		elif arg.begins_with("--filter="):
			_filter = arg.substr("--filter=".length()).strip_edges()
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

	var game: Node3D = packed.instantiate() as Node3D
	if game == null:
		_fail("Failed to instantiate main scene")
		await _finish()
		return

	root.add_child(game)
	for _i in range(INITIAL_PREWARM_FRAMES):
		await process_frame

	var space: PhysicsDirectSpaceState3D = game.get_world_3d().direct_space_state
	_collect_terrain_rids(game.get_node_or_null("IslandWorld/IslandTerrain"))

	var hidden_layers: int = _hide_ui_overlays(game)
	var camera: Camera3D = _create_camera()
	root.add_child(camera)
	print(
		"WATER_CAPTURE_INIT: hidden_overlays=%d vp_size=%s include_dive=%s filter='%s'"
		% [hidden_layers, str(root.get_visible_rect().size), str(_include_dive_shot), _filter]
	)

	var all_specs: Array[Dictionary] = _build_shot_specs(game, space)
	var specs: Array[Dictionary] = []
	for spec in all_specs:
		var slug: String = String(spec["slug"])
		if _filter.is_empty() or slug.contains(_filter):
			specs.append(spec)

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
	var slug: String = "22_ferret_diving_hud"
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
