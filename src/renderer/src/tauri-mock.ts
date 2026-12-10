/**
 * 纯浏览器里预览界面用的假数据桥接：既不在 Tauri 环境、也没有现成桥接时加载。
 * 不参与真实业务，真正的调用由 tauri-api.ts 走 invoke 完成。
 */
import { DEFAULT_SETTINGS } from '@shared/types'
import type {
  AiModel,
  AiProvider,
  CardData,
  ContextGroup,
  ContextMaterial,
  ContextWord,
  DashboardState,
  DayStat,
  DictHit,
  GanciApi,
  ImportResult,
  ListInfo,
  LookupHit,
  ParsedSubtitle,
  RoundPlan,
  Settings,
  SettingsBundle,
  StatsOverview,
  SubtitleLine,
  TokenSpan,
  TtsVoice,
  UnitInfo,
  WordDetail,
  WordRow,
} from '@shared/types'

const now = Date.now()
const day = 86_400_000

const lists: ListInfo[] = [
  { id: 1, name: '四级核心词', remark: '2026 上半年冲刺', wordCount: 186, dueCount: 24, unitCount: 2, learnOrder: null },
  { id: 2, name: '考研高频', remark: '阅读真题整理', wordCount: 115, dueCount: 8, unitCount: 0, learnOrder: null },
]

/** 只存在词典、不在任何词书里的示例词，用来预览全局搜索 */
const dictExtra: DictHit[] = [
  { term: 'resilience', phonetic: '/rɪˈzɪliəns/', meaning: 'n. 韧性；恢复力' },
  { term: 'ephemeral', phonetic: '/ɪˈfemərəl/', meaning: 'adj. 短暂的；转瞬即逝的' },
  { term: 'ubiquitous', phonetic: '/juːˈbɪkwɪtəs/', meaning: 'adj. 无处不在的' },
  { term: 'meticulous', phonetic: '/məˈtɪkjələs/', meaning: 'adj. 一丝不苟的；极仔细的' },
  { term: 'ambiguous', phonetic: '/æmˈbɪɡjuəs/', meaning: 'adj. 模棱两可的；含糊的' },
  { term: 'coherent', phonetic: '/koʊˈhɪrənt/', meaning: 'adj. 连贯的；有条理的' },
  { term: 'tenacious', phonetic: '/təˈneɪʃəs/', meaning: 'adj. 顽强的；坚持不懈的' },
  { term: 'candid', phonetic: '/ˈkændɪd/', meaning: 'adj. 坦率的；直言不讳的' },
  { term: 'pragmatic', phonetic: '/præɡˈmætɪk/', meaning: 'adj. 务实的；实用主义的' },
  { term: 'abundant', phonetic: '/əˈbʌndənt/', meaning: 'adj. 丰富的；充裕的' },
  { term: 'scrutinize', phonetic: '/ˈskruːtənaɪz/', meaning: 'v. 仔细检查；审视' },
  { term: 'compel', phonetic: '/kəmˈpel/', meaning: 'v. 强迫；迫使' },
]

const units: UnitInfo[] = [
  { id: 1, listId: 1, name: 'Unit 1 基础', position: 1, wordCount: 120, dueCount: 14 },
  { id: 2, listId: 1, name: 'Unit 2 进阶', position: 2, wordCount: 66, dueCount: 10 },
]

const words: WordRow[] = [
  { id: 1, listId: 1, unitId: 1, unitName: 'Unit 1 基础', term: 'abandon', phonetic: '/əˈbændən/', meaning: 'v. 放弃；抛弃', example: 'He abandoned the plan halfway.', tags: 'cet4', needMeaning: 0, createdAt: now - day * 40, intervalDays: 6, dueAt: now + day, reps: 4, lapses: 1, lastRating: 1 },
  { id: 2, listId: 1, unitId: 1, unitName: 'Unit 1 基础', term: 'deliberate', phonetic: '/dɪˈlɪbərət/', meaning: 'adj. 故意的；深思熟虑的', example: 'It was a deliberate attempt to mislead.', tags: 'cet4', needMeaning: 1, createdAt: now - day * 30, intervalDays: 2, dueAt: now - day, reps: 3, lapses: 2, lastRating: 0 },
  { id: 3, listId: 1, unitId: 2, unitName: 'Unit 2 进阶', term: 'inevitable', phonetic: '/ɪnˈevɪtəbl/', meaning: 'adj. 不可避免的', example: 'Delay was inevitable after the storm.', tags: 'cet4', needMeaning: 0, createdAt: now - day * 25, intervalDays: 9, dueAt: now + day * 3, reps: 5, lapses: 0, lastRating: 1 },
  { id: 4, listId: 2, unitId: null, unitName: '', term: 'compelling', phonetic: '/kəmˈpelɪŋ/', meaning: 'adj. 令人信服的；引人入胜的', example: 'She made a compelling argument.', tags: 'kaoyan', needMeaning: 1, createdAt: now - day * 18, intervalDays: 1, dueAt: now - 3_600_000, reps: 2, lapses: 3, lastRating: 0 },
  { id: 5, listId: 2, unitId: null, unitName: '', term: 'scrutiny', phonetic: '/ˈskruːtəni/', meaning: 'n. 仔细审查', example: 'The policy came under public scrutiny.', tags: 'kaoyan', needMeaning: 0, createdAt: now - day * 12, intervalDays: 4, dueAt: now + 3_600_000, reps: 3, lapses: 1, lastRating: 1 },
]

/** 浏览器预览里的「自定义悬浮球图标」：内存态，刷新页面就回默认 */
let mockBallImage: string | null = null

/** 现画一张带渐变的图，代替原生选图对话框，好验证圆形裁剪的交互 */
function mockBallSample(): string {
  const canvas = document.createElement('canvas')
  canvas.width = 640
  canvas.height = 420
  const ctx = canvas.getContext('2d')
  if (!ctx) return ''
  const grad = ctx.createLinearGradient(0, 0, 640, 420)
  grad.addColorStop(0, '#4D70F5')
  grad.addColorStop(1, '#44B9A6')
  ctx.fillStyle = grad
  ctx.fillRect(0, 0, 640, 420)
  ctx.fillStyle = 'rgba(255, 255, 255, 0.9)'
  ctx.beginPath()
  ctx.arc(320, 210, 110, 0, Math.PI * 2)
  ctx.fill()
  ctx.fillStyle = '#202B59'
  ctx.font = 'bold 104px sans-serif'
  ctx.textAlign = 'center'
  ctx.textBaseline = 'middle'
  ctx.fillText('A', 320, 214)
  return canvas.toDataURL('image/png')
}

let settings: Settings = {
  ...DEFAULT_SETTINGS,
  activeListId: 1,
  // 预览里直接打开翻译开关，方便看整句译文的效果
  contextTranslateEnabled: true,
  translationModelId: 1,
}

const bundle: SettingsBundle = {
  settings,
  dictionary: {
    loaded: true,
    count: 12_486,
    source: 'build-in ecdict',
    generatedAt: '2026-10-01',
    bytes: 4_120_576,
  },
  dataDir: 'C:\\Users\\Public\\Documents\\gancigong-data',
}

const dashboard: DashboardState = {
  nextFireAt: now + 12 * 60_000,
  scheduleSetAt: now - 8 * 60_000,
  nextFireReason: 'scheduled',
  activeListId: 1,
  activeListName: '四级核心词',
  dueToday: 32,
  dueTomorrow: 24,
  dueAfterTomorrow: 16,
  reviewDue: 18,
  mastered: 128,
  fresh: 64,
  dailyNewWords: 10,
  newToday: 4,
  needMeaning: 9,
  totalWords: 186,
  delayUsed: 1,
  delayQuota: 3,
  delayMinutes: 10,
  mode: 'gentle',
  lockLevel: 'app',
  roundsToday: 2,
  wordsToday: 20,
  recentRounds: [
    { id: 3, plannedAt: now - 3 * 3_600_000, mode: 'gentle', planned: 10, rated: 10, status: 'done', knowRate: 80 },
    { id: 2, plannedAt: now - 5 * 3_600_000, mode: 'gentle', planned: 10, rated: 9, status: 'aborted', knowRate: 67 },
    { id: 1, plannedAt: now - 7 * 3_600_000, mode: 'gentle', planned: 10, rated: 10, status: 'done', knowRate: 90 },
  ],
  windows: DEFAULT_SETTINGS.windows,
  intervalMinutes: 20,
  schedulerActive: true,
  wrongToday: 0,
  wrongTotal: 0,
}

const daily: DayStat[] = Array.from({ length: 7 }, (_, i) => {
  const d = new Date(now - (6 - i) * day)
  const words = [12, 18, 0, 24, 20, 16, 20][i]
  const known = Math.round(words * [0.75, 0.83, 0, 0.79, 0.85, 0.81, 0.8][i])
  return { day: d.toISOString().slice(0, 10), words, known, rate: words ? known / words : null }
})

const stats: StatsOverview = {
  counts: { total: words.length, mastered: 128, fresh: 64, needMeaning: 9, dueNow: 32 },
  daily,
  topLapses: words.slice(0, 5).map((w) => ({
    term: w.term,
    meaning: w.meaning,
    lapses: w.lapses ?? 0,
    reps: w.reps ?? 0,
    intervalDays: w.intervalDays ?? 0,
  })),
  streak: 6,
  wordsToday: 20,
  knowRateToday: 80,
  delay: { used: 1, quota: 3, left: 2 },
  roundsDone: 2,
  nextFireAt: dashboard.nextFireAt,
  settings: { mode: 'gentle', lockLevel: 'app' },
}

const cards: CardData[] = words.slice(0, 3).map((w, i) => ({
  wordId: w.id,
  term: w.term,
  phonetic: w.phonetic,
  meaning: w.meaning,
  example: w.example,
  forms: [{ form: 'abandoned', label: '过去式' }],
  mode: i === 0 ? 'spell' : 'choice',
  options: i === 0 ? [] : [w.meaning, 'adj. 不可避免的', 'n. 仔细审查'],
}))

const plan: RoundPlan = {
  roundId: 1,
  mode: 'gentle',
  lockLevel: 'app',
  ttsEnabled: true,
  delayQuotaLeft: 2,
  cards,
}

/* ------------------------------------------------------------------ *
 * 语境学习（浏览器预览用的假数据）
 * ------------------------------------------------------------------ */

const demoProviders: AiProvider[] = [
  {
    id: 1,
    name: '智谱 GLM',
    baseUrl: 'https://open.bigmodel.cn/api/paas/v4',
    apiKey: 'preview-only',
    createdAt: Date.now() - 86_400_000,
  },
]

const demoModelRows: AiModel[] = [
  {
    id: 1,
    providerId: 1,
    providerName: '智谱 GLM',
    model: 'glm-4-flash',
    enabled: true,
    createdAt: Date.now() - 86_400_000,
  },
  {
    id: 2,
    providerId: 1,
    providerName: '智谱 GLM',
    model: 'glm-4.7-flash',
    enabled: true,
    createdAt: Date.now() - 86_400_000,
  },
]

const demoGroups: ContextGroup[] = [
  {
    id: 1,
    title: 'TED · 逆境与选择',
    description:
      '挑了几段讲「人在压力下怎么选」的演讲。字幕里的词基本都来自四级核心词，适合通勤时看一集。',
    cover: null,
    createdAt: now - day * 5,
    lastOpenedAt: now - 3_600_000,
    lastMaterialId: 2,
    episodeCount: 3,
    fallbackCover: null,
    lastEpisodeNo: 2,
  },
  {
    id: 2,
    title: '技术演讲 · 算法与生活',
    description: '工程师视角的短演讲，术语多一些，配合词库里的考研词看。',
    cover: null,
    createdAt: now - day * 2,
    lastOpenedAt: null,
    lastMaterialId: null,
    episodeCount: 1,
    fallbackCover: null,
    lastEpisodeNo: 0,
  },
]

const demoMaterials: ContextMaterial[] = [
  {
    id: 1,
    groupId: 1,
    title: '01 · 四个月前，我的房子被抄了',
    sourceType: 'none',
    source: '',
    subtitlePath: 'context/demo.srt',
    createdAt: now - day * 5,
    lastOpenedAt: now - day * 2,
    subtitleDelayMs: 0,
    cover: null,
  },
  {
    id: 2,
    groupId: 1,
    title: '02 · 在斯坦福的那段对话',
    sourceType: 'none',
    source: '',
    subtitlePath: 'context/demo.srt',
    createdAt: now - day * 4,
    lastOpenedAt: now - 3_600_000,
    subtitleDelayMs: 0,
    cover: null,
  },
  {
    id: 3,
    groupId: 1,
    title: '03 · 比特币与 AI',
    sourceType: 'none',
    source: '',
    subtitlePath: 'context/demo.srt',
    createdAt: now - day * 3,
    lastOpenedAt: null,
    subtitleDelayMs: 0,
    cover: null,
  },
  {
    id: 4,
    groupId: 2,
    title: '01 · 调度算法为什么反直觉',
    sourceType: 'none',
    source: '',
    subtitlePath: 'context/demo.srt',
    createdAt: now - day * 2,
    lastOpenedAt: null,
    subtitleDelayMs: 0,
    cover: null,
  },
]

const demoLines: Omit<SubtitleLine, 'tokens'>[] = [
  {
    index: 0,
    startMs: 0,
    endMs: 4_200,
    text: 'We often abandon the plan halfway, and then wonder why nothing changes.',
  },
  {
    index: 1,
    startMs: 4_200,
    endMs: 8_800,
    text: 'The delay was inevitable, but the way we handled it was deliberate.',
  },
  {
    index: 2,
    startMs: 8_800,
    endMs: 13_000,
    text: 'She made a compelling argument that survived years of public scrutiny.',
  },
  {
    index: 3,
    startMs: 13_000,
    endMs: 17_400,
    text: 'Resilience is not a talent; it is a habit built by deliberate practice.',
  },
]

const demoMarks = new Map<number, Set<string>>()

/** 预览环境里的几个常见词形，够演示「词形还原」这件事 */
const demoInflections: Record<string, string> = {
  abandoned: 'abandon',
  abandoning: 'abandon',
  deliberated: 'deliberate',
  inevitably: 'inevitable',
  scrutinized: 'scrutiny',
}

/** 预览用的迷你词典：够演示「逐词中文简注」这件事 */
const demoGloss: Record<string, string> = {
  we: '我们', often: '经常', abandon: '放弃', the: '这', plan: '计划',
  halfway: '半途', and: '和', then: '然后', wonder: '想知道', why: '为什么',
  nothing: '没有东西', changes: '改变', delay: '延迟', was: '是',
  inevitable: '不可避免的', but: '但是', way: '方式', handled: '处理',
  it: '它', deliberate: '深思熟虑的', she: '她', made: '做出',
  a: '一个', compelling: '强制的', argument: '论点', that: '那个',
  survived: '幸存', years: '年', of: '的', public: '公共的', scrutiny: '细看',
  resilience: '韧性', is: '是', not: '不', talent: '天赋',
  habit: '习惯', built: '建立', by: '通过', practice: '练习',
  so: '所以', i: '我', became: '变得', very: '非常', interested: '感兴趣的',
}

function demoStatus(w: WordRow): ContextWord['status'] {
  const reps = w.reps ?? 0
  const minutes = w.intervalMinutes ?? (w.intervalDays ?? 0) * 1_440
  if (!reps && minutes === 0) return 'new'
  if (w.dueAt != null && w.dueAt <= Date.now()) return 'due'
  if (minutes >= 10_080) return 'mastered'
  return 'learning'
}

function demoParse(): ParsedSubtitle {
  const vocab = new Map<string, WordRow>()
  for (const w of words) vocab.set(w.term.toLowerCase(), w)

  const matched = new Map<number, ContextWord>()
  let occurrences = 0
  let totalWords = 0

  const lines: SubtitleLine[] = demoLines.map((line, lineIndex) => {
    const tokens: TokenSpan[] = []
    const re = /[A-Za-z]+(?:['’][A-Za-z]+)*/g
    let m: RegExpExecArray | null
    while ((m = re.exec(line.text)) !== null) {
      totalWords += 1
      const surface = m[0]
      const lower = surface.toLowerCase()
      let hit = vocab.get(lower)
      if (!hit && demoInflections[lower]) hit = vocab.get(demoInflections[lower])
      if (!hit) {
        const idx = lower.search(/['’]/)
        if (idx > 0) {
          const head = lower.slice(0, idx)
          hit = vocab.get(head) ?? vocab.get(demoInflections[head] ?? '')
        }
      }
      if (hit) {
        occurrences += 1
        const status = demoStatus(hit)
        matched.set(hit.id, {
          wordId: hit.id,
          term: hit.term,
          phonetic: hit.phonetic,
          meaning: hit.meaning,
          status,
        })
        tokens.push({
          start: m.index,
          end: m.index + surface.length,
          surface,
          gloss: hit.meaning.replace(/^[a-z]+\.\s*/i, '').split(/[,，;；]/)[0].trim(),
          term: hit.term,
          status,
          wordId: hit.id,
          startMs: null,
          endMs: null,
        })
      } else {
        tokens.push({
          start: m.index,
          end: m.index + surface.length,
          surface,
          gloss: demoGloss[lower] ?? '',
          term: null,
          status: null,
          wordId: null,
          startMs: null,
          endMs: null,
        })
      }
    }
    // 演示数据没有真实逐词轴，按词序把整句时间均分，好让预览也能看到逐词高亮
    const span = line.endMs - line.startMs
    tokens.forEach((t, i) => {
      t.startMs = line.startMs + Math.round((span * i) / tokens.length)
      t.endMs = line.startMs + Math.round((span * (i + 1)) / tokens.length)
    })
    return { ...line, index: lineIndex, tokens }
  })

  return {
    lines,
    matchedCount: matched.size,
    occurrences,
    totalWords,
    durationMs: demoLines[demoLines.length - 1]?.endMs ?? 0,
    words: [...matched.values()].sort((a, b) => a.term.localeCompare(b.term)),
  }
}

/** 预览用的整句译文，按原文精确匹配；真实环境走大模型 */
const demoTranslations: Record<string, string> = {
  'We often abandon the plan halfway, and then wonder why nothing changes.':
    '我们常常半途就放弃了计划，然后又纳闷为什么什么都没变。',
  'The delay was inevitable, but the way we handled it was deliberate.':
    '延迟已经不可避免，但我们处理它的方式是经过深思熟虑的。',
  'She made a compelling argument that survived years of public scrutiny.':
    '她提出了一个令人信服的论点，经受了多年公众审视。',
  'Resilience is not a talent; it is a habit built by deliberate practice.':
    '韧性不是一种天赋，而是靠刻意练习养成的习惯。',
}

/**
 * 预览用的逐词简注：真实环境会带着整句去问模型，这里只是按词表造几条，
 * 让界面能看到「同一个词在不同句子里注不同义」的效果。
 */
const demoGlosses: Record<string, string> = {
  abandon: '放弃',
  plan: '计划',
  halfway: '半途',
  wonder: '纳闷',
  change: '改变',
  delay: '延迟',
  inevitable: '难免的',
  deliberate: '刻意的',
  compelling: '有说服力的',
  argument: '论点',
  survive: '经受住',
  scrutiny: '审视',
  resilience: '韧性',
  talent: '天赋',
  habit: '习惯',
  practice: '练习',
}

function dictAll(): DictHit[] {
  const fromWords: DictHit[] = words.map((w) => ({
    term: w.term,
    phonetic: w.phonetic,
    meaning: w.meaning,
  }))
  return [...fromWords, ...dictExtra]
}

function lookup(term: string): LookupHit | null {
  const q = term.trim().toLowerCase()
  const word = words.find((w) => w.term.toLowerCase() === q)
  if (word) {
    return {
      term: word.term,
      phonetic: word.phonetic,
      meaning: word.meaning,
      tags: word.tags ? word.tags.split(',') : [],
      forms: [{ form: `${word.term}s`, label: '复数' }],
    }
  }
  const extra = dictExtra.find((e) => e.term.toLowerCase() === q)
  if (!extra) return null
  return {
    term: extra.term,
    phonetic: extra.phonetic,
    meaning: extra.meaning,
    tags: [],
    forms: [{ form: `${extra.term}s`, label: '复数' }],
  }
}

const CJK_RE = /[\u3400-\u4DBF\u4E00-\u9FFF]/

function searchDict(query: string, limit = 8): DictHit[] {
  const q = query.trim().toLowerCase()
  if (!q) return []
  const cjk = CJK_RE.test(q)
  const seen = new Set<string>()
  const out: { rank: number; pos: number; len: number; hit: DictHit }[] = []

  for (const hit of dictAll()) {
    const key = hit.term.toLowerCase()
    if (seen.has(key)) continue
    if (!cjk) {
      const rank = key === q ? 0 : key.startsWith(q) ? 1 : key.includes(q) ? 2 : -1
      if (rank < 0) continue
      seen.add(key)
      out.push({ rank, pos: 0, len: key.length, hit })
      continue
    }
    const pos = hit.meaning.indexOf(q)
    if (pos < 0) continue
    seen.add(key)
    out.push({ rank: 5, pos, len: hit.meaning.length, hit })
  }

  return out
    .sort(
      (a, b) =>
        a.rank - b.rank ||
        a.pos - b.pos ||
        a.len - b.len ||
        a.hit.term.localeCompare(b.hit.term)
    )
    .slice(0, limit)
    .map((item) => item.hit)
}

function importResult(fileName: string): ImportResult {
  return {
    created: 0,
    updated: 0,
    skipped: 0,
    filledFromDict: 0,
    missingMeaning: 0,
    totalRows: 0,
    errors: [],
    fileName,
  }
}

const api: GanciApi = {
  settingsAll: async () => ({ ...bundle, settings }),
  settingsSet: async (patch: Partial<Settings>) => {
    settings = { ...settings, ...patch }
    return settings
  },

  // 浏览器预览里没有 Rust 后端，给空音频让 lib/tts.ts 退回系统语音
  ttsVoices: async () => [] as TtsVoice[],
  ttsSpeak: async () => ({ audio: '', engine: 'edge' as const }),

  themeState: async () => ({
    mode: settings.themeMode,
    accent: settings.themeAccent,
    backgroundUrl: null,
    scrim: settings.themeScrim,
  }),
  themeBackgroundPick: async () => null,
  themeBackgroundClear: async () => true,

  listsList: async () => lists,
  listsCreate: async (name: string, remark = '') => {
    const id = Math.max(...lists.map((l) => l.id)) + 1
    lists.push({ id, name, remark, wordCount: 0, dueCount: 0, unitCount: 0 })
    return id
  },
  listsRename: async (id, name, remark = '') => {
    const list = lists.find((l) => l.id === id)
    if (!list) return false
    list.name = name
    list.remark = remark
    return true
  },
  listsDelete: async (id) => {
    const index = lists.findIndex((l) => l.id === id)
    if (index < 0) return 0
    lists.splice(index, 1)
    return 1
  },

  listsSetOrder: async (id, order) => {
    const list = lists.find((l) => l.id === id)
    if (!list) return false
    list.learnOrder = order
    return true
  },
  listsResetProgress: async (id) => {
    let count = 0
    for (const w of words) {
      if (w.listId !== id) continue
      w.reps = 0
      w.lapses = 0
      w.intervalDays = 0
      w.intervalMinutes = 0
      w.dueAt = Date.now()
      w.lastRating = null
      count += 1
    }
    return count
  },

  unitsList: async (listId) => units.filter((u) => !listId || u.listId === listId),
  unitsCreate: async (listId, name) => {
    const id = Math.max(0, ...units.map((u) => u.id)) + 1
    units.push({
      id,
      listId,
      name,
      position: units.filter((u) => u.listId === listId).length + 1,
      wordCount: 0,
      dueCount: 0,
    })
    const list = lists.find((l) => l.id === listId)
    if (list) list.unitCount += 1
    return id
  },
  unitsRename: async (id, name) => {
    const unit = units.find((u) => u.id === id)
    if (!unit) return false
    unit.name = name
    return true
  },
  unitsDelete: async (id) => {
    const index = units.findIndex((u) => u.id === id)
    if (index < 0) return 0
    const listId = units[index].listId
    units.splice(index, 1)
    let moved = 0
    for (const w of words) {
      if (w.unitId === id) {
        w.unitId = null
        w.unitName = ''
        moved += 1
      }
    }
    const list = lists.find((l) => l.id === listId)
    if (list) list.unitCount = Math.max(0, list.unitCount - 1)
    return moved
  },

  wordsList: async (query) => {
    const keyword = (query.query ?? '').trim().toLowerCase()
    const dayStart = new Date()
    dayStart.setHours(0, 0, 0, 0)
    const endToday = dayStart.getTime() + 86_400_000 - 1
    const rows = words.filter(
      (w) =>
        (!query.listId || w.listId === query.listId) &&
        (query.unitId === undefined || query.unitId === null || (query.unitId === 0 ? w.unitId === null : w.unitId === query.unitId)) &&
        (!keyword || w.term.toLowerCase().includes(keyword) || w.meaning.includes(keyword)) &&
        (!query.needMeaningOnly || w.needMeaning === 1) &&
        (!query.scope ||
          query.scope === 'all' ||
          (query.scope === 'wrong' && (w.lapses ?? 0) > 0) ||
          (query.scope === 'learned' && (w.reps ?? 0) > 0) ||
          (query.scope === 'learnedToday' && (w.reps ?? 0) > 0) ||
          (query.scope === 'studiedToday' && (w.reps ?? 0) > 0) ||
          (query.scope === 'wrongReview' && (w.lapses ?? 0) > 0) ||
          (query.scope === 'reviewing' && (w.reps ?? 0) > 0 && (w.intervalMinutes ?? 0) < 10080) ||
          (query.scope === 'dueToday' && w.dueAt != null && w.dueAt <= endToday) ||
          (query.scope === 'fresh' && !(w.reps ?? 0)) ||
          (query.scope === 'mastered' && (w.intervalDays ?? 0) >= 7))
    )
    const offset = query.offset ?? 0
    const limit = query.limit ?? rows.length
    return { rows: rows.slice(offset, offset + limit), total: rows.length }
  },
  wordsCreate: async (listId, input) => {
    const unit = input.unitId ? units.find((u) => u.id === input.unitId) : null
    const row: WordRow = {
      id: Math.max(...words.map((w) => w.id)) + 1,
      listId,
      unitId: unit?.id ?? null,
      unitName: unit?.name ?? '',
      term: input.term,
      phonetic: input.phonetic ?? '',
      meaning: input.meaning ?? '',
      example: input.example ?? '',
      tags: input.tags ?? '',
      needMeaning: input.meaning ? 0 : 1,
      createdAt: Date.now(),
      intervalDays: 0,
      dueAt: Date.now(),
      reps: 0,
      lapses: 0,
      lastRating: null,
    }
    words.unshift(row)
    return { row, fromDictionary: false }
  },
  wordsUpdate: async (id, input) => {
    const row = words.find((w) => w.id === id)
    if (!row) throw new Error('单词不存在')
    const unit = input.unitId === undefined ? null : input.unitId ? units.find((u) => u.id === input.unitId) : null
    Object.assign(row, {
      term: input.term,
      phonetic: input.phonetic ?? '',
      meaning: input.meaning ?? '',
      example: input.example ?? '',
      tags: input.tags ?? '',
      needMeaning: input.meaning ? 0 : 1,
      ...(input.unitId === undefined ? {} : { unitId: unit?.id ?? null, unitName: unit?.name ?? '' }),
    })
    return row
  },
  wordsDelete: async (ids) => {
    let count = 0
    for (const id of ids) {
      const index = words.findIndex((w) => w.id === id)
      if (index >= 0) {
        words.splice(index, 1)
        count += 1
      }
    }
    return count
  },
  wordsMove: async (ids, unitId) => {
    const unit = unitId ? units.find((u) => u.id === unitId) : null
    let count = 0
    for (const w of words) {
      if (!ids.includes(w.id)) continue
      w.unitId = unit?.id ?? null
      w.unitName = unit?.name ?? ''
      count += 1
    }
    return count
  },
  wordDetail: async (): Promise<WordDetail | null> => null,
  wordsPickCsv: async () => null,
  wordsImport: async (path) => importResult(path.split(/[\\/]/).pop() ?? 'demo.csv'),
  wordsExport: async () => ({ count: words.length, path: bundle.dataDir + '\\words.csv' }),
  openDataDir: async () => bundle.dataDir,
  // 浏览器预览里没有 Rust 侧，给一份伪造的成功响应：既能看布局，也不会真联网
  updateCheck: async () => ({
    currentVersion: __APP_VERSION__,
    latestVersion: __APP_VERSION__,
    hasUpdate: false,
    releaseUrl: 'https://github.com/RayJenson/gancigong/releases',
    releaseName: '预览环境的假数据',
    notes: '',
    publishedAt: null,
    checkedAt: Date.now(),
  }),
  openExternal: async (url) => {
    // 预览里点「打开发布页」就开个新标签，别静默什么都不做
    window.open(url, '_blank', 'noopener')
  },
  dictLookup: async (term) => lookup(term),
  dictSearch: async (query, limit) => searchDict(query, limit),

  dashboardState: async () => dashboard,
  statsOverview: async () => stats,
  flowStatus: async () => ({
    nextFireAt: dashboard.nextFireAt,
    scheduleSetAt: dashboard.scheduleSetAt,
    reason: 'scheduled',
    schedulerActive: true,
    sessionRoundId: null,
    kioskEngaged: false,
    escapeShortcutReady: true,
    escapeShortcutCombo: 'Ctrl+Shift+X',
    delay: { used: 1, quota: 3, left: 2 },
  }),

  reviewStartNow: async () => ({ ok: true, roundId: 1 }),
  reviewPlan: async () => plan,
  reviewRate: async () => ({ nextDueAt: Date.now() + day, intervalDays: 1 }),
  reviewFinish: async () => true,
  reviewDelay: async () => ({ ok: true, left: 2, minutes: 10 }),
  reviewAbort: async () => true,
  reviewSkin: async () => true,

  learnPause: async () => true,
  learnResume: async () => true,
  learnStart: async () => ({ cards, wrongToday: [] }),
  learnWrongList: async () => [],
  learnWrongMark: async () => 1,
  learnFinish: async () => ({ rated: 0, known: 0, wrongToday: [] }),
  learnProgressGet: async () => null,
  learnProgressSave: async () => true,
  learnProgressClear: async () => true,

  wrongsList: async () =>
    words
      .filter((w) => (w.lapses ?? 0) > 0)
      .map((w) => ({
        wordId: w.id,
        term: w.term,
        phonetic: w.phonetic,
        meaning: w.meaning,
        lastWrongAt: now - 3_600_000,
      })),
  wrongsCounts: async () => {
    const total = words.filter((w) => (w.lapses ?? 0) > 0).length
    return { today: total, total }
  },
  wrongsRemove: async (wordIds) => wordIds.length,

  kioskStatus: async () => ({ engaged: false, pid: null }),

  floatMenuToggle: async () => {},
  floatMenuClose: async () => {},
  // 浏览器里没有原生选图对话框，临时画一张图把「选图 → 圆形裁剪 → 应用」整条路走通
  floatBallState: async () => ({ size: settings.floatBallSize, imageUrl: mockBallImage }),
  floatBallImagePick: async () => mockBallSample(),
  floatBallImageSave: async (data: string) => {
    mockBallImage = data
    return data
  },
  floatBallImageClear: async () => {
    mockBallImage = null
    return true
  },
  onFloatBallAppearance: () => () => {},
  openMain: async (path?: string) => {
    if (path && path.startsWith('/')) location.hash = `#${path}`
  },

  wordrainPick: async (count: number) =>
    words.slice(0, Math.max(1, count)).map((w) => ({
      id: w.id,
      term: w.term,
      phonetic: w.phonetic ?? '',
      meaning: w.meaning,
    })),
  wordrainLayout: async () => ({ laneHeight: 40, bubbleHeight: 64 }),
  wordrainStats: async () => ({
    total: words.length,
    wrong: words.filter((w) => (w.lapses ?? 0) > 0).length,
    due: 0,
    today: 0,
  }),
  wordrainState: async () => ({ snoozeUntil: 0, fullscreen: false }),
  wordrainSnooze: async () => {},
  wordrainClickable: async () => {},
  onWordRainFullscreen: () => () => {},
  onWordRainSnooze: () => () => {},
  onWordRainCursor: () => () => {},

  aiProvidersList: async () => demoProviders,
  aiProviderSave: async (provider: AiProvider) => {
    if (provider.id > 0) {
      const index = demoProviders.findIndex((p) => p.id === provider.id)
      if (index >= 0) demoProviders[index] = { ...provider }
      return demoProviders[index] ?? provider
    }
    const created = { ...provider, id: Math.max(0, ...demoProviders.map((p) => p.id)) + 1 }
    demoProviders.push(created)
    return created
  },
  aiProviderDelete: async (id: number) => {
    const index = demoProviders.findIndex((p) => p.id === id)
    if (index >= 0) demoProviders.splice(index, 1)
    for (let i = demoModelRows.length - 1; i >= 0; i -= 1) {
      if (demoModelRows[i].providerId === id) demoModelRows.splice(i, 1)
    }
    return true
  },
  aiModelsList: async () => demoModelRows,
  aiModelsSet: async (providerId: number, models: string[]) => {
    const provider = demoProviders.find((p) => p.id === providerId)
    const name = provider?.name ?? '未知服务商'
    for (let i = demoModelRows.length - 1; i >= 0; i -= 1) {
      if (demoModelRows[i].providerId === providerId && !models.includes(demoModelRows[i].model)) {
        demoModelRows.splice(i, 1)
      }
    }
    for (const model of models) {
      if (demoModelRows.some((m) => m.providerId === providerId && m.model === model)) continue
      demoModelRows.push({
        id: Math.max(0, ...demoModelRows.map((m) => m.id)) + 1,
        providerId,
        providerName: name,
        model,
        enabled: true,
        createdAt: Date.now(),
      })
    }
    return demoModelRows
  },
  aiFetchModels: async () => ['glm-4-flash', 'glm-4.7-flash', 'glm-4-air', 'glm-4-plus'],
  aiModelTest: async () => '正常（预览模式，没有真的联网）',

  contextGroupsList: async () =>
    demoGroups.map((g) => ({
      ...g,
      episodeCount: demoMaterials.filter((m) => m.groupId === g.id).length,
      fallbackCover:
        demoMaterials.find((m) => m.groupId === g.id && m.cover)?.cover ?? null,
      lastEpisodeNo: g.lastMaterialId
        ? demoMaterials.filter((m) => m.groupId === g.id && m.id <= (g.lastMaterialId ?? 0)).length
        : 0,
    })),
  contextGroupCreate: async (title, description, cover) => {
    const id = Math.max(0, ...demoGroups.map((g) => g.id)) + 1
    const group: ContextGroup = {
      id,
      title,
      description,
      cover: cover || null,
      createdAt: Date.now(),
      lastOpenedAt: null,
      lastMaterialId: null,
      episodeCount: 0,
      fallbackCover: null,
      lastEpisodeNo: 0,
    }
    demoGroups.unshift(group)
    return group
  },
  contextGroupUpdate: async (id, title, description, cover) => {
    const group = demoGroups.find((g) => g.id === id)
    if (!group) throw new Error('组不存在')
    if (title !== null) group.title = title
    if (description !== null) group.description = description
    if (cover !== null) group.cover = cover === '' ? null : cover
    return group
  },
  contextGroupDelete: async (id) => {
    const index = demoGroups.findIndex((g) => g.id === id)
    if (index < 0) return 0
    const count = demoMaterials.filter((m) => m.groupId === id).length
    demoGroups.splice(index, 1)
    for (let i = demoMaterials.length - 1; i >= 0; i -= 1) {
      if (demoMaterials[i].groupId === id) demoMaterials.splice(i, 1)
    }
    return count
  },
  contextGroupOpen: async (id) => {
    const group = demoGroups.find((g) => g.id === id)
    if (group) group.lastOpenedAt = Date.now()
    return true
  },
  contextGroupSetLast: async (id, materialId) => {
    const group = demoGroups.find((g) => g.id === id)
    if (group) {
      group.lastMaterialId = materialId
      group.lastOpenedAt = Date.now()
    }
    return true
  },
  contextPickCover: async () => null,
  contextSaveThumbnail: async () => '',
  contextScreenshotSave: async () => 'C:\\Users\\Mock\\Pictures\\赶词工\\ganci-mock.png',
  contextRevealFile: async () => {},
  contextExportPick: async () => null,
  contextExportZip: async () => ({ path: 'C:\\预览\\ganci.zip', groups: 1, episodes: 1, bytes: 1024 }),
  contextImportPick: async () => null,
  contextImportInspect: async (zipPath) => ({
    zipPath,
    groups: 1,
    episodes: 1,
    totalBytes: 1024,
    defaultDir: 'C:\\预览\\导入',
    freeBytes: 20 * 1024 * 1024 * 1024,
  }),
  contextImportZip: async () => ({ groups: 1, episodes: 1, dir: 'C:\\预览\\导入', bytes: 1024 }),
  contextPickFolder: async () => null,
  contextMediaUrl: async () => '',
  contextMaterialsList: async (groupId) =>
    groupId == null
      ? [...demoMaterials]
      : demoMaterials.filter((m) => m.groupId === groupId),
  // 预览里没有文件选择框，直接给一份示例字幕，至少能看高亮效果
  contextPickSubtitle: async () => ({ path: 'context/demo.srt', name: '示例字幕.srt' }),
  contextPickVideo: async () => null,
  contextMaterialCreate: async (groupId, title, sourceType, source, subtitlePath, cover) => {
    const id = Math.max(0, ...demoMaterials.map((m) => m.id)) + 1
    const material: ContextMaterial = {
      id,
      groupId,
      title,
      sourceType,
      source,
      subtitlePath,
      createdAt: Date.now(),
      lastOpenedAt: null,
      subtitleDelayMs: 0,
      cover: cover || null,
    }
    demoMaterials.push(material)
    return material
  },
  contextMaterialUpdate: async (id, title, cover) => {
    const material = demoMaterials.find((m) => m.id === id)
    if (!material) throw new Error('这一集不存在')
    if (title !== null) material.title = title
    if (cover !== null) material.cover = cover === '' ? null : cover
    return material
  },
  contextMaterialTouch: async (id) => {
    const material = demoMaterials.find((m) => m.id === id)
    if (material) material.lastOpenedAt = Date.now()
    return true
  },
  contextMaterialDelay: async (id, delayMs) => {
    const material = demoMaterials.find((m) => m.id === id)
    const clamped = Math.max(-60_000, Math.min(60_000, delayMs))
    if (material) material.subtitleDelayMs = clamped
    return clamped
  },
  contextMaterialDelete: async (id) => {
    const index = demoMaterials.findIndex((m) => m.id === id)
    if (index >= 0) demoMaterials.splice(index, 1)
    return true
  },
  contextMarksList: async (materialId) => [...(demoMarks.get(materialId) ?? [])],
  contextMarkToggle: async (materialId, term) => {
    const set = demoMarks.get(materialId) ?? new Set<string>()
    demoMarks.set(materialId, set)
    const key = term.toLowerCase()
    if (set.has(key)) {
      set.delete(key)
      return false
    }
    set.add(key)
    return true
  },
  contextParseSubtitle: async () => demoParse(),
  contextProxyBase: async () => 'http://gancimedia.localhost/',
  contextTranslate: async (texts: string[]) => {
    const translations = texts.map((t) => demoTranslations[t.trim()] ?? '')
    return {
      translations,
      cached: 0,
      fetched: translations.length,
      newly: translations.length,
      failed: 0,
      warning: '',
    }
  },
  contextGloss: async (sentences: string[], words: string[][]) => {
    const glosses = sentences.map((_, index) => {
      const map: Record<string, string> = {}
      for (const word of words[index] ?? []) {
        const hit = demoGlosses[word.trim().toLowerCase()]
        if (hit) map[word] = hit
      }
      return map
    })
    return { glosses, cached: 0, fetched: sentences.length, failed: 0, warning: '' }
  },

  onDataChanged: () => () => {},
  onNavigate: () => () => {},
  onScheduleChanged: () => () => {},
  onDelayDenied: () => () => {},
}

window.ganci = api
// 标记「这是浏览器里的假数据」，界面据此提示预览模式，别让人以为改动会落库
window.__GANCI_MOCK__ = true
