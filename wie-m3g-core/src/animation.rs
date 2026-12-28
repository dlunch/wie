use alloc::vec::Vec;

use glam::{Quat, Vec3};
use libm::{atan2f, sinf};

use crate::reader::Invalid;

#[derive(Clone, Copy, PartialEq)]
pub enum Interpolation {
    Linear = 176,
    Slerp = 177,
    Spline = 178,
    Squad = 179,
    Step = 180,
}

impl TryFrom<i32> for Interpolation {
    type Error = Invalid;

    fn try_from(value: i32) -> Result<Self, Invalid> {
        let types = [Self::Linear, Self::Slerp, Self::Spline, Self::Squad, Self::Step];
        types.into_iter().find(|&interpolation| interpolation as i32 == value).ok_or(Invalid)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum RepeatMode {
    Constant = 192,
    Loop = 193,
}

impl TryFrom<i32> for RepeatMode {
    type Error = Invalid;

    fn try_from(value: i32) -> Result<Self, Invalid> {
        let modes = [Self::Constant, Self::Loop];
        modes.into_iter().find(|&mode| mode as i32 == value).ok_or(Invalid)
    }
}

/// What an animation track changes on its target.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AnimationProperty {
    Alpha = 256,
    AmbientColor = 257,
    Color = 258,
    Crop = 259,
    Density = 260,
    DiffuseColor = 261,
    EmissiveColor = 262,
    FarDistance = 263,
    FieldOfView = 264,
    Intensity = 265,
    MorphWeights = 266,
    NearDistance = 267,
    Orientation = 268,
    Pickability = 269,
    Scale = 270,
    Shininess = 271,
    SpecularColor = 272,
    SpotAngle = 273,
    SpotExponent = 274,
    Translation = 275,
    Visibility = 276,
}

impl TryFrom<i32> for AnimationProperty {
    type Error = Invalid;

    fn try_from(value: i32) -> Result<Self, Invalid> {
        let properties = [
            Self::Alpha,
            Self::AmbientColor,
            Self::Color,
            Self::Crop,
            Self::Density,
            Self::DiffuseColor,
            Self::EmissiveColor,
            Self::FarDistance,
            Self::FieldOfView,
            Self::Intensity,
            Self::MorphWeights,
            Self::NearDistance,
            Self::Orientation,
            Self::Pickability,
            Self::Scale,
            Self::Shininess,
            Self::SpecularColor,
            Self::SpotAngle,
            Self::SpotExponent,
            Self::Translation,
            Self::Visibility,
        ];
        properties.into_iter().find(|&property| property as i32 == value).ok_or(Invalid)
    }
}

// M3G interpolates the supplied quaternions, including rotations over 180 degrees.
// Quat::slerp would negate the second endpoint for a negative dot product.
fn slerp(a: Quat, b: Quat, s: f32) -> Quat {
    // The half-angle form retains small rotations even when the dot product rounds to one.
    let angle = 2.0 * atan2f((a - b).length(), (a + b).length());
    if angle == 0.0 {
        return a;
    }
    (a * sinf((1.0 - s) * angle) + b * sinf(s * angle)) * sinf(angle).recip()
}

fn log(q: Quat) -> Vec3 {
    let v = q.xyz();
    let length = v.length();
    if length == 0.0 {
        return Vec3::ZERO;
    }
    v * (atan2f(length, q.w) / length)
}

pub struct Keyframes {
    pub interpolation: Interpolation,
    pub repeat_mode: RepeatMode,
    pub duration: i32,
    pub valid_first: usize,
    /// The last valid keyframe, before `valid_first` when the range wraps past the end.
    pub valid_last: usize,
    /// The number of values each keyframe has.
    pub components: usize,
    pub times: Vec<i32>,
    pub values: Vec<f32>,
}

impl Keyframes {
    /// Drops the keyframes outside the valid range and moves its first one to index 0.
    pub fn restrict_to_valid_range(&mut self) {
        let total = self.times.len();
        let count = (self.valid_last + total - self.valid_first) % total + 1;
        self.times.rotate_left(self.valid_first);
        self.values.rotate_left(self.valid_first * self.components);
        self.times.truncate(count);
        self.values.truncate(count * self.components);
        self.valid_first = 0;
        self.valid_last = count - 1;
    }

    /// The values at a sequence time, interpolated between all keyframes.
    pub fn sample(&self, time: f32) -> Vec<f32> {
        let times = &self.times;
        let count = times.len();
        let size = self.components;
        let value = |i: usize| &self.values[i * size..(i + 1) * size];
        let looping = self.repeat_mode == RepeatMode::Loop && self.duration > 0;
        let mut time = f64::from(time);
        let period = f64::from(self.duration);
        if looping {
            time %= period;
            if time < 0.0 {
                time += period;
            }
        }
        // At a cut, the last coincident key starts the new segment.
        let next = times.partition_point(|&key| f64::from(key) <= time);
        if !looping && next == 0 {
            return value(0).to_vec();
        }
        if !looping && next == count {
            return value(count - 1).to_vec();
        }
        let from = (next + count - 1) % count;
        let to = next % count;
        if self.interpolation == Interpolation::Step || count == 1 {
            return value(from).to_vec();
        }
        let span = |a: usize, b: usize| f64::from(times[b] - times[a]) + if a > b { period } else { 0.0 };
        let dt = span(from, to);
        let start = f64::from(times[from]) - if next == 0 { period } else { 0.0 };
        let s = ((time - start) / dt) as f32;
        let (a, b) = (value(from), value(to));
        match self.interpolation {
            Interpolation::Linear => a.iter().zip(b).map(|(a, b)| a * (1.0 - s) + b * s).collect(),
            Interpolation::Slerp => slerp(Quat::from_slice(a), Quat::from_slice(b), s).to_array().to_vec(),
            _ => {
                let before = (from + count - 1) % count;
                let after = (to + 1) % count;
                // The factors include the half in the centered difference. Constant endpoints have zero tangent.
                let left = if !looping && from == 0 {
                    0.0
                } else {
                    (dt / (span(before, from) + dt)) as f32
                };
                let right = if !looping && to == count - 1 {
                    0.0
                } else {
                    (dt / (dt + span(to, after))) as f32
                };
                if self.interpolation == Interpolation::Spline {
                    let (p, q) = (value(before), value(after));
                    let t = 1.0 - s;
                    (0..size)
                        .map(|k| {
                            let m0 = (b[k] - p[k]) * left;
                            let m1 = (q[k] - a[k]) * right;
                            // The cubic Hermite basis, grouped by (1 - s)^2 and s^2.
                            t * t * ((1.0 + 2.0 * s) * a[k] + s * m0) + s * s * ((1.0 + 2.0 * t) * b[k] - t * m1)
                        })
                        .collect()
                } else {
                    let (a, b) = (Quat::from_slice(a), Quat::from_slice(b));
                    let delta = log(a.conjugate() * b);
                    let m0 = (delta + log(Quat::from_slice(value(before)).conjugate() * a)) * left;
                    let m1 = (delta + log(b.conjugate() * Quat::from_slice(value(after)))) * right;
                    // from_scaled_axis(v) computes exp(v / 2).
                    let c = a * Quat::from_scaled_axis(m0 - delta);
                    let d = b * Quat::from_scaled_axis(delta - m1);
                    slerp(slerp(a, b, s), slerp(c, d, s), 2.0 * s * (1.0 - s)).to_array().to_vec()
                }
            }
        }
    }
}
