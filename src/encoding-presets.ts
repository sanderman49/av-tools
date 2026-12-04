import { audioFormats, codecs, containers, defaultEncodingConfig, trackCodecs, type Container, type EncodingConfig } from './encoding-config.ts'
import { parsePresets } from './export-settings.ts'

export type Preset = { id: string; name: string; settings: EncodingConfig }
export type PresetDraft = Pick<Preset, 'name' | 'settings'> & { id: string | null }

export function hasUnsavedDrafts(drafts: Iterable<PresetDraft>, presets: readonly Preset[]) {
  const settingsKey = (value: EncodingConfig) => JSON.stringify([value.videoEnabled, value.audioEnabled, value.video, value.audio, value.track, value.paths])
  for (const draft of drafts) {
    const saved = presets.find(preset => preset.id === draft.id)
    if (draft.name.trim() !== (saved?.name ?? '') || settingsKey(draft.settings) !== settingsKey(saved?.settings ?? defaultEncodingConfig())) return true
  }
  return false
}
export type PresetStore = { active: string; custom: Preset[] }
export const builtinPresets: Preset[] = [
  { id: 'mp4', name: 'MP4 · Source resolution', settings: defaultEncodingConfig() },
  ...[720, 1080, 1440, 2160].map(height => {
    const settings = defaultEncodingConfig()
    Object.assign(settings.video, { height, quality: 18, speed: 'slow', deinterlace: 'bwdif' })
    return { id: `mp4-${height}`, name: height === 2160 ? 'MP4 · 4K' : `MP4 · ${height}p`, settings }
  }),
  { id: 'video-and-audio', name: 'Video + podcast', settings: {
    ...defaultEncodingConfig(), audioEnabled: true,
    paths: { ...defaultEncodingConfig().paths, videoFolder: 'Video', audioFolder: 'Podcast' },
  } },
  { id: 'source-copy', name: 'Archive copy', settings: {
    ...defaultEncodingConfig(), video: { ...defaultEncodingConfig().video, format: 'source' },
  } },
]

function object(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
}

function matchesShape(value: unknown, sample: unknown): boolean {
  if (object(sample)) return object(value) && Object.keys(sample).every(key => matchesShape(value[key], sample[key]))
  if (sample === null) return value === null || (typeof value === 'number' && Number.isInteger(value))
  if (typeof sample === 'number') return typeof value === 'number' && Number.isInteger(value)
  return typeof value === typeof sample
}

function validSettings(value: unknown): value is EncodingConfig {
  if (!matchesShape(value, defaultEncodingConfig())) return false
  const settings = value as EncodingConfig
  const format = settings.video.format
  if (!containers.includes(format) || !audioFormats.includes(settings.audio.format)) return false
  if (format !== 'source' && !(codecs[format] as readonly string[]).includes(settings.video.codec)) return false
  return settings.videoEnabled || settings.audioEnabled
}

export function readPresets(text: string | null, previous: string | null): PresetStore {
  if (text === null) {
    const older = parsePresets(previous)
    return { active: older.active, custom: older.custom.map(preset => {
      const old = preset.settings
      const next = defaultEncodingConfig()
      if ((audioFormats as readonly string[]).includes(old.format)) {
        next.audioEnabled = true
        next.videoEnabled = false
        Object.assign(next.audio, { format: old.format, bitrate: old.bitrate, sampleRate: old.sampleRate, channels: old.channels === 1 ? 'mono' : 'stereo', bitDepth: old.bitDepth })
      } else {
        const format = old.codec === 'copy' ? 'source' : old.format as Container
        Object.assign(next.video, {
          format, codec: old.codec === 'copy' ? 'libx264' : old.codec, quality: old.quality, speed: old.speed, height: old.height,
          width: old.width, framerate: old.framerate, deinterlace: old.deinterlace, onlyInterlaced: old.onlyInterlaced,
          hardware: old.hardware, vaapiDevice: old.vaapiDevice,
        })
        next.track.codec = trackCodecs[format][0]
      }
      return { id: preset.id, name: preset.name, settings: next }
    }) }
  }
  const value: unknown = JSON.parse(text)
  const ids = new Set(builtinPresets.map(preset => preset.id))
  const custom: Preset[] = []
  if (object(value) && Array.isArray(value.custom)) {
    for (const item of value.custom) {
      if (!object(item) || typeof item.id !== 'string' || ids.has(item.id) || !item.id || typeof item.name !== 'string' || !item.name.trim() || !validSettings(item.settings)) continue
      ids.add(item.id)
      custom.push({ id: item.id, name: item.name, settings: item.settings })
    }
  }
  return { active: object(value) && typeof value.active === 'string' && ids.has(value.active) ? value.active : 'mp4', custom }
}
