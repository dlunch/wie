use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

use crate::classes::org::kwis::msp::lwc::{Component, ContainerComponent};

// class com.ktf.kfc.GFormComponent
#[java_class(name = "com/ktf/kfc/GFormComponent", extends = "org/kwis/msp/lwc/FormComponent", public)]
pub struct GFormComponent;

#[java_methods]
impl GFormComponent {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GFormComponent::<init>({this:?})");
        jvm.invoke_special(&this, "org/kwis/msp/lwc/FormComponent", "<init>", "()V", ()).await
    }

    #[method(public)]
    #[allow(clippy::too_many_arguments)]
    async fn add_component(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        child: ClassInstanceRef<Component>,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
    ) -> JvmResult<i32> {
        tracing::debug!("com.ktf.kfc.GFormComponent::addComponent({this:?}, {child:?}, {x}, {y}, {w}, {h})");
        let index: i32 = jvm
            .invoke_virtual(
                &this,
                "org/kwis/msp/lwc/ContainerComponent",
                "addComponent",
                "(Lorg/kwis/msp/lwc/Component;)I",
                (child.clone(),),
            )
            .await?;
        let _: () = jvm
            .invoke_virtual(&child, "org/kwis/msp/lwc/Component", "configure", "(IIIII)V", (x, y, w, h, 3))
            .await?;
        Ok(index)
    }

    #[method(public)]
    #[allow(clippy::too_many_arguments)]
    async fn add_pos_data(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        index: i32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
    ) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GFormComponent::addPosData({this:?}, {index}, {x}, {y}, {w}, {h})");
        let child: ClassInstanceRef<Component> = jvm
            .invoke_virtual(
                &this,
                "org/kwis/msp/lwc/ContainerComponent",
                "getComponent",
                "(I)Lorg/kwis/msp/lwc/Component;",
                (index,),
            )
            .await?;
        jvm.invoke_virtual(&child, "org/kwis/msp/lwc/Component", "configure", "(IIIII)V", (x, y, w, h, 3))
            .await
    }

    #[method(public)]
    async fn layout(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GFormComponent::layout({this:?})");
        // The caller assigns absolute child bounds when adding each widget.
        Ok(())
    }

    #[method(protected)]
    async fn calc_preferred_size(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, width: i32) -> JvmResult<()> {
        tracing::debug!("com.ktf.kfc.GFormComponent::calcPreferredSize({this:?}, {width})");
        let (mut right, mut bottom) = (0, 0);
        for child in ContainerComponent::children(jvm, &this).await? {
            let x: i32 = jvm.invoke_virtual(&child, "org/kwis/msp/lwc/Component", "getX", "()I", ()).await?;
            let y: i32 = jvm.invoke_virtual(&child, "org/kwis/msp/lwc/Component", "getY", "()I", ()).await?;
            let w: i32 = jvm.invoke_virtual(&child, "org/kwis/msp/lwc/Component", "getWidth", "()I", ()).await?;
            let h: i32 = jvm.invoke_virtual(&child, "org/kwis/msp/lwc/Component", "getHeight", "()I", ()).await?;
            right = right.max(x + w);
            bottom = bottom.max(y + h);
        }
        jvm.put_field(&this, "org/kwis/msp/lwc/Component", "prefW", "I", right).await?;
        jvm.put_field(&this, "org/kwis/msp/lwc/Component", "prefH", "I", bottom).await
    }
}
