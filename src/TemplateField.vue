<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue'
import { expandTemplate, groups } from './template-variables'
const model = defineModel<string>({ required: true })
const props = defineProps<{ label: string; placeholder?: string; disabled?: boolean; variables: Record<string, string>; extension?: string }>()
const input = ref<HTMLInputElement>()
const open = ref(false)
const example = computed(() => {
  const raw = model.value.trim() || (props.placeholder?.startsWith('$') ? props.placeholder : '')
  const sample = expandTemplate(raw, props.variables)
  return sample && props.extension ? `${sample}.${props.extension}` : sample
})
watch(() => props.disabled, disabled => { if (disabled) open.value = false })
function blur(event: FocusEvent) {
  if (!(event.currentTarget as HTMLElement).contains(event.relatedTarget as Node | null)) open.value = false
}
async function insert(key: string) {
  const field = input.value
  if (!field) return
  const token = `$${key}`
  const offset = field.selectionStart ?? model.value.length
  const end = field.selectionEnd ?? offset
  model.value = model.value.slice(0, offset) + token + model.value.slice(end)
  await nextTick()
  field.focus()
  field.setSelectionRange(offset + token.length, offset + token.length)
}
function close() {
  if (!open.value) return
  input.value?.focus()
  open.value = false
}
</script>
<template>
  <div class="template-field" @focusout="blur" @keydown.esc.stop="close">
    <input ref="input" v-model="model" class="cds--text-input" :aria-label="label" :placeholder="placeholder" :disabled="disabled" @focus="open = true" @input="open = true">
    <div v-if="open && !disabled" class="builder" role="group" aria-label="Template builder">
      <div class="variable-groups">
        <div v-for="(entries, name) in groups" :key="name"><strong>{{ name }}</strong>
          <div class="chips"><button v-for="(title, token) in entries" :key="token" type="button" class="cds--btn cds--btn--tertiary" :title="`$${token}`" :aria-label="`Insert ${title} from ${name}`" @pointerdown.prevent @click="insert(String(token))">+ {{ title }}</button></div>
        </div>
      </div>
      <small>Example</small><output class="example" aria-live="polite">{{ example || 'Not set' }}</output>
    </div>
    <small v-else-if="example && !disabled" class="example footnote">{{ example }}</small>
  </div>
</template>
<style scoped>
.template-field{min-width:0}.builder{padding:.5rem .625rem;background:var(--cds-layer-01)}.variable-groups{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,13rem),1fr));gap:.5rem;margin-bottom:.5rem}.chips{display:flex;flex-wrap:wrap;gap:.125rem .25rem}.chips button{padding-inline:.625rem}.example,.builder>small{font-size:.75rem;line-height:1.35}.example{display:block;overflow-wrap:anywhere;color:var(--cds-text-secondary)}.footnote{padding:.25rem .625rem 0}
</style>
