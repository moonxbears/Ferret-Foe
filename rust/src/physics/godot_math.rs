//! Canonical panic-free Godot `Basis`, `Vector3`, `Quaternion`, and `Camera3D::look_at` helpers.
//!
//! # Invariants
//! - `godot-core-0.5.6` asserts `!self.determinant().is_zero_approx()` (`|det| < 1e-5`) inside
//!   `Basis::orthonormalized()` and `Basis::get_quaternion()`, and `glam` (`debug-glam-assert`)
//!   panics on singular `Basis::inverse()` (`det == 0.0`) or non-unit axes in `from_mat3`.
//! - Every helper here validates finiteness, column norms, and `|det| > 1.0e-4` before invoking
//!   those operations so degenerate Jolt transforms can never panic across the GDExtension FFI
//!   boundary.
//! - Units: meters (`_M`), radians (`_RAD`), dimensionless determinant thresholds.

use godot::builtin::{Basis, Quaternion, Vector3};
use godot::classes::Camera3D;
use godot::obj::Gd;

/// Minimum absolute basis determinant required before calling `orthonormalized()`, `inverse()`,
/// or `get_quaternion()` (strictly above `godot-core`'s `1e-5` zero-approx panic threshold).
pub const MIN_BASIS_DETERMINANT: f32 = 1.0e-4;

/// Minimum squared column norm required so Gram-Schmidt normalization never divides by zero.
const MIN_BASIS_COL_LEN_SQ: f32 = 1.0e-10;

/// Maximum squared column norm allowed so intermediate dot products stay well below `f32::MAX`.
const MAX_BASIS_COL_LEN_SQ: f32 = 1.0e16;

/// Tolerance for verifying unit-length orthonormal columns before `glam::Quat::from_mat3`.
const ORTHO_COL_LEN_SQ_EPS: f32 = 1.0e-2;

/// Minimum squared distance between camera eye and look target (`m²`).
const MIN_LOOK_DIST_SQ_M: f32 = 1.0e-6;

/// Maximum `|dot(look_dir, up)|` before substituting a non-collinear up vector.
const MAX_LOOK_UP_ALIGN_DOT: f32 = 0.999;

/// Return `true` iff all three components of `v` are finite (`!is_nan()` and `!is_infinite()`).
#[inline]
pub fn is_finite_vec3(v: Vector3) -> bool {
    v.x.is_finite() && v.y.is_finite() && v.z.is_finite()
}

/// Clamp `v`'s Euclidean length to `max_len`, sanitizing any non-finite input or non-positive
/// limit cleanly to [`Vector3::ZERO`].
#[inline]
pub fn clamp_finite_vec3(v: Vector3, max_len: f32) -> Vector3 {
    if !is_finite_vec3(v) || !max_len.is_finite() || max_len <= 0.0 {
        return Vector3::ZERO;
    }
    let len_sq = v.x * v.x + v.y * v.y + v.z * v.z;
    if !len_sq.is_finite() {
        let scale = v.x.abs().max(v.y.abs()).max(v.z.abs());
        if !scale.is_finite() || scale <= 0.0 {
            return Vector3::ZERO;
        }
        let nx = v.x / scale;
        let ny = v.y / scale;
        let nz = v.z / scale;
        let nlen = (nx * nx + ny * ny + nz * nz).sqrt();
        if !nlen.is_finite() || nlen <= 0.0 {
            return Vector3::ZERO;
        }
        let factor = max_len / nlen;
        return Vector3::new(nx * factor, ny * factor, nz * factor);
    }
    let max_sq = max_len * max_len;
    if len_sq > max_sq {
        let len = len_sq.sqrt();
        if len > 0.0 && len.is_finite() {
            v * (max_len / len)
        } else {
            Vector3::ZERO
        }
    } else {
        v
    }
}

#[inline]
fn is_valid_basis_column(col: Vector3) -> bool {
    if !is_finite_vec3(col) {
        return false;
    }
    let len_sq = col.x * col.x + col.y * col.y + col.z * col.z;
    len_sq.is_finite() && len_sq > MIN_BASIS_COL_LEN_SQ && len_sq < MAX_BASIS_COL_LEN_SQ
}

#[inline]
fn is_valid_basis(b: Basis) -> bool {
    if !b.is_finite() {
        return false;
    }
    if !is_valid_basis_column(b.col_a())
        || !is_valid_basis_column(b.col_b())
        || !is_valid_basis_column(b.col_c())
    {
        return false;
    }
    let det = b.determinant();
    det.is_finite() && det.abs() > MIN_BASIS_DETERMINANT
}

#[inline]
fn is_unit_orthonormal_basis(b: Basis) -> bool {
    if !b.is_finite() {
        return false;
    }
    let cols = [b.col_a(), b.col_b(), b.col_c()];
    for c in cols {
        let lsq = c.x * c.x + c.y * c.y + c.z * c.z;
        if !lsq.is_finite() || (lsq - 1.0).abs() > ORTHO_COL_LEN_SQ_EPS {
            return false;
        }
    }
    let det = b.determinant();
    det.is_finite() && det.abs() > MIN_BASIS_DETERMINANT
}

/// Orthonormalize `b` without panicking on degenerate, zero-determinant, or non-finite bases.
///
/// Returns [`Basis::IDENTITY`] whenever `b` has non-finite entries, degenerate column lengths,
/// or `|det(b)| <= 1.0e-4`.
#[inline]
pub fn safe_orthonormalized(b: Basis) -> Basis {
    if !is_valid_basis(b) {
        return Basis::IDENTITY;
    }
    let ortho = b.orthonormalized();
    if is_unit_orthonormal_basis(ortho) {
        ortho
    } else {
        Basis::IDENTITY
    }
}

/// Extract a finite unit [`Quaternion`] from `b` without panicking on degenerate or non-finite bases.
///
/// Returns [`Quaternion::IDENTITY`] whenever `b` is non-finite, singular (`|det(b)| <= 1.0e-4`),
/// or fails post-orthonormalization column checks.
#[inline]
pub fn safe_basis_quaternion(b: Basis) -> Quaternion {
    if !is_valid_basis(b) {
        return Quaternion::IDENTITY;
    }
    let ortho = b.orthonormalized();
    if !is_unit_orthonormal_basis(ortho) {
        return Quaternion::IDENTITY;
    }
    let q = ortho.get_quaternion();
    let len_sq = q.x * q.x + q.y * q.y + q.z * q.z + q.w * q.w;
    if q.is_finite() && len_sq.is_finite() && len_sq > 1.0e-6 {
        q.normalized()
    } else {
        Quaternion::IDENTITY
    }
}

/// Invert `b` without panicking on singular, near-singular, or non-finite bases.
///
/// Returns [`Basis::IDENTITY`] whenever `b` is non-finite or `|det(b)| <= 1.0e-4`.
#[inline]
pub fn safe_basis_inverse(b: Basis) -> Basis {
    if !is_valid_basis(b) {
        return Basis::IDENTITY;
    }
    let inv = b.inverse();
    if inv.is_finite() {
        inv
    } else {
        Basis::IDENTITY
    }
}

/// Choose a finite, unit-length up vector that is never collinear with unit look direction `dir`.
#[inline]
pub fn sanitize_look_up(dir: Vector3, up: Vector3) -> Vector3 {
    if is_finite_vec3(up) {
        let up_sq = up.x * up.x + up.y * up.y + up.z * up.z;
        if up_sq.is_finite() && up_sq > 1.0e-6 {
            let u = up / up_sq.sqrt();
            if dir.dot(u).abs() < MAX_LOOK_UP_ALIGN_DOT {
                return u;
            }
        }
    }
    if dir.dot(Vector3::UP).abs() < MAX_LOOK_UP_ALIGN_DOT {
        Vector3::UP
    } else {
        Vector3::BACK
    }
}

/// Safely position and orient `node` to look at `target` from `pos` with `up`.
///
/// Guards against freed/out-of-tree nodes, non-finite coordinates, degenerate `pos == target`,
/// and collinear `(target - pos) || up` without panicking or emitting Godot `look_at()` errors.
pub fn safe_look_at_from_position(
    node: &mut Gd<Camera3D>,
    pos: Vector3,
    target: Vector3,
    up: Vector3,
) {
    if !node.is_instance_valid() || !node.is_inside_tree() || !is_finite_vec3(pos) {
        return;
    }
    if !is_finite_vec3(target) {
        node.set_global_position(pos);
        return;
    }
    let delta = target - pos;
    if !is_finite_vec3(delta) {
        node.set_global_position(pos);
        return;
    }
    let dist_sq = delta.x * delta.x + delta.y * delta.y + delta.z * delta.z;
    if !dist_sq.is_finite() || dist_sq <= MIN_LOOK_DIST_SQ_M {
        node.set_global_position(pos);
        return;
    }
    let dir = delta / dist_sq.sqrt();
    let safe_up = sanitize_look_up(dir, up);
    node.look_at_from_position_ex(pos, target)
        .up(safe_up)
        .done();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::FRAC_PI_2;

    #[test]
    fn basis_helpers_guard_singular_zero_and_nan_without_panicking() {
        let zero = Basis::from_diagonal(0.0, 0.0, 0.0);
        let tiny = Basis::from_diagonal(1.0e-3, 1.0e-3, 1.0e-3); // det = 1e-9 <= 1e-4
        let singular = Basis::from_cols(
            Vector3::new(1.0, 0.0, 0.0),
            Vector3::new(1.0, 0.0, 0.0),
            Vector3::new(0.0, 0.0, 1.0),
        );
        let nan_basis = Basis::from_diagonal(f32::NAN, 1.0, 1.0);
        let inf_basis = Basis::from_diagonal(f32::INFINITY, 1.0, 1.0);

        for bad in [zero, tiny, singular, nan_basis, inf_basis] {
            assert_eq!(safe_orthonormalized(bad), Basis::IDENTITY);
            assert_eq!(safe_basis_quaternion(bad), Quaternion::IDENTITY);
            assert_eq!(safe_basis_inverse(bad), Basis::IDENTITY);
        }
    }

    #[test]
    fn basis_helpers_preserve_valid_rotations_and_scaled_matrices() {
        let rot = Basis::from_axis_angle(Vector3::UP, FRAC_PI_2);
        let scaled = rot.scaled(Vector3::new(2.0, 3.0, 4.0));

        let ortho = safe_orthonormalized(scaled);
        assert!((ortho.determinant() - 1.0).abs() < 1.0e-4);
        assert!((ortho.col_a().length() - 1.0).abs() < 1.0e-4);

        let q = safe_basis_quaternion(scaled);
        assert!(q.is_finite());
        assert!((q.length() - 1.0).abs() < 1.0e-4);

        let inv = safe_basis_inverse(scaled);
        let prod = scaled * inv;
        assert!((prod.col_a() - Vector3::RIGHT).length() < 1.0e-4);
        assert!((prod.col_b() - Vector3::UP).length() < 1.0e-4);
        assert!((prod.col_c() - Vector3::BACK).length() < 1.0e-4);
    }

    #[test]
    fn vec3_helpers_sanitize_non_finite_and_clamp_extreme_magnitudes() {
        assert!(is_finite_vec3(Vector3::new(1.0, -2.0, 3.0)));
        assert!(!is_finite_vec3(Vector3::new(f32::NAN, 0.0, 0.0)));
        assert!(!is_finite_vec3(Vector3::new(0.0, f32::INFINITY, 0.0)));

        assert_eq!(
            clamp_finite_vec3(Vector3::new(3.0, 4.0, 0.0), 10.0),
            Vector3::new(3.0, 4.0, 0.0)
        );
        let clamped = clamp_finite_vec3(Vector3::new(30.0, 40.0, 0.0), 10.0);
        assert!((clamped.length() - 10.0).abs() < 1.0e-4);
        let huge = clamp_finite_vec3(Vector3::new(1.0e30, 0.0, 0.0), 34.0);
        assert!(is_finite_vec3(huge) && (huge.x - 34.0).abs() < 1.0e-3);

        assert_eq!(
            clamp_finite_vec3(Vector3::new(f32::NAN, 1.0, 0.0), 10.0),
            Vector3::ZERO
        );
        assert_eq!(
            clamp_finite_vec3(Vector3::new(1.0, 2.0, 3.0), -5.0),
            Vector3::ZERO
        );
    }

    #[test]
    fn sanitize_look_up_avoids_collinearity_and_invalid_up() {
        let up_normal = sanitize_look_up(Vector3::FORWARD, Vector3::UP);
        assert!(up_normal.dot(Vector3::FORWARD).abs() < 1.0e-4);

        let up_straight_down = sanitize_look_up(Vector3::DOWN, Vector3::UP);
        assert!(up_straight_down.dot(Vector3::DOWN).abs() < 1.0e-4);

        let up_nan = sanitize_look_up(Vector3::FORWARD, Vector3::new(f32::NAN, 0.0, 0.0));
        assert!(is_finite_vec3(up_nan) && (up_nan.length() - 1.0).abs() < 1.0e-4);
    }
}
