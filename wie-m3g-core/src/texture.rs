use glam::Vec3;

use wie_backend::render::texture::{Combine, Wrap};

use crate::reader::Invalid;

/// How a texel combines with the incoming fragment colour.
#[derive(Clone, Copy)]
pub enum TextureFunction {
    Add = 224,
    Blend = 225,
    Decal = 226,
    Modulate = 227,
    Replace = 228,
}

impl TryFrom<i32> for TextureFunction {
    type Error = Invalid;

    fn try_from(value: i32) -> Result<Self, Invalid> {
        let functions = [Self::Add, Self::Blend, Self::Decal, Self::Modulate, Self::Replace];
        functions.into_iter().find(|&function| function as i32 == value).ok_or(Invalid)
    }
}

impl TextureFunction {
    pub fn combine(self, blend_color: Vec3) -> Combine {
        match self {
            Self::Add => Combine::Add,
            Self::Blend => Combine::Blend(blend_color),
            Self::Decal => Combine::Decal,
            Self::Modulate => Combine::Modulate,
            Self::Replace => Combine::Replace,
        }
    }
}

#[derive(Clone, Copy)]
pub enum WrapMode {
    Clamp = 240,
    Repeat = 241,
}

impl TryFrom<i32> for WrapMode {
    type Error = Invalid;

    fn try_from(value: i32) -> Result<Self, Invalid> {
        let modes = [Self::Clamp, Self::Repeat];
        modes.into_iter().find(|&mode| mode as i32 == value).ok_or(Invalid)
    }
}

impl From<WrapMode> for Wrap {
    fn from(mode: WrapMode) -> Self {
        match mode {
            WrapMode::Clamp => Self::Clamp,
            WrapMode::Repeat => Self::Repeat,
        }
    }
}
