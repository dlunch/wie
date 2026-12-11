use anyhow::{Context, Result};
use futures::channel::oneshot;
use jni::{
    Env, JavaVM, jni_sig, jni_str,
    objects::{Global, JClass, JObject, JString, JValue},
};
use tauri::{AppHandle, Manager};

use super::Settings;
use crate::android::{with_scoped_jni, with_webview_jni};

struct NativeSettings {
    vm: JavaVM,
    helper: Global<JObject<'static>>,
}

async fn helper(app: &AppHandle) -> Result<NativeSettings> {
    let (tx, rx) = oneshot::channel();
    app.get_webview_window("main")
        .context("Main WebView is unavailable")?
        .with_webview(move |webview| {
            with_webview_jni(webview, move |env, activity, _| {
                let result = (|| -> Result<_> {
                    let vm = env.get_java_vm()?;
                    let context = env
                        .call_method(activity, jni_str!("getApplicationContext"), jni_sig!("()Landroid/content/Context;"), &[])?
                        .l()?;
                    let loader = env
                        .call_method(&context, jni_str!("getClassLoader"), jni_sig!("()Ljava/lang/ClassLoader;"), &[])?
                        .l()?;
                    let name = env.new_string("net.dlunch.wie.settings.NativeSettings")?;
                    let class = env
                        .call_method(
                            loader,
                            jni_str!("loadClass"),
                            jni_sig!("(Ljava/lang/String;)Ljava/lang/Class;"),
                            &[JValue::Object(&name)],
                        )?
                        .l()?;
                    let class = env.cast_local::<JClass>(class)?;
                    // The constructor only retains the application context; DataStore starts on the worker.
                    let helper = env.new_object(class, jni_sig!("(Landroid/content/Context;)V"), &[JValue::Object(&context)])?;
                    Ok(NativeSettings {
                        vm,
                        helper: env.new_global_ref(helper)?,
                    })
                })();
                let _ = tx.send(finish_jni(env, result));
            });
        })?;
    rx.await.context("Android settings initialization was interrupted")?
}

pub(super) async fn read(app: &AppHandle) -> Result<Settings> {
    let native = helper(app).await?;
    tauri::async_runtime::spawn_blocking(move || {
        let NativeSettings { vm, helper } = native;
        with_scoped_jni(&vm, |env| {
            let result = (|| -> Result<Settings> {
                let value = env.call_method(&helper, jni_str!("read"), jni_sig!("()Ljava/lang/String;"), &[])?.l()?;
                let json = env.cast_local::<JString>(value)?.try_to_string(env)?;
                let settings: Settings = serde_json::from_str(&json)?;
                settings.validate()?;
                Ok(settings)
            })();
            finish_jni(env, result).context("Android settings read failed")
        })
    })
    .await?
}

pub(super) async fn write(app: &AppHandle, settings: Settings) -> Result<()> {
    settings.validate()?;
    let native = helper(app).await?;
    tauri::async_runtime::spawn_blocking(move || {
        let NativeSettings { vm, helper } = native;
        with_scoped_jni(&vm, |env| {
            let result = env
                .call_method(
                    &helper,
                    jni_str!("write"),
                    jni_sig!("(FFZZ)V"),
                    &[
                        JValue::Float(settings.midi_volume),
                        JValue::Float(settings.pcm_volume),
                        JValue::Bool(settings.help_dismissed),
                        JValue::Bool(settings.welcome_seen),
                    ],
                )
                .map(|_| ())
                .map_err(Into::into);
            finish_jni(env, result).context("Android settings write failed")
        })
    })
    .await?
}

fn finish_jni<T>(env: &Env<'_>, result: Result<T>) -> Result<T> {
    if result.is_err() {
        env.exception_describe();
        env.exception_clear();
    }
    result
}
