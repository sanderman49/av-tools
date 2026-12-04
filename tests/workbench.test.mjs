import assert from 'node:assert/strict'
import test from 'node:test'
import { defaultEncodingConfig } from '../src/encoding-config.ts'
import { hasUnsavedDrafts, readPresets } from '../src/encoding-presets.ts'
import { defaultExportSettings } from '../src/export-settings.ts'
import { expandTemplate, localTimestamp } from '../src/template-variables.ts'

test('migrates audio-only custom presets without changing the active id', () => {
  const previous = JSON.stringify({ active: 'voice', custom: [{ id: 'voice', name: 'Voice', settings: { ...defaultExportSettings(), format: 'wav', channels: 1, bitDepth: 24 } }] })
  const loaded = readPresets(null, previous)
  assert.equal(loaded.active, 'voice')
  assert.equal(loaded.custom[0].settings.videoEnabled, false)
  assert.deepEqual(loaded.custom[0].settings.audio, { format: 'wav', bitrate: 192, sampleRate: 48000, channels: 'mono', bitDepth: 24 })
})

test('round trips dual-output presets and rejects incompatible codecs', () => {
  const config = defaultEncodingConfig()
  config.audioEnabled = true
  config.paths.videoFolder = 'Video'
  const text = JSON.stringify({ active: 'dual', custom: [{ id: 'dual', name: 'Dual', settings: config }] })
  assert.deepEqual(readPresets(text, null).custom[0].settings, config)
  config.video.format = 'webm'
  assert.equal(readPresets(JSON.stringify({ active: 'dual', custom: [{ id: 'dual', name: 'Dual', settings: config }] }), null).active, 'mp4')
})

test('warns when leaving with existing or new preset edits, not untouched drafts', () => {
  const saved = { id: 'sunday', name: 'Sunday', settings: defaultEncodingConfig() }
  const draft = structuredClone(saved)
  const blank = { id: null, name: '', settings: defaultEncodingConfig() }
  assert.equal(hasUnsavedDrafts([draft, blank], [saved]), false)
  draft.settings.paths.videoName = '$SOURCE_NAME'
  assert.equal(hasUnsavedDrafts([draft, blank], [saved]), true)
  draft.settings.paths.videoName = saved.settings.paths.videoName
  draft.name = ' Sunday '
  assert.equal(hasUnsavedDrafts([draft, blank], [saved]), false)
  blank.name = 'New preset'
  assert.equal(hasUnsavedDrafts([saved, blank], [saved]), true)
})

test('template preview expands adjacent variables and uses one platform separator', () => {
  assert.equal(expandTemplate('$SOURCE_PATH//Sermons/$SOURCE_NAME_$DATE', { SOURCE_PATH: '/Documents/', SOURCE_NAME: 'Sunday', DATE: '2026-12-06' }), '/Documents/Sermons/Sunday_2026-12-06')
  assert.equal(expandTemplate('$SOURCE_PATH\\Exports', { SOURCE_PATH: 'C:\\Media\\' }), 'C:\\Media\\Exports')
  assert.equal(expandTemplate('$SOURCE_FULL_NAME.mp4', { SOURCE_FULL_NAME: 'Recording.mov' }), 'Recording.mov.mp4')
  assert.equal(localTimestamp(new Date(2026, 11, 6, 10, 30)), '2026-12-06_10-30-00')
})
