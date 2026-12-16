use wie_backend::{
    canvas::{Image, decode_indexed_bmp},
    render::texture::{Combine, Texture, Wrap},
};

/// Decodes an 8-bit indexed BMP. Palette index 0 is the transparent colour (BAC format 4.2.4.1.3, MascotCapsule
/// user's manual p4): it gets alpha 0, which only the colour key tests.
pub fn decode(data: &[u8]) -> Option<Texture> {
    let image = match decode_indexed_bmp(data, 0) {
        Ok(image) => image,
        Err(error) => {
            tracing::warn!("Cannot decode texture: {error}");
            return None;
        }
    };

    Some(Texture {
        pixels: image.colors().into(),
        width: image.width() as usize,
        height: image.height() as usize,
        has_color: true,
        has_alpha: true,
        wrap_s: Wrap::Repeat,
        wrap_t: Wrap::Repeat,
        combine: Combine::Modulate,
    })
}
