<script setup lang="ts">
import {
  computed,
  onActivated,
  onBeforeUnmount,
  onDeactivated,
  onMounted,
  reactive,
  ref,
  watch,
} from 'vue'
import { useRoute, useRouter } from 'vue-router'
import {
  NButton,
  NDropdown,
  NIcon,
  NInput,
  NModal,
  NSelect,
  useDialog,
  useMessage,
  type DropdownOption,
} from 'naive-ui'
import {
  AddOutline,
  BookmarkOutline,
  ChevronBackOutline,
  CloseOutline,
  CreateOutline,
  PlayOutline,
} from '@vicons/ionicons5'
import { useAppStore } from '@renderer/stores/app'
import ContextPlayer from '@renderer/components/ContextPlayer.vue'
import SubtitleStudyCard from '@renderer/components/SubtitleStudyCard.vue'
import ContextImportDialog from '@renderer/components/ContextImportDialog.vue'
import ContextGroupDialog from '@renderer/components/ContextGroupDialog.vue'
import { hueOf, prefetchMedia } from '@renderer/lib/context-media'
import { captureVideoFrame } from '@renderer/lib/video-cover'
import { speakWord } from '@renderer/lib/tts'
import type {
  ContextGroup,
  ContextMaterial,
  ContextScope,
  ContextWordStatus,
  ParsedSubtitle,
  SubtitleLine,
  TokenSpan,
} from '@shared/types'

/** 名字要和 AppShell 的 KEEP_ALIVE_VIEWS 对上，KeepAlive 的行为不再依赖文件名推断 */
defineOptions({ name: 'ContextGroupView' })

const route = useRoute()
const router = useRouter()
const message = useMessage()
const dialog = useDialog()
const store = useAppStore()

const group = ref<ContextGroup | null>(null)
const episodes = ref<ContextMaterial[]>([])
const activeId = ref<number | null>(null)
const parsed = ref<ParsedSubtitle | null>(null)
const marks = ref<string[]>([])
const scope = ref<ContextScope>('active_list')
const proxyBase = ref('http://gancimedia.localhost/')
const covers = ref<Record<string, string>>({})
const loading = ref(false)
const pageError = ref('')
const parseError = ref('')
const activeIndex = ref(-1)
/** 当前播放到的时刻（毫秒，已减去字幕延迟），逐词高亮用 */
const nowMs = ref(0)
const delayMs = ref(0)
const videoDuration = ref(0)
const importOpen = ref(false)
const groupEditorOpen = ref(false)

const playerRef = ref<InstanceType<typeof ContextPlayer> | null>(null)

interface PopoverState {
  term: string
  /** 词库命中才有；普通词为 null，释义走词典现查 */
  wordId: number | null
  phonetic: string
  meaning: string
  /** 词库命中才有学习状态；普通词没有 */
  status: ContextWordStatus | null
  x: number
  y: number
  /** 词典还在查（普通词才有） */
  loading: boolean
}

const popover = ref<PopoverState | null>(null)

const rename = reactive({ open: false, id: 0, value: '' })

/* ── 字幕学习卡片 ────────────────────────────────────────── */
type CardMode = 'en' | 'zh-en' | 'en-gloss' | 'en-gloss-zh'
const CARD_MODE_KEY = 'ganci.study-card-mode'
const CARD_MODES: { value: CardMode; label: string }[] = [
  { value: 'zh-en', label: '中英双语' },
  { value: 'en', label: '只显示英文' },
  { value: 'en-gloss', label: '英 + 释义' },
  { value: 'en-gloss-zh', label: '英 + 释义 + 中' },
]
const savedMode = localStorage.getItem(CARD_MODE_KEY) as CardMode | null
const cardMode = ref<CardMode>(CARD_MODES.some((m) => m.value === savedMode) ? savedMode! : 'zh-en')
const cardModeOptions: DropdownOption[] = CARD_MODES.map((m) => ({ label: m.label, key: m.value }))
const cardModeLabel = computed(
  () => CARD_MODES.find((m) => m.value === cardMode.value)?.label ?? '中英双语'
)

function setCardMode(key: string): void {
  const next = CARD_MODES.find((m) => m.value === key)
  if (!next) return
  cardMode.value = next.value
  localStorage.setItem(CARD_MODE_KEY, next.value)
  // 英+释义 需要逐词简注；带中文的模式需要整句译文。都按需补拉，走缓存不重复计费。
  if ((next.value === 'en-gloss' || next.value === 'en-gloss-zh') && !Object.keys(scopedGlosses.value).length) {
    void loadGlosses()
  }
  if ((next.value === 'zh-en' || next.value === 'en-gloss-zh') && !translationLoaded.value) {
    void loadTranslations()
  }
}

/** 当前这一句（字幕卡片用） */
const studyLine = computed(() => {
  const lines = parsed.value?.lines
  if (!lines?.length || activeIndex.value < 0) return null
  return lines.find((l) => l.index === activeIndex.value) ?? null
})

/** 当前句每个 token 各自的释义，与 line.tokens 下标对齐（逐词释义挂到单词下方用） */
const studyWordGlosses = computed<string[]>(() => {
  const line = studyLine.value
  if (!line?.tokens?.length) return []
  return line.tokens.map((token) => captionGloss(line, token))
})

/** 「更多」菜单：只留重新匹配字幕 */
const moreOptions = computed<DropdownOption[]>(() => [{ label: '重新匹配字幕', key: 'reparse' }])

function onMore(key: string): void {
  if (key === 'reparse' && activeEpisode.value) {
    void parseMaterial(activeEpisode.value)
  }
}

/** 画面字幕浮层：默认开，用户关过就记住 */
const CAPTION_KEY = 'ganci.player-caption'
const captionOn = ref(localStorage.getItem(CAPTION_KEY) !== '0')

function setCaption(on: boolean): void {
  captionOn.value = on
  localStorage.setItem(CAPTION_KEY, on ? '1' : '0')
}

/* ---------- 右侧标签页：详情 / 字幕 / 命中单词 / 标记 ---------- */
const SIDE_TAB_KEY = 'ganci.side-tab'
type SideTab = 'detail' | 'subs' | 'words' | 'marks'
const SIDE_TABS: { value: SideTab; label: string }[] = [
  { value: 'detail', label: '详情' },
  { value: 'subs', label: '字幕' },
  { value: 'words', label: '命中单词' },
  { value: 'marks', label: '标记' },
]
const savedSideTab = localStorage.getItem(SIDE_TAB_KEY) as SideTab | null
const sideTab = ref<SideTab>(
  SIDE_TABS.some((t) => t.value === savedSideTab) ? savedSideTab! : 'detail'
)
function setSideTab(next: SideTab): void {
  sideTab.value = next
  localStorage.setItem(SIDE_TAB_KEY, next)
}

/** 字幕页是否显示中文（默认开） */
const SUBS_ZH_KEY = 'ganci.side-subs-zh'
const sideSubsZh = ref(localStorage.getItem(SUBS_ZH_KEY) !== '0')
function toggleSideSubsZh(): void {
  sideSubsZh.value = !sideSubsZh.value
  localStorage.setItem(SUBS_ZH_KEY, sideSubsZh.value ? '1' : '0')
  // 要中文但还没翻过这一集，按需补一次（走缓存不重复计费）
  if (sideSubsZh.value && !translationLoaded.value && !translating.value) {
    void loadTranslations()
  }
}

/** 点字幕某一行：跳到该行起始时间播放 */
function seekToLine(startMs: number): void {
  playerRef.value?.seek(startMs + delayMs.value)
}

/** 命中单词页是否显示中文释义（默认开） */
const WORDS_ZH_KEY = 'ganci.side-words-zh'
const sideWordsZh = ref(localStorage.getItem(WORDS_ZH_KEY) !== '0')
function toggleSideWordsZh(): void {
  sideWordsZh.value = !sideWordsZh.value
  localStorage.setItem(WORDS_ZH_KEY, sideWordsZh.value ? '1' : '0')
}

/** 当前词书里被这一集命中的词（后端已按命中去重、带释义与学习状态） */
const hitWords = computed(() => parsed.value?.words ?? [])

/** 正在朗读的词，用来给播放按钮一个"响着呢"的反馈 */
const speakingTerm = ref('')
async function speakTerm(term: string): Promise<void> {
  if (!term) return
  speakingTerm.value = term
  try {
    const res = await speakWord(term)
    if (!res.ok && res.error) message.warning(res.error)
  } catch (err) {
    message.error(err instanceof Error ? err.message : '朗读失败')
  } finally {
    if (speakingTerm.value === term) speakingTerm.value = ''
  }
}

/** 标记页：单词 + 它的释义（优先词库，其次逐词简注） */
const markRows = computed(() => {
  const words = parsed.value?.words ?? []
  return marks.value.map((term) => {
    const hit = words.find((w) => w.term.toLowerCase() === term.toLowerCase())
    return { term, meaning: hit?.meaning ?? '', phonetic: hit?.phonetic ?? '', wordId: hit?.wordId ?? null }
  })
})

/** 取消某个标记 */
async function unmarkTerm(term: string): Promise<void> {
  const ep = activeEpisode.value
  if (!ep) return
  try {
    await window.ganci.contextMarkToggle(ep.id, term)
    marks.value = await window.ganci.contextMarksList(ep.id)
  } catch (err) {
    message.error(err instanceof Error ? err.message : '取消标记失败')
  }
}

/** 当前句给画面字幕用：英文原句 + （有的话）整句译文 */
function onShot(payload: { ok: boolean; path: string; message: string }): void {
  if (payload.ok) message.success(`截图已保存：${payload.path}`)
  else message.error(payload.message || '截图失败')
}

/** 整句译文（key = line.index）与加载状态 */
const translations = ref<Record<number, string>>({})
const translating = ref(false)
const translateError = ref('')
/** 部分批次失败时的提示（比如被内容审核拦了几段），不挡住其余译文 */
const translateWarning = ref('')
const showTranslation = ref(false)
/** 当前这集的翻译是否已请求过，避免反复计费 */
const translationLoaded = ref(false)

/** 当前句给画面字幕用：英文原句 + 整句译文 + 逐词释义 */
const activeCaption = computed(() => {
  const lines = parsed.value?.lines
  if (!lines?.length || activeIndex.value < 0) return null
  const line = lines.find((l) => l.index === activeIndex.value)
  if (!line) return null
  return {
    en: line.text,
    zh: translations.value[line.index] || '',
    tokens: captionTokens(line),
  }
})

/** 语境简注优先，取不到退回词库释义（和字幕面板同一套规则） */
function captionGloss(line: SubtitleLine, token: TokenSpan): string {
  const scoped = scopedGlosses.value[line.index]
  if (scoped) {
    const direct = scoped[token.surface]
    if (direct) return direct
    const lower = token.surface.toLowerCase()
    const hit =
      scoped[lower] ??
      Object.entries(scoped).find(([word]) => word.toLowerCase() === lower)?.[1]
    if (hit) return hit
  }
  return token.gloss
}

/** 把一行切成「词 + 句末标点」，画面上的逐词释义按这个来排 */
function captionTokens(
  line: SubtitleLine
): { text: string; gloss: string; startMs: number | null; endMs: number | null }[] {
  const list = line.tokens ?? []
  const out: { text: string; gloss: string; startMs: number | null; endMs: number | null }[] = []
  for (let i = 0; i < list.length; i += 1) {
    const token = list[i]
    let text = token.surface
    const next = list[i + 1]
    const tail = line.text.slice(token.end, next ? next.start : line.text.length)
    const punct = tail.match(/[.,!?;:…'"”’)\]]+$/)?.[0]
    if (punct) text += punct
    out.push({
      text,
      gloss: captionGloss(line, token),
      startMs: token.startMs ?? null,
      endMs: token.endMs ?? null,
    })
  }
  return out
}

/** 选了「英+释义」但还没拉过逐词简注时，补一次（走缓存，不会重复计费） */
function onCaptionMode(mode: string): void {
  if (mode === 'en-gloss' && !Object.keys(scopedGlosses.value).length) {
    void loadGlosses()
  }
}

/**
 * 逐词语境简注（key = line.index 的「原样词形 → 简注」）。
 * 只有真去问过模型才有值；取不到时字幕组件会退回词库释义。
 */
const scopedGlosses = ref<Record<number, Record<string, string>>>({})
const glossPending = ref(false)

const STATUS_TEXT: Record<ContextWordStatus, string> = {
  new: '还没学',
  due: '待复习',
  learning: '学习中',
  mastered: '已掌握',
}

const SCOPE_OPTIONS = [
  { label: '当前词书', value: 'active_list' },
  { label: '全部词书', value: 'all' },
  { label: '仅到期词', value: 'due' },
]

/** 每一集的「⋯」菜单：定位视频/字幕得看这一集自己的来源，所以按集生成 */
function episodeMenu(ep: ContextMaterial): DropdownOption[] {
  return [
    { label: '设置封面…', key: 'cover' },
    { label: '用视频画面当封面', key: 'capture' },
    { label: '重命名…', key: 'rename' },
    { type: 'divider', key: 'divider-a' },
    {
      label: '打开视频所在位置',
      key: 'reveal-video',
      disabled: ep.sourceType !== 'local' || !ep.source.trim(),
    },
    {
      label: '打开字幕所在位置',
      key: 'reveal-subtitle',
      disabled: !ep.subtitlePath,
    },
    { type: 'divider', key: 'divider-b' },
    { label: '删除这一集', key: 'delete' },
  ]
}

const groupId = computed(() => Number(route.params.groupId))
/** 已经装好的组 id：被缓存后从详情页回来时参数会重新变回来，别因此重载视频 */
const loadedGroupId = ref<number | null>(null)

const activeEpisode = computed(
  () => episodes.value.find((e) => e.id === activeId.value) ?? null
)

const hasVideo = computed(
  () => Boolean(activeEpisode.value) && activeEpisode.value?.sourceType !== 'none'
)

const currentBookName = computed(() => store.dashboard?.activeListName || '当前词书')

const statsLine = computed(() => {
  const p = parsed.value
  if (!p) return ''
  const parts = [
    `命中 ${p.matchedCount} 个词`,
    `出现 ${p.occurrences} 次`,
    `全篇 ${p.totalWords} 词`,
  ]
  if (p.durationMs > 0) parts.push(`时长 ${fmtDuration(p.durationMs)}`)
  return parts.join(' · ')
})

const hitRate = computed(() => {
  const p = parsed.value
  if (!p || !p.totalWords) return ''
  return `你的词覆盖了全篇 ${Math.round((p.occurrences / p.totalWords) * 100)}%`
})

const lengthGap = computed(() => {
  const sub = parsed.value?.durationMs ?? 0
  if (!videoDuration.value || !sub) return 0
  const gap = videoDuration.value * 1000 - sub
  return gap > 3_000 ? gap : 0
})

const popStyle = computed(() => {
  const p = popover.value
  if (!p) return {}
  const width = 300
  const left = Math.min(Math.max(12, p.x - width / 2), Math.max(12, window.innerWidth - width - 12))
  const top = Math.max(12, Math.min(p.y + 14, window.innerHeight - 250))
  return { left: `${left}px`, top: `${top}px`, width: `${width}px` }
})

function fmtDuration(ms: number): string {
  const total = Math.round(ms / 1000)
  const m = Math.floor(total / 60)
  const s = total % 60
  return `${m}:${String(s).padStart(2, '0')}`
}

function sourceLabel(ep: ContextMaterial): string {
  if (ep.sourceType === 'local') return '本地视频'
  if (ep.sourceType === 'url') return '网络视频'
  return '纯字幕'
}

function coverOf(ep: ContextMaterial): string {
  return ep.cover ? covers.value[ep.cover] ?? '' : ''
}

function thumbStyle(ep: ContextMaterial): Record<string, string> {
  const hue = hueOf(ep.title)
  return {
    background: `linear-gradient(135deg, hsl(${hue} 58% 86%), hsl(${(hue + 26) % 360} 52% 72%))`,
  }
}

function groupCoverStyle(): Record<string, string> {
  const hue = hueOf(group.value?.title ?? '组')
  return {
    background: `linear-gradient(135deg, hsl(${hue} 62% 88%), hsl(${(hue + 28) % 360} 56% 76%))`,
  }
}

function groupCoverUrl(): string {
  const g = group.value
  if (!g) return ''
  const rel = g.cover || g.fallbackCover
  return rel ? covers.value[rel] ?? '' : ''
}

async function loadEpisodes(): Promise<void> {
  const id = groupId.value
  if (!Number.isFinite(id)) return
  try {
    episodes.value = await window.ganci.contextMaterialsList(id)
    const resolved = await prefetchMedia(episodes.value.map((e) => e.cover))
    covers.value = { ...covers.value, ...resolved }
  } catch (err) {
    message.error(err instanceof Error ? err.message : '读取选集失败')
  }
}

async function loadPage(): Promise<void> {
  pageError.value = ''
  const id = groupId.value
  if (!Number.isFinite(id)) {
    // 页面被缓存时，跳去单词详情会让 params 里没有 groupId；那不是「组没了」，
    // 不该把用户强行拉回列表页
    if (route.name === 'context-group') await router.replace('/context')
    return
  }
  try {
    const groups = await window.ganci.contextGroupsList()
    group.value = groups.find((g) => g.id === id) ?? null
  } catch (err) {
    pageError.value = err instanceof Error ? err.message : '读取分组失败'
    return
  }
  if (!group.value) {
    pageError.value = '这个组不存在，可能已经被删了。'
    return
  }
  loadedGroupId.value = id
  const resolved = await prefetchMedia([group.value.cover, group.value.fallbackCover])
  covers.value = { ...covers.value, ...resolved }
  void window.ganci.contextGroupOpen(id).catch(() => {})

  await loadEpisodes()
  const target =
    episodes.value.find((e) => e.id === group.value?.lastMaterialId) ?? episodes.value[0] ?? null
  if (target) {
    await openEpisode(target)
  } else {
    activeId.value = null
    parsed.value = null
  }
}

async function parseMaterial(episode: ContextMaterial): Promise<void> {
  parseError.value = ''
  activeIndex.value = -1
  nowMs.value = 0
  translations.value = {}
  translationLoaded.value = false
  translateError.value = ''
  translateWarning.value = ''
  showTranslation.value = false
  scopedGlosses.value = {}
  if (!episode.subtitlePath) {
    parsed.value = null
    parseError.value = '这一集还没有字幕。'
    return
  }
  loading.value = true
  try {
    parsed.value = await window.ganci.contextParseSubtitle(episode.subtitlePath, scope.value)
    // 卡片当前模式需要的译文/简注，进这一集就按需补上（走缓存，不重复计费）
    if (cardMode.value === 'en-gloss' || cardMode.value === 'en-gloss-zh') {
      void loadGlosses()
    }
    if (cardMode.value === 'zh-en' || cardMode.value === 'en-gloss-zh') {
      void loadTranslations()
    }
  } catch (err) {
    parsed.value = null
    parseError.value = err instanceof Error ? err.message : '字幕解析失败'
  } finally {
    loading.value = false
  }
}

/**
 * 逐词语境简注：把每一句原文 + 这句里的词一起发给模型，让它按句意注。
 * 同一句、同一个词只会真的问一次，之后都从缓存拿，所以切集回来不再花钱。
 * 失败就静默退回词库释义——注释是辅助信息，不该弹错挡住看字幕。
 */
async function loadGlosses(): Promise<void> {
  const current = parsed.value
  if (!current || !current.lines.length || glossPending.value) return
  glossPending.value = true
  try {
    const sentences: string[] = []
    const words: string[][] = []
    for (const line of current.lines) {
      if (!line.tokens?.length) continue
      sentences.push(line.text)
      words.push(line.tokens.map((token) => token.surface))
    }
    if (!sentences.length) return
    const reply = await window.ganci.contextGloss(sentences, words)
    const map: Record<number, Record<string, string>> = {}
    const byText = new Map<string, Record<string, string>>()
    sentences.forEach((text, index) => {
      const got = reply.glosses[index]
      if (got && Object.keys(got).length) byText.set(text, got)
    })
    for (const line of current.lines) {
      const got = byText.get(line.text)
      if (got) map[line.index] = got
    }
    scopedGlosses.value = map
  } catch {
    // 静默降级：保留后端给的词库释义
  } finally {
    glossPending.value = false
  }
}

/** 整句翻译：文案已经解析出来了才去请求，失败不影响看字幕 */
async function loadTranslations(): Promise<void> {
  const current = parsed.value
  if (!current || !current.lines.length || translating.value) return
  translating.value = true
  translateError.value = ''
  translateWarning.value = ''
  try {
    const reply = await window.ganci.contextTranslate(current.lines.map((line) => line.text))
    const map: Record<number, string> = {}
    current.lines.forEach((line, index) => {
      const text = reply.translations[index]
      if (text) map[line.index] = text
    })
    translations.value = map
    translationLoaded.value = true
    const got = Object.keys(map).length

    if (reply.failed > 0) {
      const reason = reply.warning || `有 ${reply.failed} 段没能翻译`
      // 一条都没翻成：当错误处理，给重试；翻了一部分：只提示，别挡住内容
      if (got === 0) {
        translateError.value = reason
        showTranslation.value = false
      } else {
        translateWarning.value = `${reason}（其余 ${got} 句已翻译）`
        showTranslation.value = true
      }
    } else {
      showTranslation.value = got > 0
    }
  } catch (err) {
    translateError.value = err instanceof Error ? err.message : '翻译失败'
  } finally {
    translating.value = false
  }
}

async function loadMarks(materialId: number): Promise<void> {
  try {
    marks.value = await window.ganci.contextMarksList(materialId)
  } catch {
    marks.value = []
  }
}

async function openEpisode(episode: ContextMaterial): Promise<void> {
  activeId.value = episode.id
  popover.value = null
  delayMs.value = episode.subtitleDelayMs ?? 0
  videoDuration.value = 0
  void window.ganci.contextMaterialTouch(episode.id).catch(() => {})
  if (group.value) {
    group.value.lastMaterialId = episode.id
    void window.ganci.contextGroupSetLast(group.value.id, episode.id).catch(() => {})
  }
  void loadMarks(episode.id)
  await parseMaterial(episode)
}

function onTime(seconds: number): void {
  applyTime(seconds * 1000)
}

/** 播放器每帧（约 50ms）报一次更细的时刻：逐词高亮靠它，光靠 timeupdate 的 4Hz 太粗 */
function onTick(ms: number): void {
  applyTime(ms)
}

function applyTime(rawMs: number): void {
  const lines = parsed.value?.lines
  if (!lines?.length) return
  nowMs.value = rawMs - delayMs.value
  activeIndex.value = lineAt(lines, nowMs.value)
}

/**
 * 当前这句念到第几个词（line.tokens 的下标），-1 = 还没开口。
 * 字幕没带逐词时间轴时恒为 -1，界面就退回「整句高亮」。
 */
const activeWord = computed(() => {
  const lines = parsed.value?.lines
  if (!lines?.length || activeIndex.value < 0) return -1
  const line = lines.find((l) => l.index === activeIndex.value)
  const tokens = line?.tokens
  if (!tokens?.length) return -1
  let hit = -1
  for (let i = 0; i < tokens.length; i += 1) {
    const s = tokens[i].startMs
    if (s == null) continue
    if (s <= nowMs.value) hit = i
    else break
  }
  return hit
})

function onVideoReady(seconds: number): void {
  videoDuration.value = seconds
}

/** 找出此刻该高亮的那一行：最后一个已经开始、且没有结束太久的字幕 */
function lineAt(lines: SubtitleLine[], ms: number): number {
  let lo = 0
  let hi = lines.length - 1
  let best = -1
  while (lo <= hi) {
    const mid = (lo + hi) >> 1
    if (lines[mid].startMs <= ms) {
      best = mid
      lo = mid + 1
    } else {
      hi = mid - 1
    }
  }
  if (best < 0) return -1
  const line = lines[best]
  if (ms > line.endMs + 600) return -1
  return line.index
}

/** 延迟改了以后，暂停状态下也要立刻重新定位 */
function refreshHighlight(): void {
  const lines = parsed.value?.lines
  const player = playerRef.value
  if (!lines?.length || !player) {
    activeIndex.value = -1
    nowMs.value = 0
    return
  }
  nowMs.value = player.currentTime() * 1000 - delayMs.value
  activeIndex.value = lineAt(lines, nowMs.value)
}

function shiftDelay(stepMs: number): void {
  const ep = activeEpisode.value
  if (!ep) return
  const next = Math.max(-60_000, Math.min(60_000, delayMs.value + stepMs))
  if (next === delayMs.value) return
  delayMs.value = next
  ep.subtitleDelayMs = next
  refreshHighlight()
  void window.ganci.contextMaterialDelay(ep.id, next).catch(() => {})
}

function resetDelay(): void {
  const ep = activeEpisode.value
  if (!ep || delayMs.value === 0) return
  delayMs.value = 0
  ep.subtitleDelayMs = 0
  refreshHighlight()
  void window.ganci.contextMaterialDelay(ep.id, 0).catch(() => {})
}

/** 卡片请求序号：连着点几个词时，只认最后一次的结果 */
let popSeq = 0

function onWord(payload: { term: string; wordId: number | null; x: number; y: number; hint: string }): void {
  const info =
    payload.wordId != null ? parsed.value?.words.find((w) => w.wordId === payload.wordId) : undefined
  const seq = ++popSeq
  popover.value = {
    term: payload.term,
    wordId: payload.wordId,
    phonetic: info?.phonetic ?? '',
    // 词库释义优先；普通词先用这句的语境简注占位，别让卡片空着
    meaning: info?.meaning || payload.hint || '',
    status: info?.status ?? null,
    x: payload.x,
    y: payload.y,
    loading: !info,
  }
  if (info) return

  void window.ganci
    .dictLookup(payload.term)
    .then((hit) => {
      if (seq !== popSeq || !popover.value) return
      popover.value = {
        ...popover.value,
        phonetic: hit?.phonetic || popover.value.phonetic,
        meaning: hit?.meaning || popover.value.meaning,
        loading: false,
      }
    })
    .catch(() => {
      if (seq === popSeq && popover.value) popover.value = { ...popover.value, loading: false }
    })
}

async function markWrong(): Promise<void> {
  const p = popover.value
  if (!p || p.wordId == null) return
  try {
    await window.ganci.learnWrongMark(p.wordId)
    message.success(`「${p.term}」已加入错词本，下一轮会优先抽它`)
    popover.value = null
  } catch (err) {
    message.error(err instanceof Error ? err.message : '加入错词本失败')
  }
}

async function toggleMark(): Promise<void> {
  const p = popover.value
  const ep = activeEpisode.value
  if (!p || !ep) return
  try {
    const on = await window.ganci.contextMarkToggle(ep.id, p.term)
    marks.value = await window.ganci.contextMarksList(ep.id)
    message.success(on ? `已标记「${p.term}」` : `已取消标记「${p.term}」`)
  } catch (err) {
    message.error(err instanceof Error ? err.message : '标记失败')
  }
}

function openDetail(): void {
  const p = popover.value
  if (!p) return
  popover.value = null
  void router.push(`/word/${encodeURIComponent(p.term)}`)
}

function onDocClick(ev: MouseEvent): void {
  const target = ev.target as HTMLElement | null
  if (target?.closest('.ctx-pop')) return
  popover.value = null
}

function onKeydown(ev: KeyboardEvent): void {
  if (ev.key === 'Escape') popover.value = null
}

/* ---------------- 选集操作 ---------------- */

async function onEpisodeCreated(material: ContextMaterial): Promise<void> {
  await loadEpisodes()
  const created = episodes.value.find((e) => e.id === material.id)
  if (created) await openEpisode(created)
  // 没手动设封面就自动抓一帧视频画面，满足「默认用视频封面」
  // 自动兜底：没手动设封面就抓一帧当封面，失败了不打扰
  if (!material.cover && created) void captureCoverFor(created, true)
}

async function onGroupSaved(): Promise<void> {
  const id = groupId.value
  const groups = await window.ganci.contextGroupsList()
  group.value = groups.find((g) => g.id === id) ?? group.value
  const resolved = await prefetchMedia([group.value?.cover, group.value?.fallbackCover])
  covers.value = { ...covers.value, ...resolved }
}

function captureUrlFor(ep: ContextMaterial): string | null {
  if (ep.sourceType === 'local') {
    if (/\.m3u8(?:$|[?#])/i.test(ep.source)) return null
    const base = proxyBase.value.replace(/\/+$/, '')
    return `${base}/raw?u=${encodeURIComponent(ep.source)}`
  }
  if (ep.sourceType === 'url') {
    const remote = ep.source
    if (/youtube|youtu\.be|bilibili|b23\.tv|\.m3u8(?:$|[?#])/i.test(remote)) return null
    return remote
  }
  return null
}

async function captureCoverFor(ep: ContextMaterial, quiet = false): Promise<void> {
  const url = captureUrlFor(ep)
  if (!url) {
    if (!quiet) message.warning('这个来源截不了图（网络平台或 HLS），可以手动设置封面')
    return
  }
  const shot = await captureVideoFrame(url)
  if (!shot) {
    if (!quiet) message.warning('没能从视频里截到画面，可以手动设置封面')
    return
  }
  try {
    const rel = await window.ganci.contextSaveThumbnail(ep.id, shot)
    const url2 = await prefetchMedia([rel])
    covers.value = { ...covers.value, ...url2 }
    await loadEpisodes()
    message.success('已用视频画面生成封面')
  } catch (err) {
    message.error(err instanceof Error ? err.message : '保存封面失败')
  }
}

async function setEpisodeCover(ep: ContextMaterial): Promise<void> {
  try {
    const pick = await window.ganci.contextPickCover()
    if (!pick) return
    await window.ganci.contextMaterialUpdate(ep.id, null, pick.path)
    const resolved = await prefetchMedia([pick.path])
    covers.value = { ...covers.value, ...resolved }
    await loadEpisodes()
    message.success('封面已更新')
  } catch (err) {
    message.error(err instanceof Error ? err.message : '设置封面失败')
  }
}

function openRename(ep: ContextMaterial): void {
  rename.id = ep.id
  rename.value = ep.title
  rename.open = true
}

async function submitRename(): Promise<void> {
  const title = rename.value.trim()
  if (!title) return
  try {
    await window.ganci.contextMaterialUpdate(rename.id, title, null)
    rename.open = false
    await loadEpisodes()
    message.success('已重命名')
  } catch (err) {
    message.error(err instanceof Error ? err.message : '重命名失败')
  }
}

function deleteEpisode(ep: ContextMaterial): void {
  dialog.warning({
    title: '删除这一集？',
    content: `「${ep.title}」的字幕副本和封面会一起删掉，原始视频不受影响。`,
    positiveText: '删除',
    negativeText: '取消',
    onPositiveClick: async () => {
      try {
        await window.ganci.contextMaterialDelete(ep.id)
        const wasActive = activeId.value === ep.id
        await loadEpisodes()
        if (wasActive) {
          const next = episodes.value[0] ?? null
          if (next) await openEpisode(next)
          else {
            activeId.value = null
            parsed.value = null
            marks.value = []
          }
        }
        message.success('已删除')
      } catch (err) {
        message.error(err instanceof Error ? err.message : '删除失败')
      }
    },
  })
}

function onEpisodeMenu(key: string, ep: ContextMaterial): void {
  if (key === 'cover') void setEpisodeCover(ep)
  else if (key === 'capture') void captureCoverFor(ep)
  else if (key === 'rename') openRename(ep)
  else if (key === 'reveal-video') void revealFile(ep.source, '视频')
  else if (key === 'reveal-subtitle') void revealFile(ep.subtitlePath, '字幕')
  else if (key === 'delete') deleteEpisode(ep)
}

/** 交给系统文件管理器定位；字幕是数据目录里的副本，后端会按相对路径解析 */
async function revealFile(path: string | null | undefined, label: string): Promise<void> {
  if (!path) return
  try {
    await window.ganci.contextRevealFile(path)
  } catch (err) {
    message.error(err instanceof Error ? err.message : `打开${label}所在位置失败`)
  }
}

watch(scope, () => {
  const ep = activeEpisode.value
  if (ep) void parseMaterial(ep)
})

// 页面被 KeepAlive 缓存后，路由一变（比如跳去单词详情）这里也会跟着触发，
// 所以只在「确实是本页、且换了组」时才真正重载
watch(
  () => (route.name === 'context-group' ? Number(route.params.groupId) : null),
  (id) => {
    if (id === null || id === loadedGroupId.value) return
    void loadPage()
  }
)

onMounted(async () => {
  try {
    proxyBase.value = await window.ganci.contextProxyBase()
  } catch {
    proxyBase.value = 'http://gancimedia.localhost/'
  }
  await loadPage()
  document.addEventListener('click', onDocClick)
  document.addEventListener('keydown', onKeydown)
})

onBeforeUnmount(() => {
  document.removeEventListener('click', onDocClick)
  document.removeEventListener('keydown', onKeydown)
})

/* 被 KeepAlive 缓存后离开页面，视频元素不会卸载：不停掉声音就会跟着用户在别的页面响。
   回来时按离开前的状态接着播，位置不动。 */
onDeactivated(() => {
  popover.value = null
  playerRef.value?.pauseForLeave()
})

onActivated(() => {
  playerRef.value?.resumeAfterReturn()
})
</script>

<template>
  <div class="group-page">
    <header class="top">
      <button class="back" type="button" @click="router.push('/context')">
        <NIcon :component="ChevronBackOutline" :size="15" />
        所有组
      </button>
      <div class="head-main">
        <h1>{{ group?.title || '语境学习' }}</h1>
        <span class="sub">{{ episodes.length }} 集 · {{ currentBookName }}</span>
      </div>
      <div class="head-actions">
        <NSelect
          v-model:value="scope"
          :options="SCOPE_OPTIONS"
          size="small"
          style="width: 124px"
          :disabled="!activeEpisode"
        />
        <NButton v-if="group" size="small" secondary @click="groupEditorOpen = true">
          <template #icon><NIcon :component="CreateOutline" /></template>
          编辑组
        </NButton>
      </div>
    </header>

    <div v-if="pageError" class="page-error">{{ pageError }}</div>

    <div v-else class="workspace">
      <section class="stage">
        <div v-if="!episodes.length" class="stage-blank">
          <h2>这个组还空着</h2>
          <p>加一集吧：选视频 + 选字幕，软件只高亮你词库里有的词。</p>
          <NButton type="primary" @click="importOpen = true">
            <template #icon><NIcon :component="AddOutline" /></template>
            新建第一集
          </NButton>
        </div>

        <template v-else-if="activeEpisode">
          <ContextPlayer
            v-if="hasVideo"
            ref="playerRef"
            :source-type="activeEpisode.sourceType"
            :source="activeEpisode.source"
            :proxy-base="proxyBase"
            :caption="activeCaption"
            :show-caption="captionOn"
            :subtitle-offset-ms="delayMs"
            @time="onTime"
            @tick="onTick"
            @ready="onVideoReady"
            @shot="onShot"
            @caption-toggle="setCaption"
            @caption-mode="onCaptionMode"
          />
          <div v-else class="no-video">这一集只有字幕，没有视频</div>

          <div class="subs-wrap">
            <p v-if="translateError" class="trans-error">
              <span>{{ translateError }}</span>
              <button type="button" @click="loadTranslations">重试</button>
            </p>
            <p v-else-if="translateWarning" class="trans-warning">
              <span>{{ translateWarning }}</span>
              <button type="button" @click="loadTranslations">重试</button>
            </p>
            <p v-else-if="glossPending" class="trans-loading">正在按句子生成逐词简注…</p>
            <p v-if="lengthGap && delayMs === 0" class="sync-hint">
              视频比字幕长 {{ (lengthGap / 1000).toFixed(1) }} 秒，多半差了个片头。字幕若总比画面快，点下方
              <b>+0.5s</b> 让字幕往后挪。
            </p>

            <div class="study-stage">
              <SubtitleStudyCard
                :title="activeEpisode.title"
                :line="studyLine"
                :active-word="activeWord"
                :mode="cardMode"
                :mode-options="cardModeOptions"
                :mode-label="cardModeLabel"
                :translation="showTranslation ? (translations[activeIndex] || '') : ''"
                :word-glosses="studyWordGlosses"
                :more-options="moreOptions"
                :loading="loading"
                :parse-error="parseError"
                :translating="translating"
                :translation-ready="translationLoaded"
                :delay-ms="delayMs"
                @mode="setCardMode"
                @delay="shiftDelay"
                @delay-reset="resetDelay"
                @more="onMore"
                @word="onWord"
              />
            </div>

            <div class="study-foot">
              <span class="stats">{{ statsLine }}</span>
              <span v-if="hitRate" class="rate">{{ hitRate }}</span>
              <span class="legend">
                <i class="dot new" />未学
                <i class="dot due" />待复习
                <i class="dot learning" />学习中
                <i class="dot mastered" />已掌握
              </span>
            </div>
          </div>
        </template>
      </section>

      <aside class="side">
        <!-- 标签栏：详情 / 字幕 / 标记 -->
        <div class="side-tabs">
          <button
            v-for="tab in SIDE_TABS"
            :key="tab.value"
            type="button"
            class="side-tab"
            :class="{ active: sideTab === tab.value }"
            @click="setSideTab(tab.value)"
          >
            {{ tab.label }}
          </button>
        </div>

        <div class="side-scroll">
          <!-- ── 详情 ── -->
          <template v-if="sideTab === 'detail'">
            <div class="side-group">
              <div class="side-cover" :style="groupCoverUrl() ? undefined : groupCoverStyle()">
                <img v-if="groupCoverUrl()" :src="groupCoverUrl()" alt="组封面" />
                <span v-else class="side-initial">{{ (group?.title || '组').slice(0, 2) }}</span>
              </div>
              <h2>{{ group?.title }}</h2>
              <p class="side-desc">{{ group?.description || '还没有写简介。' }}</p>
            </div>

            <div class="ep-head">
              <span class="ep-head-title">选集</span>
              <span class="ep-count">{{ episodes.length }}</span>
              <NButton size="tiny" secondary class="ep-new" @click="importOpen = true">
                <template #icon><NIcon :component="AddOutline" /></template>
                新建集
              </NButton>
            </div>

            <div class="ep-list">
              <div
                v-for="(ep, i) in episodes"
                :key="ep.id"
                class="ep"
                :class="{ active: ep.id === activeId }"
                role="button"
                tabindex="0"
                @click="openEpisode(ep)"
                @keydown.enter="openEpisode(ep)"
              >
                <span class="ep-no">{{ i + 1 }}</span>
                <div class="ep-thumb" :style="coverOf(ep) ? undefined : thumbStyle(ep)">
                  <img v-if="coverOf(ep)" :src="coverOf(ep)" :alt="ep.title" loading="lazy" />
                  <span v-else class="ep-thumb-text">{{ i + 1 }}</span>
                </div>
                <div class="ep-text">
                  <span class="ep-title">{{ ep.title }}</span>
                  <span class="ep-meta">
                    {{ sourceLabel(ep) }}
                    <template v-if="group?.lastMaterialId === ep.id"> · 上次播放</template>
                  </span>
                </div>
                <NDropdown
                  trigger="click"
                  :options="episodeMenu(ep)"
                  @select="(key) => onEpisodeMenu(String(key), ep)"
                >
                  <button class="ep-more" type="button" title="更多操作" @click.stop>⋯</button>
                </NDropdown>
              </div>
            </div>

            <p class="side-note">
              字幕只复制进本地数据目录，视频不复制不缓存；网络视频只做地址嵌入。
            </p>
          </template>

          <!-- ── 字幕 ── -->
          <template v-else-if="sideTab === 'subs'">
            <div class="side-sub-head">
              <span class="side-sub-title">字幕</span>
              <span class="ep-count">{{ parsed?.lines?.length ?? 0 }}</span>
              <button
                type="button"
                class="zh-toggle"
                :class="{ 'is-on': sideSubsZh }"
                title="显示 / 隐藏每行中文"
                @click="toggleSideSubsZh"
              >
                {{ sideSubsZh ? '中文开' : '中文关' }}
              </button>
            </div>

            <div v-if="loading" class="side-empty">正在解析字幕…</div>
            <div v-else-if="!parsed?.lines?.length" class="side-empty">这一集还没有字幕。</div>
            <div v-else class="line-list">
              <button
                v-if="sideSubsZh && !translationLoaded && !translating"
                type="button"
                class="line-zh-prompt"
                @click="loadTranslations"
              >
                这一集还没翻译，点这里加载中文
              </button>
              <p v-else-if="translating" class="line-zh-prompt is-muted">正在翻译这一集…</p>
              <button
                v-for="line in parsed.lines"
                :key="line.index"
                type="button"
                class="line-row"
                :class="{ active: line.index === activeIndex }"
                @click="seekToLine(line.startMs)"
              >
                <span class="line-no">{{ line.index + 1 }}</span>
                <span class="line-texts">
                  <span class="line-en">{{ line.text }}</span>
                  <span v-if="sideSubsZh && translations[line.index]" class="line-zh">
                    {{ translations[line.index] }}
                  </span>
                </span>
              </button>
            </div>
          </template>

          <!-- ── 命中单词 ── -->
          <template v-else-if="sideTab === 'words'">
            <div class="side-sub-head">
              <span class="side-sub-title">命中单词</span>
              <span class="ep-count">{{ hitWords.length }}</span>
              <button
                type="button"
                class="zh-toggle"
                :class="{ 'is-on': sideWordsZh }"
                title="显示 / 隐藏单词释义"
                @click="toggleSideWordsZh"
              >
                {{ sideWordsZh ? '中文开' : '中文关' }}
              </button>
            </div>

            <div v-if="loading" class="side-empty">正在解析字幕…</div>
            <div v-else-if="!hitWords.length" class="side-empty">
              这一集没有命中当前词书里的词。换个词书范围试试。
            </div>
            <div v-else class="line-list">
              <div v-for="(w, i) in hitWords" :key="w.wordId" class="word-row">
                <span class="line-no">{{ i + 1 }}</span>
                <div class="word-texts">
                  <span class="word-term">
                    {{ w.term }}
                    <span v-if="w.phonetic" class="word-phonetic">{{ w.phonetic }}</span>
                  </span>
                  <span v-if="sideWordsZh && w.meaning" class="word-meaning">{{ w.meaning }}</span>
                </div>
                <button
                  type="button"
                  class="word-play"
                  :class="{ 'is-playing': speakingTerm === w.term }"
                  :title="`朗读 ${w.term}`"
                  @click="speakTerm(w.term)"
                >
                  <NIcon :component="PlayOutline" :size="14" />
                </button>
              </div>
            </div>
          </template>

          <!-- ── 标记 ── -->
          <template v-else>
            <div class="side-sub-head">
              <span class="side-sub-title">标记的单词</span>
              <span class="ep-count">{{ markRows.length }}</span>
            </div>

            <div v-if="!markRows.length" class="side-empty">还没有标记的单词。点字幕里的词，在卡片里点「标记」。</div>
            <div v-else class="mark-list">
              <div v-for="row in markRows" :key="row.term" class="mark-row">
                <div class="mark-text">
                  <span class="mark-term">{{ row.term }}</span>
                  <span v-if="row.phonetic" class="mark-phonetic">{{ row.phonetic }}</span>
                  <span v-if="row.meaning" class="mark-meaning">{{ row.meaning }}</span>
                </div>
                <button
                  type="button"
                  class="mark-del"
                  title="取消标记"
                  @click="unmarkTerm(row.term)"
                >
                  <NIcon :component="CloseOutline" :size="13" />
                </button>
              </div>
            </div>
          </template>
        </div>
      </aside>
    </div>

    <!-- 点词卡片 -->
    <div v-if="popover" class="ctx-pop" :style="popStyle">
      <div class="pop-head">
        <div>
          <span class="pop-term">{{ popover.term }}</span>
          <span v-if="popover.phonetic" class="pop-phonetic">{{ popover.phonetic }}</span>
        </div>
        <button type="button" class="pop-close" title="关闭" @click="popover = null">
          <NIcon :component="CloseOutline" :size="14" />
        </button>
      </div>

      <p class="pop-meaning">
        {{ popover.meaning || (popover.loading ? '正在查词典…' : '词典里没查到这个词。') }}
      </p>

      <span v-if="popover.status" class="pop-status" :class="popover.status">
        {{ popover.status ? STATUS_TEXT[popover.status] : '' }}
      </span>

      <div class="pop-actions">
        <NButton v-if="popover.wordId != null" size="tiny" type="primary" @click="markWrong">
          加入错词本
        </NButton>
        <NButton size="tiny" secondary @click="toggleMark">
          <template #icon><NIcon :component="BookmarkOutline" /></template>
          {{ marks.includes(popover.term.toLowerCase()) ? '取消标记' : '标记' }}
        </NButton>
        <NButton size="tiny" quaternary @click="openDetail">查看详情</NButton>
      </div>
    </div>

    <ContextImportDialog
      v-model:show="importOpen"
      :group-id="Number.isFinite(groupId) ? groupId : null"
      @created="onEpisodeCreated"
    />
    <ContextGroupDialog v-model:show="groupEditorOpen" :group="group" @saved="onGroupSaved" />

    <NModal
      v-model:show="rename.open"
      preset="card"
      title="重命名这一集"
      :bordered="false"
      style="width: 420px"
    >
      <NInput v-model:value="rename.value" :maxlength="60" @keydown.enter="submitRename" />
      <template #footer>
        <div class="modal-footer">
          <NButton quaternary @click="rename.open = false">取消</NButton>
          <NButton type="primary" :disabled="!rename.value.trim()" @click="submitRename">保存</NButton>
        </div>
      </template>
    </NModal>
  </div>
</template>

<style scoped>
.group-page {
  display: flex;
  height: 100%;
  flex-direction: column;
  min-height: 0;
  background: var(--canvas);
}

.top {
  display: flex;
  flex: none;
  align-items: center;
  gap: 14px;
  padding: 14px 22px 10px;
}

.back {
  display: flex;
  flex: none;
  align-items: center;
  gap: 3px;
  border: 0;
  border-radius: 9px;
  padding: 5px 9px 5px 5px;
  background: transparent;
  font: inherit;
  font-size: 12px;
  color: var(--muted-ink);
  cursor: pointer;
}

.back:hover {
  background: var(--soft);
  color: var(--ink);
}

.head-main {
  display: flex;
  min-width: 0;
  flex: 1;
  align-items: baseline;
  gap: 10px;
}

.head-main h1 {
  overflow: hidden;
  margin: 0;
  font-size: 17px;
  font-weight: 700;
  color: var(--ink);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.head-main .sub {
  flex: none;
  font-size: 11px;
  color: var(--muted-2);
}

.head-actions {
  display: flex;
  flex: none;
  align-items: center;
  gap: 8px;
}

.page-error {
  padding: 60px 24px;
  text-align: center;
  font-size: 13px;
  color: var(--danger-ink);
}

.workspace {
  display: flex;
  flex: 1;
  min-height: 0;
  gap: 16px;
  padding: 0 22px 20px;
}

/* 左：上视频下字幕 */
.stage {
  display: flex;
  min-width: 0;
  flex: 1;
  flex-direction: column;
  overflow: hidden;
  border: 1px solid var(--line);
  border-radius: 18px;
  background: var(--surface);
}

.no-video {
  display: flex;
  flex: none;
  align-items: center;
  justify-content: center;
  height: 74px;
  border-bottom: 1px solid var(--line);
  background: var(--soft);
  font-size: 12px;
  color: var(--muted);
}

.stage-blank {
  display: flex;
  flex: 1;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 12px;
  padding: 40px;
  text-align: center;
}

.stage-blank h2 {
  margin: 0;
  font-size: 17px;
  color: var(--ink);
}

.stage-blank p {
  margin: 0;
  max-width: 460px;
  font-size: 12.5px;
  line-height: 1.8;
  color: var(--muted-ink);
}

.subs-head {
  display: flex;
  flex: none;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 8px 12px;
  border-bottom: 1px solid var(--line);
  padding: 8px 14px;
}

.subs-stats {
  display: flex;
  min-width: 0;
  flex: 1 1 220px;
  flex-wrap: wrap;
  align-items: baseline;
  gap: 2px 10px;
  overflow: hidden;
}

.subs-stats .title {
  overflow: hidden;
  min-width: 72px;
  max-width: 220px;
  font-size: 13px;
  font-weight: 600;
  color: var(--ink);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.subs-stats .stats {
  overflow: hidden;
  min-width: 0;
  font-size: 11px;
  color: var(--muted-ink);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.subs-stats .rate {
  overflow: hidden;
  min-width: 0;
  font-size: 11px;
  color: var(--primary);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.subs-tools {
  display: flex;
  flex: none;
  margin-left: auto;
  align-items: center;
  gap: 8px;
}

.delay {
  display: flex;
  align-items: center;
  border-radius: 8px;
  background: var(--soft);
  padding: 0 2px;
}

.delay-value {
  border: 0;
  background: transparent;
  padding: 0 4px;
  font: inherit;
  font-size: 10.5px;
  color: var(--muted-ink);
  white-space: nowrap;
  cursor: pointer;
}

.delay-value:hover {
  color: var(--ink);
}

.delay-value.is-set {
  font-weight: 600;
  color: var(--primary);
}

.legend {
  display: flex;
  align-items: center;
  gap: 5px;
  margin-right: 4px;
  font-size: 10.5px;
  color: var(--muted);
}

.dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  margin-left: 4px;
}

.dot.new {
  background: transparent;
  box-shadow: inset 0 0 0 1px var(--muted-2);
}

.dot.due {
  background: var(--primary);
}

.dot.learning {
  background: color-mix(in srgb, var(--primary) 55%, #fff);
}

.dot.mastered {
  background: var(--line-strong);
}

.subs-wrap {
  position: relative;
  display: flex;
  flex: 1;
  min-height: 0;
  flex-direction: column;
  overflow: hidden;
}

/* 字幕卡片铺满视频下方的区域 */
.study-stage {
  display: flex;
  flex: 1;
  min-height: 0;
  flex-direction: column;
  padding: 12px 14px 0;
}

.study-foot {
  display: flex;
  flex: none;
  flex-wrap: wrap;
  align-items: center;
  justify-content: center;
  gap: 4px 14px;
  padding: 10px 14px 12px;
}

.study-foot .stats,
.study-foot .rate {
  font-size: 10.5px;
  color: var(--muted-ink);
}

.study-foot .rate {
  color: var(--primary);
}

.trans-error,
.trans-warning,
.trans-loading {
  display: flex;
  flex: none;
  align-items: center;
  gap: 8px;
  margin: 0;
  max-height: 4.6em; /* 长提示自己滚，别把下方卡片挤到没高度、连带工具栏一起没 */
  overflow-y: auto;
  border-bottom: 1px solid var(--line);
  padding: 6px 14px;
  font-size: 11.5px;
  line-height: 1.6;
}

.trans-error {
  background: var(--danger-soft);
  color: var(--danger-ink);
}

.trans-warning {
  background: var(--amber-soft);
  color: var(--amber-ink);
}

.trans-error button,
.trans-warning button {
  border: 0;
  border-radius: 6px;
  padding: 2px 8px;
  background: var(--surface);
  font: inherit;
  font-size: 11px;
  color: inherit;
  cursor: pointer;
}

.trans-loading {
  background: var(--surface-2);
  color: var(--muted-ink);
}

.sync-hint {
  flex: none;
  margin: 0;
  max-height: 4.6em; /* 同上：长文本内部滚动，保住下方卡片高度 */
  overflow-y: auto;
  border-bottom: 1px solid var(--line);
  background: var(--amber-soft);
  padding: 7px 14px;
  font-size: 11.5px;
  line-height: 1.6;
  color: var(--amber-ink);
}

.sync-hint b {
  font-weight: 600;
}

.stage-note {
  padding: 40px 24px;
  text-align: center;
  font-size: 13px;
  color: var(--muted);
}

.stage-note.is-error {
  color: var(--danger-ink);
}

/* 右：组信息 + 选集 */
.side {
  display: flex;
  width: 330px;
  flex: none;
  flex-direction: column;
  overflow: hidden;
  border: 1px solid var(--line);
  border-radius: 18px;
  background: var(--surface);
}

.side-scroll {
  flex: 1;
  overflow-y: auto;
  padding: 14px 14px 10px;
}

/* 标签栏 */
.side-tabs {
  display: flex;
  flex: none;
  gap: 2px;
  border-bottom: 1px solid var(--line);
  padding: 8px 10px 0;
}

.side-tab {
  position: relative;
  border: 0;
  border-radius: 9px 9px 0 0;
  padding: 8px 14px;
  background: transparent;
  font: inherit;
  font-size: 12.5px;
  font-weight: 600;
  color: var(--muted-ink);
  cursor: pointer;
  transition:
    color var(--t-fast) var(--ease),
    background var(--t-fast) var(--ease);
}

.side-tab:hover {
  color: var(--primary);
  background: color-mix(in srgb, var(--primary) 6%, transparent);
}

.side-tab.active {
  color: var(--primary);
}

/* 当前标签下划线 */
.side-tab.active::after {
  content: '';
  position: absolute;
  right: 10px;
  bottom: -1px;
  left: 10px;
  height: 2px;
  border-radius: 2px;
  background: var(--primary);
}

/* 字幕 / 标记页的标题行 */
.side-sub-head {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-bottom: 10px;
}

.side-sub-title {
  font-size: 12.5px;
  font-weight: 700;
  color: var(--ink);
}

.zh-toggle {
  margin-left: auto;
  border: 1px solid color-mix(in srgb, var(--primary) 22%, var(--line));
  border-radius: 999px;
  padding: 3px 10px;
  background: var(--surface);
  font: inherit;
  font-size: 11px;
  font-weight: 600;
  color: var(--muted-ink);
  cursor: pointer;
  transition:
    color var(--t-fast) var(--ease),
    border-color var(--t-fast) var(--ease),
    background var(--t-fast) var(--ease);
}

.zh-toggle.is-on {
  border-color: var(--primary);
  background: color-mix(in srgb, var(--primary) 12%, var(--surface));
  color: var(--primary);
}

.side-empty {
  padding: 26px 10px;
  font-size: 12px;
  line-height: 1.7;
  color: var(--muted);
  text-align: center;
}

/* 字幕逐行列表 */
.line-list {
  display: flex;
  flex-direction: column;
  gap: 2px;
}

/* 本集还没翻译时的可点击提示 */
.line-zh-prompt {
  width: 100%;
  border: 1px dashed color-mix(in srgb, var(--primary) 30%, var(--line));
  border-radius: 9px;
  margin-bottom: 4px;
  padding: 6px 8px;
  background: transparent;
  font: inherit;
  font-size: 11px;
  color: var(--primary);
  text-align: center;
  cursor: pointer;
  transition: background var(--t-fast) var(--ease);
}

.line-zh-prompt:hover {
  background: color-mix(in srgb, var(--primary) 7%, transparent);
}

.line-zh-prompt.is-muted {
  border-style: solid;
  color: var(--muted);
  cursor: default;
}

.line-row {
  display: flex;
  width: 100%;
  align-items: flex-start;
  gap: 8px;
  border: 0;
  border-radius: 9px;
  padding: 6px 8px;
  background: transparent;
  font: inherit;
  text-align: left;
  cursor: pointer;
  transition: background var(--t-fast) var(--ease);
}

.line-row:hover {
  background: var(--soft);
}

.line-row.active {
  background: var(--primary-soft);
}

.line-no {
  width: 20px;
  flex: none;
  padding-top: 1px;
  font-size: 10.5px;
  font-variant-numeric: tabular-nums;
  color: var(--muted-2);
  text-align: right;
}

.line-row.active .line-no {
  color: var(--primary);
  font-weight: 700;
}

.line-texts {
  display: flex;
  min-width: 0;
  flex: 1;
  flex-direction: column;
  gap: 2px;
}

.line-en {
  font-size: 12.5px;
  line-height: 1.5;
  color: var(--ink);
}

.line-row.active .line-en {
  font-weight: 600;
}

.line-zh {
  font-size: 11.5px;
  line-height: 1.5;
  color: var(--muted-ink);
}

/* 命中单词列表 */
.word-row {
  display: flex;
  align-items: flex-start;
  gap: 8px;
  border-radius: 9px;
  padding: 6px 8px;
  transition: background var(--t-fast) var(--ease);
}

.word-row:hover {
  background: var(--soft);
}

.word-texts {
  display: flex;
  min-width: 0;
  flex: 1;
  flex-direction: column;
  gap: 2px;
}

.word-term {
  font-size: 12.5px;
  font-weight: 600;
  line-height: 1.5;
  color: var(--ink);
}

.word-phonetic {
  margin-left: 5px;
  font-size: 10.5px;
  font-weight: 400;
  color: var(--muted);
}

.word-meaning {
  font-size: 11.5px;
  line-height: 1.5;
  color: var(--muted-ink);
}

/* 右侧播放按钮 */
.word-play {
  display: inline-flex;
  width: 24px;
  height: 24px;
  flex: none;
  align-items: center;
  justify-content: center;
  border: 1px solid color-mix(in srgb, var(--primary) 20%, var(--line));
  border-radius: 50%;
  background: color-mix(in srgb, var(--primary) 7%, var(--surface));
  color: var(--primary);
  cursor: pointer;
  transition:
    background var(--t-fast) var(--ease),
    border-color var(--t-fast) var(--ease);
}

.word-play:hover {
  border-color: var(--primary);
  background: color-mix(in srgb, var(--primary) 16%, var(--surface));
}

.word-play.is-playing {
  border-color: var(--primary);
  background: var(--primary);
  color: #fff;
}

/* 标记列表 */
.mark-list {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.mark-row {
  display: flex;
  align-items: flex-start;
  gap: 8px;
  border: 1px solid var(--line);
  border-radius: 10px;
  padding: 8px 10px;
  background: var(--surface);
}

.mark-text {
  display: flex;
  min-width: 0;
  flex: 1;
  flex-direction: column;
  gap: 2px;
}

.mark-term {
  font-size: 13px;
  font-weight: 700;
  color: var(--ink);
}

.mark-phonetic {
  font-size: 11px;
  color: var(--muted);
}

.mark-meaning {
  font-size: 11.5px;
  line-height: 1.5;
  color: var(--muted-ink);
}

.mark-del {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 22px;
  height: 22px;
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: var(--muted);
  cursor: pointer;
  transition:
    background var(--t-fast) var(--ease),
    color var(--t-fast) var(--ease);
}

.mark-del:hover {
  background: var(--danger-soft);
  color: var(--danger-ink);
}

.side-cover {
  position: relative;
  display: flex;
  aspect-ratio: 16 / 9;
  align-items: center;
  justify-content: center;
  overflow: hidden;
  border-radius: 12px;
  background: var(--soft);
}

.side-cover img {
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.side-initial {
  font-size: 26px;
  font-weight: 700;
  color: rgb(40 50 80 / 0.5);
  letter-spacing: 2px;
}

.side-group h2 {
  margin: 12px 0 6px;
  font-size: 15px;
  font-weight: 700;
  color: var(--ink);
  line-height: 1.4;
}

.side-desc {
  margin: 0;
  font-size: 12px;
  line-height: 1.75;
  color: var(--muted-ink);
  white-space: pre-wrap;
}

.ep-head {
  display: flex;
  align-items: center;
  gap: 8px;
  margin: 16px 0 8px;
  padding-top: 12px;
  border-top: 1px solid var(--line);
}

.ep-head-title {
  font-size: 12.5px;
  font-weight: 600;
  color: var(--ink-2);
}

.ep-count {
  border-radius: 999px;
  background: var(--soft);
  padding: 1px 7px;
  font-size: 10.5px;
  color: var(--muted);
}

.ep-new {
  margin-left: auto;
}

.ep-list {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.ep {
  display: flex;
  align-items: center;
  gap: 9px;
  border-radius: 12px;
  padding: 7px 8px;
  cursor: pointer;
  transition: background var(--t-fast) var(--ease);
}

.ep:hover {
  background: var(--soft);
}

.ep.active {
  background: var(--primary-soft);
}

.ep-no {
  width: 14px;
  flex: none;
  font-size: 10.5px;
  color: var(--muted-2);
  text-align: center;
}

.ep.active .ep-no {
  color: var(--primary);
  font-weight: 700;
}

.ep-thumb {
  position: relative;
  display: flex;
  width: 72px;
  height: 41px;
  flex: none;
  align-items: center;
  justify-content: center;
  overflow: hidden;
  border-radius: 7px;
  background: var(--soft);
}

.ep-thumb img {
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.ep-thumb-text {
  font-size: 13px;
  font-weight: 700;
  color: rgb(40 50 80 / 0.45);
}

.ep-text {
  display: flex;
  min-width: 0;
  flex: 1;
  flex-direction: column;
  gap: 2px;
}

.ep-title {
  display: block;
  overflow: hidden;
  font-size: 12px;
  font-weight: 550;
  color: var(--ink);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.ep.active .ep-title {
  color: var(--primary);
  font-weight: 650;
}

.ep-meta {
  display: block;
  overflow: hidden;
  font-size: 10px;
  color: var(--muted-2);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.ep-more {
  flex: none;
  border: 0;
  border-radius: 6px;
  width: 22px;
  height: 22px;
  background: transparent;
  font: inherit;
  font-size: 13px;
  line-height: 1;
  color: var(--muted-2);
  cursor: pointer;
  opacity: 0;
  transition: opacity var(--t-fast) var(--ease);
}

.ep:hover .ep-more,
.ep.active .ep-more {
  opacity: 1;
}

.ep-more:hover {
  background: var(--surface);
  color: var(--ink);
}

.side-note {
  margin: 14px 0 0;
  border-top: 1px solid var(--line);
  padding-top: 10px;
  font-size: 10px;
  line-height: 1.65;
  color: var(--muted-2);
}

/* 点词卡片 */
.ctx-pop {
  position: fixed;
  z-index: 60;
  border: 1px solid var(--line);
  border-radius: 14px;
  background: var(--surface);
  box-shadow: var(--sh-md);
  padding: 12px 13px;
}

.pop-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 8px;
}

.pop-term {
  font-size: 16px;
  font-weight: 700;
  color: var(--ink);
}

.pop-phonetic {
  margin-left: 6px;
  font-size: 11.5px;
  color: var(--muted);
}

.pop-close {
  display: flex;
  border: 0;
  border-radius: 6px;
  padding: 3px;
  background: transparent;
  color: var(--muted-2);
  cursor: pointer;
}

.pop-close:hover {
  background: var(--soft);
  color: var(--ink);
}

.pop-meaning {
  margin: 8px 0 10px;
  font-size: 12.5px;
  line-height: 1.7;
  color: var(--ink-2);
}

.pop-status {
  display: inline-block;
  border-radius: 6px;
  padding: 1px 7px;
  font-size: 10.5px;
  font-weight: 600;
}

.pop-status.new {
  background: var(--soft);
  color: var(--muted-ink);
}

.pop-status.due {
  background: var(--primary-soft);
  color: var(--primary);
}

.pop-status.learning {
  background: var(--amber-soft);
  color: var(--amber-ink);
}

.pop-status.mastered {
  background: var(--green-soft);
  color: var(--green-ink);
}

.pop-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  margin-top: 12px;
}

.modal-footer {
  display: flex;
  justify-content: flex-end;
  gap: 10px;
}

/* 右侧栏一占位，左边就窄了：图例最先让路 */
@media (max-width: 1500px) {
  .legend {
    display: none;
  }
}

@media (max-width: 1320px) {
  .side {
    width: 300px;
  }
}

@media (max-width: 1120px) {
  .side {
    width: 268px;
  }

  .subs-stats .stats {
    display: none;
  }
}
</style>
