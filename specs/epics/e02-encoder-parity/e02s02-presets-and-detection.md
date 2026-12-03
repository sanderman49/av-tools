# e02s02 — Local export presets and media detection

## 1. Story
As a volunteer, I pick a preset and drop a recording to see what the app detected before exporting.
## 2. Context
Start with one compact Carbon screen; validate the workflow on a real build before settling the UI.
## 3. Type
Feature, P1, domain.
## 4. Users
Operators set up presets; volunteers use them without editing advanced fields.
## 5. Trigger
Select a preset, choose or drop media, or save a changed setup.
## 6. Preconditions
Installed FFmpeg tools and a local recording.
## 7. Requirements
### ADDED: Export presets
Provide built-in MP4 presets and persistent custom presets. Operators can save a copy, update, rename, and remove custom presets without modifying built-ins.
### ADDED: Source detection
Probe the selected media with ffprobe. Show detected audio and video, resolution, duration, and field order when available. Offer automatic deinterlacing that preserves progressive frames.
## 8. Inputs
Media path and current export settings.
## 9. Outputs
Source summary, active preset, and an export through the existing native save flow.
## 10. Happy path
Choose a preset, drop a recording, check the source summary, then export.
## 11. Failures
Bad media or missing ffprobe explains the issue; corrupt preset storage does not disable built-in presets.
## 12. Boundaries
Keep presets on this device. No upload or new process permissions.
## 13. Steps
1. Add preset persistence and use it in the compact export screen → verify: `pnpm build && node --test tests/presets.test.mjs`
2. Reuse validated ffprobe results for source inspection and export → verify: `cargo test --locked --manifest-path src-tauri/Cargo.toml -- --include-ignored`
## 14. Dependencies
[OK] Use Vue, Tauri, serde_json, browser storage, and installed media tools already used by the app.
## 15. Design
Keep preset selection visible and editing collapsed. Reason for depth: preset storage hides schema validation from the UI; source probing serves both the UI and the exporter without duplicating FFmpeg commands.
## 16. Out of scope
Jobs, simultaneous targets, filename templates, and hardware capability detection.
## 17. Acceptance criteria
A saved custom preset can be reapplied after restart. Preset changes update visible settings. A stale probe cannot replace the summary for a more recent selection. FFprobe fixtures verify media metadata and valid export behavior.
## 18. Verification Script
Save a custom preset for audio or a non-default resolution. Restart, select it, and choose a local file. Check the summary and export. Rename or delete the custom preset, then verify built-ins are unchanged.
## 19. Risks
Some recordings do not report field order or duration; show unknown or omit missing fields.
## 20. Rollback
Keep the simple export flow and leave existing source and output files unchanged.
