## Two-process headless E2E verification suite for cross-platform multiplayer co-op.
## Runs in either `--mp-e2e-role host` or `--mp-e2e-role client` mode with a shared
## `--mp-e2e-file <path>` handoff file passed after `--` via OS.get_cmdline_user_args().
## Note: under `--headless`, Forward+ GPU rendering/compute is skipped
## (`RenderingServer.get_rendering_device() == null`), so this verifies networking,
## UI flows, version sync, remote rig replication, gear sync, chaos sync, warp,
## disconnect, and zero-orphan teardown rather than GPU visuals.
extends SceneTree

const MAIN_SCENE := preload("res://scenes/main.tscn")

const BACKUP_PATHS: Array[String] = [
	"user://multiplayer_prefs.cfg",
]

const VIEWPORT_WIDTH_PX: int = 1280
const VIEWPORT_HEIGHT_PX: int = 720
const SETTLE_PHYSICS_FRAMES: int = 8
const EXIT_DRAIN_FRAMES: int = 4
const WAIT_TIMEOUT_SECS: float = 20.0
const POLL_STEP_FRAMES: int = 2
const MOVE_INPUT_FRAMES: int = 36
const CLIENT_MOVE_FRAMES: int = 24

const HOST_PLAYER_NAME: String = "HostFerret"
const CLIENT_PLAYER_NAME: String = "FriendFerret"
const HOST_PORT_STR: String = "17777"
const TEST_GEAR_INDEX: int = 1
const TEST_CHAOS_POINTS: int = 250
const TEST_CHAOS_LABEL: String = "E2E CHAOS"

const MIN_HOST_MOVE_DIST_M: float = 1.0
const MIN_CLIENT_MOVE_DIST_M: float = 0.5
const MAX_WARP_DIST_M: float = 5.0
const EMPTY_GEAR_SENTINEL_NEG: int = -1
const EMPTY_GEAR_SENTINEL_U16: int = 65535

var _failures: Array[String] = []
var _checks_passed: int = 0
var _started: bool = false
var _backups: Dictionary = {}
var _role: String = ""
var _handoff_path: String = ""


func _initialize() -> void:
	if _started:
		return
	_started = true
	call_deferred("_run")


func _fail(msg: String) -> void:
	_failures.append(msg)
	push_error("FAIL [%s]: %s" % [_role if not _role.is_empty() else "init", msg])


func _pass(label: String, detail: String) -> void:
	_checks_passed += 1
	print("OK [%s/%s]: %s" % [_role, label, detail])


func _step_frames(count: int) -> void:
	for _i in range(count):
		await physics_frame
		await process_frame


func _parse_user_args() -> bool:
	var args: PackedStringArray = OS.get_cmdline_user_args()
	var idx: int = 0
	while idx < args.size():
		var arg: String = args[idx]
		if arg == "--mp-e2e-role" and idx + 1 < args.size():
			_role = args[idx + 1].strip_edges().to_lower()
			idx += 2
			continue
		if arg == "--mp-e2e-file" and idx + 1 < args.size():
			_handoff_path = args[idx + 1].strip_edges()
			idx += 2
			continue
		idx += 1

	if _role != "host" and _role != "client":
		_fail("Expected --mp-e2e-role host|client, got '%s'" % _role)
		return false
	if _handoff_path.is_empty():
		_fail("Missing --mp-e2e-file <path>")
		return false
	return true


func _backup_and_clear_files() -> void:
	_backups.clear()
	for path in BACKUP_PATHS:
		if not FileAccess.file_exists(path):
			_backups[path] = null
			continue
		var file: FileAccess = FileAccess.open(path, FileAccess.READ)
		if file != null:
			_backups[path] = file.get_buffer(file.get_length())
			file.close()
		else:
			_backups[path] = null
			_fail("Failed to read backup for %s" % path)
		var abs_path: String = ProjectSettings.globalize_path(path)
		var err: Error = DirAccess.remove_absolute(abs_path)
		if err != OK:
			_fail("Failed to clear %s (err=%d)" % [abs_path, err])


func _restore_files() -> void:
	for path in BACKUP_PATHS:
		var abs_path: String = ProjectSettings.globalize_path(path)
		var saved: Variant = _backups.get(path, null)
		if saved is PackedByteArray:
			var file: FileAccess = FileAccess.open(path, FileAccess.WRITE)
			if file != null:
				file.store_buffer(saved as PackedByteArray)
				file.close()
			else:
				_fail("Failed to restore %s" % path)
		elif FileAccess.file_exists(path):
			var err: Error = DirAccess.remove_absolute(abs_path)
			if err != OK:
				_fail("Failed to remove test artifact %s (err=%d)" % [abs_path, err])


func _write_handoff_marker(phase: String, payload: String) -> bool:
	var path: String = _handoff_path
	if phase != "join_code":
		path = "%s.%s" % [_handoff_path, phase]
	var tmp_path: String = "%s.tmp" % path
	var file: FileAccess = FileAccess.open(tmp_path, FileAccess.WRITE)
	if file == null:
		_fail("Failed to open handoff temp file '%s' (err=%d)" % [tmp_path, FileAccess.get_open_error()])
		return false
	file.store_string(payload)
	file.flush()
	file.close()
	var err: Error = DirAccess.rename_absolute(tmp_path, path)
	if err != OK:
		_fail("Failed to atomically rename '%s' -> '%s' (err=%d)" % [tmp_path, path, err])
		return false
	return true


func _read_handoff_marker(phase: String) -> String:
	var path: String = _handoff_path
	if phase != "join_code":
		path = "%s.%s" % [_handoff_path, phase]
	if not FileAccess.file_exists(path):
		return ""
	var file: FileAccess = FileAccess.open(path, FileAccess.READ)
	if file == null:
		return ""
	var text: String = file.get_as_text().strip_edges()
	file.close()
	return text


func _press_button_by_name(game_root: Node3D, node_name: String) -> bool:
	var node: Node = game_root.find_child(node_name, true, false)
	if not (node is Button):
		_fail("Missing button node '%s'" % node_name)
		return false
	var btn: Button = node as Button
	if not btn.is_visible_in_tree():
		_fail("Button '%s' is not visible" % node_name)
		return false
	if btn.disabled:
		_fail("Button '%s' is unexpectedly disabled" % node_name)
		return false
	var pos: Vector2 = btn.get_global_rect().get_center()
	var motion := InputEventMouseMotion.new()
	motion.position = pos
	motion.global_position = pos
	Input.parse_input_event(motion)
	await _step_frames(2)

	var down := InputEventMouseButton.new()
	down.button_index = MOUSE_BUTTON_LEFT
	down.pressed = true
	down.position = pos
	down.global_position = pos
	Input.parse_input_event(down)
	await _step_frames(3)

	var up := InputEventMouseButton.new()
	up.button_index = MOUSE_BUTTON_LEFT
	up.pressed = false
	up.position = pos
	up.global_position = pos
	Input.parse_input_event(up)
	await _step_frames(4)
	return true


func _set_line_edit_text(game_root: Node3D, node_name: String, text: String) -> bool:
	var node: Node = game_root.find_child(node_name, true, false)
	if not (node is LineEdit):
		_fail("Missing LineEdit node '%s'" % node_name)
		return false
	var edit: LineEdit = node as LineEdit
	if not edit.is_visible_in_tree():
		_fail("LineEdit '%s' is not visible" % node_name)
		return false
	edit.text = text
	return true


func _menu_state(game_root: Node3D) -> Dictionary:
	var raw: Variant = game_root.call("debug_menu_state")
	if raw is Dictionary:
		return raw as Dictionary
	return {}


func _mp_state(game_root: Node3D) -> Dictionary:
	var raw: Variant = game_root.call("debug_mp_state")
	if raw is Dictionary:
		return raw as Dictionary
	return {}


func _ferret_pos(game_root: Node3D) -> Vector3:
	var raw: Variant = game_root.call("debug_ferret_state")
	if raw is Dictionary:
		return (raw as Dictionary).get("pos", Vector3.ZERO) as Vector3
	return Vector3.ZERO


func _now_secs() -> float:
	return float(Time.get_ticks_msec()) * 0.001


func _check_version_and_badge(game_root: Node3D) -> bool:
	var ok: bool = true
	var cfg_version: String = str(ProjectSettings.get_setting("application/config/version", "")).strip_edges()
	var st: Dictionary = _mp_state(game_root)
	var mp_version: String = str(st.get("game_version", "")).strip_edges()
	var local_platform: String = str(st.get("local_platform", "")).strip_edges()

	if cfg_version.is_empty():
		_fail("ProjectSettings application/config/version is empty")
		ok = false
	if mp_version.is_empty() or cfg_version != mp_version:
		_fail("Version mismatch: project.godot='%s' vs mp_state='%s'" % [cfg_version, mp_version])
		ok = false

	var badge_node: Node = game_root.find_child("MpVersionLabel", true, false)
	if not (badge_node is Label):
		_fail("Missing MpVersionLabel in MultiplayerOverlay")
		return false
	var badge: Label = badge_node as Label
	if not badge.is_visible_in_tree():
		_fail("MpVersionLabel is not visible")
		ok = false
	var badge_text: String = badge.text
	var expected_ver_token: String = "v%s" % mp_version
	if not badge_text.contains(expected_ver_token):
		_fail("MpVersionLabel '%s' does not contain '%s'" % [badge_text, expected_ver_token])
		ok = false
	if local_platform.is_empty() or not badge_text.contains(local_platform):
		_fail("MpVersionLabel '%s' does not contain platform '%s'" % [badge_text, local_platform])
		ok = false

	if ok:
		_pass("version_and_badge", "version=%s platform=%s badge='%s'" % [mp_version, local_platform, badge_text])
	return ok


func _has_non_empty_gear(mp_state: Dictionary) -> bool:
	var peer_gear_raw: Variant = mp_state.get("peer_gear", [])
	if not (peer_gear_raw is Array):
		return false
	var peer_gear: Array = peer_gear_raw as Array
	for entry in peer_gear:
		if entry is PackedInt32Array:
			var arr: PackedInt32Array = entry as PackedInt32Array
			for val in arr:
				if val != EMPTY_GEAR_SENTINEL_NEG and val != EMPTY_GEAR_SENTINEL_U16:
					return true
	return false


func _first_non_empty_gear_list(mp_state: Dictionary) -> Array[int]:
	var out: Array[int] = []
	var peer_gear_raw: Variant = mp_state.get("peer_gear", [])
	if not (peer_gear_raw is Array):
		return out
	for entry in peer_gear_raw as Array:
		if entry is PackedInt32Array:
			for val in entry as PackedInt32Array:
				if val != EMPTY_GEAR_SENTINEL_NEG and val != EMPTY_GEAR_SENTINEL_U16:
					out.append(val)
	return out


func _find_peer_id_by_name(mp_state: Dictionary, target_name: String) -> int:
	var names_raw: Variant = mp_state.get("peer_names", [])
	var ids_raw: Variant = mp_state.get("peer_ids", [])
	if not (names_raw is Array) or not (ids_raw is Array):
		return -1
	var names: Array = names_raw as Array
	var ids: Array = ids_raw as Array
	var count: int = mini(names.size(), ids.size())
	for i in range(count):
		if str(names[i]) == target_name:
			return int(ids[i])
	return -1


func _peer_has_name_and_platform(mp_state: Dictionary, target_name: String) -> String:
	var names_raw: Variant = mp_state.get("peer_names", [])
	var plats_raw: Variant = mp_state.get("peer_platforms", [])
	if not (names_raw is Array) or not (plats_raw is Array):
		return ""
	var names: Array = names_raw as Array
	var plats: Array = plats_raw as Array
	var count: int = mini(names.size(), plats.size())
	for i in range(count):
		if str(names[i]) == target_name:
			return str(plats[i]).strip_edges()
	return ""


func _run_host(game_root: Node3D) -> void:
	game_root.call("debug_open_main_menu")
	await _step_frames(4)
	if not await _press_button_by_name(game_root, "MainMenuMultiplayerBtn"):
		return
	await _step_frames(3)
	if not bool(_menu_state(game_root).get("multiplayer_visible", false)):
		_fail("Expected multiplayer_visible == true after pressing MainMenuMultiplayerBtn")
		return
	_check_version_and_badge(game_root)

	if not _set_line_edit_text(game_root, "MpPlayerNameInput", HOST_PLAYER_NAME):
		return
	if not _set_line_edit_text(game_root, "MpHostPortInput", HOST_PORT_STR):
		return
	await _step_frames(2)
	if not await _press_button_by_name(game_root, "MpHostStartBtn"):
		return

	var deadline: float = _now_secs() + WAIT_TIMEOUT_SECS
	var join_code: String = ""
	var st: Dictionary = {}
	while _now_secs() < deadline:
		st = _mp_state(game_root)
		join_code = str(st.get("join_code", "")).strip_edges()
		if str(st.get("role", "")) == "host" and join_code.begins_with("FRIZ-"):
			break
		await _step_frames(POLL_STEP_FRAMES)

	if str(st.get("role", "")) != "host" or not join_code.begins_with("FRIZ-"):
		_fail("Host failed to start with FRIZ- join code: %s" % str(st))
		return
	_pass("host_started", "role=host port=%d join_code=%s" % [int(st.get("bound_port", 0)), join_code])

	if not _write_handoff_marker("join_code", join_code):
		return

	deadline = _now_secs() + WAIT_TIMEOUT_SECS
	var client_platform: String = ""
	while _now_secs() < deadline:
		st = _mp_state(game_root)
		client_platform = _peer_has_name_and_platform(st, CLIENT_PLAYER_NAME)
		if int(st.get("remote_rig_count", 0)) == 1 and not client_platform.is_empty():
			break
		await _step_frames(POLL_STEP_FRAMES)

	if int(st.get("remote_rig_count", 0)) != 1 or client_platform.is_empty():
		_fail("Timed out waiting for client '%s' (state=%s)" % [CLIENT_PLAYER_NAME, str(st)])
		return
	if client_platform != "Linux":
		_fail("Expected client platform 'Linux', got '%s'" % client_platform)
		return
	_pass("client_joined", "remote_rig_count=1 peer=%s platform=%s" % [CLIENT_PLAYER_NAME, client_platform])

	# Resume gameplay so Host drives forward, equips gear, dooks, and awards chaos.
	if not await _press_button_by_name(game_root, "MpResumeBtn"):
		return
	await _step_frames(6)
	var menu_st: Dictionary = _menu_state(game_root)
	if not bool(menu_st.get("hud_visible", false)):
		_fail("Expected hud_visible == true after MpResumeBtn (menu=%s)" % str(menu_st))
		return

	# Wait for Client to sample our initial position before moving.
	deadline = _now_secs() + WAIT_TIMEOUT_SECS
	while _now_secs() < deadline:
		if _read_handoff_marker("client_ready") == "1":
			break
		await _step_frames(POLL_STEP_FRAMES)
	if _read_handoff_marker("client_ready") != "1":
		_fail("Timed out waiting for client_ready marker")
		return

	var pos_start: Vector3 = _ferret_pos(game_root)
	game_root.call("debug_set_ferret_input", 0.0, 1.0, true, false, false, false)
	await _step_frames(MOVE_INPUT_FRAMES)
	game_root.call("debug_clear_input")
	await _step_frames(6)
	var pos_end: Vector3 = _ferret_pos(game_root)
	var move_dist: float = Vector2(pos_end.x - pos_start.x, pos_end.z - pos_start.z).length()
	if move_dist <= MIN_HOST_MOVE_DIST_M:
		_fail("Host ferret moved only %.3f m (expected > %.2f m)" % [move_dist, MIN_HOST_MOVE_DIST_M])
		return

	var equipped: bool = bool(game_root.call("debug_equip_gear_index", TEST_GEAR_INDEX, true))
	if not equipped:
		_fail("debug_equip_gear_index(%d, true) returned false" % TEST_GEAR_INDEX)
		return
	game_root.call("debug_mp_trigger_dook")
	game_root.call("debug_mp_award_chaos", TEST_CHAOS_POINTS, TEST_CHAOS_LABEL)
	await _step_frames(10)
	var host_chaos: int = int(_mp_state(game_root).get("chaos_score", 0))
	if host_chaos < TEST_CHAOS_POINTS:
		_fail("Host chaos score %d < expected %d" % [host_chaos, TEST_CHAOS_POINTS])
		return
	_pass("host_actions", "moved=%.2fm equipped_gear_idx=%d dook=sent chaos=%d" % [
		move_dist, TEST_GEAR_INDEX, host_chaos,
	])
	if not _write_handoff_marker("host_ready", "1"):
		return

	# Wait for Client to verify sync, warp, and disconnect cleanly.
	deadline = _now_secs() + WAIT_TIMEOUT_SECS
	while _now_secs() < deadline:
		st = _mp_state(game_root)
		if int(st.get("remote_rig_count", -1)) == 0:
			break
		await _step_frames(POLL_STEP_FRAMES)

	if int(st.get("remote_rig_count", -1)) != 0:
		_fail("Timed out waiting for client disconnect (remote_rig_count=%d)" % int(st.get("remote_rig_count", -1)))
		return
	_pass("client_disconnected", "remote_rig_count=0")

	game_root.call("debug_mp_disconnect")
	await _step_frames(6)
	var final_st: Dictionary = _mp_state(game_root)
	if str(final_st.get("role", "")) != "offline" or int(final_st.get("remote_rig_count", -1)) != 0:
		_fail("Host failed to disconnect cleanly: %s" % str(final_st))
		return
	_pass("host_disconnect", "role=offline remote_rig_count=0")


func _run_client(game_root: Node3D) -> void:
	var deadline: float = _now_secs() + WAIT_TIMEOUT_SECS
	var join_code: String = ""
	while _now_secs() < deadline:
		join_code = _read_handoff_marker("join_code")
		if join_code.begins_with("FRIZ-"):
			break
		await _step_frames(POLL_STEP_FRAMES)
	if not join_code.begins_with("FRIZ-"):
		_fail("Timed out waiting for FRIZ- join code in '%s'" % _handoff_path)
		return
	_pass("received_join_code", "join_code=%s" % join_code)

	game_root.call("debug_open_main_menu")
	await _step_frames(4)
	if not await _press_button_by_name(game_root, "MainMenuMultiplayerBtn"):
		return
	await _step_frames(3)
	if not bool(_menu_state(game_root).get("multiplayer_visible", false)):
		_fail("Expected multiplayer_visible == true after pressing MainMenuMultiplayerBtn")
		return
	_check_version_and_badge(game_root)

	if not _set_line_edit_text(game_root, "MpPlayerNameInput", CLIENT_PLAYER_NAME):
		return
	if not _set_line_edit_text(game_root, "MpJoinTargetInput", join_code):
		return
	await _step_frames(2)
	if not await _press_button_by_name(game_root, "MpJoinStartBtn"):
		return

	deadline = _now_secs() + WAIT_TIMEOUT_SECS
	var st: Dictionary = {}
	var host_platform: String = ""
	while _now_secs() < deadline:
		st = _mp_state(game_root)
		host_platform = _peer_has_name_and_platform(st, HOST_PLAYER_NAME)
		if str(st.get("role", "")) == "client" and int(st.get("remote_rig_count", 0)) == 1 and not host_platform.is_empty():
			break
		await _step_frames(POLL_STEP_FRAMES)

	if str(st.get("role", "")) != "client" or int(st.get("remote_rig_count", 0)) != 1 or host_platform.is_empty():
		_fail("Client failed to connect to '%s' (state=%s)" % [HOST_PLAYER_NAME, str(st)])
		return
	var host_id: int = _find_peer_id_by_name(st, HOST_PLAYER_NAME)
	if host_id < 0:
		_fail("Failed to find host peer_id for '%s' in %s" % [HOST_PLAYER_NAME, str(st)])
		return
	_pass("client_connected", "role=client remote_rig_count=1 host=%s host_id=%d platform=%s" % [
		HOST_PLAYER_NAME, host_id, host_platform,
	])

	if not await _press_button_by_name(game_root, "MpResumeBtn"):
		return
	await _step_frames(6)
	var menu_st: Dictionary = _menu_state(game_root)
	if not bool(menu_st.get("hud_visible", false)):
		_fail("Expected hud_visible == true after MpResumeBtn (menu=%s)" % str(menu_st))
		return

	# Sample initial remote host position before host moves.
	var initial_positions: Array = _mp_state(game_root).get("peer_positions", []) as Array
	if initial_positions.is_empty():
		_fail("Expected non-empty peer_positions for Host")
		return
	var host_pos0: Vector3 = initial_positions[0] as Vector3
	# Record baseline chaos score right before Host awards E2E chaos (after sampling host_pos0).
	var chaos_before: int = int(_mp_state(game_root).get("chaos_score", 0))
	if not _write_handoff_marker("client_ready", "1"):
		return

	# Wait for Host movement > 1.0 m, synced gear, and shared chaos delta >= 250.
	deadline = _now_secs() + WAIT_TIMEOUT_SECS
	var host_move_dist: float = 0.0
	var gear_synced: bool = false
	var chaos_synced: int = chaos_before
	var chaos_delta: int = 0
	var latest_host_pos: Vector3 = host_pos0
	var gear_items: Array[int] = []
	while _now_secs() < deadline:
		st = _mp_state(game_root)
		var positions: Array = st.get("peer_positions", []) as Array
		if not positions.is_empty():
			latest_host_pos = positions[0] as Vector3
			host_move_dist = Vector2(latest_host_pos.x - host_pos0.x, latest_host_pos.z - host_pos0.z).length()
		gear_synced = _has_non_empty_gear(st)
		gear_items = _first_non_empty_gear_list(st)
		chaos_synced = int(st.get("chaos_score", 0))
		chaos_delta = chaos_synced - chaos_before
		if host_move_dist > MIN_HOST_MOVE_DIST_M and gear_synced and chaos_delta >= TEST_CHAOS_POINTS:
			break
		await _step_frames(POLL_STEP_FRAMES)

	if host_move_dist <= MIN_HOST_MOVE_DIST_M:
		_fail("Host remote position moved only %.3f m (expected > %.2f m)" % [host_move_dist, MIN_HOST_MOVE_DIST_M])
		return
	if not gear_synced:
		_fail("Host gear did not replicate to client: %s" % str(st.get("peer_gear", [])))
		return
	if chaos_delta < TEST_CHAOS_POINTS:
		_fail("Shared chaos delta %d (before=%d after=%d) < expected %d" % [chaos_delta, chaos_before, chaos_synced, TEST_CHAOS_POINTS])
		return
	var max_expected_chaos_delta: int = TEST_CHAOS_POINTS * 4
	if chaos_delta > max_expected_chaos_delta:
		_fail("Shared chaos delta runaway detected: %d > %d (before=%d after=%d)" % [chaos_delta, max_expected_chaos_delta, chaos_before, chaos_synced])
		return
	_pass("replication_verified", "host_move=%.2fm gear=%s chaos=%d (+%d)" % [
		host_move_dist, str(gear_items), chaos_synced, chaos_delta,
	])

	# Move Client forward briefly, then warp to Host and verify proximity.
	var c0: Vector3 = _ferret_pos(game_root)
	game_root.call("debug_set_ferret_input", 0.0, 1.0, true, false, false, false)
	await _step_frames(CLIENT_MOVE_FRAMES)
	game_root.call("debug_clear_input")
	await _step_frames(4)
	var c1: Vector3 = _ferret_pos(game_root)
	var client_move_dist: float = Vector2(c1.x - c0.x, c1.z - c0.z).length()
	if client_move_dist <= MIN_CLIENT_MOVE_DIST_M:
		_fail("Client ferret moved only %.3f m (expected > %.2f m)" % [client_move_dist, MIN_CLIENT_MOVE_DIST_M])
		return

	var warped: bool = bool(game_root.call("debug_mp_warp_to_peer", host_id))
	if not warped:
		_fail("debug_mp_warp_to_peer(%d) returned false" % host_id)
		return
	await _step_frames(6)
	var client_after_warp: Vector3 = _ferret_pos(game_root)
	var post_warp_st: Dictionary = _mp_state(game_root)
	var post_warp_chaos_delta: int = int(post_warp_st.get("chaos_score", 0)) - chaos_before
	if post_warp_chaos_delta > max_expected_chaos_delta:
		_fail("Post-warp chaos runaway detected: +%d > %d (possible remote combo feedback loop)" % [post_warp_chaos_delta, max_expected_chaos_delta])
		return
	var cur_positions: Array = post_warp_st.get("peer_positions", []) as Array
	if not cur_positions.is_empty():
		latest_host_pos = cur_positions[0] as Vector3
	var warp_dist: float = client_after_warp.distance_to(latest_host_pos)
	if warp_dist >= MAX_WARP_DIST_M:
		_fail("After warp, client-to-host distance %.2f m >= %.2f m" % [warp_dist, MAX_WARP_DIST_M])
		return
	_pass("client_move_and_warp", "client_move=%.2fm warp_dist=%.2fm" % [client_move_dist, warp_dist])

	# Clean disconnect.
	game_root.call("debug_mp_disconnect")
	await _step_frames(6)
	var final_st: Dictionary = _mp_state(game_root)
	if str(final_st.get("role", "")) != "offline" or int(final_st.get("remote_rig_count", -1)) != 0:
		_fail("Client failed to disconnect cleanly: %s" % str(final_st))
		return
	_pass("client_disconnect", "role=offline remote_rig_count=0")


func _run() -> void:
	if not _parse_user_args():
		quit(1)
		return
	var rd_present: bool = RenderingServer.get_rendering_device() != null
	print("INFO [%s]: RenderingDevice present=%s (headless skips Forward+ GPU)" % [_role, str(rd_present)])

	_backup_and_clear_files()
	root.size = Vector2i(VIEWPORT_WIDTH_PX, VIEWPORT_HEIGHT_PX)

	var game_root: Node3D = MAIN_SCENE.instantiate() as Node3D
	if game_root == null:
		_fail("Failed to instantiate res://scenes/main.tscn as Node3D")
		_restore_files()
		quit(1)
		return
	root.add_child(game_root)
	await _step_frames(SETTLE_PHYSICS_FRAMES)

	if _role == "host":
		await _run_host(game_root)
	else:
		await _run_client(game_root)

	await _finish(game_root)


func _finish(game_root: Node3D) -> void:
	game_root.call("debug_clear_input")
	game_root.call("debug_mp_disconnect")
	game_root.queue_free()
	for _i in range(EXIT_DRAIN_FRAMES):
		await process_frame

	_restore_files()

	var orphans: int = int(Performance.get_monitor(Performance.OBJECT_ORPHAN_NODE_COUNT))
	if orphans != 0:
		_fail("Orphan nodes detected after teardown: %d" % orphans)

	if _failures.is_empty():
		print("PASS [%s]: test_multiplayer_e2e passed %d/%d checks with 0 orphan nodes" % [
			_role, _checks_passed, _checks_passed,
		])
		quit(0)
	else:
		push_error("test_multiplayer_e2e [%s] failed with %d error(s) (%d checks passed)" % [
			_role, _failures.size(), _checks_passed,
		])
		quit(1)
