use crate::canvas::Image;

use wie_util::Result;

pub trait Screen: Send + Sync {
    fn resize(&self, width: u32, height: u32) -> Result<()>;
    fn request_redraw(&self) -> Result<()>;
    fn paint(&self, image: &dyn Image);
    fn width(&self) -> u32;
    fn height(&self) -> u32;

    /// Optional viewport for LCDUI menus. Game canvases keep the physical display size.
    fn menu_size(&self) -> Option<(u32, u32)> {
        None
    }

    fn paint_menu(&self, image: &dyn Image) {
        self.paint(image);
    }
}
