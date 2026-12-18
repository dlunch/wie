use jvm::{ClassInstanceRef, Jvm, Result};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

// class javax.bluetooth.LocalDevice
#[java_class(name = "javax/bluetooth/LocalDevice", public)]
pub struct LocalDevice;

#[java_methods]
impl LocalDevice {
    #[method(public, static)]
    async fn get_local_device(jvm: &Jvm, _: &mut WieJvmContext) -> Result<ClassInstanceRef<Self>> {
        tracing::warn!("stub javax.bluetooth.LocalDevice::getLocalDevice()");

        Err(jvm
            .exception("javax/bluetooth/BluetoothStateException", "Bluetooth is not available")
            .await)
    }
}
