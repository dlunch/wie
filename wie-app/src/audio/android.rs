use std::sync::mpsc;

use anyhow::{Context, Result, anyhow};
use jni::{
    JavaVM, jni_sig, jni_str,
    objects::{Global, JClass, JObject, JValue},
    signature::MethodSignature,
    strings::JNIStr,
};
use tauri::{AppHandle, Manager};

use super::{Warning, smf};
use crate::android::{with_scoped_jni, with_webview_jni};

use wie_backend::{AudioEventData, AudioHandle, AudioSequence};

pub(super) struct Midi {
    vm: JavaVM,
    helper: Option<Global<JObject<'static>>>,
    volume: f32,
}

impl Midi {
    pub fn new(app: &AppHandle, volume: f32, warning: &Warning) -> Result<Self> {
        let (tx, rx) = mpsc::channel();
        app.get_webview_window("main")
            .context("Main WebView is unavailable")?
            .with_webview(move |webview| {
                with_webview_jni(webview, move |env, activity, _| {
                    let result = (|| -> Result<_> {
                        let vm = env.get_java_vm()?;
                        let helper = (|| -> Result<_> {
                            let loader = env
                                .call_method(activity, jni_str!("getClassLoader"), jni_sig!("()Ljava/lang/ClassLoader;"), &[])?
                                .l()?;
                            let name = env.new_string("net.dlunch.wie.audio.NativeAudio")?;
                            let class = env
                                .call_method(
                                    loader,
                                    jni_str!("loadClass"),
                                    jni_sig!("(Ljava/lang/String;)Ljava/lang/Class;"),
                                    &[JValue::Object(&name)],
                                )?
                                .l()?;
                            let class = env.cast_local::<JClass>(class)?;
                            let helper = env.new_object(class, jni_sig!("()V"), &[])?;
                            Ok(env.new_global_ref(helper)?)
                        })();
                        Ok((vm, helper))
                    })();
                    if result.is_err() || matches!(&result, Ok((_, Err(_)))) {
                        env.exception_describe();
                        env.exception_clear();
                    }
                    let _ = tx.send(result);
                });
            })?;
        let (vm, helper) = rx.recv().context("Android audio initialization was interrupted")??;
        let helper = match helper {
            Ok(helper) => Some(helper),
            Err(error) => {
                warning(format!("MIDI is unavailable; app and PCM audio will continue: {error:#}"));
                None
            }
        };
        Ok(Self { vm, helper, volume })
    }

    pub fn start(&mut self, handle: AudioHandle, sequence: &AudioSequence, repeat: bool) -> Result<()> {
        let Some(helper) = &self.helper else {
            return Ok(());
        };
        if !sequence.events.iter().any(|event| matches!(event.data, AudioEventData::Midi(_))) {
            return Ok(());
        }
        let bytes = smf::encode(sequence)?;
        with_scoped_jni(&self.vm, |env| {
            let result = env.byte_array_from_slice(&bytes).and_then(|bytes| {
                env.call_method(
                    helper,
                    jni_str!("play"),
                    jni_sig!("(J[BZF)V"),
                    &[
                        JValue::Long(i64::from(handle)),
                        JValue::Object(&bytes),
                        JValue::Bool(repeat && sequence.duration != 0),
                        JValue::Float(self.volume),
                    ],
                )
            });
            if let Err(error) = result {
                env.exception_describe();
                env.exception_clear();
                return Err(anyhow!("Android MIDI preparation failed: {error}"));
            }
            Ok(())
        })
    }

    fn call(&self, method: &JNIStr, signature: MethodSignature<'_, '_>, args: &[JValue<'_>]) -> Result<()> {
        let Some(helper) = &self.helper else {
            return Ok(());
        };
        with_scoped_jni(&self.vm, |env| {
            if let Err(error) = env.call_method(helper, method, signature, args) {
                env.exception_describe();
                env.exception_clear();
                return Err(anyhow!("Android audio {method} failed: {error}"));
            }
            Ok(())
        })
    }

    pub fn event(&mut self, _handle: AudioHandle, _data: &[u8]) -> Result<()> {
        Ok(())
    }

    pub fn finish(&mut self, _handle: AudioHandle) -> Result<()> {
        Ok(())
    }

    pub fn reap(&mut self) {}

    pub fn stop(&mut self, handle: AudioHandle) -> Result<()> {
        self.call(jni_str!("stop"), jni_sig!("(J)V"), &[JValue::Long(i64::from(handle))])
    }

    pub fn set_volume(&mut self, volume: f32) -> Result<()> {
        self.call(jni_str!("volume"), jni_sig!("(F)V"), &[JValue::Float(volume)])?;
        self.volume = volume;
        Ok(())
    }

    pub fn pause(&mut self) -> Result<()> {
        self.call(jni_str!("pause"), jni_sig!("(Z)V"), &[JValue::Bool(true)])
    }

    pub fn resume(&mut self) -> Result<()> {
        self.call(jni_str!("pause"), jni_sig!("(Z)V"), &[JValue::Bool(false)])
    }
}

impl Drop for Midi {
    fn drop(&mut self) {
        if let Err(error) = self.call(jni_str!("close"), jni_sig!("()V"), &[]) {
            log::error!("{error:#}");
        }
    }
}
