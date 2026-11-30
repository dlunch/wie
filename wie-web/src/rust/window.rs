use alloc::{sync::Arc, vec::Vec};
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use wasm_bindgen::{Clamped, JsCast};
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement, ImageData};

use wie_backend::{Screen, canvas::Image};
use wie_util::Result;

pub struct WindowImpl {
    canvas: HtmlCanvasElement,
    width: AtomicU32,
    height: AtomicU32,
    should_redraw: Arc<AtomicBool>,
}

unsafe impl Send for WindowImpl {} // XXX We're on wasm, so it's fine
unsafe impl Sync for WindowImpl {}

impl WindowImpl {
    pub fn new(canvas: HtmlCanvasElement, should_redraw: Arc<AtomicBool>) -> Self {
        Self {
            width: AtomicU32::new(canvas.width()),
            height: AtomicU32::new(canvas.height()),
            canvas,
            should_redraw,
        }
    }

    fn resize_canvas(&self, width: u32, height: u32) {
        if self.canvas.width() != width {
            self.canvas.set_width(width);
        }
        if self.canvas.height() != height {
            self.canvas.set_height(height);
        }
    }

    fn paint_frame(&self, image: &dyn Image) {
        let context = self
            .canvas
            .get_context("2d")
            .unwrap()
            .unwrap()
            .dyn_into::<CanvasRenderingContext2d>()
            .unwrap();

        let image_data = image.colors().into_iter().flat_map(|x| [x.r, x.g, x.b, x.a]).collect::<Vec<_>>();
        let data = ImageData::new_with_u8_clamped_array_and_sh(Clamped(&image_data), image.width(), image.height()).unwrap();

        context.put_image_data(&data, 0.0, 0.0).unwrap();
    }
}

impl Screen for WindowImpl {
    fn resize(&self, width: u32, height: u32) -> Result<()> {
        self.width.store(width, Ordering::Relaxed);
        self.height.store(height, Ordering::Relaxed);
        self.resize_canvas(width, height);
        self.request_redraw()
    }

    fn request_redraw(&self) -> Result<()> {
        self.should_redraw.store(true, Ordering::SeqCst);
        Ok(())
    }

    fn paint(&self, image: &dyn Image) {
        self.resize_canvas(self.width(), self.height());
        self.paint_frame(image);
    }

    fn width(&self) -> u32 {
        self.width.load(Ordering::Relaxed)
    }

    fn height(&self) -> u32 {
        self.height.load(Ordering::Relaxed)
    }

    fn menu_size(&self) -> Option<(u32, u32)> {
        let size = (self.width(), self.height());
        let expanded = (size.0.max(176), size.1.max(144));
        (expanded != size && self.canvas.has_attribute("data-expand-menus")).then_some(expanded)
    }

    fn paint_menu(&self, image: &dyn Image) {
        self.resize_canvas(image.width(), image.height());
        self.paint_frame(image);
    }
}
