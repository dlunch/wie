use alloc::vec::Vec;

use crate::reader::Invalid;

/// The pixel formats of Image2D.
#[derive(Clone, Copy)]
pub enum PixelFormat {
    Alpha = 96,
    Luminance = 97,
    LuminanceAlpha = 98,
    Rgb = 99,
    Rgba = 100,
}

impl TryFrom<i32> for PixelFormat {
    type Error = Invalid;

    fn try_from(value: i32) -> Result<Self, Invalid> {
        let formats = [Self::Alpha, Self::Luminance, Self::LuminanceAlpha, Self::Rgb, Self::Rgba];
        formats.into_iter().find(|&format| format as i32 == value).ok_or(Invalid)
    }
}

impl PixelFormat {
    /// Decodes pixels, or palette indices when there is a palette, to ARGB.
    pub fn decode(self, width: i32, height: i32, pixels: &[u8], palette: Option<&[u8]>) -> Option<Vec<i32>> {
        let bytes_per_color = match self {
            Self::Alpha | Self::Luminance => 1,
            Self::LuminanceAlpha => 2,
            Self::Rgb => 3,
            Self::Rgba => 4,
        };
        let palette = palette.map(|p| &p[..p.len().min(256 * bytes_per_color)]);
        if width <= 0 || height <= 0 || palette.is_some_and(|p| !p.len().is_multiple_of(bytes_per_color)) {
            return None;
        }
        let bytes_per_pixel = if palette.is_none() { bytes_per_color } else { 1 };
        let len = width.checked_mul(height).and_then(|n| n.checked_mul(bytes_per_pixel as i32))?;
        let pixels = pixels.get(..len as usize)?;
        let mut colors = Vec::new();
        for pixel in pixels.chunks_exact(bytes_per_pixel) {
            let pixel = if let Some(palette) = palette {
                let offset = pixel[0] as usize * bytes_per_color;
                // Unspecified entries in a short palette have undefined values.
                palette.get(offset..offset + bytes_per_color).unwrap_or(&[0; 4])
            } else {
                pixel
            };
            let argb = match self {
                Self::Alpha => [pixel[0], 255, 255, 255],
                Self::Luminance => [255, pixel[0], pixel[0], pixel[0]],
                Self::LuminanceAlpha => [pixel[1], pixel[0], pixel[0], pixel[0]],
                Self::Rgb => [255, pixel[0], pixel[1], pixel[2]],
                Self::Rgba => [pixel[3], pixel[0], pixel[1], pixel[2]],
            };
            colors.push(i32::from_be_bytes(argb));
        }
        Some(colors)
    }
}
