use alloc::{
    string::{String as RustString, ToString},
    vec::Vec,
};

use jvm::{ClassInstanceRef, JavaError, JavaValue, Jvm, Result as JvmResult, runtime::JavaLangString};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::{Runnable, String as JavaString};

use wie_backend::{
    Event,
    canvas::{Clip, PixelType},
    text_layout::wrap,
};
use wie_jvm_support::{JvmSupport, WieJvmContext};

use crate::classes::{
    javax::microedition::{
        lcdui::{Alert, Displayable, Graphics, Image, Item, Ticker, image::PixelBuffer},
        midlet::MIDlet,
    },
    net::wie::EventQueue,
};

const FONT_HEIGHT: i32 = 12;
const TITLE_HORIZONTAL_PADDING: i32 = 4;
const TITLE_VERTICAL_PADDING: i32 = 2;
const TICKER_HEIGHT: i32 = 16;
const TICKER_INTERVAL_MS: u64 = 100;
// SK-VM draws the input mode again only for repaints that start above this row.
const INPUT_MODE_HEIGHT: i32 = 14;

const TITLE_BACKGROUND: i32 = 0x263746;
const WHITE: i32 = 0xffffff;

const LEFT_TOP: i32 = 4 | 16;

struct ChromeLayout {
    content_width: i32,
    content_height: i32,
    content_x: i32,
    content_y: i32,
    title_height: i32,
    title_lines: Vec<RustString>,
    ticker_y: i32,
    ticker_height: i32,
    softkey_y: i32,
    softkey_height: i32,
}

// class javax.microedition.lcdui.Display
#[java_class(name = "javax/microedition/lcdui/Display", public)]
pub struct Display {
    #[field(private)]
    isInFullScreenMode: bool,
    #[field(private)]
    currentDisplayable: ClassInstanceRef<Displayable>,
    #[field(private, static)]
    screenImage: ClassInstanceRef<Image>,
    #[field(private, static)]
    screenGraphics: ClassInstanceRef<Graphics>,
    #[field(private, static)]
    display: ClassInstanceRef<Self>,
    #[field(private)]
    width: i32,
    #[field(private)]
    height: i32,
    #[field(private)]
    repaintPending: bool,
    #[field(private)]
    painting: bool,
    #[field(private)]
    repaintLeft: i32,
    #[field(private)]
    repaintTop: i32,
    #[field(private)]
    repaintRight: i32,
    #[field(private)]
    repaintBottom: i32,
    #[field(private)]
    alertGeneration: i32,
    #[field(private)]
    tickerGeneration: i32,
}

#[java_methods]
impl Display {
    pub async fn screen_buffer<T: PixelType>(jvm: &Jvm) -> JvmResult<PixelBuffer> {
        let image: ClassInstanceRef<Image> = jvm
            .get_static_field("javax/microedition/lcdui/Display", "screenImage", "Ljavax/microedition/lcdui/Image;")
            .await?;
        let mut buffer = Image::pixel_buffer(jvm, &image).await?;
        let stride = buffer.width * size_of::<T::DataType>() as i32;
        if buffer.stride == stride {
            return Ok(buffer);
        }

        let pixels = jvm.instantiate_array("B", (stride * buffer.height) as usize).await?;
        let colors = Image::image(jvm, &image).await?.colors();
        let converted: Vec<_> = colors.into_iter().map(T::from_color).collect();
        pixels.as_array_instance().unwrap().write(0, bytemuck::cast_slice(&converted))?;

        // Existing Graphics objects retain this Image and acquire its current backing for each draw.
        buffer.pixels = pixels.into();
        buffer.stride = stride;
        jvm.put_field(&image, "javax/microedition/lcdui/Image", "imgData", "[B", buffer.pixels.clone())
            .await?;
        jvm.put_field(&image, "javax/microedition/lcdui/Image", "bpl", "I", stride).await?;
        Ok(buffer)
    }

    #[method(static_initializer)]
    async fn cl_init(jvm: &Jvm, context: &mut WieJvmContext) -> JvmResult<()> {
        tracing::debug!("javax.microedition.lcdui.Display::<clinit>()");

        // Vendor APIs can access the shared screen before a MIDlet is constructed.
        let (width, height) = {
            let platform = context.system().platform();
            let screen = platform.screen();
            (screen.width() as i32, screen.height() as i32)
        };

        let screen_image: ClassInstanceRef<Image> = jvm
            .invoke_static(
                "javax/microedition/lcdui/Image",
                "createImage",
                "(II)Ljavax/microedition/lcdui/Image;",
                (width, height),
            )
            .await?;
        let screen_graphics: ClassInstanceRef<Graphics> = jvm
            .invoke_virtual(
                &screen_image,
                "javax/microedition/lcdui/Image",
                "getGraphics",
                "()Ljavax/microedition/lcdui/Graphics;",
                (),
            )
            .await?;

        jvm.put_static_field(
            "javax/microedition/lcdui/Display",
            "screenImage",
            "Ljavax/microedition/lcdui/Image;",
            screen_image,
        )
        .await?;
        jvm.put_static_field(
            "javax/microedition/lcdui/Display",
            "screenGraphics",
            "Ljavax/microedition/lcdui/Graphics;",
            screen_graphics,
        )
        .await?;

        // wie runs one MIDlet at a time, so every MIDlet instance of the suite shares the device's Display,
        // including instances the application constructs itself.
        let display = jvm.new_class("javax/microedition/lcdui/Display", "()V", ()).await?;
        jvm.put_static_field(
            "javax/microedition/lcdui/Display",
            "display",
            "Ljavax/microedition/lcdui/Display;",
            display,
        )
        .await?;

        Ok(())
    }

    #[method(constructor)]
    async fn init(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.lcdui.Display::<init>({this:?})");

        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;
        let (width, height) = {
            let platform = context.system().platform();
            let screen = platform.screen();
            (screen.width() as i32, screen.height() as i32)
        };
        jvm.put_field(&this, "javax/microedition/lcdui/Display", "width", "I", width).await?;
        jvm.put_field(&this, "javax/microedition/lcdui/Display", "height", "I", height).await?;

        Ok(())
    }

    // wie private
    #[method(static)]
    async fn get_content_height(
        jvm: &Jvm,
        context: &mut WieJvmContext,
        displayable: ClassInstanceRef<Displayable>,
        width: i32,
        height: i32,
    ) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.lcdui.Display::getContentHeight({displayable:?}, {width}, {height})");

        let layout = Self::chrome_layout(jvm, context, &displayable, width, height).await?;
        Ok(layout.content_height)
    }

    async fn chrome_layout(
        jvm: &Jvm,
        context: &mut WieJvmContext,
        displayable: &ClassInstanceRef<Displayable>,
        width: i32,
        height: i32,
    ) -> JvmResult<ChromeLayout> {
        let width = width.max(0);
        let height = height.max(0);
        let fullscreen: bool = jvm
            .invoke_virtual(displayable, "javax/microedition/lcdui/Displayable", "isFullScreen", "()Z", ())
            .await?;
        if fullscreen {
            return Ok(ChromeLayout {
                content_x: 0,
                content_y: 0,
                content_width: width,
                content_height: height,
                title_height: 0,
                title_lines: Vec::new(),
                ticker_y: 0,
                ticker_height: 0,
                softkey_y: height,
                softkey_height: 0,
            });
        }

        let command_count: i32 = jvm
            .invoke_virtual(displayable, "javax/microedition/lcdui/Displayable", "getCommandCount", "()I", ())
            .await?;
        let ticker: ClassInstanceRef<Ticker> = jvm
            .invoke_virtual(
                displayable,
                "javax/microedition/lcdui/Displayable",
                "getTicker",
                "()Ljavax/microedition/lcdui/Ticker;",
                (),
            )
            .await?;
        let title: ClassInstanceRef<JavaString> = jvm
            .invoke_virtual(
                displayable,
                "javax/microedition/lcdui/Displayable",
                "getTitle",
                "()Ljava/lang/String;",
                (),
            )
            .await?;
        let title_lines = if title.is_null() {
            Vec::new()
        } else {
            let title = JavaLangString::to_rust_string(jvm, &title).await?;
            wrap(
                context.system().platform().font(),
                &title,
                10.0,
                Some((width - TITLE_HORIZONTAL_PADDING * 2).max(1)),
            )
        };

        let softkey_height = if command_count > 0 {
            let mut command_height = 18;
            if jvm.is_instance(&***displayable, "javax/microedition/lcdui/Canvas") {
                let key = JavaLangString::from_rust_string(jvm, "m.SK_VM").await?;
                let version: ClassInstanceRef<JavaString> = jvm
                    .invoke_static("java/lang/System", "getProperty", "(Ljava/lang/String;)Ljava/lang/String;", (key,))
                    .await?;
                if !version.is_null() {
                    command_height = 16;
                }
            }
            command_height.min(height)
        } else {
            0
        };
        let ticker_height = if ticker.is_null() {
            0
        } else {
            TICKER_HEIGHT.min((height - softkey_height).max(0))
        };
        let desired_title_height = if title_lines.is_empty() {
            0
        } else {
            title_lines.len() as i32 * FONT_HEIGHT + TITLE_VERTICAL_PADDING * 2
        };
        let title_height = desired_title_height.min((height - softkey_height - ticker_height).max(0));
        let content_y = title_height + ticker_height;
        let content_height = (height - content_y - softkey_height).max(0);

        Ok(ChromeLayout {
            content_x: 0,
            content_y,
            content_width: width,
            content_height,
            title_height,
            title_lines,
            ticker_y: title_height,
            ticker_height,
            softkey_y: height - softkey_height,
            softkey_height,
        })
    }

    #[method]
    async fn get_width(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.lcdui.Display::getWidth({this:?})");

        let width = jvm.get_field(&this, "javax/microedition/lcdui/Display", "width", "I").await?;

        Ok(width)
    }

    #[method]
    async fn get_height(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.lcdui.Display::getHeight({this:?})");

        let height = jvm.get_field(&this, "javax/microedition/lcdui/Display", "height", "I").await?;

        Ok(height)
    }

    #[method(public)]
    async fn call_serially(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        event: ClassInstanceRef<Runnable>,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.lcdui.Display::callSerially({this:?}, {event:?})");

        let event_queue: ClassInstanceRef<EventQueue> = jvm
            .invoke_static("net/wie/EventQueue", "getEventQueue", "()Lnet/wie/EventQueue;", ())
            .await?;
        let _: () = jvm
            .invoke_virtual(&event_queue, "net/wie/EventQueue", "callSerially", "(Ljava/lang/Runnable;)V", (event,))
            .await?;

        Ok(())
    }

    #[method(public)]
    async fn set_current(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        displayable: ClassInstanceRef<Displayable>,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.lcdui.Display::setCurrent({this:?}, {displayable:?})");

        if displayable.is_null() {
            return Ok(());
        }

        if jvm.is_instance(&**displayable, "javax/microedition/lcdui/Alert") {
            let current: ClassInstanceRef<Displayable> = jvm
                .get_field(
                    &this,
                    "javax/microedition/lcdui/Display",
                    "currentDisplayable",
                    "Ljavax/microedition/lcdui/Displayable;",
                )
                .await?;
            if !current.is_null() && jvm.is_instance(&**current, "javax/microedition/lcdui/Alert") {
                return Err(jvm
                    .exception("java/lang/IllegalArgumentException", "An Alert cannot follow an Alert")
                    .await);
            }
            let alert: ClassInstanceRef<Alert> = JavaValue::from(displayable.clone()).into();
            jvm.invoke_virtual::<_, ()>(
                &alert,
                "javax/microedition/lcdui/Alert",
                "setNextDisplayable",
                "(Ljavax/microedition/lcdui/Displayable;)V",
                (current,),
            )
            .await?;
        }

        jvm.invoke_virtual(
            &this,
            "javax/microedition/lcdui/Display",
            "transition",
            "(Ljavax/microedition/lcdui/Displayable;)V",
            (displayable,),
        )
        .await
    }

    #[method(name = "setCurrent", public)]
    async fn set_current_alert(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        alert: ClassInstanceRef<Alert>,
        next_displayable: ClassInstanceRef<Displayable>,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.lcdui.Display::setCurrent({this:?}, {alert:?}, {next_displayable:?})");

        if alert.is_null() || next_displayable.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "Alert transition argument is null").await);
        }
        if jvm.is_instance(&**next_displayable, "javax/microedition/lcdui/Alert") {
            return Err(jvm
                .exception("java/lang/IllegalArgumentException", "An Alert cannot follow an Alert")
                .await);
        }

        jvm.invoke_virtual::<_, ()>(
            &alert,
            "javax/microedition/lcdui/Alert",
            "setNextDisplayable",
            "(Ljavax/microedition/lcdui/Displayable;)V",
            (next_displayable,),
        )
        .await?;
        let displayable: ClassInstanceRef<Displayable> = JavaValue::from(alert).into();
        jvm.invoke_virtual(
            &this,
            "javax/microedition/lcdui/Display",
            "transition",
            "(Ljavax/microedition/lcdui/Displayable;)V",
            (displayable,),
        )
        .await
    }

    // wie private
    #[method]
    async fn transition(
        jvm: &Jvm,
        context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        displayable: ClassInstanceRef<Displayable>,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.lcdui.Display::transition({this:?}, {displayable:?})");

        let alert_generation: i32 = jvm.get_field(&this, "javax/microedition/lcdui/Display", "alertGeneration", "I").await?;
        let alert_generation = alert_generation.wrapping_add(1);
        jvm.put_field(&this, "javax/microedition/lcdui/Display", "alertGeneration", "I", alert_generation)
            .await?;
        let ticker_generation: i32 = jvm.get_field(&this, "javax/microedition/lcdui/Display", "tickerGeneration", "I").await?;
        let ticker_generation = ticker_generation.wrapping_add(1);
        jvm.put_field(&this, "javax/microedition/lcdui/Display", "tickerGeneration", "I", ticker_generation)
            .await?;

        let old_displayable: ClassInstanceRef<Displayable> = jvm
            .get_field(
                &this,
                "javax/microedition/lcdui/Display",
                "currentDisplayable",
                "Ljavax/microedition/lcdui/Displayable;",
            )
            .await?;

        let same_displayable = !old_displayable.is_null() && !displayable.is_null() && old_displayable.identity() == displayable.identity();
        if !old_displayable.is_null() && !same_displayable {
            let _: () = jvm
                .invoke_virtual(
                    &old_displayable,
                    "javax/microedition/lcdui/Displayable",
                    "setDisplay",
                    "(Ljavax/microedition/lcdui/Display;)V",
                    (None,),
                )
                .await?;
        }

        jvm.put_field(
            &this,
            "javax/microedition/lcdui/Display",
            "currentDisplayable",
            "Ljavax/microedition/lcdui/Displayable;",
            displayable.clone(),
        )
        .await?;

        // App callbacks may throw; the screen switch still has to complete before the error is reported.
        let hide_result: JvmResult<()> =
            if !old_displayable.is_null() && !same_displayable && jvm.is_instance(&**old_displayable, "javax/microedition/lcdui/Canvas") {
                jvm.invoke_virtual(&old_displayable, "javax/microedition/lcdui/Canvas", "hideNotify", "()V", ())
                    .await
            } else {
                Ok(())
            };
        // A callback can switch screens again. A switch to another screen has already completed, so this one stops here.
        if !Self::is_current(jvm, &this, &displayable).await? {
            return hide_result;
        }
        // A nested switch to this same screen found it unattached and left its activation to this transition,
        // which continues under the generations that switch started.
        let alert_generation: i32 = jvm.get_field(&this, "javax/microedition/lcdui/Display", "alertGeneration", "I").await?;
        let ticker_generation: i32 = jvm.get_field(&this, "javax/microedition/lcdui/Display", "tickerGeneration", "I").await?;

        if displayable.is_null() {
            jvm.put_field(&this, "javax/microedition/lcdui/Display", "isInFullScreenMode", "Z", false)
                .await?;
            let repaint_result: JvmResult<()> = jvm
                .invoke_virtual(&this, "javax/microedition/lcdui/Display", "repaint", "(IIII)V", (0, 0, -1, -1))
                .await;
            hide_result?;
            return repaint_result;
        }

        if !same_displayable {
            let _: () = jvm
                .invoke_virtual(
                    &displayable,
                    "javax/microedition/lcdui/Displayable",
                    "setDisplay",
                    "(Ljavax/microedition/lcdui/Display;)V",
                    (this.clone(),),
                )
                .await?;
        }

        let fullscreen_mode: bool = jvm
            .invoke_virtual(&displayable, "javax/microedition/lcdui/Displayable", "isFullScreen", "()Z", ())
            .await?;
        jvm.put_field(&this, "javax/microedition/lcdui/Display", "isInFullScreenMode", "Z", fullscreen_mode)
            .await?;

        let notification_result: JvmResult<()> = jvm
            .invoke_virtual(&displayable, "javax/microedition/lcdui/Displayable", "notifySizeChanged", "()V", ())
            .await;
        if !Self::is_current(jvm, &this, &displayable).await? {
            hide_result?;
            return notification_result;
        }
        let show_result: JvmResult<()> = if !same_displayable && jvm.is_instance(&**displayable, "javax/microedition/lcdui/Canvas") {
            jvm.invoke_virtual(&displayable, "javax/microedition/lcdui/Canvas", "showNotify", "()V", ())
                .await
        } else {
            Ok(())
        };
        let timer_result = Self::schedule_alert_timeout(jvm, context, this.clone(), alert_generation).await;
        let ticker_result = Self::schedule_ticker_tick(jvm, context, this.clone(), ticker_generation).await;
        let repaint_result: JvmResult<()> = jvm
            .invoke_virtual(&this, "javax/microedition/lcdui/Display", "repaint", "(IIII)V", (0, 0, -1, -1))
            .await;
        hide_result?;
        notification_result?;
        show_result?;
        timer_result?;
        ticker_result?;
        repaint_result?;

        Ok(())
    }

    async fn is_current(jvm: &Jvm, this: &ClassInstanceRef<Self>, displayable: &ClassInstanceRef<Displayable>) -> JvmResult<bool> {
        let current: ClassInstanceRef<Displayable> = jvm
            .get_field(
                this,
                "javax/microedition/lcdui/Display",
                "currentDisplayable",
                "Ljavax/microedition/lcdui/Displayable;",
            )
            .await?;

        Ok(if current.is_null() || displayable.is_null() {
            current.is_null() && displayable.is_null()
        } else {
            current.identity() == displayable.identity()
        })
    }

    async fn schedule_alert_timeout(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>, generation: i32) -> JvmResult<()> {
        let current_generation: i32 = jvm.get_field(&this, "javax/microedition/lcdui/Display", "alertGeneration", "I").await?;
        if current_generation != generation {
            return Ok(());
        }

        let current: ClassInstanceRef<Displayable> = jvm
            .get_field(
                &this,
                "javax/microedition/lcdui/Display",
                "currentDisplayable",
                "Ljavax/microedition/lcdui/Displayable;",
            )
            .await?;
        if current.is_null() || !jvm.is_instance(&**current, "javax/microedition/lcdui/Alert") {
            return Ok(());
        }
        let attached_display: ClassInstanceRef<Display> = jvm
            .invoke_virtual(
                &current,
                "javax/microedition/lcdui/Displayable",
                "getDisplay",
                "()Ljavax/microedition/lcdui/Display;",
                (),
            )
            .await?;
        if attached_display.is_null() || attached_display.identity() != this.identity() {
            return Ok(());
        }

        let timeout: i32 = jvm
            .invoke_virtual(&current, "javax/microedition/lcdui/Alert", "getTimeout", "()I", ())
            .await?;
        if timeout <= 0 {
            return Ok(());
        }

        let due = context.system().platform().now() + timeout as u64;
        let timer_jvm = jvm.clone();
        context.system().event_queue().push(Event::timer(due, move || {
            let jvm = timer_jvm;
            async move {
                let result: JvmResult<()> = async {
                    let display: ClassInstanceRef<Display> = jvm
                        .get_static_field("javax/microedition/lcdui/Display", "display", "Ljavax/microedition/lcdui/Display;")
                        .await?;
                    jvm.invoke_virtual(&display, "javax/microedition/lcdui/Display", "handleAlertTimeout", "(I)V", (generation,))
                        .await
                }
                .await;

                match result {
                    Ok(()) => Ok(()),
                    Err(error) => Err(JvmSupport::to_wie_err(&jvm, error).await),
                }
            }
        }));

        Ok(())
    }

    #[method]
    async fn alert_changed(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.lcdui.Display::alertChanged({this:?})");

        let generation: i32 = jvm.get_field(&this, "javax/microedition/lcdui/Display", "alertGeneration", "I").await?;
        let generation = generation.wrapping_add(1);
        jvm.put_field(&this, "javax/microedition/lcdui/Display", "alertGeneration", "I", generation)
            .await?;
        Self::schedule_alert_timeout(jvm, context, this, generation).await
    }

    // wie private
    #[method(name = "getVisibleTicker")]
    async fn visible_ticker(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<Ticker>> {
        tracing::debug!("javax.microedition.lcdui.Display::getVisibleTicker({this:?})");

        let current: ClassInstanceRef<Displayable> = jvm
            .get_field(
                &this,
                "javax/microedition/lcdui/Display",
                "currentDisplayable",
                "Ljavax/microedition/lcdui/Displayable;",
            )
            .await?;
        if current.is_null() {
            return Ok(None.into());
        }
        let attached_display: ClassInstanceRef<Display> = jvm
            .invoke_virtual(
                &current,
                "javax/microedition/lcdui/Displayable",
                "getDisplay",
                "()Ljavax/microedition/lcdui/Display;",
                (),
            )
            .await?;
        if attached_display.is_null() || attached_display.identity() != this.identity() {
            return Ok(None.into());
        }

        let width: i32 = jvm.get_field(&this, "javax/microedition/lcdui/Display", "width", "I").await?;
        let height: i32 = jvm.get_field(&this, "javax/microedition/lcdui/Display", "height", "I").await?;
        let layout = Self::chrome_layout(jvm, context, &current, width, height).await?;
        if layout.ticker_height == 0 || layout.content_width == 0 {
            return Ok(None.into());
        }
        jvm.invoke_virtual(
            &current,
            "javax/microedition/lcdui/Displayable",
            "getTicker",
            "()Ljavax/microedition/lcdui/Ticker;",
            (),
        )
        .await
    }

    #[method]
    async fn ticker_changed(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.lcdui.Display::tickerChanged({this:?})");

        let generation: i32 = jvm.get_field(&this, "javax/microedition/lcdui/Display", "tickerGeneration", "I").await?;
        let generation = generation.wrapping_add(1);
        jvm.put_field(&this, "javax/microedition/lcdui/Display", "tickerGeneration", "I", generation)
            .await?;
        Self::schedule_ticker_tick(jvm, context, this, generation).await
    }

    async fn schedule_ticker_tick(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>, generation: i32) -> JvmResult<()> {
        if jvm
            .get_field::<i32>(&this, "javax/microedition/lcdui/Display", "tickerGeneration", "I")
            .await?
            != generation
        {
            return Ok(());
        }
        let ticker: ClassInstanceRef<Ticker> = jvm
            .invoke_virtual(
                &this,
                "javax/microedition/lcdui/Display",
                "getVisibleTicker",
                "()Ljavax/microedition/lcdui/Ticker;",
                (),
            )
            .await?;
        if ticker.is_null() {
            return Ok(());
        }
        let text: ClassInstanceRef<JavaString> = jvm
            .invoke_virtual(&ticker, "javax/microedition/lcdui/Ticker", "getString", "()Ljava/lang/String;", ())
            .await?;
        if JavaLangString::to_rust_string(jvm, &text).await?.is_empty() {
            return Ok(());
        }

        let due = context.system().platform().now() + TICKER_INTERVAL_MS;
        let timer_jvm = jvm.clone();
        context.system().event_queue().push(Event::timer(due, move || {
            let jvm = timer_jvm;
            async move {
                let result: JvmResult<()> = async {
                    let display: ClassInstanceRef<Display> = jvm
                        .get_static_field("javax/microedition/lcdui/Display", "display", "Ljavax/microedition/lcdui/Display;")
                        .await?;
                    jvm.invoke_virtual(&display, "javax/microedition/lcdui/Display", "handleTickerTick", "(I)V", (generation,))
                        .await
                }
                .await;
                match result {
                    Ok(()) => Ok(()),
                    Err(error) => Err(JvmSupport::to_wie_err(&jvm, error).await),
                }
            }
        }));

        Ok(())
    }

    #[method]
    async fn handle_ticker_tick(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>, generation: i32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.lcdui.Display::handleTickerTick({this:?}, {generation})");

        if jvm
            .get_field::<i32>(&this, "javax/microedition/lcdui/Display", "tickerGeneration", "I")
            .await?
            != generation
        {
            return Ok(());
        }
        let ticker: ClassInstanceRef<Ticker> = jvm
            .invoke_virtual(
                &this,
                "javax/microedition/lcdui/Display",
                "getVisibleTicker",
                "()Ljavax/microedition/lcdui/Ticker;",
                (),
            )
            .await?;
        if ticker.is_null() {
            return Ok(());
        }
        let width: i32 = jvm.get_field(&this, "javax/microedition/lcdui/Display", "width", "I").await?;
        let advanced: bool = jvm
            .invoke_virtual(&ticker, "javax/microedition/lcdui/Ticker", "advance", "(I)Z", (width,))
            .await?;
        if !advanced {
            return Ok(());
        }
        let _: () = jvm
            .invoke_virtual(&this, "javax/microedition/lcdui/Display", "repaint", "(IIII)V", (0, 0, -1, -1))
            .await?;
        Self::schedule_ticker_tick(jvm, context, this, generation).await
    }

    #[method(public)]
    async fn get_current(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<Displayable>> {
        tracing::debug!("javax.microedition.lcdui.Display::getCurrent({this:?})");

        let current_displayable: ClassInstanceRef<Displayable> = jvm
            .get_field(
                &this,
                "javax/microedition/lcdui/Display",
                "currentDisplayable",
                "Ljavax/microedition/lcdui/Displayable;",
            )
            .await?;

        Ok(current_displayable)
    }

    #[method(public, static)]
    async fn get_display(jvm: &Jvm, _context: &mut WieJvmContext, midlet: ClassInstanceRef<MIDlet>) -> JvmResult<ClassInstanceRef<Self>> {
        tracing::debug!("javax.microedition.lcdui.Display::getDisplay({midlet:?})");

        if midlet.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "midlet is null").await);
        }

        jvm.get_static_field("javax/microedition/lcdui/Display", "display", "Ljavax/microedition/lcdui/Display;")
            .await
    }

    #[method(public)]
    async fn vibrate(_jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>, duration: i32) -> JvmResult<bool> {
        tracing::debug!("javax.microedition.lcdui.Display::vibrate({this:?}, {duration})");

        context.system().platform().vibrate(duration.max(0) as u64, 100);

        Ok(true)
    }

    #[method(public)]
    async fn is_color(_jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<bool> {
        tracing::warn!("stub javax.microedition.lcdui.Display::isColor({this:?})");

        Ok(true)
    }

    #[method(public)]
    async fn flash_backlight(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>, duration: i32) -> JvmResult<bool> {
        tracing::warn!("stub javax.microedition.lcdui.Display::flashBacklight({this:?}, {duration})");

        if duration < 0 {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "duration is negative").await);
        }

        Ok(false)
    }

    #[method(public)]
    async fn num_alpha_levels(_jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::warn!("stub javax.microedition.lcdui.Display::numAlphaLevels({this:?})");

        Ok(256)
    }

    #[method(public)]
    async fn num_colors(_jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::warn!("stub javax.microedition.lcdui.Display::numColors({this:?})");

        Ok(1 << 24)
    }

    #[method(public)]
    async fn get_color(_jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>, color_specifier: i32) -> JvmResult<i32> {
        tracing::warn!("stub javax.microedition.lcdui.Display::getColor({this:?}, {color_specifier})");

        // COLOR_BACKGROUND and COLOR_HIGHLIGHTED_FOREGROUND are light, the rest are dark.
        Ok(if matches!(color_specifier, 0 | 3) { WHITE } else { 0 })
    }

    #[method(public)]
    async fn get_border_style(_jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>, highlighted: bool) -> JvmResult<i32> {
        tracing::warn!("stub javax.microedition.lcdui.Display::getBorderStyle({this:?}, {highlighted})");

        Ok(0) // Graphics.SOLID
    }

    #[method(public)]
    async fn get_best_image_width(_jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>, image_type: i32) -> JvmResult<i32> {
        tracing::warn!("stub javax.microedition.lcdui.Display::getBestImageWidth({this:?}, {image_type})");

        Ok(16)
    }

    #[method(public)]
    async fn get_best_image_height(_jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>, image_type: i32) -> JvmResult<i32> {
        tracing::warn!("stub javax.microedition.lcdui.Display::getBestImageHeight({this:?}, {image_type})");

        Ok(16)
    }

    #[method(public)]
    async fn set_current_item(_jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>, item: ClassInstanceRef<Item>) -> JvmResult<()> {
        tracing::warn!("stub javax.microedition.lcdui.Display::setCurrentItem({this:?}, {item:?})");

        Ok(())
    }

    #[method]
    async fn repaint(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>, x: i32, y: i32, width: i32, height: i32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.lcdui.Display::repaint({this:?}, {x}, {y}, {width}, {height})");

        let displayable: ClassInstanceRef<Displayable> = jvm
            .get_field(
                &this,
                "javax/microedition/lcdui/Display",
                "currentDisplayable",
                "Ljavax/microedition/lcdui/Displayable;",
            )
            .await?;
        let screen_width: i32 = jvm.get_field(&this, "javax/microedition/lcdui/Display", "width", "I").await?;
        let screen_height: i32 = jvm.get_field(&this, "javax/microedition/lcdui/Display", "height", "I").await?;
        let (viewport_width, viewport_height) = if displayable.is_null() {
            (screen_width, screen_height)
        } else {
            let layout = Self::chrome_layout(jvm, context, &displayable, screen_width, screen_height).await?;
            (layout.content_width, layout.content_height)
        };
        let (mut left, mut top, mut right, mut bottom) = if width == -1 && height == -1 {
            (0, 0, screen_width, screen_height)
        } else {
            (
                x.max(0),
                y.max(0),
                x.saturating_add(width).min(viewport_width),
                y.saturating_add(height).min(viewport_height),
            )
        };
        if right <= left || bottom <= top {
            return Ok(());
        }
        if jvm
            .get_field::<bool>(&this, "javax/microedition/lcdui/Display", "repaintPending", "Z")
            .await?
        {
            left = left.min(jvm.get_field(&this, "javax/microedition/lcdui/Display", "repaintLeft", "I").await?);
            top = top.min(jvm.get_field(&this, "javax/microedition/lcdui/Display", "repaintTop", "I").await?);
            right = right.max(jvm.get_field(&this, "javax/microedition/lcdui/Display", "repaintRight", "I").await?);
            bottom = bottom.max(jvm.get_field(&this, "javax/microedition/lcdui/Display", "repaintBottom", "I").await?);
        }
        for (field, value) in [
            ("repaintLeft", left),
            ("repaintTop", top),
            ("repaintRight", right),
            ("repaintBottom", bottom),
        ] {
            jvm.put_field(&this, "javax/microedition/lcdui/Display", field, "I", value).await?;
        }
        jvm.put_field(&this, "javax/microedition/lcdui/Display", "repaintPending", "Z", true)
            .await?;
        let platform = context.system().platform();
        let screen = platform.screen();
        screen.request_redraw().unwrap();

        Ok(())
    }

    #[method]
    async fn handle_key_event(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>, event_type: i32, code: i32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.lcdui.Display::handleKeyEvent({this:?}, {event_type:?}, {code})");

        let current_displayable: ClassInstanceRef<Displayable> = jvm
            .get_field(
                &this,
                "javax/microedition/lcdui/Display",
                "currentDisplayable",
                "Ljavax/microedition/lcdui/Displayable;",
            )
            .await?;

        if !current_displayable.is_null() {
            let result: JvmResult<()> = jvm
                .invoke_virtual(
                    &current_displayable,
                    "javax/microedition/lcdui/Displayable",
                    "routeKeyEvent",
                    "(II)V",
                    (event_type, code),
                )
                .await;

            if let Err(x) = result {
                Self::handle_exception(jvm, x).await?;
            }
        }

        Ok(())
    }

    #[method]
    async fn handle_alert_timeout(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>, generation: i32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.lcdui.Display::handleAlertTimeout({this:?}, {generation})");

        let current_generation: i32 = jvm.get_field(&this, "javax/microedition/lcdui/Display", "alertGeneration", "I").await?;
        if current_generation != generation {
            return Ok(());
        }

        let current: ClassInstanceRef<Displayable> = jvm
            .get_field(
                &this,
                "javax/microedition/lcdui/Display",
                "currentDisplayable",
                "Ljavax/microedition/lcdui/Displayable;",
            )
            .await?;
        if current.is_null() || !jvm.is_instance(&**current, "javax/microedition/lcdui/Alert") {
            return Ok(());
        }
        let attached_display: ClassInstanceRef<Display> = jvm
            .invoke_virtual(
                &current,
                "javax/microedition/lcdui/Displayable",
                "getDisplay",
                "()Ljavax/microedition/lcdui/Display;",
                (),
            )
            .await?;
        if attached_display.is_null() || attached_display.identity() != this.identity() {
            return Ok(());
        }

        let result: JvmResult<()> = jvm
            .invoke_virtual(&current, "javax/microedition/lcdui/Displayable", "dispatchCommandAt", "(I)V", (0,))
            .await;
        if let Err(error) = result {
            Self::handle_exception(jvm, error).await?;
        }
        Ok(())
    }

    #[method]
    async fn service_repaints(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.lcdui.Display::serviceRepaints({this:?})");

        let pending: bool = jvm.get_field(&this, "javax/microedition/lcdui/Display", "repaintPending", "Z").await?;
        // Called from a paint callback, this would paint again inside the paint; that request waits for the next cycle.
        let painting: bool = jvm.get_field(&this, "javax/microedition/lcdui/Display", "painting", "Z").await?;
        if pending && !painting {
            let _: () = jvm
                .invoke_virtual(&this, "javax/microedition/lcdui/Display", "handlePaintEvent", "()V", ())
                .await?;
        }
        Ok(())
    }

    #[method]
    async fn handle_paint_event(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.lcdui.Display::handlePaintEvent({this:?})");

        jvm.put_field(&this, "javax/microedition/lcdui/Display", "painting", "Z", true).await?;
        let result = Self::paint_current(jvm, context, this.clone()).await;
        jvm.put_field(&this, "javax/microedition/lcdui/Display", "painting", "Z", false).await?;

        result
    }

    async fn paint_current(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        let dirty_bounds = if jvm
            .get_field::<bool>(&this, "javax/microedition/lcdui/Display", "repaintPending", "Z")
            .await?
        {
            let left: i32 = jvm.get_field(&this, "javax/microedition/lcdui/Display", "repaintLeft", "I").await?;
            let top: i32 = jvm.get_field(&this, "javax/microedition/lcdui/Display", "repaintTop", "I").await?;
            let right: i32 = jvm.get_field(&this, "javax/microedition/lcdui/Display", "repaintRight", "I").await?;
            let bottom: i32 = jvm.get_field(&this, "javax/microedition/lcdui/Display", "repaintBottom", "I").await?;
            Some((left, top, right - left, bottom - top))
        } else {
            None
        };
        // Repaints requested during painting belong to the next cycle.
        jvm.put_field(&this, "javax/microedition/lcdui/Display", "repaintPending", "Z", false)
            .await?;
        let current_displayable: ClassInstanceRef<Displayable> = jvm
            .get_field(
                &this,
                "javax/microedition/lcdui/Display",
                "currentDisplayable",
                "Ljavax/microedition/lcdui/Displayable;",
            )
            .await?;
        let screen_graphics: ClassInstanceRef<Graphics> = jvm
            .get_static_field(
                "javax/microedition/lcdui/Display",
                "screenGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        let width: i32 = jvm.get_field(&this, "javax/microedition/lcdui/Display", "width", "I").await?;
        let height: i32 = jvm.get_field(&this, "javax/microedition/lcdui/Display", "height", "I").await?;

        if current_displayable.is_null() {
            let _: () = jvm
                .invoke_virtual(&screen_graphics, "javax/microedition/lcdui/Graphics", "reset", "()V", ())
                .await?;
            let _: () = jvm
                .invoke_virtual(&screen_graphics, "javax/microedition/lcdui/Graphics", "setColor", "(I)V", (WHITE,))
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    &screen_graphics,
                    "javax/microedition/lcdui/Graphics",
                    "fillRect",
                    "(IIII)V",
                    (0, 0, width, height),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(&screen_graphics, "javax/microedition/lcdui/Graphics", "reset", "()V", ())
                .await?;
        } else {
            let notification_result: JvmResult<()> = jvm
                .invoke_virtual(
                    &current_displayable,
                    "javax/microedition/lcdui/Displayable",
                    "notifySizeChanged",
                    "()V",
                    (),
                )
                .await;
            if let Err(error) = notification_result {
                Self::handle_exception(jvm, error).await?;
            }

            let layout = Self::chrome_layout(jvm, context, &current_displayable, width, height).await?;
            let _: () = jvm
                .invoke_virtual(&screen_graphics, "javax/microedition/lcdui/Graphics", "reset", "()V", ())
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    &screen_graphics,
                    "javax/microedition/lcdui/Graphics",
                    "translate",
                    "(II)V",
                    (layout.content_x, layout.content_y),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    &screen_graphics,
                    "javax/microedition/lcdui/Graphics",
                    "setClip",
                    "(IIII)V",
                    (0, 0, layout.content_width, layout.content_height),
                )
                .await?;
            if let Some(bounds) = dirty_bounds {
                jvm.invoke_virtual::<_, ()>(&screen_graphics, "javax/microedition/lcdui/Graphics", "clipRect", "(IIII)V", bounds)
                    .await?;
            }

            let mut result: JvmResult<()> = jvm
                .invoke_virtual(
                    &current_displayable,
                    "javax/microedition/lcdui/Displayable",
                    "handlePaintEvent",
                    "(Ljavax/microedition/lcdui/Graphics;)V",
                    (screen_graphics.clone(),),
                )
                .await;
            let repaint_top = dirty_bounds.map_or(0, |(_, top, _, _)| top);
            if result.is_ok() && repaint_top < INPUT_MODE_HEIGHT {
                result = jvm
                    .invoke_virtual(
                        &current_displayable,
                        "javax/microedition/lcdui/Displayable",
                        "paintIM",
                        "(Ljavax/microedition/lcdui/Graphics;)V",
                        (screen_graphics.clone(),),
                    )
                    .await;
            }
            let _: () = jvm
                .invoke_virtual(&screen_graphics, "javax/microedition/lcdui/Graphics", "reset", "()V", ())
                .await?;

            if let Err(x) = result {
                Self::handle_exception(jvm, x).await?;
            }

            let chrome_result = Self::paint_chrome(jvm, current_displayable, screen_graphics.clone(), &layout).await;
            let _: () = jvm
                .invoke_virtual(&screen_graphics, "javax/microedition/lcdui/Graphics", "reset", "()V", ())
                .await?;
            if let Err(error) = chrome_result {
                Self::handle_exception(jvm, error).await?;
            }
        }

        Self::present(jvm, context).await
    }

    pub async fn flush_image(
        jvm: &Jvm,
        context: &mut WieJvmContext,
        displayable: ClassInstanceRef<Displayable>,
        image: ClassInstanceRef<Image>,
        region: Option<Clip>,
    ) -> JvmResult<()> {
        let display: ClassInstanceRef<Display> = jvm
            .invoke_virtual(
                &displayable,
                "javax/microedition/lcdui/Displayable",
                "getDisplay",
                "()Ljavax/microedition/lcdui/Display;",
                (),
            )
            .await?;
        if display.is_null() || !Self::is_current(jvm, &display, &displayable).await? {
            return Ok(());
        }
        if jvm
            .get_field::<bool>(&displayable, "javax/microedition/lcdui/Displayable", "commandMenuOpen", "Z")
            .await?
        {
            return Ok(());
        }

        let width = jvm.get_field(&display, "javax/microedition/lcdui/Display", "width", "I").await?;
        let height = jvm.get_field(&display, "javax/microedition/lcdui/Display", "height", "I").await?;
        let layout = Self::chrome_layout(jvm, context, &displayable, width, height).await?;
        let bounds = Clip {
            x: 0,
            y: 0,
            width: layout.content_width as u32,
            height: layout.content_height as u32,
        };
        let mut clip = region.map_or(bounds, |region| bounds.intersect(&region));
        if clip.width == 0 || clip.height == 0 {
            return Ok(());
        }
        clip.x += layout.content_x;
        clip.y += layout.content_y;

        // The app can reuse the buffer immediately, even when it flushes from inside paint.
        let screen_image: ClassInstanceRef<Image> = jvm
            .get_static_field("javax/microedition/lcdui/Display", "screenImage", "Ljavax/microedition/lcdui/Image;")
            .await?;
        let source = Image::image(jvm, &image).await?;
        let mut canvas = Image::canvas(jvm, &screen_image).await?;
        canvas.draw(layout.content_x, layout.content_y, source.width(), source.height(), &*source, 0, 0, clip);

        // An active paint will present this image once it has drawn the chrome.
        if jvm
            .get_field::<bool>(&display, "javax/microedition/lcdui/Display", "painting", "Z")
            .await?
        {
            return Ok(());
        }
        Self::present(jvm, context).await
    }

    async fn present(jvm: &Jvm, context: &mut WieJvmContext) -> JvmResult<()> {
        let screen_image: ClassInstanceRef<Image> = jvm
            .get_static_field("javax/microedition/lcdui/Display", "screenImage", "Ljavax/microedition/lcdui/Image;")
            .await?;
        let image = Image::image(jvm, &screen_image).await?;

        let platform = context.system().platform();
        let screen = platform.screen();

        screen.paint(&*image);
        if let Err(error) = jvm.collect_garbage() {
            return Err(jvm.exception("net/wie/WieError", &error.to_string()).await);
        }

        Ok(())
    }

    async fn paint_chrome(
        jvm: &Jvm,
        displayable: ClassInstanceRef<Displayable>,
        graphics: ClassInstanceRef<Graphics>,
        layout: &ChromeLayout,
    ) -> JvmResult<()> {
        if layout.title_height > 0 {
            let _: () = jvm
                .invoke_virtual(
                    &graphics,
                    "javax/microedition/lcdui/Graphics",
                    "setClip",
                    "(IIII)V",
                    (0, 0, layout.content_width, layout.title_height),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(&graphics, "javax/microedition/lcdui/Graphics", "setColor", "(I)V", (TITLE_BACKGROUND,))
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    &graphics,
                    "javax/microedition/lcdui/Graphics",
                    "fillRect",
                    "(IIII)V",
                    (0, 0, layout.content_width, layout.title_height),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(&graphics, "javax/microedition/lcdui/Graphics", "setColor", "(I)V", (WHITE,))
                .await?;
            for (index, line) in layout.title_lines.iter().enumerate() {
                let line = JavaLangString::from_rust_string(jvm, line).await?;
                let _: () = jvm
                    .invoke_virtual(
                        &graphics,
                        "javax/microedition/lcdui/Graphics",
                        "drawString",
                        "(Ljava/lang/String;III)V",
                        (
                            line,
                            TITLE_HORIZONTAL_PADDING,
                            TITLE_VERTICAL_PADDING + index as i32 * FONT_HEIGHT,
                            LEFT_TOP,
                        ),
                    )
                    .await?;
            }
        }

        if layout.ticker_height > 0 {
            let ticker: ClassInstanceRef<Ticker> = jvm
                .invoke_virtual(
                    &displayable,
                    "javax/microedition/lcdui/Displayable",
                    "getTicker",
                    "()Ljavax/microedition/lcdui/Ticker;",
                    (),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    &ticker,
                    "javax/microedition/lcdui/Ticker",
                    "paint",
                    "(Ljavax/microedition/lcdui/Graphics;III)V",
                    (graphics.clone(), layout.content_width, layout.ticker_y, layout.ticker_height),
                )
                .await?;
        }

        if layout.softkey_height > 0 {
            let _: () = jvm
                .invoke_virtual(
                    &displayable,
                    "javax/microedition/lcdui/Displayable",
                    "paintCommands",
                    "(Ljavax/microedition/lcdui/Graphics;III)V",
                    (graphics, layout.content_width, layout.softkey_y, layout.softkey_height),
                )
                .await?;
        }

        Ok(())
    }

    #[method]
    async fn handle_notify_event(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        r#type: i32,
        param1: i32,
        param2: i32,
    ) -> JvmResult<()> {
        tracing::debug!(
            "javax.microedition.lcdui.Display::handleNotifyEvent({this:?}, {}, {param1}, {param2})",
            r#type,
        );

        let current_displayable: ClassInstanceRef<Displayable> = jvm
            .get_field(
                &this,
                "javax/microedition/lcdui/Display",
                "currentDisplayable",
                "Ljavax/microedition/lcdui/Displayable;",
            )
            .await?;

        if !current_displayable.is_null() {
            let result: JvmResult<()> = jvm
                .invoke_virtual(
                    &current_displayable,
                    "javax/microedition/lcdui/Displayable",
                    "handleNotifyEvent",
                    "(III)V",
                    (r#type, param1, param2),
                )
                .await;

            if let Err(x) = result {
                Self::handle_exception(jvm, x).await?;
            }
        }

        Ok(())
    }

    // wie private
    #[method(name = "getScreenGraphics", static)]
    async fn screen_graphics(jvm: &Jvm, _context: &mut WieJvmContext) -> JvmResult<ClassInstanceRef<Graphics>> {
        tracing::debug!("javax.microedition.lcdui.Display::getScreenGraphics()");

        jvm.get_static_field(
            "javax/microedition/lcdui/Display",
            "screenGraphics",
            "Ljavax/microedition/lcdui/Graphics;",
        )
        .await
    }

    async fn handle_exception(jvm: &Jvm, err: JavaError) -> JvmResult<()> {
        let JavaError::JavaException(x) = err;

        if jvm.is_instance(&*x, "java/lang/Error") {
            return Err(JavaError::JavaException(x));
        }

        let string_writer = jvm.new_class("java/io/StringWriter", "()V", ()).await?;
        let print_writer = jvm
            .new_class("java/io/PrintWriter", "(Ljava/io/Writer;)V", (string_writer.clone(),))
            .await?;

        let _: () = jvm
            .invoke_virtual(&x, "java/lang/Throwable", "printStackTrace", "(Ljava/io/PrintWriter;)V", (print_writer,))
            .await?;

        let trace: ClassInstanceRef<JavaString> = jvm
            .invoke_virtual(&string_writer, "java/io/StringWriter", "toString", "()Ljava/lang/String;", [])
            .await?;
        let trace = JavaLangString::to_rust_string(jvm, &trace).await?;

        tracing::warn!("Exception while event handling: {trace}");

        Ok(())
    }

    #[method]
    async fn set_fullscreen(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>, fullscreen: bool) -> JvmResult<()> {
        tracing::debug!("javax.microedition.lcdui.Display::setFullscreen({this:?}, {fullscreen})");

        jvm.put_field(&this, "javax/microedition/lcdui/Display", "isInFullScreenMode", "Z", fullscreen)
            .await?;
        let _: () = jvm
            .invoke_virtual(&this, "javax/microedition/lcdui/Display", "tickerChanged", "()V", ())
            .await?;
        let current: ClassInstanceRef<Displayable> = jvm
            .get_field(
                &this,
                "javax/microedition/lcdui/Display",
                "currentDisplayable",
                "Ljavax/microedition/lcdui/Displayable;",
            )
            .await?;
        if !current.is_null() {
            let _: () = jvm
                .invoke_virtual(&current, "javax/microedition/lcdui/Displayable", "decorationChanged", "()V", ())
                .await?;
        } else {
            let platform = context.system().platform();
            platform.screen().request_redraw().unwrap();
        }

        Ok(())
    }
}

#[cfg(test)]
mod test {
    use alloc::boxed::Box;

    use jvm::{ClassInstanceRef, JavaValue, Jvm, Result as JvmResult, runtime::JavaLangString};
    use jvm_class_proto::{java_class, java_methods};
    use rustjava_runtime::classes::java::lang::String;
    use test_utils::{TestPlatform, run_jvm_test, run_jvm_test_with_system};

    use wie_jvm_support::{WieJavaClassProto, WieJvmContext};
    use wie_util::Result;

    use crate::{
        classes::{
            javax::microedition::lcdui::{Command, CommandListener, Display, Displayable, Graphics, Image},
            net::wie::{EventQueue, KeyboardEventType, MIDPKeyCode},
        },
        get_protos,
    };

    #[java_class(name = "javax/microedition/lcdui/TestViewportScreen", extends = "javax/microedition/lcdui/Screen", public)]
    struct ViewportScreen {
        #[field(public)]
        callbackCount: i32,
        #[field(public)]
        callbackDepth: i32,
        #[field(public)]
        maximumCallbackDepth: i32,
        #[field(public)]
        lastWidth: i32,
        #[field(public)]
        lastHeight: i32,
        #[field(public)]
        mutateOnFirstCallback: bool,
        #[field(public)]
        translateX: i32,
        #[field(public)]
        translateY: i32,
        #[field(public)]
        clipX: i32,
        #[field(public)]
        clipY: i32,
        #[field(public)]
        clipWidth: i32,
        #[field(public)]
        clipHeight: i32,
        #[field(public)]
        keyCount: i32,
        #[field(public)]
        lastKeyType: i32,
        #[field(public)]
        lastKeyCode: i32,
    }
    #[java_class(
        name = "javax/microedition/lcdui/TestRecordingCommandListener",
        implements("javax/microedition/lcdui/CommandListener"),
        public
    )]
    struct RecordingCommandListener {
        #[field(public)]
        text: ClassInstanceRef<String>,
        #[field(public)]
        selectedIndex: i32,
        #[field(public)]
        count: i32,
        #[field(public)]
        lastCommand: ClassInstanceRef<Command>,
        #[field(public)]
        lastDisplayable: ClassInstanceRef<Displayable>,
    }

    #[java_methods]
    impl ViewportScreen {
        #[method(constructor, public)]
        async fn init(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
            jvm.invoke_special(&this, "javax/microedition/lcdui/Screen", "<init>", "()V", ()).await
        }

        #[method(protected)]
        async fn size_changed(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>, width: i32, height: i32) -> JvmResult<()> {
            let callback_count: i32 = jvm
                .get_field(&this, "javax/microedition/lcdui/TestViewportScreen", "callbackCount", "I")
                .await?;
            let callback_depth: i32 = jvm
                .get_field(&this, "javax/microedition/lcdui/TestViewportScreen", "callbackDepth", "I")
                .await?;
            let callback_count = callback_count + 1;
            let callback_depth = callback_depth + 1;

            jvm.put_field(&this, "javax/microedition/lcdui/TestViewportScreen", "callbackCount", "I", callback_count)
                .await?;
            jvm.put_field(&this, "javax/microedition/lcdui/TestViewportScreen", "callbackDepth", "I", callback_depth)
                .await?;
            jvm.put_field(&this, "javax/microedition/lcdui/TestViewportScreen", "lastWidth", "I", width)
                .await?;
            jvm.put_field(&this, "javax/microedition/lcdui/TestViewportScreen", "lastHeight", "I", height)
                .await?;

            let maximum_depth: i32 = jvm
                .get_field(&this, "javax/microedition/lcdui/TestViewportScreen", "maximumCallbackDepth", "I")
                .await?;
            if callback_depth > maximum_depth {
                jvm.put_field(
                    &this,
                    "javax/microedition/lcdui/TestViewportScreen",
                    "maximumCallbackDepth",
                    "I",
                    callback_depth,
                )
                .await?;
            }

            let mutate: bool = jvm
                .get_field(&this, "javax/microedition/lcdui/TestViewportScreen", "mutateOnFirstCallback", "Z")
                .await?;
            if mutate && callback_count == 1 {
                let title = JavaLangString::from_rust_string(jvm, "Changed\ninside callback").await?;
                let _: () = jvm
                    .invoke_virtual(
                        &this,
                        "javax/microedition/lcdui/Displayable",
                        "setTitle",
                        "(Ljava/lang/String;)V",
                        (title,),
                    )
                    .await?;

                let label = JavaLangString::from_rust_string(jvm, "Done").await?;
                let command: ClassInstanceRef<Command> = jvm
                    .new_class("javax/microedition/lcdui/Command", "(Ljava/lang/String;II)V", (label, 4, 0))
                    .await?
                    .into();
                let _: () = jvm
                    .invoke_virtual(
                        &this,
                        "javax/microedition/lcdui/Displayable",
                        "addCommand",
                        "(Ljavax/microedition/lcdui/Command;)V",
                        (command,),
                    )
                    .await?;
            }

            jvm.put_field(
                &this,
                "javax/microedition/lcdui/TestViewportScreen",
                "callbackDepth",
                "I",
                callback_depth - 1,
            )
            .await?;
            Ok(())
        }

        #[method]
        async fn handle_paint_event(
            jvm: &Jvm,
            _context: &mut WieJvmContext,
            this: ClassInstanceRef<Self>,
            graphics: ClassInstanceRef<Graphics>,
        ) -> JvmResult<()> {
            let _: () = jvm
                .invoke_special(
                    &this,
                    "javax/microedition/lcdui/Screen",
                    "handlePaintEvent",
                    "(Ljavax/microedition/lcdui/Graphics;)V",
                    (graphics.clone(),),
                )
                .await?;

            for (field, method) in [
                ("translateX", "getTranslateX"),
                ("translateY", "getTranslateY"),
                ("clipX", "getClipX"),
                ("clipY", "getClipY"),
                ("clipWidth", "getClipWidth"),
                ("clipHeight", "getClipHeight"),
            ] {
                let value: i32 = jvm
                    .invoke_virtual(&graphics, "javax/microedition/lcdui/Graphics", method, "()I", ())
                    .await?;
                jvm.put_field(&this, "javax/microedition/lcdui/TestViewportScreen", field, "I", value)
                    .await?;
            }

            let width: i32 = jvm
                .invoke_virtual(&this, "javax/microedition/lcdui/Displayable", "getWidth", "()I", ())
                .await?;
            let height: i32 = jvm
                .invoke_virtual(&this, "javax/microedition/lcdui/Displayable", "getHeight", "()I", ())
                .await?;

            let _: () = jvm
                .invoke_virtual(&graphics, "javax/microedition/lcdui/Graphics", "setColor", "(I)V", (0xcc1133,))
                .await?;
            let _: () = jvm
                .invoke_virtual(&graphics, "javax/microedition/lcdui/Graphics", "fillRect", "(IIII)V", (-4, -4, 8, 8))
                .await?;
            let _: () = jvm
                .invoke_virtual(&graphics, "javax/microedition/lcdui/Graphics", "setColor", "(I)V", (0x1188cc,))
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    &graphics,
                    "javax/microedition/lcdui/Graphics",
                    "fillRect",
                    "(IIII)V",
                    (width - 2, height - 2, 6, 6),
                )
                .await?;

            Ok(())
        }

        #[method]
        async fn handle_key_event(
            jvm: &Jvm,
            _context: &mut WieJvmContext,
            this: ClassInstanceRef<Self>,
            event_type: i32,
            code: i32,
        ) -> JvmResult<()> {
            let count: i32 = jvm
                .get_field(&this, "javax/microedition/lcdui/TestViewportScreen", "keyCount", "I")
                .await?;
            jvm.put_field(&this, "javax/microedition/lcdui/TestViewportScreen", "keyCount", "I", count + 1)
                .await?;
            jvm.put_field(&this, "javax/microedition/lcdui/TestViewportScreen", "lastKeyType", "I", event_type)
                .await?;
            jvm.put_field(&this, "javax/microedition/lcdui/TestViewportScreen", "lastKeyCode", "I", code)
                .await
        }
    }

    #[java_methods]
    impl RecordingCommandListener {
        #[method(constructor, public)]
        async fn init(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
            jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await
        }

        #[method(public)]
        async fn command_action(
            jvm: &Jvm,
            _context: &mut WieJvmContext,
            this: ClassInstanceRef<Self>,
            command: ClassInstanceRef<Command>,
            displayable: ClassInstanceRef<Displayable>,
        ) -> JvmResult<()> {
            if jvm.is_instance(&**displayable, "javax/microedition/lcdui/List") {
                let selected: i32 = jvm
                    .invoke_virtual(&displayable, "javax/microedition/lcdui/List", "getSelectedIndex", "()I", ())
                    .await?;
                jvm.put_field(
                    &this,
                    "javax/microedition/lcdui/TestRecordingCommandListener",
                    "selectedIndex",
                    "I",
                    selected,
                )
                .await?;
            }
            if jvm.is_instance(&**displayable, "javax/microedition/lcdui/TextBox") {
                let text: ClassInstanceRef<String> = jvm
                    .invoke_virtual(&displayable, "javax/microedition/lcdui/TextBox", "getString", "()Ljava/lang/String;", ())
                    .await?;
                jvm.put_field(
                    &this,
                    "javax/microedition/lcdui/TestRecordingCommandListener",
                    "text",
                    "Ljava/lang/String;",
                    text,
                )
                .await?;
            }
            let count: i32 = jvm
                .get_field(&this, "javax/microedition/lcdui/TestRecordingCommandListener", "count", "I")
                .await?;
            jvm.put_field(&this, "javax/microedition/lcdui/TestRecordingCommandListener", "count", "I", count + 1)
                .await?;
            jvm.put_field(
                &this,
                "javax/microedition/lcdui/TestRecordingCommandListener",
                "lastCommand",
                "Ljavax/microedition/lcdui/Command;",
                command,
            )
            .await?;
            jvm.put_field(
                &this,
                "javax/microedition/lcdui/TestRecordingCommandListener",
                "lastDisplayable",
                "Ljavax/microedition/lcdui/Displayable;",
                displayable,
            )
            .await?;

            Ok(())
        }
    }

    #[java_class(name = "TestInputModeCanvas", extends = "javax/microedition/lcdui/Canvas", public)]
    struct InputModeCanvas {
        #[field(public)]
        inputModePaintCount: i32,
    }

    #[java_methods]
    impl InputModeCanvas {
        #[method(constructor, public)]
        async fn init(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
            jvm.invoke_special(&this, "javax/microedition/lcdui/Canvas", "<init>", "()V", ()).await
        }

        #[method(protected)]
        async fn paint(
            _jvm: &Jvm,
            _context: &mut WieJvmContext,
            _this: ClassInstanceRef<Self>,
            _graphics: ClassInstanceRef<Graphics>,
        ) -> JvmResult<()> {
            Ok(())
        }

        #[method(name = "paintIM", public)]
        async fn paint_im(
            jvm: &Jvm,
            _context: &mut WieJvmContext,
            this: ClassInstanceRef<Self>,
            _graphics: ClassInstanceRef<Graphics>,
        ) -> JvmResult<()> {
            let count: i32 = jvm.get_field(&this, "TestInputModeCanvas", "inputModePaintCount", "I").await?;
            jvm.put_field(&this, "TestInputModeCanvas", "inputModePaintCount", "I", count + 1).await
        }
    }

    fn test_protos() -> Box<[Box<[WieJavaClassProto]>]> {
        Box::new([
            get_protos().into(),
            [
                ViewportScreen::as_proto(),
                RecordingCommandListener::as_proto(),
                InputModeCanvas::as_proto(),
            ]
            .into(),
        ])
    }

    async fn set_title(jvm: &Jvm, screen: &ClassInstanceRef<ViewportScreen>, title: &str) -> JvmResult<()> {
        let title = JavaLangString::from_rust_string(jvm, title).await?;
        jvm.invoke_virtual(
            screen,
            "javax/microedition/lcdui/Displayable",
            "setTitle",
            "(Ljava/lang/String;)V",
            (title,),
        )
        .await
    }

    async fn viewport_height(jvm: &Jvm, screen: &ClassInstanceRef<ViewportScreen>) -> JvmResult<i32> {
        jvm.invoke_virtual(screen, "javax/microedition/lcdui/Displayable", "getHeight", "()I", ())
            .await
    }

    async fn make_command(jvm: &Jvm, label: &str, command_type: i32, priority: i32) -> JvmResult<ClassInstanceRef<Command>> {
        let label = JavaLangString::from_rust_string(jvm, label).await?;
        Ok(jvm
            .new_class(
                "javax/microedition/lcdui/Command",
                "(Ljava/lang/String;II)V",
                (label, command_type, priority),
            )
            .await?
            .into())
    }

    async fn send_key(jvm: &Jvm, display: &ClassInstanceRef<Display>, event_type: KeyboardEventType, key: MIDPKeyCode) -> JvmResult<()> {
        let _: () = jvm
            .invoke_virtual(
                display,
                "javax/microedition/lcdui/Display",
                "handleKeyEvent",
                "(II)V",
                (event_type as i32, key as i32),
            )
            .await?;
        let queue: ClassInstanceRef<EventQueue> = jvm
            .invoke_static("net/wie/EventQueue", "getEventQueue", "()Lnet/wie/EventQueue;", ())
            .await?;
        let _: () = jvm.invoke_virtual(&queue, "net/wie/EventQueue", "dispatchCallbacks", "()V", ()).await?;
        Ok(())
    }

    #[test]
    fn hidden_and_attached_viewports_follow_live_decorations() -> Result<()> {
        run_jvm_test(test_protos(), |jvm| async move {
            let screen: ClassInstanceRef<ViewportScreen> = jvm.new_class("javax/microedition/lcdui/TestViewportScreen", "()V", ()).await?.into();

            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&screen, "javax/microedition/lcdui/Displayable", "getWidth", "()I", ())
                    .await?,
                320
            );
            let undecorated_height = viewport_height(&jvm, &screen).await?;
            assert_eq!(undecorated_height, 240);

            set_title(&jvm, &screen, "One line").await?;
            let one_line_height = viewport_height(&jvm, &screen).await?;
            assert!(one_line_height < undecorated_height);

            set_title(&jvm, &screen, "First line\nSecond line").await?;
            let explicit_newline_height = viewport_height(&jvm, &screen).await?;
            assert!(explicit_newline_height < one_line_height);

            set_title(
                &jvm,
                &screen,
                "A deliberately long title whose words must wrap because the available display width is finite and deterministic",
            )
            .await?;
            let wrapped_height = viewport_height(&jvm, &screen).await?;
            assert!(wrapped_height < one_line_height);

            set_title(&jvm, &screen, "Decorated").await?;
            let title_height = viewport_height(&jvm, &screen).await?;
            let command = make_command(&jvm, "Open", 4, 0).await?;
            let _: () = jvm
                .invoke_virtual(
                    &screen,
                    "javax/microedition/lcdui/Displayable",
                    "addCommand",
                    "(Ljavax/microedition/lcdui/Command;)V",
                    (command.clone(),),
                )
                .await?;
            let fully_decorated_height = viewport_height(&jvm, &screen).await?;
            assert!(fully_decorated_height < title_height);
            assert_eq!(
                jvm.get_field::<i32>(&screen, "javax/microedition/lcdui/TestViewportScreen", "callbackCount", "I")
                    .await?,
                0
            );

            let display: ClassInstanceRef<Display> = jvm.new_class("javax/microedition/lcdui/Display", "()V", ()).await?.into();
            let _: () = jvm
                .invoke_virtual(
                    &display,
                    "javax/microedition/lcdui/Display",
                    "setCurrent",
                    "(Ljavax/microedition/lcdui/Displayable;)V",
                    (screen.clone(),),
                )
                .await?;
            assert_eq!(
                jvm.get_field::<i32>(&screen, "javax/microedition/lcdui/TestViewportScreen", "callbackCount", "I")
                    .await?,
                1
            );
            assert!(
                jvm.invoke_virtual::<_, bool>(&screen, "javax/microedition/lcdui/Displayable", "isShown", "()Z", ())
                    .await?
            );
            assert_eq!(viewport_height(&jvm, &screen).await?, fully_decorated_height);

            let _: () = jvm
                .invoke_virtual(
                    &screen,
                    "javax/microedition/lcdui/Displayable",
                    "removeCommand",
                    "(Ljavax/microedition/lcdui/Command;)V",
                    (command.clone(),),
                )
                .await?;
            assert_eq!(
                jvm.get_field::<i32>(&screen, "javax/microedition/lcdui/TestViewportScreen", "callbackCount", "I")
                    .await?,
                2
            );
            assert_eq!(viewport_height(&jvm, &screen).await?, title_height);
            let _: () = jvm
                .invoke_virtual(
                    &screen,
                    "javax/microedition/lcdui/Displayable",
                    "addCommand",
                    "(Ljavax/microedition/lcdui/Command;)V",
                    (command,),
                )
                .await?;
            assert_eq!(
                jvm.get_field::<i32>(&screen, "javax/microedition/lcdui/TestViewportScreen", "callbackCount", "I")
                    .await?,
                3
            );
            assert_eq!(viewport_height(&jvm, &screen).await?, fully_decorated_height);

            let replacement: ClassInstanceRef<ViewportScreen> = jvm.new_class("javax/microedition/lcdui/TestViewportScreen", "()V", ()).await?.into();
            let _: () = jvm
                .invoke_virtual(
                    &display,
                    "javax/microedition/lcdui/Display",
                    "setCurrent",
                    "(Ljavax/microedition/lcdui/Displayable;)V",
                    (replacement,),
                )
                .await?;
            assert!(
                !jvm.invoke_virtual::<_, bool>(&screen, "javax/microedition/lcdui/Displayable", "isShown", "()Z", ())
                    .await?
            );

            let _: () = jvm
                .invoke_virtual(
                    &screen,
                    "javax/microedition/lcdui/Displayable",
                    "setTitle",
                    "(Ljava/lang/String;)V",
                    (None,),
                )
                .await?;
            let detached_height = viewport_height(&jvm, &screen).await?;
            assert!(detached_height > fully_decorated_height);
            assert_eq!(
                jvm.get_field::<i32>(&screen, "javax/microedition/lcdui/TestViewportScreen", "callbackCount", "I")
                    .await?,
                3
            );

            let _: () = jvm
                .invoke_virtual(
                    &display,
                    "javax/microedition/lcdui/Display",
                    "setCurrent",
                    "(Ljavax/microedition/lcdui/Displayable;)V",
                    (screen.clone(),),
                )
                .await?;
            assert_eq!(
                jvm.get_field::<i32>(&screen, "javax/microedition/lcdui/TestViewportScreen", "callbackCount", "I")
                    .await?,
                4
            );
            assert_eq!(
                jvm.get_field::<i32>(&screen, "javax/microedition/lcdui/TestViewportScreen", "lastHeight", "I")
                    .await?,
                detached_height
            );

            Ok(())
        })
    }

    #[test]
    fn size_changed_coalesces_callback_decoration_mutation() -> Result<()> {
        run_jvm_test(test_protos(), |jvm| async move {
            let screen: ClassInstanceRef<ViewportScreen> = jvm.new_class("javax/microedition/lcdui/TestViewportScreen", "()V", ()).await?.into();
            jvm.put_field(&screen, "javax/microedition/lcdui/TestViewportScreen", "mutateOnFirstCallback", "Z", true)
                .await?;
            let display: ClassInstanceRef<Display> = jvm.new_class("javax/microedition/lcdui/Display", "()V", ()).await?.into();

            let _: () = jvm
                .invoke_virtual(
                    &display,
                    "javax/microedition/lcdui/Display",
                    "setCurrent",
                    "(Ljavax/microedition/lcdui/Displayable;)V",
                    (screen.clone(),),
                )
                .await?;

            assert_eq!(
                jvm.get_field::<i32>(&screen, "javax/microedition/lcdui/TestViewportScreen", "callbackCount", "I")
                    .await?,
                2
            );
            assert_eq!(
                jvm.get_field::<i32>(&screen, "javax/microedition/lcdui/TestViewportScreen", "maximumCallbackDepth", "I")
                    .await?,
                1
            );
            assert_eq!(
                jvm.get_field::<i32>(&screen, "javax/microedition/lcdui/TestViewportScreen", "callbackDepth", "I")
                    .await?,
                0
            );
            assert_eq!(
                jvm.get_field::<i32>(&screen, "javax/microedition/lcdui/TestViewportScreen", "lastWidth", "I")
                    .await?,
                320
            );
            let current_height = viewport_height(&jvm, &screen).await?;
            assert_eq!(
                jvm.get_field::<i32>(&screen, "javax/microedition/lcdui/TestViewportScreen", "lastHeight", "I")
                    .await?,
                current_height
            );
            assert!(current_height < 240);

            Ok(())
        })
    }

    #[test]
    fn repaints_reaching_the_top_rows_paint_the_input_mode() -> Result<()> {
        run_jvm_test(test_protos(), |jvm| async move {
            let canvas: ClassInstanceRef<InputModeCanvas> = jvm.new_class("TestInputModeCanvas", "()V", ()).await?.into();
            let display: ClassInstanceRef<Display> = jvm.new_class("javax/microedition/lcdui/Display", "()V", ()).await?.into();
            let _: () = jvm
                .invoke_virtual(
                    &display,
                    "javax/microedition/lcdui/Display",
                    "setCurrent",
                    "(Ljavax/microedition/lcdui/Displayable;)V",
                    (canvas.clone(),),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(&display, "javax/microedition/lcdui/Display", "handlePaintEvent", "()V", ())
                .await?;

            for (top, expected_count) in [(14, 1), (13, 2)] {
                let _: () = jvm
                    .invoke_virtual(&canvas, "javax/microedition/lcdui/Canvas", "repaint", "(IIII)V", (0, top, 10, 10))
                    .await?;
                let _: () = jvm
                    .invoke_virtual(&canvas, "javax/microedition/lcdui/Canvas", "serviceRepaints", "()V", ())
                    .await?;
                assert_eq!(
                    jvm.get_field::<i32>(&canvas, "TestInputModeCanvas", "inputModePaintCount", "I").await?,
                    expected_count
                );
            }

            Ok(())
        })
    }

    #[test]
    fn screen_paint_uses_content_coordinates_and_renders_chrome_bands() -> Result<()> {
        run_jvm_test(test_protos(), |jvm| async move {
            let screen: ClassInstanceRef<ViewportScreen> = jvm.new_class("javax/microedition/lcdui/TestViewportScreen", "()V", ()).await?.into();
            set_title(
                &jvm,
                &screen,
                "First title line\nA second title line that is long enough to wrap onto another visible title row",
            )
            .await?;
            let command = make_command(&jvm, "Select", 4, 0).await?;
            let _: () = jvm
                .invoke_virtual(
                    &screen,
                    "javax/microedition/lcdui/Displayable",
                    "addCommand",
                    "(Ljavax/microedition/lcdui/Command;)V",
                    (command,),
                )
                .await?;

            let display: ClassInstanceRef<Display> = jvm.new_class("javax/microedition/lcdui/Display", "()V", ()).await?.into();
            let mut graphics: ClassInstanceRef<Graphics> = jvm
                .invoke_static(
                    "javax/microedition/lcdui/Display",
                    "getScreenGraphics",
                    "()Ljavax/microedition/lcdui/Graphics;",
                    (),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(&graphics, "javax/microedition/lcdui/Graphics", "setColor", "(I)V", (0xaa22aa,))
                .await?;
            let _: () = jvm
                .invoke_virtual(&graphics, "javax/microedition/lcdui/Graphics", "fillRect", "(IIII)V", (0, 0, 320, 240))
                .await?;

            let _: () = jvm
                .invoke_virtual(
                    &display,
                    "javax/microedition/lcdui/Display",
                    "setCurrent",
                    "(Ljavax/microedition/lcdui/Displayable;)V",
                    (screen.clone(),),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(&display, "javax/microedition/lcdui/Display", "handlePaintEvent", "()V", ())
                .await?;

            let translate_x: i32 = jvm
                .get_field(&screen, "javax/microedition/lcdui/TestViewportScreen", "translateX", "I")
                .await?;
            let translate_y: i32 = jvm
                .get_field(&screen, "javax/microedition/lcdui/TestViewportScreen", "translateY", "I")
                .await?;
            let clip_width: i32 = jvm
                .get_field(&screen, "javax/microedition/lcdui/TestViewportScreen", "clipWidth", "I")
                .await?;
            let clip_height: i32 = jvm
                .get_field(&screen, "javax/microedition/lcdui/TestViewportScreen", "clipHeight", "I")
                .await?;
            assert_eq!(translate_x, 0);
            assert!(translate_y >= 40, "title newline/wrap must reserve multiple rows");
            assert_eq!(
                jvm.get_field::<i32>(&screen, "javax/microedition/lcdui/TestViewportScreen", "clipX", "I")
                    .await?,
                0
            );
            assert_eq!(
                jvm.get_field::<i32>(&screen, "javax/microedition/lcdui/TestViewportScreen", "clipY", "I")
                    .await?,
                0
            );
            assert_eq!(clip_width, 320);
            assert_eq!(clip_height, viewport_height(&jvm, &screen).await?);

            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&graphics, "javax/microedition/lcdui/Graphics", "getTranslateX", "()I", ())
                    .await?,
                0
            );
            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&graphics, "javax/microedition/lcdui/Graphics", "getTranslateY", "()I", ())
                    .await?,
                0
            );
            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&graphics, "javax/microedition/lcdui/Graphics", "getClipHeight", "()I", ())
                    .await?,
                240
            );
            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&graphics, "javax/microedition/lcdui/Graphics", "getClipWidth", "()I", ())
                    .await?,
                320
            );

            let image_ref = Graphics::image(&jvm, &mut graphics).await?;
            let image = Image::image(&jvm, &image_ref).await?;
            let rgb = |x, y| {
                let color = image.get_pixel(x, y);
                (color.r, color.g, color.b)
            };
            assert_eq!(rgb(0, translate_y), (0xcc, 0x11, 0x33));
            assert_ne!(rgb(0, translate_y - 1), (0xcc, 0x11, 0x33));
            assert_eq!(rgb(319, translate_y + clip_height - 1), (0x11, 0x88, 0xcc));
            assert_eq!(rgb(100, translate_y + 20), (0xff, 0xff, 0xff), "Screen must clear stale content pixels");
            assert_ne!(rgb(319, 0), (0xff, 0xff, 0xff), "title band must be painted in screen coordinates");
            assert_ne!(rgb(319, 0), (0xaa, 0x22, 0xaa), "title band must replace stale pixels");
            assert_ne!(
                rgb(319, translate_y - 1),
                (0xff, 0xff, 0xff),
                "title band must remain outside the content clip"
            );
            assert_ne!(rgb(319, translate_y - 1), (0xaa, 0x22, 0xaa), "title band must replace stale pixels");
            assert_ne!(
                rgb(319, 239),
                (0xff, 0xff, 0xff),
                "softkey band must be painted at the bottom of the screen"
            );
            assert_ne!(rgb(319, 239), (0xaa, 0x22, 0xaa), "softkey band must replace stale pixels");

            let bright_title_pixels = (0..translate_y - 16)
                .flat_map(|y| (0..200).map(move |x| (x, y)))
                .filter(|&(x, y)| {
                    let (r, g, b) = rgb(x, y);
                    r > 200 && g > 200 && b > 200
                })
                .count();
            assert!(bright_title_pixels > 20, "wrapped title rows must contain visible glyph pixels");

            Ok(())
        })
    }

    #[test]
    fn implicit_list_scrolls_and_dispatches_the_focused_choice() -> Result<()> {
        run_jvm_test(test_protos(), |jvm| async move {
            const LIST: &str = "javax/microedition/lcdui/List";
            const DISPLAY: &str = "javax/microedition/lcdui/Display";
            const LISTENER: &str = "javax/microedition/lcdui/TestRecordingCommandListener";
            let title = JavaLangString::from_rust_string(&jvm, "Menu").await?;
            let list = jvm.new_class(LIST, "(Ljava/lang/String;I)V", (title, 3)).await?;
            let listener = jvm.new_class(LISTENER, "()V", ()).await?;
            let _: () = jvm
                .invoke_virtual(
                    &list,
                    LIST,
                    "setCommandListener",
                    "(Ljavax/microedition/lcdui/CommandListener;)V",
                    (listener.clone(),),
                )
                .await?;
            let display: ClassInstanceRef<Display> = jvm.new_class(DISPLAY, "()V", ()).await?.into();
            let _: () = jvm
                .invoke_virtual(
                    &display,
                    DISPLAY,
                    "setCurrent",
                    "(Ljavax/microedition/lcdui/Displayable;)V",
                    (list.clone(),),
                )
                .await?;

            // Only the last entry has text, so its glyphs prove that scrolling exposed that row.
            let viewport_height: i32 = jvm.invoke_virtual(&list, LIST, "getHeight", "()I", ()).await?;
            let tall_image: ClassInstanceRef<Image> = jvm
                .invoke_static(
                    "javax/microedition/lcdui/Image",
                    "createImage",
                    "(II)Ljavax/microedition/lcdui/Image;",
                    (1, viewport_height + 1),
                )
                .await?;
            for index in 0..20 {
                let text = JavaLangString::from_rust_string(&jvm, if index == 19 { "Last entry" } else { "" }).await?;
                let image = if index == 18 { tall_image.clone() } else { None.into() };
                let _: i32 = jvm
                    .invoke_virtual(
                        &list,
                        LIST,
                        "append",
                        "(Ljava/lang/String;Ljavax/microedition/lcdui/Image;)I",
                        (text, image),
                    )
                    .await?;
            }
            let _: () = jvm.invoke_virtual(&list, LIST, "setSelectedIndex", "(IZ)V", (18, true)).await?;
            send_key(&jvm, &display, KeyboardEventType::KeyPressed, MIDPKeyCode::DOWN).await?;
            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&list, LIST, "getSelectedIndex", "()I", ()).await?,
                18,
                "page through the tall row first"
            );
            send_key(&jvm, &display, KeyboardEventType::KeyRepeated, MIDPKeyCode::DOWN).await?;
            let _: () = jvm.invoke_virtual(&display, DISPLAY, "handlePaintEvent", "()V", ()).await?;
            let mut graphics: ClassInstanceRef<Graphics> = jvm
                .invoke_static(DISPLAY, "getScreenGraphics", "()Ljavax/microedition/lcdui/Graphics;", ())
                .await?;
            let image = Graphics::image(&jvm, &mut graphics).await?;
            let pixels = Image::image(&jvm, &image).await?;
            assert!(
                (150..240).any(|y| (16..120).any(|x| {
                    let pixel = pixels.get_pixel(x, y);
                    (pixel.r, pixel.g, pixel.b) == (0x17, 0x21, 0x2b)
                })),
                "last entry text should be visible"
            );
            assert_eq!(jvm.get_field::<i32>(&listener, LISTENER, "count", "I").await?, 0);
            let default: ClassInstanceRef<Command> = jvm.get_static_field(LIST, "SELECT_COMMAND", "Ljavax/microedition/lcdui/Command;").await?;
            let custom = make_command(&jvm, "Open", 8, 1).await?;
            for expected in [&default, &custom] {
                if expected.identity() == custom.identity() {
                    let _: () = jvm
                        .invoke_virtual(
                            &list,
                            LIST,
                            "setSelectCommand",
                            "(Ljavax/microedition/lcdui/Command;)V",
                            (custom.clone(),),
                        )
                        .await?;
                }
                send_key(&jvm, &display, KeyboardEventType::KeyPressed, MIDPKeyCode::FIRE).await?;
                let received: ClassInstanceRef<Command> = jvm
                    .get_field(&listener, LISTENER, "lastCommand", "Ljavax/microedition/lcdui/Command;")
                    .await?;
                let target: ClassInstanceRef<Displayable> = jvm
                    .get_field(&listener, LISTENER, "lastDisplayable", "Ljavax/microedition/lcdui/Displayable;")
                    .await?;
                assert_eq!(received.identity(), expected.identity());
                assert_eq!(target.identity(), list.identity());
                assert_eq!(jvm.get_field::<i32>(&listener, LISTENER, "selectedIndex", "I").await?, 19);
            }
            let _: () = jvm.invoke_virtual(&list, LIST, "deleteAll", "()V", ()).await?;
            send_key(&jvm, &display, KeyboardEventType::KeyPressed, MIDPKeyCode::LEFT_SOFT_KEY).await?;
            assert_eq!(jvm.get_field::<i32>(&listener, LISTENER, "count", "I").await?, 2);
            Ok(())
        })
    }

    #[test]
    fn queued_screen_command_requires_current_screen() -> Result<()> {
        run_jvm_test(test_protos(), |jvm| async move {
            const DISPLAY: &str = "javax/microedition/lcdui/Display";
            const DISPLAYABLE: &str = "javax/microedition/lcdui/Displayable";
            const SCREEN: &str = "javax/microedition/lcdui/TestViewportScreen";
            const LISTENER: &str = "javax/microedition/lcdui/TestRecordingCommandListener";
            const QUEUE: &str = "net/wie/EventQueue";
            let display = jvm.new_class(DISPLAY, "()V", ()).await?;
            let screen = jvm.new_class(SCREEN, "()V", ()).await?;
            let next_screen = jvm.new_class(SCREEN, "()V", ()).await?;
            let listener = jvm.new_class(LISTENER, "()V", ()).await?;
            let command = make_command(&jvm, "Select", 4, 0).await?;
            let queue: ClassInstanceRef<EventQueue> = jvm.invoke_static(QUEUE, "getEventQueue", "()Lnet/wie/EventQueue;", ()).await?;

            let _: () = jvm
                .invoke_virtual(
                    &screen,
                    DISPLAYABLE,
                    "setCommandListener",
                    "(Ljavax/microedition/lcdui/CommandListener;)V",
                    (listener.clone(),),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    &display,
                    DISPLAY,
                    "setCurrent",
                    "(Ljavax/microedition/lcdui/Displayable;)V",
                    (screen.clone(),),
                )
                .await?;

            let mut counts = [0; 2];
            for (count, current) in counts.iter_mut().zip([&screen, &next_screen]) {
                let queued: bool = jvm
                    .invoke_virtual(
                        &screen,
                        DISPLAYABLE,
                        "dispatchCommand",
                        "(Ljavax/microedition/lcdui/Command;)Z",
                        (command.clone(),),
                    )
                    .await?;
                assert!(queued);

                let _: () = jvm
                    .invoke_virtual(
                        &display,
                        DISPLAY,
                        "setCurrent",
                        "(Ljavax/microedition/lcdui/Displayable;)V",
                        (current.clone(),),
                    )
                    .await?;
                let _: () = jvm.invoke_virtual(&queue, QUEUE, "dispatchCallbacks", "()V", ()).await?;
                *count = jvm.get_field::<i32>(&listener, LISTENER, "count", "I").await?;
            }
            assert_eq!(counts, [1, 1]);
            Ok(())
        })
    }

    #[test]
    fn base_displayable_commands_use_direct_softkeys_and_ordered_options() -> Result<()> {
        run_jvm_test(test_protos(), |jvm| async move {
            let screen: ClassInstanceRef<ViewportScreen> = jvm.new_class("javax/microedition/lcdui/TestViewportScreen", "()V", ()).await?.into();
            let listener: ClassInstanceRef<RecordingCommandListener> = jvm
                .new_class("javax/microedition/lcdui/TestRecordingCommandListener", "()V", ())
                .await?
                .into();
            let listener_ref: ClassInstanceRef<CommandListener> = JavaValue::from(listener.clone()).into();
            let _: () = jvm
                .invoke_virtual(
                    &screen,
                    "javax/microedition/lcdui/Displayable",
                    "setCommandListener",
                    "(Ljavax/microedition/lcdui/CommandListener;)V",
                    (listener_ref,),
                )
                .await?;

            let low_priority = make_command(&jvm, "Later", 1, 5).await?;
            let first_tied = make_command(&jvm, "First", 4, 1).await?;
            let second_tied = make_command(&jvm, "Second", 5, 1).await?;
            let back = make_command(&jvm, "Back", 2, 2).await?;
            for command in [&low_priority, &first_tied, &second_tied, &back] {
                let _: () = jvm
                    .invoke_virtual(
                        &screen,
                        "javax/microedition/lcdui/Displayable",
                        "addCommand",
                        "(Ljavax/microedition/lcdui/Command;)V",
                        (command.clone(),),
                    )
                    .await?;
            }

            let display: ClassInstanceRef<Display> = jvm.new_class("javax/microedition/lcdui/Display", "()V", ()).await?.into();
            let _: () = jvm
                .invoke_virtual(
                    &display,
                    "javax/microedition/lcdui/Display",
                    "setCurrent",
                    "(Ljavax/microedition/lcdui/Displayable;)V",
                    (screen.clone(),),
                )
                .await?;

            send_key(&jvm, &display, KeyboardEventType::KeyPressed, MIDPKeyCode::RIGHT_SOFT_KEY).await?;
            assert_eq!(
                jvm.get_field::<i32>(&listener, "javax/microedition/lcdui/TestRecordingCommandListener", "count", "I")
                    .await?,
                1
            );
            let dispatched: ClassInstanceRef<Command> = jvm
                .get_field(
                    &listener,
                    "javax/microedition/lcdui/TestRecordingCommandListener",
                    "lastCommand",
                    "Ljavax/microedition/lcdui/Command;",
                )
                .await?;
            assert_eq!(dispatched.identity(), back.identity());
            let target: ClassInstanceRef<Displayable> = jvm
                .get_field(
                    &listener,
                    "javax/microedition/lcdui/TestRecordingCommandListener",
                    "lastDisplayable",
                    "Ljavax/microedition/lcdui/Displayable;",
                )
                .await?;
            assert_eq!(target.identity(), screen.identity());

            for event_type in [KeyboardEventType::KeyRepeated, KeyboardEventType::KeyReleased] {
                let _: () = jvm
                    .invoke_virtual(
                        &display,
                        "javax/microedition/lcdui/Display",
                        "handleKeyEvent",
                        "(II)V",
                        (event_type as i32, MIDPKeyCode::RIGHT_SOFT_KEY as i32),
                    )
                    .await?;
            }
            assert_eq!(
                jvm.get_field::<i32>(&listener, "javax/microedition/lcdui/TestRecordingCommandListener", "count", "I")
                    .await?,
                1
            );
            assert_eq!(
                jvm.get_field::<i32>(&screen, "javax/microedition/lcdui/TestViewportScreen", "keyCount", "I")
                    .await?,
                0
            );

            send_key(&jvm, &display, KeyboardEventType::KeyPressed, MIDPKeyCode::KEY_NUM1).await?;
            assert_eq!(
                jvm.get_field::<i32>(&screen, "javax/microedition/lcdui/TestViewportScreen", "keyCount", "I")
                    .await?,
                1
            );
            assert_eq!(
                jvm.get_field::<i32>(&screen, "javax/microedition/lcdui/TestViewportScreen", "lastKeyCode", "I")
                    .await?,
                MIDPKeyCode::KEY_NUM1 as i32
            );

            send_key(&jvm, &display, KeyboardEventType::KeyPressed, MIDPKeyCode::LEFT_SOFT_KEY).await?;
            assert_eq!(
                jvm.get_field::<i32>(&listener, "javax/microedition/lcdui/TestRecordingCommandListener", "count", "I")
                    .await?,
                1
            );

            let _: () = jvm
                .invoke_virtual(&display, "javax/microedition/lcdui/Display", "handlePaintEvent", "()V", ())
                .await?;
            let mut graphics: ClassInstanceRef<Graphics> = jvm
                .invoke_static(
                    "javax/microedition/lcdui/Display",
                    "getScreenGraphics",
                    "()Ljavax/microedition/lcdui/Graphics;",
                    (),
                )
                .await?;
            let image_ref = Graphics::image(&jvm, &mut graphics).await?;
            let image = Image::image(&jvm, &image_ref).await?;
            let menu_band_non_white = (160..222)
                .flat_map(|y| (0..160).map(move |x| (x, y)))
                .filter(|&(x, y)| {
                    let color = image.get_pixel(x, y);
                    (color.r, color.g, color.b) != (0xff, 0xff, 0xff)
                })
                .count();
            assert!(menu_band_non_white > 100, "open options menu must render above the softkey bar");

            send_key(&jvm, &display, KeyboardEventType::KeyPressed, MIDPKeyCode::DOWN).await?;
            send_key(&jvm, &display, KeyboardEventType::KeyPressed, MIDPKeyCode::FIRE).await?;
            assert_eq!(
                jvm.get_field::<i32>(&listener, "javax/microedition/lcdui/TestRecordingCommandListener", "count", "I")
                    .await?,
                2
            );
            let dispatched: ClassInstanceRef<Command> = jvm
                .get_field(
                    &listener,
                    "javax/microedition/lcdui/TestRecordingCommandListener",
                    "lastCommand",
                    "Ljavax/microedition/lcdui/Command;",
                )
                .await?;
            assert_eq!(
                dispatched.identity(),
                second_tied.identity(),
                "equal priorities must retain registration order"
            );
            assert_eq!(
                jvm.get_field::<i32>(&screen, "javax/microedition/lcdui/TestViewportScreen", "keyCount", "I")
                    .await?,
                1,
                "menu keys must not leak to the Displayable"
            );

            send_key(&jvm, &display, KeyboardEventType::KeyPressed, MIDPKeyCode::LEFT_SOFT_KEY).await?;
            send_key(&jvm, &display, KeyboardEventType::KeyPressed, MIDPKeyCode::RIGHT_SOFT_KEY).await?;
            assert_eq!(
                jvm.get_field::<i32>(&listener, "javax/microedition/lcdui/TestRecordingCommandListener", "count", "I")
                    .await?,
                2,
                "right softkey must cancel an open menu"
            );

            for command in [&low_priority, &second_tied, &back] {
                let _: () = jvm
                    .invoke_virtual(
                        &screen,
                        "javax/microedition/lcdui/Displayable",
                        "removeCommand",
                        "(Ljavax/microedition/lcdui/Command;)V",
                        (command.clone(),),
                    )
                    .await?;
            }
            send_key(&jvm, &display, KeyboardEventType::KeyPressed, MIDPKeyCode::LEFT_SOFT_KEY).await?;
            assert_eq!(
                jvm.get_field::<i32>(&listener, "javax/microedition/lcdui/TestRecordingCommandListener", "count", "I")
                    .await?,
                3
            );
            let dispatched: ClassInstanceRef<Command> = jvm
                .get_field(
                    &listener,
                    "javax/microedition/lcdui/TestRecordingCommandListener",
                    "lastCommand",
                    "Ljavax/microedition/lcdui/Command;",
                )
                .await?;
            assert_eq!(dispatched.identity(), first_tied.identity());

            Ok(())
        })
    }

    #[test]
    fn text_box_command_reads_host_edit_on_current_screen() -> Result<()> {
        run_jvm_test_with_system(test_protos(), Box::new(TestPlatform::new().with_text_input("가")), |jvm, _| async move {
            const TEXT_BOX: &str = "javax/microedition/lcdui/TextBox";
            const DISPLAY: &str = "javax/microedition/lcdui/Display";
            const LISTENER: &str = "javax/microedition/lcdui/TestRecordingCommandListener";
            let title = JavaLangString::from_rust_string(&jvm, "Name").await?;
            let text = JavaLangString::from_rust_string(&jvm, "A").await?;
            let screen = jvm
                .new_class(TEXT_BOX, "(Ljava/lang/String;Ljava/lang/String;II)V", (title, text, 2, 0))
                .await?;
            let display: ClassInstanceRef<Display> = jvm.new_class(DISPLAY, "()V", ()).await?.into();
            let listener = jvm.new_class(LISTENER, "()V", ()).await?;
            let command = make_command(&jvm, "Apply", 1, 0).await?;
            let _: () = jvm
                .invoke_virtual(&screen, TEXT_BOX, "addCommand", "(Ljavax/microedition/lcdui/Command;)V", (command,))
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    &screen,
                    TEXT_BOX,
                    "setCommandListener",
                    "(Ljavax/microedition/lcdui/CommandListener;)V",
                    (listener.clone(),),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(&display, DISPLAY, "setCurrent", "(Ljavax/microedition/lcdui/Displayable;)V", (screen,))
                .await?;
            let _: () = jvm.invoke_virtual(&display, DISPLAY, "handlePaintEvent", "()V", ()).await?;
            send_key(&jvm, &display, KeyboardEventType::KeyPressed, MIDPKeyCode::FIRE).await?;
            send_key(&jvm, &display, KeyboardEventType::KeyPressed, MIDPKeyCode::LEFT_SOFT_KEY).await?;
            let text: ClassInstanceRef<String> = jvm.get_field(&listener, LISTENER, "text", "Ljava/lang/String;").await?;
            assert_eq!(JavaLangString::to_rust_string(&jvm, &text).await?, "A가");
            Ok(())
        })
    }
}
