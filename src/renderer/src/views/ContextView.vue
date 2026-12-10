<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { useRouter } from 'vue-router'
import { NButton, NIcon, NModal, NProgress, useDialog, useMessage } from 'naive-ui'
import {
  AddOutline,
  CloudDownloadOutline,
  CloudUploadOutline,
  CreateOutline,
  PlayCircleOutline,
  TrashOutline,
} from '@vicons/ionicons5'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import ContextGroupDialog from '@renderer/components/ContextGroupDialog.vue'
import { hueOf, prefetchMedia } from '@renderer/lib/context-media'
import type { ContextGroup, ContextImportInspect, ContextIoProgress } from '@shared/types'

const router = useRouter()
const message = useMessage()
const dialog = useDialog()

const groups = ref<ContextGroup[]>([])
const loading = ref(true)
const coverUrls = ref<Record<string, string>>({})
const editorOpen = ref(false)
const editing = ref<ContextGroup | null>(null)

const totalEpisodes = computed(() => groups.value.reduce((sum, g) => sum + g.episodeCount, 0))

function coverOf(group: ContextGroup): string {
  const rel = group.cover || group.fallbackCover
  return rel ? coverUrls.value[rel] ?? '' : ''
}

function placeholderStyle(group: ContextGroup): Record<string, string> {
  const hue = hueOf(group.title)
  return {
    background: `linear-gradient(135deg, hsl(${hue} 62% 88%), hsl(${(hue + 28) % 360} 56% 76%))`,
  }
}

function initialOf(group: ContextGroup): string {
  return group.title.trim().slice(0, 2) || '组'
}

async function loadGroups(): Promise<void> {
  try {
    groups.value = await window.ganci.contextGroupsList()
    const resolved = await prefetchMedia(groups.value.flatMap((g) => [g.cover, g.fallbackCover]))
    coverUrls.value = { ...coverUrls.value, ...resolved }
  } catch (err) {
    message.error(err instanceof Error ? err.message : '读取分组失败')
  } finally {
    loading.value = false
  }
}

function openGroup(group: ContextGroup): void {
  void router.push(`/context/${group.id}`)
}

function createGroup(): void {
  editing.value = null
  editorOpen.value = true
}

function editGroup(group: ContextGroup): void {
  editing.value = group
  editorOpen.value = true
}

async function onSaved(): Promise<void> {
  await loadGroups()
}

function removeGroup(group: ContextGroup): void {
  dialog.warning({
    title: '删除整个组？',
    content: `「${group.title}」下的 ${group.episodeCount} 集都会一起删掉，包括复制进数据目录的字幕和封面。你自己的原始视频不受影响。`,
    positiveText: '删除',
    negativeText: '取消',
    onPositiveClick: async () => {
      try {
        const removed = await window.ganci.contextGroupDelete(group.id)
        message.success(`已删除「${group.title}」和 ${removed} 集`)
        await loadGroups()
      } catch (err) {
        message.error(err instanceof Error ? err.message : '删除失败')
      }
    },
  })
}

/* ---------------- 导入 / 导出 ---------------- */

const importing = ref<ContextImportInspect | null>(null)
const importDir = ref('')
const job = ref<ContextIoProgress | null>(null)
let unlistenIo: UnlistenFn | null = null

const importOpen = computed({
  get: () => importing.value !== null,
  set: (open: boolean) => {
    if (!open) importing.value = null
  },
})

/** 解压体积 + 余量超过可用空间就不让导 */
const importTooBig = computed(() => {
  const info = importing.value
  if (!info || info.freeBytes == null) return false
  return info.totalBytes + 64 * 1024 * 1024 > info.freeBytes
})

function fmtBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return '0 B'
  const units = ['B', 'KB', 'MB', 'GB', 'TB']
  let value = bytes
  let unit = 0
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024
    unit += 1
  }
  return unit === 0 ? `${Math.round(value)} B` : `${value.toFixed(1)} ${units[unit]}`
}

/** 导出向导：默认全选，去掉不想带的组 */
const exportOpen = ref(false)
const exportIds = ref<number[]>([])

const exportEpisodes = computed(() =>
  groups.value
    .filter((g) => exportIds.value.includes(g.id))
    .reduce((sum, g) => sum + g.episodeCount, 0)
)

function openExport(): void {
  exportIds.value = groups.value.map((g) => g.id)
  exportOpen.value = true
}

function toggleExportGroup(id: number): void {
  const next = new Set(exportIds.value)
  if (next.has(id)) next.delete(id)
  else next.add(id)
  exportIds.value = [...next]
}

function toggleAllExport(): void {
  exportIds.value =
    exportIds.value.length === groups.value.length ? [] : groups.value.map((g) => g.id)
}

async function runExport(): Promise<void> {
  if (!exportIds.value.length) return
  const ids = [...exportIds.value]
  try {
    const dest = await window.ganci.contextExportPick()
    if (!dest) return
    exportOpen.value = false
    job.value = {
      kind: 'export',
      phase: '准备',
      processed: 0,
      total: 0,
      percent: 0,
      current: '正在收集内容…',
    }
    const summary = await window.ganci.contextExportZip(dest, ids)
    job.value = null
    message.success(`已导出 ${summary.groups} 个组、${summary.episodes} 集（${fmtBytes(summary.bytes)}）`)
  } catch (err) {
    job.value = null
    message.error(err instanceof Error ? err.message : '导出失败')
  }
}

async function pickImportZip(): Promise<void> {
  try {
    const zip = await window.ganci.contextImportPick()
    if (!zip) return
    const info = await window.ganci.contextImportInspect(zip)
    importDir.value = info.defaultDir
    importing.value = info
  } catch (err) {
    message.error(err instanceof Error ? err.message : '读取压缩包失败')
  }
}

async function chooseImportDir(): Promise<void> {
  const info = importing.value
  if (!info) return
  try {
    const dir = await window.ganci.contextPickFolder(importDir.value || info.defaultDir)
    if (!dir) return
    const next = await window.ganci.contextImportInspect(info.zipPath, dir)
    importDir.value = next.defaultDir
    importing.value = next
  } catch (err) {
    message.error(err instanceof Error ? err.message : '选择位置失败')
  }
}

async function runImport(): Promise<void> {
  const info = importing.value
  if (!info || importTooBig.value) return
  importing.value = null
  job.value = {
    kind: 'import',
    phase: '准备',
    processed: 0,
    total: info.totalBytes,
    percent: 0,
    current: '正在解压…',
  }
  try {
    const summary = await window.ganci.contextImportZip(
      info.zipPath,
      importDir.value || info.defaultDir
    )
    job.value = null
    await loadGroups()
    message.success(`已导入 ${summary.groups} 个组、${summary.episodes} 集`)
  } catch (err) {
    job.value = null
    message.error(err instanceof Error ? err.message : '导入失败')
  }
}

onMounted(async () => {
  try {
    unlistenIo = await listen<ContextIoProgress>('context-io', (event) => {
      if (job.value) job.value = event.payload
    })
  } catch {
    // 浏览器预览没有 Tauri 事件，忽略
  }
  await loadGroups()
})

onBeforeUnmount(() => {
  unlistenIo?.()
})
</script>

<template>
  <div class="ctx-page">
    <header class="page-head">
      <div class="head-text">
        <h1>语境学习</h1>
        <p>
          把视频和字幕做成自己的「课程」：一个组下面挂若干集，只高亮<strong>你词库里有的词</strong>。不是泛英语教学，是给自己造复习现场。
        </p>
      </div>
      <div class="head-actions">
        <span v-if="groups.length" class="count">
          {{ groups.length }} 个组 · {{ totalEpisodes }} 集
        </span>
        <NButton size="small" quaternary title="从 ZIP 包恢复语境内容" @click="pickImportZip">
          <template #icon><NIcon :component="CloudDownloadOutline" /></template>
          导入
        </NButton>
        <NButton
          size="small"
          quaternary
          :disabled="!groups.length"
          title="选择要导出的组，打包成 ZIP"
          @click="openExport"
        >
          <template #icon><NIcon :component="CloudUploadOutline" /></template>
          导出
        </NButton>
        <NButton type="primary" size="small" @click="createGroup">
          <template #icon><NIcon :component="AddOutline" /></template>
          新建组
        </NButton>
      </div>
    </header>

    <div class="page-body">
      <div v-if="loading" class="note">正在读取分组…</div>

      <div v-else-if="!groups.length" class="blank">
        <h2>还没有任何组</h2>
        <p>
          先建一个组当容器（比如「TED · 逆境与选择」），再往里加集。<br />
          软件不内置、不分发任何视频或字幕，素材由你自己提供。
        </p>
        <NButton type="primary" @click="createGroup">
          <template #icon><NIcon :component="AddOutline" /></template>
          新建第一个组
        </NButton>
      </div>

      <div v-else class="grid">
        <article
          v-for="group in groups"
          :key="group.id"
          class="group-card"
          tabindex="0"
          @click="openGroup(group)"
          @keydown.enter="openGroup(group)"
        >
          <div class="card-cover" :style="coverOf(group) ? undefined : placeholderStyle(group)">
            <img v-if="coverOf(group)" :src="coverOf(group)" :alt="group.title" loading="lazy" />
            <span v-else class="cover-initial">{{ initialOf(group) }}</span>

            <span v-if="group.lastEpisodeNo > 0" class="badge">
              上次看到 第 {{ group.lastEpisodeNo }} 集
            </span>

            <div class="card-hover">
              <NButton size="tiny" secondary @click.stop="openGroup(group)">
                <template #icon><NIcon :component="PlayCircleOutline" /></template>
                继续看
              </NButton>
              <NButton size="tiny" quaternary title="编辑组信息" @click.stop="editGroup(group)">
                <template #icon><NIcon :component="CreateOutline" /></template>
              </NButton>
              <NButton size="tiny" quaternary title="删除这个组" @click.stop="removeGroup(group)">
                <template #icon><NIcon :component="TrashOutline" /></template>
              </NButton>
            </div>
          </div>

          <div class="card-body">
            <h3>{{ group.title }}</h3>
            <p class="desc">{{ group.description || '还没有简介。' }}</p>
            <p class="meta">
              {{ group.episodeCount }} 集
              <template v-if="group.episodeCount === 0"> · 还没加内容</template>
            </p>
          </div>
        </article>
      </div>

      <p class="foot-note">
        字幕会复制进本地数据目录，视频只记录路径、不复制不缓存；网络视频只做地址嵌入。
      </p>
    </div>

    <ContextGroupDialog v-model:show="editorOpen" :group="editing" @saved="onSaved" />

    <!-- 导出向导：选择要打包的组 -->
    <NModal
      v-model:show="exportOpen"
      preset="card"
      title="导出语境内容"
      :bordered="false"
      style="width: 470px"
    >
      <div class="export-box">
        <div class="export-head">
          <span>已选 {{ exportIds.length }} 个组 · {{ exportEpisodes }} 集</span>
          <NButton text size="tiny" @click="toggleAllExport">
            {{ exportIds.length === groups.length ? '全不选' : '全选' }}
          </NButton>
        </div>
        <div class="export-list">
          <label v-for="group in groups" :key="group.id" class="export-item">
            <input
              type="checkbox"
              :checked="exportIds.includes(group.id)"
              @change="toggleExportGroup(group.id)"
            />
            <span class="export-title" :title="group.title">{{ group.title }}</span>
            <span class="export-sub">{{ group.episodeCount }} 集</span>
          </label>
        </div>
        <p class="export-hint">ZIP 会带上所选组的字幕、封面和本地视频；网络视频只记录地址。</p>
      </div>
      <template #footer>
        <div class="modal-actions">
          <NButton quaternary @click="exportOpen = false">取消</NButton>
          <NButton type="primary" :disabled="!exportIds.length" @click="runExport">
            选择位置并导出
          </NButton>
        </div>
      </template>
    </NModal>

    <!-- 导入前确认：包内容、落点、可用空间 -->
    <NModal
      v-model:show="importOpen"
      preset="card"
      title="导入语境内容"
      :bordered="false"
      style="width: 480px"
    >
      <div v-if="importing" class="import-box">
        <p class="import-line">
          压缩包包含 <strong>{{ importing.groups }}</strong> 个组、<strong>{{ importing.episodes }}</strong> 集，
          解压后约 <strong>{{ fmtBytes(importing.totalBytes) }}</strong>。
        </p>
        <div class="import-dir">
          <span class="import-label">导入到</span>
          <code class="import-path" :title="importDir">{{ importDir }}</code>
          <NButton size="tiny" secondary @click="chooseImportDir">更换</NButton>
        </div>
        <p v-if="importing.freeBytes != null" class="import-free" :class="{ danger: importTooBig }">
          目标盘可用 {{ fmtBytes(importing.freeBytes) }}<template v-if="importTooBig">
            ，空间不足，请换一个位置或先清理磁盘</template
          >
        </p>
        <p v-else class="import-free">读不到目标盘剩余空间，将直接解压。</p>
      </div>
      <template #footer>
        <div class="modal-actions">
          <NButton quaternary @click="importing = null">取消</NButton>
          <NButton type="primary" :disabled="importTooBig" @click="runImport">开始导入</NButton>
        </div>
      </template>
    </NModal>

    <!-- 导入 / 导出进度 -->
    <NModal
      :show="job !== null"
      preset="card"
      :bordered="false"
      :closable="false"
      :mask-closable="false"
      :title="job?.kind === 'export' ? '正在导出' : '正在导入'"
      style="width: 440px"
    >
      <div v-if="job" class="job-box">
        <NProgress
          type="line"
          :percentage="Math.round(job.percent)"
          :height="8"
          :show-indicator="false"
        />
        <div class="job-line">
          <span>已处理 {{ fmtBytes(job.processed) }} / {{ fmtBytes(job.total) }}</span>
          <span>{{ Math.round(job.percent) }}%</span>
        </div>
        <p class="job-current" :title="job.current">{{ job.current || '准备中…' }}</p>
        <p class="job-total">占用空间：{{ fmtBytes(job.total) }}</p>
      </div>
    </NModal>
  </div>
</template>

<style scoped>
.ctx-page {
  display: flex;
  height: 100%;
  flex-direction: column;
  min-height: 0;
  background: var(--canvas);
}

.page-head {
  display: flex;
  flex: none;
  align-items: flex-end;
  justify-content: space-between;
  gap: 20px;
  padding: 24px 26px 16px;
}

.head-text h1 {
  margin: 0 0 6px;
  font-size: 21px;
  font-weight: 700;
  color: var(--ink);
  letter-spacing: -0.2px;
}

.head-text p {
  margin: 0;
  max-width: 660px;
  font-size: 12.5px;
  line-height: 1.7;
  color: var(--muted-ink);
}

.head-text strong {
  color: var(--primary);
  font-weight: 600;
}

.head-actions {
  display: flex;
  flex: none;
  align-items: center;
  gap: 12px;
}

.count {
  font-size: 11.5px;
  color: var(--muted);
}

.page-body {
  display: flex;
  flex: 1;
  min-height: 0;
  flex-direction: column;
  gap: 14px;
  overflow-y: auto;
  padding: 0 26px 22px;
}

.grid {
  display: grid;
  gap: 18px;
  grid-template-columns: repeat(auto-fill, minmax(252px, 1fr));
}

.group-card {
  display: flex;
  flex-direction: column;
  overflow: hidden;
  border: 1px solid var(--line);
  border-radius: 18px;
  background: var(--surface);
  cursor: pointer;
  transition:
    transform var(--t-fast) var(--ease),
    box-shadow var(--t-fast) var(--ease),
    border-color var(--t-fast) var(--ease);
}

.group-card:hover,
.group-card:focus-visible {
  transform: translateY(-2px);
  border-color: var(--primary-line);
  box-shadow: var(--sh-sm);
  outline: none;
}

.card-cover {
  position: relative;
  aspect-ratio: 16 / 9;
  overflow: hidden;
  background: var(--soft);
}

.card-cover img {
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.cover-initial {
  position: absolute;
  inset: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: 30px;
  font-weight: 700;
  color: rgb(40 50 80 / 0.5);
  letter-spacing: 2px;
}

.badge {
  position: absolute;
  left: 10px;
  bottom: 10px;
  border-radius: 999px;
  background: rgb(12 16 28 / 0.66);
  padding: 3px 9px;
  font-size: 10.5px;
  color: #fff;
  backdrop-filter: blur(6px);
}

.card-hover {
  position: absolute;
  top: 8px;
  right: 8px;
  display: flex;
  gap: 4px;
  border-radius: 10px;
  background: rgb(255 255 255 / 0.9);
  padding: 3px;
  opacity: 0;
  transition: opacity var(--t-fast) var(--ease);
}

.group-card:hover .card-hover,
.group-card:focus-within .card-hover {
  opacity: 1;
}

.card-body {
  display: flex;
  flex-direction: column;
  gap: 5px;
  padding: 11px 13px 13px;
}

.card-body h3 {
  overflow: hidden;
  margin: 0;
  font-size: 13.5px;
  font-weight: 650;
  color: var(--ink);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.desc {
  display: -webkit-box;
  overflow: hidden;
  margin: 0;
  font-size: 11.5px;
  line-height: 1.65;
  color: var(--muted-ink);
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
}

.meta {
  margin: 2px 0 0;
  font-size: 10.5px;
  color: var(--muted-2);
}

.note {
  padding: 40px;
  text-align: center;
  font-size: 13px;
  color: var(--muted);
}

.blank {
  display: flex;
  flex: 1;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 12px;
  text-align: center;
}

.blank h2 {
  margin: 0;
  font-size: 17px;
  color: var(--ink);
}

.blank p {
  margin: 0;
  font-size: 12.5px;
  line-height: 1.8;
  color: var(--muted-ink);
}

.foot-note {
  margin: auto 0 0;
  padding-top: 6px;
  font-size: 10.5px;
  color: var(--muted-2);
}

/* ---------- 导入 / 导出 ---------- */

.modal-actions {
  display: flex;
  justify-content: flex-end;
  gap: 10px;
}

.import-box {
  display: flex;
  flex-direction: column;
  gap: 12px;
  font-size: 13px;
  color: var(--ink-2, var(--ink));
}

.import-line {
  margin: 0;
  line-height: 1.8;
}

.import-dir {
  display: flex;
  align-items: center;
  gap: 8px;
}

.import-label {
  flex: none;
  font-size: 12px;
  color: var(--muted-ink);
}

.import-path {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  padding: 6px 8px;
  border-radius: 6px;
  background: color-mix(in srgb, var(--ink) 5%, transparent);
  font-size: 11.5px;
  color: var(--muted-ink);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.import-free {
  margin: 0;
  font-size: 12px;
  color: var(--muted-ink);
}

.import-free.danger {
  color: #d03050;
}

/* 导出向导 */
.export-box {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.export-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  font-size: 12.5px;
  color: var(--muted-ink);
}

.export-list {
  display: flex;
  flex-direction: column;
  gap: 2px;
  max-height: 264px;
  overflow: auto;
  padding: 4px;
  border-radius: 8px;
  background: color-mix(in srgb, var(--ink) 4%, transparent);
}

.export-item {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 7px 8px;
  border-radius: 6px;
  cursor: pointer;
}

.export-item:hover {
  background: color-mix(in srgb, var(--ink) 5%, transparent);
}

.export-item input {
  width: 15px;
  height: 15px;
  accent-color: var(--primary);
  cursor: pointer;
}

.export-title {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  font-size: 12.5px;
  color: var(--ink);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.export-sub {
  flex: none;
  font-size: 11px;
  color: var(--muted-2);
}

.export-hint {
  margin: 0;
  font-size: 11.5px;
  line-height: 1.6;
  color: var(--muted-2);
}

.job-box {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.job-line {
  display: flex;
  justify-content: space-between;
  font-size: 12px;
  color: var(--muted-ink);
  font-variant-numeric: tabular-nums;
}

.job-current {
  margin: 0;
  overflow: hidden;
  font-size: 11.5px;
  color: var(--muted-2);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.job-total {
  margin: 0;
  font-size: 11.5px;
  color: var(--muted-2);
}
</style>
