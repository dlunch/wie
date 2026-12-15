use alloc::vec::Vec;

use glam::{DAffine3, DMat3, DQuat, DVec3};

use crate::{
    mbac::Bone,
    mtra::{Action, Channels, Frame, Key, Segment},
};

/// The bones' transforms into model space for `action` at `frame`, or the bind pose without an action. An action
/// is relative to each bone's frame (TRA 4.2.3), so bone i maps by World_parent · Bind_i · A_i(frame).
pub fn pose(bones: &[Bone], action: Option<&Action>, frame: Frame) -> Vec<DAffine3> {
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
    let Channels { translation, rotation, roll } = channels;
    let frame = frame.to_f64();

    // Roll about +z, then turn +z to the rotate vector by the shortest arc, then translate (TRA 4.2.3).
    let [roll] = sample(roll, frame, |angle| [angle.radians()]);
    let direction = DVec3::from_array(sample(rotation, frame, |vector| vector.as_dvec3().to_array()));
    let turn = DQuat::from_rotation_arc(DVec3::Z, direction.normalize_or(DVec3::Z));
    let translation = DVec3::from_array(sample(translation, frame, |vector| vector.as_dvec3().to_array()));
    DAffine3::from_mat3_translation(DMat3::from_quat(turn) * DMat3::from_rotation_z(roll), translation)
}

/// Interpolates linearly between the keys around `frame`; before the first and after the last key that key
/// holds, and without keys the value is zero.
fn sample<T: Copy, const N: usize>(keys: &[Key<T>], frame: f64, value: impl Fn(T) -> [f64; N]) -> [f64; N] {
    let next = keys.partition_point(|key| f64::from(key.frame) <= frame);
    let (Some(before), Some(after)) = (next.checked_sub(1).and_then(|index| keys.get(index)), keys.get(next)) else {
        return keys.get(next.saturating_sub(1)).map_or([0.0; N], |key| value(key.value));
    };
    let t = (frame - f64::from(before.frame)) / f64::from(after.frame - before.frame);
    let (start, end) = (value(before.value), value(after.value));
    core::array::from_fn(|component| start[component] + (end[component] - start[component]) * t)
}

#[cfg(test)]
mod tests {
    use alloc::vec;

    use glam::IVec3;

    use super::*;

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
        // The child moves from x 0 to 20 over frames 0-10, with its +z axis turned to +x.
        let action = Action {
            frame_count: 10,
            segments: vec![
                Segment::Identity,
                Segment::Keyed(Channels {
                    translation: vec![
                        Key {
                            frame: 0,
                            value: IVec3::new(0, 0, 0),
                        },
                        Key {
                            frame: 10,
                            value: IVec3::new(20, 0, 0),
                        },
                    ],
                    rotation: vec![Key {
                        frame: 0,
                        value: IVec3::new(4096, 0, 0),
                    }],
                    roll: Vec::new(),
                }),
            ],
        };
        let point = DVec3::new(0.0, 0.0, 10.0);

        let halfway = pose(&bones, Some(&action), Frame(5 << 16 | 1 << 15));
        assert_eq!(halfway[1].transform_point3(point).round(), DVec3::new(21.0, 0.0, 100.0));
        let after_last_key = pose(&bones, Some(&action), Frame::new(20));
        assert_eq!(after_last_key[1].transform_point3(point).round(), DVec3::new(30.0, 0.0, 100.0));
        let bind = pose(&bones, None, Frame(0));
        assert_eq!(bind[1].transform_point3(point).round(), DVec3::new(0.0, 0.0, 110.0));
    }
}
