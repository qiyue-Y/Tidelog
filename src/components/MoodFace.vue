<script setup lang="ts">
defineProps<{ level: number }>();
</script>

<template>
  <!-- Tabler Icons (MIT), see src/assets/icons/tabler-icons-LICENSE.txt -->
  <svg class="mood-face" viewBox="0 0 24 24" aria-hidden="true">
    <template v-if="level === 0">
      <path d="M3 12a9 9 0 1 0 18 0a9 9 0 1 0-18 0" />
      <path d="M14.5 16.05a3.5 3.5 0 0 0-5 0m.5-6.8c-.5 1-2.5 1-3 0m10 0c-.5 1-2.5 1-3 0" />
    </template>
    <template v-else-if="level === 1">
      <path d="M3 12a9 9 0 1 0 18 0a9 9 0 1 0-18 0m6-2h.01M15 10h.01" />
      <path d="M9.5 15.25a3.5 3.5 0 0 1 5 0" />
    </template>
    <template v-else-if="level === 2">
      <path d="M3 12a9 9 0 1 0 18 0a9 9 0 1 0-18 0m6-2h.01M15 10h.01M9 15h6" />
    </template>
    <template v-else-if="level === 3">
      <path d="M3 12a9 9 0 1 0 18 0a9 9 0 1 0-18 0m6-2h.01M15 10h.01" />
      <path d="M9.5 15a3.5 3.5 0 0 0 5 0" />
    </template>
    <template v-else>
      <path d="M3 12a9 9 0 1 0 18 0a9 9 0 1 0-18 0m6-3h.01M15 9h.01" />
      <path d="M8 13a4 4 0 1 0 8 0z" />
    </template>
  </svg>
</template>

<style scoped>
.mood-face {
  display: block;
  width: 26px;
  height: 26px;
  fill: none;
  stroke: currentColor;
  stroke-width: 1.6;
  stroke-linecap: round;
  stroke-linejoin: round;
}
</style>
