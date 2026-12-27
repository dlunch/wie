use bitflags::bitflags;

use crate::reader::Invalid;

#[derive(Clone, Copy, PartialEq)]
pub enum LightMode {
    Ambient = 128,
    Directional = 129,
    Omni = 130,
    Spot = 131,
}

impl TryFrom<i32> for LightMode {
    type Error = Invalid;

    fn try_from(value: i32) -> Result<Self, Invalid> {
        let modes = [Self::Ambient, Self::Directional, Self::Omni, Self::Spot];
        modes.into_iter().find(|&mode| mode as i32 == value).ok_or(Invalid)
    }
}

bitflags! {
    /// The colours of a material that a colour setter changes.
    #[derive(Clone, Copy, Debug)]
    pub struct MaterialColors: i32 {
        const AMBIENT = 1024;
        const DIFFUSE = 2048;
        const EMISSIVE = 4096;
        const SPECULAR = 8192;
    }
}
