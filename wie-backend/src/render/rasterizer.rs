use glam::{I64Vec2, Vec3, Vec4};

use crate::canvas::Color;

use super::{
    fragment::{BlendEquation, FragmentState},
    target::Target,
    texture::TEXTURE_UNITS,
};

#[derive(Clone, Copy)]
pub struct ScreenVertex {
    pub position: Vec3,
    pub inv_w: f32,
    /// Lit colours for the front and the back face.
    pub colors: [Vec4; 2],
    pub eye_z: f32,
    pub tex_coords: [Vec3; TEXTURE_UNITS],
}

/// Screen coordinates have their origin at the top left.
pub fn triangle(target: &mut Target, vertices: [ScreenVertex; 3], state: &FragmentState) {
    // Snap shared edges to the same subpixel grid before applying the top-left rule.
    const SUBPIXEL: i64 = 256;
    let [a, mut b, mut c] = vertices;
    let [pa, mut pb, mut pc] = vertices.map(|v| (v.position.truncate() * SUBPIXEL as f32).round().as_i64vec2());
    let edge = |(start, end): (I64Vec2, I64Vec2), point: I64Vec2| (point - start).perp_dot(end - start);
    let signed_area = edge((pb, pc), pa);
    let back_facing = (signed_area < 0) != state.clockwise;
    if signed_area == 0 || state.cull.rejects(back_facing) {
        return;
    }
    if signed_area < 0 {
        core::mem::swap(&mut pb, &mut pc);
        core::mem::swap(&mut b, &mut c);
    }
    let area = signed_area.abs();
    let edges = [(pb, pc), (pc, pa), (pa, pb)];
    let [ca, cb, cc] = [a, b, c].map(|v| v.colors[back_facing as usize]);
    let inclusive = edges.map(|(start, end)| end.y > start.y || (end.y == start.y && end.x < start.x));
    let min = pa.min(pb).min(pc) / SUBPIXEL;
    let max = (pa.max(pb).max(pc) + (SUBPIXEL - 1)) / SUBPIXEL;
    let columns = min.x as i32..max.x as i32;
    let rows = min.y as i32..max.y as i32;
    let inv_w = Vec3::new(a.inv_w, b.inv_w, c.inv_w);
    let z = Vec3::new(a.position.z, b.position.z, c.position.z);
    let mut bias = state.depth_offset_units * f32::EPSILON;
    if state.depth_offset_factor != 0.0 {
        let slope = (pb - pa).as_vec2() * (z.z - z.x) - (pc - pa).as_vec2() * (z.y - z.x);
        bias += state.depth_offset_factor * slope.abs().max_element() * SUBPIXEL as f32 / area as f32;
    }
    target.draw_rows(columns, rows, |left, y, row, mut depths, has_alpha| {
        for (i, pixel) in row.iter_mut().enumerate() {
            let center = I64Vec2::new(left as i64 + i as i64, y as i64) * SUBPIXEL + SUBPIXEL / 2;
            let areas = edges.map(|e| edge(e, center));
            if areas.iter().zip(inclusive).any(|(&value, include)| value < 0 || (value == 0 && !include)) {
                continue;
            }
            let bary = Vec3::from_array(areas.map(|value| value as f32)) / area as f32;
            let depth = (bary.dot(z) + bias).clamp(0.0, 1.0);
            if state.depth_test
                && let Some(buffer) = &depths
                && depth > buffer[i]
            {
                continue;
            }
            let perspective = bary * inv_w;
            let weights = perspective / perspective.element_sum();
            let color = ca + (cb - ca) * weights.y + (cc - ca) * weights.z;
            if write_fragment(state, pixel, has_alpha, color, &[a, b, c], &weights.to_array())
                && state.depth_write
                && let Some(buffer) = &mut depths
            {
                buffer[i] = depth;
            }
        }
    });
}

/// A one-pixel-wide line that covers its start point and leaves out its end point, so connected segments
/// meet without overlapping.
pub fn line(target: &mut Target, vertices: [ScreenVertex; 2], state: &FragmentState) {
    let [a, b] = vertices;
    let delta = b.position - a.position;
    let steps = libm::roundf(delta.x.abs().max(delta.y.abs())) as i32;
    for step in 0..steps {
        let t = step as f32 / steps as f32;
        let position = a.position + delta * t;
        let (x, y) = (libm::floorf(position.x) as i32, libm::floorf(position.y) as i32);
        let weight = t * b.inv_w / (t * b.inv_w + (1.0 - t) * a.inv_w);
        let depth = position.z.clamp(0.0, 1.0);
        target.draw_rows(x..x + 1, y..y + 1, |_, _, row, mut depths, has_alpha| {
            if state.depth_test
                && let Some(buffer) = &depths
                && depth > buffer[0]
            {
                return;
            }
            let color = a.colors[0].lerp(b.colors[0], weight);
            if write_fragment(state, &mut row[0], has_alpha, color, &[a, b], &[1.0 - weight, weight])
                && state.depth_write
                && let Some(buffer) = &mut depths
            {
                buffer[0] = depth;
            }
        });
    }
}

/// Texturing, fog, alpha test and blending for a fragment that passed the depth test; `weights` are the
/// perspective-correct weights of `vertices`. Returns whether the fragment passed the alpha test.
#[inline]
fn write_fragment(state: &FragmentState, pixel: &mut Color, has_alpha: bool, mut src: Vec4, vertices: &[ScreenVertex], weights: &[f32]) -> bool {
    for (unit, texture) in state.textures.iter().enumerate() {
        if let Some(texture) = texture {
            let coord = vertices
                .iter()
                .zip(weights)
                .map(|(vertex, weight)| vertex.tex_coords[unit] * *weight)
                .sum();
            src = texture.apply(src, coord);
        }
    }
    if let Some(fog) = &state.fog {
        let distance: f32 = vertices.iter().zip(weights).map(|(vertex, weight)| vertex.eye_z * weight).sum();
        src = fog.apply(src, distance.abs());
    }
    if src.w < state.alpha_threshold {
        return false;
    }
    let dst = Vec4::from(*pixel);
    let (sf, df) = state.blend;
    let (source, destination) = (src * sf.value(src, dst), dst * df.value(src, dst));
    let blended = match state.blend_equation {
        BlendEquation::Add => source + destination,
        BlendEquation::ReverseSubtract => destination - source,
    };
    let out = (blended.clamp(Vec4::ZERO, Vec4::ONE) * 255.0).round();
    if state.color_write {
        pixel.r = out.x as u8;
        pixel.g = out.y as u8;
        pixel.b = out.z as u8;
    }
    if !has_alpha && state.color_write {
        pixel.a = 255;
    } else if has_alpha && state.alpha_write {
        pixel.a = out.w as u8;
    }
    true
}
