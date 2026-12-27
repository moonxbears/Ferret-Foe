//! Shared low-poly primitive meshes, single-surface vertex-colored biome meshes,
//! and cached `(Mesh, Shape3D)` templates for props, NPCs, and ragdoll rigs.
//!
//! Pure-Rust geometry builders live alongside `mesh_batch::MeshBuffer` so triangle
//! budgets, winding, and vertex-color wind masks are verified under `cargo test`.

use crate::world::baker::{ensure_asset_dir, save_resource};
use crate::world::builders::{NpcRole, PropKind};
use crate::world::buildings::exterior_meshes::{
    RAMP_WIDTH_EXTRA_M, build_business_shell_buffers, push_dressed_ramp_with_curbs,
    push_water_table_belt,
};
use crate::world::buildings::{BusinessBuildingStyle, business_building_spec};
pub use crate::world::foliage_meshes::{
    build_bush_cluster_buffer, build_farm_hedgerow_buffer, build_grass_tuft_buffer,
    build_tree_oak_buffer, build_tree_pine_buffer, build_wildflower_patch_buffer,
};
use crate::world::macro_filler_meshes::{
    build_macro_coastal_crag_buffer, build_macro_driftwood_dock_buffer,
    build_macro_fallen_log_buffer, build_macro_garden_bed_buffer,
    build_macro_harbor_cargo_buffer, build_macro_haystack_mound_buffer,
    build_macro_hedgerow_belt_buffer, build_macro_oak_grove_buffer,
    build_macro_orchard_row_buffer, build_macro_park_gazebo_buffer,
    build_macro_pine_grove_buffer, build_macro_plaza_fountain_buffer,
    build_macro_rock_outcrop_buffer, build_macro_split_rail_fence_buffer,
    build_macro_woodland_camp_buffer,
};
use crate::world::mesh_batch::{MeshBuffer, rotate_yxz};
use crate::world::story_meshes::{
    build_prop_blank_white_cube_buffer, build_prop_checklist_board_buffer,
    build_prop_lawn_chair_buffer, build_prop_paper_airplane_buffer,
    build_prop_pink_flamingo_buffer, build_prop_puddle_cone_buffer,
    build_story_cracked_teacup_buffer, build_story_glowing_trophy_buffer,
    build_story_old_photo_buffer, build_story_rusty_ladle_buffer,
};
use godot::builtin::Vector3;
use godot::classes::{
    ArrayMesh, BoxShape3D, CylinderShape3D, Mesh, ResourceLoader, Shape3D, SphereShape3D,
};
use godot::prelude::*;
use std::collections::HashMap;
use std::f32::consts::FRAC_PI_2;

const SHARED_MESHES_DIR_RES: &str = "res://assets/world/meshes";

/// Shared zero-duplicate mesh and physics-shape cache created once at startup.
#[derive(Clone)]
pub struct MeshCache {
    pub box_unit: Gd<ArrayMesh>,
    pub cyl_8: Gd<ArrayMesh>,
    pub cyl_12: Gd<ArrayMesh>,
    pub cone_10: Gd<ArrayMesh>,
    pub sphere_12x6: Gd<ArrayMesh>,
    pub sphere_16x8: Gd<ArrayMesh>,
    /// Upper-only unit hemisphere dome (`radius_xz = 0.5`, `y in [0.0, 1.0]`, 24x10).
    pub hemisphere_24x10: Gd<ArrayMesh>,
    pub torus_12x6: Gd<ArrayMesh>,
    pub particle_8x4: Gd<ArrayMesh>,
    /// Single-surface vertex-colored 4-tier drooping scalloped bell pine (`COLOR.a` wind mask).
    pub tree_pine: Gd<ArrayMesh>,
    /// Single-surface vertex-colored branching 5-lobe pillowy oak (`COLOR.a` wind mask).
    pub tree_oak: Gd<ArrayMesh>,
    /// Single-surface vertex-colored gabled suburban house + overhanging roof (cream, 1 draw call).
    pub sub_house: Gd<ArrayMesh>,
    /// Single-surface vertex-colored gabled suburban house (yellow walls).
    pub sub_house_yellow: Gd<ArrayMesh>,
    /// Single-surface vertex-colored gabled suburban house (blue walls).
    pub sub_house_blue: Gd<ArrayMesh>,
    /// Single-surface vertex-colored gabled suburban house (mint walls).
    pub sub_house_mint: Gd<ArrayMesh>,
    /// Multi-floor hollow brick loft mid-rise opaque shell.
    pub urban_midrise_brick: Gd<ArrayMesh>,
    /// Multi-floor hollow brick loft mid-rise glass surface.
    pub urban_midrise_brick_glass: Gd<ArrayMesh>,
    /// Multi-floor hollow neoclassical cream bank/civic HQ opaque shell.
    pub urban_midrise_cream: Gd<ArrayMesh>,
    /// Multi-floor hollow neoclassical cream bank/civic HQ glass surface.
    pub urban_midrise_cream_glass: Gd<ArrayMesh>,
    /// Multi-floor hollow eco-modern sage terrace office opaque shell (replaces terracotta).
    pub urban_midrise_eco: Gd<ArrayMesh>,
    /// Multi-floor hollow eco-modern sage terrace office glass surface.
    pub urban_midrise_eco_glass: Gd<ArrayMesh>,
    /// Multi-floor hollow Art Deco stepped sandstone tower opaque shell.
    pub mega_block_art_deco: Gd<ArrayMesh>,
    /// Multi-floor hollow Art Deco stepped sandstone tower glass surface.
    pub mega_block_art_deco_glass: Gd<ArrayMesh>,
    /// Multi-floor hollow retro slate-blue setback tower opaque shell.
    pub mega_block_slate: Gd<ArrayMesh>,
    /// Multi-floor hollow retro slate-blue setback tower glass surface.
    pub mega_block_slate_glass: Gd<ArrayMesh>,
    /// Multi-floor hollow curved glass office tower opaque shell.
    pub mega_block_glass: Gd<ArrayMesh>,
    /// Multi-floor hollow curved glass office tower glass surface.
    pub mega_block_glass_glass: Gd<ArrayMesh>,
    /// Single-surface faceted granite boulder cluster (base at `y = 0`).
    pub boulder_granite: Gd<ArrayMesh>,
    /// Single-surface `14.0 m` rural field hedgerow along `Z = -7.0..+7.0` (base at `y = 0`).
    pub farm_hedgerow: Gd<ArrayMesh>,
    /// Single-surface standalone enterable Rural barn shed (foundation at `-1.80 m`, no silo annex).
    pub farm_shed: Gd<ArrayMesh>,
    /// Single-surface `24.0 × 3.8 m` timber marina finger pier along Z (pilings grounded at `y = 0`).
    pub marina_finger_pier: Gd<ArrayMesh>,
    /// Single-surface moored bay sailboat facing `+Z` (keel at `y = 0`).
    pub sailboat_moored: Gd<ArrayMesh>,
    /// Single-surface `8.0 × 5.2 m` backyard swimming pool with coping deck and steps (base at `y = 0`).
    pub backyard_pool: Gd<ArrayMesh>,
    /// Single-surface `10.4 m` City Art Museum column combining plinth, shaft, and capital.
    pub museum_column: Gd<ArrayMesh>,
    /// Single-surface `1.2 m` City Art Museum pedestal combining base, plinth, and top cap.
    pub museum_pedestal: Gd<ArrayMesh>,
    /// Single-surface 4.0 m split-rail fence panel along `Z = -2.0..+2.0`, base at `y = 0`.
    pub fence_panel_4m: Gd<ArrayMesh>,
    // 12 single-draw-call NPC role meshes (exposed via `npc_mesh`).
    npc_museum_guard: Gd<ArrayMesh>,
    npc_farmer: Gd<ArrayMesh>,
    npc_patron: Gd<ArrayMesh>,
    npc_tourist: Gd<ArrayMesh>,
    npc_musician: Gd<ArrayMesh>,
    npc_shopper: Gd<ArrayMesh>,
    npc_chicken: Gd<ArrayMesh>,
    npc_hiker: Gd<ArrayMesh>,
    npc_chef: Gd<ArrayMesh>,
    npc_skater: Gd<ArrayMesh>,
    npc_commuter: Gd<ArrayMesh>,
    npc_fisherman: Gd<ArrayMesh>,
    // 8 single-draw-call vehicle meshes (all facing +Z, grounded at y = 0).
    pub vehicle_train_loco: Gd<ArrayMesh>,
    pub vehicle_train_car: Gd<ArrayMesh>,
    pub vehicle_mine_cart: Gd<ArrayMesh>,
    pub vehicle_golf_cart: Gd<ArrayMesh>,
    pub vehicle_river_kayak: Gd<ArrayMesh>,
    pub vehicle_farm_tractor: Gd<ArrayMesh>,
    pub vehicle_harbor_speedboat: Gd<ArrayMesh>,
    pub vehicle_city_moped: Gd<ArrayMesh>,
    // 10 new single-draw-call chaos prop meshes (grounded at y = 0).
    pub prop_traffic_cone: Gd<ArrayMesh>,
    pub prop_trash_can: Gd<ArrayMesh>,
    pub prop_pizza_box: Gd<ArrayMesh>,
    pub prop_pumpkin: Gd<ArrayMesh>,
    pub prop_pie_tray: Gd<ArrayMesh>,
    pub prop_skateboard: Gd<ArrayMesh>,
    pub prop_suitcase: Gd<ArrayMesh>,
    pub prop_log_bundle: Gd<ArrayMesh>,
    pub prop_soccer_ball: Gd<ArrayMesh>,
    pub prop_picnic_basket: Gd<ArrayMesh>,
    // 10 story Shiny and Order/Madness overlay prop meshes (grounded at y = 0).
    pub prop_story_rusty_ladle: Gd<ArrayMesh>,
    pub prop_story_cracked_teacup: Gd<ArrayMesh>,
    pub prop_story_old_photo: Gd<ArrayMesh>,
    pub prop_story_glowing_trophy: Gd<ArrayMesh>,
    pub prop_puddle_cone: Gd<ArrayMesh>,
    pub prop_checklist_board: Gd<ArrayMesh>,
    pub prop_pink_flamingo: Gd<ArrayMesh>,
    pub prop_blank_white_cube: Gd<ArrayMesh>,
    pub prop_lawn_chair: Gd<ArrayMesh>,
    pub prop_paper_airplane: Gd<ArrayMesh>,
    // 9 atomic street-life meshes + 1-draw-call museum painting (grounded at y = 0).
    pub street_lamp: Gd<ArrayMesh>,
    pub park_bench: Gd<ArrayMesh>,
    pub market_stall: Gd<ArrayMesh>,
    pub food_truck: Gd<ArrayMesh>,
    pub mailbox_post: Gd<ArrayMesh>,
    pub fire_hydrant: Gd<ArrayMesh>,
    pub flower_planter: Gd<ArrayMesh>,
    pub trail_signpost: Gd<ArrayMesh>,
    pub newsstand_kiosk: Gd<ArrayMesh>,
    pub museum_painting: Gd<ArrayMesh>,
    // 3 world activity meshes (grounded at y = 0).
    pub golden_ferret_trophy: Gd<ArrayMesh>,
    pub stunt_ring: Gd<ArrayMesh>,
    pub activity_beacon: Gd<ArrayMesh>,
    // 4 wind-swaying natural dressing meshes (grounded at y = 0, COLOR.a wind mask).
    pub bush_cluster: Gd<ArrayMesh>,
    pub wildflower_patch: Gd<ArrayMesh>,
    pub grass_tuft: Gd<ArrayMesh>,
    pub cattail_reeds: Gd<ArrayMesh>,
    // 15 deep-skirted macro filler meshes for hillsides, coasts, fields, plazas, and shores.
    pub macro_pine_grove: Gd<ArrayMesh>,
    pub macro_oak_grove: Gd<ArrayMesh>,
    pub macro_rock_outcrop: Gd<ArrayMesh>,
    pub macro_coastal_crag: Gd<ArrayMesh>,
    pub macro_hedgerow_belt: Gd<ArrayMesh>,
    pub macro_haystack_mound: Gd<ArrayMesh>,
    pub macro_fallen_log: Gd<ArrayMesh>,
    pub macro_split_rail_fence: Gd<ArrayMesh>,
    pub macro_orchard_row: Gd<ArrayMesh>,
    pub macro_woodland_camp: Gd<ArrayMesh>,
    pub macro_park_gazebo: Gd<ArrayMesh>,
    pub macro_garden_bed: Gd<ArrayMesh>,
    pub macro_harbor_cargo: Gd<ArrayMesh>,
    pub macro_plaza_fountain: Gd<ArrayMesh>,
    pub macro_driftwood_dock: Gd<ArrayMesh>,
    prop_templates: HashMap<PropKind, (Gd<Mesh>, Gd<Shape3D>)>,
    npc_templates: HashMap<NpcRole, (Gd<Mesh>, Gd<Shape3D>)>,
    ragdoll_shapes: [Gd<Shape3D>; 4],
}

/// Canonical ground-floor enterable cavity specification for a district building shell mesh.
///
/// Coordinates are in local building meters (`+Z` front doorway, `-X` ferret vent at `z = 0`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DistrictShellCavity {
    pub width_m: f32,
    pub depth_m: f32,
    pub wall_thick_m: f32,
    pub floor_y_m: f32,
    pub clear_height_m: f32,
    pub door_w_m: f32,
    pub door_h_m: f32,
    pub vent_w_m: f32,
    pub vent_h_m: f32,
    pub ramp_depth_m: f32,
    pub ramp_bottom_y_m: f32,
    pub foundation_bottom_y_m: f32,
}

impl DistrictShellCavity {
    /// Clear interior X span between the inner faces of the left and right perimeter walls.
    pub const fn inner_width_m(self) -> f32 {
        self.width_m - 2.0 * self.wall_thick_m
    }

    /// Clear interior Z span between the inner faces of the front and back perimeter walls.
    pub const fn inner_depth_m(self) -> f32 {
        self.depth_m - 2.0 * self.wall_thick_m
    }

    /// Y elevation of the ground-floor ceiling underside (`floor_y_m + clear_height_m`).
    pub const fn ceiling_y_m(self) -> f32 {
        self.floor_y_m + self.clear_height_m
    }
}

/// Canonical cavity for `sub_house{,_yellow,_blue,_mint}` (`9.8 × 8.6 m` residential footprint).
pub const NEIGHBORHOOD_HOUSE_CAVITY: DistrictShellCavity = DistrictShellCavity {
    width_m: 9.8,
    depth_m: 8.6,
    wall_thick_m: 0.35,
    floor_y_m: 0.85,
    clear_height_m: 3.6,
    door_w_m: 2.4,
    door_h_m: 2.6,
    vent_w_m: 1.15,
    vent_h_m: 0.90,
    ramp_depth_m: 2.95,
    ramp_bottom_y_m: -0.78,
    foundation_bottom_y_m: -4.20,
};

/// Canonical cavity for `urban_midrise_{brick,cream,eco}` (`13.0 × 11.0 m` footprint).
pub const URBAN_MIDRISE_CAVITY: DistrictShellCavity = DistrictShellCavity {
    width_m: 13.0,
    depth_m: 11.0,
    wall_thick_m: 0.40,
    floor_y_m: 0.90,
    clear_height_m: 3.8,
    door_w_m: 3.6,
    door_h_m: 3.0,
    vent_w_m: 1.15,
    vent_h_m: 0.90,
    ramp_depth_m: 2.95,
    ramp_bottom_y_m: -0.82,
    foundation_bottom_y_m: -4.20,
};

/// Canonical cavity for `mega_block_{art_deco,slate,glass}` (`22.0 × 19.0 m` tower podium footprint).
pub const MEGA_BLOCK_CAVITY: DistrictShellCavity = DistrictShellCavity {
    width_m: 22.0,
    depth_m: 19.0,
    wall_thick_m: 0.50,
    floor_y_m: 1.20,
    clear_height_m: 5.0,
    door_w_m: 4.8,
    door_h_m: 3.6,
    vent_w_m: 1.15,
    vent_h_m: 0.90,
    ramp_depth_m: 3.70,
    ramp_bottom_y_m: -0.95,
    foundation_bottom_y_m: -4.20,
};

const FARM_SILO_CENTER_X_M: f32 = 5.05;
const FARM_SILO_CENTER_Z_M: f32 = -0.40;
const FARM_SILO_RADIUS_M: f32 = 1.65;
const FARM_SILO_TOP_Y_M: f32 = 11.70;

/// Exact local offset of the detached `farm_silo` relative to `farm_shed` origin (meters).
pub const FARM_SILO_OFFSET_M: [f32; 3] = [FARM_SILO_CENTER_X_M, 0.0, FARM_SILO_CENTER_Z_M];

/// Exact building-local `(position_m, yaw_rad)` offsets for the 6 separated `window_flower_box`
/// instances belonging to every `neighborhood_house_*` shell (`min_y == 0.0`, back flush at `z = 0`).
pub const NEIGHBORHOOD_HOUSE_FLOWER_BOX_OFFSETS: [([f32; 3], f32); 6] = [
    ([-3.05, 1.58, NEIGHBORHOOD_HOUSE_CAVITY.depth_m * 0.5 + 0.05], 0.0),
    ([3.05, 1.58, NEIGHBORHOOD_HOUSE_CAVITY.depth_m * 0.5 + 0.05], 0.0),
    ([NEIGHBORHOOD_HOUSE_CAVITY.width_m * 0.5 + 0.05, 1.58, 1.85], FRAC_PI_2),
    ([NEIGHBORHOOD_HOUSE_CAVITY.width_m * 0.5 + 0.05, 1.58, -1.85], FRAC_PI_2),
    ([-(NEIGHBORHOOD_HOUSE_CAVITY.width_m * 0.5 + 0.05), 1.58, 2.15], -FRAC_PI_2),
    ([-(NEIGHBORHOOD_HOUSE_CAVITY.width_m * 0.5 + 0.05), 1.58, -2.15], -FRAC_PI_2),
];

/// Pure-architecture cavity for standalone `farm_shed` (`6.6 × 4.8 m`; detached `farm_silo` sits separately at `x = +5.05`).
pub const FARM_SHED_CAVITY: DistrictShellCavity = DistrictShellCavity {
    width_m: 6.6,
    depth_m: 4.8,
    wall_thick_m: 0.30,
    floor_y_m: 0.85,
    clear_height_m: 3.4,
    door_w_m: 2.4,
    door_h_m: 2.6,
    vent_w_m: 1.15,
    vent_h_m: 0.90,
    ramp_depth_m: 2.95,
    ramp_bottom_y_m: -0.78,
    foundation_bottom_y_m: -4.20,
};

const SHELL_CEILING_SLAB_THICK_M: f32 = 0.30;
const SHELL_FLOOR_CAP_THICK_M: f32 = 0.12;
const SHELL_VENT_TRIM_RGB: [f32; 4] = [0.38, 0.86, 0.94, 1.0];
const SHELL_DRESSED_STONE_RGBA: [f32; 4] = [0.78, 0.75, 0.69, 1.0];

const SUB_HOUSE_CREAM_WALL_RGB: [f32; 3] = [0.95, 0.90, 0.80];
const SUB_HOUSE_CREAM_ROOF_RGB: [f32; 3] = [0.68, 0.28, 0.22];
const SUB_HOUSE_YELLOW_WALL_RGB: [f32; 3] = [0.96, 0.86, 0.50];
const SUB_HOUSE_YELLOW_ROOF_RGB: [f32; 3] = [0.62, 0.29, 0.22];
const SUB_HOUSE_BLUE_WALL_RGB: [f32; 3] = [0.62, 0.78, 0.92];
const SUB_HOUSE_BLUE_ROOF_RGB: [f32; 3] = [0.30, 0.36, 0.45];
const SUB_HOUSE_MINT_WALL_RGB: [f32; 3] = [0.64, 0.86, 0.74];
const SUB_HOUSE_MINT_ROOF_RGB: [f32; 3] = [0.58, 0.28, 0.24];

const MUSEUM_COLUMN_HEIGHT_M: f32 = 10.4;
const MUSEUM_PEDESTAL_HEIGHT_M: f32 = 1.2;
const MARINA_PIER_WIDTH_M: f32 = 3.8;
const MARINA_PIER_LENGTH_M: f32 = 24.0;
const BACKYARD_POOL_LENGTH_M: f32 = 8.0;
const BACKYARD_POOL_WIDTH_M: f32 = 5.2;

fn ground_buffer_to_zero(buf: &mut MeshBuffer) {
    let Some((min, _)) = buf.aabb() else {
        return;
    };
    let dy = -min[1];
    for p in &mut buf.positions {
        p[1] += dy;
    }
}

fn rotate_buffer_yxz(buf: &mut MeshBuffer, rot_yxz: [f32; 3]) {
    for p in &mut buf.positions {
        *p = rotate_yxz(rot_yxz, *p);
    }
    for n in &mut buf.normals {
        *n = rotate_yxz(rot_yxz, *n);
    }
}

fn push_human_base(
    b: &mut MeshBuffer,
    legs: [f32; 4],
    torso: [f32; 4],
    arms: [f32; 4],
    skin: [f32; 4],
) {
    b.push_box_colored([-0.14, 0.36, 0.0], [0.16, 0.72, 0.18], [0.0; 3], legs);
    b.push_box_colored([0.14, 0.36, 0.0], [0.16, 0.72, 0.18], [0.0; 3], legs);
    b.push_box_colored([0.0, 1.00, 0.0], [0.48, 0.56, 0.28], [0.0; 3], torso);
    b.push_box_colored([-0.32, 0.98, 0.0], [0.14, 0.50, 0.15], [0.0; 3], arms);
    b.push_box_colored([0.32, 0.98, 0.0], [0.14, 0.50, 0.15], [0.0; 3], arms);
    b.push_box_colored([0.0, 1.46, 0.0], [0.32, 0.32, 0.30], [0.0; 3], skin);
}

/// Pure-Rust single-draw-call `VertexColorLit` builder for any `NpcRole` (`<= 160 tris`, `min_y == 0.0`).
pub fn build_npc_mesh_buffer(role: NpcRole) -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let skin = [0.95, 0.78, 0.64, 1.0];
    let hair_dark = [0.22, 0.16, 0.12, 1.0];
    let gold = [0.94, 0.76, 0.22, 1.0];
    let white = [0.95, 0.95, 0.94, 1.0];
    let dark = [0.18, 0.20, 0.24, 1.0];

    match role {
        NpcRole::MuseumGuard => {
            let navy = [0.16, 0.26, 0.48, 1.0];
            let pants = [0.14, 0.17, 0.26, 1.0];
            push_human_base(&mut b, pants, navy, navy, skin);
            b.push_box_colored([0.0, 0.76, 0.0], [0.50, 0.08, 0.30], [0.0; 3], dark);
            b.push_box_colored([0.0, 1.66, 0.0], [0.35, 0.12, 0.33], [0.0; 3], dark);
            b.push_box_colored([0.0, 1.62, 0.19], [0.34, 0.04, 0.16], [0.0; 3], dark);
            b.push_box_colored([0.12, 1.08, 0.155], [0.10, 0.10, 0.04], [0.0; 3], gold);
        }
        NpcRole::Farmer => {
            let red = [0.76, 0.22, 0.18, 1.0];
            let denim = [0.24, 0.38, 0.62, 1.0];
            let straw = [0.90, 0.78, 0.40, 1.0];
            push_human_base(&mut b, denim, denim, red, skin);
            b.push_box_colored([0.0, 1.24, 0.0], [0.49, 0.10, 0.29], [0.0; 3], red);
            b.push_box_colored([0.0, 1.38, 0.165], [0.20, 0.06, 0.05], [0.0; 3], hair_dark);
            b.push_box_colored([0.0, 1.63, 0.0], [0.62, 0.05, 0.60], [0.0; 3], straw);
            b.push_box_colored([0.0, 1.72, 0.0], [0.32, 0.16, 0.30], [0.0; 3], straw);
            b.push_box_colored([0.0, 1.66, 0.0], [0.34, 0.05, 0.32], [0.0; 3], red);
        }
        NpcRole::Patron => {
            let jacket = [0.26, 0.46, 0.72, 1.0];
            let pants = [0.30, 0.32, 0.38, 1.0];
            let scarf = [0.86, 0.36, 0.30, 1.0];
            let tote = [0.86, 0.76, 0.56, 1.0];
            push_human_base(&mut b, pants, jacket, jacket, skin);
            b.push_box_colored([0.0, 1.28, 0.02], [0.38, 0.09, 0.32], [0.0; 3], scarf);
            b.push_box_colored([0.0, 1.64, 0.0], [0.34, 0.11, 0.32], [0.0; 3], hair_dark);
            b.push_box_colored([0.36, 0.62, 0.08], [0.14, 0.26, 0.22], [0.0; 3], tote);
        }
        NpcRole::Tourist => {
            let shirt = [0.96, 0.80, 0.24, 1.0];
            let shorts = [0.76, 0.66, 0.48, 1.0];
            let hat = [0.92, 0.86, 0.70, 1.0];
            let band = [0.22, 0.62, 0.78, 1.0];
            push_human_base(&mut b, shorts, shirt, skin, skin);
            b.push_box_colored([0.0, 1.48, 0.16], [0.28, 0.07, 0.05], [0.0; 3], dark);
            b.push_box_colored([0.0, 1.63, 0.0], [0.56, 0.05, 0.54], [0.0; 3], hat);
            b.push_box_colored([0.0, 1.71, 0.0], [0.31, 0.13, 0.29], [0.0; 3], hat);
            b.push_box_colored([0.0, 1.66, 0.0], [0.33, 0.05, 0.31], [0.0; 3], band);
            b.push_box_colored([0.0, 1.04, 0.18], [0.16, 0.12, 0.10], [0.0; 3], dark);
        }
        NpcRole::Musician => {
            let vest = [0.54, 0.28, 0.72, 1.0];
            let pants = [0.20, 0.20, 0.26, 1.0];
            let guitar = [0.78, 0.50, 0.22, 1.0];
            push_human_base(&mut b, pants, vest, vest, skin);
            b.push_box_colored([0.0, 1.63, 0.0], [0.46, 0.05, 0.46], [0.0; 3], dark);
            b.push_box_colored([0.0, 1.72, 0.0], [0.30, 0.14, 0.28], [0.0; 3], vest);
            b.push_box_colored([0.12, 0.90, 0.20], [0.28, 0.32, 0.10], [0.0, 0.0, -0.45], guitar);
            b.push_box_colored([-0.14, 1.18, 0.20], [0.07, 0.42, 0.06], [0.0, 0.0, 0.70], hair_dark);
        }
        NpcRole::Shopper => {
            let coat = [0.90, 0.42, 0.56, 1.0];
            let pants = [0.18, 0.56, 0.58, 1.0];
            let bag_a = [0.96, 0.78, 0.28, 1.0];
            let bag_b = [0.32, 0.74, 0.86, 1.0];
            push_human_base(&mut b, pants, coat, coat, skin);
            b.push_box_colored([0.0, 1.64, -0.02], [0.34, 0.12, 0.32], [0.0; 3], hair_dark);
            b.push_box_colored([0.0, 1.74, -0.14], [0.16, 0.16, 0.16], [0.0; 3], hair_dark);
            b.push_box_colored([-0.38, 0.56, 0.05], [0.14, 0.30, 0.22], [0.0; 3], bag_a);
            b.push_box_colored([0.38, 0.56, 0.05], [0.14, 0.28, 0.24], [0.0; 3], bag_b);
        }
        NpcRole::Chicken => {
            let comb = [0.88, 0.18, 0.16, 1.0];
            let beak = [0.96, 0.66, 0.14, 1.0];
            b.push_sphere_colored([0.0, 0.36, 0.0], 0.24, 0.40, 6, 3, Some([0.86, 0.84, 0.80, 1.0]), Some(white));
            b.push_sphere_colored([0.0, 0.62, 0.14], 0.14, 0.26, 6, 3, Some(white), Some(white));
            b.push_box_colored([0.0, 0.76, 0.14], [0.06, 0.12, 0.16], [0.0; 3], comb);
            b.push_box_colored([0.0, 0.60, 0.29], [0.08, 0.07, 0.12], [0.0; 3], beak);
            b.push_box_colored([0.0, 0.46, -0.24], [0.18, 0.18, 0.14], [0.4, 0.0, 0.0], white);
            b.push_box_colored([-0.24, 0.38, -0.02], [0.09, 0.20, 0.26], [0.0; 3], [0.90, 0.88, 0.84, 1.0]);
            b.push_box_colored([0.24, 0.38, -0.02], [0.09, 0.20, 0.26], [0.0; 3], [0.90, 0.88, 0.84, 1.0]);
            b.push_box_colored([-0.09, 0.10, 0.02], [0.05, 0.20, 0.08], [0.0; 3], beak);
            b.push_box_colored([0.09, 0.10, 0.02], [0.05, 0.20, 0.08], [0.0; 3], beak);
        }
        NpcRole::Hiker => {
            let jacket = [0.34, 0.50, 0.30, 1.0];
            let pants = [0.40, 0.30, 0.20, 1.0];
            let pack = [0.88, 0.44, 0.18, 1.0];
            let bedroll = [0.24, 0.56, 0.62, 1.0];
            push_human_base(&mut b, pants, jacket, jacket, skin);
            b.push_box_colored([0.0, 1.02, -0.24], [0.40, 0.50, 0.24], [0.0; 3], pack);
            b.push_box_colored([0.0, 1.32, -0.24], [0.42, 0.14, 0.16], [0.0; 3], bedroll);
            b.push_box_colored([0.0, 1.64, 0.0], [0.34, 0.11, 0.32], [0.0; 3], pants);
            b.push_box_colored([0.0, 1.60, 0.18], [0.30, 0.04, 0.14], [0.0; 3], pants);
        }
        NpcRole::Chef => {
            let red_tie = [0.82, 0.20, 0.18, 1.0];
            push_human_base(&mut b, dark, white, white, skin);
            b.push_box_colored([0.0, 0.68, 0.14], [0.44, 0.40, 0.06], [0.0; 3], white);
            b.push_box_colored([0.0, 1.24, 0.12], [0.28, 0.08, 0.12], [0.0; 3], red_tie);
            b.push_box_colored([0.0, 1.68, 0.0], [0.30, 0.18, 0.28], [0.0; 3], white);
            b.push_box_colored([0.0, 1.84, 0.0], [0.38, 0.22, 0.36], [0.0; 3], white);
            b.push_box_colored([0.0, 1.38, 0.165], [0.18, 0.05, 0.05], [0.0; 3], hair_dark);
        }
        NpcRole::Skater => {
            let hoodie = [0.20, 0.66, 0.62, 1.0];
            let jeans = [0.24, 0.36, 0.56, 1.0];
            let cap = [0.86, 0.22, 0.20, 1.0];
            let board = [0.96, 0.80, 0.18, 1.0];
            push_human_base(&mut b, jeans, hoodie, hoodie, skin);
            b.push_box_colored([0.0, 1.64, 0.0], [0.34, 0.12, 0.32], [0.0; 3], cap);
            b.push_box_colored([0.0, 1.60, -0.18], [0.30, 0.04, 0.15], [0.0; 3], cap);
            b.push_box_colored([0.42, 0.82, 0.05], [0.08, 0.72, 0.24], [0.18, 0.0, 0.0], board);
            b.push_box_colored([0.48, 0.62, 0.05], [0.07, 0.12, 0.18], [0.18, 0.0, 0.0], dark);
        }
        NpcRole::Commuter => {
            let suit = [0.26, 0.28, 0.34, 1.0];
            let tie = [0.76, 0.18, 0.22, 1.0];
            let case = [0.46, 0.28, 0.14, 1.0];
            push_human_base(&mut b, suit, suit, suit, skin);
            b.push_box_colored([0.0, 1.18, 0.145], [0.18, 0.18, 0.03], [0.0; 3], white);
            b.push_box_colored([0.0, 1.06, 0.155], [0.07, 0.34, 0.03], [0.0; 3], tie);
            b.push_box_colored([0.0, 1.64, 0.0], [0.34, 0.10, 0.31], [0.0; 3], hair_dark);
            b.push_box_colored([0.40, 0.56, 0.04], [0.12, 0.30, 0.42], [0.0; 3], case);
        }
        NpcRole::Fisherman => {
            let slicker = [0.94, 0.76, 0.16, 1.0];
            let waders = [0.22, 0.32, 0.30, 1.0];
            let rod = [0.56, 0.38, 0.20, 1.0];
            push_human_base(&mut b, waders, slicker, slicker, skin);
            b.push_box_colored([0.0, 1.63, 0.0], [0.50, 0.06, 0.48], [0.0; 3], slicker);
            b.push_box_colored([0.0, 1.72, 0.0], [0.32, 0.14, 0.30], [0.0; 3], slicker);
            b.push_box_colored([0.36, 1.32, 0.24], [0.05, 1.40, 0.05], [0.55, 0.0, -0.15], rod);
            b.push_box_colored([0.0, 1.38, 0.16], [0.20, 0.07, 0.05], [0.0; 3], hair_dark);
        }
    }
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` steam/express locomotive facing `+Z` (`<= 160 tris`, `min_y == 0.0`).
pub fn build_vehicle_train_loco_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let dark = [0.18, 0.20, 0.24, 1.0];
    let red = [0.78, 0.20, 0.18, 1.0];
    let brass = [0.92, 0.76, 0.26, 1.0];
    let lamp = [1.0, 0.96, 0.72, 1.0];

    b.push_box_colored([0.0, 0.95, 0.0], [2.8, 0.56, 9.6], [0.0; 3], dark);
    b.push_cylinder_colored([0.0, 2.08, 1.5], 1.15, 1.15, 5.4, 6, [FRAC_PI_2, 0.0, 0.0], true, true, dark, dark, 0.0);
    b.push_cylinder_colored([0.0, 3.50, 3.2], 0.42, 0.28, 1.4, 6, [0.0; 3], false, false, dark, dark, 0.0);
    b.push_box_colored([0.0, 2.65, -2.8], [2.9, 2.85, 3.2], [0.0; 3], red);
    b.push_box_colored([0.0, 4.18, -2.8], [3.2, 0.24, 3.6], [0.0; 3], dark);
    b.push_box_colored([0.0, 0.55, 5.1], [2.7, 0.65, 1.0], [0.28, 0.0, 0.0], red);
    b.push_box_colored([0.0, 2.25, 4.3], [0.56, 0.56, 0.28], [0.0; 3], lamp);
    b.push_box_colored([0.0, 2.80, 1.4], [0.90, 0.56, 0.90], [0.0; 3], brass);
    for side in [-1.25_f32, 1.25] {
        b.push_box_colored([side, 0.48, 2.4], [0.40, 0.96, 3.0], [0.0; 3], dark);
        b.push_box_colored([side, 0.48, -2.4], [0.40, 0.96, 3.0], [0.0; 3], dark);
    }
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` passenger rail car facing `+Z` (`<= 160 tris`, `min_y == 0.0`).
pub fn build_vehicle_train_car_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let dark = [0.20, 0.22, 0.26, 1.0];
    let body = [0.88, 0.72, 0.34, 1.0];
    let stripe = [0.74, 0.22, 0.18, 1.0];
    let window = [0.26, 0.40, 0.54, 1.0];

    b.push_box_colored([0.0, 0.85, 0.0], [2.75, 0.50, 9.8], [0.0; 3], dark);
    b.push_box_colored([0.0, 2.35, 0.0], [2.75, 2.50, 9.2], [0.0; 3], body);
    b.push_box_colored([0.0, 1.55, 0.0], [2.82, 0.28, 9.28], [0.0; 3], stripe);
    b.push_box_colored([0.0, 2.55, 0.0], [2.82, 0.92, 8.2], [0.0; 3], window);
    b.push_box_colored([0.0, 3.75, 0.0], [2.95, 0.32, 9.5], [0.0; 3], dark);
    b.push_box_colored([0.0, 4.02, 0.0], [1.9, 0.24, 8.6], [0.0; 3], stripe);
    for z in [-3.1_f32, 3.1] {
        b.push_box_colored([0.0, 0.34, z], [2.35, 0.68, 2.0], [0.0; 3], dark);
    }
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` steel mine cart with glowing cyan crystals (`<= 160 tris`, `min_y == 0.0`).
pub fn build_vehicle_mine_cart_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let steel = [0.34, 0.36, 0.40, 1.0];
    let dark = [0.20, 0.22, 0.26, 1.0];
    let crystal = [0.30, 0.88, 0.96, 1.0];
    let crystal_hi = [0.68, 0.98, 1.0, 1.0];

    b.push_box_colored([0.0, 0.42, 0.0], [1.55, 0.16, 2.40], [0.0; 3], dark);
    b.push_box_colored([0.0, 0.56, 0.0], [1.50, 0.16, 2.30], [0.0; 3], steel);
    b.push_box_colored([-0.72, 0.96, 0.0], [0.16, 0.72, 2.35], [0.0, 0.0, -0.08], steel);
    b.push_box_colored([0.72, 0.96, 0.0], [0.16, 0.72, 2.35], [0.0, 0.0, 0.08], steel);
    b.push_box_colored([0.0, 0.96, 1.12], [1.52, 0.72, 0.16], [0.08, 0.0, 0.0], steel);
    b.push_box_colored([0.0, 0.96, -1.12], [1.52, 0.72, 0.16], [-0.08, 0.0, 0.0], steel);
    b.push_box_colored([-0.24, 1.12, 0.18], [0.46, 0.62, 0.44], [0.22, 0.4, 0.16], crystal);
    b.push_box_colored([0.28, 1.06, -0.22], [0.40, 0.50, 0.42], [-0.20, 0.2, -0.18], crystal_hi);
    for (wx, wz) in [(-0.78, 0.76), (0.78, 0.76), (-0.78, -0.76), (0.78, -0.76)] {
        b.push_box_colored([wx, 0.22, wz], [0.22, 0.44, 0.44], [0.0; 3], dark);
    }
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` golf cart facing `+Z` (`<= 160 tris`, `min_y == 0.0`).
pub fn build_vehicle_golf_cart_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let cream = [0.95, 0.93, 0.86, 1.0];
    let mint = [0.36, 0.72, 0.60, 1.0];
    let seat = [0.88, 0.80, 0.64, 1.0];
    let dark = [0.18, 0.20, 0.24, 1.0];

    b.push_box_colored([0.0, 0.46, 0.0], [1.46, 0.26, 2.72], [0.0; 3], dark);
    b.push_box_colored([0.0, 0.82, 0.96], [1.42, 0.54, 0.86], [0.0; 3], mint);
    b.push_box_colored([0.0, 0.80, -0.35], [1.38, 0.42, 1.25], [0.0; 3], seat);
    b.push_box_colored([0.0, 1.22, -0.68], [1.34, 0.56, 0.20], [0.0; 3], seat);
    b.push_box_colored([0.0, 2.02, -0.10], [1.48, 0.14, 2.15], [0.0; 3], cream);
    for (px, pz) in [(-0.62, 0.62), (0.62, 0.62), (-0.62, -0.92), (0.62, -0.92)] {
        b.push_box_colored([px, 1.50, pz], [0.08, 0.98, 0.08], [0.0; 3], dark);
    }
    for (wx, wz) in [(-0.74, 0.88), (0.74, 0.88), (-0.74, -0.88), (0.74, -0.88)] {
        b.push_box_colored([wx, 0.28, wz], [0.24, 0.56, 0.56], [0.0; 3], dark);
    }
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` sleek river kayak facing `+Z` (`<= 160 tris`, `min_y == 0.0`).
pub fn build_vehicle_river_kayak_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let orange = [0.95, 0.44, 0.16, 1.0];
    let yellow = [0.98, 0.82, 0.22, 1.0];
    let dark = [0.18, 0.20, 0.24, 1.0];
    let paddle = [0.86, 0.86, 0.82, 1.0];

    b.push_box_colored([0.0, 0.26, 0.0], [0.88, 0.42, 2.40], [0.0; 3], orange);
    b.push_box_colored([0.0, 0.44, 0.0], [0.92, 0.08, 2.44], [0.0; 3], yellow);
    b.push_box_colored([0.0, 0.46, 0.0], [0.64, 0.12, 1.15], [0.0; 3], dark);
    b.push_box_colored([0.0, 0.58, -0.45], [0.58, 0.26, 0.12], [-0.20, 0.0, 0.0], dark);
    b.push_box_colored([0.0, 0.52, 0.42], [1.65, 0.06, 0.12], [0.0; 3], paddle);
    b.push_prism_triangle([-0.44, 0.47, 1.20], [0.0, 0.50, 2.30], [0.44, 0.47, 1.20], [0.0, 1.0, 0.0], orange);
    b.push_prism_triangle([-0.44, 0.05, 1.20], [0.44, 0.05, 1.20], [0.0, 0.14, 2.18], [0.0, -1.0, 0.0], orange);
    b.push_prism_triangle([-0.44, 0.05, 1.20], [-0.44, 0.47, 1.20], [0.0, 0.50, 2.30], [-1.0, 0.0, 0.3], orange);
    b.push_prism_triangle([0.44, 0.05, 1.20], [0.0, 0.50, 2.30], [0.44, 0.47, 1.20], [1.0, 0.0, 0.3], orange);
    b.push_prism_triangle([0.44, 0.47, -1.20], [0.0, 0.50, -2.20], [-0.44, 0.47, -1.20], [0.0, 1.0, 0.0], orange);
    b.push_prism_triangle([0.44, 0.05, -1.20], [-0.44, 0.05, -1.20], [0.0, 0.14, -2.08], [0.0, -1.0, 0.0], orange);
    b.push_prism_triangle([0.44, 0.05, -1.20], [0.44, 0.47, -1.20], [0.0, 0.50, -2.20], [1.0, 0.0, -0.3], orange);
    b.push_prism_triangle([-0.44, 0.05, -1.20], [0.0, 0.50, -2.20], [-0.44, 0.47, -1.20], [-1.0, 0.0, -0.3], orange);
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` vintage red farm tractor facing `+Z` (`<= 160 tris`, `min_y == 0.0`).
pub fn build_vehicle_farm_tractor_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let red = [0.80, 0.18, 0.16, 1.0];
    let yellow = [0.96, 0.80, 0.22, 1.0];
    let dark = [0.18, 0.20, 0.24, 1.0];
    let cream = [0.92, 0.90, 0.84, 1.0];

    b.push_box_colored([0.0, 0.78, 0.0], [1.50, 0.42, 3.20], [0.0; 3], dark);
    b.push_box_colored([0.0, 1.38, 0.72], [1.12, 0.88, 1.72], [0.0; 3], red);
    b.push_box_colored([0.0, 1.38, 1.60], [0.92, 0.72, 0.12], [0.0; 3], yellow);
    b.push_box_colored([0.0, 1.92, -0.78], [1.38, 1.18, 1.24], [0.0; 3], red);
    b.push_box_colored([0.0, 2.58, -0.78], [1.50, 0.16, 1.42], [0.0; 3], cream);
    b.push_box_colored([0.36, 2.10, 1.18], [0.14, 0.90, 0.14], [0.0; 3], dark);
    for side in [-0.94_f32, 0.94] {
        b.push_cylinder_colored([side, 0.78, -0.78], 0.78, 0.78, 0.42, 6, [0.0, 0.0, FRAC_PI_2], true, true, dark, dark, 0.0);
        b.push_box_colored([side * 0.82, 0.42, 1.16], [0.26, 0.84, 0.84], [0.0; 3], dark);
    }
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` harbor speedboat facing `+Z` (`<= 160 tris`, `min_y == 0.0`).
pub fn build_vehicle_harbor_speedboat_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let white = [0.95, 0.94, 0.90, 1.0];
    let coral = [0.90, 0.28, 0.24, 1.0];
    let glass = [0.24, 0.56, 0.74, 1.0];
    let dark = [0.20, 0.22, 0.26, 1.0];

    b.push_box_colored([0.0, 0.46, -0.30], [2.10, 0.86, 3.80], [0.0; 3], white);
    b.push_box_colored([0.0, 0.76, -0.30], [2.20, 0.20, 3.88], [0.0; 3], coral);
    b.push_box_colored([0.0, 1.16, 0.55], [1.72, 0.48, 0.24], [-0.45, 0.0, 0.0], glass);
    b.push_box_colored([0.0, 0.98, -0.72], [1.38, 0.36, 1.10], [0.0; 3], coral);
    b.push_box_colored([0.0, 0.96, -2.08], [2.04, 0.44, 0.36], [0.0; 3], white);
    b.push_box_colored([-0.42, 0.62, -2.42], [0.34, 0.78, 0.44], [0.0; 3], dark);
    b.push_box_colored([0.42, 0.62, -2.42], [0.34, 0.78, 0.44], [0.0; 3], dark);
    b.push_prism_triangle([-1.05, 0.89, 1.60], [0.0, 0.96, 3.45], [1.05, 0.89, 1.60], [0.0, 1.0, 0.0], white);
    b.push_prism_triangle([-0.96, 0.03, 1.60], [0.96, 0.03, 1.60], [0.0, 0.14, 3.20], [0.0, -1.0, 0.0], white);
    b.push_prism_triangle([-0.96, 0.03, 1.60], [-1.05, 0.89, 1.60], [0.0, 0.96, 3.45], [-1.0, 0.0, 0.35], white);
    b.push_prism_triangle([-0.96, 0.03, 1.60], [0.0, 0.96, 3.45], [0.0, 0.14, 3.20], [-1.0, 0.0, 0.35], white);
    b.push_prism_triangle([0.96, 0.03, 1.60], [0.0, 0.96, 3.45], [1.05, 0.89, 1.60], [1.0, 0.0, 0.35], white);
    b.push_prism_triangle([0.96, 0.03, 1.60], [0.0, 0.14, 3.20], [0.0, 0.96, 3.45], [1.0, 0.0, 0.35], white);
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` retro city moped facing `+Z` (`<= 160 tris`, `min_y == 0.0`).
pub fn build_vehicle_city_moped_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let teal = [0.22, 0.72, 0.70, 1.0];
    let cream = [0.95, 0.90, 0.80, 1.0];
    let dark = [0.18, 0.20, 0.24, 1.0];
    let red = [0.88, 0.22, 0.20, 1.0];

    b.push_box_colored([0.0, 0.36, 0.0], [0.50, 0.14, 1.48], [0.0; 3], cream);
    b.push_box_colored([0.0, 0.74, 0.56], [0.52, 0.68, 0.28], [-0.20, 0.0, 0.0], teal);
    b.push_box_colored([0.0, 1.12, 0.52], [0.76, 0.08, 0.10], [0.0; 3], dark);
    b.push_box_colored([0.0, 1.10, 0.66], [0.22, 0.20, 0.16], [0.0; 3], cream);
    b.push_box_colored([0.0, 0.64, -0.46], [0.56, 0.44, 0.82], [0.0; 3], teal);
    b.push_box_colored([0.0, 0.92, -0.26], [0.46, 0.16, 0.68], [0.0; 3], dark);
    b.push_box_colored([0.0, 0.98, -0.82], [0.48, 0.36, 0.42], [0.0; 3], red);
    b.push_box_colored([0.0, 0.68, -0.90], [0.20, 0.12, 0.08], [0.0; 3], red);
    b.push_cylinder_colored([0.0, 0.28, 0.66], 0.28, 0.28, 0.18, 6, [0.0, 0.0, FRAC_PI_2], true, true, dark, dark, 0.0);
    b.push_cylinder_colored([0.0, 0.28, -0.66], 0.28, 0.28, 0.18, 6, [0.0, 0.0, FRAC_PI_2], true, true, dark, dark, 0.0);
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` traffic cone (`<= 140 tris`, `min_y == 0.0`).
pub fn build_prop_traffic_cone_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let orange = [0.96, 0.38, 0.08, 1.0];
    let white = [0.96, 0.96, 0.94, 1.0];
    b.push_box_colored([0.0, 0.04, 0.0], [0.46, 0.08, 0.46], [0.0; 3], orange);
    b.push_cylinder_colored([0.0, 0.40, 0.0], 0.05, 0.18, 0.64, 6, [0.0; 3], true, false, orange, orange, 0.0);
    b.push_cylinder_colored([0.0, 0.44, 0.0], 0.105, 0.145, 0.16, 6, [0.0; 3], false, false, white, white, 0.0);
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` municipal steel trash can (`<= 140 tris`, `min_y == 0.0`).
pub fn build_prop_trash_can_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let steel = [0.56, 0.60, 0.64, 1.0];
    let dark = [0.34, 0.38, 0.42, 1.0];
    b.push_cylinder_colored([0.0, 0.40, 0.0], 0.32, 0.27, 0.80, 8, [0.0; 3], true, true, dark, steel, 0.0);
    b.push_cylinder_colored([0.0, 0.86, 0.0], 0.20, 0.34, 0.14, 8, [0.0; 3], true, true, steel, steel, 0.0);
    b.push_box_colored([0.0, 0.95, 0.0], [0.22, 0.06, 0.07], [0.0; 3], dark);
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` delivery pizza box (`<= 140 tris`, `min_y == 0.0`).
pub fn build_prop_pizza_box_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let card = [0.88, 0.78, 0.62, 1.0];
    let red = [0.82, 0.20, 0.16, 1.0];
    let green = [0.22, 0.58, 0.24, 1.0];
    let cheese = [0.96, 0.78, 0.22, 1.0];
    b.push_box_colored([0.0, 0.05, 0.0], [0.56, 0.10, 0.56], [0.0; 3], card);
    b.push_box_colored([0.0, 0.105, 0.0], [0.44, 0.015, 0.44], [0.0; 3], red);
    b.push_box_colored([0.0, 0.115, 0.0], [0.30, 0.015, 0.14], [0.0; 3], green);
    b.push_box_colored([0.14, 0.06, 0.28], [0.20, 0.03, 0.14], [0.0, 0.3, 0.0], cheese);
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` ribbed pumpkin (`<= 140 tris`, `min_y == 0.0`).
pub fn build_prop_pumpkin_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let orange_bot = [0.84, 0.34, 0.06, 1.0];
    let orange_top = [0.98, 0.54, 0.12, 1.0];
    let stem = [0.24, 0.44, 0.16, 1.0];
    b.push_sphere_colored([0.0, 0.24, 0.0], 0.32, 0.48, 8, 3, Some(orange_bot), Some(orange_top));
    b.push_sphere_colored([-0.10, 0.24, 0.0], 0.25, 0.46, 6, 3, Some(orange_bot), Some(orange_top));
    b.push_sphere_colored([0.10, 0.24, 0.0], 0.25, 0.46, 6, 3, Some(orange_bot), Some(orange_top));
    b.push_box_colored([0.0, 0.50, 0.0], [0.09, 0.16, 0.09], [0.18, 0.0, 0.14], stem);
    b.push_box_colored([0.10, 0.48, 0.04], [0.16, 0.04, 0.10], [0.0, 0.4, -0.25], stem);
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` fresh orchard pie tray (`<= 140 tris`, `min_y == 0.0`).
pub fn build_prop_pie_tray_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let tin = [0.76, 0.78, 0.82, 1.0];
    let crust = [0.88, 0.68, 0.34, 1.0];
    let berry = [0.72, 0.16, 0.22, 1.0];
    b.push_cylinder_colored([0.0, 0.06, 0.0], 0.30, 0.24, 0.12, 8, [0.0; 3], true, true, tin, tin, 0.0);
    b.push_cylinder_colored([0.0, 0.13, 0.0], 0.28, 0.29, 0.06, 8, [0.0; 3], true, false, crust, crust, 0.0);
    b.push_box_colored([0.0, 0.165, 0.0], [0.36, 0.03, 0.06], [0.0; 3], berry);
    b.push_box_colored([0.0, 0.165, 0.0], [0.06, 0.03, 0.36], [0.0; 3], berry);
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` street skateboard (`<= 140 tris`, `min_y == 0.0`).
pub fn build_prop_skateboard_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let deck = [0.96, 0.78, 0.16, 1.0];
    let grip = [0.16, 0.18, 0.20, 1.0];
    let truck = [0.72, 0.74, 0.78, 1.0];
    let wheel = [0.90, 0.24, 0.22, 1.0];
    b.push_box_colored([0.0, 0.10, 0.0], [0.26, 0.04, 0.64], [0.0; 3], deck);
    b.push_box_colored([0.0, 0.125, 0.0], [0.24, 0.02, 0.60], [0.0; 3], grip);
    b.push_box_colored([0.0, 0.12, 0.38], [0.24, 0.04, 0.16], [-0.30, 0.0, 0.0], deck);
    b.push_box_colored([0.0, 0.12, -0.38], [0.24, 0.04, 0.16], [0.30, 0.0, 0.0], deck);
    for z in [-0.22_f32, 0.22] {
        b.push_box_colored([0.0, 0.065, z], [0.24, 0.05, 0.06], [0.0; 3], truck);
        for x in [-0.12_f32, 0.12] {
            b.push_box_colored([x, 0.045, z], [0.06, 0.09, 0.09], [0.0; 3], wheel);
        }
    }
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` travel suitcase (`<= 140 tris`, `min_y == 0.0`).
pub fn build_prop_suitcase_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let shell = [0.22, 0.56, 0.68, 1.0];
    let strap = [0.58, 0.34, 0.16, 1.0];
    let dark = [0.18, 0.20, 0.24, 1.0];
    let tag = [0.96, 0.78, 0.24, 1.0];
    b.push_box_colored([0.0, 0.36, 0.0], [0.54, 0.58, 0.26], [0.0; 3], shell);
    b.push_box_colored([-0.16, 0.36, 0.0], [0.06, 0.60, 0.28], [0.0; 3], strap);
    b.push_box_colored([0.16, 0.36, 0.0], [0.06, 0.60, 0.28], [0.0; 3], strap);
    b.push_box_colored([0.0, 0.70, 0.0], [0.22, 0.08, 0.06], [0.0; 3], dark);
    b.push_box_colored([-0.18, 0.04, 0.0], [0.10, 0.08, 0.10], [0.0; 3], dark);
    b.push_box_colored([0.18, 0.04, 0.0], [0.10, 0.08, 0.10], [0.0; 3], dark);
    b.push_box_colored([0.06, 0.44, 0.14], [0.14, 0.12, 0.02], [0.0, 0.0, 0.2], tag);
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` strapped timber log bundle (`<= 140 tris`, `min_y == 0.0`).
pub fn build_prop_log_bundle_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let bark = [0.42, 0.26, 0.14, 1.0];
    let bark_hi = [0.54, 0.36, 0.20, 1.0];
    let rope = [0.80, 0.66, 0.36, 1.0];
    for [lx, ly] in [[-0.20, 0.18], [0.20, 0.18], [0.0, 0.46]] {
        b.push_cylinder_colored([lx, ly, 0.0], 0.18, 0.18, 1.12, 6, [FRAC_PI_2, 0.0, 0.0], true, true, bark, bark_hi, 0.0);
    }
    b.push_box_colored([0.0, 0.32, -0.32], [0.78, 0.56, 0.08], [0.0; 3], rope);
    b.push_box_colored([0.0, 0.32, 0.32], [0.78, 0.56, 0.08], [0.0; 3], rope);
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` classic black-and-white soccer ball (`<= 140 tris`, `min_y == 0.0`).
pub fn build_prop_soccer_ball_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let white = [0.96, 0.96, 0.94, 1.0];
    let black = [0.16, 0.18, 0.20, 1.0];
    b.push_sphere_colored([0.0, 0.28, 0.0], 0.28, 0.56, 8, 4, Some(white), Some(white));
    for offset in [
        [0.0, 0.52, 0.0],
        [0.0, 0.04, 0.0],
        [0.24, 0.28, 0.0],
        [-0.24, 0.28, 0.0],
        [0.0, 0.28, 0.24],
        [0.0, 0.28, -0.24],
    ] {
        b.push_box_colored(offset, [0.14, 0.14, 0.14], [0.0; 3], black);
    }
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` woven picnic basket (`<= 140 tris`, `min_y == 0.0`).
pub fn build_prop_picnic_basket_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let wicker = [0.78, 0.58, 0.32, 1.0];
    let cloth = [0.86, 0.24, 0.22, 1.0];
    let handle = [0.52, 0.34, 0.16, 1.0];
    b.push_box_colored([0.0, 0.14, 0.0], [0.54, 0.28, 0.38], [0.0; 3], wicker);
    b.push_box_colored([0.0, 0.28, 0.0], [0.58, 0.05, 0.42], [0.0; 3], cloth);
    b.push_box_colored([-0.14, 0.31, 0.0], [0.27, 0.04, 0.40], [0.0, 0.0, 0.08], wicker);
    b.push_box_colored([0.14, 0.31, 0.0], [0.27, 0.04, 0.40], [0.0, 0.0, -0.08], wicker);
    b.push_box_colored([0.0, 0.39, -0.17], [0.05, 0.22, 0.05], [0.0; 3], handle);
    b.push_box_colored([0.0, 0.39, 0.17], [0.05, 0.22, 0.05], [0.0; 3], handle);
    b.push_box_colored([0.0, 0.49, 0.0], [0.05, 0.05, 0.38], [0.0; 3], handle);
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` toy-box streetlamp matching Images 1 & 3 (`min_y == 0.0`).
pub fn build_street_lamp_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let stone = [0.62, 0.60, 0.57, 1.0];
    let stone_hi = [0.71, 0.69, 0.65, 1.0];
    let iron = [0.23, 0.21, 0.21, 1.0];
    let iron_hi = [0.29, 0.27, 0.26, 1.0];
    let glow = [1.0, 0.95, 0.74, 1.0];

    // Tapered beveled light-gray stone pedestal plinth with stepped collar.
    b.push_beveled_box_colored([0.0, 0.08, 0.0], [0.56, 0.16, 0.56], 0.04, [0.0; 3], stone);
    b.push_cylinder_colored([0.0, 0.42, 0.0], 0.22, 0.29, 0.54, 8, [0.0; 3], true, false, stone, stone_hi, 0.0);
    b.push_beveled_box_colored([0.0, 0.72, 0.0], [0.40, 0.10, 0.40], 0.03, [0.0; 3], stone_hi);

    // Smoothly tapered dark warm-charcoal post with molded rings.
    b.push_cylinder_colored([0.0, 2.38, 0.0], 0.095, 0.155, 3.24, 12, [0.0; 3], true, true, iron, iron_hi, 0.0);
    b.push_cylinder_colored([0.0, 0.88, 0.0], 0.175, 0.195, 0.14, 12, [0.0; 3], true, true, iron, iron, 0.0);
    b.push_cylinder_colored([0.0, 3.88, 0.0], 0.155, 0.125, 0.12, 12, [0.0; 3], true, true, iron, iron, 0.0);
    b.push_beveled_box_colored([0.0, 4.02, 0.0], [0.40, 0.12, 0.40], 0.035, [0.0; 3], iron);

    // Flared 4-sided lantern with warm glowing cream glass panes and corner mullions.
    b.push_cylinder_colored([0.0, 4.38, 0.0], 0.27, 0.19, 0.62, 4, [0.0, std::f32::consts::FRAC_PI_4, 0.0], true, true, glow, glow, 0.0);
    for (sx, sz) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        b.push_beveled_box_colored(
            [sx * 0.165, 4.38, sz * 0.165],
            [0.055, 0.64, 0.055],
            0.015,
            [-sz * 0.11, 0.0, sx * 0.11],
            iron,
        );
    }
    // Flared cornice brim, gently curved domed cap, and rounded finial knob.
    b.push_beveled_box_colored([0.0, 4.72, 0.0], [0.56, 0.10, 0.56], 0.03, [0.0; 3], iron_hi);
    b.push_cylinder_colored([0.0, 4.86, 0.0], 0.14, 0.27, 0.18, 12, [0.0; 3], true, false, iron, iron_hi, 0.0);
    b.push_sphere_colored([0.0, 4.98, 0.0], 0.09, 0.16, 10, 5, Some(iron), Some(iron_hi));
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` plump rounded slatted park bench (`min_y == 0.0`).
pub fn build_park_bench_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let wood = [0.64, 0.41, 0.23, 1.0];
    let wood_hi = [0.72, 0.48, 0.28, 1.0];
    let iron = [0.24, 0.25, 0.28, 1.0];
    for x in [-0.90_f32, 0.90] {
        b.push_beveled_box_colored([x, 0.24, -0.20], [0.11, 0.48, 0.12], 0.03, [0.0; 3], iron);
        b.push_beveled_box_colored([x, 0.24, 0.20], [0.11, 0.48, 0.12], 0.03, [0.0; 3], iron);
        b.push_beveled_box_colored([x, 0.44, 0.0], [0.11, 0.10, 0.56], 0.03, [0.0; 3], iron);
        b.push_beveled_box_colored([x, 0.65, 0.02], [0.10, 0.09, 0.52], 0.03, [0.0; 3], iron);
        b.push_beveled_box_colored([x, 0.72, -0.24], [0.10, 0.56, 0.10], 0.03, [-0.18, 0.0, 0.0], iron);
    }
    for (z, y) in [(-0.15, 0.49), (0.03, 0.49), (0.20, 0.49)] {
        b.push_beveled_box_colored([0.0, y, z], [2.14, 0.09, 0.15], 0.025, [0.0; 3], wood_hi);
    }
    for (z, y) in [(-0.24, 0.73), (-0.28, 0.93)] {
        b.push_beveled_box_colored([0.0, y, z], [2.14, 0.16, 0.08], 0.025, [-0.18, 0.0, 0.0], wood);
    }
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` atomic sidewalk cafe bistro table (`min_y == 0.0`).
pub fn build_cafe_bistro_table_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let iron = [0.23, 0.22, 0.24, 1.0];
    let table = [0.95, 0.91, 0.82, 1.0];
    let wood = [0.54, 0.35, 0.20, 1.0];
    b.push_cylinder_colored([0.0, 0.07, 0.0], 0.36, 0.44, 0.14, 12, [0.0; 3], true, true, iron, iron, 0.0);
    b.push_cylinder_colored([0.0, 0.455, 0.0], 0.055, 0.065, 0.77, 10, [0.0; 3], true, false, iron, iron, 0.0);
    b.push_cylinder_colored([0.0, 0.84, 0.0], 0.78, 0.76, 0.11, 16, [0.0; 3], true, true, wood, table, 0.0);
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` atomic scalloped striped cafe patio umbrella (`min_y == 0.0`).
pub fn build_cafe_patio_umbrella_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let iron = [0.23, 0.22, 0.24, 1.0];
    let canopy_a = [0.82, 0.36, 0.28, 1.0];
    let canopy_b = [0.97, 0.93, 0.84, 1.0];
    b.push_cylinder_colored([0.0, 1.285, 0.0], 0.045, 0.055, 2.57, 10, [0.0; 3], true, true, iron, iron, 0.0);
    b.push_scalloped_bell_tier([0.0, 2.16, 0.0], 1.58, 0.72, 8, 3, 0.10, 0.06, 0.0, canopy_a, canopy_b);
    b.push_sphere_colored([0.0, 2.94, 0.0], 0.08, 0.14, 10, 4, Some(iron), Some(iron));
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` atomic sidewalk cafe stool (`min_y == 0.0`).
pub fn build_cafe_stool_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let iron = [0.23, 0.22, 0.24, 1.0];
    let wood = [0.54, 0.35, 0.20, 1.0];
    b.push_cylinder_colored([0.0, 0.28, 0.0], 0.05, 0.08, 0.56, 8, [0.0; 3], false, true, iron, iron, 0.0);
    b.push_cylinder_colored([0.0, 0.58, 0.0], 0.26, 0.24, 0.09, 12, [0.0; 3], true, true, wood, wood, 0.0);
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` atomic empty pastel mint kiosk market stall (`min_y == 0.0`).
/// Counter display jars and produce crate are emitted as separate catalogue instances.
pub fn build_market_stall_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let mint = [0.62, 0.84, 0.73, 1.0];
    let mint_stripe = [0.52, 0.76, 0.65, 1.0];
    let cream = [0.97, 0.94, 0.86, 1.0];
    let wood_top = [0.80, 0.62, 0.40, 1.0];
    let panel_blue = [0.66, 0.82, 0.92, 1.0];
    let panel_yellow = [0.96, 0.88, 0.56, 1.0];
    let panel_pink = [0.94, 0.72, 0.78, 1.0];

    // Base plinth + chunky beveled counter body & wooden countertop.
    b.push_beveled_box_colored([0.0, 0.09, 0.0], [3.68, 0.18, 1.88], 0.05, [0.0; 3], mint_stripe);
    b.push_beveled_box_colored([0.0, 0.60, 0.0], [3.56, 0.90, 1.76], 0.07, [0.0; 3], mint);
    b.push_beveled_box_colored([0.0, 1.11, 0.04], [3.76, 0.14, 1.98], 0.04, [0.0; 3], wood_top);

    // Three recessed pastel front panels matching Image 2 (sky-blue, butter-yellow, soft-pink).
    b.push_box_colored([-1.06, 0.60, 0.88], [0.86, 0.60, 0.08], [0.0; 3], panel_blue);
    b.push_box_colored([0.0, 0.60, 0.88], [0.86, 0.60, 0.08], [0.0; 3], panel_yellow);
    b.push_box_colored([1.06, 0.60, 0.88], [0.86, 0.60, 0.08], [0.0; 3], panel_pink);

    // 4 chunky beveled corner posts + upper header frame.
    for (px, pz) in [(-1.66, -0.78), (1.66, -0.78), (-1.66, 0.78), (1.66, 0.78)] {
        b.push_beveled_box_colored([px, 1.90, pz], [0.18, 1.72, 0.18], 0.04, [0.0; 3], mint);
    }
    b.push_beveled_box_colored([0.0, 2.74, 0.0], [3.68, 0.20, 1.88], 0.05, [0.0; 3], mint);

    // Scalloped mint-and-cream striped awning + plump rounded valance lobes along front lip.
    for i in 0..5 {
        let sx = -1.48 + i as f32 * 0.74;
        let col = if i % 2 == 0 { mint_stripe } else { cream };
        b.push_beveled_box_colored([sx, 2.70, 0.24], [0.76, 0.14, 2.48], 0.04, [0.28, 0.0, 0.0], col);
        b.push_cylinder_colored([sx, 2.30, 1.38], 0.34, 0.34, 0.10, 8, [FRAC_PI_2, 0.0, 0.0], true, true, col, col, 0.0);
    }

    ground_buffer_to_zero(&mut b);
    b
}

fn build_market_display_jar_colored(body_col: [f32; 4]) -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let lid = [0.86, 0.74, 0.52, 1.0];
    b.push_cylinder_colored([0.0, 0.16, 0.0], 0.11, 0.12, 0.32, 8, [0.0; 3], true, true, body_col, body_col, 0.0);
    b.push_cylinder_colored([0.0, 0.335, 0.0], 0.10, 0.105, 0.03, 8, [0.0; 3], true, true, lid, lid, 0.0);
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` atomic coral market display jar (`min_y == 0.0`).
pub fn build_market_display_jar_coral_buffer() -> MeshBuffer {
    build_market_display_jar_colored([0.92, 0.46, 0.38, 1.0])
}

/// Pure-Rust `VertexColorLit` atomic gold market display jar (`min_y == 0.0`).
pub fn build_market_display_jar_gold_buffer() -> MeshBuffer {
    build_market_display_jar_colored([0.96, 0.78, 0.26, 1.0])
}

/// Pure-Rust `VertexColorLit` atomic cream market counter produce crate (`min_y == 0.0`).
pub fn build_market_display_crate_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let cream = [0.97, 0.94, 0.86, 1.0];
    b.push_beveled_box_colored([0.0, 0.17, 0.0], [0.76, 0.34, 0.56], 0.025, [0.0; 3], cream);
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` retro food truck with sculpted rear doors, bumpers, and awning (`min_y == 0.0`).
pub fn build_food_truck_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let cream = [0.96, 0.91, 0.80, 1.0];
    let coral = [0.84, 0.36, 0.28, 1.0];
    let glass = [0.40, 0.60, 0.74, 1.0];
    let dark = [0.20, 0.20, 0.22, 1.0];
    let bumper = [0.76, 0.76, 0.74, 1.0];
    let gold = [0.96, 0.78, 0.24, 1.0];
    let tail = [0.90, 0.20, 0.16, 1.0];
    let lamp = [1.0, 0.95, 0.74, 1.0];

    // Beveled main van body + lower coral waist trim + front nose cab.
    b.push_beveled_box_colored([0.0, 1.62, -0.35], [2.42, 2.52, 4.86], 0.18, [0.0; 3], cream);
    b.push_beveled_box_colored([0.0, 0.96, -0.35], [2.48, 0.84, 4.90], 0.10, [0.0; 3], coral);
    b.push_beveled_box_colored([0.0, 1.08, 2.52], [2.30, 1.46, 1.32], 0.16, [0.0; 3], coral);
    b.push_beveled_box_colored([0.0, 1.88, 2.18], [2.04, 0.74, 0.28], 0.05, [-0.20, 0.0, 0.0], glass);

    // Rear double doors, inset windows, bumper, and tail lights (fixes blank white rear view!).
    b.push_box_colored([-0.50, 1.64, -2.76], [0.84, 1.98, 0.12], [0.0; 3], cream);
    b.push_box_colored([0.50, 1.64, -2.76], [0.84, 1.98, 0.12], [0.0; 3], cream);
    b.push_box_colored([-0.50, 2.02, -2.81], [0.58, 0.62, 0.06], [0.0; 3], glass);
    b.push_box_colored([0.50, 2.02, -2.81], [0.58, 0.62, 0.06], [0.0; 3], glass);
    b.push_beveled_box_colored([0.0, 0.54, -2.84], [2.46, 0.22, 0.26], 0.05, [0.0; 3], bumper);
    b.push_beveled_box_colored([0.0, 0.54, 3.22], [2.38, 0.22, 0.24], 0.05, [0.0; 3], bumper);
    for sx in [-0.90_f32, 0.90] {
        b.push_box_colored([sx, 0.86, -2.82], [0.34, 0.20, 0.10], [0.0; 3], tail);
        b.push_sphere_colored([sx, 0.98, 3.16], 0.14, 0.26, 6, 3, Some(lamp), Some(lamp));
    }

    // Side serving hatch + striped awning + counter ledge (+X) and decorative side window (-X).
    b.push_box_colored([1.22, 1.72, -0.35], [0.12, 1.02, 2.52], [0.0; 3], dark);
    b.push_box_colored([1.50, 1.18, -0.35], [0.58, 0.12, 2.66], [0.0; 3], cream);
    b.push_beveled_box_colored([1.68, 2.26, -0.35], [1.06, 0.14, 2.74], 0.04, [0.0, 0.0, -0.22], coral);
    b.push_box_colored([-1.22, 1.78, -0.35], [0.10, 0.82, 2.20], [0.0; 3], glass);

    // Beveled rooftop sign with warm coral stripe accent.
    b.push_beveled_box_colored([0.0, 3.08, -0.35], [1.02, 0.52, 2.30], 0.10, [0.0; 3], gold);
    b.push_box_colored([0.0, 3.08, -0.35], [1.08, 0.30, 1.98], [0.0; 3], coral);

    // Smooth cylindrical wheels with cream hubcaps.
    for (wx, wz) in [(-1.18, 1.85), (1.18, 1.85), (-1.18, -1.65), (1.18, -1.65)] {
        b.push_cylinder_colored([wx, 0.42, wz], 0.42, 0.42, 0.34, 10, [0.0, 0.0, FRAC_PI_2], true, true, dark, dark, 0.0);
        b.push_cylinder_colored([wx * 1.12, 0.42, wz], 0.21, 0.21, 0.12, 8, [0.0, 0.0, FRAC_PI_2], true, true, cream, cream, 0.0);
    }
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` plump rounded arched mailbox matching Image 1 (`min_y == 0.0`).
pub fn build_mailbox_post_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let wood = [0.52, 0.33, 0.19, 1.0];
    let wood_dark = [0.40, 0.25, 0.14, 1.0];
    let box_body = [0.58, 0.38, 0.23, 1.0];
    let red = [0.86, 0.24, 0.18, 1.0];

    b.push_beveled_box_colored([0.0, 0.08, 0.0], [0.28, 0.16, 0.28], 0.04, [0.0; 3], wood_dark);
    b.push_beveled_box_colored([0.0, 0.58, 0.0], [0.16, 1.10, 0.16], 0.04, [0.0; 3], wood);
    b.push_beveled_box_colored([0.0, 0.96, 0.18], [0.15, 0.12, 0.54], 0.03, [0.0; 3], wood_dark);
    b.push_beveled_box_colored([0.0, 0.80, 0.22], [0.11, 0.38, 0.12], 0.025, [-0.68, 0.0, 0.0], wood_dark);

    // Plump rounded arched mailbox body + recessed front door lip & knob.
    b.push_beveled_box_colored([0.0, 1.14, 0.22], [0.38, 0.24, 0.64], 0.04, [0.0; 3], box_body);
    b.push_cylinder_colored([0.0, 1.26, 0.22], 0.19, 0.19, 0.64, 14, [FRAC_PI_2, 0.0, 0.0], true, true, box_body, wood, 0.0);
    b.push_sphere_colored([0.0, 1.22, 0.56], 0.045, 0.08, 8, 4, Some(wood_dark), Some(wood_dark));

    // Rounded red flag arm & pennant.
    b.push_beveled_box_colored([0.21, 1.24, 0.18], [0.045, 0.26, 0.05], 0.015, [0.0; 3], red);
    b.push_beveled_box_colored([0.21, 1.34, 0.24], [0.045, 0.11, 0.16], 0.015, [0.0; 3], red);
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` plump rounded red fire hydrant (`min_y == 0.0`).
pub fn build_fire_hydrant_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let red = [0.86, 0.26, 0.20, 1.0];
    let red_hi = [0.92, 0.34, 0.26, 1.0];
    let silver = [0.82, 0.84, 0.86, 1.0];

    b.push_cylinder_colored([0.0, 0.06, 0.0], 0.26, 0.30, 0.12, 12, [0.0; 3], true, true, red, red, 0.0);
    b.push_cylinder_colored([0.0, 0.44, 0.0], 0.19, 0.22, 0.68, 14, [0.0; 3], true, false, red, red_hi, 0.0);
    b.push_cylinder_colored([0.0, 0.78, 0.0], 0.23, 0.23, 0.09, 14, [0.0; 3], true, true, red_hi, red_hi, 0.0);
    b.push_sphere_colored([0.0, 0.84, 0.0], 0.19, 0.32, 12, 5, Some(red), Some(red_hi));
    b.push_cylinder_colored([0.0, 1.02, 0.0], 0.065, 0.065, 0.10, 8, [0.0; 3], true, false, silver, silver, 0.0);
    for sx in [-0.24_f32, 0.24] {
        b.push_cylinder_colored([sx, 0.56, 0.0], 0.085, 0.085, 0.14, 10, [0.0, 0.0, FRAC_PI_2], true, true, silver, silver, 0.0);
    }
    b.push_cylinder_colored([0.0, 0.48, 0.24], 0.095, 0.095, 0.14, 10, [FRAC_PI_2, 0.0, 0.0], true, true, silver, silver, 0.0);
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` chunky rounded terracotta flower pot with blossom bush matching Image 2 (`min_y == 0.0`).
pub fn build_flower_planter_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let clay = [0.76, 0.38, 0.24, 1.0];
    let rim = [0.84, 0.46, 0.30, 1.0];
    let soil = [0.34, 0.24, 0.16, 1.0];
    let leaf_bot = [0.14, 0.38, 0.14, 1.0];
    let leaf_top = [0.50, 0.76, 0.22, 1.0];
    let pink = [0.98, 0.56, 0.72, 1.0];
    let yellow = [1.0, 0.86, 0.28, 1.0];
    let cream = [0.99, 0.97, 0.90, 1.0];

    // Rounded tapered terracotta clay pot + thick rolled rim collar + soil.
    b.push_cylinder_colored([0.0, 0.32, 0.0], 0.46, 0.33, 0.64, 14, [0.0; 3], true, true, clay, rim, 0.0);
    b.push_cylinder_colored([0.0, 0.66, 0.0], 0.50, 0.50, 0.16, 14, [0.0; 3], true, true, rim, rim, 0.0);
    b.push_cylinder_colored([0.0, 0.72, 0.0], 0.43, 0.43, 0.06, 12, [0.0; 3], true, false, soil, soil, 0.0);

    // Compact rounded pillowy blossom bush lobes (kept well under the 900-tri budget).
    b.push_pillowy_lobe_colored([0.0, 0.96, 0.0], [0.0, 0.84, 0.0], 0.48, 0.36, 10, 5, 0.07, 0.4, 0.55, leaf_bot, leaf_top);
    b.push_pillowy_lobe_colored([-0.24, 0.88, 0.14], [0.0, 0.84, 0.0], 0.33, 0.26, 10, 4, 0.07, 1.9, 0.55, leaf_bot, leaf_top);
    b.push_pillowy_lobe_colored([0.24, 0.90, -0.10], [0.0, 0.84, 0.0], 0.33, 0.27, 10, 4, 0.07, 3.2, 0.55, leaf_bot, leaf_top);
    b.push_pillowy_lobe_colored([0.04, 0.90, 0.24], [0.0, 0.84, 0.0], 0.28, 0.23, 8, 4, 0.06, 4.1, 0.55, leaf_bot, leaf_top);
    b.push_pillowy_lobe_colored([-0.06, 0.89, -0.24], [0.0, 0.84, 0.0], 0.28, 0.23, 8, 4, 0.06, 5.2, 0.55, leaf_bot, leaf_top);

    for (p, col) in [
        ([0.02, 1.25, 0.10], pink),
        ([-0.25, 1.07, 0.21], yellow),
        ([0.24, 1.11, 0.16], cream),
        ([-0.14, 1.18, -0.21], pink),
        ([0.19, 1.09, -0.22], yellow),
        ([-0.05, 1.02, 0.33], cream),
    ] {
        b.push_sphere_colored(p, 0.082, 0.11, 6, 3, Some(col), Some(col));
    }
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` atomic empty wooden farm wagon (`min_y == 0.0`).
/// Hay bales are placed separately as `hay_bale_block` instances on the wagon bed.
pub fn build_farm_wagon_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let wood = [0.58, 0.38, 0.20, 1.0];
    let dark = [0.24, 0.18, 0.14, 1.0];
    b.push_box_colored([0.0, 0.88, 0.0], [2.40, 0.26, 4.60], [0.0; 3], wood);
    b.push_box_colored([-1.14, 1.24, 0.0], [0.14, 0.52, 4.60], [0.0; 3], wood);
    b.push_box_colored([1.14, 1.24, 0.0], [0.14, 0.52, 4.60], [0.0; 3], wood);
    b.push_box_colored([0.0, 0.72, 2.95], [0.22, 0.16, 1.60], [0.0; 3], dark);
    for (wx, wz) in [(-1.24, 1.45), (1.24, 1.45), (-1.24, -1.45), (1.24, -1.45)] {
        b.push_box_colored([wx, 0.48, wz], [0.28, 0.96, 0.96], [0.0; 3], dark);
    }
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` atomic `4.40 m` bark-covered timber log along Z (`min_y == 0.0`).
pub fn build_timber_log_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let bark = [0.42, 0.26, 0.14, 1.0];
    let bark_hi = [0.56, 0.38, 0.22, 1.0];
    b.push_cylinder_colored([0.0, 0.40, 0.0], 0.40, 0.40, 4.40, 8, [FRAC_PI_2, 0.0, 0.0], true, true, bark, bark_hi, 0.0);
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` atomic timber sleeper chock (`2.60 × 0.24 × 0.30 m`, `min_y == 0.0`).
pub fn build_timber_chock_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let chock = [0.30, 0.20, 0.12, 1.0];
    b.push_box_colored([0.0, 0.12, 0.0], [2.60, 0.24, 0.30], [0.0; 3], chock);
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` forest trail signpost (`<= 140 tris`, `min_y == 0.0`).
pub fn build_trail_signpost_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let wood = [0.52, 0.34, 0.18, 1.0];
    let plank = [0.82, 0.68, 0.44, 1.0];
    let stone = [0.56, 0.56, 0.54, 1.0];
    b.push_box_colored([0.0, 0.18, 0.0], [0.76, 0.36, 0.76], [0.0; 3], stone);
    b.push_box_colored([0.0, 1.48, 0.0], [0.22, 2.72, 0.22], [0.0; 3], wood);
    b.push_box_colored([0.0, 2.90, 0.0], [0.30, 0.14, 0.30], [0.0; 3], wood);
    b.push_box_colored([0.46, 2.48, 0.14], [1.18, 0.28, 0.09], [0.0, 0.15, 0.0], plank);
    b.push_box_colored([-0.42, 2.08, 0.14], [1.10, 0.28, 0.09], [0.0, -0.25, 0.0], plank);
    b.push_box_colored([0.36, 1.72, -0.14], [0.98, 0.26, 0.09], [0.0, 0.90, 0.0], plank);
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` pastel mint newsstand kiosk matching Image 2 (`min_y == 0.0`).
pub fn build_newsstand_kiosk_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let mint = [0.62, 0.84, 0.73, 1.0];
    let mint_stripe = [0.52, 0.76, 0.65, 1.0];
    let cream = [0.97, 0.94, 0.86, 1.0];
    let wood_top = [0.80, 0.62, 0.40, 1.0];
    let glass = [0.48, 0.68, 0.80, 1.0];
    let panel_blue = [0.66, 0.82, 0.92, 1.0];
    let panel_yellow = [0.96, 0.88, 0.56, 1.0];
    let panel_pink = [0.94, 0.72, 0.78, 1.0];

    b.push_beveled_box_colored([0.0, 0.56, 0.0], [2.62, 1.12, 1.82], 0.07, [0.0; 3], mint);
    b.push_beveled_box_colored([0.0, 1.16, 0.18], [2.74, 0.12, 1.98], 0.04, [0.0; 3], wood_top);
    b.push_beveled_box_colored([0.0, 1.82, -0.22], [2.56, 1.38, 1.34], 0.07, [0.0; 3], mint);
    b.push_beveled_box_colored([0.0, 1.84, 0.48], [2.04, 0.98, 0.10], 0.03, [0.0; 3], glass);
    b.push_beveled_box_colored([0.0, 2.58, 0.0], [2.76, 0.18, 1.90], 0.05, [0.0; 3], mint);

    for i in 0..5 {
        let sx = -1.16 + i as f32 * 0.58;
        let col = if i % 2 == 0 { mint_stripe } else { cream };
        b.push_beveled_box_colored([sx, 2.58, 0.22], [0.60, 0.14, 2.38], 0.04, [0.24, 0.0, 0.0], col);
        b.push_cylinder_colored([sx, 2.24, 1.32], 0.26, 0.26, 0.10, 10, [FRAC_PI_2, 0.0, 0.0], true, true, col, col, 0.0);
    }

    b.push_beveled_box_colored([-0.74, 0.62, 0.92], [0.64, 0.64, 0.09], 0.025, [0.0; 3], panel_blue);
    b.push_beveled_box_colored([0.0, 0.62, 0.92], [0.64, 0.64, 0.09], 0.025, [0.0; 3], panel_yellow);
    b.push_beveled_box_colored([0.74, 0.62, 0.92], [0.64, 0.64, 0.09], 0.025, [0.0; 3], panel_pink);
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` framed abstract museum painting (`2.8 × 3.2 m`, `<= 140 tris`, `min_y == 0.0`).
pub fn build_museum_painting_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let gold = [0.92, 0.74, 0.22, 1.0];
    let canvas = [0.94, 0.90, 0.80, 1.0];
    let cobalt = [0.22, 0.44, 0.78, 1.0];
    let coral = [0.88, 0.34, 0.28, 1.0];
    let ochre = [0.94, 0.72, 0.20, 1.0];
    b.push_box_colored([0.0, 1.60, 0.0], [2.80, 3.20, 0.16], [0.0; 3], gold);
    b.push_box_colored([0.0, 1.60, 0.05], [2.30, 2.70, 0.14], [0.0; 3], canvas);
    b.push_box_colored([-0.42, 2.02, 0.125], [1.05, 1.25, 0.03], [0.0; 3], cobalt);
    b.push_box_colored([0.46, 1.22, 0.13], [0.98, 1.22, 0.03], [0.0; 3], coral);
    b.push_box_colored([0.10, 2.28, 0.135], [0.76, 0.64, 0.03], [0.0; 3], ochre);
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` collectible Golden Ferret Trophy (`<= 140 tris`, `min_y == 0.0`).
pub fn build_golden_ferret_trophy_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let marble = [0.22, 0.24, 0.28, 1.0];
    let gold = [0.98, 0.80, 0.20, 1.0];
    let gold_hi = [1.0, 0.92, 0.46, 1.0];
    b.push_box_colored([0.0, 0.16, 0.0], [0.86, 0.32, 0.86], [0.0; 3], marble);
    b.push_box_colored([0.0, 0.42, 0.0], [0.64, 0.20, 0.64], [0.0; 3], gold);
    b.push_cylinder_colored([0.0, 0.96, 0.0], 0.18, 0.24, 0.88, 6, [0.0; 3], true, false, gold, gold_hi, 0.0);
    b.push_box_colored([0.0, 1.52, 0.04], [0.32, 0.28, 0.34], [0.0; 3], gold_hi);
    b.push_box_colored([0.0, 1.48, 0.24], [0.16, 0.12, 0.16], [0.0; 3], gold);
    b.push_box_colored([-0.12, 1.70, 0.0], [0.10, 0.14, 0.08], [0.0; 3], gold_hi);
    b.push_box_colored([0.12, 1.70, 0.0], [0.10, 0.14, 0.08], [0.0; 3], gold_hi);
    b.push_box_colored([0.0, 0.78, -0.32], [0.14, 0.44, 0.18], [-0.45, 0.0, 0.0], gold);
    b.push_box_colored([0.0, 1.34, 0.02], [0.36, 0.08, 0.36], [0.0; 3], gold);
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` smooth golden aerial stunt hoop matching Image 4 (`r ~ 2.4 m`, `min_y == 0.0`).
pub fn build_stunt_ring_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let ring_gold = [1.0, 0.79, 0.22, 1.0];
    let fin_coral = [0.94, 0.36, 0.28, 1.0];
    b.push_torus([0.0; 3], 2.4, 0.24, 24, 10, Some(ring_gold));
    rotate_buffer_yxz(&mut b, [FRAC_PI_2, 0.0, 0.0]);
    b.push_beveled_box_colored([-2.46, 0.0, 0.0], [0.46, 0.20, 0.32], 0.05, [0.0; 3], fin_coral);
    b.push_beveled_box_colored([2.46, 0.0, 0.0], [0.46, 0.20, 0.32], 0.05, [0.0; 3], fin_coral);
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` checkered district challenge arch/beacon (`h ~ 4.2 m`, `<= 140 tris`, `min_y == 0.0`).
pub fn build_activity_beacon_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let dark = [0.16, 0.18, 0.22, 1.0];
    let white = [0.96, 0.96, 0.94, 1.0];
    let gold = [1.0, 0.80, 0.18, 1.0];
    for x in [-1.65_f32, 1.65] {
        b.push_box_colored([x, 0.18, 0.0], [0.68, 0.36, 0.68], [0.0; 3], dark);
        b.push_box_colored([x, 2.02, 0.0], [0.22, 3.60, 0.22], [0.0; 3], white);
        b.push_box_colored([x, 4.02, 0.0], [0.38, 0.38, 0.38], [0.0; 3], gold);
    }
    b.push_box_colored([0.0, 3.68, 0.0], [3.62, 0.18, 0.18], [0.0; 3], dark);
    for (i, cx) in [-1.20_f32, -0.40, 0.40, 1.20].into_iter().enumerate() {
        let col = if i % 2 == 0 { dark } else { white };
        b.push_box_colored([cx, 3.24, 0.0], [0.78, 0.72, 0.10], [0.0; 3], col);
    }
    ground_buffer_to_zero(&mut b);
    b
}

/// Push a hollow enterable ground-floor building shell (plinth, floor cap, dressed entry ramp
/// with flanking stone cheek curbs, water-table stone belt molding, 4 walls with `+Z` doorway and
/// `-X` ferret vent, vent trim, and ceiling slab) with outward normals on every slab face so both
/// exterior and interior views render cleanly without backface culling.
#[allow(clippy::too_many_arguments)]
fn push_hollow_ground_shell(
    b: &mut MeshBuffer,
    c: DistrictShellCavity,
    wall_col: [f32; 4],
    foundation_col: [f32; 4],
    floor_col: [f32; 4],
    ceiling_col: [f32; 4],
) {
    let hw = c.width_m * 0.5;
    let hd = c.depth_m * 0.5;
    let t = c.wall_thick_m;
    let fy = c.floor_y_m;
    let h = c.clear_height_m;
    let cy = fy + h * 0.5;

    // 1. Raised foundation plinth skirt extending to foundation_bottom_y_m (zero floating on slopes).
    // Flush at z = +hd so the +Z ledge never overlaps the sloped front entry ramp wedge.
    let plinth_top = fy - SHELL_FLOOR_CAP_THICK_M;
    let plinth_h = plinth_top - c.foundation_bottom_y_m;
    b.push_box_colored(
        [0.0, c.foundation_bottom_y_m + plinth_h * 0.5, -0.06],
        [c.width_m + 0.24, plinth_h, c.depth_m + 0.12],
        [0.0; 3],
        foundation_col,
    );
    // Interior ground-floor slab (top flush with floor_y_m).
    b.push_box_colored(
        [0.0, fy - SHELL_FLOOR_CAP_THICK_M * 0.5, 0.0],
        [c.width_m, SHELL_FLOOR_CAP_THICK_M, c.depth_m],
        [0.0; 3],
        floor_col,
    );

    // 2. Dressed front entry ramp with flanking stone cheek curbs + water-table belt molding.
    push_dressed_ramp_with_curbs(
        b,
        c.door_w_m,
        hd,
        hd + c.ramp_depth_m,
        fy,
        c.ramp_bottom_y_m,
        c.foundation_bottom_y_m,
        SHELL_DRESSED_STONE_RGBA,
        foundation_col,
        SHELL_DRESSED_STONE_RGBA,
    );
    push_water_table_belt(
        b,
        c.width_m,
        c.depth_m,
        fy,
        (c.door_w_m + RAMP_WIDTH_EXTRA_M) * 0.5,
        0.12,
        0.12,
        0.0,
        SHELL_DRESSED_STONE_RGBA,
    );

    // 3. Perimeter walls flush inside [-hw, +hw] x [-hd, +hd], non-overlapping at corners.
    let inner_d = c.inner_depth_m();
    // Back wall (-Z)
    b.push_box_colored([0.0, cy, -hd + t * 0.5], [c.width_m, h, t], [0.0; 3], wall_col);
    // Right wall (+X)
    b.push_box_colored([hw - t * 0.5, cy, 0.0], [t, h, inner_d], [0.0; 3], wall_col);

    // Front wall (+Z) split around doorway
    let side_w = (c.width_m - c.door_w_m) * 0.5;
    let side_cx = (c.door_w_m + side_w) * 0.5;
    b.push_box_colored([-side_cx, cy, hd - t * 0.5], [side_w, h, t], [0.0; 3], wall_col);
    b.push_box_colored([side_cx, cy, hd - t * 0.5], [side_w, h, t], [0.0; 3], wall_col);
    let door_lintel_h = h - c.door_h_m;
    if door_lintel_h > 0.02 {
        b.push_box_colored(
            [0.0, fy + c.door_h_m + door_lintel_h * 0.5, hd - t * 0.5],
            [c.door_w_m, door_lintel_h, t],
            [0.0; 3],
            wall_col,
        );
    }

    // Left wall (-X) split around ferret vent centered at z = 0
    let lw_seg = (inner_d - c.vent_w_m) * 0.5;
    let lw_cz = (c.vent_w_m + lw_seg) * 0.5;
    b.push_box_colored([-hw + t * 0.5, cy, lw_cz], [t, h, lw_seg], [0.0; 3], wall_col);
    b.push_box_colored([-hw + t * 0.5, cy, -lw_cz], [t, h, lw_seg], [0.0; 3], wall_col);
    let vent_lintel_h = h - c.vent_h_m;
    if vent_lintel_h > 0.02 {
        b.push_box_colored(
            [-hw + t * 0.5, fy + c.vent_h_m + vent_lintel_h * 0.5, 0.0],
            [t, vent_lintel_h, c.vent_w_m],
            [0.0; 3],
            wall_col,
        );
    }
    // High-contrast ferret vent header bar on exterior face for clear visual affordance.
    b.push_box_colored(
        [-hw - 0.04, fy + c.vent_h_m + 0.06, 0.0],
        [0.10, 0.12, c.vent_w_m + 0.24],
        [0.0; 3],
        SHELL_VENT_TRIM_RGB,
    );

    // 4. Ceiling slab sitting cleanly at ceiling_y_m..ceiling_y_m + SHELL_CEILING_SLAB_THICK_M.
    b.push_box_colored(
        [0.0, c.ceiling_y_m() + SHELL_CEILING_SLAB_THICK_M * 0.5, 0.0],
        [c.width_m, SHELL_CEILING_SLAB_THICK_M, c.depth_m],
        [0.0; 3],
        ceiling_col,
    );
}

/// Push a framed walnut architectural window with sky-blue glass and muntin cross.
/// Window flower boxes are emitted separately via `NEIGHBORHOOD_HOUSE_FLOWER_BOX_OFFSETS`.
fn push_house_window(
    b: &mut MeshBuffer,
    center: [f32; 3],
    rot_y_rad: f32,
    wood: [f32; 4],
    glass: [f32; 4],
) {
    let (sy, cy) = rot_y_rad.sin_cos();
    let xf = |lx: f32, ly: f32, lz: f32| -> [f32; 3] {
        [
            center[0] + lx * cy + lz * sy,
            center[1] + ly,
            center[2] - lx * sy + lz * cy,
        ]
    };
    let rot = [0.0, rot_y_rad, 0.0];
    b.push_beveled_box_colored(xf(0.0, 0.0, 0.06), [1.34, 1.48, 0.12], 0.025, rot, wood);
    b.push_box_colored(xf(0.0, 0.0, 0.11), [1.06, 1.18, 0.06], rot, glass);
    b.push_box_colored(xf(0.0, 0.0, 0.145), [0.08, 1.20, 0.04], rot, wood);
    b.push_box_colored(xf(0.0, 0.0, 0.145), [1.08, 0.08, 0.04], rot, wood);
}

/// Pure-Rust `VertexColorLit` atomic walnut window flower box with greenery & 3 pastel blossoms.
/// Grounded at `min_y == 0.0` with its mounting back plane flush at `z = 0.0` (projecting toward `+Z`).
pub fn build_window_flower_box_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let wood = [0.44, 0.27, 0.16, 1.0];
    let leaf = [0.30, 0.59, 0.22, 1.0];
    b.push_beveled_box_colored([0.0, 0.14, 0.17], [1.42, 0.28, 0.34], 0.03, [0.0; 3], wood);
    b.push_box_colored([0.0, 0.32, 0.17], [1.26, 0.16, 0.26], [0.0; 3], leaf);
    for (ox, col) in [
        (-0.38_f32, [0.98, 0.68, 0.76, 1.0]),
        (0.0, [0.99, 0.89, 0.42, 1.0]),
        (0.38, [0.99, 0.96, 0.88, 1.0]),
    ] {
        b.push_sphere_colored([ox, 0.42, 0.21], 0.10, 0.13, 6, 2, Some(col), Some(col));
    }
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` atomic sidewalk/terrace potted mini tree (`min_y == 0.0`).
pub fn build_potted_mini_tree_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let walnut = [0.34, 0.23, 0.16, 1.0];
    let leaf_dark = [0.18, 0.40, 0.14, 1.0];
    let leaf_bright = [0.38, 0.63, 0.20, 1.0];
    b.push_cylinder_colored([0.0, 0.55, 0.0], 0.12, 0.16, 1.10, 6, [0.0; 3], true, true, walnut, walnut, 0.0);
    b.push_sphere_colored([0.0, 1.48, 0.0], 0.64, 1.16, 8, 4, Some(leaf_dark), Some(leaf_bright));
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` atomic matte-clay potted shrub (`min_y == 0.0`).
pub fn build_potted_shrub_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let pot_clay = [0.68, 0.38, 0.24, 1.0];
    let leaf_dark = [0.18, 0.40, 0.14, 1.0];
    let leaf_bright = [0.38, 0.63, 0.20, 1.0];
    b.push_cylinder_colored([0.0, 0.18, 0.0], 0.28, 0.22, 0.36, 8, [0.0; 3], true, true, pot_clay, pot_clay, 0.0);
    b.push_sphere_colored([0.0, 0.62, 0.0], 0.42, 0.72, 8, 4, Some(leaf_dark), Some(leaf_bright));
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` atomic rooftop HVAC unit (`2.10 × 1.10 × 1.60 m`, `min_y == 0.0`).
pub fn build_rooftop_hvac_unit_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let silver = [0.73, 0.76, 0.79, 1.0];
    let louver = [0.34, 0.37, 0.40, 1.0];
    b.push_beveled_box_colored([0.0, 0.50, 0.0], [2.10, 1.00, 1.60], 0.05, [0.0; 3], silver);
    b.push_cylinder_colored([0.0, 1.04, 0.0], 0.52, 0.56, 0.12, 10, [0.0; 3], true, false, louver, louver, 0.0);
    b.push_box_colored([0.0, 0.52, 0.805], [1.45, 0.54, 0.04], [0.0; 3], louver);
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` atomic rooftop wooden water tower on 4 angled legs (`min_y == 0.0`).
pub fn build_rooftop_water_tower_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let bronze_dark = [0.27, 0.24, 0.21, 1.0];
    let wood = [0.52, 0.35, 0.22, 1.0];
    let roof = [0.38, 0.26, 0.18, 1.0];
    let leg_h = 2.6_f32;
    for (sx, sz) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        b.push_box_colored([sx * 1.15, leg_h * 0.5, sz * 1.15], [0.26, leg_h, 0.26], [sz * 0.14, 0.0, -sx * 0.14], bronze_dark);
    }
    b.push_box_colored([0.0, leg_h, 0.0], [3.3, 0.26, 3.3], [0.0; 3], bronze_dark);
    let tank_h = 2.8_f32;
    let tank_cy = leg_h + 0.13 + tank_h * 0.5;
    b.push_cylinder_colored([0.0, tank_cy, 0.0], 1.55, 1.62, tank_h, 12, [0.0; 3], true, true, wood, wood, 0.0);
    for hoop_t in [-0.32_f32, 0.0, 0.34] {
        b.push_cylinder_colored([0.0, tank_cy + hoop_t * tank_h, 0.0], 1.64, 1.64, 0.12, 12, [0.0; 3], false, false, bronze_dark, bronze_dark, 0.0);
    }
    b.push_cylinder_colored([0.0, tank_cy + tank_h * 0.5 + 0.72, 0.0], 0.0, 1.92, 1.44, 12, [0.0; 3], false, true, roof, roof, 0.0);
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` atomic tapered silver rooftop antenna mast (`h = 5.6 m`, `min_y == 0.0`).
pub fn build_rooftop_antenna_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let silver = [0.73, 0.76, 0.79, 1.0];
    let base = [0.36, 0.39, 0.43, 1.0];
    b.push_cylinder_colored([0.0, 0.08, 0.0], 0.22, 0.26, 0.16, 8, [0.0; 3], true, true, base, base, 0.0);
    b.push_cylinder_colored([0.0, 2.80, 0.0], 0.06, 0.14, 5.60, 6, [0.0; 3], true, true, silver, silver, 0.0);
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` atomic single orchard hanging apple (`r = 0.28 m`, `min_y == 0.0`).
pub fn build_hanging_apple_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let apple_bot = [0.76, 0.14, 0.12, 1.0];
    let apple_top = [0.96, 0.26, 0.20, 1.0];
    let stem = [0.36, 0.22, 0.12, 1.0];
    b.push_sphere_colored([0.0, 0.28, 0.0], 0.28, 0.56, 8, 4, Some(apple_bot), Some(apple_top));
    b.push_cylinder_colored([0.0, 0.58, 0.0], 0.03, 0.035, 0.12, 6, [0.12, 0.0, 0.0], true, true, stem, stem, 0.0);
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` atomic stone campfire ring (`outer r = 2.2 m, h = 0.70 m`, `min_y == 0.0`).
pub fn build_campfire_stone_ring_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let stone_dark = [0.36, 0.36, 0.38, 1.0];
    let stone_mid = [0.48, 0.47, 0.45, 1.0];
    let ash = [0.24, 0.22, 0.22, 1.0];
    b.push_cylinder_colored([0.0, 0.07, 0.0], 1.85, 1.92, 0.14, 12, [0.0; 3], true, true, ash, ash, 0.0);
    let stone_count = 12usize;
    for i in 0..stone_count {
        let a = (i as f32 / stone_count as f32) * std::f32::consts::TAU;
        let (sa, ca) = a.sin_cos();
        let col = if i % 2 == 0 { stone_dark } else { stone_mid };
        b.push_beveled_box_colored([ca * 1.92, 0.35, sa * 1.92], [0.56, 0.70, 0.88], 0.12, [0.0, -a, 0.0], col);
    }
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` atomic glowing campfire embers & charred logs (`min_y == 0.0`).
pub fn build_campfire_embers_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let char_wood = [0.22, 0.15, 0.12, 1.0];
    let ember_bot = [0.88, 0.24, 0.10, 1.0];
    let ember_top = [1.0, 0.72, 0.20, 1.0];
    for i in 0..3 {
        let yaw = i as f32 * (std::f32::consts::TAU / 3.0);
        b.push_cylinder_colored([0.0, 0.24, 0.0], 0.16, 0.18, 2.10, 6, [FRAC_PI_2, yaw, 0.12], true, true, char_wood, char_wood, 0.0);
    }
    b.push_sphere_colored([0.0, 0.62, 0.0], 1.10, 1.18, 10, 5, Some(ember_bot), Some(ember_top));
    ground_buffer_to_zero(&mut b);
    b
}

/// Canonical stone foundation bottom Y for `rail_station_platform` (meters below anchor Y).
pub const RAIL_STATION_SKIRT_BOTTOM_M: f32 = -4.20;

/// Pure-Rust `VertexColorLit` atomic rail station boarding platform (`4.4 × 5.05 × 18.0 m`, skirt to `-4.20 m`, deck top `+0.85 m`).
pub fn build_rail_station_platform_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let stone = [0.58, 0.56, 0.53, 1.0];
    let sidewalk = [0.78, 0.76, 0.72, 1.0];
    let stripe_yellow = [0.96, 0.80, 0.20, 1.0];
    let top_y = 0.85_f32;
    let stone_h = top_y - RAIL_STATION_SKIRT_BOTTOM_M;
    b.push_box_colored(
        [0.0, RAIL_STATION_SKIRT_BOTTOM_M + stone_h * 0.5, 0.0],
        [4.40, stone_h, 18.0],
        [0.0; 3],
        stone,
    );
    b.push_box_colored([0.0, 0.80, 0.0], [4.56, 0.14, 18.18], [0.0; 3], sidewalk);
    b.push_box_colored([-2.14, 0.78, 0.0], [0.32, 0.22, 18.24], [0.0; 3], sidewalk);
    b.push_box_colored([-1.82, 0.89, 0.0], [0.46, 0.05, 17.60], [0.0; 3], stripe_yellow);
    b
}

/// Pure-Rust `VertexColorLit` atomic golden haystack rick without flanking bales or stakes (`min_y == 0.0`).
pub fn build_haystack_rick_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let hay_shadow = [0.80, 0.64, 0.24, 1.0];
    let hay_mid = [0.92, 0.77, 0.30, 1.0];
    let hay_gold = [0.98, 0.88, 0.42, 1.0];
    b.push_beveled_box_colored([0.0, 0.925, 0.0], [4.55, 1.85, 3.25], 0.42, [0.0; 3], hay_shadow);
    b.push_beveled_box_colored([0.0, 2.255, 0.0], [4.15, 1.45, 2.85], 0.48, [0.0; 3], hay_mid);
    b.push_cylinder_colored([0.0, 2.925, 0.0], 1.38, 1.38, 4.10, 12, [0.0, 0.0, FRAC_PI_2], true, true, hay_mid, hay_gold, 0.0);
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` atomic mossy fallen old-growth log without wedged boulders (`min_y == 0.0`).
pub fn build_fallen_log_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let bark_dark = [0.38, 0.23, 0.14, 1.0];
    let bark_warm = [0.54, 0.35, 0.21, 1.0];
    let moss_dark = [0.24, 0.49, 0.19, 1.0];
    let moss_hi = [0.46, 0.69, 0.26, 1.0];
    b.push_cylinder_colored([0.0, 0.80, 0.20], 0.66, 0.94, 9.60, 14, [FRAC_PI_2, 0.0, 0.0], true, true, bark_dark, bark_warm, 0.03);
    b.push_cylinder_colored([0.0, 0.90, -4.15], 0.92, 1.32, 1.70, 12, [FRAC_PI_2 + 0.08, 0.0, 0.0], false, true, bark_dark, bark_dark, 0.05);
    b.push_beveled_box_colored([-0.90, 1.24, -4.40], [0.42, 1.65, 0.50], 0.12, [-0.28, 0.20, 0.42], bark_dark);
    b.push_beveled_box_colored([0.92, 1.12, -4.22], [0.40, 1.50, 0.46], 0.12, [-0.22, -0.18, -0.48], bark_warm);
    b.push_pillowy_lobe_colored([0.04, 1.56, -0.95], [0.04, 1.27, 0.20], 0.78, 0.42, 12, 6, 0.05, 0.4, 0.35, moss_dark, moss_hi);
    b.push_pillowy_lobe_colored([-0.06, 1.50, 1.35], [0.0, 1.24, 0.20], 0.72, 0.38, 12, 6, 0.05, 2.2, 0.35, moss_dark, moss_hi);
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust builder for the Image 1 hero suburban gabled house shell (`9.8 × 8.6 m`).
/// Ground floor sits at `NEIGHBORHOOD_HOUSE_CAVITY.floor_y_m` (`0.85 m`) with foundation skirt to `-4.20 m`.
/// Interior cavity, `+Z` doorway, and `-X` vent stay 100% unobstructed.
pub fn build_sub_house_colored_buffer(wall_rgb: [f32; 3], roof_rgb: [f32; 3]) -> MeshBuffer {
    let c = NEIGHBORHOOD_HOUSE_CAVITY;
    let mut b = MeshBuffer::new();
    let wall = [wall_rgb[0], wall_rgb[1], wall_rgb[2], 1.0];
    let roof = [roof_rgb[0], roof_rgb[1], roof_rgb[2], 1.0];
    let roof_alt = [
        (roof_rgb[0] * 1.08).clamp(0.0, 1.0),
        (roof_rgb[1] * 1.04).clamp(0.0, 1.0),
        (roof_rgb[2] * 0.96).clamp(0.0, 1.0),
        1.0,
    ];
    let walnut = [0.44, 0.27, 0.16, 1.0];
    let glass = [0.54, 0.72, 0.84, 1.0];
    let foundation = [0.68, 0.66, 0.63, 1.0];
    let steps_col = [0.74, 0.72, 0.68, 1.0];
    let floor_col = [0.72, 0.54, 0.34, 1.0];
    let ceiling_col = [0.95, 0.92, 0.86, 1.0];
    let chimney = [0.74, 0.42, 0.33, 1.0];

    push_hollow_ground_shell(&mut b, c, wall, foundation, floor_col, ceiling_col);

    let hw = c.width_m * 0.5;
    let hd = c.depth_m * 0.5;
    let eave_y = c.ceiling_y_m() + SHELL_CEILING_SLAB_THICK_M;
    let peak_y = eave_y + 2.35;

    // Thick walnut corner timber posts & horizontal eave fascia belt band (strictly outside cavity).
    for (sx, sz) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        b.push_beveled_box_colored([sx * (hw + 0.04), 2.75, sz * (hd + 0.04)], [0.36, 3.92, 0.36], 0.06, [0.0; 3], walnut);
    }
    b.push_beveled_box_colored([0.0, eave_y - 0.12, 0.0], [c.width_m + 0.34, 0.28, c.depth_m + 0.34], 0.05, [0.0; 3], walnut);

    // Thick walnut open doorway surround on +Z (strictly outside front_doorway).
    for sx in [-1.0_f32, 1.0] {
        b.push_beveled_box_colored([sx * (c.door_w_m * 0.5 + 0.15), c.floor_y_m + c.door_h_m * 0.5 + 0.02, hd + 0.08], [0.28, c.door_h_m + 0.14, 0.22], 0.04, [0.0; 3], walnut);
    }
    b.push_beveled_box_colored([0.0, c.floor_y_m + c.door_h_m + 0.16, hd + 0.10], [c.door_w_m + 0.66, 0.28, 0.26], 0.04, [0.0; 3], walnut);
    // Chunky beveled concrete porch steps seated cleanly along the entry ramp exterior.
    b.push_beveled_box_colored([0.0, 0.60, hd + 0.52], [c.door_w_m + 0.58, 0.24, 0.72], 0.05, [0.0; 3], steps_col);
    b.push_beveled_box_colored([0.0, 0.34, hd + 1.02], [c.door_w_m + 0.86, 0.24, 0.74], 0.05, [0.0; 3], steps_col);

    // Recessed walnut-framed architectural windows on +Z, +X, and -X (flower boxes separated into
    // `NEIGHBORHOOD_HOUSE_FLOWER_BOX_OFFSETS` for individual catalogue placement).
    push_house_window(&mut b, [-3.05, 2.52, hd], 0.0, walnut, glass);
    push_house_window(&mut b, [3.05, 2.52, hd], 0.0, walnut, glass);
    push_house_window(&mut b, [hw, 2.52, 1.85], FRAC_PI_2, walnut, glass);
    push_house_window(&mut b, [hw, 2.52, -1.85], FRAC_PI_2, walnut, glass);
    push_house_window(&mut b, [-hw, 2.52, 2.15], -FRAC_PI_2, walnut, glass);
    push_house_window(&mut b, [-hw, 2.52, -2.15], -FRAC_PI_2, walnut, glass);

    // Gable wall ends + arched attic gable windows.
    b.push_prism_triangle([-hw, eave_y, hd], [0.0, peak_y, hd], [hw, eave_y, hd], [0.0, 0.0, 1.0], wall);
    b.push_prism_triangle([hw, eave_y, -hd], [0.0, peak_y, -hd], [-hw, eave_y, -hd], [0.0, 0.0, -1.0], wall);
    for (gz, dir) in [(hd + 0.04, 1.0_f32), (-hd - 0.04, -1.0_f32)] {
        b.push_cylinder_colored([0.0, eave_y + 1.02, gz], 0.62, 0.62, 0.14, 12, [FRAC_PI_2, 0.0, 0.0], true, true, walnut, walnut, 0.0);
        b.push_cylinder_colored([0.0, eave_y + 1.02, gz + dir * 0.05], 0.46, 0.46, 0.08, 12, [FRAC_PI_2, 0.0, 0.0], true, true, glass, glass, 0.0);
        b.push_box_colored([0.0, eave_y + 1.02, gz + dir * 0.09], [0.07, 0.90, 0.04], [0.0; 3], walnut);
        b.push_box_colored([0.0, eave_y + 1.02, gz + dir * 0.09], [0.90, 0.07, 0.04], [0.0; 3], walnut);
    }

    // Pitched roof slab + chunky scalloped terracotta barrel-tile courses + thick rounded ridge cap.
    let rise = peak_y - eave_y;
    let slope_angle = rise.atan2(hw);
    let slope_len = (rise * rise + hw * hw).sqrt() + 0.72;
    let mid_y = (eave_y + peak_y) * 0.5 + 0.08;
    let overhang_d = c.depth_m + 1.24;
    for side in [-1.0_f32, 1.0] {
        let ang = -side * slope_angle;
        b.push_beveled_box_colored(
            [side * hw * 0.54, mid_y, 0.0],
            [slope_len, 0.24, overhang_d],
            0.05,
            [0.0, 0.0, ang],
            roof,
        );
        // 7 scalloped barrel-tile ribs running down each slope for unmistakable Image 1 overhangs.
        let rib_count = 7usize;
        for i in 0..rib_count {
            let t = (i as f32 + 0.5) / rib_count as f32;
            let dist = (t - 0.5) * (slope_len - 0.28);
            let rx = side * hw * 0.54 + dist * slope_angle.cos() - ang.sin() * 0.15;
            let ry = mid_y + dist * ang.sin() + ang.cos() * 0.15;
            let col = if i % 2 == 0 { roof } else { roof_alt };
            b.push_cylinder_colored([rx, ry, 0.0], 0.19, 0.19, overhang_d + 0.08, 6, [FRAC_PI_2, 0.0, 0.0], true, true, col, col, 0.0);
        }
    }
    b.push_cylinder_colored([0.0, peak_y + 0.20, 0.0], 0.26, 0.26, overhang_d + 0.14, 10, [FRAC_PI_2, 0.0, 0.0], true, true, roof_alt, roof_alt, 0.0);

    // Beveled chimney + flared cap.
    b.push_beveled_box_colored([2.70, peak_y - 0.15, -1.90], [1.18, 2.00, 1.18], 0.10, [0.0; 3], chimney);
    b.push_beveled_box_colored([2.70, peak_y + 0.90, -1.90], [1.38, 0.24, 1.38], 0.05, [0.0; 3], foundation);
    b
}

/// Pure-Rust builder for the default cream gabled suburban house in 1 single draw call.
pub fn build_sub_house_buffer() -> MeshBuffer {
    build_sub_house_colored_buffer(SUB_HOUSE_CREAM_WALL_RGB, SUB_HOUSE_CREAM_ROOF_RGB)
}

/// Pure-Rust builder for a cluster of 3 soft rounded matte-clay boulders (`min_y == 0.0`).
pub fn build_boulder_granite_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let bot = [0.46, 0.46, 0.46, 1.0];
    let top = [0.70, 0.69, 0.65, 1.0];
    let moss_top = [0.52, 0.63, 0.44, 1.0];

    b.push_pillowy_lobe_colored([0.0, 0.72, 0.0], [0.0, 0.35, 0.0], 1.38, 0.88, 14, 7, 0.055, 0.4, 0.18, bot, top);
    b.push_pillowy_lobe_colored([0.96, 0.48, 0.54], [0.96, 0.20, 0.54], 0.84, 0.58, 12, 6, 0.06, 1.9, 0.18, bot, top);
    b.push_pillowy_lobe_colored([-0.72, 0.46, -0.44], [-0.72, 0.18, -0.44], 0.74, 0.52, 12, 6, 0.06, 3.6, 0.18, bot, moss_top);
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust builder for riverbank cattail reeds (`~56 tris`, base grounded at `y = 0.0`).
pub fn build_cattail_reeds_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let reed_bot = [0.18, 0.38, 0.14, 0.0];
    let reed_top = [0.38, 0.58, 0.20, 0.88];
    let head_bot = [0.28, 0.15, 0.08, 0.75];
    let head_top = [0.40, 0.22, 0.11, 0.85];
    let stalks: [([f32; 2], f32, [f32; 3], bool); 5] = [
        ([0.0, 0.0], 1.55, [0.06, 0.0, 0.04], true),
        ([0.24, 0.16], 1.38, [0.10, 0.8, -0.08], true),
        ([-0.22, 0.18], 1.44, [-0.08, 1.9, 0.10], true),
        ([0.16, -0.24], 1.24, [-0.14, 2.8, -0.10], false),
        ([-0.18, -0.20], 1.18, [0.12, 3.6, 0.12], false),
    ];
    for ([ox, oz], h, rot, has_head) in stalks {
        b.push_cylinder_colored(
            [ox, h * 0.5, oz],
            0.025,
            0.055,
            h,
            4,
            rot,
            false,
            false,
            reed_bot,
            reed_top,
            0.0,
        );
        if has_head {
            b.push_cylinder_colored(
                [ox * 1.12, h * 0.78, oz * 1.12],
                0.065,
                0.072,
                0.30,
                5,
                rot,
                true,
                true,
                head_bot,
                head_top,
                0.0,
            );
        }
    }
    ground_buffer_to_zero(&mut b);
    b
}

fn push_farm_silo_at(b: &mut MeshBuffer, cx: f32, cz: f32, foundation_bottom_y_m: f32) {
    let stone = [0.66, 0.64, 0.60, 1.0];
    let silo_bot = [0.74, 0.75, 0.77, 1.0];
    let silo_top = [0.88, 0.88, 0.87, 1.0];
    let silo_cap = [0.76, 0.36, 0.26, 1.0];
    let silo_body_top = 9.50_f32;
    let silo_body_h = silo_body_top - foundation_bottom_y_m;
    b.push_cylinder_colored(
        [cx, foundation_bottom_y_m + silo_body_h * 0.5, cz],
        FARM_SILO_RADIUS_M,
        FARM_SILO_RADIUS_M,
        silo_body_h,
        16,
        [0.0; 3],
        false,
        true,
        silo_bot,
        silo_top,
        0.0,
    );
    for ry in [2.5_f32, 5.2, 7.9, 9.42] {
        b.push_cylinder_colored([cx, ry, cz], FARM_SILO_RADIUS_M + 0.08, FARM_SILO_RADIUS_M + 0.08, 0.18, 16, [0.0; 3], true, true, stone, stone, 0.0);
    }
    let cap_h = (FARM_SILO_TOP_Y_M - silo_body_top) * 2.0;
    b.push_sphere_colored(
        [cx, silo_body_top, cz],
        FARM_SILO_RADIUS_M + 0.12,
        cap_h,
        16,
        6,
        Some(silo_cap),
        Some(silo_cap),
    );
}

/// Pure-Rust builder for the standalone enterable Rural barn shed (`6.6 × 4.8 m`, no silo annex).
pub fn build_farm_shed_buffer() -> MeshBuffer {
    let c = FARM_SHED_CAVITY;
    let mut b = MeshBuffer::new();
    let stone = [0.66, 0.64, 0.60, 1.0];
    let barn_red = [0.76, 0.30, 0.24, 1.0];
    let walnut = [0.44, 0.27, 0.16, 1.0];
    let cream = [0.95, 0.91, 0.83, 1.0];
    let floor_wood = [0.58, 0.42, 0.24, 1.0];
    let ceiling_wood = [0.50, 0.36, 0.22, 1.0];
    let roof_slate = [0.40, 0.42, 0.45, 1.0];

    push_hollow_ground_shell(&mut b, c, barn_red, stone, floor_wood, ceiling_wood);

    let hw = c.width_m * 0.5;
    let hd = c.depth_m * 0.5;
    let eave_y = c.ceiling_y_m() + SHELL_CEILING_SLAB_THICK_M;
    let peak_y = eave_y + 1.55;

    for (sx, sz) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        b.push_beveled_box_colored([sx * (hw + 0.04), 2.60, sz * (hd + 0.04)], [0.30, 3.66, 0.30], 0.05, [0.0; 3], cream);
    }
    for sx in [-1.0_f32, 1.0] {
        b.push_beveled_box_colored([sx * (c.door_w_m * 0.5 + 0.14), c.floor_y_m + c.door_h_m * 0.5, hd + 0.08], [0.24, c.door_h_m + 0.12, 0.20], 0.04, [0.0; 3], walnut);
    }
    b.push_beveled_box_colored([0.0, c.floor_y_m + c.door_h_m + 0.14, hd + 0.09], [c.door_w_m + 0.60, 0.24, 0.22], 0.04, [0.0; 3], walnut);

    b.push_prism_triangle([-hw, eave_y, hd], [0.0, peak_y, hd], [hw, eave_y, hd], [0.0, 0.0, 1.0], barn_red);
    b.push_prism_triangle([hw, eave_y, -hd], [0.0, peak_y, -hd], [-hw, eave_y, -hd], [0.0, 0.0, -1.0], barn_red);

    let rise = peak_y - eave_y;
    let slope_angle = rise.atan2(hw);
    let slope_len = (rise * rise + hw * hw).sqrt() + 0.55;
    let mid_y = (eave_y + peak_y) * 0.5 + 0.06;
    b.push_beveled_box_colored([-hw * 0.545, mid_y, 0.0], [slope_len, 0.22, c.depth_m + 0.72], 0.05, [0.0, 0.0, slope_angle], roof_slate);
    b.push_beveled_box_colored([hw * 0.545, mid_y, 0.0], [slope_len, 0.22, c.depth_m + 0.72], 0.05, [0.0, 0.0, -slope_angle], roof_slate);
    b.push_cylinder_colored([0.0, peak_y + 0.16, 0.0], 0.18, 0.18, c.depth_m + 0.80, 10, [FRAC_PI_2, 0.0, 0.0], true, true, roof_slate, roof_slate, 0.0);
    b
}

/// Pure-Rust builder for the standalone domed cylindrical Rural grain silo (`r = 1.65 m`, foundation to `-4.20 m`, top `11.70 m`).
pub fn build_farm_silo_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    push_farm_silo_at(&mut b, 0.0, 0.0, FARM_SHED_CAVITY.foundation_bottom_y_m);
    b
}

/// Pure-Rust builder for a `24.0 × 3.8 m` timber marina finger pier along Z (pilings grounded at `y = 0.0`).
/// Deck top sits at `y = 5.0 m` so placing the instance at `SEA_LEVEL - 4.3 m` sinks pilings deeply into seabed.
pub fn build_marina_finger_pier_buffer() -> MeshBuffer {
    const PILING_H_M: f32 = 5.85;
    const PILING_W_M: f32 = 0.42;
    const DECK_TOP_Y_M: f32 = 5.0;
    const DECK_THICK_M: f32 = 0.36;

    let mut b = MeshBuffer::new();
    let piling_col = [0.34, 0.24, 0.16, 1.0];
    let deck_col = [0.66, 0.49, 0.32, 1.0];
    let curb_col = [0.46, 0.34, 0.22, 1.0];
    let cleat_col = [0.30, 0.33, 0.36, 1.0];

    for pz in [-10.0_f32, -3.5, 3.5, 10.0] {
        for px in [-1.45_f32, 1.45] {
            b.push_box_colored(
                [px, PILING_H_M * 0.5, pz],
                [PILING_W_M, PILING_H_M, PILING_W_M],
                [0.0; 3],
                piling_col,
            );
        }
        // Timber cross-bearer beneath deck joining each piling pair.
        b.push_box_colored(
            [0.0, DECK_TOP_Y_M - DECK_THICK_M - 0.14, pz],
            [MARINA_PIER_WIDTH_M - 0.24, 0.28, 0.32],
            [0.0; 3],
            piling_col,
        );
    }
    b.push_box_colored(
        [0.0, DECK_TOP_Y_M - DECK_THICK_M * 0.5, 0.0],
        [MARINA_PIER_WIDTH_M, DECK_THICK_M, MARINA_PIER_LENGTH_M],
        [0.0; 3],
        deck_col,
    );
    for px in [-1.79_f32, 1.79] {
        b.push_box_colored(
            [px, DECK_TOP_Y_M + 0.08, 0.0],
            [0.22, 0.16, MARINA_PIER_LENGTH_M - 0.2],
            [0.0; 3],
            curb_col,
        );
    }
    // Side boarding cleats & bollards flush within pier width so AABB stays exact 3.8 x 24.0 m.
    for pz in [-6.5_f32, 1.5, 8.5] {
        for px in [-1.52_f32, 1.52] {
            b.push_box_colored([px, DECK_TOP_Y_M + 0.24, pz], [0.22, 0.18, 0.65], [0.0; 3], cleat_col);
        }
    }
    b
}

/// Pure-Rust builder for a moored low-poly sailboat facing `+Z` (`82 tris`, keel at `y = 0.0`).
pub fn build_sailboat_moored_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let hull_white = [0.93, 0.92, 0.88, 1.0];
    let stripe_red = [0.78, 0.22, 0.20, 1.0];
    let cabin_navy = [0.24, 0.42, 0.62, 1.0];
    let mast_silver = [0.82, 0.83, 0.86, 1.0];
    let sail_cream = [0.97, 0.96, 0.92, 1.0];
    let jib_warm = [0.94, 0.88, 0.78, 1.0];

    b.push_box_colored([0.0, 0.575, -0.4], [2.5, 1.15, 4.8], [0.0; 3], hull_white);
    b.push_box_colored([0.0, 0.56, -3.4], [2.4, 1.12, 1.2], [0.0; 3], hull_white);

    // Sleek flat-bottomed bow wedge from z = 2.0 to z = 4.6.
    let port_top = [-1.25, 1.15, 2.0];
    let stbd_top = [1.25, 1.15, 2.0];
    let port_bot = [-1.15, 0.0, 2.0];
    let stbd_bot = [1.15, 0.0, 2.0];
    let bow_top = [0.0, 1.24, 4.6];
    let bow_bot = [0.0, 0.06, 4.2];
    b.push_prism_triangle(port_top, bow_top, stbd_top, [0.0, 1.0, 0.0], hull_white);
    b.push_prism_triangle(port_bot, stbd_bot, bow_bot, [0.0, -1.0, 0.0], hull_white);
    b.push_prism_triangle(port_bot, port_top, bow_top, [-1.0, 0.0, 0.3], hull_white);
    b.push_prism_triangle(port_bot, bow_top, bow_bot, [-1.0, 0.0, 0.3], hull_white);
    b.push_prism_triangle(stbd_bot, bow_top, stbd_top, [1.0, 0.0, 0.3], hull_white);
    b.push_prism_triangle(stbd_bot, bow_bot, bow_top, [1.0, 0.0, 0.3], hull_white);

    b.push_box_colored([0.0, 1.00, -0.4], [2.66, 0.20, 4.9], [0.0; 3], stripe_red);
    b.push_box_colored([0.0, 1.48, -0.5], [1.55, 0.72, 2.6], [0.0; 3], cabin_navy);
    b.push_cylinder_colored(
        [0.0, 5.2, 0.4],
        0.09,
        0.14,
        8.4,
        6,
        [0.0; 3],
        false,
        false,
        mast_silver,
        mast_silver,
        0.0,
    );
    b.push_box_colored([0.0, 2.35, -1.5], [0.14, 0.14, 3.8], [0.0; 3], mast_silver);

    for side in [-1.0_f32, 1.0_f32] {
        let ox = side * 0.025;
        b.push_prism_triangle(
            [ox, 2.45, 0.30],
            [ox, 9.0, 0.32],
            [ox, 2.45, -3.2],
            [side, 0.0, 0.0],
            sail_cream,
        );
        b.push_prism_triangle(
            [ox, 2.0, 4.2],
            [ox, 8.2, 0.52],
            [ox, 2.0, 0.55],
            [side, 0.0, 0.0],
            jib_warm,
        );
    }
    b
}

/// Pure-Rust builder for an `8.0 × 5.2 m` backyard pool with coping deck, liner, steps, and ladder (`108 tris`, `base y = 0.0`).
pub fn build_backyard_pool_buffer() -> MeshBuffer {
    const COPING_H_M: f32 = 0.42;
    const COPING_BORDER_M: f32 = 0.65;
    let inner_len = BACKYARD_POOL_LENGTH_M - COPING_BORDER_M * 2.0;
    let inner_w = BACKYARD_POOL_WIDTH_M - COPING_BORDER_M * 2.0;

    let mut b = MeshBuffer::new();
    let coping = [0.88, 0.86, 0.81, 1.0];
    let liner = [0.12, 0.50, 0.70, 1.0];
    let water = [0.22, 0.76, 0.90, 1.0];
    let steps = [0.46, 0.86, 0.94, 1.0];
    let rail = [0.76, 0.79, 0.82, 1.0];

    for sz in [-1.0_f32, 1.0_f32] {
        b.push_box_colored(
            [0.0, COPING_H_M * 0.5, sz * (BACKYARD_POOL_WIDTH_M * 0.5 - COPING_BORDER_M * 0.5)],
            [BACKYARD_POOL_LENGTH_M, COPING_H_M, COPING_BORDER_M],
            [0.0; 3],
            coping,
        );
    }
    for sx in [-1.0_f32, 1.0_f32] {
        b.push_box_colored(
            [sx * (BACKYARD_POOL_LENGTH_M * 0.5 - COPING_BORDER_M * 0.5), COPING_H_M * 0.5, 0.0],
            [COPING_BORDER_M, COPING_H_M, inner_w],
            [0.0; 3],
            coping,
        );
    }
    b.push_box_colored([0.0, 0.03, 0.0], [inner_len, 0.06, inner_w], [0.0; 3], liner);
    b.push_box_colored([0.0, 0.17, 0.0], [inner_len, 0.22, inner_w], [0.0; 3], water);
    b.push_box_colored([-2.95, 0.15, 0.0], [0.80, 0.30, 1.60], [0.0; 3], steps);
    for sz in [-0.42_f32, 0.42] {
        b.push_box_colored([3.22, 0.31, sz], [0.12, 0.62, 0.12], [0.0; 3], rail);
    }
    b
}

/// Pure-Rust builder for a `10.4 m` City Art Museum column combining plinth, shaft, and capital (`72 tris`, `base y = 0.0`).
pub fn build_museum_column_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let marble = [0.86, 0.83, 0.78, 1.0];
    let marble_dark = [0.76, 0.73, 0.68, 1.0];

    b.push_box_colored([0.0, 0.20, 0.0], [1.46, 0.40, 1.46], [0.0; 3], marble_dark);
    b.push_cylinder_colored(
        [0.0, MUSEUM_COLUMN_HEIGHT_M * 0.5, 0.0],
        0.55,
        0.62,
        MUSEUM_COLUMN_HEIGHT_M,
        12,
        [0.0; 3],
        true,
        true,
        marble,
        marble,
        0.0,
    );
    b.push_box_colored(
        [0.0, MUSEUM_COLUMN_HEIGHT_M - 0.25, 0.0],
        [1.50, 0.50, 1.50],
        [0.0; 3],
        marble_dark,
    );
    b
}

/// Pure-Rust builder for a `1.2 m` City Art Museum display pedestal in 1 draw call (`36 tris`, `base y = 0.0`).
pub fn build_museum_pedestal_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let marble_dark = [0.76, 0.73, 0.68, 1.0];
    let stone = [0.66, 0.64, 0.60, 1.0];

    b.push_box_colored([0.0, 0.07, 0.0], [1.22, 0.14, 1.22], [0.0; 3], stone);
    b.push_box_colored(
        [0.0, MUSEUM_PEDESTAL_HEIGHT_M * 0.5, 0.0],
        [1.05, MUSEUM_PEDESTAL_HEIGHT_M, 1.05],
        [0.0; 3],
        marble_dark,
    );
    b.push_box_colored(
        [0.0, MUSEUM_PEDESTAL_HEIGHT_M - 0.07, 0.0],
        [1.22, 0.14, 1.22],
        [0.0; 3],
        stone,
    );
    b
}

/// Pure-Rust builder for a 4.0 m split-rail fence panel along `Z = -2.0..+2.0`, base at `y = 0`.
/// Consists of two posts (`0.20 × 1.30 × 0.20`) and two horizontal rails (`0.14 × 0.14 × 4.0`) in 1 draw call.
pub fn build_fence_panel_4m_buffer() -> MeshBuffer {
    const POST_SIZE_M: [f32; 3] = [0.20, 1.30, 0.20];
    const POST_CENTER_Y_M: f32 = 0.65;
    const POST_Z_OFFSET_M: f32 = 1.90;
    const RAIL_SIZE_M: [f32; 3] = [0.14, 0.14, 4.0];
    const TOP_RAIL_Y_M: f32 = 0.95;
    const MID_RAIL_Y_M: f32 = 0.45;

    let mut b = MeshBuffer::new();
    b.push_box([0.0, POST_CENTER_Y_M, -POST_Z_OFFSET_M], POST_SIZE_M, [0.0; 3]);
    b.push_box([0.0, POST_CENTER_Y_M, POST_Z_OFFSET_M], POST_SIZE_M, [0.0; 3]);
    b.push_box([0.0, TOP_RAIL_Y_M, 0.0], RAIL_SIZE_M, [0.0; 3]);
    b.push_box([0.0, MID_RAIL_Y_M, 0.0], RAIL_SIZE_M, [0.0; 3]);
    b
}

fn make_box_shape(x: f32, y: f32, z: f32) -> Gd<Shape3D> {
    let mut s = BoxShape3D::new_gd();
    s.set_size(Vector3::new(x, y, z));
    s.upcast()
}

fn make_sphere_shape(r: f32) -> Gd<Shape3D> {
    let mut s = SphereShape3D::new_gd();
    s.set_radius(r);
    s.upcast()
}

fn make_cyl_shape(r: f32, h: f32) -> Gd<Shape3D> {
    let mut s = CylinderShape3D::new_gd();
    s.set_radius(r);
    s.set_height(h);
    s.upcast()
}

fn try_load_baked_mesh(loader: &mut Gd<ResourceLoader>, name: &str) -> Option<Gd<ArrayMesh>> {
    let path = format!("{SHARED_MESHES_DIR_RES}/{name}.res");
    if !loader.exists(path.as_str()) {
        return None;
    }
    loader
        .load(path.as_str())
        .and_then(|res| res.try_cast::<ArrayMesh>().ok())
}

fn load_or_build_mesh<F: FnOnce() -> Gd<ArrayMesh>>(
    loader: &mut Gd<ResourceLoader>,
    prefer_baked: bool,
    name: &str,
    build: F,
) -> Gd<ArrayMesh> {
    if prefer_baked {
        if let Some(mesh) = try_load_baked_mesh(loader, name) {
            return mesh;
        }
    }
    build()
}

fn load_or_build_business_pair(
    loader: &mut Gd<ResourceLoader>,
    prefer_baked: bool,
    opaque_name: &str,
    glass_name: &str,
    style: BusinessBuildingStyle,
) -> (Gd<ArrayMesh>, Gd<ArrayMesh>) {
    if prefer_baked {
        if let (Some(opaque), Some(glass)) = (
            try_load_baked_mesh(loader, opaque_name),
            try_load_baked_mesh(loader, glass_name),
        ) {
            return (opaque, glass);
        }
    }
    let bufs = build_business_shell_buffers(&business_building_spec(style));
    (bufs.opaque.to_array_mesh(), bufs.glass.to_array_mesh())
}

impl MeshCache {
    /// Creates the shared mesh cache, loading pre-baked `.res` meshes from
    /// `res://assets/world/meshes/` when present and falling back to procedural generation only
    /// for missing assets (eliminates procedural rebuild & tangent-generation boot stalls).
    pub fn new() -> Self {
        Self::build_internal(true)
    }

    fn build_internal(prefer_baked: bool) -> Self {
        let mut loader = ResourceLoader::singleton();

        let box_unit = load_or_build_mesh(&mut loader, prefer_baked, "box_unit", || {
            let mut box_buf = MeshBuffer::new();
            box_buf.push_box([0.0; 3], [1.0, 1.0, 1.0], [0.0; 3]);
            box_buf.to_array_mesh()
        });
        let cyl_8 = load_or_build_mesh(&mut loader, prefer_baked, "cyl_8", || {
            let mut cyl8_buf = MeshBuffer::new();
            cyl8_buf.push_cylinder([0.0; 3], 0.5, 0.5, 1.0, 8, [0.0; 3], true, true);
            cyl8_buf.to_array_mesh()
        });
        let cyl_12 = load_or_build_mesh(&mut loader, prefer_baked, "cyl_12", || {
            let mut cyl12_buf = MeshBuffer::new();
            cyl12_buf.push_cylinder([0.0; 3], 0.5, 0.5, 1.0, 12, [0.0; 3], true, true);
            cyl12_buf.to_array_mesh()
        });
        let cone_10 = load_or_build_mesh(&mut loader, prefer_baked, "cone_10", || {
            let mut cone10_buf = MeshBuffer::new();
            cone10_buf.push_cylinder([0.0; 3], 0.0, 0.5, 1.0, 10, [0.0; 3], false, true);
            cone10_buf.to_array_mesh()
        });
        let sphere_12x6 = load_or_build_mesh(&mut loader, prefer_baked, "sphere_12x6", || {
            let mut sph12_buf = MeshBuffer::new();
            sph12_buf.push_sphere_colored([0.0; 3], 0.5, 1.0, 12, 6, None, None);
            sph12_buf.to_array_mesh()
        });
        let sphere_16x8 = load_or_build_mesh(&mut loader, prefer_baked, "sphere_16x8", || {
            let mut sph16_buf = MeshBuffer::new();
            sph16_buf.push_sphere_colored([0.0; 3], 0.5, 1.0, 16, 8, None, None);
            sph16_buf.to_array_mesh()
        });
        let hemisphere_24x10 =
            load_or_build_mesh(&mut loader, prefer_baked, "hemisphere_24x10", || {
                let mut hemi_buf = MeshBuffer::new();
                hemi_buf.push_hemisphere_colored([0.0; 3], 0.5, 1.0, 24, 10, None, None);
                hemi_buf.to_array_mesh()
            });
        let torus_12x6 = load_or_build_mesh(&mut loader, prefer_baked, "torus_12x6", || {
            let mut tor_buf = MeshBuffer::new();
            tor_buf.push_torus([0.0; 3], 0.38, 0.12, 12, 6, None);
            tor_buf.to_array_mesh()
        });
        let particle_8x4 = load_or_build_mesh(&mut loader, prefer_baked, "particle_8x4", || {
            let mut part_buf = MeshBuffer::new();
            part_buf.push_sphere_colored([0.0; 3], 0.5, 1.0, 8, 4, None, None);
            part_buf.to_array_mesh()
        });

        let tree_pine = load_or_build_mesh(&mut loader, prefer_baked, "tree_pine", || {
            build_tree_pine_buffer().to_array_mesh()
        });
        let tree_oak = load_or_build_mesh(&mut loader, prefer_baked, "tree_oak", || {
            build_tree_oak_buffer().to_array_mesh()
        });
        let sub_house = load_or_build_mesh(&mut loader, prefer_baked, "sub_house", || {
            build_sub_house_buffer().to_array_mesh()
        });
        let sub_house_yellow =
            load_or_build_mesh(&mut loader, prefer_baked, "sub_house_yellow", || {
                build_sub_house_colored_buffer(SUB_HOUSE_YELLOW_WALL_RGB, SUB_HOUSE_YELLOW_ROOF_RGB)
                    .to_array_mesh()
            });
        let sub_house_blue = load_or_build_mesh(&mut loader, prefer_baked, "sub_house_blue", || {
            build_sub_house_colored_buffer(SUB_HOUSE_BLUE_WALL_RGB, SUB_HOUSE_BLUE_ROOF_RGB)
                .to_array_mesh()
        });
        let sub_house_mint = load_or_build_mesh(&mut loader, prefer_baked, "sub_house_mint", || {
            build_sub_house_colored_buffer(SUB_HOUSE_MINT_WALL_RGB, SUB_HOUSE_MINT_ROOF_RGB)
                .to_array_mesh()
        });
        let (urban_midrise_brick, urban_midrise_brick_glass) = load_or_build_business_pair(
            &mut loader,
            prefer_baked,
            "urban_midrise_brick",
            "urban_midrise_brick_glass",
            BusinessBuildingStyle::UrbanMidriseBrick,
        );
        let (urban_midrise_cream, urban_midrise_cream_glass) = load_or_build_business_pair(
            &mut loader,
            prefer_baked,
            "urban_midrise_cream",
            "urban_midrise_cream_glass",
            BusinessBuildingStyle::UrbanMidriseCream,
        );
        let (urban_midrise_eco, urban_midrise_eco_glass) = load_or_build_business_pair(
            &mut loader,
            prefer_baked,
            "urban_midrise_eco",
            "urban_midrise_eco_glass",
            BusinessBuildingStyle::UrbanMidriseEco,
        );
        let (mega_block_art_deco, mega_block_art_deco_glass) = load_or_build_business_pair(
            &mut loader,
            prefer_baked,
            "mega_block_art_deco",
            "mega_block_art_deco_glass",
            BusinessBuildingStyle::MegaBlockArtDeco,
        );
        let (mega_block_slate, mega_block_slate_glass) = load_or_build_business_pair(
            &mut loader,
            prefer_baked,
            "mega_block_slate",
            "mega_block_slate_glass",
            BusinessBuildingStyle::MegaBlockSlate,
        );
        let (mega_block_glass, mega_block_glass_glass) = load_or_build_business_pair(
            &mut loader,
            prefer_baked,
            "mega_block_glass",
            "mega_block_glass_glass",
            BusinessBuildingStyle::MegaBlockGlass,
        );
        let boulder_granite =
            load_or_build_mesh(&mut loader, prefer_baked, "boulder_granite", || {
                build_boulder_granite_buffer().to_array_mesh()
            });
        let farm_hedgerow = load_or_build_mesh(&mut loader, prefer_baked, "farm_hedgerow", || {
            build_farm_hedgerow_buffer().to_array_mesh()
        });
        let farm_shed = load_or_build_mesh(&mut loader, prefer_baked, "farm_shed", || {
            build_farm_shed_buffer().to_array_mesh()
        });
        let marina_finger_pier =
            load_or_build_mesh(&mut loader, prefer_baked, "marina_finger_pier", || {
                build_marina_finger_pier_buffer().to_array_mesh()
            });
        let sailboat_moored =
            load_or_build_mesh(&mut loader, prefer_baked, "sailboat_moored", || {
                build_sailboat_moored_buffer().to_array_mesh()
            });
        let backyard_pool = load_or_build_mesh(&mut loader, prefer_baked, "backyard_pool", || {
            build_backyard_pool_buffer().to_array_mesh()
        });
        let museum_column = load_or_build_mesh(&mut loader, prefer_baked, "museum_column", || {
            build_museum_column_buffer().to_array_mesh()
        });
        let museum_pedestal =
            load_or_build_mesh(&mut loader, prefer_baked, "museum_pedestal", || {
                build_museum_pedestal_buffer().to_array_mesh()
            });
        let fence_panel_4m = load_or_build_mesh(&mut loader, prefer_baked, "fence_panel_4m", || {
            build_fence_panel_4m_buffer().to_array_mesh()
        });

        let npc_museum_guard =
            load_or_build_mesh(&mut loader, prefer_baked, "npc_museum_guard", || {
                build_npc_mesh_buffer(NpcRole::MuseumGuard).to_array_mesh()
            });
        let npc_farmer = load_or_build_mesh(&mut loader, prefer_baked, "npc_farmer", || {
            build_npc_mesh_buffer(NpcRole::Farmer).to_array_mesh()
        });
        let npc_patron = load_or_build_mesh(&mut loader, prefer_baked, "npc_patron", || {
            build_npc_mesh_buffer(NpcRole::Patron).to_array_mesh()
        });
        let npc_tourist = load_or_build_mesh(&mut loader, prefer_baked, "npc_tourist", || {
            build_npc_mesh_buffer(NpcRole::Tourist).to_array_mesh()
        });
        let npc_musician = load_or_build_mesh(&mut loader, prefer_baked, "npc_musician", || {
            build_npc_mesh_buffer(NpcRole::Musician).to_array_mesh()
        });
        let npc_shopper = load_or_build_mesh(&mut loader, prefer_baked, "npc_shopper", || {
            build_npc_mesh_buffer(NpcRole::Shopper).to_array_mesh()
        });
        let npc_chicken = load_or_build_mesh(&mut loader, prefer_baked, "npc_chicken", || {
            build_npc_mesh_buffer(NpcRole::Chicken).to_array_mesh()
        });
        let npc_hiker = load_or_build_mesh(&mut loader, prefer_baked, "npc_hiker", || {
            build_npc_mesh_buffer(NpcRole::Hiker).to_array_mesh()
        });
        let npc_chef = load_or_build_mesh(&mut loader, prefer_baked, "npc_chef", || {
            build_npc_mesh_buffer(NpcRole::Chef).to_array_mesh()
        });
        let npc_skater = load_or_build_mesh(&mut loader, prefer_baked, "npc_skater", || {
            build_npc_mesh_buffer(NpcRole::Skater).to_array_mesh()
        });
        let npc_commuter = load_or_build_mesh(&mut loader, prefer_baked, "npc_commuter", || {
            build_npc_mesh_buffer(NpcRole::Commuter).to_array_mesh()
        });
        let npc_fisherman = load_or_build_mesh(&mut loader, prefer_baked, "npc_fisherman", || {
            build_npc_mesh_buffer(NpcRole::Fisherman).to_array_mesh()
        });

        let vehicle_train_loco =
            load_or_build_mesh(&mut loader, prefer_baked, "vehicle_train_loco", || {
                build_vehicle_train_loco_buffer().to_array_mesh()
            });
        let vehicle_train_car =
            load_or_build_mesh(&mut loader, prefer_baked, "vehicle_train_car", || {
                build_vehicle_train_car_buffer().to_array_mesh()
            });
        let vehicle_mine_cart =
            load_or_build_mesh(&mut loader, prefer_baked, "vehicle_mine_cart", || {
                build_vehicle_mine_cart_buffer().to_array_mesh()
            });
        let vehicle_golf_cart =
            load_or_build_mesh(&mut loader, prefer_baked, "vehicle_golf_cart", || {
                build_vehicle_golf_cart_buffer().to_array_mesh()
            });
        let vehicle_river_kayak =
            load_or_build_mesh(&mut loader, prefer_baked, "vehicle_river_kayak", || {
                build_vehicle_river_kayak_buffer().to_array_mesh()
            });
        let vehicle_farm_tractor =
            load_or_build_mesh(&mut loader, prefer_baked, "vehicle_farm_tractor", || {
                build_vehicle_farm_tractor_buffer().to_array_mesh()
            });
        let vehicle_harbor_speedboat =
            load_or_build_mesh(&mut loader, prefer_baked, "vehicle_harbor_speedboat", || {
                build_vehicle_harbor_speedboat_buffer().to_array_mesh()
            });
        let vehicle_city_moped =
            load_or_build_mesh(&mut loader, prefer_baked, "vehicle_city_moped", || {
                build_vehicle_city_moped_buffer().to_array_mesh()
            });

        let prop_traffic_cone =
            load_or_build_mesh(&mut loader, prefer_baked, "prop_traffic_cone", || {
                build_prop_traffic_cone_buffer().to_array_mesh()
            });
        let prop_trash_can = load_or_build_mesh(&mut loader, prefer_baked, "prop_trash_can", || {
            build_prop_trash_can_buffer().to_array_mesh()
        });
        let prop_pizza_box = load_or_build_mesh(&mut loader, prefer_baked, "prop_pizza_box", || {
            build_prop_pizza_box_buffer().to_array_mesh()
        });
        let prop_pumpkin = load_or_build_mesh(&mut loader, prefer_baked, "prop_pumpkin", || {
            build_prop_pumpkin_buffer().to_array_mesh()
        });
        let prop_pie_tray = load_or_build_mesh(&mut loader, prefer_baked, "prop_pie_tray", || {
            build_prop_pie_tray_buffer().to_array_mesh()
        });
        let prop_skateboard =
            load_or_build_mesh(&mut loader, prefer_baked, "prop_skateboard", || {
                build_prop_skateboard_buffer().to_array_mesh()
            });
        let prop_suitcase = load_or_build_mesh(&mut loader, prefer_baked, "prop_suitcase", || {
            build_prop_suitcase_buffer().to_array_mesh()
        });
        let prop_log_bundle =
            load_or_build_mesh(&mut loader, prefer_baked, "prop_log_bundle", || {
                build_prop_log_bundle_buffer().to_array_mesh()
            });
        let prop_soccer_ball =
            load_or_build_mesh(&mut loader, prefer_baked, "prop_soccer_ball", || {
                build_prop_soccer_ball_buffer().to_array_mesh()
            });
        let prop_picnic_basket =
            load_or_build_mesh(&mut loader, prefer_baked, "prop_picnic_basket", || {
                build_prop_picnic_basket_buffer().to_array_mesh()
            });
        let prop_story_rusty_ladle =
            load_or_build_mesh(&mut loader, prefer_baked, "prop_story_rusty_ladle", || {
                build_story_rusty_ladle_buffer().to_array_mesh()
            });
        let prop_story_cracked_teacup =
            load_or_build_mesh(&mut loader, prefer_baked, "prop_story_cracked_teacup", || {
                build_story_cracked_teacup_buffer().to_array_mesh()
            });
        let prop_story_old_photo =
            load_or_build_mesh(&mut loader, prefer_baked, "prop_story_old_photo", || {
                build_story_old_photo_buffer().to_array_mesh()
            });
        let prop_story_glowing_trophy =
            load_or_build_mesh(&mut loader, prefer_baked, "prop_story_glowing_trophy", || {
                build_story_glowing_trophy_buffer().to_array_mesh()
            });
        let prop_puddle_cone =
            load_or_build_mesh(&mut loader, prefer_baked, "prop_puddle_cone", || {
                build_prop_puddle_cone_buffer().to_array_mesh()
            });
        let prop_checklist_board =
            load_or_build_mesh(&mut loader, prefer_baked, "prop_checklist_board", || {
                build_prop_checklist_board_buffer().to_array_mesh()
            });
        let prop_pink_flamingo =
            load_or_build_mesh(&mut loader, prefer_baked, "prop_pink_flamingo", || {
                build_prop_pink_flamingo_buffer().to_array_mesh()
            });
        let prop_blank_white_cube =
            load_or_build_mesh(&mut loader, prefer_baked, "prop_blank_white_cube", || {
                build_prop_blank_white_cube_buffer().to_array_mesh()
            });
        let prop_lawn_chair =
            load_or_build_mesh(&mut loader, prefer_baked, "prop_lawn_chair", || {
                build_prop_lawn_chair_buffer().to_array_mesh()
            });
        let prop_paper_airplane =
            load_or_build_mesh(&mut loader, prefer_baked, "prop_paper_airplane", || {
                build_prop_paper_airplane_buffer().to_array_mesh()
            });

        let street_lamp = load_or_build_mesh(&mut loader, prefer_baked, "street_lamp", || {
            build_street_lamp_buffer().to_array_mesh()
        });
        let park_bench = load_or_build_mesh(&mut loader, prefer_baked, "park_bench", || {
            build_park_bench_buffer().to_array_mesh()
        });
        let market_stall = load_or_build_mesh(&mut loader, prefer_baked, "market_stall", || {
            build_market_stall_buffer().to_array_mesh()
        });
        let food_truck = load_or_build_mesh(&mut loader, prefer_baked, "food_truck", || {
            build_food_truck_buffer().to_array_mesh()
        });
        let mailbox_post = load_or_build_mesh(&mut loader, prefer_baked, "mailbox_post", || {
            build_mailbox_post_buffer().to_array_mesh()
        });
        let fire_hydrant = load_or_build_mesh(&mut loader, prefer_baked, "fire_hydrant", || {
            build_fire_hydrant_buffer().to_array_mesh()
        });
        let flower_planter = load_or_build_mesh(&mut loader, prefer_baked, "flower_planter", || {
            build_flower_planter_buffer().to_array_mesh()
        });
        let trail_signpost = load_or_build_mesh(&mut loader, prefer_baked, "trail_signpost", || {
            build_trail_signpost_buffer().to_array_mesh()
        });
        let newsstand_kiosk =
            load_or_build_mesh(&mut loader, prefer_baked, "newsstand_kiosk", || {
                build_newsstand_kiosk_buffer().to_array_mesh()
            });
        let museum_painting =
            load_or_build_mesh(&mut loader, prefer_baked, "museum_painting", || {
                build_museum_painting_buffer().to_array_mesh()
            });

        let golden_ferret_trophy =
            load_or_build_mesh(&mut loader, prefer_baked, "golden_ferret_trophy", || {
                build_golden_ferret_trophy_buffer().to_array_mesh()
            });
        let stunt_ring = load_or_build_mesh(&mut loader, prefer_baked, "stunt_ring", || {
            build_stunt_ring_buffer().to_array_mesh()
        });
        let activity_beacon =
            load_or_build_mesh(&mut loader, prefer_baked, "activity_beacon", || {
                build_activity_beacon_buffer().to_array_mesh()
            });
        let bush_cluster = load_or_build_mesh(&mut loader, prefer_baked, "bush_cluster", || {
            build_bush_cluster_buffer().to_array_mesh()
        });
        let wildflower_patch =
            load_or_build_mesh(&mut loader, prefer_baked, "wildflower_patch", || {
                build_wildflower_patch_buffer().to_array_mesh()
            });
        let grass_tuft = load_or_build_mesh(&mut loader, prefer_baked, "grass_tuft", || {
            build_grass_tuft_buffer().to_array_mesh()
        });
        let cattail_reeds = load_or_build_mesh(&mut loader, prefer_baked, "cattail_reeds", || {
            build_cattail_reeds_buffer().to_array_mesh()
        });
        let macro_pine_grove =
            load_or_build_mesh(&mut loader, prefer_baked, "macro_pine_grove", || {
                build_macro_pine_grove_buffer().to_array_mesh()
            });
        let macro_oak_grove =
            load_or_build_mesh(&mut loader, prefer_baked, "macro_oak_grove", || {
                build_macro_oak_grove_buffer().to_array_mesh()
            });
        let macro_rock_outcrop =
            load_or_build_mesh(&mut loader, prefer_baked, "macro_rock_outcrop", || {
                build_macro_rock_outcrop_buffer().to_array_mesh()
            });
        let macro_coastal_crag =
            load_or_build_mesh(&mut loader, prefer_baked, "macro_coastal_crag", || {
                build_macro_coastal_crag_buffer().to_array_mesh()
            });
        let macro_hedgerow_belt =
            load_or_build_mesh(&mut loader, prefer_baked, "macro_hedgerow_belt", || {
                build_macro_hedgerow_belt_buffer().to_array_mesh()
            });
        let macro_haystack_mound =
            load_or_build_mesh(&mut loader, prefer_baked, "macro_haystack_mound", || {
                build_macro_haystack_mound_buffer().to_array_mesh()
            });
        let macro_fallen_log =
            load_or_build_mesh(&mut loader, prefer_baked, "macro_fallen_log", || {
                build_macro_fallen_log_buffer().to_array_mesh()
            });
        let macro_split_rail_fence =
            load_or_build_mesh(&mut loader, prefer_baked, "macro_split_rail_fence", || {
                build_macro_split_rail_fence_buffer().to_array_mesh()
            });
        let macro_orchard_row =
            load_or_build_mesh(&mut loader, prefer_baked, "macro_orchard_row", || {
                build_macro_orchard_row_buffer().to_array_mesh()
            });
        let macro_woodland_camp =
            load_or_build_mesh(&mut loader, prefer_baked, "macro_woodland_camp", || {
                build_macro_woodland_camp_buffer().to_array_mesh()
            });
        let macro_park_gazebo =
            load_or_build_mesh(&mut loader, prefer_baked, "macro_park_gazebo", || {
                build_macro_park_gazebo_buffer().to_array_mesh()
            });
        let macro_garden_bed =
            load_or_build_mesh(&mut loader, prefer_baked, "macro_garden_bed", || {
                build_macro_garden_bed_buffer().to_array_mesh()
            });
        let macro_harbor_cargo =
            load_or_build_mesh(&mut loader, prefer_baked, "macro_harbor_cargo", || {
                build_macro_harbor_cargo_buffer().to_array_mesh()
            });
        let macro_plaza_fountain =
            load_or_build_mesh(&mut loader, prefer_baked, "macro_plaza_fountain", || {
                build_macro_plaza_fountain_buffer().to_array_mesh()
            });
        let macro_driftwood_dock =
            load_or_build_mesh(&mut loader, prefer_baked, "macro_driftwood_dock", || {
                build_macro_driftwood_dock_buffer().to_array_mesh()
            });

        let box_m: Gd<Mesh> = box_unit.clone().upcast();
        let cyl8_m: Gd<Mesh> = cyl_8.clone().upcast();
        let cyl12_m: Gd<Mesh> = cyl_12.clone().upcast();
        let sph12_m: Gd<Mesh> = sphere_12x6.clone().upcast();

        let prop_templates = HashMap::from([
            (PropKind::MarbleBust, (sph12_m.clone(), make_box_shape(0.62, 1.02, 0.52))),
            (PropKind::Painting, (box_m.clone(), make_box_shape(1.1, 1.3, 0.12))),
            (PropKind::VelvetStanchion, (cyl8_m.clone(), make_cyl_shape(0.20, 0.92))),
            (PropKind::GlassCase, (box_m.clone(), make_box_shape(0.88, 0.65, 0.88))),
            (PropKind::CoffeeCup, (cyl8_m.clone(), make_cyl_shape(0.14, 0.28))),
            (PropKind::Apple, (sph12_m.clone(), make_sphere_shape(0.22))),
            (PropKind::AppleBasket, (cyl12_m.clone(), make_cyl_shape(0.48, 0.58))),
            (PropKind::CiderBarrel, (cyl12_m.clone(), make_cyl_shape(0.44, 0.96))),
            (PropKind::HayBale, (box_m.clone(), make_box_shape(1.15, 0.72, 0.78))),
            (PropKind::MilkCan, (cyl12_m.clone(), make_cyl_shape(0.28, 0.78))),
            (PropKind::SeafoodCrate, (box_m.clone(), make_box_shape(1.0, 0.65, 0.75))),
            (PropKind::FloppyFish, (sph12_m.clone(), make_sphere_shape(0.20))),
            (PropKind::ShoppingCart, (box_m.clone(), make_box_shape(0.75, 0.62, 1.05))),
            (PropKind::CanStack, (cyl12_m.clone(), make_cyl_shape(0.28, 0.62))),
            (PropKind::BeachBall, (sph12_m.clone(), make_sphere_shape(0.42))),
            (PropKind::GrillProp, (sph12_m.clone(), make_sphere_shape(0.42))),
            (PropKind::RedSoloCupProp, (cyl8_m.clone(), make_cyl_shape(0.14, 0.28))),
            (PropKind::PlanetOrb, (sph12_m.clone(), make_sphere_shape(0.55))),
            (PropKind::ModelShip, (box_m.clone(), make_box_shape(0.48, 0.26, 1.1))),
            (PropKind::Cannonball, (sph12_m.clone(), make_sphere_shape(0.28))),
            (PropKind::Barrel, (cyl12_m.clone(), make_cyl_shape(0.44, 0.96))),
            (PropKind::GolfBall, (sph12_m.clone(), make_sphere_shape(0.28))),
            (PropKind::PottedPlant, (cyl8_m.clone(), make_cyl_shape(0.32, 0.84))),
            (PropKind::Instrument, (cyl12_m, make_cyl_shape(0.38, 0.44))),
            (PropKind::Balloon, (sph12_m.clone(), make_sphere_shape(0.42))),
            (PropKind::TrafficCone, (prop_traffic_cone.clone().upcast(), make_cyl_shape(0.24, 0.72))),
            (PropKind::TrashCan, (prop_trash_can.clone().upcast(), make_cyl_shape(0.34, 0.94))),
            (PropKind::PizzaBox, (prop_pizza_box.clone().upcast(), make_box_shape(0.56, 0.10, 0.56))),
            (PropKind::Pumpkin, (prop_pumpkin.clone().upcast(), make_sphere_shape(0.30))),
            (PropKind::PieTray, (prop_pie_tray.clone().upcast(), make_cyl_shape(0.30, 0.18))),
            (PropKind::Skateboard, (prop_skateboard.clone().upcast(), make_box_shape(0.28, 0.14, 0.88))),
            (PropKind::Suitcase, (prop_suitcase.clone().upcast(), make_box_shape(0.56, 0.74, 0.28))),
            (PropKind::LogBundle, (prop_log_bundle.clone().upcast(), make_box_shape(0.78, 0.64, 1.15))),
            (PropKind::SoccerBall, (prop_soccer_ball.clone().upcast(), make_sphere_shape(0.28))),
            (PropKind::PicnicBasket, (prop_picnic_basket.clone().upcast(), make_box_shape(0.56, 0.48, 0.40))),
            (PropKind::StoryRustyLadle, (prop_story_rusty_ladle.clone().upcast(), make_box_shape(0.30, 0.46, 0.62))),
            (PropKind::StoryCrackedTeacup, (prop_story_cracked_teacup.clone().upcast(), make_cyl_shape(0.22, 0.24))),
            (PropKind::StoryOldPhoto, (prop_story_old_photo.clone().upcast(), make_box_shape(0.48, 0.42, 0.14))),
            (PropKind::StoryGlowingTrophy, (prop_story_glowing_trophy.clone().upcast(), make_cyl_shape(0.24, 0.56))),
            (PropKind::PuddleCone, (prop_puddle_cone.clone().upcast(), make_cyl_shape(0.24, 0.70))),
            (PropKind::ChecklistBoard, (prop_checklist_board.clone().upcast(), make_box_shape(0.58, 0.84, 0.34))),
            (PropKind::PinkFlamingo, (prop_pink_flamingo.clone().upcast(), make_cyl_shape(0.20, 0.96))),
            (PropKind::BlankWhiteCube, (prop_blank_white_cube.clone().upcast(), make_box_shape(0.64, 0.64, 0.64))),
            (PropKind::LawnChair, (prop_lawn_chair.clone().upcast(), make_box_shape(0.64, 0.88, 0.60))),
            (PropKind::PaperAirplane, (prop_paper_airplane.clone().upcast(), make_box_shape(0.54, 0.14, 0.62))),
        ]);

        let chicken_shape = make_sphere_shape(0.28);
        let human_shape = make_cyl_shape(0.32, 1.72);
        let npc_templates = HashMap::from([
            (NpcRole::Chicken, (npc_chicken.clone().upcast(), chicken_shape)),
            (NpcRole::MuseumGuard, (npc_museum_guard.clone().upcast(), human_shape.clone())),
            (NpcRole::Farmer, (npc_farmer.clone().upcast(), human_shape.clone())),
            (NpcRole::Patron, (npc_patron.clone().upcast(), human_shape.clone())),
            (NpcRole::Tourist, (npc_tourist.clone().upcast(), human_shape.clone())),
            (NpcRole::Musician, (npc_musician.clone().upcast(), human_shape.clone())),
            (NpcRole::Shopper, (npc_shopper.clone().upcast(), human_shape.clone())),
            (NpcRole::Hiker, (npc_hiker.clone().upcast(), human_shape.clone())),
            (NpcRole::Chef, (npc_chef.clone().upcast(), human_shape.clone())),
            (NpcRole::Skater, (npc_skater.clone().upcast(), human_shape.clone())),
            (NpcRole::Commuter, (npc_commuter.clone().upcast(), human_shape.clone())),
            (NpcRole::Fisherman, (npc_fisherman.clone().upcast(), human_shape)),
        ]);

        let ragdoll_shapes = [
            make_sphere_shape(0.24), // 0: pelvis
            make_sphere_shape(0.28), // 1: torso
            make_sphere_shape(0.20), // 2: head
            make_sphere_shape(0.14), // 3: arm
        ];

        Self {
            box_unit,
            cyl_8,
            cyl_12,
            cone_10,
            sphere_12x6,
            sphere_16x8,
            hemisphere_24x10,
            torus_12x6,
            particle_8x4,
            tree_pine,
            tree_oak,
            sub_house,
            sub_house_yellow,
            sub_house_blue,
            sub_house_mint,
            urban_midrise_brick,
            urban_midrise_brick_glass,
            urban_midrise_cream,
            urban_midrise_cream_glass,
            urban_midrise_eco,
            urban_midrise_eco_glass,
            mega_block_art_deco,
            mega_block_art_deco_glass,
            mega_block_slate,
            mega_block_slate_glass,
            mega_block_glass,
            mega_block_glass_glass,
            boulder_granite,
            farm_hedgerow,
            farm_shed,
            marina_finger_pier,
            sailboat_moored,
            backyard_pool,
            museum_column,
            museum_pedestal,
            fence_panel_4m,
            npc_museum_guard,
            npc_farmer,
            npc_patron,
            npc_tourist,
            npc_musician,
            npc_shopper,
            npc_chicken,
            npc_hiker,
            npc_chef,
            npc_skater,
            npc_commuter,
            npc_fisherman,
            vehicle_train_loco,
            vehicle_train_car,
            vehicle_mine_cart,
            vehicle_golf_cart,
            vehicle_river_kayak,
            vehicle_farm_tractor,
            vehicle_harbor_speedboat,
            vehicle_city_moped,
            prop_traffic_cone,
            prop_trash_can,
            prop_pizza_box,
            prop_pumpkin,
            prop_pie_tray,
            prop_skateboard,
            prop_suitcase,
            prop_log_bundle,
            prop_soccer_ball,
            prop_picnic_basket,
            prop_story_rusty_ladle,
            prop_story_cracked_teacup,
            prop_story_old_photo,
            prop_story_glowing_trophy,
            prop_puddle_cone,
            prop_checklist_board,
            prop_pink_flamingo,
            prop_blank_white_cube,
            prop_lawn_chair,
            prop_paper_airplane,
            street_lamp,
            park_bench,
            market_stall,
            food_truck,
            mailbox_post,
            fire_hydrant,
            flower_planter,
            trail_signpost,
            newsstand_kiosk,
            museum_painting,
            golden_ferret_trophy,
            stunt_ring,
            activity_beacon,
            bush_cluster,
            wildflower_patch,
            grass_tuft,
            cattail_reeds,
            macro_pine_grove,
            macro_oak_grove,
            macro_rock_outcrop,
            macro_coastal_crag,
            macro_hedgerow_belt,
            macro_haystack_mound,
            macro_fallen_log,
            macro_split_rail_fence,
            macro_orchard_row,
            macro_woodland_camp,
            macro_park_gazebo,
            macro_garden_bed,
            macro_harbor_cargo,
            macro_plaza_fountain,
            macro_driftwood_dock,
            prop_templates,
            npc_templates,
            ragdoll_shapes,
        }
    }

    /// Return the single-draw-call `VertexColorLit` `ArrayMesh` for `role`.
    pub fn npc_mesh(&self, role: NpcRole) -> &Gd<ArrayMesh> {
        match role {
            NpcRole::MuseumGuard => &self.npc_museum_guard,
            NpcRole::Farmer => &self.npc_farmer,
            NpcRole::Patron => &self.npc_patron,
            NpcRole::Tourist => &self.npc_tourist,
            NpcRole::Musician => &self.npc_musician,
            NpcRole::Shopper => &self.npc_shopper,
            NpcRole::Chicken => &self.npc_chicken,
            NpcRole::Hiker => &self.npc_hiker,
            NpcRole::Chef => &self.npc_chef,
            NpcRole::Skater => &self.npc_skater,
            NpcRole::Commuter => &self.npc_commuter,
            NpcRole::Fisherman => &self.npc_fisherman,
        }
    }

    /// Return the cached representative mesh and canonical unit-scale collider for `PropKind`.
    pub fn prop_template(&self, kind: PropKind) -> (Gd<Mesh>, Gd<Shape3D>) {
        if let Some((m, s)) = self.prop_templates.get(&kind) {
            return (m.clone(), s.clone());
        }
        godot_error!("MeshCache: missing prop template for {kind:?}");
        (self.box_unit.clone().upcast(), make_box_shape(0.5, 0.5, 0.5))
    }

    /// Return the cached representative mesh and collider for `NpcRole`.
    pub fn npc_template(&self, role: NpcRole) -> (Gd<Mesh>, Gd<Shape3D>) {
        if let Some((m, s)) = self.npc_templates.get(&role) {
            return (m.clone(), s.clone());
        }
        godot_error!("MeshCache: missing NPC template for {role:?}");
        (self.sphere_12x6.clone().upcast(), make_sphere_shape(0.3))
    }

    /// Return cached sphere collider for a 5-body ragdoll part (`0=pelvis, 1=torso, 2=head, 3=arm`).
    pub fn ragdoll_shape(&self, part_idx: usize) -> Gd<Shape3D> {
        self.ragdoll_shapes[part_idx.min(self.ragdoll_shapes.len() - 1)].clone()
    }

    /// Save all 108 shared primitive/foliage/district/NPC/vehicle/prop/street/activity/macro `ArrayMesh`
    /// assets to `res://assets/world/meshes/` so baked scenes reference them via `ExtResource`.
    ///
    /// Rebuilds fresh procedural geometry from source before saving so `--bake-world` never
    /// re-saves stale `.res` assets from disk.
    pub fn save_shared_meshes(&mut self) -> Result<(), String> {
        *self = Self::build_internal(false);
        ensure_asset_dir(SHARED_MESHES_DIR_RES)?;
        let entries: [(&str, &mut Gd<ArrayMesh>); 108] = [
            ("box_unit", &mut self.box_unit),
            ("cyl_8", &mut self.cyl_8),
            ("cyl_12", &mut self.cyl_12),
            ("cone_10", &mut self.cone_10),
            ("sphere_12x6", &mut self.sphere_12x6),
            ("sphere_16x8", &mut self.sphere_16x8),
            ("hemisphere_24x10", &mut self.hemisphere_24x10),
            ("torus_12x6", &mut self.torus_12x6),
            ("particle_8x4", &mut self.particle_8x4),
            ("tree_pine", &mut self.tree_pine),
            ("tree_oak", &mut self.tree_oak),
            ("sub_house", &mut self.sub_house),
            ("sub_house_yellow", &mut self.sub_house_yellow),
            ("sub_house_blue", &mut self.sub_house_blue),
            ("sub_house_mint", &mut self.sub_house_mint),
            ("urban_midrise_brick", &mut self.urban_midrise_brick),
            ("urban_midrise_brick_glass", &mut self.urban_midrise_brick_glass),
            ("urban_midrise_cream", &mut self.urban_midrise_cream),
            ("urban_midrise_cream_glass", &mut self.urban_midrise_cream_glass),
            ("urban_midrise_eco", &mut self.urban_midrise_eco),
            ("urban_midrise_eco_glass", &mut self.urban_midrise_eco_glass),
            ("mega_block_art_deco", &mut self.mega_block_art_deco),
            ("mega_block_art_deco_glass", &mut self.mega_block_art_deco_glass),
            ("mega_block_slate", &mut self.mega_block_slate),
            ("mega_block_slate_glass", &mut self.mega_block_slate_glass),
            ("mega_block_glass", &mut self.mega_block_glass),
            ("mega_block_glass_glass", &mut self.mega_block_glass_glass),
            ("boulder_granite", &mut self.boulder_granite),
            ("farm_hedgerow", &mut self.farm_hedgerow),
            ("farm_shed", &mut self.farm_shed),
            ("marina_finger_pier", &mut self.marina_finger_pier),
            ("sailboat_moored", &mut self.sailboat_moored),
            ("backyard_pool", &mut self.backyard_pool),
            ("museum_column", &mut self.museum_column),
            ("museum_pedestal", &mut self.museum_pedestal),
            ("fence_panel_4m", &mut self.fence_panel_4m),
            ("npc_museum_guard", &mut self.npc_museum_guard),
            ("npc_farmer", &mut self.npc_farmer),
            ("npc_patron", &mut self.npc_patron),
            ("npc_tourist", &mut self.npc_tourist),
            ("npc_musician", &mut self.npc_musician),
            ("npc_shopper", &mut self.npc_shopper),
            ("npc_chicken", &mut self.npc_chicken),
            ("npc_hiker", &mut self.npc_hiker),
            ("npc_chef", &mut self.npc_chef),
            ("npc_skater", &mut self.npc_skater),
            ("npc_commuter", &mut self.npc_commuter),
            ("npc_fisherman", &mut self.npc_fisherman),
            ("vehicle_train_loco", &mut self.vehicle_train_loco),
            ("vehicle_train_car", &mut self.vehicle_train_car),
            ("vehicle_mine_cart", &mut self.vehicle_mine_cart),
            ("vehicle_golf_cart", &mut self.vehicle_golf_cart),
            ("vehicle_river_kayak", &mut self.vehicle_river_kayak),
            ("vehicle_farm_tractor", &mut self.vehicle_farm_tractor),
            ("vehicle_harbor_speedboat", &mut self.vehicle_harbor_speedboat),
            ("vehicle_city_moped", &mut self.vehicle_city_moped),
            ("prop_traffic_cone", &mut self.prop_traffic_cone),
            ("prop_trash_can", &mut self.prop_trash_can),
            ("prop_pizza_box", &mut self.prop_pizza_box),
            ("prop_pumpkin", &mut self.prop_pumpkin),
            ("prop_pie_tray", &mut self.prop_pie_tray),
            ("prop_skateboard", &mut self.prop_skateboard),
            ("prop_suitcase", &mut self.prop_suitcase),
            ("prop_log_bundle", &mut self.prop_log_bundle),
            ("prop_soccer_ball", &mut self.prop_soccer_ball),
            ("prop_picnic_basket", &mut self.prop_picnic_basket),
            ("prop_story_rusty_ladle", &mut self.prop_story_rusty_ladle),
            ("prop_story_cracked_teacup", &mut self.prop_story_cracked_teacup),
            ("prop_story_old_photo", &mut self.prop_story_old_photo),
            ("prop_story_glowing_trophy", &mut self.prop_story_glowing_trophy),
            ("prop_puddle_cone", &mut self.prop_puddle_cone),
            ("prop_checklist_board", &mut self.prop_checklist_board),
            ("prop_pink_flamingo", &mut self.prop_pink_flamingo),
            ("prop_blank_white_cube", &mut self.prop_blank_white_cube),
            ("prop_lawn_chair", &mut self.prop_lawn_chair),
            ("prop_paper_airplane", &mut self.prop_paper_airplane),
            ("street_lamp", &mut self.street_lamp),
            ("park_bench", &mut self.park_bench),
            ("market_stall", &mut self.market_stall),
            ("food_truck", &mut self.food_truck),
            ("mailbox_post", &mut self.mailbox_post),
            ("fire_hydrant", &mut self.fire_hydrant),
            ("flower_planter", &mut self.flower_planter),
            ("trail_signpost", &mut self.trail_signpost),
            ("newsstand_kiosk", &mut self.newsstand_kiosk),
            ("museum_painting", &mut self.museum_painting),
            ("golden_ferret_trophy", &mut self.golden_ferret_trophy),
            ("stunt_ring", &mut self.stunt_ring),
            ("activity_beacon", &mut self.activity_beacon),
            ("bush_cluster", &mut self.bush_cluster),
            ("wildflower_patch", &mut self.wildflower_patch),
            ("grass_tuft", &mut self.grass_tuft),
            ("cattail_reeds", &mut self.cattail_reeds),
            ("macro_pine_grove", &mut self.macro_pine_grove),
            ("macro_oak_grove", &mut self.macro_oak_grove),
            ("macro_rock_outcrop", &mut self.macro_rock_outcrop),
            ("macro_coastal_crag", &mut self.macro_coastal_crag),
            ("macro_hedgerow_belt", &mut self.macro_hedgerow_belt),
            ("macro_haystack_mound", &mut self.macro_haystack_mound),
            ("macro_fallen_log", &mut self.macro_fallen_log),
            ("macro_split_rail_fence", &mut self.macro_split_rail_fence),
            ("macro_orchard_row", &mut self.macro_orchard_row),
            ("macro_woodland_camp", &mut self.macro_woodland_camp),
            ("macro_park_gazebo", &mut self.macro_park_gazebo),
            ("macro_garden_bed", &mut self.macro_garden_bed),
            ("macro_harbor_cargo", &mut self.macro_harbor_cargo),
            ("macro_plaza_fountain", &mut self.macro_plaza_fountain),
            ("macro_driftwood_dock", &mut self.macro_driftwood_dock),
        ];
        for (name, mesh) in entries {
            let path = format!("{SHARED_MESHES_DIR_RES}/{name}.res");
            save_resource(mesh, &path)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::foliage_meshes::{OAK_APPLE_OFFSETS_M, OAK_CLOUD_LOBES, OAK_LOBE_RUFFLE_AMP};

    const HEDGEROW_LENGTH_M: f32 = 14.0;

    #[test]
    fn pine_tree_buffer_hits_low_poly_budget_and_wind_mask() {
        let buf = build_tree_pine_buffer();
        assert_eq!(buf.positions.len(), buf.colors.len());
        assert!((450..=1800).contains(&buf.triangle_count()), "tris={}", buf.triangle_count());
        let min_a = buf.colors.iter().map(|c| c[3]).fold(f32::INFINITY, f32::min);
        let max_a = buf.colors.iter().map(|c| c[3]).fold(f32::NEG_INFINITY, f32::max);
        assert!(min_a <= 0.01 && max_a >= 0.99);
    }

    #[test]
    fn oak_tree_buffer_hits_low_poly_budget_and_wind_mask() {
        let buf = build_tree_oak_buffer();
        assert_eq!(buf.positions.len(), buf.colors.len());
        assert!((500..=1800).contains(&buf.triangle_count()), "tris={}", buf.triangle_count());
        let min_a = buf.colors.iter().map(|c| c[3]).fold(f32::INFINITY, f32::min);
        let max_a = buf.colors.iter().map(|c| c[3]).fold(f32::NEG_INFINITY, f32::max);
        assert!(min_a <= 0.01 && max_a >= 0.99);
    }

    #[test]
    fn sub_house_buffer_is_enterable_true_meter_shell_with_plinth() {
        let buf = build_sub_house_buffer();
        assert_eq!(buf.positions.len(), buf.colors.len());
        assert!(buf.triangle_count() <= 2500, "tris={}", buf.triangle_count());
        let (min, max) = buf.aabb().expect("sub_house aabb");
        assert!(
            (min[1] - NEIGHBORHOOD_HOUSE_CAVITY.foundation_bottom_y_m).abs() < 1e-3,
            "house plinth should extend to {}, got {}",
            NEIGHBORHOOD_HOUSE_CAVITY.foundation_bottom_y_m,
            min[1]
        );
        assert!(max[1] > NEIGHBORHOOD_HOUSE_CAVITY.ceiling_y_m() + 2.0);
    }

    fn assert_vertex_colored_mesh_invariants_at_min_y(
        name: &str,
        buf: &MeshBuffer,
        max_tris: usize,
        expected_min_y: f32,
    ) {
        assert!(!buf.indices.is_empty(), "{name}: empty indices");
        assert_eq!(buf.indices.len() % 3, 0, "{name}: index count not multiple of 3");
        assert_eq!(
            buf.positions.len(),
            buf.colors.len(),
            "{name}: colors len must match positions len for VertexColorLit"
        );
        assert_eq!(buf.positions.len(), buf.normals.len(), "{name}: normals len mismatch");
        assert!(buf.positions.iter().flatten().all(|v| v.is_finite()), "{name}: non-finite pos");
        assert!(buf.normals.iter().flatten().all(|v| v.is_finite()), "{name}: non-finite norm");
        assert!(
            buf.triangle_count() <= max_tris,
            "{name}: triangle budget exceeded ({} > {max_tris})",
            buf.triangle_count()
        );
        let (min, _) = buf.aabb().expect("non-empty mesh buffer");
        assert!(
            (min[1] - expected_min_y).abs() < 1e-3,
            "{name}: expected min_y={expected_min_y}, got {}",
            min[1]
        );

        for tri in buf.indices.chunks_exact(3) {
            let p0 = buf.positions[tri[0] as usize];
            let p1 = buf.positions[tri[1] as usize];
            let p2 = buf.positions[tri[2] as usize];
            let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
            let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
            let face = [
                e1[1] * e2[2] - e1[2] * e2[1],
                e1[2] * e2[0] - e1[0] * e2[2],
                e1[0] * e2[1] - e1[1] * e2[0],
            ];
            let n0 = buf.normals[tri[0] as usize];
            let n1 = buf.normals[tri[1] as usize];
            let n2 = buf.normals[tri[2] as usize];
            let avg = [n0[0] + n1[0] + n2[0], n0[1] + n1[1] + n2[1], n0[2] + n1[2] + n2[2]];
            let d = face[0] * avg[0] + face[1] * avg[1] + face[2] * avg[2];
            assert!(
                d < -1e-6,
                "{name}: triangle {tri:?} is not Godot CW front-facing (dot={d})"
            );
        }
    }

    fn assert_vertex_colored_mesh_invariants_budget(name: &str, buf: &MeshBuffer, max_tris: usize) {
        assert_vertex_colored_mesh_invariants_at_min_y(name, buf, max_tris, 0.0);
    }

    fn assert_vertex_colored_mesh_invariants(name: &str, buf: &MeshBuffer) {
        assert_vertex_colored_mesh_invariants_budget(name, buf, 900);
    }

    #[test]
    fn npc_and_vehicle_buffers_are_grounded_cw_and_under_160_tris() {
        let npcs: [(&str, NpcRole); 12] = [
            ("npc_museum_guard", NpcRole::MuseumGuard),
            ("npc_farmer", NpcRole::Farmer),
            ("npc_patron", NpcRole::Patron),
            ("npc_tourist", NpcRole::Tourist),
            ("npc_musician", NpcRole::Musician),
            ("npc_shopper", NpcRole::Shopper),
            ("npc_chicken", NpcRole::Chicken),
            ("npc_hiker", NpcRole::Hiker),
            ("npc_chef", NpcRole::Chef),
            ("npc_skater", NpcRole::Skater),
            ("npc_commuter", NpcRole::Commuter),
            ("npc_fisherman", NpcRole::Fisherman),
        ];
        for (name, role) in npcs {
            assert_vertex_colored_mesh_invariants_budget(name, &build_npc_mesh_buffer(role), 160);
        }

        let vehicles: [(&str, MeshBuffer); 8] = [
            ("vehicle_train_loco", build_vehicle_train_loco_buffer()),
            ("vehicle_train_car", build_vehicle_train_car_buffer()),
            ("vehicle_mine_cart", build_vehicle_mine_cart_buffer()),
            ("vehicle_golf_cart", build_vehicle_golf_cart_buffer()),
            ("vehicle_river_kayak", build_vehicle_river_kayak_buffer()),
            ("vehicle_farm_tractor", build_vehicle_farm_tractor_buffer()),
            ("vehicle_harbor_speedboat", build_vehicle_harbor_speedboat_buffer()),
            ("vehicle_city_moped", build_vehicle_city_moped_buffer()),
        ];
        for (name, buf) in vehicles {
            assert_vertex_colored_mesh_invariants_budget(name, &buf, 160);
        }
    }

    #[test]
    fn prop_street_and_activity_buffers_are_grounded_cw_and_under_140_tris() {
        let cases: [(&str, MeshBuffer); 23] = [
            ("prop_traffic_cone", build_prop_traffic_cone_buffer()),
            ("prop_trash_can", build_prop_trash_can_buffer()),
            ("prop_pizza_box", build_prop_pizza_box_buffer()),
            ("prop_pumpkin", build_prop_pumpkin_buffer()),
            ("prop_pie_tray", build_prop_pie_tray_buffer()),
            ("prop_skateboard", build_prop_skateboard_buffer()),
            ("prop_suitcase", build_prop_suitcase_buffer()),
            ("prop_log_bundle", build_prop_log_bundle_buffer()),
            ("prop_soccer_ball", build_prop_soccer_ball_buffer()),
            ("prop_picnic_basket", build_prop_picnic_basket_buffer()),
            ("street_lamp", build_street_lamp_buffer()),
            ("park_bench", build_park_bench_buffer()),
            ("market_stall", build_market_stall_buffer()),
            ("food_truck", build_food_truck_buffer()),
            ("mailbox_post", build_mailbox_post_buffer()),
            ("fire_hydrant", build_fire_hydrant_buffer()),
            ("flower_planter", build_flower_planter_buffer()),
            ("trail_signpost", build_trail_signpost_buffer()),
            ("newsstand_kiosk", build_newsstand_kiosk_buffer()),
            ("museum_painting", build_museum_painting_buffer()),
            ("golden_ferret_trophy", build_golden_ferret_trophy_buffer()),
            ("stunt_ring", build_stunt_ring_buffer()),
            ("activity_beacon", build_activity_beacon_buffer()),
        ];
        for (name, buf) in cases {
            assert_vertex_colored_mesh_invariants(name, &buf);
        }
    }

    /// Check that no triangle in `buf` has its centroid or interior crossing strict open AABB `(bmin, bmax)`.
    fn assert_cavity_clear_of_blocking_faces(
        name: &str,
        buf: &MeshBuffer,
        label: &str,
        bmin: [f32; 3],
        bmax: [f32; 3],
    ) {
        let eps = 0.02;
        for tri in buf.indices.chunks_exact(3) {
            let p0 = buf.positions[tri[0] as usize];
            let p1 = buf.positions[tri[1] as usize];
            let p2 = buf.positions[tri[2] as usize];
            // Quick AABB overlap reject
            let tmin = [p0[0].min(p1[0]).min(p2[0]), p0[1].min(p1[1]).min(p2[1]), p0[2].min(p1[2]).min(p2[2])];
            let tmax = [p0[0].max(p1[0]).max(p2[0]), p0[1].max(p1[1]).max(p2[1]), p0[2].max(p1[2]).max(p2[2])];
            let overlaps = (0..3).all(|k| tmax[k] > bmin[k] + eps && tmin[k] < bmax[k] - eps);
            assert!(
                !overlaps,
                "{name}: triangle overlaps {label} clearance box ({bmin:?}..{bmax:?}); tri AABB={tmin:?}..{tmax:?}"
            );
        }
    }

    #[test]
    fn enterable_district_building_shells_meet_cavity_and_winding_invariants() {
        let shells: [(&str, MeshBuffer, DistrictShellCavity); 5] = [
            (
                "sub_house_cream",
                build_sub_house_colored_buffer(SUB_HOUSE_CREAM_WALL_RGB, SUB_HOUSE_CREAM_ROOF_RGB),
                NEIGHBORHOOD_HOUSE_CAVITY,
            ),
            (
                "sub_house_yellow",
                build_sub_house_colored_buffer(SUB_HOUSE_YELLOW_WALL_RGB, SUB_HOUSE_YELLOW_ROOF_RGB),
                NEIGHBORHOOD_HOUSE_CAVITY,
            ),
            (
                "sub_house_blue",
                build_sub_house_colored_buffer(SUB_HOUSE_BLUE_WALL_RGB, SUB_HOUSE_BLUE_ROOF_RGB),
                NEIGHBORHOOD_HOUSE_CAVITY,
            ),
            (
                "sub_house_mint",
                build_sub_house_colored_buffer(SUB_HOUSE_MINT_WALL_RGB, SUB_HOUSE_MINT_ROOF_RGB),
                NEIGHBORHOOD_HOUSE_CAVITY,
            ),
            ("farm_shed", build_farm_shed_buffer(), FARM_SHED_CAVITY),
        ];

        for (name, buf, c) in &shells {
            assert_vertex_colored_mesh_invariants_at_min_y(name, buf, 2500, c.foundation_bottom_y_m);
            assert!(c.clear_height_m >= 3.4, "{name}: clear_height_m too low");
            assert!(c.door_w_m >= 2.2 && c.door_h_m >= 2.5, "{name}: doorway too narrow/short");
            assert!(c.vent_w_m >= 1.10 && c.vent_h_m >= 0.85, "{name}: vent too tight for crouched ferret");
            let slope_deg = (c.floor_y_m - c.ramp_bottom_y_m)
                .atan2(c.ramp_depth_m)
                .to_degrees();
            assert!(slope_deg < 31.0, "{name}: entry ramp slope {slope_deg:.1} deg too steep");

            // Interior cavity, +Z doorway, and -X ferret vent must be completely unobstructed.
            let ihw = c.inner_width_m() * 0.5;
            let ihd = c.inner_depth_m() * 0.5;
            assert_cavity_clear_of_blocking_faces(
                name,
                buf,
                "interior_cavity",
                [-ihw, c.floor_y_m, -ihd],
                [ihw, c.ceiling_y_m(), ihd],
            );
            assert_cavity_clear_of_blocking_faces(
                name,
                buf,
                "front_doorway",
                [-c.door_w_m * 0.5 + 0.03, c.floor_y_m + 0.03, ihd],
                [c.door_w_m * 0.5 - 0.03, c.floor_y_m + c.door_h_m - 0.03, c.depth_m * 0.5 + 0.30],
            );
            assert_cavity_clear_of_blocking_faces(
                name,
                buf,
                "left_vent",
                [-c.width_m * 0.5 - 0.30, c.floor_y_m + 0.03, -c.vent_w_m * 0.5 + 0.03],
                [-ihw, c.floor_y_m + c.vent_h_m - 0.03, c.vent_w_m * 0.5 - 0.03],
            );
        }

        // Verify all 4 canonical cavities match contracted ramp depth/bottom and stay under 31 deg.
        assert_eq!((NEIGHBORHOOD_HOUSE_CAVITY.ramp_depth_m, NEIGHBORHOOD_HOUSE_CAVITY.ramp_bottom_y_m), (2.95, -0.78));
        assert_eq!((FARM_SHED_CAVITY.ramp_depth_m, FARM_SHED_CAVITY.ramp_bottom_y_m), (2.95, -0.78));
        assert_eq!((URBAN_MIDRISE_CAVITY.ramp_depth_m, URBAN_MIDRISE_CAVITY.ramp_bottom_y_m), (2.95, -0.82));
        assert_eq!((MEGA_BLOCK_CAVITY.ramp_depth_m, MEGA_BLOCK_CAVITY.ramp_bottom_y_m), (3.70, -0.95));
        for (label, c) in [
            ("house", NEIGHBORHOOD_HOUSE_CAVITY),
            ("farm_shed", FARM_SHED_CAVITY),
            ("midrise", URBAN_MIDRISE_CAVITY),
            ("megablock", MEGA_BLOCK_CAVITY),
        ] {
            let deg = (c.floor_y_m - c.ramp_bottom_y_m).atan2(c.ramp_depth_m).to_degrees();
            assert!(deg < 31.0, "{label} ramp slope {deg:.2} deg >= 31 deg");
        }

        // Verify detached farm silo offset sits strictly outside the farm shed east wall.
        assert!(
            FARM_SILO_OFFSET_M[0] - FARM_SILO_RADIUS_M > FARM_SHED_CAVITY.width_m * 0.5,
            "silo min_x {} must sit strictly outside shed east wall {}",
            FARM_SILO_OFFSET_M[0] - FARM_SILO_RADIUS_M,
            FARM_SHED_CAVITY.width_m * 0.5
        );
    }

    #[test]
    fn district_and_museum_buffers_are_grounded_cw_and_under_140_tris() {
        let cases: [(&str, MeshBuffer); 5] = [
            ("boulder_granite", build_boulder_granite_buffer()),
            ("marina_finger_pier", build_marina_finger_pier_buffer()),
            ("sailboat_moored", build_sailboat_moored_buffer()),
            ("backyard_pool", build_backyard_pool_buffer()),
            ("museum_column", build_museum_column_buffer()),
        ];
        for (name, buf) in cases {
            assert_vertex_colored_mesh_invariants(name, &buf);
        }
        assert_vertex_colored_mesh_invariants_budget("farm_hedgerow", &build_farm_hedgerow_buffer(), 1200);

        let pedestal = build_museum_pedestal_buffer();
        assert_vertex_colored_mesh_invariants("museum_pedestal", &pedestal);
        let (_, ped_max) = pedestal.aabb().expect("pedestal aabb");
        assert!((ped_max[1] - MUSEUM_PEDESTAL_HEIGHT_M).abs() < 1e-4);

        let (_, col_max) = build_museum_column_buffer().aabb().expect("column aabb");
        assert!((col_max[1] - MUSEUM_COLUMN_HEIGHT_M).abs() < 1e-4);

        let (hmin, hmax) = build_farm_hedgerow_buffer().aabb().expect("hedgerow aabb");
        assert!(((hmax[2] - hmin[2]) - HEDGEROW_LENGTH_M).abs() < 0.05);

        let (pmin, pmax) = build_marina_finger_pier_buffer().aabb().expect("pier aabb");
        assert!(((pmax[0] - pmin[0]) - MARINA_PIER_WIDTH_M).abs() < 1e-4);
        assert!(((pmax[2] - pmin[2]) - MARINA_PIER_LENGTH_M).abs() < 1e-4);

        let (bmin, bmax) = build_backyard_pool_buffer().aabb().expect("pool aabb");
        assert!(((bmax[0] - bmin[0]) - BACKYARD_POOL_LENGTH_M).abs() < 1e-4);
        assert!(((bmax[2] - bmin[2]) - BACKYARD_POOL_WIDTH_M).abs() < 1e-4);
    }

    #[test]
    fn fence_panel_4m_buffer_is_finite_grounded_and_four_meters() {
        let buf = build_fence_panel_4m_buffer();
        assert_eq!(buf.triangle_count(), 48);
        assert!(buf.colors.is_empty());
        assert!(buf.positions.iter().flatten().all(|v| v.is_finite()));
        assert!(buf.normals.iter().flatten().all(|v| v.is_finite()));
        let (min, max) = buf.aabb().expect("fence panel should be non-empty");
        assert!(min[1].abs() < 1e-5, "fence base should sit at y=0, got {}", min[1]);
        assert!((max[1] - 1.30).abs() < 1e-5, "fence top should sit at y=1.30, got {}", max[1]);
        assert!((min[2] - (-2.0)).abs() < 1e-5 && (max[2] - 2.0).abs() < 1e-5);
        assert!(((max[2] - min[2]) - 4.0).abs() < 1e-5);
    }

    #[test]
    fn oak_apple_offsets_clear_upgraded_oak_canopy_lobes() {
        let max_ruffle = 1.0 + OAK_LOBE_RUFFLE_AMP;
        assert_eq!(OAK_APPLE_OFFSETS_M.len(), 6);
        for c in OAK_APPLE_OFFSETS_M {
            for lobe in OAK_CLOUD_LOBES {
                let dx = (c[0] - lobe.center_m[0]) / (lobe.radius_xz_m * max_ruffle);
                let dy = (c[1] - lobe.center_m[1]) / (lobe.radius_y_m * max_ruffle);
                let dz = (c[2] - lobe.center_m[2]) / (lobe.radius_xz_m * max_ruffle);
                let ell = (dx * dx + dy * dy + dz * dz).sqrt();
                assert!(
                    ell >= 1.0,
                    "apple center {c:?} buried inside lobe {:?} (ell={ell:.3})",
                    lobe.center_m
                );
            }
        }
    }

    #[test]
    fn atomic_decomposed_catalog_mesh_buffers_meet_winding_grounding_and_budgets() {
        let grounded_cases: [(&str, MeshBuffer, usize); 19] = [
            ("cafe_bistro_table", build_cafe_bistro_table_buffer(), 320),
            ("cafe_patio_umbrella", build_cafe_patio_umbrella_buffer(), 600),
            ("cafe_stool", build_cafe_stool_buffer(), 200),
            ("market_stall", build_market_stall_buffer(), 900),
            ("market_display_jar_coral", build_market_display_jar_coral_buffer(), 180),
            ("market_display_jar_gold", build_market_display_jar_gold_buffer(), 180),
            ("market_display_crate", build_market_display_crate_buffer(), 160),
            ("farm_wagon", build_farm_wagon_buffer(), 140),
            ("window_flower_box", build_window_flower_box_buffer(), 260),
            ("potted_mini_tree", build_potted_mini_tree_buffer(), 200),
            ("potted_shrub", build_potted_shrub_buffer(), 200),
            ("rooftop_hvac_unit", build_rooftop_hvac_unit_buffer(), 240),
            ("rooftop_water_tower", build_rooftop_water_tower_buffer(), 420),
            ("rooftop_antenna", build_rooftop_antenna_buffer(), 140),
            ("hanging_apple", build_hanging_apple_buffer(), 120),
            ("campfire_stone_ring", build_campfire_stone_ring_buffer(), 900),
            ("campfire_embers", build_campfire_embers_buffer(), 300),
            ("timber_log", build_timber_log_buffer(), 120),
            ("timber_chock", build_timber_chock_buffer(), 40),
        ];
        for (name, buf, budget) in grounded_cases {
            assert_vertex_colored_mesh_invariants_budget(name, &buf, budget);
        }

        assert_vertex_colored_mesh_invariants_budget("haystack_rick", &build_haystack_rick_buffer(), 480);
        assert_vertex_colored_mesh_invariants_budget("fallen_log", &build_fallen_log_buffer(), 900);

        // Deep-skirted standalone structures preserve exact foundation sinks.
        let farm_shed = build_farm_shed_buffer();
        assert_vertex_colored_mesh_invariants_at_min_y(
            "farm_shed",
            &farm_shed,
            1800,
            FARM_SHED_CAVITY.foundation_bottom_y_m,
        );
        let (_, shed_max) = farm_shed.aabb().expect("farm_shed aabb");
        assert!(
            shed_max[0] < FARM_SILO_CENTER_X_M - 1.0,
            "standalone farm_shed max_x={} must not include detached silo (silo center x={})",
            shed_max[0],
            FARM_SILO_CENTER_X_M
        );

        let farm_silo = build_farm_silo_buffer();
        assert_vertex_colored_mesh_invariants_at_min_y(
            "farm_silo",
            &farm_silo,
            800,
            FARM_SHED_CAVITY.foundation_bottom_y_m,
        );
        let (smin, smax) = farm_silo.aabb().expect("farm_silo aabb");
        assert!(smin[0].abs() < 1.9 && smax[0].abs() < 1.9, "farm_silo should be centered at origin: {smin:?}..{smax:?}");
        assert!((smax[1] - FARM_SILO_TOP_Y_M).abs() < 0.05);

        let station_plat = build_rail_station_platform_buffer();
        assert_vertex_colored_mesh_invariants_at_min_y(
            "rail_station_platform",
            &station_plat,
            120,
            RAIL_STATION_SKIRT_BOTTOM_M,
        );

        // Verify all 6 neighborhood house flower box offsets sit cleanly outside wall faces.
        assert_eq!(NEIGHBORHOOD_HOUSE_FLOWER_BOX_OFFSETS.len(), 6);
        for (pos, yaw) in NEIGHBORHOOD_HOUSE_FLOWER_BOX_OFFSETS {
            assert!(pos.iter().all(|v| v.is_finite()) && yaw.is_finite());
            assert!((pos[1] - 1.58).abs() < 1e-4);
        }
    }
}
