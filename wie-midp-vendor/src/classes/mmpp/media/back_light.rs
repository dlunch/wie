use jvm::{Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

// class mmpp.media.BackLight
#[java_class(name = "mmpp/media/BackLight", public, final)]
pub struct BackLight {
    #[field(private, static)]
    color: i32,
}

#[java_methods]
impl BackLight {
    #[method(public, static)]
    async fn on(_: &Jvm, _: &mut WieJvmContext, timeout: i32) -> JvmResult<()> {
        tracing::warn!("stub mmpp.media.BackLight::on({timeout})");

        Ok(())
    }

    #[method(public, static)]
    async fn off(_: &Jvm, _: &mut WieJvmContext) -> JvmResult<()> {
        tracing::warn!("stub mmpp.media.BackLight::off()");

        Ok(())
    }

    #[method(public, static)]
    async fn num_colors(_: &Jvm, _: &mut WieJvmContext) -> JvmResult<i32> {
        tracing::debug!("mmpp.media.BackLight::numColors()");

        Ok(1 << 24)
    }

    #[method(public, static)]
    async fn set_color(jvm: &Jvm, _: &mut WieJvmContext, rgb: i32) -> JvmResult<()> {
        tracing::debug!("mmpp.media.BackLight::setColor({rgb})");

        jvm.put_static_field("mmpp/media/BackLight", "color", "I", rgb & 0xffffff).await
    }

    #[method(public, static)]
    async fn get_color(jvm: &Jvm, _: &mut WieJvmContext) -> JvmResult<i32> {
        tracing::debug!("mmpp.media.BackLight::getColor()");

        jvm.get_static_field("mmpp/media/BackLight", "color", "I").await
    }
}
