extern crate std;

use alloc::{string::ToString, vec::Vec};
use std::io::Cursor;

use image::{DynamicImage, codecs::bmp::BmpDecoder};

use wie_backend::{
    canvas::Color,
    render::texture::{Combine, Texture, Wrap},
};

/// Decodes an 8-bit indexed BMP. Palette index 0 is the transparent colour (BAC format 4.2.4.1.3, MascotCapsule
/// user's manual p4): it gets alpha 0, which only the colour key tests.
pub fn decode(data: &[u8]) -> Option<Texture> {
    let decoded = BmpDecoder::new(Cursor::new(data)).and_then(|mut decoder| {
        let palette = decoder.get_palette().map(<[_]>::to_vec).unwrap_or_default();
        decoder.set_indexed_color(true);
        Ok((palette, DynamicImage::from_decoder(decoder)?.into_luma8()))
    });
    let (palette, indices) = match decoded {
        Ok(decoded) => decoded,
        Err(error) => {
            tracing::warn!("Cannot decode texture: {}", error.to_string());
            return None;
        }
    };

    let pixels: Vec<Color> = indices
        .pixels()
        .map(|pixel| {
            let index = pixel.0[0];
            let [r, g, b] = palette[index as usize];
            Color {
                a: if index == 0 { 0 } else { 255 },
                r,
                g,
                b,
            }
        })
        .collect();
    Some(Texture {
        pixels: pixels.into(),
        width: indices.width() as usize,
        height: indices.height() as usize,
        has_color: true,
        has_alpha: true,
        wrap_s: Wrap::Repeat,
        wrap_t: Wrap::Repeat,
        combine: Combine::Modulate,
    })
}
