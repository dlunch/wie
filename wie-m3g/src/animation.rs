use alloc::vec::Vec;

use glam::{Quat, Vec3};
use libm::{atan2f, sinf};

use crate::classes::javax::microedition::m3g::KeyframeSequence;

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

pub fn interpolate(times: &[i32], values: &[f32], mode: i32, duration: i32, looping: bool, time: f32) -> Vec<f32> {
    let count = times.len();
    let size = values.len() / count;
    let value = |i: usize| &values[i * size..(i + 1) * size];
    let mut time = f64::from(time);
    let period = f64::from(duration);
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
    let i = (next + count - 1) % count;
    let j = next % count;
    if mode == KeyframeSequence::STEP || count == 1 {
        return value(i).to_vec();
    }
    let span = |a: usize, b: usize| f64::from(times[b] - times[a]) + if a > b { period } else { 0.0 };
    let dt = span(i, j);
    let start = f64::from(times[i]) - if next == 0 { period } else { 0.0 };
    let s = ((time - start) / dt) as f32;
    let (a, b) = (value(i), value(j));
    if mode == KeyframeSequence::LINEAR {
        return a.iter().zip(b).map(|(a, b)| a * (1.0 - s) + b * s).collect();
    }
    let prev = (i + count - 1) % count;
    let after = (j + 1) % count;
    // The factors include the half in the centered difference. Constant endpoints have zero tangent.
    let left = if !looping && i == 0 { 0.0 } else { (dt / (span(prev, i) + dt)) as f32 };
    let right = if !looping && j == count - 1 {
        0.0
    } else {
        (dt / (dt + span(j, after))) as f32
    };
    if mode == KeyframeSequence::SPLINE {
        let (p, q) = (value(prev), value(after));
        let t = 1.0 - s;
        return (0..size)
            .map(|k| {
                let m0 = (b[k] - p[k]) * left;
                let m1 = (q[k] - a[k]) * right;
                t * t * ((1.0 + 2.0 * s) * a[k] + s * m0) + s * s * ((1.0 + 2.0 * t) * b[k] - t * m1)
            })
            .collect();
    }
    let (a, b) = (Quat::from_slice(a), Quat::from_slice(b));
    let q = slerp(a, b, s);
    if mode == KeyframeSequence::SLERP {
        return q.to_array().to_vec();
    }
    let delta = log(a.conjugate() * b);
    let m0 = (delta + log(Quat::from_slice(value(prev)).conjugate() * a)) * left;
    let m1 = (delta + log(b.conjugate() * Quat::from_slice(value(after)))) * right;
    // from_scaled_axis(v) computes exp(v / 2).
    let c = a * Quat::from_scaled_axis(m0 - delta);
    let d = b * Quat::from_scaled_axis(delta - m1);
    slerp(q, slerp(c, d, s), 2.0 * s * (1.0 - s)).to_array().to_vec()
}
