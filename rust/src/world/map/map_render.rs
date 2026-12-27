//! Spatially accelerated vintage-atlas 2D master map renderer and smooth terrain shader blend/control map generator (Godot-free).
//!
//! `render_terrain_control_maps` outputs linear-filtered `RGBA8` maps for `terrain.gdshader`:
//! - `control_rgba`: `R`=rock/slope/elev, `G`=reserved `1.0`, `B`=river/beach SDF, `A`=smooth pave density
//! - `biome_weights_a_rgba`: smooth Gaussian-feathered `[Frontier, Rural, Rurban, Suburban]` weights
//! - `biome_weights_b_rgba`: smooth Gaussian-feathered `[PeriUrban, Urban, Megalopolis, land_factor]`
//! - `shore_weights_rgba`: smooth Gaussian-feathered `[Sand, Cliff, Basalt, Seawall]` weights
//!
//! `render_master_map_rgba` renders a pastel illustrated atlas matching the reference map, with
//! coastal bathymetry contour bands, inked shorelines, dashed district borders, cased road/rail
//! networks, cross-tie rail loops, Frontier pine stipple, Rural patchwork fields, Suburban house
//! lots, marina finger piers, and the 5-bastion Star Fort outline.

use crate::world::map::coastline::{
    ShoreKind, WORLD_D, WORLD_HALF_D, WORLD_HALF_W, WORLD_W, classify_shore_kind, fbm2, hash2i,
    lerp_rgb, segment_dist_sq, smoothstep, star_bastion_sdf,
};
use crate::world::map::hydrology::{StreamId, pond_organic_radius, stream_spec};
use crate::world::map::networks::{
    CulDeSacLot, NORTH_HIGHWAY_TURNAROUND_RADIUS_M, rotate_grid_xz,
};
use crate::world::map::road_spec::{
    MEGA_GRID_ANGLE_RAD, MEGA_GRID_PERIOD_M, MEGA_GRID_PHASE_M, RAIL_BALLAST_HALF_W_M,
    RoadCorridorKind, URBAN_GRID_ANGLE_RAD, URBAN_GRID_PERIOD_M, URBAN_GRID_PHASE_M,
    corridor_profile,
};
use crate::world::map::{BridgeSpec, District, IslandMap, RiverBridgeSpec};

const GRID_CELL_M: f32 = 80.0;
const HIGHWAY_HALF_WIDTH_M: f32 = corridor_profile(RoadCorridorKind::Highway).outer_half_w_m();
const URBAN_GRID_OUTER_HALF_W_M: f32 = corridor_profile(RoadCorridorKind::UrbanGrid).outer_half_w_m();
const MEGA_GRID_OUTER_HALF_W_M: f32 = corridor_profile(RoadCorridorKind::MegaGrid).outer_half_w_m();
const COLLECTOR_OUTER_HALF_W_M: f32 = corridor_profile(RoadCorridorKind::Collector).outer_half_w_m();
const STEM_OUTER_HALF_W_M: f32 = corridor_profile(RoadCorridorKind::Stem).outer_half_w_m();
const RAIL_HALF_WIDTH_M: f32 = RAIL_BALLAST_HALF_W_M + 0.65;
const URBAN_BLOCK_SETBACK_M: f32 = URBAN_GRID_OUTER_HALF_W_M + 3.0;
const MEGA_BLOCK_SETBACK_M: f32 = MEGA_GRID_OUTER_HALF_W_M + 2.8;
const RIVER_MAIN_HALF_WIDTH_M: f32 = stream_spec(StreamId::RiverMain).wetted_half_w_m;
const RIVER_BRANCH_HALF_WIDTH_M: f32 = stream_spec(StreamId::RiverBranchNorth).wetted_half_w_m;
const WATERFALL_HALF_WIDTH_M: f32 = stream_spec(StreamId::WaterfallWest).wetted_half_w_m;
const RIDGE_CASCADE_HALF_WIDTH_M: f32 = stream_spec(StreamId::RidgeCascade).wetted_half_w_m;
const LAND_BEACH_MASK_SPAN: f32 = 0.11;

// Normalized bathymetry depth contour thresholds (signed negative `land_mask` values).
const BATHY_SHALLOW_DEPTH: f32 = -0.018;
const BATHY_MID_DEPTH: f32 = -0.055;
const BATHY_OUTER_DEPTH: f32 = -0.105;
const BATHY_LINE_HALF_BAND: f32 = 0.0045;

// Vintage pastel cartographic palette (canonical owner reused by `hud.rs` legend & badges).
const COL_OCEAN_FOAM: [f32; 3] = [0.81, 0.90, 0.93];
const COL_OCEAN_SHALLOW: [f32; 3] = [0.73, 0.85, 0.90];
const COL_OCEAN_MID: [f32; 3] = [0.65, 0.79, 0.86];
const COL_OCEAN_DEEP: [f32; 3] = [0.56, 0.73, 0.82];
const COL_OCEAN_ABYSS: [f32; 3] = [0.49, 0.67, 0.77];
const COL_BATHY_INK: [f32; 3] = [0.40, 0.56, 0.65];
const COL_SHORE_INK: [f32; 3] = [0.27, 0.34, 0.36];
const COL_SAND_RIM: [f32; 3] = [0.91, 0.86, 0.71];
const COL_CLIFF_RIM: [f32; 3] = [0.63, 0.59, 0.52];
const COL_BASALT_RIM: [f32; 3] = [0.45, 0.46, 0.48];
const COL_PROMENADE: [f32; 3] = [0.87, 0.84, 0.78];

const COL_FRONTIER_LOW: [f32; 3] = [0.64, 0.73, 0.56];
const COL_FRONTIER_HIGH: [f32; 3] = [0.77, 0.81, 0.68];
const COL_FRONTIER_ROCK: [f32; 3] = [0.68, 0.65, 0.58];
const COL_FRONTIER_CONTOUR: [f32; 3] = [0.44, 0.53, 0.39];
const COL_FRONTIER_PLSS: [f32; 3] = [0.48, 0.56, 0.43];
const COL_PINE_DARK: [f32; 3] = [0.30, 0.41, 0.28];
const COL_PINE_LIGHT: [f32; 3] = [0.41, 0.54, 0.36];

const COL_RURAL_BUTTER: [f32; 3] = [0.92, 0.87, 0.59];
const COL_RURAL_STRAW: [f32; 3] = [0.88, 0.81, 0.52];
const COL_RURAL_SAGE: [f32; 3] = [0.76, 0.82, 0.57];
const COL_RURAL_WHEAT: [f32; 3] = [0.84, 0.83, 0.57];
const COL_RURAL_HEDGE: [f32; 3] = [0.56, 0.64, 0.40];
const COL_RURAL_FURROW: [f32; 3] = [0.75, 0.70, 0.44];

const COL_RURBAN_A: [f32; 3] = [0.76, 0.82, 0.62];
const COL_RURBAN_B: [f32; 3] = [0.85, 0.87, 0.69];
const COL_SUBURBAN_CREAM: [f32; 3] = [0.93, 0.89, 0.75];
const COL_SUBURBAN_LAWN: [f32; 3] = [0.84, 0.87, 0.69];
const COL_PERI_URBAN_PEACH: [f32; 3] = [0.89, 0.77, 0.66];
const COL_URBAN_SAND: [f32; 3] = [0.86, 0.70, 0.61];
const COL_URBAN_SIDEWALK: [f32; 3] = [0.91, 0.85, 0.78];
const COL_URBAN_BLOCK: [f32; 3] = [0.79, 0.61, 0.53];
const COL_MEGA_SLATE: [f32; 3] = [0.72, 0.75, 0.78];
const COL_MEGA_SIDEWALK: [f32; 3] = [0.82, 0.84, 0.86];
const COL_MEGA_BLOCK: [f32; 3] = [0.62, 0.65, 0.70];

const COL_BOUNDARY_RUST: [f32; 3] = [0.62, 0.34, 0.23];
const COL_RIVER_FILL: [f32; 3] = [0.54, 0.78, 0.90];
const COL_RIVER_BANK: [f32; 3] = [0.29, 0.50, 0.62];
const COL_WATERFALL_FOAM: [f32; 3] = [0.90, 0.96, 0.99];
const COL_GRID_LATLON: [f32; 3] = [0.26, 0.29, 0.31];

const COL_HWY_CASING: [f32; 3] = [0.43, 0.24, 0.10];
const COL_HWY_CORE: [f32; 3] = [0.95, 0.54, 0.18];
const COL_HWY_CENTER: [f32; 3] = [0.99, 0.78, 0.42];
const COL_ROAD_CASING: [f32; 3] = [0.48, 0.18, 0.16];
const COL_ROAD_CORE: [f32; 3] = [0.87, 0.37, 0.33];
const COL_TRAIL_DIRT: [f32; 3] = [0.24, 0.22, 0.20];
const COL_CULDESAC_CASING: [f32; 3] = [0.50, 0.20, 0.18];
const COL_CULDESAC_CORE: [f32; 3] = [0.91, 0.47, 0.41];
const COL_LOT_FILL: [f32; 3] = [0.88, 0.75, 0.61];
const COL_LOT_BORDER: [f32; 3] = [0.49, 0.39, 0.31];

const COL_RAIL_HALO: [f32; 3] = [0.94, 0.92, 0.86];
const COL_RAIL_INK: [f32; 3] = [0.46, 0.24, 0.66];
const COL_BRIDGE_YELLOW_CASING: [f32; 3] = [0.56, 0.42, 0.08];
const COL_BRIDGE_YELLOW: [f32; 3] = [0.96, 0.80, 0.24];
const COL_BRIDGE_TOWER_RED: [f32; 3] = [0.81, 0.23, 0.18];
const COL_PIER_WOOD: [f32; 3] = [0.76, 0.68, 0.56];
const COL_PIER_INK: [f32; 3] = [0.36, 0.32, 0.28];
const COL_FORT_FILL: [f32; 3] = [0.79, 0.76, 0.69];
const COL_FORT_INK: [f32; 3] = [0.35, 0.30, 0.25];

const SEG_KIND_RIVER: u8 = 0;
const SEG_KIND_HIGHWAY: u8 = 1;
const SEG_KIND_SECONDARY: u8 = 2;
const SEG_KIND_RAIL: u8 = 3;
const SEG_KIND_RIVER_MAIN: u8 = 4;

const CONTOUR_INTERVAL_M: f32 = 8.0;
const PLSS_GRID_M: f32 = 200.0;
const RURAL_FIELD_W_M: f32 = 128.0;
const RURAL_FIELD_H_M: f32 = 96.0;
const RURAL_FIELD_ANGLE_RAD: f32 = 0.46; // ~26.4 deg angled to align with Rural lanes
const PINE_CELL_M: f32 = 52.0;
const PINE_ROAD_CLEAR_M: f32 = 13.0;
const PINE_LANDMARK_CLEAR_MARGIN_M: f32 = 13.0;
const LOT_HALF_LEN_M: f32 = 6.2;
const LOT_HALF_WID_M: f32 = 4.6;

const STAR_FORT_CENTER_XZ: [f32; 2] = [1735.0, -10.0];
const STAR_FORT_OUTLINE_INNER_R_M: f32 = 44.0;
const STAR_FORT_OUTLINE_AMP_M: f32 = 18.0;
const STAR_FORT_BBOX_HALF_M: f32 = 95.0;

const MARINA_ANCHOR_XZ: [f32; 2] = [1005.0, 420.0];
const MARINA_SLIP_COUNT: usize = 4;
const MARINA_SLIP_SPACING_M: f32 = 46.0;
const MARINA_SLIP_LEN_M: f32 = 88.0;

const FOUNTAIN_SQUARE_XZ: [f32; 2] = [835.0, 285.0];
const OBS_DOME_XZ: [f32; 2] = [1550.0, -675.0];
const CARNIVAL_PIER_XZ: [f32; 2] = [1520.0, 285.0];
const SUBURBAN_PARK_CENTER_XZ: [f32; 2] = [235.0, -105.0];
const SUBURBAN_PARK_RADII_XZ_M: [f32; 2] = [115.0, 155.0];

const COL_PARK_GREEN: [f32; 3] = [0.76, 0.85, 0.65];
const COL_TREE_CANOPY_DARK: [f32; 3] = [0.39, 0.51, 0.34];
const COL_TREE_CANOPY_LIGHT: [f32; 3] = [0.51, 0.63, 0.43];
const COL_ROOF_TERRACOTTA: [f32; 3] = [0.76, 0.55, 0.42];
const COL_DOME_GLASS: [f32; 3] = [0.72, 0.85, 0.90];
const COL_DOME_FRAME: [f32; 3] = [0.36, 0.46, 0.52];
const COL_PLAZA_BLUE: [f32; 3] = [0.76, 0.88, 0.93];
const COL_FERRIS_INK: [f32; 3] = [0.42, 0.31, 0.24];

const RAIL_TIE_STEP_PX: f32 = 5.5;
const RAIL_TIE_HALF_LEN_PX: f32 = 2.6;
const TRAIL_DASH_PX: f32 = 3.8;
const TRAIL_GAP_PX: f32 = 3.0;
const CROSS_BAY_DASH_PX: f32 = 4.5;
const CROSS_BAY_GAP_PX: f32 = 3.5;

/// Canonical vintage pastel atlas tint RGB (`0..1`) for each district zone.
/// Shared by the 2D master map renderer and `[M]` overlay legend/callout badges.
pub fn atlas_district_color(district: District) -> [f32; 3] {
    match district {
        District::Ocean => COL_OCEAN_MID,
        District::Frontier => COL_FRONTIER_LOW,
        District::Rural => COL_RURAL_BUTTER,
        District::Rurban => [0.79, 0.84, 0.64],
        District::Suburban => COL_SUBURBAN_CREAM,
        District::PeriUrban => COL_PERI_URBAN_PEACH,
        District::Urban => COL_URBAN_SAND,
        District::Megalopolis => COL_MEGA_SLATE,
    }
}

struct SegEntry {
    a: [f32; 2],
    b: [f32; 2],
    half_w: f32,
    kind: u8, // 0=river, 1=hwy, 2=sec/culdesac/grid, 3=rail, 4=river_main
}

/// Uniform spatial grid accelerating exact distance queries during texture baking (`O(1)` per pixel).
struct PolylineGrid {
    cols: usize,
    rows: usize,
    segs: Vec<SegEntry>,
    cells: Vec<Vec<u32>>,
}

impl PolylineGrid {
    fn from_map(map: &IslandMap) -> Self {
        let cols = (WORLD_W / GRID_CELL_M).ceil() as usize;
        let rows = (WORLD_D / GRID_CELL_M).ceil() as usize;
        let mut grid = Self {
            cols,
            rows,
            segs: Vec::with_capacity(1024),
            cells: vec![Vec::new(); cols * rows],
        };

        // Rivers (expand pad by 2.5-2.8x half-width so SDF spans 0..1 smoothly).
        grid.insert_polyline(&map.river_main, false, RIVER_MAIN_HALF_WIDTH_M, SEG_KIND_RIVER_MAIN, 2.5);
        grid.insert_polyline(&map.river_branch_n, false, RIVER_BRANCH_HALF_WIDTH_M, SEG_KIND_RIVER, 2.8);
        grid.insert_polyline(&map.river_branch_s, false, RIVER_BRANCH_HALF_WIDTH_M, SEG_KIND_RIVER, 2.8);
        grid.insert_polyline(&map.waterfall_west, false, WATERFALL_HALF_WIDTH_M, SEG_KIND_RIVER, 2.8);
        grid.insert_polyline(&map.waterfall_east, false, WATERFALL_HALF_WIDTH_M, SEG_KIND_RIVER, 2.8);
        grid.insert_polyline(&map.ridge_cascade, false, RIDGE_CASCADE_HALF_WIDTH_M, SEG_KIND_RIVER, 2.8);

        // Roads, angled city grids, cul-de-sacs, and rails using canonical corridor outer half-widths.
        grid.insert_polyline(&map.highway, false, HIGHWAY_HALF_WIDTH_M, SEG_KIND_HIGHWAY, 2.2);
        for (idx, road) in map.secondary_roads.iter().enumerate() {
            let hw = corridor_profile(map.secondary_road_kind(idx)).outer_half_w_m();
            grid.insert_polyline(road, false, hw, SEG_KIND_SECONDARY, 2.2);
        }
        for road in &map.urban_grid_roads {
            grid.insert_polyline(road, false, URBAN_GRID_OUTER_HALF_W_M, SEG_KIND_SECONDARY, 2.2);
        }
        for road in &map.mega_grid_roads {
            grid.insert_polyline(road, false, MEGA_GRID_OUTER_HALF_W_M, SEG_KIND_SECONDARY, 2.2);
        }
        for c in &map.culdesac_collectors {
            grid.insert_polyline(c, false, COLLECTOR_OUTER_HALF_W_M, SEG_KIND_SECONDARY, 2.2);
        }
        for s in &map.culdesac_stems {
            grid.insert_polyline(s, false, STEM_OUTER_HALF_W_M, SEG_KIND_SECONDARY, 2.2);
        }
        grid.insert_polyline(&map.rail_main, true, RAIL_HALF_WIDTH_M, SEG_KIND_RAIL, 2.5);
        grid.insert_polyline(&map.rail_mega, true, RAIL_HALF_WIDTH_M, SEG_KIND_RAIL, 2.5);
        grid.insert_polyline(&map.rail_cross_bay_link, false, RAIL_HALF_WIDTH_M, SEG_KIND_RAIL, 2.5);
        grid
    }

    fn insert_polyline(&mut self, pts: &[[f32; 2]], closed: bool, half_w: f32, kind: u8, pad_mult: f32) {
        if pts.len() < 2 {
            return;
        }
        let pad = half_w * pad_mult;
        let count = if closed { pts.len() } else { pts.len() - 1 };
        for i in 0..count {
            let a = pts[i];
            let b = pts[(i + 1) % pts.len()];
            let idx = self.segs.len() as u32;
            self.segs.push(SegEntry { a, b, half_w, kind });

            let min_x = a[0].min(b[0]) - pad;
            let max_x = a[0].max(b[0]) + pad;
            let min_z = a[1].min(b[1]) - pad;
            let max_z = a[1].max(b[1]) + pad;
            let c0 = (((min_x + WORLD_HALF_W) / GRID_CELL_M).floor() as isize)
                .clamp(0, self.cols as isize - 1) as usize;
            let c1 = (((max_x + WORLD_HALF_W) / GRID_CELL_M).floor() as isize)
                .clamp(0, self.cols as isize - 1) as usize;
            let r0 = (((min_z + WORLD_HALF_D) / GRID_CELL_M).floor() as isize)
                .clamp(0, self.rows as isize - 1) as usize;
            let r1 = (((max_z + WORLD_HALF_D) / GRID_CELL_M).floor() as isize)
                .clamp(0, self.rows as isize - 1) as usize;
            for r in r0..=r1 {
                let row = r * self.cols;
                for c in c0..=c1 {
                    self.cells[row + c].push(idx);
                }
            }
        }
    }

    fn cell_slice(&self, x: f32, z: f32) -> &[u32] {
        let c = (((x + WORLD_HALF_W) / GRID_CELL_M).floor() as isize)
            .clamp(0, self.cols as isize - 1) as usize;
        let r = (((z + WORLD_HALF_D) / GRID_CELL_M).floor() as isize)
            .clamp(0, self.rows as isize - 1) as usize;
        &self.cells[r * self.cols + c]
    }
}

/// Spatially bucketed Suburban house lots keyed into uniform world grid cells.
struct SuburbanLotGrid<'a> {
    cols: usize,
    rows: usize,
    lots: &'a [CulDeSacLot],
    cells: Vec<Vec<usize>>,
}

impl<'a> SuburbanLotGrid<'a> {
    fn from_lots(lots: &'a [CulDeSacLot]) -> Self {
        let cols = (WORLD_W / GRID_CELL_M).ceil() as usize;
        let rows = (WORLD_D / GRID_CELL_M).ceil() as usize;
        let mut cells = vec![Vec::new(); cols * rows];
        for (idx, lot) in lots.iter().enumerate() {
            let c = (((lot.x + WORLD_HALF_W) / GRID_CELL_M).floor() as isize)
                .clamp(0, cols as isize - 1) as usize;
            let r = (((lot.z + WORLD_HALF_D) / GRID_CELL_M).floor() as isize)
                .clamp(0, rows as isize - 1) as usize;
            cells[r * cols + c].push(idx);
        }
        Self { cols, rows, lots, cells }
    }

    fn draw_all(&self, canvas: &mut AtlasCanvas) {
        for r in 0..self.rows {
            let row = r * self.cols;
            for c in 0..self.cols {
                for &idx in &self.cells[row + c] {
                    let lot = self.lots[idx];
                    let (cx, cy) = canvas.world_to_px(lot.x, lot.z);
                    let hl = LOT_HALF_LEN_M * canvas.px_per_m_x;
                    let hw = LOT_HALF_WID_M * canvas.px_per_m_z;
                    canvas.draw_rotated_rect(
                        cx,
                        cy,
                        hl,
                        hw,
                        lot.yaw_rad,
                        COL_ROOF_TERRACOTTA,
                        COL_LOT_BORDER,
                    );
                }
            }
        }
    }
}

/// Sample nearest `(river_dist, river_half_w, is_waterfall)` using the spatial grid.
fn query_river_info(grid: &PolylineGrid, x: f32, z: f32) -> (f32, f32, bool) {
    let mut best_sq = f32::MAX;
    let mut best_w = RIVER_MAIN_HALF_WIDTH_M;
    let mut is_fall = false;
    for &idx in grid.cell_slice(x, z) {
        let seg = &grid.segs[idx as usize];
        if seg.kind == SEG_KIND_RIVER || seg.kind == SEG_KIND_RIVER_MAIN {
            let d_sq = segment_dist_sq(seg.a, seg.b, x, z);
            if d_sq < best_sq {
                best_sq = d_sq;
                best_w = seg.half_w;
                is_fall = seg.kind == SEG_KIND_RIVER && seg.half_w <= WATERFALL_HALF_WIDTH_M + 0.1;
            }
        }
    }
    (best_sq.sqrt(), best_w, is_fall)
}

/// Return true if `(x, z)` lies within `margin_m` of any indexed road, grid street, rail, or river.
fn is_near_network_feature(grid: &PolylineGrid, x: f32, z: f32, margin_m: f32) -> bool {
    for &idx in grid.cell_slice(x, z) {
        let seg = &grid.segs[idx as usize];
        let lim = seg.half_w + margin_m;
        if segment_dist_sq(seg.a, seg.b, x, z) < lim * lim {
            return true;
        }
    }
    false
}

/// Linear RGB floating-point canvas backing layered vector rasterization over the atlas map.
struct AtlasCanvas {
    width: u32,
    height: u32,
    px_per_m_x: f32,
    px_per_m_z: f32,
    pixels: Vec<[f32; 3]>,
}

impl AtlasCanvas {
    fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            px_per_m_x: width as f32 / WORLD_W,
            px_per_m_z: height as f32 / WORLD_D,
            pixels: vec![COL_OCEAN_DEEP; (width * height) as usize],
        }
    }

    #[inline]
    fn world_to_px(&self, x: f32, z: f32) -> (f32, f32) {
        (
            (x + WORLD_HALF_W) * self.px_per_m_x,
            (z + WORLD_HALF_D) * self.px_per_m_z,
        )
    }

    #[inline]
    fn set_px(&mut self, px: u32, py: u32, col: [f32; 3]) {
        self.pixels[(py * self.width + px) as usize] = col;
    }

    #[inline]
    fn blend_px(&mut self, px: i32, py: i32, col: [f32; 3], alpha: f32) {
        if alpha <= 0.001 || px < 0 || py < 0 || px >= self.width as i32 || py >= self.height as i32 {
            return;
        }
        let idx = (py as u32 * self.width + px as u32) as usize;
        self.pixels[idx] = lerp_rgb(self.pixels[idx], col, alpha.clamp(0.0, 1.0));
    }

    fn draw_disc(&mut self, cx: f32, cy: f32, r_px: f32, col: [f32; 3], alpha: f32) {
        let pad = r_px + 1.0;
        let x0 = (cx - pad).floor() as i32;
        let x1 = (cx + pad).ceil() as i32;
        let y0 = (cy - pad).floor() as i32;
        let y1 = (cy + pad).ceil() as i32;
        for py in y0..=y1 {
            let dy = (py as f32 + 0.5) - cy;
            for px in x0..=x1 {
                let dx = (px as f32 + 0.5) - cx;
                let d = dx.hypot(dy);
                let cov = smoothstep(r_px + 0.65, r_px - 0.55, d);
                self.blend_px(px, py, col, cov * alpha);
            }
        }
    }

    fn draw_line_aa(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, hw_px: f32, col: [f32; 3], alpha: f32) {
        let pad = hw_px + 1.2;
        let min_x = x0.min(x1) - pad;
        let max_x = x0.max(x1) + pad;
        let min_y = y0.min(y1) - pad;
        let max_y = y0.max(y1) + pad;
        let ix0 = (min_x.floor() as i32).max(0);
        let ix1 = (max_x.ceil() as i32).min(self.width as i32 - 1);
        let iy0 = (min_y.floor() as i32).max(0);
        let iy1 = (max_y.ceil() as i32).min(self.height as i32 - 1);
        let a = [x0, y0];
        let b = [x1, y1];
        for py in iy0..=iy1 {
            let fy = py as f32 + 0.5;
            for px in ix0..=ix1 {
                let fx = px as f32 + 0.5;
                let d = segment_dist_sq(a, b, fx, fy).sqrt();
                let cov = smoothstep(hw_px + 0.65, hw_px - 0.45, d);
                self.blend_px(px, py, col, cov * alpha);
            }
        }
    }

    fn draw_polyline_pass(&mut self, pts: &[[f32; 2]], closed: bool, hw_px: f32, col: [f32; 3], alpha: f32) {
        if pts.len() < 2 {
            return;
        }
        let count = if closed { pts.len() } else { pts.len() - 1 };
        for i in 0..count {
            let (x0, y0) = self.world_to_px(pts[i][0], pts[i][1]);
            let next = pts[(i + 1) % pts.len()];
            let (x1, y1) = self.world_to_px(next[0], next[1]);
            self.draw_line_aa(x0, y0, x1, y1, hw_px, col, alpha);
        }
    }

    fn draw_cased_polyline(
        &mut self,
        pts: &[[f32; 2]],
        closed: bool,
        outer_hw_px: f32,
        outer_col: [f32; 3],
        inner_hw_px: f32,
        inner_col: [f32; 3],
    ) {
        self.draw_polyline_pass(pts, closed, outer_hw_px, outer_col, 0.94);
        self.draw_polyline_pass(pts, closed, inner_hw_px, inner_col, 1.0);
    }

    fn draw_dashed_polyline(
        &mut self,
        pts: &[[f32; 2]],
        closed: bool,
        hw_px: f32,
        dash_px: f32,
        gap_px: f32,
        col: [f32; 3],
        alpha: f32,
    ) {
        if pts.len() < 2 {
            return;
        }
        let dash = dash_px.max(0.25);
        let gap = gap_px.max(0.25);
        let mut in_dash = true;
        let mut rem = dash;
        let count = if closed { pts.len() } else { pts.len() - 1 };
        for i in 0..count {
            let (x0, y0) = self.world_to_px(pts[i][0], pts[i][1]);
            let next = pts[(i + 1) % pts.len()];
            let (x1, y1) = self.world_to_px(next[0], next[1]);
            let seg_len = (x1 - x0).hypot(y1 - y0);
            if seg_len < 0.05 {
                continue;
            }
            let ux = (x1 - x0) / seg_len;
            let uy = (y1 - y0) / seg_len;
            let mut local = 0.0_f32;
            while local < seg_len {
                let take = rem.min(seg_len - local);
                let step_end = (local + take).min(seg_len);
                if step_end <= local {
                    break;
                }
                if in_dash {
                    self.draw_line_aa(
                        x0 + ux * local,
                        y0 + uy * local,
                        x0 + ux * step_end,
                        y0 + uy * step_end,
                        hw_px,
                        col,
                        alpha,
                    );
                }
                local = step_end;
                rem -= take;
                if rem <= 1e-4 {
                    in_dash = !in_dash;
                    rem = if in_dash { dash } else { gap };
                }
            }
        }
    }

    fn draw_rail_loop(&mut self, pts: &[[f32; 2]]) {
        if pts.len() < 2 {
            return;
        }
        // Subtle parchment backing halo keeps rail ties readable over dark city blocks.
        self.draw_polyline_pass(pts, true, 1.85, COL_RAIL_HALO, 0.55);
        self.draw_polyline_pass(pts, true, 0.72, COL_RAIL_INK, 0.96);

        let mut next_tie = 0.0_f32;
        let mut s = 0.0_f32;
        for i in 0..pts.len() {
            let (x0, y0) = self.world_to_px(pts[i][0], pts[i][1]);
            let next = pts[(i + 1) % pts.len()];
            let (x1, y1) = self.world_to_px(next[0], next[1]);
            let seg_len = (x1 - x0).hypot(y1 - y0);
            if seg_len < 0.05 {
                continue;
            }
            let ux = (x1 - x0) / seg_len;
            let uy = (y1 - y0) / seg_len;
            let nx = -uy;
            let ny = ux;
            while next_tie < s + seg_len {
                let d = next_tie - s;
                let tx = x0 + ux * d;
                let ty = y0 + uy * d;
                self.draw_line_aa(
                    tx - nx * RAIL_TIE_HALF_LEN_PX,
                    ty - ny * RAIL_TIE_HALF_LEN_PX,
                    tx + nx * RAIL_TIE_HALF_LEN_PX,
                    ty + ny * RAIL_TIE_HALF_LEN_PX,
                    0.50,
                    COL_RAIL_INK,
                    0.92,
                );
                next_tie += RAIL_TIE_STEP_PX;
            }
            s += seg_len;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_rotated_rect(
        &mut self,
        cx: f32,
        cy: f32,
        half_l: f32,
        half_w: f32,
        yaw_rad: f32,
        fill: [f32; 3],
        border: [f32; 3],
    ) {
        let bound = half_l.hypot(half_w) + 1.2;
        let ix0 = ((cx - bound).floor() as i32).max(0);
        let ix1 = ((cx + bound).ceil() as i32).min(self.width as i32 - 1);
        let iy0 = ((cy - bound).floor() as i32).max(0);
        let iy1 = ((cy + bound).ceil() as i32).min(self.height as i32 - 1);
        let (sa, ca) = yaw_rad.sin_cos();
        for py in iy0..=iy1 {
            let dy = (py as f32 + 0.5) - cy;
            for px in ix0..=ix1 {
                let dx = (px as f32 + 0.5) - cx;
                let u = dx * sa + dy * ca;
                let v = dx * ca - dy * sa;
                let ex = u.abs() - half_l;
                let ez = v.abs() - half_w;
                let sdf = ex.max(ez);
                if sdf < 0.75 {
                    let cov = smoothstep(0.65, -0.35, sdf);
                    let col = if sdf > -0.85 { border } else { fill };
                    self.blend_px(px, py, col, cov * 0.94);
                }
            }
        }
    }

    fn draw_pine_stipple(&mut self, cx: f32, cy: f32, scale: f32) {
        // Two-tier vintage conifer triangle silhouette + tiny shadow base.
        self.draw_disc(cx + 0.35, cy + 1.4 * scale, 1.3 * scale, COL_PINE_DARK, 0.32);
        let r0 = (cy - 2.4 * scale).floor() as i32;
        let r1 = (cy + 1.4 * scale).ceil() as i32;
        for py in r0..=r1 {
            let dy = (py as f32 + 0.5) - (cy - 2.2 * scale);
            let h = 3.4 * scale;
            if dy < 0.0 || dy > h {
                continue;
            }
            let t = dy / h;
            let hw = (0.35 + t * 1.95) * scale;
            let x0 = (cx - hw).floor() as i32;
            let x1 = (cx + hw).ceil() as i32;
            for px in x0..=x1 {
                let dx = (px as f32 + 0.5) - cx;
                if dx.abs() <= hw {
                    let col = if dx < 0.15 { COL_PINE_LIGHT } else { COL_PINE_DARK };
                    self.blend_px(px, py, col, 0.80);
                }
            }
        }
    }

    fn draw_bridge(&mut self, b: &BridgeSpec) {
        let (x0, y0) = self.world_to_px(b.start[0], b.start[1]);
        let (x1, y1) = self.world_to_px(b.end[0], b.end[1]);
        let hw = (b.half_width * self.px_per_m_x * 0.55).max(1.55);
        if b.has_suspension_towers {
            self.draw_line_aa(x0, y0, x1, y1, hw + 0.85, COL_BRIDGE_YELLOW_CASING, 0.95);
            self.draw_line_aa(x0, y0, x1, y1, hw, COL_BRIDGE_YELLOW, 1.0);
            // Red suspension cables and H-frame tower markers at 28% and 72% span.
            let dx = x1 - x0;
            let dy = y1 - y0;
            let len = dx.hypot(dy).max(1.0);
            let nx = -dy / len;
            let ny = dx / len;
            for side in [-1.0_f32, 1.0_f32] {
                let ox = nx * side * (hw + 0.35);
                let oy = ny * side * (hw + 0.35);
                self.draw_line_aa(x0 + ox, y0 + oy, x1 + ox, y1 + oy, 0.45, COL_BRIDGE_TOWER_RED, 0.88);
            }
            for t in [0.28_f32, 0.72_f32] {
                let tx = x0 + dx * t;
                let ty = y0 + dy * t;
                let span = hw + 2.2;
                self.draw_line_aa(
                    tx - nx * span,
                    ty - ny * span,
                    tx + nx * span,
                    ty + ny * span,
                    1.05,
                    COL_BRIDGE_TOWER_RED,
                    0.98,
                );
                for side in [-1.0_f32, 1.0_f32] {
                    self.draw_disc(
                        tx + nx * side * (hw + 1.4),
                        ty + ny * side * (hw + 1.4),
                        1.4,
                        COL_BRIDGE_TOWER_RED,
                        1.0,
                    );
                }
            }
        } else {
            self.draw_line_aa(x0, y0, x1, y1, hw + 0.8, COL_BRIDGE_YELLOW_CASING, 0.94);
            self.draw_line_aa(x0, y0, x1, y1, hw, COL_BRIDGE_YELLOW, 1.0);
        }
    }

    fn draw_river_bridge(&mut self, rb: &RiverBridgeSpec) {
        let (x0, y0) = self.world_to_px(rb.start[0], rb.start[1]);
        let (x1, y1) = self.world_to_px(rb.end[0], rb.end[1]);
        let hw = (rb.half_width * self.px_per_m_x * 0.62).max(1.35);
        self.draw_line_aa(x0, y0, x1, y1, hw + 0.75, COL_BRIDGE_YELLOW_CASING, 0.96);
        self.draw_line_aa(x0, y0, x1, y1, hw, COL_BRIDGE_YELLOW, 1.0);
    }

    fn into_rgba8(self) -> Vec<u8> {
        let mut rgba = Vec::with_capacity(self.pixels.len() * 4);
        for c in self.pixels {
            rgba.push((c[0].clamp(0.0, 1.0) * 255.0) as u8);
            rgba.push((c[1].clamp(0.0, 1.0) * 255.0) as u8);
            rgba.push((c[2].clamp(0.0, 1.0) * 255.0) as u8);
            rgba.push(255);
        }
        rgba
    }
}

const BIOME_BLEND_RADIUS_M: f32 = 22.0;
const SHORE_BLEND_RADIUS_M: f32 = 16.0;
const LAND_DILATE_RADIUS_M: f32 = 45.0;
const LAND_FACTOR_MIN_MASK: f32 = -0.14;
const LAND_FACTOR_MAX_MASK: f32 = 0.08;
const LAND_DISTRICT_COUNT: usize = 7;
const SHORE_KIND_COUNT: usize = 4;

const LAND_DISTRICT_PAVE_WEIGHTS: [f32; LAND_DISTRICT_COUNT] = [
    0.0,  // Frontier
    0.0,  // Rural
    0.18, // Rurban
    0.42, // Suburban
    0.72, // PeriUrban
    0.90, // Urban
    1.0,  // Megalopolis
];

/// Smooth linear-filtered `RGBA8` control and transition weight maps consumed by `terrain.gdshader`.
#[derive(Debug, Clone)]
pub struct TerrainControlMaps {
    /// `R` = rock/slope/elevation, `G` = `255` (clean road channel), `B` = river/beach SDF, `A` = smooth pave mask.
    pub control_rgba: Vec<u8>,
    /// Smoothly feathered `[Frontier, Rural, Rurban, Suburban]` biome weights.
    pub biome_weights_a_rgba: Vec<u8>,
    /// Smoothly feathered `[PeriUrban, Urban, Megalopolis, coastal_land_factor]` weights.
    pub biome_weights_b_rgba: Vec<u8>,
    /// Smoothly feathered `[Sand, Cliff, Basalt, Seawall]` shoreline geology weights.
    pub shore_weights_rgba: Vec<u8>,
}

fn box_blur_1d_horiz(src: &[f32], dst: &mut [f32], w: usize, h: usize, radius: usize) {
    if radius == 0 || w == 0 {
        dst.copy_from_slice(src);
        return;
    }
    let inv_win = 1.0 / (2 * radius + 1) as f32;
    for y in 0..h {
        let row = y * w;
        let first = src[row];
        let mut sum = first * (radius as f32 + 1.0);
        for dx in 1..=radius {
            sum += src[row + dx.min(w - 1)];
        }
        dst[row] = sum * inv_win;
        for x in 1..w {
            let add_x = (x + radius).min(w - 1);
            let sub_x = x.saturating_sub(radius + 1);
            sum += src[row + add_x] - src[row + sub_x];
            dst[row + x] = sum * inv_win;
        }
    }
}

fn box_blur_1d_vert(src: &[f32], dst: &mut [f32], w: usize, h: usize, radius: usize) {
    if radius == 0 || h == 0 {
        dst.copy_from_slice(src);
        return;
    }
    let inv_win = 1.0 / (2 * radius + 1) as f32;
    for x in 0..w {
        let first = src[x];
        let mut sum = first * (radius as f32 + 1.0);
        for dy in 1..=radius {
            sum += src[dy.min(h - 1) * w + x];
        }
        dst[x] = sum * inv_win;
        for y in 1..h {
            let add_y = (y + radius).min(h - 1);
            let sub_y = y.saturating_sub(radius + 1);
            sum += src[add_y * w + x] - src[sub_y * w + x];
            dst[y * w + x] = sum * inv_win;
        }
    }
}

/// Three-pass O(W*H) separable box blur approximating an isotropic Gaussian filter.
fn gaussian_blur_channel(buf: &mut [f32], scratch: &mut [f32], w: usize, h: usize, radius: usize) {
    if radius == 0 {
        return;
    }
    for _ in 0..3 {
        box_blur_1d_horiz(buf, scratch, w, h, radius);
        box_blur_1d_vert(scratch, buf, w, h, radius);
    }
}

/// Dilate land district IDs (`0..7`, `u8::MAX` = ocean) into shallow coastal pixels via multi-source BFS
/// so coastal beaches/slopes inherit their adjacent land biome cleanly without crossing the bay channel.
fn dilate_land_districts(land_ids: &mut [u8], w: usize, h: usize, max_steps: usize) {
    if max_steps == 0 || w == 0 || h == 0 {
        return;
    }
    let mut dist = vec![u16::MAX; land_ids.len()];
    let mut queue = std::collections::VecDeque::new();
    for (idx, &id) in land_ids.iter().enumerate() {
        if id != u8::MAX {
            dist[idx] = 0;
            queue.push_back(idx);
        }
    }
    let max_d = max_steps.min(u16::MAX as usize - 1) as u16;
    while let Some(idx) = queue.pop_front() {
        let d = dist[idx];
        if d >= max_d {
            continue;
        }
        let x = idx % w;
        let y = idx / w;
        let id = land_ids[idx];
        let next_d = d + 1;
        let neighbors = [
            (x > 0).then(|| idx - 1),
            (x + 1 < w).then(|| idx + 1),
            (y > 0).then(|| idx - w),
            (y + 1 < h).then(|| idx + w),
        ];
        for n_opt in neighbors {
            if let Some(n_idx) = n_opt
                && dist[n_idx] > next_d
            {
                dist[n_idx] = next_d;
                land_ids[n_idx] = id;
                queue.push_back(n_idx);
            }
        }
    }
}

/// Render smooth linear-filtered `RGBA8` terrain control, biome transition, and shoreline weight maps.
///
/// Roads, cul-de-sacs, and rails are never baked into `control_rgba` channel G (`255`) so terrain
/// stays clean beneath 3D ribbon geometry.
pub fn render_terrain_control_maps(map: &IslandMap, width: u32, height: u32) -> TerrainControlMaps {
    let w = width as usize;
    let h_px = height as usize;
    let px_count = w * h_px;
    let grid = PolylineGrid::from_map(map);

    let mut rock_buf = vec![0.0_f32; px_count];
    let mut water_sdf_buf = vec![0.0_f32; px_count];
    let mut land_factor_buf = vec![0.0_f32; px_count];
    let mut land_ids = vec![u8::MAX; px_count];
    let mut shore_channels = vec![vec![0.0_f32; px_count]; SHORE_KIND_COUNT];

    for py in 0..h_px {
        let v = (py as f32 + 0.5) / height as f32;
        let z = -WORLD_HALF_D + v * WORLD_D;
        let row = py * w;
        for px in 0..w {
            let u = (px as f32 + 0.5) / width as f32;
            let x = -WORLD_HALF_W + u * WORLD_W;
            let idx = row + px;

            let mask = map.land_mask(x, z);
            let h = map.height(x, z);
            let n = map.normal(x, z);
            let slope = (1.0 - n[1].clamp(0.0, 1.0)).clamp(0.0, 1.0);
            let elev_rock = ((h - 68.0) / 34.0).clamp(0.0, 1.0);
            let slope_rock = ((slope - 0.14) / 0.24).clamp(0.0, 1.0);
            rock_buf[idx] = slope_rock.max(elev_rock);

            let district = map.district_at(x, z);
            if district != District::Ocean {
                land_ids[idx] = (district as u8).saturating_sub(1);
            }
            let shore_idx = (classify_shore_kind(x, z, district, slope) as usize).min(SHORE_KIND_COUNT - 1);
            shore_channels[shore_idx][idx] = 1.0;

            let (river_d, river_w, _) = query_river_info(&grid, x, z);
            let river_norm = (river_d / (river_w.max(1.0) * 2.0)).clamp(0.0, 1.0);
            let beach_norm = (mask / LAND_BEACH_MASK_SPAN).clamp(0.0, 1.0);
            let mut water_norm = river_norm.min(beach_norm);
            for p in &map.ponds {
                let (q, _) = pond_organic_radius(p, x, z);
                water_norm = water_norm.min((q * 0.5).clamp(0.0, 1.0));
            }
            for pool in &map.hydrology.plunge_pools {
                let r = (x - pool.cx).hypot(z - pool.cz);
                let pool_norm = (r / (pool.wetted_radius_m.max(1.0) * 2.0)).clamp(0.0, 1.0);
                water_norm = water_norm.min(pool_norm);
            }
            water_sdf_buf[idx] = water_norm;
            land_factor_buf[idx] = smoothstep(LAND_FACTOR_MIN_MASK, LAND_FACTOR_MAX_MASK, mask);
        }
    }

    let m_per_px = ((WORLD_W / width.max(1) as f32) + (WORLD_D / height.max(1) as f32)) * 0.5;
    let dilate_px = (LAND_DILATE_RADIUS_M / m_per_px).round().max(1.0) as usize;
    dilate_land_districts(&mut land_ids, w, h_px, dilate_px);

    let mut biome_channels = vec![vec![0.0_f32; px_count]; LAND_DISTRICT_COUNT];
    for (idx, &lid) in land_ids.iter().enumerate() {
        if (lid as usize) < LAND_DISTRICT_COUNT {
            biome_channels[lid as usize][idx] = 1.0;
        } else {
            // Far offshore seabed defaults to Frontier slot (masked out by land_factor == 0).
            biome_channels[0][idx] = 1.0;
        }
    }

    let biome_radius_px = ((BIOME_BLEND_RADIUS_M / m_per_px) / 3.0_f32.sqrt()).round() as usize;
    let shore_radius_px = ((SHORE_BLEND_RADIUS_M / m_per_px) / 3.0_f32.sqrt()).round() as usize;
    let mut scratch = vec![0.0_f32; px_count];
    for ch in &mut biome_channels {
        gaussian_blur_channel(ch, &mut scratch, w, h_px, biome_radius_px);
    }
    for ch in &mut shore_channels {
        gaussian_blur_channel(ch, &mut scratch, w, h_px, shore_radius_px);
    }

    let mut control_rgba = Vec::with_capacity(px_count * 4);
    let mut biome_weights_a_rgba = Vec::with_capacity(px_count * 4);
    let mut biome_weights_b_rgba = Vec::with_capacity(px_count * 4);
    let mut shore_weights_rgba = Vec::with_capacity(px_count * 4);

    for idx in 0..px_count {
        let mut bw = [0.0_f32; LAND_DISTRICT_COUNT];
        let mut b_sum = 0.0_f32;
        for c in 0..LAND_DISTRICT_COUNT {
            bw[c] = biome_channels[c][idx].max(0.0);
            b_sum += bw[c];
        }
        let inv_b = if b_sum > 1e-5 { 1.0 / b_sum } else { 0.0 };
        let mut pave_a = 0.0_f32;
        for c in 0..LAND_DISTRICT_COUNT {
            bw[c] *= inv_b;
            pave_a += bw[c] * LAND_DISTRICT_PAVE_WEIGHTS[c];
        }

        let mut sw = [0.0_f32; SHORE_KIND_COUNT];
        let mut s_sum = 0.0_f32;
        for c in 0..SHORE_KIND_COUNT {
            sw[c] = shore_channels[c][idx].max(0.0);
            s_sum += sw[c];
        }
        let inv_s = if s_sum > 1e-5 { 1.0 / s_sum } else { 0.0 };
        for c in 0..SHORE_KIND_COUNT {
            sw[c] *= inv_s;
        }

        control_rgba.push((rock_buf[idx].clamp(0.0, 1.0) * 255.0).round() as u8);
        control_rgba.push(255); // G = road_sdf = 1.0 (no baked road lines)
        control_rgba.push((water_sdf_buf[idx].clamp(0.0, 1.0) * 255.0).round() as u8);
        control_rgba.push((pave_a.clamp(0.0, 1.0) * 255.0).round() as u8);

        biome_weights_a_rgba.push((bw[0].clamp(0.0, 1.0) * 255.0).round() as u8);
        biome_weights_a_rgba.push((bw[1].clamp(0.0, 1.0) * 255.0).round() as u8);
        biome_weights_a_rgba.push((bw[2].clamp(0.0, 1.0) * 255.0).round() as u8);
        biome_weights_a_rgba.push((bw[3].clamp(0.0, 1.0) * 255.0).round() as u8);

        biome_weights_b_rgba.push((bw[4].clamp(0.0, 1.0) * 255.0).round() as u8);
        biome_weights_b_rgba.push((bw[5].clamp(0.0, 1.0) * 255.0).round() as u8);
        biome_weights_b_rgba.push((bw[6].clamp(0.0, 1.0) * 255.0).round() as u8);
        biome_weights_b_rgba.push((land_factor_buf[idx].clamp(0.0, 1.0) * 255.0).round() as u8);

        shore_weights_rgba.push((sw[0].clamp(0.0, 1.0) * 255.0).round() as u8);
        shore_weights_rgba.push((sw[1].clamp(0.0, 1.0) * 255.0).round() as u8);
        shore_weights_rgba.push((sw[2].clamp(0.0, 1.0) * 255.0).round() as u8);
        shore_weights_rgba.push((sw[3].clamp(0.0, 1.0) * 255.0).round() as u8);
    }

    TerrainControlMaps {
        control_rgba,
        biome_weights_a_rgba,
        biome_weights_b_rgba,
        shore_weights_rgba,
    }
}

/// Render a vintage pastel top-down `RGBA8` Master Island Atlas (`[M]` overlay & live minimap).
pub fn render_master_map_rgba(map: &IslandMap, width: u32, height: u32) -> Vec<u8> {
    let grid = PolylineGrid::from_map(map);
    let total = (width * height) as usize;
    let mut canvas = AtlasCanvas::new(width, height);
    let mut mask_grid = Vec::with_capacity(total);
    let mut dist_grid = Vec::with_capacity(total);

    // Pass 1: bathymetry ocean, pastel district fills, elevation contours, and river channels.
    for py in 0..height {
        let v = (py as f32 + 0.5) / height as f32;
        let z = -WORLD_HALF_D + v * WORLD_D;
        for px in 0..width {
            let u = (px as f32 + 0.5) / width as f32;
            let x = -WORLD_HALF_W + u * WORLD_W;

            let mask = map.land_mask(x, z);
            let dist = if mask <= 0.0 {
                District::Ocean
            } else {
                map.district_at(x, z)
            };
            mask_grid.push(mask);
            dist_grid.push(dist);

            let col = if mask <= 0.0 {
                ocean_bathymetry_color(mask)
            } else {
                land_base_color(map, &grid, x, z, dist)
            };
            canvas.set_px(px, py, col);
        }
    }

    // Pass 2: crisp inked shoreline, bayfront promenade, and dashed rust-brown district borders.
    paint_shoreline_and_boundaries(&mut canvas, map, &mask_grid, &dist_grid);

    // Pass 3: lush riverbank/Frontier trees, Suburban house lots, Rurban estate roofs, ponds,
    // marina finger piers, Observation Dome cupola, Carnival Pier boardwalk/Ferris wheel,
    // Fountain Square blue plaza, and 5-bastion Star Fort.
    stamp_frontier_pines(&mut canvas, map, &grid);
    stamp_riverbank_and_park_trees(&mut canvas, map, &grid);
    stamp_rurban_estates(&mut canvas, map, &grid);
    SuburbanLotGrid::from_lots(&map.culdesac_lots).draw_all(&mut canvas);
    paint_ponds(&mut canvas, map);
    paint_marina_finger_piers(&mut canvas, map);
    paint_carnival_pier_and_wheel(&mut canvas);
    paint_observation_dome_cupola(&mut canvas);
    paint_fountain_square_plaza(&mut canvas);
    paint_star_fort_outline(&mut canvas);

    // Pass 4: vector-crisp trails, roads, cul-de-sacs, highways, cross-tie rails, and bridges.
    paint_transport_networks(&mut canvas, map);

    // Pass 5: faint vintage cartographic 12x6 coordinate grid across the whole atlas.
    paint_latlon_grid(&mut canvas);

    canvas.into_rgba8()
}

fn ocean_bathymetry_color(mask: f32) -> [f32; 3] {
    let mut col = if mask > BATHY_SHALLOW_DEPTH {
        lerp_rgb(COL_OCEAN_FOAM, COL_OCEAN_SHALLOW, smoothstep(0.0, BATHY_SHALLOW_DEPTH, mask))
    } else if mask > BATHY_MID_DEPTH {
        lerp_rgb(COL_OCEAN_SHALLOW, COL_OCEAN_MID, smoothstep(BATHY_SHALLOW_DEPTH, BATHY_MID_DEPTH, mask))
    } else if mask > BATHY_OUTER_DEPTH {
        lerp_rgb(COL_OCEAN_MID, COL_OCEAN_DEEP, smoothstep(BATHY_MID_DEPTH, BATHY_OUTER_DEPTH, mask))
    } else {
        let deep_t = smoothstep(BATHY_OUTER_DEPTH, -0.55, mask);
        lerp_rgb(COL_OCEAN_DEEP, COL_OCEAN_ABYSS, deep_t)
    };

    // Three delicate coastal bathymetry contour lines at -0.018, -0.055, and -0.105.
    for (level, alpha) in [
        (BATHY_SHALLOW_DEPTH, 0.34_f32),
        (BATHY_MID_DEPTH, 0.28_f32),
        (BATHY_OUTER_DEPTH, 0.22_f32),
    ] {
        let d = (mask - level).abs();
        if d < BATHY_LINE_HALF_BAND {
            let line_a = smoothstep(BATHY_LINE_HALF_BAND, 0.0008, d) * alpha;
            col = lerp_rgb(col, COL_BATHY_INK, line_a);
        }
    }
    col
}

fn land_base_color(
    map: &IslandMap,
    grid: &PolylineGrid,
    x: f32,
    z: f32,
    dist: District,
) -> [f32; 3] {
    let h = map.height(x, z);
    let n = map.normal(x, z);
    let slope = 1.0 - n[1].clamp(0.0, 1.0);

    let mut col = match dist {
        District::Ocean => COL_OCEAN_MID,
        District::Frontier => frontier_color(x, z, h, slope),
        District::Rural => rural_color(x, z),
        District::Rurban => {
            let blend = fbm2(x * 0.011, z * 0.011, 2);
            lerp_rgb(COL_RURBAN_A, COL_RURBAN_B, blend)
        }
        District::Suburban => {
            let pdx = (x - SUBURBAN_PARK_CENTER_XZ[0]) / SUBURBAN_PARK_RADII_XZ_M[0];
            let pdz = (z - SUBURBAN_PARK_CENTER_XZ[1]) / SUBURBAN_PARK_RADII_XZ_M[1];
            let pr = (pdx * pdx + pdz * pdz).sqrt();
            let warp = (fbm2(x * 0.014 + 2.1, z * 0.014 - 1.3, 2) - 0.5) * 0.24;
            if pr + warp < 0.96 {
                let p_blend = smoothstep(0.96, 0.72, pr + warp);
                lerp_rgb(COL_SUBURBAN_CREAM, COL_PARK_GREEN, p_blend)
            } else {
                let lawn = fbm2(x * 0.018 + 3.1, z * 0.018 - 2.4, 2);
                lerp_rgb(COL_SUBURBAN_CREAM, COL_SUBURBAN_LAWN, smoothstep(0.58, 0.88, lawn) * 0.42)
            }
        }
        District::PeriUrban => {
            let n2 = fbm2(x * 0.014 - 1.5, z * 0.014 + 2.2, 2);
            lerp_rgb(COL_PERI_URBAN_PEACH, COL_URBAN_SAND, smoothstep(0.45, 0.85, n2) * 0.28)
        }
        District::Urban => {
            let p = rotate_grid_xz(x, z, URBAN_GRID_ANGLE_RAD);
            let gx = (p[0] - URBAN_GRID_PHASE_M).rem_euclid(URBAN_GRID_PERIOD_M);
            let gz = (p[1] - URBAN_GRID_PHASE_M).rem_euclid(URBAN_GRID_PERIOD_M);
            let dist_line = gx.min(URBAN_GRID_PERIOD_M - gx).min(gz.min(URBAN_GRID_PERIOD_M - gz));
            if dist_line < URBAN_GRID_OUTER_HALF_W_M {
                COL_URBAN_SIDEWALK
            } else if dist_line < URBAN_BLOCK_SETBACK_M {
                COL_URBAN_SAND
            } else {
                COL_URBAN_BLOCK
            }
        }
        District::Megalopolis => {
            let p = rotate_grid_xz(x, z, MEGA_GRID_ANGLE_RAD);
            let gx = (p[0] - MEGA_GRID_PHASE_M).rem_euclid(MEGA_GRID_PERIOD_M);
            let gz = (p[1] - MEGA_GRID_PHASE_M).rem_euclid(MEGA_GRID_PERIOD_M);
            let dist_line = gx.min(MEGA_GRID_PERIOD_M - gx).min(gz.min(MEGA_GRID_PERIOD_M - gz));
            if dist_line < MEGA_GRID_OUTER_HALF_W_M {
                COL_MEGA_SIDEWALK
            } else if dist_line < MEGA_BLOCK_SETBACK_M {
                COL_MEGA_SLATE
            } else {
                COL_MEGA_BLOCK
            }
        }
    };

    // Sky-blue inked river channels & crisp white foam highlights along waterfalls & cove plunges.
    let (river_d, river_w, is_fall) = query_river_info(grid, x, z);
    if river_d < river_w {
        let near_cove_plunge = is_fall && z > 580.0;
        col = if near_cove_plunge {
            lerp_rgb(COL_RIVER_FILL, COL_WATERFALL_FOAM, smoothstep(580.0, 690.0, z) * 0.85)
        } else if is_fall && slope > 0.14 {
            lerp_rgb(COL_RIVER_FILL, COL_WATERFALL_FOAM, smoothstep(0.14, 0.34, slope))
        } else {
            COL_RIVER_FILL
        };
        if river_d > river_w - 3.6 && !near_cove_plunge {
            col = lerp_rgb(col, COL_RIVER_BANK, smoothstep(river_w - 3.6, river_w, river_d) * 0.85);
        }
    } else if river_d < river_w + 4.8 {
        let bank_a = smoothstep(river_w + 4.8, river_w, river_d) * 0.52;
        col = lerp_rgb(col, COL_RIVER_BANK, bank_a);
    }

    // Subtle contour shading confined to Frontier mountains so Rural/Suburban/Urban/Mega stay clean without brown hill bruises.
    if dist == District::Frontier {
        let raw_shade = (n[0] * -0.45 + n[1] * 0.82 + n[2] * -0.35).clamp(0.78, 1.09);
        col = [col[0] * raw_shade, col[1] * raw_shade, col[2] * raw_shade];
    }
    col
}

fn frontier_color(x: f32, z: f32, h: f32, slope: f32) -> [f32; 3] {
    let elev_t = ((h - 8.0) / 88.0).clamp(0.0, 1.0);
    let mut col = lerp_rgb(COL_FRONTIER_LOW, COL_FRONTIER_HIGH, elev_t);
    if slope > 0.24 || h > 76.0 {
        let rt = ((slope - 0.19) * 2.8).max((h - 74.0) / 34.0).clamp(0.0, 1.0);
        col = lerp_rgb(col, COL_FRONTIER_ROCK, rt * 0.85);
    }
    // Layered sage/olive topographic elevation contour rings every 8 m.
    let frac = (h / CONTOUR_INTERVAL_M).rem_euclid(1.0);
    let dist_edge = frac.min(1.0 - frac);
    if dist_edge < 0.068 {
        col = lerp_rgb(col, COL_FRONTIER_CONTOUR, smoothstep(0.068, 0.016, dist_edge) * 0.44);
    }
    let gx = x.rem_euclid(PLSS_GRID_M).min(PLSS_GRID_M - x.rem_euclid(PLSS_GRID_M));
    let gz = z.rem_euclid(PLSS_GRID_M).min(PLSS_GRID_M - z.rem_euclid(PLSS_GRID_M));
    if gx < 2.2 || gz < 2.2 {
        col = lerp_rgb(col, COL_FRONTIER_PLSS, 0.16);
    }
    col
}

fn rural_color(x: f32, z: f32) -> [f32; 3] {
    // Angled road-aligned Rural patchwork fields (never a mechanical axis-aligned checkerboard).
    let p = rotate_grid_xz(x, z, RURAL_FIELD_ANGLE_RAD);
    let u = p[0] + (fbm2(x * 0.0022 + 1.1, z * 0.0022 - 0.8, 2) - 0.5) * 24.0;
    let v = p[1] + (fbm2(x * 0.0022 - 2.3, z * 0.0022 + 1.7, 2) - 0.5) * 20.0;
    let fx = (u / RURAL_FIELD_W_M).floor() as i32;
    let fz = (v / RURAL_FIELD_H_M).floor() as i32;
    let cell = hash2i(fx, fz);
    let mut col = if cell < 0.30 {
        COL_RURAL_BUTTER
    } else if cell < 0.58 {
        COL_RURAL_STRAW
    } else if cell < 0.82 {
        COL_RURAL_SAGE
    } else {
        COL_RURAL_WHEAT
    };
    let furrow_coord = if (fx + fz) % 2 == 0 { u } else { v };
    if furrow_coord.rem_euclid(14.0) < 2.1 {
        col = lerp_rgb(col, COL_RURAL_FURROW, 0.18);
    }
    let bx = u.rem_euclid(RURAL_FIELD_W_M).min(RURAL_FIELD_W_M - u.rem_euclid(RURAL_FIELD_W_M));
    let bz = v.rem_euclid(RURAL_FIELD_H_M).min(RURAL_FIELD_H_M - v.rem_euclid(RURAL_FIELD_H_M));
    if bx < 2.6 || bz < 2.6 {
        col = lerp_rgb(col, COL_RURAL_HEDGE, 0.62);
    }
    col
}

fn paint_shoreline_and_boundaries(
    canvas: &mut AtlasCanvas,
    map: &IslandMap,
    mask_grid: &[f32],
    dist_grid: &[District],
) {
    let w = canvas.width as i32;
    let h = canvas.height as i32;
    for py in 1..(h - 1) {
        let z = -WORLD_HALF_D + (py as f32 + 0.5) / canvas.height as f32 * WORLD_D;
        for px in 1..(w - 1) {
            let idx = (py * w + px) as usize;
            let mask = mask_grid[idx];
            let dist = dist_grid[idx];
            if mask <= 0.0 {
                continue;
            }

            let gx = (mask_grid[idx + 1] - mask_grid[idx - 1]) * 0.5;
            let gy = (mask_grid[idx + w as usize] - mask_grid[idx - w as usize]) * 0.5;
            let grad = gx.hypot(gy).max(0.002);
            let edge_px = mask / grad;

            // Crisp uniform shoreline rim + bayfront promenade on seawall edges.
            if edge_px < 4.0 {
                let x = -WORLD_HALF_W + (px as f32 + 0.5) / canvas.width as f32 * WORLD_W;
                let slope = 1.0 - map.normal(x, z)[1].clamp(0.0, 1.0);
                let shore = classify_shore_kind(x, z, dist, slope);
                let rim_col = match shore {
                    ShoreKind::Sand => COL_SAND_RIM,
                    ShoreKind::Cliff => COL_CLIFF_RIM,
                    ShoreKind::Basalt => COL_BASALT_RIM,
                    ShoreKind::Seawall => COL_PROMENADE,
                };
                let rim_w = if shore == ShoreKind::Seawall && dist == District::Urban {
                    3.6
                } else {
                    2.4
                };
                if edge_px < rim_w {
                    canvas.blend_px(px, py, rim_col, smoothstep(rim_w, 0.9, edge_px) * 0.86);
                }
                if edge_px < 1.85 {
                    canvas.blend_px(px, py, COL_SHORE_INK, smoothstep(1.85, 0.45, edge_px) * 0.86);
                }
            }

            // Dashed rust-brown district boundary lines between adjacent land zones.
            let left = dist_grid[idx - 1];
            let right = dist_grid[idx + 1];
            let up = dist_grid[idx - w as usize];
            let down = dist_grid[idx + w as usize];
            let diff_x = is_land_seam(dist, left) || is_land_seam(dist, right);
            let diff_y = is_land_seam(dist, up) || is_land_seam(dist, down);
            if diff_x || diff_y {
                let dash_on = if diff_x && !diff_y {
                    py.rem_euclid(9) < 5
                } else if diff_y && !diff_x {
                    px.rem_euclid(9) < 5
                } else {
                    (px + py).rem_euclid(11) < 6
                };
                if dash_on {
                    canvas.blend_px(px, py, COL_BOUNDARY_RUST, 0.88);
                }
            }
        }
    }
}

#[inline]
fn is_land_seam(a: District, b: District) -> bool {
    if a == b || a == District::Ocean || b == District::Ocean {
        return false;
    }
    // Urban and Megalopolis are divided by the bay channel rather than a land seam.
    !matches!(
        (a, b),
        (District::Urban, District::Megalopolis) | (District::Megalopolis, District::Urban)
    )
}

fn stamp_frontier_pines(canvas: &mut AtlasCanvas, map: &IslandMap, grid: &PolylineGrid) {
    let mut z = -980.0_f32;
    let mut rz = 0_i32;
    while z <= 940.0 {
        let mut x = -1880.0_f32;
        let mut cx = 0_i32;
        while x <= -760.0 {
            let jx = (hash2i(cx, rz) - 0.5) * 34.0;
            let jz = (hash2i(cx + 97, rz + 53) - 0.5) * 34.0;
            let px = x + jx;
            let pz = z + jz;
            let keep = hash2i(cx * 3 + 11, rz * 5 + 23);
            if keep > 0.36 && map.land_mask(px, pz) > 0.09 && map.district_at(px, pz) == District::Frontier {
                let h = map.height(px, pz);
                let slope = 1.0 - map.normal(px, pz)[1].clamp(0.0, 1.0);
                if slope < 0.21
                    && h < 78.0
                    && !map.near_landmark_pad(px, pz, PINE_LANDMARK_CLEAR_MARGIN_M)
                    && !is_near_network_feature(grid, px, pz, PINE_ROAD_CLEAR_M)
                {
                    let (sx, sy) = canvas.world_to_px(px, pz);
                    let scale = 0.88 + hash2i(cx + 31, rz + 71) * 0.58;
                    canvas.draw_disc(sx, sy, 2.2 * scale, COL_TREE_CANOPY_DARK, 0.52);
                    canvas.draw_pine_stipple(sx, sy, scale);
                }
            }
            x += PINE_CELL_M;
            cx += 1;
        }
        z += PINE_CELL_M;
        rz += 1;
    }
}

fn stamp_riverbank_and_park_trees(canvas: &mut AtlasCanvas, map: &IslandMap, grid: &PolylineGrid) {
    // Soft canopy clusters bordering the Rural riverbank and inside Suburban Central Park.
    let mut i = 0_usize;
    for w in map.river_main.windows(2) {
        i += 1;
        if i % 2 != 0 {
            continue;
        }
        let mx = (w[0][0] + w[1][0]) * 0.5;
        let mz = (w[0][1] + w[1][1]) * 0.5;
        let dx = w[1][0] - w[0][0];
        let dz = w[1][1] - w[0][1];
        let len = dx.hypot(dz).max(1.0);
        let nx = -dz / len;
        let nz = dx / len;
        for side in [-1.0_f32, 1.0_f32] {
            let off = 32.0 + hash2i(i as i32, (side * 10.0) as i32) * 18.0;
            let px = mx + nx * side * off;
            let pz = mz + nz * side * off;
            if map.land_mask(px, pz) > 0.08 && !is_near_network_feature(grid, px, pz, 10.0) {
                let (sx, sy) = canvas.world_to_px(px, pz);
                canvas.draw_disc(sx, sy, 2.5, COL_TREE_CANOPY_DARK, 0.65);
                canvas.draw_disc(sx - 0.5, sy - 0.5, 1.8, COL_TREE_CANOPY_LIGHT, 0.72);
            }
        }
    }
    // Delicate ornamental park trees around the Suburban Central Park pond.
    for &(tx, tz, r) in &[
        (165.0_f32, -165.0_f32, 2.8_f32),
        (190.0, -75.0, 2.4),
        (268.0, -135.0, 2.6),
        (295.0, -210.0, 2.4),
        (155.0, -45.0, 2.3),
        (285.0, -35.0, 2.5),
    ] {
        let (sx, sy) = canvas.world_to_px(tx, tz);
        canvas.draw_disc(sx, sy, r, COL_TREE_CANOPY_DARK, 0.58);
        canvas.draw_disc(sx - 0.5, sy - 0.5, r * 0.72, COL_TREE_CANOPY_LIGHT, 0.70);
    }
}

fn stamp_rurban_estates(canvas: &mut AtlasCanvas, map: &IslandMap, grid: &PolylineGrid) {
    // Warm cream/terracotta estate footprints tucked neatly along both sides of rurban_parkway.
    let Some(parkway_idx) = map.secondary_road_meta.iter().position(|m| m.slug == "rurban_parkway") else {
        return;
    };
    let parkway = &map.secondary_roads[parkway_idx];
    let mut accum = 0.0_f32;
    for w in parkway.windows(2) {
        let seg_len = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        accum += seg_len;
        if accum < 62.0 || seg_len < 0.5 {
            continue;
        }
        accum = 0.0;
        let tx = (w[1][0] - w[0][0]) / seg_len;
        let tz = (w[1][1] - w[0][1]) / seg_len;
        let nx = -tz;
        let nz = tx;
        let mx = (w[0][0] + w[1][0]) * 0.5;
        let mz = (w[0][1] + w[1][1]) * 0.5;
        for side in [-1.0_f32, 1.0_f32] {
            let lx = mx + nx * side * 24.0;
            let lz = mz + nz * side * 24.0;
            if map.land_mask(lx, lz) > 0.06
                && !map.near_landmark_pad(lx, lz, 8.0)
                && !is_near_network_feature(grid, lx, lz, 4.0)
            {
                let (cx, cy) = canvas.world_to_px(lx, lz);
                let yaw = (mx - lx).atan2(mz - lz);
                canvas.draw_rotated_rect(
                    cx,
                    cy,
                    LOT_HALF_LEN_M * 1.08 * canvas.px_per_m_x,
                    LOT_HALF_WID_M * 1.08 * canvas.px_per_m_z,
                    yaw,
                    COL_LOT_FILL,
                    COL_LOT_BORDER,
                );
            }
        }
    }
}

fn paint_ponds(canvas: &mut AtlasCanvas, map: &IslandMap) {
    for p in &map.ponds {
        let (cx, cy) = canvas.world_to_px(p.x, p.z);
        let rx_px = (p.rx_m * canvas.px_per_m_x).max(3.0);
        let rz_px = (p.rz_m * canvas.px_per_m_z).max(2.5);
        let ix0 = ((cx - rx_px - 2.0).floor() as i32).max(0);
        let ix1 = ((cx + rx_px + 2.0).ceil() as i32).min(canvas.width as i32 - 1);
        let iy0 = ((cy - rz_px - 2.0).floor() as i32).max(0);
        let iy1 = ((cy + rz_px + 2.0).ceil() as i32).min(canvas.height as i32 - 1);
        for py in iy0..=iy1 {
            let dy = (py as f32 + 0.5 - cy) / rz_px;
            for px in ix0..=ix1 {
                let dx = (px as f32 + 0.5 - cx) / rx_px;
                let r = dx.hypot(dy);
                if r < 1.18 {
                    let bank = smoothstep(1.18, 0.90, r);
                    canvas.blend_px(px, py, COL_RIVER_BANK, bank * 0.72);
                }
                if r < 0.96 {
                    let fill = smoothstep(0.96, 0.76, r);
                    canvas.blend_px(px, py, COL_RIVER_FILL, fill * 0.96);
                }
            }
        }
    }
}

fn paint_marina_finger_piers(canvas: &mut AtlasCanvas, map: &IslandMap) {
    // 4 crisp diagonal timber finger piers projecting SE into the south bay channel.
    let dir_x = 0.68_f32;
    let dir_z = 0.73_f32;
    let perp_x = -dir_z;
    let perp_z = dir_x;
    for i in 0..MARINA_SLIP_COUNT {
        let offset = (i as f32 - (MARINA_SLIP_COUNT as f32 - 1.0) * 0.5) * MARINA_SLIP_SPACING_M;
        let sx = MARINA_ANCHOR_XZ[0] + perp_x * offset + dir_x * 16.0;
        let sz = MARINA_ANCHOR_XZ[1] + perp_z * offset + dir_z * 16.0;
        let ex = sx + dir_x * MARINA_SLIP_LEN_M;
        let ez = sz + dir_z * MARINA_SLIP_LEN_M;
        if map.is_land(ex, ez) {
            continue;
        }
        let (x0, y0) = canvas.world_to_px(sx, sz);
        let (x1, y1) = canvas.world_to_px(ex, ez);
        canvas.draw_line_aa(x0, y0, x1, y1, 2.0, COL_PIER_INK, 0.90);
        canvas.draw_line_aa(x0, y0, x1, y1, 1.15, COL_PIER_WOOD, 0.98);
    }
}

fn paint_carnival_pier_and_wheel(canvas: &mut AtlasCanvas) {
    let (cx, cy) = canvas.world_to_px(CARNIVAL_PIER_XZ[0], CARNIVAL_PIER_XZ[1]);
    // Timber boardwalk deck projecting south into open harbor water.
    let deck_w = 95.0 * canvas.px_per_m_x;
    let deck_h = 56.0 * canvas.px_per_m_z;
    canvas.draw_rotated_rect(cx, cy + deck_h * 0.35, deck_w * 0.5, deck_h * 0.5, 0.0, COL_PIER_WOOD, COL_PIER_INK);
    // Ferris wheel ring + spokes icon.
    let wheel_r = (36.0 * canvas.px_per_m_x).max(6.0);
    let wy = cy - 1.0;
    let segs = 20usize;
    for i in 0..segs {
        let a0 = (i as f32 / segs as f32) * std::f32::consts::TAU;
        let a1 = ((i + 1) as f32 / segs as f32) * std::f32::consts::TAU;
        canvas.draw_line_aa(
            cx + a0.cos() * wheel_r,
            wy + a0.sin() * wheel_r,
            cx + a1.cos() * wheel_r,
            wy + a1.sin() * wheel_r,
            0.75,
            COL_FERRIS_INK,
            0.95,
        );
        if i % 2 == 0 {
            canvas.draw_line_aa(
                cx,
                wy,
                cx + a0.cos() * wheel_r,
                wy + a0.sin() * wheel_r,
                0.42,
                COL_FERRIS_INK,
                0.78,
            );
        }
    }
    canvas.draw_disc(cx, wy, 1.8, COL_FERRIS_INK, 0.95);
}

fn paint_observation_dome_cupola(canvas: &mut AtlasCanvas) {
    let (cx, cy) = canvas.world_to_px(OBS_DOME_XZ[0], OBS_DOME_XZ[1]);
    let r = (42.0 * canvas.px_per_m_x).max(7.0);
    canvas.draw_disc(cx, cy, r + 1.2, COL_DOME_FRAME, 0.92);
    canvas.draw_disc(cx, cy, r, COL_DOME_GLASS, 0.95);
    canvas.draw_disc(cx - r * 0.22, cy - r * 0.22, r * 0.45, COL_WATERFALL_FOAM, 0.55);
    for i in 0..8usize {
        let a = (i as f32 / 8.0) * std::f32::consts::TAU;
        canvas.draw_line_aa(cx, cy, cx + a.cos() * r, cy + a.sin() * r, 0.45, COL_DOME_FRAME, 0.65);
    }
}

fn paint_fountain_square_plaza(canvas: &mut AtlasCanvas) {
    let (cx, cy) = canvas.world_to_px(FOUNTAIN_SQUARE_XZ[0], FOUNTAIN_SQUARE_XZ[1]);
    let hw = (26.0 * canvas.px_per_m_x).max(4.5);
    let hh = (26.0 * canvas.px_per_m_z).max(4.5);
    canvas.draw_rotated_rect(cx, cy, hw, hh, 0.72, COL_PLAZA_BLUE, COL_RIVER_BANK);
    canvas.draw_disc(cx, cy, (hw * 0.45).max(1.8), COL_WATERFALL_FOAM, 0.90);
}

fn paint_star_fort_outline(canvas: &mut AtlasCanvas) {
    let min_x = STAR_FORT_CENTER_XZ[0] - STAR_FORT_BBOX_HALF_M;
    let max_x = STAR_FORT_CENTER_XZ[0] + STAR_FORT_BBOX_HALF_M;
    let min_z = STAR_FORT_CENTER_XZ[1] - STAR_FORT_BBOX_HALF_M;
    let max_z = STAR_FORT_CENTER_XZ[1] + STAR_FORT_BBOX_HALF_M;
    let (px0, py0) = canvas.world_to_px(min_x, min_z);
    let (px1, py1) = canvas.world_to_px(max_x, max_z);
    let ix0 = (px0.floor() as i32).max(0);
    let ix1 = (px1.ceil() as i32).min(canvas.width as i32 - 1);
    let iy0 = (py0.floor() as i32).max(0);
    let iy1 = (py1.ceil() as i32).min(canvas.height as i32 - 1);

    for py in iy0..=iy1 {
        let z = -WORLD_HALF_D + (py as f32 + 0.5) / canvas.height as f32 * WORLD_D;
        for px in ix0..=ix1 {
            let x = -WORLD_HALF_W + (px as f32 + 0.5) / canvas.width as f32 * WORLD_W;
            let sdf = star_bastion_sdf(
                x,
                z,
                STAR_FORT_CENTER_XZ[0],
                STAR_FORT_CENTER_XZ[1],
                STAR_FORT_OUTLINE_INNER_R_M,
                STAR_FORT_OUTLINE_AMP_M,
            );
            if sdf > 0.0 {
                canvas.blend_px(px, py, COL_FORT_FILL, 0.72);
            }
            if sdf > -0.05 && sdf < 0.08 {
                let a = smoothstep(0.08, 0.015, (sdf - 0.015).abs());
                canvas.blend_px(px, py, COL_FORT_INK, a * 0.92);
            } else if (sdf - 0.44).abs() < 0.045 {
                let a = smoothstep(0.045, 0.0, (sdf - 0.44).abs());
                canvas.blend_px(px, py, COL_FORT_INK, a * 0.65);
            }
        }
    }
}

fn paint_transport_networks(canvas: &mut AtlasCanvas, map: &IslandMap) {
    // Secondary roads split by canonical `RoadCorridorKind`: dashed trails vs crisp thin coral local roads.
    for (idx, road) in map.secondary_roads.iter().enumerate() {
        if map.secondary_road_kind(idx) == RoadCorridorKind::FrontierTrail {
            canvas.draw_dashed_polyline(road, false, 0.72, TRAIL_DASH_PX, TRAIL_GAP_PX, COL_TRAIL_DIRT, 0.86);
        } else {
            canvas.draw_cased_polyline(road, false, 1.15, COL_ROAD_CASING, 0.65, COL_ROAD_CORE);
        }
    }

    // Angled Urban & Megalopolis street grids.
    for road in &map.urban_grid_roads {
        canvas.draw_cased_polyline(road, false, 0.96, COL_ROAD_CASING, 0.52, COL_ROAD_CORE);
    }
    for road in &map.mega_grid_roads {
        canvas.draw_cased_polyline(road, false, 0.96, COL_ROAD_CASING, 0.52, COL_ROAD_CORE);
    }

    // Crisp refined Suburban cul-de-sac collectors, stems, bulbs, and center islands.
    for c in &map.culdesac_collectors {
        canvas.draw_polyline_pass(c, false, 1.25, COL_CULDESAC_CASING, 0.88);
    }
    for s in &map.culdesac_stems {
        canvas.draw_polyline_pass(s, false, 1.10, COL_CULDESAC_CASING, 0.88);
    }
    for b in &map.culdesac_bulbs {
        let (bx, by) = canvas.world_to_px(b.x, b.z);
        let r = (b.radius_m * canvas.px_per_m_x).max(2.3);
        canvas.draw_disc(bx, by, r + 0.45, COL_CULDESAC_CASING, 0.90);
    }
    for c in &map.culdesac_collectors {
        canvas.draw_polyline_pass(c, false, 0.74, COL_CULDESAC_CORE, 1.0);
    }
    for s in &map.culdesac_stems {
        canvas.draw_polyline_pass(s, false, 0.62, COL_CULDESAC_CORE, 1.0);
    }
    for b in &map.culdesac_bulbs {
        let (bx, by) = canvas.world_to_px(b.x, b.z);
        let r = (b.radius_m * canvas.px_per_m_x).max(2.3);
        canvas.draw_disc(bx, by, r, COL_CULDESAC_CORE, 1.0);
        canvas.draw_disc(bx, by, (r * 0.38).max(0.8), COL_PARK_GREEN, 0.90);
    }

    // Cased amber-orange highway spine + subtle northern turnaround bulb.
    canvas.draw_cased_polyline(&map.highway, false, 2.35, COL_HWY_CASING, 1.55, COL_HWY_CORE);
    canvas.draw_polyline_pass(&map.highway, false, 0.38, COL_HWY_CENTER, 0.70);
    if let Some(h0) = map.highway.first() {
        let (hx, hy) = canvas.world_to_px(h0[0], h0[1]);
        let r = (NORTH_HIGHWAY_TURNAROUND_RADIUS_M * canvas.px_per_m_x).max(2.5);
        canvas.draw_disc(hx, hy, r + 0.7, COL_HWY_CASING, 0.95);
        canvas.draw_disc(hx, hy, r, COL_HWY_CORE, 1.0);
    }

    // Cross-tie rail loops + dashed cross-bay northern rail link.
    canvas.draw_rail_loop(&map.rail_main);
    canvas.draw_rail_loop(&map.rail_mega);
    canvas.draw_dashed_polyline(
        &map.rail_cross_bay_link,
        false,
        0.95,
        CROSS_BAY_DASH_PX,
        CROSS_BAY_GAP_PX,
        COL_RAIL_INK,
        0.86,
    );

    // Bay bridges and standalone river bridges drawn on top in legend yellow so spans read crisply.
    for bridge in &map.bridges {
        canvas.draw_bridge(bridge);
    }
    for rb in &map.river_bridges {
        canvas.draw_river_bridge(rb);
    }
}

fn paint_latlon_grid(canvas: &mut AtlasCanvas) {
    // Clean 12x6 faint reference atlas grid matching the neatline divisions.
    for i in 1..12usize {
        let px = ((canvas.width as f32 * i as f32) / 12.0).round() as i32;
        for py in 0..canvas.height as i32 {
            canvas.blend_px(px, py, COL_GRID_LATLON, 0.11);
        }
    }
    for j in 1..6usize {
        let py = ((canvas.height as f32 * j as f32) / 6.0).round() as i32;
        for px in 0..canvas.width as i32 {
            canvas.blend_px(px, py, COL_GRID_LATLON, 0.11);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terrain_control_maps_keep_road_channel_clean_and_blend_smoothly() {
        let map = IslandMap::new();
        let w = 256u32;
        let h = 140u32;
        let maps = render_terrain_control_maps(&map, w, h);
        let expected_rgba = (w * h * 4) as usize;
        assert_eq!(maps.control_rgba.len(), expected_rgba);
        assert_eq!(maps.biome_weights_a_rgba.len(), expected_rgba);
        assert_eq!(maps.biome_weights_b_rgba.len(), expected_rgba);
        assert_eq!(maps.shore_weights_rgba.len(), expected_rgba);

        let mut blended_biome_pixels = 0usize;
        let mut blended_shore_pixels = 0usize;
        for i in 0..(w * h) as usize {
            let o = i * 4;
            assert_eq!(
                maps.control_rgba[o + 1],
                255,
                "control_tex.g must stay 255 (no baked roads)"
            );
            let biome_sum: u32 = maps.biome_weights_a_rgba[o..o + 4]
                .iter()
                .chain(maps.biome_weights_b_rgba[o..o + 3].iter())
                .map(|&v| v as u32)
                .sum();
            assert!(
                (250..=260).contains(&biome_sum),
                "7 land biome weights should sum near 255 at px {i}, got {biome_sum}"
            );
            let max_biome = maps.biome_weights_a_rgba[o..o + 4]
                .iter()
                .chain(maps.biome_weights_b_rgba[o..o + 3].iter())
                .copied()
                .max()
                .unwrap_or(0);
            if max_biome < 220 && maps.biome_weights_b_rgba[o + 3] > 180 {
                blended_biome_pixels += 1;
            }

            let shore_sum: u32 = maps.shore_weights_rgba[o..o + 4]
                .iter()
                .map(|&v| v as u32)
                .sum();
            assert!(
                (251..=259).contains(&shore_sum),
                "4 shore weights should sum near 255 at px {i}, got {shore_sum}"
            );
            let max_shore = maps.shore_weights_rgba[o..o + 4].iter().copied().max().unwrap_or(0);
            if max_shore < 220 {
                blended_shore_pixels += 1;
            }
        }
        assert!(
            blended_biome_pixels > 250,
            "Expected broad smooth biome transition zones, found only {blended_biome_pixels} blended px"
        );
        assert!(
            blended_shore_pixels > 120,
            "Expected smooth shore geology transitions, found only {blended_shore_pixels} blended px"
        );
    }

    #[test]
    fn polyline_grid_indexes_city_grid_roads_as_secondary() {
        let map = IslandMap::new();
        let grid = PolylineGrid::from_map(&map);
        let expected_grid_segs: usize = map
            .urban_grid_roads
            .iter()
            .chain(map.mega_grid_roads.iter())
            .map(|r| r.len().saturating_sub(1))
            .sum();
        let secondary_count = grid.segs.iter().filter(|s| s.kind == SEG_KIND_SECONDARY).count();
        assert!(
            secondary_count >= expected_grid_segs,
            "PolylineGrid must include urban & mega grid road segments as kind=2"
        );
    }

    #[test]
    fn master_map_renders_full_vintage_atlas_without_empty_pixels() {
        let map = IslandMap::new();
        let rgba = render_master_map_rgba(&map, 1024, 563);
        assert_eq!(rgba.len(), 1024 * 563 * 4);
        assert!(rgba.chunks_exact(4).all(|px| px[3] == 255));
    }

    #[test]
    fn dashed_polyline_terminates_across_fractional_phase_boundaries() {
        let mut canvas = AtlasCanvas::new(1024, 563);
        let pts = [[-1900.0, -400.0], [1900.0, -400.0], [1900.0, 800.0], [-1900.0, 800.0]];
        canvas.draw_dashed_polyline(&pts, true, 0.85, TRAIL_DASH_PX, TRAIL_GAP_PX, COL_TRAIL_DIRT, 0.9);
        canvas.draw_dashed_polyline(
            &pts,
            false,
            0.95,
            CROSS_BAY_DASH_PX,
            CROSS_BAY_GAP_PX,
            COL_RAIL_INK,
            0.9,
        );
        let rgba = canvas.into_rgba8();
        assert_eq!(rgba.len(), 1024 * 563 * 4);
    }
}
