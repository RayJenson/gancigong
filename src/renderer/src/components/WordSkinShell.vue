<script setup lang="ts">
import { defineAsyncComponent, nextTick, ref } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'
import SkinPicker from './SkinPicker.vue'

const WordDocEditor = defineAsyncComponent({
  loader: () => import('./WordDocEditor.vue'),
  delay: 120,
  timeout: 15000,
})

const props = withDefaults(
  defineProps<{
    file?: string
    wordCount?: number
    /** 当前学到第几个词 */
    progress?: number
    total?: number
    /** full = 主窗口；close = 复习弹窗只给关闭；none = 全屏复习 */
    controls?: 'full' | 'close' | 'none'
  }>(),
  {
    file: '本周工作总结.docx',
    wordCount: 577,
    progress: 0,
    total: 0,
    controls: 'full',
  }
)

const emit = defineEmits<{ close: [] }>()

const FILE_KEY = 'ganci.word-file.v2'

function readFileName(): string {
  try {
    const raw = localStorage.getItem(FILE_KEY)
    if (raw && raw.trim()) return raw
  } catch {
    /* 读不到就用默认文件名 */
  }
  return props.file
}

const fileName = ref(readFileName())
const editingName = ref(false)
const nameDraft = ref('')
const nameInput = ref<HTMLInputElement | null>(null)

function startRename(): void {
  if (editingName.value) return
  nameDraft.value = fileName.value
  editingName.value = true
  void nextTick(() => {
    nameInput.value?.focus()
    nameInput.value?.select()
  })
}

function commitName(): void {
  if (!editingName.value) return
  let next = nameDraft.value.trim()
  if (!next) next = props.file
  if (!/\.[a-z0-9]+$/i.test(next)) next += '.docx'
  fileName.value = next
  editingName.value = false
  try {
    localStorage.setItem(FILE_KEY, next)
  } catch {
    /* 存储失败只影响下次启动 */
  }
}

function cancelName(): void {
  editingName.value = false
}

function onNameKey(event: KeyboardEvent): void {
  if (event.key === 'Enter') {
    event.preventDefault()
    commitName()
  } else if (event.key === 'Escape') {
    event.preventDefault()
    cancelName()
  }
}

const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window
const canvas = ref<HTMLElement | null>(null)
const anchor = ref<HTMLElement | null>(null)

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

/** 学习区在页面里，页面高度超过窗口时滚到学习区；已经可见就不动 */
function scrollToLearning(): void {
  const box = canvas.value
  const target = anchor.value
  if (!box || !target) return
  const boxRect = box.getBoundingClientRect()
  const targetRect = target.getBoundingClientRect()
  if (targetRect.top >= boxRect.top && targetRect.bottom <= boxRect.bottom) return
  const top = targetRect.top - boxRect.top + box.scrollTop
  box.scrollTo({ top: Math.max(0, top - 20), behavior: 'auto' })
}

function onEditorReady(): void {
  requestAnimationFrame(scrollToLearning)
  window.setTimeout(scrollToLearning, 220)
}

/** 点学习区时把焦点从文档 iframe 拿回来，1/2/9 快捷键才不会落进正文 */
function focusLearning(event: PointerEvent): void {
  const pane = event.currentTarget as HTMLElement | null
  pane?.focus({ preventScroll: true })
}
</script>

<template>
  <div class="word-skin">
    <div class="wps-titlebar" data-tauri-drag-region>
      <div class="wps-titlebar-left" data-tauri-drag-region>
        <div class="wps-doc-tab" data-tauri-drag-region>
          <span class="wps-doc-icon">W</span>
          <span v-if="!editingName" class="wps-doc-name" title="点击重命名" @click.stop="startRename">{{ fileName }}</span>
          <input
            v-else
            ref="nameInput"
            v-model="nameDraft"
            class="wps-doc-name-input"
            @click.stop
            @keydown.stop="onNameKey"
            @blur="commitName"
          />
          <span class="wps-doc-tab-close">×</span>
        </div>
        <span class="wps-title-tag" data-tauri-drag-region>本地文档</span>
      </div>
      <div class="wps-titlebar-right">
        <div class="wps-skin-slot">
          <SkinPicker variant="word" compact />
        </div>
        <span class="wps-save-state" data-tauri-drag-region>已自动保存</span>
        <span class="wps-share" data-tauri-drag-region>分享</span>
        <div v-if="controls !== 'none'" class="wps-window-controls">
          <button v-if="controls === 'full'" type="button" title="最小化" @click="minimize">—</button>
          <button v-if="controls === 'full'" type="button" title="最大化" @click="toggleMaximize">▢</button>
          <button class="is-close" type="button" title="关闭" @click="close">×</button>
        </div>
      </div>
    </div>

    <div ref="canvas" class="wps-canvas">
      <div class="wps-page-stage">
        <Suspense>
          <WordDocEditor @ready="onEditorReady" />
          <template #fallback>
            <div class="doc-editor-loading">正在打开文档…</div>
          </template>
        </Suspense>

        <div class="doc-learning-overlay" tabindex="-1" @pointerdown="focusLearning">
          <p class="doc-hint doc-progress">
            1=认识；2=不认识；9=太简单；M=更多笔记助记。当前进度 {{ progress }}/{{ total || '—' }}。
          </p>
          <div ref="anchor" class="doc-learning">
            <slot name="learning" />
          </div>
        </div>
      </div>
    </div>

    <div class="wps-statusbar">
      <div class="wps-status-left">
        <span>页码: 1</span>
        <span>页码: 1/1</span>
        <span>节: 1/1</span>
        <span>行: 1</span>
        <span>列: 1</span>
        <span>字数: {{ wordCount }}</span>
        <span>拼音检查: 打开</span>
        <span>校对</span>
        <span>本地备份</span>
      </div>
      <div class="wps-status-actions">
        <slot name="actions" />
        <span class="wps-status-sep" />
        <span class="wps-zoom">
          <button type="button" aria-label="缩小">−</button>
          <span>125%</span>
          <button type="button" aria-label="放大">＋</button>
        </span>
      </div>
    </div>
  </div>
</template>