# Sermon-tools
Customizable, volunteer-friendly tools for sermon media production.

## Run the first encoding slice

Install Node.js 24+, pnpm 10, the Rust toolchain, and the Tauri 2 desktop prerequisites for your operating system. Install `ffmpeg` and `ffprobe` separately and put both on PATH. FFmpeg must provide `libx264` and `aac`. On macOS, the app also checks the standard Homebrew bin directories.

```sh
pnpm install --ignore-scripts
pnpm tauri dev
```

Drop one local recording into the app or choose it with the file picker. Select **Export MP4**, then choose a destination. To replace an existing export, confirm the replacement in the native save dialog. The source stays unchanged.

## Checks

```sh
pnpm build
cargo test --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml -- --ignored
```

The final command needs both installed media tools and verifies a real H.264 export. The first slice does not include editing, presets, downloads, or AI.
