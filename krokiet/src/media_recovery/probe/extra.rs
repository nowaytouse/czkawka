use super::{AtomicBool, BTreeSet, Feature, Ordering, Path, Read, Value};

pub(super) fn inspect_tag(group: &str, name: &str, value: &Value, features: &mut BTreeSet<Feature>) {
    match name {
        "ContentIdentifier"
            if matches!(group, "Apple" | "Keys" | "QuickTime" | "ItemList" | "UserData")
                && value.as_str().is_some_and(is_uuid) =>
        {
            features.insert(Feature::MotionPhoto);
        }
        "StillImageTime"
            if (matches!(group, "Keys" | "QuickTime" | "ItemList" | "UserData") || group.starts_with("Track"))
                && !value.is_null() =>
        {
            features.insert(Feature::MotionPhoto);
        }
        "ProfileDescription" if group.starts_with("ICC_Profile") => {
            if let Some(description) = value.as_str() {
                let description = description.trim().to_ascii_lowercase();
                if !description.is_empty() && !description.contains("srgb") {
                    features.insert(Feature::SpecialColor);
                }
            }
        }
        "ColorPrimaries" if matches!(value.as_u64(), Some(9 | 11 | 12)) => {
            features.insert(Feature::SpecialColor);
        }
        _ => {}
    }
}

fn is_uuid(value: &str) -> bool {
    let b = value.as_bytes();
    b.len() == 36
        && b.iter().enumerate().all(|(i, c)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                *c == b'-'
            } else {
                c.is_ascii_hexdigit()
            }
        })
}

pub(super) fn inspect_jxl(
    path: &Path,
    stop: &AtomicBool,
    features: &mut BTreeSet<Feature>,
    alpha: &mut bool,
) -> Result<(), String> {
    use jxl_oxide::{ExtraChannelType, InitializeResult, JxlImage};
    let mut file = std::fs::File::open(path).map_err(|e| format!("cannot open JPEG XL: {e}"))?;
    let mut parser = JxlImage::builder().build_uninit();
    let mut buf = [0_u8; 4096];
    let mut buffered = 0;
    let mut total = 0_usize;
    let image = loop {
        if stop.load(Ordering::Relaxed) {
            return Err("cancelled".into());
        }
        let count = file
            .read(&mut buf[buffered..])
            .map_err(|e| format!("cannot read JPEG XL: {e}"))?;
        if count == 0 {
            return Err("truncated JPEG XL header".into());
        }
        buffered += count;
        total += count;
        if total > 16 * 1024 * 1024 {
            return Err("JPEG XL header exceeds limit".into());
        }
        let consumed = parser
            .feed_bytes(&buf[..buffered])
            .map_err(|e| format!("invalid JPEG XL header: {e}"))?;
        buf.copy_within(consumed..buffered, 0);
        buffered -= consumed;
        match parser.try_init().map_err(|e| format!("invalid JPEG XL header: {e}"))? {
            InitializeResult::Initialized(image) => break image,
            InitializeResult::NeedMoreData(next) => parser = next,
        }
    };
    let metadata = &image.image_header().metadata;
    if metadata.animation.is_some() {
        features.insert(Feature::Animation);
    }
    if metadata.bit_depth.bits_per_sample() > 8 {
        features.insert(Feature::HighBitDepth);
    }
    for channel in &metadata.ec_info {
        if channel.bit_depth.bits_per_sample() > 8 {
            features.insert(Feature::HighBitDepth);
        }
        match channel.ty {
            ExtraChannelType::Alpha { .. } => *alpha = true,
            ExtraChannelType::Depth => {
                features.insert(Feature::Depth);
            }
            _ => {
                features.insert(Feature::AuxiliaryImage);
            }
        }
    }
    if let Some(cicp) = metadata.colour_encoding.cicp() {
        if matches!(cicp[1], 16 | 18) {
            features.insert(Feature::Hdr);
        }
        if matches!(cicp[0], 9 | 11 | 12) {
            features.insert(Feature::SpecialColor);
        }
    }
    if metadata.colour_encoding.want_icc() {
        features.insert(Feature::SpecialColor);
    }
    Ok(())
}
