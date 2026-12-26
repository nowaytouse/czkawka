**English** · [简体中文](README.zh-CN.md)

<div align="center"><img src="https://github.com/user-attachments/assets/f5e4b290-d001-4cf4-9f52-dab65a30e441" alt="krokiet_logo" width="600" /></div>
     
**Krokiet** ((IPA: [ˈkrɔcɛt]), "croquette" in Polish) new generation GUI frontend, simple, multiplatform, fast and free app to remove unnecessary files from your computer.

## Features

- **Written in memory-safe Rust** - almost 100% unsafe code free
- **Amazingly fast** - due multithreading and efficient algorithms
- **Free, Open Source without any ads**
- **Multiplatform** - runs on Linux, Windows, macOS and FreeBSD across x86, ARM and RISC-V systems
- **Cache support** - second and further scans should be much faster than the first one
- **Easy to run, easy to compile** - minimal runtime and build dependencies, portable version available
- **CLI frontend** - for easy automation
- **GUI frontend** - Krokiet uses Slint
- **Core library** - allows to reuse functionality in other apps
- **No spying** - Czkawka does not have access to the Internet, nor does it collect any user information or statistics
- **Multilingual** - support multiple languages like Polish, English or Italian
- **Multiple tools to use**:
    - **Duplicates** - Finds duplicates based on file name, size or hash
    - **Empty Folders** - Finds empty folders with the help of an advanced algorithm
    - **Big Files** - Finds the provided number of the biggest files in given location
    - **Empty Files** - Looks for empty files across the drive
    - **Temporary Files** - Finds temporary files
    - **Similar Images** - Finds images which are not exactly the same (different resolution, watermarks)
    - **Similar Videos** - Looks for visually similar videos
    - **Same Music** - Searches for similar music by tags or by reading content and comparing it
    - **Invalid Symbolic Links** - Shows symbolic links which point to non-existent files/directories
    - **Broken Files** - Finds files that are invalid or corrupted
    - **Bad Extensions** - Lists files whose content not match with their extension
    - **Exif Remover** - Removes Exif metadata from various file types
    - **Video Optimizer** - Crops from static parts and converts videos to more efficient formats
    - **Bad Names** - Finds files with names that may be not wanted (e.g., containing special characters)

![Krokiet](https://github.com/user-attachments/assets/3cc7ec6a-3d6a-42cb-9d33-4b0f0c547af6)

Changelog about each version can be found in [CHANGELOG.md](CHANGELOG.md).

New releases can be found in [Github releases](https://github.com/qarmin/czkawka/releases) and nightly builds also in [Nightly releases](https://github.com/qarmin/czkawka/releases/tag/Nightly)

You can read more about the 12.0 release, its new features, and the issues that were fixed in the following articles:
- English article - https://medium.com/@qarmin/krokiet-czkawka-12-0-6fa09c43c3b9
- Polish article - https://medium.com/@qarmin/krokiet-czkawka-12-0-c5dad2116793

## Fork-specific features (master branch)

This fork tracks upstream [`qarmin/czkawka`](https://github.com/qarmin/czkawka) `master` (merged through `0dd9cb04`, release `12.0.2`, checked 2026-12-14). The fork adds:

`master` is the fork's only development and publication branch. The former `all-features`, feature, experimental and backup branches were consolidated and retired on 2026-10-30. Their commit histories remain reachable from `master`; preserve any existing external recovery archives and verify their availability before relying on them. All maintained fork features remain on this branch.

### From upstream (merged regularly)

- **Geometric invariance (Similar Images)** - match mirrored/flipped images; optional 90-degree rotation (`Off` / `Mirror + Flip` / `Mirror + Flip + Rotate 90`). Similar-images cache files change when this setting changes; the cache is regenerated automatically.
- Other upstream fixes and features through 12.0.2 (see [CHANGELOG.md](CHANGELOG.md)).
- Upstream follow-up through `74f4ca94`: scan rows are prepared before bulk GUI publication, disk-usage selection uses a separate overlay, hardware encoder probing tries supported frame sizes, and Fedora dependency updates preserve real failure statuses. The fork retains its protected-row state and independent Exact File Names results in the new row pipeline.
- Upstream `1cdc6a43` adds disk-usage extension highlighting, treemap folder headers, per-preset chart settings, and native trash actions. Krokiet's disk-usage trash action checks file protection for the selected path and its descendants before moving anything.

### Fork-only

- **Duplicate scan exit codes** - `czkawka_cli dup` exits with `11` only when the selected method finds a match. Two files with equal sizes and different contents match in size mode but do not trigger `11` in hash mode. Use `-W` to return success on matches.
- **File protection** - mark any result as protected so it is never deleted, moved, hardlinked, symlinked or renamed by the app. Protected files stay visible in the results with an amber marker and a disabled checkbox, and are remembered across scans and restarts (stored in `protected_files.json`). Protect/unprotect a whole selection with the toolbar buttons, or a single file from the right-click context menu; clear the whole set from Settings.
- **Organize Files** - its **Find same names** action groups matching filenames, including extensions and letter case, across folders without comparing file contents or sizes. Its scan results and selections stay separate from Duplicate Files. Allowed extensions and the general file-size limits can restrict the scan. Selecting an image row shows the standard Krokiet preview when Image preview is enabled in this tab's subsettings. Matching names do not prove identical content; review results before using the existing protected-file, reference-folder, confirmation, and trash safeguards. Unsupported non-UTF-8 file paths are skipped with a warning instead of being grouped through lossy conversion.
  Renaming a result removes it from its old filename group and prunes orphaned groups; rescan to discover matches for the new name. Removing results resets focus, selection anchors and stale previews while preserving remaining checkboxes, reference rows and protection. Exports reflect the remaining visible groups. Property selection stays within each group, including zero-size files and tied timestamps.
- **Video Transcode** preserves existing outputs. Sidecars normally include the input extension and a counter if needed. For long names, a shortened prefix and a tag from the full filename keep the output name within 255 UTF-8 bytes. Overwrite requires a compatible MP4 container and verified streams. If the source is MOV or MKV, or a track would be lost, the original stays in place and the result is saved separately with a warning.
- **Media recovery** in Organize Files opens a read-only preview for a file or a folder tree. On macOS and Linux use **Find special media** to identify HDR, layered, high-bit-depth, animated or unusual video sources. **Restore JPEG from JXL** requires an independent byte-for-byte reconstruction with `djxl --reconstruct_jpeg` before publishing. A byte mismatch blocks recovery. Check decoder compatibility before concluding that the archive is damaged. [Recovery, selection and verification](docs/MEDIA_RECOVERY.md).
- **Folder Mirror** is the second action in Organize Files. By default it reorganizes existing files in A using B as a read-only template. Select **Make A an exact copy** to also copy missing files and replace changed contents. The main table previews both modes before manual Apply.
- **Similar Images extras** - hash sizes up to `8192`, **only same size** filter, **size ratio** filter, and exact byte size in results (on top of upstream similarity settings).
- **Select all except highest quality** - selection mode in Similar Images that spares the largest pixel count in each group (file size breaks ties). Its visibility can be changed in Settings and is remembered across restarts.
- **macOS scan notifications** - notification dispatch runs outside the GUI thread to avoid nested main-loop processing by the legacy notification backend.
- **Toolbars and results** - in smaller windows, hover over an icon to see its action. Scroll horizontally to reach more actions. Media recovery shows paths and detected features in separate columns. Hover over a row for the full text. Select a Folder Mirror row to review and copy both paths before applying the preview.
- **Simplified Chinese (zh-CN)** - Noto Sans SC is bundled in Krokiet; maintain it with `just sync-zh-cn`; system locales such as `zh`, `zh-CN`, and `zh-Hans-CN` map to zh-CN on first run.
- **Krokiet is the only GUI in this fork.** The workspace also includes the shared scanning engine and the CLI for automation. The legacy GTK interface and the Android frontend are retired.
- **Reliability maintenance** - Krokiet rejects existing rename destinations, including dangling symlinks, and orders batch renames to prevent intra-batch collisions. The regression harness validates fixture paths and creates fresh, non-overwriting test trees. These checks are not a sandbox against concurrent external filesystem changes.

### Comparing media after a metadata edit

In **Similar Images**, enable **Match exact decoded pixels** to group still JPEG, PNG, WebP, BMP and QOI files with the same native decoded pixels, dimensions, sample type, alpha and orientation. Descriptive EXIF/XMP and ICC profiles are outside the comparison. Different profiles can display the same samples differently. Lower the global minimum file size when scanning small pictures. For small visible edits or lossy recompression, use the perceptual mode and enter a bit distance. Zero there means equal perceptual fingerprints.

In **Similar Videos**, **Match exact encoded media packets** compares the reported hashes of all encoded stream packets, including audio, together with order, timing and codec details. It needs FFprobe. Container comments, titles and chapters can differ. For re-encodes or changed frames, use visual sampling instead. Custom sampling allows up to 32 windows and a requested intro skip of 3600 seconds, still capped at 15% of each video.

### Hiding filenames before sync

On macOS and Linux, open **Organize Files → Filename privacy**. Select the folder, choose a new private backup **outside the synced folder**, and confirm. Each regular file receives a random opaque name without an extension. Identical content receives independent names. The backup contains the original names in plain text. Keep it in a private location. Directory names, file contents, embedded metadata, file sizes and provider history are outside this operation.

Use **Restore original filenames** with the original tree or a downloaded copy retaining the same relative directories. Recovery verifies the complete BLAKE3 file content, skips entries already restored and stops on missing files, name conflicts or changed bytes. A partial rename can be recovered with the same backup.

### Using Folder Mirror

1. In **Organize Files**, choose **Folder Mirror**. Select A (the folder to reorganize) and B (the read-only template). In the default organizer, files at matching relative paths keep their contents and missing files are listed for review. In exact-copy mode A receives B's ordinary file bytes and directory layout, including empty directories. Missing, changed and extra items are counted separately. Replaced and extra A entries are recoverable together. After applying, the app checks the resulting structure and full BLAKE3 hashes against B. Links, special files and nonempty macOS resource forks stop this mode. Permissions, timestamps, other extended attributes and Windows alternate streams are outside its equivalence check.
2. Click **Preview**. Sort or resize the main table and select a row to inspect its full paths. A unique matching filename and extension can move within A even when its contents differ from B. With content matching enabled, a unique BLAKE3 match can also resolve a renamed file. Similar image and video candidates stay in place for review. A media candidate that cannot be assessed remains pending when there is a potential counterpart.
3. Click **Apply plan** after reviewing the destinations. With grouped Trash enabled, surplus paths such as `E/bbbb/cccc` and `F/aaaa/gggg` appear under a single `C-Krokiet-*` folder in the system Trash. An empty template can send all entries of A to this folder, as shown in the preview. Each run keeps `plan.json` and `completed.jsonl` in a private recovery folder next to A. If the system rejects the transfer, the batch stays in that recovery folder and the error gives its path.
4. To archive locally instead, turn off **Send extras to Trash as one folder** and select a separate same-volume C. Extras keep their relative paths under `C/krokiet-mirror-*/files/`. Both the content-matching and grouped-Trash choices are saved in the current settings preset. Changing them or picking another folder invalidates the preview.

A and B must be separate, non-nested folders. The grouped-Trash mode needs a writable parent on A's filesystem. Native moves refuse overwrites. Protected paths, reference folders, stale plans, filesystem links and file/directory conflicts stop Apply. Keep other writers out of these folders during Apply. If an operation is interrupted between a move and its journal entry, inspect the recorded source and destination before retrying.

### Assessing a group of similar images

In **Similar Images**, select a result and open **Best version assessment**. The comparison view shows the files in the group, their dimensions, byte sizes, local modification dates and available EXIF original dates. A unique largest pixel count identifies a candidate to inspect first. Ties, missing dimensions and missing or conflicting dates are reported. The assessment leaves file contents, timestamps and row selections intact. Embedded dates are evidence about a copy; confirmation of an author's publication date requires a separate source.

### Local macOS app

Install [Smart Build](https://github.com/nowaytouse/smart-build) 0.6.0 or newer for local builds. The local app enables the HEIF, AVIF, LibRaw, FemtoVG WGPU and Vello features alongside the defaults.

```sh
cargo +nightly install --locked --git https://github.com/nowaytouse/smart-build.git --rev "$(cat .github/smart-build-revision)" smart-build
just app --stage
```

For release builds, run this from the repository root in a subshell to isolate the tested tool from your usual command.

```bash
(
  set -eu
  revision=$(cat .github/smart-build-revision)
  [[ "$revision" =~ ^[0-9a-f]{40}$ ]]
  export PATH="$PWD/target/release-tools/bin:$PATH"
  cargo install --locked --git https://github.com/nowaytouse/smart-build.git --rev "$revision" --root "$PWD/target/release-tools" smart-build
  [[ "$(smart-build --version)" == *"($revision)" ]]
  just app --stage
)
```

Inspect the signed candidate in `.smart-build/`. Use `just app` to update the repository's Krokiet.app, then `just app --check`. Use `just app --adopt` only for the first migration of a trusted local bundle with matching identity. It retains the previous app.

### FFmpeg and FFprobe in Krokiet

Video tools check the executable paths set through `CZKAWKA_FFMPEG` and `CZKAWKA_FFPROBE` first, then check the app's PATH. On macOS they also search `/opt/homebrew/bin`, `/usr/local/bin` and `/opt/local/bin`. Krokiet validates the programs and gives the Similar Videos engine access to the selected paths within the app process.

### Dependency stack (fork maintenance)

**Rolling latest-stable dependencies are a fork feature.** `just upgrade-check` previews workspace/standalone Rust requirements, transitive updates and Python tools, and reports the current releases of contract exceptions. `just upgrade` updates Cargo lockfiles and refreshes the local Python lock with stable releases. Python tools use rolling lower bounds rather than exact freezes. Changes still require API migration, feature validation and the normal quality gates before publication. Build-tool and container versions are reviewed alongside Rust crates; prereleases are opt-in. See [DEPENDENCIES.md](DEPENDENCIES.md) for the procedure and reviewed exceptions.

Farbfeld (`.ff`) scans and previews retain 16-bit RGBA support through the image crate after the ImagIA 0.3 migration.

The fork keeps exact **bincode 2.0.1** with the legacy wire format so existing cache binaries remain readable; bincode 3.0.0 is a non-compiling retirement notice, not a usable update. Krokiet uses **Slint 1.19.1** runtime/build requirements in `[workspace.dependencies]`, permitting compatible patch releases instead of exact pins. Fontique stays on the 0.12 API series used by Slint. The upgrader flags later Slint minor and major releases for review. `Cargo.lock` records exact resolved versions for reproducibility. Cargo builds launched within this repository share its root `target` directory, including standalone tools; `CARGO_TARGET_DIR` can still override it. See [CHANGELOG.md](CHANGELOG.md) under *Fork Modifications*.

The fork maintains **16 Python helpers and four regression test modules** on **Python 3.15+**. They cover translations, release preparation, source checks, test assets and benchmarks. The screenshot helper `misc/screens.sh` also uses the same uv project for its configuration step.

`misc/pyproject.toml` requires Python `>=3.15` without an upper bound, targets 3.15 in Ruff/mypy, and declares rolling stable requirements with optional `plots` and `test-assets` extras for pandas/matplotlib/tabulate and Pillow/HEIF. Maintenance recipes select this uv project instead of the system Python; run individual scripts with `uv run --project misc python <script>` and optional tools with `uv run --project misc --extra <name> python <script>`. Generating AV1 test assets also requires FFmpeg. The external Flatpak generator uses an isolated uv environment, Python `>=3.15` and its own upstream dependency metadata. `just fix` also runs the validator's path-preservation regression tests. Python is a maintenance requirement; the Rust apps do not acquire a Python runtime dependency. See [DEPENDENCIES.md](DEPENDENCIES.md) for setup, versions and validation limits.

Quality CI runs on `master`, uses the committed lockfile, checks default and software-only feature configurations, and runs workspace regression tests. Only downloaded Cargo sources are cached, not compiled build directories.

Moving `ubuntu-latest` jobs explicitly select the current GitHub-hosted GA image, **Ubuntu 26.04**, avoiding the migration notice. Linux native-decoder artifact builders keep their **Ubuntu 24.04** ABI baseline. Development, CI builds and the Docker build environment follow rolling Rust `nightly`. The minimum-version regression job explicitly uses Rust `1.100.0`. Docker uses verified digest-pinned **Ubuntu 26.10**. These are separate compatibility and reproducibility contracts, not blanket version freezes.

### Maintaining the fork

Check **About > Diagnostic Info** for the Git revision of the running app. Several builds may share a version number. On macOS a Cargo build updates the executable in the target directory. Finder launches the executable embedded in the app bundle.

```bash
git switch master
git pull --ff-only origin master
git fetch upstream
git merge upstream/master   # keep the retired frontends out and preserve Krokiet features
just upgrade-check          # review latest stable dependencies and migrate available updates
just fix
just clip
cargo test --locked --workspace
```

After reviewing and committing the intended changes, push only `origin/master`, pull with `--ff-only`, and verify zero ahead/behind against the fetched fork branch, no upstream lag and a clean worktree. Preserve existing edits, stashes and recovery archives. Do not recreate retired long-lived branches for routine maintenance.

See [AGENTS.md](AGENTS.md) for i18n (`just sync-zh-cn`) and architecture notes.

## Usage, installation, compilation, requirements, license

Each tool uses different technologies, so you can find instructions for each of them in the appropriate file:

- [Krokiet GUI (Slint frontend)](krokiet/README.md)</br>
- [Czkawka CLI](czkawka_cli/README.md)</br>
- [Czkawka Core](czkawka_core/README.md)</br>

## Other apps

There are many similar applications to Czkawka on the Internet, which do some things better and some things worse:

### GUI

- [DupeGuru](https://github.com/arsenetar/dupeguru) - Many options to customize
- [FSlint](https://github.com/pixelb/fslint) - A little outdated, but still have some tools not available in Czkawka
- [AntiDupl.NET](https://github.com/ermig1979/AntiDupl) - Shows a lot of metadata of compared images
- [Video Duplicate Finder](https://github.com/0x90d/videoduplicatefinder) - Finds similar videos(surprising, isn't it)

### CLI

Due to limited time, the biggest emphasis is on the GUI version so if you are looking for really good and feature-packed
console apps, then take a look at these:

- [Fclones](https://github.com/pkolaczk/fclones) - One of the fastest tools to find duplicates; it is written also in
  Rust
- [Rmlint](https://github.com/sahib/rmlint) - Nice console interface and also is feature packed
- [RdFind](https://github.com/pauldreik/rdfind) - Fast, but written in C++ ¯\\\_(ツ)\_/¯


## Projects using Czkawka

Czkawka exposes its common functionality through a crate called **`czkawka_core`**, which can be reused by other projects.

It is written in Rust and is used by the Czkawka CLI and Krokiet.

It is also used by external projects, such as:

- **Czkawka Tauri** - https://github.com/shixinhuang99/czkawka-tauri - A Tauri-based GUI frontend for Czkawka.
- **page-dewarp** - https://github.com/lmmx/page-dewarp - A library for dewarping document images using a cubic sheet model.

Bindings are also available for:

- **Python** - https://pypi.org/project/czkawka/

Some projects work as wrappers around `czkawka_cli`. Without directly depending on `czkawka_core`, they allow simple scanning and retrieving results in JSON format:

- **Schluckauf** - https://github.com/fadykuzman/schluckauf

## Thanks

Big thanks to Pádraig Brady, creator of fantastic FSlint, because without his work I wouldn't create this tool.

Thanks also to all the people who contributed to the project in every possible way

Also, I really appreciate work of people that create crates on which Czkawka is based and for that I try to report bugs to make it even better.

## How to help?

- **Creating issues** - Mainly related to bugs, oddly behaving functionality, etc. As you can see from the issue tracker, there are plenty of ideas for new features, but most of them are either difficult to implement or not aligned with the vision of the project, which evolves slightly over time.
- **Creating pull requests** - Bug fixes are of course very welcome. Regarding new features, it is best to consult with me before implementing them to confirm they align with the project vision. A POC implemented in Rust as external script/project would be useful, especially for more complex features, to ensure there are no technical limitations.
- **Updating translations** - The project uses the Crowdin platform, where translations can be created and updated. In the case of a new release and missing translations, I use machine translation, which is often inaccurate, so updating translations is highly appreciated.
- **Creating packages for various platforms** - Due to the difficulties related to adding and maintaining support for each new platform, such as learning package formats like deb or rpm, creating installers and packages, I decided to mainly focus on providing prebuilt binaries. However, having the project available in distribution repositories or in projects such as Chocolatey, Homebrew or Winget would be beneficial for users who prefer centralized repositories.
- **Creating articles, videos, tutorials, etc.** - Any material that helps people better understand this program and its capabilities is welcome.
- **Recommending it to friends, family, coworkers, etc.** - This is probably the simplest way to help the project become even more popular, which gives me motivation to continue developing the program. Here are a few example ways to naturally mention this program in a regular conversation:

**S** - Someone  
**Y** - You  

### Situation 1:

- **S** - Hey Anon, I have a lot of junk on my disk, what should I do?
- **Y** - Download Krokiet/Czkawka. They are completely free and works on almost every system.
- **S** - Thanks man!

### Situation 2:

- **S** - I am so thirsty...
- **Y** - Have you heard about Krokiet/Czkawka?
- **S** - Wait, what?
- **Y** - Krokiet and Czkawka, in case you did not know, let you clean unnecessary files from your disk. They are completely free...
- **S** - That is nice, but I am thirsty...
- **Y** - ...they work on Windows, Linux and macOS, and some people even port them to FreeBSD...


## AI Policy
The vast majority of the code in this project was written by me (qarmin) without using AI. However, as AI tools have improved and can significantly simplify development and reduce boilerplate, I see no reason to forbid their use. I have also added a AGENTS.md file to the repo to make it easier to provide AI tools with context about the project’s style and code structure.

That said, every pull request, whether created with AI or not, must meet proper quality standards. The author must be able to clearly explain what the code does, without relying on AI for that explanation. I manually review every PR and test each change, so the risk of incorrect code slipping through is low. Still, to avoid wasting time, please refrain from submitting AI Slop PRs.

## Officially Supported Projects
This fork publishes and validates Krokiet and the Czkawka CLI.

Czkawka does not have an official website, so do not trust any sites that claim to be the official one.  

If you use packages from unofficial sources, make sure they are safe.

## License

All images and audio files are licensed under the [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) license.

Czkawka Core and CLI are licensed under the [MIT](https://mit-license.org/) license. Krokiet is licensed under [GPL-3.0-only](https://www.gnu.org/licenses/gpl-3.0.en.html) due to Slint license requirements.

## Donations

If you are using the app, I would appreciate a donation for its further development, which can be
done [here](https://github.com/sponsors/qarmin).
