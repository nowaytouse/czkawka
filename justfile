
BIN_NAME := "czkawka_cli"
set windows-shell := ["powershell.exe", "-NoLogo", "-Command"]
set export := true

default:
    @just --list

# Build or check the local macOS app using the shared CLI.
[macos]
[positional-arguments]
app *args:
    smart-build --config SmartBuild.toml "$@"

[group('test')]
build_all: && fix
    cargo build --release
    cargo build
    cargo clippy
    cargo test

# needs: xvfb, imagemagick, mesa-vulkan-drivers (wgpu on software Vulkan); starts krokiet on a virtual display (see e2e/)
[group('test')]
e2e *args:
    cargo build --profile fast_release --bin krokiet --no-default-features --features "winit_femtovg,winit_software,femtovg_wgpu,vello"
    cd e2e && cargo run --release -- ../target/fast_release/krokiet {{args}}

# Screenshots of Krokiet screens saved to a private temporary directory (needs xvfb, xdotool, imagemagick)
[group('test')]
screens:
    cargo build -p krokiet
    bash misc/screens.sh

[group('test')]
itests:
    [ ! -f TestFiles.zip ] && wget https://github.com/qarmin/czkawka/releases/download/6.0.0/TestFiles.zip || true
    cd ci_tester && cargo build --release && cd ..
    cargo build --release --bin czkawka_cli

    RUST_BACKTRACE=1 target/release/ci_tester target/release/czkawka_cli

## run

[group('run')]
run +args:
    cargo run --bin {{args}}

[group('run')]
runr +args:
    cargo run --profile fast_release --bin {{args}}

[group('run')]
runk_vello *args:
    cargo run --bin krokiet --no-default-features --features vello -- {{args}}

[group('run')]
runk_software *args:
    cargo run --bin krokiet --no-default-features --features winit_software -- {{args}}

[group('run')]
runk_femtovg_o *args:
    cargo run --bin krokiet --no-default-features --features winit_femtovg -- {{args}}

[group('run')]
runk_femtovg_wgpu *args:
    cargo run --bin krokiet --no-default-features --features femtovg_wgpu -- {{args}}

# needs: slint-viewer (see `doctor`/`setup`); previews the Krokiet UI without compiling any Rust, reloads on file change
[group('run')]
runm *args:
    slint-viewer --style fluent-dark --auto-reload krokiet/ui/main_window.slint {{args}}

[group('run')]
runc +args:
    CARGO_PROFILE_DEV_CODEGEN_BACKEND=cranelift cargo +nightly run -Zcodegen-backend --bin {{args}}

# needs: nightly + rust-src + llvm-tools-preview (see `doctor`/`setup`)
[group('run')]
runs +args:
    export RUST_BACKTRACE=1 # or full depending on project
    export ASAN_SYMBOLIZER_PATH=$(which llvm-symbolizer) # Version depends on your system
    export ASAN_OPTIONS="symbolize=1:detect_leaks=0" # Leak check is disabled, because is slow and ususally not needed
    ASAN_OPTIONS="symbolize=1:detect_leaks=0" RUSTFLAGS="-Zsanitizer=address" cargo +nightly run --target x86_64-unknown-linux-gnu --bin {{args}}

[group('run')]
val bin:
    valgrind --leak-check=full --show-leak-kinds=definite --track-origins=yes target/debug/{{bin}}

[group('run')]
valr bin:
    valgrind --leak-check=full --show-leak-kinds=definite --track-origins=yes target/release/{{bin}}


# echo '-1' | sudo tee /proc/sys/kernel/perf_event_paranoid
# // Or permanently
# echo "kernel.perf_event_paranoid = -1" | sudo tee /etc/sysctl.d/99-perf.conf
# sudo sysctl --system

[group('profiling')]
samply bin *args:
    cargo build --bin {{bin}}
    samply record target/debug/{{bin}} {{args}}

[group('profiling')]
samplyrd bin *args:
    cargo build --bin {{bin}} --profile rdebug
    samply record target/rdebug/{{bin}} {{args}}

## setup
# doctor = read-only check that what the rest of this justfile needs is actually
# installed; exits non-zero if something required is missing. Never calls sudo:
# it prints the install command and lets the human decide whether to run it.
# setup = installs whatever `doctor` flags as missing, but only Rust-toolchain-level
# and cargo-installable things; system packages are still print-only.

# read-only health check
[group('setup')]
doctor:
    #!/usr/bin/env bash
    set +e
    fail=0
    check() {
        local name="$1"; shift
        if "$@" >/dev/null 2>&1; then
            printf "  [OK]      %s\n" "$name"
        else
            printf "  [MISSING] %s\n" "$name"
            fail=$((fail + 1))
        fi
    }
    info() {
        local name="$1"; shift
        if "$@" >/dev/null 2>&1; then
            printf "  [OK]      %s\n" "$name"
        else
            printf "  [-]       %s (optional)\n" "$name"
        fi
    }

    echo "Rust toolchain:"
    check "rustc"                      rustc --version
    check "cargo"                      cargo --version
    check "nightly toolchain"          rustup run nightly rustc --version
    check "rustfmt (nightly)"          rustup run nightly cargo fmt --version
    check "clippy"                     cargo clippy --version
    check "cargo-edit (cargo upgrade)" cargo upgrade --version
    check "uv (fix, translations)"     uv --version

    echo ""
    echo "Optional tools (only needed for specific recipes):"
    info "slint-viewer (runm)"            slint-viewer --version
    info "nightly: rust-src (runs)"             bash -c "rustup component list --toolchain nightly --installed | grep -q rust-src"
    info "nightly: llvm-tools-preview (runs)"   bash -c "rustup component list --toolchain nightly --installed | grep -q llvm-tools"
    info "llvm-symbolizer (runs)"               bash -c "command -v llvm-symbolizer"
    info "valgrind (val/valr)"                  valgrind --version
    info "samply (samply/samplyrd)"             samply --version
    info "heaptrack (heaptrack/test_heaptrack)" heaptrack --version
    info "perf (hotspot profiling)"             perf --version
    info "hyperfine (benchmark)"                hyperfine --version
    info "cargo-llvm-lines"                     cargo llvm-lines --version
    info "cargo-bloat"                          cargo bloat --version
    info "cargo-deps"                           bash -c "command -v cargo-deps"
    info "graphviz dot (dependencies_graph)"    dot -V
    info "flamegraph"                           bash -c "command -v flamegraph"
    info "measureme (profiling/timings)"        bash -c "command -v summarize"
    info "ollama (translate deps)"              ollama --version
    info "wget (itests/prepare_binaries)"       wget --version

    echo ""
    if [ "$fail" -eq 0 ]; then
        echo "All required tools present."
    else
        echo "$fail required tool(s) missing - run 'just setup' to install what's installable."
        exit 1
    fi

# installs whatever `doctor` flagged as missing (Rust-toolchain-level and cargo-installable only)
[group('setup')]
setup: setup_sanitizer setup_verify_tools
    #!/usr/bin/env bash
    set -e
    rustup component add clippy
    rustup component add rustfmt --toolchain nightly
    command -v cargo-upgrade >/dev/null 2>&1 || cargo install cargo-edit --locked
    command -v uv >/dev/null 2>&1 || curl -LsSf https://astral.sh/uv/install.sh | sh
    command -v samply >/dev/null 2>&1 || cargo install samply --locked
    command -v slint-viewer >/dev/null 2>&1 || cargo install slint-viewer --locked

    echo "System packages not installed here (no sudo) - install manually if missing:"
    command -v valgrind  >/dev/null 2>&1 || echo "  sudo apt install valgrind"
    command -v heaptrack >/dev/null 2>&1 || echo "  sudo apt install heaptrack"
    command -v perf      >/dev/null 2>&1 || echo "  sudo apt install linux-tools-common linux-tools-generic"
    command -v hyperfine >/dev/null 2>&1 || echo "  sudo apt install hyperfine"
    command -v dot       >/dev/null 2>&1 || echo "  sudo apt install graphviz"
    command -v wget      >/dev/null 2>&1 || echo "  sudo apt install wget"
    command -v ollama    >/dev/null 2>&1 || echo "  curl -fsSL https://ollama.com/install.sh | sh"

    echo "Done - run 'just doctor' to verify."

[group('setup')]
setup_sanitizer:
    rustup install nightly
    rustup component add rust-src --toolchain nightly-x86_64-unknown-linux-gnu
    rustup component add llvm-tools-preview --toolchain nightly-x86_64-unknown-linux-gnu

[group('benchmark')]
bench:
    cd czkawka_core && cargo bench
    xdg-open target/criterion/report/index.html

[group('benchmark')]
bench_clean:
    rm -rf target/criterion

# Requires cargo-edit. Review the exceptions in DEPENDENCIES.md before changing their sources.
upgrade-check:
    cargo search bincode --limit 1
    cargo search fontique --limit 1
    cargo search little_exif --limit 1
    cargo upgrade --dry-run --incompatible allow --pinned allow --ignore-rust-version --exclude bincode --exclude fontique --exclude little_exif
    cargo upgrade --dry-run --manifest-path ci_tester/Cargo.toml --incompatible allow --pinned allow --ignore-rust-version
    cargo upgrade --dry-run --manifest-path misc/test_image_perf/Cargo.toml --incompatible allow --pinned allow --ignore-rust-version
    cargo upgrade --dry-run --manifest-path misc/test_read_perf/Cargo.toml --incompatible allow --pinned allow --ignore-rust-version
    cargo upgrade --dry-run --manifest-path misc/test_compilation_speed_size/Cargo.toml --incompatible allow --pinned allow --ignore-rust-version
    cargo upgrade --dry-run --manifest-path e2e/Cargo.toml --incompatible allow --pinned allow --ignore-rust-version
    cargo update --dry-run --ignore-rust-version
    cargo update --dry-run --manifest-path ci_tester/Cargo.toml --ignore-rust-version
    cargo update --dry-run --manifest-path misc/test_image_perf/Cargo.toml --ignore-rust-version
    cargo update --dry-run --manifest-path misc/test_read_perf/Cargo.toml --ignore-rust-version
    cargo update --dry-run --manifest-path misc/test_compilation_speed_size/Cargo.toml --ignore-rust-version
    cargo update --dry-run --manifest-path e2e/Cargo.toml --ignore-rust-version
    uv lock --project misc --upgrade --dry-run --prerelease disallow

# Updates files; review compatibility and run the required gates before committing.
upgrade:
    cargo upgrade --incompatible allow --pinned allow --ignore-rust-version --exclude bincode --exclude fontique --exclude little_exif
    cargo upgrade --manifest-path ci_tester/Cargo.toml --incompatible allow --pinned allow --ignore-rust-version
    cargo upgrade --manifest-path misc/test_image_perf/Cargo.toml --incompatible allow --pinned allow --ignore-rust-version
    cargo upgrade --manifest-path misc/test_read_perf/Cargo.toml --incompatible allow --pinned allow --ignore-rust-version
    cargo upgrade --manifest-path misc/test_compilation_speed_size/Cargo.toml --incompatible allow --pinned allow --ignore-rust-version
    cargo upgrade --manifest-path e2e/Cargo.toml --incompatible allow --pinned allow --ignore-rust-version
    cargo update --ignore-rust-version
    cargo update --manifest-path ci_tester/Cargo.toml --ignore-rust-version
    cargo update --manifest-path misc/test_image_perf/Cargo.toml --ignore-rust-version
    cargo update --manifest-path misc/test_read_perf/Cargo.toml --ignore-rust-version
    cargo update --manifest-path misc/test_compilation_speed_size/Cargo.toml --ignore-rust-version
    cargo update --manifest-path e2e/Cargo.toml --ignore-rust-version
    uv lock --project misc --upgrade --prerelease disallow
    cp misc/pyproject.toml .
    uv lock --upgrade --prerelease disallow

macos_gui_clippy_features := "krokiet/audio,krokiet/femtovg,krokiet/femtovg_wgpu,krokiet/heif,krokiet/libavif,krokiet/libraw,krokiet/software,krokiet/vello,krokiet/winit_femtovg,krokiet/winit_software,krokiet/xdg_portal_trash"

_clippy_all_features toolchain="":
    #!/usr/bin/env bash
    set -euo pipefail
    if [[ "$(uname -s)" == "Darwin" ]]; then
        cargo {{toolchain}} clippy --fix --allow-dirty --allow-staged --workspace --all-features --all-targets --exclude krokiet
        cargo {{toolchain}} clippy --fix --allow-dirty --allow-staged -p krokiet --no-default-features --features "{{macos_gui_clippy_features}}" --all-targets
    else
        cargo {{toolchain}} clippy --fix --allow-dirty --allow-staged --all-features --all-targets
    fi

[group('fix')]
clip:
    just _clippy_all_features
    cargo clippy --fix --allow-dirty --allow-staged --no-default-features --features winit_software --all-targets

[group('fix')]
fix:
    grep -rl --null -F --include='*.rs' --include='*.slint' --include='*.md' --include='*.ftl' --exclude='AGENTS.md' --exclude='justfile' --exclude-dir='.git' --exclude-dir='target' -e '─' -e '–' -e '—' -e '…' . | xargs -0 perl -CSD -i -pe 's/[\x{2500}\x{2013}\x{2014}]/-/g; s/\x{2026}\.?/.../g' || true
    cp misc/pyproject.toml .
    uv sync

    uv run ruff format --line-length 120 --no-cache
    uv run mypy misc --strict --cache-dir target/python/mypy
    uv run --project misc python -m unittest discover -s misc/ai_translate -p 'test_*.py'

    bash misc/run_checks.sh

    cargo fmt
    just _clippy_all_features
    cargo fmt

[group('fix')]
fixn:
    cargo +nightly fmt
    just _clippy_all_features '+nightly'
    cargo +nightly fmt

[group('benchmark')]
test_resize arg:
    cargo build --manifest-path misc/test_image_perf/Cargo.toml --release; sudo ./target/release/test_image_perf "{{arg}}"

# Run all normal (non-ignored) tests across the workspace
[group('test')]
test:
    cargo test --workspace

# Run only #[ignore]-marked tests (fuzzers, stress tests, slow tests)
[group('test')]
ignored:
    cargo test --workspace -- --ignored

# Not works, due of edition 2024 and workspaces
[group('profiling')]
unused_features:
    unused-features analyze
    unused-features build-report --input krokiet/report.json
    unused-features build-report --input czkawka_cli/report.json
    unused-features build-report --input czkawka_core/report.json
    xdg-open krokiet/report.html
    xdg-open czkawka_cli/report.html
    xdg-open czkawka_core/report.html

##################### VERSION #####################

# Bump version in all crates, UI files and release metadata, e.g. `just change-version 12.0.1`
[group('release')]
change-version version:
    uv run --project misc misc/change_version.py {{version}}

##################### BENCHMARKS #####################

[group('benchmark')]
prepare_binaries:
    mkdir -p benchmarks
    wget https://github.com/qarmin/czkawka/releases/download/Nightly/linux_czkawka_cli -O benchmarks/czkawka_cli_normal
    cd czkawka_cli; cargo build --release; cd ..; cp target/release/czkawka_cli benchmarks/czkawka_cli_v4
    cd czkawka_cli; cargo build --profile fastest; cd ..; cp target/fastest/czkawka_cli benchmarks/czkawka_cli_fastest

[group('benchmark')]
benchmark media:
    # benchmarks/czkawka_cli_old dup -d /media/rafal/Kotyk
    # benchmarks/czkawka_cli_fastest dup -d /media/rafal/Kotyk -W -N -M -H
    sudo echo "AA" # Ability to run as root is needed later by hyperfine
    #hyperfine --prepare "sudo sh -c 'sync; echo 3 > /proc/sys/vm/drop_caches'; rm cache_duplicates_Blake3_70.bin || true" 'benchmarks/czkawka_cli_fastest dup -d "{{ media }}" -W -N -M -H' 'benchmarks/czkawka_cli_v4 dup -d "{{ media }}" -W -N -M -H' 'benchmarks/czkawka_cli_normal dup -d "{{ media }}" -W -N -M -H' 'benchmarks/czkawka_cli_old image -d "{{ media }}" > /dev/null'
    hyperfine --prepare "sudo sh -c 'sync; echo 3 > /proc/sys/vm/drop_caches'; rm /home/rafal/.cache/czkawka/cache_similar_images_16_Gradient_Nearest_80.bin || true" 'benchmarks/czkawka_cli_fastest image -d "{{ media }}" -W -N -M -H' 'benchmarks/czkawka_cli_v4 image -d "{{ media }}" -W -N -M -H' 'benchmarks/czkawka_cli_normal image -d "{{ media }}" -W -N -M -H' 'benchmarks/czkawka_cli_old image -d "{{ media }}" > /dev/null'


[group('benchmark')]
check_compilations:
    git checkout Cargo.toml
    #cargo install --path misc/test_compilation_speed_size
    test_compilation_speed_size misc/test_compilation_speed_size/krokiet.json
    uv run --project misc --extra plots python misc/test_compilation_speed_size/generate_md_and_plots.py

[group('misc')]
tags:
    tags=($(git tag --sort=version:refname | grep -v Nightly)); for ((i=0; i<${#tags[@]}-1; i++)); do from=${tags[$i]}; to=${tags[$i+1]}; echo "$from -> $to : $(git diff --shortstat "$from" "$to")"; done; last=${tags[-1]}; echo "$last -> master : $(git diff --shortstat "$last" master)"

[group('install')]
install:
    cargo install --path czkawka_cli --locked
    cargo install --path krokiet --locked

##################### TRANSLATIONS #####################

[group('translations')]
prepare_translations_deps:
    @command -v uv >/dev/null 2>&1 || curl -LsSf https://astral.sh/uv/install.sh | sh
    @command -v ollama >/dev/null 2>&1 || curl -fsSL https://ollama.com/install.sh | sh
    uv sync --project misc
    # qwen2.5:7b - fast, but quite bad quality
    # qwen2.5:32b - very slow, still not good quality
    # zongwei/gemma3-translator:4b - not so fast, but looks quite good
    # translategemma:12b - probably very slow - using only for small tasks
    export OLLAMA_VULKAN=1; export HSA_OVERRIDE_GFX_VERSION=10.3.0; ollama pull translategemma:12b

[group('translations')]
translate:
    uv run --project misc misc/ai_translate/translate.py czkawka_core/i18n
    uv run --project misc misc/ai_translate/translate.py krokiet/i18n

# Fork-only: maintain Simplified Chinese for Krokiet
sync-zh-cn:
    uv run --project misc python misc/fill_zh_cn_missing.py
    uv run --project misc misc/ai_translate/validate_translations.py krokiet/i18n --languages zh-CN
    uv run --project misc misc/ai_translate/validate_translations.py czkawka_core/i18n --languages zh-CN

sync-fork-i18n: sync-zh-cn

[group('translations')]
validate_translations *args: # Available --fix argument, which removes invalid translations
    uv run --project misc misc/ai_translate/validate_translations.py czkawka_core/i18n {{args}}
    uv run --project misc misc/ai_translate/validate_translations.py krokiet/i18n {{args}}

# Crowdin allows to import zip file with structured translations
[group('translations')]
pack_translations:
    rm -f i18n_translations.zip
    mkdir -p /tmp/czkawka_i18n
    for lang in krokiet/i18n/*/; do \
        lang_code=$(basename "$lang"); \
        [ "$lang_code" = "en" ] && continue; \
        mkdir -p "/tmp/czkawka_i18n/i18n/$lang_code"; \
        [ -f "czkawka_core/i18n/$lang_code/czkawka_core.ftl" ] && cp "czkawka_core/i18n/$lang_code/czkawka_core.ftl" "/tmp/czkawka_i18n/i18n/$lang_code/" || true; \
        [ -f "krokiet/i18n/$lang_code/krokiet.ftl" ] && cp "krokiet/i18n/$lang_code/krokiet.ftl" "/tmp/czkawka_i18n/i18n/$lang_code/" || true; \
    done
    cd /tmp/czkawka_i18n && zip -r - i18n > "{{justfile_directory()}}/i18n_translations.zip"
    rm -rf /tmp/czkawka_i18n
    @echo "Created i18n_translations.zip with all translations (excluding English)"

[group('translations')]
unpack_translations path_to_file:
    @echo "Unpacking translations from {{path_to_file}}..."
    mkdir -p /tmp/czkawka_unpack
    unzip -q "{{path_to_file}}" -d /tmp/czkawka_unpack
    for lang_dir in /tmp/czkawka_unpack/i18n/*/; do \
        lang_code=$(basename "$lang_dir"); \
        if [ "$lang_code" = "zh-CN" ]; then uv run --project misc python misc/fill_zh_cn_missing.py --import-dir "$lang_dir" || exit 1; continue; fi; \
        [ -f "$lang_dir/czkawka_core.ftl" ] && mkdir -p "czkawka_core/i18n/$lang_code" && cp "$lang_dir/czkawka_core.ftl" "czkawka_core/i18n/$lang_code/" && echo "Copied czkawka_core.ftl to czkawka_core/i18n/$lang_code/" || true; \
        [ -f "$lang_dir/krokiet.ftl" ] && mkdir -p "krokiet/i18n/$lang_code" && cp "$lang_dir/krokiet.ftl" "krokiet/i18n/$lang_code/" && echo "Copied krokiet.ftl to krokiet/i18n/$lang_code/" || true; \
    done
    rm -rf /tmp/czkawka_unpack
    @echo "Translations unpacked successfully"

[group('misc')]
cache:
    xdg-open ~/.cache/czkawka

[group('misc')]
configc:
    xdg-open ~/.config/czkawka

[group('misc')]
configk:
    xdg-open ~/.config/krokiet


##################### DEBUG SIZE, PERFORMANCE AND OTHERS #####################

[group('setup')]
setup_verify_tools:
    rustup component add llvm-tools-preview
    cargo install cargo-llvm-lines cargo-bloat cargo-deps flamegraph
    cargo install --git https://github.com/rust-lang/measureme crox flamegraph summarize

# Prints lines of certain functions in binary
[group('profiling')]
llvm_lines:
    cargo llvm-lines -p krokiet --bin krokiet | head -40
    cargo llvm-lines -p czkawka_cli --bin czkawka_cli | head -40

# Prints size of functions in binary
[group('profiling')]
bloat_by_function:
    cargo bloat --release --bin czkawka_cli -n 30
    cargo bloat --release --bin krokiet -n 30

# Prints size of crates in binary
[group('profiling')]
bloat_by_crate:
    cargo bloat --release --crates --bin czkawka_cli
    cargo bloat --release --crates --bin krokiet

# Draws dependency graphs of certain binaries(like regex, image, etc)
[group('profiling')]
dependencies_graph:
    cd czkawka_core;cargo deps --all-deps | dot -Tpng > deps.png;cd ..
    cd czkawka_cli;cargo deps --all-deps | dot -Tpng > deps.png;cd ..
    cd krokiet;cargo deps --all-deps | dot -Tpng > deps.png;cd ..

# Shows llvm compilation data summary
[group('profiling')]
profiling profile='debug' mode='build':
    if [ "{{profile}}" = "release" ]; then release_flag="--release"; else release_flag=""; fi; \
    cargo clean; \
    for crate in czkawka_core czkawka_cli krokiet; do \
        cd "$crate"; \
        rm ../*.mm_profdata || true; \
        rm *.mm_profdata || true; \
        RUSTFLAGS="-Zself-profile" cargo +nightly rustc $release_flag; \
        summarize summarize ../*.mm_profdata || true; \
        cd ..; \
    done

# Timings of crates compilation
[group('profiling')]
timings profile='debug' mode='build':
    if [ "{{profile}}" = "release" ]; then release_flag="--release"; else release_flag=""; fi; \
    cargo clean; \
    for crate in czkawka_core czkawka_cli krokiet; do \
        cd "$crate"; \
        rm ../target/cargo-timings/*.html || true; \
        cargo "{{mode}}" $release_flag --timings; \
        cp "$(find ../target/cargo-timings -maxdepth 1 -name '*.html' -print -quit)" "../$crate.html" || true; \
        cd ..; \
    done
    #cargo clean
#    cd czkawka_core; RUSTFLAGS="-Ztime" cargo +nightly rustc; cd ..;
#    cargo clean
#    cd czkawka_cli; RUSTFLAGS="-Ztime" cargo +nightly rustc; cd ..;
#    cargo clean
#    cd krokiet; RUSTFLAGS="-Ztime" cargo +nightly rustc; cd ..;

# Per crate compilation times and ram usage
# This is very verbose, so probably not really useful
[group('profiling')]
time_passes:
    cargo clean
    cd czkawka_core; RUSTFLAGS="-Ztime-passes" cargo +nightly rustc; cd ..;
    cargo clean
    cd czkawka_cli; RUSTFLAGS="-Ztime-passes" cargo +nightly rustc; cd ..;
    cargo clean
    cd krokiet; RUSTFLAGS="-Ztime-passes" cargo +nightly rustc; cd ..;

[group('profiling')]
test_heaptrack:
    cd test && cargo build --profile rdebug
    heaptrack test/target/rdebug/TEST
    heaptrack_gui --appimage-extract-and-run "$(ls -t *.zst | head -n1)"

[group('profiling')]
heaptrack bin:
    cargo build --profile rdebug --bin {{bin}}
    heaptrack target/rdebug/{{bin}}
    heaptrack_gui --appimage-extract-and-run "$(ls -t *.zst | head -n1)"

[group('misc')]
diffs VERSION:
	mkdir -p DIFFS
	git diff --name-only {{VERSION}} HEAD | while read file; do \
		mkdir -p "DIFFS/$(dirname "$file")"; \
		git diff {{VERSION}} HEAD -- "$file" > "DIFFS/$file"; \
	done


# clippy autofix without formatting, for the edit loop
[group('fix')]
fix-noformat:
    cargo clippy --fix --allow-dirty --allow-staged --all-features --all-targets

# checks only: formatting and clippy as errors
[group('fix')]
lint:
    cargo fmt --all --check
    cargo clippy --workspace --all-features --all-targets -- -D warnings

# non-Rust dependency sync (npm/python/...), mostly empty for a pure-Rust project
[group('setup')]
sync:
    # cd frontend && npm ci && npm run build
