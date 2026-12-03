export const groups = {
  'Source recording': { SOURCE_PATH: 'Folder', SOURCE_NAME: 'Name', SOURCE_FULL_NAME: 'Name with extension', SOURCE_EXTENSION: 'Extension', SOURCE_RESOLUTION: 'Resolution', SOURCE_FRAMERATE: 'Frame rate', SOURCE_VIDEO_CODEC: 'Video codec', SOURCE_AUDIO_CODEC: 'Audio codec', SOURCE_DURATION: 'Duration', SOURCE_SCAN: 'Scan type' },
  'Export date and time': { DATE: 'Date', TIME: 'Time', DATETIME: 'Date and time', YEAR: 'Year', MONTH: 'Month', DAY: 'Day' },
  'Video output': { CONTAINER: 'Container', CODEC: 'Codec', RESOLUTION: 'Resolution', WIDTH: 'Width', HEIGHT: 'Height', FRAMERATE: 'Frame rate', CRF: 'CRF', PRESET: 'Encoding speed', ENCODER: 'Encoder', UPSCALER: 'Upscaling method', DEINTERLACE: 'Deinterlace method', DI: 'Deinterlace tag' },
  'Audio track in video': { VIDEO_AUDIO_CODEC: 'Codec', VIDEO_AUDIO_BITRATE: 'Bitrate', VIDEO_AUDIO_SAMPLE_RATE: 'Sample rate', VIDEO_AUDIO_CHANNELS: 'Channels', VIDEO_AUDIO_BIT_DEPTH: 'Bit depth' },
  'Separate audio file': { AUDIO_FORMAT: 'Format', AUDIO_BITRATE: 'Bitrate', AUDIO_SAMPLE_RATE: 'Sample rate', AUDIO_CHANNELS: 'Channels', AUDIO_BIT_DEPTH: 'Bit depth' },
  Preset: { PRESET_NAME: 'Preset name' },
} as const
const names = Object.values(groups).flatMap(group => Object.keys(group)).filter(name => name !== 'SOURCE_PATH').sort((a, b) => b.length - a.length)

export function expandTemplate(text: string, variables: Record<string, string>) {
  const separator = variables.SOURCE_PATH?.endsWith('\\') ? '[/\\\\]+' : '/+'
  const pattern = new RegExp(`\\$(SOURCE_PATH|(?:${names.join('|')})(?![A-Z0-9]))(${separator})?`, 'g')
  return text.replace(pattern, (_token: string, name: string, slashes = '') => (variables[name] ?? '') + (name === 'SOURCE_PATH' ? '' : slashes))
}

export function localTimestamp(date = new Date()) {
  const pad = (n: number) => String(n).padStart(2, '0')
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}_${pad(date.getHours())}-${pad(date.getMinutes())}-${pad(date.getSeconds())}`
}

export function sampleVariables(name: string, timestamp: string): Record<string, string> {
  return {
    SOURCE_PATH: '/Users/alex/Documents/', SOURCE_NAME: 'Sunday recording', SOURCE_FULL_NAME: 'Sunday recording.mov', SOURCE_EXTENSION: 'mov',
    SOURCE_RESOLUTION: '1920x1080', SOURCE_FRAMERATE: '29.97', SOURCE_VIDEO_CODEC: 'h264', SOURCE_AUDIO_CODEC: 'aac', SOURCE_DURATION: '42m18s', SOURCE_SCAN: 'progressive',
    DATE: timestamp.slice(0, 10), TIME: timestamp.slice(11), DATETIME: timestamp, YEAR: timestamp.slice(0, 4), MONTH: timestamp.slice(5, 7), DAY: timestamp.slice(8, 10), PRESET_NAME: name,
    CONTAINER: 'mp4', CODEC: 'h264', RESOLUTION: '1920x1080', WIDTH: '1920', HEIGHT: '1080', FRAMERATE: '29.97', CRF: '23', PRESET: 'medium', ENCODER: 'software',
    VIDEO_AUDIO_CODEC: 'aac', VIDEO_AUDIO_BITRATE: '192k', VIDEO_AUDIO_SAMPLE_RATE: '48000', VIDEO_AUDIO_CHANNELS: '2',
    AUDIO_FORMAT: 'mp3', AUDIO_BITRATE: '192k', AUDIO_SAMPLE_RATE: '48000', AUDIO_CHANNELS: 'stereo',
  }
}
