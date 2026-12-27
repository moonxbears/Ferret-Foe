//! Pure-Rust 2D SDF candy-coated surface & sticker-book icon rasterizer, plus thin Godot
//! `ImageTexture` / `StyleBoxTexture` constructors for the Frizzy Foe toy-box UI.
//!
//! All rasterizers (`RgbaCanvas`, `PuffyPalette`, `StickerIcon`, `classify_stunt_popup_icon`)
//! are Godot-free, deterministic, and unit-tested under `cargo test`. Every sticker icon uses
//! warm espresso-brown (`#4A2C1A`) outlines rather than pure black, chunky rounded silhouettes,
//! saturated toy fills, and glossy white specular highlights.

use godot::builtin::{PackedByteArray, Side, Vector2};
use godot::classes::control::MouseFilter;
use godot::classes::image::Format as ImageFormat;
use godot::classes::texture_rect::{ExpandMode, StretchMode};
use godot::classes::{Image, ImageTexture, StyleBox, StyleBoxTexture, TextureRect};
use godot::obj::{NewAlloc as _, NewGd as _};
use godot::prelude::Gd;
use std::cell::RefCell;
use std::collections::HashMap;

/// Warm espresso-brown ink used for all sticker-book icon outlines (never pure black).
pub const STICKER_INK_RGB: [f32; 3] = [0x4A as f32 / 255.0, 0x2C as f32 / 255.0, 0x1A as f32 / 255.0];
/// Warm brown color used for soft blurred drop shadows beneath puffy vinyl surfaces.
pub const PUFFY_SHADOW_RGB: [f32; 3] = [0x5C as f32 / 255.0, 0x34 as f32 / 255.0, 0x18 as f32 / 255.0];
/// Pure crisp highlight white for glossy top arcs and specular dots.
const SPECULAR_WHITE_RGB: [f32; 3] = [1.0, 1.0, 1.0];
/// Warm milky-white container fill tint (`#FFFDF9`).
const MILKY_WHITE_RGB: [f32; 3] = [1.0, 0.992, 0.976];

/// Color stops defining a puffy 3D candy/vinyl surface.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PuffyPalette {
    /// Bright top surface color (just under the glossy arc).
    pub top: [f32; 3],
    /// Mid-body candy color.
    pub mid: [f32; 3],
    /// Lower body color.
    pub bot: [f32; 3],
    /// Darker molded bottom lip providing tactile 3D thickness.
    pub lip: [f32; 3],
    /// Warm outer rim stroke color.
    pub rim: [f32; 3],
}

/// 9-slice / exact-size geometry preset for puffy `StyleBoxTexture` surfaces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PuffyShape {
    /// Crisp preset for 22–36 px tall buttons, tabs, close pills, keybind pills, and mini-cards (`88×32`, pad `5`, radius `14`).
    SlimPill,
    /// Safe for 36–48 px tall pills and action buttons (`96×44`, pad `6`, radius `16`).
    CompactPill,
    /// Safe for 52 px+ cards, rows, and gadget slots (`112×76`, pad `5`, radius `14`).
    RoundedCard,
    /// Large modal board frame (`144×144`, pad `10`, radius `24`).
    ModalBoard,
    /// Exact pixel-matched texture (zero 9-slice stretch) for hero pills & active slots.
    ExactBox { w: u32, h: u32, pad: u32, radius: u32 },
}

/// Sticker-book icons rasterized with chunky silhouettes and warm espresso outlines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StickerIcon {
    // Top-left score & combo
    LightningBurst,
    ComboFlame,
    // Stunt popup mini icons
    PopupSodaCup,
    PopupBurger,
    PopupStar,
    PopupPaw,
    PopupWheel,
    // Top-right minimap & collectibles
    PawMapPin,
    Trophy,
    StuntRing,
    HoardDen,
    // Bottom-left 5 ability buttons (white silhouettes with warm brown outline)
    AbilityJump,
    AbilityCrouch,
    AbilityBite,
    AbilityAttack,
    AbilityRagdoll,
    // Bottom-right 7 gadget dock icons (`GearKind::ALL[0..7]`)
    GearRedSoloCup,
    GearRollerSkates,
    GearGoldenLadle,
    GearHardHat,
    GearSpaceHelmet,
    GearSodaJetpack,
    GearCaptainHat,
    // Active-state corner sparkle
    Sparkle,
}

impl StickerIcon {
    /// Complete ordered list of every icon variant (used in unit tests).
    pub const ALL: [Self; 24] = [
        Self::LightningBurst,
        Self::ComboFlame,
        Self::PopupSodaCup,
        Self::PopupBurger,
        Self::PopupStar,
        Self::PopupPaw,
        Self::PopupWheel,
        Self::PawMapPin,
        Self::Trophy,
        Self::StuntRing,
        Self::HoardDen,
        Self::AbilityJump,
        Self::AbilityCrouch,
        Self::AbilityBite,
        Self::AbilityAttack,
        Self::AbilityRagdoll,
        Self::GearRedSoloCup,
        Self::GearRollerSkates,
        Self::GearGoldenLadle,
        Self::GearHardHat,
        Self::GearSpaceHelmet,
        Self::GearSodaJetpack,
        Self::GearCaptainHat,
        Self::Sparkle,
    ];
}

/// Pure-Rust RGBA8 canvas with straight-alpha storage and Porter-Duff `source-over` blending.
#[derive(Debug, Clone)]
pub struct RgbaCanvas {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl RgbaCanvas {
    /// Allocates a fully transparent `width × height` RGBA8 canvas.
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            pixels: vec![0_u8; (width as usize) * (height as usize) * 4],
        }
    }

    /// Blends linear-ish sRGB color `rgb` with `alpha` (`0..=1`) onto pixel `(x, y)` using source-over.
    #[inline]
    pub fn blend(&mut self, x: u32, y: u32, rgb: [f32; 3], alpha: f32) {
        let sa = alpha.clamp(0.0, 1.0);
        if sa <= 0.001 || x >= self.width || y >= self.height {
            return;
        }
        let idx = ((y as usize) * (self.width as usize) + (x as usize)) * 4;
        let dr = self.pixels[idx] as f32 / 255.0;
        let dg = self.pixels[idx + 1] as f32 / 255.0;
        let db = self.pixels[idx + 2] as f32 / 255.0;
        let da = self.pixels[idx + 3] as f32 / 255.0;

        let out_a = sa + da * (1.0 - sa);
        if out_a <= 1.0e-5 {
            return;
        }
        let inv = 1.0 / out_a;
        let r = (rgb[0].clamp(0.0, 1.0) * sa + dr * da * (1.0 - sa)) * inv;
        let g = (rgb[1].clamp(0.0, 1.0) * sa + dg * da * (1.0 - sa)) * inv;
        let b = (rgb[2].clamp(0.0, 1.0) * sa + db * da * (1.0 - sa)) * inv;

        self.pixels[idx] = (r * 255.0).round() as u8;
        self.pixels[idx + 1] = (g * 255.0).round() as u8;
        self.pixels[idx + 2] = (b * 255.0).round() as u8;
        self.pixels[idx + 3] = (out_a * 255.0).round() as u8;
    }

    /// Reads the RGBA8 pixel at `(x, y)`.
    #[inline]
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let idx = ((y as usize) * (self.width as usize) + (x as usize)) * 4;
        [
            self.pixels[idx],
            self.pixels[idx + 1],
            self.pixels[idx + 2],
            self.pixels[idx + 3],
        ]
    }
}

// ---------------------------------------------------------------------------
// Analytic 2D SDF Primitives & Math Helpers
// ---------------------------------------------------------------------------

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[inline]
fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [lerp(a[0], b[0], t), lerp(a[1], b[1], t), lerp(a[2], b[2], t)]
}

#[inline]
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn coverage(sd: f32, aa: f32) -> f32 {
    (0.5 - sd / aa).clamp(0.0, 1.0)
}

#[inline]
fn grad3(top: [f32; 3], mid: [f32; 3], bot: [f32; 3], t: f32) -> [f32; 3] {
    let u = t.clamp(0.0, 1.0);
    if u < 0.5 {
        lerp3(top, mid, u * 2.0)
    } else {
        lerp3(mid, bot, (u - 0.5) * 2.0)
    }
}

#[inline]
fn sdf_circle(px: f32, py: f32, cx: f32, cy: f32, r: f32) -> f32 {
    (px - cx).hypot(py - cy) - r
}

/// Approximate isotropic SDF for an axis-aligned or rotated ellipse (normalized in `a, b` space).
#[inline]
fn sdf_ellipse(px: f32, py: f32, cx: f32, cy: f32, rx: f32, ry: f32, angle_rad: f32) -> f32 {
    let dx = px - cx;
    let dy = py - cy;
    let (s, c) = angle_rad.sin_cos();
    let lx = dx * c + dy * s;
    let ly = -dx * s + dy * c;
    let nx = lx / rx;
    let ny = ly / ry;
    let k0 = nx.hypot(ny);
    let k1 = (lx / (rx * rx)).hypot(ly / (ry * ry)).max(1.0e-5);
    k0 * (k0 - 1.0) / k1
}

#[inline]
fn sdf_rounded_box(px: f32, py: f32, cx: f32, cy: f32, hw: f32, hh: f32, r: f32) -> f32 {
    let cr = r.min(hw).min(hh).max(0.0);
    let qx = (px - cx).abs() - (hw - cr);
    let qy = (py - cy).abs() - (hh - cr);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - cr
}

#[inline]
fn sdf_capsule(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32, r: f32) -> f32 {
    let pax = px - ax;
    let pay = py - ay;
    let bax = bx - ax;
    let bay = by - ay;
    let h = ((pax * bax + pay * bay) / (bax * bax + bay * bay).max(1.0e-6)).clamp(0.0, 1.0);
    (pax - bax * h).hypot(pay - bay * h) - r
}

#[inline]
fn sdf_triangle(px: f32, py: f32, p0: (f32, f32), p1: (f32, f32), p2: (f32, f32)) -> f32 {
    let e0 = (p1.0 - p0.0, p1.1 - p0.1);
    let e1 = (p2.0 - p1.0, p2.1 - p1.1);
    let e2 = (p0.0 - p2.0, p0.1 - p2.1);
    let v0 = (px - p0.0, py - p0.1);
    let v1 = (px - p1.0, py - p1.1);
    let v2 = (px - p2.0, py - p2.1);

    let proj = |v: (f32, f32), e: (f32, f32)| -> (f32, f32) {
        let t = ((v.0 * e.0 + v.1 * e.1) / (e.0 * e.0 + e.1 * e.1).max(1.0e-6)).clamp(0.0, 1.0);
        (v.0 - e.0 * t, v.1 - e.1 * t)
    };
    let pq0 = proj(v0, e0);
    let pq1 = proj(v1, e1);
    let pq2 = proj(v2, e2);

    let s = (e0.0 * e2.1 - e0.1 * e2.0).signum();
    let d0 = pq0.0 * pq0.0 + pq0.1 * pq0.1;
    let d1 = pq1.0 * pq1.0 + pq1.1 * pq1.1;
    let d2 = pq2.0 * pq2.0 + pq2.1 * pq2.1;
    let m0 = s * (v0.0 * e0.1 - v0.1 * e0.0);
    let m1 = s * (v1.0 * e1.1 - v1.1 * e1.0);
    let m2 = s * (v2.0 * e2.1 - v2.1 * e2.0);

    let dist = d0.min(d1).min(d2).sqrt();
    let inside_sign = m0.min(m1).min(m2).signum();
    -dist * inside_sign
}

#[inline]
fn sdf_ring(px: f32, py: f32, cx: f32, cy: f32, r: f32, thickness: f32) -> f32 {
    (sdf_circle(px, py, cx, cy, r)).abs() - thickness * 0.5
}

#[inline]
fn sdf_star(
    px: f32,
    py: f32,
    cx: f32,
    cy: f32,
    outer_r: f32,
    inner_ratio: f32,
    points: u32,
) -> f32 {
    let dx = px - cx;
    let dy = py - cy;
    let r = dx.hypot(dy);
    let n = points.max(3) as f32;
    let sector = std::f32::consts::TAU / n;
    let half_sector = sector * 0.5;
    // Rotate so first tip points straight up (-Y).
    let mut ang = dy.atan2(dx) + std::f32::consts::FRAC_PI_2;
    ang = ((ang % sector) + sector) % sector;
    let fold = (ang - half_sector).abs();
    let p_outer = (0.0_f32, outer_r);
    let p_inner = (half_sector.sin() * outer_r * inner_ratio, half_sector.cos() * outer_r * inner_ratio);
    let q = (fold.sin() * r, fold.cos() * r);
    let ba = (p_inner.0 - p_outer.0, p_inner.1 - p_outer.1);
    let qa = (q.0 - p_outer.0, q.1 - p_outer.1);
    let t = ((qa.0 * ba.0 + qa.1 * ba.1) / (ba.0 * ba.0 + ba.1 * ba.1).max(1.0e-6)).clamp(0.0, 1.0);
    let dx_e = qa.0 - ba.0 * t;
    let dy_e = qa.1 - ba.1 * t;
    let dist = dx_e.hypot(dy_e);
    let cross = ba.0 * qa.1 - ba.1 * qa.0;
    if cross < 0.0 { -dist } else { dist }
}

/// Fills a single SDF shape with optional warm espresso outline, body color, and alpha.
#[inline]
fn paint_outlined(
    c: &mut RgbaCanvas,
    x: u32,
    y: u32,
    sd: f32,
    fill: [f32; 3],
    outline_rgb: [f32; 3],
    outline_w: f32,
    aa: f32,
) {
    let outer_a = coverage(sd - outline_w, aa);
    if outer_a > 0.0 {
        c.blend(x, y, outline_rgb, outer_a);
    }
    let inner_a = coverage(sd, aa);
    if inner_a > 0.0 {
        c.blend(x, y, fill, inner_a);
    }
}

/// Adds a gentle warm contact shadow ellipse beneath dock & collectible sticker icons.
#[inline]
fn paint_contact_shadow(c: &mut RgbaCanvas, x: u32, y: u32, px: f32, py: f32) {
    let sd_sh = sdf_ellipse(px, py, 32.0, 56.0, 16.0, 3.5, 0.0);
    if sd_sh < 2.2 {
        let t = 1.0 - (sd_sh.max(0.0) / 2.2).clamp(0.0, 1.0);
        c.blend(x, y, PUFFY_SHADOW_RGB, t * t * 0.24);
    }
}

/// Gentle top-to-bottom ivory gradient for slightly domed white ability decal silhouettes.
#[inline]
fn ability_ivory_grad(py: f32, height: u32) -> [f32; 3] {
    let vt = ((py - 10.0) / (height.saturating_sub(20).max(1) as f32)).clamp(0.0, 1.0);
    lerp3([1.0, 1.0, 0.99], [0.95, 0.91, 0.84], vt)
}

/// Adds a small tilted white glossy specular oval at `(cx, cy)`.
#[inline]
fn paint_specular_dot(
    c: &mut RgbaCanvas,
    x: u32,
    y: u32,
    px: f32,
    py: f32,
    cx: f32,
    cy: f32,
    rx: f32,
    ry: f32,
    angle: f32,
    alpha: f32,
    aa: f32,
) {
    let sd = sdf_ellipse(px, py, cx, cy, rx, ry, angle);
    let a = coverage(sd, aa) * alpha;
    if a > 0.0 {
        c.blend(x, y, SPECULAR_WHITE_RGB, a);
    }
}

// ---------------------------------------------------------------------------
// Puffy 3D Vinyl / Enamel Surface Rasterizers
// ---------------------------------------------------------------------------

/// Rasterizes a puffy candy-coated rounded box with warm drop shadow, molded bottom lip,
/// 3-stop top-to-bottom gradient, warm rim, thin inner white bevel, and curved glossy top arc.
pub fn rasterize_puffy_box(w: u32, h: u32, pad: u32, radius: u32, pal: PuffyPalette) -> RgbaCanvas {
    let tw = w + pad * 2;
    let th = h + pad * 2;
    let mut canvas = RgbaCanvas::new(tw, th);
    let cx = tw as f32 * 0.5;
    let cy = th as f32 * 0.5 - 1.0;
    let hw = (w as f32 * 0.5 - 1.0).max(2.0);
    let hh = (h as f32 * 0.5 - 2.0).max(2.0);
    let r = (radius as f32).min(hw).min(hh);
    let lip_drop = (h as f32 * 0.09).clamp(2.5, 4.5);
    let shadow_blur = (pad as f32 * 0.85).max(3.5);
    let shadow_off_y = lip_drop + 2.5;
    let body_top = cy - hh;
    let body_h = hh * 2.0;

    for y in 0..th {
        let py = y as f32 + 0.5;
        let vt = ((py - body_top) / body_h.max(1.0)).clamp(0.0, 1.0);
        let body_col = grad3(pal.top, pal.mid, pal.bot, vt);
        // Gloss arc fades smoothly across the top 38% of the box.
        let gloss_v = (1.0 - smoothstep(0.04, 0.40, vt)) * smoothstep(0.0, 0.06, vt);

        for x in 0..tw {
            let px = x as f32 + 0.5;

            // 1. Soft blurred warm-brown drop shadow.
            let sd_sh = sdf_rounded_box(px, py - shadow_off_y, cx, cy, hw + 0.4, hh + 0.4, r);
            if sd_sh < shadow_blur {
                let t = 1.0 - ((sd_sh + 1.5) / (shadow_blur + 1.5)).clamp(0.0, 1.0);
                canvas.blend(x, y, PUFFY_SHADOW_RGB, t * t * 0.42);
            }

            // 2. Darker molded 3D bottom lip (tactile vinyl grounding, no harsh black stroke).
            let sd_lip = sdf_rounded_box(px, py - lip_drop, cx, cy, hw + 0.2, hh, r);
            let sd_outer = sdf_rounded_box(px, py, cx, cy, hw, hh, r);
            let bottom_edge_col = lerp3(pal.lip, pal.rim, 0.38);
            let lip_rim_a = coverage(sd_lip - 1.0, 1.0);
            if lip_rim_a > 0.0 {
                canvas.blend(x, y, bottom_edge_col, lip_rim_a * 0.94);
            }
            let lip_fill_a = coverage(sd_lip, 1.0);
            if lip_fill_a > 0.0 {
                canvas.blend(x, y, pal.lip, lip_fill_a);
            }

            // 3. Soft luminous molded-vinyl outer rim (white/cream top fading into bottom lip).
            let rim_a = coverage(sd_outer - 1.0, 1.0);
            if rim_a > 0.0 {
                let top_rim_col = lerp3(pal.top, SPECULAR_WHITE_RGB, 0.62);
                let rim_col = lerp3(top_rim_col, bottom_edge_col, vt.powf(0.85));
                canvas.blend(x, y, rim_col, rim_a * 0.90);
            }

            // 4. Main candy gradient cap.
            let cap_a = coverage(sd_outer, 1.0);
            if cap_a > 0.0 {
                canvas.blend(x, y, body_col, cap_a);

                // Thin translucent white inner bevel hugging the perimeter.
                if sd_outer > -2.8 {
                    let bevel_a = (1.0 - smoothstep(-2.8, -0.9, sd_outer)) * cap_a;
                    let top_bias = lerp(0.32, 0.82, 1.0 - vt);
                    canvas.blend(x, y, SPECULAR_WHITE_RGB, bevel_a * top_bias * 0.60);
                }

                // Subtle warm lower bounce-light reflection just above the molded lip.
                if vt > 0.75 {
                    let bounce_v =
                        smoothstep(0.76, 0.96, vt) * (1.0 - smoothstep(0.96, 1.0, vt));
                    if bounce_v > 0.005 {
                        let inset_b = sdf_rounded_box(
                            px,
                            py,
                            cx,
                            cy,
                            hw - 2.6,
                            hh - 2.0,
                            (r - 2.0).max(1.0),
                        );
                        let bounce_mask = coverage(inset_b, 1.2);
                        let nx = ((px - cx) / hw.max(1.0)).abs();
                        let horiz_fade = 1.0 - smoothstep(0.60, 0.96, nx);
                        canvas.blend(
                            x,
                            y,
                            [1.0, 0.97, 0.86],
                            bounce_mask * bounce_v * horiz_fade * 0.22,
                        );
                    }
                }

                // Curved glossy top highlight band.
                if gloss_v > 0.005 {
                    let inset = sdf_rounded_box(px, py, cx, cy, hw - 2.4, hh - 2.2, (r - 2.2).max(1.0));
                    let gloss_mask = coverage(inset, 1.2);
                    // Taper slightly at the far left/right corners for a rounded vinyl curve.
                    let nx = ((px - cx) / hw.max(1.0)).abs();
                    let horiz_fade = 1.0 - smoothstep(0.66, 0.99, nx);
                    canvas.blend(x, y, SPECULAR_WHITE_RGB, gloss_mask * gloss_v * horiz_fade * 0.60);
                }

                // Small tilted upper-left specular jellybean glint matching circular domes.
                if w >= 64 && (24..=64).contains(&h) {
                    paint_specular_dot(
                        &mut canvas,
                        x,
                        y,
                        px,
                        py,
                        cx - hw + r * 0.65,
                        cy - hh + r * 0.42,
                        (r * 0.24).clamp(2.2, 4.2),
                        (r * 0.12).clamp(1.2, 2.2),
                        -0.45,
                        0.58,
                        1.0,
                    );
                }
            }
        }
    }

    canvas
}

/// Rasterizes a translucent milky-white rounded tray container with a crisp thin white edge
/// and soft warm drop shadow (used for the minimap frame, 7-slot gadget dock, and studio tray).
pub fn rasterize_milky_tray(
    w: u32,
    h: u32,
    pad: u32,
    radius: u32,
    fill_alpha: f32,
) -> RgbaCanvas {
    let tw = w + pad * 2;
    let th = h + pad * 2;
    let mut canvas = RgbaCanvas::new(tw, th);
    let cx = tw as f32 * 0.5;
    let cy = th as f32 * 0.5 - 1.0;
    let hw = (w as f32 * 0.5 - 1.0).max(2.0);
    let hh = (h as f32 * 0.5 - 1.0).max(2.0);
    let r = (radius as f32).min(hw).min(hh);
    let shadow_blur = (pad as f32 * 0.9).max(3.5);
    let body_top = cy - hh;
    let body_h = hh * 2.0;

    for y in 0..th {
        let py = y as f32 + 0.5;
        let vt = ((py - body_top) / body_h.max(1.0)).clamp(0.0, 1.0);
        for x in 0..tw {
            let px = x as f32 + 0.5;

            let sd_sh = sdf_rounded_box(px, py - 4.0, cx, cy, hw + 0.5, hh + 0.5, r);
            if sd_sh < shadow_blur {
                let t = 1.0 - ((sd_sh + 1.0) / (shadow_blur + 1.0)).clamp(0.0, 1.0);
                canvas.blend(x, y, PUFFY_SHADOW_RGB, t * t * 0.31);
            }

            let sd = sdf_rounded_box(px, py, cx, cy, hw, hh, r);
            let fill_a = coverage(sd, 1.0);
            if fill_a > 0.0 {
                let sheen = lerp(0.11, -0.03, vt);
                let a = (fill_alpha + sheen).clamp(0.0, 0.98) * fill_a;
                canvas.blend(x, y, MILKY_WHITE_RGB, a);

                // Subtle warm-caramel inner bevel line adds tactile depth beneath the white tray rim.
                let inner_lip = smoothstep(-4.8, -3.1, sd) * (1.0 - smoothstep(-2.4, -1.4, sd)) * fill_a;
                canvas.blend(x, y, [0.80, 0.70, 0.56], inner_lip * 0.32 * lerp(0.4, 1.0, vt));

                // Crisp pure-white outer rim hugging the translucent milky frame.
                let edge_band = smoothstep(-3.0, -1.5, sd) * fill_a;
                canvas.blend(x, y, SPECULAR_WHITE_RGB, edge_band * 0.95);
            }
        }
    }

    canvas
}

/// Rasterizes a plump, squeezable circular molded-vinyl button dome with soft drop shadow,
/// darker bottom lip, 3-stop vertical gradient, curved glossy crescent, and rim sheen.
pub fn rasterize_puffy_circle(diameter: u32, pad: u32, pal: PuffyPalette) -> RgbaCanvas {
    let total = diameter + pad * 2;
    let mut canvas = RgbaCanvas::new(total, total);
    let cx = total as f32 * 0.5;
    let cy = total as f32 * 0.5 - 1.5;
    let radius = (diameter as f32 * 0.5 - 1.2).max(4.0);
    let lip_drop = (diameter as f32 * 0.075).clamp(2.5, 5.0);
    let shadow_blur = (pad as f32 * 0.9).max(4.0);

    for y in 0..total {
        let py = y as f32 + 0.5;
        let vt = ((py - (cy - radius)) / (radius * 2.0)).clamp(0.0, 1.0);
        let body_col = grad3(pal.top, pal.mid, pal.bot, vt);

        for x in 0..total {
            let px = x as f32 + 0.5;

            // Soft warm drop shadow
            let sd_sh = sdf_circle(px, py - (lip_drop + 3.0), cx, cy, radius + 0.5);
            if sd_sh < shadow_blur {
                let t = 1.0 - ((sd_sh + 1.5) / (shadow_blur + 1.5)).clamp(0.0, 1.0);
                canvas.blend(x, y, PUFFY_SHADOW_RGB, t * t * 0.36);
            }

            // Darker molded lower lip (soft vinyl edge, no harsh dark stroke)
            let bottom_edge_col = lerp3(pal.bot, pal.lip, 0.55);
            let sd_lip = sdf_circle(px, py - lip_drop, cx, cy, radius);
            if coverage(sd_lip - 1.0, 1.0) > 0.0 {
                canvas.blend(x, y, bottom_edge_col, coverage(sd_lip - 1.0, 1.0) * 0.86);
            }
            if coverage(sd_lip, 1.0) > 0.0 {
                canvas.blend(x, y, pal.lip, coverage(sd_lip, 1.0));
            }

            // Soft luminous beveled outer rim (white/cream top fading to bottom lip)
            let sd = sdf_circle(px, py, cx, cy, radius);
            let outer_a = coverage(sd - 1.0, 1.0);
            if outer_a > 0.0 {
                let top_rim_col = lerp3(pal.top, SPECULAR_WHITE_RGB, 0.68);
                let rim_col = lerp3(top_rim_col, bottom_edge_col, vt.powf(0.85));
                canvas.blend(x, y, rim_col, outer_a * 0.92);
            }

            // Main candy dome
            let cap_a = coverage(sd, 1.0);
            if cap_a > 0.0 {
                canvas.blend(x, y, body_col, cap_a);

                // Inner crisp white rim highlight (stronger near top)
                if sd > -3.0 {
                    let rim_hi = (1.0 - smoothstep(-3.0, -0.9, sd)) * cap_a;
                    canvas.blend(x, y, SPECULAR_WHITE_RGB, rim_hi * lerp(0.85, 0.36, vt) * 0.72);
                }

                // Curved glossy specular dome crescent near the top
                let sd_gloss = sdf_ellipse(
                    px,
                    py,
                    cx,
                    cy - radius * 0.44,
                    radius * 0.68,
                    radius * 0.38,
                    0.0,
                );
                let gloss_a = coverage(sd_gloss, 1.6) * cap_a;
                if gloss_a > 0.0 {
                    let fade = 1.0 - smoothstep(cy - radius * 0.78, cy - radius * 0.06, py);
                    canvas.blend(x, y, SPECULAR_WHITE_RGB, gloss_a * (0.28 + 0.42 * fade));
                }

                // Tiny tilted specular jellybean dot
                paint_specular_dot(
                    &mut canvas,
                    x,
                    y,
                    px,
                    py,
                    cx - radius * 0.36,
                    cy - radius * 0.48,
                    radius * 0.16,
                    radius * 0.09,
                    -0.55,
                    0.72,
                    1.0,
                );
            }
        }
    }

    canvas
}

/// Rasterizes the glowing golden active-selection slot frame for the 7-slot gadget dock.
pub fn rasterize_active_gold_slot(size: u32, pad: u32) -> RgbaCanvas {
    let total = size + pad * 2;
    let mut canvas = RgbaCanvas::new(total, total);
    let cx = total as f32 * 0.5;
    let cy = total as f32 * 0.5;
    let hw = (size as f32 * 0.5 - 1.0).max(4.0);
    let r = (size as f32 * 0.24).clamp(6.0, 14.0);
    let glow_span = (pad as f32).max(5.0);

    let frame_top = [1.0, 0.96, 0.48];
    let frame_bot = [0.98, 0.68, 0.10];
    let inner_top = [1.0, 0.985, 0.88];
    let inner_bot = [1.0, 0.90, 0.52];
    let glow_rgb = [1.0, 0.86, 0.28];

    for y in 0..total {
        let py = y as f32 + 0.5;
        let vt = ((py - (cy - hw)) / (hw * 2.0)).clamp(0.0, 1.0);
        let frame_col = lerp3(frame_top, frame_bot, vt);
        let inner_col = lerp3(inner_top, inner_bot, vt);

        for x in 0..total {
            let px = x as f32 + 0.5;
            let sd_outer = sdf_rounded_box(px, py, cx, cy, hw + 1.2, hw + 1.2, r + 1.0);

            // Soft warm drop shadow beneath the lifted active golden bezel.
            let sd_sh = sdf_rounded_box(px, py - 3.5, cx, cy, hw + 1.0, hw + 1.0, r + 1.0);
            if sd_sh < glow_span {
                let t = 1.0 - ((sd_sh + 1.0) / (glow_span + 1.0)).clamp(0.0, 1.0);
                canvas.blend(x, y, PUFFY_SHADOW_RGB, t * t * 0.30);
            }

            // Radiant golden halo around active slot
            if sd_outer < glow_span {
                let t = 1.0 - (sd_outer.max(0.0) / glow_span).clamp(0.0, 1.0);
                canvas.blend(x, y, glow_rgb, t * t * 0.86);
            }

            // Soft luminous molded golden-amber rim + bright frame
            let rim_a = coverage(sd_outer - 1.0, 1.0);
            if rim_a > 0.0 {
                let rim_col = lerp3([1.0, 0.97, 0.76], [0.84, 0.52, 0.07], vt);
                canvas.blend(x, y, rim_col, rim_a * 0.96);
            }
            let frame_a = coverage(sd_outer, 1.0);
            if frame_a > 0.0 {
                canvas.blend(x, y, frame_col, frame_a);
            }

            // Bright warm-cream inner recess + crisp white-gold separator ring
            let sd_inner = sdf_rounded_box(px, py, cx, cy, hw - 3.0, hw - 3.0, (r - 2.6).max(3.0));
            let inner_a = coverage(sd_inner, 1.0);
            if inner_a > 0.0 {
                canvas.blend(x, y, inner_col, inner_a);
            }
            let sep_a = coverage(sd_inner.abs() - 0.65, 1.0);
            if sep_a > 0.0 {
                canvas.blend(x, y, [1.0, 0.99, 0.88], sep_a * 0.72);
            }

            // Crisp top specular highlight along the golden frame
            let gloss_v = (1.0 - smoothstep(0.02, 0.34, vt)) * frame_a;
            if gloss_v > 0.01 {
                canvas.blend(x, y, SPECULAR_WHITE_RGB, gloss_v * 0.50);
            }

            // Crisp top-corner white specular glints on the golden rim
            paint_specular_dot(
                &mut canvas,
                x,
                y,
                px,
                py,
                cx - hw + r * 0.55,
                cy - hw + r * 0.35,
                3.2,
                1.6,
                -0.65,
                0.85,
                1.0,
            );
            paint_specular_dot(
                &mut canvas,
                x,
                y,
                px,
                py,
                cx + hw - r * 0.55,
                cy - hw + r * 0.35,
                2.8,
                1.4,
                0.65,
                0.78,
                1.0,
            );
        }
    }

    canvas
}

/// Rasterizes a subtle rounded glass-gloss sheen overlay for the top edge of the minimap.
pub fn rasterize_minimap_sheen(w: u32, h: u32, radius: u32) -> RgbaCanvas {
    let mut canvas = RgbaCanvas::new(w, h);
    let cx = w as f32 * 0.5;
    let cy = h as f32 * 0.5;
    let hw = w as f32 * 0.5;
    let hh = h as f32 * 0.5;
    let r = (radius as f32).min(hw).min(hh);

    for y in 0..h {
        let py = y as f32 + 0.5;
        let vt = py / h as f32;
        for x in 0..w {
            let px = x as f32 + 0.5;
            let sd = sdf_rounded_box(px, py, cx, cy, hw, hh, r);
            let mask = coverage(sd, 1.0);
            if mask <= 0.0 {
                continue;
            }
            // Curved top gloss sheen
            let curve = (1.0 - ((px - cx) / hw).powi(2)).max(0.0);
            let top_gloss = (1.0 - smoothstep(0.0, 0.24 + 0.12 * curve, vt)) * 0.22;
            // Subtle crisp inner white rim
            let inner_rim = smoothstep(-2.4, -0.6, sd) * 0.55;
            canvas.blend(x, y, SPECULAR_WHITE_RGB, (top_gloss + inner_rim).min(0.65) * mask);
        }
    }

    canvas
}

// ---------------------------------------------------------------------------
// Sticker-Book Icon Classification & Rasterizer
// ---------------------------------------------------------------------------

/// Deterministically selects a compact sticker-book icon matching a stunt popup label.
pub fn classify_stunt_popup_icon(label: &str) -> StickerIcon {
    let lower = label.to_ascii_lowercase();
    let has_any = |words: &[&str]| words.iter().any(|w| lower.contains(w));
    if has_any(&[
        "burger", "pie", "pizza", "apple", "picnic", "food", "grill", "toast", "snack", "cake",
    ]) {
        StickerIcon::PopupBurger
    } else if has_any(&[
        "cup", "soda", "coffee", "drink", "barrel", "can", "milk", "bottle", "cider", "mug",
    ]) {
        StickerIcon::PopupSodaCup
    } else if has_any(&[
        "car", "truck", "bike", "bmx", "skate", "scooter", "vehicle", "ram", "drift", "trick",
        "wheel", "ride",
    ]) {
        StickerIcon::PopupWheel
    } else if has_any(&[
        "trophy", "quest", "challenge", "race", "medal", "crown", "champion", "win",
    ]) {
        StickerIcon::Trophy
    } else if has_any(&[
        "flop", "ragdoll", "dook", "hoard", "bite", "bonk", "npc", "slap", "yeet", "stashed",
    ]) {
        StickerIcon::PopupPaw
    } else {
        StickerIcon::PopupStar
    }
}

/// Returns the default pixel resolution suited to `icon`.
#[inline]
pub const fn icon_size_px(icon: StickerIcon) -> (u32, u32) {
    match icon {
        StickerIcon::PawMapPin => (56, 68),
        StickerIcon::Sparkle => (40, 40),
        StickerIcon::LightningBurst | StickerIcon::ComboFlame => (72, 72),
        _ => (64, 64),
    }
}

/// Rasterizes any [`StickerIcon`] into a crisp anti-aliased RGBA8 canvas using warm espresso outlines.
pub fn rasterize_sticker_icon(icon: StickerIcon) -> RgbaCanvas {
    let (w, h) = icon_size_px(icon);
    let mut c = RgbaCanvas::new(w, h);
    let ink = STICKER_INK_RGB;
    let s = w as f32 / 64.0;
    let aa = 1.0_f32;

    match icon {
        StickerIcon::LightningBurst => draw_lightning_burst(&mut c, ink, aa),
        StickerIcon::ComboFlame => draw_combo_flame(&mut c, ink, aa),
        StickerIcon::PopupSodaCup => draw_soda_cup(&mut c, ink, aa),
        StickerIcon::PopupBurger => draw_burger(&mut c, ink, aa),
        StickerIcon::PopupStar => draw_popup_star(&mut c, ink, aa),
        StickerIcon::PopupPaw => draw_popup_paw(&mut c, ink, aa),
        StickerIcon::PopupWheel => draw_popup_wheel(&mut c, ink, aa),
        StickerIcon::PawMapPin => draw_paw_map_pin(&mut c, ink, aa),
        StickerIcon::Trophy => draw_trophy(&mut c, ink, aa),
        StickerIcon::StuntRing => draw_stunt_ring(&mut c, ink, aa),
        StickerIcon::HoardDen => draw_hoard_den(&mut c, ink, aa),
        StickerIcon::AbilityJump => draw_ability_jump(&mut c, ink, aa),
        StickerIcon::AbilityCrouch => draw_ability_crouch(&mut c, ink, aa),
        StickerIcon::AbilityBite => draw_ability_bite(&mut c, ink, aa),
        StickerIcon::AbilityAttack => draw_ability_attack(&mut c, ink, aa),
        StickerIcon::AbilityRagdoll => draw_ability_ragdoll(&mut c, ink, aa),
        StickerIcon::GearRedSoloCup => draw_gear_solo_cup(&mut c, ink, aa),
        StickerIcon::GearRollerSkates => draw_gear_roller_skates(&mut c, ink, aa),
        StickerIcon::GearGoldenLadle => draw_gear_golden_ladle(&mut c, ink, aa),
        StickerIcon::GearHardHat => draw_gear_hard_hat(&mut c, ink, aa),
        StickerIcon::GearSpaceHelmet => draw_gear_space_helmet(&mut c, ink, aa),
        StickerIcon::GearSodaJetpack => draw_gear_soda_jetpack(&mut c, ink, aa),
        StickerIcon::GearCaptainHat => draw_gear_captain_hat(&mut c, ink, aa),
        StickerIcon::Sparkle => draw_sparkle(&mut c, aa),
    }
    let _ = s;
    c
}

fn draw_lightning_burst(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    let cx = c.width as f32 * 0.5;
    let cy = c.height as f32 * 0.5;
    let bolt_top = (cx + 4.0, cy - 22.0);
    let bolt_l1 = (cx - 12.0, cy + 2.0);
    let bolt_m1 = (cx + 1.0, cy + 2.0);
    let bolt_bot = (cx - 5.0, cy + 23.0);
    let bolt_r1 = (cx + 13.0, cy - 3.0);
    let bolt_m2 = (cx + 1.0, cy - 3.0);

    for y in 0..c.height {
        let py = y as f32 + 0.5;
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            // Deeper golden-orange starburst outer rays so the bright bolt pops on gold
            let sd_star = sdf_star(px, py, cx, cy, 31.0, 0.62, 10);
            let burst_col = lerp3([1.0, 0.80, 0.22], [0.95, 0.48, 0.06], (py / c.height as f32).clamp(0.0, 1.0));
            paint_outlined(c, x, y, sd_star, burst_col, ink, 2.2, aa);

            // Inner glowing yellow-white bolt
            let sd_t1 = sdf_triangle(px, py, bolt_top, bolt_l1, bolt_m2);
            let sd_t2 = sdf_triangle(px, py, bolt_l1, bolt_m1, bolt_m2);
            let sd_t3 = sdf_triangle(px, py, bolt_m1, bolt_r1, bolt_m2);
            let sd_t4 = sdf_triangle(px, py, bolt_m1, bolt_bot, bolt_r1);
            let sd_bolt = sd_t1.min(sd_t2).min(sd_t3).min(sd_t4);
            let bolt_col = lerp3([1.0, 1.0, 0.86], [1.0, 0.90, 0.28], ((py - 12.0) / 46.0).clamp(0.0, 1.0));
            paint_outlined(c, x, y, sd_bolt, bolt_col, ink, 1.9, aa);
        }
    }
}

fn draw_combo_flame(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    let cx = c.width as f32 * 0.5;
    let cy = c.height as f32 * 0.5 + 4.0;

    for y in 0..c.height {
        let py = y as f32 + 0.5;
        let vt = (py / c.height as f32).clamp(0.0, 1.0);
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            // Chunky teardrop flame built from lower bulb + upper curved licks
            let bulb = sdf_circle(px, py, cx, cy + 5.0, 20.5);
            let lick_main = sdf_triangle(
                px,
                py,
                (cx - 2.0, cy - 30.0),
                (cx - 20.0, cy + 8.0),
                (cx + 18.0, cy + 8.0),
            );
            let lick_right = sdf_triangle(
                px,
                py,
                (cx + 16.0, cy - 18.0),
                (cx + 1.0, cy + 8.0),
                (cx + 21.0, cy + 10.0),
            );
            let lick_left = sdf_triangle(
                px,
                py,
                (cx - 17.0, cy - 12.0),
                (cx - 21.0, cy + 10.0),
                (cx - 2.0, cy + 8.0),
            );
            let sd_outer = bulb.min(lick_main).min(lick_right).min(lick_left) - 1.5;
            let outer_col = grad3([1.0, 0.72, 0.16], [1.0, 0.42, 0.10], [0.92, 0.20, 0.12], vt);
            paint_outlined(c, x, y, sd_outer, outer_col, ink, 2.3, aa);

            // Inner golden flame core
            let in_bulb = sdf_circle(px, py, cx, cy + 9.0, 11.2);
            let in_tip = sdf_triangle(
                px,
                py,
                (cx - 1.0, cy - 10.0),
                (cx - 11.0, cy + 10.0),
                (cx + 10.5, cy + 10.0),
            );
            let sd_inner = in_bulb.min(in_tip);
            let inner_col = lerp3([1.0, 0.99, 0.72], [1.0, 0.80, 0.18], (vt - 0.3).clamp(0.0, 1.0));
            if coverage(sd_inner, aa) > 0.0 {
                c.blend(x, y, inner_col, coverage(sd_inner, aa));
            }
            paint_specular_dot(c, x, y, px, py, cx - 8.5, cy + 2.0, 3.0, 5.2, 0.35, 0.85, aa);
        }
    }
}

fn draw_soda_cup(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            // Bendy straw
            let sd_straw = sdf_capsule(px, py, 33.0, 19.0, 37.0, 8.0, 2.8)
                .min(sdf_capsule(px, py, 37.0, 8.0, 44.0, 7.0, 2.8));
            paint_outlined(c, x, y, sd_straw, [0.98, 0.94, 0.90], ink, 2.0, aa);

            // Tapered red cup body
            let t = ((py - 20.0) / 36.0).clamp(0.0, 1.0);
            let hw = lerp(16.0, 11.5, t);
            let sd_cup = sdf_rounded_box(px, py, 31.0, 38.0, hw, 18.0, 4.5);
            let cup_col = lerp3([1.0, 0.34, 0.30], [0.82, 0.12, 0.18], ((px - 18.0) / 28.0).clamp(0.0, 1.0));
            paint_outlined(c, x, y, sd_cup, cup_col, ink, 2.3, aa);

            // White diagonal cup stripe
            if sd_cup < -1.0 && py > 31.0 && py < 44.0 {
                c.blend(x, y, [1.0, 0.97, 0.92], coverage(sd_cup + 1.0, aa) * 0.88);
            }

            // Rounded white lid
            let sd_lid = sdf_rounded_box(px, py, 31.0, 19.0, 18.5, 4.6, 3.8);
            paint_outlined(c, x, y, sd_lid, [0.99, 0.98, 0.95], ink, 2.2, aa);
            paint_specular_dot(c, x, y, px, py, 22.0, 34.0, 2.5, 5.5, 0.12, 0.72, aa);
        }
    }
}

fn draw_burger(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            // Bottom bun
            let sd_bot = sdf_rounded_box(px, py, 32.0, 48.0, 21.0, 6.2, 5.5);
            paint_outlined(c, x, y, sd_bot, [0.90, 0.60, 0.24], ink, 2.2, aa);

            // Patty
            let sd_patty = sdf_rounded_box(px, py, 32.0, 40.0, 22.0, 5.0, 4.5);
            paint_outlined(c, x, y, sd_patty, [0.49, 0.25, 0.14], ink, 2.1, aa);

            // Cheese slice dipping slightly
            let sd_cheese = sdf_rounded_box(px, py, 32.0, 35.5, 22.2, 3.0, 2.0)
                .min(sdf_triangle(px, py, (28.0, 36.0), (42.0, 36.0), (35.0, 44.0)));
            paint_outlined(c, x, y, sd_cheese, [1.0, 0.80, 0.16], ink, 1.8, aa);

            // Wavy green lettuce
            let wave = (px * 0.42).sin() * 2.2;
            let sd_lettuce = sdf_rounded_box(px, py + wave, 32.0, 31.5, 23.0, 3.2, 2.8);
            paint_outlined(c, x, y, sd_lettuce, [0.40, 0.80, 0.26], ink, 1.9, aa);

            // Puffy top sesame bun
            let sd_top = sdf_ellipse(px, py, 32.0, 26.5, 22.0, 14.5, 0.0)
                .max(py - 29.0);
            let bun_col = lerp3([1.0, 0.80, 0.36], [0.89, 0.56, 0.20], ((py - 12.0) / 18.0).clamp(0.0, 1.0));
            paint_outlined(c, x, y, sd_top, bun_col, ink, 2.3, aa);

            // Sesame seeds + glossy bun highlight
            for (sx, sy, ang) in [(24.0, 19.0, -0.3), (32.5, 16.8, 0.1), (40.5, 20.0, 0.4)] {
                let sd_s = sdf_ellipse(px, py, sx, sy, 2.2, 1.2, ang);
                if coverage(sd_s, aa) > 0.0 {
                    c.blend(x, y, [1.0, 0.96, 0.80], coverage(sd_s, aa));
                }
            }
            paint_specular_dot(c, x, y, px, py, 20.0, 22.5, 4.2, 2.0, -0.45, 0.55, aa);
        }
    }
}

fn draw_popup_star(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        let vt = (py / c.height as f32).clamp(0.0, 1.0);
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            let sd = sdf_star(px, py, 32.0, 33.0, 25.0, 0.48, 5) - 1.2;
            let col = grad3([1.0, 0.96, 0.42], [1.0, 0.78, 0.16], [0.92, 0.56, 0.08], vt);
            paint_outlined(c, x, y, sd, col, ink, 2.4, aa);
            paint_specular_dot(c, x, y, px, py, 26.5, 24.5, 4.2, 2.2, -0.5, 0.72, aa);
        }
    }
}

fn draw_popup_paw(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    let pads = [
        (32.0, 39.0, 12.5, 10.5, 0.0),
        (16.0, 26.0, 6.2, 7.6, -0.35),
        (27.0, 17.5, 6.0, 8.0, -0.10),
        (38.5, 17.5, 6.0, 8.0, 0.12),
        (48.5, 26.5, 6.2, 7.6, 0.35),
    ];
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            let mut sd = f32::INFINITY;
            for (cx, cy, rx, ry, ang) in pads {
                sd = sd.min(sdf_ellipse(px, py, cx, cy, rx, ry, ang));
            }
            let col = lerp3([1.0, 0.62, 0.76], [0.94, 0.34, 0.56], (py / 56.0).clamp(0.0, 1.0));
            paint_outlined(c, x, y, sd, col, ink, 2.3, aa);
            paint_specular_dot(c, x, y, px, py, 28.0, 34.5, 4.0, 2.2, -0.3, 0.68, aa);
        }
    }
}

fn draw_popup_wheel(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            let sd_tire = sdf_circle(px, py, 32.0, 32.0, 23.0);
            paint_outlined(c, x, y, sd_tire, [0.36, 0.32, 0.34], ink, 2.4, aa);
            let sd_rim = sdf_circle(px, py, 32.0, 32.0, 13.0);
            paint_outlined(c, x, y, sd_rim, [0.97, 0.95, 0.90], ink, 1.9, aa);
            let sd_hub = sdf_circle(px, py, 32.0, 32.0, 5.2);
            paint_outlined(c, x, y, sd_hub, [1.0, 0.78, 0.22], ink, 1.6, aa);
            paint_specular_dot(c, x, y, px, py, 23.0, 19.0, 5.0, 2.4, -0.65, 0.55, aa);
        }
    }
}

fn draw_paw_map_pin(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    let cx = c.width as f32 * 0.5;
    let cy = 24.0;
    let pads = [
        (cx, cy + 4.5, 6.2, 5.0, 0.0),
        (cx - 7.8, cy - 2.0, 3.0, 3.6, -0.35),
        (cx - 2.5, cy - 6.2, 2.9, 3.8, -0.10),
        (cx + 3.0, cy - 6.0, 2.9, 3.8, 0.12),
        (cx + 8.0, cy - 1.8, 3.0, 3.6, 0.35),
    ];

    for y in 0..c.height {
        let py = y as f32 + 0.5;
        let vt = (py / c.height as f32).clamp(0.0, 1.0);
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            // Soft shadow ellipse under pin tip
            let sd_sh = sdf_ellipse(px, py, cx, 61.5, 11.0, 3.5, 0.0);
            if sd_sh < 3.0 {
                let t = 1.0 - (sd_sh.max(0.0) / 3.0).clamp(0.0, 1.0);
                c.blend(x, y, PUFFY_SHADOW_RGB, t * t * 0.38);
            }

            // Teardrop pin body with crisp white outer sticker-rim halo around espresso outline
            let head = sdf_circle(px, py, cx, cy, 19.0);
            let tail = sdf_triangle(px, py, (cx - 17.0, cy + 8.5), (cx + 17.0, cy + 8.5), (cx, 59.5));
            let sd_pin = head.min(tail);
            let white_halo_a = coverage(sd_pin - 4.0, aa);
            if white_halo_a > 0.0 {
                c.blend(x, y, [1.0, 0.995, 0.98], white_halo_a);
            }
            let pin_col = grad3([1.0, 0.38, 0.34], [0.96, 0.19, 0.22], [0.76, 0.10, 0.16], vt);
            paint_outlined(c, x, y, sd_pin, pin_col, ink, 2.2, aa);

            // Crisp white inner circle + red paw? Reference uses white paw-print directly on glossy red pin!
            let mut sd_paw = f32::INFINITY;
            for (px0, py0, rx, ry, ang) in pads {
                sd_paw = sd_paw.min(sdf_ellipse(px, py, px0, py0, rx, ry, ang));
            }
            if coverage(sd_paw, aa) > 0.0 {
                c.blend(x, y, [1.0, 0.99, 0.96], coverage(sd_paw, aa));
            }

            // Top glossy sheen dot
            paint_specular_dot(c, x, y, px, py, cx - 10.5, cy - 11.5, 4.5, 2.4, -0.65, 0.72, aa);
        }
    }
}

fn draw_trophy(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            paint_contact_shadow(c, x, y, px, py);
            // Side handles
            let lh = sdf_ring(px, py, 16.0, 23.0, 8.5, 4.2);
            let rh = sdf_ring(px, py, 48.0, 23.0, 8.5, 4.2);
            paint_outlined(c, x, y, lh.min(rh), [0.97, 0.74, 0.16], ink, 2.1, aa);

            // Pedestal base
            let stem = sdf_rounded_box(px, py, 32.0, 44.0, 4.6, 8.5, 2.5);
            let base = sdf_rounded_box(px, py, 32.0, 52.0, 14.5, 4.8, 3.2);
            paint_outlined(c, x, y, stem, [0.90, 0.62, 0.12], ink, 2.1, aa);
            paint_outlined(c, x, y, base, [0.76, 0.44, 0.12], ink, 2.2, aa);

            // Cup bowl
            let t = ((py - 11.0) / 28.0).clamp(0.0, 1.0);
            let hw = lerp(17.5, 10.0, t * t);
            let bowl = sdf_rounded_box(px, py, 32.0, 25.0, hw, 14.0, 9.0);
            let gold = grad3([1.0, 0.94, 0.44], [1.0, 0.76, 0.16], [0.90, 0.56, 0.08], t);
            paint_outlined(c, x, y, bowl, gold, ink, 2.4, aa);

            // Top rim ellipse
            let rim = sdf_rounded_box(px, py, 32.0, 12.0, 18.0, 3.5, 3.0);
            paint_outlined(c, x, y, rim, [1.0, 0.95, 0.48], ink, 2.0, aa);
            paint_specular_dot(c, x, y, px, py, 22.5, 22.5, 3.0, 6.2, 0.18, 0.78, aa);
        }
    }
}

fn draw_stunt_ring(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        let vt = (py / c.height as f32).clamp(0.0, 1.0);
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            paint_contact_shadow(c, x, y, px, py);
            // Chunky angled golden hoop ring (donut) matching reference counter icon
            let outer = sdf_ellipse(px, py, 32.0, 32.0, 21.5, 23.0, -0.25);
            let inner = sdf_ellipse(px, py, 32.0, 32.0, 11.5, 12.5, -0.25);
            let sd = outer.max(-inner);
            let col = grad3([1.0, 0.95, 0.46], [1.0, 0.78, 0.16], [0.92, 0.56, 0.08], vt);
            paint_outlined(c, x, y, sd, col, ink, 2.4, aa);
            paint_specular_dot(c, x, y, px, py, 21.0, 18.5, 5.2, 2.5, -0.78, 0.80, aa);
        }
    }
}

fn draw_hoard_den(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            paint_contact_shadow(c, x, y, px, py);
            // Grassy green base tufts flanking mound
            let g_l = sdf_ellipse(px, py, 14.0, 48.0, 8.0, 5.2, -0.2);
            let g_r = sdf_ellipse(px, py, 50.0, 48.0, 8.0, 5.2, 0.2);
            paint_outlined(c, x, y, g_l.min(g_r), [0.46, 0.82, 0.26], ink, 2.0, aa);

            // Rounded earthy mound
            let mound = sdf_ellipse(px, py, 32.0, 45.0, 24.0, 26.0, 0.0).max(py - 51.0);
            let mound_col = lerp3([0.76, 0.54, 0.30], [0.55, 0.34, 0.17], ((py - 19.0) / 32.0).clamp(0.0, 1.0));
            paint_outlined(c, x, y, mound, mound_col, ink, 2.3, aa);

            // Cozy dark-brown arched cave mouth
            let cave = sdf_ellipse(px, py, 32.0, 48.5, 11.5, 14.5, 0.0).max(py - 50.5);
            paint_outlined(c, x, y, cave, [0.27, 0.15, 0.08], ink, 1.6, aa);

            paint_specular_dot(c, x, y, px, py, 21.5, 29.5, 5.0, 2.6, -0.6, 0.52, aa);
        }
    }
}

fn draw_ability_jump(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        let white = ability_ivory_grad(py, c.height);
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            // Coiled spring arcs at bottom
            let ring1 = sdf_ellipse(px, py, 32.0, 50.0, 17.5, 5.5, 0.0).abs() - 2.6;
            let ring2 = sdf_ellipse(px, py, 32.0, 42.5, 14.5, 4.8, 0.0).abs() - 2.6;
            paint_outlined(c, x, y, ring1.min(ring2), white, ink, 2.0, aa);

            // Chunky upward arrow
            let shaft = sdf_rounded_box(px, py, 32.0, 31.0, 6.8, 12.0, 3.0);
            let head = sdf_triangle(px, py, (32.0, 9.0), (14.5, 28.0), (49.5, 28.0)) - 1.5;
            paint_outlined(c, x, y, shaft.min(head), white, ink, 2.3, aa);
        }
    }
}

fn draw_ability_crouch(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        let white = ability_ivory_grad(py, c.height);
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            // Bold, clean rounded tunnel arch for crisp legibility at 28×28 px.
            let arch_outer = sdf_rounded_box(px, py, 32.0, 32.0, 23.0, 21.0, 21.0).max(py - 51.5);
            let arch_inner = sdf_rounded_box(px, py, 32.0, 37.5, 13.5, 15.5, 13.0).max(py - 53.5);
            let arch = arch_outer.max(-arch_inner);
            paint_outlined(c, x, y, arch, white, ink, 2.3, aa);

            // Sleeker, bolder tucked white ferret silhouette passing through the arch.
            let body = sdf_ellipse(px, py, 30.0, 42.5, 15.0, 8.2, -0.04);
            let head = sdf_circle(px, py, 42.5, 37.5, 7.2);
            let ear = sdf_circle(px, py, 38.2, 30.6, 3.3);
            let tail = sdf_capsule(px, py, 18.0, 44.0, 9.5, 41.2, 3.8);
            paint_outlined(c, x, y, body.min(head).min(ear).min(tail), white, ink, 2.2, aa);

            // Crisp eye & nose dots.
            let eye = sdf_circle(px, py, 44.6, 36.2, 1.9);
            let nose = sdf_circle(px, py, 49.0, 38.6, 1.6);
            if coverage(eye.min(nose), aa) > 0.0 {
                c.blend(x, y, ink, coverage(eye.min(nose), aa));
            }
        }
    }
}

fn draw_ability_bite(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        let white = ability_ivory_grad(py, c.height);
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            // Side-profile chomping snout / hinged open jaws silhouette
            let hinge = sdf_circle(px, py, 16.0, 34.0, 9.5);
            let upper_snout = sdf_capsule(px, py, 17.0, 29.0, 49.0, 19.5, 7.6);
            let upper_tip = sdf_circle(px, py, 48.0, 20.5, 7.2);
            let lower_jaw = sdf_capsule(px, py, 17.0, 39.5, 47.0, 48.5, 6.2);
            let lower_tip = sdf_circle(px, py, 46.5, 48.0, 5.8);
            let snout = hinge.min(upper_snout).min(upper_tip).min(lower_jaw).min(lower_tip);

            // 5 cute chunky triangular fangs (3 upper, 2 lower)
            let f1 = sdf_triangle(px, py, (29.0, 28.0), (35.5, 25.2), (34.5, 34.0));
            let f2 = sdf_triangle(px, py, (36.8, 25.2), (43.2, 22.8), (42.5, 31.8));
            let f3 = sdf_triangle(px, py, (44.5, 22.5), (50.8, 20.5), (50.2, 29.8));
            let f4 = sdf_triangle(px, py, (30.5, 41.5), (37.0, 43.2), (34.5, 35.8));
            let f5 = sdf_triangle(px, py, (39.0, 44.2), (45.8, 46.0), (43.5, 37.8));
            let sd = snout.min(f1).min(f2).min(f3).min(f4).min(f5);
            paint_outlined(c, x, y, sd, white, ink, 2.2, aa);

            // Cute subtle nostril dot on top snout
            let nostril = sdf_ellipse(px, py, 46.5, 16.2, 1.8, 1.2, -0.35);
            if coverage(nostril, aa) > 0.0 {
                c.blend(x, y, ink, coverage(nostril, aa));
            }
        }
    }
}

fn draw_ability_attack(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        let white = ability_ivory_grad(py, c.height);
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            // Comic impact starburst
            let sd = sdf_star(px, py, 32.0, 32.0, 25.5, 0.42, 8) - 1.0;
            paint_outlined(c, x, y, sd, white, ink, 2.3, aa);
            paint_specular_dot(c, x, y, px, py, 27.0, 26.0, 4.0, 2.5, -0.4, 0.85, aa);
        }
    }
}

fn draw_ability_ragdoll(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        let white = ability_ivory_grad(py, c.height);
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            let head = sdf_circle(px, py, 37.0, 17.0, 7.6);
            let torso = sdf_capsule(px, py, 33.5, 25.5, 28.0, 38.5, 6.2);
            let arm_l = sdf_capsule(px, py, 30.0, 28.0, 16.0, 20.5, 4.2);
            let arm_r = sdf_capsule(px, py, 35.5, 29.0, 49.0, 33.5, 4.2);
            let leg_l = sdf_capsule(px, py, 26.0, 39.0, 17.5, 51.0, 4.5);
            let leg_r = sdf_capsule(px, py, 31.0, 39.0, 42.5, 50.0, 4.5);
            let sd = head.min(torso).min(arm_l).min(arm_r).min(leg_l).min(leg_r);
            paint_outlined(c, x, y, sd, white, ink, 2.2, aa);

            // Cute surprised eyes & mouth
            let e1 = sdf_circle(px, py, 34.8, 16.2, 1.3);
            let e2 = sdf_circle(px, py, 39.6, 15.6, 1.3);
            let m = sdf_circle(px, py, 37.6, 19.8, 1.5);
            if coverage(e1.min(e2).min(m), aa) > 0.0 {
                c.blend(x, y, ink, coverage(e1.min(e2).min(m), aa));
            }
        }
    }
}

fn draw_gear_solo_cup(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            paint_contact_shadow(c, x, y, px, py);
            let t = ((py - 12.0) / 42.0).clamp(0.0, 1.0);
            let hw = lerp(17.5, 11.5, t);
            let sd_cup = sdf_rounded_box(px, py, 32.0, 34.0, hw, 21.0, 4.0);
            let cup_col = lerp3([1.0, 0.30, 0.28], [0.80, 0.10, 0.14], ((px - 16.0) / 32.0).clamp(0.0, 1.0));
            paint_outlined(c, x, y, sd_cup, cup_col, ink, 2.4, aa);
            // Crisp white rim lip
            let rim = sdf_rounded_box(px, py, 32.0, 13.0, 19.0, 3.6, 3.2);
            paint_outlined(c, x, y, rim, [0.99, 0.98, 0.95], ink, 2.2, aa);
            // Subtle molded ribs
            if sd_cup < -2.0 && ((py - 28.0).abs() < 1.4 || (py - 36.0).abs() < 1.4) {
                c.blend(x, y, [1.0, 0.95, 0.90], 0.32 * coverage(sd_cup + 2.0, aa));
            }
            paint_specular_dot(c, x, y, px, py, 22.0, 29.0, 2.6, 7.0, 0.12, 0.72, aa);
        }
    }
}

fn draw_gear_roller_skates(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    let wheels = [(18.5, 49.0), (31.5, 49.0), (44.5, 49.0)];
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            paint_contact_shadow(c, x, y, px, py);
            // Coral-pink skate wheels
            for (wx, wy) in wheels {
                let sd_w = sdf_circle(px, py, wx, wy, 7.0);
                paint_outlined(c, x, y, sd_w, [1.0, 0.42, 0.48], ink, 2.2, aa);
                let sd_h = sdf_circle(px, py, wx, wy, 2.6);
                if coverage(sd_h, aa) > 0.0 {
                    c.blend(x, y, [1.0, 0.97, 0.92], coverage(sd_h, aa));
                }
            }
            // Sole plate
            let plate = sdf_rounded_box(px, py, 32.0, 42.5, 19.5, 4.0, 3.0);
            paint_outlined(c, x, y, plate, [0.95, 0.93, 0.88], ink, 2.0, aa);

            // Chunky golden-yellow high-top boot
            let ankle = sdf_rounded_box(px, py, 25.0, 24.0, 10.5, 14.0, 5.0);
            let toe = sdf_ellipse(px, py, 38.0, 35.5, 13.5, 8.2, 0.0);
            let boot_col = lerp3([1.0, 0.92, 0.34], [0.98, 0.66, 0.10], ((py - 10.0) / 34.0).clamp(0.0, 1.0));
            paint_outlined(c, x, y, ankle.min(toe), boot_col, ink, 2.3, aa);

            // Racing stripes, 3 crisp white shoelace crossbars & teal cuff
            for ly in [21.0_f32, 26.0_f32, 31.0_f32] {
                let lace = sdf_capsule(px, py, 29.0, ly, 35.0, ly - 0.5, 1.2);
                paint_outlined(c, x, y, lace, [1.0, 0.99, 0.96], ink, 0.9, aa);
            }
            let cuff = sdf_rounded_box(px, py, 25.0, 13.0, 10.8, 3.6, 2.8);
            paint_outlined(c, x, y, cuff, [0.22, 0.78, 0.86], ink, 1.9, aa);
            paint_specular_dot(c, x, y, px, py, 39.0, 31.5, 4.5, 2.0, 0.2, 0.75, aa);
        }
    }
}

fn draw_gear_golden_ladle(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            paint_contact_shadow(c, x, y, px, py);
            // Curved golden handle
            let shaft = sdf_capsule(px, py, 49.0, 13.0, 29.0, 39.0, 3.5);
            let hook = sdf_ring(px, py, 50.0, 14.5, 5.5, 3.8);
            paint_outlined(c, x, y, shaft.min(hook), [0.98, 0.76, 0.18], ink, 2.2, aa);
            // Deep scoop bowl
            let bowl = sdf_ellipse(px, py, 24.0, 42.0, 14.0, 10.5, -0.2);
            let inner = sdf_ellipse(px, py, 24.0, 39.5, 10.5, 5.5, -0.2);
            let gold = grad3([1.0, 0.94, 0.44], [0.99, 0.75, 0.14], [0.85, 0.52, 0.08], (py / 54.0).clamp(0.0, 1.0));
            paint_outlined(c, x, y, bowl, gold, ink, 2.3, aa);
            if coverage(inner, aa) > 0.0 {
                c.blend(x, y, [0.78, 0.48, 0.08], coverage(inner, aa) * 0.75);
            }
            paint_specular_dot(c, x, y, px, py, 16.5, 45.0, 3.6, 1.8, -0.6, 0.78, aa);
        }
    }
}

fn draw_gear_hard_hat(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            paint_contact_shadow(c, x, y, px, py);
            let dome = sdf_ellipse(px, py, 32.0, 38.0, 21.5, 22.0, 0.0).max(py - 42.0);
            let ridge = sdf_rounded_box(px, py, 32.0, 26.0, 5.5, 13.0, 4.5);
            let brim = sdf_rounded_box(px, py, 32.0, 43.0, 25.0, 4.2, 3.8);
            let gold = grad3([1.0, 0.94, 0.36], [1.0, 0.76, 0.12], [0.90, 0.56, 0.06], ((py - 16.0) / 30.0).clamp(0.0, 1.0));
            paint_outlined(c, x, y, dome, gold, ink, 2.3, aa);
            paint_outlined(c, x, y, ridge, [1.0, 0.90, 0.32], ink, 2.0, aa);
            paint_outlined(c, x, y, brim, [0.96, 0.68, 0.08], ink, 2.2, aa);
            paint_specular_dot(c, x, y, px, py, 21.0, 28.0, 4.2, 2.4, -0.6, 0.78, aa);
        }
    }
}

fn draw_gear_space_helmet(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            paint_contact_shadow(c, x, y, px, py);
            // Neck ring
            let collar = sdf_rounded_box(px, py, 32.0, 50.0, 17.0, 5.0, 4.0);
            paint_outlined(c, x, y, collar, [0.76, 0.80, 0.86], ink, 2.2, aa);

            // White round helmet shell
            let shell = sdf_circle(px, py, 32.0, 31.0, 21.5);
            let shell_col = lerp3([1.0, 1.0, 0.99], [0.84, 0.88, 0.94], ((py - 10.0) / 42.0).clamp(0.0, 1.0));
            paint_outlined(c, x, y, shell, shell_col, ink, 2.3, aa);

            // Deep glossy visor glass
            let visor = sdf_rounded_box(px, py, 32.0, 32.0, 15.0, 12.0, 10.0);
            let visor_col = lerp3([0.34, 0.58, 0.82], [0.16, 0.24, 0.42], ((py - 20.0) / 24.0).clamp(0.0, 1.0));
            paint_outlined(c, x, y, visor, visor_col, ink, 2.1, aa);

            paint_specular_dot(c, x, y, px, py, 24.5, 25.5, 4.8, 2.3, -0.55, 0.82, aa);
        }
    }
}

fn draw_gear_soda_jetpack(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            paint_contact_shadow(c, x, y, px, py);
            // Two orange-gold flames at bottom nozzles
            let fl = sdf_triangle(px, py, (21.5, 58.0), (16.0, 44.0), (27.0, 44.0));
            let fr = sdf_triangle(px, py, (42.5, 58.0), (37.0, 44.0), (48.0, 44.0));
            paint_outlined(c, x, y, fl.min(fr), [1.0, 0.64, 0.16], ink, 1.8, aa);

            // Center bridge bar
            let bridge = sdf_rounded_box(px, py, 32.0, 30.0, 12.0, 6.0, 3.0);
            paint_outlined(c, x, y, bridge, [0.58, 0.62, 0.68], ink, 2.0, aa);

            // Left & right chunky red soda bottles
            for bx in [21.5_f32, 42.5_f32] {
                let tank = sdf_rounded_box(px, py, bx, 31.0, 8.2, 16.0, 6.5);
                let nose = sdf_triangle(px, py, (bx, 9.0), (bx - 7.5, 21.0), (bx + 7.5, 21.0));
                let col = lerp3([1.0, 0.36, 0.32], [0.80, 0.12, 0.18], ((px - (bx - 8.0)) / 16.0).clamp(0.0, 1.0));
                paint_outlined(c, x, y, tank.min(nose), col, ink, 2.2, aa);
                paint_specular_dot(c, x, y, px, py, bx - 3.2, 27.0, 1.8, 5.0, 0.0, 0.72, aa);
            }
        }
    }
}

fn draw_gear_captain_hat(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            paint_contact_shadow(c, x, y, px, py);
            // Glossy dark-slate brim visor
            let brim = sdf_ellipse(px, py, 32.0, 44.0, 21.0, 7.2, 0.0);
            paint_outlined(c, x, y, brim, [0.22, 0.28, 0.42], ink, 2.2, aa);

            // Navy headband
            let band = sdf_rounded_box(px, py, 32.0, 36.5, 19.0, 5.5, 3.0);
            paint_outlined(c, x, y, band, [0.20, 0.27, 0.44], ink, 2.1, aa);

            // Crisp white flared captain crown
            let crown = sdf_ellipse(px, py, 32.0, 24.5, 24.0, 12.0, -0.06);
            let crown_col = lerp3([1.0, 1.0, 0.98], [0.86, 0.89, 0.94], ((py - 12.0) / 24.0).clamp(0.0, 1.0));
            paint_outlined(c, x, y, crown, crown_col, ink, 2.3, aa);

            // Golden emblem badge in center
            let badge = sdf_circle(px, py, 32.0, 30.5, 5.2);
            paint_outlined(c, x, y, badge, [1.0, 0.82, 0.20], ink, 1.8, aa);
            paint_specular_dot(c, x, y, px, py, 20.5, 20.0, 5.0, 2.2, -0.35, 0.72, aa);
        }
    }
}

fn draw_sparkle(c: &mut RgbaCanvas, aa: f32) {
    let cx = c.width as f32 * 0.5;
    let cy = c.height as f32 * 0.5;
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            // Warm amber-gold outer halo pops cleanly over bright grass & milky trays.
            let sd_glow = sdf_circle(px, py, cx, cy, 12.0);
            if sd_glow < 5.5 {
                let t = 1.0 - ((sd_glow + 10.5) / 16.0).clamp(0.0, 1.0);
                c.blend(x, y, [1.0, 0.78, 0.14], t * t * 0.80);
            }
            // Main 4-point star with radiant pure-white core -> warm-gold tips.
            let sd = sdf_star(px, py, cx, cy, 15.8, 0.21, 4);
            let a = coverage(sd, aa);
            if a > 0.0 {
                let r = (px - cx).hypot(py - cy);
                let col = lerp3([1.0, 1.0, 1.0], [1.0, 0.94, 0.62], (r / 15.8).clamp(0.0, 1.0));
                c.blend(x, y, col, a);
            }
            // Two bright companion glint dots.
            let d1 = sdf_circle(px, py, cx + 10.5, cy - 10.0, 2.2);
            let d2 = sdf_circle(px, py, cx - 10.2, cy + 9.6, 1.8);
            let dot_a = coverage(d1.min(d2), aa);
            if dot_a > 0.0 {
                c.blend(x, y, [1.0, 1.0, 0.98], dot_a);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Thin Godot Bridge Constructors & Main-Thread Texture/StyleBox Cache
// ---------------------------------------------------------------------------

#[inline]
fn f32_cache_key(v: f32) -> u32 {
    if !v.is_finite() || v == 0.0 {
        0
    } else {
        v.to_bits()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct PaletteCacheKey {
    top: [u32; 3],
    mid: [u32; 3],
    bot: [u32; 3],
    lip: [u32; 3],
    rim: [u32; 3],
}

impl PaletteCacheKey {
    #[inline]
    fn from_palette(pal: PuffyPalette) -> Self {
        let k3 = |c: [f32; 3]| [f32_cache_key(c[0]), f32_cache_key(c[1]), f32_cache_key(c[2])];
        Self {
            top: k3(pal.top),
            mid: k3(pal.mid),
            bot: k3(pal.bot),
            lip: k3(pal.lip),
            rim: k3(pal.rim),
        }
    }
}

#[derive(Default)]
struct UiArtCache {
    puffy_box_textures: HashMap<(PaletteCacheKey, u32, u32, u32, u32), Gd<ImageTexture>>,
    puffy_styleboxes: HashMap<(PaletteCacheKey, PuffyShape, [u32; 4]), Gd<StyleBox>>,
    milky_tray_textures: HashMap<(u32, u32), Gd<ImageTexture>>,
    milky_tray_styleboxes: HashMap<(u32, u32, u32), Gd<StyleBox>>,
    active_gold_slots: HashMap<(u32, u32), Gd<StyleBox>>,
    sticker_textures: HashMap<StickerIcon, Gd<ImageTexture>>,
    puffy_circle_textures: HashMap<(u32, u32, PaletteCacheKey), Gd<ImageTexture>>,
    minimap_sheen_textures: HashMap<(u32, u32, u32), Gd<ImageTexture>>,
}

impl UiArtCache {
    fn clear(&mut self) {
        self.puffy_box_textures.clear();
        self.puffy_styleboxes.clear();
        self.milky_tray_textures.clear();
        self.milky_tray_styleboxes.clear();
        self.active_gold_slots.clear();
        self.sticker_textures.clear();
        self.puffy_circle_textures.clear();
        self.minimap_sheen_textures.clear();
    }
}

thread_local! {
    static UI_ART_CACHE: RefCell<UiArtCache> = RefCell::new(UiArtCache::default());
}

/// Clears all thread-local cached UI SDF textures and `StyleBoxTexture`s.
///
/// Safe to invoke during scene teardown so cached `RefCounted` resources drop cleanly before
/// Godot exits; any live UI `Control` nodes keep their own engine reference counts.
pub fn clear_ui_art_cache() {
    if UI_ART_CACHE
        .try_with(|cache| {
            if let Ok(mut guard) = cache.try_borrow_mut() {
                guard.clear();
            }
        })
        .is_err()
    {
        // Thread-local storage is already tearing down at process exit.
    }
}

/// Uploads an [`RgbaCanvas`] into a Godot `ImageTexture` (panic-free).
pub fn canvas_to_texture(canvas: &RgbaCanvas) -> Option<Gd<ImageTexture>> {
    let mut packed = PackedByteArray::new();
    packed.resize(canvas.pixels.len());
    packed.as_mut_slice().copy_from_slice(&canvas.pixels);
    let img = Image::create_from_data(
        canvas.width as i32,
        canvas.height as i32,
        false,
        ImageFormat::RGBA8,
        &packed,
    )?;
    ImageTexture::create_from_image(&img)
}

fn get_or_create_puffy_box_texture(
    pal: PuffyPalette,
    pal_key: PaletteCacheKey,
    w: u32,
    h: u32,
    pad: u32,
    radius: u32,
) -> Option<Gd<ImageTexture>> {
    let tex_key = (pal_key, w, h, pad, radius);
    if let Some(cached) = UI_ART_CACHE.with(|cache| {
        cache
            .borrow()
            .puffy_box_textures
            .get(&tex_key)
            .filter(|tex| tex.is_instance_valid())
            .cloned()
    }) {
        return Some(cached);
    }
    let canvas = rasterize_puffy_box(w, h, pad, radius, pal);
    let tex = canvas_to_texture(&canvas)?;
    UI_ART_CACHE.with(|cache| {
        cache
            .borrow_mut()
            .puffy_box_textures
            .insert(tex_key, tex.clone());
    });
    Some(tex)
}

/// Builds a puffy 3D candy-coated `StyleBoxTexture` with explicit per-side content margins
/// wrapped as `Gd<StyleBox>`, reusing cached textures and styleboxes on the Godot main thread.
///
/// Callers must treat the returned `StyleBox` as immutable so shared cached styles never drift.
pub fn make_puffy_stylebox_margins(
    pal: PuffyPalette,
    shape: PuffyShape,
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
) -> Gd<StyleBox> {
    let safe = |v: f32| if v.is_finite() { v } else { 0.0 };
    let (l, t, r, b) = (safe(left), safe(top), safe(right), safe(bottom));
    let pal_key = PaletteCacheKey::from_palette(pal);
    let style_key = (
        pal_key,
        shape,
        [
            f32_cache_key(l),
            f32_cache_key(t),
            f32_cache_key(r),
            f32_cache_key(b),
        ],
    );
    if let Some(cached) = UI_ART_CACHE.with(|cache| {
        cache
            .borrow()
            .puffy_styleboxes
            .get(&style_key)
            .filter(|sb| sb.is_instance_valid())
            .cloned()
    }) {
        return cached;
    }

    let (w, h, pad, radius, tm_h, tm_v) = match shape {
        PuffyShape::SlimPill => (88_u32, 32_u32, 5_u32, 14_u32, 18.0_f32, 10.0_f32),
        PuffyShape::CompactPill => (96_u32, 44_u32, 6_u32, 16_u32, 22.0_f32, 13.0_f32),
        PuffyShape::RoundedCard => (112_u32, 76_u32, 5_u32, 14_u32, 20.0_f32, 16.0_f32),
        PuffyShape::ModalBoard => (144_u32, 144_u32, 10_u32, 24_u32, 34.0_f32, 34.0_f32),
        PuffyShape::ExactBox { w, h, pad, radius } => (w, h, pad, radius, 0.0_f32, 0.0_f32),
    };
    let tex = get_or_create_puffy_box_texture(pal, pal_key, w, h, pad, radius);
    let mut sb = StyleBoxTexture::new_gd();
    if let Some(tex) = tex {
        sb.set_texture(&tex);
    }
    sb.set_texture_margin(Side::LEFT, tm_h);
    sb.set_texture_margin(Side::RIGHT, tm_h);
    sb.set_texture_margin(Side::TOP, tm_v);
    sb.set_texture_margin(Side::BOTTOM, tm_v);
    sb.set_expand_margin_all(pad as f32);
    sb.set_content_margin(Side::LEFT, l);
    sb.set_content_margin(Side::TOP, t);
    sb.set_content_margin(Side::RIGHT, r);
    sb.set_content_margin(Side::BOTTOM, b);
    let out: Gd<StyleBox> = sb.upcast();
    UI_ART_CACHE.with(|cache| {
        cache
            .borrow_mut()
            .puffy_styleboxes
            .insert(style_key, out.clone());
    });
    out
}

/// Builds a puffy 3D candy-coated `StyleBoxTexture` wrapped as `Gd<StyleBox>` (cached).
#[inline]
pub fn make_puffy_stylebox(pal: PuffyPalette, shape: PuffyShape, content_pad: f32) -> Gd<StyleBox> {
    make_puffy_stylebox_margins(pal, shape, content_pad, content_pad, content_pad, content_pad)
}

/// Builds a translucent milky-white rounded tray `StyleBoxTexture` wrapped as `Gd<StyleBox>` (cached).
pub fn make_milky_tray_stylebox(radius: u32, fill_alpha: f32, content_pad: f32) -> Gd<StyleBox> {
    let safe_alpha = if fill_alpha.is_finite() {
        fill_alpha
    } else {
        0.0
    };
    let safe_pad = if content_pad.is_finite() {
        content_pad
    } else {
        0.0
    };
    let alpha_key = f32_cache_key(safe_alpha);
    let pad_key = f32_cache_key(safe_pad);
    let style_key = (radius, alpha_key, pad_key);
    if let Some(cached) = UI_ART_CACHE.with(|cache| {
        cache
            .borrow()
            .milky_tray_styleboxes
            .get(&style_key)
            .filter(|sb| sb.is_instance_valid())
            .cloned()
    }) {
        return cached;
    }

    let pad = 10_u32;
    let size = 128_u32;
    let tm = (radius as f32 + pad as f32 + 4.0).min(46.0);
    let tex_key = (radius, alpha_key);
    let tex = UI_ART_CACHE
        .with(|cache| {
            cache
                .borrow()
                .milky_tray_textures
                .get(&tex_key)
                .filter(|t| t.is_instance_valid())
                .cloned()
        })
        .or_else(|| {
            let canvas = rasterize_milky_tray(size, size, pad, radius, safe_alpha);
            let created = canvas_to_texture(&canvas)?;
            UI_ART_CACHE.with(|cache| {
                cache
                    .borrow_mut()
                    .milky_tray_textures
                    .insert(tex_key, created.clone());
            });
            Some(created)
        });

    let mut sb = StyleBoxTexture::new_gd();
    if let Some(tex) = tex {
        sb.set_texture(&tex);
    }
    sb.set_texture_margin_all(tm);
    sb.set_expand_margin_all(pad as f32);
    sb.set_content_margin_all(safe_pad);
    let out: Gd<StyleBox> = sb.upcast();
    UI_ART_CACHE.with(|cache| {
        cache
            .borrow_mut()
            .milky_tray_styleboxes
            .insert(style_key, out.clone());
    });
    out
}

/// Builds an exact-size glowing golden active-selection slot `StyleBoxTexture` (cached).
pub fn make_active_gold_slot_stylebox(size: u32, pad: u32) -> Gd<StyleBox> {
    let key = (size, pad);
    if let Some(cached) = UI_ART_CACHE.with(|cache| {
        cache
            .borrow()
            .active_gold_slots
            .get(&key)
            .filter(|sb| sb.is_instance_valid())
            .cloned()
    }) {
        return cached;
    }
    let canvas = rasterize_active_gold_slot(size, pad);
    let mut sb = StyleBoxTexture::new_gd();
    if let Some(tex) = canvas_to_texture(&canvas) {
        sb.set_texture(&tex);
    }
    sb.set_texture_margin_all(0.0);
    sb.set_expand_margin_all(pad as f32);
    sb.set_content_margin_all(0.0);
    let out: Gd<StyleBox> = sb.upcast();
    UI_ART_CACHE.with(|cache| {
        cache
            .borrow_mut()
            .active_gold_slots
            .insert(key, out.clone());
    });
    out
}

/// Builds an `ImageTexture` for any [`StickerIcon`] (cached).
pub fn make_sticker_texture(icon: StickerIcon) -> Option<Gd<ImageTexture>> {
    if let Some(cached) = UI_ART_CACHE.with(|cache| {
        cache
            .borrow()
            .sticker_textures
            .get(&icon)
            .filter(|t| t.is_instance_valid())
            .cloned()
    }) {
        return Some(cached);
    }
    let canvas = rasterize_sticker_icon(icon);
    let tex = canvas_to_texture(&canvas)?;
    UI_ART_CACHE.with(|cache| {
        cache.borrow_mut().sticker_textures.insert(icon, tex.clone());
    });
    Some(tex)
}

/// Builds a mouse-ignored, aspect-centered `TextureRect` displaying a rasterized [`StickerIcon`].
pub fn make_sticker_icon_rect(icon: StickerIcon, pos: Vector2, size: Vector2) -> Gd<TextureRect> {
    let mut rect = TextureRect::new_alloc();
    rect.set_mouse_filter(MouseFilter::IGNORE);
    rect.set_expand_mode(ExpandMode::IGNORE_SIZE);
    rect.set_stretch_mode(StretchMode::KEEP_ASPECT_CENTERED);
    rect.set_position(pos);
    rect.set_size(size);
    if let Some(tex) = make_sticker_texture(icon) {
        rect.set_texture(&tex);
    }
    rect
}

/// Builds an `ImageTexture` for a plump circular candy button dome (cached).
pub fn make_puffy_circle_texture(diameter: u32, pad: u32, pal: PuffyPalette) -> Option<Gd<ImageTexture>> {
    let key = (diameter, pad, PaletteCacheKey::from_palette(pal));
    if let Some(cached) = UI_ART_CACHE.with(|cache| {
        cache
            .borrow()
            .puffy_circle_textures
            .get(&key)
            .filter(|t| t.is_instance_valid())
            .cloned()
    }) {
        return Some(cached);
    }
    let canvas = rasterize_puffy_circle(diameter, pad, pal);
    let tex = canvas_to_texture(&canvas)?;
    UI_ART_CACHE.with(|cache| {
        cache
            .borrow_mut()
            .puffy_circle_textures
            .insert(key, tex.clone());
    });
    Some(tex)
}

/// Builds an `ImageTexture` for the rounded minimap glass-gloss overlay (cached).
pub fn make_minimap_sheen_texture(w: u32, h: u32, radius: u32) -> Option<Gd<ImageTexture>> {
    let key = (w, h, radius);
    if let Some(cached) = UI_ART_CACHE.with(|cache| {
        cache
            .borrow()
            .minimap_sheen_textures
            .get(&key)
            .filter(|t| t.is_instance_valid())
            .cloned()
    }) {
        return Some(cached);
    }
    let canvas = rasterize_minimap_sheen(w, h, radius);
    let tex = canvas_to_texture(&canvas)?;
    UI_ART_CACHE.with(|cache| {
        cache
            .borrow_mut()
            .minimap_sheen_textures
            .insert(key, tex.clone());
    });
    Some(tex)
}

// ---------------------------------------------------------------------------
// Pure-Rust Unit Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn test_gold() -> PuffyPalette {
        PuffyPalette {
            top: [1.0, 0.91, 0.40],
            mid: [0.97, 0.74, 0.16],
            bot: [0.88, 0.59, 0.08],
            lip: [0.72, 0.43, 0.04],
            rim: [0.58, 0.34, 0.08],
        }
    }

    fn avg_luma_row(c: &RgbaCanvas, y: u32, x0: u32, x1: u32) -> f32 {
        let mut sum = 0.0_f32;
        let mut n = 0_u32;
        for x in x0..x1 {
            let p = c.pixel(x, y);
            if p[3] > 200 {
                sum += (0.2126 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.0722 * p[2] as f32) / 255.0;
                n += 1;
            }
        }
        assert!(n > 0, "expected opaque pixels in row {y}");
        sum / n as f32
    }

    #[test]
    fn sticker_icons_are_valid_transparent_edged_and_never_pure_black() {
        for icon in StickerIcon::ALL {
            let canvas = rasterize_sticker_icon(icon);
            let (w, h) = icon_size_px(icon);
            assert_eq!(canvas.width, w);
            assert_eq!(canvas.height, h);
            assert_eq!(canvas.pixels.len(), (w * h * 4) as usize);

            // Corner pixels must be transparent.
            assert_eq!(canvas.pixel(0, 0)[3], 0, "{icon:?} top-left not transparent");
            assert_eq!(canvas.pixel(w - 1, 0)[3], 0, "{icon:?} top-right not transparent");

            let mut opaque = 0_usize;
            for chunk in canvas.pixels.chunks_exact(4) {
                if chunk[3] >= 240 {
                    opaque += 1;
                    assert!(
                        !(chunk[0] == 0 && chunk[1] == 0 && chunk[2] == 0),
                        "{icon:?} contains opaque pure-black pixel"
                    );
                }
            }
            assert!(opaque > 40, "{icon:?} has too few opaque pixels ({opaque})");
        }
    }

    #[test]
    fn puffy_surfaces_are_brighter_on_top_gloss_than_bottom_lip() {
        let box_c = rasterize_puffy_box(96, 56, 8, 20, test_gold());
        let top_box = avg_luma_row(&box_c, 16, 28, 84);
        let bot_box = avg_luma_row(&box_c, 58, 28, 84);
        assert!(
            top_box > bot_box + 0.15,
            "puffy box top luma ({top_box:.3}) should clearly exceed bottom lip ({bot_box:.3})"
        );

        let slim_c = rasterize_puffy_box(88, 32, 5, 14, test_gold());
        let top_slim = avg_luma_row(&slim_c, 10, 22, 76);
        let bot_slim = avg_luma_row(&slim_c, 33, 22, 76);
        assert!(
            top_slim > bot_slim + 0.15,
            "slim pill top luma ({top_slim:.3}) should clearly exceed bottom lip ({bot_slim:.3})"
        );

        let circ_c = rasterize_puffy_circle(60, 8, test_gold());
        let top_circ = avg_luma_row(&circ_c, 18, 24, 52);
        let bot_circ = avg_luma_row(&circ_c, 64, 24, 52);
        assert!(
            top_circ > bot_circ + 0.15,
            "puffy circle top luma ({top_circ:.3}) should clearly exceed bottom lip ({bot_circ:.3})"
        );
    }

    #[test]
    fn stunt_popup_classifier_maps_expected_categories() {
        assert_eq!(classify_stunt_popup_icon("BURGER FLIP"), StickerIcon::PopupBurger);
        assert_eq!(classify_stunt_popup_icon("PIZZA BOX"), StickerIcon::PopupBurger);
        assert_eq!(classify_stunt_popup_icon("RED SOLO CUP"), StickerIcon::PopupSodaCup);
        assert_eq!(classify_stunt_popup_icon("SODA CAN LAUNCH"), StickerIcon::PopupSodaCup);
        assert_eq!(classify_stunt_popup_icon("BMX TRICK"), StickerIcon::PopupWheel);
        assert_eq!(classify_stunt_popup_icon("FLOP MODE!"), StickerIcon::PopupPaw);
        assert_eq!(classify_stunt_popup_icon("GOLDEN TROPHY!"), StickerIcon::Trophy);
        assert_eq!(classify_stunt_popup_icon("CHAOS BONUS"), StickerIcon::PopupStar);
    }

    #[test]
    fn art_cache_keys_normalize_zeros_non_finite_and_distinguish_palettes() {
        assert_eq!(f32_cache_key(0.0), f32_cache_key(-0.0));
        assert_eq!(f32_cache_key(f32::NAN), 0);
        assert_eq!(f32_cache_key(f32::INFINITY), 0);
        assert_ne!(f32_cache_key(0.5), f32_cache_key(0.75));

        let gold = test_gold();
        let mut alt = gold;
        alt.top[0] = 0.99;
        assert_eq!(
            PaletteCacheKey::from_palette(gold),
            PaletteCacheKey::from_palette(gold)
        );
        assert_ne!(
            PaletteCacheKey::from_palette(gold),
            PaletteCacheKey::from_palette(alt)
        );
        clear_ui_art_cache();
    }
}
