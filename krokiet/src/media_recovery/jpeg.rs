use std::{
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    path::Path,
};

use jxl_oxide::{InitializeResult, JpegReconstructionStatus, JxlImage};

fn decoder_error(error: &(dyn std::error::Error + Send + Sync + 'static)) -> io::Error {
    let mut cause: &(dyn std::error::Error + 'static) = error;
    loop {
        if let Some(io_error) = cause.downcast_ref::<io::Error>() {
            return io::Error::new(io_error.kind(), error.to_string());
        }
        match cause.source() {
            Some(next) => cause = next,
            None => return io::Error::new(io::ErrorKind::InvalidData, error.to_string()),
        }
    }
}

// Feed through EOF, including boxes after the codestream. The convenience reader
// stops once the image ends and may leave trailing reconstruction metadata unread.
fn decode(mut source: File) -> io::Result<JxlImage> {
    source.seek(SeekFrom::Start(0))?;
    let mut uninitialized = Some(JxlImage::builder().build_uninit());
    let mut image: Option<JxlImage> = None;
    let mut pending = Vec::new();
    let mut chunk = [0u8; 16384];
    loop {
        let count = source.read(&mut chunk)?;
        pending.extend_from_slice(&chunk[..count]);
        if let Some(mut init) = uninitialized.take() {
            let consumed = init.feed_bytes(&pending).map_err(|e| decoder_error(e.as_ref()))?;
            pending.drain(..consumed);
            match init.try_init().map_err(|e| decoder_error(e.as_ref()))? {
                InitializeResult::Initialized(initialized) => image = Some(initialized),
                InitializeResult::NeedMoreData(init) => uninitialized = Some(init),
            }
        }
        if let Some(image) = image.as_mut() {
            let consumed = image.feed_bytes(&pending).map_err(|e| decoder_error(e.as_ref()))?;
            pending.drain(..consumed);
        }
        if count == 0 {
            break;
        }
    }
    let mut image = image.ok_or_else(|| io::Error::new(io::ErrorKind::UnexpectedEof, "incomplete JPEG XL header"))?;
    if !pending.is_empty() || !image.is_loading_done() {
        return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "incomplete JPEG XL input"));
    }
    image.finalize().map_err(|e| decoder_error(e.as_ref()))?;
    Ok(image)
}

fn available(image: &JxlImage) -> io::Result<bool> {
    match image.jpeg_reconstruction_status() {
        JpegReconstructionStatus::Available => Ok(true),
        JpegReconstructionStatus::Unavailable => {
            // Loading the frame headers alone does not prove that pixel data is valid.
            if image.num_loaded_keyframes() == 0 {
                return Err(io::Error::new(io::ErrorKind::InvalidData, "JPEG XL has no keyframes"));
            }
            for frame in 0..image.num_loaded_keyframes() {
                image.render_frame(frame).map_err(|e| decoder_error(e.as_ref()))?;
            }
            Ok(false)
        }
        JpegReconstructionStatus::NeedMoreData => Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "incomplete JPEG reconstruction data",
        )),
        JpegReconstructionStatus::Invalid => Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid JPEG reconstruction data",
        )),
    }
}

pub(super) fn reconstruct(source: File, output: &mut File) -> io::Result<()> {
    let image = decode(source)?;
    if !available(&image)? {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "JPEG XL has no JPEG reconstruction data",
        ));
    }
    image.reconstruct_jpeg(output).map_err(|e| decoder_error(e.as_ref()))
}

pub(super) fn check(path: &Path) -> io::Result<Option<blake3::Hash>> {
    let image = decode(File::open(path)?)?;
    if !available(&image)? {
        return Ok(None);
    }
    let mut hash = blake3::Hasher::new();
    image
        .reconstruct_jpeg(&mut hash)
        .map_err(|e| decoder_error(e.as_ref()))?;
    Ok(Some(hash.finalize()))
}

// Gain map declarations can be present only inside the reversible JPEG stream.
// Inspect its marker prefix without writing a second file beside a backup.
pub(super) fn original_header(source: File, stop: &std::sync::atomic::AtomicBool) -> io::Result<Vec<u8>> {
    struct Prefix<'a> {
        data: Vec<u8>,
        stop: &'a std::sync::atomic::AtomicBool,
    }
    impl io::Write for Prefix<'_> {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            if self.stop.load(std::sync::atomic::Ordering::Relaxed) {
                return Err(io::Error::other("cancelled"));
            }
            let n = bytes.len().min((2 * 1024 * 1024usize).saturating_sub(self.data.len()));
            self.data.extend_from_slice(&bytes[..n]);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let image = decode(source)?;
    let mut header = Prefix { data: Vec::new(), stop };
    image
        .reconstruct_jpeg(&mut header)
        .map_err(|e| decoder_error(e.as_ref()))?;
    Ok(header.data)
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        process::Command,
        sync::atomic::{AtomicU64, Ordering},
    };

    use super::*;

    static NEXT: AtomicU64 = AtomicU64::new(0);

    struct FixtureDir(std::path::PathBuf);
    impl FixtureDir {
        fn new() -> io::Result<Self> {
            let path = std::env::temp_dir().join(format!(
                "pemia-jxl-test-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path)?;
            Ok(Self(path))
        }
        fn path(&self, name: &str) -> std::path::PathBuf {
            self.0.join(name)
        }
    }
    impl Drop for FixtureDir {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).expect("remove synthetic fixture directory");
        }
    }

    fn command(program: &str, args: &[&std::ffi::OsStr]) -> io::Result<()> {
        let output = Command::new(program).args(args).output()?;
        if !output.status.success() {
            return Err(io::Error::other(format!(
                "{program} failed: {}",
                String::from_utf8_lossy(&output.stderr)
            )));
        }
        Ok(())
    }

    #[test]
    fn synthetic_original_and_pixel_jxl() -> io::Result<()> {
        for tool in ["magick", "cjxl"] {
            if Command::new(tool).arg("--version").output().is_err() {
                log::info!("skipping synthetic JPEG XL test: {tool} is unavailable");
                return Ok(());
            }
        }
        let dir = FixtureDir::new()?;
        let isolated =
            std::env::var_os("CZKAWKA_CONFIG_PATH").is_some() && std::env::var_os("CZKAWKA_CACHE_PATH").is_some();
        if isolated {
            czkawka_core::common::config_cache_path::set_config_cache_path("Czkawka", "Krokiet");
        }
        let secure_storage = cfg!(any(target_os = "linux", target_os = "macos"));
        if isolated && !secure_storage {
            let error = super::super::storage::Root::new(&dir.0).unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::Unsupported);
        }
        for (name, progressive, sampling) in [
            ("baseline", false, "2x2"),
            ("progressive420", true, "2x2"),
            ("progressive422", true, "2x1"),
            ("progressive440", true, "1x2"),
        ] {
            let jpg = dir.path(&format!("{name}.jpg"));
            let jxl = jpg.with_extension("jxl");
            let mut args: Vec<&std::ffi::OsStr> = vec![
                "-size".as_ref(),
                "48x32".as_ref(),
                "gradient:red-blue".as_ref(),
                "-sampling-factor".as_ref(),
                sampling.as_ref(),
            ];
            if progressive {
                args.push(std::ffi::OsStr::new("-interlace"));
                args.push(std::ffi::OsStr::new("plane"));
            }
            args.push(jpg.as_os_str());
            command("magick", &args)?;
            let mut original = fs::read(&jpg)?;
            // Insert a valid JPEG comment to exercise preservation of metadata bytes.
            original.splice(
                2..2,
                [
                    0xff, 0xfe, 0x00, 0x0e, b's', b'y', b'n', b't', b'h', b'e', b't', b'i', b'c', b'!', b'!', b'!',
                ],
            );
            // A synthetic Exif orientation tag must survive unchanged too.
            let exif = b"Exif\0\0II\x2a\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0";
            let length = u16::try_from(exif.len() + 2).expect("small Exif fixture").to_be_bytes();
            let mut segment = vec![0xff, 0xe1, length[0], length[1]];
            segment.extend_from_slice(exif);
            original.splice(2..2, segment);
            fs::write(&jpg, &original)?;
            command(
                "cjxl",
                &[jpg.as_os_str(), jxl.as_os_str(), "--lossless_jpeg=1".as_ref()],
            )?;
            assert_eq!(check(&jxl)?, Some(blake3::hash(&original)));
            let result = dir.path(&format!("{name}-restored.jpg"));
            reconstruct(File::open(&jxl)?, &mut File::create(&result)?)?;
            assert_eq!(fs::read(result)?, original);
            let verify = isolated && Command::new("djxl").arg("--version").output().is_ok();
            if verify && !secure_storage {
                let mut input = File::open(&jxl)?;
                super::super::storage::verify_official_jpeg(&mut input, blake3::hash(&original))?;
                assert!(super::super::storage::verify_official_jpeg(&mut input, blake3::hash(b"wrong")).is_err());
                assert_eq!(fs::read(&jpg)?, original);
            }
            if verify && secure_storage {
                let source_dir = dir.path(&format!("{name}-source"));
                let dest_dir = dir.path(&format!("{name}-dest"));
                fs::create_dir(&source_dir)?;
                fs::create_dir(&dest_dir)?;
                fs::copy(&jxl, source_dir.join("image.jxl"))?;
                let source = super::super::storage::Root::new(&source_dir)?;
                let dest = super::super::storage::Root::new(&dest_dir)?;
                let relative = std::path::Path::new("image.jxl");
                let stamp = source.stamp(relative)?;
                source.apply(
                    relative,
                    &stamp,
                    &dest,
                    super::super::storage::Operation::Jpeg(blake3::hash(&original)),
                    &[],
                )?;
                assert_eq!(fs::read(dest_dir.join("image.jpg"))?, original);
                assert!(source_dir.join(relative).exists());
                let rejected_dir = dir.path(&format!("{name}-rejected"));
                fs::create_dir(&rejected_dir)?;
                let rejected = super::super::storage::Root::new(&rejected_dir)?;
                assert!(
                    source
                        .apply(
                            relative,
                            &stamp,
                            &rejected,
                            super::super::storage::Operation::Jpeg(blake3::hash(b"wrong")),
                            &[]
                        )
                        .is_err()
                );
                assert!(!rejected_dir.join("image.jpg").exists());
                assert!(source_dir.join(relative).exists());
            }
            let mut read_only_output = File::open(&jpg)?;
            assert!(reconstruct(File::open(&jxl)?, &mut read_only_output).is_err());
            assert_eq!(fs::read(&jpg)?, original);
            let bytes = fs::read(&jxl)?;
            let broken = dir.path("truncated.jxl");
            fs::write(&broken, &bytes[..bytes.len() / 2])?;
            check(&broken).unwrap_err();
        }
        let png = dir.path("pixel.png");
        let pixel = dir.path("pixel.jxl");
        command(
            "magick",
            &[
                "-size".as_ref(),
                "24x24".as_ref(),
                "gradient:".as_ref(),
                png.as_os_str(),
            ],
        )?;
        command(
            "cjxl",
            &[png.as_os_str(), pixel.as_os_str(), "-d".as_ref(), "0".as_ref()],
        )?;
        assert!(check(&pixel)?.is_none());
        let out = dir.path("not-a-jpeg.jpg");
        assert!(reconstruct(File::open(pixel)?, &mut File::create(&out)?).is_err());
        assert_eq!(fs::metadata(out)?.len(), 0);
        if isolated && secure_storage {
            let source_dir = dir.path("pixel-source");
            let dest_dir = dir.path("pixel-dest");
            fs::create_dir(&source_dir)?;
            fs::create_dir(&dest_dir)?;
            fs::copy(dir.path("pixel.jxl"), source_dir.join("pixel.jxl"))?;
            let source = super::super::storage::Root::new(&source_dir)?;
            let dest = super::super::storage::Root::new(&dest_dir)?;
            let relative = std::path::Path::new("pixel.jxl");
            let stamp = source.stamp(relative)?;
            assert!(
                source
                    .apply(
                        relative,
                        &stamp,
                        &dest,
                        super::super::storage::Operation::Jpeg(blake3::hash(b"wrong")),
                        &[]
                    )
                    .is_err()
            );
            assert!(!dest_dir.join("pixel.jpg").exists());
            assert!(source_dir.join(relative).exists());
        }
        Ok(())
    }
}
