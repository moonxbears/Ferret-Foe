//! Canonical road corridor widths, elevation layering, shared grid constants, and O(1)
//! spatial-hashed roadbed grading / clearance index (Godot-free).
//!
//! Single source of truth consumed by `map/heightfield.rs`, `map/mod.rs`, `map/map_render.rs`,
//! `districts.rs`, `road_mesh.rs`, `road_graph.rs`, `pedestrian_paths.rs`, `grass_maps.rs`,
//! `dressing/*`, and `placement_audit.rs`. Units: meters (`_M`), radians (`_RAD`).

use crate::world::map::coastline::{
    WORLD_D, WORLD_HALF_D, WORLD_HALF_W, WORLD_W, segment_dist_sq, smoothstep,
};
use std::f32::consts::PI;

/// Bayfront-parallel street grid rotation angle for `District::Urban` (~41.5 deg NE-SW).
pub const URBAN_GRID_ANGLE_RAD: f32 = 41.5 * PI / 180.0;
/// Peninsula-parallel street grid rotation angle for `District::Megalopolis` (~31 deg tilted diamond).
pub const MEGA_GRID_ANGLE_RAD: f32 = 31.0 * PI / 180.0;
/// Urban city block grid pitch in meters.
pub const URBAN_GRID_PERIOD_M: f32 = 70.0;
/// Megalopolis skyscraper block grid pitch in meters.
pub const MEGA_GRID_PERIOD_M: f32 = 64.0;
/// Grid centerline phase offset in rotated Urban local space (meters).
pub const URBAN_GRID_PHASE_M: f32 = 4.0;
/// Grid centerline phase offset in rotated Megalopolis local space (meters).
pub const MEGA_GRID_PHASE_M: f32 = 5.0;
/// Canonical yaw aligning Megalopolis `SKYLINE_SPIRES` podiums and towers to the `31 deg` grid.
pub const SKYLINE_SPIRE_YAW_RAD: f32 = -MEGA_GRID_ANGLE_RAD;
/// Full exterior plinth overhang added to spire width `w` in `baker.rs` (`PodiumPlinth = w + 5.4 m`).
pub const SKYLINE_SPIRE_PLINTH_EXTRA_M: f32 = 5.4;

/// Generously beveled raised concrete curb height shared by road meshes and audits (meters).
pub const CURB_HEIGHT_M: f32 = 0.16;
/// Curb inner chamfer width in meters.
pub const CURB_BEVEL_M: f32 = 0.08;
/// Curb outer chamfer width in meters.
pub const CURB_OUTER_BEVEL_M: f32 = 0.05;
/// Standard raised curb-only strip width in meters.
pub const CURB_ONLY_W_M: f32 = 0.42;
/// Inner concrete curb width bordering brick sidewalks in meters.
pub const SIDEWALK_INNER_CURB_W_M: f32 = 0.34;
/// Brick sidewalk width along Urban/Megalopolis streets in meters.
pub const SIDEWALK_BRICK_W_URBAN_M: f32 = 1.45;
/// Brick sidewalk width along Suburban collectors and secondary streets in meters.
pub const SIDEWALK_BRICK_W_SUBURBAN_M: f32 = 0.96;
/// Outer concrete edging curb width bordering brick sidewalks in meters.
pub const SIDEWALK_OUTER_CURB_W_M: f32 = 0.22;
/// Top surface height of raised brick sidewalks relative to road terrain grade (meters).
pub const SIDEWALK_SURFACE_Y_M: f32 = 0.145;
/// Rail ballast half-width at ground contact matching `rail_mesh.rs` (meters).
pub const RAIL_BALLAST_HALF_W_M: f32 = 2.95;
/// Flat half-width of the graded railbed bench cut/filled into dry terrain (meters).
pub const RAIL_GRADE_FLAT_HALF_W_M: f32 = 3.15;
/// Outer half-width where the railbed embankment blends back into natural terrain (meters).
pub const RAIL_GRADE_OUTER_HALF_W_M: f32 = 10.5;
/// Grading priority for railbeds (strictly below all road priorities `10..62`).
pub const RAIL_GRADE_PRIORITY: u8 = 5;

/// Semantic road corridor class owning exact cross-section dimensions, elevation priority, and grading margins.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum RoadCorridorKind {
    Highway = 0,
    SecondaryPaved = 1,
    SecondarySuburban = 2,
    SecondaryUrban = 3,
    FrontierTrail = 4,
    UrbanGrid = 5,
    MegaGrid = 6,
    Collector = 7,
    Stem = 8,
    Bulb = 9,
    Turnaround = 10,
}

/// Complete physical cross-section profile for one [`RoadCorridorKind`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoadCorridorProfile {
    /// Asphalt or gravel carriageway half-width in meters (`0.0` for radial bulbs; use `bulb.radius_m`).
    pub carriageway_half_w_m: f32,
    /// Paved arterial shoulder width flanking each side of carriageway in meters.
    pub shoulder_w_m: f32,
    /// Inner concrete curb width flanking asphalt edge in meters.
    pub inner_curb_w_m: f32,
    /// Raised terracotta-brick sidewalk width in meters (`0.0` if curb-only or shoulder road).
    pub sidewalk_w_m: f32,
    /// Outer concrete edging curb width outside the brick sidewalk in meters.
    pub outer_curb_w_m: f32,
    /// Base surface lift above graded terrain elevation to establish deterministic intersection layering.
    pub surface_offset_m: f32,
    /// Overlap priority: higher values trim lower-priority curbs and win coplanar intersection layering.
    pub priority: u8,
    /// Flat shoulder pad added beyond `outer_half_w_m` during terrain roadbed grading (meters).
    pub grade_flat_extra_m: f32,
    /// Embankment cut/fill feather width extending outside the flat roadbed pad (meters).
    pub grade_outer_extra_m: f32,
}

impl RoadCorridorProfile {
    /// Half-width of drivable asphalt/gravel + paved shoulder (excluding raised curbs/sidewalks).
    #[inline]
    pub const fn asphalt_half_w_m(self) -> f32 {
        self.carriageway_half_w_m + self.shoulder_w_m
    }

    /// Total half-width from centerline to the outermost curb/sidewalk edge.
    #[inline]
    pub const fn outer_half_w_m(self) -> f32 {
        self.carriageway_half_w_m
            + self.shoulder_w_m
            + self.inner_curb_w_m
            + self.sidewalk_w_m
            + self.outer_curb_w_m
    }

    /// Half-width of the level roadbed cut/fill bench in `IslandMap::height()`.
    #[inline]
    pub const fn grade_flat_half_w_m(self) -> f32 {
        self.outer_half_w_m() + self.grade_flat_extra_m
    }

    /// Outer half-width where terrain roadbed embankment blends completely back to natural relief.
    #[inline]
    pub const fn grade_outer_half_w_m(self) -> f32 {
        self.grade_flat_half_w_m() + self.grade_outer_extra_m
    }

    /// Center lateral offset of the raised brick sidewalk (`None` when road has no brick sidewalk).
    #[inline]
    pub const fn sidewalk_center_offset_m(self) -> Option<f32> {
        if self.sidewalk_w_m <= 0.0 {
            None
        } else {
            Some(self.asphalt_half_w_m() + self.inner_curb_w_m + self.sidewalk_w_m * 0.5)
        }
    }
}

/// Canonical profile lookup shared across terrain grading, road meshing, foliage, placement, and audits.
#[inline]
pub const fn corridor_profile(kind: RoadCorridorKind) -> RoadCorridorProfile {
    match kind {
        RoadCorridorKind::Highway => RoadCorridorProfile {
            carriageway_half_w_m: 5.4,
            shoulder_w_m: 2.6,
            inner_curb_w_m: 0.0,
            sidewalk_w_m: 0.0,
            outer_curb_w_m: 0.0,
            surface_offset_m: 0.120,
            priority: 60,
            grade_flat_extra_m: 1.0,
            grade_outer_extra_m: 9.0,
        },
        RoadCorridorKind::SecondaryPaved => RoadCorridorProfile {
            carriageway_half_w_m: 3.9,
            shoulder_w_m: 0.0,
            inner_curb_w_m: CURB_ONLY_W_M,
            sidewalk_w_m: 0.0,
            outer_curb_w_m: 0.0,
            surface_offset_m: 0.098,
            priority: 30,
            grade_flat_extra_m: 0.8,
            grade_outer_extra_m: 7.0,
        },
        RoadCorridorKind::SecondarySuburban => RoadCorridorProfile {
            carriageway_half_w_m: 3.9,
            shoulder_w_m: 0.0,
            inner_curb_w_m: SIDEWALK_INNER_CURB_W_M,
            sidewalk_w_m: SIDEWALK_BRICK_W_SUBURBAN_M,
            outer_curb_w_m: SIDEWALK_OUTER_CURB_W_M,
            surface_offset_m: 0.098,
            priority: 30,
            grade_flat_extra_m: 1.6,
            grade_outer_extra_m: 14.0,
        },
        RoadCorridorKind::SecondaryUrban => RoadCorridorProfile {
            carriageway_half_w_m: 3.9,
            shoulder_w_m: 0.0,
            inner_curb_w_m: SIDEWALK_INNER_CURB_W_M,
            sidewalk_w_m: SIDEWALK_BRICK_W_URBAN_M,
            outer_curb_w_m: SIDEWALK_OUTER_CURB_W_M,
            surface_offset_m: 0.098,
            priority: 32,
            grade_flat_extra_m: 1.6,
            grade_outer_extra_m: 14.0,
        },
        RoadCorridorKind::FrontierTrail => RoadCorridorProfile {
            carriageway_half_w_m: 3.0,
            shoulder_w_m: 0.0,
            inner_curb_w_m: 0.0,
            sidewalk_w_m: 0.0,
            outer_curb_w_m: 0.0,
            surface_offset_m: 0.080,
            priority: 10,
            grade_flat_extra_m: 0.6,
            grade_outer_extra_m: 5.5,
        },
        RoadCorridorKind::UrbanGrid => RoadCorridorProfile {
            carriageway_half_w_m: 3.3,
            shoulder_w_m: 0.0,
            inner_curb_w_m: SIDEWALK_INNER_CURB_W_M,
            sidewalk_w_m: SIDEWALK_BRICK_W_URBAN_M,
            outer_curb_w_m: SIDEWALK_OUTER_CURB_W_M,
            surface_offset_m: 0.088,
            priority: 20,
            grade_flat_extra_m: 1.6,
            grade_outer_extra_m: 12.5,
        },
        RoadCorridorKind::MegaGrid => RoadCorridorProfile {
            carriageway_half_w_m: 3.5,
            shoulder_w_m: 0.0,
            inner_curb_w_m: SIDEWALK_INNER_CURB_W_M,
            sidewalk_w_m: SIDEWALK_BRICK_W_URBAN_M,
            outer_curb_w_m: SIDEWALK_OUTER_CURB_W_M,
            surface_offset_m: 0.092,
            priority: 22,
            grade_flat_extra_m: 1.6,
            grade_outer_extra_m: 12.5,
        },
        RoadCorridorKind::Collector => RoadCorridorProfile {
            carriageway_half_w_m: 4.2,
            shoulder_w_m: 0.0,
            inner_curb_w_m: SIDEWALK_INNER_CURB_W_M,
            sidewalk_w_m: SIDEWALK_BRICK_W_SUBURBAN_M,
            outer_curb_w_m: SIDEWALK_OUTER_CURB_W_M,
            surface_offset_m: 0.104,
            priority: 35,
            grade_flat_extra_m: 1.6,
            grade_outer_extra_m: 13.5,
        },
        RoadCorridorKind::Stem => RoadCorridorProfile {
            carriageway_half_w_m: 3.6,
            shoulder_w_m: 0.0,
            inner_curb_w_m: CURB_ONLY_W_M,
            sidewalk_w_m: 0.0,
            outer_curb_w_m: 0.0,
            surface_offset_m: 0.110,
            priority: 38,
            grade_flat_extra_m: 0.7,
            grade_outer_extra_m: 5.5,
        },
        RoadCorridorKind::Bulb => RoadCorridorProfile {
            carriageway_half_w_m: 0.0,
            shoulder_w_m: 0.0,
            inner_curb_w_m: CURB_ONLY_W_M,
            sidewalk_w_m: 0.0,
            outer_curb_w_m: 0.0,
            surface_offset_m: 0.116,
            priority: 42,
            grade_flat_extra_m: 0.8,
            grade_outer_extra_m: 5.5,
        },
        RoadCorridorKind::Turnaround => RoadCorridorProfile {
            carriageway_half_w_m: 0.0,
            shoulder_w_m: 0.0,
            inner_curb_w_m: CURB_ONLY_W_M,
            sidewalk_w_m: 0.0,
            outer_curb_w_m: 0.0,
            surface_offset_m: 0.126,
            priority: 62,
            grade_flat_extra_m: 1.0,
            grade_outer_extra_m: 7.5,
        },
    }
}

/// Indexed straight road corridor segment stored in [`RoadCorridorIndex`].
#[derive(Debug, Clone, Copy)]
pub struct CorridorSegment {
    pub a: [f32; 2],
    pub b: [f32; 2],
    /// Smoothed base elevation at `a` used for roadbed terrain grading (meters).
    pub y_a: f32,
    /// Smoothed base elevation at `b` used for roadbed terrain grading (meters).
    pub y_b: f32,
    pub kind: RoadCorridorKind,
    pub asphalt_half_w_m: f32,
    pub outer_half_w_m: f32,
    pub grade_flat_half_w_m: f32,
    pub grade_outer_half_w_m: f32,
    pub priority: u8,
    /// True when this segment crosses water, a river channel, or a bay bridge span (never grades seabed/rivers).
    pub skip_grading: bool,
    /// True for terrain-grading-only corridors (e.g. railbeds) excluded from all road clearance/query APIs.
    pub grade_only: bool,
}

/// Indexed circular turnaround bulb (cul-de-sac bulb or northern highway turnaround).
#[derive(Debug, Clone, Copy)]
pub struct CorridorDisc {
    pub x: f32,
    pub z: f32,
    pub y: f32,
    pub kind: RoadCorridorKind,
    pub asphalt_radius_m: f32,
    pub outer_radius_m: f32,
    pub grade_flat_radius_m: f32,
    pub grade_outer_radius_m: f32,
    pub priority: u8,
}

const CORRIDOR_CELL_M: f32 = 40.0;
const SEG_TAG_BIT: u32 = 1 << 31;

/// Compact CSR-packed uniform spatial hash over all island road corridors (`O(1)` lookup, zero per-query allocs).
#[derive(Debug, Clone)]
pub struct RoadCorridorIndex {
    cols: usize,
    rows: usize,
    segs: Vec<CorridorSegment>,
    discs: Vec<CorridorDisc>,
    cell_offsets: Vec<u32>,
    cell_items: Vec<u32>,
}

impl RoadCorridorIndex {
    /// Construct an empty index (used transiently during `IslandMap::new()` before base heights settle).
    pub fn empty() -> Self {
        let cols = (WORLD_W / CORRIDOR_CELL_M).ceil() as usize;
        let rows = (WORLD_D / CORRIDOR_CELL_M).ceil() as usize;
        Self {
            cols,
            rows,
            segs: Vec::new(),
            discs: Vec::new(),
            cell_offsets: vec![0; cols * rows + 1],
            cell_items: Vec::new(),
        }
    }

    /// Pack precomputed segments and discs into a flat CSR spatial hash grid.
    pub fn build(segs: Vec<CorridorSegment>, discs: Vec<CorridorDisc>) -> Self {
        let cols = (WORLD_W / CORRIDOR_CELL_M).ceil() as usize;
        let rows = (WORLD_D / CORRIDOR_CELL_M).ceil() as usize;
        let cell_count = cols * rows;
        let mut buckets: Vec<Vec<u32>> = vec![Vec::new(); cell_count];

        let cell_bounds = |min_x: f32, min_z: f32, max_x: f32, max_z: f32| {
            let c0 = (((min_x + WORLD_HALF_W) / CORRIDOR_CELL_M).floor() as isize)
                .clamp(0, cols as isize - 1) as usize;
            let c1 = (((max_x + WORLD_HALF_W) / CORRIDOR_CELL_M).floor() as isize)
                .clamp(0, cols as isize - 1) as usize;
            let r0 = (((min_z + WORLD_HALF_D) / CORRIDOR_CELL_M).floor() as isize)
                .clamp(0, rows as isize - 1) as usize;
            let r1 = (((max_z + WORLD_HALF_D) / CORRIDOR_CELL_M).floor() as isize)
                .clamp(0, rows as isize - 1) as usize;
            (c0, c1, r0, r1)
        };

        for (i, seg) in segs.iter().enumerate() {
            let pad = seg.grade_outer_half_w_m;
            let (c0, c1, r0, r1) = cell_bounds(
                seg.a[0].min(seg.b[0]) - pad,
                seg.a[1].min(seg.b[1]) - pad,
                seg.a[0].max(seg.b[0]) + pad,
                seg.a[1].max(seg.b[1]) + pad,
            );
            let entry = i as u32;
            for r in r0..=r1 {
                let row = r * cols;
                for c in c0..=c1 {
                    buckets[row + c].push(entry);
                }
            }
        }

        for (i, disc) in discs.iter().enumerate() {
            let r = disc.grade_outer_radius_m;
            let (c0, c1, r0, r1) = cell_bounds(disc.x - r, disc.z - r, disc.x + r, disc.z + r);
            let entry = (i as u32) | SEG_TAG_BIT;
            for row_i in r0..=r1 {
                let row = row_i * cols;
                for col_i in c0..=c1 {
                    buckets[row + col_i].push(entry);
                }
            }
        }

        let mut cell_offsets = Vec::with_capacity(cell_count + 1);
        let total_items: usize = buckets.iter().map(Vec::len).sum();
        let mut cell_items = Vec::with_capacity(total_items);
        let mut cursor = 0_u32;
        for bucket in buckets {
            cell_offsets.push(cursor);
            cursor += bucket.len() as u32;
            cell_items.extend_from_slice(&bucket);
        }
        cell_offsets.push(cursor);

        Self {
            cols,
            rows,
            segs,
            discs,
            cell_offsets,
            cell_items,
        }
    }

    /// All indexed road segments.
    #[inline]
    pub fn segments(&self) -> &[CorridorSegment] {
        &self.segs
    }

    /// All indexed circular bulbs/turnarounds.
    #[inline]
    pub fn discs(&self) -> &[CorridorDisc] {
        &self.discs
    }

    #[inline]
    fn cell_coords(&self, x: f32, z: f32) -> (usize, usize) {
        let c = (((x + WORLD_HALF_W) / CORRIDOR_CELL_M).floor() as isize)
            .clamp(0, self.cols as isize - 1) as usize;
        let r = (((z + WORLD_HALF_D) / CORRIDOR_CELL_M).floor() as isize)
            .clamp(0, self.rows as isize - 1) as usize;
        (c, r)
    }

    #[inline]
    fn cell_slice(&self, c: usize, r: usize) -> &[u32] {
        let idx = r * self.cols + c;
        let start = self.cell_offsets[idx] as usize;
        let end = self.cell_offsets[idx + 1] as usize;
        &self.cell_items[start..end]
    }

    /// Blend terrain elevation `base_h` smoothly onto any nearby gradable roadbed cross-sections.
    ///
    /// Returns `base_h` unchanged when `(x, z)` lies outside all gradable road embankment bands.
    /// Blending uses max-weight envelope over smoothstepped embankment weights and normalized
    /// elevation weighting so intersecting corridors merge cleanly without vertical steps.
    pub fn grade_terrain_height(&self, x: f32, z: f32, base_h: f32, blend_gate: f32) -> f32 {
        if blend_gate <= 0.001 || self.cell_items.is_empty() {
            return base_h;
        }
        let (c, r) = self.cell_coords(x, z);
        let items = self.cell_slice(c, r);
        if items.is_empty() {
            return base_h;
        }

        let mut road_max_w = 0.0_f32;
        let mut road_weighted_y = 0.0_f32;
        let mut road_sum_w = 0.0_f32;
        let mut road_flat_y_sum = 0.0_f32;
        let mut road_flat_w_sum = 0.0_f32;

        let mut rail_max_w = 0.0_f32;
        let mut rail_weighted_y = 0.0_f32;
        let mut rail_sum_w = 0.0_f32;
        let mut rail_flat_y_sum = 0.0_f32;
        let mut rail_flat_w_sum = 0.0_f32;

        let mut accumulate_road = |w: f32, target_y: f32, priority: u8| {
            if w >= 0.999 {
                let pw = 1.0 + priority as f32 * 0.015;
                road_flat_y_sum += target_y * pw;
                road_flat_w_sum += pw;
            }
            if w > 0.001 {
                let ew = w * w * w * w * (1.0 + priority as f32 * 0.015);
                road_weighted_y += target_y * ew;
                road_sum_w += ew;
                if w > road_max_w {
                    road_max_w = w;
                }
            }
        };

        let mut accumulate_rail = |w: f32, target_y: f32, priority: u8| {
            if w >= 0.999 {
                let pw = 1.0 + priority as f32 * 0.015;
                rail_flat_y_sum += target_y * pw;
                rail_flat_w_sum += pw;
            }
            if w > 0.001 {
                let ew = w * w * w * w * (1.0 + priority as f32 * 0.015);
                rail_weighted_y += target_y * ew;
                rail_sum_w += ew;
                if w > rail_max_w {
                    rail_max_w = w;
                }
            }
        };

        for &entry in items {
            if entry & SEG_TAG_BIT == 0 {
                let seg = &self.segs[entry as usize];
                if seg.skip_grading {
                    continue;
                }
                let outer = seg.grade_outer_half_w_m;
                let abx = seg.b[0] - seg.a[0];
                let abz = seg.b[1] - seg.a[1];
                let len_sq = abx * abx + abz * abz;
                let t = if len_sq < 1e-6 {
                    0.0
                } else {
                    (((x - seg.a[0]) * abx + (z - seg.a[1]) * abz) / len_sq).clamp(0.0, 1.0)
                };
                let dx = x - (seg.a[0] + abx * t);
                let dz = z - (seg.a[1] + abz * t);
                let d_sq = dx * dx + dz * dz;
                if d_sq >= outer * outer {
                    continue;
                }
                let d = d_sq.sqrt();
                let w = smoothstep(outer, seg.grade_flat_half_w_m, d);
                let ty = seg.y_a + (seg.y_b - seg.y_a) * t;
                if seg.grade_only {
                    accumulate_rail(w, ty, seg.priority);
                } else {
                    accumulate_road(w, ty, seg.priority);
                }
            } else {
                let disc = &self.discs[(entry & !SEG_TAG_BIT) as usize];
                let outer = disc.grade_outer_radius_m;
                let dx = x - disc.x;
                let dz = z - disc.z;
                let d_sq = dx * dx + dz * dz;
                if d_sq >= outer * outer {
                    continue;
                }
                let d = d_sq.sqrt();
                let w = smoothstep(outer, disc.grade_flat_radius_m, d);
                accumulate_road(w, disc.y, disc.priority);
            }
        }

        // Roads strictly dominate grade crossings; railbeds only grade terrain away from roads.
        if road_flat_w_sum > 0.0 {
            let target = road_flat_y_sum / road_flat_w_sum;
            return base_h + (target - base_h) * blend_gate;
        }
        let mut h = base_h;
        if rail_flat_w_sum > 0.0 || (rail_sum_w > 1e-6 && rail_max_w > 0.001) {
            let road_fade = 1.0 - smoothstep(0.05, 0.45, road_max_w);
            if road_fade > 0.001 {
                let (rail_target, rail_alpha) = if rail_flat_w_sum > 0.0 {
                    (rail_flat_y_sum / rail_flat_w_sum, 1.0)
                } else {
                    (rail_weighted_y / rail_sum_w, rail_max_w)
                };
                h += (rail_target - h) * (rail_alpha * road_fade * blend_gate);
            }
        }
        if road_sum_w <= 1e-6 || road_max_w <= 0.001 {
            return h;
        }
        let target = road_weighted_y / road_sum_w;
        h + (target - h) * (road_max_w * blend_gate)
    }

    /// Return signed clearance in meters from `(x, z)` to the nearest road **outer** edge
    /// (carriageway + shoulder + curb + brick sidewalk) within `CORRIDOR_CELL_M`-accelerated reach.
    ///
    /// Negative values indicate penetration inside the corridor. When no corridor lies within
    /// `search_pad_m` outside outer edges, returns `(f32::INFINITY, RoadCorridorKind::Highway)`.
    pub fn query_outer_clearance(&self, x: f32, z: f32, search_pad_m: f32) -> (f32, RoadCorridorKind) {
        self.query_clearance(x, z, search_pad_m, true)
    }

    /// Return signed clearance in meters from `(x, z)` to the nearest drivable **asphalt/gravel** edge.
    pub fn query_asphalt_clearance(&self, x: f32, z: f32, search_pad_m: f32) -> (f32, RoadCorridorKind) {
        self.query_clearance(x, z, search_pad_m, false)
    }

    fn query_clearance(
        &self,
        x: f32,
        z: f32,
        search_pad_m: f32,
        use_outer: bool,
    ) -> (f32, RoadCorridorKind) {
        let reach = (search_pad_m / CORRIDOR_CELL_M).ceil().max(0.0) as isize;
        let (cc, cr) = self.cell_coords(x, z);
        let c0 = (cc as isize - reach).clamp(0, self.cols as isize - 1) as usize;
        let c1 = (cc as isize + reach).clamp(0, self.cols as isize - 1) as usize;
        let r0 = (cr as isize - reach).clamp(0, self.rows as isize - 1) as usize;
        let r1 = (cr as isize + reach).clamp(0, self.rows as isize - 1) as usize;

        let mut best = f32::INFINITY;
        let mut best_kind = RoadCorridorKind::Highway;
        for r in r0..=r1 {
            for c in c0..=c1 {
                for &entry in self.cell_slice(c, r) {
                    if entry & SEG_TAG_BIT == 0 {
                        let seg = &self.segs[entry as usize];
                        if seg.grade_only {
                            continue;
                        }
                        let hw = if use_outer {
                            seg.outer_half_w_m
                        } else {
                            seg.asphalt_half_w_m
                        };
                        let d = segment_dist_sq(seg.a, seg.b, x, z).sqrt() - hw;
                        if d < best {
                            best = d;
                            best_kind = seg.kind;
                        }
                    } else {
                        let disc = &self.discs[(entry & !SEG_TAG_BIT) as usize];
                        let rad = if use_outer {
                            disc.outer_radius_m
                        } else {
                            disc.asphalt_radius_m
                        };
                        let d = (x - disc.x).hypot(z - disc.z) - rad;
                        if d < best {
                            best = d;
                            best_kind = disc.kind;
                        }
                    }
                }
            }
        }
        (best, best_kind)
    }

    /// Return `true` if `(x, z)` falls inside any drivable carriageway/shoulder or bulb asphalt
    /// of strictly higher overlap priority than `exclude_priority` (with optional edge inset).
    /// Useful for trimming curbs/sidewalks/stripes inside road intersections in O(1).
    pub fn inside_other_carriageway(
        &self,
        x: f32,
        z: f32,
        exclude_kind: RoadCorridorKind,
        inset_m: f32,
    ) -> bool {
        let (c, r) = self.cell_coords(x, z);
        for &entry in self.cell_slice(c, r) {
            if entry & SEG_TAG_BIT == 0 {
                let seg = &self.segs[entry as usize];
                if seg.grade_only || seg.kind == exclude_kind {
                    continue;
                }
                let lim = (seg.asphalt_half_w_m - inset_m).max(0.0);
                if segment_dist_sq(seg.a, seg.b, x, z) < lim * lim {
                    return true;
                }
            } else {
                let disc = &self.discs[(entry & !SEG_TAG_BIT) as usize];
                if disc.kind == exclude_kind {
                    continue;
                }
                let lim = (disc.asphalt_radius_m - inset_m).max(0.0);
                let dx = x - disc.x;
                let dz = z - disc.z;
                if dx * dx + dz * dz < lim * lim {
                    return true;
                }
            }
        }
        false
    }

    /// Visit every indexed segment or disc whose padded bbox overlaps the cell(s) covering `[min_x..=max_x, min_z..=max_z]`.
    pub fn for_each_in_rect(
        &self,
        min_x: f32,
        min_z: f32,
        max_x: f32,
        max_z: f32,
        mut on_seg: impl FnMut(&CorridorSegment),
        mut on_disc: impl FnMut(&CorridorDisc),
    ) {
        let (c0, r0) = self.cell_coords(min_x, min_z);
        let (c1, r1) = self.cell_coords(max_x, max_z);
        for r in r0..=r1 {
            for c in c0..=c1 {
                for &entry in self.cell_slice(c, r) {
                    if entry & SEG_TAG_BIT == 0 {
                        let seg = &self.segs[entry as usize];
                        if !seg.grade_only {
                            on_seg(seg);
                        }
                    } else {
                        on_disc(&self.discs[(entry & !SEG_TAG_BIT) as usize]);
                    }
                }
            }
        }
    }
}

/// Smooth longitudinal elevation samples along one open polyline in-place while leaving endpoints
/// reasonably anchored to terrain/pad heights (`passes` iterations of `[0.25, 0.5, 0.25]`).
pub fn smooth_polyline_elevations(ys: &mut [f32], passes: usize) {
    let n = ys.len();
    if n < 3 {
        return;
    }
    let mut tmp = vec![0.0_f32; n];
    for _ in 0..passes {
        tmp[0] = ys[0];
        tmp[n - 1] = ys[n - 1];
        for i in 1..(n - 1) {
            tmp[i] = ys[i - 1] * 0.25 + ys[i] * 0.5 + ys[i + 1] * 0.25;
        }
        ys.copy_from_slice(&tmp);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corridor_profiles_ordered_and_consistent() {
        let hwy = corridor_profile(RoadCorridorKind::Highway);
        assert!((hwy.asphalt_half_w_m() - 8.0).abs() < 1e-4);
        assert!((hwy.outer_half_w_m() - 8.0).abs() < 1e-4);
        assert!(hwy.sidewalk_center_offset_m().is_none());

        let urban = corridor_profile(RoadCorridorKind::UrbanGrid);
        assert!((urban.asphalt_half_w_m() - 3.3).abs() < 1e-4);
        assert!((urban.outer_half_w_m() - 5.31).abs() < 1e-4);
        assert!(urban.sidewalk_center_offset_m().unwrap() > urban.asphalt_half_w_m());

        let mega = corridor_profile(RoadCorridorKind::MegaGrid);
        assert!((mega.asphalt_half_w_m() - 3.5).abs() < 1e-4);
        assert!((mega.outer_half_w_m() - 5.51).abs() < 1e-4);
        assert!(mega.surface_offset_m > urban.surface_offset_m);

        let sec_u = corridor_profile(RoadCorridorKind::SecondaryUrban);
        assert!((sec_u.outer_half_w_m() - 5.91).abs() < 1e-4);

        let coll = corridor_profile(RoadCorridorKind::Collector);
        assert!((coll.outer_half_w_m() - 5.72).abs() < 1e-4);
        assert!(coll.surface_offset_m > mega.surface_offset_m);

        let stem = corridor_profile(RoadCorridorKind::Stem);
        assert!((stem.outer_half_w_m() - 4.02).abs() < 1e-4);
        assert!(stem.surface_offset_m > coll.surface_offset_m);

        let bulb = corridor_profile(RoadCorridorKind::Bulb);
        assert!(bulb.surface_offset_m > stem.surface_offset_m);
        assert!(hwy.surface_offset_m > bulb.surface_offset_m);
    }

    #[test]
    fn road_corridor_index_grades_flat_bench_and_skips_water_segments() {
        let p = corridor_profile(RoadCorridorKind::UrbanGrid);
        let segs = vec![
            CorridorSegment {
                a: [0.0, 0.0],
                b: [100.0, 0.0],
                y_a: 10.0,
                y_b: 14.0,
                kind: RoadCorridorKind::UrbanGrid,
                asphalt_half_w_m: p.asphalt_half_w_m(),
                outer_half_w_m: p.outer_half_w_m(),
                grade_flat_half_w_m: p.grade_flat_half_w_m(),
                grade_outer_half_w_m: p.grade_outer_half_w_m(),
                priority: p.priority,
                skip_grading: false,
                grade_only: false,
            },
            CorridorSegment {
                a: [200.0, 0.0],
                b: [260.0, 0.0],
                y_a: 10.0,
                y_b: 10.0,
                kind: RoadCorridorKind::Highway,
                asphalt_half_w_m: 8.0,
                outer_half_w_m: 8.0,
                grade_flat_half_w_m: 9.0,
                grade_outer_half_w_m: 18.0,
                priority: 60,
                skip_grading: true,
                grade_only: false,
            },
            CorridorSegment {
                a: [50.0, -40.0],
                b: [50.0, 40.0],
                y_a: 20.0,
                y_b: 20.0,
                kind: RoadCorridorKind::FrontierTrail,
                asphalt_half_w_m: 0.0,
                outer_half_w_m: 0.0,
                grade_flat_half_w_m: RAIL_GRADE_FLAT_HALF_W_M,
                grade_outer_half_w_m: RAIL_GRADE_OUTER_HALF_W_M,
                priority: RAIL_GRADE_PRIORITY,
                skip_grading: false,
                grade_only: true,
            },
        ];
        let index = RoadCorridorIndex::build(segs, Vec::new());

        // Inside flat bench at x=50 (target_y=12), road strictly dominates crossing grade_only railbed (y=20).
        let h_center = index.grade_terrain_height(50.0, 0.0, 15.0, 1.0);
        let h_edge = index.grade_terrain_height(50.0, 4.8, 9.0, 1.0);
        assert!((h_center - 12.0).abs() < 1e-4, "h_center={h_center}");
        assert!((h_edge - 12.0).abs() < 1e-4, "h_edge={h_edge}");

        // Open-country railbed away from road grades smoothly to its 20 m bench.
        let h_rail = index.grade_terrain_height(50.0, 35.0, 11.0, 1.0);
        assert!((h_rail - 20.0).abs() < 1e-4, "h_rail={h_rail}");

        // grade_only railbed is invisible to clearance, carriageway, and for_each_in_rect queries.
        let (clr_rail, _) = index.query_outer_clearance(50.0, 35.0, 20.0);
        assert!(clr_rail > 25.0, "grade_only rail leaked into outer clearance: {clr_rail}");
        assert!(!index.inside_other_carriageway(50.0, 35.0, RoadCorridorKind::UrbanGrid, 0.0));
        let mut visited_segs = 0usize;
        index.for_each_in_rect(48.0, 33.0, 52.0, 37.0, |_| visited_segs += 1, |_| {});
        assert_eq!(visited_segs, 0, "grade_only rail leaked into for_each_in_rect");

        // Outside embankment feather, original height is preserved untouched.
        let h_far = index.grade_terrain_height(80.0, 35.0, 19.5, 1.0);
        assert!((h_far - 19.5).abs() < 1e-6);

        // Skipped bridge/river segment never fills carved channel.
        let h_river = index.grade_terrain_height(230.0, 0.0, -1.5, 1.0);
        assert!((h_river - (-1.5)).abs() < 1e-6);

        let (clr_outer, k) = index.query_outer_clearance(50.0, 6.0, 4.0);
        assert_eq!(k, RoadCorridorKind::UrbanGrid);
        assert!((clr_outer - (6.0 - 5.31)).abs() < 1e-3);
    }
}
