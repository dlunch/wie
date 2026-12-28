use alloc::vec::Vec;

use glam::{Vec2, Vec3};
use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;
use wie_m3g_core::geometry::{Ray, ViewPick};

use crate::classes::javax::microedition::m3g::{Camera, Graphics3D, Node, RayIntersection, SkinnedMesh};

// class javax.microedition.m3g.Group
#[java_class(name = "javax/microedition/m3g/Group", extends = "javax/microedition/m3g/Node", public)]
pub struct Group {
    #[field(private)]
    children: ClassInstanceRef<Array<Node>>,
}

#[java_methods]
impl Group {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Group::<init>({this:?})");

        let _: () = jvm.invoke_special(&this, "javax/microedition/m3g/Node", "<init>", "()V", ()).await?;
        let children = jvm.instantiate_array("Ljavax/microedition/m3g/Node;", 0).await?;
        jvm.put_field(
            &this,
            "javax/microedition/m3g/Group",
            "children",
            "[Ljavax/microedition/m3g/Node;",
            children,
        )
        .await
    }

    #[method(public)]
    async fn get_child_count(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.Group::getChildCount({this:?})");

        let array: ClassInstanceRef<Array<Node>> = jvm
            .get_field(&this, "javax/microedition/m3g/Group", "children", "[Ljavax/microedition/m3g/Node;")
            .await?;
        Ok(jvm.array_length(&array).await? as i32)
    }

    #[method(public)]
    async fn get_child(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, index: i32) -> JvmResult<ClassInstanceRef<Node>> {
        tracing::debug!("javax.microedition.m3g.Group::getChild({this:?}, {index})");

        let array: ClassInstanceRef<Array<Node>> = jvm
            .get_field(&this, "javax/microedition/m3g/Group", "children", "[Ljavax/microedition/m3g/Node;")
            .await?;
        if index as usize >= jvm.array_length(&array).await? {
            return Err(jvm.exception("java/lang/IndexOutOfBoundsException", "child").await);
        }
        let mut child = jvm.load_array(&array, index as usize, 1).await?;
        Ok(child.remove(0))
    }

    #[method(public)]
    async fn add_child(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, child: ClassInstanceRef<Node>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Group::addChild({this:?}, {child:?})");

        if child.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "child").await);
        }
        let parent: ClassInstanceRef<Node> = jvm
            .get_field(&child, "javax/microedition/m3g/Node", "parent", "Ljavax/microedition/m3g/Node;")
            .await?;
        if !parent.is_null() && this.identity() == parent.identity() {
            return Ok(());
        }
        if !parent.is_null() || jvm.is_instance(&**child, "javax/microedition/m3g/World") {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "invalid child").await);
        }
        let mut ancestor = ClassInstanceRef::<Node>::from(this.instance.clone());
        while !ancestor.is_null() {
            if ancestor.identity() == child.identity() {
                return Err(jvm.exception("java/lang/IllegalArgumentException", "cycle").await);
            }
            ancestor = jvm
                .get_field(&ancestor, "javax/microedition/m3g/Node", "parent", "Ljavax/microedition/m3g/Node;")
                .await?;
        }
        let mut children = Self::children(jvm, &this).await?;
        children.push(child.clone());
        Self::set_children(jvm, &this, children).await?;
        jvm.put_field(&child, "javax/microedition/m3g/Node", "parent", "Ljavax/microedition/m3g/Node;", this)
            .await
    }

    #[method(public)]
    async fn remove_child(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, child: ClassInstanceRef<Node>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Group::removeChild({this:?}, {child:?})");

        if child.is_null() {
            return Ok(());
        }
        let mut children = Self::children(jvm, &this).await?;
        let Some(index) = children.iter().position(|node| node.identity() == child.identity()) else {
            return Ok(());
        };
        let mut ancestor = ClassInstanceRef::<Node>::from(this.instance.clone());
        while !ancestor.is_null() {
            if jvm.is_instance(&**ancestor, "javax/microedition/m3g/SkinnedMesh") {
                for bone in SkinnedMesh::bones(jvm, &ancestor).await? {
                    if Node::to_ancestor(jvm, bone, child.identity()).await?.is_some() {
                        return Err(jvm.exception("java/lang/IllegalArgumentException", "cannot detach a bone").await);
                    }
                }
            }
            ancestor = jvm
                .get_field(&ancestor, "javax/microedition/m3g/Node", "parent", "Ljavax/microedition/m3g/Node;")
                .await?;
        }
        children.remove(index);
        Self::set_children(jvm, &this, children).await?;
        jvm.put_field(
            &child,
            "javax/microedition/m3g/Node",
            "parent",
            "Ljavax/microedition/m3g/Node;",
            ClassInstanceRef::<Node>::new(None),
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    #[method(public)]
    async fn pick(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        scope: i32,
        ox: f32,
        oy: f32,
        oz: f32,
        dx: f32,
        dy: f32,
        dz: f32,
        ri: ClassInstanceRef<RayIntersection>,
    ) -> JvmResult<bool> {
        tracing::debug!("javax.microedition.m3g.Group::pick({this:?}, {scope}, {ox}, {oy}, {oz}, {dx}, {dy}, {dz}, {ri:?})");

        let direction = Vec3::new(dx, dy, dz);
        if direction == Vec3::ZERO {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "zero direction").await);
        }
        let ray = Ray {
            origin: Vec3::new(ox, oy, oz),
            direction,
        };
        Graphics3D::pick(jvm, ClassInstanceRef::from(this.instance), scope, ray, None, ri).await
    }

    #[allow(clippy::too_many_arguments)]
    #[method(public, name = "pick")]
    async fn pick_camera(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        scope: i32,
        x: f32,
        y: f32,
        camera: ClassInstanceRef<Camera>,
        ri: ClassInstanceRef<RayIntersection>,
    ) -> JvmResult<bool> {
        tracing::debug!("javax.microedition.m3g.Group::pick({this:?}, {scope}, {x}, {y}, {camera:?}, {ri:?})");

        if camera.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "camera").await);
        }
        let root = ClassInstanceRef::<Node>::from(this.instance);
        let Some(pose) = Node::transform_to(jvm, ClassInstanceRef::from(camera.instance.clone()), root.clone()).await? else {
            return Err(jvm.exception("java/lang/IllegalStateException", "camera outside scene").await);
        };
        let Some(projection) = Camera::projection(jvm, &camera).await?.filter(|matrix| matrix.determinant() != 0.0) else {
            return Err(jvm.exception("java/lang/ArithmeticException", "singular projection").await);
        };
        if pose.determinant() == 0.0 {
            return Err(jvm.exception("java/lang/ArithmeticException", "singular camera transform").await);
        }
        let point = Vec2::new(2.0 * x - 1.0, 1.0 - 2.0 * y);
        let unproject = pose * projection.inverse();
        let origin = unproject.project_point3(point.extend(-1.0));
        let direction = unproject.project_point3(point.extend(1.0)) - origin;
        let view = ViewPick {
            point,
            view: pose.inverse(),
            projection,
            unproject,
        };
        Graphics3D::pick(jvm, root, scope, Ray { origin, direction }, Some(view), ri).await
    }

    pub async fn children(jvm: &Jvm, group: &ClassInstanceRef<Group>) -> JvmResult<Vec<ClassInstanceRef<Node>>> {
        let array: ClassInstanceRef<Array<Node>> = jvm
            .get_field(group, "javax/microedition/m3g/Group", "children", "[Ljavax/microedition/m3g/Node;")
            .await?;
        jvm.load_array(&array, 0, jvm.array_length(&array).await?).await
    }

    async fn set_children(jvm: &Jvm, group: &ClassInstanceRef<Group>, children: Vec<ClassInstanceRef<Node>>) -> JvmResult<()> {
        let array = jvm.instantiate_array("Ljavax/microedition/m3g/Node;", children.len()).await?;
        jvm.store_array(&array, 0, children).await?;
        jvm.put_field(group, "javax/microedition/m3g/Group", "children", "[Ljavax/microedition/m3g/Node;", array)
            .await
    }
}
