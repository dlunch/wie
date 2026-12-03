use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

use crate::classes::com::siemens::mp::color_game::Layer;

// Siemens layers are MIDP layers, so the MIDP LayerManager keeps and paints them; only the Siemens signatures are added here.
// class com.siemens.mp.color_game.LayerManager
#[java_class(
    name = "com/siemens/mp/color_game/LayerManager",
    extends = "javax/microedition/lcdui/game/LayerManager",
    public
)]
pub struct LayerManager;

#[java_methods]
impl LayerManager {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.color_game.LayerManager::<init>({this:?})");

        jvm.invoke_special(&this, "javax/microedition/lcdui/game/LayerManager", "<init>", "()V", ())
            .await
    }

    #[method(public)]
    async fn append(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, layer: ClassInstanceRef<Layer>) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.color_game.LayerManager::append({this:?}, {layer:?})");

        jvm.invoke_special(
            &this,
            "javax/microedition/lcdui/game/LayerManager",
            "append",
            "(Ljavax/microedition/lcdui/game/Layer;)V",
            (layer,),
        )
        .await
    }

    #[method(public)]
    async fn insert(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, layer: ClassInstanceRef<Layer>, index: i32) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.color_game.LayerManager::insert({this:?}, {layer:?}, {index})");

        jvm.invoke_special(
            &this,
            "javax/microedition/lcdui/game/LayerManager",
            "insert",
            "(Ljavax/microedition/lcdui/game/Layer;I)V",
            (layer, index),
        )
        .await
    }

    #[method(public)]
    async fn get_layer_at(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, index: i32) -> JvmResult<ClassInstanceRef<Layer>> {
        tracing::debug!("com.siemens.mp.color_game.LayerManager::getLayerAt({this:?}, {index})");

        jvm.invoke_special(
            &this,
            "javax/microedition/lcdui/game/LayerManager",
            "getLayerAt",
            "(I)Ljavax/microedition/lcdui/game/Layer;",
            (index,),
        )
        .await
    }

    #[method(public)]
    async fn remove(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, layer: ClassInstanceRef<Layer>) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.color_game.LayerManager::remove({this:?}, {layer:?})");

        jvm.invoke_special(
            &this,
            "javax/microedition/lcdui/game/LayerManager",
            "remove",
            "(Ljavax/microedition/lcdui/game/Layer;)V",
            (layer,),
        )
        .await
    }
}
