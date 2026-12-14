use glam::Vec4;

use super::texture::{TEXTURE_UNITS, Texture};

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
    pub fn value(self, src: Vec4, dst: Vec4) -> Vec4 {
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
