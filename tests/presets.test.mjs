import assert from 'node:assert/strict'
import test from 'node:test'
import { builtinPresets, defaultExportSettings, parsePresets } from '../src/export-settings.ts'

const sample = {
  id: 'podcast', name: 'Podcast',
  settings: { ...defaultExportSettings(), format: 'wav', channels: 1, bitDepth: 24 },
}

test('retains the active custom preset and its settings', () => {
  const store = { active: sample.id, custom: [sample] }
  assert.deepEqual(parsePresets(JSON.stringify(store)), store)
})

test('ignores invalid presets, duplicate IDs and attempts to replace built-ins', () => {
  const custom = [
    sample,
    { ...sample, name: 'Duplicate' },
    { ...sample, id: builtinPresets[0].id },
    { ...sample, id: 'broken', settings: { ...sample.settings, codec: '__proto__' } },
  ]
  assert.deepEqual(parsePresets(JSON.stringify({ active: 'broken', custom })), {
    active: 'mp4', custom: [sample],
  })
})
