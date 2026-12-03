<script setup lang="ts">
import { nextTick, onMounted, ref, watch } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'
import SkinPicker from './SkinPicker.vue'

const props = withDefaults(
  defineProps<{
    file?: string
    wordCount?: number
    progress?: number
    total?: number
    controls?: 'full' | 'close' | 'none'
  }>(),
  {
    file: '',
    wordCount: 0,
    progress: 0,
    total: 0,
    controls: 'full',
  }
)

const emit = defineEmits<{ close: [] }>()

const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window
const consoleBody = ref<HTMLElement | null>(null)

function minimize(): void {
  if (isTauri) void getCurrentWindow().minimize()
}

function toggleMaximize(): void {
  if (isTauri) void getCurrentWindow().toggleMaximize()
}

function close(): void {
  if (props.controls === 'close') {
    emit('close')
    return
  }
  if (isTauri) {
    void getCurrentWindow().close()
    return
  }
  emit('close')
}

function scrollToBottom(): void {
  const el = consoleBody.value
  if (!el) return
  el.scrollTop = el.scrollHeight
}

onMounted(() => {
  requestAnimationFrame(scrollToBottom)
})

watch(
  () => props.progress,
  () => {
    void nextTick(() => requestAnimationFrame(scrollToBottom))
  },
  { flush: 'post' }
)
</script>

<template>
  <div class="cmd-skin">
    <div class="cmd-titlebar" data-tauri-drag-region>
      <div class="cmd-titlebar-left" data-tauri-drag-region>
        <span class="cmd-icon" aria-hidden="true">&gt;_</span>
        <span class="cmd-title" data-tauri-drag-region>命令提示符</span>
        <span class="cmd-title-tag" data-tauri-drag-region>cmd.exe</span>
      </div>
      <div class="cmd-titlebar-right">
        <SkinPicker variant="cmd" compact />
        <div v-if="controls !== 'none'" class="cmd-window-controls">
          <button v-if="controls === 'full'" type="button" title="最小化" @click="minimize">—</button>
          <button v-if="controls === 'full'" type="button" title="最大化" @click="toggleMaximize">▢</button>
          <button class="is-close" type="button" title="关闭" @click="close">×</button>
        </div>
      </div>
    </div>

    <div ref="consoleBody" class="cmd-body">
      <div class="cmd-line cmd-muted">Microsoft Windows [版本 10.0.26200.5074]</div>
      <div class="cmd-line cmd-muted">(c) Microsoft Corporation。保留所有权利。</div>
      <div class="cmd-blank" />
      <div class="cmd-line"><span class="cmd-prompt">C:\Users\you&gt;</span> npm run build</div>
      <div class="cmd-blank" />
      <div class="cmd-line cmd-muted">&gt; quarterly-report@1.2.0 build</div>
      <div class="cmd-line cmd-muted">&gt; vite build</div>
      <div class="cmd-blank" />
      <div class="cmd-line">vite v5.4.8 building for production...</div>
      <div class="cmd-line"><span class="cmd-ok">✓</span> 128 modules transformed.</div>
      <div class="cmd-line cmd-muted">dist/index.html&nbsp;&nbsp;&nbsp;&nbsp;&nbsp;&nbsp;&nbsp;&nbsp;&nbsp;&nbsp;&nbsp;&nbsp;&nbsp;&nbsp;&nbsp;&nbsp;&nbsp;&nbsp;0.46 kB</div>
      <div class="cmd-line cmd-muted">dist/assets/index-CH2rA9.js&nbsp;&nbsp;&nbsp;&nbsp;142.35 kB │ gzip: 45.12 kB</div>
      <div class="cmd-line"><span class="cmd-ok">✓</span> built in 3.42s</div>
      <div class="cmd-blank" />

      <div class="cmd-learning">
        <div class="cmd-line"><span class="cmd-prompt">C:\Users\you&gt;</span> review --today</div>
        <div class="cmd-line cmd-progress">
          [{{ progress }}/{{ total || '—' }}] 1=认识 2=不认识 9=太简单 M=更多 P=发音
        </div>
        <slot name="learning" />
      </div>
    </div>

    <div class="cmd-actions">
      <span class="cmd-prompt">C:\Users\you&gt;</span>
      <slot name="actions" />
      <span class="cmd-caret" aria-hidden="true" />
    </div>
  </div>
</template>