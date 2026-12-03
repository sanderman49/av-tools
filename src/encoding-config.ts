export const containers = ['source', 'mp4', 'mkv', 'mov', 'webm'] as const
export const codecs = {
  mp4: ['libx264', 'libx265', 'libvp9', 'libsvtav1'],
  mkv: ['libx264', 'libx265', 'libvp9', 'libsvtav1'],
  mov: ['libx264', 'libx265'],
  webm: ['libvp9', 'libsvtav1'],
} as const
export const audioFormats = ['source', 'mp3', 'wav', 'flac', 'm4a', 'ogg', 'opus', 'aiff'] as const
export const trackCodecs = {
  source: ['copy'], mp4: ['aac', 'copy'], mkv: ['aac', 'opus', 'flac', 'pcm', 'copy'],
  mov: ['aac', 'pcm', 'copy'], webm: ['opus', 'copy'],
} as const
export type Container = typeof containers[number]
export type VideoCodec = typeof codecs[Exclude<Container, 'source'>][number]
export type AudioFormat = typeof audioFormats[number]
export type TrackCodec = typeof trackCodecs[Container][number]

export type AudioOptions = { bitrate: number; sampleRate: number; channels: string; bitDepth: number }
export type EncodingConfig = {
  videoEnabled: boolean
  video: {
    format: Container; codec: VideoCodec; quality: number; speed: string; height: number | null; width: number | null
    framerate: string; deinterlace: string; onlyInterlaced: boolean; hardware: string; vaapiDevice: string; upscale: string
  }
  audioEnabled: boolean
  audio: AudioOptions & { format: AudioFormat }
  track: AudioOptions & { enabled: boolean; codec: TrackCodec }
  paths: { destination: string; subfolder: string; videoFolder: string; audioFolder: string; videoName: string; audioName: string }
}

export function defaultEncodingConfig(): EncodingConfig {
  return {
    videoEnabled: true,
    video: { format: 'mp4', codec: 'libx264', quality: 23, speed: 'medium', height: null, width: null,
      framerate: 'source', deinterlace: 'off', onlyInterlaced: true, hardware: 'none', vaapiDevice: '/dev/dri/renderD128', upscale: 'bicubic' },
    audioEnabled: false,
    audio: { format: 'mp3', bitrate: 192, sampleRate: 48000, channels: 'stereo', bitDepth: 0 },
    track: { enabled: true, codec: 'aac', bitrate: 192, sampleRate: 0, channels: 'source', bitDepth: 0 },
    paths: { destination: '', subfolder: '', videoFolder: '', audioFolder: '', videoName: '', audioName: '' },
  }
}
