<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue'
import { expandTemplate, groups } from './template-variables'
import SettingHelp from './SettingHelp.vue'
const model = defineModel<string>({ required: true })
const props = defineProps<{ label: string; placeholder?: string; disabled?: boolean; variables: Record<string, string>; extension?: string; noBuilder?: boolean }>()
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
    <input ref="input" v-model="model" class="cds--text-input" :aria-label="label" :placeholder="placeholder" :disabled="disabled" @focus="open = !noBuilder" @input="open = !noBuilder">
    <div v-if="open && !disabled" class="builder" role="group" aria-label="Template builder">
      <div class="builder-example">
        <SettingHelp label="Template builder"><p>Choose a variable to insert it at the cursor, or type it directly. The example shows what the template produces.</p></SettingHelp>
        <small>Example:</small><output class="example" aria-live="polite">{{ example || 'Not set' }}</output>
      </div>
      <div class="variable-groups">
        <div v-for="(entries, name) in groups" :key="name" class="variable-group"><strong>{{ name }}</strong>
          <div class="chips"><button v-for="(title, token) in entries" :key="token" type="button" class="cds--btn cds--btn--tertiary" :title="`$${token}`" :aria-label="`Insert ${title} from ${name}`" @pointerdown.prevent @click="insert(String(token))"><svg aria-hidden="true" width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor"><path d="M2 6h8M6 2v8" /></svg>{{ title }}</button></div>
        </div>
      </div>
    </div>
    <small v-else-if="example && !disabled" class="example footnote">{{ example }}</small>
  </div>
</template>
<style scoped>
.template-field{min-width:0}.builder{display:grid;gap:.5rem;padding:.25rem .625rem .5rem;background:var(--cds-layer-01)}.builder-example{display:flex;align-items:center;gap:.375rem}.builder-example .example{min-width:0}.variable-group{padding:.375rem .5rem .5rem;background:var(--cds-layer-02)}.variable-groups{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,13rem),1fr));gap:.5rem}.variable-group strong{display:block;margin-block-end:.375rem;font-size:.875rem;line-height:1.25}.chips{display:flex;flex-wrap:wrap;gap:.25rem}.chips button{align-items:center;gap:.25rem;min-block-size:1.75rem;padding:.125rem .625rem}.chips svg{flex:none}.builder-example small{font-size:.75rem}.example{display:block;font-size:.8125rem;line-height:1.35;overflow-wrap:anywhere;color:var(--cds-text-secondary)}.footnote{padding:.25rem .625rem 0}
</style>
