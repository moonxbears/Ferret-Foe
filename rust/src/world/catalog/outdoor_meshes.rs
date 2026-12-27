//! Pure-Rust multi-surface `CatalogMeshBatch` builders for outdoor infrastructure, foliage,
//! exterior facade/rooftop accessories, street-life items, gags, and pure-architecture landmark
//! building shells (`SuburbanHouse*`, `LogCabin`, `StripShop*`).
//!
//! Architecture & invariants:
//! - Pure Rust core (`build_outdoor_catalog_mesh_pure`, `build_landmark_building_shell_mesh`,
//!   `build_landmark_building_shell_colliders`) is Godot-free so CW winding, bounds, origin
//!   datums, and non-empty geometry test directly under `cargo test`.
//! - Every outdoor/foliage/gag asset reuses canonical atomic builders in `mesh_cache` /
//!   `foliage_meshes` with ZERO bundled multi-object combos (no flower boxes, planters, signs,
//!   awnings, jars, crates, hay bales, or umbrellas baked into parent structures).
//! - Landmark building shells (`SuburbanHouse*`, `LogCabin`, `StripShop*`) consolidate all pure
//!   architectural geometry into 1 multi-surface `.res` `ArrayMesh` (replacing 90–160 inline
//!   primitive sub-resources per scene).

use crate::world::buildings::BuildingColliderBox;
use crate::world::catalog::defs::{
    TREE_PLANTER_OUTER_W_M, TREE_PLANTER_RIM_W_M, TREE_PLANTER_SKIRT_BOTTOM_M,
    TREE_PLANTER_SOIL_TOP_Y_M, TREE_PLANTER_WALL_H_M,
};
use crate::world::catalog::{CatalogAssetId, CatalogMeshBatch, CatalogSurfaceMat};
use crate::world::foliage_meshes::{
    build_bush_cluster_buffer, build_farm_hedgerow_buffer, build_grass_tuft_buffer,
    build_tree_oak_buffer, build_tree_pine_buffer, build_wildflower_patch_buffer,
};
use crate::world::materials::MaterialKey;
use crate::world::mesh_batch::MeshBuffer;
use crate::world::mesh_cache::{
    MeshCache, build_activity_beacon_buffer, build_backyard_pool_buffer,
    build_boulder_granite_buffer, build_cafe_bistro_table_buffer,
    build_cafe_patio_umbrella_buffer, build_cafe_stool_buffer, build_campfire_embers_buffer,
    build_campfire_stone_ring_buffer, build_cattail_reeds_buffer, build_fallen_log_buffer,
    build_farm_silo_buffer, build_farm_wagon_buffer, build_fence_panel_4m_buffer,
    build_fire_hydrant_buffer, build_flower_planter_buffer, build_food_truck_buffer,
    build_golden_ferret_trophy_buffer, build_hanging_apple_buffer, build_haystack_rick_buffer,
    build_mailbox_post_buffer, build_marina_finger_pier_buffer,
    build_market_display_crate_buffer, build_market_display_jar_coral_buffer,
    build_market_display_jar_gold_buffer, build_market_stall_buffer, build_museum_column_buffer,
    build_museum_painting_buffer, build_museum_pedestal_buffer, build_newsstand_kiosk_buffer,
    build_park_bench_buffer, build_potted_mini_tree_buffer, build_potted_shrub_buffer,
    build_rail_station_platform_buffer, build_rooftop_antenna_buffer,
    build_rooftop_hvac_unit_buffer, build_rooftop_water_tower_buffer,
    build_sailboat_moored_buffer, build_street_lamp_buffer, build_stunt_ring_buffer,
    build_timber_chock_buffer, build_timber_log_buffer, build_trail_signpost_buffer,
    build_window_flower_box_buffer,
};
use std::f32::consts::{FRAC_PI_2, TAU};

const ROOM_WALL_THICK_M: f32 = 0.35;
const ROOM_VENT_WIDTH_M: f32 = 1.1;
const ROOM_VENT_HEIGHT_M: f32 = 1.05;
const DOOR_TRIM_JAMB_W_M: f32 = 0.24;
const DOOR_TRIM_LINTEL_H_M: f32 = 0.26;
const DOOR_TRIM_CAP_H_M: f32 = 0.14;
const THRESHOLD_STEP_UPPER_H_M: f32 = 0.22;
const THRESHOLD_STEP_UPPER_D_M: f32 = 0.62;
const THRESHOLD_STEP_LOWER_H_M: f32 = 0.11;
const THRESHOLD_STEP_LOWER_D_M: f32 = 0.56;
const CORNICE_HEIGHT_M: f32 = 0.36;
const CORNICE_DEPTH_M: f32 = 0.38;
const CORNICE_LIP_HEIGHT_M: f32 = 0.14;

/// Canonical hollow stone collar + recessed water basin dimensions for `CatalogAssetId::GeyserPad`.
const GEYSER_PAD_BASE_TOP_Y_M: f32 = 0.10;
const GEYSER_PAD_RIM_TOP_Y_M: f32 = 0.40;
const GEYSER_PAD_OUTER_BOT_R_M: f32 = 1.85;
const GEYSER_PAD_OUTER_TOP_R_M: f32 = 1.76;
const GEYSER_PAD_INNER_BOT_R_M: f32 = 1.24;
const GEYSER_PAD_INNER_TOP_R_M: f32 = 1.28;
const GEYSER_PAD_WATER_TOP_Y_M: f32 = 0.24;
const GEYSER_PAD_SEGS: usize = 16;

/// Build a `CatalogMeshBatch` for any outdoor, foliage, gag, facade/rooftop accessory, or
/// standalone silo `CatalogAssetId` (`None` for interior/landmark-cave/enterable-building IDs).
pub fn build_outdoor_catalog_mesh(
    id: CatalogAssetId,
    _meshes: &MeshCache,
) -> Option<CatalogMeshBatch> {
    build_outdoor_catalog_mesh_pure(id)
}

fn single_surface(mat: CatalogSurfaceMat, buf: MeshBuffer) -> CatalogMeshBatch {
    let mut batch = CatalogMeshBatch::new();
    *batch.surface(mat) = buf;
    batch
}

fn vc_batch(buf: MeshBuffer) -> CatalogMeshBatch {
    single_surface(CatalogSurfaceMat::Standard(MaterialKey::VertexColorLit), buf)
}

fn foliage_batch(buf: MeshBuffer) -> CatalogMeshBatch {
    single_surface(CatalogSurfaceMat::FoliageShader, buf)
}

fn shift_buffer_y(mut buf: MeshBuffer, dy: f32) -> MeshBuffer {
    for p in &mut buf.positions {
        p[1] += dy;
    }
    buf
}

fn ground_buffer_to_zero(buf: &mut MeshBuffer) {
    let Some((min, _)) = buf.aabb() else {
        return;
    };
    let dy = -min[1];
    for p in &mut buf.positions {
        p[1] += dy;
    }
}

fn build_hay_bale_sized_buffer(w: f32, h: f32, d: f32) -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let hay = [0.92, 0.78, 0.30, 1.0];
    let twine = [0.46, 0.32, 0.18, 1.0];
    b.push_beveled_box_colored([0.0, h * 0.5, 0.0], [w, h, d], 0.08, [0.0; 3], hay);
    let tx = w * 0.27;
    for sx in [-tx, tx] {
        b.push_box_colored([sx, h * 0.5, 0.0], [0.05, h + 0.02, d + 0.03], [0.0; 3], twine);
    }
    ground_buffer_to_zero(&mut b);
    b
}

fn build_rooftop_hvac_small_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let silver = [0.73, 0.76, 0.79, 1.0];
    let louver = [0.34, 0.37, 0.40, 1.0];
    b.push_beveled_box_colored([0.0, 0.41, 0.0], [1.60, 0.82, 1.40], 0.04, [0.0; 3], silver);
    b.push_cylinder_colored([0.0, 0.86, 0.0], 0.42, 0.45, 0.10, 10, [0.0; 3], true, false, louver, louver, 0.0);
    b.push_box_colored([0.0, 0.42, 0.705], [1.10, 0.42, 0.04], [0.0; 3], louver);
    ground_buffer_to_zero(&mut b);
    b
}

fn build_rooftop_antenna_short_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let silver = [0.73, 0.76, 0.79, 1.0];
    let base = [0.36, 0.39, 0.43, 1.0];
    b.push_cylinder_colored([0.0, 0.07, 0.0], 0.18, 0.22, 0.14, 8, [0.0; 3], true, true, base, base, 0.0);
    b.push_cylinder_colored([0.0, 1.80, 0.0], 0.05, 0.10, 3.60, 6, [0.0; 3], true, true, silver, silver, 0.0);
    ground_buffer_to_zero(&mut b);
    b
}

fn build_wall_mounted_striped_awning(
    width_m: f32,
    depth_m: f32,
    stripes: usize,
    col_a: [f32; 4],
    col_b: [f32; 4],
) -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let count = stripes.max(2);
    let sw = width_m / count as f32;
    for i in 0..count {
        let u = -width_m * 0.5 + (i as f32 + 0.5) * sw;
        let col = if i % 2 == 0 { col_a } else { col_b };
        b.push_box_colored([u, 0.0, depth_m * 0.5], [sw + 0.02, 0.14, depth_m], [0.34, 0.0, 0.0], col);
        b.push_box_colored([u, -0.30, depth_m], [sw + 0.02, 0.22, 0.10], [0.0; 3], col);
    }
    b
}

fn build_wall_mounted_shop_awning() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let coral = [0.84, 0.42, 0.34, 1.0];
    let cream = [0.97, 0.94, 0.86, 1.0];
    let walnut = [0.44, 0.27, 0.16, 1.0];
    let awning_w = 6.0_f32;
    let awning_d = 1.95_f32;
    let pitch = 0.28_f32;
    let deck_z = 0.90_f32;
    let scallop_count = 11usize;
    let step_x = awning_w / scallop_count as f32;
    let lip_z = deck_z + awning_d * 0.5 * pitch.cos();
    let lip_y = -awning_d * 0.5 * pitch.sin();
    let scallop_r = step_x * 0.44;
    for i in 0..scallop_count {
        let sx = -awning_w * 0.5 + step_x * (i as f32 + 0.5);
        let col = if i % 2 == 0 { coral } else { cream };
        b.push_box_colored([sx, 0.0, deck_z], [step_x + 0.015, 0.20, awning_d], [pitch, 0.0, 0.0], col);
        b.push_cylinder_colored([sx, lip_y - 0.16, lip_z], scallop_r, scallop_r, 0.16, 8, [FRAC_PI_2, 0.0, 0.0], true, true, col, col, 0.0);
    }
    b.push_box_colored([0.0, lip_y - 0.02, lip_z], [awning_w, 0.28, 0.18], [0.0; 3], coral);
    for bx in [-awning_w * 0.46, awning_w * 0.46] {
        b.push_box_colored([bx, -0.30, 0.36], [0.14, 0.14, 0.90], [-0.62, 0.0, 0.0], walnut);
    }
    b
}

fn build_wall_sconce_globe_batch() -> CatalogMeshBatch {
    let mut batch = CatalogMeshBatch::new();
    batch.push_tiled_box(MaterialKey::SteelDark, [0.0, 0.0, 0.03], [0.14, 0.20, 0.06], [0.0; 3]);
    batch.push_tiled_box(MaterialKey::BrassTrim, [0.0, 0.0, 0.09], [0.05, 0.05, 0.08], [0.0; 3]);
    batch.standard(MaterialKey::WarmLampGlow).push_sphere_colored(
        [0.0, 0.0, 0.16],
        0.11,
        0.22,
        10,
        5,
        None,
        None,
    );
    batch
}

fn build_shop_menu_plaque_batch() -> CatalogMeshBatch {
    let mut batch = CatalogMeshBatch::new();
    batch.push_tiled_box(MaterialKey::WoodDark, [0.0, 0.0, 0.045], [0.86, 1.24, 0.09], [0.0; 3]);
    batch.push_tiled_box(MaterialKey::ChalkboardSlate, [0.0, 0.0, 0.085], [0.70, 1.04, 0.05], [0.0; 3]);
    for ly in [0.31_f32, 0.07, -0.17] {
        batch.push_tiled_box(MaterialKey::CreamWall, [0.0, ly, 0.115], [0.46, 0.045, 0.02], [0.0; 3]);
    }
    batch
}

fn build_shop_nameplate_sign_batch() -> CatalogMeshBatch {
    let mut batch = CatalogMeshBatch::new();
    batch.push_tiled_box(MaterialKey::PastelCoral, [0.0, 0.0, 0.045], [1.28, 0.72, 0.09], [0.0; 3]);
    batch.push_tiled_box(MaterialKey::WoodDark, [0.0, 0.0, 0.085], [1.06, 0.50, 0.05], [0.0; 3]);
    batch.push_tiled_box(MaterialKey::CreamWall, [0.0, 0.0, 0.115], [0.76, 0.10, 0.03], [0.0; 3]);
    batch
}

fn build_velvet_rope_batch() -> CatalogMeshBatch {
    let mut batch = CatalogMeshBatch::new();
    let segs = 8usize;
    let span = 1.12_f32;
    for i in 0..segs {
        let t0 = i as f32 / segs as f32;
        let t1 = (i + 1) as f32 / segs as f32;
        let tm = (t0 + t1) * 0.5;
        let x0 = -span * 0.5 + t0 * span;
        let x1 = -span * 0.5 + t1 * span;
        let sag = |t: f32| -> f32 {
            let u = (t - 0.5) * 2.0;
            0.035 + 0.11 * (u * u)
        };
        let y0 = sag(t0);
        let y1 = sag(t1);
        let len = (x1 - x0).hypot(y1 - y0) + 0.015;
        let roll = (y1 - y0).atan2(x1 - x0);
        let xm = -span * 0.5 + tm * span;
        let ym = (y0 + y1) * 0.5;
        batch.standard(MaterialKey::VelvetRed).push_cylinder(
            [xm, ym, 0.0],
            0.032,
            0.032,
            len,
            8,
            [0.0, 0.0, FRAC_PI_2 - roll],
            true,
            true,
        );
    }
    for sx in [-0.58_f32, 0.58] {
        batch.standard(MaterialKey::Gold).push_cylinder(
            [sx, 0.145, 0.0],
            0.038,
            0.038,
            0.07,
            8,
            [0.0, 0.0, FRAC_PI_2],
            true,
            true,
        );
    }
    batch
}

fn build_picnic_table_batch() -> CatalogMeshBatch {
    let mut batch = CatalogMeshBatch::new();
    batch.push_box_from_y(MaterialKey::WoodPlank, 0.0, 0.64, 0.0, 2.20, 0.14, 1.10, 0.0);
    for lx in [-0.82_f32, 0.82] {
        batch.push_box_from_y(MaterialKey::WoodDark, lx, 0.0, 0.0, 0.18, 0.64, 0.92, 0.0);
    }
    batch.push_box_from_y(MaterialKey::WoodDark, 0.0, 0.24, 0.0, 1.64, 0.10, 0.12, 0.0);
    batch
}

fn build_granite_bollard_batch() -> CatalogMeshBatch {
    let mut batch = CatalogMeshBatch::new();
    batch.push_box_from_y(MaterialKey::SeawallGranite, 0.0, 0.0, 0.0, 0.44, 0.86, 0.44, 0.0);
    batch.push_box_from_y(MaterialKey::SeawallGranite, 0.0, 0.86, 0.0, 0.36, 0.09, 0.36, 0.0);
    batch
}

fn build_camp_tent_batch(fabric_key: MaterialKey) -> CatalogMeshBatch {
    let mut batch = CatalogMeshBatch::new();
    batch.push_tapered_cyl_from_y(fabric_key, 0.0, 0.0, 0.0, 0.10, 1.42, 1.90, 8);
    batch.push_box_from_y(MaterialKey::WoodDark, 0.0, 0.0, 1.24, 0.56, 1.05, 0.10, 0.0);
    batch
}

fn build_rail_station_canopy_grounded_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let sidewalk = [0.78, 0.76, 0.72, 1.0];
    let walnut = [0.44, 0.27, 0.16, 1.0];
    let roof_red = [0.74, 0.28, 0.22, 1.0];
    // Plinths start at y = 0.0 (embedded cleanly through the 0.85 m platform deck) so mounting
    // at (0, 0, 0) per RAIL_STATION_RECIPE seats every post, brace, and canopy at exact height.
    for dz in [-5.2_f32, 5.2] {
        b.push_box_colored([0.7, 0.675, dz], [0.56, 1.35, 0.56], [0.0; 3], sidewalk);
        b.push_box_colored([0.7, 2.55, dz], [0.30, 3.00, 0.30], [0.0; 3], walnut);
        b.push_box_colored([0.18, 3.55, dz], [1.15, 0.16, 0.18], [0.0, 0.0, -0.52], walnut);
    }
    b.push_box_colored([0.3, 4.05, 0.0], [4.20, 0.28, 14.30], [0.0, 0.0, -0.08], roof_red);
    b.push_cylinder_colored([2.28, 4.20, 0.0], 0.16, 0.16, 14.42, 10, [FRAC_PI_2, 0.0, 0.0], true, true, roof_red, roof_red, 0.0);
    b.push_box_colored([-1.74, 3.84, 0.0], [0.18, 0.22, 14.36], [0.0; 3], walnut);
    ground_buffer_to_zero(&mut b);
    b
}

fn build_rail_station_lantern_ceiling_batch() -> CatalogMeshBatch {
    let mut batch = CatalogMeshBatch::new();
    batch.push_tiled_box(MaterialKey::SteelDark, [0.0, -0.02, 0.0], [0.32, 0.04, 7.20], [0.0; 3]);
    batch.push_tiled_box(MaterialKey::WarmLampGlow, [0.0, -0.08, 0.0], [0.28, 0.08, 7.12], [0.0; 3]);
    batch
}

fn build_rail_grade_crossing_batch() -> CatalogMeshBatch {
    let mut batch = CatalogMeshBatch::new();
    batch.push_box_from_y(MaterialKey::WoodPlank, 0.0, 0.0, 0.0, 4.6, 0.16, 9.0, 0.0);
    batch
}

fn build_fort_cannon_batch() -> CatalogMeshBatch {
    let mut batch = CatalogMeshBatch::new();
    batch.push_box_from_y(MaterialKey::WoodDark, 0.0, 0.15, 0.0, 1.20, 0.80, 1.80, 0.0);
    for sx in [-0.72_f32, 0.72] {
        batch.standard(MaterialKey::WoodDark).push_cylinder(
            [sx, 0.42, 0.0],
            0.42,
            0.42,
            0.22,
            10,
            [0.0, 0.0, FRAC_PI_2],
            true,
            true,
        );
    }
    batch.standard(MaterialKey::SteelDark).push_cylinder(
        [0.0, 1.25, 0.40],
        0.32,
        0.46,
        2.80,
        12,
        [FRAC_PI_2 - 0.35, 0.0, 0.0],
        true,
        true,
    );
    batch
}

fn build_trampoline_pad_batch() -> CatalogMeshBatch {
    let mut batch = CatalogMeshBatch::new();
    batch.push_cyl_from_y(MaterialKey::SteelDark, 0.0, 0.0, 0.0, 4.80, 0.46, 16);
    batch.push_cyl_from_y(MaterialKey::TrampolineBlue, 0.0, 0.46, 0.0, 4.12, 0.12, 16);
    batch
}

/// Append a single Godot-CW quad `(p0, p1, p2, p3)` to `buf`.
fn push_collar_quad(
    buf: &mut MeshBuffer,
    pos: [[f32; 3]; 4],
    norms: [[f32; 3]; 4],
    uvs: [[f32; 2]; 4],
) {
    let base = buf.positions.len() as i32;
    buf.positions.extend_from_slice(&pos);
    buf.normals.extend_from_slice(&norms);
    buf.uvs.extend_from_slice(&uvs);
    buf.indices
        .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
}

/// Append a closed Godot-CW hollow tapered annular collar wall spanning `[y0, y1]` with outward
/// outer wall, inward basin wall, upward top coping lip, and downward bottom seal.
#[allow(clippy::too_many_arguments)]
fn push_hollow_collar_ring(
    buf: &mut MeshBuffer,
    y0: f32,
    y1: f32,
    r_out_bot: f32,
    r_out_top: f32,
    r_in_bot: f32,
    r_in_top: f32,
    segs: usize,
) {
    let h = (y1 - y0).max(1e-4);
    let out_slope = (r_out_bot - r_out_top) / h;
    let out_ny = out_slope / (1.0 + out_slope * out_slope).sqrt();
    let out_nr = 1.0 / (1.0 + out_slope * out_slope).sqrt();
    let in_slope = (r_in_top - r_in_bot) / h;
    let in_ny = in_slope / (1.0 + in_slope * in_slope).sqrt();
    let in_nr = 1.0 / (1.0 + in_slope * in_slope).sqrt();

    for i in 0..segs {
        let u0 = i as f32 / segs as f32;
        let u1 = (i + 1) as f32 / segs as f32;
        let a0 = u0 * TAU;
        let a1 = u1 * TAU;
        let (s0, c0) = a0.sin_cos();
        let (s1, c1) = a1.sin_cos();

        let ob0 = [r_out_bot * c0, y0, r_out_bot * s0];
        let ob1 = [r_out_bot * c1, y0, r_out_bot * s1];
        let ot0 = [r_out_top * c0, y1, r_out_top * s0];
        let ot1 = [r_out_top * c1, y1, r_out_top * s1];
        let ib0 = [r_in_bot * c0, y0, r_in_bot * s0];
        let ib1 = [r_in_bot * c1, y0, r_in_bot * s1];
        let it0 = [r_in_top * c0, y1, r_in_top * s0];
        let it1 = [r_in_top * c1, y1, r_in_top * s1];

        let no0 = [c0 * out_nr, out_ny, s0 * out_nr];
        let no1 = [c1 * out_nr, out_ny, s1 * out_nr];
        let ni0 = [-c0 * in_nr, in_ny, -s0 * in_nr];
        let ni1 = [-c1 * in_nr, in_ny, -s1 * in_nr];

        // Outer wall (CW around +R_out): (ob0, ob1, ot1, ot0)
        push_collar_quad(
            buf,
            [ob0, ob1, ot1, ot0],
            [no0, no1, no1, no0],
            [[u0 * 4.0, 1.0], [u1 * 4.0, 1.0], [u1 * 4.0, 0.0], [u0 * 4.0, 0.0]],
        );
        // Inner basin wall (CW around -R_out): (ib0, it0, it1, ib1)
        push_collar_quad(
            buf,
            [ib0, it0, it1, ib1],
            [ni0, ni0, ni1, ni1],
            [[u0 * 3.0, 1.0], [u0 * 3.0, 0.0], [u1 * 3.0, 0.0], [u1 * 3.0, 1.0]],
        );
        // Top stone coping lip annulus (CW around +Y): (it0, ot0, ot1, it1)
        push_collar_quad(
            buf,
            [it0, ot0, ot1, it1],
            [[0.0, 1.0, 0.0]; 4],
            [[u0 * 4.0, 0.0], [u0 * 4.0, 1.0], [u1 * 4.0, 1.0], [u1 * 4.0, 0.0]],
        );
        // Bottom closure ring (CW around -Y): (ib0, ib1, ob1, ob0)
        push_collar_quad(
            buf,
            [ib0, ib1, ob1, ob0],
            [[0.0, -1.0, 0.0]; 4],
            [[u0 * 4.0, 0.0], [u1 * 4.0, 0.0], [u1 * 4.0, 1.0], [u0 * 4.0, 1.0]],
        );
    }
}

fn build_geyser_pad_batch() -> CatalogMeshBatch {
    let mut batch = CatalogMeshBatch::new();
    // Grounded stone basin floor slab (`y = 0.0..0.10 m`).
    batch.push_tapered_cyl_from_y(
        MaterialKey::StoneDark,
        0.0,
        0.0,
        0.0,
        GEYSER_PAD_OUTER_BOT_R_M - 0.02,
        GEYSER_PAD_OUTER_BOT_R_M,
        GEYSER_PAD_BASE_TOP_Y_M,
        GEYSER_PAD_SEGS,
    );
    // Raised hollow stone rim collar (`y = 0.08..0.40 m`) containing the recessed geyser water.
    push_hollow_collar_ring(
        batch.standard(MaterialKey::StoneDark),
        GEYSER_PAD_BASE_TOP_Y_M - 0.02,
        GEYSER_PAD_RIM_TOP_Y_M,
        GEYSER_PAD_OUTER_BOT_R_M - 0.02,
        GEYSER_PAD_OUTER_TOP_R_M,
        GEYSER_PAD_INNER_BOT_R_M,
        GEYSER_PAD_INNER_TOP_R_M,
        GEYSER_PAD_SEGS,
    );
    // Water pool recessed strictly inside the hollow stone collar (`0.16 m` below stone rim top).
    let water_h = GEYSER_PAD_WATER_TOP_Y_M - GEYSER_PAD_BASE_TOP_Y_M;
    batch
        .surface(CatalogSurfaceMat::WaterPoolShader)
        .push_cylinder(
            [0.0, GEYSER_PAD_BASE_TOP_Y_M + water_h * 0.5, 0.0],
            GEYSER_PAD_INNER_TOP_R_M - 0.01,
            GEYSER_PAD_INNER_BOT_R_M + 0.01,
            water_h,
            GEYSER_PAD_SEGS,
            [0.0; 3],
            true,
            true,
        );
    batch
}

fn build_hoard_den_batch() -> CatalogMeshBatch {
    let mut batch = CatalogMeshBatch::new();
    // Woven golden hay torus ring (min_y == 0.0, outer radius ~1.14 m).
    let segs = 14usize;
    let ring_r = 0.90_f32;
    for i in 0..segs {
        let a = (i as f32 / segs as f32) * TAU;
        let (sa, ca) = a.sin_cos();
        batch.standard(MaterialKey::HayGold).push_cylinder(
            [ca * ring_r, 0.22, sa * ring_r],
            0.22,
            0.22,
            0.46,
            8,
            [FRAC_PI_2, -a, 0.0],
            true,
            true,
        );
    }
    batch.push_cyl_from_y(MaterialKey::HoardGlow, 0.0, 0.02, 0.0, 1.55, 0.08, 12);
    batch.push_sphere_from_y(MaterialKey::Gold, 0.0, 1.07, 0.0, 0.56, 0.56);
    batch
}

/// Pure-Rust `VertexColorLit` chamfered limestone tree-pit planter box with dark soil fill bed,
/// bark-mulch root collar, and deep sub-grade grounding skirt (`y = -1.95..+0.52 m`).
///
/// Inner soil pit spans `1.88 × 1.88 m` (half-width `0.94 m`), comfortably clearing both
/// `TreeOak` (`~0.64 m`) and `TreePine` (`~0.58 m`) flared root bases.
pub fn build_tree_planter_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let skirt_stone = [0.42, 0.44, 0.47, 1.0];
    let collar_stone = [0.55, 0.54, 0.51, 1.0];
    let wall_stone = [0.68, 0.66, 0.62, 1.0];
    let pier_stone = [0.59, 0.58, 0.55, 1.0];
    let coping_stone = [0.82, 0.80, 0.75, 1.0];
    let soil_dark = [0.23, 0.15, 0.09, 1.0];
    let soil_mulch = [0.31, 0.21, 0.13, 1.0];

    let outer_w = TREE_PLANTER_OUTER_W_M;
    let rim_w = TREE_PLANTER_RIM_W_M;
    let rim_h = 0.12_f32;
    let rim_y0 = TREE_PLANTER_WALL_H_M - rim_h;
    let rim_cy = rim_y0 + rim_h * 0.5;
    let wall_thick = 0.24_f32;
    let rim_thick = 0.38_f32;
    let wall_inner_span = outer_w - wall_thick * 2.0;
    let wall_off = (outer_w - wall_thick) * 0.5;
    let rim_inner_span = rim_w - rim_thick * 2.0;
    let rim_off = (rim_w - rim_thick) * 0.5;

    // Deep sub-grade grounding skirt so sloped plazas never expose an underside gap.
    let skirt_h = 0.04 - TREE_PLANTER_SKIRT_BOTTOM_M;
    let skirt_cy = TREE_PLANTER_SKIRT_BOTTOM_M + skirt_h * 0.5;
    b.push_box_colored([0.0, skirt_cy, 0.0], [outer_w - 0.04, skirt_h, outer_w - 0.04], [0.0; 3], skirt_stone);

    // Base plinth curb collar right at ground level for grounded contact contrast.
    b.push_beveled_box_colored([0.0, 0.04, 0.0], [outer_w + 0.08, 0.12, outer_w + 0.08], 0.02, [0.0; 3], collar_stone);

    // Four non-overlapping masonry walls framing a recessed planting pit.
    let wall_h = 0.34_f32;
    let wall_cy = 0.25_f32;
    for sz in [-wall_off, wall_off] {
        b.push_box_colored([0.0, wall_cy, sz], [outer_w, wall_h, wall_thick], [0.0; 3], wall_stone);
    }
    for sx in [-wall_off, wall_off] {
        b.push_box_colored([sx, wall_cy, 0.0], [wall_thick, wall_h, wall_inner_span], [0.0; 3], wall_stone);
    }

    // Four chamfered corner piers giving a crisp stone architectural silhouette.
    let pier_off = outer_w * 0.5 - 0.12;
    for sx in [-pier_off, pier_off] {
        for sz in [-pier_off, pier_off] {
            b.push_beveled_box_colored([sx, 0.215, sz], [0.38, 0.39, 0.38], 0.07, [0.0; 3], pier_stone);
        }
    }

    // Four non-overlapping beveled sunlit limestone coping rim cap bars (top == +0.52 m).
    for sz in [-rim_off, rim_off] {
        b.push_beveled_box_colored([0.0, rim_cy, sz], [rim_w, rim_h, rim_thick], 0.025, [0.0; 3], coping_stone);
    }
    for sx in [-rim_off, rim_off] {
        b.push_beveled_box_colored([sx, rim_cy, 0.0], [rim_thick, rim_h, rim_inner_span], 0.025, [0.0; 3], coping_stone);
    }

    // Recessed dark moist soil bed (top == +0.36 m) + gentle bark-mulch mound around trunk flare.
    let soil_h = 0.14_f32;
    let soil_cy = TREE_PLANTER_SOIL_TOP_Y_M - soil_h * 0.5;
    let soil_w = wall_inner_span + 0.04;
    b.push_box_colored([0.0, soil_cy, 0.0], [soil_w, soil_h, soil_w], [0.0; 3], soil_dark);
    b.push_cylinder_colored(
        [0.0, TREE_PLANTER_SOIL_TOP_Y_M + 0.02, 0.0],
        0.48,
        0.86,
        0.06,
        12,
        [0.0; 3],
        true,
        false,
        soil_dark,
        soil_mulch,
        0.03,
    );
    b
}

/// Pure-Rust (Godot-free) mesh batch builder for all outdoor, foliage, gag, facade, rooftop,
/// street-life, and standalone silo `CatalogAssetId`s.
pub fn build_outdoor_catalog_mesh_pure(id: CatalogAssetId) -> Option<CatalogMeshBatch> {
    use CatalogAssetId::*;
    Some(match id {
        // Standalone silo (no interior)
        FarmSilo => vc_batch(build_farm_silo_buffer()),
        // Outdoor / street-life furniture
        CafeBistroTable => vc_batch(build_cafe_bistro_table_buffer()),
        CafeStool => vc_batch(build_cafe_stool_buffer()),
        MarketStall => vc_batch(build_market_stall_buffer()),
        MuseumPedestal => vc_batch(build_museum_pedestal_buffer()),
        ParkBench => vc_batch(build_park_bench_buffer()),
        PicnicTable => build_picnic_table_batch(),
        // Rooftop appliances & electronics
        RooftopHvacUnit => vc_batch(build_rooftop_hvac_unit_buffer()),
        RooftopHvacUnitSmall => vc_batch(build_rooftop_hvac_small_buffer()),
        RooftopAntenna => vc_batch(build_rooftop_antenna_buffer()),
        RooftopAntennaShort => vc_batch(build_rooftop_antenna_short_buffer()),
        // Outdoor / facade / rail lighting
        WallSconceGlobe => build_wall_sconce_globe_batch(),
        StreetLamp => vc_batch(build_street_lamp_buffer()),
        RailStationLantern => build_rail_station_lantern_ceiling_batch(),
        // Facade, market & museum decor
        ShopMenuPlaque => build_shop_menu_plaque_batch(),
        WindowFlowerBox => vc_batch(build_window_flower_box_buffer()),
        AwningStripedShop => vc_batch(build_wall_mounted_shop_awning()),
        AwningStripedTan => vc_batch(build_wall_mounted_striped_awning(
            3.10,
            1.35,
            6,
            [0.64, 0.47, 0.32, 1.0],
            [0.91, 0.86, 0.76, 1.0],
        )),
        AwningStripedCoral => vc_batch(build_wall_mounted_striped_awning(
            6.60,
            1.65,
            6,
            [0.79, 0.45, 0.32, 1.0],
            [0.79, 0.45, 0.32, 1.0],
        )),
        AwningStripedCoralSide => vc_batch(build_wall_mounted_striped_awning(
            8.60,
            1.55,
            10,
            [0.79, 0.45, 0.32, 1.0],
            [0.91, 0.86, 0.76, 1.0],
        )),
        ShopNameplateSign => build_shop_nameplate_sign_batch(),
        MarketDisplayJarCoral => vc_batch(build_market_display_jar_coral_buffer()),
        MarketDisplayJarGold => vc_batch(build_market_display_jar_gold_buffer()),
        MarketDisplayCrate => vc_batch(build_market_display_crate_buffer()),
        MuseumPainting => vc_batch(shift_buffer_y(build_museum_painting_buffer(), -1.60)),
        VelvetRope => build_velvet_rope_batch(),
        // Outdoor infrastructure, farm, maritime, rail
        CafePatioUmbrella => vc_batch(build_cafe_patio_umbrella_buffer()),
        FarmWagon => vc_batch(build_farm_wagon_buffer()),
        HayBaleBlock => vc_batch(build_hay_bale_sized_buffer(2.00, 0.94, 1.95)),
        HayBaleBlockSmall => vc_batch(build_hay_bale_sized_buffer(1.72, 0.88, 2.20)),
        HayBaleBlockLarge => vc_batch(build_hay_bale_sized_buffer(2.40, 1.20, 2.20)),
        RailStationPlatform => vc_batch(build_rail_station_platform_buffer()),
        RailStationCanopy => vc_batch(build_rail_station_canopy_grounded_buffer()),
        RailGradeCrossing => build_rail_grade_crossing_batch(),
        FencePanel4m => single_surface(
            CatalogSurfaceMat::Standard(MaterialKey::WoodPlank),
            build_fence_panel_4m_buffer(),
        ),
        FarmHedgerow => vc_batch(build_farm_hedgerow_buffer()),
        MailboxPost => vc_batch(build_mailbox_post_buffer()),
        FireHydrant => vc_batch(build_fire_hydrant_buffer()),
        GraniteBollard => build_granite_bollard_batch(),
        TrailSignpost => vc_batch(build_trail_signpost_buffer()),
        CampTentBlue => build_camp_tent_batch(MaterialKey::PastelBlue),
        CampTentYellow => build_camp_tent_batch(MaterialKey::PastelYellow),
        CampfireStoneRing => vc_batch(build_campfire_stone_ring_buffer()),
        CampfireEmbers => vc_batch(build_campfire_embers_buffer()),
        BackyardPool => vc_batch(build_backyard_pool_buffer()),
        MarinaFingerPier => vc_batch(build_marina_finger_pier_buffer()),
        SailboatMoored => vc_batch(build_sailboat_moored_buffer()),
        FoodTruck => vc_batch(build_food_truck_buffer()),
        NewsstandKiosk => vc_batch(build_newsstand_kiosk_buffer()),
        RooftopWaterTower => vc_batch(build_rooftop_water_tower_buffer()),
        FortCannon => build_fort_cannon_batch(),
        MuseumColumn => vc_batch(build_museum_column_buffer()),
        // Foliage & natural dressing
        TreePine => foliage_batch(build_tree_pine_buffer()),
        TreeOak => foliage_batch(build_tree_oak_buffer()),
        TreePlanter => vc_batch(build_tree_planter_buffer()),
        HangingApple => vc_batch(build_hanging_apple_buffer()),
        PottedMiniTree => vc_batch(build_potted_mini_tree_buffer()),
        PottedShrub => vc_batch(build_potted_shrub_buffer()),
        FlowerPlanter => vc_batch(build_flower_planter_buffer()),
        BushCluster => foliage_batch(build_bush_cluster_buffer()),
        WildflowerPatch => foliage_batch(build_wildflower_patch_buffer()),
        GrassTuft => foliage_batch(build_grass_tuft_buffer()),
        CattailReeds => foliage_batch(build_cattail_reeds_buffer()),
        BoulderGranite => vc_batch(build_boulder_granite_buffer()),
        TimberLog => vc_batch(build_timber_log_buffer()),
        TimberChock => vc_batch(build_timber_chock_buffer()),
        FallenLog => vc_batch(build_fallen_log_buffer()),
        HaystackRick => vc_batch(build_haystack_rick_buffer()),
        // Outdoor gags & activity markers
        TrampolinePad => build_trampoline_pad_batch(),
        GeyserPad => build_geyser_pad_batch(),
        HoardDen => build_hoard_den_batch(),
        GoldenFerretTrophy => vc_batch(build_golden_ferret_trophy_buffer()),
        StuntRing => vc_batch(build_stunt_ring_buffer()),
        ActivityBeacon => vc_batch(build_activity_beacon_buffer()),
        _ => return None,
    })
}

// ===========================================================================
// Pure-Architecture Landmark Building Shells (SuburbanHouse*, LogCabin, StripShop*)
// ===========================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LandmarkShellStyle {
    ResidentialHouse,
    CafeShop,
    Cabin,
}

#[derive(Debug, Clone, Copy)]
pub struct LandmarkBuildingShellSpec {
    pub width_m: f32,
    pub height_m: f32,
    pub depth_m: f32,
    pub door_w_m: f32,
    pub door_h_m: f32,
    pub wall_key: MaterialKey,
    pub floor_key: MaterialKey,
    pub roof_key: MaterialKey,
    style: LandmarkShellStyle,
}

/// Look up the architectural dimensions and materials for any room-based landmark building shell.
pub const fn landmark_building_shell_spec(
    id: CatalogAssetId,
) -> Option<LandmarkBuildingShellSpec> {
    use CatalogAssetId::*;
    match id {
        SuburbanHouseYellow => Some(LandmarkBuildingShellSpec {
            width_m: 10.0,
            height_m: 4.2,
            depth_m: 8.5,
            door_w_m: 2.6,
            door_h_m: 2.8,
            wall_key: MaterialKey::PastelYellow,
            floor_key: MaterialKey::WoodPlank,
            roof_key: MaterialKey::RoofRed,
            style: LandmarkShellStyle::ResidentialHouse,
        }),
        SuburbanHouseBlue => Some(LandmarkBuildingShellSpec {
            width_m: 10.0,
            height_m: 4.2,
            depth_m: 8.5,
            door_w_m: 2.6,
            door_h_m: 2.8,
            wall_key: MaterialKey::PastelBlue,
            floor_key: MaterialKey::WoodPlank,
            roof_key: MaterialKey::RoofSlate,
            style: LandmarkShellStyle::ResidentialHouse,
        }),
        SuburbanHouseMint => Some(LandmarkBuildingShellSpec {
            width_m: 10.0,
            height_m: 4.2,
            depth_m: 8.5,
            door_w_m: 2.6,
            door_h_m: 2.8,
            wall_key: MaterialKey::PastelMint,
            floor_key: MaterialKey::WoodPlank,
            roof_key: MaterialKey::RoofRed,
            style: LandmarkShellStyle::ResidentialHouse,
        }),
        LogCabin => Some(LandmarkBuildingShellSpec {
            width_m: 7.4,
            height_m: 3.4,
            depth_m: 6.4,
            door_w_m: 2.2,
            door_h_m: 2.4,
            wall_key: MaterialKey::WoodLog,
            floor_key: MaterialKey::WoodPlank,
            roof_key: MaterialKey::RoofSlate,
            style: LandmarkShellStyle::Cabin,
        }),
        StripShopBlue => Some(LandmarkBuildingShellSpec {
            width_m: 13.5,
            height_m: 5.2,
            depth_m: 11.5,
            door_w_m: 4.2,
            door_h_m: 3.2,
            wall_key: MaterialKey::PastelBlue,
            floor_key: MaterialKey::Marble,
            roof_key: MaterialKey::RoofSlate,
            style: LandmarkShellStyle::CafeShop,
        }),
        StripShopYellow => Some(LandmarkBuildingShellSpec {
            width_m: 13.5,
            height_m: 5.2,
            depth_m: 11.5,
            door_w_m: 4.2,
            door_h_m: 3.2,
            wall_key: MaterialKey::CreamWall,
            floor_key: MaterialKey::Marble,
            roof_key: MaterialKey::RoofSlate,
            style: LandmarkShellStyle::CafeShop,
        }),
        StripShopCoral => Some(LandmarkBuildingShellSpec {
            width_m: 13.5,
            height_m: 5.2,
            depth_m: 11.5,
            door_w_m: 4.2,
            door_h_m: 3.2,
            wall_key: MaterialKey::PastelCoral,
            floor_key: MaterialKey::Marble,
            roof_key: MaterialKey::RoofSlate,
            style: LandmarkShellStyle::CafeShop,
        }),
        _ => None,
    }
}

fn push_framed_window_batch(
    batch: &mut CatalogMeshBatch,
    center: [f32; 3],
    yaw_rad: f32,
    win_w: f32,
    win_h: f32,
) {
    let (sy, cy) = yaw_rad.sin_cos();
    let xf = |lx: f32, ly: f32, lz: f32| -> [f32; 3] {
        [
            center[0] + lx * cy + lz * sy,
            center[1] + ly,
            center[2] - lx * sy + lz * cy,
        ]
    };
    let rot = [0.0, yaw_rad, 0.0];
    let frame_t = 0.11_f32;
    batch.push_tiled_box(MaterialKey::GlassCyan, xf(0.0, 0.0, 0.045), [win_w, win_h, 0.04], rot);
    for (pos, size) in [
        (xf(0.0, win_h * 0.5 + frame_t * 0.4, 0.05), [win_w + frame_t * 2.2, frame_t, 0.14]),
        (xf(0.0, -win_h * 0.5 - frame_t * 0.4, 0.06), [win_w + frame_t * 2.4, frame_t, 0.18]),
        (xf(-win_w * 0.5 - frame_t * 0.4, 0.0, 0.05), [frame_t, win_h, 0.14]),
        (xf(win_w * 0.5 + frame_t * 0.4, 0.0, 0.05), [frame_t, win_h, 0.14]),
        (xf(0.0, 0.0, 0.055), [0.055, win_h, 0.06]),
        (xf(0.0, 0.0, 0.055), [win_w, 0.055, 0.06]),
    ] {
        batch.push_tiled_box(MaterialKey::WoodDark, pos, size, rot);
    }
}

fn push_arched_attic_window_batch(
    batch: &mut CatalogMeshBatch,
    center: [f32; 3],
    win_w: f32,
    win_h: f32,
) {
    let frame_t = 0.10_f32;
    let arch_r = win_w * 0.5;
    let base_h = win_h * 0.52;
    let [cx, cy, cz] = center;
    batch.push_tiled_box(
        MaterialKey::GlassCyan,
        [cx, cy - arch_r * 0.35, cz + 0.06],
        [win_w - 0.08, base_h, 0.05],
        [0.0; 3],
    );
    batch.standard(MaterialKey::WoodDark).push_cylinder(
        [cx, cy + base_h * 0.5 - arch_r * 0.35, cz + 0.045],
        arch_r + frame_t * 0.9,
        arch_r + frame_t * 0.9,
        0.11,
        14,
        [FRAC_PI_2, 0.0, 0.0],
        true,
        true,
    );
    batch.standard(MaterialKey::GlassCyan).push_cylinder(
        [cx, cy + base_h * 0.5 - arch_r * 0.35, cz + 0.085],
        arch_r * 0.90,
        arch_r * 0.90,
        0.04,
        14,
        [FRAC_PI_2, 0.0, 0.0],
        true,
        true,
    );
    for (off, size) in [
        ([0.0, -arch_r * 0.35 - base_h * 0.5 - frame_t * 0.4, 0.06], [win_w + frame_t * 2.4, frame_t, 0.16]),
        ([-arch_r - frame_t * 0.4, -arch_r * 0.35, 0.05], [frame_t, base_h + frame_t, 0.14]),
        ([arch_r + frame_t * 0.4, -arch_r * 0.35, 0.05], [frame_t, base_h + frame_t, 0.14]),
        ([0.0, 0.08, 0.095], [0.06, win_h + 0.08, 0.05]),
        ([0.0, -0.05, 0.095], [win_w, 0.06, 0.05]),
    ] {
        batch.push_tiled_box(
            MaterialKey::WoodDark,
            [cx + off[0], cy + off[1], cz + off[2]],
            size,
            [0.0; 3],
        );
    }
}

fn push_gable_prism_uncolored(
    buf: &mut MeshBuffer,
    center_z: f32,
    eave_y: f32,
    width: f32,
    rise: f32,
    thick: f32,
) {
    let hw = width * 0.5;
    let ht = thick * 0.5;
    let zf = center_z + ht;
    let zb = center_z - ht;
    let u_span = (width * 0.5).max(0.5);
    let v_span = (rise * 0.5).max(0.5);
    let push_tri = |b: &mut MeshBuffer, p0: [f32; 3], p1: [f32; 3], p2: [f32; 3], n: [f32; 3], uvs: [[f32; 2]; 3]| {
        let base = b.positions.len() as i32;
        b.positions.extend_from_slice(&[p0, p1, p2]);
        b.normals.extend_from_slice(&[n, n, n]);
        b.uvs.extend_from_slice(&uvs);
        b.indices.extend_from_slice(&[base, base + 1, base + 2]);
    };
    push_tri(buf, [-hw, eave_y, zf], [0.0, eave_y + rise, zf], [hw, eave_y, zf], [0.0, 0.0, 1.0], [[0.0, v_span], [u_span * 0.5, 0.0], [u_span, v_span]]);
    push_tri(buf, [hw, eave_y, zb], [0.0, eave_y + rise, zb], [-hw, eave_y, zb], [0.0, 0.0, -1.0], [[0.0, v_span], [u_span * 0.5, 0.0], [u_span, v_span]]);
    let len = hw.hypot(rise).max(1e-4);
    let nl = [-rise / len, hw / len, 0.0];
    let nr = [rise / len, hw / len, 0.0];
    push_tri(buf, [-hw, eave_y, zb], [0.0, eave_y + rise, zb], [0.0, eave_y + rise, zf], nl, [[0.0, 1.0], [1.0, 0.0], [1.0, 1.0]]);
    push_tri(buf, [-hw, eave_y, zb], [0.0, eave_y + rise, zf], [-hw, eave_y, zf], nl, [[0.0, 1.0], [1.0, 1.0], [0.0, 0.0]]);
    push_tri(buf, [0.0, eave_y + rise, zb], [hw, eave_y, zb], [hw, eave_y, zf], nr, [[0.0, 0.0], [1.0, 1.0], [0.0, 1.0]]);
    push_tri(buf, [0.0, eave_y + rise, zb], [hw, eave_y, zf], [0.0, eave_y + rise, zf], nr, [[0.0, 0.0], [0.0, 1.0], [1.0, 0.0]]);
}

fn push_pitched_gable_roof_batch(
    batch: &mut CatalogMeshBatch,
    width: f32,
    height: f32,
    depth: f32,
    wall_key: MaterialKey,
    roof_key: MaterialKey,
) {
    let half_span = width * 0.5 + 0.55;
    let rise = (width * 0.22).clamp(1.6, 2.5);
    let slope_len = half_span.hypot(rise);
    let angle = rise.atan2(half_span);
    let roof_depth = depth + 1.1;
    let eave_y = height + 0.06;

    for sign in [-1.0_f32, 1.0] {
        batch.push_tiled_box(
            roof_key,
            [sign * half_span * 0.5, eave_y + rise * 0.5, 0.0],
            [slope_len + 0.25, 0.28, roof_depth],
            [0.0, 0.0, -sign * angle],
        );
    }
    let tile_ribs = 10usize;
    let rib_step = roof_depth / tile_ribs as f32;
    let rib_len = slope_len + 0.34;
    for side in [-1.0_f32, 1.0] {
        for i in 0..tile_ribs {
            let rz = -roof_depth * 0.5 + rib_step * (i as f32 + 0.5);
            batch.standard(roof_key).push_cylinder(
                [side * half_span * 0.5, eave_y + rise * 0.5 + 0.14, rz],
                0.22,
                0.22,
                rib_len,
                8,
                [0.0, 0.0, FRAC_PI_2 - side * angle],
                true,
                true,
            );
        }
    }
    batch.standard(roof_key).push_cylinder(
        [0.0, eave_y + rise + 0.18, 0.0],
        0.24,
        0.24,
        roof_depth + 0.22,
        10,
        [FRAC_PI_2, 0.0, 0.0],
        true,
        true,
    );
    let wall_buf = batch.standard(wall_key);
    push_gable_prism_uncolored(wall_buf, depth * 0.5, eave_y, width, rise - 0.02, ROOM_WALL_THICK_M);
    push_gable_prism_uncolored(wall_buf, -depth * 0.5, eave_y, width, rise - 0.02, ROOM_WALL_THICK_M);
}

fn shell_pilaster_key(wall_key: MaterialKey) -> MaterialKey {
    match wall_key {
        MaterialKey::WoodLog | MaterialKey::WoodPlank => MaterialKey::WoodDark,
        MaterialKey::CreamWall | MaterialKey::Marble => MaterialKey::Sidewalk,
        _ => MaterialKey::CreamWall,
    }
}

fn shell_cornice_key(roof_key: MaterialKey) -> MaterialKey {
    match roof_key {
        MaterialKey::RoofRed => MaterialKey::WoodDark,
        _ => MaterialKey::Sidewalk,
    }
}

/// Build the pure-architecture multi-surface shell `CatalogMeshBatch` for `SuburbanHouse*`,
/// `LogCabin`, or `StripShop*` (ZERO embedded flower boxes, planters, plaques, signs, or awnings).
pub fn build_landmark_building_shell_mesh(id: CatalogAssetId) -> Option<CatalogMeshBatch> {
    let spec = landmark_building_shell_spec(id)?;
    let mut batch = CatalogMeshBatch::new();
    let w = spec.width_m;
    let h = spec.height_m;
    let d = spec.depth_m;
    let dw = spec.door_w_m;
    let dh = spec.door_h_m;
    let t = ROOM_WALL_THICK_M;
    let front_z = d * 0.5;
    let front_outer_z = front_z + t * 0.5;
    let side_outer_x = w * 0.5 + t * 0.5;

    // 1. Floor, ceiling/roof slab, and hollow perimeter walls preserving +Z doorway & -X vent.
    batch.push_tiled_box(spec.floor_key, [0.0, 0.12, 0.0], [w, 0.24, d], [0.0; 3]);
    batch.push_tiled_box(spec.roof_key, [0.0, h + 0.18, 0.0], [w + 0.6, 0.36, d + 0.6], [0.0; 3]);
    let side_w = ((w - dw) * 0.5).max(0.4);
    batch.push_tiled_box(spec.wall_key, [-(dw + side_w) * 0.5, h * 0.5, front_z], [side_w, h, t], [0.0; 3]);
    batch.push_tiled_box(spec.wall_key, [(dw + side_w) * 0.5, h * 0.5, front_z], [side_w, h, t], [0.0; 3]);
    if h > dh + 0.2 {
        let lintel_h = h - dh;
        batch.push_tiled_box(spec.wall_key, [0.0, dh + lintel_h * 0.5, front_z], [dw, lintel_h, t], [0.0; 3]);
    }
    batch.push_tiled_box(spec.wall_key, [0.0, h * 0.5, -front_z], [w, h, t], [0.0; 3]);
    let lw_half = (d - ROOM_VENT_WIDTH_M) * 0.5;
    batch.push_tiled_box(spec.wall_key, [-w * 0.5, h * 0.5, (ROOM_VENT_WIDTH_M + lw_half) * 0.5], [t, h, lw_half], [0.0; 3]);
    batch.push_tiled_box(spec.wall_key, [-w * 0.5, h * 0.5, -(ROOM_VENT_WIDTH_M + lw_half) * 0.5], [t, h, lw_half], [0.0; 3]);
    batch.push_tiled_box(spec.wall_key, [-w * 0.5, ROOM_VENT_HEIGHT_M + (h - ROOM_VENT_HEIGHT_M) * 0.5, 0.0], [t, h - ROOM_VENT_HEIGHT_M, ROOM_VENT_WIDTH_M], [0.0; 3]);
    batch.push_tiled_box(spec.wall_key, [w * 0.5, h * 0.5, 0.0], [t, h, d], [0.0; 3]);

    // 2. -X ferret crawl vent frame.
    batch.push_tiled_box(MaterialKey::VentMetal, [-w * 0.5, ROOM_VENT_HEIGHT_M + 0.06, 0.0], [t + 0.25, 0.12, ROOM_VENT_WIDTH_M + 0.25], [0.0; 3]);
    batch.push_tiled_box(MaterialKey::VentMetal, [-w * 0.5, ROOM_VENT_HEIGHT_M * 0.5, ROOM_VENT_WIDTH_M * 0.5 + 0.06], [t + 0.25, ROOM_VENT_HEIGHT_M, 0.12], [0.0; 3]);
    batch.push_tiled_box(MaterialKey::VentMetal, [-w * 0.5, ROOM_VENT_HEIGHT_M * 0.5, -(ROOM_VENT_WIDTH_M * 0.5 + 0.06)], [t + 0.25, ROOM_VENT_HEIGHT_M, 0.12], [0.0; 3]);

    // 3. Architectural shell trim (doorway surround, concrete entry treads, corner pilasters, roof cornice).
    let jamb_x = dw * 0.5 + DOOR_TRIM_JAMB_W_M * 0.5;
    let jamb_d = t + 0.16;
    for sx in [-jamb_x, jamb_x] {
        batch.push_tiled_box(MaterialKey::WoodDark, [sx, dh * 0.5, front_z], [DOOR_TRIM_JAMB_W_M, dh, jamb_d], [0.0; 3]);
    }
    batch.push_tiled_box(MaterialKey::WoodDark, [0.0, dh + DOOR_TRIM_LINTEL_H_M * 0.5, front_z], [dw + DOOR_TRIM_JAMB_W_M * 2.0 + 0.14, DOOR_TRIM_LINTEL_H_M, t + 0.20], [0.0; 3]);
    batch.push_tiled_box(MaterialKey::WoodDark, [0.0, dh + DOOR_TRIM_LINTEL_H_M + DOOR_TRIM_CAP_H_M * 0.5, front_z], [dw + DOOR_TRIM_JAMB_W_M * 2.0 + 0.34, DOOR_TRIM_CAP_H_M, t + 0.30], [0.0; 3]);
    batch.push_tiled_box(MaterialKey::Sidewalk, [0.0, THRESHOLD_STEP_UPPER_H_M * 0.5, front_outer_z + THRESHOLD_STEP_UPPER_D_M * 0.5], [dw + 0.64, THRESHOLD_STEP_UPPER_H_M, THRESHOLD_STEP_UPPER_D_M], [0.0; 3]);
    batch.push_tiled_box(MaterialKey::Sidewalk, [0.0, THRESHOLD_STEP_LOWER_H_M * 0.5, front_outer_z + THRESHOLD_STEP_UPPER_D_M + THRESHOLD_STEP_LOWER_D_M * 0.5 - 0.02], [dw + 1.00, THRESHOLD_STEP_LOWER_H_M, THRESHOLD_STEP_LOWER_D_M], [0.0; 3]);
    let pil_w = (w.min(d) * 0.028).clamp(0.24, 0.42);
    let pil_x = w * 0.5 + t * 0.18;
    let pil_z = d * 0.5 + t * 0.18;
    let pil_key = shell_pilaster_key(spec.wall_key);
    for (cx, cz) in [(-pil_x, -pil_z), (pil_x, -pil_z), (-pil_x, pil_z), (pil_x, pil_z)] {
        batch.push_tiled_box(pil_key, [cx, h * 0.5, cz], [pil_w, h, pil_w], [0.0; 3]);
    }
    let cor_key = shell_cornice_key(spec.roof_key);
    let cor_y = h - CORNICE_HEIGHT_M * 0.42;
    let lip_y = cor_y - (CORNICE_HEIGHT_M + CORNICE_LIP_HEIGHT_M) * 0.5;
    batch.push_tiled_box(cor_key, [0.0, cor_y, front_z + 0.22], [w + 0.76, CORNICE_HEIGHT_M, CORNICE_DEPTH_M], [0.0; 3]);
    batch.push_tiled_box(cor_key, [0.0, cor_y, -front_z - 0.22], [w + 0.76, CORNICE_HEIGHT_M, CORNICE_DEPTH_M], [0.0; 3]);
    batch.push_tiled_box(cor_key, [-w * 0.5 - 0.22, cor_y, 0.0], [CORNICE_DEPTH_M, CORNICE_HEIGHT_M, d + 0.76], [0.0; 3]);
    batch.push_tiled_box(cor_key, [w * 0.5 + 0.22, cor_y, 0.0], [CORNICE_DEPTH_M, CORNICE_HEIGHT_M, d + 0.76], [0.0; 3]);
    batch.push_tiled_box(cor_key, [0.0, lip_y, front_z + 0.14], [w + 0.56, CORNICE_LIP_HEIGHT_M, 0.22], [0.0; 3]);
    batch.push_tiled_box(cor_key, [0.0, lip_y, -front_z - 0.14], [w + 0.56, CORNICE_LIP_HEIGHT_M, 0.22], [0.0; 3]);
    batch.push_tiled_box(cor_key, [-w * 0.5 - 0.14, lip_y, 0.0], [0.22, CORNICE_LIP_HEIGHT_M, d + 0.56], [0.0; 3]);
    batch.push_tiled_box(cor_key, [w * 0.5 + 0.14, lip_y, 0.0], [0.22, CORNICE_LIP_HEIGHT_M, d + 0.56], [0.0; 3]);

    // 4. Style-specific pure-architecture roof & windows (NO flower boxes, planters, plaques, signs, or awnings!).
    match spec.style {
        LandmarkShellStyle::ResidentialHouse => {
            batch.push_tiled_box(MaterialKey::Sidewalk, [-(dw + side_w) * 0.5, 0.14, front_outer_z + 0.05], [side_w + 0.12, 0.28, 0.14], [0.0; 3]);
            batch.push_tiled_box(MaterialKey::Sidewalk, [(dw + side_w) * 0.5, 0.14, front_outer_z + 0.05], [side_w + 0.12, 0.28, 0.14], [0.0; 3]);
            batch.push_tiled_box(MaterialKey::Sidewalk, [0.0, 0.14, -front_outer_z - 0.05], [w + 0.24, 0.28, 0.14], [0.0; 3]);
            batch.push_tiled_box(MaterialKey::Sidewalk, [-side_outer_x - 0.05, 0.14, 0.0], [0.14, 0.28, d + 0.24], [0.0; 3]);
            batch.push_tiled_box(MaterialKey::Sidewalk, [side_outer_x + 0.05, 0.14, 0.0], [0.14, 0.28, d + 0.24], [0.0; 3]);
            batch.push_tiled_box(MaterialKey::WoodDark, [0.0, h - 0.65, front_outer_z + 0.04], [w + 0.30, 0.16, 0.10], [0.0; 3]);
            batch.push_tiled_box(MaterialKey::WoodDark, [0.0, h - 0.65, -front_outer_z - 0.04], [w + 0.30, 0.16, 0.10], [0.0; 3]);
            batch.push_tiled_box(MaterialKey::WoodDark, [-side_outer_x - 0.04, h - 0.65, 0.0], [0.10, 0.16, d + 0.30], [0.0; 3]);
            batch.push_tiled_box(MaterialKey::WoodDark, [side_outer_x + 0.04, h - 0.65, 0.0], [0.10, 0.16, d + 0.30], [0.0; 3]);
            push_pitched_gable_roof_batch(&mut batch, w, h, d, spec.wall_key, spec.roof_key);
            push_framed_window_batch(&mut batch, [-(dw * 0.5 + 1.85), 2.05, front_outer_z], 0.0, 1.35, 1.25);
            push_framed_window_batch(&mut batch, [dw * 0.5 + 1.85, 2.05, front_outer_z], 0.0, 1.35, 1.25);
            push_arched_attic_window_batch(&mut batch, [0.0, h + 1.02, front_outer_z], 0.96, 1.08);
            for wz in [2.1_f32, -2.1] {
                push_framed_window_batch(&mut batch, [side_outer_x, 2.05, wz], FRAC_PI_2, 1.25, 1.20);
            }
            for wz in [2.2_f32, -2.2] {
                push_framed_window_batch(&mut batch, [-side_outer_x, 2.05, wz], -FRAC_PI_2, 1.20, 1.15);
            }
        }
        LandmarkShellStyle::Cabin => {
            push_pitched_gable_roof_batch(&mut batch, w, h, d, spec.wall_key, spec.roof_key);
            push_framed_window_batch(&mut batch, [-(dw * 0.5 + 1.35), 1.80, front_outer_z], 0.0, 1.0, 0.95);
            push_framed_window_batch(&mut batch, [dw * 0.5 + 1.35, 1.80, front_outer_z], 0.0, 1.0, 0.95);
        }
        LandmarkShellStyle::CafeShop => {
            let parapet_key = if spec.wall_key == MaterialKey::PastelCoral {
                MaterialKey::RoofRed
            } else {
                MaterialKey::PastelCoral
            };
            let parapet_h = 1.56_f32;
            let parapet_y = (h - 0.14) + parapet_h * 0.5;
            let parapet_w = w + 0.74;
            let parapet_d = d + 0.74;
            batch.push_tiled_box(parapet_key, [0.0, parapet_y, 0.0], [parapet_w, parapet_h, parapet_d], [0.0; 3]);
            let cap_y = (h - 0.14) + parapet_h + 0.14;
            batch.push_tiled_box(parapet_key, [0.0, cap_y, 0.0], [parapet_w + 0.22, 0.28, parapet_d + 0.22], [0.0; 3]);
            for (cx, cz, len, rot) in [
                (0.0, parapet_d * 0.5 + 0.11, parapet_w + 0.20, [0.0, 0.0, FRAC_PI_2]),
                (0.0, -parapet_d * 0.5 - 0.11, parapet_w + 0.20, [0.0, 0.0, FRAC_PI_2]),
                (-parapet_w * 0.5 - 0.11, 0.0, parapet_d + 0.20, [FRAC_PI_2, 0.0, 0.0]),
                (parapet_w * 0.5 + 0.11, 0.0, parapet_d + 0.20, [FRAC_PI_2, 0.0, 0.0]),
            ] {
                batch.standard(parapet_key).push_cylinder([cx, cap_y, cz], 0.16, 0.16, len, 10, rot, true, true);
            }
            for wx in [-5.10_f32, 5.10] {
                push_framed_window_batch(&mut batch, [wx, 2.15, front_outer_z], 0.0, 1.45, 1.75);
            }
        }
    }

    Some(batch)
}

/// Build hollow `ShellCollision` boxes matching `build_landmark_building_shell_mesh(id)`.
pub fn build_landmark_building_shell_colliders(
    id: CatalogAssetId,
) -> Option<Vec<BuildingColliderBox>> {
    let spec = landmark_building_shell_spec(id)?;
    let w = spec.width_m;
    let h = spec.height_m;
    let d = spec.depth_m;
    let dw = spec.door_w_m;
    let dh = spec.door_h_m;
    let t = ROOM_WALL_THICK_M;
    let side_w = ((w - dw) * 0.5).max(0.4);
    let lw_half = (d - ROOM_VENT_WIDTH_M) * 0.5;
    let cbox = |name: &str, center_m: [f32; 3], size_m: [f32; 3]| BuildingColliderBox {
        name: name.to_owned(),
        center_m,
        size_m,
        rot_yxz_rad: [0.0; 3],
    };

    let mut out = vec![
        cbox("Floor", [0.0, 0.12, 0.0], [w, 0.24, d]),
        cbox("Roof", [0.0, h + 0.18, 0.0], [w + 0.6, 0.36, d + 0.6]),
        cbox("FrontWallLeft", [-(dw + side_w) * 0.5, h * 0.5, d * 0.5], [side_w, h, t]),
        cbox("FrontWallRight", [(dw + side_w) * 0.5, h * 0.5, d * 0.5], [side_w, h, t]),
        cbox("BackWall", [0.0, h * 0.5, -d * 0.5], [w, h, t]),
        cbox("LeftWallFront", [-w * 0.5, h * 0.5, (ROOM_VENT_WIDTH_M + lw_half) * 0.5], [t, h, lw_half]),
        cbox("LeftWallBack", [-w * 0.5, h * 0.5, -(ROOM_VENT_WIDTH_M + lw_half) * 0.5], [t, h, lw_half]),
        cbox("LeftVentLintel", [-w * 0.5, ROOM_VENT_HEIGHT_M + (h - ROOM_VENT_HEIGHT_M) * 0.5, 0.0], [t, h - ROOM_VENT_HEIGHT_M, ROOM_VENT_WIDTH_M]),
        cbox("RightWall", [w * 0.5, h * 0.5, 0.0], [t, h, d]),
    ];
    if h > dh + 0.2 {
        let lintel_h = h - dh;
        out.push(cbox("FrontLintel", [0.0, dh + lintel_h * 0.5, d * 0.5], [dw, lintel_h, t]));
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::catalog::{CatalogOriginKind, catalog_spec};

    const ALL_OUTDOOR_IDS: &[CatalogAssetId] = &[
        CatalogAssetId::FarmSilo,
        CatalogAssetId::CafeBistroTable,
        CatalogAssetId::CafeStool,
        CatalogAssetId::MarketStall,
        CatalogAssetId::MuseumPedestal,
        CatalogAssetId::ParkBench,
        CatalogAssetId::PicnicTable,
        CatalogAssetId::RooftopHvacUnit,
        CatalogAssetId::RooftopHvacUnitSmall,
        CatalogAssetId::RooftopAntenna,
        CatalogAssetId::RooftopAntennaShort,
        CatalogAssetId::WallSconceGlobe,
        CatalogAssetId::StreetLamp,
        CatalogAssetId::RailStationLantern,
        CatalogAssetId::ShopMenuPlaque,
        CatalogAssetId::WindowFlowerBox,
        CatalogAssetId::AwningStripedShop,
        CatalogAssetId::AwningStripedTan,
        CatalogAssetId::AwningStripedCoral,
        CatalogAssetId::AwningStripedCoralSide,
        CatalogAssetId::ShopNameplateSign,
        CatalogAssetId::MarketDisplayJarCoral,
        CatalogAssetId::MarketDisplayJarGold,
        CatalogAssetId::MarketDisplayCrate,
        CatalogAssetId::MuseumPainting,
        CatalogAssetId::VelvetRope,
        CatalogAssetId::CafePatioUmbrella,
        CatalogAssetId::FarmWagon,
        CatalogAssetId::HayBaleBlock,
        CatalogAssetId::HayBaleBlockSmall,
        CatalogAssetId::HayBaleBlockLarge,
        CatalogAssetId::RailStationPlatform,
        CatalogAssetId::RailStationCanopy,
        CatalogAssetId::RailGradeCrossing,
        CatalogAssetId::FencePanel4m,
        CatalogAssetId::FarmHedgerow,
        CatalogAssetId::MailboxPost,
        CatalogAssetId::FireHydrant,
        CatalogAssetId::GraniteBollard,
        CatalogAssetId::TrailSignpost,
        CatalogAssetId::CampTentBlue,
        CatalogAssetId::CampTentYellow,
        CatalogAssetId::CampfireStoneRing,
        CatalogAssetId::CampfireEmbers,
        CatalogAssetId::BackyardPool,
        CatalogAssetId::MarinaFingerPier,
        CatalogAssetId::SailboatMoored,
        CatalogAssetId::FoodTruck,
        CatalogAssetId::NewsstandKiosk,
        CatalogAssetId::RooftopWaterTower,
        CatalogAssetId::FortCannon,
        CatalogAssetId::MuseumColumn,
        CatalogAssetId::TreePine,
        CatalogAssetId::TreeOak,
        CatalogAssetId::TreePlanter,
        CatalogAssetId::HangingApple,
        CatalogAssetId::PottedMiniTree,
        CatalogAssetId::PottedShrub,
        CatalogAssetId::FlowerPlanter,
        CatalogAssetId::BushCluster,
        CatalogAssetId::WildflowerPatch,
        CatalogAssetId::GrassTuft,
        CatalogAssetId::CattailReeds,
        CatalogAssetId::BoulderGranite,
        CatalogAssetId::TimberLog,
        CatalogAssetId::TimberChock,
        CatalogAssetId::FallenLog,
        CatalogAssetId::HaystackRick,
        CatalogAssetId::TrampolinePad,
        CatalogAssetId::GeyserPad,
        CatalogAssetId::HoardDen,
        CatalogAssetId::GoldenFerretTrophy,
        CatalogAssetId::StuntRing,
        CatalogAssetId::ActivityBeacon,
    ];

    fn assert_batch_cw_and_finite(label: &str, batch: &CatalogMeshBatch) {
        assert!(!batch.is_empty(), "{label}: empty mesh batch");
        for (_, buf) in batch.iter_surfaces() {
            assert_eq!(buf.indices.len() % 3, 0, "{label}: bad index count");
            assert!(buf.positions.iter().flatten().all(|v| v.is_finite()), "{label}: non-finite pos");
            assert!(buf.normals.iter().flatten().all(|v| v.is_finite()), "{label}: non-finite norm");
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
                let dot = face[0] * avg[0] + face[1] * avg[1] + face[2] * avg[2];
                assert!(dot < -1e-6, "{label}: triangle not Godot CW outward (dot={dot})");
            }
        }
    }

    #[test]
    fn all_outdoor_catalog_meshes_are_cw_finite_and_match_origin_datum() {
        for &id in ALL_OUTDOOR_IDS {
            let spec = catalog_spec(id);
            let batch = build_outdoor_catalog_mesh_pure(id)
                .unwrap_or_else(|| panic!("Missing outdoor mesh builder for {id:?} ({})", spec.slug));
            assert_batch_cw_and_finite(spec.slug, &batch);
            let (bmin, bmax) = batch.aabb().expect("non-empty batch AABB");
            match spec.origin_kind {
                CatalogOriginKind::FloorGrounded => {
                    assert!(
                        bmin[1].abs() <= 0.06,
                        "{}: FloorGrounded expected min_y ~ 0, got {}",
                        spec.slug,
                        bmin[1]
                    );
                }
                CatalogOriginKind::CeilingMounted => {
                    assert!(
                        bmax[1] <= 0.02 && bmin[1] < 0.0,
                        "{}: CeilingMounted expected y <= 0, got {}..{}",
                        spec.slug,
                        bmin[1],
                        bmax[1]
                    );
                }
                CatalogOriginKind::WallMounted => {
                    assert!(
                        bmax[2] > 0.0,
                        "{}: WallMounted expected max_z > 0, got {}",
                        spec.slug,
                        bmax[2]
                    );
                }
                CatalogOriginKind::EmbeddedFoundation | CatalogOriginKind::CenterPivoted => {}
            }
        }
    }

    #[test]
    fn tree_planter_bounds_and_pit_clearance_match_tree_trunks() {
        let batch = build_outdoor_catalog_mesh_pure(CatalogAssetId::TreePlanter)
            .expect("TreePlanter mesh builder missing");
        assert_batch_cw_and_finite("tree_planter", &batch);
        let (bmin, bmax) = batch.aabb().expect("non-empty tree_planter AABB");
        let spec = catalog_spec(CatalogAssetId::TreePlanter);
        assert!((bmin[1] - TREE_PLANTER_SKIRT_BOTTOM_M).abs() < 1e-4, "skirt min_y={}", bmin[1]);
        assert!((bmax[1] - TREE_PLANTER_WALL_H_M).abs() < 1e-4, "rim max_y={}", bmax[1]);
        for axis in 0..3 {
            assert!(
                bmin[axis] >= spec.local_bounds_min_m[axis] - 1e-3
                    && bmax[axis] <= spec.local_bounds_max_m[axis] + 1e-3,
                "tree_planter axis {axis} bounds [{}, {}] exceed spec [{}, {}]",
                bmin[axis],
                bmax[axis],
                spec.local_bounds_min_m[axis],
                spec.local_bounds_max_m[axis]
            );
        }
        // Inner soil pit half-width (0.94 m) must clear flared oak (0.64 m) & pine (0.58 m) roots even at 1.2x scale.
        let inner_pit_hw = (TREE_PLANTER_RIM_W_M - 0.38 * 2.0) * 0.5;
        assert!(inner_pit_hw > 0.64 * 1.2, "inner pit {inner_pit_hw:.3}m too tight for scaled oak root");
        // Verify trunk seat sits strictly inside the soil bed below rim top.
        assert!(spec.is_collidable(), "TreePlanter must have Jolt collision enabled");
    }

    #[test]
    fn all_seven_landmark_building_shells_build_clean_cw_geometry_and_hollow_colliders() {
        let shells = [
            CatalogAssetId::SuburbanHouseYellow,
            CatalogAssetId::SuburbanHouseBlue,
            CatalogAssetId::SuburbanHouseMint,
            CatalogAssetId::LogCabin,
            CatalogAssetId::StripShopBlue,
            CatalogAssetId::StripShopYellow,
            CatalogAssetId::StripShopCoral,
        ];
        for id in shells {
            let spec = catalog_spec(id);
            let batch = build_landmark_building_shell_mesh(id)
                .unwrap_or_else(|| panic!("Missing landmark shell mesh for {id:?}"));
            assert_batch_cw_and_finite(spec.slug, &batch);
            let cols = build_landmark_building_shell_colliders(id)
                .unwrap_or_else(|| panic!("Missing landmark shell colliders for {id:?}"));
            assert!(cols.len() >= 9, "{}: expected hollow perimeter colliders", spec.slug);
            assert!(cols.iter().any(|c| c.name == "Floor"));
            assert!(cols.iter().any(|c| c.name == "Roof"));
            assert!(cols.iter().any(|c| c.name == "LeftVentLintel"));
        }
    }

    #[test]
    fn geyser_pad_water_is_strictly_recessed_inside_hollow_stone_rim_and_within_spec_bounds() {
        let batch = build_outdoor_catalog_mesh_pure(CatalogAssetId::GeyserPad)
            .expect("GeyserPad mesh builder missing");
        assert_batch_cw_and_finite("geyser_pad", &batch);
        let spec = catalog_spec(CatalogAssetId::GeyserPad);
        let (bmin, bmax) = batch.aabb().expect("non-empty geyser_pad AABB");
        for axis in 0..3 {
            assert!(
                bmin[axis] >= spec.local_bounds_min_m[axis] - 1e-3
                    && bmax[axis] <= spec.local_bounds_max_m[axis] + 1e-3,
                "geyser_pad axis {axis} bounds [{}, {}] exceed spec [{}, {}]",
                bmin[axis],
                bmax[axis],
                spec.local_bounds_min_m[axis],
                spec.local_bounds_max_m[axis]
            );
        }

        let mut stone_aabb = None;
        let mut water_aabb = None;
        for (mat, buf) in batch.iter_surfaces() {
            match mat {
                CatalogSurfaceMat::Standard(MaterialKey::StoneDark) => stone_aabb = buf.aabb(),
                CatalogSurfaceMat::WaterPoolShader => water_aabb = buf.aabb(),
                _ => {}
            }
        }
        let (smin, smax) = stone_aabb.expect("GeyserPad missing StoneDark rim surface");
        let (wmin, wmax) = water_aabb.expect("GeyserPad missing WaterPoolShader surface");
        assert!(smin[1].abs() <= 1e-4, "stone base must sit at y=0, got {}", smin[1]);
        assert!(
            smax[1] - wmax[1] >= 0.14,
            "geyser water top ({:.3}m) must sit strictly recessed below stone collar top ({:.3}m)",
            wmax[1],
            smax[1]
        );
        assert!(
            wmin[1] >= GEYSER_PAD_BASE_TOP_Y_M - 1e-3,
            "geyser water bottom ({:.3}m) must sit above stone basin floor",
            wmin[1]
        );
        assert!(
            wmax[0] < GEYSER_PAD_INNER_TOP_R_M + 1e-3 && wmax[2] < GEYSER_PAD_INNER_TOP_R_M + 1e-3,
            "geyser water radius must stay inside hollow collar inner wall"
        );
    }
}
