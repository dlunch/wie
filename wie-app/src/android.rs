use anyhow::Result;
use jni::{
    AttachConfig, AttachmentExceptionPolicy, Env, EnvUnowned, JavaVM,
    errors::{LogErrorAndDefault, Result as JniResult},
    objects::JObject,
    refs::Cast,
};
use tauri::webview::PlatformWebview;

pub fn with_webview_jni(webview: PlatformWebview, task: impl FnOnce(&mut Env<'_>, &JObject<'_>, &JObject<'_>) + Send + 'static) {
    webview.jni_handle().exec(move |env, activity, webview| {
        let activity = activity.as_raw();
        let webview = webview.as_raw();
        // SAFETY: Wry supplies the current thread's JNI environment and keeps both references valid for this callback.
        let (mut env, activity, webview) = unsafe {
            (
                EnvUnowned::from_raw(env.get_raw().cast()),
                Cast::<JObject>::from_raw_unchecked(&activity),
                Cast::<JObject>::from_raw_unchecked(&webview),
            )
        };
        env.with_env_no_catch(|env| -> JniResult<()> {
            task(env, &activity, &webview);
            Ok(())
        })
        .resolve::<LogErrorAndDefault>();
    });
}

pub fn with_scoped_jni<T>(vm: &JavaVM, task: impl FnOnce(&mut Env<'_>) -> Result<T>) -> Result<T> {
    vm.attach_current_thread_with_config(
        // Use the current frame and let the caller describe or clear pending exceptions.
        || AttachConfig::new().scoped(true).exceptions_policy(AttachmentExceptionPolicy::Ignore),
        None,
        task,
    )
}
