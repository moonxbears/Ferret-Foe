//! Pure-Rust (Godot-free) tuning constants, clamped 60 Hz physics math helpers, and unit tests
//! for Pack 3 wearables (indices `50..100`: `NanoNoodleHelmet` through `EndlessReceipt`).
//!
//! All constants carry explicit SI unit suffixes (`_M`, `_MPS`, `_MPS2`, `_SECS`, `_DEG`)
//! and every spatial/velocity helper is NaN-safe, zero-allocation, and velocity-clamped against
//! the canonical ability ceilings in [`super::abilities`].

use crate::physics::tuning::clamp_vec3_len;
use crate::player::gear::abilities::{
    ABILITY_MAX_FERRET_SPEED_MPS, ABILITY_MAX_PROP_IMPULSE_MPS, dot, is_finite_vec3, len_sq,
    normalize_or, sanitize_vec3, scale, sub,
};
use std::f32::consts::TAU;

// ---------------------------------------------------------------------------
// Pack 3 canonical tuning constants (SI units)
// ---------------------------------------------------------------------------

// --- Head (50..60) ---

/// Active tiny-scale duration of `NanoNoodleHelmet` (`Sub-Atomic Shrink`).
pub const ABILITY_NANO_NOODLE_DURATION_SECS: f32 = 7.0;
/// Target shrunken scale factor for `NanoNoodleHelmet`.
pub const ABILITY_NANO_NOODLE_MIN_SCALE: f32 = 0.35;
/// Smooth ease-in and ease-out ramp duration for `NanoNoodleHelmet` scaling.
pub const ABILITY_NANO_NOODLE_EASE_SECS: f32 = 0.40;
/// Nimble locomotion speed multiplier while tiny in `NanoNoodleHelmet`.
pub const ABILITY_NANO_NOODLE_SPEED_MULT: f32 = 1.30;
/// Activation compression-pop shockwave radius for `NanoNoodleHelmet`.
pub const ABILITY_NANO_NOODLE_BURST_RADIUS_M: f32 = 5.5;
/// Full-sized punch impulse speed emitted on `NanoNoodleHelmet` activation.
pub const ABILITY_NANO_NOODLE_BURST_POWER_MPS: f32 = 22.0;

/// Active clone duration of `ShadowDookHeadband` (`Multi-Fuzz Clone Jutsu`).
pub const ABILITY_SHADOW_CLONES_DURATION_SECS: f32 = 6.5;
/// Number of mirroring shadow-clone ferrets spawned by `ShadowDookHeadband`.
pub const ABILITY_SHADOW_CLONE_COUNT: usize = 4;
/// Dogpile collision radius around each shadow clone.
pub const ABILITY_SHADOW_CLONE_BUMP_RADIUS_M: f32 = 1.65;
/// Knockback impulse speed dealt when a shadow clone tackles a prop or NPC.
pub const ABILITY_SHADOW_CLONE_BUMP_POWER_MPS: f32 = 17.5;

/// Active lightning visual arc window of `TeslaStaticHelmet` (`Mega-Static Discharge`).
pub const ABILITY_TESLA_ARC_SECS: f32 = 0.55;
/// Maximum chain-lightning reach for `TeslaStaticHelmet`.
pub const ABILITY_TESLA_RANGE_M: f32 = 14.0;
/// Maximum targets chained by one `TeslaStaticHelmet` discharge.
pub const ABILITY_TESLA_MAX_TARGETS: usize = 8;
/// Electro-twitch ragdoll launch speed per shocked target.
pub const ABILITY_TESLA_JOLT_POWER_MPS: f32 = 21.0;

/// Active poultry stampede duration of `RoosterCrown` (`Cock-a-Doodle Stampede`).
pub const ABILITY_ROOSTER_DURATION_SECS: f32 = 5.0;
/// Number of physics chickens unleashed per `RoosterCrown` crow.
pub const ABILITY_ROOSTER_CHICKEN_COUNT: usize = 7;
/// Forward stampede run speed of summoned `RoosterCrown` chickens.
pub const ABILITY_ROOSTER_RUN_SPEED_MPS: f32 = 15.5;
/// Prop/NPC body-check impulse speed per stampeding chicken.
pub const ABILITY_ROOSTER_BUMP_POWER_MPS: f32 = 18.5;

/// Number of giant bouncing candies spilled by `PinataSombrero` (`Candy Scramble Burst`).
pub const ABILITY_PINATA_CANDY_COUNT: usize = 18;
/// Scatter ring radius around the ferret for spilled `PinataSombrero` candies.
pub const ABILITY_PINATA_SCATTER_RADIUS_M: f32 = 5.5;
/// NPC rugby-pileup attraction radius around spilled `PinataSombrero` candies.
pub const ABILITY_PINATA_ATTRACT_RADIUS_M: f32 = 15.0;
/// Duration nearby NPCs scramble into a pileup for `PinataSombrero` candy.
pub const ABILITY_PINATA_SCRAMBLE_DURATION_SECS: f32 = 5.0;

/// Active train-coupling duration of `ConductorCap` (`Conga Express Coupling`).
pub const ABILITY_CONGA_DURATION_SECS: f32 = 5.5;
/// Maximum props or NPCs coupled behind the ferret during `ConductorCap`.
pub const ABILITY_CONGA_MAX_COUPLED: usize = 5;
/// Initial acquisition radius around the ferret for `ConductorCap`.
pub const ABILITY_CONGA_COUPLE_RADIUS_M: f32 = 9.5;
/// Trail spacing between coupled cars behind the ferret.
pub const ABILITY_CONGA_CAR_SPACING_M: f32 = 1.65;
/// Whip-crack release fling speed when `ConductorCap` uncouples.
pub const ABILITY_CONGA_WHIP_POWER_MPS: f32 = 22.0;

/// Active bee-chase duration of `BeehiveWig` (`Honey-Tag Bee Chase`).
pub const ABILITY_BEEHIVE_DURATION_SECS: f32 = 5.0;
/// Forward honey-glob cast range for `BeehiveWig`.
pub const ABILITY_BEEHIVE_CAST_RANGE_M: f32 = 16.0;
/// Angry cartoon bee swarm panic radius around the honeyed target.
pub const ABILITY_BEEHIVE_SWARM_RADIUS_M: f32 = 5.5;
/// Flailing pinball impulse speed dealt by `BeehiveWig`'s chasing bees.
pub const ABILITY_BEEHIVE_PANIC_POWER_MPS: f32 = 18.0;

/// Active dead-zone duration of `WifiRouterCrown` (`Buffering Dead-Zone`).
pub const ABILITY_WIFI_DURATION_SECS: f32 = 5.0;
/// Signal-cut blind-spin crowd radius of `WifiRouterCrown`.
pub const ABILITY_WIFI_RADIUS_M: f32 = 12.0;

/// Active UFO hover & tractor-beam duration of `TinfoilHat` (`Abduction Hotline`).
pub const ABILITY_UFO_DURATION_SECS: f32 = 3.2;
/// Tractor-beam capture radius beneath the mini UFO.
pub const ABILITY_UFO_RADIUS_M: f32 = 8.5;
/// Maximum NPCs or props slurped into the `TinfoilHat` tractor beam.
pub const ABILITY_UFO_MAX_TARGETS: usize = 4;
/// Hover altitude of the mini UFO above the ferret origin.
pub const ABILITY_UFO_HOVER_HEIGHT_M: f32 = 6.5;
/// Outward spinning release speed when the UFO drops abducted targets.
pub const ABILITY_UFO_DROP_SPIN_POWER_MPS: f32 = 19.5;

/// Traffic-gridlock whistle radius of `TrafficWardenCap` (`All-Way Gridlock`).
pub const ABILITY_TRAFFIC_WARDEN_RADIUS_M: f32 = 16.0;
/// Emergency-brake accordion lurch impulse speed of `TrafficWardenCap`.
pub const ABILITY_TRAFFIC_WARDEN_SHOCK_POWER_MPS: f32 = 20.0;

// --- Face (60..70) ---

/// Entanglement reticle beam range for `QuantumSwapShades` (`Momentum-Transfer Swap`).
pub const ABILITY_QUANTUM_SWAP_RANGE_M: f32 = 35.0;
/// Target-lock cone half-angle in degrees for `QuantumSwapShades`.
pub const ABILITY_QUANTUM_SWAP_HALF_ANGLE_DEG: f32 = 22.0;
/// Arrival/departure flash shockwave radius on `QuantumSwapShades` swap.
pub const ABILITY_QUANTUM_SWAP_BURST_RADIUS_M: f32 = 5.0;
/// Arrival/departure flash impulse speed on `QuantumSwapShades` swap.
pub const ABILITY_QUANTUM_SWAP_BURST_POWER_MPS: f32 = 16.0;

/// Active intangible ghost-walk duration of `PhaseShiftVisor` (`Quantum Phase-Walk`).
pub const ABILITY_PHASE_SHIFT_DURATION_SECS: f32 = 3.8;
/// Locomotion speed multiplier while phasing with `PhaseShiftVisor`.
pub const ABILITY_PHASE_SHIFT_SPEED_MULT: f32 = 1.35;
/// Re-solidification matter-displacement pop radius when `PhaseShiftVisor` ends.
pub const ABILITY_PHASE_SHIFT_POP_RADIUS_M: f32 = 7.0;
/// Re-solidification matter-displacement pop speed when `PhaseShiftVisor` ends.
pub const ABILITY_PHASE_SHIFT_POP_POWER_MPS: f32 = 24.0;

/// Active rapid-fire duration of `WatermelonSmile` (`Rapid-Fire Pip Gatling`).
pub const ABILITY_PIP_GATLING_DURATION_SECS: f32 = 2.0;
/// Total glossy black seeds fired across one `WatermelonSmile` volley.
pub const ABILITY_PIP_GATLING_TOTAL_SEEDS: usize = 24;
/// Forward flight speed of each machine-gun watermelon seed.
pub const ABILITY_PIP_GATLING_SPEED_MPS: f32 = 28.0;
/// Effective juggling range of `WatermelonSmile` seeds.
pub const ABILITY_PIP_GATLING_RANGE_M: f32 = 18.0;
/// Crisp juggling micro-impulse speed per watermelon seed impact.
pub const ABILITY_PIP_GATLING_IMPULSE_MPS: f32 = 11.5;

/// Active unroll lance window of `PartyKazooMask` (`Telescoping Kazoo Poke`).
pub const ABILITY_KAZOO_DURATION_SECS: f32 = 0.45;
/// Forward telescoping reach of `PartyKazooMask`'s unfurling paper horn.
pub const ABILITY_KAZOO_RANGE_M: f32 = 6.5;
/// Cylinder poke radius of `PartyKazooMask`.
pub const ABILITY_KAZOO_RADIUS_M: f32 = 1.10;
/// Tickle-poke flop impulse speed of `PartyKazooMask`.
pub const ABILITY_KAZOO_POKE_POWER_MPS: f32 = 17.0;

/// Active tether whip window of `FrogTongueSnout` (`Sticky Frog-Tongue Lash`).
pub const ABILITY_FROG_TONGUE_DURATION_SECS: f32 = 1.4;
/// Sticky tongue lash reach of `FrogTongueSnout`.
pub const ABILITY_FROG_TONGUE_RANGE_M: f32 = 16.0;
/// Yank pull speed along `FrogTongueSnout`'s sticky lash.
pub const ABILITY_FROG_TONGUE_PULL_SPEED_MPS: f32 = 23.0;
/// Sideways whip-swing fling speed of `FrogTongueSnout`.
pub const ABILITY_FROG_TONGUE_WHIP_POWER_MPS: f32 = 22.0;

/// Number of giant meatballs launched per `SpaghettiMustache` activation.
pub const ABILITY_MEATBALL_COUNT: usize = 3;
/// Diameter of each giant rolling `SpaghettiMustache` meatball (`1.2 m` -> `0.6 m` radius).
pub const ABILITY_MEATBALL_RADIUS_M: f32 = 0.60;
/// Forward launch speed of each rolling `SpaghettiMustache` meatball.
pub const ABILITY_MEATBALL_LAUNCH_SPEED_MPS: f32 = 17.5;
/// World lifetime of each rolling `SpaghettiMustache` meatball.
pub const ABILITY_MEATBALL_LIFETIME_SECS: f32 = 8.0;
/// Crowd bowling knockback speed dealt by a rolling meatball.
pub const ABILITY_MEATBALL_KNOCKBACK_POWER_MPS: f32 = 21.0;

/// Active haunting duration of `BedsheetGhostMask` (`Budget Poltergeist`).
pub const ABILITY_POLTERGEIST_DURATION_SECS: f32 = 5.5;
/// Haunting radius around the ferret for `BedsheetGhostMask`.
pub const ABILITY_POLTERGEIST_RADIUS_M: f32 = 14.0;
/// Maximum inanimate props haunted simultaneously by `BedsheetGhostMask`.
pub const ABILITY_POLTERGEIST_MAX_HAUNTED: usize = 6;

/// Crowd nap duration before the alarm rings for `SnoozeSleepMask` (`Five-More-Minutes Alarm`).
pub const ABILITY_SNOOZE_NAP_DURATION_SECS: f32 = 3.5;
/// Lullaby radius around the ferret for `SnoozeSleepMask`.
pub const ABILITY_SNOOZE_RADIUS_M: f32 = 11.5;
/// Synchronized vertical launch speed when `SnoozeSleepMask`'s twin bells ring.
pub const ABILITY_SNOOZE_ALARM_LAUNCH_Y_MPS: f32 = 18.5;

/// Selfie-statue freeze duration of `RingLightShades` (`Viral Freeze-Frame`).
pub const ABILITY_RING_LIGHT_DURATION_SECS: f32 = 4.5;
/// Flash cone reach of `RingLightShades`.
pub const ABILITY_RING_LIGHT_RANGE_M: f32 = 13.0;
/// Flash cone half-angle in degrees for `RingLightShades`.
pub const ABILITY_RING_LIGHT_HALF_ANGLE_DEG: f32 = 38.0;

/// Number of neon-orange fine tickets fired by `HoaReadingGlasses` (`Violation Citation Volley`).
pub const ABILITY_HOA_TICKET_COUNT: usize = 6;
/// Effective firing range of `HoaReadingGlasses` fine tickets.
pub const ABILITY_HOA_RANGE_M: f32 = 18.0;
/// Forward launch speed of each heavy `HoaReadingGlasses` citation ticket.
pub const ABILITY_HOA_TICKET_SPEED_MPS: f32 = 26.0;
/// Heavy dead-weight downward/forward impulse per `HoaReadingGlasses` ticket hit.
pub const ABILITY_HOA_WEIGHT_IMPULSE_MPS: f32 = 16.5;

// --- Back (70..80) ---

/// Trail rewind lookback window of `RecallLoopThruster` (`Ghost-Trail Rewind`).
pub const ABILITY_RECALL_REWIND_SECS: f32 = 3.5;
/// Exploding temporal-echo decoy blast radius left at the departure spot.
pub const ABILITY_RECALL_DECOY_RADIUS_M: f32 = 7.5;
/// Exploding temporal-echo decoy impulse speed.
pub const ABILITY_RECALL_DECOY_POWER_MPS: f32 = 22.0;

/// Maximum anchor-and-stretch hold duration of `ElasticNoodleRig` (`Slingshot Noodle Snap`).
pub const ABILITY_ELASTIC_DURATION_SECS: f32 = 2.8;
/// Maximum elastic torso stretch radius from `elastic_anchor_pos_m`.
pub const ABILITY_ELASTIC_MAX_STRETCH_M: f32 = 10.0;
/// Peak slingshot launch speed when `ElasticNoodleRig` snaps.
pub const ABILITY_ELASTIC_SNAP_POWER_MPS: f32 = 30.0;

/// Forward placement distance ahead of the ferret for `JumpPadDispenser`.
pub const ABILITY_JUMP_PAD_PLACE_DIST_M: f32 = 2.6;
/// Trigger bounce radius of each deployed hexagonal jump pad.
pub const ABILITY_JUMP_PAD_RADIUS_M: f32 = 1.65;
/// Upward catapult velocity imparted by a deployed jump pad.
pub const ABILITY_JUMP_PAD_LAUNCH_Y_MPS: f32 = 20.5;
/// Forward catapult velocity imparted along the pad's facing chevron.
pub const ABILITY_JUMP_PAD_LAUNCH_FWD_MPS: f32 = 11.0;
/// Maximum simultaneous live stunt pads deployed by `JumpPadDispenser`.
pub const ABILITY_JUMP_PAD_MAX_LIVE: usize = 4;
/// World persistence lifetime of each deployed stunt jump pad.
pub const ABILITY_JUMP_PAD_LIFETIME_SECS: f32 = 18.0;

/// Inhale window duration before auto-belch for `PocketVoidPack` (`Void Inhale & Belch`).
pub const ABILITY_POCKET_VOID_DURATION_SECS: f32 = 3.5;
/// Suction inhale radius of `PocketVoidPack`.
pub const ABILITY_POCKET_VOID_INHALE_RADIUS_M: f32 = 10.5;
/// Maximum props/chickens stored inside `PocketVoidPack` pocket-space.
pub const ABILITY_POCKET_VOID_MAX_STORED: usize = 10;
/// Forward supernova-belch launch speed for stored `PocketVoidPack` clutter.
pub const ABILITY_POCKET_VOID_BELCH_SPEED_MPS: f32 = 28.0;

/// Continuous kernel-spray duration of `PopcornKettlePack` (`Buttered Popcorn Barrage`).
pub const ABILITY_POPCORN_DURATION_SECS: f32 = 3.5;
/// Total kernels sprayed across one `PopcornKettlePack` barrage.
pub const ABILITY_POPCORN_KERNEL_COUNT: usize = 25;
/// Popping shockwave radius around each bursting giant popcorn puff.
pub const ABILITY_POPCORN_POP_RADIUS_M: f32 = 3.2;
/// Upward hot-skillet bounce impulse speed per popping popcorn puff.
pub const ABILITY_POPCORN_POP_POWER_MPS: f32 = 16.5;

/// Active inflatable flail duration of `TubeManPack` (`Wacky Car-Lot Flail`).
pub const ABILITY_TUBE_MAN_DURATION_SECS: f32 = 4.5;
/// Sweeping 360-degree noodle-arm swat reach of `TubeManPack`.
pub const ABILITY_TUBE_MAN_ARM_REACH_M: f32 = 4.5;
/// Swatting knockback speed dealt by `TubeManPack`'s flailing noodle arms.
pub const ABILITY_TUBE_MAN_SWAT_POWER_MPS: f32 = 21.0;

/// Active tactile pop-armor duration of `BubbleWrapCape` (`Tactile Pop-Armor`).
pub const ABILITY_BUBBLE_WRAP_DURATION_SECS: f32 = 5.0;
/// Shockwave pop radius on each bubble-wrap detonation.
pub const ABILITY_BUBBLE_WRAP_POP_RADIUS_M: f32 = 5.5;
/// Shockwave bounce speed on each bubble-wrap detonation.
pub const ABILITY_BUBBLE_WRAP_POP_POWER_MPS: f32 = 18.5;
/// Number of oversized armor bubbles on `BubbleWrapCape`.
pub const ABILITY_BUBBLE_WRAP_MAX_POPS: usize = 12;

/// Active overcaffeinated rush duration of `EspressoIvPack` (`Triple-Shot Overcaffeinate`).
pub const ABILITY_ESPRESSO_DURATION_SECS: f32 = 4.5;
/// Player locomotion speed multiplier during `EspressoIvPack` (`1.9x` per spec).
pub const ABILITY_ESPRESSO_SPEED_MULT: f32 = 1.90;
/// Crowd jitter-hiss radius of `EspressoIvPack`.
pub const ABILITY_ESPRESSO_CROWD_RADIUS_M: f32 = 10.5;

/// Heist surge forward speed of `SockThiefCape` (`Barefoot Shoe-Heist`).
pub const ABILITY_SOCK_THIEF_DASH_SPEED_MPS: f32 = 22.0;
/// Clutter vacuum radius during `SockThiefCape`'s heist surge.
pub const ABILITY_SOCK_THIEF_VACUUM_RADIUS_M: f32 = 6.5;
/// Laundry sock-pile trip trap radius dumped by `SockThiefCape`.
pub const ABILITY_SOCK_THIEF_TRAP_RADIUS_M: f32 = 4.5;
/// Tangle-topple impulse speed dealt by `SockThiefCape`'s sock trap.
pub const ABILITY_SOCK_THIEF_TRAP_POWER_MPS: f32 = 17.5;

/// Active VIP queue barrier duration of `VelvetRopeBelt` (`Instant Queue Barrier`).
pub const ABILITY_VELVET_ROPE_DURATION_SECS: f32 = 5.5;
/// Span width between the two brass stanchion posts of `VelvetRopeBelt`.
pub const ABILITY_VELVET_ROPE_WIDTH_M: f32 = 5.0;
/// Radius within which nearby NPCs line up neatly behind `VelvetRopeBelt`.
pub const ABILITY_VELVET_ROPE_ATTRACT_RADIUS_M: f32 = 14.0;
/// Maximum simultaneous live VIP queue barriers deployed by `VelvetRopeBelt`.
pub const ABILITY_VELVET_ROPE_MAX_LIVE: usize = 2;
/// Queue spacing between lined-up NPCs behind the velvet rope.
pub const ABILITY_VELVET_ROPE_QUEUE_SPACING_M: f32 = 1.35;

// --- Paws (80..90) ---

/// Active wall-surge duration of `MagClingWalkers` (`Magnetic Wall-Surge`).
pub const ABILITY_MAG_CLING_DURATION_SECS: f32 = 4.5;
/// Locomotion speed multiplier during `MagClingWalkers`.
pub const ABILITY_MAG_CLING_SPEED_MULT: f32 = 1.35;
/// Vertical wall-climb surge speed when pressing into a steep wall during `MagClingWalkers`.
pub const ABILITY_MAG_CLING_CLIMB_SPEED_MPS: f32 = 14.5;
/// High-leap activation boost of `MagClingWalkers`.
pub const ABILITY_MAG_CLING_LEAP_Y_MPS: f32 = 15.5;
/// Loose metal clutter tug radius around `MagClingWalkers`.
pub const ABILITY_MAG_CLING_TUG_RADIUS_M: f32 = 6.0;

/// Active sideways gravity tilt duration of `HorizonFlipperPaws` (`Sideways Gravity Bubble`).
pub const ABILITY_HORIZON_FLIP_DURATION_SECS: f32 = 4.0;
/// Sideways gravity bubble radius of `HorizonFlipperPaws`.
pub const ABILITY_HORIZON_FLIP_RADIUS_M: f32 = 10.5;
/// Sideways gravitational acceleration magnitude inside `HorizonFlipperPaws`'s bubble.
pub const ABILITY_HORIZON_FLIP_ACCEL_MPS2: f32 = 19.6;

/// Active slick-lane duration of `ZeroFrictionBooties` (`Frictionless Slick Lane`).
pub const ABILITY_SLICK_LANE_DURATION_SECS: f32 = 5.0;
/// Low-friction gliding speed multiplier during `ZeroFrictionBooties`.
pub const ABILITY_SLICK_LANE_SPEED_MULT: f32 = 1.55;
/// Total painted slick trail reach of `ZeroFrictionBooties`.
pub const ABILITY_SLICK_LANE_LENGTH_M: f32 = 12.0;
/// Half-width / slip capture radius of `ZeroFrictionBooties`'s slick lane.
pub const ABILITY_SLICK_LANE_RADIUS_M: f32 = 4.2;
/// Hydroplaning slip impulse speed imparted to props & NPCs on the slick lane.
pub const ABILITY_SLICK_LANE_SLIDE_POWER_MPS: f32 = 17.0;

/// Active light-cycle emission duration of `HardLightPaws` (`Light-Cycle Ribbon Wall`).
pub const ABILITY_HARD_LIGHT_DURATION_SECS: f32 = 4.0;
/// Locomotion speed multiplier during `HardLightPaws`.
pub const ABILITY_HARD_LIGHT_SPEED_MULT: f32 = 1.60;
/// Solid neon ribbon wall height for `HardLightPaws`.
pub const ABILITY_HARD_LIGHT_WALL_HEIGHT_M: f32 = 1.45;
/// Maximum simultaneous glowing ribbon segments placed by `HardLightPaws`.
pub const ABILITY_HARD_LIGHT_MAX_SEGMENTS: usize = 8;
/// Persistence lifetime of each solid hard-light ribbon segment.
pub const ABILITY_HARD_LIGHT_SEGMENT_LIFETIME_SECS: f32 = 6.0;

/// Active belly-skim duration of `SharkChompSlippers` (`Dorsal Fin Skim & Chomp`).
pub const ABILITY_SHARK_SKIM_DURATION_SECS: f32 = 2.0;
/// Locomotion speed multiplier during `SharkChompSlippers`.
pub const ABILITY_SHARK_SKIM_SPEED_MULT: f32 = 1.75;
/// Forward dorsal-fin skim burst speed of `SharkChompSlippers`.
pub const ABILITY_SHARK_SKIM_SPEED_MPS: f32 = 23.0;
/// Ankle-chomp lunge hit radius around the ferret during `SharkChompSlippers`.
pub const ABILITY_SHARK_CHOMP_RADIUS_M: f32 = 3.0;
/// Sideways shake-fling impulse speed on `SharkChompSlippers` ankle chomp.
pub const ABILITY_SHARK_CHOMP_POWER_MPS: f32 = 22.0;

/// Spring ambush uppercut blast radius of `JackInBoxClogs` (`Musical Ambush Uppercut`).
pub const ABILITY_JACK_BOX_RADIUS_M: f32 = 7.5;
/// Skyward uppercut velocity imparted to nearby props & NPCs by `JackInBoxClogs`.
pub const ABILITY_JACK_BOX_UPPERCUT_Y_MPS: f32 = 21.0;
/// Outward scatter velocity imparted by `JackInBoxClogs`.
pub const ABILITY_JACK_BOX_OUTWARD_POWER_MPS: f32 = 12.0;
/// Upward spring-pop velocity imparted to the player ferret by `JackInBoxClogs`.
pub const ABILITY_JACK_BOX_FERRET_LAUNCH_Y_MPS: f32 = 16.5;

/// Pancake-press flattening stomp radius of `WaffleIronStompers` (`Pancake-Press Flatten`).
pub const ABILITY_WAFFLE_RADIUS_M: f32 = 6.5;
/// Duration struck props & NPCs remain squashed 2D by `WaffleIronStompers`.
pub const ABILITY_WAFFLE_FLATTEN_DURATION_SECS: f32 = 4.5;
/// Forward throw speed of the steaming golden waffle frisbee popped by `WaffleIronStompers`.
pub const ABILITY_WAFFLE_DISC_SPEED_MPS: f32 = 25.0;
/// Knockback impulse speed dealt by the flying golden waffle frisbee.
pub const ABILITY_WAFFLE_DISC_POWER_MPS: f32 = 20.0;

/// Forward mowed-stripe push cone reach of `DadSocksSandals` (`Lawn-Pride Power Stride`).
pub const ABILITY_DAD_SANDALS_RANGE_M: f32 = 10.5;
/// Forward mowed-stripe push cone half-angle in degrees for `DadSocksSandals`.
pub const ABILITY_DAD_SANDALS_HALF_ANGLE_DEG: f32 = 38.0;
/// Clutter-mowing launch impulse speed of `DadSocksSandals`.
pub const ABILITY_DAD_SANDALS_MOW_POWER_MPS: f32 = 20.0;
/// Radial dad-joke cringe recoil radius around the ferret for `DadSocksSandals`.
pub const ABILITY_DAD_SANDALS_CRINGE_RADIUS_M: f32 = 9.0;
/// Backward cringe-stumble impulse speed for `DadSocksSandals`.
pub const ABILITY_DAD_SANDALS_CRINGE_POWER_MPS: f32 = 16.5;

/// Number of concrete puddles stomped per `WetCementBoots` activation.
pub const ABILITY_CEMENT_PUDDLE_COUNT: usize = 3;
/// Maximum simultaneous wet concrete puddles active in the world.
pub const ABILITY_CEMENT_MAX_LIVE: usize = 6;
/// Ankle-lock capture radius of each `WetCementBoots` concrete puddle.
pub const ABILITY_CEMENT_PUDDLE_RADIUS_M: f32 = 2.25;
/// Ankle-lock duration before concrete-shoed NPCs timber-fall cleanly.
pub const ABILITY_CEMENT_LOCK_DURATION_SECS: f32 = 5.5;

/// Active back-kick excavation duration of `DiggingPaws` (`Frenzied Ferret Excavation`).
pub const ABILITY_DIGGING_DURATION_SECS: f32 = 2.2;
/// Forward backhoe scoot speed multiplier during `DiggingPaws`.
pub const ABILITY_DIGGING_SPEED_MULT: f32 = 1.30;
/// Rearward launch speed of kicked dirt clods & surprise buried junk.
pub const ABILITY_DIGGING_CLOD_SPEED_MPS: f32 = 20.0;
/// Hit scatter radius of kicked dirt clods behind the ferret.
pub const ABILITY_DIGGING_CLOD_RADIUS_M: f32 = 7.5;
/// Knockback speed dealt to chasing crowds struck by `DiggingPaws` clods.
pub const ABILITY_DIGGING_CLOD_POWER_MPS: f32 = 19.0;

// --- Hand (90..100) ---

/// Maximum auto-ricochet target bounces per `BoomerangDisc` (`6-Bounce Ricochet Throw`).
pub const ABILITY_BOOMERANG_MAX_BOUNCES: usize = 6;
/// Flight speed of the star-spangled `BoomerangDisc` saucer.
pub const ABILITY_BOOMERANG_SPEED_MPS: f32 = 30.0;
/// Auto-ricochet search radius for the next target after each `BoomerangDisc` clang.
pub const ABILITY_BOOMERANG_CHAIN_RADIUS_M: f32 = 13.0;
/// Knockback impulse speed dealt on each `BoomerangDisc` ricochet hit.
pub const ABILITY_BOOMERANG_HIT_POWER_MPS: f32 = 21.0;

/// Acquisition reach of `HyperWinchCoupler` (`Dual-Object Energy Winch`).
pub const ABILITY_WINCH_RANGE_M: f32 = 20.0;
/// Maximum separation distance between the two coupled targets for `HyperWinchCoupler`.
pub const ABILITY_WINCH_MAX_PAIR_DIST_M: f32 = 16.0;
/// Plasma-bungee reel speed slamming the two coupled objects together.
pub const ABILITY_WINCH_PULL_SPEED_MPS: f32 = 24.0;
/// Active plasma-winch tether duration of `HyperWinchCoupler`.
pub const ABILITY_WINCH_DURATION_SECS: f32 = 2.4;

/// Target tie-up reach of `HeliumBalloonBunch` (`Buoyancy Tie-Up`).
pub const ABILITY_HELIUM_RANGE_M: f32 = 10.0;
/// Maximum stackable helium balloons on a single prop or NPC.
pub const ABILITY_HELIUM_MAX_BALLOONS: u8 = 5;
/// Buoyant float duration before tied helium balloons pop.
pub const ABILITY_HELIUM_DURATION_SECS: f32 = 9.0;
/// Additional upward buoyancy acceleration per stacked helium balloon.
pub const ABILITY_HELIUM_LIFT_PER_BALLOON_MPS2: f32 = 3.2;

/// Effective throw range of `CustardPiePlatter` (`Whipped-Cream Bullseye`).
pub const ABILITY_PIE_RANGE_M: f32 = 18.0;
/// Arced launch speed of the thrown custard pie.
pub const ABILITY_PIE_SPEED_MPS: f32 = 22.0;
/// Whipped-cream splat radius on pie impact.
pub const ABILITY_PIE_SPLAT_RADIUS_M: f32 = 3.2;
/// Blind stumble duration for cream-faced NPCs.
pub const ABILITY_PIE_BLIND_DURATION_SECS: f32 = 4.0;

/// Slap reach of `RubberChicken` (`Contagious Squawk-Bounce`).
pub const ABILITY_RUBBER_CHICKEN_RANGE_M: f32 = 8.0;
/// Slap capture radius around `RubberChicken`'s target zone.
pub const ABILITY_RUBBER_CHICKEN_RADIUS_M: f32 = 3.5;
/// Duration struck props & NPCs retain high-bounce pinball squawk physics.
pub const ABILITY_RUBBER_CHICKEN_DURATION_SECS: f32 = 5.0;
/// Initial floppy-slap launch speed of `RubberChicken`.
pub const ABILITY_RUBBER_CHICKEN_SLAP_POWER_MPS: f32 = 21.0;

/// Point-and-boink reach of `GiantFoamFinger` (`Jumbotron Mega-Poke`).
pub const ABILITY_FOAM_FINGER_RANGE_M: f32 = 8.5;
/// Target selection radius of `GiantFoamFinger`'s index-finger boink.
pub const ABILITY_FOAM_FINGER_RADIUS_M: f32 = 2.6;
/// Cartoon home-run launch speed of `GiantFoamFinger` (`34 m/s` per spec!).
pub const ABILITY_FOAM_FINGER_HOME_RUN_SPEED_MPS: f32 = 34.0;
/// Home-run upward loft velocity of `GiantFoamFinger`.
pub const ABILITY_FOAM_FINGER_UP_LIFT_MPS: f32 = 11.5;

/// Forward clamp reach of `DadBbqTongs` (`Click-Click Burger Flip`).
pub const ABILITY_BBQ_TONGS_RANGE_M: f32 = 7.5;
/// Clamp cone half-angle in degrees for `DadBbqTongs`.
pub const ABILITY_BBQ_TONGS_HALF_ANGLE_DEG: f32 = 40.0;
/// Vertical 720-degree burger-flip loft speed of `DadBbqTongs`.
pub const ABILITY_BBQ_TONGS_FLIP_Y_MPS: f32 = 19.5;
/// Outward toss speed of `DadBbqTongs`.
pub const ABILITY_BBQ_TONGS_FLIP_OUT_MPS: f32 = 11.0;

/// Active singing diva duration of `KaraokeMic` (`Auto-Tuned Power Ballad`).
pub const ABILITY_KARAOKE_DURATION_SECS: f32 = 3.5;
/// Radiating neon musical ring blast radius of `KaraokeMic`.
pub const ABILITY_KARAOKE_RADIUS_M: f32 = 13.0;
/// Rhythmic sonic pulse knockback speed of `KaraokeMic`.
pub const ABILITY_KARAOKE_PULSE_POWER_MPS: f32 = 17.5;

/// Asset-seizure shockwave radius of `TaxAuditBriefcase` (`Asset Seizure Slam`).
pub const ABILITY_TAX_AUDIT_RADIUS_M: f32 = 8.5;
/// Heavy briefcase slam impulse speed of `TaxAuditBriefcase`.
pub const ABILITY_TAX_AUDIT_SLAM_POWER_MPS: f32 = 22.0;
/// Burst count of fluttering tax forms erupted by `TaxAuditBriefcase`.
pub const ABILITY_TAX_AUDIT_PAPER_COUNT: usize = 32;

/// Active sweeping whip window of `EndlessReceipt` (`10-Meter Coupon Whip`).
pub const ABILITY_RECEIPT_WHIP_DURATION_SECS: f32 = 0.65;
/// Forward reach of `EndlessReceipt`'s sweeping coupon whip (`10 m` per spec!).
pub const ABILITY_RECEIPT_WHIP_RANGE_M: f32 = 10.0;
/// Sweeping arc half-angle in degrees for `EndlessReceipt`.
pub const ABILITY_RECEIPT_WHIP_HALF_ANGLE_DEG: f32 = 52.0;
/// Snappy lateral whip impulse speed of `EndlessReceipt`.
pub const ABILITY_RECEIPT_WHIP_POWER_MPS: f32 = 23.0;

// ---------------------------------------------------------------------------
// Pack 3 pure-Rust 60 Hz physics & spatial math helpers (NaN-safe & clamped)
// ---------------------------------------------------------------------------

/// Compute smoothstep eased shrunken scale (`ABILITY_NANO_NOODLE_MIN_SCALE..=1.0`) from the
/// remaining and total duration timers of `NanoNoodleHelmet`.
///
/// Smoothly shrinks from `1.0` down to `0.35x` over `ABILITY_NANO_NOODLE_EASE_SECS`, holds tiny
/// scale across the middle plateau, and smoothly pops back up to `1.0x` near expiry.
pub fn compute_nano_noodle_scale(remaining_secs: f32, total_duration_secs: f32) -> f32 {
    if !remaining_secs.is_finite()
        || !total_duration_secs.is_finite()
        || remaining_secs <= 0.0
        || total_duration_secs <= 0.0
    {
        return 1.0;
    }
    let clamped_rem = remaining_secs.min(total_duration_secs);
    let elapsed = (total_duration_secs - clamped_rem).max(0.0);
    let ease = ABILITY_NANO_NOODLE_EASE_SECS
        .min(total_duration_secs * 0.45)
        .max(1e-4);
    let t_in = (elapsed / ease).clamp(0.0, 1.0);
    let t_out = (clamped_rem / ease).clamp(0.0, 1.0);
    let t = t_in.min(t_out);
    let smooth = t * t * (3.0 - 2.0 * t);
    1.0 - (1.0 - ABILITY_NANO_NOODLE_MIN_SCALE) * smooth
}

/// Compute 4 flanking world-space formation targets for `ShadowDookHeadband` clones
/// mirroring the ferret's position and heading with crisp ninja weave bobbing.
pub fn compute_shadow_clone_offsets(
    origin_m: [f32; 3],
    forward_dir: [f32; 3],
    time_secs: f32,
) -> [[f32; 3]; ABILITY_SHADOW_CLONE_COUNT] {
    let origin = sanitize_vec3(origin_m);
    let fwd = normalize_or([forward_dir[0], 0.0, forward_dir[2]], [0.0, 0.0, 1.0]);
    let right = [-fwd[2], 0.0, fwd[0]];
    let t = if time_secs.is_finite() { time_secs } else { 0.0 };
    // (lateral_m, forward_m) ninja V-squad offsets around the leader ferret.
    const CLONE_SLOTS_M: [(f32, f32); ABILITY_SHADOW_CLONE_COUNT] = [
        (-1.45, 0.75),
        (1.45, 0.75),
        (-2.35, -0.95),
        (2.35, -0.95),
    ];
    std::array::from_fn(|i| {
        let (lat, f_off) = CLONE_SLOTS_M[i];
        let phase = t * 5.2 + (i as f32) * 1.57;
        let weave = phase.sin() * 0.28;
        let hop = phase.cos().abs() * 0.16;
        [
            origin[0] + right[0] * (lat + weave) + fwd[0] * f_off,
            origin[1] + hop,
            origin[2] + right[2] * (lat + weave) + fwd[2] * f_off,
        ]
    })
}

/// Compute 7 V-wedge stampeding chicken world positions bursting ahead for `RoosterCrown`.
pub fn compute_rooster_wedge_positions(
    origin_m: [f32; 3],
    forward_dir: [f32; 3],
    elapsed_secs: f32,
) -> [[f32; 3]; ABILITY_ROOSTER_CHICKEN_COUNT] {
    let origin = sanitize_vec3(origin_m);
    let fwd = normalize_or([forward_dir[0], 0.0, forward_dir[2]], [0.0, 0.0, 1.0]);
    let right = [-fwd[2], 0.0, fwd[0]];
    let t = if elapsed_secs.is_finite() {
        elapsed_secs.clamp(0.0, ABILITY_ROOSTER_DURATION_SECS)
    } else {
        0.0
    };
    let advance = t * ABILITY_ROOSTER_RUN_SPEED_MPS;
    // (lateral_m, longitudinal_offset_m) 7-bird flying V-wedge.
    const WEDGE_SLOTS_M: [(f32, f32); ABILITY_ROOSTER_CHICKEN_COUNT] = [
        (0.0, 1.8),
        (-1.05, 0.9),
        (1.05, 0.9),
        (-2.05, 0.0),
        (2.05, 0.0),
        (-2.95, -0.9),
        (2.95, -0.9),
    ];
    std::array::from_fn(|i| {
        let (lat, lon) = WEDGE_SLOTS_M[i];
        let phase = t * 13.0 + (i as f32) * 0.95;
        let hop_y = phase.sin().abs() * 0.42;
        let wobble = (phase * 0.5).cos() * 0.22;
        [
            origin[0] + right[0] * (lat + wobble) + fwd[0] * (advance + lon),
            origin[1] + hop_y,
            origin[2] + right[2] * (lat + wobble) + fwd[2] * (advance + lon),
        ]
    })
}

/// Compute the trailing world-space coupling slot behind the ferret for car `slot_index`
/// (`0..ABILITY_CONGA_MAX_COUPLED`) during `ConductorCap` (`Conga Express Coupling`).
pub fn compute_conga_slot_target(
    leader_pos_m: [f32; 3],
    leader_fwd: [f32; 3],
    slot_index: usize,
    time_secs: f32,
) -> [f32; 3] {
    let leader = sanitize_vec3(leader_pos_m);
    let fwd = normalize_or([leader_fwd[0], 0.0, leader_fwd[2]], [0.0, 0.0, 1.0]);
    let right = [-fwd[2], 0.0, fwd[0]];
    let t = if time_secs.is_finite() { time_secs } else { 0.0 };
    let car = (slot_index % ABILITY_CONGA_MAX_COUPLED) + 1;
    let trail_dist = (car as f32) * ABILITY_CONGA_CAR_SPACING_M;
    let sway = (t * 6.5 - (car as f32) * 0.75).sin() * (0.18 + 0.06 * car as f32);
    [
        leader[0] - fwd[0] * trail_dist + right[0] * sway,
        leader[1] + 0.15,
        leader[2] - fwd[2] * trail_dist + right[2] * sway,
    ]
}

/// Compute clamped slingshot launch velocity for `ElasticNoodleRig` (`Slingshot Noodle Snap`)
/// based on the stretch vector from `anchor_pos_m` to `current_pos_m`.
///
/// Launches the ferret along the stretched elastic vector (falling back to `forward_dir` when
/// barely stretched) scaled smoothly by stretch distance up to `ABILITY_ELASTIC_MAX_STRETCH_M`.
pub fn compute_elastic_snap_vel(
    anchor_pos_m: [f32; 3],
    current_pos_m: [f32; 3],
    forward_dir: [f32; 3],
    snap_power_mps: f32,
) -> [f32; 3] {
    let anchor = sanitize_vec3(anchor_pos_m);
    let current = sanitize_vec3(current_pos_m);
    let fallback = normalize_or([forward_dir[0], 0.0, forward_dir[2]], [0.0, 0.0, 1.0]);
    let safe_power = if snap_power_mps.is_finite() {
        snap_power_mps.clamp(4.0, ABILITY_MAX_FERRET_SPEED_MPS)
    } else {
        ABILITY_ELASTIC_SNAP_POWER_MPS
    };
    let stretch = sub(current, anchor);
    let horiz = [stretch[0], 0.0, stretch[2]];
    let stretch_dist = len_sq(horiz).sqrt();
    let launch_dir = if stretch_dist > 0.25 {
        [horiz[0] / stretch_dist, 0.0, horiz[2] / stretch_dist]
    } else {
        fallback
    };
    let tension = (stretch_dist / ABILITY_ELASTIC_MAX_STRETCH_M).clamp(0.0, 1.0);
    let speed = safe_power * (0.48 + 0.52 * tension);
    let up_y = 6.5 + 5.5 * tension;
    clamp_vec3_len(
        [launch_dir[0] * speed, up_y, launch_dir[2] * speed],
        ABILITY_MAX_FERRET_SPEED_MPS,
    )
}

/// Compute 3 fanned forward rolling velocities for `SpaghettiMustache` (`Mama Mia Meatball Roll`).
pub fn compute_meatball_spawn_velocities(
    forward_dir: [f32; 3],
) -> [[f32; 3]; ABILITY_MEATBALL_COUNT] {
    let fwd = normalize_or([forward_dir[0], 0.0, forward_dir[2]], [0.0, 0.0, 1.0]);
    let right = [-fwd[2], 0.0, fwd[0]];
    const SPREAD_ANGLES_RAD: [f32; ABILITY_MEATBALL_COUNT] = [-0.24, 0.0, 0.24];
    std::array::from_fn(|i| {
        let (s, c) = SPREAD_ANGLES_RAD[i].sin_cos();
        let dir = [fwd[0] * c + right[0] * s, 0.0, fwd[2] * c + right[2] * s];
        let raw = [
            dir[0] * ABILITY_MEATBALL_LAUNCH_SPEED_MPS,
            3.2 + (i == 1) as u8 as f32 * 0.6,
            dir[2] * ABILITY_MEATBALL_LAUNCH_SPEED_MPS,
        ];
        clamp_vec3_len(raw, ABILITY_MAX_PROP_IMPULSE_MPS)
    })
}

/// Compute 18 scattered world-space candy positions around `origin_m` for `PinataSombrero`.
pub fn compute_candy_scatter_offsets(
    origin_m: [f32; 3],
    forward_dir: [f32; 3],
) -> [[f32; 3]; ABILITY_PINATA_CANDY_COUNT] {
    let origin = sanitize_vec3(origin_m);
    let fwd = normalize_or([forward_dir[0], 0.0, forward_dir[2]], [0.0, 0.0, 1.0]);
    let right = [-fwd[2], 0.0, fwd[0]];
    std::array::from_fn(|i| {
        let ring = if i < 6 { 0.42 } else if i < 12 { 0.72 } else { 1.0 };
        let radius = ABILITY_PINATA_SCATTER_RADIUS_M * ring;
        let angle = (i as f32) * (TAU / 6.0) + (i / 6) as f32 * 0.52;
        let (sa, ca) = angle.sin_cos();
        [
            origin[0] + right[0] * (ca * radius) + fwd[0] * (sa * radius + 1.0),
            origin[1] + 0.16,
            origin[2] + right[2] * (ca * radius) + fwd[2] * (sa * radius + 1.0),
        ]
    })
}

/// Compute 3 staggered sidewalk concrete puddle centers ahead of `origin_m` for `WetCementBoots`.
pub fn compute_cement_puddle_offsets(
    origin_m: [f32; 3],
    forward_dir: [f32; 3],
) -> [[f32; 3]; ABILITY_CEMENT_PUDDLE_COUNT] {
    let origin = sanitize_vec3(origin_m);
    let fwd = normalize_or([forward_dir[0], 0.0, forward_dir[2]], [0.0, 0.0, 1.0]);
    let right = [-fwd[2], 0.0, fwd[0]];
    const PUDDLE_LAYOUT_M: [(f32, f32); ABILITY_CEMENT_PUDDLE_COUNT] = [
        (-1.85, 2.45),
        (0.0, 3.85),
        (1.85, 2.45),
    ];
    std::array::from_fn(|i| {
        let (lat, forward) = PUDDLE_LAYOUT_M[i];
        [
            origin[0] + right[0] * lat + fwd[0] * forward,
            origin[1] + 0.03,
            origin[2] + right[2] * lat + fwd[2] * forward,
        ]
    })
}

/// Compute the placement position and facing yaw (radians) for a `JumpPadDispenser` stunt pad.
pub fn compute_jump_pad_transform(origin_m: [f32; 3], forward_dir: [f32; 3]) -> ([f32; 3], f32) {
    let origin = sanitize_vec3(origin_m);
    let fwd = normalize_or([forward_dir[0], 0.0, forward_dir[2]], [0.0, 0.0, 1.0]);
    let pos = [
        origin[0] + fwd[0] * ABILITY_JUMP_PAD_PLACE_DIST_M,
        origin[1] + 0.05,
        origin[2] + fwd[2] * ABILITY_JUMP_PAD_PLACE_DIST_M,
    ];
    let yaw = fwd[0].atan2(fwd[2]);
    (pos, yaw)
}

/// Compute clamped catapult velocity imparted by a deployed `JumpPadDispenser` stunt pad.
pub fn compute_jump_pad_launch_vel(
    pad_fwd: [f32; 3],
    launch_y_mps: f32,
    launch_fwd_mps: f32,
    speed_cap_mps: f32,
) -> [f32; 3] {
    let fwd = normalize_or([pad_fwd[0], 0.0, pad_fwd[2]], [0.0, 0.0, 1.0]);
    let cap = if speed_cap_mps.is_finite() {
        speed_cap_mps.clamp(4.0, ABILITY_MAX_PROP_IMPULSE_MPS)
    } else {
        ABILITY_MAX_FERRET_SPEED_MPS
    };
    let y = if launch_y_mps.is_finite() {
        launch_y_mps.clamp(4.0, cap)
    } else {
        ABILITY_JUMP_PAD_LAUNCH_Y_MPS
    };
    let f = if launch_fwd_mps.is_finite() {
        launch_fwd_mps.clamp(0.0, cap)
    } else {
        ABILITY_JUMP_PAD_LAUNCH_FWD_MPS
    };
    clamp_vec3_len([fwd[0] * f, y, fwd[2] * f], cap)
}

/// Compute the sideways gravitational acceleration vector for `HorizonFlipperPaws`
/// (`Sideways Gravity Bubble`), adding subtle lift so tilted clutter cascades smoothly.
pub fn compute_sideways_gravity_accel(pull_dir: [f32; 3], accel_mps2: f32) -> [f32; 3] {
    let dir = normalize_or([pull_dir[0], 0.0, pull_dir[2]], [0.0, 0.0, 1.0]);
    let mag = if accel_mps2.is_finite() {
        accel_mps2.clamp(0.0, 28.0)
    } else {
        ABILITY_HORIZON_FLIP_ACCEL_MPS2
    };
    [dir[0] * mag, 3.2, dir[2] * mag]
}

/// Map `0..=ABILITY_HELIUM_MAX_BALLOONS` stacked helium balloons to a 60 Hz `gravity_scale`
/// (`1.0` for `0` balloons, tippy moon-wobble `0.35` at `1`, buoyant rise `-0.08..-0.90` at `2..=5`).
pub fn compute_helium_gravity_scale(balloon_count: u8) -> f32 {
    match balloon_count.min(ABILITY_HELIUM_MAX_BALLOONS) {
        0 => 1.0,
        1 => 0.35,
        2 => -0.08,
        3 => -0.35,
        4 => -0.62,
        _ => -0.90,
    }
}

/// Compute clamped cartoon home-run launch velocity for `GiantFoamFinger` (`Jumbotron Mega-Poke`).
pub fn compute_foam_finger_homerun_vel(
    forward_dir: [f32; 3],
    speed_mps: f32,
    up_lift_mps: f32,
) -> [f32; 3] {
    let fwd = normalize_or([forward_dir[0], 0.0, forward_dir[2]], [0.0, 0.0, 1.0]);
    let safe_speed = if speed_mps.is_finite() {
        speed_mps.clamp(6.0, ABILITY_MAX_PROP_IMPULSE_MPS)
    } else {
        ABILITY_FOAM_FINGER_HOME_RUN_SPEED_MPS
    };
    let safe_up = if up_lift_mps.is_finite() {
        up_lift_mps.clamp(2.0, 18.0)
    } else {
        ABILITY_FOAM_FINGER_UP_LIFT_MPS
    };
    clamp_vec3_len(
        [fwd[0] * safe_speed, safe_up, fwd[2] * safe_speed],
        ABILITY_MAX_PROP_IMPULSE_MPS,
    )
}

/// Compute clamped 720-degree burger-patty somersault launch velocity for `DadBbqTongs`.
pub fn compute_burger_flip_vel(
    origin_m: [f32; 3],
    target_pos_m: [f32; 3],
    flip_y_mps: f32,
    flip_out_mps: f32,
) -> [f32; 3] {
    if !is_finite_vec3(origin_m)
        || !is_finite_vec3(target_pos_m)
        || !flip_y_mps.is_finite()
        || !flip_out_mps.is_finite()
    {
        return [0.0, ABILITY_BBQ_TONGS_FLIP_Y_MPS, 0.0];
    }
    let diff = sub(target_pos_m, origin_m);
    let out = normalize_or([diff[0], 0.0, diff[2]], [0.0, 0.0, 1.0]);
    let safe_y = flip_y_mps.clamp(6.0, ABILITY_MAX_PROP_IMPULSE_MPS);
    let safe_out = flip_out_mps.clamp(0.0, ABILITY_MAX_PROP_IMPULSE_MPS);
    clamp_vec3_len(
        [out[0] * safe_out, safe_y, out[2] * safe_out],
        ABILITY_MAX_PROP_IMPULSE_MPS,
    )
}

/// Compute the neat single-file bowling queue position behind `VelvetRopeBelt` for `slot_index`.
pub fn compute_vip_queue_slot(
    center_m: [f32; 3],
    rope_facing_dir: [f32; 3],
    slot_index: usize,
) -> [f32; 3] {
    let center = sanitize_vec3(center_m);
    let fwd = normalize_or(
        [rope_facing_dir[0], 0.0, rope_facing_dir[2]],
        [0.0, 0.0, 1.0],
    );
    let back_dist = 1.15 + (slot_index.min(12) as f32) * ABILITY_VELVET_ROPE_QUEUE_SPACING_M;
    [
        center[0] - fwd[0] * back_dist,
        center[1],
        center[2] - fwd[2] * back_dist,
    ]
}

/// Compute rear rooster-tail dirt-clod launch velocity behind the ferret for `DiggingPaws`.
pub fn compute_digging_clod_vel(
    forward_dir: [f32; 3],
    clod_index: usize,
    clod_speed_mps: f32,
) -> [f32; 3] {
    let fwd = normalize_or([forward_dir[0], 0.0, forward_dir[2]], [0.0, 0.0, 1.0]);
    let right = [-fwd[2], 0.0, fwd[0]];
    let safe_speed = if clod_speed_mps.is_finite() {
        clod_speed_mps.clamp(4.0, ABILITY_MAX_PROP_IMPULSE_MPS)
    } else {
        ABILITY_DIGGING_CLOD_SPEED_MPS
    };
    let spread = ((clod_index % 5) as f32 - 2.0) * 0.14;
    let back_dir = normalize_or(
        [-fwd[0] + right[0] * spread, 0.0, -fwd[2] + right[2] * spread],
        [-fwd[0], 0.0, -fwd[2]],
    );
    let lift_y = 5.5 + ((clod_index % 3) as f32) * 1.4;
    clamp_vec3_len(
        [back_dir[0] * safe_speed, lift_y, back_dir[2] * safe_speed],
        ABILITY_MAX_PROP_IMPULSE_MPS,
    )
}

/// Compute clamped homing flight velocity for `BoomerangDisc` steering from `disc_pos_m`
/// toward `next_target_m`.
pub fn compute_boomerang_next_dir(
    disc_pos_m: [f32; 3],
    next_target_m: [f32; 3],
    speed_mps: f32,
) -> [f32; 3] {
    let from = sanitize_vec3(disc_pos_m);
    let to = sanitize_vec3(next_target_m);
    let safe_speed = if speed_mps.is_finite() {
        speed_mps.clamp(6.0, ABILITY_MAX_PROP_IMPULSE_MPS)
    } else {
        ABILITY_BOOMERANG_SPEED_MPS
    };
    let dir = normalize_or(sub(to, from), [0.0, 0.0, 1.0]);
    clamp_vec3_len(scale(dir, safe_speed), ABILITY_MAX_PROP_IMPULSE_MPS)
}

/// Compute sweeping lateral-and-upward whip impulse across `EndlessReceipt`'s 10 m coupon arc.
///
/// Returns `None` if `target_pos_m` lies outside `range_m` or outside `half_angle_cos`.
pub fn compute_coupon_whip_impulse(
    origin_m: [f32; 3],
    forward_dir: [f32; 3],
    target_pos_m: [f32; 3],
    range_m: f32,
    half_angle_cos: f32,
    whip_power_mps: f32,
) -> Option<[f32; 3]> {
    if !is_finite_vec3(origin_m)
        || !is_finite_vec3(forward_dir)
        || !is_finite_vec3(target_pos_m)
        || !range_m.is_finite()
        || !half_angle_cos.is_finite()
        || !whip_power_mps.is_finite()
        || range_m <= 0.0
        || whip_power_mps <= 0.0
    {
        return None;
    }
    let fwd = normalize_or([forward_dir[0], 0.0, forward_dir[2]], [0.0, 0.0, 1.0]);
    let right = [-fwd[2], 0.0, fwd[0]];
    let rel = sub(target_pos_m, origin_m);
    let dist_sq = len_sq(rel);
    if dist_sq > range_m * range_m {
        return None;
    }
    let dist = dist_sq.sqrt();
    let to_target = if dist > 0.05 {
        scale(rel, dist.recip())
    } else {
        fwd
    };
    if dist > 0.65 && dot(to_target, fwd) < half_angle_cos.clamp(-1.0, 1.0) {
        return None;
    }
    let falloff = (1.0 - 0.35 * (dist / range_m)).clamp(0.45, 1.0);
    // Crisp right-to-left gymnastic ribbon sweep + forward snap + upward trip lift.
    let sweep = normalize_or(
        [
            right[0] * 0.72 + fwd[0] * 0.48,
            0.38,
            right[2] * 0.72 + fwd[2] * 0.48,
        ],
        [0.0, 1.0, 0.0],
    );
    let raw = scale(sweep, whip_power_mps * falloff);
    Some(clamp_vec3_len(raw, ABILITY_MAX_PROP_IMPULSE_MPS))
}

/// Select the oldest valid world position from a recorded `RecallLoopThruster` trail buffer,
/// falling back safely to `current_pos_m` when empty or non-finite.
pub fn compute_recall_sample_pos(history: &[[f32; 3]], current_pos_m: [f32; 3]) -> [f32; 3] {
    for &sample in history {
        if is_finite_vec3(sample) {
            return sample;
        }
    }
    sanitize_vec3(current_pos_m)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics::tuning::FIXED_PHYSICS_DT_SECS;
    use crate::player::gear::abilities::{AbilityEffectKind, AbilityRuntimeState};
    use crate::player::gear::abilities_pack2::ABILITY_FERRETZILLA_MAX_SCALE;
    use crate::player::gear::catalog::GearKind;

    #[test]
    fn nano_noodle_scale_eases_cleanly_and_is_mutually_exclusive_with_ferretzilla() {
        assert!((compute_nano_noodle_scale(0.0, 7.0) - 1.0).abs() < 1e-6);
        assert!((compute_nano_noodle_scale(-1.0, 7.0) - 1.0).abs() < 1e-6);
        assert!((compute_nano_noodle_scale(f32::NAN, 7.0) - 1.0).abs() < 1e-6);
        assert!((compute_nano_noodle_scale(3.0, 0.0) - 1.0).abs() < 1e-6);

        let s_start = compute_nano_noodle_scale(7.0, 7.0);
        let s_mid_in = compute_nano_noodle_scale(7.0 - ABILITY_NANO_NOODLE_EASE_SECS * 0.5, 7.0);
        let s_plateau = compute_nano_noodle_scale(3.5, 7.0);
        let s_mid_out = compute_nano_noodle_scale(ABILITY_NANO_NOODLE_EASE_SECS * 0.5, 7.0);
        assert!((s_start - 1.0).abs() < 1e-5);
        assert!(s_mid_in < 0.9 && s_mid_in > ABILITY_NANO_NOODLE_MIN_SCALE);
        assert!((s_plateau - ABILITY_NANO_NOODLE_MIN_SCALE).abs() < 1e-5);
        assert!((s_mid_in - s_mid_out).abs() < 1e-4);

        // Mutual exclusion in both directions: Ferretzilla <-> NanoNoodle.
        let dt = FIXED_PHYSICS_DT_SECS;
        let mut rt = AbilityRuntimeState::new();
        rt.try_trigger(GearKind::FerretzillaHood, [0.0; 3], [0.0, 0.0, 1.0])
            .expect("ferretzilla trigger");
        for _ in 0..45 {
            rt.step(dt, [0.0; 3], [0.0, 0.0, 1.0], true);
        }
        assert!((rt.ferret_visual_scale() - ABILITY_FERRETZILLA_MAX_SCALE).abs() < 1e-4);

        rt.try_trigger(GearKind::NanoNoodleHelmet, [0.0; 3], [0.0, 0.0, 1.0])
            .expect("nano overrides ferretzilla");
        assert_eq!(rt.ferretzilla_secs, 0.0);
        assert!(rt.nano_noodle_secs > 0.0);
        for _ in 0..35 {
            rt.step(dt, [0.0; 3], [0.0, 0.0, 1.0], true);
        }
        assert!((rt.nano_noodle_scale() - ABILITY_NANO_NOODLE_MIN_SCALE).abs() < 1e-4);
        assert!((rt.ferret_visual_scale() - ABILITY_NANO_NOODLE_MIN_SCALE).abs() < 1e-4);

        // Wait for Ferretzilla cooldown then trigger it to override active NanoNoodle.
        rt.cooldowns_secs[GearKind::FerretzillaHood as usize] = 0.0;
        rt.try_trigger(GearKind::FerretzillaHood, [0.0; 3], [0.0, 0.0, 1.0])
            .expect("ferretzilla overrides nano");
        assert_eq!(rt.nano_noodle_secs, 0.0);
        assert!(rt.ferretzilla_secs > 0.0);
        assert!((rt.nano_noodle_scale() - 1.0).abs() < 1e-6);
    }

    #[test]
    fn pack3_early_toggles_and_expiry_events_fire_without_double_trigger() {
        let dt = FIXED_PHYSICS_DT_SECS;

        // 1. ElasticNoodleRig early toggle & natural expiry.
        let mut rt = AbilityRuntimeState::new();
        let anchor = rt
            .try_trigger(GearKind::ElasticNoodleRig, [2.0, 1.0, 3.0], [0.0, 0.0, 1.0])
            .expect("elastic anchor");
        assert!(matches!(
            anchor.effect,
            AbilityEffectKind::SlingshotNoodleSnap { .. }
        ));
        assert!(rt.can_toggle_early(GearKind::ElasticNoodleRig));
        assert_eq!(rt.elastic_anchor_pos_m, [2.0, 1.0, 3.0]);

        let early_snap = rt
            .try_trigger(GearKind::ElasticNoodleRig, [2.0, 1.0, 9.0], [0.0, 0.0, 1.0])
            .expect("elastic early snap");
        assert!(matches!(
            early_snap.effect,
            AbilityEffectKind::ElasticNoodleSnapEarly { .. }
        ));
        assert_eq!(early_snap.chaos_points, 0);
        assert!(!rt.can_toggle_early(GearKind::ElasticNoodleRig));
        let post_early = rt.step(dt, [2.0, 1.0, 9.0], [0.0, 0.0, 1.0], true);
        assert!(!post_early.elastic_anchor_active);
        assert!(!post_early.elastic_anchor_just_snapped);

        let mut rt_nat = AbilityRuntimeState::new();
        rt_nat.try_trigger(GearKind::ElasticNoodleRig, [0.0; 3], [0.0, 0.0, 1.0]);
        let mut snaps = 0_usize;
        for _ in 0..200 {
            if rt_nat
                .step(dt, [0.0, 0.0, 6.0], [0.0, 0.0, 1.0], true)
                .elastic_anchor_just_snapped
            {
                snaps += 1;
            }
        }
        assert_eq!(snaps, 1);

        // 2. PocketVoidPack early belch & natural expiry.
        let mut rt = AbilityRuntimeState::new();
        let inhale = rt
            .try_trigger(GearKind::PocketVoidPack, [0.0; 3], [0.0, 0.0, 1.0])
            .expect("void inhale");
        assert!(matches!(
            inhale.effect,
            AbilityEffectKind::VoidInhaleAndBelch { .. }
        ));
        assert!(rt.can_toggle_early(GearKind::PocketVoidPack));
        let early_belch = rt
            .try_trigger(GearKind::PocketVoidPack, [0.0; 3], [0.0, 0.0, 1.0])
            .expect("void early belch");
        assert!(matches!(
            early_belch.effect,
            AbilityEffectKind::PocketVoidBelchEarly { .. }
        ));
        assert_eq!(early_belch.chaos_points, 0);
        let after_early = rt.step(dt, [0.0; 3], [0.0, 0.0, 1.0], true);
        assert!(!after_early.pocket_void_active);
        assert!(!after_early.pocket_void_just_belched);

        let mut rt_nat = AbilityRuntimeState::new();
        rt_nat.try_trigger(GearKind::PocketVoidPack, [0.0; 3], [0.0, 0.0, 1.0]);
        let mut belches = 0_usize;
        for _ in 0..240 {
            if rt_nat
                .step(dt, [0.0; 3], [0.0, 0.0, 1.0], true)
                .pocket_void_just_belched
            {
                belches += 1;
            }
        }
        assert_eq!(belches, 1);

        // 3. PhaseShiftVisor & SnoozeSleepMask emit exact one-shot end transitions.
        let mut rt = AbilityRuntimeState::new();
        rt.try_trigger(GearKind::PhaseShiftVisor, [0.0; 3], [0.0, 0.0, 1.0]);
        rt.try_trigger(GearKind::SnoozeSleepMask, [4.0, 0.0, 2.0], [0.0, 0.0, 1.0]);
        let mut phase_ends = 0_usize;
        let mut alarm_rings = 0_usize;
        for _ in 0..260 {
            let out = rt.step(dt, [0.0; 3], [0.0, 0.0, 1.0], true);
            if out.phase_shift_just_ended {
                phase_ends += 1;
            }
            if out.snooze_alarm_just_rang {
                alarm_rings += 1;
                assert_eq!(out.snooze_alarm_center_m, [4.0, 0.0, 2.0]);
            }
        }
        assert_eq!(phase_ends, 1);
        assert_eq!(alarm_rings, 1);

        // 4. EspressoIvPack boosts active speed to 1.9x and HorizonFlipper records center & dir.
        let mut rt = AbilityRuntimeState::new();
        rt.try_trigger(GearKind::EspressoIvPack, [0.0; 3], [0.0, 0.0, 1.0]);
        rt.try_trigger(GearKind::HorizonFlipperPaws, [5.0, 1.0, 7.0], [1.0, 0.0, 0.0]);
        let tick = rt.step(dt, [5.0, 1.0, 7.0], [1.0, 0.0, 0.0], true);
        assert!(tick.espresso_active);
        assert!((tick.active_speed_mult - ABILITY_ESPRESSO_SPEED_MULT).abs() < 1e-4);
        assert!(tick.horizon_flip_active);
        assert_eq!(tick.horizon_flip_center_m, [5.0, 1.0, 7.0]);
        assert!((tick.horizon_flip_dir[0] - 1.0).abs() < 1e-4);
    }

    #[test]
    fn pack3_spatial_and_physics_math_helpers_are_finite_distinct_and_clamped() {
        let clones = compute_shadow_clone_offsets([0.0; 3], [0.0, 0.0, 1.0], 0.5);
        assert_eq!(clones.len(), ABILITY_SHADOW_CLONE_COUNT);
        for (i, c) in clones.iter().enumerate() {
            assert!(is_finite_vec3(*c));
            for (j, other) in clones.iter().enumerate() {
                if i != j {
                    assert!(len_sq(sub(*c, *other)).sqrt() > 1.0);
                }
            }
        }

        let chickens = compute_rooster_wedge_positions([0.0; 3], [0.0, 0.0, 1.0], 1.0);
        assert_eq!(chickens.len(), ABILITY_ROOSTER_CHICKEN_COUNT);
        for bird in &chickens {
            assert!(is_finite_vec3(*bird));
            assert!(bird[2] > 10.0, "stampede wedge advances along +Z");
        }

        let car0 = compute_conga_slot_target([0.0; 3], [0.0, 0.0, 1.0], 0, 0.25);
        let car4 = compute_conga_slot_target([0.0; 3], [0.0, 0.0, 1.0], 4, 0.25);
        assert!(car0[2] < 0.0 && car4[2] < car0[2]);

        let short_snap =
            compute_elastic_snap_vel([0.0; 3], [0.0, 0.0, 1.0], [0.0, 0.0, 1.0], 30.0);
        let full_snap =
            compute_elastic_snap_vel([0.0; 3], [0.0, 0.0, 10.0], [0.0, 0.0, 1.0], 30.0);
        assert!(full_snap[2] > short_snap[2]);
        assert!(len_sq(full_snap).sqrt() <= ABILITY_MAX_FERRET_SPEED_MPS + 1e-4);

        let meatballs = compute_meatball_spawn_velocities([0.0, 0.0, 1.0]);
        assert_eq!(meatballs.len(), ABILITY_MEATBALL_COUNT);
        assert!(meatballs[0][0] > 0.0 && meatballs[1][0].abs() < 1e-4 && meatballs[2][0] < 0.0);
        for v in &meatballs {
            assert!(len_sq(*v).sqrt() <= ABILITY_MAX_PROP_IMPULSE_MPS + 1e-4);
        }

        let candies = compute_candy_scatter_offsets([3.0, 0.0, 4.0], [0.0, 0.0, 1.0]);
        assert_eq!(candies.len(), ABILITY_PINATA_CANDY_COUNT);
        for c in &candies {
            assert!(is_finite_vec3(*c));
        }

        let puddles = compute_cement_puddle_offsets([0.0; 3], [0.0, 0.0, 1.0]);
        assert_eq!(puddles.len(), ABILITY_CEMENT_PUDDLE_COUNT);
        for p in &puddles {
            assert!(p[2] > 2.0);
        }

        let (pad_pos, pad_yaw) = compute_jump_pad_transform([0.0; 3], [1.0, 0.0, 0.0]);
        assert!((pad_pos[0] - ABILITY_JUMP_PAD_PLACE_DIST_M).abs() < 1e-4);
        assert!((pad_yaw - std::f32::consts::FRAC_PI_2).abs() < 1e-4);
        let pad_v = compute_jump_pad_launch_vel(
            [0.0, 0.0, 1.0],
            ABILITY_JUMP_PAD_LAUNCH_Y_MPS,
            ABILITY_JUMP_PAD_LAUNCH_FWD_MPS,
            ABILITY_MAX_FERRET_SPEED_MPS,
        );
        assert!(pad_v[1] > 15.0 && len_sq(pad_v).sqrt() <= ABILITY_MAX_FERRET_SPEED_MPS + 1e-4);

        // Helium buoyancy monotonically decreases from 1.0 down to -0.90 across 0..=5 balloons.
        assert!((compute_helium_gravity_scale(0) - 1.0).abs() < 1e-6);
        assert!(compute_helium_gravity_scale(1) > 0.0 && compute_helium_gravity_scale(1) < 1.0);
        assert!(compute_helium_gravity_scale(2) < 0.0);
        assert!(compute_helium_gravity_scale(5) < compute_helium_gravity_scale(3));
        assert!(
            (compute_helium_gravity_scale(99) - compute_helium_gravity_scale(5)).abs() < 1e-6
        );

        let hr = compute_foam_finger_homerun_vel([0.0, 0.0, 1.0], 34.0, 11.5);
        assert!(hr[2] > 28.0 && len_sq(hr).sqrt() <= ABILITY_MAX_PROP_IMPULSE_MPS + 1e-4);

        let flip = compute_burger_flip_vel([0.0; 3], [0.0, 0.0, 4.0], 19.5, 11.0);
        assert!(flip[1] > 16.0 && len_sq(flip).sqrt() <= ABILITY_MAX_PROP_IMPULSE_MPS + 1e-4);

        let q0 = compute_vip_queue_slot([0.0; 3], [0.0, 0.0, 1.0], 0);
        let q3 = compute_vip_queue_slot([0.0; 3], [0.0, 0.0, 1.0], 3);
        assert!(q3[2] < q0[2]);

        let clod = compute_digging_clod_vel([0.0, 0.0, 1.0], 2, 20.0);
        assert!(clod[2] < -15.0 && clod[1] > 4.0);

        let boom = compute_boomerang_next_dir([0.0; 3], [10.0, 0.0, 0.0], 30.0);
        assert!((boom[0] - 30.0).abs() < 1e-3);

        let whip_cos = ABILITY_RECEIPT_WHIP_HALF_ANGLE_DEG.to_radians().cos();
        let whip_hit =
            compute_coupon_whip_impulse([0.0; 3], [0.0, 0.0, 1.0], [1.0, 0.0, 8.0], 10.0, whip_cos, 23.0)
                .expect("whip hit");
        assert!(whip_hit[0].abs() > 4.0 && whip_hit[1] > 2.0);
        assert!(
            compute_coupon_whip_impulse([0.0; 3], [0.0, 0.0, 1.0], [0.0, 0.0, 14.0], 10.0, whip_cos, 23.0)
                .is_none()
        );

        let side_g = compute_sideways_gravity_accel([1.0, 0.0, 0.0], ABILITY_HORIZON_FLIP_ACCEL_MPS2);
        assert!((side_g[0] - ABILITY_HORIZON_FLIP_ACCEL_MPS2).abs() < 1e-4 && side_g[1] > 0.0);

        let recall = compute_recall_sample_pos(&[[f32::NAN, 0.0, 0.0], [4.0, 2.0, 9.0]], [0.0; 3]);
        assert_eq!(recall, [4.0, 2.0, 9.0]);
        assert_eq!(compute_recall_sample_pos(&[], [1.0, 2.0, 3.0]), [1.0, 2.0, 3.0]);
    }
}
