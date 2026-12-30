use std::{panic, path::Path};

use image::{DynamicImage, ImageReader};
use imagia::{ColorType, Decode, Encode, Format, Image, Limits, ops::Filter};
// The pure-Rust AVIF decoder is replaced by libheif when the heif feature is enabled.
#[cfg(feature = "heif")]
use imgalifier_avif as _;
use little_exif::{exif_tag::ExifTag, ifd::ExifTagGroup, metadata::Metadata};
use log::{error, trace};
#[cfg(not(feature = "libraw"))]
use rawler::decoders::{Decoder, RawDecodeParams};
#[cfg(not(feature = "libraw"))]
use rawler::imgop::develop::RawDevelop;
#[cfg(not(feature = "libraw"))]
use rawler::rawsource::RawSource;

use crate::{
    common::{
        create_crash_message,
        image_extensions::{HEIC as HEIC_EXTENSIONS, IMAGE_EXTENSIONS, RAW},
    },
    flc,
};

const MAXIMUM_IMAGE_PIXELS: u32 = 2_000_000_000;
const MAXIMUM_IMAGE_FILE_SIZE: u64 = 500 * 1024 * 1024;
const MAXIMUM_DECODED_BYTES: u64 = 8 * 1024 * 1024 * 1024;
const IMAGIA_ISSUES_URL: &str = "https://github.com/qarmin/imagia/issues";

pub fn register_image_decoding_hooks() {
    #[cfg(feature = "heif")]
    libheif_rs::integration::image::register_all_decoding_hooks();
    #[cfg(not(feature = "heif"))]
    imgalifier_heif::register_decoding_hooks();
    #[cfg(not(feature = "heif"))]
    imgalifier_avif::register_decoding_hooks();
    jxl_oxide::integration::register_image_decoding_hook();
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum ImageType {
    Normal,
    Raw,
}

/// Decodes image bytes; rawler applies RAW orientation, while normal images are returned without EXIF rotation.
pub(crate) fn get_dynamic_image_from_bytes(bytes: &[u8], image_type: ImageType) -> Result<DynamicImage, String> {
    match image_type {
        ImageType::Normal => ImageReader::new(std::io::Cursor::new(bytes))
            .with_guessed_format()
            .map_err(|e| e.to_string())?
            .decode()
            .map_err(|e| e.to_string()),
        ImageType::Raw => get_raw_image_from_bytes(bytes),
    }
}

#[cfg(feature = "libraw")]
pub(crate) fn get_raw_image_from_bytes(bytes: &[u8]) -> Result<DynamicImage, String> {
    let processed = libraw::Processor::new()
        .process_8bit(bytes)
        .map_err(|e| format!("Error processing RAW image: {e}"))?;
    let (width, height) = (processed.width(), processed.height());
    let data = processed.to_vec();
    let data_len = data.len();
    let buffer = image::ImageBuffer::from_raw(width, height, data)
        .ok_or_else(|| format!("Cannot create ImageBuffer from raw image with width: {width} and height: {height} and data length: {data_len}"))?;
    Ok(DynamicImage::ImageRgb8(buffer))
}

#[cfg(not(feature = "libraw"))]
pub(crate) fn get_raw_image_from_bytes(bytes: &[u8]) -> Result<DynamicImage, String> {
    decode_raw_source(&RawSource::new_from_slice(bytes))
}

#[cfg(not(feature = "libraw"))]
fn decode_raw_source(raw_source: &RawSource) -> Result<DynamicImage, String> {
    let mut timer = crate::helpers::debug_timer::Timer::new("Rawler");

    let decoder = rawler::get_decoder(raw_source).map_err(|e| e.to_string())?;
    timer.checkpoint("Got decoder");

    let params = RawDecodeParams::default();
    let image = match decoder.full_image(raw_source, &params).ok().flatten() {
        Some(embedded_image) => embedded_image,
        None => develop_raw_image(decoder.as_ref(), raw_source, &params)?,
    };
    timer.checkpoint("Decoded image");

    let orientation = decoder
        .raw_metadata(raw_source, &params)
        .ok()
        .and_then(|metadata| metadata.exif.orientation)
        .and_then(ExifOrientation::from_exif_value);
    let rotated = apply_exif_orientation(image, orientation);

    trace!("{}", timer.report("Everything", false));

    Ok(rotated)
}

#[cfg(not(feature = "libraw"))]
fn develop_raw_image(
    decoder: &dyn Decoder,
    raw_source: &RawSource,
    params: &RawDecodeParams,
) -> Result<DynamicImage, String> {
    let raw_image = decoder
        .raw_image(raw_source, params, false)
        .map_err(|e| e.to_string())?;
    let developed_image = RawDevelop::default()
        .develop_intermediate(&raw_image)
        .map_err(|e| e.to_string())?;
    developed_image
        .to_dynamic_image()
        .ok_or_else(|| "Failed to convert image to DynamicImage".to_string())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExifOrientation {
    Normal,
    MirrorHorizontal,
    Rotate180,
    MirrorVertical,
    MirrorHorizontalAndRotate270CW,
    Rotate90CW,
    MirrorHorizontalAndRotate90CW,
    Rotate270CW,
}

impl ExifOrientation {
    pub(crate) fn from_exif_value(value: u16) -> Option<Self> {
        match value {
            1 => Some(Self::Normal),
            2 => Some(Self::MirrorHorizontal),
            3 => Some(Self::Rotate180),
            4 => Some(Self::MirrorVertical),
            5 => Some(Self::MirrorHorizontalAndRotate270CW),
            6 => Some(Self::Rotate90CW),
            7 => Some(Self::MirrorHorizontalAndRotate90CW),
            8 => Some(Self::Rotate270CW),
            _ => None,
        }
    }
}

pub(crate) fn apply_exif_orientation(image: DynamicImage, orientation: Option<ExifOrientation>) -> DynamicImage {
    match orientation {
        Some(ExifOrientation::Normal) | None => image,
        Some(ExifOrientation::MirrorHorizontal) => image.fliph(),
        Some(ExifOrientation::Rotate180) => image.rotate180(),
        Some(ExifOrientation::MirrorVertical) => image.flipv(),
        Some(ExifOrientation::MirrorHorizontalAndRotate270CW) => image.fliph().rotate270(),
        Some(ExifOrientation::Rotate90CW) => image.rotate90(),
        Some(ExifOrientation::MirrorHorizontalAndRotate90CW) => image.fliph().rotate90(),
        Some(ExifOrientation::Rotate270CW) => image.rotate270(),
    }
}

pub(crate) fn get_rotation_from_exif(path: &str) -> Result<Option<ExifOrientation>, std::io::Error> {
    if let Some(extension) = Path::new(path).extension()
        && HEIC_EXTENSIONS.contains(&extension.to_string_lossy().to_lowercase().as_str())
    {
        return Ok(None); // the HEIF decoder already applies orientation
    }

    let res = panic::catch_unwind(|| {
        let metadata = match Metadata::new_from_path(Path::new(path)) {
            Ok(m) => m,
            Err(e) if e.kind() == std::io::ErrorKind::Unsupported => return Ok(None),
            Err(e) if e.to_string().contains("No EXIF data") => return Ok(None),
            Err(e) if e.to_string().contains("No metadata found") => return Ok(None),
            Err(e) => return Err(e),
        };

        if let Some(ExifTag::Orientation(values)) = metadata.get_tag_by_hex(0x0112, Some(ExifTagGroup::GENERIC)).next()
            && let Some(&value) = values.first()
        {
            return Ok(ExifOrientation::from_exif_value(value));
        }
        Ok(None)
    });

    res.unwrap_or_else(|_| {
        let message = create_crash_message("little-exif", path, "https://github.com/TechnikTobi/little_exif");
        error!("{message}");
        Err(std::io::Error::other("Panic in get_rotation_from_exif"))
    })
}

pub struct LoadedImage {
    pub image: Image,
    pub original_width: u32,
    pub original_height: u32,
}

impl std::fmt::Debug for LoadedImage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LoadedImage")
            .field("original_width", &self.original_width)
            .field("original_height", &self.original_height)
            .field(
                "image",
                &format!(
                    "{:?} image {}x{}",
                    self.image.color(),
                    self.image.width(),
                    self.image.height()
                ),
            )
            .finish()
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ImgResizeOptions {
    pub max_width: u32,
    pub max_height: u32,
}

fn decode_limits() -> Limits {
    Limits {
        max_pixels: u64::from(MAXIMUM_IMAGE_PIXELS),
        max_bytes: MAXIMUM_DECODED_BYTES,
        ..Limits::default()
    }
}

fn format_of(bytes: &[u8], path: &Path) -> Option<Format> {
    Format::detect(bytes).or_else(|| Format::from_extension(path.extension()?.to_str()?))
}

pub(crate) fn check_image_file_size(size: u64) -> Result<(), String> {
    if size > MAXIMUM_IMAGE_FILE_SIZE {
        let limit_mb = MAXIMUM_IMAGE_FILE_SIZE / 1024 / 1024;
        Err(flc!("core_image_file_too_large", size = size, limit = limit_mb))
    } else {
        Ok(())
    }
}

fn check_file_size(path: &str) -> Result<(), String> {
    if let Ok(meta) = std::fs::metadata(path) {
        check_image_file_size(meta.len())?;
    }
    Ok(())
}

fn read_image_file(path: &str) -> Result<Vec<u8>, String> {
    check_file_size(path)?;
    imagia::read_file(path, MAXIMUM_IMAGE_FILE_SIZE).map_err(|e| e.to_string())
}

fn decode_bytes(bytes: &[u8], path: &Path, strict: bool) -> Result<Image, String> {
    if bytes.starts_with(b"farbfeld") {
        return decode_farbfeld(bytes, None).map(|loaded| loaded.image);
    }
    let mut decode = Decode::new(bytes)
        .limits(decode_limits())
        .threads(1)
        .orient(true)
        .raw_preview(true)
        .strict(strict);
    if let Some(format) = format_of(bytes, path) {
        decode = decode.format(format);
    }
    decode.run().map_err(|e| e.to_string())
}

fn check_image_size(image: &Image, path: &str) -> Result<(), String> {
    if image.width() == 0 || image.height() == 0 {
        return Err(flc!("core_image_zero_dimensions", path = path));
    }
    if u64::from(image.width()) * u64::from(image.height()) > u64::from(MAXIMUM_IMAGE_PIXELS) {
        return Err(flc!(
            "core_image_too_large",
            width = image.width(),
            height = image.height(),
            max = MAXIMUM_IMAGE_PIXELS
        ));
    }
    Ok(())
}

// imagia 0.3 dropped Farbfeld. Keep the full 16-bit channels through the image decoder.
fn decode_farbfeld(bytes: &[u8], opts: Option<ImgResizeOptions>) -> Result<LoadedImage, String> {
    use image::{ImageDecoder, codecs::farbfeld::FarbfeldDecoder};
    let decoder = FarbfeldDecoder::new(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
    let (original_width, original_height) = decoder.dimensions();
    let pixels = u64::from(original_width) * u64::from(original_height);
    if pixels == 0
        || pixels > u64::from(MAXIMUM_IMAGE_PIXELS)
        || decoder.total_bytes() > MAXIMUM_DECODED_BYTES
        || decoder.total_bytes() != bytes.len() as u64 - 16
    {
        return Err("Invalid Farbfeld dimensions or payload length".into());
    }
    let mut img = DynamicImage::from_decoder(decoder).map_err(|e| e.to_string())?;
    if let Some(opts) = opts {
        img = img.thumbnail(opts.max_width, opts.max_height);
    }
    let image = Image::from_u16(
        img.width(),
        img.height(),
        16,
        ColorType::Rgba,
        img.into_rgba16().into_raw(),
    )
    .map_err(|e| e.to_string())?;
    Ok(LoadedImage {
        image,
        original_width,
        original_height,
    })
}

fn load_image(path: &str, opts: Option<ImgResizeOptions>) -> Result<LoadedImage, String> {
    let ext = Path::new(path)
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    let raw = RAW.contains(&ext.as_str());
    if (raw && cfg!(feature = "libraw"))
        || (HEIC_EXTENSIONS.contains(&ext.as_str()) && cfg!(feature = "heif"))
        || (ext == "avif" && cfg!(any(feature = "libavif", feature = "heif")))
    {
        let data = read_image_file(path)?;
        let kind = if raw { ImageType::Raw } else { ImageType::Normal };
        let img = get_dynamic_image_from_bytes(&data, kind)?;
        let img = apply_exif_orientation(img, get_rotation_from_exif(path).unwrap_or_default());
        let (original_width, original_height) = (img.width(), img.height());
        let img = if let Some(opts) = opts {
            img.thumbnail(opts.max_width, opts.max_height)
        } else {
            img
        };
        let image = Image::from_u8(img.width(), img.height(), ColorType::Rgba, img.into_rgba8().into_raw())
            .map_err(|e| e.to_string())?;
        check_image_size(&image, path)?;
        return Ok(LoadedImage {
            image,
            original_width,
            original_height,
        });
    }
    if let Some(opts) = opts {
        if ext == "ff" {
            return decode_farbfeld(&read_image_file(path)?, Some(opts));
        }
        check_file_size(path)?;
        let thumbnail = imagia::thumbnail_file(path, opts.max_width, opts.max_height).map_err(|e| e.to_string())?;
        check_image_size(&thumbnail.image, path)?;
        return Ok(LoadedImage {
            image: thumbnail.image,
            original_width: thumbnail.original_width,
            original_height: thumbnail.original_height,
        });
    }

    let bytes = read_image_file(path)?;
    let image = decode_bytes(&bytes, Path::new(path), false)?;
    check_image_size(&image, path)?;
    Ok(LoadedImage {
        original_width: image.width(),
        original_height: image.height(),
        image,
    })
}

pub fn load_image_from_path(path: &str, opts: Option<ImgResizeOptions>) -> Result<LoadedImage, String> {
    trace!("decoding file \"{path}\"");

    panic::catch_unwind(|| load_image(path, opts).map_err(|e| flc!("core_image_open_failed", path = path, reason = e)))
        .unwrap_or_else(|_| {
            let message = create_crash_message("imagia", path, IMAGIA_ISSUES_URL);
            error!("{message}");
            Err(message)
        })
}

/// Fails on everything the decoders normally tolerate (cut data, bad checksums, trailing garbage).
pub fn check_image_decodes_strictly(path: &str) -> Result<(), String> {
    panic::catch_unwind(|| {
        let bytes = read_image_file(path)?;
        let image = decode_bytes(&bytes, Path::new(path), true)?;
        if image.width() == 0 || image.height() == 0 {
            return Err("Image has zero width or height".to_string());
        }
        Ok(())
    })
    .unwrap_or_else(|_| Err(create_crash_message("imagia", path, IMAGIA_ISSUES_URL)))
}

pub fn encode_rgba_as_png(rgba: Vec<u8>, width: u32, height: u32) -> Result<Vec<u8>, String> {
    Image::from_u8(width, height, ColorType::Rgba, rgba)
        .and_then(|image| image.encode(Encode::Png))
        .map_err(|e| e.to_string())
}

pub fn decode_png_as_rgba(bytes: &[u8]) -> Result<(Vec<u8>, u32, u32), String> {
    let image = Decode::new(bytes)
        .format(Format::Png)
        .limits(decode_limits())
        .threads(1)
        .run()
        .map_err(|e| e.to_string())?;
    let (width, height) = (image.width(), image.height());
    Ok((image.into_rgba8(), width, height))
}

pub fn resize_image_exact(image: &Image, width: u32, height: u32, filter: Filter) -> Image {
    image.resize(width, height, filter).unwrap_or_else(|_| image.clone())
}

pub fn check_if_can_display_image(path: &str) -> bool {
    let Some(extension) = Path::new(path).extension() else {
        return false;
    };
    let extension_str = extension.to_string_lossy().to_lowercase();
    IMAGE_EXTENSIONS.contains(&extension_str.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn farbfeld_full_thumbnail_and_strict() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sample.ff");
        let name = path.to_str().unwrap();
        let mut bytes = b"farbfeld\0\0\0\x02\0\0\0\x01".to_vec();
        bytes.extend_from_slice(&[255; 16]);
        std::fs::write(&path, &bytes).unwrap();
        check_image_decodes_strictly(name).unwrap();
        assert_eq!(load_image_from_path(name, None).unwrap().image.width(), 2);
        let thumb = load_image_from_path(
            name,
            Some(ImgResizeOptions {
                max_width: 1,
                max_height: 1,
            }),
        )
        .unwrap();
        assert_eq!((thumb.original_width, thumb.image.width()), (2, 1));
        bytes.pop();
        std::fs::write(&path, bytes).unwrap();
        assert!(check_image_decodes_strictly(name).is_err());
    }

    #[test]
    fn test_exif_orientation_values() {
        assert_eq!(ExifOrientation::from_exif_value(1), Some(ExifOrientation::Normal));
        assert_eq!(ExifOrientation::from_exif_value(6), Some(ExifOrientation::Rotate90CW));
        assert_eq!(ExifOrientation::from_exif_value(8), Some(ExifOrientation::Rotate270CW));
        assert_eq!(ExifOrientation::from_exif_value(0), None);
        assert_eq!(ExifOrientation::from_exif_value(9), None);
    }

    #[test]
    fn test_apply_exif_orientation_swaps_dimensions_only_for_quarter_turns() {
        let image = DynamicImage::new_rgb8(4, 2);
        for (orientation, expected) in [
            (None, (4, 2)),
            (Some(ExifOrientation::Normal), (4, 2)),
            (Some(ExifOrientation::MirrorHorizontal), (4, 2)),
            (Some(ExifOrientation::Rotate180), (4, 2)),
            (Some(ExifOrientation::MirrorVertical), (4, 2)),
            (Some(ExifOrientation::Rotate90CW), (2, 4)),
            (Some(ExifOrientation::Rotate270CW), (2, 4)),
            (Some(ExifOrientation::MirrorHorizontalAndRotate90CW), (2, 4)),
            (Some(ExifOrientation::MirrorHorizontalAndRotate270CW), (2, 4)),
        ] {
            let rotated = apply_exif_orientation(image.clone(), orientation);
            assert_eq!((rotated.width(), rotated.height()), expected, "{orientation:?}");
        }
    }

    #[test]
    fn test_apply_exif_orientation_moves_pixels() {
        let mut image = image::RgbImage::new(2, 1);
        image.put_pixel(0, 0, image::Rgb([255, 0, 0]));
        image.put_pixel(1, 0, image::Rgb([0, 0, 255]));
        let image = DynamicImage::ImageRgb8(image);

        let mirrored = apply_exif_orientation(image.clone(), Some(ExifOrientation::MirrorHorizontal)).to_rgb8();
        assert_eq!(mirrored.get_pixel(0, 0).0, [0, 0, 255]);
        assert_eq!(mirrored.get_pixel(1, 0).0, [255, 0, 0]);

        let rotated = apply_exif_orientation(image, Some(ExifOrientation::Rotate90CW)).to_rgb8();
        assert_eq!(rotated.get_pixel(0, 0).0, [255, 0, 0]);
        assert_eq!(rotated.get_pixel(0, 1).0, [0, 0, 255]);
    }

    #[test]
    fn test_avif_decodes_fixture() {
        register_image_decoding_hooks();
        let image =
            get_dynamic_image_from_bytes(include_bytes!("test_assets/test_3x3.avif"), ImageType::Normal).unwrap();
        assert_eq!((image.width(), image.height()), (3, 3));
    }

    #[cfg(feature = "heif")]
    #[test]
    fn test_native_heif_decodes_fixture() {
        register_image_decoding_hooks();
        let image =
            get_dynamic_image_from_bytes(include_bytes!("test_assets/test_3x3.heic"), ImageType::Normal).unwrap();
        assert_eq!((image.width(), image.height()), (3, 3));
    }

    #[cfg(feature = "libraw")]
    #[test]
    fn test_native_raw_decodes_fixture() {
        let image = get_dynamic_image_from_bytes(include_bytes!("test_assets/test_raw.dng"), ImageType::Raw).unwrap();
        assert!(image.width() > 0 && image.height() > 0);
    }

    #[test]
    fn test_raw_decoding_of_invalid_data_returns_error() {
        get_raw_image_from_bytes(b"not a raw image").unwrap_err();
    }

    const TEST_NORMAL_IMAGE: &str = "test_resources/images/normal.jpg";
    const TEST_ROTATED_IMAGE: &str = "test_resources/images/rotated.jpg";

    #[test]
    fn test_image_loading_and_exif_rotation() {
        let normal = load_image_from_path(TEST_NORMAL_IMAGE, None).unwrap();
        let rotated = load_image_from_path(TEST_ROTATED_IMAGE, None).unwrap();
        assert!(normal.image.width() > 0 && normal.image.height() > 0);
        assert!(rotated.image.width() > 0 && rotated.image.height() > 0);

        let raw_rotated = imagia::decode(&std::fs::read(TEST_ROTATED_IMAGE).unwrap()).unwrap();
        let orientation = imagia::read_exif(&std::fs::read(TEST_ROTATED_IMAGE).unwrap())
            .unwrap()
            .and_then(|exif| exif.orientation());
        if matches!(orientation, Some(5..=8)) {
            assert_eq!(rotated.image.width(), raw_rotated.height());
            assert_eq!(rotated.image.height(), raw_rotated.width());
        }
    }

    #[test]
    fn test_loading_with_resize_keeps_aspect_and_reports_original_size() {
        let full = load_image_from_path(TEST_NORMAL_IMAGE, None).unwrap();
        let small = load_image_from_path(
            TEST_NORMAL_IMAGE,
            Some(ImgResizeOptions {
                max_width: 32,
                max_height: 32,
            }),
        )
        .unwrap();
        assert!(small.image.width() <= 32 && small.image.height() <= 32);
        assert_eq!(
            (small.original_width, small.original_height),
            (full.image.width(), full.image.height())
        );
    }

    #[test]
    fn test_resize_image_exact() {
        let image = Image::from_u8(4, 4, ColorType::Rgb, vec![100; 4 * 4 * 3]).unwrap();
        let resized = resize_image_exact(&image, 2, 3, Filter::Lanczos3);
        assert_eq!((resized.width(), resized.height()), (2, 3));
    }

    #[test]
    fn test_strict_check_accepts_valid_and_rejects_truncated_files() {
        check_image_decodes_strictly(TEST_NORMAL_IMAGE).unwrap();

        let mut bytes = std::fs::read(TEST_NORMAL_IMAGE).unwrap();
        bytes.truncate(bytes.len() / 2);
        let dir = tempfile::TempDir::new().unwrap();
        let truncated = dir.path().join("truncated.jpg");
        std::fs::write(&truncated, bytes).unwrap();
        check_image_decodes_strictly(&truncated.to_string_lossy()).unwrap_err();
    }

    #[test]
    fn test_png_round_trip_keeps_rgba_pixels() {
        let rgba = vec![1, 2, 3, 255, 10, 20, 30, 128];
        let png = encode_rgba_as_png(rgba.clone(), 2, 1).unwrap();
        assert_eq!(decode_png_as_rgba(&png).unwrap(), (rgba, 2, 1));
    }

    #[test]
    fn test_check_if_can_display_image() {
        assert!(check_if_can_display_image("test.jpg"));
        assert!(check_if_can_display_image("test.png"));
        assert!(check_if_can_display_image("test.webp"));
        assert!(check_if_can_display_image("test.jxl"));
        assert!(check_if_can_display_image("test.cr2"));
        assert!(check_if_can_display_image("test.dng"));
        assert!(check_if_can_display_image("test.JPG"));

        assert!(!check_if_can_display_image("test.txt"));
        assert!(!check_if_can_display_image("test.mp4"));
        assert!(!check_if_can_display_image("test"));
    }

    #[test]
    fn test_loading_netpbm_file() {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("tiny.ppm");
        std::fs::write(&path, [b"P6\n2 1\n255\n".as_slice(), &[255, 0, 0, 0, 255, 0]].concat()).unwrap();
        let loaded = load_image_from_path(path.to_str().unwrap(), None).unwrap();
        assert_eq!((loaded.image.width(), loaded.image.height()), (2, 1));
    }

    #[test]
    fn test_error_handling() {
        load_image_from_path("nonexistent.jpg", None).unwrap_err();
        check_image_decodes_strictly("nonexistent.jpg").unwrap_err();
    }
}
