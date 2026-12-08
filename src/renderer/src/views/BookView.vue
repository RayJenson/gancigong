<script setup lang="ts">
import { computed, h, onBeforeUnmount, onMounted, reactive, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import {
  NButton,
  NCheckbox,
  NDataTable,
  NDrawer,
  NDrawerContent,
  NDropdown,
  NForm,
  NFormItem,
  NIcon,
  NInput,
  NInputNumber,
  NModal,
  NPopconfirm,
  NSelect,
  NSpace,
  useDialog,
  useMessage,
  type DataTableColumns,
  type DataTableRowKey,
} from 'naive-ui'
import { AddOutline, ArrowBackOutline, EllipsisHorizontal } from '@vicons/ionicons5'
import { formatDue, formatInterval } from '@shared/time'
import { useAppStore } from '@renderer/stores/app'
import WordbookCover from '@renderer/components/WordbookCover.vue'
import LearnOrderSelect from '@renderer/components/LearnOrderSelect.vue'
import { estimateFinish, fetchBookMeta, type BookMeta } from '@renderer/lib/books'
import type { ListInfo, UnitInfo, WordInput, WordRow } from '@shared/types'

const message = useMessage()
const dialog = useDialog()
const route = useRoute()
const router = useRouter()
const store = useAppStore()

/** 'all' = 跨词书看全部单词；数字 = 某本词书 */
const routeId = computed(() => String(route.params.id ?? 'all'))
const isAll = computed(() => routeId.value === 'all')

const lists = ref<ListInfo[]>([])
const units = ref<UnitInfo[]>([])
const meta = ref<BookMeta | null>(null)
const keyword = ref('')
const needMeaningOnly = ref(false)
const sort = ref<'due' | 'term' | 'lapses' | 'created'>('due')
const page = ref(1)
const pageSize = ref(50)
const rows = ref<WordRow[]>([])
const total = ref(0)
const loading = ref(false)
const checked = ref<DataTableRowKey[]>([])
/** 右侧筛选导航 */
type ScopeId = 'all' | 'learnedToday' | 'dueToday' | 'reviewing' | 'fresh' | 'mastered'
const SCOPE_DEFS: { id: ScopeId; name: string; desc: string }[] = [
  { id: 'all', name: '全部单词', desc: '这本书里的所有词' },
  { id: 'learnedToday', name: '今日新词', desc: '今天第一次学的词' },
  { id: 'dueToday', name: '今日复习', desc: '今天到期、该复习的词' },
  { id: 'reviewing', name: '在学单词', desc: '学过但还没拉长间隔的词' },
  { id: 'fresh', name: '未学单词', desc: '还没有复习记录、没开始学的词' },
  { id: 'mastered', name: '简单词', desc: '间隔已经拉到 7 天以上的词' },
]
const scope = ref<ScopeId>('all')
const scopeCounts = ref<Record<string, number>>({})
const scopeLabel = computed(() => SCOPE_DEFS.find((s) => s.id === scope.value)?.name ?? '全部单词')
const scopeDesc = computed(() => SCOPE_DEFS.find((s) => s.id === scope.value)?.desc ?? '')
/** null = 整个词表，0 = 未分单元，>0 = 指定单元 */
const activeUnitId = ref<number | null>(null)
const notFound = ref(false)

const list = computed<ListInfo | null>(() => {
  if (isAll.value) return null
  return lists.value.find((l) => l.id === Number(routeId.value)) ?? null
})
const isCurrent = computed(() => list.value !== null && store.settings.activeListId === list.value.id)
const learned = computed(() => meta.value?.learned ?? 0)
const pct = computed(() => {
  const l = list.value
  if (!l || !l.wordCount) return 0
  return Math.min(100, Math.round((learned.value / l.wordCount) * 100))
})
const finishText = computed(() => {
  const l = list.value
  if (!l) return ''
  return estimateFinish(l.wordCount, learned.value, store.settings.dailyNewWords || 0).text
})
const totalWords = computed(() => lists.value.reduce((sum, l) => sum + l.wordCount, 0))
const unassignedCount = computed(() => {
  const l = list.value
  if (!l) return 0
  return Math.max(0, l.wordCount - units.value.reduce((sum, u) => sum + u.wordCount, 0))
})
const scopeTitle = computed(() => {
  const l = list.value
  if (!l) return '全部词书'
  if (activeUnitId.value === null) return l.name
  if (activeUnitId.value === 0) return `${l.name} · 未分单元`
  const unit = units.value.find((u) => u.id === activeUnitId.value)
  return `${l.name} · ${unit?.name ?? '单元'}`
})

const editor = reactive({
  open: false,
  id: 0,
  listId: 0,
  form: { term: '', phonetic: '', meaning: '', example: '', tags: '', unitId: 0 } as WordInput,
  fromDictionary: false,
})
const editorUnits = ref<UnitInfo[]>([])
const editorListOptions = computed(() => lists.value.map((l) => ({ label: l.name, value: l.id })))
const editorUnitOptions = computed(() => [
  { label: '未分单元', value: 0 },
  ...editorUnits.value.map((u) => ({ label: `${u.name}（${u.wordCount}）`, value: u.id })),
])

const nameDialog = reactive({
  open: false,
  title: '',
  value: '',
  action: '' as 'unit-create' | 'unit-rename' | 'list-rename',
  id: 0,
})

const unitPanel = reactive({ open: false })
const taskDialog = reactive({ open: false, value: 10 })
const taskPerDay = computed(() => Math.min(200, Math.max(1, Math.round(Number(taskDialog.value) || 0))))
const taskEstimate = computed(() => {
  const l = list.value
  if (!l || !taskDialog.value) return null
  return estimateFinish(l.wordCount, learned.value, taskPerDay.value)
})

const move = reactive({ open: false, unitId: 0 as number | null })
const moveUnitOptions = computed(() => [
  { label: '未分单元', value: 0 },
  ...units.value.map((u) => ({ label: `${u.name}（${u.wordCount}）`, value: u.id })),
])

const bookMenuOptions = computed(() => [
  { label: '重命名词书', key: 'rename' },
  ...(isCurrent.value ? [] : [{ label: '设为在背', key: 'current' }]),
  { label: '重置学习进度', key: 'reset' },
  { label: '删除词书', key: 'delete' },
])

let unsubscribe: (() => void) | null = null

onMounted(async () => {
  await loadLists()
  await loadUnits()
  await Promise.all([reloadRows(), loadScopeCounts()])
  unsubscribe = window.ganci.onDataChanged(() => void reloadAll())
})
onBeforeUnmount(() => unsubscribe?.())

watch(
  () => route.params.id,
  async () => {
    activeUnitId.value = null
    checked.value = []
    page.value = 1
    meta.value = null
    scope.value = 'all'
    await loadLists()
    await loadUnits()
    await Promise.all([reloadRows(), loadScopeCounts()])
  }
)
watch(activeUnitId, () => {
  checked.value = []
  page.value = 1
  void reloadRows()
  void loadScopeCounts()
})
watch([needMeaningOnly, sort], () => {
  page.value = 1
  void reloadRows()
})
watch(keyword, () => {
  page.value = 1
  void reloadRows()
})

async function loadLists(): Promise<void> {
  try {
    lists.value = [...(await window.ganci.listsList())]
  } catch (err) {
    message.error(err instanceof Error ? err.message : '读取词库失败')
    return
  }
  notFound.value = !isAll.value && !lists.value.some((l) => l.id === Number(routeId.value))
  if (list.value) {
    try {
      meta.value = await fetchBookMeta(list.value.id)
    } catch {
      meta.value = null
    }
  }
}

async function loadUnits(): Promise<void> {
  const l = list.value
  if (!l) {
    units.value = []
    return
  }
  units.value = await window.ganci.unitsList(l.id)
}

async function reloadRows(): Promise<void> {
  loading.value = true
  try {
    const result = await window.ganci.wordsList({
      listId: list.value?.id ?? null,
      unitId: activeUnitId.value,
      scope: scope.value === 'all' ? null : scope.value,
      query: keyword.value.trim(),
      needMeaningOnly: needMeaningOnly.value,
      sort: sort.value,
      limit: pageSize.value,
      offset: (page.value - 1) * pageSize.value,
    })
    rows.value = result.rows
    total.value = result.total
  } catch (err) {
    message.error(err instanceof Error ? err.message : '读取单词失败')
  } finally {
    loading.value = false
  }
}

/** 右侧每个筛法有多少词，和当前单元联动 */
async function loadScopeCounts(): Promise<void> {
  const listId = list.value?.id ?? null
  const unitId = activeUnitId.value
  const pairs = await Promise.all(
    SCOPE_DEFS.map(async (s) => {
      try {
        const res = await window.ganci.wordsList({
          listId,
          unitId,
          scope: s.id === 'all' ? null : s.id,
          limit: 1,
        })
        return [s.id, res.total] as const
      } catch {
        return [s.id, -1] as const
      }
    })
  )
  scopeCounts.value = Object.fromEntries(pairs)
}

async function reloadAll(): Promise<void> {
  await loadLists()
  await loadUnits()
  await Promise.all([reloadRows(), loadScopeCounts()])
}

function selectScope(id: ScopeId): void {
  if (scope.value === id) return
  scope.value = id
  checked.value = []
  page.value = 1
  void reloadRows()
}

function back(): void {
  void router.push('/words')
}

async function makeCurrent(): Promise<void> {
  if (!list.value) return
  await store.save({ activeListId: list.value.id })
  message.success(`现在在背「${list.value.name}」`)
}

async function goLearn(): Promise<void> {
  if (!isCurrent.value) await makeCurrent()
  void router.push('/learn')
}

function onBookMenu(key: string): void {
  if (!list.value) return
  if (key === 'rename') openNameDialog('list-rename', list.value.id, '重命名词书', list.value.name)
  if (key === 'current') void makeCurrent()
  if (key === 'reset') askResetProgress()
  if (key === 'delete') askRemoveList()
}

function openNameDialog(
  action: 'unit-create' | 'unit-rename' | 'list-rename',
  id: number,
  title: string,
  value: string
): void {
  nameDialog.action = action
  nameDialog.id = id
  nameDialog.title = title
  nameDialog.value = value
  nameDialog.open = true
}

async function submitName(): Promise<void> {
  const name = nameDialog.value.trim()
  if (!name) {
    message.warning('名称不能为空')
    return
  }
  try {
    if (nameDialog.action === 'list-rename') {
      await window.ganci.listsRename(nameDialog.id, name)
      nameDialog.open = false
      await reloadAll()
      message.success('已保存')
      return
    }
    let createdUnitId: number | null = null
    if (nameDialog.action === 'unit-create') createdUnitId = await window.ganci.unitsCreate(nameDialog.id, name)
    if (nameDialog.action === 'unit-rename') await window.ganci.unitsRename(nameDialog.id, name)
    nameDialog.open = false
    await reloadAll()
    if (createdUnitId !== null) activeUnitId.value = createdUnitId
    message.success('已保存')
  } catch (err) {
    message.error(err instanceof Error ? err.message : '保存失败')
  }
}

async function removeUnit(unit: UnitInfo): Promise<void> {
  try {
    const n = await window.ganci.unitsDelete(unit.id)
    if (activeUnitId.value === unit.id) activeUnitId.value = null
    await reloadAll()
    message.success(n ? `单元已删除，${n} 个单词回到未分单元` : '单元已删除')
  } catch (err) {
    message.error(err instanceof Error ? err.message : '删除单元失败')
  }
}

/** 重置学习进度：清掉复习记录，词回到「未学」 */
function askResetProgress(): void {
  const l = list.value
  if (!l) return
  dialog.warning({
    title: `重置《${l.name}》的学习进度？`,
    content: `${l.wordCount} 个单词会全部回到「未学」状态：复习记录、错误次数和下次到期时间都会清空。错词本和统计历史不动，但这步没法撤销。`,
    positiveText: '重置进度',
    negativeText: '算了',
    onPositiveClick: async () => {
      try {
        const n = await window.ganci.listsResetProgress(l.id)
        await reloadAll()
        message.success(`已重置「${l.name}」：${n} 个单词回到未学`)
      } catch (err) {
        message.error(err instanceof Error ? err.message : '重置失败')
      }
    },
  })
}

function askRemoveList(): void {
  const l = list.value
  if (!l) return
  dialog.warning({
    title: `删除词书「${l.name}」？`,
    content: `其中 ${l.wordCount} 个单词和它们的复习记录会一起删掉，删完没法撤销。`,
    positiveText: '删除',
    negativeText: '算了',
    onPositiveClick: async () => {
      try {
        const n = await window.ganci.listsDelete(l.id)
        if (store.settings.activeListId === l.id) await store.save({ activeListId: null })
        message.success(`已删除词书「${l.name}」及其 ${n} 个单词`)
        back()
      } catch (err) {
        message.error(err instanceof Error ? err.message : '删除词书失败')
      }
    },
  })
}

function openTaskDialog(): void {
  taskDialog.value = store.settings.dailyNewWords || 10
  taskDialog.open = true
}

async function saveTask(): Promise<void> {
  const value = taskPerDay.value
  await store.save({ dailyNewWords: value })
  taskDialog.open = false
  const estimate = taskEstimate.value
  message.success(estimate?.date ? `每天 ${value} 个，预计 ${estimate.text} 学完` : `每日新词量改为 ${value} 个`)
}

async function loadEditorUnits(): Promise<void> {
  editorUnits.value = editor.listId > 0 ? await window.ganci.unitsList(editor.listId) : []
}

async function onEditorListChange(listId: number): Promise<void> {
  editor.listId = listId
  editor.form.unitId = 0
  await loadEditorUnits()
}

async function openCreate(): Promise<void> {
  editor.id = 0
  editor.listId = list.value?.id ?? lists.value[0]?.id ?? 0
  if (!editor.listId) {
    message.warning('先新建一本词书')
    return
  }
  editor.form = {
    term: '',
    phonetic: '',
    meaning: '',
    example: '',
    tags: '',
    unitId: activeUnitId.value !== null && activeUnitId.value > 0 ? activeUnitId.value : 0,
  }
  editor.fromDictionary = false
  await loadEditorUnits()
  editor.open = true
}

async function openEdit(row: WordRow): Promise<void> {
  editor.id = row.id
  editor.listId = row.listId
  editor.form = {
    term: row.term,
    phonetic: row.phonetic,
    meaning: row.meaning,
    example: row.example,
    tags: row.tags,
    unitId: row.unitId ?? 0,
  }
  editor.fromDictionary = false
  await loadEditorUnits()
  editor.open = true
}

async function fillFromDictionary(): Promise<void> {
  const term = editor.form.term.trim()
  if (!term) return
  const hit = await window.ganci.dictLookup(term).catch(() => null)
  if (!hit) {
    editor.fromDictionary = false
    return
  }
  if (!editor.form.phonetic) editor.form.phonetic = hit.phonetic
  if (!editor.form.meaning) editor.form.meaning = hit.meaning
  if (!editor.form.tags) editor.form.tags = hit.tags.join(' ')
  editor.fromDictionary = true
}

async function saveWord(): Promise<void> {
  if (!editor.form.term.trim()) {
    message.warning('单词不能为空')
    return
  }
  try {
    // reactive 里的 form 是 Proxy，跨 contextBridge 无法序列化，先拷成普通对象
    const input: WordInput = { ...editor.form, unitId: editor.form.unitId || 0 }
    if (editor.id) await window.ganci.wordsUpdate(editor.id, input)
    else await window.ganci.wordsCreate(editor.listId, input)
    editor.open = false
    await reloadAll()
    message.success('已保存')
  } catch (err) {
    message.error(err instanceof Error ? err.message : '保存失败')
  }
}

async function removeRows(ids: number[]): Promise<void> {
  try {
    const n = await window.ganci.wordsDelete(ids)
    checked.value = []
    await reloadAll()
    message.success(`已删除 ${n} 个单词`)
  } catch (err) {
    message.error(err instanceof Error ? err.message : '删除失败')
  }
}

async function pickAndImport(): Promise<void> {
  try {
    const picked = await window.ganci.wordsPickCsv()
    if (!picked) return
    const result = await window.ganci.wordsImport(picked.path, list.value?.id ?? null, null)
    await reloadAll()
    message.success(`新增 ${result.created}，更新 ${result.updated}，跳过 ${result.skipped}`)
  } catch (err) {
    message.error(err instanceof Error ? err.message : '导入失败')
  }
}

async function exportCsv(): Promise<void> {
  try {
    const result = await window.ganci.wordsExport(list.value?.id ?? null)
    if (result) message.success(`已导出 ${result.count} 条到 ${result.path}`)
  } catch (err) {
    message.error(err instanceof Error ? err.message : '导出失败')
  }
}

function openMove(): void {
  move.unitId = 0
  move.open = true
}

async function applyMove(): Promise<void> {
  const ids = checked.value.map(Number)
  try {
    const n = await window.ganci.wordsMove(ids, move.unitId || null)
    move.open = false
    checked.value = []
    await reloadAll()
    message.success(`已移动 ${n} 个单词`)
  } catch (err) {
    message.error(err instanceof Error ? err.message : '移动失败')
  }
}

const columns = computed<DataTableColumns<WordRow>>(() => [
  { type: 'selection', fixed: 'left' },
  {
    title: '单词',
    key: 'term',
    width: 120,
    fixed: 'left',
    render: (row) =>
      h('div', { class: 'flex items-center gap-2' }, [
        row.needMeaning ? h('span', { class: 'inline-block h-3.5 w-[3px] rounded bg-accent' }) : null,
        h('span', { class: 'font-term text-[14px] font-semibold' }, row.term),
      ]),
  },
  {
    title: '音标',
    key: 'phonetic',
    width: 100,
    render: (row) =>
      h(
        'span',
        { class: 'num-display whitespace-nowrap text-muted' },
        row.phonetic ? `/${row.phonetic.replace(/^\/+|\/+$/g, '')}/` : ''
      ),
  },
  // 单本词书时单元由上方 chips 筛选，列里就不再重复占地方
  ...(isAll.value
    ? [
        {
          title: '单元',
          key: 'unitName',
          width: 82,
          ellipsis: { tooltip: true },
          render: (row: WordRow) =>
            row.unitName
              ? h('span', { class: 'text-[12px]' }, row.unitName)
              : h('span', { class: 'text-[12px] text-muted' }, '未分单元'),
        },
      ]
    : []),
  {
    title: '释义',
    key: 'meaning',
    minWidth: 170,
    ellipsis: { tooltip: true },
    render: (row) =>
      row.meaning
        ? h('span', { class: 'text-ink/85' }, row.meaning)
        : h('span', { class: 'text-accent' }, '待补充'),
  },
  {
    title: '复习/遗忘',
    key: 'reps',
    width: 82,
    render: (row) =>
      h(
        'span',
        { class: 'num-display whitespace-nowrap text-[12px] text-muted' },
        `${row.reps ?? 0} / ${row.lapses ?? 0}`
      ),
  },
  {
    title: '下次到期',
    key: 'dueAt',
    width: 104,
    render: (row) =>
      h('div', { class: 'flex flex-col leading-tight' }, [
        h('span', { class: 'num-display whitespace-nowrap text-[12px]' }, formatDue(row.dueAt ?? null, Date.now())),
        h(
          'span',
          { class: 'num-display whitespace-nowrap text-[10.5px] text-muted' },
          `间隔 ${formatInterval(row.intervalMinutes ?? (row.intervalDays ? row.intervalDays * 1_440 : 0))}`
        ),
      ]),
  },
  {
    title: '操作',
    key: 'ops',
    width: 84,
    fixed: 'right',
    render: (row) =>
      h(NSpace, { size: 4, wrap: false }, {
        default: () => [
          h(NButton, { size: 'tiny', text: true, type: 'primary', onClick: () => void openEdit(row) }, { default: () => '编辑' }),
          h(
            NPopconfirm,
            { onPositiveClick: () => removeRows([row.id]) },
            {
              default: () => '删除这个单词及其复习记录？',
              trigger: () => h(NButton, { size: 'tiny', text: true, type: 'error' }, { default: () => '删除' }),
            }
          ),
        ],
      }),
  },
])
</script>

<template>
  <div class="book-page">
    <button class="back" @click="back">
      <n-icon :component="ArrowBackOutline" :size="14" />
      词库
    </button>

    <div v-if="notFound" class="missing">
      <h1>这本词书不在了</h1>
      <p>可能已经被删掉，回书架看看还有哪些。</p>
      <n-button size="small" type="primary" @click="back">回词库</n-button>
    </div>

    <template v-else>
      <!-- 词书信息 -->
      <header v-if="list" class="book-hero">
        <WordbookCover
          :name="list.name"
          :count="list.wordCount"
          :seed="list.id"
          size="lg"
          :ribbon="isCurrent ? '在背' : ''"
        />
        <div class="hero-body">
          <div class="hero-top">
            <div class="eyebrow">词书 · BOOK</div>
            <n-dropdown
              trigger="click"
              size="small"
              :options="bookMenuOptions"
              @select="onBookMenu"
            >
              <button class="more" aria-label="词书操作">
                <n-icon :component="EllipsisHorizontal" :size="16" />
              </button>
            </n-dropdown>
          </div>
          <h1 class="hero-title">
            {{ list.name }}
            <span v-if="isCurrent" class="badge">在背</span>
          </h1>
          <p v-if="list.remark" class="hero-remark">{{ list.remark }}</p>

          <div class="hero-tags">
            <span class="tag tag-brand">预计学完 {{ finishText }}</span>
            <span v-if="list.unitCount" class="tag">{{ list.unitCount }} 个单元</span>
            <span class="tag">今日待复习 {{ list.dueCount }}</span>
            <span v-if="meta?.missing" class="tag tag-warn">{{ meta.missing }} 条待补充释义</span>
          </div>

          <div class="hero-progress">
            <div class="bar"><i :style="{ width: `${pct}%` }" /></div>
            <div class="bar-foot">
              <span>
                已完成 <b class="num-display">{{ learned }}</b> /
                <span class="num-display">{{ list.wordCount }}</span> 词
              </span>
              <span class="num-display">{{ pct }}%</span>
            </div>
          </div>

          <LearnOrderSelect
            :list-id="list.id"
            :value="list.learnOrder ?? null"
            @saved="() => void loadLists()"
          />

          <div class="hero-actions">
            <button class="btn btn-primary" @click="goLearn">继续背这本</button>
            <button v-if="!isCurrent" class="btn btn-ghost" @click="makeCurrent">设为在背</button>
            <button class="btn btn-ghost" @click="openTaskDialog">设置任务量</button>
          </div>
        </div>
      </header>

      <!-- 全部词书 -->
      <header v-else class="all-hero">
        <div class="eyebrow">跨词书 · ALL WORDS</div>
        <h1 class="all-title">全部词书</h1>
        <p class="all-sub">
          <span class="num-display">{{ lists.length }}</span> 本 ·
          <span class="num-display">{{ totalWords }}</span> 个单词，跨词书一起翻
        </p>
      </header>

      <!-- 单词列表 + 右侧筛选 -->
      <div class="book-body">
      <section class="panel">
        <div class="panel-head">
          <h2 class="panel-title">{{ scopeTitle }}</h2>
          <button v-if="scope !== 'all'" class="scope-chip" @click="selectScope('all')">
            {{ scopeLabel }}
            <span class="scope-chip-x">×</span>
          </button>
          <span class="panel-count">共 <b class="num-display">{{ total }}</b> 条</span>
          <div class="panel-actions">
            <n-button size="small" type="primary" @click="openCreate">新增单词</n-button>
            <n-button size="small" @click="pickAndImport">导入</n-button>
            <n-button size="small" @click="exportCsv">导出</n-button>
          </div>
        </div>

        <div v-if="list" class="unit-row">
          <button class="chip" :class="{ on: activeUnitId === null }" @click="activeUnitId = null">
            全部单词
            <b class="num-display">{{ list.wordCount }}</b>
          </button>
          <button
            v-for="u in units"
            :key="u.id"
            class="chip"
            :class="{ on: activeUnitId === u.id }"
            @click="activeUnitId = u.id"
          >
            {{ u.name }}
            <b class="num-display">{{ u.wordCount }}</b>
          </button>
          <button class="chip" :class="{ on: activeUnitId === 0 }" @click="activeUnitId = 0">
            未分单元
            <b class="num-display">{{ unassignedCount }}</b>
          </button>
          <button class="chip chip-add" @click="openNameDialog('unit-create', list.id, '新建单元', '')">
            <n-icon :component="AddOutline" :size="13" /> 单元
          </button>
          <button v-if="units.length" class="chip-manage" @click="unitPanel.open = true">管理单元</button>
        </div>

        <div class="toolbar">
          <n-input v-model:value="keyword" size="small" placeholder="搜索单词或释义" style="width: 196px" clearable />
          <n-checkbox v-model:checked="needMeaningOnly" size="small">只看待补充释义</n-checkbox>
          <n-select
            v-model:value="sort"
            size="small"
            style="width: 132px"
            :options="[
              { label: '按到期时间', value: 'due' },
              { label: '按字母', value: 'term' },
              { label: '按遗忘次数', value: 'lapses' },
              { label: '按录入顺序', value: 'created' },
            ]"
          />
        </div>

        <div v-if="checked.length" class="selection-bar">
          <span>已选 <b class="num-display">{{ checked.length }}</b> 个</span>
          <div class="selection-actions">
            <n-button v-if="list" size="tiny" @click="openMove">移到单元</n-button>
            <n-popconfirm @positive-click="removeRows(checked.map(Number))">
              <template #trigger>
                <n-button size="tiny" type="error">删除选中</n-button>
              </template>
              删除选中的 {{ checked.length }} 个单词及其复习记录？此操作不可撤销。
            </n-popconfirm>
            <n-button size="tiny" text @click="checked = []">取消选择</n-button>
          </div>
        </div>

        <n-data-table
          remote
          :columns="columns"
          :data="rows"
          :loading="loading"
          :row-key="(row: WordRow) => row.id"
          v-model:checked-row-keys="checked"
          :pagination="{
            page,
            pageSize,
            itemCount: total,
            showSizePicker: false,
            onChange: (p: number) => {
              page = p
              void reloadRows()
            },
          }"
          size="small"
          :scroll-x="isAll ? 830 : 750"
          max-height="calc(100vh - 300px)"
        >
          <template #empty>
            <div class="table-empty">
              <p>这个筛选下还没有单词</p>
              <button class="scope-chip" @click="selectScope('all')">回到全部单词</button>
            </div>
          </template>
        </n-data-table>
      </section>

        <aside class="scope-nav">
          <div class="scope-nav-head">筛选</div>
          <button
            v-for="s in SCOPE_DEFS"
            :key="s.id"
            class="scope-item"
            :class="{ on: scope === s.id }"
            @click="selectScope(s.id)"
          >
            <span class="scope-name">{{ s.name }}</span>
            <span class="scope-num num-display">{{ scopeCounts[s.id] ?? '—' }}</span>
          </button>
          <p class="scope-tip">{{ scopeDesc }}</p>
        </aside>
      </div>
    </template>

    <n-drawer v-model:show="editor.open" :width="460" placement="right">
      <n-drawer-content :title="editor.id ? '编辑单词' : '新增单词'" closable>
        <n-form label-placement="top" :show-feedback="false">
          <n-form-item label="所属词书">
            <n-select
              :value="editor.listId"
              :options="editorListOptions"
              :disabled="editor.id > 0"
              @update:value="onEditorListChange"
            />
          </n-form-item>
          <n-form-item label="所属单元">
            <n-select v-model:value="editor.form.unitId" :options="editorUnitOptions" />
          </n-form-item>
          <n-form-item label="单词">
            <n-input v-model:value="editor.form.term" placeholder="abandon" @blur="fillFromDictionary" />
          </n-form-item>
          <n-form-item label="音标">
            <n-input v-model:value="editor.form.phonetic" placeholder="ə'bændən" />
          </n-form-item>
          <n-form-item label="释义">
            <n-input v-model:value="editor.form.meaning" type="textarea" :autosize="{ minRows: 2, maxRows: 5 }" placeholder="vt. 放弃；n. 放任" />
          </n-form-item>
          <n-form-item label="例句（可选）">
            <n-input v-model:value="editor.form.example" type="textarea" :autosize="{ minRows: 1, maxRows: 3 }" />
          </n-form-item>
          <n-form-item label="标签（可选）">
            <n-input v-model:value="editor.form.tags" placeholder="四级, 考研" />
          </n-form-item>
          <div v-if="editor.fromDictionary" class="mt-1 text-[12px] text-brand">音标与释义已用离线词典补全</div>
        </n-form>
        <template #footer>
          <n-button type="primary" block @click="saveWord">保存</n-button>
        </template>
      </n-drawer-content>
    </n-drawer>

    <n-modal
      v-model:show="taskDialog.open"
      preset="card"
      title="设置每日新词量"
      style="width: 396px; max-width: calc(100vw - 40px)"
    >
      <p class="dialog-hint">这个数决定提醒节奏，也决定「预计学完」是哪天。改完立刻生效。</p>
      <n-input-number v-model:value="taskDialog.value" :min="1" :max="200" style="width: 100%" />
      <div v-if="taskEstimate" class="task-preview">
        <div class="task-preview-head">
          <span class="task-preview-label">预计学完</span>
          <span class="task-preview-date">{{ taskEstimate.text }}</span>
        </div>
        <p class="task-preview-note">
          还剩 <b class="num-display">{{ taskEstimate.left }}</b> 个新词 · 每天
          <b class="num-display">{{ taskPerDay }}</b> 个 · 约
          <b class="num-display">{{ taskEstimate.days }}</b> 天
        </p>
      </div>
      <template #footer>
        <div class="flex gap-2">
          <n-button class="flex-1" @click="taskDialog.open = false">取消</n-button>
          <n-button class="flex-[2]" type="primary" @click="saveTask">保存</n-button>
        </div>
      </template>
    </n-modal>

    <n-modal
      v-model:show="unitPanel.open"
      preset="card"
      title="管理单元"
      style="width: 440px; max-width: calc(100vw - 40px)"
    >
      <div class="unit-manage">
        <div v-for="u in units" :key="u.id" class="unit-manage-row">
          <span class="unit-manage-name">{{ u.name }}</span>
          <span class="unit-manage-count num-display">{{ u.wordCount }} 词</span>
          <n-button size="tiny" text type="primary" @click="openNameDialog('unit-rename', u.id, '重命名单元', u.name)">
            改名
          </n-button>
          <n-popconfirm @positive-click="removeUnit(u)">
            <template #trigger>
              <n-button size="tiny" text type="error">删除</n-button>
            </template>
            删除单元「{{ u.name }}」？其中 {{ u.wordCount }} 个单词会回到未分单元。
          </n-popconfirm>
        </div>
        <div v-if="!units.length" class="dialog-hint">这本词书还没有单元，可以直接按单元整理单词。</div>
      </div>
      <template #footer>
        <n-button block @click="openNameDialog('unit-create', list?.id ?? 0, '新建单元', '')">新建单元</n-button>
      </template>
    </n-modal>

    <n-modal
      v-model:show="move.open"
      preset="card"
      title="移动到单元"
      style="width: 420px; max-width: calc(100vw - 40px)"
    >
      <n-select v-model:value="move.unitId" :options="moveUnitOptions" />
      <div class="dialog-hint">把选中的 {{ checked.length }} 个单词移动到该单元</div>
      <template #footer>
        <n-button type="primary" block @click="applyMove">确定</n-button>
      </template>
    </n-modal>

    <n-modal
      v-model:show="nameDialog.open"
      preset="card"
      :title="nameDialog.title"
      style="width: 400px; max-width: calc(100vw - 40px)"
    >
      <n-input v-model:value="nameDialog.value" placeholder="名称" @keyup.enter="submitName" />
      <template #footer>
        <n-button type="primary" block @click="submitName">确定</n-button>
      </template>
    </n-modal>
  </div>
</template>

<style scoped>
.book-page {
  margin: 0 auto;
  max-width: 1180px;
  padding: 18px 30px 30px;
}

.back {
  display: inline-flex;
  height: 26px;
  align-items: center;
  gap: 5px;
  border: 1px solid var(--color-line);
  border-radius: 999px;
  background: var(--color-surface);
  padding: 0 11px 0 8px;
  font-size: 11.5px;
  color: var(--color-muted);
  cursor: pointer;
  transition: border-color 140ms ease, color 140ms ease, background-color 140ms ease;
}

.back:hover {
  border-color: color-mix(in srgb, var(--color-brand) 38%, var(--color-line));
  background: color-mix(in srgb, var(--color-brand) 6%, var(--color-surface));
  color: var(--color-brand);
}

.eyebrow {
  font-size: 10px;
  font-weight: 600;
  letter-spacing: 0.18em;
  color: var(--color-muted);
}

/* ---------- 词书信息 ---------- */
.book-hero {
  display: flex;
  align-items: center;
  gap: 26px;
  margin-top: 12px;
  overflow: hidden;
  border: 1px solid var(--color-line);
  border-radius: var(--radius-card);
  background:
    radial-gradient(90% 130% at 0% 0%, color-mix(in srgb, var(--color-brand) 7%, transparent), transparent 62%),
    var(--color-surface);
  padding: 22px 26px;
  box-shadow: var(--shadow-soft);
}

.hero-body {
  min-width: 0;
  flex: 1;
}

.hero-top {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}

.more {
  display: grid;
  height: 26px;
  width: 26px;
  place-items: center;
  border: 1px solid transparent;
  border-radius: 7px;
  background: transparent;
  color: var(--color-muted);
  cursor: pointer;
  transition: background-color 140ms ease, border-color 140ms ease;
}

.more:hover {
  border-color: var(--color-line);
  background: var(--color-canvas);
  color: var(--color-ink);
}

.hero-title {
  display: flex;
  align-items: center;
  gap: 8px;
  margin: 6px 0 0;
  font-family: var(--font-term);
  font-size: 24px;
  font-weight: 600;
  line-height: 1.25;
  letter-spacing: -0.01em;
  color: var(--color-ink);
}

.badge {
  border: 1px solid color-mix(in srgb, var(--color-brand) 30%, var(--color-line));
  border-radius: 999px;
  background: color-mix(in srgb, var(--color-brand) 9%, var(--color-raised));
  padding: 1px 8px;
  font-family: var(--font-sans);
  font-size: 9.5px;
  font-weight: 600;
  color: var(--color-brand);
}

.hero-remark {
  margin: 4px 0 0;
  font-size: 12px;
  color: var(--color-muted);
}

.hero-tags {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  margin-top: 12px;
}

.tag {
  border: 1px solid var(--color-line);
  border-radius: 999px;
  background: var(--color-surface-2);
  padding: 3px 10px;
  font-size: 10.5px;
  color: var(--color-muted);
  white-space: nowrap;
}

.tag-brand {
  border-color: color-mix(in srgb, var(--color-brand) 26%, var(--color-line));
  background: color-mix(in srgb, var(--color-brand) 9%, var(--color-raised));
  color: var(--color-brand);
  font-weight: 600;
}

.tag-warn {
  border-color: color-mix(in srgb, var(--color-accent) 30%, var(--color-line));
  background: color-mix(in srgb, var(--color-accent) 9%, var(--color-raised));
  color: color-mix(in srgb, var(--color-accent) 76%, var(--color-ink));
}

.hero-progress {
  margin-top: 14px;
}

.bar {
  height: 6px;
  overflow: hidden;
  border-radius: 999px;
  background: color-mix(in srgb, var(--color-line) 70%, var(--color-canvas));
}

.bar i {
  display: block;
  height: 100%;
  border-radius: 999px;
  background: linear-gradient(
    90deg,
    var(--color-brand-fill),
    color-mix(in srgb, var(--color-brand) 62%, var(--color-accent))
  );
  transition: width 320ms ease;
}

.bar-foot {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  margin-top: 7px;
  font-size: 11px;
  color: var(--color-muted);
}

.bar-foot b {
  font-family: var(--font-term);
  font-size: 15px;
  font-weight: 600;
  color: var(--color-ink);
}

.hero-actions {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
  margin-top: 16px;
}

.btn {
  display: inline-flex;
  height: 34px;
  align-items: center;
  border: 1px solid transparent;
  border-radius: 9px;
  padding: 0 16px;
  font-size: 12.5px;
  font-weight: 600;
  cursor: pointer;
  transition: background-color 140ms ease, border-color 140ms ease, transform 140ms ease;
}

.btn:active {
  transform: translateY(1px);
}

.btn-primary {
  background: var(--color-brand-fill);
  color: var(--color-on-brand);
  box-shadow: 0 6px 16px color-mix(in srgb, var(--color-brand-press) 26%, transparent);
}

.btn-primary:hover {
  background: var(--color-brand-press);
}

.btn-ghost {
  border-color: var(--color-line);
  background: var(--color-surface);
  color: var(--color-ink);
}

.btn-ghost:hover {
  border-color: color-mix(in srgb, var(--color-brand) 36%, var(--color-line));
  color: var(--color-brand);
}

/* ---------- 全部词书 ---------- */
.all-hero {
  margin-top: 12px;
  border: 1px solid var(--color-line);
  border-radius: var(--radius-card);
  background:
    radial-gradient(90% 130% at 0% 0%, color-mix(in srgb, var(--color-brand) 6%, transparent), transparent 62%),
    var(--color-surface);
  padding: 20px 26px;
}

.all-title {
  margin: 6px 0 0;
  font-family: var(--font-term);
  font-size: 24px;
  font-weight: 600;
  color: var(--color-ink);
}

.all-sub {
  margin: 5px 0 0;
  font-size: 11.5px;
  color: var(--color-muted);
}

/* ---------- 单词列表 + 右侧筛选 ---------- */
.book-body {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 138px;
  gap: 12px;
  align-items: start;
}

.panel {
  margin-top: 14px;
  border: 1px solid var(--color-line);
  border-radius: var(--radius-card);
  background: var(--color-surface);
  padding: 14px 16px 8px;
}

.panel-head {
  display: flex;
  align-items: baseline;
  gap: 10px;
  padding-bottom: 12px;
  border-bottom: 1px solid color-mix(in srgb, var(--color-line) 70%, transparent);
}

.panel-title {
  margin: 0;
  font-size: 14px;
  font-weight: 700;
  color: var(--color-ink);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.panel-count {
  font-size: 11px;
  color: var(--color-muted);
  white-space: nowrap;
}

.panel-count b {
  font-size: 12.5px;
  color: var(--color-ink);
}

.panel-actions {
  display: flex;
  gap: 8px;
  margin-left: auto;
}

.unit-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px;
  padding: 12px 0 2px;
}

.chip {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  border: 1px solid var(--color-line);
  border-radius: 999px;
  background: var(--color-surface-2);
  padding: 3px 10px;
  font-size: 11.5px;
  color: var(--color-ink);
  cursor: pointer;
  transition: border-color 140ms ease, background-color 140ms ease, color 140ms ease;
}

.chip b {
  font-size: 10.5px;
  font-weight: 500;
  color: var(--color-muted);
}

.chip:hover {
  border-color: color-mix(in srgb, var(--color-brand) 34%, var(--color-line));
}

.chip.on {
  border-color: color-mix(in srgb, var(--color-brand) 46%, var(--color-line));
  background: color-mix(in srgb, var(--color-brand) 11%, var(--color-raised));
  color: var(--color-brand);
  font-weight: 600;
}

.chip.on b {
  color: color-mix(in srgb, var(--color-brand) 80%, var(--color-ink));
}

.chip-add {
  border-style: dashed;
  background: transparent;
  color: var(--color-muted);
}

.chip-manage {
  margin-left: auto;
  border: 0;
  background: transparent;
  padding: 2px 4px;
  font-size: 10.5px;
  color: var(--color-muted);
  cursor: pointer;
}

.chip-manage:hover {
  color: var(--color-brand);
}

.toolbar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 10px;
  padding: 12px 0;
}

.selection-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  margin-bottom: 10px;
  border: 1px solid color-mix(in srgb, var(--color-brand) 20%, var(--color-line));
  border-radius: 9px;
  background: color-mix(in srgb, var(--color-brand) 6%, var(--color-raised));
  padding: 6px 10px;
  font-size: 11.5px;
  color: var(--color-ink);
}

.selection-actions {
  display: flex;
  align-items: center;
  gap: 6px;
}

.dialog-hint {
  margin: 8px 0 12px;
  font-size: 11.5px;
  line-height: 1.65;
  color: var(--color-muted);
}

.unit-manage {
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.unit-manage-row {
  display: flex;
  align-items: center;
  gap: 10px;
  border-bottom: 1px solid color-mix(in srgb, var(--color-line) 60%, transparent);
  padding: 7px 2px;
  font-size: 12.5px;
}

.unit-manage-name {
  flex: 1;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.unit-manage-count {
  font-size: 11px;
  color: var(--color-muted);
}

.task-preview {
  margin-top: 14px;
  border: 1px solid color-mix(in srgb, var(--color-brand) 20%, var(--color-line));
  border-radius: 11px;
  background: linear-gradient(
    168deg,
    color-mix(in srgb, var(--color-brand) 7%, var(--color-surface)),
    var(--color-surface)
  );
  padding: 11px 13px 10px;
}

.task-preview-head {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 10px;
}

.task-preview-label {
  font-size: 9.5px;
  font-weight: 600;
  letter-spacing: 0.14em;
  color: var(--color-muted);
}

.task-preview-date {
  font-family: var(--font-term);
  font-size: 17px;
  font-weight: 600;
  line-height: 1.2;
  color: var(--color-brand);
  font-variant-numeric: tabular-nums;
}

.task-preview-note {
  margin: 7px 0 0;
  font-size: 11px;
  line-height: 1.5;
  color: var(--color-muted);
}

.task-preview-note b {
  font-family: var(--font-term);
  font-size: 13px;
  font-weight: 600;
  color: var(--color-ink);
}

.scope-nav {
  position: sticky;
  top: 12px;
  margin-top: 14px;
  border: 1px solid var(--color-line);
  border-radius: var(--radius-card);
  background: var(--color-surface);
  padding: 10px 8px 8px;
}

.scope-nav-head {
  padding: 0 8px 7px;
  font-size: 9.5px;
  font-weight: 600;
  letter-spacing: 0.16em;
  color: var(--color-muted);
}

.scope-item {
  display: flex;
  width: 100%;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
  border: 0;
  border-radius: 8px;
  background: transparent;
  padding: 7px 8px;
  font-size: 12px;
  color: var(--color-ink);
  text-align: left;
  cursor: pointer;
  transition: background-color 140ms ease, color 140ms ease;
}

.scope-item:hover {
  background: var(--color-canvas);
}

.scope-item.on {
  background: color-mix(in srgb, var(--color-brand) 10%, var(--color-raised));
  color: var(--color-brand);
  font-weight: 600;
}

.scope-item.on .scope-num {
  color: var(--color-brand);
}

.scope-name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.scope-num {
  flex: none;
  font-size: 10.5px;
  font-weight: 500;
  color: var(--color-muted);
}

.scope-tip {
  margin: 8px 4px 2px;
  border-top: 1px dashed var(--color-line);
  padding-top: 8px;
  font-size: 10px;
  line-height: 1.55;
  color: var(--color-muted);
}

.scope-chip {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  border: 1px solid color-mix(in srgb, var(--color-brand) 30%, var(--color-line));
  border-radius: 999px;
  background: color-mix(in srgb, var(--color-brand) 8%, var(--color-raised));
  padding: 1px 8px;
  font-size: 10.5px;
  color: var(--color-brand);
  cursor: pointer;
}

.scope-chip-x {
  opacity: 0.6;
}

.table-empty {
  padding: 26px 0 30px;
  text-align: center;
}

.table-empty p {
  margin: 0 0 10px;
  font-size: 12px;
  color: var(--color-muted);
}

.missing {
  margin-top: 40px;
  text-align: center;
}

.missing h1 {
  margin: 0;
  font-family: var(--font-term);
  font-size: 20px;
  font-weight: 600;
}

.missing p {
  margin: 6px 0 14px;
  font-size: 12px;
  color: var(--color-muted);
}

:deep(.n-form-item) {
  margin-bottom: 14px;
}

:deep(.n-data-table .n-data-table-th) {
  font-size: 11.5px;
  font-weight: 600;
  color: var(--color-muted);
}

@media (max-width: 1140px) {
  .book-body {
    grid-template-columns: minmax(0, 1fr);
  }

  .scope-nav {
    position: static;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    margin-top: 0;
    padding: 8px;
  }

  .scope-nav-head,
  .scope-tip {
    display: none;
  }

  .scope-item {
    width: auto;
    border: 1px solid var(--color-line);
    border-radius: 999px;
    padding: 4px 10px;
  }
}

@media (max-width: 1040px) {
  .book-page {
    padding: 18px 20px 26px;
  }
}
</style>
