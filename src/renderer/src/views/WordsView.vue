<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, reactive, ref } from 'vue'
import { useRouter } from 'vue-router'
import {
  NButton,
  NDropdown,
  NForm,
  NFormItem,
  NIcon,
  NInput,
  NInputNumber,
  NModal,
  NSelect,
  useDialog,
  useMessage,
} from 'naive-ui'
import { AddOutline, EllipsisHorizontal } from '@vicons/ionicons5'
import { useAppStore } from '@renderer/stores/app'
import WordbookCover from '@renderer/components/WordbookCover.vue'
import LearnOrderSelect from '@renderer/components/LearnOrderSelect.vue'
import { estimateFinish, fetchBookMeta, finishDateText, type BookMeta } from '@renderer/lib/books'
import type { ImportResult, ListInfo } from '@shared/types'

const message = useMessage()
const dialog = useDialog()
const router = useRouter()
const store = useAppStore()

const lists = ref<ListInfo[]>([])
/** 每本词书的进度：已学（进过复习）与缺释义条数 */
const meta = ref<Record<number, BookMeta | undefined>>({})

const currentList = computed(
  () => lists.value.find((l) => l.id === store.settings.activeListId) ?? lists.value[0] ?? null
)
const totalWords = computed(() => lists.value.reduce((sum, l) => sum + l.wordCount, 0))

function learnedOf(list: ListInfo): number {
  return meta.value[list.id]?.learned ?? 0
}
function pctOf(list: ListInfo): number {
  if (!list.wordCount) return 0
  return Math.min(100, Math.round((learnedOf(list) / list.wordCount) * 100))
}
function finishText(list: ListInfo): string {
  return finishDateText(list, learnedOf(list), store.settings.dailyNewWords || 0)
}

const nameDialog = reactive({
  open: false,
  title: '',
  value: '',
  action: '' as 'list-create' | 'list-rename',
  id: 0,
})

const taskDialog = reactive({ open: false, value: 10 })
/** 弹窗里输入框的实时值，先夹到合法区间再拿去估算 */
const taskPerDay = computed(() => {
  const v = Math.round(Number(taskDialog.value) || 0)
  return Math.min(200, Math.max(1, v))
})
const taskEstimate = computed(() => {
  if (!currentList.value) return null
  if (!taskDialog.value || Number(taskDialog.value) <= 0) return null
  return estimateFinish(currentList.value.wordCount, learnedOf(currentList.value), taskPerDay.value)
})
const taskChanged = computed(() => taskPerDay.value !== (store.settings.dailyNewWords || 0))
const taskCurrentText = computed(() => {
  const list = currentList.value
  if (!list) return ''
  const perDay = store.settings.dailyNewWords || 0
  const cur = estimateFinish(list.wordCount, learnedOf(list), perDay)
  if (cur.left === 0) return '这本已经全部学过，不用再排进度'
  if (!perDay) return '现在还没设每日新词量'
  return `现在每天 ${perDay} 个，学完日期 ${cur.text}`
})

const importConfig = reactive({
  open: false,
  listId: null as number | null,
})
const importListOptions = computed(() => [
  { label: '新建词书（按 CSV 的词书列分组）', value: null as unknown as number },
  ...lists.value.map((l) => ({ label: `${l.name}（${l.wordCount}）`, value: l.id })),
])
const importResult = ref<ImportResult | null>(null)
const showImport = computed({
  get: () => importResult.value !== null,
  set: (v: boolean) => {
    if (!v) importResult.value = null
  },
})
const summaryLine = computed(() => {
  const r = importResult.value
  if (!r) return ''
  return `新增 ${r.created}，更新 ${r.updated}，跳过 ${r.skipped}`
})

const bookMenuOptions = [
  { label: '打开词表', key: 'open' },
  { label: '重命名词书', key: 'rename' },
  { label: '删除词书', key: 'delete' },
]

let unsubscribe: (() => void) | null = null
onMounted(async () => {
  await reloadLists()
  unsubscribe = window.ganci.onDataChanged(() => void reloadLists())
})
onBeforeUnmount(() => unsubscribe?.())

async function reloadLists(): Promise<void> {
  try {
    lists.value = [...(await window.ganci.listsList())]
  } catch (err) {
    message.error(err instanceof Error ? err.message : '读取词库失败')
    return
  }
  const missing = lists.value.filter((l) => !meta.value[l.id])
  await Promise.all(
    missing.map(async (l) => {
      try {
        const m = await fetchBookMeta(l.id)
        meta.value = { ...meta.value, [l.id]: m }
      } catch {
        /* 单本读不到不影响整页 */
      }
    })
  )
}

function openBook(id: number | 'all'): void {
  void router.push(`/book/${id}`)
}

async function makeCurrent(list: ListInfo): Promise<void> {
  if (store.settings.activeListId === list.id) return
  await store.save({ activeListId: list.id })
  message.success(`现在在背「${list.name}」`)
}

async function goLearn(list: ListInfo): Promise<void> {
  await makeCurrent(list)
  void router.push('/learn')
}

function openTaskDialog(): void {
  taskDialog.value = store.settings.dailyNewWords || 10
  taskDialog.open = true
}

async function saveTask(): Promise<void> {
  const value = Math.max(1, Math.min(200, Math.round(taskDialog.value || 0)))
  await store.save({ dailyNewWords: value })
  taskDialog.open = false
  const list = currentList.value
  const estimate = list ? estimateFinish(list.wordCount, learnedOf(list), value) : null
  message.success(
    estimate?.date ? `每天 ${value} 个，预计 ${estimate.text} 学完` : `每日新词量改为 ${value} 个`
  )
}

function onBookMenu(key: string, list: ListInfo): void {
  if (key === 'open') openBook(list.id)
  if (key === 'rename') openNameDialog('list-rename', list.id, '重命名词书', list.name)
  if (key === 'delete') askRemoveList(list)
}

function openNameDialog(
  action: 'list-create' | 'list-rename',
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
    if (nameDialog.action === 'list-create') {
      const id = await window.ganci.listsCreate(name)
      nameDialog.open = false
      await reloadLists()
      message.success(`已新建词书「${name}」`)
      openBook(id)
      return
    }
    await window.ganci.listsRename(nameDialog.id, name)
    nameDialog.open = false
    await reloadLists()
    message.success('已保存')
  } catch (err) {
    message.error(err instanceof Error ? err.message : '保存失败')
  }
}

/** 删词书是连词带记录一起消失，必须先问一句 */
function askRemoveList(list: ListInfo): void {
  dialog.warning({
    title: `删除词书「${list.name}」？`,
    content: `其中 ${list.wordCount} 个单词和它们的复习记录会一起删掉，删完没法撤销。`,
    positiveText: '删除',
    negativeText: '算了',
    onPositiveClick: () => removeList(list),
  })
}

async function removeList(list: ListInfo): Promise<void> {
  try {
    const n = await window.ganci.listsDelete(list.id)
    if (store.settings.activeListId === list.id) await store.save({ activeListId: null })
    meta.value = {}
    await reloadLists()
    message.success(`已删除词书「${list.name}」及其 ${n} 个单词`)
  } catch (err) {
    message.error(err instanceof Error ? err.message : '删除词书失败')
  }
}

/** 重置学习进度：清掉复习记录，词回到「未学」 */
function askResetProgress(list: ListInfo): void {
  dialog.warning({
    title: `重置《${list.name}》的学习进度？`,
    content: `${list.wordCount} 个单词会全部回到「未学」状态：复习记录、错误次数和下次到期时间都会清空。错词本和统计历史不动，但这步没法撤销。`,
    positiveText: '重置进度',
    negativeText: '算了',
    onPositiveClick: () => resetProgress(list),
  })
}

async function resetProgress(list: ListInfo): Promise<void> {
  try {
    const n = await window.ganci.listsResetProgress(list.id)
    meta.value = {}
    await reloadLists()
    message.success(`已重置「${list.name}」：${n} 个单词回到未学`)
  } catch (err) {
    message.error(err instanceof Error ? err.message : '重置失败')
  }
}

function openImport(): void {
  importConfig.listId = currentList.value?.id ?? null
  importConfig.open = true
}

async function pickAndImport(): Promise<void> {
  try {
    const picked = await window.ganci.wordsPickCsv()
    if (!picked) return
    const result = await window.ganci.wordsImport(picked.path, importConfig.listId, null)
    importConfig.open = false
    importResult.value = result
    meta.value = {}
    await reloadLists()
  } catch (err) {
    message.error(err instanceof Error ? err.message : '导入失败')
  }
}

async function exportCsv(): Promise<void> {
  try {
    const result = await window.ganci.wordsExport(currentList.value?.id ?? null)
    if (result) message.success(`已导出 ${result.count} 条到 ${result.path}`)
  } catch (err) {
    message.error(err instanceof Error ? err.message : '导出失败')
  }
}
</script>

<template>
  <div class="words-page">
    <header class="page-head">
      <div>
        <h1 class="page-title">词库</h1>
        <p class="page-sub">
          <span class="num-display">{{ lists.length }}</span> 本词书 ·
          <span class="num-display">{{ totalWords }}</span> 个单词 · 数据只在本地
        </p>
      </div>
      <div class="head-actions">
        <n-button size="small" @click="openImport">导入 CSV</n-button>
        <n-button size="small" @click="exportCsv">导出 CSV</n-button>
        <n-button size="small" type="primary" @click="openNameDialog('list-create', 0, '新建词书', '')">
          <template #icon><n-icon :component="AddOutline" /></template>
          新建词书
        </n-button>
      </div>
    </header>

    <!-- 空词库：给一条明路，而不是一片空白 -->
    <div v-if="!lists.length" class="empty-books">
      <WordbookCover name="空书架" :count="0" :seed="0" size="lg" />
      <div class="empty-copy">
        <h2>书架上还是空的</h2>
        <p>先建一本词书，或者直接导一份带「单词 / 释义」表头的 CSV。</p>
        <div class="empty-actions">
          <n-button size="small" type="primary" @click="openNameDialog('list-create', 0, '新建词书', '')">
            新建词书
          </n-button>
          <n-button size="small" @click="openImport">导入 CSV</n-button>
        </div>
      </div>
    </div>

    <template v-else>
      <!-- 正在背的那本 -->
      <section v-if="currentList" class="hero">
        <WordbookCover
          :name="currentList.name"
          :count="currentList.wordCount"
          :seed="currentList.id"
          size="lg"
          :ribbon="store.settings.activeListId === currentList.id ? '在背' : ''"
        />
        <div class="hero-body">
          <div class="eyebrow">当前词书 · CURRENT BOOK</div>
          <h2 class="hero-title">{{ currentList.name }}</h2>
          <p v-if="currentList.remark" class="hero-remark">{{ currentList.remark }}</p>

          <div class="hero-tags">
            <span class="tag tag-brand">预计学完 {{ finishText(currentList) }}</span>
            <span v-if="currentList.unitCount" class="tag">{{ currentList.unitCount }} 个单元</span>
            <span class="tag">今日待复习 {{ currentList.dueCount }}</span>
            <span v-if="meta[currentList.id]?.missing" class="tag tag-warn">
              {{ meta[currentList.id]?.missing }} 条待补充释义
            </span>
          </div>

          <div class="hero-progress">
            <div class="bar"><i :style="{ width: `${pctOf(currentList)}%` }" /></div>
            <div class="bar-foot">
              <span>
                已完成
                <b class="num-display">{{ learnedOf(currentList) }}</b> /
                <span class="num-display">{{ currentList.wordCount }}</span> 词
              </span>
              <span class="num-display">{{ pctOf(currentList) }}%</span>
            </div>
          </div>

          <LearnOrderSelect
            :list-id="currentList.id"
            :value="currentList.learnOrder ?? null"
            @saved="() => void reloadLists()"
          />

          <div class="hero-actions">
            <button class="btn btn-primary" @click="goLearn(currentList)">继续背这本</button>
            <button class="btn btn-ghost" @click="openTaskDialog">设置任务量</button>
            <button class="btn btn-text" @click="openBook(currentList.id)">查看词表 →</button>
            <button class="btn btn-text is-danger hero-reset" @click="askResetProgress(currentList)">
              重置进度
            </button>
          </div>
        </div>
      </section>

      <!-- 全部词书 -->
      <section class="books-section">
        <div class="section-head">
          <h2 class="section-title">我的词书</h2>
          <span class="section-hint">点封面进去看词表，带「在背」的是当前这本</span>
          <button class="section-link" @click="openBook('all')">全部单词 →</button>
          <button class="add-book" @click="openNameDialog('list-create', 0, '新建词书', '')">
            <n-icon :component="AddOutline" :size="13" />
            添加新书
          </button>
        </div>

        <div class="book-grid">
          <article
            v-for="l in lists"
            :key="l.id"
            class="book-card"
            role="button"
            tabindex="0"
            @click="openBook(l.id)"
            @keyup.enter="openBook(l.id)"
          >
            <WordbookCover
              :name="l.name"
              :count="l.wordCount"
              :seed="l.id"
              :ribbon="store.settings.activeListId === l.id ? '在背' : ''"
            />
            <div class="book-info">
              <div class="book-head">
                <h3 class="book-name">{{ l.name }}</h3>
                <n-dropdown
                  trigger="click"
                  size="small"
                  :options="bookMenuOptions"
                  @select="(key: string) => onBookMenu(key, l)"
                >
                  <button class="book-more" aria-label="词书操作" @click.stop>
                    <n-icon :component="EllipsisHorizontal" :size="15" />
                  </button>
                </n-dropdown>
              </div>
              <p v-if="l.remark" class="book-sub">{{ l.remark }}</p>
              <p class="book-meta">
                <span>{{ l.unitCount ? `${l.unitCount} 个单元` : '未分单元' }}</span>
                <i />
                <span>今日待复习 {{ l.dueCount }}</span>
              </p>
              <div class="book-progress">
                <div class="bar sm"><i :style="{ width: `${pctOf(l)}%` }" /></div>
                <span class="book-progress-text">
                  已完成 <b class="num-display">{{ learnedOf(l) }}</b> /
                  <span class="num-display">{{ l.wordCount }}</span> 词
                </span>
              </div>
              <div class="book-foot">
                <button
                  class="book-link"
                  :class="{ 'is-current': store.settings.activeListId === l.id }"
                  @click.stop="goLearn(l)"
                >
                  {{ store.settings.activeListId === l.id ? '继续学这本' : '学习此书' }}
                </button>
                <span class="book-foot-note">预计学完 {{ finishText(l) }}</span>
              </div>
            </div>
          </article>
        </div>
      </section>
    </template>

    <n-modal
      v-model:show="taskDialog.open"
      preset="card"
      title="设置每日新词量"
      style="width: 396px; max-width: calc(100vw - 40px)"
    >
      <p class="dialog-hint">这个数决定提醒节奏，也决定「预计学完」是哪天。改完立刻生效。</p>
      <n-input-number v-model:value="taskDialog.value" :min="1" :max="200" style="width: 100%" />

      <div v-if="currentList" class="task-preview" :class="{ 'is-done': taskEstimate?.left === 0 }">
        <div class="task-preview-head">
          <span class="task-preview-label">预计学完</span>
          <span v-if="taskEstimate" class="task-preview-date">{{ taskEstimate.text }}</span>
          <span v-else class="task-preview-date is-empty">填个数字才有日期</span>
        </div>
        <p v-if="taskEstimate" class="task-preview-note">
          <template v-if="taskEstimate.left === 0">
            这本词书已经全部学过，可以换一本，或者直接去复习。
          </template>
          <template v-else>
            还剩 <b class="num-display">{{ taskEstimate.left }}</b> 个新词 · 每天
            <b class="num-display">{{ taskPerDay }}</b> 个 · 约
            <b class="num-display">{{ taskEstimate.days }}</b> 天
          </template>
        </p>
        <p v-else class="task-preview-note">至少每天 1 个，最多 200 个。</p>
        <p v-if="taskEstimate && taskChanged" class="task-preview-diff">{{ taskCurrentText }}</p>
      </div>
      <template #footer>
        <div class="flex gap-2">
          <n-button class="flex-1" @click="taskDialog.open = false">取消</n-button>
          <n-button class="flex-[2]" type="primary" @click="saveTask">保存</n-button>
        </div>
      </template>
    </n-modal>

    <n-modal
      v-model:show="importConfig.open"
      preset="card"
      title="导入 CSV"
      style="width: 470px; max-width: calc(100vw - 40px)"
    >
      <n-form label-placement="top" :show-feedback="false">
        <n-form-item label="导入到">
          <n-select v-model:value="importConfig.listId" :options="importListOptions" />
        </n-form-item>
      </n-form>
      <div class="dialog-hint">
        表头支持 单词 / 释义 / 音标 / 例句 / 标签 / 词书 / 单元。选「新建词书」时会按 CSV 的「词书」列分组；单元按「单元」列自动分出。
      </div>
      <template #footer>
        <div class="flex gap-2">
          <n-button class="flex-1" @click="importConfig.open = false">取消</n-button>
          <n-button class="flex-[2]" type="primary" @click="pickAndImport">选择文件并导入</n-button>
        </div>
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

    <n-modal
      v-model:show="showImport"
      preset="card"
      title="导入结果"
      style="width: 430px; max-width: calc(100vw - 40px)"
    >
      <div v-if="importResult" class="text-[13px] leading-7">
        <div>{{ importResult.fileName }} · 共解析 {{ importResult.totalRows }} 行</div>
        <div class="mt-2 grid grid-cols-2 gap-2">
          <div class="card-surface px-3 py-2">新增 <b class="num-display">{{ importResult.created }}</b></div>
          <div class="card-surface px-3 py-2">更新 <b class="num-display">{{ importResult.updated }}</b></div>
          <div class="card-surface px-3 py-2">词典补释义 <b class="num-display text-brand">{{ importResult.filledFromDict }}</b></div>
          <div class="card-surface px-3 py-2">仍缺释义 <b class="num-display text-accent">{{ importResult.missingMeaning }}</b></div>
        </div>
        <div v-if="importResult.skipped" class="mt-2 text-muted">跳过重复/无效 {{ importResult.skipped }} 行</div>
        <ul v-if="importResult.errors.length" class="mt-2 list-disc pl-5 text-[12px] text-danger">
          <li v-for="(e, i) in importResult.errors.slice(0, 6)" :key="i">{{ e }}</li>
        </ul>
        <div class="mt-3 text-[12px] text-muted">{{ summaryLine }}</div>
      </div>
      <template #footer>
        <n-button block @click="importResult = null">知道了</n-button>
      </template>
    </n-modal>
  </div>
</template>

<style scoped>
.words-page {
  margin: 0 auto;
  max-width: 1180px;
  padding: 24px 30px 30px;
}

.eyebrow {
  font-size: 10px;
  font-weight: 600;
  letter-spacing: 0.18em;
  color: var(--color-muted);
}

.page-head {
  display: flex;
  align-items: flex-end;
  justify-content: space-between;
  gap: 18px;
}

.page-title {
  margin: 0;
  font-size: 21px;
  font-weight: 700;
  letter-spacing: -0.01em;
  color: var(--color-ink);
}

.page-sub {
  margin: 5px 0 0;
  font-size: 11.5px;
  color: var(--color-muted);
}

.head-actions {
  display: flex;
  gap: 8px;
}

/* ---------- 空书架 ---------- */
.empty-books {
  display: flex;
  align-items: center;
  gap: 26px;
  margin-top: 20px;
  border: 1px solid var(--color-line);
  border-radius: var(--radius-card);
  background:
    radial-gradient(120% 120% at 100% 0%, color-mix(in srgb, var(--color-accent) 8%, transparent), transparent 60%),
    var(--color-surface);
  padding: 30px 34px;
}

.empty-copy h2 {
  margin: 0;
  font-family: var(--font-term);
  font-size: 20px;
  font-weight: 600;
}

.empty-copy p {
  margin: 6px 0 0;
  font-size: 12px;
  color: var(--color-muted);
}

.empty-actions {
  display: flex;
  gap: 8px;
  margin-top: 14px;
}

/* ---------- 正在背的那本 ---------- */
.hero {
  position: relative;
  display: flex;
  align-items: center;
  gap: 26px;
  margin-top: 18px;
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

.hero-title {
  margin: 6px 0 0;
  font-family: var(--font-term);
  font-size: 24px;
  font-weight: 600;
  line-height: 1.25;
  letter-spacing: -0.01em;
  color: var(--color-ink);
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

.bar.sm {
  height: 4px;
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

.btn-text {
  background: transparent;
  color: var(--color-muted);
  padding: 0 6px;
}

.btn-text:hover {
  color: var(--color-brand);
}

.btn-text.is-danger:hover {
  color: var(--color-danger);
}

.hero-reset {
  margin-left: auto;
}

/* ---------- 词书网格 ---------- */
.books-section {
  margin-top: 24px;
}

.section-head {
  display: flex;
  align-items: center;
  gap: 10px;
}

.section-title {
  margin: 0;
  font-size: 14px;
  font-weight: 700;
  color: var(--color-ink);
}

.section-hint {
  font-size: 10.5px;
  color: var(--color-muted);
}

.section-link {
  margin-left: auto;
  border: 0;
  background: transparent;
  padding: 0;
  font-size: 11px;
  color: var(--color-muted);
  cursor: pointer;
}

.section-link:hover {
  color: var(--color-brand);
}

.add-book {
  display: inline-flex;
  height: 26px;
  align-items: center;
  gap: 4px;
  border: 1px solid var(--color-line);
  border-radius: 999px;
  background: var(--color-surface);
  padding: 0 11px;
  font-size: 11px;
  color: var(--color-muted);
  cursor: pointer;
  transition: border-color 140ms ease, color 140ms ease, background-color 140ms ease;
}

.add-book:hover {
  border-color: color-mix(in srgb, var(--color-brand) 40%, var(--color-line));
  background: color-mix(in srgb, var(--color-brand) 6%, var(--color-surface));
  color: var(--color-brand);
}

.book-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(304px, 1fr));
  gap: 12px;
  margin-top: 11px;
}

.book-card {
  position: relative;
  display: flex;
  gap: 16px;
  border: 1px solid var(--color-line);
  border-radius: var(--radius-card);
  background: var(--color-surface);
  padding: 14px;
  cursor: pointer;
  transition: border-color 140ms ease, transform 140ms ease, box-shadow 140ms ease;
}

.book-card:hover {
  border-color: color-mix(in srgb, var(--color-brand) 34%, var(--color-line));
  transform: translateY(-1px);
  box-shadow: 0 8px 22px color-mix(in srgb, var(--color-ink) 8%, transparent);
}

.book-card:focus-visible {
  outline: 2px solid color-mix(in srgb, var(--color-brand) 55%, transparent);
  outline-offset: 2px;
}

.book-info {
  display: flex;
  min-width: 0;
  flex: 1;
  flex-direction: column;
}

.book-head {
  display: flex;
  align-items: flex-start;
  gap: 6px;
}

.book-name {
  margin: 2px 0 0;
  flex: 1;
  font-size: 13.5px;
  font-weight: 600;
  line-height: 1.4;
  color: var(--color-ink);
  overflow: hidden;
  text-overflow: ellipsis;
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
}

.book-more {
  display: grid;
  height: 22px;
  width: 22px;
  flex: none;
  place-items: center;
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: var(--color-muted);
  cursor: pointer;
  opacity: 0;
  transition: opacity 140ms ease, background-color 140ms ease;
}

.book-card:hover .book-more,
.book-more:focus-visible {
  opacity: 1;
}

.book-more:hover {
  background: var(--color-canvas);
  color: var(--color-ink);
}

.book-sub {
  margin: 4px 0 0;
  font-size: 10.5px;
  color: var(--color-muted);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.book-meta {
  display: flex;
  align-items: center;
  gap: 7px;
  margin: 9px 0 0;
  font-size: 10.5px;
  color: var(--color-muted);
}

.book-meta i {
  height: 9px;
  width: 1px;
  background: var(--color-line);
}

.book-progress {
  margin-top: auto;
  padding-top: 12px;
}

.book-progress-text {
  display: block;
  margin-top: 6px;
  font-size: 10.5px;
  color: var(--color-muted);
}

.book-progress-text b {
  font-family: var(--font-term);
  font-size: 13px;
  font-weight: 600;
  color: var(--color-ink);
}

.book-foot {
  display: flex;
  align-items: center;
  gap: 10px;
  margin-top: 10px;
}

.book-link {
  border: 1px solid color-mix(in srgb, var(--color-brand) 26%, var(--color-line));
  border-radius: 999px;
  background: color-mix(in srgb, var(--color-brand) 7%, var(--color-raised));
  padding: 4px 12px;
  font-size: 11px;
  font-weight: 600;
  color: var(--color-brand);
  cursor: pointer;
  transition: background-color 140ms ease;
}

.book-link:hover {
  background: color-mix(in srgb, var(--color-brand) 14%, var(--color-raised));
}

.book-foot-note {
  margin-left: auto;
  font-size: 10px;
  color: var(--color-muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.dialog-hint {
  margin: 0 0 12px;
  font-size: 11.5px;
  line-height: 1.65;
  color: var(--color-muted);
}

/* 设置任务量弹窗里的实时预估 */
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
  transition: opacity 160ms ease;
}

.task-preview-date.is-empty {
  font-family: var(--font-sans);
  font-size: 11.5px;
  font-weight: 400;
  color: var(--color-muted);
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

.task-preview-diff {
  margin: 7px 0 0;
  padding-top: 7px;
  border-top: 1px dashed var(--color-line);
  font-size: 10.5px;
  color: var(--color-muted);
}

.task-preview.is-done {
  border-color: color-mix(in srgb, var(--color-accent) 28%, var(--color-line));
  background: linear-gradient(
    168deg,
    color-mix(in srgb, var(--color-accent) 8%, var(--color-surface)),
    var(--color-surface)
  );
}

.task-preview.is-done .task-preview-date {
  color: color-mix(in srgb, var(--color-accent) 78%, var(--color-ink));
}

:deep(.n-form-item) {
  margin-bottom: 14px;
}

@media (max-width: 1040px) {
  .words-page {
    padding: 20px 20px 26px;
  }
}
</style>
