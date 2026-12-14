#![no_std]
extern crate alloc;

mod animation;
pub mod classes;
mod geometry;
mod m3g_reader;

use wie_jvm_support::WieJavaClassProto;

pub fn get_protos() -> [WieJavaClassProto; 32] {
    [
        classes::javax::microedition::m3g::AnimationController::as_proto(),
        classes::javax::microedition::m3g::AnimationTrack::as_proto(),
        classes::javax::microedition::m3g::Appearance::as_proto(),
        classes::javax::microedition::m3g::Background::as_proto(),
        classes::javax::microedition::m3g::Camera::as_proto(),
        classes::javax::microedition::m3g::CompositingMode::as_proto(),
        classes::javax::microedition::m3g::Fog::as_proto(),
        classes::javax::microedition::m3g::Graphics3D::as_proto(),
        classes::javax::microedition::m3g::Group::as_proto(),
        classes::javax::microedition::m3g::Image2D::as_proto(),
        classes::javax::microedition::m3g::IndexBuffer::as_proto(),
        classes::javax::microedition::m3g::KeyframeSequence::as_proto(),
        classes::javax::microedition::m3g::Light::as_proto(),
        classes::javax::microedition::m3g::Loader::as_proto(),
        classes::javax::microedition::m3g::Material::as_proto(),
        classes::javax::microedition::m3g::Mesh::as_proto(),
        classes::javax::microedition::m3g::MorphingMesh::as_proto(),
        classes::javax::microedition::m3g::Node::as_proto(),
        classes::javax::microedition::m3g::Object3D::as_proto(),
        classes::javax::microedition::m3g::PolygonMode::as_proto(),
        classes::javax::microedition::m3g::RayIntersection::as_proto(),
        classes::javax::microedition::m3g::SkinnedMesh::as_proto(),
        classes::javax::microedition::m3g::Sprite3D::as_proto(),
        classes::javax::microedition::m3g::Texture2D::as_proto(),
        classes::javax::microedition::m3g::Transform::as_proto(),
        classes::javax::microedition::m3g::Transformable::as_proto(),
        classes::javax::microedition::m3g::TriangleStripArray::as_proto(),
        classes::javax::microedition::m3g::VertexArray::as_proto(),
        classes::javax::microedition::m3g::VertexBuffer::as_proto(),
        classes::javax::microedition::m3g::World::as_proto(),
        classes::net::wie::M3GDecoder::as_proto(),
        classes::net::wie::M3GObjectDecoder::as_proto(),
    ]
}
