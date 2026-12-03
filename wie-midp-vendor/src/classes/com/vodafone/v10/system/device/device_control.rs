use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

const BATTERY: i32 = 1;
const FIELD_INTENSITY: i32 = 2;
const KEY_STATE: i32 = 3;
const VIBRATION: i32 = 4;
const BACK_LIGHT: i32 = 5;
const EIGHT_DIRECTIONS: i32 = 6;

// class com.vodafone.v10.system.device.DeviceControl
#[java_class(name = "com/vodafone/v10/system/device/DeviceControl", public)]
pub struct DeviceControl {
    #[field(public, static, final)]
    BATTERY: i32,
    #[field(public, static, final)]
    FIELD_INTENSITY: i32,
    #[field(public, static, final)]
    KEY_STATE: i32,
    #[field(public, static, final)]
    VIBRATION: i32,
    #[field(public, static, final)]
    BACK_LIGHT: i32,
    #[field(public, static, final)]
    EIGHT_DIRECTIONS: i32,
    #[field(private, static, final)]
    defaultDeviceControl: ClassInstanceRef<Self>,
}

#[java_methods]
impl DeviceControl {
    #[method(static_initializer)]
    async fn cl_init(jvm: &Jvm, _: &mut WieJvmContext) -> JvmResult<()> {
        tracing::debug!("com.vodafone.v10.system.device.DeviceControl::<clinit>()");

        jvm.put_static_field("com/vodafone/v10/system/device/DeviceControl", "BATTERY", "I", BATTERY)
            .await?;
        jvm.put_static_field("com/vodafone/v10/system/device/DeviceControl", "FIELD_INTENSITY", "I", FIELD_INTENSITY)
            .await?;
        jvm.put_static_field("com/vodafone/v10/system/device/DeviceControl", "KEY_STATE", "I", KEY_STATE)
            .await?;
        jvm.put_static_field("com/vodafone/v10/system/device/DeviceControl", "VIBRATION", "I", VIBRATION)
            .await?;
        jvm.put_static_field("com/vodafone/v10/system/device/DeviceControl", "BACK_LIGHT", "I", BACK_LIGHT)
            .await?;
        jvm.put_static_field("com/vodafone/v10/system/device/DeviceControl", "EIGHT_DIRECTIONS", "I", EIGHT_DIRECTIONS)
            .await?;

        let control = jvm.new_class("com/vodafone/v10/system/device/DeviceControl", "()V", ()).await?;
        jvm.put_static_field(
            "com/vodafone/v10/system/device/DeviceControl",
            "defaultDeviceControl",
            "Lcom/vodafone/v10/system/device/DeviceControl;",
            control,
        )
        .await
    }

    #[method(constructor, private)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.vodafone.v10.system.device.DeviceControl::<init>({this:?})");

        jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await
    }

    #[method(public, static, final)]
    async fn get_default_device_control(jvm: &Jvm, _: &mut WieJvmContext) -> JvmResult<ClassInstanceRef<Self>> {
        tracing::debug!("com.vodafone.v10.system.device.DeviceControl::getDefaultDeviceControl()");

        jvm.get_static_field(
            "com/vodafone/v10/system/device/DeviceControl",
            "defaultDeviceControl",
            "Lcom/vodafone/v10/system/device/DeviceControl;",
        )
        .await
    }

    #[method(public)]
    async fn get_device_state(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, device_no: i32) -> JvmResult<i32> {
        tracing::warn!("stub com.vodafone.v10.system.device.DeviceControl::getDeviceState({this:?}, {device_no})");

        if !matches!(device_no, BATTERY | FIELD_INTENSITY | KEY_STATE) {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "Invalid device state number").await);
        }

        Ok(0)
    }

    #[method(public)]
    async fn set_device_active(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, device_no: i32, active: bool) -> JvmResult<bool> {
        tracing::warn!("stub com.vodafone.v10.system.device.DeviceControl::setDeviceActive({this:?}, {device_no}, {active})");

        if !matches!(device_no, VIBRATION | BACK_LIGHT | EIGHT_DIRECTIONS) {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "Invalid device control number").await);
        }

        Ok(false)
    }
}
