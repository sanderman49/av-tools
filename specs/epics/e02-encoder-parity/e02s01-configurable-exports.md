# e02s01 — Configurable video and audio exports

## 1. Story
As an operator, I can choose media encoding settings without using FFmpeg on the command line.
## 2. Context
Open-Encoder is a behavioral reference only. Build on the verified simple workflow at da0f2c5.
## 3. Type
Feature, P0, domain.
## 4. Users
Volunteers use defaults; operators expose export settings when needed.
## 5. Trigger
A user opens or drops one local media file.
## 6. Preconditions
Installed ffmpeg and ffprobe with the selected encoder.
## 7. Requirements
### MODIFIED: Export targets
**Before:** Export always produces H.264/AAC MP4.
**After:** Keep that default. Allow video formats, codec-specific containers, stream copy, quality, speed, resolution, frame rate, deinterlacing, hardware selection, and separate audio-only formats with per-format controls.
### ADDED: Upscaling order
When an export uses both deinterlacing and upscaling, deinterlace at the source resolution before upscaling. This order applies to every upscaling method, including hardware and neural upscalers.
### ADDED: Container-first export settings
Choose the container before the codec. **Match source** is a container choice only; it keeps the source container and copies the video stream, so codec and other re-encoding settings are disabled. When an explicit container is selected, offer only codecs FFmpeg can mux into it. Validate all exported streams before starting the export.
### ADDED: Platform-valid output paths
After expanding filename and folder templates, validate the resulting paths with the rules of the OS running Sermon Tools (macOS, Windows, or Linux). An explicit output folder must resolve to a valid absolute path; preset subfolders must be relative and stay inside that folder, and filename templates must produce a single filename, not a path. Reject invalid names or destinations before starting export and identify the field to fix.
### ADDED: Source template variables
`$SOURCE_PATH` is the source file's parent folder and the default output folder. It expands with one trailing path separator (`/` on macOS and Linux, `\` on Windows). Ignore extra path separators the user types immediately after `$SOURCE_PATH`. `$SOURCE_NAME` is the source filename without its extension and the default video filename stem. `$SOURCE_FULL_NAME` includes the source extension. Filename templates set only the stem; the selected output format always supplies the final extension. For example, `$SOURCE_FULL_NAME` can yield `Recording.mov.mp4`.
### ADDED: Source-aware template previews
When a recording is selected, resolve preview variables from its actual path and filename, including the actual parent folder for `$SOURCE_PATH`. Use the same source and path resolution as the export. Without a selected recording, use clearly labeled example values for preview only. Recompute when the source changes.
## 8. Inputs
One local media file, typed export settings, and a native save destination.
## 9. Outputs
One playable selected output per export action.
## 10. Happy path
Use defaults or expand settings, choose a target, save, and get a playable output.
## 11. Failures
Unavailable encoders, incompatible choices, missing streams, and bad files produce errors without changing source or an existing output.
## 12. Boundaries
Local files and installed tools only. Native dialog owns replacement confirmation.
## 13. Steps
1. Implement typed export targets and verify real media output and validated flags → verify: `cargo test --locked --manifest-path src-tauri/Cargo.toml -- --include-ignored`
2. Add compact settings behind an opt-in disclosure without changing the default action → verify: `pnpm build`
## 14. Dependencies
[OK] Existing Vue, Carbon, Tauri, tempfile, installed FFmpeg and ffprobe; direct serde and serde_json use the existing Tauri transitive dependencies.
## 15. Design
Reason for depth: the encoding module owns validation, command arguments and media-target defaults so the IPC layer cannot accidentally publish arbitrary process output.
## 16. Out of scope for this story
Named presets, simultaneous output, templates, progress, cancel, history, and installed-tool overrides are remaining parity slices. Video editing and media downloaders are not encoding parity.
## 17. Acceptance criteria
Default MP4 and a non-MP4 and an audio-only fixture encode correctly. Applying settings does not alter the source or weaken approved replacement behavior. Invalid settings fail before encode. When both operations apply, the filter graph or staged pipeline orders deinterlacing before upscaling for each supported method. On each supported OS, check a valid expanded path and an invalid name or escaping subfolder. Valid paths export; invalid paths fail before creating output files.
## 18. Verification Script
Start the desktop. Export with defaults. Open settings, select WebM or audio-only WAV, then export and play the result. Verify the default button is still visible with the settings closed.
## 19. Risks
Driver and FFmpeg codec availability varies; verify hardware combinations on actual target systems.
## 20. Rollback
Restore da0f2c5 on a separate branch to recover the fixed MP4 flow without changing user media.
