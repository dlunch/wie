use core::f64::consts::TAU;

use bytemuck::{Pod, Zeroable};

/// 1.0 in the 4096-scaled fixed point that Micro3D uses for vectors and matrices.
pub const ONE: i32 = 4096;

/// A full turn in Micro3D angle units.
const FULL_TURN: i32 = 4096;

pub fn sin(angle: i32) -> i32 {
    let radians = f64::from(angle.rem_euclid(FULL_TURN)) * TAU / f64::from(FULL_TURN);
    libm::round(libm::sin(radians) * f64::from(ONE)) as i32
}

pub fn cos(angle: i32) -> i32 {
    sin(angle.rem_euclid(FULL_TURN) + FULL_TURN / 4)
}

/// The integer nearest to the square root of `x`, at most 65535.
pub fn sqrt(x: u32) -> i32 {
    let root = x.isqrt();
    // x lies above the midpoint (root + 1/2)^2 = root^2 + root + 1/4 exactly when x - root^2 > root.
    let nearest = if x - root * root > root { root + 1 } else { root };
    nearest.min(65535) as i32
}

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

    /// Scales the vector to length `ONE`; the zero vector becomes +z.
    pub fn normalize(self) -> Self {
        let [x, y, z] = [self.x, self.y, self.z].map(f64::from);
        let length = libm::sqrt(x * x + y * y + z * z);
        if length == 0.0 {
            return Self { x: 0, y: 0, z: ONE };
        }

        let [x, y, z] = [x, y, z].map(|component| libm::round(component * f64::from(ONE) / length) as i32);
        Self { x, y, z }
    }
}

/// A 3x4 affine transform: a 3x3 rotation and scale in columns 0-2, translation in column 3.
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub struct Affine {
    pub rows: [[i32; 4]; 3],
}

impl Affine {
    pub const IDENTITY: Self = Self {
        rows: [[ONE, 0, 0, 0], [0, ONE, 0, 0], [0, 0, ONE, 0]],
    };

    /// `self · other`: `other` is applied first.
    pub fn multiply(self, other: Self) -> Self {
        let mut result = Self::zeroed();
        for (row, result_row) in self.rows.iter().zip(&mut result.rows) {
            for (column, element) in result_row.iter_mut().enumerate() {
                let sum: i64 = (0..3).map(|k| i64::from(row[k]) * i64::from(other.rows[k][column])).sum();
                let translation = if column == 3 { i64::from(row[3]) } else { 0 };
                *element = (((sum + 2048) >> 12) + translation) as i32;
            }
        }
        result
    }

    pub fn transform(self, point: Vector) -> Vector {
        let [x, y, z] = self.rows.map(|row| {
            let sum = i64::from(row[0]) * i64::from(point.x) + i64::from(row[1]) * i64::from(point.y) + i64::from(row[2]) * i64::from(point.z);
            (((sum + 2048) >> 12) + i64::from(row[3])) as i32
        });
        Vector { x, y, z }
    }

    // Rotations are counter-clockwise seen from the positive axis and leave the fourth column untouched
    // (MascotCapsule v3 AffineTrans.rotationX/Y/Z).
    pub fn set_rotation_x(&mut self, angle: i32) {
        let (s, c) = (sin(angle), cos(angle));
        self.set_rotation([[ONE, 0, 0], [0, c, -s], [0, s, c]]);
    }

    pub fn set_rotation_y(&mut self, angle: i32) {
        let (s, c) = (sin(angle), cos(angle));
        self.set_rotation([[c, 0, s], [0, ONE, 0], [-s, 0, c]]);
    }

    pub fn set_rotation_z(&mut self, angle: i32) {
        let (s, c) = (sin(angle), cos(angle));
        self.set_rotation([[c, -s, 0], [s, c, 0], [0, 0, ONE]]);
    }

    /// Rotation by `angle` around `axis`, which is used as given (`ONE` is unit length).
    pub fn set_rotation_axis(&mut self, axis: Vector, angle: i32) {
        let one = f64::from(ONE);
        let (s, c) = (f64::from(sin(angle)) / one, f64::from(cos(angle)) / one);
        let [x, y, z] = [axis.x, axis.y, axis.z].map(|component| f64::from(component) / one);
        let t = 1.0 - c;
        let rotation = [
            [t * x * x + c, t * x * y - s * z, t * x * z + s * y],
            [t * x * y + s * z, t * y * y + c, t * y * z - s * x],
            [t * x * z - s * y, t * y * z + s * x, t * z * z + c],
        ];
        self.set_rotation(rotation.map(|row| row.map(|element| libm::round(element * one) as i32)));
    }

    fn set_rotation(&mut self, rotation: [[i32; 3]; 3]) {
        for (row, elements) in self.rows.iter_mut().zip(rotation) {
            row[..3].copy_from_slice(&elements);
        }
    }

    /// Camera transform for a camera at `position` facing the direction `look`. View space has x to the
    /// right, y down and z forward.
    pub fn view(position: Vector, look: Vector, up: Vector) -> Self {
        let z = look.normalize();
        let x = look.cross(up).normalize();
        let y = look.cross(x).normalize();
        let mut view = Self {
            rows: [x, y, z].map(|axis| [axis.x, axis.y, axis.z, 0]),
        };

        let origin = view.transform(Vector {
            x: -position.x,
            y: -position.y,
            z: -position.z,
        });
        for (row, translation) in view.rows.iter_mut().zip([origin.x, origin.y, origin.z]) {
            row[3] = translation;
        }
        view
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sin_and_cos_round_to_the_nearest_value() {
        let angles = [0, 256, 512, 1024, 2048, 3072, -256, 4096 + 256];
        assert_eq!(angles.map(sin), [0, 1567, 2896, 4096, 0, -4096, -1567, 1567]);
        assert_eq!([0, 1024, 2048, -1024].map(cos), [4096, 0, -4096, 0]);
    }

    #[test]
    fn sqrt_rounds_to_the_nearest_integer() {
        assert_eq!([0, 2, 3, 0xffff_ffff].map(sqrt), [0, 1, 2, 65535]);
    }

    #[test]
    fn normalize_scales_to_unit_length() {
        let normalized = Vector { x: 3, y: 4, z: 0 }.normalize();
        assert_eq!([normalized.x, normalized.y, normalized.z], [2458, 3277, 0]);

        let zero = Vector { x: 0, y: 0, z: 0 }.normalize();
        assert_eq!([zero.x, zero.y, zero.z], [0, 0, 4096]);
    }

    #[test]
    fn multiply_rounds_half_up_and_applies_the_right_operand_first() {
        let half = Affine {
            rows: [[2048, 0, 0, 10], [0, 2048, 0, 20], [0, 0, 2048, 30]],
        };
        let shift = Affine {
            rows: [[4096, 0, 0, 1], [0, 4096, 0, -1], [0, 0, 4096, 3]],
        };

        assert_eq!(half.multiply(shift).rows, [[2048, 0, 0, 11], [0, 2048, 0, 20], [0, 0, 2048, 32]]);
    }

    #[test]
    fn transform_rounds_half_up_before_translating() {
        let half = Affine {
            rows: [[2048, 0, 0, 10], [0, 2048, 0, 20], [0, 0, 2048, 30]],
        };

        let point = half.transform(Vector { x: 1, y: -1, z: 3 });
        assert_eq!([point.x, point.y, point.z], [11, 20, 32]);
    }

    #[test]
    fn view_maps_y_down_and_z_forward() {
        let view = Affine::view(Vector { x: 1, y: 2, z: 3 }, Vector { x: 0, y: 0, z: 1 }, Vector { x: 0, y: 1, z: 0 });

        assert_eq!(view.rows, [[-4096, 0, 0, 1], [0, -4096, 0, 2], [0, 0, 4096, -3]]);
    }
}
