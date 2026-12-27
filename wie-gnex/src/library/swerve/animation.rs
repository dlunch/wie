use alloc::{collections::BTreeMap, vec, vec::Vec};

use glam::{Quat, Vec3, Vec4};
use wie_m3g_core::animation::AnimationProperty;

use super::scene::{Handle, Kind, Object, Scene};

impl Scene {
    /// Animates everything reachable from `root` and returns how long the result stays valid.
    pub fn animate(&mut self, root: Handle, world_time: i32) -> i32 {
        let mut validity = i32::MAX;
        for handle in self.reachable(root) {
            let Some(object) = self.object(handle) else { continue };
            // Tracks that animate the same property add up by their weights.
            let mut properties = BTreeMap::<AnimationProperty, Vec<f32>>::new();
            for &track in &object.animation_tracks {
                let Some(Kind::AnimationTrack(track)) = self.kind(track) else { continue };
                let Some(Kind::AnimationController(controller)) = self.kind(track.controller) else {
                    continue;
                };
                let Some(Kind::KeyframeSequence(sequence)) = self.kind(track.sequence) else {
                    continue;
                };
                if controller.weight == 0.0 {
                    continue;
                }
                // An equal start and end means the controller is always active.
                let active =
                    controller.active_start == controller.active_end || (controller.active_start..controller.active_end).contains(&world_time);
                if !active {
                    if world_time < controller.active_start {
                        validity = validity.min(controller.active_start.saturating_sub(world_time));
                    }
                    continue;
                }
                validity = 0;
                let Some(property) = track.property else { continue };
                let sample = sequence.sample(controller.position(world_time));
                let sums = properties.entry(property).or_insert_with(|| vec![0.0; sample.len()]);
                for (sum, value) in sums.iter_mut().zip(sample) {
                    *sum += controller.weight * value;
                }
            }
            if properties.is_empty() {
                continue;
            }
            let Some(object) = self.object_mut(handle) else { continue };
            for (property, value) in properties {
                object.set_property(property, &value);
            }
        }
        validity
    }
}

impl Object {
    fn set_property(&mut self, property: AnimationProperty, value: &[f32]) {
        match property {
            AnimationProperty::Translation => {
                if let (Some(transformable), &[x, y, z]) = (&mut self.transformable, value) {
                    transformable.translation = Vec3::new(x, y, z);
                }
            }
            AnimationProperty::Orientation => {
                if let (Some(transformable), &[x, y, z, w]) = (&mut self.transformable, value) {
                    transformable.orientation = Quat::from_vec4(Vec4::new(x, y, z, w).normalize_or(Vec4::W));
                }
            }
            AnimationProperty::Scale => {
                let scale = match *value {
                    [scale] => Vec3::splat(scale),
                    [x, y, z] => Vec3::new(x, y, z),
                    _ => return,
                };
                if let Some(transformable) = &mut self.transformable {
                    transformable.scale = scale;
                }
            }
            AnimationProperty::Alpha => {
                if let (Some(node), &[alpha]) = (&mut self.node, value) {
                    node.alpha = alpha.clamp(0.0, 1.0);
                }
            }
            AnimationProperty::Pickability => {
                if let (Some(node), &[picking]) = (&mut self.node, value) {
                    node.picking = picking >= 0.5;
                }
            }
            AnimationProperty::Visibility => {
                if let (Some(node), &[rendering]) = (&mut self.node, value) {
                    node.rendering = rendering >= 0.5;
                }
            }
            AnimationProperty::MorphWeights => {
                if let Kind::Mesh(mesh) = &mut self.kind {
                    for (target, &weight) in mesh.morph_targets.iter_mut().zip(value) {
                        target.weight = weight;
                    }
                }
            }
            _ => tracing::warn!("Unsupported animation of M3G property {property:?}"),
        }
    }
}
