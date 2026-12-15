use core::{
    f64::consts::TAU,
    ops::{Mul, Neg},
};

use bytemuck::{Pod, Zeroable};

/// A fraction in the 4096-scaled fixed point that Micro3D uses for sines, rotation elements, unit
/// vectors and light intensities. The field is the guest's raw value.
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(transparent)]
pub struct Fixed(pub i32);

impl Fixed {
    pub const ONE: Self = Self(4096);
    const ZERO: Self = Self(0);

    fn from_f64(value: f64) -> Self {
        Self(libm::round(value * f64::from(Self::ONE.0)) as i32)
    }

    fn to_f64(self) -> f64 {
        f64::from(self.0) / f64::from(Self::ONE.0)
    }

    /// `Σ fractions[k]·values[k]` in the units of `values`, rounded half up once after summing the
    /// exact products. `values` are plain integers or the raw values of fractions.
    fn dot(fractions: [Self; 3], values: [i32; 3]) -> i32 {
        let sum: i64 = fractions
            .iter()
            .zip(values)
            .map(|(fraction, value)| i64::from(fraction.0) * i64::from(value))
            .sum();
        ((sum + 2048) >> 12) as i32
    }
}

/// Rounds half up, like `dot`.
impl Mul for Fixed {
    type Output = Self;

    fn mul(self, other: Self) -> Self {
        Self(((i64::from(self.0) * i64::from(other.0) + 2048) >> 12) as i32)
    }
}

impl Neg for Fixed {
    type Output = Self;

    fn neg(self) -> Self {
        Self(-self.0)
    }
}

/// A full turn in Micro3D angle units.
const FULL_TURN: i32 = 4096;

/// An angle in units of 1/4096 of a full turn. The field is the guest's raw value.
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(transparent)]
pub struct Angle(pub i32);

impl Angle {
    pub fn sin(self) -> Fixed {
        Fixed::from_f64(libm::sin(f64::from(self.0.rem_euclid(FULL_TURN)) * TAU / f64::from(FULL_TURN)))
    }

    pub fn cos(self) -> Fixed {
        Angle(self.0.rem_euclid(FULL_TURN) + FULL_TURN / 4).sin()
    }
}

/// The integer nearest to the square root of `x`, at most 65535.
pub fn sqrt(x: u32) -> i32 {
    let root = x.isqrt();
    // x lies above the midpoint (root + 1/2)^2 = root^2 + root + 1/4 exactly when x - root^2 > root.
    let nearest = if x - root * root > root { root + 1 } else { root };
    nearest.min(65535) as i32
}

/// A vector of plain integers: a position, or a direction of any length.
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub struct Vector {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl Vector {
    pub fn cross(self, other: Self) -> Self {
        let [ax, ay, az] = [self.x, self.y, self.z].map(i64::from);
        let [bx, by, bz] = [other.x, other.y, other.z].map(i64::from);
        // Products of guest values may exceed 32 bits; keep the low 32 bits instead of panicking.
        Self {
            x: (ay * bz - az * by) as i32,
            y: (az * bx - ax * bz) as i32,
            z: (ax * by - ay * bx) as i32,
        }
    }

    /// Scales the vector to length `Fixed::ONE`; the zero vector becomes +z.
    pub fn normalize(self) -> FixedVector {
        let [x, y, z] = [self.x, self.y, self.z].map(f64::from);
        let length = libm::sqrt(x * x + y * y + z * z);
        if length == 0.0 {
            return FixedVector {
                x: Fixed::ZERO,
                y: Fixed::ZERO,
                z: Fixed::ONE,
            };
        }

        let [x, y, z] = [x, y, z].map(|component| Fixed::from_f64(component / length));
        FixedVector { x, y, z }
    }
}

/// A vector of fractions: a unit direction, a rotation axis or a light vector.
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub struct FixedVector {
    pub x: Fixed,
    pub y: Fixed,
    pub z: Fixed,
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub struct AffineRow {
    pub rotation: [Fixed; 3],
    pub translation: i32,
}

/// A 3x4 affine transform: a 3x3 rotation and scale in columns 0-2, translation in column 3.
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub struct Affine {
    pub rows: [AffineRow; 3],
}

impl Affine {
    pub const IDENTITY: Self = Self {
        rows: [
            AffineRow {
                rotation: [Fixed::ONE, Fixed::ZERO, Fixed::ZERO],
                translation: 0,
            },
            AffineRow {
                rotation: [Fixed::ZERO, Fixed::ONE, Fixed::ZERO],
                translation: 0,
            },
            AffineRow {
                rotation: [Fixed::ZERO, Fixed::ZERO, Fixed::ONE],
                translation: 0,
            },
        ],
    };

    /// `self · other`: `other` is applied first.
    pub fn multiply(self, other: Self) -> Self {
        let rows = self.rows.map(|row| AffineRow {
            rotation: [0, 1, 2].map(|column| {
                let column = other.rows.map(|other_row| other_row.rotation[column].0);
                Fixed(Fixed::dot(row.rotation, column))
            }),
            translation: Fixed::dot(row.rotation, other.rows.map(|other_row| other_row.translation)).wrapping_add(row.translation),
        });
        Self { rows }
    }

    pub fn transform(self, point: Vector) -> Vector {
        let [x, y, z] = self
            .rows
            .map(|row| Fixed::dot(row.rotation, [point.x, point.y, point.z]).wrapping_add(row.translation));
        Vector { x, y, z }
    }

    // Rotations are counter-clockwise seen from the positive axis and leave the fourth column untouched
    // (MascotCapsule v3 AffineTrans.rotationX/Y/Z).
    pub fn set_rotation_x(&mut self, angle: Angle) {
        let (s, c) = (angle.sin(), angle.cos());
        self.set_rotation([[Fixed::ONE, Fixed::ZERO, Fixed::ZERO], [Fixed::ZERO, c, -s], [Fixed::ZERO, s, c]]);
    }

    pub fn set_rotation_y(&mut self, angle: Angle) {
        let (s, c) = (angle.sin(), angle.cos());
        self.set_rotation([[c, Fixed::ZERO, s], [Fixed::ZERO, Fixed::ONE, Fixed::ZERO], [-s, Fixed::ZERO, c]]);
    }

    pub fn set_rotation_z(&mut self, angle: Angle) {
        let (s, c) = (angle.sin(), angle.cos());
        self.set_rotation([[c, -s, Fixed::ZERO], [s, c, Fixed::ZERO], [Fixed::ZERO, Fixed::ZERO, Fixed::ONE]]);
    }

    /// Rotation by `angle` around `axis`, which is used as given (`Fixed::ONE` is unit length).
    pub fn set_rotation_axis(&mut self, axis: FixedVector, angle: Angle) {
        let (s, c) = (angle.sin().to_f64(), angle.cos().to_f64());
        let [x, y, z] = [axis.x, axis.y, axis.z].map(Fixed::to_f64);
        let t = 1.0 - c;
        let rotation = [
            [t * x * x + c, t * x * y - s * z, t * x * z + s * y],
            [t * x * y + s * z, t * y * y + c, t * y * z - s * x],
            [t * x * z - s * y, t * y * z + s * x, t * z * z + c],
        ];
        self.set_rotation(rotation.map(|row| row.map(Fixed::from_f64)));
    }

    fn set_rotation(&mut self, rotation: [[Fixed; 3]; 3]) {
        for (row, elements) in self.rows.iter_mut().zip(rotation) {
            row.rotation = elements;
        }
    }

    /// Camera transform for a camera at `position` facing the direction `look`. View space has x to the
    /// right, y down and z forward.
    pub fn view(position: Vector, look: Vector, up: Vector) -> Self {
        let z = look.normalize();
        let x = look.cross(up).normalize();
        // A unit direction's raw components are a direction of length 4096, which is what Vector holds.
        let y = look
            .cross(Vector {
                x: x.x.0,
                y: x.y.0,
                z: x.z.0,
            })
            .normalize();
        let mut view = Self {
            rows: [x, y, z].map(|axis| AffineRow {
                rotation: [axis.x, axis.y, axis.z],
                translation: 0,
            }),
        };

        let origin = view.transform(Vector {
            x: -position.x,
            y: -position.y,
            z: -position.z,
        });
        for (row, translation) in view.rows.iter_mut().zip([origin.x, origin.y, origin.z]) {
            row.translation = translation;
        }
        view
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
    fn sqrt_rounds_to_the_nearest_integer() {
        assert_eq!([0, 2, 3, 0xffff_ffff].map(sqrt), [0, 1, 2, 65535]);
    }

    #[test]
    fn normalize_scales_to_unit_length() {
        let normalized: [i32; 3] = cast(Vector { x: 3, y: 4, z: 0 }.normalize());
        assert_eq!(normalized, [2458, 3277, 0]);

        let zero: [i32; 3] = cast(Vector { x: 0, y: 0, z: 0 }.normalize());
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
    fn transform_rounds_half_up_before_translating() {
        let half: Affine = cast([[2048, 0, 0, 10], [0, 2048, 0, 20], [0, 0, 2048, 30]]);

        let point = half.transform(Vector { x: 1, y: -1, z: 3 });
        assert_eq!([point.x, point.y, point.z], [11, 20, 32]);
    }

    #[test]
    fn view_maps_y_down_and_z_forward() {
        let view: [[i32; 4]; 3] = cast(Affine::view(
            Vector { x: 1, y: 2, z: 3 },
            Vector { x: 0, y: 0, z: 1 },
            Vector { x: 0, y: 1, z: 0 },
        ));

        assert_eq!(view, [[-4096, 0, 0, 1], [0, -4096, 0, 2], [0, 0, 4096, -3]]);
    }
}
