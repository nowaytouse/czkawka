# Media Dedup

A lightweight media deduplication tool with GUI.

## Features

- Find duplicate files by size
- Find similar images using perceptual hashing
- Find similar videos by size comparison
- Simple GTK4 GUI interface

## Build

```bash
cargo build --release
```

## Run

```bash
cargo run --release
```

## Usage

1. Launch the application
2. Click on the desired scan type:
   - "Find Duplicate Files" - scans for exact duplicates
   - "Find Similar Images" - finds visually similar images
   - "Find Similar Videos" - finds similar video files
3. Results are printed to console

## Dependencies

- GTK4
- Rust 2021 edition
