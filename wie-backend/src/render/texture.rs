use alloc::sync::Arc;

use glam::{Vec3, Vec4};

use crate::canvas::Color;

pub const TEXTURE_UNITS: usize = 2;

#[derive(Clone)]
pub enum Wrap {
    Clamp,
    Repeat,
}

#[derive(Clone)]
pub enum Combine {
    Replace,
    Modulate,
    Decal,
    Blend(Vec3),
    Add,
}

#[derive(Clone)]
pub struct Texture {
    pub pixels: Arc<[Color]>,
    pub width: usize,
    pub height: usize,
    pub has_color: bool,
    pub has_alpha: bool,
    pub wrap_s: Wrap,
    pub wrap_t: Wrap,
    pub combine: Combine,
}

impl Texture {
    pub fn apply(&self, input: Vec4, coord: Vec3) -> Vec4 {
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
