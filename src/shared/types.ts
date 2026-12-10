export type ReviewMode = 'gentle' | 'fullscreen'
/** 复习窗口伪装皮肤；Word 放大成 A4 文档窗口，VS Code / CMD 放大成对应窗口 */
export type ReviewSkin = 'default' | 'word' | 'vscode' | 'cmd'
/** auto = 新词默写、复习过的选义；spell = 固定默写；choice = 固定看词选义 */
export type PracticeMode = 'auto' | 'spell' | 'choice'
/** 背词顺序：按录入、按字母、随机 */
export type LearnOrder = 'created' | 'term' | 'random'
export type LockLevel = 'app' | 'kiosk'
/** light = 亮色；dark = 暗色；system = 跟随系统 */
export type ThemeMode = 'light' | 'dark' | 'system'
/** 主题色色板：远山蓝 / 翡翠绿 / 晴空蓝 / 玫瑰粉 / 葡萄紫 / 蜜橘橙 / 湖水青 */
export type ThemeAccent = 'blue' | 'pine' | 'ocean' | 'sakura' | 'violet' | 'amber' | 'slate'
/** 桌面飘词方向：rtl = 右往左（像字幕），ltr = 左往右 */
export type WordRainDirection = 'rtl' | 'ltr'
/** accent = 跟随主题色；solid = 固定颜色；random = 每词从主题调色板随机取 */
export type WordRainColorMode = 'accent' | 'solid' | 'random'
/** 取词来源：mix = 错词+待复习+今日新学 混合；wrong = 错词；due = 待复习；today = 今日新学 */
export type WordRainSource = 'mix' | 'wrong' | 'due' | 'today'
/** 飘词带放在哪块屏：primary = 主屏固定；cursor = 跟着鼠标走 */
export type WordRainDisplay = 'primary' | 'cursor'
/** 打字练习取词范围：全部 / 今日要复习 / 今日新学 / 已经学过 / 打错过 */
export type PracticeScope = 'all' | 'dueToday' | 'learnedToday' | 'learned' | 'wrong'
/** 练习巩固取词范围：今日已学回顾 / 错词回顾 / 复习中单词 */
export type ReinforceScope = 'studiedToday' | 'wrongReview' | 'reviewing'
/** 词表浏览的额外筛法：没学过 / 已掌握（间隔 >= 7 天） */
export type WordScope = PracticeScope | ReinforceScope | 'fresh' | 'mastered'
/** 0 = 不认识，1 = 认识 */
export type Rating = 0 | 1
export type RoundStatus = 'open' | 'done' | 'aborted' | 'skipped' | 'empty'

export interface TimeWindow {
  id: string
  start: string
  end: string
}

export interface Settings {
  windows: TimeWindow[]
  intervalMinutes: number
  wordsPerRound: number
  dailyNewWords: number
  mode: ReviewMode
  practiceMode: PracticeMode
  /** 取新词的顺序；复习到期词仍按到期时间排 */
  learnOrder: LearnOrder
  lockLevel: LockLevel
  lockAllDisplays: boolean
  delayQuotaPerDay: number
  delayMinutes: number
  ttsEnabled: boolean
  /** Edge TTS 发音人 id（见 ttsVoices()），空串 = 后端用默认音色 */
  ttsVoice: string
  /** 发音引擎：edge = 微软在线、youdao = 有道在线、system = 系统自带 */
  ttsEngine: TtsEngine
  /** 语音专用 HTTP 代理，如 http://127.0.0.1:7890；空串 = 直连 */
  ttsProxy: string
  autostart: boolean
  activeListId: number | null
  themeMode: ThemeMode
  themeAccent: ThemeAccent
  /** 自定义背景文件名（存于数据目录 theme/），空串表示无 */
  themeBackground: string
  /** 背景可见强度 0–100 */
  themeScrim: number
  /** 桌面悬浮球常驻开关 */
  floatBall: boolean
  /** 悬浮球上次的位置（逻辑像素），null = 默认位置 */
  floatX: number | null
  floatY: number | null
  /** 悬浮球直径（逻辑像素，不含外圈倒计时环），32–120 */
  floatBallSize: number
  /** 自定义球图标文件名（数据目录 floatball/ 下），空串 = 默认软件图标 */
  floatBallImage: string
  /** 启动后自动向 GitHub Releases 查一次有没有新版本 */
  updateAutoCheck: boolean
  /** 上次检查成功的时间戳（毫秒），null = 从没查过 */
  updateCheckedAt: number | null
  /** 语境学习：是否调用在线翻译（整句翻成中文） */
  contextTranslateEnabled: boolean
  /** 翻译用哪个模型（AiModel.id），null = 用第一个可用的 */
  translationModelId: number | null
  /** 语境内容导入的默认目录，空串 = 「文档/赶词工导入」 */
  contextImportDir: string

  /* ---- 桌面飘词（屏幕顶部横向滚动的单词） ---- */
  wordRain: boolean
  wordRainSource: WordRainSource
  /** 两次投放的最小间隔（秒） */
  wordRainMinInterval: number
  /** 两次投放的最大间隔（秒） */
  wordRainMaxInterval: number
  /** 每次投放几个词 */
  wordRainPerBatch: number
  /** 同屏最多同时存在几个词 */
  wordRainMaxLive: number
  /** 移动速度（逻辑像素/秒） */
  wordRainSpeed: number
  wordRainDirection: WordRainDirection
  wordRainFontSize: number
  /** 空串 = 用界面默认字体 */
  wordRainFontFamily: string
  wordRainColorMode: WordRainColorMode
  /** #RRGGBB，仅 colorMode = solid 时生效 */
  wordRainColor: string
  /** 整体不透明度 20–100 */
  wordRainOpacity: number
  /** 文字描边：浅色桌面/白底文档下白字会消失 */
  wordRainStroke: boolean
  /** 轨道条数 1–3 */
  wordRainLanes: number
  /** 飘词带距屏幕顶部距离（逻辑像素） */
  wordRainTopOffset: number
  /** 悬停展开释义时是否附带音标 */
  wordRainShowPhonetic: boolean
  /** 鼠标停住多久才认定为悬停（毫秒） */
  wordRainHoverDelay: number
  /** 只在设置里的复习时段内飘 */
  wordRainOnlyInWindow: boolean
  /** 前台是全屏应用（游戏 / 全屏视频）时不飘 */
  wordRainHideFullscreen: boolean
  /** 飘词带放在主屏还是跟着鼠标走 */
  wordRainDisplay: WordRainDisplay
}

/** 服务商：一个 Key 对应一家，下面挂若干模型 */
export interface AiProvider {
  /** 新建时传 0 */
  id: number
  /** 显示名，比如「智谱 GLM」 */
  name: string
  /** 不带 /chat/completions，例如 https://open.bigmodel.cn/api/paas/v4 */
  baseUrl: string
  apiKey: string
  createdAt: number
}

/** 某服务商下的一个模型 */
export interface AiModel {
  id: number
  providerId: number
  /** 冗余的服务商名，方便前端分组 */
  providerName: string
  /** 模型 id，例如 glm-4-flash */
  model: string
  enabled: boolean
  createdAt: number
}

export const DEFAULT_SETTINGS: Settings = {
  windows: [{ id: 'w1', start: '09:00', end: '21:30' }],
  intervalMinutes: 20,
  wordsPerRound: 10,
  dailyNewWords: 10,
  mode: 'gentle',
  practiceMode: 'auto',
  learnOrder: 'created',
  lockLevel: 'app',
  lockAllDisplays: true,
  delayQuotaPerDay: 3,
  delayMinutes: 10,
  ttsEnabled: true,
  ttsVoice: 'en-US-AriaNeural',
  ttsEngine: 'edge',
  ttsProxy: '',
  autostart: false,
  activeListId: null,
  themeMode: 'system',
  themeAccent: 'blue',
  themeBackground: '',
  themeScrim: 60,
  floatBall: true,
  floatX: null,
  floatY: null,
  floatBallSize: 46,
  floatBallImage: '',
  updateAutoCheck: true,
  updateCheckedAt: null,
  contextTranslateEnabled: false,
  translationModelId: null,
  contextImportDir: '',
  wordRain: false,
  wordRainSource: 'mix',
  wordRainMinInterval: 25,
  wordRainMaxInterval: 75,
  wordRainPerBatch: 2,
  wordRainMaxLive: 5,
  wordRainSpeed: 70,
  wordRainDirection: 'rtl',
  wordRainFontSize: 18,
  wordRainFontFamily: '',
  wordRainColorMode: 'accent',
  wordRainColor: '#3B82F6',
  wordRainOpacity: 85,
  wordRainStroke: true,
  wordRainLanes: 2,
  wordRainTopOffset: 24,
  wordRainShowPhonetic: false,
  wordRainHoverDelay: 150,
  wordRainOnlyInWindow: false,
  wordRainHideFullscreen: true,
  wordRainDisplay: 'primary',
}

/** 一次更新检查的结果，对应 Rust 的 UpdateInfo */
export interface UpdateInfo {
  /** 当前运行的版本 */
  currentVersion: string
  /** GitHub 上最新的 tag，null = 仓库还没发过 Release */
  latestVersion: string | null
  hasUpdate: boolean
  releaseUrl: string | null
  releaseName: string | null
  /** Release 正文（Markdown 原文） */
  notes: string
  publishedAt: string | null
  /** 这次检查的时刻（毫秒） */
  checkedAt: number
}

export interface ThemeState {
  mode: ThemeMode
  accent: ThemeAccent
  /** 背景图 data URL，没有自定义背景时为 null */
  backgroundUrl: string | null
  scrim: number
}

/** 悬浮球当下的外观：直径 + 自定义图标（没有自定义图时 imageUrl 为 null） */
export interface FloatBallAppearance {
  size: number
  imageUrl: string | null
}

/** 内置词书扩展详情；各字段是 JSON 字符串，按需 JSON.parse */
export interface WordDetail {
  wordId: number
  source: string
  bookKey: string
  sourceWordId: string
  bookId: string
  ukPhone: string
  usPhone: string
  examples: string
  examSentences: string
  quizzes: string
  synonyms: string
  antonyms: string
  relWords: string
  phrases: string
  memory: string
  extraJson: string
}

export interface WordRow {
  id: number
  listId: number
  unitId: number | null
  unitName: string
  term: string
  phonetic: string
  meaning: string
  example: string
  tags: string
  needMeaning: number
  createdAt: number
  intervalDays?: number
  /** 艾宾浩斯复习间隔（分钟），比 intervalDays 更细 */
  intervalMinutes?: number
  dueAt?: number | null
  reps?: number
  lapses?: number
  lastRating?: number | null
}

/** spell = 看中文默写；choice = 看英文选释义；reveal = 翻牌（缺释义时的兜底） */
export type CardMode = 'spell' | 'choice' | 'reveal'

export interface CardData {
  wordId: number
  term: string
  phonetic: string
  meaning: string
  example: string
  forms: { form: string; label: string }[]
  mode: CardMode
  /** choice 的候选释义（含正确答案），已打乱；其余模式为空数组 */
  options: string[]
}

export interface RoundPlan {
  roundId: number
  mode: ReviewMode
  lockLevel: LockLevel
  ttsEnabled: boolean
  delayQuotaLeft: number
  cards: CardData[]
}

export interface WrongWord {
  wordId: number
  term: string
  phonetic: string
  meaning: string
}

/** 永久错词本条目：只有用户手动移出才会消失 */
export interface WrongBookEntry {
  wordId: number
  term: string
  phonetic: string
  meaning: string
  lastWrongAt: number
}

export interface WrongBookCounts {
  today: number
  total: number
}

/** 背单词一大轮：最多 10 个新词，cards 都带 ABCD 选项 */
export interface LearnRound {
  cards: CardData[]
  wrongToday: WrongWord[]
}

export interface LearnEntry {
  wordId: number
  rating: Rating
}

export interface LearnFinish {
  rated: number
  known: number
  wrongToday: WrongWord[]
}

export interface DashboardState {
  nextFireAt: number | null
  /** nextFireAt 被设定的时刻，用于计算下一轮进度；null = 当前无排程 */
  scheduleSetAt: number | null
  nextFireReason: 'scheduled' | 'delayed' | 'out_of_words' | 'no_due' | 'paused' | 'learning' | 'idle'
  activeListId: number | null
  activeListName: string
  dueToday: number
  dueTomorrow: number
  dueAfterTomorrow: number
  reviewDue: number
  mastered: number
  fresh: number
  /** 每日新词目标 */
  dailyNewWords: number
  /** 今天已经学会的新词数 */
  newToday: number
  needMeaning: number
  totalWords: number
  delayUsed: number
  delayQuota: number
  delayMinutes: number
  mode: ReviewMode
  lockLevel: LockLevel
  roundsToday: number
  wordsToday: number
  recentRounds: RoundSummary[]
  windows: TimeWindow[]
  intervalMinutes: number
  schedulerActive: boolean
  /** 今日答错过的词（错词本里今天有记录） */
  wrongToday: number
  /** 错词本里的全部错词 */
  wrongTotal: number
}

export interface DictEntry {
  w: string
  p: string
  m: string
  f: { form: string; label: string }[]
  t: string[]
}

export interface ListInfo {
  id: number
  name: string
  remark: string
  wordCount: number
  dueCount: number
  unitCount: number
  /** 这本词书专属的背词顺序；null / 缺省 = 跟随设置页的全局值 */
  learnOrder?: LearnOrder | null
}

/** 词表下的可选单元；词表可以完全没有单元 */
export interface UnitInfo {
  id: number
  listId: number
  name: string
  position: number
  wordCount: number
  dueCount: number
}

export interface WordInput {
  term: string
  phonetic?: string
  meaning?: string
  example?: string
  tags?: string
  /** 不传 = 不改；0 = 移出单元；>0 = 归入单元 */
  unitId?: number | null
}

export interface WordQuery {
  listId?: number | null
  /** 0 = 只看未分单元的单词 */
  unitId?: number | null
  query?: string
  needMeaningOnly?: boolean
  /** 取词范围，不传 = 全部单词 */
  scope?: WordScope | null
  sort?: 'due' | 'term' | 'lapses' | 'created'
  limit?: number
  offset?: number
}

export interface UpsertResult {
  row: WordRow
  fromDictionary: boolean
}

export interface WordCounts {
  total: number
  mastered: number
  fresh: number
  needMeaning: number
  dueNow: number
}

export interface QuotaState {
  used: number
  quota: number
  left: number
}

export interface DayStat {
  day: string
  words: number
  known: number
  rate: number | null
}

export interface RoundSummary {
  id: number
  plannedAt: number
  mode: string
  planned: number
  rated: number
  status: string
  knowRate: number | null
}

export interface DictionaryStatus {
  loaded: boolean
  count: number
  source: string
  generatedAt: string
  bytes: number
}

export interface SettingsBundle {
  settings: Settings
  dictionary: DictionaryStatus
  dataDir: string
}

/** 桌面飘词一次投放的词：只带渲染要用的最小集合 */
export interface WordRainWord {
  id: number
  term: string
  phonetic: string
  meaning: string
}

/** 飘词带的几何参数由后端统一给，前端别按自己的公式算，否则轨道会错位 */
export interface WordRainLayout {
  laneHeight: number
  bubbleHeight: number
}

/** 当前词表各来源可飘的词数，用来解释「为什么现在什么都不飘」 */
export interface WordRainStats {
  total: number
  wrong: number
  due: number
  today: number
}

/** 飘词窗口的运行态：静默到什么时候、前台是不是全屏应用 */
export interface WordRainState {
  /** 毫秒时间戳，0 = 没在静默 */
  snoozeUntil: number
  fullscreen: boolean
}

export interface StatsOverview {
  counts: WordCounts
  daily: DayStat[]
  topLapses: {
    term: string
    meaning: string
    lapses: number
    reps: number
    intervalDays: number
    intervalMinutes?: number
  }[]
  streak: number
  wordsToday: number
  knowRateToday: number | null
  delay: QuotaState
  roundsDone: number
  nextFireAt: number | null
  settings: { mode: ReviewMode; lockLevel: LockLevel }
}

export interface CsvPick {
  path: string
  name: string
}

export interface ExportResult {
  count: number
  path: string
}

export interface DelayResult {
  ok: boolean
  left: number
  minutes: number
}

/** Edge TTS 可选发音人 */
export interface TtsVoice {
  id: string
  name: string
  /** 女 / 男 */
  gender: string
  /** 美音 / 英音 / 澳音 */
  accent: string
  desc: string
}

/** edge = 微软 Edge 神经语音；youdao = 有道词典发音；system = 系统自带语音 */
export type TtsEngine = 'edge' | 'youdao' | 'system'

export interface TtsClip {
  /** base64 的 MP3；选了系统引擎时为空串 */
  audio: string
  engine: TtsEngine
}

/* ------------------------------------------------------------------ *
 * 语境学习：用户自己的视频 + 自己的字幕，只高亮自己词库里的词
 * ------------------------------------------------------------------ */

/** local = 本地视频；url = 网络地址；none = 只有字幕，不看视频 */
export type ContextSourceType = 'local' | 'url' | 'none'

/** 取哪些词去字幕里找：当前词书 / 全部 / 仅到期 */
export type ContextScope = 'active_list' | 'all' | 'due'

/** new = 还没学过；due = 待复习；learning = 学习中；mastered = 已掌握 */
export type ContextWordStatus = 'new' | 'due' | 'learning' | 'mastered'

/** 一组语境材料 = 一门课 / 一个系列，下面挂若干集 */
export interface ContextGroup {
  id: number
  title: string
  description: string
  /** 组封面（数据目录下的相对路径） */
  cover: string | null
  createdAt: number
  lastOpenedAt: number | null
  /** 上次播到哪一集，进入组时自动定位 */
  lastMaterialId: number | null
  episodeCount: number
  /** 没设组封面时，用第一集封面兜底 */
  fallbackCover: string | null
  /** 上次播到第几集（1 开始）；0 = 还没播过 */
  lastEpisodeNo: number
}

export interface ContextMaterial {
  id: number
  title: string
  sourceType: ContextSourceType
  source: string
  /** 字幕副本在数据目录 context/ 下的相对路径 */
  subtitlePath: string | null
  createdAt: number
  lastOpenedAt: number | null
  /** 字幕延迟（毫秒）：正数 = 字幕整体延后，用来对齐「字幕比画面快」的源 */
  subtitleDelayMs: number
  /** 所属组 */
  groupId: number | null
  /** 单集封面（数据目录下的相对路径）；空 = 用视频截帧或占位图 */
  cover: string | null
}

export interface SubtitleLine {
  index: number
  startMs: number
  endMs: number
  text: string
  /** 切好的词，逐个带中文简注 */
  tokens: TokenSpan[]
}

/** 一个字幕行里的词；start/end 是 UTF-16 位置，可直接 slice */
export interface TokenSpan {
  start: number
  end: number
  /** 字幕里出现的原始词形 */
  surface: string
  /** 中文简注（只给最常用的一个义项）；查不到为空串 */
  gloss: string
  /** 命中词库时的标准词形 */
  term: string | null
  status: ContextWordStatus | null
  wordId: number | null
  /**
   * 这个词在音轨里开始念的时刻（毫秒）。
   * 只有带逐词时间轴的字幕（YouTube 自动字幕的 VTT）才有；其余为 null，不做逐词高亮。
   */
  startMs: number | null
  /** 这个词念完的时刻（下一个词开口 / 本行结束） */
  endMs: number | null
}

/** 本材料里命中过的词，点词弹卡直接用 */
export interface ContextWord {
  wordId: number
  term: string
  phonetic: string
  meaning: string
  status: ContextWordStatus
}

export interface ParsedSubtitle {
  lines: SubtitleLine[]
  /** 命中的不同单词数 */
  matchedCount: number
  /** 高亮片段出现次数 */
  occurrences: number
  /** 字幕总词数 */
  totalWords: number
  durationMs: number
  words: ContextWord[]
}

/** 整句翻译的返回：translations 与入参一一对应 */
export interface ContextTranslation {
  translations: string[]
  /** 命中的缓存条数 */
  cached: number
  /** 这次请求出去的条数（会计费） */
  fetched: number
  /** 其中本次新译的条数 */
  newly: number
  /** 失败的分批数（内容审核、超时等），不影响其他批次 */
  failed: number
  /** 第一条失败原因的友好提示；空串表示全部成功 */
  warning: string
}

/** 逐词语境简注的返回：glosses 与入参 sentences 一一对应 */
export interface ContextGlossReply {
  /** 每项是「词 → 简注」，只含这次请求的词 */
  glosses: Record<string, string>[]
  /** 命中的缓存条数（按「句子 + 词」算） */
  cached: number
  /** 这次请求出去的句数（会计费） */
  fetched: number
  /** 失败的分批数 */
  failed: number
  /** 第一条失败原因的友好提示；空串表示全部成功 */
  warning: string
}

/** 语境内容导出结果 */
export interface ContextExportSummary {
  path: string
  groups: number
  episodes: number
  bytes: number
}

/** 导入前的体检：包内容量、默认落点与可用空间 */
export interface ContextImportInspect {
  zipPath: string
  groups: number
  episodes: number
  /** 解压后占用（未压缩总大小） */
  totalBytes: number
  defaultDir: string
  /** 目标盘可用空间；拿不到为 null */
  freeBytes: number | null
}

export interface ContextImportSummary {
  groups: number
  episodes: number
  dir: string
  bytes: number
}

/** 导入/导出进度事件（context-io） */
export interface ContextIoProgress {
  kind: 'export' | 'import'
  phase: string
  processed: number
  total: number
  percent: number
  current: string
}

/** 桥接给渲染层的 API，preload 实现、renderer 消费 */
export interface GanciApi {
  settingsAll(): Promise<SettingsBundle>
  settingsSet(patch: Partial<Settings>): Promise<Settings>

  /** Edge TTS 发音人列表 */
  ttsVoices(): Promise<TtsVoice[]>
  /**
   * 按设置里选定的引擎合成一句英文，返回音频与所用引擎。
   * 系统引擎直接回空音频由界面播报；在线引擎失败则报错，由界面降级到系统语音。
   * voice 不传 = 用设置里的发音人；音频在后端按「引擎 + 发音人 + 文本」落盘缓存。
   */
  ttsSpeak(text: string, voice?: string | null): Promise<TtsClip>

  themeState(): Promise<ThemeState>
  /** 选择图片 → 复制进数据目录 → 返回 data URL；取消返回 null */
  themeBackgroundPick(): Promise<string | null>
  themeBackgroundClear(): Promise<boolean>

  listsList(): Promise<ListInfo[]>
  listsCreate(name: string, remark?: string): Promise<number>
  listsRename(id: number, name: string, remark?: string): Promise<boolean>
  listsDelete(id: number): Promise<number>
  /** 清空整本词书的学习进度（复习记录归零），返回被清掉的条数 */
  listsResetProgress(id: number): Promise<number>
  /** 设置词书级背词顺序；null = 跟随全局 */
  listsSetOrder(id: number, order: LearnOrder | null): Promise<boolean>

  unitsList(listId?: number | null): Promise<UnitInfo[]>
  unitsCreate(listId: number, name: string): Promise<number>
  unitsRename(id: number, name: string): Promise<boolean>
  unitsDelete(id: number): Promise<number>

  wordsList(query: WordQuery): Promise<{ rows: WordRow[]; total: number }>
  /** 内置词书的真题/例句等同源信息；用户自建词返回 null */
  wordDetail(wordId: number): Promise<WordDetail | null>
  wordsCreate(listId: number, input: WordInput): Promise<UpsertResult>
  wordsUpdate(id: number, input: WordInput): Promise<WordRow>
  wordsDelete(ids: number[]): Promise<number>
  wordsMove(ids: number[], unitId: number | null): Promise<number>
  wordsPickCsv(): Promise<CsvPick | null>
  wordsImport(path: string, listId: number | null, unitId?: number | null): Promise<ImportResult>
  wordsExport(listId: number | null): Promise<ExportResult | null>
  openDataDir(): Promise<string>
  /** 向 GitHub Releases 查一次最新版本；没有 Release 时 latestVersion 为 null */
  updateCheck(): Promise<UpdateInfo>
  /** 用系统浏览器打开链接，后端只放行本仓库的 GitHub 页面 */
  openExternal(url: string): Promise<void>
  dictLookup(term: string): Promise<LookupHit | null>
  /** 本地离线词典候选词搜索，返回最相关的若干条 */
  dictSearch(query: string, limit?: number): Promise<DictHit[]>

  dashboardState(): Promise<DashboardState>
  statsOverview(): Promise<StatsOverview>
  flowStatus(): Promise<FlowStatus>

  /** new = 只背新词；due = 只复习到期词；mixed = 到期→新词→临近到期 */
  reviewStartNow(scope?: 'mixed' | 'new' | 'due'): Promise<{ ok: boolean; reason?: string; roundId?: number }>
  reviewPlan(roundId: number): Promise<RoundPlan | null>
  reviewRate(
    roundId: number,
    wordId: number,
    rating: Rating
  ): Promise<{ nextDueAt: number; intervalDays: number; intervalMinutes?: number } | null>
  reviewFinish(roundId: number): Promise<boolean>
  reviewDelay(roundId: number, reason: string): Promise<DelayResult>
  reviewAbort(roundId: number): Promise<boolean>
  /** 切换复习窗口尺寸：Word 皮肤放大成文档窗口，default 恢复温和弹窗 */
  reviewSkin(skin: ReviewSkin): Promise<boolean>

  /** 进入学习页时暂停复习提醒 */
  learnPause(): Promise<boolean>
  /** 离开学习页时恢复提醒并重排下一次触发点 */
  learnResume(): Promise<boolean>
  /** new = 取新词；wrong = 取错词本里的词 */
  /** extra = 今日目标已完成后又主动加练一批 */
  learnStart(scope?: 'new' | 'wrong', extra?: boolean): Promise<LearnRound>
  learnWrongList(): Promise<WrongWord[]>
  /** 返回错词本里今日答错的词数 */
  learnWrongMark(wordId: number): Promise<number>
  /** 答对不再自动移出错词本，只有手动移出才删除 */
  learnFinish(startedAt: number, entries: LearnEntry[], scope?: 'new' | 'wrong'): Promise<LearnFinish>

  /** 错词本列表：scope = today | all */
  wrongsList(scope: 'today' | 'all'): Promise<WrongBookEntry[]>
  wrongsCounts(): Promise<WrongBookCounts>
  /** 手动把词移出错词本，返回删除条数 */
  wrongsRemove(wordIds: number[]): Promise<number>

  /** 读取中断的学习快照，没有则返回 null */
  learnProgressGet(scope: 'new' | 'wrong'): Promise<string | null>
  learnProgressSave(scope: 'new' | 'wrong', payload: string): Promise<boolean>
  learnProgressClear(scope: 'new' | 'wrong'): Promise<boolean>

  kioskStatus(): Promise<{ engaged: boolean; pid: number | null }>

  /** 悬浮球：打开/收起快捷菜单（菜单是独立置顶窗口） */
  floatMenuToggle(): Promise<void>
  floatMenuClose(): Promise<void>
  /** 悬浮球窗口启动时取一次外观（直径 + 自定义图标 data URL） */
  floatBallState(): Promise<FloatBallAppearance>
  /** 挑一张本地图片，返回 data URL 供前端圆形裁剪；取消返回 null */
  floatBallImagePick(): Promise<string | null>
  /** 保存裁剪好的圆形 PNG（data URL），返回可直接放进 img src 的地址 */
  floatBallImageSave(data: string): Promise<string>
  /** 恢复默认软件图标 */
  floatBallImageClear(): Promise<boolean>
  /** 悬浮球尺寸 / 图标变化时刷新自身 */
  onFloatBallAppearance(cb: (p: FloatBallAppearance) => void): () => void
  /** 显示主窗口并跳到指定路由（以 / 开头） */
  openMain(path?: string): Promise<void>

  /** 桌面飘词：取一批可以飘的词，exclude 为近期已飘过的 id（冷却用） */
  wordrainPick(count: number, exclude: number[]): Promise<WordRainWord[]>
  /** 桌面飘词：取飘词带的轨道高度等几何参数 */
  wordrainLayout(): Promise<WordRainLayout>
  /** 桌面飘词：当前词表各来源的可飘词数 */
  wordrainStats(): Promise<WordRainStats>
  /** 桌面飘词：静默状态与全屏状态 */
  wordrainState(): Promise<WordRainState>
  /** 桌面飘词：静默 N 分钟（0 = 立即解除） */
  wordrainSnooze(minutes: number): Promise<void>
  /** 桌面飘词：悬停命中时临时解除穿透，让词条能接住点击 */
  wordrainClickable(on: boolean): Promise<void>
  /** 前台进入/退出全屏应用 */
  onWordRainFullscreen(cb: (p: { fullscreen: boolean }) => void): () => void
  /** 静默状态变化 */
  onWordRainSnooze(cb: (p: { until: number }) => void): () => void
  /** 全局光标绝对坐标（物理像素）。窗口鼠标穿透，收不到 DOM 事件，悬停只能靠它 */
  onWordRainCursor(cb: (pos: { x: number; y: number }) => void): () => void

  /* ---- 模型配置 ---- */
  aiProvidersList(): Promise<AiProvider[]>
  /** id 传 0 表示新建 */
  aiProviderSave(provider: AiProvider): Promise<AiProvider>
  /** 删服务商会连带它的模型 */
  aiProviderDelete(id: number): Promise<boolean>
  aiModelsList(): Promise<AiModel[]>
  /** 覆盖式保存某服务商下选中的模型 */
  aiModelsSet(providerId: number, models: string[]): Promise<AiModel[]>
  /** 用 Base URL / Key 拉取该服务商的可选模型 */
  aiFetchModels(baseUrl: string, apiKey: string): Promise<string[]>
  /** 发一句最短的话验证模型是否可用 */
  aiModelTest(id: number): Promise<string>

  /* ---- 语境学习 ---- */
  contextGroupsList(): Promise<ContextGroup[]>
  contextGroupCreate(title: string, description: string, cover: string | null): Promise<ContextGroup>
  /** cover 传 null = 不改；传空串 = 清空 */
  contextGroupUpdate(
    id: number,
    title: string | null,
    description: string | null,
    cover: string | null
  ): Promise<ContextGroup>
  /** 删组连同组内所有集，返回删掉的集数 */
  contextGroupDelete(id: number): Promise<number>
  /** 记录组的打开时间（用于排序） */
  contextGroupOpen(id: number): Promise<boolean>
  /** 记住这个组上次播到哪一集 */
  contextGroupSetLast(id: number, materialId: number): Promise<boolean>
  /** 选一张本地图片当封面，返回数据目录下的相对路径 */
  contextPickCover(): Promise<CsvPick | null>
  /** 把视频截帧（data URL）存成这一集的封面 */
  contextSaveThumbnail(materialId: number, data: string): Promise<string>
  /** 播放器截图（画面 + 字幕已合成）存成 PNG，返回落盘路径 */
  contextScreenshotSave(data: string): Promise<string>
  /** 在文件管理器里定位文件；相对路径按数据目录解析 */
  contextRevealFile(path: string): Promise<void>
  /** 选一个保存位置并触发导出（选完由调用方再执行） */
  contextExportPick(): Promise<string | null>
  contextExportZip(dest: string, groupIds?: number[]): Promise<ContextExportSummary>
  /** 选要导入的 ZIP 包 */
  contextImportPick(): Promise<string | null>
  /** 读清单、汇总解压体积并查目标盘剩余空间 */
  contextImportInspect(zipPath: string, destDir?: string | null): Promise<ContextImportInspect>
  contextImportZip(zipPath: string, destDir: string): Promise<ContextImportSummary>
  contextPickFolder(defaultDir: string): Promise<string | null>
  /** 相对路径 → 可直接放进 img src 的地址 */
  contextMediaUrl(rel: string): Promise<string>

  contextMaterialsList(groupId?: number | null): Promise<ContextMaterial[]>
  /** 选择字幕文件，复制进数据目录后返回相对路径 */
  contextPickSubtitle(): Promise<CsvPick | null>
  /** 选择本地视频文件，原路径返回，不复制 */
  contextPickVideo(): Promise<CsvPick | null>
  contextMaterialCreate(
    groupId: number | null,
    title: string,
    sourceType: ContextSourceType,
    source: string,
    subtitlePath: string | null,
    cover?: string | null
  ): Promise<ContextMaterial>
  /** title / cover 传 null = 不改；cover 传空串 = 清空 */
  contextMaterialUpdate(
    id: number,
    title: string | null,
    cover: string | null
  ): Promise<ContextMaterial>
  contextMaterialTouch(id: number): Promise<boolean>
  /** 设置字幕延迟（毫秒），返回服务端夹取后的实际值 */
  contextMaterialDelay(id: number, delayMs: number): Promise<number>
  contextMaterialDelete(id: number): Promise<boolean>
  contextMarksList(materialId: number): Promise<string[]>
  /** 返回 true = 已标记，false = 取消标记 */
  contextMarkToggle(materialId: number, term: string): Promise<boolean>
  /** 解析字幕并做词库高亮匹配 */
  contextParseSubtitle(path: string, scope?: ContextScope): Promise<ParsedSubtitle>
  /** 取流代理的基地址，m3u8 / 本地视频都从它走 */
  contextProxyBase(): Promise<string>
  /** 整句翻译：一次传一批句子，返回与入参一一对应的中文；命中缓存不重复计费 */
  contextTranslate(texts: string[]): Promise<ContextTranslation>
  /**
   * 逐词语境简注：按整句意思给每个词一条最小中文释义。
   * sentences 与 words 一一对应；同一句 + 同一个词只请求一次，之后走缓存。
   */
  contextGloss(sentences: string[], words: string[][]): Promise<ContextGlossReply>

  onDataChanged(cb: () => void): () => void
  onNavigate(cb: (path: string) => void): () => void
  onScheduleChanged(cb: (status: FlowStatus) => void): () => void
  onDelayDenied(cb: (payload: { roundId: number; used: number; quota: number }) => void): () => void
}

export interface DictHit {
  term: string
  phonetic: string
  meaning: string
  matchedVia?: string
}

export interface LookupHit {
  term: string
  phonetic: string
  meaning: string
  tags: string[]
  forms: { form: string; label: string }[]
  matchedVia?: string
}

export interface FlowStatus {
  nextFireAt: number | null
  /** nextFireAt 被设定的时刻，用于计算下一轮进度；null = 当前无排程 */
  scheduleSetAt: number | null
  reason: 'scheduled' | 'delayed' | 'out_of_words' | 'no_due' | 'paused' | 'learning' | 'idle'
  schedulerActive: boolean
  sessionRoundId: number | null
  kioskEngaged: boolean
  escapeShortcutReady: boolean
  escapeShortcutCombo: string
  delay: QuotaState
}

export interface ImportResult {
  created: number
  updated: number
  skipped: number
  filledFromDict: number
  missingMeaning: number
  totalRows: number
  errors: string[]
  fileName: string
}
