## Headless verification suite for the 150-item Wearables Library (Pack 1 + Pack 2 + Pack 3 +
## Pack 4, 30 wearables per slot), Live Ability Preview Studio, 5-slot exclusivity & 192-bit
## 3-word `GearMask` loadout masks, passive stat multipliers, deep verification of Bullet Time,
## Time Freeze + Deferred Physics, Sticky Splatien Octopuses, Pack 2 world gizmos (Ferretzilla,
## Mime Wall, Vending Drop, Tectonic Pillar, Soap Bubbles, Snap-Bricks, Dual Wormhole Portals,
## Mjolnir Throw & Recall), Pack 3 world gizmos (Nano-Noodle Shrink, Shadow-Dook Clones, Rooster
## Stampede, Tinfoil UFO, Spaghetti Meatballs, Jump-Pad Dispenser, Tube-Man Pack, Hard-Light Paws,
## Wet-Cement Boots, Boomerang Disc, Custard Pie Platter), and Pack 4 world gizmos (Pinball
## Bumpers, Kinetic Dominoes, Orbital Ion Strike, Motorized Conveyor, Dual-Post Zipline, Paintball
## Sentry, Stunt Ramp, 360° Coaster Loop, Wrecking-Ball Pendulum, Alpine Cheese Wheel, Spring
## Boxing-Glove Trap, Chaos Snowglobe), plus live 3D execution of all 150 `[V]` abilities with
## clean teardown and zero orphan nodes.
extends SceneTree

const MAIN_SCENE := preload("res://scenes/main.tscn")

const EXPECTED_WEARABLE_COUNT: int = 150
const EXPECTED_STARTER_COUNT: int = 3
const EXPECTED_MAX_SLOTS: int = 5
const PREVIEW_STEP_DT_SECS: float = 0.45
const PREVIEW_STEP_COUNT: int = 8
const SETTLE_PHYSICS_FRAMES: int = 16
const TELEPORT_SETTLE_FRAMES: int = 8
const ABILITY_STEP_FRAMES: int = 12
const MOVE_SAMPLE_FRAMES: int = 18
const SPLATIEN_INTER_SHOT_FRAMES: int = 27
const SPLATIEN_STICK_SETTLE_FRAMES: int = 24
const SPLATIEN_POST_DETONATE_FRAMES: int = 48
const FERRETZILLA_GROWTH_FRAMES: int = 42
const NANO_NOODLE_SHRINK_FRAMES: int = 30
const HARD_LIGHT_MOVE_FRAMES: int = 26
const ZIPLINE_MOVE_FRAMES: int = 24
const WORMHOLE_INTER_SHOT_FRAMES: int = 80
const MJOLNIR_FLIGHT_FRAMES: int = 18
const MJOLNIR_RECALL_SETTLE_FRAMES: int = 96
const EXIT_DRAIN_FRAMES: int = 4
const MAX_SAFE_FERRET_SPEED_MPS: float = 55.0
const EXPECTED_BULLET_TIME_SCALE: float = 0.22
const MIN_FROZEN_FERRET_MOVE_M: float = 2.0
const U32_MAX_MASK: int = 4294967295
const MASK_MID_BIT_SHIFT: int = 64
const MASK_HI_BIT_SHIFT: int = 128

const IDX_RED_SOLO_CUP: int = 0
const IDX_YELLOW_ROLLER_SKATES: int = 1
const IDX_GOLDEN_LADLE: int = 2
const IDX_SPACE_HELMET: int = 4
const IDX_CROWN_OF_CHAOS: int = 8
const IDX_LASER_VISOR: int = 9
const IDX_GLIDER_WINGS: int = 14
const IDX_SPRING_BOOTS: int = 15
const IDX_CHRONO_GOGGLES: int = 20
const IDX_CHRONO_STOPWATCH: int = 21
const IDX_SPLATIEN_BLASTER: int = 22
const IDX_FIREWORKS_PACK: int = 23
const IDX_DISCO_AFRO: int = 24
const IDX_BANANA_PEEL_BELT: int = 25
const IDX_BOWLING_HELMET: int = 26
const IDX_GRAVITY_BOOTS: int = 27
const IDX_SHRINK_RAY_GOGGLES: int = 28
const IDX_TORNADO_TAIL: int = 29
const IDX_FERRETZILLA_HOOD: int = 30
const IDX_MIME_BERET: int = 31
const IDX_PSI_CRANE_VISOR: int = 32
const IDX_MASS_SCRAMBLER_MONOCLE: int = 34
const IDX_BUBBLE_WAND_RING: int = 35
const IDX_HOLO_HAMSTER_PACK: int = 37
const IDX_VENDING_MACHINE_PACK: int = 39
const IDX_MACH_SNEAKERS: int = 40
const IDX_TECTONIC_GREAVES: int = 41
const IDX_SNAP_BRICK_SLIPPERS: int = 43
const IDX_WORMHOLE_WAND: int = 46
const IDX_MJOLNIR_HAMMER: int = 47
const IDX_CHECKOUT_SCANNER: int = 49
const IDX_NANO_NOODLE_HELMET: int = 50
const IDX_SHADOW_DOOK_HEADBAND: int = 51
const IDX_ROOSTER_CROWN: int = 53
const IDX_TINFOIL_HAT: int = 58
const IDX_SPAGHETTI_MUSTACHE: int = 65
const IDX_ELASTIC_NOODLE_RIG: int = 71
const IDX_JUMP_PAD_DISPENSER: int = 72
const IDX_POCKET_VOID_PACK: int = 73
const IDX_TUBE_MAN_PACK: int = 75
const IDX_HARD_LIGHT_PAWS: int = 83
const IDX_WET_CEMENT_BOOTS: int = 88
const IDX_BOOMERANG_DISC: int = 90
const IDX_CUSTARD_PIE_PLATTER: int = 93
const IDX_ENDLESS_RECEIPT: int = 99
const IDX_PINBALL_BUMPER_CROWN: int = 100
const IDX_DOMINO_TOP_HAT: int = 102
const IDX_JUGGLER_JESTER_CAP: int = 103
const IDX_ORBITAL_DISH_BEANIE: int = 106
const IDX_CONVEYOR_BELT_PACK: int = 121
const IDX_ZIPLINE_SPOOL_PACK: int = 124
const IDX_PAINTBALL_SENTRY_PACK: int = 125
const IDX_STUNT_RAMP_PACK: int = 126
const IDX_HOT_POTATO_BOMB_PACK: int = 128
const IDX_VELCRO_STACK_SOCKS: int = 133
const IDX_COASTER_LOOP_SKATES: int = 136
const IDX_ANGLER_FISHING_ROD: int = 140
const IDX_WRECKING_BALL_CRANE: int = 141
const IDX_ALPINE_CHEESE_WHEEL: int = 143
const IDX_BOXING_GLOVE_TRAP: int = 144
const IDX_CHAOS_SNOWGLOBE: int = 149

var _failures: Array[String] = []
var _checks_passed: int = 0
var _started: bool = false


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


func _is_finite_vec3(v: Vector3) -> bool:
	return is_finite(v.x) and is_finite(v.y) and is_finite(v.z)


func _step_frames(count: int) -> void:
	for _i in range(count):
		await physics_frame


func _get_loadout_state(game_root: Node3D) -> Dictionary:
	var raw: Variant = game_root.call("debug_gear_loadout_state")
	if raw is Dictionary:
		return raw as Dictionary
	return {}


func _get_ferret_state(game_root: Node3D) -> Dictionary:
	var raw: Variant = game_root.call("debug_ferret_state")
	if raw is Dictionary:
		return raw as Dictionary
	return {}


func _get_time_control_state(game_root: Node3D) -> Dictionary:
	var raw: Variant = game_root.call("debug_time_control_state")
	if raw is Dictionary:
		return raw as Dictionary
	return {}


func _get_pack2_gizmo_state(game_root: Node3D) -> Dictionary:
	var raw: Variant = game_root.call("debug_pack2_gizmo_state")
	if raw is Dictionary:
		return raw as Dictionary
	return {}


func _get_pack3_gizmo_state(game_root: Node3D) -> Dictionary:
	var raw: Variant = game_root.call("debug_pack3_gizmo_state")
	if raw is Dictionary:
		return raw as Dictionary
	return {}


func _get_pack4_gizmo_state(game_root: Node3D) -> Dictionary:
	var raw: Variant = game_root.call("debug_pack4_gizmo_state")
	if raw is Dictionary:
		return raw as Dictionary
	return {}


func _measure_ferret_move_distance_m(game_root: Node3D, frames: int) -> float:
	var fs0: Dictionary = _get_ferret_state(game_root)
	var p0: Vector3 = fs0["pos"] as Vector3
	game_root.call("debug_set_ferret_input", 0.0, -1.0, false, false, false, false)
	await _step_frames(frames)
	game_root.call("debug_clear_input")
	var fs1: Dictionary = _get_ferret_state(game_root)
	var p1: Vector3 = fs1["pos"] as Vector3
	if not _is_finite_vec3(p0) or not _is_finite_vec3(p1):
		return -1.0
	return Vector2(p1.x - p0.x, p1.z - p0.z).length()


func _check_wardrobe_open_and_starter_loadout(game_root: Node3D) -> void:
	game_root.call("debug_set_wardrobe_visible", true)
	await _step_frames(2)

	var st: Dictionary = _get_loadout_state(game_root)
	var ok: bool = true

	if not bool(st.get("wardrobe_visible", false)):
		_fail("debug_set_wardrobe_visible(true) did not open Wardrobe")
		ok = false

	var total_count: int = int(st.get("total_count", -1))
	if total_count != EXPECTED_WEARABLE_COUNT:
		_fail("Expected debug_gear_loadout_state().total_count == %d, got %d" % [
			EXPECTED_WEARABLE_COUNT, total_count,
		])
		ok = false

	var equipped_count: int = int(st.get("equipped_count", -1))
	if equipped_count != EXPECTED_STARTER_COUNT:
		_fail("Expected starter kit equipped_count == %d, got %d" % [
			EXPECTED_STARTER_COUNT, equipped_count,
		])
		ok = false

	var active_idx: int = int(st.get("active_ability_index", -1))
	var active_name: String = String(st.get("active_ability_name", ""))
	if active_idx != IDX_RED_SOLO_CUP or active_name.is_empty():
		_fail("Expected starter active ability index=%d (non-empty name), got idx=%d name='%s'" % [
			IDX_RED_SOLO_CUP, active_idx, active_name,
		])
		ok = false

	if ok:
		_pass(
			"wardrobe_starter_loadout",
			"total=%d equipped=%d/%d active=%d (%s) visible=true" % [
				total_count, equipped_count, EXPECTED_MAX_SLOTS, active_idx, active_name,
			]
		)


func _check_all_150_live_previews(game_root: Node3D) -> void:
	var ok: bool = true
	var min_distinct_phases: int = 99
	var checked_items: int = 0

	for i in range(EXPECTED_WEARABLE_COUNT):
		var sel_raw: Variant = game_root.call("debug_wardrobe_select_index", i)
		if not (sel_raw is Dictionary):
			_fail("Wearable %d: debug_wardrobe_select_index did not return Dictionary" % i)
			ok = false
			continue
		var sel: Dictionary = sel_raw as Dictionary
		if not bool(sel.get("ok", false)):
			_fail("Wearable %d: debug_wardrobe_select_index returned ok=false" % i)
			ok = false
			continue

		var item_name: String = String(sel.get("name", ""))
		var slot_name: String = String(sel.get("slot", ""))
		var ability_name: String = String(sel.get("ability_name", ""))
		var init_phase: String = String(sel.get("phase_label", ""))
		var prev_time_secs: float = float(sel.get("preview_time_secs", -1.0))

		if item_name.is_empty() or slot_name.is_empty() or ability_name.is_empty() or init_phase.is_empty():
			_fail("Wearable %d has empty metadata: name='%s' slot='%s' ability='%s' phase='%s'" % [
				i, item_name, slot_name, ability_name, init_phase,
			])
			ok = false
			continue

		var seen_phases: Array[String] = [init_phase]
		var time_advanced_count: int = 0
		var finite_ok: bool = is_finite(prev_time_secs)

		for step_idx in range(PREVIEW_STEP_COUNT):
			var step_raw: Variant = game_root.call("debug_wardrobe_step_preview", PREVIEW_STEP_DT_SECS)
			if not (step_raw is Dictionary):
				_fail("Wearable %d (%s) step %d: non-Dictionary response" % [i, item_name, step_idx])
				ok = false
				break
			var step_dict: Dictionary = step_raw as Dictionary
			var t_now: float = float(step_dict.get("preview_time_secs", -1.0))
			var phase_now: String = String(step_dict.get("phase_label", ""))
			if not is_finite(t_now) or t_now < 0.0:
				finite_ok = false
				_fail("Wearable %d (%s) step %d: invalid preview_time_secs=%s" % [i, item_name, step_idx, str(t_now)])
				ok = false
				break
			if absf(t_now - prev_time_secs) > 0.01:
				time_advanced_count += 1
			prev_time_secs = t_now
			if phase_now.is_empty():
				_fail("Wearable %d (%s) step %d: empty phase_label" % [i, item_name, step_idx])
				ok = false
				break
			if not seen_phases.has(phase_now):
				seen_phases.append(phase_now)

		if finite_ok:
			if time_advanced_count < PREVIEW_STEP_COUNT - 1:
				_fail("Wearable %d (%s): preview time failed to advance across steps (%d/%d)" % [
					i, item_name, time_advanced_count, PREVIEW_STEP_COUNT,
				])
				ok = false
			if seen_phases.size() < 3:
				_fail("Wearable %d (%s): expected 3 distinct preview phases over 3.6s, observed %d: %s" % [
					i, item_name, seen_phases.size(), str(seen_phases),
				])
				ok = false
			min_distinct_phases = mini(min_distinct_phases, seen_phases.size())
			checked_items += 1

	if ok:
		_pass(
			"wardrobe_150_previews",
			"all %d/%d wearables verified with non-empty metadata, advancing clocks, and min %d distinct phases" % [
				checked_items, EXPECTED_WEARABLE_COUNT, min_distinct_phases,
			]
		)


func _check_slot_exclusivity_and_stat_multipliers(game_root: Node3D) -> void:
	var ok: bool = true

	# Starter kit: RedSoloCup (Head=0), YellowRollerSkates (Paws=1), GoldenLadle (Hand=2).
	var st0: Dictionary = _get_loadout_state(game_root)
	var base_speed: float = float(st0.get("speed_mult", 0.0))
	if absf(base_speed - 1.65) > 0.02:
		_fail("Expected starter speed_mult ~1.65 (Roller Skates), got %.3f" % base_speed)
		ok = false

	# Equip SpaceHelmet (Head=4) -> swaps RedSoloCup (0), keeping equipped_count == 3.
	game_root.call("debug_equip_gear_index", IDX_SPACE_HELMET, true)
	var st_space: Dictionary = _get_loadout_state(game_root)
	var mask_space: int = int(st_space.get("equipped_mask", 0))
	if int(st_space.get("equipped_count", -1)) != 3:
		_fail("Head slot swap failed: expected equipped_count == 3, got %d" % int(st_space.get("equipped_count", -1)))
		ok = false
	if (mask_space & (1 << IDX_RED_SOLO_CUP)) != 0 or (mask_space & (1 << IDX_SPACE_HELMET)) == 0:
		_fail("Head slot swap mask invalid after SpaceHelmet: mask=0x%x" % mask_space)
		ok = false
	var space_grav: float = float(st_space.get("gravity_mult", 1.0))
	if space_grav > 0.55:
		_fail("Expected SpaceHelmet gravity_mult ~0.46, got %.3f" % space_grav)
		ok = false

	# Swap Head again to CrownOfChaos (8) -> gravity returns to 1.0, chaos_score_mult climbs to 1.45.
	game_root.call("debug_equip_gear_index", IDX_CROWN_OF_CHAOS, true)
	var st_crown: Dictionary = _get_loadout_state(game_root)
	if int(st_crown.get("equipped_count", -1)) != 3:
		_fail("Second Head slot swap failed: equipped_count=%d" % int(st_crown.get("equipped_count", -1)))
		ok = false
	if absf(float(st_crown.get("gravity_mult", 0.0)) - 1.0) > 0.02:
		_fail("Gravity multiplier did not reset after swapping off SpaceHelmet: %.3f" % float(st_crown.get("gravity_mult", 0.0)))
		ok = false
	var crown_chaos: float = float(st_crown.get("chaos_score_mult", 1.0))
	if crown_chaos < 1.40:
		_fail("Expected CrownOfChaos chaos_score_mult >= 1.45, got %.3f" % crown_chaos)
		ok = false

	# Fill remaining 2 slots (Face=LaserVisor 9, Back=GliderWings 14) -> 5/5 slots equipped.
	game_root.call("debug_equip_gear_index", IDX_LASER_VISOR, true)
	game_root.call("debug_equip_gear_index", IDX_GLIDER_WINGS, true)
	var st_full: Dictionary = _get_loadout_state(game_root)
	if int(st_full.get("equipped_count", -1)) != EXPECTED_MAX_SLOTS:
		_fail("Expected 5 simultaneous equipped slots, got %d" % int(st_full.get("equipped_count", -1)))
		ok = false
	if not bool(st_full.get("has_glider", false)):
		_fail("Expected has_glider == true with GliderWings equipped")
		ok = false
	var full_grav: float = float(st_full.get("gravity_mult", 1.0))
	if full_grav > 0.80:
		_fail("Expected GliderWings gravity_mult ~0.75, got %.3f" % full_grav)
		ok = false
	var full_chaos: float = float(st_full.get("chaos_score_mult", 1.0))
	if full_chaos < 1.60:
		_fail("Expected stacked Crown+Visor chaos_score_mult >= 1.66, got %.3f" % full_chaos)
		ok = false

	# Swap Paws to SpringBoots (15): count stays 5, jump_vel_mult jumps to 1.55, speed_mult drops to 1.0.
	game_root.call("debug_equip_gear_index", IDX_SPRING_BOOTS, true)
	var st_springs: Dictionary = _get_loadout_state(game_root)
	if int(st_springs.get("equipped_count", -1)) != EXPECTED_MAX_SLOTS:
		_fail("Paws slot swap broke equipped_count: %d" % int(st_springs.get("equipped_count", -1)))
		ok = false
	var spring_jump: float = float(st_springs.get("jump_vel_mult", 1.0))
	var spring_speed: float = float(st_springs.get("speed_mult", 0.0))
	if spring_jump < 1.50:
		_fail("Expected SpringBoots jump_vel_mult ~1.55, got %.3f" % spring_jump)
		ok = false
	if absf(spring_speed - 1.0) > 0.02:
		_fail("Expected speed_mult ~1.0 after swapping Roller Skates -> Spring Boots, got %.3f" % spring_speed)
		ok = false
	if not bool(st_springs.get("has_bouncy_ragdoll", false)):
		_fail("Expected has_bouncy_ragdoll == true with SpringBoots equipped")
		ok = false

	# Mix-and-match across ALL 5 slots using the NEW expansion wearables:
	# Head=BowlingHelmet (26: 2.1x prop_push, bouncy), Face=ChronoGoggles (20: 1.15x speed),
	# Back=TornadoTail (29: 1.20x speed, 0.78x grav), Paws=GravityBoots (27: 1.35x grav, 1.6x attack, 1.5x prop_push),
	# Hand=SplatienBlaster (22: 1.20x chaos, 1.15x attack).
	game_root.call("debug_equip_gear_index", IDX_BOWLING_HELMET, true)
	game_root.call("debug_equip_gear_index", IDX_CHRONO_GOGGLES, true)
	game_root.call("debug_equip_gear_index", IDX_TORNADO_TAIL, true)
	game_root.call("debug_equip_gear_index", IDX_GRAVITY_BOOTS, true)
	game_root.call("debug_equip_gear_index", IDX_SPLATIEN_BLASTER, true)
	var st_new5: Dictionary = _get_loadout_state(game_root)
	var new5_count: int = int(st_new5.get("equipped_count", -1))
	var new5_speed: float = float(st_new5.get("speed_mult", 0.0))
	var new5_attack: float = float(st_new5.get("attack_impulse_mult", 0.0))
	var new5_push: float = float(st_new5.get("prop_push_mult", 0.0))
	var new5_chaos: float = float(st_new5.get("chaos_score_mult", 0.0))
	if new5_count != EXPECTED_MAX_SLOTS:
		_fail("New 5-slot expansion mix failed: expected equipped_count == 5, got %d" % new5_count)
		ok = false
	if new5_speed < 1.35:
		_fail("Expected ChronoGoggles+TornadoTail stacked speed_mult >= 1.38, got %.3f" % new5_speed)
		ok = false
	if new5_attack < 1.80:
		_fail("Expected GravityBoots+SplatienBlaster stacked attack_impulse_mult >= 1.84, got %.3f" % new5_attack)
		ok = false
	if new5_push < 2.95:
		_fail("Expected BowlingHelmet+GravityBoots stacked prop_push_mult clamped ~3.0, got %.3f" % new5_push)
		ok = false
	if new5_chaos < 1.18:
		_fail("Expected SplatienBlaster chaos_score_mult >= 1.20, got %.3f" % new5_chaos)
		ok = false
	if not bool(st_new5.get("has_bouncy_ragdoll", false)):
		_fail("Expected has_bouncy_ragdoll == true with BowlingHelmet equipped")
		ok = false

	# Swap Face to ShrinkRayGoggles (28) & Head to DiscoAfro (24) -> count stays 5, dook_radius stacks!
	game_root.call("debug_equip_gear_index", IDX_SHRINK_RAY_GOGGLES, true)
	game_root.call("debug_equip_gear_index", IDX_DISCO_AFRO, true)
	var st_disco_shrink: Dictionary = _get_loadout_state(game_root)
	if int(st_disco_shrink.get("equipped_count", -1)) != EXPECTED_MAX_SLOTS:
		_fail("ShrinkRay+DiscoAfro swap broke equipped_count: %d" % int(st_disco_shrink.get("equipped_count", -1)))
		ok = false
	var stacked_dook: float = float(st_disco_shrink.get("dook_radius_mult", 1.0))
	if stacked_dook < 1.60:
		_fail("Expected DiscoAfro+ShrinkRayGoggles stacked dook_radius_mult >= 1.68, got %.3f" % stacked_dook)
		ok = false

	# Unequip one item -> count drops cleanly to 4.
	var removed: bool = bool(game_root.call("debug_equip_gear_index", IDX_SHRINK_RAY_GOGGLES, false))
	var st_after_unequip: Dictionary = _get_loadout_state(game_root)
	if not removed or int(st_after_unequip.get("equipped_count", -1)) != 4:
		_fail("Unequipping ShrinkRayGoggles failed: removed=%s count=%d" % [
			str(removed), int(st_after_unequip.get("equipped_count", -1)),
		])
		ok = false

	# Mix-and-match 5 Pack 2 wearables spanning all 5 slots & high u64 mask bits (30..49):
	# Head=FerretzillaHood (30), Face=MassScramblerMonocle (34), Back=HoloHamsterPack (37),
	# Paws=MachSneakers (40), Hand=CheckoutScanner (49).
	game_root.call("debug_equip_gear_index", IDX_FERRETZILLA_HOOD, true)
	game_root.call("debug_equip_gear_index", IDX_MASS_SCRAMBLER_MONOCLE, true)
	game_root.call("debug_equip_gear_index", IDX_HOLO_HAMSTER_PACK, true)
	game_root.call("debug_equip_gear_index", IDX_MACH_SNEAKERS, true)
	game_root.call("debug_equip_gear_index", IDX_CHECKOUT_SCANNER, true)
	var st_pack2_5: Dictionary = _get_loadout_state(game_root)
	var pack2_count: int = int(st_pack2_5.get("equipped_count", -1))
	var pack2_mask: int = int(st_pack2_5.get("equipped_mask", 0))
	var expected_pack2_mask: int = (
		(1 << IDX_FERRETZILLA_HOOD)
		| (1 << IDX_MASS_SCRAMBLER_MONOCLE)
		| (1 << IDX_HOLO_HAMSTER_PACK)
		| (1 << IDX_MACH_SNEAKERS)
		| (1 << IDX_CHECKOUT_SCANNER)
	)
	if pack2_count != EXPECTED_MAX_SLOTS:
		_fail("Pack 2 5-slot mix failed: expected equipped_count == 5, got %d" % pack2_count)
		ok = false
	if pack2_mask <= U32_MAX_MASK or pack2_mask != expected_pack2_mask:
		_fail("Pack 2 u64 equipped_mask invalid: got 0x%x (dec %d), expected 0x%x" % [
			pack2_mask, pack2_mask, expected_pack2_mask,
		])
		ok = false

	# Mix-and-match 5 Pack 3 wearables spanning all 5 slots & 192-bit GearMask lo/mid words (50 & 64..100):
	# Head=NanoNoodleHelmet (50), Face=SpaghettiMustache (65), Back=JumpPadDispenser (72),
	# Paws=HardLightPaws (83), Hand=EndlessReceipt (99).
	game_root.call("debug_equip_gear_index", IDX_NANO_NOODLE_HELMET, true)
	game_root.call("debug_equip_gear_index", IDX_SPAGHETTI_MUSTACHE, true)
	game_root.call("debug_equip_gear_index", IDX_JUMP_PAD_DISPENSER, true)
	game_root.call("debug_equip_gear_index", IDX_HARD_LIGHT_PAWS, true)
	game_root.call("debug_equip_gear_index", IDX_ENDLESS_RECEIPT, true)
	var st_pack3_5: Dictionary = _get_loadout_state(game_root)
	var pack3_count: int = int(st_pack3_5.get("equipped_count", -1))
	var pack3_mask_lo: int = int(st_pack3_5.get("equipped_mask_lo", 0))
	var pack3_mask_mid: int = int(st_pack3_5.get("equipped_mask_mid", 0))
	var pack3_mask_hi: int = int(st_pack3_5.get("equipped_mask_hi", -1))
	var expected_pack3_lo: int = 1 << IDX_NANO_NOODLE_HELMET
	var expected_pack3_mid: int = (
		(1 << (IDX_SPAGHETTI_MUSTACHE - MASK_MID_BIT_SHIFT))
		| (1 << (IDX_JUMP_PAD_DISPENSER - MASK_MID_BIT_SHIFT))
		| (1 << (IDX_HARD_LIGHT_PAWS - MASK_MID_BIT_SHIFT))
		| (1 << (IDX_ENDLESS_RECEIPT - MASK_MID_BIT_SHIFT))
	)
	if pack3_count != EXPECTED_MAX_SLOTS:
		_fail("Pack 3 5-slot mix failed: expected equipped_count == 5, got %d" % pack3_count)
		ok = false
	if pack3_mask_lo <= 0 or pack3_mask_lo != expected_pack3_lo:
		_fail("Pack 3 GearMask equipped_mask_lo invalid: got 0x%x, expected 0x%x" % [
			pack3_mask_lo, expected_pack3_lo,
		])
		ok = false
	if pack3_mask_mid <= 0 or pack3_mask_mid != expected_pack3_mid:
		_fail("Pack 3 GearMask equipped_mask_mid invalid: got 0x%x, expected 0x%x" % [
			pack3_mask_mid, expected_pack3_mid,
		])
		ok = false
	if pack3_mask_hi != 0:
		_fail("Pack 3 GearMask equipped_mask_hi should be 0, got 0x%x" % pack3_mask_hi)
		ok = false

	# Mix-and-match 5 wearables spanning ALL THREE 64-bit words of 192-bit GearMask (lo/mid/hi):
	# Head=PinballBumperCrown (100 -> mid), Face=LaserVisor (9 -> lo), Back=HotPotatoBombPack (128 -> hi bit 0),
	# Paws=CoasterLoopSkates (136 -> hi bit 8), Hand=ChaosSnowglobe (149 -> hi bit 21).
	game_root.call("debug_equip_gear_index", IDX_PINBALL_BUMPER_CROWN, true)
	game_root.call("debug_equip_gear_index", IDX_LASER_VISOR, true)
	game_root.call("debug_equip_gear_index", IDX_HOT_POTATO_BOMB_PACK, true)
	game_root.call("debug_equip_gear_index", IDX_COASTER_LOOP_SKATES, true)
	game_root.call("debug_equip_gear_index", IDX_CHAOS_SNOWGLOBE, true)
	var st_pack4_5: Dictionary = _get_loadout_state(game_root)
	var pack4_count: int = int(st_pack4_5.get("equipped_count", -1))
	var pack4_mask_lo: int = int(st_pack4_5.get("equipped_mask_lo", 0))
	var pack4_mask_mid: int = int(st_pack4_5.get("equipped_mask_mid", 0))
	var pack4_mask_hi: int = int(st_pack4_5.get("equipped_mask_hi", 0))
	var expected_pack4_lo: int = 1 << IDX_LASER_VISOR
	var expected_pack4_mid: int = 1 << (IDX_PINBALL_BUMPER_CROWN - MASK_MID_BIT_SHIFT)
	var expected_pack4_hi: int = (
		(1 << (IDX_HOT_POTATO_BOMB_PACK - MASK_HI_BIT_SHIFT))
		| (1 << (IDX_COASTER_LOOP_SKATES - MASK_HI_BIT_SHIFT))
		| (1 << (IDX_CHAOS_SNOWGLOBE - MASK_HI_BIT_SHIFT))
	)
	if pack4_count != EXPECTED_MAX_SLOTS:
		_fail("Pack 4 5-slot mix failed: expected equipped_count == 5, got %d" % pack4_count)
		ok = false
	if pack4_mask_lo != expected_pack4_lo:
		_fail("Pack 4 GearMask equipped_mask_lo invalid: got 0x%x, expected 0x%x" % [
			pack4_mask_lo, expected_pack4_lo,
		])
		ok = false
	if pack4_mask_mid != expected_pack4_mid:
		_fail("Pack 4 GearMask equipped_mask_mid invalid: got 0x%x, expected 0x%x" % [
			pack4_mask_mid, expected_pack4_mid,
		])
		ok = false
	if pack4_mask_hi <= 0 or pack4_mask_hi != expected_pack4_hi:
		_fail("Pack 4 GearMask equipped_mask_hi invalid: got 0x%x, expected 0x%x" % [
			pack4_mask_hi, expected_pack4_hi,
		])
		ok = false

	# Swap Back across word-2/word-1 boundary (HotPotatoBombPack 128 -> ConveyorBeltPack 121).
	game_root.call("debug_equip_gear_index", IDX_CONVEYOR_BELT_PACK, true)
	var st_pack4_swap: Dictionary = _get_loadout_state(game_root)
	var swap_mid: int = int(st_pack4_swap.get("equipped_mask_mid", 0))
	var swap_hi: int = int(st_pack4_swap.get("equipped_mask_hi", 0))
	var expected_swap_mid: int = (
		expected_pack4_mid | (1 << (IDX_CONVEYOR_BELT_PACK - MASK_MID_BIT_SHIFT))
	)
	var expected_swap_hi: int = (
		(1 << (IDX_COASTER_LOOP_SKATES - MASK_HI_BIT_SHIFT))
		| (1 << (IDX_CHAOS_SNOWGLOBE - MASK_HI_BIT_SHIFT))
	)
	if swap_mid != expected_swap_mid or swap_hi != expected_swap_hi:
		_fail("Pack 4 word-1/word-2 swap failed: mid=0x%x (exp 0x%x) hi=0x%x (exp 0x%x)" % [
			swap_mid, expected_swap_mid, swap_hi, expected_swap_hi,
		])
		ok = false

	if ok:
		_pass(
			"slot_exclusivity_and_stats",
			"5-slot swap/stack + 192-bit GearMask verified (space_grav=%.2f, new5_speed=%.2f, pack4_lo=0x%x, pack4_mid=0x%x, pack4_hi=0x%x)" % [
				space_grav, new5_speed, pack4_mask_lo, pack4_mask_mid, pack4_mask_hi,
			]
		)


func _check_bullet_time_hero_mechanic(game_root: Node3D) -> void:
	var ok: bool = true

	game_root.call("debug_set_wardrobe_visible", false)
	await _step_frames(2)

	# Baseline normal movement distance with ChronoGoggles equipped (not triggered yet).
	game_root.call("teleport_to_landmark_slug", "apple_orchard_market")
	await _step_frames(TELEPORT_SETTLE_FRAMES)
	game_root.call("debug_equip_gear_index", IDX_CHRONO_GOGGLES, true)
	await _step_frames(2)

	var normal_dist_m: float = await _measure_ferret_move_distance_m(game_root, MOVE_SAMPLE_FRAMES)
	if normal_dist_m < 1.5:
		_fail("Bullet Time baseline ferret movement too small: %.2f m" % normal_dist_m)
		ok = false

	# Re-center and trigger Bullet Time ([V]).
	game_root.call("teleport_to_landmark_slug", "apple_orchard_market")
	await _step_frames(TELEPORT_SETTLE_FRAMES)
	game_root.call("debug_equip_gear_index", IDX_CHRONO_GOGGLES, true)

	var raw_on: Variant = game_root.call("debug_trigger_gear_ability")
	var on_dict: Dictionary = raw_on as Dictionary if raw_on is Dictionary else {}
	if not bool(on_dict.get("triggered", false)):
		_fail("ChronoGoggles Bullet Time failed to activate")
		return

	await _step_frames(2)
	var tc_on: Dictionary = _get_time_control_state(game_root)
	var slowed: bool = bool(tc_on.get("is_time_slowed", false))
	var frozen: bool = bool(tc_on.get("is_time_frozen", true))
	var scale_on: float = float(tc_on.get("world_time_scale", 1.0))
	if not slowed or frozen or absf(scale_on - EXPECTED_BULLET_TIME_SCALE) > 0.02:
		_fail("Bullet Time state invalid: is_time_slowed=%s is_time_frozen=%s scale=%.3f" % [
			str(slowed), str(frozen), scale_on,
		])
		ok = false

	# Move ferret during Bullet Time — ferret MUST run at full 1.0x speed, not 0.22x!
	var slowmo_dist_m: float = await _measure_ferret_move_distance_m(game_root, MOVE_SAMPLE_FRAMES)
	if slowmo_dist_m < normal_dist_m * 0.78:
		_fail("Ferret slowed down during Bullet Time! normal=%.2f m vs bullet_time=%.2f m" % [
			normal_dist_m, slowmo_dist_m,
		])
		ok = false

	# Trigger [V] again while Bullet Time is active -> must toggle off early & restore scale == 1.0!
	var raw_off: Variant = game_root.call("debug_trigger_gear_ability")
	var off_dict: Dictionary = raw_off as Dictionary if raw_off is Dictionary else {}
	if not bool(off_dict.get("triggered", false)):
		_fail("ChronoGoggles second [V] press did not early toggle-off Bullet Time")
		ok = false

	await _step_frames(2)
	var tc_off: Dictionary = _get_time_control_state(game_root)
	var scale_off: float = float(tc_off.get("world_time_scale", 0.0))
	if bool(tc_off.get("is_time_slowed", true)) or absf(scale_off - 1.0) > 0.005:
		_fail("Early Bullet Time toggle-off failed to restore world_time_scale=1.0: %s" % str(tc_off))
		ok = false

	# Third [V] press while on cooldown must be blocked.
	var raw_cd: Variant = game_root.call("debug_trigger_gear_ability")
	if raw_cd is Dictionary and bool((raw_cd as Dictionary).get("triggered", false)):
		_fail("ChronoGoggles triggered a third time while on cooldown!")
		ok = false

	if ok:
		_pass(
			"hero_bullet_time",
			"world_time_scale=%.2f -> 1.00 early toggle-off; ferret kept full speed (normal=%.2fm, bullet_time=%.2fm)" % [
				scale_on, normal_dist_m, slowmo_dist_m,
			]
		)


func _check_time_freeze_and_deferred_physics(game_root: Node3D) -> void:
	var ok: bool = true

	game_root.call("teleport_to_landmark_slug", "apple_orchard_market")
	await _step_frames(TELEPORT_SETTLE_FRAMES)

	# Position ferret directly in front of a live NPC so attacks reliably hit frozen targets!
	var npc_id: int = int(game_root.call("debug_teleport_near_biteable_npc", 45.0, 1.4))
	await _step_frames(6)
	if npc_id < 0:
		_fail("Time Freeze setup: no nearby biteable NPC found around apple_orchard_market")
		return

	game_root.call("debug_equip_gear_index", IDX_CHRONO_STOPWATCH, true)
	var raw_freeze: Variant = game_root.call("debug_trigger_gear_ability")
	var freeze_dict: Dictionary = raw_freeze as Dictionary if raw_freeze is Dictionary else {}
	if not bool(freeze_dict.get("triggered", false)):
		_fail("ChronoStopwatch Time Freeze failed to activate")
		return

	await _step_frames(2)
	var tc_frozen: Dictionary = _get_time_control_state(game_root)
	var is_frozen: bool = bool(tc_frozen.get("is_time_frozen", false))
	var scale_frozen: float = float(tc_frozen.get("world_time_scale", 1.0))
	if not is_frozen or absf(scale_frozen) > 0.001:
		_fail("Time Freeze state invalid: is_time_frozen=%s scale=%.3f" % [
			str(is_frozen), scale_frozen,
		])
		ok = false

	# Strike frozen targets twice so impulses accumulate cleanly in DeferredTimeStopQueue!
	game_root.call("debug_trigger_attack")
	await _step_frames(3)
	game_root.call("debug_trigger_attack")
	await _step_frames(3)

	var tc_queued: Dictionary = _get_time_control_state(game_root)
	var queued_hits: int = int(tc_queued.get("queued_hits", 0))
	var queued_props: int = int(tc_queued.get("queued_props", 0))
	var queued_npcs: int = int(tc_queued.get("queued_npcs", 0))
	if queued_hits <= 0:
		_fail("Time Freeze deferred physics queue remained empty after attacks near NPC %d: %s" % [
			npc_id, str(tc_queued),
		])
		ok = false

	# Move ferret while world is frozen -> ferret MUST keep moving at full normal speed!
	var frozen_dist_m: float = await _measure_ferret_move_distance_m(game_root, MOVE_SAMPLE_FRAMES)
	if frozen_dist_m < MIN_FROZEN_FERRET_MOVE_M:
		_fail("Ferret failed to move normally during Time Freeze: moved %.2f m (expected >= %.1f m)" % [
			frozen_dist_m, MIN_FROZEN_FERRET_MOVE_M,
		])
		ok = false

	var tc_still_frozen: Dictionary = _get_time_control_state(game_root)
	if not bool(tc_still_frozen.get("is_time_frozen", false)):
		_fail("Time Freeze expired unexpectedly before manual [V] resume")
		ok = false

	# Press [V] again to resume time -> drains DeferredTimeStopQueue & applies impulses at once!
	var raw_resume: Variant = game_root.call("debug_trigger_gear_ability")
	var resume_dict: Dictionary = raw_resume as Dictionary if raw_resume is Dictionary else {}
	if not bool(resume_dict.get("triggered", false)):
		_fail("ChronoStopwatch second [V] press did not trigger Time Resume")
		ok = false

	await _step_frames(6)
	var tc_resumed: Dictionary = _get_time_control_state(game_root)
	var resumed_frozen: bool = bool(tc_resumed.get("is_time_frozen", true))
	var resumed_scale: float = float(tc_resumed.get("world_time_scale", 0.0))
	var resumed_hits: int = int(tc_resumed.get("queued_hits", -1))
	if resumed_frozen or absf(resumed_scale - 1.0) > 0.005 or resumed_hits != 0:
		_fail("Time Freeze resume did not drain queue cleanly: %s" % str(tc_resumed))
		ok = false

	# Verify ferret remains finite & bounded after release shockwave.
	var fs_post: Dictionary = _get_ferret_state(game_root)
	var fpos: Vector3 = fs_post["pos"] as Vector3
	var fvel: Vector3 = fs_post["vel"] as Vector3
	if not _is_finite_vec3(fpos) or not _is_finite_vec3(fvel):
		_fail("Non-finite ferret state after Time Freeze resume: pos=%s vel=%s" % [str(fpos), str(fvel)])
		ok = false

	if ok:
		_pass(
			"hero_time_freeze_deferred_physics",
			"frozen scale=0.0, stacked %d hit(s) (props=%d npcs=%d), ferret moved %.2fm while frozen, resumed scale=1.0 with queue drained to 0" % [
				queued_hits, queued_props, queued_npcs, frozen_dist_m,
			]
		)


func _check_splatien_sticky_octopuses(game_root: Node3D) -> void:
	var ok: bool = true

	game_root.call("teleport_to_landmark_slug", "apple_orchard_market")
	await _step_frames(TELEPORT_SETTLE_FRAMES)
	game_root.call("debug_teleport_near_biteable_npc", 45.0, 2.0)
	await _step_frames(4)

	game_root.call("debug_equip_gear_index", IDX_SPLATIEN_BLASTER, true)
	var shots_fired: int = 0
	for _shot in range(3):
		var raw_shot: Variant = game_root.call("debug_trigger_gear_ability")
		if raw_shot is Dictionary and bool((raw_shot as Dictionary).get("triggered", false)):
			shots_fired += 1
		await _step_frames(SPLATIEN_INTER_SHOT_FRAMES)

	if shots_fired < 3:
		_fail("SplatienBlaster fired only %d/3 shots spaced 0.45s apart" % shots_fired)
		ok = false

	# Step physics so launched Splatiens impact & stick onto NPCs/props/ground.
	await _step_frames(SPLATIEN_STICK_SETTLE_FRAMES)
	var tc_stuck: Dictionary = _get_time_control_state(game_root)
	var active_before: int = int(tc_stuck.get("active_splatiens", 0))
	if active_before < 1:
		_fail("Expected active_splatiens >= 1 after firing 3 Splatiens, got %d" % active_before)
		ok = false

	# Remote-detonate all planted Splatiens and verify clean chain cleanup!
	var detonated: int = int(game_root.call("debug_detonate_splatiens"))
	if detonated < 1:
		_fail("debug_detonate_splatiens() returned %d (expected >= 1)" % detonated)
		ok = false

	await _step_frames(SPLATIEN_POST_DETONATE_FRAMES)
	var tc_after: Dictionary = _get_time_control_state(game_root)
	var active_after: int = int(tc_after.get("active_splatiens", -1))
	if active_after != 0:
		_fail("Expected active_splatiens == 0 after detonation + 0.8s, got %d" % active_after)
		ok = false

	if ok:
		_pass(
			"hero_splatien_sticky_octopuses",
			"fired %d shots, active_before=%d, detonated=%d, active_after_0.8s=%d" % [
				shots_fired, active_before, detonated, active_after,
			]
		)


func _check_pack2_world_gizmos(game_root: Node3D) -> void:
	var ok: bool = true

	game_root.call("debug_set_wardrobe_visible", false)
	await _step_frames(2)

	# 1. FerretzillaHood (30): Kaiju growth must scale ferret above 2.0x smoothly.
	game_root.call("teleport_to_landmark_slug", "apple_orchard_market")
	await _step_frames(TELEPORT_SETTLE_FRAMES)
	game_root.call("debug_equip_gear_index", IDX_FERRETZILLA_HOOD, true)
	var raw_zilla: Variant = game_root.call("debug_trigger_gear_ability")
	if not (raw_zilla is Dictionary) or not bool((raw_zilla as Dictionary).get("triggered", false)):
		_fail("FerretzillaHood (30) failed to trigger")
		ok = false
	await _step_frames(FERRETZILLA_GROWTH_FRAMES)
	var gz_zilla: Dictionary = _get_pack2_gizmo_state(game_root)
	var zilla_scale: float = float(gz_zilla.get("ferretzilla_scale", 0.0))
	if not is_finite(zilla_scale) or zilla_scale <= 2.0:
		_fail("FerretzillaHood (30) expected ferretzilla_scale > 2.0, got %.3f" % zilla_scale)
		ok = false

	# 2. MimeBeret (31): spawns at least 1 solid invisible mime wall.
	game_root.call("teleport_to_landmark_slug", "apple_orchard_market")
	await _step_frames(TELEPORT_SETTLE_FRAMES)
	game_root.call("debug_equip_gear_index", IDX_MIME_BERET, true)
	var raw_mime: Variant = game_root.call("debug_trigger_gear_ability")
	if not (raw_mime is Dictionary) or not bool((raw_mime as Dictionary).get("triggered", false)):
		_fail("MimeBeret (31) failed to trigger")
		ok = false
	await _step_frames(6)
	var mime_live: int = int(_get_pack2_gizmo_state(game_root).get("mime_walls_live", 0))
	if mime_live < 1:
		_fail("MimeBeret (31) expected mime_walls_live >= 1, got %d" % mime_live)
		ok = false

	# 3. VendingMachinePack (39): drops a mystery vending machine from sky.
	game_root.call("debug_equip_gear_index", IDX_VENDING_MACHINE_PACK, true)
	var raw_vend: Variant = game_root.call("debug_trigger_gear_ability")
	if not (raw_vend is Dictionary) or not bool((raw_vend as Dictionary).get("triggered", false)):
		_fail("VendingMachinePack (39) failed to trigger")
		ok = false
	await _step_frames(6)
	var vending_live: int = int(_get_pack2_gizmo_state(game_root).get("vending_live", 0))
	if vending_live < 1:
		_fail("VendingMachinePack (39) expected vending_live >= 1, got %d" % vending_live)
		ok = false

	# 4. TectonicGreaves (41): erupts a solid stone stunt pillar.
	game_root.call("debug_equip_gear_index", IDX_TECTONIC_GREAVES, true)
	var raw_tect: Variant = game_root.call("debug_trigger_gear_ability")
	if not (raw_tect is Dictionary) or not bool((raw_tect as Dictionary).get("triggered", false)):
		_fail("TectonicGreaves (41) failed to trigger")
		ok = false
	await _step_frames(6)
	var pillars_live: int = int(_get_pack2_gizmo_state(game_root).get("tectonic_pillars_live", 0))
	if pillars_live < 1:
		_fail("TectonicGreaves (41) expected tectonic_pillars_live >= 1, got %d" % pillars_live)
		ok = false

	# 5. BubbleWandRing (35): launches floating iridescent trap bubbles.
	game_root.call("debug_equip_gear_index", IDX_BUBBLE_WAND_RING, true)
	var raw_bub: Variant = game_root.call("debug_trigger_gear_ability")
	if not (raw_bub is Dictionary) or not bool((raw_bub as Dictionary).get("triggered", false)):
		_fail("BubbleWandRing (35) failed to trigger")
		ok = false
	await _step_frames(6)
	var bubbles_live: int = int(_get_pack2_gizmo_state(game_root).get("bubbles_live", 0))
	if bubbles_live < 1:
		_fail("BubbleWandRing (35) expected bubbles_live >= 1, got %d" % bubbles_live)
		ok = false

	# 6. SnapBrickSlippers (43): scatters colorful snap-bricks on the ground.
	game_root.call("debug_equip_gear_index", IDX_SNAP_BRICK_SLIPPERS, true)
	var raw_brick: Variant = game_root.call("debug_trigger_gear_ability")
	if not (raw_brick is Dictionary) or not bool((raw_brick as Dictionary).get("triggered", false)):
		_fail("SnapBrickSlippers (43) failed to trigger")
		ok = false
	await _step_frames(6)
	var bricks_live: int = int(_get_pack2_gizmo_state(game_root).get("bricks_live", 0))
	if bricks_live < 1:
		_fail("SnapBrickSlippers (43) expected bricks_live >= 1, got %d" % bricks_live)
		ok = false

	# 7. WormholeWand (46): fire Orange portal, step 1.33s (>1.2s cooldown), fire Teal portal -> linked!
	game_root.call("teleport_to_landmark_slug", "apple_orchard_market")
	await _step_frames(TELEPORT_SETTLE_FRAMES)
	game_root.call("debug_equip_gear_index", IDX_WORMHOLE_WAND, true)
	var raw_p1: Variant = game_root.call("debug_trigger_gear_ability")
	if not (raw_p1 is Dictionary) or not bool((raw_p1 as Dictionary).get("triggered", false)):
		_fail("WormholeWand (46) first shot (Orange portal) failed to trigger")
		ok = false
	await _step_frames(WORMHOLE_INTER_SHOT_FRAMES)
	var raw_p2: Variant = game_root.call("debug_trigger_gear_ability")
	if not (raw_p2 is Dictionary) or not bool((raw_p2 as Dictionary).get("triggered", false)):
		_fail("WormholeWand (46) second shot (Teal portal after 1.33s) failed to trigger")
		ok = false
	await _step_frames(4)
	var portals_linked: bool = bool(_get_pack2_gizmo_state(game_root).get("portals_linked", false))
	if not portals_linked:
		_fail("WormholeWand (46) expected portals_linked == true after 2 shots, got false")
		ok = false

	# 8. MjolnirHammer (47): throw -> verify mjolnir_out == true -> recall -> returns cleanly!
	game_root.call("teleport_to_landmark_slug", "apple_orchard_market")
	await _step_frames(TELEPORT_SETTLE_FRAMES)
	game_root.call("debug_equip_gear_index", IDX_MJOLNIR_HAMMER, true)
	var raw_m1: Variant = game_root.call("debug_trigger_gear_ability")
	if not (raw_m1 is Dictionary) or not bool((raw_m1 as Dictionary).get("triggered", false)):
		_fail("MjolnirHammer (47) throw failed to trigger")
		ok = false
	await _step_frames(MJOLNIR_FLIGHT_FRAMES)
	var mjolnir_out_mid: bool = bool(_get_pack2_gizmo_state(game_root).get("mjolnir_out", false))
	if not mjolnir_out_mid:
		_fail("MjolnirHammer (47) expected mjolnir_out == true after throw, got false")
		ok = false
	var raw_m2: Variant = game_root.call("debug_trigger_gear_ability")
	if not (raw_m2 is Dictionary) or not bool((raw_m2 as Dictionary).get("triggered", false)):
		_fail("MjolnirHammer (47) recall failed to trigger on 2nd [V] press")
		ok = false
	var raw_m3: Variant = game_root.call("debug_trigger_gear_ability")
	if raw_m3 is Dictionary and bool((raw_m3 as Dictionary).get("triggered", false)):
		_fail("MjolnirHammer (47) allowed duplicate recall on 3rd [V] press while already recalling!")
		ok = false
	await _step_frames(MJOLNIR_RECALL_SETTLE_FRAMES)
	var mjolnir_out_end: bool = bool(_get_pack2_gizmo_state(game_root).get("mjolnir_out", true))
	if mjolnir_out_end:
		_fail("MjolnirHammer (47) did not finish returning to ferret within 1.6s (mjolnir_out still true)")
		ok = false
	var fs_mjolnir: Dictionary = _get_ferret_state(game_root)
	if not _is_finite_vec3(fs_mjolnir["pos"] as Vector3) or not _is_finite_vec3(fs_mjolnir["vel"] as Vector3):
		_fail("MjolnirHammer (47) produced non-finite ferret state after recall")
		ok = false

	if ok:
		_pass(
			"pack2_world_gizmos",
			"ferretzilla=%.2fx mime=%d vending=%d pillars=%d bubbles=%d bricks=%d portals_linked=%s mjolnir_throw_recall=ok" % [
				zilla_scale, mime_live, vending_live, pillars_live, bubbles_live, bricks_live, str(portals_linked),
			]
		)


func _check_pack3_world_gizmos(game_root: Node3D) -> void:
	var ok: bool = true

	game_root.call("debug_set_wardrobe_visible", false)
	await _step_frames(2)

	# 1. NanoNoodleHelmet (50): Sub-atomic shrink smoothly scales ferret down to ~0.35x (< 0.50).
	game_root.call("teleport_to_landmark_slug", "apple_orchard_market")
	await _step_frames(TELEPORT_SETTLE_FRAMES)
	game_root.call("debug_equip_gear_index", IDX_NANO_NOODLE_HELMET, true)
	var raw_nano: Variant = game_root.call("debug_trigger_gear_ability")
	if not (raw_nano is Dictionary) or not bool((raw_nano as Dictionary).get("triggered", false)):
		_fail("NanoNoodleHelmet (50) failed to trigger")
		ok = false
	await _step_frames(NANO_NOODLE_SHRINK_FRAMES)
	var nano_scale: float = float(_get_pack3_gizmo_state(game_root).get("ferret_visual_scale", 1.0))
	if not is_finite(nano_scale) or nano_scale >= 0.50 or nano_scale < 0.30:
		_fail("NanoNoodleHelmet (50) expected ferret_visual_scale in [0.30, 0.50), got %.3f" % nano_scale)
		ok = false

	# 2. ShadowDookHeadband (51): spawns flanking ninja shadow clones.
	game_root.call("debug_equip_gear_index", IDX_SHADOW_DOOK_HEADBAND, true)
	var raw_shadow: Variant = game_root.call("debug_trigger_gear_ability")
	if not (raw_shadow is Dictionary) or not bool((raw_shadow as Dictionary).get("triggered", false)):
		_fail("ShadowDookHeadband (51) failed to trigger")
		ok = false
	await _step_frames(6)
	var shadow_live: int = int(_get_pack3_gizmo_state(game_root).get("shadow_clones_live", 0))
	if shadow_live < 1:
		_fail("ShadowDookHeadband (51) expected shadow_clones_live >= 1, got %d" % shadow_live)
		ok = false

	# 3. RoosterCrown (53): spawns stampeding V-wedge chickens.
	game_root.call("debug_equip_gear_index", IDX_ROOSTER_CROWN, true)
	var raw_rooster: Variant = game_root.call("debug_trigger_gear_ability")
	if not (raw_rooster is Dictionary) or not bool((raw_rooster as Dictionary).get("triggered", false)):
		_fail("RoosterCrown (53) failed to trigger")
		ok = false
	await _step_frames(6)
	var rooster_live: int = int(_get_pack3_gizmo_state(game_root).get("rooster_chickens_live", 0))
	if rooster_live < 1:
		_fail("RoosterCrown (53) expected rooster_chickens_live >= 1, got %d" % rooster_live)
		ok = false

	# 4. TinfoilHat (58): summons hovering mini-UFO tractor beam.
	game_root.call("debug_equip_gear_index", IDX_TINFOIL_HAT, true)
	var raw_ufo: Variant = game_root.call("debug_trigger_gear_ability")
	if not (raw_ufo is Dictionary) or not bool((raw_ufo as Dictionary).get("triggered", false)):
		_fail("TinfoilHat (58) failed to trigger")
		ok = false
	await _step_frames(6)
	var ufo_active: bool = bool(_get_pack3_gizmo_state(game_root).get("ufo_active", false))
	if not ufo_active:
		_fail("TinfoilHat (58) expected ufo_active == true, got false")
		ok = false

	# 5. SpaghettiMustache (65): rolls giant bouncing marinara meatballs.
	game_root.call("debug_equip_gear_index", IDX_SPAGHETTI_MUSTACHE, true)
	var raw_meat: Variant = game_root.call("debug_trigger_gear_ability")
	if not (raw_meat is Dictionary) or not bool((raw_meat as Dictionary).get("triggered", false)):
		_fail("SpaghettiMustache (65) failed to trigger")
		ok = false
	await _step_frames(6)
	var meatballs_live: int = int(_get_pack3_gizmo_state(game_root).get("meatballs_live", 0))
	if meatballs_live < 1:
		_fail("SpaghettiMustache (65) expected meatballs_live >= 1, got %d" % meatballs_live)
		ok = false

	# 6. JumpPadDispenser (72): deploys grounded stunt jump pad.
	game_root.call("debug_equip_gear_index", IDX_JUMP_PAD_DISPENSER, true)
	var raw_pad: Variant = game_root.call("debug_trigger_gear_ability")
	if not (raw_pad is Dictionary) or not bool((raw_pad as Dictionary).get("triggered", false)):
		_fail("JumpPadDispenser (72) failed to trigger")
		ok = false
	await _step_frames(6)
	var jump_pads_live: int = int(_get_pack3_gizmo_state(game_root).get("jump_pads_live", 0))
	if jump_pads_live < 1:
		_fail("JumpPadDispenser (72) expected jump_pads_live >= 1, got %d" % jump_pads_live)
		ok = false

	# 7. TubeManPack (75): inflates flailing car-lot tube-man behind ferret.
	game_root.call("debug_equip_gear_index", IDX_TUBE_MAN_PACK, true)
	var raw_tube: Variant = game_root.call("debug_trigger_gear_ability")
	if not (raw_tube is Dictionary) or not bool((raw_tube as Dictionary).get("triggered", false)):
		_fail("TubeManPack (75) failed to trigger")
		ok = false
	await _step_frames(6)
	var tube_man_active: bool = bool(_get_pack3_gizmo_state(game_root).get("tube_man_active", false))
	if not tube_man_active:
		_fail("TubeManPack (75) expected tube_man_active == true, got false")
		ok = false

	# 8. HardLightPaws (83): trigger [V], move & step physics -> spawns solid Tron light-wall ribbon segments.
	game_root.call("teleport_to_landmark_slug", "apple_orchard_market")
	await _step_frames(TELEPORT_SETTLE_FRAMES)
	game_root.call("debug_equip_gear_index", IDX_HARD_LIGHT_PAWS, true)
	var raw_hl: Variant = game_root.call("debug_trigger_gear_ability")
	if not (raw_hl is Dictionary) or not bool((raw_hl as Dictionary).get("triggered", false)):
		_fail("HardLightPaws (83) failed to trigger")
		ok = false
	game_root.call("debug_set_ferret_input", 0.0, -1.0, true, false, false, false)
	await _step_frames(HARD_LIGHT_MOVE_FRAMES)
	game_root.call("debug_clear_input")
	var light_walls_live: int = int(_get_pack3_gizmo_state(game_root).get("light_walls_live", 0))
	if light_walls_live < 1:
		_fail("HardLightPaws (83) expected light_walls_live >= 1 after moving, got %d" % light_walls_live)
		ok = false

	# 9. WetCementBoots (88): splashes quick-dry sidewalk puddles behind ferret.
	game_root.call("teleport_to_landmark_slug", "apple_orchard_market")
	await _step_frames(TELEPORT_SETTLE_FRAMES)
	game_root.call("debug_equip_gear_index", IDX_WET_CEMENT_BOOTS, true)
	var raw_cem: Variant = game_root.call("debug_trigger_gear_ability")
	if not (raw_cem is Dictionary) or not bool((raw_cem as Dictionary).get("triggered", false)):
		_fail("WetCementBoots (88) failed to trigger")
		ok = false
	await _step_frames(6)
	var cement_live: int = int(_get_pack3_gizmo_state(game_root).get("cement_puddles_live", 0))
	if cement_live < 1:
		_fail("WetCementBoots (88) expected cement_puddles_live >= 1, got %d" % cement_live)
		ok = false

	# 10. BoomerangDisc (90): launches ricocheting boomerang disc.
	game_root.call("teleport_to_landmark_slug", "apple_orchard_market")
	await _step_frames(TELEPORT_SETTLE_FRAMES)
	game_root.call("debug_equip_gear_index", IDX_BOOMERANG_DISC, true)
	var raw_boom: Variant = game_root.call("debug_trigger_gear_ability")
	if not (raw_boom is Dictionary) or not bool((raw_boom as Dictionary).get("triggered", false)):
		_fail("BoomerangDisc (90) failed to trigger")
		ok = false
	await _step_frames(4)
	var boom_active: bool = bool(_get_pack3_gizmo_state(game_root).get("boomerang_active", false))
	if not boom_active:
		_fail("BoomerangDisc (90) expected boomerang_active == true, got false")
		ok = false

	# 11. CustardPiePlatter (93): flings whipped-cream pie projectile.
	game_root.call("debug_equip_gear_index", IDX_CUSTARD_PIE_PLATTER, true)
	var raw_pie: Variant = game_root.call("debug_trigger_gear_ability")
	if not (raw_pie is Dictionary) or not bool((raw_pie as Dictionary).get("triggered", false)):
		_fail("CustardPiePlatter (93) failed to trigger")
		ok = false
	await _step_frames(3)
	var pies_live: int = int(_get_pack3_gizmo_state(game_root).get("pies_live", 0))
	if pies_live < 1:
		_fail("CustardPiePlatter (93) expected pies_live >= 1, got %d" % pies_live)
		ok = false

	if ok:
		_pass(
			"pack3_world_gizmos",
			"nano=%.2fx clones=%d roosters=%d ufo=%s meatballs=%d pads=%d tubeman=%s light_walls=%d cement=%d boom=%s pies=%d" % [
				nano_scale, shadow_live, rooster_live, str(ufo_active), meatballs_live,
				jump_pads_live, str(tube_man_active), light_walls_live, cement_live,
				str(boom_active), pies_live,
			]
		)


func _check_pack4_gizmos_deep(game_root: Node3D) -> void:
	var ok: bool = true

	game_root.call("debug_set_wardrobe_visible", false)
	await _step_frames(2)

	# 1. PinballBumperCrown (100): drops glowing arcade ricochet bumpers.
	game_root.call("teleport_to_landmark_slug", "apple_orchard_market")
	await _step_frames(TELEPORT_SETTLE_FRAMES)
	game_root.call("debug_equip_gear_index", IDX_PINBALL_BUMPER_CROWN, true)
	var raw_pinball: Variant = game_root.call("debug_trigger_gear_ability")
	if not (raw_pinball is Dictionary) or not bool((raw_pinball as Dictionary).get("triggered", false)):
		_fail("PinballBumperCrown (100) failed to trigger")
		ok = false
	await _step_frames(6)
	var bumpers_live: int = int(_get_pack4_gizmo_state(game_root).get("pinball_bumpers_live", 0))
	if bumpers_live < 1:
		_fail("PinballBumperCrown (100) expected pinball_bumpers_live >= 1, got %d" % bumpers_live)
		ok = false

	# 2. DominoTopHat (102): deploys curving 8-domino kinetic cascade.
	game_root.call("debug_equip_gear_index", IDX_DOMINO_TOP_HAT, true)
	var raw_domino: Variant = game_root.call("debug_trigger_gear_ability")
	if not (raw_domino is Dictionary) or not bool((raw_domino as Dictionary).get("triggered", false)):
		_fail("DominoTopHat (102) failed to trigger")
		ok = false
	await _step_frames(6)
	var dominoes_live: int = int(_get_pack4_gizmo_state(game_root).get("dominoes_live", 0))
	if dominoes_live < 1:
		_fail("DominoTopHat (102) expected dominoes_live >= 1, got %d" % dominoes_live)
		ok = false

	# 3. OrbitalDishBeanie (106): paints orbital target beacon & sky-strike.
	game_root.call("debug_equip_gear_index", IDX_ORBITAL_DISH_BEANIE, true)
	var raw_orbital: Variant = game_root.call("debug_trigger_gear_ability")
	if not (raw_orbital is Dictionary) or not bool((raw_orbital as Dictionary).get("triggered", false)):
		_fail("OrbitalDishBeanie (106) failed to trigger")
		ok = false
	await _step_frames(6)
	var orbital_active: bool = bool(_get_pack4_gizmo_state(game_root).get("orbital_active", false))
	if not orbital_active:
		_fail("OrbitalDishBeanie (106) expected orbital_active == true, got false")
		ok = false

	# 4. ConveyorBeltPack (121): unrolls motorized chevron treadmill strip.
	game_root.call("debug_equip_gear_index", IDX_CONVEYOR_BELT_PACK, true)
	var raw_conv: Variant = game_root.call("debug_trigger_gear_ability")
	if not (raw_conv is Dictionary) or not bool((raw_conv as Dictionary).get("triggered", false)):
		_fail("ConveyorBeltPack (121) failed to trigger")
		ok = false
	await _step_frames(6)
	var conveyors_live: int = int(_get_pack4_gizmo_state(game_root).get("conveyors_live", 0))
	if conveyors_live < 1:
		_fail("ConveyorBeltPack (121) expected conveyors_live >= 1, got %d" % conveyors_live)
		ok = false

	# 5. ZiplineSpoolPack (124): tap 1 anchors Post A, run forward, tap 2 spans Post B -> zipline_linked!
	game_root.call("teleport_to_landmark_slug", "apple_orchard_market")
	await _step_frames(TELEPORT_SETTLE_FRAMES)
	game_root.call("debug_equip_gear_index", IDX_ZIPLINE_SPOOL_PACK, true)
	var raw_zip1: Variant = game_root.call("debug_trigger_gear_ability")
	if not (raw_zip1 is Dictionary) or not bool((raw_zip1 as Dictionary).get("triggered", false)):
		_fail("ZiplineSpoolPack (124) tap 1 (Post A) failed to trigger")
		ok = false
	game_root.call("debug_set_ferret_input", 0.0, -1.0, true, false, false, false)
	await _step_frames(ZIPLINE_MOVE_FRAMES)
	game_root.call("debug_clear_input")
	var raw_zip2: Variant = game_root.call("debug_trigger_gear_ability")
	if not (raw_zip2 is Dictionary) or not bool((raw_zip2 as Dictionary).get("triggered", false)):
		_fail("ZiplineSpoolPack (124) tap 2 (Post B) failed to trigger")
		ok = false
	await _step_frames(4)
	var zipline_linked: bool = bool(_get_pack4_gizmo_state(game_root).get("zipline_linked", false))
	if not zipline_linked:
		_fail("ZiplineSpoolPack (124) expected zipline_linked == true after 2 separated taps, got false")
		ok = false

	# 6. PaintballSentryPack (125): drops autonomous swiveling paintball turret.
	game_root.call("teleport_to_landmark_slug", "apple_orchard_market")
	await _step_frames(TELEPORT_SETTLE_FRAMES)
	game_root.call("debug_equip_gear_index", IDX_PAINTBALL_SENTRY_PACK, true)
	var raw_sentry: Variant = game_root.call("debug_trigger_gear_ability")
	if not (raw_sentry is Dictionary) or not bool((raw_sentry as Dictionary).get("triggered", false)):
		_fail("PaintballSentryPack (125) failed to trigger")
		ok = false
	await _step_frames(6)
	var sentries_live: int = int(_get_pack4_gizmo_state(game_root).get("sentries_live", 0))
	if sentries_live < 1:
		_fail("PaintballSentryPack (125) expected sentries_live >= 1, got %d" % sentries_live)
		ok = false

	# 7. StuntRampPack (126): unfolds striped 6m booster stunt ramp.
	game_root.call("debug_equip_gear_index", IDX_STUNT_RAMP_PACK, true)
	var raw_ramp: Variant = game_root.call("debug_trigger_gear_ability")
	if not (raw_ramp is Dictionary) or not bool((raw_ramp as Dictionary).get("triggered", false)):
		_fail("StuntRampPack (126) failed to trigger")
		ok = false
	await _step_frames(6)
	var ramps_live: int = int(_get_pack4_gizmo_state(game_root).get("ramps_live", 0))
	if ramps_live < 1:
		_fail("StuntRampPack (126) expected ramps_live >= 1, got %d" % ramps_live)
		ok = false

	# 8. CoasterLoopSkates (136): spawns glowing 7m 360-degree vertical coaster loop.
	game_root.call("teleport_to_landmark_slug", "apple_orchard_market")
	await _step_frames(TELEPORT_SETTLE_FRAMES)
	game_root.call("debug_equip_gear_index", IDX_COASTER_LOOP_SKATES, true)
	var raw_loop: Variant = game_root.call("debug_trigger_gear_ability")
	if not (raw_loop is Dictionary) or not bool((raw_loop as Dictionary).get("triggered", false)):
		_fail("CoasterLoopSkates (136) failed to trigger")
		ok = false
	await _step_frames(6)
	var coaster_active: bool = bool(_get_pack4_gizmo_state(game_root).get("coaster_loop_active", false))
	if not coaster_active:
		_fail("CoasterLoopSkates (136) expected coaster_loop_active == true, got false")
		ok = false

	# 9. WreckingBallCrane (141): summons overhead 7m harmonic wrecking-ball pendulum.
	game_root.call("teleport_to_landmark_slug", "apple_orchard_market")
	await _step_frames(TELEPORT_SETTLE_FRAMES)
	game_root.call("debug_equip_gear_index", IDX_WRECKING_BALL_CRANE, true)
	var raw_wreck: Variant = game_root.call("debug_trigger_gear_ability")
	if not (raw_wreck is Dictionary) or not bool((raw_wreck as Dictionary).get("triggered", false)):
		_fail("WreckingBallCrane (141) failed to trigger")
		ok = false
	await _step_frames(6)
	var wrecking_active: bool = bool(_get_pack4_gizmo_state(game_root).get("wrecking_ball_active", false))
	if not wrecking_active:
		_fail("WreckingBallCrane (141) expected wrecking_ball_active == true, got false")
		ok = false

	# 10. AlpineCheeseWheel (143): launches rolling 1.8m golden Swiss cheese wheel.
	game_root.call("debug_equip_gear_index", IDX_ALPINE_CHEESE_WHEEL, true)
	var raw_cheese: Variant = game_root.call("debug_trigger_gear_ability")
	if not (raw_cheese is Dictionary) or not bool((raw_cheese as Dictionary).get("triggered", false)):
		_fail("AlpineCheeseWheel (143) failed to trigger")
		ok = false
	await _step_frames(6)
	var cheese_active: bool = bool(_get_pack4_gizmo_state(game_root).get("cheese_wheel_active", false))
	if not cheese_active:
		_fail("AlpineCheeseWheel (143) expected cheese_wheel_active == true, got false")
		ok = false

	# 11. BoxingGloveTrap (144): plants disguised proximity accordion haymaker trap.
	game_root.call("debug_equip_gear_index", IDX_BOXING_GLOVE_TRAP, true)
	var raw_box: Variant = game_root.call("debug_trigger_gear_ability")
	if not (raw_box is Dictionary) or not bool((raw_box as Dictionary).get("triggered", false)):
		_fail("BoxingGloveTrap (144) failed to trigger")
		ok = false
	await _step_frames(6)
	var boxing_live: int = int(_get_pack4_gizmo_state(game_root).get("boxing_traps_live", 0))
	if boxing_live < 1:
		_fail("BoxingGloveTrap (144) expected boxing_traps_live >= 1, got %d" % boxing_live)
		ok = false

	# 12. ChaosSnowglobe (149): encloses glittering 13m blizzard snowglobe dome.
	game_root.call("debug_equip_gear_index", IDX_CHAOS_SNOWGLOBE, true)
	var raw_globe: Variant = game_root.call("debug_trigger_gear_ability")
	if not (raw_globe is Dictionary) or not bool((raw_globe as Dictionary).get("triggered", false)):
		_fail("ChaosSnowglobe (149) failed to trigger")
		ok = false
	await _step_frames(6)
	var snowglobe_active: bool = bool(_get_pack4_gizmo_state(game_root).get("snowglobe_active", false))
	if not snowglobe_active:
		_fail("ChaosSnowglobe (149) expected snowglobe_active == true, got false")
		ok = false

	var fs_post: Dictionary = _get_ferret_state(game_root)
	if not _is_finite_vec3(fs_post["pos"] as Vector3) or not _is_finite_vec3(fs_post["vel"] as Vector3):
		_fail("Pack 4 deep gizmo checks produced non-finite ferret state")
		ok = false

	if ok:
		_pass(
			"pack4_world_gizmos",
			"bumpers=%d dominoes=%d orbital=%s conveyors=%d zipline=%s sentries=%d ramps=%d coaster=%s wrecking=%s cheese=%s boxing=%d snowglobe=%s" % [
				bumpers_live, dominoes_live, str(orbital_active), conveyors_live,
				str(zipline_linked), sentries_live, ramps_live, str(coaster_active),
				str(wrecking_active), str(cheese_active), boxing_live, str(snowglobe_active),
			]
		)


func _check_all_150_active_abilities_in_world(game_root: Node3D) -> void:
	game_root.call("debug_set_wardrobe_visible", false)
	await _step_frames(2)

	var st_closed: Dictionary = _get_loadout_state(game_root)
	if bool(st_closed.get("wardrobe_visible", true)):
		_fail("debug_set_wardrobe_visible(false) failed to close Wardrobe")
		return

	var ok: bool = true
	var triggered_count: int = 0
	var max_observed_speed: float = 0.0

	for i in range(EXPECTED_WEARABLE_COUNT):
		# Re-center on dry flat ground near live props & NPCs before each ability test.
		game_root.call("teleport_to_landmark_slug", "apple_orchard_market")
		await _step_frames(TELEPORT_SETTLE_FRAMES)

		var equipped_ok: bool = bool(game_root.call("debug_equip_gear_index", i, true))
		if not equipped_ok:
			_fail("Ability %d: debug_equip_gear_index(%d, true) returned false" % [i, i])
			ok = false
			continue

		var pre_gear: Dictionary = _get_loadout_state(game_root)
		if int(pre_gear.get("active_ability_index", -1)) != i:
			_fail("Ability %d: active_ability_index was %d after equip" % [i, int(pre_gear.get("active_ability_index", -1))])
			ok = false
			continue

		# Wait out any residual cooldown from earlier hero mechanic checks (e.g. indices 20/21/22).
		var rem_cd: float = float(pre_gear.get("active_cooldown_secs", 0.0))
		if rem_cd > 0.01:
			var wait_frames: int = int(ceilf(rem_cd * 60.0)) + 4
			await _step_frames(wait_frames)

		var raw_trig: Variant = game_root.call("debug_trigger_gear_ability")
		if not (raw_trig is Dictionary):
			_fail("Ability %d: debug_trigger_gear_ability did not return Dictionary" % i)
			ok = false
			continue
		var trig: Dictionary = raw_trig as Dictionary
		var did_trigger: bool = bool(trig.get("triggered", false))
		var trig_idx: int = int(trig.get("kind_index", -1))
		var trig_name: String = String(trig.get("ability_name", ""))
		var cd_secs: float = float(trig.get("cooldown_secs", 0.0))

		if not did_trigger or trig_idx != i or trig_name.is_empty() or cd_secs <= 0.0:
			_fail("Ability %d failed to trigger cleanly: triggered=%s kind=%d name='%s' cd=%.2f" % [
				i, str(did_trigger), trig_idx, trig_name, cd_secs,
			])
			ok = false
			continue

		if (
			i == IDX_CHRONO_GOGGLES
			or i == IDX_CHRONO_STOPWATCH
			or i == IDX_PSI_CRANE_VISOR
			or i == IDX_MJOLNIR_HAMMER
			or i == IDX_ELASTIC_NOODLE_RIG
			or i == IDX_POCKET_VOID_PACK
			or i == IDX_JUGGLER_JESTER_CAP
			or i == IDX_ZIPLINE_SPOOL_PACK
			or i == IDX_VELCRO_STACK_SOCKS
			or i == IDX_ANGLER_FISHING_ROD
		):
			# Two-phase / toggleable abilities allow immediate early toggle-off / slam / snap /
			# belch / recall / spike / Post-B / kick / reel on 2nd press, then cooldown lockout on 3rd.
			var raw_toggle: Variant = game_root.call("debug_trigger_gear_ability")
			if not (raw_toggle is Dictionary) or not bool((raw_toggle as Dictionary).get("triggered", false)):
				_fail("Ability %d (%s) failed early toggle/slam/recall on 2nd [V] press" % [i, trig_name])
				ok = false
			var raw_retrig: Variant = game_root.call("debug_trigger_gear_ability")
			if raw_retrig is Dictionary and bool((raw_retrig as Dictionary).get("triggered", false)):
				_fail("Ability %d (%s) triggered a third time while on cooldown!" % [i, trig_name])
				ok = false
		else:
			# Verify cooldown blocks immediate double-fire.
			var raw_retrig: Variant = game_root.call("debug_trigger_gear_ability")
			if raw_retrig is Dictionary and bool((raw_retrig as Dictionary).get("triggered", false)):
				_fail("Ability %d (%s) triggered twice while on cooldown!" % [i, trig_name])
				ok = false

		# Step physics ticks and verify finite, bounded ferret position & velocity throughout.
		for tick in range(ABILITY_STEP_FRAMES):
			await physics_frame
			var fs: Dictionary = _get_ferret_state(game_root)
			var fpos: Vector3 = fs["pos"] as Vector3
			var fvel: Vector3 = fs["vel"] as Vector3
			if not _is_finite_vec3(fpos) or not _is_finite_vec3(fvel):
				_fail("Ability %d (%s) produced non-finite ferret state on tick %d (pos=%s vel=%s)" % [
					i, trig_name, tick, str(fpos), str(fvel),
				])
				ok = false
				break
			var spd: float = fvel.length()
			max_observed_speed = maxf(max_observed_speed, spd)
			if spd > MAX_SAFE_FERRET_SPEED_MPS:
				_fail("Ability %d (%s) exceeded safe ferret speed clamp: %.2f m/s" % [i, trig_name, spd])
				ok = false
				break

		triggered_count += 1

	# Clean up any residual Splatiens and verify world time scale is back to 1.0.
	game_root.call("debug_detonate_splatiens")
	var tc_end: Dictionary = _get_time_control_state(game_root)
	if absf(float(tc_end.get("world_time_scale", 0.0)) - 1.0) > 0.005:
		_fail("World time scale did not end at 1.0 after all %d abilities: %s" % [
			EXPECTED_WEARABLE_COUNT, str(tc_end),
		])
		ok = false

	if ok:
		_pass(
			"all_150_active_abilities",
			"triggered %d/%d abilities in live 3D island with cooldown lockouts and finite bounded motion (max_spd=%.1f m/s)" % [
				triggered_count, EXPECTED_WEARABLE_COUNT, max_observed_speed,
			]
		)


func _run_checks() -> void:
	var game_root: Node3D = MAIN_SCENE.instantiate() as Node3D
	if game_root == null:
		_fail("Failed to instantiate res://scenes/main.tscn as Node3D")
		quit(1)
		return
	root.add_child(game_root)

	await _step_frames(SETTLE_PHYSICS_FRAMES)

	await _check_wardrobe_open_and_starter_loadout(game_root)
	await _check_all_150_live_previews(game_root)
	await _check_slot_exclusivity_and_stat_multipliers(game_root)
	await _check_bullet_time_hero_mechanic(game_root)
	await _check_time_freeze_and_deferred_physics(game_root)
	await _check_splatien_sticky_octopuses(game_root)
	await _check_pack2_world_gizmos(game_root)
	await _check_pack3_world_gizmos(game_root)
	await _check_pack4_gizmos_deep(game_root)
	await _check_all_150_active_abilities_in_world(game_root)

	_finish(game_root)


func _finish(game_root: Node3D) -> void:
	game_root.call("debug_clear_input")
	game_root.call("debug_set_wardrobe_visible", false)
	game_root.queue_free()
	for _i in range(EXIT_DRAIN_FRAMES):
		await process_frame

	var orphans: int = int(Performance.get_monitor(Performance.OBJECT_ORPHAN_NODE_COUNT))
	if orphans != 0:
		_fail("Orphan nodes detected after teardown: %d" % orphans)

	if _failures.is_empty():
		print("PASS: test_wearables passed %d/%d checks with 0 orphan nodes" % [_checks_passed, _checks_passed])
		quit(0)
	else:
		push_error("test_wearables failed with %d error(s) (%d checks passed)" % [_failures.size(), _checks_passed])
		quit(1)
