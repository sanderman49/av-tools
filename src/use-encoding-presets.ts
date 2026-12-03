import { computed, ref } from 'vue'
import { defaultEncodingConfig, type EncodingConfig } from './encoding-config'
import { builtinPresets, readPresets, type PresetStore } from './encoding-presets'

const key = 'sermon-tools.encoding-presets.v2'
const previousKey = 'sermon-tools.encoding-presets.v1'
export function cloneSettings(config: EncodingConfig): EncodingConfig {
  return { videoEnabled: config.videoEnabled, audioEnabled: config.audioEnabled,
    video: { ...config.video }, audio: { ...config.audio }, track: { ...config.track }, paths: { ...config.paths } }
}

export function useEncodingPresets() {
  const error = ref('')
  const store = ref<PresetStore>({ active: 'mp4', custom: [] })
  try {
    store.value = readPresets(localStorage.getItem(key), localStorage.getItem(previousKey))
  } catch {
    error.value = 'Could not load saved presets. Built-in presets are still available.'
  }
  const presets = computed(() => [...builtinPresets, ...store.value.custom])
  const active = computed(() => presets.value.find(({ id }) => id === store.value.active) ?? builtinPresets[0])

  function persist(next: PresetStore) {
    try {
      localStorage.setItem(key, JSON.stringify(next))
      store.value = next
      error.value = ''
      return true
    } catch {
      error.value = 'Could not write presets to this device.'
      return false
    }
  }

  function apply(id: string) {
    if (presets.value.some(preset => preset.id === id) && !persist({ ...store.value, active: id })) store.value.active = id
  }

  function save(id: string | null, name: string, config: EncodingConfig) {
    const label = name.trim()
    if (!label || presets.value.some(item => item.id !== id && item.name.toLowerCase() === label.toLowerCase())) {
      error.value = 'Enter a unique preset name.'
      return null
    }
    const existing = store.value.custom.find(item => item.id === id)
    const preset = { id: existing?.id ?? crypto.randomUUID(), name: label, settings: cloneSettings(config) }
    const custom = existing ? store.value.custom.map(item => item.id === preset.id ? preset : item) : [...store.value.custom, preset]
    const next = { active: preset.id, custom }
    if (readPresets(JSON.stringify(next), null).active !== preset.id) {
      error.value = 'Complete the export settings before saving the preset.'
      return null
    }
    return persist(next) ? preset : null
  }

  function remove(id: string) {
    return persist({ active: store.value.active === id ? 'mp4' : store.value.active, custom: store.value.custom.filter(item => item.id !== id) })
  }

  return { active, presets, error, apply, save, remove, newSettings: defaultEncodingConfig }
}
