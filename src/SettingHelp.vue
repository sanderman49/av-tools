<script setup lang="ts">
defineProps<{ label: string }>()
</script>
<template>
  <details class="help"><summary :aria-label="`${label} guide`"><span aria-hidden="true">i</span></summary><div class="popover"><slot /></div></details>
</template>
<style scoped>
.help{position:relative;flex:none}.help summary{display:grid;align-items:center;width:1.5rem;height:1.5rem;list-style:none;cursor:pointer;color:var(--cds-link-primary)}.help summary::-webkit-details-marker{display:none}.help summary span{display:grid;place-items:center;width:.875rem;height:.875rem;border:1px solid var(--cds-border-strong);border-radius:50%;font-size:.625rem;line-height:1}.popover{position:absolute;inset-block-start:calc(100% + .25rem);inset-inline-start:-1.5rem;z-index:2;width:min(15rem,70vw);padding:.625rem;font-size:.875rem;line-height:1.35;background:var(--cds-layer-02);border:1px solid var(--cds-border-subtle);box-shadow:0 .25rem 1rem #0006}.popover :deep(p){font-size:inherit;line-height:inherit}.popover :deep(p + p){margin-block-start:.375rem}
</style>
