<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { ACCENTS, accentPreset } from '@renderer/lib/accents'
import { inAnyWindow } from '@shared/time'
import { DEFAULT_SETTINGS, type Settings, type WordRainWord } from '@shared/types'

/**
 * 桌面飘词窗口。
 *
 * 这个窗口是 **mouse-through** 的：鼠标事件全部穿透到下面的应用，
 * 所以这里没有任何 :hover / pointerenter 可用。悬停判定靠后端每 40ms 推来的
 * 全局光标绝对坐标，前端自己换算成窗口内坐标再和词条矩形比对。
 *
 * 位置也全是数学算出来的，不读 getBoundingClientRect：动画由 CSS 合成器驱动，
 * JS 只持有时长与起点，用 (now - startedAt - pausedTotal) 反推当前 x。
 */

const isTauri = '__TAURI_INTERNALS__' in window

/** 同一个词多久之内不再飘（毫秒） */
const COOLDOWN_MS = 30 * 60 * 1000
/** 首次出现的上限：间隔调得很短时不用干等半分钟 */
const FIRST_DELAY_MS = 30_000
/**
 * 同轨道前后两个词之间的最小空隙（逻辑像素）。
 * 没有这个，同批投放的多个词会从同一个右缘起点并排出发，直接叠成一坨。
 */
const LANE_GAP = 64

interface Sprite {
  el: HTMLElement
  word: WordRainWord
  lane: number
  top: number
  width: number
  duration: number
  startedAt: number
  pausedTotal: number
  pausedAt: number | null
}

const settings = ref<Settings>({ ...DEFAULT_SETTINGS })
const view = ref<HTMLElement | null>(null)
/** 悬停命中时窗口临时可点击（为了能点词跳详情），离开即恢复穿透 */
const clickable = ref(false)

const bubbleVisible = ref(false)
const bubbleX = ref(0)
const bubbleY = ref(0)
const bubbleTerm = ref('')
const bubblePhonetic = ref('')
const bubbleMeaning = ref('')

let laneHeight = 40
let bubbleHeight = 64
let bandWidth = 0

const sprites: Sprite[] = []
let pool: WordRainWord[] = []
const recent = new Map<number, number>()
let picking = false

let laneReadyAt: number[] = []

let spawnTimer: number | null = null
let firstTimer: number | null = null
let winPosTimer: number | null = null
let winPos = { x: 0, y: 0 }
let unlistenCursor: (() => void) | null = null
let unlistenData: (() => void) | null = null
let unlistenFullscreen: (() => void) | null = null
let unlistenSnooze: (() => void) | null = null
let disposed = false

/** 前台是否全屏应用；与设置里的开关配合决定要不要暂停 */
let fullscreen = false
/** 静默到期的毫秒时间戳，0 = 没在静默 */
let snoozeUntil = 0

/* ── 悬停状态 ───────────────────────────────────────────── */

let hovered: Sprite | null = null
let pending: Sprite | null = null
let pendingTimer: number | null = null

/* ── 几何 ───────────────────────────────────────────────── */

function syncGeometry(): void {
  bandWidth = window.innerWidth
  // 轨道排班表：每格是一个 performance.now() 时刻，表示该轨道下一个词最早能出发的时间
  laneReadyAt = []
  for (let i = 0; i < settings.value.wordRainLanes; i++) laneReadyAt.push(0)
}

async function refreshLayout(): Promise<void> {
  syncGeometry()
  try {
    const l = await window.ganci.wordrainLayout()
    laneHeight = l.laneHeight
    bubbleHeight = l.bubbleHeight
  } catch {
    const fs = settings.value.wordRainFontSize
    laneHeight = Math.max(fs * 2.2, fs + 16)
  }
}

async function refreshWinPos(): Promise<void> {
  if (!isTauri) return
  try {
    const p = await getCurrentWindow().outerPosition()
    winPos = { x: p.x, y: p.y }
  } catch {
    /* 读不到位置就沿用上一次，最多悬停偏一点，不该阻塞渲染 */
  }
}

/* ── 样式 ───────────────────────────────────────────────── */

function colorForWord(index: number): string {
  const mode = settings.value.wordRainColorMode
  if (mode === 'solid') return settings.value.wordRainColor
  if (mode === 'random') {
    const pick = ACCENTS[index % ACCENTS.length]
    return pick.swatch
  }
  return accentPreset(settings.value.themeAccent).swatch
}

function fontStack(): string {
  const custom = settings.value.wordRainFontFamily.trim()
  if (custom) return `'${custom}', 'Segoe UI', 'Microsoft YaHei', system-ui, sans-serif`
  return "'Segoe UI', 'PingFang SC', 'Microsoft YaHei', system-ui, sans-serif"
}

function textShadow(): string {
  if (!settings.value.wordRainStroke) return '0 1px 4px rgb(0 0 0 / 0.28)'
  return [
    '-1px 0 0 rgb(0 0 0 / 0.55)',
    '1px 0 0 rgb(0 0 0 / 0.55)',
    '0 -1px 0 rgb(0 0 0 / 0.55)',
    '0 1px 0 rgb(0 0 0 / 0.55)',
    '0 2px 7px rgb(0 0 0 / 0.35)',
  ].join(', ')
}

function applyWordStyle(el: HTMLElement, index: number): void {
  el.style.fontSize = `${settings.value.wordRainFontSize}px`
  el.style.fontFamily = fontStack()
  el.style.color = colorForWord(index)
  el.style.opacity = String(settings.value.wordRainOpacity / 100)
  el.style.textShadow = textShadow()
}

/* ── 位置推算（不读 DOM，纯时间数学） ──────────────────── */

function elapsedOf(s: Sprite, now: number): number {
  let t = now - s.startedAt - s.pausedTotal
  if (s.pausedAt !== null) t -= now - s.pausedAt
  return Math.max(0, t)
}

function wordX(s: Sprite, now: number): number {
  const progress = Math.min(1, Math.max(0, elapsedOf(s, now) / s.duration))
  // 右→左：从窗口右缘外进，走到左缘外；左→右反过来
  return settings.value.wordRainDirection === 'rtl'
    ? bandWidth - progress * (bandWidth + s.width)
    : -s.width + progress * (bandWidth + s.width)
}

/* ── 取词 ───────────────────────────────────────────────── */

function liveCount(): number {
  return sprites.length
}

function pruneRecent(): void {
  const now = Date.now()
  for (const [id, at] of recent) {
    if (now - at > COOLDOWN_MS) recent.delete(id)
  }
}

async function fillPool(): Promise<void> {
  if (picking) return
  picking = true
  try {
    pruneRecent()
    const exclude = [...recent.keys()]
    const got = await window.ganci.wordrainPick(8, exclude)
    for (const w of got) {
      recent.set(w.id, Date.now())
    }
    pool.push(...got)
  } catch {
    /* 取词失败就等下一轮，不弹窗、不刷屏 */
  } finally {
    picking = false
  }
}

/* ── 生成 ───────────────────────────────────────────────── */

/**
 * 挑最早能出发的轨道。
 * 不能只看「哪条最久没用」——初始所有轨道时刻相同，同一个词会反复选中第一条，
 * 结果同批两个词从同一起点出发、完全重叠。
 */
function pickLane(): number {
  const lanes = Math.max(1, settings.value.wordRainLanes)
  let best = 0
  let bestAt = Infinity
  for (let i = 0; i < lanes; i++) {
    const at = laneReadyAt[i] ?? 0
    if (at < bestAt) {
      bestAt = at
      best = i
    }
  }
  return best
}

function spawnBatch(): void {
  if (disposed) return
  const maxLive = Math.max(1, settings.value.wordRainMaxLive)
  const room = maxLive - liveCount()
  if (room <= 0) return

  const want = Math.min(room, Math.max(1, settings.value.wordRainPerBatch))
  const batch: WordRainWord[] = []
  while (batch.length < want && pool.length) {
    const next = pool.shift()
    if (!next) break
    batch.push(next)
  }
  if (!batch.length) {
    void fillPool()
    return
  }

  const created: Sprite[] = []

  // 先建元素、设好除动画外的全部样式，再统一测量宽度，最后统一排班起跑；
  // 这样一批词只触发一次布局，也不会出现「用默认时长闪一下」的帧
  for (const word of batch) {
    const index = sprites.length + created.length
    const el = document.createElement('div')
    el.className = 'wr-word'
    el.dataset.dir = settings.value.wordRainDirection
    el.style.top = '0px'
    el.style.height = `${laneHeight}px`
    el.textContent = word.term
    applyWordStyle(el, index)
    el.addEventListener('click', () => onWordClick(word))
    view.value?.appendChild(el)
    created.push({
      el,
      word,
      lane: 0,
      top: 0,
      width: 0,
      duration: 0,
      startedAt: 0,
      pausedTotal: 0,
      pausedAt: null,
    })
  }

  for (const s of created) {
    s.width = s.el.offsetWidth
  }

  const speed = Math.max(10, settings.value.wordRainSpeed)
  const t0 = performance.now()
  for (const s of created) {
    // 排班而不是抢占：该轨道的下一空位在 laneReadyAt，
    // 同轨后车必须等前车走完「自身宽度 + 间距」才准出发，否则两词起点重合
    const lane = pickLane()
    const startAt = Math.max(t0, laneReadyAt[lane] ?? t0)
    const delay = Math.max(0, startAt - t0)
    laneReadyAt[lane] = startAt + ((s.width + LANE_GAP) / speed) * 1000

    s.lane = lane
    s.top = lane * laneHeight
    s.el.style.top = `${s.top}px`
    s.duration = ((bandWidth + s.width) / speed) * 1000
    // startedAt 含 delay：动画延迟期间词停在屏幕外，命中判定要按同一时间轴走
    s.startedAt = startAt
    s.el.style.animationDelay = `${delay}ms`
    s.el.style.animationDuration = `${s.duration}ms`
    s.el.style.animationName = s.el.dataset.dir === 'ltr' ? 'wr-drift-ltr' : 'wr-drift-rtl'
    s.el.addEventListener('animationend', () => removeSprite(s), { once: true })
    sprites.push(s)
  }
}

function removeSprite(s: Sprite): void {
  const i = sprites.indexOf(s)
  if (i >= 0) sprites.splice(i, 1)
  if (pending === s) cancelPending()
  if (hovered === s) releaseHover()
  s.el.remove()
}

/** 现在该不该投放。时段外、前台全屏、手动静默都走这里，不在各处零散判断 */
function blockedReason(): string | null {
  if (snoozeUntil > Date.now()) return 'snooze'
  if (settings.value.wordRainHideFullscreen && fullscreen) return 'fullscreen'
  if (
    settings.value.wordRainOnlyInWindow &&
    !inAnyWindow(Date.now(), settings.value.windows)
  ) {
    return 'window'
  }
  return null
}

function scheduleNext(): void {
  if (spawnTimer) window.clearTimeout(spawnTimer)
  const min = Math.max(1, settings.value.wordRainMinInterval) * 1000
  const max = Math.max(min, settings.value.wordRainMaxInterval * 1000)
  const delay = min + Math.random() * (max - min)
  spawnTimer = window.setTimeout(() => {
    spawnTimer = null
    // 节奏本身不能停：只是这次不投放，否则解除静默后还要重新等一轮首现
    if (!blockedReason()) void ensurePoolThenSpawn()
    scheduleNext()
  }, delay)
}

async function ensurePoolThenSpawn(): Promise<void> {
  // 所有投放都从这里过：时段外 / 全屏 / 静默一律在这里拦死，
  // 免得某个调用点漏判就把词硬飘出来
  if (blockedReason()) return
  if (pool.length === 0) await fillPool()
  if (blockedReason()) return
  spawnBatch()
}

function startGeneration(): void {
  // 首次延迟用 min(30s, 最大间隔)：间隔调短的人不该干等半分钟，
  // 但也不能一开窗就糊一脸
  const first = Math.min(FIRST_DELAY_MS, settings.value.wordRainMaxInterval * 1000)
  firstTimer = window.setTimeout(() => {
    firstTimer = null
    if (!blockedReason()) void ensurePoolThenSpawn()
    scheduleNext()
  }, first)
}

function stopGeneration(): void {
  if (spawnTimer) window.clearTimeout(spawnTimer)
  if (firstTimer) window.clearTimeout(firstTimer)
  spawnTimer = null
  firstTimer = null
}

function clearSprites(): void {
  cancelPending()
  releaseHover()
  for (const s of [...sprites]) {
    s.el.remove()
  }
  sprites.length = 0
}

/* ── 悬停 ───────────────────────────────────────────────── */

function setClickable(on: boolean): void {
  if (clickable.value === on) return
  clickable.value = on
  void window.ganci.wordrainClickable(on)
}

/** 全屏进/出：进就清场，出就立刻补一批，别让人干等一轮间隔 */
function onFullscreen(payload: { fullscreen: boolean }): void {
  fullscreen = payload.fullscreen
  if (!settings.value.wordRainHideFullscreen) return
  if (fullscreen) {
    clearSprites()
  } else {
    void ensurePoolThenSpawn()
  }
}

function onSnooze(payload: { until: number }): void {
  snoozeUntil = payload.until
  if (snoozeUntil > Date.now()) {
    clearSprites()
  } else {
    void ensurePoolThenSpawn()
  }
}

function onWordClick(word: WordRainWord): void {
  // 先把穿透还回去再跳，免得主窗口弹出后飘词带还卡着点击
  releaseHover()
  setClickable(false)
  void window.ganci.openMain(`/word/${encodeURIComponent(word.term)}`)
}

function cancelPending(): void {
  if (pendingTimer) window.clearTimeout(pendingTimer)
  pendingTimer = null
  pending = null
}

function activateHover(s: Sprite): void {
  const now = performance.now()
  s.pausedAt = now
  s.el.classList.add('is-paused')
  hovered = s

  const x = wordX(s, now)
  const centre = x + s.width / 2
  // 气泡最大 320px 宽，半宽按 160 留位，免得长释义在屏幕左右边缘被裁掉
  const half = Math.min(160, bandWidth / 2)
  bubbleX.value = Math.min(Math.max(centre, half), Math.max(half, bandWidth - half))
  bubbleY.value = Math.min(
    s.top + laneHeight + 2,
    Math.max(0, window.innerHeight - bubbleHeight - 2)
  )
  bubbleTerm.value = s.word.term
  bubblePhonetic.value = settings.value.wordRainShowPhonetic ? s.word.phonetic : ''
  bubbleMeaning.value = s.word.meaning
  bubbleVisible.value = true
  // 词停住了，用户很可能要点它：临时解除穿透，让浏览器能把 click 送到词条上
  setClickable(true)
}

function releaseHover(): void {
  const s = hovered
  hovered = null
  bubbleVisible.value = false
  setClickable(false)
  if (!s) return
  if (s.pausedAt !== null) {
    s.pausedTotal += performance.now() - s.pausedAt
    s.pausedAt = null
  }
  s.el.classList.remove('is-paused')
}

function hitTest(cx: number, cy: number, now: number): Sprite | null {
  for (const s of sprites) {
    if (cy < s.top - 2 || cy > s.top + laneHeight + 2) continue
    // 还在 animation-delay 里排队、停在屏幕外的词，眼睛看不见，也不该被命中
    if (elapsedOf(s, now) <= 0) continue
    const x = wordX(s, now)
    if (cx >= x - 4 && cx <= x + s.width + 4) return s
  }
  return null
}

function onCursor(pos: { x: number; y: number }): void {
  const now = performance.now()
  let cx: number
  let cy: number
  if (isTauri) {
    const dpr = window.devicePixelRatio || 1
    cx = (pos.x - winPos.x) / dpr
    cy = (pos.y - winPos.y) / dpr
  } else {
    cx = pos.x
    cy = pos.y
  }

  const hit = hitTest(cx, cy, now)

  if (!hit) {
    cancelPending()
    releaseHover()
    return
  }
  if (hit === hovered) return
  if (hit === pending) return

  cancelPending()
  releaseHover()
  pending = hit
  pendingTimer = window.setTimeout(() => {
    pendingTimer = null
    if (pending === hit && !disposed) {
      pending = null
      activateHover(hit)
    }
  }, Math.max(0, settings.value.wordRainHoverDelay))
}

/* ── 设置联动 ───────────────────────────────────────────── */

function restart(): void {
  stopGeneration()
  clearSprites()
  pool = []
  void refreshLayout().then(() => {
    if (disposed) return
    startGeneration()
  })
}

/** 只影响外观的项：改在飞的词上，不用把它们全清掉重来 */
function restyleSprites(): void {
  sprites.forEach((s, i) => applyWordStyle(s.el, i))
  if (hovered) {
    bubblePhonetic.value = settings.value.wordRainShowPhonetic ? hovered.word.phonetic : ''
  }
}

watch(
  () => [
    settings.value.wordRainFontSize,
    settings.value.wordRainLanes,
    settings.value.wordRainTopOffset,
    settings.value.wordRainSpeed,
    settings.value.wordRainDirection,
    settings.value.wordRainMinInterval,
    settings.value.wordRainMaxInterval,
    settings.value.wordRainPerBatch,
    settings.value.wordRainMaxLive,
    settings.value.wordRainSource,
    settings.value.wordRainDisplay,
  ],
  () => restart()
)

// 这两个不改变已有词的样式，只决定之后还投不投放；打开时如果正被拦，顺手清场
watch(
  () => [settings.value.wordRainOnlyInWindow, settings.value.wordRainHideFullscreen],
  () => {
    if (blockedReason()) clearSprites()
  }
)

watch(
  () => [
    settings.value.wordRainColorMode,
    settings.value.wordRainColor,
    settings.value.wordRainOpacity,
    settings.value.wordRainStroke,
    settings.value.wordRainFontFamily,
    settings.value.themeAccent,
    settings.value.wordRainShowPhonetic,
  ],
  restyleSprites
)

/* ── 生命周期 ───────────────────────────────────────────── */

function onResize(): void {
  syncGeometry()
}

/** 只看飘词相关的字段：data:changed 也会因复习、导入等无关操作触发，别让它们把词清空 */
function rainSignature(s: Settings): string {
  return [
    s.wordRainFontSize,
    s.wordRainLanes,
    s.wordRainTopOffset,
    s.wordRainSpeed,
    s.wordRainDirection,
    s.wordRainMinInterval,
    s.wordRainMaxInterval,
    s.wordRainPerBatch,
    s.wordRainMaxLive,
    s.wordRainColorMode,
    s.wordRainColor,
    s.wordRainOpacity,
    s.wordRainStroke,
    s.wordRainFontFamily,
    s.wordRainShowPhonetic,
    s.wordRainHoverDelay,
    s.wordRainSource,
    s.wordRainDisplay,
    s.wordRainOnlyInWindow,
    s.wordRainHideFullscreen,
    s.themeAccent,
  ].join('|')
}

async function pullSettings(): Promise<void> {
  try {
    const bundle = await window.ganci.settingsAll()
    if (rainSignature(bundle.settings) !== rainSignature(settings.value)) {
      settings.value = bundle.settings
    }
  } catch {
    /* 拉取失败就维持现状，下一轮再看 */
  }
}

onMounted(async () => {
  document.documentElement.dataset.window = 'wordrain'
  try {
    const bundle = await window.ganci.settingsAll()
    settings.value = bundle.settings
  } catch {
    /* 读不到设置就用默认值跑，总比空白一条带子强 */
  }

  await refreshLayout()
  void refreshWinPos()
  winPosTimer = window.setInterval(() => void refreshWinPos(), 3000)

  unlistenCursor = window.ganci.onWordRainCursor(onCursor)
  unlistenData = window.ganci.onDataChanged(() => void pullSettings())
  unlistenFullscreen = window.ganci.onWordRainFullscreen(onFullscreen)
  unlistenSnooze = window.ganci.onWordRainSnooze(onSnooze)

  // 窗口可能是被重新打开的：先问一次当前是不是全屏 / 静默中，别一上来就往外飘
  try {
    const st = await window.ganci.wordrainState()
    fullscreen = st.fullscreen
    snoozeUntil = st.snoozeUntil
  } catch {
    /* 查不到就按"没有限制"处理，最多早飘一会儿 */
  }

  if (!isTauri) {
    // 浏览器预览没有后端光标推送，用本地鼠标兜底，方便调样式
    window.addEventListener('mousemove', onLocalMove)
  }
  window.addEventListener('resize', onResize)

  startGeneration()
})

function onLocalMove(e: MouseEvent): void {
  onCursor({ x: e.clientX, y: e.clientY })
}

onBeforeUnmount(() => {
  disposed = true
  stopGeneration()
  clearSprites()
  if (winPosTimer) window.clearInterval(winPosTimer)
  unlistenCursor?.()
  unlistenData?.()
  unlistenFullscreen?.()
  unlistenSnooze?.()
  // 退出前把穿透还回去，避免下一次开窗带着"可点击"状态
  if (clickable.value) void window.ganci.wordrainClickable(false)
  window.removeEventListener('mousemove', onLocalMove)
  window.removeEventListener('resize', onResize)
  delete document.documentElement.dataset.window
})
</script>

<template>
  <div
    ref="view"
    class="wr-stage"
    :class="{ 'is-clickable': clickable }"
    aria-hidden="true"
  >
    <div
      v-if="bubbleVisible"
      class="wr-bubble"
      :style="{ left: `${bubbleX}px`, top: `${bubbleY}px` }"
    >
      <span class="wr-bubble-term">{{ bubbleTerm }}</span>
      <span v-if="bubblePhonetic" class="wr-bubble-phonetic">{{ bubblePhonetic }}</span>
      <span class="wr-bubble-meaning">{{ bubbleMeaning }}</span>
    </div>
  </div>
</template>

<style scoped>
.wr-stage {
  position: relative;
  height: 100%;
  width: 100%;
  overflow: hidden;
  background: transparent;
}

.wr-bubble {
  position: absolute;
  z-index: 10;
  display: flex;
  max-width: 320px;
  flex-direction: column;
  gap: 2px;
  border-radius: 8px;
  padding: 7px 11px;
  background: rgb(18 22 34 / 0.92);
  box-shadow: 0 6px 20px rgb(0 0 0 / 0.35);
  color: #f2f5ff;
  transform: translateX(-50%);
  pointer-events: none;
}

.wr-bubble-term {
  font-size: 14px;
  font-weight: 600;
  letter-spacing: 0.01em;
}

.wr-bubble-phonetic {
  font-size: 11px;
  opacity: 0.72;
}

.wr-bubble-meaning {
  font-size: 12px;
  line-height: 1.45;
  opacity: 0.9;
  white-space: normal;
  word-break: break-word;
}
</style>

<!-- 动态创建的词条拿不到 scoped 的 data-v 属性，这部分必须是全局样式 -->
<style>
.wr-word {
  position: absolute;
  left: 0;
  display: flex;
  align-items: center;
  padding: 0 6px;
  white-space: nowrap;
  will-change: transform;
  animation-timing-function: linear;
  /* 必须是 both 而不是 forwards：排队的词要靠 backwards 在 delay 期间就停在起始帧（屏幕外），
     否则左→右方向会先在屏幕左边原地冒出来一个字，然后才开始动 */
  animation-fill-mode: both;
  animation-iteration-count: 1;
  pointer-events: none;
  user-select: none;
}

.wr-word[data-dir='rtl'] {
  left: 100%;
}

/* 暂停停在当前像素位置：animation-play-state 冻结，不重置 transform */
.wr-word.is-paused {
  animation-play-state: paused;
}

/* 悬停命中期间窗口临时解除穿透，只有这时词条才需要接鼠标 */
.wr-stage.is-clickable .wr-word {
  pointer-events: auto;
  cursor: pointer;
}

@keyframes wr-drift-rtl {
  from {
    transform: translateX(0);
  }
  to {
    transform: translateX(calc(-100vw - 100%));
  }
}

@keyframes wr-drift-ltr {
  from {
    transform: translateX(-100%);
  }
  to {
    transform: translateX(100vw);
  }
}
</style>
