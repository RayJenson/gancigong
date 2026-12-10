<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import type Hls from 'hls.js'
import { NIcon } from 'naive-ui'
import {
  CameraOutline,
  CloseOutline,
  ContractOutline,
  ExpandOutline,
  PauseOutline,
  PlayOutline,
  SettingsOutline,
  VolumeHighOutline,
  VolumeMuteOutline,
} from '@vicons/ionicons5'
import type { ContextSourceType } from '@shared/types'

const props = defineProps<{
  sourceType: ContextSourceType
  source: string
  /** gancimedia 取流代理的基地址，由后端给出（Windows 与 macOS/Linux 写法不同） */
  proxyBase: string
  /** 画面上的字幕：当前句 + 整句译文 + 逐词释义（带逐词时间轴时才有 startMs / endMs） */
  caption: {
    en: string
    zh: string
    tokens: { text: string; gloss: string; startMs: number | null; endMs: number | null }[]
  } | null
  showCaption: boolean
  /** 字幕延迟（毫秒）：正数 = 字幕整体延后，逐词高亮要跟着一起挪 */
  subtitleOffsetMs?: number
}>()

const emit = defineEmits<{
  (e: 'time', seconds: number): void
  /** 更细的播放时刻（毫秒），约 50ms 一次：字幕面板的逐词高亮靠它 */
  (e: 'tick', ms: number): void
  (e: 'ready', duration: number): void
  (e: 'error', message: string): void
  (e: 'shot', payload: { ok: boolean; path: string; message: string }): void
  /** 字幕总开关：和工具栏「画面字幕」同一个状态 */
  (e: 'caption-toggle', on: boolean): void
  /** 字幕显示模式变了（英+释义 需要上层补拉逐词简注） */
  (e: 'caption-mode', mode: CaptionMode): void
}>()

type CaptionMode = 'en' | 'zh' | 'en-zh' | 'en-gloss'

const CAPTION_MODES: { value: CaptionMode; label: string }[] = [
  { value: 'en-zh', label: '英+中' },
  { value: 'en-gloss', label: '英+释义' },
  { value: 'en', label: '仅英文' },
  { value: 'zh', label: '仅中文' },
]

type Mode = 'none' | 'local' | 'remote' | 'hls' | 'youtube' | 'bilibili'

const YOUTUBE_RE = /(?:youtube\.com\/(?:watch\?v=|embed\/|shorts\/)|youtu\.be\/)([A-Za-z0-9_-]{6,})/
const BILI_RE = /bilibili\.com\/video\/(BV[A-Za-z0-9]+)/
const BILI_SHORT_RE = /b23\.tv|bili2233\.cn/
const HLS_RE = /\.m3u8(?:$|[?#])/i

const videoEl = ref<HTMLVideoElement | null>(null)
const shellEl = ref<HTMLElement | null>(null)
const trackEl = ref<HTMLElement | null>(null)
const loading = ref(false)
const errorText = ref('')

const playing = ref(false)
const currentSec = ref(0)
const duration = ref(0)
const bufferedSec = ref(0)
const seeking = ref(false)
const seekRatio = ref(0)

const savedRate = Number(localStorage.getItem('ganci.player-rate') ?? '1')
const rate = ref(Number.isFinite(savedRate) && savedRate > 0 ? savedRate : 1)
const savedVol = Number(localStorage.getItem('ganci.player-volume') ?? '1')
const volume = ref(Number.isFinite(savedVol) ? Math.min(1, Math.max(0, savedVol)) : 1)
const muted = ref(false)
const fullscreen = ref(false)
/** 控制条是否展示 */
const controlsShown = ref(true)
/** 倍速菜单是否展开 */
const rateOpen = ref(false)

/** 字幕设置：显示模式 / 字号 / 背景色与透明度 / 退出全屏关字幕，都记在本地 */
const savedMode = localStorage.getItem('ganci.cap-mode')
const capMode = ref<CaptionMode>(
  savedMode && CAPTION_MODES.some((m) => m.value === savedMode)
    ? (savedMode as CaptionMode)
    : 'en-zh'
)
const savedSize = Number(localStorage.getItem('ganci.cap-size') ?? '21')
const capSize = ref(Number.isFinite(savedSize) ? Math.min(32, Math.max(14, savedSize)) : 21)
const capBg = ref(localStorage.getItem('ganci.cap-bg') ?? '#000000')
const savedAlpha = Number(localStorage.getItem('ganci.cap-alpha') ?? '0.35')
const capAlpha = ref(Number.isFinite(savedAlpha) ? Math.min(0.8, Math.max(0, savedAlpha)) : 0.35)
const exitFsOff = ref(localStorage.getItem('ganci.cap-exit-fs') === '1')
/** 齿轮菜单 / 字幕设置面板 */
const gearOpen = ref(false)
const capPanel = ref(false)

let hls: Hls | null = null
let hlsMod: typeof import('hls.js') | null = null
let hideTimer = 0
let fsTimer = 0

const RATES = [0.5, 0.75, 1, 1.25, 1.5, 1.75, 2]

const mode = computed<Mode>(() => {
  const src = props.source.trim()
  if (props.sourceType === 'none' || !src) return 'none'
  if (props.sourceType === 'url') {
    if (YOUTUBE_RE.test(src)) return 'youtube'
    if (BILI_RE.test(src)) return 'bilibili'
    if (BILI_SHORT_RE.test(src)) return 'bilibili'
    if (HLS_RE.test(src)) return 'hls'
    return 'remote'
  }
  if (HLS_RE.test(src)) return 'hls'
  return 'local'
})

const isVideo = computed(() => mode.value === 'local' || mode.value === 'remote' || mode.value === 'hls')

const playUrl = computed(() => {
  const src = props.source.trim()
  if (!src) return ''
  if (mode.value === 'remote') return src
  // 本地文件和 m3u8 都走自定义协议：本地要 Range 才能拖进度，m3u8 要绕开跨域
  const base = props.proxyBase || 'http://gancimedia.localhost/'
  return `${base.replace(/\/+$/, '')}/raw?u=${encodeURIComponent(src)}`
})

const embedUrl = computed(() => {
  const src = props.source.trim()
  if (mode.value === 'youtube') {
    const id = src.match(YOUTUBE_RE)?.[1]
    return id ? `https://www.youtube-nocookie.com/embed/${id}` : ''
  }
  if (mode.value === 'bilibili') {
    const bv = src.match(BILI_RE)?.[1]
    return bv
      ? `https://player.bilibili.com/player.html?bvid=${bv}&autoplay=0&high_quality=1&danmaku=0`
      : ''
  }
  return ''
})

const iframeNote = computed(() => {
  if (mode.value === 'youtube' || mode.value === 'bilibili') {
    return '第三方平台播放器读不到播放进度，字幕没法自动跟随，请手动对照。'
  }
  return ''
})

const playedPct = computed(() => {
  if (seeking.value) return seekRatio.value * 100
  if (!duration.value) return 0
  return Math.min(100, (currentSec.value / duration.value) * 100)
})

const bufferedPct = computed(() => {
  if (!duration.value) return 0
  return Math.min(100, (bufferedSec.value / duration.value) * 100)
})

const controlsHidden = computed(() => !controlsShown.value)

/** 「退出全屏时关闭字幕」= 非全屏就不铺字幕（全屏才看），首次进页面也按这条走 */
const captionSuppressed = computed(() => exitFsOff.value && !fullscreen.value)

const timeText = computed(() => `${fmt(currentSec.value)} / ${fmt(duration.value)}`)

/* ---------------- 逐词高亮用的细粒度时钟 ---------------- */

/**
 * 视频自己的时刻（毫秒），约 50ms 刷一次。
 * timeupdate 只有 4Hz，一个词才两三百毫秒，靠它高亮会一顿一顿的。
 */
const frameMs = ref(0)
let rafId = 0
let lastTickAt = 0

function clockTick(): void {
  rafId = window.requestAnimationFrame(clockTick)
  const el = videoEl.value
  if (!el || el.paused || document.hidden) return
  const now = performance.now()
  if (now - lastTickAt < 50) return
  lastTickAt = now
  frameMs.value = el.currentTime * 1000
  emit('tick', frameMs.value)
}

/** 暂停、拖动、加载完都补一拍，别让高亮停在旧位置 */
function pokeClock(): void {
  const el = videoEl.value
  frameMs.value = (el?.currentTime ?? 0) * 1000
  emit('tick', frameMs.value)
}

/** 逐词高亮的三种状态：还没念到（无）/ 正在念 / 已经念过 */
function wordState(index: number): Record<string, boolean> | null {
  const token = props.caption?.tokens[index]
  if (!token || token.startMs == null) return null
  const ms = frameMs.value - (props.subtitleOffsetMs ?? 0)
  if (ms < token.startMs) return null
  if (token.endMs != null && ms >= token.endMs) return { 'is-said': true }
  return { 'is-current': true }
}

/** 截图时烧进画面的高亮：取此刻念到第几个词 */
function currentWordIndex(): number {
  const tokens = props.caption?.tokens ?? []
  const ms = (videoEl.value?.currentTime ?? 0) * 1000 - (props.subtitleOffsetMs ?? 0)
  let hit = -1
  for (let i = 0; i < tokens.length; i += 1) {
    const s = tokens[i].startMs
    if (s != null && s <= ms) hit = i
  }
  return hit
}

function hexToRgb(hex: string): [number, number, number] {
  const m = /^#?([0-9a-f]{6})$/i.exec(hex.trim())
  if (!m) return [0, 0, 0]
  const n = Number.parseInt(m[1], 16)
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255]
}

/** 字号、背景色/透明度通过 CSS 变量喂给字幕层，截图时也按同一套设置画 */
const capStyle = computed(() => {
  const [r, g, b] = hexToRgb(capBg.value)
  return {
    '--cap-size': `${capSize.value}px`,
    '--cap-bg': `rgba(${r}, ${g}, ${b}, ${capAlpha.value})`,
  }
})

function fmt(seconds: number): string {
  const total = Number.isFinite(seconds) ? Math.max(0, Math.floor(seconds)) : 0
  const m = Math.floor(total / 60)
  const s = total % 60
  return `${m}:${String(s).padStart(2, '0')}`
}

function friendlyHlsError(details: string): string {
  switch (details) {
    case 'manifestLoadError':
      return '播放列表加载失败：地址失效，或对方做了防盗链。'
    case 'manifestParsingError':
      return '播放列表格式不对，可能不是标准 m3u8。'
    case 'levelLoadError':
    case 'fragLoadError':
      return '视频分片加载失败，网络中断或分片地址不可用。'
    case 'bufferAppendError':
      return '当前 WebView 解不了这个编码（HEVC / AC-3 之类），换 H.264 的源试试。'
    default:
      return details ? `HLS 播放失败：${details}` : 'HLS 播放失败。'
  }
}

function destroy(): void {
  if (hls) {
    hls.destroy()
    hls = null
  }
  const el = videoEl.value
  if (el) {
    el.removeAttribute('src')
    try {
      el.load()
    } catch {
      /* 忽略：窗口正在销毁时会抛 */
    }
  }
  loading.value = false
  playing.value = false
  currentSec.value = 0
  duration.value = 0
  bufferedSec.value = 0
}

async function mountPlayer(): Promise<void> {
  destroy()
  errorText.value = ''
  if (!isVideo.value) return
  await nextTick()
  const el = videoEl.value
  if (!el) return

  el.playbackRate = rate.value
  el.volume = volume.value
  el.muted = muted.value
  // 本地/代理流带 CORS 头，开 anonymous 才能把画面画进 canvas 做截图；
  // 远端直链不一定给 CORS，就别开，否则连播都播不了（截图会走 catch 提示跨域）
  el.crossOrigin = mode.value === 'local' || mode.value === 'hls' ? 'anonymous' : null

  if (mode.value === 'hls') {
    if (el.canPlayType('application/vnd.apple.mpegurl')) {
      el.src = playUrl.value
      return
    }
    loading.value = true
    try {
      hlsMod = hlsMod ?? (await import('hls.js'))
      const Ctor = hlsMod.default
      if (!Ctor.isSupported()) {
        loading.value = false
        errorText.value = '当前 WebView 不支持 MSE，HLS 播不了。'
        return
      }
      hls = new Ctor({ enableWorker: true })
      hls.on(Ctor.Events.MANIFEST_PARSED, () => {
        loading.value = false
      })
      hls.on(Ctor.Events.ERROR, (_event: unknown, data: { fatal?: boolean; details?: string }) => {
        if (!data?.fatal) return
        loading.value = false
        errorText.value = friendlyHlsError(data.details ?? '')
        emit('error', errorText.value)
      })
      hls.loadSource(playUrl.value)
      hls.attachMedia(el)
    } catch {
      loading.value = false
      errorText.value = 'HLS 播放组件加载失败。'
    }
    return
  }

  el.src = playUrl.value
}

/* ---------------- 播放控制 ---------------- */

async function togglePlay(): Promise<void> {
  const el = videoEl.value
  if (!el) return
  if (el.paused) {
    try {
      await el.play()
    } catch {
      /* 自动播放被拦时用户再点一次即可 */
    }
  } else {
    el.pause()
  }
}

function onVideoClick(): void {
  shellEl.value?.focus()
  void togglePlay()
}

function onTimeUpdate(): void {
  const el = videoEl.value
  if (!el) return
  currentSec.value = el.currentTime
  emit('time', el.currentTime)
  pokeClock()
}

function onLoaded(): void {
  const el = videoEl.value
  if (!el) return
  duration.value = Number.isFinite(el.duration) ? el.duration : 0
  el.playbackRate = rate.value
  onProgress()
  emit('ready', duration.value)
}

function onProgress(): void {
  const el = videoEl.value
  if (!el || !el.buffered.length) return
  bufferedSec.value = el.buffered.end(el.buffered.length - 1)
}

function onVolumeChange(ev: Event): void {
  const el = ev.target as HTMLVideoElement
  volume.value = el.volume
  muted.value = el.muted
}

function onRateChange(ev: Event): void {
  const el = ev.target as HTMLVideoElement
  rate.value = el.playbackRate
}

function onVideoError(): void {
  if (mode.value === 'hls') return
  errorText.value =
    '这个视频播不了：WebView 只认 MP4（H.264）/ WebM / OGG，MKV、AVI 或 HEVC 编码都不行。'
  emit('error', errorText.value)
}

function seek(ms: number): void {
  const el = videoEl.value
  if (!el) return
  el.currentTime = Math.max(0, ms / 1000)
  pokeClock()
}

function currentTime(): number {
  return videoEl.value?.currentTime ?? 0
}

function onKeydown(ev: KeyboardEvent): void {
  // 焦点在控制条按钮上时，别抢人家的空格/回车
  if ((ev.target as HTMLElement | null)?.closest('.controls')) return
  switch (ev.key) {
    case ' ':
      ev.preventDefault()
      void togglePlay()
      break
    case 'ArrowLeft':
      ev.preventDefault()
      seek(currentTime() * 1000 - 5000)
      break
    case 'ArrowRight':
      ev.preventDefault()
      seek(currentTime() * 1000 + 5000)
      break
    case 'm':
    case 'M':
      toggleMute()
      break
    case 'f':
    case 'F':
      void toggleFullscreen()
      break
    default:
      break
  }
}

/* ---------------- 进度条 ---------------- */

function ratioAt(ev: PointerEvent): number {
  const el = trackEl.value
  if (!el) return 0
  const rect = el.getBoundingClientRect()
  if (!rect.width) return 0
  return Math.min(1, Math.max(0, (ev.clientX - rect.left) / rect.width))
}

function onTrackDown(ev: PointerEvent): void {
  if (!duration.value) return
  seeking.value = true
  seekRatio.value = ratioAt(ev)
  ;(ev.currentTarget as HTMLElement).setPointerCapture(ev.pointerId)
}

function onTrackMove(ev: PointerEvent): void {
  if (!seeking.value) return
  seekRatio.value = ratioAt(ev)
}

function onTrackUp(ev: PointerEvent): void {
  if (!seeking.value) return
  const ratio = ratioAt(ev)
  seeking.value = false
  const el = videoEl.value
  if (el && duration.value) el.currentTime = ratio * duration.value
  pokeClock()
}

/* ---------------- 音量 / 倍速 / 全屏 ---------------- */

function toggleMute(): void {
  const el = videoEl.value
  if (!el) return
  el.muted = !el.muted
}

function onVolumeInput(ev: Event): void {
  const el = videoEl.value
  if (!el) return
  const v = Number((ev.target as HTMLInputElement).value)
  el.volume = v
  if (v > 0) el.muted = false
  localStorage.setItem('ganci.player-volume', String(v))
}

function setRate(value: number): void {
  const el = videoEl.value
  rate.value = value
  if (el) el.playbackRate = value
  rateOpen.value = false
  localStorage.setItem('ganci.player-rate', String(value))
}

function onDocPointer(ev: PointerEvent): void {
  const target = ev.target as HTMLElement | null
  if (!target?.closest('.rate')) rateOpen.value = false
  if (!target?.closest('.gear')) gearOpen.value = false
  if (!target?.closest('.cap-panel')) capPanel.value = false
}

async function toggleFullscreen(): Promise<void> {
  const el = shellEl.value
  if (!el) return
  try {
    if (document.fullscreenElement) await document.exitFullscreen()
    else await el.requestFullscreen()
  } catch {
    /* 用户拒绝或平台不支持，保持原样 */
  }
}

function onFsChange(): void {
  // WebView2 在全屏切换时可能连续发几次事件，等一拍再按最终状态处理
  window.clearTimeout(fsTimer)
  fsTimer = window.setTimeout(() => {
    fullscreen.value = document.fullscreenElement === shellEl.value
  }, 80)
}

/* ---------------- 设置面板 ---------------- */

function toggleGear(): void {
  gearOpen.value = !gearOpen.value
  if (gearOpen.value) capPanel.value = false
}

function openCaptionPanel(): void {
  gearOpen.value = false
  capPanel.value = true
}

/** 面板顶部的总开关：关掉后所有字幕设置都收起来，画面也不再铺字幕 */
function emitCaptionToggle(): void {
  emit('caption-toggle', !props.showCaption)
}

/* ---------------- 控制条显隐（字幕会跟着上下让位） ---------------- */

function clearHide(): void {
  window.clearTimeout(hideTimer)
}

/** 播放中才自动收起；暂停、拖进度、菜单/设置面板开着时一直留着 */
function scheduleHide(delay = 3000): void {
  clearHide()
  if (!playing.value || seeking.value || rateOpen.value || gearOpen.value || capPanel.value) return
  hideTimer = window.setTimeout(() => {
    if (!playing.value || seeking.value || rateOpen.value || gearOpen.value || capPanel.value) return
    controlsShown.value = false
  }, delay)
}

function showControls(): void {
  controlsShown.value = true
  scheduleHide()
}

function onShellMove(): void {
  showControls()
}

function onShellEnter(): void {
  controlsShown.value = true
  clearHide()
}

function onShellLeave(): void {
  // 非全屏：鼠标离开播放器就立刻收起，别占着画面
  if (fullscreen.value) return
  clearHide()
  controlsShown.value = false
  // 顺手把挂在控制条上的小菜单关掉，不然回来时会自己再弹出来
  gearOpen.value = false
  rateOpen.value = false
}

/* ---------------- 截图（把字幕一起烧进去） ---------------- */

function wrapEn(ctx: CanvasRenderingContext2D, text: string, maxWidth: number): string[] {
  const words = text.split(/\s+/).filter(Boolean)
  const lines: string[] = []
  let cur = ''
  for (const word of words) {
    const next = cur ? `${cur} ${word}` : word
    if (cur && ctx.measureText(next).width > maxWidth) {
      lines.push(cur)
      cur = word
    } else {
      cur = next
    }
  }
  if (cur) lines.push(cur)
  return lines
}

function wrapZh(ctx: CanvasRenderingContext2D, text: string, maxWidth: number): string[] {
  const lines: string[] = []
  let cur = ''
  for (const ch of text) {
    const next = cur + ch
    if (cur && ctx.measureText(next).width > maxWidth) {
      lines.push(cur)
      cur = ch
    } else {
      cur = next
    }
  }
  if (cur) lines.push(cur)
  return lines
}

interface CaptionWord {
  text: string
  gloss: string
  w: number
  /** 在 tokens 里的下标，逐词高亮要按它着色 */
  idx: number
}

/** 英 + 逐词释义的截图排版：每个词一列，按可用宽度自动折行，整行居中 */
function drawGlossCaption(
  ctx: CanvasRenderingContext2D,
  tokens: { text: string; gloss: string }[],
  w: number,
  h: number,
  base: number,
  bgFill: string,
  activeIdx: number
): void {
  const enSize = Math.max(14, Math.round(base * 0.92))
  const zhSize = Math.max(10, Math.round(base * 0.5))
  const gap = Math.round(enSize * 0.6)
  const maxWidth = w * 0.86
  const enFont = `700 ${enSize}px "Segoe UI", "Microsoft YaHei", system-ui, sans-serif`
  const zhFont = `600 ${zhSize}px "Microsoft YaHei", "PingFang SC", system-ui, sans-serif`

  const items: CaptionWord[] = tokens.map((t, idx) => {
    ctx.font = enFont
    const ew = ctx.measureText(t.text).width
    ctx.font = zhFont
    const zw = t.gloss ? ctx.measureText(t.gloss).width : 0
    return { text: t.text, gloss: t.gloss, w: Math.max(ew, zw), idx }
  })

  const rows: CaptionWord[][] = []
  let row: CaptionWord[] = []
  let rowWidth = 0
  for (const item of items) {
    const add = row.length ? gap + item.w : item.w
    if (row.length && rowWidth + add > maxWidth) {
      rows.push(row)
      row = [item]
      rowWidth = item.w
    } else {
      row.push(item)
      rowWidth += add
    }
  }
  if (row.length) rows.push(row)

  const enLead = Math.round(enSize * 1.4)
  const zhLead = Math.round(zhSize * 1.4)
  const rowGap = Math.round(zhSize * 0.3)
  const totalH = rows.length * (enLead + zhLead) + (rows.length - 1) * rowGap
  let y = h - Math.round(h * 0.11) - totalH

  const rowWidths = rows.map(
    (line) => line.reduce((sum, it) => sum + it.w, 0) + gap * (line.length - 1)
  )
  const widest = rowWidths.length ? Math.max(...rowWidths) : 0
  const padX = Math.round(base * 0.55)
  const padY = Math.round(base * 0.35)

  if (bgFill) {
    ctx.save()
    ctx.shadowColor = 'transparent'
    ctx.fillStyle = bgFill
    ctx.beginPath()
    ctx.roundRect(
      (w - widest) / 2 - padX,
      y - padY,
      widest + padX * 2,
      totalH + padY * 2,
      Math.round(base * 0.35)
    )
    ctx.fill()
    ctx.restore()
  }

  ctx.textAlign = 'center'
  ctx.textBaseline = 'top'
  ctx.shadowColor = 'rgba(0, 0, 0, .9)'
  ctx.shadowBlur = Math.max(6, Math.round(base * 0.5))
  ctx.shadowOffsetY = Math.max(1, Math.round(base * 0.06))

  for (const line of rows) {
    const lineWidth = line.reduce((sum, it) => sum + it.w, 0) + gap * (line.length - 1)
    let x = (w - lineWidth) / 2
    for (const item of line) {
      const cx = x + item.w / 2
      // 和屏幕上的逐词高亮保持一致：念过的暗、正在念的挑出来
      const said = activeIdx >= 0 && item.idx < activeIdx
      const current = activeIdx >= 0 && item.idx === activeIdx
      ctx.font = enFont
      ctx.fillStyle = current ? '#ffd479' : said ? 'rgba(255, 255, 255, .42)' : '#fff'
      ctx.fillText(item.text, cx, y)
      if (item.gloss) {
        ctx.font = zhFont
        ctx.fillStyle = current
          ? 'rgba(255, 212, 121, .9)'
          : said
            ? 'rgba(255, 255, 255, .3)'
            : 'rgba(255, 255, 255, .8)'
        ctx.fillText(item.gloss, cx, y + enLead)
      }
      x += item.w + gap
    }
    y += enLead + zhLead + rowGap
  }
}

function drawCaption(ctx: CanvasRenderingContext2D, w: number, h: number): void {
  const cap = props.caption
  if (!props.showCaption || captionSuppressed.value || !cap?.en) return

  // 截图按屏幕上实际显示的模式画：改了字号/底色，烧进图的字幕也跟着变
  const scale = capSize.value / 21
  const base = Math.max(16, Math.round(h * 0.043)) * scale
  const [br, bg, bb] = hexToRgb(capBg.value)
  const bgFill = capAlpha.value > 0.01 ? `rgba(${br}, ${bg}, ${bb}, ${capAlpha.value})` : ''

  if (capMode.value === 'en-gloss' && cap.tokens.length) {
    drawGlossCaption(ctx, cap.tokens, w, h, base, bgFill, currentWordIndex())
    return
  }

  const zhOnly = capMode.value === 'zh' && Boolean(cap.zh)
  const withZh = (capMode.value === 'en-zh' || capMode.value === 'zh') && Boolean(cap.zh)
  const enSize = zhOnly ? 0 : Math.round(base)
  const zhSize = Math.round(base * (zhOnly ? 0.92 : 0.76))
  const enLead = Math.round(enSize * 1.34)
  const zhLead = Math.round(zhSize * 1.42)
  const maxWidth = w - Math.round(w * 0.07) * 2

  ctx.textAlign = 'center'
  ctx.textBaseline = 'top'

  let enLines: string[] = []
  if (enSize) {
    ctx.font = `700 ${enSize}px "Segoe UI", "Microsoft YaHei", system-ui, sans-serif`
    enLines = wrapEn(ctx, cap.en, maxWidth).slice(0, 3)
  }

  let zhLines: string[] = []
  if (withZh) {
    ctx.font = `600 ${zhSize}px "Microsoft YaHei", "PingFang SC", system-ui, sans-serif`
    zhLines = wrapZh(ctx, cap.zh, maxWidth).slice(0, 3)
  }

  const enBlock = enLines.length * enLead
  const zhBlock = zhLines.length ? zhLines.length * zhLead : 0
  const zhGap = zhLines.length ? Math.round(zhSize * 0.35) : 0
  let y = h - Math.round(h * 0.11) - enBlock - zhBlock
  const startY = y

  // 背景块：宽度取最长的一行，居中垫在文字后面
  if (bgFill) {
    let textWidth = 0
    if (enLines.length) {
      ctx.font = `700 ${enSize}px "Segoe UI", "Microsoft YaHei", system-ui, sans-serif`
      textWidth = Math.max(textWidth, ...enLines.map((line) => ctx.measureText(line).width))
    }
    if (zhLines.length) {
      ctx.font = `600 ${zhSize}px "Microsoft YaHei", "PingFang SC", system-ui, sans-serif`
      textWidth = Math.max(textWidth, ...zhLines.map((line) => ctx.measureText(line).width))
    }
    const padX = Math.round(base * 0.55)
    const padY = Math.round(base * 0.35)
    ctx.save()
    ctx.shadowColor = 'transparent'
    ctx.fillStyle = bgFill
    ctx.beginPath()
    ctx.roundRect(
      (w - textWidth) / 2 - padX,
      startY - padY,
      textWidth + padX * 2,
      enBlock + zhBlock + zhGap + padY * 2,
      Math.round(base * 0.35)
    )
    ctx.fill()
    ctx.restore()
  }

  ctx.shadowColor = 'rgba(0, 0, 0, .9)'
  ctx.shadowBlur = Math.max(6, Math.round(base * 0.55))
  ctx.shadowOffsetY = Math.max(1, Math.round(base * 0.08))

  ctx.fillStyle = '#fff'
  ctx.font = `700 ${enSize}px "Segoe UI", "Microsoft YaHei", system-ui, sans-serif`
  for (const line of enLines) {
    ctx.fillText(line, w / 2, y)
    y += enLead
  }

  if (zhLines.length) {
    y += zhGap
    ctx.fillStyle = 'rgba(255, 255, 255, .92)'
    ctx.font = `600 ${zhSize}px "Microsoft YaHei", "PingFang SC", system-ui, sans-serif`
    for (const line of zhLines) {
      ctx.fillText(line, w / 2, y)
      y += zhLead
    }
  }
}

async function screenshot(): Promise<void> {
  const el = videoEl.value
  if (!el || !el.videoWidth) {
    emit('shot', { ok: false, path: '', message: '画面还没准备好，稍等一下再截。' })
    return
  }
  try {
    const w = el.videoWidth
    const h = el.videoHeight
    const canvas = document.createElement('canvas')
    canvas.width = w
    canvas.height = h
    const ctx = canvas.getContext('2d')
    if (!ctx) throw new Error('画布不可用')
    ctx.drawImage(el, 0, 0, w, h)
    drawCaption(ctx, w, h)
    const dataUrl = canvas.toDataURL('image/png')
    const path = await window.ganci.contextScreenshotSave(dataUrl)
    emit('shot', { ok: true, path, message: '' })
  } catch (err) {
    const msg =
      err instanceof DOMException && err.name === 'SecurityError'
        ? '这个视频源跨域，浏览器不允许取画面，截不了图。'
        : err instanceof Error
          ? err.message
          : '截图失败'
    emit('shot', { ok: false, path: '', message: msg })
  }
}

/* ---------------- 生命周期 ---------------- */

/* 页面被 KeepAlive 缓存，离开时不卸载 DOM：视频得手动停，否则声音会跟到别的页面去。
   回来时若离开前在播，就接着播（位置本来就还在）。 */
let resumePending = false

function pauseForLeave(): void {
  const el = videoEl.value
  resumePending = Boolean(el && !el.paused)
  el?.pause()
  // HLS 不会因为暂停就停止拉流，别让缓存在后台一直占带宽
  hls?.stopLoad()
}

function resumeAfterReturn(): void {
  hls?.startLoad()
  if (!resumePending) return
  resumePending = false
  const el = videoEl.value
  if (!el) return
  void el.play().catch(() => {
    /* 自动播放被拦就停着，用户点一下即可 */
  })
}

defineExpose({ seek, currentTime, pauseForLeave, resumeAfterReturn })

watch(
  () => `${props.sourceType}|${props.source}|${props.proxyBase}`,
  () => void mountPlayer()
)

watch(playing, (value) => {
  if (value) {
    showControls()
  } else {
    controlsShown.value = true
    clearHide()
  }
})

watch(rateOpen, (open) => {
  if (open) {
    controlsShown.value = true
    clearHide()
  } else {
    scheduleHide()
  }
})

watch(seeking, (value) => {
  if (value) {
    controlsShown.value = true
    clearHide()
  } else {
    scheduleHide()
  }
})

watch([gearOpen, capPanel], ([gear, panel]) => {
  if (gear || panel) {
    controlsShown.value = true
    clearHide()
  } else {
    scheduleHide()
  }
})

watch(capMode, (value) => {
  localStorage.setItem('ganci.cap-mode', value)
  emit('caption-mode', value)
})
watch(capSize, (value) => localStorage.setItem('ganci.cap-size', String(value)))
watch(capBg, (value) => localStorage.setItem('ganci.cap-bg', value))
watch(capAlpha, (value) => localStorage.setItem('ganci.cap-alpha', String(value)))
watch(exitFsOff, (value) => localStorage.setItem('ganci.cap-exit-fs', value ? '1' : '0'))

onMounted(() => {
  document.addEventListener('fullscreenchange', onFsChange)
  document.addEventListener('pointerdown', onDocPointer)
  emit('caption-mode', capMode.value)
  void mountPlayer()
  rafId = window.requestAnimationFrame(clockTick)
})

onBeforeUnmount(() => {
  document.removeEventListener('fullscreenchange', onFsChange)
  document.removeEventListener('pointerdown', onDocPointer)
  window.cancelAnimationFrame(rafId)
  clearHide()
  window.clearTimeout(fsTimer)
  destroy()
})
</script>

<template>
  <div
    v-if="mode !== 'none'"
    ref="shellEl"
    class="player"
    :class="{ 'is-fs': fullscreen }"
    tabindex="0"
    @mousemove="onShellMove"
    @mouseenter="onShellEnter"
    @mouseleave="onShellLeave"
    @keydown="onKeydown"
  >
    <video
      v-if="isVideo"
      ref="videoEl"
      class="player-media"
      playsinline
      preload="metadata"
      @click="onVideoClick"
      @dblclick="toggleFullscreen"
      @contextmenu.prevent
      @timeupdate="onTimeUpdate"
      @loadedmetadata="onLoaded"
      @progress="onProgress"
      @play="playing = true"
      @pause="playing = false"
      @volumechange="onVolumeChange"
      @ratechange="onRateChange"
      @error="onVideoError"
    />

    <iframe
      v-else-if="embedUrl"
      class="player-media"
      :src="embedUrl"
      title="第三方视频播放器"
      allow="autoplay; fullscreen; picture-in-picture; encrypted-media"
      allowfullscreen
      referrerpolicy="no-referrer"
    />

    <div v-else class="player-tip">
      <p class="tip-title">这个链接认不出来</p>
      <p class="tip-text">支持直链（mp4 / m3u8）以及 YouTube、哔哩哔哩的视频页地址。b23.tv 短链请先展开成完整地址。</p>
    </div>

    <!-- 画面字幕：按设置显示 英+中 / 英+释义 / 仅英文 / 仅中文 -->
    <div
      v-if="isVideo && showCaption && !captionSuppressed && caption?.en"
      class="caption"
      :class="{ 'is-low': controlsHidden }"
      :style="capStyle"
    >
      <div v-if="capMode === 'en-gloss' && caption.tokens.length" class="cap-words">
        <span
          v-for="(token, i) in caption.tokens"
          :key="i"
          class="cap-word"
          :class="wordState(i)"
        >
          <span class="w-en">{{ token.text }}</span>
          <span class="w-zh">{{ token.gloss || '\u00a0' }}</span>
        </span>
      </div>
      <template v-else>
        <p v-if="capMode !== 'zh' || !caption.zh" class="cap-en">
          <template v-if="caption.tokens.length">
            <span
              v-for="(token, i) in caption.tokens"
              :key="i"
              class="vw"
              :class="wordState(i)"
              v-text="token.text"
            />
          </template>
          <template v-else>{{ caption.en }}</template>
        </p>
        <p v-if="(capMode === 'en-zh' || capMode === 'zh') && caption.zh" class="cap-zh">
          {{ caption.zh }}
        </p>
      </template>
    </div>

    <!-- 自绘控制条 -->
    <div v-if="isVideo" class="controls" :class="{ 'is-hidden': controlsHidden }" @click.stop>
      <div
        ref="trackEl"
        class="track"
        :class="{ 'is-drag': seeking }"
        @pointerdown="onTrackDown"
        @pointermove="onTrackMove"
        @pointerup="onTrackUp"
        @pointercancel="onTrackUp"
      >
        <div class="track-rail">
          <div class="track-buffer" :style="{ width: `${bufferedPct}%` }" />
          <div class="track-played" :style="{ width: `${playedPct}%` }" />
          <div class="track-thumb" :style="{ left: `${playedPct}%` }" />
        </div>
      </div>

      <div class="bar">
        <button type="button" class="icon-btn" :title="playing ? '暂停（空格）' : '播放（空格）'" @click="togglePlay">
          <NIcon :component="playing ? PauseOutline : PlayOutline" :size="19" />
        </button>
        <span class="time">{{ timeText }}</span>
        <span class="spacer" />

        <div class="vol">
          <button type="button" class="icon-btn" :title="muted ? '取消静音（M）' : '静音（M）'" @click="toggleMute">
            <NIcon :component="muted || volume === 0 ? VolumeMuteOutline : VolumeHighOutline" :size="18" />
          </button>
          <input
            class="vol-range"
            type="range"
            min="0"
            max="1"
            step="0.01"
            :value="muted ? 0 : volume"
            title="音量"
            @input="onVolumeInput"
          />
        </div>

        <div class="rate">
          <button type="button" class="text-btn" title="播放速度" @click.stop="rateOpen = !rateOpen">
            {{ rate }}×
          </button>
          <div v-if="rateOpen" class="rate-menu" @click.stop>
            <button
              v-for="v in RATES"
              :key="v"
              type="button"
              class="rate-item"
              :class="{ 'is-on': v === rate }"
              @click="setRate(v)"
            >
              {{ v }}×
            </button>
          </div>
        </div>

        <button type="button" class="icon-btn" title="截图（含字幕）" @click="screenshot">
          <NIcon :component="CameraOutline" :size="18" />
        </button>

        <div class="gear">
          <button type="button" class="icon-btn" title="设置" @click.stop="toggleGear">
            <NIcon :component="SettingsOutline" :size="18" />
          </button>
          <div v-if="gearOpen" class="gear-menu" @click.stop>
            <button type="button" class="gear-item" @click="openCaptionPanel">字幕设置</button>
          </div>
        </div>

        <button type="button" class="icon-btn" :title="fullscreen ? '退出全屏（F）' : '全屏（F）'" @click="toggleFullscreen">
          <NIcon :component="fullscreen ? ContractOutline : ExpandOutline" :size="18" />
        </button>
      </div>
    </div>

    <!-- 字幕设置面板：做在播放器内部，全屏下也能用 -->
    <div v-if="capPanel" class="cap-panel" @click.stop>
      <div class="panel-head">
        <span>字幕设置</span>
        <button type="button" class="panel-close" title="关闭" @click="capPanel = false">
          <NIcon :component="CloseOutline" :size="14" />
        </button>
      </div>

      <div class="panel-row is-switch">
        <span class="panel-label">开启字幕</span>
        <button
          type="button"
          class="switch"
          :class="{ 'is-on': showCaption }"
          role="switch"
          :aria-checked="showCaption"
          @click="emitCaptionToggle"
        >
          <span class="switch-dot" />
        </button>
      </div>

      <template v-if="showCaption">
        <div class="panel-row">
          <span class="panel-label">显示内容</span>
          <div class="seg">
            <button
              v-for="opt in CAPTION_MODES"
              :key="opt.value"
              type="button"
              class="seg-btn"
              :class="{ 'is-on': capMode === opt.value }"
              @click="capMode = opt.value"
            >
              {{ opt.label }}
            </button>
          </div>
        </div>

        <label class="panel-row">
          <span class="panel-label">字号</span>
          <input v-model.number="capSize" class="panel-range" type="range" min="14" max="32" step="1" />
          <span class="panel-val">{{ capSize }}px</span>
        </label>

        <div class="panel-row">
          <span class="panel-label">背景</span>
          <input v-model="capBg" class="panel-color" type="color" />
          <input v-model.number="capAlpha" class="panel-range" type="range" min="0" max="0.8" step="0.05" />
          <span class="panel-val">{{ Math.round(capAlpha * 100) }}%</span>
        </div>

        <label class="panel-row is-switch">
          <span class="panel-label">退出全屏时关闭字幕</span>
          <input v-model="exitFsOff" class="panel-check" type="checkbox" />
        </label>
      </template>
    </div>

    <div v-if="loading" class="player-tip">
      <p class="tip-title">正在加载播放列表…</p>
    </div>

    <div v-if="errorText" class="player-tip is-error">
      <p class="tip-title">播放失败</p>
      <p class="tip-text">{{ errorText }}</p>
    </div>

    <p v-if="iframeNote" class="player-note">{{ iframeNote }}</p>
  </div>
</template>

<style scoped>
.player {
  position: relative;
  flex: none;
  width: 100%;
  overflow: hidden;
  border-bottom: 1px solid var(--line);
  background: #0b0f1c;
  outline: none;
}

.player-media {
  display: block;
  width: 100%;
  max-height: 46vh;
  min-height: 220px;
  aspect-ratio: 16 / 9;
  border: 0;
  background: #000;
  object-fit: contain;
}

.player.is-fs .player-media {
  max-height: none;
  height: 100%;
}

/* ---------- 画面字幕 ---------- */

.caption {
  --cap-scale: 1;
  position: absolute;
  bottom: 78px;
  left: 50%;
  display: flex;
  flex-direction: column;
  gap: 4px;
  width: max-content;
  max-width: 88%;
  padding: 9px 16px;
  border-radius: 10px;
  background: var(--cap-bg, rgb(0 0 0 / 0.35));
  text-align: center;
  text-shadow:
    0 2px 10px rgb(0 0 0 / 0.86),
    0 0 3px rgb(0 0 0 / 0.9);
  pointer-events: none;
  transform: translateX(-50%);
  transition: bottom 0.24s var(--ease);
}

/* 控制条收起后字幕下沉贴底，避免悬在半空 */
.caption.is-low {
  bottom: 18px;
}

.cap-en {
  margin: 0;
  font-size: calc(var(--cap-size, 21px) * var(--cap-scale, 1));
  font-weight: 700;
  line-height: 1.35;
  color: #fff;
}

.cap-zh {
  margin: 0;
  font-size: calc(var(--cap-size, 21px) * 0.76 * var(--cap-scale, 1));
  font-weight: 500;
  line-height: 1.4;
  color: rgb(255 255 255 / 0.88);
}

/* 英 + 逐词释义：每个词一列，释义在小字那一行 */
.cap-words {
  display: flex;
  flex-wrap: wrap;
  justify-content: center;
  gap: 2px 10px;
}

.cap-word {
  display: inline-flex;
  flex-direction: column;
  align-items: center;
  line-height: 1.3;
}

.w-en {
  font-size: calc(var(--cap-size, 21px) * var(--cap-scale, 1));
  font-weight: 700;
  color: #fff;
  white-space: nowrap;
}

.w-zh {
  font-size: calc(var(--cap-size, 21px) * 0.52 * var(--cap-scale, 1));
  font-weight: 500;
  color: rgb(255 255 255 / 0.78);
  white-space: nowrap;
}

/* ---------- 逐词高亮：念过的暗下去，正在念的挑出来 ---------- */

/*
 * 播放器里的「英+释义」按词分列排版，词之间靠 gap 撑开，这里不用管空格。
 * 走 inline 模式的 .vw 则要自己补词间距。
 */
.cap-word .w-en,
.cap-word .w-zh,
.vw {
  transition: color 0.1s linear;
}

.cap-word.is-said .w-en {
  color: #fff;
}

.cap-word.is-said .w-zh {
  color: rgb(255 255 255 / 0.78);
}

.cap-word.is-current .w-en {
  color: #ffd479;
}

.cap-word.is-current .w-zh {
  color: rgb(255 212 121 / 0.9);
}

.vw {
  margin-right: 0.26em;
}

.vw:last-child {
  margin-right: 0;
}

.vw.is-said {
  color: #fff;
}

.vw.is-current {
  color: #ffd479;
}

.player.is-fs .caption {
  --cap-scale: 1.35;
  bottom: 92px;
}

.player.is-fs .caption.is-low {
  bottom: 34px;
}

/* ---------- 控制条 ---------- */

.controls {
  position: absolute;
  right: 0;
  bottom: 0;
  left: 0;
  padding: 14px 14px 6px;
  background: linear-gradient(to top, rgb(0 0 0 / 0.72), rgb(0 0 0 / 0.26) 62%, transparent);
  color: #fff;
  transition:
    opacity 0.22s var(--ease),
    transform 0.22s var(--ease);
}

.controls.is-hidden {
  opacity: 0;
  pointer-events: none;
  transform: translateY(6px);
}

.track {
  padding: 6px 0;
  cursor: pointer;
}

.track-rail {
  position: relative;
  height: 4px;
  border-radius: 999px;
  background: rgb(255 255 255 / 0.24);
  transition: height 0.12s var(--ease);
}

.track:hover .track-rail,
.track.is-drag .track-rail {
  height: 6px;
}

.track-buffer,
.track-played {
  position: absolute;
  top: 0;
  bottom: 0;
  left: 0;
  border-radius: 999px;
}

.track-buffer {
  background: rgb(255 255 255 / 0.4);
}

.track-played {
  background: var(--primary);
}

.track-thumb {
  position: absolute;
  top: 50%;
  width: 13px;
  height: 13px;
  margin-left: -6.5px;
  border-radius: 50%;
  background: #fff;
  opacity: 0;
  transform: translateY(-50%);
  transition: opacity 0.12s var(--ease);
}

.track:hover .track-thumb,
.track.is-drag .track-thumb {
  opacity: 1;
}

.bar {
  display: flex;
  align-items: center;
  gap: 8px;
  height: 32px;
}

.icon-btn,
.text-btn {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  height: 30px;
  padding: 0 6px;
  border: 0;
  border-radius: 7px;
  background: transparent;
  color: #fff;
  cursor: pointer;
  transition: background var(--t-fast) var(--ease);
}

.icon-btn {
  width: 32px;
}

.text-btn {
  min-width: 46px;
  font-size: 12px;
  font-variant-numeric: tabular-nums;
}

.icon-btn:hover,
.text-btn:hover {
  background: rgb(255 255 255 / 0.16);
}

.time {
  flex: none;
  font-size: 12px;
  font-variant-numeric: tabular-nums;
  color: rgb(255 255 255 / 0.92);
}

.spacer {
  flex: 1;
}

.vol {
  display: flex;
  align-items: center;
  gap: 2px;
}

/* 倍速菜单做在播放器内部：naive-ui 的弹层会 teleport 到 body，全屏时看不见 */
.rate {
  position: relative;
}

.rate-menu {
  position: absolute;
  right: 0;
  bottom: 38px;
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 64px;
  padding: 4px;
  border-radius: 8px;
  background: rgb(20 24 36 / 0.96);
  box-shadow: 0 8px 24px rgb(0 0 0 / 0.45);
}

.rate-item {
  padding: 5px 8px;
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: #fff;
  font-size: 12px;
  font-variant-numeric: tabular-nums;
  text-align: center;
  cursor: pointer;
}

.rate-item:hover {
  background: rgb(255 255 255 / 0.14);
}

.rate-item.is-on {
  color: var(--primary);
}

/* ---------- 齿轮菜单 / 字幕设置面板 ---------- */

.gear {
  position: relative;
}

.gear-menu {
  position: absolute;
  right: 0;
  bottom: 38px;
  z-index: 3;
  min-width: 104px;
  padding: 4px;
  border-radius: 8px;
  background: rgb(20 24 36 / 0.96);
  box-shadow: 0 8px 24px rgb(0 0 0 / 0.45);
}

.gear-item {
  width: 100%;
  padding: 7px 10px;
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: #fff;
  font-size: 12.5px;
  text-align: left;
  white-space: nowrap;
  cursor: pointer;
}

.gear-item:hover {
  background: rgb(255 255 255 / 0.14);
}

.cap-panel {
  position: absolute;
  right: 12px;
  bottom: 76px;
  z-index: 4;
  display: flex;
  flex-direction: column;
  gap: 10px;
  width: 336px;
  padding: 12px 14px 14px;
  border-radius: 12px;
  background: rgb(18 22 34 / 0.97);
  box-shadow: 0 14px 34px rgb(0 0 0 / 0.5);
  color: #fff;
}

.panel-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  font-size: 13px;
  font-weight: 600;
}

.panel-close {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 24px;
  height: 24px;
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: rgb(255 255 255 / 0.7);
  cursor: pointer;
}

.panel-close:hover {
  background: rgb(255 255 255 / 0.12);
  color: #fff;
}

.panel-row {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 12px;
  color: rgb(255 255 255 / 0.82);
}

.panel-label {
  flex: none;
  width: 84px;
  color: rgb(255 255 255 / 0.66);
}

.seg {
  display: flex;
  flex: 1;
  gap: 3px;
}

.seg-btn {
  flex: 1;
  padding: 5px 0;
  border: 1px solid transparent;
  border-radius: 6px;
  background: rgb(255 255 255 / 0.08);
  color: rgb(255 255 255 / 0.78);
  font-size: 11.5px;
  cursor: pointer;
}

.seg-btn:hover {
  background: rgb(255 255 255 / 0.14);
}

.seg-btn.is-on {
  border-color: var(--primary);
  background: color-mix(in srgb, var(--primary) 26%, transparent);
  color: #fff;
}

.panel-range {
  flex: 1;
  min-width: 0;
  height: 3px;
  accent-color: var(--primary);
  cursor: pointer;
}

.panel-val {
  flex: none;
  width: 42px;
  color: rgb(255 255 255 / 0.6);
  font-variant-numeric: tabular-nums;
  text-align: right;
}

.panel-color {
  flex: none;
  width: 30px;
  height: 24px;
  padding: 0;
  border: 0;
  border-radius: 6px;
  background: transparent;
  cursor: pointer;
}

.is-switch {
  justify-content: space-between;
}

.panel-check {
  width: 16px;
  height: 16px;
  accent-color: var(--primary);
  cursor: pointer;
}

/* 滑动开关 */
.switch {
  position: relative;
  width: 40px;
  height: 22px;
  padding: 2px;
  border: 0;
  border-radius: 999px;
  background: rgb(255 255 255 / 0.2);
  cursor: pointer;
  transition: background 0.18s var(--ease);
}

.switch.is-on {
  background: var(--primary);
}

.switch-dot {
  display: block;
  width: 18px;
  height: 18px;
  border-radius: 50%;
  background: #fff;
  transition: transform 0.18s var(--ease);
}

.switch.is-on .switch-dot {
  transform: translateX(18px);
}

.vol-range {
  width: 76px;
  height: 3px;
  accent-color: var(--primary);
  cursor: pointer;
}

/* ---------- 提示层 ---------- */

.player-tip {
  position: absolute;
  inset: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 6px;
  padding: 24px;
  background: rgb(11 15 28 / 0.92);
  text-align: center;
}

.player-tip.is-error {
  background: rgb(11 15 28 / 0.94);
}

.tip-title {
  margin: 0;
  font-size: 13.5px;
  font-weight: 600;
  color: #fff;
}

.tip-text {
  margin: 0;
  max-width: 460px;
  font-size: 12.5px;
  line-height: 1.7;
  color: rgb(255 255 255 / 0.72);
}

.player-note {
  position: absolute;
  right: 0;
  bottom: 0;
  left: 0;
  margin: 0;
  padding: 6px 12px;
  background: rgb(11 15 28 / 0.78);
  font-size: 11.5px;
  color: rgb(255 255 255 / 0.66);
  text-align: center;
}
</style>
