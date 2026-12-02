# e01s01 — Local video to MP4

## 1. Story
As a volunteer, I can convert a local sermon recording to MP4 without setting encoding options.
## 2. Context
First working slice for evaluating simple media intake and export, not an editor prototype.
## 3. Type
Feature; P0 for file safety.
## 4. Users
Church media volunteers.
## 5. Trigger
A volunteer drops or opens one local video.
## 6. Preconditions
The system has compatible FFmpeg and ffprobe executables on PATH or in a standard Mac Homebrew bin directory.
## 7. Requirements
### ADDED: Local encode
Open one local file, choose an output path, and encode to MP4 with a fixed H.264/AAC configuration. Show completion or an actionable error.
### MODIFIED: Replacing an existing export
**Before:** Export rejected every existing destination.
**After:** The native save dialog can confirm replacement. Replace the selected file only after a successful encode. Never replace the source.
## 8. Inputs
One source path and one destination path from native dialogs or native file drop.
## 9. Outputs
An MP4 with H.264 video and AAC audio if present.
## 10. Happy path
Open or drop → choose destination → encode → see completion.
## 11. Failures
Canceling the dialog, missing tooling, invalid input, and FFmpeg failure leave the source and existing output unchanged.
## 12. File boundaries
No network, no binary install, no media upload.
## 13. Implementation steps
1. Add desktop UI and native file selection → verify: `pnpm build`
2. Encode with installed tools and protect existing files → verify: `cargo test --locked --manifest-path src-tauri/Cargo.toml -- --include-ignored`
## 14. Dependencies
[OK] Vue, TypeScript 6, Vite, IBM Carbon Styles, Tauri, Tauri dialog, tempfile; pnpm for JavaScript dependencies. The user supplies FFmpeg and ffprobe.
## 15. Design
One screen using IBM Carbon styles; no preset or editing abstraction.
## 16. Out of scope
Editor, presets, queue, cancellation, downloaders, AI, packaging.
## 17. Acceptance criteria
A real file produces a playable output. Confirming replacement allows a second encode to the same path. Canceling or a failed encode preserves the existing output. Missing tools and bad input show actionable errors.
## 18. Verification Script
Run `pnpm tauri dev`, drop a short recording, save to a new path, and open the result in a player. Save again to the same path and confirm replacement. Check the new output plays. Repeat and decline replacement; verify that output stays unchanged.
## 19. Risks
Installed FFmpeg builds differ in codec support; expose failure details rather than claiming every installation works.
## 20. Rollback
Remove the slice; it installs no app-managed binaries and does not change the source footage.
