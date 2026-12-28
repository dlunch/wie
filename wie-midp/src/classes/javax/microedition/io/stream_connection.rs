use jvm_class_proto::{java_class, java_methods};

// interface javax.microedition.io.StreamConnection
#[java_class(
    name = "javax/microedition/io/StreamConnection",
    implements("javax/microedition/io/InputConnection", "javax/microedition/io/OutputConnection"),
    public,
    interface,
    abstract
)]
pub struct StreamConnection;

#[java_methods]
impl StreamConnection {}
