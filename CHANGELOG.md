## Unreleased

- Use the same verified Smart Build revision for local installation and release builds. Refresh Cargo dependencies and the Ubuntu image digest. Reuse the misc Python project for linting and upgrades.

## Version 12.0.2 - 09.09.2026r

### Core
- Surfaced rollback rename failures in `make_hard_link`/`make_file_symlink` instead of silently ignoring them - [#1995](https://github.com/qarmin/czkawka/pull/1995)
- Switched the XDG portal trash implementation to `async-io`, avoiding a Tokio runtime requirement alongside Slint's async-io backend - [#2025](https://github.com/qarmin/czkawka/pull/2025)
- Fixed the AVIF license metadata - [#2060](https://github.com/qarmin/czkawka/pull/2060)
- Fixed the AVIF tests - [#2061](https://github.com/qarmin/czkawka/pull/2061)

### CLI
- Rejected non-finite user input (e.g. `NaN`/`inf`) in numeric arguments - [#2038](https://github.com/qarmin/czkawka/pull/2038)
- Added the ability to start a scan in Krokiet via CLI arguments - [#2069](https://github.com/qarmin/czkawka/pull/2069)

### Krokiet
- Fixed popup OK/Close button text truncation and centered popups more reasonably - [#2043](https://github.com/qarmin/czkawka/pull/2043)

## Version 12.0.1 - 29.07.2026r

### Core
- Fixed an issue where console windows appeared on Windows when running FFmpeg internally - [#1989](https://github.com/qarmin/czkawka/pull/1989)
- Added `BuildRuntimeInfo`, a new module that detects compile-time features (HEIF, LibRAW, AVIF) and the runtime availability of FFmpeg and FFprobe at startup - [#1989](https://github.com/qarmin/czkawka/pull/1989)

### Krokiet
- Added a new "About / Diagnostics" panel to inspect build/runtime features and verify whether specific image files are recognized correctly - [#1989](https://github.com/qarmin/czkawka/pull/1989)
- Fixed the sort popup not displaying its background - [#2011](https://github.com/qarmin/czkawka/pull/2011)
- Fixed text overflowing in popups for some languages - [#2011](https://github.com/qarmin/czkawka/pull/2011)
- Fixed the Video Optimizer optimize confirmation popup content being cropped - [#2011](https://github.com/qarmin/czkawka/pull/2011)
- Added translations for settings dropdown options - [#2011](https://github.com/qarmin/czkawka/pull/2011)
+ Pinned Slint to version 1.17.0 to avoid a Wayland bug introduced in 1.17.1 that prevented the window size from being restored correctly on startup - [#2011](https://github.com/qarmin/czkawka/pull/2011)

### Cedinia
- Fixed an incorrect progress bar status - [#1989](https://github.com/qarmin/czkawka/pull/1989)
- Fixed automatic language detection on first launch - [#1989](https://github.com/qarmin/czkawka/pull/1989)
- Migrated all raw and unsafe JNI usage (file picker, notifications, Android path setup) to the new `jni-high` crate - [#2011](https://github.com/qarmin/czkawka/pull/2011)

## Version 12.0.0 - 28.06.2026r

### Czkawka GTK Deprecation Notice
**Version 12.0 is the last released version of Czkawka GTK.** No new binaries will be provided from this point on. All users are encouraged to migrate to Krokiet, the new Slint-based GUI frontend.

The upstream source code remained available for manual builds at this release. The `all-features` fork removed the GTK source and packaging on 2026-08-25; its desktop fork features now target Krokiet only.

### Breaking changes

#### Users
- Due to changes in the broken files mode, which now supports multiple checkers and includes additional checks, the file type is no longer stored in the cache. Existing cache files are incompatible with this version and will be automatically regenerated
- The prehash method has been updated, so cached hash is no longer valid, so it will be automatically regenerated
- Similar images cache files are incompatible with this version due to geometric invariance support and will be automatically regenerated
- Similar videos cache files are incompatible with this version due to the switch to a new visual matching engine and will be automatically regenerated
- The `--crop-detect` CLI option for similar videos now accepts `true`/`false` instead of `none`/`letterbox`/`motion` - the `motion` mode has been removed

### Core
- Switched AV1 encoding from the very slow `libaom-av1` to `libsvtav1` - [#1888](https://github.com/qarmin/czkawka/pull/1888)
- Added a noise reduction option to Video Optimizer mode, which can significantly reduce file size for noisy videos - [#1888](https://github.com/qarmin/czkawka/pull/1888)
- Added support for custom optimization commands in Video Optimizer mode - [#1888](https://github.com/qarmin/czkawka/pull/1888)
- Added experimental hardware-accelerated video encoding - [#1900](https://github.com/qarmin/czkawka/pull/1900)
- Broken files can now be checked using multiple checkers - [#1900](https://github.com/qarmin/czkawka/pull/1900)
- Checking for broken videos has been split into fast (ffprobe - headers only) and slow (ffmpeg - full decoding) modes - [#1900](https://github.com/qarmin/czkawka/pull/1900)
- Added the ability to stop checking for hardlinks along with progress tracking of this operation - [#1900](https://github.com/qarmin/czkawka/pull/1900)
- Added the ability to exclude images/videos with the same resolution - [#1900](https://github.com/qarmin/czkawka/pull/1900)
- Added the ability to find similar videos by comparing their audio - [#1919](https://github.com/qarmin/czkawka/pull/1919)
- Empty files mode now allows detection of files containing only non-printable ASCII characters or null bytes (`\0`) - [#1919](https://github.com/qarmin/czkawka/pull/1919)
- Temporary files mode now allows customization of searched file extensions - [#1919](https://github.com/qarmin/czkawka/pull/1919)
- Prehash now also hashes the end of files to detect differences earlier - [#1919](https://github.com/qarmin/czkawka/pull/1919)
- Added support for detecting corruption in Fonts (TTF, OTF, TTC), Markup (JSON, XML, TOML, YAML, SVG), and Archives (7z, gz/tgz, tar, zst, bz2, xz) - [#1919](https://github.com/qarmin/czkawka/pull/1919)
- Added geometric invariance support for similar images mode, allowing mirrored, flipped, and rotated images to be matched - [#1944](https://github.com/qarmin/czkawka/pull/1944)
- Fixed a bug where relative symlinks were resolved without considering the parent directory - [#1900](https://github.com/qarmin/czkawka/pull/1900)
- Fixed a prehash cache bypass that caused full hash computation on some files during a second scan - [#1907](https://github.com/qarmin/czkawka/pull/1907)
- Extended integration tests, to prevent regressions in the future - [#1919](https://github.com/qarmin/czkawka/pull/1919)
- Fixed unstable prehash when the `read` syscall returned fewer bytes than requested - [#1948](https://github.com/qarmin/czkawka/pull/1948)
- Switched visual video duplicate detection engine from `vid_dup_finder_lib` to `similario_core`, adding configurable window count, duration tolerance, and subclip detection - [#1948](https://github.com/qarmin/czkawka/pull/1948)
- Fixed a bug where similar videos were not deleted when using reference-folder mode - [#1948](https://github.com/qarmin/czkawka/pull/1948)
- Replaced `nom-exif` with `little_exif` for reading EXIF orientation data - [#1948](https://github.com/qarmin/czkawka/pull/1948)
- Fixed reversed logic of hiding hardlinks in similar images/videos modes - [#1952](https://github.com/qarmin/czkawka/pull/1952)
- Added a `$TRASH` excluded-items preset (alongside the existing `DEFAULT`) to exclude common Trash/Recycle Bin paths from scans - [#1962](https://github.com/qarmin/czkawka/pull/1962)
- Reworked internal progress stage tracking, to unify progress calculations across all backends - [#1962](https://github.com/qarmin/czkawka/pull/1962)

### CLI

### GTK GUI
- Fixed a crash when using the sort button - [#1837](https://github.com/qarmin/czkawka/pull/1837)

### Fork-specific changes (all-features branch)
- Redesigned the file-protection UX: protecting a file no longer deletes it from the results. Protected rows stay visible with an amber marker and an accent bar, their checkbox is disabled so they can never be queued for an action, and they are filtered in place after every scan (no group is dropped). Each row can be protected or unprotected individually from the right-click context menu, so recovering one file no longer requires clearing the whole protected set
- Extended the protection safety net: protected files are now skipped by hardlink, symlink and rename in addition to delete and move
- Fixed a crash in the file-protection feature: removing protected files from scan results left the selection state (`TOOLS_SELECTION`) and the checked-item counter out of sync with the now-shorter model, causing a panic on the next click/space/select-all. The model-mutating path now resets selection and recomputes the counter, matching every other model-mutation site
- Changed "Select all except highest quality" to rank by pixel count with file size as a tiebreaker (equal resolution → the larger, less-compressed file is treated as higher quality), making it distinct from "except biggest resolution"
- Added "Select all except highest quality" mode for Similar Images
- Resolved all remaining Clippy warnings across the workspace (`question_mark` in `czkawka_core`, `explicit_counter_loop` in `czkawka_gui`)
- Replaced `run_gui.sh` with `run_gui.py`: interactive launcher for Czkawka or Krokiet with smart build-freshness detection

### Krokiet
- Added separate buttons for moving files to trash and permanently deleting them - [#1900](https://github.com/qarmin/czkawka/pull/1900)
- Added a new custom selection popup - [#1809](https://github.com/qarmin/czkawka/pull/1809)
- Added an image comparison tool to detect visual differences between similar images - [#1888](https://github.com/qarmin/czkawka/pull/1888)
- Added a context menu (right-click) - [#1888](https://github.com/qarmin/czkawka/pull/1888)
- File and folder selection dialogs no longer blocks the main thread - [#1809](https://github.com/qarmin/czkawka/pull/1809)
- Fixed an issue where thumbnail generation settings were not respected in Similar Videos mode - [#1809](https://github.com/qarmin/czkawka/pull/1809)
- Added notification support - [#1837](https://github.com/qarmin/czkawka/pull/1837)
- The femtovg backend no longer produces blurry fonts - [#1900](https://github.com/qarmin/czkawka/pull/1900)
- Changed default selection behavior from "select one item" to "select all except one item" - [#1913](https://github.com/qarmin/czkawka/pull/1913)
- Added the ability to configure which selection buttons are visible in the UI - [#1913](https://github.com/qarmin/czkawka/pull/1913)
- Added invert selection within groups - [#1915](https://github.com/qarmin/czkawka/pull/1915)
- Fixed shortest/longest path selection modes, which previously compared only paths without file names - [#1919](https://github.com/qarmin/czkawka/pull/1919)
- Ability to restore save/restore data in custom popup - [#1919](https://github.com/qarmin/czkawka/pull/1919)
- Added "Rename on conflict" option to the move/copy popup to automatically rename files instead of skipping them - [#1948](https://github.com/qarmin/czkawka/pull/1948)
- Added the ability to rename items - [#1962](https://github.com/qarmin/czkawka/pull/1962)

### Cedinia
- Initial experimental release of Cedinia, a new Android app with touch support - [#1821](https://github.com/qarmin/czkawka/pull/1821)

### Prebuilt binaries
- Linux prebuilt binaries now include AVIF support (requires `libavif` and `libdav1d`)
- Windows ZIP package now includes Krokiet binaries and a README to simplify migration to the new frontend
- Krokiet binaries for all backends are now packaged in ZIP files, with additional scripts to launch them with a selected backend
- Mac Intel binaries are no longer provided due to very long build times on GitHub CI
- Added installation scripts (`misc/install_scripts/`) for Linux (apt/dnf/pacman/zypper), macOS (Homebrew), and Windows (winget)

## Fork Modifications (nowaytouse/czkawka)

### Duplicate scanning and dependency maintenance

- Report duplicate matches for the selected scan method. Equal-size files with different hashes no longer trigger exit code `11` in hash mode.
- Refresh the Rust and Python tools and workflow pins. Keep Slint and Fontique compatible as documented in `DEPENDENCIES.md`.

### Media recovery and video safety

- Video Transcode now isolates temporary files, prevents output collisions, and checks stream inventory and MP4 container identity before replacing a source.
- Krokiet checks JPEG recovery against an independent djxl reconstruction. Missing or incompatible tools leave the original intact and prevent publication.

### Image decoding

- Updated image_hasher and ImagIA. Kept Farbfeld decoding and thumbnails through the image crate, including 16-bit channels and size checks.

### Krokiet desktop layout - 2026-12-18

- Restored Krokiet's sidebar, result table and dialog styling for the fork tools. Protected files retain an amber marker. Compact toolbars keep the main actions readable and show tooltips for icon buttons. A star identifies Best version in both toolbars.
- Split media recovery results into path and status columns. Folder Mirror shows selectable, wrapping paths below the preview. The apply step stays manual.
- Grouped name matching and mirror options in Organize Files. Kept Best version beside the other comparison controls and clarified which similarity filters use file size.
- Updated hamming-bitwise-fast to 1.2 and refreshed the workspace lockfile.

### Krokiet desktop workspace - 2026-12-14

- Retired Cedinia and its Android builds, installers, signing and CI tasks. Krokiet is the sole GUI. The CLI and shared scanning library remain available.
- Updated release scripts, dependency checks, translations and help for the desktop workspace. About > Diagnostic Info lists the decoders available on the current machine.

### Media recovery and upstream image decoding - 2026-12-14

- Merged upstream through `0dd9cb04`, including ImagIA decoding, image cache changes, logging and the shared formatting rules. Preserved independent decoded-pixel comparison and the fork's optional native decoders.
- Added special media discovery under Organize Files. Filter evidence, select originals and companion files, and recover them under their original relative paths with conflict and source checks.
- Moved original JPEG extraction from Pemia to Krokiet. Read the complete JXL container, preserve the original JPEG stream and verify reconstructed bytes before publication. Keep the JXL source.

### Local comparison, folder replication and filename privacy - 2026-12-11

- Added exact still-raster and encoded-packet comparisons for media whose descriptive metadata differs. Extended the perceptual controls and brought CLI image hash sizes up to the desktop range.
- Added an explicit folder replica mode with a missing, changed and extra preview, recoverable replacements and a final directory and BLAKE3 content check. The existing organizer remains available.
- Added filename privacy on macOS and Linux. It saves a private manifest before renaming, checks file contents before restoring names and can restore downloaded copies with the same folder layout.
- Completed Simplified Chinese coverage for Krokiet, the core and Cedinia, including help, file protection and disk usage. Crowdin imports preserve local translations for keys missing from the archive.
- Adapted SVG checking to usvg 0.51 and refreshed the existing Rust and Android dependency changes.

### Organize Files and image comparison - 2026-12-01

- Combined same-name search and Folder Mirror under Organize Files. Keep B read-only, review the plan in the main table, and send surplus paths from A to Trash in a single recoverable folder. Presets remember content matching and grouped Trash; the same-volume archive remains available.
- Added exact-content matching across names and read-only similar image/video suggestions to the mirror preview.
- Added a local best-version assessment in Similar Images with pixel counts, file sizes, modification times and available EXIF original dates.
- Derived the macOS app and window icon from the About artwork and sized it for both About and Help. Help opens directly to the active organizer, and the image assessment is next to Scan.

### Dependency maintenance and build paths - 2026-12-01

- Refreshed Slint to 1.19.1, ZIP to 9.9, sevenz-rust2 to 0.27, file-rotate to 0.9 and the Windows bindings to 0.101, alongside compatible lockfile and maintenance-tool updates. Retained the existing cache-format and Fontique exceptions.
- Unified Cargo output under the repository root `target` and updated the regression and image-benchmark commands to consume their binaries there.

### Folder Mirror results and video discovery - 2026-11-21

- Moved Folder Mirror preview to Krokiet's main results table, with its usual scroll, column sizing, sorting, row focus and theme. Select a row to read and copy the full paths. Apply the reviewed plan from the main toolbar.
- Added optional BLAKE3 disambiguation for ambiguous filenames. Filename matching remains the default. Updated the Simplified Chinese include-path label to identify protected paths.
- Centralized FFmpeg and FFprobe discovery for video metadata, checking, previews and optimization. Krokiet also makes the selected programs available to Similar Videos from Finder using the app's process environment.
- Reviewed the workspace dependency updates, including ZIP 9.8.1, trash 5.4.0 and ashpd 0.14.1. Retained Slint's shared Fontique 0.12 line.

### Folder Mirror and upstream sync - 2026-11-16

- Aligned Folder Mirror with the Krokiet toolbar and dialog controls. The footer advances from Preview to Apply plan, and the preview uses localized action, source and destination columns with the standard list colors. Verified the macOS dialog and recovery records with synthetic folders.
- Merged upstream `1cdc6a43` (#2139) with disk-usage extension highlighting, treemap folder headers, chart settings and native trash. The fork's trash path checks protection for the selected path and its descendants. Retained the Krokiet-only features and integrated the local Android Kotlin Gradle plugin 2.5.0-RC change.
- Refreshed the workspace to ZIP 9.6.0, rand 0.10.4 and xxhash-rust 0.8.21. The ZIP feature definitions are unchanged. Retained the coordinated Slint/Fontique versions and the little_exif security revision.
- Added Folder Mirror under Exact File Names. After a read-only preview, retain exact relative paths, move uniquely matched case-sensitive filenames to the template layout, and archive surplus paths under a separate directory. Report missing files and keep ambiguous candidates in A. Matching does not read file contents or copy files from B.
- Folder Mirror checks current inventories, path identity and protection before applying. Same-filesystem moves use native no-overwrite operations. Each apply records the plan and completed steps in a separate archive for recovery if the operation stops.
- On macOS, `just fix`, `just clip` and locked workspace tests passed (521 tests passed, zero failed, eight ignored), including ten Folder Mirror regressions. The standalone mirror module passed Linux and Windows compile and lint checks. The Simplified Chinese translation validation passed. Linux/Windows execution, live GUI interaction and Android device testing remain unverified.

### 12.0.2 security maintenance / 安全维护 - 2026-11-13

- Pinned the upstream `little_exif` fix that removes `quick-xml 0.37.5` from the dependency graph. This addresses [RUSTSEC-2026-0194](https://rustsec.org/advisories/RUSTSEC-2026-0194.html) and [RUSTSEC-2026-0195](https://rustsec.org/advisories/RUSTSEC-2026-0195.html). The [dependency guide](DEPENDENCIES.md#reviewed-exceptions) records when to return to a published release.
- 采用 `little_exif` 的上游安全修复，移除依赖图中的 `quick-xml 0.37.5`，解除上述两项 RustSec 安全公告。待包含修复的正式版本通过审计和合成 EXIF 测试后，恢复使用注册表版本。

### Upstream follow-up with fork preservation - 2026-11-06

- Merged all three pending upstream commits: Fedora dependency-update exit handling (`dae637a1`, #2098), hardware encoder probe frame sizes (`bf4ceda4`, #2132), and Slint scan-row/disk-usage selection changes (`74f4ca94`, #2131). This preserves both upstream and fork history without rewriting commits.
- Resolved the scan-controller, Duplicate Files and Similar Images conflicts by adopting worker-side row preparation and bulk GUI publication while retaining the independent Exact File Names route, forced case-sensitive name scan, separate results, completion messages and selection reset. Reference headers and deferred protected-row marking retain their existing behavior.
- Initialized the fork's protected-row field in the new row converter and verified protection survives shared-string round trips. Kept Similar Images hash sizes through 8192, size filters and exact-byte display; added a row-preparation regression for the 8192 configuration. Adapted two rename string conversions without changing collision/protection checks or Exact File Names orphan cleanup.
- Corrected two integration defects in the new disk-usage selection overlay: reset hides stale outlines even after an empty/failed scan, and inner/outer SVG arcs calculate their large-arc flags independently near a semicircle. A focused generated-SVG regression covers the latter boundary.
- Retained the complete dependency/Python 3.15+ refresh, 18 Python source files, four Python regressions, Exact File Names reliability fixes, non-UTF-8 path guards, legacy cache bytes, bundled Chinese font and GTK retirement from the preceding fork commit. No dependency versions or Action pins were rolled back.
- Post-merge `just fix`, `just clip` and locked workspace tests passed without Rust warnings: 480 passed, zero failed, six existing ignored cases. Four Python regressions, strict typing for 18 Python sources, zh-CN validation and seven isolated Fedora update-exit cases passed. Row conversion, extended hash-size/exact-byte display, arc geometry and Treemap/Sunburst cancellation checks passed. Updated the architecture guide for worker-side shared strings and UI-thread model publication. No hosted CI, live GUI/GPU encoder or device acceptance is claimed; publication retains `[skip ci]`.

### Dependency refresh and Exact File Names reliability - 2026-11-06

- Rechecked all 17 tracked Python scripts, their four third-party importers and the screenshot helper's embedded Python. Python 3.15+ remains the fork baseline with no upper bound. Updated current stable requirements to Ruff 0.17.4, ty 0.0.98 and pandas 3.1.1; refreshed both local Python locks and the complete optional environment. Scoped missing-import rules to optional image/plot modules so base-only and fully installed strict checks agree while installed library types remain checked.
- Routed screenshot configuration through the maintained uv project and fixed Bash `set -u` failing before the theme variable was assigned. Synthetic dark/light configuration checks preserve unrelated settings and use temporary homes.
- Fixed translation validation and automatic newline repair mistaking literal Windows paths for escaped newlines. The shared matcher preserves drive/UNC/quoted/mixed paths, including paths adjacent to or separated by genuine escapes, while retaining the original newline checks. Added four standard-library regression tests to `just fix`; the repository now contains 17 maintenance scripts plus one test module, with no new Python test dependency.
- Updated Rust requirements and lockfiles for ZIP 9.4.1, lopdf 0.47.0, sevenz-rust2 0.24.2, toml 1.2, log 0.4.35, trash 5.3.0 and ashpd 0.14.0, including standalone helpers. Added the X11 e2e manifest and every standalone transitive lock refresh to the rolling preview/updater. Retained the published Slint/Fontique API family and legacy bincode cache bytes. Updated setup-java to 6.2.0 and action-gh-release to 3.0.4 with verified full commit pins.
- Fixed property selection choosing a row from another group when all sizes/timestamps were zero or extrema equalled sentinel values. Each group's first row now initializes its own comparison; ties and protected rows retain the existing selection rules.
- Exact File Names removes successfully renamed files from their old name groups and prunes orphaned groups. Result removal, folder exclusion and batch processing share the existing cleanup semantics, clear stale focus/selection anchors, recompute the checked count and invalidate in-flight previews. Failed file operations retain their rows; protected/reference rows remain guarded.
- Before exporting Exact File Names, reconcile stored name results with the visible list, including filled reference headers and protected rows, then recount groups. Removed or renamed results no longer reappear in exports. The shared core retention API rejects non-name scans without mutation and never changes filesystem contents; discovering newly matching renamed files requires a rescan.
- Corrected the non-UTF-8 filesystem fixture's platform scope: APFS rejects its invalid filename before traversal. Linux retains the real-file scan regression; a new Unix/Windows path-only test independently verifies rejection of invalid filenames and invalid parent components with warnings, without requiring the filesystem to accept them.
- Final validation passed: `just fix`, `just clip`, all five standalone all-target checks, 18 Python source compilations with warnings as errors, four Python regressions and locked workspace tests (473 passed, zero failed, six existing ignored cases). Added 10 focused Exact File Names regressions. Python base-only and full optional environments pass strict typing; real temporary-input plotting/image/API checks and Krokiet zh-CN validation also passed.
- Linux core test-source compilation passed using installed Zig's explicit GNU/Linux x86-64 C toolchain; its C object was verified as ELF64 x86-64 after the default cross-GCC lookup failed. No global configuration changed. Cross-compilation does not establish Linux test execution; live GUI, APK/device, actual screenshots, container/Flatpak builds and future Python minors were not exercised.
- Upstream was rechecked at 74f4ca94, three commits beyond the merged cc5cc718 base. This maintenance change preserves the current application base and all fork features. No hosted CI is dispatched or monitored; publication retains `[skip ci]`.

### Python 3.15+ maintenance baseline - 2026-10-31

- Made Python 3.15+ a maintained fork feature for all 17 maintenance scripts. Raised `requires-python` from 3.13 to `>=3.15` without an upper bound or exact patch pin; Ruff and mypy explicitly target the 3.15 baseline. The generated root quality project inherits these settings.
- Routed version updates, license generation, translations and all 11 dead-code checks through the maintained misc uv environment. Fresh clones no longer depend on an existing generated root project or accidentally select an older system `python3`. Optional plotting, icon and test-asset commands use the same environment and their existing extras.
- The isolated upstream Flatpak generator now explicitly requests Python `>=3.15` while retaining its own dependency metadata, original failure status and temporary-file cleanup. Stable-only dependency resolution is also the misc project's default, matching the rolling updater.
- Python remains a maintenance dependency, with no new runtime dependency for Krokiet, Cedinia or the CLI. Newer Python minors are admitted by the version range and require their own compatibility checks before being described as tested.
- Verified CPython 3.15.2: all 17 scripts compile with warnings treated as errors and pass strict mypy; all 45 optional/base packages sync from the refreshed frozen lock without a package-version change. Temporary-input runtime checks passed for translation/Unicode helpers, cyclic license metadata, charts/Markdown, PNG/AVIF/HEIF and SVG rendering. uv rejects an explicit Python 3.14 interpreter before creating an environment. Stubbed regressions cover all 11 check callers, failure aggregation and Flatpak interpreter selection/cleanup.
- `just fix`, `just clip` and locked workspace tests passed without Rust warnings: 383 passed, zero failed, six existing ignored cases. Krokiet zh-CN translation and character checks passed. No hosted CI, future Python minor, live GUI, APK/device or actual Flatpak build is claimed; publication retains `[skip ci]`.
- A fresh upstream fetch found one new commit, `74c24a13`, covering Slint, cache and application changes across 57 files. Recorded the pending integration separately; this Python maintenance update keeps the existing upstream base and fork application behavior.

### Python dependency completeness and rolling refresh - 2026-10-31

- Audited all 17 tracked Python scripts: 12 general maintenance scripts, four translation helpers and one benchmark plotter. Four import third-party libraries; the others use the standard library or local modules. Documented their purpose and dependency entry points without adding Python runtime requirements to the Rust apps.
- Raised rolling base requirements to mypy 2.4.1, ty 0.0.95, pandas-stubs 3.1.0.261029, Ollama 0.6.3 and fonttools 4.68.0. Rechecked Ruff 0.17.3, fluent.syntax 0.19.0 and OpenCC 0.1.7 as current stable releases. Preserved the existing manual maintenance tools.
- Declared previously missing runtime dependencies as optional `plots`, `icons` and `test-assets` extras: pandas 3.1.0, matplotlib 3.11.2, tabulate 0.10.0, CairoSVG 2.9.1, Pillow 13.0.0 and pillow-heif 1.8.1. Updated script and benchmark instructions to use these reviewed requirements through uv.
- Updated the rolling upgrader to refresh both the misc runtime environment's lock and the generated root quality environment's lock, so optional script callers receive the updates shown by the dependency preview.
- Fixed the benchmark plotter's string normalization for pandas 3, whose default string dtype no longer equals `object`. A focused check against the actual source statement reproduced padded labels before the fix and passed after switching to the string-dtype predicate, while preserving numeric columns.
- Made the plotter prefer installed Noto Sans with Matplotlib's bundled DejaVu Sans as the fallback; a clean environment no longer emits hundreds of missing-font diagnostics while producing charts.
- Removed the Flatpak helper's forced Python 3.11 environment creation and obsolete manual pip dependency list. Its upstream generator now uses an owned temporary download and an isolated uv script environment with upstream PEP 723 metadata and compatible stable dependencies. Dependency or generator failures stop the helper instead of being hidden by successful cleanup; a stubbed failure regression reproduced the old exit-zero result and verifies the original failure status, cleanup and preservation of an existing source file.
- Refreshed 13 existing Rust lockfile packages and added utf_types, retaining Slint/Fontique compatibility and legacy bincode cache bytes. Verified all six Action pins and existing Android previews remain current; adopted the verified refreshed official Ubuntu 26.10 multi-platform digest. Pre-existing dependency edits were backed up before compatibility review.
- Verified and installed the complete 45-package Python environment from official wheel files with lockfile hashes and sizes. Strict mypy passed all 17 scripts; temporary-input tests covered real chart/Markdown exports, font fallback, PNG/AVIF/HEIF, CairoSVG and offline maintenance APIs. Locked workspace tests passed 383 cases with zero failures and six existing ignored cases on Rust 1.99.1.
- Final `just fix` and `just clip` passed without Rust warnings; all-target locked compilation passed for ci_tester and all three standalone benchmark tools. Application Rust/Slint sources, bundled assets and existing app binaries are unchanged.
- Official master remains eb8b91db with no newer commits. Preserved the sole master branch, Krokiet-only fork behavior, 8192 parameters, protection, previews and cache bytes. No hosted CI, live GUI, APK/device, container build or actual Flatpak generation is claimed; publication uses `[skip ci]` under the existing CI-budget constraint.

### Single-branch consolidation - 2026-10-30

- Consolidated development and publication on `master`. Retired the other nine fork remote branches and eight local branches, including the former `all-features`, feature and backup branches. Updated maintenance instructions and all five workflow branch filters to target only `master`; quality checks, build matrices and manual dispatch remain intact.
- Audited the six branch tips not already reachable from master before merging their histories. Kept the current code tree with an explicitly history-only merge: their useful work is already integrated through later upstream implementations, while obsolete GTK code, dependency versions and disabled CI experiments must stay retired.

| Retired branch history | Current implementation or retirement reason |
|------------------------|--------------------------------------------|
| `10.0.0_flatpak` | Flatpak packaging is integrated through #1769; current metadata, translations and dependencies supersede the old tree. |
| `3.3.2` | Two old GTK TreeView selection fixes belong to the intentionally removed frontend. |
| `clock` | Excluded-path traversal and femtovg-wgpu support are integrated through #1808 with later fixes and tests. |
| `copilot/review-code-and-architecture` | Empty planning commit with no source changes. |
| `license_and_rcedit` | Icon attribution and rcedit packaging are integrated through #1829. |
| `port3` | The initial Android experiment is superseded by Cedinia from #1821 and its current Gradle build; obsolete workflow disabling is not restored. |

- Created and verified a complete external Git bundle before retirement, preserving original local and remote branch tips and tag refs. All retired fork/local branch tips remain reachable from master after consolidation. Existing tags, eight named stashes and ignored application bundles are untouched. The official repository is unchanged; local upstream tracking is limited to its master branch.
- Program sources, assets, dependencies and cache bytes are unchanged from the previously published fork. Validated branch ancestry, workflow syntax and unchanged jobs, documentation and clean fork parity. No build, runtime or hosted-CI acceptance is claimed; publication uses `[skip ci]` under the existing CI-budget constraint and does not monitor CI.

### Default-branch upstream synchronization - 2026-10-30

- Re-fetched the official and fork refs. Official master is still eb8b91db; `all-features` already contains every upstream commit. The fork's old `master` was 43 commits ahead and 33 behind upstream, and was an ancestor of `all-features` with no unique commits missing from that branch.
- Fast-forwarded the fork's default `master` to the maintained `all-features` history, preserving every existing master commit and the integrated upstream updates. Both published branches now share the same tip; no upstream merge or history rewrite was needed. Documented this publication step for future maintenance.
- Preserved GTK removal, Krokiet-only features, 8192 hash sizes, independent Exact File Names state, file protection, preview guards, zh-CN fonts and legacy cache encoding. This change only updates documentation and branch publication.
- Saved the three pre-existing, uncommitted Cargo/container dependency edits in the named local stash `pre-master-sync dependency edits 2026-10-30`; they are preserved separately and are not part of this publication. Existing stashes, app bundles and backups remain untouched.
- Checked ancestry, documentation diffs and fork branch parity. No new build, test, dependency refresh or runtime acceptance is claimed. Publication uses `[skip ci]` under the existing CI-budget constraint; no hosted CI dispatch, rerun or monitoring was performed.

### Runner migration notice and rolling dependency ranges - 2026-10-29

- Replaced `ubuntu-latest` in Quality, Android and Linux-to-Windows jobs with the current GitHub-hosted GA label `ubuntu-26.04`, addressing the platform migration notice without disabling warnings or checks. Kept Ubuntu 24.04 Linux artifact builders to preserve their existing ABI baseline.
- Changed normal CI Rust setups to the current `stable` channel, while retaining the explicit Rust 1.94.1 minimum-version regression job. No jobs, matrices or triggers were added.
- Reviewed existing dependency edits and kept current stable ZIP 9.1.3, lopdf 0.46.0, usvg 0.49.0 and handsome_logger 0.10.0. Updated standalone logger dependencies and migrated `set_write_once(true)` to `set_single_write(true)` without changing the rotating logger's whole-record behavior.
- Centralized Slint runtime/build requirements in the workspace, allowing reviewed-minor patch releases rather than exact patch freezes. Kept the compatible Fontique 0.11 series instead of adding an ineffective second 0.12 copy. Bincode 2.0.1 remains the documented cache-compatibility exception.
- Replaced Python quality-tool exact freezes with rolling stable lower bounds (Ruff 0.17.3, mypy 2.4.0 and ty 0.0.93). Extended dependency preview/update recipes to include transitive Rust and Python resolutions and to surface exception versions for review; lockfiles and Action SHAs still provide reproducibility.
- Advanced the opt-in Android previews to AGP 9.6.0-alpha02 and KGP 2.5.0-Beta2. Retained SDK/NDK levels, runtime permissions and built-in Kotlin. Kept the verified official Ubuntu 26.10 multi-platform Docker digest; no image build or APK acceptance is claimed.
- Rechecked official master at eb8b91db with no newer commits. Preserved GTK removal, Krokiet-only fork behavior, exact-filename state, file protection, previews/notifications, 8192 parameters, zh-CN fonts and legacy cache encoding.
- Workflow syntax and dependency metadata/previews were checked, but full quality/build/test/Gradle gates and hosted CI were not run. Publication was subsequently requested; this maintenance commit uses `[skip ci]` to honor the CI budget. No workflow checks were removed, and no manual CI dispatch, rerun or monitoring was performed. Historical run notices remain unchanged; the new runner configuration applies to future runs.

### Warning visibility and filesystem reliability - 2026-10-19

- Fixed inherited Krokiet batch-rename paths that could replace an existing filename or extension target. Destination checks include dangling symlinks and surface inspection failures; batches are ordered so two selected items cannot silently replace each other's destination. Single-row rename uses the same check and rejects dot names and NUL characters. External concurrent destination changes can still race with the checked rename; no atomic no-replace guarantee is claimed.
- Replaced test-only rename implementations with real filesystem regressions while retaining the model-processor mock at its own test boundary.
- Made Android Java class cleanup fail closed instead of silently bundling stale classes after a cleanup failure. Retained successful javac/D8 diagnostics and both output streams on errors; added host-runnable cleanup and diagnostic regressions without requiring an Android SDK.
- Hardened regression-fixture materialization: reject traversal, absolute/ambiguous paths, duplicate entries and file/symlink ancestors before writing; create files exclusively and symlinks last to prevent case-alias redirection. Refuse stale test roots instead of deleting unknown contents and report cleanup failures. Valid file bytes, mtimes and intentionally broken symlinks remain supported.
- Reviewed the existing dependency edits: retained sevenz-rust2 0.24.1, AGP 9.5.0-alpha10 and setup-java 6.1.0, and kept Fontique 0.11.1 aligned with Slint 1.18.1. Ubuntu 26.10 is now stable, but its proposed registry digest could not be independently verified, so the previously verified 26.04 pin remains. Preserved the original edits in a named local stash.
- Rechecked official master at eb8b91db with no newer commits. GTK removal, 8192 hash sizes, independent Exact File Names state, file protection, preview/notification generation guards, zh-CN fonts and legacy cache encoding are unchanged. No hosted CI monitoring, release bundle replacement, APK/device or live GUI acceptance is claimed.
- Local validation passed on macOS ARM64 / Rust 1.94.1: final warning-free `just fix` and `just clip`, locked workspace tests (383 passed, zero failed, six existing ignored cases), five standalone fixture tests with strict clippy, zh-CN validation and strict Gradle configuration/task/dependency checks. The rename collision tests first failed against the old production paths and passed after the fix; the real archive-driven CLI integration suite was not run.

### Upstream check and Android preview dependencies - 2026-10-14

- Refetched official and fork refs and verified that upstream master still ends at eb8b91db (12.0.2). No newer official commits were available; preserved GTK removal, 8192 hash sizes, independent Exact File Names state, protection/selection guards, asynchronous previews/notifications, zh-CN fonts and legacy cache bytes.
- Adopted the explicitly requested latest Android previews: AGP 9.5.0-alpha09 and Kotlin Gradle plugin 2.5.0-Beta1. A real Gradle trace identified the bundled KGP 2.2.10 as the caller of deprecated `Configuration.setVisible`; the documented higher-KGP classpath upgrade removes the warning. Kept built-in Kotlin enabled and the updated resource-directory DSL, without a legacy Kotlin plugin or warning suppression.
- Updated the Android workflow from NDK r27 to stable r30 LTS (30.0.16248370). App SDK levels, signing and permission behavior are unchanged; local Gradle configuration checks are not Android package/device acceptance.
- Preserved and refreshed the existing stable Rust dependency updates, including ZIP 9.0.3, sevenz-rust2 0.24.0, rodio 0.23.0 and rust-embed 8.13.0, plus standalone tool updates. Kept fontique 0.11.1 matched to Slint 1.18.1 and excluded independent fontique upgrades from the helper. Retained the documented stable Docker base and bincode cache encoding.
- Adapted the standalone regression tester to ZIP 9's fallible filename API. Invalid entry names fail with the archive path and entry index instead of being silently skipped or converted lossily; existing entry normalization and timestamps are retained.
- Removed the macOS conditional-dependency warnings without disabling backends: XDG portal dependencies are now Linux-only, and the pure-Rust RAW dependency is explicitly referenced in LibRaw builds for dependency lint. The Linux portal graph and the warning-free platform-compatible clippy configuration were checked.
- Restored the tracked CLAUDE.md link to AGENTS.md with user approval. Preserved the pre-existing dependency edits in a named stash before integration; existing app bundles and older backups were untouched.
- Local validation passed: warning-free `just fix`/`just clip`, locked workspace tests (377 passed, zero failed, six ignored), both changed standalone all-target checks and zh-CN validation. Gradle help, app task registration and resolved build dependencies passed strict warning checks. The local host has no Android SDK/NDK; no APK/device/live GUI acceptance or hosted CI result is claimed.

### Rolling latest-stable dependencies - 2026-10-03

- Made rolling dependency maintenance an explicit fork policy in `AGENTS.md` and `DEPENDENCIES.md`. Added `just upgrade-check` and extended `just upgrade` to cover major and exact-pinned stable releases across the workspace and standalone tools. Updates require compatibility fixes, the normal quality gates and a clean fork push/pull handoff; no background CI monitor is installed.
- Refreshed workspace manifests and `Cargo.lock`, including lofty 0.25.4, lopdf 0.45.0, sevenz-rust2 0.23.0, rawler 0.8.0, ruzstd 0.9.0, yaml-rust2 0.13.0 and optional libheif-rs 3.0.0. Retained Slint/slint-build 1.18.1, fontique compatibility, optional decoder features and Krokiet hash sizes up to 8192.
- Updated the independent regression/benchmark tool dependencies, removed unused benchmark dependencies and fixed the image benchmark's ARM-only unused-mut warning. The icon helper remains a target-less manifest template and is reviewed separately (editpe 0.2.4).
- Updated Python quality tools to Ruff 0.16.8, mypy 2.4.0 and ty 0.0.84; kept Python 3.13 as a minimum instead of restricting all runs to that single minor version.
- Pinned bincode to 2.0.1: published 3.0.0 intentionally does not compile and has no serde feature. Kept the existing legacy cache encoding and documented the replacement migration requirements instead of claiming a version-only upgrade.
- Updated active GitHub Actions to verified release SHAs, Android Gradle plugin to stable 9.4.1 and the Docker base to digest-pinned Ubuntu 26.04. Rejected the previous local AGP alpha and Ubuntu 26.10 development image. Android builds require compatible Gradle 9.6.0+ and JDK 17+.
- Validated locally on macOS ARM64: `just fix` with the new Python tools, `just clip`, locked workspace tests (377 passed, zero failed, six ignored), standalone tool checks and a core check on latest stable Rust 1.99.0. The two existing cfg-specific ashpd/rawler manifest warnings remain; no code warnings were introduced. No hosted CI, Docker/Android runtime or live GUI validation is claimed, and existing app bundles were not replaced.

### Exact File Names GUI reliability - 2026-10-01

- Exposed the existing image preview toggle in Exact File Names subsettings and included the tab label in Krokiet's translated sidebar width measurement. The tab uses Krokiet's existing on-demand side preview rather than loading thumbnails for every result row.
- Kept protected rows unchecked when keyboard Space toggles a focused selection, including large selections. Scan completion now applies protection marks to the tab that started the scan even if the user switches tabs before it finishes.
- Cancelled pending image preview loads when switching tabs or starting a new scan so an old image cannot reappear with new results.

### Filename cleanup and reliability - 2026-09-27

- Added an independent Exact File Names tab to Krokiet. It reuses the existing name scanner without content hashing, matches the complete case-sensitive basename across folders, supports allowed-extension filtering, and keeps scan results and selections separate from Duplicate Files.
- Kept deletion manual and retained reference-folder handling, protected-file checks, confirmations, and trash behavior. Added regressions for different contents and sizes, Unicode filenames, extension and case distinctions, reference folders, and non-UTF-8 names.
- The Exact File Names tab does not offer hardlink or symlink actions because same-name files may contain different data.
- Name and Size + Name scans now skip unsupported non-UTF-8 file paths with warnings instead of potentially grouping distinct raw names through lossy text conversion. Fork zh-CN maintenance restores and validates the new UI strings and this core safety warning.
- Moved macOS scan-completion notification dispatch to a detached worker so the legacy backend cannot pump a nested main run loop in the GUI callback. Added a worker-thread regression; live GUI/Space-switch crash reproduction remains a manual acceptance check.
- Exposed the persisted highest-quality selection visibility setting in Krokiet Settings. Similar Images still supports all fork hash dimensions through `8192`; `16384` / `16K` remains unsupported.
- Updated Slint and slint-build to 1.18.1 for both Slint frontends, Krokiet fontique to 0.11.1, and compatible stable lockfile dependencies. Slint includes the [Wayland window-width restoration fix](https://github.com/slint-ui/slint/pull/13245); bincode 2 legacy cache encoding is unchanged.
- Enabled quality CI for `all-features`, added lockfile-enforced regression tests, disabled incremental CI builds, cached only Cargo sources, and updated checkout/upload-artifact to 7.0.1 and cache to 6.1.0.
- Kept local `Krokiet.app` build bundles out of version control without modifying the existing bundle.

### Upstream sync - 2026-09-24 (through `eb8b91db`, release `12.0.2`)

- Merged upstream 12.0.2 and the subsequent Windows GNU stack-size fix, including CLI-triggered Krokiet scans, popup sizing, non-finite numeric input rejection, XDG portal trash updates, rollback error reporting, and AVIF test and license fixes.
- Preserved the GTK frontend removal, Krokiet's `u16` Similar Images hash sizes through `8192`, same-size and size-ratio filters, highest-quality selection, reversible file protection, asynchronous previews, zh-CN resources and bundled Noto Sans SC, and bincode 2 cache compatibility.
- Removed redundant Cargo homepage entries, moved test-only `tempfile` to core development dependencies, and cleared redundant-clone lint warnings.

### Krokiet consolidation and reliability - 2026-08-25

- Removed the `czkawka_gui` GTK crate, translations, launchers, desktop assets, Nix target, release artifacts, and CI jobs from this fork.
- Restored Cedinia and CLI to upstream behavior. Fork-only UI, localization, and Similar Images controls now live in Krokiet; core retains only required scanning support and cache compatibility.
- Restored the upstream-compatible Similar Images constructor and made Krokiet's same-size and size-ratio filters explicit through `with_size_filters`.
- Fixed same-size filtering so mixed groups do not retain duplicate sizes, and made "only same size" split valid size subgroups instead of discarding mixed groups.
- Made the protected-files list recoverable through temporary and backup files. Read or write failures now block destructive actions instead of silently treating the list as empty.
- Closed the single-file rename protection bypass, prevented programmatic selection from checking protected rows, preserved full 64-bit file-size tiebreakers, and invalidated stale preview loads on every request.

### Fork invariant audit - 2026-08-25

- Verified the complete Krokiet-to-core Similar Images hash-size path for `8`, `16`, `32`, `64`, `256`, `512`, `1024`, `2048`, `4096`, and `8192`; all values remain `u16` through scan construction and result formatting.
- Added a regression test that feeds every Krokiet hash-size option into `SimilarImagesParameters`, preventing future upstream syncs from silently reducing the Krokiet range.
- `16384` / `16K` was not implemented by this fork. Existing `16 KB` labels elsewhere are file-size thresholds, not perceptual hash sizes.
- Reconfirmed the retained Krokiet fork features: same-size and size-ratio filters, exact byte-size display, highest-quality selection, fail-closed reversible file protection, stale-safe asynchronous previews, the modernized Slint UI, Simplified Chinese locale matching, and bundled Noto Sans SC.
- Reconfirmed the retained shared support required by Krokiet: `u16` Similar Images hashes through `8192`, upstream geometric invariance, and bincode 1.3-compatible cache encoding with bounded reads and writes.
- This is Krokiet-complete consolidation, not byte-for-byte retention of every former frontend difference. GTK was removed; Cedinia/CLI fork controls, the shared 14 GB image allocation override, and fork-wide macOS default overrides remain intentionally retired.

### Upstream sync - 2026-08-24 (merges `qarmin/czkawka` through `105a520b`, release `12.0.1`)

- Merged the current upstream scanner, video duplicate detection, Opus handling, progress reporting, runtime diagnostics, and Krokiet/Cedinia UI updates.
- Retained the fork's Similar Images controls (`only_images_with_same_size`, size-ratio filtering, and `u16` hash sizes through `8192`) alongside upstream geometric invariance.
- Retained reversible file protection, asynchronous stale-safe image previews, Simplified Chinese resources and bundled Noto Sans SC fonts, and bincode 1.3-compatible cache encoding.

### Dependency modernization - 2026-06-02

- **symphonia 0.6** - updated probe/decode API in audio fingerprinting and broken-file audio checks.
- **nom-exif 3.6** - `MediaSource::open`, `parse_exif`, and revised error/EXIF value types for image orientation.
- **quick-xml 0.40**, **sevenz-rust2 0.21** - minor crate bumps in broken-file validation.
- **bincode 2** - cache read/write uses `config::legacy().with_variable_int_encoding()` so existing on-disk cache files from bincode 1.3+ remain compatible; centralized in `czkawka_core/src/common/cache/bincode_cache.rs`.
- **Slint 1.17.0** - aligned `krokiet` and `cedinia` manifests to the current Slint release line (`slint`/`slint-build`), matching the lockfile and current build output.
- Manifest refresh for secondary crates: `log 0.4.29`, `chrono 0.4.44`, `rust-embed 8.11`, `tempfile 3.27`, `regex 1.12`, `num_enum 0.7.6`, and `trash 5.2.6` across `czkawka_core`, `krokiet`, and `cedinia`.
- **bincode 3** is not adopted yet (would require a separate wire-format migration).

### Upstream sync - 2026-06-02 (`66db83f`, merges `qarmin/czkawka` through `4fab31c`)

- Merged upstream **geometric invariance** for Similar Images ([#1944](https://github.com/qarmin/czkawka/pull/1944)) into Krokiet, Cedinia, GTK, and CLI while keeping fork parameters (`only_same_size`, `size_ratio`, hash sizes up to `8192`).
- Similar-images cache filenames now include the geometric-invariance mode; existing caches are regenerated (same as upstream).
- Resolved merge conflicts in `czkawka_core`, `czkawka_gui`, `czkawka_cli`, `cedinia`, and `krokiet`.

### Fork-only changes (retained across upstream syncs)

- Extended Similar Images hash sizes up to `8192`, `only same size` and `size ratio` filters, and exact size display in results.
- Krokiet file protection (visible per-row marker; post-scan marking deferred via `invoke_from_event_loop` in `file_protection/connect.rs`).
- Krokiet UI modernization: refreshed theme palette, action bars, popup styling, list tables, and visual hierarchy.
- Simplified Chinese: Noto Sans SC and `just sync-zh-cn` are maintained for Krokiet only.
- The GTK implementation and the Cedinia fork UI refresh were intentionally retired on 2026-08-25.

## Version 11.0.1 - 20.02.2026r
### Core
- Fixed issue with excluded folders not working on Windows - [#1808](https://github.com/qarmin/czkawka/pull/1808)

### GTK GUI
- Added missing Duration column to the similar videos tab, fixing a panic that occurred after video analysis - [#1793](https://github.com/qarmin/czkawka/pull/1793)
- Removed warning log message shown for non-existing excluded directories - [#1795](https://github.com/qarmin/czkawka/pull/1795)
- Fixed panic occurring when double-clicking a folder from the included or excluded directories list - [#1799](https://github.com/qarmin/czkawka/pull/1799)
- Updated to stable gtk4-rs 0.11 - [#1808](https://github.com/qarmin/czkawka/pull/1808)

### Krokiet
- Increased default maximum file size limit - [#1808](https://github.com/qarmin/czkawka/pull/1808)

## Prebuilt binaries
- Added new Krokiet wgpu binaries
- Added new all-in-one Krokiet binaries with all backends included

## CI
- Added Windows CI job running `cargo test`

## Version 11.0.0 - 14.02.2026r

### Breaking changes
#### Users
- The Czkawka GUI config file was migrated from a custom, broken format to JSON. All settings must be configured again. The old TXT file is not removed and can be used as a reference.
- In broken files mode, file type is no longer stored in cache. Existing cache files are incompatible with this version and will be automatically regenerated.
- The `Similarity Preset` enum in similar images mode was replaced with an integer argument `Max Difference` in range 0-40.
- HEIF images are now rotated only once instead of twice. Existing cache may contain incorrectly rotated images and should be regenerated by removing cache(but this requires manual intervention).

#### Devs
- Public API functions were slightly adjusted to avoid unnecessary cloning and referencing of copyable types.
- `Similarity` variables were renamed to `Difference`.
- Applications must call `register_image_decoding_hooks();` at startup to enable reading HEIF and JXL images.

### Core
- In similar images mode and previews, extension validation was removed in most cases - [#1623](https://github.com/qarmin/czkawka/pull/1623)
- Build-time and runtime versions of Musl and Glibc are now printed to logs - [#1604](https://github.com/qarmin/czkawka/pull/1604/files)
- Destination file removal during symlinking is now delayed to prevent data loss in case of failure - [#1672](https://github.com/qarmin/czkawka/pull/1672)
- Fixed invalid path canonicalization on Windows - [#1604](https://github.com/qarmin/czkawka/pull/1604/files)
- Comparison results are now deterministic - [#1654](https://github.com/qarmin/czkawka/pull/1654)
- Built-in JPEG previews are now read from RAW images when available - [#1655](https://github.com/qarmin/czkawka/pull/1655)
- Fixed silent panics when the logger could not write to the terminal - [#1658](https://github.com/qarmin/czkawka/pull/1658)
- Commit hash is now included in logs - [#1672](https://github.com/qarmin/czkawka/pull/1672)
- Improved and fixed logic for grouping similar images by similarity level - [#1685](https://github.com/qarmin/czkawka/pull/1685)
- Added scan time measurement - [#1674](https://github.com/qarmin/czkawka/pull/1674), [#1685](https://github.com/qarmin/czkawka/pull/1685)
- Added support for detecting broken video files in the broken files tool, via external ffmpeg and ffprobe - [#1745](https://github.com/qarmin/czkawka/pull/1745)
- Added new video optimizer mode to reencode videos with more efficient codecs and crop black/static bars, via external ffmpeg and ffprobe - [#1726](https://github.com/qarmin/czkawka/pull/1726), [#1745](https://github.com/qarmin/czkawka/pull/1745)
- Added new exif remover mode to remove selected EXIF tags from files - [#1745](https://github.com/qarmin/czkawka/pull/1745)
- Added new bad names mode to find and rename files with problematic names, e.g. non-ASCII characters or uppercase extensions - [#1754](https://github.com/qarmin/czkawka/pull/1754)
- Added ability to scan individual files, not only folders - [#1745](https://github.com/qarmin/czkawka/pull/1745)
- Limited supported image size to 2000 MP - [#1748](https://github.com/qarmin/czkawka/pull/1748)
- Automatic cleanup of outdated entries now runs at most once per week - [#1748](https://github.com/qarmin/czkawka/pull/1748)
- Added a function to manually remove outdated entries from cache files - [#1748](https://github.com/qarmin/czkawka/pull/1748)
- Added video property information, bitrate, codec, FPS, dimensions, duration for similar videos tool - [#1748](https://github.com/qarmin/czkawka/pull/1748)
- Fixed double rotation of HEIF images - [#1783](https://github.com/qarmin/czkawka/pull/1783)
- Fixed incorrect handling of some HEIF images by using built-in libheif-rs decoding methods - [#1783](https://github.com/qarmin/czkawka/pull/1783)

### CLI
- Enabled colored terminal output by default, can be disabled via feature flag - [#1672](https://github.com/qarmin/czkawka/pull/1672)
- Fixed a regression where results were not printed to the terminal - [#1672](https://github.com/qarmin/czkawka/pull/1672)
- Added `dry_run` and `move_to_trash` options to most of tools - [#1685](https://github.com/qarmin/czkawka/pull/1685)
- Fixed unbound `--excluded-extensions` option - [#1748](https://github.com/qarmin/czkawka/pull/1748)
- Added new modes: video optimizer, exif remover, and bad names - [#1760](https://github.com/qarmin/czkawka/pull/1760)

### GTK GUI
- Restored the sort button and fixed crashes related to sorting - [#1623](https://github.com/qarmin/czkawka/pull/1623)
- Configuration now uses JSON format instead of a custom one - [#1623](https://github.com/qarmin/czkawka/pull/1623)
- Added multithreaded creation of hard links, symbolic links, and file removal - [#1672](https://github.com/qarmin/czkawka/pull/1672)
- Fixed a GTK regression that caused image previews to appear extremely small - [#1658](https://github.com/qarmin/czkawka/pull/1658)
- Added a button to easily swap between compared images - [#1658](https://github.com/qarmin/czkawka/pull/1658)
- Performed refactoring to evaluate possible migration to GTK 5, currently not very feasible - [#1658](https://github.com/qarmin/czkawka/pull/1658)
- Fixed sorting by size in big files mode - [#1691](https://github.com/qarmin/czkawka/pull/1691)
- Fixed freezes caused by an invalid function declaration in gtk4-rs - [#1691](https://github.com/qarmin/czkawka/pull/1691)
- Added an About popup informing that Krokiet is the successor application - [#1718](https://github.com/qarmin/czkawka/pull/1718)
- Added `--cache` and `--config` CLI options to open cache and config paths - [#1745](https://github.com/qarmin/czkawka/pull/1745)
- Added shortest and longest path selection modes - [#1738](https://github.com/qarmin/czkawka/pull/1738)

### Krokiet
- Added a new logo - [#1726](https://github.com/qarmin/czkawka/pull/1726)
- Added video thumbnails, single and grid view - [#1714](https://github.com/qarmin/czkawka/pull/1714)
- Displayed cache, thumbnails, and logs size in settings - [#1714](https://github.com/qarmin/czkawka/pull/1714)
- Added sorting by clicking column headers - [#1718](https://github.com/qarmin/czkawka/pull/1718)
- Introduced a default limit of 500 message lines to prevent freezes caused by slow TextEdit performance - [#1718](https://github.com/qarmin/czkawka/pull/1718)
- Slightly increased font sizes to improve readability - [#1726](https://github.com/qarmin/czkawka/pull/1726)
- Added runtime application scaling, with some limitations - [#1726](https://github.com/qarmin/czkawka/pull/1726)
- Cleared messages in the bottom panel when a new scan starts - [#1726](https://github.com/qarmin/czkawka/pull/1726)
- Fixed a crash when clicking previous results while a new scan was in progress - [#1726](https://github.com/qarmin/czkawka/pull/1726)
- Changed default behavior to move files to trash instead of permanently deleting them - [#1726](https://github.com/qarmin/czkawka/pull/1726)
- Added a notification dialog when the application cannot be opened - [#1745](https://github.com/qarmin/czkawka/pull/1745)
- Added `--cache` and `--config` CLI options to open cache and config paths - [#1745](https://github.com/qarmin/czkawka/pull/1745)
- Added new modes: video optimizer, exif remover, and bad names - [#1726](https://github.com/qarmin/czkawka/pull/1726), [#1745](https://github.com/qarmin/czkawka/pull/1745), [#1754](https://github.com/qarmin/czkawka/pull/1754)
- Modification dates are now displayed in local time instead of UTC - [#1748](https://github.com/qarmin/czkawka/pull/1748)
- Added a new menu option to manually remove outdated cache entries - [#1748](https://github.com/qarmin/czkawka/pull/1748)
- Added an optional scan completion sound, hidden behind the `audio` feature flag - [#1754](https://github.com/qarmin/czkawka/pull/1754)
- Fixed an issue where sort options were not updating due to multiple invalid signal connections - [#1760](https://github.com/qarmin/czkawka/pull/1760)
- Added support for creating hard links and symbolic links - [#1760](https://github.com/qarmin/czkawka/pull/1760)
- Added shortest and longest path selection modes - [#1738](https://github.com/qarmin/czkawka/pull/1738)
- Fixed crashes caused by selection cache desynchronization - [#1783](https://github.com/qarmin/czkawka/pull/1783)

### External
- Wine 10.20 includes a bugfix that resolves crashes when opening file dialogs in Czkawka GUI - [Wine 49987 issue](https://bugs.winehq.org/show_bug.cgi?id=49987)

### Prebuilt binaries
- Krokiet Windows binaries with the Skia backend are now available, this only works with MSVC build and requires Visual C++ Redistributable
- Intel Mac binaries are now built with the latest available macOS version, currently 15
- Windows prebuilt binaries now bundle libEGL and libGLES, which fixes issues running GTK 4.12 builds on some systems, GTK 4.6 builds are no longer provided
- Krokiet macOS OpenGL binaries are deprecated due to outdated and broken Apple OpenGL drivers, Skia Vulkan binaries are now provided and recommended
- Some Linux binaries are now built on Ubuntu 24.04 to support a newer libheif-rs with improvements, including reading images with pixel formats other than rgb8
- Windows binaries now use an 8 MB stack size to match Linux, fixing stack overflows in debug builds
- Windows binaries now include built-in icons

## Version 10.0.0 - 18.08.2025r
### Breaking changes
#### Users
- Some languages now have unified names in Crowdin (e.g. `es` → `es-ES`). The GUI may not find them and will fall back to the default language.
- Cache files now use memory limits and are incompatible with previous versions.
- Cli image filter argument changed from `faussian` to `gaussian`

#### Devs
- `stop_flag` is now required argument in most of the core functions
- Visibility of some core functions has been reduced to `pub(crate)`
- The modules in czkawka_core have been split and reorganized a bit - imports need to be adjusted, although the actual behavior and item names should not be changed too much

### Core
- Replaced `println`/`eprintln` with logging functions - [#1478](https://github.com/qarmin/czkawka/pull/1478)
- Slightly improved cache loading and saving speed - [#1478](https://github.com/qarmin/czkawka/pull/1478)
- Messages and panics are now also logged to a file (can be disabled by setting the `DISABLE_FILE_LOGGING` environment variable) - [#1508](https://github.com/qarmin/czkawka/pull/1508)
- Added a 8GB memory limit when loading or saving cache to avoid out-of-memory crashes with broken cache files - [#1508](https://github.com/qarmin/czkawka/pull/1508)
- Czkawka binaries are now reproducible - [#1565](https://github.com/qarmin/czkawka/pull/1565)
- Added protection against deleting a folder that is no longer empty since the scan - [#1566](https://github.com/qarmin/czkawka/pull/1566)
- Replaced `pdf-rs` with the more popular `lopdf` library, which also has fewer dependencies - [#1566](https://github.com/qarmin/czkawka/pull/1566)
- Replaced `imagepipe` + `rawloader` with `rawler` which is still supported and faster to decode raw files - [#1572](https://github.com/qarmin/czkawka/pull/1572)
- Added more configuration options in video finder - [#1578](https://github.com/qarmin/czkawka/pull/1578)
- `fast_image_resize` feature is removed and `image_hasher/fast_resize_unstable` is enabled unconditionally - [#1586](https://github.com/qarmin/czkawka/pull/1586)

### CLI
- Improved logic for deleting files and added progress bar for this operation - [#1571](https://github.com/qarmin/czkawka/pull/1571)

### GTK GUI
- New icons - less visually appealing, but created by me and released under a truly free CC BY license - [#1478](https://github.com/qarmin/czkawka/pull/1478)
- Fixed crash when removing outdated cache - [#1508](https://github.com/qarmin/czkawka/pull/1508)
- Fixed missing file and folder names for similar videos in reference folders - [#1520](https://github.com/qarmin/czkawka/pull/1520)
- Fixed crashes when the SVG pixbuf loader is not available - [#1565](https://github.com/qarmin/czkawka/pull/1565)
- Fixed using custom select on referenced folders - [#1581](https://github.com/qarmin/czkawka/pull/1581)

### Krokiet
- Added the ability to select multiple items with mouse and keyboard - [#1478](https://github.com/qarmin/czkawka/pull/1478)
- Added sort button - [#1501](https://github.com/qarmin/czkawka/pull/1501)
- Window size is now remembered - [#1508](https://github.com/qarmin/czkawka/pull/1508)
- Added translations - [#1508](https://github.com/qarmin/czkawka/pull/1508), [#1513](https://github.com/qarmin/czkawka/pull/1513)
- Improved popup styling - [#1520](https://github.com/qarmin/czkawka/pull/1520)
- Dark and light themes can now be switched at runtime - [#1520](https://github.com/qarmin/czkawka/pull/1520)
- Changed icon color to white for dark theme to improve visibility - [#1520](https://github.com/qarmin/czkawka/pull/1520)
- Added the ability to hide text on buttons - [#1520](https://github.com/qarmin/czkawka/pull/1520)
- Multithreaded removing, moving, and renaming of files - [#1565](https://github.com/qarmin/czkawka/pull/1565)
- Files that fail to be removed, renamed, or moved are no longer deleted from the results list - [#1565](https://github.com/qarmin/czkawka/pull/1565)
- Progress information is shown when removing, renaming, or moving files, with the ability to stop the process - [#1565](https://github.com/qarmin/czkawka/pull/1565)
- Folders to scan can be now set via cli e.g. `krokiet /home/rafal` - for more info see `krokiet --help` - [#1566](https://github.com/qarmin/czkawka/pull/1566)
- Improved appearance of bottom directories panel - [#1569](https://github.com/qarmin/czkawka/pull/1569)
- Some buttons, are disabled, when there is no files selected - [#1586](https://github.com/qarmin/czkawka/pull/1586)
- Added info about the number of items selected to delete - [#1589](https://github.com/qarmin/czkawka/pull/1589)
- Limit image preview to max 1024 width/height, to speedup preview loading and fixing crash in software renderer - [#1590](https://github.com/qarmin/czkawka/pull/1590)

### External
- There is a new unofficial Tauri-based frontend for Czkawka - [Czkawka Tauri](https://github.com/shixinhuang99/czkawka-tauri)
- Czkawka 8.0.0 is now available in Debian Sid - [Cli](https://packages.debian.org/sid/czkawka-cli)/[Gui Gtk](https://packages.debian.org/sid/czkawka-gui)

### CI
- Compilation for 32-bit targets is now checked in CI
- Czkawka binaries are now checked for reproducibility in CI

### Prebuilt binaries
- AppImage binaries are no longer provided due to random bugs (not present in other packaging formats) and minimal added value compared to prebuilt Linux binaries or Flatpak
- HEIF Mac binaries are now provided
- CI now builds Linux binaries on Ubuntu 22.04 instead of 20.04(github removed 20.04 images)
- `musl` builds of `czkawka_cli` are now provided instead of `eyra` builds (slightly easier to maintain). GUI builds are not included due to limitations of `musl` and `eyra` :(
- Prebuilt Windows console binaries are no longer provided - logs are now saved to a file, which is easier to read than terminal output
- Skia opengl and vulkan backends are provided for Krokiet on Linux(no binaries on Windows, because don't know how to replace `sed`)
- Prebuilt binaries are now build with `lto fat` instead `lto thin` and `codegen-units=1` to greatly reduce binary size(~25% smaller binaries)

## Version 9.0.0 - 16.03.2025r

## Breaking changes

- Video, Duplicate (smaller prehash size), and Image cache (EXIF orientation + faster resize implementation) are incompatible with previous versions and need to be regenerated.

### Core
- Automatically rotating all images based on their EXIF orientation - [#1368](https://github.com/qarmin/czkawka/pull/1368)
- Fixed a crash caused by negative time values on some operating systems - [#1369](https://github.com/qarmin/czkawka/pull/1369)
- Updated `vid_dup_finder`; it can now detect similar videos shorter than 30 seconds - [#1425](https://github.com/qarmin/czkawka/pull/1425)
- Added support for more JXL image formats (using a built-in JXL → image-rs converter) - [#1425](https://github.com/qarmin/czkawka/pull/1425)
- Improved duplicate file detection by using a larger, reusable buffer for file reading - [#1425](https://github.com/qarmin/czkawka/pull/1425)
- Added an option for significantly faster image resizing to speed up image hashing - [#1458](https://github.com/qarmin/czkawka/pull/1458)
- Logs now include information about the operating system and compiled app features(only x86_64 versions) - [#1458](https://github.com/qarmin/czkawka/pull/1458)
- Added size progress tracking in certain modes - [#1458](https://github.com/qarmin/czkawka/pull/1458), [#1464](https://github.com/qarmin/czkawka/pull/1464)
- Ability to stop hash calculations for large files mid-process - [#1458](https://github.com/qarmin/czkawka/pull/1458)
- Implemented multithreading to speed up filtering of hard links - [#1458](https://github.com/qarmin/czkawka/pull/1458)
- Reduced prehash read file size to a maximum of 4 KB - [#1458](https://github.com/qarmin/czkawka/pull/1458)
- Fixed a slowdown at the end of scans when searching for duplicates on systems with a high number of CPU cores - [#1460](https://github.com/qarmin/czkawka/pull/1460)
- Improved scan cancellation speed when collecting files to check - [#1460](https://github.com/qarmin/czkawka/pull/1460)
- Added support for configuring config/cache paths using the `CZKAWKA_CONFIG_PATH` and `CZKAWKA_CACHE_PATH` environment variables - [#1464](https://github.com/qarmin/czkawka/pull/1464)
- Fixed a crash in debug mode when checking broken files named `.mp3` - [#1464](https://github.com/qarmin/czkawka/pull/1464)
- Catching panics from symphonia crashes in broken files mode - [#1466](https://github.com/qarmin/czkawka/pull/1466)
- Printing a warning, when using `panic=abort`(that may speed up app and cause occasional crashes) - [#1466](https://github.com/qarmin/czkawka/pull/1466)

### Krokiet
- Changed the default tab to "Duplicate Files" - [#1368](https://github.com/qarmin/czkawka/pull/1368)

### GTK GUI
- Added a window icon in Wayland - [#1400](https://github.com/qarmin/czkawka/pull/1400)
- Disabled the broken sort button - [#1400](https://github.com/qarmin/czkawka/pull/1400)

### CLI
- Added `-N` and `-M` flags to suppress printing results/warnings to the console - [#1464](https://github.com/qarmin/czkawka/pull/1464)
- Fixed an issue where messages were not cleared at the end of a scan - [#1464](https://github.com/qarmin/czkawka/pull/1464)
- Ability to disable cache via `-H` flag(useful for benchmarking) - [#1466](https://github.com/qarmin/czkawka/pull/1466)

### Prebuild-binaries
- This release is last version, that supports Ubuntu 20.04 - github actions drops this OS in its runners
- Linux and Mac binaries now are provided with two options x86_64 and arm64
- Arm linux builds needs at least Ubuntu 24.04
- Gtk 4.12 is used to build windows gtk gui instead gtk 4.10
- Dropping support for snap builds - too much time-consuming to maintain and testing(also it is broken currently)
- Removed native windows build krokiet version - now it is available only cross-compiled version from linux(should not be any difference)

## Version 8.0.0 - 11.10.2024r

### Breaking changes

- Due to the removal image_type from image struct, old cache files are incompatible with new version and should be regenerated from scratch(it uses new name)
- Some CLI arguments could change short name, due fixing ambiguous names

### Known regressions

- Slint 1.8 which Krokiet uses requires femtovg 0.9.2 which broke font rendering - https://github.com/slint-ui/slint/issues/6298

### CI

- Providing nightly builds - [#1360](https://github.com/qarmin/czkawka/pull/1360) - https://github.com/qarmin/czkawka/releases/tag/Nightly
- Added finding duplicated options in CLI - [#1364](https://github.com/qarmin/czkawka/pull/1364)

### Core

- Removed some unnecessary panics - [#1354](https://github.com/qarmin/czkawka/pull/1354)
- Simplified usage of structures when sending/receiving progress information - [#1354](https://github.com/qarmin/czkawka/pull/1354)
- Added Median hash algorithm - [#1354](https://github.com/qarmin/czkawka/pull/1354)
- Fixed compilation with Rust >=1.80 - [#1354](https://github.com/qarmin/czkawka/pull/1354)
- Extracted tool input parameters, that helped to find not used parameters - [#1354](https://github.com/qarmin/czkawka/pull/1354)
- Added new mod to find similar music only in groups with similar title tag - [#1354](https://github.com/qarmin/czkawka/pull/1354)
- Printing to file/console no longer uses two backslashes in windows paths - [#1354](https://github.com/qarmin/czkawka/pull/1354)
- Fixed panic when failed to decode raw picture - [#1355](https://github.com/qarmin/czkawka/pull/1355)
- Remove useless saving/loading cache when there is no files to check - [#1358](https://github.com/qarmin/czkawka/pull/1358)
- Filtering hard links on windows - [#1316](https://github.com/qarmin/czkawka/pull/1316)
- Added jxl support - [#1358](https://github.com/qarmin/czkawka/pull/1358)
- Added avif support(via external C library, not enabled by default) - [#1358](https://github.com/qarmin/czkawka/pull/1358)
- Integer overflow are enabled by default(prepare for reporting bugs, slower performance and general unstability) - [#1358](https://github.com/qarmin/czkawka/pull/1358)
- Fixed crash when loading invalid image cache - [#1230](https://github.com/qarmin/czkawka/pull/1230)

### Krokiet

- Fixed invalid default hash size in similar images - [#1354](https://github.com/qarmin/czkawka/pull/1354)
- Fixed and added more input parameters to the application - [#1354](https://github.com/qarmin/czkawka/pull/1354)
- Fixed problem with loading invalid preset - [#1226](https://github.com/qarmin/czkawka/pull/1226)
- Fixed crash when using 8 hash size with small similarity - [#1359](https://github.com/qarmin/czkawka/pull/1359)
- Disabling buttons when no files were found - [#1359](https://github.com/qarmin/czkawka/pull/1359)
- Changed way to close/open panel at bottom - [#1359](https://github.com/qarmin/czkawka/pull/1359)
- Modify logo a little - [#1359](https://github.com/qarmin/czkawka/pull/1359)
- Avoid errors when trying to load preview of not supported file - [#1359](https://github.com/qarmin/czkawka/pull/1359)
- Added ability to show preview of referenced folders - [#1359](https://github.com/qarmin/czkawka/pull/1359)
- Enable selecting with space and jumping over entries with arrows and opening with enter - [#1359](https://github.com/qarmin/czkawka/pull/1359)
- Added button to rename files with invalid extension - [#1364](https://github.com/qarmin/czkawka/pull/1364)

### GTK GUI

- Fixed and added more input parameters to the application - [#1355](https://github.com/qarmin/czkawka/pull/1355)
- Added option to use external libraries instead gtk pixbuf loader for previews - [#1358](https://github.com/qarmin/czkawka/pull/1358)
- Using static runtime with zstd compression in appimage - [#1350](https://github.com/qarmin/czkawka/pull/1355)
- Restoring flatpak builds - [#1275](https://github.com/qarmin/czkawka/pull/1275)
- [External] Mac homebrew version of app - https://formulae.brew.sh/formula/czkawka

### CLI

- Added options to find/remove images by size - [#1255](https://github.com/qarmin/czkawka/pull/1255)
- Fixed and added more input parameters to the application - [#1354](https://github.com/qarmin/czkawka/pull/1354)
- Fixed crash when stopping scan multiple times - [#1355](https://github.com/qarmin/czkawka/pull/1355)
- Print results also in debug build - [#1355](https://github.com/qarmin/czkawka/pull/1355)
- Added support for selecting reference directories - [#1364](https://github.com/qarmin/czkawka/pull/1364)

## Version 7.0.0 - 19.02.2024r

### BREAKING CHANGES

- Reducing size of cache files, made old cache files incompatible with new version
- `-C` in CLI now saves as compact json

### GTK GUI

- Added drag&drop support for included/excluded folders - [#1106](https://github.com/qarmin/czkawka/pull/1106)
- Added information where are saved scan results - [#1102](https://github.com/qarmin/czkawka/pull/1102)

### CLI

- Providing full static rust binary with [Eyra](https://github.com/sunfishcode/eyra) - [#1102](https://github.com/qarmin/czkawka/pull/1102)
- Fixed duplicated `-c` argument, now saving as compact json is handled via `-C` - [#1153](https://github.com/qarmin/czkawka/pull/1153)
- Added scan progress bar - [#1183](https://github.com/qarmin/czkawka/pull/1183)
- Clean and safe cancelling of scan - [#1183](https://github.com/qarmin/czkawka/pull/1183)
- Unification of CLI arguments - [#1183](https://github.com/qarmin/czkawka/pull/1183)
- Hardlink support for similar images/videos - [#1201](https://github.com/qarmin/czkawka/pull/1201)

### Krokiet GUI

- Initial release of new gui - [#1102](https://github.com/qarmin/czkawka/pull/1102)

### Core

- Using normal crossbeam channels instead of asyncio tokio channel - [#1102](https://github.com/qarmin/czkawka/pull/1102)
- Fixed tool type when using progress of empty directories - [#1102](https://github.com/qarmin/czkawka/pull/1102)
- Fixed missing json support when saving size and name duplicate results - [#1102](https://github.com/qarmin/czkawka/pull/1102)
- Fix cross-compiled debug windows build - [#1102](https://github.com/qarmin/czkawka/pull/1102)
- Added bigger stack size by default(fixes stack overflow in some musl apps) - [#1102](https://github.com/qarmin/czkawka/pull/1102)
- Added optional libraw dependency(better single-core performance and support more raw files) - [#1102](https://github.com/qarmin/czkawka/pull/1102)
- Speedup checking for wildcards and fix invalid recognizing long excluded items - [#1152](https://github.com/qarmin/czkawka/pull/1152)
- Big speedup when searching for empty folders(especially with multithreading + cached FS schema) - [#1152](https://github.com/qarmin/czkawka/pull/1152)
- Collecting files for scan can be a lot of faster due lazy file metadata gathering - [#1152](https://github.com/qarmin/czkawka/pull/1152)
- Fixed recognizing not accessible folders as non-empty - [#1152](https://github.com/qarmin/czkawka/pull/1152)
- Unifying code for collecting files to scan - [#1159](https://github.com/qarmin/czkawka/pull/1159)
- Decrease memory usage when collecting files by removing unused fields in custom file entries structs - [#1159](https://github.com/qarmin/czkawka/pull/1159)
- Decrease a little size of cache by few percents and improve loading/saving speed - [#1159](https://github.com/qarmin/czkawka/pull/1159)
- Added ability to remove from scan files with excluded extensions - [#1184](https://github.com/qarmin/czkawka/pull/1102)
- Fixed not showing in similar images results, files with same hashes when using reference folders - [#1184](https://github.com/qarmin/czkawka/pull/1102)
- Optimize release binaries with LTO(~25/50% smaller, ~5/10% faster) - [#1184](https://github.com/qarmin/czkawka/pull/1102)

## Version 6.1.0 - 15.10.2023r

- BREAKING CHANGE - Changed cache saving method, deduplicated, optimized and simplified procedure(all files needs to be hashed again) - [#1072](https://github.com/qarmin/czkawka/pull/1072), [#1086](https://github.com/qarmin/czkawka/pull/1086)
- Remove up to 340ms of delay when waiting for results - [#1070](https://github.com/qarmin/czkawka/pull/1070)
- Added logger with useful info when debugging app (level can be adjusted via e.g. `RUST_LOG=debug` env) - [#1072](https://github.com/qarmin/czkawka/pull/1072), [#1070](https://github.com/qarmin/czkawka/pull/1070)
- Core code cleanup - [#1072](https://github.com/qarmin/czkawka/pull/1072), [#1070](https://github.com/qarmin/czkawka/pull/1070), [#1082](https://github.com/qarmin/czkawka/pull/1082)
- Updated list of bad extensions and support for finding invalid jar files - [#1070](https://github.com/qarmin/czkawka/pull/1070)
- More default excluded items on Windows(like pagefile) - [#1074](https://github.com/qarmin/czkawka/pull/1074)
- Unified printing/saving method to files/terminal and fixed some differences/bugs - [#1082](https://github.com/qarmin/czkawka/pull/1082)
- Uses fun_time library to print how much functions take time - [#1082](https://github.com/qarmin/czkawka/pull/1082)
- Added exporting results into json file format - [#1083](https://github.com/qarmin/czkawka/pull/1083)
- Added new test/regression suite for CI - [#1083](https://github.com/qarmin/czkawka/pull/1083)
- Added ability to use relative paths - [#1083](https://github.com/qarmin/czkawka/pull/1083)
- Allowed removing similar images/videos/music from cli - [#1087](https://github.com/qarmin/czkawka/pull/1087)
- Added info about saving/loading items to cache in duplicate and music mode - [#1091](https://github.com/qarmin/czkawka/pull/1091)
- Fixed number of files to check in duplicate mode - [#1091](https://github.com/qarmin/czkawka/pull/1091)
- Added support for qoi image format(without preview yet) - [e92a](https://github.com/qarmin/czkawka/commit/e92a8a65de9bd1250be482dbce06959125554849)
- Fixed stability problem, that could remove invalid file in CLI - [#1083](https://github.com/qarmin/czkawka/pull/1083)
- Fix Windows gui crashes by using gtk 4.6 instead 4.8 or 4.10 - [#992](https://github.com/qarmin/czkawka/pull/992)
- Fixed printing info about duplicated music files - [#1016](https://github.com/qarmin/czkawka/pull/1016)
- Fixed printing info about duplicated video files - [#1017](https://github.com/qarmin/czkawka/pull/1017)

## Version 6.0.0 - 11.06.2023r

- Add finding similar audio files by content - [#970](https://github.com/qarmin/czkawka/pull/970)
- Allow to find duplicates by name/size at once - [#956](https://github.com/qarmin/czkawka/pull/956)
- Fix, simplify and speed up finding similar images - [#983](https://github.com/qarmin/czkawka/pull/956)
- Fixed bug when cache for music tags not worked - [#970](https://github.com/qarmin/czkawka/pull/970)
- Allow to set number of threads from CLI - [#972](https://github.com/qarmin/czkawka/pull/972)
- Fix problem with invalid item sorting in bad extensions mode - [#972](https://github.com/qarmin/czkawka/pull/972)
- Big refactor/cleaning of code - [#956](https://github.com/qarmin/czkawka/pull/956)/[#970](https://github.com/qarmin/czkawka/pull/970)/[#972](https://github.com/qarmin/czkawka/pull/972)
- Use builtin gtk webp loader for previews - [#923](https://github.com/qarmin/czkawka/pull/923)
- Fixed docker build - [#947](https://github.com/qarmin/czkawka/pull/947)
- Restore snap builds broken since GTk 4 port - [#965](https://github.com/qarmin/czkawka/pull/947)
- Instruction how to build native ARM64 binaries on Mac - [#945](https://github.com/qarmin/czkawka/pull/945)/[#971](https://github.com/qarmin/czkawka/pull/971)

## Version 5.1.0 - 19.02.2023r

- Added sort button - [#894](https://github.com/qarmin/czkawka/pull/894)
- Allow to set number of thread used to scan - [#839](https://github.com/qarmin/czkawka/pull/839)
- Faster similar images comparing with reference folders - [#826](https://github.com/qarmin/czkawka/pull/826)
- Update to clap 4 - [#878](https://github.com/qarmin/czkawka/pull/878)
- Use FileChooserNative instead FileChooserDialog - [#894](https://github.com/qarmin/czkawka/pull/894)
- Fix invalid music tags in music files when using reference folders - [#894](https://github.com/qarmin/czkawka/pull/894)
- Updated pdf dependency(a lot of less amount of broken pdf false positives) - [#894](https://github.com/qarmin/czkawka/pull/894)
- Changed strange PDF error message - "Try at" - [#894](https://github.com/qarmin/czkawka/pull/894)
- Treat extensions Mp4 and m4v as identical - [#834](https://github.com/qarmin/czkawka/pull/834)
- Improve thumbnail quality - [#895](https://github.com/qarmin/czkawka/pull/895)
- Verify if hardlinking works, and if not, disable button with proper message - [#881](https://github.com/qarmin/czkawka/pull/881)
- Apply some pydantic clippy lints on project - [#901](https://github.com/qarmin/czkawka/pull/901)

## Version 5.0.2 - 30.08.2022r

- Fixed problem with missing some similar images when using similarity > 0 - [#799](https://github.com/qarmin/czkawka/pull/799)
- Prebuilt Linux binaries are compiled without heif support - [24b](https://github.com/qarmin/czkawka/commit/24b64a32c65904c506b54270f0977ccbe5098cc8)
- Similar videos stops to proceed video after certain amount of time(fixes freezes) - [#815](https://github.com/qarmin/czkawka/pull/815)
- Add --version argument for czkawka_cli - [#806](https://github.com/qarmin/czkawka/pull/806)
- Rewrite a little nonsense message about minimal file size - [#807](https://github.com/qarmin/czkawka/pull/807)

## Version 5.0.1 - 03.08.2022r

- Fixed problem with removing ending slash with empty disk window path - [975](https://github.com/qarmin/czkawka/commit/97563a7b2a70fb5fcf6463f28069e6ea3b0ff5c2)
- Added to CLI bad extensions mode - [#795](https://github.com/qarmin/czkawka/pull/795)
- Restore default sorting method in CLI where finding biggest files - [5d7](https://github.com/qarmin/czkawka/commit/5d79dc7ccfee6d5426e37c4e6a860fa555c5927a)
- Added tests to CI - [#791](https://github.com/qarmin/czkawka/pull/791)
- Show error message when all directories are set as reference folders - [#795](https://github.com/qarmin/czkawka/pull/795)
- Added more info about new requirements on Linux - [#795](https://github.com/qarmin/czkawka/pull/795)

## Version 5.0.0 - 28.07.2022r

- GUI ported to use GTK 4 - [#466](https://github.com/qarmin/czkawka/pull/466)
- Use multithreading and improved algorithm to compare image hashes - [#762](https://github.com/qarmin/czkawka/pull/762)
- Resize preview with window - [#466](https://github.com/qarmin/czkawka/pull/466)
- Fix removing only one item from list view - [#466](https://github.com/qarmin/czkawka/pull/466)
- Fix showing help command in duplicate CLI mode - [#720](https://github.com/qarmin/czkawka/pull/720)
- Fix freeze when not choosing any tag in similar music mode - [#732](https://github.com/qarmin/czkawka/pull/732)
- Fix preview of files with non-lowercase extensions - [#694](https://github.com/qarmin/czkawka/pull/694)
- Read more tags from music files - [#705](https://github.com/qarmin/czkawka/pull/705)
- Improve checking for invalid extensions - [#705](https://github.com/qarmin/czkawka/pull/705), [#747](https://github.com/qarmin/czkawka/pull/747), [#749](https://github.com/qarmin/czkawka/pull/749)
- Support for finding invalid PDF files - [#705](https://github.com/qarmin/czkawka/pull/705)
- Re-enable checking for broken music files(`libasound.so.2` no longer needed) - [#705](https://github.com/qarmin/czkawka/pull/705)
- Fix disabled ui when using invalid settings in similar music - [#740](https://github.com/qarmin/czkawka/pull/740)
- Speedup searching for invalid extensions - [#740](https://github.com/qarmin/czkawka/pull/740)
- Support for finding the smallest files - [#741](https://github.com/qarmin/czkawka/pull/741)
- Improved Windows CI - [#749](https://github.com/qarmin/czkawka/pull/749)
- Ability to check for broken files by types - [#749](https://github.com/qarmin/czkawka/pull/749)
- Add heif and Webp files support - [#750](https://github.com/qarmin/czkawka/pull/750)
- Use in CLI Clap library instead StructOpt - [#759](https://github.com/qarmin/czkawka/pull/759)
- Multiple directories can be added via Manual Add button - [#782](https://github.com/qarmin/czkawka/pull/782)
- Option to exclude files from other filesystems in GUI(Linux) - [#776](https://github.com/qarmin/czkawka/pull/776)

## Version 4.1.0 - 24.04.2022r

- New mode - finding files whose content not match with their extension - [#678](https://github.com/qarmin/czkawka/pull/678)
- Builtin icons - no more invalid, theme/OS dependent icons - [#659](https://github.com/qarmin/czkawka/pull/659)
- Big(usually 2x) speedup of showing previews of images(both previews in scan and compare window) - [#660](https://github.com/qarmin/czkawka/pull/660)
- Fix selecting records by custom selection popup - [#632](https://github.com/qarmin/czkawka/pull/632)
- Support more tags when comparing music files - [#590](https://github.com/qarmin/czkawka/pull/590)
- Fix not proper selecting path - [#656](https://github.com/qarmin/czkawka/pull/656)
- No more popups during scan for similar videos on Windows - [#656](https://github.com/qarmin/czkawka/pull/656) - external change [4056](https://github.com/Farmadupe/ffmpeg_cmdline_utils/commit/405687514f9d9e8984cbe2547c53e85b71e08b27)
- Custom selecting is now case-insensitive by default - [#657](https://github.com/qarmin/czkawka/pull/657)
- Better approximate comparison of tags - [#641](https://github.com/qarmin/czkawka/pull/641)
- Fix search problem due accumulated stop events - [#623](https://github.com/qarmin/czkawka/pull/623)
- Option to ignore other filesystems in Unix OS(for now only in CLI) - [#673](https://github.com/qarmin/czkawka/pull/673)
- Fix file hardlinking on Windows - [#668](https://github.com/qarmin/czkawka/pull/668)
- Support for case-insensitive name grouping of files - [#669](https://github.com/qarmin/czkawka/pull/669)
- Directories for search GUI can be passed by CLI - [#677](https://github.com/qarmin/czkawka/pull/677)
- Prevent from getting non respond app notification from display servers - [#625](https://github.com/qarmin/czkawka/pull/625)

## Version 4.0.0 - 20.01.2022r

- Multithreading support for collecting files to check(2/3x speedup on 4 thread processor and SSD) - [#502](https://github.com/qarmin/czkawka/pull/502), [#504](https://github.com/qarmin/czkawka/pull/504)
- Add multiple translations - Polish, Italian, French, German, Russian ... - [#469](https://github.com/qarmin/czkawka/pull/469), [#508](https://github.com/qarmin/czkawka/pull/508), [5be](https://github.com/qarmin/czkawka/commit/5be801e76395855f07ab1da43cdbb8bd0b843834)
- Add support for finding similar videos - [#460](https://github.com/qarmin/czkawka/pull/460)
- GUI code refactoring and search code unification - [#462](https://github.com/qarmin/czkawka/pull/462), [#531](https://github.com/qarmin/czkawka/pull/531)
- Fixed crash when trying to hard/symlink 0 files - [#462](https://github.com/qarmin/czkawka/pull/462)
- GTK 4 compatibility improvements for future change of toolkit - [#467](https://github.com/qarmin/czkawka/pull/467), [#468](https://github.com/qarmin/czkawka/pull/468), [#473](https://github.com/qarmin/czkawka/pull/473), [#474](https://github.com/qarmin/czkawka/pull/474), [#503](https://github.com/qarmin/czkawka/pull/503), [#505](https://github.com/qarmin/czkawka/pull/505)
- Change minimal supported OS to Ubuntu 20.04(needed by GTK) - [#468](https://github.com/qarmin/czkawka/pull/468)
- Increased performance by avoiding creating unnecessary image previews - [#468](https://github.com/qarmin/czkawka/pull/468)
- Improved performance due caching hash of broken/not supported images/videos = [#471](https://github.com/qarmin/czkawka/pull/471)
- Option to not remove cache from non-existent files(e.g. from unplugged pendrive) - [#472](https://github.com/qarmin/czkawka/pull/472)
- Add multiple tooltips with helpful messages - [#472](https://github.com/qarmin/czkawka/pull/472)
- Allow caching prehash - [#477](https://github.com/qarmin/czkawka/pull/477)
- Improve custom selecting of records(allows to use Rust regex) - [#489](https://github.com/qarmin/czkawka/pull/478)
- Remove support for finding zeroed files - [#461](https://github.com/qarmin/czkawka/pull/461)
- Remove HashMB mode - [#476](https://github.com/qarmin/czkawka/pull/476)
- Approximate comparison of music - [#483](https://github.com/qarmin/czkawka/pull/483)
- Enable column sorting for simple treeview - [#487](https://github.com/qarmin/czkawka/pull/487)
- Allow hiding upper panel - [#491](https://github.com/qarmin/czkawka/pull/491)
- Make UI take less space - [#500](https://github.com/qarmin/czkawka/pull/500)
- Add support for raw images(NEF, CR2, KDC...) - [#532](https://github.com/qarmin/czkawka/pull/532)
- Image compare performance and usability improvements - [#529](https://github.com/qarmin/czkawka/pull/529), [#528](https://github.com/qarmin/czkawka/pull/528), [#530](https://github.com/qarmin/czkawka/pull/530), [#525](https://github.com/qarmin/czkawka/pull/525)
- Reorganize(unify) saving/loading data from file - [#524](https://github.com/qarmin/czkawka/pull/524)
- Add "reference folders" - [#516](https://github.com/qarmin/czkawka/pull/516)
- Add cache for similar music files - [#558](https://github.com/qarmin/czkawka/pull/558)

## Version 3.3.1 - 22.11.2021r

- Fix crash when moving buttons [#457](https://github.com/qarmin/czkawka/pull/457)
- Hide move button at start [c9ca230](https://github.com/qarmin/czkawka/commit/c9ca230dfd05e2166b2d68683b091cfd45037edd)

## Version 3.3.0 - 20.11.2021r

- Select files by pressing space key [#415](https://github.com/qarmin/czkawka/pull/415)
- Add additional info to printed errors [#446](https://github.com/qarmin/czkawka/pull/446)
- Add support for multiple image filters, hashes and sizes in similar images tool [#447](https://github.com/qarmin/czkawka/pull/447), [#448](https://github.com/qarmin/czkawka/pull/448)
- Button to move files/folders to provided location [#449](https://github.com/qarmin/czkawka/pull/449)
- Add non-clickable button to fix white theme [#450](https://github.com/qarmin/czkawka/pull/450)
- Fixed freeze when opening in same thread file/folder [#448](https://github.com/qarmin/czkawka/pull/448)
- Tool to check performance of different image filters and hash types and sizes [#447](https://github.com/qarmin/czkawka/pull/447)
- Add scheduled CI and pin it to support Rust 1.53.0 [7bb](https://github.com/qarmin/czkawka/commit/7bbdf742739a513b80d0cc06ba61dfafec976b23), [#431](https://github.com/qarmin/czkawka/pull/431)
- Update snap file to use builtin rust plugin and update gnome extension [8f2](https://github.com/qarmin/czkawka/commit/8f232285e5c34bee6d5da8e1453d7f40a0ffd08d)
- Disable from checking in similar images `webp`, `gif`, `bmp`, `ico` extension which caused crashes [#445](https://github.com/qarmin/czkawka/pull/446), [49e](https://github.com/qarmin/czkawka/commit/49effca169adb57b33f666757966d43b244319cc)

## Version 3.2.0 - 07.08.2021r

- Use checkbox instead selection to select files [#392](https://github.com/qarmin/czkawka/pull/392)
- Re-enable hardlink on windows - [#410](https://github.com/qarmin/czkawka/pull/410)
- Fix symlink and hardlink creating - [#409](https://github.com/qarmin/czkawka/pull/409)
- Add image preview to duplicate finder [#408](https://github.com/qarmin/czkawka/pull/408)
- Add setting maximum file size [#407](https://github.com/qarmin/czkawka/pull/407)
- Add new grouping algorithm to similar images [#405](https://github.com/qarmin/czkawka/pull/405)
- Update to Rust 1.54 [#400](https://github.com/qarmin/czkawka/pull/400)
- Add webp support to similar images [#396](https://github.com/qarmin/czkawka/pull/396)
- Use GtkScale instead radio buttons for similarity [#397](https://github.com/qarmin/czkawka/pull/397)
- Update all dependencies [#405](https://github.com/qarmin/czkawka/pull/405), [#395](https://github.com/qarmin/czkawka/pull/395)
- Split UI into multiple files [#391](https://github.com/qarmin/czkawka/pull/391)
- Update to gtk-rs 0.14 [#383](https://github.com/qarmin/czkawka/pull/383)
- Fix bug with moving windows [#361](https://github.com/qarmin/czkawka/pull/361)
- Generate Minimal Appimage [#339](https://github.com/qarmin/czkawka/pull/339)

## Version 3.1.0 - 09.05.2021r

- Clean README, by moving instructions to different files - [9aea6e9b](https://github.com/qarmin/czkawka/commit/9aea6e9b1ef5ac1e56ccd008e7456b80401179d0)
- Fix excluded items on Windows - [#324](https://github.com/qarmin/czkawka/pull/324)
- Center windows and add missing settings icon - [#323](https://github.com/qarmin/czkawka/pull/323)
- Sort cache - [#322](https://github.com/qarmin/czkawka/pull/322)
- Add desktop file to Snap - [018d5bebb](https://github.com/qarmin/czkawka/commit/018d5bebb0b297ba35529b03b8e2e68eb0a9b474), [ade2a756e2](https://github.com/qarmin/czkawka/commit/ade2a756e29c5ce5739d6268fcab7e76f59ed5f6)
- Customize minimum file size of cached records - [#321](https://github.com/qarmin/czkawka/pull/321)
- Update benchmarks - [2044b9185](https://github.com/qarmin/czkawka/commit/2044b91852fea89dfaf10dc1ab79c1d00e9e0c12)
- Rearrange Instruction - [8e7ac4a2d7f5b0](https://github.com/qarmin/czkawka/commit/8e7ac4a2d7f5b0beba2552581fb3a0d19c2efeb5)
- Add info that Czkawka and Bleachbit are not alternatives to each other - [30602a486](https://github.com/qarmin/czkawka/commit/30602a486f6ade6f9b7b91a73708225b4f4c2a7d)
- Fix crashes with too small message queue - [#316](https://github.com/qarmin/czkawka/pull/316)
- Fix a little unsorted results - [#304](https://github.com/qarmin/czkawka/pull/304)
- Fix Appimage(external bug) - [#299](https://github.com/qarmin/czkawka/issues/299)
- Fix error with saving results of name duplicates - [#307](https://github.com/qarmin/czkawka/pull/307)
- Update to Rust 1.5.1 - [#302](https://github.com/qarmin/czkawka/pull/302)

## Version 3.0.0 - 11.03.2021r

- Option to not ignore hardlinks - [#273](https://github.com/qarmin/czkawka/pull/273)
- Hardlink support for GUI - [#276](https://github.com/qarmin/czkawka/pull/276)
- New settings window - [#262](https://github.com/qarmin/czkawka/pull/262)
- Unify file removing - [#278](https://github.com/qarmin/czkawka/pull/278)
- Dryrun in duplicates CLI - [#277](https://github.com/qarmin/czkawka/pull/277)
- Option to turn off cache - [#263](https://github.com/qarmin/czkawka/pull/263)
- Update Image dependency and fix crashes - [#270](https://github.com/qarmin/czkawka/pull/270), [e3aca69](https://github.com/qarmin/czkawka/commit/e3aca69499966499413e4b7cd4d1037bec6a5d68)
- Add confirmation dialog when trying to remove all files in group - [#281](https://github.com/qarmin/czkawka/pull/281)
- Add confirmation dialog when removing files with delete key - [#282](https://github.com/qarmin/czkawka/pull/282)
- Open file when clicking at the Enter button - [#285](https://github.com/qarmin/czkawka/pull/285)
- Allow to put files to trash instead fully remove them - [#284](https://github.com/qarmin/czkawka/pull/284)

## Version 2.4.0 - 22.02.2021r

- Add about dialog - [#226](https://github.com/qarmin/czkawka/pull/226)
- Remove checking for ico in similar images - [#227](https://github.com/qarmin/czkawka/pull/227)
- Change progress dialog to progress window - [#229](https://github.com/qarmin/czkawka/pull/229)
- Restore snap confinement - [#218](https://github.com/qarmin/czkawka/pull/218), [8dcb718](https://github.com/qarmin/czkawka/commit/8dcb7188434e1c1728368642e17ccec29a4b372d)
- Add support for CRC32 and XXH3 hash - [#243](https://github.com/qarmin/czkawka/pull/243)
- Add delete method to replace duplicate files with hard links - [#236](https://github.com/qarmin/czkawka/pull/236)
- Add checking for broken music opt-in - [#249](https://github.com/qarmin/czkawka/pull/249)
- Allow to save to file similar images results - [10156ccfd3](https://github.com/qarmin/czkawka/commit/10156ccfd3ba880d26d4bbad1e025b0050d7753b)
- Keep original file if replacing duplicate with hardlink fails - [#256](https://github.com/qarmin/czkawka/pull/256)
- Fix Windows theme - [#265](https://github.com/qarmin/czkawka/pull/265)
- Windows taskbar progress support - [#264](https://github.com/qarmin/czkawka/pull/264)
- Ignore duplicates if those are hard links - [#234](https://github.com/qarmin/czkawka/pull/234)
- Support the hash type parameter in the CLI - [#267](https://github.com/qarmin/czkawka/pull/267)
- Use one implementation for all hash calculations - [#268](https://github.com/qarmin/czkawka/pull/268)
- Disable for now broken tga and gif files - [#270](https://github.com/qarmin/czkawka/pull/270)

## Version 2.3.2 - 21.01.2021r

- Add support for moving selection by keyboard to update similar image preview [#223](https://github.com/qarmin/czkawka/pull/223)

This version is only needed to test flatpak build

## Version 2.3.1 - 20.01.2021r

- Added flatpak support - [#203](https://github.com/qarmin/czkawka/pull/203)
- Spell fixes - [#222](https://github.com/qarmin/czkawka/pull/222), [#219](https://github.com/qarmin/czkawka/pull/219)

## Version 2.3.0 - 15.01.2021r

- Add cache for duplicate finder - [#205](https://github.com/qarmin/czkawka/pull/205)
- Add cache for broken files - [#204](https://github.com/qarmin/czkawka/pull/204)
- Decrease ram usage - [#212](https://github.com/qarmin/czkawka/pull/212)
- Add support for finding broken zip and audio files - [#210](https://github.com/qarmin/czkawka/pull/210)
- Sort Results by path where it is possible - [#211](https://github.com/qarmin/czkawka/pull/211)
- Add missing popover info for invalid symlinks - [#209](https://github.com/qarmin/czkawka/pull/209)
- Use the oldest available OS in Linux and Mac CI and the newest on Windows - [#206](https://github.com/qarmin/czkawka/pull/206)
- Add broken files support - [#202](https://github.com/qarmin/czkawka/pull/202)
- Remove save workaround and fix crashes when loading/saving cache - [#200](https://github.com/qarmin/czkawka/pull/200)
- Fix error when closing dialog progress by X - [#199](https://github.com/qarmin/czkawka/pull/199)

## Version 2.2.0 - 11.01.2021r

- Adds Mac GUI - [#160](https://github.com/qarmin/czkawka/pull/160)
- Use master gtk plugin again - [#179](https://github.com/qarmin/czkawka/pull/179)
- Only show preview when 1 image is selected - [#183](https://github.com/qarmin/czkawka/pull/183)
- Add buffered write/read - [#186](https://github.com/qarmin/czkawka/pull/186)
- Fix included/excluded files which contains commas - [#195](https://github.com/qarmin/czkawka/pull/195)
- Move image cache to cache from config dir - [#197](https://github.com/qarmin/czkawka/pull/197)
- Reorganize GUI Code(no visible changes) - [#184](https://github.com/qarmin/czkawka/pull/184), [#184](https://github.com/qarmin/czkawka/pull/184), [#189](https://github.com/qarmin/czkawka/pull/189), [#190](https://github.com/qarmin/czkawka/pull/190), [#194](https://github.com/qarmin/czkawka/pull/194)

## Version 2.1.0 - 31.12.2020r

- Hide preview when deleting images or symlinking it - [#167](https://github.com/qarmin/czkawka/pull/167)
- Add manual adding of directories - [#165](https://github.com/qarmin/czkawka/pull/165), [#168](https://github.com/qarmin/czkawka/pull/168)
- Add resizable top panel - [#164](https://github.com/qarmin/czkawka/pull/164)
- Add support for delete button - [#159](https://github.com/qarmin/czkawka/pull/159)
- Allow to select multiple entries in File Chooser - [#154](https://github.com/qarmin/czkawka/pull/154)
- Add cache support for similar images - [#139](https://github.com/qarmin/czkawka/pull/139)
- Add selecting images with its size - [#138](https://github.com/qarmin/czkawka/pull/138)
- Modernize popovers code and simplify later changes - [#137](https://github.com/qarmin/czkawka/pull/137)

## Version 2.0.0 - 23.12.2020r

- Add Snap support - [ee3d4](https://github.com/qarmin/czkawka/commit/ee3d450552cd0c37a114b05c557ff9381ef92466)
- Select longer names by default - [#113](https://github.com/qarmin/czkawka/pull/113)
- Add setting for deletion confirmation dialog - [#114](https://github.com/qarmin/czkawka/pull/114)
- Add button to hide/show text view errors - [#115](https://github.com/qarmin/czkawka/pull/115)
- Remove console window in Windows - [#116](https://github.com/qarmin/czkawka/pull/116)
- Add custom selection/unselection - [#117](https://github.com/qarmin/czkawka/pull/117)
- Add Image preview to similar images - [#118](https://github.com/qarmin/czkawka/pull/118)
- Remove orbtk frontend - [#119](https://github.com/qarmin/czkawka/pull/119)
- Update Icon - [#120](https://github.com/qarmin/czkawka/pull/120)
- Add setting button to disable/enable previews(enabled by default) - [#121](https://github.com/qarmin/czkawka/pull/121)
- Add button to enable/disable in settings text view errors - [#122](https://github.com/qarmin/czkawka/pull/122)
- Add support for symbolic links - [#123](https://github.com/qarmin/czkawka/pull/123)
- Add support for checking for invalid symlinks - [#124](https://github.com/qarmin/czkawka/pull/124)
- Add new windows dark theme - [#125](https://github.com/qarmin/czkawka/pull/125)
- Fix appimage crash by adding PNG version of icon - [#126](https://github.com/qarmin/czkawka/pull/126)
- Split symlink path to two path and file name - [#127](https://github.com/qarmin/czkawka/pull/127)
- Add option to open folders by double right click - [#128](https://github.com/qarmin/czkawka/pull/128)
- Add minimal similarity level - [#129](https://github.com/qarmin/czkawka/pull/129)
- Show errors in image previewer when failed to generate it - [#130](https://github.com/qarmin/czkawka/pull/130)
- Added instruction - [58e6221a](https://github.com/qarmin/czkawka/commit/58e6221a0e02d17d07c71152f56b948f616751a8), [598aec345e](https://github.com/qarmin/czkawka/commit/598aec345e9f5ac199fc3d642c0699d5228100a6), [afaa402b](https://github.com/qarmin/czkawka/commit/afaa402b31526aa8e6b47f3670bc62b26ad9f60f)

## Version 1.5.1 - 08.12.2020r

- Fix errors in progress bar caused by dividing by 0 - [#109](https://github.com/qarmin/czkawka/pull/109)
- Add option to save file, store settings and load them - [#108](https://github.com/qarmin/czkawka/pull/108)
- Center dialog to current window - [a04](https://github.com/qarmin/czkawka/commit/a047380dbe8aa4d04f9c482364469e21d231fab2)

## Version 1.5.0 - 02.12.2020r

- Added progress bar - [#106](https://github.com/qarmin/czkawka/pull/106)
- Removed unused buttons - [#107](https://github.com/qarmin/czkawka/pull/107)

## Version 1.4.0 - 09.11.2020r

- Multithreading Support to most modules - [#98](https://github.com/qarmin/czkawka/pull/98) [#99](https://github.com/qarmin/czkawka/pull/99) [#100](https://github.com/qarmin/czkawka/pull/100) [#101](https://github.com/qarmin/czkawka/pull/101)
- Simplify GUI code [#96](https://github.com/qarmin/czkawka/pull/96)
- Group similar images - [#97](https://github.com/qarmin/czkawka/pull/97)
- Add select buttons to each type of mode - [#102](https://github.com/qarmin/czkawka/pull/102)
- Fix GUI behavior in GUI when deleting similar image - [#103](https://github.com/qarmin/czkawka/pull/103)
- Add new similarity level - [#104](https://github.com/qarmin/czkawka/pull/104)

## Version 1.3.0 - 02.11.2020r

- Appimage support - [#77](https://github.com/qarmin/czkawka/pull/77)
- Removed warnings about non-existed excluded directories - [#79](https://github.com/qarmin/czkawka/pull/79)
- Updated README - [8ec](https://github.com/qarmin/czkawka/commit/8ecde0fc9adb3e6cedf432c4ba749e698b645a7a)
- Added pre hash support(speedup for searching big duplicates) - [#83](https://github.com/qarmin/czkawka/pull/83)
- Support for searching duplicates by file name - [#84](https://github.com/qarmin/czkawka/pull/84)
- Added support for checking for zeroed file - [#88](https://github.com/qarmin/czkawka/pull/88)
- Refactored GUI code to faster and safer changing/adding code - [#89](https://github.com/qarmin/czkawka/pull/89)
- Added some missing options to CLI in some modes - [#90](https://github.com/qarmin/czkawka/pull/90)
- Implemented finding duplicates by music tags - [#95](https://github.com/qarmin/czkawka/pull/95)

## Version 1.2.1 - 17.10.2020r

- Make image similarity search significantly faster. [#72](https://github.com/qarmin/czkawka/pull/72)
- Improve similar images GUI a little and add sorting to Similarity Enum [#73](https://github.com/qarmin/czkawka/pull/73)
- Improve deleting files in Similar files in GUI [#75](https://github.com/qarmin/czkawka/pull/75)

## Version 1.2.0 - 15.10.2020r

- Replace String with PathBuf for paths [#59](https://github.com/qarmin/czkawka/pull/59)
- Add test suite to PR [#65](https://github.com/qarmin/czkawka/pull/65)
- Support for finding similar images to CLI [#66](https://github.com/qarmin/czkawka/pull/66)
- Fix grammar-related errors and Ponglish expressions [#62](https://github.com/qarmin/czkawka/pull/62), [#63](https://github.com/qarmin/czkawka/pull/63)
- Don't delete by default files in duplicate finder in CLI - [23f203](https://github.com/qarmin/czkawka/commit/23f203a061e254275c95ca23ca4f1a78bd941f02)
- Support for finding similar images to GUI [#69](https://github.com/qarmin/czkawka/pull/69)
- Add support for opening files/folders from GUI with double-click [#70](https://github.com/qarmin/czkawka/pull/70)

## Version 1.1.0 - 10.10.2020r

- Windows support [#58](https://github.com/qarmin/czkawka/pull/58)
- Improve code quality/Simplify codebase [#52](https://github.com/qarmin/czkawka/pull/52)
- Fixed skipping some correct results in specific situations [#52](https://github.com/qarmin/czkawka/pull/52#discussion_r502613895)
- Added support for searching in other thread [#51](https://github.com/qarmin/czkawka/pull/51)
- Divide CI across files [#48](https://github.com/qarmin/czkawka/pull/48)
- Added ability to stop task from GUI [#55](https://github.com/qarmin/czkawka/pull/55)
- Fixed removing directories which contains only empty directories from GUI [#57](https://github.com/qarmin/czkawka/pull/57)

## Version 1.0.1 - 06.10.2020r

- Replaced default argument parser with StructOpt [#37](https://github.com/qarmin/czkawka/pull/37)
- Added all(except macOS GTK build) builds to CI where can be freely downloaded [#41](https://github.com/qarmin/czkawka/pull/41) [#39](https://github.com/qarmin/czkawka/pull/39)
- App can be downloaded also from Arch AUR and Cargo [#36](https://github.com/qarmin/czkawka/pull/36)
- Fixed crash with invalid file modification date [#33](https://github.com/qarmin/czkawka/issues/33)
- Upper tabs can hide and show when this is necessary [#38](https://github.com/qarmin/czkawka/pull/38)
- Fixed crash when file/folder name have non Unicode character [#44](https://github.com/qarmin/czkawka/issues/44)
- Added support for finding similar pictures in GUI [#69](https://github.com/qarmin/czkawka/issues/69)

## Version 1.0.0 - 02.10.2020r

- Added confirmation dialog to delete button
- Updated Readme
- Tested a lot app, so I think that it version 1.0.0 can be freely released

## Version 0.1.4 - 01.10.2020r

- Fixes -f default argument
- Added save button to GUI
- Cleaned a little code
- Deleting files and folders i GUI
- Support for all notebooks items in GUI
- Support for deleting and adding directories to search and to exclude in GUI
- Support for light themes in GUI
- Changed SystemTime to u64 from EPOCH_TIME
- Selective selecting of rows duplicate finder in GUI
- Changed minimum version of GTK to 3.22
- Added save system to GUI
- Added Big, Temporary and Empty folders finder to GUI

## Version 0.1.3 - 27.09.2020r

- Big code refactoring - now is a lot of easier create new modules and maintain old ones
- Added finding empty files
- Added new option to find duplicates by checking hash max 1MB of file
- Added support for finding temporary folder finder
- Improved README
- Simplify CLI help and improve it

## Version 0.1.2 - 26.09.2020r

- Add basic search empty folders in GTK GUI
- Remember place where button are placed
- Read and parse more values from GUI
- Print errors/warnings/messages to text field in GUI
- Add upper notebook with included, excluded directories, items and extensions
- Improve a little GUI
- Add version argument which print version e.g. `czkawka_gui --version`
- Simple Empty folder support in GUI
- The biggest files support in CLI

## Version 0.1.1 - 20.09.2020r

- Added images to readme
- Better GTK buttons and glade file
- Basic search in GTK
- Cleaned core from println
- Core functions doesn't use now process::exit(everything is done with help of messages/errors/warnings)
- Added support for non-recursive search
- Improved finding number and size of duplicated files
- Saving results to file
- Print how much data was read by duplicate finder(debug only)
- Added GitHub CI
- Only debug build prints debug information's
- Clean code
- Add basic idea config to misc folder

## Version 0.1.0 - 07.09.2020r

- Initial Version
- Duplicate file finder
- Empty folder finder
- Very WIP Orbtk GUI frontend
- Basic GTK Frontend(without any logic)
- CLI

## Initial commit - 26.08.2020r
