use jvm_class_proto::{java_class, java_methods};

// interface javax.bluetooth.DiscoveryListener
#[java_class(name = "javax/bluetooth/DiscoveryListener", public, interface, abstract)]
pub struct DiscoveryListener;

#[java_methods]
impl DiscoveryListener {}
