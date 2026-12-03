<script setup lang="ts">
import { computed, ref } from 'vue'
const value = defineModel<number>({ required: true })
const props = defineProps<{ label: string; choices: readonly number[]; units: string; source?: boolean; disabled?: boolean }>()
const editing = ref(false)
const selected = computed(() => editing.value || (value.value !== 0 && !props.choices.includes(value.value)) ? 'custom' : String(value.value))
function select(event: Event) {
  const choice = (event.target as HTMLSelectElement).value
  editing.value = choice === 'custom'
  if (choice !== 'custom') value.value = Number(choice)
}
</script>
<template>
  <label class="setting-row"><span>{{ label }}</span><select class="cds--select-input" :value="selected" :disabled="disabled" @change="select">
    <option v-if="source" value="0">Match source</option><option v-for="choice in choices" :key="choice" :value="choice">{{ choice.toLocaleString() }} {{ units }}</option><option value="custom">Custom</option>
  </select></label>
  <label v-if="selected === 'custom' && !disabled" class="setting-row"><span>Custom {{ label.toLowerCase() }} ({{ units }})</span><input class="cds--text-input" inputmode="numeric" pattern="[0-9]+" :value="value || ''" @input="value = Number(($event.target as HTMLInputElement).value)"></label>
</template>
