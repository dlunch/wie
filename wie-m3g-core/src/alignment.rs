use crate::reader::Invalid;

/// What an axis of a node points at.
#[derive(Clone, Copy, PartialEq)]
pub enum AlignmentTarget {
    None = 144,
    Origin = 145,
    XAxis = 146,
    YAxis = 147,
    ZAxis = 148,
}

impl TryFrom<i32> for AlignmentTarget {
    type Error = Invalid;

    fn try_from(value: i32) -> Result<Self, Invalid> {
        let targets = [Self::None, Self::Origin, Self::XAxis, Self::YAxis, Self::ZAxis];
        targets.into_iter().find(|&target| target as i32 == value).ok_or(Invalid)
    }
}
