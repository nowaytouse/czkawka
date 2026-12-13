use std::{
    fs::File,
    io::{Seek, SeekFrom},
};

use super::{AtomicBool, BTreeSet, Feature, Ordering, Path, Read};

pub(super) fn inspect_container(
    path: &Path,
    features: &mut BTreeSet<Feature>,
    alpha: &mut bool,
    stop: &AtomicBool,
) -> Result<(), String> {
    let mut file = File::open(path).map_err(|e| format!("cannot open media: {e}"))?;
    let len = file.metadata().map_err(|e| format!("cannot inspect media: {e}"))?.len();
    let mut signature = [0; 12];
    if file
        .read(&mut signature)
        .map_err(|e| format!("cannot read media: {e}"))?
        < 12
    {
        return Err("unreadable or truncated media".into());
    }
    if signature.starts_with(b"\xff\xd8") {
        file.rewind().map_err(|e| e.to_string())?;
        inspect_jpeg(&mut std::io::BufReader::new(file), features, stop)?;
    } else if &signature[..8] == b"\x89PNG\r\n\x1a\n" {
        scan_png(&mut file, len, features, alpha, stop)?;
    } else if &signature[..4] == b"RIFF" && &signature[8..] == b"WEBP" {
        scan_webp(&mut file, len, features, alpha, stop)?;
    } else if &signature[4..8] == b"JXL " || &signature[4..8] == b"ftyp" {
        scan_boxes(&mut file, 0, len, 0, features, alpha, stop)?;
    }
    Ok(())
}

fn scan_png(
    file: &mut File,
    len: u64,
    features: &mut BTreeSet<Feature>,
    alpha: &mut bool,
    stop: &AtomicBool,
) -> Result<(), String> {
    let mut pos = 8;
    while pos + 12 <= len {
        check_stop(stop)?;
        let h = read_at(file, pos, 8)?;
        let size = u32::from_be_bytes(h[..4].try_into().map_err(|_| "invalid PNG")?) as u64;
        let end = pos
            .checked_add(size + 12)
            .filter(|end| *end <= len)
            .ok_or("truncated PNG chunk")?;
        match &h[4..8] {
            b"IHDR" if size == 13 => {
                let p = read_at(file, pos + 8, 10)?;
                if p[8] > 8 {
                    features.insert(Feature::HighBitDepth);
                }
                if matches!(p[9], 4 | 6) {
                    *alpha = true;
                }
            }
            b"tRNS" => *alpha = true,
            b"acTL" if size == 8 => {
                let p = read_at(file, pos + 8, 4)?;
                if u32::from_be_bytes(p.try_into().map_err(|_| "invalid APNG")?) > 1 {
                    features.insert(Feature::Animation);
                }
            }
            b"sTER" => {
                features.insert(Feature::Spatial);
            }
            b"cLLI" | b"mDCV" => {
                features.insert(Feature::Hdr);
            }
            b"cICP" if size == 4 => {
                let cicp = read_at(file, pos + 8, 4)?;
                if matches!(cicp[1], 16 | 18) {
                    features.insert(Feature::Hdr);
                }
                if matches!(cicp[0], 9 | 11 | 12) {
                    features.insert(Feature::SpecialColor);
                }
            }
            _ => {}
        }
        pos = end;
    }
    Ok(())
}

fn scan_webp(
    file: &mut File,
    len: u64,
    features: &mut BTreeSet<Feature>,
    alpha: &mut bool,
    stop: &AtomicBool,
) -> Result<(), String> {
    let mut pos = 12;
    while pos + 8 <= len {
        check_stop(stop)?;
        let h = read_at(file, pos, 8)?;
        let size = u32::from_le_bytes(h[4..8].try_into().map_err(|_| "invalid WebP")?) as u64;
        let end = pos
            .checked_add(8 + size + (size & 1))
            .filter(|end| *end <= len)
            .ok_or("truncated WebP chunk")?;
        match &h[..4] {
            b"VP8X" if size >= 1 => {
                let flags = read_at(file, pos + 8, 1)?[0];
                if flags & 0x10 != 0 {
                    *alpha = true;
                }
                if flags & 0x02 != 0 {
                    features.insert(Feature::Animation);
                }
            }
            b"ALPH" => *alpha = true,
            _ => {}
        }
        pos = end;
    }
    Ok(())
}

fn scan_boxes(
    file: &mut File,
    start: u64,
    end: u64,
    depth: u8,
    features: &mut BTreeSet<Feature>,
    alpha: &mut bool,
    stop: &AtomicBool,
) -> Result<(), String> {
    if depth > 12 {
        return Err("media box nesting too deep".into());
    }
    let mut pos = start;
    while pos + 8 <= end {
        check_stop(stop)?;
        let h = read_at(file, pos, 8)?;
        let short = u32::from_be_bytes(h[..4].try_into().map_err(|_| "invalid media box")?) as u64;
        let (size, header) = if short == 1 {
            (
                u64::from_be_bytes(read_at(file, pos + 8, 8)?.try_into().map_err(|_| "invalid media box")?),
                16,
            )
        } else if short == 0 {
            (end - pos, 8)
        } else {
            (short, 8)
        };
        let next = pos
            .checked_add(size)
            .filter(|n| size >= header && *n <= end)
            .ok_or("truncated media box")?;
        let payload = pos + header;
        match &h[4..8] {
            b"auxC" if next >= payload + 5 => {
                let bytes = read_at(file, payload + 4, (next - payload - 4).min(512) as usize)?;
                let text = String::from_utf8_lossy(&bytes).to_ascii_lowercase();
                if text.contains("alpha") {
                    *alpha = true;
                } else if text.contains("depth") || text.contains("disparity") {
                    features.insert(Feature::Depth);
                } else if text.contains("gain") || text.contains("hdr") {
                    features.insert(Feature::GainMap);
                } else {
                    features.insert(Feature::AuxiliaryImage);
                }
            }
            b"jbrd" if depth == 0 => {
                let bytes = super::super::jpeg::original_header(file.try_clone().map_err(|e| e.to_string())?, stop)
                    .map_err(|e| format!("Cannot inspect embedded JPEG: {e}"))?;
                inspect_jpeg(&mut bytes.as_slice(), features, stop)?;
            }
            b"jhgm" => {
                features.insert(Feature::GainMap);
            }
            b"brob" if next >= payload + 4 => {
                if read_at(file, payload, 4)? == b"jhgm" {
                    features.insert(Feature::GainMap);
                }
            }
            b"mdcv" | b"clli" => {
                features.insert(Feature::Hdr);
            }
            b"colr" if next >= payload + 10 => {
                let colr = read_at(file, payload, 10)?;
                if matches!(&colr[..4], b"nclx" | b"nclc") {
                    if matches!(u16::from_be_bytes([colr[6], colr[7]]), 16 | 18) {
                        features.insert(Feature::Hdr);
                    }
                    if matches!(u16::from_be_bytes([colr[4], colr[5]]), 9 | 11 | 12) {
                        features.insert(Feature::SpecialColor);
                    }
                }
            }
            b"jumb" => {
                features.insert(Feature::Credentials);
            }
            b"mpvd" => {
                features.insert(Feature::MotionPhoto);
            }
            b"ster" => {
                features.insert(Feature::Spatial);
            }
            b"dvcC" | b"dvvC" | b"dvwC" => {
                features.insert(Feature::DolbyVision);
            }
            b"pixi" if next >= payload + 5 => {
                let count = read_at(file, payload + 4, 1)?[0] as u64;
                if next < payload + 5 + count {
                    return Err("truncated pixel information box".into());
                }
                if read_at(file, payload + 5, count as usize)?.iter().any(|bits| *bits > 8) {
                    features.insert(Feature::HighBitDepth);
                }
            }
            b"infe" if next >= payload + 12 => {
                let version = read_at(file, payload, 1)?[0];
                let offset = match version {
                    2 => 8,
                    3 => 10,
                    _ => 0,
                };
                if offset != 0 && next >= payload + offset + 4 && read_at(file, payload + offset, 4)? == b"tmap" {
                    features.insert(Feature::GainMap);
                }
            }
            b"iinf" if next >= payload + 6 => {
                let version = read_at(file, payload, 1)?[0];
                let offset = if version == 0 { 6 } else { 8 };
                if next < payload + offset {
                    return Err("truncated item information box".into());
                }
                scan_boxes(file, payload + offset, next, depth + 1, features, alpha, stop)?;
            }
            b"meta" if next >= payload + 4 => scan_boxes(file, payload + 4, next, depth + 1, features, alpha, stop)?,
            b"moov" | b"trak" | b"mdia" | b"minf" | b"stbl" | b"iprp" | b"ipco" | b"grpl" => {
                scan_boxes(file, payload, next, depth + 1, features, alpha, stop)?;
            }
            _ => {}
        }
        pos = next;
    }
    Ok(())
}

fn read_at(file: &mut File, pos: u64, len: usize) -> Result<Vec<u8>, String> {
    let mut data = vec![0; len];
    file.seek(SeekFrom::Start(pos))
        .and_then(|_| file.read_exact(&mut data))
        .map_err(|e| format!("cannot read media structure: {e}"))?;
    Ok(data)
}

pub(super) fn check_stop(stop: &AtomicBool) -> Result<(), String> {
    if stop.load(Ordering::Relaxed) {
        Err("cancelled".into())
    } else {
        Ok(())
    }
}
// Match application markers only. Commentary or entropy-coded bytes can contain the same words.
fn inspect_jpeg(reader: &mut impl Read, features: &mut BTreeSet<Feature>, stop: &AtomicBool) -> Result<(), String> {
    let mut stream = reader.take(2 * 1024 * 1024);
    let read = |stream: &mut std::io::Take<_>, dest: &mut [u8]| {
        stream
            .read_exact(dest)
            .map_err(|e| format!("Incomplete or oversized JPEG headers: {e}"))
    };
    let mut word = [0; 2];
    read(&mut stream, &mut word)?;
    if word != [0xff, 0xd8] {
        return Err("Missing JPEG signature".into());
    }
    loop {
        check_stop(stop)?;
        read(&mut stream, &mut word)?;
        if word[0] != 0xff {
            return Err("Bad JPEG marker".into());
        }
        while word[1] == 0xff {
            read(&mut stream, &mut word[1..])?;
        }
        let marker = word[1];
        if matches!(marker, 0xda | 0xd9) {
            break;
        }
        if matches!(marker, 0xd0..=0xd7 | 0x01) {
            continue;
        }
        read(&mut stream, &mut word)?;
        let len = u16::from_be_bytes(word)
            .checked_sub(2)
            .ok_or("Invalid JPEG marker length")?;
        let mut payload = vec![0; usize::from(len)];
        read(&mut stream, &mut payload)?;
        match marker {
            0xe2 if payload.starts_with(b"urn:iso:std:iso:ts:21496:-1\0") => {
                features.insert(Feature::GainMap);
                features.insert(Feature::UltraHdr);
            }
            0xeb if payload.starts_with(b"JP") && payload.get(12..16) == Some(b"jumb") => {
                features.insert(Feature::Credentials);
            }
            0xe2 if payload.starts_with(b"MPF\0") => {
                features.insert(Feature::MultiImage);
            }
            0xe1 if payload.starts_with(b"http://ns.adobe.com/xap/1.0/\0") => {
                let xmp = String::from_utf8_lossy(&payload);
                if xmp.contains("hdrgm:") || xmp.contains("http://ns.adobe.com/hdr-gain-map/") {
                    features.insert(Feature::GainMap);
                    features.insert(Feature::UltraHdr);
                }
            }
            _ => {}
        }
    }
    Ok(())
}
