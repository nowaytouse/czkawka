use serde_json::json;

use super::*;

#[test]
fn metadata_uses_specific_positive_fields() {
    let tags = json!({"XMP-GCamera:MotionPhoto": 0, "XMP-dc:Description": "gainmap MotionPhoto", "XMP-GPano:ProjectionType": "equirectangular", "XMP-hdrgm:GainMapMax": 2.0});
    let mut found = BTreeSet::new();
    let mut alpha = false;
    inspect_tags(tags.as_object().unwrap(), &mut found, &mut alpha);
    assert_eq!(
        found,
        BTreeSet::from([Feature::Spatial, Feature::UltraHdr, Feature::GainMap])
    );
    assert!(!alpha);
}

#[test]
fn stream_metadata_distinguishes_animated_image_and_video_tracks() {
    let data = json!({"streams":[{"codec_type":"video", "pix_fmt":"yuva420p10le", "nb_frames":"2", "side_data_list":[{"side_data_type":"DOVI configuration record"}]}, {"codec_type":"video"}]});
    let mut found = BTreeSet::new();
    let mut alpha = false;
    inspect_streams(&data, true, &mut found, &mut alpha).unwrap();
    assert!(alpha);
    assert_eq!(
        found,
        BTreeSet::from([Feature::Animation, Feature::HighBitDepth, Feature::DolbyVision])
    );
    found.clear();
    inspect_streams(&data, false, &mut found, &mut alpha).unwrap();
    assert!(found.contains(&Feature::MultiVideo));
}

#[test]
fn ordinary_eight_bit_stream_is_not_special() {
    let data = json!({"streams":[{"codec_type":"video", "pix_fmt":"yuv420p", "sample_aspect_ratio":"1:1", "field_order":"progressive"}]});
    let mut found = BTreeSet::new();
    let mut alpha = false;
    inspect_streams(&data, false, &mut found, &mut alpha).unwrap();
    assert!(found.is_empty());
    assert!(!alpha);
}

#[test]
fn cancellation_is_reported_before_access() {
    let stop = AtomicBool::new(true);
    assert_eq!(probe(Path::new("missing.png"), &stop), Err("cancelled".into()));
}

#[test]
fn live_photo_hdr_version_and_profiles_are_specific() {
    let tags = json!({
        "Apple:ContentIdentifier": "EDBDA45C-15E2-4D08-A2DC-E34FCF9AB123",
        "Track4:StillImageTime": 0,
        "XMP-hdrgm:Version": "1.0",
        "ICC_Profile:ProfileDescription": "Display P3"
    });
    let mut found = BTreeSet::new();
    inspect_tags(tags.as_object().unwrap(), &mut found, &mut false);
    assert_eq!(
        found,
        BTreeSet::from([
            Feature::MotionPhoto,
            Feature::UltraHdr,
            Feature::GainMap,
            Feature::SpecialColor
        ])
    );
    let tags = json!({"XMP:ContentIdentifier": "EDBDA45C-15E2-4D08-A2DC-E34FCF9AB123", "ICC_Profile:ProfileDescription": "sRGB IEC61966-2.1"});
    found.clear();
    inspect_tags(tags.as_object().unwrap(), &mut found, &mut false);
    assert!(found.is_empty());
}

#[test]
fn video_alpha_and_side_data_are_classified() {
    let mut found = BTreeSet::new();
    let mut alpha = false;
    let video = json!({"streams":[{"codec_type":"video", "pix_fmt":"yuva420p", "side_data_list":[{"side_data_type":"Mastering display metadata"}]}]});
    inspect_streams(&video, false, &mut found, &mut alpha).unwrap();
    assert_eq!(
        found,
        BTreeSet::from([Feature::Hdr, Feature::SpecialVideo, Feature::VideoAlpha])
    );
}

#[test]
#[ignore = "requires externally generated synthetic fixtures and media tools"]
fn synthetic_jxl_animation_has_alpha() {
    let dir = std::env::var_os("KROKIET_PROBE_FIXTURES")
        .map(std::path::PathBuf::from)
        .unwrap();
    let found = probe(&dir.join("anim.jxl"), &AtomicBool::new(false)).unwrap();
    assert!(found.contains(&Feature::Animation), "{found:?}");
    assert!(found.contains(&Feature::AnimatedAlpha), "{found:?}");
    let found = probe(&dir.join("alpha.jxl"), &AtomicBool::new(false)).unwrap();
    assert!(found.contains(&Feature::StaticAlpha), "{found:?}");
}

fn media_box(kind: [u8; 4], payload: &[u8]) -> Vec<u8> {
    let mut result = Vec::new();
    result.extend_from_slice(&((payload.len() + 8) as u32).to_be_bytes());
    result.extend_from_slice(&kind);
    result.extend_from_slice(payload);
    result
}

#[test]
fn iso_tmap_and_pixi_are_read_from_structures() {
    use std::io::Write;
    let mut data = media_box(*b"ftyp", b"avif\0\0\0\0");
    let infe = media_box(*b"infe", b"\x02\0\0\0\0\x01\0\0tmap");
    let mut iinf = b"\0\0\0\0\0\x01".to_vec();
    iinf.extend(infe);
    let mut ipco = media_box(*b"pixi", b"\0\0\0\0\x03\x0a\x0a\x0a");
    ipco = media_box(*b"ipco", &ipco);
    let mut meta = vec![0; 4];
    meta.extend(media_box(*b"iinf", &iinf));
    meta.extend(media_box(*b"iprp", &ipco));
    data.extend(media_box(*b"meta", &meta));
    let mut file = tempfile::NamedTempFile::new().unwrap();
    file.write_all(&data).unwrap();
    let mut found = BTreeSet::new();
    container::inspect_container(file.path(), &mut found, &mut false, &AtomicBool::new(false)).unwrap();
    assert_eq!(found, BTreeSet::from([Feature::GainMap, Feature::HighBitDepth]));
}

#[test]
fn png_cicp_reports_hdr_and_wide_gamut() {
    use std::io::Write;
    let mut data = b"\x89PNG\r\n\x1a\n".to_vec();
    data.extend(4_u32.to_be_bytes());
    data.extend(b"cICP");
    data.extend([9, 16, 0, 1]);
    data.extend([0; 4]);
    let mut file = tempfile::NamedTempFile::new().unwrap();
    file.write_all(&data).unwrap();
    let mut found = BTreeSet::new();
    container::inspect_container(file.path(), &mut found, &mut false, &AtomicBool::new(false)).unwrap();
    assert_eq!(found, BTreeSet::from([Feature::Hdr, Feature::SpecialColor]));
}

#[test]
#[ignore = "requires externally generated synthetic fixtures and media tools"]
fn synthetic_avif_is_animated() {
    let path = std::env::var_os("KROKIET_PROBE_FIXTURES")
        .map(std::path::PathBuf::from)
        .unwrap()
        .join("anim.avif");
    let found = probe(&path, &AtomicBool::new(false)).unwrap();
    assert!(found.contains(&Feature::Animation), "{found:?}");
    assert!(!found.contains(&Feature::MultiVideo), "{found:?}");
    assert!(!found.contains(&Feature::AnimatedAlpha), "{found:?}");
}

#[test]
#[ignore = "requires externally generated synthetic fixtures and media tools"]
fn synthetic_avif_detects_single_nearly_opaque_alpha_sample() {
    let path = std::env::var_os("KROKIET_PROBE_FIXTURES")
        .map(std::path::PathBuf::from)
        .unwrap()
        .join("subtle.avif");
    let found = probe(&path, &AtomicBool::new(false)).unwrap();
    assert!(found.contains(&Feature::Animation), "{found:?}");
    assert!(found.contains(&Feature::AnimatedAlpha), "{found:?}");
}

#[test]
#[ignore = "requires externally generated synthetic fixtures and media tools"]
fn synthetic_ordinary_and_transparent_files() {
    let dir = std::env::var_os("KROKIET_PROBE_FIXTURES")
        .map(std::path::PathBuf::from)
        .unwrap();
    for name in ["opaque.png", "opaque.jpg", "ordinary.mp4"] {
        let path = dir.join(name);
        assert_eq!(
            probe(&path, &AtomicBool::new(false)).unwrap(),
            Vec::<Feature>::new(),
            "{name}"
        );
    }
    let path = dir.join("alpha.png");
    let found = probe(&path, &AtomicBool::new(false)).unwrap();
    assert!(found.contains(&Feature::StaticAlpha), "{found:?}");
    let found = probe(&dir.join("hdr.jpg"), &AtomicBool::new(false)).unwrap();
    assert!(found.contains(&Feature::UltraHdr), "{found:?}");
}
#[test]
fn frame_only_rpu_identifies_dolby_vision() {
    let mut features = BTreeSet::new();
    let streams = serde_json::json!({
        "streams": [{"codec_type":"video","pix_fmt":"yuv420p10le"}],
        "frames": [{"side_data_list":[{"side_data_type":"Dolby Vision RPU Data"}]}]
    });
    inspect_streams(&streams, false, &mut features, &mut false).unwrap();
    assert!(features.contains(&Feature::DolbyVision));
    assert!(features.contains(&Feature::HighBitDepth));
}

#[test]
fn iso_gain_map_in_a_real_marker_and_not_in_comments() {
    use std::io::Write;
    for marker in [0xe2, 0xfe] {
        let data = b"urn:iso:std:iso:ts:21496:-1\0";
        let mut file = tempfile::NamedTempFile::new().unwrap();
        file.write_all(&[0xff, 0xd8, 0xff, marker]).unwrap();
        file.write_all(&u16::try_from(data.len() + 2).unwrap().to_be_bytes())
            .unwrap();
        file.write_all(data).unwrap();
        file.write_all(&[0xff, 0xda]).unwrap();
        let mut found = BTreeSet::new();
        container::inspect_container(file.path(), &mut found, &mut false, &AtomicBool::new(false)).unwrap();
        assert_eq!(found.contains(&Feature::UltraHdr), marker == 0xe2);
    }
}

#[test]
#[ignore = "requires generated ISO Ultra HDR, reversible JXL and Profile 8.1 fixtures"]
fn encoded_hdr_and_dolby_samples() {
    let dir = std::path::PathBuf::from(std::env::var_os("KROKIET_PROBE_FIXTURES").unwrap());
    let stop = AtomicBool::new(false);
    for name in ["iso.jpg", "iso.jxl"] {
        let found = probe(&dir.join(name), &stop).unwrap();
        assert!(
            found.contains(&Feature::UltraHdr) && found.contains(&Feature::GainMap),
            "{name}: {found:?}"
        );
    }
    let found = probe(&dir.join("dolby.mp4"), &stop).unwrap();
    assert!(
        found.contains(&Feature::DolbyVision) && found.contains(&Feature::HighBitDepth),
        "{found:?}"
    );
    assert_eq!(
        super::super::jpeg::check(&dir.join("iso.jxl")).unwrap(),
        Some(blake3::hash(&std::fs::read(dir.join("iso.jpg")).unwrap()))
    );
}
