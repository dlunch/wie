use glam::{I64Vec2, Vec3, Vec4};

use super::{fragment::FragmentState, target::Target, texture::TEXTURE_UNITS};

#[derive(Clone, Copy)]
pub struct ScreenVertex {
    pub position: Vec3,
    pub inv_w: f32,
    pub color: Vec4,
    pub tex_coords: [Vec3; TEXTURE_UNITS],
}

/// Screen coordinates have their origin at the top left. Front faces wind counterclockwise.
pub fn triangle(target: &mut Target, vertices: [ScreenVertex; 3], state: &FragmentState) {
    // Snap shared edges to the same subpixel grid before applying the top-left rule.
    const SUBPIXEL: i64 = 256;
    let [a, b, c] = vertices;
    let [p, q, r] = vertices.map(|v| (v.position.truncate() * SUBPIXEL as f32).round().as_i64vec2());
    let edges = [(q, r), (r, p), (p, q)];
    let edge = |(start, end): (I64Vec2, I64Vec2), point: I64Vec2| (point - start).perp_dot(end - start);
    let area = edge(edges[0], p);
    if area <= 0 {
        return;
    }
    let inclusive = edges.map(|(start, end)| end.y > start.y || (end.y == start.y && end.x < start.x));
    let min = p.min(q).min(r) / SUBPIXEL;
    let max = (p.max(q).max(r) + (SUBPIXEL - 1)) / SUBPIXEL;
    let columns = min.x as i32..max.x as i32;
    let rows = min.y as i32..max.y as i32;
    let inv_w = Vec3::new(a.inv_w, b.inv_w, c.inv_w);
    let z = Vec3::new(a.position.z, b.position.z, c.position.z);
    target.draw_rows(columns, rows, |left, y, row, depths, has_alpha| {
        for (i, pixel) in row.iter_mut().enumerate() {
            let center = I64Vec2::new(left as i64 + i as i64, y as i64) * SUBPIXEL + SUBPIXEL / 2;
            let weights = edges.map(|e| edge(e, center));
            if weights.iter().zip(inclusive).any(|(&w, include)| w < 0 || (w == 0 && !include)) {
                continue;
            }
            let bary = Vec3::from_array(weights.map(|w| w as f32)) / area as f32;
            let depth = bary.dot(z).clamp(0.0, 1.0);
            if state.depth_test && depth > depths[i] {
                continue;
            }
            let perspective = bary * inv_w;
            let t = perspective / perspective.element_sum();
            let mut src = a.color + (b.color - a.color) * t.y + (c.color - a.color) * t.z;
            for (unit, texture) in state.textures.iter().enumerate() {
                if let Some(texture) = texture {
                    let coord = a.tex_coords[unit] * t.x + b.tex_coords[unit] * t.y + c.tex_coords[unit] * t.z;
                    src = texture.apply(src, coord);
                }
            }
            if src.w < state.alpha_threshold {
                continue;
            }
            if state.depth_write {
                depths[i] = depth;
            }
            let dst = Vec4::from(*pixel);
            let (sf, df) = state.blend;
            let out = ((src * sf.value(src, dst) + dst * df.value(src, dst)).clamp(Vec4::ZERO, Vec4::ONE) * 255.0).round();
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
        }
    });
}
