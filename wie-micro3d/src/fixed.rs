use core::f64::consts::TAU;

use bytemuck::{Pod, Zeroable};
use glam::{DAffine3, DMat3, DVec3, IVec3};

/// A number in the 4096-scaled fixed point that Micro3D uses for sines, rotation elements, unit
/// vectors, light intensities, projection scales and near-plane sizes. The field is the guest's raw
/// value.
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(transparent)]
pub struct Fixed(pub i32);

impl Fixed {
    pub const ONE: Self = Self(4096);

    /// Rounds half up.
    pub fn from_f64(value: f64) -> Self {
        Self(libm::floor(value * f64::from(Self::ONE.0) + 0.5) as i32)
    }

    pub fn to_f64(self) -> f64 {
        f64::from(self.0) / f64::from(Self::ONE.0)
    }

    /// The nearest integer, rounding half up.
    pub fn round(self) -> i32 {
        libm::floor(self.to_f64() + 0.5) as i32
    }
}

/// An angle in units of 1/4096 of a full turn. The field is the guest's raw value.
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(transparent)]
pub struct Angle(pub i32);

impl Angle {
    const FULL_TURN: Self = Self(4096);

    pub fn radians(self) -> f64 {
        f64::from(self.0) * TAU / f64::from(Self::FULL_TURN.0)
    }

    pub fn sin(self) -> Fixed {
        Fixed::from_f64(libm::sin(self.radians()))
    }

    pub fn cos(self) -> Fixed {
        Fixed::from_f64(libm::cos(self.radians()))
    }
}

/// A vector of fractions: a unit direction, a rotation axis, a light vector or a scale per axis.
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub struct FixedVector {
    pub x: Fixed,
    pub y: Fixed,
    pub z: Fixed,
}

impl FixedVector {
    /// The direction of `vector` at length `Fixed::ONE`; the zero vector gives +z.
    pub fn unit(vector: IVec3) -> Self {
        vector.as_dvec3().normalize_or(DVec3::Z).into()
    }
}

impl From<FixedVector> for DVec3 {
    fn from(vector: FixedVector) -> Self {
        Self::new(vector.x.to_f64(), vector.y.to_f64(), vector.z.to_f64())
    }
}

impl From<DVec3> for FixedVector {
    fn from(vector: DVec3) -> Self {
        let [x, y, z] = vector.to_array().map(Fixed::from_f64);
        Self { x, y, z }
    }
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub struct AffineRow {
    pub rotation: [Fixed; 3],
    pub translation: i32,
}

/// A 3x4 affine transform as the guest stores it, row by row: a 3x3 rotation and scale in columns 0-2,
/// translation in column 3. Arithmetic goes through `DAffine3`.
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub struct Affine {
    pub rows: [AffineRow; 3],
}

impl Affine {
    /// `self · other`: `other` is applied first.
    pub fn multiply(self, other: Self) -> Self {
        (DAffine3::from(self) * DAffine3::from(other)).into()
    }

    /// Rounds half up.
    pub fn transform(self, point: IVec3) -> IVec3 {
        (DAffine3::from(self).transform_point3(point.as_dvec3()) + 0.5).floor().as_ivec3()
    }

    /// Replaces columns 0-2 and keeps the translation.
    pub fn set_rotation(&mut self, rotation: DMat3) {
        *self = DAffine3 {
            matrix3: rotation,
            ..DAffine3::from(*self)
        }
        .into();
    }

    /// Camera transform for a camera at `position` facing the direction `look`. View space has x to the
    /// right, y down and z forward.
    pub fn view(position: IVec3, look: IVec3, up: IVec3) -> Self {
        let z = look.as_dvec3().normalize();
        let x = z.cross(up.as_dvec3()).normalize();
        let y = z.cross(x);
        let rotation = DMat3::from_cols(x, y, z).transpose();
        DAffine3::from_mat3_translation(rotation, rotation * -position.as_dvec3()).into()
    }
}

impl From<Affine> for DAffine3 {
    fn from(affine: Affine) -> Self {
        let rotation = affine.rows.map(|row| row.rotation.map(Fixed::to_f64));
        let translation = affine.rows.map(|row| f64::from(row.translation));
        Self::from_mat3_translation(DMat3::from_cols_array_2d(&rotation).transpose(), DVec3::from_array(translation))
    }
}

/// Rounds half up.
impl From<DAffine3> for Affine {
    fn from(affine: DAffine3) -> Self {
        let rotation = affine.matrix3.transpose().to_cols_array_2d();
        let translation = (affine.translation + 0.5).floor().as_ivec3().to_array();
        let rows = [0, 1, 2].map(|row| AffineRow {
            rotation: rotation[row].map(Fixed::from_f64),
            translation: translation[row],
        });
        Self { rows }
    }
}

#[cfg(test)]
mod tests {
    use bytemuck::cast;

    use super::*;

    #[test]
    fn sin_and_cos_round_to_the_nearest_value() {
        let angles = [0, 256, 512, 1024, 2048, 3072, -256, 4096 + 256];
        assert_eq!(angles.map(|angle| Angle(angle).sin().0), [0, 1567, 2896, 4096, 0, -4096, -1567, 1567]);
        assert_eq!([0, 1024, 2048, -1024].map(|angle| Angle(angle).cos().0), [4096, 0, -4096, 0]);
    }

    #[test]
    fn unit_scales_to_unit_length() {
        let normalized: [i32; 3] = cast(FixedVector::unit(IVec3::new(3, 4, 0)));
        assert_eq!(normalized, [2458, 3277, 0]);

        let zero: [i32; 3] = cast(FixedVector::unit(IVec3::ZERO));
        assert_eq!(zero, [0, 0, 4096]);
    }

    #[test]
    fn multiply_rounds_half_up_and_applies_the_right_operand_first() {
        let half: Affine = cast([[2048, 0, 0, 10], [0, 2048, 0, 20], [0, 0, 2048, 30]]);
        let shift: Affine = cast([[4096, 0, 0, 1], [0, 4096, 0, -1], [0, 0, 4096, 3]]);

        let product: [[i32; 4]; 3] = cast(half.multiply(shift));
        assert_eq!(product, [[2048, 0, 0, 11], [0, 2048, 0, 20], [0, 0, 2048, 32]]);
    }

    #[test]
    fn transform_rounds_half_up() {
        let half: Affine = cast([[2048, 0, 0, 10], [0, 2048, 0, 20], [0, 0, 2048, 30]]);

        let point = half.transform(IVec3::new(1, -1, 3));
        assert_eq!(point.to_array(), [11, 20, 32]);
    }

    #[test]
    fn view_maps_y_down_and_z_forward() {
        let view: [[i32; 4]; 3] = cast(Affine::view(IVec3::new(1, 2, 3), IVec3::new(0, 0, 1), IVec3::new(0, 1, 0)));

        assert_eq!(view, [[-4096, 0, 0, 1], [0, -4096, 0, 2], [0, 0, 4096, -3]]);
    }
}
