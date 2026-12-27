## Captures deterministic 1280x720 interior screenshots for representative baked buildings,
## dynamically mounting standalone streamable floor .tscn scenes inside InteriorMount so shells
## are never rendered empty.
## Usage:
##   DISPLAY=:0 Godot --path godot --windowed --resolution 1280x720 \
##     --script res://scripts/capture_interior_screenshots.gd \
##     -- --out-dir=/abs/output/dir --prefix=after
extends SceneTree

const VIEWPORT_WIDTH_PX: int = 1280
const VIEWPORT_HEIGHT_PX: int = 720
const CAMERA_FOV_DEG: float = 72.0
const CAMERA_NEAR_M: float = 0.08
const CAMERA_FAR_M: float = 120.0
const WARMUP_FRAMES_COUNT: int = 8
const EXIT_DRAIN_FRAMES: int = 2

const BUILDINGS_DIR_RES: String = "res://scenes/catalog/buildings"
const CANONICAL_SKY_MAT_PATH: String = "res://assets/world/materials/sky.res"
const SUN_ROTATION_RAD: Vector3 = Vector3(-0.6, 0.7, 0.0);
const SUN_COLOR: Color = Color(1.0, 0.935, 0.79, 1.0);
const SUN_ENERGY: float = 1.68;
const SUN_ANGULAR_DISTANCE_DEG: float = 0.55;
const SUN_SHADOW_BIAS: float = 0.04;
const SUN_SHADOW_NORMAL_BIAS: float = 1.2;
const SUN_SHADOW_BLUR: float = 1.05;
const AMBIENT_COLOR: Color = Color(0.56, 0.76, 0.97, 1.0);
const AMBIENT_SKY_CONTRIBUTION: float = 0.78;
const AMBIENT_ENERGY: float = 0.36;
const TONEMAP_EXPOSURE: float = 0.96;
const TONEMAP_AGX_WHITE: float = 14.0;
const TONEMAP_AGX_CONTRAST: float = 1.28;
const FILL_LIGHT_COLOR: Color = Color(1.0, 0.92, 0.80, 1.0);
const FILL_LIGHT_SPECULAR: float = 0.14;
const FILL_LIGHT_ATTENUATION: float = 1.15;

var _started: bool = false
var _out_dir: String = ""
var _prefix: String = "capture"
var _failures: Array[String] = []


func _initialize() -> void:
	if _started:
		return
	_started = true
	call_deferred("_run_capture")


func _build_capture_specs() -> Array[Dictionary]:
	return [
		{
			"slug": "suburban_house_blue",
			"scene_path": "%s/suburban_house_blue.tscn" % BUILDINGS_DIR_RES,
			"label": "suburban house interior",
			"floor_idx": 0,
			"cam_pos_m": Vector3(-0.35, 1.94, 3.30),
			"look_at_m": Vector3(0.45, 1.29, -2.60),
			"fill_lights": [],
		},
		{
			"slug": "strip_shop_blue",
			"scene_path": "%s/strip_shop_blue.tscn" % BUILDINGS_DIR_RES,
			"label": "grocery store interior",
			"floor_idx": 0,
			"cam_pos_m": Vector3(-0.90, 2.24, 4.75),
			"look_at_m": Vector3(0.40, 1.34, -2.50),
			"fill_lights": [],
		},
		{
			"slug": "urban_midrise_eco",
			"scene_path": "%s/urban_midrise_eco.tscn" % BUILDINGS_DIR_RES,
			"label": "eco office interior",
			"floor_idx": 0,
			"cam_pos_m": Vector3(-0.80, 2.75, 4.50),
			"look_at_m": Vector3(0.45, 1.95, -2.50),
			"fill_lights": [
				{"pos_m": Vector3(0.0, 3.45, 1.20), "range_m": 16.0, "energy": 0.85},
				{"pos_m": Vector3(0.0, 3.40, -3.10), "range_m": 12.0, "energy": 0.65},
			],
		},
		{
			"slug": "urban_midrise_cream",
			"scene_path": "%s/urban_midrise_cream.tscn" % BUILDINGS_DIR_RES,
			"label": "bank hall interior",
			"floor_idx": 0,
			"cam_pos_m": Vector3(-0.80, 2.75, 4.50),
			"look_at_m": Vector3(0.45, 1.95, -2.50),
			"fill_lights": [
				{"pos_m": Vector3(0.0, 3.45, 1.20), "range_m": 16.0, "energy": 0.85},
				{"pos_m": Vector3(0.0, 3.40, -3.10), "range_m": 12.0, "energy": 0.65},
			],
		},
		{
			"slug": "mega_block_art_deco",
			"scene_path": "%s/mega_block_art_deco.tscn" % BUILDINGS_DIR_RES,
			"label": "art deco corporate lobby",
			"floor_idx": 0,
			"cam_pos_m": Vector3(-1.40, 3.60, 8.10),
			"look_at_m": Vector3(0.50, 2.60, -4.50),
			"fill_lights": [
				{"pos_m": Vector3(0.0, 4.55, 2.20), "range_m": 24.0, "energy": 0.85},
				{"pos_m": Vector3(0.0, 4.55, -4.50), "range_m": 22.0, "energy": 0.75},
			],
		},
		{
			"slug": "mega_block_slate",
			"scene_path": "%s/mega_block_slate.tscn" % BUILDINGS_DIR_RES,
			"label": "slate tower lobby interior",
			"floor_idx": 0,
			"cam_pos_m": Vector3(-1.40, 3.60, 8.10),
			"look_at_m": Vector3(0.50, 2.60, -4.50),
			"fill_lights": [
				{"pos_m": Vector3(0.0, 4.55, 2.20), "range_m": 24.0, "energy": 0.85},
				{"pos_m": Vector3(0.0, 4.55, -4.50), "range_m": 22.0, "energy": 0.75},
			],
		},
		{
			"slug": "wilderness_lodge",
			"scene_path": "res://scenes/world/landmarks/wilderness_lodge.tscn",
			"label": "wilderness lodge great room",
			"floor_idx": -1,
			"cam_pos_m": Vector3(-0.90, 2.54, 5.95),
			"look_at_m": Vector3(0.20, 1.84, -4.50),
			"fill_lights": [],
		},
	]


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
		_fail("Cannot capture rendered PNGs under headless display server; run with a display driver")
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

	var viewport: SubViewport = _create_capture_viewport()
	var stage: Node3D = Node3D.new()
	stage.name = "CaptureStage"
	viewport.add_child(stage)

	stage.add_child(_create_world_environment())
	stage.add_child(_create_sun_light())

	var camera: Camera3D = _create_camera()
	stage.add_child(camera)

	var fill_rig: Node3D = Node3D.new()
	fill_rig.name = "DistrictFillRig"
	stage.add_child(fill_rig)

	root.add_child(viewport)

	var specs: Array[Dictionary] = _build_capture_specs()
	var captured_count: int = 0
	for spec in specs:
		var ok: bool = await _capture_single_scene(viewport, stage, fill_rig, camera, spec)
		if ok:
			captured_count += 1

	viewport.queue_free()
	print(
		"CAPTURE_SUMMARY: captured=%d/%d prefix=%s out_dir=%s failures=%d"
		% [captured_count, specs.size(), _prefix, _out_dir, _failures.size()]
	)
	await _finish()


func _create_capture_viewport() -> SubViewport:
	var vp: SubViewport = SubViewport.new()
	vp.name = "InteriorCaptureViewport"
	vp.size = Vector2i(VIEWPORT_WIDTH_PX, VIEWPORT_HEIGHT_PX)
	vp.own_world_3d = true
	vp.transparent_bg = false
	vp.msaa_3d = Viewport.MSAA_4X
	vp.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	vp.render_target_clear_mode = SubViewport.CLEAR_MODE_ALWAYS
	return vp


func _create_world_environment() -> WorldEnvironment:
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
	env.ambient_light_color = AMBIENT_COLOR
	env.ambient_light_sky_contribution = AMBIENT_SKY_CONTRIBUTION
	env.ambient_light_energy = AMBIENT_ENERGY
	env.tonemap_mode = Environment.TONE_MAPPER_AGX
	env.tonemap_exposure = TONEMAP_EXPOSURE
	env.tonemap_agx_white = TONEMAP_AGX_WHITE
	env.tonemap_agx_contrast = TONEMAP_AGX_CONTRAST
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

	var world_env: WorldEnvironment = WorldEnvironment.new()
	world_env.name = "CaptureWorldEnvironment"
	world_env.environment = env
	return world_env


func _create_sun_light() -> DirectionalLight3D:
	var sun: DirectionalLight3D = DirectionalLight3D.new()
	sun.name = "CaptureSun"
	sun.light_color = SUN_COLOR
	sun.light_energy = SUN_ENERGY
	sun.light_angular_distance = SUN_ANGULAR_DISTANCE_DEG
	sun.shadow_enabled = true
	sun.shadow_bias = SUN_SHADOW_BIAS
	sun.shadow_normal_bias = SUN_SHADOW_NORMAL_BIAS
	sun.shadow_blur = SUN_SHADOW_BLUR
	sun.rotation = SUN_ROTATION_RAD
	return sun


func _create_camera() -> Camera3D:
	var cam: Camera3D = Camera3D.new()
	cam.name = "CaptureCamera"
	cam.fov = CAMERA_FOV_DEG
	cam.near = CAMERA_NEAR_M
	cam.far = CAMERA_FAR_M
	cam.current = true
	return cam


func _configure_fill_lights(fill_rig: Node3D, light_specs: Array) -> void:
	for child in fill_rig.get_children():
		fill_rig.remove_child(child)
		child.free()

	for i in range(light_specs.size()):
		var light_spec: Dictionary = light_specs[i] as Dictionary
		var light: OmniLight3D = OmniLight3D.new()
		light.name = "CaptureFillLight_%02d" % i
		light.position = light_spec["pos_m"] as Vector3
		light.omni_range = float(light_spec["range_m"])
		light.light_energy = float(light_spec["energy"])
		light.light_color = FILL_LIGHT_COLOR
		light.light_specular = FILL_LIGHT_SPECULAR
		light.omni_attenuation = FILL_LIGHT_ATTENUATION
		light.shadow_enabled = false
		fill_rig.add_child(light)


func _mount_streamable_floor(instance: Node3D, floor_idx: int, slug: String) -> void:
	if floor_idx < 0 or not instance.has_meta("floor_scene_paths"):
		return
	var mount: Node3D = instance.get_node_or_null("InteriorMount") as Node3D
	if mount == null:
		_fail("%s: missing InteriorMount for standalone floor mounting" % slug)
		return
	var paths: PackedStringArray = instance.get_meta("floor_scene_paths", PackedStringArray()) as PackedStringArray
	var heights: PackedFloat32Array = instance.get_meta("floor_heights_m", PackedFloat32Array()) as PackedFloat32Array
	if floor_idx >= paths.size():
		_fail("%s: floor_idx=%d out of range for floor_scene_paths len=%d" % [slug, floor_idx, paths.size()])
		return
	var fpath: String = paths[floor_idx]
	if not ResourceLoader.exists(fpath):
		_fail("%s: missing standalone floor scene: %s" % [slug, fpath])
		return
	var fpacked: PackedScene = ResourceLoader.load(fpath) as PackedScene
	if fpacked == null:
		_fail("%s: failed to load floor scene: %s" % [slug, fpath])
		return
	var fnode: Node3D = fpacked.instantiate() as Node3D
	if fnode == null:
		_fail("%s: floor scene root is not Node3D: %s" % [slug, fpath])
		return
	fnode.name = "Floor_%02d" % floor_idx
	fnode.position = Vector3(0.0, heights[floor_idx] if floor_idx < heights.size() else 0.0, 0.0)
	mount.add_child(fnode)


func _capture_single_scene(
	viewport: SubViewport,
	stage: Node3D,
	fill_rig: Node3D,
	camera: Camera3D,
	spec: Dictionary
) -> bool:
	var slug: String = String(spec["slug"])
	var scene_path: String = String(spec["scene_path"])
	if not ResourceLoader.exists(scene_path):
		_fail("Missing scene file: %s" % scene_path)
		return false

	var packed: PackedScene = ResourceLoader.load(scene_path) as PackedScene
	if packed == null:
		_fail("Failed to load PackedScene: %s" % scene_path)
		return false

	var instance: Node3D = packed.instantiate() as Node3D
	if instance == null:
		_fail("Scene root is not Node3D: %s" % scene_path)
		return false

	stage.add_child(instance)
	_mount_streamable_floor(instance, int(spec.get("floor_idx", -1)), slug)
	_configure_fill_lights(fill_rig, spec["fill_lights"] as Array)

	var cam_pos_m: Vector3 = spec["cam_pos_m"] as Vector3
	var look_at_m: Vector3 = spec["look_at_m"] as Vector3
	camera.position = cam_pos_m
	camera.look_at(look_at_m, Vector3.UP)
	camera.current = true

	for _i in range(WARMUP_FRAMES_COUNT):
		await process_frame
	await RenderingServer.frame_post_draw

	var vp_tex: ViewportTexture = viewport.get_texture()
	if vp_tex == null:
		_fail("Viewport texture is null for %s" % slug)
		stage.remove_child(instance)
		instance.free()
		return false

	var img: Image = vp_tex.get_image()
	if img == null or img.is_empty():
		_fail("Captured image is empty for %s" % slug)
		stage.remove_child(instance)
		instance.free()
		return false

	var out_path: String = _out_dir.path_join("%s_%s.png" % [_prefix, slug])
	var save_err: Error = img.save_png(out_path)
	stage.remove_child(instance)
	instance.free()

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
