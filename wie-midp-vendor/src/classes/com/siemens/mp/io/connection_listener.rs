use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

// class com.siemens.mp.io.ConnectionListener
#[java_class(name = "com/siemens/mp/io/ConnectionListener", public, interface, abstract)]
pub struct ConnectionListener;

#[java_methods]
impl ConnectionListener {
    #[method(public)]
    async fn receive_data(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, data: ClassInstanceRef<Array<i8>>) -> JvmResult<()>;
}
