## Captures deterministic 1280x720 Forward+ UI consistency screenshots from live main.tscn:
## default Gameplay HUD, Master Map ([M]), Activity Journal ([J] all 3 tabs), Wardrobe ([I]),
## and F3 Debug Overlay (Compact and Full showing live building-stream stats).
## Usage:
##   DISPLAY=:0 Godot --path godot --windowed --resolution 1280x720 \
##     --script res://scripts/capture_ui_shots.gd \
##     -- --out-dir=/abs/output/dir --prefix=ui_iter1
extends SceneTree

const MAIN_SCENE_PATH: String = "res://scenes/main.tscn"
const VIEWPORT_WIDTH_PX: int = 1280
const VIEWPORT_HEIGHT_PX: int = 720
const INITIAL_WARMUP_FRAMES: int = 24
const UI_SETTLE_FRAMES: int = 10
const KEY_HOLD_FRAMES: int = 3
const EXIT_DRAIN_FRAMES: int = 2

var _started: bool = false
var _out_dir: String = ""
var _prefix: String = "ui"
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

	root.size = Vector2i(VIEWPORT_WIDTH_PX, VIEWPORT_HEIGHT_PX)
	DisplayServer.window_set_size(Vector2i(VIEWPORT_WIDTH_PX, VIEWPORT_HEIGHT_PX))

	var packed: PackedScene = ResourceLoader.load(MAIN_SCENE_PATH) as PackedScene
	if packed == null:
		_fail("Failed to load main scene: %s" % MAIN_SCENE_PATH)
		await _finish()
		return

	var game: Node = packed.instantiate()
	if game == null:
		_fail("Failed to instantiate main scene")
		await _finish()
		return

	root.add_child(game)
	await _wait_frames(INITIAL_WARMUP_FRAMES)

	# 1. Default Gameplay HUD.
	await _capture_shot("01_gameplay_hud")

	# 2. Master Map ([M]).
	await _tap_key(KEY_M)
	await _capture_shot("02_master_map")
	await _tap_key(KEY_M)

	# 3. Activity Journal ([J]) — all 3 tabs.
	await _tap_key(KEY_J)
	await _capture_shot("03_journal_tasks")

	await _click_button_with_prefix(game, "CHALLENGES")
	await _capture_shot("04_journal_challenges")

	await _click_button_with_prefix(game, "RACES")
	await _capture_shot("05_journal_races")
	await _click_button_with_prefix(game, "SECRETS")
	await _capture_shot("05b_journal_secrets")
	await _tap_key(KEY_J)

	# 4. Wardrobe ([I]).
	if game.has_method("debug_set_wardrobe_visible"):
		game.call("debug_set_wardrobe_visible", true)
		await _wait_frames(UI_SETTLE_FRAMES)
	else:
		await _tap_key(KEY_I)
	await _capture_shot("06_wardrobe")
	if game.has_method("debug_set_wardrobe_visible"):
		game.call("debug_set_wardrobe_visible", false)
		await _wait_frames(UI_SETTLE_FRAMES)
	else:
		await _tap_key(KEY_I)

	# 5. F3 Debug Overlay (Compact & Full showing building-stream stats).
	await _tap_key(KEY_F3)
	await _capture_shot("07_debug_compact")
	await _tap_key(KEY_F3)
	await _capture_shot("08_debug_full")
	await _tap_key(KEY_F3)

	# 6. Controls & Controller Remapping menu ([K]).
	await _tap_key(KEY_K)
	await _capture_shot("09_controls_menu")
	await _tap_key(KEY_K)

	game.queue_free()
	print("UI_CAPTURE_SUMMARY: prefix=%s out_dir=%s failures=%d" % [_prefix, _out_dir, _failures.size()])
	await _finish()


func _tap_key(keycode: Key) -> void:
	var down: InputEventKey = InputEventKey.new()
	down.keycode = keycode
	down.physical_keycode = keycode
	down.pressed = true
	Input.parse_input_event(down)
	await _wait_frames(KEY_HOLD_FRAMES)

	var up: InputEventKey = InputEventKey.new()
	up.keycode = keycode
	up.physical_keycode = keycode
	up.pressed = false
	Input.parse_input_event(up)
	await _wait_frames(UI_SETTLE_FRAMES)


func _click_button_with_prefix(root_node: Node, text_prefix: String) -> void:
	var btn: Button = _find_visible_button_by_prefix(root_node, text_prefix)
	if btn == null:
		_fail("Could not find visible button with prefix '%s'" % text_prefix)
		return

	var pos: Vector2 = btn.get_global_rect().get_center()
	var motion: InputEventMouseMotion = InputEventMouseMotion.new()
	motion.position = pos
	motion.global_position = pos
	Input.parse_input_event(motion)
	await _wait_frames(2)

	var press: InputEventMouseButton = InputEventMouseButton.new()
	press.button_index = MOUSE_BUTTON_LEFT
	press.pressed = true
	press.position = pos
	press.global_position = pos
	Input.parse_input_event(press)
	for _i in range(4):
		await physics_frame
		await process_frame

	var release: InputEventMouseButton = InputEventMouseButton.new()
	release.button_index = MOUSE_BUTTON_LEFT
	release.pressed = false
	release.position = pos
	release.global_position = pos
	Input.parse_input_event(release)
	for _i in range(UI_SETTLE_FRAMES):
		await physics_frame
		await process_frame


func _find_visible_button_by_prefix(node: Node, prefix: String) -> Button:
	if node is Button:
		var b: Button = node as Button
		if b.is_visible_in_tree() and b.text.begins_with(prefix):
			return b
	for child in node.get_children():
		var found: Button = _find_visible_button_by_prefix(child, prefix)
		if found != null:
			return found
	return null


func _capture_shot(slug: String) -> void:
	await _wait_frames(4)
	await RenderingServer.frame_post_draw
	var tex: ViewportTexture = root.get_texture()
	if tex == null:
		_fail("%s: viewport texture is null" % slug)
		return
	var img: Image = tex.get_image()
	if img == null or img.is_empty():
		_fail("%s: captured image is empty" % slug)
		return
	var out_path: String = _out_dir.path_join("%s_%s.png" % [_prefix, slug])
	var err: Error = img.save_png(out_path)
	if err != OK:
		_fail("Failed to save PNG '%s' (err=%d)" % [out_path, err])
		return
	print("CAPTURED: %s (%dx%d)" % [out_path, img.get_width(), img.get_height()])


func _wait_frames(count: int) -> void:
	for _i in range(count):
		await process_frame


func _finish() -> void:
	for _i in range(EXIT_DRAIN_FRAMES):
		await process_frame
	if _failures.is_empty():
		quit(0)
	else:
		quit(1)
