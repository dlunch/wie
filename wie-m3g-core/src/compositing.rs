use wie_backend::render::fragment::BlendFactor;

use crate::reader::Invalid;

/// How a fragment combines with the frame buffer.
#[derive(Clone, Copy)]
pub enum BlendMode {
    Alpha = 64,
    AlphaAdd = 65,
    Modulate = 66,
    ModulateX2 = 67,
    Replace = 68,
}

impl TryFrom<i32> for BlendMode {
    type Error = Invalid;

    fn try_from(value: i32) -> Result<Self, Invalid> {
        let modes = [Self::Alpha, Self::AlphaAdd, Self::Modulate, Self::ModulateX2, Self::Replace];
        modes.into_iter().find(|&mode| mode as i32 == value).ok_or(Invalid)
    }
}

impl BlendMode {
    /// The source and destination factors.
    pub fn factors(self) -> (BlendFactor, BlendFactor) {
        match self {
            Self::Alpha => (BlendFactor::SourceAlpha, BlendFactor::OneMinusSourceAlpha),
            Self::AlphaAdd => (BlendFactor::SourceAlpha, BlendFactor::One),
            Self::Modulate => (BlendFactor::DestinationColor, BlendFactor::Zero),
            Self::ModulateX2 => (BlendFactor::DestinationColor, BlendFactor::SourceColor),
            Self::Replace => (BlendFactor::One, BlendFactor::Zero),
        }
    }
}
