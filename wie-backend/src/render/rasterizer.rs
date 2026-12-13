use alloc::vec::Vec;

use glam::{I64Vec2, Vec3, Vec4};

use crate::canvas::{Canvas, Clip, Color};

pub const TEXTURE_UNITS: usize = 2;

pub enum Wrap {
    Clamp,
    Repeat,
}

pub enum Combine {
    Replace,
    Modulate,
    Decal,
    Blend(Vec3),
    Add,
}

pub struct Texture {
    pub pixels: Vec<Color>,
    pub width: usize,
    pub height: usize,
    pub has_color: bool,
    pub has_alpha: bool,
    pub wrap_s: Wrap,
    pub wrap_t: Wrap,
    pub combine: Combine,
}

impl Texture {
    fn apply(&self, input: Vec4, coord: Vec3) -> Vec4 {
        let address = |value: f32, size: usize, wrap: &Wrap| {
            let u = match wrap {
                Wrap::Clamp => value.clamp(0.0, 1.0),
                Wrap::Repeat => value - libm::floorf(value),
            };
            ((u * size as f32) as usize).min(size - 1)
        };
        let x = address(coord.x / coord.z, self.width, &self.wrap_s);
        let y = address(coord.y / coord.z, self.height, &self.wrap_t);
        let texel = Vec4::from(self.pixels[y * self.width + x]);
        let color = input.truncate();
        let sample = texel.truncate();
        let rgb = if self.has_color {
            match self.combine {
                Combine::Replace => sample,
                Combine::Modulate => color * sample,
                Combine::Decal => color.lerp(sample, texel.w),
                Combine::Blend(constant) => color * (Vec3::ONE - sample) + constant * sample,
                Combine::Add => (color + sample).min(Vec3::ONE),
            }
        } else {
            color
        };
        let alpha = match self.combine {
            Combine::Replace if self.has_alpha => texel.w,
            Combine::Decal => input.w,
            _ => input.w * texel.w,
        };
        rgb.extend(alpha)
    }
}

impl From<Color> for Vec4 {
    fn from(color: Color) -> Self {
        Self::new(color.r as f32, color.g as f32, color.b as f32, color.a as f32) / 255.0
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum BlendFactor {
    Zero,
    One,
    SourceAlpha,
    OneMinusSourceAlpha,
    SourceColor,
    DestinationColor,
}

impl BlendFactor {
    fn value(self, src: Vec4, dst: Vec4) -> Vec4 {
        match self {
            Self::Zero => Vec4::ZERO,
            Self::One => Vec4::ONE,
            Self::SourceAlpha => Vec4::splat(src.w),
            Self::OneMinusSourceAlpha => Vec4::splat(1.0 - src.w),
            Self::SourceColor => src,
            Self::DestinationColor => dst,
        }
    }
}

pub struct FragmentState {
    pub textures: [Option<Texture>; TEXTURE_UNITS],
    pub blend: (BlendFactor, BlendFactor),
    pub alpha_threshold: f32,
    pub depth_test: bool,
    pub depth_write: bool,
    pub color_write: bool,
    pub alpha_write: bool,
}

impl Default for FragmentState {
    fn default() -> Self {
        Self {
            textures: [None, None],
            blend: (BlendFactor::One, BlendFactor::Zero),
            alpha_threshold: 0.0,
            depth_test: true,
            depth_write: true,
            color_write: true,
            alpha_write: true,
        }
    }
}

#[derive(Clone, Copy)]
pub struct ScreenVertex {
    pub position: Vec3,
    pub inv_w: f32,
    pub color: Vec4,
    pub tex_coords: [Vec3; TEXTURE_UNITS],
}

pub struct Target<'a> {
    canvas: &'a mut dyn Canvas,
    depth: &'a mut [f32],
    alpha: bool,
    bounds: Clip,
    pub viewport: Clip,
}

impl<'a> Target<'a> {
    /// Depth is row-major, with one entry per physical canvas pixel.
    pub fn new(canvas: &'a mut dyn Canvas, depth: &'a mut [f32], alpha: bool, viewport: Clip, clip: Clip) -> Self {
        let bounds = viewport.intersect(&clip).intersect(&Clip {
            x: 0,
            y: 0,
            width: canvas.image().width(),
            height: canvas.image().height(),
        });
        Self {
            canvas,
            depth,
            alpha,
            bounds,
            viewport,
        }
    }

    pub fn clear(&mut self, color: Option<impl Fn(i32, i32) -> Color>, depth: bool) {
        let Clip { x, y, width, height } = self.bounds;
        if width == 0 || height == 0 {
            return;
        }
        let mut row = Vec::with_capacity(width as usize);
        for py in y..y + height as i32 {
            if depth {
                let offset = py as usize * self.canvas.image().width() as usize + x as usize;
                self.depth[offset..offset + width as usize].fill(1.0);
            }
            if let Some(sample) = &color {
                row.clear();
                for px in x..x + width as i32 {
                    let mut pixel = sample(px - self.viewport.x, py - self.viewport.y);
                    if !self.alpha {
                        pixel.a = 255;
                    }
                    row.push(pixel);
                }
                self.canvas.replace_row(x, py, &row);
            }
        }
    }

    /// Screen coordinates have their origin at the top left. Front faces wind counterclockwise.
    pub fn triangle(&mut self, vertices: [ScreenVertex; 3], state: &FragmentState) {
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
        let left = self.bounds.x.max(min.x as i32);
        let right = (self.bounds.x + self.bounds.width as i32).min(max.x as i32);
        if left >= right {
            return;
        }
        let top = self.bounds.y.max(min.y as i32);
        let bottom = (self.bounds.y + self.bounds.height as i32).min(max.y as i32);
        let inv_w = Vec3::new(a.inv_w, b.inv_w, c.inv_w);
        let z = Vec3::new(a.position.z, b.position.z, c.position.z);
        for y in top..bottom {
            let mut row = self.canvas.image().get_pixels(left, y, (right - left) as u32);
            let offset = y as usize * self.canvas.image().width() as usize + left as usize;
            for (i, pixel) in row.iter_mut().enumerate() {
                let center = I64Vec2::new(left as i64 + i as i64, y as i64) * SUBPIXEL + SUBPIXEL / 2;
                let weights = edges.map(|e| edge(e, center));
                if weights.iter().zip(inclusive).any(|(&w, include)| w < 0 || (w == 0 && !include)) {
                    continue;
                }
                let bary = Vec3::from_array(weights.map(|w| w as f32)) / area as f32;
                let depth = bary.dot(z).clamp(0.0, 1.0);
                if state.depth_test && depth > self.depth[offset + i] {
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
                    self.depth[offset + i] = depth;
                }
                let dst = Vec4::from(*pixel);
                let (sf, df) = state.blend;
                let out = ((src * sf.value(src, dst) + dst * df.value(src, dst)).clamp(Vec4::ZERO, Vec4::ONE) * 255.0).round();
                if state.color_write {
                    pixel.r = out.x as u8;
                    pixel.g = out.y as u8;
                    pixel.b = out.z as u8;
                }
                if !self.alpha && state.color_write {
                    pixel.a = 255;
                } else if self.alpha && state.alpha_write {
                    pixel.a = out.w as u8;
                }
            }
            self.canvas.replace_row(left, y, &row);
        }
    }
}
