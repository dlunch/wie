use alloc::{vec, vec::Vec};

use glam::{IVec2, IVec3};

use crate::{
    fixed::{Angle, Fixed},
    primitive::Command,
    scene::EnvironmentAttribute,
};

// Command list words (MascotCapsule v3 Graphics3D COMMAND_*, M3DCMD_* in C): the command is in the top byte, and some
// take an operand in the others. Primitive command words are positive.
const VERSION_1_0: u32 = 0xfe00_0001;
const COMMAND_MASK: u32 = 0xff00_0000;
const COMMAND_END: u32 = 0x8000_0000;
const COMMAND_NOP: u32 = 0x8100_0000;
const COMMAND_FLUSH: u32 = 0x8200_0000;
const COMMAND_ATTRIBUTE: u32 = 0x8300_0000;
const COMMAND_CLIP: u32 = 0x8400_0000;
const COMMAND_CENTER: u32 = 0x8500_0000;
const COMMAND_TEXTURE_INDEX: u32 = 0x8600_0000;
const COMMAND_AFFINE_INDEX: u32 = 0x8700_0000;
const COMMAND_PARALLEL_SCALE: u32 = 0x9000_0000;
const COMMAND_PARALLEL_SIZE: u32 = 0x9100_0000;
const COMMAND_PERSPECTIVE_FOV: u32 = 0x9200_0000;
const COMMAND_PERSPECTIVE_WH: u32 = 0x9300_0000;
const COMMAND_AMBIENT_LIGHT: u32 = 0xa000_0000;
const COMMAND_DIRECTION_LIGHT: u32 = 0xa100_0000;
const COMMAND_THRESHOLD: u32 = 0xaf00_0000;

pub enum ListCommand {
    Flush,
    Attribute(EnvironmentAttribute),
    Clip {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    },
    Center(IVec2),
    TextureIndex(u32),
    AffineIndex(u32),
    ParallelScale {
        x: Fixed,
        y: Fixed,
    },
    ParallelSize {
        width: i32,
        height: i32,
    },
    Perspective {
        near: i32,
        far: i32,
        angle: Angle,
    },
    PerspectiveSize {
        near: i32,
        far: i32,
        width: Fixed,
        height: Fixed,
    },
    AmbientLight(Fixed),
    DirectionLight {
        direction: IVec3,
        intensity: Fixed,
    },
    Threshold {
        threshold: i32,
        high: i32,
        low: i32,
    },
    /// The command and its coordinate, normal, texture coordinate and colour arrays.
    Primitives(Command, [Vec<i32>; 4]),
}

/// The commands of a list up to COMMAND_END or the end of `words`, without COMMAND_NOPs. None for an unknown version or
/// command or missing operands.
pub fn decode(words: &[i32]) -> Option<Vec<ListCommand>> {
    let (&version, mut rest) = words.split_first()?;
    if version as u32 != VERSION_1_0 {
        return None;
    }

    let mut commands = vec![];
    // The end of the array also ends the list: a title's lists have no COMMAND_END.
    while let Some((&word, operands)) = rest.split_first() {
        let word = word as u32;
        let value = word & !COMMAND_MASK;
        let (command, operand_count) = match (word & COMMAND_MASK, operands) {
            (COMMAND_END, _) => break,
            (COMMAND_NOP, _) => {
                rest = operands.get(value as usize..)?;
                continue;
            }
            (COMMAND_FLUSH, _) => (ListCommand::Flush, 0),
            (COMMAND_ATTRIBUTE, _) => (ListCommand::Attribute(EnvironmentAttribute::from_bits_truncate(value as i32)), 0),
            (COMMAND_CLIP, &[left, top, right, bottom, ..]) => (ListCommand::Clip { left, top, right, bottom }, 4),
            (COMMAND_CENTER, &[x, y, ..]) => (ListCommand::Center(IVec2::new(x, y)), 2),
            (COMMAND_TEXTURE_INDEX, _) => (ListCommand::TextureIndex(value), 0),
            (COMMAND_AFFINE_INDEX, _) => (ListCommand::AffineIndex(value), 0),
            (COMMAND_PARALLEL_SCALE, &[x, y, ..]) => (ListCommand::ParallelScale { x: Fixed(x), y: Fixed(y) }, 2),
            (COMMAND_PARALLEL_SIZE, &[width, height, ..]) => (ListCommand::ParallelSize { width, height }, 2),
            (COMMAND_PERSPECTIVE_FOV, &[near, far, angle, ..]) => (
                ListCommand::Perspective {
                    near,
                    far,
                    angle: Angle(angle),
                },
                3,
            ),
            (COMMAND_PERSPECTIVE_WH, &[near, far, width, height, ..]) => (
                ListCommand::PerspectiveSize {
                    near,
                    far,
                    width: Fixed(width),
                    height: Fixed(height),
                },
                4,
            ),
            (COMMAND_AMBIENT_LIGHT, &[intensity, ..]) => (ListCommand::AmbientLight(Fixed(intensity)), 1),
            (COMMAND_DIRECTION_LIGHT, &[x, y, z, intensity, ..]) => (
                ListCommand::DirectionLight {
                    direction: IVec3::new(x, y, z),
                    intensity: Fixed(intensity),
                },
                4,
            ),
            (COMMAND_THRESHOLD, &[threshold, high, low, ..]) => (ListCommand::Threshold { threshold, high, low }, 3),
            _ => {
                let command = Command::decode(word)?;
                let mut arrays: [Vec<i32>; 4] = Default::default();
                let mut data = operands;
                for (array, length) in arrays.iter_mut().zip(command.array_lengths()) {
                    let (head, tail) = data.split_at_checked(length)?;
                    *array = head.to_vec();
                    data = tail;
                }
                (ListCommand::Primitives(command, arrays), operands.len() - data.len())
            }
        };
        commands.push(command);
        rest = &operands[operand_count..];
    }
    Some(commands)
}
