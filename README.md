# Sermon-tools
Customizable, volunteer-friendly tools for sermon media production.

## Run the encoder

Install Node.js 24+, pnpm 10, the Rust toolchain, and the Tauri 2 desktop prerequisites for your operating system. Install `ffmpeg` and `ffprobe` separately and put both on PATH. FFmpeg must provide `libx264` and `aac`. On macOS, the app also checks the standard Homebrew bin directories.

```sh
pnpm install --ignore-scripts
pnpm tauri dev
```

Pick a preset from the **Preset** dropdown in the output plan, then drop a recording or use **Choose file**. Check the destination and filename for each output. If the preset has no output folder, choose one in **Processing options** or when you click **Export**. Up to two outputs run at once. Use the job table to cancel an output or reveal its file after export.

Choose **Manage presets…** from the **Preset** dropdown for video, audio, and path settings. Duplicate a built-in preset to make an editable copy. Focus a filename or folder field to insert template variables or type them directly. When a recording is selected, the preview uses its actual path.

Confirm replacement before an existing output is overwritten. The source stays unchanged. Hardware encoders require support in the installed FFmpeg build and the local system. EWA Lanczos and FSRCNNX are not integrated.

## Checks

```sh
pnpm build
node --test tests/*.test.mjs
cargo test --locked --manifest-path src-tauri/Cargo.toml -- --include-ignored
```

The final command needs both installed media tools and verifies real H.264 MP4, VP9 WebM, and WAV exports. It requires FFmpeg with `libvpx-vp9` and `libopus` in addition to the default encoders.
