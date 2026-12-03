use jvm_class_proto::{java_class, java_methods};

// interface com.siemens.mp.media.Control
#[java_class(name = "com/siemens/mp/media/Control", public, interface, abstract)]
pub struct Control;

#[java_methods]
impl Control {}
