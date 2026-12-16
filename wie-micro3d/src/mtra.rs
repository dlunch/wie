use alloc::vec::Vec;

use bytemuck::{Pod, Zeroable, pod_read_unaligned};
use glam::{DAffine3, IVec3};

use crate::{bits::Bits, fixed::Angle};

const VERSION: u8 = 5;

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Header {
    _magic: [u8; 2],
    version: u8,
    _reserved: u8,
    action_count: u16,
    segment_count: u16,
    _segment_type_counts: [u16; 8],
    _key_data_size: u32,
}

// An entry of an action's pattern switch list.
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct PatternSwitch {
    _frame: u16,
    _mask: [u8; 4],
}

/// A frame number in 16.16 fixed point, as Figure.setPosture takes it (MascotCapsule v3 programming manual).
/// The field is the guest's raw value.
#[derive(Clone, Copy, PartialEq, PartialOrd, Pod, Zeroable)]
#[repr(transparent)]
pub struct Frame(pub i32);

impl Frame {
    pub fn new(frame: u16) -> Self {
        Self(i32::from(frame) << 16)
    }
}

pub struct Key<T> {
    pub frame: Frame,
    pub value: T,
}

/// Key lists of a segment, relative to its bone (TRA 4.2.3). A missing translation or roll is zero.
pub struct Channels {
    pub translation: Vec<Key<IVec3>>,
    /// The direction of the segment's +z axis, of any length.
    pub rotation: Vec<Key<IVec3>>,
    /// Rotation about the segment's +z axis.
    pub roll: Vec<Key<Angle>>,
}

pub enum Segment {
    Matrix(DAffine3),
    Identity,
    Keyed(Channels),
}

pub struct Action {
    /// The last frame; `frame_count` itself is a valid frame.
    pub frame_count: u16,
    /// One per bone of the model.
    pub segments: Vec<Segment>,
}

impl Action {
    /// The maximum frame value, in setPosture's units (programming manual §4.3.2).
    pub fn end_frame(&self) -> Frame {
        Frame::new(self.frame_count)
    }
}

pub struct Animation {
    actions: Vec<Action>,
}

impl Animation {
    pub fn parse(data: &[u8]) -> Option<Self> {
        let header: Header = pod_read_unaligned(data.get(..size_of::<Header>())?);
        if header.version != VERSION {
            tracing::warn!("Unsupported MTRA version {}", header.version);
            return None;
        }
        let action_count = usize::from(u16::from_le(header.action_count));
        let segment_count = usize::from(u16::from_le(header.segment_count));

        let mut bits = Bits::new(&data[size_of::<Header>()..]);

        let mut actions = Vec::with_capacity(action_count);
        for _ in 0..action_count {
            let frame_count = bits.unsigned(16) as u16;
            let mut segments = Vec::with_capacity(segment_count);
            for _ in 0..segment_count {
                let segment = match bits.unsigned(8) {
                    0 => Segment::Matrix(bits.matrix()),
                    1 => Segment::Identity,
                    3 => {
                        let translation = vector(&mut bits);
                        let rotation = vector_keys(&mut bits);
                        let roll = Angle(bits.signed(16));
                        Segment::Keyed(Channels {
                            translation: Vec::from([Key {
                                frame: Frame(0),
                                value: translation,
                            }]),
                            rotation,
                            roll: Vec::from([Key {
                                frame: Frame(0),
                                value: roll,
                            }]),
                        })
                    }
                    4 => Segment::Keyed(Channels {
                        translation: Vec::new(),
                        rotation: vector_keys(&mut bits),
                        roll: roll_keys(&mut bits),
                    }),
                    5 => Segment::Keyed(Channels {
                        translation: Vec::new(),
                        rotation: vector_keys(&mut bits),
                        roll: Vec::new(),
                    }),
                    6 => Segment::Keyed(Channels {
                        translation: vector_keys(&mut bits),
                        rotation: vector_keys(&mut bits),
                        roll: roll_keys(&mut bits),
                    }),
                    kind => {
                        tracing::warn!("Unsupported MTRA segment type {kind}");
                        return None;
                    }
                };
                segments.push(segment);
            }
            // Pattern switches follow their count. Figures are drawn with all patterns.
            let switches = bits.unsigned(16) as usize;
            bits.skip(switches * size_of::<PatternSwitch>() * 8);
            actions.push(Action { frame_count, segments });
        }

        Some(Self { actions })
    }

    pub fn action(&self, index: i32) -> Option<&Action> {
        self.actions.get(usize::try_from(index).ok()?)
    }
}

fn vector(bits: &mut Bits) -> IVec3 {
    IVec3::from_array([(); 3].map(|_| bits.signed(16)))
}

fn vector_keys(bits: &mut Bits) -> Vec<Key<IVec3>> {
    let count = bits.unsigned(16);
    (0..count)
        .map(|_| Key {
            frame: Frame::new(bits.unsigned(16) as u16),
            value: vector(bits),
        })
        .collect()
}

fn roll_keys(bits: &mut Bits) -> Vec<Key<Angle>> {
    let count = bits.unsigned(16);
    (0..count)
        .map(|_| Key {
            frame: Frame::new(bits.unsigned(16) as u16),
            value: Angle(bits.signed(16)),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use alloc::vec::Vec;

    use bytemuck::cast;

    use super::*;
    use crate::fixed::Affine;

    #[test]
    fn parse_reads_each_segment_type_and_skips_pattern_switches() {
        let mut data = Vec::from(*b"MT\x05\x00");
        let words = |data: &mut Vec<u8>, values: &[i32]| data.extend(values.iter().flat_map(|&value| (value as i16).to_le_bytes()));
        // 2 actions of 3 segments; the per-type counts and the data size are not used.
        words(&mut data, &[2, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);

        words(&mut data, &[10]);
        data.push(0);
        words(&mut data, &[4096, 0, 0, 1, 0, 4096, 0, 2, 0, 0, 4096, 3]);
        data.push(1);
        data.push(6);
        // Translation keys at frames 0 and 10, one rotation key, one roll key at frame 5.
        words(&mut data, &[2, 0, 1, 2, 3, 10, 4, 5, 6, 1, 0, 0, 0, 4096, 1, 5, 256]);
        // One pattern switch: frame 3, mask 0xff.
        words(&mut data, &[1, 3, 0xff, 0]);

        words(&mut data, &[7]);
        data.push(3);
        // Constant translation, one rotation key, constant roll.
        words(&mut data, &[7, 8, 9, 1, 0, 0, 4096, 0, -5]);
        data.push(4);
        words(&mut data, &[0, 0]);
        data.push(5);
        words(&mut data, &[0, 0]);

        let animation = Animation::parse(&data).unwrap();

        let [first, second] = &animation.actions[..] else {
            panic!("two actions expected")
        };
        assert_eq!((first.frame_count, second.frame_count), (10, 7));
        let [Segment::Matrix(matrix), Segment::Identity, Segment::Keyed(keyed)] = &first.segments[..] else {
            panic!("matrix, identity and keyed segments expected")
        };
        assert_eq!(cast::<_, [i32; 12]>(Affine::from(*matrix)), [4096, 0, 0, 1, 0, 4096, 0, 2, 0, 0, 4096, 3]);
        let translations: Vec<_> = keyed
            .translation
            .iter()
            .map(|key| (key.frame.0, cast::<_, [i32; 3]>(key.value)))
            .collect();
        assert_eq!(translations, [(0, [1, 2, 3]), (10 << 16, [4, 5, 6])]);
        assert_eq!(cast::<_, [i32; 3]>(keyed.rotation[0].value), [0, 0, 4096]);
        assert_eq!((keyed.roll[0].frame.0, keyed.roll[0].value.0), (5 << 16, 256));

        let [Segment::Keyed(constant), Segment::Keyed(_), Segment::Keyed(_)] = &second.segments[..] else {
            panic!("three keyed segments expected")
        };
        assert_eq!(cast::<_, [i32; 3]>(constant.translation[0].value), [7, 8, 9]);
        assert_eq!(constant.roll[0].value.0, -5);
    }
}
