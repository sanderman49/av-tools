<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { invoke, isTauri } from '@tauri-apps/api/core'
import { open } from '@tauri-apps/plugin-dialog'
import { audioFormats, codecs, containers, trackCodecs, type AudioOptions, type EncodingConfig } from './encoding-config'
import AudioSettings from './AudioSettings.vue'
import SettingHelp from './SettingHelp.vue'
import StepperField from './StepperField.vue'
import TemplateField from './TemplateField.vue'
const config = defineModel<EncodingConfig>({ required: true })
defineProps<{ variables: Record<string, string>; videoExtension: string; audioExtension: string }>()
const emit = defineEmits<{ error: [message: string] }>()
const heights = [480, 720, 1080, 1440, 2160]
const frameRates = ['source', '23.976', '24', '25', '29.97', '30', '50', '59.94', '60']
const speeds = ['ultrafast', 'superfast', 'veryfast', 'faster', 'fast', 'medium', 'slow', 'slower', 'veryslow']
const labels: Record<string, string> = { libx264:'H.264', libx265:'H.265 / HEVC', libvp9:'VP9', libsvtav1:'AV1', aac:'AAC', opus:'Opus', flac:'FLAC', pcm:'PCM', copy:'Copy source audio', source:'Copy source audio', m4a:'M4A (AAC)', ogg:'Ogg Vorbis' }
const algorithms = [['bicubic','Bicubic'],['lanczos','Lanczos'],['ewa_lanczos','EWA Lanczos + antiringing'],['spline','Spline'],['fsrcnnx','FSRCNNX'],['bilinear','Bilinear'],['neighbor','Nearest neighbor']]
const matchSource = computed(() => config.value.video.format === 'source')
const encodeVideo = computed(() => config.value.videoEnabled && !matchSource.value)
const videoCodecOptions = computed(() => config.value.video.format === 'source' ? Object.keys(labels).slice(0, 4) : codecs[config.value.video.format])
const trackCodecOptions = computed(() => trackCodecs[config.value.video.format])
const qualityLimit = computed(() => ['libvp9','libsvtav1'].includes(config.value.video.codec) ? 63 : 51)
const quality = computed<number | null>({get: () => config.value.video.quality, set: value => { if (value !== null) config.value.video.quality = value }})
const customSize = ref(false)
const resolution = computed({ get: () => customSize.value || config.value.video.width !== null ? 'custom' : config.value.video.height === null ? 'source' : String(config.value.video.height), set: (v: string) => {
  customSize.value = v === 'custom'; config.value.video.width = customSize.value ? 1920 : null; config.value.video.height = customSize.value ? 1080 : v === 'source' ? null : Number(v)
} })
const frameCustom = ref(false)
const fps = computed({get: () => frameCustom.value || !frameRates.includes(config.value.video.framerate) ? 'custom' : config.value.video.framerate, set: (value: string) => { frameCustom.value = value === 'custom'; config.value.video.framerate = frameCustom.value ? '48' : value }})
const deinterlaceMode = computed({get: () => config.value.video.deinterlace === 'off' ? 'off' : config.value.video.onlyInterlaced ? 'auto' : 'always', set: (mode: string) => {
  if (mode === 'off') config.value.video.deinterlace = 'off'
  else if (config.value.video.deinterlace === 'off') config.value.video.deinterlace = 'bwdif'
  config.value.video.onlyInterlaced = mode !== 'always'
}})
const trackFormat = computed(() => matchSource.value ? 'copy' : config.value.track.codec)
const trackArgs = computed<AudioOptions>(() => config.value.track)
const audioArgs = computed<AudioOptions>(() => config.value.audio)
const encoderAllowed = computed(() => encodeVideo.value && ['libx264','libx265'].includes(config.value.video.codec))
const hardwareLabels: Record<string, string> = { videotoolbox: 'VideoToolbox', nvenc: 'NVENC', amf: 'AMF', qsv: 'Quick Sync', vaapi: 'VAAPI' }
const hardwareEncoders = ref<string[]>([])
const encoder = computed({
  get: () => config.value.video.hardware === 'none' || hardwareEncoders.value.includes(config.value.video.hardware) ? config.value.video.hardware : '',
  set: value => { config.value.video.hardware = value },
})
onMounted(async () => {
  if (!isTauri()) return
  try { hardwareEncoders.value = await invoke<string[]>('hardware_encoders') }
  catch (cause) { emit('error', String(cause)) }
})
watch(() => config.value.video.format, format => {
  if (format !== 'source' && !(codecs[format] as readonly string[]).includes(config.value.video.codec)) config.value.video.codec = codecs[format][0]
  if (format !== 'source' && !(trackCodecs[format] as readonly string[]).includes(config.value.track.codec)) config.value.track.codec = trackCodecs[format][0]
})
watch(() => config.value.video.codec, () => {
  config.value.video.quality = Math.min(config.value.video.quality, qualityLimit.value)
  if (!['libx264','libx265'].includes(config.value.video.codec)) config.value.video.hardware = 'none'
})
async function browse() {
  try {
    const path = await open({ directory: true, multiple: false, title: 'Choose output folder' })
    if (typeof path === 'string') {
      const separator = /^(?:[A-Za-z]:|\\\\)/.test(path) ? '\\' : '/'
      config.value.paths.destination = path.endsWith(separator) ? path : `${path}${separator}`
    }
  } catch (cause) { emit('error', String(cause)) }
}
</script>
<template>
  <div class="preset-editor">
    <fieldset class="setting-group"><legend>Output location</legend>
      <div class="setting-row"><div class="label-help">Output folder <SettingHelp label="Output folder">Leave blank to choose a folder in Processing options.</SettingHelp></div><div class="setting-inline start"><TemplateField v-model="config.paths.destination" label="Output folder" placeholder="Choose at export" :variables="variables" no-builder/><button type="button" class="cds--btn cds--btn--ghost" :disabled="!isTauri()" @click="browse">Browse…</button></div></div>
      <div class="setting-row"><div class="label-help">Export subfolder <SettingHelp label="Export subfolder">Optional folder inside the output folder for both exports.</SettingHelp></div><TemplateField v-model="config.paths.subfolder" label="Export subfolder" placeholder="Optional" :variables="variables"/></div>
    </fieldset>
    <fieldset class="setting-group" :disabled="!config.videoEnabled"><legend><label class="export-switch"><input v-model="config.videoEnabled" type="checkbox" role="switch" aria-label="Export video"><span></span></label> Video</legend>
      <label class="setting-row"><span>Container</span><select v-model="config.video.format" class="cds--select-input"><option v-for="item in containers" :key="item" :value="item">{{ item === 'source' ? 'Match source' : item.toUpperCase() }}</option></select></label>
      <label class="setting-row"><span>Codec</span><select v-model="config.video.codec" class="cds--select-input" :disabled="!encodeVideo"><option v-for="codec in videoCodecOptions" :key="codec" :value="codec">{{ labels[codec] }}</option></select></label>
      <label class="setting-row"><span>Resolution</span><select v-model="resolution" class="cds--select-input" :disabled="!encodeVideo"><option value="source">Match source</option><option v-for="h in heights" :key="h" :value="String(h)">{{ h }}p</option><option value="custom">Custom</option></select></label>
      <div v-if="encodeVideo && resolution === 'custom'" class="setting-row"><span>Custom resolution</span><div class="setting-inline dimensions"><StepperField v-model="config.video.width" label="width in pixels" :min="2" :max="16384" :step="2"/><span>×</span><StepperField v-model="config.video.height" label="height in pixels" :min="2" :max="16384" :step="2"/></div></div>
      <div v-if="encodeVideo && resolution !== 'source'" class="setting-row"><div class="label-help">Upscaling method <SettingHelp label="Upscaling method"><p>Used only when the recording needs to be enlarged.</p><p><strong>Bicubic:</strong> Balanced sharpness and smoothness.</p><p><strong>Lanczos:</strong> Sharper detail; may halo around edges.</p><p><strong>Spline:</strong> Smooth scaling with defined edges.</p><p><strong>Bilinear:</strong> Fast and softer.</p><p><strong>Nearest neighbor:</strong> Keeps hard pixels.</p></SettingHelp></div><select v-model="config.video.upscale" aria-label="Upscaling method" class="cds--select-input"><option v-for="[value,label] in algorithms" :key="value" :value="value" :disabled="['ewa_lanczos','fsrcnnx'].includes(value)">{{ label }}{{ ['ewa_lanczos','fsrcnnx'].includes(value) ? ' (not integrated)' : '' }}</option></select></div>
      <label class="setting-row"><span>Frame rate</span><select v-model="fps" class="cds--select-input" :disabled="!encodeVideo"><option v-for="rate in frameRates" :key="rate" :value="rate">{{ rate === 'source' ? 'Match source' : rate }}</option><option value="custom">Custom</option></select></label>
      <label v-if="encodeVideo && fps === 'custom'" class="setting-row"><span>Custom frame rate</span><input v-model.trim="config.video.framerate" class="cds--text-input" placeholder="48 or 24000/1001"></label>
      <div class="setting-row"><div class="label-help">Quality (CRF) <SettingHelp label="CRF"><strong>H.264 software encoding</strong><dl class="crf-values"><div><dt>Low</dt><dd>28</dd></div><div><dt>Medium</dt><dd>23</dd></div><div><dt>High</dt><dd>18</dd></div><div><dt>Very high</dt><dd>15</dd></div><div><dt>Virtually perfect</dt><dd>12</dd></div></dl><p>Lower CRF means higher quality and usually larger files.</p></SettingHelp></div><StepperField v-model="quality" label="CRF" :min="0" :max="qualityLimit" :disabled="!encodeVideo"/></div>
      <label class="setting-row"><span>Encoding speed</span><select v-model="config.video.speed" class="cds--select-input" :disabled="!encodeVideo"><option v-for="speed in speeds" :key="speed">{{ speed }}</option></select></label>
      <div class="setting-row"><div class="label-help">Encoder <SettingHelp label="Encoder"><p>Software uses the CPU. Hardware options depend on your operating system and require compatible hardware and FFmpeg support.</p></SettingHelp></div><select v-model="encoder" aria-label="Encoder" class="cds--select-input" :disabled="!encoderAllowed"><option v-if="!encoder" value="" disabled>Choose a supported encoder</option><option value="none">Software</option><option v-for="hardware in hardwareEncoders" :key="hardware" :value="hardware">{{ hardwareLabels[hardware] }}</option></select></div>
      <label v-if="encoderAllowed && encoder === 'vaapi'" class="setting-row"><span>VAAPI device</span><input v-model.trim="config.video.vaapiDevice" class="cds--text-input" placeholder="/dev/dri/renderD128"></label>
      <label class="setting-row"><span>Deinterlace</span><select v-model="deinterlaceMode" class="cds--select-input" :disabled="!encodeVideo"><option value="off">Off</option><option value="auto">Auto-detect</option><option value="always">Always</option></select></label>
      <div v-if="deinterlaceMode !== 'off'" class="setting-row"><div class="label-help">Deinterlace method <SettingHelp label="Deinterlace method"><p><strong>BWDIF:</strong> Motion-adaptive; good for camera footage.</p><p><strong>YADIF:</strong> Fast, general-purpose.</p><p><strong>ESTDIF:</strong> Edge-directed; try it on jagged diagonals.</p></SettingHelp></div><select v-model="config.video.deinterlace" class="cds--select-input" aria-label="Deinterlace method" :disabled="!encodeVideo"><option>bwdif</option><option>yadif</option><option>estdif</option></select></div>
      <fieldset class="setting-group track" :class="{ expanded: config.track.enabled }"><legend><label class="export-switch"><input v-model="config.track.enabled" type="checkbox" role="switch" aria-label="Include audio in video"><span></span></label> Audio track</legend>
        <template v-if="config.track.enabled">
          <label class="setting-row"><span>Audio codec</span><select v-model="config.track.codec" class="cds--select-input" :disabled="matchSource"><option v-if="matchSource && config.track.codec !== 'copy'" :value="config.track.codec">{{ labels[config.track.codec] }}</option><option v-for="codec in trackCodecOptions" :key="codec" :value="codec">{{ labels[codec] }}</option></select></label>
          <AudioSettings :model-value="trackArgs" :format="trackFormat" :disabled="matchSource" />
        </template>
      </fieldset>
      <div class="setting-row"><div class="label-help">Video subfolder <SettingHelp label="Video subfolder">Optional folder just for the video export.</SettingHelp></div><TemplateField v-model="config.paths.videoFolder" label="Video subfolder" placeholder="Optional" :variables="variables" :disabled="!config.videoEnabled"/></div>
      <div class="setting-row"><span>Video filename</span><TemplateField v-model="config.paths.videoName" label="Video filename" placeholder="$SOURCE_NAME" :variables="variables" :extension="videoExtension" :disabled="!config.videoEnabled"/></div>
    </fieldset>
    <fieldset class="setting-group" :disabled="!config.audioEnabled"><legend><label class="export-switch"><input v-model="config.audioEnabled" type="checkbox" role="switch" aria-label="Export audio"><span></span></label> Separate audio file</legend>
      <div class="setting-row"><span>Format</span><div><select v-model="config.audio.format" aria-label="Separate audio format" class="cds--select-input"><option v-for="format in audioFormats" :key="format" :value="format">{{ labels[format] ?? format.toUpperCase() }}</option></select><small v-if="config.audio.format === 'source'">Keeps the original audio stream and picks a compatible file format.</small></div></div>
      <AudioSettings :model-value="audioArgs" :format="config.audio.format" :disabled="!config.audioEnabled" />
      <div class="setting-row"><div class="label-help">Audio subfolder <SettingHelp label="Audio subfolder">Optional folder just for the separate audio export.</SettingHelp></div><TemplateField v-model="config.paths.audioFolder" label="Audio subfolder" placeholder="Optional" :variables="variables" :disabled="!config.audioEnabled"/></div>
      <div class="setting-row"><span>Audio filename</span><TemplateField v-model="config.paths.audioName" label="Audio filename" :placeholder="config.paths.videoName || '$SOURCE_NAME'" :variables="variables" :extension="audioExtension" :disabled="!config.audioEnabled"/></div>
    </fieldset>
  </div>
</template>
<style scoped>
.preset-editor{min-width:0}.crf-values{margin-block:.375rem}.crf-values>div{display:flex;justify-content:space-between;gap:.75rem}.crf-values dd{margin:0;font-variant-numeric:tabular-nums}.setting-group{margin-block-start:.75rem;min-width:0}.preset-editor>.setting-group+.setting-group{margin-block-start:1.25rem}.setting-group legend{display:flex;align-items:center;gap:.5rem;font-weight:600}.setting-group:disabled > legend,.setting-group:disabled > .setting-row,:deep(.setting-row:has(:is(input,select):disabled)){color:var(--cds-text-disabled)}.setting-group:disabled .track{color:var(--cds-text-disabled)}.track{margin-block:.75rem;padding-inline-start:.75rem;border-inline-start:1px solid transparent}.track.expanded{border-inline-start-color:var(--cds-border-subtle)}.setting-inline,.label-help{display:flex;align-items:center;gap:.375rem}.label-help{gap:.25rem}.start{align-items:start}.start>div,.dimensions>div{flex:1;min-width:0}.export-switch{position:relative;display:inline-flex;align-items:center;min-height:1.5rem;width:2rem;cursor:pointer}.export-switch input{position:absolute;inset:0;width:100%;margin:0;opacity:0;cursor:pointer}.export-switch span{width:2rem;height:1rem;padding:.125rem;border-radius:1rem;background:var(--cds-toggle-off);pointer-events:none}.export-switch span::after{content:'';display:block;width:.75rem;height:.75rem;border-radius:50%;background:var(--cds-icon-on-color)}.export-switch input:checked+span{background:var(--cds-support-success)}.export-switch input:checked+span::after{transform:translateX(1rem)}.export-switch input:focus-visible+span{outline:2px solid var(--cds-focus);outline-offset:2px}.export-switch input:disabled+span{opacity:.45}
</style>
