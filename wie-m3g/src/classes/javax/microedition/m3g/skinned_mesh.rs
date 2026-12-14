use alloc::vec::Vec;

use glam::{Mat3, Mat4, Vec3, Vec4};
use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_backend::render::vertex::Vertex;
use wie_jvm_support::WieJvmContext;

use crate::classes::javax::microedition::m3g::{Appearance, Graphics3D, Group, IndexBuffer, Mesh, Node, Transform, VertexBuffer};

// class javax.microedition.m3g.SkinnedMesh
#[java_class(name = "javax/microedition/m3g/SkinnedMesh", extends = "javax/microedition/m3g/Mesh", public)]
pub struct SkinnedMesh {
    #[field(private)]
    skeleton: ClassInstanceRef<Group>,
    #[field(private)]
    bones: ClassInstanceRef<Array<Node>>,
    #[field(private)]
    inverseBind: ClassInstanceRef<Array<f32>>,
    #[field(private)]
    ranges: ClassInstanceRef<Array<i32>>,
}

#[java_methods]
impl SkinnedMesh {
    #[method(constructor, public)]
    async fn init(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        vertices: ClassInstanceRef<VertexBuffer>,
        submesh: ClassInstanceRef<IndexBuffer>,
        appearance: ClassInstanceRef<Appearance>,
        skeleton: ClassInstanceRef<Group>,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.SkinnedMesh::<init>({this:?}, {vertices:?}, {submesh:?}, {appearance:?}, {skeleton:?})");

        let _: () = jvm
            .invoke_special(
                &this,
                "javax/microedition/m3g/Mesh",
                "<init>",
                "(Ljavax/microedition/m3g/VertexBuffer;Ljavax/microedition/m3g/IndexBuffer;Ljavax/microedition/m3g/Appearance;)V",
                (vertices, submesh, appearance),
            )
            .await?;
        Self::attach(jvm, &this, skeleton).await
    }

    #[method(constructor, public)]
    async fn init_submeshes(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        vertices: ClassInstanceRef<VertexBuffer>,
        submeshes: ClassInstanceRef<Array<IndexBuffer>>,
        appearances: ClassInstanceRef<Array<Appearance>>,
        skeleton: ClassInstanceRef<Group>,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.SkinnedMesh::<init>({this:?}, {vertices:?}, {submeshes:?}, {appearances:?}, {skeleton:?})");

        let _: () = jvm
            .invoke_special(
                &this,
                "javax/microedition/m3g/Mesh",
                "<init>",
                "(Ljavax/microedition/m3g/VertexBuffer;[Ljavax/microedition/m3g/IndexBuffer;[Ljavax/microedition/m3g/Appearance;)V",
                (vertices, submeshes, appearances),
            )
            .await?;
        Self::attach(jvm, &this, skeleton).await
    }

    async fn attach(jvm: &Jvm, this: &ClassInstanceRef<Self>, skeleton: ClassInstanceRef<Group>) -> JvmResult<()> {
        if skeleton.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "skeleton").await);
        }
        let parent: ClassInstanceRef<Node> = jvm
            .get_field(&skeleton, "javax/microedition/m3g/Node", "parent", "Ljavax/microedition/m3g/Node;")
            .await?;
        if !parent.is_null() || jvm.is_instance(&**skeleton, "javax/microedition/m3g/World") {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "skeleton root").await);
        }
        jvm.put_field(
            &skeleton,
            "javax/microedition/m3g/Node",
            "parent",
            "Ljavax/microedition/m3g/Node;",
            this.clone(),
        )
        .await?;
        jvm.put_field(
            this,
            "javax/microedition/m3g/SkinnedMesh",
            "skeleton",
            "Ljavax/microedition/m3g/Group;",
            skeleton,
        )
        .await?;
        let bones = jvm.instantiate_array("Ljavax/microedition/m3g/Node;", 0).await?;
        let bind = jvm.instantiate_array("F", 0).await?;
        let ranges = jvm.instantiate_array("I", 0).await?;
        jvm.put_field(
            this,
            "javax/microedition/m3g/SkinnedMesh",
            "bones",
            "[Ljavax/microedition/m3g/Node;",
            bones,
        )
        .await?;
        jvm.put_field(this, "javax/microedition/m3g/SkinnedMesh", "inverseBind", "[F", bind)
            .await?;
        jvm.put_field(this, "javax/microedition/m3g/SkinnedMesh", "ranges", "[I", ranges).await
    }

    #[method(public)]
    async fn get_skeleton(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<Group>> {
        tracing::debug!("javax.microedition.m3g.SkinnedMesh::getSkeleton({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/SkinnedMesh", "skeleton", "Ljavax/microedition/m3g/Group;")
            .await
    }

    async fn bone_pose(jvm: &Jvm, this: &ClassInstanceRef<Self>, bone: &ClassInstanceRef<Node>) -> JvmResult<Mat4> {
        if bone.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "bone").await);
        }
        if bone.identity() != this.identity()
            && let Some(pose) = Node::to_ancestor(jvm, bone.clone(), this.identity()).await?
        {
            return Ok(pose);
        }
        Err(jvm.exception("java/lang/IllegalArgumentException", "bone outside skeleton").await)
    }

    pub async fn bones<T: Sync>(jvm: &Jvm, this: &ClassInstanceRef<T>) -> JvmResult<Vec<ClassInstanceRef<Node>>> {
        let bones: ClassInstanceRef<Array<Node>> = jvm
            .get_field(this, "javax/microedition/m3g/SkinnedMesh", "bones", "[Ljavax/microedition/m3g/Node;")
            .await?;
        jvm.load_array(&bones, 0, jvm.array_length(&bones).await?).await
    }

    #[method(public)]
    async fn add_transform(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        bone: ClassInstanceRef<Node>,
        weight: i32,
        first: i32,
        count: i32,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.SkinnedMesh::addTransform({this:?}, {bone:?}, {weight}, {first}, {count})");

        let pose = Self::bone_pose(jvm, &this, &bone).await?;
        if count <= 0 || weight <= 0 {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "weight or vertex count").await);
        }
        if first < 0 || first.saturating_add(count) > 65535 {
            return Err(jvm.exception("java/lang/IndexOutOfBoundsException", "vertex range").await);
        }
        if pose.determinant() == 0.0 {
            return Err(jvm.exception("java/lang/ArithmeticException", "singular bone transform").await);
        }
        let mut bones = Self::bones(jvm, &this).await?;
        let index = bones.iter().position(|node| node.identity() == bone.identity()).unwrap_or(bones.len());
        if index == bones.len() {
            // First use of this bone: append it and its inverse bind matrix.
            bones.push(bone);
            let array = jvm.instantiate_array("Ljavax/microedition/m3g/Node;", bones.len()).await?;
            jvm.store_array(&array, 0, bones).await?;
            jvm.put_field(
                &this,
                "javax/microedition/m3g/SkinnedMesh",
                "bones",
                "[Ljavax/microedition/m3g/Node;",
                array,
            )
            .await?;
            let bind: ClassInstanceRef<Array<f32>> = jvm.get_field(&this, "javax/microedition/m3g/SkinnedMesh", "inverseBind", "[F").await?;
            let mut values: Vec<f32> = jvm.load_array(&bind, 0, index * 16).await?;
            values.extend(pose.inverse().to_cols_array());
            let array = jvm.instantiate_array("F", values.len()).await?;
            jvm.store_array(&array, 0, values).await?;
            jvm.put_field(&this, "javax/microedition/m3g/SkinnedMesh", "inverseBind", "[F", array)
                .await?;
        }
        let ranges: ClassInstanceRef<Array<i32>> = jvm.get_field(&this, "javax/microedition/m3g/SkinnedMesh", "ranges", "[I").await?;
        let mut values: Vec<i32> = jvm.load_array(&ranges, 0, jvm.array_length(&ranges).await?).await?;
        values.extend([index as i32, first, count, weight]);
        let array = jvm.instantiate_array("I", values.len()).await?;
        jvm.store_array(&array, 0, values).await?;
        jvm.put_field(&this, "javax/microedition/m3g/SkinnedMesh", "ranges", "[I", array).await
    }

    #[method(public)]
    async fn get_bone_transform(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        bone: ClassInstanceRef<Node>,
        transform: ClassInstanceRef<Transform>,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.SkinnedMesh::getBoneTransform({this:?}, {bone:?}, {transform:?})");

        if transform.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "transform").await);
        }
        // Only the bone checks are needed, not the pose.
        Self::bone_pose(jvm, &this, &bone).await?;
        let bones = Self::bones(jvm, &this).await?;
        if let Some(index) = bones.iter().position(|node| node.identity() == bone.identity()) {
            let bind: ClassInstanceRef<Array<f32>> = jvm.get_field(&this, "javax/microedition/m3g/SkinnedMesh", "inverseBind", "[F").await?;
            let values: Vec<f32> = jvm.load_array(&bind, index * 16, 16).await?;
            let matrix: ClassInstanceRef<Array<f32>> = jvm.get_field(&transform, "javax/microedition/m3g/Transform", "matrix", "[F").await?;
            // inverseBind is column-major; Transform.matrix is row-major.
            jvm.store_array(&matrix, 0, Mat4::from_cols_slice(&values).to_rows_array()).await?;
        }
        Ok(())
    }

    #[method(public)]
    async fn get_bone_vertices(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        bone: ClassInstanceRef<Node>,
        indices: ClassInstanceRef<Array<i32>>,
        weights: ClassInstanceRef<Array<f32>>,
    ) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.SkinnedMesh::getBoneVertices({this:?}, {bone:?}, {indices:?}, {weights:?})");

        // Only the bone checks are needed, not the pose.
        Self::bone_pose(jvm, &this, &bone).await?;
        let bones = Self::bones(jvm, &this).await?;
        let Some(index) = bones.iter().position(|node| node.identity() == bone.identity()) else {
            return Ok(0);
        };
        let mut ids = Vec::new();
        let mut factors = Vec::new();
        for (vertex, influences) in Self::influences(jvm, &this).await?.into_iter().enumerate() {
            if let Some((_, factor)) = influences.iter().find(|(i, _)| *i == index) {
                ids.push(vertex as i32);
                factors.push(*factor);
            }
        }
        let count = ids.len();
        if !indices.is_null() && !weights.is_null() {
            if jvm.array_length(&indices).await? < count || jvm.array_length(&weights).await? < count {
                return Err(jvm.exception("java/lang/IllegalArgumentException", "bone vertex arrays").await);
            }
            jvm.store_array(&indices, 0, ids).await?;
            jvm.store_array(&weights, 0, factors).await?;
        }
        Ok(count as i32)
    }

    async fn influences<T: Sync>(jvm: &Jvm, this: &ClassInstanceRef<T>) -> JvmResult<Vec<Vec<(usize, f32)>>> {
        let ranges: ClassInstanceRef<Array<i32>> = jvm.get_field(this, "javax/microedition/m3g/SkinnedMesh", "ranges", "[I").await?;
        let data: Vec<i32> = jvm.load_array(&ranges, 0, jvm.array_length(&ranges).await?).await?;
        let mut vertices: Vec<Vec<(usize, i64)>> = Vec::new();
        for &[index, first, count, weight] in data.as_chunks::<4>().0 {
            let end = (first + count) as usize;
            if end > vertices.len() {
                vertices.resize_with(end, Vec::new);
            }
            for vertex in &mut vertices[first as usize..end] {
                if let Some((_, total)) = vertex.iter_mut().find(|(bone, _)| *bone == index as usize) {
                    *total += i64::from(weight);
                } else {
                    vertex.push((index as usize, i64::from(weight)));
                }
            }
        }
        Ok(vertices
            .into_iter()
            .map(|mut vertex| {
                // Stable sorting breaks equal weights in order of attachment.
                vertex.sort_by_key(|&(_, weight)| -weight);
                vertex.truncate(Graphics3D::MAX_TRANSFORMS_PER_VERTEX);
                let total = vertex.iter().map(|(_, weight)| *weight).sum::<i64>() as f32;
                vertex.into_iter().map(|(index, weight)| (index, weight as f32 / total)).collect()
            })
            .collect())
    }

    pub async fn skin(jvm: &Jvm, mesh: &ClassInstanceRef<Mesh>, vertices: &mut [Vertex]) -> JvmResult<()> {
        let influences = Self::influences(jvm, mesh).await?;
        if influences.len() > vertices.len() {
            return Err(jvm.exception("java/lang/IllegalStateException", "bone outside vertex buffer").await);
        }
        let bones = Self::bones(jvm, mesh).await?;
        let bind: ClassInstanceRef<Array<f32>> = jvm.get_field(mesh, "javax/microedition/m3g/SkinnedMesh", "inverseBind", "[F").await?;
        let values: Vec<f32> = jvm.load_array(&bind, 0, bones.len() * 16).await?;
        let mut palette = Vec::with_capacity(bones.len());
        for (bone, inverse_bind) in bones.into_iter().zip(values.as_chunks::<16>().0) {
            let Some(pose) = Node::to_ancestor(jvm, bone, mesh.identity()).await? else {
                return Err(jvm.exception("java/lang/IllegalStateException", "detached bone").await);
            };
            let position = pose * Mat4::from_cols_array(inverse_bind);
            let linear = Mat3::from_mat4(position);
            let normal = if linear.determinant() == 0.0 {
                Mat3::ZERO
            } else {
                linear.inverse().transpose()
            };
            palette.push((position, normal));
        }
        for (vertex, bones) in vertices.iter_mut().zip(influences) {
            if bones.is_empty() {
                continue;
            }
            let mut position = Vec4::ZERO;
            let mut normal = Vec3::ZERO;
            for (bone, weight) in bones {
                let (position_matrix, normal_matrix) = palette[bone];
                position += (position_matrix * vertex.position) * weight;
                normal += (normal_matrix * vertex.normal) * weight;
            }
            vertex.position = position;
            vertex.normal = normal;
        }
        Ok(())
    }
}
