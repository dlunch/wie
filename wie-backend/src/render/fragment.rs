use glam::{Vec3, Vec4};

use super::texture::{TEXTURE_UNITS, Texture};

#[derive(Clone, Copy, PartialEq)]
pub enum BlendFactor {
    Zero,
    One,
    SourceAlpha,
    OneMinusSourceAlpha,
    SourceColor,
    DestinationColor,
    Constant(f32),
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
            Self::Constant(value) => Vec4::splat(value),
        }
    }
}

/// How the weighted source and destination colours combine (glBlendEquation).
#[derive(Clone, Copy, PartialEq)]
pub enum BlendEquation {
    Add,
    /// The destination minus the source.
    ReverseSubtract,
}

#[derive(Clone, Copy)]
pub enum Cull {
    Front,
    Back,
    None,
}

impl Cull {
    #[inline]
    pub fn rejects(&self, back_facing: bool) -> bool {
        match self {
            Self::Front => !back_facing,
            Self::Back => back_facing,
            Self::None => false,
        }
    }
}

pub struct Fog {
    pub color: Vec3,
    pub falloff: Falloff,
}

impl Fog {
    #[inline]
    pub fn apply(&self, color: Vec4, distance: f32) -> Vec4 {
        let factor = match self.falloff {
            Falloff::Linear { near, far } => ((far - distance) / (far - near)).clamp(0.0, 1.0),
            Falloff::Exponential { density } => libm::expf(-density * distance),
        };
        self.color.lerp(color.truncate(), factor).extend(color.w)
    }
}

pub enum Falloff {
    Linear { near: f32, far: f32 },
    Exponential { density: f32 },
}

pub struct FragmentState {
    pub cull: Cull,
    pub clockwise: bool,
    pub fog: Option<Fog>,
    pub depth_offset_factor: f32,
    pub depth_offset_units: f32,
    pub textures: [Option<Texture>; TEXTURE_UNITS],
    pub blend: (BlendFactor, BlendFactor),
    pub blend_equation: BlendEquation,
    pub alpha_threshold: f32,
    pub depth_test: bool,
    pub depth_write: bool,
    pub color_write: bool,
    pub alpha_write: bool,
}

impl Default for FragmentState {
    fn default() -> Self {
        Self {
            cull: Cull::Back,
            clockwise: false,
            fog: None,
            depth_offset_factor: 0.0,
            depth_offset_units: 0.0,
            textures: [None, None],
            blend: (BlendFactor::One, BlendFactor::Zero),
            blend_equation: BlendEquation::Add,
            alpha_threshold: 0.0,
            depth_test: true,
            depth_write: true,
            color_write: true,
            alpha_write: true,
        }
    }
}
