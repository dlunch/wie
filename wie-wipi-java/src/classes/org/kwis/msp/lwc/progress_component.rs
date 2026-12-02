use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::Object;

use wie_jvm_support::WieJvmContext;
use wie_midp::classes::net::wie::KeyboardEventType;

use crate::classes::{
    net::wie::WIPIKeyCode,
    org::kwis::msp::{lcdui::Graphics, lwc::ChangeListener},
};

// class org.kwis.msp.lwc.ProgressComponent
#[java_class(name = "org/kwis/msp/lwc/ProgressComponent", extends = "org/kwis/msp/lwc/Component", public)]
pub struct ProgressComponent {
    #[field(private)]
    m_bInteractive: bool,
    #[field(private)]
    m_maxValue: i32,
    #[field(private)]
    m_step: i32,
    #[field(private)]
    m_curValue: i32,
    #[field(private)]
    m_topMargin: i32,
    #[field(private)]
    m_bottomMargin: i32,
    #[field(private)]
    changeL: ClassInstanceRef<ChangeListener>,
    #[field(private)]
    changeObj: ClassInstanceRef<Object>,
    #[field(private, final)]
    DEFAULT_PROGRESS_HEIGHT: i32,
}

#[java_methods]
impl ProgressComponent {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, interactive: bool, max: i32) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.ProgressComponent::<init>({this:?}, {interactive}, {max})");
        let _: () = jvm.invoke_special(&this, "org/kwis/msp/lwc/Component", "<init>", "()V", ()).await?;
        if max <= 0 {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "Maximum must be positive").await);
        }
        jvm.put_field(&mut this, "org/kwis/msp/lwc/ProgressComponent", "m_bInteractive", "Z", interactive)
            .await?;
        if interactive {
            jvm.put_field(&mut this, "org/kwis/msp/lwc/Component", "mask", "I", 4).await?;
        }
        jvm.put_field(&mut this, "org/kwis/msp/lwc/ProgressComponent", "m_step", "I", 1).await?;
        jvm.put_field(&mut this, "org/kwis/msp/lwc/ProgressComponent", "m_maxValue", "I", max)
            .await?;
        jvm.put_field(&mut this, "org/kwis/msp/lwc/ProgressComponent", "DEFAULT_PROGRESS_HEIGHT", "I", 8)
            .await
    }

    #[method(public)]
    async fn set_step(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, step: i32) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.ProgressComponent::setStep({this:?}, {step})");
        let max: i32 = jvm.get_field(&this, "org/kwis/msp/lwc/ProgressComponent", "m_maxValue", "I").await?;
        if !(1..=max).contains(&step) {
            return Err(jvm
                .exception("java/lang/IllegalArgumentException", "Step must be between one and the maximum")
                .await);
        }
        jvm.put_field(&mut this, "org/kwis/msp/lwc/ProgressComponent", "m_step", "I", step)
            .await?;
        let value: i32 = jvm.get_field(&this, "org/kwis/msp/lwc/ProgressComponent", "m_curValue", "I").await?;
        let _: i32 = jvm
            .invoke_virtual(&this, "org/kwis/msp/lwc/ProgressComponent", "setValue", "(I)I", (value,))
            .await?;
        Ok(())
    }

    #[method(public)]
    async fn get_step(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("org.kwis.msp.lwc.ProgressComponent::getStep({this:?})");
        jvm.get_field(&this, "org/kwis/msp/lwc/ProgressComponent", "m_step", "I").await
    }

    #[method(public)]
    async fn set_margin(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, top: i32, bottom: i32) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.ProgressComponent::setMargin({this:?}, {top}, {bottom})");
        jvm.put_field(&mut this, "org/kwis/msp/lwc/ProgressComponent", "m_topMargin", "I", top.max(0))
            .await?;
        jvm.put_field(&mut this, "org/kwis/msp/lwc/ProgressComponent", "m_bottomMargin", "I", bottom.max(0))
            .await?;
        let _: () = jvm.invoke_virtual(&this, "org/kwis/msp/lwc/Component", "invalidate", "()V", ()).await?;
        jvm.invoke_virtual(&this, "org/kwis/msp/lwc/Component", "repaint", "()V", ()).await
    }

    #[method(public)]
    async fn set_max_value(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, max: i32) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.ProgressComponent::setMaxValue({this:?}, {max})");
        if max <= 0 {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "Maximum must be positive").await);
        }
        jvm.put_field(&mut this, "org/kwis/msp/lwc/ProgressComponent", "m_maxValue", "I", max)
            .await?;
        let value: i32 = jvm.get_field(&this, "org/kwis/msp/lwc/ProgressComponent", "m_curValue", "I").await?;
        if value > max {
            jvm.put_field(&mut this, "org/kwis/msp/lwc/ProgressComponent", "m_curValue", "I", max)
                .await?;
        }
        jvm.invoke_virtual(&this, "org/kwis/msp/lwc/Component", "repaint", "()V", ()).await
    }

    #[method(public)]
    async fn set_value(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, value: i32) -> JvmResult<i32> {
        tracing::debug!("org.kwis.msp.lwc.ProgressComponent::setValue({this:?}, {value})");
        let max: i32 = jvm.get_field(&this, "org/kwis/msp/lwc/ProgressComponent", "m_maxValue", "I").await?;
        let step: i32 = jvm.get_field(&this, "org/kwis/msp/lwc/ProgressComponent", "m_step", "I").await?;
        let value = if value > max { max } else { (value - value % step).max(0) };
        jvm.put_field(&mut this, "org/kwis/msp/lwc/ProgressComponent", "m_curValue", "I", value)
            .await?;
        let _: () = jvm.invoke_virtual(&this, "org/kwis/msp/lwc/Component", "repaint", "()V", ()).await?;
        Ok(value)
    }

    #[method(public)]
    async fn get_value(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("org.kwis.msp.lwc.ProgressComponent::getValue({this:?})");
        jvm.get_field(&this, "org/kwis/msp/lwc/ProgressComponent", "m_curValue", "I").await
    }

    #[method(public)]
    async fn get_max_value(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("org.kwis.msp.lwc.ProgressComponent::getMaxValue({this:?})");
        jvm.get_field(&this, "org/kwis/msp/lwc/ProgressComponent", "m_maxValue", "I").await
    }

    #[method(public)]
    async fn get_preferred_width(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("org.kwis.msp.lwc.ProgressComponent::getPreferredWidth({this:?})");
        Ok(80)
    }

    #[method(public)]
    async fn get_preferred_height(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("org.kwis.msp.lwc.ProgressComponent::getPreferredHeight({this:?})");
        jvm.invoke_special(&this, "org/kwis/msp/lwc/ProgressComponent", "getFormattedHeight", "(I)I", (-1,))
            .await
    }

    #[method(public, name = "getPreferredHeight")]
    async fn get_preferred_height_for_width(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, width: i32) -> JvmResult<i32> {
        tracing::debug!("org.kwis.msp.lwc.ProgressComponent::getPreferredHeight({this:?}, {width})");
        jvm.invoke_special(&this, "org/kwis/msp/lwc/ProgressComponent", "getFormattedHeight", "(I)I", (width,))
            .await
    }

    #[method(private)]
    async fn get_formatted_height(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, width: i32) -> JvmResult<i32> {
        tracing::debug!("org.kwis.msp.lwc.ProgressComponent::getFormattedHeight({this:?}, {width})");
        let height: i32 = jvm
            .get_field(&this, "org/kwis/msp/lwc/ProgressComponent", "DEFAULT_PROGRESS_HEIGHT", "I")
            .await?;
        let top: i32 = jvm.get_field(&this, "org/kwis/msp/lwc/ProgressComponent", "m_topMargin", "I").await?;
        let bottom: i32 = jvm.get_field(&this, "org/kwis/msp/lwc/ProgressComponent", "m_bottomMargin", "I").await?;
        Ok(height.saturating_add(top).saturating_add(bottom))
    }

    #[method(public)]
    async fn paint_content(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, g: ClassInstanceRef<Graphics>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.ProgressComponent::paintContent({this:?}, {g:?})");
        let _: () = jvm
            .invoke_special(
                &this,
                "org/kwis/msp/lwc/Component",
                "paintContent",
                "(Lorg/kwis/msp/lcdui/Graphics;)V",
                (g.clone(),),
            )
            .await?;
        let width: i32 = jvm.get_field(&this, "org/kwis/msp/lwc/Component", "w", "I").await?;
        let height: i32 = jvm.get_field(&this, "org/kwis/msp/lwc/Component", "h", "I").await?;
        let top: i32 = jvm.get_field(&this, "org/kwis/msp/lwc/ProgressComponent", "m_topMargin", "I").await?;
        let bottom: i32 = jvm.get_field(&this, "org/kwis/msp/lwc/ProgressComponent", "m_bottomMargin", "I").await?;
        let height = height.saturating_sub(top).saturating_sub(bottom);
        if width <= 0 || height <= 0 {
            return Ok(());
        }
        let value: i32 = jvm.get_field(&this, "org/kwis/msp/lwc/ProgressComponent", "m_curValue", "I").await?;
        let max: i32 = jvm.get_field(&this, "org/kwis/msp/lwc/ProgressComponent", "m_maxValue", "I").await?;
        let filled = (i64::from(width) * i64::from(value) / i64::from(max)) as i32;
        let fg: i32 = jvm.get_field(&this, "org/kwis/msp/lwc/Component", "fg", "I").await?;
        for (w, color) in [(width, 0xcccccc), (filled, fg)] {
            if w > 0 {
                let _: () = jvm
                    .invoke_virtual(&g, "org/kwis/msp/lcdui/Graphics", "setColor", "(I)V", (color,))
                    .await?;
                let _: () = jvm
                    .invoke_virtual(&g, "org/kwis/msp/lcdui/Graphics", "fillRect", "(IIII)V", (0, top, w, height))
                    .await?;
            }
        }
        Ok(())
    }

    #[method(public)]
    async fn key_notify(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, event: i32, key: i32) -> JvmResult<bool> {
        tracing::debug!("org.kwis.msp.lwc.ProgressComponent::keyNotify({this:?}, {event}, {key})");
        if !jvm
            .get_field::<bool>(&this, "org/kwis/msp/lwc/ProgressComponent", "m_bInteractive", "Z")
            .await?
            || !matches!(
                KeyboardEventType::from_raw(event),
                Some(KeyboardEventType::KeyPressed | KeyboardEventType::KeyRepeated)
            )
        {
            return Ok(false);
        }
        let value: i32 = jvm.get_field(&this, "org/kwis/msp/lwc/ProgressComponent", "m_curValue", "I").await?;
        let step: i32 = jvm.get_field(&this, "org/kwis/msp/lwc/ProgressComponent", "m_step", "I").await?;
        let next = match WIPIKeyCode::from_raw(key) {
            Some(WIPIKeyCode::LEFT) => value - step,
            Some(WIPIKeyCode::RIGHT) => value.saturating_add(step),
            _ => return Ok(false),
        };
        let updated: i32 = jvm
            .invoke_virtual(&this, "org/kwis/msp/lwc/ProgressComponent", "setValue", "(I)I", (next,))
            .await?;
        if updated != value {
            let listener: ClassInstanceRef<ChangeListener> = jvm
                .get_field(
                    &this,
                    "org/kwis/msp/lwc/ProgressComponent",
                    "changeL",
                    "Lorg/kwis/msp/lwc/ChangeListener;",
                )
                .await?;
            if !listener.is_null() {
                let object: ClassInstanceRef<Object> = jvm
                    .get_field(&this, "org/kwis/msp/lwc/ProgressComponent", "changeObj", "Ljava/lang/Object;")
                    .await?;
                let _: () = jvm
                    .invoke_virtual(
                        &listener,
                        "org/kwis/msp/lwc/ChangeListener",
                        "changed",
                        "(Lorg/kwis/msp/lwc/Component;Ljava/lang/Object;)V",
                        (this, object),
                    )
                    .await?;
            }
        }
        Ok(true)
    }

    #[method(public, synchronized)]
    async fn set_change_listener(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        mut this: ClassInstanceRef<Self>,
        listener: ClassInstanceRef<ChangeListener>,
        object: ClassInstanceRef<Object>,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lwc.ProgressComponent::setChangeListener({this:?}, {listener:?}, {object:?})");
        jvm.put_field(
            &mut this,
            "org/kwis/msp/lwc/ProgressComponent",
            "changeL",
            "Lorg/kwis/msp/lwc/ChangeListener;",
            listener,
        )
        .await?;
        jvm.put_field(&mut this, "org/kwis/msp/lwc/ProgressComponent", "changeObj", "Ljava/lang/Object;", object)
            .await
    }
}
