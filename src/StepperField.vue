<script setup lang="ts">
import { ref } from 'vue'
const model = defineModel<number | null>({ required: true })
defineProps<{ label: string; min: number; max: number; step?: number; disabled?: boolean }>()
const input = ref<HTMLInputElement>()
function update() { if (input.value) model.value = Number.isFinite(input.value.valueAsNumber) ? input.value.valueAsNumber : null }
function adjust(up: boolean) { if (!input.value) return; if (up) input.value.stepUp(); else input.value.stepDown(); update() }
</script>
<template>
  <div class="stepper-field">
    <input ref="input" class="cds--text-input" :aria-label="label" :value="model ?? ''" type="number" :min="min" :max="max" :step="step ?? 1" :disabled="disabled" @input="update">
    <div class="stepper-buttons"><button type="button" :disabled="disabled" :aria-label="`Increase ${label}`" @click="adjust(true)"></button><button type="button" :disabled="disabled" :aria-label="`Decrease ${label}`" @click="adjust(false)"></button></div>
  </div>
</template>
<style scoped>
.stepper-field{position:relative;min-width:0}.stepper-field input{appearance:textfield;width:100%;padding-inline: .625rem 2rem}.stepper-field input::-webkit-inner-spin-button,.stepper-field input::-webkit-outer-spin-button{appearance:none;margin:0}.stepper-buttons{position:absolute;inset-block:0;inset-inline-end:0;display:grid;grid-template-rows:repeat(2,1fr)}.stepper-buttons button{display:grid;place-items:center;width:2rem;padding:0;border:0;background:transparent;cursor:pointer}.stepper-buttons button::after{content:'';width:.625rem;height:.375rem;background:var(--field-chevron) center/contain no-repeat}.stepper-buttons button:first-child::after{align-self:end;margin-block-end:1.5px;transform:translateY(-1px) rotate(180deg)}.stepper-buttons button:last-child::after{align-self:start;margin-block-start:1.5px;transform:translateY(-1px)}.stepper-buttons button:hover:not(:disabled)::after{background-color:var(--cds-field-hover-01);box-shadow:0 0 0 2px var(--cds-field-hover-01)}.stepper-buttons button:disabled{opacity:.45;cursor:not-allowed}
</style>
