# Decisions

## Goals

- Find and remove unnecessary files (duplicates, similar images and videos, empty files and folders, broken files, bad names, and more), fast and without spying: no internet access and no collected statistics.

## Design

- Krokiet is the only graphical frontend in this fork. It shares `czkawka_core` with `czkawka_cli` for automation. Keep both retired frontends out of upstream merges.
- Results of expensive scans are cached, so the second and further scans are much faster.
- Almost no `unsafe`, minimal runtime and build dependencies, and a portable version, so the app stays easy to run and compile on Linux, Windows, macOS, FreeBSD, x86, ARM and RISC-V.
- `uv.lock` for the Python helpers is deliberately not committed, so every dependency is pinned exactly in `misc/pyproject.toml`.
- `CHANGELOG.md` is maintained by hand by the author, never automatically.
