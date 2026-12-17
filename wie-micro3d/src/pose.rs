use alloc::vec::Vec;
use core::ops::{Add, Mul, Sub};

use glam::{DAffine3, DMat3, DQuat, DVec3};

use crate::{
    fixed::Angle,
    mbac::{Bone, Model, PatternMask},
    mtra::{Action, Channels, Frame, Key, Segment},
};

/// A model in the pose and with the patterns of an action frame.
pub struct PosedModel {
    pub model: Model,
    /// Each bone's transform into model space.
    pub posture: Vec<DAffine3>,
    pub patterns: PatternMask,
}

impl PosedModel {
    /// `model` at `frame` of `action`, or in its bind pose with only the base pattern without an action.
    pub fn new(model: Model, action: Option<&Action>, frame: Frame) -> Self {
        Self {
            posture: pose(&model.bones, action, frame),
            patterns: action.map_or(PatternMask::BASE, |action| action.patterns(frame)),
            model,
        }
    }
}

/// The bones' transforms into model space for `action` at `frame`, or the bind pose without an action. An action
/// is relative to each bone's frame (TRA 4.2.3), so bone i maps by World_parent · Bind_i · A_i(frame).
fn pose(bones: &[Bone], action: Option<&Action>, frame: Frame) -> Vec<DAffine3> {
    let mut transforms: Vec<DAffine3> = Vec::with_capacity(bones.len());
    for (index, bone) in bones.iter().enumerate() {
        let local = match action.and_then(|action| action.segments.get(index)) {
            Some(segment) => bone.bind * segment_transform(segment, frame),
            None => bone.bind,
        };
        // Bones are stored parents first.
        let transform = match bone.parent {
            Some(parent) => transforms[parent] * local,
            None => local,
        };
        transforms.push(transform);
    }
    transforms
}

fn segment_transform(segment: &Segment, frame: Frame) -> DAffine3 {
    let channels = match segment {
        Segment::Matrix(matrix) => return *matrix,
        Segment::Identity => return DAffine3::IDENTITY,
        Segment::Keyed(channels) => channels,
    };
    let Channels {
        translation,
        scale,
        rotation,
        roll,
    } = channels;

    // Scale, then roll about +z, then turn +z to the rotate vector by the shortest arc, then translate
    // (TRA 4.2.3).
    let scale = sample(scale, frame, DVec3::from).unwrap_or(DVec3::ONE);
    let roll = sample(roll, frame, Angle::radians).unwrap_or_default();
    let direction = sample(rotation, frame, |vector| vector.as_dvec3()).unwrap_or_default();
    let turn = DQuat::from_rotation_arc(DVec3::Z, direction.normalize_or(DVec3::Z));
    let translation = sample(translation, frame, |vector| vector.as_dvec3()).unwrap_or_default();
    DAffine3::from_mat3_translation(
        DMat3::from_quat(turn) * DMat3::from_rotation_z(roll) * DMat3::from_diagonal(scale),
        translation,
    )
}

/// Interpolates linearly between the keys around `frame`; before the first and after the last key that key
/// holds. None without keys.
fn sample<T: Copy, V>(keys: &[Key<T>], frame: Frame, value: impl Fn(T) -> V) -> Option<V>
where
    V: Copy + Add<Output = V> + Sub<Output = V> + Mul<f64, Output = V>,
{
    let next = keys.partition_point(|key| key.frame <= frame);
    let (Some(before), Some(after)) = (next.checked_sub(1).and_then(|index| keys.get(index)), keys.get(next)) else {
        return keys.get(next.saturating_sub(1)).map(|key| value(key.value));
    };
    let t = f64::from(frame.0 - before.frame.0) / f64::from(after.frame.0 - before.frame.0);
    let (start, end) = (value(before.value), value(after.value));
    Some(start + (end - start) * t)
}

#[cfg(test)]
mod tests {
    use alloc::vec;

    use glam::IVec3;

    use super::*;
    use crate::fixed::FixedVector;

    #[test]
    fn pose_applies_parent_bind_and_interpolated_keys() {
        let root = DAffine3::from_translation(DVec3::new(0.0, 0.0, 100.0));
        let bones = [
            Bone {
                vertex_count: 0,
                parent: None,
                bind: root,
            },
            Bone {
                vertex_count: 1,
                parent: Some(0),
                bind: DAffine3::IDENTITY,
            },
        ];
        // The root's segment has no keys. The child moves from x 0 to 20 and grows from 1 to 3 along its z axis
        // over frames 0-10, with its +z axis turned to +x.
        let action = Action {
            last_frame: Frame::new(10),
            pattern_switches: Vec::new(),
            segments: vec![
                Segment::Keyed(Channels {
                    translation: Vec::new(),
                    scale: Vec::new(),
                    rotation: Vec::new(),
                    roll: Vec::new(),
                }),
                Segment::Keyed(Channels {
                    translation: vec![
                        Key {
                            frame: Frame(0),
                            value: IVec3::new(0, 0, 0),
                        },
                        Key {
                            frame: Frame::new(10),
                            value: IVec3::new(20, 0, 0),
                        },
                    ],
                    scale: vec![
                        Key {
                            frame: Frame(0),
                            value: FixedVector::from(DVec3::ONE),
                        },
                        Key {
                            frame: Frame::new(10),
                            value: FixedVector::from(DVec3::new(1.0, 1.0, 3.0)),
                        },
                    ],
                    rotation: vec![Key {
                        frame: Frame(0),
                        value: IVec3::new(4096, 0, 0),
                    }],
                    roll: Vec::new(),
                }),
            ],
        };
        let point = DVec3::new(0.0, 0.0, 10.0);

        let halfway = pose(&bones, Some(&action), Frame(5 << 16 | 1 << 15));
        assert_eq!(halfway[1].transform_point3(point).round(), DVec3::new(32.0, 0.0, 100.0));
        let after_last_key = pose(&bones, Some(&action), Frame::new(20));
        assert_eq!(after_last_key[1].transform_point3(point).round(), DVec3::new(50.0, 0.0, 100.0));
        let bind = pose(&bones, None, Frame(0));
        assert_eq!(bind[1].transform_point3(point).round(), DVec3::new(0.0, 0.0, 110.0));
    }
}
