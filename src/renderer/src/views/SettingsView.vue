<script setup lang="ts">
import { computed, h, onMounted, ref, watch } from 'vue'
import {
  NButton,
  NIcon,
  NInput,
  NInputNumber,
  NModal,
  NPopconfirm,
  NSelect,
  NSlider,
  NSwitch,
  useDialog,
  useMessage,
  type SelectGroupOption,
  type SelectOption,
} from 'naive-ui'
import {
  AddOutline,
  BookOutline,
  CalendarOutline,
  CheckmarkCircleOutline,
  CloudDownloadOutline,
  CloudOfflineOutline,
  ColorPaletteOutline,
  CubeOutline,
  DesktopOutline,
  FolderOpenOutline,
  HardwareChipOutline,
  HourglassOutline,
  LanguageOutline,
  ImageOutline,
  InformationCircleOutline,
  LinkOutline,
  LockClosedOutline,
  LogoGithub,
  MoonOutline,
  NotificationsOutline,
  OpenOutline,
  RefreshOutline,
  RocketOutline,
  ShieldCheckmarkOutline,
  SettingsOutline,
  SparklesOutline,
  SpeedometerOutline,
  SunnyOutline,
  TimeOutline,
  TrashOutline,
  VolumeHighOutline,
  WarningOutline,
} from '@vicons/ionicons5'
import { ACCENTS } from '@renderer/lib/accents'
import { resetTtsFallbackNotice, speakWord } from '@renderer/lib/tts'
import ModelSettingsPanel from '@renderer/components/ModelSettingsPanel.vue'
import BallImageCropDialog from '@renderer/components/BallImageCropDialog.vue'
import appIcon from '@renderer/assets/app-icon.png'
import { useAppStore } from '@renderer/stores/app'
import { inAnyWindow, parseHHMM } from '@shared/time'
import type {
  AiModel,
  LearnOrder,
  LockLevel,
  PracticeMode,
  ReviewMode,
  Settings,
  ThemeMode,
  TimeWindow,
  TtsEngine,
  TtsVoice,
  UpdateInfo,
  WordRainStats,
} from '@shared/types'

const store = useAppStore()
const message = useMessage()
const dialog = useDialog()

const settings = computed(() => store.settings)

const models = ref<AiModel[]>([])

/** 翻译下拉：按服务商分组，模型作为 option */
const modelOptionsGrouped = computed(() => {
  const byProvider = new Map<string, { label: string; value: number }[]>()
  for (const item of models.value) {
    const list = byProvider.get(item.providerName) ?? []
    list.push({ label: item.model, value: item.id })
    byProvider.set(item.providerName, list)
  }
  return [...byProvider.entries()].map(([name, children], index) => ({
    type: 'group' as const,
    key: `group-${index}`,
    label: name,
    children,
  }))
})

function setTranslateModel(value: number): void {
  void store.save({ translationModelId: value })
}

async function loadModels(): Promise<void> {
  try {
    models.value = await window.ganci.aiModelsList()
  } catch {
    models.value = []
  }
  // 当前没选、或选中的已被删掉，就自动落到第一个模型上，
  // 免得下拉看着是空的、用户以为配置没生效
  const current = settings.value.translationModelId
  const valid = current != null && models.value.some((item) => item.id === current)
  if (!valid && models.value.length) {
    await store.save({ translationModelId: models.value[0].id })
  }
}


onMounted(loadModels)

/**
 * 左侧选项卡只有四层：常规 / 外观 / 复习 / 关于。
 * 同一类里的具体设置靠页内卡片分组，不再往左栏横向铺开。
 */
type TabKey = 'general' | 'appearance' | 'review' | 'models' | 'about'

interface TabDef {
  key: TabKey
  label: string
  icon: typeof TimeOutline
  /** 左栏第二行的小字，概括这一页里有什么 */
  hint: string
}

const TABS: TabDef[] = [
  { key: 'general', label: '常规设置', icon: SettingsOutline, hint: '启动 · 提醒 · 数据' },
  { key: 'appearance', label: '外观设置', icon: ColorPaletteOutline, hint: '主题 · 主题色 · 背景' },
  { key: 'review', label: '复习设置', icon: TimeOutline, hint: '节奏 · 形态 · 延后' },
  { key: 'models', label: '模型配置', icon: HardwareChipOutline, hint: '服务商 · 密钥 · 模型' },
  { key: 'about', label: '关于赶词工', icon: InformationCircleOutline, hint: '版本 · 更新 · 项目信息' },
]

const active = ref<TabKey>('general')

// 从「模型配置」切回来时重载一次，否则新加的服务商不会出现在翻译下拉里
watch(active, (tab) => {
  if (tab === 'general') void loadModels()
})
const navRef = ref<HTMLElement | null>(null)

/* ── 桌面飘词 ───────────────────────────────────────────── */

const SPEED_OPTIONS = [
  { value: 40, label: '慢' },
  { value: 70, label: '中' },
  { value: 110, label: '快' },
]

const LANE_OPTIONS = [
  { value: 1, label: '1 条' },
  { value: 2, label: '2 条' },
  { value: 3, label: '3 条' },
]

const DIRECTION_OPTIONS = [
  { value: 'rtl' as const, label: '右 → 左' },
  { value: 'ltr' as const, label: '左 → 右' },
]

const DISPLAY_OPTIONS = [
  { value: 'primary' as const, label: '主屏' },
  { value: 'cursor' as const, label: '跟随鼠标' },
]

const COLOR_MODE_OPTIONS = [
  { value: 'accent' as const, label: '跟随主题色' },
  { value: 'solid' as const, label: '固定颜色' },
  { value: 'random' as const, label: '每词随机' },
]

const SOURCE_OPTIONS: SelectOption[] = [
  { label: '混合（错词 + 待复习 + 今日新学）', value: 'mix' },
  { label: '只飘错词', value: 'wrong' },
  { label: '只飘待复习', value: 'due' },
  { label: '只飘今日新学', value: 'today' },
]

const FONT_OPTIONS: SelectOption[] = [
  { label: '跟随界面默认', value: '' },
  { label: '微软雅黑', value: 'Microsoft YaHei' },
  { label: 'MiSans / 思源黑体', value: 'MiSans' },
  { label: '宋体', value: 'SimSun' },
  { label: '等宽（Consolas）', value: 'Consolas' },
]

const speedLabel = computed(
  () => SPEED_OPTIONS.find((o) => o.value === settings.value.wordRainSpeed)?.label ?? '中'
)

const rainStats = ref<WordRainStats | null>(null)

async function loadRainStats(): Promise<void> {
  try {
    rainStats.value = await window.ganci.wordrainStats()
  } catch {
    rainStats.value = null
  }
}

/** 当前所选来源还剩多少词；来源为空时取词会自动降级，得让用户知道 */
const rainSourceCount = computed<number | null>(() => {
  const s = rainStats.value
  if (!s) return null
  switch (settings.value.wordRainSource) {
    case 'wrong':
      return s.wrong
    case 'due':
      return s.due
    case 'today':
      return s.today
    default:
      return s.wrong + s.due + s.today
  }
})

/** 开了「仅时段」却不在时段里，得说清楚，否则又是"怎么不飘了" */
const rainWindowNote = computed(() => {
  if (!settings.value.wordRainOnlyInWindow) return ''
  return inAnyWindow(Date.now(), settings.value.windows)
    ? '当前在复习时段内。'
    : '当前不在复习时段内，暂时不会飘词。'
})

watch(active, (tab) => {
  if (tab === 'appearance') void loadRainStats()
})

watch(
  () => settings.value.activeListId,
  () => {
    if (active.value === 'appearance') void loadRainStats()
  }
)

onMounted(() => {
  void loadRainStats()
})

const sourceLabel = computed(
  () => SOURCE_OPTIONS.find((o) => o.value === settings.value.wordRainSource)?.label ?? '混合'
)

/** 滑杆类设置：本地先改让界面立刻跟手，停手 300ms 再落库，避免每拖一格都写一次磁盘 */
let rainSaveTimer: ReturnType<typeof setTimeout> | null = null

function saveRainSoon(patch: Partial<Settings>): void {
  store.settings = { ...store.settings, ...patch }
  if (rainSaveTimer) clearTimeout(rainSaveTimer)
  rainSaveTimer = setTimeout(() => {
    rainSaveTimer = null
    void store.save(patch)
  }, 300)
}

function setColorMode(mode: Settings['wordRainColorMode']): void {
  void store.save({ wordRainColorMode: mode })
}

/* ── 悬浮球外观：大小 + 自定义图标 ─────────────────────────── */

/** 当前自定义图标的 data URL；null = 用软件默认图标 */
const ballImageUrl = ref<string | null>(null)
/** 裁剪对话框里待裁剪的原图 */
const ballCropSrc = ref<string | null>(null)
const ballCropOpen = ref(false)
const ballBusy = ref(false)

/** 预览直接按设置的直径画，改滑杆就是所见即所得 */
const ballPreviewSize = computed(() => Math.min(Math.max(settings.value.floatBallSize, 24), 96) + 'px')

onMounted(async () => {
  try {
    ballImageUrl.value = (await window.ganci.floatBallState()).imageUrl
  } catch {
    /* 读不到就按默认图标显示，不打扰用户 */
  }
})

/** 和文件里其它滑杆一致：先动界面，停手再落库（后端着色器一改就重排窗口） */
let ballSaveTimer: ReturnType<typeof setTimeout> | null = null

function setBallSize(size: number): void {
  store.settings = { ...store.settings, floatBallSize: size }
  if (ballSaveTimer) clearTimeout(ballSaveTimer)
  ballSaveTimer = setTimeout(() => {
    ballSaveTimer = null
    void store.save({ floatBallSize: size })
  }, 200)
}

async function pickBallImage(): Promise<void> {
  if (ballBusy.value) return
  ballBusy.value = true
  try {
    const url = await window.ganci.floatBallImagePick()
    if (!url) return
    ballCropSrc.value = url
    ballCropOpen.value = true
  } catch (err) {
    message.error(err instanceof Error ? err.message : '选择图片失败')
  } finally {
    ballBusy.value = false
  }
}

async function saveBallImage(dataUrl: string): Promise<void> {
  try {
    ballImageUrl.value = await window.ganci.floatBallImageSave(dataUrl)
    message.success('悬浮球图标已更新')
  } catch (err) {
    message.error(err instanceof Error ? err.message : '保存图标失败')
  }
}

async function clearBallImage(): Promise<void> {
  try {
    await window.ganci.floatBallImageClear()
    ballImageUrl.value = null
  } catch {
    message.error('恢复默认图标失败')
  }
}

function onNativeColor(e: Event): void {
  const input = e.target as HTMLInputElement
  if (input?.value) void store.save({ wordRainColor: input.value.toUpperCase() })
}

/** 间隔两个框谁改了都要保证 min ≤ max，否则生成器会算出负数延时 */
function onIntervalChange(value: number | null, isMin: boolean): void {
  if (value == null) return
  const min = isMin ? value : settings.value.wordRainMinInterval
  const max = isMin ? settings.value.wordRainMaxInterval : value
  saveRainSoon({
    wordRainMinInterval: min,
    wordRainMaxInterval: Math.max(min, max),
  })
}

/** 方向键在选项卡之间挪，别逼用户去点鼠标 */
function onTabKeydown(event: KeyboardEvent): void {
  const handled = ['ArrowDown', 'ArrowUp', 'Home', 'End']
  if (!handled.includes(event.key)) return
  const tabs = Array.from(
    navRef.value?.querySelectorAll<HTMLButtonElement>('[role="tab"]') ?? []
  )
  if (!tabs.length) return
  const current = tabs.findIndex((t) => t.id === `tab-${active.value}`)
  const last = tabs.length - 1
  let next = current
  if (event.key === 'ArrowDown') next = current >= last ? 0 : current + 1
  else if (event.key === 'ArrowUp') next = current <= 0 ? last : current - 1
  else if (event.key === 'Home') next = 0
  else next = last
  if (next === current) return
  event.preventDefault()
  const target = tabs[next]
  target.focus()
  active.value = target.id.replace('tab-', '') as TabKey
}
/**
 * 代理输入框的占位文案：写成常量绑定，静态属性里的 `//` 会让 vue-tsc 模板解析崩掉。
 * 后端在 tts_proxy 为空时已经会自动读系统代理（注册表 ProxyServer），所以这里是「留空即可」而不是「必须填」。
 */
const proxyPlaceholder = '留空即跟随系统代理'

/** 发音人列表由后端给（Edge TTS 音色白名单），按「口音 · 性别」分组 */
const voices = ref<TtsVoice[]>([])
const previewing = ref(false)

/** 三个引擎的取舍各不相同，文案里直接说清代价 */
const engineOptions: { label: string; value: TtsEngine; desc: string }[] = [
  {
    label: 'Edge TTS',
    value: 'edge',
    desc: '音色最全（12 种），音质最好。会自动跟随系统代理（Clash / v2ray 打开「系统代理」即可）。',
  },
  {
    label: '有道发音',
    value: 'youdao',
    desc: '只有美音 / 英音两种，胜在国内直连稳定，网络受限时的替补。',
  },
  {
    label: '系统自带',
    value: 'system',
    desc: '用操作系统里的语音包，完全不联网。音质取决于系统装了什么语音。',
  },
]

/** 有道只有美音 / 英音两种，音色选择退化成口音选择 */
const youdaoOptions = [
  { label: '美音（US）', value: 'en-US-AriaNeural' },
  { label: '英音（UK）', value: 'en-GB-SoniaNeural' },
]

const engineDesc = computed(
  () => engineOptions.find((o) => o.value === settings.value.ttsEngine)?.desc ?? ''
)

/** 有道只认口音，Edge 给完整音色表，系统语音不需要选 */
const voiceOptions = computed<Array<SelectGroupOption | SelectOption>>(() => {
  // 有道只有美音 / 英音，平铺两项就够，不必分组
  if (settings.value.ttsEngine === 'youdao') {
    return youdaoOptions.map((o) => ({ label: o.label, value: o.value }))
  }
  type Group = {
    type: 'group'
    key: string
    label: string
    children: { label: string; value: string }[]
  }
  const groups = new Map<string, Group>()
  for (const v of voices.value) {
    const key = `${v.accent} · ${v.gender}`
    let group = groups.get(key)
    if (!group) {
      group = { type: 'group', key, label: key, children: [] }
      groups.set(key, group)
    }
    group.children.push({ label: `${v.name} · ${v.desc}`, value: v.id })
  }
  return [...groups.values()]
})

onMounted(async () => {
  try {
    voices.value = await window.ganci.ttsVoices()
  } catch {
    voices.value = []
  }
})

/** 换引擎：顺手把不兼容的音色归一化，并允许下次失败重新提示一次 */
function setEngine(value: TtsEngine): void {
  if (value === settings.value.ttsEngine) return
  const patch: Partial<Settings> = { ttsEngine: value }
  // 有道只认口音：从英音切过来就保留英音，其余统一回美音
  if (value === 'youdao' && !/^en-(US|GB)/.test(settings.value.ttsVoice)) {
    patch.ttsVoice = 'en-US-AriaNeural'
  }
  void store.save(patch)
  // 换了引擎就是新的选择，下次再连不上应该重新提示用户
  resetTtsFallbackNotice()
}

/** 试听走同一条合成链路，听到的就是实际播报效果 */
async function previewVoice(): Promise<void> {
  previewing.value = true
  try {
    const result = await speakWord('vocabulary', {
      voice: settings.value.ttsVoice,
      // 设置页自己会展示完整原因，别让全局降级提示再来一条
      silent: true,
    })
    // 系统引擎本来就 ok；只有在线合成失败回落时才值得打扰
    if (!result.ok && result.error) {
      const name = engineOptions.find((o) => o.value === settings.value.ttsEngine)?.label ?? '在线语音'
      message.warning(`${name} 试听失败，已改用系统发音：${result.error}`, { duration: 8000 })
    }
  } finally {
    previewing.value = false
  }
}



/** 时段在本地编辑，失焦/增删时才落库，避免每敲一个字就重排程 */
const windows = ref<TimeWindow[]>([])
const windowError = ref('')
let windowSeq = 0

function syncWindows(): void {
  windows.value = settings.value.windows.map((w) => ({ ...w }))
}
watch(() => settings.value.windows, syncWindows, { immediate: true, deep: true })

function validate(list: TimeWindow[]): string {
  if (!list.length) return '至少保留一个复习时段'
  for (const w of list) {
    const s = parseHHMM(w.start)
    const e = parseHHMM(w.end)
    if (s === null || e === null) return `「${w.start || '?'}–${w.end || '?'}」不是合法时间`
    if (e <= s) return '时段的结束时间要晚于开始时间（暂不支持跨零点）'
  }
  return ''
}

async function saveWindows(): Promise<void> {
  windowError.value = validate(windows.value)
  if (windowError.value) {
    message.warning(windowError.value)
    syncWindows()
    return
  }
  // ref 里的时段数组同样是 Proxy，跨 contextBridge 无法序列化，先拷成普通对象
  if (await store.save({ windows: windows.value.map((w) => ({ ...w })) })) windowError.value = ''
  else message.error('时段保存失败')
}

function addWindow(): void {
  windowSeq += 1
  windows.value.push({ id: `w${Date.now()}_${windowSeq}`, start: '09:00', end: '21:30' })
  void saveWindows()
}

function removeWindow(index: number): void {
  windows.value.splice(index, 1)
  void saveWindows()
}

function windowDuration(w: TimeWindow): string {
  const s = parseHHMM(w.start)
  const e = parseHHMM(w.end)
  if (s === null || e === null || e <= s) return '待修正'
  const minutes = e - s
  const hours = Math.floor(minutes / 60)
  const rest = minutes % 60
  if (!hours) return `${rest} 分钟`
  return rest ? `${hours} 小时 ${rest} 分` : `${hours} 小时`
}

async function setMode(mode: ReviewMode): Promise<void> {
  await store.save({ mode })
}

const practiceOptions: { label: string; value: PracticeMode }[] = [
  { label: '自动：新词默写，复习后选义', value: 'auto' },
  { label: '默写：看中文拼英文', value: 'spell' },
  { label: '看词选义：看英文选释义', value: 'choice' },
]

const practiceLabel = computed(
  () => practiceOptions.find((o) => o.value === settings.value.practiceMode)?.label.split('：')[0] ?? '自动'
)

const learnOrderOptions: { label: string; value: LearnOrder }[] = [
  { label: '按录入顺序：先导进来的先背', value: 'created' },
  { label: '按字母顺序：A→Z 背', value: 'term' },
  { label: '随机：每轮抽一批', value: 'random' },
]

const learnOrderHint = computed(() => {
  switch (settings.value.learnOrder) {
    case 'term':
      return '新词按字母排序取出。适合整本书想按词典顺序过一遍；同首字母的词会挨在一起。'
    case 'random':
      return '每轮从没学过的词里随机抽。适合不想被「A 开头」困住，但进度条跳得比较随意。'
    default:
      return '按 CSV / 手动录入的先后取词，最符合「从头背到尾」的直觉。'
  }
})

const practiceHint = computed(() => {
  switch (settings.value.practiceMode) {
    case 'spell':
      return '每张卡都只给中文，让你把英文拼出来；拼错任何字母都记为不认识。缺释义的词仍走翻牌。'
    case 'choice':
      return '每张卡都显示英文，给 4 个中文释义让你选；选错记为不认识。缺释义或干扰项不足时走翻牌。'
    default:
      return '新词第一次先默写，复习过的词改为四选一。两种题型都会自动判定认识/不认识。'
  }
})

function setLockLevel(level: LockLevel): void {
  if (level === settings.value.lockLevel) return
  if (level === 'app') {
    void store.save({ lockLevel: 'app' })
    return
  }
  dialog.warning({
    title: '开启 Kiosk 级锁定？',
    content: () =>
      h('div', { class: 'text-[13px] leading-6' }, [
        h('p', {}, '全屏复习期间会屏蔽这些系统操作：'),
        h('ul', { class: 'my-2 list-disc pl-5' }, [
          h('li', {}, 'Win 键（含开始菜单、Win+D、Win+L）'),
          h('li', {}, 'Alt + Tab 切换窗口'),
          h('li', {}, 'Alt + F4 关闭窗口、Alt + Space 菜单'),
          h('li', {}, 'Ctrl + Esc 打开开始菜单'),
        ]),
        h('p', { class: 'font-semibold text-danger' }, 'Ctrl + Alt + Del 属于系统安全序列，任何软件都无法屏蔽——这是刻意保留的最后退路。'),
        h('p', { class: 'mt-2' }, `本轮逃生键：${escapeComboLabel.value}。主进程异常时键盘钩子会在十几秒内自动解除，不会把你的桌面锁死。`),
      ]),
    positiveText: '我了解，开启 Kiosk',
    negativeText: '先用应用级',
    onPositiveClick: () => {
      void store.save({ lockLevel: 'kiosk' })
      if (!store.flow?.escapeShortcutReady) {
        message.warning('逃生快捷键注册失败，强制全屏会自动降级为温和弹窗')
      }
    },
  })
}

type NumberKey =
  | 'intervalMinutes'
  | 'wordsPerRound'
  | 'dailyNewWords'
  | 'delayQuotaPerDay'
  | 'delayMinutes'

async function saveNumber(key: NumberKey, raw: number | null): Promise<void> {
  if (raw === null) return
  const patch: Partial<Settings> = {}
  patch[key] = raw
  await store.save(patch)
}

const showDictDetail = ref(false)
const testTerm = ref('abandon')
const testHit = ref<{ phonetic: string; meaning: string; matchedVia?: string } | null>(null)
const testSearched = ref(false)

async function testDictionary(): Promise<void> {
  const term = testTerm.value.trim()
  if (!term) return
  const hit = await window.ganci.dictLookup(term).catch(() => null)
  testHit.value = hit ? { phonetic: hit.phonetic, meaning: hit.meaning, matchedVia: hit.matchedVia } : null
  testSearched.value = true
}

async function openDataDir(): Promise<void> {
  try {
    await window.ganci.openDataDir()
  } catch (err) {
    message.error(err instanceof Error ? err.message : '打开目录失败')
  }
}

/** 语境内容导入的默认落点：空串表示用「文档/赶词工导入」 */
async function pickImportDir(): Promise<void> {
  try {
    const dir = await window.ganci.contextPickFolder(settings.value.contextImportDir || '')
    if (dir) await store.save({ contextImportDir: dir })
  } catch (err) {
    message.error(err instanceof Error ? err.message : '选择文件夹失败')
  }
}

/** 所有时段加起来的总时长，给「复习时段」卡片做右上角摘要用 */
const totalWindowLabel = computed(() => {
  let minutes = 0
  for (const w of windows.value) {
    const s = parseHHMM(w.start)
    const e = parseHHMM(w.end)
    if (s === null || e === null || e <= s) continue
    minutes += e - s
  }
  if (!minutes) return '0 分钟'
  const h = Math.floor(minutes / 60)
  const m = minutes % 60
  if (!h) return `${m} 分钟`
  return m ? `${h} 小时 ${m} 分` : `${h} 小时`
})

const themeLabel = computed(
  () => themeOptions.find((o) => o.value === settings.value.themeMode)?.label ?? '亮色'
)
const accentLabel = computed(
  () => ACCENTS.find((a) => a.id === settings.value.themeAccent)?.name ?? '远山蓝'
)

/**
 * 当前发音人的人话名字：Edge 是「Aria · 美音女声」这种长串，
 * 侧栏塞不下，页签头部也只留短名，完整信息在下拉框里。
 */
const voiceLabel = computed(() => {
  if (settings.value.ttsEngine === 'system') return '系统语音'
  const hit = voices.value.find((v) => v.id === settings.value.ttsVoice)
  if (hit) return hit.name
  const preset = youdaoOptions.find((o) => o.value === settings.value.ttsVoice)
  return preset ? preset.label : '未选择'
})

/** 左栏页签下面那行小字：只概括范围，不重复页内具体数值 */
const tabHint = (key: TabKey): string => TABS.find((t) => t.key === key)?.hint ?? ''
const delayQuota = computed(() => store.dashboard?.delayQuota ?? settings.value.delayQuotaPerDay)
const delayUsed = computed(() => store.dashboard?.delayUsed ?? 0)
const delayPips = computed(() => Array.from({ length: Math.min(delayQuota.value, 20) }, (_, i) => i < delayUsed.value))
const delayRemaining = computed(() => Math.max(delayQuota.value - delayUsed.value, 0))

const dictKb = computed(() => {
  const bytes = store.dictionary?.bytes ?? 0
  return bytes ? `${(bytes / 1024 / 1024).toFixed(2)} MB` : '—'
})
const escapeKeys = computed(() => {
  const raw = store.flow?.escapeShortcutCombo ?? 'CommandOrControl+Alt+Escape'
  return raw.split('+').map((key) => (key === 'CommandOrControl' ? 'Ctrl' : key === 'Escape' ? 'Esc' : key))
})
const escapeComboLabel = computed(() => escapeKeys.value.join(' + '))
const lockAllHint = computed(() =>
  store.settings.lockAllDisplays ? '所有显示器都会进入全屏，副屏显示遮罩' : '只在主显示器全屏，副屏照常可用'
)

const themeOptions: { value: ThemeMode; label: string; icon: typeof SunnyOutline }[] = [
  { value: 'light', label: '亮色', icon: SunnyOutline },
  { value: 'dark', label: '暗色', icon: MoonOutline },
  { value: 'system', label: '跟随系统', icon: DesktopOutline },
]

const themeBusy = ref(false)

async function changeBackground(): Promise<void> {
  themeBusy.value = true
  try {
    await store.pickThemeBackground()
  } catch (err) {
    message.error(err instanceof Error ? err.message : '导入背景失败')
  } finally {
    themeBusy.value = false
  }
}

async function removeBackground(): Promise<void> {
  try {
    await store.clearThemeBackground()
  } catch {
    message.error('移除背景失败')
  }
}

/* ── 关于页：版本与更新 ─────────────────────────────────────── */

/** GitHub 仓库主页，项目信息里的「查看源码」用它 */
const REPO_URL = 'https://github.com/RayJenson/gancigong'
const RELEASES_URL = `${REPO_URL}/releases`

/**
 * 没检查过更新时的兜底版本号：构建时从 package.json 注入。
 * 检查过之后一律以 Rust 返回的 CARGO_PKG_VERSION 为准——两边读的是同一个版本字段。
 */
const APP_VERSION = __APP_VERSION__

/** 一次检查的结果；null = 这轮还没查过 */
const updateInfo = ref<UpdateInfo | null>(store.pendingUpdate)
const checking = ref(false)
const updateError = ref('')

// 启动时的静默检查可能比用户点进设置页更慢，回来了就补上
watch(
  () => store.pendingUpdate,
  (v) => {
    if (v && !updateInfo.value) updateInfo.value = v
  }
)

/** 上一次检查的时间，优先用本次结果，其次用设置里存的 */
const lastCheckedLabel = computed(() => {
  const ts = updateInfo.value?.checkedAt ?? settings.value.updateCheckedAt
  if (!ts) return '还没检查过'
  const d = new Date(ts)
  const pad = (n: number): string => String(n).padStart(2, '0')
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}`
})

const currentVersion = computed(() => updateInfo.value?.currentVersion ?? APP_VERSION)

/** 四种状态：没查过 / 有新版本 / 已是最新 / 仓库还没发过 Release / 检查失败 */
const updateState = computed<'idle' | 'newer' | 'latest' | 'none' | 'failed'>(() => {
  // 失败优先：留着上一轮「已是最新」的结论跟红字错误摆一起，自相矛盾
  if (updateError.value) return 'failed'
  const info = updateInfo.value
  if (!info) return 'idle'
  if (info.hasUpdate) return 'newer'
  return info.latestVersion ? 'latest' : 'none'
})

async function checkUpdate(): Promise<void> {
  if (checking.value) return
  checking.value = true
  updateError.value = ''
  try {
    updateInfo.value = await window.ganci.updateCheck()
    store.pendingUpdate = updateInfo.value
    // 后端已经写库，这里同步一份内存态，免得切页回来「上次检查」还是旧的
    store.settings = { ...store.settings, updateCheckedAt: updateInfo.value.checkedAt }
  } catch (err) {
    updateError.value = err instanceof Error ? err.message : String(err)
  } finally {
    checking.value = false
  }
}

async function openReleasePage(url?: string | null): Promise<void> {
  try {
    await window.ganci.openExternal(url || RELEASES_URL)
  } catch (err) {
    message.error(err instanceof Error ? err.message : '打开浏览器失败')
  }
}
</script>

<template>
  <div class="settings">
    <header class="page-head">
      <div>
        <h1 class="page-title">设置</h1>
        <p class="page-sub">把节奏调成你舒服的样子，剩下的交给赶词工按时敲门</p>
      </div>
      <div class="autosave">
        <span class="dot" />
        改动即时生效 · 只存本机
      </div>
    </header>

    <div class="shell">
      <nav
        ref="navRef"
        class="tabs"
        role="tablist"
        aria-orientation="vertical"
        aria-label="设置分类"
        @keydown="onTabKeydown"
      >
        <button
          v-for="tab in TABS"
          :id="`tab-${tab.key}`"
          :key="tab.key"
          type="button"
          role="tab"
          class="tab"
          :class="{ 'is-active': active === tab.key }"
          :aria-selected="active === tab.key"
          :aria-controls="`panel-${tab.key}`"
          :tabindex="active === tab.key ? 0 : -1"
          @click="active = tab.key"
        >
          <span class="tab-ico"><n-icon :component="tab.icon" :size="15" /></span>
          <span class="tab-text">
            <span class="tab-label">{{ tab.label }}</span>
            <span class="tab-value">{{ tabHint(tab.key) }}</span>
          </span>
        </button>
      </nav>

      <div class="tab-body">
        <section
          v-show="active === 'general'"
          id="panel-general-startup"
          class="panel"
          role="tabpanel"
          aria-labelledby="tab-general"
          aria-label="启动与常驻"
          tabindex="0"
        >
          <header class="panel-head">
            <span class="panel-ico"><n-icon :component="DesktopOutline" :size="16" /></span>
            <div>
              <h2 class="panel-title">启动与常驻</h2>
              <p class="panel-desc">它开机时要不要自己在，平时要不要待在桌面上。</p>
            </div>
            <span class="panel-chip">{{ settings.autostart ? '开机自启' : '手动启动' }}</span>
          </header>

          <div class="switch-row">
            <div class="switch-text">
              <div class="switch-title">开机自动启动</div>
              <div class="switch-desc">随 Windows 登录自动运行，不用每次自己点开</div>
            </div>
            <n-switch
              :value="settings.autostart"
              size="small"
              @update:value="(v: boolean) => store.save({ autostart: v })"
            />
          </div>
          <div class="switch-row">
            <div class="switch-text">
              <div class="switch-title">桌面悬浮球</div>
              <div class="switch-desc">常驻桌面，点一下快速复习、背单词或打开页面</div>
            </div>
            <n-switch
              :value="settings.floatBall"
              size="small"
              @update:value="(v: boolean) => store.save({ floatBall: v })"
            />
          </div>
          <div class="switch-row">
            <div class="switch-text">
              <div class="switch-title">桌面飘词</div>
              <div class="switch-desc">屏幕顶部不定时飘过正在学的单词，鼠标停上去看释义，不挡点击</div>
            </div>
            <n-switch
              :value="settings.wordRain"
              size="small"
              @update:value="(v: boolean) => store.save({ wordRain: v })"
            />
          </div>

          <div class="sub-block">
            <div class="sub-title">悬浮球外观</div>
            <div class="ball-row">
              <div class="ball-preview" :style="{ width: ballPreviewSize, height: ballPreviewSize }">
                <img :src="ballImageUrl || appIcon" alt="悬浮球预览" draggable="false" />
              </div>
              <div class="ball-controls">
                <div class="wr-row">
                  <span class="wr-label">大小</span>
                  <div class="wr-ctl ball-ctl">
                    <n-slider
                      class="ball-slider"
                      :value="settings.floatBallSize"
                      :min="32"
                      :max="96"
                      :step="2"
                      :tooltip="false"
                      @update:value="setBallSize"
                    />
                    <span class="wr-val">{{ settings.floatBallSize }} px</span>
                  </div>
                </div>
                <div class="ball-actions">
                  <n-button size="tiny" :loading="ballBusy" @click="pickBallImage">选择图片</n-button>
                  <n-button v-if="ballImageUrl" size="tiny" quaternary type="error" @click="clearBallImage">
                    恢复默认图标
                  </n-button>
                </div>
                <div class="ball-hint">选图后会弹出圆形裁剪框，方图裁出来最清楚</div>
              </div>
            </div>
          </div>
        </section>

        <section
          v-show="active === 'review'"
          id="panel-review"
          class="panel"
          role="tabpanel"
          aria-labelledby="tab-review"
          tabindex="0"
        >
          <header class="panel-head">
            <span class="panel-ico"><n-icon :component="CalendarOutline" :size="16" /></span>
            <div>
              <h2 class="panel-title">复习时段</h2>
              <p class="panel-desc">只在这些时间区间内打扰你，区间外不会弹窗。</p>
            </div>
            <span class="panel-chip">
              {{ windows.length }} 段 · 共 {{ totalWindowLabel }}
            </span>
          </header>

          <div class="window-list">
            <div v-for="(w, i) in windows" :key="w.id" class="window-row">
              <span class="window-index">{{ String(i + 1).padStart(2, '0') }}</span>
              <div class="window-times">
                <n-input
                  v-model:value="w.start"
                  class="time-input"
                  size="small"
                  placeholder="09:00"
                  @blur="saveWindows"
                />
                <span class="window-dash">–</span>
                <n-input
                  v-model:value="w.end"
                  class="time-input"
                  size="small"
                  placeholder="21:30"
                  @blur="saveWindows"
                />
              </div>
              <span class="window-duration">{{ windowDuration(w) }}</span>
              <n-popconfirm @positive-click="removeWindow(i)">
                <template #trigger>
                  <n-button class="window-del" size="tiny" quaternary type="error" aria-label="删除这个时段">
                    <template #icon>
                      <n-icon :component="TrashOutline" :size="14" />
                    </template>
                  </n-button>
                </template>
                删除这个时段？
              </n-popconfirm>
            </div>
          </div>

          <button type="button" class="add-window" @click="addWindow">
            <n-icon :component="AddOutline" :size="14" />
            添加时段
          </button>
          <div v-if="windowError" class="window-error">
            <n-icon :component="WarningOutline" :size="13" />
            {{ windowError }}
          </div>

          <div class="field-grid">
            <label class="field">
              <span class="field-head">
                <span class="field-label">弹窗间隔</span>
                <span class="field-range">1–240</span>
              </span>
              <n-input-number
                :value="settings.intervalMinutes"
                class="num-input"
                size="small"
                :min="1"
                :max="240"
                @update:value="(v: number | null) => saveNumber('intervalMinutes', v)"
              >
                <template #suffix><span class="unit">分钟</span></template>
              </n-input-number>
            </label>
            <label class="field">
              <span class="field-head">
                <span class="field-label">单次单词数</span>
                <span class="field-range">1–60</span>
              </span>
              <n-input-number
                :value="settings.wordsPerRound"
                class="num-input"
                size="small"
                :min="1"
                :max="60"
                @update:value="(v: number | null) => saveNumber('wordsPerRound', v)"
              >
                <template #suffix><span class="unit">词</span></template>
              </n-input-number>
            </label>
            <label class="field">
              <span class="field-head">
                <span class="field-label">每日新词目标</span>
                <span class="field-range">1–100</span>
              </span>
              <n-input-number
                :value="settings.dailyNewWords"
                class="num-input"
                size="small"
                :min="1"
                :max="100"
                @update:value="(v: number | null) => saveNumber('dailyNewWords', v)"
              >
                <template #suffix><span class="unit">词</span></template>
              </n-input-number>
            </label>
          </div>
        </section>

        <section
          v-show="active === 'review'"
          id="panel-review-mode"
          class="panel"
          role="tabpanel"
          aria-labelledby="tab-review"
          aria-label="复习形态"
          tabindex="0"
        >
          <header class="panel-head">
            <span class="panel-ico"><n-icon :component="SpeedometerOutline" :size="16" /></span>
            <div>
              <h2 class="panel-title">复习形态</h2>
              <p class="panel-desc">决定到点时它以多强势的方式出现。</p>
            </div>
            <span class="panel-chip">{{ practiceLabel }}</span>
          </header>

          <div class="choice-grid" role="group" aria-label="复习形态">
            <button
              type="button"
              class="choice-card"
              :class="{ 'is-active': settings.mode === 'gentle' }"
              :aria-pressed="settings.mode === 'gentle'"
              @click="setMode('gentle')"
            >
              <span class="choice-top">
                <span class="choice-ico"><n-icon :component="MoonOutline" :size="15" /></span>
                <span class="choice-name">温和弹窗</span>
                <span class="choice-mark" aria-hidden="true" />
              </span>
              <span class="choice-desc">右上角常驻小窗，可以关掉（算一次延后），不影响你继续用电脑。</span>
            </button>
            <button
              type="button"
              class="choice-card"
              :class="{ 'is-active': settings.mode === 'fullscreen' }"
              :aria-pressed="settings.mode === 'fullscreen'"
              @click="setMode('fullscreen')"
            >
              <span class="choice-top">
                <span class="choice-ico"><n-icon :component="DesktopOutline" :size="15" /></span>
                <span class="choice-name">强制全屏</span>
                <span class="choice-mark" aria-hidden="true" />
              </span>
              <span class="choice-desc">全屏遮住桌面，标记完本轮最后一个词才能回到桌面。</span>
            </button>
          </div>

          <div class="sub-block">
            <div class="sub-title">出题方式</div>
            <n-select
              class="practice-select"
              size="small"
              :value="settings.practiceMode"
              :options="practiceOptions"
              @update:value="(v: PracticeMode) => store.save({ practiceMode: v })"
            />
            <div class="hint">
              <n-icon :component="InformationCircleOutline" :size="14" class="hint-ico" />
              <span>{{ practiceHint }}</span>
            </div>
          </div>

          <div class="sub-block">
            <div class="sub-title">背词顺序</div>
            <n-select
              class="practice-select"
              size="small"
              :value="settings.learnOrder"
              :options="learnOrderOptions"
              @update:value="(v: LearnOrder) => store.save({ learnOrder: v })"
            />
            <div class="hint">
              <n-icon :component="InformationCircleOutline" :size="14" class="hint-ico" />
              <span>{{ learnOrderHint }} 只影响新词，复习到期的词仍按到期时间先后排。</span>
            </div>
          </div>

          <div v-if="settings.mode === 'fullscreen'" class="sub-block reveal">
            <div class="sub-title">锁定强度</div>
            <div class="lock-list" role="group" aria-label="锁定强度">
              <button
                type="button"
                class="lock-row"
                :class="{ 'is-active': settings.lockLevel === 'app' }"
                :aria-pressed="settings.lockLevel === 'app'"
                @click="setLockLevel('app')"
              >
                <span class="lock-dot" aria-hidden="true" />
                <span class="lock-body">
                  <span class="lock-name"><n-icon :component="LockClosedOutline" :size="13" /> 应用级</span>
                  <span class="lock-desc">只锁本程序窗口：置顶、抢焦点、隐藏关闭入口。零风险。</span>
                </span>
              </button>
              <button
                type="button"
                class="lock-row"
                :class="{ 'is-active': settings.lockLevel === 'kiosk' }"
                :aria-pressed="settings.lockLevel === 'kiosk'"
                @click="setLockLevel('kiosk')"
              >
                <span class="lock-dot" aria-hidden="true" />
                <span class="lock-body">
                  <span class="lock-name">
                    <n-icon :component="ShieldCheckmarkOutline" :size="13" /> Kiosk 级
                    <span class="lock-tag">强锁定</span>
                  </span>
                  <span class="lock-desc">
                    额外屏蔽 Win / Alt+Tab / Alt+F4 / Ctrl+Esc；逃生键 {{ escapeComboLabel }} 常驻，Ctrl+Alt+Del 始终可用。
                  </span>
                </span>
              </button>
            </div>

            <div class="switch-row">
              <div class="switch-text">
                <div class="switch-title">所有显示器一起锁</div>
                <div class="switch-desc">{{ lockAllHint }}</div>
              </div>
              <n-switch
                :value="settings.lockAllDisplays"
                size="small"
                @update:value="(v: boolean) => store.save({ lockAllDisplays: v })"
              />
            </div>

            <div v-if="!store.flow?.escapeShortcutReady" class="warn">
              <n-icon :component="WarningOutline" :size="14" class="warn-ico" />
              <span>
                逃生快捷键 {{ escapeComboLabel }} 当前注册失败（可能被其他程序占用）。此时选强制全屏会自动降级为温和弹窗，不会锁死桌面。
              </span>
            </div>
          </div>
        </section>

        <section
          v-show="active === 'review'"
          id="panel-review-delay"
          class="panel"
          role="tabpanel"
          aria-labelledby="tab-review"
          aria-label="延后策略"
          tabindex="0"
        >
          <header class="panel-head">
            <span class="panel-ico"><n-icon :component="HourglassOutline" :size="16" /></span>
            <div>
              <h2 class="panel-title">延后策略</h2>
              <p class="panel-desc">给自己留口气，也防止无限摆烂。</p>
            </div>
            <span class="panel-chip">今日已用 {{ delayUsed }} 次</span>
          </header>

          <div class="delay-meter">
            <div>
              <div class="delay-num">{{ delayUsed }}<em>/ {{ delayQuota }} 次</em></div>
              <div class="delay-caption">今日已用 · 还能推迟 {{ delayRemaining }} 次</div>
            </div>
          </div>
          <div v-if="delayPips.length" class="delay-pips" aria-hidden="true">
            <i v-for="(on, i) in delayPips" :key="i" :class="{ on }" />
          </div>

          <div class="field-grid two">
            <label class="field">
              <span class="field-head">
                <span class="field-label">每日延后次数</span>
                <span class="field-range">0–20</span>
              </span>
              <n-input-number
                :value="settings.delayQuotaPerDay"
                class="num-input"
                size="small"
                :min="0"
                :max="20"
                @update:value="(v: number | null) => saveNumber('delayQuotaPerDay', v)"
              >
                <template #suffix><span class="unit">次</span></template>
              </n-input-number>
            </label>
            <label class="field">
              <span class="field-head">
                <span class="field-label">每次推迟</span>
                <span class="field-range">1–120</span>
              </span>
              <n-input-number
                :value="settings.delayMinutes"
                class="num-input"
                size="small"
                :min="1"
                :max="120"
                @update:value="(v: number | null) => saveNumber('delayMinutes', v)"
              >
                <template #suffix><span class="unit">分钟</span></template>
              </n-input-number>
            </label>
          </div>
          <p class="panel-foot">推迟后的时间点会自动钳进复习时段。</p>
        </section>

        <section
          v-show="active === 'appearance'"
          id="panel-appearance"
          class="panel"
          role="tabpanel"
          aria-labelledby="tab-appearance"
          tabindex="0"
        >
          <header class="panel-head">
            <span class="panel-ico"><n-icon :component="ColorPaletteOutline" :size="16" /></span>
            <div>
              <h2 class="panel-title">主题皮肤</h2>
              <p class="panel-desc">亮色、暗色或跟随系统，挑一个主题色，也可以铺一张自己的背景。</p>
            </div>
            <span class="panel-chip">{{ themeLabel }} · {{ accentLabel }}</span>
          </header>

          <div class="theme-grid" role="group" aria-label="主题模式">
            <button
              v-for="opt in themeOptions"
              :key="opt.value"
              type="button"
              class="theme-card"
              :class="{ 'is-active': settings.themeMode === opt.value }"
              :aria-pressed="settings.themeMode === opt.value"
              @click="store.setThemeMode(opt.value)"
            >
              <span class="theme-preview" :class="`is-${opt.value}`" aria-hidden="true">
                <span class="tp-rail" />
                <span class="tp-body">
                  <span class="tp-bar" />
                  <span class="tp-card" />
                  <span class="tp-card short" />
                </span>
                <span v-if="opt.value === 'system'" class="tp-split" />
              </span>
              <span class="theme-name">
                <n-icon :component="opt.icon" :size="13" />
                {{ opt.label }}
                <span class="theme-mark" aria-hidden="true" />
              </span>
            </button>
          </div>

          <div class="sub-block">
            <div class="sub-title">主题色</div>
            <div class="accent-grid" role="group" aria-label="主题色">
              <button
                v-for="accent in ACCENTS"
                :key="accent.id"
                type="button"
                class="accent-card"
                :class="{ 'is-active': settings.themeAccent === accent.id }"
                :aria-pressed="settings.themeAccent === accent.id"
                @click="store.setThemeAccent(accent.id)"
              >
                <span class="accent-dot" :style="{ background: accent.swatch }" aria-hidden="true" />
                <span class="accent-name">{{ accent.name }}</span>
                <span class="theme-mark" aria-hidden="true" />
              </button>
            </div>
          </div>

          <div class="sub-block">
            <div class="sub-title">自定义背景</div>
            <div v-if="store.themeBackgroundUrl" class="skin-current">
              <span
                class="skin-thumb"
                :style="{ backgroundImage: `url(${store.themeBackgroundUrl})` }"
                aria-hidden="true"
              />
              <div class="skin-meta">
                <span class="skin-title">已启用自定义背景</span>
                <span class="skin-sub">图片只保存在本机数据目录</span>
              </div>
              <n-button size="tiny" quaternary :disabled="themeBusy" @click="changeBackground">更换</n-button>
              <n-popconfirm @positive-click="removeBackground">
                <template #trigger>
                  <n-button size="tiny" quaternary type="error" :disabled="themeBusy">移除</n-button>
                </template>
                移除自定义背景？
              </n-popconfirm>
            </div>
            <button v-else type="button" class="skin-upload" :disabled="themeBusy" @click="changeBackground">
              <n-icon :component="ImageOutline" :size="17" />
              <span class="skin-upload-title">{{ themeBusy ? '正在导入…' : '上传背景图片' }}</span>
              <span class="skin-upload-sub">PNG / JPG / WebP · 最大 20 MB</span>
            </button>

            <!-- 一直显示：原来套了 v-if，没传过背景图的人根本不知道有这个设置 -->
            <div class="scrim-box" :class="{ 'is-locked': !store.themeBackgroundUrl }">
              <div class="scrim-row">
                <span class="scrim-label">背景显示强度</span>
                <n-slider
                  class="scrim-slider"
                  :value="settings.themeScrim"
                  :min="0"
                  :max="100"
                  :step="5"
                  :tooltip="false"
                  :disabled="!store.themeBackgroundUrl"
                  @update:value="(v: number) => store.setThemeScrim(v)"
                />
                <span class="scrim-value">{{ settings.themeScrim }}%</span>
              </div>
              <div class="scrim-scale">
                <span>壁纸更淡</span>
                <span>壁纸更清楚</span>
              </div>
              <p v-if="!store.themeBackgroundUrl" class="scrim-hint">
                <n-icon :component="InformationCircleOutline" :size="13" />
                先上传一张背景图片，这一项才能拖动
              </p>
            </div>
          </div>
          <p class="panel-foot">强度越高壁纸越清楚，卡片同时更透；文字吃力就往左收一点。</p>
        </section>

        <section
          v-show="active === 'appearance'"
          id="panel-wordrain"
          class="panel"
          role="tabpanel"
          aria-labelledby="tab-appearance"
          aria-label="桌面飘词"
          tabindex="0"
        >
          <header class="panel-head">
            <span class="panel-ico"><n-icon :component="SparklesOutline" :size="16" /></span>
            <div>
              <h2 class="panel-title">桌面飘词</h2>
              <p class="panel-desc">
                屏幕顶部不定时飘过正在学的词，鼠标停上去看释义，不抢焦点也不挡点击。
              </p>
            </div>
            <span class="panel-chip">
              {{ settings.wordRain ? `${settings.wordRainLanes} 轨 · ${speedLabel}` : '已关闭' }}
            </span>
          </header>

          <div v-if="!settings.wordRain" class="hint">
            <n-icon :component="InformationCircleOutline" :size="14" class="hint-ico" />
            <span>还没开启。打开「常规设置 → 启动与常驻」里的「桌面飘词」开关就会开始飘。</span>
          </div>

          <div
            v-if="rainStats"
            class="wr-stat"
            :class="{ 'is-empty': rainStats.total === 0 }"
          >
            <span class="wr-stat-main">
              当前词表可飘 <strong>{{ rainStats.total }}</strong> 个词
            </span>
            <span class="wr-stat-sub">
              错词 {{ rainStats.wrong }} · 待复习 {{ rainStats.due }} · 今日新学 {{ rainStats.today }}
            </span>
          </div>

          <div v-if="rainStats && rainStats.total === 0" class="hint">
            <n-icon :component="WarningOutline" :size="14" class="hint-ico" />
            <span>
              这个词表里还没有任何可飘的词（错词、待复习、今日新学都是 0），所以屏幕上不会出现单词。
              先去背几个词，或换一本词书。
            </span>
          </div>
          <div
            v-else-if="rainStats && rainSourceCount === 0"
            class="hint"
          >
            <n-icon :component="InformationCircleOutline" :size="14" class="hint-ico" />
            <span>
              所选来源现在 0 个词。为了不让你对着空气等，取词会自动降级到该词表里的其他词。
            </span>
          </div>

          <div class="wr-group">
            <div class="sub-block">
              <div class="sub-title">节奏</div>
              <div class="wr-row">
                <span class="wr-label">出现间隔</span>
                <div class="wr-ctl">
                  <n-input-number
                    size="small"
                    class="wr-num"
                    :value="settings.wordRainMinInterval"
                    :min="5"
                    :max="300"
                    :step="5"
                    @update:value="(v: number | null) => onIntervalChange(v, true)"
                  />
                  <span class="wr-sep">–</span>
                  <n-input-number
                    size="small"
                    class="wr-num"
                    :value="settings.wordRainMaxInterval"
                    :min="5"
                    :max="300"
                    :step="5"
                    @update:value="(v: number | null) => onIntervalChange(v, false)"
                  />
                  <span class="wr-unit">秒</span>
                </div>
              </div>
              <div class="wr-row">
                <span class="wr-label">每次飘几个</span>
                <div class="wr-ctl">
                  <n-input-number
                    size="small"
                    class="wr-num"
                    :value="settings.wordRainPerBatch"
                    :min="1"
                    :max="5"
                    @update:value="(v: number | null) => v && store.save({ wordRainPerBatch: v })"
                  />
                  <span class="wr-unit">个</span>
                </div>
              </div>
              <div class="wr-row">
                <span class="wr-label">同屏上限</span>
                <div class="wr-ctl">
                  <n-slider
                    class="wr-slider"
                    :value="settings.wordRainMaxLive"
                    :min="1"
                    :max="8"
                    :step="1"
                    :tooltip="false"
                    @update:value="(v: number) => saveRainSoon({ wordRainMaxLive: v })"
                  />
                  <span class="wr-val">{{ settings.wordRainMaxLive }} 个</span>
                </div>
              </div>
              <div class="wr-row">
                <span class="wr-label">移动速度</span>
                <div class="wr-ctl">
                  <button
                    v-for="opt in SPEED_OPTIONS"
                    :key="opt.value"
                    type="button"
                    class="wr-chip"
                    :class="{ 'is-active': settings.wordRainSpeed === opt.value }"
                    :aria-pressed="settings.wordRainSpeed === opt.value"
                    @click="store.save({ wordRainSpeed: opt.value })"
                  >
                    {{ opt.label }}
                  </button>
                </div>
              </div>
            </div>

            <div class="sub-block">
              <div class="sub-title">文字</div>
              <div class="wr-row">
                <span class="wr-label">字号</span>
                <div class="wr-ctl">
                  <n-slider
                    class="wr-slider"
                    :value="settings.wordRainFontSize"
                    :min="12"
                    :max="40"
                    :step="2"
                    :tooltip="false"
                    @update:value="(v: number) => saveRainSoon({ wordRainFontSize: v })"
                  />
                  <span class="wr-val">{{ settings.wordRainFontSize }}px</span>
                </div>
              </div>
              <div class="wr-row">
                <span class="wr-label">字体</span>
                <div class="wr-ctl">
                  <n-select
                    class="wr-select"
                    size="small"
                    :value="settings.wordRainFontFamily"
                    :options="FONT_OPTIONS"
                    @update:value="(v: string) => store.save({ wordRainFontFamily: v })"
                  />
                </div>
              </div>
              <div class="wr-row">
                <span class="wr-label">颜色</span>
                <div class="wr-ctl">
                  <button
                    v-for="opt in COLOR_MODE_OPTIONS"
                    :key="opt.value"
                    type="button"
                    class="wr-chip"
                    :class="{ 'is-active': settings.wordRainColorMode === opt.value }"
                    :aria-pressed="settings.wordRainColorMode === opt.value"
                    @click="setColorMode(opt.value)"
                  >
                    {{ opt.label }}
                  </button>
                  <label
                    v-if="settings.wordRainColorMode === 'solid'"
                    class="wr-color"
                    :style="{ background: settings.wordRainColor }"
                    :title="settings.wordRainColor"
                  >
                    <input type="color" :value="settings.wordRainColor" @input="onNativeColor" />
                  </label>
                </div>
              </div>
              <div class="wr-row">
                <span class="wr-label">不透明度</span>
                <div class="wr-ctl">
                  <n-slider
                    class="wr-slider"
                    :value="settings.wordRainOpacity"
                    :min="20"
                    :max="100"
                    :step="5"
                    :tooltip="false"
                    @update:value="(v: number) => saveRainSoon({ wordRainOpacity: v })"
                  />
                  <span class="wr-val">{{ settings.wordRainOpacity }}%</span>
                </div>
              </div>
              <div class="wr-row">
                <span class="wr-label">文字描边</span>
                <div class="wr-ctl">
                  <n-switch
                    :value="settings.wordRainStroke"
                    size="small"
                    @update:value="(v: boolean) => store.save({ wordRainStroke: v })"
                  />
                </div>
              </div>
              <div class="wr-row">
                <span class="wr-label">悬停时显示音标</span>
                <div class="wr-ctl">
                  <n-switch
                    :value="settings.wordRainShowPhonetic"
                    size="small"
                    @update:value="(v: boolean) => store.save({ wordRainShowPhonetic: v })"
                  />
                </div>
              </div>
            </div>

            <div class="sub-block">
              <div class="sub-title">布局</div>
              <div class="wr-row">
                <span class="wr-label">轨道数</span>
                <div class="wr-ctl">
                  <button
                    v-for="opt in LANE_OPTIONS"
                    :key="opt.value"
                    type="button"
                    class="wr-chip"
                    :class="{ 'is-active': settings.wordRainLanes === opt.value }"
                    :aria-pressed="settings.wordRainLanes === opt.value"
                    @click="store.save({ wordRainLanes: opt.value })"
                  >
                    {{ opt.label }}
                  </button>
                </div>
              </div>
              <div class="wr-row">
                <span class="wr-label">距屏幕顶部</span>
                <div class="wr-ctl">
                  <n-slider
                    class="wr-slider"
                    :value="settings.wordRainTopOffset"
                    :min="0"
                    :max="200"
                    :step="4"
                    :tooltip="false"
                    @update:value="(v: number) => saveRainSoon({ wordRainTopOffset: v })"
                  />
                  <span class="wr-val">{{ settings.wordRainTopOffset }}px</span>
                </div>
              </div>
              <div class="wr-row">
                <span class="wr-label">滚动方向</span>
                <div class="wr-ctl">
                  <button
                    v-for="opt in DIRECTION_OPTIONS"
                    :key="opt.value"
                    type="button"
                    class="wr-chip"
                    :class="{ 'is-active': settings.wordRainDirection === opt.value }"
                    :aria-pressed="settings.wordRainDirection === opt.value"
                    @click="store.save({ wordRainDirection: opt.value })"
                  >
                    {{ opt.label }}
                  </button>
                </div>
              </div>
              <div class="wr-row">
                <span class="wr-label">显示在哪块屏幕</span>
                <div class="wr-ctl">
                  <button
                    v-for="opt in DISPLAY_OPTIONS"
                    :key="opt.value"
                    type="button"
                    class="wr-chip"
                    :class="{ 'is-active': settings.wordRainDisplay === opt.value }"
                    :aria-pressed="settings.wordRainDisplay === opt.value"
                    @click="store.save({ wordRainDisplay: opt.value })"
                  >
                    {{ opt.label }}
                  </button>
                </div>
              </div>
            </div>

            <div class="sub-block">
              <div class="sub-title">内容</div>
              <div class="wr-row">
                <span class="wr-label">取词来源</span>
                <div class="wr-ctl">
                  <n-select
                    class="wr-select-wide"
                    size="small"
                    :value="settings.wordRainSource"
                    :options="SOURCE_OPTIONS"
                    @update:value="(v: Settings['wordRainSource']) => store.save({ wordRainSource: v })"
                  />
                </div>
              </div>
              <div class="wr-row">
                <span class="wr-label">只在复习时段内显示</span>
                <div class="wr-ctl">
                  <n-switch
                    :value="settings.wordRainOnlyInWindow"
                    size="small"
                    @update:value="(v: boolean) => store.save({ wordRainOnlyInWindow: v })"
                  />
                </div>
              </div>
              <div class="wr-row">
                <span class="wr-label">全屏应用时隐藏</span>
                <div class="wr-ctl">
                  <n-switch
                    :value="settings.wordRainHideFullscreen"
                    size="small"
                    @update:value="(v: boolean) => store.save({ wordRainHideFullscreen: v })"
                  />
                </div>
              </div>
              <div class="wr-row">
                <span class="wr-label">鼠标停留多久算悬停</span>
                <div class="wr-ctl">
                  <n-input-number
                    size="small"
                    class="wr-num"
                    :value="settings.wordRainHoverDelay"
                    :min="0"
                    :max="1000"
                    :step="50"
                    @update:value="(v: number | null) => v !== null && saveRainSoon({ wordRainHoverDelay: v })"
                  />
                  <span class="wr-unit">毫秒</span>
                </div>
              </div>
              <div class="hint">
                <n-icon :component="InformationCircleOutline" :size="14" class="hint-ico" />
                <span>
                  {{ sourceLabel }}；飘词只读词库，不改到期时间、不计入复习统计。复习弹窗出现时会自动让位。
                  {{ rainWindowNote }}
                </span>
              </div>
            </div>
          </div>
          <p class="panel-foot">
            平时窗口完全鼠标穿透，只有鼠标停在某个词上时才临时解除——所以词能停住看释义、点一下跳词详情，
            其余时候不会挡住你任何点击。需要安静一会儿就右键托盘图标选「静默飘词 1 小时」。
          </p>
        </section>

        <section
          v-show="active === 'general'"
          id="panel-general-tts"
          class="panel"
          role="tabpanel"
          aria-labelledby="tab-general"
          aria-label="提醒与发音"
          tabindex="0"
        >
          <header class="panel-head">
            <span class="panel-ico"><n-icon :component="NotificationsOutline" :size="16" /></span>
            <div>
              <h2 class="panel-title">提醒与发音</h2>
              <p class="panel-desc">自动播报、发音引擎与紧急逃生键。</p>
            </div>
            <span class="panel-chip">{{ settings.ttsEnabled ? voiceLabel : '发音已关闭' }}</span>
          </header>

          <div class="switch-row">
            <div class="switch-text">
              <div class="switch-title">自动播报发音</div>
              <div class="switch-desc">学习 / 复习时自动读词，作答后再播一遍</div>
            </div>
            <n-switch
              :value="settings.ttsEnabled"
              size="small"
              @update:value="(v: boolean) => store.save({ ttsEnabled: v })"
            />
          </div>

          <div class="sub-block">
            <div class="sub-title">发音引擎</div>
            <div class="engine-grid" role="group" aria-label="发音引擎">
              <button
                v-for="opt in engineOptions"
                :key="opt.value"
                type="button"
                class="engine-card"
                :class="{ 'is-active': settings.ttsEngine === opt.value }"
                :aria-pressed="settings.ttsEngine === opt.value"
                @click="setEngine(opt.value)"
              >
                <span class="engine-name">
                  {{ opt.label }}
                  <span class="engine-mark" aria-hidden="true" />
                </span>
              </button>
            </div>
            <div class="hint">
              <n-icon :component="InformationCircleOutline" :size="14" class="hint-ico" />
              <span>{{ engineDesc }}</span>
            </div>
            <div v-if="settings.ttsEngine === 'edge'" class="hint">
              <n-icon :component="WarningOutline" :size="14" class="hint-ico" />
              <span>Edge 语音连不上时会自动降级为系统发音，第一次会提示你一次。</span>
            </div>
          </div>

          <div v-if="settings.ttsEngine !== 'system'" class="switch-row">
            <div class="switch-text">
              <div class="switch-title">{{ settings.ttsEngine === 'youdao' ? '口音' : '发音人' }}</div>
              <div class="switch-desc">
                {{
                  settings.ttsEngine === 'youdao'
                    ? '有道只提供美音 / 英音两种'
                    : 'Edge 在线语音，跨平台同一套音色'
                }}
              </div>
            </div>
            <div class="voice-picker">
              <n-select
                class="voice-select"
                size="small"
                :value="settings.ttsVoice"
                :options="voiceOptions"
                :consistent-menu-width="false"
                @update:value="(v: string) => store.save({ ttsVoice: v })"
              />
              <n-button size="small" quaternary :loading="previewing" @click="previewVoice">
                <template #icon>
                  <n-icon :component="VolumeHighOutline" :size="15" />
                </template>
              </n-button>
            </div>
          </div>
          <div v-if="settings.ttsEngine === 'edge'" class="switch-row proxy-row">
            <div class="switch-text">
              <div class="switch-title">语音代理</div>
              <div class="switch-desc">留空即可：会自动读取系统代理（Clash / v2ray 开「系统代理」就够了）。要单独指定时填 http://127.0.0.1:端口</div>
            </div>
            <n-input
              class="proxy-input"
              size="small"
              :value="settings.ttsProxy"
              :placeholder="proxyPlaceholder"
              @change="(v: string) => store.save({ ttsProxy: v.trim() })"
            />
          </div>
          <div class="shortcut-row">
            <div>
              <div class="shortcut-label">紧急逃生快捷键</div>
              <div class="keys">
                <template v-for="(key, i) in escapeKeys" :key="key">
                  <span v-if="i > 0" class="kbd-sep">+</span>
                  <kbd class="kbd">{{ key }}</kbd>
                </template>
              </div>
            </div>
            <span v-if="store.flow?.escapeShortcutReady" class="pill ok">
              <span class="dot" />已注册
            </span>
            <span v-else class="pill bad">注册失败 · 自动降级</span>
          </div>
        </section>

        <section
          v-show="active === 'general'"
          id="panel-general-translate"
          class="panel"
          role="tabpanel"
          aria-labelledby="tab-general"
          aria-label="语境翻译"
          tabindex="0"
        >
          <header class="panel-head">
            <span class="panel-ico"><n-icon :component="LanguageOutline" :size="16" /></span>
            <div>
              <h2 class="panel-title">语境翻译</h2>
              <p class="panel-desc">把字幕整句翻成中文，用你在「模型配置」里加的模型。</p>
            </div>
            <span class="panel-chip">按需使用</span>
          </header>

          <div class="sub-block">
            <div class="sub-title">用哪个模型翻译</div>
            <div class="translate-form">
              <label class="translate-field">
                <span>模型（按服务商分组）</span>
                <n-select
                  size="small"
                  filterable
                  :value="settings.translationModelId"
                  :options="modelOptionsGrouped"
                  placeholder="选一个已勾选的模型"
                  @update:value="setTranslateModel"
                />
              </label>
              <n-button size="small" secondary @click="active = 'models'">管理模型</n-button>
            </div>

            <div v-if="!models.length" class="hint">
              <n-icon :component="WarningOutline" :size="14" class="hint-ico" />
              <span>还没有可用模型：切到左侧「模型配置」加服务商、填 Key、勾选模型。</span>
            </div>
            <div class="hint">
              <n-icon :component="InformationCircleOutline" :size="14" class="hint-ico" />
              <span>列表只显示你在「模型配置」里勾选过的模型；换模型后译文会重新生成。</span>
            </div>
          </div>

          <p class="panel-foot">在视频播放界面点「整句译文」按钮即可翻译当前这一集，同一句只翻一次、不重复计费。</p>
        </section>

        <section
          v-show="active === 'general'"
          id="panel-general-data"
          class="panel"
          role="tabpanel"
          aria-labelledby="tab-general"
          aria-label="数据与隐私"
          tabindex="0"
        >
          <header class="panel-head">
            <span class="panel-ico"><n-icon :component="HardwareChipOutline" :size="16" /></span>
            <div>
              <h2 class="panel-title">数据与隐私</h2>
              <p class="panel-desc">单词、复习记录、设置全部留在本机。</p>
            </div>
            <span class="panel-chip">词库 {{ dictKb }}</span>
          </header>

          <div class="privacy-note">
            <n-icon :component="CloudOfflineOutline" :size="14" />
            单词与复习记录只存本机；发音按你选的引擎联网合成，且只发送当前单词
          </div>
          <div class="path-label">数据目录</div>
          <div class="path-box" :title="store.dataDir">{{ store.dataDir }}</div>
          <div class="data-actions">
            <n-button size="small" @click="openDataDir">
              <template #icon>
                <n-icon :component="FolderOpenOutline" :size="14" />
              </template>
              打开数据目录
            </n-button>
            <n-button size="small" @click="showDictDetail = true">
              <template #icon>
                <n-icon :component="BookOutline" :size="14" />
              </template>
              离线词典
            </n-button>
          </div>

          <div class="path-label">语境内容默认导入位置</div>
          <div class="path-box" :title="settings.contextImportDir || '文档 / 赶词工导入'">
            {{ settings.contextImportDir || '默认：文档 / 赶词工导入' }}
          </div>
          <div class="data-actions">
            <n-button size="small" @click="pickImportDir">
              <template #icon>
                <n-icon :component="FolderOpenOutline" :size="14" />
              </template>
              选择文件夹
            </n-button>
            <n-button
              v-if="settings.contextImportDir"
              size="small"
              quaternary
              @click="store.save({ contextImportDir: '' })"
            >
              恢复默认
            </n-button>
          </div>
        </section>

        <!-- ── 关于：软件更新 ───────────────────────────────── -->
        <section
          v-show="active === 'about'"
          id="panel-about-update"
          class="panel"
          role="tabpanel"
          aria-labelledby="tab-about"
          aria-label="软件更新"
          tabindex="0"
        >
          <header class="panel-head">
            <span class="panel-ico"><n-icon :component="CloudDownloadOutline" :size="16" /></span>
            <div>
              <h2 class="panel-title">软件更新</h2>
              <p class="panel-desc">版本号从 GitHub Releases 读，下载走发布页，不在后台偷偷替换文件。</p>
            </div>
            <span class="panel-chip">v{{ currentVersion }}</span>
          </header>

          <div class="ver-card" :class="`is-${updateState}`">
            <div class="ver-main">
              <div class="ver-line">
                <span class="ver-name">赶词工</span>
                <span class="ver-num">v{{ currentVersion }}</span>
              </div>
              <div class="ver-state">
                <template v-if="updateState === 'idle'">
                  <n-icon :component="InformationCircleOutline" :size="13" />
                  还没检查，点右下角按钮问一下 GitHub
                </template>
                <template v-else-if="updateState === 'newer'">
                  <n-icon :component="SparklesOutline" :size="13" />
                  有新版本 v{{ updateInfo?.latestVersion?.replace(/^v/i, '') }} 可用
                </template>
                <template v-else-if="updateState === 'latest'">
                  <n-icon :component="CheckmarkCircleOutline" :size="13" />
                  已是最新版本
                </template>
                <template v-else-if="updateState === 'failed'">
                  <n-icon :component="WarningOutline" :size="13" />
                  这次没查成功，可以再试一次
                </template>
                <template v-else>
                  <n-icon :component="InformationCircleOutline" :size="13" />
                  仓库还没发布过 Release，暂时没有可对比的版本
                </template>
              </div>
            </div>
            <div class="ver-actions">
              <n-button size="small" :loading="checking" @click="checkUpdate">
                <template #icon>
                  <n-icon :component="RefreshOutline" :size="14" />
                </template>
                检查更新
              </n-button>
              <n-button
                v-if="updateState === 'newer'"
                size="small"
                type="primary"
                @click="openReleasePage(updateInfo?.releaseUrl)"
              >
                <template #icon>
                  <n-icon :component="OpenOutline" :size="14" />
                </template>
                去下载
              </n-button>
            </div>
          </div>

          <p v-if="updateError" class="update-error">
            <n-icon :component="WarningOutline" :size="13" />
            {{ updateError }}
          </p>

          <div v-if="updateState === 'newer' && updateInfo?.notes" class="release-notes">
            <div class="release-notes-head">
              这次更新了什么
              <span v-if="updateInfo.releaseName" class="release-notes-name">{{ updateInfo.releaseName }}</span>
            </div>
            <pre class="release-notes-body">{{ updateInfo.notes }}</pre>
          </div>

          <div class="switch-row">
            <div class="switch-text">
              <div class="switch-title">开启自动检查更新</div>
              <div class="switch-desc">启动时静默查一次，有新版本在设置页标出来；不下载、不打扰</div>
            </div>
            <n-switch
              :value="settings.updateAutoCheck"
              size="small"
              @update:value="(v: boolean) => store.save({ updateAutoCheck: v })"
            />
          </div>

          <div class="meta-row">
            <span>上次检查</span>
            <span class="meta-val">{{ lastCheckedLabel }}</span>
          </div>
          <div class="meta-row">
            <span>更新源</span>
            <button type="button" class="meta-link" @click="openReleasePage(RELEASES_URL)">
              github.com/RayJenson/gancigong
              <n-icon :component="LinkOutline" :size="12" />
            </button>
          </div>
          <p class="net-hint">
            <n-icon :component="WarningOutline" :size="12" />
            会自动跟随系统代理（Clash / v2ray 打开「系统代理」就够了，不用手动填）。如果仍然连不上，多半是代理只接管了浏览器——把代理切成 TUN 模式再试。
          </p>
        </section>

        <!-- ── 模型配置 ───────────────────────────────────── -->
        <section
          v-show="active === 'models'"
          id="panel-models"
          class="panel"
          role="tabpanel"
          aria-labelledby="tab-models"
          aria-label="模型配置"
          tabindex="0"
        >
          <header class="panel-head">
            <span class="panel-ico"><n-icon :component="HardwareChipOutline" :size="16" /></span>
            <div>
              <h2 class="panel-title">模型配置</h2>
              <p class="panel-desc">填一家的 API Key，拉取它提供的模型，勾选要用的。</p>
            </div>
            <span class="panel-chip">{{ models.length }} 个已选模型</span>
          </header>

          <ModelSettingsPanel @changed="loadModels" />
        </section>

        <!-- ── 关于：项目信息 ───────────────────────────────── -->
        <section
          v-show="active === 'about'"
          id="panel-about-project"
          class="panel"
          role="tabpanel"
          aria-labelledby="tab-about"
          aria-label="项目信息"
          tabindex="0"
        >
          <header class="panel-head">
            <span class="panel-ico"><n-icon :component="CubeOutline" :size="16" /></span>
            <div>
              <h2 class="panel-title">项目信息</h2>
              <p class="panel-desc">开源、本地优先，词库和记录都在你自己机器上。</p>
            </div>
            <span class="panel-chip">MIT</span>
          </header>

          <div class="about-hero">
            <div class="about-mark"><n-icon :component="RocketOutline" :size="22" /></div>
            <div class="about-hero-text">
              <div class="about-name">赶词工</div>
              <div class="about-tag">主动触发型单词复习工具 —— 到点弹窗，逼你抬头看一眼</div>
            </div>
          </div>

          <div class="info-grid">
            <div class="info-item">
              <span class="info-key">当前版本</span>
              <span class="info-val">v{{ currentVersion }}</span>
            </div>
            <div class="info-item">
              <span class="info-key">技术栈</span>
              <span class="info-val">Tauri 2 · Vue 3 · SQLite</span>
            </div>
            <div class="info-item">
              <span class="info-key">数据存储</span>
              <span class="info-val">纯本地，不上传云端</span>
            </div>
            <div class="info-item">
              <span class="info-key">离线词库</span>
              <span class="info-val">{{ dictKb }} · ECDICT</span>
            </div>
          </div>

          <div class="repo-box">
            <n-icon :component="LogoGithub" :size="16" />
            <div class="repo-text">
              <div class="repo-url">github.com/RayJenson/gancigong</div>
              <div class="repo-sub">源码、更新日志、问题反馈都在这里</div>
            </div>
            <n-button size="small" @click="openReleasePage(REPO_URL)">
              <template #icon>
                <n-icon :component="OpenOutline" :size="14" />
              </template>
              查看源码
            </n-button>
          </div>

          <p class="about-foot">
            <n-icon :component="ShieldCheckmarkOutline" :size="12" />
            发音按你选的引擎联网合成，且只发送当前单词；除此之外不产生任何网络请求。
          </p>
        </section>
      </div>
    </div>

    <n-modal
      v-model:show="showDictDetail"
      preset="card"
      title="离线词典"
      style="width: 480px; max-width: calc(100vw - 40px)"
    >
      <div class="dict-body">
        <div class="dict-stats">
          <div class="dict-stat">
            <span>词条</span>
            <b>{{ (store.dictionary?.count ?? 0).toLocaleString() }}</b>
          </div>
          <div class="dict-stat">
            <span>体积</span>
            <b>{{ dictKb }}</b>
          </div>
        </div>
        <div class="dict-meta">
          来源：{{ store.dictionary?.source || 'ECDICT（MIT）精简考试词库' }} · 生成于
          {{ store.dictionary?.generatedAt || '—' }}
        </div>
        <div class="dict-search">
          <n-input v-model:value="testTerm" size="small" placeholder="查一个词" @keyup.enter="testDictionary" />
          <n-button size="small" type="primary" @click="testDictionary">查询</n-button>
        </div>
        <div v-if="testSearched" class="dict-result">
          <template v-if="testHit">
            <div class="dict-word">{{ testTerm }}</div>
            <div v-if="testHit.phonetic" class="dict-phonetic">/{{ testHit.phonetic }}/</div>
            <div class="dict-meaning">{{ testHit.meaning }}</div>
            <div v-if="testHit.matchedVia" class="dict-via">按词形「{{ testHit.matchedVia }}」还原到原形</div>
          </template>
          <div v-else class="dict-miss">词典里没有这个词——导入时它会标成「待补充释义」。</div>
        </div>
      </div>
    </n-modal>

    <BallImageCropDialog v-model:show="ballCropOpen" :src="ballCropSrc" @confirm="saveBallImage" />
  </div>
</template>

<style scoped>
.settings {
  margin: 0 auto;
  max-width: 1120px;
  padding: 26px 30px 34px;
}

.page-head {
  display: flex;
  align-items: flex-end;
  justify-content: space-between;
  gap: 20px;
  margin-bottom: 16px;
}

.page-title {
  margin: 0;
  font-size: 24px;
  font-weight: 700;
  line-height: 1.2;
  letter-spacing: -0.01em;
  color: var(--color-ink);
}

.page-sub {
  margin: 4px 0 0;
  font-size: 12px;
  color: var(--color-muted);
}

.autosave {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  border: 1px solid var(--color-line);
  border-radius: 999px;
  background: var(--color-surface);
  padding: 6px 12px;
  font-size: 10.5px;
  color: var(--color-muted);
  white-space: nowrap;
}

.autosave .dot {
  height: 6px;
  width: 6px;
  border-radius: 50%;
  background: #3e9c74;
  box-shadow: 0 0 0 3px rgb(62 156 116 / 0.14);
}

/* ── 选项卡外壳：左栏分类导航，右栏内容 ───────────────────────── */
.shell {
  display: grid;
  grid-template-columns: 214px minmax(0, 1fr);
  gap: 16px;
  align-items: start;
  margin-top: 18px;
}

.tabs {
  position: sticky;
  top: 18px;
  display: flex;
  flex-direction: column;
  gap: 3px;
  border: 1px solid var(--color-line);
  border-radius: var(--radius-card);
  background: var(--color-surface);
  padding: 10px;
  box-shadow: 0 1px 2px rgb(39 54 105 / 0.04);
}

.tab {
  display: flex;
  align-items: center;
  gap: 10px;
  border: 0;
  border-radius: 11px;
  background: transparent;
  padding: 8px 10px;
  font: inherit;
  text-align: left;
  cursor: pointer;
  transition:
    background-color var(--t-fast) var(--ease),
    color var(--t-fast) var(--ease);
}

.tab:hover {
  background: var(--color-soft);
}

.tab-ico {
  display: grid;
  height: 28px;
  width: 28px;
  flex: none;
  place-items: center;
  border: 1px solid var(--color-line);
  border-radius: 9px;
  background: var(--color-surface-2);
  color: var(--color-muted-ink);
  transition:
    border-color var(--t-fast) var(--ease),
    color var(--t-fast) var(--ease),
    background-color var(--t-fast) var(--ease);
}

.tab-text {
  display: flex;
  min-width: 0;
  flex-direction: column;
  gap: 1px;
}

.tab-label {
  font-size: 12.5px;
  font-weight: 500;
  color: var(--color-ink-2);
}

.tab-value {
  overflow: hidden;
  font-size: 10.5px;
  color: var(--color-muted);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.tab.is-active {
  background: var(--color-primary-soft);
}

.tab.is-active .tab-ico {
  border-color: color-mix(in srgb, var(--color-brand) 26%, transparent);
  background: color-mix(in srgb, var(--color-brand) 10%, var(--color-raised));
  color: var(--color-brand);
}

.tab.is-active .tab-label {
  font-weight: 600;
  color: var(--color-primary);
}

.tab.is-active .tab-value {
  color: color-mix(in srgb, var(--color-brand) 62%, var(--color-muted));
}

.tab-body {
  display: flex;
  min-width: 0;
  flex-direction: column;
  gap: 14px;
}

.panel {
  border: 1px solid var(--color-line);
  border-radius: var(--radius-card);
  background: var(--color-surface);
  padding: 20px 22px 22px;
  box-shadow: 0 1px 2px rgb(39 54 105 / 0.04);
}

.panel-head {
  display: flex;
  align-items: flex-start;
  gap: 11px;
  margin-bottom: 14px;
}

/* 中间那块不给 min-width: 0 的话，长描述会把右上角的 chip 顶到下一行独占一行 */
.panel-head > div {
  min-width: 0;
  flex: 1;
}

.panel-ico {
  display: grid;
  height: 32px;
  width: 32px;
  flex: none;
  place-items: center;
  border: 1px solid color-mix(in srgb, var(--color-brand) 12%, transparent);
  border-radius: 9px;
  background: color-mix(in srgb, var(--color-brand) 8%, var(--color-raised));
  color: var(--color-brand);
}

.panel-title {
  margin: 0;
  font-size: 14.5px;
  font-weight: 600;
  line-height: 1.3;
  color: var(--color-ink);
}

.panel-desc {
  margin: 2px 0 0;
  font-size: 11.5px;
  line-height: 1.5;
  color: var(--color-muted);
}

/* 原来右上角那个装饰性 01/02 编号，换成会随设置变化的当前值 */
.panel-chip {
  margin-left: auto;
  flex: none;
  border: 1px solid var(--color-line);
  border-radius: 999px;
  background: color-mix(in srgb, var(--color-canvas) 60%, var(--color-raised));
  padding: 3px 9px;
  font-size: 10px;
  color: var(--color-muted);
  white-space: nowrap;
  font-variant-numeric: tabular-nums;
}

.model-list {
  display: flex;
  flex-direction: column;
  gap: 6px;
  margin-top: 10px;
}

.model-row {
  display: flex;
  align-items: center;
  gap: 6px;
  border: 1px solid var(--line);
  border-radius: 10px;
  padding: 7px 10px;
}

.model-main {
  display: flex;
  min-width: 0;
  flex: 1;
  flex-direction: column;
  gap: 2px;
}

.model-label {
  overflow: hidden;
  font-size: 12px;
  font-weight: 600;
  color: var(--ink);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.model-meta {
  overflow: hidden;
  font-size: 10.5px;
  color: var(--muted-2);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.model-form {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.preset-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px;
}

.preset-label {
  font-size: 11px;
  color: var(--muted);
}

.preset-chip {
  border: 1px solid var(--line);
  border-radius: 999px;
  padding: 2px 10px;
  background: var(--surface);
  font: inherit;
  font-size: 11px;
  color: var(--muted-ink);
  cursor: pointer;
}

.preset-chip:hover {
  border-color: var(--primary-line);
  color: var(--primary);
}

.modal-foot {
  display: flex;
  justify-content: flex-end;
  gap: 10px;
}

.translate-form {
  display: flex;
  flex-wrap: wrap;
  gap: 10px;
  align-items: flex-end;
}

.translate-field {
  display: flex;
  min-width: 180px;
  flex: 1 1 180px;
  flex-direction: column;
  gap: 4px;
  font-size: 11.5px;
  color: var(--muted-ink);
}

.panel-foot {
  margin: 10px 0 0;
  font-size: 10.5px;
  color: var(--color-muted);
}

/* 复习时段 */
.window-list {
  display: flex;
  flex-direction: column;
}

.window-row {
  display: flex;
  align-items: center;
  gap: 10px;
  border-bottom: 1px dashed var(--color-line);
  padding: 8px 0;
}

.window-index {
  display: grid;
  height: 24px;
  width: 24px;
  flex: none;
  place-items: center;
  border: 1px solid var(--color-line);
  border-radius: 7px;
  background: color-mix(in srgb, var(--color-canvas) 55%, var(--color-raised));
  font-family: var(--font-term);
  font-size: 10.5px;
  color: var(--color-muted);
  font-variant-numeric: tabular-nums;
}

.window-times {
  display: flex;
  align-items: center;
  gap: 7px;
}

.time-input {
  width: 84px;
}

.time-input :deep(.n-input__input-el) {
  text-align: center;
  font-variant-numeric: tabular-nums;
  letter-spacing: 0.03em;
}

.window-dash {
  font-size: 12px;
  color: var(--color-muted);
}

.window-duration {
  margin-left: auto;
  font-size: 10.5px;
  color: var(--color-muted);
  white-space: nowrap;
}

.window-del {
  flex: none;
  --n-text-color: var(--color-muted);
}

.window-del:hover {
  --n-text-color: var(--color-danger);
}

.add-window {
  display: flex;
  width: 100%;
  align-items: center;
  justify-content: center;
  gap: 6px;
  margin-top: 10px;
  border: 1px dashed color-mix(in srgb, var(--color-brand) 26%, var(--color-line));
  border-radius: 9px;
  background: color-mix(in srgb, var(--color-brand) 3%, transparent);
  padding: 8px;
  font: inherit;
  font-size: 12px;
  font-weight: 500;
  color: var(--color-brand);
  cursor: pointer;
  transition: background-color 140ms ease, border-color 140ms ease;
}

.add-window:hover {
  border-color: color-mix(in srgb, var(--color-brand) 45%, var(--color-line));
  background: color-mix(in srgb, var(--color-brand) 7%, transparent);
}

.window-error {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-top: 8px;
  font-size: 11.5px;
  color: var(--color-danger);
}

.field-grid {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  /* 面板变成单栏后宽度翻倍，输入框别跟着拉成一根面条 */
  max-width: 760px;
  gap: 12px;
  margin-top: 14px;
  padding-top: 14px;
  border-top: 1px solid var(--color-line);
}

.field-grid.two {
  grid-template-columns: repeat(2, minmax(0, 1fr));
  max-width: 540px;
  margin-top: 12px;
  padding-top: 0;
  border-top: 0;
}

.field {
  min-width: 0;
}

.field-head {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 6px;
  margin-bottom: 6px;
}

.field-label {
  font-size: 11.5px;
  font-weight: 500;
  color: var(--color-ink);
}

.field-range {
  font-size: 10px;
  color: color-mix(in srgb, var(--color-muted) 80%, transparent);
  font-variant-numeric: tabular-nums;
}

.num-input {
  width: 100%;
}

.unit {
  padding-right: 4px;
  font-size: 11px;
  color: var(--color-muted);
}

/* 复习形态 */
.choice-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 10px;
}

.choice-card {
  display: flex;
  flex-direction: column;
  gap: 7px;
  border: 1px solid var(--color-line);
  border-radius: 11px;
  background: color-mix(in srgb, var(--color-canvas) 30%, var(--color-raised));
  padding: 12px;
  font: inherit;
  text-align: left;
  cursor: pointer;
  transition: border-color 140ms ease, background-color 140ms ease, box-shadow 140ms ease;
}

.choice-card:hover {
  border-color: color-mix(in srgb, var(--color-brand) 30%, var(--color-line));
}

.choice-card.is-active {
  border-color: color-mix(in srgb, var(--color-brand) 55%, var(--color-raised));
  background: color-mix(in srgb, var(--color-brand) 5%, var(--color-raised));
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--color-brand) 7%, transparent);
}

.choice-top {
  display: flex;
  align-items: center;
  gap: 8px;
}

.choice-ico {
  display: grid;
  height: 26px;
  width: 26px;
  flex: none;
  place-items: center;
  border: 1px solid var(--color-line);
  border-radius: 8px;
  background: var(--color-surface);
  color: var(--color-ink);
}

.choice-card.is-active .choice-ico {
  border-color: color-mix(in srgb, var(--color-brand) 18%, var(--color-line));
  color: var(--color-brand);
}

.choice-name {
  font-size: 13px;
  font-weight: 600;
  color: var(--color-ink);
}

.choice-mark {
  display: grid;
  height: 14px;
  width: 14px;
  margin-left: auto;
  place-items: center;
  border: 1.5px solid color-mix(in srgb, var(--color-muted) 45%, transparent);
  border-radius: 50%;
}

.choice-card.is-active .choice-mark {
  border-color: var(--color-brand);
}

.choice-card.is-active .choice-mark::after {
  content: '';
  height: 6px;
  width: 6px;
  border-radius: 50%;
  background: var(--color-brand);
}

.choice-desc {
  font-size: 11.5px;
  line-height: 1.6;
  color: var(--color-muted);
}

.sub-block {
  margin-top: 16px;
  padding-top: 14px;
  border-top: 1px solid var(--color-line);
}

.sub-title {
  margin-bottom: 7px;
  font-size: 11.5px;
  font-weight: 500;
  color: var(--color-ink);
}

.practice-select {
  max-width: 340px;
}

/* 出题方式 / 背词顺序：下拉框原本就窄，单栏面板里单独收一下 */
.sub-block .n-select {
  max-width: 340px;
}

/* 发音引擎三选一：面板变宽后卡片跟着拉长，两条提示文字会显得很散 */
.engine-grid {
  max-width: 620px;
}

.hint {
  display: flex;
  gap: 7px;
  margin-top: 9px;
  border-radius: 9px;
  background: color-mix(in srgb, var(--color-canvas) 55%, var(--color-raised));
  padding: 8px 10px;
  font-size: 11.5px;
  line-height: 1.6;
  color: var(--color-muted);
}

.hint-ico {
  flex: none;
  margin-top: 2px;
  color: color-mix(in srgb, var(--color-brand) 65%, var(--color-muted));
}

.lock-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.lock-row {
  display: flex;
  align-items: flex-start;
  gap: 10px;
  border: 1px solid var(--color-line);
  border-radius: 10px;
  background: transparent;
  padding: 10px 12px;
  font: inherit;
  text-align: left;
  cursor: pointer;
  transition: border-color 140ms ease, background-color 140ms ease;
}

.lock-row:hover {
  background: color-mix(in srgb, var(--color-canvas) 40%, var(--color-raised));
}

.lock-row.is-active {
  border-color: color-mix(in srgb, var(--color-brand) 45%, var(--color-raised));
  background: color-mix(in srgb, var(--color-brand) 4%, var(--color-raised));
}

.lock-dot {
  display: grid;
  height: 14px;
  width: 14px;
  flex: none;
  margin-top: 2px;
  place-items: center;
  border: 1.5px solid color-mix(in srgb, var(--color-muted) 45%, transparent);
  border-radius: 50%;
}

.lock-row.is-active .lock-dot {
  border-color: var(--color-brand);
}

.lock-row.is-active .lock-dot::after {
  content: '';
  height: 6px;
  width: 6px;
  border-radius: 50%;
  background: var(--color-brand);
}

.lock-body {
  min-width: 0;
}

.lock-name {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 12.5px;
  font-weight: 600;
  color: var(--color-ink);
}

.lock-tag {
  border-radius: 4px;
  background: color-mix(in srgb, var(--color-accent) 12%, var(--color-raised));
  padding: 1px 5px;
  font-size: 9.5px;
  font-weight: 600;
  letter-spacing: 0.06em;
  color: #8a5a1c;
}

.lock-desc {
  display: block;
  margin-top: 2px;
  font-size: 11px;
  line-height: 1.55;
  color: var(--color-muted);
}

.switch-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 14px;
  padding: 10px 0;
  border-bottom: 1px dashed var(--color-line);
}

.switch-row:last-of-type {
  border-bottom: 0;
}

.switch-title {
  font-size: 12.5px;
  font-weight: 500;
  color: var(--color-ink);
}

.switch-desc {
  margin-top: 2px;
  font-size: 11px;
  line-height: 1.5;
  color: var(--color-muted);
}

.voice-picker {
  display: flex;
  align-items: center;
  gap: 4px;
  flex-shrink: 0;
}

/* 发音引擎三选一：卡片轻一点，别抢了上面「复习形态」的视觉权重 */
.engine-grid {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 8px;
}

.engine-card {
  display: flex;
  flex-direction: column;
  gap: 4px;
  border: 1px solid var(--color-line);
  border-radius: 9px;
  background: color-mix(in srgb, var(--color-canvas) 26%, var(--color-raised));
  padding: 9px 10px;
  font: inherit;
  text-align: left;
  cursor: pointer;
  transition: border-color 140ms ease, background-color 140ms ease, box-shadow 140ms ease;
}

.engine-card:hover {
  border-color: color-mix(in srgb, var(--color-brand) 32%, var(--color-line));
}

.engine-card.is-active {
  border-color: color-mix(in srgb, var(--color-brand) 55%, var(--color-raised));
  background: color-mix(in srgb, var(--color-brand) 5%, var(--color-raised));
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--color-brand) 8%, transparent);
}

.engine-name {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 12px;
  font-weight: 600;
  color: var(--color-ink);
}

.engine-mark {
  display: grid;
  height: 12px;
  width: 12px;
  margin-left: auto;
  flex: none;
  place-items: center;
  border: 1.5px solid color-mix(in srgb, var(--color-muted) 45%, transparent);
  border-radius: 50%;
}

.engine-card.is-active .engine-mark {
  border-color: var(--color-brand);
  background: var(--color-brand);
}

.engine-card.is-active .engine-mark::after {
  content: '';
  height: 4px;
  width: 4px;
  border-radius: 50%;
  background: var(--color-on-brand);
}

/* 面板是两列网格，右侧控件固定宽度时左侧文字要能自己收缩 */
.switch-row .switch-text {
  min-width: 0;
}

.voice-select {
  width: 190px;
}

.proxy-input {
  /* 190px 时占位符「留空自动跟随系统代理」会被截在括号上，给到 210px 能完整显示 */
  width: 210px;
  flex-shrink: 0;
}

/* 窄屏下说明文字会被这 210px 压成一条竖列（实测折成 7 行），改成上下堆叠 */
@media (max-width: 720px) {
  .proxy-row {
    flex-direction: column;
    align-items: stretch;
    gap: 8px;
  }

  .proxy-row .proxy-input {
    width: auto;
  }
}

.warn {
  display: flex;
  gap: 7px;
  margin-top: 12px;
  border: 1px solid color-mix(in srgb, var(--color-danger) 30%, var(--color-raised));
  border-radius: 9px;
  background: color-mix(in srgb, var(--color-danger) 5%, var(--color-raised));
  padding: 9px 11px;
  font-size: 11px;
  line-height: 1.6;
  color: var(--color-danger);
}

.warn-ico {
  flex: none;
  margin-top: 2px;
}

.reveal {
  animation: rise 180ms ease;
}

@keyframes rise {
  from {
    opacity: 0;
    transform: translateY(4px);
  }
  to {
    opacity: 1;
    transform: none;
  }
}

/* 延后策略 */
.delay-meter {
  display: flex;
  align-items: flex-end;
  justify-content: space-between;
  gap: 10px;
}

.delay-num {
  font-family: var(--font-term);
  font-size: 26px;
  font-weight: 600;
  line-height: 1;
  color: var(--color-ink);
  font-variant-numeric: tabular-nums;
}

.delay-num em {
  margin-left: 3px;
  font-family: var(--font-sans);
  font-size: 11px;
  font-style: normal;
  font-weight: 400;
  color: var(--color-muted);
}

.delay-caption {
  margin-top: 5px;
  font-size: 10.5px;
  color: var(--color-muted);
}

.delay-pips {
  display: flex;
  flex-wrap: wrap;
  gap: 3px;
  margin-top: 9px;
}

.delay-pips i {
  height: 4px;
  width: 11px;
  border-radius: 2px;
  background: var(--color-line);
}

.delay-pips i.on {
  background: var(--color-brand);
}

/* 快捷键 */
.shortcut-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  margin-top: 12px;
  padding-top: 12px;
  border-top: 1px solid var(--color-line);
}

.shortcut-label {
  margin-bottom: 6px;
  font-size: 11px;
  color: var(--color-muted);
}

.keys {
  display: flex;
  align-items: center;
  gap: 4px;
}

.kbd {
  display: inline-grid;
  min-width: 22px;
  height: 22px;
  place-items: center;
  border: 1px solid var(--color-line);
  border-bottom-width: 2px;
  border-radius: 5px;
  background: linear-gradient(180deg, var(--color-surface), var(--color-surface-2));
  padding: 0 6px;
  font-family: var(--font-sans);
  font-size: 10.5px;
  font-weight: 600;
  color: var(--color-ink);
}

.kbd-sep {
  font-size: 10px;
  color: var(--color-muted);
}

.pill {
  display: inline-flex;
  flex: none;
  align-items: center;
  gap: 5px;
  border-radius: 999px;
  padding: 3px 8px;
  font-size: 10px;
  font-weight: 600;
  white-space: nowrap;
}

.pill.ok {
  background: color-mix(in srgb, var(--color-brand) 9%, var(--color-raised));
  color: var(--color-brand);
}

.pill.bad {
  background: color-mix(in srgb, var(--color-danger) 9%, var(--color-raised));
  color: var(--color-danger);
}

.pill .dot {
  height: 5px;
  width: 5px;
  border-radius: 50%;
  background: currentColor;
}

/* 数据与隐私 */
.privacy-note {
  display: flex;
  align-items: center;
  gap: 7px;
  font-size: 11px;
  color: var(--color-muted);
}

.path-label {
  margin-top: 14px;
  font-size: 10.5px;
  letter-spacing: 0.04em;
  color: var(--color-muted);
}

.path-box {
  margin-top: 6px;
  overflow: hidden;
  border: 1px solid var(--color-line);
  border-radius: 9px;
  background: color-mix(in srgb, var(--color-canvas) 55%, var(--color-raised));
  padding: 9px 11px;
  font-family: ui-monospace, 'Cascadia Mono', Consolas, monospace;
  font-size: 10.5px;
  line-height: 1.5;
  color: color-mix(in srgb, var(--color-ink) 80%, transparent);
  text-overflow: ellipsis;
  white-space: nowrap;
  user-select: text;
}

.data-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  margin-top: 11px;
}

/* 主题皮肤 */
.theme-grid {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 8px;
}

.theme-card {
  position: relative;
  display: flex;
  flex-direction: column;
  gap: 8px;
  border: 1px solid var(--color-line);
  border-radius: 11px;
  background: color-mix(in srgb, var(--color-canvas) 26%, var(--color-raised));
  padding: 8px;
  font: inherit;
  text-align: left;
  cursor: pointer;
  transition: border-color 140ms ease, box-shadow 140ms ease;
}

.theme-card:hover {
  border-color: color-mix(in srgb, var(--color-brand) 32%, var(--color-line));
}

.theme-card.is-active {
  border-color: color-mix(in srgb, var(--color-brand) 55%, var(--color-raised));
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--color-brand) 8%, transparent);
}

.theme-preview {
  display: flex;
  /* 预览图从 52 拉到 76：卡片原来矮得像缩略图，看不出亮暗差别 */
  height: 76px;
  overflow: hidden;
  border: 1px solid rgb(0 0 0 / 0.08);
  border-radius: 7px;
  background: #f4f1e9;
}

.tp-rail {
  width: 22%;
  background: #fffdf8;
  border-right: 1px solid #e4dfd3;
}

.tp-body {
  display: flex;
  flex: 1;
  flex-direction: column;
  gap: 6px;
  padding: 9px;
}

.tp-bar {
  height: 6px;
  width: 52%;
  border-radius: 3px;
  background: #d8d0c0;
}

.tp-card {
  flex: 1;
  border: 1px solid #e4dfd3;
  border-radius: 5px;
  background: #fffdf8;
}

.tp-card.short {
  flex: 0 0 12px;
  width: 64%;
}

.theme-preview.is-dark {
  border-color: color-mix(in srgb, var(--color-brand-fill) 22%, #262b28);
  background: color-mix(in srgb, var(--color-brand-fill) 6%, #0b0e0d);
}

.theme-preview.is-dark .tp-rail {
  border-color: color-mix(in srgb, var(--color-brand-fill) 22%, #262b28);
  background: color-mix(in srgb, var(--color-brand-fill) 13%, #121716);
}

.theme-preview.is-dark .tp-bar {
  background: color-mix(in srgb, var(--color-brand-fill) 16%, #3c4440);
}

.theme-preview.is-dark .tp-card {
  border-color: color-mix(in srgb, var(--color-brand-fill) 22%, #262b28);
  background: color-mix(in srgb, var(--color-brand-fill) 13%, #121716);
}

.theme-preview.is-system {
  background: linear-gradient(
    90deg,
    #f4f1e9 50%,
    color-mix(in srgb, var(--color-brand-fill) 6%, #0b0e0d) 50%
  );
}

.theme-preview.is-system .tp-rail {
  border-color: #e4dfd3;
  background: linear-gradient(
    90deg,
    #fffdf8 50%,
    color-mix(in srgb, var(--color-brand-fill) 13%, #121716) 50%
  );
}

.theme-preview.is-system .tp-bar {
  background: linear-gradient(
    90deg,
    #d8d0c0 50%,
    color-mix(in srgb, var(--color-brand-fill) 16%, #3c4440) 50%
  );
}

.theme-preview.is-system .tp-card {
  border-color: #e4dfd3;
  background: linear-gradient(
    90deg,
    #fffdf8 50%,
    color-mix(in srgb, var(--color-brand-fill) 13%, #121716) 50%
  );
}

.theme-name {
  display: flex;
  align-items: center;
  gap: 4px;
  padding: 1px 2px 2px;
  font-size: 11.5px;
  font-weight: 500;
  color: var(--color-ink);
}

.theme-mark {
  display: grid;
  height: 12px;
  width: 12px;
  margin-left: auto;
  place-items: center;
  border: 1.5px solid color-mix(in srgb, var(--color-muted) 45%, transparent);
  border-radius: 50%;
}

.theme-card.is-active .theme-mark {
  border-color: var(--color-brand);
  background: var(--color-brand);
}

.theme-card.is-active .theme-mark::after {
  content: '';
  height: 4px;
  width: 4px;
  border-radius: 50%;
  background: var(--color-on-brand);
}

/* 主题色色板 */
.accent-grid {
  display: grid;
  /* 7 个色板排 4 列正好一行半，最后一行留 3 格而不是孤零零 1 格 */
  grid-template-columns: repeat(4, minmax(0, 1fr));
  max-width: 660px;
  gap: 8px;
}

.accent-card {
  display: flex;
  align-items: center;
  gap: 8px;
  border: 1px solid var(--color-line);
  border-radius: 10px;
  background: color-mix(in srgb, var(--color-canvas) 26%, var(--color-raised));
  padding: 8px 10px;
  font: inherit;
  text-align: left;
  cursor: pointer;
  transition: border-color 140ms ease, box-shadow 140ms ease, background-color 140ms ease;
}

.accent-card:hover {
  border-color: color-mix(in srgb, var(--color-brand) 32%, var(--color-line));
}

.accent-card.is-active {
  border-color: color-mix(in srgb, var(--color-brand) 55%, var(--color-raised));
  background: color-mix(in srgb, var(--color-brand) 5%, var(--color-raised));
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--color-brand) 8%, transparent);
}

.accent-dot {
  height: 16px;
  width: 16px;
  flex: none;
  border-radius: 50%;
  box-shadow: inset 0 0 0 1px rgb(0 0 0 / 0.1);
}

.accent-name {
  font-size: 11.5px;
  font-weight: 500;
  color: var(--color-ink);
}

.accent-card.is-active .theme-mark {
  border-color: var(--color-brand);
  background: var(--color-brand);
}

.accent-card.is-active .theme-mark::after {
  content: '';
  height: 4px;
  width: 4px;
  border-radius: 50%;
  background: var(--color-on-brand);
}

.skin-upload {
  display: flex;
  width: 100%;
  flex-direction: column;
  align-items: center;
  gap: 3px;
  border: 1px dashed color-mix(in srgb, var(--color-brand) 30%, var(--color-line));
  border-radius: 10px;
  background: color-mix(in srgb, var(--color-brand) 3%, transparent);
  padding: 14px 12px;
  font: inherit;
  color: var(--color-brand);
  cursor: pointer;
  transition: background-color 140ms ease, border-color 140ms ease;
}

.skin-upload:hover:not(:disabled) {
  border-color: color-mix(in srgb, var(--color-brand) 45%, var(--color-line));
  background: color-mix(in srgb, var(--color-brand) 7%, transparent);
}

.skin-upload:disabled {
  cursor: progress;
  opacity: 0.7;
}

.skin-upload-title {
  font-size: 12.5px;
  font-weight: 600;
}

.skin-upload-sub {
  font-size: 10.5px;
  color: var(--color-muted);
}

.skin-current {
  display: flex;
  align-items: center;
  gap: 10px;
  border: 1px solid var(--color-line);
  border-radius: 10px;
  background: color-mix(in srgb, var(--color-canvas) 30%, var(--color-raised));
  padding: 8px 10px;
}

.skin-thumb {
  height: 42px;
  width: 58px;
  flex: none;
  border: 1px solid var(--color-line);
  border-radius: 7px;
  background-position: center;
  background-size: cover;
}

.skin-meta {
  display: flex;
  min-width: 0;
  flex: 1;
  flex-direction: column;
  gap: 1px;
}

.skin-title {
  font-size: 12px;
  font-weight: 500;
  color: var(--color-ink);
}

.skin-sub {
  font-size: 10.5px;
  color: var(--color-muted);
}

/* 强度调节整块：用浅底把「滑杆 + 刻度 + 提示」圈成一个整体，别和上传框混在一起 */
.scrim-box {
  margin-top: 14px;
  border: 1px solid var(--color-line);
  border-radius: 11px;
  background: color-mix(in srgb, var(--color-canvas) 40%, var(--color-raised));
  padding: 11px 13px 12px;
}

.scrim-row {
  display: flex;
  align-items: center;
  gap: 12px;
}

/* 没背景图时滑杆禁用，整块一起降透明度，避免看起来像坏掉了 */
.scrim-box.is-locked .scrim-label,
.scrim-box.is-locked .scrim-value {
  color: var(--color-muted-2);
}

/* 禁用时轨道不该还带品牌色，否则像「已开启但拉不动」 */
.scrim-box.is-locked :deep(.n-slider-rail__fill) {
  background-color: var(--color-line-strong);
}

.scrim-box.is-locked :deep(.n-slider-handle) {
  border-color: var(--color-line-strong);
}

.scrim-label {
  flex: none;
  font-size: 11.5px;
  color: var(--color-ink);
}

/* 刻度提示：让人知道往哪边拖是「更清楚」。
   左侧缩进 = 标签宽度 + gap，右侧缩进 = 数值列宽 + gap，和轨道两端对齐 */
.scrim-scale {
  display: flex;
  justify-content: space-between;
  margin: 4px 54px 0 84px;
  font-size: 10px;
  color: var(--color-muted-2);
}

.scrim-hint {
  display: flex;
  align-items: center;
  gap: 5px;
  margin: 8px 0 0;
  font-size: 10.5px;
  color: var(--color-muted);
}

.scrim-slider {
  flex: 1;
  min-width: 0;
}

.scrim-value {
  width: 42px;
  flex: none;
  text-align: right;
  font-size: 11.5px;
  color: var(--color-muted);
  font-variant-numeric: tabular-nums;
}

/* 离线词典弹窗 */
.dict-body {
  font-size: 13px;
  line-height: 1.7;
}

.dict-stats {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 8px;
}

.dict-stat {
  border: 1px solid var(--color-line);
  border-radius: 10px;
  background: color-mix(in srgb, var(--color-canvas) 45%, var(--color-raised));
  padding: 9px 12px;
}

.dict-stat span {
  font-size: 10.5px;
  letter-spacing: 0.06em;
  color: var(--color-muted);
}

.dict-stat b {
  display: block;
  margin-top: 2px;
  font-family: var(--font-term);
  font-size: 18px;
  font-weight: 600;
  color: var(--color-ink);
  font-variant-numeric: tabular-nums;
}

.dict-meta {
  margin-top: 8px;
  font-size: 11px;
  color: var(--color-muted);
}

.dict-search {
  display: flex;
  gap: 8px;
  margin-top: 12px;
}

.dict-search :deep(.n-input) {
  flex: 1;
}

.dict-result {
  margin-top: 10px;
  border-top: 1px dashed var(--color-line);
  padding-top: 9px;
  font-size: 12px;
}

.dict-word {
  font-family: var(--font-term);
  font-size: 15px;
  font-weight: 600;
  color: var(--color-ink);
}

.dict-phonetic {
  font-size: 11.5px;
  color: var(--color-muted);
  font-variant-numeric: tabular-nums;
}

.dict-meaning {
  color: color-mix(in srgb, var(--color-ink) 85%, transparent);
}

.dict-via {
  font-size: 11px;
  color: var(--color-muted);
}

.dict-miss {
  color: var(--color-accent);
}

/* 窄窗口：左侧竖排导航收成顶部横向滚动条，别把内容挤成一条麻花 */
@media (max-width: 900px) {
  .shell {
    grid-template-columns: minmax(0, 1fr);
    gap: 12px;
  }

  .tabs {
    position: static;
    flex-direction: row;
    /* 四个页签在窄屏一行塞不下，宁可折成两行也别让最后一个被裁掉半截 */
    flex-wrap: wrap;
    align-items: center;
    gap: 4px;
    padding: 7px;
  }

  .tab {
    flex: none;
    gap: 7px;
    padding: 6px 10px;
  }

  .tab-ico {
    height: 24px;
    width: 24px;
  }

  .tab-label {
    font-size: 12px;
    white-space: nowrap;
  }

  /* 横排时副标题挤不下，藏掉，别硬撑成两行 */
  .tab-value {
    display: none;
  }
}

@media (max-width: 720px) {
  .settings {
    padding: 22px 18px 28px;
  }

  .page-head {
    flex-direction: column;
    align-items: flex-start;
    gap: 10px;
  }

  .panel {
    padding: 16px 16px 18px;
  }

  .panel-head {
    flex-wrap: wrap;
  }

  .panel-chip {
    order: 3;
    margin-left: 0;
  }

  .field-grid {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}

@media (max-width: 620px) {
  /* 四个页签横排塞不下、折行又会剩一个孤零零挂在第二行，干脆排成 2×2 */
  .tabs {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 4px;
  }

  .tab {
    justify-content: flex-start;
  }

  /* 极窄时「开始 – 结束 + 时长 + 删除」一行塞不下，让时长和删除按钮掉到第二行 */
  .window-row {
    flex-wrap: wrap;
    row-gap: 2px;
  }

  .window-duration {
    margin-left: 34px;
  }

  .window-del {
    order: 4;
    margin-left: auto;
    margin-right: 2px;
  }
}

@media (max-width: 520px) {
  .choice-grid,
  .field-grid,
  .field-grid.two {
    grid-template-columns: minmax(0, 1fr);
  }

  /* 色板名在 4 列里会挤成两行，窄屏退回 2 列 */
  .accent-grid {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}

/* ── 关于页 ─────────────────────────────────────────────────── */
.ver-card {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  border: 1px solid var(--color-line);
  border-radius: 13px;
  background: color-mix(in srgb, var(--color-canvas) 42%, var(--color-raised));
  padding: 13px 15px;
}

/* 有新版本时整块染色，一眼能看出来；其余状态保持中性 */
.ver-card.is-newer {
  border-color: color-mix(in srgb, var(--color-brand) 30%, transparent);
  background: color-mix(in srgb, var(--color-brand) 7%, var(--color-raised));
}

.ver-main {
  min-width: 0;
}

.ver-line {
  display: flex;
  align-items: baseline;
  gap: 8px;
}

.ver-name {
  font-size: 14px;
  font-weight: 650;
  letter-spacing: -0.01em;
  color: var(--color-ink);
}

.ver-num {
  font-family: ui-monospace, 'Cascadia Mono', Consolas, monospace;
  font-size: 11.5px;
  color: var(--color-muted);
}

.ver-state {
  display: flex;
  align-items: center;
  gap: 5px;
  margin-top: 4px;
  font-size: 11.5px;
  color: var(--color-muted);
}

.ver-card.is-newer .ver-state {
  color: var(--color-brand);
  font-weight: 500;
}

.ver-card.is-failed {
  border-color: color-mix(in srgb, #e75f76 26%, transparent);
}

.ver-card.is-failed .ver-state {
  color: #b44458;
}

html[data-theme='dark'] .ver-card.is-failed .ver-state {
  color: #f094a5;
}

.ver-actions {
  display: flex;
  flex: none;
  align-items: center;
  gap: 7px;
}

.update-error {
  display: flex;
  align-items: flex-start;
  gap: 6px;
  margin: 10px 0 0;
  border-radius: 9px;
  background: color-mix(in srgb, #e75f76 10%, transparent);
  padding: 8px 11px;
  font-size: 11px;
  line-height: 1.55;
  color: #b44458;
}

html[data-theme='dark'] .update-error {
  color: #f094a5;
}

.release-notes {
  margin-top: 10px;
  border: 1px solid var(--color-line);
  border-radius: 11px;
  overflow: hidden;
}

.release-notes-head {
  display: flex;
  align-items: baseline;
  gap: 8px;
  border-bottom: 1px solid var(--color-line);
  background: var(--color-surface-2);
  padding: 7px 12px;
  font-size: 11px;
  font-weight: 600;
  color: var(--color-ink-2);
}

.release-notes-name {
  font-weight: 400;
  color: var(--color-muted);
}

/* Release 正文是 Markdown 原文：留着换行按原样看，别擅自渲染 */
.release-notes-body {
  margin: 0;
  max-height: 190px;
  overflow: auto;
  padding: 10px 12px;
  font-family: inherit;
  font-size: 11px;
  line-height: 1.7;
  color: var(--color-muted-ink);
  white-space: pre-wrap;
  word-break: break-word;
}

.meta-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  border-bottom: 1px dashed var(--color-line);
  padding: 9px 0;
  font-size: 11.5px;
  color: var(--color-muted);
}

.meta-val {
  font-family: ui-monospace, 'Cascadia Mono', Consolas, monospace;
  font-size: 11px;
  color: var(--color-ink-2);
}

/* 用 button 而不是 a：桌面端不接管链接跳转，统一走后端 open_external */
.meta-link {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  border: 0;
  background: transparent;
  padding: 0;
  font: inherit;
  font-family: ui-monospace, 'Cascadia Mono', Consolas, monospace;
  font-size: 11px;
  color: var(--color-brand);
  cursor: pointer;
}

.meta-link:hover {
  text-decoration: underline;
}

.net-hint {
  display: flex;
  align-items: flex-start;
  gap: 6px;
  margin: 12px 0 0;
  font-size: 10.5px;
  line-height: 1.6;
  color: var(--color-muted);
}

.about-hero {
  display: flex;
  align-items: center;
  gap: 12px;
  border: 1px solid var(--color-line);
  border-radius: 13px;
  background: linear-gradient(
    135deg,
    color-mix(in srgb, var(--color-brand) 9%, var(--color-raised)),
    var(--color-raised) 62%
  );
  padding: 14px 16px;
}

.about-mark {
  display: grid;
  height: 40px;
  width: 40px;
  flex: none;
  place-items: center;
  border: 1px solid color-mix(in srgb, var(--color-brand) 24%, transparent);
  border-radius: 12px;
  background: color-mix(in srgb, var(--color-brand) 12%, var(--color-raised));
  color: var(--color-brand);
}

.about-hero-text {
  min-width: 0;
}

.about-name {
  font-size: 15px;
  font-weight: 700;
  letter-spacing: -0.01em;
  color: var(--color-ink);
}

.about-tag {
  margin-top: 3px;
  font-size: 11px;
  line-height: 1.5;
  color: var(--color-muted);
}

.info-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 1px;
  margin-top: 12px;
  overflow: hidden;
  border: 1px solid var(--color-line);
  border-radius: 11px;
  background: var(--color-line);
}

.info-item {
  display: flex;
  flex-direction: column;
  gap: 3px;
  background: var(--color-raised);
  padding: 9px 12px;
}

.info-key {
  font-size: 10px;
  letter-spacing: 0.04em;
  color: var(--color-muted);
}

.info-val {
  font-size: 11.5px;
  font-weight: 500;
  color: var(--color-ink-2);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.repo-box {
  display: flex;
  align-items: center;
  gap: 10px;
  margin-top: 12px;
  border: 1px solid var(--color-line);
  border-radius: 11px;
  background: color-mix(in srgb, var(--color-canvas) 42%, var(--color-raised));
  padding: 11px 13px;
  color: var(--color-muted-ink);
}

.repo-text {
  min-width: 0;
  flex: 1;
}

.repo-url {
  overflow: hidden;
  font-family: ui-monospace, 'Cascadia Mono', Consolas, monospace;
  font-size: 11px;
  color: var(--color-ink-2);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.repo-sub {
  margin-top: 2px;
  font-size: 10.5px;
  color: var(--color-muted);
}

.about-foot {
  display: flex;
  align-items: flex-start;
  gap: 6px;
  margin: 12px 0 0;
  font-size: 10.5px;
  line-height: 1.6;
  color: var(--color-muted);
}

@media (max-width: 620px) {
  .ver-card {
    align-items: stretch;
    flex-direction: column;
  }

  .ver-actions {
    justify-content: flex-end;
  }

  .info-grid {
    grid-template-columns: minmax(0, 1fr);
  }

  .repo-box {
    flex-wrap: wrap;
  }
}

/* ── 桌面飘词 ───────────────────────────────────────────── */
.wr-stat {
  display: flex;
  align-items: baseline;
  gap: 10px;
  margin-top: 12px;
  border: 1px solid var(--color-line);
  border-radius: 10px;
  padding: 8px 12px;
  background: color-mix(in srgb, var(--color-canvas) 55%, var(--color-raised));
  font-size: 11.5px;
  color: var(--color-ink);
}

.wr-stat.is-empty {
  border-color: color-mix(in srgb, var(--color-amber) 45%, var(--color-line));
}

.wr-stat-main strong {
  font-variant-numeric: tabular-nums;
  font-size: 13px;
  color: var(--color-brand);
}

.wr-stat-sub {
  color: var(--color-muted);
}

.wr-group {
  margin-top: 4px;
}

.wr-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  padding: 7px 0;
}

.wr-label {
  flex: none;
  font-size: 11.5px;
  color: var(--color-ink);
}

.wr-ctl {
  display: flex;
  min-width: 0;
  align-items: center;
  gap: 8px;
}

.wr-num {
  width: 84px;
}

.wr-sep {
  color: var(--color-muted);
}

.wr-unit {
  font-size: 11px;
  color: var(--color-muted);
}

.wr-val {
  min-width: 46px;
  font-variant-numeric: tabular-nums;
  font-size: 11px;
  text-align: right;
  color: var(--color-muted);
}

.wr-slider {
  width: 180px;
}

.wr-select {
  width: 170px;
}

.wr-select-wide {
  width: 270px;
}

.wr-chip {
  border: 1px solid var(--color-line);
  border-radius: 8px;
  padding: 4px 11px;
  background: transparent;
  color: var(--color-muted);
  font-family: inherit;
  font-size: 11.5px;
  cursor: pointer;
  transition:
    border-color 140ms ease,
    color 140ms ease,
    background-color 140ms ease;
}

.wr-chip:hover {
  border-color: var(--color-line-strong);
  color: var(--color-ink);
}

.wr-chip.is-active {
  border-color: var(--color-brand);
  background: color-mix(in srgb, var(--color-brand) 10%, transparent);
  color: var(--color-brand);
}

.wr-color {
  position: relative;
  display: inline-block;
  height: 22px;
  width: 30px;
  overflow: hidden;
  border: 1px solid var(--color-line-strong);
  border-radius: 6px;
  cursor: pointer;
}

.wr-color input {
  position: absolute;
  inset: -6px;
  height: 200%;
  width: 200%;
  border: 0;
  padding: 0;
  opacity: 0;
  cursor: pointer;
}

/* ── 悬浮球外观 ───────────────────────────────────────────── */

.ball-row {
  display: flex;
  align-items: center;
  gap: 18px;
  padding: 4px 0 2px;
}

/* 预览按设置的直径画：滑杆一拖，这个圆就跟着变，所见即所得 */
.ball-preview {
  flex: none;
  display: grid;
  place-items: center;
  overflow: hidden;
  border-radius: 50%;
  background: var(--color-surface);
  box-shadow:
    inset 0 0 0 1px var(--color-line-strong),
    0 6px 16px rgb(20 27 51 / 0.12);
  transition:
    width 160ms ease,
    height 160ms ease;
}

.ball-preview img {
  display: block;
  height: 100%;
  width: 100%;
  object-fit: cover;
  user-select: none;
  -webkit-user-drag: none;
}

.ball-controls {
  display: flex;
  min-width: 0;
  flex: 1;
  flex-direction: column;
  gap: 8px;
}

.ball-ctl {
  min-width: 0;
  flex: 1;
}

.ball-slider {
  min-width: 110px;
  max-width: 240px;
}

.ball-actions {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 8px;
}

.ball-hint {
  font-size: 10.5px;
  color: var(--color-muted);
}

@media (max-width: 720px) {
  .wr-row {
    align-items: flex-start;
    flex-direction: column;
    gap: 6px;
  }

  .wr-slider {
    width: 100%;
    min-width: 140px;
  }
}
</style>
