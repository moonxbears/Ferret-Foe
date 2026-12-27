//! Permanent spatial placement invariant test suite for the `4.0 × 2.2 km` island.
//!
//! Enforces that roads, rails, stations, bridges, seawalls/boardwalks, landmarks, skyline spires
//! (including full rotated plinths), all 7 static districts (including front entry ramps),
//! batched natural dressing, activities, vehicles, road mesh geometry (intersection curb/sidewalk
//! trimming, stripe cleanliness, and terrain vertical parity), city grid connectivity, and
//! navigation graphs satisfy strict canonical invariants with zero overlaps or regressions.

use crate::game::activities::compute_world_activities;
use crate::physics::vehicles::{SHOWCASE_ANCHOR_XZ, showcase_slot_xz};
use crate::world::baker::{
    bay_bridge_approach_profile, rail_station_anchor_y, skyline_tower_placement_y,
};
use crate::world::buildings::exterior_meshes::exterior_accessories_for_spec;
use crate::world::buildings::{
    BusinessBuildingStyle, business_building_spec, skyline_tower_spec,
};
use crate::world::catalog::companions::FARM_SHED_SILO_COMPANIONS;
use crate::world::caves::SECRET_SITES;
use crate::world::districts::{
    BuildingFootprintIndex, DistrictItemKind, DistrictItemPlacement, SKYLINE_SPIRES,
    compute_district_layouts, ground_and_check_exterior_accessory,
};
use crate::world::mesh_cache::RAIL_STATION_SKIRT_BOTTOM_M;
use crate::world::dressing::{
    DressingKind, compute_world_dressing, footprint_sample_points, in_any_pond,
    parked_vehicle_positions,
};
use crate::world::landmarks::{LANDMARKS, LandmarkId};
use crate::world::map::coastline::{channel_center_x, open_polyline_len, polyline_dist, segment_dist};
use crate::world::map::networks::{
    BRIDGE_APPROACH_LEN_M, NORTH_HIGHWAY_TURNAROUND_RADIUS_M, STATION_HALF_L_M, STATION_HALF_W_M,
    bridge_touchdown_points,
};
use crate::world::map::{
    BridgeSpec, IslandMap, MEGA_GRID_ANGLE_RAD, RAIL_BALLAST_HALF_W_M, RiverBridgeSpec,
    RoadCorridorKind, SKYLINE_SPIRE_PLINTH_EXTRA_M, SKYLINE_SPIRE_YAW_RAD,
    URBAN_GRID_ANGLE_RAD, corridor_profile, lerp,
};
use crate::world::mesh_batch::MeshBuffer;
use crate::world::pedestrian_paths::PedestrianGraph;
use crate::world::rail_mesh::{build_rail_network_parts, crossing_deck_top_y_at};
use crate::world::river_bridge_mesh::{
    RIVER_BRIDGE_DECK_THICKNESS_M, RIVER_BRIDGE_DECK_TOP_OFFSET_M, build_river_bridges_parts,
};
use crate::world::road_graph::RoadGraph;
use crate::world::road_mesh::{RoadNetworkParts, build_road_network_parts};
use crate::world::terrain_chunk::{
    STATIC_TILE_RES, STATIC_TILE_SIZE_M, in_museum_bay_sightline_wedge,
};
use std::collections::{HashMap, HashSet};
use std::f32::consts::FRAC_PI_2;

const ROAD_SEARCH_PAD_M: f32 = 40.0;
const CURB_INTO_ASPHALT_TOL_M: f32 = 0.06;
const SIDEWALK_INTO_ASPHALT_TOL_M: f32 = 0.0;
const STRIPE_CROSSING_INSET_M: f32 = 0.35;
const STRIPE_CROSS_ANGLE_COS_MAX: f32 = 0.866; // > 30 deg crossing
const ASPHALT_SUBMERGE_TOL_M: f32 = 0.02;
const TERRAIN_POKE_TOL_M: f32 = 0.005;
const TERRAIN_GRID_STEP_M: f32 = STATIC_TILE_SIZE_M / STATIC_TILE_RES as f32;
const ASPHALT_MAX_FLOAT_ABOVE_TERRAIN_M: f32 = 0.65;
const COVERED_BRIDGE_AUDIT_SKIP_R_M: f32 = 24.0;
const RIVER_BRIDGE_AUDIT_PAD_M: f32 = 14.0;
const RIVER_BRIDGE_MIN_SOFFIT_CLEAR_M: f32 = 1.5;
const RIVER_BRIDGE_FOOTING_CLEAR_M: f32 = 2.0;
const MIN_GRID_POLYLINE_LEN_M: f32 = 40.0;
const GRID_AXIS_ANGLE_TOL_RAD: f32 = 0.03;
const BUILDING_YAW_TOL_RAD: f32 = 0.02;
const URBAN_GRID_CONNECT_PAD_M: f32 = 3.5;
const DOOR_TO_STREET_MAX_M: f32 = 22.0;
const RAIL_CROSSING_DECK_THICK_M: f32 = 0.16;
const RAIL_CROSSING_HALF_W_M: f32 = 2.3;
const RAIL_CROSSING_HALF_L_M: f32 = 4.5;
const RAIL_CROSSING_CORNER_PROUD_MIN_M: f32 = 0.004;
const RAIL_CROSSING_PROUD_MIN_M: f32 = 0.005;
const RAIL_HEAD_ABOVE_CROSSING_MIN_M: f32 = 0.020;
const RAIL_TIE_WIDTH_M: f32 = 3.15;
const RAIL_TIE_HALF_HEIGHT_M: f32 = 0.11;
const RAIL_CLEAR_DRESSING_LOW_M: f32 = RAIL_BALLAST_HALF_W_M + 1.0;
const RAIL_CLEAR_DRESSING_TALL_M: f32 = RAIL_BALLAST_HALF_W_M + 2.0;
const FARM_SILO_RADIUS_M: f32 = 1.85;
const BOLLARD_RIM_MIN_DY_M: f32 = -0.15;
const BOLLARD_RIM_MAX_DY_M: f32 = 0.10;
const STATION_DECK_OFFSET_M: f32 = 0.87;

#[derive(Clone, Copy)]
struct Obb2 {
    cx: f32,
    cz: f32,
    hx: f32,
    hz: f32,
    yaw: f32,
}

impl Obb2 {
    fn axes(self) -> ([f32; 2], [f32; 2]) {
        let (s, c) = self.yaw.sin_cos();
        ([c, -s], [s, c])
    }

    fn world_pt(self, lx: f32, lz: f32) -> [f32; 2] {
        let (ax, az) = self.axes();
        [
            self.cx + lx * ax[0] + lz * az[0],
            self.cz + lx * ax[1] + lz * az[1],
        ]
    }

    fn perimeter_samples(self) -> Vec<[f32; 2]> {
        let mut pts = Vec::with_capacity(13);
        pts.push([self.cx, self.cz]);
        let nx = ((self.hx * 2.0) / 3.5).ceil().max(1.0) as usize;
        let nz = ((self.hz * 2.0) / 3.5).ceil().max(1.0) as usize;
        for i in 0..=nx {
            let lx = -self.hx + (i as f32 / nx as f32) * (self.hx * 2.0);
            pts.push(self.world_pt(lx, -self.hz));
            pts.push(self.world_pt(lx, self.hz));
        }
        for j in 1..nz {
            let lz = -self.hz + (j as f32 / nz as f32) * (self.hz * 2.0);
            pts.push(self.world_pt(-self.hx, lz));
            pts.push(self.world_pt(self.hx, lz));
        }
        pts
    }

    fn overlaps(self, other: Obb2, margin_m: f32) -> bool {
        let a_hx = (self.hx + margin_m).max(0.05);
        let a_hz = (self.hz + margin_m).max(0.05);
        let b_hx = other.hx.max(0.05);
        let b_hz = other.hz.max(0.05);
        let dx = other.cx - self.cx;
        let dz = other.cz - self.cz;
        let max_r = a_hx.hypot(a_hz) + b_hx.hypot(b_hz);
        if dx * dx + dz * dz >= max_r * max_r {
            return false;
        }
        let (ax, az) = self.axes();
        let (bx, bz) = other.axes();
        let dot = |u: [f32; 2], v: [f32; 2]| u[0] * v[0] + u[1] * v[1];
        for axis in [ax, az, bx, bz] {
            let dist = (dx * axis[0] + dz * axis[1]).abs();
            let ra = a_hx * dot(ax, axis).abs() + a_hz * dot(az, axis).abs();
            let rb = b_hx * dot(bx, axis).abs() + b_hz * dot(bz, axis).abs();
            if dist >= ra + rb {
                return false;
            }
        }
        true
    }

    fn contains_point_within(self, x: f32, z: f32, pad_m: f32) -> bool {
        let dx = x - self.cx;
        let dz = z - self.cz;
        let (ax, az) = self.axes();
        let lx = (dx * ax[0] + dz * ax[1]).abs();
        let lz = (dx * az[0] + dz * az[1]).abs();
        lx < self.hx + pad_m && lz < self.hz + pad_m
    }

    fn signed_point_distance(self, x: f32, z: f32) -> f32 {
        let dx = x - self.cx;
        let dz = z - self.cz;
        let (ax, az) = self.axes();
        let lx = (dx * ax[0] + dz * ax[1]).abs() - self.hx;
        let lz = (dx * az[0] + dz * az[1]).abs() - self.hz;
        let out_x = lx.max(0.0);
        let out_z = lz.max(0.0);
        let out_d = out_x.hypot(out_z);
        if out_d > 0.0 {
            out_d
        } else {
            lx.max(lz)
        }
    }
}

struct UnionFind {
    parent: Vec<usize>,
}

impl UnionFind {
    fn new(n: usize) -> Self {
        Self {
            parent: (0..n).collect(),
        }
    }

    fn find(&mut self, mut x: usize) -> usize {
        while self.parent[x] != x {
            let p = self.parent[x];
            self.parent[x] = self.parent[p];
            x = p;
        }
        x
    }

    fn union(&mut self, a: usize, b: usize) {
        let ra = self.find(a);
        let rb = self.find(b);
        if ra != rb {
            self.parent[rb] = ra;
        }
    }
}

fn station_obbs(map: &IslandMap) -> Vec<(&'static str, Obb2)> {
    map.stations
        .iter()
        .map(|st| {
            (
                st.name,
                Obb2 {
                    cx: st.plat_x,
                    cz: st.plat_z,
                    hx: STATION_HALF_W_M,
                    hz: STATION_HALF_L_M,
                    yaw: st.plat_yaw_rad,
                },
            )
        })
        .collect()
}

fn spire_plinth_obb(sx: f32, sz: f32, sw: f32) -> Obb2 {
    let half = (sw + SKYLINE_SPIRE_PLINTH_EXTRA_M) * 0.5;
    Obb2 {
        cx: sx,
        cz: sz,
        hx: half,
        hz: half,
        yaw: SKYLINE_SPIRE_YAW_RAD,
    }
}

fn spire_plinth_obbs() -> Vec<(usize, Obb2)> {
    SKYLINE_SPIRES
        .iter()
        .enumerate()
        .map(|(i, &(sx, sz, sw, _))| (i + 1, spire_plinth_obb(sx, sz, sw)))
        .collect()
}

fn item_obb(it: &DistrictItemPlacement) -> Obb2 {
    let he = it.kind.footprint_half_extents();
    Obb2 {
        cx: it.x,
        cz: it.z,
        hx: he[0] * it.scale,
        hz: he[1] * it.scale,
        yaw: it.yaw_rad,
    }
}

/// Exact front entry ramp OBB matching `mesh_cache.rs` (`width = door_w_m + 0.40`, `z = hd..hd+ramp_depth_m`).
fn building_ramp_obb(it: &DistrictItemPlacement) -> Option<Obb2> {
    let c = it.kind.shell_cavity()?;
    let he = it.kind.footprint_half_extents();
    let hd = he[1] * it.scale;
    let ramp_d = c.ramp_depth_m * it.scale;
    let ramp_hw = (c.door_w_m + 0.40) * 0.5 * it.scale;
    let base = item_obb(it);
    let [cx, cz] = base.world_pt(0.0, hd + ramp_d * 0.5);
    Some(Obb2 {
        cx,
        cz,
        hx: ramp_hw,
        hz: ramp_d * 0.5,
        yaw: it.yaw_rad,
    })
}

fn landmark_local_xz(id: LandmarkId, lx: f32, lz: f32) -> [f32; 2] {
    let sp = id.spec();
    let (sy, cy) = sp.yaw.sin_cos();
    [sp.x + lx * cy + lz * sy, sp.z - lx * sy + lz * cy]
}

fn nearest_road_edge_clearance(map: &IslandMap, x: f32, z: f32) -> (f32, RoadCorridorKind) {
    map.road_corridor
        .query_outer_clearance(x, z, ROAD_SEARCH_PAD_M)
}

fn is_inside_bridge_span(bridges: &[BridgeSpec; 3], x: f32, z: f32) -> bool {
    for b in bridges {
        let dx = b.end[0] - b.start[0];
        let dz = b.end[1] - b.start[1];
        let span_len = dx.hypot(dz).max(1.0);
        let ux = dx / span_len;
        let uz = dz / span_len;
        let rx = x - b.start[0];
        let rz = z - b.start[1];
        let s_m = rx * ux + rz * uz;
        if s_m < -BRIDGE_APPROACH_LEN_M - 1.0 || s_m > span_len + BRIDGE_APPROACH_LEN_M + 1.0 {
            continue;
        }
        let lat_m = (rx * (-uz) + rz * ux).abs();
        if lat_m < b.half_width + 6.5 {
            return true;
        }
    }
    false
}

fn is_inside_river_bridge_span(river_bridges: &[RiverBridgeSpec], x: f32, z: f32) -> bool {
    for rb in river_bridges {
        let (ts, te) = IslandMap::river_bridge_touchdown_points(rb);
        if segment_dist(ts, te, x, z) < rb.half_width + 6.5 {
            return true;
        }
    }
    false
}

fn is_inside_covered_bridge(x: f32, z: f32) -> bool {
    let sp = LandmarkId::CoveredBridge.spec();
    (x - sp.x).hypot(z - sp.z) < COVERED_BRIDGE_AUDIT_SKIP_R_M
}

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

fn assert_buffer_finite_cw(buf: &MeshBuffer, label: &str) {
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

fn assert_standalone_road_object_hygiene(map: &IslandMap, parts: &RoadNetworkParts) {
    assert_eq!(parts.secondary_roads.len(), map.secondary_roads.len());
    assert_eq!(parts.secondary_roads.len(), map.secondary_road_meta.len());
    let mut sec_slugs = HashSet::new();
    let mut sec_names = HashSet::new();
    for sec in &parts.secondary_roads {
        assert!(!sec.name.trim().is_empty(), "secondary road missing name");
        assert!(!sec.slug.trim().is_empty(), "secondary road missing slug");
        assert!(sec_slugs.insert(sec.slug.as_str()), "duplicate secondary road slug {}", sec.slug);
        assert!(sec_names.insert(sec.name.as_str()), "duplicate secondary road name {}", sec.name);
    }

    for (label, streets, specs) in [
        ("urban_grid_streets", &parts.urban_grid_streets, &map.urban_grid_streets),
        ("mega_grid_streets", &parts.mega_grid_streets, &map.mega_grid_streets),
    ] {
        assert_eq!(streets.len(), specs.len(), "{label} count mismatch");
        let mut slugs = HashSet::new();
        let mut names = HashSet::new();
        for st in streets {
            assert!(!st.name.trim().is_empty(), "{label} missing name");
            assert!(!st.slug.trim().is_empty(), "{label} missing slug");
            assert!(slugs.insert(st.slug.as_str()), "duplicate {label} slug {}", st.slug);
            assert!(names.insert(st.name.as_str()), "duplicate {label} name {}", st.name);
        }
    }

    assert_eq!(parts.cul_de_sacs.collectors.len(), map.culdesac_collectors.len());
    let mut col_indices = HashSet::new();
    for col in &parts.cul_de_sacs.collectors {
        assert!(col_indices.insert(col.index), "duplicate collector index {}", col.index);
    }

    assert_eq!(parts.cul_de_sacs.units.len(), map.culdesac_stems.len());
    assert_eq!(parts.cul_de_sacs.units.len(), map.culdesac_bulbs.len());
    let mut unit_indices = HashSet::new();
    for unit in &parts.cul_de_sacs.units {
        assert!(unit_indices.insert(unit.index), "duplicate cul-de-sac unit index {}", unit.index);
    }
}

fn assert_standalone_river_bridges_valid(map: &IslandMap) {
    let river_bridges = build_river_bridges_parts(map);
    assert!(!map.river_bridges.is_empty(), "expected standalone river bridges");
    assert_eq!(river_bridges.len(), map.river_bridges.len());
    let mut slugs = HashSet::new();
    let mut names = HashSet::new();
    for (spec, parts) in map.river_bridges.iter().zip(river_bridges.iter()) {
        assert!(!spec.slug.trim().is_empty(), "river bridge missing slug");
        assert!(!spec.name.trim().is_empty(), "river bridge missing name");
        assert!(slugs.insert(spec.slug), "duplicate river bridge slug {}", spec.slug);
        assert!(names.insert(spec.name), "duplicate river bridge name {}", spec.name);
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
            assert_buffer_finite_cw(buf, &format!("{}.buf[{i}]", spec.slug));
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
        let mx = (spec.start[0] + spec.end[0]) * 0.5;
        let mz = (spec.start[1] + spec.end[1]) * 0.5;
        let water_y = map.river_water_y(mx, mz);
        let deck_mid_y = IslandMap::river_bridge_deck_y(spec, 0.5) + RIVER_BRIDGE_DECK_TOP_OFFSET_M;
        let deck_bot_y = deck_mid_y - RIVER_BRIDGE_DECK_THICKNESS_M;
        assert!(
            deck_bot_y > water_y + RIVER_BRIDGE_MIN_SOFFIT_CLEAR_M,
            "{}: soffit {deck_bot_y:.2}m too close to river_water_y {water_y:.2}m",
            spec.name
        );
    }
}

fn sample_polyline_dense(pts: &[[f32; 2]], max_step_m: f32) -> Vec<[f32; 2]> {
    let mut out = Vec::new();
    for w in pts.windows(2) {
        let a = w[0];
        let b = w[1];
        let len = (b[0] - a[0]).hypot(b[1] - a[1]);
        let steps = (len / max_step_m).ceil().max(1.0) as usize;
        for s in 0..steps {
            let t = s as f32 / steps as f32;
            out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
        }
    }
    if let Some(&last) = pts.last() {
        out.push(last);
    }
    out
}

fn polyline_min_obb_dist(pts: &[[f32; 2]], obb: Obb2) -> f32 {
    let mut best = f32::INFINITY;
    for p in sample_polyline_dense(pts, 2.0) {
        best = best.min(obb.signed_point_distance(p[0], p[1]));
    }
    best
}

fn angle_mod_right(angle_rad: f32) -> f32 {
    let mut a = angle_rad.rem_euclid(FRAC_PI_2);
    if a > FRAC_PI_2 * 0.5 {
        a -= FRAC_PI_2;
    }
    a.abs()
}

fn segments_intersect_or_close(a: [f32; 2], b: [f32; 2], c: [f32; 2], d: [f32; 2], tol_m: f32) -> bool {
    let orient = |p: [f32; 2], q: [f32; 2], r: [f32; 2]| {
        (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])
    };
    let o1 = orient(a, b, c);
    let o2 = orient(a, b, d);
    let o3 = orient(c, d, a);
    let o4 = orient(c, d, b);
    if ((o1 > 0.0 && o2 < 0.0) || (o1 < 0.0 && o2 > 0.0))
        && ((o3 > 0.0 && o4 < 0.0) || (o3 < 0.0 && o4 > 0.0))
    {
        return true;
    }
    segment_dist(a, b, c[0], c[1]) <= tol_m
        || segment_dist(a, b, d[0], d[1]) <= tol_m
        || segment_dist(c, d, a[0], a[1]) <= tol_m
        || segment_dist(c, d, b[0], b[1]) <= tol_m
}

fn polylines_connect(a: &[[f32; 2]], b: &[[f32; 2]], tol_m: f32) -> bool {
    for wa in a.windows(2) {
        for wb in b.windows(2) {
            if segments_intersect_or_close(wa[0], wa[1], wb[0], wb[1], tol_m) {
                return true;
            }
        }
    }
    false
}

fn is_inside_crossing_intersection(map: &IslandMap, x: f32, z: f32, inset_m: f32) -> bool {
    struct HitSeg {
        a: [f32; 2],
        b: [f32; 2],
        dir: [f32; 2],
        kind: RoadCorridorKind,
    }
    let mut hits: Vec<HitSeg> = Vec::new();
    map.road_corridor.for_each_in_rect(
        x - 1.0,
        z - 1.0,
        x + 1.0,
        z + 1.0,
        |seg| {
            let lim = (seg.asphalt_half_w_m - inset_m).max(0.0);
            if segment_dist(seg.a, seg.b, x, z) < lim {
                let dx = seg.b[0] - seg.a[0];
                let dz = seg.b[1] - seg.a[1];
                let len = dx.hypot(dz);
                if len > 1e-4 {
                    hits.push(HitSeg {
                        a: seg.a,
                        b: seg.b,
                        dir: [dx / len, dz / len],
                        kind: seg.kind,
                    });
                }
            }
        },
        |_| {},
    );
    let close = |p: [f32; 2], q: [f32; 2]| (p[0] - q[0]).hypot(p[1] - q[1]) < 0.25;
    for i in 0..hits.len() {
        for j in (i + 1)..hits.len() {
            let hi = &hits[i];
            let hj = &hits[j];
            // Ignore adjacent polyline segments bending around a single road's own curve.
            if hi.kind == hj.kind
                && (close(hi.a, hj.b) || close(hi.b, hj.a) || close(hi.a, hj.a) || close(hi.b, hj.b))
            {
                continue;
            }
            let dot = (hi.dir[0] * hj.dir[0] + hi.dir[1] * hj.dir[1]).abs();
            if dot < STRIPE_CROSS_ANGLE_COS_MAX {
                return true;
            }
        }
    }
    false
}

fn triangle_bary_y_at_xz(a: [f32; 3], b: [f32; 3], c: [f32; 3], x: f32, z: f32) -> Option<f32> {
    let v0x = b[0] - a[0];
    let v0z = b[2] - a[2];
    let v1x = c[0] - a[0];
    let v1z = c[2] - a[2];
    let det = v0x * v1z - v1x * v0z;
    if det.abs() < 1e-6 {
        return None;
    }
    let px = x - a[0];
    let pz = z - a[2];
    let u = (px * v1z - v1x * pz) / det;
    let v = (v0x * pz - px * v0z) / det;
    let w = 1.0 - u - v;
    if u >= -1e-4 && v >= -1e-4 && w >= -1e-4 {
        Some(w * a[1] + u * b[1] + v * c[1])
    } else {
        None
    }
}

/// Exact barycentric height of the baked `6.25 m` `TerrainMesh` / `HeightMapShape3D` triangle
/// matching `terrain_chunk.rs` diagonal `[i00, i10, i11, i00, i11, i01]`.
fn terrain_mesh_height_at(map: &IslandMap, x: f32, z: f32) -> f32 {
    let fx = x / TERRAIN_GRID_STEP_M;
    let fz = z / TERRAIN_GRID_STEP_M;
    let gx = fx.floor();
    let gz = fz.floor();
    let u = fx - gx;
    let v = fz - gz;
    let x0 = gx * TERRAIN_GRID_STEP_M;
    let z0 = gz * TERRAIN_GRID_STEP_M;
    let h00 = map.height(x0, z0);
    let h11 = map.height(x0 + TERRAIN_GRID_STEP_M, z0 + TERRAIN_GRID_STEP_M);
    if u >= v {
        // Triangle (i00, i10, i11)
        let h10 = map.height(x0 + TERRAIN_GRID_STEP_M, z0);
        h00 + u * (h10 - h00) + v * (h11 - h10)
    } else {
        // Triangle (i00, i11, i01)
        let h01 = map.height(x0, z0 + TERRAIN_GRID_STEP_M);
        h00 + u * (h11 - h01) + v * (h01 - h00)
    }
}

/// Exact detached `FarmSilo` OBB matching `FARM_SHED_SILO_COMPANIONS`.
fn farm_silo_obb(it: &DistrictItemPlacement) -> Option<Obb2> {
    if it.kind != DistrictItemKind::FarmSiloShed {
        return None;
    }
    let off = FARM_SHED_SILO_COMPANIONS[0].local_pos_m;
    let base = item_obb(it);
    let [cx, cz] = base.world_pt(off[0] * it.scale, off[2] * it.scale);
    let r = FARM_SILO_RADIUS_M * it.scale;
    Some(Obb2 {
        cx,
        cz,
        hx: r,
        hz: r,
        yaw: it.yaw_rad,
    })
}

/// Sample full interior grid (`step <= step_m`), perimeter, and every `6.25 m` terrain grid vertex
/// inside `obb`, returning `(min_gy, max_gy)` evaluated on `terrain_mesh_height_at`.
fn obb_full_terrain_min_max(map: &IslandMap, obb: Obb2, step_m: f32) -> (f32, f32) {
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    let mut sample = |px: f32, pz: f32| {
        let h = terrain_mesh_height_at(map, px, pz);
        min_y = min_y.min(h);
        max_y = max_y.max(h);
    };
    let nx = ((obb.hx * 2.0) / step_m).ceil().max(1.0) as usize;
    let nz = ((obb.hz * 2.0) / step_m).ceil().max(1.0) as usize;
    for iz in 0..=nz {
        let lz = -obb.hz + (iz as f32 / nz as f32) * (obb.hz * 2.0);
        for ix in 0..=nx {
            let lx = -obb.hx + (ix as f32 / nx as f32) * (obb.hx * 2.0);
            let [px, pz] = obb.world_pt(lx, lz);
            sample(px, pz);
        }
    }
    let bound_r = obb.hx.hypot(obb.hz);
    let gx0 = ((obb.cx - bound_r) / TERRAIN_GRID_STEP_M).floor() as i32;
    let gx1 = ((obb.cx + bound_r) / TERRAIN_GRID_STEP_M).ceil() as i32;
    let gz0 = ((obb.cz - bound_r) / TERRAIN_GRID_STEP_M).floor() as i32;
    let gz1 = ((obb.cz + bound_r) / TERRAIN_GRID_STEP_M).ceil() as i32;
    for gz in gz0..=gz1 {
        let pz = gz as f32 * TERRAIN_GRID_STEP_M;
        for gx in gx0..=gx1 {
            let px = gx as f32 * TERRAIN_GRID_STEP_M;
            if obb.contains_point_within(px, pz, 0.0) {
                sample(px, pz);
            }
        }
    }
    (min_y, max_y)
}

fn collect_terrain_poke_throughs_filtered(
    map: &IslandMap,
    label: &str,
    buf: &MeshBuffer,
    skip_near_rails: bool,
    out: &mut Vec<String>,
) {
    let mut check_pt = |ti: usize, x: f32, z: f32, road_y: f32| {
        if map.land_mask(x, z) <= 0.02
            || is_inside_bridge_span(&map.bridges, x, z)
            || is_inside_river_bridge_span(&map.river_bridges, x, z)
            || is_inside_covered_bridge(x, z)
        {
            return;
        }
        if skip_near_rails && map.rail_dist(x, z) < RAIL_BALLAST_HALF_W_M + 1.0 {
            return;
        }
        let (rd, rw, _) = map.river_dist(x, z);
        if rd < rw + RIVER_BRIDGE_AUDIT_PAD_M {
            return;
        }
        let terr_y = terrain_mesh_height_at(map, x, z);
        if terr_y > road_y + TERRAIN_POKE_TOL_M {
            out.push(format!(
                "{label}.tri{ti} pt({x:.2},{z:.2}) terr_y={terr_y:.3} > road_y={road_y:.3} (+{:.3}m)",
                terr_y - road_y
            ));
        }
    };
    for (ti, tri) in buf.indices.chunks_exact(3).enumerate() {
        let i0 = tri[0] as usize;
        let i1 = tri[1] as usize;
        let i2 = tri[2] as usize;
        if buf.normals[i0][1] < 0.5 || buf.normals[i1][1] < 0.5 || buf.normals[i2][1] < 0.5 {
            continue;
        }
        let a = buf.positions[i0];
        let b = buf.positions[i1];
        let c = buf.positions[i2];
        for v in [a, b, c] {
            check_pt(ti, v[0], v[2], v[1]);
        }
        let min_x = a[0].min(b[0]).min(c[0]);
        let max_x = a[0].max(b[0]).max(c[0]);
        let min_z = a[2].min(b[2]).min(c[2]);
        let max_z = a[2].max(b[2]).max(c[2]);
        let gx0 = (min_x / TERRAIN_GRID_STEP_M).ceil() as i32;
        let gx1 = (max_x / TERRAIN_GRID_STEP_M).floor() as i32;
        let gz0 = (min_z / TERRAIN_GRID_STEP_M).ceil() as i32;
        let gz1 = (max_z / TERRAIN_GRID_STEP_M).floor() as i32;
        for gz in gz0..=gz1 {
            let z = gz as f32 * TERRAIN_GRID_STEP_M;
            for gx in gx0..=gx1 {
                let x = gx as f32 * TERRAIN_GRID_STEP_M;
                if let Some(road_y) = triangle_bary_y_at_xz(a, b, c, x, z) {
                    check_pt(ti, x, z, road_y);
                }
            }
        }
        let steps = ((max_x - min_x).max(max_z - min_z) / 1.5).ceil().clamp(2.0, 6.0) as usize;
        for su in 0..=steps {
            let u = su as f32 / steps as f32;
            for sv in 0..=(steps - su) {
                let v = sv as f32 / steps as f32;
                let w = 1.0 - u - v;
                let x = w * a[0] + u * b[0] + v * c[0];
                let z = w * a[2] + u * b[2] + v * c[2];
                let ry = w * a[1] + u * b[1] + v * c[1];
                check_pt(ti, x, z, ry);
            }
        }
    }
}

fn collect_terrain_poke_throughs(
    map: &IslandMap,
    label: &str,
    buf: &MeshBuffer,
    out: &mut Vec<String>,
) {
    collect_terrain_poke_throughs_filtered(map, label, buf, false, out);
}

fn collect_raw_roads(map: &IslandMap) -> Vec<(String, &[[f32; 2]], RoadCorridorKind)> {
    let mut out = Vec::new();
    out.push(("highway".to_string(), &map.highway[..], RoadCorridorKind::Highway));
    for (i, r) in map.secondary_roads.iter().enumerate() {
        out.push((format!("sec_{i}"), &r[..], map.secondary_road_kind(i)));
    }
    for (i, r) in map.culdesac_collectors.iter().enumerate() {
        out.push((format!("collector_{i}"), &r[..], RoadCorridorKind::Collector));
    }
    for (i, r) in map.culdesac_stems.iter().enumerate() {
        out.push((format!("stem_{i}"), &r[..], RoadCorridorKind::Stem));
    }
    for (i, r) in map.urban_grid_roads.iter().enumerate() {
        out.push((format!("urban_grid_{i}"), &r[..], RoadCorridorKind::UrbanGrid));
    }
    for (i, r) in map.mega_grid_roads.iter().enumerate() {
        out.push((format!("mega_grid_{i}"), &r[..], RoadCorridorKind::MegaGrid));
    }
    out
}

#[test]
fn roads_clear_landmarks_spires_stations_and_stay_dry() {
    let map = IslandMap::new();
    let stations = station_obbs(&map);
    let spires = spire_plinth_obbs();
    let road_parts = build_road_network_parts(&map);
    let raw_roads = collect_raw_roads(&map);

    let hwy_outer_hw = corridor_profile(RoadCorridorKind::Highway).outer_half_w_m();
    let coll_outer_hw = corridor_profile(RoadCorridorKind::Collector).outer_half_w_m();
    let bulb_curb_w = corridor_profile(RoadCorridorKind::Bulb).outer_half_w_m();
    let turn_curb_w = corridor_profile(RoadCorridorKind::Turnaround).outer_half_w_m();

    // 1. Every road polyline (FULL outer corridor incl. shoulder/curb/sidewalk) clears every non-CoveredBridge landmark.
    for (rname, pts, kind) in &raw_roads {
        let outer_hw = corridor_profile(*kind).outer_half_w_m();
        for spec in LANDMARKS.iter() {
            if spec.id == LandmarkId::CoveredBridge {
                continue;
            }
            let d = polyline_dist(pts, spec.x, spec.z, false);
            let clear = spec.id.building_clear_radius_m();
            assert!(
                d - outer_hw >= clear - 0.1,
                "{rname} ({kind:?}) full corridor clips {:?}: edge dist={:.2}m (outer_hw={outer_hw:.2}m) < clear={clear:.1}m",
                spec.id,
                d - outer_hw
            );
        }
    }

    // 2. Skyline spires: rotated plinths (w + 5.4m) mutually disjoint, dry, outside sightline wedge, and clear of all roads & stations.
    for (i, &(id_a, obb_a)) in spires.iter().enumerate() {
        for &(id_b, obb_b) in spires.iter().skip(i + 1) {
            assert!(
                !obb_a.overlaps(obb_b, 0.0),
                "SkylineTower_{id_a:02} plinth overlaps SkylineTower_{id_b:02} plinth"
            );
        }
        for [px, pz] in obb_a.perimeter_samples() {
            assert!(
                map.land_mask(px, pz) > 0.08 && map.height(px, pz) > 1.2,
                "SkylineTower_{id_a:02} plinth wet/low at ({px:.1},{pz:.1})"
            );
            assert!(
                !in_museum_bay_sightline_wedge(px, pz),
                "SkylineTower_{id_a:02} plinth enters Museum->Dome sightline wedge at ({px:.1},{pz:.1})"
            );
            let (rc, rk) = nearest_road_edge_clearance(&map, px, pz);
            assert!(
                rc >= 0.0,
                "SkylineTower_{id_a:02} plinth clips {rk:?} full corridor ({rc:.2}m) at ({px:.1},{pz:.1})"
            );
        }
        for (sname, sobb) in &stations {
            assert!(
                !sobb.overlaps(obb_a, 0.5),
                "SkylineTower_{id_a:02} plinth overlaps station {sname}"
            );
        }
    }

    // 3. All roads clear rail stations & rotated spire plinths with full outer corridor, and stay dry/graded.
    for (rname, pts, kind) in &raw_roads {
        let outer_hw = corridor_profile(*kind).outer_half_w_m();
        let is_grid = matches!(kind, RoadCorridorKind::UrbanGrid | RoadCorridorKind::MegaGrid);
        let is_hwy_or_sec = matches!(
            kind,
            RoadCorridorKind::Highway
                | RoadCorridorKind::SecondaryPaved
                | RoadCorridorKind::SecondarySuburban
                | RoadCorridorKind::SecondaryUrban
        );
        for (sname, sobb) in &stations {
            let d = polyline_min_obb_dist(pts, *sobb);
            assert!(
                d >= outer_hw,
                "{rname} full corridor clips station {sname}: dist={d:.2}m < outer_hw={outer_hw:.2}m"
            );
        }
        for &(sid, sp_obb) in &spires {
            let d = polyline_min_obb_dist(pts, sp_obb);
            assert!(
                d >= outer_hw - 0.05,
                "{rname} full corridor clips SkylineTower_{sid:02} plinth: dist={d:.2}m < outer_hw={outer_hw:.2}m"
            );
        }
        for p in *pts {
            if is_hwy_or_sec
                && (is_inside_bridge_span(&map.bridges, p[0], p[1])
                    || is_inside_covered_bridge(p[0], p[1]))
            {
                continue;
            }
            if is_grid {
                assert!(
                    map.land_mask(p[0], p[1]) > 0.05,
                    "{rname} enters ocean/shore at ({:.1},{:.1})",
                    p[0],
                    p[1]
                );
            }
        }
        if is_grid {
            for w in pts.windows(2) {
                let d = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
                if d < 1.0 {
                    continue;
                }
                let grade = (map.height(w[1][0], w[1][1]) - map.height(w[0][0], w[0][1])).abs() / d;
                assert!(
                    grade <= 0.45,
                    "{rname} too steep ({:.1} deg) at ({:.1},{:.1})",
                    grade.atan().to_degrees(),
                    w[0][0],
                    w[0][1]
                );
            }
        }
    }

    // 4. Frontier trails stay dry and clear of ocean plunges.
    for (i, trail) in map.secondary_roads.iter().enumerate() {
        if map.secondary_road_kind(i) != RoadCorridorKind::FrontierTrail {
            continue;
        }
        for p in trail {
            assert!(
                map.is_land(p[0], p[1]) && map.height(p[0], p[1]) > 1.5,
                "Frontier trail sec_{i} enters ocean/low water at ({:.1},{:.1}) h={:.2}",
                p[0],
                p[1],
                map.height(p[0], p[1])
            );
        }
    }

    // 5. Cul-de-sac bulbs & north turnaround clear landmarks, spires, stations, each other, and collectors.
    for (i, b) in map.culdesac_bulbs.iter().enumerate() {
        let outer_r = b.radius_m + bulb_curb_w;
        for spec in LANDMARKS.iter() {
            let d = (b.x - spec.x).hypot(b.z - spec.z);
            let clear = spec.id.building_clear_radius_m();
            assert!(
                d - outer_r >= clear - 0.1,
                "culdesac_bulb[{i}] clips {:?}: d={d:.2}m outer_r={outer_r:.2}m clear={clear:.1}m",
                spec.id
            );
        }
        for (j, b2) in map.culdesac_bulbs.iter().enumerate().skip(i + 1) {
            let d = (b.x - b2.x).hypot(b.z - b2.z);
            assert!(
                d >= b.radius_m + b2.radius_m + 2.0,
                "culdesac_bulb[{i}] overlaps culdesac_bulb[{j}] (d={d:.1}m)"
            );
        }
        for (ci, coll) in map.culdesac_collectors.iter().enumerate() {
            let d = polyline_dist(coll, b.x, b.z, false);
            assert!(
                d >= b.radius_m + coll_outer_hw - 2.0,
                "culdesac_bulb[{i}] overlaps collector[{ci}] (d={d:.1}m < {:.1}m)",
                b.radius_m + coll_outer_hw - 2.0
            );
        }
    }
    if let Some(h0) = map.highway.first() {
        let turn_r = NORTH_HIGHWAY_TURNAROUND_RADIUS_M + turn_curb_w;
        for spec in LANDMARKS.iter() {
            let d = (h0[0] - spec.x).hypot(h0[1] - spec.z);
            assert!(
                d - turn_r >= spec.id.building_clear_radius_m() - 0.1,
                "north_turnaround clips {:?} (d={d:.1}m)",
                spec.id
            );
        }
        for (sname, sobb) in &stations {
            assert!(
                sobb.signed_point_distance(h0[0], h0[1]) >= turn_r,
                "north_turnaround clips station {sname}"
            );
        }
        assert!(hwy_outer_hw >= 8.0);
    }

    // 6. Boardwalk segments clear every landmark footprint (including BoardwalkMarina).
    for (bi, bw) in road_parts.urban_boardwalk.iter().enumerate() {
        for v in &bw.positions {
            for spec in LANDMARKS.iter() {
                let d = (v[0] - spec.x).hypot(v[2] - spec.z);
                assert!(
                    d >= spec.id.building_clear_radius_m() - 1.0,
                    "Boardwalk section {bi} penetrates {:?} at ({:.1},{:.1}): d={d:.1}m",
                    spec.id,
                    v[0],
                    v[2]
                );
            }
        }
    }

    // 7. Standalone river bridges and standalone road object collections satisfy geometry & hygiene invariants.
    assert_standalone_road_object_hygiene(&map, &road_parts);
    assert_standalone_river_bridges_valid(&map);
}

#[test]
fn rails_and_stations_clear_landmarks_spires_bridges_roads_and_water() {
    let map = IslandMap::new();
    let stations = station_obbs(&map);
    let spires = spire_plinth_obbs();
    let rail_parts = build_rail_network_parts(&map);

    // 1. Closed rail loops stay on dry land and clear landmarks, rotated spire plinths, and bay bridges.
    for (rname, pts) in [("rail_main", &map.rail_main), ("rail_mega", &map.rail_mega)] {
        for p in pts {
            assert!(
                map.is_land(p[0], p[1]),
                "{rname} enters ocean at ({:.1},{:.1})",
                p[0],
                p[1]
            );
            for spec in LANDMARKS.iter() {
                let d = (p[0] - spec.x).hypot(p[1] - spec.z);
                let min_d = spec.id.building_clear_radius_m() + RAIL_BALLAST_HALF_W_M - 0.5;
                assert!(
                    d >= min_d,
                    "{rname} clips {:?} at ({:.1},{:.1}): d={d:.1}m < {min_d:.1}m",
                    spec.id,
                    p[0],
                    p[1]
                );
            }
            for &(sid, sp_obb) in &spires {
                let d = sp_obb.signed_point_distance(p[0], p[1]);
                assert!(
                    d >= RAIL_BALLAST_HALF_W_M,
                    "{rname} clips SkylineTower_{sid:02} plinth at ({:.1},{:.1}): d={d:.2}m",
                    p[0],
                    p[1]
                );
            }
            for b in &map.bridges {
                let (ts, te) = bridge_touchdown_points(b);
                let d = segment_dist(ts, te, p[0], p[1]);
                assert!(
                    d >= b.half_width + 3.5,
                    "{rname} clips bay bridge {} at ({:.1},{:.1}): d={d:.1}m",
                    b.name,
                    p[0],
                    p[1]
                );
            }
        }
    }

    // 2. All 10 canonical rail stations sit dry, clear of FULL road corridors, landmarks, and spire plinths.
    assert_eq!(map.stations.len(), 10);
    for (st, (_, sobb)) in map.stations.iter().zip(&stations) {
        for [px, pz] in sobb.perimeter_samples() {
            assert!(
                map.is_land(px, pz) && map.height(px, pz) > 1.0,
                "station {} perimeter wet/low at ({px:.1},{pz:.1})",
                st.name
            );
            let (rc, rk) = nearest_road_edge_clearance(&map, px, pz);
            assert!(
                rc >= 2.0,
                "station {} too close to {rk:?} full corridor ({rc:.1}m) at ({px:.1},{pz:.1})",
                st.name
            );
        }
        for spec in LANDMARKS.iter() {
            let d = (sobb.cx - spec.x).hypot(sobb.cz - spec.z);
            assert!(
                d >= spec.id.building_clear_radius_m() + 2.0,
                "station {} overlaps {:?} (d={d:.1}m)",
                st.name,
                spec.id
            );
        }
        for &(sid, sp_obb) in &spires {
            assert!(
                !sp_obb.overlaps(*sobb, 0.5),
                "station {} overlaps SkylineTower_{sid:02} plinth",
                st.name
            );
        }
    }

    // 3. Grade crossings cover highways, secondary roads, and urban/mega grid streets.
    let total_crossings = rail_parts.main_loop.crossings.len()
        + rail_parts.mega_loop.crossings.len()
        + rail_parts.cross_bay_bridge.crossings.len();
    assert!(
        total_crossings >= 30,
        "expected >= 30 rail grade crossings across island & city grids, got {total_crossings}"
    );
}

#[test]
fn district_items_have_zero_overlaps_and_logical_roadside_placement() {
    let map = IslandMap::new();
    let layouts = compute_district_layouts(&map);
    let stations = station_obbs(&map);
    let spires = spire_plinth_obbs();

    let mut all_items: Vec<(&'static str, usize, DistrictItemPlacement, Obb2)> = Vec::new();
    for (slug, _, items) in layouts.as_scenes() {
        for (idx, &it) in items.iter().enumerate() {
            all_items.push((slug, idx, it, item_obb(&it)));
        }
    }

    // 1. Spatial-hashed exact SAT check: ZERO intra-district or cross-district OBB overlaps.
    let cell_m = 32.0_f32;
    let mut grid: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    for (i, &(_, _, _, obb)) in all_items.iter().enumerate() {
        let cx = (obb.cx / cell_m).floor() as i32;
        let cz = (obb.cz / cell_m).floor() as i32;
        grid.entry((cx, cz)).or_default().push(i);
    }
    let mut overlap_count = 0usize;
    let mut first_overlap = String::new();
    for (i, &(s1, idx1, it1, obb1)) in all_items.iter().enumerate() {
        let cx = (obb1.cx / cell_m).floor() as i32;
        let cz = (obb1.cz / cell_m).floor() as i32;
        for dz in -1..=1 {
            for dx in -1..=1 {
                let Some(bucket) = grid.get(&(cx + dx, cz + dz)) else {
                    continue;
                };
                for &j in bucket {
                    if j <= i {
                        continue;
                    }
                    let (s2, idx2, it2, obb2) = all_items[j];
                    if obb1.overlaps(obb2, 0.0) {
                        if overlap_count == 0 {
                            first_overlap = format!(
                                "{s1}[{idx1}]({:?})@({:.1},{:.1}) overlaps {s2}[{idx2}]({:?})@({:.1},{:.1})",
                                it1.kind, it1.x, it1.z, it2.kind, it2.x, it2.z
                            );
                        }
                        overlap_count += 1;
                    }
                }
            }
        }
    }
    assert_eq!(
        overlap_count, 0,
        "found {overlap_count} overlapping district item OBBs (first: {first_overlap})"
    );

    // 2. Full OBB + front entry ramp clearance against FULL road corridors, stations, spires, seawall, and showcase lot.
    for &(slug, idx, it, obb) in &all_items {
        if it.kind.is_water_item() {
            continue;
        }
        let s_dist = (it.x - SHOWCASE_ANCHOR_XZ[0]).hypot(it.z - SHOWCASE_ANCHOR_XZ[1]);
        assert!(
            s_dist >= 36.0,
            "{slug}[{idx}] {:?} enters showcase lot (d={s_dist:.1}m)",
            it.kind
        );
        for (sname, sobb) in &stations {
            assert!(
                !sobb.overlaps(obb, 0.5),
                "{slug}[{idx}] {:?} overlaps station {sname}",
                it.kind
            );
        }
        for &(sid, sp_obb) in &spires {
            assert!(
                !sp_obb.overlaps(obb, 0.0),
                "{slug}[{idx}] {:?} overlaps SkylineTower_{sid:02} plinth",
                it.kind
            );
        }
        for [px, pz] in obb.perimeter_samples() {
            let (rc, rk) = nearest_road_edge_clearance(&map, px, pz);
            assert!(
                rc >= 0.0,
                "{slug}[{idx}] {:?} perimeter clips {rk:?} full corridor ({rc:.2}m) at ({px:.1},{pz:.1})",
                it.kind
            );
            assert!(
                !map.near_urban_seawall_or_boardwalk(px, pz, 0.2),
                "{slug}[{idx}] {:?} clips Urban seawall/boardwalk at ({px:.1},{pz:.1})",
                it.kind
            );
        }
        if let Some(ramp) = building_ramp_obb(&it) {
            for (sname, sobb) in &stations {
                assert!(
                    !sobb.overlaps(ramp, 0.2),
                    "{slug}[{idx}] {:?} front ramp overlaps station {sname}",
                    it.kind
                );
            }
            for &(sid, sp_obb) in &spires {
                assert!(
                    !sp_obb.overlaps(ramp, 0.0),
                    "{slug}[{idx}] {:?} front ramp overlaps SkylineTower_{sid:02} plinth",
                    it.kind
                );
            }
            for [px, pz] in ramp.perimeter_samples() {
                let (rc, rk) = nearest_road_edge_clearance(&map, px, pz);
                assert!(
                    rc >= 0.0,
                    "{slug}[{idx}] {:?} front ramp clips {rk:?} full corridor ({rc:.2}m) at ({px:.1},{pz:.1})",
                    it.kind
                );
                assert!(
                    !map.near_urban_seawall_or_boardwalk(px, pz, 0.2),
                    "{slug}[{idx}] {:?} front ramp clips Urban seawall/boardwalk at ({px:.1},{pz:.1})",
                    it.kind
                );
            }
        }
    }

    // 3. Every district building's front door opens onto dry land, off rails, unblocked by other buildings/spires.
    let buildings: Vec<(&'static str, usize, DistrictItemPlacement, Obb2)> = all_items
        .iter()
        .copied()
        .filter(|(_, _, it, _)| it.kind.is_building())
        .collect();
    for &(slug, idx, it, obb) in &buildings {
        let he = it.kind.footprint_half_extents();
        let door = obb.world_pt(0.0, he[1] + 2.2);
        assert!(
            map.is_land(door[0], door[1]) && map.rail_dist(door[0], door[1]) >= 3.0,
            "{slug}[{idx}] {:?} front door opens onto water/rail at ({:.1},{:.1})",
            it.kind,
            door[0],
            door[1]
        );
        for &(s2, idx2, _, obb2) in &buildings {
            if s2 == slug && idx2 == idx {
                continue;
            }
            assert!(
                !obb2.contains_point_within(door[0], door[1], 0.4),
                "{slug}[{idx}] {:?} front door blocked by {s2}[{idx2}]",
                it.kind
            );
        }
        for &(sid, sp_obb) in &spires {
            assert!(
                !sp_obb.contains_point_within(door[0], door[1], 0.4),
                "{slug}[{idx}] {:?} front door blocked by SkylineTower_{sid:02} plinth",
                it.kind
            );
        }
    }

    // 4. Logical roadside / building-anchored placement for street furniture, pools, and campsites.
    let sub_houses: Vec<DistrictItemPlacement> = layouts
        .suburban_neighborhood
        .iter()
        .copied()
        .filter(|it| it.kind.is_building())
        .collect();
    let campfires: Vec<DistrictItemPlacement> = layouts
        .frontier_forest
        .iter()
        .copied()
        .filter(|it| it.kind == DistrictItemKind::CampfireRing)
        .collect();

    for &(slug, idx, it, _) in &all_items {
        let (road_clr, _) = nearest_road_edge_clearance(&map, it.x, it.z);
        match it.kind {
            DistrictItemKind::StreetLamp
            | DistrictItemKind::FireHydrant
            | DistrictItemKind::TrailSignpost
            | DistrictItemKind::FoodTruck => {
                assert!(
                    road_clr <= 9.5,
                    "{slug}[{idx}] {:?} stranded {road_clr:.1}m from nearest road outer edge at ({:.1},{:.1})",
                    it.kind,
                    it.x,
                    it.z
                );
            }
            DistrictItemKind::NewsstandKiosk => {
                let near_bldg = buildings
                    .iter()
                    .any(|(_, _, b, _)| (it.x - b.x).hypot(it.z - b.z) <= 16.0);
                assert!(
                    road_clr <= 9.5 || near_bldg,
                    "{slug}[{idx}] NewsstandKiosk stranded {road_clr:.1}m from road & buildings"
                );
            }
            DistrictItemKind::MailboxPost => {
                let near_house = sub_houses
                    .iter()
                    .any(|h| (it.x - h.x).hypot(it.z - h.z) <= 11.5);
                assert!(
                    road_clr <= 10.0 || near_house,
                    "{slug}[{idx}] MailboxPost stranded {road_clr:.1}m from road & houses"
                );
            }
            DistrictItemKind::BackyardPool => {
                let nearest_house = sub_houses
                    .iter()
                    .map(|h| (it.x - h.x).hypot(it.z - h.z))
                    .fold(f32::INFINITY, f32::min);
                assert!(
                    nearest_house <= 14.0,
                    "Suburban BackyardPool[{idx}] orphaned {nearest_house:.1}m from nearest house"
                );
            }
            DistrictItemKind::CampTentBlue | DistrictItemKind::CampTentYellow => {
                let nearest_fire = campfires
                    .iter()
                    .map(|f| (it.x - f.x).hypot(it.z - f.z))
                    .fold(f32::INFINITY, f32::min);
                assert!(
                    nearest_fire <= 9.0,
                    "Frontier tent[{idx}] orphaned {nearest_fire:.1}m from nearest campfire"
                );
            }
            _ => {}
        }
    }
}

#[test]
fn world_dressing_clears_stations_turnaround_boardwalk_and_roads() {
    let map = IslandMap::new();
    let layouts = compute_district_layouts(&map);
    let dressing = compute_world_dressing(&map, &layouts);
    let stations = station_obbs(&map);
    let spires = spire_plinth_obbs();
    let parked_vehicles = parked_vehicle_positions();

    for kinds in dressing.tiles.values() {
        for (&kind, list) in kinds {
            let is_macro = kind.is_macro();
            let he = kind.footprint_half_extents_m();
            for inst in list {
                if kind == DressingKind::CoastalBoat {
                    assert!(!map.is_land(inst.x, inst.z), "CoastalBoat on land");
                    assert!(!in_any_pond(&map, inst.x, inst.z, 0.0), "CoastalBoat in pond");
                    for spec in LANDMARKS.iter() {
                        let d = (inst.x - spec.x).hypot(inst.z - spec.z);
                        assert!(
                            d >= spec.id.building_clear_radius_m(),
                            "CoastalBoat clips {:?}",
                            spec.id
                        );
                    }
                    continue;
                }
                if kind == DressingKind::CoastalCrag {
                    let samples = footprint_sample_points(inst.x, inst.z, inst.yaw_rad, he, inst.scale_xz);
                    for [px, pz] in samples {
                        assert!(
                            (px - channel_center_x(pz)).abs() >= 34.0,
                            "CoastalCrag enters shipping channel at ({px:.1},{pz:.1})"
                        );
                        assert!(
                            !in_museum_bay_sightline_wedge(px, pz),
                            "CoastalCrag enters Museum->Dome wedge at ({px:.1},{pz:.1})"
                        );
                        assert!(
                            !map.near_urban_seawall_or_boardwalk(px, pz, 0.2),
                            "CoastalCrag clips Urban seawall/boardwalk at ({px:.1},{pz:.1})"
                        );
                        assert!(
                            !in_any_pond(&map, px, pz, 0.0),
                            "CoastalCrag inside pond at ({px:.1},{pz:.1})"
                        );
                        for spec in LANDMARKS.iter() {
                            let d = (px - spec.x).hypot(pz - spec.z);
                            assert!(
                                d >= spec.id.building_clear_radius_m(),
                                "CoastalCrag clips {:?} at ({px:.1},{pz:.1})",
                                spec.id
                            );
                        }
                        for b in &map.bridges {
                            let (ts, te) = bridge_touchdown_points(b);
                            assert!(
                                segment_dist(ts, te, px, pz) >= b.half_width + 4.0,
                                "CoastalCrag clips bridge {} at ({px:.1},{pz:.1})",
                                b.name
                            );
                        }
                        for rb in &map.river_bridges {
                            let (ts, te) = IslandMap::river_bridge_touchdown_points(rb);
                            assert!(
                                segment_dist(ts, te, px, pz) >= rb.half_width + 4.0,
                                "CoastalCrag clips river bridge {} at ({px:.1},{pz:.1})",
                                rb.name
                            );
                        }
                    }
                    continue;
                }
                let samples = if is_macro {
                    footprint_sample_points(inst.x, inst.z, inst.yaw_rad, he, inst.scale_xz)
                } else {
                    [[inst.x, inst.z]; 9]
                };
                for [px, pz] in samples {
                    let (rc, rk) = nearest_road_edge_clearance(&map, px, pz);
                    assert!(
                        rc >= 0.0,
                        "dressing {kind:?} perimeter on {rk:?} full corridor ({rc:.2}m) at ({px:.1},{pz:.1}) [center ({:.1},{:.1})]",
                        inst.x,
                        inst.z
                    );
                    assert!(
                        !map.near_urban_seawall_or_boardwalk(px, pz, 0.2),
                        "dressing {kind:?} perimeter on Urban seawall/boardwalk at ({px:.1},{pz:.1})"
                    );
                    assert!(
                        !in_any_pond(&map, px, pz, 0.0),
                        "dressing {kind:?} perimeter inside pond at ({px:.1},{pz:.1})"
                    );
                    for rb in &map.river_bridges {
                        let (ts, te) = IslandMap::river_bridge_touchdown_points(rb);
                        assert!(
                            segment_dist(ts, te, px, pz) >= rb.half_width + RIVER_BRIDGE_FOOTING_CLEAR_M,
                            "dressing {kind:?} perimeter overlaps river bridge {} at ({px:.1},{pz:.1})",
                            rb.name
                        );
                    }
                    for (sname, sobb) in &stations {
                        assert!(
                            !sobb.contains_point_within(px, pz, 0.5),
                            "dressing {kind:?} perimeter inside station {sname} at ({px:.1},{pz:.1})"
                        );
                    }
                    for &(sid, sp_obb) in &spires {
                        assert!(
                            !sp_obb.contains_point_within(px, pz, 0.0),
                            "dressing {kind:?} perimeter inside SkylineTower_{sid:02} plinth at ({px:.1},{pz:.1})"
                        );
                    }
                    if kind.is_tall() {
                        assert!(
                            !in_museum_bay_sightline_wedge(px, pz),
                            "dressing {kind:?} perimeter enters Museum->Dome wedge at ({px:.1},{pz:.1})"
                        );
                    }
                }
                if is_macro {
                    for &(vname, vp) in &parked_vehicles {
                        let d = (inst.x - vp[0]).hypot(inst.z - vp[1]);
                        assert!(
                            d >= 3.0,
                            "macro dressing {kind:?} overlaps parked vehicle {vname} (d={d:.2}m)"
                        );
                    }
                }
            }
        }
    }

    // Spatial-hashed SAT audits:
    // 1. ZERO macro-vs-macro OBB overlaps across all 15 macro kinds.
    // 2. ZERO macro-vs-district-item OBB overlaps.
    // 3. ZERO land dressing (macro + trees + boulders) penetrating landmarks or secret caves.
    // 4. ZERO scatter Pine/Oak/Boulder centers inside any solid non-grove macro OBB.
    let mut macros: Vec<(DressingKind, Obb2)> = Vec::new();
    let mut non_grove_solid_macros: Vec<(DressingKind, Obb2)> = Vec::new();
    let mut scatter_solids: Vec<(DressingKind, f32, f32)> = Vec::new();
    for kinds in dressing.tiles.values() {
        for (&kind, list) in kinds {
            let he = kind.footprint_half_extents_m();
            for inst in list {
                if kind.is_macro() {
                    let obb = Obb2 {
                        cx: inst.x,
                        cz: inst.z,
                        hx: he[0] * inst.scale_xz,
                        hz: he[1] * inst.scale_xz,
                        yaw: inst.yaw_rad,
                    };
                    macros.push((kind, obb));
                    if kind.has_solid_collider()
                        && !matches!(kind, DressingKind::PineGrove | DressingKind::OakGrove)
                    {
                        non_grove_solid_macros.push((kind, obb));
                    }
                } else if matches!(
                    kind,
                    DressingKind::Pine | DressingKind::Oak | DressingKind::Boulder
                ) {
                    scatter_solids.push((kind, inst.x, inst.z));
                }
            }
        }
    }

    let cell_m = 32.0_f32;
    let mut macro_grid: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    for (i, &(_, obb)) in macros.iter().enumerate() {
        let r = obb.hx.hypot(obb.hz);
        let x0 = ((obb.cx - r) / cell_m).floor() as i32;
        let x1 = ((obb.cx + r) / cell_m).floor() as i32;
        let z0 = ((obb.cz - r) / cell_m).floor() as i32;
        let z1 = ((obb.cz + r) / cell_m).floor() as i32;
        for cz in z0..=z1 {
            for cx in x0..=x1 {
                macro_grid.entry((cx, cz)).or_default().push(i);
            }
        }
    }

    for (i, &(k1, obb1)) in macros.iter().enumerate() {
        let r = obb1.hx.hypot(obb1.hz);
        let x0 = ((obb1.cx - r) / cell_m).floor() as i32;
        let x1 = ((obb1.cx + r) / cell_m).floor() as i32;
        let z0 = ((obb1.cz - r) / cell_m).floor() as i32;
        let z1 = ((obb1.cz + r) / cell_m).floor() as i32;
        for cz in z0..=z1 {
            for cx in x0..=x1 {
                let Some(ids) = macro_grid.get(&(cx, cz)) else {
                    continue;
                };
                for &j in ids {
                    if j <= i {
                        continue;
                    }
                    let (k2, obb2) = macros[j];
                    assert!(
                        !obb1.overlaps(obb2, 0.0),
                        "macro overlap: {k1:?}@({:.1},{:.1}) overlaps {k2:?}@({:.1},{:.1})",
                        obb1.cx, obb1.cz, obb2.cx, obb2.cz
                    );
                }
            }
        }
    }

    let mut dist_grid: HashMap<(i32, i32), Vec<(&'static str, DistrictItemKind, Obb2)>> =
        HashMap::new();
    for (slug, _, items) in layouts.as_scenes() {
        for it in items {
            let obb = item_obb(it);
            let r = obb.hx.hypot(obb.hz);
            let x0 = ((obb.cx - r) / cell_m).floor() as i32;
            let x1 = ((obb.cx + r) / cell_m).floor() as i32;
            let z0 = ((obb.cz - r) / cell_m).floor() as i32;
            let z1 = ((obb.cz + r) / cell_m).floor() as i32;
            for cz in z0..=z1 {
                for cx in x0..=x1 {
                    dist_grid.entry((cx, cz)).or_default().push((slug, it.kind, obb));
                }
            }
        }
    }
    for &(kind, obb) in &macros {
        let r = obb.hx.hypot(obb.hz);
        let x0 = ((obb.cx - r) / cell_m).floor() as i32;
        let x1 = ((obb.cx + r) / cell_m).floor() as i32;
        let z0 = ((obb.cz - r) / cell_m).floor() as i32;
        let z1 = ((obb.cz + r) / cell_m).floor() as i32;
        for cz in z0..=z1 {
            for cx in x0..=x1 {
                let Some(items) = dist_grid.get(&(cx, cz)) else {
                    continue;
                };
                for &(slug, dk, d_obb) in items {
                    assert!(
                        !obb.overlaps(d_obb, 0.0),
                        "macro {kind:?}@({:.1},{:.1}) overlaps {slug} {dk:?}@({:.1},{:.1})",
                        obb.cx, obb.cz, d_obb.cx, d_obb.cz
                    );
                }
            }
        }
    }

    for &(kind, obb) in &macros {
        for [px, pz] in obb.perimeter_samples() {
            for spec in LANDMARKS.iter() {
                let d = (px - spec.x).hypot(pz - spec.z);
                assert!(
                    d >= spec.id.building_clear_radius_m(),
                    "macro {kind:?} penetrates landmark {:?} at ({px:.1},{pz:.1}) d={d:.2}",
                    spec.id
                );
            }
            for sc in SECRET_SITES.iter() {
                let d = (px - sc.x_m).hypot(pz - sc.z_m);
                assert!(
                    d >= sc.exterior_radius_m,
                    "macro {kind:?} penetrates secret cave {:?} at ({px:.1},{pz:.1}) d={d:.2}",
                    sc.id
                );
            }
        }
    }

    let mut solid_macro_grid: HashMap<(i32, i32), Vec<(DressingKind, Obb2)>> = HashMap::new();
    for &(kind, obb) in &non_grove_solid_macros {
        let r = obb.hx.hypot(obb.hz);
        let x0 = ((obb.cx - r) / cell_m).floor() as i32;
        let x1 = ((obb.cx + r) / cell_m).floor() as i32;
        let z0 = ((obb.cz - r) / cell_m).floor() as i32;
        let z1 = ((obb.cz + r) / cell_m).floor() as i32;
        for cz in z0..=z1 {
            for cx in x0..=x1 {
                solid_macro_grid.entry((cx, cz)).or_default().push((kind, obb));
            }
        }
    }
    let mut ramp_and_silo_grid: HashMap<(i32, i32), Vec<(&'static str, Obb2)>> = HashMap::new();
    let insert_grid_obb = |grid: &mut HashMap<(i32, i32), Vec<(&'static str, Obb2)>>,
                           tag: &'static str,
                           obb: Obb2| {
        let r = obb.hx.hypot(obb.hz);
        let x0 = ((obb.cx - r) / cell_m).floor() as i32;
        let x1 = ((obb.cx + r) / cell_m).ceil() as i32;
        let z0 = ((obb.cz - r) / cell_m).floor() as i32;
        let z1 = ((obb.cz + r) / cell_m).ceil() as i32;
        for cz in z0..=z1 {
            for cx in x0..=x1 {
                grid.entry((cx, cz)).or_default().push((tag, obb));
            }
        }
    };
    for (_, _, items) in layouts.as_scenes() {
        for it in items {
            if let Some(ramp) = building_ramp_obb(it) {
                insert_grid_obb(&mut ramp_and_silo_grid, "building_ramp", ramp);
            }
            if let Some(silo) = farm_silo_obb(it) {
                insert_grid_obb(&mut ramp_and_silo_grid, "FarmSilo", silo);
            }
        }
    }
    for &(kind, obb) in &macros {
        let min_rail = if kind.is_tall() {
            RAIL_CLEAR_DRESSING_TALL_M
        } else {
            RAIL_CLEAR_DRESSING_LOW_M
        };
        for [px, pz] in obb.perimeter_samples() {
            if kind != DressingKind::CoastalCrag {
                let rd = map.rail_dist(px, pz);
                assert!(
                    rd >= min_rail,
                    "macro {kind:?} clips rail corridor at ({px:.1},{pz:.1}) rail_dist={rd:.2}m"
                );
            }
        }
        let r = obb.hx.hypot(obb.hz);
        let x0 = ((obb.cx - r) / cell_m).floor() as i32;
        let x1 = ((obb.cx + r) / cell_m).ceil() as i32;
        let z0 = ((obb.cz - r) / cell_m).floor() as i32;
        let z1 = ((obb.cz + r) / cell_m).ceil() as i32;
        for cz in z0..=z1 {
            for cx in x0..=x1 {
                if let Some(bucket) = ramp_and_silo_grid.get(&(cx, cz)) {
                    for &(tag, t_obb) in bucket {
                        assert!(
                            !obb.overlaps(t_obb, 0.0),
                            "macro {kind:?}@({:.1},{:.1}) overlaps {tag}@({:.1},{:.1})",
                            obb.cx, obb.cz, t_obb.cx, t_obb.cz
                        );
                    }
                }
            }
        }
    }

    for &(sk, sx, sz) in &scatter_solids {
        let min_rail = if sk.is_tall() {
            RAIL_CLEAR_DRESSING_TALL_M
        } else {
            RAIL_CLEAR_DRESSING_LOW_M
        };
        let rd = map.rail_dist(sx, sz);
        assert!(
            rd >= min_rail,
            "scatter {sk:?} clips rail corridor at ({sx:.1},{sz:.1}) rail_dist={rd:.2}m"
        );
        for spec in LANDMARKS.iter() {
            let d = (sx - spec.x).hypot(sz - spec.z);
            assert!(
                d >= spec.id.building_clear_radius_m(),
                "scatter {sk:?} penetrates landmark {:?} at ({sx:.1},{sz:.1}) d={d:.2}",
                spec.id
            );
        }
        for sc in SECRET_SITES.iter() {
            let d = (sx - sc.x_m).hypot(sz - sc.z_m);
            assert!(
                d >= sc.exterior_radius_m,
                "scatter {sk:?} penetrates secret cave {:?} at ({sx:.1},{sz:.1}) d={d:.2}",
                sc.id
            );
        }
        let cx = (sx / cell_m).floor() as i32;
        let cz = (sz / cell_m).floor() as i32;
        if let Some(bucket) = ramp_and_silo_grid.get(&(cx, cz)) {
            for &(tag, t_obb) in bucket {
                assert!(
                    !t_obb.contains_point_within(sx, sz, 0.0),
                    "scatter {sk:?}@({sx:.1},{sz:.1}) overlaps {tag}@({:.1},{:.1})",
                    t_obb.cx, t_obb.cz
                );
            }
        }
        if let Some(bucket) = solid_macro_grid.get(&(cx, cz)) {
            for &(mk, m_obb) in bucket {
                assert!(
                    !m_obb.contains_point_within(sx, sz, 0.0),
                    "scatter {sk:?}@({sx:.1},{sz:.1}) sits inside solid macro {mk:?}@({:.1},{:.1})",
                    m_obb.cx, m_obb.cz
                );
            }
        }
    }
}

#[test]
fn activities_vehicles_spawns_and_graphs_clear_obstacles() {
    let map = IslandMap::new();
    let layouts = compute_district_layouts(&map);
    let stations = station_obbs(&map);
    let activities = compute_world_activities(&map);
    let road_graph = RoadGraph::from_map(&map);
    let ped_graph = PedestrianGraph::build(&map);

    let all_obbs: Vec<(&'static str, DistrictItemKind, Obb2)> = layouts
        .as_scenes()
        .iter()
        .flat_map(|(slug, _, items)| items.iter().map(move |it| (*slug, it.kind, item_obb(it))))
        .collect();

    // 1. Landmark fast-travel spawns are dry and off rails.
    for spec in LANDMARKS.iter() {
        let p = landmark_local_xz(spec.id, spec.spawn_offset[0], spec.spawn_offset[2]);
        assert!(
            map.land_mask(p[0], p[1]) > 0.02 && map.height(p[0], p[1]) > 0.8,
            "{:?} spawn wet/low at ({:.1},{:.1})",
            spec.id,
            p[0],
            p[1]
        );
        assert!(
            map.rail_dist(p[0], p[1]) >= 4.0,
            "{:?} spawn too close to rail at ({:.1},{:.1})",
            spec.id,
            p[0],
            p[1]
        );
        assert!(
            !in_any_pond(&map, p[0], p[1], 0.5),
            "{:?} spawn inside pond at ({:.1},{:.1})",
            spec.id,
            p[0],
            p[1]
        );
    }

    // 2. Landmark parked/hero vehicles sit dry, off FULL road corridors/rails/rivers, and clear of district items.
    let parked_vehicles = parked_vehicle_positions();
    for (vname, p) in parked_vehicles {
        assert!(
            map.land_mask(p[0], p[1]) > 0.02 && map.height(p[0], p[1]) > 0.8,
            "parked vehicle {vname} wet/low"
        );
        assert!(map.rail_dist(p[0], p[1]) >= 4.5, "parked vehicle {vname} on rail");
        let (rc, rk) = nearest_road_edge_clearance(&map, p[0], p[1]);
        assert!(rc >= 0.0, "parked vehicle {vname} on {rk:?} full corridor ({rc:.1}m)");
        let (rd, rw, _) = map.river_dist(p[0], p[1]);
        assert!(rd >= rw + 2.0, "parked vehicle {vname} in river");
        assert!(
            !in_any_pond(&map, p[0], p[1], 2.0),
            "parked vehicle {vname} inside pond"
        );
        for rb in &map.river_bridges {
            let (ts, te) = IslandMap::river_bridge_touchdown_points(rb);
            assert!(
                segment_dist(ts, te, p[0], p[1]) >= rb.half_width + RIVER_BRIDGE_FOOTING_CLEAR_M,
                "parked vehicle {vname} overlaps river bridge {}",
                rb.name
            );
        }
        for &(slug, kind, obb) in &all_obbs {
            assert!(
                !obb.contains_point_within(p[0], p[1], 1.5),
                "parked vehicle {vname} hits {slug} {kind:?}"
            );
        }
    }

    // 3. Vehicle showcase slots (2 rows × 6 cols) sit dry and clear of all district items and FULL road corridors.
    for row in 0..2 {
        for col in 0..6 {
            let [sx, sz] = showcase_slot_xz(row, col);
            assert!(map.is_land(sx, sz), "showcase slot ({row},{col}) not dry");
            assert!(
                !in_any_pond(&map, sx, sz, 2.0),
                "showcase slot ({row},{col}) inside pond"
            );
            let (rc, rk) = nearest_road_edge_clearance(&map, sx, sz);
            assert!(rc >= 0.0, "showcase slot ({row},{col}) clips {rk:?} full corridor ({rc:.1}m)");
            for &(slug, kind, obb) in &all_obbs {
                assert!(
                    !obb.contains_point_within(sx, sz, 2.0),
                    "showcase slot ({row},{col}) hits {slug} {kind:?}"
                );
            }
        }
    }

    // 4. Activities clear stations and rails; graphs are populated and finite.
    for t in &activities.trophies {
        assert!(t.pos[0].is_finite() && t.pos[1].is_finite() && t.pos[2].is_finite());
        for (sname, sobb) in &stations {
            assert!(
                !sobb.contains_point_within(t.pos[0], t.pos[2], 0.0),
                "trophy {} inside {sname}",
                t.id
            );
        }
    }
    for c in &activities.challenges {
        assert!(c.pos[0].is_finite() && c.pos[1].is_finite() && c.pos[2].is_finite());
        let rd = map.rail_dist(c.pos[0], c.pos[2]);
        assert!(
            rd >= 4.0,
            "challenge {} on rail at ({:.1},{:.1}) rail_dist={rd:.2}m < 4.0m",
            c.title,
            c.pos[0],
            c.pos[2]
        );
    }
    assert!(!road_graph.edges.is_empty());
    assert!(!ped_graph.edges.is_empty());
}

#[test]
fn road_mesh_curbs_sidewalks_stripes_and_asphalt_invariants() {
    let map = IslandMap::new();
    let parts = build_road_network_parts(&map);

    // 1. Zero top-surface curb or brick sidewalk vertices penetrating ANY road carriageway / bulb / turnaround interior.
    let mut curb_hits = Vec::new();
    for (i, buf) in parts.all_curb_buffers().enumerate() {
        for (vi, p) in buf.positions.iter().enumerate() {
            if buf.normals[vi][1] < 0.5 {
                continue;
            }
            let (clr, kind) = map.road_corridor.query_asphalt_clearance(p[0], p[2], 1.5);
            if clr < -CURB_INTO_ASPHALT_TOL_M {
                curb_hits.push(format!(
                    "curb[{i}].v{vi} ({:.1},{:.1}) penetrates {kind:?} carriageway by {:.2}m",
                    p[0], p[2], -clr
                ));
            }
        }
    }
    let mut failures = Vec::new();
    if !curb_hits.is_empty() {
        failures.push(format!(
            "{} curb top vertices penetrate road carriageways (first 12):\n{}",
            curb_hits.len(),
            curb_hits.iter().take(12).cloned().collect::<Vec<_>>().join("\n")
        ));
    }

    let mut sw_hits = Vec::new();
    for (i, buf) in parts.all_brick_sidewalk_buffers().enumerate() {
        for (vi, p) in buf.positions.iter().enumerate() {
            if buf.normals[vi][1] < 0.5 {
                continue;
            }
            let (clr, kind) = map.road_corridor.query_asphalt_clearance(p[0], p[2], 1.5);
            if clr < -SIDEWALK_INTO_ASPHALT_TOL_M {
                sw_hits.push(format!(
                    "sidewalk[{i}].v{vi} ({:.1},{:.1}) penetrates {kind:?} carriageway by {:.2}m",
                    p[0], p[2], -clr
                ));
            }
        }
    }
    if !sw_hits.is_empty() {
        failures.push(format!(
            "{} brick sidewalk top vertices penetrate road carriageways (first 12):\n{}",
            sw_hits.len(),
            sw_hits.iter().take(12).cloned().collect::<Vec<_>>().join("\n")
        ));
    }

    // 2. Center stripes omitted inside multi-road crossings and bulb/turnaround throats.
    let mut stripe_hits = Vec::new();
    let mut check_stripes = |label: &str, buf: &MeshBuffer| {
        for (vi, p) in buf.positions.iter().enumerate() {
            if buf.normals[vi][1] < 0.5 {
                continue;
            }
            if is_inside_crossing_intersection(&map, p[0], p[2], STRIPE_CROSSING_INSET_M) {
                stripe_hits.push(format!("{label}.v{vi} ({:.1},{:.1}) inside intersection", p[0], p[2]));
            }
            for (bi, b) in map.culdesac_bulbs.iter().enumerate() {
                if (p[0] - b.x).hypot(p[2] - b.z) < b.radius_m - STRIPE_CROSSING_INSET_M {
                    stripe_hits.push(format!("{label}.v{vi} ({:.1},{:.1}) inside bulb[{bi}]", p[0], p[2]));
                }
            }
        }
    };
    for (i, sec) in parts.main_highway.sections.iter().enumerate() {
        check_stripes(&format!("hwy_stripe[{i}]"), &sec.center_stripes);
    }
    for (i, buf) in parts.all_secondary_center_stripe_buffers().enumerate() {
        check_stripes(&format!("sec_stripe[{i}]"), buf);
    }
    if !stripe_hits.is_empty() {
        failures.push(format!(
            "{} center stripe vertices inside intersections/bulbs (first 12):\n{}",
            stripe_hits.len(),
            stripe_hits.iter().take(12).cloned().collect::<Vec<_>>().join("\n")
        ));
    }

    // 3. Zero road asphalt/gravel top-surface vertices submerged below or floating excessively above terrain,
    //    AND zero baked 6.25m terrain tile grid vertices poking through any upward-facing road triangle interior.
    let mut submerged = Vec::new();
    let mut floating = Vec::new();
    let mut poke_throughs = Vec::new();
    let mut check_surface = |label: &str, buf: &MeshBuffer| {
        collect_terrain_poke_throughs(&map, label, buf, &mut poke_throughs);
        for (vi, p) in buf.positions.iter().enumerate() {
            if buf.normals[vi][1] < 0.5 {
                continue;
            }
            if map.land_mask(p[0], p[2]) <= 0.02
                || is_inside_bridge_span(&map.bridges, p[0], p[2])
                || is_inside_river_bridge_span(&map.river_bridges, p[0], p[2])
                || is_inside_covered_bridge(p[0], p[2])
            {
                continue;
            }
            let (rd, rw, _) = map.river_dist(p[0], p[2]);
            if rd < rw + RIVER_BRIDGE_AUDIT_PAD_M {
                continue;
            }
            let h = terrain_mesh_height_at(&map, p[0], p[2]);
            let dy = p[1] - h;
            if dy < -ASPHALT_SUBMERGE_TOL_M {
                submerged.push(format!(
                    "{label}.v{vi} ({:.1},{:.1}) y={:.3} < h={:.3} (dy={dy:.3})",
                    p[0], p[2], p[1], h
                ));
            } else if dy > ASPHALT_MAX_FLOAT_ABOVE_TERRAIN_M {
                floating.push(format!(
                    "{label}.v{vi} ({:.1},{:.1}) y={:.3} > h={:.3} (dy=+{dy:.3})",
                    p[0], p[2], p[1], h
                ));
            }
        }
    };
    for (i, sec) in parts.main_highway.sections.iter().enumerate() {
        check_surface(&format!("highway[{i}]"), &sec.asphalt);
    }
    if let Some(turn) = &parts.north_turnaround {
        check_surface("north_turnaround", &turn.asphalt_disc);
    }
    for sec in &parts.secondary_roads {
        for (i, buf) in sec.asphalt_sections.iter().enumerate() {
            check_surface(&format!("{}.asphalt[{i}]", sec.name), buf);
        }
        for (i, buf) in sec.gravel_sections.iter().enumerate() {
            check_surface(&format!("{}.gravel[{i}]", sec.name), buf);
        }
    }
    for street in &parts.urban_grid_streets {
        for (i, buf) in street.asphalt_sections.iter().enumerate() {
            check_surface(&format!("urban_grid.{}[{i}]", street.slug), buf);
        }
    }
    for street in &parts.mega_grid_streets {
        for (i, buf) in street.asphalt_sections.iter().enumerate() {
            check_surface(&format!("mega_grid.{}[{i}]", street.slug), buf);
        }
    }
    for col in &parts.cul_de_sacs.collectors {
        for (si, buf) in col.asphalt_sections.iter().enumerate() {
            check_surface(&format!("collector[{}][{si}]", col.index), buf);
        }
    }
    for unit in &parts.cul_de_sacs.units {
        for (si, buf) in unit.stem_sections.iter().enumerate() {
            check_surface(&format!("stem[{}][{si}]", unit.index), buf);
        }
        if !unit.bulb.is_empty() {
            check_surface(&format!("bulb[{}]", unit.index), &unit.bulb);
        }
    }
    // Extend terrain poke-through audits to highway shoulders, turnaround rim, curbs, sidewalks, seawall, and boardwalk.
    for (i, sec) in parts.main_highway.sections.iter().enumerate() {
        collect_terrain_poke_throughs_filtered(
            &map,
            &format!("hwy_shoulder[{i}]"),
            &sec.orange_shoulders,
            true,
            &mut poke_throughs,
        );
    }
    if let Some(turn) = &parts.north_turnaround {
        collect_terrain_poke_throughs_filtered(
            &map,
            "north_turnaround_rim",
            &turn.orange_rim,
            false,
            &mut poke_throughs,
        );
        // Verify turnaround safety bollards sit grounded on orange_rim (not floating +0.35 m).
        let mut bollard_errs = Vec::new();
        for (bi, bol) in turn.bollards.iter().enumerate() {
            let mut rim_y = f32::NEG_INFINITY;
            for tri in turn.orange_rim.indices.chunks_exact(3) {
                let a = turn.orange_rim.positions[tri[0] as usize];
                let b = turn.orange_rim.positions[tri[1] as usize];
                let c = turn.orange_rim.positions[tri[2] as usize];
                if turn.orange_rim.normals[tri[0] as usize][1] < 0.5 {
                    continue;
                }
                if let Some(y) = triangle_bary_y_at_xz(a, b, c, bol.pos[0], bol.pos[2]) {
                    rim_y = rim_y.max(y);
                }
            }
            if !rim_y.is_finite() {
                rim_y = turn
                    .orange_rim
                    .positions
                    .iter()
                    .zip(&turn.orange_rim.normals)
                    .filter(|(_, n)| n[1] >= 0.5)
                    .min_by(|(p, _), (q, _)| {
                        let dp = (p[0] - bol.pos[0]).hypot(p[2] - bol.pos[2]);
                        let dq = (q[0] - bol.pos[0]).hypot(q[2] - bol.pos[2]);
                        dp.total_cmp(&dq)
                    })
                    .map(|(p, _)| p[1])
                    .unwrap_or(bol.pos[1]);
            }
            let dy = bol.pos[1] - rim_y;
            if !(BOLLARD_RIM_MIN_DY_M..=BOLLARD_RIM_MAX_DY_M).contains(&dy) {
                bollard_errs.push(format!(
                    "bollard[{bi}]@({:.1},{:.1}) y={:.3} rim_y={rim_y:.3} (dy={dy:+.3}m)",
                    bol.pos[0], bol.pos[2], bol.pos[1]
                ));
            }
        }
        if !bollard_errs.is_empty() {
            failures.push(format!(
                "{} north turnaround bollards mis-grounded (expected [{BOLLARD_RIM_MIN_DY_M:+.2},{BOLLARD_RIM_MAX_DY_M:+.2}]m):\n{}",
                bollard_errs.len(),
                bollard_errs.join("\n")
            ));
        }
    }
    for (i, buf) in parts.all_curb_buffers().enumerate() {
        collect_terrain_poke_throughs_filtered(
            &map,
            &format!("curb[{i}]"),
            buf,
            true,
            &mut poke_throughs,
        );
    }
    for (i, buf) in parts.all_brick_sidewalk_buffers().enumerate() {
        collect_terrain_poke_throughs_filtered(
            &map,
            &format!("sidewalk[{i}]"),
            buf,
            true,
            &mut poke_throughs,
        );
    }
    for (i, buf) in parts.urban_seawall.iter().enumerate() {
        collect_terrain_poke_throughs_filtered(
            &map,
            &format!("urban_seawall[{i}]"),
            buf,
            false,
            &mut poke_throughs,
        );
    }
    for (i, buf) in parts.urban_boardwalk.iter().enumerate() {
        collect_terrain_poke_throughs_filtered(
            &map,
            &format!("urban_boardwalk[{i}]"),
            buf,
            false,
            &mut poke_throughs,
        );
    }
    // Check river bridge approach ramp decks clear dry-bank terrain (`RiverBridgeParts` buffers are world-space).
    let river_bridges = build_river_bridges_parts(&map);
    let mut rb_pokes = Vec::new();
    for rb in &river_bridges {
        for (ti, tri) in rb.deck.indices.chunks_exact(3).enumerate() {
            if rb.deck.normals[tri[0] as usize][1] < 0.5 {
                continue;
            }
            for &vi in tri {
                let p = rb.deck.positions[vi as usize];
                let wx = p[0];
                let wy = p[1];
                let wz = p[2];
                if map.land_mask(wx, wz) <= 0.02 {
                    continue;
                }
                let (rd, rw, _) = map.river_dist(wx, wz);
                if rd < rw {
                    continue;
                }
                let terr_y = terrain_mesh_height_at(&map, wx, wz);
                if terr_y > wy + TERRAIN_POKE_TOL_M {
                    rb_pokes.push(format!(
                        "{}.tri{ti} ({wx:.1},{wz:.1}) terr_y={terr_y:.3} > deck_y={wy:.3}",
                        rb.slug
                    ));
                }
            }
        }
    }
    if !rb_pokes.is_empty() {
        failures.push(format!(
            "{} river bridge approach deck vertices buried below bank terrain (first 12):\n{}",
            rb_pokes.len(),
            rb_pokes.iter().take(12).cloned().collect::<Vec<_>>().join("\n")
        ));
    }
    if !submerged.is_empty() {
        failures.push(format!(
            "{} submerged road top vertices (first 12):\n{}",
            submerged.len(),
            submerged.iter().take(12).cloned().collect::<Vec<_>>().join("\n")
        ));
    }
    if !poke_throughs.is_empty() {
        let mut by_road: HashMap<String, (usize, f32, String)> = HashMap::new();
        for msg in &poke_throughs {
            let key = msg.split('[').next().unwrap_or(msg).to_string();
            let dy_val = msg
                .split("(+")
                .nth(1)
                .and_then(|s| s.trim_end_matches("m)").parse::<f32>().ok())
                .unwrap_or(0.0);
            let entry = by_road
                .entry(key)
                .or_insert_with(|| (0, 0.0, msg.clone()));
            entry.0 += 1;
            if dy_val > entry.1 {
                entry.1 = dy_val;
                entry.2 = msg.clone();
            }
        }
        let mut summary: Vec<String> = by_road
            .into_iter()
            .map(|(k, (cnt, max_dy, sample))| {
                format!("  {k}: {cnt} grid verts (max +{max_dy:.3}m) e.g. {sample}")
            })
            .collect();
        summary.sort();
        failures.push(format!(
            "{} baked 6.25m terrain grid vertices poke through road triangles:\n{}",
            poke_throughs.len(),
            summary.join("\n")
        ));
    }
    if !floating.is_empty() {
        let mut by_road: HashMap<String, (usize, f32, String)> = HashMap::new();
        for msg in &floating {
            let key = msg.split('[').next().unwrap_or(msg).to_string();
            let dy_val = msg
                .split("dy=+")
                .nth(1)
                .and_then(|s| s.trim_end_matches(')').parse::<f32>().ok())
                .unwrap_or(0.0);
            let entry = by_road
                .entry(key)
                .or_insert_with(|| (0, 0.0, msg.clone()));
            entry.0 += 1;
            if dy_val > entry.1 {
                entry.1 = dy_val;
                entry.2 = msg.clone();
            }
        }
        let mut summary: Vec<String> = by_road
            .into_iter()
            .map(|(k, (cnt, max_dy, sample))| format!("  {k}: {cnt} verts (max +{max_dy:.2}m) e.g. {sample}"))
            .collect();
        summary.sort();
        failures.push(format!(
            "{} floating road top vertices > +{ASPHALT_MAX_FLOAT_ABOVE_TERRAIN_M:.2}m above terrain:\n{}",
            floating.len(),
            summary.join("\n")
        ));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

#[test]
fn city_grids_connected_no_stubs_and_buildings_aligned_facing_streets() {
    let map = IslandMap::new();
    let layouts = compute_district_layouts(&map);
    let spires = spire_plinth_obbs();
    let stations = station_obbs(&map);

    // 1. Urban & Megalopolis grid polylines: zero micro-stubs, orthogonal to grid axes, and 100% connected to arterial backbone.
    for (label, grid_roads, arterial_prefix, grid_angle, grid_kind) in [
        (
            "urban_grid",
            &map.urban_grid_roads,
            "urban_",
            URBAN_GRID_ANGLE_RAD,
            RoadCorridorKind::UrbanGrid,
        ),
        (
            "mega_grid",
            &map.mega_grid_roads,
            "mega_",
            MEGA_GRID_ANGLE_RAD,
            RoadCorridorKind::MegaGrid,
        ),
    ] {
        assert!(!grid_roads.is_empty(), "{label} must be non-empty");
        let grid_hw = corridor_profile(grid_kind).outer_half_w_m();
        let connect_tol_m = grid_hw + URBAN_GRID_CONNECT_PAD_M;

        for (i, pts) in grid_roads.iter().enumerate() {
            let len = open_polyline_len(pts);
            assert!(
                len >= MIN_GRID_POLYLINE_LEN_M,
                "{label}[{i}] is a short micro-stub ({len:.1}m < {MIN_GRID_POLYLINE_LEN_M:.1}m)"
            );
            for w in pts.windows(2) {
                let dx = w[1][0] - w[0][0];
                let dz = w[1][1] - w[0][1];
                if dx.hypot(dz) < 0.5 {
                    continue;
                }
                let seg_yaw = dz.atan2(dx);
                let delta = angle_mod_right(seg_yaw - grid_angle);
                assert!(
                    delta <= GRID_AXIS_ANGLE_TOL_RAD,
                    "{label}[{i}] off-axis by {:.2} deg",
                    delta.to_degrees()
                );
            }
        }

        // Union-find: nodes 0..g = grid_roads, g = highway + district arterials backbone.
        let g = grid_roads.len();
        let backbone_node = g;
        let mut uf = UnionFind::new(g + 1);
        let mut backbone_lines: Vec<&[[f32; 2]]> = Vec::new();
        backbone_lines.push(&map.highway[..]);
        for (ai, meta) in map.secondary_road_meta.iter().enumerate() {
            if meta.slug.starts_with(arterial_prefix) {
                backbone_lines.push(&map.secondary_roads[ai][..]);
            }
        }
        assert!(
            backbone_lines.len() > 1,
            "{label} expected district arterials matching slug prefix '{arterial_prefix}'"
        );
        for i in 0..g {
            if backbone_lines
                .iter()
                .any(|bl| polylines_connect(&grid_roads[i], bl, connect_tol_m + 3.0))
            {
                uf.union(i, backbone_node);
            }
            for j in (i + 1)..g {
                if polylines_connect(&grid_roads[i], &grid_roads[j], connect_tol_m) {
                    uf.union(i, j);
                }
            }
        }
        let backbone_root = uf.find(backbone_node);
        for (i, pts) in grid_roads.iter().enumerate() {
            assert_eq!(
                uf.find(i),
                backbone_root,
                "{label}[{i}] starting at ({:.1},{:.1}) is disconnected from the arterial/highway backbone",
                pts[0][0],
                pts[0][1]
            );
        }
    }

    // 2. UrbanMidrise and MegaBlock buildings aligned to grid axes with unobstructed street-facing doors.
    let all_buildings: Vec<(&'static str, usize, Obb2)> = layouts
        .as_scenes()
        .iter()
        .flat_map(|(slug, _, items)| {
            items
                .iter()
                .enumerate()
                .filter(|(_, it)| it.kind.is_building())
                .map(move |(i, it)| (*slug, i, item_obb(it)))
        })
        .collect();

    for (slug, items, grid_angle) in [
        ("urban_city_blocks", &layouts.urban_city_blocks, URBAN_GRID_ANGLE_RAD),
        ("megalopolis_city_blocks", &layouts.megalopolis_city_blocks, MEGA_GRID_ANGLE_RAD),
    ] {
        let mut checked = 0usize;
        for (idx, it) in items.iter().enumerate() {
            if !it.kind.is_building() {
                continue;
            }
            checked += 1;
            let yaw_err = angle_mod_right(it.yaw_rad + grid_angle);
            assert!(
                yaw_err <= BUILDING_YAW_TOL_RAD,
                "{slug}[{idx}] {:?} yaw={:.3} rad deviates {:.2} deg from grid angle {:.3}",
                it.kind,
                it.yaw_rad,
                yaw_err.to_degrees(),
                -grid_angle
            );
            let obb = item_obb(it);
            let hd = it.kind.footprint_half_extents()[1] * it.scale;
            let mut found_street = false;
            let mut step = 1.0_f32;
            while step <= DOOR_TO_STREET_MAX_M {
                let pt = obb.world_pt(0.0, hd + step);
                let blocked_by_bldg = all_buildings.iter().any(|&(s2, i2, b2)| {
                    !(s2 == slug && i2 == idx) && b2.contains_point_within(pt[0], pt[1], 0.0)
                });
                let blocked_by_spire = spires
                    .iter()
                    .any(|&(_, sp_obb)| sp_obb.contains_point_within(pt[0], pt[1], 0.0));
                let blocked_by_station = stations
                    .iter()
                    .any(|(_, sobb)| sobb.contains_point_within(pt[0], pt[1], 0.0));
                if blocked_by_bldg || blocked_by_spire || blocked_by_station {
                    break;
                }
                let (clr, _) = map.road_corridor.query_asphalt_clearance(pt[0], pt[1], 2.0);
                if clr <= 0.0 {
                    found_street = true;
                    break;
                }
                step += 0.75;
            }
            assert!(
                found_street,
                "{slug}[{idx}] {:?} at ({:.1},{:.1}) yaw={:.3} does not face an unobstructed street within {DOOR_TO_STREET_MAX_M:.0}m",
                it.kind, it.x, it.z, it.yaw_rad
            );
        }
        assert!(checked > 0, "{slug} expected district buildings");
    }
}

/// Transform a local point by Godot `EulerOrder::YXZ` (`R = Ry(yaw) * Rx(pitch) * Rz(roll)`).
fn yxz_transform_point(pos: [f32; 3], yaw: f32, pitch: f32, roll: f32, local: [f32; 3]) -> [f32; 3] {
    let (sr, cr) = roll.sin_cos();
    let x1 = local[0] * cr - local[1] * sr;
    let y1 = local[0] * sr + local[1] * cr;
    let z1 = local[2];
    let (sp, cp) = pitch.sin_cos();
    let x2 = x1;
    let y2 = y1 * cp - z1 * sp;
    let z2 = y1 * sp + z1 * cp;
    let (sy, cy) = yaw.sin_cos();
    [
        pos[0] + x2 * cy + z2 * sy,
        pos[1] + y2,
        pos[2] - x2 * sy + z2 * cy,
    ]
}

fn sample_asphalt_grid_max_y(
    grid: &HashMap<(i32, i32), Vec<[[f32; 3]; 3]>>,
    x: f32,
    z: f32,
) -> Option<f32> {
    let ak_x = (x / 8.0).floor() as i32;
    let ak_z = (z / 8.0).floor() as i32;
    let tris = grid.get(&(ak_x, ak_z))?;
    let mut best = f32::NEG_INFINITY;
    for &[a, b, c] in tris {
        if let Some(y) = triangle_bary_y_at_xz(a, b, c, x, z) {
            best = best.max(y);
        }
    }
    best.is_finite().then_some(best)
}

fn build_asphalt_tri_grid(road_parts: &RoadNetworkParts) -> HashMap<(i32, i32), Vec<[[f32; 3]; 3]>> {
    let mut grid: HashMap<(i32, i32), Vec<[[f32; 3]; 3]>> = HashMap::new();
    for buf in road_parts.all_asphalt_buffers() {
        for tri in buf.indices.chunks_exact(3) {
            let i0 = tri[0] as usize;
            let i1 = tri[1] as usize;
            let i2 = tri[2] as usize;
            if buf.normals[i0][1] < 0.5 || buf.normals[i1][1] < 0.5 || buf.normals[i2][1] < 0.5 {
                continue;
            }
            let a = buf.positions[i0];
            let b = buf.positions[i1];
            let c = buf.positions[i2];
            let x0 = (a[0].min(b[0]).min(c[0]) / 8.0).floor() as i32;
            let x1 = (a[0].max(b[0]).max(c[0]) / 8.0).floor() as i32;
            let z0 = (a[2].min(b[2]).min(c[2]) / 8.0).floor() as i32;
            let z1 = (a[2].max(b[2]).max(c[2]) / 8.0).floor() as i32;
            for gz in z0..=z1 {
                for gx in x0..=x1 {
                    grid.entry((gx, gz)).or_default().push([a, b, c]);
                }
            }
        }
    }
    grid
}

fn closest_point_on_closed_polyline_with_tangent(
    pts: &[[f32; 2]],
    px: f32,
    pz: f32,
) -> (f32, [f32; 2]) {
    let mut best_d = f32::INFINITY;
    let mut best_dir = [1.0_f32, 0.0_f32];
    let n = pts.len();
    for i in 0..n {
        let a = pts[i];
        let b = pts[(i + 1) % n];
        let d = segment_dist(a, b, px, pz);
        if d < best_d {
            best_d = d;
            let dx = b[0] - a[0];
            let dz = b[1] - a[1];
            let len = dx.hypot(dz).max(1e-5);
            best_dir = [dx / len, dz / len];
        }
    }
    (best_d, best_dir)
}

fn nearest_rail_top_y(track: &crate::world::rail_mesh::RailTrackParts, x: f32, z: f32) -> Option<f32> {
    let mut best_d = 3.5_f32;
    let mut best_y = f32::NEG_INFINITY;
    for sec in &track.sections {
        for p in &sec.rails.positions {
            let d = (p[0] - x).hypot(p[2] - z);
            if d < best_d - 0.15 {
                best_d = d;
                best_y = p[1];
            } else if (d - best_d).abs() <= 0.15 {
                best_y = best_y.max(p[1]);
            }
        }
    }
    best_y.is_finite().then_some(best_y)
}

#[test]
fn rail_terrain_and_grade_crossings_have_zero_poke_through_or_buried_rails() {
    let map = IslandMap::new();
    let rail_parts = build_rail_network_parts(&map);
    let road_parts = build_road_network_parts(&map);

    let all_crossings: Vec<[f32; 2]> = rail_parts
        .main_loop
        .crossings
        .iter()
        .chain(&rail_parts.mega_loop.crossings)
        .chain(&rail_parts.cross_bay_bridge.crossings)
        .map(|c| [c.pos[0], c.pos[2]])
        .collect();
    let near_crossing = |x: f32, z: f32| {
        all_crossings
            .iter()
            .any(|c| (x - c[0]).hypot(z - c[1]) <= 12.0)
    };
    let on_open_land_track = |x: f32, z: f32| {
        map.land_mask(x, z) > 0.04
            && !is_inside_bridge_span(&map.bridges, x, z)
            && !is_inside_river_bridge_span(&map.river_bridges, x, z)
            && !is_inside_covered_bridge(x, z)
            && !near_crossing(x, z)
            && map.river_dist(x, z).0 >= map.river_dist(x, z).1 + 2.0
    };

    let mut ballast_pokes = Vec::new();
    let mut skirt_floats = Vec::new();
    let mut sleeper_pokes = Vec::new();
    let mut rail_pokes = Vec::new();
    let mut rail_vert_grid: HashMap<(i32, i32), Vec<[f32; 3]>> = HashMap::new();

    for (tname, track) in [
        ("main_loop", &rail_parts.main_loop),
        ("mega_loop", &rail_parts.mega_loop),
    ] {
        for (si, sec) in track.sections.iter().enumerate() {
            // Upward ballast crown vertices & downward skirt edge check.
            for (vi, p) in sec.ballast.positions.iter().enumerate() {
                if !on_open_land_track(p[0], p[2]) {
                    continue;
                }
                let ny = sec.ballast.normals[vi][1];
                let terr_y = terrain_mesh_height_at(&map, p[0], p[2]);
                if ny >= 0.72
                    && map.rail_dist(p[0], p[2]) <= 1.65
                    && terr_y > p[1] + TERRAIN_POKE_TOL_M
                {
                    ballast_pokes.push(format!(
                        "{tname}[{si}].ballast.v{vi} ({:.1},{:.1}) terr={terr_y:.3} > y={:.3} (+{:.3}m)",
                        p[0], p[2], p[1], terr_y - p[1]
                    ));
                }
            }
            // Check outer ballast skirt bottom edges stay buried beneath downhill terrain.
            let mut min_y_by_cell: HashMap<(i32, i32), (f32, f32, f32)> = HashMap::new();
            for p in &sec.ballast.positions {
                let key = ((p[0] / 2.0).floor() as i32, (p[2] / 2.0).floor() as i32);
                let entry = min_y_by_cell.entry(key).or_insert((p[0], p[1], p[2]));
                if p[1] < entry.1 {
                    *entry = (p[0], p[1], p[2]);
                }
            }
            for &(px, py, pz) in min_y_by_cell.values() {
                if !on_open_land_track(px, pz) {
                    continue;
                }
                let max_local_y = sec
                    .ballast
                    .positions
                    .iter()
                    .filter(|q| (q[0] - px).hypot(q[2] - pz) < 2.2)
                    .map(|q| q[1])
                    .fold(f32::NEG_INFINITY, f32::max);
                if max_local_y - py > 0.45 {
                    let terr_y = terrain_mesh_height_at(&map, px, pz);
                    if py > terr_y + 0.02 {
                        skirt_floats.push(format!(
                            "{tname}[{si}].skirt ({px:.1},{pz:.1}) bot={py:.3} > terr={terr_y:.3}"
                        ));
                    }
                }
            }

            // Sleepers across [-1.55, 0.0, +1.55].
            for (ti, sl) in sec.sleepers.iter().enumerate() {
                if !on_open_land_track(sl.pos[0], sl.pos[2]) {
                    continue;
                }
                let (sy, cy) = sl.yaw_rad.sin_cos();
                let top_y = sl.pos[1] + RAIL_TIE_HALF_HEIGHT_M;
                for lat in [-RAIL_TIE_WIDTH_M * 0.48, 0.0, RAIL_TIE_WIDTH_M * 0.48] {
                    let px = sl.pos[0] + lat * cy;
                    let pz = sl.pos[2] - lat * sy;
                    let terr_y = terrain_mesh_height_at(&map, px, pz);
                    if terr_y > top_y + TERRAIN_POKE_TOL_M {
                        sleeper_pokes.push(format!(
                            "{tname}[{si}].sleeper[{ti}] ({px:.1},{pz:.1}) terr={terr_y:.3} > top={top_y:.3}"
                        ));
                    }
                }
            }

            // Steel rail vertices + spatial index for crossing head check.
            for p in &sec.rails.positions {
                let key = ((p[0] / 4.0).floor() as i32, (p[2] / 4.0).floor() as i32);
                rail_vert_grid.entry(key).or_default().push(*p);
                if !on_open_land_track(p[0], p[2]) {
                    continue;
                }
                let terr_y = terrain_mesh_height_at(&map, p[0], p[2]);
                if p[1] < terr_y + 0.01 {
                    rail_pokes.push(format!(
                        "{tname}[{si}].rail ({:.1},{:.1}) y={:.3} < terr+0.01={:.3}",
                        p[0], p[2], p[1], terr_y + 0.01
                    ));
                }
            }
        }
    }

    // Index upward asphalt triangles for exact crossing clearance parity.
    let asphalt_tri_grid = build_asphalt_tri_grid(&road_parts);

    let mut crossing_errs = Vec::new();
    for (tname, track) in [
        ("main_loop", &rail_parts.main_loop),
        ("mega_loop", &rail_parts.mega_loop),
        ("cross_bay_bridge", &rail_parts.cross_bay_bridge),
    ] {
        for (ci, cr) in track.crossings.iter().enumerate() {
            let cx = cr.pos[0];
            let cz = cr.pos[2];
            let crossing_top = crossing_deck_top_y_at(cr, cx, cz);

            // Check all 4 tilted crossing deck corners (exact Godot EulerOrder::YXZ basis).
            for &(lx, lz) in &[
                (-RAIL_CROSSING_HALF_W_M, -RAIL_CROSSING_HALF_L_M),
                (RAIL_CROSSING_HALF_W_M, -RAIL_CROSSING_HALF_L_M),
                (RAIL_CROSSING_HALF_W_M, RAIL_CROSSING_HALF_L_M),
                (-RAIL_CROSSING_HALF_W_M, RAIL_CROSSING_HALF_L_M),
            ] {
                let corner = yxz_transform_point(
                    cr.pos,
                    cr.yaw_rad,
                    cr.pitch_rad,
                    cr.roll_rad,
                    [lx, RAIL_CROSSING_DECK_THICK_M, lz],
                );
                if let Some(road_y) = sample_asphalt_grid_max_y(&asphalt_tri_grid, corner[0], corner[2])
                    && corner[1] - road_y < RAIL_CROSSING_CORNER_PROUD_MIN_M
                {
                    crossing_errs.push(format!(
                        "{tname}.crossing[{ci}] corner({lx:+.1},{lz:+.1})@({:.1},{:.1}) under asphalt: deck={:.3} road={road_y:.3} (gap={:.3}m)",
                        corner[0],
                        corner[2],
                        corner[1],
                        corner[1] - road_y
                    ));
                }
            }

            // Check rail head clearance directly above the tilted deck plane on BOTH left/right rails
            // independently (maximizing height-above-deck-plane per rail so slopes cannot skew selection).
            let mut left_rail_gap = (f32::NEG_INFINITY, 0.0_f32, 0.0_f32, [0.0_f32; 2]);
            let mut right_rail_gap = (f32::NEG_INFINITY, 0.0_f32, 0.0_f32, [0.0_f32; 2]);
            let (sy, cy) = cr.yaw_rad.sin_cos();
            let rk_x = (cx / 4.0).floor() as i32;
            let rk_z = (cz / 4.0).floor() as i32;
            for dz in -1..=1 {
                for dx in -1..=1 {
                    if let Some(pts) = rail_vert_grid.get(&(rk_x + dx, rk_z + dz)) {
                        for p in pts {
                            let rx = p[0] - cx;
                            let rz = p[2] - cz;
                            if rx.hypot(rz) > 2.5 {
                                continue;
                            }
                            let deck_y = crossing_deck_top_y_at(cr, p[0], p[2]);
                            let gap = p[1] - deck_y;
                            let local_x = rx * cy - rz * sy;
                            if local_x < 0.0 {
                                if gap > left_rail_gap.0 {
                                    left_rail_gap = (gap, deck_y, p[1], [p[0], p[2]]);
                                }
                            } else if gap > right_rail_gap.0 {
                                right_rail_gap = (gap, deck_y, p[1], [p[0], p[2]]);
                            }
                        }
                    }
                }
            }
            for (side, (gap, deck_y, rail_y, [px, pz])) in
                [("L", left_rail_gap), ("R", right_rail_gap)]
            {
                if gap.is_finite() && gap < RAIL_HEAD_ABOVE_CROSSING_MIN_M {
                    crossing_errs.push(format!(
                        "{tname}.crossing[{ci}] rail {side}@({px:.1},{pz:.1}) buries rail head: deck={deck_y:.3} rail={rail_y:.3} (gap={gap:.3}m)"
                    ));
                }
            }
            if let Some(road_top) = sample_asphalt_grid_max_y(&asphalt_tri_grid, cx, cz)
                && crossing_top - road_top < RAIL_CROSSING_PROUD_MIN_M
            {
                crossing_errs.push(format!(
                    "{tname}.crossing[{ci}]@({cx:.1},{cz:.1}) sunk under road: crossing_top={crossing_top:.3} road_top={road_top:.3} (gap={:.3}m)",
                    crossing_top - road_top
                ));
            }
        }
    }

    let mut failures = Vec::new();
    for (label, list) in [
        ("ballast terrain poke-throughs", ballast_pokes),
        ("ballast skirt floats", skirt_floats),
        ("sleeper terrain poke-throughs", sleeper_pokes),
        ("steel rail terrain clips", rail_pokes),
        ("grade crossing height errors", crossing_errs),
    ] {
        if !list.is_empty() {
            failures.push(format!(
                "{} {label} (first 12):\n{}",
                list.len(),
                list.iter().take(12).cloned().collect::<Vec<_>>().join("\n")
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

#[test]
fn buildings_spires_stations_landmarks_and_silos_grounded_and_clear() {
    let map = IslandMap::new();
    let layouts = compute_district_layouts(&map);
    let stations = station_obbs(&map);
    let spires = spire_plinth_obbs();
    let mut failures = Vec::new();

    // 1. District enterable buildings: full interior + 6.25 m terrain grid grounding.
    let mut bldg_errs = Vec::new();
    let mut silo_errs = Vec::new();
    let mut all_buildings: Vec<(&'static str, usize, Obb2)> = Vec::new();
    for (slug, _, items) in layouts.as_scenes() {
        for (idx, it) in items.iter().enumerate() {
            if it.kind.is_building() {
                all_buildings.push((slug, idx, item_obb(it)));
            }
        }
    }
    for (slug, _, items) in layouts.as_scenes() {
        for (idx, it) in items.iter().enumerate() {
            if let Some(c) = it.kind.shell_cavity() {
                let obb = item_obb(it);
                let (min_gy, max_gy) = obb_full_terrain_min_max(&map, obb, 2.5);
                let floor_y = it.y + c.floor_y_m * it.scale;
                let skirt_y = it.y + c.foundation_bottom_y_m * it.scale;
                if floor_y < max_gy - TERRAIN_POKE_TOL_M {
                    bldg_errs.push(format!(
                        "{slug}[{idx}] {:?}@({:.1},{:.1}) terrain pokes floor: max_gy={max_gy:.3} > floor_y={floor_y:.3}",
                        it.kind, it.x, it.z
                    ));
                }
                if skirt_y > min_gy + TERRAIN_POKE_TOL_M {
                    bldg_errs.push(format!(
                        "{slug}[{idx}] {:?}@({:.1},{:.1}) skirt floats: skirt_y={skirt_y:.3} > min_gy={min_gy:.3}",
                        it.kind, it.x, it.z
                    ));
                }
            }
            if let Some(silo) = farm_silo_obb(it) {
                for [px, pz] in silo.perimeter_samples() {
                    if map.land_mask(px, pz) <= 0.04 {
                        silo_errs.push(format!("FarmSilo {slug}[{idx}] wet at ({px:.1},{pz:.1})"));
                        break;
                    }
                    let (rc, rk) = nearest_road_edge_clearance(&map, px, pz);
                    if rc < 0.0 {
                        silo_errs.push(format!(
                            "FarmSilo {slug}[{idx}] clips {rk:?} ({rc:.2}m) at ({px:.1},{pz:.1})"
                        ));
                        break;
                    }
                    if map.rail_dist(px, pz) < RAIL_BALLAST_HALF_W_M + 1.0 {
                        silo_errs.push(format!("FarmSilo {slug}[{idx}] clips rail at ({px:.1},{pz:.1})"));
                        break;
                    }
                    if in_any_pond(&map, px, pz, 0.5) {
                        silo_errs.push(format!("FarmSilo {slug}[{idx}] inside pond at ({px:.1},{pz:.1})"));
                        break;
                    }
                }
                for (sname, sobb) in &stations {
                    if sobb.overlaps(silo, 0.2) {
                        silo_errs.push(format!("FarmSilo {slug}[{idx}] overlaps station {sname}"));
                    }
                }
                for &(bslug, bidx, bobb) in &all_buildings {
                    if bslug == slug && bidx == idx {
                        continue;
                    }
                    if bobb.overlaps(silo, 0.0) {
                        silo_errs.push(format!(
                            "FarmSilo {slug}[{idx}] overlaps {bslug}[{bidx}]"
                        ));
                    }
                }
            }
        }
    }
    if !bldg_errs.is_empty() {
        failures.push(format!(
            "{} district building grounding errors (first 12):\n{}",
            bldg_errs.len(),
            bldg_errs.iter().take(12).cloned().collect::<Vec<_>>().join("\n")
        ));
    }
    if !silo_errs.is_empty() {
        failures.push(format!(
            "{} detached FarmSilo clearance errors (first 12):\n{}",
            silo_errs.len(),
            silo_errs.iter().take(12).cloned().collect::<Vec<_>>().join("\n")
        ));
    }

    // 2. All 9 skyline towers: canonical placement helper + full interior & 6.25 m terrain grid grounding.
    let mut spire_errs = Vec::new();
    for (i, &(x, z, w, h)) in SKYLINE_SPIRES.iter().enumerate() {
        let idx = i + 1;
        let style = BusinessBuildingStyle::HIGHRISE_STYLES[i % 3];
        let spec = skyline_tower_spec(idx, style, w, h);
        let plinth_w = w + SKYLINE_SPIRE_PLINTH_EXTRA_M;
        let (tower_y, _, _) =
            skyline_tower_placement_y(&map, &spec, x, z, plinth_w, SKYLINE_SPIRE_YAW_RAD);
        let (_, sp_obb) = spires[i];
        let (min_gy, max_gy) = obb_full_terrain_min_max(&map, sp_obb, 2.5);
        if tower_y + spec.base_floor_y_m < max_gy - TERRAIN_POKE_TOL_M {
            spire_errs.push(format!(
                "SkylineTower_{idx:02} floor poked: max_gy={max_gy:.3} > floor_y={:.3}",
                tower_y + spec.base_floor_y_m
            ));
        }
        if tower_y + spec.foundation_bottom_y_m > min_gy + TERRAIN_POKE_TOL_M {
            spire_errs.push(format!(
                "SkylineTower_{idx:02} skirt floats: skirt_y={:.3} > min_gy={min_gy:.3}",
                tower_y + spec.foundation_bottom_y_m
            ));
        }
    }
    if !spire_errs.is_empty() {
        failures.push(format!(
            "{} skyline tower grounding errors:\n{}",
            spire_errs.len(),
            spire_errs.join("\n")
        ));
    }

    // 2b. Ground-level exterior building accessories validated through canonical grounding/clearance helper.
    let bldg_idx = BuildingFootprintIndex::from_world(&layouts);
    let mut acc_errs = Vec::new();
    let check_ground_accessories = |label: &str,
                                    owner_x: f32,
                                    owner_z: f32,
                                    yaw_rad: f32,
                                    spec: &crate::world::buildings::MultiFloorBuildingSpec,
                                    errs: &mut Vec<String>| {
        let (sy, cy) = yaw_rad.sin_cos();
        for acc in exterior_accessories_for_spec(spec) {
            if acc.pos_m[1].abs() >= 0.05 {
                continue;
            }
            let wx = owner_x + acc.pos_m[0] * cy + acc.pos_m[2] * sy;
            let wz = owner_z - acc.pos_m[0] * sy + acc.pos_m[2] * cy;
            if let Some(gy) = ground_and_check_exterior_accessory(
                &map,
                &bldg_idx,
                [owner_x, owner_z],
                true,
                wx,
                wz,
                0.0,
            ) {
                let terr_y = terrain_mesh_height_at(&map, wx, wz);
                if (gy - terr_y).abs() > 0.15 {
                    errs.push(format!(
                        "{label} accessory {:?}@({wx:.1},{wz:.1}) mis-grounded: gy={gy:.3} terr={terr_y:.3}",
                        acc.kind
                    ));
                }
                let (rc, rk) = nearest_road_edge_clearance(&map, wx, wz);
                if rc < 0.0 {
                    errs.push(format!(
                        "{label} accessory {:?}@({wx:.1},{wz:.1}) clips {rk:?} ({rc:.2}m)",
                        acc.kind
                    ));
                }
                if map.rail_dist(wx, wz) < RAIL_BALLAST_HALF_W_M + 0.5 || map.land_mask(wx, wz) <= 0.04 {
                    errs.push(format!(
                        "{label} accessory {:?}@({wx:.1},{wz:.1}) clips rail or water",
                        acc.kind
                    ));
                }
            }
        }
    };
    for (slug, _, items) in layouts.as_scenes() {
        for (idx, it) in items.iter().enumerate() {
            let style = match it.kind {
                DistrictItemKind::UrbanMidriseBrick => BusinessBuildingStyle::UrbanMidriseBrick,
                DistrictItemKind::UrbanMidriseCream => BusinessBuildingStyle::UrbanMidriseCream,
                DistrictItemKind::UrbanMidriseEco => BusinessBuildingStyle::UrbanMidriseEco,
                DistrictItemKind::MegaBlockArtDeco => BusinessBuildingStyle::MegaBlockArtDeco,
                DistrictItemKind::MegaBlockSlate => BusinessBuildingStyle::MegaBlockSlate,
                DistrictItemKind::MegaBlockGlass => BusinessBuildingStyle::MegaBlockGlass,
                _ => continue,
            };
            let spec = business_building_spec(style);
            check_ground_accessories(&format!("{slug}[{idx}]"), it.x, it.z, it.yaw_rad, &spec, &mut acc_errs);
        }
    }
    for (i, &(x, z, w, h)) in SKYLINE_SPIRES.iter().enumerate() {
        let idx = i + 1;
        let style = BusinessBuildingStyle::HIGHRISE_STYLES[i % 3];
        let spec = skyline_tower_spec(idx, style, w, h);
        check_ground_accessories(&format!("SkylineTower_{idx:02}"), x, z, SKYLINE_SPIRE_YAW_RAD, &spec, &mut acc_errs);
    }
    if !acc_errs.is_empty() {
        failures.push(format!(
            "{} ground-level exterior accessory errors (first 12):\n{}",
            acc_errs.len(),
            acc_errs.iter().take(12).cloned().collect::<Vec<_>>().join("\n")
        ));
    }

    // 3. All 10 rail stations: canonical anchor helper + full rotated platform OBB grounding.
    let mut station_errs = Vec::new();
    for (st, (sname, sobb)) in map.stations.iter().zip(&stations) {
        let (min_gy, max_gy) = obb_full_terrain_min_max(&map, *sobb, 2.5);
        let (anchor_y, _, _) = rail_station_anchor_y(&map, st);
        if anchor_y + STATION_DECK_OFFSET_M < max_gy - TERRAIN_POKE_TOL_M {
            station_errs.push(format!(
                "station {sname} buried: max_gy={max_gy:.3} > deck_y={:.3}",
                anchor_y + STATION_DECK_OFFSET_M
            ));
        }
        if anchor_y + RAIL_STATION_SKIRT_BOTTOM_M > min_gy + TERRAIN_POKE_TOL_M {
            station_errs.push(format!(
                "station {sname} skirt floats: skirt_y={:.3} > min_gy={min_gy:.3}",
                anchor_y + RAIL_STATION_SKIRT_BOTTOM_M
            ));
        }
    }
    if !station_errs.is_empty() {
        failures.push(format!(
            "{} rail station grounding errors:\n{}",
            station_errs.len(),
            station_errs.join("\n")
        ));
    }

    // 4. All 33 landmarks pad flatness vs 0.24 m floor margin.
    let mut lm_errs = Vec::new();
    for spec in LANDMARKS.iter() {
        if spec.id == LandmarkId::CoveredBridge {
            continue;
        }
        let pad_y = map.landmark_pad_heights[spec.id as usize];
        let r = spec.flatten_radius * 0.80;
        let steps = ((r * 2.0) / 2.5).ceil().max(2.0) as usize;
        let mut worst = 0.0_f32;
        for iz in 0..=steps {
            let dz = -r + (iz as f32 / steps as f32) * (r * 2.0);
            for ix in 0..=steps {
                let dx = -r + (ix as f32 / steps as f32) * (r * 2.0);
                if dx.hypot(dz) > r {
                    continue;
                }
                let h = terrain_mesh_height_at(&map, spec.x + dx, spec.z + dz);
                worst = worst.max(h - (pad_y + 0.24));
            }
        }
        if worst > TERRAIN_POKE_TOL_M {
            lm_errs.push(format!(
                "landmark {:?} pad terrain exceeds pad+0.24m by +{worst:.3}m",
                spec.id
            ));
        }
    }
    if !lm_errs.is_empty() {
        failures.push(format!(
            "{} landmark pad poke-through warnings:\n{}",
            lm_errs.len(),
            lm_errs.join("\n")
        ));
    }

    // 5. Bay bridge approach ramp decks clear bank terrain across ±half_width & match road at s=0
    //    (canonical `bay_bridge_approach_profile`; local +X = (dz/len, -dx/len)).
    let mut bay_errs = Vec::new();
    for b in &map.bridges {
        let (ts, te) = bridge_touchdown_points(b);
        for (end_name, touch, deck) in [("start", ts, b.start), ("end", te, b.end)] {
            let knots = bay_bridge_approach_profile(&map, touch, deck, b);
            let segs = knots.len() - 1;
            let dx = deck[0] - touch[0];
            let dz = deck[1] - touch[1];
            let len = dx.hypot(dz).max(1.0);
            let rx = dz / len;
            let rz = -dx / len;
            if let Some(last) = knots.last()
                && last.roll_rad.abs() > 1e-4
            {
                bay_errs.push(format!(
                    "bay bridge {} ({end_name}) main-span join not flat: roll_rad={:.5}",
                    b.name, last.roll_rad
                ));
            }
            for (s, knot) in knots.iter().enumerate() {
                let t = s as f32 / segs as f32;
                let px = lerp(touch[0], deck[0], t);
                let pz = lerp(touch[1], deck[1], t);
                for &lat in &knot.lats_m {
                    let sx = px + rx * lat;
                    let sz = pz + rz * lat;
                    if map.land_mask(sx, sz) <= 0.02 {
                        continue;
                    }
                    let deck_y = knot.top_at_lat(lat);
                    let terr_y = terrain_mesh_height_at(&map, sx, sz);
                    if terr_y > deck_y + TERRAIN_POKE_TOL_M {
                        bay_errs.push(format!(
                            "bay bridge {} ({end_name}) s={s} lat={lat:+.1} ({sx:.1},{sz:.1}) terr={terr_y:.3} > deck={deck_y:.3}",
                            b.name
                        ));
                    }
                    if s == 0 && deck_y - terr_y > 0.25 {
                        bay_errs.push(format!(
                            "bay bridge {} ({end_name}) s=0 vertical step lat={lat:+.1} ({sx:.1},{sz:.1}) deck={deck_y:.3} terr={terr_y:.3} (step=+{:.3}m)",
                            b.name,
                            deck_y - terr_y
                        ));
                    }
                }
            }
        }
    }
    if !bay_errs.is_empty() {
        failures.push(format!(
            "{} bay bridge approach deck poke-throughs (first 12):\n{}",
            bay_errs.len(),
            bay_errs.iter().take(12).cloned().collect::<Vec<_>>().join("\n")
        ));
    }

    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

#[test]
fn all_rail_tracks_clear_all_bridges_and_join_smoothly() {
    let map = IslandMap::new();
    let rail_parts = build_rail_network_parts(&map);
    let spires = spire_plinth_obbs();
    let mut failures = Vec::new();

    for (rname, pts) in [
        ("rail_main", &map.rail_main),
        ("rail_mega", &map.rail_mega),
        ("rail_cross_bay_link", &map.rail_cross_bay_link),
    ] {
        for p in pts {
            for b in &map.bridges {
                let (ts, te) = bridge_touchdown_points(b);
                let d = segment_dist(ts, te, p[0], p[1]);
                let min_d = b.half_width + RAIL_BALLAST_HALF_W_M + 10.0;
                if d < min_d {
                    failures.push(format!(
                        "{rname} ({:.1},{:.1}) clips bay bridge {} approach: d={d:.2}m < {min_d:.2}m",
                        p[0], p[1], b.name
                    ));
                }
            }
            for rb in &map.river_bridges {
                let (ts, te) = IslandMap::river_bridge_touchdown_points(rb);
                let d = segment_dist(ts, te, p[0], p[1]);
                let min_d = rb.half_width + RAIL_BALLAST_HALF_W_M + 1.0;
                if d < min_d {
                    failures.push(format!(
                        "{rname} ({:.1},{:.1}) clips river bridge {}: d={d:.2}m < {min_d:.2}m",
                        p[0], p[1], rb.name
                    ));
                }
            }
            for spec in LANDMARKS.iter() {
                let d = (p[0] - spec.x).hypot(p[1] - spec.z);
                let min_d = spec.id.building_clear_radius_m() + RAIL_BALLAST_HALF_W_M - 0.5;
                if d < min_d {
                    failures.push(format!(
                        "{rname} ({:.1},{:.1}) clips landmark {:?}: d={d:.2}m < {min_d:.2}m",
                        p[0], p[1], spec.id
                    ));
                }
            }
            for &(sid, sp_obb) in &spires {
                let d = sp_obb.signed_point_distance(p[0], p[1]);
                if d < RAIL_BALLAST_HALF_W_M {
                    failures.push(format!(
                        "{rname} ({:.1},{:.1}) clips SkylineTower_{sid:02}: d={d:.2}m",
                        p[0], p[1]
                    ));
                }
            }
        }
    }

    // Verify zero actual rail vertices intersect any bay bridge EmbankmentWall zone.
    for (tname, track) in [
        ("main_loop", &rail_parts.main_loop),
        ("mega_loop", &rail_parts.mega_loop),
        ("cross_bay_bridge", &rail_parts.cross_bay_bridge),
    ] {
        for sec in &track.sections {
            for p in &sec.rails.positions {
                for b in &map.bridges {
                    let (ts, te) = bridge_touchdown_points(b);
                    if segment_dist(ts, b.start, p[0], p[2]) < b.half_width + 1.5
                        || segment_dist(b.end, te, p[0], p[2]) < b.half_width + 1.5
                    {
                        failures.push(format!(
                            "{tname} rail vert ({:.1},{:.1}) enters bay bridge {} embankment wall",
                            p[0], p[2], b.name
                        ));
                        break;
                    }
                }
            }
        }
    }

    // Verify rail_cross_bay_link joins rail_main and rail_mega seamlessly in XZ, Y, and tangent angle.
    if map.rail_cross_bay_link.len() >= 2 {
        for (end_name, ep, neighbor, loop_pts, loop_track) in [
            (
                "start",
                map.rail_cross_bay_link[0],
                map.rail_cross_bay_link[1],
                &map.rail_main,
                &rail_parts.main_loop,
            ),
            (
                "end",
                map.rail_cross_bay_link[map.rail_cross_bay_link.len() - 1],
                map.rail_cross_bay_link[map.rail_cross_bay_link.len() - 2],
                &map.rail_mega,
                &rail_parts.mega_loop,
            ),
        ] {
            let (d_xz, loop_dir) = closest_point_on_closed_polyline_with_tangent(loop_pts, ep[0], ep[1]);
            if d_xz > 1.0 {
                failures.push(format!(
                    "rail_cross_bay_link {end_name}@({:.1},{:.1}) gap to loop={d_xz:.2}m > 1.0m",
                    ep[0], ep[1]
                ));
            }
            let edx = ep[0] - neighbor[0];
            let edz = ep[1] - neighbor[1];
            let elen = edx.hypot(edz).max(1e-5);
            let cos_ang = ((edx / elen) * loop_dir[0] + (edz / elen) * loop_dir[1]).abs();
            if cos_ang < 0.5 {
                failures.push(format!(
                    "rail_cross_bay_link {end_name} merge angle too blunt: {:.1} deg (> 60 deg)",
                    cos_ang.clamp(0.0, 1.0).acos().to_degrees()
                ));
            }
            if let (Some(link_y), Some(loop_y)) = (
                nearest_rail_top_y(&rail_parts.cross_bay_bridge, ep[0], ep[1]),
                nearest_rail_top_y(loop_track, ep[0], ep[1]),
            ) && (link_y - loop_y).abs() > 0.10
            {
                failures.push(format!(
                    "rail_cross_bay_link {end_name}@({:.1},{:.1}) vertical mismatch: link_y={link_y:.3} vs loop_y={loop_y:.3}",
                    ep[0], ep[1]
                ));
            }
        }
    }

    assert!(
        failures.is_empty(),
        "{} rail topology errors (first 16):\n{}",
        failures.len(),
        failures.iter().take(16).cloned().collect::<Vec<_>>().join("\n")
    );
}

#[test]
fn highway_orange_shoulders_clear_all_intersecting_carriageways() {
    let map = IslandMap::new();
    let parts = build_road_network_parts(&map);
    let mut hits = Vec::new();
    let check_pt = |label: &str, x: f32, z: f32, hits: &mut Vec<String>| {
        if is_inside_bridge_span(&map.bridges, x, z)
            || is_inside_river_bridge_span(&map.river_bridges, x, z)
        {
            return;
        }
        let mut worst = 0.0_f32;
        let mut hit_kind = RoadCorridorKind::Highway;
        map.road_corridor.for_each_in_rect(
            x - 0.5,
            z - 0.5,
            x + 0.5,
            z + 0.5,
            |seg| {
                if matches!(seg.kind, RoadCorridorKind::Highway | RoadCorridorKind::Turnaround) {
                    return;
                }
                let d = segment_dist(seg.a, seg.b, x, z);
                let pen = seg.asphalt_half_w_m - d;
                if pen > worst {
                    worst = pen;
                    hit_kind = seg.kind;
                }
            },
            |_| {},
        );
        if worst > 0.05 {
            hits.push(format!(
                "{label} ({x:.1},{z:.1}) penetrates {hit_kind:?} carriageway by {worst:.2}m"
            ));
        }
    };
    for (si, sec) in parts.main_highway.sections.iter().enumerate() {
        let buf = &sec.orange_shoulders;
        for (ti, tri) in buf.indices.chunks_exact(3).enumerate() {
            let i0 = tri[0] as usize;
            let i1 = tri[1] as usize;
            let i2 = tri[2] as usize;
            if buf.normals[i0][1] < 0.5 || buf.normals[i1][1] < 0.5 || buf.normals[i2][1] < 0.5 {
                continue;
            }
            let a = buf.positions[i0];
            let b = buf.positions[i1];
            let c = buf.positions[i2];
            for (vi, p) in [a, b, c].into_iter().enumerate() {
                check_pt(&format!("hwy_sh[{si}].t{ti}.v{vi}"), p[0], p[2], &mut hits);
            }
            let cx = (a[0] + b[0] + c[0]) / 3.0;
            let cz = (a[2] + b[2] + c[2]) / 3.0;
            check_pt(&format!("hwy_sh[{si}].t{ti}.c"), cx, cz, &mut hits);
        }
    }
    assert!(
        hits.is_empty(),
        "{} highway orange shoulder intrusions into crossing carriageways (first 12):\n{}",
        hits.len(),
        hits.iter().take(12).cloned().collect::<Vec<_>>().join("\n")
    );
}

#[test]
fn road_endpoints_and_bridge_seams_have_zero_disconnects() {
    let map = IslandMap::new();
    let road_parts = build_road_network_parts(&map);
    let asphalt_grid = build_asphalt_tri_grid(&road_parts);
    let mut failures = Vec::new();

    let min_asphalt_dist = |px: f32, pz: f32| -> f32 {
        let gx = (px / 8.0).floor() as i32;
        let gz = (pz / 8.0).floor() as i32;
        let mut best = f32::INFINITY;
        for dz in -1..=1 {
            for dx in -1..=1 {
                let Some(tris) = asphalt_grid.get(&(gx + dx, gz + dz)) else {
                    continue;
                };
                for &[a, b, c] in tris {
                    let p2 = |v: [f32; 3]| [v[0], v[2]];
                    if triangle_bary_y_at_xz(a, b, c, px, pz).is_some() {
                        return 0.0;
                    }
                    best = best
                        .min(segment_dist(p2(a), p2(b), px, pz))
                        .min(segment_dist(p2(b), p2(c), px, pz))
                        .min(segment_dist(p2(c), p2(a), px, pz));
                }
            }
        }
        best
    };

    const BRIDGE_SEAM_OUT_M: f32 = 0.20;
    const BRIDGE_SEAM_EDGE_INSET_M: f32 = 1.15;
    const BRIDGE_SEAM_LAT_STEP_M: f32 = 1.0;
    const BRIDGE_SEAM_MAX_GAP_M: f32 = 0.15;

    let mut check_full_width_touchdown = |kind_label: &str,
                                          name: &str,
                                          start: [f32; 2],
                                          end: [f32; 2],
                                          half_width: f32,
                                          ts: [f32; 2],
                                          te: [f32; 2]| {
        let dx = end[0] - start[0];
        let dz = end[1] - start[1];
        let len = dx.hypot(dz).max(1.0);
        let ux = dx / len;
        let uz = dz / len;
        let rx = -uz;
        let rz = ux;
        let max_lat = (half_width - BRIDGE_SEAM_EDGE_INSET_M).max(0.0);
        let mut lats: Vec<f32> = Vec::new();
        let mut lat = -max_lat;
        while lat < max_lat - 1e-3 {
            lats.push(lat);
            lat += BRIDGE_SEAM_LAT_STEP_M;
        }
        lats.push(max_lat);

        for (end_name, base_pt, out_sign) in [("start", ts, -1.0_f32), ("end", te, 1.0_f32)] {
            let center_d = min_asphalt_dist(base_pt[0], base_pt[1]);
            if center_d > 0.25 {
                failures.push(format!(
                    "{kind_label} {name} ({end_name})@({:.1},{:.1}) has no road asphalt within 0.25m (nearest={center_d:.2}m)",
                    base_pt[0], base_pt[1]
                ));
            }
            for &l in &lats {
                let px = base_pt[0] + ux * (out_sign * BRIDGE_SEAM_OUT_M) + rx * l;
                let pz = base_pt[1] + uz * (out_sign * BRIDGE_SEAM_OUT_M) + rz * l;
                let d = min_asphalt_dist(px, pz);
                if d > BRIDGE_SEAM_MAX_GAP_M {
                    failures.push(format!(
                        "{kind_label} {name} ({end_name}) s=-{BRIDGE_SEAM_OUT_M:.2}m lat={l:+.2}m @({px:.1},{pz:.1}) gap={d:.3}m > {BRIDGE_SEAM_MAX_GAP_M:.2}m"
                    ));
                }
            }
        }
    };

    for b in &map.bridges {
        let (ts, te) = bridge_touchdown_points(b);
        check_full_width_touchdown("bay bridge", b.name, b.start, b.end, b.half_width, ts, te);
    }
    for rb in &map.river_bridges {
        let (ts, te) = IslandMap::river_bridge_touchdown_points(rb);
        check_full_width_touchdown("river bridge", rb.name, rb.start, rb.end, rb.half_width, ts, te);
    }

    let segments_intersect_2d = |a: [f32; 2], b: [f32; 2], c: [f32; 2], d: [f32; 2]| -> bool {
        let orient = |p: [f32; 2], q: [f32; 2], r: [f32; 2]| {
            (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])
        };
        let o1 = orient(a, b, c);
        let o2 = orient(a, b, d);
        let o3 = orient(c, d, a);
        let o4 = orient(c, d, b);
        (o1 * o2 <= 0.0) && (o3 * o4 <= 0.0)
    };

    // Verify Urban & Megalopolis grid street endpoints cleanly cross or meet crossing centerlines (zero V-notches).
    for (label, roads, grid_kind) in [
        ("urban_grid", &map.urban_grid_roads, RoadCorridorKind::UrbanGrid),
        ("mega_grid", &map.mega_grid_roads, RoadCorridorKind::MegaGrid),
    ] {
        for (ri, pts) in roads.iter().enumerate() {
            if pts.len() < 2 {
                continue;
            }
            for (end_name, ep, neighbor) in [
                ("start", pts[0], pts[1]),
                ("end", pts[pts.len() - 1], pts[pts.len() - 2]),
            ] {
                let edx = ep[0] - neighbor[0];
                let edz = ep[1] - neighbor[1];
                let elen = edx.hypot(edz).max(1e-5);
                let dir = [edx / elen, edz / elen];
                let mut near_cross = false;
                let mut covers_cross = false;
                let mut best_gap = f32::INFINITY;
                map.road_corridor.for_each_in_rect(
                    ep[0] - 8.0,
                    ep[1] - 8.0,
                    ep[0] + 8.0,
                    ep[1] + 8.0,
                    |seg| {
                        let sdx = seg.b[0] - seg.a[0];
                        let sdz = seg.b[1] - seg.a[1];
                        let slen = sdx.hypot(sdz).max(1e-5);
                        let dot = ((sdx / slen) * dir[0] + (sdz / slen) * dir[1]).abs();
                        if seg.kind == grid_kind && dot > 0.85 {
                            return;
                        }
                        if dot < 0.7 {
                            let d_ep = segment_dist(seg.a, seg.b, ep[0], ep[1]);
                            let d_nb = segment_dist(seg.a, seg.b, neighbor[0], neighbor[1]);
                            if d_ep <= seg.asphalt_half_w_m + 3.0 && d_ep < d_nb {
                                near_cross = true;
                                best_gap = best_gap.min(d_ep);
                                if d_ep <= 0.55
                                    || segments_intersect_2d(neighbor, ep, seg.a, seg.b)
                                    || segment_dist(neighbor, ep, seg.a[0], seg.a[1]) <= 0.55
                                    || segment_dist(neighbor, ep, seg.b[0], seg.b[1]) <= 0.55
                                {
                                    covers_cross = true;
                                }
                            }
                        }
                    },
                    |_| {},
                );
                if near_cross && !covers_cross {
                    failures.push(format!(
                        "{label}[{ri}] {end_name}@({:.1},{:.1}) stops {best_gap:.2}m short of crossing centerline (V-notch risk)",
                        ep[0], ep[1]
                    ));
                }
            }
        }
    }

    assert!(
        failures.is_empty(),
        "{} road endpoint / bridge seam disconnects (first 16):\n{}",
        failures.len(),
        failures.iter().take(16).cloned().collect::<Vec<_>>().join("\n")
    );
}

#[test]
fn all_bridges_are_aligned_with_approaching_roads_and_clear_of_collisions() {
    const TOUCH_ALIGN_MAX_M: f32 = 0.25;
    const NEAR_SAMPLE_MAX_M: f32 = 4.0;
    const FAR_SAMPLE_MAX_M: f32 = 14.0;
    const NEAR_ANGLE_MAX_DEG: f32 = 4.0;
    const FAR_ANGLE_MAX_DEG: f32 = 10.0;
    const COLLISION_END_PAD_M: f32 = 14.0;
    const COLLISION_LAT_PAD_M: f32 = 3.0;
    const BAY_PARAPET_INSET_M: f32 = 1.15;
    const RIVER_PARAPET_INSET_M: f32 = 0.25;
    const BAY_FLARE_LEN_M: f32 = 14.0;
    const BAY_COLLAR_LEN_M: f32 = 2.0;
    const RIVER_FLARE_LEN_M: f32 = 5.0;
    const RIVER_COLLAR_LEN_M: f32 = 2.0;
    const FLARE_ANGLE_MAX_DEG: f32 = 12.0;

    let map = IslandMap::new();
    let all_roads = collect_raw_roads(&map);
    let mut failures = Vec::new();

    let find_primary_road = |pt: [f32; 2]| -> (usize, &'static str, &[[f32; 2]], RoadCorridorKind, f32) {
        let mut best_idx = 0usize;
        let mut best_label = "highway";
        let mut best_pts = all_roads[0].1;
        let mut best_kind = all_roads[0].2;
        let mut best_d = f32::INFINITY;
        for (i, (label, pts, kind)) in all_roads.iter().enumerate() {
            if !label.starts_with("highway") && !label.starts_with("sec_") {
                continue;
            }
            for w in pts.windows(2) {
                let d = segment_dist(w[0], w[1], pt[0], pt[1]);
                if d < best_d {
                    best_d = d;
                    best_idx = i;
                    best_label = if label == "highway" { "highway" } else { "secondary" };
                    best_pts = *pts;
                    best_kind = *kind;
                }
            }
        }
        (best_idx, best_label, best_pts, best_kind, best_d)
    };

    let sample_angle_deg = |pts: &[[f32; 2]], pt: [f32; 2], out_dir: [f32; 2]| -> f32 {
        let mut best_d = f32::INFINITY;
        let mut best_ang = 90.0_f32;
        for w in pts.windows(2) {
            let dx = w[1][0] - w[0][0];
            let dz = w[1][1] - w[0][1];
            let seg_len = dx.hypot(dz);
            if seg_len < 1e-4 {
                continue;
            }
            let d = segment_dist(w[0], w[1], pt[0], pt[1]);
            if d < best_d {
                best_d = d;
                let dot = ((dx / seg_len) * out_dir[0] + (dz / seg_len) * out_dir[1])
                    .abs()
                    .clamp(0.0, 1.0);
                best_ang = dot.acos().to_degrees();
            }
        }
        best_ang
    };

    let mut check_bridge = |kind_tag: &str,
                            name: &str,
                            start: [f32; 2],
                            end: [f32; 2],
                            half_width: f32,
                            approach_len: f32,
                            ts: [f32; 2],
                            te: [f32; 2],
                            parapet_inset: f32,
                            collar_len: f32,
                            flare_len: f32| {
        let dx = end[0] - start[0];
        let dz = end[1] - start[1];
        let span_len = dx.hypot(dz).max(1.0);
        let u = [dx / span_len, dz / span_len];
        let r = [-u[1], u[0]];

        let mut connected_indices = Vec::new();
        for (end_name, touch, out_dir) in [("start", ts, [-u[0], -u[1]]), ("end", te, u)] {
            let (r_idx, r_tag, pts, r_kind, d_touch) = find_primary_road(touch);
            connected_indices.push(r_idx);
            let mut max_near_deg = 0.0_f32;
            let mut max_far_deg = 0.0_f32;
            for step in 0..=14 {
                let d_s = step as f32;
                let p = [touch[0] + out_dir[0] * d_s, touch[1] + out_dir[1] * d_s];
                let ang = sample_angle_deg(pts, p, out_dir);
                if d_s <= NEAR_SAMPLE_MAX_M {
                    max_near_deg = max_near_deg.max(ang);
                }
                if d_s <= FAR_SAMPLE_MAX_M {
                    max_far_deg = max_far_deg.max(ang);
                }
            }

            let road_hw = corridor_profile(r_kind).asphalt_half_w_m();
            let inset_hw = half_width - parapet_inset;
            let deck_hw = inset_hw.max(road_hw);
            let actual_flare_len = if inset_hw <= road_hw + 0.35 {
                collar_len
            } else {
                flare_len
            };
            let flare_deg = (deck_hw - road_hw).max(0.0).atan2(actual_flare_len).to_degrees();
            println!(
                "BRIDGE_ALIGN {kind_tag} {name:<28} {end_name:<5} ts=({:.2},{:.2}) u=({:.4},{:.4}) road={}({r_kind:?}) d={d_touch:.3}m near={max_near_deg:.2}deg far={max_far_deg:.2}deg flare={flare_deg:.2}deg",
                touch[0], touch[1], out_dir[0], out_dir[1], r_tag
            );
            if d_touch > TOUCH_ALIGN_MAX_M {
                failures.push(format!(
                    "{kind_tag} {name} ({end_name}) touchdown {d_touch:.3}m > {TOUCH_ALIGN_MAX_M:.2}m from {r_tag}"
                ));
            }
            if max_near_deg > NEAR_ANGLE_MAX_DEG {
                failures.push(format!(
                    "{kind_tag} {name} ({end_name}) angle within {NEAR_SAMPLE_MAX_M:.0}m = {max_near_deg:.2}deg > {NEAR_ANGLE_MAX_DEG:.1}deg"
                ));
            }
            if max_far_deg > FAR_ANGLE_MAX_DEG {
                failures.push(format!(
                    "{kind_tag} {name} ({end_name}) angle within {FAR_SAMPLE_MAX_M:.0}m = {max_far_deg:.2}deg > {FAR_ANGLE_MAX_DEG:.1}deg"
                ));
            }
            if flare_deg > FLARE_ANGLE_MAX_DEG {
                failures.push(format!(
                    "{kind_tag} {name} ({end_name}) flare angle = {flare_deg:.2}deg > {FLARE_ANGLE_MAX_DEG:.1}deg"
                ));
            }
        }

        let s_min = -approach_len - COLLISION_END_PAD_M;
        let s_max = span_len + approach_len + COLLISION_END_PAD_M;
        let lat_lim = half_width + COLLISION_LAT_PAD_M;
        for (ri, (rlabel, pts, _)) in all_roads.iter().enumerate() {
            if connected_indices.contains(&ri) {
                continue;
            }
            for w in pts.windows(2) {
                let seg_len = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
                let steps = (seg_len.ceil() as usize).max(1);
                for k in 0..=steps {
                    let t = k as f32 / steps as f32;
                    let px = w[0][0] + (w[1][0] - w[0][0]) * t;
                    let pz = w[0][1] + (w[1][1] - w[0][1]) * t;
                    let rx = px - start[0];
                    let rz = pz - start[1];
                    let s = rx * u[0] + rz * u[1];
                    let lat = rx * r[0] + rz * r[1];
                    if s >= s_min && s <= s_max && lat.abs() < lat_lim {
                        failures.push(format!(
                            "{kind_tag} {name} intruded by non-connecting road {rlabel} at ({px:.1},{pz:.1}) s={s:.1}m lat={lat:+.1}m"
                        ));
                        break;
                    }
                }
            }
        }
    };

    for b in &map.bridges {
        let (ts, te) = bridge_touchdown_points(b);
        check_bridge(
            "BAY",
            b.name,
            b.start,
            b.end,
            b.half_width,
            BRIDGE_APPROACH_LEN_M,
            ts,
            te,
            BAY_PARAPET_INSET_M,
            BAY_COLLAR_LEN_M,
            BAY_FLARE_LEN_M,
        );
    }
    for rb in &map.river_bridges {
        let (ts, te) = IslandMap::river_bridge_touchdown_points(rb);
        check_bridge(
            "RIV",
            rb.name,
            rb.start,
            rb.end,
            rb.half_width,
            rb.approach_len_m,
            ts,
            te,
            RIVER_PARAPET_INSET_M,
            RIVER_COLLAR_LEN_M,
            RIVER_FLARE_LEN_M,
        );
    }

    assert!(
        failures.is_empty(),
        "{} bridge alignment / collision failures (first 16):\n{}",
        failures.len(),
        failures.iter().take(16).cloned().collect::<Vec<_>>().join("\n")
    );
}

#[test]
fn seawall_and_boardwalk_are_continuous_grounded_and_capped() {
    let map = IslandMap::new();
    let road_parts = build_road_network_parts(&map);
    let mut failures = Vec::new();

    // Extract upward coping samples sorted by Z and grouped into continuous runs (gap <= 10 m).
    let mut pts_by_z: HashMap<i32, (f32, f32, f32, usize)> = HashMap::new();
    for buf in &road_parts.urban_seawall {
        for (vi, p) in buf.positions.iter().enumerate() {
            if buf.normals[vi][1] < 0.7 {
                continue;
            }
            let key = (p[2] / 6.0).round() as i32;
            let e = pts_by_z.entry(key).or_insert((0.0, 0.0, 0.0, 0));
            e.0 += p[0];
            e.1 += p[1];
            e.2 += p[2];
            e.3 += 1;
        }
    }
    let mut samples: Vec<[f32; 3]> = pts_by_z
        .into_values()
        .map(|(sx, sy, sz, n)| [sx / n as f32, sy / n as f32, sz / n as f32])
        .collect();
    samples.sort_by(|a, b| a[2].total_cmp(&b[2]));
    assert!(!samples.is_empty(), "expected non-empty urban_seawall coping samples");

    let mut runs: Vec<Vec<[f32; 3]>> = Vec::new();
    for s in samples {
        let extend = runs
            .last()
            .and_then(|r| r.last())
            .is_some_and(|prev| (s[0] - prev[0]).hypot(s[2] - prev[2]) <= 10.5);
        if extend {
            if let Some(r) = runs.last_mut() {
                r.push(s);
            }
        } else {
            runs.push(vec![s]);
        }
    }

    for (ri, run) in runs.iter().enumerate() {
        let mut arc_len = 0.0_f32;
        for (wi, w) in run.windows(2).enumerate() {
            let ds = (w[1][0] - w[0][0]).hypot(w[1][2] - w[0][2]);
            arc_len += ds;
            // Outer 2.4 m tapered end-cap ramps intentionally slope down to ground at run start/end.
            let is_end_cap_bucket = run.len() >= 4 && (wi == 0 || wi + 2 == run.len());
            if !is_end_cap_bucket && ds > 0.5 {
                let grade = (w[1][1] - w[0][1]).abs() / ds;
                if grade > 0.22 {
                    failures.push(format!(
                        "seawall run[{ri}] grade too steep ({grade:.3} > 0.22) at ({:.1},{:.1})",
                        w[0][0], w[0][2]
                    ));
                }
            }
        }
        if arc_len < 20.0 {
            failures.push(format!(
                "seawall run[{ri}] is a short shard (arc_len={arc_len:.1}m < 20.0m) near ({:.1},{:.1})",
                run[0][0], run[0][2]
            ));
        }
        for s in run {
            let shore_y = terrain_mesh_height_at(&map, s[0] - 2.0, s[2]).max(0.0);
            if s[1] - shore_y > 2.6 {
                failures.push(format!(
                    "seawall run[{ri}] coping floats +{:.2}m above adjacent shore at ({:.1},{:.1}) (top={:.2}, shore={shore_y:.2})",
                    s[1] - shore_y,
                    s[0],
                    s[2],
                    s[1]
                ));
            }
        }
    }

    assert!(
        failures.is_empty(),
        "{} seawall/boardwalk continuity errors (first 16):\n{}",
        failures.len(),
        failures.iter().take(16).cloned().collect::<Vec<_>>().join("\n")
    );
}

#[test]
fn all_enterable_buildings_have_walkable_street_connected_ramps() {
    let map = IslandMap::new();
    let layouts = compute_district_layouts(&map);
    let spires = spire_plinth_obbs();
    let mut failures = Vec::new();

    for (slug, _, items) in layouts.as_scenes() {
        for (idx, it) in items.iter().enumerate() {
            let Some(c) = it.kind.shell_cavity() else {
                continue;
            };
            let obb = item_obb(it);
            let (min_gy, max_gy) = obb_full_terrain_min_max(&map, obb, 2.5);
            let world_floor_y = it.y + c.floor_y_m * it.scale;
            let world_skirt_bot = it.y + c.foundation_bottom_y_m * it.scale;
            if world_floor_y < max_gy + 0.10 {
                failures.push(format!(
                    "{slug}[{idx}] {:?}@({:.1},{:.1}) floor clearance low: floor={world_floor_y:.3} max_gy={max_gy:.3}",
                    it.kind, it.x, it.z
                ));
            }
            if world_skirt_bot > min_gy - 0.15 {
                failures.push(format!(
                    "{slug}[{idx}] {:?}@({:.1},{:.1}) skirt burial shallow: skirt={world_skirt_bot:.3} min_gy={min_gy:.3}",
                    it.kind, it.x, it.z
                ));
            }
            let toe_z = (c.depth_m * 0.5 + c.ramp_depth_m) * it.scale;
            let toe_hw = c.door_w_m * 0.5 * it.scale;
            let mut toe_min_gy = f32::INFINITY;
            for lx in [-toe_hw, 0.0, toe_hw] {
                let [px, pz] = obb.world_pt(lx, toe_z);
                toe_min_gy = toe_min_gy.min(terrain_mesh_height_at(&map, px, pz));
            }
            let world_ramp_toe_y = it.y + c.ramp_bottom_y_m * it.scale;
            if world_ramp_toe_y > toe_min_gy - 0.04 {
                failures.push(format!(
                    "{slug}[{idx}] {:?}@({:.1},{:.1}) floating ramp toe: toe={world_ramp_toe_y:.3} > toe_min_gy-0.04={:.3}",
                    it.kind,
                    it.x,
                    it.z,
                    toe_min_gy - 0.04
                ));
            }
        }
    }

    for (i, &(x, z, w, h)) in SKYLINE_SPIRES.iter().enumerate() {
        let idx = i + 1;
        let style = BusinessBuildingStyle::HIGHRISE_STYLES[i % 3];
        let spec = skyline_tower_spec(idx, style, w, h);
        let plinth_w = w + SKYLINE_SPIRE_PLINTH_EXTRA_M;
        let (tower_y, _, _) =
            skyline_tower_placement_y(&map, &spec, x, z, plinth_w, SKYLINE_SPIRE_YAW_RAD);
        let (_, sp_obb) = spires[i];
        let (min_gy, max_gy) = obb_full_terrain_min_max(&map, sp_obb, 2.5);
        if tower_y + spec.base_floor_y_m < max_gy + 0.10 {
            failures.push(format!(
                "SkylineTower_{idx:02} floor clearance low: floor={:.3} max_gy={max_gy:.3}",
                tower_y + spec.base_floor_y_m
            ));
        }
        if tower_y + spec.foundation_bottom_y_m > min_gy - 0.15 {
            failures.push(format!(
                "SkylineTower_{idx:02} skirt burial shallow: skirt={:.3} min_gy={min_gy:.3}",
                tower_y + spec.foundation_bottom_y_m
            ));
        }
        let toe_z = spec.base_depth_m * 0.5 + spec.ramp_depth_m;
        let toe_hw = spec.door_w_m * 0.5;
        let mut toe_min_gy = f32::INFINITY;
        for lx in [-toe_hw, 0.0, toe_hw] {
            let [px, pz] = sp_obb.world_pt(lx, toe_z);
            toe_min_gy = toe_min_gy.min(terrain_mesh_height_at(&map, px, pz));
        }
        let world_ramp_toe_y = tower_y + spec.ramp_bottom_y_m;
        if world_ramp_toe_y > toe_min_gy - 0.04 {
            failures.push(format!(
                "SkylineTower_{idx:02} floating ramp toe: toe={world_ramp_toe_y:.3} > toe_min_gy-0.04={:.3}",
                toe_min_gy - 0.04
            ));
        }
    }

    assert!(
        failures.is_empty(),
        "{} building ramp/grounding flow errors (first 16):\n{}",
        failures.len(),
        failures.iter().take(16).cloned().collect::<Vec<_>>().join("\n")
    );
}

#[test]
fn curbs_and_sidewalks_have_no_retaining_cliffs_or_micro_shards() {
    let map = IslandMap::new();
    let parts = build_road_network_parts(&map);
    let mut cliffs: Vec<(f32, bool, String)> = Vec::new();
    let mut check_buf = |label: &str, is_curb: bool, buf: &MeshBuffer| {
        for (vi, p) in buf.positions.iter().enumerate() {
            if buf.normals[vi][1] < 0.5 {
                continue;
            }
            if map.land_mask(p[0], p[2]) <= 0.02
                || is_inside_bridge_span(&map.bridges, p[0], p[2])
                || is_inside_river_bridge_span(&map.river_bridges, p[0], p[2])
                || is_inside_covered_bridge(p[0], p[2])
                || map.rail_dist(p[0], p[2]) < RAIL_BALLAST_HALF_W_M + 1.0
            {
                continue;
            }
            let (rd, rw, _) = map.river_dist(p[0], p[2]);
            if rd < rw + RIVER_BRIDGE_AUDIT_PAD_M {
                continue;
            }
            let terr_y = terrain_mesh_height_at(&map, p[0], p[2]);
            let dy = p[1] - terr_y;
            let (outer_clr, _) = map.road_corridor.query_outer_clearance(p[0], p[2], 3.0);
            let is_outer_edge = outer_clr.abs() <= 0.22;
            let limit_m = if is_outer_edge { 0.48 } else { 0.565 };
            if dy > limit_m {
                let edge_tag = if is_outer_edge { "outer" } else { "inner" };
                cliffs.push((
                    dy,
                    is_curb,
                    format!(
                        "{label}.v{vi} [{edge_tag} clr={outer_clr:.2}] ({:.1},{:.1}) y={:.3} terr={terr_y:.3} (+{dy:.2}m > +{limit_m:.2}m)",
                        p[0], p[2], p[1]
                    ),
                ));
            }
        }
    };
    for (i, buf) in parts.all_curb_buffers().enumerate() {
        check_buf(&format!("curb[{i}]"), true, buf);
    }
    for (i, buf) in parts.all_brick_sidewalk_buffers().enumerate() {
        check_buf(&format!("sidewalk[{i}]"), false, buf);
    }
    cliffs.sort_by(|a, b| b.0.total_cmp(&a.0));
    let curb_count = cliffs.iter().filter(|c| c.1).count();
    let sw_count = cliffs.len() - curb_count;
    assert!(
        cliffs.is_empty(),
        "{} curb/sidewalk retaining-cliff vertices (curb={curb_count}, sidewalk={sw_count}) > +0.48m above terrain (worst 16):\n{}",
        cliffs.len(),
        cliffs
            .iter()
            .take(16)
            .map(|c| c.2.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    );
}
