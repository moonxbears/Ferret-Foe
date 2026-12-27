//! Low-poly 3D wearable attachment builders for Pack 3B wearables (indices `75..100`:
//! last 5 Back + 10 Paws + 10 Hand wearables) and 10 canonical shared world/preview gizmo
//! builders (GDExtension bridge).
//!
//! Every attachment and gizmo mesh is composed exclusively from shared [`MeshCache`] primitives
//! and [`MaterialPalette`] materials (zero inline `StandardMaterial3D` or procedural `*Mesh`
//! allocations, zero runtime `.unwrap()`/`.expect()`). Gizmo builders are reused identically by
//! both `wardrobe.rs` (3D preview studio) and `gear_gizmos_pack3*.rs` (live island gameplay).

use crate::player::gear::visuals::add_part;
use crate::world::materials::MaterialPalette;
use crate::world::mesh_cache::MeshCache;
use godot::classes::Node3D;
use godot::prelude::*;
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};

// ---------------------------------------------------------------------------
// Canonical Shared Pack 3 Gizmo Dimensions (SI units)
// ---------------------------------------------------------------------------

/// Outer hull diameter of [`build_ufo_saucer_node`] in meters (centered at origin).
pub const UFO_SAUCER_DIAMETER_M: f32 = 2.20;
/// Outer base diameter of [`build_jump_pad_node`] in meters (grounded at `y = 0.0`).
pub const JUMP_PAD_DIAMETER_M: f32 = 2.10;
/// Base plinth thickness of [`build_jump_pad_node`] in meters (bottom strictly at `y = 0.0`).
const JUMP_PAD_BASE_HEIGHT_M: f32 = 0.14;
/// Base plinth center Y of [`build_jump_pad_node`] in meters.
const JUMP_PAD_BASE_CENTER_Y_M: f32 = 0.07;
/// Forward deck tilt pitch of [`build_jump_pad_node`] in radians (angled upward along `+Z`).
const JUMP_PAD_DECK_PITCH_RAD: f32 = -0.18;
/// Hanging string length of [`build_helium_balloon_node`] in meters (string base at `y = 0.0`).
pub const HELIUM_BALLOON_STRING_LEN_M: f32 = 0.90;
/// Hanging string center Y of [`build_helium_balloon_node`] in meters.
const HELIUM_BALLOON_STRING_CENTER_Y_M: f32 = 0.45;
/// Vertical center height of [`build_helium_balloon_node`]'s inflated bulb in meters.
const HELIUM_BALLOON_BULB_Y_M: f32 = 1.24;
/// Exact canonical diameter of [`build_meatball_node`] in meters (centered at origin).
pub const MEATBALL_GIZMO_DIAMETER_M: f32 = 1.10;
/// Outer diameter of [`build_boomerang_disc_node`] in meters (centered at origin).
pub const BOOMERANG_DISC_DIAMETER_M: f32 = 1.04;
/// Blower base height of [`build_tube_man_node`] in meters (grounded at `y = 0.0`).
const TUBE_MAN_BASE_HEIGHT_M: f32 = 0.34;
/// Blower base center Y of [`build_tube_man_node`] in meters.
const TUBE_MAN_BASE_CENTER_Y_M: f32 = 0.17;
/// Total upright height of [`build_tube_man_node`] in meters (grounded at `y = 0.0`).
pub const TUBE_MAN_TOTAL_HEIGHT_M: f32 = 3.20;
/// Total upright height of [`build_stanchion_post_node`] in meters (grounded at `y = 0.0`).
pub const STANCHION_POST_HEIGHT_M: f32 = 1.08;
/// Base plinth thickness of [`build_stanchion_post_node`] in meters (grounded at `y = 0.0`).
const STANCHION_BASE_HEIGHT_M: f32 = 0.06;
/// Base plinth center Y of [`build_stanchion_post_node`] in meters.
const STANCHION_BASE_CENTER_Y_M: f32 = 0.03;
/// Pie tin outer diameter of [`build_custard_pie_node`] in meters (grounded at `y = 0.0`).
pub const CUSTARD_PIE_DIAMETER_M: f32 = 0.68;
/// Aluminum tin height of [`build_custard_pie_node`] in meters (bottom at `y = 0.0`).
const CUSTARD_PIE_TIN_HEIGHT_M: f32 = 0.12;
/// Aluminum tin center Y of [`build_custard_pie_node`] in meters.
const CUSTARD_PIE_TIN_CENTER_Y_M: f32 = 0.06;
/// Outer wet-concrete disc diameter of [`build_cement_puddle_node`] in meters (grounded at `y = 0.0`).
pub const CEMENT_PUDDLE_DIAMETER_M: f32 = 2.40;
/// Wet concrete slab thickness of [`build_cement_puddle_node`] in meters (bottom at `y = 0.0`).
const CEMENT_PUDDLE_HEIGHT_M: f32 = 0.065;
/// Wet concrete slab center Y of [`build_cement_puddle_node`] in meters.
const CEMENT_PUDDLE_CENTER_Y_M: f32 = 0.0325;
/// Grounded emitter base height of [`build_light_wall_segment_node`] in meters.
const LIGHT_WALL_BASE_HEIGHT_M: f32 = 0.09;
/// Grounded emitter base center Y of [`build_light_wall_segment_node`] in meters.
const LIGHT_WALL_BASE_CENTER_Y_M: f32 = 0.045;
/// Exact canonical `[width, height, thickness]` of [`build_light_wall_segment_node`] in meters
/// (grounded strictly at `y = 0.0`).
pub const LIGHT_WALL_SEGMENT_SIZE_M: [f32; 3] = [2.20, 1.60, 0.18];

// ---------------------------------------------------------------------------
// Back Slot Builders (Last 5 — indices 75..80) — attached to `rig.back_socket`
// ---------------------------------------------------------------------------

/// Build the car-lot inflatable blower `TubeManPack` returning `(root, blower_fan_pivot)`.
pub(super) fn build_tube_man_pack_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearTubeManPack");

    // Heavy-duty electric blower drum housing in yellow & dark steel.
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.hard_hat_yellow,
        Vector3::new(0.0, 0.02, -0.055),
        Vector3::ZERO,
        Vector3::new(0.28, 0.24, 0.24),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.steel_dark,
        Vector3::new(0.0, 0.135, -0.055),
        Vector3::ZERO,
        Vector3::new(0.30, 0.14, 0.26),
        false,
    );
    // Bundled bright-orange/red inflatable tube-man sleeve & waving mini arms peeking out the top!
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.chicken_beak,
        Vector3::new(0.0, 0.24, -0.055),
        Vector3::new(-0.10, 0.0, 0.10),
        Vector3::new(0.18, 0.22, 0.18),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.cup_red,
        Vector3::new(0.01, 0.24, -0.065),
        Vector3::ZERO,
        Vector3::new(0.20, 0.12, 0.20),
        false,
    );
    for side in [-1.0_f32, 1.0_f32] {
        add_part(
            &mut root,
            &mesh_cache.cyl_8,
            &mats.chicken_beak,
            Vector3::new(side * 0.15, 0.29, -0.06),
            Vector3::new(0.0, 0.0, -side * 0.88),
            Vector3::new(0.055, 0.18, 0.055),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.eye_white,
            Vector3::new(side * 0.042, 0.30, -0.145),
            Vector3::ZERO,
            Vector3::splat(0.040),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.eye_black,
            Vector3::new(side * 0.042, 0.30, -0.162),
            Vector3::ZERO,
            Vector3::splat(0.020),
            false,
        );
    }
    // Animated intake fan blade spinning on the rear blower grill (-Z)!
    let mut fan = Node3D::new_alloc();
    fan.set_name("TubeManBlowerFanPivot");
    fan.set_position(Vector3::new(0.0, 0.01, -0.175));
    for i in 0..4 {
        let ang = (i as f32 / 4.0) * TAU;
        add_part(
            &mut fan,
            &mesh_cache.box_unit,
            &mats.collar_silver,
            Vector3::ZERO,
            Vector3::new(0.0, 0.0, ang),
            Vector3::new(0.17, 0.026, 0.012),
            false,
        );
    }
    add_part(
        &mut fan,
        &mesh_cache.sphere_12x6,
        &mats.steel_dark,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::splat(0.048),
        false,
    );
    root.add_child(&fan);
    (root, fan)
}

/// Build the tactile translucent `BubbleWrapCape` covered in a 4×3 grid of plump poppable bubbles.
pub(super) fn build_bubble_wrap_cape_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearBubbleWrapCape");

    // Bright blue packing-tape shoulder clasp strip.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.trampoline_blue,
        Vector3::new(0.0, 0.16, 0.01),
        Vector3::ZERO,
        Vector3::new(0.32, 0.055, 0.09),
        true,
    );
    // Flowing translucent shipping-plastic cape panel angled down the back.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.glass_dome,
        Vector3::new(0.0, -0.04, -0.095),
        Vector3::new(0.34, 0.0, 0.0),
        Vector3::new(0.34, 0.44, 0.024),
        false,
    );
    // 12 plump glossy poppable air-bubble domes in a crisp 4×3 grid!
    for row in 0..4 {
        let frac_y = row as f32;
        let by = 0.115 - frac_y * 0.102;
        let bz = -0.055 - frac_y * 0.036;
        for col in [-1.0_f32, 0.0, 1.0] {
            let bx = col * 0.102;
            let bubble_mat = if (row + (col as i32).unsigned_abs() as usize) % 2 == 0 {
                &mats.glass_cyan
            } else {
                &mats.space_glass
            };
            add_part(
                &mut root,
                &mesh_cache.sphere_12x6,
                bubble_mat,
                Vector3::new(bx, by, bz),
                Vector3::ZERO,
                Vector3::new(0.088, 0.088, 0.058),
                false,
            );
            add_part(
                &mut root,
                &mesh_cache.sphere_12x6,
                &mats.crystal_cyan,
                Vector3::new(bx + 0.016, by + 0.016, bz - 0.028),
                Vector3::ZERO,
                Vector3::splat(0.018),
                false,
            );
        }
    }
    root
}

/// Build the barista `EspressoIvPack` with chrome boiler tank, pressure gauge & elevated coffee IV.
pub(super) fn build_espresso_iv_pack_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearEspressoIvPack");

    // Dark-steel harness + brushed-chrome pressurized mini-espresso boiler cylinder!
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.steel_dark,
        Vector3::new(0.0, 0.04, 0.03),
        Vector3::ZERO,
        Vector3::new(0.28, 0.28, 0.06),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.mirror_chrome,
        Vector3::new(-0.045, 0.06, -0.075),
        Vector3::ZERO,
        Vector3::new(0.18, 0.30, 0.18),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.brass_trim,
        Vector3::new(-0.045, 0.20, -0.075),
        Vector3::ZERO,
        Vector3::new(0.19, 0.09, 0.19),
        false,
    );
    // White-dial pressure gauge maxed into the red zone!
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.cup_white,
        Vector3::new(-0.045, 0.10, -0.170),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.095, 0.022, 0.095),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.cup_red,
        Vector3::new(-0.032, 0.112, -0.182),
        Vector3::new(0.0, 0.0, -0.55),
        Vector3::new(0.042, 0.012, 0.010),
        false,
    );
    // Tall chrome IV stand pole holding a glowing-crema dark-roast espresso IV carafe overhead!
    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.collar_silver,
        Vector3::new(0.105, 0.24, -0.045),
        Vector3::ZERO,
        Vector3::new(0.022, 0.44, 0.022),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.space_glass,
        Vector3::new(0.105, 0.37, -0.075),
        Vector3::ZERO,
        Vector3::new(0.135, 0.18, 0.135),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.wood_dark,
        Vector3::new(0.105, 0.35, -0.075),
        Vector3::ZERO,
        Vector3::new(0.112, 0.125, 0.112),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.cream_wall,
        Vector3::new(0.105, 0.422, -0.075),
        Vector3::ZERO,
        Vector3::new(0.114, 0.024, 0.114),
        false,
    );
    // Coiled translucent IV drip line curving forward over the shoulder.
    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.glass_cyan,
        Vector3::new(0.105, 0.22, 0.020),
        Vector3::new(0.85, 0.0, 0.0),
        Vector3::new(0.020, 0.22, 0.020),
        false,
    );
    root
}

/// Build the mischievous velvet bandit `SockThiefCape` pinned with 6 colorful stolen socks!
pub(super) fn build_sock_thief_cape_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearSockThiefCape");

    // Golden bandit cloak clasp & flowing crimson velvet thief cape.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.gold,
        Vector3::new(0.0, 0.175, 0.015),
        Vector3::ZERO,
        Vector3::new(0.28, 0.048, 0.08),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.velvet_red,
        Vector3::new(0.0, -0.045, -0.095),
        Vector3::new(0.36, 0.0, 0.0),
        Vector3::new(0.36, 0.46, 0.028),
        true,
    );
    // 6 mismatched colorful stolen socks pinned proudly across the cape like laundry trophies!
    const SOCKS: [([f32; 3], f32, usize); 6] = [
        ([-0.105, 0.085, -0.068], 0.22, 0),
        ([0.095, 0.095, -0.066], -0.28, 1),
        ([-0.010, 0.010, -0.096], 0.14, 2),
        ([-0.115, -0.085, -0.130], -0.20, 3),
        ([0.105, -0.075, -0.128], 0.26, 4),
        ([0.005, -0.155, -0.158], -0.12, 5),
    ];
    for (pos, tilt, m_idx) in SOCKS {
        let sock_mat = match m_idx {
            0 => &mats.trampoline_blue,
            1 => &mats.skate_yellow,
            2 => &mats.shopper_pink,
            3 => &mats.foliage_meadow,
            4 => &mats.musician_purple,
            _ => &mats.carnival_stripe,
        };
        // Sock ankle tube + L-shaped white-tipped foot!
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            sock_mat,
            Vector3::new(pos[0], pos[1], pos[2]),
            Vector3::new(0.36, 0.0, tilt),
            Vector3::new(0.048, 0.092, 0.026),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.cup_white,
            Vector3::new(pos[0] + 0.024, pos[1] - 0.042, pos[2] - 0.014),
            Vector3::new(0.36, 0.0, tilt),
            Vector3::new(0.068, 0.036, 0.026),
            false,
        );
    }
    root
}

/// Build the VIP bouncer `VelvetRopeBelt` with twin holstered brass stanchions & red velvet rope.
pub(super) fn build_velvet_rope_belt_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearVelvetRopeBelt");

    // Glossy black leather VIP utility belt + gleaming gold center clasp.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.eye_black,
        Vector3::new(0.0, 0.02, -0.01),
        Vector3::ZERO,
        Vector3::new(0.38, 0.095, 0.14),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.gold,
        Vector3::new(0.0, 0.02, -0.088),
        Vector3::ZERO,
        Vector3::new(0.105, 0.072, 0.022),
        false,
    );
    // Twin miniature polished-brass museum stanchion posts holstered upright on either hip!
    for side in [-1.0_f32, 1.0_f32] {
        let px = side * 0.175;
        add_part(
            &mut root,
            &mesh_cache.cyl_12,
            &mats.gold,
            Vector3::new(px, 0.085, -0.065),
            Vector3::ZERO,
            Vector3::new(0.042, 0.28, 0.042),
            true,
        );
        add_part(
            &mut root,
            &mesh_cache.cyl_12,
            &mats.brass_trim,
            Vector3::new(px, -0.055, -0.065),
            Vector3::ZERO,
            Vector3::new(0.095, 0.030, 0.095),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.gold,
            Vector3::new(px, 0.235, -0.065),
            Vector3::ZERO,
            Vector3::splat(0.066),
            false,
        );
    }
    // Plush sagging crimson velvet queue rope draped across the back between the twin posts!
    for i in 0..5 {
        let u = (i as f32 / 4.0) * 2.0 - 1.0;
        let rx = u * 0.145;
        let sag = (1.0 - u * u) * 0.085;
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.velvet_red,
            Vector3::new(rx, 0.175 - sag, -0.095),
            Vector3::ZERO,
            Vector3::new(0.082, 0.048, 0.048),
            true,
        );
    }
    root
}

// ---------------------------------------------------------------------------
// Paws Slot Builders (10 — indices 80..90) — attached to all 4 `rig.paw_sockets`
// ---------------------------------------------------------------------------

/// Build one sci-fi electromagnet `MagClingWalkers` paw attachment with red/blue horseshoe clamp.
pub(super) fn build_mag_cling_walker_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearMagClingWalker");

    // Dark titanium boot chassis & ankle mag-collar.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.steel_dark,
        Vector3::new(0.0, 0.062, 0.025),
        Vector3::ZERO,
        Vector3::new(0.128, 0.092, 0.195),
        true,
    );
    // Split red (North) & blue (South) electromagnet clamp rails with silver magnetic tips!
    for (side, pole_mat) in [(-1.0_f32, &mats.cup_red), (1.0_f32, &mats.trampoline_blue)] {
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            pole_mat,
            Vector3::new(side * 0.046, 0.024, 0.045),
            Vector3::ZERO,
            Vector3::new(0.056, 0.044, 0.215),
            true,
        );
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.mirror_chrome,
            Vector3::new(side * 0.046, 0.024, 0.158),
            Vector3::ZERO,
            Vector3::new(0.058, 0.046, 0.036),
            false,
        );
    }
    // Glowing cyan magnetic-flux emitter collar around the ankle!
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.crystal_cyan,
        Vector3::new(0.0, 0.095, 0.015),
        Vector3::ZERO,
        Vector3::new(0.165, 0.072, 0.185),
        false,
    );
    root
}

/// Build one gyroscopic amber/violet `HorizonFlipperPaws` anti-gravity boot attachment.
pub(super) fn build_horizon_flipper_paw_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearHorizonFlipperPaw");

    // Charcoal levitation boot core + glowing amber gravity sole pad.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.steel_dark,
        Vector3::new(0.0, 0.058, 0.028),
        Vector3::ZERO,
        Vector3::new(0.122, 0.088, 0.195),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.glow_mushroom_amber,
        Vector3::new(0.0, 0.012, 0.035),
        Vector3::ZERO,
        Vector3::new(0.155, 0.022, 0.220),
        false,
    );
    // Twin tilted amber-gold & amethyst-violet gravity-gimbal torus rings!
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.glow_mushroom_amber,
        Vector3::new(0.0, 0.068, 0.032),
        Vector3::new(0.32, 0.0, 0.24),
        Vector3::new(0.205, 0.075, 0.235),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.crystal_amethyst,
        Vector3::new(0.0, 0.068, 0.032),
        Vector3::new(-0.32, 0.0, -0.24),
        Vector3::new(0.195, 0.070, 0.225),
        false,
    );
    root
}

/// Build one glossy icy-cyan Teflon-soled `ZeroFrictionBooties` cleanroom glide bootie.
pub(super) fn build_zero_friction_bootie_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearZeroFrictionBootie");

    // Puffy crisp porcelain-white cleanroom bootie upper.
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.porcelain_white,
        Vector3::new(0.0, 0.064, 0.034),
        Vector3::ZERO,
        Vector3::new(0.145, 0.105, 0.225),
        true,
    );
    // Mirror-chrome curling-stone ultra-slick glide sole & glowing ice-cyan rim strip!
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.mirror_chrome,
        Vector3::new(0.0, 0.012, 0.038),
        Vector3::ZERO,
        Vector3::new(0.165, 0.024, 0.255),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.crystal_cyan,
        Vector3::new(0.0, 0.026, 0.038),
        Vector3::ZERO,
        Vector3::new(0.175, 0.068, 0.255),
        false,
    );
    // Cyan ankle elastic cuff.
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.glass_cyan,
        Vector3::new(0.0, 0.112, 0.008),
        Vector3::ZERO,
        Vector3::new(0.125, 0.075, 0.125),
        false,
    );
    root
}

/// Build one synthwave Tron-grid `HardLightPaws` neon-piped speed boot.
pub(super) fn build_hard_light_paw_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearHardLightPaw");

    // Sleek matte jet-black synthwave aerodynamic speed boot.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.eye_black,
        Vector3::new(0.0, 0.056, 0.036),
        Vector3::ZERO,
        Vector3::new(0.122, 0.092, 0.215),
        true,
    );
    // Blazing electric-cyan Tron circuit edge-piping along sole, sides, and toe!
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.crystal_cyan,
        Vector3::new(0.0, 0.010, 0.042),
        Vector3::ZERO,
        Vector3::new(0.132, 0.020, 0.232),
        false,
    );
    for side in [-0.064_f32, 0.064] {
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.crystal_cyan,
            Vector3::new(side, 0.060, 0.038),
            Vector3::ZERO,
            Vector3::new(0.012, 0.022, 0.195),
            false,
        );
    }
    // Glowing vertical rear hard-light ribbon emitter slit on the heel (-Z)!
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.glow_mushroom_cyan,
        Vector3::new(0.0, 0.068, -0.074),
        Vector3::ZERO,
        Vector3::new(0.032, 0.098, 0.026),
        false,
    );
    root
}

/// Build one adorable plush `SharkChompSlippers` paw attachment with gaping teeth & dorsal fin!
pub(super) fn build_shark_chomp_slipper_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearSharkChompSlipper");

    // Plump slate-blue plush shark body & pale cream belly sole.
    add_part(
        &mut root,
        &mesh_cache.sphere_16x8,
        &mats.roof_slate,
        Vector3::new(0.0, 0.064, 0.048),
        Vector3::ZERO,
        Vector3::new(0.165, 0.122, 0.275),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.fur_cream,
        Vector3::new(0.0, 0.014, 0.052),
        Vector3::ZERO,
        Vector3::new(0.142, 0.028, 0.245),
        false,
    );
    // Bright crimson gaping shark mouth at the front toe lined with 4 pointy white felt teeth!
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.cup_red,
        Vector3::new(0.0, 0.048, 0.172),
        Vector3::ZERO,
        Vector3::new(0.118, 0.056, 0.038),
        false,
    );
    for tx in [-0.042_f32, -0.014, 0.014, 0.042] {
        add_part(
            &mut root,
            &mesh_cache.cone_10,
            &mats.eye_white,
            Vector3::new(tx, 0.062, 0.188),
            Vector3::new(PI, 0.0, 0.0),
            Vector3::new(0.024, 0.034, 0.020),
            false,
        );
    }
    // Cute button eyes on sides & proud plush shark dorsal fin rising atop the instep!
    for side in [-1.0_f32, 1.0_f32] {
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.eye_black,
            Vector3::new(side * 0.078, 0.088, 0.118),
            Vector3::ZERO,
            Vector3::splat(0.028),
            false,
        );
    }
    add_part(
        &mut root,
        &mesh_cache.cone_10,
        &mats.roof_slate,
        Vector3::new(0.0, 0.155, 0.035),
        Vector3::new(-0.36, 0.0, 0.0),
        Vector3::new(0.038, 0.105, 0.095),
        true,
    );
    root
}

/// Build one colorful spring-coiled `JackInBoxClogs` toy-box clog with golden wind-up crank key.
pub(super) fn build_jack_in_box_clog_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearJackInBoxClog");

    // Red bottom bumper pad + coiled chrome bounce spring stack lifting the clog!
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.cup_red,
        Vector3::new(0.0, 0.008, 0.032),
        Vector3::ZERO,
        Vector3::new(0.145, 0.020, 0.215),
        true,
    );
    for sy in [0.026_f32, 0.048, 0.070] {
        add_part(
            &mut root,
            &mesh_cache.torus_12x6,
            &mats.mirror_chrome,
            Vector3::new(0.0, sy, 0.032),
            Vector3::ZERO,
            Vector3::new(0.135, 0.075, 0.175),
            false,
        );
    }
    // Bright painted wooden toy-box clog upper (red, yellow, blue clown-box panels) + gold wind-up key!
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.skate_yellow,
        Vector3::new(0.0, 0.115, 0.035),
        Vector3::ZERO,
        Vector3::new(0.148, 0.082, 0.215),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.trampoline_blue,
        Vector3::new(0.0, 0.115, 0.142),
        Vector3::ZERO,
        Vector3::new(0.152, 0.056, 0.028),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.gold,
        Vector3::new(0.095, 0.118, 0.020),
        Vector3::new(0.0, FRAC_PI_2, 0.0),
        Vector3::new(0.068, 0.045, 0.068),
        false,
    );
    root
}

/// Build one gleaming chrome clamshell `WaffleIronStompers` boot with golden waffle grid peeking out!
pub(super) fn build_waffle_iron_stomper_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearWaffleIronStomper");

    // Heavy chrome lower waffle-iron press plate + golden-brown crispy Belgian waffle slab inside!
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.mirror_chrome,
        Vector3::new(0.0, 0.022, 0.038),
        Vector3::ZERO,
        Vector3::new(0.195, 0.040, 0.235),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.hay_gold,
        Vector3::new(0.0, 0.052, 0.040),
        Vector3::ZERO,
        Vector3::new(0.182, 0.028, 0.220),
        false,
    );
    // Upper chrome waffle-iron lid + black bakelite front handle + amber ready-light LED!
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.mirror_chrome,
        Vector3::new(0.0, 0.084, 0.038),
        Vector3::ZERO,
        Vector3::new(0.195, 0.040, 0.235),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.eye_black,
        Vector3::new(0.0, 0.082, 0.168),
        Vector3::ZERO,
        Vector3::new(0.105, 0.032, 0.044),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.glow_mushroom_amber,
        Vector3::new(0.0, 0.108, 0.095),
        Vector3::ZERO,
        Vector3::splat(0.028),
        false,
    );
    root
}

/// Build one peak-suburban `DadSocksSandals` paw attachment (striped white tube sock + brown sandal).
pub(super) fn build_dad_socks_sandals_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearDadSocksSandals");

    // Chunky brown orthopedic leather sandal footbed sole.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.wood_plank,
        Vector3::new(0.0, 0.014, 0.042),
        Vector3::ZERO,
        Vector3::new(0.142, 0.028, 0.245),
        true,
    );
    // Crisp tall white ribbed athletic tube sock stuffed inside the sandal!
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.cup_white,
        Vector3::new(0.0, 0.052, 0.048),
        Vector3::ZERO,
        Vector3::new(0.118, 0.072, 0.215),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.cup_white,
        Vector3::new(0.0, 0.125, -0.005),
        Vector3::ZERO,
        Vector3::new(0.112, 0.135, 0.112),
        true,
    );
    // Iconic retro red & royal-blue varsity double gym-sock stripes around the shin!
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.cup_red,
        Vector3::new(0.0, 0.162, -0.005),
        Vector3::ZERO,
        Vector3::new(0.118, 0.055, 0.118),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.trampoline_blue,
        Vector3::new(0.0, 0.136, -0.005),
        Vector3::ZERO,
        Vector3::new(0.118, 0.055, 0.118),
        false,
    );
    // Dual dark-brown leather velcro sandal cross-straps with brass buckles!
    for sz in [0.025_f32, 0.100] {
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.wood_dark,
            Vector3::new(0.0, 0.068, sz),
            Vector3::ZERO,
            Vector3::new(0.148, 0.036, 0.042),
            true,
        );
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.brass_trim,
            Vector3::new(0.076, 0.068, sz),
            Vector3::ZERO,
            Vector3::new(0.016, 0.032, 0.032),
            false,
        );
    }
    root
}

/// Build one rugged `WetCementBoots` construction boot encased in chunky grey sidewalk concrete!
pub(super) fn build_wet_cement_boot_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearWetCementBoot");

    // Chunky grey wet-concrete slab block gripping the bottom of the work boot!
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.sidewalk,
        Vector3::new(0.0, 0.028, 0.038),
        Vector3::new(0.0, 0.06, 0.0),
        Vector3::new(0.195, 0.056, 0.265),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.stone_dark,
        Vector3::new(0.072, 0.042, 0.088),
        Vector3::ZERO,
        Vector3::new(0.078, 0.055, 0.088),
        false,
    );
    // Yellow-tan laced construction work-boot upper rising out of the concrete block.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.straw_hat,
        Vector3::new(0.0, 0.088, 0.034),
        Vector3::ZERO,
        Vector3::new(0.125, 0.085, 0.195),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.straw_hat,
        Vector3::new(0.0, 0.132, 0.002),
        Vector3::ZERO,
        Vector3::new(0.118, 0.076, 0.122),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.steel_dark,
        Vector3::new(0.0, 0.072, 0.128),
        Vector3::ZERO,
        Vector3::new(0.120, 0.052, 0.042),
        false,
    );
    root
}

/// Build one floral green `DiggingPaws` garden mitten tipped with 3 curved steel digging claws.
pub(super) fn build_digging_paw_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearDiggingPaw");

    // Leafy green garden glove mitten + sunny yellow wrist cuff + pink flower blossom badge!
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.foliage_meadow,
        Vector3::new(0.0, 0.048, 0.032),
        Vector3::ZERO,
        Vector3::new(0.138, 0.086, 0.185),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.skate_yellow,
        Vector3::new(0.0, 0.085, -0.012),
        Vector3::ZERO,
        Vector3::new(0.132, 0.075, 0.132),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.shopper_pink,
        Vector3::new(0.0, 0.095, 0.058),
        Vector3::ZERO,
        Vector3::new(0.054, 0.022, 0.054),
        false,
    );
    // 3 unmistakable curved matte-black steel garden-trowel digging claws jutting forward (+Z)!
    for cx in [-0.044_f32, 0.0, 0.044] {
        add_part(
            &mut root,
            &mesh_cache.cone_10,
            &mats.steel_dark,
            Vector3::new(cx, 0.036, 0.155),
            Vector3::new(FRAC_PI_2 + 0.32, 0.0, 0.0),
            Vector3::new(0.030, 0.115, 0.026),
            true,
        );
    }
    root
}

// ---------------------------------------------------------------------------
// Hand Slot Builders (10 — indices 90..100) — attached to `rig.hand_socket`
// ---------------------------------------------------------------------------

/// Build the hand-held star-spangled `BoomerangDisc` returning `(root, disc_spin_pivot)`.
pub(super) fn build_boomerang_disc_hand_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearBoomerangDisc");

    // Dark wrist-strap handle beneath the disc.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.steel_dark,
        Vector3::new(0.0, -0.042, 0.16),
        Vector3::ZERO,
        Vector3::new(0.068, 0.048, 0.22),
        false,
    );
    // Animated gleaming hero saucer disc held horizontally forward (+Z)!
    let mut disc = Node3D::new_alloc();
    disc.set_name("BoomerangDiscSpinPivot");
    disc.set_position(Vector3::new(0.0, 0.0, 0.34));
    add_part(
        &mut disc,
        &mesh_cache.cyl_12,
        &mats.jetpack_red,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::new(0.42, 0.036, 0.42),
        true,
    );
    add_part(
        &mut disc,
        &mesh_cache.torus_12x6,
        &mats.mirror_chrome,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::new(0.43, 0.14, 0.43),
        false,
    );
    add_part(
        &mut disc,
        &mesh_cache.cyl_12,
        &mats.porcelain_white,
        Vector3::new(0.0, 0.005, 0.0),
        Vector3::ZERO,
        Vector3::new(0.30, 0.034, 0.30),
        false,
    );
    add_part(
        &mut disc,
        &mesh_cache.cyl_12,
        &mats.trampoline_blue,
        Vector3::new(0.0, 0.010, 0.0),
        Vector3::ZERO,
        Vector3::new(0.19, 0.032, 0.19),
        false,
    );
    // Raised golden hero star badge on top of the disc!
    add_part(
        &mut disc,
        &mesh_cache.box_unit,
        &mats.gold,
        Vector3::new(0.0, 0.030, 0.0),
        Vector3::ZERO,
        Vector3::new(0.11, 0.014, 0.036),
        false,
    );
    add_part(
        &mut disc,
        &mesh_cache.box_unit,
        &mats.gold,
        Vector3::new(0.0, 0.030, 0.0),
        Vector3::new(0.0, FRAC_PI_2, 0.0),
        Vector3::new(0.11, 0.014, 0.036),
        false,
    );
    root.add_child(&disc);
    (root, disc)
}

/// Build the dual-rail sci-fi `HyperWinchCoupler` returning `(root, winch_drum_pivot)`.
pub(super) fn build_hyper_winch_coupler_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearHyperWinchCoupler");

    // Heavy industrial dark-steel grip & coupler receiver pointing along `+Z`.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.steel_dark,
        Vector3::new(0.0, -0.02, 0.18),
        Vector3::ZERO,
        Vector3::new(0.14, 0.13, 0.34),
        true,
    );
    // Twin parallel chrome magnetic-grapple rail barrels & glowing cyan plasma forks!
    for side in [-0.056_f32, 0.056] {
        add_part(
            &mut root,
            &mesh_cache.cyl_8,
            &mats.collar_silver,
            Vector3::new(side, -0.01, 0.44),
            Vector3::new(FRAC_PI_2, 0.0, 0.0),
            Vector3::new(0.044, 0.34, 0.044),
            true,
        );
        add_part(
            &mut root,
            &mesh_cache.cone_10,
            &mats.crystal_cyan,
            Vector3::new(side, -0.01, 0.635),
            Vector3::new(FRAC_PI_2, 0.0, 0.0),
            Vector3::new(0.068, 0.095, 0.068),
            false,
        );
    }
    // Animated top plasma-bungee winch spool drum!
    let mut drum = Node3D::new_alloc();
    drum.set_name("HyperWinchDrumPivot");
    drum.set_position(Vector3::new(0.0, 0.095, 0.24));
    add_part(
        &mut drum,
        &mesh_cache.cyl_12,
        &mats.crystal_cyan,
        Vector3::ZERO,
        Vector3::new(0.0, 0.0, FRAC_PI_2),
        Vector3::new(0.115, 0.15, 0.115),
        false,
    );
    for sx in [-0.076_f32, 0.076] {
        add_part(
            &mut drum,
            &mesh_cache.cyl_12,
            &mats.gold,
            Vector3::new(sx, 0.0, 0.0),
            Vector3::new(0.0, 0.0, FRAC_PI_2),
            Vector3::new(0.145, 0.018, 0.145),
            false,
        );
    }
    root.add_child(&drum);
    (root, drum)
}

/// Build the cheerful paw-held `HeliumBalloonBunch` returning `(root, bouquet_bob_pivot)`.
pub(super) fn build_helium_balloon_bunch_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearHeliumBalloonBunch");

    // White ribbon grip knot held neatly in the paw!
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.cup_white,
        Vector3::new(0.0, 0.0, 0.12),
        Vector3::ZERO,
        Vector3::splat(0.068),
        false,
    );
    // Animated buoyant cluster of 4 glossy colorful helium balloons floating above the paw!
    let mut bouquet = Node3D::new_alloc();
    bouquet.set_name("HeliumBalloonBouquetPivot");
    bouquet.set_position(Vector3::new(0.0, 0.02, 0.12));
    const BALLOONS: [([f32; 3], usize); 4] = [
        ([-0.105, 0.56, 0.04], 0),
        ([0.110, 0.58, 0.02], 1),
        ([0.0, 0.66, 0.12], 2),
        ([0.015, 0.52, -0.09], 3),
    ];
    for (pos, m_idx) in BALLOONS {
        let mat = match m_idx {
            0 => &mats.cup_red,
            1 => &mats.skate_yellow,
            2 => &mats.trampoline_blue,
            _ => &mats.shopper_pink,
        };
        let bx = pos[0];
        let by = pos[1];
        let bz = pos[2];
        // Taut string running from hand knot up to balloon base.
        add_part(
            &mut bouquet,
            &mesh_cache.cyl_8,
            &mats.cup_white,
            Vector3::new(bx * 0.5, by * 0.45, bz * 0.5),
            Vector3::new(bz * 0.85, 0.0, -bx * 0.85),
            Vector3::new(0.010, by * 0.90, 0.010),
            false,
        );
        // Glossy balloon bulb + bright specular highlight.
        add_part(
            &mut bouquet,
            &mesh_cache.sphere_12x6,
            mat,
            Vector3::new(bx, by, bz),
            Vector3::ZERO,
            Vector3::new(0.19, 0.23, 0.19),
            true,
        );
        add_part(
            &mut bouquet,
            &mesh_cache.sphere_12x6,
            &mats.lamp_glow,
            Vector3::new(bx + 0.042, by + 0.055, bz + 0.058),
            Vector3::ZERO,
            Vector3::splat(0.036),
            false,
        );
    }
    root.add_child(&bouquet);
    (root, bouquet)
}

/// Build the silver waiter `CustardPiePlatter` piled high with whipped cream & a red cherry!
pub(super) fn build_custard_pie_platter_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearCustardPiePlatter");

    // Gleaming silver waiter tray extending cleanly forward along `+Z`.
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.collar_silver,
        Vector3::new(0.0, -0.015, 0.30),
        Vector3::ZERO,
        Vector3::new(0.44, 0.022, 0.44),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.mirror_chrome,
        Vector3::new(0.0, -0.004, 0.30),
        Vector3::ZERO,
        Vector3::new(0.45, 0.075, 0.45),
        false,
    );
    // Tin pie pan & golden baked crust ring.
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.mirror_chrome,
        Vector3::new(0.0, 0.028, 0.30),
        Vector3::ZERO,
        Vector3::new(0.32, 0.064, 0.32),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.straw_hat,
        Vector3::new(0.0, 0.062, 0.30),
        Vector3::ZERO,
        Vector3::new(0.33, 0.14, 0.33),
        false,
    );
    // Towering fluffy whipped-cream meringue mound & glossy red cherry on top!
    add_part(
        &mut root,
        &mesh_cache.sphere_16x8,
        &mats.porcelain_white,
        Vector3::new(0.0, 0.115, 0.30),
        Vector3::ZERO,
        Vector3::new(0.28, 0.18, 0.28),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.cup_white,
        Vector3::new(0.0, 0.205, 0.30),
        Vector3::ZERO,
        Vector3::new(0.16, 0.11, 0.16),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.apple_red,
        Vector3::new(0.0, 0.268, 0.30),
        Vector3::ZERO,
        Vector3::splat(0.068),
        false,
    );
    root
}

/// Build the hilarious floppy bright-yellow screaming `RubberChicken` held by its orange feet!
pub(super) fn build_rubber_chicken_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearRubberChicken");

    // Orange chicken legs gripped in the paw.
    for side in [-0.028_f32, 0.028] {
        add_part(
            &mut root,
            &mesh_cache.cyl_8,
            &mats.chicken_beak,
            Vector3::new(side, -0.02, 0.11),
            Vector3::new(FRAC_PI_2, 0.0, 0.0),
            Vector3::new(0.032, 0.22, 0.032),
            false,
        );
    }
    // Plump bright-yellow rubber chicken belly & floppy little side wings!
    add_part(
        &mut root,
        &mesh_cache.sphere_16x8,
        &mats.skate_yellow,
        Vector3::new(0.0, -0.01, 0.32),
        Vector3::ZERO,
        Vector3::new(0.18, 0.16, 0.26),
        true,
    );
    for side in [-1.0_f32, 1.0_f32] {
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.hard_hat_yellow,
            Vector3::new(side * 0.105, -0.02, 0.32),
            Vector3::new(0.0, 0.0, side * 0.35),
            Vector3::new(0.044, 0.075, 0.135),
            false,
        );
    }
    // Long curving yellow rubber neck extending forward into a panicked screaming head!
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.skate_yellow,
        Vector3::new(0.0, 0.02, 0.52),
        Vector3::new(FRAC_PI_2 - 0.18, 0.0, 0.0),
        Vector3::new(0.068, 0.24, 0.068),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.skate_yellow,
        Vector3::new(0.0, 0.06, 0.65),
        Vector3::ZERO,
        Vector3::new(0.115, 0.115, 0.125),
        true,
    );
    // Bright red rubber comb + gaping wide-open screaming orange beak & crimson throat!
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.chicken_comb,
        Vector3::new(0.0, 0.135, 0.64),
        Vector3::ZERO,
        Vector3::new(0.032, 0.068, 0.088),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.cone_10,
        &mats.chicken_beak,
        Vector3::new(0.0, 0.088, 0.74),
        Vector3::new(FRAC_PI_2 - 0.32, 0.0, 0.0),
        Vector3::new(0.068, 0.105, 0.044),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.cone_10,
        &mats.chicken_beak,
        Vector3::new(0.0, 0.024, 0.74),
        Vector3::new(FRAC_PI_2 + 0.38, 0.0, 0.0),
        Vector3::new(0.064, 0.095, 0.040),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.cup_red,
        Vector3::new(0.0, 0.055, 0.715),
        Vector3::ZERO,
        Vector3::splat(0.054),
        false,
    );
    // Giant panicked googly eyes!
    for side in [-0.044_f32, 0.044] {
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.eye_white,
            Vector3::new(side, 0.085, 0.685),
            Vector3::ZERO,
            Vector3::splat(0.044),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.eye_black,
            Vector3::new(side, 0.085, 0.705),
            Vector3::ZERO,
            Vector3::splat(0.020),
            false,
        );
    }
    root
}

/// Build the oversized bright-red stadium `GiantFoamFinger` pointing forward with a bold `#1`!
pub(super) fn build_giant_foam_finger_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearGiantFoamFinger");

    // Crisp white stadium wrist cuff.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.cup_white,
        Vector3::new(0.0, 0.0, 0.06),
        Vector3::ZERO,
        Vector3::new(0.11, 0.25, 0.06),
        false,
    );
    // Giant flat bright-red stadium foam mitten palm extending forward!
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.cup_red,
        Vector3::new(0.0, 0.01, 0.26),
        Vector3::ZERO,
        Vector3::new(0.105, 0.30, 0.34),
        true,
    );
    // Absurdly long pointing #1 index finger jutting straight ahead along `+Z`!
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.cup_red,
        Vector3::new(0.0, 0.105, 0.60),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.095, 0.42, 0.095),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.cup_red,
        Vector3::new(0.0, 0.105, 0.81),
        Vector3::ZERO,
        Vector3::splat(0.095),
        false,
    );
    // Curled thumb on top-rear & 3 curled lower fingers with dark-red crease bars.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.velvet_red,
        Vector3::new(0.0, -0.055, 0.44),
        Vector3::ZERO,
        Vector3::new(0.112, 0.16, 0.095),
        false,
    );
    // Crisp white "#1" emblem printed on both outer sides of the foam hand!
    for side in [-0.058_f32, 0.058] {
        // Bold vertical "1" stem + top flag + base serif.
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.cup_white,
            Vector3::new(side, 0.015, 0.26),
            Vector3::ZERO,
            Vector3::new(0.010, 0.165, 0.036),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.cup_white,
            Vector3::new(side, 0.075, 0.225),
            Vector3::new(0.55, 0.0, 0.0),
            Vector3::new(0.010, 0.032, 0.058),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.gold,
            Vector3::new(side, -0.065, 0.26),
            Vector3::ZERO,
            Vector3::new(0.012, 0.026, 0.098),
            false,
        );
    }
    root
}

/// Build the brushed stainless-steel `DadBbqTongs` returning `(root, [left_arm, right_arm])`.
pub(super) fn build_dad_bbq_tongs_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, [Gd<Node3D>; 2]) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearDadBbqTongs");

    // Rear spring-hinge chrome loop at the wrist.
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.mirror_chrome,
        Vector3::new(0.0, 0.0, 0.04),
        Vector3::ZERO,
        Vector3::new(0.095, 0.055, 0.095),
        false,
    );

    let build_arm = |side: f32, name: &str| -> Gd<Node3D> {
        let mut arm = Node3D::new_alloc();
        arm.set_name(name);
        arm.set_position(Vector3::new(0.0, 0.0, 0.06));
        // Long brushed stainless-steel tong arm + wood-grain heat-proof grip pad.
        add_part(
            &mut arm,
            &mesh_cache.box_unit,
            &mats.mirror_chrome,
            Vector3::new(side * 0.048, 0.0, 0.25),
            Vector3::new(0.0, -side * 0.14, 0.0),
            Vector3::new(0.016, 0.036, 0.50),
            true,
        );
        add_part(
            &mut arm,
            &mesh_cache.box_unit,
            &mats.wood_dark,
            Vector3::new(side * 0.036, 0.0, 0.14),
            Vector3::new(0.0, -side * 0.14, 0.0),
            Vector3::new(0.026, 0.042, 0.17),
            false,
        );
        // Scalloped stainless-steel burger-flipping pincer paddle at the tip!
        add_part(
            &mut arm,
            &mesh_cache.sphere_12x6,
            &mats.collar_silver,
            Vector3::new(side * 0.088, 0.0, 0.54),
            Vector3::new(0.0, -side * 0.22, 0.0),
            Vector3::new(0.032, 0.095, 0.125),
            true,
        );
        arm
    };

    let left_arm = build_arm(1.0, "BbqTongArmL");
    let right_arm = build_arm(-1.0, "BbqTongArmR");
    root.add_child(&left_arm);
    root.add_child(&right_arm);
    (root, [left_arm, right_arm])
}

/// Build the glamorous rose-gold `KaraokeMic` returning `(root, mic_glow_ring_pivot)`.
pub(super) fn build_karaoke_mic_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearKaraokeMic");

    // Rose-gold handheld Bluetooth microphone shaft tilted heroically upward-forward.
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.shopper_pink,
        Vector3::new(0.0, 0.06, 0.18),
        Vector3::new(0.62, 0.0, 0.0),
        Vector3::new(0.068, 0.34, 0.068),
        true,
    );
    // Gold Bluetooth speaker block & glowing cyan power LED on the handle!
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.gold,
        Vector3::new(0.0, 0.10, 0.22),
        Vector3::new(0.62, 0.0, 0.0),
        Vector3::new(0.095, 0.115, 0.095),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.crystal_cyan,
        Vector3::new(0.0, 0.12, 0.275),
        Vector3::ZERO,
        Vector3::splat(0.024),
        false,
    );
    // Gleaming chrome spherical mesh pop-filter grille & equatorial gold band.
    add_part(
        &mut root,
        &mesh_cache.sphere_16x8,
        &mats.mirror_chrome,
        Vector3::new(0.0, 0.23, 0.31),
        Vector3::ZERO,
        Vector3::splat(0.165),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.gold,
        Vector3::new(0.0, 0.23, 0.31),
        Vector3::new(0.62, 0.0, 0.0),
        Vector3::new(0.178, 0.075, 0.178),
        false,
    );
    // Animated neon karaoke disco-halo ring pulsing around the mic head!
    let mut glow_ring = Node3D::new_alloc();
    glow_ring.set_name("KaraokeMicGlowRingPivot");
    glow_ring.set_position(Vector3::new(0.0, 0.23, 0.31));
    add_part(
        &mut glow_ring,
        &mesh_cache.torus_12x6,
        &mats.crystal_cyan,
        Vector3::ZERO,
        Vector3::new(0.62, 0.0, 0.0),
        Vector3::new(0.24, 0.068, 0.24),
        false,
    );
    root.add_child(&glow_ring);
    (root, glow_ring)
}

/// Build the bureaucratic brown leather `TaxAuditBriefcase` with brass clasps & overflowing forms!
pub(super) fn build_tax_audit_briefcase_node(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearTaxAuditBriefcase");

    // Top arched leather grip handle held directly in the paw.
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.wood_dark,
        Vector3::new(0.0, -0.02, 0.18),
        Vector3::new(0.0, FRAC_PI_2, 0.0),
        Vector3::new(0.18, 0.075, 0.14),
        false,
    );
    // Buttoned-up leather briefcase body hanging cleanly below the handle!
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.fur_brown,
        Vector3::new(0.0, -0.22, 0.20),
        Vector3::ZERO,
        Vector3::new(0.125, 0.28, 0.38),
        true,
    );
    // Twin gleaming gold combination clasps + brass corner protectors.
    for sz in [0.10_f32, 0.30] {
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.gold,
            Vector3::new(0.0, -0.075, sz),
            Vector3::ZERO,
            Vector3::new(0.138, 0.036, 0.044),
            false,
        );
    }
    // Bold crimson "AUDITED" wax/stamp seal on both sides + crisp white tax forms poking out!
    for side in [-0.068_f32, 0.068] {
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.cup_red,
            Vector3::new(side, -0.20, 0.20),
            Vector3::new(0.24, 0.0, 0.0),
            Vector3::new(0.010, 0.062, 0.165),
            false,
        );
    }
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.cup_white,
        Vector3::new(0.015, -0.10, 0.37),
        Vector3::new(0.32, 0.18, 0.0),
        Vector3::new(0.095, 0.14, 0.095),
        false,
    );
    root
}

/// Build the iconic `EndlessReceipt` thermal roll & cascading dangling pharmacy coupon ribbon!
pub(super) fn build_endless_receipt_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearEndlessReceipt");

    // Chunky white pharmacy thermal receipt roll held horizontally in the paw!
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.porcelain_white,
        Vector3::new(0.0, 0.0, 0.14),
        Vector3::new(0.0, 0.0, FRAC_PI_2),
        Vector3::new(0.135, 0.125, 0.135),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.cardboard_box,
        Vector3::new(0.0, 0.0, 0.14),
        Vector3::new(0.0, 0.0, FRAC_PI_2),
        Vector3::new(0.052, 0.132, 0.052),
        false,
    );
    // Animated absurdly long pleated white pharmacy receipt ribbon cascading forward & down!
    let mut tail = Node3D::new_alloc();
    tail.set_name("EndlessReceiptTailPivot");
    tail.set_position(Vector3::new(0.0, 0.02, 0.20));
    const SEGMENTS: [([f32; 3], f32, bool); 6] = [
        ([0.0, 0.00, 0.08], 0.18, true),
        ([0.0, -0.05, 0.22], 0.52, false),
        ([0.0, -0.16, 0.35], 0.92, true),
        ([0.0, -0.31, 0.44], 1.18, false),
        ([0.0, -0.48, 0.50], 1.32, true),
        ([0.0, -0.64, 0.55], 1.15, false),
    ];
    for (pos, pitch, has_coupon) in SEGMENTS {
        add_part(
            &mut tail,
            &mesh_cache.box_unit,
            &mats.cup_white,
            Vector3::new(pos[0], pos[1], pos[2]),
            Vector3::new(pitch, 0.0, 0.0),
            Vector3::new(0.118, 0.008, 0.175),
            true,
        );
        // Tiny dark printed receipt barcode lines & red pharmacy coupon stripe!
        let ink_mat = if has_coupon {
            &mats.cup_red
        } else {
            &mats.eye_black
        };
        add_part(
            &mut tail,
            &mesh_cache.box_unit,
            ink_mat,
            Vector3::new(pos[0], pos[1] + 0.006, pos[2]),
            Vector3::new(pitch, 0.0, 0.0),
            Vector3::new(0.086, 0.004, 0.034),
            false,
        );
    }
    root.add_child(&tail);
    (root, tail)
}

// ---------------------------------------------------------------------------
// 10 Canonical Shared World & Preview Gizmo Builders
// (Reused identically by BOTH `wardrobe.rs` AND `gear_gizmos_pack3*.rs`)
// ---------------------------------------------------------------------------

/// Build one canonical sleek silver mini-UFO saucer with glowing cyan cockpit dome & neon rim
/// (centered cleanly at origin, outer diameter `2.20 m`).
///
/// Reused identically by both `wardrobe.rs` (3D preview) and `gear_gizmos_pack3*.rs` (live world).
pub fn build_ufo_saucer_node(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("UfoSaucerGizmo");

    let d = UFO_SAUCER_DIAMETER_M;
    // Sleek lenticular metallic silver saucer hull centered at origin.
    add_part(
        &mut root,
        &mesh_cache.sphere_16x8,
        &mats.mirror_chrome,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::new(d, 0.42, d),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.collar_silver,
        Vector3::new(0.0, -0.06, 0.0),
        Vector3::ZERO,
        Vector3::new(d * 0.72, 0.24, d * 0.72),
        true,
    );
    // Glowing neon cyan perimeter saucer rim ring + 8 alternating gold/cyan lights!
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.crystal_cyan,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::new(d * 1.02, 0.28, d * 1.02),
        false,
    );
    let pod_r = d * 0.45;
    for i in 0..8 {
        let ang = (i as f32 / 8.0) * TAU;
        let pod_mat = if i % 2 == 0 {
            &mats.hoard_glow
        } else {
            &mats.glow_mushroom_cyan
        };
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            pod_mat,
            Vector3::new(ang.sin() * pod_r, 0.04, ang.cos() * pod_r),
            Vector3::ZERO,
            Vector3::splat(0.16),
            false,
        );
    }
    // Glowing translucent cyan glass cockpit dome atop the saucer!
    add_part(
        &mut root,
        &mesh_cache.sphere_16x8,
        &mats.glass_dome,
        Vector3::new(0.0, 0.28, 0.0),
        Vector3::ZERO,
        Vector3::new(1.06, 0.78, 1.06),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.crystal_cyan,
        Vector3::new(0.0, 0.26, 0.0),
        Vector3::ZERO,
        Vector3::new(0.56, 0.36, 0.56),
        false,
    );
    // Underside glowing tractor-beam emitter ring.
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.glow_mushroom_cyan,
        Vector3::new(0.0, -0.20, 0.0),
        Vector3::ZERO,
        Vector3::new(0.92, 0.18, 0.92),
        false,
    );
    root
}

/// Build one canonical bright blue/gold angled stunt bounce pad (grounded cleanly at `y = 0.0`,
/// outer diameter `2.10 m`, angled forward along `+Z`).
///
/// Reused identically by both `wardrobe.rs` (3D preview) and `gear_gizmos_pack3*.rs` (live world).
pub fn build_jump_pad_node(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("JumpPadGizmo");

    let d = JUMP_PAD_DIAMETER_M;
    let bh = JUMP_PAD_BASE_HEIGHT_M;
    // Heavy dark-steel octagonal base plinth resting strictly at y = 0.0..bh.
    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.steel_dark,
        Vector3::new(0.0, JUMP_PAD_BASE_CENTER_Y_M, 0.0),
        Vector3::ZERO,
        Vector3::new(d, bh, d),
        true,
    );
    // Gleaming gold perimeter bumper ring around the base.
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.gold,
        Vector3::new(0.0, bh, 0.0),
        Vector3::ZERO,
        Vector3::new(d * 0.96, 0.32, d * 0.96),
        false,
    );
    // 4 chrome pneumatic spring struts elevating the angled bounce deck.
    for (sx, sz, sh) in [
        (-0.56_f32, -0.56_f32, 0.18_f32),
        (0.56, -0.56, 0.18),
        (-0.56, 0.56, 0.36),
        (0.56, 0.56, 0.36),
    ] {
        add_part(
            &mut root,
            &mesh_cache.cyl_8,
            &mats.collar_silver,
            Vector3::new(sx, bh + sh * 0.5, sz),
            Vector3::ZERO,
            Vector3::new(0.14, sh, 0.14),
            false,
        );
    }
    // Bright royal-blue angled spring-bounce deck + glowing gold/cyan forward chevron arrows!
    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.trampoline_blue,
        Vector3::new(0.0, 0.34, 0.0),
        Vector3::new(JUMP_PAD_DECK_PITCH_RAD, 0.0, 0.0),
        Vector3::new(d * 0.86, 0.14, d * 0.86),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.crystal_cyan,
        Vector3::new(0.0, 0.41, 0.0),
        Vector3::new(JUMP_PAD_DECK_PITCH_RAD, 0.0, 0.0),
        Vector3::new(d * 0.72, 0.14, d * 0.72),
        false,
    );
    for side in [-1.0_f32, 1.0_f32] {
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.hoard_glow,
            Vector3::new(side * 0.22, 0.44, 0.08),
            Vector3::new(JUMP_PAD_DECK_PITCH_RAD, -side * 0.72, 0.0),
            Vector3::new(0.14, 0.04, 0.68),
            false,
        );
    }
    root
}

/// Build one canonical glossy colorful helium balloon with hanging string (string base cleanly at
/// `y = 0.0`, bulb centered at `y = 1.24 m`), cycling 5 party colors via `color_idx`.
///
/// Reused identically by both `wardrobe.rs` (3D preview) and `gear_gizmos_pack3*.rs` (live world).
pub fn build_helium_balloon_node(
    color_idx: usize,
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("HeliumBalloonGizmo");

    let balloon_mat = match color_idx % 5 {
        0 => &mats.cup_red,
        1 => &mats.skate_yellow,
        2 => &mats.trampoline_blue,
        3 => &mats.shopper_pink,
        _ => &mats.foliage_meadow,
    };
    let str_len = HELIUM_BALLOON_STRING_LEN_M;
    // Vertical white hanging string strictly anchored from y = 0.0..str_len.
    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.cup_white,
        Vector3::new(0.0, HELIUM_BALLOON_STRING_CENTER_Y_M, 0.0),
        Vector3::ZERO,
        Vector3::new(0.018, str_len, 0.018),
        false,
    );
    // Tiny rubber tied balloon knot at top of string.
    add_part(
        &mut root,
        &mesh_cache.cone_10,
        balloon_mat,
        Vector3::new(0.0, str_len + 0.03, 0.0),
        Vector3::ZERO,
        Vector3::new(0.085, 0.075, 0.085),
        false,
    );
    // Plump glossy oval party balloon bulb + bright cartoon specular glint!
    add_part(
        &mut root,
        &mesh_cache.sphere_16x8,
        balloon_mat,
        Vector3::new(0.0, HELIUM_BALLOON_BULB_Y_M, 0.0),
        Vector3::ZERO,
        Vector3::new(0.56, 0.66, 0.56),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.lamp_glow,
        Vector3::new(0.13, HELIUM_BALLOON_BULB_Y_M + 0.16, 0.16),
        Vector3::new(-0.35, 0.40, 0.0),
        Vector3::new(0.12, 0.085, 0.048),
        false,
    );
    root
}

/// Build one canonical chunky brown-red marinara meatball sphere with herb & sauce accents
/// (exact diameter `1.10 m`, centered cleanly at origin).
///
/// Reused identically by both `wardrobe.rs` (3D preview) and `gear_gizmos_pack3*.rs` (live world).
pub fn build_meatball_node(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("MeatballGizmo");

    let d = MEATBALL_GIZMO_DIAMETER_M;
    // Chunky browned meatball core sphere (`1.10 m` diameter centered at origin).
    add_part(
        &mut root,
        &mesh_cache.sphere_16x8,
        &mats.fur_brown,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::splat(d),
        true,
    );
    // Rustic meatball sear bumps, rich crimson marinara sauce splashes & green basil flecks!
    const GARNISH: [([f32; 3], [f32; 3], usize); 9] = [
        ([0.36, 0.24, 0.28], [0.34, 0.28, 0.30], 0),
        ([-0.38, -0.18, 0.30], [0.32, 0.32, 0.28], 1),
        ([0.12, 0.44, -0.24], [0.38, 0.24, 0.34], 1),
        ([-0.26, 0.32, 0.34], [0.28, 0.22, 0.26], 2),
        ([0.38, -0.28, -0.22], [0.34, 0.26, 0.32], 1),
        ([-0.14, -0.44, -0.26], [0.32, 0.24, 0.30], 0),
        ([0.04, 0.52, 0.14], [0.16, 0.06, 0.12], 3),
        ([-0.42, 0.16, -0.24], [0.15, 0.08, 0.13], 3),
        ([0.28, -0.06, 0.46], [0.14, 0.10, 0.09], 4),
    ];
    for (pos, sc, kind) in GARNISH {
        let (mesh, mat) = match kind {
            0 => (&mesh_cache.sphere_12x6, &mats.fur_dark),
            1 => (&mesh_cache.sphere_12x6, &mats.apple_red),
            2 => (&mesh_cache.sphere_12x6, &mats.red_barn),
            3 => (&mesh_cache.box_unit, &mats.foliage_meadow),
            _ => (&mesh_cache.sphere_12x6, &mats.pastel_yellow),
        };
        add_part(
            &mut root,
            mesh,
            mat,
            Vector3::new(pos[0], pos[1], pos[2]),
            Vector3::new(pos[2], pos[0], pos[1]),
            Vector3::new(sc[0], sc[1], sc[2]),
            false,
        );
    }
    root
}

/// Build one canonical gleaming red/white/blue/gold hero boomerang saucer disc (centered cleanly
/// at origin, lying in the `XZ` plane, outer diameter `1.04 m`).
///
/// Reused identically by both `wardrobe.rs` (3D preview) and `gear_gizmos_pack3*.rs` (live world).
pub fn build_boomerang_disc_node(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("BoomerangDiscGizmo");

    let d = BOOMERANG_DISC_DIAMETER_M;
    // Outer crimson metallic vibranium disc & beveled chrome rim.
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.jetpack_red,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::new(d, 0.085, d),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.mirror_chrome,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::new(d * 1.02, 0.30, d * 1.02),
        false,
    );
    // Concentric white, crimson, and royal-blue hero rings visible on both top & bottom faces!
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.porcelain_white,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::new(d * 0.74, 0.098, d * 0.74),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.cup_red,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::new(d * 0.56, 0.106, d * 0.56),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.trampoline_blue,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::new(d * 0.38, 0.116, d * 0.38),
        false,
    );
    // Gleaming central golden hero star crest piercing cleanly through both faces!
    for rot_y in [0.0_f32, FRAC_PI_4, FRAC_PI_2] {
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.gold,
            Vector3::ZERO,
            Vector3::new(0.0, rot_y, 0.0),
            Vector3::new(d * 0.27, 0.132, d * 0.075),
            false,
        );
    }
    root
}

/// Build one canonical tall bright orange/red wavy inflatable tube-man with waving arms & happy
/// face (grounded strictly at `y = 0.0`, rising to `y ≈ 3.20 m`, facing `+Z`).
///
/// Reused identically by both `wardrobe.rs` (3D preview) and `gear_gizmos_pack3*.rs` (live world).
pub fn build_tube_man_node(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("TubeManGizmo");

    let bh = TUBE_MAN_BASE_HEIGHT_M;
    // Heavy steel air-blower drum base resting strictly at y = 0.0..bh.
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.steel_dark,
        Vector3::new(0.0, TUBE_MAN_BASE_CENTER_Y_M, 0.0),
        Vector3::ZERO,
        Vector3::new(0.76, bh, 0.76),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.collar_silver,
        Vector3::new(0.0, bh, 0.0),
        Vector3::ZERO,
        Vector3::new(0.78, 0.22, 0.78),
        false,
    );
    // Tall wavy-S segmented bright-orange & red inflatable torso climbing to y ≈ 3.0 m!
    const SEGMENTS: [(f32, f32, f32, f32, usize); 5] = [
        (0.04, 0.62, 0.02, -0.10, 0),
        (0.12, 1.16, -0.02, -0.12, 1),
        (0.02, 1.70, 0.03, 0.14, 0),
        (-0.10, 2.24, 0.01, 0.10, 2),
        (-0.04, 2.74, 0.0, -0.06, 0),
    ];
    for (sx, sy, sz, roll, m_idx) in SEGMENTS {
        let seg_mat = match m_idx {
            0 => &mats.chicken_beak,
            1 => &mats.cup_red,
            _ => &mats.skate_yellow,
        };
        add_part(
            &mut root,
            &mesh_cache.cyl_12,
            seg_mat,
            Vector3::new(sx, sy, sz),
            Vector3::new(0.0, 0.0, roll),
            Vector3::new(0.56, 0.58, 0.56),
            true,
        );
    }
    // Two long wildly waving bright-orange/yellow noodle arms flaring out left & right!
    for (side, arm_y, tilt, wrist_tilt) in [
        (-1.0_f32, 2.22_f32, 0.95_f32, 0.45_f32),
        (1.0_f32, 2.30_f32, -1.18_f32, -0.62_f32),
    ] {
        add_part(
            &mut root,
            &mesh_cache.cyl_8,
            &mats.chicken_beak,
            Vector3::new(side * 0.58, arm_y, 0.02),
            Vector3::new(0.0, 0.0, tilt),
            Vector3::new(0.18, 0.88, 0.18),
            true,
        );
        add_part(
            &mut root,
            &mesh_cache.cyl_8,
            &mats.skate_yellow,
            Vector3::new(side * 1.10, arm_y + 0.34, 0.06),
            Vector3::new(0.18, 0.0, wrist_tilt),
            Vector3::new(0.15, 0.72, 0.15),
            false,
        );
    }
    // Joyful cartoon googly eyes & giant smiling mouth facing `+Z` + fluttering hair fringe!
    for side in [-0.12_f32, 0.12] {
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.eye_white,
            Vector3::new(-0.04 + side, 2.78, 0.26),
            Vector3::ZERO,
            Vector3::new(0.14, 0.16, 0.08),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.eye_black,
            Vector3::new(-0.04 + side, 2.78, 0.30),
            Vector3::ZERO,
            Vector3::splat(0.075),
            false,
        );
    }
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.cup_red,
        Vector3::new(-0.04, 2.54, 0.27),
        Vector3::ZERO,
        Vector3::new(0.26, 0.16, 0.08),
        false,
    );
    for i in 0..4 {
        let fx = -0.18 + i as f32 * 0.12;
        let hair_mat = if i % 2 == 0 {
            &mats.cup_red
        } else {
            &mats.skate_yellow
        };
        add_part(
            &mut root,
            &mesh_cache.cone_10,
            hair_mat,
            Vector3::new(-0.04 + fx, TUBE_MAN_TOTAL_HEIGHT_M - 0.12, 0.0),
            Vector3::new(0.0, 0.0, -fx * 0.8),
            Vector3::new(0.10, 0.26, 0.10),
            false,
        );
    }
    root
}

/// Build one canonical gold museum stanchion post with red velvet rope bar (grounded strictly at
/// `y = 0.0`, post height `1.08 m`, velvet rope spanning along `+X`).
///
/// Reused identically by both `wardrobe.rs` (3D preview) and `gear_gizmos_pack3*.rs` (live world).
pub fn build_stanchion_post_node(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("StanchionPostGizmo");

    let bh = STANCHION_BASE_HEIGHT_M;
    // Weighted stepped circular brass/gold stanchion base resting strictly at y = 0.0..bh.
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.brass_trim,
        Vector3::new(0.0, STANCHION_BASE_CENTER_Y_M, 0.0),
        Vector3::ZERO,
        Vector3::new(0.38, bh, 0.38),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.gold,
        Vector3::new(0.0, bh + 0.025, 0.0),
        Vector3::ZERO,
        Vector3::new(0.26, 0.05, 0.26),
        false,
    );
    // Sleek polished-gold upright museum post + rope attachment ring + crowning sphere finial.
    let post_h = STANCHION_POST_HEIGHT_M - bh - 0.12;
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.gold,
        Vector3::new(0.0, bh + post_h * 0.5, 0.0),
        Vector3::ZERO,
        Vector3::new(0.075, post_h, 0.075),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.brass_trim,
        Vector3::new(0.0, 0.90, 0.0),
        Vector3::ZERO,
        Vector3::new(0.145, 0.095, 0.145),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.gold,
        Vector3::new(0.0, STANCHION_POST_HEIGHT_M - 0.07, 0.0),
        Vector3::ZERO,
        Vector3::splat(0.14),
        true,
    );
    // Plush sagging crimson velvet VIP rope bar extending cleanly along `+X` with brass clasp!
    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.brass_trim,
        Vector3::new(0.11, 0.89, 0.0),
        Vector3::new(0.0, 0.0, FRAC_PI_2),
        Vector3::new(0.055, 0.12, 0.055),
        false,
    );
    const ROPE_SPAN_M: f32 = 1.40;
    for i in 0..5 {
        let u = (i as f32 + 0.5) / 5.0;
        let rx = 0.16 + u * ROPE_SPAN_M;
        let sag = (1.0 - (u * 2.0 - 1.0).powi(2)) * 0.22;
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.velvet_red,
            Vector3::new(rx, 0.88 - sag, 0.0),
            Vector3::ZERO,
            Vector3::new(0.36, 0.092, 0.092),
            true,
        );
    }
    root
}

/// Build one canonical aluminum tin pie pan piled high with fluffy white whipped cream & a red
/// cherry on top (grounded strictly at `y = 0.0`, outer diameter `0.68 m`).
///
/// Reused identically by both `wardrobe.rs` (3D preview) and `gear_gizmos_pack3*.rs` (live world).
pub fn build_custard_pie_node(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("CustardPieGizmo");

    let d = CUSTARD_PIE_DIAMETER_M;
    let th = CUSTARD_PIE_TIN_HEIGHT_M;
    // Aluminum tin pie pan grounded strictly at y = 0.0..th + scalloped silver lip.
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.collar_silver,
        Vector3::new(0.0, CUSTARD_PIE_TIN_CENTER_Y_M, 0.0),
        Vector3::ZERO,
        Vector3::new(d * 0.88, th, d * 0.88),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.mirror_chrome,
        Vector3::new(0.0, th, 0.0),
        Vector3::ZERO,
        Vector3::new(d, 0.14, d),
        false,
    );
    // Golden baked crust rim.
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.straw_hat,
        Vector3::new(0.0, th + 0.025, 0.0),
        Vector3::ZERO,
        Vector3::new(d * 0.86, 0.22, d * 0.86),
        false,
    );
    // Towering fluffy whipped-cream meringue mound with swirled dollops & glossy red cherry!
    add_part(
        &mut root,
        &mesh_cache.sphere_16x8,
        &mats.porcelain_white,
        Vector3::new(0.0, th + 0.10, 0.0),
        Vector3::ZERO,
        Vector3::new(d * 0.78, 0.30, d * 0.78),
        true,
    );
    for i in 0..6 {
        let ang = (i as f32 / 6.0) * TAU;
        let r = d * 0.28;
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.cup_white,
            Vector3::new(ang.sin() * r, th + 0.11, ang.cos() * r),
            Vector3::ZERO,
            Vector3::splat(0.18),
            false,
        );
    }
    add_part(
        &mut root,
        &mesh_cache.cone_10,
        &mats.porcelain_white,
        Vector3::new(0.0, th + 0.26, 0.0),
        Vector3::ZERO,
        Vector3::new(0.28, 0.18, 0.28),
        false,
    );
    // Shiny red maraschino cherry + tiny green stem crowning the pie!
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.apple_red,
        Vector3::new(0.0, th + 0.35, 0.0),
        Vector3::ZERO,
        Vector3::splat(0.13),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.foliage_meadow,
        Vector3::new(0.02, th + 0.43, 0.0),
        Vector3::new(0.0, 0.0, -0.35),
        Vector3::new(0.020, 0.095, 0.020),
        false,
    );
    root
}

/// Build one canonical flat wet grey concrete puddle disc with dark rim (grounded strictly at
/// `y = 0.0`, outer diameter `2.40 m`).
///
/// Reused identically by both `wardrobe.rs` (3D preview) and `gear_gizmos_pack3*.rs` (live world).
pub fn build_cement_puddle_node(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("CementPuddleGizmo");

    let d = CEMENT_PUDDLE_DIAMETER_M;
    let h = CEMENT_PUDDLE_HEIGHT_M;
    // Flat wet grey concrete center slab grounded strictly at y = 0.0..h.
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.sidewalk,
        Vector3::new(0.0, CEMENT_PUDDLE_CENTER_Y_M, 0.0),
        Vector3::ZERO,
        Vector3::new(d, h, d),
        false,
    );
    // Dark wet-slurry outer curb rim + organic side puddle lobes!
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.stone_dark,
        Vector3::new(0.0, h * 0.52, 0.0),
        Vector3::ZERO,
        Vector3::new(d * 1.02, h * 4.2, d * 1.02),
        false,
    );
    for (lx, lz, ld) in [
        (0.76_f32, 0.48_f32, 0.88_f32),
        (-0.82, 0.32, 0.78),
        (0.18, -0.84, 0.92),
    ] {
        add_part(
            &mut root,
            &mesh_cache.cyl_12,
            &mats.stone,
            Vector3::new(lx, h * 0.42, lz),
            Vector3::ZERO,
            Vector3::new(ld, h * 0.84, ld),
            false,
        );
    }
    // Glossy wet-cement surface ripple sheen & tiny pebble lumps.
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.steel,
        Vector3::new(-0.18, h + 0.004, 0.14),
        Vector3::ZERO,
        Vector3::new(d * 0.42, 0.010, d * 0.34),
        false,
    );
    for (px, pz) in [(-0.55_f32, -0.45_f32), (0.62, -0.18), (0.12, 0.64)] {
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.asphalt,
            Vector3::new(px, h * 0.85, pz),
            Vector3::ZERO,
            Vector3::new(0.16, 0.06, 0.14),
            false,
        );
    }
    root
}

/// Build one canonical glowing translucent cyan Tron light-ribbon wall segment
/// (exact `2.20 × 1.60 × 0.18 m`, grounded strictly at `y = 0.0`).
///
/// Reused identically by both `wardrobe.rs` (3D preview) and `gear_gizmos_pack3*.rs` (live world).
pub fn build_light_wall_segment_node(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("LightWallSegmentGizmo");

    let [w, h, t] = LIGHT_WALL_SEGMENT_SIZE_M;
    // Translucent cyan hard-light ribbon core panel grounded strictly at y = 0.0..h.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.glass_dome,
        Vector3::new(0.0, h * 0.5, 0.0),
        Vector3::ZERO,
        Vector3::new(w - 0.08, h - 0.08, t * 0.48),
        false,
    );
    // Grounded dark-steel emitter base rail resting strictly at y = 0.0..0.09 m.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.steel_dark,
        Vector3::new(0.0, LIGHT_WALL_BASE_CENTER_Y_M, 0.0),
        Vector3::ZERO,
        Vector3::new(w, LIGHT_WALL_BASE_HEIGHT_M, t),
        true,
    );
    // Blazing electric-cyan top & lower energy perimeter rails (`y = h - 0.045` and `y = 0.12`).
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.crystal_cyan,
        Vector3::new(0.0, h - 0.045, 0.0),
        Vector3::ZERO,
        Vector3::new(w, 0.09, t),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.crystal_cyan,
        Vector3::new(0.0, 0.12, 0.0),
        Vector3::ZERO,
        Vector3::new(w, 0.06, t * 0.90),
        false,
    );
    // Glowing vertical end-cap energy posts framing the `2.20 m` span.
    for sx in [-w * 0.5 + 0.045, w * 0.5 - 0.045] {
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.glow_mushroom_cyan,
            Vector3::new(sx, h * 0.5, 0.0),
            Vector3::ZERO,
            Vector3::new(0.09, h, t * 0.96),
            false,
        );
    }
    // Horizontal glowing synthwave data-grid scan stripes across the translucent ribbon!
    for sy in [h * 0.36, h * 0.68] {
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.crystal_cyan,
            Vector3::new(0.0, sy, 0.0),
            Vector3::ZERO,
            Vector3::new(w - 0.14, 0.042, t * 0.72),
            false,
        );
    }
    root
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::gear::abilities_pack3::{
        ABILITY_HARD_LIGHT_WALL_HEIGHT_M, ABILITY_JUMP_PAD_RADIUS_M, ABILITY_MEATBALL_RADIUS_M,
        ABILITY_VELVET_ROPE_WIDTH_M,
    };
    use crate::world::mesh_batch::transform_point_yxz;

    #[test]
    fn pack3_gizmo_dimensions_and_grounding_invariants_hold() {
        // 1. Meatball exact 1.1 m diameter matching gameplay rolling boulder scale.
        assert!((MEATBALL_GIZMO_DIAMETER_M - 1.10).abs() < 1e-5);
        assert!(
            (MEATBALL_GIZMO_DIAMETER_M - ABILITY_MEATBALL_RADIUS_M * 2.0).abs() <= 0.15,
            "meatball visual diameter should closely match gameplay collision radius"
        );

        // 2. Tron light-wall segment exact 2.2 x 1.6 x 0.18 m outer bounds, grounded at y = 0.0.
        assert!((LIGHT_WALL_SEGMENT_SIZE_M[0] - 2.20).abs() < 1e-5);
        assert!((LIGHT_WALL_SEGMENT_SIZE_M[1] - 1.60).abs() < 1e-5);
        assert!((LIGHT_WALL_SEGMENT_SIZE_M[2] - 0.18).abs() < 1e-5);
        assert!(LIGHT_WALL_SEGMENT_SIZE_M[1] >= ABILITY_HARD_LIGHT_WALL_HEIGHT_M);
        let wall_base_bottom_y = LIGHT_WALL_BASE_CENTER_Y_M - LIGHT_WALL_BASE_HEIGHT_M * 0.5;
        assert!(
            wall_base_bottom_y.abs() < 1e-5,
            "light wall base bottom y={wall_base_bottom_y} must sit on y=0.0"
        );

        // 3. Jump pad grounded strictly at y = 0.0 and angled upward along +Z.
        assert!(
            JUMP_PAD_DIAMETER_M > 1.5 && JUMP_PAD_DIAMETER_M <= ABILITY_JUMP_PAD_RADIUS_M * 2.0
        );
        let pad_base_bottom_y = JUMP_PAD_BASE_CENTER_Y_M - JUMP_PAD_BASE_HEIGHT_M * 0.5;
        assert!(
            pad_base_bottom_y.abs() < 1e-5,
            "jump pad bottom y={pad_base_bottom_y} must sit on y=0.0"
        );
        let back_lip = transform_point_yxz(
            [0.0, 0.34, 0.0],
            [JUMP_PAD_DECK_PITCH_RAD, 0.0, 0.0],
            [0.0, 0.07, -0.5],
        );
        let front_lip = transform_point_yxz(
            [0.0, 0.34, 0.0],
            [JUMP_PAD_DECK_PITCH_RAD, 0.0, 0.0],
            [0.0, 0.07, 0.5],
        );
        assert!(
            front_lip[1] > back_lip[1] + 0.10,
            "jump pad deck should angle upward toward +Z (front_y={}, back_y={})",
            front_lip[1],
            back_lip[1]
        );

        // 4. Helium balloon string base anchored cleanly at y = 0.0 beneath the floating bulb.
        let string_bottom_y = HELIUM_BALLOON_STRING_CENTER_Y_M - HELIUM_BALLOON_STRING_LEN_M * 0.5;
        assert!(
            string_bottom_y.abs() < 1e-5,
            "helium string bottom y={string_bottom_y} must sit on y=0.0"
        );
        assert!(HELIUM_BALLOON_BULB_Y_M - 0.33 >= HELIUM_BALLOON_STRING_LEN_M);

        // 5. Tube man, stanchion post, custard pie, and cement puddle all ground strictly at y = 0.0.
        let grounded_pairs: [(&str, f32, f32); 4] = [
            ("tube_man", TUBE_MAN_BASE_CENTER_Y_M, TUBE_MAN_BASE_HEIGHT_M),
            (
                "stanchion_post",
                STANCHION_BASE_CENTER_Y_M,
                STANCHION_BASE_HEIGHT_M,
            ),
            (
                "custard_pie",
                CUSTARD_PIE_TIN_CENTER_Y_M,
                CUSTARD_PIE_TIN_HEIGHT_M,
            ),
            (
                "cement_puddle",
                CEMENT_PUDDLE_CENTER_Y_M,
                CEMENT_PUDDLE_HEIGHT_M,
            ),
        ];
        for (name, center_y, height_m) in grounded_pairs {
            let bottom_y = center_y - height_m * 0.5;
            assert!(
                bottom_y.abs() < 1e-5,
                "{name} bottom y={bottom_y} must sit strictly at y=0.0"
            );
        }
        assert!(TUBE_MAN_TOTAL_HEIGHT_M >= 3.0);
        assert!(STANCHION_POST_HEIGHT_M > 0.90 && ABILITY_VELVET_ROPE_WIDTH_M > 2.0);
        assert!(CUSTARD_PIE_DIAMETER_M > 0.40);
        assert!(CEMENT_PUDDLE_DIAMETER_M > 1.80);

        // 6. Centered gizmos (UFO saucer & boomerang disc) have strictly positive diameters.
        assert!(UFO_SAUCER_DIAMETER_M >= 2.0);
        assert!(BOOMERANG_DISC_DIAMETER_M >= 0.80);
    }
}
