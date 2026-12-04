<script setup lang="ts">
import { Channel, invoke, isTauri } from '@tauri-apps/api/core'
import { getCurrentWebview } from '@tauri-apps/api/webview'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { confirm, open } from '@tauri-apps/plugin-dialog'
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import PresetSettings from './PresetSettings.vue'
import MediaKindIcon from './MediaKindIcon.vue'
import { defaultEncodingConfig, type EncodingConfig } from './encoding-config'
import { builtinPresets, hasUnsavedDrafts, type Preset, type PresetDraft } from './encoding-presets'
import { localTimestamp, sampleVariables } from './template-variables'
import { cloneSettings, useEncodingPresets } from './use-encoding-presets'

interface MediaStream {
  codec_name: string | null; width: number | null; height: number | null; field_order: string | null
  avg_frame_rate: string | null; sample_rate: string | null; bit_rate: string | null; channels: number | null
}
interface MediaInfo { video: MediaStream | null; audio: MediaStream | null; duration: number | null; format_name: string | null }
type Output = { kind: 'video' | 'audio'; path: string; details: string }
type Preview = { outputs: Output[]; variables: Record<string, string>; videoExtension: string; audioExtension: string }
type ExportRequest = { source: string; config: EncodingConfig; presetName: string; timestamp: string; outputFolder: string | null }
type JobStatus = 'Waiting' | 'Encoding' | 'Cancelling' | 'Cancelled' | 'Finished' | 'Failed'
type Progress = { percent: number | null; speed: number | null; etaSeconds: number | null }
type Job = Output & { id: string; source: string; status: JobStatus; progress: Progress | null; error?: string }

const desktop = isTauri()
const manager = ref(false)
const source = ref('')
const media = ref<MediaInfo | null>(null)
const timestamp = ref(localTimestamp())
const outputFolder = ref<string | null>(null)
const pickingOutput = ref(false)
const inspecting = ref(false)
const planning = ref(false)
const submitting = ref(false)
const dragging = ref(false)
const error = ref('')
const planError = ref('')
const preview = ref<Preview | null>(null)
const jobs = ref<Job[]>([])
const updatingHistory = ref(false)
const { active, presets, error: presetError, apply, save, remove } = useEncodingPresets()
const drafts = ref<Record<string, PresetDraft>>({})
const leavingPresets = ref(false)
const selectedDraft = ref('')
const deleting = ref(false)
let unlisten: (() => void) | undefined
let unlistenClose: (() => void) | undefined
let disposed = false
let selection = 0
const draft = computed(() => drafts.value[selectedDraft.value])
const builtIn = computed(() => builtinPresets.some(item => item.id === draft.value?.id))
const unsavedPresets = computed(() => manager.value && hasUnsavedDrafts(Object.values(drafts.value), presets.value))
const canSavePreset = computed(() => {
  const current = draft.value
  return !!current?.name.trim() && !builtIn.value && hasUnsavedDrafts([current], presets.value)
})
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
  const video = media.value?.video
  const audio = media.value?.audio
  const formats = media.value?.format_name?.split(',') ?? []
  const extension = fileName(source.value).split('.').pop()?.toLowerCase()
  const container = (formats.find(format => format === extension) ?? formats[0])?.toUpperCase()
  const duration = media.value?.duration
  const seconds = duration == null ? null : Math.floor(duration)
  const length = seconds === null ? '' : `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')}`
  const [frames, interval] = video?.avg_frame_rate?.split('/').map(Number) ?? []
  const fps = frames && interval ? frames / interval : 0
  const rate = (value: string | null, divisor: number, units: string) => {
    const number = Number(value) / divisor
    return Number.isFinite(number) && number > 0 ? `${+number.toFixed(3)} ${units}` : ''
  }
  return {
    video: video && [container, video.codec_name?.toUpperCase(), video.width && video.height && `${video.width}×${video.height}`,
      Number.isFinite(fps) && fps > 0 && `${+fps.toFixed(3)} fps`, video.field_order === 'progressive' ? 'Progressive' :
        ['tt', 'bb', 'tb', 'bt'].includes(video.field_order ?? '') ? 'Interlaced' : '', rate(video.bit_rate, 1000, 'kbps'), length].filter(Boolean).join(' · '),
    audio: audio && [!video && container, audio.codec_name?.toUpperCase(), rate(audio.bit_rate, 1000, 'kbps'), rate(audio.sample_rate, 1, 'Hz'),
      audio.channels && `Channels: ${audio.channels}`, !video && length].filter(Boolean).join(' · '),
  }
})

const needsOutputFolder = computed(() => !active.value.settings.paths.destination.trim() && !outputFolder.value)
function request(): ExportRequest | null {
  if (!source.value || !media.value) return null
  const selected = manager.value ? draft.value : active.value
  if (!selected) return null
  return { source: source.value, config: cloneSettings(selected.settings), presetName: selected.name, timestamp: timestamp.value, outputFolder: manager.value || selected.settings.paths.destination.trim() ? null : outputFolder.value }
}

watch(() => {
  const current = request()
  return JSON.stringify(current?.outputFolder || current?.config.paths.destination.trim() ? current : null)
}, (payload, _, onCleanup) => {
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
async function chooseOutputFolder() {
  pickingOutput.value = true
  error.value = ''
  try {
    const selected = await open({ directory: true, multiple: false, title: 'Choose output folder' })
    if (typeof selected !== 'string') return null
    outputFolder.value = selected
    return selected
  } catch (cause) { error.value = String(cause); return null }
  finally { pickingOutput.value = false }
}

onMounted(async () => {
  if (!desktop) return
  try {
    const stop = await getCurrentWindow().onCloseRequested(async event => {
      if (unsavedPresets.value && !await confirmDiscard('Close Sermon Tools without saving your preset changes?')) event.preventDefault()
    })
    if (disposed) stop(); else unlistenClose = stop
  } catch (cause) { error.value = `Could not enable the unsaved preset close warning. ${String(cause)}` }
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
onUnmounted(() => { disposed = true; selection++; unlisten?.(); unlistenClose?.() })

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
async function confirmDiscard(message: string) {
  if (leavingPresets.value) return false
  leavingPresets.value = true
  try {
    return desktop ? await confirm(message, { title: 'Unsaved preset changes', kind: 'warning', okLabel: 'Discard changes', cancelLabel: 'Keep editing' }) : window.confirm(message)
  } catch (cause) { error.value = String(cause); return false }
  finally { leavingPresets.value = false }
}
async function leavePresets() {
  if (unsavedPresets.value && !await confirmDiscard('Leave encoding presets without saving your changes?')) return
  drafts.value = {}
  manager.value = false
}
function makePreset(copy = false) {
  const prior = draft.value
  const key = crypto.randomUUID()
  drafts.value[key] = { id: null, name: copy && prior ? `${prior.name} copy` : '', settings: copy && prior ? cloneSettings(prior.settings) : defaultEncodingConfig() }
  selectedDraft.value = key
  deleting.value = false
}
function savePreset() {
  if (!draft.value || !canSavePreset.value) return
  const item = save(draft.value.id, draft.value.name, draft.value.settings)
  if (item) { delete drafts.value[selectedDraft.value]; editPreset(item) }
}
function deletePreset() {
  const id = draft.value?.id
  if (id && !builtIn.value && remove(id)) { delete drafts.value[selectedDraft.value]; editPreset(active.value) }
}

async function queue() {
  const current = request()
  if (!current || planning.value || submitting.value || pickingOutput.value) return
  submitting.value = true
  error.value = ''
  try {
    let plan = preview.value
    if (needsOutputFolder.value) {
      const folder = await chooseOutputFolder()
      if (!folder) return
      current.outputFolder = folder
      plan = await invoke<Preview>('preview_workbench', { request: current })
    }
    if (!plan || manager.value || JSON.stringify(current) !== JSON.stringify(request())) return
    const outputs = await invoke<(Output & { id: string })[]>('queue_workbench', { request: current, expectedPaths: plan.outputs.map(output => output.path) })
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
  job.status = 'Cancelling'
  try {
    await invoke('cancel_encode', { id: job.id })
    if (previous === 'Waiting') job.status = 'Cancelled'
  }
  catch (cause) { job.status = previous; error.value = String(cause) }
  if (previous === 'Waiting') pump()
}
async function retry(job: Job) {
  if (job.status !== 'Cancelled' || updatingHistory.value) return
  updatingHistory.value = true
  error.value = ''
  try {
    await invoke('retry_encode', { id: job.id })
    job.progress = null
    job.error = undefined
    job.status = 'Waiting'
    pump()
  } catch (cause) { error.value = String(cause) }
  finally { updatingHistory.value = false }
}
async function reveal(id: string) {
  try { await invoke('reveal_encode', { id }) }
  catch (cause) { error.value = String(cause) }
}
async function clearFinished() {
  if (updatingHistory.value) return
  updatingHistory.value = true
  const terminal = jobs.value.filter(job => ['Finished','Failed','Cancelled'].includes(job.status)).map(job => job.id)
  try { await invoke('forget_finished', { ids: terminal }); jobs.value = jobs.value.filter(job => !terminal.includes(job.id)) }
  catch (cause) { error.value = String(cause) }
  finally { updatingHistory.value = false }
}
</script>

<template>
  <header class="cds--header app-header" :class="{ 'presets-header': manager }">
    <template v-if="manager">
      <button type="button" class="cds--btn cds--btn--ghost" :disabled="leavingPresets" @click="leavePresets"><span aria-hidden="true">←</span>&nbsp;Back</button>
      <strong>Encoding presets</strong>
    </template>
    <template v-else><strong>Sermon Tools</strong><span class="muted">/</span><strong>Post-process</strong></template>
  </header>
  <main class="page" :class="{ 'presets-page': manager }">
    <p v-if="!manager && (error || presetError)" class="error" role="alert">{{ error || presetError }}</p>
    <div v-if="!manager" class="encode-layout">
      <div class="workbench">
        <section class="source-panel" :class="{ dragging }" aria-labelledby="source-heading">
          <div class="processing-options">
            <div>
              <h2 id="source-heading">1. Select media</h2>
              <p v-if="!source" class="muted">Drop a recording here</p>
              <button type="button" class="cds--btn cds--btn--tertiary" :disabled="!desktop" @click="chooseSource">Choose file</button>
            </div>
            <div class="planned-outputs" role="status">
              <p v-if="inspecting" class="muted">Inspecting media…</p>
              <div v-else-if="source" class="output">
                <strong class="output-name file-name" :title="source">{{ fileName(source) }}</strong>
                <div v-if="mediaDetails.video" class="muted output-details">Video - {{ mediaDetails.video }}</div>
                <div v-if="mediaDetails.audio" class="muted output-details">Audio - {{ mediaDetails.audio }}</div>
              </div>
            </div>
          </div>
        </section>
        <div class="flow-arrow muted" aria-hidden="true">↓</div>
        <section class="output-panel" aria-labelledby="output-heading">
          <div class="processing-options">
            <div>
              <h2 id="output-heading">2. Processing options</h2>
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
              <div v-if="needsOutputFolder" class="folder-actions">
                <strong>Output folder:</strong>
                <button type="button" class="cds--btn cds--btn--ghost" :disabled="!desktop || submitting || pickingOutput" @click="chooseOutputFolder">Choose folder…</button>
              </div>
              <div class="queue-actions"><button type="button" class="cds--btn cds--btn--primary" :disabled="!desktop || !media || (!preview && !needsOutputFolder) || planning || submitting || pickingOutput" @click="queue">{{ submitting ? 'Preparing…' : 'Export' }}</button></div>
            </div>
            <div class="planned-outputs">
              <p v-if="planError" class="error" role="alert">{{ planError }}</p>
              <p v-else-if="planning" role="status">Resolving outputs…</p>
              <div v-for="output in preview?.outputs" :key="output.kind" class="output">
                <div class="output-name output-name-with-kind">
                  <strong class="file-name">{{ fileName(output.path) }}</strong>
                  <small class="muted output-kind"><MediaKindIcon :kind="output.kind" aria-hidden="true" />{{ output.kind === 'video' ? 'Video' : 'Audio' }}</small>
                </div>
                <div v-for="(line, index) in output.details.split('\n')" :key="index" class="muted output-details">{{ index > 0 ? `Audio - ${line.replace(/^Audio: /, '')}` : `${output.kind === 'video' ? 'Video' : 'Audio'} - ${line}` }}</div>
                <div class="muted path">{{ folderName(output.path) }}</div>
              </div>
            </div>
          </div>
        </section>
      </div>
      <div class="flow-arrow muted" aria-hidden="true">↓</div>
      <section class="queue" aria-labelledby="jobs-heading">
        <div class="queue-heading"><h2 id="jobs-heading">3. Processing queue</h2><small class="push muted">{{ statusText }}</small><button v-if="jobs.some(job => ['Finished','Failed','Cancelled'].includes(job.status))" type="button" class="cds--btn cds--btn--ghost" :disabled="updatingHistory" @click="clearFinished">Clear history</button></div>
        <p v-if="!jobs.length" class="empty muted">No exports queued.</p>
        <div v-else class="table-wrap"><table>
          <thead><tr><th scope="col">Recording</th><th scope="col">Output</th><th scope="col">Status</th><th scope="col">Action</th></tr></thead>
          <tbody><tr v-for="job in jobs" :key="job.id">
            <td>{{ fileName(job.source) }}</td>
            <td :title="job.path">
              <span class="job-output">
                <MediaKindIcon :kind="job.kind" role="img" :aria-label="job.kind === 'video' ? 'Video output' : 'Audio output'" :title="job.kind === 'video' ? 'Video' : 'Audio'" />
                <span class="file-name">{{ fileName(job.path) }}<small class="muted output-details">{{ job.details }}</small></span>
              </span>
            </td>
            <td><span :class="{ success: job.status === 'Finished', error: job.status === 'Failed' }">{{ jobStatus(job) }}</span><small v-if="job.error" class="job-error">{{ job.error }}</small></td>
            <td><button v-if="job.status === 'Waiting' || job.status === 'Encoding'" type="button" class="cds--btn cds--btn--ghost" @click="cancel(job)">{{ job.status === 'Waiting' ? 'Remove' : 'Cancel' }}</button><button v-else-if="job.status === 'Cancelled'" type="button" class="cds--btn cds--btn--ghost" :disabled="updatingHistory" @click="retry(job)">Try again</button><button v-else-if="job.status === 'Finished'" type="button" class="cds--btn cds--btn--ghost" @click="reveal(job.id)">{{ revealLabel }}</button></td>
          </tr></tbody>
        </table></div>
      </section>
    </div>
    <section v-else class="manager-layout" aria-label="Manage encoding presets">
        <nav class="preset-list" aria-label="Choose a preset to edit">
          <div class="preset-list-toolbar">
            <button type="button" class="cds--btn cds--btn--ghost new-preset" aria-label="New preset" title="New preset" @click="makePreset()"><svg aria-hidden="true" width="24" height="24" viewBox="0 0 16 16" fill="currentColor"><path d="M13 7.5H8.5V3h-1v4.5H3v1h4.5V13h1V8.5H13z" /></svg></button>
          </div>
          <button v-for="preset in presets" :key="preset.id" type="button" :aria-pressed="selectedDraft === preset.id" @click="editPreset(preset)">{{ preset.name }}</button>
          <button v-if="draft?.id === null" type="button" aria-pressed="true">{{ draft.name || 'New preset' }}</button>
        </nav>
        <div v-if="draft" :key="selectedDraft" class="editor">
          <div class="editor-heading">
            <label class="preset-name"><span>Preset name</span><input v-model="draft.name" class="cds--text-input" maxlength="80" :disabled="builtIn"></label>
            <small v-if="builtIn" class="muted">Built-in</small>
            <div class="preset-actions">
              <button type="button" class="cds--btn cds--btn--ghost" @click="makePreset(true)">Duplicate</button>
              <button v-if="draft.id && !builtIn && !deleting" type="button" class="cds--btn cds--btn--ghost" @click="deleting = true">Delete</button>
              <template v-if="deleting"><button type="button" class="cds--btn cds--btn--danger" @click="deletePreset">Delete preset</button><button type="button" class="cds--btn cds--btn--ghost" @click="deleting = false">Keep preset</button></template>
              <button v-if="!builtIn" type="button" class="cds--btn cds--btn--primary" :disabled="!canSavePreset" @click="savePreset">Save preset</button>
            </div>
          </div>
          <p v-if="error || presetError" class="error" role="alert">{{ error || presetError }}</p>
          <fieldset :disabled="builtIn">
            <PresetSettings v-model="draft.settings" :variables="displayVariables" :video-extension="draftVideoExtension" :audio-extension="draftAudioExtension" @error="error = $event" />
          </fieldset>
          <p v-if="planError && !builtIn" class="error" role="status">{{ planError }}</p>
        </div>
    </section>
  </main>
</template>
<style>
:root{--field-chevron:url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 12 8'%3E%3Cpath d='m1 1 5 5 5-5' fill='none' stroke='%23a8a8a8' stroke-width='1.5'/%3E%3C/svg%3E")}
html{overscroll-behavior:none}html.cds--g100{color-scheme:dark}html.cds--white{color-scheme:light}.setting-row{display:grid;grid-template-columns:minmax(7rem,1fr) minmax(0,2fr);gap:.5rem;align-items:start;padding-block:.25rem}.setting-row>span,.setting-row>label{align-self:start;padding-block-start:.15rem}.setting-row :is(input.cds--text-input,select){min-width:0;width:100%;padding-inline-start:.625rem}.setting-row select{appearance:none;padding-inline-end:1.75rem;background-image:var(--field-chevron);background-repeat:no-repeat;background-size:.75rem .5rem;background-position:right .625rem center}.setting-row :is(input.cds--text-input,select):focus{outline:none;box-shadow:inset 2px 0 var(--cds-focus)}@media(forced-colors:active){.setting-row :is(input.cds--text-input,select):focus{outline:2px solid Highlight;outline-offset:-2px}}.setting-row :is(input,select):disabled{cursor:not-allowed}button.cds--btn{padding-inline:.625rem}
</style>
<style scoped>
.app-header{padding-inline:1.5rem;gap:.75rem}.push{margin-inline-start:auto}.page{padding:4.5rem 1.5rem 1.5rem}.app-header.presets-header,.page.presets-page{padding-inline:.75rem}.page.presets-page{display:grid;grid-template-rows:minmax(0,1fr);height:100vh;padding-block:3rem 0}.muted{color:var(--cds-text-secondary)}.error{color:var(--cds-text-error);white-space:pre-line;overflow-wrap:anywhere}.success{color:var(--cds-support-success)}h2{font-size:1.125rem;font-weight:600}h3{font-size:1rem;font-weight:600}.encode-layout,.workbench{display:grid;grid-template-columns:minmax(0,1fr);gap:.75rem}.flow-arrow{align-self:center;justify-self:center;font-size:1.5rem;line-height:1}.source-panel,.output-panel,.queue{min-width:0;padding:.75rem;background:var(--cds-layer-01)}.source-panel{border:1px dashed var(--cds-border-strong)}.source-panel.dragging{outline:2px solid var(--cds-focus)}.workbench p{font-size:.875rem;margin-block:.375rem}.source-panel p{margin-block:.5rem}.source-panel button{margin-block-start:.5rem}.workbench h2,.file-name,.path{overflow-wrap:anywhere}.processing-options{display:grid;gap:0 1.5rem}.planned-outputs{min-width:0}@media(min-width:48rem){.processing-options{grid-template-columns:minmax(0,2fr) minmax(0,3fr);align-items:center}}.source-panel,.output-panel{padding:1.125rem 1.25rem}.output-panel{border:1px solid transparent}.processing-options{row-gap:.75rem}.output-panel .processing-options>div:first-child{align-self:start}.processing-options .folder-actions{margin-block-start:.75rem}.output{margin-block-start:.625rem}.output+.output{margin-block-start:1.125rem}.output-panel .planned-outputs{display:grid;gap:1rem}.planned-outputs .output{display:grid;gap:.125rem;margin:0}.planned-outputs .output-details,.planned-outputs .path{margin:0;line-height:1.333}.output-name{display:block;padding-block-end:.25rem}.output-name-with-kind{display:flex;align-items:center;flex-wrap:wrap;gap:.25rem .5rem}.output-name-with-kind .file-name{min-width:0}.output-kind{display:inline-flex;align-items:center;gap:.25rem;font-size:.875rem;line-height:1}.output-kind svg{width:1rem;height:1rem}.path,.output-details{display:block;font-size:.75rem;margin-block-start:.125rem}.output-details{line-height:1.333;white-space:pre-line}.queue-actions{display:flex;margin-block-start:.75rem}.folder-actions{display:flex;align-items:center;flex-wrap:wrap;gap:.375rem;margin-block:.375rem;font-size:.875rem}.queue{padding-block:1rem}.queue-heading{display:flex;align-items:center;flex-wrap:wrap;gap:.375rem;margin-block-end:.5rem}.empty{margin-block:.375rem;font-size:.875rem}.table-wrap{overflow-x:auto}table{width:100%;min-width:40rem;table-layout:fixed;font-size:.875rem;border-collapse:collapse}th:nth-child(-n+2){width:30%}th:last-child{width:9rem}th,td{text-align:start;vertical-align:middle;padding:.5rem .75rem;overflow-wrap:anywhere}th{background:var(--cds-layer-02)}td{padding-block:.75rem}tbody tr+tr td{border-block-start:1px solid var(--cds-border-subtle)}.queue td button.cds--btn{align-items:center;min-block-size:1.5rem;padding:0 .375rem 0 0;line-height:inherit}.job-output{display:flex;align-items:center;gap:.375rem}.job-output svg{flex:none;color:var(--cds-icon-secondary)}.job-output .file-name{min-width:0}.job-error{display:block;white-space:pre-line}.preset-row{display:flex;align-items:center;gap:.375rem;margin-block:.375rem;font-size:.875rem}.preset-row label{flex:none;white-space:nowrap}.preset-picker{position:relative;display:inline-grid;max-width:100%;min-width:0}.preset-size{visibility:hidden;min-height:1.5rem;padding-inline:.625rem 1.75rem;white-space:nowrap;overflow:hidden;font-size:var(--cds-body-compact-01-font-size,.875rem);letter-spacing:var(--cds-body-compact-01-letter-spacing,.16px)}.preset-select{position:absolute;inset:0;width:100%;height:100%;min-width:0;appearance:none;padding-inline:.625rem 1.75rem;background-image:var(--field-chevron);background-repeat:no-repeat;background-size:.75rem .5rem;background-position:right .625rem center}.preset-list-toolbar{position:sticky;inset-block-start:0;z-index:1;display:flex;padding:.75rem .625rem .5rem;background:var(--cds-background)}button.new-preset{justify-content:center;align-items:center;inline-size:2.25rem;min-block-size:2.25rem;padding:0}.preset-list button:not(.new-preset){display:block;width:100%;padding:.375rem .625rem;border:0;border-inline-start:2px solid transparent;background:none;color:inherit;text-align:start;font:inherit;cursor:pointer}.preset-list button:not(.new-preset):hover{background:var(--cds-layer-hover-01)}.preset-list button[aria-pressed=true]{border-inline-start-color:var(--cds-border-interactive);background:var(--cds-layer-selected-01)}.manager-layout{display:grid;grid-template-columns:minmax(10rem,1fr) minmax(0,3fr);grid-template-rows:minmax(0,1fr)}.preset-list,.editor{overflow:auto;overscroll-behavior:none}.preset-list{border-inline-end:1px solid var(--cds-border-subtle)}.editor{min-width:0;padding:.75rem .75rem 1.5rem}.editor-heading,.preset-actions{display:flex;align-items:center;flex-wrap:wrap;gap:.5rem}.editor-heading{margin-block-end:.5rem}.preset-name{display:flex;align-items:center;gap:.5rem;flex:1 1 16rem;min-width:0}.preset-name span{white-space:nowrap}.preset-name input{min-width:0}.preset-actions{margin-inline-start:auto}@media(max-width:42rem){.page{padding-inline:1rem}.manager-layout{grid-template-columns:minmax(0,1fr);grid-template-rows:minmax(0,1fr) minmax(0,3fr)}.preset-list{border-inline-end:0;border-block-end:1px solid var(--cds-border-subtle)}}
</style>
