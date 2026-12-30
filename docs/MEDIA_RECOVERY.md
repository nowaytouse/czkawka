# Recover media from a backup

Open **Organize Files > Media recovery** in Krokiet on macOS or Linux. Work on a disposable copy first if the backup is irreplaceable. The source picker starts a read-only preview. Select a single file or scan an entire folder tree. The folder picker sets the root for relative paths. For one file, the root is its containing folder.

## Find special media

Install ExifTool on the executable search path. Video and some animated formats also need FFprobe. Krokiet checks the Homebrew paths on macOS. Missing tools, unreadable files and invalid inputs appear under **Needs review**. A scan with errors is incomplete.

Krokiet combines metadata, container structures, stream information and JPEG XL headers. The same file can appear under several filters.

- The probe reads JPEG application markers (including the original JPEG inside a reversible JXL), JXL gain-map boxes and the first 20 video packets in addition to stream declarations. HDR signals include PQ, HLG, HDR10 or HDR10+ stream information, Dolby Vision, Ultra HDR tags and auxiliary gain maps.
- Depth, auxiliary images, multi-image containers, spatial or panoramic media, Motion Photo and Live Photo identifiers are useful recovery evidence. This does not automatically pair unrelated movies by basename.
- Animation and alpha are independent. An alpha plane is reported even when almost opaque or declared but unused. Krokiet does not threshold sampled frames, so it does not discard a nearly invisible alpha signal.
- Other signals include high bit depth, nonstandard color profiles, content credentials or JUMBF data, multiple or unusual video tracks, additional audio features, chapters, subtitles and attachments.

Detection is evidence-based. Files without recognized declarations, unsupported extensions, dynamic metadata appearing after the first 20 packets and proprietary layers can escape detection. A match does not certify how the media will render on a particular device.

## Restore JPEG from JXL

Select a JXL or a directory of JXL files. Only JPEGs with valid reconstruction data can be restored. Krokiet reconstructs the original JPEG byte stream during the preview and verifies the saved JPEG against that BLAKE3 fingerprint. Before publishing, Krokiet also requires `djxl` on the executable search path and compares its independently reconstructed JPEG against the preview fingerprint. `djxl` must support `--reconstruct_jpeg`; if it is missing, unsupported or disagrees, the output is not published and the source remains intact. No pixel re-encoding is available. A pixel-only JXL, even a lossless one, cannot supply the original JPEG. A known original or earlier checksum is still needed to prove provenance.

The original JPEG's metadata, comments, profiles and application segments remain part of its bytes. JPEG XL data added later remains in the untouched JXL. Same-name XMP sidecars can be selected separately, retaining their own names. Restoration does not inject new tags into the JPEG or delete the JXL.

## Review and apply

1. Review each relative path and its evidence. Hover over a row for the full text. Matching XMP and AAE sidecars appear as separate choices. Select the ones you want. Switching filters clears the selection to prevent hidden changes.
2. Choose a separate output folder, outside the source and any reference folders. For example, selecting `Trip/Day 1/IMG.avif` creates the same path under the output. Restored JPEGs use the same path with a `.jpg` extension.
3. Use **Copy selected** by default. To relocate original media, explicitly enable **Move originals**. A same-volume move uses an exclusive rename. Across volumes Krokiet verifies the copy before requesting Trash for the original. If Trash fails, check the retained copy and the source. Filesystem-specific attributes and creation times are outside the copy guarantee.
4. Review results after applying. Protected paths, references, symlinks, multiply linked files, changed inputs, nonempty macOS resource forks and existing destinations block the affected operation. A partial run keeps finished files. Stopping a batch does not reverse completed operations. Scan again for a fresh preview after resolving conflicts.
