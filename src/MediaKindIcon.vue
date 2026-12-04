<script setup lang="ts">
defineProps<{ kind: 'video' | 'audio' }>()
</script>

<template>
  <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor">
    <path v-if="kind === 'video'" d="M10.5 6.5l4-2v7l-4-2M1.5 4.5h9v7h-9z" />
    <path v-else d="M1.5 8h2l2-4 3 8 2-6 1 2h3" />
  </svg>
</template>
