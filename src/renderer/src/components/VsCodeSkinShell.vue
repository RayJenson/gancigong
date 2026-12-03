<script setup lang="ts">
import { defineAsyncComponent, ref } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { NIcon } from 'naive-ui'
import {
  BugOutline,
  ChevronUpOutline,
  EllipsisHorizontalOutline,
  ExtensionPuzzleOutline,
  FolderOutline,
  GitBranchOutline,
  SearchOutline,
  SettingsOutline,
} from '@vicons/ionicons5'
import SkinPicker from './SkinPicker.vue'

const VsCodeEditor = defineAsyncComponent({
  loader: () => import('./VsCodeEditor.vue'),
  delay: 120,
  timeout: 15000,
})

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
const panelOpen = ref(true)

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

/** 点注释面板时把焦点从代码编辑器拿回来，1/2/9 快捷键才生效 */
function focusLearning(event: PointerEvent): void {
  const pane = event.currentTarget as HTMLElement | null
  pane?.focus({ preventScroll: true })
}
</script>

<template>
  <div class="vscode-skin">
    <div class="vsc-titlebar" data-tauri-drag-region>
      <div class="vsc-titlebar-left" data-tauri-drag-region>
        <span class="vsc-logo" aria-hidden="true">VS</span>
        <div class="vsc-menus" data-tauri-drag-region>
          <span>文件</span>
          <span>编辑</span>
          <span>选择</span>
          <span>查看</span>
          <span>转到</span>
          <span>运行</span>
          <span>终端</span>
          <span>帮助</span>
        </div>
      </div>
      <div class="vsc-title" data-tauri-drag-region>季度复盘 - Visual Studio Code</div>
      <div class="vsc-titlebar-right">
        <SkinPicker variant="vscode" compact />
        <div v-if="controls !== 'none'" class="vsc-window-controls">
          <button v-if="controls === 'full'" type="button" title="最小化" @click="minimize">—</button>
          <button v-if="controls === 'full'" type="button" title="最大化" @click="toggleMaximize">▢</button>
          <button class="is-close" type="button" title="关闭" @click="close">×</button>
        </div>
      </div>
    </div>

    <div class="vsc-body">
      <div class="vsc-activity">
        <button class="vsc-act is-active" type="button" title="资源管理器">
          <NIcon :component="FolderOutline" :size="22" />
        </button>
        <button class="vsc-act" type="button" title="搜索">
          <NIcon :component="SearchOutline" :size="22" />
        </button>
        <button class="vsc-act" type="button" title="源代码管理">
          <NIcon :component="GitBranchOutline" :size="22" />
        </button>
        <button class="vsc-act" type="button" title="运行和调试">
          <NIcon :component="BugOutline" :size="22" />
        </button>
        <button class="vsc-act" type="button" title="扩展">
          <NIcon :component="ExtensionPuzzleOutline" :size="22" />
        </button>
        <div class="vsc-act-spacer" />
        <button class="vsc-act" type="button" title="设置">
          <NIcon :component="SettingsOutline" :size="22" />
        </button>
      </div>

      <aside class="vsc-sidebar">
        <div class="vsc-sidebar-head">
          <span>资源管理器</span>
          <NIcon :component="EllipsisHorizontalOutline" :size="16" />
        </div>
        <div class="vsc-tree">
          <div class="vsc-tree-root">QUARTERLY-REPORT</div>
          <div class="vsc-tree-row vsc-depth-0 vsc-folder-open">▾ &nbsp;src</div>
          <div class="vsc-tree-row vsc-depth-1 vsc-folder-open">▾ &nbsp;components</div>
          <div class="vsc-tree-row vsc-depth-2">
            <span class="vsc-file-icon is-vue">V</span><span>App.vue</span>
          </div>
          <div class="vsc-tree-row vsc-depth-2">
            <span class="vsc-file-icon is-vue">V</span><span>WeeklyChart.vue</span>
          </div>
          <div class="vsc-tree-row vsc-depth-1 vsc-folder-open">▾ &nbsp;services</div>
          <div class="vsc-tree-row vsc-depth-2 is-active">
            <span class="vsc-file-icon is-ts">TS</span><span>metrics.ts</span>
          </div>
          <div class="vsc-tree-row vsc-depth-2">
            <span class="vsc-file-icon is-ts">TS</span><span>report.ts</span>
          </div>
          <div class="vsc-tree-row vsc-depth-1 vsc-folder-open">▾ &nbsp;utils</div>
          <div class="vsc-tree-row vsc-depth-2">
            <span class="vsc-file-icon is-ts">TS</span><span>date.ts</span>
          </div>
          <div class="vsc-tree-row vsc-depth-1">
            <span class="vsc-file-icon is-ts">TS</span><span>main.ts</span>
          </div>
          <div class="vsc-tree-row vsc-depth-0 vsc-folder">▸ &nbsp;public</div>
          <div class="vsc-tree-row vsc-depth-0">
            <span class="vsc-file-icon is-json">{ }</span><span>package.json</span>
          </div>
          <div class="vsc-tree-row vsc-depth-0">
            <span class="vsc-file-icon is-md">M↓</span><span>README.md</span>
          </div>
        </div>
      </aside>

      <section class="vsc-main">
        <div class="vsc-tabs">
          <div class="vsc-tab is-active">
            <span class="vsc-file-icon is-ts">TS</span>
            <span>metrics.ts</span>
            <span class="vsc-tab-dot">●</span>
            <span class="vsc-tab-close">×</span>
          </div>
          <div class="vsc-tab">
            <span class="vsc-file-icon is-vue">V</span>
            <span>App.vue</span>
            <span class="vsc-tab-close">×</span>
          </div>
          <div class="vsc-tab">
            <span class="vsc-file-icon is-ts">TS</span>
            <span>date.ts</span>
            <span class="vsc-tab-close">×</span>
          </div>
        </div>
        <div class="vsc-breadcrumb">
          <span>src</span><span class="vsc-crumb-sep">›</span><span>services</span><span class="vsc-crumb-sep">›</span>
          <span class="vsc-crumb-file">metrics.ts</span><span class="vsc-crumb-sep">›</span><span>summarize</span>
        </div>
        <div class="vsc-editor">
          <Suspense>
            <VsCodeEditor />
            <template #fallback>
              <div class="vsc-editor-loading">正在加载编辑器…</div>
            </template>
          </Suspense>
        </div>
      </section>
    </div>

    <section v-if="panelOpen" class="vsc-panel" tabindex="-1" @pointerdown="focusLearning">
      <div class="vsc-panel-tabs">
        <span>问题 <em>0</em></span>
        <span>输出</span>
        <span>调试控制台</span>
        <span>终端</span>
        <span class="is-active">注释 <em>1</em></span>
        <span class="vsc-panel-spacer" />
        <NIcon :component="EllipsisHorizontalOutline" :size="14" />
        <button class="vsc-panel-close" type="button" title="关闭注释面板" @click.stop="panelOpen = false">
          ×
        </button>
      </div>
      <div class="vsc-comment">
        <div class="vsc-comment-head">
          <span class="vsc-avatar">你</span>
          <span class="vsc-author">你</span>
          <span class="vsc-time">刚刚</span>
          <span class="vsc-comment-progress">{{ progress }}/{{ total || '—' }}</span>
        </div>
        <p class="vsc-comment-hint">1=认识；2=不认识；9=太简单；M=更多笔记助记。</p>
        <div class="vsc-comment-body">
          <slot name="learning" />
        </div>
      </div>
    </section>

    <div v-else class="vsc-panel-collapsed">
      <button class="vsc-panel-expand" type="button" title="展开注释面板" @click="panelOpen = true">
        <NIcon :component="ChevronUpOutline" :size="12" />
        展开注释
      </button>
    </div>

    <footer class="vsc-status">
      <div class="vsc-status-left">
        <span class="vsc-branch">
          <NIcon :component="GitBranchOutline" :size="12" />
          main
        </span>
        <span>⊗ 0</span>
        <span>△ 0</span>
      </div>
      <div class="vsc-status-right">
        <span>Ln 1, Col 1</span>
        <span>Spaces: 2</span>
        <span>UTF-8</span>
        <span>LF</span>
        <span>TypeScript</span>
        <div class="vsc-status-actions">
          <slot name="actions" />
        </div>
      </div>
    </footer>
  </div>
</template>