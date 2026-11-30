use alloc::{
    borrow::Cow,
    string::{String, ToString},
    sync::Arc,
};

use classfile::FieldInfo;
use jvm::Field;
use jvm_class_proto::JavaFieldProto;
use jvm_types::FieldAccessFlags;

#[derive(Debug)]
struct FieldInner {
    name: String,
    descriptor: String,
    access_flags: FieldAccessFlags,
}

#[derive(Clone, Debug)]
pub struct FieldImpl {
    inner: Arc<FieldInner>,
}

// A field is one declaration; slot lookups compare identity instead of names.
impl PartialEq for FieldImpl {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }
}

impl Eq for FieldImpl {}

impl FieldImpl {
    pub fn new(name: &str, descriptor: &str, access_flags: FieldAccessFlags) -> Self {
        Self {
            inner: Arc::new(FieldInner {
                name: name.to_string(),
                descriptor: descriptor.to_string(),
                access_flags,
            }),
        }
    }

    pub fn from_field_proto(proto: JavaFieldProto) -> Self {
        Self::new(&proto.name, &proto.descriptor, proto.access_flags)
    }

    pub fn from_field_info(field_info: FieldInfo) -> Self {
        Self::new(&field_info.name, &field_info.descriptor, field_info.access_flags)
    }
}

impl Field for FieldImpl {
    fn name(&self) -> Cow<'_, str> {
        (&self.inner.name).into()
    }

    fn descriptor(&self) -> Cow<'_, str> {
        (&self.inner.descriptor).into()
    }

    fn access_flags(&self) -> FieldAccessFlags {
        self.inner.access_flags
    }
}
