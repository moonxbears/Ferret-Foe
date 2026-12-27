## Headless verification suite for Milestone M7 Observation Dome Climax Heist (Beats 1-8)
## and Post-Game Celebration Sandbox:
## Pre-Climax Dome lockdown setup, Beat 1 SW intake vent & Beat 2 8 Polite Cleaning Bots,
## Beat 3 overhead vent-dump avalanche & panic, Beat 4 desk drawer slide & nose sticker flutter,
## Beat 5 ramp launch & Beat 6 bullet-time orbit scale clamp, Beat 7 24-shard console shatter +
## immediate time-scale restore + 2.4 s unlock wave auto-advancing to Beat 8, Beat 8 post-game
## dressing/celebration across all biomes + save persistence round-trip, and 0 orphan nodes.
extends SceneTree

const MAIN_SCENE := preload("res://scenes/main.tscn")

const STORY_SAVE_PATH: String = "user://story_save.cfg"
const SETTLE_PHYSICS_FRAMES: int = 8
const AUDIO_SETTLE_PHYSICS_FRAMES: int = 10
const ANIM_SETTLE_PHYSICS_FRAMES: int = 3
const STICKER_FLUTTER_FRAMES: int = 66
const WAVE_MID_PHYSICS_FRAMES: int = 60
const WAVE_FINISH_PHYSICS_FRAMES: int = 110
const EXIT_DRAIN_FRAMES: int = 4

const EXPECTED_PA_BEAT1_LINE_ID: int = 17
const EXPECTED_PA_BEAT5_LINE_ID: int = 18
const EXPECTED_PA_POSTGAME_LINE_19: int = 19
const EXPECTED_PA_POSTGAME_LINE_20: int = 20
const EXPECTED_DOME_BOT_COUNT: int = 8
const EXPECTED_PA_LOUDSPEAKER_COUNT: int = 23
const EXPECTED_SHARD_POOL_CAP: int = 24
const EXPECTED_PRECLIMAX_PHASE: String = "PreClimaxReveal"
const EXPECTED_BEAT1_PHASE: String = "ClimaxBeat1"
const EXPECTED_BEAT2_PHASE: String = "ClimaxBeat2"
const EXPECTED_BEAT3_PHASE: String = "ClimaxBeat3"
const EXPECTED_BEAT4_PHASE: String = "ClimaxBeat4"
const EXPECTED_BEAT5_PHASE: String = "ClimaxBeat5"
const EXPECTED_BEAT6_PHASE: String = "ClimaxBeat6"
const EXPECTED_BEAT7_PHASE: String = "ClimaxBeat7"
const EXPECTED_POSTGAME_PHASE: String = "PostGameSandbox"
const EXPECTED_CLIMAX_CAMERA_MODE: String = "climax_bullet_time_orbit"
const BULLET_TIME_SCALE: float = 0.18
const NORMAL_TIME_SCALE: float = 1.0
const DOME_FROST_LOCKED: float = 1.0
const DOME_FROST_CLEAR: float = 0.0
const CELEBRATION_ACTIVE: float = 1.0
const CELEBRATION_CLEAR: float = 0.0
const FLOAT_EPS: float = 0.01

var _failures: Array[String] = []
var _checks_passed: int = 0
var _started: bool = false
var _had_existing_save: bool = false
var _existing_save_bytes: PackedByteArray = PackedByteArray()


func _initialize() -> void:
	if _started:
		return
	_started = true
	call_deferred("_run_checks")


func _fail(msg: String) -> void:
	_failures.append(msg)
	push_error("FAIL: %s" % msg)


func _pass(label: String, detail: String) -> void:
	_checks_passed += 1
	print("OK [%s]: %s" % [label, detail])


func _step_physics(count: int) -> void:
	for _i in range(count):
		await physics_frame


func _backup_and_clear_save() -> void:
	if not FileAccess.file_exists(STORY_SAVE_PATH):
		_had_existing_save = false
		_existing_save_bytes = PackedByteArray()
		return
	var file: FileAccess = FileAccess.open(STORY_SAVE_PATH, FileAccess.READ)
	if file != null:
		_had_existing_save = true
		_existing_save_bytes = file.get_buffer(file.get_length())
		file.close()
	else:
		_fail("Failed to back up pre-existing %s (err=%d)" % [
			STORY_SAVE_PATH, FileAccess.get_open_error(),
		])
	var abs_path: String = ProjectSettings.globalize_path(STORY_SAVE_PATH)
	var err: Error = DirAccess.remove_absolute(abs_path)
	if err != OK:
		_fail("Failed to clear pre-existing %s before test (err=%d)" % [abs_path, err])


func _restore_save_backup() -> void:
	var abs_path: String = ProjectSettings.globalize_path(STORY_SAVE_PATH)
	if _had_existing_save:
		var file: FileAccess = FileAccess.open(STORY_SAVE_PATH, FileAccess.WRITE)
		if file != null:
			file.store_buffer(_existing_save_bytes)
			file.close()
		else:
			_fail("Failed to restore backed-up %s (err=%d)" % [
				STORY_SAVE_PATH, FileAccess.get_open_error(),
			])
		return
	if FileAccess.file_exists(STORY_SAVE_PATH):
		var err: Error = DirAccess.remove_absolute(abs_path)
		if err != OK:
			_fail("Failed to remove test %s on cleanup (err=%d)" % [abs_path, err])


func _get_dict(game_root: Node3D, method_name: String) -> Dictionary:
	var raw: Variant = game_root.call(method_name)
	if raw is Dictionary:
		return raw as Dictionary
	return {}


func _check_preclimax_setup(game_root: Node3D) -> void:
	var ok: bool = true
	var startup: Dictionary = _get_dict(game_root, "debug_story_actors_state")
	if int(startup.get("cleaning_bot_active", -1)) != 0:
		_fail("Expected cleaning_bot_active == 0 at Onboarding startup, got %d" % [
			int(startup.get("cleaning_bot_active", -1)),
		])
		ok = false

	if not bool(game_root.call("debug_set_story_stage", "preclimax")):
		_fail("debug_set_story_stage('preclimax') returned false")
		ok = false

	await _step_physics(SETTLE_PHYSICS_FRAMES)

	var st: Dictionary = _get_dict(game_root, "debug_climax_state")
	if st.is_empty():
		_fail("debug_climax_state() returned empty or non-Dictionary")
		return

	if str(st.get("phase", "")) != EXPECTED_PRECLIMAX_PHASE:
		_fail("Expected phase == '%s', got '%s'" % [EXPECTED_PRECLIMAX_PHASE, str(st.get("phase", ""))])
		ok = false
	if not bool(st.get("frosted_shutters", false)):
		_fail("Expected frosted_shutters == true in PreClimaxReveal")
		ok = false
	var frost: float = float(st.get("g_dome_frost", -1.0))
	if absf(frost - DOME_FROST_LOCKED) > FLOAT_EPS:
		_fail("Expected g_dome_frost == %.1f, got %.4f" % [DOME_FROST_LOCKED, frost])
		ok = false
	if int(st.get("dome_bots_active", -1)) != 0:
		_fail("Expected dome_bots_active == 0 in PreClimaxReveal, got %d" % [
			int(st.get("dome_bots_active", -1)),
		])
		ok = false
	if int(st.get("shard_pool_cap", -1)) != EXPECTED_SHARD_POOL_CAP:
		_fail("Expected shard_pool_cap == %d, got %d" % [
			EXPECTED_SHARD_POOL_CAP, int(st.get("shard_pool_cap", -1)),
		])
		ok = false
	if int(st.get("active_shard_count", -1)) != 0:
		_fail("Expected active_shard_count == 0 before shatter, got %d" % [
			int(st.get("active_shard_count", -1)),
		])
		ok = false
	if bool(st.get("console_shattered", true)):
		_fail("Expected console_shattered == false in PreClimaxReveal")
		ok = false
	if bool(st.get("postgame_dressing", true)):
		_fail("Expected postgame_dressing == false in PreClimaxReveal")
		ok = false
	if absf(float(st.get("unlock_wave_progress", -1.0))) > FLOAT_EPS:
		_fail("Expected unlock_wave_progress == 0.0 before shatter, got %.4f" % [
			float(st.get("unlock_wave_progress", -1.0)),
		])
		ok = false

	if ok:
		_pass(
			"preclimax_setup",
			"phase=%s shutters=true frost=%.1f bots=0 shards=0/%d" % [
				EXPECTED_PRECLIMAX_PHASE, frost, EXPECTED_SHARD_POOL_CAP,
			]
		)


func _check_beats_1_and_2_vent_and_bots(game_root: Node3D) -> void:
	var ok: bool = true
	var pa_before: Dictionary = _get_dict(game_root, "debug_pa_queue_state")
	var total_before: int = int(pa_before.get("total_queued", 0))

	if not bool(game_root.call("debug_emit_story_trigger", "T_CLIMAX_B1_VENT")):
		_fail("debug_emit_story_trigger('T_CLIMAX_B1_VENT') returned false")
		ok = false
	await _step_physics(AUDIO_SETTLE_PHYSICS_FRAMES)

	var st1: Dictionary = _get_dict(game_root, "debug_climax_state")
	if str(st1.get("phase", "")) != EXPECTED_BEAT1_PHASE:
		_fail("Expected phase == '%s', got '%s'" % [EXPECTED_BEAT1_PHASE, str(st1.get("phase", ""))])
		ok = false

	var pa: Dictionary = _get_dict(game_root, "debug_pa_queue_state")
	var audio: Dictionary = _get_dict(game_root, "debug_story_audio_state")
	var pa17_seen: bool = (
		int(pa.get("active_line_id", 0)) == EXPECTED_PA_BEAT1_LINE_ID
		or int(audio.get("pa_active_line_id", 0)) == EXPECTED_PA_BEAT1_LINE_ID
		or int(pa.get("total_queued", 0)) > total_before
	)
	if not pa17_seen:
		_fail("Expected PA #%d queued/active after T_CLIMAX_B1_VENT" % EXPECTED_PA_BEAT1_LINE_ID)
		ok = false

	if not bool(game_root.call("debug_emit_story_trigger", "T_CLIMAX_B2_RING")):
		_fail("debug_emit_story_trigger('T_CLIMAX_B2_RING') returned false")
		ok = false
	await _step_physics(ANIM_SETTLE_PHYSICS_FRAMES)

	var st2: Dictionary = _get_dict(game_root, "debug_climax_state")
	if str(st2.get("phase", "")) != EXPECTED_BEAT2_PHASE:
		_fail("Expected phase == '%s', got '%s'" % [EXPECTED_BEAT2_PHASE, str(st2.get("phase", ""))])
		ok = false
	var dome_bots: int = int(st2.get("dome_bots_active", -1))
	if dome_bots != EXPECTED_DOME_BOT_COUNT:
		_fail("Expected dome_bots_active == %d in Beat 2, got %d" % [
			EXPECTED_DOME_BOT_COUNT, dome_bots,
		])
		ok = false
	var actors: Dictionary = _get_dict(game_root, "debug_story_actors_state")
	if int(actors.get("cleaning_bot_active", -1)) != EXPECTED_DOME_BOT_COUNT:
		_fail("Expected cleaning_bot_active == %d in Beat 2, got %d" % [
			EXPECTED_DOME_BOT_COUNT, int(actors.get("cleaning_bot_active", -1)),
		])
		ok = false

	if ok:
		_pass(
			"beats_1_and_2_vent_and_bots",
			"beat1=ok pa=%d beat2=ok dome_bots=%d" % [int(pa.get("active_line_id", 0)), dome_bots]
		)


func _check_beat_3_great_vent_dump(game_root: Node3D) -> void:
	var ok: bool = true
	if not bool(game_root.call("debug_emit_story_trigger", "T_CLIMAX_B3_VENT_DUMP")):
		_fail("debug_emit_story_trigger('T_CLIMAX_B3_VENT_DUMP') returned false")
		ok = false
	await _step_physics(ANIM_SETTLE_PHYSICS_FRAMES)

	var st: Dictionary = _get_dict(game_root, "debug_climax_state")
	if str(st.get("phase", "")) != EXPECTED_BEAT3_PHASE:
		_fail("Expected phase == '%s', got '%s'" % [EXPECTED_BEAT3_PHASE, str(st.get("phase", ""))])
		ok = false
	if not bool(st.get("vent_dumped", false)):
		_fail("Expected vent_dumped == true after T_CLIMAX_B3_VENT_DUMP")
		ok = false
	if int(st.get("dome_bots_active", -1)) != EXPECTED_DOME_BOT_COUNT:
		_fail("Expected dome_bots_active == %d during Beat 3 panic, got %d" % [
			EXPECTED_DOME_BOT_COUNT, int(st.get("dome_bots_active", -1)),
		])
		ok = false

	if ok:
		_pass("beat_3_great_vent_dump", "phase=%s vent_dumped=true bots=%d" % [
			EXPECTED_BEAT3_PHASE, int(st.get("dome_bots_active", 0)),
		])


func _check_beat_4_desk_drawer_and_nose_sticker(game_root: Node3D) -> void:
	var ok: bool = true
	if not bool(game_root.call("debug_emit_story_trigger", "T_CLIMAX_B4_DRAWER")):
		_fail("debug_emit_story_trigger('T_CLIMAX_B4_DRAWER') returned false")
		ok = false
	await _step_physics(STICKER_FLUTTER_FRAMES)

	var st: Dictionary = _get_dict(game_root, "debug_climax_state")
	if str(st.get("phase", "")) != EXPECTED_BEAT4_PHASE:
		_fail("Expected phase == '%s', got '%s'" % [EXPECTED_BEAT4_PHASE, str(st.get("phase", ""))])
		ok = false
	if not bool(st.get("drawer_open", false)):
		_fail("Expected drawer_open == true after T_CLIMAX_B4_DRAWER")
		ok = false
	if not bool(st.get("sticker_attached", false)):
		_fail("Expected sticker_attached == true after 0.85 s flutter")
		ok = false

	if ok:
		_pass(
			"beat_4_desk_drawer_and_nose_sticker",
			"phase=%s drawer_open=true sticker_attached=true" % EXPECTED_BEAT4_PHASE
		)


func _check_beat_5_and_6_launch_bullet_time_clamp(game_root: Node3D) -> void:
	var ok: bool = true
	var pa_before: Dictionary = _get_dict(game_root, "debug_pa_queue_state")
	var total_before: int = int(pa_before.get("total_queued", 0))

	if not bool(game_root.call("debug_emit_story_trigger", "T_CLIMAX_B5_LAUNCH")):
		_fail("debug_emit_story_trigger('T_CLIMAX_B5_LAUNCH') returned false")
		ok = false
	await _step_physics(ANIM_SETTLE_PHYSICS_FRAMES)

	var st5: Dictionary = _get_dict(game_root, "debug_climax_state")
	if str(st5.get("phase", "")) != EXPECTED_BEAT5_PHASE:
		_fail("Expected phase == '%s', got '%s'" % [EXPECTED_BEAT5_PHASE, str(st5.get("phase", ""))])
		ok = false
	var pa: Dictionary = _get_dict(game_root, "debug_pa_queue_state")
	var audio: Dictionary = _get_dict(game_root, "debug_story_audio_state")
	var pa18_seen: bool = (
		int(pa.get("active_line_id", 0)) == EXPECTED_PA_BEAT5_LINE_ID
		or int(audio.get("pa_active_line_id", 0)) == EXPECTED_PA_BEAT5_LINE_ID
		or int(pa.get("total_queued", 0)) > total_before
	)
	if not pa18_seen:
		_fail("Expected PA #%d queued/active after T_CLIMAX_B5_LAUNCH" % EXPECTED_PA_BEAT5_LINE_ID)
		ok = false

	if not bool(game_root.call("debug_emit_story_trigger", "T_CLIMAX_B6_HANG")):
		_fail("debug_emit_story_trigger('T_CLIMAX_B6_HANG') returned false")
		ok = false
	await _step_physics(ANIM_SETTLE_PHYSICS_FRAMES)

	var st6: Dictionary = _get_dict(game_root, "debug_climax_state")
	var cam: Dictionary = _get_dict(game_root, "debug_cinematography_state")
	if str(st6.get("phase", "")) != EXPECTED_BEAT6_PHASE:
		_fail("Expected phase == '%s', got '%s'" % [EXPECTED_BEAT6_PHASE, str(st6.get("phase", ""))])
		ok = false
	if str(cam.get("mode", "")) != EXPECTED_CLIMAX_CAMERA_MODE:
		_fail("Expected camera mode == '%s', got '%s'" % [
			EXPECTED_CLIMAX_CAMERA_MODE, str(cam.get("mode", "")),
		])
		ok = false
	var story_ts: float = float(st6.get("story_time_scale", -1.0))
	var combined_ts: float = float(st6.get("combined_world_time_scale", -1.0))
	if absf(story_ts - BULLET_TIME_SCALE) > FLOAT_EPS:
		_fail("Expected story_time_scale ~= %.2f in Beat 6, got %.4f" % [BULLET_TIME_SCALE, story_ts])
		ok = false
	if combined_ts < 0.05 or combined_ts > BULLET_TIME_SCALE + FLOAT_EPS:
		_fail("Expected combined_world_time_scale clamped in [0.05, %.2f], got %.4f" % [
			BULLET_TIME_SCALE, combined_ts,
		])
		ok = false

	if ok:
		_pass(
			"beat_5_and_6_launch_bullet_time_clamp",
			"beat5=ok beat6=ok cam=%s story_ts=%.2f combined_ts=%.2f" % [
				str(cam.get("mode", "")), story_ts, combined_ts,
			]
		)


func _check_beat_7_console_shatter_and_2_4s_wave(game_root: Node3D) -> int:
	var ok: bool = true
	var pa_before_b8: Dictionary = _get_dict(game_root, "debug_pa_queue_state")
	var total_before_b8: int = int(pa_before_b8.get("total_queued", 0))

	if not bool(game_root.call("debug_emit_story_trigger", "T_CLIMAX_B7_SHATTER")):
		_fail("debug_emit_story_trigger('T_CLIMAX_B7_SHATTER') returned false")
		ok = false
	await _step_physics(ANIM_SETTLE_PHYSICS_FRAMES)

	var st: Dictionary = _get_dict(game_root, "debug_climax_state")
	if str(st.get("phase", "")) != EXPECTED_BEAT7_PHASE:
		_fail("Expected phase == '%s', got '%s'" % [EXPECTED_BEAT7_PHASE, str(st.get("phase", ""))])
		ok = false
	if not bool(st.get("console_shattered", false)):
		_fail("Expected console_shattered == true after T_CLIMAX_B7_SHATTER")
		ok = false
	if int(st.get("shard_pool_cap", -1)) != EXPECTED_SHARD_POOL_CAP:
		_fail("Expected shard_pool_cap == %d, got %d" % [
			EXPECTED_SHARD_POOL_CAP, int(st.get("shard_pool_cap", -1)),
		])
		ok = false
	var active_shards: int = int(st.get("active_shard_count", -1))
	if active_shards != EXPECTED_SHARD_POOL_CAP:
		_fail("Expected active_shard_count == %d right after shatter, got %d" % [
			EXPECTED_SHARD_POOL_CAP, active_shards,
		])
		ok = false
	var story_ts: float = float(st.get("story_time_scale", -1.0))
	var combined_ts: float = float(st.get("combined_world_time_scale", -1.0))
	if absf(story_ts - NORMAL_TIME_SCALE) > FLOAT_EPS:
		_fail("Expected story_time_scale immediately restored to %.1f on shatter, got %.4f" % [
			NORMAL_TIME_SCALE, story_ts,
		])
		ok = false
	if absf(combined_ts - NORMAL_TIME_SCALE) > FLOAT_EPS:
		_fail("Expected combined_world_time_scale immediately restored to %.1f on shatter, got %.4f" % [
			NORMAL_TIME_SCALE, combined_ts,
		])
		ok = false
	if bool(st.get("frosted_shutters", true)):
		_fail("Expected frosted_shutters == false after shatter")
		ok = false
	if absf(float(st.get("g_dome_frost", -1.0)) - DOME_FROST_CLEAR) > FLOAT_EPS:
		_fail("Expected g_dome_frost == %.1f after shatter, got %.4f" % [
			DOME_FROST_CLEAR, float(st.get("g_dome_frost", -1.0)),
		])
		ok = false

	await _step_physics(WAVE_MID_PHYSICS_FRAMES)
	var mid: Dictionary = _get_dict(game_root, "debug_climax_state")
	var mid_progress: float = float(mid.get("unlock_wave_progress", -1.0))
	if mid_progress <= 0.1 or mid_progress >= 1.0:
		_fail("Expected mid-wave unlock_wave_progress in (0.1, 1.0), got %.4f" % mid_progress)
		ok = false
	if str(mid.get("phase", "")) != EXPECTED_BEAT7_PHASE:
		_fail("Expected phase still '%s' mid-wave, got '%s'" % [
			EXPECTED_BEAT7_PHASE, str(mid.get("phase", "")),
		])
		ok = false

	await _step_physics(WAVE_FINISH_PHYSICS_FRAMES)
	var done: Dictionary = _get_dict(game_root, "debug_climax_state")
	if str(done.get("phase", "")) != EXPECTED_POSTGAME_PHASE:
		_fail("Expected phase auto-advanced to '%s' after 2.4 s wave, got '%s'" % [
			EXPECTED_POSTGAME_PHASE, str(done.get("phase", "")),
		])
		ok = false
	if absf(float(done.get("unlock_wave_progress", -1.0)) - 1.0) > FLOAT_EPS:
		_fail("Expected unlock_wave_progress == 1.0 after 2.4 s wave, got %.4f" % [
			float(done.get("unlock_wave_progress", -1.0)),
		])
		ok = false

	if ok:
		_pass(
			"beat_7_console_shatter_and_2_4s_wave",
			"shattered=true shards=%d/%d ts=%.1f mid_wave=%.2f postgame=ok" % [
				active_shards, EXPECTED_SHARD_POOL_CAP, story_ts, mid_progress,
			]
		)
	return total_before_b8


func _check_beat_8_postgame_sandbox_and_persistence(game_root: Node3D, total_before_b8: int) -> void:
	var ok: bool = true
	var st: Dictionary = _get_dict(game_root, "debug_climax_state")
	if str(st.get("phase", "")) != EXPECTED_POSTGAME_PHASE:
		_fail("Expected phase == '%s', got '%s'" % [EXPECTED_POSTGAME_PHASE, str(st.get("phase", ""))])
		ok = false
	if not bool(st.get("postgame_dressing", false)):
		_fail("Expected postgame_dressing == true in PostGameSandbox")
		ok = false
	if not bool(st.get("all_biomes_celebration", false)):
		_fail("Expected all_biomes_celebration == true in PostGameSandbox")
		ok = false
	if absf(float(st.get("g_story_celebration", -1.0)) - CELEBRATION_ACTIVE) > FLOAT_EPS:
		_fail("Expected g_story_celebration == %.1f, got %.4f" % [
			CELEBRATION_ACTIVE, float(st.get("g_story_celebration", -1.0)),
		])
		ok = false
	if absf(float(st.get("g_dome_frost", -1.0)) - DOME_FROST_CLEAR) > FLOAT_EPS:
		_fail("Expected g_dome_frost == %.1f in PostGameSandbox, got %.4f" % [
			DOME_FROST_CLEAR, float(st.get("g_dome_frost", -1.0)),
		])
		ok = false
	if bool(st.get("frosted_shutters", true)):
		_fail("Expected frosted_shutters == false in PostGameSandbox")
		ok = false

	var overlay: Dictionary = _get_dict(game_root, "debug_story_overlay_state")
	if int(overlay.get("order_active_count", -1)) != 0:
		_fail("Expected overlay order_active_count == 0 in PostGameSandbox, got %d" % [
			int(overlay.get("order_active_count", -1)),
		])
		ok = false
	if int(overlay.get("pa_loudspeakers", -1)) != EXPECTED_PA_LOUDSPEAKER_COUNT:
		_fail("Expected overlay pa_loudspeakers == %d, got %d" % [
			EXPECTED_PA_LOUDSPEAKER_COUNT, int(overlay.get("pa_loudspeakers", -1)),
		])
		ok = false

	var pa: Dictionary = _get_dict(game_root, "debug_pa_queue_state")
	var audio: Dictionary = _get_dict(game_root, "debug_story_audio_state")
	var pa_postgame_id: int = int(pa.get("active_line_id", 0))
	var audio_postgame_id: int = int(audio.get("pa_active_line_id", 0))
	var queued_count: int = int(pa.get("queued_count", 0))
	var total_after_b8: int = int(pa.get("total_queued", 0))
	# Lines #17/#18 carry PaPriority::Climax (> PreClimaxOrPostGame for #19/#20), so fast runs
	# may still be finishing #17/#18 while #19 & #20 are cleanly queued behind them.
	var postgame_pa_ok: bool = (
		pa_postgame_id == EXPECTED_PA_POSTGAME_LINE_19
		or pa_postgame_id == EXPECTED_PA_POSTGAME_LINE_20
		or audio_postgame_id == EXPECTED_PA_POSTGAME_LINE_19
		or audio_postgame_id == EXPECTED_PA_POSTGAME_LINE_20
		or (queued_count >= 1 and total_after_b8 >= total_before_b8 + 2)
	)
	if not postgame_pa_ok:
		_fail("Expected PA #%d/#%d active or queued in PostGameSandbox (queue=%d audio=%d queued=%d total=%d->%d)" % [
			EXPECTED_PA_POSTGAME_LINE_19, EXPECTED_PA_POSTGAME_LINE_20,
			pa_postgame_id, audio_postgame_id, queued_count, total_before_b8, total_after_b8,
		])
		ok = false

	if not bool(game_root.call("debug_flush_story_save")):
		_fail("debug_flush_story_save() returned false before PostGameSandbox reload check")
		ok = false
	var reload_res: Dictionary = _get_dict(game_root, "debug_reload_story_save")
	if not bool(reload_res.get("loaded", false)):
		_fail("Expected reload loaded == true for PostGameSandbox persistence, got %s" % str(reload_res))
		ok = false
	var warnings_raw: Variant = reload_res.get("warnings", [])
	if not (warnings_raw is Array) or not (warnings_raw as Array).is_empty():
		_fail("Expected empty reload warnings, got %s" % str(warnings_raw))
		ok = false
	var reloaded: Dictionary = _get_dict(game_root, "debug_climax_state")
	if str(reloaded.get("phase", "")) != EXPECTED_POSTGAME_PHASE:
		_fail("Expected reloaded phase == '%s', got '%s'" % [
			EXPECTED_POSTGAME_PHASE, str(reloaded.get("phase", "")),
		])
		ok = false
	if not bool(reloaded.get("console_shattered", false)):
		_fail("Expected reloaded console_shattered == true")
		ok = false
	if not bool(reloaded.get("postgame_dressing", false)):
		_fail("Expected reloaded postgame_dressing == true")
		ok = false
	if not bool(reloaded.get("all_biomes_celebration", false)):
		_fail("Expected reloaded all_biomes_celebration == true")
		ok = false

	if not bool(game_root.call("debug_reset_story_save")):
		_fail("debug_reset_story_save() returned false on cleanup")
		ok = false

	if ok:
		_pass(
			"beat_8_postgame_sandbox_and_persistence",
			"phase=%s dressing=true celebration=%.1f pa=%d reload=ok reset=ok" % [
				EXPECTED_POSTGAME_PHASE, CELEBRATION_ACTIVE, pa_postgame_id,
			]
		)


func _run_checks() -> void:
	_backup_and_clear_save()

	var game_root: Node3D = MAIN_SCENE.instantiate() as Node3D
	if game_root == null:
		_fail("Failed to instantiate res://scenes/main.tscn as Node3D")
		_restore_save_backup()
		quit(1)
		return
	root.add_child(game_root)

	await _step_physics(SETTLE_PHYSICS_FRAMES)

	await _check_preclimax_setup(game_root)
	await _check_beats_1_and_2_vent_and_bots(game_root)
	await _check_beat_3_great_vent_dump(game_root)
	await _check_beat_4_desk_drawer_and_nose_sticker(game_root)
	await _check_beat_5_and_6_launch_bullet_time_clamp(game_root)
	var total_before_b8: int = await _check_beat_7_console_shatter_and_2_4s_wave(game_root)
	_check_beat_8_postgame_sandbox_and_persistence(game_root, total_before_b8)

	_finish(game_root)


func _finish(game_root: Node3D) -> void:
	game_root.queue_free()
	for _i in range(EXIT_DRAIN_FRAMES):
		await process_frame

	_restore_save_backup()

	var orphans: int = int(Performance.get_monitor(Performance.OBJECT_ORPHAN_NODE_COUNT))
	if orphans != 0:
		_fail("Orphan nodes detected after teardown: %d" % orphans)

	if _failures.is_empty():
		print("PASS: test_story_climax_dome passed %d/%d checks with 0 orphan nodes" % [
			_checks_passed, _checks_passed,
		])
		quit(0)
	else:
		push_error("test_story_climax_dome failed with %d error(s) (%d checks passed)" % [
			_failures.size(), _checks_passed,
		])
		quit(1)
