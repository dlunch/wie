use alloc::vec::Vec;

use bytemuck::{Pod, Zeroable, pod_read_unaligned};
use glam::{DAffine3, IVec3};

use crate::{
    bits::Bits,
    fixed::{Angle, Fixed, FixedVector},
    mbac::PatternMask,
};

const VERSION_4: u8 = 4;
const VERSION_5: u8 = 5;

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

/// Key lists of a segment, relative to its bone (TRA 4.2.3). A missing translation or roll is zero and a missing
/// scale is one.
pub struct Channels {
    pub translation: Vec<Key<IVec3>>,
    /// Scale along the segment's axes.
    pub scale: Vec<Key<FixedVector>>,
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
    /// The highest frame, which getNumFrames returns (programming manual §4.3.2).
    pub last_frame: Frame,
    /// One per bone of the model.
    pub segments: Vec<Segment>,
    /// The patterns drawn from each key's frame on (the TRA DynamicPolygons keys, TRA 4.2.4).
    pub pattern_switches: Vec<Key<PatternMask>>,
}

impl Action {
    /// The patterns of the last switch in list order at or before `frame`, or only the base before any.
    pub fn patterns(&self, frame: Frame) -> PatternMask {
        self.pattern_switches
            .iter()
            .rev()
            .find(|key| key.frame <= frame)
            .map_or(PatternMask::BASE, |key| key.value)
    }
}

pub struct Animation {
    pub actions: Vec<Action>,
}

impl Animation {
    pub fn parse(data: &[u8]) -> Option<Self> {
        let header: Header = pod_read_unaligned(data.get(..size_of::<Header>())?);
        if ![VERSION_4, VERSION_5].contains(&header.version) {
            tracing::warn!("Unsupported MTRA version {}", header.version);
            return None;
        }
        let action_count = usize::from(u16::from_le(header.action_count));
        let segment_count = usize::from(u16::from_le(header.segment_count));

        let mut bits = Bits::new(&data[size_of::<Header>()..]);

        let mut actions = Vec::with_capacity(action_count);
        for _ in 0..action_count {
            let last_frame = Frame::new(bits.unsigned(16) as u16);
            let mut segments = Vec::with_capacity(segment_count);
            for _ in 0..segment_count {
                let segment = match bits.unsigned(8) {
                    0 => Segment::Matrix(bits.matrix()),
                    1 => Segment::Identity,
                    2 => Segment::Keyed(Channels {
                        translation: keys(&mut bits, vector),
                        scale: keys(&mut bits, |bits| {
                            let [x, y, z] = [(); 3].map(|_| Fixed(bits.signed(16)));
                            FixedVector { x, y, z }
                        }),
                        rotation: keys(&mut bits, vector),
                        roll: keys(&mut bits, |bits| Angle(bits.signed(16))),
                    }),
                    3 => {
                        let translation = vector(&mut bits);
                        let rotation = keys(&mut bits, vector);
                        let roll = Angle(bits.signed(16));
                        Segment::Keyed(Channels {
                            translation: Vec::from([Key {
                                frame: Frame(0),
                                value: translation,
                            }]),
                            scale: Vec::new(),
                            rotation,
                            roll: Vec::from([Key {
                                frame: Frame(0),
                                value: roll,
                            }]),
                        })
                    }
                    4 => Segment::Keyed(Channels {
                        translation: Vec::new(),
                        scale: Vec::new(),
                        rotation: keys(&mut bits, vector),
                        roll: keys(&mut bits, |bits| Angle(bits.signed(16))),
                    }),
                    5 => Segment::Keyed(Channels {
                        translation: Vec::new(),
                        scale: Vec::new(),
                        rotation: keys(&mut bits, vector),
                        roll: Vec::new(),
                    }),
                    6 => Segment::Keyed(Channels {
                        translation: keys(&mut bits, vector),
                        scale: Vec::new(),
                        rotation: keys(&mut bits, vector),
                        roll: keys(&mut bits, |bits| Angle(bits.signed(16))),
                    }),
                    kind => {
                        tracing::warn!("Unsupported MTRA segment type {kind}");
                        return None;
                    }
                };
                segments.push(segment);
            }
            // A count, then per switch a 16-bit frame and a 32-bit mask. Version 4 has no such list and is otherwise
            // the same.
            let pattern_switches = if header.version == VERSION_4 {
                Vec::new()
            } else {
                keys(&mut bits, |bits| PatternMask(bits.unsigned(16) | bits.unsigned(16) << 16))
            };
            actions.push(Action {
                last_frame,
                segments,
                pattern_switches,
            });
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

/// A key count followed by that many keys, each a frame and a `value`.
fn keys<T>(bits: &mut Bits, value: impl Fn(&mut Bits) -> T) -> Vec<Key<T>> {
    let count = bits.unsigned(16);
    (0..count)
        .map(|_| Key {
            frame: Frame::new(bits.unsigned(16) as u16),
            value: value(bits),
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
    fn parse_reads_each_segment_type_and_pattern_switches() {
        let mut data = Vec::from(*b"MT\x05\x00");
        let words = |data: &mut Vec<u8>, values: &[i32]| data.extend(values.iter().flat_map(|&value| (value as i16).to_le_bytes()));
        // 2 actions of 4 segments; the per-type counts and the data size are not used.
        words(&mut data, &[2, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);

        words(&mut data, &[10]);
        data.push(0);
        words(&mut data, &[4096, 0, 0, 1, 0, 4096, 0, 2, 0, 0, 4096, 3]);
        data.push(1);
        data.push(6);
        // Translation keys at frames 0 and 10, one rotation key, one roll key at frame 5.
        words(&mut data, &[2, 0, 1, 2, 3, 10, 4, 5, 6, 1, 0, 0, 0, 4096, 1, 5, 256]);
        data.push(2);
        // One translation key, scale keys at frames 0 and 8, one rotation key, one roll key at frame 2.
        words(
            &mut data,
            &[
                1, 0, 10, 20, 30, 2, 0, 4096, 4096, 4096, 8, 8192, 2048, 4096, 1, 0, 0, 4096, 0, 1, 2, -100,
            ],
        );
        // Pattern switches: frame 0, patterns 1 and 2; frame 3, pattern 17.
        words(&mut data, &[2, 0, 6, 0, 3, 0, 2]);

        words(&mut data, &[7]);
        data.push(3);
        // Constant translation, one rotation key, constant roll.
        words(&mut data, &[7, 8, 9, 1, 0, 0, 4096, 0, -5]);
        data.push(4);
        words(&mut data, &[0, 0]);
        data.push(5);
        words(&mut data, &[0]);
        data.push(1);
        // No pattern switches.
        words(&mut data, &[0]);

        let animation = Animation::parse(&data).unwrap();

        let [first, second] = &animation.actions[..] else {
            panic!("two actions expected")
        };
        assert_eq!((first.last_frame.0, second.last_frame.0), (10 << 16, 7 << 16));
        let patterns = [Frame(-1), Frame((3 << 16) - 1), Frame::new(3), Frame::new(10)].map(|frame| first.patterns(frame).0);
        assert_eq!(patterns, [0, 6, 1 << 17, 1 << 17]);
        assert!(second.pattern_switches.is_empty());
        let [Segment::Matrix(matrix), Segment::Identity, Segment::Keyed(keyed), Segment::Keyed(scaled)] = &first.segments[..] else {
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
        let scales: Vec<_> = scaled.scale.iter().map(|key| (key.frame.0, cast::<_, [i32; 3]>(key.value))).collect();
        assert_eq!(scales, [(0, [4096, 4096, 4096]), (8 << 16, [8192, 2048, 4096])]);
        assert_eq!(cast::<_, [i32; 3]>(scaled.translation[0].value), [10, 20, 30]);
        assert_eq!(cast::<_, [i32; 3]>(scaled.rotation[0].value), [0, 4096, 0]);
        assert_eq!((scaled.roll[0].frame.0, scaled.roll[0].value.0), (2 << 16, -100));

        let [Segment::Keyed(constant), Segment::Keyed(_), Segment::Keyed(_), Segment::Identity] = &second.segments[..] else {
            panic!("three keyed segments and an identity expected")
        };
        assert_eq!(cast::<_, [i32; 3]>(constant.translation[0].value), [7, 8, 9]);
        assert_eq!(constant.roll[0].value.0, -5);
    }

    #[test]
    fn parse_reads_version_4_without_pattern_switches() {
        let mut data = Vec::from(*b"MT\x04\x00");
        let words = |data: &mut Vec<u8>, values: &[i32]| data.extend(values.iter().flat_map(|&value| (value as i16).to_le_bytes()));
        // 2 actions of 1 segment; the per-type counts and the data size are not used.
        words(&mut data, &[2, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        words(&mut data, &[49]);
        data.push(5);
        words(&mut data, &[1, 0, 0, 0, 4096]);
        words(&mut data, &[120]);
        data.push(1);

        let animation = Animation::parse(&data).unwrap();

        let [first, second] = &animation.actions[..] else {
            panic!("two actions expected")
        };
        assert_eq!((first.last_frame.0, second.last_frame.0), (49 << 16, 120 << 16));
        assert!(matches!(first.segments[..], [Segment::Keyed(_)]) && matches!(second.segments[..], [Segment::Identity]));
        assert!(first.pattern_switches.is_empty() && second.pattern_switches.is_empty());
    }
}
