//! Pure-Rust low-poly procedural mesh builders for story Shinies, clue keepsakes, hoard den
//! progression clusters, Order/Madness overlay props, and PA loudspeaker markers, plus thin
//! Godot visual node assemblers reusing `MeshCache` primitives and `MaterialPalette`.
//!
//! Mesh invariant: every `build_*_buffer()` returns a CW-wound, vertex-colored `MeshBuffer`
//! grounded at `min_y == 0.0` (except `build_hoard_treehouse_scrap_buffer(0)`, which returns
//! an empty buffer). Zero `StandardMaterial3D::new_gd()` calls exist in this module.

use crate::game::story::ShinyKind;
use crate::world::builders::{PropKind, mat_ref};
use crate::world::materials::{MaterialKey, MaterialPalette};
use crate::world::mesh_batch::MeshBuffer;
use crate::world::mesh_cache::MeshCache;
use crate::world::story_decals::make_story_photo_material;
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::{ArrayMesh, Material, MeshInstance3D, Node3D, QuadMesh};
use godot::prelude::*;
use std::f32::consts::FRAC_PI_2;

const STORY_PROP_VIS_RANGE_M: f32 = 85.0;
const STORY_PA_MARKER_VIS_RANGE_M: f32 = 120.0;

fn ground_buffer_to_zero(buf: &mut MeshBuffer) {
    let Some((min, _)) = buf.aabb() else {
        return;
    };
    let dy = -min[1];
    for p in &mut buf.positions {
        p[1] += dy;
    }
}

/// Pure-Rust `VertexColorLit` bent rusty soup ladle Shiny (`min_y == 0.0`).
pub fn build_story_rusty_ladle_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let rust = [0.54, 0.27, 0.14, 1.0];
    let rust_dark = [0.36, 0.18, 0.10, 1.0];
    let handle_tip = [0.68, 0.38, 0.20, 1.0];
    // Ladle bowl seated near ground, angled handle rising upward.
    b.push_cylinder_colored([0.0, 0.08, 0.16], 0.15, 0.10, 0.12, 8, [0.0; 3], true, true, rust_dark, rust, 0.0);
    b.push_box_colored([0.0, 0.24, -0.06], [0.05, 0.04, 0.56], [-0.55, 0.0, 0.0], rust);
    b.push_box_colored([0.0, 0.42, -0.28], [0.08, 0.04, 0.12], [-0.15, 0.0, 0.0], handle_tip);
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` chipped porcelain teacup with saucer (`min_y == 0.0`).
pub fn build_story_cracked_teacup_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let porcelain = [0.92, 0.89, 0.83, 1.0];
    let rim_gold = [0.88, 0.72, 0.26, 1.0];
    let tea = [0.52, 0.28, 0.12, 1.0];
    let crack = [0.28, 0.24, 0.22, 1.0];
    b.push_cylinder_colored([0.0, 0.025, 0.0], 0.22, 0.16, 0.04, 10, [0.0; 3], true, true, porcelain, porcelain, 0.0);
    b.push_cylinder_colored([0.0, 0.13, 0.0], 0.14, 0.10, 0.18, 10, [0.0; 3], true, true, porcelain, porcelain, 0.0);
    b.push_cylinder_colored([0.0, 0.215, 0.0], 0.145, 0.14, 0.02, 10, [0.0; 3], true, true, rim_gold, rim_gold, 0.0);
    b.push_cylinder_colored([0.0, 0.205, 0.0], 0.115, 0.11, 0.015, 8, [0.0; 3], true, true, tea, tea, 0.0);
    // Ear handle & hairline crack seam.
    b.push_box_colored([0.16, 0.13, 0.0], [0.08, 0.11, 0.035], [0.0; 3], porcelain);
    b.push_box_colored([-0.03, 0.14, 0.125], [0.018, 0.11, 0.018], [0.0, 0.0, 0.34], crack);
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` wooden-framed creased childhood photograph (`min_y == 0.0`).
pub fn build_story_old_photo_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let frame_wood = [0.46, 0.30, 0.18, 1.0];
    let photo_sepia = [0.84, 0.74, 0.56, 1.0];
    let mat_cream = [0.92, 0.88, 0.78, 1.0];
    let stand = [0.34, 0.22, 0.14, 1.0];
    b.push_box_colored([0.0, 0.22, 0.0], [0.48, 0.42, 0.05], [-0.14, 0.0, 0.0], frame_wood);
    b.push_box_colored([0.0, 0.22, 0.025], [0.40, 0.34, 0.015], [-0.14, 0.0, 0.0], mat_cream);
    b.push_box_colored([0.0, 0.22, 0.032], [0.34, 0.28, 0.010], [-0.14, 0.0, 0.0], photo_sepia);
    b.push_box_colored([0.0, 0.12, -0.10], [0.10, 0.26, 0.035], [0.42, 0.0, 0.0], stand);
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` crooked glowing kid's trophy Shiny (`min_y == 0.0`).
pub fn build_story_glowing_trophy_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let plinth = [0.34, 0.22, 0.14, 1.0];
    let plaque = [0.92, 0.76, 0.28, 1.0];
    let gold = [1.0, 0.84, 0.26, 1.0];
    let gold_hi = [1.0, 0.94, 0.58, 1.0];
    b.push_box_colored([0.0, 0.06, 0.0], [0.34, 0.12, 0.34], [0.0; 3], plinth);
    b.push_box_colored([0.0, 0.06, 0.175], [0.22, 0.07, 0.02], [0.0; 3], plaque);
    b.push_cylinder_colored([0.0, 0.22, 0.0], 0.07, 0.10, 0.20, 8, [0.0; 3], true, true, gold, gold_hi, 0.0);
    b.push_cylinder_colored([0.0, 0.44, 0.0], 0.18, 0.08, 0.26, 10, [0.0, 0.0, 0.05], true, true, gold, gold_hi, 0.0);
    b.push_box_colored([-0.20, 0.45, 0.0], [0.10, 0.14, 0.035], [0.0, 0.0, 0.18], gold);
    b.push_box_colored([0.20, 0.45, 0.0], [0.10, 0.14, 0.035], [0.0, 0.0, -0.18], gold);
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` roll of chipped gold star clue stickers (`min_y == 0.0`).
pub fn build_story_sticker_roll_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let core = [0.68, 0.56, 0.40, 1.0];
    let tape = [0.98, 0.84, 0.28, 1.0];
    let tail = [0.94, 0.78, 0.22, 1.0];
    b.push_cylinder_colored([0.0, 0.08, 0.0], 0.12, 0.12, 0.09, 10, [0.0, 0.0, FRAC_PI_2], true, true, tape, tape, 0.0);
    b.push_cylinder_colored([0.0, 0.08, 0.0], 0.055, 0.055, 0.10, 8, [0.0, 0.0, FRAC_PI_2], true, true, core, core, 0.0);
    b.push_box_colored([0.0, 0.015, 0.16], [0.085, 0.012, 0.20], [0.08, 0.0, 0.0], tail);
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` crumpled treehouse crayon sketch sheet (`min_y == 0.0`).
pub fn build_treehouse_sketch_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let paper = [0.95, 0.92, 0.84, 1.0];
    let crayon_red = [0.84, 0.24, 0.22, 1.0];
    let crayon_blue = [0.22, 0.44, 0.76, 1.0];
    b.push_box_colored([0.0, 0.015, 0.0], [0.46, 0.016, 0.34], [0.0, 0.08, 0.0], paper);
    b.push_box_colored([-0.04, 0.028, 0.0], [0.16, 0.010, 0.14], [0.0, 0.16, 0.0], crayon_blue);
    b.push_box_colored([0.10, 0.028, -0.05], [0.12, 0.010, 0.08], [0.0, -0.22, 0.0], crayon_red);
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` `0/4` burrow baseline (red blanket, bent twig, soda cap, pine needles).
pub fn build_hoard_burrow_baseline_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let blanket = [0.78, 0.18, 0.20, 1.0];
    let twig = [0.42, 0.28, 0.16, 1.0];
    let soda_cap = [0.88, 0.22, 0.20, 1.0];
    let cap_rim = [0.94, 0.92, 0.88, 1.0];
    let pine = [0.24, 0.44, 0.22, 1.0];
    // Folded red blanket.
    b.push_box_colored([0.0, 0.045, 0.0], [1.10, 0.09, 0.86], [0.0, 0.08, 0.0], blanket);
    b.push_box_colored([-0.26, 0.085, 0.16], [0.48, 0.06, 0.34], [0.05, -0.18, 0.04], blanket);
    // Bent twig.
    b.push_cylinder_colored([0.58, 0.05, -0.20], 0.028, 0.036, 0.62, 6, [0.12, 0.35, 1.38], true, true, twig, twig, 0.0);
    b.push_cylinder_colored([0.74, 0.08, -0.34], 0.018, 0.026, 0.28, 6, [-0.24, -0.45, 1.15], true, true, twig, twig, 0.0);
    // Shiny soda cap.
    b.push_cylinder_colored([-0.42, 0.04, 0.36], 0.065, 0.070, 0.03, 8, [0.0; 3], true, true, cap_rim, soda_cap, 0.0);
    // Loose pine needle clusters.
    for [nx, nz, yaw] in [[-0.56, -0.28, 0.4], [0.36, 0.44, -0.6], [0.18, -0.46, 1.1]] {
        b.push_box_colored([nx, 0.02, nz], [0.28, 0.025, 0.06], [0.0, yaw, 0.0], pine);
        b.push_box_colored([nx + 0.06, 0.025, nz + 0.03], [0.24, 0.022, 0.05], [0.0, yaw + 0.65, 0.0], pine);
    }
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` treehouse scrap clusters (`stage` `1..=4`; `0` returns empty buffer).
pub fn build_hoard_treehouse_scrap_buffer(stage: u8) -> MeshBuffer {
    let mut b = MeshBuffer::new();
    if stage == 0 {
        return b;
    }
    let plank = [0.60, 0.40, 0.22, 1.0];
    let plank_dark = [0.42, 0.26, 0.14, 1.0];
    let rope = [0.84, 0.72, 0.42, 1.0];
    let tarp = [0.24, 0.56, 0.80, 1.0];
    let flag_red = [0.86, 0.24, 0.22, 1.0];

    // Stage 1: initial scrap pallet + rope bundle.
    b.push_box_colored([0.0, 0.10, 0.0], [1.20, 0.08, 0.90], [0.0, 0.12, 0.0], plank);
    b.push_box_colored([-0.44, 0.04, 0.0], [0.12, 0.08, 0.84], [0.0; 3], plank_dark);
    b.push_box_colored([0.44, 0.04, 0.0], [0.12, 0.08, 0.84], [0.0; 3], plank_dark);
    b.push_cylinder_colored([0.36, 0.20, -0.22], 0.16, 0.16, 0.14, 8, [0.0; 3], true, true, rope, rope, 0.0);

    // Stage 2: propped wall boards + crooked corner posts.
    if stage >= 2 {
        b.push_box_colored([-0.54, 0.52, -0.36], [0.12, 1.04, 0.12], [0.0, 0.0, 0.06], plank_dark);
        b.push_box_colored([0.54, 0.54, -0.36], [0.12, 1.08, 0.12], [0.0, 0.0, -0.05], plank_dark);
        b.push_box_colored([0.0, 0.46, -0.42], [1.14, 0.28, 0.08], [0.0, 0.0, 0.04], plank);
        b.push_box_colored([0.0, 0.78, -0.42], [1.08, 0.24, 0.08], [0.0, 0.0, -0.03], plank);
    }

    // Stage 3: ladder rungs + blue tarp canopy scrap.
    if stage >= 3 {
        b.push_box_colored([-0.68, 0.62, 0.18], [0.08, 1.24, 0.08], [0.0, 0.0, -0.18], plank_dark);
        b.push_box_colored([-0.40, 0.62, 0.18], [0.08, 1.24, 0.08], [0.0, 0.0, -0.18], plank_dark);
        for ry in [0.28_f32, 0.58, 0.88] {
            b.push_box_colored([-0.54, ry, 0.18], [0.30, 0.05, 0.06], [0.0, 0.0, -0.18], rope);
        }
        b.push_box_colored([0.06, 1.04, -0.12], [1.34, 0.08, 1.04], [0.14, 0.05, -0.08], tarp);
    }

    // Stage 4: full crooked treehouse roof ridge + victory pennant.
    if stage >= 4 {
        b.push_box_colored([0.0, 1.38, -0.12], [0.12, 0.82, 0.12], [0.0; 3], plank_dark);
        b.push_box_colored([0.22, 1.66, -0.12], [0.42, 0.22, 0.04], [0.0, 0.0, -0.08], flag_red);
        b.push_box_colored([0.0, 1.18, -0.12], [1.48, 0.10, 1.16], [-0.18, 0.0, 0.10], plank);
    }

    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` incremental, non-overlapping treehouse geometry for `stage` `1..=4`.
///
/// Each stage adds distinct grounded parts (`min_y == 0.0`) so toggling cumulative visibility on
/// `Stage_1..Stage_4` never stacks duplicate planks or z-fights:
/// - `1`: pallet deck, stilts, rope bundle, crooked tin funnel
/// - `2`: rear corner posts, propped rear wall planks, front porch posts & railing
/// - `3`: left-side ladder & rungs, side tarp poles, blue tarp canopy & shingles
/// - `4`: rear victory spire, crooked roof ridge & eaves, red victory pennant, front lantern arm
pub fn build_hoard_treehouse_stage_delta_buffer(stage: u8) -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let plank = [0.60, 0.40, 0.22, 1.0];
    let plank_dark = [0.42, 0.26, 0.14, 1.0];
    let shingle = [0.48, 0.31, 0.18, 1.0];
    let rope = [0.84, 0.72, 0.42, 1.0];
    let tin = [0.66, 0.70, 0.74, 1.0];
    let tarp = [0.24, 0.56, 0.80, 1.0];
    let flag_red = [0.86, 0.24, 0.22, 1.0];

    match stage {
        1 => {
            // Pallet deck elevated on stilts, plus coiled rope & small tin funnel.
            b.push_box_colored([0.0, 0.14, 0.0], [1.28, 0.08, 0.96], [0.0; 3], plank);
            b.push_box_colored([-0.48, 0.05, 0.0], [0.12, 0.10, 0.88], [0.0; 3], plank_dark);
            b.push_box_colored([0.48, 0.05, 0.0], [0.12, 0.10, 0.88], [0.0; 3], plank_dark);
            b.push_cylinder_colored([0.38, 0.25, -0.22], 0.15, 0.15, 0.14, 8, [0.0; 3], true, true, rope, rope, 0.0);
            b.push_cylinder_colored([-0.36, 0.25, -0.18], 0.12, 0.04, 0.14, 8, [0.0; 3], true, true, tin, tin, 0.0);
        }
        2 => {
            // Grounded rear corner posts, propped wall planks (with window gap), front porch posts & rail.
            b.push_box_colored([-0.58, 0.56, -0.58], [0.12, 1.12, 0.12], [0.0; 3], plank_dark);
            b.push_box_colored([0.58, 0.56, -0.58], [0.12, 1.12, 0.12], [0.0; 3], plank_dark);
            b.push_box_colored([0.0, 0.34, -0.58], [1.04, 0.26, 0.08], [0.0; 3], plank);
            b.push_box_colored([0.0, 0.90, -0.58], [1.04, 0.22, 0.08], [0.0; 3], plank);
            b.push_box_colored([-0.58, 0.34, 0.56], [0.10, 0.68, 0.10], [0.0; 3], plank_dark);
            b.push_box_colored([0.58, 0.34, 0.56], [0.10, 0.68, 0.10], [0.0; 3], plank_dark);
            b.push_box_colored([0.0, 0.52, 0.56], [1.06, 0.06, 0.06], [0.0; 3], plank);
        }
        3 => {
            // Left-side grounded ladder + rungs, outer tarp poles, blue tarp canopy & shingles.
            b.push_box_colored([-0.96, 0.62, 0.02], [0.07, 1.24, 0.08], [0.0; 3], plank_dark);
            b.push_box_colored([-0.72, 0.62, 0.02], [0.07, 1.24, 0.08], [0.0; 3], plank_dark);
            for ry in [0.30_f32, 0.60, 0.90] {
                b.push_box_colored([-0.84, ry, 0.02], [0.17, 0.05, 0.06], [0.0; 3], rope);
            }
            b.push_box_colored([-0.74, 0.58, -0.44], [0.08, 1.16, 0.08], [0.0; 3], plank_dark);
            b.push_box_colored([0.74, 0.58, -0.44], [0.08, 1.16, 0.08], [0.0; 3], plank_dark);
            b.push_box_colored([0.0, 1.20, -0.10], [1.56, 0.06, 1.18], [0.04, 0.0, 0.0], tarp);
            b.push_box_colored([-0.26, 1.265, 0.18], [0.42, 0.03, 0.34], [0.04, 0.06, 0.0], shingle);
            b.push_box_colored([0.28, 1.258, -0.02], [0.44, 0.03, 0.32], [0.04, -0.08, 0.0], shingle);
        }
        4 => {
            // Rear victory spire (grounded behind wall), crooked roof ridge & eaves, red pennant.
            b.push_box_colored([0.0, 1.04, -0.74], [0.10, 2.08, 0.10], [0.0; 3], plank_dark);
            b.push_box_colored([0.26, 1.92, -0.74], [0.42, 0.22, 0.04], [0.0, 0.0, -0.06], flag_red);
            b.push_box_colored([0.0, 1.50, -0.08], [1.68, 0.08, 0.22], [0.0, 0.0, 0.04], plank_dark);
            b.push_box_colored([-0.38, 1.41, -0.08], [0.74, 0.05, 1.14], [0.0, 0.0, 0.20], plank);
            b.push_box_colored([0.38, 1.41, -0.08], [0.74, 0.05, 1.14], [0.0, 0.0, -0.20], plank);
            b.push_box_colored([0.0, 1.42, 0.56], [0.06, 0.06, 0.28], [0.0; 3], plank_dark);
        }
        _ => return b,
    }

    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` striped puddle-warning cone (`min_y == 0.0`).
pub fn build_prop_puddle_cone_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let orange = [0.96, 0.42, 0.12, 1.0];
    let white = [0.95, 0.95, 0.92, 1.0];
    let base = [0.18, 0.19, 0.22, 1.0];
    let blue = [0.22, 0.58, 0.88, 1.0];
    b.push_box_colored([0.0, 0.03, 0.0], [0.46, 0.06, 0.46], [0.0; 3], base);
    b.push_cylinder_colored([0.0, 0.20, 0.0], 0.14, 0.20, 0.28, 8, [0.0; 3], true, true, orange, orange, 0.0);
    b.push_cylinder_colored([0.0, 0.40, 0.0], 0.10, 0.14, 0.12, 8, [0.0; 3], true, true, white, white, 0.0);
    b.push_cylinder_colored([0.0, 0.58, 0.0], 0.04, 0.10, 0.24, 8, [0.0; 3], true, true, orange, orange, 0.0);
    b.push_box_colored([0.0, 0.40, 0.125], [0.16, 0.16, 0.025], [-0.14, 0.0, 0.0], blue);
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` tidy clipboard/checklist standing board (`min_y == 0.0`).
pub fn build_prop_checklist_board_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let board = [0.58, 0.40, 0.24, 1.0];
    let paper = [0.96, 0.94, 0.88, 1.0];
    let clip = [0.64, 0.68, 0.72, 1.0];
    let check = [0.18, 0.64, 0.36, 1.0];
    let foot = [0.28, 0.30, 0.34, 1.0];
    b.push_box_colored([0.0, 0.04, 0.0], [0.52, 0.08, 0.34], [0.0; 3], foot);
    b.push_box_colored([0.0, 0.46, 0.0], [0.58, 0.76, 0.06], [0.0; 3], board);
    b.push_box_colored([0.0, 0.45, 0.036], [0.48, 0.64, 0.015], [0.0; 3], paper);
    b.push_box_colored([0.0, 0.80, 0.04], [0.22, 0.09, 0.045], [0.0; 3], clip);
    for ry in [0.62_f32, 0.48, 0.34] {
        b.push_box_colored([-0.14, ry, 0.046], [0.06, 0.06, 0.010], [0.0; 3], check);
        b.push_box_colored([0.05, ry, 0.046], [0.24, 0.03, 0.010], [0.0; 3], foot);
    }
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` crooked lawn pink flamingo (`min_y == 0.0`).
pub fn build_prop_pink_flamingo_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let pink = [0.98, 0.36, 0.62, 1.0];
    let pink_hi = [1.0, 0.56, 0.76, 1.0];
    let leg = [0.70, 0.72, 0.76, 1.0];
    let beak = [0.16, 0.16, 0.20, 1.0];
    b.push_cylinder_colored([-0.04, 0.24, 0.0], 0.016, 0.016, 0.48, 6, [0.0; 3], true, true, leg, leg, 0.0);
    b.push_cylinder_colored([0.05, 0.24, 0.02], 0.016, 0.016, 0.48, 6, [0.0, 0.0, 0.16], true, true, leg, leg, 0.0);
    b.push_sphere_colored([0.0, 0.54, 0.0], 0.16, 0.26, 8, 4, Some(pink), Some(pink_hi));
    b.push_cylinder_colored([0.02, 0.76, 0.14], 0.038, 0.050, 0.34, 6, [0.36, 0.0, 0.0], true, true, pink, pink_hi, 0.0);
    b.push_sphere_colored([0.02, 0.90, 0.20], 0.068, 0.11, 6, 3, Some(pink), Some(pink_hi));
    b.push_box_colored([0.02, 0.87, 0.29], [0.045, 0.048, 0.11], [0.45, 0.0, 0.0], beak);
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` museum minimalist blank white cube (`min_y == 0.0`).
pub fn build_prop_blank_white_cube_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let white = [0.96, 0.96, 0.94, 1.0];
    let trim = [0.84, 0.84, 0.82, 1.0];
    b.push_box_colored([0.0, 0.32, 0.0], [0.64, 0.64, 0.64], [0.0; 3], white);
    b.push_box_colored([0.0, 0.02, 0.0], [0.66, 0.04, 0.66], [0.0; 3], trim);
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` striped folding lawn chair (`min_y == 0.0`).
pub fn build_prop_lawn_chair_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let frame = [0.76, 0.78, 0.82, 1.0];
    let stripe_a = [0.20, 0.62, 0.86, 1.0];
    let stripe_b = [0.96, 0.94, 0.88, 1.0];
    for [lx, lz] in [[-0.28, -0.24], [0.28, -0.24], [-0.28, 0.24], [0.28, 0.24]] {
        b.push_box_colored([lx, 0.20, lz], [0.045, 0.40, 0.045], [0.0; 3], frame);
    }
    b.push_box_colored([0.0, 0.38, -0.06], [0.58, 0.05, 0.44], [0.0; 3], stripe_a);
    b.push_box_colored([0.0, 0.385, 0.14], [0.58, 0.05, 0.16], [0.0; 3], stripe_b);
    b.push_box_colored([0.0, 0.64, -0.25], [0.58, 0.48, 0.05], [-0.28, 0.0, 0.0], stripe_a);
    b.push_box_colored([0.0, 0.64, -0.24], [0.20, 0.46, 0.055], [-0.28, 0.0, 0.0], stripe_b);
    b.push_box_colored([-0.30, 0.54, 0.0], [0.055, 0.045, 0.52], [0.0; 3], frame);
    b.push_box_colored([0.30, 0.54, 0.0], [0.055, 0.045, 0.52], [0.0; 3], frame);
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` folded paper airplane (`min_y == 0.0`).
pub fn build_prop_paper_airplane_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let paper = [0.96, 0.95, 0.90, 1.0];
    let crease = [0.80, 0.84, 0.88, 1.0];
    b.push_box_colored([0.0, 0.06, 0.0], [0.035, 0.10, 0.62], [0.0; 3], crease);
    b.push_box_colored([-0.14, 0.11, -0.02], [0.28, 0.02, 0.46], [0.0, 0.24, 0.18], paper);
    b.push_box_colored([0.14, 0.11, -0.02], [0.28, 0.02, 0.46], [0.0, -0.24, -0.18], paper);
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` velvet cloche dish cover for Episode 2 (`min_y == 0.0`).
pub fn build_velvet_cloche_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let velvet = [0.76, 0.18, 0.20, 1.0];
    let gold = [0.96, 0.80, 0.28, 1.0];
    b.push_cylinder_colored([0.0, 0.03, 0.0], 0.48, 0.50, 0.06, 12, [0.0; 3], true, true, gold, gold, 0.0);
    b.push_sphere_colored([0.0, 0.08, 0.0], 0.44, 0.64, 12, 5, Some(velvet), Some(velvet));
    b.push_sphere_colored([0.0, 0.44, 0.0], 0.085, 0.14, 8, 3, Some(gold), Some(gold));
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` freestanding decibel meter tower for Episode 2 (`min_y == 0.0`).
pub fn build_decibel_meter_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let body = [0.24, 0.26, 0.30, 1.0];
    let green = [0.28, 0.82, 0.38, 1.0];
    let yellow = [0.96, 0.80, 0.20, 1.0];
    let red = [0.92, 0.22, 0.18, 1.0];
    b.push_box_colored([0.0, 0.06, 0.0], [0.56, 0.12, 0.44], [0.0; 3], body);
    b.push_cylinder_colored([0.0, 0.72, 0.0], 0.06, 0.07, 1.24, 8, [0.0; 3], true, true, body, body, 0.0);
    b.push_box_colored([0.0, 1.48, 0.0], [0.46, 0.72, 0.22], [0.0; 3], body);
    b.push_box_colored([0.0, 1.26, 0.12], [0.28, 0.14, 0.02], [0.0; 3], green);
    b.push_box_colored([0.0, 1.46, 0.12], [0.28, 0.14, 0.02], [0.0; 3], yellow);
    b.push_box_colored([0.0, 1.66, 0.12], [0.28, 0.14, 0.02], [0.0; 3], red);
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` Observation Dome frosted shutter panel (`min_y == 0.0`).
pub fn build_frosted_shutters_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let frame = [0.30, 0.34, 0.40, 1.0];
    let glass = [0.82, 0.90, 0.94, 1.0];
    b.push_box_colored([0.0, 1.15, 0.0], [2.40, 2.30, 0.14], [0.0; 3], frame);
    for sx in [-0.60_f32, 0.60] {
        b.push_box_colored([sx, 1.15, 0.02], [0.96, 1.98, 0.16], [0.0; 3], glass);
    }
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` Observation Dome master ControlConsole (`min_y == 0.0`).
pub fn build_control_console_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let chassis = [0.22, 0.25, 0.30, 1.0];
    let desk = [0.34, 0.38, 0.44, 1.0];
    let glow_red = [0.96, 0.24, 0.20, 1.0];
    let glow_cyan = [0.28, 0.88, 0.94, 1.0];
    b.push_box_colored([0.0, 0.48, 0.0], [2.60, 0.96, 1.05], [0.0; 3], chassis);
    b.push_box_colored([0.0, 1.04, 0.08], [2.48, 0.22, 0.88], [0.22, 0.0, 0.0], desk);
    b.push_box_colored([0.0, 1.56, -0.34], [2.10, 0.90, 0.14], [0.0; 3], chassis);
    b.push_box_colored([0.0, 1.56, -0.25], [1.86, 0.72, 0.04], [0.0; 3], glow_cyan);
    b.push_cylinder_colored([0.78, 1.20, 0.26], 0.10, 0.12, 0.10, 8, [0.22, 0.0, 0.0], true, true, glow_red, glow_red, 0.0);
    ground_buffer_to_zero(&mut b);
    b
}

/// Pure-Rust `VertexColorLit` pole-mounted megaphone PA loudspeaker horn (`min_y == 0.0`).
pub fn build_pa_loudspeaker_buffer() -> MeshBuffer {
    let mut b = MeshBuffer::new();
    let pole = [0.32, 0.34, 0.38, 1.0];
    let horn = [0.84, 0.84, 0.80, 1.0];
    let cone = [0.76, 0.24, 0.20, 1.0];
    b.push_cylinder_colored([0.0, 1.50, 0.0], 0.055, 0.070, 3.00, 6, [0.0; 3], true, true, pole, pole, 0.0);
    b.push_cylinder_colored([0.0, 3.04, 0.20], 0.26, 0.08, 0.42, 8, [FRAC_PI_2, 0.0, 0.0], true, true, horn, horn, 0.0);
    b.push_cylinder_colored([0.0, 3.04, 0.38], 0.08, 0.06, 0.14, 6, [FRAC_PI_2, 0.0, 0.0], true, true, cone, cone, 0.0);
    ground_buffer_to_zero(&mut b);
    b
}

fn add_part(
    parent: &mut Gd<Node3D>,
    name: &str,
    mesh: &Gd<ArrayMesh>,
    mat: &Gd<Material>,
    pos: Vector3,
    scale: Vector3,
    cast_shadow: bool,
    vis_range_end_m: f32,
) {
    let mut mi = MeshInstance3D::new_alloc();
    mi.set_name(name);
    mi.set_mesh(mesh);
    mi.set_material_override(mat);
    mi.set_position(pos);
    mi.set_scale(scale);
    if !cast_shadow {
        mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    }
    mi.set_visibility_range_end(vis_range_end_m);
    parent.add_child(&mi);
}

/// Populate `RigidBody3D` visuals for the 10 story/overlay `PropKind` variants using `MeshCache`
/// and `MaterialPalette` (zero `StandardMaterial3D::new_gd()`).
pub fn populate_story_prop_visuals(
    kind: PropKind,
    visuals: &mut Gd<Node3D>,
    mats: &MaterialPalette,
    mc: &MeshCache,
) {
    let vc_lit = mat_ref(mats, MaterialKey::VertexColorLit);
    let rust_iron = mat_ref(mats, MaterialKey::RustIron);
    let cracked_porcelain = mat_ref(mats, MaterialKey::CrackedPorcelain);
    let relic_gold = mat_ref(mats, MaterialKey::AncientRelicGold);
    let wood_dark = mat_ref(mats, MaterialKey::WoodDark);
    let print_atlas = mat_ref(mats, MaterialKey::StoryPrintAtlas);
    let hoard_glow = mat_ref(mats, MaterialKey::HoardGlow);
    let flamingo_pink = mat_ref(mats, MaterialKey::FlamingoPink);
    let steel = mat_ref(mats, MaterialKey::Steel);
    let steel_dark = mat_ref(mats, MaterialKey::SteelDark);
    let drywall_white = mat_ref(mats, MaterialKey::DrywallWhite);
    let velvet_red = mat_ref(mats, MaterialKey::VelvetRed);

    match kind {
        PropKind::StoryRustyLadle => {
            add_part(visuals, "Bowl", &mc.cyl_12, &rust_iron, Vector3::new(0.0, -0.14, 0.16), Vector3::new(0.28, 0.12, 0.28), true, STORY_PROP_VIS_RANGE_M);
            add_part(visuals, "Handle", &mc.box_unit, &rust_iron, Vector3::new(0.0, 0.04, -0.10), Vector3::new(0.05, 0.42, 0.04), true, STORY_PROP_VIS_RANGE_M);
            add_part(visuals, "ClueTag", &mc.box_unit, &relic_gold, Vector3::new(0.0, 0.19, -0.12), Vector3::new(0.08, 0.05, 0.05), false, STORY_PROP_VIS_RANGE_M);
        }
        PropKind::StoryCrackedTeacup => {
            add_part(visuals, "Saucer", &mc.cyl_12, &cracked_porcelain, Vector3::new(0.0, -0.10, 0.0), Vector3::new(0.42, 0.04, 0.42), true, STORY_PROP_VIS_RANGE_M);
            add_part(visuals, "Cup", &mc.cyl_12, &cracked_porcelain, Vector3::new(0.0, 0.01, 0.0), Vector3::new(0.26, 0.18, 0.26), true, STORY_PROP_VIS_RANGE_M);
            add_part(visuals, "Rim", &mc.cyl_12, &relic_gold, Vector3::new(0.0, 0.10, 0.0), Vector3::new(0.28, 0.02, 0.28), false, STORY_PROP_VIS_RANGE_M);
            add_part(visuals, "Handle", &mc.box_unit, &cracked_porcelain, Vector3::new(0.15, 0.01, 0.0), Vector3::new(0.08, 0.11, 0.04), false, STORY_PROP_VIS_RANGE_M);
        }
        PropKind::StoryOldPhoto => {
            add_part(visuals, "Frame", &mc.box_unit, &wood_dark, Vector3::ZERO, Vector3::new(0.48, 0.42, 0.05), true, STORY_PROP_VIS_RANGE_M);
            let mut quad = QuadMesh::new_gd();
            quad.set_size(Vector2::new(0.38, 0.32));
            let mut mi = MeshInstance3D::new_alloc();
            mi.set_name("Print");
            mi.set_mesh(&quad);
            match make_story_photo_material() {
                Ok(photo_mat) => mi.set_material_override(&photo_mat),
                Err(err) => {
                    godot_warn!("StoryOldPhoto: {err}; falling back to StoryPrintAtlas");
                    mi.set_material_override(&print_atlas);
                }
            }
            mi.set_position(Vector3::new(0.0, 0.0, 0.028));
            mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
            mi.set_visibility_range_end(STORY_PROP_VIS_RANGE_M);
            visuals.add_child(&mi);
        }
        PropKind::StoryGlowingTrophy => {
            add_part(visuals, "Base", &mc.box_unit, &wood_dark, Vector3::new(0.0, -0.22, 0.0), Vector3::new(0.34, 0.12, 0.34), true, STORY_PROP_VIS_RANGE_M);
            add_part(visuals, "Stem", &mc.cyl_8, &relic_gold, Vector3::new(0.0, -0.06, 0.0), Vector3::new(0.18, 0.20, 0.18), true, STORY_PROP_VIS_RANGE_M);
            add_part(visuals, "Cup", &mc.cyl_12, &relic_gold, Vector3::new(0.0, 0.15, 0.0), Vector3::new(0.34, 0.26, 0.34), true, STORY_PROP_VIS_RANGE_M);
            add_part(visuals, "GlowCore", &mc.sphere_12x6, &hoard_glow, Vector3::new(0.0, 0.27, 0.0), Vector3::new(0.26, 0.20, 0.26), false, STORY_PROP_VIS_RANGE_M);
            add_part(visuals, "HandleL", &mc.box_unit, &relic_gold, Vector3::new(-0.20, 0.16, 0.0), Vector3::new(0.10, 0.14, 0.04), false, STORY_PROP_VIS_RANGE_M);
            add_part(visuals, "HandleR", &mc.box_unit, &relic_gold, Vector3::new(0.20, 0.16, 0.0), Vector3::new(0.10, 0.14, 0.04), false, STORY_PROP_VIS_RANGE_M);
        }
        PropKind::PuddleCone => {
            add_part(visuals, "Mesh", &mc.prop_puddle_cone, &vc_lit, Vector3::new(0.0, -0.35, 0.0), Vector3::ONE, false, STORY_PROP_VIS_RANGE_M);
        }
        PropKind::ChecklistBoard => {
            add_part(visuals, "Board", &mc.prop_checklist_board, &vc_lit, Vector3::new(0.0, -0.42, 0.0), Vector3::ONE, false, STORY_PROP_VIS_RANGE_M);
            add_part(visuals, "Sheet", &mc.box_unit, &print_atlas, Vector3::new(0.0, 0.03, 0.042), Vector3::new(0.46, 0.62, 0.01), false, STORY_PROP_VIS_RANGE_M);
        }
        PropKind::PinkFlamingo => {
            add_part(visuals, "Legs", &mc.cyl_8, &steel, Vector3::new(0.0, -0.24, 0.0), Vector3::new(0.04, 0.46, 0.04), false, STORY_PROP_VIS_RANGE_M);
            add_part(visuals, "Body", &mc.sphere_12x6, &flamingo_pink, Vector3::new(0.0, 0.06, 0.0), Vector3::new(0.32, 0.24, 0.34), true, STORY_PROP_VIS_RANGE_M);
            add_part(visuals, "Neck", &mc.cyl_8, &flamingo_pink, Vector3::new(0.0, 0.28, 0.12), Vector3::new(0.08, 0.32, 0.08), false, STORY_PROP_VIS_RANGE_M);
            add_part(visuals, "Head", &mc.sphere_12x6, &flamingo_pink, Vector3::new(0.0, 0.42, 0.18), Vector3::new(0.14, 0.12, 0.14), false, STORY_PROP_VIS_RANGE_M);
            add_part(visuals, "Beak", &mc.box_unit, &steel_dark, Vector3::new(0.0, 0.40, 0.27), Vector3::new(0.05, 0.05, 0.10), false, STORY_PROP_VIS_RANGE_M);
        }
        PropKind::BlankWhiteCube => {
            add_part(visuals, "Cube", &mc.box_unit, &drywall_white, Vector3::ZERO, Vector3::new(0.64, 0.64, 0.64), true, STORY_PROP_VIS_RANGE_M);
            add_part(visuals, "CornerRibbon", &mc.box_unit, &velvet_red, Vector3::new(0.32, 0.32, 0.32), Vector3::new(0.06, 0.06, 0.06), false, STORY_PROP_VIS_RANGE_M);
        }
        PropKind::LawnChair => {
            add_part(visuals, "Mesh", &mc.prop_lawn_chair, &vc_lit, Vector3::new(0.0, -0.44, 0.0), Vector3::ONE, false, STORY_PROP_VIS_RANGE_M);
        }
        PropKind::PaperAirplane => {
            add_part(visuals, "Mesh", &mc.prop_paper_airplane, &vc_lit, Vector3::new(0.0, -0.07, 0.0), Vector3::ONE, false, STORY_PROP_VIS_RANGE_M);
        }
        _ => {}
    }
}

/// Build a non-physics display node for one of the 4 locked Shinies (e.g., hoard den trophy wall).
pub fn build_shiny_hero_visual(
    shiny: ShinyKind,
    mats: &MaterialPalette,
    mc: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name(&format!("Shiny_{}", shiny.id()));
    let kind = match shiny {
        ShinyKind::RustySoupLadle => PropKind::StoryRustyLadle,
        ShinyKind::CrackedTeacup => PropKind::StoryCrackedTeacup,
        ShinyKind::OldPhoto => PropKind::StoryOldPhoto,
        ShinyKind::GlowingKidsTrophy => PropKind::StoryGlowingTrophy,
    };
    populate_story_prop_visuals(kind, &mut root, mats, mc);
    root
}

/// Build a shadowless PA loudspeaker horn marker placed at authored loudspeaker coordinates.
pub fn build_pa_loudspeaker_node(
    name: &str,
    mats: &MaterialPalette,
    mc: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name(name);
    let vc_lit = mat_ref(mats, MaterialKey::VertexColorLit);
    let mesh = build_pa_loudspeaker_buffer().to_array_mesh();
    let _ = mc;
    add_part(
        &mut root,
        "HornMesh",
        &mesh,
        &vc_lit,
        Vector3::ZERO,
        Vector3::ONE,
        false,
        STORY_PA_MARKER_VIS_RANGE_M,
    );
    root
}

/// Build the `0/4` burrow baseline or `1/4..4/4` treehouse scrap cluster node for `MainHoardDen`.
pub fn build_hoard_stage_node(stage: u8, mats: &MaterialPalette) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name(&format!("HoardStage_{stage}"));
    let vc_lit = mat_ref(mats, MaterialKey::VertexColorLit);
    let buf = if stage == 0 {
        build_hoard_burrow_baseline_buffer()
    } else {
        build_hoard_treehouse_stage_delta_buffer(stage)
    };
    let mesh = buf.to_array_mesh();
    add_part(
        &mut root,
        "ScrapMesh",
        &mesh,
        &vc_lit,
        Vector3::ZERO,
        Vector3::ONE,
        stage >= 2,
        STORY_PROP_VIS_RANGE_M,
    );
    root
}

/// Build an Observation Dome frosted shutter panel reusing `MaterialKey::FrostedGlass`.
pub fn build_frosted_shutters_node(
    name: &str,
    mats: &MaterialPalette,
    mc: &MeshCache,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name(name);
    let steel_dark = mat_ref(mats, MaterialKey::SteelDark);
    let frosted = mat_ref(mats, MaterialKey::FrostedGlass);
    add_part(&mut root, "Frame", &mc.box_unit, &steel_dark, Vector3::new(0.0, 1.15, 0.0), Vector3::new(2.40, 2.30, 0.14), true, STORY_PA_MARKER_VIS_RANGE_M);
    add_part(&mut root, "PaneL", &mc.box_unit, &frosted, Vector3::new(-0.60, 1.15, 0.02), Vector3::new(0.96, 1.98, 0.16), false, STORY_PA_MARKER_VIS_RANGE_M);
    add_part(&mut root, "PaneR", &mc.box_unit, &frosted, Vector3::new(0.60, 1.15, 0.02), Vector3::new(0.96, 1.98, 0.16), false, STORY_PA_MARKER_VIS_RANGE_M);
    root
}

/// Build a generic single-mesh story accessory node (e.g. sticker roll, sketch, cloche, console).
pub fn build_story_accessory_node(
    name: &str,
    buf: &MeshBuffer,
    mats: &MaterialPalette,
    cast_shadow: bool,
) -> Gd<Node3D> {
    let mut root = Node3D::new_alloc();
    root.set_name(name);
    let vc_lit = mat_ref(mats, MaterialKey::VertexColorLit);
    let mesh = buf.to_array_mesh();
    add_part(
        &mut root,
        "Mesh",
        &mesh,
        &vc_lit,
        Vector3::ZERO,
        Vector3::ONE,
        cast_shadow,
        STORY_PROP_VIS_RANGE_M,
    );
    root
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_grounded_cw_budget(name: &str, buf: &MeshBuffer, max_tris: usize) {
        assert!(!buf.indices.is_empty(), "{name}: empty mesh");
        assert_eq!(buf.indices.len() % 3, 0, "{name}: non-triangle index count");
        assert_eq!(buf.positions.len(), buf.colors.len(), "{name}: color len mismatch");
        assert_eq!(buf.positions.len(), buf.normals.len(), "{name}: normal len mismatch");
        assert!(buf.positions.iter().flatten().all(|v| v.is_finite()), "{name}: non-finite pos");
        assert!(buf.normals.iter().flatten().all(|v| v.is_finite()), "{name}: non-finite norm");
        assert!(
            buf.triangle_count() <= max_tris,
            "{name}: {} tris exceeds budget {max_tris}",
            buf.triangle_count()
        );
        let (min, _) = buf.aabb().expect("non-empty aabb");
        assert!(
            min[1].abs() < 1e-3,
            "{name}: expected min_y == 0.0, got {}",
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
            let dot = face[0] * avg[0] + face[1] * avg[1] + face[2] * avg[2];
            assert!(dot < -1e-6, "{name}: triangle {tri:?} is not Godot CW (dot={dot})");
        }
    }

    #[test]
    fn all_story_mesh_buffers_are_grounded_cw_and_low_poly() {
        let cases: [(&str, MeshBuffer, usize); 21] = [
            ("story_rusty_ladle", build_story_rusty_ladle_buffer(), 120),
            ("story_cracked_teacup", build_story_cracked_teacup_buffer(), 180),
            ("story_old_photo", build_story_old_photo_buffer(), 80),
            ("story_glowing_trophy", build_story_glowing_trophy_buffer(), 180),
            ("story_sticker_roll", build_story_sticker_roll_buffer(), 120),
            ("treehouse_sketch", build_treehouse_sketch_buffer(), 64),
            ("hoard_burrow_baseline", build_hoard_burrow_baseline_buffer(), 180),
            ("hoard_scrap_1", build_hoard_treehouse_scrap_buffer(1), 120),
            ("hoard_scrap_2", build_hoard_treehouse_scrap_buffer(2), 180),
            ("hoard_scrap_3", build_hoard_treehouse_scrap_buffer(3), 240),
            ("hoard_scrap_4", build_hoard_treehouse_scrap_buffer(4), 300),
            ("puddle_cone", build_prop_puddle_cone_buffer(), 160),
            ("checklist_board", build_prop_checklist_board_buffer(), 140),
            ("pink_flamingo", build_prop_pink_flamingo_buffer(), 220),
            ("blank_white_cube", build_prop_blank_white_cube_buffer(), 64),
            ("lawn_chair", build_prop_lawn_chair_buffer(), 180),
            ("paper_airplane", build_prop_paper_airplane_buffer(), 64),
            ("velvet_cloche", build_velvet_cloche_buffer(), 260),
            ("decibel_meter", build_decibel_meter_buffer(), 140),
            ("frosted_shutters", build_frosted_shutters_buffer(), 64),
            ("control_console", build_control_console_buffer(), 140),
        ];
        for (name, buf, max_tris) in cases {
            assert_grounded_cw_budget(name, &buf, max_tris);
        }
        assert_grounded_cw_budget("pa_loudspeaker", &build_pa_loudspeaker_buffer(), 140);
        assert!(build_hoard_treehouse_scrap_buffer(0).is_empty());
    }

    #[test]
    fn hoard_treehouse_stage_delta_buffers_are_grounded_cw_and_within_budget() {
        assert!(build_hoard_treehouse_stage_delta_buffer(0).is_empty());
        assert!(build_hoard_treehouse_stage_delta_buffer(5).is_empty());
        let cases: [(&str, u8, usize); 4] = [
            ("hoard_delta_1", 1, 140),
            ("hoard_delta_2", 2, 120),
            ("hoard_delta_3", 3, 160),
            ("hoard_delta_4", 4, 120),
        ];
        for (name, stage, max_tris) in cases {
            assert_grounded_cw_budget(name, &build_hoard_treehouse_stage_delta_buffer(stage), max_tris);
        }
    }
}
