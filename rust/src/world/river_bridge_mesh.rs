//! Standalone inland river bridge geometry and Godot scene builder (excluding `CoveredBridge`).
//!
//! Pure-Rust [`build_river_bridge_parts`] emits toy-box diorama arched asphalt decks, flush
//! approach ramps meeting roadbeds at `IslandMap::river_bridge_touchdown_points`, optional orange
//! highway shoulders and yellow/white lane markings, beveled stone curbs/parapets, steel
//! guardrails, stepped abutments, tapered concrete piers rooted into the riverbed, and Jolt
//! `BoxShape3D` colliders. The thin Godot wrapper [`build_river_bridge_scene`] centers the root
//! node at the bridge midpoint world origin and mounts one `StaticBody3D` for smooth traversal.

use crate::physics::tuning::COLLISION_LAYER_WORLD;
use crate::world::map::{
    IslandMap, RiverBridgeSpec, RoadCorridorKind, corridor_profile, lerp, smoothstep,
};
use crate::world::materials::MaterialPalette;
use crate::world::mesh_batch::MeshBuffer;
use crate::world::road_mesh::sample_terrain_mesh_y;
use godot::builtin::Vector3;
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::{BoxShape3D, CollisionShape3D, Material, MeshInstance3D, Node3D, StaticBody3D};
use godot::obj::{NewAlloc, NewGd};
use godot::prelude::Gd;

/// Structural asphalt slab thickness for standalone inland river bridges in meters.
pub const RIVER_BRIDGE_DECK_THICKNESS_M: f32 = 0.72;
/// Half-thickness of the standalone river bridge asphalt slab in meters.
pub const RIVER_BRIDGE_DECK_HALF_THICK_M: f32 = RIVER_BRIDGE_DECK_THICKNESS_M * 0.5;
/// Top driving surface offset relative to `IslandMap::river_bridge_deck_y(spec, t)` in meters.
pub const RIVER_BRIDGE_DECK_TOP_OFFSET_M: f32 = 0.0;

const MAIN_SPAN_SEGS: usize = 8;
const APPROACH_RAMP_SEGS: usize = 5;
const DECK_SEG_OVERLAP_M: f32 = 0.28;
const STRIPE_LIFT_M: f32 = 0.036;
const STRIPE_THICKNESS_M: f32 = 0.032;
const CENTER_STRIPE_HALF_W_M: f32 = 0.16;
const EDGE_STRIPE_HALF_W_M: f32 = 0.12;
const EDGE_STRIPE_INSET_M: f32 = 0.36;
const SHOULDER_DROP_M: f32 = 0.008;
const CURB_MIN_W_M: f32 = 0.85;
const CURB_H_M: f32 = 0.22;
const PARAPET_W_M: f32 = 0.44;
const PARAPET_H_M: f32 = 0.92;
const GUARDRAIL_H_M: f32 = 0.14;
const GUARDRAIL_W_M: f32 = 0.18;
const GUARDRAIL_ABOVE_PARAPET_M: f32 = 0.16;
const GUARDRAIL_POST_STEP: usize = 2;
const EMBANKMENT_BOTTOM_DROP_M: f32 = 4.5;
const ABUTMENT_DEPTH_M: f32 = 4.2;
const ABUTMENT_BED_EMBED_M: f32 = 5.0;
const PIER_BED_EMBED_M: f32 = 5.0;
const PIER_MIN_SPAN_WIDE_M: f32 = 52.0;
const DECK_VIS_RANGE_END_M: f32 = 750.0;
const STRUCTURE_VIS_RANGE_END_M: f32 = 700.0;
const DETAIL_VIS_RANGE_END_M: f32 = 280.0;
const UV_METERS_PER_TILE: f32 = 8.0;

/// Single world-space static box collider shifted relative to `RiverBridgeParts::origin` on upload.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BridgeColliderBox {
    pub center: [f32; 3],
    pub size: [f32; 3],
    pub rot_yxz: [f32; 3],
}

/// Complete pure-Rust geometry and collision payload for one standalone inland river bridge.
#[derive(Debug, Clone)]
pub struct RiverBridgeParts {
    pub name: &'static str,
    pub slug: &'static str,
    pub origin: [f32; 3],
    pub deck: MeshBuffer,
    pub orange_shoulders: MeshBuffer,
    pub center_stripes: MeshBuffer,
    pub edge_lines: MeshBuffer,
    pub curbs: MeshBuffer,
    pub guardrails: MeshBuffer,
    pub stone_structure: MeshBuffer,
    pub colliders: Vec<BridgeColliderBox>,
}

impl RiverBridgeParts {
    /// Borrow all visual mesh buffers for winding/bounds auditing.
    pub fn all_buffers(&self) -> [&MeshBuffer; 7] {
        [
            &self.deck,
            &self.orange_shoulders,
            &self.center_stripes,
            &self.edge_lines,
            &self.curbs,
            &self.guardrails,
            &self.stone_structure,
        ]
    }
}

#[derive(Clone, Copy)]
struct SpanLayout {
    sx: f32,
    sz: f32,
    ex: f32,
    ez: f32,
    ux: f32,
    uz: f32,
    rx: f32,
    rz: f32,
    span_len_m: f32,
    yaw_rad: f32,
    carriageway_hw_m: f32,
    shoulder_w_m: f32,
    curb_w_m: f32,
    road_lift_m: f32,
}

impl SpanLayout {
    fn from_spec(spec: &RiverBridgeSpec) -> Self {
        let sx = spec.start[0];
        let sz = spec.start[1];
        let ex = spec.end[0];
        let ez = spec.end[1];
        let dx = ex - sx;
        let dz = ez - sz;
        let span_len_m = dx.hypot(dz).max(1.0);
        let ux = dx / span_len_m;
        let uz = dz / span_len_m;
        let rx = -uz;
        let rz = ux;
        let yaw_rad = ux.atan2(uz);
        let prof = if spec.is_highway {
            corridor_profile(RoadCorridorKind::Highway)
        } else {
            corridor_profile(RoadCorridorKind::SecondaryPaved)
        };
        let road_total_hw = prof.asphalt_half_w_m().min(spec.half_width - CURB_MIN_W_M);
        let shoulder_w_m = if spec.is_highway {
            prof.shoulder_w_m
                .min((road_total_hw - prof.carriageway_half_w_m).max(0.0))
        } else {
            0.0
        };
        let carriageway_hw_m = (road_total_hw - shoulder_w_m).max(2.5);
        let curb_w_m = (spec.half_width - (carriageway_hw_m + shoulder_w_m)).max(CURB_MIN_W_M);
        Self {
            sx,
            sz,
            ex,
            ez,
            ux,
            uz,
            rx,
            rz,
            span_len_m,
            yaw_rad,
            carriageway_hw_m,
            shoulder_w_m,
            curb_w_m,
            road_lift_m: prof.surface_offset_m,
        }
    }

    #[inline]
    fn road_edge_hw_m(&self) -> f32 {
        self.carriageway_hw_m + self.shoulder_w_m
    }
}

#[inline]
fn pitched_offset(lat_x: f32, local_y: f32, pitch_rad: f32) -> [f32; 2] {
    let (sp, cp) = pitch_rad.sin_cos();
    let _ = lat_x;
    [local_y * cp, local_y * sp]
}

#[inline]
fn place_in_frame(
    mid: [f32; 3],
    layout: &SpanLayout,
    lat_x: f32,
    local_y: f32,
    pitch_rad: f32,
) -> [f32; 3] {
    let [py, pz] = pitched_offset(lat_x, local_y, pitch_rad);
    [
        mid[0] + layout.rx * lat_x + layout.ux * pz,
        mid[1] + py,
        mid[2] + layout.rz * lat_x + layout.uz * pz,
    ]
}

#[allow(clippy::too_many_arguments)]
fn emit_bridge_segment(
    parts: &mut RiverBridgeParts,
    layout: &SpanLayout,
    spec: &RiverBridgeSpec,
    x0: f32,
    z0: f32,
    top0: f32,
    x1: f32,
    z1: f32,
    top1: f32,
    seg_index: usize,
    emit_post: bool,
) {
    let dx = x1 - x0;
    let dz = z1 - z0;
    let horiz = dx.hypot(dz).max(0.1);
    let dy = top1 - top0;
    let exact_len = horiz.hypot(dy);
    let seg_len = exact_len + DECK_SEG_OVERLAP_M;
    let pitch = -(dy.atan2(horiz));
    let yaw = dx.atan2(dz);
    let rot = [pitch, yaw, 0.0];
    let mid_top = [(x0 + x1) * 0.5, (top0 + top1) * 0.5, (z0 + z1) * 0.5];
    // Alternate micro-offset parity on overlapped visual segments to eliminate coplanar Z-fighting.
    let parity_y = if seg_index.is_multiple_of(2) { 0.002 } else { -0.002 };

    // Asphalt driving deck + stone soffit girder underneath.
    let road_hw = layout.road_edge_hw_m();
    let deck_center = place_in_frame(mid_top, layout, 0.0, -RIVER_BRIDGE_DECK_HALF_THICK_M + parity_y, pitch);
    let cw_w = layout.carriageway_hw_m * 2.0;
    parts
        .deck
        .push_box(deck_center, [cw_w, RIVER_BRIDGE_DECK_THICKNESS_M, seg_len], rot);
    parts.colliders.push(BridgeColliderBox {
        center: place_in_frame(mid_top, layout, 0.0, -RIVER_BRIDGE_DECK_HALF_THICK_M, pitch),
        size: [road_hw * 2.0, RIVER_BRIDGE_DECK_THICKNESS_M, seg_len],
        rot_yxz: rot,
    });

    // Stepped stone structural deck soffit framing both edges.
    let soffit_center = place_in_frame(
        mid_top,
        layout,
        0.0,
        -RIVER_BRIDGE_DECK_THICKNESS_M - 0.34 + parity_y,
        pitch,
    );
    parts.stone_structure.push_box(
        soffit_center,
        [spec.half_width * 2.02, 0.68, seg_len],
        rot,
    );

    // Dressed stone girder fascia cheeks covering vertical asphalt/shoulder deck sides.
    let fascia_h = RIVER_BRIDGE_DECK_THICKNESS_M + 0.06;
    let fascia_w = layout.curb_w_m + 0.16;
    for side in [-1.0_f32, 1.0_f32] {
        let fascia_lat = side * (spec.half_width - fascia_w * 0.5 + 0.04);
        let fascia_center = place_in_frame(
            mid_top,
            layout,
            fascia_lat,
            -RIVER_BRIDGE_DECK_HALF_THICK_M + 0.01 + parity_y,
            pitch,
        );
        parts
            .stone_structure
            .push_box(fascia_center, [fascia_w, fascia_h, seg_len], rot);
    }

    if spec.is_highway && layout.shoulder_w_m > 0.05 {
        for side in [-1.0_f32, 1.0_f32] {
            let lat = side * (layout.carriageway_hw_m + layout.shoulder_w_m * 0.5);
            let sh_center = place_in_frame(
                mid_top,
                layout,
                lat,
                -RIVER_BRIDGE_DECK_HALF_THICK_M - SHOULDER_DROP_M + parity_y,
                pitch,
            );
            parts.orange_shoulders.push_box(
                sh_center,
                [layout.shoulder_w_m + 0.08, RIVER_BRIDGE_DECK_THICKNESS_M, seg_len],
                rot,
            );
            let edge_lat = side * (layout.carriageway_hw_m - EDGE_STRIPE_INSET_M).max(0.8);
            let edge_center = place_in_frame(
                mid_top,
                layout,
                edge_lat,
                STRIPE_LIFT_M * 0.5,
                pitch,
            );
            parts.edge_lines.push_box(
                edge_center,
                [EDGE_STRIPE_HALF_W_M * 2.0, STRIPE_THICKNESS_M, exact_len],
                rot,
            );
        }
    }

    if seg_index.is_multiple_of(2) {
        let stripe_center = place_in_frame(mid_top, layout, 0.0, STRIPE_LIFT_M * 0.5, pitch);
        parts.center_stripes.push_box(
            stripe_center,
            [CENTER_STRIPE_HALF_W_M * 2.0, STRIPE_THICKNESS_M, exact_len * 0.72],
            rot,
        );
    }

    // Beveled stone curbs + low parapets + steel guardrail rails/posts on both edges.
    for side in [-1.0_f32, 1.0_f32] {
        let curb_lat = side * (road_hw + layout.curb_w_m * 0.5);
        parts.curbs.push_beveled_box(
            place_in_frame(mid_top, layout, curb_lat, CURB_H_M * 0.5 + parity_y, pitch),
            [layout.curb_w_m + 0.08, CURB_H_M, seg_len],
            0.05,
            rot,
        );

        let parapet_lat = side * (spec.half_width - PARAPET_W_M * 0.5);
        let parapet_center = place_in_frame(
            mid_top,
            layout,
            parapet_lat,
            CURB_H_M + (PARAPET_H_M - CURB_H_M) * 0.5 + parity_y,
            pitch,
        );
        let parapet_h = PARAPET_H_M - CURB_H_M;
        parts.curbs.push_beveled_box(
            parapet_center,
            [PARAPET_W_M, parapet_h, seg_len],
            0.06,
            rot,
        );
        parts.colliders.push(BridgeColliderBox {
            center: place_in_frame(
                mid_top,
                layout,
                parapet_lat,
                CURB_H_M + (PARAPET_H_M - CURB_H_M) * 0.5,
                pitch,
            ),
            size: [PARAPET_W_M, parapet_h + 0.25, seg_len],
            rot_yxz: rot,
        });

        let rail_y = PARAPET_H_M + GUARDRAIL_ABOVE_PARAPET_M + parity_y;
        parts.guardrails.push_box(
            place_in_frame(mid_top, layout, parapet_lat, rail_y, pitch),
            [GUARDRAIL_W_M, GUARDRAIL_H_M, seg_len],
            rot,
        );
        if emit_post {
            let post_top = rail_y + GUARDRAIL_H_M * 0.5;
            let post_h = post_top - CURB_H_M + 0.08;
            parts.guardrails.push_box(
                place_in_frame(mid_top, layout, parapet_lat, CURB_H_M + post_h * 0.5 - 0.04, pitch),
                [0.16, post_h, 0.16],
                rot,
            );
        }
    }
}

fn emit_approach_ramp(
    parts: &mut RiverBridgeParts,
    map: &IslandMap,
    layout: &SpanLayout,
    spec: &RiverBridgeSpec,
    touch_xz: [f32; 2],
    deck_xz: [f32; 2],
    seg_offset: usize,
) {
    let touch_ground = sample_terrain_mesh_y(map, touch_xz[0], touch_xz[1]);
    let start_top = touch_ground + layout.road_lift_m;
    let end_top = spec.deck_height + RIVER_BRIDGE_DECK_TOP_OFFSET_M;

    let mut tops = [0.0_f32; APPROACH_RAMP_SEGS + 1];
    for (s, slot) in tops.iter_mut().enumerate() {
        let t = s as f32 / APPROACH_RAMP_SEGS as f32;
        let x = lerp(touch_xz[0], deck_xz[0], t);
        let z = lerp(touch_xz[1], deck_xz[1], t);
        let raw_top = lerp(start_top, end_top, smoothstep(0.0, 1.0, t));
        let max_bank_y = [-spec.half_width, 0.0, spec.half_width]
            .into_iter()
            .map(|lat| sample_terrain_mesh_y(map, x + layout.rx * lat, z + layout.rz * lat))
            .fold(f32::NEG_INFINITY, f32::max);
        *slot = raw_top.max(max_bank_y + layout.road_lift_m);
    }

    for s in 0..APPROACH_RAMP_SEGS {
        let t0 = s as f32 / APPROACH_RAMP_SEGS as f32;
        let t1 = (s + 1) as f32 / APPROACH_RAMP_SEGS as f32;
        let x0 = lerp(touch_xz[0], deck_xz[0], t0);
        let z0 = lerp(touch_xz[1], deck_xz[1], t0);
        let x1 = lerp(touch_xz[0], deck_xz[0], t1);
        let z1 = lerp(touch_xz[1], deck_xz[1], t1);
        let top0 = tops[s];
        let top1 = tops[s + 1];
        emit_bridge_segment(
            parts,
            layout,
            spec,
            x0,
            z0,
            top0,
            x1,
            z1,
            top1,
            seg_offset + s,
            s % GUARDRAIL_POST_STEP == 0,
        );

        // Plumb stone embankment wall closing the underside cleanly into the sloped bank.
        let mx = (x0 + x1) * 0.5;
        let mz = (z0 + z1) * 0.5;
        let horiz = (x1 - x0).hypot(z1 - z0).max(0.1);
        let min_g = map
            .height(x0, z0)
            .min(map.height(x1, z1))
            .min(map.height(mx + layout.rx * spec.half_width, mz + layout.rz * spec.half_width))
            .min(map.height(mx - layout.rx * spec.half_width, mz - layout.rz * spec.half_width));
        let wall_top = top0.min(top1) - RIVER_BRIDGE_DECK_THICKNESS_M + 0.12;
        let wall_bot = min_g - EMBANKMENT_BOTTOM_DROP_M;
        let wall_h = (wall_top - wall_bot).max(1.2);
        parts.stone_structure.push_beveled_box(
            [mx, wall_bot + wall_h * 0.5, mz],
            [spec.half_width * 2.04, wall_h, horiz + 0.25],
            0.18,
            [0.0, layout.yaw_rad, 0.0],
        );
    }
}

fn emit_abutment(
    buf: &mut MeshBuffer,
    map: &IslandMap,
    layout: &SpanLayout,
    spec: &RiverBridgeSpec,
    ax: f32,
    az: f32,
) {
    let top_y = spec.deck_height + RIVER_BRIDGE_DECK_TOP_OFFSET_M - RIVER_BRIDGE_DECK_THICKNESS_M + 0.10;
    let bed_y = map.height(ax, az).min(map.river_water_y(ax, az) - 1.5) - ABUTMENT_BED_EMBED_M;
    let h = (top_y - bed_y).max(2.0);
    let rot = [0.0, layout.yaw_rad, 0.0];
    buf.push_beveled_box(
        [ax, bed_y + h * 0.5, az],
        [spec.half_width * 2.28, h, ABUTMENT_DEPTH_M],
        0.22,
        rot,
    );
    buf.push_beveled_box(
        [ax, top_y - 0.55, az],
        [spec.half_width * 2.42, 1.1, ABUTMENT_DEPTH_M + 0.9],
        0.16,
        rot,
    );
}

fn emit_tapered_pier(
    buf: &mut MeshBuffer,
    map: &IslandMap,
    layout: &SpanLayout,
    spec: &RiverBridgeSpec,
    px: f32,
    pz: f32,
    deck_top_y: f32,
) {
    let water_y = map.river_water_y(px, pz);
    let bed_y = map.height(px, pz).min(water_y - 2.0) - PIER_BED_EMBED_M;
    let top_y = deck_top_y - RIVER_BRIDGE_DECK_THICKNESS_M - 0.55;
    let total_h = (top_y - bed_y).max(2.0);
    let rot = [0.0, layout.yaw_rad, 0.0];

    let base_h = (total_h * 0.42).max(1.4);
    let shaft_h = (total_h - base_h).max(0.8);
    let w_top = spec.half_width * 1.62;
    let w_base = w_top + 1.4;

    buf.push_beveled_box(
        [px, bed_y + base_h * 0.5, pz],
        [w_base, base_h, 3.2],
        0.22,
        rot,
    );
    buf.push_beveled_box(
        [px, bed_y + base_h + shaft_h * 0.5, pz],
        [w_top, shaft_h, 2.3],
        0.18,
        rot,
    );
    buf.push_beveled_box(
        [px, top_y - 0.48, pz],
        [spec.half_width * 2.04, 1.05, 3.1],
        0.14,
        rot,
    );
    // Waterline collar grounding piers cleanly in flowing water.
    if water_y > bed_y + 1.0 && water_y < top_y - 1.2 {
        buf.push_beveled_box(
            [px, water_y - 0.15, pz],
            [w_base + 0.6, 1.35, 3.8],
            0.18,
            rot,
        );
    }
}

/// Build pure-Rust geometry and collision boxes for a single standalone inland river bridge.
pub fn build_river_bridge_parts(map: &IslandMap, spec: &RiverBridgeSpec) -> RiverBridgeParts {
    let layout = SpanLayout::from_spec(spec);
    let origin = [
        (layout.sx + layout.ex) * 0.5,
        spec.deck_height,
        (layout.sz + layout.ez) * 0.5,
    ];
    let mut parts = RiverBridgeParts {
        name: spec.name,
        slug: spec.slug,
        origin,
        deck: MeshBuffer::new(),
        orange_shoulders: MeshBuffer::new(),
        center_stripes: MeshBuffer::new(),
        edge_lines: MeshBuffer::new(),
        curbs: MeshBuffer::new(),
        guardrails: MeshBuffer::new(),
        stone_structure: MeshBuffer::new(),
        colliders: Vec::with_capacity((MAIN_SPAN_SEGS + APPROACH_RAMP_SEGS * 2) * 3),
    };

    for i in 0..MAIN_SPAN_SEGS {
        let t0 = i as f32 / MAIN_SPAN_SEGS as f32;
        let t1 = (i + 1) as f32 / MAIN_SPAN_SEGS as f32;
        let x0 = lerp(layout.sx, layout.ex, t0);
        let z0 = lerp(layout.sz, layout.ez, t0);
        let x1 = lerp(layout.sx, layout.ex, t1);
        let z1 = lerp(layout.sz, layout.ez, t1);
        let top0 = IslandMap::river_bridge_deck_y(spec, t0) + RIVER_BRIDGE_DECK_TOP_OFFSET_M;
        let top1 = IslandMap::river_bridge_deck_y(spec, t1) + RIVER_BRIDGE_DECK_TOP_OFFSET_M;
        emit_bridge_segment(
            &mut parts,
            &layout,
            spec,
            x0,
            z0,
            top0,
            x1,
            z1,
            top1,
            i,
            i % GUARDRAIL_POST_STEP == 0,
        );
    }

    let (start_touch, end_touch) = IslandMap::river_bridge_touchdown_points(spec);
    emit_approach_ramp(&mut parts, map, &layout, spec, start_touch, spec.start, 0);
    emit_approach_ramp(
        &mut parts,
        map,
        &layout,
        spec,
        end_touch,
        spec.end,
        MAIN_SPAN_SEGS,
    );

    emit_abutment(
        &mut parts.stone_structure,
        map,
        &layout,
        spec,
        layout.sx,
        layout.sz,
    );
    emit_abutment(
        &mut parts.stone_structure,
        map,
        &layout,
        spec,
        layout.ex,
        layout.ez,
    );

    let pier_ts: &[f32] = if layout.span_len_m >= PIER_MIN_SPAN_WIDE_M {
        &[0.28, 0.72]
    } else {
        &[0.22, 0.78]
    };
    for &t in pier_ts {
        let px = lerp(layout.sx, layout.ex, t);
        let pz = lerp(layout.sz, layout.ez, t);
        let deck_top_y = IslandMap::river_bridge_deck_y(spec, t) + RIVER_BRIDGE_DECK_TOP_OFFSET_M;
        emit_tapered_pier(&mut parts.stone_structure, map, &layout, spec, px, pz, deck_top_y);
    }

    // Apply clean world-space planar-XZ UVs on deck/shoulder buffers so asphalt textures never stretch.
    for buf in [&mut parts.deck, &mut parts.orange_shoulders] {
        for (uv, pos) in buf.uvs.iter_mut().zip(buf.positions.iter()) {
            *uv = [pos[0] / UV_METERS_PER_TILE, pos[2] / UV_METERS_PER_TILE];
        }
    }

    parts
}

/// Build pure-Rust geometry and collision payloads for every standalone bridge in `map.river_bridges`.
pub fn build_river_bridges_parts(map: &IslandMap) -> Vec<RiverBridgeParts> {
    map.river_bridges
        .iter()
        .map(|spec| build_river_bridge_parts(map, spec))
        .collect()
}

fn spawn_bridge_mesh(
    parent: &mut Gd<Node3D>,
    name: &str,
    mut buf: MeshBuffer,
    mat: &Gd<Material>,
    origin: [f32; 3],
    cast_shadow: bool,
    vis_range_end_m: f32,
) {
    if buf.is_empty() {
        return;
    }
    let center = buf.recenter_to_origin();
    let mesh = buf.to_array_mesh();
    let mut mi = MeshInstance3D::new_alloc();
    mi.set_name(name);
    mi.set_position(Vector3::new(
        center[0] - origin[0],
        center[1] - origin[1],
        center[2] - origin[2],
    ));
    mi.set_mesh(&mesh);
    mi.set_material_override(mat);
    if !cast_shadow {
        mi.set_cast_shadows_setting(ShadowCastingSetting::OFF);
    }
    mi.set_visibility_range_end(vis_range_end_m);
    parent.add_child(&mi);
}

fn node_ident_from_name(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for token in name.split(|c: char| !c.is_ascii_alphanumeric()) {
        if token.is_empty() {
            continue;
        }
        let mut chars = token.chars();
        if let Some(first) = chars.next() {
            out.push(first.to_ascii_uppercase());
            out.extend(chars);
        }
    }
    if out.is_empty() {
        out.push_str("RiverBridge");
    }
    out
}

/// Build an editor-editable standalone `Node3D` river bridge scene centered at its midpoint world origin.
pub fn build_river_bridge_scene(
    map: &IslandMap,
    spec: &RiverBridgeSpec,
    mats: &MaterialPalette,
) -> Result<Gd<Node3D>, String> {
    let parts = build_river_bridge_parts(map, spec);
    if parts.deck.is_empty() || parts.stone_structure.is_empty() {
        return Err(format!("River bridge '{}' generated empty geometry", spec.name));
    }

    let origin = parts.origin;
    let mut root = Node3D::new_alloc();
    root.set_name(&node_ident_from_name(spec.name));
    root.set_position(Vector3::new(origin[0], origin[1], origin[2]));

    let asphalt_m: Gd<Material> = mats.asphalt.clone().upcast();
    let orange_m: Gd<Material> = mats.highway_orange.clone().upcast();
    let yellow_m: Gd<Material> = mats.road_stripe_yellow.clone().upcast();
    let white_m: Gd<Material> = mats.road_edge_white.clone().upcast();
    let curb_m: Gd<Material> = mats.sidewalk.clone().upcast();
    let steel_m: Gd<Material> = mats.steel.clone().upcast();
    let stone_m: Gd<Material> = mats.stone.clone().upcast();

    spawn_bridge_mesh(&mut root, "Deck", parts.deck, &asphalt_m, origin, true, DECK_VIS_RANGE_END_M);
    spawn_bridge_mesh(
        &mut root,
        "OrangeShoulders",
        parts.orange_shoulders,
        &orange_m,
        origin,
        false,
        DECK_VIS_RANGE_END_M,
    );
    spawn_bridge_mesh(
        &mut root,
        "CenterStripes",
        parts.center_stripes,
        &yellow_m,
        origin,
        false,
        DETAIL_VIS_RANGE_END_M,
    );
    spawn_bridge_mesh(
        &mut root,
        "EdgeLines",
        parts.edge_lines,
        &white_m,
        origin,
        false,
        DETAIL_VIS_RANGE_END_M,
    );
    spawn_bridge_mesh(&mut root, "CurbsAndParapets", parts.curbs, &curb_m, origin, true, STRUCTURE_VIS_RANGE_END_M);
    spawn_bridge_mesh(&mut root, "Guardrails", parts.guardrails, &steel_m, origin, false, DETAIL_VIS_RANGE_END_M);
    spawn_bridge_mesh(
        &mut root,
        "StoneStructure",
        parts.stone_structure,
        &stone_m,
        origin,
        true,
        STRUCTURE_VIS_RANGE_END_M,
    );

    let mut body = StaticBody3D::new_alloc();
    body.set_name("BridgeBody");
    body.set_collision_layer(COLLISION_LAYER_WORLD);
    body.set_collision_mask(COLLISION_LAYER_WORLD);
    for (i, col) in parts.colliders.iter().enumerate() {
        let mut shape = BoxShape3D::new_gd();
        shape.set_size(Vector3::new(col.size[0], col.size[1], col.size[2]));
        let mut cs = CollisionShape3D::new_alloc();
        cs.set_name(&format!("Col_{:02}", i + 1));
        cs.set_shape(&shape);
        cs.set_position(Vector3::new(
            col.center[0] - origin[0],
            col.center[1] - origin[1],
            col.center[2] - origin[2],
        ));
        cs.set_rotation(Vector3::new(col.rot_yxz[0], col.rot_yxz[1], col.rot_yxz[2]));
        body.add_child(&cs);
    }
    root.add_child(&body);
    Ok(root)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    }

    fn normalize3(v: [f32; 3]) -> [f32; 3] {
        let len_sq = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
        if len_sq <= 1e-12 {
            return [0.0, 1.0, 0.0];
        }
        let inv = len_sq.sqrt().recip();
        [v[0] * inv, v[1] * inv, v[2] * inv]
    }

    fn assert_valid_cw(buf: &MeshBuffer, label: &str) {
        if buf.is_empty() {
            return;
        }
        assert_eq!(buf.indices.len() % 3, 0, "{label}: index count not divisible by 3");
        for (i, p) in buf.positions.iter().enumerate() {
            assert!(
                p[0].is_finite() && p[1].is_finite() && p[2].is_finite(),
                "{label}: non-finite vertex {i}: {p:?}"
            );
        }
        for tri in buf.indices.chunks_exact(3) {
            let p0 = buf.positions[tri[0] as usize];
            let p1 = buf.positions[tri[1] as usize];
            let p2 = buf.positions[tri[2] as usize];
            let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
            let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
            let face = cross3(e1, e2);
            let n0 = buf.normals[tri[0] as usize];
            let n1 = buf.normals[tri[1] as usize];
            let n2 = buf.normals[tri[2] as usize];
            let avg_n = normalize3([n0[0] + n1[0] + n2[0], n0[1] + n1[1] + n2[1], n0[2] + n1[2] + n2[2]]);
            let d = face[0] * avg_n[0] + face[1] * avg_n[1] + face[2] * avg_n[2];
            assert!(d < -1e-6, "{label}: triangle {tri:?} not Godot CW (dot={d})");
        }
    }

    #[test]
    fn all_river_bridges_have_valid_cw_geometry_colliders_and_water_clearance() {
        let map = IslandMap::new();
        let all = build_river_bridges_parts(&map);
        assert_eq!(all.len(), map.river_bridges.len());
        assert_eq!(all.len(), 3);

        for (spec, parts) in map.river_bridges.iter().zip(all.iter()) {
            assert!(!parts.deck.is_empty(), "{}: empty deck", spec.name);
            assert!(!parts.curbs.is_empty(), "{}: empty curbs/parapets", spec.name);
            assert!(!parts.guardrails.is_empty(), "{}: empty guardrails", spec.name);
            assert!(!parts.stone_structure.is_empty(), "{}: empty piers/abutments", spec.name);
            assert!(!parts.center_stripes.is_empty(), "{}: empty center stripes", spec.name);
            assert!(!parts.colliders.is_empty(), "{}: empty colliders", spec.name);
            if spec.is_highway {
                assert!(!parts.orange_shoulders.is_empty(), "{}: highway bridge missing orange shoulders", spec.name);
                assert!(!parts.edge_lines.is_empty(), "{}: highway bridge missing edge lines", spec.name);
            }

            for (i, buf) in parts.all_buffers().into_iter().enumerate() {
                assert_valid_cw(buf, &format!("{}.buf[{i}]", spec.slug));
            }
            for col in &parts.colliders {
                assert!(
                    col.center.iter().all(|v| v.is_finite())
                        && col.size.iter().all(|v| v.is_finite() && *v > 0.0)
                        && col.rot_yxz.iter().all(|v| v.is_finite()),
                    "{}: invalid collider {col:?}",
                    spec.slug
                );
            }

            // Midspan driving deck must clear river water surface cleanly.
            let mx = (spec.start[0] + spec.end[0]) * 0.5;
            let mz = (spec.start[1] + spec.end[1]) * 0.5;
            let water_y = map.river_water_y(mx, mz);
            let deck_mid_y = IslandMap::river_bridge_deck_y(spec, 0.5) + RIVER_BRIDGE_DECK_TOP_OFFSET_M;
            let deck_bot_y = deck_mid_y - RIVER_BRIDGE_DECK_THICKNESS_M;
            assert!(
                deck_bot_y > water_y + 1.5,
                "{}: soffit {deck_bot_y:.2} too close to water {water_y:.2}",
                spec.name
            );
        }
    }

    #[test]
    fn river_bridge_approach_ramps_clear_bank_terrain_across_deck_width() {
        let map = IslandMap::new();
        let all = build_river_bridges_parts(&map);
        for (spec, parts) in map.river_bridges.iter().zip(all.iter()) {
            let dx = spec.end[0] - spec.start[0];
            let dz = spec.end[1] - spec.start[1];
            let len = dx.hypot(dz).max(1.0);
            let rx = -(dz / len);
            let rz = dx / len;
            for col in &parts.colliders {
                // Only inspect deck collider slabs (width >= road_edge * 2).
                if col.size[0] < spec.half_width {
                    continue;
                }
                let (sin_p, cos_p) = col.rot_yxz[0].sin_cos();
                let top_mid_y = col.center[1] + col.size[1] * 0.5 * cos_p;
                let half_lat = col.size[0] * 0.5;
                for lat in [-half_lat, 0.0, half_lat] {
                    let sx = col.center[0] + rx * lat;
                    let sz = col.center[2] + rz * lat;
                    let bank_y = sample_terrain_mesh_y(&map, sx, sz);
                    // Sample slope adjustment only within ±half_len; allow tiny rounding margin.
                    let max_slope_drop = col.size[2] * 0.5 * sin_p.abs();
                    assert!(
                        top_mid_y + max_slope_drop >= bank_y,
                        "{}: deck at ({sx:.1},{sz:.1}) top={top_mid_y:.3} buried below bank {bank_y:.3}",
                        spec.name
                    );
                }
            }
        }
    }
}
