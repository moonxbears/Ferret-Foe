## Captures 1280x720 Forward+ screenshots verifying the 6 reference-matched business buildings:
##   (a) 3x2 orthographic isometric lineup matching the reference image composition,
##   (b) real interiors (lobby, stairwell, upper office, bank cupola, penthouse) with standalone
##       floor .tscn scenes dynamically mounted into InteriorMount,
##   (c) live Urban and Megalopolis streetscape shots from main.tscn.
## Usage:
##   DISPLAY=:0 Godot --path godot --windowed --resolution 1280x720 \
##     --script res://scripts/capture_business_buildings.gd \
##     -- --out-dir=/abs/output/dir --prefix=iter1
extends SceneTree

const BUILDINGS_DIR_RES: String = "res://scenes/catalog/buildings"
const MAIN_SCENE_PATH: String = "res://scenes/main.tscn"
const VIEWPORT_WIDTH_PX: int = 1280
const VIEWPORT_HEIGHT_PX: int = 720
const LINEUP_COLS: int = 3
const LINEUP_ROWS: int = 2
const LINEUP_CELL_W_PX: int = 426
const LINEUP_CELL_H_PX: int = 360
const LINEUP_WARMUP_FRAMES: int = 8
const INTERIOR_WARMUP_FRAMES: int = 8
const STREET_INITIAL_WARMUP_FRAMES: int = 20
const STREET_SHOT_WARMUP_FRAMES: int = 28
const EXIT_DRAIN_FRAMES: int = 2

const CANONICAL_SKY_MAT_PATH: String = "res://assets/world/materials/sky.res"
const SUN_ROTATION_DEG: Vector3 = Vector3(-42.0, 32.0, 0.0)
const CANONICAL_SUN_ROTATION_RAD: Vector3 = Vector3(-0.6, 0.7, 0.0)
const CANONICAL_SUN_COLOR: Color = Color(1.0, 0.935, 0.79, 1.0)
const CANONICAL_SUN_ENERGY: float = 1.68
const CANONICAL_SUN_ANGULAR_DISTANCE_DEG: float = 0.55
const CANONICAL_SUN_SHADOW_BIAS: float = 0.04
const CANONICAL_SUN_SHADOW_NORMAL_BIAS: float = 1.2
const CANONICAL_SUN_SHADOW_BLUR: float = 1.05
const STUDIO_SUN_ENERGY: float = 0.98
const STUDIO_AMBIENT_ENERGY: float = 0.36
const FILL_LIGHT_COLOR: Color = Color(1.0, 0.93, 0.82, 1.0)
const FILL_LIGHT_SPECULAR: float = 0.12
const FILL_LIGHT_ATTENUATION: float = 0.90
const STREET_CAM_FOV_DEG: float = 60.0
const INTERIOR_CAM_FOV_DEG: float = 72.0

# Exact 3x2 layout matching reference image composition.
const LINEUP_SLUGS: PackedStringArray = [
	"mega_block_art_deco",
	"mega_block_glass",
	"urban_midrise_brick",
	"urban_midrise_eco",
	"urban_midrise_cream",
	"mega_block_slate",
]

var _started: bool = false
var _out_dir: String = ""
var _prefix: String = "business"
var _failures: Array[String] = []


func _initialize() -> void:
	if _started:
		return
	_started = true
	call_deferred("_run_capture")


func _parse_cli_args() -> bool:
	for arg in OS.get_cmdline_user_args():
		if arg.begins_with("--out-dir="):
			_out_dir = arg.substr("--out-dir=".length()).strip_edges()
		elif arg.begins_with("--prefix="):
			_prefix = arg.substr("--prefix=".length()).strip_edges()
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

	await _capture_lineup_3x2()
	await _capture_interiors()
	await _capture_live_streetscapes()

	print("BUSINESS_CAPTURE_SUMMARY: prefix=%s out_dir=%s failures=%d" % [_prefix, _out_dir, _failures.size()])
	await _finish()


func _capture_lineup_3x2() -> void:
	var vp: SubViewport = _create_viewport(LINEUP_CELL_W_PX, LINEUP_CELL_H_PX)
	var stage: Node3D = Node3D.new()
	stage.name = "LineupStage"
	vp.add_child(stage)

	stage.add_child(_create_studio_environment())
	stage.add_child(_create_sun_light(STUDIO_SUN_ENERGY))

	# Clean soft studio backdrop pad matching reference sheet.
	var pad_mat: StandardMaterial3D = StandardMaterial3D.new()
	pad_mat.albedo_color = Color(0.68, 0.72, 0.78, 1.0)
	pad_mat.roughness = 0.94
	var pad_mesh: BoxMesh = BoxMesh.new()
	pad_mesh.size = Vector3(36.0, 0.35, 36.0)
	var pad: MeshInstance3D = MeshInstance3D.new()
	pad.name = "StudioPad"
	pad.mesh = pad_mesh
	pad.material_override = pad_mat
	pad.position = Vector3(0.0, -0.175, 0.0)
	stage.add_child(pad)

	var cam: Camera3D = Camera3D.new()
	cam.name = "IsoCamera"
	cam.projection = Camera3D.PROJECTION_ORTHOGONAL
	cam.near = 0.5
	cam.far = 260.0
	cam.current = true
	stage.add_child(cam)

	root.add_child(vp)

	var sheet: Image = Image.create(VIEWPORT_WIDTH_PX, VIEWPORT_HEIGHT_PX, false, Image.FORMAT_RGBA8)
	sheet.fill(Color(0.84, 0.90, 0.96, 1.0))

	for idx in range(LINEUP_SLUGS.size()):
		var slug: String = LINEUP_SLUGS[idx]
		var inst: Node3D = _instantiate_scene("%s/%s.tscn" % [BUILDINGS_DIR_RES, slug])
		if inst == null:
			continue
		stage.add_child(inst)

		var bounds: AABB = _compute_visual_aabb(inst)
		var center: Vector3 = bounds.position + bounds.size * 0.5
		var max_span: float = maxf(maxf(bounds.size.x, bounds.size.z) * 1.48, bounds.size.y * 1.24)
		cam.size = clampf(max_span, 20.0, 72.0)

		var iso_dir: Vector3 = Vector3(0.72, 0.52, 0.86).normalized()
		cam.position = center + iso_dir * 95.0
		cam.look_at(center, Vector3.UP)
		cam.current = true

		await _wait_rendered_frames(LINEUP_WARMUP_FRAMES)
		var img: Image = _grab_viewport_image(vp, "lineup:%s" % slug)
		stage.remove_child(inst)
		inst.free()

		if img != null:
			if img.get_format() != Image.FORMAT_RGBA8:
				img.convert(Image.FORMAT_RGBA8)
			var col: int = idx % LINEUP_COLS
			var row: int = idx / LINEUP_COLS
			var dst: Vector2i = Vector2i(col * LINEUP_CELL_W_PX + 1, row * LINEUP_CELL_H_PX)
			sheet.blit_rect(img, Rect2i(Vector2i.ZERO, Vector2i(LINEUP_CELL_W_PX, LINEUP_CELL_H_PX)), dst)

	vp.queue_free()
	var out_path: String = _out_dir.path_join("%s_lineup_3x2.png" % _prefix)
	_save_image(sheet, out_path)


func _capture_interiors() -> void:
	var vp: SubViewport = _create_viewport(VIEWPORT_WIDTH_PX, VIEWPORT_HEIGHT_PX)
	var stage: Node3D = Node3D.new()
	stage.name = "InteriorStage"
	vp.add_child(stage)

	stage.add_child(_create_sky_environment())
	stage.add_child(_create_canonical_sun_light())

	var fill_rig: Node3D = Node3D.new()
	fill_rig.name = "FillRig"
	stage.add_child(fill_rig)

	var cam: Camera3D = Camera3D.new()
	cam.name = "InteriorCamera"
	cam.fov = INTERIOR_CAM_FOV_DEG
	cam.near = 0.08
	cam.far = 140.0
	cam.current = true
	stage.add_child(cam)

	root.add_child(vp)

	var shots: Array[Dictionary] = [
		{
			"shot_name": "lobby",
			"slug": "mega_block_art_deco",
			"floor_mode": "index",
			"floor_idx": 0,
			"mount_neighbor_floors": true,
			"cam_offset_m": Vector3(-2.6, 2.2, 7.6),
			"look_offset_m": Vector3(0.8, 1.8, -5.0),
			"fill_lights": [
				{"pos_m": Vector3(0.0, 2.85, 2.0), "range_m": 24.0, "energy": 0.72},
				{"pos_m": Vector3(0.0, 2.85, -4.5), "range_m": 22.0, "energy": 0.62},
			],
		},
		{
			"shot_name": "stairwell",
			"slug": "urban_midrise_brick",
			"floor_mode": "index",
			"floor_idx": 0,
			"mount_neighbor_floors": true,
			"cam_offset_m": Vector3(-2.4, 2.3, 4.1),
			"look_offset_m": Vector3(0.0, 3.2, -3.2),
			"fill_lights": [
				{"pos_m": Vector3(0.0, 2.45, 1.0), "range_m": 16.0, "energy": 0.70},
				{"pos_m": Vector3(0.0, 5.65, -1.8), "range_m": 16.0, "energy": 0.65},
			],
		},
		{
			"shot_name": "office",
			"slug": "urban_midrise_eco",
			"floor_mode": "index",
			"floor_idx": 2,
			"cam_offset_m": Vector3(-2.6, 2.1, 3.9),
			"look_offset_m": Vector3(1.4, 1.3, -3.2),
			"fill_lights": [
				{"pos_m": Vector3(0.0, 2.25, 1.2), "range_m": 16.0, "energy": 0.68},
				{"pos_m": Vector3(0.0, 2.25, -2.8), "range_m": 14.0, "energy": 0.58},
			],
		},
		{
			"shot_name": "bank_cupola",
			"slug": "urban_midrise_cream",
			"floor_mode": "top",
			"floor_idx": -1,
			"cam_offset_m": Vector3(-1.8, 1.9, 3.4),
			"look_offset_m": Vector3(0.4, 3.6, -1.6),
			"fill_lights": [
				{"pos_m": Vector3(0.0, 2.20, 0.5), "range_m": 18.0, "energy": 0.68},
			],
		},
		{
			"shot_name": "penthouse",
			"slug": "mega_block_slate",
			"floor_mode": "top",
			"floor_idx": -1,
			"mount_neighbor_floors": true,
			"cam_offset_m": Vector3(-2.1, 2.0, 4.4),
			"look_offset_m": Vector3(1.2, 1.3, -3.5),
			"fill_lights": [
				{"pos_m": Vector3(0.0, 2.25, 1.2), "range_m": 20.0, "energy": 0.68},
				{"pos_m": Vector3(0.0, 2.25, -3.0), "range_m": 18.0, "energy": 0.58},
			],
		},
	]

	for spec in shots:
		var slug: String = String(spec["slug"])
		var shot_name: String = String(spec["shot_name"])
		var inst: Node3D = _instantiate_scene("%s/%s.tscn" % [BUILDINGS_DIR_RES, slug])
		if inst == null:
			continue
		stage.add_child(inst)

		var floor_heights: PackedFloat32Array = inst.get_meta("floor_heights_m", PackedFloat32Array()) as PackedFloat32Array
		var floor_paths: PackedStringArray = inst.get_meta("floor_scene_paths", PackedStringArray()) as PackedStringArray
		var floor_count: int = floor_paths.size()
		var fi: int = int(spec["floor_idx"])
		if String(spec["floor_mode"]) == "top":
			fi = maxi(0, floor_count - 1)
		else:
			fi = clampi(fi, 0, maxi(0, floor_count - 1))

		var floor_y: float = 0.9
		if fi < floor_heights.size():
			floor_y = floor_heights[fi]

		var mount: Node3D = inst.get_node_or_null("InteriorMount") as Node3D
		if mount != null:
			var include_neighbors: bool = bool(spec.get("mount_neighbor_floors", false))
			var lo: int = maxi(0, fi) if not include_neighbors else maxi(0, fi - 1)
			var hi: int = mini(floor_count - 1, fi) if not include_neighbors else mini(floor_count - 1, fi + 1)
			for mf in range(lo, hi + 1):
				var fnode: Node3D = _instantiate_scene(floor_paths[mf])
				if fnode != null:
					fnode.name = "Floor_%02d" % mf
					fnode.position = Vector3(0.0, floor_heights[mf] if mf < floor_heights.size() else 0.0, 0.0)
					mount.add_child(fnode)
		else:
			_fail("interior:%s missing InteriorMount on %s" % [shot_name, slug])

		_configure_fill_lights(fill_rig, spec["fill_lights"] as Array, floor_y)

		var cam_offset: Vector3 = spec["cam_offset_m"] as Vector3
		var look_offset: Vector3 = spec["look_offset_m"] as Vector3
		cam.position = Vector3(cam_offset.x, floor_y + cam_offset.y, cam_offset.z)
		cam.look_at(Vector3(look_offset.x, floor_y + look_offset.y, look_offset.z), Vector3.UP)
		cam.current = true

		await _wait_rendered_frames(INTERIOR_WARMUP_FRAMES)
		var img: Image = _grab_viewport_image(vp, "interior:%s" % shot_name)
		stage.remove_child(inst)
		inst.free()
		if img != null:
			_save_image(img, _out_dir.path_join("%s_interior_%s.png" % [_prefix, shot_name]))

	vp.queue_free()


func _capture_live_streetscapes() -> void:
	var game: Node = _instantiate_generic(MAIN_SCENE_PATH)
	if game == null:
		return

	root.size = Vector2i(VIEWPORT_WIDTH_PX, VIEWPORT_HEIGHT_PX)
	DisplayServer.window_set_size(Vector2i(VIEWPORT_WIDTH_PX, VIEWPORT_HEIGHT_PX))
	root.add_child(game)
	await _wait_rendered_frames(STREET_INITIAL_WARMUP_FRAMES)
	_hide_ui_overlays(game)

	var cam: Camera3D = Camera3D.new()
	cam.name = "StreetCaptureCamera"
	cam.fov = STREET_CAM_FOV_DEG
	cam.near = 0.1
	cam.far = 1800.0
	cam.current = true
	root.add_child(cam)

	var street_specs: Array[Dictionary] = [
		{
			"slug": "street_urban",
			"container": "IslandWorld/Districts/UrbanCityBlocks",
			"prefix": "urban_midrise_",
			"cam_dist_m": 28.0,
			"cam_height_m": 11.0,
			"cam_side_m": 15.0,
			"look_height_m": 7.5,
		},
		{
			"slug": "street_megalopolis",
			"container": "IslandWorld/Districts/MegalopolisCityBlocks",
			"prefix": "mega_block_",
			"cam_dist_m": 44.0,
			"cam_height_m": 18.0,
			"cam_side_m": 24.0,
			"look_height_m": 16.0,
		},
	]

	for spec in street_specs:
		var slug: String = String(spec["slug"])
		var target: Node3D = _find_streamable_building(game, String(spec["container"]), String(spec["prefix"]))
		if target == null:
			_fail("%s: could not locate target building under %s" % [slug, String(spec["container"])])
			continue

		var pos: Vector3 = target.global_position
		var basis: Basis = target.global_transform.basis
		var fwd: Vector3 = basis.z.normalized()
		var right: Vector3 = basis.x.normalized()
		var cam_pos: Vector3 = pos + fwd * float(spec["cam_dist_m"]) + right * float(spec["cam_side_m"]) + Vector3(0.0, float(spec["cam_height_m"]), 0.0)
		var look_at_pt: Vector3 = pos + Vector3(0.0, float(spec["look_height_m"]), 0.0)

		if game.has_method("debug_teleport_to_xz"):
			game.call("debug_teleport_to_xz", pos.x + fwd.x * 16.0, pos.z + fwd.z * 16.0)
		_hide_ui_overlays(game)

		for _i in range(STREET_SHOT_WARMUP_FRAMES):
			cam.global_position = cam_pos
			cam.look_at(look_at_pt, Vector3.UP)
			cam.make_current()
			await process_frame
		await RenderingServer.frame_post_draw

		var img: Image = _grab_viewport_image(root, slug)
		if img != null:
			_save_image(img, _out_dir.path_join("%s_%s.png" % [_prefix, slug]))

	cam.queue_free()
	game.queue_free()


func _create_viewport(w: int, h: int) -> SubViewport:
	var vp: SubViewport = SubViewport.new()
	vp.size = Vector2i(w, h)
	vp.own_world_3d = true
	vp.transparent_bg = false
	vp.msaa_3d = Viewport.MSAA_4X
	vp.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	vp.render_target_clear_mode = SubViewport.CLEAR_MODE_ALWAYS
	return vp


func _create_studio_environment() -> WorldEnvironment:
	var env: Environment = Environment.new()
	env.background_mode = Environment.BG_COLOR
	env.background_color = Color(0.84, 0.90, 0.96, 1.0)
	env.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	env.ambient_light_color = Color(0.92, 0.95, 1.0, 1.0)
	env.ambient_light_energy = STUDIO_AMBIENT_ENERGY
	env.tonemap_mode = Environment.TONE_MAPPER_ACES
	env.tonemap_exposure = 0.92
	env.ssao_enabled = true
	env.ssao_intensity = 1.0
	var we: WorldEnvironment = WorldEnvironment.new()
	we.environment = env
	return we


func _create_sky_environment() -> WorldEnvironment:
	var env: Environment = Environment.new()
	env.background_mode = Environment.BG_SKY
	if not ResourceLoader.exists(CANONICAL_SKY_MAT_PATH):
		_fail("Missing canonical sky material: %s" % CANONICAL_SKY_MAT_PATH)
	else:
		var sky_mat: Material = ResourceLoader.load(CANONICAL_SKY_MAT_PATH) as Material
		if sky_mat == null:
			_fail("Canonical sky material is not a valid Material: %s" % CANONICAL_SKY_MAT_PATH)
		else:
			var sky: Sky = Sky.new()
			sky.sky_material = sky_mat
			env.sky = sky
	env.ambient_light_source = Environment.AMBIENT_SOURCE_SKY
	env.ambient_light_color = Color(0.56, 0.76, 0.97, 1.0)
	env.ambient_light_sky_contribution = 0.78
	env.ambient_light_energy = 0.36
	env.tonemap_mode = Environment.TONE_MAPPER_AGX
	env.tonemap_exposure = 0.96
	env.tonemap_agx_white = 14.0
	env.tonemap_agx_contrast = 1.28
	env.ssao_enabled = true
	env.ssao_radius = 1.15
	env.ssao_intensity = 2.15
	env.ssao_power = 1.5
	env.ssao_detail = 0.35
	env.ssao_horizon = 0.06
	env.ssil_enabled = true
	env.ssil_radius = 2.8
	env.ssil_intensity = 0.42
	env.ssil_sharpness = 0.85
	env.ssil_normal_rejection = 1.0
	env.glow_enabled = true
	env.glow_normalized = true
	env.glow_intensity = 0.16
	env.glow_strength = 0.9
	env.glow_bloom = 0.015
	env.glow_hdr_threshold = 1.65
	env.glow_hdr_scale = 1.2
	env.fog_enabled = true
	env.fog_light_color = Color(0.62, 0.85, 0.97, 1.0)
	env.fog_light_energy = 1.0
	env.fog_sun_scatter = 0.26
	env.fog_density = 0.00032
	env.fog_aerial_perspective = 0.45
	env.fog_sky_affect = 0.06
	env.adjustment_enabled = true
	env.adjustment_brightness = 1.01
	env.adjustment_contrast = 1.04
	env.adjustment_saturation = 1.10
	var we: WorldEnvironment = WorldEnvironment.new()
	we.environment = env
	return we


func _create_canonical_sun_light() -> DirectionalLight3D:
	var sun: DirectionalLight3D = DirectionalLight3D.new()
	sun.light_color = CANONICAL_SUN_COLOR
	sun.light_energy = CANONICAL_SUN_ENERGY
	sun.light_angular_distance = CANONICAL_SUN_ANGULAR_DISTANCE_DEG
	sun.shadow_enabled = true
	sun.shadow_bias = CANONICAL_SUN_SHADOW_BIAS
	sun.shadow_normal_bias = CANONICAL_SUN_SHADOW_NORMAL_BIAS
	sun.shadow_blur = CANONICAL_SUN_SHADOW_BLUR
	sun.rotation = CANONICAL_SUN_ROTATION_RAD
	return sun


func _create_sun_light(energy: float) -> DirectionalLight3D:
	var sun: DirectionalLight3D = DirectionalLight3D.new()
	sun.light_color = Color(1.0, 0.96, 0.90, 1.0)
	sun.light_energy = energy
	sun.shadow_enabled = true
	sun.rotation_degrees = SUN_ROTATION_DEG
	return sun


func _configure_fill_lights(fill_rig: Node3D, specs: Array, floor_y: float) -> void:
	for child in fill_rig.get_children():
		fill_rig.remove_child(child)
		child.free()
	for i in range(specs.size()):
		var ls: Dictionary = specs[i] as Dictionary
		var light: OmniLight3D = OmniLight3D.new()
		var p: Vector3 = ls["pos_m"] as Vector3
		light.position = Vector3(p.x, floor_y + p.y, p.z)
		light.omni_range = float(ls["range_m"])
		light.light_energy = float(ls["energy"])
		light.light_color = FILL_LIGHT_COLOR
		light.light_specular = FILL_LIGHT_SPECULAR
		light.omni_attenuation = FILL_LIGHT_ATTENUATION
		light.shadow_enabled = false
		fill_rig.add_child(light)


func _compute_visual_aabb(root_node: Node3D) -> AABB:
	var have_any: bool = false
	var combined: AABB = AABB()
	var stack: Array[Dictionary] = [{"node": root_node, "xform": Transform3D.IDENTITY}]
	while not stack.is_empty():
		var item: Dictionary = stack.pop_back() as Dictionary
		var node: Node = item["node"] as Node
		var xf: Transform3D = item["xform"] as Transform3D
		if node is MeshInstance3D:
			var mi: MeshInstance3D = node as MeshInstance3D
			if mi.mesh != null:
				var aabb: AABB = xf * mi.mesh.get_aabb()
				combined = aabb if not have_any else combined.merge(aabb)
				have_any = true
		for child in node.get_children():
			var cxf: Transform3D = xf
			if child is Node3D:
				cxf = xf * (child as Node3D).transform
			stack.append({"node": child, "xform": cxf})
	if not have_any:
		return AABB(Vector3(-8.0, 0.0, -8.0), Vector3(16.0, 20.0, 16.0))
	return combined


func _find_streamable_building(game: Node, container_path: String, slug_prefix: String) -> Node3D:
	var container: Node = game.get_node_or_null(container_path)
	if container == null:
		return null
	for child in container.get_children():
		if child is Node3D and child.has_meta("floor_scene_paths"):
			var slug: String = String(child.get_meta("building_slug", ""))
			if slug.begins_with(slug_prefix):
				return child as Node3D
	return null


func _hide_ui_overlays(node: Node) -> void:
	if node is CanvasLayer:
		(node as CanvasLayer).visible = false
	elif node is Control:
		(node as Control).visible = false
	for child in node.get_children():
		_hide_ui_overlays(child)


func _instantiate_generic(scene_path: String) -> Node:
	if not ResourceLoader.exists(scene_path):
		_fail("Missing scene: %s" % scene_path)
		return null
	var packed: PackedScene = ResourceLoader.load(scene_path) as PackedScene
	if packed == null:
		_fail("Failed to load PackedScene: %s" % scene_path)
		return null
	return packed.instantiate()


func _instantiate_scene(scene_path: String) -> Node3D:
	var n: Node = _instantiate_generic(scene_path)
	if n == null:
		return null
	var n3d: Node3D = n as Node3D
	if n3d == null:
		_fail("Scene root is not Node3D: %s" % scene_path)
		n.free()
		return null
	return n3d


func _wait_rendered_frames(count: int) -> void:
	for _i in range(count):
		await process_frame
	await RenderingServer.frame_post_draw


func _grab_viewport_image(vp: Viewport, tag: String) -> Image:
	var tex: ViewportTexture = vp.get_texture()
	if tex == null:
		_fail("%s: viewport texture is null" % tag)
		return null
	var img: Image = tex.get_image()
	if img == null or img.is_empty():
		_fail("%s: captured image is empty" % tag)
		return null
	return img


func _save_image(img: Image, out_path: String) -> void:
	var err: Error = img.save_png(out_path)
	if err != OK:
		_fail("Failed to save PNG '%s' (err=%d)" % [out_path, err])
		return
	print("CAPTURED: %s (%dx%d)" % [out_path, img.get_width(), img.get_height()])


func _finish() -> void:
	for _i in range(EXIT_DRAIN_FRAMES):
		await process_frame
	if _failures.is_empty():
		quit(0)
	else:
		quit(1)
