use alloc::{collections::BTreeMap, vec, vec::Vec};

use glam::{Mat4, Quat, Vec3};
use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use libm::atan2f;

use wie_jvm_support::WieJvmContext;
use wie_m3g_core::alignment::AlignmentTarget;

use crate::classes::javax::microedition::m3g::{Object3D, Transform, Transformable};

// abstract class javax.microedition.m3g.Node
#[java_class(name = "javax/microedition/m3g/Node", extends = "javax/microedition/m3g/Transformable", public, abstract)]
pub struct Node {
    #[field(public, static, final)]
    NONE: i32,
    #[field(public, static, final)]
    ORIGIN: i32,
    #[field(public, static, final)]
    X_AXIS: i32,
    #[field(public, static, final)]
    Y_AXIS: i32,
    #[field(public, static, final)]
    Z_AXIS: i32,
    #[field(private)]
    parent: ClassInstanceRef<Node>,
    #[field(private)]
    rendering: bool,
    #[field(private)]
    alpha: f32,
    #[field(private)]
    scope: i32,
    #[field(private)]
    picking: bool,
    #[field(private)]
    zTarget: i32,
    #[field(private)]
    yTarget: i32,
    #[field(private)]
    zRef: ClassInstanceRef<Node>,
    #[field(private)]
    yRef: ClassInstanceRef<Node>,
}

#[java_methods]
impl Node {
    const NONE: i32 = AlignmentTarget::None as i32;
    const ORIGIN: i32 = AlignmentTarget::Origin as i32;
    const X_AXIS: i32 = AlignmentTarget::XAxis as i32;
    const Y_AXIS: i32 = AlignmentTarget::YAxis as i32;
    const Z_AXIS: i32 = AlignmentTarget::ZAxis as i32;
    #[method(static_initializer)]
    async fn cl_init(jvm: &Jvm, _: &mut WieJvmContext) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Node::<clinit>()");

        jvm.put_static_field("javax/microedition/m3g/Node", "NONE", "I", Self::NONE).await?;
        jvm.put_static_field("javax/microedition/m3g/Node", "ORIGIN", "I", Self::ORIGIN).await?;
        jvm.put_static_field("javax/microedition/m3g/Node", "X_AXIS", "I", Self::X_AXIS).await?;
        jvm.put_static_field("javax/microedition/m3g/Node", "Y_AXIS", "I", Self::Y_AXIS).await?;
        jvm.put_static_field("javax/microedition/m3g/Node", "Z_AXIS", "I", Self::Z_AXIS).await?;
        Ok(())
    }

    #[method(constructor)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Node::<init>({this:?})");

        let _: () = jvm
            .invoke_special(&this, "javax/microedition/m3g/Transformable", "<init>", "()V", ())
            .await?;
        jvm.put_field(&this, "javax/microedition/m3g/Node", "picking", "Z", true).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Node", "zTarget", "I", Self::NONE).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Node", "yTarget", "I", Self::NONE).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Node", "rendering", "Z", true).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Node", "alpha", "F", 1.0f32).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Node", "scope", "I", -1).await
    }

    #[method(public)]
    async fn get_parent(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<Node>> {
        tracing::debug!("javax.microedition.m3g.Node::getParent({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Node", "parent", "Ljavax/microedition/m3g/Node;")
            .await
    }

    #[method(public)]
    async fn get_transform_to(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        target: ClassInstanceRef<Node>,
        transform: ClassInstanceRef<Transform>,
    ) -> JvmResult<bool> {
        tracing::debug!("javax.microedition.m3g.Node::getTransformTo({this:?}, {target:?}, {transform:?})");

        if target.is_null() || transform.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "target or transform").await);
        }
        let Some(matrix) = Self::transform_to(jvm, this, target).await? else {
            return Ok(false);
        };
        let array: ClassInstanceRef<Array<f32>> = jvm.get_field(&transform, "javax/microedition/m3g/Transform", "matrix", "[F").await?;
        jvm.store_array(&array, 0, matrix.to_rows_array()).await?;
        Ok(true)
    }

    pub async fn transform_to(jvm: &Jvm, this: ClassInstanceRef<Node>, target: ClassInstanceRef<Node>) -> JvmResult<Option<Mat4>> {
        // Only the target branch below the common ancestor needs to be invertible.
        let mut to_ancestor = BTreeMap::new();
        let mut node = this;
        let mut this_to_node = Mat4::IDENTITY;
        while !node.is_null() {
            to_ancestor.insert(node.identity(), this_to_node);
            this_to_node = Transformable::composite(jvm, &node).await? * this_to_node;
            node = jvm
                .get_field(&node, "javax/microedition/m3g/Node", "parent", "Ljavax/microedition/m3g/Node;")
                .await?;
        }
        let mut node = target;
        let mut target_to_node = Mat4::IDENTITY;
        while !node.is_null() {
            if let Some(this_to_common) = to_ancestor.get(&node.identity()) {
                if target_to_node.determinant() == 0.0 {
                    return Err(jvm.exception("java/lang/ArithmeticException", "singular target transform").await);
                }
                return Ok(Some(target_to_node.inverse() * *this_to_common));
            }
            target_to_node = Transformable::composite(jvm, &node).await? * target_to_node;
            node = jvm
                .get_field(&node, "javax/microedition/m3g/Node", "parent", "Ljavax/microedition/m3g/Node;")
                .await?;
        }
        Ok(None)
    }

    pub async fn to_ancestor(jvm: &Jvm, mut node: ClassInstanceRef<Node>, ancestor: usize) -> JvmResult<Option<Mat4>> {
        let mut transform = Mat4::IDENTITY;
        while !node.is_null() {
            if node.identity() == ancestor {
                return Ok(Some(transform));
            }
            transform = Transformable::composite(jvm, &node).await? * transform;
            node = jvm
                .get_field(&node, "javax/microedition/m3g/Node", "parent", "Ljavax/microedition/m3g/Node;")
                .await?;
        }
        Ok(None)
    }

    #[method(public)]
    async fn is_rendering_enabled(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<bool> {
        tracing::debug!("javax.microedition.m3g.Node::isRenderingEnabled({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Node", "rendering", "Z").await
    }

    #[method(public)]
    async fn get_scope(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.Node::getScope({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Node", "scope", "I").await
    }

    #[method(public)]
    async fn set_rendering_enable(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, enable: bool) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Node::setRenderingEnable({this:?}, {enable})");

        jvm.put_field(&this, "javax/microedition/m3g/Node", "rendering", "Z", enable).await
    }

    #[method(public)]
    async fn set_alpha_factor(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, alpha: f32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Node::setAlphaFactor({this:?}, {alpha})");

        if !(0.0..=1.0).contains(&alpha) {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "alpha factor").await);
        }
        jvm.put_field(&this, "javax/microedition/m3g/Node", "alpha", "F", alpha).await
    }

    #[method(public)]
    async fn set_scope(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, scope: i32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Node::setScope({this:?}, {scope})");

        jvm.put_field(&this, "javax/microedition/m3g/Node", "scope", "I", scope).await
    }

    #[method(public)]
    async fn set_picking_enable(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, value: bool) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Node::setPickingEnable({this:?}, {value})");

        jvm.put_field(&this, "javax/microedition/m3g/Node", "picking", "Z", value).await
    }

    #[method(public)]
    async fn is_picking_enabled(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<bool> {
        tracing::debug!("javax.microedition.m3g.Node::isPickingEnabled({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Node", "picking", "Z").await
    }

    #[method(public)]
    async fn set_alignment(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        z_ref: ClassInstanceRef<Node>,
        z_target: i32,
        y_ref: ClassInstanceRef<Node>,
        y_target: i32,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Node::setAlignment({this:?}, {z_ref:?}, {z_target}, {y_ref:?}, {y_target})");

        let z = z_ref.instance.as_ref().map(|node| node.identity());
        let y = y_ref.instance.as_ref().map(|node| node.identity());
        if AlignmentTarget::try_from(z_target).is_err()
            || AlignmentTarget::try_from(y_target).is_err()
            || z == Some(this.identity())
            || y == Some(this.identity())
            || (z == y && z_target == y_target && z_target != Self::NONE)
        {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "alignment").await);
        }
        jvm.put_field(&this, "javax/microedition/m3g/Node", "zTarget", "I", z_target).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Node", "yTarget", "I", y_target).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Node", "zRef", "Ljavax/microedition/m3g/Node;", z_ref)
            .await?;
        jvm.put_field(&this, "javax/microedition/m3g/Node", "yRef", "Ljavax/microedition/m3g/Node;", y_ref)
            .await
    }

    #[method(public)]
    async fn get_alpha_factor(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<f32> {
        tracing::debug!("javax.microedition.m3g.Node::getAlphaFactor({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Node", "alpha", "F").await
    }

    #[method(public)]
    async fn get_alignment_target(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, axis: i32) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.Node::getAlignmentTarget({this:?}, {axis})");

        let field = match axis {
            Self::Y_AXIS => "yTarget",
            Self::Z_AXIS => "zTarget",
            _ => return Err(jvm.exception("java/lang/IllegalArgumentException", "alignment axis").await),
        };
        jvm.get_field(&this, "javax/microedition/m3g/Node", field, "I").await
    }

    #[method(public)]
    async fn get_alignment_reference(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, axis: i32) -> JvmResult<ClassInstanceRef<Node>> {
        tracing::debug!("javax.microedition.m3g.Node::getAlignmentReference({this:?}, {axis})");

        let field = match axis {
            Self::Y_AXIS => "yRef",
            Self::Z_AXIS => "zRef",
            _ => return Err(jvm.exception("java/lang/IllegalArgumentException", "alignment axis").await),
        };
        jvm.get_field(&this, "javax/microedition/m3g/Node", field, "Ljavax/microedition/m3g/Node;")
            .await
    }

    #[method(public, final)]
    async fn align(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, reference: ClassInstanceRef<Node>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Node::align({this:?}, {reference:?})");

        let reference = if reference.is_null() {
            this.clone()
        } else {
            let mut root = this.clone();
            loop {
                let parent: ClassInstanceRef<Node> = jvm
                    .get_field(&root, "javax/microedition/m3g/Node", "parent", "Ljavax/microedition/m3g/Node;")
                    .await?;
                if parent.is_null() {
                    break;
                }
                root = parent;
            }
            if Self::to_ancestor(jvm, reference.clone(), root.identity()).await?.is_none() {
                return Err(jvm.exception("java/lang/IllegalArgumentException", "disconnected reference").await);
            }
            reference
        };
        let mut stack = vec![this];
        while let Some(node) = stack.pop() {
            Self::push_children(jvm, &node, &mut stack).await?;
            Self::align_node(jvm, &node, &reference).await?;
        }
        Ok(())
    }

    async fn align_node(jvm: &Jvm, node: &ClassInstanceRef<Node>, reference: &ClassInstanceRef<Node>) -> JvmResult<()> {
        let z_target: i32 = jvm.get_field(node, "javax/microedition/m3g/Node", "zTarget", "I").await?;
        let y_target: i32 = jvm.get_field(node, "javax/microedition/m3g/Node", "yTarget", "I").await?;
        let z_target = AlignmentTarget::try_from(z_target).unwrap_or(AlignmentTarget::None);
        let y_target = AlignmentTarget::try_from(y_target).unwrap_or(AlignmentTarget::None);
        if z_target == AlignmentTarget::None && y_target == AlignmentTarget::None {
            return Ok(());
        }
        let parent: ClassInstanceRef<Node> = jvm
            .get_field(node, "javax/microedition/m3g/Node", "parent", "Ljavax/microedition/m3g/Node;")
            .await?;
        let mut rotation = Quat::IDENTITY;
        for (target, reference_field, axis) in [(z_target, "zRef", Vec3::Z), (y_target, "yRef", Vec3::Y)] {
            if target == AlignmentTarget::None {
                continue;
            }
            let own_reference: ClassInstanceRef<Node> = jvm
                .get_field(node, "javax/microedition/m3g/Node", reference_field, "Ljavax/microedition/m3g/Node;")
                .await?;
            let source = if own_reference.is_null() { reference } else { &own_reference };
            if Self::to_ancestor(jvm, source.clone(), node.identity()).await?.is_some() {
                return Err(jvm.exception("java/lang/IllegalStateException", "alignment to self or descendant").await);
            }
            let Some(matrix) = Self::transform_to(jvm, source.clone(), parent.clone()).await? else {
                return Err(jvm.exception("java/lang/IllegalStateException", "disconnected alignment").await);
            };
            // The aligned frame starts at T, independent of the previous R, scale and general transform.
            let direction = match target {
                AlignmentTarget::Origin => {
                    let translation: ClassInstanceRef<Array<f32>> =
                        jvm.get_field(node, "javax/microedition/m3g/Transformable", "translation", "[F").await?;
                    let mut origin = matrix.w_axis.truncate();
                    if !translation.is_null() {
                        let xyz: Vec<f32> = jvm.load_array(&translation, 0, 3).await?;
                        origin -= Vec3::from_slice(&xyz);
                    }
                    origin
                }
                AlignmentTarget::XAxis => matrix.x_axis.truncate(),
                AlignmentTarget::YAxis => matrix.y_axis.truncate(),
                _ => matrix.z_axis.truncate(),
            };
            let Some(direction) = direction.try_normalize() else {
                return Err(jvm.exception("java/lang/ArithmeticException", "zero alignment direction").await);
            };
            // Z is aligned first; a Y alignment after it may only rotate about the new Z axis.
            let twist_about_z = axis == Vec3::Y && z_target != AlignmentTarget::None;
            if twist_about_z {
                let local = rotation.inverse() * direction;
                rotation *= Quat::from_rotation_z(atan2f(-local.x, local.y));
            } else {
                rotation = Quat::from_rotation_arc(axis, direction);
            }
        }
        let orientation = jvm.instantiate_array("F", 4).await?;
        jvm.store_array(&orientation, 0, rotation.to_array()).await?;
        jvm.put_field(node, "javax/microedition/m3g/Transformable", "orientation", "[F", orientation)
            .await
    }

    // The skeleton group of a SkinnedMesh counts as its child.
    pub async fn push_children<T: Sync>(jvm: &Jvm, node: &ClassInstanceRef<T>, stack: &mut Vec<ClassInstanceRef<T>>) -> JvmResult<()> {
        if jvm.is_instance(&***node, "javax/microedition/m3g/Group") {
            let array: ClassInstanceRef<Array<Object3D>> = jvm
                .get_field(node, "javax/microedition/m3g/Group", "children", "[Ljavax/microedition/m3g/Node;")
                .await?;
            let items: Vec<ClassInstanceRef<T>> = jvm.load_array(&array, 0, jvm.array_length(&array).await?).await?;
            stack.extend(items);
        }
        if jvm.is_instance(&***node, "javax/microedition/m3g/SkinnedMesh") {
            stack.push(
                jvm.get_field(node, "javax/microedition/m3g/SkinnedMesh", "skeleton", "Ljavax/microedition/m3g/Group;")
                    .await?,
            );
        }
        Ok(())
    }
}
