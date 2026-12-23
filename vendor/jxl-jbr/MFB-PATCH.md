# Local JPEG Reconstruction Fix

This directory vendors only `jxl-jbr` 0.2.1 from
[`tirr-c/jxl-oxide`](https://github.com/tirr-c/jxl-oxide), commit
`c0cc4c7ea57c1207f38ff2970d94757470613be4`.
The upstream MIT and Apache-2.0 licenses are included without modification.

## Changes

- The JPEG comment writer emits the marker prefix once. The JBRD comment
  record already contains the marker code, length and payload. Its recorded
  length is checked before writing. The regression covers multiple comments,
  an empty comment and binary payload bytes.
- `Cargo.toml` is normalized for use outside the upstream workspace. Krokiet resolves its
  sibling crates from crates.io alongside jxl-oxide in the workspace lockfile. No new codec implementation or dependency is introduced.
- `src/reconstruct.rs` derives scan sampling denominators from every image color
  component, rather than only the components selected by the current scan. A
  non-interleaved chroma scan in a subsampled JPEG must retain the full image's
  sampling denominator. Using the full-resolution scan width can otherwise read
  past the decoded coefficient grid.
- `src/reconstruct/scan.rs` reports an invalid scan coefficient range as an error
  instead of passing it to a panicking subgrid accessor. No samples are clamped,
  discarded, or substituted.
- `src/reconstruct.rs` accepts the adaptive LF smoothing rendering flag without
  changing JPEG reconstruction. Reconstruction reads raw integer `lf_quant`
  channels from `LfGroup`; the renderer copies/dequantizes those channels into a
  separate floating-point image before smoothing it. External LF-frame
  references (`USE_LF_FRAME`) remain rejected; all other frame/quantization checks
  remain in force. Complete reconstructed JPEG bytes still require independent hashing.

The scan geometry follows `JPEGData::CalculateMcuSize` in the existing libjxl
source (`lib/jxl/jpeg/jpeg_data.cc`): for a non-interleaved scan, the number of
MCUs is `ceil(dimension * component_sampling / (8 * maximum_image_sampling))`.
Interleaved scans use one MCU per maximum-image sampling unit.

The LF distinction follows the pinned upstream `jxl-frame/src/data/lf_group.rs`,
`jxl-vardct/src/lf.rs`, `jxl-render/src/util.rs` and
`jxl-render/src/vardct/mod.rs`: LF coefficient parsing does not apply the rendering
filter. This is not permission to reconstruct JPEGs from smoothed display pixels
or to accept a byte mismatch.

## Synthetic LF Smoothing Regression

The fork's fixtures in `krokiet/tests/fixtures/gradient-q55-s0*` are a synthetic
512 x 385 progressive 4:4:4 JPEG (quality 55) and two JPEG XL archives encoded
with cjxl 0.13.0 (default LF smoothing and explicitly disabled). Both must
reconstruct the complete original JPEG. In the portable 0.12.0 matrix the
default archive decoded with exit status zero but different JPEG bytes.
The disabled variant matched. Verify the exact output bytes with the installed decoder.

Run `cargo test --locked -p krokiet verifies_decoder_bytes_for_both_lf_modes`.
Original JPEG SHA-256: `527598c88b3a6bf83fb933b7f6ccd2ee0d705c3d2085bfbd2eab7a6fc4202840`.

This patch preserves independent full-byte JPEG reconstruction verification.
Remove the local override only after an upstream fix passes the same progressive
subsampling, LF smoothing, complete-byte restoration, and invalid-input regression
tests.
