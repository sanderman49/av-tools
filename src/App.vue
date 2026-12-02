<script setup lang="ts">
import { invoke, isTauri } from '@tauri-apps/api/core'
import { getCurrentWebview } from '@tauri-apps/api/webview'
import { open } from '@tauri-apps/plugin-dialog'
import { onMounted, onUnmounted, ref } from 'vue'

const source = ref('')
const busy = ref(false)
const dragging = ref(false)
const error = ref('')
const result = ref('')
const desktop = isTauri()
const dark = ref(document.documentElement.classList.contains('cds--g100'))
let unlisten: (() => void) | undefined
let disposed = false

function toggleTheme() {
  dark.value = !dark.value
  document.documentElement.classList.toggle('cds--g100', dark.value)
  document.documentElement.classList.toggle('cds--white', !dark.value)
}

function select(path: string) {
  source.value = path
  error.value = ''
  result.value = ''
}

onMounted(async () => {
  if (!desktop) return
  try {
    const stop = await getCurrentWebview().onDragDropEvent(({ payload }) => {
      dragging.value = !busy.value && (payload.type === 'enter' || payload.type === 'over')
      if (busy.value || payload.type !== 'drop') return
      if (payload.paths.length === 1 && payload.paths[0]) select(payload.paths[0])
      else error.value = 'Drop one video at a time.'
    })
    if (disposed) stop()
    else unlisten = stop
  } catch (cause) {
    error.value = `Drop unavailable. Use Choose video. ${String(cause)}`
  }
})

onUnmounted(() => {
  disposed = true
  unlisten?.()
})

async function chooseVideo() {
  try {
    const path = await open({ title: 'Choose a video', multiple: false, directory: false })
    if (path) select(path)
  } catch (cause) {
    error.value = String(cause)
  }
}

async function exportVideo() {
  if (!source.value || busy.value) return
  busy.value = true
  error.value = ''
  result.value = ''
  try {
    const output = await invoke<string | null>('export_mp4', { source: source.value })
    if (output) result.value = `Saved to ${output}`
  } catch (cause) {
    error.value = String(cause)
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <header class="cds--header app-header" aria-label="Sermon Tools">
    <span class="app-name">Sermon Tools</span>
    <button type="button" class="cds--btn cds--btn--ghost theme-button" @click="toggleTheme">
      {{ dark ? 'Light mode' : 'Dark mode' }}
    </button>
  </header>
  <main class="page">
    <p class="eyebrow">Video encoding</p>
    <h1>Export MP4</h1>
    <p>Convert a local video to H.264 MP4. Your source file stays unchanged.</p>

    <section class="cds--tile drop-zone" :class="{ dragging }" aria-labelledby="source-heading">
      <h2 id="source-heading">Source video</h2>
      <p class="path">{{ source || 'Drop one video here, or choose a file.' }}</p>
      <button type="button" class="cds--btn cds--btn--tertiary" :disabled="busy || !desktop" @click="chooseVideo">
        Choose video
      </button>
    </section>

    <button type="button" class="cds--btn cds--btn--primary" :disabled="!source || busy || !desktop" @click="exportVideo">
      {{ busy ? 'Export in progress' : 'Export MP4' }}
    </button>
    <p class="feedback" role="status">{{ busy ? 'Keep Sermon Tools open until export finishes.' : result }}</p>
    <p v-if="error" class="feedback error" role="alert">{{ error }}</p>
    <p v-if="!desktop" class="feedback">Open the desktop app to select and encode a video.</p>
  </main>
</template>

<style scoped>
:global(html.cds--g100) { color-scheme: dark; }
:global(html.cds--white) { color-scheme: light; }
/* These buttons have no trailing icons to reserve space for. */
button.cds--btn { padding-inline: 0.625rem; }
.app-header { padding-inline: 1.5rem; }
.app-name { font-size: var(--cds-body-compact-01-font-size, 0.875rem); font-weight: 600; }
.theme-button { margin-inline-start: auto; }
.page { max-width: 46rem; margin: 0 auto; padding: 4.5rem 1.5rem 1.5rem; }
.eyebrow { color: var(--cds-text-secondary); margin-bottom: 0.25rem; }
h1 { margin-bottom: 0.5rem; }
h2 { font-size: 1.25rem; }
.drop-zone { margin: 1rem 0; border: 1px dashed var(--cds-border-strong); padding: 1rem; }
.dragging { outline: 2px solid var(--cds-focus); }
.path { margin: 0.5rem 0 0.75rem; overflow-wrap: anywhere; }
.feedback { margin-top: 0.75rem; overflow-wrap: anywhere; white-space: pre-line; }
.feedback:empty { display: none; }
.error { color: var(--cds-text-error); }
</style>
