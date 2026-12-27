## Headless Jolt physics & feel verification suite covering ferret locomotion/jump/air-flip/crouch-slide,
## prop pushing, 5-body ferret ragdoll bounds & recovery, baked prop PhysicsMaterial diversity,
## tether grab/throw, NPC 7-body articulated skinned ragdoll launch/anti-collapse/recovery,
## ferret bite-and-drag of standing & ragdolled people, and vehicle acceleration/braking/coasting
## with clean teardown and zero orphan nodes.
extends SceneTree

const MAIN_SCENE := preload("res://scenes/main.tscn")
const BEACH_BALL_SCENE := preload("res://scenes/props/prop_beach_ball.tscn")
const MARBLE_BUST_SCENE := preload("res://scenes/props/prop_marble_bust.tscn")
const SHOPPING_CART_SCENE := preload("res://scenes/props/prop_shopping_cart.tscn")

const SETTLE_PHYSICS_FRAMES: int = 16
const TELEPORT_SETTLE_FRAMES: int = 12
const EXIT_DRAIN_FRAMES: int = 4

const MIN_BEACH_BALL_BOUNCE: float = 0.60
const MAX_MARBLE_BUST_BOUNCE: float = 0.36
const MAX_CART_FRICTION: float = 0.25
const MIN_BUST_FRICTION: float = 0.45

const MIN_RUN_DISP_M: float = 1.2
const MAX_TUNED_SPRINT_SPEED_MPS: float = 28.0
const MAX_GROUNDED_UP_VEL_MPS: float = 0.05
const MAX_RIG_SYNC_DRIFT_M: float = 0.55
const MIN_JUMP_RISE_M: float = 0.45
const MIN_AIR_FLIP_RISE_M: float = 0.15
const MIN_CROUCH_SLIDE_SPEED_MPS: float = 7.0
const MIN_PROP_PUSH_DISP_M: float = 0.10
const MAX_RAGDOLL_SPEED_MPS: float = 42.5
const MAX_RAGDOLL_ANG_SPEED_RADPS: float = 20.0
const MIN_THROW_DISP_M: float = 0.80
const MIN_VEHICLE_ACCEL_DISP_M: float = 1.5
const MIN_VEHICLE_COAST_DISP_M: float = 0.25
const MIN_SCOOTER_HOP_RISE_M: float = 0.60
const MIN_BMX_BACKFLIP_PITCH_RAD: float = 0.50
const NPC_RAGDOLL_BODY_COUNT: int = 7
const NPC_RAGDOLL_MAX_SPEED_MPS: float = 40.5
const NPC_RAGDOLL_MAX_ANG_SPEED_RADPS: float = 16.5
const MIN_NPC_LAUNCH_DISP_M: float = 0.60
const MIN_NPC_HEAD_PELVIS_DIST_M: float = 0.40
const MAX_NPC_HEAD_PELVIS_DIST_M: float = 1.45
const MIN_NPC_HEAD_LEG_SPAN_M: float = 0.55
const MIN_NPC_SPINE_ALIGNMENT_DOT: float = -0.35
const MIN_NPC_DRAG_DISP_M: float = 2.0
const MAX_NPC_DRAG_TRAIL_DIST_M: float = 3.5
const MIN_NPC_THROW_DISP_M: float = 0.80
const MAX_NPC_RECOVERY_WAIT_FRAMES: int = 360
const SHOWCASE_PROMENADE_X_M: float = -377.5
const SHOWCASE_PROMENADE_Z_M: float = -96.5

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


func _get_ferret_state(game_root: Node3D) -> Dictionary:
	var raw: Variant = game_root.call("debug_ferret_state")
	if raw is Dictionary:
		return raw as Dictionary
	return {}


func _check_prop_material_diversity() -> void:
	var ball_node: Node = BEACH_BALL_SCENE.instantiate()
	var bust_node: Node = MARBLE_BUST_SCENE.instantiate()
	var cart_node: Node = SHOPPING_CART_SCENE.instantiate()
	var ball_rb: RigidBody3D = ball_node as RigidBody3D
	var bust_rb: RigidBody3D = bust_node as RigidBody3D
	var cart_rb: RigidBody3D = cart_node as RigidBody3D

	if ball_rb == null or bust_rb == null or cart_rb == null:
		_fail("Baked prop prefabs must have RigidBody3D roots (ball=%s bust=%s cart=%s)" % [
			ball_node.get_class(),
			bust_node.get_class(),
			cart_node.get_class(),
		])
	else:
		var ball_mat: PhysicsMaterial = ball_rb.physics_material_override
		var bust_mat: PhysicsMaterial = bust_rb.physics_material_override
		var cart_mat: PhysicsMaterial = cart_rb.physics_material_override
		if ball_mat == null or bust_mat == null or cart_mat == null:
			_fail("Baked prop prefabs missing PhysicsMaterial overrides (run --bake-world)")
		else:
			var ok: bool = true
			if ball_mat.bounce < MIN_BEACH_BALL_BOUNCE:
				_fail("BeachBall bounce too low: %.3f (expected >= %.2f)" % [ball_mat.bounce, MIN_BEACH_BALL_BOUNCE])
				ok = false
			if bust_mat.bounce > MAX_MARBLE_BUST_BOUNCE:
				_fail("MarbleBust bounce too high: %.3f (expected <= %.2f)" % [bust_mat.bounce, MAX_MARBLE_BUST_BOUNCE])
				ok = false
			if ball_mat.bounce <= bust_mat.bounce + 0.30:
				_fail("Expected clear bounce diversity: ball=%.3f bust=%.3f" % [ball_mat.bounce, bust_mat.bounce])
				ok = false
			if cart_mat.friction > MAX_CART_FRICTION:
				_fail("ShoppingCart friction too high: %.3f (expected <= %.2f)" % [cart_mat.friction, MAX_CART_FRICTION])
				ok = false
			if bust_mat.friction < MIN_BUST_FRICTION:
				_fail("MarbleBust friction too low: %.3f (expected >= %.2f)" % [bust_mat.friction, MIN_BUST_FRICTION])
				ok = false
			if ok:
				_pass(
					"prop_materials",
					"ball_bounce=%.2f bust_bounce=%.2f cart_fric=%.2f bust_fric=%.2f" % [
						ball_mat.bounce, bust_mat.bounce, cart_mat.friction, bust_mat.friction,
					]
				)

	if ball_node != null:
		ball_node.free()
	if bust_node != null:
		bust_node.free()
	if cart_node != null:
		cart_node.free()


func _check_ferret_interpolation_and_grounding(game_root: Node3D) -> void:
	var ok: bool = true
	if not physics_interpolation:
		_fail("SceneTree physics_interpolation is disabled (expected true in project.godot)")
		ok = false

	var body: CharacterBody3D = game_root.get_node_or_null("FerretPlayer") as CharacterBody3D
	if body == null:
		_fail("Missing FerretPlayer CharacterBody3D under FrizzyFoeGame")
		return
	var rig: Node3D = body.get_node_or_null("FerretRig") as Node3D
	if rig == null:
		_fail("Missing FerretRig Node3D under FerretPlayer")
		return

	if not rig.top_level:
		_fail("Expected FerretRig.top_level == true to prevent double interpolation")
		ok = false
	if rig.physics_interpolation_mode != Node.PHYSICS_INTERPOLATION_MODE_OFF:
		_fail("Expected FerretRig.physics_interpolation_mode == OFF, got %d" % rig.physics_interpolation_mode)
		ok = false

	game_root.call("teleport_to_landmark_slug", "apple_orchard_market")
	await _step_frames(TELEPORT_SETTLE_FRAMES)
	for _settle in range(16):
		if body.is_on_floor():
			break
		await physics_frame
	await process_frame

	var teleport_drift_m: float = rig.global_position.distance_to(body.global_position)
	if teleport_drift_m > MAX_RIG_SYNC_DRIFT_M:
		_fail("FerretRig drifted from FerretPlayer after teleport: %.3fm" % teleport_drift_m)
		ok = false

	# Sprint across apple_orchard_market checking for phantom upward vel.y spikes on ground & speed cap.
	game_root.call("debug_set_ferret_input", 0.0, 1.0, true, false, false, false)
	var max_grounded_vy: float = 0.0
	var max_hspeed: float = 0.0
	var max_rig_drift_m: float = 0.0
	var grounded_ticks: int = 0
	for _tick in range(20):
		await physics_frame
		var fs: Dictionary = _get_ferret_state(game_root)
		var v: Vector3 = fs["vel"] as Vector3
		var hspeed: float = Vector2(v.x, v.z).length()
		max_hspeed = maxf(max_hspeed, hspeed)
		if body.is_on_floor():
			grounded_ticks += 1
			max_grounded_vy = maxf(max_grounded_vy, v.y)
		await process_frame
		max_rig_drift_m = maxf(max_rig_drift_m, rig.global_position.distance_to(body.global_position))

	game_root.call("debug_clear_input")
	await _step_frames(4)

	if grounded_ticks < 18:
		_fail("Ferret lost ground unexpectedly during flat sprint interpolation check: grounded_ticks=%d/20" % grounded_ticks)
		ok = false
	if max_grounded_vy > MAX_GROUNDED_UP_VEL_MPS:
		_fail("Phantom upward vel.y while grounded during sprint: %.3f m/s" % max_grounded_vy)
		ok = false
	if max_hspeed > MAX_TUNED_SPRINT_SPEED_MPS + 0.5:
		_fail("Ferret sprint exceeded 80%% tuned speed cap: %.2f m/s" % max_hspeed)
		ok = false
	if max_rig_drift_m > MAX_RIG_SYNC_DRIFT_M:
		_fail("FerretRig drifted from FerretPlayer while sprinting: %.3fm" % max_rig_drift_m)
		ok = false

	if ok:
		_pass(
			"ferret_interpolation_and_grounding",
			"grounded_ticks=%d max_grounded_vy=%.3f m/s max_hspeed=%.2f m/s max_rig_drift=%.3fm" % [
				grounded_ticks, max_grounded_vy, max_hspeed, max_rig_drift_m,
			]
		)


func _check_ferret_locomotion_and_jump(game_root: Node3D) -> void:
	game_root.call("teleport_to_landmark_slug", "apple_orchard_market")
	await _step_frames(TELEPORT_SETTLE_FRAMES)

	var s0: Dictionary = _get_ferret_state(game_root)
	var p0: Vector3 = s0["pos"] as Vector3
	if not _is_finite_vec3(p0):
		_fail("Ferret start pos is non-finite: %s" % str(p0))
		return

	# Sprint forward along +Z to build speed cleanly (20 ticks clears before OrchardTrickScooter at ~9.8m).
	game_root.call("debug_set_ferret_input", 0.0, 1.0, true, false, false, false)
	await _step_frames(20)
	var s_run: Dictionary = _get_ferret_state(game_root)
	var p_run: Vector3 = s_run["pos"] as Vector3
	var v_run: Vector3 = s_run["vel"] as Vector3
	var run_disp_m: float = Vector2(p_run.x - p0.x, p_run.z - p0.z).length()
	var run_speed_mps: float = Vector2(v_run.x, v_run.z).length()
	if run_disp_m < MIN_RUN_DISP_M or not _is_finite_vec3(p_run):
		_fail("Ferret sprint failed: disp=%.2fm speed=%.2f m/s" % [run_disp_m, run_speed_mps])
		game_root.call("debug_clear_input")
		return

	# Crouch-slide check while already moving fast.
	game_root.call("debug_set_ferret_input", 0.0, 1.0, false, false, false, true)
	await _step_frames(6)
	var s_slide: Dictionary = _get_ferret_state(game_root)
	var v_slide: Vector3 = s_slide["vel"] as Vector3
	var slide_speed_mps: float = Vector2(v_slide.x, v_slide.z).length()
	if slide_speed_mps < MIN_CROUCH_SLIDE_SPEED_MPS or not _is_finite_vec3(v_slide):
		_fail("Ferret crouch-slide lost speed unexpectedly: %.2f m/s" % slide_speed_mps)

	# Jump check from moving state (hold space briefly for full height).
	var y_before_jump: float = (s_slide["pos"] as Vector3).y
	game_root.call("debug_set_ferret_input", 0.0, 1.0, true, true, true, false)
	await _step_frames(1)
	game_root.call("debug_set_ferret_input", 0.0, 1.0, true, false, true, false)
	await _step_frames(10)
	var s_jump: Dictionary = _get_ferret_state(game_root)
	var y_jump: float = (s_jump["pos"] as Vector3).y
	var jump_rise_m: float = y_jump - y_before_jump

	# Air-flip double jump check while airborne.
	var vy_before_flip: float = (s_jump["vel"] as Vector3).y
	game_root.call("debug_set_ferret_input", 0.0, 1.0, true, true, true, false)
	await _step_frames(1)
	game_root.call("debug_set_ferret_input", 0.0, 1.0, true, false, true, false)
	await _step_frames(4)
	var s_flip: Dictionary = _get_ferret_state(game_root)
	var y_flip: float = (s_flip["pos"] as Vector3).y
	var vy_after_flip: float = (s_flip["vel"] as Vector3).y
	var flip_gain: float = maxf(y_flip - y_jump, vy_after_flip - vy_before_flip)

	game_root.call("debug_clear_input")
	await _step_frames(20)

	if jump_rise_m < MIN_JUMP_RISE_M:
		_fail("Ferret jump rise too small: %.2fm (expected >= %.2fm)" % [jump_rise_m, MIN_JUMP_RISE_M])
	elif flip_gain < MIN_AIR_FLIP_RISE_M:
		_fail("Ferret air-flip impulse did not boost ascent: y_delta=%.2fm vy_delta=%.2f" % [y_flip - y_jump, vy_after_flip - vy_before_flip])
	else:
		_pass(
			"ferret_locomotion",
			"run=%.2fm (%.1f m/s) slide=%.1f m/s jump=+%.2fm flip_gain=%.2f" % [
				run_disp_m, run_speed_mps, slide_speed_mps, jump_rise_m, flip_gain,
			]
		)


func _check_ferret_prop_push(game_root: Node3D) -> void:
	game_root.call("teleport_to_landmark_slug", "apple_orchard_market")
	await _step_frames(TELEPORT_SETTLE_FRAMES)

	var test_prop: RigidBody3D = BEACH_BALL_SCENE.instantiate() as RigidBody3D
	if test_prop == null:
		_fail("Failed to instantiate prop_beach_ball.tscn for push test")
		return
	test_prop.name = "TestPushBall"
	game_root.add_child(test_prop)

	var fstate: Dictionary = _get_ferret_state(game_root)
	var fpos: Vector3 = fstate["pos"] as Vector3
	var start_ball_pos: Vector3 = fpos + Vector3(0.0, 0.35, 1.35)
	test_prop.global_position = start_ball_pos
	test_prop.linear_velocity = Vector3.ZERO
	test_prop.angular_velocity = Vector3.ZERO
	await _step_frames(4)
	var settled_pos: Vector3 = test_prop.global_position

	# Sprint straight into the beach ball along +Z.
	game_root.call("debug_set_ferret_input", 0.0, 1.0, true, false, false, false)
	await _step_frames(22)
	game_root.call("debug_clear_input")
	await _step_frames(6)

	var end_ball_pos: Vector3 = test_prop.global_position
	var disp_m: float = settled_pos.distance_to(end_ball_pos)
	var ok: bool = true
	if not _is_finite_vec3(end_ball_pos):
		_fail("Pushed prop reached non-finite position: %s" % str(end_ball_pos))
		ok = false
	elif disp_m < MIN_PROP_PUSH_DISP_M:
		_fail("Ferret move_and_slide failed to push BeachBall: disp=%.3fm" % disp_m)
		ok = false
	else:
		_pass("prop_push", "BeachBall pushed %.2fm by sprinting ferret" % disp_m)

	test_prop.queue_free()
	await _step_frames(2)


func _check_ferret_ragdoll_bounds_and_recovery(game_root: Node3D) -> void:
	game_root.call("teleport_to_landmark_slug", "apple_orchard_market")
	await _step_frames(TELEPORT_SETTLE_FRAMES)

	# Deliberately request an extreme launch velocity (65 m/s) to verify clamping!
	game_root.call("debug_enter_ferret_ragdoll", 45.0, 35.0, 30.0)
	await _step_frames(1)

	var ragdoll_root: Node3D = game_root.get_node_or_null("FerretRagdoll") as Node3D
	if ragdoll_root == null:
		_fail("Missing FerretRagdoll node under FrizzyFoeGame")
		return

	var bodies: Array[RigidBody3D] = []
	for child in ragdoll_root.get_children():
		if child is RigidBody3D:
			bodies.append(child as RigidBody3D)

	if bodies.size() != 5:
		_fail("Expected 5 RigidBody3D bodies in FerretRagdoll, found %d" % bodies.size())
		return

	var max_lin_speed: float = 0.0
	var max_ang_speed: float = 0.0
	var valid: bool = true
	for _tick in range(18):
		await physics_frame
		for rb in bodies:
			var p: Vector3 = rb.global_position
			var lv: Vector3 = rb.linear_velocity
			var av: Vector3 = rb.angular_velocity
			if not _is_finite_vec3(p) or not _is_finite_vec3(lv) or not _is_finite_vec3(av):
				_fail("FerretRagdoll %s has non-finite transform/velocity" % rb.name)
				valid = false
				break
			max_lin_speed = maxf(max_lin_speed, lv.length())
			max_ang_speed = maxf(max_ang_speed, av.length())
		if not valid:
			break

	var st_rag: Dictionary = _get_ferret_state(game_root)
	if not bool(st_rag.get("is_ragdolled", false)):
		_fail("Ferret did not remain in ragdoll mode after entry")
		valid = false

	game_root.call("debug_recover_ferret_ragdoll")
	await _step_frames(6)
	var st_rec: Dictionary = _get_ferret_state(game_root)
	if bool(st_rec.get("is_ragdolled", true)):
		_fail("Ferret failed to recover from ragdoll")
		valid = false
	elif not _is_finite_vec3(st_rec["pos"] as Vector3) or not _is_finite_vec3(st_rec["vel"] as Vector3):
		_fail("Ferret has non-finite state after ragdoll recovery")
		valid = false

	if max_lin_speed > MAX_RAGDOLL_SPEED_MPS:
		_fail("Ferret ragdoll linear speed exceeded clamp: %.2f m/s" % max_lin_speed)
		valid = false
	if max_ang_speed > MAX_RAGDOLL_ANG_SPEED_RADPS:
		_fail("Ferret ragdoll angular speed exceeded clamp: %.2f rad/s" % max_ang_speed)
		valid = false

	if valid:
		_pass(
			"ferret_ragdoll",
			"5 bodies bounded (max_lin=%.1f m/s, max_ang=%.1f rad/s) and recovered cleanly" % [
				max_lin_speed, max_ang_speed,
			]
		)


func _check_prop_tether_grab_and_throw(game_root: Node3D) -> void:
	game_root.call("teleport_to_landmark_slug", "apple_orchard_market")
	await _step_frames(TELEPORT_SETTLE_FRAMES)

	var near_prop: RigidBody3D = game_root.call("debug_grab_nearest_prop", 14.0) as RigidBody3D
	if near_prop == null:
		_fail("Could not find a live RigidBody3D prop near apple_orchard_market to test tether grab/throw")
		return

	var st_grab: Dictionary = _get_ferret_state(game_root)
	if int(st_grab.get("grabbed_prop_idx", -1)) < 0:
		_fail("debug_grab_nearest_prop returned node but grabbed_prop_idx is unset")
		return

	# Walk forward slightly while holding prop so tether pulls it smoothly.
	var p_before_pull: Vector3 = near_prop.global_position
	game_root.call("debug_set_ferret_input", 0.0, 1.0, false, false, false, false)
	await _step_frames(18)
	game_root.call("debug_clear_input")
	var p_after_pull: Vector3 = near_prop.global_position
	if not _is_finite_vec3(p_after_pull):
		_fail("Tethered prop position went non-finite")
		return

	# Yeet via canonical trigger_attack!
	game_root.call("debug_trigger_attack")
	await _step_frames(18)
	var st_post: Dictionary = _get_ferret_state(game_root)
	var p_after_throw: Vector3 = near_prop.global_position
	var throw_disp_m: float = p_after_pull.distance_to(p_after_throw)
	var pull_disp_m: float = p_before_pull.distance_to(p_after_pull)

	if int(st_post.get("grabbed_prop_idx", -1)) >= 0:
		_fail("grabbed_prop_idx was not cleared after throwing prop")
	elif not _is_finite_vec3(p_after_throw) or throw_disp_m < MIN_THROW_DISP_M:
		_fail("Thrown prop did not travel cleanly (pull=%.2fm throw=%.2fm pos=%s)" % [
			pull_disp_m, throw_disp_m, str(p_after_throw),
		])
	else:
		_pass("prop_tether_throw", "pull=%.2fm throw=%.2fm" % [pull_disp_m, throw_disp_m])


func _get_npc_state(game_root: Node3D, npc_id: int) -> Dictionary:
	var raw: Variant = game_root.call("debug_npc_state", npc_id)
	if raw is Dictionary:
		return raw as Dictionary
	return {}


func _count_mesh_instances_recursive(node: Node) -> int:
	var count: int = 1 if (node is MeshInstance3D) else 0
	for child in node.get_children():
		count += _count_mesh_instances_recursive(child)
	return count


func _find_active_human_ragdoll_rig(game_root: Node3D) -> Node3D:
	var npcs_root: Node3D = game_root.get_node_or_null("ChaosNpcs") as Node3D
	if npcs_root == null:
		return null
	for child in npcs_root.get_children():
		if child is Node3D and String(child.name).begins_with("NpcRagdollRig") and (child as Node3D).visible:
			return child as Node3D
	return null


func _collect_rig_bodies(rig: Node3D) -> Array[RigidBody3D]:
	var bodies: Array[RigidBody3D] = []
	for child in rig.get_children():
		if child is RigidBody3D:
			bodies.append(child as RigidBody3D)
	return bodies


func _check_ragdoll_anti_collapse_pose(bodies: Array[RigidBody3D], label: String) -> bool:
	# Canonical 7-body order: 0=Pelvis, 1=Torso, 2=Head, 3=ArmL, 4=ArmR, 5=LegL, 6=LegR.
	if bodies.size() != NPC_RAGDOLL_BODY_COUNT:
		_fail("%s: expected %d ragdoll bodies, found %d" % [label, NPC_RAGDOLL_BODY_COUNT, bodies.size()])
		return false
	var pelvis_p: Vector3 = bodies[0].global_position
	var torso_p: Vector3 = bodies[1].global_position
	var head_p: Vector3 = bodies[2].global_position
	var leg_l_p: Vector3 = bodies[5].global_position
	var leg_r_p: Vector3 = bodies[6].global_position

	var head_pelvis_m: float = head_p.distance_to(pelvis_p)
	if head_pelvis_m < MIN_NPC_HEAD_PELVIS_DIST_M or head_pelvis_m > MAX_NPC_HEAD_PELVIS_DIST_M:
		_fail("%s: collapsed/stretched head-to-pelvis distance %.2fm (expected %.2f..%.2fm)" % [
			label, head_pelvis_m, MIN_NPC_HEAD_PELVIS_DIST_M, MAX_NPC_HEAD_PELVIS_DIST_M,
		])
		return false

	var head_leg_span_m: float = 0.5 * (head_p.distance_to(leg_l_p) + head_p.distance_to(leg_r_p))
	if head_leg_span_m < MIN_NPC_HEAD_LEG_SPAN_M:
		_fail("%s: ragdoll curled into a ball/circle (head-to-legs span=%.2fm < %.2fm)" % [
			label, head_leg_span_m, MIN_NPC_HEAD_LEG_SPAN_M,
		])
		return false

	var lower_spine: Vector3 = torso_p - pelvis_p
	var upper_spine: Vector3 = head_p - torso_p
	if lower_spine.length() > 0.05 and upper_spine.length() > 0.05:
		var spine_dot: float = lower_spine.normalized().dot(upper_spine.normalized())
		if spine_dot < MIN_NPC_SPINE_ALIGNMENT_DOT:
			_fail("%s: ragdoll spine folded onto itself (dot=%.2f < %.2f)" % [
				label, spine_dot, MIN_NPC_SPINE_ALIGNMENT_DOT,
			])
			return false
	return true


func _check_npc_ragdoll_coordinated_launch_and_recovery(game_root: Node3D) -> void:
	game_root.call("teleport_to_landmark_slug", "city_art_museum")
	await _step_frames(TELEPORT_SETTLE_FRAMES)

	var launched: bool = bool(game_root.call("debug_trigger_nearest_npc_ragdoll", 35.0, 18.0))
	if not launched:
		_fail("Failed to launch any landmark NPC near city_art_museum into ragdoll")
		return

	await _step_frames(1)

	var active_rig: Node3D = _find_active_human_ragdoll_rig(game_root)
	if active_rig == null:
		_fail("No visible NpcRagdollRig found after launching NPC")
		return

	var proxy_meshes: int = _count_mesh_instances_recursive(active_rig)
	if proxy_meshes != 0:
		_fail("NpcRagdollRig must have 0 sphere/proxy MeshInstance3D children (found %d)" % proxy_meshes)
		return

	var bodies: Array[RigidBody3D] = _collect_rig_bodies(active_rig)
	if bodies.size() != NPC_RAGDOLL_BODY_COUNT:
		_fail("Expected %d bodies in NpcRagdollRig, found %d" % [NPC_RAGDOLL_BODY_COUNT, bodies.size()])
		return

	var start_positions: Array[Vector3] = []
	for rb in bodies:
		start_positions.append(rb.global_position)

	# Check coordinated launch motion and non-circular/anti-collapse pose over 90 physics ticks (1.5 s).
	var min_disp_m: float = 9999.0
	var max_disp_m: float = 0.0
	var max_spread_m: float = 0.0
	var max_lin_speed: float = 0.0
	var max_ang_speed: float = 0.0
	var max_ang_body: String = ""
	var max_ang_tick: int = -1
	var ok: bool = true

	for tick in range(90):
		await physics_frame
		if not active_rig.visible:
			break
		var pelvis_pos: Vector3 = bodies[0].global_position
		for i in range(bodies.size()):
			var rb: RigidBody3D = bodies[i]
			var end_p: Vector3 = rb.global_position
			var lv: Vector3 = rb.linear_velocity
			var av: Vector3 = rb.angular_velocity
			if not _is_finite_vec3(end_p) or not _is_finite_vec3(lv) or not _is_finite_vec3(av):
				_fail("NPC ragdoll body %s became non-finite on tick %d" % [rb.name, tick])
				ok = false
				break
			max_lin_speed = maxf(max_lin_speed, lv.length())
			if av.length() > max_ang_speed:
				max_ang_speed = av.length()
				max_ang_body = String(rb.name)
				max_ang_tick = tick
			max_spread_m = maxf(max_spread_m, pelvis_pos.distance_to(end_p))
			if tick == 13:
				var d: float = start_positions[i].distance_to(end_p)
				min_disp_m = minf(min_disp_m, d)
				max_disp_m = maxf(max_disp_m, d)
		if not ok:
			break
		if tick == 13 or tick == 45 or tick == 89:
			if not _check_ragdoll_anti_collapse_pose(bodies, "npc_launch_tick_%d" % tick):
				ok = false
				break

	if ok and min_disp_m < MIN_NPC_LAUNCH_DISP_M:
		_fail("NPC 7-body launch lacked coordinated motion: min_disp=%.2fm max_disp=%.2fm" % [min_disp_m, max_disp_m])
		ok = false
	if ok and max_spread_m > 3.5:
		_fail("NPC 7-body ragdoll stretched/exploded: max_spread=%.2fm" % max_spread_m)
		ok = false
	if ok and max_lin_speed > NPC_RAGDOLL_MAX_SPEED_MPS:
		_fail("NPC ragdoll linear speed exceeded clamp: %.2f m/s" % max_lin_speed)
		ok = false
	if ok and max_ang_speed > NPC_RAGDOLL_MAX_ANG_SPEED_RADPS:
		_fail("NPC ragdoll angular speed exceeded clamp: %.2f rad/s (body=%s tick=%d)" % [
			max_ang_speed, max_ang_body, max_ang_tick,
		])
		ok = false

	# Wait for smart grounded recovery (must settle and hide rig cleanly).
	var recovered: bool = not active_rig.visible
	var waited_frames: int = 0
	for frame in range(MAX_NPC_RECOVERY_WAIT_FRAMES):
		if recovered:
			break
		await physics_frame
		waited_frames = frame + 1
		if not active_rig.visible:
			recovered = true
			break

	if not recovered:
		_fail("NPC ragdoll rig did not recover within %d physics frames" % MAX_NPC_RECOVERY_WAIT_FRAMES)
		ok = false

	if ok:
		_pass(
			"npc_ragdoll",
			"7 bodies (0 spheres) launched cleanly (min=%.2fm max=%.2fm spread=%.2fm lin=%.1f ang=%.1f), non-collapsed, recovered in %d ticks" % [
				min_disp_m, max_disp_m, max_spread_m, max_lin_speed, max_ang_speed, waited_frames,
			]
		)


func _check_bite_and_drag_person(game_root: Node3D) -> void:
	# Stage right at the 30-person Showcase Promenade (flat meadow, standing humans, zero props).
	game_root.call("debug_teleport_to_xz", SHOWCASE_PROMENADE_X_M, SHOWCASE_PROMENADE_Z_M)
	await _step_frames(TELEPORT_SETTLE_FRAMES)

	var npc_id: int = int(game_root.call("debug_teleport_near_biteable_npc", 30.0, 0.85))
	if npc_id < 0:
		_fail("Failed to find a standing person near Showcase Promenade for bite-and-drag test")
		return
	await _step_frames(4)

	var pre_npc: Dictionary = _get_npc_state(game_root, npc_id)
	if not bool(pre_npc.get("exists", false)):
		_fail("Target standing person %d vanished before bite" % npc_id)
		return
	if bool(pre_npc.get("is_ragdolled", true)):
		_fail("Expected target person %d to start standing before bite" % npc_id)
		return
	if not bool(pre_npc.get("visual_visible", false)):
		_fail("Target standing person %d visual mesh was not visible" % npc_id)
		return
	var start_npc_pos: Vector3 = pre_npc["pos"] as Vector3

	# Part A: Bite standing person via canonical [E] interact -> instant ragdoll + latch!
	game_root.call("debug_trigger_interact")
	await _step_frames(2)

	var st_bit: Dictionary = _get_ferret_state(game_root)
	var npc_bit: Dictionary = _get_npc_state(game_root, npc_id)
	if int(st_bit.get("grabbed_npc_id", -1)) != npc_id:
		_fail("Biting standing person %d via [E] failed to latch (grabbed_npc_id=%d)" % [
			npc_id, int(st_bit.get("grabbed_npc_id", -1)),
		])
		return
	if not bool(npc_bit.get("is_ragdolled", false)):
		_fail("Biting standing person %d did not transition them to ragdoll" % npc_id)
		return
	if not bool(npc_bit.get("visual_visible", false)):
		_fail("Bitten person %d sculpted mesh became hidden (turned into spheres?)" % npc_id)
		return

	var active_rig: Node3D = _find_active_human_ragdoll_rig(game_root)
	if active_rig == null:
		_fail("Missing active NpcRagdollRig while dragging bitten person (id=%d label=%s is_chicken=%s)" % [
			npc_id, String(npc_bit.get("label", "?")), str(npc_bit.get("is_chicken", false)),
		])
		return
	var proxy_meshes: int = _count_mesh_instances_recursive(active_rig)
	if proxy_meshes != 0:
		_fail("Dragged NpcRagdollRig contains %d sphere/proxy MeshInstance3D nodes" % proxy_meshes)
		return
	var bodies: Array[RigidBody3D] = _collect_rig_bodies(active_rig)
	if bodies.size() != NPC_RAGDOLL_BODY_COUNT:
		_fail("Dragged NpcRagdollRig has %d bodies (expected %d)" % [bodies.size(), NPC_RAGDOLL_BODY_COUNT])
		return

	# Drag across the meadow (walk + turn) and verify smooth, bounded, non-collapsed drag!
	var ok: bool = true
	var max_lin_speed: float = 0.0
	var max_ang_speed: float = 0.0
	for tick in range(70):
		if tick < 45:
			game_root.call("debug_set_ferret_input", 0.0, 1.0, false, false, false, false)
		else:
			game_root.call("debug_set_ferret_input", 1.0, 0.4, true, false, false, false)
		await physics_frame
		var fs: Dictionary = _get_ferret_state(game_root)
		if int(fs.get("grabbed_npc_id", -1)) != npc_id:
			_fail("Lost bite grip on person %d unexpectedly during drag on tick %d" % [npc_id, tick])
			ok = false
			break
		for rb in bodies:
			var p: Vector3 = rb.global_position
			var lv: Vector3 = rb.linear_velocity
			var av: Vector3 = rb.angular_velocity
			if not _is_finite_vec3(p) or not _is_finite_vec3(lv) or not _is_finite_vec3(av):
				_fail("Dragged person body %s went non-finite on tick %d" % [rb.name, tick])
				ok = false
				break
			max_lin_speed = maxf(max_lin_speed, lv.length())
			max_ang_speed = maxf(max_ang_speed, av.length())
		if not ok:
			break
		if tick == 30 or tick == 69:
			if not _check_ragdoll_anti_collapse_pose(bodies, "npc_drag_tick_%d" % tick):
				ok = false
				break

	game_root.call("debug_clear_input")
	if not ok:
		return

	var st_dragged: Dictionary = _get_ferret_state(game_root)
	var npc_dragged: Dictionary = _get_npc_state(game_root, npc_id)
	var fpos_dragged: Vector3 = st_dragged["pos"] as Vector3
	var npos_dragged: Vector3 = npc_dragged["pos"] as Vector3
	var drag_disp_m: float = Vector2(npos_dragged.x - start_npc_pos.x, npos_dragged.z - start_npc_pos.z).length()
	var trail_dist_m: float = Vector2(npos_dragged.x - fpos_dragged.x, npos_dragged.z - fpos_dragged.z).length()

	if drag_disp_m < MIN_NPC_DRAG_DISP_M:
		_fail("Bitten person was not dragged cleanly: disp=%.2fm (expected >= %.2fm)" % [drag_disp_m, MIN_NPC_DRAG_DISP_M])
		return
	if trail_dist_m > MAX_NPC_DRAG_TRAIL_DIST_M:
		_fail("Dragged person lagged too far behind ferret: dist=%.2fm (expected <= %.2fm)" % [trail_dist_m, MAX_NPC_DRAG_TRAIL_DIST_M])
		return
	if max_lin_speed > NPC_RAGDOLL_MAX_SPEED_MPS or max_ang_speed > NPC_RAGDOLL_MAX_ANG_SPEED_RADPS:
		_fail("Dragged person velocities spiked (lin=%.1f ang=%.1f)" % [max_lin_speed, max_ang_speed])
		return
	if not bool(npc_dragged.get("visual_visible", false)):
		_fail("Dragged person visual mesh disappeared mid-drag")
		return

	# Clean release via [E]
	game_root.call("debug_trigger_interact")
	await _step_frames(6)
	var st_rel: Dictionary = _get_ferret_state(game_root)
	var npc_rel: Dictionary = _get_npc_state(game_root, npc_id)
	if int(st_rel.get("grabbed_npc_id", -1)) != -1:
		_fail("Pressing [E] while dragging person failed to release (grabbed_npc_id=%d)" % int(st_rel.get("grabbed_npc_id", -1)))
		return
	if not bool(npc_rel.get("is_ragdolled", false)):
		_fail("Released person snapped upright immediately instead of settling as ragdoll")
		return

	# Part B: Re-bite the ALREADY-RAGDOLLED person -> drag briefly -> Yeet via [F]!
	game_root.call("debug_trigger_interact")
	await _step_frames(2)
	var st_rebit: Dictionary = _get_ferret_state(game_root)
	var rebit_id: int = int(st_rebit.get("grabbed_npc_id", -1))
	if rebit_id < 0:
		_fail("Failed to re-bite already-ragdolled person via [E]")
		return

	var pos_before_throw_drag: Vector3 = (_get_npc_state(game_root, rebit_id))["pos"] as Vector3
	game_root.call("debug_set_ferret_input", -1.0, 0.0, false, false, false, false)
	await _step_frames(18)
	game_root.call("debug_clear_input")
	var pos_before_throw: Vector3 = (_get_npc_state(game_root, rebit_id))["pos"] as Vector3

	game_root.call("debug_trigger_attack")
	await _step_frames(18)
	var st_thrown: Dictionary = _get_ferret_state(game_root)
	var npc_thrown: Dictionary = _get_npc_state(game_root, rebit_id)
	var pos_after_throw: Vector3 = npc_thrown["pos"] as Vector3
	var throw_disp_m: float = pos_before_throw.distance_to(pos_after_throw)
	if int(st_thrown.get("grabbed_npc_id", -1)) != -1:
		_fail("grabbed_npc_id was not cleared after throwing dragged person")
		return
	if not _is_finite_vec3(pos_after_throw) or throw_disp_m < MIN_NPC_THROW_DISP_M:
		_fail("Thrown person did not travel cleanly (disp=%.2fm, regrab_drag=%.2fm)" % [
			throw_disp_m, pos_before_throw_drag.distance_to(pos_before_throw),
		])
		return

	_pass(
		"person_bite_and_drag",
		"standing->ragdoll drag=%.2fm (trail=%.2fm lin=%.1f ang=%.1f), clean release, re-bite ragdoll & yeet=%.2fm" % [
			drag_disp_m, trail_dist_m, max_lin_speed, max_ang_speed, throw_disp_m,
		]
	)


func _check_vehicle_drive_brake_coast(game_root: Node3D) -> void:
	game_root.call("teleport_to_landmark_slug", "apple_orchard_market")
	await _step_frames(TELEPORT_SETTLE_FRAMES)

	var mounted: bool = bool(game_root.call("debug_mount_nearest_vehicle", 45.0))
	if not mounted:
		_fail("Failed to mount any rideable vehicle near apple_orchard_market")
		return

	await _step_frames(3)
	var s0: Dictionary = _get_ferret_state(game_root)
	var p0: Vector3 = s0["pos"] as Vector3

	# Accelerate forward.
	game_root.call("debug_set_vehicle_input", 1.0, 0.0, false)
	await _step_frames(40)
	var s_accel: Dictionary = _get_ferret_state(game_root)
	var p_accel: Vector3 = s_accel["pos"] as Vector3
	var accel_speed: float = (s_accel["vel"] as Vector3).length()
	var accel_disp_m: float = Vector2(p_accel.x - p0.x, p_accel.z - p0.z).length()

	# Coast (neutral throttle) — should keep rolling forward smoothly!
	game_root.call("debug_set_vehicle_input", 0.0, 0.0, false)
	await _step_frames(18)
	var s_coast: Dictionary = _get_ferret_state(game_root)
	var p_coast: Vector3 = s_coast["pos"] as Vector3
	var coast_speed: float = (s_coast["vel"] as Vector3).length()
	var coast_disp_m: float = Vector2(p_coast.x - p_accel.x, p_coast.z - p_accel.z).length()

	# Brake (reverse input) — should decelerate strongly compared to coasting.
	game_root.call("debug_set_vehicle_input", -1.0, 0.0, false)
	await _step_frames(14)
	var s_brake: Dictionary = _get_ferret_state(game_root)
	var p_brake: Vector3 = s_brake["pos"] as Vector3
	var brake_speed: float = (s_brake["vel"] as Vector3).length()
	var forward_dir: Vector3 = Vector3(p_accel.x - p0.x, 0.0, p_accel.z - p0.z).normalized()
	var coast_fwd_speed: float = (s_coast["vel"] as Vector3).dot(forward_dir)
	var brake_fwd_speed: float = (s_brake["vel"] as Vector3).dot(forward_dir)

	# Dismount cleanly (checks dismount momentum pop!).
	game_root.call("debug_clear_input")
	game_root.call("debug_trigger_interact")
	await _step_frames(4)
	var s_dismount: Dictionary = _get_ferret_state(game_root)
	var mounted_after: int = int(s_dismount.get("mounted_vehicle_idx", -1))

	var ok: bool = true
	if not _is_finite_vec3(p_accel) or not _is_finite_vec3(p_coast) or not _is_finite_vec3(p_brake):
		_fail("Vehicle produced non-finite coordinates during drive/coast/brake test")
		ok = false
	if accel_disp_m < MIN_VEHICLE_ACCEL_DISP_M:
		_fail("Vehicle acceleration displacement too small: %.2fm" % accel_disp_m)
		ok = false
	if coast_disp_m < MIN_VEHICLE_COAST_DISP_M:
		_fail("Vehicle did not coast forward after throttle release: %.2fm" % coast_disp_m)
		ok = false
	if brake_fwd_speed >= coast_fwd_speed - 1.5:
		_fail("Vehicle braking did not decelerate forward speed (coast_fwd=%.2f brake_fwd=%.2f)" % [
			coast_fwd_speed, brake_fwd_speed,
		])
		ok = false
	if mounted_after >= 0:
		_fail("Ferret remained mounted after dismount interact")
		ok = false
	if ok:
		_pass(
			"vehicle_driving",
			"accel=%.2fm (%.1f m/s) coast=%.2fm (%.1f m/s) brake_fwd=%.1f m/s (raw=%.1f) dismounted_vel=%s" % [
				accel_disp_m, accel_speed, coast_disp_m, coast_speed, brake_fwd_speed, brake_speed, str(s_dismount["vel"]),
			]
		)


func _get_vehicle_state(game_root: Node3D) -> Dictionary:
	var raw: Variant = game_root.call("debug_vehicle_state")
	if raw is Dictionary:
		return raw as Dictionary
	return {}


func _verify_solid_vehicle_body(node: Node, label: String) -> bool:
	if node == null:
		_fail("Missing vehicle node: %s" % label)
		return false
	if not (node is AnimatableBody3D):
		_fail("Vehicle %s is %s (expected AnimatableBody3D)" % [label, node.get_class()])
		return false
	var body: AnimatableBody3D = node as AnimatableBody3D
	if body.collision_layer == 0:
		_fail("Vehicle %s has zero collision_layer" % label)
		return false
	var col: CollisionShape3D = body.get_node_or_null("Collider") as CollisionShape3D
	if col == null or col.shape == null:
		_fail("Vehicle %s missing valid CollisionShape3D Collider" % label)
		return false
	return true


func _check_vehicle_collisions(game_root: Node3D) -> void:
	game_root.call("teleport_to_landmark_slug", "apple_orchard_market")
	await _step_frames(TELEPORT_SETTLE_FRAMES)

	var vehicles_root: Node3D = game_root.get_node_or_null("Vehicles") as Node3D
	if vehicles_root == null:
		_fail("Missing Vehicles container node")
		return

	var showcase_count: int = 0
	var traffic_count: int = 0
	var train_body_count: int = 0
	var trick_body_count: int = 0
	var ok: bool = true
	var truck: AnimatableBody3D = null

	for child in vehicles_root.get_children():
		var cname: String = String(child.name)
		if cname.begins_with("Showcase_"):
			showcase_count += 1
			if not _verify_solid_vehicle_body(child, cname):
				ok = false
			if cname == "Showcase_garbage_truck":
				truck = child as AnimatableBody3D
		elif cname.begins_with("Traffic_"):
			traffic_count += 1
			if not _verify_solid_vehicle_body(child, cname):
				ok = false
		elif cname.begins_with("Train_"):
			if cname.contains("_PassengerCar_"):
				train_body_count += 1
				if not _verify_solid_vehicle_body(child, cname):
					ok = false
			else:
				for tchild in child.get_children():
					var tname: String = String(tchild.name)
					if tname == "Locomotive" or tname.begins_with("PassengerCar_"):
						train_body_count += 1
						if not _verify_solid_vehicle_body(tchild, "%s/%s" % [cname, tname]):
							ok = false
		elif cname == "OrchardTrickScooter" or cname == "OrchardBmxBike" or cname == "SkateParkTrickScooter" or cname == "SkateParkBmxBike":
			trick_body_count += 1
			if not _verify_solid_vehicle_body(child, cname):
				ok = false

	if showcase_count < 12:
		_fail("Expected 12 showcase vehicles, found %d" % showcase_count)
		ok = false
	if train_body_count < 6:
		_fail("Expected >= 6 train AnimatableBody3D cars/locos across 2 trains, found %d" % train_body_count)
		ok = false
	if trick_body_count < 4:
		_fail("Expected 4 trick ride AnimatableBody3D nodes (2 Orchard + 2 Skate Park), found %d" % trick_body_count)
		ok = false
	if truck == null:
		_fail("Could not locate Showcase_garbage_truck for collision tests")
		return

	# Drop a dynamic BeachBall directly onto the parked Garbage Truck roof and verify it stays elevated.
	var roof_ball: RigidBody3D = BEACH_BALL_SCENE.instantiate() as RigidBody3D
	if roof_ball == null:
		_fail("Failed to instantiate prop_beach_ball.tscn for roof collision test")
		return
	roof_ball.name = "TestRoofDropBall"
	game_root.add_child(roof_ball)
	var truck_pos: Vector3 = truck.global_position
	roof_ball.global_position = truck_pos + Vector3(0.0, 4.2, 0.0)
	roof_ball.linear_velocity = Vector3.ZERO
	roof_ball.angular_velocity = Vector3.ZERO
	await _step_frames(60)
	var ball_y_rel: float = roof_ball.global_position.y - truck_pos.y
	if not _is_finite_vec3(roof_ball.global_position) or ball_y_rel < 2.2:
		_fail("Dropped ball fell through Showcase_garbage_truck (rel_y=%.2fm, expected >= 2.2m)" % ball_y_rel)
		ok = false
	roof_ball.queue_free()
	await _step_frames(2)

	# Sprint ferret straight into the side of Showcase_garbage_truck (yaw ~ 1.65 -> side faces world Z).
	game_root.call("debug_teleport_to_xz", truck_pos.x, truck_pos.z + 3.1)
	await _step_frames(6)
	game_root.call("debug_set_ferret_input", 0.0, -1.0, true, false, false, false)
	await _step_frames(38)
	game_root.call("debug_clear_input")
	var fs: Dictionary = _get_ferret_state(game_root)
	var fp: Vector3 = fs["pos"] as Vector3
	var z_clearance: float = fp.z - truck_pos.z
	if z_clearance < 1.05:
		_fail("Sprinting ferret walked through Showcase_garbage_truck side (z_clearance=%.2fm)" % z_clearance)
		ok = false

	if ok:
		_pass(
			"vehicle_collisions",
			"showcase=%d train_bodies=%d trick_rides=%d traffic=%d roof_ball_y=+%.2fm side_block_z=%.2fm" % [
				showcase_count, train_body_count, trick_body_count, traffic_count, ball_y_rel, z_clearance,
			]
		)


func _check_scooter_and_bmx_tricks(game_root: Node3D) -> void:
	game_root.call("teleport_to_landmark_slug", "apple_orchard_market")
	await _step_frames(TELEPORT_SETTLE_FRAMES)

	# --- 1. Trick Scooter: bunny hop + tailwhip + barspin + spin + stomp ---
	var mounted_sc: bool = bool(game_root.call("debug_mount_vehicle_by_label", "Trick Scooter"))
	if not mounted_sc:
		_fail("Failed to mount Trick Scooter at apple_orchard_market")
		return
	await _step_frames(3)
	var vs0: Dictionary = _get_vehicle_state(game_root)
	var ok: bool = true
	if String(vs0.get("collider_class", "")) != "AnimatableBody3D" or int(vs0.get("collision_layer", 0)) == 0:
		_fail("Trick Scooter collider invalid: class=%s layer=%d" % [
			String(vs0.get("collider_class", "")), int(vs0.get("collision_layer", 0)),
		])
		ok = false
	if not bool(vs0.get("ferret_col_disabled", false)):
		_fail("Ferret col_shape was not disabled while riding Trick Scooter")
		ok = false

	var sc_base_y: float = (vs0["pos"] as Vector3).y
	var score0: int = int(vs0.get("total_score", 0))
	game_root.call("debug_set_trick_input", 1.0, 0.0, true, true, false, false, false, false, false, false)
	await _step_frames(1)
	game_root.call("debug_set_trick_input", 1.0, 0.0, true, false, false, false, false, false, false, false)
	await _step_frames(26)
	game_root.call("debug_set_trick_input", 0.5, 0.0, false, false, true, false, false, false, false, false)
	await _step_frames(1)

	var sc_max_rise: float = 0.0
	for frame in range(120):
		if frame == 3:
			game_root.call("debug_set_trick_input", 0.0, 1.0, false, false, false, false, false, false, true, false)
		elif frame == 7:
			game_root.call("debug_set_trick_input", 0.0, 1.0, false, false, false, false, true, false, false, false)
		elif frame == 30:
			game_root.call("debug_set_trick_input", 0.0, 0.0, false, false, false, false, false, false, false, false)
		elif frame == 4 or frame == 8:
			game_root.call("debug_set_trick_input", 0.0, 1.0, false, false, false, false, false, false, false, false)
		await physics_frame
		var vs: Dictionary = _get_vehicle_state(game_root)
		sc_max_rise = maxf(sc_max_rise, (vs["pos"] as Vector3).y - sc_base_y)
		if frame > 8 and not bool(vs.get("in_air", false)):
			break

	var vs_sc_end: Dictionary = _get_vehicle_state(game_root)
	var fs_sc_end: Dictionary = _get_ferret_state(game_root)
	var score_after_sc: int = int(vs_sc_end.get("total_score", 0))
	if sc_max_rise < MIN_SCOOTER_HOP_RISE_M:
		_fail("Trick Scooter hop rise too small: %.2fm (expected > %.2fm)" % [sc_max_rise, MIN_SCOOTER_HOP_RISE_M])
		ok = false
	if int(fs_sc_end.get("mounted_vehicle_idx", -1)) < 0:
		_fail("Ferret bailed or dismounted unexpectedly during Trick Scooter stomp")
		ok = false
	if score_after_sc <= score0:
		_fail("Trick Scooter combo did not increase score (before=%d after=%d)" % [score0, score_after_sc])
		ok = false

	# --- 2. BMX Bike: bunny hop + backflip (verify full 3D pitch on FerretPlayer!) + stomp ---
	var mounted_bmx: bool = bool(game_root.call("debug_mount_vehicle_by_label", "BMX Bike"))
	if not mounted_bmx:
		_fail("Failed to mount BMX Bike at apple_orchard_market")
		return
	await _step_frames(3)
	var vb0: Dictionary = _get_vehicle_state(game_root)
	var bmx_base_y: float = (vb0["pos"] as Vector3).y
	var score1: int = int(vb0.get("total_score", 0))

	game_root.call("debug_set_trick_input", 1.0, 0.0, true, true, false, true, false, false, false, false)
	await _step_frames(1)
	game_root.call("debug_set_trick_input", 1.0, 0.0, true, false, false, true, false, false, false, false)
	await _step_frames(28)
	game_root.call("debug_set_trick_input", 0.0, 0.0, false, false, true, true, false, false, false, false)
	await _step_frames(1)

	var bmx_max_rise: float = 0.0
	var bmx_max_pitch: float = 0.0
	for frame in range(130):
		if frame < 48:
			game_root.call("debug_set_trick_input", -1.0, 0.0, false, false, false, false, false, false, false, false)
		else:
			game_root.call("debug_set_trick_input", 0.0, 0.0, false, false, false, false, false, false, false, false)
		await physics_frame
		var vb: Dictionary = _get_vehicle_state(game_root)
		bmx_max_rise = maxf(bmx_max_rise, (vb["pos"] as Vector3).y - bmx_base_y)
		var rrot: Vector3 = vb["rider_rot"] as Vector3
		bmx_max_pitch = maxf(bmx_max_pitch, absf(rrot.x))
		if frame > 12 and not bool(vb.get("in_air", false)):
			break

	var vb_end: Dictionary = _get_vehicle_state(game_root)
	var fs_bmx_end: Dictionary = _get_ferret_state(game_root)
	var score_after_bmx: int = int(vb_end.get("total_score", 0))
	if bmx_max_pitch < MIN_BMX_BACKFLIP_PITCH_RAD:
		_fail("BMX backflip did not apply full 3D pitch to FerretPlayer: max_abs_pitch=%.2f rad" % bmx_max_pitch)
		ok = false
	if int(fs_bmx_end.get("mounted_vehicle_idx", -1)) < 0:
		_fail("Ferret bailed or dismounted unexpectedly during BMX backflip")
		ok = false
	if score_after_bmx <= score1:
		_fail("BMX backflip stomp did not increase score (before=%d after=%d)" % [score1, score_after_bmx])
		ok = false

	# --- 3. Dismount cleanly and verify ferret col_shape is re-enabled ---
	game_root.call("debug_clear_input")
	game_root.call("debug_trigger_interact")
	await _step_frames(4)
	var v_after: Dictionary = _get_vehicle_state(game_root)
	var f_after: Dictionary = _get_ferret_state(game_root)
	if int(f_after.get("mounted_vehicle_idx", -1)) >= 0:
		_fail("Ferret remained mounted after dismounting BMX Bike")
		ok = false
	if bool(v_after.get("ferret_col_disabled", true)):
		_fail("Ferret col_shape remained disabled after dismounting BMX Bike")
		ok = false

	if ok:
		_pass(
			"scooter_bmx_tricks",
			"scooter_rise=%.2fm (+%d pts) bmx_rise=%.2fm max_pitch=%.2frad (+%d pts)" % [
				sc_max_rise, score_after_sc - score0, bmx_max_rise, bmx_max_pitch, score_after_bmx - score1,
			]
		)


func _run_checks() -> void:
	_check_prop_material_diversity()

	var game_root: Node3D = MAIN_SCENE.instantiate() as Node3D
	if game_root == null:
		_fail("Failed to instantiate res://scenes/main.tscn as Node3D")
		quit(1)
		return
	root.add_child(game_root)

	await _step_frames(SETTLE_PHYSICS_FRAMES)

	await _check_ferret_interpolation_and_grounding(game_root)
	await _check_ferret_locomotion_and_jump(game_root)
	await _check_ferret_prop_push(game_root)
	await _check_ferret_ragdoll_bounds_and_recovery(game_root)
	await _check_prop_tether_grab_and_throw(game_root)
	await _check_npc_ragdoll_coordinated_launch_and_recovery(game_root)
	await _check_bite_and_drag_person(game_root)
	await _check_vehicle_drive_brake_coast(game_root)
	await _check_vehicle_collisions(game_root)
	await _check_scooter_and_bmx_tricks(game_root)

	_finish(game_root)


func _finish(game_root: Node3D) -> void:
	game_root.call("debug_clear_input")
	game_root.queue_free()
	for _i in range(EXIT_DRAIN_FRAMES):
		await process_frame

	var orphans: int = int(Performance.get_monitor(Performance.OBJECT_ORPHAN_NODE_COUNT))
	if orphans != 0:
		_fail("Orphan nodes detected after teardown: %d" % orphans)

	if _failures.is_empty():
		print("PASS: test_physics_feel passed %d/%d checks with 0 orphan nodes" % [_checks_passed, _checks_passed])
		quit(0)
	else:
		push_error("test_physics_feel failed with %d error(s) (%d checks passed)" % [_failures.size(), _checks_passed])
		quit(1)
