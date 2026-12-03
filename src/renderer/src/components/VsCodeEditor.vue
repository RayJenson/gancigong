<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue'
import { EditorState } from '@codemirror/state'
import { EditorView, basicSetup } from 'codemirror'
import { javascript } from '@codemirror/lang-javascript'
import { oneDark } from '@codemirror/theme-one-dark'

const CODE_KEY = 'ganci.vscode-code.v1'

const DEFAULT_CODE = `import { fetchJSON } from '../api/client'
import { formatDate } from '../utils/date'

export interface WeeklyMetric {
  week: string
  activeUsers: number
  retention: number
}

export async function loadWeeklyMetrics(range: { from: string; to: string }) {
  const params = new URLSearchParams({ from: range.from, to: range.to })
  const rows = await fetchJSON<WeeklyMetric[]>(\`/api/metrics/weekly?\${params}\`)
  return rows.map((row) => ({ ...row, week: formatDate(row.week) }))
}

export function summarize(rows: WeeklyMetric[]) {
  const total = rows.reduce((sum, row) => sum + row.activeUsers, 0)
  const avgRetention = rows.length
    ? rows.reduce((sum, row) => sum + row.retention, 0) / rows.length
    : 0

  return { total, avgRetention }
}
`

function readCode(): string {
  try {
    const raw = localStorage.getItem(CODE_KEY)
    if (raw && raw.trim()) return raw
  } catch {
    /* 读不到就用示例代码 */
  }
  return DEFAULT_CODE
}

const host = ref<HTMLElement | null>(null)
let view: EditorView | null = null
let saveTimer: number | undefined

function flushSave(): void {
  if (!view) return
  try {
    localStorage.setItem(CODE_KEY, view.state.doc.toString())
  } catch {
    /* 存储不可用时不打断编辑 */
  }
}

function scheduleSave(): void {
  if (saveTimer) clearTimeout(saveTimer)
  saveTimer = window.setTimeout(() => {
    saveTimer = undefined
    flushSave()
  }, 350)
}

onMounted(() => {
  if (!host.value) return
  view = new EditorView({
    parent: host.value,
    state: EditorState.create({
      doc: readCode(),
      extensions: [
        basicSetup,
        javascript({ typescript: true }),
        oneDark,
        EditorView.updateListener.of((update) => {
          if (update.docChanged) scheduleSave()
        }),
      ],
    }),
  })
})

onBeforeUnmount(() => {
  if (saveTimer) clearTimeout(saveTimer)
  flushSave()
  view?.destroy()
  view = null
})
</script>

<template>
  <div ref="host" class="vsc-code-host" />
</template>