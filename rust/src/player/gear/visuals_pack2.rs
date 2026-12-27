//! Low-poly 3D wearable attachment builders for Pack 2 wearables (indices `30..50`) and
//! canonical shared world/preview gizmo builders (GDExtension bridge).
//!
//! Every attachment and gizmo mesh is composed exclusively from shared [`MeshCache`] primitives
//! and [`MaterialPalette`] materials (zero inline `StandardMaterial3D` or procedural `*Mesh`
//! allocations). Gizmo builders are reused identically by both `wardrobe.rs` (3D preview studio)
//! and `gear_gizmos_pack2.rs` (live island gameplay).

use crate::player::gear::abilities_pack2::{
    ABILITY_MIME_WALL_HEIGHT_M, ABILITY_MIME_WALL_WIDTH_M, ABILITY_PORTAL_RADIUS_M,
    ABILITY_TECTONIC_HEIGHT_M, ABILITY_TECTONIC_WIDTH_M,
};
use crate::player::gear::visuals::add_part;
use crate::world::materials::MaterialPalette;
use crate::world::mesh_cache::MeshCache;
use godot::classes::Node3D;
use godot::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

// ---------------------------------------------------------------------------
// Canonical Shared Gizmo Dimensions (SI units)
// ---------------------------------------------------------------------------

/// Full-size vending machine outer dimensions `[width, height, depth]` in meters (grounded at `y = 0.0`).
pub const VENDING_MACHINE_SIZE_M: [f32; 3] = [1.20, 1.80, 0.85];
/// Thickness of the Mime Wall translucent glass pane in meters.
const MIME_WALL_GLASS_THICK_M: f32 = 0.06;
/// Thickness of the Mime Wall glowing shimmer frame bars in meters.
const MIME_WALL_FRAME_BAR_M: f32 = 0.075;
/// Tectonic ramp slab pitch angle in radians (tilts `+Z` upward for forward jump-ramp ascent).
const TECTONIC_RAMP_PITCH_RAD: f32 = -0.62;
/// Tectonic ramp slab `[width, thickness, length]` in meters.
const TECTONIC_RAMP_SLAB_SCALE_M: [f32; 3] = [ABILITY_TECTONIC_WIDTH_M - 0.10, 0.90, 5.20];
/// Tectonic ramp slab center position `[x, y, z]` in meters (base grounded at `y = 0.0`).
const TECTONIC_RAMP_SLAB_POS_M: [f32; 3] = [0.0, 1.35, 0.0];
/// Colorful 2x4 toy snap-brick body dimensions `[width, height, depth]` in meters (grounded at `y = 0.0`).
const SNAP_BRICK_BODY_SIZE_M: [f32; 3] = [0.44, 0.15, 0.22];
/// 2x4 toy snap-brick stud X offsets in meters.
const SNAP_BRICK_STUD_XS_M: [f32; 4] = [-0.165, -0.055, 0.055, 0.165];
/// 2x4 toy snap-brick stud Z offsets in meters.
const SNAP_BRICK_STUD_ZS_M: [f32; 2] = [-0.055, 0.055];
/// 2x4 toy snap-brick stud diameter in meters.
const SNAP_BRICK_STUD_DIAM_M: f32 = 0.068;
/// Default outer diameter of [`build_soap_bubble_node`] in meters (radius `0.5 m` unit sphere).
const SOAP_BUBBLE_DIAM_M: f32 = 1.00;

// ---------------------------------------------------------------------------
// Head Slot Builders (2) — attached to `rig.head_socket`
// ---------------------------------------------------------------------------

/// Build the green dino `FerretzillaHood` with dorsal spikes, brow eyes, and cute cartoon fangs.
pub(super) fn build_ferretzilla_hood_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearFerretzillaHood");

    // Plump scaly green Kaiju hood dome sitting atop the crown.
    add_part(
        &mut root,
        &mesh_cache.sphere_16x8,
        &mats.foliage_apple,
        Vector3::new(0.0, 0.068, -0.015),
        Vector3::ZERO,
        Vector3::new(0.42, 0.30, 0.44),
        true,
    );
    // Side dino hood cheek flaps.
    for side in [-1.0_f32, 1.0_f32] {
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.foliage_pine,
            Vector3::new(side * 0.165, -0.025, 0.010),
            Vector3::new(0.0, 0.0, side * 0.14),
            Vector3::new(0.072, 0.155, 0.21),
            false,
        );
    }
    // Protruding scaly upper dino snout hood brow + dark nostrils.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.foliage_meadow,
        Vector3::new(0.0, 0.095, 0.162),
        Vector3::new(0.14, 0.0, 0.0),
        Vector3::new(0.28, 0.098, 0.175),
        true,
    );
    for side in [-1.0_f32, 1.0_f32] {
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.foliage_pine,
            Vector3::new(side * 0.064, 0.112, 0.242),
            Vector3::ZERO,
            Vector3::splat(0.032),
            false,
        );
        // Bright yellow Kaiju hood eyes with dark vertical slit pupils.
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.skate_yellow,
            Vector3::new(side * 0.092, 0.168, 0.128),
            Vector3::ZERO,
            Vector3::new(0.072, 0.068, 0.062),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.eye_black,
            Vector3::new(side * 0.094, 0.168, 0.158),
            Vector3::ZERO,
            Vector3::new(0.016, 0.046, 0.014),
            false,
        );
    }
    // 4 cute white conical fangs lining the front hood jaw.
    const FANGS: [(f32, f32); 4] = [
        (-0.102, 0.074),
        (-0.038, 0.056),
        (0.038, 0.056),
        (0.102, 0.074),
    ];
    for (fx, fh) in FANGS {
        add_part(
            &mut root,
            &mesh_cache.cone_10,
            &mats.eye_white,
            Vector3::new(fx, 0.028, 0.232),
            Vector3::new(PI, 0.0, 0.0),
            Vector3::new(0.034, fh, 0.034),
            false,
        );
    }
    // Iconic jagged Kaiju dorsal spine ridge curving down the back of the hood, with atomic cyan cores!
    const DORSAL_SPIKES: [(f32, f32, f32, f32); 5] = [
        (0.228, 0.055, 0.22, 0.095),
        (0.248, -0.045, -0.18, 0.132),
        (0.212, -0.145, -0.58, 0.125),
        (0.140, -0.220, -1.02, 0.105),
        (0.048, -0.258, -1.35, 0.082),
    ];
    for (i, (sy, sz, pitch, h)) in DORSAL_SPIKES.iter().enumerate() {
        let mat = if i == 1 || i == 2 {
            &mats.crystal_cyan
        } else {
            &mats.foliage_meadow
        };
        add_part(
            &mut root,
            &mesh_cache.cone_10,
            mat,
            Vector3::new(0.0, *sy, *sz),
            Vector3::new(*pitch, 0.0, 0.0),
            Vector3::new(0.058, *h, 0.088),
            true,
        );
    }
    root
}

/// Build the classic jaunty black `MimeBeret` with tilted velvet crown and tiny top pom.
pub(super) fn build_mime_beret_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearMimeBeret");

    // Fitted glossy dark headband ring around the crown.
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.eye_black,
        Vector3::new(0.0, 0.016, 0.0),
        Vector3::ZERO,
        Vector3::new(0.32, 0.14, 0.32),
        false,
    );
    // Soft flattened Parisian beret crown puff shifted slightly off-center for jaunty drape.
    add_part(
        &mut root,
        &mesh_cache.sphere_16x8,
        &mats.musician_pants,
        Vector3::new(0.036, 0.084, -0.012),
        Vector3::ZERO,
        Vector3::new(0.46, 0.155, 0.44),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.eye_black,
        Vector3::new(0.024, 0.058, -0.010),
        Vector3::ZERO,
        Vector3::new(0.38, 0.068, 0.38),
        false,
    );
    // Iconic tiny beret cabillou stem & pom on top.
    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.eye_black,
        Vector3::new(0.042, 0.166, -0.012),
        Vector3::new(0.16, 0.0, -0.18),
        Vector3::new(0.028, 0.068, 0.028),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.eye_black,
        Vector3::new(0.048, 0.198, -0.004),
        Vector3::ZERO,
        Vector3::splat(0.042),
        false,
    );
    // Crisp white & crimson French street-mime pin accent on the front band for silhouette contrast.
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.cup_white,
        Vector3::new(-0.095, 0.062, 0.152),
        Vector3::ZERO,
        Vector3::new(0.046, 0.046, 0.022),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.cup_red,
        Vector3::new(-0.095, 0.062, 0.164),
        Vector3::ZERO,
        Vector3::new(0.024, 0.024, 0.016),
        false,
    );

    root.set_rotation(Vector3::new(-0.10, 0.0, 0.24));
    root
}

// ---------------------------------------------------------------------------
// Face Slot Builders (5) — attached to `rig.face_socket`
// ---------------------------------------------------------------------------

/// Build the sleek purple-cyan `PsiCraneVisor` returning `(root, forehead_gem_pivot)`.
pub(super) fn build_psi_crane_visor_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearPsiCraneVisor");

    // Sleek violet telekinetic visor frame wrapping across the eyes.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.musician_purple,
        Vector3::new(0.0, 0.008, 0.006),
        Vector3::ZERO,
        Vector3::new(0.214, 0.080, 0.050),
        true,
    );
    // Glowing emissive cyan telekinetic optic strip.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.crystal_cyan,
        Vector3::new(0.0, 0.008, 0.026),
        Vector3::ZERO,
        Vector3::new(0.192, 0.044, 0.022),
        false,
    );
    // Side chrome temples & magenta psi-projector nodes.
    for side in [-1.0_f32, 1.0_f32] {
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.shopper_pink,
            Vector3::new(side * 0.096, 0.008, 0.024),
            Vector3::ZERO,
            Vector3::new(0.036, 0.036, 0.028),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.collar_silver,
            Vector3::new(side * 0.105, 0.006, -0.056),
            Vector3::ZERO,
            Vector3::new(0.018, 0.030, 0.135),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.cone_10,
            &mats.musician_purple,
            Vector3::new(side * 0.118, 0.034, -0.025),
            Vector3::new(-0.45, 0.0, -side * 0.55),
            Vector3::new(0.032, 0.072, 0.032),
            false,
        );
    }
    // Forehead gold bezel mount & animated psychic crystal gem pivot.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.gold,
        Vector3::new(0.0, 0.054, 0.016),
        Vector3::ZERO,
        Vector3::new(0.072, 0.038, 0.028),
        false,
    );
    let mut gem = Node3D::new_alloc();
    gem.set_name("PsiForeheadGemPivot");
    gem.set_position(Vector3::new(0.0, 0.068, 0.030));
    add_part(
        &mut gem,
        &mesh_cache.box_unit,
        &mats.shopper_pink,
        Vector3::ZERO,
        Vector3::new(0.0, 0.0, PI * 0.25),
        Vector3::new(0.048, 0.048, 0.028),
        false,
    );
    add_part(
        &mut gem,
        &mesh_cache.sphere_12x6,
        &mats.crystal_cyan,
        Vector3::new(0.0, 0.0, 0.012),
        Vector3::ZERO,
        Vector3::splat(0.034),
        false,
    );
    root.add_child(&gem);
    (root, gem)
}

/// Build the icy cyan `CryoBreathMask` respirator with twin frosted side canisters.
pub(super) fn build_cryo_breath_mask_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearCryoBreathMask");

    // Dark steel respirator muzzle shell seated cleanly over the lower snout.
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.steel_dark,
        Vector3::new(0.0, -0.042, 0.032),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.136, 0.068, 0.118),
        true,
    );
    // Glowing icy cyan frost vent bezel & translucent cryo-plate.
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.crystal_cyan,
        Vector3::new(0.0, -0.042, 0.066),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.116, 0.088, 0.116),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.space_glass,
        Vector3::new(0.0, -0.042, 0.068),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.082, 0.018, 0.082),
        false,
    );
    // Cute tiny frost icicle spikes dangling under the front breath nozzle.
    for side in [-0.032_f32, 0.0, 0.032] {
        let len = if side == 0.0 { 0.052 } else { 0.038 };
        add_part(
            &mut root,
            &mesh_cache.cone_10,
            &mats.crystal_cyan,
            Vector3::new(side, -0.095, 0.066),
            Vector3::new(PI, 0.0, 0.0),
            Vector3::new(0.022, len, 0.022),
            false,
        );
    }
    // Twin angled cryo-frost canisters + dark cheek head straps.
    for side in [-1.0_f32, 1.0_f32] {
        let mut can = Node3D::new_alloc();
        can.set_position(Vector3::new(side * 0.094, -0.046, 0.024));
        can.set_rotation(Vector3::new(0.20, side * 0.48, -side * 0.28));
        add_part(
            &mut can,
            &mesh_cache.cyl_12,
            &mats.crystal_cyan,
            Vector3::ZERO,
            Vector3::new(FRAC_PI_2, 0.0, 0.0),
            Vector3::new(0.058, 0.096, 0.058),
            true,
        );
        add_part(
            &mut can,
            &mesh_cache.cyl_8,
            &mats.collar_silver,
            Vector3::new(0.0, 0.0, 0.048),
            Vector3::new(FRAC_PI_2, 0.0, 0.0),
            Vector3::new(0.066, 0.024, 0.066),
            false,
        );
        add_part(
            &mut can,
            &mesh_cache.torus_12x6,
            &mats.trampoline_blue,
            Vector3::new(0.0, 0.0, -0.012),
            Vector3::new(FRAC_PI_2, 0.0, 0.0),
            Vector3::new(0.072, 0.055, 0.072),
            false,
        );
        root.add_child(&can);

        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.captain_navy,
            Vector3::new(side * 0.104, -0.032, -0.048),
            Vector3::ZERO,
            Vector3::new(0.016, 0.026, 0.145),
            false,
        );
    }
    root
}

/// Build the ornate brass `MassScramblerMonocle` returning `(root, lens_pivot)`.
pub(super) fn build_mass_scrambler_monocle_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearMassScramblerMonocle");

    let ex = 0.058_f32;
    // Ornate double-ringed brushed brass & gold monocle bezel on the left (+X) eye.
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.brass_trim,
        Vector3::new(ex, 0.006, 0.024),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.118, 0.095, 0.118),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.gold,
        Vector3::new(ex, 0.006, 0.030),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.098, 0.068, 0.098),
        false,
    );
    // Decorative brass brow-gallery clasp at the top rim.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.gold,
        Vector3::new(ex, 0.060, 0.022),
        Vector3::ZERO,
        Vector3::new(0.044, 0.016, 0.024),
        false,
    );
    // Animated glowing violet distortion lens with golden cross-reticle swirl.
    let mut lens = Node3D::new_alloc();
    lens.set_name("MonocleLensPivot");
    lens.set_position(Vector3::new(ex, 0.006, 0.028));
    add_part(
        &mut lens,
        &mesh_cache.sphere_12x6,
        &mats.musician_purple,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::new(0.086, 0.086, 0.026),
        false,
    );
    add_part(
        &mut lens,
        &mesh_cache.box_unit,
        &mats.hoard_glow,
        Vector3::new(0.0, 0.0, 0.013),
        Vector3::new(0.0, 0.0, PI * 0.25),
        Vector3::new(0.056, 0.010, 0.008),
        false,
    );
    add_part(
        &mut lens,
        &mesh_cache.box_unit,
        &mats.hoard_glow,
        Vector3::new(0.0, 0.0, 0.013),
        Vector3::new(0.0, 0.0, -PI * 0.25),
        Vector3::new(0.056, 0.010, 0.008),
        false,
    );
    root.add_child(&lens);

    // Delicate hanging gold monocle chain draping cleanly down the cheek.
    const CHAIN_LINKS: [[f32; 3]; 5] = [
        [0.114, 0.004, 0.020],
        [0.122, -0.024, 0.008],
        [0.124, -0.052, -0.008],
        [0.120, -0.078, -0.026],
        [0.112, -0.098, -0.044],
    ];
    for link in CHAIN_LINKS {
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.gold,
            Vector3::new(link[0], link[1], link[2]),
            Vector3::ZERO,
            Vector3::splat(0.016),
            false,
        );
    }
    (root, lens)
}

/// Build the bright blue/cyan `BubbleWandRing` with shimmering translucent soap film disc.
pub(super) fn build_bubble_wand_ring_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearBubbleWandRing");

    // Snout bridge & side cheek straps in cheerful aqua blue.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.trampoline_blue,
        Vector3::new(0.0, -0.026, 0.014),
        Vector3::ZERO,
        Vector3::new(0.165, 0.028, 0.036),
        false,
    );
    for side in [-1.0_f32, 1.0_f32] {
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.trampoline_blue,
            Vector3::new(side * 0.096, -0.022, -0.048),
            Vector3::ZERO,
            Vector3::new(0.016, 0.022, 0.135),
            false,
        );
    }
    // Forward wand handle stem extending cleanly past the nose.
    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.trampoline_blue,
        Vector3::new(0.0, -0.030, 0.068),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.026, 0.095, 0.026),
        false,
    );
    // Bold upright blue bubble-wand loop ring with cyan tactile rim bumps.
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.trampoline_blue,
        Vector3::new(0.0, -0.012, 0.155),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.175, 0.115, 0.175),
        true,
    );
    for i in 0..6 {
        let ang = (i as f32 / 6.0) * TAU;
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.crystal_cyan,
            Vector3::new(ang.cos() * 0.084, -0.012 + ang.sin() * 0.084, 0.155),
            Vector3::ZERO,
            Vector3::splat(0.022),
            false,
        );
    }
    // Shimmering translucent soap-film disc stretched across the wand ring + clinging pink bubble.
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.glass_dome,
        Vector3::new(0.0, -0.012, 0.155),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.145, 0.008, 0.145),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.shopper_pink,
        Vector3::new(0.048, 0.048, 0.168),
        Vector3::ZERO,
        Vector3::splat(0.042),
        false,
    );
    root
}

/// Build the sleek dark cat-eye `RedDotSpecs` with glowing center ruby laser emitter dot.
pub(super) fn build_red_dot_specs_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearRedDotSpecs");

    // Delicate gold nose bridge.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.gold,
        Vector3::new(0.0, 0.010, 0.016),
        Vector3::ZERO,
        Vector3::new(0.048, 0.016, 0.018),
        false,
    );
    // Pointed retro cat-eye frames, glossy dark lenses, gold corner rivets & side temples.
    for side in [-1.0_f32, 1.0_f32] {
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.eye_black,
            Vector3::new(side * 0.062, 0.010, 0.016),
            Vector3::new(0.0, 0.0, side * 0.22),
            Vector3::new(0.104, 0.056, 0.024),
            true,
        );
        // Swept upturned cat-eye outer wing horn.
        add_part(
            &mut root,
            &mesh_cache.cone_10,
            &mats.eye_black,
            Vector3::new(side * 0.118, 0.032, 0.016),
            Vector3::new(0.0, 0.0, -side * 1.15),
            Vector3::new(0.038, 0.066, 0.022),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.screen_dark,
            Vector3::new(side * 0.060, 0.008, 0.024),
            Vector3::new(0.0, 0.0, side * 0.22),
            Vector3::new(0.082, 0.038, 0.012),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.gold,
            Vector3::new(side * 0.108, 0.024, 0.026),
            Vector3::ZERO,
            Vector3::splat(0.016),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.eye_black,
            Vector3::new(side * 0.108, 0.012, -0.054),
            Vector3::ZERO,
            Vector3::new(0.014, 0.018, 0.135),
            false,
        );
    }
    // Center silver laser diode pod + bright ruby laser emitter dot!
    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.collar_silver,
        Vector3::new(0.0, 0.014, 0.030),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.036, 0.036, 0.036),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.jetpack_red,
        Vector3::new(0.0, 0.014, 0.048),
        Vector3::ZERO,
        Vector3::splat(0.032),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.hoard_glow,
        Vector3::new(0.0, 0.014, 0.058),
        Vector3::ZERO,
        Vector3::splat(0.014),
        false,
    );
    root
}

// ---------------------------------------------------------------------------
// Back Slot Builders (3) — attached to `rig.back_socket`
// ---------------------------------------------------------------------------

/// Build the glowing cyan `HoloHamsterPack` returning `(root, energy_core_pivot)`.
pub(super) fn build_holo_hamster_pack_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearHoloHamsterPack");

    // Dark metallic harness baseplate & silver shoulder frame.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.steel_dark,
        Vector3::new(0.0, 0.03, 0.04),
        Vector3::ZERO,
        Vector3::new(0.28, 0.26, 0.10),
        true,
    );
    // Curved chrome forcefield emitter ribs cradling the glowing core.
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.collar_silver,
        Vector3::new(0.0, 0.07, -0.05),
        Vector3::ZERO,
        Vector3::new(0.36, 0.14, 0.36),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.collar_silver,
        Vector3::new(0.0, 0.07, -0.05),
        Vector3::new(0.0, 0.0, FRAC_PI_2),
        Vector3::new(0.36, 0.14, 0.36),
        false,
    );
    for side in [-0.15_f32, 0.15] {
        add_part(
            &mut root,
            &mesh_cache.cyl_8,
            &mats.vent_metal,
            Vector3::new(side, 0.17, -0.03),
            Vector3::new(0.0, 0.0, -side * 3.0),
            Vector3::new(0.048, 0.12, 0.048),
            false,
        );
    }
    // Animated spinning cyan plasma core & gyroscopic forcefield rings.
    let mut core = Node3D::new_alloc();
    core.set_name("HoloHamsterCorePivot");
    core.set_position(Vector3::new(0.0, 0.07, -0.06));
    add_part(
        &mut core,
        &mesh_cache.sphere_12x6,
        &mats.crystal_cyan,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::splat(0.18),
        false,
    );
    add_part(
        &mut core,
        &mesh_cache.sphere_16x8,
        &mats.glass_dome,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::splat(0.29),
        false,
    );
    add_part(
        &mut core,
        &mesh_cache.torus_12x6,
        &mats.hoard_glow,
        Vector3::ZERO,
        Vector3::new(0.55, 0.0, 0.40),
        Vector3::new(0.32, 0.09, 0.32),
        false,
    );
    add_part(
        &mut core,
        &mesh_cache.torus_12x6,
        &mats.crystal_cyan,
        Vector3::ZERO,
        Vector3::new(-0.55, 0.0, -0.40),
        Vector3::new(0.31, 0.09, 0.31),
        false,
    );
    root.add_child(&core);
    (root, core)
}

/// Build the plump pink/red `WhoopeeCushionPack` returning `(root, cushion_pivot)`.
pub(super) fn build_whoopee_cushion_pack_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearWhoopeeCushionPack");

    // Leather harness backing strapped against the back.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.wood_dark,
        Vector3::new(0.0, 0.02, 0.06),
        Vector3::ZERO,
        Vector3::new(0.24, 0.18, 0.05),
        false,
    );
    // Animated squishy pink/red rubber whoopee cushion body & flared fart nozzle.
    let mut cushion = Node3D::new_alloc();
    cushion.set_name("WhoopeeCushionPivot");
    cushion.set_position(Vector3::new(0.0, 0.05, -0.05));
    add_part(
        &mut cushion,
        &mesh_cache.sphere_16x8,
        &mats.shopper_pink,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::new(0.46, 0.44, 0.20),
        true,
    );
    add_part(
        &mut cushion,
        &mesh_cache.torus_12x6,
        &mats.cup_red,
        Vector3::ZERO,
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.47, 0.16, 0.45),
        false,
    );
    // Classic gag-shop yellow & red printed emblem on the back center.
    add_part(
        &mut cushion,
        &mesh_cache.cyl_12,
        &mats.skate_yellow,
        Vector3::new(0.0, 0.02, -0.098),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.20, 0.014, 0.20),
        false,
    );
    add_part(
        &mut cushion,
        &mesh_cache.cyl_8,
        &mats.cup_red,
        Vector3::new(0.0, 0.02, -0.105),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.11, 0.012, 0.11),
        false,
    );
    // Iconic flared rubber fart-nozzle jutting downward from the bottom edge!
    add_part(
        &mut cushion,
        &mesh_cache.cone_10,
        &mats.cup_red,
        Vector3::new(0.0, -0.25, -0.01),
        Vector3::new(0.18, 0.0, 0.0),
        Vector3::new(0.17, 0.18, 0.095),
        true,
    );
    root.add_child(&cushion);
    (root, cushion)
}

/// Build the miniature steel/red retro `VendingMachinePack` backpack with glowing display buttons.
pub(super) fn build_vending_machine_pack_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearVendingMachinePack");

    // Dark mounting strap chassis.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.steel_dark,
        Vector3::new(0.0, 0.05, 0.055),
        Vector3::ZERO,
        Vector3::new(0.24, 0.28, 0.03),
        false,
    );
    // Retro bright-red miniature steel cabinet & silver top cornice.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.cup_red,
        Vector3::new(0.0, 0.07, -0.05),
        Vector3::ZERO,
        Vector3::new(0.28, 0.40, 0.20),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.collar_silver,
        Vector3::new(0.0, 0.275, -0.05),
        Vector3::ZERO,
        Vector3::new(0.30, 0.024, 0.22),
        false,
    );
    // Recessed snack showcase & translucent glass window facing outward (-Z).
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.screen_dark,
        Vector3::new(-0.04, 0.115, -0.146),
        Vector3::ZERO,
        Vector3::new(0.155, 0.23, 0.016),
        false,
    );
    // Tiny colorful snack/soda items inside the window.
    for (row_idx, ry) in [0.185_f32, 0.115, 0.045].iter().enumerate() {
        for (col_idx, rx) in [-0.082_f32, -0.040, 0.002].iter().enumerate() {
            let mat = match (row_idx + col_idx) % 4 {
                0 => &mats.skate_yellow,
                1 => &mats.trampoline_blue,
                2 => &mats.foliage_meadow,
                _ => &mats.shopper_pink,
            };
            add_part(
                &mut root,
                &mesh_cache.cyl_8,
                mat,
                Vector3::new(*rx, *ry, -0.150),
                Vector3::ZERO,
                Vector3::new(0.028, 0.042, 0.024),
                false,
            );
        }
    }
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.glass_cyan,
        Vector3::new(-0.04, 0.115, -0.156),
        Vector3::ZERO,
        Vector3::new(0.162, 0.24, 0.010),
        false,
    );
    // Glowing retro selection buttons & coin slot on the right panel.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.steel_dark,
        Vector3::new(0.086, 0.115, -0.150),
        Vector3::ZERO,
        Vector3::new(0.064, 0.23, 0.016),
        false,
    );
    for (i, by) in [0.185_f32, 0.138, 0.091, 0.044].iter().enumerate() {
        let btn_mat = match i {
            0 => &mats.crystal_cyan,
            1 => &mats.hoard_glow,
            2 => &mats.lamp_glow,
            _ => &mats.apple_red,
        };
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            btn_mat,
            Vector3::new(0.086, *by, -0.160),
            Vector3::ZERO,
            Vector3::new(0.036, 0.024, 0.012),
            false,
        );
    }
    // Bottom dispense flap chute.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.steel_dark,
        Vector3::new(-0.018, -0.068, -0.148),
        Vector3::ZERO,
        Vector3::new(0.19, 0.068, 0.024),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.collar_silver,
        Vector3::new(-0.018, -0.034, -0.156),
        Vector3::ZERO,
        Vector3::new(0.195, 0.016, 0.016),
        false,
    );
    root
}

// ---------------------------------------------------------------------------
// Paws Slot Builders (6 — attached to all 4 `rig.paw_sockets`)
// ---------------------------------------------------------------------------

/// Build one crimson-and-gold winged speedster `MachSneakers` paw attachment.
pub(super) fn build_mach_sneaker_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearMachSneaker");

    // Crimson aerodynamic sneaker body + rounded white toe cap + white sole.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.jetpack_red,
        Vector3::new(0.0, 0.056, 0.032),
        Vector3::ZERO,
        Vector3::new(0.115, 0.084, 0.195),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.cup_white,
        Vector3::new(0.0, 0.048, 0.124),
        Vector3::ZERO,
        Vector3::new(0.112, 0.070, 0.092),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.cup_white,
        Vector3::new(0.0, 0.010, 0.040),
        Vector3::ZERO,
        Vector3::new(0.125, 0.026, 0.232),
        true,
    );
    // Gold side lightning stripes & swept golden speedster wings on both sides!
    for side in [-1.0_f32, 1.0_f32] {
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.gold,
            Vector3::new(side * 0.060, 0.055, 0.038),
            Vector3::new(0.18, 0.0, 0.0),
            Vector3::new(0.014, 0.024, 0.155),
            false,
        );
        // Upper & lower swept Mercury wing blades flaring back-outward from the ankle.
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.gold,
            Vector3::new(side * 0.082, 0.098, -0.056),
            Vector3::new(0.28, side * 0.34, -side * 0.18),
            Vector3::new(0.018, 0.052, 0.145),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.hoard_glow,
            Vector3::new(side * 0.078, 0.072, -0.044),
            Vector3::new(0.16, side * 0.28, -side * 0.12),
            Vector3::new(0.016, 0.034, 0.115),
            false,
        );
    }
    root
}

/// Build one carved granite stone `TectonicGreaves` paw attachment with glowing cyan rune bands.
pub(super) fn build_tectonic_greave_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearTectonicGreave");

    // Heavy carved granite armored boot block & sloped dark-stone toe wedge.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.seawall_granite,
        Vector3::new(0.0, 0.054, 0.024),
        Vector3::ZERO,
        Vector3::new(0.146, 0.104, 0.205),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.cone_10,
        &mats.stone_dark,
        Vector3::new(0.0, 0.042, 0.145),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.132, 0.085, 0.088),
        false,
    );
    // Chunky sculpted stone shin-guard plate rising up the front ankle.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.stone,
        Vector3::new(0.0, 0.116, 0.068),
        Vector3::new(-0.18, 0.0, 0.0),
        Vector3::new(0.132, 0.112, 0.056),
        true,
    );
    // Glowing cyan rune collar ring & vertical carved shin rune glyph.
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.crystal_cyan,
        Vector3::new(0.0, 0.086, 0.020),
        Vector3::ZERO,
        Vector3::new(0.178, 0.085, 0.195),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.crystal_cyan,
        Vector3::new(0.0, 0.118, 0.098),
        Vector3::new(-0.18, 0.0, 0.0),
        Vector3::new(0.032, 0.074, 0.016),
        false,
    );
    root
}

/// Build one hilariously oversized red-and-yellow bulbous `ClownShoes` paw attachment.
pub(super) fn build_clown_shoe_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearClownShoe");

    // Elongated bright red clown shoe body + giant bulbous shiny-red clown toe dome!
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.cup_red,
        Vector3::new(0.0, 0.052, 0.072),
        Vector3::ZERO,
        Vector3::new(0.152, 0.094, 0.245),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.sphere_16x8,
        &mats.cup_red,
        Vector3::new(0.0, 0.068, 0.212),
        Vector3::ZERO,
        Vector3::new(0.212, 0.165, 0.212),
        true,
    );
    // Oversized bright yellow rubber sole running the full goofy length.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.skate_yellow,
        Vector3::new(0.0, 0.008, 0.112),
        Vector3::ZERO,
        Vector3::new(0.175, 0.034, 0.355),
        true,
    );
    // Yellow ruffled collar, fluffy yellow pom-pom tongue & blue circus polka dots.
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.skate_yellow,
        Vector3::new(0.0, 0.096, -0.010),
        Vector3::ZERO,
        Vector3::new(0.156, 0.105, 0.156),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.skate_yellow,
        Vector3::new(0.0, 0.114, 0.088),
        Vector3::ZERO,
        Vector3::splat(0.068),
        false,
    );
    for side in [-0.078_f32, 0.078] {
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.trampoline_blue,
            Vector3::new(side, 0.062, 0.105),
            Vector3::ZERO,
            Vector3::new(0.022, 0.044, 0.044),
            false,
        );
    }
    root
}

/// Build one colorful studded plastic building-brick `SnapBrickSlippers` paw attachment.
pub(super) fn build_snap_brick_slipper_node(
    paw_idx: usize,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearSnapBrickSlipper");

    let brick_mat = match paw_idx % 4 {
        0 => &mats.cup_red,
        1 => &mats.trampoline_blue,
        2 => &mats.skate_yellow,
        _ => &mats.foliage_meadow,
    };
    let cuff_mat = if paw_idx % 2 == 0 {
        &mats.skate_yellow
    } else {
        &mats.cup_white
    };

    // Crisp rectangular 2x4 interlocking brick slipper body.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        brick_mat,
        Vector3::new(0.0, 0.038, 0.045),
        Vector3::ZERO,
        Vector3::new(0.145, 0.076, 0.240),
        true,
    );
    // Cozy ankle cuff collar at the heel opening.
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        cuff_mat,
        Vector3::new(0.0, 0.082, -0.012),
        Vector3::ZERO,
        Vector3::new(0.128, 0.082, 0.128),
        false,
    );
    // 6 unmistakable raised circular plastic building-brick studs along the toe deck (2x3 visible grid).
    for sx in [-0.036_f32, 0.036] {
        for sz in [0.052_f32, 0.100, 0.148] {
            add_part(
                &mut root,
                &mesh_cache.cyl_8,
                brick_mat,
                Vector3::new(sx, 0.086, sz),
                Vector3::ZERO,
                Vector3::new(0.040, 0.024, 0.040),
                false,
            );
        }
    }
    root
}

/// Build one mini glossy circular robot-vacuum `RoombaPaws` attachment returning `(root, sweeper_pivot)`.
pub(super) fn build_roomba_paw_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearRoombaPaw");

    // Glossy jet-black robot-vacuum disc puck under the paw.
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.eye_black,
        Vector3::new(0.0, 0.022, 0.025),
        Vector3::ZERO,
        Vector3::new(0.228, 0.044, 0.228),
        true,
    );
    // Charcoal perimeter bump-guard ring.
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.steel_dark,
        Vector3::new(0.0, 0.020, 0.025),
        Vector3::ZERO,
        Vector3::new(0.244, 0.082, 0.244),
        false,
    );
    // Glowing cyan/teal CLEAN status ring & top dock pad.
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.crystal_cyan,
        Vector3::new(0.0, 0.045, 0.025),
        Vector3::ZERO,
        Vector3::new(0.118, 0.052, 0.118),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.shopper_teal,
        Vector3::new(0.0, 0.046, 0.025),
        Vector3::ZERO,
        Vector3::new(0.076, 0.014, 0.076),
        false,
    );
    // Silver ankle clamp dock connecting to paw.
    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.collar_silver,
        Vector3::new(0.0, 0.068, 0.015),
        Vector3::ZERO,
        Vector3::new(0.092, 0.042, 0.092),
        false,
    );
    // Animated front corner spinning side-sweeper brush!
    let mut sweeper = Node3D::new_alloc();
    sweeper.set_name("RoombaSweeperPivot");
    sweeper.set_position(Vector3::new(0.055, 0.012, 0.112));
    for i in 0..3 {
        let ang = (i as f32 / 3.0) * TAU;
        add_part(
            &mut sweeper,
            &mesh_cache.box_unit,
            &mats.crystal_cyan,
            Vector3::new(ang.sin() * 0.036, 0.0, ang.cos() * 0.036),
            Vector3::new(0.0, ang, 0.0),
            Vector3::new(0.012, 0.008, 0.072),
            false,
        );
    }
    root.add_child(&sweeper);
    (root, sweeper)
}

/// Build one zippy teal/gold high-top `ShoelaceSneakers` paw attachment with oversized looping laces.
pub(super) fn build_shoelace_sneaker_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearShoelaceSneaker");

    // Teal high-top sneaker body & ankle collar.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.shopper_teal,
        Vector3::new(0.0, 0.054, 0.032),
        Vector3::ZERO,
        Vector3::new(0.118, 0.088, 0.198),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.shopper_teal,
        Vector3::new(0.0, 0.112, 0.004),
        Vector3::ZERO,
        Vector3::new(0.118, 0.076, 0.128),
        true,
    );
    // Crisp white sole + white toe cap.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.cup_white,
        Vector3::new(0.0, 0.010, 0.038),
        Vector3::ZERO,
        Vector3::new(0.128, 0.026, 0.228),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.cup_white,
        Vector3::new(0.0, 0.046, 0.126),
        Vector3::ZERO,
        Vector3::new(0.112, 0.068, 0.084),
        false,
    );
    // Gold side stripes & bright gold tongue.
    for side in [-0.061_f32, 0.061] {
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.gold,
            Vector3::new(side, 0.056, 0.034),
            Vector3::new(-0.18, 0.0, 0.0),
            Vector3::new(0.012, 0.022, 0.145),
            false,
        );
    }
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.gold,
        Vector3::new(0.0, 0.114, 0.062),
        Vector3::new(0.24, 0.0, 0.0),
        Vector3::new(0.068, 0.072, 0.022),
        false,
    );
    // Criss-cross gold lace rungs along the front instep.
    for (ly, lz) in [(0.098_f32, 0.072), (0.082, 0.092), (0.068, 0.110)] {
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.hoard_glow,
            Vector3::new(0.0, ly, lz),
            Vector3::ZERO,
            Vector3::new(0.084, 0.012, 0.016),
            false,
        );
    }
    // Hilariously oversized looping golden bow ears & dangling aglet tails!
    for side in [-1.0_f32, 1.0_f32] {
        add_part(
            &mut root,
            &mesh_cache.torus_12x6,
            &mats.hoard_glow,
            Vector3::new(side * 0.056, 0.106, 0.096),
            Vector3::new(0.35, side * 0.45, side * 0.55),
            Vector3::new(0.096, 0.056, 0.072),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.cyl_8,
            &mats.gold,
            Vector3::new(side * 0.044, 0.072, 0.120),
            Vector3::new(0.45, 0.0, -side * 0.35),
            Vector3::new(0.014, 0.068, 0.014),
            false,
        );
    }
    root
}

// ---------------------------------------------------------------------------
// Hand Slot Builders (4) — attached to `rig.hand_socket` (pointing along `+Z`)
// ---------------------------------------------------------------------------

/// Build the sci-fi `WormholeWand` returning `(root, dual_rings_tip_pivot)`.
pub(super) fn build_wormhole_wand_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearWormholeWand");

    // Dark grip handle & sleek white sci-fi portal wand chassis along `+Z`.
    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.steel_dark,
        Vector3::new(0.0, -0.02, 0.08),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.058, 0.18, 0.058),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.cup_white,
        Vector3::new(0.0, -0.02, 0.32),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.082, 0.42, 0.082),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.steel_dark,
        Vector3::new(0.0, -0.02, 0.48),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.115, 0.085, 0.115),
        false,
    );
    // 3 chrome Aperture-style emitter claw prongs framing the portal core tip.
    for i in 0..3 {
        let ang = (i as f32 / 3.0) * TAU + 0.5;
        let px = ang.cos() * 0.058;
        let py = -0.02 + ang.sin() * 0.058;
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.collar_silver,
            Vector3::new(px, py, 0.56),
            Vector3::new(-ang.sin() * 0.24, ang.cos() * 0.24, 0.0),
            Vector3::new(0.018, 0.018, 0.14),
            false,
        );
    }
    // Animated dual glowing Orange & Teal interlocking portal rings at the wand tip!
    let mut tip = Node3D::new_alloc();
    tip.set_name("WormholeTipRingsPivot");
    tip.set_position(Vector3::new(0.0, -0.02, 0.65));
    add_part(
        &mut tip,
        &mesh_cache.torus_12x6,
        &mats.chicken_beak,
        Vector3::ZERO,
        Vector3::new(FRAC_PI_2 + 0.45, 0.35, 0.0),
        Vector3::new(0.22, 0.11, 0.22),
        false,
    );
    add_part(
        &mut tip,
        &mesh_cache.torus_12x6,
        &mats.crystal_cyan,
        Vector3::ZERO,
        Vector3::new(FRAC_PI_2 - 0.45, -0.35, 0.0),
        Vector3::new(0.21, 0.11, 0.21),
        false,
    );
    add_part(
        &mut tip,
        &mesh_cache.sphere_12x6,
        &mats.lamp_glow,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::splat(0.072),
        false,
    );
    root.add_child(&tip);
    (root, tip)
}

/// Build the chunky metallic runic `MjolnirHammer` hand attachment pointing cleanly along `+Z`.
pub(super) fn build_mjolnir_hammer_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearMjolnirHammer");

    // Leather-wrapped grip shaft extending forward (+Z) with brass pommel & wrist loop.
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.wood_dark,
        Vector3::new(0.0, -0.02, 0.24),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.056, 0.48, 0.056),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.brass_trim,
        Vector3::new(0.0, -0.02, 0.04),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.076, 0.055, 0.076),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.wood_plank,
        Vector3::new(0.0, -0.02, -0.03),
        Vector3::ZERO,
        Vector3::new(0.095, 0.045, 0.095),
        false,
    );
    // Chunky beveled steel hammer head mounted perpendicular across the tip (`z = 0.54`).
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.steel,
        Vector3::new(0.0, -0.02, 0.54),
        Vector3::ZERO,
        Vector3::new(0.21, 0.34, 0.22),
        true,
    );
    // Chrome strike faces at top & bottom of head.
    for sy in [-0.195_f32, 0.155] {
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.mirror_chrome,
            Vector3::new(0.0, sy, 0.54),
            Vector3::ZERO,
            Vector3::new(0.165, 0.032, 0.175),
            false,
        );
    }
    // Glowing cyan runic energy bands & forward silver pommel finial.
    for ry in [-0.105_f32, 0.065] {
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.crystal_cyan,
            Vector3::new(0.0, ry, 0.54),
            Vector3::ZERO,
            Vector3::new(0.224, 0.026, 0.234),
            false,
        );
    }
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.collar_silver,
        Vector3::new(0.0, -0.02, 0.665),
        Vector3::ZERO,
        Vector3::splat(0.068),
        false,
    );
    root
}

/// Build the fluffy pastel cotton-candy `KatamariCone` returning `(root, swirl_cloud_pivot)`.
pub(super) fn build_katamari_cone_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearKatamariCone");

    // Tapered carnival paper cone pointing cleanly forward (+Z) from the paw.
    add_part(
        &mut root,
        &mesh_cache.cone_10,
        &mats.cup_white,
        Vector3::new(0.0, -0.01, 0.24),
        Vector3::new(-FRAC_PI_2 + 0.10, 0.0, 0.0),
        Vector3::new(0.108, 0.36, 0.108),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.shopper_pink,
        Vector3::new(0.0, 0.01, 0.36),
        Vector3::new(FRAC_PI_2 - 0.10, 0.0, 0.0),
        Vector3::new(0.115, 0.065, 0.115),
        false,
    );
    // Animated fluffy swirling pastel pink/blue cotton-candy cloud crowning the cone!
    let mut swirl = Node3D::new_alloc();
    swirl.set_name("KatamariCottonSwirlPivot");
    swirl.set_position(Vector3::new(0.0, 0.03, 0.50));
    const PUFFS: [([f32; 3], f32, usize); 6] = [
        ([0.0, 0.0, 0.0], 0.24, 0),
        ([0.095, 0.035, 0.02], 0.175, 1),
        ([-0.095, 0.030, -0.015], 0.175, 0),
        ([0.02, 0.095, -0.02], 0.165, 1),
        ([0.0, -0.075, 0.035], 0.155, 2),
        ([0.0, 0.015, 0.095], 0.160, 0),
    ];
    for (pos, s, m_idx) in PUFFS {
        let mat = match m_idx {
            0 => &mats.shopper_pink,
            1 => &mats.pastel_blue,
            _ => &mats.pink_nose,
        };
        add_part(
            &mut swirl,
            &mesh_cache.sphere_12x6,
            mat,
            Vector3::new(pos[0], pos[1], pos[2]),
            Vector3::ZERO,
            Vector3::splat(s),
            true,
        );
    }
    add_part(
        &mut swirl,
        &mesh_cache.torus_12x6,
        &mats.pastel_blue,
        Vector3::ZERO,
        Vector3::new(0.65, 0.0, 0.45),
        Vector3::new(0.28, 0.09, 0.28),
        false,
    );
    add_part(
        &mut swirl,
        &mesh_cache.torus_12x6,
        &mats.shopper_pink,
        Vector3::ZERO,
        Vector3::new(-0.55, 0.0, -0.40),
        Vector3::new(0.27, 0.09, 0.27),
        false,
    );
    root.add_child(&swirl);
    (root, swirl)
}

/// Build the classic angled beige/charcoal supermarket `CheckoutScanner` gun with ruby laser window.
pub(super) fn build_checkout_scanner_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearCheckoutScanner");

    // Charcoal ergonomic pistol grip + red finger trigger button.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.steel_dark,
        Vector3::new(0.0, -0.092, 0.105),
        Vector3::new(0.32, 0.0, 0.0),
        Vector3::new(0.072, 0.185, 0.088),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.cup_red,
        Vector3::new(0.0, -0.044, 0.165),
        Vector3::new(0.22, 0.0, 0.0),
        Vector3::new(0.036, 0.048, 0.044),
        false,
    );
    // Classic retro beige supermarket barcode-scanner upper body.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.cream_wall,
        Vector3::new(0.0, 0.026, 0.245),
        Vector3::new(0.10, 0.0, 0.0),
        Vector3::new(0.114, 0.104, 0.255),
        true,
    );
    // Widened charcoal laser hood snout facing forward (+Z).
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.steel_dark,
        Vector3::new(0.0, 0.016, 0.382),
        Vector3::new(0.22, 0.0, 0.0),
        Vector3::new(0.156, 0.124, 0.108),
        true,
    );
    // Glowing ruby-red barcode laser window & crisp horizontal scan beam gleam.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.jetpack_red,
        Vector3::new(0.0, 0.008, 0.436),
        Vector3::new(0.22, 0.0, 0.0),
        Vector3::new(0.124, 0.068, 0.020),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.hoard_glow,
        Vector3::new(0.0, 0.008, 0.448),
        Vector3::new(0.22, 0.0, 0.0),
        Vector3::new(0.114, 0.014, 0.010),
        false,
    );
    // Top green checkout-ready status LED & stubby power cord tail.
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.foliage_meadow,
        Vector3::new(0.0, 0.088, 0.285),
        Vector3::ZERO,
        Vector3::splat(0.028),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.eye_black,
        Vector3::new(0.0, -0.195, 0.068),
        Vector3::new(0.45, 0.0, 0.0),
        Vector3::new(0.022, 0.075, 0.022),
        false,
    );
    root
}

// ---------------------------------------------------------------------------
// Canonical Shared World & Preview Gizmo Builders (7)
// ---------------------------------------------------------------------------

/// Build one canonical `MimeBeret` translucent solid glass wall (`4.2 × 2.8 m`, centered at origin,
/// facing `+Z`) with shimmering cyan-silver edge bars and subtle diagonal glass sheen streaks.
///
/// Reused identically by both `wardrobe.rs` (3D preview) and `gear_gizmos_pack2.rs` (live world).
pub fn build_mime_wall_frame_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("MimeWallFrame");

    let w = ABILITY_MIME_WALL_WIDTH_M;
    let h = ABILITY_MIME_WALL_HEIGHT_M;
    let hw = w * 0.5;
    let hh = h * 0.5;
    let bar = MIME_WALL_FRAME_BAR_M;

    // Translucent double-sided glass barrier pane.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.glass_dome,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::new(w, h, MIME_WALL_GLASS_THICK_M),
        false,
    );
    // Shimmering glowing cyan perimeter frame bars.
    for sy in [-hh, hh] {
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.crystal_cyan,
            Vector3::new(0.0, sy, 0.0),
            Vector3::ZERO,
            Vector3::new(w + bar, bar, bar * 1.2),
            false,
        );
    }
    for sx in [-hw, hw] {
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.crystal_cyan,
            Vector3::new(sx, 0.0, 0.0),
            Vector3::ZERO,
            Vector3::new(bar, h + bar, bar * 1.2),
            false,
        );
    }
    // 4 subtle chrome corner brackets.
    for sx in [-hw, hw] {
        for sy in [-hh, hh] {
            add_part(
                &mut root,
                &mesh_cache.box_unit,
                &mats.collar_silver,
                Vector3::new(sx, sy, 0.0),
                Vector3::ZERO,
                Vector3::new(0.18, 0.18, 0.12),
                false,
            );
        }
    }
    // Diagonal translucent glass glint streaks so the invisible wall reads crisply in motion.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.space_glass,
        Vector3::new(-0.72, 0.12, 0.0),
        Vector3::new(0.0, 0.0, 0.72),
        Vector3::new(0.18, 1.85, MIME_WALL_GLASS_THICK_M + 0.02),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.space_glass,
        Vector3::new(0.58, -0.18, 0.0),
        Vector3::new(0.0, 0.0, 0.72),
        Vector3::new(0.11, 1.25, MIME_WALL_GLASS_THICK_M + 0.02),
        false,
    );
    root
}

/// Build one canonical full-size `1.2 × 1.8 × 0.85 m` retro red/steel vending machine
/// (grounded cleanly at `y = 0.0..1.80 m`, front display facing `+Z`) with glass showcase,
/// colorful snack rows, glowing keypad buttons, and bottom dispense chute.
///
/// Reused identically by both `wardrobe.rs` (3D preview) and `gear_gizmos_pack2.rs` (live world).
pub fn build_vending_machine_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("VendingMachineGizmo");

    let [w, h, d] = VENDING_MACHINE_SIZE_M;
    let half_h = h * 0.5;
    // Main retro red steel cabinet + dark steel bottom plinth (base at y = 0.0) + chrome top cap.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.cup_red,
        Vector3::new(0.0, half_h + 0.02, -0.02),
        Vector3::ZERO,
        Vector3::new(w - 0.02, h - 0.08, d - 0.05),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.steel_dark,
        Vector3::new(0.0, 0.04, 0.0),
        Vector3::ZERO,
        Vector3::new(w - 0.06, 0.08, d - 0.07),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.collar_silver,
        Vector3::new(0.0, h - 0.03, 0.0),
        Vector3::ZERO,
        Vector3::new(w + 0.02, 0.06, d + 0.01),
        false,
    );
    // Warm glowing top retro marquee sign strip.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.warm_lamp_glow,
        Vector3::new(0.0, half_h + 0.74, d * 0.5 - 0.02),
        Vector3::ZERO,
        Vector3::new(w - 0.14, 0.16, 0.04),
        false,
    );
    // Dark recessed snack showcase cavity & chrome shelf dividers.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.screen_dark,
        Vector3::new(-0.14, half_h + 0.12, d * 0.5 - 0.055),
        Vector3::ZERO,
        Vector3::new(0.76, 0.98, 0.06),
        false,
    );
    const ROW_YS: [f32; 4] = [1.36, 1.12, 0.88, 0.64];
    const COL_XS: [f32; 4] = [-0.40, -0.23, -0.06, 0.11];
    for (r_idx, &ry) in ROW_YS.iter().enumerate() {
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.collar_silver,
            Vector3::new(-0.14, ry - 0.085, d * 0.5 - 0.035),
            Vector3::ZERO,
            Vector3::new(0.74, 0.022, 0.06),
            false,
        );
        for (c_idx, &cx) in COL_XS.iter().enumerate() {
            let snack_mat = match (r_idx * 3 + c_idx) % 6 {
                0 => &mats.skate_yellow,
                1 => &mats.trampoline_blue,
                2 => &mats.foliage_meadow,
                3 => &mats.shopper_pink,
                4 => &mats.chicken_beak,
                _ => &mats.musician_purple,
            };
            let is_can = r_idx >= 2;
            let mesh = if is_can {
                &mesh_cache.cyl_8
            } else {
                &mesh_cache.box_unit
            };
            add_part(
                &mut root,
                mesh,
                snack_mat,
                Vector3::new(cx, ry, d * 0.5 - 0.032),
                Vector3::ZERO,
                Vector3::new(0.11, 0.145, 0.085),
                false,
            );
        }
    }
    // Translucent cyan display glass front pane.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.glass_cyan,
        Vector3::new(-0.14, half_h + 0.12, d * 0.5 - 0.008),
        Vector3::ZERO,
        Vector3::new(0.78, 1.00, 0.024),
        false,
    );
    // Right-hand keypad column with gold coin slot & glowing selection buttons.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.steel_dark,
        Vector3::new(0.41, half_h + 0.12, d * 0.5 - 0.022),
        Vector3::ZERO,
        Vector3::new(0.24, 0.98, 0.05),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.gold,
        Vector3::new(0.41, half_h + 0.46, d * 0.5 + 0.006),
        Vector3::ZERO,
        Vector3::new(0.11, 0.085, 0.020),
        false,
    );
    for (i, by) in [1.18_f32, 1.04, 0.90, 0.76, 0.62].iter().enumerate() {
        let btn_mat = match i % 4 {
            0 => &mats.crystal_cyan,
            1 => &mats.hoard_glow,
            2 => &mats.lamp_glow,
            _ => &mats.apple_red,
        };
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            btn_mat,
            Vector3::new(0.41, *by, d * 0.5 + 0.006),
            Vector3::ZERO,
            Vector3::new(0.14, 0.075, 0.020),
            false,
        );
    }
    // Bottom push-flap dispense chute with silver lip.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.steel_dark,
        Vector3::new(-0.08, 0.30, d * 0.5 - 0.020),
        Vector3::ZERO,
        Vector3::new(0.84, 0.28, 0.06),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.collar_silver,
        Vector3::new(-0.08, 0.44, d * 0.5 + 0.008),
        Vector3::ZERO,
        Vector3::new(0.86, 0.045, 0.045),
        false,
    );
    root
}

/// Build one canonical chunky angled faceted granite `TectonicGreaves` ramp-pillar
/// (grounded at `y = 0.0`, width `2.6 m`, peak `~3.6 m`, ascending forward along `+Z`)
/// accented with glowing cyan earth-rune trim.
///
/// Reused identically by both `wardrobe.rs` (3D preview) and `gear_gizmos_pack2.rs` (live world).
pub fn build_tectonic_pillar_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("TectonicPillarGizmo");

    // Primary angled carved granite stunt-ramp slab climbing cleanly along +Z.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.seawall_granite,
        Vector3::new(
            TECTONIC_RAMP_SLAB_POS_M[0],
            TECTONIC_RAMP_SLAB_POS_M[1],
            TECTONIC_RAMP_SLAB_POS_M[2],
        ),
        Vector3::new(TECTONIC_RAMP_PITCH_RAD, 0.0, 0.0),
        Vector3::new(
            TECTONIC_RAMP_SLAB_SCALE_M[0],
            TECTONIC_RAMP_SLAB_SCALE_M[1],
            TECTONIC_RAMP_SLAB_SCALE_M[2],
        ),
        true,
    );
    // Heavy supporting cliff-rock column beneath the elevated +Z launch lip.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.cliff_rock,
        Vector3::new(0.0, 1.45, 1.05),
        Vector3::ZERO,
        Vector3::new(ABILITY_TECTONIC_WIDTH_M - 0.25, 2.90, 1.55),
        true,
    );
    // Faceted dark-stone side buttresses & glowing cyan rune rails flanking the ramp deck.
    for side in [-1.0_f32, 1.0_f32] {
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.stone_dark,
            Vector3::new(side * 1.16, 1.10, 0.45),
            Vector3::new(TECTONIC_RAMP_PITCH_RAD * 0.72, 0.0, side * 0.08),
            Vector3::new(0.42, 1.65, 3.30),
            true,
        );
        // Glowing cyan rune energy stripe inlaid along each angled ramp rail.
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.crystal_cyan,
            Vector3::new(side * 1.24, TECTONIC_RAMP_SLAB_POS_M[1] + 0.14, 0.02),
            Vector3::new(TECTONIC_RAMP_PITCH_RAD, 0.0, 0.0),
            Vector3::new(0.08, 0.14, TECTONIC_RAMP_SLAB_SCALE_M[2] - 0.30),
            false,
        );
    }
    // Glowing horizontal rune chevron crest across the top launch lip & erupting rubble chunks at base.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.crystal_cyan,
        Vector3::new(0.0, ABILITY_TECTONIC_HEIGHT_M - 0.42, 1.82),
        Vector3::new(TECTONIC_RAMP_PITCH_RAD, 0.0, 0.0),
        Vector3::new(ABILITY_TECTONIC_WIDTH_M - 0.18, 0.12, 0.26),
        false,
    );
    const BASE_CHUNKS: [([f32; 3], [f32; 3], [f32; 3]); 4] = [
        ([-1.18, 0.32, -1.65], [0.22, 0.45, -0.18], [0.68, 0.64, 0.72]),
        ([1.15, 0.30, -1.55], [-0.18, -0.52, 0.22], [0.64, 0.58, 0.68]),
        ([-1.05, 0.42, 1.72], [0.15, 0.30, 0.25], [0.76, 0.82, 0.72]),
        ([1.08, 0.40, 1.68], [-0.20, -0.35, -0.22], [0.72, 0.78, 0.70]),
    ];
    for (pos, rot, sc) in BASE_CHUNKS {
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.stone,
            Vector3::new(pos[0], pos[1], pos[2]),
            Vector3::new(rot[0], rot[1], rot[2]),
            Vector3::new(sc[0], sc[1], sc[2]),
            false,
        );
    }
    root
}

/// Build one canonical glowing Orange (`is_teal = false`) or Teal (`is_teal = true`) wormhole
/// portal hoop (centered at origin, upright in `XY` plane facing `+Z`, outer diameter `3.30 m`
/// matching `2 * ABILITY_PORTAL_RADIUS_M`) with swirling translucent inner portal disc.
///
/// Reused identically by both `wardrobe.rs` (3D preview) and `gear_gizmos_pack2.rs` (live world).
pub fn build_portal_hoop_node(
    is_teal: bool,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name(if is_teal {
        "WormholePortalTeal"
    } else {
        "WormholePortalOrange"
    });

    let outer_d = ABILITY_PORTAL_RADIUS_M * 2.0;
    let outer_mat = if is_teal {
        &mats.crystal_cyan
    } else {
        &mats.chicken_beak
    };
    let inner_rim_mat = if is_teal {
        &mats.trampoline_blue
    } else {
        &mats.hoard_glow
    };
    let swirl_mat = if is_teal {
        &mats.crystal_cyan
    } else {
        &mats.warm_lamp_glow
    };
    let core_mat = if is_teal {
        &mats.lamp_glow
    } else {
        &mats.hoard_glow
    };

    // Bold upright glowing outer portal torus ring.
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        outer_mat,
        Vector3::ZERO,
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(outer_d, 0.72, outer_d),
        false,
    );
    // Bright inner plasma rim.
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        inner_rim_mat,
        Vector3::ZERO,
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(outer_d * 0.86, 0.42, outer_d * 0.86),
        false,
    );
    // Swirling translucent inner portal disc membrane.
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.glass_dome,
        Vector3::ZERO,
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(outer_d * 0.78, 0.03, outer_d * 0.78),
        false,
    );
    // Inner glowing vortex ring & shimmering center singularity highlight.
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        swirl_mat,
        Vector3::ZERO,
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(outer_d * 0.50, 0.14, outer_d * 0.50),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        core_mat,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::new(0.42, 0.42, 0.08),
        false,
    );
    // 4 directional rim emitter pips so spinning the portal reads dynamically.
    let pip_r = ABILITY_PORTAL_RADIUS_M * 0.84;
    for i in 0..4 {
        let ang = (i as f32) * FRAC_PI_2;
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            core_mat,
            Vector3::new(ang.cos() * pip_r, ang.sin() * pip_r, 0.0),
            Vector3::ZERO,
            Vector3::splat(0.18),
            false,
        );
    }
    root
}

/// Build one canonical bold world/preview throwable `MjolnirHammer` plush-hammer
/// (grounded cleanly with heavy head bottom at `y = 0.0`, handle rising upright to `y ≈ 1.18 m`).
///
/// Reused identically by both `wardrobe.rs` (3D preview) and `gear_gizmos_pack2.rs` (live world).
pub fn build_mjolnir_world_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("MjolnirWorldGizmo");

    // Chunky metallic runic hammer head grounded cleanly at y = 0.0..0.44 m.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.steel,
        Vector3::new(0.0, 0.22, 0.0),
        Vector3::ZERO,
        Vector3::new(0.62, 0.40, 0.40),
        true,
    );
    // Beveled chrome striking end-plates on -X / +X and chamfer caps on top / bottom.
    for sx in [-0.32_f32, 0.32] {
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.mirror_chrome,
            Vector3::new(sx, 0.22, 0.0),
            Vector3::ZERO,
            Vector3::new(0.06, 0.32, 0.32),
            false,
        );
    }
    for sy in [0.015_f32, 0.425] {
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.collar_silver,
            Vector3::new(0.0, sy, 0.0),
            Vector3::ZERO,
            Vector3::new(0.54, 0.03, 0.34),
            false,
        );
    }
    // Glowing cyan Norse runic trim bands & side lightning emblems.
    for sx in [-0.18_f32, 0.18] {
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.crystal_cyan,
            Vector3::new(sx, 0.22, 0.0),
            Vector3::ZERO,
            Vector3::new(0.042, 0.42, 0.42),
            false,
        );
    }
    for sz in [-0.205_f32, 0.205] {
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.crystal_cyan,
            Vector3::new(0.0, 0.22, sz),
            Vector3::new(0.0, 0.0, PI * 0.25),
            Vector3::new(0.14, 0.14, 0.02),
            false,
        );
    }
    // Leather-wrapped handle rising heroically upright (+Y) with brass collars & wrist loop.
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.wood_dark,
        Vector3::new(0.0, 0.72, 0.0),
        Vector3::ZERO,
        Vector3::new(0.10, 0.60, 0.10),
        true,
    );
    for cy in [0.47_f32, 0.96] {
        add_part(
            &mut root,
            &mesh_cache.torus_12x6,
            &mats.brass_trim,
            Vector3::new(0.0, cy, 0.0),
            Vector3::ZERO,
            Vector3::new(0.13, 0.06, 0.13),
            false,
        );
    }
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.collar_silver,
        Vector3::new(0.0, 1.04, 0.0),
        Vector3::ZERO,
        Vector3::splat(0.135),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.wood_plank,
        Vector3::new(0.0, 1.13, 0.0),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.16, 0.075, 0.16),
        false,
    );
    root
}

/// Build one canonical colorful 2×4 studded plastic toy brick (grounded at `y = 0.0`,
/// `0.44 × 0.15 × 0.22 m` body + 8 raised studs) cycling bright Red / Yellow / Blue / Green.
///
/// Reused identically by both `wardrobe.rs` (3D preview) and `gear_gizmos_pack2.rs` (live world).
pub fn build_snap_brick_node(
    color_idx: usize,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("SnapBrickGizmo");

    let brick_mat = match color_idx % 4 {
        0 => &mats.cup_red,
        1 => &mats.skate_yellow,
        2 => &mats.trampoline_blue,
        _ => &mats.foliage_meadow,
    };
    let [bw, bh, bd] = SNAP_BRICK_BODY_SIZE_M;

    // Crisp glossy 2x4 plastic brick body grounded at y = 0.0.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        brick_mat,
        Vector3::new(0.0, bh * 0.5, 0.0),
        Vector3::ZERO,
        Vector3::new(bw, bh, bd),
        true,
    );
    // 8 raised circular studs in an exact 4x2 grid atop the brick.
    let stud_h = 0.042_f32;
    let stud_y = bh + stud_h * 0.5 - 0.004;
    for &sx in &SNAP_BRICK_STUD_XS_M {
        for &sz in &SNAP_BRICK_STUD_ZS_M {
            add_part(
                &mut root,
                &mesh_cache.cyl_8,
                brick_mat,
                Vector3::new(sx, stud_y, sz),
                Vector3::ZERO,
                Vector3::new(SNAP_BRICK_STUD_DIAM_M, stud_h, SNAP_BRICK_STUD_DIAM_M),
                false,
            );
        }
    }
    root
}

/// Build one canonical shimmering translucent soap-bubble sphere (centered at origin,
/// unit outer diameter `1.0 m` / radius `0.5 m` so callers scale cleanly to any radius).
///
/// Reused identically by both `wardrobe.rs` (3D preview) and `gear_gizmos_pack2.rs` (live world).
pub fn build_soap_bubble_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("SoapBubbleGizmo");

    // Outer double-sided translucent iridescent soap membrane.
    add_part(
        &mut root,
        &mesh_cache.sphere_16x8,
        &mats.glass_dome,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::splat(SOAP_BUBBLE_DIAM_M),
        false,
    );
    // Soft inner pearlescent frost-cyan sheen shell.
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.space_glass,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::splat(SOAP_BUBBLE_DIAM_M * 0.92),
        false,
    );
    // Bright cartoon specular glint & delicate pastel-pink iridescent soap highlight.
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.lamp_glow,
        Vector3::new(0.21, 0.26, 0.24),
        Vector3::new(-0.35, 0.45, 0.0),
        Vector3::new(0.15, 0.095, 0.055),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.pink_nose,
        Vector3::new(-0.20, -0.18, 0.28),
        Vector3::new(0.30, -0.40, 0.0),
        Vector3::new(0.095, 0.062, 0.042),
        false,
    );
    root
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::mesh_batch::transform_point_yxz;

    #[test]
    fn pack2_gizmo_dimensions_match_gameplay_specs_and_invariants() {
        // Vending machine exact canonical 1.2 x 1.8 x 0.85 m outer hull.
        assert!((VENDING_MACHINE_SIZE_M[0] - 1.20).abs() < 1e-5);
        assert!((VENDING_MACHINE_SIZE_M[1] - 1.80).abs() < 1e-5);
        assert!((VENDING_MACHINE_SIZE_M[2] - 0.85).abs() < 1e-5);

        // Mime wall matches gameplay collision width & height.
        assert!(ABILITY_MIME_WALL_WIDTH_M > 3.0 && ABILITY_MIME_WALL_HEIGHT_M > 2.0);
        assert!(MIME_WALL_GLASS_THICK_M > 0.0 && MIME_WALL_FRAME_BAR_M > 0.0);

        // Portal hoop diameter matches `2 * ABILITY_PORTAL_RADIUS_M`.
        assert!((ABILITY_PORTAL_RADIUS_M * 2.0 - 3.30).abs() < 1e-4);

        // Tectonic ramp ascends along +Z from a runnable low entry lip to an elevated launch lip.
        let half_t = TECTONIC_RAMP_SLAB_SCALE_M[1] * 0.5;
        let half_l = TECTONIC_RAMP_SLAB_SCALE_M[2] * 0.5;
        let entry_top = transform_point_yxz(
            TECTONIC_RAMP_SLAB_POS_M,
            [TECTONIC_RAMP_PITCH_RAD, 0.0, 0.0],
            [0.0, half_t, -half_l],
        );
        let launch_top = transform_point_yxz(
            TECTONIC_RAMP_SLAB_POS_M,
            [TECTONIC_RAMP_PITCH_RAD, 0.0, 0.0],
            [0.0, half_t, half_l],
        );
        assert!(
            entry_top[1] > 0.0 && entry_top[1] < 0.40,
            "tectonic ramp entry top y={} should be runnable near ground",
            entry_top[1]
        );
        assert!(
            launch_top[1] > 2.8 && launch_top[1] <= ABILITY_TECTONIC_HEIGHT_M,
            "tectonic ramp launch peak y={} should rise cleanly toward {}",
            launch_top[1],
            ABILITY_TECTONIC_HEIGHT_M
        );
        assert!(
            launch_top[2] > entry_top[2] + 3.0,
            "tectonic ramp must ascend forward along +Z"
        );

        // All 8 Snap-Brick studs sit strictly inside the 2x4 brick top footprint.
        let half_bw = SNAP_BRICK_BODY_SIZE_M[0] * 0.5;
        let half_bd = SNAP_BRICK_BODY_SIZE_M[2] * 0.5;
        let stud_r = SNAP_BRICK_STUD_DIAM_M * 0.5;
        for &sx in &SNAP_BRICK_STUD_XS_M {
            assert!(sx.abs() + stud_r < half_bw);
        }
        for &sz in &SNAP_BRICK_STUD_ZS_M {
            assert!(sz.abs() + stud_r < half_bd);
        }
        assert!((SOAP_BUBBLE_DIAM_M - 1.0).abs() < 1e-5);
    }
}
