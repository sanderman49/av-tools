export const videoFormats = {
  libx264: ['mp4', 'mkv', 'mov'],
  libx265: ['mp4', 'mkv', 'mov'],
  libvp9: ['webm', 'mkv'],
  libsvtav1: ['mkv', 'mp4'],
  copy: ['mp4', 'mkv', 'mov', 'webm'],
} as const

export const audioFormats = ['mp3', 'wav', 'flac', 'm4a', 'ogg', 'opus', 'aiff'] as const
export const frameRates = ['source', '23.976', '24', '25', '29.97', '30', '50', '59.94', '60']
export const speeds = ['ultrafast', 'superfast', 'veryfast', 'faster', 'fast', 'medium', 'slow', 'slower', 'veryslow']
export const sampleRates = [22050, 44100, 48000, 96000, 192000]

export type VideoCodec = keyof typeof videoFormats
export type ExportSettings = {
  format: typeof videoFormats[VideoCodec][number] | typeof audioFormats[number]
  codec: VideoCodec
  quality: number
  speed: string
  height: number | null | ''
  width: number | null | ''
  framerate: string
  deinterlace: string
  onlyInterlaced: boolean
  hardware: string
  vaapiDevice: string
  sampleRate: number
  channels: number
  bitDepth: number
  bitrate: number
}

export function defaultExportSettings(): ExportSettings {
  return {
    format: 'mp4', codec: 'libx264', quality: 23, speed: 'medium', height: null, width: null,
    framerate: 'source', deinterlace: 'off', onlyInterlaced: true, hardware: 'none',
    vaapiDevice: '/dev/dri/renderD128', sampleRate: 48000, channels: 2, bitDepth: 16, bitrate: 192,
  }
}

export type Preset = { id: string; name: string; settings: ExportSettings }
export type PresetStore = { active: string; custom: Preset[] }
export const builtinPresets: Preset[] = [
  { id: 'mp4', name: 'MP4 · Match source', settings: defaultExportSettings() },
  ...[720, 1080, 1440, 2160].map((height) => ({
    id: `mp4-${height}`, name: height === 2160 ? 'MP4 · 4K' : `MP4 · ${height}p`,
    settings: { ...defaultExportSettings(), height, quality: 18, speed: 'slow', deinterlace: 'bwdif' },
  })),
]

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
}

function isSettings(value: unknown): value is ExportSettings {
  if (!isRecord(value)) return false
  const codec = value.codec
  if (typeof codec !== 'string' || !Object.hasOwn(videoFormats, codec)) return false
  const formats: readonly string[] = videoFormats[codec as VideoCodec]
  if (!formats.some((format) => format === value.format) && !audioFormats.some((format) => format === value.format)) return false
  return Object.entries(defaultExportSettings()).every(([key, fallback]) => {
    const field = value[key]
    if (fallback === null) return field === null || (typeof field === 'number' && Number.isInteger(field))
    if (typeof fallback === 'number') return typeof field === 'number' && Number.isInteger(field)
    return typeof field === typeof fallback
  })
}

export function parsePresets(text: string | null): PresetStore {
  const value: unknown = text === null ? null : JSON.parse(text)
  const used = new Set(builtinPresets.map((preset) => preset.id))
  const custom: Preset[] = []
  if (isRecord(value) && Array.isArray(value.custom)) {
    for (const item of value.custom) {
      if (!isRecord(item) || typeof item.id !== 'string' || !item.id || used.has(item.id)
        || typeof item.name !== 'string' || !item.name.trim() || !isSettings(item.settings)) continue
      custom.push({ id: item.id, name: item.name, settings: item.settings })
      used.add(item.id)
    }
  }
  const active = isRecord(value) && typeof value.active === 'string' && used.has(value.active) ? value.active : 'mp4'
  return { custom, active }
}
