<script setup lang="ts">
import { ref } from 'vue'

const emit = defineEmits<{ close: [] }>()

const extensionPath = ref('extension/dist')

function copyPath() {
  navigator.clipboard.writeText(extensionPath.value)
}

function openExtensionPage() {
  window.open('chrome://extensions/', '_blank')
}
</script>

<template>
  <div class="dialog-overlay" @click.self="emit('close')">
    <div class="dialog">
      <div class="dialog-header">选项</div>
      <div class="dialog-body">
        <div class="option-group">
          <label class="option-label">浏览器扩展路径</label>
          <div class="option-input-row">
            <input v-model="extensionPath" readonly class="option-input" />
            <button class="btn btn-sm" @click="copyPath">复制</button>
          </div>
        </div>
        <div class="option-group">
          <label class="option-label">浏览器扩展管理</label>
          <button class="btn" @click="openExtensionPage">打开扩展管理页面</button>
        </div>
      </div>
      <div class="dialog-footer">
        <button class="btn btn-primary" @click="emit('close')">关闭</button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.dialog-overlay { position: fixed; inset: 0; background: rgba(0,0,0,0.4); display: flex; align-items: center; justify-content: center; z-index: 100; }
.dialog { background: #ffffff; border-radius: 8px; width: 520px; box-shadow: 0 8px 32px rgba(0,0,0,0.2); display: flex; flex-direction: column; }
.dialog-header { padding: 16px; font-size: 15px; font-weight: 600; border-bottom: 1px solid #d4d4d4; color: #1a1a1a; }
.dialog-body { padding: 20px; display: flex; flex-direction: column; gap: 20px; }
.option-group { display: flex; flex-direction: column; gap: 8px; }
.option-label { font-size: 13px; font-weight: 600; color: #333; }
.option-input-row { display: flex; gap: 8px; }
.option-input { flex: 1; padding: 8px 12px; border: 1px solid #d4d4d4; border-radius: 4px; font-size: 13px; background: #f5f5f5; color: #333; }
.dialog-footer { padding: 16px; display: flex; justify-content: flex-end; gap: 8px; border-top: 1px solid #d4d4d4; }
.btn { padding: 6px 16px; border: 1px solid #d4d4d4; background: #fff; border-radius: 4px; cursor: pointer; font-size: 13px; color: #333; }
.btn:hover { background: #f5f5f5; }
.btn-sm { padding: 6px 12px; font-size: 12px; }
.btn-primary { background: #d94526; color: white; border-color: #d94526; }
.btn-primary:hover { background: #c03a1f; }
</style>
