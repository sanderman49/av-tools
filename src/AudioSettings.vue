<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import NumericChoice from './NumericChoice.vue'
import type { AudioOptions } from './encoding-config'
const model = defineModel<AudioOptions>({ required: true })
const props = defineProps<{ format: string; disabled: boolean }>()
const bitrates = [64, 96, 128, 160, 192, 256, 320]
const sampleRates = [22050, 44100, 48000, 96000, 192000]
const customLayout = ref(false)
const layout = computed(() => customLayout.value || !['source', 'mono', 'stereo'].includes(model.value.channels) ? 'custom' : model.value.channels)
const copy = computed(() => ['source', 'copy'].includes(props.format))
const lossy = computed(() => ['aac', 'mp3', 'm4a', 'ogg', 'opus'].includes(props.format))
const lossless = computed(() => ['wav', 'aiff', 'flac', 'pcm'].includes(props.format))
watch(() => props.format, format => { if (format === 'flac' && model.value.bitDepth === 32) model.value.bitDepth = 24 })
function chooseLayout(event: Event) {
  const choice = (event.target as HTMLSelectElement).value
  customLayout.value = choice === 'custom'
  if (choice !== 'custom') model.value.channels = choice
}
</script>
<template>
  <NumericChoice v-if="lossy || copy" v-model="model.bitrate" label="Bitrate" units="kbps" :choices="bitrates" :disabled="disabled || copy" />
  <label v-if="lossless || copy" class="setting-row"><span>Bit depth</span><select v-model="model.bitDepth" class="cds--select-input" :disabled="disabled || copy"><option :value="0">Match source</option><option :value="16">16-bit</option><option :value="24">24-bit</option><option :value="32" :disabled="format === 'flac'">32-bit</option></select></label>
  <NumericChoice v-model="model.sampleRate" label="Sample rate" units="Hz" :choices="sampleRates" source :disabled="disabled || copy" />
  <label class="setting-row"><span>Channels</span><select class="cds--select-input" :value="layout" :disabled="disabled || copy" @change="chooseLayout"><option value="source">Match source</option><option value="mono">Mono</option><option value="stereo">Stereo</option><option value="custom">Custom</option></select></label>
  <label v-if="layout === 'custom' && !disabled && !copy" class="setting-row"><span>Custom channel layout</span><input v-model.trim="model.channels" class="cds--text-input" placeholder="e.g. 5.1"></label>
</template>
