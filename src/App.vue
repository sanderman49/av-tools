<script setup lang="ts">
import { Channel, invoke, isTauri } from '@tauri-apps/api/core'
import { getCurrentWebview } from '@tauri-apps/api/webview'
import { confirm, open } from '@tauri-apps/plugin-dialog'
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import PresetSettings from './PresetSettings.vue'
import { defaultEncodingConfig, type EncodingConfig } from './encoding-config'
import { builtinPresets, hasUnsavedDrafts, type Preset, type PresetDraft } from './encoding-presets'
import { localTimestamp, sampleVariables } from './template-variables'
import { cloneSettings, useEncodingPresets } from './use-encoding-presets'

interface MediaStream { codec_name: string | null; width: number | null; height: number | null; field_order: string | null }
interface MediaInfo { video: MediaStream | null; audio: MediaStream | null; duration: number | null }
type Output = { kind: 'video' | 'audio'; path: string }
type Preview = { outputs: Output[]; variables: Record<string, string>; videoExtension: string; audioExtension: string }
type OutputOverride = { id: string; folder: string; stem: string }
type ExportRequest = { source: string; config: EncodingConfig; presetName: string; timestamp: string; outputOverride: OutputOverride | null }
type JobStatus = 'Waiting' | 'Encoding' | 'Cancelling' | 'Cancelled' | 'Finished' | 'Failed'
type Progress = { percent: number | null; speed: number | null; etaSeconds: number | null }
type Job = Output & { id: string; source: string; status: JobStatus; progress: Progress | null; error?: string }

const desktop = isTauri()
const manager = ref(false)
const source = ref('')
const media = ref<MediaInfo | null>(null)
const timestamp = ref(localTimestamp())
const outputOverride = ref<OutputOverride | null>(null)
const pickingOutput = ref(false)
const inspecting = ref(false)
const planning = ref(false)
const submitting = ref(false)
const dragging = ref(false)
const error = ref('')
const planError = ref('')
const preview = ref<Preview | null>(null)
const jobs = ref<Job[]>([])
const { active, presets, error: presetError, apply, save, remove } = useEncodingPresets()
const drafts = ref<Record<string, PresetDraft>>({})
const leavingPresets = ref(false)
const selectedDraft = ref('')
const deleting = ref(false)
let unlisten: (() => void) | undefined
let disposed = false
let selection = 0
const draft = computed(() => drafts.value[selectedDraft.value])
const builtIn = computed(() => builtinPresets.some(item => item.id === draft.value?.id))
const fileName = (path: string) => path.split(/[/\\]/).pop() || path
const folderName = (path: string) => path.slice(0, path.length - fileName(path).length)
const revealLabel = /Macintosh|Mac OS X/.test(navigator.userAgent) ? 'Show in Finder' : /Windows/.test(navigator.userAgent) ? 'Show in Explorer' : 'Show in file browser'
const running = computed(() => jobs.value.filter(job => job.status === 'Encoding' || job.status === 'Cancelling').length)
const waiting = computed(() => jobs.value.filter(job => job.status === 'Waiting').length)
const finished = computed(() => jobs.value.filter(job => job.status === 'Finished').length)
const statusText = computed(() => `${running.value} running · ${waiting.value} waiting · ${finished.value} finished`)
function jobStatus(job: Job) {
  const progress = job.status === 'Encoding' ? job.progress : null
  if (!progress) return job.status
  return [job.status, progress.percent === null ? '' : `${Math.floor(progress.percent)}%`, progress.speed === null ? '' : `${progress.speed.toFixed(1)}×`, progress.etaSeconds === null ? '' : `${Math.ceil(progress.etaSeconds / 60)} min left`].filter(Boolean).join(' · ')
}
const mediaDetails = computed(() => {
  const details = media.value
  if (!details) return ''
  const parts = []
  if (details.video) {
    const { width, height, field_order } = details.video
    parts.push(width && height ? `${width} × ${height}` : 'Video')
    if (field_order === 'progressive') parts.push('Progressive')
    else if (field_order && field_order !== 'unknown') parts.push('Interlaced')
  }
  if (details.duration !== null) {
    const seconds = Math.floor(details.duration)
    parts.push(`${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')}`)
  }
  if (details.audio?.codec_name) parts.push(`Audio: ${details.audio.codec_name.toUpperCase()}`)
  else if (!details.audio) parts.push('No audio')
  return parts.join(' · ')
})

function request(): ExportRequest | null {
  if (!source.value || !media.value) return null
  const selected = manager.value ? draft.value : active.value
  if (!selected) return null
  return { source: source.value, config: cloneSettings(selected.settings), presetName: selected.name, timestamp: timestamp.value, outputOverride: manager.value ? null : outputOverride.value }
}

watch(() => JSON.stringify(request()), (payload, _, onCleanup) => {
  preview.value = null
  planError.value = ''
  planning.value = false
  if (payload === 'null') return
  planning.value = true
  let stale = false
  const timer = setTimeout(async () => {
    try {
      const next = await invoke<Preview>('preview_workbench', { request: JSON.parse(payload) })
      if (!stale) preview.value = next
    } catch (cause) {
      if (!stale) planError.value = String(cause)
    } finally { if (!stale) planning.value = false }
  }, 150)
  onCleanup(() => { stale = true; clearTimeout(timer) })
})

const displayVariables = computed(() => {
  const name = draft.value?.name ?? active.value.name
  if (preview.value) return preview.value.variables
  const vars = sampleVariables(name, timestamp.value)
  if (!source.value) return vars
  const filename = fileName(source.value)
  const extension = filename.includes('.') ? filename.split('.').pop() ?? '' : ''
  const video = media.value?.video
  const audio = media.value?.audio
  return { ...vars, SOURCE_PATH: folderName(source.value), SOURCE_FULL_NAME: filename, SOURCE_NAME: extension ? filename.slice(0, -extension.length - 1) : filename, SOURCE_EXTENSION: extension,
    SOURCE_VIDEO_CODEC: video?.codec_name ?? '', SOURCE_AUDIO_CODEC: audio?.codec_name ?? '',
    SOURCE_RESOLUTION: video?.width && video.height ? `${video.width}x${video.height}` : '', SOURCE_SCAN: video?.field_order ?? '', SOURCE_DURATION: '', SOURCE_FRAMERATE: '', }
})
const draftVideoExtension = computed(() => preview.value?.videoExtension || (draft.value?.settings.video.format === 'source' ? displayVariables.value.SOURCE_EXTENSION : draft.value?.settings.video.format) || 'mp4')
const draftAudioExtension = computed(() => preview.value?.audioExtension || (draft.value?.settings.audio.format === 'source' ? 'm4a' : draft.value?.settings.audio.format) || 'mp3')

async function select(path: string) {
  const ticket = ++selection
  source.value = path
  media.value = null
  timestamp.value = localTimestamp()
  error.value = ''
  inspecting.value = true
  try {
    const result = await invoke<MediaInfo>('probe_media', { source: path })
    if (ticket === selection) media.value = result
  } catch (cause) { if (ticket === selection) error.value = String(cause) }
  finally { if (ticket === selection) inspecting.value = false }
}
async function chooseSource() {
  try { const path = await open({ title: 'Choose media', multiple: false }); if (typeof path === 'string') await select(path) }
  catch (cause) { error.value = String(cause) }
}
async function chooseOutput() {
  const config = active.value.settings
  const onlyOutput = preview.value?.outputs.length === 1 ? preview.value.outputs[0] : undefined
  const singleFormat = config.videoEnabled !== config.audioEnabled ? config.videoEnabled ? config.video.format : config.audio.format : 'source'
  const extension = onlyOutput ? (onlyOutput.kind === 'video' ? preview.value?.videoExtension : preview.value?.audioExtension) : singleFormat !== 'source' ? singleFormat : undefined
  const defaultPath = outputOverride.value ? '' : onlyOutput?.path ?? source.value
  const stem = outputOverride.value?.stem || (defaultPath ? fileName(defaultPath).replace(/\.[^.]+$/, '') : 'sermon-export')
  const directory = outputOverride.value?.folder ?? (defaultPath ? folderName(defaultPath) : null)
  pickingOutput.value = true
  error.value = ''
  try {
    const selected = await invoke<OutputOverride | null>('pick_output_override', { directory, stem, extension: extension ?? null })
    if (selected) outputOverride.value = selected
  } catch (cause) { error.value = String(cause) }
  finally { pickingOutput.value = false }
}

onMounted(async () => {
  if (!desktop) return
  try {
    const stop = await getCurrentWebview().onDragDropEvent(({ payload }) => {
      dragging.value = !manager.value && (payload.type === 'enter' || payload.type === 'over')
      if (manager.value || payload.type !== 'drop') return
      if (payload.paths.length === 1 && payload.paths[0]) void select(payload.paths[0])
      else error.value = 'Drop one recording at a time.'
    })
    if (disposed) stop(); else unlisten = stop
  } catch (cause) { error.value = `Drop unavailable. Use Choose file. ${String(cause)}` }
})
onUnmounted(() => { disposed = true; selection++; unlisten?.() })

function applyPreset(id: string) {
  if (id === 'manage-presets') { manage(); return }
  apply(id)
}
function editPreset(preset: Preset) {
  if (!drafts.value[preset.id]) drafts.value[preset.id] = { id: preset.id, name: preset.name, settings: cloneSettings(preset.settings) }
  selectedDraft.value = preset.id
  deleting.value = false
}
function manage() {
  editPreset(active.value)
  manager.value = true
}
async function leavePresets() {
  if (leavingPresets.value) return
  leavingPresets.value = true
  try {
    if (hasUnsavedDrafts(Object.values(drafts.value), presets.value)) {
      const message = 'Leave encoding presets without saving your changes?'
      const discard = desktop ? await confirm(message, { title: 'Unsaved preset changes', kind: 'warning', okLabel: 'Discard changes', cancelLabel: 'Keep editing' }) : window.confirm(message)
      if (!discard) return
    }
    drafts.value = {}
    manager.value = false
  } catch (cause) { error.value = String(cause) }
  finally { leavingPresets.value = false }
}
function makePreset(copy = false) {
  const prior = draft.value
  const key = crypto.randomUUID()
  drafts.value[key] = { id: null, name: copy && prior ? `${prior.name} copy` : '', settings: copy && prior ? cloneSettings(prior.settings) : defaultEncodingConfig() }
  selectedDraft.value = key
  deleting.value = false
}
function savePreset() {
  if (!draft.value || builtIn.value) return
  const item = save(draft.value.id, draft.value.name, draft.value.settings)
  if (item) { delete drafts.value[selectedDraft.value]; editPreset(item) }
}
function deletePreset() {
  const id = draft.value?.id
  if (id && !builtIn.value && remove(id)) { delete drafts.value[selectedDraft.value]; editPreset(active.value) }
}

async function queue() {
  const current = request()
  if (!current || !preview.value || planning.value || submitting.value) return
  submitting.value = true
  error.value = ''
  try {
    const outputs = await invoke<(Output & { id: string })[]>('queue_workbench', { request: current, expectedPaths: preview.value.outputs.map(output => output.path) })
    jobs.value.push(...outputs.map(output => ({ ...output, source: current.source, status: 'Waiting' as const, progress: null })))
    pump()
  } catch (cause) { error.value = String(cause) }
  finally { submitting.value = false }
}
function pump() {
  for (const job of jobs.value.filter(item => item.status === 'Waiting').slice(0, 2 - running.value)) void run(job)
}
async function run(job: Job) {
  job.status = 'Encoding'
  const progress = new Channel<Progress>()
  progress.onmessage = value => { if (job.status === 'Encoding') job.progress = value }
  try {
    job.status = await invoke<boolean>('run_encode', { id: job.id, progress }) ? 'Finished' : 'Cancelled'
  } catch (cause) { job.status = 'Failed'; job.error = String(cause) }
  finally { pump() }
}
async function cancel(job: Job) {
  if (job.status !== 'Waiting' && job.status !== 'Encoding') return
  const previous = job.status
  job.status = previous === 'Waiting' ? 'Cancelled' : 'Cancelling'
  try { await invoke('cancel_encode', { id: job.id }) }
  catch (cause) { job.status = previous; error.value = String(cause) }
  if (previous === 'Waiting') pump()
}
async function reveal(id: string) {
  try { await invoke('reveal_encode', { id }) }
  catch (cause) { error.value = String(cause) }
}
async function clearFinished() {
  try { await invoke('forget_finished'); jobs.value = jobs.value.filter(job => ['Waiting','Encoding','Cancelling'].includes(job.status)) }
  catch (cause) { error.value = String(cause) }
}
</script>

<template>
  <header class="cds--header app-header" :class="{ 'presets-header': manager }">
    <template v-if="manager">
      <button type="button" class="cds--btn cds--btn--ghost" :disabled="leavingPresets" @click="leavePresets">Back</button>
      <strong>Encoding presets</strong>
      <button type="button" class="cds--btn cds--btn--primary push" @click="makePreset()">New preset</button>
    </template>
    <template v-else><strong>Sermon Tools</strong><span class="muted">/</span><strong>Encode</strong></template>
  </header>
  <main class="page" :class="{ 'presets-page': manager }">
    <p v-if="error || presetError" class="error" role="alert">{{ error || presetError }}</p>
    <div v-if="!manager" class="encode-layout">
      <div class="workbench">
        <section class="source-panel" :class="{ dragging }" aria-labelledby="source-heading">
          <h2 id="source-heading">1. Input</h2>
          <p class="file-name" :title="source">{{ source ? fileName(source) : 'Drop a recording here' }}</p>
          <p class="muted" role="status">{{ inspecting ? 'Inspecting media…' : mediaDetails }}</p>
          <button type="button" class="cds--btn cds--btn--tertiary" :disabled="!desktop" @click="chooseSource">Choose file</button>
        </section>
        <div class="flow-arrow muted" aria-hidden="true">→</div>
        <section class="output-panel" aria-labelledby="output-heading">
          <h2 id="output-heading">2. Setup output</h2>
          <div class="preset-row">
            <label for="encode-preset" class="muted">Preset:</label>
            <div class="preset-picker">
              <span class="preset-size" aria-hidden="true">{{ active.name }}</span>
              <select id="encode-preset" class="cds--select-input preset-select" :value="active.id" @change="applyPreset(($event.target as HTMLSelectElement).value)">
                <option v-for="preset in presets" :key="preset.id" :value="preset.id">{{ preset.name }}</option>
                <option value="manage-presets">Manage presets…</option>
              </select>
            </div>
          </div>
          <div class="folder-actions">
            <span class="destination-label" :title="!source ? 'Drop or choose a source file.' : undefined"><strong>Destination:</strong><template v-if="!source"> <span class="muted">Drop or choose a source file.</span></template></span>
            <button type="button" class="cds--btn cds--btn--ghost" aria-label="Override destination and filename" :disabled="!desktop || submitting || pickingOutput" @click="chooseOutput">Override…</button>
            <button v-if="outputOverride" type="button" class="cds--btn cds--btn--ghost" :disabled="submitting || pickingOutput" @click="outputOverride = null">Use preset destination</button>
          </div>
          <p v-if="planError" class="error" role="alert">{{ planError }}</p>
          <p v-else-if="planning" role="status">Resolving outputs…</p>
          <div v-for="output in preview?.outputs" :key="output.kind" class="output">
            <strong>{{ fileName(output.path) }}</strong><small class="muted">{{ output.kind === 'video' ? 'Video' : 'Audio' }}</small>
            <div class="muted path">{{ folderName(output.path) }}</div>
          </div>
          <div class="queue-actions"><button type="button" class="cds--btn cds--btn--primary" :disabled="!desktop || !preview || planning || submitting || pickingOutput" @click="queue">{{ submitting ? 'Preparing…' : 'Export' }}</button></div>
        </section>
      </div>
      <div class="flow-arrow jobs-arrow muted" aria-hidden="true">→</div>
      <section class="queue" aria-labelledby="jobs-heading">
        <div class="queue-heading"><h2 id="jobs-heading">3. Export queue</h2><small class="push muted">{{ statusText }}</small><button v-if="jobs.some(job => ['Finished','Failed','Cancelled'].includes(job.status))" type="button" class="cds--btn cds--btn--ghost" @click="clearFinished">Clear history</button></div>
        <p v-if="!jobs.length" class="empty muted">No exports queued.</p>
        <div v-else class="table-wrap"><table>
          <thead><tr><th scope="col">Recording</th><th scope="col">Output</th><th scope="col">Status</th><th scope="col">Action</th></tr></thead>
          <tbody><tr v-for="job in jobs" :key="job.id">
            <td>{{ fileName(job.source) }}</td><td class="file-name" :title="job.path">{{ fileName(job.path) }}</td>
            <td><span :class="{ success: job.status === 'Finished', error: job.status === 'Failed' }">{{ jobStatus(job) }}</span><small v-if="job.error" class="job-error">{{ job.error }}</small></td>
            <td><button v-if="job.status === 'Waiting' || job.status === 'Encoding'" type="button" class="cds--btn cds--btn--ghost" @click="cancel(job)">{{ job.status === 'Waiting' ? 'Remove' : 'Cancel' }}</button><button v-else-if="job.status === 'Finished'" type="button" class="cds--btn cds--btn--ghost" @click="reveal(job.id)">{{ revealLabel }}</button></td>
          </tr></tbody>
        </table></div>
      </section>
    </div>
    <section v-else class="manager-layout" aria-label="Manage encoding presets">
        <nav class="preset-list" aria-label="Choose a preset to edit">
          <button v-for="preset in presets" :key="preset.id" type="button" :aria-pressed="selectedDraft === preset.id" @click="editPreset(preset)">{{ preset.name }}</button>
          <button v-if="draft?.id === null" type="button" aria-pressed="true">{{ draft.name || 'New preset' }}</button>
        </nav>
        <div v-if="draft" :key="selectedDraft" class="editor">
          <h3>{{ draft.name || 'New preset' }} <small v-if="builtIn" class="muted">Built-in</small></h3>
          <fieldset :disabled="builtIn">
            <label class="setting-row"><span>Preset name</span><input v-model="draft.name" class="cds--text-input" maxlength="80"></label>
            <PresetSettings v-model="draft.settings" :variables="displayVariables" :video-extension="draftVideoExtension" :audio-extension="draftAudioExtension" @error="error = $event" />
          </fieldset>
          <p v-if="planError && !builtIn" class="error" role="status">{{ planError }}</p>
          <div class="bar actions"><div><button type="button" class="cds--btn cds--btn--ghost" @click="makePreset(true)">Duplicate</button><button v-if="draft.id && !builtIn && !deleting" type="button" class="cds--btn cds--btn--ghost" @click="deleting = true">Delete</button><template v-if="deleting"><button type="button" class="cds--btn cds--btn--danger" @click="deletePreset">Delete preset</button><button type="button" class="cds--btn cds--btn--ghost" @click="deleting = false">Keep preset</button></template></div><button v-if="!builtIn" type="button" class="cds--btn cds--btn--primary" :disabled="!draft.name.trim()" @click="savePreset">Save preset</button></div>
        </div>
    </section>
  </main>
</template>
<style>
:root{--field-chevron:url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 12 8'%3E%3Cpath d='m1 1 5 5 5-5' fill='none' stroke='%23a8a8a8' stroke-width='1.5'/%3E%3C/svg%3E")}
html.cds--g100{color-scheme:dark}html.cds--white{color-scheme:light}.setting-row{display:grid;grid-template-columns:minmax(7rem,1fr) minmax(0,2fr);gap:.5rem;align-items:start;padding-block:.25rem}.setting-row>span,.setting-row>label{align-self:start;padding-block-start:.15rem}.setting-row :is(input.cds--text-input,select){min-width:0;width:100%;padding-inline-start:.625rem}.setting-row select{appearance:none;padding-inline-end:1.75rem;background-image:var(--field-chevron);background-repeat:no-repeat;background-size:.75rem .5rem;background-position:right .625rem center}.setting-row :is(input.cds--text-input,select):focus{outline:none;box-shadow:inset 2px 0 var(--cds-focus)}@media(forced-colors:active){.setting-row :is(input.cds--text-input,select):focus{outline:2px solid Highlight;outline-offset:-2px}}.setting-row :is(input,select):disabled{cursor:not-allowed}button.cds--btn{padding-inline:.625rem}
</style>
<style scoped>
.app-header{padding-inline:1.5rem;gap:.75rem}.push{margin-inline-start:auto}.page{padding:4.5rem 1.5rem 1.5rem}.app-header.presets-header,.page.presets-page{padding-inline:.75rem}.muted{color:var(--cds-text-secondary)}.error{color:var(--cds-text-error);white-space:pre-line;overflow-wrap:anywhere}.success{color:var(--cds-support-success)}h2{font-size:1.125rem;font-weight:600}h3{font-size:1rem;font-weight:600}.workbench{display:grid;grid-template-columns:minmax(0,1fr) auto minmax(0,1fr);gap:.75rem}.flow-arrow{align-self:center;justify-self:center;font-size:1.5rem;line-height:1}.source-panel,.output-panel,.queue{min-width:0;padding:.75rem;background:var(--cds-layer-01)}.source-panel{border:1px dashed var(--cds-border-strong)}.source-panel.dragging{outline:2px solid var(--cds-focus)}.workbench p{font-size:.875rem;margin-block:.375rem}.workbench h2,.file-name,.path{overflow-wrap:anywhere}.output{margin-block-start:.625rem}.output small,.editor h3 small{margin-inline-start:.5rem}.path{font-size:.75rem;margin-block-start:.125rem}.bar{display:flex;flex-wrap:wrap;align-items:center;gap:.5rem;padding:.5rem .75rem;border-block-end:1px solid var(--cds-border-subtle)}.actions{justify-content:space-between}.queue-actions{display:flex;justify-content:flex-end;margin-block-start:.75rem}.folder-actions{display:flex;align-items:center;flex-wrap:wrap;gap:.375rem;margin-block:.375rem;font-size:.875rem}.destination-label{min-width:0;max-width:100%;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}.destination-label>.muted{margin-inline-start:.375rem}.encode-layout{display:grid;gap:.75rem;align-items:start}.workbench{min-width:0}.queue{align-self:stretch}.queue-heading{display:flex;align-items:center;flex-wrap:wrap;gap:.375rem;margin-block-end:.375rem}.jobs-arrow{transform:rotate(90deg)}@media(min-width:57rem){.encode-layout{grid-template-columns:minmax(0,5fr) auto minmax(0,4fr)}.jobs-arrow{transform:none}}.empty{margin-block:.375rem;font-size:.875rem}.table-wrap{overflow-x:auto}table{width:100%;font-size:.875rem;border-collapse:collapse}th,td{text-align:start;padding:.375rem .75rem;border-block-end:1px solid var(--cds-border-subtle)}th{background:var(--cds-layer-02)}td{background:var(--cds-layer-01)}.job-error{display:block;white-space:pre-line}.preset-row{display:flex;align-items:center;gap:.375rem;margin-block:.375rem;font-size:.875rem}.preset-row label{flex:none;white-space:nowrap}.preset-picker{position:relative;display:inline-grid;max-width:100%;min-width:0}.preset-size{visibility:hidden;min-height:1.5rem;padding-inline:.625rem 1.75rem;white-space:nowrap;overflow:hidden;font-size:var(--cds-body-compact-01-font-size,.875rem);letter-spacing:var(--cds-body-compact-01-letter-spacing,.16px)}.preset-select{position:absolute;inset:0;width:100%;height:100%;min-width:0;appearance:none;padding-inline:.625rem 1.75rem;background-image:var(--field-chevron);background-repeat:no-repeat;background-size:.75rem .5rem;background-position:right .625rem center}.preset-list button{display:block;width:100%;padding:.375rem .625rem;border:0;border-inline-start:2px solid transparent;background:none;color:inherit;text-align:start;font:inherit;cursor:pointer}.preset-list button:hover{background:var(--cds-layer-hover-01)}.preset-list button[aria-pressed=true]{border-inline-start-color:var(--cds-border-interactive);background:var(--cds-layer-selected-01)}.manager-layout{display:grid;grid-template-columns:minmax(10rem,1fr) 3fr}.preset-list{border-inline-end:1px solid var(--cds-border-subtle)}.editor{min-width:0;padding:.75rem}.editor>.actions{margin-block-start:.75rem;padding-inline:0;border-block-start:1px solid var(--cds-border-subtle);border-block-end:0}@media(max-width:42rem){.page{padding-inline:1rem}.workbench,.manager-layout{grid-template-columns:1fr}.flow-arrow{transform:rotate(90deg)}.preset-list{border-inline-end:0;border-block-end:1px solid var(--cds-border-subtle)}}
</style>
