//! Pure-Rust (Godot-free) active wearable ability state machine and clamped 60 Hz Jolt physics math.
//!
//! Tracks per-wearable cooldowns across all 150 wearables, sustained fields across Packs 1, 2,
//! 3, and 4, and provides NaN-safe, velocity-clamped beam, cone, orbital vortex, funnel cyclone,
//! zero-G, blink, glider, dash, tether, firework spiral, banana trap, and disco solvers tested
//! directly under `cargo test` (with Pack 2, Pack 3, and Pack 4 tuning/math modularized in
//! [`super::abilities_pack2`], [`super::abilities_pack3`], and [`super::abilities_pack4`]).

use crate::physics::tuning::clamp_vec3_len;
use crate::player::gear::abilities_pack2::{
    ABILITY_BRICK_DROP_COUNT, ABILITY_BRICK_HOP_POWER_MPS, ABILITY_BRICK_MAX_LIVE,
    ABILITY_BRICK_TRIGGER_RADIUS_M, ABILITY_BUBBLE_COUNT, ABILITY_BUBBLE_DURATION_SECS,
    ABILITY_BUBBLE_LAUNCH_SPEED_MPS, ABILITY_BUBBLE_POP_POWER_MPS, ABILITY_BUBBLE_TRAP_RADIUS_M,
    ABILITY_CHECKOUT_DURATION_SECS, ABILITY_CHECKOUT_EJECT_OUT_MPS, ABILITY_CHECKOUT_EJECT_Y_MPS,
    ABILITY_CHECKOUT_HALF_ANGLE_DEG, ABILITY_CHECKOUT_MAX_TARGETS, ABILITY_CHECKOUT_RANGE_M,
    ABILITY_CLOWN_HALF_ANGLE_DEG, ABILITY_CLOWN_PUNT_POWER_MPS, ABILITY_CLOWN_RANGE_M,
    ABILITY_CLOWN_UP_LIFT_MPS, ABILITY_CRYO_BEAM_SECS, ABILITY_CRYO_FREEZE_DURATION_SECS,
    ABILITY_CRYO_HALF_ANGLE_DEG, ABILITY_CRYO_RANGE_M, ABILITY_CRYO_SLIDE_POWER_MPS,
    ABILITY_FERRETZILLA_DURATION_SECS, ABILITY_FERRETZILLA_MAX_SCALE,
    ABILITY_FERRETZILLA_ROAR_POWER_MPS, ABILITY_FERRETZILLA_ROAR_RADIUS_M,
    ABILITY_FERRETZILLA_SPEED_MULT, ABILITY_FERRETZILLA_STOMP_POWER_MPS,
    ABILITY_FERRETZILLA_STOMP_RADIUS_M, ABILITY_HAMSTER_BALL_RADIUS_M,
    ABILITY_HAMSTER_DURATION_SECS, ABILITY_HAMSTER_KNOCKBACK_POWER_MPS,
    ABILITY_HAMSTER_KNOCKBACK_RADIUS_M, ABILITY_HAMSTER_SPEED_MULT, ABILITY_KATAMARI_BASE_RADIUS_M,
    ABILITY_KATAMARI_DURATION_SECS, ABILITY_KATAMARI_FLING_POWER_MPS,
    ABILITY_KATAMARI_MAX_RADIUS_M, ABILITY_KATAMARI_MAX_STUCK, ABILITY_MACH_DASH_SPEED_MPS,
    ABILITY_MACH_DURATION_SECS, ABILITY_MACH_SPEED_MULT, ABILITY_MACH_WAKE_PULL_MPS,
    ABILITY_MACH_WAKE_RADIUS_M, ABILITY_MASS_FLIP_DURATION_SECS, ABILITY_MASS_FLIP_RADIUS_M,
    ABILITY_MIME_WALL_DURATION_SECS, ABILITY_MIME_WALL_HEIGHT_M, ABILITY_MIME_WALL_MAX_LIVE,
    ABILITY_MIME_WALL_PLACE_DIST_M, ABILITY_MIME_WALL_WIDTH_M, ABILITY_MJOLNIR_HIT_RADIUS_M,
    ABILITY_MJOLNIR_LAUNCH_SPEED_MPS, ABILITY_MJOLNIR_PIN_MASS_KG,
    ABILITY_MJOLNIR_RECALL_POWER_MPS, ABILITY_MJOLNIR_RECALL_SPEED_MPS,
    ABILITY_MJOLNIR_RECALL_SWEEP_RADIUS_M, ABILITY_PORTAL_CAST_RANGE_M,
    ABILITY_PORTAL_COOLDOWN_SECS, ABILITY_PORTAL_RADIUS_M, ABILITY_PSI_CRANE_DURATION_SECS,
    ABILITY_PSI_CRANE_HALF_ANGLE_DEG, ABILITY_PSI_CRANE_MAX_TARGETS, ABILITY_PSI_CRANE_RANGE_M,
    ABILITY_PSI_CRANE_SLAM_POWER_MPS, ABILITY_RED_DOT_ATTRACT_RADIUS_M,
    ABILITY_RED_DOT_CAST_DIST_M, ABILITY_RED_DOT_DURATION_SECS, ABILITY_ROOMBA_BUMP_POWER_MPS,
    ABILITY_ROOMBA_BUMP_RADIUS_M, ABILITY_ROOMBA_CRUISE_SPEED_MPS, ABILITY_ROOMBA_DURATION_SECS,
    ABILITY_ROOMBA_PIVOT_DEG, ABILITY_ROOMBA_SPEED_MULT, ABILITY_SHOELACE_DASH_SPEED_MPS,
    ABILITY_SHOELACE_DURATION_SECS, ABILITY_SHOELACE_RADIUS_M, ABILITY_TECTONIC_DURATION_SECS,
    ABILITY_TECTONIC_HEIGHT_M, ABILITY_TECTONIC_LAUNCH_POWER_MPS, ABILITY_TECTONIC_LAUNCH_RADIUS_M,
    ABILITY_TECTONIC_MAX_LIVE, ABILITY_TECTONIC_PLACE_DIST_M, ABILITY_VENDING_DROP_DIST_M,
    ABILITY_VENDING_DROP_HEIGHT_M, ABILITY_VENDING_IMPACT_POWER_MPS,
    ABILITY_VENDING_IMPACT_RADIUS_M, ABILITY_VENDING_MASS_KG, ABILITY_VENDING_MAX_LIVE,
    ABILITY_WHOOPEE_JET_FWD_MPS, ABILITY_WHOOPEE_JET_UP_MPS, ABILITY_WHOOPEE_STINK_POWER_MPS,
    ABILITY_WHOOPEE_STINK_RADIUS_M, compute_ferretzilla_scale,
};
use crate::player::gear::abilities_pack3::{
    ABILITY_BBQ_TONGS_FLIP_OUT_MPS, ABILITY_BBQ_TONGS_FLIP_Y_MPS, ABILITY_BBQ_TONGS_HALF_ANGLE_DEG,
    ABILITY_BBQ_TONGS_RANGE_M, ABILITY_BEEHIVE_CAST_RANGE_M, ABILITY_BEEHIVE_DURATION_SECS,
    ABILITY_BEEHIVE_PANIC_POWER_MPS, ABILITY_BEEHIVE_SWARM_RADIUS_M,
    ABILITY_BOOMERANG_CHAIN_RADIUS_M, ABILITY_BOOMERANG_HIT_POWER_MPS,
    ABILITY_BOOMERANG_MAX_BOUNCES, ABILITY_BOOMERANG_SPEED_MPS, ABILITY_BUBBLE_WRAP_DURATION_SECS,
    ABILITY_BUBBLE_WRAP_MAX_POPS, ABILITY_BUBBLE_WRAP_POP_POWER_MPS,
    ABILITY_BUBBLE_WRAP_POP_RADIUS_M, ABILITY_CEMENT_LOCK_DURATION_SECS, ABILITY_CEMENT_MAX_LIVE,
    ABILITY_CEMENT_PUDDLE_COUNT, ABILITY_CEMENT_PUDDLE_RADIUS_M, ABILITY_CONGA_COUPLE_RADIUS_M,
    ABILITY_CONGA_DURATION_SECS, ABILITY_CONGA_MAX_COUPLED, ABILITY_CONGA_WHIP_POWER_MPS,
    ABILITY_DAD_SANDALS_CRINGE_POWER_MPS, ABILITY_DAD_SANDALS_CRINGE_RADIUS_M,
    ABILITY_DAD_SANDALS_HALF_ANGLE_DEG, ABILITY_DAD_SANDALS_MOW_POWER_MPS,
    ABILITY_DAD_SANDALS_RANGE_M, ABILITY_DIGGING_CLOD_POWER_MPS, ABILITY_DIGGING_CLOD_RADIUS_M,
    ABILITY_DIGGING_CLOD_SPEED_MPS, ABILITY_DIGGING_DURATION_SECS, ABILITY_DIGGING_SPEED_MULT,
    ABILITY_ELASTIC_DURATION_SECS, ABILITY_ELASTIC_MAX_STRETCH_M, ABILITY_ELASTIC_SNAP_POWER_MPS,
    ABILITY_ESPRESSO_CROWD_RADIUS_M, ABILITY_ESPRESSO_DURATION_SECS, ABILITY_ESPRESSO_SPEED_MULT,
    ABILITY_FOAM_FINGER_HOME_RUN_SPEED_MPS, ABILITY_FOAM_FINGER_RADIUS_M,
    ABILITY_FOAM_FINGER_RANGE_M, ABILITY_FOAM_FINGER_UP_LIFT_MPS,
    ABILITY_FROG_TONGUE_DURATION_SECS, ABILITY_FROG_TONGUE_PULL_SPEED_MPS,
    ABILITY_FROG_TONGUE_RANGE_M, ABILITY_FROG_TONGUE_WHIP_POWER_MPS,
    ABILITY_HARD_LIGHT_DURATION_SECS, ABILITY_HARD_LIGHT_MAX_SEGMENTS,
    ABILITY_HARD_LIGHT_SEGMENT_LIFETIME_SECS, ABILITY_HARD_LIGHT_SPEED_MULT,
    ABILITY_HARD_LIGHT_WALL_HEIGHT_M, ABILITY_HELIUM_DURATION_SECS,
    ABILITY_HELIUM_LIFT_PER_BALLOON_MPS2, ABILITY_HELIUM_MAX_BALLOONS, ABILITY_HELIUM_RANGE_M,
    ABILITY_HOA_RANGE_M, ABILITY_HOA_TICKET_COUNT, ABILITY_HOA_TICKET_SPEED_MPS,
    ABILITY_HOA_WEIGHT_IMPULSE_MPS, ABILITY_HORIZON_FLIP_ACCEL_MPS2,
    ABILITY_HORIZON_FLIP_DURATION_SECS, ABILITY_HORIZON_FLIP_RADIUS_M,
    ABILITY_JACK_BOX_FERRET_LAUNCH_Y_MPS, ABILITY_JACK_BOX_OUTWARD_POWER_MPS,
    ABILITY_JACK_BOX_RADIUS_M, ABILITY_JACK_BOX_UPPERCUT_Y_MPS, ABILITY_JUMP_PAD_LAUNCH_FWD_MPS,
    ABILITY_JUMP_PAD_LAUNCH_Y_MPS, ABILITY_JUMP_PAD_LIFETIME_SECS, ABILITY_JUMP_PAD_MAX_LIVE,
    ABILITY_JUMP_PAD_PLACE_DIST_M, ABILITY_JUMP_PAD_RADIUS_M, ABILITY_KARAOKE_DURATION_SECS,
    ABILITY_KARAOKE_PULSE_POWER_MPS, ABILITY_KARAOKE_RADIUS_M, ABILITY_KAZOO_DURATION_SECS,
    ABILITY_KAZOO_POKE_POWER_MPS, ABILITY_KAZOO_RADIUS_M, ABILITY_KAZOO_RANGE_M,
    ABILITY_MAG_CLING_CLIMB_SPEED_MPS, ABILITY_MAG_CLING_DURATION_SECS,
    ABILITY_MAG_CLING_LEAP_Y_MPS, ABILITY_MAG_CLING_SPEED_MULT, ABILITY_MAG_CLING_TUG_RADIUS_M,
    ABILITY_MEATBALL_COUNT, ABILITY_MEATBALL_KNOCKBACK_POWER_MPS,
    ABILITY_MEATBALL_LAUNCH_SPEED_MPS, ABILITY_MEATBALL_LIFETIME_SECS, ABILITY_MEATBALL_RADIUS_M,
    ABILITY_NANO_NOODLE_BURST_POWER_MPS, ABILITY_NANO_NOODLE_BURST_RADIUS_M,
    ABILITY_NANO_NOODLE_DURATION_SECS, ABILITY_NANO_NOODLE_MIN_SCALE,
    ABILITY_NANO_NOODLE_SPEED_MULT, ABILITY_PHASE_SHIFT_DURATION_SECS,
    ABILITY_PHASE_SHIFT_POP_POWER_MPS, ABILITY_PHASE_SHIFT_POP_RADIUS_M,
    ABILITY_PHASE_SHIFT_SPEED_MULT, ABILITY_PIE_BLIND_DURATION_SECS, ABILITY_PIE_RANGE_M,
    ABILITY_PIE_SPEED_MPS, ABILITY_PIE_SPLAT_RADIUS_M, ABILITY_PINATA_ATTRACT_RADIUS_M,
    ABILITY_PINATA_CANDY_COUNT, ABILITY_PINATA_SCATTER_RADIUS_M,
    ABILITY_PINATA_SCRAMBLE_DURATION_SECS, ABILITY_PIP_GATLING_DURATION_SECS,
    ABILITY_PIP_GATLING_IMPULSE_MPS, ABILITY_PIP_GATLING_RANGE_M, ABILITY_PIP_GATLING_SPEED_MPS,
    ABILITY_PIP_GATLING_TOTAL_SEEDS, ABILITY_POCKET_VOID_BELCH_SPEED_MPS,
    ABILITY_POCKET_VOID_DURATION_SECS, ABILITY_POCKET_VOID_INHALE_RADIUS_M,
    ABILITY_POCKET_VOID_MAX_STORED, ABILITY_POLTERGEIST_DURATION_SECS,
    ABILITY_POLTERGEIST_MAX_HAUNTED, ABILITY_POLTERGEIST_RADIUS_M, ABILITY_POPCORN_DURATION_SECS,
    ABILITY_POPCORN_KERNEL_COUNT, ABILITY_POPCORN_POP_POWER_MPS, ABILITY_POPCORN_POP_RADIUS_M,
    ABILITY_QUANTUM_SWAP_BURST_POWER_MPS, ABILITY_QUANTUM_SWAP_BURST_RADIUS_M,
    ABILITY_QUANTUM_SWAP_HALF_ANGLE_DEG, ABILITY_QUANTUM_SWAP_RANGE_M,
    ABILITY_RECALL_DECOY_POWER_MPS, ABILITY_RECALL_DECOY_RADIUS_M, ABILITY_RECALL_REWIND_SECS,
    ABILITY_RECEIPT_WHIP_DURATION_SECS, ABILITY_RECEIPT_WHIP_HALF_ANGLE_DEG,
    ABILITY_RECEIPT_WHIP_POWER_MPS, ABILITY_RECEIPT_WHIP_RANGE_M, ABILITY_RING_LIGHT_DURATION_SECS,
    ABILITY_RING_LIGHT_HALF_ANGLE_DEG, ABILITY_RING_LIGHT_RANGE_M, ABILITY_ROOSTER_BUMP_POWER_MPS,
    ABILITY_ROOSTER_CHICKEN_COUNT, ABILITY_ROOSTER_DURATION_SECS, ABILITY_ROOSTER_RUN_SPEED_MPS,
    ABILITY_RUBBER_CHICKEN_DURATION_SECS, ABILITY_RUBBER_CHICKEN_RADIUS_M,
    ABILITY_RUBBER_CHICKEN_RANGE_M, ABILITY_RUBBER_CHICKEN_SLAP_POWER_MPS,
    ABILITY_SHADOW_CLONE_BUMP_POWER_MPS, ABILITY_SHADOW_CLONE_BUMP_RADIUS_M,
    ABILITY_SHADOW_CLONE_COUNT, ABILITY_SHADOW_CLONES_DURATION_SECS, ABILITY_SHARK_CHOMP_POWER_MPS,
    ABILITY_SHARK_CHOMP_RADIUS_M, ABILITY_SHARK_SKIM_DURATION_SECS, ABILITY_SHARK_SKIM_SPEED_MPS,
    ABILITY_SHARK_SKIM_SPEED_MULT, ABILITY_SLICK_LANE_DURATION_SECS, ABILITY_SLICK_LANE_LENGTH_M,
    ABILITY_SLICK_LANE_RADIUS_M, ABILITY_SLICK_LANE_SLIDE_POWER_MPS, ABILITY_SLICK_LANE_SPEED_MULT,
    ABILITY_SNOOZE_ALARM_LAUNCH_Y_MPS, ABILITY_SNOOZE_NAP_DURATION_SECS, ABILITY_SNOOZE_RADIUS_M,
    ABILITY_SOCK_THIEF_DASH_SPEED_MPS, ABILITY_SOCK_THIEF_TRAP_POWER_MPS,
    ABILITY_SOCK_THIEF_TRAP_RADIUS_M, ABILITY_SOCK_THIEF_VACUUM_RADIUS_M,
    ABILITY_TAX_AUDIT_PAPER_COUNT, ABILITY_TAX_AUDIT_RADIUS_M, ABILITY_TAX_AUDIT_SLAM_POWER_MPS,
    ABILITY_TESLA_ARC_SECS, ABILITY_TESLA_JOLT_POWER_MPS, ABILITY_TESLA_MAX_TARGETS,
    ABILITY_TESLA_RANGE_M, ABILITY_TRAFFIC_WARDEN_RADIUS_M, ABILITY_TRAFFIC_WARDEN_SHOCK_POWER_MPS,
    ABILITY_TUBE_MAN_ARM_REACH_M, ABILITY_TUBE_MAN_DURATION_SECS, ABILITY_TUBE_MAN_SWAT_POWER_MPS,
    ABILITY_UFO_DROP_SPIN_POWER_MPS, ABILITY_UFO_DURATION_SECS, ABILITY_UFO_HOVER_HEIGHT_M,
    ABILITY_UFO_MAX_TARGETS, ABILITY_UFO_RADIUS_M, ABILITY_VELVET_ROPE_ATTRACT_RADIUS_M,
    ABILITY_VELVET_ROPE_DURATION_SECS, ABILITY_VELVET_ROPE_MAX_LIVE, ABILITY_VELVET_ROPE_WIDTH_M,
    ABILITY_WAFFLE_DISC_POWER_MPS, ABILITY_WAFFLE_DISC_SPEED_MPS,
    ABILITY_WAFFLE_FLATTEN_DURATION_SECS, ABILITY_WAFFLE_RADIUS_M, ABILITY_WIFI_DURATION_SECS,
    ABILITY_WIFI_RADIUS_M, ABILITY_WINCH_DURATION_SECS, ABILITY_WINCH_MAX_PAIR_DIST_M,
    ABILITY_WINCH_PULL_SPEED_MPS, ABILITY_WINCH_RANGE_M, compute_nano_noodle_scale,
};
use crate::player::gear::abilities_pack4::{
    ABILITY_ANAGLYPH_DURATION_SECS, ABILITY_ANAGLYPH_RADIUS_M, ABILITY_ANAGLYPH_SNAP_OUT_MPS,
    ABILITY_ANAGLYPH_SNAP_UP_MPS, ABILITY_ANAGLYPH_SPLIT_OFFSET_M, ABILITY_ANGLER_BOBBER_SPEED_MPS,
    ABILITY_ANGLER_CAST_RANGE_M, ABILITY_ANGLER_DURATION_SECS, ABILITY_ANGLER_REEL_SPEED_MPS,
    ABILITY_ANVIL_DROP_HEIGHT_M, ABILITY_ANVIL_IMPACT_POWER_MPS, ABILITY_ANVIL_IMPACT_RADIUS_M,
    ABILITY_ANVIL_MASS_KG, ABILITY_ANVIL_SNIPE_HALF_ANGLE_DEG, ABILITY_ANVIL_SNIPE_RANGE_M,
    ABILITY_ARC_WELDER_DURATION_SECS, ABILITY_ARC_WELDER_MAX_WELDED, ABILITY_ARC_WELDER_RADIUS_M,
    ABILITY_ARC_WELDER_SPIN_IMPULSE_MPS, ABILITY_AUCTION_ATTRACT_RADIUS_M,
    ABILITY_AUCTION_DURATION_SECS, ABILITY_AUCTION_GAVEL_POWER_MPS, ABILITY_AUCTION_GAVEL_RADIUS_M,
    ABILITY_BOUNCY_CASTLE_BASE_Y_MPS, ABILITY_BOUNCY_CASTLE_GROWTH_MULT,
    ABILITY_BOUNCY_CASTLE_LIFETIME_SECS, ABILITY_BOUNCY_CASTLE_PLACE_DIST_M,
    ABILITY_BOUNCY_CASTLE_SIZE_M, ABILITY_BOXING_TRAP_HAYMAKER_MPS,
    ABILITY_BOXING_TRAP_LIFETIME_SECS, ABILITY_BOXING_TRAP_MAX_LIVE,
    ABILITY_BOXING_TRAP_PLACE_DIST_M, ABILITY_BOXING_TRAP_PUNCH_REACH_M,
    ABILITY_BOXING_TRAP_TRIGGER_RADIUS_M, ABILITY_BUBBLE_ELEVATOR_ASCENT_MPS,
    ABILITY_BUBBLE_ELEVATOR_HEIGHT_M, ABILITY_BUBBLE_ELEVATOR_LIFETIME_SECS,
    ABILITY_BUBBLE_ELEVATOR_RADIUS_M, ABILITY_CHEESE_BUMP_POWER_MPS, ABILITY_CHEESE_CHASE_RADIUS_M,
    ABILITY_CHEESE_DIAMETER_M, ABILITY_CHEESE_LIFETIME_SECS, ABILITY_CHEESE_ROLL_SPEED_MPS,
    ABILITY_COASTER_EXIT_SPEED_MPS, ABILITY_COASTER_LOOP_DURATION_SECS,
    ABILITY_COASTER_LOOP_RADIUS_M, ABILITY_COASTER_SPEED_MULT, ABILITY_COASTER_TRACK_LIFETIME_SECS,
    ABILITY_CONVEYOR_LENGTH_M, ABILITY_CONVEYOR_LIFETIME_SECS, ABILITY_CONVEYOR_MAX_LIVE,
    ABILITY_CONVEYOR_PLACE_DIST_M, ABILITY_CONVEYOR_SPEED_MPS, ABILITY_CONVEYOR_WIDTH_M,
    ABILITY_CUCKOO_BEAT_COUNT, ABILITY_CUCKOO_BEAT_INTERVAL_SECS, ABILITY_CUCKOO_DURATION_SECS,
    ABILITY_CUCKOO_GONG_POWER_MPS, ABILITY_CUCKOO_GONG_RADIUS_M, ABILITY_CUCKOO_PUNCH_POWER_MPS,
    ABILITY_CUCKOO_PUNCH_REACH_M, ABILITY_DOMINO_COUNT, ABILITY_DOMINO_FINALE_POWER_MPS,
    ABILITY_DOMINO_FINALE_RADIUS_M, ABILITY_DOMINO_HEIGHT_M, ABILITY_DOMINO_SPACING_M,
    ABILITY_DOMINO_STEP_DELAY_SECS, ABILITY_FLIPPERS_LIFETIME_SECS,
    ABILITY_FLIPPERS_PADDLE_LENGTH_M, ABILITY_FLIPPERS_PLACE_DIST_M, ABILITY_FLIPPERS_UP_LIFT_MPS,
    ABILITY_FLIPPERS_WHIP_POWER_MPS, ABILITY_FOAM_BOUNCE_POWER_MPS, ABILITY_FOAM_LIFETIME_SECS,
    ABILITY_FOAM_MAX_RADIUS_M, ABILITY_FOAM_MOUND_COUNT, ABILITY_FOAM_START_RADIUS_M,
    ABILITY_HELI_AIR_STEER_SPEED_MPS, ABILITY_HELI_CLIMB_SPEED_MPS,
    ABILITY_HELI_DOWNWASH_POWER_MPS, ABILITY_HELI_DOWNWASH_RADIUS_M, ABILITY_HELI_DURATION_SECS,
    ABILITY_HELI_MAX_ALTITUDE_M, ABILITY_HOT_POTATO_BASE_POWER_MPS,
    ABILITY_HOT_POTATO_BASE_RADIUS_M, ABILITY_HOT_POTATO_CAST_RANGE_M,
    ABILITY_HOT_POTATO_FUSE_SECS, ABILITY_HOT_POTATO_PASS_RADIUS_M,
    ABILITY_HOT_POTATO_POWER_PER_PASS_MPS, ABILITY_ICE_RINK_CARVE_SECS, ABILITY_ICE_RINK_MAX_TILES,
    ABILITY_ICE_RINK_SLIDE_POWER_MPS, ABILITY_ICE_RINK_SPEED_MULT,
    ABILITY_ICE_RINK_TILE_LIFETIME_SECS, ABILITY_ICE_RINK_TILE_RADIUS_M,
    ABILITY_JUGGLER_DURATION_SECS, ABILITY_JUGGLER_MAX_TARGETS, ABILITY_JUGGLER_SCOOP_RADIUS_M,
    ABILITY_JUGGLER_SPIKE_SPEED_MPS, ABILITY_MAESTRO_DURATION_SECS, ABILITY_MAESTRO_MAX_TARGETS,
    ABILITY_MAESTRO_RADIUS_M, ABILITY_MAESTRO_SLAM_POWER_MPS, ABILITY_METEOR_CRATER_POWER_MPS,
    ABILITY_METEOR_CRATER_RADIUS_M, ABILITY_METEOR_DIVE_SPEED_MPS, ABILITY_METEOR_HOVER_SECS,
    ABILITY_METEOR_LAUNCH_Y_MPS, ABILITY_METEOR_ROCKET_HEIGHT_M, ABILITY_MOLE_DURATION_SECS,
    ABILITY_MOLE_GEYSER_OUT_MPS, ABILITY_MOLE_GEYSER_RADIUS_M, ABILITY_MOLE_GEYSER_UP_MPS,
    ABILITY_MOLE_SPEED_MULT, ABILITY_OCTO_BASE_DASH_MPS, ABILITY_OCTO_BUMP_POWER_MPS,
    ABILITY_OCTO_BUMP_RADIUS_M, ABILITY_OCTO_DURATION_SECS, ABILITY_OCTO_MAX_BOUNCES,
    ABILITY_OCTO_RICOCHET_MULT, ABILITY_OCTO_SPEED_MULT, ABILITY_ORBITAL_BEAM_HEIGHT_M,
    ABILITY_ORBITAL_BEAM_RADIUS_M, ABILITY_ORBITAL_BLAST_POWER_MPS,
    ABILITY_ORBITAL_LOCK_DELAY_SECS, ABILITY_ORBITAL_LURE_RADIUS_M, ABILITY_ORBITAL_TARGET_DIST_M,
    ABILITY_PAINT_STRIP_BOUNCE_Y_MPS, ABILITY_PAINT_STRIP_FERRET_BOOST_MPS,
    ABILITY_PAINT_STRIP_LENGTH_M, ABILITY_PAINT_STRIP_LIFETIME_SECS, ABILITY_PAINT_STRIP_MAX_LIVE,
    ABILITY_PAINT_STRIP_PLACE_DIST_M, ABILITY_PAINT_STRIP_WIDTH_M, ABILITY_PARADE_DURATION_SECS,
    ABILITY_PARADE_MAX_MARCHERS, ABILITY_PARADE_RECRUIT_RADIUS_M,
    ABILITY_PARADE_STARBURST_POWER_MPS, ABILITY_PARTY_DRONE_DART_INTERVAL_SECS,
    ABILITY_PARTY_DRONE_DART_RANGE_M, ABILITY_PARTY_DRONE_DURATION_SECS,
    ABILITY_PARTY_DRONE_ORBIT_RADIUS_M, ABILITY_PARTY_DRONE_POP_POWER_MPS,
    ABILITY_PINBALL_BUMPER_COUNT, ABILITY_PINBALL_BUMPER_LIFETIME_SECS,
    ABILITY_PINBALL_BUMPER_MAX_LIVE, ABILITY_PINBALL_BUMPER_RADIUS_M,
    ABILITY_PINBALL_BUMPER_RICOCHET_MPS, ABILITY_PUPPETEER_DURATION_SECS,
    ABILITY_PUPPETEER_MAX_PUPPETS, ABILITY_PUPPETEER_RADIUS_M, ABILITY_PUPPETEER_RELEASE_POP_MPS,
    ABILITY_QUICKSAND_BURP_UP_MPS, ABILITY_QUICKSAND_DURATION_SECS, ABILITY_QUICKSAND_PULL_MPS,
    ABILITY_QUICKSAND_RADIUS_M, ABILITY_QUICKSAND_SWIRL_MPS, ABILITY_RAIL_IMPLODE_DELAY_SECS,
    ABILITY_RAIL_RANGE_M, ABILITY_RAIL_SLUG_POWER_MPS, ABILITY_RAIL_SLUG_RADIUS_M,
    ABILITY_RAIL_VACUUM_PULL_MPS, ABILITY_RAIL_VACUUM_RADIUS_M, ABILITY_SATURN_DURATION_SECS,
    ABILITY_SATURN_INNER_ORBIT_MPS, ABILITY_SATURN_INNER_RADIUS_M, ABILITY_SATURN_OUTER_ORBIT_MPS,
    ABILITY_SATURN_OUTER_RADIUS_M, ABILITY_SATURN_SLINGSHOT_POWER_MPS,
    ABILITY_SEESAW_LAUNCH_HEIGHT_M, ABILITY_SEESAW_LAUNCH_Y_MPS, ABILITY_SEESAW_LIFETIME_SECS,
    ABILITY_SEESAW_MAX_LIVE, ABILITY_SEESAW_PLACE_DIST_M, ABILITY_SEESAW_PLANK_LENGTH_M,
    ABILITY_SENTRY_BALL_SPEED_MPS, ABILITY_SENTRY_FIRE_INTERVAL_SECS, ABILITY_SENTRY_LIFETIME_SECS,
    ABILITY_SENTRY_MAX_LIVE, ABILITY_SENTRY_PLACE_DIST_M, ABILITY_SENTRY_SPLAT_POWER_MPS,
    ABILITY_SENTRY_TARGET_RANGE_M, ABILITY_SLINGSHOT_GATHER_RADIUS_M,
    ABILITY_SLINGSHOT_LAUNCH_RANGE_M, ABILITY_SLINGSHOT_LAUNCH_SPEED_MPS,
    ABILITY_SLINGSHOT_LAUNCH_UP_MPS, ABILITY_SLINGSHOT_LOAD_DELAY_SECS,
    ABILITY_SLINGSHOT_PLACE_DIST_M, ABILITY_SNOWGLOBE_CHIME_POP_MPS,
    ABILITY_SNOWGLOBE_CROSSWIND_MPS, ABILITY_SNOWGLOBE_DURATION_SECS, ABILITY_SNOWGLOBE_RADIUS_M,
    ABILITY_SNOWGLOBE_UPDRAFT_MPS, ABILITY_STILTS_DURATION_SECS, ABILITY_STILTS_HEIGHT_M,
    ABILITY_STILTS_SPEED_MULT, ABILITY_STILTS_SWEEP_POWER_MPS, ABILITY_STILTS_SWEEP_RADIUS_M,
    ABILITY_STORMCLOUD_DRIFT_SPEED_MPS, ABILITY_STORMCLOUD_DURATION_SECS,
    ABILITY_STORMCLOUD_ZAP_INTERVAL_SECS, ABILITY_STORMCLOUD_ZAP_POWER_MPS,
    ABILITY_STORMCLOUD_ZAP_RADIUS_M, ABILITY_STUNT_KITE_ALTITUDE_M,
    ABILITY_STUNT_KITE_CLOTHESLINE_MPS, ABILITY_STUNT_KITE_DURATION_SECS,
    ABILITY_STUNT_KITE_PULL_SPEED_MPS, ABILITY_STUNT_KITE_SPEED_MULT,
    ABILITY_STUNT_KITE_TAIL_REACH_M, ABILITY_STUNT_RAMP_BOOST_SPEED_MPS,
    ABILITY_STUNT_RAMP_BOOST_UP_MPS, ABILITY_STUNT_RAMP_LENGTH_M, ABILITY_STUNT_RAMP_LIFETIME_SECS,
    ABILITY_STUNT_RAMP_MAX_LIVE, ABILITY_STUNT_RAMP_PLACE_DIST_M, ABILITY_STUNT_RAMP_WIDTH_M,
    ABILITY_TAP_DANCE_BEAT_INTERVAL_SECS, ABILITY_TAP_DANCE_DURATION_SECS,
    ABILITY_TAP_DANCE_FINALE_POWER_MPS, ABILITY_TAP_DANCE_FINALE_RADIUS_M,
    ABILITY_TAP_DANCE_HOP_POWER_MPS, ABILITY_TAP_DANCE_SHOCK_RANGE_M,
    ABILITY_THERMAL_NVG_DART_POWER_MPS, ABILITY_THERMAL_NVG_DART_SPEED_MPS,
    ABILITY_THERMAL_NVG_HALF_ANGLE_DEG, ABILITY_THERMAL_NVG_MAX_TARGETS,
    ABILITY_THERMAL_NVG_RANGE_M, ABILITY_THERMAL_NVG_RIPPLE_INTERVAL_SECS,
    ABILITY_TOASTER_FERRET_POP_Y_MPS, ABILITY_TOASTER_HEAT_SECS, ABILITY_TOASTER_TOAST_DIAMETER_M,
    ABILITY_TOASTER_TOAST_POWER_MPS, ABILITY_TOASTER_TOAST_SPEED_MPS, ABILITY_TORPEDO_MAX_RANGE_M,
    ABILITY_TORPEDO_SPEED_MPS, ABILITY_TORPEDO_SPOUT_RADIUS_M, ABILITY_TORPEDO_SPOUT_UP_MPS,
    ABILITY_TORPEDO_TURN_RATE_RAD_S, ABILITY_VELCRO_DURATION_SECS, ABILITY_VELCRO_GATHER_RADIUS_M,
    ABILITY_VELCRO_KICK_POWER_MPS, ABILITY_VELCRO_MAX_STACKED, ABILITY_VOLCANO_HOP_IMPULSE_MPS,
    ABILITY_VOLCANO_MORTAR_COUNT, ABILITY_VOLCANO_PUDDLE_LIFETIME_SECS,
    ABILITY_VOLCANO_PUDDLE_RADIUS_M, ABILITY_VOLCANO_SPREAD_RADIUS_M,
    ABILITY_WRECKING_BALL_DIAMETER_M, ABILITY_WRECKING_DURATION_SECS,
    ABILITY_WRECKING_GANTRY_HEIGHT_M, ABILITY_WRECKING_IMPACT_POWER_MPS,
    ABILITY_WRECKING_SWING_SPAN_M, ABILITY_XRAY_DURATION_SECS, ABILITY_XRAY_HALF_ANGLE_DEG,
    ABILITY_XRAY_JOLT_UP_MPS, ABILITY_XRAY_RANGE_M, ABILITY_XRAY_TREASURE_COUNT,
    ABILITY_YOYO_SLEEP_SECS, ABILITY_YOYO_SNAP_PULL_MPS, ABILITY_YOYO_STRING_LENGTH_M,
    ABILITY_YOYO_SWEEP_POWER_MPS, ABILITY_YOYO_SWEEP_RADIUS_M, ABILITY_ZIPLINE_LIFETIME_SECS,
    ABILITY_ZIPLINE_MAX_SPAN_M, ABILITY_ZIPLINE_ZIP_SPEED_MPS, compute_stilts_height_m,
};
use crate::player::gear::catalog::{GearKind, GearMask};
use std::f32::consts::TAU;

// ---------------------------------------------------------------------------
// Canonical ability safety clamps & spatial tuning (SI units)
// ---------------------------------------------------------------------------

/// Maximum linear velocity imparted to the player ferret by any wearable ability.
pub const ABILITY_MAX_FERRET_SPEED_MPS: f32 = 34.0;
/// Maximum linear impulse/velocity imparted to props or NPCs by any wearable ability.
pub const ABILITY_MAX_PROP_IMPULSE_MPS: f32 = 38.0;
/// Maximum forward teleport distance for `WizardHat` (`Arcane Blink`).
pub const ABILITY_MAX_BLINK_DIST_M: f32 = 9.0;
/// Safety clearance kept short of a solid wall hit during `Arcane Blink`.
pub const ABILITY_MIN_BLINK_CLEARANCE_M: f32 = 0.65;
/// Maximum downward sink rate while gliding with `GliderWings`.
pub const ABILITY_GLIDER_MAX_FALL_SPEED_MPS: f32 = 3.2;
/// Target forward cruise speed while gliding with `GliderWings`.
pub const ABILITY_GLIDER_FWD_SPEED_MPS: f32 = 13.5;
/// Glider velocity blend responsiveness in Hz.
pub const ABILITY_GLIDER_BLEND_HZ: f32 = 6.5;

/// Effective range of `GrapplePlunger` (`Plunger Yoink`).
pub const ABILITY_PLUNGER_RANGE_M: f32 = 18.0;
/// Effective range of `LaserVisor` (`Cyclops Zapper`).
pub const ABILITY_LASER_RANGE_M: f32 = 22.0;
/// Cylinder hit radius around the ruby laser beam.
pub const ABILITY_LASER_RADIUS_M: f32 = 1.15;
/// Sphere radius of `SpaceHelmet` (`Zero-G Bubble`).
pub const ABILITY_ZERO_G_RADIUS_M: f32 = 11.0;
/// Upward anti-gravity lift acceleration inside `Zero-G Bubble`.
pub const ABILITY_ZERO_G_LIFT_MPS2: f32 = 12.8;
/// Sphere radius of `MagnetPack` (`Ferret Singularity`).
pub const ABILITY_MAGNET_RADIUS_M: f32 = 12.5;
/// Radial inward suction speed for `MagnetPack`.
pub const ABILITY_MAGNET_PULL_SPEED_MPS: f32 = 10.5;
/// Tangential swirling orbital speed for `MagnetPack`.
pub const ABILITY_MAGNET_ORBIT_SPEED_MPS: f32 = 9.5;
/// Finale outward fling power when `MagnetPack` expires.
pub const ABILITY_MAGNET_FLING_POWER: f32 = 24.0;

/// Wind cone reach for `LeafBlower` (`Gale Force`).
pub const ABILITY_LEAF_BLOWER_RANGE_M: f32 = 11.5;
/// Wind cone half-angle in degrees for `LeafBlower`.
pub const ABILITY_LEAF_BLOWER_HALF_ANGLE_DEG: f32 = 32.0;
/// Acoustic cone reach for `TubaHorn` (`Honk Shockwave`).
pub const ABILITY_TUBA_RANGE_M: f32 = 13.0;
/// Acoustic cone half-angle in degrees for `TubaHorn`.
pub const ABILITY_TUBA_HALF_ANGLE_DEG: f32 = 36.0;
/// Cannonball salvo cone reach for `CaptainHat` (`Broadside Barrage`).
pub const ABILITY_BROADSIDE_RANGE_M: f32 = 16.0;
/// Cannonball salvo cone half-angle in degrees for `CaptainHat`.
pub const ABILITY_BROADSIDE_HALF_ANGLE_DEG: f32 = 24.0;

/// Radial panic shockwave radius for `CrownOfChaos` (`Royal Edict`).
pub const ABILITY_ROYAL_EDICT_RADIUS_M: f32 = 14.0;
/// Radial dizzy-pull radius for `GooglyGlasses` (`Hypno-Dook`).
pub const ABILITY_HYPNO_DOOK_RADIUS_M: f32 = 11.0;
/// Radial confetti blast radius for `RedSoloCup` (`Party Popper`).
pub const ABILITY_PARTY_POPPER_RADIUS_M: f32 = 7.5;
/// 360-degree whirlwind melee radius for `GoldenLadle` (`Grand Slam Whack`).
pub const ABILITY_LADLE_WHIRLWIND_RADIUS_M: f32 = 5.5;
/// Pressurized geyser launch radius for `SnorkelMask` (`Tidal Geyser`).
pub const ABILITY_GEYSER_RADIUS_M: f32 = 6.5;
/// Elastic bounce pulse radius for `RubberDuckFloatie` (`Mega Bounce`).
pub const ABILITY_MEGA_BOUNCE_RADIUS_M: f32 = 7.0;
/// Touchdown ground-pound shockwave radius for `SpringBoots` (`Pogo Slam`).
pub const ABILITY_POGO_SLAM_RADIUS_M: f32 = 8.5;

/// World time-dilation scale during `ChronoGoggles` (`Bullet Time`).
pub const ABILITY_TIME_SLOW_SCALE: f32 = 0.22;
/// Maximum duration of `ChronoGoggles` (`Bullet Time`).
pub const ABILITY_TIME_SLOW_SECS: f32 = 5.5;
/// Maximum freeze window of `ChronoStopwatch` (`Time Freeze`).
pub const ABILITY_TIME_STOP_SECS: f32 = 5.5;

/// Maximum simultaneous planted sticky alien octopuses from `SplatienBlaster`.
pub const ABILITY_SPLATIEN_MAX_STUCK: usize = 12;
/// Forward launch speed of each sticky Splatien octopus projectile.
pub const ABILITY_SPLATIEN_LAUNCH_SPEED_MPS: f32 = 24.0;
/// Detonation blast radius of each sticky Splatien octopus.
pub const ABILITY_SPLATIEN_BLAST_RADIUS_M: f32 = 5.2;
/// Detonation blast impulse power of each sticky Splatien octopus.
pub const ABILITY_SPLATIEN_BLAST_POWER_MPS: f32 = 22.0;
/// Swept stick hit detection radius for flying Splatien octopuses.
pub const ABILITY_SPLATIEN_HIT_RADIUS_M: f32 = 0.55;

/// Number of spiraling bottle-rockets fired per `FireworksPack` (`Skyrocket Salvo`).
pub const ABILITY_FIREWORKS_COUNT: usize = 5;
/// Forward cruise speed of `FireworksPack` bottle-rockets.
pub const ABILITY_FIREWORKS_SPEED_MPS: f32 = 19.5;
/// Explosion blast radius of each `FireworksPack` rocket burst.
pub const ABILITY_FIREWORKS_BLAST_RADIUS_M: f32 = 6.0;
/// Explosion blast impulse power of each `FireworksPack` rocket burst.
pub const ABILITY_FIREWORKS_BLAST_POWER_MPS: f32 = 21.0;

/// Dance-floor radius of `DiscoAfro` (`Funky Fever`).
pub const ABILITY_DISCO_RADIUS_M: f32 = 13.0;
/// Active dance duration of `DiscoAfro` (`Funky Fever`).
pub const ABILITY_DISCO_DURATION_SECS: f32 = 4.0;
/// Beat-drop radial pop impulse power when `DiscoAfro` finishes.
pub const ABILITY_DISCO_BEAT_DROP_POWER_MPS: f32 = 19.0;

/// Number of banana peels dropped per `BananaPeelBelt` (`Slip-n-Slide`) activation.
pub const ABILITY_BANANA_DROP_COUNT: usize = 4;
/// Maximum live banana peels on the ground simultaneously.
pub const ABILITY_BANANA_MAX_LIVE: usize = 12;
/// Slip trigger radius around each planted giant banana peel.
pub const ABILITY_BANANA_TRIGGER_RADIUS_M: f32 = 1.15;
/// Cartoon slip-spin impulse imparted to props/NPCs touching a banana peel.
pub const ABILITY_BANANA_SLIP_POWER_MPS: f32 = 19.5;

/// Turbo bowling-roll duration of `BowlingHelmet` (`Ferret Strike!`).
pub const ABILITY_BOWLING_DURATION_SECS: f32 = 1.8;
/// Forward roll speed during `BowlingHelmet` (`Ferret Strike!`).
pub const ABILITY_BOWLING_SPEED_MPS: f32 = 24.0;
/// Pin-scatter collision radius around the rolling ferret.
pub const ABILITY_BOWLING_RADIUS_M: f32 = 2.8;
/// Bowling strike knockback power imparted to struck props and NPCs.
pub const ABILITY_BOWLING_POWER_MPS: f32 = 26.0;

/// Double-pulse seismic stomp radius for `GravityBoots` (`Stomp Quake`).
pub const ABILITY_GRAVITY_STOMP_RADIUS_M: f32 = 11.0;
/// Delay in seconds between seismic lift pulse 1 and outward slam pulse 2.
pub const ABILITY_GRAVITY_STOMP_PHASE2_DELAY_SECS: f32 = 0.35;
/// Upward launch velocity of pulse 1 (~4 m loft height under island gravity).
pub const ABILITY_GRAVITY_STOMP_LIFT_MPS: f32 = 10.5;
/// Outward slam impulse power of pulse 2.
pub const ABILITY_GRAVITY_STOMP_SLAM_POWER_MPS: f32 = 25.0;

/// Effective emerald beam reach of `ShrinkRayGoggles` (`Shrinky Zapper`).
pub const ABILITY_SHRINK_RANGE_M: f32 = 18.0;
/// Cylinder hit radius around the emerald shrink beam.
pub const ABILITY_SHRINK_RADIUS_M: f32 = 1.25;
/// Miniaturized target scale factor applied by `ShrinkRayGoggles`.
pub const ABILITY_SHRINK_SCALE: f32 = 0.40;
/// How long hit props & NPCs remain miniaturized to squeaky toy size.
pub const ABILITY_SHRINK_DURATION_SECS: f32 = 8.0;

/// Rising cyclone funnel radius of `TornadoTail` (`Ferret Twister`).
pub const ABILITY_TORNADO_RADIUS_M: f32 = 11.5;
/// Active cyclone duration of `TornadoTail` (`Ferret Twister`).
pub const ABILITY_TORNADO_DURATION_SECS: f32 = 3.5;
/// Inward radial suction speed inside `TornadoTail`.
pub const ABILITY_TORNADO_PULL_SPEED_MPS: f32 = 9.5;
/// Tangential whip swirl speed inside `TornadoTail`.
pub const ABILITY_TORNADO_SWIRL_SPEED_MPS: f32 = 12.5;
/// Upward helical climb velocity inside `TornadoTail`.
pub const ABILITY_TORNADO_LIFT_MPS: f32 = 6.2;
/// Finale sky-high outward fling power when `TornadoTail` expires.
pub const ABILITY_TORNADO_FLING_POWER_MPS: f32 = 26.0;

const TURBO_CARVE_SPEED_MULT: f32 = 1.42;
const HARD_HAT_RAM_SPEED_MULT: f32 = 1.55;
const HYDRO_DASH_SPEED_MULT: f32 = 1.65;
const BOWLING_STRIKE_SPEED_MULT: f32 = 1.72;
const TORNADO_TWISTER_SPEED_MULT: f32 = 1.28;
const BOUNCY_RAGDOLL_RESTITUTION: f32 = 0.86;
const ZERO_G_MAX_FLOAT_SPEED_MPS: f32 = 9.5;
const ORBIT_MIN_RADIUS_M: f32 = 1.35;
const MAX_STEP_DT_SECS: f32 = 0.10;

/// Specific physics payload emitted when a wearable's `[V]` active ability fires.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AbilityEffectKind {
    PartyPopper {
        radius_m: f32,
        impulse_power: f32,
    },
    TurboCarve {
        duration_secs: f32,
        speed_mult: f32,
        burst_speed_mps: f32,
    },
    GrandSlamWhack {
        radius_m: f32,
        impulse_power: f32,
    },
    WreckingRam {
        duration_secs: f32,
        dash_speed_mps: f32,
        ram_radius_m: f32,
        ram_power: f32,
    },
    ZeroGBubble {
        duration_secs: f32,
        radius_m: f32,
        lift_mps2: f32,
    },
    FizzBoost {
        launch_vel_mps: [f32; 3],
        blast_radius_m: f32,
        blast_power: f32,
        fuel_refill: f32,
    },
    BroadsideBarrage {
        range_m: f32,
        half_angle_cos: f32,
        power: f32,
        up_lift: f32,
    },
    ArcaneBlink {
        blink_dist_m: f32,
        vortex_radius_m: f32,
        vortex_power: f32,
    },
    RoyalEdict {
        radius_m: f32,
        panic_power: f32,
    },
    CyclopsZapper {
        duration_secs: f32,
        range_m: f32,
        radius_m: f32,
        power: f32,
    },
    HypnoDook {
        radius_m: f32,
        pull_speed_mps: f32,
        orbit_speed_mps: f32,
    },
    TidalGeyser {
        radius_m: f32,
        ferret_launch_y_mps: f32,
        prop_power: f32,
    },
    MegaBounce {
        radius_m: f32,
        ferret_bounce_y_mps: f32,
        prop_power: f32,
    },
    FerretSingularity {
        duration_secs: f32,
        radius_m: f32,
        pull_speed_mps: f32,
        orbit_speed_mps: f32,
        fling_power: f32,
    },
    ThermalSoar {
        launch_vel_mps: [f32; 3],
        gust_radius_m: f32,
        gust_power: f32,
    },
    PogoSlam {
        vault_y_mps: f32,
        armed_window_secs: f32,
        slam_radius_m: f32,
        slam_power: f32,
    },
    HydroDash {
        duration_secs: f32,
        dash_speed_mps: f32,
        splash_radius_m: f32,
        splash_power: f32,
    },
    GaleForce {
        duration_secs: f32,
        range_m: f32,
        half_angle_cos: f32,
        power: f32,
        up_lift: f32,
    },
    HonkShockwave {
        range_m: f32,
        half_angle_cos: f32,
        power: f32,
        up_lift: f32,
    },
    PlungerYoink {
        duration_secs: f32,
        range_m: f32,
        pull_speed_mps: f32,
        self_zip_speed_mps: f32,
    },
    BulletTime {
        duration_secs: f32,
        time_scale: f32,
    },
    TimeSlowEndEarly,
    TimeFreeze {
        duration_secs: f32,
    },
    TimeResumeEarly,
    SplatienLaunch {
        launch_speed_mps: f32,
        blast_radius_m: f32,
        blast_power_mps: f32,
        max_stuck: usize,
    },
    SkyrocketSalvo {
        rocket_count: usize,
        speed_mps: f32,
        blast_radius_m: f32,
        blast_power_mps: f32,
    },
    FunkyFever {
        duration_secs: f32,
        radius_m: f32,
        beat_drop_power_mps: f32,
    },
    SlipNSlide {
        peel_count: usize,
        max_live_peels: usize,
        trigger_radius_m: f32,
        slip_power_mps: f32,
        ferret_hop_vel_mps: [f32; 3],
    },
    FerretStrike {
        duration_secs: f32,
        roll_speed_mps: f32,
        strike_radius_m: f32,
        strike_power_mps: f32,
    },
    StompQuake {
        radius_m: f32,
        lift_vel_mps: f32,
        phase2_delay_secs: f32,
        slam_power_mps: f32,
    },
    ShrinkyZapper {
        duration_secs: f32,
        range_m: f32,
        radius_m: f32,
        target_scale: f32,
        shrink_duration_secs: f32,
    },
    FerretTwister {
        duration_secs: f32,
        radius_m: f32,
        pull_speed_mps: f32,
        swirl_speed_mps: f32,
        lift_mps: f32,
        fling_power_mps: f32,
    },
    KaijuGrowthSpurt {
        duration_secs: f32,
        max_scale: f32,
        roar_radius_m: f32,
        roar_power_mps: f32,
        stomp_radius_m: f32,
        stomp_power_mps: f32,
    },
    InvisibleMimeWall {
        place_dist_m: f32,
        width_m: f32,
        height_m: f32,
        duration_secs: f32,
        max_live: usize,
    },
    TelekineticLiftSlam {
        duration_secs: f32,
        range_m: f32,
        half_angle_cos: f32,
        max_targets: usize,
        slam_power_mps: f32,
    },
    PsiCraneSlamEarly {
        slam_power_mps: f32,
    },
    SubZeroFrostBreath {
        duration_secs: f32,
        range_m: f32,
        half_angle_cos: f32,
        slide_power_mps: f32,
        freeze_duration_secs: f32,
    },
    PhysicsMassFlip {
        radius_m: f32,
        duration_secs: f32,
    },
    IridescentBubbleLift {
        bubble_count: usize,
        duration_secs: f32,
        launch_speed_mps: f32,
        trap_radius_m: f32,
        pop_power_mps: f32,
    },
    UnstoppableRedDot {
        duration_secs: f32,
        cast_dist_m: f32,
        attract_radius_m: f32,
    },
    PlasmaBallRicochet {
        duration_secs: f32,
        speed_mult: f32,
        ball_radius_m: f32,
        knockback_radius_m: f32,
        knockback_power_mps: f32,
    },
    WhoopeeRocketBlast {
        launch_vel_mps: [f32; 3],
        stink_radius_m: f32,
        stink_power_mps: f32,
    },
    ExactChangeSkyDrop {
        drop_dist_m: f32,
        drop_height_m: f32,
        mass_kg: f32,
        impact_radius_m: f32,
        impact_power_mps: f32,
        max_live: usize,
    },
    SupersonicSlipstream {
        duration_secs: f32,
        speed_mult: f32,
        dash_speed_mps: f32,
        wake_radius_m: f32,
        wake_pull_mps: f32,
    },
    EarthPillarErupt {
        place_dist_m: f32,
        height_m: f32,
        duration_secs: f32,
        launch_radius_m: f32,
        launch_power_mps: f32,
        max_live: usize,
    },
    MegaHonkKick {
        range_m: f32,
        half_angle_cos: f32,
        punt_power_mps: f32,
        up_lift_mps: f32,
    },
    MidnightBrickSpill {
        brick_count: usize,
        max_live_bricks: usize,
        trigger_radius_m: f32,
        hop_power_mps: f32,
    },
    AutonomousBumpTurbo {
        duration_secs: f32,
        speed_mult: f32,
        cruise_speed_mps: f32,
        bump_radius_m: f32,
        bump_power_mps: f32,
        pivot_deg: f32,
    },
    DoubleKnotOwnLaces {
        radius_m: f32,
        duration_secs: f32,
        dash_speed_mps: f32,
    },
    DualLinkWormhole {
        is_teal: bool,
        cast_range_m: f32,
        portal_radius_m: f32,
        cooldown_secs: f32,
    },
    UnworthyPinHurl {
        launch_speed_mps: f32,
        pin_mass_kg: f32,
        hit_radius_m: f32,
    },
    MjolnirRecall {
        recall_speed_mps: f32,
        sweep_radius_m: f32,
        recall_power_mps: f32,
    },
    SugarSwirlRollUp {
        duration_secs: f32,
        base_radius_m: f32,
        max_radius_m: f32,
        max_stuck: usize,
        fling_power_mps: f32,
    },
    UnexpectedItemEject {
        duration_secs: f32,
        range_m: f32,
        half_angle_cos: f32,
        max_targets: usize,
        eject_y_mps: f32,
        eject_out_mps: f32,
    },
    // Pack 3 Head (50..60)
    SubAtomicShrink {
        duration_secs: f32,
        min_scale: f32,
        speed_mult: f32,
        burst_radius_m: f32,
        burst_power_mps: f32,
    },
    MultiFuzzCloneJutsu {
        duration_secs: f32,
        clone_count: usize,
        bump_radius_m: f32,
        bump_power_mps: f32,
    },
    MegaStaticDischarge {
        range_m: f32,
        max_targets: usize,
        jolt_power_mps: f32,
        arc_duration_secs: f32,
    },
    CockADoodleStampede {
        duration_secs: f32,
        chicken_count: usize,
        run_speed_mps: f32,
        bump_power_mps: f32,
    },
    CandyScrambleBurst {
        candy_count: usize,
        scatter_radius_m: f32,
        attract_radius_m: f32,
        scramble_duration_secs: f32,
    },
    CongaExpressCoupling {
        duration_secs: f32,
        max_coupled: usize,
        couple_radius_m: f32,
        whip_power_mps: f32,
    },
    HoneyTagBeeChase {
        duration_secs: f32,
        cast_range_m: f32,
        swarm_radius_m: f32,
        panic_power_mps: f32,
    },
    BufferingDeadZone {
        duration_secs: f32,
        radius_m: f32,
    },
    AbductionHotline {
        duration_secs: f32,
        radius_m: f32,
        max_targets: usize,
        hover_height_m: f32,
        drop_spin_power_mps: f32,
    },
    AllWayGridlock {
        radius_m: f32,
        brake_shock_power_mps: f32,
    },
    // Pack 3 Face (60..70)
    MomentumTransferSwap {
        range_m: f32,
        half_angle_cos: f32,
        burst_radius_m: f32,
        burst_power_mps: f32,
    },
    QuantumPhaseWalk {
        duration_secs: f32,
        speed_mult: f32,
        pop_radius_m: f32,
        pop_power_mps: f32,
    },
    RapidFirePipGatling {
        duration_secs: f32,
        total_seeds: usize,
        seed_speed_mps: f32,
        seed_range_m: f32,
        seed_impulse_mps: f32,
    },
    TelescopingKazooPoke {
        duration_secs: f32,
        range_m: f32,
        radius_m: f32,
        poke_power_mps: f32,
    },
    StickyFrogTongueLash {
        duration_secs: f32,
        range_m: f32,
        pull_speed_mps: f32,
        whip_power_mps: f32,
    },
    MamaMiaMeatballRoll {
        meatball_count: usize,
        radius_m: f32,
        launch_speed_mps: f32,
        lifetime_secs: f32,
        knockback_power_mps: f32,
    },
    BudgetPoltergeist {
        duration_secs: f32,
        radius_m: f32,
        max_haunted: usize,
    },
    FiveMoreMinutesAlarm {
        nap_duration_secs: f32,
        radius_m: f32,
        alarm_launch_y_mps: f32,
    },
    ViralFreezeFrame {
        duration_secs: f32,
        range_m: f32,
        half_angle_cos: f32,
    },
    ViolationCitationVolley {
        ticket_count: usize,
        range_m: f32,
        ticket_speed_mps: f32,
        weight_impulse_mps: f32,
    },
    // Pack 3 Back (70..80)
    GhostTrailRewind {
        rewind_secs: f32,
        decoy_blast_radius_m: f32,
        decoy_blast_power_mps: f32,
    },
    SlingshotNoodleSnap {
        duration_secs: f32,
        max_stretch_m: f32,
        snap_power_mps: f32,
        anchor_pos_m: [f32; 3],
    },
    ElasticNoodleSnapEarly {
        snap_power_mps: f32,
        anchor_pos_m: [f32; 3],
    },
    DeployableStuntPad {
        place_dist_m: f32,
        pad_radius_m: f32,
        launch_y_mps: f32,
        launch_fwd_mps: f32,
        max_live: usize,
        lifetime_secs: f32,
    },
    VoidInhaleAndBelch {
        duration_secs: f32,
        inhale_radius_m: f32,
        max_stored: usize,
        belch_speed_mps: f32,
    },
    PocketVoidBelchEarly {
        belch_speed_mps: f32,
        max_stored: usize,
    },
    ButteredPopcornBarrage {
        duration_secs: f32,
        kernel_count: usize,
        pop_radius_m: f32,
        pop_power_mps: f32,
    },
    WackyCarLotFlail {
        duration_secs: f32,
        arm_reach_m: f32,
        swat_power_mps: f32,
    },
    TactilePopArmor {
        duration_secs: f32,
        pop_radius_m: f32,
        pop_power_mps: f32,
        max_pops: usize,
    },
    TripleShotOvercaffeinate {
        duration_secs: f32,
        speed_mult: f32,
        crowd_radius_m: f32,
    },
    BarefootShoeHeist {
        dash_speed_mps: f32,
        vacuum_radius_m: f32,
        sock_trap_radius_m: f32,
        trap_power_mps: f32,
    },
    InstantQueueBarrier {
        duration_secs: f32,
        rope_width_m: f32,
        attract_radius_m: f32,
        max_live: usize,
    },
    // Pack 3 Paws (80..90)
    MagneticWallSurge {
        duration_secs: f32,
        speed_mult: f32,
        climb_speed_mps: f32,
        leap_y_mps: f32,
        tug_radius_m: f32,
    },
    SidewaysGravityBubble {
        duration_secs: f32,
        radius_m: f32,
        gravity_accel_mps2: f32,
        pull_dir: [f32; 3],
    },
    FrictionlessSlickLane {
        duration_secs: f32,
        speed_mult: f32,
        lane_length_m: f32,
        lane_radius_m: f32,
        slide_power_mps: f32,
    },
    LightCycleRibbonWall {
        duration_secs: f32,
        speed_mult: f32,
        wall_height_m: f32,
        max_segments: usize,
        segment_lifetime_secs: f32,
    },
    DorsalFinSkimChomp {
        duration_secs: f32,
        speed_mult: f32,
        skim_speed_mps: f32,
        chomp_radius_m: f32,
        chomp_power_mps: f32,
    },
    MusicalAmbushUppercut {
        radius_m: f32,
        uppercut_y_mps: f32,
        outward_power_mps: f32,
        ferret_launch_y_mps: f32,
    },
    PancakePressFlatten {
        radius_m: f32,
        flatten_duration_secs: f32,
        disc_speed_mps: f32,
        disc_power_mps: f32,
    },
    LawnPridePowerStride {
        range_m: f32,
        half_angle_cos: f32,
        mow_power_mps: f32,
        cringe_radius_m: f32,
        cringe_power_mps: f32,
    },
    QuickDrySidewalkTrap {
        puddle_count: usize,
        max_live: usize,
        puddle_radius_m: f32,
        lock_duration_secs: f32,
    },
    FrenziedFerretExcavation {
        duration_secs: f32,
        speed_mult: f32,
        clod_speed_mps: f32,
        clod_radius_m: f32,
        clod_power_mps: f32,
    },
    // Pack 3 Hand (90..100)
    SixBounceRicochetThrow {
        max_bounces: usize,
        disc_speed_mps: f32,
        chain_radius_m: f32,
        hit_power_mps: f32,
    },
    DualObjectEnergyWinch {
        range_m: f32,
        max_pair_dist_m: f32,
        pull_speed_mps: f32,
        duration_secs: f32,
    },
    BuoyancyTieUp {
        range_m: f32,
        max_balloons: u8,
        duration_secs: f32,
        lift_per_balloon_mps2: f32,
    },
    WhippedCreamBullseye {
        range_m: f32,
        pie_speed_mps: f32,
        splat_radius_m: f32,
        blind_duration_secs: f32,
    },
    ContagiousSquawkBounce {
        range_m: f32,
        radius_m: f32,
        bounce_duration_secs: f32,
        slap_power_mps: f32,
    },
    JumbotronMegaPoke {
        range_m: f32,
        radius_m: f32,
        home_run_speed_mps: f32,
        up_lift_mps: f32,
    },
    ClickClickBurgerFlip {
        range_m: f32,
        half_angle_cos: f32,
        flip_y_mps: f32,
        flip_out_mps: f32,
    },
    AutoTunedPowerBallad {
        duration_secs: f32,
        radius_m: f32,
        pulse_power_mps: f32,
    },
    AssetSeizureSlam {
        radius_m: f32,
        slam_power_mps: f32,
        paper_count: usize,
    },
    TenMeterCouponWhip {
        duration_secs: f32,
        range_m: f32,
        half_angle_cos: f32,
        whip_power_mps: f32,
    },
    // Pack 4 Head (100..110)
    ArcadeBumperDrop {
        bumper_count: usize,
        max_live: usize,
        lifetime_secs: f32,
        bumper_radius_m: f32,
        ricochet_speed_mps: f32,
    },
    MiniThunderheadPatrol {
        duration_secs: f32,
        drift_speed_mps: f32,
        zap_radius_m: f32,
        zap_interval_secs: f32,
        zap_power_mps: f32,
    },
    KineticDominoCascade {
        domino_count: usize,
        domino_height_m: f32,
        spacing_m: f32,
        step_delay_secs: f32,
        finale_radius_m: f32,
        finale_power_mps: f32,
    },
    FigureEightOrbitSpike {
        duration_secs: f32,
        scoop_radius_m: f32,
        max_juggled: usize,
        spike_speed_mps: f32,
    },
    JugglerSpikeEarly {
        spike_speed_mps: f32,
    },
    FiveBeatCuckooPunch {
        duration_secs: f32,
        beat_count: usize,
        beat_interval_secs: f32,
        punch_reach_m: f32,
        punch_power_mps: f32,
        gong_radius_m: f32,
        gong_power_mps: f32,
    },
    TurfGeyserBurrow {
        duration_secs: f32,
        speed_mult: f32,
        geyser_radius_m: f32,
        geyser_up_mps: f32,
        geyser_out_mps: f32,
    },
    OrbitalIonSkyStrike {
        lock_delay_secs: f32,
        target_dist_m: f32,
        lure_radius_m: f32,
        beam_height_m: f32,
        beam_radius_m: f32,
        blast_power_mps: f32,
    },
    MarionetteMirrorStrings {
        duration_secs: f32,
        tether_radius_m: f32,
        max_puppets: usize,
        release_pop_mps: f32,
    },
    VtolDownwashHover {
        duration_secs: f32,
        max_altitude_m: f32,
        climb_speed_mps: f32,
        air_steer_speed_mps: f32,
        downwash_radius_m: f32,
        downwash_power_mps: f32,
    },
    MagmaMortarBarrage {
        mortar_count: usize,
        spread_radius_m: f32,
        puddle_radius_m: f32,
        puddle_lifetime_secs: f32,
        hop_impulse_mps: f32,
    },
    // Pack 4 Face (110..120)
    CounterSpinSaturnRings {
        duration_secs: f32,
        inner_radius_m: f32,
        outer_radius_m: f32,
        inner_orbit_mps: f32,
        outer_orbit_mps: f32,
        slingshot_power_mps: f32,
    },
    RibcageScanLootPop {
        duration_secs: f32,
        range_m: f32,
        half_angle_cos: f32,
        jolt_up_mps: f32,
        treasure_count: usize,
    },
    BiddingWarScrum {
        duration_secs: f32,
        attract_radius_m: f32,
        gavel_blast_radius_m: f32,
        gavel_blast_power_mps: f32,
    },
    ClockworkHomingTorpedo {
        max_range_m: f32,
        speed_mps: f32,
        turn_rate_rad_s: f32,
        spout_radius_m: f32,
        spout_up_mps: f32,
    },
    AnaglyphEchoSnap {
        duration_secs: f32,
        radius_m: f32,
        split_offset_m: f32,
        snap_up_mps: f32,
        snap_out_mps: f32,
    },
    SculptureClusterWeld {
        duration_secs: f32,
        weld_radius_m: f32,
        max_welded: usize,
        spin_impulse_mps: f32,
    },
    AnvilAirMailSnipe {
        max_range_m: f32,
        half_angle_cos: f32,
        drop_height_m: f32,
        anvil_mass_kg: f32,
        impact_radius_m: f32,
        impact_power_mps: f32,
    },
    ExpandingFoamHills {
        mound_count: usize,
        start_radius_m: f32,
        max_radius_m: f32,
        lifetime_secs: f32,
        bounce_power_mps: f32,
    },
    BreadcrumbMarchingBand {
        duration_secs: f32,
        recruit_radius_m: f32,
        max_marchers: usize,
        starburst_power_mps: f32,
    },
    ThermalMicroDartRipple {
        range_m: f32,
        half_angle_cos: f32,
        max_targets: usize,
        ripple_interval_secs: f32,
        dart_speed_mps: f32,
        dart_power_mps: f32,
    },
    // Pack 4 Back (120..130)
    FulcrumCatapultSeesaw {
        place_dist_m: f32,
        plank_length_m: f32,
        launch_height_m: f32,
        launch_y_mps: f32,
        max_live: usize,
        lifetime_secs: f32,
    },
    MotorizedTreadmillStrip {
        place_dist_m: f32,
        belt_length_m: f32,
        belt_width_m: f32,
        belt_speed_mps: f32,
        max_live: usize,
        lifetime_secs: f32,
    },
    DoubleToastPopLaunch {
        heat_delay_secs: f32,
        toast_diameter_m: f32,
        toast_speed_mps: f32,
        toast_power_mps: f32,
        ferret_pop_y_mps: f32,
    },
    FigureEightParasailSwoop {
        duration_secs: f32,
        kite_altitude_m: f32,
        pull_speed_mps: f32,
        tail_reach_m: f32,
        clothesline_power_mps: f32,
    },
    ZiplineAnchorPostA {
        anchor_pos_m: [f32; 3],
        max_span_m: f32,
        cable_lifetime_secs: f32,
        zip_speed_mps: f32,
    },
    ZiplineAnchorPostB {
        post_a_pos_m: [f32; 3],
        post_b_pos_m: [f32; 3],
        max_span_m: f32,
        cable_lifetime_secs: f32,
        zip_speed_mps: f32,
    },
    RainbowPaintballTurret {
        place_dist_m: f32,
        target_range_m: f32,
        fire_interval_secs: f32,
        ball_speed_mps: f32,
        splat_power_mps: f32,
        max_live: usize,
        lifetime_secs: f32,
    },
    DeployableBoosterRamp {
        place_dist_m: f32,
        ramp_length_m: f32,
        ramp_width_m: f32,
        boost_speed_mps: f32,
        boost_up_mps: f32,
        max_live: usize,
        lifetime_secs: f32,
    },
    CompoundingCastlePad {
        place_dist_m: f32,
        pad_size_m: f32,
        base_bounce_y_mps: f32,
        bounce_growth_mult: f32,
        lifetime_secs: f32,
    },
    PassTheBombPanic {
        cast_range_m: f32,
        fuse_secs: f32,
        pass_radius_m: f32,
        base_blast_radius_m: f32,
        base_blast_power_mps: f32,
        power_per_pass_mps: f32,
    },
    SupersonicVacuumTunnel {
        range_m: f32,
        slug_radius_m: f32,
        slug_power_mps: f32,
        implode_delay_secs: f32,
        vacuum_radius_m: f32,
        vacuum_pull_mps: f32,
    },
    // Pack 4 Paws (130..140)
    FigureEightIceTrail {
        carve_duration_secs: f32,
        speed_mult: f32,
        max_tiles: usize,
        tile_radius_m: f32,
        tile_lifetime_secs: f32,
        spin_slide_power_mps: f32,
    },
    PinballPlungerChainDash {
        duration_secs: f32,
        base_dash_speed_mps: f32,
        ricochet_speed_mult: f32,
        max_bounces: usize,
        bump_radius_m: f32,
        bump_power_mps: f32,
    },
    QuicksandVortexBurp {
        duration_secs: f32,
        radius_m: f32,
        swirl_speed_mps: f32,
        pull_speed_mps: f32,
        burp_up_mps: f32,
    },
    VelcroJengaStack {
        duration_secs: f32,
        gather_radius_m: f32,
        max_stacked: usize,
        kick_power_mps: f32,
    },
    VelcroTowerKickEarly {
        kick_power_mps: f32,
    },
    CometHoverDiveBomb {
        rocket_height_m: f32,
        launch_y_mps: f32,
        hover_secs: f32,
        dive_speed_mps: f32,
        crater_radius_m: f32,
        crater_power_mps: f32,
    },
    FourBeatTapSequencer {
        duration_secs: f32,
        beat_interval_secs: f32,
        shock_range_m: f32,
        hop_power_mps: f32,
        finale_radius_m: f32,
        finale_power_mps: f32,
    },
    CoasterLoopLaunch {
        loop_radius_m: f32,
        track_lifetime_secs: f32,
        loop_duration_secs: f32,
        exit_speed_mps: f32,
    },
    TelescopingCircusStilts {
        duration_secs: f32,
        stilt_height_m: f32,
        speed_mult: f32,
        sweep_radius_m: f32,
        sweep_power_mps: f32,
    },
    TwinArcadeFlippers {
        place_dist_m: f32,
        paddle_length_m: f32,
        lifetime_secs: f32,
        whip_power_mps: f32,
        up_lift_mps: f32,
    },
    GlassyBubbleElevator {
        column_height_m: f32,
        column_radius_m: f32,
        lifetime_secs: f32,
        ascent_speed_mps: f32,
    },
    // Pack 4 Hand (140..150)
    AnglerCastBobber {
        cast_range_m: f32,
        bobber_speed_mps: f32,
        reel_duration_secs: f32,
        reel_speed_mps: f32,
    },
    AnglerReelYankEarly {
        reel_speed_mps: f32,
    },
    PendulumWreckingCrane {
        duration_secs: f32,
        gantry_height_m: f32,
        ball_diameter_m: f32,
        swing_span_m: f32,
        impact_power_mps: f32,
    },
    CometYoYoSleeper {
        sleep_duration_secs: f32,
        string_length_m: f32,
        sweep_radius_m: f32,
        sweep_power_mps: f32,
        snap_pull_mps: f32,
    },
    AlpineCheeseRollChase {
        wheel_diameter_m: f32,
        roll_speed_mps: f32,
        lifetime_secs: f32,
        chase_radius_m: f32,
        bump_power_mps: f32,
    },
    AccordionHaymakerTrap {
        place_dist_m: f32,
        max_live: usize,
        lifetime_secs: f32,
        trigger_radius_m: f32,
        punch_reach_m: f32,
        haymaker_power_mps: f32,
    },
    SymphonyStaffCrescendo {
        duration_secs: f32,
        radius_m: f32,
        max_targets: usize,
        slam_power_mps: f32,
    },
    QuadRotorPartyDrone {
        duration_secs: f32,
        orbit_radius_m: f32,
        dart_interval_secs: f32,
        dart_range_m: f32,
        pop_power_mps: f32,
    },
    BouncePaintRoadStrip {
        place_dist_m: f32,
        strip_length_m: f32,
        strip_width_m: f32,
        max_live: usize,
        lifetime_secs: f32,
        bounce_y_mps: f32,
        ferret_boost_mps: f32,
    },
    TitanPouchSkyTwang {
        place_dist_m: f32,
        load_delay_secs: f32,
        gather_radius_m: f32,
        launch_range_m: f32,
        launch_speed_mps: f32,
        launch_up_mps: f32,
    },
    BlizzardSnowglobeShake {
        duration_secs: f32,
        radius_m: f32,
        updraft_mps: f32,
        crosswind_mps: f32,
        chime_pop_power_mps: f32,
    },
}

/// Complete activation command returned by [`AbilityRuntimeState::try_trigger`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AbilityActivation {
    pub kind: GearKind,
    pub ability_name: &'static str,
    pub origin_m: [f32; 3],
    pub dir: [f32; 3],
    pub cooldown_secs: f32,
    pub chaos_points: u64,
    pub accent_rgb: [f32; 3],
    pub effect: AbilityEffectKind,
}

/// Per-tick sustained field flags and one-shot transition events emitted by [`AbilityRuntimeState::step`].
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct AbilityTickOutcome {
    pub zero_g_active: bool,
    pub zero_g_center_m: [f32; 3],
    pub magnet_active: bool,
    pub magnet_just_ended_fling: bool,
    pub leaf_blower_active: bool,
    pub hard_hat_ram_active: bool,
    pub turbo_carve_active: bool,
    pub hydro_dash_active: bool,
    pub laser_beam_active: bool,
    pub laser_origin_m: [f32; 3],
    pub laser_dir: [f32; 3],
    pub plunger_tether_active: bool,
    pub plunger_target_m: [f32; 3],
    pub pogo_slam_landed: bool,
    pub time_slow_active: bool,
    pub time_slow_just_ended: bool,
    pub time_stop_active: bool,
    pub time_stop_just_ended: bool,
    /// Effective world time scale (`0.0` = frozen, `0.22` = bullet time, `1.0` = normal).
    pub world_time_scale: f32,
    pub disco_active: bool,
    pub disco_center_m: [f32; 3],
    pub disco_just_ended_drop: bool,
    pub bowling_roll_active: bool,
    pub gravity_stomp_phase2_fired: bool,
    pub gravity_stomp_center_m: [f32; 3],
    pub tornado_active: bool,
    pub tornado_just_ended_fling: bool,
    pub shrink_beam_active: bool,
    pub shrink_origin_m: [f32; 3],
    pub shrink_dir: [f32; 3],
    pub ferretzilla_active: bool,
    pub ferretzilla_scale: f32,
    pub psi_crane_active: bool,
    pub psi_crane_just_slammed: bool,
    pub red_dot_active: bool,
    pub red_dot_pos_m: [f32; 3],
    pub hamster_ball_active: bool,
    pub mach_blur_active: bool,
    pub roomba_active: bool,
    pub mjolnir_out: bool,
    pub katamari_active: bool,
    pub katamari_just_ended_fling: bool,
    pub checkout_scan_active: bool,
    pub cryo_beam_active: bool,
    pub cryo_origin_m: [f32; 3],
    pub cryo_dir: [f32; 3],
    // Pack 3 sustained states & one-shot transition events
    pub nano_noodle_active: bool,
    pub nano_noodle_scale: f32,
    /// Combined visual scale merging `FerretzillaHood` (`1.0..=3.2`) and `NanoNoodleHelmet` (`0.35..=1.0`).
    pub ferret_visual_scale: f32,
    pub shadow_clones_active: bool,
    pub conga_active: bool,
    pub ufo_active: bool,
    pub ufo_center_m: [f32; 3],
    pub phase_shift_active: bool,
    pub phase_shift_just_ended: bool,
    pub pip_gatling_active: bool,
    pub snooze_alarm_active: bool,
    pub snooze_alarm_center_m: [f32; 3],
    pub snooze_alarm_just_rang: bool,
    pub elastic_anchor_active: bool,
    pub elastic_anchor_pos_m: [f32; 3],
    pub elastic_anchor_just_snapped: bool,
    pub pocket_void_active: bool,
    pub pocket_void_just_belched: bool,
    pub popcorn_active: bool,
    pub tube_man_active: bool,
    pub bubble_wrap_active: bool,
    pub espresso_active: bool,
    pub mag_cling_active: bool,
    pub horizon_flip_active: bool,
    pub horizon_flip_center_m: [f32; 3],
    pub horizon_flip_dir: [f32; 3],
    pub slick_lane_active: bool,
    pub hard_light_active: bool,
    pub shark_skim_active: bool,
    pub digging_active: bool,
    pub karaoke_active: bool,
    pub receipt_whip_active: bool,
    // Pack 4 sustained states, ferret-motion hooks & one-shot transition events
    pub stormcloud_active: bool,
    pub juggler_active: bool,
    pub juggler_just_spiked: bool,
    pub mole_burrow_active: bool,
    pub mole_burrow_just_erupted: bool,
    pub orbital_strike_locking: bool,
    pub orbital_strike_just_fired: bool,
    pub orbital_strike_target_m: [f32; 3],
    pub puppeteer_active: bool,
    pub heli_hover_active: bool,
    pub saturn_rings_active: bool,
    pub saturn_rings_just_slingshot: bool,
    pub auction_active: bool,
    pub auction_just_sold: bool,
    pub auction_center_m: [f32; 3],
    pub anaglyph_active: bool,
    pub anaglyph_just_snapped: bool,
    pub anaglyph_center_m: [f32; 3],
    pub parade_active: bool,
    pub parade_just_dismissed: bool,
    pub toaster_heating: bool,
    pub toaster_just_popped: bool,
    pub stunt_kite_active: bool,
    pub zipline_post_a_active: bool,
    pub zipline_post_a_pos_m: [f32; 3],
    pub rail_implode_just_fired: bool,
    pub rail_origin_m: [f32; 3],
    pub rail_dir: [f32; 3],
    pub ice_rink_carve_active: bool,
    pub octo_chain_active: bool,
    pub quicksand_active: bool,
    pub quicksand_just_burped: bool,
    pub quicksand_center_m: [f32; 3],
    pub velcro_tower_active: bool,
    pub velcro_tower_just_kicked: bool,
    pub meteor_hover_active: bool,
    pub meteor_dive_just_triggered: bool,
    pub tap_dance_active: bool,
    pub tap_dance_just_finished: bool,
    pub coaster_loop_active: bool,
    pub coaster_loop_just_exited: bool,
    pub stilts_active: bool,
    pub stilts_height_m: f32,
    pub fishing_active: bool,
    pub fishing_hooked: bool,
    pub fishing_just_reeled: bool,
    pub yoyo_sleep_active: bool,
    pub yoyo_just_snapped: bool,
    pub maestro_active: bool,
    pub maestro_just_crescendo: bool,
    pub party_drone_active: bool,
    pub snowglobe_active: bool,
    pub snowglobe_just_popped: bool,
    pub snowglobe_center_m: [f32; 3],
    /// Temporary locomotion speed multiplier (`1.0` when no speed-burst ability is running).
    pub active_speed_mult: f32,
}

/// Live runtime timers for all 150 wearable cooldowns and active sustained ability fields.
#[derive(Debug, Clone, PartialEq)]
pub struct AbilityRuntimeState {
    pub cooldowns_secs: [f32; GearKind::COUNT],
    pub zero_g_bubble_secs: f32,
    pub zero_g_center_m: [f32; 3],
    pub magnet_vortex_secs: f32,
    pub leaf_blower_secs: f32,
    pub hard_hat_ram_secs: f32,
    pub turbo_carve_secs: f32,
    pub hydro_dash_secs: f32,
    pub laser_beam_secs: f32,
    pub laser_origin_m: [f32; 3],
    pub laser_dir: [f32; 3],
    pub plunger_tether_secs: f32,
    pub plunger_target_m: [f32; 3],
    pub pogo_slam_armed_secs: f32,
    pub pogo_was_airborne: bool,
    pub time_slow_secs: f32,
    pub time_stop_secs: f32,
    pub disco_secs: f32,
    pub disco_center_m: [f32; 3],
    pub bowling_roll_secs: f32,
    pub gravity_stomp_phase2_secs: f32,
    pub gravity_stomp_center_m: [f32; 3],
    pub tornado_secs: f32,
    pub shrink_beam_secs: f32,
    pub shrink_origin_m: [f32; 3],
    pub shrink_dir: [f32; 3],
    pub ferretzilla_secs: f32,
    pub psi_crane_secs: f32,
    pub red_dot_secs: f32,
    pub red_dot_pos_m: [f32; 3],
    pub hamster_ball_secs: f32,
    pub mach_blur_secs: f32,
    pub roomba_secs: f32,
    pub mjolnir_out: bool,
    pub katamari_secs: f32,
    pub checkout_scan_secs: f32,
    pub cryo_beam_secs: f32,
    pub cryo_origin_m: [f32; 3],
    pub cryo_dir: [f32; 3],
    pub portal_next_is_teal: bool,
    // Pack 3 sustained timers & world anchors
    pub nano_noodle_secs: f32,
    pub shadow_clones_secs: f32,
    pub conga_secs: f32,
    pub ufo_secs: f32,
    pub ufo_center_m: [f32; 3],
    pub phase_shift_secs: f32,
    pub pip_gatling_secs: f32,
    pub snooze_alarm_secs: f32,
    pub snooze_alarm_center_m: [f32; 3],
    pub elastic_anchor_secs: f32,
    pub elastic_anchor_pos_m: [f32; 3],
    pub pocket_void_secs: f32,
    pub popcorn_secs: f32,
    pub tube_man_secs: f32,
    pub bubble_wrap_secs: f32,
    pub espresso_secs: f32,
    pub mag_cling_secs: f32,
    pub horizon_flip_secs: f32,
    pub horizon_flip_center_m: [f32; 3],
    pub horizon_flip_dir: [f32; 3],
    pub slick_lane_secs: f32,
    pub hard_light_secs: f32,
    pub shark_skim_secs: f32,
    pub digging_secs: f32,
    pub karaoke_secs: f32,
    pub receipt_whip_secs: f32,
    // Pack 4 sustained timers, motion hooks & world anchors
    pub stormcloud_secs: f32,
    pub juggler_active_secs: f32,
    pub mole_burrow_secs: f32,
    pub orbital_strike_delay_secs: f32,
    pub orbital_strike_target_m: [f32; 3],
    pub puppeteer_secs: f32,
    pub heli_hover_secs: f32,
    pub saturn_rings_secs: f32,
    pub auction_secs: f32,
    pub auction_center_m: [f32; 3],
    pub anaglyph_secs: f32,
    pub anaglyph_center_m: [f32; 3],
    pub parade_active_secs: f32,
    pub toaster_heat_secs: f32,
    pub stunt_kite_secs: f32,
    pub zipline_post_a_active: bool,
    pub zipline_post_a_pos_m: [f32; 3],
    pub rail_implode_delay_secs: f32,
    pub rail_origin_m: [f32; 3],
    pub rail_dir: [f32; 3],
    pub ice_rink_carve_secs: f32,
    pub octo_chain_secs: f32,
    pub quicksand_secs: f32,
    pub quicksand_center_m: [f32; 3],
    pub velcro_tower_active_secs: f32,
    pub meteor_hover_secs: f32,
    pub tap_dance_secs: f32,
    pub coaster_loop_secs: f32,
    pub stilts_secs: f32,
    pub fishing_hooked: bool,
    pub fishing_reel_secs: f32,
    pub yoyo_sleep_secs: f32,
    pub maestro_secs: f32,
    pub party_drone_secs: f32,
    pub snowglobe_secs: f32,
    pub snowglobe_center_m: [f32; 3],
}

impl Default for AbilityRuntimeState {
    fn default() -> Self {
        Self::new()
    }
}

impl AbilityRuntimeState {
    /// Construct a fresh runtime with all 150 wearables ready immediately.
    pub fn new() -> Self {
        Self {
            cooldowns_secs: [0.0; GearKind::COUNT],
            zero_g_bubble_secs: 0.0,
            zero_g_center_m: [0.0; 3],
            magnet_vortex_secs: 0.0,
            leaf_blower_secs: 0.0,
            hard_hat_ram_secs: 0.0,
            turbo_carve_secs: 0.0,
            hydro_dash_secs: 0.0,
            laser_beam_secs: 0.0,
            laser_origin_m: [0.0; 3],
            laser_dir: [0.0, 0.0, 1.0],
            plunger_tether_secs: 0.0,
            plunger_target_m: [0.0; 3],
            pogo_slam_armed_secs: 0.0,
            pogo_was_airborne: false,
            time_slow_secs: 0.0,
            time_stop_secs: 0.0,
            disco_secs: 0.0,
            disco_center_m: [0.0; 3],
            bowling_roll_secs: 0.0,
            gravity_stomp_phase2_secs: 0.0,
            gravity_stomp_center_m: [0.0; 3],
            tornado_secs: 0.0,
            shrink_beam_secs: 0.0,
            shrink_origin_m: [0.0; 3],
            shrink_dir: [0.0, 0.0, 1.0],
            ferretzilla_secs: 0.0,
            psi_crane_secs: 0.0,
            red_dot_secs: 0.0,
            red_dot_pos_m: [0.0; 3],
            hamster_ball_secs: 0.0,
            mach_blur_secs: 0.0,
            roomba_secs: 0.0,
            mjolnir_out: false,
            katamari_secs: 0.0,
            checkout_scan_secs: 0.0,
            cryo_beam_secs: 0.0,
            cryo_origin_m: [0.0; 3],
            cryo_dir: [0.0, 0.0, 1.0],
            portal_next_is_teal: false,
            nano_noodle_secs: 0.0,
            shadow_clones_secs: 0.0,
            conga_secs: 0.0,
            ufo_secs: 0.0,
            ufo_center_m: [0.0; 3],
            phase_shift_secs: 0.0,
            pip_gatling_secs: 0.0,
            snooze_alarm_secs: 0.0,
            snooze_alarm_center_m: [0.0; 3],
            elastic_anchor_secs: 0.0,
            elastic_anchor_pos_m: [0.0; 3],
            pocket_void_secs: 0.0,
            popcorn_secs: 0.0,
            tube_man_secs: 0.0,
            bubble_wrap_secs: 0.0,
            espresso_secs: 0.0,
            mag_cling_secs: 0.0,
            horizon_flip_secs: 0.0,
            horizon_flip_center_m: [0.0; 3],
            horizon_flip_dir: [0.0, 0.0, 1.0],
            slick_lane_secs: 0.0,
            hard_light_secs: 0.0,
            shark_skim_secs: 0.0,
            digging_secs: 0.0,
            karaoke_secs: 0.0,
            receipt_whip_secs: 0.0,
            stormcloud_secs: 0.0,
            juggler_active_secs: 0.0,
            mole_burrow_secs: 0.0,
            orbital_strike_delay_secs: 0.0,
            orbital_strike_target_m: [0.0; 3],
            puppeteer_secs: 0.0,
            heli_hover_secs: 0.0,
            saturn_rings_secs: 0.0,
            auction_secs: 0.0,
            auction_center_m: [0.0; 3],
            anaglyph_secs: 0.0,
            anaglyph_center_m: [0.0; 3],
            parade_active_secs: 0.0,
            toaster_heat_secs: 0.0,
            stunt_kite_secs: 0.0,
            zipline_post_a_active: false,
            zipline_post_a_pos_m: [0.0; 3],
            rail_implode_delay_secs: 0.0,
            rail_origin_m: [0.0; 3],
            rail_dir: [0.0, 0.0, 1.0],
            ice_rink_carve_secs: 0.0,
            octo_chain_secs: 0.0,
            quicksand_secs: 0.0,
            quicksand_center_m: [0.0; 3],
            velcro_tower_active_secs: 0.0,
            meteor_hover_secs: 0.0,
            tap_dance_secs: 0.0,
            coaster_loop_secs: 0.0,
            stilts_secs: 0.0,
            fishing_hooked: false,
            fishing_reel_secs: 0.0,
            yoyo_sleep_secs: 0.0,
            maestro_secs: 0.0,
            party_drone_secs: 0.0,
            snowglobe_secs: 0.0,
            snowglobe_center_m: [0.0; 3],
        }
    }

    /// Clear sustained active-ability state for any wearable no longer present in `equipped`.
    /// Returns `true` if `time_stop_secs` or `time_slow_secs` was cancelled so callers can
    /// immediately unfreeze props/NPCs and reset world time scale.
    pub fn clear_for_unequipped(&mut self, equipped: GearMask) -> bool {
        let mut cancelled_time_control = false;
        if self.time_stop_secs > 0.0 && !equipped.contains(GearKind::ChronoStopwatch) {
            self.time_stop_secs = 0.0;
            cancelled_time_control = true;
        }
        if self.time_slow_secs > 0.0 && !equipped.contains(GearKind::ChronoGoggles) {
            self.time_slow_secs = 0.0;
            cancelled_time_control = true;
        }
        if let Some(active_kind) = self.active_sustained_kind()
            && !equipped.contains(active_kind)
        {
            let keep_stop = self.time_stop_secs;
            let keep_slow = self.time_slow_secs;
            self.clear_active_fields();
            self.time_stop_secs = keep_stop;
            self.time_slow_secs = keep_slow;
        }
        // Individual high-priority movement/visual states that may be shadowed by another active kind.
        if self.ferretzilla_secs > 0.0 && !equipped.contains(GearKind::FerretzillaHood) {
            self.ferretzilla_secs = 0.0;
        }
        if self.nano_noodle_secs > 0.0 && !equipped.contains(GearKind::NanoNoodleHelmet) {
            self.nano_noodle_secs = 0.0;
        }
        if self.roomba_secs > 0.0 && !equipped.contains(GearKind::RoombaPaws) {
            self.roomba_secs = 0.0;
        }
        if self.hamster_ball_secs > 0.0 && !equipped.contains(GearKind::HoloHamsterPack) {
            self.hamster_ball_secs = 0.0;
        }
        if self.phase_shift_secs > 0.0 && !equipped.contains(GearKind::PhaseShiftVisor) {
            self.phase_shift_secs = 0.0;
        }
        if self.mag_cling_secs > 0.0 && !equipped.contains(GearKind::MagClingWalkers) {
            self.mag_cling_secs = 0.0;
        }
        cancelled_time_control
    }

    /// Clear all sustained fields (e.g. on teleport or respawn) while preserving or clearing timers.
    pub fn clear_active_fields(&mut self) {
        self.zero_g_bubble_secs = 0.0;
        self.magnet_vortex_secs = 0.0;
        self.leaf_blower_secs = 0.0;
        self.hard_hat_ram_secs = 0.0;
        self.turbo_carve_secs = 0.0;
        self.hydro_dash_secs = 0.0;
        self.laser_beam_secs = 0.0;
        self.plunger_tether_secs = 0.0;
        self.pogo_slam_armed_secs = 0.0;
        self.pogo_was_airborne = false;
        self.time_slow_secs = 0.0;
        self.time_stop_secs = 0.0;
        self.disco_secs = 0.0;
        self.bowling_roll_secs = 0.0;
        self.gravity_stomp_phase2_secs = 0.0;
        self.tornado_secs = 0.0;
        self.shrink_beam_secs = 0.0;
        self.ferretzilla_secs = 0.0;
        self.psi_crane_secs = 0.0;
        self.red_dot_secs = 0.0;
        self.hamster_ball_secs = 0.0;
        self.mach_blur_secs = 0.0;
        self.roomba_secs = 0.0;
        self.mjolnir_out = false;
        self.katamari_secs = 0.0;
        self.checkout_scan_secs = 0.0;
        self.cryo_beam_secs = 0.0;
        self.portal_next_is_teal = false;
        self.nano_noodle_secs = 0.0;
        self.shadow_clones_secs = 0.0;
        self.conga_secs = 0.0;
        self.ufo_secs = 0.0;
        self.phase_shift_secs = 0.0;
        self.pip_gatling_secs = 0.0;
        self.snooze_alarm_secs = 0.0;
        self.elastic_anchor_secs = 0.0;
        self.pocket_void_secs = 0.0;
        self.popcorn_secs = 0.0;
        self.tube_man_secs = 0.0;
        self.bubble_wrap_secs = 0.0;
        self.espresso_secs = 0.0;
        self.mag_cling_secs = 0.0;
        self.horizon_flip_secs = 0.0;
        self.slick_lane_secs = 0.0;
        self.hard_light_secs = 0.0;
        self.shark_skim_secs = 0.0;
        self.digging_secs = 0.0;
        self.karaoke_secs = 0.0;
        self.receipt_whip_secs = 0.0;
        self.stormcloud_secs = 0.0;
        self.juggler_active_secs = 0.0;
        self.mole_burrow_secs = 0.0;
        self.orbital_strike_delay_secs = 0.0;
        self.puppeteer_secs = 0.0;
        self.heli_hover_secs = 0.0;
        self.saturn_rings_secs = 0.0;
        self.auction_secs = 0.0;
        self.anaglyph_secs = 0.0;
        self.parade_active_secs = 0.0;
        self.toaster_heat_secs = 0.0;
        self.stunt_kite_secs = 0.0;
        self.zipline_post_a_active = false;
        self.rail_implode_delay_secs = 0.0;
        self.ice_rink_carve_secs = 0.0;
        self.octo_chain_secs = 0.0;
        self.quicksand_secs = 0.0;
        self.velcro_tower_active_secs = 0.0;
        self.meteor_hover_secs = 0.0;
        self.tap_dance_secs = 0.0;
        self.coaster_loop_secs = 0.0;
        self.stilts_secs = 0.0;
        self.fishing_hooked = false;
        self.fishing_reel_secs = 0.0;
        self.yoyo_sleep_secs = 0.0;
        self.maestro_secs = 0.0;
        self.party_drone_secs = 0.0;
        self.snowglobe_secs = 0.0;
    }

    /// Smoothly eased scale (`1.0..=3.2`) for `FerretzillaHood` (`Kaiju Growth Spurt`).
    pub fn ferretzilla_scale(&self) -> f32 {
        compute_ferretzilla_scale(self.ferretzilla_secs, ABILITY_FERRETZILLA_DURATION_SECS)
    }

    /// Smoothly eased shrunken scale (`0.35..=1.0`) for `NanoNoodleHelmet` (`Sub-Atomic Shrink`).
    pub fn nano_noodle_scale(&self) -> f32 {
        compute_nano_noodle_scale(self.nano_noodle_secs, ABILITY_NANO_NOODLE_DURATION_SECS)
    }

    /// Canonical combined ferret visual scale merging `FerretzillaHood` (`1.0..=3.2`) and
    /// `NanoNoodleHelmet` (`0.35..=1.0`), clamped safely to `0.35..=3.2`.
    pub fn ferret_visual_scale(&self) -> f32 {
        (self.ferretzilla_scale() * self.nano_noodle_scale())
            .clamp(ABILITY_NANO_NOODLE_MIN_SCALE, ABILITY_FERRETZILLA_MAX_SCALE)
    }

    /// Update whether `MjolnirHammer` is currently pinned in the world and ready for `[V]` recall.
    pub fn set_mjolnir_out(&mut self, out: bool) {
        self.mjolnir_out = out;
    }

    /// Update remaining subterranean burrow timer for `MoleMinerHelmet`.
    pub fn set_mole_burrow_secs(&mut self, secs: f32) {
        self.mole_burrow_secs = if secs.is_finite() { secs.max(0.0) } else { 0.0 };
    }

    /// Update remaining VTOL helicopter hover timer for `ChopperBeanie`.
    pub fn set_heli_hover_secs(&mut self, secs: f32) {
        self.heli_hover_secs = if secs.is_finite() { secs.max(0.0) } else { 0.0 };
    }

    /// Update remaining telescoping stilt timer for `CircusStiltPaws`.
    pub fn set_stilts_secs(&mut self, secs: f32) {
        self.stilts_secs = if secs.is_finite() { secs.max(0.0) } else { 0.0 };
    }

    /// Smoothly eased telescoping stilt elevation (`0.0..=ABILITY_STILTS_HEIGHT_M`).
    pub fn stilts_height_m(&self) -> f32 {
        compute_stilts_height_m(self.stilts_secs, ABILITY_STILTS_DURATION_SECS)
    }

    /// Update remaining comet targeting-hover timer for `MeteorCraterBoots`.
    pub fn set_meteor_hover_secs(&mut self, secs: f32) {
        self.meteor_hover_secs = if secs.is_finite() { secs.max(0.0) } else { 0.0 };
    }

    /// Update `ZiplineSpoolPack` Post A anchor flag and world position.
    pub fn set_zipline_post_a(&mut self, active: bool, pos_m: [f32; 3]) {
        self.zipline_post_a_active = active;
        if is_finite_vec3(pos_m) {
            self.zipline_post_a_pos_m = pos_m;
        }
    }

    /// Update whether `ZiplineSpoolPack` Post A is currently anchored awaiting Post B.
    pub fn set_zipline_post_a_active(&mut self, active: bool) {
        self.zipline_post_a_active = active;
    }

    /// Update remaining juggling orbit timer for `JugglerJesterCap`.
    pub fn set_juggler_active_secs(&mut self, secs: f32) {
        self.juggler_active_secs = if secs.is_finite() { secs.max(0.0) } else { 0.0 };
    }

    /// Update remaining marching-band parade timer for `HypnoParadeSpecs`.
    pub fn set_parade_active_secs(&mut self, secs: f32) {
        self.parade_active_secs = if secs.is_finite() { secs.max(0.0) } else { 0.0 };
    }

    /// Update remaining Jenga stack timer for `VelcroStackSocks`.
    pub fn set_velcro_tower_active_secs(&mut self, secs: f32) {
        self.velcro_tower_active_secs = if secs.is_finite() { secs.max(0.0) } else { 0.0 };
    }

    /// Update whether `AnglerFishingRod`'s bobber currently has a live target hooked.
    pub fn set_fishing_hooked(&mut self, hooked: bool) {
        self.fishing_hooked = hooked;
        if !hooked {
            self.fishing_reel_secs = 0.0;
        }
    }

    /// Update the live world-space projection point for `RedDotSpecs` (`Unstoppable Red Dot`).
    pub fn set_red_dot_pos(&mut self, pos_m: [f32; 3]) {
        if is_finite_vec3(pos_m) {
            self.red_dot_pos_m = pos_m;
        }
    }

    /// Current canonical world time scale (`0.0` when Time Freeze is active,
    /// `ABILITY_TIME_SLOW_SCALE` (`0.22`) when Bullet Time is active, else `1.0`).
    pub fn world_time_scale(&self) -> f32 {
        if self.time_stop_secs > 0.0 {
            0.0
        } else if self.time_slow_secs > 0.0 {
            ABILITY_TIME_SLOW_SCALE
        } else {
            1.0
        }
    }

    /// Returns `true` while `ChronoStopwatch` (`Time Freeze`) is actively freezing world time.
    pub fn is_time_stopped(&self) -> bool {
        self.time_stop_secs > 0.0
    }

    /// Returns `true` while `ChronoGoggles` (`Bullet Time`) is slowing world time (and not frozen).
    pub fn is_time_slowed(&self) -> bool {
        self.time_stop_secs <= 0.0 && self.time_slow_secs > 0.0
    }

    /// Returns `true` when pressing `[V]` on `kind` will immediately trigger an early release,
    /// early slam, snap, belch, recall, spike, post-B anchor, tower kick, or reel-in.
    pub fn can_toggle_early(&self, kind: GearKind) -> bool {
        (kind == GearKind::ChronoGoggles && self.time_slow_secs > 0.0)
            || (kind == GearKind::ChronoStopwatch && self.time_stop_secs > 0.0)
            || (kind == GearKind::PsiCraneVisor && self.psi_crane_secs > 0.0)
            || (kind == GearKind::MjolnirHammer && self.mjolnir_out)
            || (kind == GearKind::ElasticNoodleRig && self.elastic_anchor_secs > 0.0)
            || (kind == GearKind::PocketVoidPack && self.pocket_void_secs > 0.0)
            || (kind == GearKind::JugglerJesterCap && self.juggler_active_secs > 0.0)
            || (kind == GearKind::ZiplineSpoolPack && self.zipline_post_a_active)
            || (kind == GearKind::VelcroStackSocks && self.velcro_tower_active_secs > 0.0)
            || (kind == GearKind::AnglerFishingRod
                && (self.fishing_hooked || self.fishing_reel_secs > 0.0))
    }

    /// Reset both cooldowns and sustained fields to fresh defaults.
    pub fn reset(&mut self) {
        self.cooldowns_secs = [0.0; GearKind::COUNT];
        self.clear_active_fields();
    }

    /// Remaining cooldown in seconds for `kind` (`0.0` means ready).
    pub fn cooldown_remaining(&self, kind: GearKind) -> f32 {
        self.cooldowns_secs[kind as usize].max(0.0)
    }

    /// Normalized cooldown fraction in `0.0..=1.0` (`0.0` = ready, `1.0` = just triggered).
    pub fn cooldown_fraction(&self, kind: GearKind) -> f32 {
        let total = kind.spec().cooldown_secs.max(0.01);
        (self.cooldown_remaining(kind) / total).clamp(0.0, 1.0)
    }

    /// Returns `true` when `kind` is off cooldown and ready to activate.
    pub fn is_ready(&self, kind: GearKind) -> bool {
        self.cooldown_remaining(kind) <= 0.0
    }

    /// Record the world anchor struck by `GrapplePlunger` so visuals can draw the taut rope.
    pub fn set_plunger_target(&mut self, target_m: [f32; 3]) {
        if is_finite_vec3(target_m) {
            self.plunger_target_m = target_m;
        }
    }

    /// Return the highest-priority currently sustained wearable for attachment animation feedback.
    pub fn active_sustained_kind(&self) -> Option<GearKind> {
        if self.laser_beam_secs > 0.0 {
            Some(GearKind::LaserVisor)
        } else if self.shrink_beam_secs > 0.0 {
            Some(GearKind::ShrinkRayGoggles)
        } else if self.cryo_beam_secs > 0.0 {
            Some(GearKind::CryoBreathMask)
        } else if self.psi_crane_secs > 0.0 {
            Some(GearKind::PsiCraneVisor)
        } else if self.checkout_scan_secs > 0.0 {
            Some(GearKind::CheckoutScanner)
        } else if self.katamari_secs > 0.0 {
            Some(GearKind::KatamariCone)
        } else if self.hamster_ball_secs > 0.0 {
            Some(GearKind::HoloHamsterPack)
        } else if self.mach_blur_secs > 0.0 {
            Some(GearKind::MachSneakers)
        } else if self.roomba_secs > 0.0 {
            Some(GearKind::RoombaPaws)
        } else if self.ferretzilla_secs > 0.0 {
            Some(GearKind::FerretzillaHood)
        } else if self.red_dot_secs > 0.0 {
            Some(GearKind::RedDotSpecs)
        } else if self.tornado_secs > 0.0 {
            Some(GearKind::TornadoTail)
        } else if self.bowling_roll_secs > 0.0 {
            Some(GearKind::BowlingHelmet)
        } else if self.disco_secs > 0.0 {
            Some(GearKind::DiscoAfro)
        } else if self.magnet_vortex_secs > 0.0 {
            Some(GearKind::MagnetPack)
        } else if self.leaf_blower_secs > 0.0 {
            Some(GearKind::LeafBlower)
        } else if self.zero_g_bubble_secs > 0.0 {
            Some(GearKind::SpaceHelmet)
        } else if self.hard_hat_ram_secs > 0.0 {
            Some(GearKind::HardHat)
        } else if self.hydro_dash_secs > 0.0 {
            Some(GearKind::MoonFlippers)
        } else if self.turbo_carve_secs > 0.0 {
            Some(GearKind::YellowRollerSkates)
        } else if self.plunger_tether_secs > 0.0 {
            Some(GearKind::GrapplePlunger)
        } else if self.pogo_slam_armed_secs > 0.0 {
            Some(GearKind::SpringBoots)
        } else if self.time_stop_secs > 0.0 {
            Some(GearKind::ChronoStopwatch)
        } else if self.time_slow_secs > 0.0 {
            Some(GearKind::ChronoGoggles)
        } else if self.receipt_whip_secs > 0.0 {
            Some(GearKind::EndlessReceipt)
        } else if self.karaoke_secs > 0.0 {
            Some(GearKind::KaraokeMic)
        } else if self.pip_gatling_secs > 0.0 {
            Some(GearKind::WatermelonSmile)
        } else if self.elastic_anchor_secs > 0.0 {
            Some(GearKind::ElasticNoodleRig)
        } else if self.pocket_void_secs > 0.0 {
            Some(GearKind::PocketVoidPack)
        } else if self.tube_man_secs > 0.0 {
            Some(GearKind::TubeManPack)
        } else if self.bubble_wrap_secs > 0.0 {
            Some(GearKind::BubbleWrapCape)
        } else if self.popcorn_secs > 0.0 {
            Some(GearKind::PopcornKettlePack)
        } else if self.espresso_secs > 0.0 {
            Some(GearKind::EspressoIvPack)
        } else if self.phase_shift_secs > 0.0 {
            Some(GearKind::PhaseShiftVisor)
        } else if self.snooze_alarm_secs > 0.0 {
            Some(GearKind::SnoozeSleepMask)
        } else if self.ufo_secs > 0.0 {
            Some(GearKind::TinfoilHat)
        } else if self.shadow_clones_secs > 0.0 {
            Some(GearKind::ShadowDookHeadband)
        } else if self.conga_secs > 0.0 {
            Some(GearKind::ConductorCap)
        } else if self.nano_noodle_secs > 0.0 {
            Some(GearKind::NanoNoodleHelmet)
        } else if self.shark_skim_secs > 0.0 {
            Some(GearKind::SharkChompSlippers)
        } else if self.hard_light_secs > 0.0 {
            Some(GearKind::HardLightPaws)
        } else if self.horizon_flip_secs > 0.0 {
            Some(GearKind::HorizonFlipperPaws)
        } else if self.slick_lane_secs > 0.0 {
            Some(GearKind::ZeroFrictionBooties)
        } else if self.mag_cling_secs > 0.0 {
            Some(GearKind::MagClingWalkers)
        } else if self.digging_secs > 0.0 {
            Some(GearKind::DiggingPaws)
        } else if self.heli_hover_secs > 0.0 {
            Some(GearKind::ChopperBeanie)
        } else if self.mole_burrow_secs > 0.0 {
            Some(GearKind::MoleMinerHelmet)
        } else if self.coaster_loop_secs > 0.0 {
            Some(GearKind::CoasterLoopSkates)
        } else if self.meteor_hover_secs > 0.0 {
            Some(GearKind::MeteorCraterBoots)
        } else if self.stilts_secs > 0.0 {
            Some(GearKind::CircusStiltPaws)
        } else if self.stunt_kite_secs > 0.0 {
            Some(GearKind::StuntKitePack)
        } else if self.octo_chain_secs > 0.0 {
            Some(GearKind::SuctionOctoPaws)
        } else if self.ice_rink_carve_secs > 0.0 {
            Some(GearKind::IceRinkBlades)
        } else if self.saturn_rings_secs > 0.0 {
            Some(GearKind::KaleidoscopeGoggles)
        } else if self.snowglobe_secs > 0.0 {
            Some(GearKind::ChaosSnowglobe)
        } else if self.maestro_secs > 0.0 {
            Some(GearKind::MaestroBaton)
        } else if self.juggler_active_secs > 0.0 {
            Some(GearKind::JugglerJesterCap)
        } else if self.puppeteer_secs > 0.0 {
            Some(GearKind::PuppeteerBeret)
        } else if self.parade_active_secs > 0.0 {
            Some(GearKind::HypnoParadeSpecs)
        } else if self.velcro_tower_active_secs > 0.0 {
            Some(GearKind::VelcroStackSocks)
        } else if self.tap_dance_secs > 0.0 {
            Some(GearKind::TapDanceOxfords)
        } else if self.yoyo_sleep_secs > 0.0 {
            Some(GearKind::CometYoYo)
        } else if self.fishing_hooked || self.fishing_reel_secs > 0.0 {
            Some(GearKind::AnglerFishingRod)
        } else if self.party_drone_secs > 0.0 {
            Some(GearKind::PartyDroneRemote)
        } else if self.stormcloud_secs > 0.0 {
            Some(GearKind::StormcloudBeanie)
        } else if self.anaglyph_secs > 0.0 {
            Some(GearKind::Cinema3DGlasses)
        } else if self.auction_secs > 0.0 {
            Some(GearKind::AuctioneerMonocle)
        } else if self.quicksand_secs > 0.0 {
            Some(GearKind::QuicksandSandals)
        } else if self.toaster_heat_secs > 0.0 {
            Some(GearKind::ChromeToasterPack)
        } else if self.orbital_strike_delay_secs > 0.0 {
            Some(GearKind::OrbitalDishBeanie)
        } else {
            None
        }
    }

    /// Attempt to trigger `kind`'s active `[V]` ability.
    ///
    /// Pressing `[V]` again while `ChronoGoggles` (`Bullet Time`), `ChronoStopwatch`
    /// (`Time Freeze`), `PsiCraneVisor` (`Telekinetic Lift & Slam`), or `MjolnirHammer`
    /// (while pinned in the world) is active immediately emits [`AbilityEffectKind::TimeSlowEndEarly`],
    /// [`AbilityEffectKind::TimeResumeEarly`], [`AbilityEffectKind::PsiCraneSlamEarly`], or
    /// [`AbilityEffectKind::MjolnirRecall`], even while the cooldown timer is still ticking.
    /// Otherwise returns `None` while on cooldown.
    pub fn try_trigger(
        &mut self,
        kind: GearKind,
        origin_m: [f32; 3],
        forward_dir: [f32; 3],
    ) -> Option<AbilityActivation> {
        let safe_origin = sanitize_vec3(origin_m);
        let dir = normalize_or(forward_dir, [0.0, 0.0, 1.0]);
        let spec = kind.spec();

        // Allow early toggle-off for ChronoGoggles and early release for ChronoStopwatch.
        if kind == GearKind::ChronoStopwatch && self.time_stop_secs > 0.0 {
            self.time_stop_secs = 0.0;
            return Some(AbilityActivation {
                kind,
                ability_name: "Time Resumed!",
                origin_m: safe_origin,
                dir,
                cooldown_secs: self.cooldown_remaining(kind),
                chaos_points: 0,
                accent_rgb: spec.accent_rgb,
                effect: AbilityEffectKind::TimeResumeEarly,
            });
        }
        if kind == GearKind::ChronoGoggles && self.time_slow_secs > 0.0 {
            self.time_slow_secs = 0.0;
            return Some(AbilityActivation {
                kind,
                ability_name: "Bullet Time Off",
                origin_m: safe_origin,
                dir,
                cooldown_secs: self.cooldown_remaining(kind),
                chaos_points: 0,
                accent_rgb: spec.accent_rgb,
                effect: AbilityEffectKind::TimeSlowEndEarly,
            });
        }
        if kind == GearKind::PsiCraneVisor && self.psi_crane_secs > 0.0 {
            self.psi_crane_secs = 0.0;
            return Some(AbilityActivation {
                kind,
                ability_name: "Psi-Crane Slam!",
                origin_m: safe_origin,
                dir,
                cooldown_secs: self.cooldown_remaining(kind),
                chaos_points: 0,
                accent_rgb: spec.accent_rgb,
                effect: AbilityEffectKind::PsiCraneSlamEarly {
                    slam_power_mps: ABILITY_PSI_CRANE_SLAM_POWER_MPS,
                },
            });
        }
        if kind == GearKind::MjolnirHammer && self.mjolnir_out {
            self.mjolnir_out = false;
            return Some(AbilityActivation {
                kind,
                ability_name: "Mjolnir Recall!",
                origin_m: safe_origin,
                dir,
                cooldown_secs: self.cooldown_remaining(kind),
                chaos_points: 0,
                accent_rgb: spec.accent_rgb,
                effect: AbilityEffectKind::MjolnirRecall {
                    recall_speed_mps: ABILITY_MJOLNIR_RECALL_SPEED_MPS,
                    sweep_radius_m: ABILITY_MJOLNIR_RECALL_SWEEP_RADIUS_M,
                    recall_power_mps: ABILITY_MJOLNIR_RECALL_POWER_MPS,
                },
            });
        }
        if kind == GearKind::ElasticNoodleRig && self.elastic_anchor_secs > 0.0 {
            self.elastic_anchor_secs = 0.0;
            return Some(AbilityActivation {
                kind,
                ability_name: "Noodle Snap!",
                origin_m: safe_origin,
                dir,
                cooldown_secs: self.cooldown_remaining(kind),
                chaos_points: 0,
                accent_rgb: spec.accent_rgb,
                effect: AbilityEffectKind::ElasticNoodleSnapEarly {
                    snap_power_mps: ABILITY_ELASTIC_SNAP_POWER_MPS,
                    anchor_pos_m: self.elastic_anchor_pos_m,
                },
            });
        }
        if kind == GearKind::PocketVoidPack && self.pocket_void_secs > 0.0 {
            self.pocket_void_secs = 0.0;
            return Some(AbilityActivation {
                kind,
                ability_name: "Void Supernova Belch!",
                origin_m: safe_origin,
                dir,
                cooldown_secs: self.cooldown_remaining(kind),
                chaos_points: 0,
                accent_rgb: spec.accent_rgb,
                effect: AbilityEffectKind::PocketVoidBelchEarly {
                    belch_speed_mps: ABILITY_POCKET_VOID_BELCH_SPEED_MPS,
                    max_stored: ABILITY_POCKET_VOID_MAX_STORED,
                },
            });
        }
        if kind == GearKind::JugglerJesterCap && self.juggler_active_secs > 0.0 {
            self.juggler_active_secs = 0.0;
            return Some(AbilityActivation {
                kind,
                ability_name: "Volleyball Ace Spike!",
                origin_m: safe_origin,
                dir,
                cooldown_secs: self.cooldown_remaining(kind),
                chaos_points: 0,
                accent_rgb: spec.accent_rgb,
                effect: AbilityEffectKind::JugglerSpikeEarly {
                    spike_speed_mps: ABILITY_JUGGLER_SPIKE_SPEED_MPS,
                },
            });
        }
        if kind == GearKind::ZiplineSpoolPack && self.zipline_post_a_active {
            self.zipline_post_a_active = false;
            return Some(AbilityActivation {
                kind,
                ability_name: "Zipline Cable Spanned!",
                origin_m: safe_origin,
                dir,
                cooldown_secs: self.cooldown_remaining(kind),
                chaos_points: 0,
                accent_rgb: spec.accent_rgb,
                effect: AbilityEffectKind::ZiplineAnchorPostB {
                    post_a_pos_m: self.zipline_post_a_pos_m,
                    post_b_pos_m: safe_origin,
                    max_span_m: ABILITY_ZIPLINE_MAX_SPAN_M,
                    cable_lifetime_secs: ABILITY_ZIPLINE_LIFETIME_SECS,
                    zip_speed_mps: ABILITY_ZIPLINE_ZIP_SPEED_MPS,
                },
            });
        }
        if kind == GearKind::VelcroStackSocks && self.velcro_tower_active_secs > 0.0 {
            self.velcro_tower_active_secs = 0.0;
            return Some(AbilityActivation {
                kind,
                ability_name: "Jenga Base Kick!",
                origin_m: safe_origin,
                dir,
                cooldown_secs: self.cooldown_remaining(kind),
                chaos_points: 0,
                accent_rgb: spec.accent_rgb,
                effect: AbilityEffectKind::VelcroTowerKickEarly {
                    kick_power_mps: ABILITY_VELCRO_KICK_POWER_MPS,
                },
            });
        }
        if kind == GearKind::AnglerFishingRod
            && (self.fishing_hooked || self.fishing_reel_secs > 0.0)
        {
            self.fishing_hooked = false;
            self.fishing_reel_secs = 0.0;
            return Some(AbilityActivation {
                kind,
                ability_name: "Fury Reel-In!",
                origin_m: safe_origin,
                dir,
                cooldown_secs: self.cooldown_remaining(kind),
                chaos_points: 0,
                accent_rgb: spec.accent_rgb,
                effect: AbilityEffectKind::AnglerReelYankEarly {
                    reel_speed_mps: ABILITY_ANGLER_REEL_SPEED_MPS,
                },
            });
        }

        if !self.is_ready(kind) {
            return None;
        }
        self.cooldowns_secs[kind as usize] = spec.cooldown_secs;

        let (chaos_points, effect) = match kind {
            GearKind::RedSoloCup => (
                35,
                AbilityEffectKind::PartyPopper {
                    radius_m: ABILITY_PARTY_POPPER_RADIUS_M,
                    impulse_power: 16.5,
                },
            ),
            GearKind::YellowRollerSkates => {
                self.turbo_carve_secs = spec.active_duration_secs;
                (
                    30,
                    AbilityEffectKind::TurboCarve {
                        duration_secs: spec.active_duration_secs,
                        speed_mult: TURBO_CARVE_SPEED_MULT,
                        burst_speed_mps: 20.0,
                    },
                )
            }
            GearKind::GoldenLadle => (
                45,
                AbilityEffectKind::GrandSlamWhack {
                    radius_m: ABILITY_LADLE_WHIRLWIND_RADIUS_M,
                    impulse_power: 24.0,
                },
            ),
            GearKind::HardHat => {
                self.hard_hat_ram_secs = spec.active_duration_secs;
                (
                    45,
                    AbilityEffectKind::WreckingRam {
                        duration_secs: spec.active_duration_secs,
                        dash_speed_mps: 22.0,
                        ram_radius_m: 3.4,
                        ram_power: 22.0,
                    },
                )
            }
            GearKind::SpaceHelmet => {
                self.zero_g_bubble_secs = spec.active_duration_secs;
                self.zero_g_center_m = safe_origin;
                (
                    55,
                    AbilityEffectKind::ZeroGBubble {
                        duration_secs: spec.active_duration_secs,
                        radius_m: ABILITY_ZERO_G_RADIUS_M,
                        lift_mps2: ABILITY_ZERO_G_LIFT_MPS2,
                    },
                )
            }
            GearKind::SodaJetpack => {
                let launch = clamp_vec3_len(
                    [dir[0] * 14.0, 15.5, dir[2] * 14.0],
                    ABILITY_MAX_FERRET_SPEED_MPS,
                );
                (
                    40,
                    AbilityEffectKind::FizzBoost {
                        launch_vel_mps: launch,
                        blast_radius_m: 5.5,
                        blast_power: 16.0,
                        fuel_refill: 0.45,
                    },
                )
            }
            GearKind::CaptainHat => (
                60,
                AbilityEffectKind::BroadsideBarrage {
                    range_m: ABILITY_BROADSIDE_RANGE_M,
                    half_angle_cos: ABILITY_BROADSIDE_HALF_ANGLE_DEG.to_radians().cos(),
                    power: 28.0,
                    up_lift: 8.0,
                },
            ),
            GearKind::WizardHat => (
                55,
                AbilityEffectKind::ArcaneBlink {
                    blink_dist_m: ABILITY_MAX_BLINK_DIST_M,
                    vortex_radius_m: 6.0,
                    vortex_power: 17.0,
                },
            ),
            GearKind::CrownOfChaos => (
                75,
                AbilityEffectKind::RoyalEdict {
                    radius_m: ABILITY_ROYAL_EDICT_RADIUS_M,
                    panic_power: 19.0,
                },
            ),
            GearKind::LaserVisor => {
                self.laser_beam_secs = spec.active_duration_secs;
                self.laser_origin_m = [safe_origin[0], safe_origin[1] + 0.48, safe_origin[2]];
                self.laser_dir = dir;
                (
                    50,
                    AbilityEffectKind::CyclopsZapper {
                        duration_secs: spec.active_duration_secs,
                        range_m: ABILITY_LASER_RANGE_M,
                        radius_m: ABILITY_LASER_RADIUS_M,
                        power: 26.0,
                    },
                )
            }
            GearKind::GooglyGlasses => (
                45,
                AbilityEffectKind::HypnoDook {
                    radius_m: ABILITY_HYPNO_DOOK_RADIUS_M,
                    pull_speed_mps: 11.0,
                    orbit_speed_mps: 7.5,
                },
            ),
            GearKind::SnorkelMask => (
                50,
                AbilityEffectKind::TidalGeyser {
                    radius_m: ABILITY_GEYSER_RADIUS_M,
                    ferret_launch_y_mps: 16.5,
                    prop_power: 22.0,
                },
            ),
            GearKind::RubberDuckFloatie => (
                40,
                AbilityEffectKind::MegaBounce {
                    radius_m: ABILITY_MEGA_BOUNCE_RADIUS_M,
                    ferret_bounce_y_mps: 14.5,
                    prop_power: 20.0,
                },
            ),
            GearKind::MagnetPack => {
                self.magnet_vortex_secs = spec.active_duration_secs;
                (
                    65,
                    AbilityEffectKind::FerretSingularity {
                        duration_secs: spec.active_duration_secs,
                        radius_m: ABILITY_MAGNET_RADIUS_M,
                        pull_speed_mps: ABILITY_MAGNET_PULL_SPEED_MPS,
                        orbit_speed_mps: ABILITY_MAGNET_ORBIT_SPEED_MPS,
                        fling_power: ABILITY_MAGNET_FLING_POWER,
                    },
                )
            }
            GearKind::GliderWings => {
                let launch = clamp_vec3_len(
                    [dir[0] * 12.5, 13.0, dir[2] * 12.5],
                    ABILITY_MAX_FERRET_SPEED_MPS,
                );
                (
                    35,
                    AbilityEffectKind::ThermalSoar {
                        launch_vel_mps: launch,
                        gust_radius_m: 5.5,
                        gust_power: 13.0,
                    },
                )
            }
            GearKind::SpringBoots => {
                self.pogo_slam_armed_secs = spec.active_duration_secs;
                self.pogo_was_airborne = false;
                (
                    45,
                    AbilityEffectKind::PogoSlam {
                        vault_y_mps: 17.5,
                        armed_window_secs: spec.active_duration_secs,
                        slam_radius_m: ABILITY_POGO_SLAM_RADIUS_M,
                        slam_power: 25.0,
                    },
                )
            }
            GearKind::MoonFlippers => {
                self.hydro_dash_secs = spec.active_duration_secs;
                (
                    40,
                    AbilityEffectKind::HydroDash {
                        duration_secs: spec.active_duration_secs,
                        dash_speed_mps: 21.5,
                        splash_radius_m: 4.5,
                        splash_power: 16.0,
                    },
                )
            }
            GearKind::LeafBlower => {
                self.leaf_blower_secs = spec.active_duration_secs;
                (
                    40,
                    AbilityEffectKind::GaleForce {
                        duration_secs: spec.active_duration_secs,
                        range_m: ABILITY_LEAF_BLOWER_RANGE_M,
                        half_angle_cos: ABILITY_LEAF_BLOWER_HALF_ANGLE_DEG.to_radians().cos(),
                        power: 18.0,
                        up_lift: 4.5,
                    },
                )
            }
            GearKind::TubaHorn => (
                55,
                AbilityEffectKind::HonkShockwave {
                    range_m: ABILITY_TUBA_RANGE_M,
                    half_angle_cos: ABILITY_TUBA_HALF_ANGLE_DEG.to_radians().cos(),
                    power: 26.0,
                    up_lift: 7.5,
                },
            ),
            GearKind::GrapplePlunger => {
                self.plunger_tether_secs = spec.active_duration_secs;
                self.plunger_target_m = [
                    safe_origin[0] + dir[0] * ABILITY_PLUNGER_RANGE_M,
                    safe_origin[1] + 0.5,
                    safe_origin[2] + dir[2] * ABILITY_PLUNGER_RANGE_M,
                ];
                (
                    45,
                    AbilityEffectKind::PlungerYoink {
                        duration_secs: spec.active_duration_secs,
                        range_m: ABILITY_PLUNGER_RANGE_M,
                        pull_speed_mps: 24.0,
                        self_zip_speed_mps: 22.0,
                    },
                )
            }
            GearKind::ChronoGoggles => {
                // Bullet Time and Time Freeze are mutually exclusive temporal modes.
                self.time_stop_secs = 0.0;
                self.time_slow_secs = ABILITY_TIME_SLOW_SECS;
                (
                    50,
                    AbilityEffectKind::BulletTime {
                        duration_secs: ABILITY_TIME_SLOW_SECS,
                        time_scale: ABILITY_TIME_SLOW_SCALE,
                    },
                )
            }
            GearKind::ChronoStopwatch => {
                // Time Freeze overrides any running Bullet Time cleanly so early release
                // returns directly to 1.0x normal world speed.
                self.time_slow_secs = 0.0;
                self.time_stop_secs = ABILITY_TIME_STOP_SECS;
                (
                    65,
                    AbilityEffectKind::TimeFreeze {
                        duration_secs: ABILITY_TIME_STOP_SECS,
                    },
                )
            }
            GearKind::SplatienBlaster => (
                25,
                AbilityEffectKind::SplatienLaunch {
                    launch_speed_mps: ABILITY_SPLATIEN_LAUNCH_SPEED_MPS,
                    blast_radius_m: ABILITY_SPLATIEN_BLAST_RADIUS_M,
                    blast_power_mps: ABILITY_SPLATIEN_BLAST_POWER_MPS,
                    max_stuck: ABILITY_SPLATIEN_MAX_STUCK,
                },
            ),
            GearKind::FireworksPack => (
                60,
                AbilityEffectKind::SkyrocketSalvo {
                    rocket_count: ABILITY_FIREWORKS_COUNT,
                    speed_mps: ABILITY_FIREWORKS_SPEED_MPS,
                    blast_radius_m: ABILITY_FIREWORKS_BLAST_RADIUS_M,
                    blast_power_mps: ABILITY_FIREWORKS_BLAST_POWER_MPS,
                },
            ),
            GearKind::DiscoAfro => {
                self.disco_secs = ABILITY_DISCO_DURATION_SECS;
                self.disco_center_m = safe_origin;
                (
                    60,
                    AbilityEffectKind::FunkyFever {
                        duration_secs: ABILITY_DISCO_DURATION_SECS,
                        radius_m: ABILITY_DISCO_RADIUS_M,
                        beat_drop_power_mps: ABILITY_DISCO_BEAT_DROP_POWER_MPS,
                    },
                )
            }
            GearKind::BananaPeelBelt => {
                let hop = clamp_vec3_len(
                    [dir[0] * 11.0, 8.2, dir[2] * 11.0],
                    ABILITY_MAX_FERRET_SPEED_MPS,
                );
                (
                    35,
                    AbilityEffectKind::SlipNSlide {
                        peel_count: ABILITY_BANANA_DROP_COUNT,
                        max_live_peels: ABILITY_BANANA_MAX_LIVE,
                        trigger_radius_m: ABILITY_BANANA_TRIGGER_RADIUS_M,
                        slip_power_mps: ABILITY_BANANA_SLIP_POWER_MPS,
                        ferret_hop_vel_mps: hop,
                    },
                )
            }
            GearKind::BowlingHelmet => {
                self.bowling_roll_secs = ABILITY_BOWLING_DURATION_SECS;
                (
                    55,
                    AbilityEffectKind::FerretStrike {
                        duration_secs: ABILITY_BOWLING_DURATION_SECS,
                        roll_speed_mps: ABILITY_BOWLING_SPEED_MPS,
                        strike_radius_m: ABILITY_BOWLING_RADIUS_M,
                        strike_power_mps: ABILITY_BOWLING_POWER_MPS,
                    },
                )
            }
            GearKind::GravityBoots => {
                self.gravity_stomp_phase2_secs = ABILITY_GRAVITY_STOMP_PHASE2_DELAY_SECS;
                self.gravity_stomp_center_m = safe_origin;
                (
                    55,
                    AbilityEffectKind::StompQuake {
                        radius_m: ABILITY_GRAVITY_STOMP_RADIUS_M,
                        lift_vel_mps: ABILITY_GRAVITY_STOMP_LIFT_MPS,
                        phase2_delay_secs: ABILITY_GRAVITY_STOMP_PHASE2_DELAY_SECS,
                        slam_power_mps: ABILITY_GRAVITY_STOMP_SLAM_POWER_MPS,
                    },
                )
            }
            GearKind::ShrinkRayGoggles => {
                self.shrink_beam_secs = spec.active_duration_secs;
                self.shrink_origin_m = [safe_origin[0], safe_origin[1] + 0.48, safe_origin[2]];
                self.shrink_dir = dir;
                (
                    55,
                    AbilityEffectKind::ShrinkyZapper {
                        duration_secs: spec.active_duration_secs,
                        range_m: ABILITY_SHRINK_RANGE_M,
                        radius_m: ABILITY_SHRINK_RADIUS_M,
                        target_scale: ABILITY_SHRINK_SCALE,
                        shrink_duration_secs: ABILITY_SHRINK_DURATION_SECS,
                    },
                )
            }
            GearKind::TornadoTail => {
                self.tornado_secs = ABILITY_TORNADO_DURATION_SECS;
                (
                    65,
                    AbilityEffectKind::FerretTwister {
                        duration_secs: ABILITY_TORNADO_DURATION_SECS,
                        radius_m: ABILITY_TORNADO_RADIUS_M,
                        pull_speed_mps: ABILITY_TORNADO_PULL_SPEED_MPS,
                        swirl_speed_mps: ABILITY_TORNADO_SWIRL_SPEED_MPS,
                        lift_mps: ABILITY_TORNADO_LIFT_MPS,
                        fling_power_mps: ABILITY_TORNADO_FLING_POWER_MPS,
                    },
                )
            }
            GearKind::FerretzillaHood => {
                // Giant Kaiju and Sub-Atomic Shrink are mutually exclusive scale modes.
                self.nano_noodle_secs = 0.0;
                self.ferretzilla_secs = ABILITY_FERRETZILLA_DURATION_SECS;
                (
                    70,
                    AbilityEffectKind::KaijuGrowthSpurt {
                        duration_secs: ABILITY_FERRETZILLA_DURATION_SECS,
                        max_scale: ABILITY_FERRETZILLA_MAX_SCALE,
                        roar_radius_m: ABILITY_FERRETZILLA_ROAR_RADIUS_M,
                        roar_power_mps: ABILITY_FERRETZILLA_ROAR_POWER_MPS,
                        stomp_radius_m: ABILITY_FERRETZILLA_STOMP_RADIUS_M,
                        stomp_power_mps: ABILITY_FERRETZILLA_STOMP_POWER_MPS,
                    },
                )
            }
            GearKind::MimeBeret => (
                40,
                AbilityEffectKind::InvisibleMimeWall {
                    place_dist_m: ABILITY_MIME_WALL_PLACE_DIST_M,
                    width_m: ABILITY_MIME_WALL_WIDTH_M,
                    height_m: ABILITY_MIME_WALL_HEIGHT_M,
                    duration_secs: ABILITY_MIME_WALL_DURATION_SECS,
                    max_live: ABILITY_MIME_WALL_MAX_LIVE,
                },
            ),
            GearKind::PsiCraneVisor => {
                self.psi_crane_secs = ABILITY_PSI_CRANE_DURATION_SECS;
                (
                    60,
                    AbilityEffectKind::TelekineticLiftSlam {
                        duration_secs: ABILITY_PSI_CRANE_DURATION_SECS,
                        range_m: ABILITY_PSI_CRANE_RANGE_M,
                        half_angle_cos: ABILITY_PSI_CRANE_HALF_ANGLE_DEG.to_radians().cos(),
                        max_targets: ABILITY_PSI_CRANE_MAX_TARGETS,
                        slam_power_mps: ABILITY_PSI_CRANE_SLAM_POWER_MPS,
                    },
                )
            }
            GearKind::CryoBreathMask => {
                self.cryo_beam_secs = ABILITY_CRYO_BEAM_SECS;
                self.cryo_origin_m = [safe_origin[0], safe_origin[1] + 0.48, safe_origin[2]];
                self.cryo_dir = dir;
                (
                    55,
                    AbilityEffectKind::SubZeroFrostBreath {
                        duration_secs: ABILITY_CRYO_BEAM_SECS,
                        range_m: ABILITY_CRYO_RANGE_M,
                        half_angle_cos: ABILITY_CRYO_HALF_ANGLE_DEG.to_radians().cos(),
                        slide_power_mps: ABILITY_CRYO_SLIDE_POWER_MPS,
                        freeze_duration_secs: ABILITY_CRYO_FREEZE_DURATION_SECS,
                    },
                )
            }
            GearKind::MassScramblerMonocle => (
                60,
                AbilityEffectKind::PhysicsMassFlip {
                    radius_m: ABILITY_MASS_FLIP_RADIUS_M,
                    duration_secs: ABILITY_MASS_FLIP_DURATION_SECS,
                },
            ),
            GearKind::BubbleWandRing => (
                45,
                AbilityEffectKind::IridescentBubbleLift {
                    bubble_count: ABILITY_BUBBLE_COUNT,
                    duration_secs: ABILITY_BUBBLE_DURATION_SECS,
                    launch_speed_mps: ABILITY_BUBBLE_LAUNCH_SPEED_MPS,
                    trap_radius_m: ABILITY_BUBBLE_TRAP_RADIUS_M,
                    pop_power_mps: ABILITY_BUBBLE_POP_POWER_MPS,
                },
            ),
            GearKind::RedDotSpecs => {
                self.red_dot_secs = ABILITY_RED_DOT_DURATION_SECS;
                self.red_dot_pos_m = [
                    safe_origin[0] + dir[0] * ABILITY_RED_DOT_CAST_DIST_M,
                    safe_origin[1],
                    safe_origin[2] + dir[2] * ABILITY_RED_DOT_CAST_DIST_M,
                ];
                (
                    50,
                    AbilityEffectKind::UnstoppableRedDot {
                        duration_secs: ABILITY_RED_DOT_DURATION_SECS,
                        cast_dist_m: ABILITY_RED_DOT_CAST_DIST_M,
                        attract_radius_m: ABILITY_RED_DOT_ATTRACT_RADIUS_M,
                    },
                )
            }
            GearKind::HoloHamsterPack => {
                self.hamster_ball_secs = ABILITY_HAMSTER_DURATION_SECS;
                (
                    55,
                    AbilityEffectKind::PlasmaBallRicochet {
                        duration_secs: ABILITY_HAMSTER_DURATION_SECS,
                        speed_mult: ABILITY_HAMSTER_SPEED_MULT,
                        ball_radius_m: ABILITY_HAMSTER_BALL_RADIUS_M,
                        knockback_radius_m: ABILITY_HAMSTER_KNOCKBACK_RADIUS_M,
                        knockback_power_mps: ABILITY_HAMSTER_KNOCKBACK_POWER_MPS,
                    },
                )
            }
            GearKind::WhoopeeCushionPack => {
                let launch = clamp_vec3_len(
                    [
                        dir[0] * ABILITY_WHOOPEE_JET_FWD_MPS,
                        ABILITY_WHOOPEE_JET_UP_MPS,
                        dir[2] * ABILITY_WHOOPEE_JET_FWD_MPS,
                    ],
                    ABILITY_MAX_FERRET_SPEED_MPS,
                );
                (
                    45,
                    AbilityEffectKind::WhoopeeRocketBlast {
                        launch_vel_mps: launch,
                        stink_radius_m: ABILITY_WHOOPEE_STINK_RADIUS_M,
                        stink_power_mps: ABILITY_WHOOPEE_STINK_POWER_MPS,
                    },
                )
            }
            GearKind::VendingMachinePack => (
                60,
                AbilityEffectKind::ExactChangeSkyDrop {
                    drop_dist_m: ABILITY_VENDING_DROP_DIST_M,
                    drop_height_m: ABILITY_VENDING_DROP_HEIGHT_M,
                    mass_kg: ABILITY_VENDING_MASS_KG,
                    impact_radius_m: ABILITY_VENDING_IMPACT_RADIUS_M,
                    impact_power_mps: ABILITY_VENDING_IMPACT_POWER_MPS,
                    max_live: ABILITY_VENDING_MAX_LIVE,
                },
            ),
            GearKind::MachSneakers => {
                self.mach_blur_secs = ABILITY_MACH_DURATION_SECS;
                (
                    55,
                    AbilityEffectKind::SupersonicSlipstream {
                        duration_secs: ABILITY_MACH_DURATION_SECS,
                        speed_mult: ABILITY_MACH_SPEED_MULT,
                        dash_speed_mps: ABILITY_MACH_DASH_SPEED_MPS,
                        wake_radius_m: ABILITY_MACH_WAKE_RADIUS_M,
                        wake_pull_mps: ABILITY_MACH_WAKE_PULL_MPS,
                    },
                )
            }
            GearKind::TectonicGreaves => (
                50,
                AbilityEffectKind::EarthPillarErupt {
                    place_dist_m: ABILITY_TECTONIC_PLACE_DIST_M,
                    height_m: ABILITY_TECTONIC_HEIGHT_M,
                    duration_secs: ABILITY_TECTONIC_DURATION_SECS,
                    launch_radius_m: ABILITY_TECTONIC_LAUNCH_RADIUS_M,
                    launch_power_mps: ABILITY_TECTONIC_LAUNCH_POWER_MPS,
                    max_live: ABILITY_TECTONIC_MAX_LIVE,
                },
            ),
            GearKind::ClownShoes => (
                45,
                AbilityEffectKind::MegaHonkKick {
                    range_m: ABILITY_CLOWN_RANGE_M,
                    half_angle_cos: ABILITY_CLOWN_HALF_ANGLE_DEG.to_radians().cos(),
                    punt_power_mps: ABILITY_CLOWN_PUNT_POWER_MPS,
                    up_lift_mps: ABILITY_CLOWN_UP_LIFT_MPS,
                },
            ),
            GearKind::SnapBrickSlippers => (
                40,
                AbilityEffectKind::MidnightBrickSpill {
                    brick_count: ABILITY_BRICK_DROP_COUNT,
                    max_live_bricks: ABILITY_BRICK_MAX_LIVE,
                    trigger_radius_m: ABILITY_BRICK_TRIGGER_RADIUS_M,
                    hop_power_mps: ABILITY_BRICK_HOP_POWER_MPS,
                },
            ),
            GearKind::RoombaPaws => {
                self.roomba_secs = ABILITY_ROOMBA_DURATION_SECS;
                (
                    50,
                    AbilityEffectKind::AutonomousBumpTurbo {
                        duration_secs: ABILITY_ROOMBA_DURATION_SECS,
                        speed_mult: ABILITY_ROOMBA_SPEED_MULT,
                        cruise_speed_mps: ABILITY_ROOMBA_CRUISE_SPEED_MPS,
                        bump_radius_m: ABILITY_ROOMBA_BUMP_RADIUS_M,
                        bump_power_mps: ABILITY_ROOMBA_BUMP_POWER_MPS,
                        pivot_deg: ABILITY_ROOMBA_PIVOT_DEG,
                    },
                )
            }
            GearKind::ShoelaceSneakers => (
                55,
                AbilityEffectKind::DoubleKnotOwnLaces {
                    radius_m: ABILITY_SHOELACE_RADIUS_M,
                    duration_secs: ABILITY_SHOELACE_DURATION_SECS,
                    dash_speed_mps: ABILITY_SHOELACE_DASH_SPEED_MPS,
                },
            ),
            GearKind::WormholeWand => {
                let is_teal = self.portal_next_is_teal;
                self.portal_next_is_teal = !self.portal_next_is_teal;
                (
                    35,
                    AbilityEffectKind::DualLinkWormhole {
                        is_teal,
                        cast_range_m: ABILITY_PORTAL_CAST_RANGE_M,
                        portal_radius_m: ABILITY_PORTAL_RADIUS_M,
                        cooldown_secs: ABILITY_PORTAL_COOLDOWN_SECS,
                    },
                )
            }
            GearKind::MjolnirHammer => {
                self.mjolnir_out = true;
                (
                    60,
                    AbilityEffectKind::UnworthyPinHurl {
                        launch_speed_mps: ABILITY_MJOLNIR_LAUNCH_SPEED_MPS,
                        pin_mass_kg: ABILITY_MJOLNIR_PIN_MASS_KG,
                        hit_radius_m: ABILITY_MJOLNIR_HIT_RADIUS_M,
                    },
                )
            }
            GearKind::KatamariCone => {
                self.katamari_secs = ABILITY_KATAMARI_DURATION_SECS;
                (
                    65,
                    AbilityEffectKind::SugarSwirlRollUp {
                        duration_secs: ABILITY_KATAMARI_DURATION_SECS,
                        base_radius_m: ABILITY_KATAMARI_BASE_RADIUS_M,
                        max_radius_m: ABILITY_KATAMARI_MAX_RADIUS_M,
                        max_stuck: ABILITY_KATAMARI_MAX_STUCK,
                        fling_power_mps: ABILITY_KATAMARI_FLING_POWER_MPS,
                    },
                )
            }
            GearKind::CheckoutScanner => {
                self.checkout_scan_secs = ABILITY_CHECKOUT_DURATION_SECS;
                (
                    55,
                    AbilityEffectKind::UnexpectedItemEject {
                        duration_secs: ABILITY_CHECKOUT_DURATION_SECS,
                        range_m: ABILITY_CHECKOUT_RANGE_M,
                        half_angle_cos: ABILITY_CHECKOUT_HALF_ANGLE_DEG.to_radians().cos(),
                        max_targets: ABILITY_CHECKOUT_MAX_TARGETS,
                        eject_y_mps: ABILITY_CHECKOUT_EJECT_Y_MPS,
                        eject_out_mps: ABILITY_CHECKOUT_EJECT_OUT_MPS,
                    },
                )
            }
            // Pack 3 Head (50..60)
            GearKind::NanoNoodleHelmet => {
                // Sub-Atomic Shrink and Kaiju Growth Spurt are mutually exclusive scale modes.
                self.ferretzilla_secs = 0.0;
                self.nano_noodle_secs = ABILITY_NANO_NOODLE_DURATION_SECS;
                (
                    60,
                    AbilityEffectKind::SubAtomicShrink {
                        duration_secs: ABILITY_NANO_NOODLE_DURATION_SECS,
                        min_scale: ABILITY_NANO_NOODLE_MIN_SCALE,
                        speed_mult: ABILITY_NANO_NOODLE_SPEED_MULT,
                        burst_radius_m: ABILITY_NANO_NOODLE_BURST_RADIUS_M,
                        burst_power_mps: ABILITY_NANO_NOODLE_BURST_POWER_MPS,
                    },
                )
            }
            GearKind::ShadowDookHeadband => {
                self.shadow_clones_secs = ABILITY_SHADOW_CLONES_DURATION_SECS;
                (
                    65,
                    AbilityEffectKind::MultiFuzzCloneJutsu {
                        duration_secs: ABILITY_SHADOW_CLONES_DURATION_SECS,
                        clone_count: ABILITY_SHADOW_CLONE_COUNT,
                        bump_radius_m: ABILITY_SHADOW_CLONE_BUMP_RADIUS_M,
                        bump_power_mps: ABILITY_SHADOW_CLONE_BUMP_POWER_MPS,
                    },
                )
            }
            GearKind::TeslaStaticHelmet => (
                60,
                AbilityEffectKind::MegaStaticDischarge {
                    range_m: ABILITY_TESLA_RANGE_M,
                    max_targets: ABILITY_TESLA_MAX_TARGETS,
                    jolt_power_mps: ABILITY_TESLA_JOLT_POWER_MPS,
                    arc_duration_secs: ABILITY_TESLA_ARC_SECS,
                },
            ),
            GearKind::RoosterCrown => (
                60,
                AbilityEffectKind::CockADoodleStampede {
                    duration_secs: ABILITY_ROOSTER_DURATION_SECS,
                    chicken_count: ABILITY_ROOSTER_CHICKEN_COUNT,
                    run_speed_mps: ABILITY_ROOSTER_RUN_SPEED_MPS,
                    bump_power_mps: ABILITY_ROOSTER_BUMP_POWER_MPS,
                },
            ),
            GearKind::PinataSombrero => (
                55,
                AbilityEffectKind::CandyScrambleBurst {
                    candy_count: ABILITY_PINATA_CANDY_COUNT,
                    scatter_radius_m: ABILITY_PINATA_SCATTER_RADIUS_M,
                    attract_radius_m: ABILITY_PINATA_ATTRACT_RADIUS_M,
                    scramble_duration_secs: ABILITY_PINATA_SCRAMBLE_DURATION_SECS,
                },
            ),
            GearKind::ConductorCap => {
                self.conga_secs = ABILITY_CONGA_DURATION_SECS;
                (
                    60,
                    AbilityEffectKind::CongaExpressCoupling {
                        duration_secs: ABILITY_CONGA_DURATION_SECS,
                        max_coupled: ABILITY_CONGA_MAX_COUPLED,
                        couple_radius_m: ABILITY_CONGA_COUPLE_RADIUS_M,
                        whip_power_mps: ABILITY_CONGA_WHIP_POWER_MPS,
                    },
                )
            }
            GearKind::BeehiveWig => (
                50,
                AbilityEffectKind::HoneyTagBeeChase {
                    duration_secs: ABILITY_BEEHIVE_DURATION_SECS,
                    cast_range_m: ABILITY_BEEHIVE_CAST_RANGE_M,
                    swarm_radius_m: ABILITY_BEEHIVE_SWARM_RADIUS_M,
                    panic_power_mps: ABILITY_BEEHIVE_PANIC_POWER_MPS,
                },
            ),
            GearKind::WifiRouterCrown => (
                55,
                AbilityEffectKind::BufferingDeadZone {
                    duration_secs: ABILITY_WIFI_DURATION_SECS,
                    radius_m: ABILITY_WIFI_RADIUS_M,
                },
            ),
            GearKind::TinfoilHat => {
                self.ufo_secs = ABILITY_UFO_DURATION_SECS;
                self.ufo_center_m = [
                    safe_origin[0] + dir[0] * 3.5,
                    safe_origin[1],
                    safe_origin[2] + dir[2] * 3.5,
                ];
                (
                    65,
                    AbilityEffectKind::AbductionHotline {
                        duration_secs: ABILITY_UFO_DURATION_SECS,
                        radius_m: ABILITY_UFO_RADIUS_M,
                        max_targets: ABILITY_UFO_MAX_TARGETS,
                        hover_height_m: ABILITY_UFO_HOVER_HEIGHT_M,
                        drop_spin_power_mps: ABILITY_UFO_DROP_SPIN_POWER_MPS,
                    },
                )
            }
            GearKind::TrafficWardenCap => (
                55,
                AbilityEffectKind::AllWayGridlock {
                    radius_m: ABILITY_TRAFFIC_WARDEN_RADIUS_M,
                    brake_shock_power_mps: ABILITY_TRAFFIC_WARDEN_SHOCK_POWER_MPS,
                },
            ),
            // Pack 3 Face (60..70)
            GearKind::QuantumSwapShades => (
                50,
                AbilityEffectKind::MomentumTransferSwap {
                    range_m: ABILITY_QUANTUM_SWAP_RANGE_M,
                    half_angle_cos: ABILITY_QUANTUM_SWAP_HALF_ANGLE_DEG.to_radians().cos(),
                    burst_radius_m: ABILITY_QUANTUM_SWAP_BURST_RADIUS_M,
                    burst_power_mps: ABILITY_QUANTUM_SWAP_BURST_POWER_MPS,
                },
            ),
            GearKind::PhaseShiftVisor => {
                self.phase_shift_secs = ABILITY_PHASE_SHIFT_DURATION_SECS;
                (
                    55,
                    AbilityEffectKind::QuantumPhaseWalk {
                        duration_secs: ABILITY_PHASE_SHIFT_DURATION_SECS,
                        speed_mult: ABILITY_PHASE_SHIFT_SPEED_MULT,
                        pop_radius_m: ABILITY_PHASE_SHIFT_POP_RADIUS_M,
                        pop_power_mps: ABILITY_PHASE_SHIFT_POP_POWER_MPS,
                    },
                )
            }
            GearKind::WatermelonSmile => {
                self.pip_gatling_secs = ABILITY_PIP_GATLING_DURATION_SECS;
                (
                    45,
                    AbilityEffectKind::RapidFirePipGatling {
                        duration_secs: ABILITY_PIP_GATLING_DURATION_SECS,
                        total_seeds: ABILITY_PIP_GATLING_TOTAL_SEEDS,
                        seed_speed_mps: ABILITY_PIP_GATLING_SPEED_MPS,
                        seed_range_m: ABILITY_PIP_GATLING_RANGE_M,
                        seed_impulse_mps: ABILITY_PIP_GATLING_IMPULSE_MPS,
                    },
                )
            }
            GearKind::PartyKazooMask => (
                40,
                AbilityEffectKind::TelescopingKazooPoke {
                    duration_secs: ABILITY_KAZOO_DURATION_SECS,
                    range_m: ABILITY_KAZOO_RANGE_M,
                    radius_m: ABILITY_KAZOO_RADIUS_M,
                    poke_power_mps: ABILITY_KAZOO_POKE_POWER_MPS,
                },
            ),
            GearKind::FrogTongueSnout => (
                45,
                AbilityEffectKind::StickyFrogTongueLash {
                    duration_secs: ABILITY_FROG_TONGUE_DURATION_SECS,
                    range_m: ABILITY_FROG_TONGUE_RANGE_M,
                    pull_speed_mps: ABILITY_FROG_TONGUE_PULL_SPEED_MPS,
                    whip_power_mps: ABILITY_FROG_TONGUE_WHIP_POWER_MPS,
                },
            ),
            GearKind::SpaghettiMustache => (
                55,
                AbilityEffectKind::MamaMiaMeatballRoll {
                    meatball_count: ABILITY_MEATBALL_COUNT,
                    radius_m: ABILITY_MEATBALL_RADIUS_M,
                    launch_speed_mps: ABILITY_MEATBALL_LAUNCH_SPEED_MPS,
                    lifetime_secs: ABILITY_MEATBALL_LIFETIME_SECS,
                    knockback_power_mps: ABILITY_MEATBALL_KNOCKBACK_POWER_MPS,
                },
            ),
            GearKind::BedsheetGhostMask => (
                60,
                AbilityEffectKind::BudgetPoltergeist {
                    duration_secs: ABILITY_POLTERGEIST_DURATION_SECS,
                    radius_m: ABILITY_POLTERGEIST_RADIUS_M,
                    max_haunted: ABILITY_POLTERGEIST_MAX_HAUNTED,
                },
            ),
            GearKind::SnoozeSleepMask => {
                self.snooze_alarm_secs = ABILITY_SNOOZE_NAP_DURATION_SECS;
                self.snooze_alarm_center_m = safe_origin;
                (
                    60,
                    AbilityEffectKind::FiveMoreMinutesAlarm {
                        nap_duration_secs: ABILITY_SNOOZE_NAP_DURATION_SECS,
                        radius_m: ABILITY_SNOOZE_RADIUS_M,
                        alarm_launch_y_mps: ABILITY_SNOOZE_ALARM_LAUNCH_Y_MPS,
                    },
                )
            }
            GearKind::RingLightShades => (
                55,
                AbilityEffectKind::ViralFreezeFrame {
                    duration_secs: ABILITY_RING_LIGHT_DURATION_SECS,
                    range_m: ABILITY_RING_LIGHT_RANGE_M,
                    half_angle_cos: ABILITY_RING_LIGHT_HALF_ANGLE_DEG.to_radians().cos(),
                },
            ),
            GearKind::HoaReadingGlasses => (
                50,
                AbilityEffectKind::ViolationCitationVolley {
                    ticket_count: ABILITY_HOA_TICKET_COUNT,
                    range_m: ABILITY_HOA_RANGE_M,
                    ticket_speed_mps: ABILITY_HOA_TICKET_SPEED_MPS,
                    weight_impulse_mps: ABILITY_HOA_WEIGHT_IMPULSE_MPS,
                },
            ),
            // Pack 3 Back (70..80)
            GearKind::RecallLoopThruster => (
                55,
                AbilityEffectKind::GhostTrailRewind {
                    rewind_secs: ABILITY_RECALL_REWIND_SECS,
                    decoy_blast_radius_m: ABILITY_RECALL_DECOY_RADIUS_M,
                    decoy_blast_power_mps: ABILITY_RECALL_DECOY_POWER_MPS,
                },
            ),
            GearKind::ElasticNoodleRig => {
                self.elastic_anchor_secs = ABILITY_ELASTIC_DURATION_SECS;
                self.elastic_anchor_pos_m = safe_origin;
                (
                    50,
                    AbilityEffectKind::SlingshotNoodleSnap {
                        duration_secs: ABILITY_ELASTIC_DURATION_SECS,
                        max_stretch_m: ABILITY_ELASTIC_MAX_STRETCH_M,
                        snap_power_mps: ABILITY_ELASTIC_SNAP_POWER_MPS,
                        anchor_pos_m: safe_origin,
                    },
                )
            }
            GearKind::JumpPadDispenser => (
                40,
                AbilityEffectKind::DeployableStuntPad {
                    place_dist_m: ABILITY_JUMP_PAD_PLACE_DIST_M,
                    pad_radius_m: ABILITY_JUMP_PAD_RADIUS_M,
                    launch_y_mps: ABILITY_JUMP_PAD_LAUNCH_Y_MPS,
                    launch_fwd_mps: ABILITY_JUMP_PAD_LAUNCH_FWD_MPS,
                    max_live: ABILITY_JUMP_PAD_MAX_LIVE,
                    lifetime_secs: ABILITY_JUMP_PAD_LIFETIME_SECS,
                },
            ),
            GearKind::PocketVoidPack => {
                self.pocket_void_secs = ABILITY_POCKET_VOID_DURATION_SECS;
                (
                    65,
                    AbilityEffectKind::VoidInhaleAndBelch {
                        duration_secs: ABILITY_POCKET_VOID_DURATION_SECS,
                        inhale_radius_m: ABILITY_POCKET_VOID_INHALE_RADIUS_M,
                        max_stored: ABILITY_POCKET_VOID_MAX_STORED,
                        belch_speed_mps: ABILITY_POCKET_VOID_BELCH_SPEED_MPS,
                    },
                )
            }
            GearKind::PopcornKettlePack => {
                self.popcorn_secs = ABILITY_POPCORN_DURATION_SECS;
                (
                    50,
                    AbilityEffectKind::ButteredPopcornBarrage {
                        duration_secs: ABILITY_POPCORN_DURATION_SECS,
                        kernel_count: ABILITY_POPCORN_KERNEL_COUNT,
                        pop_radius_m: ABILITY_POPCORN_POP_RADIUS_M,
                        pop_power_mps: ABILITY_POPCORN_POP_POWER_MPS,
                    },
                )
            }
            GearKind::TubeManPack => {
                self.tube_man_secs = ABILITY_TUBE_MAN_DURATION_SECS;
                (
                    55,
                    AbilityEffectKind::WackyCarLotFlail {
                        duration_secs: ABILITY_TUBE_MAN_DURATION_SECS,
                        arm_reach_m: ABILITY_TUBE_MAN_ARM_REACH_M,
                        swat_power_mps: ABILITY_TUBE_MAN_SWAT_POWER_MPS,
                    },
                )
            }
            GearKind::BubbleWrapCape => {
                self.bubble_wrap_secs = ABILITY_BUBBLE_WRAP_DURATION_SECS;
                (
                    50,
                    AbilityEffectKind::TactilePopArmor {
                        duration_secs: ABILITY_BUBBLE_WRAP_DURATION_SECS,
                        pop_radius_m: ABILITY_BUBBLE_WRAP_POP_RADIUS_M,
                        pop_power_mps: ABILITY_BUBBLE_WRAP_POP_POWER_MPS,
                        max_pops: ABILITY_BUBBLE_WRAP_MAX_POPS,
                    },
                )
            }
            GearKind::EspressoIvPack => {
                self.espresso_secs = ABILITY_ESPRESSO_DURATION_SECS;
                (
                    60,
                    AbilityEffectKind::TripleShotOvercaffeinate {
                        duration_secs: ABILITY_ESPRESSO_DURATION_SECS,
                        speed_mult: ABILITY_ESPRESSO_SPEED_MULT,
                        crowd_radius_m: ABILITY_ESPRESSO_CROWD_RADIUS_M,
                    },
                )
            }
            GearKind::SockThiefCape => (
                55,
                AbilityEffectKind::BarefootShoeHeist {
                    dash_speed_mps: ABILITY_SOCK_THIEF_DASH_SPEED_MPS,
                    vacuum_radius_m: ABILITY_SOCK_THIEF_VACUUM_RADIUS_M,
                    sock_trap_radius_m: ABILITY_SOCK_THIEF_TRAP_RADIUS_M,
                    trap_power_mps: ABILITY_SOCK_THIEF_TRAP_POWER_MPS,
                },
            ),
            GearKind::VelvetRopeBelt => (
                50,
                AbilityEffectKind::InstantQueueBarrier {
                    duration_secs: ABILITY_VELVET_ROPE_DURATION_SECS,
                    rope_width_m: ABILITY_VELVET_ROPE_WIDTH_M,
                    attract_radius_m: ABILITY_VELVET_ROPE_ATTRACT_RADIUS_M,
                    max_live: ABILITY_VELVET_ROPE_MAX_LIVE,
                },
            ),
            // Pack 3 Paws (80..90)
            GearKind::MagClingWalkers => {
                self.mag_cling_secs = ABILITY_MAG_CLING_DURATION_SECS;
                (
                    50,
                    AbilityEffectKind::MagneticWallSurge {
                        duration_secs: ABILITY_MAG_CLING_DURATION_SECS,
                        speed_mult: ABILITY_MAG_CLING_SPEED_MULT,
                        climb_speed_mps: ABILITY_MAG_CLING_CLIMB_SPEED_MPS,
                        leap_y_mps: ABILITY_MAG_CLING_LEAP_Y_MPS,
                        tug_radius_m: ABILITY_MAG_CLING_TUG_RADIUS_M,
                    },
                )
            }
            GearKind::HorizonFlipperPaws => {
                let pull_dir = normalize_or([dir[0], 0.0, dir[2]], [0.0, 0.0, 1.0]);
                self.horizon_flip_secs = ABILITY_HORIZON_FLIP_DURATION_SECS;
                self.horizon_flip_center_m = safe_origin;
                self.horizon_flip_dir = pull_dir;
                (
                    65,
                    AbilityEffectKind::SidewaysGravityBubble {
                        duration_secs: ABILITY_HORIZON_FLIP_DURATION_SECS,
                        radius_m: ABILITY_HORIZON_FLIP_RADIUS_M,
                        gravity_accel_mps2: ABILITY_HORIZON_FLIP_ACCEL_MPS2,
                        pull_dir,
                    },
                )
            }
            GearKind::ZeroFrictionBooties => {
                self.slick_lane_secs = ABILITY_SLICK_LANE_DURATION_SECS;
                (
                    50,
                    AbilityEffectKind::FrictionlessSlickLane {
                        duration_secs: ABILITY_SLICK_LANE_DURATION_SECS,
                        speed_mult: ABILITY_SLICK_LANE_SPEED_MULT,
                        lane_length_m: ABILITY_SLICK_LANE_LENGTH_M,
                        lane_radius_m: ABILITY_SLICK_LANE_RADIUS_M,
                        slide_power_mps: ABILITY_SLICK_LANE_SLIDE_POWER_MPS,
                    },
                )
            }
            GearKind::HardLightPaws => {
                self.hard_light_secs = ABILITY_HARD_LIGHT_DURATION_SECS;
                (
                    60,
                    AbilityEffectKind::LightCycleRibbonWall {
                        duration_secs: ABILITY_HARD_LIGHT_DURATION_SECS,
                        speed_mult: ABILITY_HARD_LIGHT_SPEED_MULT,
                        wall_height_m: ABILITY_HARD_LIGHT_WALL_HEIGHT_M,
                        max_segments: ABILITY_HARD_LIGHT_MAX_SEGMENTS,
                        segment_lifetime_secs: ABILITY_HARD_LIGHT_SEGMENT_LIFETIME_SECS,
                    },
                )
            }
            GearKind::SharkChompSlippers => {
                self.shark_skim_secs = ABILITY_SHARK_SKIM_DURATION_SECS;
                (
                    45,
                    AbilityEffectKind::DorsalFinSkimChomp {
                        duration_secs: ABILITY_SHARK_SKIM_DURATION_SECS,
                        speed_mult: ABILITY_SHARK_SKIM_SPEED_MULT,
                        skim_speed_mps: ABILITY_SHARK_SKIM_SPEED_MPS,
                        chomp_radius_m: ABILITY_SHARK_CHOMP_RADIUS_M,
                        chomp_power_mps: ABILITY_SHARK_CHOMP_POWER_MPS,
                    },
                )
            }
            GearKind::JackInBoxClogs => (
                50,
                AbilityEffectKind::MusicalAmbushUppercut {
                    radius_m: ABILITY_JACK_BOX_RADIUS_M,
                    uppercut_y_mps: ABILITY_JACK_BOX_UPPERCUT_Y_MPS,
                    outward_power_mps: ABILITY_JACK_BOX_OUTWARD_POWER_MPS,
                    ferret_launch_y_mps: ABILITY_JACK_BOX_FERRET_LAUNCH_Y_MPS,
                },
            ),
            GearKind::WaffleIronStompers => (
                55,
                AbilityEffectKind::PancakePressFlatten {
                    radius_m: ABILITY_WAFFLE_RADIUS_M,
                    flatten_duration_secs: ABILITY_WAFFLE_FLATTEN_DURATION_SECS,
                    disc_speed_mps: ABILITY_WAFFLE_DISC_SPEED_MPS,
                    disc_power_mps: ABILITY_WAFFLE_DISC_POWER_MPS,
                },
            ),
            GearKind::DadSocksSandals => (
                50,
                AbilityEffectKind::LawnPridePowerStride {
                    range_m: ABILITY_DAD_SANDALS_RANGE_M,
                    half_angle_cos: ABILITY_DAD_SANDALS_HALF_ANGLE_DEG.to_radians().cos(),
                    mow_power_mps: ABILITY_DAD_SANDALS_MOW_POWER_MPS,
                    cringe_radius_m: ABILITY_DAD_SANDALS_CRINGE_RADIUS_M,
                    cringe_power_mps: ABILITY_DAD_SANDALS_CRINGE_POWER_MPS,
                },
            ),
            GearKind::WetCementBoots => (
                50,
                AbilityEffectKind::QuickDrySidewalkTrap {
                    puddle_count: ABILITY_CEMENT_PUDDLE_COUNT,
                    max_live: ABILITY_CEMENT_MAX_LIVE,
                    puddle_radius_m: ABILITY_CEMENT_PUDDLE_RADIUS_M,
                    lock_duration_secs: ABILITY_CEMENT_LOCK_DURATION_SECS,
                },
            ),
            GearKind::DiggingPaws => {
                self.digging_secs = ABILITY_DIGGING_DURATION_SECS;
                (
                    45,
                    AbilityEffectKind::FrenziedFerretExcavation {
                        duration_secs: ABILITY_DIGGING_DURATION_SECS,
                        speed_mult: ABILITY_DIGGING_SPEED_MULT,
                        clod_speed_mps: ABILITY_DIGGING_CLOD_SPEED_MPS,
                        clod_radius_m: ABILITY_DIGGING_CLOD_RADIUS_M,
                        clod_power_mps: ABILITY_DIGGING_CLOD_POWER_MPS,
                    },
                )
            }
            // Pack 3 Hand (90..100)
            GearKind::BoomerangDisc => (
                50,
                AbilityEffectKind::SixBounceRicochetThrow {
                    max_bounces: ABILITY_BOOMERANG_MAX_BOUNCES,
                    disc_speed_mps: ABILITY_BOOMERANG_SPEED_MPS,
                    chain_radius_m: ABILITY_BOOMERANG_CHAIN_RADIUS_M,
                    hit_power_mps: ABILITY_BOOMERANG_HIT_POWER_MPS,
                },
            ),
            GearKind::HyperWinchCoupler => (
                50,
                AbilityEffectKind::DualObjectEnergyWinch {
                    range_m: ABILITY_WINCH_RANGE_M,
                    max_pair_dist_m: ABILITY_WINCH_MAX_PAIR_DIST_M,
                    pull_speed_mps: ABILITY_WINCH_PULL_SPEED_MPS,
                    duration_secs: ABILITY_WINCH_DURATION_SECS,
                },
            ),
            GearKind::HeliumBalloonBunch => (
                30,
                AbilityEffectKind::BuoyancyTieUp {
                    range_m: ABILITY_HELIUM_RANGE_M,
                    max_balloons: ABILITY_HELIUM_MAX_BALLOONS,
                    duration_secs: ABILITY_HELIUM_DURATION_SECS,
                    lift_per_balloon_mps2: ABILITY_HELIUM_LIFT_PER_BALLOON_MPS2,
                },
            ),
            GearKind::CustardPiePlatter => (
                40,
                AbilityEffectKind::WhippedCreamBullseye {
                    range_m: ABILITY_PIE_RANGE_M,
                    pie_speed_mps: ABILITY_PIE_SPEED_MPS,
                    splat_radius_m: ABILITY_PIE_SPLAT_RADIUS_M,
                    blind_duration_secs: ABILITY_PIE_BLIND_DURATION_SECS,
                },
            ),
            GearKind::RubberChicken => (
                45,
                AbilityEffectKind::ContagiousSquawkBounce {
                    range_m: ABILITY_RUBBER_CHICKEN_RANGE_M,
                    radius_m: ABILITY_RUBBER_CHICKEN_RADIUS_M,
                    bounce_duration_secs: ABILITY_RUBBER_CHICKEN_DURATION_SECS,
                    slap_power_mps: ABILITY_RUBBER_CHICKEN_SLAP_POWER_MPS,
                },
            ),
            GearKind::GiantFoamFinger => (
                55,
                AbilityEffectKind::JumbotronMegaPoke {
                    range_m: ABILITY_FOAM_FINGER_RANGE_M,
                    radius_m: ABILITY_FOAM_FINGER_RADIUS_M,
                    home_run_speed_mps: ABILITY_FOAM_FINGER_HOME_RUN_SPEED_MPS,
                    up_lift_mps: ABILITY_FOAM_FINGER_UP_LIFT_MPS,
                },
            ),
            GearKind::DadBbqTongs => (
                45,
                AbilityEffectKind::ClickClickBurgerFlip {
                    range_m: ABILITY_BBQ_TONGS_RANGE_M,
                    half_angle_cos: ABILITY_BBQ_TONGS_HALF_ANGLE_DEG.to_radians().cos(),
                    flip_y_mps: ABILITY_BBQ_TONGS_FLIP_Y_MPS,
                    flip_out_mps: ABILITY_BBQ_TONGS_FLIP_OUT_MPS,
                },
            ),
            GearKind::KaraokeMic => {
                self.karaoke_secs = ABILITY_KARAOKE_DURATION_SECS;
                (
                    60,
                    AbilityEffectKind::AutoTunedPowerBallad {
                        duration_secs: ABILITY_KARAOKE_DURATION_SECS,
                        radius_m: ABILITY_KARAOKE_RADIUS_M,
                        pulse_power_mps: ABILITY_KARAOKE_PULSE_POWER_MPS,
                    },
                )
            }
            GearKind::TaxAuditBriefcase => (
                65,
                AbilityEffectKind::AssetSeizureSlam {
                    radius_m: ABILITY_TAX_AUDIT_RADIUS_M,
                    slam_power_mps: ABILITY_TAX_AUDIT_SLAM_POWER_MPS,
                    paper_count: ABILITY_TAX_AUDIT_PAPER_COUNT,
                },
            ),
            GearKind::EndlessReceipt => {
                self.receipt_whip_secs = ABILITY_RECEIPT_WHIP_DURATION_SECS;
                (
                    45,
                    AbilityEffectKind::TenMeterCouponWhip {
                        duration_secs: ABILITY_RECEIPT_WHIP_DURATION_SECS,
                        range_m: ABILITY_RECEIPT_WHIP_RANGE_M,
                        half_angle_cos: ABILITY_RECEIPT_WHIP_HALF_ANGLE_DEG.to_radians().cos(),
                        whip_power_mps: ABILITY_RECEIPT_WHIP_POWER_MPS,
                    },
                )
            }
            // Pack 4 Head (100..110)
            GearKind::PinballBumperCrown => (
                50,
                AbilityEffectKind::ArcadeBumperDrop {
                    bumper_count: ABILITY_PINBALL_BUMPER_COUNT,
                    max_live: ABILITY_PINBALL_BUMPER_MAX_LIVE,
                    lifetime_secs: ABILITY_PINBALL_BUMPER_LIFETIME_SECS,
                    bumper_radius_m: ABILITY_PINBALL_BUMPER_RADIUS_M,
                    ricochet_speed_mps: ABILITY_PINBALL_BUMPER_RICOCHET_MPS,
                },
            ),
            GearKind::StormcloudBeanie => {
                self.stormcloud_secs = ABILITY_STORMCLOUD_DURATION_SECS;
                (
                    60,
                    AbilityEffectKind::MiniThunderheadPatrol {
                        duration_secs: ABILITY_STORMCLOUD_DURATION_SECS,
                        drift_speed_mps: ABILITY_STORMCLOUD_DRIFT_SPEED_MPS,
                        zap_radius_m: ABILITY_STORMCLOUD_ZAP_RADIUS_M,
                        zap_interval_secs: ABILITY_STORMCLOUD_ZAP_INTERVAL_SECS,
                        zap_power_mps: ABILITY_STORMCLOUD_ZAP_POWER_MPS,
                    },
                )
            }
            GearKind::DominoTopHat => (
                60,
                AbilityEffectKind::KineticDominoCascade {
                    domino_count: ABILITY_DOMINO_COUNT,
                    domino_height_m: ABILITY_DOMINO_HEIGHT_M,
                    spacing_m: ABILITY_DOMINO_SPACING_M,
                    step_delay_secs: ABILITY_DOMINO_STEP_DELAY_SECS,
                    finale_radius_m: ABILITY_DOMINO_FINALE_RADIUS_M,
                    finale_power_mps: ABILITY_DOMINO_FINALE_POWER_MPS,
                },
            ),
            GearKind::JugglerJesterCap => {
                self.juggler_active_secs = ABILITY_JUGGLER_DURATION_SECS;
                (
                    55,
                    AbilityEffectKind::FigureEightOrbitSpike {
                        duration_secs: ABILITY_JUGGLER_DURATION_SECS,
                        scoop_radius_m: ABILITY_JUGGLER_SCOOP_RADIUS_M,
                        max_juggled: ABILITY_JUGGLER_MAX_TARGETS,
                        spike_speed_mps: ABILITY_JUGGLER_SPIKE_SPEED_MPS,
                    },
                )
            }
            GearKind::CuckooClockHelm => (
                55,
                AbilityEffectKind::FiveBeatCuckooPunch {
                    duration_secs: ABILITY_CUCKOO_DURATION_SECS,
                    beat_count: ABILITY_CUCKOO_BEAT_COUNT,
                    beat_interval_secs: ABILITY_CUCKOO_BEAT_INTERVAL_SECS,
                    punch_reach_m: ABILITY_CUCKOO_PUNCH_REACH_M,
                    punch_power_mps: ABILITY_CUCKOO_PUNCH_POWER_MPS,
                    gong_radius_m: ABILITY_CUCKOO_GONG_RADIUS_M,
                    gong_power_mps: ABILITY_CUCKOO_GONG_POWER_MPS,
                },
            ),
            GearKind::MoleMinerHelmet => {
                self.mole_burrow_secs = ABILITY_MOLE_DURATION_SECS;
                (
                    55,
                    AbilityEffectKind::TurfGeyserBurrow {
                        duration_secs: ABILITY_MOLE_DURATION_SECS,
                        speed_mult: ABILITY_MOLE_SPEED_MULT,
                        geyser_radius_m: ABILITY_MOLE_GEYSER_RADIUS_M,
                        geyser_up_mps: ABILITY_MOLE_GEYSER_UP_MPS,
                        geyser_out_mps: ABILITY_MOLE_GEYSER_OUT_MPS,
                    },
                )
            }
            GearKind::OrbitalDishBeanie => {
                self.orbital_strike_delay_secs = ABILITY_ORBITAL_LOCK_DELAY_SECS;
                self.orbital_strike_target_m = [
                    safe_origin[0] + dir[0] * ABILITY_ORBITAL_TARGET_DIST_M,
                    safe_origin[1],
                    safe_origin[2] + dir[2] * ABILITY_ORBITAL_TARGET_DIST_M,
                ];
                (
                    70,
                    AbilityEffectKind::OrbitalIonSkyStrike {
                        lock_delay_secs: ABILITY_ORBITAL_LOCK_DELAY_SECS,
                        target_dist_m: ABILITY_ORBITAL_TARGET_DIST_M,
                        lure_radius_m: ABILITY_ORBITAL_LURE_RADIUS_M,
                        beam_height_m: ABILITY_ORBITAL_BEAM_HEIGHT_M,
                        beam_radius_m: ABILITY_ORBITAL_BEAM_RADIUS_M,
                        blast_power_mps: ABILITY_ORBITAL_BLAST_POWER_MPS,
                    },
                )
            }
            GearKind::PuppeteerBeret => {
                self.puppeteer_secs = ABILITY_PUPPETEER_DURATION_SECS;
                (
                    60,
                    AbilityEffectKind::MarionetteMirrorStrings {
                        duration_secs: ABILITY_PUPPETEER_DURATION_SECS,
                        tether_radius_m: ABILITY_PUPPETEER_RADIUS_M,
                        max_puppets: ABILITY_PUPPETEER_MAX_PUPPETS,
                        release_pop_mps: ABILITY_PUPPETEER_RELEASE_POP_MPS,
                    },
                )
            }
            GearKind::ChopperBeanie => {
                self.heli_hover_secs = ABILITY_HELI_DURATION_SECS;
                (
                    55,
                    AbilityEffectKind::VtolDownwashHover {
                        duration_secs: ABILITY_HELI_DURATION_SECS,
                        max_altitude_m: ABILITY_HELI_MAX_ALTITUDE_M,
                        climb_speed_mps: ABILITY_HELI_CLIMB_SPEED_MPS,
                        air_steer_speed_mps: ABILITY_HELI_AIR_STEER_SPEED_MPS,
                        downwash_radius_m: ABILITY_HELI_DOWNWASH_RADIUS_M,
                        downwash_power_mps: ABILITY_HELI_DOWNWASH_POWER_MPS,
                    },
                )
            }
            GearKind::VolcanoTikiCrown => (
                60,
                AbilityEffectKind::MagmaMortarBarrage {
                    mortar_count: ABILITY_VOLCANO_MORTAR_COUNT,
                    spread_radius_m: ABILITY_VOLCANO_SPREAD_RADIUS_M,
                    puddle_radius_m: ABILITY_VOLCANO_PUDDLE_RADIUS_M,
                    puddle_lifetime_secs: ABILITY_VOLCANO_PUDDLE_LIFETIME_SECS,
                    hop_impulse_mps: ABILITY_VOLCANO_HOP_IMPULSE_MPS,
                },
            ),
            // Pack 4 Face (110..120)
            GearKind::KaleidoscopeGoggles => {
                self.saturn_rings_secs = ABILITY_SATURN_DURATION_SECS;
                (
                    65,
                    AbilityEffectKind::CounterSpinSaturnRings {
                        duration_secs: ABILITY_SATURN_DURATION_SECS,
                        inner_radius_m: ABILITY_SATURN_INNER_RADIUS_M,
                        outer_radius_m: ABILITY_SATURN_OUTER_RADIUS_M,
                        inner_orbit_mps: ABILITY_SATURN_INNER_ORBIT_MPS,
                        outer_orbit_mps: ABILITY_SATURN_OUTER_ORBIT_MPS,
                        slingshot_power_mps: ABILITY_SATURN_SLINGSHOT_POWER_MPS,
                    },
                )
            }
            GearKind::XRayBlueprintSpecs => (
                55,
                AbilityEffectKind::RibcageScanLootPop {
                    duration_secs: ABILITY_XRAY_DURATION_SECS,
                    range_m: ABILITY_XRAY_RANGE_M,
                    half_angle_cos: ABILITY_XRAY_HALF_ANGLE_DEG.to_radians().cos(),
                    jolt_up_mps: ABILITY_XRAY_JOLT_UP_MPS,
                    treasure_count: ABILITY_XRAY_TREASURE_COUNT,
                },
            ),
            GearKind::AuctioneerMonocle => {
                self.auction_secs = ABILITY_AUCTION_DURATION_SECS;
                self.auction_center_m = [
                    safe_origin[0] + dir[0] * 4.5,
                    safe_origin[1],
                    safe_origin[2] + dir[2] * 4.5,
                ];
                (
                    65,
                    AbilityEffectKind::BiddingWarScrum {
                        duration_secs: ABILITY_AUCTION_DURATION_SECS,
                        attract_radius_m: ABILITY_AUCTION_ATTRACT_RADIUS_M,
                        gavel_blast_radius_m: ABILITY_AUCTION_GAVEL_RADIUS_M,
                        gavel_blast_power_mps: ABILITY_AUCTION_GAVEL_POWER_MPS,
                    },
                )
            }
            GearKind::PeriscopeVisor => (
                55,
                AbilityEffectKind::ClockworkHomingTorpedo {
                    max_range_m: ABILITY_TORPEDO_MAX_RANGE_M,
                    speed_mps: ABILITY_TORPEDO_SPEED_MPS,
                    turn_rate_rad_s: ABILITY_TORPEDO_TURN_RATE_RAD_S,
                    spout_radius_m: ABILITY_TORPEDO_SPOUT_RADIUS_M,
                    spout_up_mps: ABILITY_TORPEDO_SPOUT_UP_MPS,
                },
            ),
            GearKind::Cinema3DGlasses => {
                self.anaglyph_secs = ABILITY_ANAGLYPH_DURATION_SECS;
                self.anaglyph_center_m = safe_origin;
                (
                    60,
                    AbilityEffectKind::AnaglyphEchoSnap {
                        duration_secs: ABILITY_ANAGLYPH_DURATION_SECS,
                        radius_m: ABILITY_ANAGLYPH_RADIUS_M,
                        split_offset_m: ABILITY_ANAGLYPH_SPLIT_OFFSET_M,
                        snap_up_mps: ABILITY_ANAGLYPH_SNAP_UP_MPS,
                        snap_out_mps: ABILITY_ANAGLYPH_SNAP_OUT_MPS,
                    },
                )
            }
            GearKind::ArcWelderMask => (
                55,
                AbilityEffectKind::SculptureClusterWeld {
                    duration_secs: ABILITY_ARC_WELDER_DURATION_SECS,
                    weld_radius_m: ABILITY_ARC_WELDER_RADIUS_M,
                    max_welded: ABILITY_ARC_WELDER_MAX_WELDED,
                    spin_impulse_mps: ABILITY_ARC_WELDER_SPIN_IMPULSE_MPS,
                },
            ),
            GearKind::OperaSniperGlasses => (
                60,
                AbilityEffectKind::AnvilAirMailSnipe {
                    max_range_m: ABILITY_ANVIL_SNIPE_RANGE_M,
                    half_angle_cos: ABILITY_ANVIL_SNIPE_HALF_ANGLE_DEG.to_radians().cos(),
                    drop_height_m: ABILITY_ANVIL_DROP_HEIGHT_M,
                    anvil_mass_kg: ABILITY_ANVIL_MASS_KG,
                    impact_radius_m: ABILITY_ANVIL_IMPACT_RADIUS_M,
                    impact_power_mps: ABILITY_ANVIL_IMPACT_POWER_MPS,
                },
            ),
            GearKind::SudsFoamBeard => (
                50,
                AbilityEffectKind::ExpandingFoamHills {
                    mound_count: ABILITY_FOAM_MOUND_COUNT,
                    start_radius_m: ABILITY_FOAM_START_RADIUS_M,
                    max_radius_m: ABILITY_FOAM_MAX_RADIUS_M,
                    lifetime_secs: ABILITY_FOAM_LIFETIME_SECS,
                    bounce_power_mps: ABILITY_FOAM_BOUNCE_POWER_MPS,
                },
            ),
            GearKind::HypnoParadeSpecs => {
                self.parade_active_secs = ABILITY_PARADE_DURATION_SECS;
                (
                    60,
                    AbilityEffectKind::BreadcrumbMarchingBand {
                        duration_secs: ABILITY_PARADE_DURATION_SECS,
                        recruit_radius_m: ABILITY_PARADE_RECRUIT_RADIUS_M,
                        max_marchers: ABILITY_PARADE_MAX_MARCHERS,
                        starburst_power_mps: ABILITY_PARADE_STARBURST_POWER_MPS,
                    },
                )
            }
            GearKind::ThermalLockNvgs => (
                55,
                AbilityEffectKind::ThermalMicroDartRipple {
                    range_m: ABILITY_THERMAL_NVG_RANGE_M,
                    half_angle_cos: ABILITY_THERMAL_NVG_HALF_ANGLE_DEG.to_radians().cos(),
                    max_targets: ABILITY_THERMAL_NVG_MAX_TARGETS,
                    ripple_interval_secs: ABILITY_THERMAL_NVG_RIPPLE_INTERVAL_SECS,
                    dart_speed_mps: ABILITY_THERMAL_NVG_DART_SPEED_MPS,
                    dart_power_mps: ABILITY_THERMAL_NVG_DART_POWER_MPS,
                },
            ),
            // Pack 4 Back (120..130)
            GearKind::SeesawPlankPack => (
                50,
                AbilityEffectKind::FulcrumCatapultSeesaw {
                    place_dist_m: ABILITY_SEESAW_PLACE_DIST_M,
                    plank_length_m: ABILITY_SEESAW_PLANK_LENGTH_M,
                    launch_height_m: ABILITY_SEESAW_LAUNCH_HEIGHT_M,
                    launch_y_mps: ABILITY_SEESAW_LAUNCH_Y_MPS,
                    max_live: ABILITY_SEESAW_MAX_LIVE,
                    lifetime_secs: ABILITY_SEESAW_LIFETIME_SECS,
                },
            ),
            GearKind::ConveyorBeltPack => (
                50,
                AbilityEffectKind::MotorizedTreadmillStrip {
                    place_dist_m: ABILITY_CONVEYOR_PLACE_DIST_M,
                    belt_length_m: ABILITY_CONVEYOR_LENGTH_M,
                    belt_width_m: ABILITY_CONVEYOR_WIDTH_M,
                    belt_speed_mps: ABILITY_CONVEYOR_SPEED_MPS,
                    max_live: ABILITY_CONVEYOR_MAX_LIVE,
                    lifetime_secs: ABILITY_CONVEYOR_LIFETIME_SECS,
                },
            ),
            GearKind::ChromeToasterPack => {
                self.toaster_heat_secs = ABILITY_TOASTER_HEAT_SECS;
                (
                    50,
                    AbilityEffectKind::DoubleToastPopLaunch {
                        heat_delay_secs: ABILITY_TOASTER_HEAT_SECS,
                        toast_diameter_m: ABILITY_TOASTER_TOAST_DIAMETER_M,
                        toast_speed_mps: ABILITY_TOASTER_TOAST_SPEED_MPS,
                        toast_power_mps: ABILITY_TOASTER_TOAST_POWER_MPS,
                        ferret_pop_y_mps: ABILITY_TOASTER_FERRET_POP_Y_MPS,
                    },
                )
            }
            GearKind::StuntKitePack => {
                self.stunt_kite_secs = ABILITY_STUNT_KITE_DURATION_SECS;
                (
                    55,
                    AbilityEffectKind::FigureEightParasailSwoop {
                        duration_secs: ABILITY_STUNT_KITE_DURATION_SECS,
                        kite_altitude_m: ABILITY_STUNT_KITE_ALTITUDE_M,
                        pull_speed_mps: ABILITY_STUNT_KITE_PULL_SPEED_MPS,
                        tail_reach_m: ABILITY_STUNT_KITE_TAIL_REACH_M,
                        clothesline_power_mps: ABILITY_STUNT_KITE_CLOTHESLINE_MPS,
                    },
                )
            }
            GearKind::ZiplineSpoolPack => {
                self.zipline_post_a_active = true;
                self.zipline_post_a_pos_m = safe_origin;
                (
                    45,
                    AbilityEffectKind::ZiplineAnchorPostA {
                        anchor_pos_m: safe_origin,
                        max_span_m: ABILITY_ZIPLINE_MAX_SPAN_M,
                        cable_lifetime_secs: ABILITY_ZIPLINE_LIFETIME_SECS,
                        zip_speed_mps: ABILITY_ZIPLINE_ZIP_SPEED_MPS,
                    },
                )
            }
            GearKind::PaintballSentryPack => (
                55,
                AbilityEffectKind::RainbowPaintballTurret {
                    place_dist_m: ABILITY_SENTRY_PLACE_DIST_M,
                    target_range_m: ABILITY_SENTRY_TARGET_RANGE_M,
                    fire_interval_secs: ABILITY_SENTRY_FIRE_INTERVAL_SECS,
                    ball_speed_mps: ABILITY_SENTRY_BALL_SPEED_MPS,
                    splat_power_mps: ABILITY_SENTRY_SPLAT_POWER_MPS,
                    max_live: ABILITY_SENTRY_MAX_LIVE,
                    lifetime_secs: ABILITY_SENTRY_LIFETIME_SECS,
                },
            ),
            GearKind::StuntRampPack => (
                45,
                AbilityEffectKind::DeployableBoosterRamp {
                    place_dist_m: ABILITY_STUNT_RAMP_PLACE_DIST_M,
                    ramp_length_m: ABILITY_STUNT_RAMP_LENGTH_M,
                    ramp_width_m: ABILITY_STUNT_RAMP_WIDTH_M,
                    boost_speed_mps: ABILITY_STUNT_RAMP_BOOST_SPEED_MPS,
                    boost_up_mps: ABILITY_STUNT_RAMP_BOOST_UP_MPS,
                    max_live: ABILITY_STUNT_RAMP_MAX_LIVE,
                    lifetime_secs: ABILITY_STUNT_RAMP_LIFETIME_SECS,
                },
            ),
            GearKind::BouncyCastlePack => (
                50,
                AbilityEffectKind::CompoundingCastlePad {
                    place_dist_m: ABILITY_BOUNCY_CASTLE_PLACE_DIST_M,
                    pad_size_m: ABILITY_BOUNCY_CASTLE_SIZE_M,
                    base_bounce_y_mps: ABILITY_BOUNCY_CASTLE_BASE_Y_MPS,
                    bounce_growth_mult: ABILITY_BOUNCY_CASTLE_GROWTH_MULT,
                    lifetime_secs: ABILITY_BOUNCY_CASTLE_LIFETIME_SECS,
                },
            ),
            GearKind::HotPotatoBombPack => (
                60,
                AbilityEffectKind::PassTheBombPanic {
                    cast_range_m: ABILITY_HOT_POTATO_CAST_RANGE_M,
                    fuse_secs: ABILITY_HOT_POTATO_FUSE_SECS,
                    pass_radius_m: ABILITY_HOT_POTATO_PASS_RADIUS_M,
                    base_blast_radius_m: ABILITY_HOT_POTATO_BASE_RADIUS_M,
                    base_blast_power_mps: ABILITY_HOT_POTATO_BASE_POWER_MPS,
                    power_per_pass_mps: ABILITY_HOT_POTATO_POWER_PER_PASS_MPS,
                },
            ),
            GearKind::RailCannonPack => {
                self.rail_implode_delay_secs = ABILITY_RAIL_IMPLODE_DELAY_SECS;
                self.rail_origin_m = [safe_origin[0], safe_origin[1] + 0.55, safe_origin[2]];
                self.rail_dir = dir;
                (
                    65,
                    AbilityEffectKind::SupersonicVacuumTunnel {
                        range_m: ABILITY_RAIL_RANGE_M,
                        slug_radius_m: ABILITY_RAIL_SLUG_RADIUS_M,
                        slug_power_mps: ABILITY_RAIL_SLUG_POWER_MPS,
                        implode_delay_secs: ABILITY_RAIL_IMPLODE_DELAY_SECS,
                        vacuum_radius_m: ABILITY_RAIL_VACUUM_RADIUS_M,
                        vacuum_pull_mps: ABILITY_RAIL_VACUUM_PULL_MPS,
                    },
                )
            }
            // Pack 4 Paws (130..140)
            GearKind::IceRinkBlades => {
                self.ice_rink_carve_secs = ABILITY_ICE_RINK_CARVE_SECS;
                (
                    50,
                    AbilityEffectKind::FigureEightIceTrail {
                        carve_duration_secs: ABILITY_ICE_RINK_CARVE_SECS,
                        speed_mult: ABILITY_ICE_RINK_SPEED_MULT,
                        max_tiles: ABILITY_ICE_RINK_MAX_TILES,
                        tile_radius_m: ABILITY_ICE_RINK_TILE_RADIUS_M,
                        tile_lifetime_secs: ABILITY_ICE_RINK_TILE_LIFETIME_SECS,
                        spin_slide_power_mps: ABILITY_ICE_RINK_SLIDE_POWER_MPS,
                    },
                )
            }
            GearKind::SuctionOctoPaws => {
                self.octo_chain_secs = ABILITY_OCTO_DURATION_SECS;
                (
                    55,
                    AbilityEffectKind::PinballPlungerChainDash {
                        duration_secs: ABILITY_OCTO_DURATION_SECS,
                        base_dash_speed_mps: ABILITY_OCTO_BASE_DASH_MPS,
                        ricochet_speed_mult: ABILITY_OCTO_RICOCHET_MULT,
                        max_bounces: ABILITY_OCTO_MAX_BOUNCES,
                        bump_radius_m: ABILITY_OCTO_BUMP_RADIUS_M,
                        bump_power_mps: ABILITY_OCTO_BUMP_POWER_MPS,
                    },
                )
            }
            GearKind::QuicksandSandals => {
                self.quicksand_secs = ABILITY_QUICKSAND_DURATION_SECS;
                self.quicksand_center_m = [
                    safe_origin[0] + dir[0] * 3.5,
                    safe_origin[1],
                    safe_origin[2] + dir[2] * 3.5,
                ];
                (
                    60,
                    AbilityEffectKind::QuicksandVortexBurp {
                        duration_secs: ABILITY_QUICKSAND_DURATION_SECS,
                        radius_m: ABILITY_QUICKSAND_RADIUS_M,
                        swirl_speed_mps: ABILITY_QUICKSAND_SWIRL_MPS,
                        pull_speed_mps: ABILITY_QUICKSAND_PULL_MPS,
                        burp_up_mps: ABILITY_QUICKSAND_BURP_UP_MPS,
                    },
                )
            }
            GearKind::VelcroStackSocks => {
                self.velcro_tower_active_secs = ABILITY_VELCRO_DURATION_SECS;
                (
                    60,
                    AbilityEffectKind::VelcroJengaStack {
                        duration_secs: ABILITY_VELCRO_DURATION_SECS,
                        gather_radius_m: ABILITY_VELCRO_GATHER_RADIUS_M,
                        max_stacked: ABILITY_VELCRO_MAX_STACKED,
                        kick_power_mps: ABILITY_VELCRO_KICK_POWER_MPS,
                    },
                )
            }
            GearKind::MeteorCraterBoots => {
                self.meteor_hover_secs = ABILITY_METEOR_HOVER_SECS;
                (
                    65,
                    AbilityEffectKind::CometHoverDiveBomb {
                        rocket_height_m: ABILITY_METEOR_ROCKET_HEIGHT_M,
                        launch_y_mps: ABILITY_METEOR_LAUNCH_Y_MPS,
                        hover_secs: ABILITY_METEOR_HOVER_SECS,
                        dive_speed_mps: ABILITY_METEOR_DIVE_SPEED_MPS,
                        crater_radius_m: ABILITY_METEOR_CRATER_RADIUS_M,
                        crater_power_mps: ABILITY_METEOR_CRATER_POWER_MPS,
                    },
                )
            }
            GearKind::TapDanceOxfords => {
                self.tap_dance_secs = ABILITY_TAP_DANCE_DURATION_SECS;
                (
                    55,
                    AbilityEffectKind::FourBeatTapSequencer {
                        duration_secs: ABILITY_TAP_DANCE_DURATION_SECS,
                        beat_interval_secs: ABILITY_TAP_DANCE_BEAT_INTERVAL_SECS,
                        shock_range_m: ABILITY_TAP_DANCE_SHOCK_RANGE_M,
                        hop_power_mps: ABILITY_TAP_DANCE_HOP_POWER_MPS,
                        finale_radius_m: ABILITY_TAP_DANCE_FINALE_RADIUS_M,
                        finale_power_mps: ABILITY_TAP_DANCE_FINALE_POWER_MPS,
                    },
                )
            }
            GearKind::CoasterLoopSkates => {
                self.coaster_loop_secs = ABILITY_COASTER_LOOP_DURATION_SECS;
                (
                    60,
                    AbilityEffectKind::CoasterLoopLaunch {
                        loop_radius_m: ABILITY_COASTER_LOOP_RADIUS_M,
                        track_lifetime_secs: ABILITY_COASTER_TRACK_LIFETIME_SECS,
                        loop_duration_secs: ABILITY_COASTER_LOOP_DURATION_SECS,
                        exit_speed_mps: ABILITY_COASTER_EXIT_SPEED_MPS,
                    },
                )
            }
            GearKind::CircusStiltPaws => {
                self.stilts_secs = ABILITY_STILTS_DURATION_SECS;
                (
                    55,
                    AbilityEffectKind::TelescopingCircusStilts {
                        duration_secs: ABILITY_STILTS_DURATION_SECS,
                        stilt_height_m: ABILITY_STILTS_HEIGHT_M,
                        speed_mult: ABILITY_STILTS_SPEED_MULT,
                        sweep_radius_m: ABILITY_STILTS_SWEEP_RADIUS_M,
                        sweep_power_mps: ABILITY_STILTS_SWEEP_POWER_MPS,
                    },
                )
            }
            GearKind::PinballFlipperShoes => (
                55,
                AbilityEffectKind::TwinArcadeFlippers {
                    place_dist_m: ABILITY_FLIPPERS_PLACE_DIST_M,
                    paddle_length_m: ABILITY_FLIPPERS_PADDLE_LENGTH_M,
                    lifetime_secs: ABILITY_FLIPPERS_LIFETIME_SECS,
                    whip_power_mps: ABILITY_FLIPPERS_WHIP_POWER_MPS,
                    up_lift_mps: ABILITY_FLIPPERS_UP_LIFT_MPS,
                },
            ),
            GearKind::BubbleElevatorBoots => (
                50,
                AbilityEffectKind::GlassyBubbleElevator {
                    column_height_m: ABILITY_BUBBLE_ELEVATOR_HEIGHT_M,
                    column_radius_m: ABILITY_BUBBLE_ELEVATOR_RADIUS_M,
                    lifetime_secs: ABILITY_BUBBLE_ELEVATOR_LIFETIME_SECS,
                    ascent_speed_mps: ABILITY_BUBBLE_ELEVATOR_ASCENT_MPS,
                },
            ),
            // Pack 4 Hand (140..150)
            GearKind::AnglerFishingRod => {
                self.fishing_hooked = true;
                self.fishing_reel_secs = ABILITY_ANGLER_DURATION_SECS;
                (
                    50,
                    AbilityEffectKind::AnglerCastBobber {
                        cast_range_m: ABILITY_ANGLER_CAST_RANGE_M,
                        bobber_speed_mps: ABILITY_ANGLER_BOBBER_SPEED_MPS,
                        reel_duration_secs: ABILITY_ANGLER_DURATION_SECS,
                        reel_speed_mps: ABILITY_ANGLER_REEL_SPEED_MPS,
                    },
                )
            }
            GearKind::WreckingBallCrane => (
                65,
                AbilityEffectKind::PendulumWreckingCrane {
                    duration_secs: ABILITY_WRECKING_DURATION_SECS,
                    gantry_height_m: ABILITY_WRECKING_GANTRY_HEIGHT_M,
                    ball_diameter_m: ABILITY_WRECKING_BALL_DIAMETER_M,
                    swing_span_m: ABILITY_WRECKING_SWING_SPAN_M,
                    impact_power_mps: ABILITY_WRECKING_IMPACT_POWER_MPS,
                },
            ),
            GearKind::CometYoYo => {
                self.yoyo_sleep_secs = ABILITY_YOYO_SLEEP_SECS;
                (
                    50,
                    AbilityEffectKind::CometYoYoSleeper {
                        sleep_duration_secs: ABILITY_YOYO_SLEEP_SECS,
                        string_length_m: ABILITY_YOYO_STRING_LENGTH_M,
                        sweep_radius_m: ABILITY_YOYO_SWEEP_RADIUS_M,
                        sweep_power_mps: ABILITY_YOYO_SWEEP_POWER_MPS,
                        snap_pull_mps: ABILITY_YOYO_SNAP_PULL_MPS,
                    },
                )
            }
            GearKind::AlpineCheeseWheel => (
                60,
                AbilityEffectKind::AlpineCheeseRollChase {
                    wheel_diameter_m: ABILITY_CHEESE_DIAMETER_M,
                    roll_speed_mps: ABILITY_CHEESE_ROLL_SPEED_MPS,
                    lifetime_secs: ABILITY_CHEESE_LIFETIME_SECS,
                    chase_radius_m: ABILITY_CHEESE_CHASE_RADIUS_M,
                    bump_power_mps: ABILITY_CHEESE_BUMP_POWER_MPS,
                },
            ),
            GearKind::BoxingGloveTrap => (
                50,
                AbilityEffectKind::AccordionHaymakerTrap {
                    place_dist_m: ABILITY_BOXING_TRAP_PLACE_DIST_M,
                    max_live: ABILITY_BOXING_TRAP_MAX_LIVE,
                    lifetime_secs: ABILITY_BOXING_TRAP_LIFETIME_SECS,
                    trigger_radius_m: ABILITY_BOXING_TRAP_TRIGGER_RADIUS_M,
                    punch_reach_m: ABILITY_BOXING_TRAP_PUNCH_REACH_M,
                    haymaker_power_mps: ABILITY_BOXING_TRAP_HAYMAKER_MPS,
                },
            ),
            GearKind::MaestroBaton => {
                self.maestro_secs = ABILITY_MAESTRO_DURATION_SECS;
                (
                    65,
                    AbilityEffectKind::SymphonyStaffCrescendo {
                        duration_secs: ABILITY_MAESTRO_DURATION_SECS,
                        radius_m: ABILITY_MAESTRO_RADIUS_M,
                        max_targets: ABILITY_MAESTRO_MAX_TARGETS,
                        slam_power_mps: ABILITY_MAESTRO_SLAM_POWER_MPS,
                    },
                )
            }
            GearKind::PartyDroneRemote => {
                self.party_drone_secs = ABILITY_PARTY_DRONE_DURATION_SECS;
                (
                    60,
                    AbilityEffectKind::QuadRotorPartyDrone {
                        duration_secs: ABILITY_PARTY_DRONE_DURATION_SECS,
                        orbit_radius_m: ABILITY_PARTY_DRONE_ORBIT_RADIUS_M,
                        dart_interval_secs: ABILITY_PARTY_DRONE_DART_INTERVAL_SECS,
                        dart_range_m: ABILITY_PARTY_DRONE_DART_RANGE_M,
                        pop_power_mps: ABILITY_PARTY_DRONE_POP_POWER_MPS,
                    },
                )
            }
            GearKind::CartoonPaintRoller => (
                50,
                AbilityEffectKind::BouncePaintRoadStrip {
                    place_dist_m: ABILITY_PAINT_STRIP_PLACE_DIST_M,
                    strip_length_m: ABILITY_PAINT_STRIP_LENGTH_M,
                    strip_width_m: ABILITY_PAINT_STRIP_WIDTH_M,
                    max_live: ABILITY_PAINT_STRIP_MAX_LIVE,
                    lifetime_secs: ABILITY_PAINT_STRIP_LIFETIME_SECS,
                    bounce_y_mps: ABILITY_PAINT_STRIP_BOUNCE_Y_MPS,
                    ferret_boost_mps: ABILITY_PAINT_STRIP_FERRET_BOOST_MPS,
                },
            ),
            GearKind::TitanSlingshot => (
                55,
                AbilityEffectKind::TitanPouchSkyTwang {
                    place_dist_m: ABILITY_SLINGSHOT_PLACE_DIST_M,
                    load_delay_secs: ABILITY_SLINGSHOT_LOAD_DELAY_SECS,
                    gather_radius_m: ABILITY_SLINGSHOT_GATHER_RADIUS_M,
                    launch_range_m: ABILITY_SLINGSHOT_LAUNCH_RANGE_M,
                    launch_speed_mps: ABILITY_SLINGSHOT_LAUNCH_SPEED_MPS,
                    launch_up_mps: ABILITY_SLINGSHOT_LAUNCH_UP_MPS,
                },
            ),
            GearKind::ChaosSnowglobe => {
                self.snowglobe_secs = ABILITY_SNOWGLOBE_DURATION_SECS;
                self.snowglobe_center_m = safe_origin;
                (
                    65,
                    AbilityEffectKind::BlizzardSnowglobeShake {
                        duration_secs: ABILITY_SNOWGLOBE_DURATION_SECS,
                        radius_m: ABILITY_SNOWGLOBE_RADIUS_M,
                        updraft_mps: ABILITY_SNOWGLOBE_UPDRAFT_MPS,
                        crosswind_mps: ABILITY_SNOWGLOBE_CROSSWIND_MPS,
                        chime_pop_power_mps: ABILITY_SNOWGLOBE_CHIME_POP_MPS,
                    },
                )
            }
        };

        Some(AbilityActivation {
            kind,
            ability_name: spec.ability_name,
            origin_m: safe_origin,
            dir,
            cooldown_secs: spec.cooldown_secs,
            chaos_points,
            accent_rgb: spec.accent_rgb,
            effect,
        })
    }

    /// Advance all cooldowns and sustained ability timers by one fixed `dt_secs` physics step.
    pub fn step(
        &mut self,
        dt_secs: f32,
        ferret_pos_m: [f32; 3],
        ferret_fwd: [f32; 3],
        on_floor: bool,
    ) -> AbilityTickOutcome {
        let dt = if dt_secs.is_finite() {
            dt_secs.clamp(0.0, MAX_STEP_DT_SECS)
        } else {
            0.0
        };
        let safe_pos = sanitize_vec3(ferret_pos_m);
        let safe_fwd = normalize_or(ferret_fwd, [0.0, 0.0, 1.0]);

        for cd in &mut self.cooldowns_secs {
            *cd = (*cd - dt).max(0.0);
        }

        self.zero_g_bubble_secs = (self.zero_g_bubble_secs - dt).max(0.0);

        let magnet_was_active = self.magnet_vortex_secs > 0.0;
        self.magnet_vortex_secs = (self.magnet_vortex_secs - dt).max(0.0);
        let magnet_just_ended_fling = magnet_was_active && self.magnet_vortex_secs <= 0.0;

        self.leaf_blower_secs = (self.leaf_blower_secs - dt).max(0.0);
        self.hard_hat_ram_secs = (self.hard_hat_ram_secs - dt).max(0.0);
        self.turbo_carve_secs = (self.turbo_carve_secs - dt).max(0.0);
        self.hydro_dash_secs = (self.hydro_dash_secs - dt).max(0.0);
        self.laser_beam_secs = (self.laser_beam_secs - dt).max(0.0);
        if self.laser_beam_secs > 0.0 {
            self.laser_origin_m = [safe_pos[0], safe_pos[1] + 0.48, safe_pos[2]];
            self.laser_dir = safe_fwd;
        }
        self.plunger_tether_secs = (self.plunger_tether_secs - dt).max(0.0);

        let mut pogo_slam_landed = false;
        if self.pogo_slam_armed_secs > 0.0 {
            self.pogo_slam_armed_secs = (self.pogo_slam_armed_secs - dt).max(0.0);
            if !on_floor {
                self.pogo_was_airborne = true;
            } else if self.pogo_was_airborne {
                pogo_slam_landed = true;
                self.pogo_slam_armed_secs = 0.0;
                self.pogo_was_airborne = false;
            }
        } else {
            self.pogo_was_airborne = false;
        }

        let time_slow_was_active = self.time_slow_secs > 0.0;
        self.time_slow_secs = (self.time_slow_secs - dt).max(0.0);
        let time_slow_just_ended = time_slow_was_active && self.time_slow_secs <= 0.0;

        let time_stop_was_active = self.time_stop_secs > 0.0;
        self.time_stop_secs = (self.time_stop_secs - dt).max(0.0);
        let time_stop_just_ended = time_stop_was_active && self.time_stop_secs <= 0.0;

        let disco_was_active = self.disco_secs > 0.0;
        self.disco_secs = (self.disco_secs - dt).max(0.0);
        let disco_just_ended_drop = disco_was_active && self.disco_secs <= 0.0;

        self.bowling_roll_secs = (self.bowling_roll_secs - dt).max(0.0);

        let stomp_phase2_was_armed = self.gravity_stomp_phase2_secs > 0.0;
        self.gravity_stomp_phase2_secs = (self.gravity_stomp_phase2_secs - dt).max(0.0);
        let gravity_stomp_phase2_fired =
            stomp_phase2_was_armed && self.gravity_stomp_phase2_secs <= 0.0;

        let tornado_was_active = self.tornado_secs > 0.0;
        self.tornado_secs = (self.tornado_secs - dt).max(0.0);
        let tornado_just_ended_fling = tornado_was_active && self.tornado_secs <= 0.0;

        self.shrink_beam_secs = (self.shrink_beam_secs - dt).max(0.0);
        if self.shrink_beam_secs > 0.0 {
            self.shrink_origin_m = [safe_pos[0], safe_pos[1] + 0.48, safe_pos[2]];
            self.shrink_dir = safe_fwd;
        }

        self.ferretzilla_secs = (self.ferretzilla_secs - dt).max(0.0);

        let psi_crane_was_active = self.psi_crane_secs > 0.0;
        self.psi_crane_secs = (self.psi_crane_secs - dt).max(0.0);
        let psi_crane_just_slammed = psi_crane_was_active && self.psi_crane_secs <= 0.0;

        self.red_dot_secs = (self.red_dot_secs - dt).max(0.0);
        self.hamster_ball_secs = (self.hamster_ball_secs - dt).max(0.0);
        self.mach_blur_secs = (self.mach_blur_secs - dt).max(0.0);
        self.roomba_secs = (self.roomba_secs - dt).max(0.0);

        let katamari_was_active = self.katamari_secs > 0.0;
        self.katamari_secs = (self.katamari_secs - dt).max(0.0);
        let katamari_just_ended_fling = katamari_was_active && self.katamari_secs <= 0.0;

        self.checkout_scan_secs = (self.checkout_scan_secs - dt).max(0.0);

        self.cryo_beam_secs = (self.cryo_beam_secs - dt).max(0.0);
        if self.cryo_beam_secs > 0.0 {
            self.cryo_origin_m = [safe_pos[0], safe_pos[1] + 0.48, safe_pos[2]];
            self.cryo_dir = safe_fwd;
        }

        // Pack 3 sustained timers & exact one-shot expiration transitions
        self.nano_noodle_secs = (self.nano_noodle_secs - dt).max(0.0);
        self.shadow_clones_secs = (self.shadow_clones_secs - dt).max(0.0);
        self.conga_secs = (self.conga_secs - dt).max(0.0);
        self.ufo_secs = (self.ufo_secs - dt).max(0.0);

        let phase_was_active = self.phase_shift_secs > 0.0;
        self.phase_shift_secs = (self.phase_shift_secs - dt).max(0.0);
        let phase_shift_just_ended = phase_was_active && self.phase_shift_secs <= 0.0;

        self.pip_gatling_secs = (self.pip_gatling_secs - dt).max(0.0);

        let snooze_was_active = self.snooze_alarm_secs > 0.0;
        self.snooze_alarm_secs = (self.snooze_alarm_secs - dt).max(0.0);
        let snooze_alarm_just_rang = snooze_was_active && self.snooze_alarm_secs <= 0.0;

        let elastic_was_active = self.elastic_anchor_secs > 0.0;
        self.elastic_anchor_secs = (self.elastic_anchor_secs - dt).max(0.0);
        let elastic_anchor_just_snapped = elastic_was_active && self.elastic_anchor_secs <= 0.0;

        let void_was_active = self.pocket_void_secs > 0.0;
        self.pocket_void_secs = (self.pocket_void_secs - dt).max(0.0);
        let pocket_void_just_belched = void_was_active && self.pocket_void_secs <= 0.0;

        self.popcorn_secs = (self.popcorn_secs - dt).max(0.0);
        self.tube_man_secs = (self.tube_man_secs - dt).max(0.0);
        self.bubble_wrap_secs = (self.bubble_wrap_secs - dt).max(0.0);
        self.espresso_secs = (self.espresso_secs - dt).max(0.0);
        self.mag_cling_secs = (self.mag_cling_secs - dt).max(0.0);
        self.horizon_flip_secs = (self.horizon_flip_secs - dt).max(0.0);
        self.slick_lane_secs = (self.slick_lane_secs - dt).max(0.0);
        self.hard_light_secs = (self.hard_light_secs - dt).max(0.0);
        self.shark_skim_secs = (self.shark_skim_secs - dt).max(0.0);
        self.digging_secs = (self.digging_secs - dt).max(0.0);
        self.karaoke_secs = (self.karaoke_secs - dt).max(0.0);
        self.receipt_whip_secs = (self.receipt_whip_secs - dt).max(0.0);

        // Pack 4 sustained timers, ferret-motion hooks & one-shot expiration transitions
        self.stormcloud_secs = (self.stormcloud_secs - dt).max(0.0);

        let juggler_was_active = self.juggler_active_secs > 0.0;
        self.juggler_active_secs = (self.juggler_active_secs - dt).max(0.0);
        let juggler_just_spiked = juggler_was_active && self.juggler_active_secs <= 0.0;

        let mole_was_active = self.mole_burrow_secs > 0.0;
        self.mole_burrow_secs = (self.mole_burrow_secs - dt).max(0.0);
        let mole_burrow_just_erupted = mole_was_active && self.mole_burrow_secs <= 0.0;

        let orbital_was_locking = self.orbital_strike_delay_secs > 0.0;
        self.orbital_strike_delay_secs = (self.orbital_strike_delay_secs - dt).max(0.0);
        let orbital_strike_just_fired =
            orbital_was_locking && self.orbital_strike_delay_secs <= 0.0;

        self.puppeteer_secs = (self.puppeteer_secs - dt).max(0.0);
        self.heli_hover_secs = (self.heli_hover_secs - dt).max(0.0);

        let saturn_was_active = self.saturn_rings_secs > 0.0;
        self.saturn_rings_secs = (self.saturn_rings_secs - dt).max(0.0);
        let saturn_rings_just_slingshot = saturn_was_active && self.saturn_rings_secs <= 0.0;

        let auction_was_active = self.auction_secs > 0.0;
        self.auction_secs = (self.auction_secs - dt).max(0.0);
        let auction_just_sold = auction_was_active && self.auction_secs <= 0.0;

        let anaglyph_was_active = self.anaglyph_secs > 0.0;
        self.anaglyph_secs = (self.anaglyph_secs - dt).max(0.0);
        let anaglyph_just_snapped = anaglyph_was_active && self.anaglyph_secs <= 0.0;

        let parade_was_active = self.parade_active_secs > 0.0;
        self.parade_active_secs = (self.parade_active_secs - dt).max(0.0);
        let parade_just_dismissed = parade_was_active && self.parade_active_secs <= 0.0;

        let toaster_was_heating = self.toaster_heat_secs > 0.0;
        self.toaster_heat_secs = (self.toaster_heat_secs - dt).max(0.0);
        let toaster_just_popped = toaster_was_heating && self.toaster_heat_secs <= 0.0;

        self.stunt_kite_secs = (self.stunt_kite_secs - dt).max(0.0);

        let rail_was_armed = self.rail_implode_delay_secs > 0.0;
        self.rail_implode_delay_secs = (self.rail_implode_delay_secs - dt).max(0.0);
        let rail_implode_just_fired = rail_was_armed && self.rail_implode_delay_secs <= 0.0;

        self.ice_rink_carve_secs = (self.ice_rink_carve_secs - dt).max(0.0);
        self.octo_chain_secs = (self.octo_chain_secs - dt).max(0.0);

        let quicksand_was_active = self.quicksand_secs > 0.0;
        self.quicksand_secs = (self.quicksand_secs - dt).max(0.0);
        let quicksand_just_burped = quicksand_was_active && self.quicksand_secs <= 0.0;

        let velcro_was_active = self.velcro_tower_active_secs > 0.0;
        self.velcro_tower_active_secs = (self.velcro_tower_active_secs - dt).max(0.0);
        let velcro_tower_just_kicked = velcro_was_active && self.velcro_tower_active_secs <= 0.0;

        let meteor_was_hovering = self.meteor_hover_secs > 0.0;
        self.meteor_hover_secs = (self.meteor_hover_secs - dt).max(0.0);
        let meteor_dive_just_triggered = meteor_was_hovering && self.meteor_hover_secs <= 0.0;

        let tap_was_active = self.tap_dance_secs > 0.0;
        self.tap_dance_secs = (self.tap_dance_secs - dt).max(0.0);
        let tap_dance_just_finished = tap_was_active && self.tap_dance_secs <= 0.0;

        let coaster_was_active = self.coaster_loop_secs > 0.0;
        self.coaster_loop_secs = (self.coaster_loop_secs - dt).max(0.0);
        let coaster_loop_just_exited = coaster_was_active && self.coaster_loop_secs <= 0.0;

        self.stilts_secs = (self.stilts_secs - dt).max(0.0);

        let fishing_was_active = self.fishing_reel_secs > 0.0;
        self.fishing_reel_secs = (self.fishing_reel_secs - dt).max(0.0);
        let fishing_just_reeled = fishing_was_active && self.fishing_reel_secs <= 0.0;
        if fishing_just_reeled {
            self.fishing_hooked = false;
        }

        let yoyo_was_sleeping = self.yoyo_sleep_secs > 0.0;
        self.yoyo_sleep_secs = (self.yoyo_sleep_secs - dt).max(0.0);
        let yoyo_just_snapped = yoyo_was_sleeping && self.yoyo_sleep_secs <= 0.0;

        let maestro_was_active = self.maestro_secs > 0.0;
        self.maestro_secs = (self.maestro_secs - dt).max(0.0);
        let maestro_just_crescendo = maestro_was_active && self.maestro_secs <= 0.0;

        self.party_drone_secs = (self.party_drone_secs - dt).max(0.0);

        let snowglobe_was_active = self.snowglobe_secs > 0.0;
        self.snowglobe_secs = (self.snowglobe_secs - dt).max(0.0);
        let snowglobe_just_popped = snowglobe_was_active && self.snowglobe_secs <= 0.0;

        let mut active_speed_mult = 1.0_f32;
        if self.turbo_carve_secs > 0.0 {
            active_speed_mult = active_speed_mult.max(TURBO_CARVE_SPEED_MULT);
        }
        if self.hard_hat_ram_secs > 0.0 {
            active_speed_mult = active_speed_mult.max(HARD_HAT_RAM_SPEED_MULT);
        }
        if self.hydro_dash_secs > 0.0 {
            active_speed_mult = active_speed_mult.max(HYDRO_DASH_SPEED_MULT);
        }
        if self.bowling_roll_secs > 0.0 {
            active_speed_mult = active_speed_mult.max(BOWLING_STRIKE_SPEED_MULT);
        }
        if self.tornado_secs > 0.0 {
            active_speed_mult = active_speed_mult.max(TORNADO_TWISTER_SPEED_MULT);
        }
        if self.hamster_ball_secs > 0.0 {
            active_speed_mult = active_speed_mult.max(ABILITY_HAMSTER_SPEED_MULT);
        }
        if self.mach_blur_secs > 0.0 {
            active_speed_mult = active_speed_mult.max(ABILITY_MACH_SPEED_MULT);
        }
        if self.roomba_secs > 0.0 {
            active_speed_mult = active_speed_mult.max(ABILITY_ROOMBA_SPEED_MULT);
        }
        if self.ferretzilla_secs > 0.0 {
            active_speed_mult = active_speed_mult.max(ABILITY_FERRETZILLA_SPEED_MULT);
        }
        if self.nano_noodle_secs > 0.0 {
            active_speed_mult = active_speed_mult.max(ABILITY_NANO_NOODLE_SPEED_MULT);
        }
        if self.phase_shift_secs > 0.0 {
            active_speed_mult = active_speed_mult.max(ABILITY_PHASE_SHIFT_SPEED_MULT);
        }
        if self.espresso_secs > 0.0 {
            active_speed_mult = active_speed_mult.max(ABILITY_ESPRESSO_SPEED_MULT);
        }
        if self.mag_cling_secs > 0.0 {
            active_speed_mult = active_speed_mult.max(ABILITY_MAG_CLING_SPEED_MULT);
        }
        if self.slick_lane_secs > 0.0 {
            active_speed_mult = active_speed_mult.max(ABILITY_SLICK_LANE_SPEED_MULT);
        }
        if self.hard_light_secs > 0.0 {
            active_speed_mult = active_speed_mult.max(ABILITY_HARD_LIGHT_SPEED_MULT);
        }
        if self.shark_skim_secs > 0.0 {
            active_speed_mult = active_speed_mult.max(ABILITY_SHARK_SKIM_SPEED_MULT);
        }
        if self.digging_secs > 0.0 {
            active_speed_mult = active_speed_mult.max(ABILITY_DIGGING_SPEED_MULT);
        }
        if self.mole_burrow_secs > 0.0 {
            active_speed_mult = active_speed_mult.max(ABILITY_MOLE_SPEED_MULT);
        }
        if self.stunt_kite_secs > 0.0 {
            active_speed_mult = active_speed_mult.max(ABILITY_STUNT_KITE_SPEED_MULT);
        }
        if self.ice_rink_carve_secs > 0.0 {
            active_speed_mult = active_speed_mult.max(ABILITY_ICE_RINK_SPEED_MULT);
        }
        if self.octo_chain_secs > 0.0 {
            active_speed_mult = active_speed_mult.max(ABILITY_OCTO_SPEED_MULT);
        }
        if self.coaster_loop_secs > 0.0 {
            active_speed_mult = active_speed_mult.max(ABILITY_COASTER_SPEED_MULT);
        }
        if self.stilts_secs > 0.0 {
            active_speed_mult = active_speed_mult.max(ABILITY_STILTS_SPEED_MULT);
        }

        let world_time_scale = self.world_time_scale();
        let ferretzilla_scale = self.ferretzilla_scale();
        let nano_noodle_scale = self.nano_noodle_scale();
        let ferret_visual_scale = self.ferret_visual_scale();
        let stilts_height_m = self.stilts_height_m();

        AbilityTickOutcome {
            zero_g_active: self.zero_g_bubble_secs > 0.0,
            zero_g_center_m: self.zero_g_center_m,
            magnet_active: self.magnet_vortex_secs > 0.0,
            magnet_just_ended_fling,
            leaf_blower_active: self.leaf_blower_secs > 0.0,
            hard_hat_ram_active: self.hard_hat_ram_secs > 0.0,
            turbo_carve_active: self.turbo_carve_secs > 0.0,
            hydro_dash_active: self.hydro_dash_secs > 0.0,
            laser_beam_active: self.laser_beam_secs > 0.0,
            laser_origin_m: self.laser_origin_m,
            laser_dir: self.laser_dir,
            plunger_tether_active: self.plunger_tether_secs > 0.0,
            plunger_target_m: self.plunger_target_m,
            pogo_slam_landed,
            time_slow_active: self.time_slow_secs > 0.0,
            time_slow_just_ended,
            time_stop_active: self.time_stop_secs > 0.0,
            time_stop_just_ended,
            world_time_scale,
            disco_active: self.disco_secs > 0.0,
            disco_center_m: self.disco_center_m,
            disco_just_ended_drop,
            bowling_roll_active: self.bowling_roll_secs > 0.0,
            gravity_stomp_phase2_fired,
            gravity_stomp_center_m: self.gravity_stomp_center_m,
            tornado_active: self.tornado_secs > 0.0,
            tornado_just_ended_fling,
            shrink_beam_active: self.shrink_beam_secs > 0.0,
            shrink_origin_m: self.shrink_origin_m,
            shrink_dir: self.shrink_dir,
            ferretzilla_active: self.ferretzilla_secs > 0.0,
            ferretzilla_scale,
            psi_crane_active: self.psi_crane_secs > 0.0,
            psi_crane_just_slammed,
            red_dot_active: self.red_dot_secs > 0.0,
            red_dot_pos_m: self.red_dot_pos_m,
            hamster_ball_active: self.hamster_ball_secs > 0.0,
            mach_blur_active: self.mach_blur_secs > 0.0,
            roomba_active: self.roomba_secs > 0.0,
            mjolnir_out: self.mjolnir_out,
            katamari_active: self.katamari_secs > 0.0,
            katamari_just_ended_fling,
            checkout_scan_active: self.checkout_scan_secs > 0.0,
            cryo_beam_active: self.cryo_beam_secs > 0.0,
            cryo_origin_m: self.cryo_origin_m,
            cryo_dir: self.cryo_dir,
            nano_noodle_active: self.nano_noodle_secs > 0.0,
            nano_noodle_scale,
            ferret_visual_scale,
            shadow_clones_active: self.shadow_clones_secs > 0.0,
            conga_active: self.conga_secs > 0.0,
            ufo_active: self.ufo_secs > 0.0,
            ufo_center_m: self.ufo_center_m,
            phase_shift_active: self.phase_shift_secs > 0.0,
            phase_shift_just_ended,
            pip_gatling_active: self.pip_gatling_secs > 0.0,
            snooze_alarm_active: self.snooze_alarm_secs > 0.0,
            snooze_alarm_center_m: self.snooze_alarm_center_m,
            snooze_alarm_just_rang,
            elastic_anchor_active: self.elastic_anchor_secs > 0.0,
            elastic_anchor_pos_m: self.elastic_anchor_pos_m,
            elastic_anchor_just_snapped,
            pocket_void_active: self.pocket_void_secs > 0.0,
            pocket_void_just_belched,
            popcorn_active: self.popcorn_secs > 0.0,
            tube_man_active: self.tube_man_secs > 0.0,
            bubble_wrap_active: self.bubble_wrap_secs > 0.0,
            espresso_active: self.espresso_secs > 0.0,
            mag_cling_active: self.mag_cling_secs > 0.0,
            horizon_flip_active: self.horizon_flip_secs > 0.0,
            horizon_flip_center_m: self.horizon_flip_center_m,
            horizon_flip_dir: self.horizon_flip_dir,
            slick_lane_active: self.slick_lane_secs > 0.0,
            hard_light_active: self.hard_light_secs > 0.0,
            shark_skim_active: self.shark_skim_secs > 0.0,
            digging_active: self.digging_secs > 0.0,
            karaoke_active: self.karaoke_secs > 0.0,
            receipt_whip_active: self.receipt_whip_secs > 0.0,
            stormcloud_active: self.stormcloud_secs > 0.0,
            juggler_active: self.juggler_active_secs > 0.0,
            juggler_just_spiked,
            mole_burrow_active: self.mole_burrow_secs > 0.0,
            mole_burrow_just_erupted,
            orbital_strike_locking: self.orbital_strike_delay_secs > 0.0,
            orbital_strike_just_fired,
            orbital_strike_target_m: self.orbital_strike_target_m,
            puppeteer_active: self.puppeteer_secs > 0.0,
            heli_hover_active: self.heli_hover_secs > 0.0,
            saturn_rings_active: self.saturn_rings_secs > 0.0,
            saturn_rings_just_slingshot,
            auction_active: self.auction_secs > 0.0,
            auction_just_sold,
            auction_center_m: self.auction_center_m,
            anaglyph_active: self.anaglyph_secs > 0.0,
            anaglyph_just_snapped,
            anaglyph_center_m: self.anaglyph_center_m,
            parade_active: self.parade_active_secs > 0.0,
            parade_just_dismissed,
            toaster_heating: self.toaster_heat_secs > 0.0,
            toaster_just_popped,
            stunt_kite_active: self.stunt_kite_secs > 0.0,
            zipline_post_a_active: self.zipline_post_a_active,
            zipline_post_a_pos_m: self.zipline_post_a_pos_m,
            rail_implode_just_fired,
            rail_origin_m: self.rail_origin_m,
            rail_dir: self.rail_dir,
            ice_rink_carve_active: self.ice_rink_carve_secs > 0.0,
            octo_chain_active: self.octo_chain_secs > 0.0,
            quicksand_active: self.quicksand_secs > 0.0,
            quicksand_just_burped,
            quicksand_center_m: self.quicksand_center_m,
            velcro_tower_active: self.velcro_tower_active_secs > 0.0,
            velcro_tower_just_kicked,
            meteor_hover_active: self.meteor_hover_secs > 0.0,
            meteor_dive_just_triggered,
            tap_dance_active: self.tap_dance_secs > 0.0,
            tap_dance_just_finished,
            coaster_loop_active: self.coaster_loop_secs > 0.0,
            coaster_loop_just_exited,
            stilts_active: self.stilts_secs > 0.0,
            stilts_height_m,
            fishing_active: self.fishing_reel_secs > 0.0,
            fishing_hooked: self.fishing_hooked,
            fishing_just_reeled,
            yoyo_sleep_active: self.yoyo_sleep_secs > 0.0,
            yoyo_just_snapped,
            maestro_active: self.maestro_secs > 0.0,
            maestro_just_crescendo,
            party_drone_active: self.party_drone_secs > 0.0,
            snowglobe_active: self.snowglobe_secs > 0.0,
            snowglobe_just_popped,
            snowglobe_center_m: self.snowglobe_center_m,
            active_speed_mult,
        }
    }
}

// ---------------------------------------------------------------------------
// Pure-Rust 60 Hz Jolt ability physics math helpers (NaN-safe & clamped)
// ---------------------------------------------------------------------------

/// Compute the safe horizontal blink destination for `WizardHat` (`Arcane Blink`),
/// clamping distance to `ABILITY_MAX_BLINK_DIST_M` and stopping cleanly before any wall hit.
pub fn compute_blink_destination(
    origin_m: [f32; 3],
    forward_dir: [f32; 3],
    requested_dist_m: f32,
    obstacle_hit_dist_m: Option<f32>,
) -> [f32; 3] {
    let origin = sanitize_vec3(origin_m);
    let horiz_dir = normalize_or([forward_dir[0], 0.0, forward_dir[2]], [0.0, 0.0, 1.0]);
    let mut dist = if requested_dist_m.is_finite() {
        requested_dist_m.clamp(0.0, ABILITY_MAX_BLINK_DIST_M)
    } else {
        0.0
    };
    if let Some(hit_d) = obstacle_hit_dist_m
        && hit_d.is_finite()
    {
        dist = dist.min((hit_d - ABILITY_MIN_BLINK_CLEARANCE_M).max(0.0));
    }
    [
        origin[0] + horiz_dir[0] * dist,
        origin[1] + 0.15,
        origin[2] + horiz_dir[2] * dist,
    ]
}

/// Compute clamped blast impulse along a cylindrical beam (`LaserVisor`) for `target_pos_m`.
///
/// Returns `None` if the target lies behind the origin, beyond `range_m`, or outside `radius_m`.
pub fn compute_beam_impulse(
    origin_m: [f32; 3],
    beam_dir: [f32; 3],
    target_pos_m: [f32; 3],
    range_m: f32,
    radius_m: f32,
    power_mps: f32,
) -> Option<[f32; 3]> {
    if !is_finite_vec3(origin_m)
        || !is_finite_vec3(beam_dir)
        || !is_finite_vec3(target_pos_m)
        || !range_m.is_finite()
        || !radius_m.is_finite()
        || !power_mps.is_finite()
        || range_m <= 0.0
        || radius_m <= 0.0
        || power_mps <= 0.0
    {
        return None;
    }
    let dir = normalize_or(beam_dir, [0.0, 0.0, 1.0]);
    let rel = sub(target_pos_m, origin_m);
    let along = dot(rel, dir);
    if along < 0.0 || along > range_m {
        return None;
    }
    let closest = scale(dir, along);
    let perp = sub(rel, closest);
    let perp_sq = len_sq(perp);
    if perp_sq > radius_m * radius_m {
        return None;
    }
    let radial_falloff = (1.0 - perp_sq.sqrt() / radius_m).clamp(0.35, 1.0);
    let range_falloff = (1.0 - 0.35 * (along / range_m)).clamp(0.50, 1.0);
    let push_dir = normalize_or([dir[0], (dir[1] + 0.38).max(0.25), dir[2]], [0.0, 1.0, 0.0]);
    let raw = scale(push_dir, power_mps * radial_falloff * range_falloff);
    Some(clamp_vec3_len(raw, ABILITY_MAX_PROP_IMPULSE_MPS))
}

/// Compute clamped blast impulse inside a forward cone (`LeafBlower`, `TubaHorn`, `CaptainHat`).
pub fn compute_cone_impulse(
    origin_m: [f32; 3],
    cone_dir: [f32; 3],
    target_pos_m: [f32; 3],
    range_m: f32,
    half_angle_cos: f32,
    power_mps: f32,
    up_lift_mps: f32,
) -> Option<[f32; 3]> {
    if !is_finite_vec3(origin_m)
        || !is_finite_vec3(cone_dir)
        || !is_finite_vec3(target_pos_m)
        || !range_m.is_finite()
        || !half_angle_cos.is_finite()
        || !power_mps.is_finite()
        || !up_lift_mps.is_finite()
        || range_m <= 0.0
        || power_mps <= 0.0
    {
        return None;
    }
    let dir = normalize_or(cone_dir, [0.0, 0.0, 1.0]);
    let rel = sub(target_pos_m, origin_m);
    let dist_sq = len_sq(rel);
    if dist_sq > range_m * range_m {
        return None;
    }
    let dist = dist_sq.sqrt();
    let to_target = if dist > 0.05 {
        scale(rel, dist.recip())
    } else {
        dir
    };
    let cos_ang = dot(to_target, dir);
    if dist > 0.65 && cos_ang < half_angle_cos.clamp(-1.0, 1.0) {
        return None;
    }
    let falloff = (1.0 - dist / range_m).clamp(0.30, 1.0);
    let blast_dir = normalize_or(
        [
            dir[0] * 0.65 + to_target[0] * 0.35,
            dir[1] * 0.5 + to_target[1] * 0.5,
            dir[2] * 0.65 + to_target[2] * 0.35,
        ],
        dir,
    );
    let raw = [
        blast_dir[0] * power_mps * falloff,
        blast_dir[1] * power_mps * falloff + up_lift_mps.max(0.0) * falloff,
        blast_dir[2] * power_mps * falloff,
    ];
    Some(clamp_vec3_len(raw, ABILITY_MAX_PROP_IMPULSE_MPS))
}

/// Compute smooth inward-plus-tangential orbital velocity for `MagnetPack` or `Hypno-Dook`.
///
/// Bodies pull gently toward an orbital ring at `ORBIT_MIN_RADIUS_M` so they swirl around the
/// ferret cleanly without clipping into the player capsule.
pub fn compute_orbit_vortex_vel(
    center_m: [f32; 3],
    target_pos_m: [f32; 3],
    radius_m: f32,
    pull_speed_mps: f32,
    orbit_speed_mps: f32,
    lift_mps: f32,
) -> Option<[f32; 3]> {
    if !is_finite_vec3(center_m)
        || !is_finite_vec3(target_pos_m)
        || !radius_m.is_finite()
        || !pull_speed_mps.is_finite()
        || !orbit_speed_mps.is_finite()
        || !lift_mps.is_finite()
        || radius_m <= 0.0
    {
        return None;
    }
    let diff = sub(target_pos_m, center_m);
    let dist_sq = len_sq(diff);
    if dist_sq > radius_m * radius_m {
        return None;
    }
    let horiz = [diff[0], 0.0, diff[2]];
    let horiz_dist = len_sq(horiz).sqrt();
    let radial_out = if horiz_dist > 0.05 {
        [horiz[0] / horiz_dist, 0.0, horiz[2] / horiz_dist]
    } else {
        [1.0, 0.0, 0.0]
    };
    // Counter-clockwise tangent in Godot Y-up (`up × radial_out`).
    let tangent = [radial_out[2], 0.0, -radial_out[0]];
    let radial_error = (horiz_dist - ORBIT_MIN_RADIUS_M).clamp(-1.5, radius_m);
    let pull_factor = (radial_error / radius_m.max(1.0)).clamp(-0.6, 1.0);
    let target_y = center_m[1] + 1.35;
    let vy = ((target_y - target_pos_m[1]) * 3.5 + lift_mps).clamp(-6.0, 8.0);
    let raw = [
        -radial_out[0] * pull_speed_mps * pull_factor + tangent[0] * orbit_speed_mps,
        vy,
        -radial_out[2] * pull_speed_mps * pull_factor + tangent[2] * orbit_speed_mps,
    ];
    Some(clamp_vec3_len(raw, ABILITY_MAX_PROP_IMPULSE_MPS))
}

/// Compute buoyant upward float velocity for one body inside `SpaceHelmet`'s `Zero-G Bubble`.
pub fn compute_zero_g_vel(
    current_vel_mps: [f32; 3],
    center_m: [f32; 3],
    target_pos_m: [f32; 3],
    radius_m: f32,
    lift_mps2: f32,
    dt_secs: f32,
) -> Option<[f32; 3]> {
    if !is_finite_vec3(current_vel_mps)
        || !is_finite_vec3(center_m)
        || !is_finite_vec3(target_pos_m)
        || !radius_m.is_finite()
        || !lift_mps2.is_finite()
        || !dt_secs.is_finite()
        || radius_m <= 0.0
    {
        return None;
    }
    let diff = sub(target_pos_m, center_m);
    let dist_sq = len_sq(diff);
    if dist_sq > radius_m * radius_m {
        return None;
    }
    let safe_dt = dt_secs.clamp(0.0, MAX_STEP_DT_SECS);
    let falloff = (1.0 - dist_sq.sqrt() / radius_m).clamp(0.35, 1.0);
    let damp = (1.0 - 1.4 * safe_dt).clamp(0.75, 1.0);
    let next = [
        current_vel_mps[0] * damp,
        (current_vel_mps[1] * damp + lift_mps2 * falloff * safe_dt)
            .clamp(-4.0, ZERO_G_MAX_FLOAT_SPEED_MPS),
        current_vel_mps[2] * damp,
    ];
    Some(clamp_vec3_len(next, ABILITY_MAX_PROP_IMPULSE_MPS))
}

/// Apply aerodynamic glider sink clamping and gentle forward lift when holding `[Space]` mid-air
/// with `GliderWings` equipped.
pub fn step_glider_velocity(
    current_vel_mps: [f32; 3],
    forward_xz: [f32; 2],
    dt_secs: f32,
) -> [f32; 3] {
    let vel = sanitize_vec3(current_vel_mps);
    let safe_dt = if dt_secs.is_finite() {
        dt_secs.clamp(0.0, MAX_STEP_DT_SECS)
    } else {
        0.0
    };
    let f_len_sq = forward_xz[0] * forward_xz[0] + forward_xz[1] * forward_xz[1];
    let fwd = if f_len_sq > 1e-6 && f_len_sq.is_finite() {
        let inv = f_len_sq.sqrt().recip();
        [forward_xz[0] * inv, forward_xz[1] * inv]
    } else {
        [0.0, 1.0]
    };
    let alpha = 1.0 - (-ABILITY_GLIDER_BLEND_HZ * safe_dt).exp();
    let cur_hspeed = vel[0].hypot(vel[2]);
    let target_speed = cur_hspeed.max(ABILITY_GLIDER_FWD_SPEED_MPS);
    let vx = vel[0] + (fwd[0] * target_speed - vel[0]) * alpha;
    let vz = vel[2] + (fwd[1] * target_speed - vel[2]) * alpha;
    let vy = vel[1].max(-ABILITY_GLIDER_MAX_FALL_SPEED_MPS);
    clamp_vec3_len([vx, vy, vz], ABILITY_MAX_FERRET_SPEED_MPS)
}

/// Compute velocity for `GrapplePlunger`: either yank the target toward `origin_m` (`zip_ferret = false`)
/// or zip the ferret toward `target_pos_m` (`zip_ferret = true`).
pub fn compute_plunger_tether_vel(
    origin_m: [f32; 3],
    target_pos_m: [f32; 3],
    pull_speed_mps: f32,
    zip_ferret: bool,
) -> [f32; 3] {
    if !is_finite_vec3(origin_m)
        || !is_finite_vec3(target_pos_m)
        || !pull_speed_mps.is_finite()
        || pull_speed_mps <= 0.0
    {
        return [0.0; 3];
    }
    let diff = if zip_ferret {
        sub(target_pos_m, origin_m)
    } else {
        sub(origin_m, target_pos_m)
    };
    let dir = normalize_or(diff, [0.0, 0.0, 1.0]);
    let raw = [
        dir[0] * pull_speed_mps,
        dir[1] * pull_speed_mps + 4.2,
        dir[2] * pull_speed_mps,
    ];
    let cap = if zip_ferret {
        ABILITY_MAX_FERRET_SPEED_MPS
    } else {
        ABILITY_MAX_PROP_IMPULSE_MPS
    };
    clamp_vec3_len(raw, cap)
}

/// Compute safe clamped forward dash velocity for `WreckingRam`, `TurboCarve`, and `HydroDash`.
pub fn compute_ferret_dash_vel(
    current_vel_mps: [f32; 3],
    forward_dir: [f32; 3],
    dash_speed_mps: f32,
    up_boost_mps: f32,
) -> [f32; 3] {
    let vel = sanitize_vec3(current_vel_mps);
    let dir = normalize_or([forward_dir[0], 0.0, forward_dir[2]], [0.0, 0.0, 1.0]);
    let speed = if dash_speed_mps.is_finite() {
        dash_speed_mps.clamp(0.0, ABILITY_MAX_FERRET_SPEED_MPS)
    } else {
        0.0
    };
    let up = if up_boost_mps.is_finite() {
        up_boost_mps.clamp(0.0, 18.0)
    } else {
        0.0
    };
    let raw = [dir[0] * speed, vel[1].max(up), dir[2] * speed];
    clamp_vec3_len(raw, ABILITY_MAX_FERRET_SPEED_MPS)
}

/// Return effective ragdoll restitution when any bouncy-ragdoll wearable (e.g.
/// `RubberDuckFloatie`, `SpringBoots`, `BowlingHelmet`, `MimeBeret`, `HoloHamsterPack`,
/// or `ClownShoes`) is equipped.
pub fn compute_bouncy_ragdoll_bounce(base_bounce: f32, has_bouncy_ragdoll: bool) -> f32 {
    let safe_base = if base_bounce.is_finite() {
        base_bounce.clamp(0.0, 1.0)
    } else {
        0.34
    };
    if has_bouncy_ragdoll {
        safe_base.max(BOUNCY_RAGDOLL_RESTITUTION)
    } else {
        safe_base
    }
}

/// Compute rising conical cyclone funnel velocity for `TornadoTail` (`Ferret Twister`).
///
/// Bodies inside `radius_m` spiral tangentially while climbing upward along an expanding funnel
/// cone so they whip visibly around the ferret before the finale fling.
pub fn compute_tornado_funnel_vel(
    center_m: [f32; 3],
    target_pos_m: [f32; 3],
    radius_m: f32,
    pull_speed_mps: f32,
    swirl_speed_mps: f32,
    lift_mps: f32,
) -> Option<[f32; 3]> {
    if !is_finite_vec3(center_m)
        || !is_finite_vec3(target_pos_m)
        || !radius_m.is_finite()
        || !pull_speed_mps.is_finite()
        || !swirl_speed_mps.is_finite()
        || !lift_mps.is_finite()
        || radius_m <= 0.0
    {
        return None;
    }
    let diff = sub(target_pos_m, center_m);
    let horiz = [diff[0], 0.0, diff[2]];
    let horiz_dist_sq = len_sq(horiz);
    if horiz_dist_sq > radius_m * radius_m || diff[1] < -3.0 || diff[1] > 14.0 {
        return None;
    }
    let horiz_dist = horiz_dist_sq.sqrt();
    let radial_out = if horiz_dist > 0.05 {
        [horiz[0] / horiz_dist, 0.0, horiz[2] / horiz_dist]
    } else {
        [1.0, 0.0, 0.0]
    };
    let tangent = [radial_out[2], 0.0, -radial_out[0]];
    let height_above = diff[1].clamp(0.0, 8.0);
    // Funnel widens smoothly with altitude (`1.35 m` at base up to `3.75 m` aloft).
    let funnel_target_r = ORBIT_MIN_RADIUS_M + height_above * 0.30;
    let radial_err = (horiz_dist - funnel_target_r).clamp(-1.8, radius_m);
    let pull_factor = (radial_err / radius_m.max(1.0)).clamp(-0.65, 1.0);
    let height_falloff = (1.0 - height_above / 10.0).clamp(0.25, 1.0);
    let vy = (lift_mps * height_falloff).clamp(-2.0, 11.5);
    let raw = [
        -radial_out[0] * pull_speed_mps * pull_factor + tangent[0] * swirl_speed_mps,
        vy,
        -radial_out[2] * pull_speed_mps * pull_factor + tangent[2] * swirl_speed_mps,
    ];
    Some(clamp_vec3_len(raw, ABILITY_MAX_PROP_IMPULSE_MPS))
}

/// Compute an erratic spiraling bottle-rocket flight velocity for `FireworksPack` rocket `rocket_idx`.
pub fn compute_firework_spiral_vel(
    base_dir: [f32; 3],
    speed_mps: f32,
    flight_secs: f32,
    rocket_idx: usize,
) -> [f32; 3] {
    let fwd = normalize_or([base_dir[0], 0.0, base_dir[2]], [0.0, 0.0, 1.0]);
    let right = [-fwd[2], 0.0, fwd[0]];
    let safe_speed = if speed_mps.is_finite() {
        speed_mps.clamp(2.0, ABILITY_MAX_PROP_IMPULSE_MPS)
    } else {
        ABILITY_FIREWORKS_SPEED_MPS
    };
    let t = if flight_secs.is_finite() {
        flight_secs.clamp(0.0, 10.0)
    } else {
        0.0
    };
    let fan_offset = ((rocket_idx % ABILITY_FIREWORKS_COUNT) as f32 - 2.0) * 0.16;
    let phase = t * 14.0 + (rocket_idx as f32) * (TAU / ABILITY_FIREWORKS_COUNT as f32);
    let wobble_r = phase.sin() * 4.8 + fan_offset * safe_speed;
    let wobble_y = 2.6 + phase.cos() * 3.4 + (t * 2.2).min(3.0);
    let raw = [
        fwd[0] * safe_speed + right[0] * wobble_r,
        wobble_y,
        fwd[2] * safe_speed + right[2] * wobble_r,
    ];
    clamp_vec3_len(raw, ABILITY_MAX_PROP_IMPULSE_MPS)
}

/// Compute 4 fanned world-space drop positions behind/beside `origin_m` for `BananaPeelBelt`.
pub fn compute_banana_peel_drop_offsets(
    origin_m: [f32; 3],
    forward_dir: [f32; 3],
) -> [[f32; 3]; ABILITY_BANANA_DROP_COUNT] {
    let origin = sanitize_vec3(origin_m);
    let fwd = normalize_or([forward_dir[0], 0.0, forward_dir[2]], [0.0, 0.0, 1.0]);
    let right = [-fwd[2], 0.0, fwd[0]];
    // (lateral_m, backward_m) pattern fanned cleanly behind the ferret's cheeky hop.
    const FAN_OFFSETS_M: [(f32, f32); ABILITY_BANANA_DROP_COUNT] =
        [(-1.15, -0.55), (-0.38, -1.10), (0.38, -1.10), (1.15, -0.55)];
    std::array::from_fn(|i| {
        let (lat, back) = FAN_OFFSETS_M[i];
        [
            origin[0] + right[0] * lat + fwd[0] * back,
            origin[1] + 0.06,
            origin[2] + right[2] * lat + fwd[2] * back,
        ]
    })
}

/// Compute rhythmic upward boogie hop velocity for a prop inside `DiscoAfro`'s `Funky Fever` floor.
pub fn compute_disco_hop_vel(
    center_m: [f32; 3],
    target_pos_m: [f32; 3],
    radius_m: f32,
    beat_phase: f32,
) -> Option<[f32; 3]> {
    if !is_finite_vec3(center_m)
        || !is_finite_vec3(target_pos_m)
        || !radius_m.is_finite()
        || !beat_phase.is_finite()
        || radius_m <= 0.0
    {
        return None;
    }
    let diff = sub(target_pos_m, center_m);
    let dist_sq = len_sq(diff);
    if dist_sq > radius_m * radius_m {
        return None;
    }
    let falloff = (1.0 - dist_sq.sqrt() / radius_m).clamp(0.40, 1.0);
    let sway = (beat_phase * TAU).sin() * 2.4 * falloff;
    let raw = [
        sway,
        5.8 * falloff,
        (beat_phase * TAU).cos() * 2.4 * falloff,
    ];
    Some(clamp_vec3_len(raw, ABILITY_MAX_PROP_IMPULSE_MPS))
}

#[inline]
pub(super) fn is_finite_vec3(v: [f32; 3]) -> bool {
    v[0].is_finite() && v[1].is_finite() && v[2].is_finite()
}

#[inline]
pub(super) fn sanitize_vec3(v: [f32; 3]) -> [f32; 3] {
    if is_finite_vec3(v) { v } else { [0.0; 3] }
}

#[inline]
pub(super) fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
pub(super) fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
pub(super) fn len_sq(v: [f32; 3]) -> f32 {
    dot(v, v)
}

#[inline]
pub(super) fn scale(v: [f32; 3], s: f32) -> [f32; 3] {
    [v[0] * s, v[1] * s, v[2] * s]
}

#[inline]
pub(super) fn normalize_or(v: [f32; 3], fallback: [f32; 3]) -> [f32; 3] {
    let lsq = len_sq(v);
    if lsq > 1e-6 && lsq.is_finite() {
        scale(v, lsq.sqrt().recip())
    } else {
        fallback
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics::tuning::FIXED_PHYSICS_DT_SECS;

    #[test]
    fn every_wearable_triggers_sets_cooldown_and_recovers_cleanly() {
        for kind in GearKind::ALL {
            let mut rt = AbilityRuntimeState::new();
            assert!(rt.is_ready(kind));
            assert!((rt.cooldown_fraction(kind) - 0.0).abs() < 1e-6);

            let act = rt
                .try_trigger(kind, [1.0, 2.0, 3.0], [0.0, 0.0, 1.0])
                .expect("fresh ability must trigger");
            assert_eq!(act.kind, kind);
            assert_eq!(act.ability_name, kind.spec().ability_name);
            assert!(act.chaos_points > 0);
            assert!(!rt.is_ready(kind));
            assert!((rt.cooldown_fraction(kind) - 1.0).abs() < 1e-4);

            if matches!(
                kind,
                GearKind::ChronoGoggles
                    | GearKind::ChronoStopwatch
                    | GearKind::PsiCraneVisor
                    | GearKind::MjolnirHammer
                    | GearKind::ElasticNoodleRig
                    | GearKind::PocketVoidPack
                    | GearKind::JugglerJesterCap
                    | GearKind::ZiplineSpoolPack
                    | GearKind::VelcroStackSocks
                    | GearKind::AnglerFishingRod
            ) {
                // Pressing again while active toggles Bullet Time / resumes Time Freeze /
                // slams Psi-Crane early / recalls pinned Mjolnir / snaps Elastic Noodle /
                // supernova-belches Pocket Void!
                let early = rt
                    .try_trigger(kind, [1.0, 2.0, 3.0], [0.0, 0.0, 1.0])
                    .expect("re-triggerable ability must allow early secondary press");
                assert_eq!(early.chaos_points, 0);
                // A third immediate press is blocked by remaining cooldown.
                assert!(
                    rt.try_trigger(kind, [1.0, 2.0, 3.0], [0.0, 0.0, 1.0])
                        .is_none()
                );
            } else {
                assert!(
                    rt.try_trigger(kind, [1.0, 2.0, 3.0], [0.0, 0.0, 1.0])
                        .is_none()
                );
            }

            // Step until cooldown fully clears.
            let ticks = (kind.spec().cooldown_secs / FIXED_PHYSICS_DT_SECS).ceil() as usize + 5;
            for _ in 0..ticks {
                rt.step(
                    FIXED_PHYSICS_DT_SECS,
                    [1.0, 2.0, 3.0],
                    [0.0, 0.0, 1.0],
                    true,
                );
            }
            assert!(rt.is_ready(kind), "{kind:?} cooldown failed to clear");
        }
    }

    #[test]
    fn time_slow_time_stop_and_new_sustained_abilities_behave_accurately() {
        let dt = FIXED_PHYSICS_DT_SECS;

        // 1. ChronoGoggles Bullet Time sets 0.22x world time scale, toggles off early, or expires naturally.
        let mut rt = AbilityRuntimeState::new();
        assert!((rt.world_time_scale() - 1.0).abs() < 1e-6);
        let act = rt
            .try_trigger(GearKind::ChronoGoggles, [0.0; 3], [0.0, 0.0, 1.0])
            .expect("bullet time trigger");
        assert!(matches!(act.effect, AbilityEffectKind::BulletTime { .. }));
        assert!(rt.is_time_slowed());
        assert!((rt.world_time_scale() - ABILITY_TIME_SLOW_SCALE).abs() < 1e-6);
        let early = rt
            .try_trigger(GearKind::ChronoGoggles, [0.0; 3], [0.0, 0.0, 1.0])
            .expect("early bullet time toggle off");
        assert_eq!(early.effect, AbilityEffectKind::TimeSlowEndEarly);
        assert!((rt.world_time_scale() - 1.0).abs() < 1e-6);
        // No double-firing on subsequent tick.
        let out = rt.step(dt, [0.0; 3], [0.0, 0.0, 1.0], true);
        assert!(!out.time_slow_active);
        assert!(!out.time_slow_just_ended);

        // 2. ChronoStopwatch Time Freeze sets 0.0x world time scale, clears active slow-mo,
        // and fires time_stop_just_ended exactly once on natural expiry.
        let mut rt = AbilityRuntimeState::new();
        rt.try_trigger(GearKind::ChronoGoggles, [0.0; 3], [0.0, 0.0, 1.0]);
        rt.try_trigger(GearKind::ChronoStopwatch, [0.0; 3], [0.0, 0.0, 1.0])
            .expect("time freeze trigger");
        assert!(rt.is_time_stopped());
        assert!(!rt.is_time_slowed());
        assert_eq!(rt.time_slow_secs, 0.0);
        assert!((rt.world_time_scale() - 0.0).abs() < 1e-6);
        let mut ended_count = 0_usize;
        let mut slow_ended_count = 0_usize;
        for _ in 0..350 {
            let out = rt.step(dt, [0.0; 3], [0.0, 0.0, 1.0], true);
            if out.time_stop_just_ended {
                ended_count += 1;
            }
            if out.time_slow_just_ended {
                slow_ended_count += 1;
            }
        }
        assert_eq!(ended_count, 1);
        assert_eq!(slow_ended_count, 0);
        assert!((rt.world_time_scale() - 1.0).abs() < 1e-6);

        // 2b. Mutual exclusion in both directions when ChronoGoggles + ChronoStopwatch are both worn:
        // - Bullet Time -> Time Freeze -> Early Resume restores 1.0x immediately (never reverts to 0.22x).
        let mut rt = AbilityRuntimeState::new();
        rt.try_trigger(GearKind::ChronoGoggles, [0.0; 3], [0.0, 0.0, 1.0])
            .expect("slow trigger");
        rt.try_trigger(GearKind::ChronoStopwatch, [0.0; 3], [0.0, 0.0, 1.0])
            .expect("freeze overrides slow");
        assert_eq!(rt.time_slow_secs, 0.0);
        assert!(rt.is_time_stopped());
        let resume = rt
            .try_trigger(GearKind::ChronoStopwatch, [0.0; 3], [0.0, 0.0, 1.0])
            .expect("early freeze release");
        assert_eq!(resume.effect, AbilityEffectKind::TimeResumeEarly);
        assert!((rt.world_time_scale() - 1.0).abs() < 1e-6);
        let after_resume = rt.step(dt, [0.0; 3], [0.0, 0.0, 1.0], true);
        assert!(!after_resume.time_stop_active);
        assert!(!after_resume.time_stop_just_ended);
        assert!(!after_resume.time_slow_active);
        assert!(!after_resume.time_slow_just_ended);

        // - Time Freeze -> Bullet Time clears time_stop_secs cleanly so step() never double-fires time_stop_just_ended.
        let mut rt = AbilityRuntimeState::new();
        rt.try_trigger(GearKind::ChronoStopwatch, [0.0; 3], [0.0, 0.0, 1.0])
            .expect("freeze trigger");
        rt.try_trigger(GearKind::ChronoGoggles, [0.0; 3], [0.0, 0.0, 1.0])
            .expect("slow overrides freeze");
        assert_eq!(rt.time_stop_secs, 0.0);
        assert!(rt.is_time_slowed());
        assert!((rt.world_time_scale() - ABILITY_TIME_SLOW_SCALE).abs() < 1e-6);
        let tick = rt.step(dt, [0.0; 3], [0.0, 0.0, 1.0], true);
        assert!(!tick.time_stop_active);
        assert!(!tick.time_stop_just_ended);
        assert!(tick.time_slow_active);
        assert!((tick.world_time_scale - ABILITY_TIME_SLOW_SCALE).abs() < 1e-6);
        let slow_off = rt
            .try_trigger(GearKind::ChronoGoggles, [0.0; 3], [0.0, 0.0, 1.0])
            .expect("early slow off");
        assert_eq!(slow_off.effect, AbilityEffectKind::TimeSlowEndEarly);
        assert!((rt.world_time_scale() - 1.0).abs() < 1e-6);

        // 3. GravityBoots fires phase 2 slam once after 0.35 s delay.
        let mut rt = AbilityRuntimeState::new();
        rt.try_trigger(GearKind::GravityBoots, [4.0, 1.0, 2.0], [0.0, 0.0, 1.0])
            .expect("stomp trigger");
        let mut phase2_fires = 0_usize;
        for _ in 0..30 {
            let out = rt.step(dt, [4.0, 1.0, 2.0], [0.0, 0.0, 1.0], true);
            if out.gravity_stomp_phase2_fired {
                phase2_fires += 1;
                assert_eq!(out.gravity_stomp_center_m, [4.0, 1.0, 2.0]);
            }
        }
        assert_eq!(phase2_fires, 1);

        // 4. DiscoAfro & TornadoTail emit finale drop/fling events exactly once; Bowling boosts speed.
        let mut rt = AbilityRuntimeState::new();
        rt.try_trigger(GearKind::DiscoAfro, [1.0, 0.0, 1.0], [0.0, 0.0, 1.0]);
        rt.try_trigger(GearKind::TornadoTail, [1.0, 0.0, 1.0], [0.0, 0.0, 1.0]);
        rt.try_trigger(GearKind::BowlingHelmet, [1.0, 0.0, 1.0], [0.0, 0.0, 1.0]);
        let first = rt.step(dt, [1.0, 0.0, 1.0], [0.0, 0.0, 1.0], true);
        assert!(first.disco_active);
        assert!(first.tornado_active);
        assert!(first.bowling_roll_active);
        assert!(first.active_speed_mult >= BOWLING_STRIKE_SPEED_MULT - 1e-4);

        let mut disco_drops = 0_usize;
        let mut tornado_flings = 0_usize;
        for _ in 0..260 {
            let out = rt.step(dt, [1.0, 0.0, 1.0], [0.0, 0.0, 1.0], true);
            if out.disco_just_ended_drop {
                disco_drops += 1;
            }
            if out.tornado_just_ended_fling {
                tornado_flings += 1;
            }
        }
        assert_eq!(disco_drops, 1);
        assert_eq!(tornado_flings, 1);
    }

    #[test]
    fn sustained_fields_and_finale_events_fire_accurately() {
        let dt = FIXED_PHYSICS_DT_SECS;

        // MagnetPack stays active for 4.0 s, then fires magnet_just_ended_fling once.
        let mut rt = AbilityRuntimeState::new();
        rt.try_trigger(GearKind::MagnetPack, [0.0; 3], [0.0, 0.0, 1.0])
            .expect("magnet trigger");
        let mut active_ticks = 0_usize;
        let mut fling_count = 0_usize;
        for _ in 0..260 {
            let out = rt.step(dt, [0.0; 3], [0.0, 0.0, 1.0], true);
            if out.magnet_active {
                active_ticks += 1;
            }
            if out.magnet_just_ended_fling {
                fling_count += 1;
            }
        }
        assert!(
            active_ticks >= 235 && active_ticks <= 245,
            "ticks={active_ticks}"
        );
        assert_eq!(fling_count, 1);

        // SpringBoots PogoSlam fires touchdown shockwave on first floor contact after becoming airborne.
        let mut rt = AbilityRuntimeState::new();
        rt.try_trigger(GearKind::SpringBoots, [0.0; 3], [0.0, 0.0, 1.0])
            .expect("spring trigger");
        // Launch frame on floor shouldn't immediately slam.
        assert!(
            !rt.step(dt, [0.0; 3], [0.0, 0.0, 1.0], true)
                .pogo_slam_landed
        );
        // Airborne frames arm the slam.
        for _ in 0..20 {
            assert!(
                !rt.step(dt, [0.0, 3.0, 0.0], [0.0, 0.0, 1.0], false)
                    .pogo_slam_landed
            );
        }
        // Touchdown fires once and disarms.
        assert!(
            rt.step(dt, [0.0; 3], [0.0, 0.0, 1.0], true)
                .pogo_slam_landed
        );
        assert!(
            !rt.step(dt, [0.0; 3], [0.0, 0.0, 1.0], true)
                .pogo_slam_landed
        );

        // Zero-G Bubble, LeafBlower, HardHatRam, TurboCarve, HydroDash report active speed & flags.
        let mut rt = AbilityRuntimeState::new();
        rt.try_trigger(GearKind::SpaceHelmet, [2.0, 1.0, 3.0], [1.0, 0.0, 0.0]);
        rt.try_trigger(GearKind::LeafBlower, [2.0, 1.0, 3.0], [1.0, 0.0, 0.0]);
        rt.try_trigger(
            GearKind::YellowRollerSkates,
            [2.0, 1.0, 3.0],
            [1.0, 0.0, 0.0],
        );
        let out = rt.step(dt, [2.0, 1.0, 3.0], [1.0, 0.0, 0.0], true);
        assert!(out.zero_g_active);
        assert!(out.leaf_blower_active);
        assert!(out.turbo_carve_active);
        assert!(out.active_speed_mult > 1.3);
    }

    #[test]
    fn math_helpers_clamp_and_sanitize_nan_inputs() {
        // Blink clamps to wall clearance and max dist.
        let open = compute_blink_destination([0.0; 3], [0.0, 0.0, 1.0], 20.0, None);
        assert!((open[2] - ABILITY_MAX_BLINK_DIST_M).abs() < 1e-4);
        let blocked = compute_blink_destination([0.0; 3], [0.0, 0.0, 1.0], 9.0, Some(3.0));
        assert!((blocked[2] - (3.0 - ABILITY_MIN_BLINK_CLEARANCE_M)).abs() < 1e-4);

        // Beam hits target inside cylinder and rejects behind/off-axis/NaN.
        let hit = compute_beam_impulse(
            [0.0; 3],
            [0.0, 0.0, 1.0],
            [0.2, 0.0, 10.0],
            22.0,
            1.15,
            26.0,
        )
        .expect("beam hit");
        assert!(hit[2] > 0.0 && len_sq(hit).sqrt() <= ABILITY_MAX_PROP_IMPULSE_MPS + 1e-4);
        assert!(
            compute_beam_impulse(
                [0.0; 3],
                [0.0, 0.0, 1.0],
                [0.0, 0.0, -2.0],
                22.0,
                1.15,
                26.0
            )
            .is_none()
        );
        assert!(
            compute_beam_impulse(
                [0.0; 3],
                [0.0, 0.0, 1.0],
                [5.0, 0.0, 10.0],
                22.0,
                1.15,
                26.0
            )
            .is_none()
        );
        assert!(
            compute_beam_impulse(
                [f32::NAN, 0.0, 0.0],
                [0.0, 0.0, 1.0],
                [0.0, 0.0, 5.0],
                22.0,
                1.15,
                26.0
            )
            .is_none()
        );

        // Cone hits inside half-angle and rejects wide targets.
        let half_cos = 30.0_f32.to_radians().cos();
        let cone_hit = compute_cone_impulse(
            [0.0; 3],
            [0.0, 0.0, 1.0],
            [1.0, 0.0, 6.0],
            12.0,
            half_cos,
            22.0,
            5.0,
        )
        .expect("cone hit");
        assert!(cone_hit[2] > 0.0 && cone_hit[1] > 0.0);
        assert!(
            compute_cone_impulse(
                [0.0; 3],
                [0.0, 0.0, 1.0],
                [6.0, 0.0, 1.0],
                12.0,
                half_cos,
                22.0,
                5.0
            )
            .is_none()
        );

        // Orbit vortex pulls inward + tangentially and clamps speed.
        let orb = compute_orbit_vortex_vel([0.0; 3], [6.0, 0.0, 0.0], 12.0, 10.0, 9.0, 1.5)
            .expect("orbit hit");
        assert!(orb[0] < 0.0, "must pull toward center");
        assert!(orb[2].abs() > 1.0, "must orbit tangentially");
        assert!(len_sq(orb).sqrt() <= ABILITY_MAX_PROP_IMPULSE_MPS + 1e-4);

        // Zero-G floats upward and caps vertical speed.
        let zg = compute_zero_g_vel(
            [0.0, -2.0, 0.0],
            [0.0; 3],
            [2.0, 0.0, 0.0],
            11.0,
            12.8,
            1.0 / 60.0,
        )
        .expect("zero g hit");
        assert!(zg[1] > -2.0);

        // Glider caps fall speed and builds forward cruise speed.
        let gl = step_glider_velocity([0.0, -18.0, 0.0], [0.0, 1.0], 0.05);
        assert!(gl[1] >= -ABILITY_GLIDER_MAX_FALL_SPEED_MPS - 1e-4);
        assert!(gl[2] > 1.0);

        // Plunger tether pulls toward origin or zips ferret forward.
        let yank = compute_plunger_tether_vel([0.0; 3], [0.0, 0.0, 10.0], 24.0, false);
        assert!(yank[2] < 0.0 && yank[1] > 0.0);
        let zip = compute_plunger_tether_vel([0.0; 3], [0.0, 0.0, 10.0], 24.0, true);
        assert!(zip[2] > 0.0 && zip[1] > 0.0);

        // Dash & bouncy ragdoll helpers stay clamped and NaN-safe.
        let dash = compute_ferret_dash_vel([f32::NAN, 0.0, 0.0], [1.0, 0.0, 0.0], 99.0, 4.0);
        assert!(len_sq(dash).sqrt() <= ABILITY_MAX_FERRET_SPEED_MPS + 1e-4);
        assert!(compute_bouncy_ragdoll_bounce(0.34, true) >= 0.85);
        assert!((compute_bouncy_ragdoll_bounce(0.34, false) - 0.34).abs() < 1e-4);

        // Tornado funnel lifts and swirls inward/tangentially while clamping speed.
        let twister = compute_tornado_funnel_vel(
            [0.0; 3],
            [5.0, 1.0, 0.0],
            ABILITY_TORNADO_RADIUS_M,
            ABILITY_TORNADO_PULL_SPEED_MPS,
            ABILITY_TORNADO_SWIRL_SPEED_MPS,
            ABILITY_TORNADO_LIFT_MPS,
        )
        .expect("tornado hit");
        assert!(twister[1] > 1.0, "tornado must lift upward");
        assert!(twister[2].abs() > 1.0, "tornado must swirl tangentially");
        assert!(len_sq(twister).sqrt() <= ABILITY_MAX_PROP_IMPULSE_MPS + 1e-4);
        assert!(
            compute_tornado_funnel_vel([f32::NAN, 0.0, 0.0], [1.0, 0.0, 0.0], 11.5, 9.5, 12.5, 6.2)
                .is_none()
        );

        // Firework spirals stay finite & clamped across all 5 rockets.
        for idx in 0..ABILITY_FIREWORKS_COUNT {
            let fv = compute_firework_spiral_vel(
                [0.0, 0.0, 1.0],
                ABILITY_FIREWORKS_SPEED_MPS,
                0.35,
                idx,
            );
            assert!(is_finite_vec3(fv));
            assert!(fv[2] > 0.0);
            assert!(len_sq(fv).sqrt() <= ABILITY_MAX_PROP_IMPULSE_MPS + 1e-4);
        }

        // Banana peel fan produces 4 finite, distinct drop points behind the ferret.
        let peels = compute_banana_peel_drop_offsets([10.0, 0.0, 10.0], [0.0, 0.0, 1.0]);
        assert_eq!(peels.len(), ABILITY_BANANA_DROP_COUNT);
        for p in &peels {
            assert!(is_finite_vec3(*p));
            assert!(p[2] < 10.0, "peels drop behind forward +Z direction");
        }

        // Disco hop lifts props inside radius and rejects outside/NaN.
        let hop = compute_disco_hop_vel([0.0; 3], [3.0, 0.0, 0.0], ABILITY_DISCO_RADIUS_M, 0.25)
            .expect("disco hop hit");
        assert!(hop[1] > 1.0);
        assert!(
            compute_disco_hop_vel([0.0; 3], [20.0, 0.0, 0.0], ABILITY_DISCO_RADIUS_M, 0.25)
                .is_none()
        );
    }

    #[test]
    fn clear_for_unequipped_cancels_removed_time_control_and_sustained_states() {
        let mut rt = AbilityRuntimeState::new();
        rt.time_stop_secs = 2.0;
        rt.phase_shift_secs = 3.0;
        rt.ferretzilla_secs = 4.0;

        let mut keep_time = GearMask::EMPTY;
        keep_time.set(GearKind::ChronoStopwatch);
        assert!(!rt.clear_for_unequipped(keep_time));
        assert!(rt.time_stop_secs > 0.0);
        assert_eq!(rt.phase_shift_secs, 0.0);
        assert_eq!(rt.ferretzilla_secs, 0.0);

        assert!(rt.clear_for_unequipped(GearMask::EMPTY));
        assert_eq!(rt.time_stop_secs, 0.0);
    }
}
