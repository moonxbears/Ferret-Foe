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
    // Menus & System
    MenuPlay,
    MenuPause,
    MenuSave,
    MenuLoad,
    MenuSettingsGear,
    MenuQuitDoor,
    MenuBackArrow,
    MenuTrash,
    MenuMultiplayer,
    MenuCopy,
    MenuSignal,
    MenuRefresh,
    // HUD & Activities
    Megaphone,
    Stopwatch,
    CheckeredFlag,
    Target,
    Checklist,
    Magnifier,
    MedalGold,
    MedalSilver,
    MedalBronze,
    CheckBadge,
    LockBadge,
    CompassGo,
    KeycapPrompt,
    // Controls & Abilities
    Gamepad,
    KeyboardMouse,
    CameraLens,
    SoundSpeaker,
    DisplayMonitor,
    SprintBolt,
    DookNote,
    BombDetonate,
    CycleArrows,
    CancelCross,
    // Wardrobe & Elevator
    SlotHead,
    SlotFace,
    SlotBack,
    SlotFeet,
    SlotHand,
    SlotFur,
    ElevatorDoors,
    ArrowUp,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
    CrownTop,
    LobbyDoor,
    MedalEmpty,
}

impl StickerIcon {
    /// Complete ordered list of every icon variant (used in unit tests).
    pub const ALL: [Self; 73] = [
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
        // Menus & System
        Self::MenuPlay,
        Self::MenuPause,
        Self::MenuSave,
        Self::MenuLoad,
        Self::MenuSettingsGear,
        Self::MenuQuitDoor,
        Self::MenuBackArrow,
        Self::MenuTrash,
        Self::MenuMultiplayer,
        Self::MenuCopy,
        Self::MenuSignal,
        Self::MenuRefresh,
        // HUD & Activities
        Self::Megaphone,
        Self::Stopwatch,
        Self::CheckeredFlag,
        Self::Target,
        Self::Checklist,
        Self::Magnifier,
        Self::MedalGold,
        Self::MedalSilver,
        Self::MedalBronze,
        Self::MedalEmpty,
        Self::CheckBadge,
        Self::LockBadge,
        Self::CompassGo,
        Self::KeycapPrompt,
        // Controls & Abilities
        Self::Gamepad,
        Self::KeyboardMouse,
        Self::CameraLens,
        Self::SoundSpeaker,
        Self::DisplayMonitor,
        Self::SprintBolt,
        Self::DookNote,
        Self::BombDetonate,
        Self::CycleArrows,
        Self::CancelCross,
        // Wardrobe & Elevator
        Self::SlotHead,
        Self::SlotFace,
        Self::SlotBack,
        Self::SlotFeet,
        Self::SlotHand,
        Self::SlotFur,
        Self::ElevatorDoors,
        Self::ArrowUp,
        Self::ArrowDown,
        Self::ArrowLeft,
        Self::ArrowRight,
        Self::CrownTop,
        Self::LobbyDoor,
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

/// Analytic SDF for a rounded box rotated by `angle_rad` around `(cx, cy)`.
#[inline]
fn sdf_oriented_box(
    px: f32,
    py: f32,
    cx: f32,
    cy: f32,
    hw: f32,
    hh: f32,
    r: f32,
    angle_rad: f32,
) -> f32 {
    let dx = px - cx;
    let dy = py - cy;
    let (s, c) = angle_rad.sin_cos();
    let lx = dx * c + dy * s;
    let ly = -dx * s + dy * c;
    sdf_rounded_box(lx, ly, 0.0, 0.0, hw, hh, r)
}

/// Analytic SDF for a circular arc band centered at `(cx, cy)`, facing `center_ang`
/// (radians, math convention `+X = 0, +Y = PI/2`) with angular half-width `half_aperture`.
#[inline]
fn sdf_arc(
    px: f32,
    py: f32,
    cx: f32,
    cy: f32,
    r: f32,
    thickness: f32,
    center_ang: f32,
    half_aperture: f32,
) -> f32 {
    let dx = px - cx;
    let dy = py - cy;
    let (sc, cc) = center_ang.sin_cos();
    // Rotate into local frame where arc faces +Y (0, 1).
    let lx = dx * sc - dy * cc;
    let ly = dx * cc + dy * sc;
    let ax = lx.abs();
    let (sa, ca) = half_aperture.sin_cos();
    let d = if ca * ax > sa * ly {
        (ax - r * sa).hypot(ly - r * ca)
    } else {
        (ax.hypot(ly) - r).abs()
    };
    d - thickness * 0.5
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
        StickerIcon::Sparkle => draw_sparkle(&mut c, ink, aa),
        // Menus & System
        StickerIcon::MenuPlay => draw_menu_play(&mut c, ink, aa),
        StickerIcon::MenuPause => draw_menu_pause(&mut c, ink, aa),
        StickerIcon::MenuSave => draw_menu_save(&mut c, ink, aa),
        StickerIcon::MenuLoad => draw_menu_load(&mut c, ink, aa),
        StickerIcon::MenuSettingsGear => draw_menu_settings_gear(&mut c, ink, aa),
        StickerIcon::MenuQuitDoor => draw_menu_quit_door(&mut c, ink, aa),
        StickerIcon::MenuBackArrow => draw_menu_back_arrow(&mut c, ink, aa),
        StickerIcon::MenuTrash => draw_menu_trash(&mut c, ink, aa),
        StickerIcon::MenuMultiplayer => draw_menu_multiplayer(&mut c, ink, aa),
        StickerIcon::MenuCopy => draw_menu_copy(&mut c, ink, aa),
        StickerIcon::MenuSignal => draw_menu_signal(&mut c, ink, aa),
        StickerIcon::MenuRefresh => draw_menu_refresh(&mut c, ink, aa),
        // HUD & Activities
        StickerIcon::Megaphone => draw_megaphone(&mut c, ink, aa),
        StickerIcon::Stopwatch => draw_stopwatch(&mut c, ink, aa),
        StickerIcon::CheckeredFlag => draw_checkered_flag(&mut c, ink, aa),
        StickerIcon::Target => draw_target(&mut c, ink, aa),
        StickerIcon::Checklist => draw_checklist(&mut c, ink, aa),
        StickerIcon::Magnifier => draw_magnifier(&mut c, ink, aa),
        StickerIcon::MedalGold => draw_medal(&mut c, ink, aa, MedalTint::Gold),
        StickerIcon::MedalSilver => draw_medal(&mut c, ink, aa, MedalTint::Silver),
        StickerIcon::MedalBronze => draw_medal(&mut c, ink, aa, MedalTint::Bronze),
        StickerIcon::MedalEmpty => draw_medal(&mut c, ink, aa, MedalTint::Empty),
        StickerIcon::CheckBadge => draw_check_badge(&mut c, ink, aa),
        StickerIcon::LockBadge => draw_lock_badge(&mut c, ink, aa),
        StickerIcon::CompassGo => draw_compass_go(&mut c, ink, aa),
        StickerIcon::KeycapPrompt => draw_keycap_prompt(&mut c, ink, aa),
        // Controls & Abilities
        StickerIcon::Gamepad => draw_gamepad(&mut c, ink, aa),
        StickerIcon::KeyboardMouse => draw_keyboard_mouse(&mut c, ink, aa),
        StickerIcon::CameraLens => draw_camera_lens(&mut c, ink, aa),
        StickerIcon::SoundSpeaker => draw_sound_speaker(&mut c, ink, aa),
        StickerIcon::DisplayMonitor => draw_display_monitor(&mut c, ink, aa),
        StickerIcon::SprintBolt => draw_sprint_bolt(&mut c, ink, aa),
        StickerIcon::DookNote => draw_dook_note(&mut c, ink, aa),
        StickerIcon::BombDetonate => draw_bomb_detonate(&mut c, ink, aa),
        StickerIcon::CycleArrows => draw_cycle_arrows(&mut c, ink, aa),
        StickerIcon::CancelCross => draw_cancel_cross(&mut c, ink, aa),
        // Wardrobe & Elevator
        StickerIcon::SlotHead => draw_slot_head(&mut c, ink, aa),
        StickerIcon::SlotFace => draw_slot_face(&mut c, ink, aa),
        StickerIcon::SlotBack => draw_slot_back(&mut c, ink, aa),
        StickerIcon::SlotFeet => draw_slot_feet(&mut c, ink, aa),
        StickerIcon::SlotHand => draw_slot_hand(&mut c, ink, aa),
        StickerIcon::SlotFur => draw_slot_fur(&mut c, ink, aa),
        StickerIcon::ElevatorDoors => draw_elevator_doors(&mut c, ink, aa),
        StickerIcon::ArrowUp => draw_arrow_vertical(&mut c, ink, aa, true),
        StickerIcon::ArrowDown => draw_arrow_vertical(&mut c, ink, aa, false),
        StickerIcon::ArrowLeft => draw_arrow_horizontal(&mut c, ink, aa, false),
        StickerIcon::ArrowRight => draw_arrow_horizontal(&mut c, ink, aa, true),
        StickerIcon::CrownTop => draw_crown_top(&mut c, ink, aa),
        StickerIcon::LobbyDoor => draw_lobby_door(&mut c, ink, aa),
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
        let vt = ((py - 8.0) / 50.0).clamp(0.0, 1.0);
        // High-contrast ivory-lemon (#FFFCE6 -> #FFE055) pops cleanly even on gold buttons.
        let col = lerp3([1.0, 0.988, 0.902], [1.0, 0.878, 0.333], vt);
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            let sd = sdf_star(px, py, 32.0, 33.0, 24.5, 0.50, 5) - 1.2;
            paint_outlined(c, x, y, sd, col, ink, 2.8, aa);
            paint_specular_dot(c, x, y, px, py, 26.5, 24.0, 4.6, 2.4, -0.5, 0.86, aa);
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

fn draw_sparkle(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    let cx = c.width as f32 * 0.5;
    let cy = c.height as f32 * 0.5;
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        let vt = ((py - 5.0) / 30.0).clamp(0.0, 1.0);
        let star_grad = grad3([1.0, 0.988, 0.88], [1.0, 0.85, 0.24], [0.98, 0.66, 0.08], vt);
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            // Chunky 4-point star with bold warm-espresso outline so it pops on cream, tabs & cards.
            let sd_main = sdf_star(px, py, cx, cy, 14.5, 0.36, 4);
            let r = (px - cx).hypot(py - cy);
            let core_col = lerp3([1.0, 0.996, 0.94], star_grad, (r / 11.5).clamp(0.0, 1.0));
            paint_outlined(c, x, y, sd_main, core_col, ink, 2.2, aa);
            paint_specular_dot(c, x, y, px, py, cx - 2.0, cy - 2.2, 2.4, 1.3, -0.6, 0.82, aa);

            // Small twin sparkle dots with warm espresso outline.
            let d1 = sdf_circle(px, py, cx + 10.6, cy - 10.2, 2.9);
            paint_outlined(c, x, y, d1, [1.0, 0.96, 0.72], ink, 1.6, aa);
            let d2 = sdf_circle(px, py, cx - 10.4, cy + 10.2, 2.1);
            paint_outlined(c, x, y, d2, [1.0, 0.90, 0.42], ink, 1.4, aa);
        }
    }
}

// ---------------------------------------------------------------------------
// Menus & System Sticker Icons
// ---------------------------------------------------------------------------

fn draw_menu_play(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        let vt = ((py - 10.0) / 44.0).clamp(0.0, 1.0);
        let fill = grad3([0.58, 0.93, 0.34], [0.31, 0.77, 0.15], [0.17, 0.58, 0.09], vt);
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            paint_contact_shadow(c, x, y, px, py);
            let sd = sdf_triangle(px, py, (20.0, 13.0), (20.0, 51.0), (51.0, 32.0)) - 3.6;
            paint_outlined(c, x, y, sd, fill, ink, 2.4, aa);
            paint_specular_dot(c, x, y, px, py, 27.0, 22.0, 5.2, 2.2, 0.52, 0.72, aa);
        }
    }
}

fn draw_menu_pause(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        let vt = ((py - 12.0) / 40.0).clamp(0.0, 1.0);
        let fill = grad3([0.38, 0.89, 0.92], [0.10, 0.71, 0.75], [0.06, 0.52, 0.58], vt);
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            paint_contact_shadow(c, x, y, px, py);
            let left = sdf_rounded_box(px, py, 22.0, 32.0, 7.2, 19.0, 5.0);
            let right = sdf_rounded_box(px, py, 42.0, 32.0, 7.2, 19.0, 5.0);
            paint_outlined(c, x, y, left.min(right), fill, ink, 2.3, aa);
            paint_specular_dot(c, x, y, px, py, 20.0, 19.5, 2.6, 5.2, 0.0, 0.70, aa);
            paint_specular_dot(c, x, y, px, py, 40.0, 19.5, 2.6, 5.2, 0.0, 0.70, aa);
        }
    }
}

fn draw_menu_save(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        let vt = ((py - 10.0) / 44.0).clamp(0.0, 1.0);
        let shell_col = grad3([0.40, 0.82, 0.98], [0.16, 0.62, 0.88], [0.09, 0.44, 0.72], vt);
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            paint_contact_shadow(c, x, y, px, py);
            let body = sdf_rounded_box(px, py, 32.0, 32.0, 21.0, 21.0, 6.0);
            // Clip upper-right corner diagonally for classic floppy silhouette.
            let chamfer = (px + py - 94.0) * std::f32::consts::FRAC_1_SQRT_2;
            let sd_body = body.max(chamfer);
            paint_outlined(c, x, y, sd_body, shell_col, ink, 2.4, aa);

            // Silver sliding shutter at top.
            let shutter = sdf_rounded_box(px, py, 28.5, 19.0, 11.5, 7.5, 2.8);
            paint_outlined(c, x, y, shutter, [0.92, 0.94, 0.97], ink, 1.8, aa);
            let slot = sdf_rounded_box(px, py, 34.0, 19.0, 2.8, 4.4, 1.4);
            if coverage(slot, aa) > 0.0 {
                c.blend(x, y, ink, coverage(slot, aa) * 0.85);
            }

            // Warm cream write-on label at bottom.
            let label = sdf_rounded_box(px, py, 32.0, 42.0, 14.5, 9.5, 3.0);
            paint_outlined(c, x, y, label, [1.0, 0.98, 0.93], ink, 1.8, aa);
            let l1 = sdf_capsule(px, py, 23.0, 39.5, 41.0, 39.5, 1.2);
            let l2 = sdf_capsule(px, py, 23.0, 45.0, 36.0, 45.0, 1.2);
            if coverage(l1.min(l2), aa) > 0.0 {
                c.blend(x, y, [0.78, 0.63, 0.44], coverage(l1.min(l2), aa));
            }
            paint_specular_dot(c, x, y, px, py, 16.0, 16.5, 2.6, 5.0, 0.1, 0.65, aa);
        }
    }
}

fn draw_menu_load(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        let vt = ((py - 14.0) / 38.0).clamp(0.0, 1.0);
        let back_col = grad3([0.96, 0.72, 0.22], [0.86, 0.56, 0.10], [0.72, 0.44, 0.06], vt);
        let front_col = grad3([1.0, 0.93, 0.46], [1.0, 0.78, 0.20], [0.92, 0.60, 0.10], vt);
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            paint_contact_shadow(c, x, y, px, py);
            // Back folder panel + rounded left tab.
            let back = sdf_rounded_box(px, py, 32.0, 34.0, 22.0, 16.0, 5.0);
            let tab = sdf_rounded_box(px, py, 20.0, 16.5, 10.0, 4.8, 3.6);
            paint_outlined(c, x, y, back.min(tab), back_col, ink, 2.3, aa);

            // Milky-white sheet peeking out of the folder.
            let sheet = sdf_rounded_box(px, py, 33.0, 26.0, 16.0, 7.5, 2.6);
            paint_outlined(c, x, y, sheet, [1.0, 0.99, 0.95], ink, 1.7, aa);

            // Plump golden front flap.
            let flap = sdf_oriented_box(px, py, 32.5, 39.0, 21.8, 12.2, 5.0, -0.04);
            paint_outlined(c, x, y, flap, front_col, ink, 2.3, aa);
            paint_specular_dot(c, x, y, px, py, 21.0, 32.5, 6.2, 2.2, -0.08, 0.72, aa);
        }
    }
}

fn draw_menu_settings_gear(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    let cx = 32.0_f32;
    let cy = 32.0_f32;
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        let vt = ((py - 8.0) / 48.0).clamp(0.0, 1.0);
        let metal = grad3([0.92, 0.95, 0.99], [0.68, 0.75, 0.86], [0.49, 0.57, 0.70], vt);
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            paint_contact_shadow(c, x, y, px, py);
            let mut sd = sdf_circle(px, py, cx, cy, 18.0);
            for i in 0..8 {
                let ang = (i as f32) * std::f32::consts::FRAC_PI_4;
                let tx = cx + ang.cos() * 19.5;
                let ty = cy + ang.sin() * 19.5;
                let tooth = sdf_oriented_box(px, py, tx, ty, 5.2, 5.2, 2.2, ang);
                sd = sd.min(tooth);
            }
            let hole = sdf_circle(px, py, cx, cy, 7.6);
            let sd_gear = sd.max(-hole);
            paint_outlined(c, x, y, sd_gear, metal, ink, 2.2, aa);

            // Golden inner hub ring around the transparent hole.
            let ring = sdf_ring(px, py, cx, cy, 10.6, 4.2);
            paint_outlined(c, x, y, ring, [1.0, 0.82, 0.24], ink, 1.3, aa);
            paint_specular_dot(c, x, y, px, py, 22.0, 18.0, 4.2, 2.1, -0.65, 0.78, aa);
        }
    }
}

fn draw_menu_quit_door(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        let vt = ((py - 10.0) / 44.0).clamp(0.0, 1.0);
        let door_col = grad3([1.0, 0.45, 0.63], [0.93, 0.26, 0.49], [0.76, 0.14, 0.36], vt);
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            paint_contact_shadow(c, x, y, px, py);
            // Outer rounded berry doorframe with warm butter-cream open interior.
            let frame = sdf_rounded_box(px, py, 24.5, 32.0, 14.5, 20.5, 5.0);
            paint_outlined(c, x, y, frame, door_col, ink, 2.3, aa);
            let open = sdf_rounded_box(px, py, 26.0, 33.5, 9.2, 16.0, 3.0);
            paint_outlined(c, x, y, open, [1.0, 0.96, 0.84], ink, 1.5, aa);

            // Chunky golden exit arrow pointing right out of the door.
            let shaft = sdf_rounded_box(px, py, 34.0, 32.0, 9.0, 4.6, 2.4);
            let tip = sdf_triangle(px, py, (54.0, 32.0), (40.5, 21.0), (40.5, 43.0)) - 1.5;
            let arrow_col = grad3([1.0, 0.94, 0.44], [1.0, 0.76, 0.16], [0.90, 0.56, 0.08], vt);
            paint_outlined(c, x, y, shaft.min(tip), arrow_col, ink, 2.1, aa);
            paint_specular_dot(c, x, y, px, py, 16.0, 19.0, 2.2, 5.0, 0.0, 0.62, aa);
        }
    }
}

fn draw_menu_back_arrow(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        let vt = ((py - 14.0) / 36.0).clamp(0.0, 1.0);
        let fill = grad3([1.0, 0.95, 0.46], [1.0, 0.78, 0.18], [0.92, 0.54, 0.08], vt);
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            paint_contact_shadow(c, x, y, px, py);
            let shaft = sdf_rounded_box(px, py, 37.5, 32.0, 13.5, 6.8, 3.6);
            let head = sdf_triangle(px, py, (10.5, 32.0), (30.5, 14.5), (30.5, 49.5)) - 2.0;
            paint_outlined(c, x, y, shaft.min(head), fill, ink, 2.4, aa);
            paint_specular_dot(c, x, y, px, py, 26.5, 22.5, 5.5, 2.2, -0.58, 0.75, aa);
        }
    }
}

fn draw_menu_trash(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        let vt = ((py - 14.0) / 40.0).clamp(0.0, 1.0);
        // Bright ivory to cool-silver (#F8F5EE -> #DCE3EC) pops vividly on berry-pink buttons.
        let can_col = lerp3([0.973, 0.961, 0.933], [0.863, 0.890, 0.925], vt);
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            paint_contact_shadow(c, x, y, px, py);
            let t = ((py - 22.0) / 30.0).clamp(0.0, 1.0);
            let hw = lerp(16.0, 12.8, t);
            let bin = sdf_rounded_box(px, py, 32.0, 38.0, hw, 15.0, 4.5);
            paint_outlined(c, x, y, bin, can_col, ink, 2.6, aa);

            // Three crisp recessed cool-slate vertical slats inside the can.
            for rx in [25.0_f32, 32.0_f32, 39.0_f32] {
                let rib = sdf_capsule(px, py, rx, 29.0, rx, 46.5, 2.0);
                if coverage(rib, aa) > 0.0 {
                    c.blend(x, y, [0.48, 0.54, 0.64], coverage(rib, aa) * 0.88);
                }
            }

            // Rounded top handle + crisp ivory-silver lid.
            let handle = sdf_rounded_box(px, py, 32.0, 12.5, 6.2, 3.0, 2.4);
            paint_outlined(c, x, y, handle, [0.973, 0.961, 0.933], ink, 2.3, aa);
            let lid = sdf_rounded_box(px, py, 32.0, 19.0, 19.5, 4.4, 3.4);
            let lid_col = lerp3([1.0, 0.992, 0.976], [0.863, 0.890, 0.925], ((py - 14.5) / 9.0).clamp(0.0, 1.0));
            paint_outlined(c, x, y, lid, lid_col, ink, 2.5, aa);
            paint_specular_dot(c, x, y, px, py, 21.0, 18.0, 5.5, 1.6, 0.0, 0.85, aa);
        }
    }
}

fn draw_menu_multiplayer(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        let vt = ((py - 12.0) / 42.0).clamp(0.0, 1.0);
        let back_col = grad3([1.0, 0.86, 0.36], [1.0, 0.62, 0.16], [0.88, 0.44, 0.08], vt);
        let front_col = grad3([0.36, 0.89, 0.92], [0.10, 0.71, 0.75], [0.06, 0.50, 0.56], vt);
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            paint_contact_shadow(c, x, y, px, py);
            // Back companion (warm tangerine-gold).
            let b_ear1 = sdf_circle(px, py, 38.0, 16.0, 3.2);
            let b_ear2 = sdf_circle(px, py, 48.0, 16.5, 3.2);
            let b_head = sdf_circle(px, py, 42.5, 24.0, 8.8);
            let b_body = sdf_ellipse(px, py, 42.5, 45.0, 13.0, 13.0, 0.0).max(py - 51.0);
            paint_outlined(c, x, y, b_head.min(b_ear1).min(b_ear2).min(b_body), back_col, ink, 2.2, aa);

            // Front companion (bright candy teal).
            let f_ear1 = sdf_circle(px, py, 19.0, 17.5, 3.6);
            let f_ear2 = sdf_circle(px, py, 31.0, 17.5, 3.6);
            let f_head = sdf_circle(px, py, 25.0, 26.5, 10.2);
            let f_body = sdf_ellipse(px, py, 25.0, 48.5, 14.8, 14.0, 0.0).max(py - 53.0);
            paint_outlined(c, x, y, f_head.min(f_ear1).min(f_ear2).min(f_body), front_col, ink, 2.3, aa);

            // Friendly glossy highlights.
            paint_specular_dot(c, x, y, px, py, 20.5, 22.0, 3.2, 1.8, -0.5, 0.72, aa);
            paint_specular_dot(c, x, y, px, py, 39.0, 20.0, 2.6, 1.5, -0.5, 0.65, aa);
        }
    }
}

fn draw_menu_copy(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            paint_contact_shadow(c, x, y, px, py);
            // Back aqua-cream sheet.
            let back = sdf_rounded_box(px, py, 25.5, 25.5, 13.5, 16.5, 4.2);
            paint_outlined(c, x, y, back, [0.76, 0.94, 0.96], ink, 2.2, aa);

            // Front bright milky-white sheet with caramel text bars.
            let front = sdf_rounded_box(px, py, 37.5, 36.5, 13.5, 16.5, 4.2);
            paint_outlined(c, x, y, front, [1.0, 0.99, 0.95], ink, 2.3, aa);
            for (ly, x1) in [(29.0_f32, 44.5_f32), (36.0_f32, 44.5_f32), (43.0_f32, 40.0_f32)] {
                let line = sdf_capsule(px, py, 30.0, ly, x1, ly, 1.7);
                if coverage(line, aa) > 0.0 {
                    c.blend(x, y, [0.16, 0.68, 0.73], coverage(line, aa) * 0.85);
                }
            }
            paint_specular_dot(c, x, y, px, py, 19.0, 15.0, 3.8, 1.8, -0.35, 0.70, aa);
        }
    }
}

fn draw_menu_signal(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    let cx = 32.0_f32;
    let cy = 44.5_f32;
    let up_ang = -std::f32::consts::FRAC_PI_2;
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        let vt = ((py - 10.0) / 40.0).clamp(0.0, 1.0);
        let wave_col = grad3([0.36, 0.90, 0.92], [0.10, 0.71, 0.75], [0.06, 0.54, 0.60], vt);
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            let arc_out = sdf_arc(px, py, cx, cy, 27.5, 6.2, up_ang, 0.88);
            let arc_mid = sdf_arc(px, py, cx, cy, 17.5, 6.0, up_ang, 0.84);
            paint_outlined(c, x, y, arc_out.min(arc_mid), wave_col, ink, 2.0, aa);

            // Glowing lime-gold signal dot at bottom.
            let dot = sdf_circle(px, py, cx, cy, 7.2);
            paint_outlined(c, x, y, dot, [1.0, 0.82, 0.22], ink, 2.2, aa);
            paint_specular_dot(c, x, y, px, py, cx - 2.2, cy - 2.4, 2.4, 1.4, -0.5, 0.82, aa);
        }
    }
}

fn draw_menu_refresh(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    let cx = 32.0_f32;
    let cy = 32.0_f32;
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        let vt = ((py - 10.0) / 44.0).clamp(0.0, 1.0);
        // Ivory-cream to sunny-lemon (#FFFDF6 -> #FFE985) pops on teal, purple, pink & cream buttons.
        let arrow_col = lerp3([1.0, 0.992, 0.965], [1.0, 0.914, 0.522], vt);
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            // Upper-left to top-right arc + arrowhead.
            let a1 = sdf_arc(px, py, cx, cy, 17.5, 7.2, -1.9, 1.05);
            let h1 = sdf_triangle(px, py, (47.5, 27.0), (36.5, 12.2), (52.5, 11.8)) - 1.2;
            paint_outlined(c, x, y, a1.min(h1), arrow_col, ink, 2.6, aa);

            // Lower-right to bottom-left arc + arrowhead.
            let a2 = sdf_arc(px, py, cx, cy, 17.5, 7.2, 1.24, 1.05);
            let h2 = sdf_triangle(px, py, (16.5, 37.0), (27.5, 51.8), (11.5, 52.2)) - 1.2;
            paint_outlined(c, x, y, a2.min(h2), arrow_col, ink, 2.6, aa);
            paint_specular_dot(c, x, y, px, py, 21.5, 17.5, 3.8, 1.8, -0.7, 0.85, aa);
            paint_specular_dot(c, x, y, px, py, 42.5, 45.5, 3.2, 1.5, -0.7, 0.58, aa);
        }
    }
}

// ---------------------------------------------------------------------------
// HUD & Activities Sticker Icons
// ---------------------------------------------------------------------------

fn draw_megaphone(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        let vt = ((py - 10.0) / 44.0).clamp(0.0, 1.0);
        let cone_col = grad3([1.0, 0.45, 0.62], [0.94, 0.25, 0.45], [0.78, 0.14, 0.30], vt);
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            paint_contact_shadow(c, x, y, px, py);
            // Tilted wooden/cream handle beneath cone.
            let handle = sdf_capsule(px, py, 23.0, 36.0, 27.5, 50.0, 4.2);
            paint_outlined(c, x, y, handle, [0.95, 0.74, 0.32], ink, 2.1, aa);

            // Cone body (wide on right, narrow on left).
            let cone_tri = sdf_triangle(px, py, (10.5, 34.0), (41.0, 11.5), (47.0, 41.0)) - 2.4;
            paint_outlined(c, x, y, cone_tri, cone_col, ink, 2.2, aa);

            // Golden mouth rim on right edge.
            let rim = sdf_ellipse(px, py, 44.0, 26.2, 5.2, 15.2, -0.22);
            paint_outlined(c, x, y, rim, [1.0, 0.88, 0.34], ink, 2.0, aa);

            // Back mouthpiece cap.
            let cap = sdf_circle(px, py, 12.5, 33.5, 6.2);
            paint_outlined(c, x, y, cap, [1.0, 0.96, 0.90], ink, 2.0, aa);

            // Two cheerful shout rays.
            let r1 = sdf_capsule(px, py, 51.0, 16.0, 56.5, 11.5, 1.9);
            let r2 = sdf_capsule(px, py, 52.0, 25.0, 57.5, 24.5, 1.9);
            paint_outlined(c, x, y, r1.min(r2), [1.0, 0.84, 0.22], ink, 1.4, aa);
            paint_specular_dot(c, x, y, px, py, 27.5, 24.5, 5.0, 2.0, -0.58, 0.72, aa);
        }
    }
}

fn draw_stopwatch(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    let cx = 32.0_f32;
    let cy = 35.5_f32;
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        let vt = ((py - 12.0) / 44.0).clamp(0.0, 1.0);
        let shell = grad3([0.40, 0.88, 0.94], [0.10, 0.68, 0.78], [0.06, 0.48, 0.58], vt);
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            paint_contact_shadow(c, x, y, px, py);
            // Side pusher + top crown button.
            let side_btn = sdf_oriented_box(px, py, 46.5, 19.5, 4.2, 3.0, 1.8, 0.75);
            let stem = sdf_rounded_box(px, py, cx, 13.0, 3.6, 4.5, 1.6);
            let plunger = sdf_rounded_box(px, py, cx, 8.8, 7.2, 3.0, 2.4);
            paint_outlined(c, x, y, side_btn.min(stem).min(plunger), [1.0, 0.82, 0.24], ink, 2.0, aa);

            // Round teal stopwatch body + milky-white dial face.
            let body = sdf_circle(px, py, cx, cy, 19.5);
            paint_outlined(c, x, y, body, shell, ink, 2.4, aa);
            let face = sdf_circle(px, py, cx, cy, 14.0);
            paint_outlined(c, x, y, face, [1.0, 0.99, 0.95], ink, 1.8, aa);

            // Four cardinal tick dots.
            for (tx, ty) in [(cx, cy - 10.6), (cx + 10.6, cy), (cx, cy + 10.6), (cx - 10.6, cy)] {
                let tick = sdf_circle(px, py, tx, ty, 1.4);
                if coverage(tick, aa) > 0.0 {
                    c.blend(x, y, [0.58, 0.42, 0.28], coverage(tick, aa));
                }
            }

            // Bold orange timer hand + espresso center pin.
            let hand = sdf_capsule(px, py, cx, cy, cx + 6.8, cy - 6.8, 2.0);
            if coverage(hand, aa) > 0.0 {
                c.blend(x, y, [0.98, 0.36, 0.16], coverage(hand, aa));
            }
            let pin = sdf_circle(px, py, cx, cy, 2.6);
            if coverage(pin, aa) > 0.0 {
                c.blend(x, y, ink, coverage(pin, aa));
            }
            paint_specular_dot(c, x, y, px, py, 22.0, 24.5, 4.0, 2.0, -0.68, 0.68, aa);
        }
    }
}

fn draw_checkered_flag(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            paint_contact_shadow(c, x, y, px, py);
            // Wavy rounded flag cloth to the right of the pole.
            let wave = ((px - 20.0) * 0.20).sin() * 2.2;
            let cloth = sdf_rounded_box(px, py - wave, 37.0, 25.0, 17.5, 12.0, 3.0);
            let col_idx = ((px - 19.0) / 8.75).floor() as i32;
            let row_idx = ((py - wave - 13.0) / 8.0).floor() as i32;
            let checker = if (col_idx + row_idx).rem_euclid(2) == 0 {
                [1.0, 0.99, 0.95]
            } else {
                ink
            };
            paint_outlined(c, x, y, cloth, checker, ink, 2.3, aa);

            // Sturdy caramel flagpole + gold top finial.
            let pole = sdf_capsule(px, py, 18.0, 11.0, 18.0, 53.0, 3.0);
            paint_outlined(c, x, y, pole, [0.76, 0.52, 0.28], ink, 2.1, aa);
            let finial = sdf_circle(px, py, 18.0, 10.5, 4.5);
            paint_outlined(c, x, y, finial, [1.0, 0.84, 0.24], ink, 1.9, aa);
            paint_specular_dot(c, x, y, px, py, 27.0, 18.0, 4.2, 1.6, -0.2, 0.55, aa);
        }
    }
}

fn draw_target(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    let cx = 32.0_f32;
    let cy = 32.0_f32;
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            paint_contact_shadow(c, x, y, px, py);
            let r1 = sdf_circle(px, py, cx, cy, 22.0);
            paint_outlined(c, x, y, r1, [0.96, 0.24, 0.36], ink, 2.4, aa);
            let r2 = sdf_circle(px, py, cx, cy, 15.2);
            paint_outlined(c, x, y, r2, [1.0, 0.99, 0.95], ink, 1.3, aa);
            let r3 = sdf_circle(px, py, cx, cy, 9.6);
            paint_outlined(c, x, y, r3, [0.96, 0.24, 0.36], ink, 1.1, aa);
            let bull = sdf_circle(px, py, cx, cy, 4.8);
            paint_outlined(c, x, y, bull, [1.0, 0.86, 0.22], ink, 1.1, aa);

            // Cute teal dart stuck right into the bullseye from upper right.
            let shaft = sdf_capsule(px, py, cx + 1.5, cy - 1.5, 51.0, 13.0, 2.1);
            let fletch = sdf_triangle(px, py, (44.0, 20.0), (50.0, 8.0), (57.0, 16.0)) - 1.0;
            paint_outlined(c, x, y, shaft.min(fletch), [0.18, 0.80, 0.84], ink, 1.6, aa);
            paint_specular_dot(c, x, y, px, py, 20.0, 20.5, 4.4, 2.2, -0.68, 0.72, aa);
        }
    }
}

fn draw_checklist(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        let vt = ((py - 10.0) / 44.0).clamp(0.0, 1.0);
        let board_col = grad3([0.84, 0.62, 0.34], [0.71, 0.48, 0.22], [0.58, 0.36, 0.14], vt);
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            paint_contact_shadow(c, x, y, px, py);
            let board = sdf_rounded_box(px, py, 32.0, 34.0, 18.5, 20.5, 5.2);
            paint_outlined(c, x, y, board, board_col, ink, 2.3, aa);
            let page = sdf_rounded_box(px, py, 32.0, 35.5, 14.0, 15.8, 3.2);
            paint_outlined(c, x, y, page, [1.0, 0.99, 0.95], ink, 1.6, aa);

            // Metallic clip at top center.
            let clip = sdf_rounded_box(px, py, 32.0, 13.5, 8.8, 4.2, 2.8);
            paint_outlined(c, x, y, clip, [0.92, 0.94, 0.98], ink, 2.0, aa);

            // Three lime check dots + caramel horizontal bar items.
            for (i, ry) in [26.5_f32, 35.5_f32, 44.5_f32].iter().enumerate() {
                let dot = sdf_circle(px, py, 23.5, *ry, 2.8);
                let dot_col = if i < 2 {
                    [0.31, 0.77, 0.15]
                } else {
                    [1.0, 0.78, 0.20]
                };
                paint_outlined(c, x, y, dot, dot_col, ink, 1.0, aa);
                let line = sdf_capsule(px, py, 30.0, *ry, 41.5, *ry, 1.8);
                if coverage(line, aa) > 0.0 {
                    c.blend(x, y, [0.68, 0.52, 0.34], coverage(line, aa));
                }
            }
            paint_specular_dot(c, x, y, px, py, 28.0, 12.2, 3.5, 1.2, 0.0, 0.78, aa);
        }
    }
}

fn draw_magnifier(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            paint_contact_shadow(c, x, y, px, py);
            // Warm wooden handle diagonal down-right.
            let handle = sdf_capsule(px, py, 37.0, 37.0, 51.0, 51.0, 4.8);
            paint_outlined(c, x, y, handle, [0.84, 0.48, 0.18], ink, 2.3, aa);

            // Golden bezel ring + sky-glass lens.
            let bezel = sdf_circle(px, py, 26.5, 26.5, 16.5);
            paint_outlined(c, x, y, bezel, [1.0, 0.80, 0.22], ink, 2.4, aa);
            let lens = sdf_circle(px, py, 26.5, 26.5, 11.4);
            let lens_col = lerp3([0.74, 0.96, 1.0], [0.30, 0.80, 0.96], ((py - 15.0) / 22.0).clamp(0.0, 1.0));
            paint_outlined(c, x, y, lens, lens_col, ink, 1.6, aa);
            paint_specular_dot(c, x, y, px, py, 21.8, 21.5, 4.2, 2.0, -0.72, 0.86, aa);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MedalTint {
    Gold,
    Silver,
    Bronze,
    Empty,
}

fn draw_medal(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32, tint: MedalTint) {
    let (top, mid, bot, rib_a, rib_b) = match tint {
        MedalTint::Gold => (
            [1.0, 0.95, 0.44],
            [1.0, 0.78, 0.16],
            [0.88, 0.54, 0.08],
            [0.95, 0.24, 0.42],
            [0.78, 0.14, 0.30],
        ),
        MedalTint::Silver => (
            [0.96, 0.98, 1.0],
            [0.74, 0.82, 0.92],
            [0.52, 0.62, 0.75],
            [0.18, 0.72, 0.84],
            [0.09, 0.50, 0.66],
        ),
        MedalTint::Bronze => (
            [0.96, 0.72, 0.46],
            [0.82, 0.50, 0.22],
            [0.62, 0.34, 0.12],
            [0.62, 0.36, 0.92],
            [0.44, 0.22, 0.72],
        ),
        MedalTint::Empty => (
            [0.95, 0.90, 0.80],
            [0.87, 0.79, 0.65],
            [0.76, 0.66, 0.51],
            [0.78, 0.69, 0.57],
            [0.66, 0.57, 0.45],
        ),
    };
    let is_empty = tint == MedalTint::Empty;
    let cx = 32.0_f32;
    let cy = 37.5_f32;
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        let vt = ((py - 20.0) / 36.0).clamp(0.0, 1.0);
        let coin_col = grad3(top, mid, bot, vt);
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            paint_contact_shadow(c, x, y, px, py);
            // Twin ribbon straps fanning upward.
            let rl = sdf_oriented_box(px, py, 24.0, 17.0, 6.2, 10.5, 2.5, -0.34);
            let rr = sdf_oriented_box(px, py, 40.0, 17.0, 6.2, 10.5, 2.5, 0.34);
            paint_outlined(c, x, y, rl, rib_a, ink, 2.0, aa);
            paint_outlined(c, x, y, rr, rib_b, ink, 2.0, aa);

            // Plump medallion disc + recessed inner rim.
            let disc = sdf_circle(px, py, cx, cy, 17.5);
            paint_outlined(c, x, y, disc, coin_col, ink, 2.3, aa);
            let inner_rim = sdf_ring(px, py, cx, cy, 13.0, 1.6);
            if coverage(inner_rim, aa) > 0.0 {
                let rim_col = if is_empty {
                    [0.66, 0.56, 0.42]
                } else {
                    [1.0, 0.98, 0.90]
                };
                c.blend(x, y, rim_col, coverage(inner_rim, aa) * 0.58);
            }

            // Center 5-point star (recessed silhouette when unearned).
            let star = sdf_star(px, py, cx, cy, 9.2, 0.48, 5);
            let (star_fill, star_outline_w) = if is_empty {
                ([0.74, 0.64, 0.49], 1.1)
            } else {
                ([1.0, 0.99, 0.90], 1.2)
            };
            paint_outlined(c, x, y, star, star_fill, ink, star_outline_w, aa);
            let spec_alpha = if is_empty { 0.42 } else { 0.72 };
            paint_specular_dot(c, x, y, px, py, 22.5, 27.5, 4.0, 2.0, -0.68, spec_alpha, aa);
        }
    }
}

fn draw_check_badge(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    let cx = 32.0_f32;
    let cy = 32.0_f32;
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        let vt = ((py - 10.0) / 44.0).clamp(0.0, 1.0);
        let badge_col = grad3([0.56, 0.93, 0.32], [0.31, 0.77, 0.15], [0.17, 0.58, 0.08], vt);
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            paint_contact_shadow(c, x, y, px, py);
            let disc = sdf_circle(px, py, cx, cy, 21.5);
            paint_outlined(c, x, y, disc, badge_col, ink, 2.4, aa);
            paint_specular_dot(c, x, y, px, py, 22.0, 19.0, 5.2, 2.4, -0.65, 0.58, aa);

            // Chunky milky-white checkmark.
            let c1 = sdf_capsule(px, py, 21.0, 33.5, 28.5, 41.0, 4.1);
            let c2 = sdf_capsule(px, py, 28.5, 41.0, 44.5, 23.0, 4.1);
            paint_outlined(c, x, y, c1.min(c2), [1.0, 0.99, 0.96], ink, 1.8, aa);
        }
    }
}

fn draw_lock_badge(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        let vt = ((py - 26.0) / 28.0).clamp(0.0, 1.0);
        let body_col = grad3([1.0, 0.92, 0.42], [1.0, 0.76, 0.18], [0.88, 0.56, 0.08], vt);
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            paint_contact_shadow(c, x, y, px, py);
            // Glossy silver U-shackle behind lock body.
            let arch = sdf_arc(px, py, 32.0, 24.5, 10.5, 5.4, -std::f32::consts::FRAC_PI_2, 1.57);
            let leg_l = sdf_capsule(px, py, 21.5, 24.5, 21.5, 31.0, 2.7);
            let leg_r = sdf_capsule(px, py, 42.5, 24.5, 42.5, 31.0, 2.7);
            paint_outlined(c, x, y, arch.min(leg_l).min(leg_r), [0.88, 0.92, 0.97], ink, 2.2, aa);

            // Chubby golden padlock body.
            let body = sdf_rounded_box(px, py, 32.0, 40.5, 16.5, 13.0, 5.2);
            paint_outlined(c, x, y, body, body_col, ink, 2.3, aa);

            // Espresso keyhole.
            let kh_c = sdf_circle(px, py, 32.0, 38.5, 3.8);
            let kh_s = sdf_capsule(px, py, 32.0, 39.5, 32.0, 45.8, 2.2);
            if coverage(kh_c.min(kh_s), aa) > 0.0 {
                c.blend(x, y, ink, coverage(kh_c.min(kh_s), aa));
            }
            paint_specular_dot(c, x, y, px, py, 21.5, 32.5, 4.2, 1.8, -0.3, 0.72, aa);
        }
    }
}

fn draw_compass_go(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    let cx = 32.0_f32;
    let cy = 32.0_f32;
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        let vt = ((py - 10.0) / 44.0).clamp(0.0, 1.0);
        let bezel_col = grad3([0.40, 0.90, 0.92], [0.10, 0.71, 0.75], [0.06, 0.50, 0.56], vt);
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            paint_contact_shadow(c, x, y, px, py);
            let outer = sdf_circle(px, py, cx, cy, 22.0);
            paint_outlined(c, x, y, outer, bezel_col, ink, 2.4, aa);
            let dial = sdf_circle(px, py, cx, cy, 16.5);
            paint_outlined(c, x, y, dial, [1.0, 0.99, 0.95], ink, 1.8, aa);

            // Red north-east needle + slate-cream south-west needle.
            let north = sdf_triangle(px, py, (44.0, 20.0), (27.5, 27.5), (36.5, 36.5));
            let south = sdf_triangle(px, py, (20.0, 44.0), (27.5, 27.5), (36.5, 36.5));
            paint_outlined(c, x, y, south, [0.76, 0.84, 0.92], ink, 1.4, aa);
            paint_outlined(c, x, y, north, [0.96, 0.24, 0.34], ink, 1.5, aa);
            let rivet = sdf_circle(px, py, cx, cy, 3.0);
            paint_outlined(c, x, y, rivet, [1.0, 0.86, 0.22], ink, 1.2, aa);
            paint_specular_dot(c, x, y, px, py, 21.0, 20.0, 3.8, 1.8, -0.7, 0.72, aa);
        }
    }
}

fn draw_keycap_prompt(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            paint_contact_shadow(c, x, y, px, py);
            // Molded 3D lower key skirt (warm caramel).
            let base = sdf_rounded_box(px, py, 32.0, 35.5, 21.5, 18.0, 8.0);
            paint_outlined(c, x, y, base, [0.82, 0.69, 0.48], ink, 2.4, aa);

            // Bright creamy-white top cap face.
            let cap = sdf_rounded_box(px, py, 32.0, 29.0, 18.5, 15.0, 6.2);
            let cap_col = lerp3([1.0, 1.0, 0.99], [0.97, 0.93, 0.84], ((py - 14.0) / 30.0).clamp(0.0, 1.0));
            paint_outlined(c, x, y, cap, cap_col, ink, 1.9, aa);

            // Tactile golden diamond tap emblem centered on top face.
            let gem = sdf_star(px, py, 32.0, 29.0, 7.6, 0.52, 4);
            paint_outlined(c, x, y, gem, [1.0, 0.78, 0.20], ink, 1.4, aa);
            paint_specular_dot(c, x, y, px, py, 20.0, 20.0, 4.0, 1.7, -0.3, 0.80, aa);
        }
    }
}

// ---------------------------------------------------------------------------
// Controls & Abilities Sticker Icons
// ---------------------------------------------------------------------------

fn draw_gamepad(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        let vt = ((py - 16.0) / 32.0).clamp(0.0, 1.0);
        let shell = grad3([0.74, 0.56, 1.0], [0.58, 0.32, 0.92], [0.42, 0.18, 0.74], vt);
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            paint_contact_shadow(c, x, y, px, py);
            // Soft rounded shoulder bumpers.
            let lb = sdf_rounded_box(px, py, 20.0, 18.5, 6.5, 3.5, 2.5);
            let rb = sdf_rounded_box(px, py, 44.0, 18.5, 6.5, 3.5, 2.5);
            paint_outlined(c, x, y, lb.min(rb), [1.0, 0.82, 0.28], ink, 2.0, aa);

            // Plump rounded grips + center bridge.
            let grip_l = sdf_circle(px, py, 19.5, 34.0, 13.5);
            let grip_r = sdf_circle(px, py, 44.5, 34.0, 13.5);
            let mid = sdf_rounded_box(px, py, 32.0, 31.0, 15.0, 10.5, 6.0);
            paint_outlined(c, x, y, grip_l.min(grip_r).min(mid), shell, ink, 2.4, aa);

            // Golden D-pad on left.
            let dh = sdf_rounded_box(px, py, 20.5, 33.0, 6.2, 2.4, 1.4);
            let dv = sdf_rounded_box(px, py, 20.5, 33.0, 2.4, 6.2, 1.4);
            paint_outlined(c, x, y, dh.min(dv), [1.0, 0.96, 0.82], ink, 1.2, aa);

            // Candy face buttons on right.
            let b_top = sdf_circle(px, py, 44.0, 28.5, 3.0);
            let b_bot = sdf_circle(px, py, 44.0, 37.5, 3.0);
            let b_r = sdf_circle(px, py, 48.6, 33.0, 3.0);
            paint_outlined(c, x, y, b_top, [1.0, 0.84, 0.24], ink, 1.1, aa);
            paint_outlined(c, x, y, b_bot, [0.36, 0.88, 0.24], ink, 1.1, aa);
            paint_outlined(c, x, y, b_r, [1.0, 0.36, 0.56], ink, 1.1, aa);
            paint_specular_dot(c, x, y, px, py, 24.0, 23.5, 4.8, 1.8, -0.18, 0.58, aa);
        }
    }
}

fn draw_keyboard_mouse(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            paint_contact_shadow(c, x, y, px, py);
            // Left chunky cream keyboard tray.
            let kb = sdf_rounded_box(px, py, 24.5, 34.0, 15.5, 11.5, 4.0);
            paint_outlined(c, x, y, kb, [1.0, 0.97, 0.90], ink, 2.2, aa);
            // Top key rows + spacebar.
            for kx in [15.5_f32, 21.5_f32, 27.5_f32, 33.5_f32] {
                let k1 = sdf_rounded_box(px, py, kx, 29.0, 2.0, 2.0, 0.7);
                let k2 = sdf_rounded_box(px, py, kx, 34.5, 2.0, 2.0, 0.7);
                if coverage(k1.min(k2), aa) > 0.0 {
                    c.blend(x, y, [0.76, 0.62, 0.44], coverage(k1.min(k2), aa));
                }
            }
            let space = sdf_rounded_box(px, py, 24.5, 40.2, 9.0, 1.9, 0.9);
            if coverage(space, aa) > 0.0 {
                c.blend(x, y, [1.0, 0.76, 0.20], coverage(space, aa));
            }

            // Right cute rounded teal computer mouse.
            let mouse = sdf_rounded_box(px, py, 49.0, 34.0, 7.6, 12.0, 7.0);
            paint_outlined(c, x, y, mouse, [0.22, 0.80, 0.86], ink, 2.2, aa);
            let wheel = sdf_capsule(px, py, 49.0, 26.5, 49.0, 31.0, 1.5);
            paint_outlined(c, x, y, wheel, [1.0, 0.96, 0.84], ink, 0.9, aa);
            paint_specular_dot(c, x, y, px, py, 46.0, 27.5, 2.0, 3.2, 0.2, 0.70, aa);
        }
    }
}

fn draw_camera_lens(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        let vt = ((py - 16.0) / 34.0).clamp(0.0, 1.0);
        let body_col = grad3([1.0, 0.97, 0.90], [0.95, 0.89, 0.78], [0.85, 0.76, 0.62], vt);
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            paint_contact_shadow(c, x, y, px, py);
            // Coral shutter button + top flash bump.
            let shutter = sdf_rounded_box(px, py, 19.0, 17.5, 4.2, 2.8, 1.6);
            paint_outlined(c, x, y, shutter, [0.96, 0.30, 0.48], ink, 1.8, aa);
            let bump = sdf_rounded_box(px, py, 32.0, 17.5, 8.8, 4.5, 3.0);
            paint_outlined(c, x, y, bump, [0.22, 0.78, 0.84], ink, 2.1, aa);

            // Retro camera body with teal center stripe.
            let body = sdf_rounded_box(px, py, 32.0, 34.0, 21.5, 14.5, 6.2);
            paint_outlined(c, x, y, body, body_col, ink, 2.4, aa);
            if sd_inside_band(body, py, 27.5, 40.5) {
                c.blend(x, y, [0.16, 0.72, 0.78], coverage(body + 0.8, aa));
            }

            // Big glossy lens ring + deep sapphire glass.
            let ring = sdf_circle(px, py, 32.0, 34.0, 10.6);
            paint_outlined(c, x, y, ring, [0.95, 0.97, 0.99], ink, 2.1, aa);
            let glass = sdf_circle(px, py, 32.0, 34.0, 6.8);
            let glass_col = lerp3([0.36, 0.66, 0.96], [0.18, 0.28, 0.54], ((py - 27.0) / 14.0).clamp(0.0, 1.0));
            paint_outlined(c, x, y, glass, glass_col, ink, 1.2, aa);
            paint_specular_dot(c, x, y, px, py, 29.0, 31.2, 2.6, 1.6, -0.6, 0.88, aa);
        }
    }
}

#[inline]
fn sd_inside_band(sd: f32, py: f32, y0: f32, y1: f32) -> bool {
    sd < -0.5 && py >= y0 && py <= y1
}

fn draw_sound_speaker(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        let vt = ((py - 12.0) / 40.0).clamp(0.0, 1.0);
        let horn_col = grad3([0.40, 0.88, 0.92], [0.12, 0.71, 0.76], [0.07, 0.52, 0.58], vt);
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            paint_contact_shadow(c, x, y, px, py);
            // Speaker box + flared horn cone.
            let rear = sdf_rounded_box(px, py, 16.5, 32.0, 6.5, 9.0, 3.0);
            let cone = sdf_triangle(px, py, (12.0, 32.0), (34.0, 12.5), (34.0, 51.5)) - 2.2;
            paint_outlined(c, x, y, rear.min(cone), horn_col, ink, 2.3, aa);

            // Two cheerful golden curved sound waves.
            let w1 = sdf_arc(px, py, 33.0, 32.0, 10.5, 4.6, 0.0, 0.86);
            let w2 = sdf_arc(px, py, 33.0, 32.0, 19.5, 4.6, 0.0, 0.86);
            paint_outlined(c, x, y, w1.min(w2), [1.0, 0.82, 0.22], ink, 1.8, aa);
            paint_specular_dot(c, x, y, px, py, 27.0, 22.0, 3.6, 1.8, -0.6, 0.72, aa);
        }
    }
}

fn draw_display_monitor(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            paint_contact_shadow(c, x, y, px, py);
            // Chunky neck + base foot.
            let neck = sdf_rounded_box(px, py, 32.0, 45.5, 4.8, 5.5, 1.8);
            let foot = sdf_rounded_box(px, py, 32.0, 50.5, 12.5, 3.0, 2.4);
            paint_outlined(c, x, y, neck.min(foot), [0.80, 0.84, 0.90], ink, 2.1, aa);

            // Outer cream-silver monitor bezel.
            let bezel = sdf_rounded_box(px, py, 32.0, 27.5, 22.5, 16.0, 5.0);
            paint_outlined(c, x, y, bezel, [0.96, 0.95, 0.92], ink, 2.4, aa);

            // Vibrant sky-aqua glossy display panel.
            let screen = sdf_rounded_box(px, py, 32.0, 27.0, 18.0, 11.8, 2.8);
            let sky = grad3([0.52, 0.90, 1.0], [0.24, 0.72, 0.95], [0.16, 0.54, 0.82], ((py - 15.0) / 24.0).clamp(0.0, 1.0));
            paint_outlined(c, x, y, screen, sky, ink, 1.6, aa);
            paint_specular_dot(c, x, y, px, py, 22.5, 21.0, 6.2, 2.0, -0.35, 0.76, aa);
        }
    }
}

fn draw_sprint_bolt(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    let top = (42.0, 10.0);
    let l1 = (20.5, 34.0);
    let m1 = (33.5, 34.0);
    let bot = (25.5, 54.5);
    let r1 = (49.0, 29.0);
    let m2 = (35.5, 29.0);
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        let vt = ((py - 10.0) / 44.0).clamp(0.0, 1.0);
        let bolt_col = grad3([1.0, 0.97, 0.44], [1.0, 0.78, 0.14], [1.0, 0.46, 0.10], vt);
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            // Trailing coral-sky speed dashes on the left.
            let d1 = sdf_capsule(px, py, 9.5, 22.0, 21.0, 22.0, 2.6);
            let d2 = sdf_capsule(px, py, 7.5, 32.5, 16.0, 32.5, 2.4);
            let d3 = sdf_capsule(px, py, 11.0, 42.5, 19.5, 42.5, 2.2);
            paint_outlined(c, x, y, d1.min(d2).min(d3), [0.36, 0.88, 0.92], ink, 1.6, aa);

            // Plump electric lightning bolt.
            let sd_bolt = sdf_triangle(px, py, top, l1, m2)
                .min(sdf_triangle(px, py, l1, m1, m2))
                .min(sdf_triangle(px, py, m1, r1, m2))
                .min(sdf_triangle(px, py, m1, bot, r1))
                - 1.0;
            paint_outlined(c, x, y, sd_bolt, bolt_col, ink, 2.2, aa);
            paint_specular_dot(c, x, y, px, py, 33.0, 24.5, 3.0, 1.5, -0.7, 0.78, aa);
        }
    }
}

fn draw_dook_note(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        let vt = ((py - 10.0) / 44.0).clamp(0.0, 1.0);
        let note_col = grad3([1.0, 0.50, 0.74], [0.92, 0.28, 0.56], [0.68, 0.16, 0.56], vt);
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            paint_contact_shadow(c, x, y, px, py);
            let stem_l = sdf_capsule(px, py, 24.5, 21.0, 24.5, 44.0, 3.0);
            let stem_r = sdf_capsule(px, py, 46.5, 16.5, 46.5, 39.5, 3.0);
            let beam = sdf_oriented_box(px, py, 35.5, 18.8, 14.0, 4.4, 2.4, -0.20);
            let head_l = sdf_ellipse(px, py, 19.0, 45.0, 7.6, 5.8, -0.35);
            let head_r = sdf_ellipse(px, py, 41.0, 40.5, 7.6, 5.8, -0.35);
            let sd = stem_l.min(stem_r).min(beam).min(head_l).min(head_r);
            paint_outlined(c, x, y, sd, note_col, ink, 2.2, aa);
            paint_specular_dot(c, x, y, px, py, 16.8, 43.2, 2.4, 1.3, -0.45, 0.78, aa);
            paint_specular_dot(c, x, y, px, py, 38.8, 38.8, 2.4, 1.3, -0.45, 0.78, aa);
        }
    }
}

fn draw_bomb_detonate(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            paint_contact_shadow(c, x, y, px, py);
            // Curling fuse cord.
            let fuse = sdf_arc(px, py, 38.0, 17.0, 7.0, 3.2, -1.9, 1.35);
            paint_outlined(c, x, y, fuse, [0.95, 0.80, 0.52], ink, 1.6, aa);

            // Golden brass neck collar.
            let collar = sdf_oriented_box(px, py, 36.0, 21.5, 5.5, 3.2, 2.0, 0.52);
            paint_outlined(c, x, y, collar, [1.0, 0.80, 0.24], ink, 1.9, aa);

            // Plump glossy plum-espresso bomb body (warm tone, never pure black).
            let sphere = sdf_circle(px, py, 27.5, 37.5, 16.8);
            let bomb_col = grad3([0.50, 0.36, 0.48], [0.36, 0.25, 0.34], [0.27, 0.18, 0.24], ((py - 20.0) / 34.0).clamp(0.0, 1.0));
            paint_outlined(c, x, y, sphere, bomb_col, ink, 2.4, aa);
            paint_specular_dot(c, x, y, px, py, 20.5, 30.0, 4.4, 2.4, -0.68, 0.72, aa);

            // Bright orange-yellow detonation spark burst at fuse tip.
            let spark = sdf_star(px, py, 48.0, 13.5, 8.8, 0.42, 6);
            paint_outlined(c, x, y, spark, [1.0, 0.84, 0.20], ink, 1.4, aa);
            let spark_core = sdf_circle(px, py, 48.0, 13.5, 3.0);
            if coverage(spark_core, aa) > 0.0 {
                c.blend(x, y, [1.0, 0.99, 0.86], coverage(spark_core, aa));
            }
        }
    }
}

fn draw_cycle_arrows(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        let vt = ((py - 12.0) / 40.0).clamp(0.0, 1.0);
        let top_col = grad3([1.0, 0.86, 0.36], [1.0, 0.62, 0.14], [0.90, 0.42, 0.06], vt);
        let bot_col = grad3([0.38, 0.90, 0.92], [0.10, 0.71, 0.75], [0.06, 0.50, 0.56], vt);
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            // Top horizontal swap arrow pointing right.
            let s1 = sdf_rounded_box(px, py, 28.0, 22.5, 14.5, 4.8, 3.2);
            let h1 = sdf_triangle(px, py, (52.5, 22.5), (39.5, 11.5), (39.5, 33.5)) - 1.5;
            paint_outlined(c, x, y, s1.min(h1), top_col, ink, 2.2, aa);

            // Bottom horizontal swap arrow pointing left.
            let s2 = sdf_rounded_box(px, py, 36.0, 41.5, 14.5, 4.8, 3.2);
            let h2 = sdf_triangle(px, py, (11.5, 41.5), (24.5, 30.5), (24.5, 52.5)) - 1.5;
            paint_outlined(c, x, y, s2.min(h2), bot_col, ink, 2.2, aa);
            paint_specular_dot(c, x, y, px, py, 24.0, 19.6, 5.5, 1.5, 0.0, 0.68, aa);
            paint_specular_dot(c, x, y, px, py, 40.0, 38.6, 5.5, 1.5, 0.0, 0.68, aa);
        }
    }
}

fn draw_cancel_cross(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        let vt = ((py - 12.0) / 40.0).clamp(0.0, 1.0);
        // Crisp bright ivory-white (#FFFDF9 -> #F4E6DA) pops vividly on berry-pink & cream buttons.
        let fill = lerp3([1.0, 0.992, 0.976], [0.957, 0.902, 0.855], vt);
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            paint_contact_shadow(c, x, y, px, py);
            let a = sdf_capsule(px, py, 17.5, 17.5, 46.5, 46.5, 6.6);
            let b = sdf_capsule(px, py, 46.5, 17.5, 17.5, 46.5, 6.6);
            paint_outlined(c, x, y, a.min(b), fill, ink, 2.8, aa);
            paint_specular_dot(c, x, y, px, py, 20.0, 18.0, 4.4, 1.9, 0.78, 0.92, aa);
            paint_specular_dot(c, x, y, px, py, 44.0, 18.0, 4.4, 1.9, -0.78, 0.88, aa);
        }
    }
}

// ---------------------------------------------------------------------------
// Wardrobe & Elevator Sticker Icons
// ---------------------------------------------------------------------------

fn draw_slot_head(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        let vt = ((py - 14.0) / 36.0).clamp(0.0, 1.0);
        let knit = grad3([0.40, 0.88, 0.92], [0.12, 0.71, 0.76], [0.06, 0.52, 0.58], vt);
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            paint_contact_shadow(c, x, y, px, py);
            // Fluffy golden pom-pom on top.
            let pom = sdf_circle(px, py, 32.0, 13.5, 6.2);
            paint_outlined(c, x, y, pom, [1.0, 0.88, 0.34], ink, 2.1, aa);

            // Plump rounded beanie dome.
            let dome = sdf_ellipse(px, py, 32.0, 38.0, 19.5, 22.0, 0.0).max(py - 41.0);
            paint_outlined(c, x, y, dome, knit, ink, 2.3, aa);

            // Folded warm-gold cuff brim.
            let cuff = sdf_rounded_box(px, py, 32.0, 44.5, 21.5, 6.2, 5.2);
            paint_outlined(c, x, y, cuff, [1.0, 0.82, 0.24], ink, 2.2, aa);
            paint_specular_dot(c, x, y, px, py, 22.0, 26.5, 4.0, 2.2, -0.6, 0.72, aa);
        }
    }
}

fn draw_slot_face(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        let frame_col = lerp3([1.0, 0.46, 0.62], [0.90, 0.22, 0.46], ((py - 20.0) / 24.0).clamp(0.0, 1.0));
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            paint_contact_shadow(c, x, y, px, py);
            // Curved nose bridge connecting rounded lenses.
            let bridge = sdf_capsule(px, py, 26.0, 27.5, 38.0, 27.5, 2.8);
            paint_outlined(c, x, y, bridge, frame_col, ink, 2.1, aa);

            // Left & right chunky sunglasses frames + glossy teal lenses.
            let fl = sdf_rounded_box(px, py, 19.0, 32.5, 11.2, 9.8, 6.8);
            let fr = sdf_rounded_box(px, py, 45.0, 32.5, 11.2, 9.8, 6.8);
            paint_outlined(c, x, y, fl.min(fr), frame_col, ink, 2.3, aa);

            let ll = sdf_rounded_box(px, py, 19.0, 32.5, 7.6, 6.4, 4.6);
            let lr = sdf_rounded_box(px, py, 45.0, 32.5, 7.6, 6.4, 4.6);
            let glass = lerp3([0.36, 0.80, 0.92], [0.16, 0.34, 0.52], ((py - 26.0) / 14.0).clamp(0.0, 1.0));
            paint_outlined(c, x, y, ll.min(lr), glass, ink, 1.2, aa);
            paint_specular_dot(c, x, y, px, py, 16.0, 29.6, 3.0, 1.4, -0.55, 0.85, aa);
            paint_specular_dot(c, x, y, px, py, 42.0, 29.6, 3.0, 1.4, -0.55, 0.85, aa);
        }
    }
}

fn draw_slot_back(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        let vt = ((py - 14.0) / 40.0).clamp(0.0, 1.0);
        let bag_col = grad3([1.0, 0.66, 0.32], [0.98, 0.44, 0.16], [0.84, 0.28, 0.08], vt);
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            paint_contact_shadow(c, x, y, px, py);
            // Top arched carry handle.
            let handle = sdf_arc(px, py, 32.0, 17.5, 6.5, 4.0, -std::f32::consts::FRAC_PI_2, 1.5);
            paint_outlined(c, x, y, handle, [0.98, 0.80, 0.26], ink, 2.0, aa);

            // Side mini-pouches.
            let sp_l = sdf_rounded_box(px, py, 13.0, 39.0, 3.2, 8.5, 2.5);
            let sp_r = sdf_rounded_box(px, py, 51.0, 39.0, 3.2, 8.5, 2.5);
            paint_outlined(c, x, y, sp_l.min(sp_r), [0.22, 0.78, 0.84], ink, 2.0, aa);

            // Rounded main backpack body.
            let body = sdf_rounded_box(px, py, 32.0, 34.5, 17.5, 19.0, 10.0);
            paint_outlined(c, x, y, body, bag_col, ink, 2.4, aa);

            // Front rounded zippered pocket.
            let pocket = sdf_rounded_box(px, py, 32.0, 41.5, 11.8, 7.6, 4.2);
            paint_outlined(c, x, y, pocket, [1.0, 0.84, 0.34], ink, 1.9, aa);
            let zip = sdf_capsule(px, py, 24.0, 38.0, 40.0, 38.0, 1.3);
            if coverage(zip, aa) > 0.0 {
                c.blend(x, y, ink, coverage(zip, aa) * 0.75);
            }
            paint_specular_dot(c, x, y, px, py, 22.5, 23.0, 4.2, 2.0, -0.45, 0.72, aa);
        }
    }
}

fn draw_slot_feet(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        let vt = ((py - 18.0) / 30.0).clamp(0.0, 1.0);
        let shoe_col = grad3([1.0, 0.44, 0.44], [0.94, 0.22, 0.26], [0.76, 0.12, 0.18], vt);
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            paint_contact_shadow(c, x, y, px, py);
            // High-top sneaker silhouette.
            let ankle = sdf_rounded_box(px, py, 22.0, 29.5, 10.5, 12.5, 5.0);
            let vamp = sdf_ellipse(px, py, 37.5, 39.0, 15.5, 8.2, 0.0);
            paint_outlined(c, x, y, ankle.min(vamp), shoe_col, ink, 2.3, aa);

            // Milky-white rubber toe cap + thick sole.
            let toe = sdf_ellipse(px, py, 46.5, 41.5, 7.2, 6.2, 0.0);
            paint_outlined(c, x, y, toe, [1.0, 0.99, 0.95], ink, 1.9, aa);
            let sole = sdf_rounded_box(px, py, 32.0, 46.5, 21.5, 4.0, 3.2);
            paint_outlined(c, x, y, sole, [1.0, 0.99, 0.95], ink, 2.1, aa);

            // Two crisp white lace stripes.
            for ly in [26.5_f32, 32.0_f32] {
                let lace = sdf_capsule(px, py, 27.5, ly, 33.5, ly - 1.0, 1.4);
                paint_outlined(c, x, y, lace, [1.0, 0.99, 0.96], ink, 0.9, aa);
            }
            paint_specular_dot(c, x, y, px, py, 19.5, 22.5, 3.2, 1.6, -0.3, 0.68, aa);
        }
    }
}

fn draw_slot_hand(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        let vt = ((py - 10.0) / 36.0).clamp(0.0, 1.0);
        // Bright ivory cartoon glove with plump candy-purple cuff pops cleanly on cream & colored tabs.
        let glove_col = grad3([1.0, 0.996, 0.985], [0.98, 0.955, 0.92], [0.90, 0.87, 0.88], vt);
        let cuff_col = grad3([0.74, 0.52, 1.0], [0.58, 0.32, 0.92], [0.44, 0.19, 0.76], ((py - 42.0) / 11.0).clamp(0.0, 1.0));
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            paint_contact_shadow(c, x, y, px, py);
            let palm = sdf_rounded_box(px, py, 33.5, 34.0, 12.6, 10.5, 8.6);
            let f_idx = sdf_capsule(px, py, 23.8, 28.5, 22.8, 15.8, 3.9);
            let f_mid = sdf_capsule(px, py, 30.8, 26.5, 30.6, 12.6, 4.0);
            let f_ring = sdf_capsule(px, py, 37.8, 27.5, 38.2, 14.8, 3.9);
            let f_pink = sdf_capsule(px, py, 44.0, 31.0, 45.2, 21.2, 3.4);
            let thumb = sdf_capsule(px, py, 22.0, 35.8, 13.8, 26.8, 4.2);
            let hand = palm.min(f_idx).min(f_mid).min(f_ring).min(f_pink).min(thumb);
            paint_outlined(c, x, y, hand, glove_col, ink, 2.3, aa);

            // Subtle knuckle creases between fingers so the glove reads crisply at 16–20 px.
            let c1 = sdf_capsule(px, py, 27.0, 20.5, 27.2, 28.0, 0.95);
            let c2 = sdf_capsule(px, py, 34.2, 18.8, 34.2, 27.0, 0.95);
            let c3 = sdf_capsule(px, py, 41.2, 22.0, 41.0, 29.0, 0.95);
            let creases = c1.min(c2).min(c3);
            if coverage(creases, aa) > 0.0 && hand < -0.5 {
                c.blend(x, y, ink, coverage(creases, aa) * 0.55);
            }

            // Plump purple cuff + golden snap button.
            let cuff = sdf_rounded_box(px, py, 33.5, 47.0, 12.8, 5.2, 4.2);
            paint_outlined(c, x, y, cuff, cuff_col, ink, 2.3, aa);
            let snap = sdf_circle(px, py, 39.5, 47.0, 2.2);
            paint_outlined(c, x, y, snap, [1.0, 0.86, 0.28], ink, 1.0, aa);

            paint_specular_dot(c, x, y, px, py, 25.0, 33.0, 3.2, 1.8, -0.5, 0.82, aa);
            paint_specular_dot(c, x, y, px, py, 26.5, 44.6, 4.0, 1.3, 0.0, 0.65, aa);
        }
    }
}

fn draw_slot_fur(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        let vt = ((py - 12.0) / 40.0).clamp(0.0, 1.0);
        let fur_col = grad3([1.0, 0.93, 0.72], [0.92, 0.72, 0.44], [0.68, 0.46, 0.24], vt);
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            paint_contact_shadow(c, x, y, px, py);
            // Plump sweeping fluffy ferret tail silhouette.
            let tip = sdf_circle(px, py, 21.5, 21.0, 10.2);
            let mid = sdf_oriented_box(px, py, 32.0, 33.0, 10.5, 16.0, 10.0, -0.68);
            let base = sdf_circle(px, py, 44.5, 44.5, 8.8);
            let sd = tip.min(mid).min(base);
            paint_outlined(c, x, y, sd, fur_col, ink, 2.4, aa);

            // Signature cozy cinnamon ferret fur band across the tail.
            if sd < -1.0 {
                let d_stripe = ((px + py) - 56.0).abs();
                if d_stripe < 6.0 {
                    let stripe_a = coverage(d_stripe - 6.0, 1.2) * coverage(sd + 1.0, aa);
                    c.blend(x, y, [0.52, 0.31, 0.16], stripe_a * 0.85);
                }
            }
            paint_specular_dot(c, x, y, px, py, 21.0, 16.5, 4.2, 2.0, -0.65, 0.76, aa);
        }
    }
}

fn draw_elevator_doors(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        let vt = ((py - 16.0) / 38.0).clamp(0.0, 1.0);
        let door_col = grad3([0.82, 0.94, 0.98], [0.56, 0.78, 0.88], [0.40, 0.62, 0.74], vt);
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            paint_contact_shadow(c, x, y, px, py);
            // Outer warm-gold elevator portal casing.
            let frame = sdf_rounded_box(px, py, 32.0, 32.0, 20.5, 22.0, 5.2);
            paint_outlined(c, x, y, frame, [1.0, 0.80, 0.28], ink, 2.4, aa);

            // Twin closed sliding doors.
            let dl = sdf_rounded_box(px, py, 22.5, 36.0, 8.2, 14.2, 2.0);
            let dr = sdf_rounded_box(px, py, 41.5, 36.0, 8.2, 14.2, 2.0);
            paint_outlined(c, x, y, dl.min(dr), door_col, ink, 1.8, aa);

            // Top glowing floor indicator badge.
            let sign = sdf_rounded_box(px, py, 32.0, 15.5, 9.0, 3.0, 2.0);
            paint_outlined(c, x, y, sign, ink, ink, 0.8, aa);
            let lamp = sdf_circle(px, py, 32.0, 15.5, 1.8);
            if coverage(lamp, aa) > 0.0 {
                c.blend(x, y, [0.46, 0.96, 0.34], coverage(lamp, aa));
            }
            paint_specular_dot(c, x, y, px, py, 19.5, 29.0, 2.2, 5.8, 0.0, 0.62, aa);
            paint_specular_dot(c, x, y, px, py, 38.5, 29.0, 2.2, 5.8, 0.0, 0.62, aa);
        }
    }
}

fn draw_arrow_vertical(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32, up: bool) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        let vt = ((py - 10.0) / 44.0).clamp(0.0, 1.0);
        let fill = if up {
            grad3([0.58, 0.94, 0.34], [0.31, 0.77, 0.15], [0.17, 0.58, 0.08], vt)
        } else {
            grad3([1.0, 0.68, 0.30], [0.98, 0.44, 0.16], [0.84, 0.28, 0.08], vt)
        };
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            paint_contact_shadow(c, x, y, px, py);
            let sd = if up {
                let shaft = sdf_rounded_box(px, py, 32.0, 38.5, 7.2, 12.5, 3.6);
                let head = sdf_triangle(px, py, (32.0, 10.5), (14.5, 31.0), (49.5, 31.0)) - 2.0;
                shaft.min(head)
            } else {
                let shaft = sdf_rounded_box(px, py, 32.0, 25.5, 7.2, 12.5, 3.6);
                let head = sdf_triangle(px, py, (32.0, 53.5), (14.5, 33.0), (49.5, 33.0)) - 2.0;
                shaft.min(head)
            };
            paint_outlined(c, x, y, sd, fill, ink, 2.4, aa);
            let sy = if up { 22.5 } else { 20.5 };
            paint_specular_dot(c, x, y, px, py, 26.5, sy, 3.8, 1.8, -0.55, 0.74, aa);
        }
    }
}

fn draw_arrow_horizontal(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32, right: bool) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        let vt = ((py - 12.0) / 40.0).clamp(0.0, 1.0);
        let fill = if right {
            // Bright candy teal/cyan fill matching ArrowUp/ArrowDown toy-box style.
            grad3([0.42, 0.94, 0.96], [0.10, 0.72, 0.77], [0.05, 0.51, 0.58], vt)
        } else {
            // Bright sunny gold fill distinct from right arrow.
            grad3([1.0, 0.95, 0.46], [1.0, 0.78, 0.18], [0.92, 0.55, 0.08], vt)
        };
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            paint_contact_shadow(c, x, y, px, py);
            let sd = if right {
                let shaft = sdf_rounded_box(px, py, 25.5, 32.0, 12.5, 7.2, 3.6);
                let head = sdf_triangle(px, py, (53.5, 32.0), (33.0, 14.5), (33.0, 49.5)) - 2.0;
                shaft.min(head)
            } else {
                let shaft = sdf_rounded_box(px, py, 38.5, 32.0, 12.5, 7.2, 3.6);
                let head = sdf_triangle(px, py, (10.5, 32.0), (31.0, 14.5), (31.0, 49.5)) - 2.0;
                shaft.min(head)
            };
            paint_outlined(c, x, y, sd, fill, ink, 2.4, aa);
            let (sx, ang) = if right { (39.0, 0.55) } else { (25.0, -0.55) };
            paint_specular_dot(c, x, y, px, py, sx, 22.0, 4.2, 1.8, ang, 0.76, aa);
        }
    }
}

fn draw_crown_top(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        let vt = ((py - 16.0) / 34.0).clamp(0.0, 1.0);
        let gold = grad3([1.0, 0.96, 0.44], [1.0, 0.78, 0.16], [0.90, 0.56, 0.08], vt);
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            paint_contact_shadow(c, x, y, px, py);
            // Royal 3-peak crown body.
            let base = sdf_rounded_box(px, py, 32.0, 40.5, 20.5, 7.8, 3.6);
            let p_l = sdf_triangle(px, py, (11.5, 19.0), (11.5, 42.0), (28.0, 38.0)) - 1.4;
            let p_m = sdf_triangle(px, py, (32.0, 14.5), (20.0, 39.0), (44.0, 39.0)) - 1.4;
            let p_r = sdf_triangle(px, py, (52.5, 19.0), (36.0, 38.0), (52.5, 42.0)) - 1.4;
            paint_outlined(c, x, y, base.min(p_l).min(p_m).min(p_r), gold, ink, 2.2, aa);

            // Glossy orb tips on the three peaks.
            let orb_l = sdf_circle(px, py, 12.0, 18.0, 4.0);
            let orb_m = sdf_circle(px, py, 32.0, 13.5, 4.6);
            let orb_r = sdf_circle(px, py, 52.0, 18.0, 4.0);
            paint_outlined(c, x, y, orb_l.min(orb_m).min(orb_r), [1.0, 0.97, 0.76], ink, 1.8, aa);

            // Candy jewels embedded along the crown band.
            let j_l = sdf_circle(px, py, 20.5, 41.0, 3.2);
            let j_m = sdf_circle(px, py, 32.0, 41.0, 3.8);
            let j_r = sdf_circle(px, py, 43.5, 41.0, 3.2);
            paint_outlined(c, x, y, j_l, [0.18, 0.80, 0.86], ink, 1.1, aa);
            paint_outlined(c, x, y, j_m, [0.96, 0.24, 0.48], ink, 1.2, aa);
            paint_outlined(c, x, y, j_r, [0.34, 0.84, 0.22], ink, 1.1, aa);
            paint_specular_dot(c, x, y, px, py, 29.0, 26.5, 2.6, 4.2, 0.22, 0.62, aa);
        }
    }
}

fn draw_lobby_door(c: &mut RgbaCanvas, ink: [f32; 3], aa: f32) {
    for y in 0..c.height {
        let py = y as f32 + 0.5;
        let vt = ((py - 12.0) / 40.0).clamp(0.0, 1.0);
        let wood_col = grad3([0.84, 0.56, 0.28], [0.70, 0.42, 0.18], [0.54, 0.30, 0.12], vt);
        for x in 0..c.width {
            let px = x as f32 + 0.5;
            paint_contact_shadow(c, x, y, px, py);
            // Welcoming butter-cream arched frame.
            let arch_f = sdf_ellipse(px, py, 32.0, 30.0, 18.5, 19.5, 0.0).max(py - 51.0);
            let rect_f = sdf_rounded_box(px, py, 32.0, 39.5, 18.5, 12.0, 3.2);
            paint_outlined(c, x, y, arch_f.min(rect_f), [1.0, 0.86, 0.46], ink, 2.4, aa);

            // Cozy warm wooden door leaf.
            let arch_d = sdf_ellipse(px, py, 32.0, 30.5, 13.5, 14.5, 0.0).max(py - 49.0);
            let rect_d = sdf_rounded_box(px, py, 32.0, 40.0, 13.5, 9.5, 1.8);
            paint_outlined(c, x, y, arch_d.min(rect_d), wood_col, ink, 1.9, aa);

            // Sunny transom window arch at top of door.
            let win = sdf_ellipse(px, py, 32.0, 27.0, 7.6, 5.2, 0.0).max(py - 28.5);
            paint_outlined(c, x, y, win, [0.98, 0.94, 0.66], ink, 1.3, aa);

            // Golden round doorknob on right.
            let knob = sdf_circle(px, py, 40.0, 38.0, 2.8);
            paint_outlined(c, x, y, knob, [1.0, 0.84, 0.24], ink, 1.1, aa);
            paint_specular_dot(c, x, y, px, py, 22.0, 35.5, 2.2, 5.0, 0.0, 0.48, aa);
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
        let mut seen = std::collections::HashSet::new();
        for icon in StickerIcon::ALL {
            assert!(seen.insert(icon), "duplicate StickerIcon in ALL: {icon:?}");
            let canvas = rasterize_sticker_icon(icon);
            let (w, h) = icon_size_px(icon);
            assert_eq!(canvas.width, w);
            assert_eq!(canvas.height, h);
            assert_eq!(canvas.pixels.len(), (w * h * 4) as usize);

            // Corner pixels must be transparent.
            assert_eq!(canvas.pixel(0, 0)[3], 0, "{icon:?} top-left not transparent");
            assert_eq!(canvas.pixel(w - 1, 0)[3], 0, "{icon:?} top-right not transparent");
            assert_eq!(canvas.pixel(0, h - 1)[3], 0, "{icon:?} bottom-left not transparent");
            assert_eq!(canvas.pixel(w - 1, h - 1)[3], 0, "{icon:?} bottom-right not transparent");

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
        assert_eq!(seen.len(), StickerIcon::ALL.len());
    }

    #[test]
    fn sticker_icons_are_deterministic_and_include_warm_espresso_ink() {
        let ink_r = (STICKER_INK_RGB[0] * 255.0).round() as i32;
        let ink_g = (STICKER_INK_RGB[1] * 255.0).round() as i32;
        let ink_b = (STICKER_INK_RGB[2] * 255.0).round() as i32;
        for icon in StickerIcon::ALL {
            let a = rasterize_sticker_icon(icon);
            let b = rasterize_sticker_icon(icon);
            assert_eq!(a.pixels, b.pixels, "{icon:?} rasterizer must be deterministic");
            let has_ink = a.pixels.chunks_exact(4).any(|px| {
                px[3] >= 230
                    && (px[0] as i32 - ink_r).abs() <= 4
                    && (px[1] as i32 - ink_g).abs() <= 4
                    && (px[2] as i32 - ink_b).abs() <= 4
            });
            assert!(has_ink, "{icon:?} should contain warm espresso outline pixels");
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
    fn high_contrast_icons_and_new_variants_meet_luma_and_outline_invariants() {
        assert_eq!(StickerIcon::ALL.len(), 73);
        for new_icon in [
            StickerIcon::ArrowLeft,
            StickerIcon::ArrowRight,
            StickerIcon::SlotHand,
            StickerIcon::MedalEmpty,
        ] {
            assert!(
                StickerIcon::ALL.contains(&new_icon),
                "missing new icon {new_icon:?}"
            );
            assert_eq!(icon_size_px(new_icon), (64, 64));
        }

        for icon in [
            StickerIcon::CancelCross,
            StickerIcon::MenuTrash,
            StickerIcon::MenuRefresh,
            StickerIcon::Sparkle,
            StickerIcon::PopupStar,
        ] {
            let canvas = rasterize_sticker_icon(icon);
            let bright_count = canvas
                .pixels
                .chunks_exact(4)
                .filter(|px| {
                    px[3] >= 240
                        && (0.2126 * px[0] as f32
                            + 0.7152 * px[1] as f32
                            + 0.0722 * px[2] as f32)
                            / 255.0
                            >= 0.85
                })
                .count();
            assert!(
                bright_count >= 60,
                "{icon:?} should have abundant bright high-contrast fill pixels ({bright_count})"
            );
        }

        // ArrowLeft and ArrowRight must be distinct mirrored silhouettes with different hues.
        let left = rasterize_sticker_icon(StickerIcon::ArrowLeft);
        let right = rasterize_sticker_icon(StickerIcon::ArrowRight);
        assert_ne!(left.pixels, right.pixels);

        // MedalEmpty must be distinctly softer/less saturated than MedalGold.
        let empty = rasterize_sticker_icon(StickerIcon::MedalEmpty);
        let gold = rasterize_sticker_icon(StickerIcon::MedalGold);
        assert_ne!(empty.pixels, gold.pixels);
        let avg_sat = |c: &RgbaCanvas| -> f32 {
            let mut sum = 0.0_f32;
            let mut n = 0_u32;
            for px in c.pixels.chunks_exact(4) {
                if px[3] >= 240 {
                    let mx = px[0].max(px[1]).max(px[2]) as f32;
                    let mn = px[0].min(px[1]).min(px[2]) as f32;
                    if mx > 0.0 {
                        sum += (mx - mn) / mx;
                        n += 1;
                    }
                }
            }
            sum / n.max(1) as f32
        };
        assert!(
            avg_sat(&empty) < avg_sat(&gold),
            "MedalEmpty saturation ({:.3}) should be softer than MedalGold ({:.3})",
            avg_sat(&empty),
            avg_sat(&gold)
        );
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
