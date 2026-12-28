use wie_backend::render::fragment::Cull;

use crate::reader::Invalid;

/// Which side of a polygon is not drawn.
#[derive(Clone, Copy)]
pub enum Culling {
    Back = 160,
    Front = 161,
    None = 162,
}

impl TryFrom<i32> for Culling {
    type Error = Invalid;

    fn try_from(value: i32) -> Result<Self, Invalid> {
        let modes = [Self::Back, Self::Front, Self::None];
        modes.into_iter().find(|&mode| mode as i32 == value).ok_or(Invalid)
    }
}

impl From<Culling> for Cull {
    fn from(culling: Culling) -> Self {
        match culling {
            Culling::Back => Self::Back,
            Culling::Front => Self::Front,
            Culling::None => Self::None,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Shading {
    Flat = 164,
    Smooth = 165,
}

impl TryFrom<i32> for Shading {
    type Error = Invalid;

    fn try_from(value: i32) -> Result<Self, Invalid> {
        let modes = [Self::Flat, Self::Smooth];
        modes.into_iter().find(|&mode| mode as i32 == value).ok_or(Invalid)
    }
}

/// The order in which the vertices of a front-facing polygon appear.
#[derive(Clone, Copy, PartialEq)]
pub enum Winding {
    CounterClockwise = 168,
    Clockwise = 169,
}

impl TryFrom<i32> for Winding {
    type Error = Invalid;

    fn try_from(value: i32) -> Result<Self, Invalid> {
        let windings = [Self::CounterClockwise, Self::Clockwise];
        windings.into_iter().find(|&winding| winding as i32 == value).ok_or(Invalid)
    }
}
