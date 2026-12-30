# Rolling dependency maintenance

The fork tracks stable releases on `master`, including major upgrades. Prereleases require explicit approval.
Krokiet is the only GUI. A platform-specific package in `Cargo.lock` can be transitive.
Use `cargo tree --locked -p krokiet` to check the active target.

## Update procedure

1. Check HEAD, remotes, worktree and index flags. Preserve local edits, stashes, app bundles and backups.
2. Install `cargo-edit` if needed (`cargo install cargo-edit --locked`). Run `just upgrade-check`
   to preview the workspace, five standalone projects and the Python lock. It also looks up
   `bincode`, `fontique` and `little_exif` separately. Review their published versions, security notices and [exceptions](#reviewed-exceptions).
3. Run `just upgrade` to apply the same update steps after review. Both recipes discover major
   versions and ignore Rust version constraints during resolution. Check the resulting diff for
   new requirements and migrate affected callers. If a usable stable release needs a newer Rust
   minimum, update it consistently and test that toolchain. Keep optional decoders, renderers,
   protection, legacy caches and hash sizes up to 8192 working.
4. Review [Python lower bounds](misc/pyproject.toml) separately. `just upgrade` refreshes the ignored
   `misc/uv.lock` with prereleases disallowed. Check the `editpe` requirement in
   [the Windows manifest template](misc/add_icon_exe/Cargo.toml) manually because it has no source target.
   Verify Actions against full release commit SHAs and container bases against stable official digests.
5. Run `just fix` and `just clip`, review their changes, then run `cargo test --locked --workspace`. Check
   each changed standalone project using its own manifest. Exercise optional native decoders
   on supported platforms. The graphical e2e tool needs Linux/X11. Record actual GUI checks separately.
6. Inspect the whole diff, run `git diff --check` and record changes and exceptions for the fork
   changelog. For authorized publication, stage intended paths explicitly, use an `[AI]` title
   and follow the [fork handoff](README.md#maintaining-the-fork). Keep updates on `origin/master`.
   Updating dependencies does not require changing the upstream repository, remote default branch,
   installed apps or release binaries.

## Reviewed exceptions

| Dependency | Current contract | Reason and exit condition |
|------------|------------------|---------------------------|
| `bincode` | Exact `2.0.1`, serde with legacy variable-integer encoding | Published `3.0.0` is a retirement notice whose source deliberately fails compilation and has no serde feature. Review alternatives on each pass. Require byte-level compatibility fixtures for existing 1.3+ caches or version the new files and document invalidation. |
| Slint family | Shared `~1.19.1` runtime/build requirements with Fontique `0.12` | Keep Slint and Krokiet on the same Fontique API series so the Linux `fontconfig-dlopen` feature applies to Slint. Coordinate later Fontique API updates with Slint, and preserve renderer support and the bundled Chinese font. |
| `little_exif` | Exact upstream revision [`d3dd078e`](https://github.com/TechnikTobi/little_exif/commit/d3dd078ec333b119d7daa74a0805ca97fe38a09d) | Published `0.6.23` still resolves the vulnerable `quick-xml 0.37.5`. The upstream fix uses `0.41.0`. `just upgrade-check` reports new registry releases. Return to the registry and remove the updater exclusion when a release includes the fix and the locked audit and synthetic EXIF tests pass. |
| `jxl-jbr` | [Local reconstruction patch](vendor/jxl-jbr/MFB-PATCH.md) | Keep the patch until upstream passes the progressive subsampling, LF smoothing, full-byte JPEG and invalid-input regressions. Confirm complete JPEG bytes with an independent decoder. |
| Linux release ABI | Explicit Ubuntu 24.04 artifact builders | Native decoder builds must retain the system-library baseline of supported distributions. Review that baseline before moving those jobs to the newer Ubuntu image used for quality checks. |
| macOS Skia | Platform-compatible feature set | Test Metal and Vulkan separately until upstream provides a combined macOS artifact. Preserve the supported backends on other platforms. |

The bincode [published source](https://docs.rs/crate/bincode/3.0.0/source/src/lib.rs) documents its retirement. The `little_exif` revision addresses [RUSTSEC-2026-0194](https://rustsec.org/advisories/RUSTSEC-2026-0194.html) and [RUSTSEC-2026-0195](https://rustsec.org/advisories/RUSTSEC-2026-0195.html).

## Python script dependencies

Use [misc/pyproject.toml](misc/pyproject.toml) for the current package requirements.
Ruff and mypy target Python 3.15. The project accepts newer interpreters without a patch pin
or upper bound. Test each new minor release with the actual dependencies and scripts before
claiming compatibility. See [uv interpreter selection](https://docs.astral.sh/uv/concepts/python-versions/)
and [Ruff target versions](https://docs.astral.sh/ruff/settings/#target-version).

From a fresh clone, install a compatible interpreter if necessary, then run the project checks.

```bash
uv python install '>=3.15'
uv sync --project misc
uv run --project misc python --version
uv run --project misc python misc/ai_translate/validate_translations.py krokiet/i18n --languages zh-CN
uv run --project misc --all-extras ty check --project misc
```

`just fix` runs the translation regressions. The screenshot helper also uses this project.
The translator requires a separate local Ollama service. Dependency checks do not need model downloads or translation requests.

Run generators only when replacing their output intentionally. Use synthetic inputs and
isolated temporary paths for tests. The base `pandas-stubs` package supplies types only.

| Extra | Command | Requirements |
|-------|---------|--------------|
| `plots` | `uv run --project misc --extra plots python misc/test_compilation_speed_size/generate_md_and_plots.py` | `compilation_results.txt`, pandas, matplotlib and tabulate |
| `test-assets` | `uv run --project misc --extra test-assets python misc/gen_test_assets.py` | Pillow, pillow-heif and FFmpeg with libaom-av1 for the AV1 probe |

[misc/flathub.sh](misc/flathub.sh) replaces its output directory. It runs the upstream Flatpak
Cargo generator in an isolated uv environment with Python 3.15+ and stable releases of the
generator's own PEP 723 dependencies.

## Earlier reviews

[October and November review records](https://github.com/nowaytouse/czkawka/blob/e0f88eb72f4a88d3546bbc74ed8c8aa53c725b9a/DEPENDENCIES.md#upstream-and-android-preview-follow-up-2026-11-16)
preserve the results for older toolchains and the retired Android frontend.
