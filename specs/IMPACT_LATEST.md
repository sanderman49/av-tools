# Impact: Encoder parity

**Purpose:** `export_mp4` takes a local video through native destination approval, FFmpeg, and safe publication. Its only production caller is `src/App.vue`; Rust tests call its encoding logic directly.

**Contracts:** Preserve default H.264/AAC MP4 export; use installed tools; never replace the source; confirmed replacement publishes only after a successful encode. Keep native file dialogs and compact Carbon UI. Open-Encoder is a feature reference, not an implementation dependency.

**Affected stories:** e01s01 (existing export), e02s01 (configurable exports).

**Coverage:** Rust tests cover source protection and real H.264 export, including replacement; frontend checks types and builds. Desktop dialogs and hardware need platform-specific hands-on checks.

**Risk: High.** Changes touch source-file safety and shared FFmpeg arguments. Test output codecs, filters, stream requirements, and failures against local fixtures before handoff.
