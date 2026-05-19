<script setup lang="ts">
import { ref } from 'vue'
import AddDownloadDialog from './AddDownloadDialog.vue'

const showAddDialog = ref(false)
</script>

<template>
  <div class="toolbar">
    <div class="toolbar-left">
      <button class="btn btn-primary" @click="showAddDialog = true">New Download</button>
    </div>
    <div class="toolbar-right">
      <span class="hint">Ctrl+V to add download</span>
    </div>
    <AddDownloadDialog v-if="showAddDialog" @close="showAddDialog = false" />
  </div>
</template>

<style scoped>
.toolbar { height: var(--toolbar-height); background: var(--color-bg); border-bottom: 1px solid var(--color-border); display: flex; align-items: center; padding: 0 var(--spacing-md); justify-content: space-between; }
.toolbar-left { display: flex; gap: var(--spacing-sm); }
.toolbar-right { font-size: var(--font-size-sm); color: var(--color-text-secondary); }
.btn { padding: 6px 14px; border: 1px solid var(--color-border); background: var(--color-bg); border-radius: var(--radius-sm); cursor: pointer; font-size: var(--font-size-base); color: var(--color-text); }
.btn:hover { background: var(--color-bg-secondary); }
.btn-primary { background: var(--color-primary); color: white; border-color: var(--color-primary); }
.btn-primary:hover { background: var(--color-primary-hover); }
.hint { font-size: var(--font-size-sm); color: var(--color-text-disabled); }
</style>
