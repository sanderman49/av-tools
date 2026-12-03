# e02s03 — Encode workbench and output jobs

## 1. Story
As a volunteer, choose a preset, confirm the resolved outputs, and follow each export to a file that can be revealed in the system file browser.
## 2. Context
Use the approved compact Carbon mockup as the visual reference. Do not copy Open-Encoder internals.
## 3. Type
Feature, P0, domain.
## 4. Users
Volunteers run exports; operators manage presets on a dedicated screen.
## 5. Trigger
Choose a preset and open or drop a source.
## 6. Preconditions
Installed FFmpeg and ffprobe; codecs and upscalers depend on the installed tools.
## 7. Requirements
### MODIFIED: Encoding screen
**Before:** Single output and advanced settings on one screen.
**After:** A preset dropdown in the output plan, an arrow from source to output, compact output jobs below, and a separate flat-row preset editor with a left-hand preset list. Template variables insert into editable fields and update inline previews.
### ADDED: Output planning and jobs
Resolve paths from the actual source. Validate platform paths and muxing before export. The destination override uses the native save picker to choose a literal folder and filename stem for the current workbench. Multiple outputs share the override folder and stem, with their own app-selected extensions. When the extension is not known or there are multiple outputs, omit the extension in the picker. A picker replacement confirmation applies only to the exact file approved there. Allow video, separate audio, or both. Preserve native replacement confirmation and never replace the source or publish an incomplete file. Track each output independently, run up to two at once, support progress and cancellation, and reveal completed files in the native browser.
## 8. Inputs
Local source, selected preset, optional session output folder, and installed encoders.
## 9. Outputs
A preview of filenames and destinations, completed output files, and per-output job status.
## 10. Happy path
Pick a preset, drop a source, confirm the output plan, queue, then reveal a finished output.
## 11. Failures
Bad plans, missing streams or encoders, conflicts, and cancellation leave the source and existing files intact. Failure of one independent output does not mark the other as failed.
## 12. Boundaries
No network, shell command strings, media uploads, or bundled tools. Templates cannot escape the selected output root. A file reveal applies only to an output recorded by this session.
## 13. Steps
1. Implement source-aware planning, bounded export execution, and file safety → verify: `cargo test --locked --manifest-path src-tauri/Cargo.toml -- --include-ignored`
2. Implement the workbench and preset screen against the same preview contract → verify: `pnpm build && node --test tests/*.test.mjs`
## 14. Dependencies
[OK] Existing Vue, Carbon, Tauri, serde, tempfile, and installed media tools only.
## 15. Design
Reason for depth: the native output planner gives preview and queueing the same validated paths; the job runner owns subprocess lifetime and publication; the preset editor isolates expert controls from the workbench.
## 16. Out of scope
Video editing, downloaders, AI workflows, and bundling extra shader/model runtimes.
## 17. Acceptance criteria
Real video and separate audio both publish under the displayed paths. A cancelled or failed export leaves the old destination unchanged. Unknown and incompatible source settings fail before publication. One failed output does not block an unrelated valid job.
## 18. Verification Script
Choose or drop a short recording. Select a dual-output preset in the output plan. Check both paths, queue, cancel one output, and reveal the completed output. Change a preset filename with the builder and confirm the path shown before export.
## 19. Risks
Platform-specific file dialogs, native reveal, installed hardware, and optional FFmpeg filters need real-platform verification.
## 20. Rollback
Keep the commit containing the initial native export available; do not alter existing media or preset records during rollback.
