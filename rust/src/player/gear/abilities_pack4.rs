//! Pure-Rust (Godot-free) tuning constants, clamped 60 Hz physics math helpers, and unit tests
//! for Pack 4 wearables (indices `100..150`: `PinballBumperCrown` through `ChaosSnowglobe`).
//!
//! All constants carry explicit SI unit suffixes (`_M`, `_MPS`, `_MPS2`, `_SECS`, `_DEG`, `_RAD`,
//! `_KG`, `_HZ`) and every spatial/velocity helper is NaN-safe, zero-allocation, and
//! velocity-clamped against the canonical ability ceilings in [`super::abilities`].

use crate::physics::tuning::clamp_vec3_len;
use crate::player::gear::abilities::{
    ABILITY_MAX_FERRET_SPEED_MPS, ABILITY_MAX_PROP_IMPULSE_MPS, dot, is_finite_vec3, len_sq,
    normalize_or, sanitize_vec3, scale, sub,
};
use std::f32::consts::{PI, TAU};

// ---------------------------------------------------------------------------
// Pack 4 canonical tuning constants (SI units)
// ---------------------------------------------------------------------------

// --- Head (100..110) ---

/// Number of arcade bumpers dropped per `PinballBumperCrown` activation.
pub const ABILITY_PINBALL_BUMPER_COUNT: usize = 3;
/// Maximum simultaneous live bumpers deployed by `PinballBumperCrown`.
pub const ABILITY_PINBALL_BUMPER_MAX_LIVE: usize = 6;
/// Persistence lifetime of each deployed arcade pinball bumper.
pub const ABILITY_PINBALL_BUMPER_LIFETIME_SECS: f32 = 14.0;
/// Active rebound trigger radius around each deployed pinball bumper.
pub const ABILITY_PINBALL_BUMPER_RADIUS_M: f32 = 1.25;
/// Hyper-ricochet launch speed imparted when a target strikes a bumper.
pub const ABILITY_PINBALL_BUMPER_RICOCHET_MPS: f32 = 25.0;

/// Active roaming duration of `StormcloudBeanie` (`Mini Thunderhead Patrol`).
pub const ABILITY_STORMCLOUD_DURATION_SECS: f32 = 5.5;
/// Forward horizontal drift speed of the roaming mini thunderhead.
pub const ABILITY_STORMCLOUD_DRIFT_SPEED_MPS: f32 = 4.2;
/// Lightning strike capture radius beneath the mini thunderhead.
pub const ABILITY_STORMCLOUD_ZAP_RADIUS_M: f32 = 6.5;
/// Interval between jagged 3D lightning bolts zapped downward.
pub const ABILITY_STORMCLOUD_ZAP_INTERVAL_SECS: f32 = 0.85;
/// Electro-jolt impulse speed dealt by each thunderhead bolt.
pub const ABILITY_STORMCLOUD_ZAP_POWER_MPS: f32 = 21.0;

/// Number of giant glossy dominoes deployed by `DominoTopHat` (`Kinetic Domino Cascade`).
pub const ABILITY_DOMINO_COUNT: usize = 8;
/// Tall vertical height of each giant `DominoTopHat` domino.
pub const ABILITY_DOMINO_HEIGHT_M: f32 = 2.0;
/// Arc spacing between consecutive deployed dominoes.
pub const ABILITY_DOMINO_SPACING_M: f32 = 1.65;
/// Sequential cascade fall delay between adjacent domino clacks.
pub const ABILITY_DOMINO_STEP_DELAY_SECS: f32 = 0.22;
/// Golden mega-domino finale explosion radius at domino #8.
pub const ABILITY_DOMINO_FINALE_RADIUS_M: f32 = 9.0;
/// Golden mega-domino finale knockback impulse speed.
pub const ABILITY_DOMINO_FINALE_POWER_MPS: f32 = 26.0;

/// Active figure-8 juggling orbit duration of `JugglerJesterCap`.
pub const ABILITY_JUGGLER_DURATION_SECS: f32 = 4.5;
/// Scoop acquisition radius around the ferret for `JugglerJesterCap`.
pub const ABILITY_JUGGLER_SCOOP_RADIUS_M: f32 = 8.5;
/// Maximum simultaneous props or NPCs juggled overhead.
pub const ABILITY_JUGGLER_MAX_TARGETS: usize = 3;
/// Volleyball-ace forward spike speed when `JugglerJesterCap` spikes a target.
pub const ABILITY_JUGGLER_SPIKE_SPEED_MPS: f32 = 30.0;

/// Active duration of the planted chalet belfry for `CuckooClockHelm`.
pub const ABILITY_CUCKOO_DURATION_SECS: f32 = 5.0;
/// Number of 1.0 s spring-punch beats delivered by `CuckooClockHelm`.
pub const ABILITY_CUCKOO_BEAT_COUNT: usize = 5;
/// Cadence between spring-loaded golden cuckoo punches.
pub const ABILITY_CUCKOO_BEAT_INTERVAL_SECS: f32 = 1.0;
/// Forward telescoping reach of the golden cuckoo punch.
pub const ABILITY_CUCKOO_PUNCH_REACH_M: f32 = 5.0;
/// Punch launch speed dealt on each cuckoo strike.
pub const ABILITY_CUCKOO_PUNCH_POWER_MPS: f32 = 22.0;
/// Finale brass gong shockwave radius on beat 5.
pub const ABILITY_CUCKOO_GONG_RADIUS_M: f32 = 9.5;
/// Finale brass gong shockwave impulse speed on beat 5.
pub const ABILITY_CUCKOO_GONG_POWER_MPS: f32 = 25.0;

/// Active subterranean burrow duration of `MoleMinerHelmet`.
pub const ABILITY_MOLE_DURATION_SECS: f32 = 3.5;
/// Burrowing ground speed multiplier while moving as a raised dirt-mound fin.
pub const ABILITY_MOLE_SPEED_MULT: f32 = 1.65;
/// Turf-geyser eruption radius when `MoleMinerHelmet` surfaces.
pub const ABILITY_MOLE_GEYSER_RADIUS_M: f32 = 7.5;
/// Vertical turf-geyser launch speed on surfacing.
pub const ABILITY_MOLE_GEYSER_UP_MPS: f32 = 21.0;
/// Outward scatter impulse speed on surfacing.
pub const ABILITY_MOLE_GEYSER_OUT_MPS: f32 = 13.5;

/// Shrinking beacon countdown duration before orbital drop for `OrbitalDishBeanie`.
pub const ABILITY_ORBITAL_LOCK_DELAY_SECS: f32 = 1.6;
/// Forward beacon placement distance ahead of the ferret.
pub const ABILITY_ORBITAL_TARGET_DIST_M: f32 = 10.0;
/// Curiosity lure radius drawing nearby NPCs toward the shrinking cross-hair.
pub const ABILITY_ORBITAL_LURE_RADIUS_M: f32 = 14.0;
/// Towering vertical height of the orbital ion sky-laser column.
pub const ABILITY_ORBITAL_BEAM_HEIGHT_M: f32 = 35.0;
/// Ion column blast radius on touchdown.
pub const ABILITY_ORBITAL_BEAM_RADIUS_M: f32 = 7.5;
/// Ion column shockwave impulse speed.
pub const ABILITY_ORBITAL_BLAST_POWER_MPS: f32 = 29.0;

/// Active marionette mirror duration of `PuppeteerBeret`.
pub const ABILITY_PUPPETEER_DURATION_SECS: f32 = 6.5;
/// Puppet-cord acquisition radius around the ferret.
pub const ABILITY_PUPPETEER_RADIUS_M: f32 = 12.5;
/// Maximum nearby NPCs strung to mirror the ferret in real time.
pub const ABILITY_PUPPETEER_MAX_PUPPETS: usize = 4;
/// Snappy curtain-call pop impulse when puppet strings release.
pub const ABILITY_PUPPETEER_RELEASE_POP_MPS: f32 = 15.0;

/// Sustained VTOL hover duration of `ChopperBeanie`.
pub const ABILITY_HELI_DURATION_SECS: f32 = 4.5;
/// Target maximum hover altitude above ground during `ChopperBeanie`.
pub const ABILITY_HELI_MAX_ALTITUDE_M: f32 = 7.0;
/// Vertical rotor climb rate during `ChopperBeanie`.
pub const ABILITY_HELI_CLIMB_SPEED_MPS: f32 = 7.8;
/// Horizontal air-steering cruise speed during `ChopperBeanie`.
pub const ABILITY_HELI_AIR_STEER_SPEED_MPS: f32 = 13.5;
/// Ground rotor-downwash blast ring radius below the hovering ferret.
pub const ABILITY_HELI_DOWNWASH_RADIUS_M: f32 = 7.5;
/// Outward rotor-downwash gust impulse speed.
pub const ABILITY_HELI_DOWNWASH_POWER_MPS: f32 = 18.5;

/// Number of molten magma mortar boulders lobbed per `VolcanoTikiCrown` burst.
pub const ABILITY_VOLCANO_MORTAR_COUNT: usize = 6;
/// Parabolic mortar landing spread radius around the ferret.
pub const ABILITY_VOLCANO_SPREAD_RADIUS_M: f32 = 10.5;
/// Radius of each sizzling hot-foot lava puddle.
pub const ABILITY_VOLCANO_PUDDLE_RADIUS_M: f32 = 2.3;
/// Lifetime of each sizzling lava puddle on the ground.
pub const ABILITY_VOLCANO_PUDDLE_LIFETIME_SECS: f32 = 7.5;
/// Wild hot-foot hop launch speed for NPCs and props stepping in lava puddles.
pub const ABILITY_VOLCANO_HOP_IMPULSE_MPS: f32 = 16.5;

// --- Face (110..120) ---

/// Active planetary orbit duration of `KaleidoscopeGoggles`.
pub const ABILITY_SATURN_DURATION_SECS: f32 = 4.2;
/// Inner clockwise Saturn planetary ring radius.
pub const ABILITY_SATURN_INNER_RADIUS_M: f32 = 3.5;
/// Outer counter-clockwise Saturn planetary ring radius.
pub const ABILITY_SATURN_OUTER_RADIUS_M: f32 = 7.0;
/// Inner ring orbital tangential speed.
pub const ABILITY_SATURN_INNER_ORBIT_MPS: f32 = 13.0;
/// Outer ring orbital tangential speed.
pub const ABILITY_SATURN_OUTER_ORBIT_MPS: f32 = 15.0;
/// Opposite tangential slingshot release speed on expiry.
pub const ABILITY_SATURN_SLINGSHOT_POWER_MPS: f32 = 26.0;

/// Active X-ray scan wedge window of `XRayBlueprintSpecs`.
pub const ABILITY_XRAY_DURATION_SECS: f32 = 0.65;
/// Forward reach of the cyan-emerald X-ray scan wedge.
pub const ABILITY_XRAY_RANGE_M: f32 = 14.0;
/// Scan wedge half-angle in degrees.
pub const ABILITY_XRAY_HALF_ANGLE_DEG: f32 = 36.0;
/// Startled ribcage-jolt vertical leap speed imparted to scanned NPCs.
pub const ABILITY_XRAY_JOLT_UP_MPS: f32 = 16.5;
/// Hidden bonus treasure props popped out of the ground per scan.
pub const ABILITY_XRAY_TREASURE_COUNT: usize = 4;

/// Active LOT #1 bidding scrum duration of `AuctioneerMonocle`.
pub const ABILITY_AUCTION_DURATION_SECS: f32 = 4.0;
/// Attraction radius pulling nearby NPCs into the central bidding scrum.
pub const ABILITY_AUCTION_ATTRACT_RADIUS_M: f32 = 16.0;
/// Giant gavel SOLD! blast radius around LOT #1.
pub const ABILITY_AUCTION_GAVEL_RADIUS_M: f32 = 8.5;
/// Giant gavel SOLD! launch impulse speed.
pub const ABILITY_AUCTION_GAVEL_POWER_MPS: f32 = 25.0;

/// Maximum homing travel distance of `PeriscopeVisor`'s clockwork torpedo.
pub const ABILITY_TORPEDO_MAX_RANGE_M: f32 = 28.0;
/// Forward skimming cruise speed of `PeriscopeVisor`'s torpedo.
pub const ABILITY_TORPEDO_SPEED_MPS: f32 = 21.0;
/// Maximum yaw homing turn rate in radians per second.
pub const ABILITY_TORPEDO_TURN_RATE_RAD_S: f32 = 3.2;
/// Towering waterspout detonation radius on torpedo impact.
pub const ABILITY_TORPEDO_SPOUT_RADIUS_M: f32 = 7.5;
/// Vertical waterspout launch speed on torpedo impact.
pub const ABILITY_TORPEDO_SPOUT_UP_MPS: f32 = 23.0;

/// Active split-echo duration of `Cinema3DGlasses` (`Anaglyph Echo Snap`).
pub const ABILITY_ANAGLYPH_DURATION_SECS: f32 = 3.5;
/// Capture radius for splitting targets into red & cyan ghost echoes.
pub const ABILITY_ANAGLYPH_RADIUS_M: f32 = 12.0;
/// Lateral stereoscopic offset distance of each red/cyan echo.
pub const ABILITY_ANAGLYPH_SPLIT_OFFSET_M: f32 = 1.15;
/// Vertical sky-pop launch speed when echoes violently snap back together.
pub const ABILITY_ANAGLYPH_SNAP_UP_MPS: f32 = 19.5;
/// Outward pinch scatter speed on stereoscopic snap-back.
pub const ABILITY_ANAGLYPH_SNAP_OUT_MPS: f32 = 12.5;

/// Active rigid sculpture weld duration of `ArcWelderMask`.
pub const ABILITY_ARC_WELDER_DURATION_SECS: f32 = 9.0;
/// Capture radius around the ferret for plasma-welding nearby props.
pub const ABILITY_ARC_WELDER_RADIUS_M: f32 = 7.5;
/// Maximum nearby props fused into one sprawling rigid sculpture cluster.
pub const ABILITY_ARC_WELDER_MAX_WELDED: usize = 5;
/// Rotational spin whip speed transferred across the welded sculpture on impact.
pub const ABILITY_ARC_WELDER_SPIN_IMPULSE_MPS: f32 = 18.0;

/// Extreme telescopic precision range of `OperaSniperGlasses`.
pub const ABILITY_ANVIL_SNIPE_RANGE_M: f32 = 45.0;
/// Telescopic target-lock cone half-angle in degrees.
pub const ABILITY_ANVIL_SNIPE_HALF_ANGLE_DEG: f32 = 14.0;
/// Drop altitude above the sniped target for the cartoon iron anvil.
pub const ABILITY_ANVIL_DROP_HEIGHT_M: f32 = 16.0;
/// Canonical comic mass of the dropped iron anvil (`500 kg`).
pub const ABILITY_ANVIL_MASS_KG: f32 = 500.0;
/// Impact shockwave radius when the 500 kg anvil slams down.
pub const ABILITY_ANVIL_IMPACT_RADIUS_M: f32 = 7.0;
/// Impact shockwave knockback speed on anvil landing.
pub const ABILITY_ANVIL_IMPACT_POWER_MPS: f32 = 26.0;

/// Number of expanding puffy soap-foam domes sprayed per `SudsFoamBeard` burst.
pub const ABILITY_FOAM_MOUND_COUNT: usize = 6;
/// Initial radius of each newly sprayed foam mound.
pub const ABILITY_FOAM_START_RADIUS_M: f32 = 0.4;
/// Fully inflated puffy radius of each foam mound.
pub const ABILITY_FOAM_MAX_RADIUS_M: f32 = 1.8;
/// Persistence lifetime of each bouncy slippery foam hill.
pub const ABILITY_FOAM_LIFETIME_SECS: f32 = 10.0;
/// Elastic bounce launch speed imparted by fully inflated foam hills.
pub const ABILITY_FOAM_BOUNCE_POWER_MPS: f32 = 16.0;

/// Active breadcrumb marching band duration of `HypnoParadeSpecs`.
pub const ABILITY_PARADE_DURATION_SECS: f32 = 8.0;
/// Recruitment radius mesmerising nearby NPCs into the marching band.
pub const ABILITY_PARADE_RECRUIT_RADIUS_M: f32 = 14.0;
/// Maximum NPCs marching along the ferret's historical breadcrumb footpath.
pub const ABILITY_PARADE_MAX_MARCHERS: usize = 6;
/// Star-burst dismissal scatter speed when the parade finishes.
pub const ABILITY_PARADE_STARBURST_POWER_MPS: f32 = 19.5;

/// Cone scanning range for `ThermalLockNvgs` (`6-Target Micro-Dart Ripple`).
pub const ABILITY_THERMAL_NVG_RANGE_M: f32 = 24.0;
/// Lock-on scanning cone half-angle in degrees.
pub const ABILITY_THERMAL_NVG_HALF_ANGLE_DEG: f32 = 34.0;
/// Maximum distinct targets painted with neon-green lock diamonds.
pub const ABILITY_THERMAL_NVG_MAX_TARGETS: usize = 6;
/// Rapid ripple firing cadence between consecutive homing micro-darts.
pub const ABILITY_THERMAL_NVG_RIPPLE_INTERVAL_SECS: f32 = 0.08;
/// Flight speed of each curving homing micro-dart.
pub const ABILITY_THERMAL_NVG_DART_SPEED_MPS: f32 = 31.0;
/// Knockback impulse speed dealt per homing micro-dart impact.
pub const ABILITY_THERMAL_NVG_DART_POWER_MPS: f32 = 20.0;

// --- Back (120..130) ---

/// Forward placement distance for `SeesawPlankPack`.
pub const ABILITY_SEESAW_PLACE_DIST_M: f32 = 3.2;
/// Full tip-to-tip plank length of each deployed fulcrum seesaw.
pub const ABILITY_SEESAW_PLANK_LENGTH_M: f32 = 5.0;
/// Peak skyward catapult height (`22 m` nominal apex under island gravity).
pub const ABILITY_SEESAW_LAUNCH_HEIGHT_M: f32 = 22.0;
/// Skyward launch velocity imparted to Side A targets when Side B is slammed.
pub const ABILITY_SEESAW_LAUNCH_Y_MPS: f32 = 26.0;
/// Maximum simultaneous live seesaw launchers in the world.
pub const ABILITY_SEESAW_MAX_LIVE: usize = 2;
/// Persistence lifetime of each deployed fulcrum seesaw.
pub const ABILITY_SEESAW_LIFETIME_SECS: f32 = 12.0;

/// Forward placement offset for `ConveyorBeltPack`.
pub const ABILITY_CONVEYOR_PLACE_DIST_M: f32 = 5.0;
/// Motorized treadmill strip length (`9 m` per spec).
pub const ABILITY_CONVEYOR_LENGTH_M: f32 = 9.0;
/// Motorized treadmill strip width (`2.4 m` per spec).
pub const ABILITY_CONVEYOR_WIDTH_M: f32 = 2.4;
/// Belt whisking transport speed (`16 m/s` per spec).
pub const ABILITY_CONVEYOR_SPEED_MPS: f32 = 16.0;
/// Maximum simultaneous live conveyor belts in the world.
pub const ABILITY_CONVEYOR_MAX_LIVE: usize = 2;
/// Persistence lifetime of each deployed motorized conveyor strip.
pub const ABILITY_CONVEYOR_LIFETIME_SECS: f32 = 14.0;

/// Pre-pop heating countdown duration of `ChromeToasterPack`.
pub const ABILITY_TOASTER_HEAT_SECS: f32 = 0.75;
/// Diameter of each giant spinning buttered-toast frisbee (`1.6 m`).
pub const ABILITY_TOASTER_TOAST_DIAMETER_M: f32 = 1.6;
/// Forward flight speed of the twin spinning toast frisbees.
pub const ABILITY_TOASTER_TOAST_SPEED_MPS: f32 = 26.0;
/// Knockback impulse speed dealt by each buttered-toast frisbee.
pub const ABILITY_TOASTER_TOAST_POWER_MPS: f32 = 22.0;
/// Vertical sky-pop launch speed imparted to the player ferret on *DING!*.
pub const ABILITY_TOASTER_FERRET_POP_Y_MPS: f32 = 19.5;

/// Active figure-8 parasail duration of `StuntKitePack`.
pub const ABILITY_STUNT_KITE_DURATION_SECS: f32 = 6.0;
/// Overhead flight altitude of the tethered diamond stunt-kite (`8 m`).
pub const ABILITY_STUNT_KITE_ALTITUDE_M: f32 = 8.0;
/// Surf-leap pulling locomotion speed multiplier during `StuntKitePack`.
pub const ABILITY_STUNT_KITE_SPEED_MULT: f32 = 1.45;
/// Forward surf-pull speed imparted during figure-8 wind swoops.
pub const ABILITY_STUNT_KITE_PULL_SPEED_MPS: f32 = 17.5;
/// Crowd-clotheslining sweep reach of the glowing kite tail.
pub const ABILITY_STUNT_KITE_TAIL_REACH_M: f32 = 5.5;
/// Clothesline sweep impulse speed dealt by the trailing kite tail.
pub const ABILITY_STUNT_KITE_CLOTHESLINE_MPS: f32 = 19.0;

/// Maximum distance between Post A and Post B for `ZiplineSpoolPack` (`35 m`).
pub const ABILITY_ZIPLINE_MAX_SPAN_M: f32 = 35.0;
/// Persistence lifetime of a spanned steel zipline cable (`20 s`).
pub const ABILITY_ZIPLINE_LIFETIME_SECS: f32 = 20.0;
/// Rideable cable zipping speed for ferrets, NPCs, and props (`22 m/s`).
pub const ABILITY_ZIPLINE_ZIP_SPEED_MPS: f32 = 22.0;
/// Maximum subtle catenary cable sag at midpoint in meters.
pub const ABILITY_ZIPLINE_SAG_M: f32 = 0.85;

/// Forward tripod drop distance for `PaintballSentryPack`.
pub const ABILITY_SENTRY_PLACE_DIST_M: f32 = 2.6;
/// Autonomous target tracking radius of each paintball sentry (`16 m`).
pub const ABILITY_SENTRY_TARGET_RANGE_M: f32 = 16.0;
/// Firing cadence between splattering rainbow paintballs.
pub const ABILITY_SENTRY_FIRE_INTERVAL_SECS: f32 = 0.55;
/// Flight speed of fired rainbow paintballs.
pub const ABILITY_SENTRY_BALL_SPEED_MPS: f32 = 28.0;
/// Impact splat impulse speed per paintball hit.
pub const ABILITY_SENTRY_SPLAT_POWER_MPS: f32 = 16.0;
/// Maximum simultaneous live paintball sentries.
pub const ABILITY_SENTRY_MAX_LIVE: usize = 2;
/// Persistence lifetime of each deployed paintball sentry (`12 s`).
pub const ABILITY_SENTRY_LIFETIME_SECS: f32 = 12.0;

/// Forward deployment offset for `StuntRampPack`.
pub const ABILITY_STUNT_RAMP_PLACE_DIST_M: f32 = 4.0;
/// Unfolded curved booster ramp length (`6 m`).
pub const ABILITY_STUNT_RAMP_LENGTH_M: f32 = 6.0;
/// Unfolded curved booster ramp width.
pub const ABILITY_STUNT_RAMP_WIDTH_M: f32 = 2.8;
/// Forward rooftop-launch booster speed along the ramp exit.
pub const ABILITY_STUNT_RAMP_BOOST_SPEED_MPS: f32 = 22.0;
/// Upward rooftop-launch lift speed at the ramp crest.
pub const ABILITY_STUNT_RAMP_BOOST_UP_MPS: f32 = 15.5;
/// Maximum simultaneous live stunt ramps (`3`).
pub const ABILITY_STUNT_RAMP_MAX_LIVE: usize = 3;
/// Persistence lifetime of each deployed stunt ramp (`18 s`).
pub const ABILITY_STUNT_RAMP_LIFETIME_SECS: f32 = 18.0;

/// Forward inflation distance for `BouncyCastlePack`.
pub const ABILITY_BOUNCY_CASTLE_PLACE_DIST_M: f32 = 3.8;
/// Square pad edge length of the inflatable bouncy castle (`5 m x 5 m`).
pub const ABILITY_BOUNCY_CASTLE_SIZE_M: f32 = 5.0;
/// First rebound vertical velocity off the bouncy castle floor.
pub const ABILITY_BOUNCY_CASTLE_BASE_Y_MPS: f32 = 12.5;
/// Compounding height/speed multiplier per consecutive bounce (`1.25x`).
pub const ABILITY_BOUNCY_CASTLE_GROWTH_MULT: f32 = 1.25;
/// Persistence lifetime of the inflated castle pad (`14 s`).
pub const ABILITY_BOUNCY_CASTLE_LIFETIME_SECS: f32 = 14.0;

/// Initial cast-stick reach for `HotPotatoBombPack`.
pub const ABILITY_HOT_POTATO_CAST_RANGE_M: f32 = 16.0;
/// Countdown fuse duration before rainbow confetti detonation (`4.5 s`).
pub const ABILITY_HOT_POTATO_FUSE_SECS: f32 = 4.5;
/// Tag hand-off proximity radius when a panicked NPC passes the bomb.
pub const ABILITY_HOT_POTATO_PASS_RADIUS_M: f32 = 2.4;
/// Base explosion radius with zero passes.
pub const ABILITY_HOT_POTATO_BASE_RADIUS_M: f32 = 6.5;
/// Base explosion launch impulse speed with zero passes.
pub const ABILITY_HOT_POTATO_BASE_POWER_MPS: f32 = 18.0;
/// Escalating blast power bonus added per frantic hot-potato pass.
pub const ABILITY_HOT_POTATO_POWER_PER_PASS_MPS: f32 = 4.5;

/// Piercing supersonic railgun corridor reach (`36 m`).
pub const ABILITY_RAIL_RANGE_M: f32 = 36.0;
/// Direct piercing slug cylinder radius.
pub const ABILITY_RAIL_SLUG_RADIUS_M: f32 = 1.25;
/// Direct railgun slug knockback impulse speed.
pub const ABILITY_RAIL_SLUG_POWER_MPS: f32 = 31.0;
/// Delay between piercing shot and hollow vacuum tunnel implosion (`0.25 s`).
pub const ABILITY_RAIL_IMPLODE_DELAY_SECS: f32 = 0.25;
/// Roadside clutter & NPC inward suction radius around the vacuum tunnel.
pub const ABILITY_RAIL_VACUUM_RADIUS_M: f32 = 7.0;
/// Orthogonal inward implosion suction speed into the corridor.
pub const ABILITY_RAIL_VACUUM_PULL_MPS: f32 = 24.0;

// --- Paws (130..140) ---

/// Active ice-tile carving duration of `IceRinkBlades` (`5 s`).
pub const ABILITY_ICE_RINK_CARVE_SECS: f32 = 5.0;
/// Graceful figure-8 skating speed multiplier during `IceRinkBlades`.
pub const ABILITY_ICE_RINK_SPEED_MULT: f32 = 1.58;
/// Number of persistent glistening cyan ice tiles painted in a loop (`10`).
pub const ABILITY_ICE_RINK_MAX_TILES: usize = 10;
/// Slip-spin capture radius of each glistening ice tile.
pub const ABILITY_ICE_RINK_TILE_RADIUS_M: f32 = 1.9;
/// World persistence lifetime of each painted ice tile (`12 s`).
pub const ABILITY_ICE_RINK_TILE_LIFETIME_SECS: f32 = 12.0;
/// Out-of-control spin-glide impulse speed on crossing ice tiles.
pub const ABILITY_ICE_RINK_SLIDE_POWER_MPS: f32 = 18.5;

/// Active kinetic chain-dash duration of `SuctionOctoPaws` (`3.5 s`).
pub const ABILITY_OCTO_DURATION_SECS: f32 = 3.5;
/// Initial dash locomotion speed multiplier during `SuctionOctoPaws`.
pub const ABILITY_OCTO_SPEED_MULT: f32 = 1.68;
/// Initial forward kinetic chain-dash speed.
pub const ABILITY_OCTO_BASE_DASH_MPS: f32 = 17.0;
/// Per-bounce velocity multiplier on wall/prop/NPC ricochets (`1.25x`).
pub const ABILITY_OCTO_RICOCHET_MULT: f32 = 1.25;
/// Maximum automatic pinball ricochet chains per activation (`5`).
pub const ABILITY_OCTO_MAX_BOUNCES: usize = 5;
/// Impact suction-pop knockback radius around the ricocheting ferret.
pub const ABILITY_OCTO_BUMP_RADIUS_M: f32 = 2.6;
/// Suction-pop knockback impulse speed dealt on ricochet.
pub const ABILITY_OCTO_BUMP_POWER_MPS: f32 = 22.0;

/// Active swirling quicksand vortex duration of `QuicksandSandals` (`7 s`).
pub const ABILITY_QUICKSAND_DURATION_SECS: f32 = 7.0;
/// Swirling golden quicksand vortex radius (`6 m`).
pub const ABILITY_QUICKSAND_RADIUS_M: f32 = 6.0;
/// Tangential spiral swirl speed inside the quicksand vortex.
pub const ABILITY_QUICKSAND_SWIRL_MPS: f32 = 7.5;
/// Inward center pull speed sinking targets waist-deep.
pub const ABILITY_QUICKSAND_PULL_MPS: f32 = 8.5;
/// Finale sand-fountain skyward burp velocity on expiry.
pub const ABILITY_QUICKSAND_BURP_UP_MPS: f32 = 22.5;

/// Active vertical Jenga stack duration of `VelcroStackSocks` (`7 s`).
pub const ABILITY_VELCRO_DURATION_SECS: f32 = 7.0;
/// Magnetic gathering radius around the ferret for stacking nearby props.
pub const ABILITY_VELCRO_GATHER_RADIUS_M: f32 = 9.5;
/// Maximum props stacked vertically into the swaying Jenga tower (`6`).
pub const ABILITY_VELCRO_MAX_STACKED: usize = 6;
/// Vertical spacing per floor in the swaying Jenga tower.
pub const ABILITY_VELCRO_STORY_HEIGHT_M: f32 = 1.05;
/// Base-kick topple impulse speed sending the stacked tower forward.
pub const ABILITY_VELCRO_KICK_POWER_MPS: f32 = 24.0;

/// Rocket apex altitude for `MeteorCraterBoots` (`16 m`).
pub const ABILITY_METEOR_ROCKET_HEIGHT_M: f32 = 16.0;
/// Initial upward rocket boost velocity for `MeteorCraterBoots`.
pub const ABILITY_METEOR_LAUNCH_Y_MPS: f32 = 22.0;
/// Steerable targeting hover window before comet dive-bomb (`1.1 s`).
pub const ABILITY_METEOR_HOVER_SECS: f32 = 1.1;
/// Blazing downward comet dive-bomb speed.
pub const ABILITY_METEOR_DIVE_SPEED_MPS: f32 = 32.0;
/// Fiery crater shockwave radius on touchdown.
pub const ABILITY_METEOR_CRATER_RADIUS_M: f32 = 10.5;
/// Fiery crater shockwave launch impulse speed.
pub const ABILITY_METEOR_CRATER_POWER_MPS: f32 = 28.0;

/// Active 4-beat step-sequencer duration of `TapDanceOxfords` (`2.4 s`).
pub const ABILITY_TAP_DANCE_DURATION_SECS: f32 = 2.4;
/// Tempo interval between beats 1, 2, 3, and 4 (`0.6 s` per beat).
pub const ABILITY_TAP_DANCE_BEAT_INTERVAL_SECS: f32 = 0.60;
/// Forward/lateral reach of beats 1-3 shock-lines.
pub const ABILITY_TAP_DANCE_SHOCK_RANGE_M: f32 = 10.0;
/// Synchronized crowd rhythm-hop impulse speed on beats 1-3.
pub const ABILITY_TAP_DANCE_HOP_POWER_MPS: f32 = 15.5;
/// Beat-4 jazz-hands gold burst shockwave radius.
pub const ABILITY_TAP_DANCE_FINALE_RADIUS_M: f32 = 11.5;
/// Beat-4 jazz-hands gold burst knockback impulse speed.
pub const ABILITY_TAP_DANCE_FINALE_POWER_MPS: f32 = 24.0;

/// Vertical loop radius (`3.5 m` radius -> `7 m` tall vertical loop-the-loop).
pub const ABILITY_COASTER_LOOP_RADIUS_M: f32 = 3.5;
/// World persistence lifetime of the glowing neon coaster track (`12 s`).
pub const ABILITY_COASTER_TRACK_LIFETIME_SECS: f32 = 12.0;
/// Smooth 360-degree loop traversal duration (`2.0 s`).
pub const ABILITY_COASTER_LOOP_DURATION_SECS: f32 = 2.0;
/// Locomotion speed multiplier while riding the loop-the-loop.
pub const ABILITY_COASTER_SPEED_MULT: f32 = 1.75;
/// Turbo exit fling speed exiting the vertical loop (`26 m/s`).
pub const ABILITY_COASTER_EXIT_SPEED_MPS: f32 = 26.0;

/// Active telescoping stilt duration of `CircusStiltPaws` (`6 s`).
pub const ABILITY_STILTS_DURATION_SECS: f32 = 6.0;
/// Peak vertical stilt extension height (`2.2 m`).
pub const ABILITY_STILTS_HEIGHT_M: f32 = 2.2;
/// Smoothstep extension/retraction ramp duration for circus stilts.
pub const ABILITY_STILTS_EASE_SECS: f32 = 0.35;
/// Giant sweeping stride speed multiplier while on circus stilts.
pub const ABILITY_STILTS_SPEED_MULT: f32 = 1.42;
/// Sweeping stilt-stride knockback radius around each giant footstep.
pub const ABILITY_STILTS_SWEEP_RADIUS_M: f32 = 3.6;
/// Knockback impulse speed dealt by giant stilt strides.
pub const ABILITY_STILTS_SWEEP_POWER_MPS: f32 = 18.5;

/// Forward placement distance for `PinballFlipperShoes` twin paddles.
pub const ABILITY_FLIPPERS_PLACE_DIST_M: f32 = 3.0;
/// Length of each giant glowing arcade flipper paddle (`3.5 m`).
pub const ABILITY_FLIPPERS_PADDLE_LENGTH_M: f32 = 3.5;
/// Persistence lifetime of the planted twin arcade flippers (`8 s`).
pub const ABILITY_FLIPPERS_LIFETIME_SECS: f32 = 8.0;
/// Huge angular whip launch speed when the paddles snap forward.
pub const ABILITY_FLIPPERS_WHIP_POWER_MPS: f32 = 28.0;
/// Upward loft component imparted by snapping arcade flippers.
pub const ABILITY_FLIPPERS_UP_LIFT_MPS: f32 = 12.5;

/// Vertical height of the glassy ascending bubble column (`12 m`).
pub const ABILITY_BUBBLE_ELEVATOR_HEIGHT_M: f32 = 12.0;
/// Capture radius of the vertical water-bubble tube.
pub const ABILITY_BUBBLE_ELEVATOR_RADIUS_M: f32 = 2.4;
/// Persistence lifetime of the shimmering bubble elevator (`10 s`).
pub const ABILITY_BUBBLE_ELEVATOR_LIFETIME_SECS: f32 = 10.0;
/// Smooth vertical rooftop ascent speed inside the bubble column.
pub const ABILITY_BUBBLE_ELEVATOR_ASCENT_MPS: f32 = 11.5;

// --- Hand (140..150) ---

/// Ballistic bobber cast range for `AnglerFishingRod` (`24 m`).
pub const ABILITY_ANGLER_CAST_RANGE_M: f32 = 24.0;
/// Ballistic flight speed of the red-white fishing bobber.
pub const ABILITY_ANGLER_BOBBER_SPEED_MPS: f32 = 28.0;
/// Auto-reel window duration before automatic rapid haul (`3.5 s`).
pub const ABILITY_ANGLER_DURATION_SECS: f32 = 3.5;
/// Furious reel-in yank speed hauling hooked targets straight to your paws.
pub const ABILITY_ANGLER_REEL_SPEED_MPS: f32 = 25.0;

/// Active swinging gantry duration of `WreckingBallCrane` (`7 s`).
pub const ABILITY_WRECKING_DURATION_SECS: f32 = 7.0;
/// Overhead crane gantry height above ground (`7 m`).
pub const ABILITY_WRECKING_GANTRY_HEIGHT_M: f32 = 7.0;
/// Giant steel wrecking ball diameter (`1.5 m`).
pub const ABILITY_WRECKING_BALL_DIAMETER_M: f32 = 1.5;
/// Total horizontal harmonic pendulum swing sweep width (`10 m`).
pub const ABILITY_WRECKING_SWING_SPAN_M: f32 = 10.0;
/// Maximum pendulum swing half-angle in radians (`~50 deg` for a 10 m sweep on a 6 m cable).
pub const ABILITY_WRECKING_MAX_ANGLE_RAD: f32 = 0.88;
/// Harmonic pendulum oscillation frequency in Hz.
pub const ABILITY_WRECKING_SWING_HZ: f32 = 0.42;
/// Crushing wrecking-ball impact launch speed.
pub const ABILITY_WRECKING_IMPACT_POWER_MPS: f32 = 29.0;

/// Luminous sleeper spin duration of `CometYoYo` (`2.2 s`).
pub const ABILITY_YOYO_SLEEP_SECS: f32 = 2.2;
/// Extended glowing string reach (`11 m`).
pub const ABILITY_YOYO_STRING_LENGTH_M: f32 = 11.0;
/// Spinning crowd-sweep radius around the sleeping comet yo-yo.
pub const ABILITY_YOYO_SWEEP_RADIUS_M: f32 = 2.4;
/// Lateral sweeping impulse speed dealt by the spinning yo-yo.
pub const ABILITY_YOYO_SWEEP_POWER_MPS: f32 = 19.0;
/// Violent snap-back pull speed dragging hooked props toward the ferret.
pub const ABILITY_YOYO_SNAP_PULL_MPS: f32 = 24.0;

/// Giant golden Swiss cheese wheel diameter (`1.8 m`).
pub const ABILITY_CHEESE_DIAMETER_M: f32 = 1.8;
/// Initial downhill roll speed of `AlpineCheeseWheel`.
pub const ABILITY_CHEESE_ROLL_SPEED_MPS: f32 = 17.5;
/// Persistence lifetime of the rolling Swiss cheese wheel (`10 s`).
pub const ABILITY_CHEESE_LIFETIME_SECS: f32 = 10.0;
/// Cooper's Hill diving-chase attraction radius for nearby NPCs.
pub const ABILITY_CHEESE_CHASE_RADIUS_M: f32 = 15.0;
/// Tumbling impact impulse speed dealt by the giant cheese wheel.
pub const ABILITY_CHEESE_BUMP_POWER_MPS: f32 = 22.0;

/// Forward placement distance for `BoxingGloveTrap`.
pub const ABILITY_BOXING_TRAP_PLACE_DIST_M: f32 = 2.4;
/// Maximum simultaneous disguised red proximity traps (`3`).
pub const ABILITY_BOXING_TRAP_MAX_LIVE: usize = 3;
/// Persistence lifetime of each disguised proximity trap (`15 s`).
pub const ABILITY_BOXING_TRAP_LIFETIME_SECS: f32 = 15.0;
/// Proximity ambush trigger radius around each red trap box.
pub const ABILITY_BOXING_TRAP_TRIGGER_RADIUS_M: f32 = 2.6;
/// Telescoping accordion leather-glove punch extension (`5 m`).
pub const ABILITY_BOXING_TRAP_PUNCH_REACH_M: f32 = 5.0;
/// Classic *POW!* haymaker launch speed.
pub const ABILITY_BOXING_TRAP_HAYMAKER_MPS: f32 = 27.0;

/// Active symphonic levitation duration of `MaestroBaton` (`5 s`).
pub const ABILITY_MAESTRO_DURATION_SECS: f32 = 5.0;
/// Capture radius lifting props and NPCs onto the musical staff.
pub const ABILITY_MAESTRO_RADIUS_M: f32 = 14.0;
/// Maximum simultaneous targets conducted on the musical staff (`10`).
pub const ABILITY_MAESTRO_MAX_TARGETS: usize = 10;
/// Converging *CRESCENDO!* slam launch speed at the finale.
pub const ABILITY_MAESTRO_SLAM_POWER_MPS: f32 = 26.0;

/// Active hovering companion duration of `PartyDroneRemote` (`12 s`).
pub const ABILITY_PARTY_DRONE_DURATION_SECS: f32 = 12.0;
/// Shoulder orbit radius of the hovering quad-rotor party drone.
pub const ABILITY_PARTY_DRONE_ORBIT_RADIUS_M: f32 = 2.1;
/// Auto-dart spotlight-flash interval (`1.2 s`).
pub const ABILITY_PARTY_DRONE_DART_INTERVAL_SECS: f32 = 1.2;
/// Auto-dart target search range around the ferret.
pub const ABILITY_PARTY_DRONE_DART_RANGE_M: f32 = 13.0;
/// Confetti-pop knockback impulse speed per spotlight strike.
pub const ABILITY_PARTY_DRONE_POP_POWER_MPS: f32 = 17.5;

/// Forward placement offset for `CartoonPaintRoller`'s road strip.
pub const ABILITY_PAINT_STRIP_PLACE_DIST_M: f32 = 4.6;
/// Painted magenta bounce-paint strip length (`8 m`).
pub const ABILITY_PAINT_STRIP_LENGTH_M: f32 = 8.0;
/// Painted magenta bounce-paint strip width (`2.5 m`).
pub const ABILITY_PAINT_STRIP_WIDTH_M: f32 = 2.5;
/// Maximum simultaneous live bounce-paint road strips (`2`).
pub const ABILITY_PAINT_STRIP_MAX_LIVE: usize = 2;
/// Persistence lifetime of each glowing bounce-paint strip (`14 s`).
pub const ABILITY_PAINT_STRIP_LIFETIME_SECS: f32 = 14.0;
/// Rubber-ball vertical bounce velocity imparted to stepping props and NPCs.
pub const ABILITY_PAINT_STRIP_BOUNCE_Y_MPS: f32 = 17.5;
/// Forward turbo-boost speed granted to ferrets sprinting across the paint strip.
pub const ABILITY_PAINT_STRIP_FERRET_BOOST_MPS: f32 = 24.0;

/// Forward ground snap distance for `TitanSlingshot`'s wooden Y-frame.
pub const ABILITY_SLINGSHOT_PLACE_DIST_M: f32 = 2.8;
/// Elastic pouch pullback duration before *TWANG!* release (`0.7 s`).
pub const ABILITY_SLINGSHOT_LOAD_DELAY_SECS: f32 = 0.70;
/// Capture radius grabbing the nearest live prop or NPC into the pouch.
pub const ABILITY_SLINGSHOT_GATHER_RADIUS_M: f32 = 8.5;
/// Nominal sky-launch range across the island (`35 m`).
pub const ABILITY_SLINGSHOT_LAUNCH_RANGE_M: f32 = 35.0;
/// Forward elastic *TWANG!* launch velocity.
pub const ABILITY_SLINGSHOT_LAUNCH_SPEED_MPS: f32 = 32.0;
/// Upward sky-arc velocity component for the slung target.
pub const ABILITY_SLINGSHOT_LAUNCH_UP_MPS: f32 = 14.5;

/// Active blizzard dome duration of `ChaosSnowglobe` (`5.5 s`).
pub const ABILITY_SNOWGLOBE_DURATION_SECS: f32 = 5.5;
/// Glittering glass snowglobe enclosure radius (`13 m`).
pub const ABILITY_SNOWGLOBE_RADIUS_M: f32 = 13.0;
/// Alternating blizzard updraft vertical wind speed inside the dome.
pub const ABILITY_SNOWGLOBE_UPDRAFT_MPS: f32 = 11.5;
/// Alternating blizzard horizontal cross-wind speed inside the dome.
pub const ABILITY_SNOWGLOBE_CROSSWIND_MPS: f32 = 13.5;
/// Crystal chime pop radial fling speed when the snowglobe shatters.
pub const ABILITY_SNOWGLOBE_CHIME_POP_MPS: f32 = 23.0;

const MAX_PACK4_DT_SECS: f32 = 0.10;

// ---------------------------------------------------------------------------
// Pack 4 pure-Rust 60 Hz physics & spatial math helpers (NaN-safe & clamped)
// ---------------------------------------------------------------------------

/// Compute 3 triangular arcade bumper drop positions ahead of `origin_m` for `PinballBumperCrown`.
pub fn compute_pinball_bumper_offsets(
    origin_m: [f32; 3],
    forward_dir: [f32; 3],
) -> [[f32; 3]; ABILITY_PINBALL_BUMPER_COUNT] {
    let origin = sanitize_vec3(origin_m);
    let fwd = normalize_or([forward_dir[0], 0.0, forward_dir[2]], [0.0, 0.0, 1.0]);
    let right = [-fwd[2], 0.0, fwd[0]];
    const TRIANGLE_LAYOUT_M: [(f32, f32); ABILITY_PINBALL_BUMPER_COUNT] =
        [(-1.75, 2.8), (1.75, 2.8), (0.0, 5.2)];
    std::array::from_fn(|i| {
        let (lat, forward) = TRIANGLE_LAYOUT_M[i];
        [
            origin[0] + right[0] * lat + fwd[0] * forward,
            origin[1] + 0.05,
            origin[2] + right[2] * lat + fwd[2] * forward,
        ]
    })
}

/// Compute 8 curving sequential domino world positions and tangent yaws (radians) for `DominoTopHat`.
pub fn compute_domino_arc_transforms(
    origin_m: [f32; 3],
    forward_dir: [f32; 3],
) -> [([f32; 3], f32); ABILITY_DOMINO_COUNT] {
    let origin = sanitize_vec3(origin_m);
    let fwd = normalize_or([forward_dir[0], 0.0, forward_dir[2]], [0.0, 0.0, 1.0]);
    let right = [-fwd[2], 0.0, fwd[0]];
    std::array::from_fn(|i| {
        let step = (i as f32) + 1.0;
        let along = 1.6 + step * ABILITY_DOMINO_SPACING_M;
        let frac = (i as f32) / ((ABILITY_DOMINO_COUNT - 1) as f32);
        let curve_lat = (frac * PI).sin() * 2.1;
        // Analytical derivative d(curve_lat)/d(along) for smooth domino alignment along the curve.
        let total_span = ((ABILITY_DOMINO_COUNT - 1) as f32) * ABILITY_DOMINO_SPACING_M;
        let dlat_dalong = (frac * PI).cos() * (2.1 * PI / total_span.max(1.0));
        let tangent = normalize_or(
            [
                fwd[0] + right[0] * dlat_dalong,
                0.0,
                fwd[2] + right[2] * dlat_dalong,
            ],
            fwd,
        );
        let pos = [
            origin[0] + fwd[0] * along + right[0] * curve_lat,
            origin[1],
            origin[2] + fwd[2] * along + right[2] * curve_lat,
        ];
        let yaw = tangent[0].atan2(tangent[2]);
        (pos, yaw)
    })
}

/// Compute overhead Lissajous figure-8 parabolic juggling slot position for `JugglerJesterCap`.
pub fn compute_juggler_figure8_pos(
    center_m: [f32; 3],
    forward_dir: [f32; 3],
    slot_index: usize,
    time_secs: f32,
) -> [f32; 3] {
    let center = sanitize_vec3(center_m);
    let fwd = normalize_or([forward_dir[0], 0.0, forward_dir[2]], [0.0, 0.0, 1.0]);
    let right = [-fwd[2], 0.0, fwd[0]];
    let t = if time_secs.is_finite() {
        time_secs
    } else {
        0.0
    };
    let phase = t * 3.6 + ((slot_index % ABILITY_JUGGLER_MAX_TARGETS) as f32) * (TAU / 3.0);
    let x_lat = phase.sin() * 1.65;
    let y_arc = 2.35 + (phase * 2.0).cos() * 0.95;
    let z_fwd = 0.65 + phase.cos() * 0.45;
    [
        center[0] + right[0] * x_lat + fwd[0] * z_fwd,
        center[1] + y_arc,
        center[2] + right[2] * x_lat + fwd[2] * z_fwd,
    ]
}

/// Compute critically damped VTOL hover-flight velocity for `ChopperBeanie`, rising smoothly up to
/// `ABILITY_HELI_MAX_ALTITUDE_M` (`7 m`) with full horizontal air steering.
pub fn compute_heli_hover_vel(
    current_vel_mps: [f32; 3],
    current_alt_above_ground_m: f32,
    steer_dir_xz: [f32; 2],
    dt_secs: f32,
) -> [f32; 3] {
    let vel = sanitize_vec3(current_vel_mps);
    let safe_dt = if dt_secs.is_finite() {
        dt_secs.clamp(0.0, MAX_PACK4_DT_SECS)
    } else {
        0.0
    };
    let alt = if current_alt_above_ground_m.is_finite() {
        current_alt_above_ground_m.max(0.0)
    } else {
        0.0
    };
    let steer_sq = steer_dir_xz[0] * steer_dir_xz[0] + steer_dir_xz[1] * steer_dir_xz[1];
    let (sx, sz) = if steer_sq > 1e-6 && steer_sq.is_finite() {
        let len = steer_sq.sqrt().max(1.0);
        (steer_dir_xz[0] / len, steer_dir_xz[1] / len)
    } else {
        (0.0, 0.0)
    };
    let alpha = 1.0 - (-7.5 * safe_dt).exp();
    let target_vx = sx * ABILITY_HELI_AIR_STEER_SPEED_MPS;
    let target_vz = sz * ABILITY_HELI_AIR_STEER_SPEED_MPS;
    let alt_err = ABILITY_HELI_MAX_ALTITUDE_M - alt;
    let target_vy = (alt_err * 2.4).clamp(-4.0, ABILITY_HELI_CLIMB_SPEED_MPS);
    let next = [
        vel[0] + (target_vx - vel[0]) * alpha,
        vel[1] + (target_vy - vel[1]) * alpha,
        vel[2] + (target_vz - vel[2]) * alpha,
    ];
    clamp_vec3_len(next, ABILITY_MAX_FERRET_SPEED_MPS)
}

/// Compute 6 high parabolic molten magma mortar launch velocities for `VolcanoTikiCrown`.
pub fn compute_volcano_mortar_velocities(
    forward_dir: [f32; 3],
) -> [[f32; 3]; ABILITY_VOLCANO_MORTAR_COUNT] {
    let fwd = normalize_or([forward_dir[0], 0.0, forward_dir[2]], [0.0, 0.0, 1.0]);
    let right = [-fwd[2], 0.0, fwd[0]];
    std::array::from_fn(|i| {
        let angle = (i as f32) * (TAU / ABILITY_VOLCANO_MORTAR_COUNT as f32) + 0.35;
        let (sa, ca) = angle.sin_cos();
        let horiz_speed = 6.5 + (i % 2) as f32 * 3.2;
        let dir_x = fwd[0] * (ca * 0.72 + 0.35) + right[0] * (sa * 0.85);
        let dir_z = fwd[2] * (ca * 0.72 + 0.35) + right[2] * (sa * 0.85);
        let horiz = normalize_or([dir_x, 0.0, dir_z], fwd);
        let up_y = 14.5 + (i % 3) as f32 * 2.1;
        clamp_vec3_len(
            [horiz[0] * horiz_speed, up_y, horiz[2] * horiz_speed],
            ABILITY_MAX_PROP_IMPULSE_MPS,
        )
    })
}

/// Compute counter-rotating tilted Saturn planetary ring orbital velocity for `KaleidoscopeGoggles`
/// (`is_outer_ring = false` -> inner `3.5 m` CW, `is_outer_ring = true` -> outer `7.0 m` CCW).
pub fn compute_saturn_ring_vel(
    center_m: [f32; 3],
    target_pos_m: [f32; 3],
    is_outer_ring: bool,
    time_secs: f32,
) -> [f32; 3] {
    let center = sanitize_vec3(center_m);
    let target = sanitize_vec3(target_pos_m);
    let t = if time_secs.is_finite() {
        time_secs
    } else {
        0.0
    };
    let diff = sub(target, center);
    let horiz = [diff[0], 0.0, diff[2]];
    let horiz_dist = len_sq(horiz).sqrt();
    let radial_out = if horiz_dist > 0.05 {
        [horiz[0] / horiz_dist, 0.0, horiz[2] / horiz_dist]
    } else {
        [1.0, 0.0, 0.0]
    };
    // Inner ring orbits CW (-tangent), outer ring orbits CCW (+tangent).
    let spin_sign = if is_outer_ring { 1.0 } else { -1.0 };
    let tangent = [radial_out[2] * spin_sign, 0.0, -radial_out[0] * spin_sign];
    let target_r = if is_outer_ring {
        ABILITY_SATURN_OUTER_RADIUS_M
    } else {
        ABILITY_SATURN_INNER_RADIUS_M
    };
    let orbit_speed = if is_outer_ring {
        ABILITY_SATURN_OUTER_ORBIT_MPS
    } else {
        ABILITY_SATURN_INNER_ORBIT_MPS
    };
    // Tilted planetary ring plane (~20 deg inclination slowly precessing).
    let tilt_phase = t * 0.9;
    let tilt_y =
        (radial_out[0] * tilt_phase.cos() + radial_out[2] * tilt_phase.sin()) * (target_r * 0.34);
    let desired_y = center[1] + 1.85 + tilt_y;
    let radial_pull = ((target_r - horiz_dist) * 4.2).clamp(-14.0, 14.0);
    let vy = ((desired_y - target[1]) * 4.5).clamp(-10.0, 10.0);
    clamp_vec3_len(
        [
            radial_out[0] * radial_pull + tangent[0] * orbit_speed,
            vy,
            radial_out[2] * radial_pull + tangent[2] * orbit_speed,
        ],
        ABILITY_MAX_PROP_IMPULSE_MPS,
    )
}

/// Compute clamped catapult launch velocity for Side A of `SeesawPlankPack` given Side B impact speed.
pub fn compute_seesaw_launch_vel(side_b_impact_speed_mps: f32) -> [f32; 3] {
    let impact = if side_b_impact_speed_mps.is_finite() {
        side_b_impact_speed_mps.clamp(0.0, 30.0)
    } else {
        0.0
    };
    let scale_factor = (0.78 + impact * 0.025).clamp(0.78, 1.35);
    let launch_y =
        (ABILITY_SEESAW_LAUNCH_Y_MPS * scale_factor).clamp(14.0, ABILITY_MAX_PROP_IMPULSE_MPS);
    [0.0, launch_y, 0.0]
}

/// Interpolate a world point along the catenary-sagging zipline cable between `post_a_m` and
/// `post_b_m` for normalized parameter `t` in `0.0..=1.0`, clamping span to `max_span_m`.
pub fn compute_zipline_point(
    post_a_m: [f32; 3],
    post_b_m: [f32; 3],
    t: f32,
    max_span_m: f32,
) -> [f32; 3] {
    let a = sanitize_vec3(post_a_m);
    let raw_b = sanitize_vec3(post_b_m);
    let safe_t = if t.is_finite() {
        t.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let span_cap = if max_span_m.is_finite() {
        max_span_m.clamp(1.0, ABILITY_ZIPLINE_MAX_SPAN_M)
    } else {
        ABILITY_ZIPLINE_MAX_SPAN_M
    };
    let diff = sub(raw_b, a);
    let dist = len_sq(diff).sqrt();
    let clamped_diff = if dist > span_cap && dist > 1e-4 {
        scale(diff, span_cap / dist)
    } else {
        diff
    };
    let sag =
        4.0 * safe_t * (1.0 - safe_t) * ABILITY_ZIPLINE_SAG_M * (dist.min(span_cap) / span_cap);
    [
        a[0] + clamped_diff[0] * safe_t,
        a[1] + clamped_diff[1] * safe_t - sag,
        a[2] + clamped_diff[2] * safe_t,
    ]
}

/// Compute compounding rebound vertical velocity for `BouncyCastlePack` (`1.25x` higher each bounce,
/// safely clamped below `ABILITY_MAX_PROP_IMPULSE_MPS`).
pub fn compute_bouncy_castle_rebound_y(
    bounce_count: u32,
    base_y_mps: f32,
    growth_mult: f32,
) -> f32 {
    let base = if base_y_mps.is_finite() {
        base_y_mps.clamp(4.0, ABILITY_MAX_PROP_IMPULSE_MPS)
    } else {
        ABILITY_BOUNCY_CASTLE_BASE_Y_MPS
    };
    let mult = if growth_mult.is_finite() {
        growth_mult.clamp(1.0, 1.5)
    } else {
        ABILITY_BOUNCY_CASTLE_GROWTH_MULT
    };
    let exp = bounce_count.min(8) as i32;
    (base * mult.powi(exp)).clamp(base, ABILITY_MAX_PROP_IMPULSE_MPS)
}

/// Compute inward spiraling sinking velocity inside `QuicksandSandals`'s 6 m quicksand vortex.
pub fn compute_quicksand_vortex_vel(
    center_m: [f32; 3],
    target_pos_m: [f32; 3],
    radius_m: f32,
    pull_speed_mps: f32,
    swirl_speed_mps: f32,
) -> Option<[f32; 3]> {
    if !is_finite_vec3(center_m)
        || !is_finite_vec3(target_pos_m)
        || !radius_m.is_finite()
        || !pull_speed_mps.is_finite()
        || !swirl_speed_mps.is_finite()
        || radius_m <= 0.0
    {
        return None;
    }
    let diff = sub(target_pos_m, center_m);
    let horiz = [diff[0], 0.0, diff[2]];
    let dist_sq = len_sq(horiz);
    if dist_sq > radius_m * radius_m || diff[1].abs() > 4.5 {
        return None;
    }
    let dist = dist_sq.sqrt();
    let radial_out = if dist > 0.05 {
        [horiz[0] / dist, 0.0, horiz[2] / dist]
    } else {
        [1.0, 0.0, 0.0]
    };
    let tangent = [radial_out[2], 0.0, -radial_out[0]];
    let inward_factor = (dist / radius_m).clamp(0.15, 1.0);
    // Sink gently toward waist-deep vortex trough (`center_m[1] - 0.35 m`).
    let sink_y = ((center_m[1] - 0.35 - target_pos_m[1]) * 3.0).clamp(-4.5, 2.0);
    let raw = [
        -radial_out[0] * pull_speed_mps * inward_factor + tangent[0] * swirl_speed_mps,
        sink_y,
        -radial_out[2] * pull_speed_mps * inward_factor + tangent[2] * swirl_speed_mps,
    ];
    Some(clamp_vec3_len(raw, ABILITY_MAX_PROP_IMPULSE_MPS))
}

/// Compute swaying vertical Jenga tower slot target for story `stack_index` (`0..6`) in `VelcroStackSocks`.
pub fn compute_velcro_stack_slot(
    base_pos_m: [f32; 3],
    stack_index: usize,
    time_secs: f32,
) -> [f32; 3] {
    let base = sanitize_vec3(base_pos_m);
    let t = if time_secs.is_finite() {
        time_secs
    } else {
        0.0
    };
    let story = stack_index.min(ABILITY_VELCRO_MAX_STACKED.saturating_sub(1)) as f32;
    let sway_amp = 0.06 * story * story.sqrt();
    let sway_x = (t * 3.2 + story * 0.45).sin() * sway_amp;
    let sway_z = (t * 2.5 + story * 0.35).cos() * sway_amp * 0.65;
    [
        base[0] + sway_x,
        base[1] + 0.55 + story * ABILITY_VELCRO_STORY_HEIGHT_M,
        base[2] + sway_z,
    ]
}

/// Compute exact 360-degree vertical roller-coaster loop world position and unit tangent direction
/// for `CoasterLoopSkates` given normalized traversal `progress_01` in `0.0..=1.0`.
///
/// The loop starts at ground contact (`progress = 0.0`, heading `+forward`), sweeps smoothly up
/// the back wall (`0.25`), upside-down across the top apex (`0.50`, height `2 * loop_radius_m`),
/// down the front (`0.75`), and exits straight along `+forward` with a slight corkscrew offset
/// (`+right`) so entry and exit rails clear cleanly.
pub fn compute_coaster_loop_pose(
    origin_m: [f32; 3],
    forward_dir: [f32; 3],
    loop_radius_m: f32,
    progress_01: f32,
) -> ([f32; 3], [f32; 3]) {
    let origin = sanitize_vec3(origin_m);
    let fwd = normalize_or([forward_dir[0], 0.0, forward_dir[2]], [0.0, 0.0, 1.0]);
    let right = [-fwd[2], 0.0, fwd[0]];
    let r = if loop_radius_m.is_finite() {
        loop_radius_m.clamp(2.0, 8.0)
    } else {
        ABILITY_COASTER_LOOP_RADIUS_M
    };
    let u = if progress_01.is_finite() {
        progress_01.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let theta = u * TAU;
    let (st, ct) = theta.sin_cos();
    let forward_off = st * r;
    let up_off = (1.0 - ct) * r;
    let helix_lat = (u - 0.5) * 1.1;
    let pos = [
        origin[0] + fwd[0] * forward_off + right[0] * helix_lat,
        origin[1] + up_off,
        origin[2] + fwd[2] * forward_off + right[2] * helix_lat,
    ];
    let tangent = normalize_or([fwd[0] * ct, st, fwd[2] * ct], fwd);
    (pos, tangent)
}

/// Compute smoothstep eased telescoping circus stilt elevation (`0.0..=ABILITY_STILTS_HEIGHT_M`).
pub fn compute_stilts_height_m(remaining_secs: f32, total_duration_secs: f32) -> f32 {
    if !remaining_secs.is_finite()
        || !total_duration_secs.is_finite()
        || remaining_secs <= 0.0
        || total_duration_secs <= 0.0
    {
        return 0.0;
    }
    let clamped_rem = remaining_secs.min(total_duration_secs);
    let elapsed = (total_duration_secs - clamped_rem).max(0.0);
    let ease = ABILITY_STILTS_EASE_SECS
        .min(total_duration_secs * 0.45)
        .max(1e-4);
    let t = (elapsed / ease)
        .clamp(0.0, 1.0)
        .min((clamped_rem / ease).clamp(0.0, 1.0));
    let smooth = t * t * (3.0 - 2.0 * t);
    ABILITY_STILTS_HEIGHT_M * smooth
}

/// Compute 60 Hz harmonic pendulum world position for `WreckingBallCrane`'s swinging steel ball.
pub fn compute_pendulum_wrecking_ball_pos(
    pivot_m: [f32; 3],
    swing_axis_dir: [f32; 3],
    rope_len_m: f32,
    max_angle_rad: f32,
    time_secs: f32,
) -> [f32; 3] {
    let pivot = sanitize_vec3(pivot_m);
    let axis = normalize_or([swing_axis_dir[0], 0.0, swing_axis_dir[2]], [1.0, 0.0, 0.0]);
    let len = if rope_len_m.is_finite() {
        rope_len_m.clamp(2.0, 12.0)
    } else {
        5.8
    };
    let amp = if max_angle_rad.is_finite() {
        max_angle_rad.clamp(0.15, 1.35)
    } else {
        ABILITY_WRECKING_MAX_ANGLE_RAD
    };
    let t = if time_secs.is_finite() {
        time_secs
    } else {
        0.0
    };
    let theta = amp * (t * TAU * ABILITY_WRECKING_SWING_HZ).sin();
    let (st, ct) = theta.sin_cos();
    [
        pivot[0] + axis[0] * (len * st),
        pivot[1] - len * ct,
        pivot[2] + axis[2] * (len * st),
    ]
}

/// Compute tangential swing velocity vector for `WreckingBallCrane` at `time_secs`, clamped safely.
pub fn compute_pendulum_wrecking_ball_vel(
    swing_axis_dir: [f32; 3],
    rope_len_m: f32,
    max_angle_rad: f32,
    time_secs: f32,
) -> [f32; 3] {
    let axis = normalize_or([swing_axis_dir[0], 0.0, swing_axis_dir[2]], [1.0, 0.0, 0.0]);
    let len = if rope_len_m.is_finite() {
        rope_len_m.clamp(2.0, 12.0)
    } else {
        5.8
    };
    let amp = if max_angle_rad.is_finite() {
        max_angle_rad.clamp(0.15, 1.35)
    } else {
        ABILITY_WRECKING_MAX_ANGLE_RAD
    };
    let t = if time_secs.is_finite() {
        time_secs
    } else {
        0.0
    };
    let omega = TAU * ABILITY_WRECKING_SWING_HZ;
    let phase = t * omega;
    let theta = amp * phase.sin();
    let theta_dot = amp * omega * phase.cos();
    let (st, ct) = theta.sin_cos();
    let raw = [
        axis[0] * (len * ct * theta_dot),
        len * st * theta_dot,
        axis[2] * (len * ct * theta_dot),
    ];
    clamp_vec3_len(raw, ABILITY_MAX_PROP_IMPULSE_MPS)
}

/// Compute rhythmic musical-staff levitation position for target `slot_index` in `MaestroBaton`.
pub fn compute_maestro_staff_slot(
    center_m: [f32; 3],
    forward_dir: [f32; 3],
    slot_index: usize,
    total_slots: usize,
    time_secs: f32,
) -> [f32; 3] {
    let center = sanitize_vec3(center_m);
    let fwd = normalize_or([forward_dir[0], 0.0, forward_dir[2]], [0.0, 0.0, 1.0]);
    let right = [-fwd[2], 0.0, fwd[0]];
    let t = if time_secs.is_finite() {
        time_secs
    } else {
        0.0
    };
    let count = total_slots.clamp(1, ABILITY_MAESTRO_MAX_TARGETS);
    let idx = slot_index % count;
    let centered = (idx as f32) - 0.5 * ((count - 1) as f32);
    let staff_line = (idx % 5) as f32;
    let wave = (t * 4.5 - (idx as f32) * 0.65).sin() * 0.65;
    let forward_dist = 4.5 + ((idx % 2) as f32) * 1.25;
    [
        center[0] + fwd[0] * forward_dist + right[0] * (centered * 1.15),
        center[1] + 2.2 + staff_line * 0.55 + wave,
        center[2] + fwd[2] * forward_dist + right[2] * (centered * 1.15),
    ]
}

/// Compute alternating blizzard updraft and swirling cross-wind velocity inside `ChaosSnowglobe`.
pub fn compute_snowglobe_blizzard_vel(
    center_m: [f32; 3],
    target_pos_m: [f32; 3],
    radius_m: f32,
    time_secs: f32,
) -> Option<[f32; 3]> {
    if !is_finite_vec3(center_m)
        || !is_finite_vec3(target_pos_m)
        || !radius_m.is_finite()
        || !time_secs.is_finite()
        || radius_m <= 0.0
    {
        return None;
    }
    let diff = sub(target_pos_m, center_m);
    let dist_sq = len_sq(diff);
    if dist_sq > radius_m * radius_m {
        return None;
    }
    let dist = dist_sq.sqrt();
    let horiz = [diff[0], 0.0, diff[2]];
    let hdist = len_sq(horiz).sqrt();
    let radial = if hdist > 0.05 {
        [horiz[0] / hdist, 0.0, horiz[2] / hdist]
    } else {
        [1.0, 0.0, 0.0]
    };
    let tangent = [radial[2], 0.0, -radial[0]];
    // Alternates swirl direction and vertical gust shake rhythmically like shaking a real snowglobe.
    let shake_sign = (time_secs * 2.8).sin();
    let updraft = ABILITY_SNOWGLOBE_UPDRAFT_MPS * (0.45 + 0.55 * (time_secs * 4.2).cos());
    let contain_pull = if dist > radius_m * 0.72 { -8.5 } else { -1.5 };
    let raw = [
        tangent[0] * (ABILITY_SNOWGLOBE_CROSSWIND_MPS * shake_sign) + radial[0] * contain_pull,
        updraft.clamp(-4.0, 12.0),
        tangent[2] * (ABILITY_SNOWGLOBE_CROSSWIND_MPS * shake_sign) + radial[2] * contain_pull,
    ];
    Some(clamp_vec3_len(raw, ABILITY_MAX_PROP_IMPULSE_MPS))
}

/// Compute orthogonal inward vacuum-tunnel implosion velocity for `RailCannonPack` along its 36 m
/// supersonic corridor, returning `None` for targets outside the corridor length or vacuum radius.
pub fn compute_rail_vacuum_pull_vel(
    origin_m: [f32; 3],
    rail_dir: [f32; 3],
    range_m: f32,
    vacuum_radius_m: f32,
    target_pos_m: [f32; 3],
    pull_mps: f32,
) -> Option<[f32; 3]> {
    if !is_finite_vec3(origin_m)
        || !is_finite_vec3(rail_dir)
        || !is_finite_vec3(target_pos_m)
        || !range_m.is_finite()
        || !vacuum_radius_m.is_finite()
        || !pull_mps.is_finite()
        || range_m <= 0.0
        || vacuum_radius_m <= 0.0
        || pull_mps <= 0.0
    {
        return None;
    }
    let dir = normalize_or(rail_dir, [0.0, 0.0, 1.0]);
    let rel = sub(target_pos_m, origin_m);
    let along = dot(rel, dir);
    if along < 0.0 || along > range_m {
        return None;
    }
    let closest = scale(dir, along);
    let perp = sub(rel, closest);
    let perp_sq = len_sq(perp);
    if perp_sq > vacuum_radius_m * vacuum_radius_m {
        return None;
    }
    let perp_dist = perp_sq.sqrt();
    let inward = if perp_dist > 0.08 {
        scale(perp, -perp_dist.recip())
    } else {
        [0.0, 1.0, 0.0]
    };
    let falloff = (1.0 - 0.45 * (perp_dist / vacuum_radius_m)).clamp(0.45, 1.0);
    let raw = [
        inward[0] * pull_mps * falloff + dir[0] * (pull_mps * 0.25),
        inward[1] * pull_mps * falloff + 6.5,
        inward[2] * pull_mps * falloff + dir[2] * (pull_mps * 0.25),
    ];
    Some(clamp_vec3_len(raw, ABILITY_MAX_PROP_IMPULSE_MPS))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics::tuning::FIXED_PHYSICS_DT_SECS;
    use crate::player::gear::abilities::{AbilityEffectKind, AbilityRuntimeState};
    use crate::player::gear::catalog::GearKind;

    #[test]
    fn pack4_early_toggles_expiry_transitions_and_ferret_motion_hooks_work() {
        let dt = FIXED_PHYSICS_DT_SECS;

        // 1. JugglerJesterCap: tap 1 orbits, tap 2 spikes early (0 chaos), natural expiry spikes once.
        let mut rt = AbilityRuntimeState::new();
        let act = rt
            .try_trigger(GearKind::JugglerJesterCap, [0.0; 3], [0.0, 0.0, 1.0])
            .expect("juggler scoop");
        assert!(matches!(
            act.effect,
            AbilityEffectKind::FigureEightOrbitSpike { .. }
        ));
        assert!(rt.can_toggle_early(GearKind::JugglerJesterCap));
        let spike = rt
            .try_trigger(GearKind::JugglerJesterCap, [0.0; 3], [0.0, 0.0, 1.0])
            .expect("juggler early spike");
        assert!(matches!(
            spike.effect,
            AbilityEffectKind::JugglerSpikeEarly { .. }
        ));
        assert_eq!(spike.chaos_points, 0);
        assert!(!rt.can_toggle_early(GearKind::JugglerJesterCap));
        let post_early = rt.step(dt, [0.0; 3], [0.0, 0.0, 1.0], true);
        assert!(!post_early.juggler_active);
        assert!(!post_early.juggler_just_spiked);

        let mut rt_nat = AbilityRuntimeState::new();
        rt_nat.try_trigger(GearKind::JugglerJesterCap, [0.0; 3], [0.0, 0.0, 1.0]);
        let mut spikes = 0_usize;
        for _ in 0..300 {
            if rt_nat
                .step(dt, [0.0; 3], [0.0, 0.0, 1.0], true)
                .juggler_just_spiked
            {
                spikes += 1;
            }
        }
        assert_eq!(spikes, 1);

        // 2. ZiplineSpoolPack: tap 1 anchors Post A, tap 2 spans Post B cleanly.
        let mut rt = AbilityRuntimeState::new();
        let post_a = rt
            .try_trigger(GearKind::ZiplineSpoolPack, [1.0, 2.0, 3.0], [0.0, 0.0, 1.0])
            .expect("zipline post A");
        assert!(matches!(
            post_a.effect,
            AbilityEffectKind::ZiplineAnchorPostA { .. }
        ));
        assert!(rt.zipline_post_a_active);
        assert_eq!(rt.zipline_post_a_pos_m, [1.0, 2.0, 3.0]);
        assert!(rt.can_toggle_early(GearKind::ZiplineSpoolPack));

        let post_b = rt
            .try_trigger(
                GearKind::ZiplineSpoolPack,
                [1.0, 2.0, 23.0],
                [0.0, 0.0, 1.0],
            )
            .expect("zipline post B");
        assert!(matches!(
            post_b.effect,
            AbilityEffectKind::ZiplineAnchorPostB {
                post_a_pos_m: [1.0, 2.0, 3.0],
                post_b_pos_m: [1.0, 2.0, 23.0],
                ..
            }
        ));
        assert_eq!(post_b.chaos_points, 0);
        assert!(!rt.zipline_post_a_active);
        assert!(
            rt.try_trigger(GearKind::ZiplineSpoolPack, [0.0; 3], [0.0, 0.0, 1.0])
                .is_none()
        );

        // 3. AnglerFishingRod: tap 1 casts bobber & marks fishing_hooked; tap 2 reels immediately.
        let mut rt = AbilityRuntimeState::new();
        let cast = rt
            .try_trigger(GearKind::AnglerFishingRod, [0.0; 3], [0.0, 0.0, 1.0])
            .expect("angler cast");
        assert!(matches!(
            cast.effect,
            AbilityEffectKind::AnglerCastBobber { .. }
        ));
        assert!(rt.fishing_hooked);
        assert!(rt.can_toggle_early(GearKind::AnglerFishingRod));
        let yank = rt
            .try_trigger(GearKind::AnglerFishingRod, [0.0; 3], [0.0, 0.0, 1.0])
            .expect("angler early yank");
        assert!(matches!(
            yank.effect,
            AbilityEffectKind::AnglerReelYankEarly { .. }
        ));
        assert!(!rt.fishing_hooked);

        // 4. MoleMinerHelmet, ChopperBeanie, CircusStiltPaws & MeteorCraterBoots motion hooks.
        let mut rt = AbilityRuntimeState::new();
        rt.try_trigger(GearKind::MoleMinerHelmet, [0.0; 3], [0.0, 0.0, 1.0]);
        rt.try_trigger(GearKind::ChopperBeanie, [0.0; 3], [0.0, 0.0, 1.0]);
        rt.try_trigger(GearKind::CircusStiltPaws, [0.0; 3], [0.0, 0.0, 1.0]);
        rt.try_trigger(GearKind::MeteorCraterBoots, [0.0; 3], [0.0, 0.0, 1.0]);
        let tick = rt.step(dt, [0.0; 3], [0.0, 0.0, 1.0], true);
        assert!(tick.mole_burrow_active);
        assert!(tick.heli_hover_active);
        assert!(tick.stilts_active);
        assert!(tick.meteor_hover_active);
        assert!(tick.active_speed_mult >= ABILITY_MOLE_SPEED_MULT - 1e-4);

        let mut mole_erupts = 0_usize;
        let mut meteor_dives = 0_usize;
        for _ in 0..240 {
            let out = rt.step(dt, [0.0; 3], [0.0, 0.0, 1.0], true);
            if out.mole_burrow_just_erupted {
                mole_erupts += 1;
            }
            if out.meteor_dive_just_triggered {
                meteor_dives += 1;
            }
        }
        assert_eq!(mole_erupts, 1);
        assert_eq!(meteor_dives, 1);

        // 5. Setter helpers sanitize NaN/negative inputs cleanly.
        rt.set_mole_burrow_secs(f32::NAN);
        assert_eq!(rt.mole_burrow_secs, 0.0);
        rt.set_heli_hover_secs(2.5);
        assert!((rt.heli_hover_secs - 2.5).abs() < 1e-6);
        rt.set_stilts_secs(3.0);
        assert!(rt.stilts_height_m() > 2.0);
        rt.set_meteor_hover_secs(0.8);
        assert!((rt.meteor_hover_secs - 0.8).abs() < 1e-6);
        rt.set_zipline_post_a(true, [4.0, 1.0, 8.0]);
        assert!(rt.zipline_post_a_active);
        assert_eq!(rt.zipline_post_a_pos_m, [4.0, 1.0, 8.0]);
        rt.set_fishing_hooked(true);
        assert!(rt.fishing_hooked);
    }

    #[test]
    fn pack4_spatial_and_physics_math_helpers_are_finite_and_clamped() {
        let bumpers = compute_pinball_bumper_offsets([0.0; 3], [0.0, 0.0, 1.0]);
        assert_eq!(bumpers.len(), ABILITY_PINBALL_BUMPER_COUNT);
        for b in &bumpers {
            assert!(is_finite_vec3(*b) && b[2] > 2.0);
        }

        let dominoes = compute_domino_arc_transforms([0.0; 3], [0.0, 0.0, 1.0]);
        assert_eq!(dominoes.len(), ABILITY_DOMINO_COUNT);
        for i in 1..ABILITY_DOMINO_COUNT {
            assert!(dominoes[i].0[2] > dominoes[i - 1].0[2]);
            assert!(dominoes[i].1.is_finite());
        }

        let jug0 = compute_juggler_figure8_pos([0.0; 3], [0.0, 0.0, 1.0], 0, 0.4);
        let jug1 = compute_juggler_figure8_pos([0.0; 3], [0.0, 0.0, 1.0], 1, 0.4);
        assert!(jug0[1] > 1.2 && jug1[1] > 1.2);
        assert!(len_sq(sub(jug0, jug1)).sqrt() > 0.3);

        let heli = compute_heli_hover_vel([0.0; 3], 1.0, [1.0, 0.0], 0.05);
        assert!(heli[1] > 0.5 && heli[0] > 0.5);
        assert!(len_sq(heli).sqrt() <= ABILITY_MAX_FERRET_SPEED_MPS + 1e-4);

        let mortars = compute_volcano_mortar_velocities([0.0, 0.0, 1.0]);
        assert_eq!(mortars.len(), ABILITY_VOLCANO_MORTAR_COUNT);
        for mv in &mortars {
            assert!(mv[1] > 12.0 && len_sq(*mv).sqrt() <= ABILITY_MAX_PROP_IMPULSE_MPS + 1e-4);
        }

        let inner = compute_saturn_ring_vel([0.0; 3], [3.5, 1.8, 0.0], false, 0.5);
        let outer = compute_saturn_ring_vel([0.0; 3], [7.0, 1.8, 0.0], true, 0.5);
        assert!(inner[2] * outer[2] < 0.0, "rings must counter-rotate");

        let seesaw = compute_seesaw_launch_vel(15.0);
        assert!(seesaw[1] >= 20.0 && seesaw[1] <= ABILITY_MAX_PROP_IMPULSE_MPS + 1e-4);

        let mid = compute_zipline_point([0.0, 5.0, 0.0], [0.0, 5.0, 30.0], 0.5, 35.0);
        assert!((mid[2] - 15.0).abs() < 1e-3 && mid[1] < 5.0);

        let b0 = compute_bouncy_castle_rebound_y(0, 12.5, 1.25);
        let b2 = compute_bouncy_castle_rebound_y(2, 12.5, 1.25);
        let b9 = compute_bouncy_castle_rebound_y(9, 12.5, 1.25);
        assert!(b2 > b0 && b9 <= ABILITY_MAX_PROP_IMPULSE_MPS + 1e-4);

        let sand = compute_quicksand_vortex_vel([0.0; 3], [4.0, 0.5, 0.0], 6.0, 8.5, 7.5)
            .expect("inside quicksand");
        assert!(sand[0] < 0.0 && sand[1] < 0.0);
        assert!(compute_quicksand_vortex_vel([0.0; 3], [9.0, 0.0, 0.0], 6.0, 8.5, 7.5).is_none());

        let s0 = compute_velcro_stack_slot([0.0; 3], 0, 1.0);
        let s5 = compute_velcro_stack_slot([0.0; 3], 5, 1.0);
        assert!(s5[1] > s0[1] + 4.5);

        let (apex_pos, apex_tan) = compute_coaster_loop_pose([0.0; 3], [0.0, 0.0, 1.0], 3.5, 0.5);
        assert!((apex_pos[1] - 7.0).abs() < 1e-3);
        assert!(
            apex_tan[2] < -0.95,
            "loop apex must travel inverted backward"
        );

        assert!((compute_stilts_height_m(0.0, 6.0) - 0.0).abs() < 1e-6);
        assert!((compute_stilts_height_m(3.0, 6.0) - ABILITY_STILTS_HEIGHT_M).abs() < 1e-4);

        let wb_pos =
            compute_pendulum_wrecking_ball_pos([0.0, 7.0, 0.0], [1.0, 0.0, 0.0], 5.8, 0.88, 0.5);
        let wb_vel = compute_pendulum_wrecking_ball_vel([1.0, 0.0, 0.0], 5.8, 0.88, 0.0);
        assert!(is_finite_vec3(wb_pos) && wb_pos[1] < 7.0);
        assert!(
            wb_vel[0].abs() > 4.0 && len_sq(wb_vel).sqrt() <= ABILITY_MAX_PROP_IMPULSE_MPS + 1e-4
        );

        let note0 = compute_maestro_staff_slot([0.0; 3], [0.0, 0.0, 1.0], 0, 10, 0.5);
        let note9 = compute_maestro_staff_slot([0.0; 3], [0.0, 0.0, 1.0], 9, 10, 0.5);
        assert!(note0[1] > 1.5 && note9[1] > 1.5);
        assert!((note9[0] - note0[0]).abs() > 5.0);

        let snow = compute_snowglobe_blizzard_vel([0.0; 3], [4.0, 1.0, 0.0], 13.0, 0.4)
            .expect("inside snowglobe");
        assert!(len_sq(snow).sqrt() <= ABILITY_MAX_PROP_IMPULSE_MPS + 1e-4);
        assert!(compute_snowglobe_blizzard_vel([0.0; 3], [20.0, 0.0, 0.0], 13.0, 0.4).is_none());

        let rail = compute_rail_vacuum_pull_vel(
            [0.0; 3],
            [0.0, 0.0, 1.0],
            36.0,
            7.0,
            [4.0, 0.0, 12.0],
            24.0,
        )
        .expect("inside vacuum tunnel");
        assert!(
            rail[0] < -5.0,
            "vacuum implosion must suck target inward toward rail line"
        );
        assert!(
            compute_rail_vacuum_pull_vel(
                [0.0; 3],
                [0.0, 0.0, 1.0],
                36.0,
                7.0,
                [12.0, 0.0, 12.0],
                24.0
            )
            .is_none()
        );
    }
}
