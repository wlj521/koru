<script setup lang="ts">
</script>

<template>
  <div class="detail-panel">
    <div class="detail-empty">Select a download to view details</div>
  </div>
</template>

<style scoped>
.detail-panel { height: var(--detail-panel-height); background: var(--color-bg); border-top: 1px solid var(--color-border); display: flex; align-items: center; justify-content: center; }
.detail-empty { color: var(--color-text-disabled); font-size: var(--font-size-base); }
</style>
