use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use rustjava_runtime::classes::java::lang::Object;

use wie_jvm_support::WieJvmContext;

// abstract class javax.microedition.m3g.Object3D
#[java_class(name = "javax/microedition/m3g/Object3D", public, abstract)]
pub struct Object3D {
    #[field(private)]
    userID: i32,
    #[field(private)]
    userObject: ClassInstanceRef<Object>,
}

#[java_methods]
impl Object3D {
    #[method(constructor)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Object3D::<init>({this:?})");

        jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await
    }

    #[method(public, final)]
    async fn animate(_jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, time: i32) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.Object3D::animate({this:?}, {time})");

        Ok(i32::MAX)
    }

    #[method(public, name = "setUserID")]
    async fn set_user_id(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, id: i32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Object3D::setUserID({this:?}, {id})");

        jvm.put_field(&this, "javax/microedition/m3g/Object3D", "userID", "I", id).await
    }

    #[method(public, name = "getUserID")]
    async fn get_user_id(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.Object3D::getUserID({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Object3D", "userID", "I").await
    }

    #[method(public)]
    async fn set_user_object(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, object: ClassInstanceRef<Object>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Object3D::setUserObject({this:?}, {object:?})");

        jvm.put_field(&this, "javax/microedition/m3g/Object3D", "userObject", "Ljava/lang/Object;", object)
            .await
    }

    #[method(public)]
    async fn get_user_object(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<Object>> {
        tracing::debug!("javax.microedition.m3g.Object3D::getUserObject({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Object3D", "userObject", "Ljava/lang/Object;")
            .await
    }
}
