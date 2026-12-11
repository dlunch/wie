use std::{
    cell::{Cell, RefCell},
    num::NonZeroU32,
    rc::Rc,
};

use anyhow::{Result, anyhow};
use jni::{
    Env, EnvUnowned, JavaVM, jni_sig, jni_str,
    objects::{Global, JClass, JObject, JValue},
    sys::jint,
};
use ndk::native_window::NativeWindow;
use raw_window_handle::DisplayHandle;
use softbuffer::{Context, Surface};

use super::{Frame, VIEW, report_error};
use crate::android::with_scoped_jni;

pub(super) struct View {
    vm: JavaVM,
    helper: Global<JObject<'static>>,
    surface: RefCell<Option<Surface<DisplayHandle<'static>, NativeWindow>>>,
    size: Cell<(u32, u32)>,
    frame: RefCell<Option<Frame>>,
    playing: Cell<bool>,
}

impl View {
    pub(super) fn new(env: &mut Env<'_>, activity: &JObject<'_>, webview: &JObject<'_>) -> Result<Rc<Self>> {
        let name = env.new_string("net.dlunch.wie.screen.NativeScreenView")?;
        let class = env
            .call_method(
                activity,
                jni_str!("getAppClass"),
                jni_sig!("(Ljava/lang/String;)Ljava/lang/Class;"),
                &[JValue::Object(&name)],
            )?
            .l()?;
        let class = env.cast_local::<JClass>(class)?;
        let helper = env.new_object(
            class,
            jni_sig!("(Landroid/app/Activity;Landroid/webkit/WebView;)V"),
            &[activity.into(), webview.into()],
        )?;
        Ok(Rc::new(Self {
            vm: env.get_java_vm()?,
            helper: env.new_global_ref(helper)?,
            surface: RefCell::new(None),
            size: Cell::new((0, 0)),
            frame: RefCell::new(None),
            playing: Cell::new(false),
        }))
    }

    pub(super) fn set_playing(&self, playing: bool) -> Result<()> {
        self.playing.set(playing);
        if !playing {
            self.surface.take();
            self.frame.take();
        }
        with_scoped_jni(&self.vm, |env| {
            if let Err(error) = env.call_method(&self.helper, jni_str!("setPlaying"), jni_sig!("(Z)V"), &[JValue::Bool(playing)]) {
                env.exception_clear();
                return Err(error.into());
            }
            Ok(())
        })
    }

    pub(super) fn present(&self, frame: Frame) -> Result<()> {
        self.frame.replace(Some(frame));
        self.resize()
    }

    pub(super) fn resize(&self) -> Result<()> {
        let (width, height) = self.size.get();
        let (Some(width), Some(height)) = (NonZeroU32::new(width), NonZeroU32::new(height)) else {
            return Ok(());
        };
        let mut surface = self.surface.borrow_mut();
        let Some(surface) = surface.as_mut() else { return Ok(()) };
        surface.resize(width, height).map_err(|error| anyhow!(error.to_string()))?;
        let mut buffer = surface.buffer_mut().map_err(|error| anyhow!(error.to_string()))?;
        if let Some(frame) = self.frame.borrow().as_ref() {
            frame.draw_into(&mut buffer, width.get(), height.get());
        } else {
            buffer.fill(0);
        }
        buffer.present().map_err(|error| anyhow!(error.to_string()))
    }

    fn surface_changed(&self, env: &EnvUnowned<'_>, surface: &JObject<'_>, width: u32, height: u32) -> Result<()> {
        self.surface.take();
        if !self.playing.get() {
            return Ok(());
        }
        let window =
            unsafe { NativeWindow::from_surface(env.as_raw().cast(), surface.as_raw()) }.ok_or_else(|| anyhow!("Android surface is unavailable"))?;
        let context = Context::new(DisplayHandle::android()).map_err(|error| anyhow!(error.to_string()))?;
        let surface = Surface::new(&context, window).map_err(|error| anyhow!(error.to_string()))?;
        self.surface.replace(Some(surface));
        self.size.set((width, height));
        self.resize()
    }

    pub(super) fn close(&self) {
        self.playing.set(false);
        self.surface.take();
        self.frame.take();
        let result = with_scoped_jni(&self.vm, |env| {
            if let Err(error) = env.call_method(&self.helper, jni_str!("close"), jni_sig!("()V"), &[]) {
                env.exception_clear();
                return Err(error.into());
            }
            Ok(())
        });
        if let Err(error) = result {
            log::error!("Native screen cleanup failed: {error:#}");
        }
    }
}

#[unsafe(no_mangle)]
extern "system" fn Java_net_dlunch_wie_screen_NativeScreenView_nativeSurfaceChanged(
    env: EnvUnowned<'_>,
    _helper: JObject<'_>,
    surface: JObject<'_>,
    width: jint,
    height: jint,
) {
    let view = VIEW.with_borrow(Clone::clone);
    if let Some(view) = view
        && let Err(error) = view.native.surface_changed(&env, &surface, width as u32, height as u32)
    {
        report_error(error);
    }
}

#[unsafe(no_mangle)]
extern "system" fn Java_net_dlunch_wie_screen_NativeScreenView_nativeSurfaceDestroyed(_env: EnvUnowned<'_>, _helper: JObject<'_>) {
    // This callback must release every ANativeWindow reference before returning to Android.
    let view = VIEW.with_borrow(Clone::clone);
    if let Some(view) = view {
        view.native.surface.take();
    }
}
