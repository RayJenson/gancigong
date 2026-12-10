<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { NIcon } from 'naive-ui'
import { getCurrentWindow } from '@tauri-apps/api/window'
import type { UnlistenFn } from '@tauri-apps/api/event'
import {
  ChevronBackOutline,
  CloseOutline,
  CopyOutline,
  RemoveOutline,
  SquareOutline,
} from '@vicons/ionicons5'
import appIcon from '@renderer/assets/app-icon.png'
import type { DictHit } from '@shared/types'

const isTauri = '__TAURI_INTERNALS__' in window
const maximized = ref(false)
let unlisten: UnlistenFn | null = null

const router = useRouter()
const route = useRoute()
const searchWrap = ref<HTMLElement | null>(null)
const searchInput = ref<HTMLInputElement | null>(null)
const query = ref('')
const hits = ref<DictHit[]>([])
const open = ref(false)
const searching = ref(false)
const active = ref(0)
let debounce: number | undefined
let requestId = 0

const showSearch = () => route.name !== 'learn'

/** 有上一页才回退；没有历史（比如刚启动就在首页）就回主页，别让按钮点了没反应 */
const canGoBack = ref(false)

function syncCanGoBack(): void {
  const state = window.history.state as { back?: string | null } | null
  canGoBack.value = Boolean(state?.back)
}

function goBack(): void {
  if (canGoBack.value) router.back()
  else void router.push({ name: 'dashboard' })
}

const CJK_RE = /[\u3400-\u4DBF\u4E00-\u9FFF]/

function oneMeaning(meaning: string): string {
  const first = meaning.split(/[；;]/)[0]?.trim() ?? ''
  return first || meaning
}

/** 中文查询时，候选行只截命中位置附近的那段释义，别把整条都糊上去 */
function displayMeaning(hit: DictHit): string {
  const raw = hit.meaning?.trim() ?? ''
  const term = query.value.trim()
  if (!raw || !CJK_RE.test(term)) return oneMeaning(raw)
  const at = raw.indexOf(term)
  if (at < 0) return raw
  const start = Math.max(0, at - 6)
  const end = Math.min(raw.length, at + term.length + 10)
  return `${start > 0 ? '…' : ''}${raw.slice(start, end)}${end < raw.length ? '…' : ''}`
}

function closeSearch(): void {
  open.value = false
  active.value = 0
}

async function runSearch(raw: string): Promise<void> {
  const term = raw.trim()
  const my = ++requestId
  if (!term) {
    hits.value = []
    searching.value = false
    closeSearch()
    return
  }
  open.value = true
  searching.value = true
  try {
    const res = await window.ganci.dictSearch(term, 8)
    if (my !== requestId) return
    hits.value = res
    active.value = 0
  } catch {
    if (my !== requestId) return
    hits.value = []
  } finally {
    if (my === requestId) searching.value = false
  }
}

watch(query, (value) => {
  if (debounce) window.clearTimeout(debounce)
  const term = value.trim()
  if (!term) {
    requestId++
    hits.value = []
    searching.value = false
    closeSearch()
    return
  }
  open.value = true
  searching.value = true
  debounce = window.setTimeout(() => {
    debounce = undefined
    void runSearch(term)
  }, 160)
})

watch(
  () => route.fullPath,
  () => {
    query.value = ''
    closeSearch()
    syncCanGoBack()
  },
  { immediate: true, flush: 'post' }
)

function pick(hit: DictHit): void {
  query.value = ''
  closeSearch()
  searchInput.value?.blur()
  void router.push({ name: 'word', params: { term: hit.term } })
}

function onSearchKey(event: KeyboardEvent): void {
  if (event.key === 'Escape') {
    closeSearch()
    searchInput.value?.blur()
    return
  }
  if (event.key === 'ArrowDown') {
    event.preventDefault()
    if (!open.value) open.value = true
    if (hits.value.length) active.value = (active.value + 1) % hits.value.length
    return
  }
  if (event.key === 'ArrowUp') {
    event.preventDefault()
    if (hits.value.length) active.value = (active.value - 1 + hits.value.length) % hits.value.length
    return
  }
  if (event.key === 'Enter') {
    const hit = hits.value[active.value] ?? hits.value[0]
    if (hit) {
      event.preventDefault()
      pick(hit)
    }
  }
}

function onDocPointer(event: PointerEvent): void {
  if (!open.value) return
  const el = searchWrap.value
  if (el && event.target instanceof Node && !el.contains(event.target)) closeSearch()
}

async function syncMaximized(): Promise<void> {
  if (!isTauri) return
  try {
    maximized.value = await getCurrentWindow().isMaximized()
  } catch {
    /* 读取失败保持原状 */
  }
}

function minimize(): void {
  if (isTauri) void getCurrentWindow().minimize()
}

async function toggleMaximize(): Promise<void> {
  if (!isTauri) return
  await getCurrentWindow().toggleMaximize()
  void syncMaximized()
}

function close(): void {
  if (isTauri) void getCurrentWindow().close()
}

onMounted(async () => {
  document.addEventListener('pointerdown', onDocPointer)
  if (!isTauri) return
  await syncMaximized()
  unlisten = await getCurrentWindow().onResized(() => void syncMaximized())
})

onBeforeUnmount(() => {
  document.removeEventListener('pointerdown', onDocPointer)
  if (debounce) window.clearTimeout(debounce)
  unlisten?.()
})
</script>

<template>
  <header class="titlebar" data-tauri-drag-region>
    <div class="tb-brand">
      <img class="tb-logo" :src="appIcon" alt="" draggable="false" />
      <span class="tb-txt">
        <b>赶词工</b>
      </span>
    </div>

    <button
      class="tb-back"
      type="button"
      title="返回上一页"
      aria-label="返回上一页"
      @click="goBack"
    >
      <n-icon :component="ChevronBackOutline" :size="17" />
    </button>

    <div v-if="showSearch()" ref="searchWrap" class="tb-search">
      <div class="tb-search-box" :class="{ 'is-open': open }">
        <svg class="tb-search-ico" viewBox="0 0 24 24" aria-hidden="true">
          <circle cx="11" cy="11" r="6.5" />
          <path d="M16 16l5 5" />
        </svg>
        <input
          ref="searchInput"
          v-model="query"
          class="tb-search-input"
          type="text"
          placeholder="搜索单词或中文释义"
          aria-label="搜索单词或中文释义"
          role="combobox"
          :aria-expanded="open"
          aria-controls="tb-search-results"
          autocomplete="off"
          spellcheck="false"
          @keydown="onSearchKey"
          @focus="query.trim() && (open = true)"
        />
        <button
          v-if="query"
          class="tb-search-clear"
          type="button"
          aria-label="清空搜索"
          @click="query = ''"
        >
          <svg viewBox="0 0 24 24"><path d="M7 7l10 10M17 7L7 17" /></svg>
        </button>
      </div>

      <div v-if="open" id="tb-search-results" class="tb-search-pop" role="listbox">
        <div v-if="searching && !hits.length" class="tb-search-empty">正在查本地词库…</div>
        <template v-else-if="hits.length">
          <button
            v-for="(hit, i) in hits"
            :key="hit.term"
            type="button"
            role="option"
            class="tb-hit"
            :class="{ active: i === active }"
            :aria-selected="i === active"
            @mouseenter="active = i"
            @click="pick(hit)"
          >
            <span class="hit-term">{{ hit.term }}</span>
            <span class="hit-meaning">{{ displayMeaning(hit) }}</span>
          </button>
        </template>
        <div v-else class="tb-search-empty">本地词库没有找到「{{ query.trim() }}」</div>
        <div class="tb-search-foot">
          <span>{{ hits.length ? '↑↓ 选择 · Enter 打开' : '换个拼写试试' }}</span>
          <span>本地词库 · 中英皆可</span>
        </div>
      </div>
    </div>
    <div class="tb-controls">
      <button class="tb-btn" type="button" title="最小化" @click="minimize">
        <n-icon :component="RemoveOutline" :size="16" />
      </button>
      <button
        class="tb-btn"
        type="button"
        :title="maximized ? '还原' : '最大化'"
        @click="toggleMaximize"
      >
        <n-icon :component="maximized ? CopyOutline : SquareOutline" :size="13" />
      </button>
      <button class="tb-btn tb-close" type="button" title="关闭" @click="close">
        <n-icon :component="CloseOutline" :size="17" />
      </button>
    </div>
  </header>
</template>

<style scoped>
.titlebar {
  position: relative;
  z-index: 40;
  display: flex;
  height: 48px;
  flex: none;
  align-items: center;
  justify-content: flex-start;
  padding-left: 20px;
  border-bottom: 1px solid var(--line);
  background: color-mix(in srgb, var(--surface) 92%, transparent);
  user-select: none;
}

.tb-brand {
  display: flex;
  min-width: 0;
  align-items: center;
  gap: 10px;
  pointer-events: none;
}

.tb-logo {
  display: block;
  height: 30px;
  width: 30px;
  flex: none;
  border-radius: 8px;
  object-fit: cover;
  user-select: none;
  box-shadow: 0 4px 12px rgb(39 54 105 / 0.16);
}

.tb-txt {
  display: flex;
  align-items: center;
}

.tb-txt b {
  font-size: 15px;
  font-weight: 700;
  line-height: 1;
  letter-spacing: -0.01em;
  color: var(--ink);
}

.tb-controls {
  display: flex;
  height: 100%;
  flex: none;
  margin-left: auto;
}

/* 顶栏返回 */
.tb-back {
  display: grid;
  height: 32px;
  width: 32px;
  flex: none;
  margin-left: 16px;
  place-items: center;
  border: 1px solid var(--line);
  border-radius: 9px;
  background: var(--soft);
  color: var(--ink-2);
  cursor: pointer;
  transition:
    background var(--t-fast) var(--ease),
    border-color var(--t-fast) var(--ease),
    color var(--t-fast) var(--ease),
    transform var(--t-fast) var(--ease);
}

.tb-back:hover {
  border-color: var(--line-strong);
  background: var(--surface);
  color: var(--ink);
}

.tb-back:active {
  transform: scale(0.94);
}

.tb-back:focus-visible {
  outline: 2px solid var(--primary);
  outline-offset: 1px;
}

/* 顶栏搜索 */
.tb-search {
  position: relative;
  margin-left: 10px;
  width: min(326px, 30vw);
}

.tb-search-box {
  display: flex;
  height: 32px;
  align-items: center;
  gap: 7px;
  border: 1px solid var(--line);
  border-radius: 9px;
  background: var(--soft);
  padding: 0 9px;
  transition:
    background var(--t-fast) var(--ease),
    border-color var(--t-fast) var(--ease),
    box-shadow var(--t-fast) var(--ease);
}

.tb-search-box:hover {
  border-color: var(--line-strong);
}

.tb-search-box.is-open,
.tb-search-box:focus-within {
  border-color: var(--primary-line);
  background: var(--surface);
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--primary) 10%, transparent);
}

.tb-search-ico {
  height: 15px;
  width: 15px;
  flex: none;
  fill: none;
  stroke: var(--muted);
  stroke-width: 1.9;
  stroke-linecap: round;
}

.tb-search-input {
  min-width: 0;
  flex: 1;
  border: 0;
  outline: none;
  background: transparent;
  font-family: inherit;
  font-size: 12.5px;
  color: var(--ink);
}

.tb-search-input::placeholder {
  color: var(--muted);
}

.tb-search-clear {
  display: grid;
  height: 18px;
  width: 18px;
  flex: none;
  place-items: center;
  border: 0;
  border-radius: 50%;
  background: var(--line);
  padding: 0;
  cursor: pointer;
}

.tb-search-clear svg {
  height: 11px;
  width: 11px;
  fill: none;
  stroke: var(--ink-2);
  stroke-width: 2.2;
  stroke-linecap: round;
}

.tb-search-clear:hover {
  background: var(--line-strong);
}

.tb-search-pop {
  position: absolute;
  top: calc(100% + 8px);
  left: 0;
  z-index: 80;
  display: flex;
  width: max(100%, 348px);
  max-height: 382px;
  flex-direction: column;
  overflow: hidden;
  border: 1px solid var(--line);
  border-radius: 14px;
  background: var(--surface);
  padding: 5px;
  box-shadow: var(--sh-md);
}

.tb-hit {
  display: flex;
  flex-direction: column;
  gap: 2px;
  border: 0;
  border-radius: 9px;
  background: transparent;
  padding: 8px 10px;
  text-align: left;
  font: inherit;
  cursor: pointer;
}

.tb-hit:hover,
.tb-hit.active {
  background: var(--primary-soft);
}

.hit-term {
  font-size: 13.5px;
  font-weight: 600;
  line-height: 1.35;
  color: var(--ink);
}

.tb-hit.active .hit-term {
  color: var(--primary);
}

.hit-meaning {
  overflow: hidden;
  font-size: 11.5px;
  line-height: 1.45;
  color: var(--muted-ink);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.tb-search-empty {
  padding: 14px 12px;
  font-size: 12px;
  color: var(--muted-ink);
}

.tb-search-foot {
  display: flex;
  justify-content: space-between;
  gap: 10px;
  margin-top: 4px;
  border-top: 1px solid var(--line);
  padding: 7px 10px 3px;
  font-size: 10px;
  color: var(--muted-2);
}

@media (max-width: 1000px) {
  .tb-search {
    width: min(240px, 28vw);
    margin-left: 8px;
  }

  .tb-back {
    margin-left: 12px;
  }

  .tb-search-pop {
    width: 320px;
  }
}

.tb-btn {
  display: grid;
  height: 100%;
  width: 44px;
  place-items: center;
  border: 0;
  background: transparent;
  color: var(--muted);
  cursor: pointer;
  transition:
    background var(--t-fast) var(--ease),
    color var(--t-fast) var(--ease);
}

.tb-btn:hover {
  background: var(--soft);
  color: var(--ink);
}

.tb-btn:focus-visible {
  outline: 2px solid var(--primary);
  outline-offset: -2px;
}

.tb-close:hover {
  background: #c42b1c;
  color: #fff;
}
</style>
