//! Low-poly 3D wearable attachment builders, canonical Splatien octopus mesh builder, and
//! [`GearVisualSet`] manager (GDExtension bridge).
//!
//! Every attachment mesh and material is sourced exclusively from [`MeshCache`] and [`MaterialPalette`]
//! (zero inline `StandardMaterial3D` or procedural `*Mesh` allocations). All 150 wearables (30 per
//! slot across Pack 1, [`super::visuals_pack2`], [`super::visuals_pack3a`],
//! [`super::visuals_pack3b`], [`super::visuals_pack4a`], and [`super::visuals_pack4b`]) are
//! instantiated lazily per equipped [`GearSlot`] so at most 5 wearables are ever parented to a
//! `FerretRig`'s `BoneAttachment3D` sockets simultaneously, eliminating ~1,877 idle nodes per rig
//! while preserving zero-orphan cleanup.

use crate::player::ferret::rig::FerretRig;
use crate::player::gear::catalog::{GearKind, GearLoadout, GearSlot};
use crate::player::gear::visuals_pack2::{
    build_bubble_wand_ring_node, build_checkout_scanner_node, build_clown_shoe_node,
    build_cryo_breath_mask_node, build_ferretzilla_hood_node, build_holo_hamster_pack_parts,
    build_katamari_cone_parts, build_mach_sneaker_node, build_mass_scrambler_monocle_parts,
    build_mime_beret_node, build_mjolnir_hammer_node, build_psi_crane_visor_parts,
    build_red_dot_specs_node, build_roomba_paw_parts, build_shoelace_sneaker_node,
    build_snap_brick_slipper_node, build_tectonic_greave_node, build_vending_machine_pack_node,
    build_whoopee_cushion_pack_parts, build_wormhole_wand_parts,
};
use crate::player::gear::visuals_pack3a::{
    build_bedsheet_ghost_mask_node, build_beehive_wig_parts, build_conductor_cap_node,
    build_elastic_noodle_rig_node, build_frog_tongue_snout_parts, build_hoa_reading_glasses_node,
    build_jump_pad_dispenser_node, build_nano_noodle_helmet_parts, build_party_kazoo_mask_parts,
    build_phase_shift_visor_parts, build_pinata_sombrero_node, build_pocket_void_pack_parts,
    build_popcorn_kettle_pack_parts, build_quantum_swap_shades_node,
    build_recall_loop_thruster_parts, build_ring_light_shades_node, build_rooster_crown_node,
    build_shadow_dook_headband_node, build_snooze_sleep_mask_node, build_spaghetti_mustache_node,
    build_tesla_static_helmet_parts, build_tinfoil_hat_node, build_traffic_warden_cap_node,
    build_watermelon_smile_node, build_wifi_router_crown_parts,
};
use crate::player::gear::visuals_pack3b::{
    build_boomerang_disc_hand_parts, build_bubble_wrap_cape_node, build_custard_pie_platter_node,
    build_dad_bbq_tongs_parts, build_dad_socks_sandals_node, build_digging_paw_node,
    build_endless_receipt_parts, build_espresso_iv_pack_node, build_giant_foam_finger_node,
    build_hard_light_paw_node, build_helium_balloon_bunch_parts, build_horizon_flipper_paw_node,
    build_hyper_winch_coupler_parts, build_jack_in_box_clog_node, build_karaoke_mic_parts,
    build_mag_cling_walker_node, build_rubber_chicken_node, build_shark_chomp_slipper_node,
    build_sock_thief_cape_node, build_tax_audit_briefcase_node, build_tube_man_pack_parts,
    build_velvet_rope_belt_node, build_waffle_iron_stomper_node, build_wet_cement_boot_node,
    build_zero_friction_bootie_node,
};
use crate::player::gear::visuals_pack4a::{
    build_arc_welder_mask_parts, build_auctioneer_monocle_parts, build_chopper_beanie_parts,
    build_chrome_toaster_pack_parts, build_cinema_3d_glasses_node, build_conveyor_belt_pack_parts,
    build_cuckoo_clock_helm_parts, build_domino_top_hat_node, build_hypno_parade_specs_parts,
    build_juggler_jester_cap_parts, build_kaleidoscope_goggles_parts,
    build_mole_miner_helmet_parts, build_opera_sniper_glasses_node,
    build_orbital_dish_beanie_parts, build_periscope_visor_parts, build_pinball_bumper_crown_parts,
    build_puppeteer_beret_parts, build_seesaw_plank_pack_parts, build_stormcloud_beanie_parts,
    build_stunt_kite_pack_parts, build_suds_foam_beard_parts, build_thermal_lock_nvgs_parts,
    build_volcano_tiki_crown_parts, build_xray_blueprint_specs_node,
    build_zipline_spool_pack_parts,
};
use crate::player::gear::visuals_pack4b::{
    build_alpine_cheese_wheel_parts, build_angler_fishing_rod_parts,
    build_bouncy_castle_pack_parts, build_boxing_glove_trap_parts, build_bubble_elevator_boot_node,
    build_cartoon_paint_roller_parts, build_chaos_snowglobe_parts, build_circus_stilt_paw_parts,
    build_coaster_loop_skate_node, build_comet_yoyo_parts, build_hot_potato_bomb_pack_parts,
    build_ice_rink_blade_node, build_maestro_baton_parts, build_meteor_crater_boot_node,
    build_paintball_sentry_pack_parts, build_party_drone_remote_parts,
    build_pinball_flipper_shoe_node, build_quicksand_sandal_node, build_rail_cannon_pack_parts,
    build_stunt_ramp_pack_node, build_suction_octo_paw_node, build_tap_dance_oxford_node,
    build_titan_slingshot_parts, build_velcro_stack_sock_node, build_wrecking_ball_crane_parts,
};
use crate::world::materials::MaterialPalette;
use crate::world::mesh_cache::MeshCache;
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::{ArrayMesh, MeshInstance3D, Node3D, StandardMaterial3D};
use godot::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const LADLE_HANDLE_POS: [f32; 3] = [0.0, -0.13, 0.42];
const LADLE_HANDLE_ROT_X_RAD: f32 = FRAC_PI_2 + 0.2213;
const LADLE_HANDLE_LEN_M: f32 = 0.82;
const LADLE_HANDLE_DIAMETER_M: f32 = 0.04;
const LADLE_BOWL_POS: [f32; 3] = [0.0, -0.22, 0.86];
const LADLE_BOWL_SCALE: [f32; 3] = [0.30, 0.16, 0.30];

const BACK_SOCKET_REST_ROT_RAD: Vector3 = Vector3::new(-0.32, 0.0, 0.0);

pub(super) fn add_part(
    parent: &mut Gd<Node3D>,
    mesh: &Gd<ArrayMesh>,
    mat: &Gd<StandardMaterial3D>,
    pos: Vector3,
    rot: Vector3,
    scale: Vector3,
    cast_shadow: bool,
) -> Gd<MeshInstance3D> {
    let mut mi = MeshInstance3D::new_alloc();
    mi.set_mesh(mesh);
    mi.set_material_override(mat);
    mi.set_position(pos);
    mi.set_rotation(rot);
    mi.set_scale(scale);
    if !cast_shadow {
        mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    }
    parent.add_child(&mi);
    mi
}

// ---------------------------------------------------------------------------
// Canonical Cute Alien Octopus (Splatien) Mesh Builder
// ---------------------------------------------------------------------------

/// Build one canonical cute neon-magenta/teal sticky alien octopus (`Splatien`) node using ONLY
/// shared [`MeshCache`] primitives and [`MaterialPalette`] materials.
///
/// Reused identically by both `wardrobe.rs` (Live 3D Ability Preview) and `gear_actions.rs`
/// (live world sticky Splatien pool) so preview and gameplay share one single source of truth.
pub fn build_splatien_octopus_node(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("SplatienOctopus");

    // Plump neon-magenta/pink alien dome head.
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.shopper_pink,
        Vector3::new(0.0, 0.085, 0.0),
        Vector3::ZERO,
        Vector3::new(0.22, 0.19, 0.22),
        true,
    );
    // Cute teal alien forehead crest + glowing bobble antenna.
    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.shopper_teal,
        Vector3::new(0.0, 0.18, -0.01),
        Vector3::new(-0.18, 0.0, 0.0),
        Vector3::new(0.028, 0.08, 0.028),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.crystal_cyan,
        Vector3::new(0.0, 0.225, -0.02),
        Vector3::ZERO,
        Vector3::new(0.068, 0.068, 0.068),
        false,
    );
    // Big adorable glossy cartoon eyes facing +Z + tiny highlights + rosy cheeks.
    for side in [-1.0_f32, 1.0_f32] {
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.eye_white,
            Vector3::new(side * 0.052, 0.10, 0.088),
            Vector3::ZERO,
            Vector3::new(0.072, 0.078, 0.044),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.eye_black,
            Vector3::new(side * 0.050, 0.098, 0.106),
            Vector3::ZERO,
            Vector3::new(0.044, 0.048, 0.026),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.cup_white,
            Vector3::new(side * 0.042, 0.112, 0.118),
            Vector3::ZERO,
            Vector3::new(0.017, 0.017, 0.012),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.pink_nose,
            Vector3::new(side * 0.076, 0.068, 0.080),
            Vector3::ZERO,
            Vector3::new(0.032, 0.020, 0.018),
            false,
        );
    }
    // 6 wiggly curled alien tentacles splayed outward-downward with glowing cyan suction tips.
    for i in 0..6 {
        let ang = (i as f32 / 6.0) * TAU + 0.25;
        let sx = ang.sin();
        let cz = ang.cos();
        let tentacle_mat = if i % 2 == 0 {
            &mats.shopper_pink
        } else {
            &mats.musician_purple
        };
        add_part(
            &mut root,
            &mesh_cache.cyl_8,
            tentacle_mat,
            Vector3::new(sx * 0.105, 0.012, cz * 0.105),
            Vector3::new(cz * 0.92, 0.0, -sx * 0.92),
            Vector3::new(0.048, 0.145, 0.048),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.crystal_cyan,
            Vector3::new(sx * 0.155, -0.025, cz * 0.155),
            Vector3::ZERO,
            Vector3::new(0.044, 0.032, 0.044),
            false,
        );
    }
    root
}

// ---------------------------------------------------------------------------
// Head Slot Builders (8)
// ---------------------------------------------------------------------------

/// Build an inverted Red Solo Cup hat node using shared low-poly meshes and `MaterialPalette`.
fn build_red_solo_cup_node(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearRedSoloCup");

    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.cup_red,
        Vector3::new(0.0, 0.14, 0.0),
        Vector3::ZERO,
        Vector3::new(0.28, 0.28, 0.28),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.cup_white,
        Vector3::new(0.0, 0.015, 0.0),
        Vector3::ZERO,
        Vector3::new(0.34, 0.18, 0.34),
        false,
    );
    root.set_rotation(Vector3::new(-0.18, 0.0, 0.16));
    root
}

/// Build the yellow Hard Hat head attachment using shared meshes and `MaterialPalette`.
fn build_hard_hat_node(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearHardHat");

    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.hard_hat_yellow,
        Vector3::new(0.0, 0.08, 0.0),
        Vector3::ZERO,
        Vector3::new(0.34, 0.22, 0.34),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.hard_hat_yellow,
        Vector3::new(0.0, 0.01, 0.02),
        Vector3::ZERO,
        Vector3::new(0.44, 0.025, 0.44),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.hard_hat_yellow,
        Vector3::new(0.0, 0.175, 0.0),
        Vector3::ZERO,
        Vector3::new(0.055, 0.055, 0.28),
        false,
    );
    root
}

/// Build the transparent Space Helmet attachment (glass dome does not cast shadows).
fn build_space_helmet_node(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearSpaceHelmet");

    add_part(
        &mut root,
        &mesh_cache.sphere_16x8,
        &mats.space_glass,
        Vector3::new(0.0, -0.02, 0.02),
        Vector3::ZERO,
        Vector3::new(0.50, 0.50, 0.50),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.collar_silver,
        Vector3::new(0.0, -0.18, 0.0),
        Vector3::ZERO,
        Vector3::new(0.42, 0.30, 0.42),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.collar_silver,
        Vector3::new(0.16, 0.18, -0.04),
        Vector3::new(0.0, 0.0, -0.22),
        Vector3::new(0.025, 0.18, 0.025),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.crystal_cyan,
        Vector3::new(0.18, 0.27, -0.04),
        Vector3::ZERO,
        Vector3::new(0.06, 0.06, 0.06),
        false,
    );
    root
}

/// Build the Captain Hat head attachment (shadows disabled on tiny badge).
fn build_captain_hat_node(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearCaptainHat");

    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.cup_white,
        Vector3::new(0.0, 0.08, 0.0),
        Vector3::ZERO,
        Vector3::new(0.38, 0.12, 0.38),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.captain_navy,
        Vector3::new(0.0, 0.025, 0.0),
        Vector3::ZERO,
        Vector3::new(0.35, 0.045, 0.35),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.captain_navy,
        Vector3::new(0.0, 0.015, 0.15),
        Vector3::ZERO,
        Vector3::new(0.26, 0.025, 0.18),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.gold,
        Vector3::new(0.0, 0.09, 0.18),
        Vector3::ZERO,
        Vector3::new(0.07, 0.07, 0.07),
        false,
    );
    root
}

/// Build the tall pointy purple Wizard Hat with gold band and glowing arcane star.
fn build_wizard_hat_node(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearWizardHat");

    // Wide floppy brim.
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.musician_purple,
        Vector3::new(0.0, 0.015, 0.0),
        Vector3::ZERO,
        Vector3::new(0.56, 0.03, 0.56),
        true,
    );
    // Gold ribbon band.
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.gold,
        Vector3::new(0.0, 0.05, 0.0),
        Vector3::ZERO,
        Vector3::new(0.36, 0.18, 0.36),
        false,
    );
    // Lower cone spire.
    add_part(
        &mut root,
        &mesh_cache.cone_10,
        &mats.musician_purple,
        Vector3::new(0.0, 0.24, -0.02),
        Vector3::new(-0.16, 0.0, 0.08),
        Vector3::new(0.32, 0.44, 0.32),
        true,
    );
    // Crooked pointy tip.
    add_part(
        &mut root,
        &mesh_cache.cone_10,
        &mats.musician_purple,
        Vector3::new(-0.04, 0.46, -0.10),
        Vector3::new(-0.55, 0.0, 0.25),
        Vector3::new(0.14, 0.22, 0.14),
        true,
    );
    // Glowing golden star orb at tip & front buckle.
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.hoard_glow,
        Vector3::new(-0.08, 0.53, -0.18),
        Vector3::ZERO,
        Vector3::new(0.075, 0.075, 0.075),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.hoard_glow,
        Vector3::new(0.0, 0.11, 0.15),
        Vector3::ZERO,
        Vector3::new(0.06, 0.06, 0.06),
        false,
    );
    root
}

/// Build the royal golden Crown of Chaos with 5 spikes, velvet cushion, and gems.
fn build_crown_of_chaos_node(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearCrownOfChaos");

    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.gold,
        Vector3::new(0.0, 0.035, 0.0),
        Vector3::ZERO,
        Vector3::new(0.34, 0.26, 0.34),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.velvet_red,
        Vector3::new(0.0, 0.065, 0.0),
        Vector3::ZERO,
        Vector3::new(0.24, 0.14, 0.24),
        false,
    );
    for i in 0..5 {
        let ang = (i as f32 / 5.0) * (PI * 2.0);
        let r = 0.135;
        let x = ang.sin() * r;
        let z = ang.cos() * r;
        let height = if i == 0 { 0.18 } else { 0.13 };
        add_part(
            &mut root,
            &mesh_cache.cone_10,
            &mats.gold,
            Vector3::new(x, 0.06 + height * 0.5, z),
            Vector3::ZERO,
            Vector3::new(0.075, height, 0.075),
            true,
        );
        let gem_mat = if i % 2 == 0 {
            &mats.apple_red
        } else {
            &mats.crystal_cyan
        };
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            gem_mat,
            Vector3::new(x * 1.12, 0.065, z * 1.12),
            Vector3::ZERO,
            Vector3::new(0.045, 0.045, 0.045),
            false,
        );
    }
    root
}

/// Build the voluminous funky Disco Afro returning `(root, disco_ball_pivot)`.
fn build_disco_afro_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearDiscoAfro");

    // Golden disco headband around the crown.
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.gold,
        Vector3::new(0.0, 0.025, 0.0),
        Vector3::ZERO,
        Vector3::new(0.36, 0.18, 0.36),
        false,
    );
    // Big multi-lobed voluminous afro curls.
    let puffs: [([f32; 3], f32, usize); 7] = [
        ([0.0, 0.18, -0.01], 0.34, 0),
        ([-0.14, 0.15, 0.02], 0.24, 1),
        ([0.14, 0.15, 0.02], 0.24, 1),
        ([0.0, 0.16, -0.14], 0.25, 0),
        ([0.0, 0.15, 0.12], 0.22, 2),
        ([-0.10, 0.25, -0.08], 0.21, 2),
        ([0.10, 0.25, -0.08], 0.21, 0),
    ];
    for (pos, s, m_idx) in puffs {
        let mat = match m_idx {
            0 => &mats.musician_purple,
            1 => &mats.fur_dark,
            _ => &mats.shopper_pink,
        };
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            mat,
            Vector3::new(pos[0], pos[1], pos[2]),
            Vector3::ZERO,
            Vector3::splat(s),
            true,
        );
    }
    // Jaunty chrome pick holding a miniature spinning disco mirror ball!
    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.collar_silver,
        Vector3::new(0.16, 0.30, 0.02),
        Vector3::new(0.0, 0.0, -0.45),
        Vector3::new(0.024, 0.16, 0.024),
        false,
    );
    let mut disco_ball = Node3D::new_alloc();
    disco_ball.set_name("DiscoMirrorBall");
    disco_ball.set_position(Vector3::new(0.21, 0.38, 0.02));
    add_part(
        &mut disco_ball,
        &mesh_cache.sphere_12x6,
        &mats.mirror_chrome,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::splat(0.13),
        false,
    );
    for i in 0..4 {
        let ang = (i as f32 / 4.0) * TAU;
        let facet_mat = if i % 2 == 0 {
            &mats.crystal_cyan
        } else {
            &mats.hoard_glow
        };
        add_part(
            &mut disco_ball,
            &mesh_cache.box_unit,
            facet_mat,
            Vector3::new(ang.sin() * 0.062, 0.0, ang.cos() * 0.062),
            Vector3::new(0.0, ang, 0.0),
            Vector3::new(0.036, 0.036, 0.024),
            false,
        );
    }
    root.add_child(&disco_ball);
    (root, disco_ball)
}

/// Build the glossy cobalt Bowling Helmet returning `(root, rolling_shell_pivot)`.
fn build_bowling_helmet_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearBowlingHelmet");

    let mut shell = Node3D::new_alloc();
    shell.set_name("BowlingShellPivot");
    shell.set_position(Vector3::new(0.0, 0.12, 0.0));
    // Polished 16-pound cobalt bowling ball dome.
    add_part(
        &mut shell,
        &mesh_cache.sphere_16x8,
        &mats.trampoline_blue,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::new(0.42, 0.36, 0.42),
        true,
    );
    // Bold golden center bowling stripe ring.
    add_part(
        &mut shell,
        &mesh_cache.torus_12x6,
        &mats.gold,
        Vector3::ZERO,
        Vector3::new(0.0, 0.0, FRAC_PI_2),
        Vector3::new(0.40, 0.12, 0.40),
        false,
    );
    // Iconic 3 dark finger grip holes arranged in a triangle on the front-top brow.
    let holes: [[f32; 3]; 3] = [
        [-0.055, 0.075, 0.165],
        [0.055, 0.075, 0.165],
        [0.0, -0.015, 0.190],
    ];
    for h in holes {
        add_part(
            &mut shell,
            &mesh_cache.cyl_8,
            &mats.eye_black,
            Vector3::new(h[0], h[1], h[2]),
            Vector3::new(FRAC_PI_2 - 0.32, 0.0, 0.0),
            Vector3::new(0.054, 0.045, 0.054),
            false,
        );
    }
    root.add_child(&shell);
    (root, shell)
}

// ---------------------------------------------------------------------------
// Face Slot Builders (5) — attached to `rig.face_socket`
// ---------------------------------------------------------------------------

/// Build the sleek sci-fi ruby Laser Visor wrapping cleanly across the eyes.
fn build_laser_visor_node(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearLaserVisor");

    // Dark metallic visor chassis.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.steel_dark,
        Vector3::new(0.0, 0.004, 0.002),
        Vector3::ZERO,
        Vector3::new(0.205, 0.078, 0.052),
        true,
    );
    // Glowing ruby optic lens bar.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.jetpack_red,
        Vector3::new(0.0, 0.004, 0.022),
        Vector3::ZERO,
        Vector3::new(0.185, 0.042, 0.022),
        false,
    );
    // Bright emitter dots & side temple arms.
    for side in [-1.0_f32, 1.0_f32] {
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.hoard_glow,
            Vector3::new(side * 0.056, 0.004, 0.034),
            Vector3::ZERO,
            Vector3::new(0.028, 0.028, 0.018),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.collar_silver,
            Vector3::new(side * 0.102, 0.002, -0.056),
            Vector3::ZERO,
            Vector3::new(0.018, 0.032, 0.13),
            false,
        );
    }
    root
}

/// Build comically oversized Googly Glasses returning `(root, [left_pupil, right_pupil])`.
fn build_googly_glasses_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, [Gd<Node3D>; 2]) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearGooglyGlasses");

    // Nose bridge.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.steel_dark,
        Vector3::new(0.0, 0.006, 0.008),
        Vector3::ZERO,
        Vector3::new(0.05, 0.018, 0.018),
        false,
    );

    let mut pupils: Vec<Gd<Node3D>> = Vec::with_capacity(2);
    for side in [1.0_f32, -1.0_f32] {
        let ex = side * 0.058;
        // Black spectacle frame torus stood upright facing +Z.
        add_part(
            &mut root,
            &mesh_cache.torus_12x6,
            &mats.steel_dark,
            Vector3::new(ex, 0.004, 0.012),
            Vector3::new(FRAC_PI_2, 0.0, 0.0),
            Vector3::new(0.11, 0.09, 0.11),
            false,
        );
        // Oversized white dome sclera.
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.eye_white,
            Vector3::new(ex, 0.004, 0.016),
            Vector3::ZERO,
            Vector3::new(0.088, 0.088, 0.044),
            false,
        );
        // Animated sliding black pupil node.
        let mut pupil_pivot = Node3D::new_alloc();
        pupil_pivot.set_name(if side > 0.0 {
            "GooglyPupilL"
        } else {
            "GooglyPupilR"
        });
        pupil_pivot.set_position(Vector3::new(ex, 0.004, 0.036));
        add_part(
            &mut pupil_pivot,
            &mesh_cache.sphere_12x6,
            &mats.eye_black,
            Vector3::ZERO,
            Vector3::ZERO,
            Vector3::new(0.046, 0.046, 0.022),
            false,
        );
        root.add_child(&pupil_pivot);
        pupils.push(pupil_pivot);

        // Side temple arm reaching back toward ears.
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.steel_dark,
            Vector3::new(side * 0.105, 0.004, -0.055),
            Vector3::ZERO,
            Vector3::new(0.014, 0.018, 0.13),
            false,
        );
    }

    let pair = [pupils[0].clone(), pupils[1].clone()];
    (root, pair)
}

/// Build the cyan Dive Goggles & Yellow Snorkel Tube face attachment.
fn build_snorkel_mask_node(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearSnorkelMask");

    // Yellow rubber gasket frame.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.skate_yellow,
        Vector3::new(0.0, 0.004, 0.008),
        Vector3::ZERO,
        Vector3::new(0.21, 0.105, 0.052),
        true,
    );
    // Translucent cyan dive glass lens.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.glass_cyan,
        Vector3::new(0.0, 0.006, 0.032),
        Vector3::ZERO,
        Vector3::new(0.18, 0.075, 0.018),
        false,
    );
    // Side head strap.
    for side in [-1.0_f32, 1.0_f32] {
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.captain_navy,
            Vector3::new(side * 0.104, 0.004, -0.068),
            Vector3::ZERO,
            Vector3::new(0.016, 0.032, 0.15),
            false,
        );
    }
    // Snorkel mouthpiece elbow + vertical yellow breathing tube on left (+X) side.
    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.skate_yellow,
        Vector3::new(0.095, -0.055, 0.010),
        Vector3::new(0.0, 0.0, FRAC_PI_2),
        Vector3::new(0.032, 0.095, 0.032),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.skate_yellow,
        Vector3::new(0.138, 0.085, -0.015),
        Vector3::new(-0.18, 0.0, 0.0),
        Vector3::new(0.034, 0.30, 0.034),
        true,
    );
    // Bright orange hi-vis splash guard tip.
    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.chicken_beak,
        Vector3::new(0.138, 0.245, -0.042),
        Vector3::new(-0.18, 0.0, 0.0),
        Vector3::new(0.044, 0.055, 0.044),
        false,
    );
    root
}

/// Build the steampunk cyan Chrono Goggles returning `(root, clockwork_dial_pivot)`.
fn build_chrono_goggles_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearChronoGoggles");

    // Brass nose bridge.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.brass_trim,
        Vector3::new(0.0, 0.008, 0.010),
        Vector3::ZERO,
        Vector3::new(0.055, 0.022, 0.024),
        false,
    );
    for side in [-1.0_f32, 1.0_f32] {
        let ex = side * 0.058;
        // Polished brass goggle barrel & rim.
        add_part(
            &mut root,
            &mesh_cache.torus_12x6,
            &mats.gold,
            Vector3::new(ex, 0.006, 0.016),
            Vector3::new(FRAC_PI_2, 0.0, 0.0),
            Vector3::new(0.112, 0.115, 0.112),
            true,
        );
        // Glowing cyan chrono-quartz lens dome.
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.crystal_cyan,
            Vector3::new(ex, 0.006, 0.024),
            Vector3::ZERO,
            Vector3::new(0.082, 0.082, 0.036),
            false,
        );
        // Dark brown leather head strap.
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.wood_dark,
            Vector3::new(side * 0.104, 0.004, -0.062),
            Vector3::ZERO,
            Vector3::new(0.018, 0.036, 0.14),
            false,
        );
    }
    // Spinning clockwork dial on left (+X) temple!
    let mut dial = Node3D::new_alloc();
    dial.set_name("ChronoGearDial");
    dial.set_position(Vector3::new(0.118, 0.008, 0.010));
    add_part(
        &mut dial,
        &mesh_cache.torus_12x6,
        &mats.gold,
        Vector3::ZERO,
        Vector3::new(0.0, 0.0, FRAC_PI_2),
        Vector3::new(0.082, 0.065, 0.082),
        false,
    );
    add_part(
        &mut dial,
        &mesh_cache.box_unit,
        &mats.hoard_glow,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::new(0.024, 0.085, 0.018),
        false,
    );
    root.add_child(&dial);
    (root, dial)
}

/// Build the asymmetric mad-scientist emerald Shrink Ray Goggles face attachment.
fn build_shrink_ray_goggles_node(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearShrinkRayGoggles");

    // Dark steel goggle housing bridge & side straps.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.steel_dark,
        Vector3::new(0.0, 0.006, 0.006),
        Vector3::ZERO,
        Vector3::new(0.205, 0.068, 0.044),
        true,
    );
    for side in [-1.0_f32, 1.0_f32] {
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.steel_dark,
            Vector3::new(side * 0.104, 0.004, -0.062),
            Vector3::ZERO,
            Vector3::new(0.016, 0.032, 0.14),
            false,
        );
    }
    // Oversized protruding telescoping shrink-emitter barrel on left (+X) eye.
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.collar_silver,
        Vector3::new(0.056, 0.006, 0.056),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.095, 0.11, 0.095),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.brass_trim,
        Vector3::new(0.056, 0.006, 0.104),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.112, 0.08, 0.112),
        false,
    );
    // Glowing emerald shrink lens core.
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.foliage_meadow,
        Vector3::new(0.056, 0.006, 0.108),
        Vector3::ZERO,
        Vector3::new(0.078, 0.078, 0.036),
        false,
    );
    // Right (-X) aiming monocle with bright mint glass.
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.brass_trim,
        Vector3::new(-0.056, 0.006, 0.022),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.086, 0.08, 0.086),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.pastel_mint,
        Vector3::new(-0.056, 0.006, 0.028),
        Vector3::ZERO,
        Vector3::new(0.062, 0.062, 0.024),
        false,
    );
    root
}

// ---------------------------------------------------------------------------
// Back Slot Builders (7) — attached to `rig.back_socket`
// ---------------------------------------------------------------------------

/// Build the twin-bottle Soda Jetpack back attachment using shared meshes and `MaterialPalette`.
fn build_soda_jetpack_node(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearSodaJetpack");

    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.steel_dark,
        Vector3::new(0.0, 0.04, 0.06),
        Vector3::ZERO,
        Vector3::new(0.24, 0.14, 0.06),
        false,
    );
    for side in [-0.11_f32, 0.11_f32] {
        add_part(
            &mut root,
            &mesh_cache.cyl_12,
            &mats.jetpack_red,
            Vector3::new(side, 0.05, 0.0),
            Vector3::ZERO,
            Vector3::new(0.16, 0.36, 0.16),
            true,
        );
        add_part(
            &mut root,
            &mesh_cache.cyl_8,
            &mats.collar_silver,
            Vector3::new(side, -0.16, 0.0),
            Vector3::ZERO,
            Vector3::new(0.12, 0.09, 0.12),
            false,
        );
    }
    root
}

/// Build the inflatable yellow Rubber Duck Floatie wrapping cleanly around the ferret's torso.
fn build_rubber_duck_floatie_node(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearRubberDuckFloatie");

    // Plump inflatable swim ring positioned around mid-torso.
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.skate_yellow,
        Vector3::new(0.0, -0.14, -0.05),
        Vector3::new(0.32, 0.0, 0.0),
        Vector3::new(0.68, 0.56, 0.78),
        true,
    );
    // Cute yellow duck head perched at front-top of ring.
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.skate_yellow,
        Vector3::new(0.0, 0.12, 0.22),
        Vector3::ZERO,
        Vector3::new(0.19, 0.19, 0.19),
        true,
    );
    // Bright orange bill & tiny glossy eyes.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.chicken_beak,
        Vector3::new(0.0, 0.10, 0.33),
        Vector3::ZERO,
        Vector3::new(0.095, 0.042, 0.095),
        false,
    );
    for side in [-0.055_f32, 0.055_f32] {
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.eye_black,
            Vector3::new(side, 0.15, 0.29),
            Vector3::ZERO,
            Vector3::new(0.032, 0.032, 0.032),
            false,
        );
    }
    // Perky duck tail cone at back.
    add_part(
        &mut root,
        &mesh_cache.cone_10,
        &mats.skate_yellow,
        Vector3::new(0.0, 0.02, -0.38),
        Vector3::new(-0.85, 0.0, 0.0),
        Vector3::new(0.15, 0.20, 0.15),
        false,
    );
    root
}

/// Build the industrial horseshoe Magnet Pack returning `(root, core_orb_pivot)`.
fn build_magnet_pack_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearMagnetPack");

    // Backpack battery housing.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.steel_dark,
        Vector3::new(0.0, 0.02, 0.02),
        Vector3::ZERO,
        Vector3::new(0.26, 0.28, 0.14),
        true,
    );
    // Iconic red horseshoe magnet arch + poles.
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.cup_red,
        Vector3::new(0.0, 0.22, -0.02),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.42, 0.34, 0.38),
        true,
    );
    for side in [-0.15_f32, 0.15_f32] {
        add_part(
            &mut root,
            &mesh_cache.cyl_12,
            &mats.cup_red,
            Vector3::new(side, 0.24, 0.04),
            Vector3::new(FRAC_PI_2, 0.0, 0.0),
            Vector3::new(0.09, 0.18, 0.09),
            true,
        );
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.collar_silver,
            Vector3::new(side, 0.24, 0.14),
            Vector3::ZERO,
            Vector3::new(0.095, 0.095, 0.07),
            false,
        );
    }
    // Glowing cyan electromagnetic singularity core.
    let mut core = Node3D::new_alloc();
    core.set_name("MagnetCore");
    core.set_position(Vector3::new(0.0, 0.24, 0.08));
    add_part(
        &mut core,
        &mesh_cache.sphere_12x6,
        &mats.crystal_cyan,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::new(0.11, 0.11, 0.11),
        false,
    );
    root.add_child(&core);

    (root, core)
}

/// Build hinged wooden/canvas Glider Wings returning `(root, [left_wing_pivot, right_wing_pivot])`.
fn build_glider_wings_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, [Gd<Node3D>; 2]) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearGliderWings");

    // Central harness spine.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.wood_dark,
        Vector3::new(0.0, 0.05, 0.02),
        Vector3::ZERO,
        Vector3::new(0.16, 0.14, 0.28),
        true,
    );

    let mut wings: Vec<Gd<Node3D>> = Vec::with_capacity(2);
    for side in [1.0_f32, -1.0_f32] {
        let mut pivot = Node3D::new_alloc();
        pivot.set_name(if side > 0.0 {
            "GliderWingL"
        } else {
            "GliderWingR"
        });
        pivot.set_position(Vector3::new(side * 0.08, 0.09, 0.0));

        // Main swept canvas airfoil panel.
        add_part(
            &mut pivot,
            &mesh_cache.box_unit,
            &mats.pastel_yellow,
            Vector3::new(side * 0.34, 0.02, -0.05),
            Vector3::new(0.12, -side * 0.22, side * 0.08),
            Vector3::new(0.68, 0.024, 0.32),
            true,
        );
        // Wooden leading-edge spar.
        add_part(
            &mut pivot,
            &mesh_cache.box_unit,
            &mats.wood_plank,
            Vector3::new(side * 0.35, 0.032, 0.09),
            Vector3::new(0.12, -side * 0.22, side * 0.08),
            Vector3::new(0.70, 0.036, 0.045),
            false,
        );
        // Red wingtip accent stripe.
        add_part(
            &mut pivot,
            &mesh_cache.box_unit,
            &mats.cup_red,
            Vector3::new(side * 0.64, 0.045, -0.12),
            Vector3::new(0.12, -side * 0.22, side * 0.08),
            Vector3::new(0.11, 0.028, 0.28),
            false,
        );

        root.add_child(&pivot);
        wings.push(pivot);
    }

    let pair = [wings[0].clone(), wings[1].clone()];
    (root, pair)
}

/// Build the festival Fireworks Pack with 5 splayed colorful bottle-rockets.
fn build_fireworks_pack_node(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearFireworksPack");

    // Wooden festival crate harness.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.wood_plank,
        Vector3::new(0.0, 0.02, 0.04),
        Vector3::ZERO,
        Vector3::new(0.32, 0.16, 0.14),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.steel_dark,
        Vector3::new(0.0, 0.02, 0.08),
        Vector3::ZERO,
        Vector3::new(0.34, 0.045, 0.16),
        false,
    );
    // 5 colorful fanned bottle-rockets with pointed nose cones and glowing fuse sparks.
    let rockets: [(f32, f32, f32, usize); 5] = [
        (-0.14, 0.06, 0.24, 0),
        (-0.07, 0.10, 0.11, 1),
        (0.0, 0.13, 0.0, 2),
        (0.07, 0.10, -0.11, 3),
        (0.14, 0.06, -0.24, 4),
    ];
    for (rx, ry, roll, idx) in rockets {
        let body_mat = match idx {
            0 => &mats.cup_red,
            1 => &mats.skate_yellow,
            2 => &mats.trampoline_blue,
            3 => &mats.musician_purple,
            _ => &mats.shopper_teal,
        };
        let mut r_node = Node3D::new_alloc();
        r_node.set_position(Vector3::new(rx, ry, -0.02));
        r_node.set_rotation(Vector3::new(-0.18, 0.0, roll));
        add_part(
            &mut r_node,
            &mesh_cache.cyl_12,
            body_mat,
            Vector3::new(0.0, 0.05, 0.0),
            Vector3::ZERO,
            Vector3::new(0.075, 0.28, 0.075),
            true,
        );
        add_part(
            &mut r_node,
            &mesh_cache.cone_10,
            &mats.cup_white,
            Vector3::new(0.0, 0.24, 0.0),
            Vector3::ZERO,
            Vector3::new(0.095, 0.13, 0.095),
            true,
        );
        add_part(
            &mut r_node,
            &mesh_cache.sphere_12x6,
            &mats.hoard_glow,
            Vector3::new(0.0, -0.11, 0.0),
            Vector3::ZERO,
            Vector3::splat(0.044),
            false,
        );
        root.add_child(&r_node);
    }
    root
}

/// Build the slapstick Banana Peel Belt wrapping around the torso with 4 holstered yellow peels.
fn build_banana_peel_belt_node(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearBananaPeelBelt");

    // Leather utility belt ring around mid-torso + golden buckle.
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.wood_dark,
        Vector3::new(0.0, -0.10, -0.03),
        Vector3::new(0.32, 0.0, 0.0),
        Vector3::new(0.56, 0.24, 0.64),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.gold,
        Vector3::new(0.0, -0.04, 0.24),
        Vector3::ZERO,
        Vector3::new(0.11, 0.08, 0.05),
        false,
    );
    // 4 oversized bright-yellow splayed banana peels holstered around the sides & back.
    let holsters: [(Vector3, Vector3); 4] = [
        (
            Vector3::new(-0.24, -0.05, 0.02),
            Vector3::new(0.2, 0.0, 0.45),
        ),
        (
            Vector3::new(0.24, -0.05, 0.02),
            Vector3::new(0.2, 0.0, -0.45),
        ),
        (
            Vector3::new(-0.14, 0.02, -0.22),
            Vector3::new(-0.35, 0.4, 0.2),
        ),
        (
            Vector3::new(0.14, 0.02, -0.22),
            Vector3::new(-0.35, -0.4, -0.2),
        ),
    ];
    for (pos, rot) in holsters {
        let mut peel = Node3D::new_alloc();
        peel.set_position(pos);
        peel.set_rotation(rot);
        // Dark stem tip.
        add_part(
            &mut peel,
            &mesh_cache.cyl_8,
            &mats.wood_dark,
            Vector3::new(0.0, 0.08, 0.0),
            Vector3::ZERO,
            Vector3::new(0.032, 0.05, 0.032),
            false,
        );
        // Three splayed yellow banana peel petals.
        for j in 0..3 {
            let a = (j as f32 / 3.0) * TAU;
            add_part(
                &mut peel,
                &mesh_cache.box_unit,
                &mats.skate_yellow,
                Vector3::new(a.sin() * 0.048, -0.01, a.cos() * 0.048),
                Vector3::new(a.cos() * 0.62, 0.0, -a.sin() * 0.62),
                Vector3::new(0.052, 0.145, 0.026),
                true,
            );
        }
        root.add_child(&peel);
    }
    root
}

/// Build the high-speed cyclone Tornado Tail turbine returning `(root, rotor_pivot)`.
fn build_tornado_tail_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearTornadoTail");

    // Sleek silver-and-cyan turbine backpack drum.
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.collar_silver,
        Vector3::new(0.0, 0.04, 0.02),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.24, 0.20, 0.24),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.trampoline_blue,
        Vector3::new(0.0, 0.04, -0.06),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.28, 0.18, 0.28),
        false,
    );
    // Spinning cyclone funnel & twin turbine blades projecting backward (-Z).
    let mut rotor = Node3D::new_alloc();
    rotor.set_name("TornadoRotorPivot");
    rotor.set_position(Vector3::new(0.0, 0.04, -0.18));
    add_part(
        &mut rotor,
        &mesh_cache.cone_10,
        &mats.space_glass,
        Vector3::new(0.0, 0.0, -0.14),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.32, 0.36, 0.32),
        false,
    );
    for (rz, rs) in [(-0.02_f32, 0.18_f32), (-0.14, 0.28), (-0.26, 0.36)] {
        add_part(
            &mut rotor,
            &mesh_cache.torus_12x6,
            &mats.crystal_cyan,
            Vector3::new(0.0, 0.0, rz),
            Vector3::new(FRAC_PI_2, 0.0, 0.0),
            Vector3::new(rs, 0.10, rs),
            false,
        );
    }
    // Crossed cyan rotor blades inside the nozzle.
    add_part(
        &mut rotor,
        &mesh_cache.box_unit,
        &mats.crystal_cyan,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::new(0.34, 0.045, 0.024),
        false,
    );
    add_part(
        &mut rotor,
        &mesh_cache.box_unit,
        &mats.crystal_cyan,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::new(0.045, 0.34, 0.024),
        false,
    );
    root.add_child(&rotor);
    (root, rotor)
}

// ---------------------------------------------------------------------------
// Paws Slot Builders (4 — attached to all 4 `rig.paw_sockets`)
// ---------------------------------------------------------------------------

/// Build a single paw Roller Skate attachment (shadows disabled on tiny wheels).
fn build_roller_skate_node(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearRollerSkate");

    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.skate_yellow,
        Vector3::new(0.0, 0.06, 0.02),
        Vector3::ZERO,
        Vector3::new(0.11, 0.12, 0.18),
        true,
    );
    for (wx, wz) in [
        (-0.055, -0.05),
        (0.055, -0.05),
        (-0.055, 0.08),
        (0.055, 0.08),
    ] {
        add_part(
            &mut root,
            &mesh_cache.cyl_8,
            &mats.skate_wheel,
            Vector3::new(wx, 0.03, wz),
            Vector3::new(0.0, 0.0, FRAC_PI_2),
            Vector3::new(0.072, 0.03, 0.072),
            false,
        );
    }
    root
}

/// Build a single paw Spring Boot with coiled silver springs and a red rubber pogo sole.
fn build_spring_boot_node(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearSpringBoot");

    // Ankle cuff.
    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.steel_dark,
        Vector3::new(0.0, 0.095, 0.01),
        Vector3::ZERO,
        Vector3::new(0.11, 0.06, 0.12),
        true,
    );
    // Three stacked coil spring rings.
    for (i, cy) in [0.062_f32, 0.038, 0.015].iter().enumerate() {
        let mat = if i == 1 {
            &mats.gold
        } else {
            &mats.collar_silver
        };
        add_part(
            &mut root,
            &mesh_cache.torus_12x6,
            mat,
            Vector3::new(0.0, *cy, 0.01),
            Vector3::new(0.12, 0.0, 0.0),
            Vector3::new(0.125, 0.09, 0.125),
            false,
        );
    }
    // Red rubber pogo pad.
    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.cup_red,
        Vector3::new(0.0, -0.008, 0.01),
        Vector3::ZERO,
        Vector3::new(0.145, 0.028, 0.145),
        true,
    );
    root
}

/// Build a single paw Moon Flipper with cyan blade and yellow hydrodynamic ribs.
fn build_moon_flipper_node(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearMoonFlipper");

    // Teal ankle pocket.
    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.shopper_teal,
        Vector3::new(0.0, 0.045, 0.0),
        Vector3::ZERO,
        Vector3::new(0.105, 0.075, 0.12),
        true,
    );
    // Wide flat cyan flipper blade extending forward (+Z).
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.trampoline_blue,
        Vector3::new(0.0, 0.018, 0.115),
        Vector3::ZERO,
        Vector3::new(0.16, 0.022, 0.24),
        true,
    );
    // Twin yellow hydrodynamic side ribs.
    for side in [-0.072_f32, 0.072_f32] {
        add_part(
            &mut root,
            &mesh_cache.box_unit,
            &mats.skate_yellow,
            Vector3::new(side, 0.024, 0.115),
            Vector3::ZERO,
            Vector3::new(0.024, 0.030, 0.23),
            false,
        );
    }
    root
}

/// Build a single heavy lead-core Gravity Boot with glowing violet/cyan seismic rings.
fn build_gravity_boot_node(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearGravityBoot");

    // Chunky dark-steel armored boot body.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.steel_dark,
        Vector3::new(0.0, 0.068, 0.02),
        Vector3::ZERO,
        Vector3::new(0.135, 0.125, 0.195),
        true,
    );
    // Glowing violet gravity-coil ankle ring + cyan energy trim.
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.musician_purple,
        Vector3::new(0.0, 0.095, 0.015),
        Vector3::ZERO,
        Vector3::new(0.165, 0.12, 0.185),
        false,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.crystal_cyan,
        Vector3::new(0.0, 0.036, 0.02),
        Vector3::ZERO,
        Vector3::new(0.17, 0.09, 0.21),
        false,
    );
    // Heavy silver seismic stomp sole plate.
    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.collar_silver,
        Vector3::new(0.0, 0.002, 0.02),
        Vector3::ZERO,
        Vector3::new(0.175, 0.032, 0.21),
        true,
    );
    root
}

// ---------------------------------------------------------------------------
// Hand Slot Builders (6) — attached to `rig.hand_socket`
// ---------------------------------------------------------------------------

/// Build the Golden Ladle melee attachment using shared meshes and `MaterialPalette`.
fn build_golden_ladle_node(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearGoldenLadle");

    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.gold,
        Vector3::new(
            LADLE_HANDLE_POS[0],
            LADLE_HANDLE_POS[1],
            LADLE_HANDLE_POS[2],
        ),
        Vector3::new(LADLE_HANDLE_ROT_X_RAD, 0.0, 0.0),
        Vector3::new(
            LADLE_HANDLE_DIAMETER_M,
            LADLE_HANDLE_LEN_M,
            LADLE_HANDLE_DIAMETER_M,
        ),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.gold,
        Vector3::new(LADLE_BOWL_POS[0], LADLE_BOWL_POS[1], LADLE_BOWL_POS[2]),
        Vector3::ZERO,
        Vector3::new(
            LADLE_BOWL_SCALE[0],
            LADLE_BOWL_SCALE[1],
            LADLE_BOWL_SCALE[2],
        ),
        true,
    );
    root
}

/// Build the chunky orange-and-steel Leaf Blower hand attachment pointing along `+Z`.
fn build_leaf_blower_node(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearLeafBlower");

    // Orange two-stroke turbine housing.
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.chicken_beak,
        Vector3::new(0.0, -0.02, 0.08),
        Vector3::new(0.0, 0.0, FRAC_PI_2),
        Vector3::new(0.24, 0.16, 0.24),
        true,
    );
    // Silver intake fan ring.
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.collar_silver,
        Vector3::new(-0.085, -0.02, 0.08),
        Vector3::new(0.0, 0.0, FRAC_PI_2),
        Vector3::new(0.18, 0.14, 0.18),
        false,
    );
    // Top carry handle.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.steel_dark,
        Vector3::new(0.0, 0.13, 0.08),
        Vector3::ZERO,
        Vector3::new(0.06, 0.045, 0.20),
        false,
    );
    // Long steel nozzle barrel extending forward (+Z).
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.steel_dark,
        Vector3::new(0.0, -0.03, 0.44),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.105, 0.56, 0.105),
        true,
    );
    // Flared nozzle tip collar.
    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.steel,
        Vector3::new(0.0, -0.03, 0.72),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.14, 0.09, 0.14),
        false,
    );
    root
}

/// Build the oversized polished brass Tuba Horn hand attachment.
fn build_tuba_horn_node(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearTubaHorn");

    // Looped brass tubing body.
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.brass_trim,
        Vector3::new(0.0, 0.02, 0.14),
        Vector3::new(0.0, 0.0, FRAC_PI_2),
        Vector3::new(0.32, 0.24, 0.36),
        true,
    );
    // Triple silver valve keys.
    for vz in [0.06_f32, 0.12, 0.18] {
        add_part(
            &mut root,
            &mesh_cache.cyl_8,
            &mats.collar_silver,
            Vector3::new(-0.07, 0.06, vz),
            Vector3::ZERO,
            Vector3::new(0.032, 0.10, 0.032),
            false,
        );
    }
    // Giant flared golden brass bell pointing forward-upward.
    add_part(
        &mut root,
        &mesh_cache.cone_10,
        &mats.gold,
        Vector3::new(0.0, 0.14, 0.36),
        Vector3::new(-FRAC_PI_2 + 0.25, 0.0, 0.0),
        Vector3::new(0.42, 0.42, 0.42),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.gold,
        Vector3::new(0.0, 0.19, 0.56),
        Vector3::new(FRAC_PI_2 - 0.25, 0.0, 0.0),
        Vector3::new(0.44, 0.22, 0.44),
        false,
    );
    root
}

/// Build the tactical wooden-handled red rubber Grapple Plunger hand attachment.
fn build_grapple_plunger_node(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearGrapplePlunger");

    // Varnished wooden handle extending forward (+Z).
    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.wood_plank,
        Vector3::new(0.0, -0.04, 0.32),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.045, 0.64, 0.045),
        true,
    );
    // Steel launcher collar.
    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.collar_silver,
        Vector3::new(0.0, -0.04, 0.58),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.075, 0.08, 0.075),
        false,
    );
    // Big iconic red rubber suction cup dome + flared lip.
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.cup_red,
        Vector3::new(0.0, -0.04, 0.68),
        Vector3::ZERO,
        Vector3::new(0.24, 0.24, 0.18),
        true,
    );
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.cup_red,
        Vector3::new(0.0, -0.04, 0.74),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.27, 0.18, 0.27),
        false,
    );
    root
}

/// Build the gleaming gold Chrono Stopwatch hand attachment returning `(root, clock_hand_pivot)`.
fn build_chrono_stopwatch_parts(
    mats: &MaterialPalette,
    mesh_cache: &MeshCache,
) -> (Gd<Node3D>, Gd<Node3D>) {
    let mut root = Node3D::new_alloc();
    root.set_name("GearChronoStopwatch");

    // Short brass grip stem projecting forward from paw.
    add_part(
        &mut root,
        &mesh_cache.cyl_8,
        &mats.brass_trim,
        Vector3::new(0.0, -0.04, 0.14),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.042, 0.22, 0.042),
        false,
    );
    // Chunky round golden pocket-watch casing facing clearly upward-forward.
    let mut face = Node3D::new_alloc();
    face.set_position(Vector3::new(0.0, 0.02, 0.34));
    face.set_rotation(Vector3::new(0.45, 0.0, 0.0));
    add_part(
        &mut face,
        &mesh_cache.cyl_12,
        &mats.gold,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::new(0.32, 0.08, 0.32),
        true,
    );
    add_part(
        &mut face,
        &mesh_cache.torus_12x6,
        &mats.brass_trim,
        Vector3::new(0.0, 0.036, 0.0),
        Vector3::ZERO,
        Vector3::new(0.33, 0.16, 0.33),
        false,
    );
    // Crisp white clock dial.
    add_part(
        &mut face,
        &mesh_cache.cyl_12,
        &mats.cup_white,
        Vector3::new(0.0, 0.042, 0.0),
        Vector3::ZERO,
        Vector3::new(0.26, 0.012, 0.26),
        false,
    );
    // Animated rotating clock hand pivot on the dial!
    let mut hand_pivot = Node3D::new_alloc();
    hand_pivot.set_name("StopwatchHandPivot");
    hand_pivot.set_position(Vector3::new(0.0, 0.052, 0.0));
    add_part(
        &mut hand_pivot,
        &mesh_cache.box_unit,
        &mats.eye_black,
        Vector3::new(0.0, 0.0, -0.048),
        Vector3::ZERO,
        Vector3::new(0.022, 0.014, 0.11),
        false,
    );
    add_part(
        &mut hand_pivot,
        &mesh_cache.sphere_12x6,
        &mats.musician_purple,
        Vector3::ZERO,
        Vector3::ZERO,
        Vector3::splat(0.036),
        false,
    );
    face.add_child(&hand_pivot);

    // Top freeze-button crown stem + glowing violet chrono crystal + brass fob ring!
    add_part(
        &mut face,
        &mesh_cache.cyl_8,
        &mats.gold,
        Vector3::new(0.0, 0.0, -0.185),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.055, 0.075, 0.055),
        false,
    );
    add_part(
        &mut face,
        &mesh_cache.sphere_12x6,
        &mats.musician_purple,
        Vector3::new(0.0, 0.0, -0.235),
        Vector3::ZERO,
        Vector3::splat(0.068),
        false,
    );
    add_part(
        &mut face,
        &mesh_cache.torus_12x6,
        &mats.gold,
        Vector3::new(0.0, 0.0, -0.22),
        Vector3::ZERO,
        Vector3::new(0.115, 0.075, 0.115),
        false,
    );
    root.add_child(&face);
    (root, hand_pivot)
}

/// Build the chunky neon-magenta & teal Splatien Blaster hand cannon pointing along `+Z`.
fn build_splatien_blaster_node(mats: &MaterialPalette, mesh_cache: &MeshCache) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name("GearSplatienBlaster");

    // Purple sci-fi grip & receiver chassis.
    add_part(
        &mut root,
        &mesh_cache.box_unit,
        &mats.musician_purple,
        Vector3::new(0.0, -0.02, 0.14),
        Vector3::ZERO,
        Vector3::new(0.15, 0.16, 0.28),
        true,
    );
    // Glowing magenta alien-goo ammo chamber orb on top!
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.shopper_pink,
        Vector3::new(0.0, 0.105, 0.14),
        Vector3::ZERO,
        Vector3::new(0.15, 0.13, 0.16),
        false,
    );
    // Teal alien cannon barrel extending cleanly forward (+Z).
    add_part(
        &mut root,
        &mesh_cache.cyl_12,
        &mats.shopper_teal,
        Vector3::new(0.0, -0.01, 0.42),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.14, 0.42, 0.14),
        true,
    );
    // Glowing cyan flared energy muzzle ring.
    add_part(
        &mut root,
        &mesh_cache.torus_12x6,
        &mats.crystal_cyan,
        Vector3::new(0.0, -0.01, 0.62),
        Vector3::new(FRAC_PI_2, 0.0, 0.0),
        Vector3::new(0.19, 0.15, 0.19),
        false,
    );
    // Cute mini Splatien alien head peeking out of the blaster barrel!
    add_part(
        &mut root,
        &mesh_cache.sphere_12x6,
        &mats.shopper_pink,
        Vector3::new(0.0, -0.01, 0.65),
        Vector3::ZERO,
        Vector3::splat(0.11),
        false,
    );
    for side in [-0.030_f32, 0.030_f32] {
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.eye_white,
            Vector3::new(side, 0.006, 0.695),
            Vector3::ZERO,
            Vector3::splat(0.032),
            false,
        );
        add_part(
            &mut root,
            &mesh_cache.sphere_12x6,
            &mats.eye_black,
            Vector3::new(side, 0.006, 0.708),
            Vector3::ZERO,
            Vector3::splat(0.018),
            false,
        );
    }
    root
}

// ---------------------------------------------------------------------------
// Canonical GearVisualSet (lazy per-slot mounting: <= 5 wearables live per rig)
// ---------------------------------------------------------------------------

enum GearAttachment {
    Single(Gd<Node3D>),
    FourPaws([Gd<Node3D>; 4]),
}

impl GearAttachment {
    fn hide_and_queue_free(self) {
        match self {
            Self::Single(mut n) => {
                if n.is_instance_valid() {
                    n.set_visible(false);
                    n.queue_free();
                }
            }
            Self::FourPaws(mut paws) => {
                for n in &mut paws {
                    if n.is_instance_valid() {
                        n.set_visible(false);
                        n.queue_free();
                    }
                }
            }
        }
    }

    fn is_valid(&self) -> bool {
        match self {
            Self::Single(n) => n.is_instance_valid(),
            Self::FourPaws(paws) => paws.iter().all(Gd::is_instance_valid),
        }
    }
}

enum AnimatedPivot {
    None,
    Single(Gd<Node3D>),
    Pair([Gd<Node3D>; 2]),
    Four([Gd<Node3D>; 4]),
}

struct MountedWearable {
    kind: GearKind,
    attachment: GearAttachment,
    pivot: AnimatedPivot,
}

/// Lazy per-slot visual manager mounting only currently equipped wearables (`<= 5` slots)
/// onto a [`FerretRig`]'s `BoneAttachment3D` sockets.
///
/// Reused identically by both the playable `FerretAgent` and the Wardrobe 3D Preview Stage.
pub struct GearVisualSet {
    slots: [Option<MountedWearable>; GearSlot::COUNT],
    head_socket: Gd<Node3D>,
    face_socket: Gd<Node3D>,
    back_socket: Gd<Node3D>,
    hand_socket: Gd<Node3D>,
    paw_sockets: [Gd<Node3D>; 4],
    mats: MaterialPalette,
    mesh_cache: MeshCache,
}

impl GearVisualSet {
    /// Bind socket handles and shared asset caches for lazy per-slot wearable mounting.
    ///
    /// Zero wearable nodes are allocated up front; call [`Self::sync_visibility`] or
    /// [`Self::show_only`] to mount active wearables.
    pub fn attach_to_rig(
        rig: &mut FerretRig,
        mats: &MaterialPalette,
        mesh_cache: &MeshCache,
    ) -> Self {
        Self {
            slots: [const { None }; GearSlot::COUNT],
            head_socket: rig.head_socket.clone(),
            face_socket: rig.face_socket.clone(),
            back_socket: rig.back_socket.clone(),
            hand_socket: rig.hand_socket.clone(),
            paw_sockets: rig.paw_sockets.clone(),
            mats: mats.clone(),
            mesh_cache: mesh_cache.clone(),
        }
    }

    /// Unmount and queue-free every currently attached wearable without detaching prematurely
    /// so Godot's orphan node count stays strictly zero.
    pub fn hide_all(&mut self) {
        for slot in &mut self.slots {
            if let Some(old) = slot.take() {
                old.attachment.hide_and_queue_free();
            }
        }
    }

    /// Explicit teardown alias releasing all mounted wearables cleanly (`0` orphans).
    pub fn shutdown(&mut self) {
        self.hide_all();
    }

    /// Sync mounted wearables across all 5 equipment slots to match `loadout` in O(5).
    pub fn sync_visibility(&mut self, loadout: &GearLoadout) {
        for slot in GearSlot::ALL {
            self.set_slot(slot, loadout.equipped_in_slot(slot));
        }
    }

    /// Mount exclusively `kind` and unmount all other slots (for Wardrobe preview stage) in O(5).
    pub fn show_only(&mut self, kind: GearKind) {
        let target_slot = kind.slot();
        for slot in GearSlot::ALL {
            let desired = (slot == target_slot).then_some(kind);
            self.set_slot(slot, desired);
        }
    }

    fn set_slot(&mut self, slot: GearSlot, desired: Option<GearKind>) {
        let slot_idx = slot as usize;
        if let Some(current) = &self.slots[slot_idx]
            && Some(current.kind) == desired
            && current.attachment.is_valid()
        {
            return;
        }
        if let Some(old) = self.slots[slot_idx].take() {
            old.attachment.hide_and_queue_free();
        }
        let Some(kind) = desired else {
            return;
        };
        if !self.socket_valid_for_slot(slot) {
            return;
        }
        let (attachment, pivot) = build_wearable_attachment(kind, &self.mats, &self.mesh_cache);
        self.attach_to_socket(slot, &attachment);
        self.slots[slot_idx] = Some(MountedWearable {
            kind,
            attachment,
            pivot,
        });
    }

    fn socket_valid_for_slot(&self, slot: GearSlot) -> bool {
        match slot {
            GearSlot::Head => self.head_socket.is_instance_valid(),
            GearSlot::Face => self.face_socket.is_instance_valid(),
            GearSlot::Back => self.back_socket.is_instance_valid(),
            GearSlot::Hand => self.hand_socket.is_instance_valid(),
            GearSlot::Paws => self.paw_sockets.iter().all(Gd::is_instance_valid),
        }
    }

    fn attach_to_socket(&mut self, slot: GearSlot, attachment: &GearAttachment) {
        match (slot, attachment) {
            (GearSlot::Head, GearAttachment::Single(n)) => self.head_socket.add_child(n),
            (GearSlot::Face, GearAttachment::Single(n)) => self.face_socket.add_child(n),
            (GearSlot::Back, GearAttachment::Single(n)) => self.back_socket.add_child(n),
            (GearSlot::Hand, GearAttachment::Single(n)) => self.hand_socket.add_child(n),
            (GearSlot::Paws, GearAttachment::FourPaws(paws)) => {
                for (i, n) in paws.iter().enumerate() {
                    self.paw_sockets[i].add_child(n);
                }
            }
            _ => {}
        }
    }

    /// True when the currently equipped hand tool is directional / level-held so melee bites
    /// do not pitch barrels, platters, balloons, mics, tongs, pointers, or Pack 4 props skyward.
    fn has_level_hand_tool_visible(&self) -> bool {
        self.slots[GearSlot::Hand as usize]
            .as_ref()
            .is_some_and(|m| m.attachment.is_valid() && is_level_hand_tool(m.kind))
    }

    /// Drive secondary wearable animations (only for the `<= 5` currently mounted slots),
    /// hand melee swing, and active ability vibration with zero heap allocations.
    pub fn animate_active(
        &mut self,
        _dt: f32,
        time_secs: f32,
        attack_timer: f32,
        active_kind: Option<GearKind>,
    ) {
        let t = if time_secs.is_finite() {
            time_secs
        } else {
            0.0
        };
        let atk = if attack_timer.is_finite() {
            attack_timer.max(0.0)
        } else {
            0.0
        };

        for mounted in self.slots.iter_mut().flatten() {
            if mounted.attachment.is_valid() {
                animate_mounted_pivot(mounted, t, active_kind);
            }
        }

        // Hand socket swing / recoil: directional tools & chronometer hold level aim BEFORE
        // melee `atk > 0.0` swing so barrels/dials/wands/scanners/platters/pointers stay level.
        if self.hand_socket.is_instance_valid() {
            let hand_rot = match active_kind {
                Some(GearKind::LeafBlower) => {
                    Vector3::new((t * 42.0).sin() * 0.045, (t * 36.0).cos() * 0.045, 0.0)
                }
                Some(GearKind::TubaHorn) => Vector3::new(-0.14 + (t * 24.0).sin() * 0.06, 0.0, 0.0),
                Some(GearKind::GrapplePlunger) => Vector3::new((t * 18.0).sin() * 0.05, 0.0, 0.0),
                Some(GearKind::SplatienBlaster) => {
                    Vector3::new((t * 24.0).sin() * 0.04, (t * 18.0).cos() * 0.03, 0.0)
                }
                Some(GearKind::ChronoStopwatch) => Vector3::new(0.0, (t * 4.0).sin() * 0.04, 0.0),
                Some(GearKind::WormholeWand) => {
                    Vector3::new((t * 16.0).sin() * 0.04, (t * 20.0).cos() * 0.06, 0.0)
                }
                Some(GearKind::MjolnirHammer) => {
                    Vector3::new(0.06 + (t * 22.0).sin() * 0.05, (t * 18.0).cos() * 0.04, 0.0)
                }
                Some(GearKind::KatamariCone) => {
                    Vector3::new((t * 14.0).sin() * 0.04, (t * 10.0).cos() * 0.05, 0.0)
                }
                Some(GearKind::CheckoutScanner) => {
                    Vector3::new((t * 30.0).sin() * 0.03, (t * 14.0).sin() * 0.14, 0.0)
                }
                Some(GearKind::BoomerangDisc) => {
                    Vector3::new((t * 12.0).sin() * 0.04, (t * 22.0).cos() * 0.16, 0.0)
                }
                Some(GearKind::HyperWinchCoupler) => {
                    Vector3::new((t * 26.0).sin() * 0.04, (t * 18.0).cos() * 0.04, 0.0)
                }
                Some(GearKind::HeliumBalloonBunch) => {
                    Vector3::new((t * 8.0).sin() * 0.04, 0.0, (t * 6.0).cos() * 0.05)
                }
                Some(GearKind::CustardPiePlatter) => {
                    Vector3::new(-0.08 + (t * 14.0).sin() * 0.06, 0.0, 0.0)
                }
                Some(GearKind::RubberChicken) => {
                    Vector3::new((t * 26.0).sin() * 0.32, (t * 20.0).cos() * 0.22, 0.0)
                }
                Some(GearKind::GiantFoamFinger) => {
                    Vector3::new((t * 12.0).sin() * 0.05, (t * 10.0).cos() * 0.05, 0.0)
                }
                Some(GearKind::DadBbqTongs) => {
                    Vector3::new((t * 18.0).sin() * 0.08, (t * 14.0).cos() * 0.06, 0.0)
                }
                Some(GearKind::KaraokeMic) => {
                    Vector3::new((t * 10.0).sin() * 0.06, (t * 8.0).cos() * 0.10, 0.0)
                }
                Some(GearKind::TaxAuditBriefcase) => {
                    Vector3::new((t * 18.0).sin() * 0.22, 0.0, (t * 14.0).cos() * 0.12)
                }
                Some(GearKind::EndlessReceipt) => {
                    Vector3::new((t * 14.0).sin() * 0.05, (t * 24.0).sin() * 0.22, 0.0)
                }
                Some(GearKind::AnglerFishingRod) => {
                    Vector3::new(-0.10 + (t * 14.0).sin() * 0.10, 0.0, 0.0)
                }
                Some(GearKind::WreckingBallCrane) => {
                    Vector3::new((t * 8.0).sin() * 0.05, (t * 9.5).cos() * 0.08, 0.0)
                }
                Some(GearKind::CometYoYo) => {
                    Vector3::new((t * 12.0).sin() * 0.08, (t * 16.0).cos() * 0.10, 0.0)
                }
                Some(GearKind::AlpineCheeseWheel) => {
                    Vector3::new((t * 14.0).sin() * 0.08, 0.0, (t * 10.0).cos() * 0.06)
                }
                Some(GearKind::BoxingGloveTrap) => Vector3::new((t * 22.0).sin() * 0.06, 0.0, 0.0),
                Some(GearKind::MaestroBaton) => Vector3::new(
                    (t * 10.0).sin() * 0.18,
                    (t * 7.5).cos() * 0.22,
                    (t * 8.5).sin() * 0.12,
                ),
                Some(GearKind::PartyDroneRemote) => {
                    Vector3::new((t * 10.0).sin() * 0.04, (t * 12.0).cos() * 0.06, 0.0)
                }
                Some(GearKind::CartoonPaintRoller) => {
                    Vector3::new((t * 16.0).sin() * 0.09, 0.0, 0.0)
                }
                Some(GearKind::TitanSlingshot) => {
                    Vector3::new(-0.08 + (t * 18.0).sin() * 0.05, 0.0, 0.0)
                }
                Some(GearKind::ChaosSnowglobe) => {
                    Vector3::new((t * 22.0).sin() * 0.14, 0.0, (t * 20.0).cos() * 0.16)
                }
                _ if self.has_level_hand_tool_visible() => {
                    // Keep held directional tools level even during bites/melee.
                    let kick = if atk > 0.0 {
                        (atk * 18.0).sin() * 0.08
                    } else {
                        0.0
                    };
                    Vector3::new(kick, 0.0, 0.0)
                }
                _ if atk > 0.0 => {
                    let swing = (atk * 22.0).sin() * 1.15;
                    Vector3::new(swing, 0.0, -swing * 0.4)
                }
                _ => Vector3::ZERO,
            };
            self.hand_socket.set_rotation(hand_rot);
        }

        // Back socket energetic thrust rattle for Pack 1, Pack 2, Pack 3, and Pack 4 back wearables.
        if self.back_socket.is_instance_valid() {
            let back_rot = match active_kind {
                Some(
                    GearKind::SodaJetpack
                    | GearKind::FireworksPack
                    | GearKind::RecallLoopThruster
                    | GearKind::EspressoIvPack
                    | GearKind::RailCannonPack,
                ) => Vector3::new(
                    BACK_SOCKET_REST_ROT_RAD.x + (t * 38.0).sin() * 0.06,
                    0.0,
                    (t * 34.0).cos() * 0.06,
                ),
                Some(
                    GearKind::RubberDuckFloatie
                    | GearKind::BananaPeelBelt
                    | GearKind::ElasticNoodleRig
                    | GearKind::JumpPadDispenser
                    | GearKind::SockThiefCape
                    | GearKind::VelvetRopeBelt
                    | GearKind::SeesawPlankPack
                    | GearKind::StuntRampPack,
                ) => Vector3::new(
                    BACK_SOCKET_REST_ROT_RAD.x + (t * 16.0).sin() * 0.10,
                    0.0,
                    0.0,
                ),
                Some(
                    GearKind::TornadoTail
                    | GearKind::TubeManPack
                    | GearKind::StuntKitePack
                    | GearKind::PaintballSentryPack,
                ) => Vector3::new(
                    BACK_SOCKET_REST_ROT_RAD.x + (t * 24.0).sin() * 0.08,
                    (t * 20.0).cos() * 0.10,
                    0.0,
                ),
                Some(
                    GearKind::HoloHamsterPack
                    | GearKind::PocketVoidPack
                    | GearKind::BubbleWrapCape
                    | GearKind::ConveyorBeltPack
                    | GearKind::ZiplineSpoolPack
                    | GearKind::BouncyCastlePack,
                ) => Vector3::new(
                    BACK_SOCKET_REST_ROT_RAD.x + (t * 28.0).sin() * 0.04,
                    (t * 22.0).cos() * 0.05,
                    0.0,
                ),
                Some(
                    GearKind::WhoopeeCushionPack
                    | GearKind::PopcornKettlePack
                    | GearKind::ChromeToasterPack
                    | GearKind::HotPotatoBombPack,
                ) => Vector3::new(
                    BACK_SOCKET_REST_ROT_RAD.x + (t * 42.0).sin() * 0.12,
                    0.0,
                    (t * 30.0).cos() * 0.05,
                ),
                Some(GearKind::VendingMachinePack) => Vector3::new(
                    BACK_SOCKET_REST_ROT_RAD.x + (t * 32.0).sin() * 0.05,
                    0.0,
                    (t * 26.0).cos() * 0.05,
                ),
                _ => BACK_SOCKET_REST_ROT_RAD,
            };
            self.back_socket.set_rotation(back_rot);
        }

        // Subtle head & face pulse while active.
        if self.head_socket.is_instance_valid() {
            let head_rot = match active_kind {
                Some(
                    GearKind::WizardHat
                    | GearKind::CrownOfChaos
                    | GearKind::PinataSombrero
                    | GearKind::ConductorCap
                    | GearKind::TinfoilHat
                    | GearKind::TrafficWardenCap
                    | GearKind::DominoTopHat
                    | GearKind::OrbitalDishBeanie
                    | GearKind::PuppeteerBeret,
                ) => Vector3::new(0.0, (t * 6.0).sin() * 0.12, (t * 5.0).cos() * 0.08),
                Some(
                    GearKind::DiscoAfro
                    | GearKind::RoosterCrown
                    | GearKind::BeehiveWig
                    | GearKind::PinballBumperCrown
                    | GearKind::JugglerJesterCap
                    | GearKind::CuckooClockHelm,
                ) => Vector3::new((t * 12.0).sin() * 0.08, 0.0, (t * 6.0).cos() * 0.14),
                Some(
                    GearKind::BowlingHelmet
                    | GearKind::ShadowDookHeadband
                    | GearKind::MoleMinerHelmet,
                ) => Vector3::new(0.18, 0.0, 0.0),
                Some(
                    GearKind::FerretzillaHood
                    | GearKind::NanoNoodleHelmet
                    | GearKind::TeslaStaticHelmet
                    | GearKind::WifiRouterCrown
                    | GearKind::StormcloudBeanie
                    | GearKind::ChopperBeanie
                    | GearKind::VolcanoTikiCrown,
                ) => Vector3::new(
                    -0.08 + (t * 24.0).sin() * 0.06,
                    (t * 16.0).cos() * 0.05,
                    0.0,
                ),
                Some(GearKind::MimeBeret) => {
                    Vector3::new(0.0, (t * 5.0).sin() * 0.10, (t * 4.0).cos() * 0.12)
                }
                _ => Vector3::ZERO,
            };
            self.head_socket.set_rotation(head_rot);
        }
        if self.face_socket.is_instance_valid() {
            let face_rot = match active_kind {
                Some(
                    GearKind::LaserVisor
                    | GearKind::ShrinkRayGoggles
                    | GearKind::QuantumSwapShades
                    | GearKind::WatermelonSmile
                    | GearKind::HoaReadingGlasses
                    | GearKind::XRayBlueprintSpecs
                    | GearKind::Cinema3DGlasses
                    | GearKind::ArcWelderMask
                    | GearKind::ThermalLockNvgs,
                ) => Vector3::new((t * 36.0).sin() * 0.03, 0.0, 0.0),
                Some(
                    GearKind::ChronoGoggles
                    | GearKind::SnoozeSleepMask
                    | GearKind::PeriscopeVisor
                    | GearKind::OperaSniperGlasses,
                ) => Vector3::new(0.0, 0.0, (t * 4.5).sin() * 0.03),
                Some(
                    GearKind::PsiCraneVisor
                    | GearKind::PhaseShiftVisor
                    | GearKind::KaleidoscopeGoggles,
                ) => Vector3::new((t * 28.0).sin() * 0.025, (t * 18.0).cos() * 0.02, 0.0),
                Some(
                    GearKind::CryoBreathMask
                    | GearKind::PartyKazooMask
                    | GearKind::FrogTongueSnout
                    | GearKind::SudsFoamBeard,
                ) => Vector3::new((t * 38.0).sin() * 0.035, 0.0, (t * 32.0).cos() * 0.025),
                Some(
                    GearKind::MassScramblerMonocle
                    | GearKind::SpaghettiMustache
                    | GearKind::BedsheetGhostMask
                    | GearKind::AuctioneerMonocle
                    | GearKind::HypnoParadeSpecs,
                ) => Vector3::new(0.0, 0.0, (t * 6.0).sin() * 0.045),
                Some(GearKind::BubbleWandRing | GearKind::RingLightShades) => {
                    Vector3::new((t * 12.0).sin() * 0.04, 0.0, 0.0)
                }
                Some(GearKind::RedDotSpecs) => {
                    Vector3::new((t * 14.0).sin() * 0.04, (t * 19.0).cos() * 0.09, 0.0)
                }
                _ => Vector3::ZERO,
            };
            self.face_socket.set_rotation(face_rot);
        }
    }
}

#[inline]
const fn is_level_hand_tool(kind: GearKind) -> bool {
    matches!(
        kind,
        GearKind::SplatienBlaster
            | GearKind::ChronoStopwatch
            | GearKind::WormholeWand
            | GearKind::MjolnirHammer
            | GearKind::KatamariCone
            | GearKind::CheckoutScanner
            | GearKind::BoomerangDisc
            | GearKind::HyperWinchCoupler
            | GearKind::HeliumBalloonBunch
            | GearKind::CustardPiePlatter
            | GearKind::GiantFoamFinger
            | GearKind::DadBbqTongs
            | GearKind::KaraokeMic
            | GearKind::EndlessReceipt
            | GearKind::AnglerFishingRod
            | GearKind::WreckingBallCrane
            | GearKind::CometYoYo
            | GearKind::AlpineCheeseWheel
            | GearKind::BoxingGloveTrap
            | GearKind::MaestroBaton
            | GearKind::PartyDroneRemote
            | GearKind::CartoonPaintRoller
            | GearKind::TitanSlingshot
            | GearKind::ChaosSnowglobe
    )
}

#[inline]
fn single_plain(node: Gd<Node3D>) -> (GearAttachment, AnimatedPivot) {
    (GearAttachment::Single(node), AnimatedPivot::None)
}

#[inline]
fn single_pivot(parts: (Gd<Node3D>, Gd<Node3D>)) -> (GearAttachment, AnimatedPivot) {
    (GearAttachment::Single(parts.0), AnimatedPivot::Single(parts.1))
}

#[inline]
fn single_pair_pivot(parts: (Gd<Node3D>, [Gd<Node3D>; 2])) -> (GearAttachment, AnimatedPivot) {
    (GearAttachment::Single(parts.0), AnimatedPivot::Pair(parts.1))
}

#[inline]
fn four_paws_plain(
    mut build: impl FnMut(usize) -> Gd<Node3D>,
) -> (GearAttachment, AnimatedPivot) {
    (
        GearAttachment::FourPaws(std::array::from_fn(|i| build(i))),
        AnimatedPivot::None,
    )
}

#[inline]
fn four_paws_pivots(
    mut build: impl FnMut(usize) -> (Gd<Node3D>, Gd<Node3D>),
) -> (GearAttachment, AnimatedPivot) {
    let pairs: [(Gd<Node3D>, Gd<Node3D>); 4] = std::array::from_fn(|i| build(i));
    let roots = std::array::from_fn(|i| pairs[i].0.clone());
    let pivots = std::array::from_fn(|i| pairs[i].1.clone());
    (GearAttachment::FourPaws(roots), AnimatedPivot::Four(pivots))
}

/// Construct only the single requested wearable's `Node3D` subtree(s) and optional secondary pivot.
fn build_wearable_attachment(
    kind: GearKind,
    mats: &MaterialPalette,
    mc: &MeshCache,
) -> (GearAttachment, AnimatedPivot) {
    match kind {
        // Head (30)
        GearKind::RedSoloCup => single_plain(build_red_solo_cup_node(mats, mc)),
        GearKind::HardHat => single_plain(build_hard_hat_node(mats, mc)),
        GearKind::SpaceHelmet => single_plain(build_space_helmet_node(mats, mc)),
        GearKind::CaptainHat => single_plain(build_captain_hat_node(mats, mc)),
        GearKind::WizardHat => single_plain(build_wizard_hat_node(mats, mc)),
        GearKind::CrownOfChaos => single_plain(build_crown_of_chaos_node(mats, mc)),
        GearKind::DiscoAfro => single_pivot(build_disco_afro_parts(mats, mc)),
        GearKind::BowlingHelmet => single_pivot(build_bowling_helmet_parts(mats, mc)),
        GearKind::FerretzillaHood => single_plain(build_ferretzilla_hood_node(mats, mc)),
        GearKind::MimeBeret => single_plain(build_mime_beret_node(mats, mc)),
        GearKind::NanoNoodleHelmet => single_pivot(build_nano_noodle_helmet_parts(mats, mc)),
        GearKind::ShadowDookHeadband => single_plain(build_shadow_dook_headband_node(mats, mc)),
        GearKind::TeslaStaticHelmet => single_pivot(build_tesla_static_helmet_parts(mats, mc)),
        GearKind::RoosterCrown => single_plain(build_rooster_crown_node(mats, mc)),
        GearKind::PinataSombrero => single_plain(build_pinata_sombrero_node(mats, mc)),
        GearKind::ConductorCap => single_plain(build_conductor_cap_node(mats, mc)),
        GearKind::BeehiveWig => single_pivot(build_beehive_wig_parts(mats, mc)),
        GearKind::WifiRouterCrown => single_pivot(build_wifi_router_crown_parts(mats, mc)),
        GearKind::TinfoilHat => single_plain(build_tinfoil_hat_node(mats, mc)),
        GearKind::TrafficWardenCap => single_plain(build_traffic_warden_cap_node(mats, mc)),
        GearKind::PinballBumperCrown => single_pivot(build_pinball_bumper_crown_parts(mats, mc)),
        GearKind::StormcloudBeanie => single_pivot(build_stormcloud_beanie_parts(mats, mc)),
        GearKind::DominoTopHat => single_plain(build_domino_top_hat_node(mats, mc)),
        GearKind::JugglerJesterCap => single_pivot(build_juggler_jester_cap_parts(mats, mc)),
        GearKind::CuckooClockHelm => single_pivot(build_cuckoo_clock_helm_parts(mats, mc)),
        GearKind::MoleMinerHelmet => single_pivot(build_mole_miner_helmet_parts(mats, mc)),
        GearKind::OrbitalDishBeanie => single_pivot(build_orbital_dish_beanie_parts(mats, mc)),
        GearKind::PuppeteerBeret => single_pivot(build_puppeteer_beret_parts(mats, mc)),
        GearKind::ChopperBeanie => single_pivot(build_chopper_beanie_parts(mats, mc)),
        GearKind::VolcanoTikiCrown => single_pivot(build_volcano_tiki_crown_parts(mats, mc)),

        // Face (30)
        GearKind::LaserVisor => single_plain(build_laser_visor_node(mats, mc)),
        GearKind::GooglyGlasses => single_pair_pivot(build_googly_glasses_parts(mats, mc)),
        GearKind::SnorkelMask => single_plain(build_snorkel_mask_node(mats, mc)),
        GearKind::ChronoGoggles => single_pivot(build_chrono_goggles_parts(mats, mc)),
        GearKind::ShrinkRayGoggles => single_plain(build_shrink_ray_goggles_node(mats, mc)),
        GearKind::PsiCraneVisor => single_pivot(build_psi_crane_visor_parts(mats, mc)),
        GearKind::CryoBreathMask => single_plain(build_cryo_breath_mask_node(mats, mc)),
        GearKind::MassScramblerMonocle => single_pivot(build_mass_scrambler_monocle_parts(mats, mc)),
        GearKind::BubbleWandRing => single_plain(build_bubble_wand_ring_node(mats, mc)),
        GearKind::RedDotSpecs => single_plain(build_red_dot_specs_node(mats, mc)),
        GearKind::QuantumSwapShades => single_plain(build_quantum_swap_shades_node(mats, mc)),
        GearKind::PhaseShiftVisor => single_pivot(build_phase_shift_visor_parts(mats, mc)),
        GearKind::WatermelonSmile => single_plain(build_watermelon_smile_node(mats, mc)),
        GearKind::PartyKazooMask => single_pivot(build_party_kazoo_mask_parts(mats, mc)),
        GearKind::FrogTongueSnout => single_pivot(build_frog_tongue_snout_parts(mats, mc)),
        GearKind::SpaghettiMustache => single_plain(build_spaghetti_mustache_node(mats, mc)),
        GearKind::BedsheetGhostMask => single_plain(build_bedsheet_ghost_mask_node(mats, mc)),
        GearKind::SnoozeSleepMask => single_plain(build_snooze_sleep_mask_node(mats, mc)),
        GearKind::RingLightShades => single_plain(build_ring_light_shades_node(mats, mc)),
        GearKind::HoaReadingGlasses => single_plain(build_hoa_reading_glasses_node(mats, mc)),
        GearKind::KaleidoscopeGoggles => single_pivot(build_kaleidoscope_goggles_parts(mats, mc)),
        GearKind::XRayBlueprintSpecs => single_plain(build_xray_blueprint_specs_node(mats, mc)),
        GearKind::AuctioneerMonocle => single_pivot(build_auctioneer_monocle_parts(mats, mc)),
        GearKind::PeriscopeVisor => single_pivot(build_periscope_visor_parts(mats, mc)),
        GearKind::Cinema3DGlasses => single_plain(build_cinema_3d_glasses_node(mats, mc)),
        GearKind::ArcWelderMask => single_pivot(build_arc_welder_mask_parts(mats, mc)),
        GearKind::OperaSniperGlasses => single_plain(build_opera_sniper_glasses_node(mats, mc)),
        GearKind::SudsFoamBeard => single_pivot(build_suds_foam_beard_parts(mats, mc)),
        GearKind::HypnoParadeSpecs => single_pair_pivot(build_hypno_parade_specs_parts(mats, mc)),
        GearKind::ThermalLockNvgs => single_pivot(build_thermal_lock_nvgs_parts(mats, mc)),

        // Back (30)
        GearKind::SodaJetpack => single_plain(build_soda_jetpack_node(mats, mc)),
        GearKind::RubberDuckFloatie => single_plain(build_rubber_duck_floatie_node(mats, mc)),
        GearKind::MagnetPack => single_pivot(build_magnet_pack_parts(mats, mc)),
        GearKind::GliderWings => single_pair_pivot(build_glider_wings_parts(mats, mc)),
        GearKind::FireworksPack => single_plain(build_fireworks_pack_node(mats, mc)),
        GearKind::BananaPeelBelt => single_plain(build_banana_peel_belt_node(mats, mc)),
        GearKind::TornadoTail => single_pivot(build_tornado_tail_parts(mats, mc)),
        GearKind::HoloHamsterPack => single_pivot(build_holo_hamster_pack_parts(mats, mc)),
        GearKind::WhoopeeCushionPack => single_pivot(build_whoopee_cushion_pack_parts(mats, mc)),
        GearKind::VendingMachinePack => single_plain(build_vending_machine_pack_node(mats, mc)),
        GearKind::RecallLoopThruster => single_pivot(build_recall_loop_thruster_parts(mats, mc)),
        GearKind::ElasticNoodleRig => single_plain(build_elastic_noodle_rig_node(mats, mc)),
        GearKind::JumpPadDispenser => single_plain(build_jump_pad_dispenser_node(mats, mc)),
        GearKind::PocketVoidPack => single_pivot(build_pocket_void_pack_parts(mats, mc)),
        GearKind::PopcornKettlePack => single_pivot(build_popcorn_kettle_pack_parts(mats, mc)),
        GearKind::TubeManPack => single_pivot(build_tube_man_pack_parts(mats, mc)),
        GearKind::BubbleWrapCape => single_plain(build_bubble_wrap_cape_node(mats, mc)),
        GearKind::EspressoIvPack => single_plain(build_espresso_iv_pack_node(mats, mc)),
        GearKind::SockThiefCape => single_plain(build_sock_thief_cape_node(mats, mc)),
        GearKind::VelvetRopeBelt => single_plain(build_velvet_rope_belt_node(mats, mc)),
        GearKind::SeesawPlankPack => single_pivot(build_seesaw_plank_pack_parts(mats, mc)),
        GearKind::ConveyorBeltPack => single_pivot(build_conveyor_belt_pack_parts(mats, mc)),
        GearKind::ChromeToasterPack => single_pivot(build_chrome_toaster_pack_parts(mats, mc)),
        GearKind::StuntKitePack => single_pivot(build_stunt_kite_pack_parts(mats, mc)),
        GearKind::ZiplineSpoolPack => single_pivot(build_zipline_spool_pack_parts(mats, mc)),
        GearKind::PaintballSentryPack => single_pivot(build_paintball_sentry_pack_parts(mats, mc)),
        GearKind::StuntRampPack => single_plain(build_stunt_ramp_pack_node(mats, mc)),
        GearKind::BouncyCastlePack => single_pivot(build_bouncy_castle_pack_parts(mats, mc)),
        GearKind::HotPotatoBombPack => single_pivot(build_hot_potato_bomb_pack_parts(mats, mc)),
        GearKind::RailCannonPack => single_pivot(build_rail_cannon_pack_parts(mats, mc)),

        // Paws (30 × 4 paws)
        GearKind::YellowRollerSkates => four_paws_plain(|_| build_roller_skate_node(mats, mc)),
        GearKind::SpringBoots => four_paws_plain(|_| build_spring_boot_node(mats, mc)),
        GearKind::MoonFlippers => four_paws_plain(|_| build_moon_flipper_node(mats, mc)),
        GearKind::GravityBoots => four_paws_plain(|_| build_gravity_boot_node(mats, mc)),
        GearKind::MachSneakers => four_paws_plain(|_| build_mach_sneaker_node(mats, mc)),
        GearKind::TectonicGreaves => four_paws_plain(|_| build_tectonic_greave_node(mats, mc)),
        GearKind::ClownShoes => four_paws_plain(|_| build_clown_shoe_node(mats, mc)),
        GearKind::SnapBrickSlippers => four_paws_plain(|i| build_snap_brick_slipper_node(i, mats, mc)),
        GearKind::RoombaPaws => four_paws_pivots(|_| build_roomba_paw_parts(mats, mc)),
        GearKind::ShoelaceSneakers => four_paws_plain(|_| build_shoelace_sneaker_node(mats, mc)),
        GearKind::MagClingWalkers => four_paws_plain(|_| build_mag_cling_walker_node(mats, mc)),
        GearKind::HorizonFlipperPaws => four_paws_plain(|_| build_horizon_flipper_paw_node(mats, mc)),
        GearKind::ZeroFrictionBooties => four_paws_plain(|_| build_zero_friction_bootie_node(mats, mc)),
        GearKind::HardLightPaws => four_paws_plain(|_| build_hard_light_paw_node(mats, mc)),
        GearKind::SharkChompSlippers => four_paws_plain(|_| build_shark_chomp_slipper_node(mats, mc)),
        GearKind::JackInBoxClogs => four_paws_plain(|_| build_jack_in_box_clog_node(mats, mc)),
        GearKind::WaffleIronStompers => four_paws_plain(|_| build_waffle_iron_stomper_node(mats, mc)),
        GearKind::DadSocksSandals => four_paws_plain(|_| build_dad_socks_sandals_node(mats, mc)),
        GearKind::WetCementBoots => four_paws_plain(|_| build_wet_cement_boot_node(mats, mc)),
        GearKind::DiggingPaws => four_paws_plain(|_| build_digging_paw_node(mats, mc)),
        GearKind::IceRinkBlades => four_paws_plain(|_| build_ice_rink_blade_node(mats, mc)),
        GearKind::SuctionOctoPaws => four_paws_plain(|_| build_suction_octo_paw_node(mats, mc)),
        GearKind::QuicksandSandals => four_paws_plain(|_| build_quicksand_sandal_node(mats, mc)),
        GearKind::VelcroStackSocks => four_paws_plain(|_| build_velcro_stack_sock_node(mats, mc)),
        GearKind::MeteorCraterBoots => four_paws_plain(|_| build_meteor_crater_boot_node(mats, mc)),
        GearKind::TapDanceOxfords => four_paws_plain(|_| build_tap_dance_oxford_node(mats, mc)),
        GearKind::CoasterLoopSkates => four_paws_plain(|_| build_coaster_loop_skate_node(mats, mc)),
        GearKind::CircusStiltPaws => four_paws_pivots(|_| build_circus_stilt_paw_parts(mats, mc)),
        GearKind::PinballFlipperShoes => four_paws_plain(|i| build_pinball_flipper_shoe_node(i, mats, mc)),
        GearKind::BubbleElevatorBoots => four_paws_plain(|_| build_bubble_elevator_boot_node(mats, mc)),

        // Hand (30)
        GearKind::GoldenLadle => single_plain(build_golden_ladle_node(mats, mc)),
        GearKind::LeafBlower => single_plain(build_leaf_blower_node(mats, mc)),
        GearKind::TubaHorn => single_plain(build_tuba_horn_node(mats, mc)),
        GearKind::GrapplePlunger => single_plain(build_grapple_plunger_node(mats, mc)),
        GearKind::ChronoStopwatch => single_pivot(build_chrono_stopwatch_parts(mats, mc)),
        GearKind::SplatienBlaster => single_plain(build_splatien_blaster_node(mats, mc)),
        GearKind::WormholeWand => single_pivot(build_wormhole_wand_parts(mats, mc)),
        GearKind::MjolnirHammer => single_plain(build_mjolnir_hammer_node(mats, mc)),
        GearKind::KatamariCone => single_pivot(build_katamari_cone_parts(mats, mc)),
        GearKind::CheckoutScanner => single_plain(build_checkout_scanner_node(mats, mc)),
        GearKind::BoomerangDisc => single_pivot(build_boomerang_disc_hand_parts(mats, mc)),
        GearKind::HyperWinchCoupler => single_pivot(build_hyper_winch_coupler_parts(mats, mc)),
        GearKind::HeliumBalloonBunch => single_pivot(build_helium_balloon_bunch_parts(mats, mc)),
        GearKind::CustardPiePlatter => single_plain(build_custard_pie_platter_node(mats, mc)),
        GearKind::RubberChicken => single_plain(build_rubber_chicken_node(mats, mc)),
        GearKind::GiantFoamFinger => single_plain(build_giant_foam_finger_node(mats, mc)),
        GearKind::DadBbqTongs => single_pair_pivot(build_dad_bbq_tongs_parts(mats, mc)),
        GearKind::KaraokeMic => single_pivot(build_karaoke_mic_parts(mats, mc)),
        GearKind::TaxAuditBriefcase => single_plain(build_tax_audit_briefcase_node(mats, mc)),
        GearKind::EndlessReceipt => single_pivot(build_endless_receipt_parts(mats, mc)),
        GearKind::AnglerFishingRod => single_pivot(build_angler_fishing_rod_parts(mats, mc)),
        GearKind::WreckingBallCrane => single_pivot(build_wrecking_ball_crane_parts(mats, mc)),
        GearKind::CometYoYo => single_pivot(build_comet_yoyo_parts(mats, mc)),
        GearKind::AlpineCheeseWheel => single_pivot(build_alpine_cheese_wheel_parts(mats, mc)),
        GearKind::BoxingGloveTrap => single_pivot(build_boxing_glove_trap_parts(mats, mc)),
        GearKind::MaestroBaton => single_pivot(build_maestro_baton_parts(mats, mc)),
        GearKind::PartyDroneRemote => single_pivot(build_party_drone_remote_parts(mats, mc)),
        GearKind::CartoonPaintRoller => single_pivot(build_cartoon_paint_roller_parts(mats, mc)),
        GearKind::TitanSlingshot => single_pivot(build_titan_slingshot_parts(mats, mc)),
        GearKind::ChaosSnowglobe => single_pivot(build_chaos_snowglobe_parts(mats, mc)),
    }
}

/// Animate the secondary pivot(s) of a single currently mounted wearable in O(1) with zero allocs.
fn animate_mounted_pivot(mounted: &mut MountedWearable, t: f32, active_kind: Option<GearKind>) {
    let active = active_kind == Some(mounted.kind);
    match (mounted.kind, &mut mounted.pivot) {
        // Pack 1 & Pack 2 pivots
        (GearKind::GooglyGlasses, AnimatedPivot::Pair(pupils)) => {
            let freq = if active { 18.0 } else { 5.5 };
            let rad = if active { 0.022 } else { 0.011 };
            for (i, pupil) in pupils.iter_mut().enumerate() {
                if !pupil.is_instance_valid() {
                    continue;
                }
                let side = if i == 0 { 1.0_f32 } else { -1.0_f32 };
                let ph = t * freq + i as f32 * 1.9;
                pupil.set_position(Vector3::new(
                    side * 0.058 + ph.cos() * rad,
                    0.004 + ph.sin() * rad,
                    0.036,
                ));
            }
        }
        (GearKind::GliderWings, AnimatedPivot::Pair(wings)) => {
            let flap = if active {
                (t * 11.0).sin() * 0.42
            } else {
                (t * 2.4).sin() * 0.06
            };
            for (i, wing) in wings.iter_mut().enumerate() {
                if !wing.is_instance_valid() {
                    continue;
                }
                let side = if i == 0 { 1.0_f32 } else { -1.0_f32 };
                wing.set_rotation(Vector3::new(0.0, 0.0, side * flap));
            }
        }
        (GearKind::MagnetPack, AnimatedPivot::Single(core)) if core.is_instance_valid() => {
            let s = if active {
                1.0 + (t * 22.0).sin() * 0.38
            } else {
                1.0 + (t * 3.2).sin() * 0.10
            };
            core.set_scale(Vector3::splat(s));
        }
        (GearKind::ChronoGoggles, AnimatedPivot::Single(dial)) if dial.is_instance_valid() => {
            let rate = if active { -0.65 } else { 2.2 };
            dial.set_rotation(Vector3::new(t * rate, 0.0, 0.0));
        }
        (GearKind::ChronoStopwatch, AnimatedPivot::Single(hand)) if hand.is_instance_valid() => {
            if !active {
                hand.set_rotation(Vector3::new(0.0, -t * 3.2, 0.0));
            }
        }
        (GearKind::DiscoAfro, AnimatedPivot::Single(ball)) if ball.is_instance_valid() => {
            let spin = if active { t * 9.5 } else { t * 2.2 };
            let bob = if active { (t * 14.0).sin() * 0.035 } else { 0.0 };
            ball.set_position(Vector3::new(0.21, 0.38 + bob, 0.02));
            ball.set_rotation(Vector3::new(0.0, spin, 0.0));
        }
        (GearKind::BowlingHelmet, AnimatedPivot::Single(shell)) if shell.is_instance_valid() => {
            let rot_x = if active { t * 16.0 } else { 0.0 };
            shell.set_rotation(Vector3::new(rot_x, 0.0, 0.0));
        }
        (GearKind::TornadoTail, AnimatedPivot::Single(rotor)) if rotor.is_instance_valid() => {
            let spin = if active { t * 26.0 } else { t * 4.5 };
            rotor.set_rotation(Vector3::new(0.0, 0.0, spin));
        }
        (GearKind::PsiCraneVisor, AnimatedPivot::Single(gem)) if gem.is_instance_valid() => {
            let pulse = if active {
                1.18 + (t * 20.0).sin() * 0.24
            } else {
                1.0 + (t * 3.0).sin() * 0.08
            };
            let spin = if active { t * 10.0 } else { t * 1.4 };
            gem.set_scale(Vector3::splat(pulse));
            gem.set_rotation(Vector3::new(0.0, 0.0, spin));
        }
        (GearKind::MassScramblerMonocle, AnimatedPivot::Single(lens))
            if lens.is_instance_valid() =>
        {
            let spin = if active { t * 12.0 } else { t * 1.6 };
            let scale = if active {
                1.08 + (t * 16.0).sin() * 0.14
            } else {
                1.0
            };
            lens.set_rotation(Vector3::new(0.0, 0.0, spin));
            lens.set_scale(Vector3::splat(scale));
        }
        (GearKind::HoloHamsterPack, AnimatedPivot::Single(core)) if core.is_instance_valid() => {
            let rate = if active { 14.0 } else { 2.8 };
            let pulse = if active {
                1.12 + (t * 20.0).sin() * 0.20
            } else {
                1.0 + (t * 3.5).sin() * 0.07
            };
            core.set_rotation(Vector3::new(t * rate, t * rate * 0.72, 0.0));
            core.set_scale(Vector3::splat(pulse));
        }
        (GearKind::WhoopeeCushionPack, AnimatedPivot::Single(cushion))
            if cushion.is_instance_valid() =>
        {
            let squish = if active {
                (t * 36.0).sin() * 0.22
            } else {
                (t * 3.0).sin() * 0.04
            };
            cushion.set_scale(Vector3::new(
                1.0 + squish,
                1.0 - squish * 0.75,
                1.0 - squish * 0.65,
            ));
        }
        (GearKind::RoombaPaws, AnimatedPivot::Four(sweepers)) => {
            let rate = if active { 28.0 } else { 5.5 };
            for (i, sweeper) in sweepers.iter_mut().enumerate() {
                if !sweeper.is_instance_valid() {
                    continue;
                }
                let dir = if i % 2 == 0 { 1.0_f32 } else { -1.0_f32 };
                sweeper.set_rotation(Vector3::new(0.0, t * rate * dir, 0.0));
            }
        }
        (GearKind::WormholeWand, AnimatedPivot::Single(tip)) if tip.is_instance_valid() => {
            let rate = if active { 16.0 } else { 3.2 };
            tip.set_rotation(Vector3::new(t * rate * 0.65, t * rate * 0.45, t * rate));
        }
        (GearKind::KatamariCone, AnimatedPivot::Single(swirl)) if swirl.is_instance_valid() => {
            let rate = if active { 18.0 } else { 3.4 };
            let puff = if active {
                1.14 + (t * 14.0).sin() * 0.14
            } else {
                1.0 + (t * 2.6).sin() * 0.04
            };
            swirl.set_rotation(Vector3::new(0.0, 0.0, t * rate));
            swirl.set_scale(Vector3::splat(puff));
        }

        // Pack 3 pivots
        (GearKind::NanoNoodleHelmet, AnimatedPivot::Single(orbit)) if orbit.is_instance_valid() => {
            let rate = if active { 16.0 } else { 3.2 };
            orbit.set_rotation(Vector3::new(t * rate * 0.6, t * rate, 0.0));
        }
        (GearKind::TeslaStaticHelmet, AnimatedPivot::Single(orb)) if orb.is_instance_valid() => {
            let rate = if active { 24.0 } else { 3.6 };
            let pulse = if active {
                1.18 + (t * 28.0).sin() * 0.22
            } else {
                1.0 + (t * 4.0).sin() * 0.06
            };
            orb.set_rotation(Vector3::new(0.0, t * rate, 0.0));
            orb.set_scale(Vector3::splat(pulse));
        }
        (GearKind::BeehiveWig, AnimatedPivot::Single(bees)) if bees.is_instance_valid() => {
            let rate = if active { 12.0 } else { 2.8 };
            let bob = (t * if active { 16.0 } else { 4.2 }).sin() * 0.025;
            bees.set_position(Vector3::new(0.0, 0.255 + bob, -0.012));
            bees.set_rotation(Vector3::new(0.0, t * rate, 0.0));
        }
        (GearKind::WifiRouterCrown, AnimatedPivot::Single(sig)) if sig.is_instance_valid() => {
            let s = if active {
                0.75 + (t * 14.0).sin().abs() * 0.65
            } else {
                0.95 + (t * 3.0).sin() * 0.12
            };
            sig.set_scale(Vector3::splat(s));
        }
        (GearKind::PhaseShiftVisor, AnimatedPivot::Single(bar)) if bar.is_instance_valid() => {
            let rate = if active { 14.0 } else { 2.8 };
            bar.set_position(Vector3::new((t * rate).sin() * 0.082, 0.006, 0.042));
        }
        (GearKind::PartyKazooMask, AnimatedPivot::Single(roll)) if roll.is_instance_valid() => {
            let stretch = if active {
                2.4 + (t * 28.0).sin() * 0.35
            } else {
                1.0 + (t * 3.0).sin() * 0.06
            };
            roll.set_scale(Vector3::new(1.0, 1.0, stretch));
        }
        (GearKind::FrogTongueSnout, AnimatedPivot::Single(curl)) if curl.is_instance_valid() => {
            let stretch = if active {
                2.6 + (t * 20.0).sin() * 0.40
            } else {
                1.0 + (t * 2.5).sin() * 0.08
            };
            curl.set_scale(Vector3::new(1.0, 1.0, stretch));
        }
        (GearKind::RecallLoopThruster, AnimatedPivot::Single(spool))
            if spool.is_instance_valid() =>
        {
            let rate = if active { -22.0 } else { -3.0 };
            spool.set_rotation(Vector3::new(0.0, 0.0, t * rate));
        }
        (GearKind::PocketVoidPack, AnimatedPivot::Single(ring)) if ring.is_instance_valid() => {
            let rate = if active { 16.0 } else { 2.6 };
            let scale = if active {
                1.22 + (t * 18.0).sin() * 0.18
            } else {
                1.0 + (t * 2.4).sin() * 0.05
            };
            ring.set_rotation(Vector3::new(t * rate * 0.55, t * rate * 0.35, t * rate));
            ring.set_scale(Vector3::splat(scale));
        }
        (GearKind::PopcornKettlePack, AnimatedPivot::Single(lid)) if lid.is_instance_valid() => {
            let hop = if active {
                (t * 28.0).sin().abs() * 0.075
            } else {
                (t * 4.5).sin().abs() * 0.014
            };
            let tilt = if active { (t * 22.0).cos() * 0.24 } else { 0.0 };
            lid.set_position(Vector3::new(0.0, 0.235 + hop, -0.05));
            lid.set_rotation(Vector3::new(0.0, 0.0, tilt));
        }
        (GearKind::TubeManPack, AnimatedPivot::Single(fan)) if fan.is_instance_valid() => {
            let rate = if active { 32.0 } else { 7.5 };
            fan.set_rotation(Vector3::new(0.0, 0.0, t * rate));
        }
        (GearKind::BoomerangDisc, AnimatedPivot::Single(disc)) if disc.is_instance_valid() => {
            let rate = if active { 26.0 } else { 3.0 };
            disc.set_rotation(Vector3::new(0.0, t * rate, 0.0));
        }
        (GearKind::HyperWinchCoupler, AnimatedPivot::Single(drum)) if drum.is_instance_valid() => {
            let rate = if active { 24.0 } else { 2.5 };
            drum.set_rotation(Vector3::new(t * rate, 0.0, 0.0));
        }
        (GearKind::HeliumBalloonBunch, AnimatedPivot::Single(bouquet))
            if bouquet.is_instance_valid() =>
        {
            let amp = if active { 0.16 } else { 0.07 };
            let freq = if active { 8.0 } else { 2.4 };
            bouquet.set_rotation(Vector3::new(
                (t * freq).sin() * amp,
                0.0,
                (t * freq * 0.82).cos() * amp,
            ));
        }
        (GearKind::DadBbqTongs, AnimatedPivot::Pair(arms)) => {
            let snap = if active {
                (t * 28.0).sin().abs() * 0.22
            } else {
                (t * 3.0).sin().abs() * 0.05
            };
            for (i, arm) in arms.iter_mut().enumerate() {
                if !arm.is_instance_valid() {
                    continue;
                }
                let side = if i == 0 { 1.0_f32 } else { -1.0_f32 };
                arm.set_rotation(Vector3::new(0.0, -side * snap, 0.0));
            }
        }
        (GearKind::KaraokeMic, AnimatedPivot::Single(ring)) if ring.is_instance_valid() => {
            let pulse = if active {
                1.22 + (t * 16.0).sin() * 0.28
            } else {
                1.0 + (t * 3.0).sin() * 0.06
            };
            ring.set_scale(Vector3::splat(pulse));
        }
        (GearKind::EndlessReceipt, AnimatedPivot::Single(tail)) if tail.is_instance_valid() => {
            let freq = if active { 18.0 } else { 3.2 };
            let amp = if active { 0.42 } else { 0.10 };
            tail.set_rotation(Vector3::new(
                (t * freq * 0.7).sin() * amp * 0.5,
                (t * freq).sin() * amp,
                0.0,
            ));
        }

        // Pack 4A pivots
        (GearKind::PinballBumperCrown, AnimatedPivot::Single(ring))
            if ring.is_instance_valid() =>
        {
            let rate = if active { 18.0 } else { 2.8 };
            let pulse = if active {
                1.14 + (t * 26.0).sin() * 0.18
            } else {
                1.0 + (t * 3.5).sin() * 0.04
            };
            ring.set_rotation(Vector3::new(0.0, t * rate, 0.0));
            ring.set_scale(Vector3::splat(pulse));
        }
        (GearKind::StormcloudBeanie, AnimatedPivot::Single(bolt)) if bolt.is_instance_valid() => {
            let sway = (t * if active { 22.0 } else { 3.2 }).sin() * if active { 0.28 } else { 0.10 };
            let pulse = if active {
                1.16 + (t * 30.0).sin().abs() * 0.24
            } else {
                1.0 + (t * 4.0).sin() * 0.05
            };
            bolt.set_rotation(Vector3::new(0.0, 0.0, sway));
            bolt.set_scale(Vector3::splat(pulse));
        }
        (GearKind::JugglerJesterCap, AnimatedPivot::Single(orbs)) if orbs.is_instance_valid() => {
            let rate = if active { 11.0 } else { 3.0 };
            let bob = (t * rate * 1.4).sin() * if active { 0.045 } else { 0.020 };
            orbs.set_position(Vector3::new(0.0, 0.39 + bob, 0.0));
            orbs.set_rotation(Vector3::new((t * rate * 0.6).sin() * 0.25, t * rate, 0.0));
        }
        (GearKind::CuckooClockHelm, AnimatedPivot::Single(bird)) if bird.is_instance_valid() => {
            let pop = if active {
                (t * 14.0).sin().abs() * 0.095
            } else {
                (t * 2.8).sin().abs() * 0.022
            };
            let wag = (t * if active { 18.0 } else { 4.2 }).sin() * if active { 0.38 } else { 0.12 };
            bird.set_position(Vector3::new(0.0, 0.265, 0.148 + pop));
            bird.set_rotation(Vector3::new((t * 8.0).sin() * 0.12, wag, 0.0));
        }
        (GearKind::MoleMinerHelmet, AnimatedPivot::Single(tip)) if tip.is_instance_valid() => {
            let rate = if active { 32.0 } else { 5.5 };
            tip.set_rotation(Vector3::new(0.0, t * rate, 0.0));
        }
        (GearKind::OrbitalDishBeanie, AnimatedPivot::Single(emitter))
            if emitter.is_instance_valid() =>
        {
            let yaw = (t * if active { 8.5 } else { 1.8 }).sin() * if active { 0.55 } else { 0.32 };
            let pitch = 0.42 + (t * if active { 12.0 } else { 2.4 }).cos() * 0.08;
            emitter.set_rotation(Vector3::new(pitch, yaw, 0.0));
        }
        (GearKind::PuppeteerBeret, AnimatedPivot::Single(bar)) if bar.is_instance_valid() => {
            let freq = if active { 9.5 } else { 2.6 };
            let amp = if active { 0.32 } else { 0.12 };
            bar.set_rotation(Vector3::new(
                (t * freq).sin() * amp,
                (t * freq * 0.6).cos() * amp * 0.7,
                (t * freq * 0.85).cos() * amp,
            ));
        }
        (GearKind::ChopperBeanie, AnimatedPivot::Single(rotor)) if rotor.is_instance_valid() => {
            let rate = if active { 38.0 } else { 9.5 };
            rotor.set_rotation(Vector3::new(0.0, t * rate, 0.0));
        }
        (GearKind::VolcanoTikiCrown, AnimatedPivot::Single(core)) if core.is_instance_valid() => {
            let rate = if active { 9.0 } else { 2.2 };
            let pulse = if active {
                1.18 + (t * 20.0).sin() * 0.22
            } else {
                1.0 + (t * 3.6).sin() * 0.08
            };
            core.set_rotation(Vector3::new(0.0, t * rate, 0.0));
            core.set_scale(Vector3::splat(pulse));
        }
        (GearKind::KaleidoscopeGoggles, AnimatedPivot::Single(ring))
            if ring.is_instance_valid() =>
        {
            let rate = if active { 14.0 } else { 2.8 };
            ring.set_rotation(Vector3::new(t * rate * 0.45, t * rate, t * rate * 0.30));
        }
        (GearKind::AuctioneerMonocle, AnimatedPivot::Single(tag)) if tag.is_instance_valid() => {
            let freq = if active { 16.0 } else { 3.0 };
            let amp = if active { 0.34 } else { 0.10 };
            tag.set_rotation(Vector3::new(
                0.0,
                (t * freq * 0.7).sin() * amp * 0.6,
                (t * freq).sin() * amp,
            ));
        }
        (GearKind::PeriscopeVisor, AnimatedPivot::Single(head)) if head.is_instance_valid() => {
            let freq = if active { 8.0 } else { 1.6 };
            let amp = if active { 0.85 } else { 0.48 };
            head.set_rotation(Vector3::new(0.0, (t * freq).sin() * amp, 0.0));
        }
        (GearKind::ArcWelderMask, AnimatedPivot::Single(slit)) if slit.is_instance_valid() => {
            let flicker = if active {
                1.18 + (t * 44.0).sin().abs() * 0.32
            } else {
                1.0 + (t * 5.0).sin() * 0.08
            };
            slit.set_scale(Vector3::new(1.0 + (flicker - 1.0) * 0.3, flicker, 1.0));
        }
        (GearKind::SudsFoamBeard, AnimatedPivot::Single(cluster))
            if cluster.is_instance_valid() =>
        {
            let freq = if active { 16.0 } else { 3.2 };
            let amp = if active { 0.14 } else { 0.05 };
            let puff = 1.0 + (t * freq).sin() * amp;
            cluster.set_scale(Vector3::new(puff, 1.0 - (puff - 1.0) * 0.5, puff));
            cluster.set_rotation(Vector3::new(0.0, 0.0, (t * freq * 0.8).cos() * amp));
        }
        (GearKind::HypnoParadeSpecs, AnimatedPivot::Pair(swirls)) => {
            let rate = if active { 18.0 } else { 4.2 };
            for (i, swirl) in swirls.iter_mut().enumerate() {
                if !swirl.is_instance_valid() {
                    continue;
                }
                let dir = if i == 0 { 1.0_f32 } else { -1.0_f32 };
                swirl.set_rotation(Vector3::new(0.0, 0.0, t * rate * dir));
            }
        }
        (GearKind::ThermalLockNvgs, AnimatedPivot::Single(optics))
            if optics.is_instance_valid() =>
        {
            let pulse = if active {
                1.08 + (t * 24.0).sin() * 0.10
            } else {
                1.0 + (t * 3.8).sin() * 0.03
            };
            optics.set_scale(Vector3::splat(pulse));
        }
        (GearKind::SeesawPlankPack, AnimatedPivot::Single(plank)) if plank.is_instance_valid() => {
            let freq = if active { 14.0 } else { 2.6 };
            let amp = if active { 0.42 } else { 0.16 };
            plank.set_rotation(Vector3::new(0.0, 0.0, (t * freq).sin() * amp));
        }
        (GearKind::ConveyorBeltPack, AnimatedPivot::Single(roller))
            if roller.is_instance_valid() =>
        {
            let rate = if active { 26.0 } else { 4.8 };
            roller.set_rotation(Vector3::new(t * rate, 0.0, 0.0));
        }
        (GearKind::ChromeToasterPack, AnimatedPivot::Single(toast))
            if toast.is_instance_valid() =>
        {
            let hop = if active {
                (t * 24.0).sin().abs() * 0.095
            } else {
                (t * 3.8).sin().abs() * 0.022
            };
            let wobble =
                (t * if active { 18.0 } else { 4.2 }).cos() * if active { 0.16 } else { 0.05 };
            toast.set_position(Vector3::new(0.0, 0.255 + hop, -0.055));
            toast.set_rotation(Vector3::new(0.0, 0.0, wobble));
        }
        (GearKind::StuntKitePack, AnimatedPivot::Single(kite)) if kite.is_instance_valid() => {
            let freq = if active { 8.5 } else { 2.4 };
            let amp = if active { 0.28 } else { 0.10 };
            kite.set_rotation(Vector3::new(
                -0.38 + (t * freq * 0.7).sin() * amp * 0.5,
                (t * freq).sin() * amp,
                (t * freq * 0.9).cos() * amp,
            ));
        }
        (GearKind::ZiplineSpoolPack, AnimatedPivot::Single(reels)) if reels.is_instance_valid() => {
            let rate = if active { 28.0 } else { 3.6 };
            reels.set_rotation(Vector3::new(t * rate, 0.0, 0.0));
        }

        // Pack 4B pivots
        (GearKind::PaintballSentryPack, AnimatedPivot::Single(turret))
            if turret.is_instance_valid() =>
        {
            let yaw = (t * if active { 10.0 } else { 2.2 }).sin() * if active { 0.72 } else { 0.42 };
            let recoil = if active { (t * 28.0).sin() * 0.12 } else { 0.0 };
            turret.set_rotation(Vector3::new(recoil, yaw, 0.0));
        }
        (GearKind::BouncyCastlePack, AnimatedPivot::Single(pad)) if pad.is_instance_valid() => {
            let freq = if active { 18.0 } else { 3.2 };
            let amp = if active { 0.16 } else { 0.05 };
            let squish = (t * freq).sin() * amp;
            pad.set_scale(Vector3::new(
                1.0 + squish,
                1.0 - squish * 0.7,
                1.0 + squish * 0.5,
            ));
        }
        (GearKind::HotPotatoBombPack, AnimatedPivot::Single(spark))
            if spark.is_instance_valid() =>
        {
            let rate = if active { 28.0 } else { 6.5 };
            let pulse = if active {
                1.25 + (t * 32.0).sin() * 0.35
            } else {
                1.0 + (t * 8.0).sin() * 0.16
            };
            spark.set_rotation(Vector3::new(0.0, 0.0, t * rate));
            spark.set_scale(Vector3::splat(pulse));
        }
        (GearKind::RailCannonPack, AnimatedPivot::Single(coil)) if coil.is_instance_valid() => {
            let pulse = if active {
                1.14 + (t * 30.0).sin() * 0.18
            } else {
                1.0 + (t * 4.5).sin() * 0.05
            };
            coil.set_scale(Vector3::new(1.0 + (pulse - 1.0) * 0.6, pulse, pulse));
        }
        (GearKind::CircusStiltPaws, AnimatedPivot::Four(pegs)) => {
            let stretch = if active {
                1.55 + (t * 8.0).sin() * 0.08
            } else {
                1.0
            };
            for peg in pegs {
                if peg.is_instance_valid() {
                    peg.set_scale(Vector3::new(1.0, stretch, 1.0));
                }
            }
        }
        (GearKind::AnglerFishingRod, AnimatedPivot::Single(bobber))
            if bobber.is_instance_valid() =>
        {
            let freq = if active { 14.0 } else { 3.4 };
            let amp = if active { 0.42 } else { 0.16 };
            bobber.set_rotation(Vector3::new(
                (t * freq * 0.85).sin() * amp,
                0.0,
                (t * freq).cos() * amp,
            ));
        }
        (GearKind::WreckingBallCrane, AnimatedPivot::Single(pendulum))
            if pendulum.is_instance_valid() =>
        {
            let freq = if active { 9.5 } else { 2.8 };
            let amp = if active { 0.68 } else { 0.24 };
            pendulum.set_rotation(Vector3::new(0.0, 0.0, (t * freq).sin() * amp));
        }
        (GearKind::CometYoYo, AnimatedPivot::Single(disc)) if disc.is_instance_valid() => {
            let spin = if active { 34.0 } else { 7.5 };
            let sway = (t * if active { 10.0 } else { 3.0 }).sin() * if active { 0.22 } else { 0.08 };
            disc.set_rotation(Vector3::new(t * spin, 0.0, sway));
        }
        (GearKind::AlpineCheeseWheel, AnimatedPivot::Single(spin)) if spin.is_instance_valid() => {
            let rate = if active { 20.0 } else { 2.8 };
            spin.set_rotation(Vector3::new(t * rate, 0.0, 0.0));
        }
        (GearKind::BoxingGloveTrap, AnimatedPivot::Single(arm)) if arm.is_instance_valid() => {
            let stretch = if active {
                1.45 + (t * 22.0).sin().abs() * 0.45
            } else {
                1.0 + (t * 3.6).sin() * 0.06
            };
            arm.set_scale(Vector3::new(1.0, 1.0, stretch));
        }
        (GearKind::MaestroBaton, AnimatedPivot::Single(tip)) if tip.is_instance_valid() => {
            let rate = if active { 16.0 } else { 3.5 };
            let pulse = if active {
                1.24 + (t * 18.0).sin() * 0.22
            } else {
                1.0 + (t * 3.5).sin() * 0.07
            };
            tip.set_rotation(Vector3::new(t * rate * 0.5, t * rate, 0.0));
            tip.set_scale(Vector3::splat(pulse));
        }
        (GearKind::PartyDroneRemote, AnimatedPivot::Single(beacon))
            if beacon.is_instance_valid() =>
        {
            let rate = if active { 16.0 } else { 3.6 };
            let pulse = if active {
                1.20 + (t * 20.0).sin() * 0.22
            } else {
                1.0 + (t * 4.0).sin() * 0.08
            };
            beacon.set_rotation(Vector3::new(0.0, t * rate, 0.0));
            beacon.set_scale(Vector3::splat(pulse));
        }
        (GearKind::CartoonPaintRoller, AnimatedPivot::Single(drum))
            if drum.is_instance_valid() =>
        {
            let rate = if active { 24.0 } else { 3.5 };
            drum.set_rotation(Vector3::new(t * rate, 0.0, 0.0));
        }
        (GearKind::TitanSlingshot, AnimatedPivot::Single(pouch)) if pouch.is_instance_valid() => {
            let pull = if active {
                1.35 + (t * 16.0).sin().abs() * 0.40
            } else {
                1.0 + (t * 2.8).sin() * 0.06
            };
            pouch.set_scale(Vector3::new(1.0, 1.0, pull));
        }
        (GearKind::ChaosSnowglobe, AnimatedPivot::Single(swirl)) if swirl.is_instance_valid() => {
            let rate = if active { 16.0 } else { 2.8 };
            let tilt = (t * if active { 14.0 } else { 2.2 }).sin() * if active { 0.35 } else { 0.10 };
            swirl.set_rotation(Vector3::new(tilt, t * rate, 0.0));
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::mesh_batch::transform_point_yxz;

    #[test]
    fn golden_ladle_handle_connects_into_bowl() {
        let tip = transform_point_yxz(
            LADLE_HANDLE_POS,
            [LADLE_HANDLE_ROT_X_RAD, 0.0, 0.0],
            [0.0, LADLE_HANDLE_LEN_M * 0.5, 0.0],
        );
        // `sphere_12x6` has radius 0.5 and height 1.0, so semi-axes are scale * 0.5.
        let nx = (tip[0] - LADLE_BOWL_POS[0]) / (LADLE_BOWL_SCALE[0] * 0.5);
        let ny = (tip[1] - LADLE_BOWL_POS[1]) / (LADLE_BOWL_SCALE[1] * 0.5);
        let nz = (tip[2] - LADLE_BOWL_POS[2]) / (LADLE_BOWL_SCALE[2] * 0.5);
        let ellipsoid_dist_sq = nx * nx + ny * ny + nz * nz;
        assert!(
            ellipsoid_dist_sq < 0.85,
            "Golden ladle handle tip {tip:?} must sit firmly inside bowl centered at {LADLE_BOWL_POS:?} (norm^2={ellipsoid_dist_sq:.4})"
        );
    }
}
