use std::{fs::File, io::BufReader, path::Path};

use image::{
    DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits,
    codecs::{png::PngDecoder, webp::WebPDecoder},
};

use crate::{common::image::check_image_file_size, flc};

pub(super) const EXTENSIONS: &[&str] = &["jpg", "jpeg", "jif", "jfi", "png", "webp", "bmp", "qoi"];

/// Compare the primary raster, preserving the decoder's channel layout, precision, alpha and EXIF orientation.
pub(super) fn fingerprint(path: &Path) -> Result<(u32, u32, Vec<u8>), String> {
    let file = File::open(path).map_err(|e| e.to_string())?;
    check_image_file_size(file.metadata().map_err(|e| e.to_string())?.len())?;
    let reader = ImageReader::new(BufReader::new(file))
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    match reader.format() {
        Some(ImageFormat::Png) => {
            let decoder = PngDecoder::with_limits(reader.into_inner(), Limits::default()).map_err(|e| e.to_string())?;
            if decoder.is_apng().map_err(|e| e.to_string())? {
                return Err("Animated PNG is outside the exact still-image comparison".to_owned());
            }
            hash_decoder(decoder)
        }
        Some(ImageFormat::WebP) => {
            let decoder = WebPDecoder::new(reader.into_inner()).map_err(|e| e.to_string())?;
            if decoder.has_animation() {
                return Err("Animated WebP is outside the exact still-image comparison".to_owned());
            }
            hash_decoder(decoder)
        }
        Some(ImageFormat::Jpeg | ImageFormat::Bmp | ImageFormat::Qoi) => {
            hash_decoder(reader.into_decoder().map_err(|e| e.to_string())?)
        }
        _ => Err("Unsupported exact still-image format".to_owned()),
    }
}

fn hash_decoder(mut decoder: impl ImageDecoder) -> Result<(u32, u32, Vec<u8>), String> {
    let mut limits = Limits::default();
    let size = decoder.total_bytes();
    let budget = limits.max_alloc.unwrap_or(u64::MAX);
    // As in ImageReader::decode, the output raster and decoder workspace share one budget.
    limits
        .reserve(size)
        .map_err(|_| flc!("core_image_exact_raster_too_large", size = size, limit = budget))?;
    decoder.set_limits(limits).map_err(|e| e.to_string())?;
    let orientation = decoder.orientation().map_err(|e| e.to_string())?;
    let image = DynamicImage::from_decoder(decoder).map_err(|e| e.to_string())?;
    let mut hash = blake3::Hasher::new();
    hash.update(&image.width().to_le_bytes());
    hash.update(&image.height().to_le_bytes());
    hash.update(&[image.color() as u8, orientation.to_exif()]);
    hash.update(image.as_bytes());
    Ok((image.width(), image.height(), hash.finalize().as_bytes().to_vec()))
}
