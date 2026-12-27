//! Scene-placed `RigidBody3D` chaos props, canonical `PropKind` metadata/slug registry,
//! radial impulses, hoard tether delivery, and stunt impact detection.
//!
//! Props live directly inside baked `IslandWorld/Landmarks/LM_*/ChaosProps` nodes; this owner
//! binds active handles without spawning or freeing scene-owned bodies, skips sleeping bodies,
//! and reuses a scratch event buffer for zero per-frame allocations.

use crate::game::story::ShinyKind;
use crate::physics::godot_math::{is_finite_vec3, safe_orthonormalized};
use crate::physics::time_freeze::{
    DEFERRED_PROP_MAX_LINEAR_IMPULSE_NS, DEFERRED_PROP_MAX_TORQUE_IMPULSE_NMS,
    DeferredTimeStopQueue, TIME_SCALE_NORMAL, gravity_scale_for_time_dilation, sanitize_time_scale,
    scale_velocity_for_time_dilation,
};
use crate::physics::tuning::{
    COLLISION_LAYER_PROPS, FIXED_PHYSICS_DT_SECS, GAG_LAUNCH_COOLDOWN_SECS, PROP_COLLISION_MASK,
    PROP_MAX_SPEED_MPS, PropMaterialKey, PropPhysicsProfile, TETHER_ANGULAR_DAMP_FACTOR,
    TetherStep, clamp_vec3_len, compute_gag_launch_vel, compute_prop_throw_spin,
    compute_prop_throw_vel, compute_radial_launch, compute_spring_tether_vel, prop_physics_profile,
};
use crate::world::builders::{GagKind, GagTrigger, HoardDenInfo, PropKind, SpinTarget};
use crate::world::landmarks::LandmarkId;
use godot::classes::rigid_body_3d::FreezeMode;
use godot::classes::{CollisionShape3D, Node3D, PhysicsMaterial, RigidBody3D};
use godot::prelude::*;
use std::cell::Cell;
use std::collections::HashMap;

const BALLOON_GRAVITY_SCALE: f32 = 0.12;
const BEACH_BALL_GRAVITY_SCALE: f32 = 0.55;
const SOCCER_BALL_GRAVITY_SCALE: f32 = 0.62;
const PAPER_AIRPLANE_GRAVITY_SCALE: f32 = 0.34;
const DEFAULT_GRAVITY_SCALE: f32 = 1.0;
const HOARD_DELIVER_RADIUS_SQ_M: f32 = 2.2 * 2.2;
const IMPACT_DV_THRESHOLD_MPS: f32 = 5.8;
const IMPACT_INITIAL_COOLDOWN_SECS: f32 = 0.4;
const IMPACT_REPEAT_COOLDOWN_SECS: f32 = 0.85;
/// Duration (seconds) after a remote multiplayer impulse during which a prop suppresses local
/// `ImpactEvent` scoring/rebroadcast so peers never ping-pong duplicate chaos points.
pub const REMOTE_SCORE_SUPPRESS_SECS: f32 = 2.5;

// Wearable ability physics constants (SI units).
const ABILITY_EFF_MASS_MIN_KG: f32 = 0.6;
const ABILITY_EFF_MASS_MAX_KG: f32 = 5.0;
const ABILITY_SPIN_TORQUE_FACTOR: f32 = 1.25;
const ABILITY_MAX_SPIN_TORQUE_NM: f32 = 14.0;
const CONE_MIN_DIST_FALLOFF: f32 = 0.22;
const BEAM_LIFT_BIAS: f32 = 0.36;
const BEAM_OUTWARD_BIAS: f32 = 0.22;
const ZERO_G_GRAVITY_COMP_MPS2: f32 = 9.8;
const ZERO_G_MAX_RISE_SPEED_MPS: f32 = 4.5;
const ZERO_G_SWIRL_ACCEL_MPS2: f32 = 1.85;
const ZERO_G_HORIZ_DAMP_PER_S: f32 = 0.85;
const ZERO_G_SPIN_NUDGE_RAD_S: f32 = 1.4;
const ZERO_G_MAX_ANGULAR_RAD_S: f32 = 6.0;
const MAGNET_ORBIT_HEIGHT_OFFSET_M: f32 = 1.05;
const MAGNET_VEL_BLEND_RATE_PER_S: f32 = 7.5;
const MAGNET_ANGULAR_DAMP_FACTOR: f32 = 0.92;
const PLUNGER_CONE_HALF_ANGLE_COS: f32 = 0.6428;
const PLUNGER_POINT_BLANK_M: f32 = 1.25;
const PLUNGER_YANK_LIFT_BIAS: f32 = 0.34;
const PLUNGER_YANK_SPIN_RAD_S: f32 = 6.5;
const PROP_MAX_ANGULAR_SPEED_RAD_S: f32 = 30.0;
const PROP_SHRINK_MIN_SCALE: f32 = 0.20;
const PROP_SHRINK_APPLY_RATE_PER_S: f32 = 14.0;
const PROP_SHRINK_RESTORE_RATE_PER_S: f32 = 6.5;
const PROP_SHRINK_POP_UP_MPS: f32 = 3.8;
const PROP_SHRINK_SPIN_RAD_S: f32 = 5.5;
const PROP_SLIP_UP_LIFT_BIAS: f32 = 0.58;
const PROP_SLIP_SPIN_TORQUE_NM: f32 = 11.5;
const PROP_DEFAULT_HIT_RADIUS_M: f32 = 0.36;

// Stage 1B wearable hook tuning constants (SI units).
const CRYO_ICE_FRICTION: f32 = 0.02;
const CRYO_ICE_BOUNCE: f32 = 0.16;
const CRYO_ICE_LINEAR_DAMP: f32 = 0.02;
const CRYO_ICE_ANGULAR_DAMP: f32 = 0.10;
const CRYO_SLIDE_LIFT_BIAS: f32 = 0.08;
const MASS_SCRAMBLE_HEAVY_THRESHOLD_KG: f32 = 4.0;
const MASS_SCRAMBLE_LIGHT_MASS_MIN_KG: f32 = 0.25;
const MASS_SCRAMBLE_LIGHT_MASS_MAX_KG: f32 = 0.75;
const MASS_SCRAMBLE_HEAVY_MASS_MIN_KG: f32 = 14.0;
const MASS_SCRAMBLE_HEAVY_MASS_MAX_KG: f32 = 48.0;
const MASS_SCRAMBLE_FLOAT_GRAVITY_SCALE: f32 = 0.22;
const MASS_SCRAMBLE_ANVIL_GRAVITY_SCALE: f32 = 2.20;
const MASS_SCRAMBLE_FLOAT_HOP_MPS: f32 = 4.6;
const MASS_SCRAMBLE_ANVIL_HOP_MPS: f32 = 2.2;
const MASS_SCRAMBLE_SPIN_RAD_S: f32 = 4.8;
const MJOLNIR_PIN_MASS_KG: f32 = 10_000.0;
const PROP_HOVER_MAX_SPEED_MPS: f32 = 28.0;
const PROP_HOVER_VEL_BLEND_RATE_PER_S: f32 = 12.0;
const PROP_HOVER_ANGULAR_DAMP_FACTOR: f32 = 0.88;
const PROP_HOVER_GRAVITY_COMP_MPS2: f32 = 9.8;
const PROP_PORTAL_MIN_COOLDOWN_SECS: f32 = 0.15;
const PROP_PORTAL_EXIT_Y_MIN_M: f32 = 0.10;
const PROP_PORTAL_EXIT_Y_MAX_M: f32 = 1.25;
const PROP_SLIPSTREAM_VEL_BLEND_RATE_PER_S: f32 = 8.5;
const PROP_SLIPSTREAM_INWARD_WEIGHT: f32 = 0.68;
const PROP_SLIPSTREAM_FORWARD_WEIGHT: f32 = 0.55;
const PROP_SLIPSTREAM_LIFT_BIAS: f32 = 0.18;
const PROP_SLIPSTREAM_SPIN_RAD_S: f32 = 4.5;
const CONE_COLLECT_STACK_CAP: usize = 128;

// Pack 3 wearable hook tuning constants (SI units).
const POLTERGEIST_MAX_PROPS: usize = 6;
const POLTERGEIST_HOP_INTERVAL_SECS: f32 = 0.48;
const POLTERGEIST_HOP_STAGGER_SECS: f32 = 0.08;
const POLTERGEIST_HOP_SPEED_MPS: f32 = 8.4;
const POLTERGEIST_HOP_UP_MPS: f32 = 5.2;
const POLTERGEIST_HOP_SPIN_RAD_S: f32 = 6.8;
const PROP_FLATTEN_TARGET_Y_SCALE: f32 = 0.18;
const PROP_FLATTEN_APPLY_RATE_PER_S: f32 = 16.0;
const PROP_FLATTEN_RESTORE_RATE_PER_S: f32 = 6.5;
const PROP_MAX_BALLOONS: u8 = 5;
const PROP_BALLOON_BASE_GRAVITY_SCALE: f32 = -0.22;
const PROP_BALLOON_PER_EXTRA_GRAVITY_SCALE: f32 = -0.16;
const PROP_BALLOON_NUDGE_UP_MPS: f32 = 2.4;
const PROP_BALLOON_MAX_RISE_SPEED_MPS: f32 = 4.2;
const PROP_BALLOON_HORIZ_DAMP_PER_S: f32 = 0.65;
const RUBBER_BOUNCE_RESTITUTION: f32 = 0.95;
const RUBBER_BOUNCE_FRICTION: f32 = 0.25;
const RUBBER_BOUNCE_LINEAR_DAMP: f32 = 0.04;
const RUBBER_BOUNCE_ANGULAR_DAMP: f32 = 0.08;
const RUBBER_BOUNCE_IMPULSE_UP_MPS: f32 = 8.5;
const RUBBER_BOUNCE_IMPULSE_HORIZ_MPS: f32 = 3.2;
const RUBBER_BOUNCE_SPIN_RAD_S: f32 = 7.5;
const SLICK_LANE_SIDE_SLIP_WEIGHT: f32 = 0.38;
const SLICK_LANE_LIFT_BIAS: f32 = 0.10;
const SIDEWAYS_GRAVITY_COUNTER_Y_MPS2: f32 = 6.5;
const SIDEWAYS_GRAVITY_SPIN_RAD_S: f32 = 3.8;
const WINCH_LIFT_BIAS: f32 = 0.24;
const WINCH_SPIN_RAD_S: f32 = 6.5;

/// Canonical ordered list of every `PropKind` variant baked into `res://scenes/props/`.
pub const ALL_PROP_KINDS: [PropKind; 45] = [
    PropKind::MarbleBust,
    PropKind::Painting,
    PropKind::VelvetStanchion,
    PropKind::GlassCase,
    PropKind::CoffeeCup,
    PropKind::Apple,
    PropKind::AppleBasket,
    PropKind::CiderBarrel,
    PropKind::HayBale,
    PropKind::MilkCan,
    PropKind::SeafoodCrate,
    PropKind::FloppyFish,
    PropKind::ShoppingCart,
    PropKind::CanStack,
    PropKind::BeachBall,
    PropKind::GrillProp,
    PropKind::RedSoloCupProp,
    PropKind::PlanetOrb,
    PropKind::ModelShip,
    PropKind::Cannonball,
    PropKind::Barrel,
    PropKind::GolfBall,
    PropKind::PottedPlant,
    PropKind::Instrument,
    PropKind::Balloon,
    PropKind::TrafficCone,
    PropKind::TrashCan,
    PropKind::PizzaBox,
    PropKind::Pumpkin,
    PropKind::PieTray,
    PropKind::Skateboard,
    PropKind::Suitcase,
    PropKind::LogBundle,
    PropKind::SoccerBall,
    PropKind::PicnicBasket,
    PropKind::StoryRustyLadle,
    PropKind::StoryCrackedTeacup,
    PropKind::StoryOldPhoto,
    PropKind::StoryGlowingTrophy,
    PropKind::PuddleCone,
    PropKind::ChecklistBoard,
    PropKind::PinkFlamingo,
    PropKind::BlankWhiteCube,
    PropKind::LawnChair,
    PropKind::PaperAirplane,
];

/// Unique `snake_case` metadata slug and filename stem for a `PropKind`.
pub fn prop_kind_slug(kind: PropKind) -> &'static str {
    match kind {
        PropKind::MarbleBust => "marble_bust",
        PropKind::Painting => "painting",
        PropKind::VelvetStanchion => "velvet_stanchion",
        PropKind::GlassCase => "glass_case",
        PropKind::CoffeeCup => "coffee_cup",
        PropKind::Apple => "apple",
        PropKind::AppleBasket => "apple_basket",
        PropKind::CiderBarrel => "cider_barrel",
        PropKind::HayBale => "hay_bale",
        PropKind::MilkCan => "milk_can",
        PropKind::SeafoodCrate => "seafood_crate",
        PropKind::FloppyFish => "floppy_fish",
        PropKind::ShoppingCart => "shopping_cart",
        PropKind::CanStack => "can_stack",
        PropKind::BeachBall => "beach_ball",
        PropKind::GrillProp => "grill_prop",
        PropKind::RedSoloCupProp => "red_solo_cup_prop",
        PropKind::PlanetOrb => "planet_orb",
        PropKind::ModelShip => "model_ship",
        PropKind::Cannonball => "cannonball",
        PropKind::Barrel => "barrel",
        PropKind::GolfBall => "golf_ball",
        PropKind::PottedPlant => "potted_plant",
        PropKind::Instrument => "instrument",
        PropKind::Balloon => "balloon",
        PropKind::TrafficCone => "traffic_cone",
        PropKind::TrashCan => "trash_can",
        PropKind::PizzaBox => "pizza_box",
        PropKind::Pumpkin => "pumpkin",
        PropKind::PieTray => "pie_tray",
        PropKind::Skateboard => "skateboard",
        PropKind::Suitcase => "suitcase",
        PropKind::LogBundle => "log_bundle",
        PropKind::SoccerBall => "soccer_ball",
        PropKind::PicnicBasket => "picnic_basket",
        PropKind::StoryRustyLadle => "story_rusty_ladle",
        PropKind::StoryCrackedTeacup => "story_cracked_teacup",
        PropKind::StoryOldPhoto => "story_old_photo",
        PropKind::StoryGlowingTrophy => "story_glowing_trophy",
        PropKind::PuddleCone => "puddle_cone",
        PropKind::ChecklistBoard => "checklist_board",
        PropKind::PinkFlamingo => "pink_flamingo",
        PropKind::BlankWhiteCube => "blank_white_cube",
        PropKind::LawnChair => "lawn_chair",
        PropKind::PaperAirplane => "paper_airplane",
    }
}

/// Resolve a `metadata/prop_kind` slug back into a canonical `PropKind`.
pub fn prop_kind_from_slug(slug: &str) -> Option<PropKind> {
    match slug {
        "marble_bust" => Some(PropKind::MarbleBust),
        "painting" => Some(PropKind::Painting),
        "velvet_stanchion" => Some(PropKind::VelvetStanchion),
        "glass_case" => Some(PropKind::GlassCase),
        "coffee_cup" => Some(PropKind::CoffeeCup),
        "apple" => Some(PropKind::Apple),
        "apple_basket" => Some(PropKind::AppleBasket),
        "cider_barrel" => Some(PropKind::CiderBarrel),
        "hay_bale" => Some(PropKind::HayBale),
        "milk_can" => Some(PropKind::MilkCan),
        "seafood_crate" => Some(PropKind::SeafoodCrate),
        "floppy_fish" => Some(PropKind::FloppyFish),
        "shopping_cart" => Some(PropKind::ShoppingCart),
        "can_stack" => Some(PropKind::CanStack),
        "beach_ball" => Some(PropKind::BeachBall),
        "grill_prop" => Some(PropKind::GrillProp),
        "red_solo_cup_prop" => Some(PropKind::RedSoloCupProp),
        "planet_orb" => Some(PropKind::PlanetOrb),
        "model_ship" => Some(PropKind::ModelShip),
        "cannonball" => Some(PropKind::Cannonball),
        "barrel" => Some(PropKind::Barrel),
        "golf_ball" => Some(PropKind::GolfBall),
        "potted_plant" => Some(PropKind::PottedPlant),
        "instrument" => Some(PropKind::Instrument),
        "balloon" => Some(PropKind::Balloon),
        "traffic_cone" => Some(PropKind::TrafficCone),
        "trash_can" => Some(PropKind::TrashCan),
        "pizza_box" => Some(PropKind::PizzaBox),
        "pumpkin" => Some(PropKind::Pumpkin),
        "pie_tray" => Some(PropKind::PieTray),
        "skateboard" => Some(PropKind::Skateboard),
        "suitcase" => Some(PropKind::Suitcase),
        "log_bundle" => Some(PropKind::LogBundle),
        "soccer_ball" => Some(PropKind::SoccerBall),
        "picnic_basket" => Some(PropKind::PicnicBasket),
        "story_rusty_ladle" => Some(PropKind::StoryRustyLadle),
        "story_cracked_teacup" => Some(PropKind::StoryCrackedTeacup),
        "story_old_photo" => Some(PropKind::StoryOldPhoto),
        "story_glowing_trophy" => Some(PropKind::StoryGlowingTrophy),
        "puddle_cone" => Some(PropKind::PuddleCone),
        "checklist_board" => Some(PropKind::ChecklistBoard),
        "pink_flamingo" => Some(PropKind::PinkFlamingo),
        "blank_white_cube" => Some(PropKind::BlankWhiteCube),
        "lawn_chair" => Some(PropKind::LawnChair),
        "paper_airplane" => Some(PropKind::PaperAirplane),
        _ => None,
    }
}

/// Return canonical `(label, stunt_label, points, mass_kg, hoardable)` metadata for `kind`.
pub fn prop_kind_meta(kind: PropKind) -> (&'static str, &'static str, u32, f32, bool) {
    match kind {
        PropKind::MarbleBust => ("Marble Bust", "ART CRITIC!", 180, 14.0, true),
        PropKind::Painting => ("Painting", "HEIST MASTER!", 150, 4.0, true),
        PropKind::VelvetStanchion => ("Rope Post", "VIP CRASHER!", 60, 5.0, false),
        PropKind::GlassCase => ("Display Case", "SMASH & GRAB!", 160, 10.0, false),
        PropKind::CoffeeCup => ("Coffee Cup", "CAFFEINE SPILL!", 50, 0.8, true),
        PropKind::Apple => ("Apple", "APPLE BANDIT!", 45, 0.7, true),
        PropKind::AppleBasket => ("Apple Basket", "ORCHARD WRECK!", 110, 4.5, true),
        PropKind::CiderBarrel => ("Cider Barrel", "CIDER ROLL!", 100, 9.0, false),
        PropKind::HayBale => ("Hay Bale", "HAYMAKER!", 80, 8.0, false),
        PropKind::MilkCan => ("Milk Can", "MILK RUN!", 70, 3.0, true),
        PropKind::SeafoodCrate => ("Seafood Crate", "CRATE CRASH!", 90, 5.0, false),
        PropKind::FloppyFish => ("Floppy Fish", "FISH AVALANCHE!", 85, 1.5, true),
        PropKind::ShoppingCart => ("Shopping Cart", "AISLE BOWLING!", 110, 6.5, false),
        PropKind::CanStack => ("Can Stack", "STRIKE!", 95, 2.2, true),
        PropKind::BeachBall => ("Beach Ball", "POOL PARTY!", 55, 0.6, true),
        PropKind::GrillProp => ("BBQ Grill", "GRILL FLIP!", 120, 7.0, false),
        PropKind::RedSoloCupProp => ("Solo Cup", "CUP TOWER!", 45, 0.4, true),
        PropKind::PlanetOrb => ("Planet Orb", "ORBITAL OUTLAW!", 150, 4.2, true),
        PropKind::ModelShip => ("Model Ship", "CAPTAIN CHAOS!", 140, 2.8, true),
        PropKind::Cannonball => ("Cannonball", "HEAVY METAL!", 100, 12.0, true),
        PropKind::Barrel => ("Barrel", "BARREL ROLL!", 75, 5.5, false),
        PropKind::GolfBall => ("Golf Ball", "FORE!", 60, 1.1, true),
        PropKind::PottedPlant => ("Potted Plant", "POT SMASH!", 80, 3.6, true),
        PropKind::Instrument => ("Band Instrument", "ENCORE WRECK!", 130, 3.2, true),
        PropKind::Balloon => ("Carnival Balloon", "POP & BOUNCE!", 65, 0.4, true),
        PropKind::TrafficCone => ("Traffic Cone", "CONE FLIP!", 55, 1.4, true),
        PropKind::TrashCan => ("Trash Can", "BIN BOWLING!", 95, 5.8, false),
        PropKind::PizzaBox => ("Pizza Box", "HOT DELIVERY!", 75, 1.2, true),
        PropKind::Pumpkin => ("Pumpkin", "PUMPKIN SMASH!", 85, 4.5, true),
        PropKind::PieTray => ("Pie Tray", "PIE HEIST!", 90, 1.5, true),
        PropKind::Skateboard => ("Skateboard", "KICKFLIP!", 115, 2.6, true),
        PropKind::Suitcase => ("Suitcase", "LUGGAGE LAUNCH!", 110, 6.2, false),
        PropKind::LogBundle => ("Log Bundle", "TIMBER ROLL!", 105, 11.0, false),
        PropKind::SoccerBall => ("Soccer Ball", "GOAL!", 70, 0.7, true),
        PropKind::PicnicBasket => ("Picnic Basket", "PICNIC RAID!", 95, 2.8, true),
        PropKind::StoryRustyLadle => ("Rusty Soup Ladle", "SOUP BANDIT!", 250, 1.4, true),
        PropKind::StoryCrackedTeacup => ("Cracked Teacup", "TEA HEIST!", 260, 0.7, true),
        PropKind::StoryOldPhoto => ("Old Photo", "MEMORY SNATCH!", 280, 0.5, true),
        PropKind::StoryGlowingTrophy => ("Glowing Kid's Trophy", "GRAND PRIZE!", 350, 2.2, true),
        PropKind::PuddleCone => ("Puddle Cone", "SPLASH REBEL!", 60, 1.4, true),
        PropKind::ChecklistBoard => ("Checklist Board", "OFF SCHEDULE!", 90, 2.0, true),
        PropKind::PinkFlamingo => ("Pink Flamingo", "FLOCK YEAH!", 75, 1.3, true),
        PropKind::BlankWhiteCube => ("Blank White Cube", "CURATOR PANIC!", 140, 4.8, true),
        PropKind::LawnChair => ("Lawn Chair", "LOUNGE MODE!", 95, 3.6, false),
        PropKind::PaperAirplane => ("Paper Airplane", "SPECIAL DELIVERY!", 55, 0.25, true),
    }
}

/// Map a canonical story keepsake `PropKind` to its [`ShinyKind`], if any.
pub fn story_shiny_from_prop_kind(kind: PropKind) -> Option<ShinyKind> {
    match kind {
        PropKind::StoryRustyLadle => Some(ShinyKind::RustySoupLadle),
        PropKind::StoryCrackedTeacup => Some(ShinyKind::CrackedTeacup),
        PropKind::StoryOldPhoto => Some(ShinyKind::OldPhoto),
        PropKind::StoryGlowingTrophy => Some(ShinyKind::GlowingKidsTrophy),
        _ => None,
    }
}

/// Map a hoard-delivery label or prop slug to its [`ShinyKind`], delegating to `ShinyKind::from_item_label`.
pub fn story_shiny_from_label(label: &str) -> Option<ShinyKind> {
    ShinyKind::from_item_label(label)
}

/// Unit-scale local Y offset placing a prop's `CollisionShape3D` flush with its visuals.
pub fn prop_collider_offset_y(kind: PropKind) -> f32 {
    match kind {
        PropKind::MarbleBust => 0.10,
        PropKind::VelvetStanchion => 0.04,
        PropKind::GlassCase => 0.0,
        PropKind::ShoppingCart => 0.20,
        PropKind::GrillProp => 0.10,
        PropKind::PottedPlant => 0.12,
        _ => 0.0,
    }
}

/// Canonical `RigidBody3D::gravity_scale` multiplier for floaty vs normal props.
pub fn prop_gravity_scale(kind: PropKind) -> f32 {
    match kind {
        PropKind::Balloon => BALLOON_GRAVITY_SCALE,
        PropKind::BeachBall => BEACH_BALL_GRAVITY_SCALE,
        PropKind::SoccerBall => SOCCER_BALL_GRAVITY_SCALE,
        PropKind::PaperAirplane => PAPER_AIRPLANE_GRAVITY_SCALE,
        _ => DEFAULT_GRAVITY_SCALE,
    }
}

/// Build a reusable Godot `PhysicsMaterial` from a pure-Rust [`PropPhysicsProfile`].
pub fn build_prop_physics_material(profile: PropPhysicsProfile) -> Gd<PhysicsMaterial> {
    let mut mat = PhysicsMaterial::new_gd();
    mat.set_bounce(profile.bounce);
    mat.set_friction(profile.friction);
    mat
}

/// Apply canonical surface, damping, and CCD tuning to a chaos prop `RigidBody3D`.
pub fn apply_prop_physics_profile(
    body: &mut Gd<RigidBody3D>,
    profile: PropPhysicsProfile,
    mat: &Gd<PhysicsMaterial>,
) {
    body.set_physics_material_override(mat);
    body.set_linear_damp(profile.linear_damp);
    body.set_angular_damp(profile.angular_damp);
    body.set_use_continuous_collision_detection(profile.use_ccd);
}

#[inline]
fn vec3_to_arr(v: Vector3) -> [f32; 3] {
    [v.x, v.y, v.z]
}

#[inline]
fn arr_to_vec3(a: [f32; 3]) -> Vector3 {
    Vector3::new(a[0], a[1], a[2])
}

#[inline]
fn arr_is_finite(v: [f32; 3]) -> bool {
    v[0].is_finite() && v[1].is_finite() && v[2].is_finite()
}

#[inline]
fn arr_dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
fn arr_sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
fn arr_cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[inline]
fn arr_normalize_opt(v: [f32; 3]) -> Option<[f32; 3]> {
    if !arr_is_finite(v) {
        return None;
    }
    let lsq = arr_dot(v, v);
    if lsq <= 1e-6 || !lsq.is_finite() {
        return None;
    }
    let inv = lsq.sqrt().recip();
    Some([v[0] * inv, v[1] * inv, v[2] * inv])
}

/// Pure-Rust directional cone impulse + tumble torque for a chaos prop inside `(origin, dir, range_m, half_angle_cos)`.
fn compute_cone_prop_impulse(
    origin: [f32; 3],
    dir: [f32; 3],
    body_pos: [f32; 3],
    range_m: f32,
    half_angle_cos: f32,
    power: f32,
    up_lift: f32,
    mass_kg: f32,
) -> Option<([f32; 3], [f32; 3])> {
    if !arr_is_finite(origin)
        || !arr_is_finite(body_pos)
        || !range_m.is_finite()
        || range_m <= 0.0
        || !half_angle_cos.is_finite()
        || !power.is_finite()
        || power <= 0.0
        || !up_lift.is_finite()
    {
        return None;
    }
    let axis = arr_normalize_opt(dir)?;
    let diff = arr_sub(body_pos, origin);
    let dist_sq = arr_dot(diff, diff);
    if !dist_sq.is_finite() || dist_sq > range_m * range_m {
        return None;
    }
    let dist = dist_sq.sqrt();
    let ang_falloff = if dist > 0.05 {
        let cos_theta = arr_dot(diff, axis) / dist;
        if cos_theta < half_angle_cos {
            return None;
        }
        let span = (1.0 - half_angle_cos).max(1e-3);
        let t = ((cos_theta - half_angle_cos) / span).clamp(0.0, 1.0);
        0.55 + 0.45 * t
    } else {
        1.0
    };
    let dist_falloff = (1.0 - dist / range_m).clamp(CONE_MIN_DIST_FALLOFF, 1.0);
    let push_dir = arr_normalize_opt([
        axis[0],
        axis[1] + up_lift.clamp(-1.0, 2.5),
        axis[2],
    ])
    .unwrap_or([0.0, 1.0, 0.0]);
    let eff_mass = mass_kg
        .max(0.1)
        .clamp(ABILITY_EFF_MASS_MIN_KG, ABILITY_EFF_MASS_MAX_KG);
    let mag = power * dist_falloff * ang_falloff * eff_mass;
    let linear_impulse = [push_dir[0] * mag, push_dir[1] * mag, push_dir[2] * mag];

    let flip_axis = arr_normalize_opt(arr_cross([0.0, 1.0, 0.0], axis)).unwrap_or([1.0, 0.0, 0.0]);
    let torque_mag = (power * dist_falloff * ABILITY_SPIN_TORQUE_FACTOR * (eff_mass * 0.5).sqrt())
        .clamp(0.0, ABILITY_MAX_SPIN_TORQUE_NM);
    let torque_impulse = [
        flip_axis[0] * torque_mag,
        flip_axis[1] * torque_mag,
        flip_axis[2] * torque_mag,
    ];
    Some((linear_impulse, torque_impulse))
}

/// Pure-Rust cylinder-beam impulse + spin torque for a chaos prop intersecting `(origin, dir, range_m, radius_m)`.
fn compute_beam_prop_impulse(
    origin: [f32; 3],
    dir: [f32; 3],
    body_pos: [f32; 3],
    range_m: f32,
    radius_m: f32,
    power: f32,
    mass_kg: f32,
) -> Option<([f32; 3], [f32; 3])> {
    if !arr_is_finite(origin)
        || !arr_is_finite(body_pos)
        || !range_m.is_finite()
        || range_m <= 0.0
        || !radius_m.is_finite()
        || radius_m <= 0.0
        || !power.is_finite()
        || power <= 0.0
    {
        return None;
    }
    let axis = arr_normalize_opt(dir)?;
    let diff = arr_sub(body_pos, origin);
    let along = arr_dot(diff, axis);
    if !along.is_finite() || along < -radius_m * 0.25 || along > range_m {
        return None;
    }
    let clamped_t = along.clamp(0.0, range_m);
    let closest = [
        origin[0] + axis[0] * clamped_t,
        origin[1] + axis[1] * clamped_t,
        origin[2] + axis[2] * clamped_t,
    ];
    let perp = arr_sub(body_pos, closest);
    let perp_sq = arr_dot(perp, perp);
    if !perp_sq.is_finite() || perp_sq > radius_m * radius_m {
        return None;
    }
    let perp_dist = perp_sq.sqrt();
    let rad_falloff = (1.0 - perp_dist / radius_m).clamp(0.35, 1.0);
    let len_falloff = (1.0 - (clamped_t / range_m) * 0.35).clamp(0.65, 1.0);
    let outward = if perp_dist > 0.04 {
        [perp[0] / perp_dist, perp[1] / perp_dist, perp[2] / perp_dist]
    } else {
        [0.0; 3]
    };
    let push_dir = arr_normalize_opt([
        axis[0] + outward[0] * BEAM_OUTWARD_BIAS,
        axis[1] + outward[1] * BEAM_OUTWARD_BIAS + BEAM_LIFT_BIAS,
        axis[2] + outward[2] * BEAM_OUTWARD_BIAS,
    ])
    .unwrap_or(axis);
    let eff_mass = mass_kg
        .max(0.1)
        .clamp(ABILITY_EFF_MASS_MIN_KG, ABILITY_EFF_MASS_MAX_KG);
    let mag = power * rad_falloff * len_falloff * eff_mass;
    let linear_impulse = [push_dir[0] * mag, push_dir[1] * mag, push_dir[2] * mag];

    let flip_axis = arr_normalize_opt(arr_cross([0.0, 1.0, 0.0], axis)).unwrap_or([1.0, 0.0, 0.0]);
    let torque_mag = (power * rad_falloff * ABILITY_SPIN_TORQUE_FACTOR * (eff_mass * 0.5).sqrt())
        .clamp(0.0, ABILITY_MAX_SPIN_TORQUE_NM);
    let torque_impulse = [
        flip_axis[0] * torque_mag,
        flip_axis[1] * torque_mag,
        flip_axis[2] * torque_mag,
    ];
    Some((linear_impulse, torque_impulse))
}

/// Pure-Rust Zero-G bubble buoyancy + gentle orbital swirl velocity step for a chaos prop.
fn compute_zero_g_prop_vel(
    center: [f32; 3],
    body_pos: [f32; 3],
    cur_vel: [f32; 3],
    cur_ang_vel: [f32; 3],
    radius_m: f32,
    lift_mps2: f32,
    dt: f32,
) -> Option<([f32; 3], [f32; 3])> {
    if !arr_is_finite(center)
        || !arr_is_finite(body_pos)
        || !arr_is_finite(cur_vel)
        || !arr_is_finite(cur_ang_vel)
        || !radius_m.is_finite()
        || radius_m <= 0.0
        || !lift_mps2.is_finite()
        || !dt.is_finite()
        || dt <= 0.0
    {
        return None;
    }
    let diff = arr_sub(body_pos, center);
    let dist_sq = arr_dot(diff, diff);
    if !dist_sq.is_finite() || dist_sq > radius_m * radius_m {
        return None;
    }
    let safe_dt = dt.clamp(0.0, 0.1);
    let dist = dist_sq.sqrt();
    let falloff = (1.0 - dist / radius_m).clamp(0.25, 1.0);

    // Buoyant vertical lift: counteract gravity smoothly and taper above gentle float speed.
    let excess_lift = (lift_mps2 - ZERO_G_GRAVITY_COMP_MPS2).max(0.0);
    let base_comp = lift_mps2.min(ZERO_G_GRAVITY_COMP_MPS2).max(0.0);
    let rise_headroom = (1.0 - (cur_vel[1] / ZERO_G_MAX_RISE_SPEED_MPS).max(0.0)).clamp(0.0, 1.0);
    let dv_y = (base_comp + excess_lift * rise_headroom) * falloff * safe_dt;
    let next_vy = if cur_vel[1] > ZERO_G_MAX_RISE_SPEED_MPS {
        cur_vel[1] + (ZERO_G_MAX_RISE_SPEED_MPS - cur_vel[1]) * (2.5 * safe_dt).clamp(0.0, 1.0)
    } else {
        cur_vel[1] + dv_y
    };

    // Subtle horizontal swirl + airy damping so floating props drift weightlessly.
    let h_dist = diff[0].hypot(diff[2]);
    let (swirl_x, swirl_z) = if h_dist > 0.15 {
        (-diff[2] / h_dist, diff[0] / h_dist)
    } else {
        (0.0, 0.0)
    };
    let h_damp = (1.0 - ZERO_G_HORIZ_DAMP_PER_S * safe_dt).clamp(0.75, 1.0);
    let next_vx = cur_vel[0] * h_damp + swirl_x * ZERO_G_SWIRL_ACCEL_MPS2 * falloff * safe_dt;
    let next_vz = cur_vel[2] * h_damp + swirl_z * ZERO_G_SWIRL_ACCEL_MPS2 * falloff * safe_dt;
    let next_vel = clamp_vec3_len([next_vx, next_vy, next_vz], PROP_MAX_SPEED_MPS);

    let spin_sign = if (diff[0] + diff[2]) >= 0.0 { 1.0 } else { -1.0 };
    let next_ang = clamp_vec3_len(
        [
            cur_ang_vel[0] * 0.98 + spin_sign * ZERO_G_SPIN_NUDGE_RAD_S * falloff * safe_dt,
            cur_ang_vel[1] * 0.98 + ZERO_G_SPIN_NUDGE_RAD_S * 0.7 * falloff * safe_dt,
            cur_ang_vel[2] * 0.98 - spin_sign * ZERO_G_SPIN_NUDGE_RAD_S * 0.5 * falloff * safe_dt,
        ],
        ZERO_G_MAX_ANGULAR_RAD_S,
    );
    Some((next_vel, next_ang))
}

/// Pure-Rust MagnetPack vortex pull + orbital swirl velocity step for a chaos prop.
fn compute_magnet_vortex_vel(
    center: [f32; 3],
    body_pos: [f32; 3],
    cur_vel: [f32; 3],
    radius_m: f32,
    pull_speed: f32,
    orbit_speed: f32,
    dt: f32,
) -> Option<[f32; 3]> {
    if !arr_is_finite(center)
        || !arr_is_finite(body_pos)
        || !arr_is_finite(cur_vel)
        || !radius_m.is_finite()
        || radius_m <= 0.0
        || !pull_speed.is_finite()
        || !orbit_speed.is_finite()
        || !dt.is_finite()
        || dt <= 0.0
    {
        return None;
    }
    let diff = arr_sub(body_pos, center);
    let dist_sq = arr_dot(diff, diff);
    if !dist_sq.is_finite() || dist_sq > radius_m * radius_m {
        return None;
    }
    let safe_dt = dt.clamp(0.0, 0.1);
    let h_dist = diff[0].hypot(diff[2]);
    let (rx, rz) = if h_dist > 0.05 {
        (diff[0] / h_dist, diff[2] / h_dist)
    } else {
        (1.0, 0.0)
    };
    let (tx, tz) = (-rz, rx);

    let orbit_ring_m = if orbit_speed.abs() > 1e-3 {
        (radius_m * 0.24).clamp(1.6, 3.2)
    } else {
        0.8
    };
    let radial_err = h_dist - orbit_ring_m;
    let radial_speed = if radial_err > 0.0 {
        -(radial_err / orbit_ring_m.max(1.0)).clamp(0.35, 1.0) * pull_speed
    } else {
        (-radial_err / orbit_ring_m.max(1.0)).clamp(0.0, 0.45) * pull_speed
    };

    let target_y = center[1] + MAGNET_ORBIT_HEIGHT_OFFSET_M;
    let desired_vy = ((target_y - body_pos[1]) * 3.5).clamp(-6.0, 10.0);
    let desired = [
        rx * radial_speed + tx * orbit_speed,
        desired_vy,
        rz * radial_speed + tz * orbit_speed,
    ];
    let alpha = (1.0 - (-MAGNET_VEL_BLEND_RATE_PER_S * safe_dt).exp()).clamp(0.0, 1.0);
    let blended = [
        cur_vel[0] + (desired[0] - cur_vel[0]) * alpha,
        cur_vel[1] + (desired[1] - cur_vel[1]) * alpha,
        cur_vel[2] + (desired[2] - cur_vel[2]) * alpha,
    ];
    Some(clamp_vec3_len(blended, PROP_MAX_SPEED_MPS))
}

/// Pure-Rust front-cone distance score for GrapplePlunger targeting (returns squared distance if in cone).
fn plunger_cone_dist_sq(origin: [f32; 3], axis: [f32; 3], target_pos: [f32; 3], range_m: f32) -> Option<f32> {
    if !arr_is_finite(target_pos) {
        return None;
    }
    let diff = arr_sub(target_pos, origin);
    let dist_sq = arr_dot(diff, diff);
    if !dist_sq.is_finite() || dist_sq > range_m * range_m {
        return None;
    }
    let dist = dist_sq.sqrt();
    if dist <= 0.05 {
        return Some(dist_sq);
    }
    let cos_theta = arr_dot(diff, axis) / dist;
    let min_cos = if dist <= PLUNGER_POINT_BLANK_M {
        0.0
    } else {
        PLUNGER_CONE_HALF_ANGLE_COS
    };
    (cos_theta >= min_cos).then_some(dist_sq)
}

/// Pure-Rust yank velocity + tumble spin launching a prop from `hit_pos` back toward `origin`.
fn compute_plunger_yank_vel(origin: [f32; 3], hit_pos: [f32; 3], pull_speed: f32) -> ([f32; 3], [f32; 3]) {
    let to_origin = arr_sub(origin, hit_pos);
    let base_dir = arr_normalize_opt(to_origin).unwrap_or([0.0, 1.0, 0.0]);
    let launch_dir = arr_normalize_opt([
        base_dir[0],
        base_dir[1] + PLUNGER_YANK_LIFT_BIAS,
        base_dir[2],
    ])
    .unwrap_or([0.0, 1.0, 0.0]);
    let safe_speed = if pull_speed.is_finite() {
        pull_speed.max(0.0)
    } else {
        0.0
    };
    let lin_vel = clamp_vec3_len(
        [
            launch_dir[0] * safe_speed,
            launch_dir[1] * safe_speed,
            launch_dir[2] * safe_speed,
        ],
        PROP_MAX_SPEED_MPS,
    );
    let spin_axis = arr_normalize_opt(arr_cross([0.0, 1.0, 0.0], base_dir)).unwrap_or([1.0, 0.0, 0.0]);
    let ang_vel = [
        spin_axis[0] * PLUNGER_YANK_SPIN_RAD_S,
        spin_axis[1] * PLUNGER_YANK_SPIN_RAD_S,
        spin_axis[2] * PLUNGER_YANK_SPIN_RAD_S,
    ];
    (lin_vel, ang_vel)
}

/// Approximate outer collision radius (`m`) for sticky projectile segment tests against a `PropKind`.
fn prop_approx_hit_radius_m(kind: PropKind) -> f32 {
    match kind {
        PropKind::Apple | PropKind::GolfBall | PropKind::CoffeeCup | PropKind::RedSoloCupProp => {
            0.24
        }
        PropKind::MarbleBust
        | PropKind::GlassCase
        | PropKind::CiderBarrel
        | PropKind::Barrel
        | PropKind::HayBale
        | PropKind::ShoppingCart
        | PropKind::GrillProp
        | PropKind::LogBundle
        | PropKind::Suitcase
        | PropKind::SeafoodCrate => 0.55,
        _ => PROP_DEFAULT_HIT_RADIUS_M,
    }
}

/// Pure-Rust cylinder inclusion test `(origin, dir, range_m, radius_m)` for beam abilities (Shrink Ray).
fn point_inside_beam_cylinder(
    origin: [f32; 3],
    dir: [f32; 3],
    point: [f32; 3],
    range_m: f32,
    radius_m: f32,
) -> bool {
    if !arr_is_finite(origin)
        || !arr_is_finite(point)
        || !range_m.is_finite()
        || range_m <= 0.0
        || !radius_m.is_finite()
        || radius_m <= 0.0
    {
        return false;
    }
    let Some(axis) = arr_normalize_opt(dir) else {
        return false;
    };
    let diff = arr_sub(point, origin);
    let along = arr_dot(diff, axis);
    if !along.is_finite() || along < -radius_m * 0.25 || along > range_m {
        return false;
    }
    let clamped_t = along.clamp(0.0, range_m);
    let closest = [
        origin[0] + axis[0] * clamped_t,
        origin[1] + axis[1] * clamped_t,
        origin[2] + axis[2] * clamped_t,
    ];
    let perp = arr_sub(point, closest);
    let perp_sq = arr_dot(perp, perp);
    perp_sq.is_finite() && perp_sq <= radius_m * radius_m
}

/// Pure-Rust closest-point segment vs. sphere intersection test returning `(t_along_segment, hit_pos)`.
fn segment_sphere_hit(
    start: [f32; 3],
    end: [f32; 3],
    center: [f32; 3],
    hit_radius_m: f32,
) -> Option<(f32, [f32; 3])> {
    if !arr_is_finite(start)
        || !arr_is_finite(end)
        || !arr_is_finite(center)
        || !hit_radius_m.is_finite()
        || hit_radius_m <= 0.0
    {
        return None;
    }
    let seg = arr_sub(end, start);
    let seg_len_sq = arr_dot(seg, seg);
    let t = if seg_len_sq > 1.0e-8 && seg_len_sq.is_finite() {
        (arr_dot(arr_sub(center, start), seg) / seg_len_sq).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let closest = [
        start[0] + seg[0] * t,
        start[1] + seg[1] * t,
        start[2] + seg[2] * t,
    ];
    let delta = arr_sub(closest, center);
    let dist_sq = arr_dot(delta, delta);
    if !dist_sq.is_finite() || dist_sq > hit_radius_m * hit_radius_m {
        return None;
    }
    Some((t, closest))
}

/// Pure-Rust Banana Peel slip impulse & comedic flip torque for a prop within `radius_m`.
fn compute_banana_slip_prop_impulse(
    peel_pos: [f32; 3],
    body_pos: [f32; 3],
    body_vel: [f32; 3],
    radius_m: f32,
    impulse_power: f32,
    mass_kg: f32,
) -> Option<([f32; 3], [f32; 3])> {
    if !arr_is_finite(peel_pos)
        || !arr_is_finite(body_pos)
        || !arr_is_finite(body_vel)
        || !radius_m.is_finite()
        || radius_m <= 0.0
        || !impulse_power.is_finite()
        || impulse_power <= 0.0
    {
        return None;
    }
    let diff = arr_sub(body_pos, peel_pos);
    let dist_sq = arr_dot(diff, diff);
    if !dist_sq.is_finite() || dist_sq > radius_m * radius_m {
        return None;
    }
    let horiz_vel = [body_vel[0], 0.0, body_vel[2]];
    let horiz_away = [diff[0], 0.0, diff[2]];
    let skid_dir = arr_normalize_opt(horiz_vel)
        .or_else(|| arr_normalize_opt(horiz_away))
        .unwrap_or([1.0, 0.0, 0.0]);
    let launch_dir = arr_normalize_opt([
        skid_dir[0],
        PROP_SLIP_UP_LIFT_BIAS,
        skid_dir[2],
    ])
    .unwrap_or([0.0, 1.0, 0.0]);
    let eff_mass = mass_kg
        .max(0.1)
        .clamp(ABILITY_EFF_MASS_MIN_KG, ABILITY_EFF_MASS_MAX_KG);
    let mag = impulse_power * eff_mass;
    let lin_imp = [launch_dir[0] * mag, launch_dir[1] * mag, launch_dir[2] * mag];

    let flip_axis =
        arr_normalize_opt(arr_cross([0.0, 1.0, 0.0], skid_dir)).unwrap_or([1.0, 0.0, 0.0]);
    let torque_mag = (impulse_power * 0.75 * (eff_mass * 0.5).sqrt()).clamp(0.0, PROP_SLIP_SPIN_TORQUE_NM);
    let torque_imp = [
        flip_axis[0] * torque_mag,
        flip_axis[1] * torque_mag,
        flip_axis[2] * torque_mag,
    ];
    Some((lin_imp, torque_imp))
}

/// Pure-Rust shrink timer and smooth visual scale update; returns `true` if `current_scale` changed.
fn step_prop_shrink_scale(
    timer_secs: &mut f32,
    current_scale: &mut f32,
    target_scale: f32,
    dt: f32,
) -> bool {
    if !dt.is_finite() || dt <= 0.0 {
        return false;
    }
    let prev = *current_scale;
    if *timer_secs > 0.0 {
        *timer_secs = (*timer_secs - dt).max(0.0);
        let safe_target = target_scale.clamp(PROP_SHRINK_MIN_SCALE, 1.0);
        let alpha = (PROP_SHRINK_APPLY_RATE_PER_S * dt).clamp(0.0, 1.0);
        *current_scale += (safe_target - *current_scale) * alpha;
        if (*current_scale - safe_target).abs() < 0.002 {
            *current_scale = safe_target;
        }
    } else if (*current_scale - 1.0).abs() > 0.001 {
        let alpha = (PROP_SHRINK_RESTORE_RATE_PER_S * dt).clamp(0.0, 1.0);
        *current_scale += (1.0 - *current_scale) * alpha;
        if (*current_scale - 1.0).abs() < 0.004 {
            *current_scale = 1.0;
        }
    }
    (*current_scale - prev).abs() > 1.0e-5
}

/// Pure-Rust cone distance check returning squared distance if `target_pos` lies inside
/// `(origin, axis, range_m, half_angle_cos)`.
fn cone_target_dist_sq(
    origin: [f32; 3],
    axis: [f32; 3],
    target_pos: [f32; 3],
    range_m: f32,
    half_angle_cos: f32,
) -> Option<f32> {
    if !arr_is_finite(origin)
        || !arr_is_finite(target_pos)
        || !range_m.is_finite()
        || range_m <= 0.0
        || !half_angle_cos.is_finite()
    {
        return None;
    }
    let diff = arr_sub(target_pos, origin);
    let dist_sq = arr_dot(diff, diff);
    if !dist_sq.is_finite() || dist_sq > range_m * range_m {
        return None;
    }
    let dist = dist_sq.sqrt();
    if dist <= 0.05 {
        return Some(dist_sq);
    }
    let cos_theta = arr_dot(diff, axis) / dist;
    (cos_theta >= half_angle_cos).then_some(dist_sq)
}

/// Zero-allocation sorted top-K insertion into a stack buffer ordered by ascending `dist_sq`.
fn insert_nearest_candidate(
    buf: &mut [(f32, u64)],
    len: &mut usize,
    cap: usize,
    dist_sq: f32,
    id: u64,
) {
    let limit = cap.min(buf.len());
    if limit == 0 || !dist_sq.is_finite() {
        return;
    }
    if *len >= limit && dist_sq >= buf[limit - 1].0 {
        return;
    }
    let mut insert_at = (*len).min(limit - 1);
    while insert_at > 0 && dist_sq < buf[insert_at - 1].0 {
        if insert_at < limit {
            buf[insert_at] = buf[insert_at - 1];
        }
        insert_at -= 1;
    }
    buf[insert_at] = (dist_sq, id);
    if *len < limit {
        *len += 1;
    }
}

/// Pure-Rust Mass-Scrambler inversion: heavy props (`>= 4 kg`) become floaty helium-light,
/// light props (`< 4 kg`) become comical anvil-heavy bricks.
fn compute_scrambled_mass_and_gravity(base_mass_kg: f32) -> (f32, f32) {
    let safe_mass = if base_mass_kg.is_finite() {
        base_mass_kg.max(0.1)
    } else {
        1.0
    };
    if safe_mass >= MASS_SCRAMBLE_HEAVY_THRESHOLD_KG {
        let feather_kg = (3.0 / safe_mass)
            .clamp(MASS_SCRAMBLE_LIGHT_MASS_MIN_KG, MASS_SCRAMBLE_LIGHT_MASS_MAX_KG);
        (feather_kg, MASS_SCRAMBLE_FLOAT_GRAVITY_SCALE)
    } else {
        let anvil_kg = (24.0 / safe_mass.max(0.4))
            .clamp(MASS_SCRAMBLE_HEAVY_MASS_MIN_KG, MASS_SCRAMBLE_HEAVY_MASS_MAX_KG);
        (anvil_kg, MASS_SCRAMBLE_ANVIL_GRAVITY_SCALE)
    }
}

/// Pure-Rust smooth velocity pull toward `target_pos` for Psi-Crane, Bubble Lift, and Katamari.
fn compute_prop_hover_vel(
    cur_pos: [f32; 3],
    cur_vel: [f32; 3],
    target_pos: [f32; 3],
    pull_gain: f32,
    gravity_scale: f32,
    time_scale: f32,
) -> Option<[f32; 3]> {
    if !arr_is_finite(cur_pos)
        || !arr_is_finite(cur_vel)
        || !arr_is_finite(target_pos)
        || !pull_gain.is_finite()
        || pull_gain <= 0.0
    {
        return None;
    }
    let safe_scale = sanitize_time_scale(time_scale);
    let max_speed = PROP_HOVER_MAX_SPEED_MPS.min(PROP_MAX_SPEED_MPS) * safe_scale;
    let diff = arr_sub(target_pos, cur_pos);
    let desired = clamp_vec3_len(
        [
            diff[0] * pull_gain * safe_scale,
            diff[1] * pull_gain * safe_scale,
            diff[2] * pull_gain * safe_scale,
        ],
        max_speed,
    );
    let blend_rate = (PROP_HOVER_VEL_BLEND_RATE_PER_S * safe_scale).max(2.0);
    let alpha = (1.0 - (-blend_rate * FIXED_PHYSICS_DT_SECS).exp()).clamp(0.0, 1.0);
    let safe_grav = if gravity_scale.is_finite() {
        gravity_scale.clamp(0.0, 3.0)
    } else {
        1.0
    };
    let grav_comp = PROP_HOVER_GRAVITY_COMP_MPS2 * safe_grav * FIXED_PHYSICS_DT_SECS;
    let blended = [
        cur_vel[0] + (desired[0] - cur_vel[0]) * alpha,
        cur_vel[1] + (desired[1] - cur_vel[1]) * alpha + grav_comp,
        cur_vel[2] + (desired[2] - cur_vel[2]) * alpha,
    ];
    Some(clamp_vec3_len(blended, PROP_MAX_SPEED_MPS * safe_scale))
}

/// Pure-Rust portal entry check returning destination exit position if `body_pos` lies within
/// `radius_m` of either `portal_a` or `portal_b`.
fn compute_portal_teleport_pos(
    body_pos: [f32; 3],
    portal_a: [f32; 3],
    portal_b: [f32; 3],
    radius_m: f32,
) -> Option<[f32; 3]> {
    if !arr_is_finite(body_pos)
        || !arr_is_finite(portal_a)
        || !arr_is_finite(portal_b)
        || !radius_m.is_finite()
        || radius_m <= 0.0
    {
        return None;
    }
    let da = arr_sub(body_pos, portal_a);
    let db = arr_sub(body_pos, portal_b);
    let da_sq = arr_dot(da, da);
    let db_sq = arr_dot(db, db);
    let r_sq = radius_m * radius_m;
    let (src, dst) = if da_sq <= r_sq && db_sq <= r_sq {
        if da_sq <= db_sq {
            (portal_a, portal_b)
        } else {
            (portal_b, portal_a)
        }
    } else if da_sq <= r_sq {
        (portal_a, portal_b)
    } else if db_sq <= r_sq {
        (portal_b, portal_a)
    } else {
        return None;
    };
    let y_off = (body_pos[1] - src[1]).clamp(PROP_PORTAL_EXIT_Y_MIN_M, PROP_PORTAL_EXIT_Y_MAX_M);
    Some([dst[0], dst[1] + y_off, dst[2]])
}

/// Pure-Rust Mach-Blur slipstream wake draft / Roomba omnidirectional suction velocity step.
fn compute_slipstream_pull_vel(
    center: [f32; 3],
    dir: [f32; 3],
    body_pos: [f32; 3],
    cur_vel: [f32; 3],
    radius_m: f32,
    pull_speed: f32,
    dt: f32,
) -> Option<[f32; 3]> {
    if !arr_is_finite(center)
        || !arr_is_finite(body_pos)
        || !arr_is_finite(cur_vel)
        || !radius_m.is_finite()
        || radius_m <= 0.0
        || !pull_speed.is_finite()
        || pull_speed <= 0.0
        || !dt.is_finite()
        || dt <= 0.0
    {
        return None;
    }
    let to_center = arr_sub(center, body_pos);
    let dist_sq = arr_dot(to_center, to_center);
    if !dist_sq.is_finite() || dist_sq > radius_m * radius_m {
        return None;
    }
    let dist = dist_sq.sqrt();
    let falloff = (1.0 - dist / radius_m).clamp(0.28, 1.0);
    let inward = if dist > 0.08 {
        [
            to_center[0] / dist,
            to_center[1] / dist,
            to_center[2] / dist,
        ]
    } else {
        [0.0; 3]
    };
    let combined = if let Some(axis) = arr_normalize_opt(dir) {
        [
            inward[0] * PROP_SLIPSTREAM_INWARD_WEIGHT + axis[0] * PROP_SLIPSTREAM_FORWARD_WEIGHT,
            inward[1] * PROP_SLIPSTREAM_INWARD_WEIGHT
                + axis[1] * PROP_SLIPSTREAM_FORWARD_WEIGHT
                + PROP_SLIPSTREAM_LIFT_BIAS,
            inward[2] * PROP_SLIPSTREAM_INWARD_WEIGHT + axis[2] * PROP_SLIPSTREAM_FORWARD_WEIGHT,
        ]
    } else {
        [inward[0], inward[1] + PROP_SLIPSTREAM_LIFT_BIAS, inward[2]]
    };
    let pull_dir = arr_normalize_opt(combined).unwrap_or([0.0, 1.0, 0.0]);
    let speed = pull_speed * falloff;
    let desired = [pull_dir[0] * speed, pull_dir[1] * speed, pull_dir[2] * speed];
    let safe_dt = dt.clamp(0.0, 0.1);
    let alpha = (1.0 - (-PROP_SLIPSTREAM_VEL_BLEND_RATE_PER_S * safe_dt).exp()).clamp(0.0, 1.0);
    let blended = [
        cur_vel[0] + (desired[0] - cur_vel[0]) * alpha,
        cur_vel[1] + (desired[1] - cur_vel[1]) * alpha,
        cur_vel[2] + (desired[2] - cur_vel[2]) * alpha,
    ];
    Some(clamp_vec3_len(blended, PROP_MAX_SPEED_MPS))
}

/// Zero-allocation sorted top-K insertion into a stack buffer of `(dist_sq, prop_index)`.
fn insert_nearest_prop_index(
    buf: &mut [(f32, usize)],
    len: &mut usize,
    cap: usize,
    dist_sq: f32,
    idx: usize,
) {
    let limit = cap.min(buf.len());
    if limit == 0 || !dist_sq.is_finite() {
        return;
    }
    if *len >= limit && dist_sq >= buf[limit - 1].0 {
        return;
    }
    let mut insert_at = (*len).min(limit - 1);
    while insert_at > 0 && dist_sq < buf[insert_at - 1].0 {
        if insert_at < limit {
            buf[insert_at] = buf[insert_at - 1];
        }
        insert_at -= 1;
    }
    buf[insert_at] = (dist_sq, idx);
    if *len < limit {
        *len += 1;
    }
}

/// Pure-Rust negative/buoyant gravity scale for a chaos prop lifted by `1..=5` helium balloons.
fn compute_prop_balloon_gravity_scale(balloon_count: u8) -> f32 {
    if balloon_count == 0 {
        return DEFAULT_GRAVITY_SCALE;
    }
    let clamped = balloon_count.min(PROP_MAX_BALLOONS);
    (PROP_BALLOON_BASE_GRAVITY_SCALE
        + PROP_BALLOON_PER_EXTRA_GRAVITY_SCALE * (clamped - 1) as f32)
        .clamp(-0.90, -0.15)
}

/// Pure-Rust canonical gravity scale resolving balloon buoyancy, mass scramble, and default kind.
fn effective_prop_gravity_scale(
    kind: PropKind,
    base_mass_kg: f32,
    mass_scramble_active: bool,
    balloon_count: u8,
) -> f32 {
    if balloon_count > 0 {
        compute_prop_balloon_gravity_scale(balloon_count)
    } else if mass_scramble_active {
        compute_scrambled_mass_and_gravity(base_mass_kg).1
    } else {
        prop_gravity_scale(kind)
    }
}

/// Pure-Rust pancake flatten timer and smooth Y-scale interpolation (`0.18` -> `1.0`); returns
/// `true` when `current_y_scale` changed.
fn step_prop_flatten_y_scale(
    timer_secs: &mut f32,
    current_y_scale: &mut f32,
    dt: f32,
) -> bool {
    if !dt.is_finite() || dt <= 0.0 {
        return false;
    }
    let prev = *current_y_scale;
    if *timer_secs > 0.0 {
        *timer_secs = (*timer_secs - dt).max(0.0);
        let alpha = (PROP_FLATTEN_APPLY_RATE_PER_S * dt).clamp(0.0, 1.0);
        *current_y_scale += (PROP_FLATTEN_TARGET_Y_SCALE - *current_y_scale) * alpha;
        if (*current_y_scale - PROP_FLATTEN_TARGET_Y_SCALE).abs() < 0.002 {
            *current_y_scale = PROP_FLATTEN_TARGET_Y_SCALE;
        }
    } else if (*current_y_scale - 1.0).abs() > 0.001 {
        let alpha = (PROP_FLATTEN_RESTORE_RATE_PER_S * dt).clamp(0.0, 1.0);
        *current_y_scale += (1.0 - *current_y_scale) * alpha;
        if (*current_y_scale - 1.0).abs() < 0.004 {
            *current_y_scale = 1.0;
        }
    }
    (*current_y_scale - prev).abs() > 1.0e-5
}

/// Pure-Rust poltergeist aggressive hop velocity and spooky tumble spin toward `target_pos`.
fn compute_poltergeist_hop_vel(
    prop_pos: [f32; 3],
    target_pos: [f32; 3],
    mass_kg: f32,
) -> ([f32; 3], [f32; 3]) {
    let to_target = if arr_is_finite(prop_pos) && arr_is_finite(target_pos) {
        [target_pos[0] - prop_pos[0], 0.0, target_pos[2] - prop_pos[2]]
    } else {
        [0.0, 0.0, -1.0]
    };
    let dir = arr_normalize_opt(to_target).unwrap_or([0.0, 0.0, -1.0]);
    let safe_mass = if mass_kg.is_finite() {
        mass_kg.max(0.4)
    } else {
        2.0
    };
    let mass_factor = (2.6 / safe_mass).sqrt().clamp(0.65, 1.25);
    let horiz_speed = POLTERGEIST_HOP_SPEED_MPS * mass_factor;
    let up_speed = POLTERGEIST_HOP_UP_MPS * mass_factor.min(1.12);
    let lin_vel = clamp_vec3_len(
        [dir[0] * horiz_speed, up_speed, dir[2] * horiz_speed],
        PROP_MAX_SPEED_MPS,
    );
    let spin_axis = arr_normalize_opt(arr_cross([0.0, 1.0, 0.0], dir)).unwrap_or([1.0, 0.0, 0.0]);
    let ang_vel = clamp_vec3_len(
        [
            spin_axis[0] * POLTERGEIST_HOP_SPIN_RAD_S,
            POLTERGEIST_HOP_SPIN_RAD_S * 0.45,
            spin_axis[2] * POLTERGEIST_HOP_SPIN_RAD_S,
        ],
        PROP_MAX_ANGULAR_SPEED_RAD_S,
    );
    (lin_vel, ang_vel)
}

/// Pure-Rust slick-lane sideways slip impulse + tumble torque for props inside `(center, radius_m)`.
fn compute_slick_lane_prop_impulse(
    center: [f32; 3],
    slide_dir: [f32; 3],
    body_pos: [f32; 3],
    radius_m: f32,
    power: f32,
    mass_kg: f32,
) -> Option<([f32; 3], [f32; 3])> {
    if !arr_is_finite(center)
        || !arr_is_finite(body_pos)
        || !radius_m.is_finite()
        || radius_m <= 0.0
        || !power.is_finite()
        || power < 0.0
    {
        return None;
    }
    let diff = arr_sub(body_pos, center);
    let dist_sq = arr_dot(diff, diff);
    if !dist_sq.is_finite() || dist_sq > radius_m * radius_m {
        return None;
    }
    let dist = dist_sq.sqrt();
    let falloff = (1.0 - dist / radius_m).clamp(0.32, 1.0);
    let lane_axis = arr_normalize_opt([slide_dir[0], 0.0, slide_dir[2]])
        .or_else(|| arr_normalize_opt([diff[0], 0.0, diff[2]]))
        .unwrap_or([1.0, 0.0, 0.0]);
    let side_axis = [-lane_axis[2], 0.0, lane_axis[0]];
    let side_sign = if arr_dot(diff, side_axis) >= 0.0 {
        1.0
    } else {
        -1.0
    };
    let push_dir = arr_normalize_opt([
        lane_axis[0] + side_axis[0] * side_sign * SLICK_LANE_SIDE_SLIP_WEIGHT,
        SLICK_LANE_LIFT_BIAS,
        lane_axis[2] + side_axis[2] * side_sign * SLICK_LANE_SIDE_SLIP_WEIGHT,
    ])
    .unwrap_or(lane_axis);
    let eff_mass = mass_kg
        .max(0.1)
        .clamp(ABILITY_EFF_MASS_MIN_KG, ABILITY_EFF_MASS_MAX_KG);
    let mag = power * falloff * eff_mass;
    let lin_imp = [push_dir[0] * mag, push_dir[1] * mag, push_dir[2] * mag];
    let torque_mag = (power * falloff * 0.72 * (eff_mass * 0.5).sqrt())
        .clamp(0.0, ABILITY_MAX_SPIN_TORQUE_NM);
    let torque_imp = [
        side_axis[0] * torque_mag * 0.45,
        side_sign * torque_mag,
        side_axis[2] * torque_mag * 0.45,
    ];
    Some((lin_imp, torque_imp))
}

/// Pure-Rust Horizon-Flipper sideways gravity pull velocity step for a chaos prop.
fn compute_sideways_gravity_prop_vel(
    center: [f32; 3],
    body_pos: [f32; 3],
    cur_vel: [f32; 3],
    cur_ang_vel: [f32; 3],
    radius_m: f32,
    accel: [f32; 3],
    dt: f32,
) -> Option<([f32; 3], [f32; 3])> {
    if !arr_is_finite(center)
        || !arr_is_finite(body_pos)
        || !arr_is_finite(cur_vel)
        || !arr_is_finite(cur_ang_vel)
        || !arr_is_finite(accel)
        || !radius_m.is_finite()
        || radius_m <= 0.0
        || !dt.is_finite()
        || dt <= 0.0
    {
        return None;
    }
    let accel_dir = arr_normalize_opt(accel)?;
    let diff = arr_sub(body_pos, center);
    let dist_sq = arr_dot(diff, diff);
    if !dist_sq.is_finite() || dist_sq > radius_m * radius_m {
        return None;
    }
    let safe_dt = dt.clamp(0.0, 0.1);
    let dist = dist_sq.sqrt();
    let falloff = (1.0 - dist / radius_m).clamp(0.30, 1.0);
    let horiz_ratio = accel_dir[0].hypot(accel_dir[2]).clamp(0.0, 1.0);
    let counter_y = SIDEWAYS_GRAVITY_COUNTER_Y_MPS2 * horiz_ratio;
    let next_vel = clamp_vec3_len(
        [
            cur_vel[0] + accel[0] * falloff * safe_dt,
            cur_vel[1] + (accel[1] + counter_y) * falloff * safe_dt,
            cur_vel[2] + accel[2] * falloff * safe_dt,
        ],
        PROP_MAX_SPEED_MPS,
    );
    let roll_axis =
        arr_normalize_opt(arr_cross([0.0, 1.0, 0.0], accel_dir)).unwrap_or([1.0, 0.0, 0.0]);
    let next_ang = clamp_vec3_len(
        [
            cur_ang_vel[0] * 0.96 + roll_axis[0] * SIDEWAYS_GRAVITY_SPIN_RAD_S * falloff * safe_dt,
            cur_ang_vel[1] * 0.96,
            cur_ang_vel[2] * 0.96 + roll_axis[2] * SIDEWAYS_GRAVITY_SPIN_RAD_S * falloff * safe_dt,
        ],
        PROP_MAX_ANGULAR_SPEED_RAD_S,
    );
    Some((next_vel, next_ang))
}

/// Pure-Rust Hyper-Winch plasma bungee velocities slamming two props together toward their midpoint.
fn compute_winch_slam_velocities(
    pos_a: [f32; 3],
    vel_a: [f32; 3],
    mass_a: f32,
    pos_b: [f32; 3],
    vel_b: [f32; 3],
    mass_b: f32,
    pull_speed: f32,
) -> Option<([f32; 3], [f32; 3], [f32; 3], [f32; 3])> {
    if !arr_is_finite(pos_a)
        || !arr_is_finite(vel_a)
        || !arr_is_finite(pos_b)
        || !arr_is_finite(vel_b)
        || !pull_speed.is_finite()
        || pull_speed <= 0.0
    {
        return None;
    }
    let a_to_b = arr_normalize_opt(arr_sub(pos_b, pos_a)).unwrap_or([1.0, 0.0, 0.0]);
    let eff_a = mass_a
        .max(0.2)
        .clamp(ABILITY_EFF_MASS_MIN_KG, ABILITY_EFF_MASS_MAX_KG);
    let eff_b = mass_b
        .max(0.2)
        .clamp(ABILITY_EFF_MASS_MIN_KG, ABILITY_EFF_MASS_MAX_KG);
    let total = (eff_a + eff_b).max(0.1);
    let weight_a = (eff_b / total).clamp(0.35, 0.65) * 2.0;
    let weight_b = (eff_a / total).clamp(0.35, 0.65) * 2.0;
    let dir_a = arr_normalize_opt([a_to_b[0], a_to_b[1] + WINCH_LIFT_BIAS, a_to_b[2]])
        .unwrap_or([0.0, 1.0, 0.0]);
    let dir_b = arr_normalize_opt([-a_to_b[0], -a_to_b[1] + WINCH_LIFT_BIAS, -a_to_b[2]])
        .unwrap_or([0.0, 1.0, 0.0]);
    let speed_a = pull_speed * weight_a;
    let speed_b = pull_speed * weight_b;
    let next_vel_a = clamp_vec3_len(
        [
            vel_a[0] * 0.25 + dir_a[0] * speed_a,
            vel_a[1] * 0.25 + dir_a[1] * speed_a,
            vel_a[2] * 0.25 + dir_a[2] * speed_a,
        ],
        PROP_MAX_SPEED_MPS,
    );
    let next_vel_b = clamp_vec3_len(
        [
            vel_b[0] * 0.25 + dir_b[0] * speed_b,
            vel_b[1] * 0.25 + dir_b[1] * speed_b,
            vel_b[2] * 0.25 + dir_b[2] * speed_b,
        ],
        PROP_MAX_SPEED_MPS,
    );
    let spin_axis =
        arr_normalize_opt(arr_cross([0.0, 1.0, 0.0], a_to_b)).unwrap_or([1.0, 0.0, 0.0]);
    let ang_a = [
        spin_axis[0] * WINCH_SPIN_RAD_S,
        WINCH_SPIN_RAD_S * 0.35,
        spin_axis[2] * WINCH_SPIN_RAD_S,
    ];
    let ang_b = [
        -spin_axis[0] * WINCH_SPIN_RAD_S,
        -WINCH_SPIN_RAD_S * 0.35,
        -spin_axis[2] * WINCH_SPIN_RAD_S,
    ];
    Some((next_vel_a, ang_a, next_vel_b, ang_b))
}

fn apply_prop_visual_scale(p: &mut ChaosProp) {
    if let Some(vis) = &mut p.visual_node
        && vis.is_instance_valid()
    {
        vis.set_scale(Vector3::new(
            p.base_visual_scale.x * p.current_shrink_scale,
            p.base_visual_scale.y * p.current_shrink_scale * p.current_flatten_y_scale,
            p.base_visual_scale.z * p.current_shrink_scale,
        ));
    }
}

fn restore_prop_material_state(
    body: &mut Gd<RigidBody3D>,
    kind: PropKind,
    icy_active: bool,
    bouncy_active: bool,
    physics_materials: &HashMap<PropMaterialKey, Gd<PhysicsMaterial>>,
    icy_mat: &Gd<PhysicsMaterial>,
    bouncy_mat: &Gd<PhysicsMaterial>,
) {
    if bouncy_active {
        body.set_physics_material_override(bouncy_mat);
        body.set_linear_damp(RUBBER_BOUNCE_LINEAR_DAMP);
        body.set_angular_damp(RUBBER_BOUNCE_ANGULAR_DAMP);
    } else if icy_active {
        body.set_physics_material_override(icy_mat);
        body.set_linear_damp(CRYO_ICE_LINEAR_DAMP);
        body.set_angular_damp(CRYO_ICE_ANGULAR_DAMP);
    } else {
        let profile = prop_physics_profile(kind);
        if let Some(base_mat) = physics_materials.get(&profile.material_key()) {
            apply_prop_physics_profile(body, profile, base_mat);
        } else {
            let fallback_mat = build_prop_physics_material(profile);
            apply_prop_physics_profile(body, profile, &fallback_mat);
        }
    }
}

fn apply_prop_surface_override(
    body: &mut Gd<RigidBody3D>,
    rubber_bounce_active: bool,
    icy_mat: &Gd<PhysicsMaterial>,
) {
    if !rubber_bounce_active {
        body.set_physics_material_override(icy_mat);
        body.set_linear_damp(CRYO_ICE_LINEAR_DAMP);
        body.set_angular_damp(CRYO_ICE_ANGULAR_DAMP);
    }
}

fn restore_prop_body_defaults(
    p: &mut ChaosProp,
    physics_materials: &HashMap<PropMaterialKey, Gd<PhysicsMaterial>>,
    icy_mat: &Gd<PhysicsMaterial>,
    bouncy_mat: &Gd<PhysicsMaterial>,
) {
    if !p.body.is_instance_valid() {
        return;
    }
    p.pinned_by_mjolnir = false;
    p.saved_freeze_lin_vel = Vector3::ZERO;
    p.saved_freeze_ang_vel = Vector3::ZERO;
    p.shrink_timer_secs = 0.0;
    p.shrink_target_scale = 1.0;
    p.current_shrink_scale = 1.0;
    p.flatten_timer_secs = 0.0;
    p.current_flatten_y_scale = 1.0;
    p.cryo_timer_secs = 0.0;
    p.slick_timer_secs = 0.0;
    p.rubber_bounce_timer_secs = 0.0;
    p.mass_scramble_timer_secs = 0.0;
    p.balloon_count = 0;
    p.balloon_timer_secs = 0.0;
    p.poltergeist_timer_secs = 0.0;
    p.suppress_score_secs = 0.0;
    apply_prop_visual_scale(p);
    p.body.set_mass(p.base_mass_kg);
    p.body.set_gravity_scale(prop_gravity_scale(p.kind));
    p.body.set_collision_layer(COLLISION_LAYER_PROPS);
    p.body.set_collision_mask(PROP_COLLISION_MASK);
    p.body.set_freeze_enabled(false);
    p.body.set_linear_velocity(Vector3::ZERO);
    p.body.set_angular_velocity(Vector3::ZERO);
    restore_prop_material_state(
        &mut p.body,
        p.kind,
        false,
        false,
        physics_materials,
        icy_mat,
        bouncy_mat,
    );
}

/// Pure-Rust gate deciding whether a prop velocity delta should emit a local stunt `ImpactEvent`.
#[inline]
fn should_emit_prop_impact(
    dv_mps: f32,
    dv_threshold_mps: f32,
    impact_cooldown_secs: f32,
    suppress_score_secs: f32,
) -> bool {
    dv_mps.is_finite()
        && dv_mps > dv_threshold_mps
        && impact_cooldown_secs <= 0.0
        && suppress_score_secs <= 0.0
}

fn find_prop_visual_node(body: &Gd<RigidBody3D>) -> (Option<Gd<Node3D>>, Vector3) {
    if let Some(vis) = body.try_get_node_as::<Node3D>("Visuals") {
        let base_scale = vis.get_scale();
        return (Some(vis), base_scale);
    }
    let child_count = body.get_child_count();
    for idx in 0..child_count {
        if let Some(child) = body.get_child(idx)
            && child.clone().try_cast::<CollisionShape3D>().is_err()
            && let Ok(node3d) = child.try_cast::<Node3D>()
        {
            let base_scale = node3d.get_scale();
            return (Some(node3d), base_scale);
        }
    }
    (None, Vector3::ONE)
}

/// Pure-Rust outcome of sanitizing and clamping a chaos-prop linear + angular impulse.
#[derive(Debug, Clone, Copy, PartialEq)]
enum ClampedPropImpulse {
    /// Body stays under speed ceiling: apply this finite scaled linear impulse (`N·s`).
    ApplyLinear([f32; 3]),
    /// Predicted velocity exceeded ceiling or held non-finite values: set clamped velocity (`m/s`).
    SetVelocity([f32; 3]),
}

/// Pure-Rust IEEE-754 NaN-safe linear + torque impulse sanitizer for chaos props.
fn compute_clamped_prop_impulse_action(
    cur_vel: [f32; 3],
    lin_imp: [f32; 3],
    torque_imp: [f32; 3],
    mass_kg: f32,
    time_scale: f32,
) -> (ClampedPropImpulse, [f32; 3]) {
    let safe_mass = if mass_kg.is_finite() {
        mass_kg.max(0.1)
    } else {
        1.0
    };
    let safe_scale = sanitize_time_scale(time_scale);
    let max_speed = PROP_MAX_SPEED_MPS * safe_scale;
    let safe_lin = clamp_vec3_len(lin_imp, DEFERRED_PROP_MAX_LINEAR_IMPULSE_NS);
    let scaled_imp = [
        safe_lin[0] * safe_scale,
        safe_lin[1] * safe_scale,
        safe_lin[2] * safe_scale,
    ];
    let safe_torque = clamp_vec3_len(torque_imp, DEFERRED_PROP_MAX_TORQUE_IMPULSE_NMS);
    let scaled_torque = [
        safe_torque[0] * safe_scale,
        safe_torque[1] * safe_scale,
        safe_torque[2] * safe_scale,
    ];

    if !arr_is_finite(cur_vel) {
        let fallback_vel = clamp_vec3_len(
            [
                scaled_imp[0] / safe_mass,
                scaled_imp[1] / safe_mass,
                scaled_imp[2] / safe_mass,
            ],
            max_speed,
        );
        return (ClampedPropImpulse::SetVelocity(fallback_vel), scaled_torque);
    }

    let predicted = [
        cur_vel[0] + scaled_imp[0] / safe_mass,
        cur_vel[1] + scaled_imp[1] / safe_mass,
        cur_vel[2] + scaled_imp[2] / safe_mass,
    ];
    let pred_sq =
        predicted[0] * predicted[0] + predicted[1] * predicted[1] + predicted[2] * predicted[2];
    if !arr_is_finite(predicted) || !pred_sq.is_finite() || pred_sq > max_speed * max_speed {
        let clamped = clamp_vec3_len(predicted, max_speed);
        (ClampedPropImpulse::SetVelocity(clamped), scaled_torque)
    } else {
        (ClampedPropImpulse::ApplyLinear(scaled_imp), scaled_torque)
    }
}

fn apply_clamped_prop_impulse(
    body: &mut Gd<RigidBody3D>,
    lin_imp: [f32; 3],
    torque_imp: [f32; 3],
    time_scale: f32,
) {
    let mass = body.get_mass();
    let cur_vel = body.get_linear_velocity();
    let (action, scaled_torque) = compute_clamped_prop_impulse_action(
        vec3_to_arr(cur_vel),
        lin_imp,
        torque_imp,
        mass,
        time_scale,
    );
    body.set_sleeping(false);
    match action {
        ClampedPropImpulse::ApplyLinear(imp) => {
            if imp[0] != 0.0 || imp[1] != 0.0 || imp[2] != 0.0 {
                body.apply_central_impulse(arr_to_vec3(imp));
            }
        }
        ClampedPropImpulse::SetVelocity(vel) => {
            body.set_linear_velocity(arr_to_vec3(vel));
        }
    }
    if scaled_torque[0] != 0.0 || scaled_torque[1] != 0.0 || scaled_torque[2] != 0.0 {
        body.apply_torque_impulse(arr_to_vec3(scaled_torque));
    }
}

/// Outcome of dragging a grabbed chaos prop on the ferret's critically damped bite tether.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PropTetherResult {
    /// Prop remains securely held on the tether.
    Held,
    /// Prop exceeded the break distance or became invalid and should be released.
    Snapped,
    /// Prop entered a Secret Hoard Den and was stashed for `(landmark, item_label)`.
    Hoarded(LandmarkId, &'static str),
}

/// Borrowed handle to a scene-owned `RigidBody3D` prop under `LM_<Id>/ChaosProps`.
pub struct ScenePropHandle {
    pub body: Gd<RigidBody3D>,
    pub kind: PropKind,
    pub landmark: LandmarkId,
}

pub struct ChaosProp {
    pub body: Gd<RigidBody3D>,
    pub rid_id: u64,
    pub kind: PropKind,
    pub landmark: LandmarkId,
    pub last_vel: Vector3,
    pub impact_cooldown: f32,
    pub gag_cooldown: f32,
    pub hoardable: bool,
    pub label: &'static str,
    pub stunt_label: &'static str,
    pub points: u32,
    visual_node: Option<Gd<Node3D>>,
    pub base_visual_scale: Vector3,
    saved_freeze_lin_vel: Vector3,
    saved_freeze_ang_vel: Vector3,
    pub shrink_timer_secs: f32,
    shrink_target_scale: f32,
    current_shrink_scale: f32,
    pub cryo_timer_secs: f32,
    pub mass_scramble_timer_secs: f32,
    pub portal_cooldown_secs: f32,
    pub pinned_by_mjolnir: bool,
    pub base_mass_kg: f32,
    pub poltergeist_timer_secs: f32,
    pub poltergeist_target: Vector3,
    poltergeist_hop_cooldown_secs: f32,
    pub flatten_timer_secs: f32,
    current_flatten_y_scale: f32,
    pub balloon_count: u8,
    pub balloon_timer_secs: f32,
    pub rubber_bounce_timer_secs: f32,
    pub slick_timer_secs: f32,
    /// Remaining seconds during which remote-origin impulses suppress local chaos scoring.
    pub suppress_score_secs: f32,
    gag_check_settled: bool,
}

impl ChaosProp {
    #[inline]
    fn has_active_effects(&self) -> bool {
        self.portal_cooldown_secs > 0.0
            || self.cryo_timer_secs > 0.0
            || self.slick_timer_secs > 0.0
            || self.rubber_bounce_timer_secs > 0.0
            || self.mass_scramble_timer_secs > 0.0
            || self.balloon_timer_secs > 0.0
            || self.poltergeist_timer_secs > 0.0
            || self.shrink_timer_secs > 0.0
            || self.flatten_timer_secs > 0.0
            || self.suppress_score_secs > 0.0
            || (self.current_shrink_scale - 1.0).abs() > 0.001
            || (self.current_flatten_y_scale - 1.0).abs() > 0.001
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ImpactEvent {
    pub landmark: LandmarkId,
    pub stunt: &'static str,
    pub points: u32,
    pub is_glass: bool,
    pub pos: Vector3,
}

/// Tracks active scene-placed props, interactive gags, hoard dens, and spinner hubs across
/// currently activated landmarks without owning or freeing scene nodes.
pub struct PropWorld {
    pub props: Vec<ChaosProp>,
    pub gags: Vec<GagTrigger>,
    launch_gags: Vec<GagTrigger>,
    pub hoard_dens: Vec<HoardDenInfo>,
    rid_to_index: HashMap<u64, usize>,
    active_grab: Cell<Option<(usize, u64)>>,
    spinners: Vec<(LandmarkId, SpinTarget)>,
    physics_materials: HashMap<PropMaterialKey, Gd<PhysicsMaterial>>,
    icy_physics_material: Gd<PhysicsMaterial>,
    bouncy_physics_material: Gd<PhysicsMaterial>,
    scratch_events: Vec<ImpactEvent>,
    time_scale: f32,
    time_frozen: bool,
}

impl Default for PropWorld {
    fn default() -> Self {
        Self::new()
    }
}

impl PropWorld {
    pub fn new() -> Self {
        let mut icy_physics_material = PhysicsMaterial::new_gd();
        icy_physics_material.set_friction(CRYO_ICE_FRICTION);
        icy_physics_material.set_bounce(CRYO_ICE_BOUNCE);
        let mut bouncy_physics_material = PhysicsMaterial::new_gd();
        bouncy_physics_material.set_bounce(RUBBER_BOUNCE_RESTITUTION);
        bouncy_physics_material.set_friction(RUBBER_BOUNCE_FRICTION);
        Self {
            props: Vec::new(),
            gags: Vec::new(),
            launch_gags: Vec::new(),
            hoard_dens: Vec::new(),
            rid_to_index: HashMap::with_capacity(256),
            active_grab: Cell::new(None),
            spinners: Vec::new(),
            physics_materials: HashMap::with_capacity(24),
            icy_physics_material,
            bouncy_physics_material,
            scratch_events: Vec::with_capacity(16),
            time_scale: TIME_SCALE_NORMAL,
            time_frozen: false,
        }
    }

    /// Pre-filtered slice of launch-capable gags (`Trampoline`, `Geyser`, `PinballBumper`).
    #[inline]
    pub fn launch_gags(&self) -> &[GagTrigger] {
        &self.launch_gags
    }

    fn rebuild_launch_gags(&mut self) {
        self.launch_gags.clear();
        for g in &self.gags {
            if matches!(
                g.kind,
                GagKind::Trampoline | GagKind::Geyser | GagKind::PinballBumper
            ) {
                self.launch_gags.push(g.clone());
            }
        }
    }

    /// Current world time-dilation scale (`1.0` normal, `< 1.0` bullet time).
    pub fn time_scale(&self) -> f32 {
        self.time_scale
    }

    /// Returns `true` while world chaos props are frozen in Time Stop.
    pub fn is_time_frozen(&self) -> bool {
        self.time_frozen
    }

    /// Look up the live slice index of a chaos prop by its Jolt `Rid::to_u64()` in O(1).
    #[inline]
    pub fn prop_index_by_rid_id(&self, rid_id: u64) -> Option<usize> {
        let &idx = self.rid_to_index.get(&rid_id)?;
        if self.props.get(idx).is_some_and(|p| p.rid_id == rid_id) {
            Some(idx)
        } else {
            None
        }
    }

    fn rebuild_rid_index(&mut self) {
        self.rid_to_index.clear();
        self.rid_to_index.reserve(self.props.len());
        for (idx, p) in self.props.iter().enumerate() {
            self.rid_to_index.insert(p.rid_id, idx);
        }
    }

    fn swap_remove_prop(&mut self, idx: usize) -> ChaosProp {
        let removed = self.props.swap_remove(idx);
        let moved_rid = self.props.get(idx).map(|p| p.rid_id);
        sync_swap_remove_rid_index(&mut self.rid_to_index, removed.rid_id, moved_rid, idx);
        removed
    }

    fn resolve_grabbed_index(&self, idx: usize) -> Option<usize> {
        resolve_tracked_grab_index(
            self.active_grab.get(),
            idx,
            &self.rid_to_index,
            self.props.len(),
        )
    }

    /// Return the Jolt `Rid::to_u64()` identifier for prop `idx`.
    pub fn prop_rid_id(&self, idx: usize) -> Option<u64> {
        let p = self.props.get(idx)?;
        if !p.body.is_instance_valid() || !p.body.is_inside_tree() {
            return None;
        }
        Some(p.rid_id)
    }

    /// Look up the live `(global_position, orthonormalized_basis)` of a prop by its `Rid::to_u64()` in O(1).
    pub fn prop_world_pose_by_rid_id(&self, rid_id: u64) -> Option<(Vector3, Basis)> {
        let idx = self.prop_index_by_rid_id(rid_id)?;
        let p = &self.props[idx];
        if !p.body.is_instance_valid() || !p.body.is_inside_tree() {
            return None;
        }
        let xf = p.body.get_global_transform();
        if !is_finite_vec3(xf.origin) {
            return None;
        }
        let basis = safe_orthonormalized(xf.basis);
        Some((xf.origin, basis))
    }

    /// Look up the live world position of a prop by its Jolt `Rid::to_u64()` identifier in O(1).
    pub fn prop_pos_by_rid_id(&self, rid_id: u64) -> Option<Vector3> {
        let idx = self.prop_index_by_rid_id(rid_id)?;
        let p = &self.props[idx];
        if !p.body.is_instance_valid() || !p.body.is_inside_tree() {
            return None;
        }
        let pos = p.body.get_global_position();
        is_finite_vec3(pos).then_some(pos)
    }

    /// Rescale active chaos props' gravity and linear/angular velocities for Bullet Time dilation.
    pub fn set_time_scale(&mut self, scale: f32) {
        let new_scale = sanitize_time_scale(scale);
        let prev_scale = self.time_scale;
        if (new_scale - prev_scale).abs() <= 1.0e-5 {
            return;
        }
        self.time_scale = new_scale;
        for p in &mut self.props {
            if !p.body.is_instance_valid() || !p.body.is_inside_tree() {
                continue;
            }
            let base_grav = if p.pinned_by_mjolnir {
                prop_gravity_scale(p.kind)
            } else {
                effective_prop_gravity_scale(
                    p.kind,
                    p.base_mass_kg,
                    p.mass_scramble_timer_secs > 0.0,
                    if p.balloon_timer_secs > 0.0 {
                        p.balloon_count
                    } else {
                        0
                    },
                )
            };
            p.body
                .set_gravity_scale(gravity_scale_for_time_dilation(base_grav, new_scale));
            if p.pinned_by_mjolnir {
                continue;
            }
            if self.time_frozen {
                let next_lin = scale_velocity_for_time_dilation(
                    vec3_to_arr(p.saved_freeze_lin_vel),
                    prev_scale,
                    new_scale,
                );
                let next_ang = scale_velocity_for_time_dilation(
                    vec3_to_arr(p.saved_freeze_ang_vel),
                    prev_scale,
                    new_scale,
                );
                p.saved_freeze_lin_vel = arr_to_vec3(clamp_vec3_len(next_lin, PROP_MAX_SPEED_MPS));
                p.saved_freeze_ang_vel =
                    arr_to_vec3(clamp_vec3_len(next_ang, PROP_MAX_ANGULAR_SPEED_RAD_S));
            } else if !p.body.is_sleeping() {
                let lv = p.body.get_linear_velocity();
                let av = p.body.get_angular_velocity();
                let next_lin = arr_to_vec3(clamp_vec3_len(
                    scale_velocity_for_time_dilation(vec3_to_arr(lv), prev_scale, new_scale),
                    PROP_MAX_SPEED_MPS,
                ));
                let next_ang = arr_to_vec3(clamp_vec3_len(
                    scale_velocity_for_time_dilation(vec3_to_arr(av), prev_scale, new_scale),
                    PROP_MAX_ANGULAR_SPEED_RAD_S,
                ));
                p.body.set_linear_velocity(next_lin);
                p.body.set_angular_velocity(next_ang);
                p.last_vel = next_lin;
            }
        }
    }

    /// Enter or exit Time Stop for all live props.
    ///
    /// Entering freeze saves velocities and locks bodies with `FreezeMode::KINEMATIC`. Exiting
    /// freeze restores saved velocities and immediately unleashes every accumulated
    /// [`DeferredPropImpulse`](crate::physics::time_freeze::DeferredPropImpulse) in `queue`,
    /// returning how many props received deferred bursts.
    pub fn set_time_frozen(&mut self, frozen: bool, queue: &mut DeferredTimeStopQueue) -> usize {
        if self.time_frozen == frozen {
            return 0;
        }
        if frozen {
            self.time_frozen = true;
            for p in &mut self.props {
                if !p.body.is_instance_valid() || !p.body.is_inside_tree() {
                    continue;
                }
                if p.pinned_by_mjolnir {
                    p.saved_freeze_lin_vel = Vector3::ZERO;
                    p.saved_freeze_ang_vel = Vector3::ZERO;
                    continue;
                }
                p.saved_freeze_lin_vel = p.body.get_linear_velocity();
                p.saved_freeze_ang_vel = p.body.get_angular_velocity();
                p.body.set_freeze_mode(FreezeMode::KINEMATIC);
                p.body.set_freeze_enabled(true);
                p.body.set_linear_velocity(Vector3::ZERO);
                p.body.set_angular_velocity(Vector3::ZERO);
            }
            return 0;
        }

        self.time_frozen = false;
        for p in &mut self.props {
            if !p.body.is_instance_valid() || !p.body.is_inside_tree() {
                p.saved_freeze_lin_vel = Vector3::ZERO;
                p.saved_freeze_ang_vel = Vector3::ZERO;
                continue;
            }
            if p.pinned_by_mjolnir {
                p.saved_freeze_lin_vel = Vector3::ZERO;
                p.saved_freeze_ang_vel = Vector3::ZERO;
                p.body.set_freeze_mode(FreezeMode::KINEMATIC);
                p.body.set_freeze_enabled(true);
                p.body.set_linear_velocity(Vector3::ZERO);
                p.body.set_angular_velocity(Vector3::ZERO);
                continue;
            }
            p.body.set_freeze_enabled(false);
            let lin = p.saved_freeze_lin_vel;
            let ang = p.saved_freeze_ang_vel;
            p.saved_freeze_lin_vel = Vector3::ZERO;
            p.saved_freeze_ang_vel = Vector3::ZERO;
            if lin.length_squared() > 1.0e-5 || ang.length_squared() > 1.0e-5 {
                p.body.set_sleeping(false);
                p.body.set_linear_velocity(lin);
                p.body.set_angular_velocity(ang);
            }
            p.last_vel = lin;
        }

        let mut released = 0_usize;
        let time_scale = self.time_scale;
        for entry in queue.drain_props() {
            let Some(idx) = self.prop_index_by_rid_id(entry.prop_rid_id) else {
                continue;
            };
            let p = &mut self.props[idx];
            if p.pinned_by_mjolnir || !p.body.is_instance_valid() || !p.body.is_inside_tree() {
                continue;
            }
            apply_clamped_prop_impulse(
                &mut p.body,
                entry.linear_impulse,
                entry.torque_impulse,
                time_scale,
            );
            if entry.from_remote {
                p.suppress_score_secs = p.suppress_score_secs.max(REMOTE_SCORE_SUPPRESS_SECS);
            }
            p.impact_cooldown = p.impact_cooldown.min(0.10);
            released += 1;
        }
        released
    }

    fn material_for_profile(&mut self, profile: PropPhysicsProfile) -> Gd<PhysicsMaterial> {
        let key = profile.material_key();
        self.physics_materials
            .entry(key)
            .or_insert_with(|| build_prop_physics_material(profile))
            .clone()
    }

    /// Bind an activated landmark's scene-owned props, gags, hoard den, and spinner hubs.
    pub fn attach_scene_batch(
        &mut self,
        props: Vec<ScenePropHandle>,
        gags: Vec<GagTrigger>,
        hoard_den: HoardDenInfo,
        spinners: Vec<SpinTarget>,
        landmark: LandmarkId,
    ) {
        self.detach_landmark(landmark);
        self.props.reserve(props.len());
        for mut handle in props {
            let (label, stunt_label, points, meta_mass_kg, hoardable) = prop_kind_meta(handle.kind);
            let profile = prop_physics_profile(handle.kind);
            let mat = self.material_for_profile(profile);
            apply_prop_physics_profile(&mut handle.body, profile, &mat);
            handle.body.set_collision_layer(COLLISION_LAYER_PROPS);
            handle.body.set_collision_mask(PROP_COLLISION_MASK);
            handle.body.set_gravity_scale(gravity_scale_for_time_dilation(
                prop_gravity_scale(handle.kind),
                self.time_scale,
            ));
            let body_mass = handle.body.get_mass();
            let base_mass_kg = if body_mass.is_finite() && body_mass > 0.05 {
                body_mass
            } else {
                meta_mass_kg.max(0.1)
            };
            if let Some(shiny) = story_shiny_from_prop_kind(handle.kind) {
                handle.body.set_meta("story_shiny_id", &shiny.id().to_variant());
            }
            let rid_id = handle.body.get_rid().to_u64();
            let (visual_node, base_visual_scale) = find_prop_visual_node(&handle.body);
            if self.time_frozen {
                handle.body.set_freeze_mode(FreezeMode::KINEMATIC);
                handle.body.set_freeze_enabled(true);
                handle.body.set_linear_velocity(Vector3::ZERO);
                handle.body.set_angular_velocity(Vector3::ZERO);
            } else {
                handle.body.set_freeze_enabled(false);
            }
            let push_idx = self.props.len();
            self.props.push(ChaosProp {
                body: handle.body,
                rid_id,
                kind: handle.kind,
                landmark: handle.landmark,
                last_vel: Vector3::ZERO,
                impact_cooldown: IMPACT_INITIAL_COOLDOWN_SECS,
                gag_cooldown: 0.0,
                hoardable,
                label,
                stunt_label,
                points,
                visual_node,
                base_visual_scale,
                saved_freeze_lin_vel: Vector3::ZERO,
                saved_freeze_ang_vel: Vector3::ZERO,
                shrink_timer_secs: 0.0,
                shrink_target_scale: 1.0,
                current_shrink_scale: 1.0,
                cryo_timer_secs: 0.0,
                mass_scramble_timer_secs: 0.0,
                portal_cooldown_secs: 0.0,
                pinned_by_mjolnir: false,
                base_mass_kg,
                poltergeist_timer_secs: 0.0,
                poltergeist_target: Vector3::ZERO,
                poltergeist_hop_cooldown_secs: 0.0,
                flatten_timer_secs: 0.0,
                current_flatten_y_scale: 1.0,
                balloon_count: 0,
                balloon_timer_secs: 0.0,
                rubber_bounce_timer_secs: 0.0,
                slick_timer_secs: 0.0,
                suppress_score_secs: 0.0,
                gag_check_settled: false,
            });
            self.rid_to_index.insert(rid_id, push_idx);
        }
        let added_launch_gag = gags.iter().any(|g| {
            matches!(
                g.kind,
                GagKind::Trampoline | GagKind::Geyser | GagKind::PinballBumper
            )
        });
        self.gags.extend(gags);
        if added_launch_gag {
            self.rebuild_launch_gags();
            for p in &mut self.props {
                p.gag_check_settled = false;
            }
        }
        self.hoard_dens.push(hoard_den);
        self.spinners
            .extend(spinners.into_iter().map(|sp| (landmark, sp)));
    }

    /// Return the Jolt physics `Rid` for prop `idx` so the ferret avoids body-kicking held props,
    /// recording the `(idx, rid_id)` grab binding so landmark unloads never alias stale indices.
    pub fn prop_rid(&self, idx: usize) -> Option<Rid> {
        let p = self.props.get(idx)?;
        if !p.body.is_instance_valid() || !p.body.is_inside_tree() {
            return None;
        }
        self.active_grab.set(Some((idx, p.rid_id)));
        Some(p.body.get_rid())
    }

    /// Release handles for a deactivated landmark after restoring scene-owned `RigidBody3D` defaults
    /// so re-entering the landmark never inherits frozen, shrunk, scrambled, or pinned state.
    pub fn detach_landmark(&mut self, id: LandmarkId) {
        let physics_materials = &self.physics_materials;
        let icy_mat = &self.icy_physics_material;
        let bouncy_mat = &self.bouncy_physics_material;
        for p in &mut self.props {
            if p.landmark == id {
                restore_prop_body_defaults(p, physics_materials, icy_mat, bouncy_mat);
            }
        }
        self.props.retain(|p| p.landmark != id);
        self.rebuild_rid_index();
        self.gags.retain(|g| g.landmark != id);
        self.rebuild_launch_gags();
        self.hoard_dens.retain(|h| h.landmark != id);
        self.spinners
            .retain(|(lm, sp)| *lm != id && sp.node.is_instance_valid());
    }

    /// Step spinners, shrink restoration timers, and active (awake) props, returning a borrowed
    /// scratch slice of stunt impacts. Callers pass already-dilated `world_dt` (`0.0` while frozen).
    pub fn update(&mut self, dt: f32) -> &[ImpactEvent] {
        self.scratch_events.clear();
        let world_dt = if self.time_frozen || !dt.is_finite() || dt <= 0.0 {
            0.0
        } else {
            dt
        };

        if world_dt > 0.0 {
            for (_lm, sp) in &mut self.spinners {
                if sp.node.is_instance_valid() {
                    sp.node.rotate(sp.axis, sp.speed * world_dt);
                }
            }
        }

        let dv_threshold = IMPACT_DV_THRESHOLD_MPS * self.time_scale.max(0.25);
        let time_scale = self.time_scale;
        let max_awake_lin = PROP_MAX_SPEED_MPS * time_scale.max(0.05);
        let max_awake_lin_sq = max_awake_lin * max_awake_lin;
        let max_awake_ang = PROP_MAX_ANGULAR_SPEED_RAD_S * time_scale.max(0.05);
        let max_awake_ang_sq = max_awake_ang * max_awake_ang;
        let physics_materials = &self.physics_materials;
        let icy_mat = &self.icy_physics_material;
        let bouncy_mat = &self.bouncy_physics_material;
        for p in &mut self.props {
            if !p.body.is_instance_valid() || !p.body.is_inside_tree() {
                continue;
            }
            if world_dt > 0.0 && p.has_active_effects() {
                if p.portal_cooldown_secs > 0.0 {
                    p.portal_cooldown_secs = (p.portal_cooldown_secs - world_dt).max(0.0);
                }
                if p.suppress_score_secs > 0.0 {
                    p.suppress_score_secs = (p.suppress_score_secs - world_dt).max(0.0);
                }

                let mut mat_expired = false;
                if p.cryo_timer_secs > 0.0 {
                    p.cryo_timer_secs = (p.cryo_timer_secs - world_dt).max(0.0);
                    if p.cryo_timer_secs <= 0.0 {
                        mat_expired = true;
                    }
                }
                if p.slick_timer_secs > 0.0 {
                    p.slick_timer_secs = (p.slick_timer_secs - world_dt).max(0.0);
                    if p.slick_timer_secs <= 0.0 {
                        mat_expired = true;
                    }
                }
                if p.rubber_bounce_timer_secs > 0.0 {
                    p.rubber_bounce_timer_secs = (p.rubber_bounce_timer_secs - world_dt).max(0.0);
                    if p.rubber_bounce_timer_secs <= 0.0 {
                        mat_expired = true;
                    }
                }
                if mat_expired {
                    restore_prop_material_state(
                        &mut p.body,
                        p.kind,
                        p.cryo_timer_secs > 0.0 || p.slick_timer_secs > 0.0,
                        p.rubber_bounce_timer_secs > 0.0,
                        physics_materials,
                        icy_mat,
                        bouncy_mat,
                    );
                }

                let mut grav_dirty = false;
                if p.mass_scramble_timer_secs > 0.0 {
                    p.mass_scramble_timer_secs = (p.mass_scramble_timer_secs - world_dt).max(0.0);
                    if p.mass_scramble_timer_secs <= 0.0 && !p.pinned_by_mjolnir {
                        p.body.set_mass(p.base_mass_kg);
                        grav_dirty = true;
                    }
                }
                if p.balloon_timer_secs > 0.0 {
                    p.balloon_timer_secs = (p.balloon_timer_secs - world_dt).max(0.0);
                    if p.balloon_timer_secs <= 0.0 {
                        p.balloon_count = 0;
                        grav_dirty = true;
                    } else if p.balloon_count > 0 && !p.pinned_by_mjolnir {
                        p.body.set_sleeping(false);
                        let mut vel = p.body.get_linear_velocity();
                        let h_damp =
                            (1.0 - PROP_BALLOON_HORIZ_DAMP_PER_S * world_dt).clamp(0.75, 1.0);
                        vel.x *= h_damp;
                        vel.z *= h_damp;
                        let max_rise = PROP_BALLOON_MAX_RISE_SPEED_MPS * time_scale;
                        if vel.y > max_rise {
                            vel.y = max_rise;
                        }
                        p.body.set_linear_velocity(vel);
                    }
                }
                if grav_dirty && !p.pinned_by_mjolnir {
                    let base_grav = effective_prop_gravity_scale(
                        p.kind,
                        p.base_mass_kg,
                        p.mass_scramble_timer_secs > 0.0,
                        p.balloon_count,
                    );
                    p.body
                        .set_gravity_scale(gravity_scale_for_time_dilation(base_grav, time_scale));
                    p.body.set_sleeping(false);
                }

                if p.poltergeist_timer_secs > 0.0 {
                    p.poltergeist_timer_secs = (p.poltergeist_timer_secs - world_dt).max(0.0);
                    p.poltergeist_hop_cooldown_secs =
                        (p.poltergeist_hop_cooldown_secs - world_dt).max(0.0);
                    if !p.pinned_by_mjolnir && p.poltergeist_hop_cooldown_secs <= 0.0 {
                        let pos = p.body.get_global_position();
                        let mass = p.body.get_mass().max(0.1);
                        let (hop_lin, hop_ang) = compute_poltergeist_hop_vel(
                            vec3_to_arr(pos),
                            vec3_to_arr(p.poltergeist_target),
                            mass,
                        );
                        p.body.set_sleeping(false);
                        p.body.set_linear_velocity(arr_to_vec3(hop_lin) * time_scale);
                        p.body
                            .set_angular_velocity(arr_to_vec3(hop_ang) * time_scale);
                        p.poltergeist_hop_cooldown_secs = POLTERGEIST_HOP_INTERVAL_SECS;
                    }
                }

                let shrink_changed = (p.shrink_timer_secs > 0.0
                    || (p.current_shrink_scale - 1.0).abs() > 0.001)
                    && step_prop_shrink_scale(
                        &mut p.shrink_timer_secs,
                        &mut p.current_shrink_scale,
                        p.shrink_target_scale,
                        world_dt,
                    );
                let flatten_changed = (p.flatten_timer_secs > 0.0
                    || (p.current_flatten_y_scale - 1.0).abs() > 0.001)
                    && step_prop_flatten_y_scale(
                        &mut p.flatten_timer_secs,
                        &mut p.current_flatten_y_scale,
                        world_dt,
                    );
                if shrink_changed || flatten_changed {
                    apply_prop_visual_scale(p);
                }
            }

            if self.time_frozen || p.pinned_by_mjolnir || p.body.is_sleeping() {
                continue;
            }
            p.gag_check_settled = false;
            p.impact_cooldown = (p.impact_cooldown - world_dt).max(0.0);
            let mut vel = p.body.get_linear_velocity();
            let v_sq = vel.x * vel.x + vel.y * vel.y + vel.z * vel.z;
            if !vel.is_finite() || !v_sq.is_finite() || v_sq > max_awake_lin_sq {
                vel = arr_to_vec3(clamp_vec3_len(vec3_to_arr(vel), max_awake_lin));
                p.body.set_linear_velocity(vel);
            }
            let ang = p.body.get_angular_velocity();
            let a_sq = ang.x * ang.x + ang.y * ang.y + ang.z * ang.z;
            if !ang.is_finite() || !a_sq.is_finite() || a_sq > max_awake_ang_sq {
                p.body.set_angular_velocity(arr_to_vec3(clamp_vec3_len(
                    vec3_to_arr(ang),
                    max_awake_ang,
                )));
            }
            let dv = (vel - p.last_vel).length();
            p.last_vel = vel;

            if should_emit_prop_impact(dv, dv_threshold, p.impact_cooldown, p.suppress_score_secs) {
                p.impact_cooldown = IMPACT_REPEAT_COOLDOWN_SECS;
                self.scratch_events.push(ImpactEvent {
                    landmark: p.landmark,
                    stunt: p.stunt_label,
                    points: p.points,
                    is_glass: matches!(p.kind, PropKind::GlassCase | PropKind::PottedPlant),
                    pos: p.body.get_global_position(),
                });
            }
        }
        &self.scratch_events
    }

    pub fn find_nearest_prop(&self, pos: Vector3, max_dist: f32) -> Option<(usize, &'static str, f32)> {
        let max_dist_sq = max_dist * max_dist;
        let mut best: Option<(usize, &'static str, f32)> = None;
        for (i, p) in self.props.iter().enumerate() {
            if !p.body.is_instance_valid() || !p.body.is_inside_tree() {
                continue;
            }
            let d_sq = (p.body.get_global_position() - pos).length_squared();
            if d_sq <= max_dist_sq && best.map(|b| d_sq < b.2).unwrap_or(true) {
                best = Some((i, p.label, d_sq));
            }
        }
        best.map(|(i, label, d_sq)| (i, label, d_sq.sqrt()))
    }

    /// Queue an impulse by Jolt `Rid` while frozen, or apply it immediately when unfrozen.
    pub fn queue_prop_impulse_by_rid(
        &mut self,
        rid: Rid,
        lin_imp: Vector3,
        ang_imp: Vector3,
        queue: &mut DeferredTimeStopQueue,
    ) -> bool {
        let rid_id = rid.to_u64();
        let Some(idx) = self.prop_index_by_rid_id(rid_id) else {
            return false;
        };
        let frozen = self.time_frozen;
        let time_scale = self.time_scale;
        let p = &mut self.props[idx];
        if p.pinned_by_mjolnir || !p.body.is_instance_valid() || !p.body.is_inside_tree() {
            return false;
        }
        let lin_arr = vec3_to_arr(lin_imp);
        let ang_arr = vec3_to_arr(ang_imp);
        if frozen {
            queue.record_prop_impulse(rid_id, lin_arr, ang_arr);
        } else {
            apply_clamped_prop_impulse(&mut p.body, lin_arr, ang_arr, time_scale);
        }
        true
    }

    /// Apply a radial blast/tackle impulse with offset-derived natural tumble torque and speed clamp.
    pub fn apply_radial_impulse(&mut self, center: Vector3, radius: f32, power: f32) -> usize {
        self.apply_radial_impulse_inner(center, radius, power, None, false)
    }

    /// Freeze-aware radial blast impulse: queues into `queue` when Time Stop is active, otherwise
    /// applies immediately with Bullet Time scaling and `PROP_MAX_SPEED_MPS` clamping.
    pub fn apply_radial_impulse_with_freeze(
        &mut self,
        center: Vector3,
        radius: f32,
        power: f32,
        queue: &mut DeferredTimeStopQueue,
    ) -> usize {
        self.apply_radial_impulse_inner(center, radius, power, Some(queue), false)
    }

    /// Freeze-aware remote multiplayer radial impulse: queues into `queue` when frozen (tagged
    /// `from_remote`) and suppresses local `ImpactEvent` scoring/rebroadcast so peers never
    /// ping-pong duplicate chaos points.
    pub fn apply_radial_impulse_from_remote_with_freeze(
        &mut self,
        center: Vector3,
        radius: f32,
        power: f32,
        queue: Option<&mut DeferredTimeStopQueue>,
    ) -> usize {
        self.apply_radial_impulse_inner(center, radius, power, queue, true)
    }

    fn apply_radial_impulse_inner(
        &mut self,
        center: Vector3,
        radius: f32,
        power: f32,
        mut queue: Option<&mut DeferredTimeStopQueue>,
        from_remote: bool,
    ) -> usize {
        let center_arr = vec3_to_arr(center);
        let frozen = self.time_frozen;
        let time_scale = self.time_scale;
        let mut hit = 0;
        for p in &mut self.props {
            if p.pinned_by_mjolnir || !p.body.is_instance_valid() || !p.body.is_inside_tree() {
                continue;
            }
            let pos = p.body.get_global_position();
            let mass = p.body.get_mass().max(0.1);
            let Some(launch) =
                compute_radial_launch(center_arr, vec3_to_arr(pos), radius, power, mass)
            else {
                continue;
            };
            if frozen {
                if let Some(q) = queue.as_deref_mut() {
                    if from_remote {
                        q.record_remote_prop_impulse(
                            p.rid_id,
                            launch.linear_impulse,
                            launch.torque_impulse,
                        );
                    } else {
                        q.record_prop_impulse(
                            p.rid_id,
                            launch.linear_impulse,
                            launch.torque_impulse,
                        );
                    }
                    hit += 1;
                }
                continue;
            }
            if from_remote {
                p.suppress_score_secs = p.suppress_score_secs.max(REMOTE_SCORE_SUPPRESS_SECS);
            }
            apply_clamped_prop_impulse(
                &mut p.body,
                launch.linear_impulse,
                launch.torque_impulse,
                time_scale,
            );
            hit += 1;
        }
        hit
    }

    /// Apply a directional cone blast/gust impulse (LeafBlower, TubaHorn, Broadside) with speed clamping.
    pub fn apply_cone_impulse(
        &mut self,
        origin: Vector3,
        dir: Vector3,
        range_m: f32,
        half_angle_cos: f32,
        power: f32,
        up_lift: f32,
    ) -> usize {
        self.apply_cone_impulse_inner(origin, dir, range_m, half_angle_cos, power, up_lift, None)
    }

    /// Freeze-aware directional cone impulse: queues into `queue` while frozen, else applies immediately.
    #[allow(clippy::too_many_arguments)]
    pub fn apply_cone_impulse_with_freeze(
        &mut self,
        origin: Vector3,
        dir: Vector3,
        range_m: f32,
        half_angle_cos: f32,
        power: f32,
        up_lift: f32,
        queue: &mut DeferredTimeStopQueue,
    ) -> usize {
        self.apply_cone_impulse_inner(
            origin,
            dir,
            range_m,
            half_angle_cos,
            power,
            up_lift,
            Some(queue),
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn apply_cone_impulse_inner(
        &mut self,
        origin: Vector3,
        dir: Vector3,
        range_m: f32,
        half_angle_cos: f32,
        power: f32,
        up_lift: f32,
        mut queue: Option<&mut DeferredTimeStopQueue>,
    ) -> usize {
        let origin_arr = vec3_to_arr(origin);
        let dir_arr = vec3_to_arr(dir);
        let frozen = self.time_frozen;
        let time_scale = self.time_scale;
        let mut hit = 0;
        for p in &mut self.props {
            if p.pinned_by_mjolnir || !p.body.is_instance_valid() || !p.body.is_inside_tree() {
                continue;
            }
            let pos = p.body.get_global_position();
            let mass = p.body.get_mass().max(0.1);
            let Some((imp_arr, torque_arr)) = compute_cone_prop_impulse(
                origin_arr,
                dir_arr,
                vec3_to_arr(pos),
                range_m,
                half_angle_cos,
                power,
                up_lift,
                mass,
            ) else {
                continue;
            };
            if frozen {
                if let Some(q) = queue.as_deref_mut() {
                    q.record_prop_impulse(p.rid_id, imp_arr, torque_arr);
                    hit += 1;
                }
                continue;
            }
            apply_clamped_prop_impulse(&mut p.body, imp_arr, torque_arr, time_scale);
            hit += 1;
        }
        hit
    }

    /// Apply a focused beam impulse (LaserVisor) to props intersecting the cylinder `(origin, dir, range_m, radius_m)`.
    pub fn apply_beam_impulse(
        &mut self,
        origin: Vector3,
        dir: Vector3,
        range_m: f32,
        radius_m: f32,
        power: f32,
    ) -> usize {
        self.apply_beam_impulse_inner(origin, dir, range_m, radius_m, power, None)
    }

    /// Freeze-aware focused beam impulse: queues into `queue` while frozen, else applies immediately.
    pub fn apply_beam_impulse_with_freeze(
        &mut self,
        origin: Vector3,
        dir: Vector3,
        range_m: f32,
        radius_m: f32,
        power: f32,
        queue: &mut DeferredTimeStopQueue,
    ) -> usize {
        self.apply_beam_impulse_inner(origin, dir, range_m, radius_m, power, Some(queue))
    }

    fn apply_beam_impulse_inner(
        &mut self,
        origin: Vector3,
        dir: Vector3,
        range_m: f32,
        radius_m: f32,
        power: f32,
        mut queue: Option<&mut DeferredTimeStopQueue>,
    ) -> usize {
        let origin_arr = vec3_to_arr(origin);
        let dir_arr = vec3_to_arr(dir);
        let frozen = self.time_frozen;
        let time_scale = self.time_scale;
        let mut hit = 0;
        for p in &mut self.props {
            if p.pinned_by_mjolnir || !p.body.is_instance_valid() || !p.body.is_inside_tree() {
                continue;
            }
            let pos = p.body.get_global_position();
            let mass = p.body.get_mass().max(0.1);
            let Some((imp_arr, torque_arr)) = compute_beam_prop_impulse(
                origin_arr,
                dir_arr,
                vec3_to_arr(pos),
                range_m,
                radius_m,
                power,
                mass,
            ) else {
                continue;
            };
            if frozen {
                if let Some(q) = queue.as_deref_mut() {
                    q.record_prop_impulse(p.rid_id, imp_arr, torque_arr);
                    hit += 1;
                }
                continue;
            }
            apply_clamped_prop_impulse(&mut p.body, imp_arr, torque_arr, time_scale);
            hit += 1;
        }
        hit
    }

    /// Shrink props intersecting the beam cylinder `(origin, dir, range_m, radius_m)` down to
    /// `target_scale` for `duration_secs` with a playful upward pop; restores automatically in `update`.
    pub fn shrink_in_beam(
        &mut self,
        origin: Vector3,
        dir: Vector3,
        range_m: f32,
        radius_m: f32,
        target_scale: f32,
        duration_secs: f32,
    ) -> usize {
        if !target_scale.is_finite() || !duration_secs.is_finite() || duration_secs <= 0.0 {
            return 0;
        }
        let safe_scale = target_scale.clamp(PROP_SHRINK_MIN_SCALE, 1.0);
        let origin_arr = vec3_to_arr(origin);
        let dir_arr = vec3_to_arr(dir);
        let mut hit = 0_usize;
        for p in &mut self.props {
            if !p.body.is_instance_valid() || !p.body.is_inside_tree() {
                continue;
            }
            let pos = p.body.get_global_position();
            if !point_inside_beam_cylinder(
                origin_arr,
                dir_arr,
                vec3_to_arr(pos),
                range_m,
                radius_m,
            ) {
                continue;
            }
            p.shrink_timer_secs = p.shrink_timer_secs.max(duration_secs);
            p.shrink_target_scale = safe_scale;
            p.current_shrink_scale = safe_scale;
            apply_prop_visual_scale(p);
            if !self.time_frozen && !p.pinned_by_mjolnir {
                p.body.set_sleeping(false);
                let mut vel = p.body.get_linear_velocity();
                vel.y = vel.y.max(PROP_SHRINK_POP_UP_MPS * self.time_scale);
                p.body.set_linear_velocity(vel);
                p.body.set_angular_velocity(Vector3::new(
                    PROP_SHRINK_SPIN_RAD_S * self.time_scale,
                    PROP_SHRINK_SPIN_RAD_S * 0.7 * self.time_scale,
                    0.0,
                ));
            }
            hit += 1;
        }
        hit
    }

    /// Find the earliest chaos prop hit along world segment `[start, end]` within `hit_radius_m`,
    /// returning `(prop_index, impact_world_pos)` so sticky Splatiens can latch onto moving props.
    pub fn find_prop_impact_along_segment(
        &self,
        start: Vector3,
        end: Vector3,
        hit_radius_m: f32,
    ) -> Option<(usize, Vector3)> {
        if !hit_radius_m.is_finite() || hit_radius_m < 0.0 {
            return None;
        }
        let start_arr = vec3_to_arr(start);
        let end_arr = vec3_to_arr(end);
        let mut best: Option<(usize, f32, [f32; 3])> = None;
        for (idx, p) in self.props.iter().enumerate() {
            if !p.body.is_instance_valid() || !p.body.is_inside_tree() {
                continue;
            }
            let pos = p.body.get_global_position();
            let combined_radius = hit_radius_m + prop_approx_hit_radius_m(p.kind);
            let Some((t, hit_pos)) =
                segment_sphere_hit(start_arr, end_arr, vec3_to_arr(pos), combined_radius)
            else {
                continue;
            };
            if best.is_none_or(|(_, best_t, _)| t < best_t) {
                best = Some((idx, t, hit_pos));
            }
        }
        best.map(|(idx, _, hit_pos)| (idx, arr_to_vec3(hit_pos)))
    }

    /// Return the live `(global_position, orthonormalized_basis)` of chaos prop `idx` so attached
    /// sticky projectiles ride moving/tumbling props cleanly.
    pub fn prop_world_pose(&self, idx: usize) -> Option<(Vector3, Basis)> {
        let p = self.props.get(idx)?;
        if !p.body.is_instance_valid() || !p.body.is_inside_tree() {
            return None;
        }
        let xf = p.body.get_global_transform();
        if !is_finite_vec3(xf.origin) {
            return None;
        }
        let basis = safe_orthonormalized(xf.basis);
        Some((xf.origin, basis))
    }

    /// Send nearby chaos props skidding and flipping over a dropped Banana Peel.
    pub fn slip_props_near(&mut self, pos: Vector3, radius_m: f32, impulse_power: f32) -> usize {
        if self.time_frozen {
            return 0;
        }
        let peel_arr = vec3_to_arr(pos);
        let time_scale = self.time_scale;
        let mut slipped = 0_usize;
        for p in &mut self.props {
            if p.pinned_by_mjolnir || !p.body.is_instance_valid() || !p.body.is_inside_tree() {
                continue;
            }
            let body_pos = p.body.get_global_position();
            let body_vel = p.body.get_linear_velocity();
            let mass = p.body.get_mass().max(0.1);
            let Some((lin_imp, torque_imp)) = compute_banana_slip_prop_impulse(
                peel_arr,
                vec3_to_arr(body_pos),
                vec3_to_arr(body_vel),
                radius_m,
                impulse_power,
                mass,
            ) else {
                continue;
            };
            apply_clamped_prop_impulse(&mut p.body, lin_imp, torque_imp, time_scale);
            p.impact_cooldown = p.impact_cooldown.min(0.15);
            slipped += 1;
        }
        slipped
    }

    /// Wake and smoothly buoy props upward with gentle swirl inside a SpaceHelmet Zero-G Bubble.
    pub fn apply_zero_g_field(
        &mut self,
        center: Vector3,
        radius_m: f32,
        lift_mps2: f32,
        dt: f32,
    ) -> usize {
        if self.time_frozen {
            return 0;
        }
        let center_arr = vec3_to_arr(center);
        let mut affected = 0;
        for p in &mut self.props {
            if p.pinned_by_mjolnir || !p.body.is_instance_valid() || !p.body.is_inside_tree() {
                continue;
            }
            let pos = p.body.get_global_position();
            let vel = p.body.get_linear_velocity();
            let ang = p.body.get_angular_velocity();
            let Some((next_vel, next_ang)) = compute_zero_g_prop_vel(
                center_arr,
                vec3_to_arr(pos),
                vec3_to_arr(vel),
                vec3_to_arr(ang),
                radius_m,
                lift_mps2,
                dt,
            ) else {
                continue;
            };
            p.body.set_sleeping(false);
            p.body.set_linear_velocity(arr_to_vec3(next_vel));
            p.body.set_angular_velocity(arr_to_vec3(next_ang));
            affected += 1;
        }
        affected
    }

    /// Pull and swirl nearby chaos props into an electromagnetic orbital ring around `center`.
    pub fn apply_magnet_vortex(
        &mut self,
        center: Vector3,
        radius_m: f32,
        pull_speed: f32,
        orbit_speed: f32,
        dt: f32,
    ) -> usize {
        if self.time_frozen {
            return 0;
        }
        let center_arr = vec3_to_arr(center);
        let mut affected = 0;
        for p in &mut self.props {
            if p.pinned_by_mjolnir || !p.body.is_instance_valid() || !p.body.is_inside_tree() {
                continue;
            }
            let pos = p.body.get_global_position();
            let vel = p.body.get_linear_velocity();
            let Some(next_vel) = compute_magnet_vortex_vel(
                center_arr,
                vec3_to_arr(pos),
                vec3_to_arr(vel),
                radius_m,
                pull_speed,
                orbit_speed,
                dt,
            ) else {
                continue;
            };
            p.body.set_sleeping(false);
            p.body.set_linear_velocity(arr_to_vec3(next_vel));
            let ang = p.body.get_angular_velocity();
            p.body.set_angular_velocity(ang * MAGNET_ANGULAR_DAMP_FACTOR);
            affected += 1;
        }
        affected
    }

    /// Yank the nearest prop inside the forward plunger cone toward `origin`, returning its hit world position.
    pub fn yank_nearest_in_cone(
        &mut self,
        origin: Vector3,
        dir: Vector3,
        range_m: f32,
        pull_speed: f32,
    ) -> Option<Vector3> {
        if self.time_frozen {
            return None;
        }
        let origin_arr = vec3_to_arr(origin);
        if !arr_is_finite(origin_arr)
            || !range_m.is_finite()
            || range_m <= 0.0
            || !pull_speed.is_finite()
            || pull_speed <= 0.0
        {
            return None;
        }
        let axis = arr_normalize_opt(vec3_to_arr(dir))?;
        let mut best: Option<(usize, Vector3, f32)> = None;
        for (idx, p) in self.props.iter().enumerate() {
            if p.pinned_by_mjolnir || !p.body.is_instance_valid() || !p.body.is_inside_tree() {
                continue;
            }
            let pos = p.body.get_global_position();
            let Some(dist_sq) = plunger_cone_dist_sq(origin_arr, axis, vec3_to_arr(pos), range_m)
            else {
                continue;
            };
            if best.is_none_or(|(_, _, b_sq)| dist_sq < b_sq) {
                best = Some((idx, pos, dist_sq));
            }
        }
        let (idx, hit_pos, _) = best?;
        let (lin_vel, ang_vel) =
            compute_plunger_yank_vel(origin_arr, vec3_to_arr(hit_pos), pull_speed);
        let p = &mut self.props[idx];
        let t_scale = self.time_scale;
        p.body.set_sleeping(false);
        p.body.set_linear_velocity(arr_to_vec3(lin_vel) * t_scale);
        p.body.set_angular_velocity(arr_to_vec3(ang_vel) * t_scale);
        p.impact_cooldown = p.impact_cooldown.min(0.15);
        Some(hit_pos)
    }

    /// Drag held prop with a critically damped spring tether, gentle spin damping, wall-snag
    /// stretch-break detection (`> 9.0 m`), and Secret Hoard Den delivery.
    ///
    /// Resolves through the RID-tracked active grab handle when available so landmark unloads
    /// or `swap_remove` shifts never alias an unrelated prop.
    pub fn pull_grabbed_prop(&mut self, idx: usize, anchor: Vector3) -> PropTetherResult {
        let Some(live_idx) = self.resolve_grabbed_index(idx) else {
            self.active_grab.set(None);
            return PropTetherResult::Snapped;
        };
        let res = self.pull_grabbed_prop_at_index(live_idx, anchor);
        if !matches!(res, PropTetherResult::Held) {
            self.active_grab.set(None);
        }
        res
    }

    /// Drag held prop identified directly by its stable Jolt `Rid::to_u64()` in O(1).
    pub fn pull_grabbed_prop_by_rid_id(&mut self, rid_id: u64, anchor: Vector3) -> PropTetherResult {
        let Some(live_idx) = self.prop_index_by_rid_id(rid_id) else {
            self.active_grab.set(None);
            return PropTetherResult::Snapped;
        };
        let res = self.pull_grabbed_prop_at_index(live_idx, anchor);
        if !matches!(res, PropTetherResult::Held) {
            self.active_grab.set(None);
        }
        res
    }

    fn pull_grabbed_prop_at_index(&mut self, idx: usize, anchor: Vector3) -> PropTetherResult {
        if self.time_frozen {
            return self
                .props
                .get(idx)
                .filter(|p| !p.pinned_by_mjolnir && p.body.is_instance_valid() && p.body.is_inside_tree())
                .map_or(PropTetherResult::Snapped, |_| PropTetherResult::Held);
        }
        let Some(p) = self.props.get_mut(idx) else {
            return PropTetherResult::Snapped;
        };
        if p.pinned_by_mjolnir || !p.body.is_instance_valid() || !p.body.is_inside_tree() {
            return PropTetherResult::Snapped;
        }
        let pos = p.body.get_global_position();
        let vel = p.body.get_linear_velocity();
        let TetherStep::Held { velocity } = compute_spring_tether_vel(
            vec3_to_arr(pos),
            vec3_to_arr(vel),
            vec3_to_arr(anchor),
            FIXED_PHYSICS_DT_SECS,
        ) else {
            return PropTetherResult::Snapped;
        };
        p.body.set_sleeping(false);
        let prop_ang = p.body.get_angular_velocity();
        p.body.set_linear_velocity(arr_to_vec3(velocity));
        p.body
            .set_angular_velocity(prop_ang * TETHER_ANGULAR_DAMP_FACTOR);

        if p.hoardable {
            for den in &self.hoard_dens {
                if (pos - den.pos).length_squared() < HOARD_DELIVER_RADIUS_SQ_M {
                    let info = (den.landmark, p.label);
                    let mut removed = self.swap_remove_prop(idx);
                    removed.body.set_meta("hoarded", &true.to_variant());
                    removed.body.set_visible(false);
                    removed.body.set_freeze_enabled(true);
                    removed.body.set_collision_layer(0);
                    removed.body.set_collision_mask(0);
                    removed.body.set_linear_velocity(Vector3::ZERO);
                    removed.body.set_angular_velocity(Vector3::ZERO);
                    return PropTetherResult::Hoarded(info.0, info.1);
                }
            }
        }
        PropTetherResult::Held
    }

    /// Launch held prop `idx` along `aim_dir` with weight-aware velocity inheritance and natural spin.
    pub fn throw_prop(
        &mut self,
        idx: usize,
        ferret_vel: Vector3,
        aim_dir: Vector3,
        power: f32,
    ) -> bool {
        self.throw_prop_inner(idx, ferret_vel, aim_dir, power, None)
    }

    /// Launch held prop `rid_id` directly by stable `Rid::to_u64()` in O(1).
    pub fn throw_prop_by_rid_id(
        &mut self,
        rid_id: u64,
        ferret_vel: Vector3,
        aim_dir: Vector3,
        power: f32,
    ) -> bool {
        self.active_grab.set(None);
        let Some(live_idx) = self.prop_index_by_rid_id(rid_id) else {
            return false;
        };
        self.throw_prop_at_index(live_idx, ferret_vel, aim_dir, power, None)
    }

    /// Freeze-aware prop throw: queues a deferred launch impulse into `queue` while Time Stop is
    /// active, or launches immediately scaled by `self.time_scale` so Bullet Time preserves exact
    /// parabolic trajectories.
    pub fn throw_prop_with_freeze(
        &mut self,
        idx: usize,
        ferret_vel: Vector3,
        aim_dir: Vector3,
        power: f32,
        queue: &mut DeferredTimeStopQueue,
    ) -> bool {
        self.throw_prop_inner(idx, ferret_vel, aim_dir, power, Some(queue))
    }

    /// Freeze-aware prop throw resolved directly by stable `Rid::to_u64()` in O(1).
    pub fn throw_prop_with_freeze_by_rid_id(
        &mut self,
        rid_id: u64,
        ferret_vel: Vector3,
        aim_dir: Vector3,
        power: f32,
        queue: &mut DeferredTimeStopQueue,
    ) -> bool {
        self.active_grab.set(None);
        let Some(live_idx) = self.prop_index_by_rid_id(rid_id) else {
            return false;
        };
        self.throw_prop_at_index(live_idx, ferret_vel, aim_dir, power, Some(queue))
    }

    fn throw_prop_inner(
        &mut self,
        idx: usize,
        ferret_vel: Vector3,
        aim_dir: Vector3,
        power: f32,
        queue: Option<&mut DeferredTimeStopQueue>,
    ) -> bool {
        let live_idx = self.resolve_grabbed_index(idx);
        self.active_grab.set(None);
        let Some(live_idx) = live_idx else {
            return false;
        };
        self.throw_prop_at_index(live_idx, ferret_vel, aim_dir, power, queue)
    }

    fn throw_prop_at_index(
        &mut self,
        idx: usize,
        ferret_vel: Vector3,
        aim_dir: Vector3,
        power: f32,
        queue: Option<&mut DeferredTimeStopQueue>,
    ) -> bool {
        let frozen = self.time_frozen;
        let t_scale = self.time_scale;
        let Some(p) = self.props.get_mut(idx) else {
            return false;
        };
        if p.pinned_by_mjolnir || !p.body.is_instance_valid() || !p.body.is_inside_tree() {
            return false;
        }
        let mass = p.body.get_mass().max(0.1);
        let aim_arr = vec3_to_arr(aim_dir);
        let throw_vel = compute_prop_throw_vel(vec3_to_arr(ferret_vel), aim_arr, mass, power);
        let spin_vel = compute_prop_throw_spin(aim_arr, mass);
        if frozen {
            if let Some(q) = queue {
                let lin_imp = [throw_vel[0] * mass, throw_vel[1] * mass, throw_vel[2] * mass];
                let spin_scale = (mass * 0.35).clamp(0.4, 3.0);
                let ang_imp = [
                    spin_vel[0] * spin_scale,
                    spin_vel[1] * spin_scale,
                    spin_vel[2] * spin_scale,
                ];
                q.record_prop_impulse(p.rid_id, lin_imp, ang_imp);
            } else {
                p.saved_freeze_lin_vel = arr_to_vec3(throw_vel) * t_scale;
                p.saved_freeze_ang_vel = arr_to_vec3(spin_vel) * t_scale;
            }
            p.impact_cooldown = p.impact_cooldown.min(0.12);
            return true;
        }
        p.body.set_sleeping(false);
        p.body.set_linear_velocity(arr_to_vec3(throw_vel) * t_scale);
        p.body.set_angular_velocity(arr_to_vec3(spin_vel) * t_scale);
        p.impact_cooldown = p.impact_cooldown.min(0.12);
        true
    }

    /// Launch nearby awake (or unsettled) props entering a `Trampoline`, `Geyser`, or `PinballBumper`.
    pub fn step_gag_launches(&mut self) -> u32 {
        if self.time_frozen || self.launch_gags.is_empty() {
            return 0;
        }
        let t_scale = self.time_scale;
        let launch_gags = &self.launch_gags;
        let mut launched = 0_u32;
        for p in &mut self.props {
            if p.gag_cooldown > 0.0 {
                p.gag_cooldown = (p.gag_cooldown - FIXED_PHYSICS_DT_SECS * t_scale).max(0.0);
                continue;
            }
            if p.pinned_by_mjolnir || !p.body.is_instance_valid() || !p.body.is_inside_tree() {
                continue;
            }
            let sleeping = p.body.is_sleeping();
            if sleeping && p.gag_check_settled {
                continue;
            }
            let pos = p.body.get_global_position();
            if !is_finite_vec3(pos) {
                continue;
            }
            let pos_arr = vec3_to_arr(pos);
            let mut hit_any = false;
            for g in launch_gags {
                let r_sq = g.radius * g.radius;
                if (pos - g.pos).length_squared() > r_sq {
                    continue;
                }
                let Some(launch_vel) = compute_gag_launch_vel(
                    g.kind,
                    vec3_to_arr(g.pos),
                    vec3_to_arr(g.dir),
                    g.power,
                    pos_arr,
                    PROP_MAX_SPEED_MPS,
                ) else {
                    continue;
                };
                p.body.set_sleeping(false);
                p.body.set_linear_velocity(arr_to_vec3(launch_vel) * t_scale);
                if let Some(spin) = compute_radial_launch(
                    vec3_to_arr(g.pos),
                    pos_arr,
                    g.radius.max(1.0),
                    g.power * 0.6,
                    p.body.get_mass().max(0.1),
                ) {
                    p.body
                        .apply_torque_impulse(arr_to_vec3(spin.torque_impulse) * t_scale);
                }
                p.gag_cooldown = GAG_LAUNCH_COOLDOWN_SECS;
                p.gag_check_settled = false;
                hit_any = true;
                launched += 1;
                break;
            }
            if !hit_any {
                p.gag_check_settled = sleeping;
            }
        }
        launched
    }

    /// Coat chaos props in a forward cone `(origin, dir, range_m, half_angle_cos)` with the
    /// shared low-friction icy `PhysicsMaterial` and launch them into slippery curling slides;
    /// base material restores automatically when `cryo_timer_secs` expires in `update(dt)`.
    #[allow(clippy::too_many_arguments)]
    pub fn freeze_props_in_cone(
        &mut self,
        origin: Vector3,
        dir: Vector3,
        range_m: f32,
        half_angle_cos: f32,
        slide_power: f32,
        duration_secs: f32,
        queue: &mut DeferredTimeStopQueue,
    ) -> usize {
        if !duration_secs.is_finite() || duration_secs <= 0.0 || !slide_power.is_finite() {
            return 0;
        }
        let origin_arr = vec3_to_arr(origin);
        let dir_arr = vec3_to_arr(dir);
        let Some(axis) = arr_normalize_opt(dir_arr) else {
            return 0;
        };
        let frozen = self.time_frozen;
        let time_scale = self.time_scale;
        let icy_mat = &self.icy_physics_material;
        let mut hit = 0_usize;
        for p in &mut self.props {
            if p.pinned_by_mjolnir || !p.body.is_instance_valid() || !p.body.is_inside_tree() {
                continue;
            }
            let pos = p.body.get_global_position();
            if cone_target_dist_sq(origin_arr, axis, vec3_to_arr(pos), range_m, half_angle_cos)
                .is_none()
            {
                continue;
            }
            p.cryo_timer_secs = p.cryo_timer_secs.max(duration_secs);
            apply_prop_surface_override(
                &mut p.body,
                p.rubber_bounce_timer_secs > 0.0,
                icy_mat,
            );
            if slide_power > 0.0 {
                let mass = p.body.get_mass().max(0.1);
                if let Some((imp_arr, torque_arr)) = compute_cone_prop_impulse(
                    origin_arr,
                    dir_arr,
                    vec3_to_arr(pos),
                    range_m,
                    half_angle_cos,
                    slide_power,
                    CRYO_SLIDE_LIFT_BIAS,
                    mass,
                ) {
                    if frozen {
                        queue.record_prop_impulse(p.rid_id, imp_arr, torque_arr);
                    } else {
                        apply_clamped_prop_impulse(&mut p.body, imp_arr, torque_arr, time_scale);
                    }
                }
            }
            hit += 1;
        }
        hit
    }

    /// Invert heavy vs. light prop `mass` and `gravity_scale` inside `radius_m` of `center` for
    /// `duration_secs` with a playful hop; restores original mass & gravity cleanly in `update(dt)`.
    pub fn scramble_mass_in_radius(
        &mut self,
        center: Vector3,
        radius_m: f32,
        duration_secs: f32,
    ) -> usize {
        if !center.is_finite()
            || !radius_m.is_finite()
            || radius_m <= 0.0
            || !duration_secs.is_finite()
            || duration_secs <= 0.0
        {
            return 0;
        }
        let radius_sq = radius_m * radius_m;
        let time_scale = self.time_scale;
        let frozen = self.time_frozen;
        let mut affected = 0_usize;
        for p in &mut self.props {
            if p.pinned_by_mjolnir || !p.body.is_instance_valid() || !p.body.is_inside_tree() {
                continue;
            }
            let pos = p.body.get_global_position();
            if (pos - center).length_squared() > radius_sq {
                continue;
            }
            let (new_mass_kg, _) = compute_scrambled_mass_and_gravity(p.base_mass_kg);
            let new_grav_scale = effective_prop_gravity_scale(
                p.kind,
                p.base_mass_kg,
                true,
                if p.balloon_timer_secs > 0.0 {
                    p.balloon_count
                } else {
                    0
                },
            );
            p.mass_scramble_timer_secs = p.mass_scramble_timer_secs.max(duration_secs);
            p.body.set_mass(new_mass_kg);
            p.body.set_gravity_scale(gravity_scale_for_time_dilation(
                new_grav_scale,
                time_scale,
            ));
            if !frozen {
                let hop_mps = if new_grav_scale < DEFAULT_GRAVITY_SCALE {
                    MASS_SCRAMBLE_FLOAT_HOP_MPS
                } else {
                    MASS_SCRAMBLE_ANVIL_HOP_MPS
                };
                p.body.set_sleeping(false);
                let mut vel = p.body.get_linear_velocity();
                vel.y = vel.y.max(hop_mps * time_scale);
                let clamped = arr_to_vec3(clamp_vec3_len(
                    vec3_to_arr(vel),
                    PROP_MAX_SPEED_MPS * time_scale,
                ));
                p.body.set_linear_velocity(clamped);
                let spin = MASS_SCRAMBLE_SPIN_RAD_S * time_scale;
                p.body
                    .set_angular_velocity(Vector3::new(spin, spin * 0.65, -spin * 0.45));
            }
            affected += 1;
        }
        affected
    }

    /// Clear and populate caller's scratch `out_rids` with up to `max_count` nearest live prop
    /// RIDs inside `(origin, dir, range_m, half_angle_cos)` using zero heap allocations.
    pub fn collect_props_in_cone(
        &self,
        origin: Vector3,
        dir: Vector3,
        range_m: f32,
        half_angle_cos: f32,
        max_count: usize,
        out_rids: &mut Vec<u64>,
    ) {
        out_rids.clear();
        if max_count == 0 {
            return;
        }
        let origin_arr = vec3_to_arr(origin);
        let Some(axis) = arr_normalize_opt(vec3_to_arr(dir)) else {
            return;
        };
        let cap = max_count.min(CONE_COLLECT_STACK_CAP);
        let mut stack_buf = [(f32::INFINITY, 0_u64); CONE_COLLECT_STACK_CAP];
        let mut count = 0_usize;
        for p in &self.props {
            if p.pinned_by_mjolnir || !p.body.is_instance_valid() || !p.body.is_inside_tree() {
                continue;
            }
            let pos = p.body.get_global_position();
            let Some(dist_sq) =
                cone_target_dist_sq(origin_arr, axis, vec3_to_arr(pos), range_m, half_angle_cos)
            else {
                continue;
            };
            insert_nearest_candidate(&mut stack_buf, &mut count, cap, dist_sq, p.rid_id);
        }
        for &(_, rid_id) in &stack_buf[..count] {
            out_rids.push(rid_id);
        }
    }

    /// Smoothly pull a chaos prop identified by `rid_id` toward `target_pos` (Psi-Crane, Bubble
    /// Lift, Cotton-Candy Katamari), respecting Time Stop, Mjolnir pin, and `PROP_MAX_SPEED_MPS`.
    pub fn hover_prop_by_rid_id(&mut self, rid_id: u64, target_pos: Vector3, pull_gain: f32) -> bool {
        if self.time_frozen {
            return false;
        }
        let time_scale = self.time_scale;
        let Some(idx) = self.prop_index_by_rid_id(rid_id) else {
            return false;
        };
        let p = &mut self.props[idx];
        if p.pinned_by_mjolnir || !p.body.is_instance_valid() || !p.body.is_inside_tree() {
            return false;
        }
        let cur_pos = p.body.get_global_position();
        let cur_vel = p.body.get_linear_velocity();
        let grav_scale = p.body.get_gravity_scale();
        let Some(next_vel) = compute_prop_hover_vel(
            vec3_to_arr(cur_pos),
            vec3_to_arr(cur_vel),
            vec3_to_arr(target_pos),
            pull_gain,
            grav_scale,
            time_scale,
        ) else {
            return false;
        };
        p.body.set_sleeping(false);
        p.body.set_linear_velocity(arr_to_vec3(next_vel));
        let ang = p.body.get_angular_velocity();
        p.body
            .set_angular_velocity(ang * PROP_HOVER_ANGULAR_DAMP_FACTOR);
        true
    }

    /// Launch or slam a chaos prop identified by `rid_id` at velocity `vel`, clamped strictly to
    /// `PROP_MAX_SPEED_MPS` and queued cleanly in `queue` while Time Stop is active.
    pub fn slam_prop_by_rid_id(
        &mut self,
        rid_id: u64,
        vel: Vector3,
        queue: &mut DeferredTimeStopQueue,
    ) -> bool {
        if !vel.is_finite() {
            return false;
        }
        let frozen = self.time_frozen;
        let time_scale = self.time_scale;
        let Some(idx) = self.prop_index_by_rid_id(rid_id) else {
            return false;
        };
        let p = &mut self.props[idx];
        if p.pinned_by_mjolnir || !p.body.is_instance_valid() || !p.body.is_inside_tree() {
            return false;
        }
        let clamped_vel = clamp_vec3_len(vec3_to_arr(vel), PROP_MAX_SPEED_MPS);
        let mass = p.body.get_mass().max(0.1);
        let spin_vel = clamp_vec3_len(
            compute_prop_throw_spin(clamped_vel, mass),
            PROP_MAX_ANGULAR_SPEED_RAD_S,
        );
        if frozen {
            let lin_imp = [
                clamped_vel[0] * mass,
                clamped_vel[1] * mass,
                clamped_vel[2] * mass,
            ];
            let spin_scale = (mass * 0.35).clamp(0.4, 3.0);
            let ang_imp = [
                spin_vel[0] * spin_scale,
                spin_vel[1] * spin_scale,
                spin_vel[2] * spin_scale,
            ];
            queue.record_prop_impulse(rid_id, lin_imp, ang_imp);
            p.impact_cooldown = p.impact_cooldown.min(0.08);
            return true;
        }
        p.body.set_sleeping(false);
        p.body
            .set_linear_velocity(arr_to_vec3(clamped_vel) * time_scale);
        p.body
            .set_angular_velocity(arr_to_vec3(spin_vel) * time_scale);
        p.impact_cooldown = p.impact_cooldown.min(0.08);
        true
    }

    /// Pin (`10,000 kg` kinematic lock) or unpin a prop by `rid_id` for Mjolnir Plush-Hammer
    /// without colliding with Time Stop freeze state.
    pub fn pin_prop_by_rid_id(&mut self, rid_id: u64, pinned: bool) -> bool {
        let frozen = self.time_frozen;
        let time_scale = self.time_scale;
        let Some(idx) = self.prop_index_by_rid_id(rid_id) else {
            return false;
        };
        let p = &mut self.props[idx];
        if !p.body.is_instance_valid() || !p.body.is_inside_tree() {
            return false;
        }
        if pinned {
            p.pinned_by_mjolnir = true;
            p.saved_freeze_lin_vel = Vector3::ZERO;
            p.saved_freeze_ang_vel = Vector3::ZERO;
            p.body.set_mass(MJOLNIR_PIN_MASS_KG);
            p.body.set_freeze_mode(FreezeMode::KINEMATIC);
            p.body.set_freeze_enabled(true);
            p.body.set_linear_velocity(Vector3::ZERO);
            p.body.set_angular_velocity(Vector3::ZERO);
            p.last_vel = Vector3::ZERO;
            return true;
        }
        p.pinned_by_mjolnir = false;
        let restore_mass = if p.mass_scramble_timer_secs > 0.0 {
            compute_scrambled_mass_and_gravity(p.base_mass_kg).0
        } else {
            p.base_mass_kg
        };
        let restore_grav = effective_prop_gravity_scale(
            p.kind,
            p.base_mass_kg,
            p.mass_scramble_timer_secs > 0.0,
            if p.balloon_timer_secs > 0.0 {
                p.balloon_count
            } else {
                0
            },
        );
        p.body.set_mass(restore_mass);
        p.body.set_gravity_scale(gravity_scale_for_time_dilation(
            restore_grav,
            time_scale,
        ));
        if !frozen {
            p.body.set_freeze_enabled(false);
            p.body.set_sleeping(false);
        }
        true
    }

    /// Teleport live, non-pinned props within `radius_m` of `portal_a` or `portal_b` (whose
    /// `portal_cooldown_secs <= 0.0`) cleanly to the opposite portal preserving full velocity.
    pub fn teleport_props_through_portal(
        &mut self,
        portal_a: Vector3,
        portal_b: Vector3,
        radius_m: f32,
        cooldown_secs: f32,
    ) -> usize {
        if self.time_frozen || !cooldown_secs.is_finite() || cooldown_secs < 0.0 {
            return 0;
        }
        let pa = vec3_to_arr(portal_a);
        let pb = vec3_to_arr(portal_b);
        let safe_cd = cooldown_secs.max(PROP_PORTAL_MIN_COOLDOWN_SECS);
        let mut count = 0_usize;
        for p in &mut self.props {
            if p.pinned_by_mjolnir
                || p.portal_cooldown_secs > 0.0
                || !p.body.is_instance_valid()
                || !p.body.is_inside_tree()
            {
                continue;
            }
            let pos = p.body.get_global_position();
            let Some(dest_arr) = compute_portal_teleport_pos(vec3_to_arr(pos), pa, pb, radius_m)
            else {
                continue;
            };
            let lin = p.body.get_linear_velocity();
            let ang = p.body.get_angular_velocity();
            let clamped_lin = arr_to_vec3(clamp_vec3_len(vec3_to_arr(lin), PROP_MAX_SPEED_MPS));
            let clamped_ang = arr_to_vec3(clamp_vec3_len(
                vec3_to_arr(ang),
                PROP_MAX_ANGULAR_SPEED_RAD_S,
            ));
            p.body.set_global_position(arr_to_vec3(dest_arr));
            p.body.set_sleeping(false);
            p.body.set_linear_velocity(clamped_lin);
            p.body.set_angular_velocity(clamped_ang);
            p.last_vel = clamped_lin;
            p.portal_cooldown_secs = safe_cd;
            count += 1;
        }
        count
    }

    /// Pull nearby non-pinned props into a Mach-Blur slipstream wake or Roomba suction vortex
    /// around `center` (along `dir` when non-zero, else omnidirectional inward suction).
    pub fn step_slipstream_pull(
        &mut self,
        center: Vector3,
        dir: Vector3,
        radius_m: f32,
        pull_speed: f32,
        dt: f32,
    ) -> usize {
        if self.time_frozen {
            return 0;
        }
        let center_arr = vec3_to_arr(center);
        let dir_arr = vec3_to_arr(dir);
        let mut affected = 0_usize;
        for p in &mut self.props {
            if p.pinned_by_mjolnir || !p.body.is_instance_valid() || !p.body.is_inside_tree() {
                continue;
            }
            let pos = p.body.get_global_position();
            let vel = p.body.get_linear_velocity();
            let Some(next_vel) = compute_slipstream_pull_vel(
                center_arr,
                dir_arr,
                vec3_to_arr(pos),
                vec3_to_arr(vel),
                radius_m,
                pull_speed,
                dt,
            ) else {
                continue;
            };
            p.body.set_sleeping(false);
            p.body.set_linear_velocity(arr_to_vec3(next_vel));
            let ang = p.body.get_angular_velocity();
            let nudged_ang = clamp_vec3_len(
                [
                    ang.x * 0.94 + PROP_SLIPSTREAM_SPIN_RAD_S * dt,
                    ang.y * 0.94 + PROP_SLIPSTREAM_SPIN_RAD_S * 0.8 * dt,
                    ang.z * 0.94,
                ],
                PROP_MAX_ANGULAR_SPEED_RAD_S,
            );
            p.body.set_angular_velocity(arr_to_vec3(nudged_ang));
            affected += 1;
        }
        affected
    }

    /// Haunt up to 6 nearest non-pinned props within `radius_m` of `center` so they periodically
    /// hop aggressively toward `target_pos` for `duration_secs` (zero heap allocations).
    pub fn trigger_poltergeist_chase(
        &mut self,
        center: Vector3,
        radius_m: f32,
        target_pos: Vector3,
        duration_secs: f32,
    ) -> usize {
        if !center.is_finite()
            || !target_pos.is_finite()
            || !radius_m.is_finite()
            || radius_m <= 0.0
            || !duration_secs.is_finite()
            || duration_secs <= 0.0
        {
            return 0;
        }
        let radius_sq = radius_m * radius_m;
        let mut stack_buf = [(f32::INFINITY, 0_usize); POLTERGEIST_MAX_PROPS];
        let mut count = 0_usize;
        for (idx, p) in self.props.iter().enumerate() {
            if p.pinned_by_mjolnir || !p.body.is_instance_valid() || !p.body.is_inside_tree() {
                continue;
            }
            let pos = p.body.get_global_position();
            let dist_sq = (pos - center).length_squared();
            if dist_sq <= radius_sq {
                insert_nearest_prop_index(
                    &mut stack_buf,
                    &mut count,
                    POLTERGEIST_MAX_PROPS,
                    dist_sq,
                    idx,
                );
            }
        }
        let frozen = self.time_frozen;
        let time_scale = self.time_scale;
        let target_arr = vec3_to_arr(target_pos);
        for (order, &(_, idx)) in stack_buf[..count].iter().enumerate() {
            let p = &mut self.props[idx];
            p.poltergeist_timer_secs = p.poltergeist_timer_secs.max(duration_secs);
            p.poltergeist_target = target_pos;
            p.poltergeist_hop_cooldown_secs =
                POLTERGEIST_HOP_INTERVAL_SECS + (order as f32) * POLTERGEIST_HOP_STAGGER_SECS;
            if !frozen {
                let pos = p.body.get_global_position();
                let mass = p.body.get_mass().max(0.1);
                let (hop_lin, hop_ang) =
                    compute_poltergeist_hop_vel(vec3_to_arr(pos), target_arr, mass);
                p.body.set_sleeping(false);
                p.body.set_linear_velocity(arr_to_vec3(hop_lin) * time_scale);
                p.body
                    .set_angular_velocity(arr_to_vec3(hop_ang) * time_scale);
                p.impact_cooldown = p.impact_cooldown.min(0.12);
            }
        }
        count
    }

    /// Squash prop visual children within `radius_m` of `center` down to `scale.y = 0.18` for
    /// `duration_secs`, restoring smoothly back to original scale upon expiry in `update(dt)`.
    pub fn flatten_props_in_radius(
        &mut self,
        center: Vector3,
        radius_m: f32,
        duration_secs: f32,
    ) -> usize {
        if !center.is_finite()
            || !radius_m.is_finite()
            || radius_m <= 0.0
            || !duration_secs.is_finite()
            || duration_secs <= 0.0
        {
            return 0;
        }
        let radius_sq = radius_m * radius_m;
        let frozen = self.time_frozen;
        let mut count = 0_usize;
        for p in &mut self.props {
            if !p.body.is_instance_valid() || !p.body.is_inside_tree() {
                continue;
            }
            let pos = p.body.get_global_position();
            if (pos - center).length_squared() > radius_sq {
                continue;
            }
            p.flatten_timer_secs = p.flatten_timer_secs.max(duration_secs);
            p.current_flatten_y_scale = PROP_FLATTEN_TARGET_Y_SCALE;
            apply_prop_visual_scale(p);
            if !frozen && !p.pinned_by_mjolnir {
                p.body.set_sleeping(false);
                let mut vel = p.body.get_linear_velocity();
                vel.y = vel.y.min(-1.5 * self.time_scale);
                p.body.set_linear_velocity(vel);
            }
            count += 1;
        }
        count
    }

    /// Attach a helium balloon to prop `rid_id` (stacking up to `5`), applying buoyant negative
    /// `gravity_scale` and gentle upward lift; restores normal gravity on expiry in `update(dt)`.
    pub fn attach_helium_balloon_to_prop(&mut self, rid_id: u64, duration_secs: f32) -> u8 {
        if !duration_secs.is_finite() || duration_secs <= 0.0 {
            return 0;
        }
        let frozen = self.time_frozen;
        let time_scale = self.time_scale;
        let Some(idx) = self.prop_index_by_rid_id(rid_id) else {
            return 0;
        };
        let p = &mut self.props[idx];
        if p.pinned_by_mjolnir || !p.body.is_instance_valid() || !p.body.is_inside_tree() {
            return 0;
        }
        p.balloon_count = p.balloon_count.saturating_add(1).min(PROP_MAX_BALLOONS);
        p.balloon_timer_secs = p.balloon_timer_secs.max(duration_secs);
        let base_grav = compute_prop_balloon_gravity_scale(p.balloon_count);
        p.body
            .set_gravity_scale(gravity_scale_for_time_dilation(base_grav, time_scale));
        if !frozen {
            p.body.set_sleeping(false);
            let mut vel = p.body.get_linear_velocity();
            let target_rise = (PROP_BALLOON_NUDGE_UP_MPS
                + 0.45 * (p.balloon_count.saturating_sub(1)) as f32)
                .min(PROP_BALLOON_MAX_RISE_SPEED_MPS)
                * time_scale;
            vel.y = vel.y.max(target_rise);
            let clamped = arr_to_vec3(clamp_vec3_len(
                vec3_to_arr(vel),
                PROP_MAX_SPEED_MPS * time_scale,
            ));
            p.body.set_linear_velocity(clamped);
        }
        p.balloon_count
    }

    /// Coat prop `rid_id` with the shared `0.95` restitution bouncy `PhysicsMaterial` + playful
    /// bounce impulse for `duration_secs`; restores base material cleanly on expiry in `update(dt)`.
    pub fn apply_rubber_chicken_bounce_prop(&mut self, rid_id: u64, duration_secs: f32) -> bool {
        if !duration_secs.is_finite() || duration_secs <= 0.0 {
            return false;
        }
        let frozen = self.time_frozen;
        let time_scale = self.time_scale;
        let Some(idx) = self.prop_index_by_rid_id(rid_id) else {
            return false;
        };
        let bouncy_mat = &self.bouncy_physics_material;
        let p = &mut self.props[idx];
        if p.pinned_by_mjolnir || !p.body.is_instance_valid() || !p.body.is_inside_tree() {
            return false;
        }
        p.rubber_bounce_timer_secs = p.rubber_bounce_timer_secs.max(duration_secs);
        p.body.set_physics_material_override(bouncy_mat);
        p.body.set_linear_damp(RUBBER_BOUNCE_LINEAR_DAMP);
        p.body.set_angular_damp(RUBBER_BOUNCE_ANGULAR_DAMP);
        if !frozen {
            p.body.set_sleeping(false);
            let cur_vel = p.body.get_linear_velocity();
            let golden_ratio = 0.5 * (1.0 + 5.0_f32.sqrt());
            let angle = (rid_id as f32) * golden_ratio;
            let bounce_vel = clamp_vec3_len(
                [
                    cur_vel.x + angle.cos() * RUBBER_BOUNCE_IMPULSE_HORIZ_MPS * time_scale,
                    cur_vel.y.max(0.0) + RUBBER_BOUNCE_IMPULSE_UP_MPS * time_scale,
                    cur_vel.z + angle.sin() * RUBBER_BOUNCE_IMPULSE_HORIZ_MPS * time_scale,
                ],
                PROP_MAX_SPEED_MPS * time_scale,
            );
            p.body.set_linear_velocity(arr_to_vec3(bounce_vel));
            let spin = RUBBER_BOUNCE_SPIN_RAD_S * time_scale;
            p.body
                .set_angular_velocity(Vector3::new(spin, spin * 0.75, -spin * 0.6));
            p.impact_cooldown = p.impact_cooldown.min(0.12);
        }
        true
    }

    /// Coat props within `radius_m` of `center` with the shared icy low-friction material and
    /// kick them into a sideways-fishtailing lane slide; restores material on expiry in `update(dt)`.
    pub fn apply_slick_lane_props(
        &mut self,
        center: Vector3,
        radius_m: f32,
        slide_dir: Vector3,
        power: f32,
        duration_secs: f32,
    ) -> usize {
        if !center.is_finite()
            || !slide_dir.is_finite()
            || !radius_m.is_finite()
            || radius_m <= 0.0
            || !power.is_finite()
            || power < 0.0
            || !duration_secs.is_finite()
            || duration_secs <= 0.0
        {
            return 0;
        }
        let center_arr = vec3_to_arr(center);
        let dir_arr = vec3_to_arr(slide_dir);
        let frozen = self.time_frozen;
        let time_scale = self.time_scale;
        let icy_mat = &self.icy_physics_material;
        let mut count = 0_usize;
        for p in &mut self.props {
            if p.pinned_by_mjolnir || !p.body.is_instance_valid() || !p.body.is_inside_tree() {
                continue;
            }
            let pos = p.body.get_global_position();
            let mass = p.body.get_mass().max(0.1);
            let Some((lin_imp, torque_imp)) = compute_slick_lane_prop_impulse(
                center_arr,
                dir_arr,
                vec3_to_arr(pos),
                radius_m,
                power,
                mass,
            ) else {
                continue;
            };
            p.slick_timer_secs = p.slick_timer_secs.max(duration_secs);
            apply_prop_surface_override(
                &mut p.body,
                p.rubber_bounce_timer_secs > 0.0,
                icy_mat,
            );
            if !frozen && power > 0.0 {
                apply_clamped_prop_impulse(&mut p.body, lin_imp, torque_imp, time_scale);
                p.impact_cooldown = p.impact_cooldown.min(0.15);
            }
            count += 1;
        }
        count
    }

    /// Apply Horizon-Flipper sideways gravitational pull `accel` to non-pinned props within
    /// `radius_m` of `center` for fixed step `dt` (zero heap allocations).
    pub fn apply_sideways_gravity_props(
        &mut self,
        center: Vector3,
        radius_m: f32,
        accel: Vector3,
        dt: f32,
    ) -> usize {
        if self.time_frozen {
            return 0;
        }
        let center_arr = vec3_to_arr(center);
        let accel_arr = vec3_to_arr(accel);
        let time_scale = self.time_scale;
        let mut affected = 0_usize;
        for p in &mut self.props {
            if p.pinned_by_mjolnir || !p.body.is_instance_valid() || !p.body.is_inside_tree() {
                continue;
            }
            let pos = p.body.get_global_position();
            let vel = p.body.get_linear_velocity();
            let ang = p.body.get_angular_velocity();
            let Some((next_vel, next_ang)) = compute_sideways_gravity_prop_vel(
                center_arr,
                vec3_to_arr(pos),
                vec3_to_arr(vel),
                vec3_to_arr(ang),
                radius_m,
                accel_arr,
                dt * time_scale,
            ) else {
                continue;
            };
            let clamped_vel = clamp_vec3_len(next_vel, PROP_MAX_SPEED_MPS * time_scale);
            let clamped_ang = clamp_vec3_len(next_ang, PROP_MAX_ANGULAR_SPEED_RAD_S * time_scale);
            p.body.set_sleeping(false);
            p.body.set_linear_velocity(arr_to_vec3(clamped_vel));
            p.body.set_angular_velocity(arr_to_vec3(clamped_ang));
            affected += 1;
        }
        affected
    }

    /// Quantum Swap-Shades exact position + linear velocity swap on prop `rid_id`, returning its
    /// previous `(old_pos, old_vel)` when the swap succeeds.
    pub fn swap_prop_pose_and_vel(
        &mut self,
        rid_id: u64,
        new_pos: Vector3,
        new_vel: Vector3,
    ) -> Option<(Vector3, Vector3)> {
        if !new_pos.is_finite() || !new_vel.is_finite() {
            return None;
        }
        let frozen = self.time_frozen;
        let time_scale = self.time_scale;
        let idx = self.prop_index_by_rid_id(rid_id)?;
        let p = &mut self.props[idx];
        if p.pinned_by_mjolnir || !p.body.is_instance_valid() || !p.body.is_inside_tree() {
            return None;
        }
        let old_pos = p.body.get_global_position();
        let old_vel = if frozen {
            p.saved_freeze_lin_vel
        } else {
            p.body.get_linear_velocity()
        };
        let clamped_new = arr_to_vec3(clamp_vec3_len(
            vec3_to_arr(new_vel),
            PROP_MAX_SPEED_MPS * time_scale,
        ));
        p.body.set_global_position(new_pos);
        if frozen {
            p.saved_freeze_lin_vel = clamped_new;
        } else {
            p.body.set_sleeping(false);
            p.body.set_linear_velocity(clamped_new);
            p.last_vel = clamped_new;
        }
        p.impact_cooldown = p.impact_cooldown.min(0.12);
        Some((old_pos, old_vel))
    }

    /// Hyper-Winch plasma bungee slamming two distinct props (`rid_a`, `rid_b`) into each other
    /// at `pull_speed`, returning their live `(pos_a, pos_b)` endpoints for beam VFX.
    pub fn apply_winch_pull_between_props(
        &mut self,
        rid_a: u64,
        rid_b: u64,
        pull_speed: f32,
    ) -> Option<(Vector3, Vector3)> {
        if self.time_frozen || rid_a == rid_b || !pull_speed.is_finite() || pull_speed <= 0.0 {
            return None;
        }
        let idx_a = self.prop_index_by_rid_id(rid_a)?;
        let idx_b = self.prop_index_by_rid_id(rid_b)?;
        if self.props[idx_a].pinned_by_mjolnir
            || self.props[idx_b].pinned_by_mjolnir
            || !self.props[idx_a].body.is_instance_valid()
            || !self.props[idx_a].body.is_inside_tree()
            || !self.props[idx_b].body.is_instance_valid()
            || !self.props[idx_b].body.is_inside_tree()
        {
            return None;
        }
        let pos_a = self.props[idx_a].body.get_global_position();
        let vel_a = self.props[idx_a].body.get_linear_velocity();
        let mass_a = self.props[idx_a].body.get_mass().max(0.1);
        let pos_b = self.props[idx_b].body.get_global_position();
        let vel_b = self.props[idx_b].body.get_linear_velocity();
        let mass_b = self.props[idx_b].body.get_mass().max(0.1);
        let (next_a, ang_a, next_b, ang_b) = compute_winch_slam_velocities(
            vec3_to_arr(pos_a),
            vec3_to_arr(vel_a),
            mass_a,
            vec3_to_arr(pos_b),
            vec3_to_arr(vel_b),
            mass_b,
            pull_speed,
        )?;
        let time_scale = self.time_scale;
        let pa = &mut self.props[idx_a];
        pa.body.set_sleeping(false);
        pa.body.set_linear_velocity(arr_to_vec3(next_a) * time_scale);
        pa.body.set_angular_velocity(arr_to_vec3(ang_a) * time_scale);
        pa.impact_cooldown = pa.impact_cooldown.min(0.10);

        let pb = &mut self.props[idx_b];
        pb.body.set_sleeping(false);
        pb.body.set_linear_velocity(arr_to_vec3(next_b) * time_scale);
        pb.body.set_angular_velocity(arr_to_vec3(ang_b) * time_scale);
        pb.impact_cooldown = pb.impact_cooldown.min(0.10);
        Some((pos_a, pos_b))
    }
}

/// Pure-Rust O(1) index sync helper mirroring `Vec::swap_remove(idx)` on `rid_to_index`.
#[inline]
fn sync_swap_remove_rid_index(
    rid_to_index: &mut HashMap<u64, usize>,
    removed_rid_id: u64,
    moved_rid_id: Option<u64>,
    idx: usize,
) {
    rid_to_index.remove(&removed_rid_id);
    if let Some(moved_id) = moved_rid_id {
        rid_to_index.insert(moved_id, idx);
    }
}

/// Pure-Rust grab handle resolver ensuring landmark `retain` / hoard `swap_remove` index shifts
/// resolve to the true prop (or `None` when unloaded) instead of aliasing an unrelated prop.
#[inline]
fn resolve_tracked_grab_index(
    active_grab: Option<(usize, u64)>,
    requested_idx: usize,
    rid_to_index: &HashMap<u64, usize>,
    props_len: usize,
) -> Option<usize> {
    if let Some((tracked_idx, tracked_rid_id)) = active_grab
        && tracked_idx == requested_idx
    {
        return rid_to_index
            .get(&tracked_rid_id)
            .copied()
            .filter(|&live_idx| live_idx < props_len);
    }
    (requested_idx < props_len).then_some(requested_idx)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn all_prop_kinds_slugs_round_trip_uniquely() {
        let mut seen_kinds = HashSet::new();
        let mut seen_slugs = HashSet::new();
        for kind in ALL_PROP_KINDS {
            assert!(seen_kinds.insert(kind), "Duplicate PropKind entry: {kind:?}");
            let slug = prop_kind_slug(kind);
            assert!(!slug.is_empty(), "Empty slug for {kind:?}");
            assert!(
                slug.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_'),
                "Slug '{slug}' for {kind:?} must be ASCII snake_case"
            );
            assert!(seen_slugs.insert(slug), "Duplicate slug '{slug}'");
            assert_eq!(prop_kind_from_slug(slug), Some(kind));

            let (label, stunt, points, mass_kg, _hoardable) = prop_kind_meta(kind);
            assert!(!label.is_empty() && !stunt.is_empty());
            assert!(points > 0 && mass_kg > 0.0);
        }
        assert_eq!(seen_kinds.len(), 45);
        assert_eq!(prop_kind_from_slug("unknown_prop"), None);
    }

    #[test]
    fn story_shiny_mapping_matches_prop_kinds_and_labels() {
        let expected = [
            (PropKind::StoryRustyLadle, ShinyKind::RustySoupLadle),
            (PropKind::StoryCrackedTeacup, ShinyKind::CrackedTeacup),
            (PropKind::StoryOldPhoto, ShinyKind::OldPhoto),
            (PropKind::StoryGlowingTrophy, ShinyKind::GlowingKidsTrophy),
        ];
        for (kind, shiny) in expected {
            assert_eq!(story_shiny_from_prop_kind(kind), Some(shiny));
            let (label, _stunt, _pts, _mass, hoardable) = prop_kind_meta(kind);
            assert!(hoardable, "story shiny {kind:?} must be hoardable");
            assert_eq!(story_shiny_from_label(label), Some(shiny));
            assert_eq!(story_shiny_from_label(prop_kind_slug(kind)), Some(shiny));
            assert_eq!(story_shiny_from_label(shiny.id()), Some(shiny));
        }
        assert_eq!(story_shiny_from_prop_kind(PropKind::MarbleBust), None);
        assert_eq!(story_shiny_from_prop_kind(PropKind::PuddleCone), None);
        assert_eq!(story_shiny_from_label("Marble Bust"), None);
    }

    #[test]
    fn prop_gravity_scales_match_canonical_defaults() {
        assert!((prop_gravity_scale(PropKind::Balloon) - 0.12).abs() < 1e-6);
        assert!((prop_gravity_scale(PropKind::BeachBall) - 0.55).abs() < 1e-6);
        assert!((prop_gravity_scale(PropKind::SoccerBall) - 0.62).abs() < 1e-6);
        assert!((prop_gravity_scale(PropKind::PaperAirplane) - 0.34).abs() < 1e-6);
        for kind in ALL_PROP_KINDS {
            if !matches!(
                kind,
                PropKind::Balloon
                    | PropKind::BeachBall
                    | PropKind::SoccerBall
                    | PropKind::PaperAirplane
            ) {
                assert!((prop_gravity_scale(kind) - 1.0).abs() < 1e-6);
            }
        }
    }

    #[test]
    fn cone_prop_impulse_filters_angle_range_and_produces_lift() {
        let hit = compute_cone_prop_impulse(
            [0.0, 0.5, 0.0],
            [0.0, 0.0, -1.0],
            [0.0, 0.5, -4.0],
            10.0,
            0.7,
            14.0,
            0.4,
            2.0,
        );
        let (imp, torque) = hit.expect("prop directly ahead should be hit");
        assert!(imp[2] < 0.0 && imp[1] > 0.0);
        assert!(arr_dot(torque, torque).sqrt() <= ABILITY_MAX_SPIN_TORQUE_NM + 1e-4);

        // Behind origin or outside cone angle must miss.
        assert!(
            compute_cone_prop_impulse(
                [0.0, 0.5, 0.0],
                [0.0, 0.0, -1.0],
                [0.0, 0.5, 3.0],
                10.0,
                0.7,
                14.0,
                0.4,
                2.0,
            )
            .is_none()
        );
        assert!(
            compute_cone_prop_impulse(
                [0.0, 0.5, 0.0],
                [0.0, 0.0, -1.0],
                [6.0, 0.5, -1.0],
                10.0,
                0.85,
                14.0,
                0.4,
                2.0,
            )
            .is_none()
        );
        // NaN inputs fail safely to None.
        assert!(
            compute_cone_prop_impulse(
                [f32::NAN, 0.0, 0.0],
                [0.0, 0.0, -1.0],
                [0.0, 0.0, -2.0],
                10.0,
                0.7,
                10.0,
                0.3,
                2.0,
            )
            .is_none()
        );
    }

    #[test]
    fn beam_prop_impulse_checks_cylinder_and_rejects_behind() {
        let hit = compute_beam_prop_impulse(
            [0.0, 1.0, 0.0],
            [1.0, 0.0, 0.0],
            [8.0, 1.4, 0.3],
            16.0,
            1.2,
            18.0,
            2.0,
        );
        let (imp, _) = hit.expect("prop inside laser cylinder should be hit");
        assert!(imp[0] > 0.0 && imp[1] > 0.0);

        // Outside beam radius misses.
        assert!(
            compute_beam_prop_impulse(
                [0.0, 1.0, 0.0],
                [1.0, 0.0, 0.0],
                [8.0, 3.5, 0.0],
                16.0,
                1.2,
                18.0,
                2.0,
            )
            .is_none()
        );
        // Behind origin misses.
        assert!(
            compute_beam_prop_impulse(
                [0.0, 1.0, 0.0],
                [1.0, 0.0, 0.0],
                [-2.0, 1.0, 0.0],
                16.0,
                1.2,
                18.0,
                2.0,
            )
            .is_none()
        );
    }

    #[test]
    fn zero_g_and_magnet_vortex_clamp_and_steer_smoothly() {
        let (zg_vel, zg_ang) = compute_zero_g_prop_vel(
            [0.0, 0.0, 0.0],
            [2.0, 0.5, 0.0],
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 0.0],
            8.0,
            13.0,
            FIXED_PHYSICS_DT_SECS,
        )
        .expect("prop inside zero-g sphere should float");
        assert!(zg_vel[1] > 0.0, "expected upward buoyancy: {zg_vel:?}");
        assert!(zg_vel[2] > 0.0, "expected gentle swirl: {zg_vel:?}");
        assert!(arr_dot(zg_ang, zg_ang) > 0.0);
        assert!(arr_dot(zg_vel, zg_vel).sqrt() <= PROP_MAX_SPEED_MPS + 1e-4);
        assert!(
            compute_zero_g_prop_vel(
                [0.0; 3],
                [12.0, 0.0, 0.0],
                [0.0; 3],
                [0.0; 3],
                8.0,
                13.0,
                FIXED_PHYSICS_DT_SECS,
            )
            .is_none()
        );

        let mag_vel = compute_magnet_vortex_vel(
            [0.0, 0.0, 0.0],
            [6.0, 0.2, 0.0],
            [0.0, 0.0, 0.0],
            12.0,
            14.0,
            10.0,
            FIXED_PHYSICS_DT_SECS,
        )
        .expect("prop inside magnet radius should orbit");
        assert!(mag_vel[0] < 0.0, "should pull inward toward center: {mag_vel:?}");
        assert!(mag_vel[1] > 0.0, "should lift to orbit height: {mag_vel:?}");
        assert!(mag_vel[2] > 0.0, "should swirl tangentially: {mag_vel:?}");
        assert!(arr_dot(mag_vel, mag_vel).sqrt() <= PROP_MAX_SPEED_MPS + 1e-4);
    }

    #[test]
    fn plunger_cone_and_yank_vel_return_clamped_inbound_arc() {
        let axis = [0.0, 0.0, -1.0];
        assert!(plunger_cone_dist_sq([0.0; 3], axis, [0.0, 0.0, -8.0], 18.0).is_some());
        assert!(plunger_cone_dist_sq([0.0; 3], axis, [0.0, 0.0, 4.0], 18.0).is_none());

        let (lin, ang) = compute_plunger_yank_vel([0.0, 1.0, 0.0], [0.0, 1.0, -10.0], 24.0);
        assert!(lin[2] > 0.0 && lin[1] > 0.0);
        assert!(arr_dot(lin, lin).sqrt() <= PROP_MAX_SPEED_MPS + 1e-4);
        assert!(arr_dot(ang, ang) > 0.0);

        let (clamped, _) = compute_plunger_yank_vel([0.0; 3], [0.0, 0.0, -10.0], 500.0);
        assert!(arr_dot(clamped, clamped).sqrt() <= PROP_MAX_SPEED_MPS + 1e-4);
    }

    #[test]
    fn segment_sphere_hit_and_beam_shrink_helpers_validate_bounds() {
        // Segment passing cleanly near target returns earliest t and closest point.
        let (t, hit) = segment_sphere_hit([0.0, 1.0, 0.0], [10.0, 1.0, 0.0], [4.0, 1.2, 0.0], 0.5)
            .expect("segment should hit target sphere");
        assert!((t - 0.4).abs() < 1e-4);
        assert!((hit[0] - 4.0).abs() < 1e-4);

        // Miss outside radius or NaN returns None.
        assert!(segment_sphere_hit([0.0, 1.0, 0.0], [10.0, 1.0, 0.0], [4.0, 3.0, 0.0], 0.5).is_none());
        assert!(segment_sphere_hit([f32::NAN, 0.0, 0.0], [10.0, 0.0, 0.0], [4.0, 0.0, 0.0], 1.0).is_none());

        // Beam cylinder test matches Shrink Ray envelope.
        assert!(point_inside_beam_cylinder([0.0, 1.0, 0.0], [0.0, 0.0, -1.0], [0.5, 1.0, -8.0], 16.0, 1.2));
        assert!(!point_inside_beam_cylinder([0.0, 1.0, 0.0], [0.0, 0.0, -1.0], [3.0, 1.0, -8.0], 16.0, 1.2));
        assert!(!point_inside_beam_cylinder([0.0, 1.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 3.0], 16.0, 1.2));

        // Shrink timer steps smoothly down to target and restores back to 1.0 after expiry.
        let mut timer = 0.5_f32;
        let mut scale = 1.0_f32;
        for _ in 0..30 {
            step_prop_shrink_scale(&mut timer, &mut scale, 0.4, FIXED_PHYSICS_DT_SECS);
        }
        assert!(timer <= 1e-4 && (scale - 0.4).abs() < 0.05);
        for _ in 0..120 {
            step_prop_shrink_scale(&mut timer, &mut scale, 0.4, FIXED_PHYSICS_DT_SECS);
        }
        assert!((scale - 1.0).abs() < 1e-4, "shrink scale failed to restore: {scale}");
    }

    #[test]
    fn banana_slip_prop_impulse_launches_upward_with_clamped_spin() {
        let (lin, torq) = compute_banana_slip_prop_impulse(
            [0.0, 0.0, 0.0],
            [0.5, 0.2, 0.0],
            [4.0, 0.0, 0.0],
            2.0,
            12.0,
            2.0,
        )
        .expect("prop over peel should slip");
        assert!(lin[0] > 0.0 && lin[1] > 0.0);
        assert!(arr_dot(torq, torq).sqrt() <= PROP_SLIP_SPIN_TORQUE_NM + 1e-4);
        assert!(
            compute_banana_slip_prop_impulse([0.0; 3], [5.0, 0.0, 0.0], [0.0; 3], 2.0, 12.0, 2.0)
                .is_none()
        );
    }

    #[test]
    fn cone_collect_mass_scramble_hover_portal_and_slipstream_math_hold() {
        // Cone collector sorts nearest K cleanly without allocating.
        let axis = [0.0, 0.0, -1.0];
        let mut buf = [(f32::INFINITY, 0_u64); 4];
        let mut len = 0_usize;
        for (id, pos) in [
            (10_u64, [0.0, 0.0, -8.0]),
            (20_u64, [0.0, 0.0, -2.0]),
            (30_u64, [0.0, 0.0, -5.0]),
            (40_u64, [0.0, 0.0, 4.0]),  // behind
            (50_u64, [0.0, 0.0, -1.0]),
        ] {
            if let Some(d_sq) = cone_target_dist_sq([0.0; 3], axis, pos, 12.0, 0.7) {
                insert_nearest_candidate(&mut buf, &mut len, 3, d_sq, id);
            }
        }
        assert_eq!(len, 3);
        assert_eq!(buf[0].1, 50);
        assert_eq!(buf[1].1, 20);
        assert_eq!(buf[2].1, 30);

        // Mass scrambler inverts heavy->floaty and light->anvil cleanly.
        let (heavy_new_m, heavy_new_g) = compute_scrambled_mass_and_gravity(12.0);
        assert!(heavy_new_m < 1.0 && heavy_new_g < 0.5);
        let (light_new_m, light_new_g) = compute_scrambled_mass_and_gravity(0.6);
        assert!(light_new_m >= MASS_SCRAMBLE_HEAVY_MASS_MIN_KG && light_new_g > 1.5);

        // Hover velocity steers smoothly toward target and clamps strictly to PROP_MAX_SPEED_MPS.
        let hover = compute_prop_hover_vel([0.0, 0.0, 0.0], [0.0; 3], [0.0, 4.0, -6.0], 8.0, 1.0, 1.0)
            .expect("valid hover pull");
        assert!(hover[1] > 0.0 && hover[2] < 0.0);
        assert!(arr_dot(hover, hover).sqrt() <= PROP_MAX_SPEED_MPS + 1e-4);
        let extreme_hover =
            compute_prop_hover_vel([0.0; 3], [0.0; 3], [1000.0, 0.0, 0.0], 20.0, 1.0, 1.0).unwrap();
        assert!(arr_dot(extreme_hover, extreme_hover).sqrt() <= PROP_MAX_SPEED_MPS + 1e-4);

        // Portal teleport switches A->B and B->A while rejecting outside radius.
        let dest_b = compute_portal_teleport_pos(
            [1.0, 0.5, 0.0],
            [0.0, 0.0, 0.0],
            [20.0, 5.0, -10.0],
            2.0,
        )
        .expect("inside portal A");
        assert!((dest_b[0] - 20.0).abs() < 1e-4 && dest_b[1] > 5.0 && (dest_b[2] + 10.0).abs() < 1e-4);
        let dest_a = compute_portal_teleport_pos(
            [20.4, 5.2, -10.0],
            [0.0, 0.0, 0.0],
            [20.0, 5.0, -10.0],
            2.0,
        )
        .expect("inside portal B");
        assert!((dest_a[0] - 0.0).abs() < 1e-4 && dest_a[1] > 0.0);
        assert!(
            compute_portal_teleport_pos([10.0, 0.0, 0.0], [0.0; 3], [20.0, 0.0, 0.0], 2.0).is_none()
        );

        // Slipstream pull combines inward suction and forward draft, and handles zero-dir Roomba suction.
        let slip = compute_slipstream_pull_vel(
            [0.0, 0.0, 0.0],
            [0.0, 0.0, -1.0],
            [3.0, 0.0, 0.0],
            [0.0; 3],
            6.0,
            14.0,
            FIXED_PHYSICS_DT_SECS,
        )
        .expect("prop inside slipstream");
        assert!(slip[0] < 0.0 && slip[2] < 0.0 && slip[1] > 0.0);
        let roomba = compute_slipstream_pull_vel(
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 0.0],
            [3.0, 0.0, 0.0],
            [0.0; 3],
            6.0,
            12.0,
            FIXED_PHYSICS_DT_SECS,
        )
        .expect("prop inside roomba suction");
        assert!(roomba[0] < 0.0 && roomba[1] > 0.0);
        assert!(arr_dot(roomba, roomba).sqrt() <= PROP_MAX_SPEED_MPS + 1e-4);
    }

    #[test]
    fn pack3_prop_hooks_math_validates_poltergeist_flatten_balloon_slick_sideways_winch() {
        // Poltergeist top-K selector picks up to 6 nearest props cleanly without heap allocs.
        let mut top = [(f32::INFINITY, 0_usize); POLTERGEIST_MAX_PROPS];
        let mut len = 0_usize;
        for (idx, d_sq) in [
            (0, 40.0),
            (1, 5.0),
            (2, 18.0),
            (3, 2.0),
            (4, 30.0),
            (5, 9.0),
            (6, 1.0),
            (7, 12.0),
        ] {
            insert_nearest_prop_index(&mut top, &mut len, POLTERGEIST_MAX_PROPS, d_sq, idx);
        }
        assert_eq!(len, POLTERGEIST_MAX_PROPS);
        assert_eq!(top[0].1, 6);
        assert_eq!(top[1].1, 3);
        assert_eq!(top[2].1, 1);

        // Poltergeist hop launches aggressively toward target with upward hop and spin.
        let (hop_lin, hop_ang) =
            compute_poltergeist_hop_vel([0.0, 0.5, 0.0], [10.0, 0.5, 0.0], 2.5);
        assert!(hop_lin[0] > 4.0 && hop_lin[1] > 2.0);
        assert!(arr_dot(hop_lin, hop_lin).sqrt() <= PROP_MAX_SPEED_MPS + 1e-4);
        assert!(arr_dot(hop_ang, hop_ang) > 0.0);

        // Flatten Y scale squashes to 0.18 while active and restores smoothly to 1.0 after expiry.
        let mut flat_timer = 0.5_f32;
        let mut flat_y = 1.0_f32;
        for _ in 0..30 {
            step_prop_flatten_y_scale(&mut flat_timer, &mut flat_y, FIXED_PHYSICS_DT_SECS);
        }
        assert!(flat_timer <= 1e-4 && (flat_y - PROP_FLATTEN_TARGET_Y_SCALE).abs() < 0.05);
        for _ in 0..140 {
            step_prop_flatten_y_scale(&mut flat_timer, &mut flat_y, FIXED_PHYSICS_DT_SECS);
        }
        assert!((flat_y - 1.0).abs() < 1e-4, "flatten Y scale failed to restore: {flat_y}");

        // Helium balloon gravity scale grows strictly more buoyant up to 5 balloons.
        let g1 = compute_prop_balloon_gravity_scale(1);
        let g3 = compute_prop_balloon_gravity_scale(3);
        let g5 = compute_prop_balloon_gravity_scale(5);
        let g9 = compute_prop_balloon_gravity_scale(9);
        assert!(g1 < 0.0 && g3 < g1 && g5 < g3 && (g5 - g9).abs() < 1e-6);
        assert!(effective_prop_gravity_scale(PropKind::MarbleBust, 14.0, true, 2) < 0.0);
        assert!(
            (effective_prop_gravity_scale(PropKind::Balloon, 0.4, false, 0) - BALLOON_GRAVITY_SCALE)
                .abs()
                < 1e-6
        );

        // Slick lane impulse pushes along lane with sideways fishtail slip inside radius.
        let (slick_lin, slick_torq) = compute_slick_lane_prop_impulse(
            [0.0, 0.0, 0.0],
            [0.0, 0.0, -1.0],
            [1.5, 0.2, -1.0],
            6.0,
            14.0,
            2.0,
        )
        .expect("prop inside slick lane should slip");
        assert!(slick_lin[2] < 0.0 && slick_lin[0].abs() > 0.5);
        assert!(arr_dot(slick_torq, slick_torq).sqrt() <= ABILITY_MAX_SPIN_TORQUE_NM + 1e-4);
        assert!(
            compute_slick_lane_prop_impulse([0.0; 3], [0.0, 0.0, -1.0], [10.0, 0.0, 0.0], 6.0, 14.0, 2.0)
                .is_none()
        );

        // Sideways gravity pulls along flipped horizon axis and clamps speed strictly.
        let (sg_vel, sg_ang) = compute_sideways_gravity_prop_vel(
            [0.0, 0.0, 0.0],
            [2.0, 0.5, 0.0],
            [0.0; 3],
            [0.0; 3],
            12.0,
            [14.0, 0.0, 0.0],
            FIXED_PHYSICS_DT_SECS,
        )
        .expect("prop inside sideways gravity should accelerate");
        assert!(sg_vel[0] > 0.0 && sg_vel[1] > 0.0);
        assert!(arr_dot(sg_vel, sg_vel).sqrt() <= PROP_MAX_SPEED_MPS + 1e-4);
        assert!(arr_dot(sg_ang, sg_ang) > 0.0);

        // Hyper-Winch slams two props toward each other with inverse-mass weighting and speed clamping.
        let (va, _aa, vb, _ab) = compute_winch_slam_velocities(
            [-4.0, 1.0, 0.0],
            [0.0; 3],
            1.0,
            [4.0, 1.0, 0.0],
            [0.0; 3],
            5.0,
            18.0,
        )
        .expect("valid winch pair should compute opposing velocities");
        assert!(va[0] > 0.0 && vb[0] < 0.0);
        assert!(va[0].abs() > vb[0].abs(), "lighter prop A should accelerate faster than heavy B");
        assert!(arr_dot(va, va).sqrt() <= PROP_MAX_SPEED_MPS + 1e-4);
        assert!(arr_dot(vb, vb).sqrt() <= PROP_MAX_SPEED_MPS + 1e-4);
    }

    #[test]
    fn rid_index_sync_and_grab_resolution_prevent_stale_usize_aliasing() {
        let mut rids = vec![100_u64, 200, 300, 400];
        let mut index: HashMap<u64, usize> =
            rids.iter().enumerate().map(|(i, &id)| (id, i)).collect();

        // Grab prop rid=300 initially at index 2.
        let active_grab = Some((2_usize, 300_u64));
        assert_eq!(resolve_tracked_grab_index(active_grab, 2, &index, rids.len()), Some(2));

        // Landmark unload removes rid=100 (index 0) and shifts rid=300 -> index 1 while rid=400 takes index 2!
        rids.retain(|&id| id != 100);
        index.clear();
        for (i, &id) in rids.iter().enumerate() {
            index.insert(id, i);
        }
        assert_eq!(rids[2], 400);
        // Stale caller passing old idx=2 resolves to rid=300 at live idx=1 (NOT aliased rid=400!).
        assert_eq!(resolve_tracked_grab_index(active_grab, 2, &index, rids.len()), Some(1));

        // Hoarding/removing rid=300 via swap_remove updates index map in O(1); old grab now resolves to None!
        let removed = rids.swap_remove(1);
        sync_swap_remove_rid_index(&mut index, removed, rids.get(1).copied(), 1);
        assert_eq!(index.get(&300), None);
        assert_eq!(index.get(&400), Some(&1));
        assert_eq!(resolve_tracked_grab_index(active_grab, 2, &index, rids.len()), None);
    }

    #[test]
    fn clamped_prop_impulse_sanitizes_nan_clamps_runaway_and_caps_torque() {
        // NaN linear/torque impulses sanitize cleanly to zero impulses with zero NaN leakage.
        let (nan_lin, nan_torq) = compute_clamped_prop_impulse_action(
            [0.0; 3],
            [f32::NAN, 10.0, 0.0],
            [f32::INFINITY, 0.0, 0.0],
            1.5,
            1.0,
        );
        assert_eq!(nan_lin, ClampedPropImpulse::ApplyLinear([0.0; 3]));
        assert_eq!(nan_torq, [0.0; 3]);

        // Extreme impulse on a light prop overrides to clamped PROP_MAX_SPEED_MPS instead of exploding.
        let (extreme_lin, extreme_torq) = compute_clamped_prop_impulse_action(
            [0.0; 3],
            [500.0, 0.0, 0.0],
            [0.0, 500.0, 0.0],
            0.25,
            1.0,
        );
        match extreme_lin {
            ClampedPropImpulse::SetVelocity(vel) => {
                assert!((arr_dot(vel, vel).sqrt() - PROP_MAX_SPEED_MPS).abs() < 1e-3);
            }
            ClampedPropImpulse::ApplyLinear(imp) => {
                panic!("overspeed impulse must clamp velocity, got ApplyLinear({imp:?})");
            }
        }
        let torq_mag = arr_dot(extreme_torq, extreme_torq).sqrt();
        assert!(torq_mag <= DEFERRED_PROP_MAX_TORQUE_IMPULSE_NMS + 1e-3);

        // Moderate impulse applies directly as impulse without forcing a velocity override.
        let (mod_lin, mod_torq) = compute_clamped_prop_impulse_action(
            [1.0, 0.0, 0.0],
            [3.0, 2.0, 0.0],
            [0.0, 1.5, 0.0],
            2.0,
            1.0,
        );
        match mod_lin {
            ClampedPropImpulse::ApplyLinear(imp) => {
                assert!((imp[0] - 3.0).abs() < 1e-5 && (imp[1] - 2.0).abs() < 1e-5);
            }
            ClampedPropImpulse::SetVelocity(v) => {
                panic!("moderate impulse should pass through, got SetVelocity({v:?})");
            }
        }
        assert!((mod_torq[1] - 1.5).abs() < 1e-5);

        // Non-finite current velocity recovers cleanly via SetVelocity without NaN propagation.
        let (bad_cur, _) = compute_clamped_prop_impulse_action(
            [f32::NAN, 0.0, 0.0],
            [4.0, 0.0, 0.0],
            [0.0; 3],
            1.0,
            1.0,
        );
        match bad_cur {
            ClampedPropImpulse::SetVelocity(v) => {
                assert!(arr_is_finite(v) && (v[0] - 4.0).abs() < 1e-4);
            }
            ClampedPropImpulse::ApplyLinear(imp) => {
                panic!("non-finite current velocity must reset velocity, got ApplyLinear({imp:?})");
            }
        }
    }

    #[test]
    fn should_emit_prop_impact_suppresses_remote_impulses() {
        assert!(should_emit_prop_impact(8.5, 5.8, 0.0, 0.0));
        assert!(!should_emit_prop_impact(8.5, 5.8, 0.0, 1.2));
        assert!(!should_emit_prop_impact(8.5, 5.8, 0.25, 0.0));
        assert!(!should_emit_prop_impact(f32::NAN, 5.8, 0.0, 0.0));
    }
}
