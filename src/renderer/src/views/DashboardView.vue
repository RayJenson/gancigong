<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import type { Component } from 'vue'
import { useRouter } from 'vue-router'
import { NButton, NDropdown, NIcon, NModal, useDialog, useMessage } from 'naive-ui'
import type { DropdownOption } from 'naive-ui'
import {
  AlertCircleOutline,
  AnalyticsOutline,
  ArrowForwardOutline,
  BarChartOutline,
  BarbellOutline,
  BookOutline,
  BuildOutline,
  CalendarOutline,
  CheckmarkCircle,
  ChevronDownOutline,
  CreateOutline,
  LayersOutline,
  LibraryOutline,
  NotificationsOutline,
  AddOutline,
  TimeOutline,
  TrophyOutline,
} from '@vicons/ionicons5'
import catArt from '@renderer/assets/cat-reading.png'
import { useAppStore } from '@renderer/stores/app'
import { formatCountdown, toHHMM } from '@shared/time'
import type { ListInfo, PracticeScope } from '@shared/types'

const store = useAppStore()
const router = useRouter()
const message = useMessage()
const dialog = useDialog()
const lists = ref<ListInfo[]>([])
const now = ref(Date.now())
const startingReview = ref(false)
const showPractice = ref(false)
const practiceScope = ref<PracticeScope>('dueToday')
const scopeCounts = ref<Record<string, number>>({})
const countsLoading = ref(false)
let ticker: number | undefined
let unsubscribe: (() => void) | null = null

interface PracticeScopeMeta {
  id: PracticeScope
  name: string
  desc: string
  icon: Component
}

const PRACTICE_SCOPES: PracticeScopeMeta[] = [
  { id: 'dueToday', name: '今日要复习', desc: '今天到期和已经到期的单词', icon: TimeOutline },
  { id: 'learnedToday', name: '今日新学的单词', desc: '今天第一次学习的单词', icon: CheckmarkCircle },
  { id: 'wrong', name: '打错过', desc: '累计答错过的单词，错得多的排前面', icon: AlertCircleOutline },
  { id: 'learned', name: '已经学过', desc: '进入过学习或复习的单词', icon: LibraryOutline },
  { id: 'all', name: '全部单词', desc: '词库里所有带释义的单词', icon: LayersOutline },
]

const REASON_LABEL: Record<string, string> = {
  scheduled: '按计划提醒',
  delayed: '已延后',
  out_of_words: '暂时没有待学单词',
  no_due: '暂无待复习单词',
  paused: '不在复习时段',
  learning: '学习中 · 提醒已暂停',
  idle: '调度未启动',
}

const statusLabel: Record<string, string> = {
  done: '已完成',
  aborted: '中断',
  skipped: '跳过',
  open: '进行中',
}

const dash = computed(() => store.dashboard)
const listMenuOptions = computed<DropdownOption[]>(() => [
  { label: '全部词库', key: 0 },
  ...lists.value.map((l) => ({ label: `${l.name}（${l.wordCount}）`, key: l.id })),
])
const activeName = computed(() => dash.value?.activeListName || '全部词库')
const greeting = computed(() => {
  const hour = new Date(now.value).getHours()
  if (hour < 6) return '夜深了'
  if (hour < 12) return '早上好'
  if (hour < 18) return '下午好'
  return '晚上好'
})
const dateText = computed(() => {
  const d = new Date(now.value)
  return `${d.getMonth() + 1}月${d.getDate()}日`
})
const weekdayText = computed(() =>
  new Date(now.value).toLocaleDateString('zh-CN', { weekday: 'long' })
)
const nextAt = computed(() => dash.value?.nextFireAt ?? null)
const nextCountdown = computed(() => (nextAt.value === null ? '' : formatCountdown(nextAt.value, now.value)))
const nextReason = computed(
  () => REASON_LABEL[dash.value?.nextFireReason ?? 'idle'] ?? '未排程'
)
const masteredPct = computed(() => {
  const d = dash.value
  if (!d || d.totalWords === 0) return 0
  return Math.min(100, Math.round((d.mastered / d.totalWords) * 100))
})
const delayPips = computed(() => {
  const d = dash.value
  if (!d) return []
  return Array.from({ length: d.delayQuota }, (_, i) => i < d.delayQuota - d.delayUsed)
})
const canLearn = computed(() => (dash.value?.totalWords ?? 0) > 0 && (dash.value?.fresh ?? 0) > 0)
const dailyTarget = computed(() => dash.value?.dailyNewWords ?? 0)
const newToday = computed(() => dash.value?.newToday ?? 0)
const targetDone = computed(() => dailyTarget.value > 0 && newToday.value >= dailyTarget.value)
/** 加练一批的数量，与后端单轮上限对齐 */
const EXTRA_BATCH = 10
const extraCount = computed(() => Math.min(EXTRA_BATCH, dash.value?.fresh ?? 0))
const newWordsCleared = computed(() => (dash.value?.fresh ?? 0) === 0)
const showReviewCta = computed(
  () => (targetDone.value || newWordsCleared.value) && (dash.value?.reviewDue ?? 0) > 0
)
const heroCopy = computed(() => {
  const d = dash.value
  if (!d) return ''
  if (d.totalWords === 0) return '这本词书还是空的，先导入词表或切换词书'
  if (targetDone.value) {
    return d.fresh > 0
      ? `每日目标 ${d.dailyNewWords} 个已完成，学得动就再来一批`
      : '今天的新词已经学完，去复习巩固记忆'
  }
  if (d.fresh === 0) return '词库里的新词已经学完，去复习巩固记忆'
  return `每日新词目标 ${d.dailyNewWords} 个 · 今日已学 ${d.newToday} 个`
})
const heroCta = computed(() => {
  const d = dash.value
  if (!d) return ''
  if (d.totalWords === 0) return '去导入词表'
  if (d.fresh === 0) return '新词已学完'
  return targetDone.value ? `再学习 ${extraCount.value} 个新单词` : '开始背单词'
})
const reviewHeadline = computed(() => {
  if ((dash.value?.reviewDue ?? 0) === 0) return '—'
  return nextAt.value === null ? '现在' : toHHMM(nextAt.value)
})
const reviewNote = computed(() => {
  if ((dash.value?.reviewDue ?? 0) === 0) {
    return nextAt.value ? `暂无待复习单词 · 下次 ${toHHMM(nextAt.value)}` : '暂无待复习单词'
  }
  return nextAt.value ? `${nextCountdown.value} · ${nextReason.value}` : nextReason.value
})

onMounted(async () => {
  ticker = window.setInterval(() => {
    now.value = Date.now()
  }, 1000)
  await reloadLists()
  unsubscribe = window.ganci.onDataChanged(() => {
    void reloadLists()
  })
})

onBeforeUnmount(() => {
  if (ticker) clearInterval(ticker)
  unsubscribe?.()
})

async function reloadLists(): Promise<void> {
  try {
    lists.value = await window.ganci.listsList()
  } catch {
    /* 词库没读到不阻塞首页 */
  }
}

async function switchList(value: number): Promise<void> {
  await store.save({ activeListId: value || null })
}

function onListSelect(key: string | number): void {
  void switchList(Number(key))
}

async function startReview(): Promise<void> {
  startingReview.value = true
  try {
    const result = await window.ganci.reviewStartNow('due')
    if (!result.ok) {
      if (result.reason === 'already_running') {
        message.info('已经有一轮在进行了')
      } else {
        message.warning('现在没有到期的单词，稍后调度器会提醒你')
      }
    }
  } catch (err) {
    message.error(err instanceof Error ? err.message : '启动失败')
  } finally {
    startingReview.value = false
    void store.refreshDashboard()
  }
}

const selectedScopeCount = computed(() => scopeCounts.value[practiceScope.value] ?? 0)

const practiceHint = computed(() => {
  if (countsLoading.value) return '正在统计各范围的单词…'
  if (selectedScopeCount.value === 0) return '这个范围还没有单词，换一个试试'
  return `本轮最多抽 ${Math.min(20, selectedScopeCount.value)} 个词 · 不计入复习进度`
})

async function openPractice(): Promise<void> {
  showPractice.value = true
  countsLoading.value = true
  scopeCounts.value = {}
  try {
    const listId = store.settings.activeListId ?? null
    const results = await Promise.all(
      PRACTICE_SCOPES.map((scope) => window.ganci.wordsList({ listId, scope: scope.id, limit: 1 }))
    )
    const next: Record<string, number> = {}
    PRACTICE_SCOPES.forEach((scope, i) => {
      next[scope.id] = results[i].total
    })
    scopeCounts.value = next
    const first = PRACTICE_SCOPES.find((scope) => (next[scope.id] ?? 0) > 0)
    if (first) practiceScope.value = first.id
  } catch (err) {
    message.error(err instanceof Error ? err.message : '读取练习范围失败')
  } finally {
    countsLoading.value = false
  }
}

function startPractice(): void {
  if (selectedScopeCount.value === 0) return
  showPractice.value = false
  void router.push({ path: '/practice', query: { scope: practiceScope.value } })
}

const NUDGE_KEY = 'ganci.review-first-nudge'

function dayKey(): string {
  const d = new Date()
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`
}

/** 每天第一次点「学新词」时，若还有到期未复习的词，先劝一轮 */
function goPrimary(): void {
  const d = dash.value
  if (!d) return
  if (d.totalWords === 0) {
    router.push('/words')
    return
  }
  if (!canLearn.value) return
  const target = targetDone.value ? '/learn?extra=1' : '/learn'
  const proceed = () => router.push(target)
  if (d.fresh > 0 && d.dueToday > 0 && localStorage.getItem(NUDGE_KEY) !== dayKey()) {
    localStorage.setItem(NUDGE_KEY, dayKey())
    dialog.warning({
      title: `今日还有 ${d.dueToday} 个单词未复习`,
      content: '先按遗忘曲线把到期的旧词复习一遍，再学新词记得更牢；也可以先学新词，回头再补复习。',
      positiveText: '去复习',
      negativeText: '先学新词',
      maskClosable: false,
      onPositiveClick: () => {
        void startReview()
      },
      onNegativeClick: proceed,
    })
    return
  }
  proceed()
}
</script>

<template>
  <div v-if="!dash" class="p-6 text-muted">加载中…</div>

  <div v-else class="dash">
    <header class="dash-head">
      <div class="head-main">
        <div class="date-row">
          <n-icon :component="CalendarOutline" :size="14" />
          {{ dateText }} {{ weekdayText }}
        </div>
        <h1 class="greeting"><span class="hand"> {{ greeting }}</span></h1>
        <p class="subline">
          今天也要加油学习哦
          <span class="spark" aria-hidden="true">
            <svg viewBox="0 0 24 24"><path d="M12 2l2.4 6.1L21 10l-6.6 1.9L12 18l-2.4-6.1L3 10l6.6-1.9z" /></svg>
          </span>
        </p>
      </div>

      <div class="head-actions">
        <n-dropdown
          trigger="click"
          placement="bottom-end"
          :options="listMenuOptions"
          @select="onListSelect"
        >
          <button class="pill pill-list" type="button" aria-label="切换词书">
            <svg class="crown" viewBox="0 0 24 24" aria-hidden="true">
              <path d="M4 8l3.5 3L12 5l4.5 6L20 8l-1.4 9.5H5.4z" />
            </svg>
            <span class="pill-name">{{ activeName }}</span>
            <span class="pill-count">（{{ dash.totalWords }} 词）</span>
            <n-icon :component="ChevronDownOutline" :size="13" class="pill-arrow" />
          </button>
        </n-dropdown>
        <button class="pill pill-add" type="button" @click="router.push('/words')">
          <n-icon :component="AddOutline" :size="16" />
          添加词库
        </button>
      </div>
    </header>

    <section class="hero">
      <div class="hero-main">
        <div class="hero-meta">
          <span class="meta-item">
            <n-icon :component="BookOutline" :size="14" />
            今日新词
          </span>
          <span class="meta-sep" />
          <span class="meta-list">{{ activeName }}</span>
          <span class="goal" :class="{ done: targetDone }">
            <svg viewBox="0 0 24 24" aria-hidden="true">
              <circle cx="12" cy="12" r="8" /><circle cx="12" cy="12" r="3" />
            </svg>
            今日 {{ dash.newToday }} / {{ dash.dailyNewWords }}
          </span>
        </div>
        <div class="hero-count">
          <b>{{ dash.fresh }}</b>
          <span>个新词</span>
        </div>
        <p class="hero-copy">{{ heroCopy }}</p>
        <div class="hero-actions">
          <button class="btn btn-primary" :disabled="!canLearn && dash.totalWords > 0" @click="goPrimary">
            {{ heroCta }}
            <n-icon :component="ArrowForwardOutline" :size="16" />
          </button>
          <button v-if="showReviewCta" class="btn btn-secondary" :disabled="startingReview" @click="startReview">
            {{ startingReview ? '启动中…' : `去复习 ${dash.reviewDue} 个单词` }}
          </button>
          <button v-else class="btn btn-secondary" @click="router.push('/words')">
            <n-icon :component="BookOutline" :size="15" />
            管理词库
          </button>
        </div>
      </div>

      <div class="hero-art" aria-hidden="true">
        <!-- 在复习的猫：整套规范里唯一允许卖萌的地方 -->
        <img class="hero-cat" :src="catArt" alt="" draggable="false" />
      </div>

      <div class="hero-stats">
        <div class="stat-row">
          <n-icon :component="CalendarOutline" :size="15" class="ico ico-blue" />
          <span>今日已学</span>
          <b>{{ dash.wordsToday }}<em>词</em></b>
        </div>
        <div class="stat-row">
          <n-icon :component="CheckmarkCircle" :size="15" class="ico ico-green" />
          <span>完成轮次</span>
          <b>{{ dash.roundsToday }}<em>轮</em></b>
        </div>
        <div class="stat-row">
          <n-icon :component="TrophyOutline" :size="15" class="ico ico-amber" />
          <span>已掌握</span>
          <b>{{ dash.mastered }}<em>词</em></b>
        </div>
        <div class="progress-row">
          <div class="progress-head">
            <span class="progress-label">
              <n-icon :component="BarChartOutline" :size="15" class="ico ico-blue" />
              掌握进度
            </span>
            <span class="progress-num">{{ dash.mastered }} / {{ dash.totalWords }}</span>
          </div>
          <div class="track">
            <div class="fill" :style="{ width: `${masteredPct}%` }" />
          </div>
        </div>
      </div>
    </section>

    <section class="grid-row">
      <div class="card review-card">
        <div class="card-head">
          <n-icon :component="BookOutline" :size="16" class="head-ico" />
          <span>复习节奏</span>
          <span class="tag" :class="{ 'is-due': dash.reviewDue > 0 }">
            {{ dash.reviewDue > 0 ? `待复习 ${dash.reviewDue}` : '暂无到期' }}
          </span>
        </div>

        <div class="review-body">
          <div>
            <div class="review-big">
              <span class="review-clock">{{ reviewHeadline }}</span>
            </div>
            <div class="review-note">{{ reviewNote }}</div>
          </div>
          <svg class="review-art" viewBox="0 0 100 92" aria-hidden="true">
            <rect x="12" y="16" width="76" height="64" rx="14" fill="#F3F6FF" stroke="#CFD9FB" stroke-width="2.4" />
            <path d="M12 34h76" stroke="#CFD9FB" stroke-width="2.4" />
            <path d="M30 10v12M70 10v12" stroke="#A9BAF2" stroke-width="3.4" stroke-linecap="round" />
            <circle cx="37" cy="52" r="4.4" fill="#E7ECFF" />
            <circle cx="50" cy="52" r="4.4" fill="#E7ECFF" />
            <path d="M37 52v10M37 62h10" stroke="#D6DFF8" stroke-width="2" stroke-linecap="round" />
            <rect x="60" y="46" width="14" height="16" rx="5" fill="#FFF3DC" />
          </svg>
        </div>

        <div class="review-foot">
          <div class="due">
            <span class="foot-label">今日待复习</span>
            <div class="due-num">{{ dash.dueToday }}<em>词</em></div>
          </div>
          <div class="delay">
            <span class="foot-label">延后余量</span>
            <div class="pips">
              <i v-for="(filled, i) in delayPips" :key="i" :class="{ on: filled }" />
            </div>
            <span class="delay-note">剩 {{ dash.delayQuota - dash.delayUsed }}/{{ dash.delayQuota }} · 每次 {{ dash.delayMinutes }} 分钟</span>
          </div>
        </div>

        <button
          v-if="dash.reviewDue > 0"
          class="review-link"
          type="button"
          :disabled="startingReview"
          @click="startReview"
        >
          {{ startingReview ? '启动中…' : '立即复习 →' }}
        </button>
      </div>

      <button class="card wrong-card" type="button" @click="router.push('/wrongs')">
        <div class="card-head">
          <n-icon :component="NotificationsOutline" :size="16" class="head-ico pink" />
          <span class="pink-ink">错词本</span>
          <span v-if="dash.wrongToday > 0" class="count">{{ dash.wrongToday }}</span>
        </div>
        <div class="wrong-count">{{ dash.wrongTotal }}</div>
        <div class="wrong-copy">
          {{ dash.wrongTotal > 0 ? `今日答错 ${dash.wrongToday} 个 · 只有手动移出才会消失` : '还没答错过，保持住' }}
        </div>
        <span class="wrong-link">
          查看错词本
          <n-icon :component="ArrowForwardOutline" :size="13" />
        </span>
        <svg class="wrong-art" viewBox="0 0 100 84" aria-hidden="true">
          <rect x="26" y="20" width="52" height="44" rx="10" fill="#FFDCE7" transform="rotate(-8 52 42)" />
          <rect x="34" y="16" width="52" height="44" rx="10" fill="#FFE9F0" stroke="#FFC9DA" stroke-width="2" transform="rotate(6 60 38)" />
          <path d="M64 34l2.6 6 6 .8-4.4 4.1 1.1 6-5.3-2.9-5.3 2.9 1.1-6-4.4-4.1 6-.8z" fill="#F06B91" opacity=".5" transform="rotate(6 60 38)" />
        </svg>
      </button>

      <div class="card tools-card">
        <div class="card-head">
          <n-icon :component="BuildOutline" :size="16" class="head-ico" />
          <span>工具</span>
        </div>
        <button class="tool-row" type="button" @click="router.push('/words')">
          <n-icon :component="LibraryOutline" :size="15" class="tool-ico" />
          <span class="tool-name">词库</span>
          <span class="tool-meta">{{ lists.length }} 个词表</span>
          <span class="tool-arrow">›</span>
        </button>
        <button class="tool-row" type="button" @click="openPractice">
          <n-icon :component="CreateOutline" :size="15" class="tool-ico" />
          <span class="tool-name">打字练习</span>
          <span class="tool-meta">不计进度</span>
          <span class="tool-arrow">›</span>
        </button>
        <button class="tool-row" type="button" @click="router.push('/reinforce')">
          <n-icon :component="BarbellOutline" :size="15" class="tool-ico amber" />
          <span class="tool-name">练习巩固</span>
          <span class="tool-meta">5 种练法</span>
          <span class="tool-arrow">›</span>
        </button>
        <button class="tool-row" type="button" @click="router.push('/stats')">
          <n-icon :component="AnalyticsOutline" :size="15" class="tool-ico" />
          <span class="tool-name">学习统计</span>
          <span class="tool-meta">近 7 天数</span>
          <span class="tool-arrow">›</span>
        </button>
        <div class="tools-foot">待补充释义 {{ dash.needMeaning }} 条</div>
      </div>
    </section>

    <section class="card rounds-card">
      <div class="card-head">
        <n-icon :component="BarChartOutline" :size="16" class="head-ico" />
        <span>最近几轮</span>
        <button class="text-link" type="button" @click="router.push('/stats')">全部统计 →</button>
      </div>
      <div v-if="dash.recentRounds.length" class="rounds">
        <div class="rounds-head">
          <span>时间</span>
          <span>完成</span>
          <span>正确率</span>
          <span>状态</span>
        </div>
        <div v-for="r in dash.recentRounds.slice(0, 4)" :key="r.id" class="round-row">
          <span class="num-display">{{ toHHMM(r.plannedAt) }}</span>
          <span class="num-display">{{ r.rated }}/{{ r.planned }}</span>
          <span class="num-display">{{ r.knowRate === null ? '—' : `${r.knowRate}%` }}</span>
          <span class="round-status" :class="`is-${r.status}`">{{ statusLabel[r.status] ?? r.status }}</span>
        </div>
      </div>
      <div v-else class="rounds-empty">还没有完成过复习，先背一轮新词吧</div>
    </section>

    <n-modal
      v-model:show="showPractice"
      preset="card"
      title="打字练习"
      style="width: 540px; max-width: calc(100vw - 40px)"
    >
      <p class="scope-hint">选一个范围，逐个敲出单词；打错的字母会标红。</p>
      <div class="scope-list" role="radiogroup" aria-label="练习范围">
        <button
          v-for="scope in PRACTICE_SCOPES"
          :key="scope.id"
          type="button"
          role="radio"
          class="scope-card"
          :class="{ 'is-active': practiceScope === scope.id, 'is-wrong': scope.id === 'wrong' }"
          :aria-checked="practiceScope === scope.id"
          :disabled="!countsLoading && (scopeCounts[scope.id] ?? 0) === 0"
          @click="practiceScope = scope.id"
        >
          <span class="scope-ico">
            <n-icon :component="scope.icon" :size="16" />
          </span>
          <span class="scope-body">
            <span class="scope-name">{{ scope.name }}</span>
            <span class="scope-desc">{{ scope.desc }}</span>
          </span>
          <span class="scope-count">{{ countsLoading ? '…' : `${scopeCounts[scope.id] ?? 0} 词` }}</span>
          <span class="scope-radio" aria-hidden="true" />
        </button>
      </div>
      <template #footer>
        <div class="pm-foot">
          <span class="pm-hint">{{ practiceHint }}</span>
          <div class="pm-actions">
            <n-button @click="showPractice = false">取消</n-button>
            <n-button
              type="primary"
              :disabled="countsLoading || selectedScopeCount === 0"
              @click="startPractice"
            >
              开始练习
            </n-button>
          </div>
        </div>
      </template>
    </n-modal>
  </div>
</template>

<style scoped>
.dash {
  margin: 0 auto;
  max-width: 1180px;
  padding: 14px 32px 36px;
}

/* ---------- 问候区 ---------- */
.dash-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 24px;
  margin-bottom: 12px;
}

.date-row {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 12px;
  color: var(--muted-ink);
}

.greeting {
  margin: 6px 0 0;
  font-size: 30px;
  font-weight: 800;
  line-height: 1.2;
  letter-spacing: -0.03em;
  color: var(--ink);
}

/* 粉色手绘下划线：全页唯一一处笔画装饰 */
.hand {
  position: relative;
  display: inline-block;
  padding-right: 10px;
}

.hand::after {
  content: '';
  position: absolute;
  left: 7px;
  right: -8px;
  bottom: -8px;
  height: 9px;
  background: url("data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 200 12' preserveAspectRatio='none'><path d='M2 8 Q 50 2 100 7 T 198 5' fill='none' stroke='%23F06B91' stroke-width='5' stroke-linecap='round'/></svg>") no-repeat center / 100% 100%;
  opacity: 0.55;
  pointer-events: none;
}

.subline {
  display: flex;
  align-items: center;
  gap: 6px;
  margin: 7px 0 0;
  font-size: 13px;
  color: var(--ink-2);
}

.spark svg {
  height: 14px;
  width: 14px;
  fill: var(--amber);
}

.head-actions {
  display: flex;
  align-items: center;
  gap: 10px;
  padding-top: 8px;
}

.pill {
  display: inline-flex;
  height: 36px;
  align-items: center;
  gap: 7px;
  border: 1px solid var(--line-strong);
  border-radius: var(--r-pill);
  background: var(--surface);
  padding: 0 14px;
  font-size: 12.5px;
  font-weight: 600;
  color: var(--ink-2);
  cursor: pointer;
  white-space: nowrap;
  box-shadow: var(--sh-xs);
  transition:
    border-color var(--t-fast) var(--ease),
    color var(--t-fast) var(--ease),
    background var(--t-fast) var(--ease);
}

.pill:hover {
  border-color: var(--primary-line);
  background: var(--soft);
  color: var(--primary);
}

.pill:focus-visible {
  outline: 3px solid color-mix(in srgb, var(--primary) 32%, transparent);
  outline-offset: 2px;
}

.crown {
  height: 15px;
  width: 15px;
  flex: none;
  fill: var(--amber);
}

.pill-name {
  max-width: 190px;
  overflow: hidden;
  text-overflow: ellipsis;
}

.pill-count {
  font-weight: 500;
  color: var(--muted-ink);
  font-variant-numeric: tabular-nums;
}

.pill-arrow {
  color: var(--muted);
}

.pill-add {
  color: var(--ink);
}

/* ---------- 主数据卡 ---------- */
.hero {
  position: relative;
  display: grid;
  grid-template-columns: minmax(0, 1fr) 278px 236px;
  align-items: center;
  overflow: visible;
  border: 1px solid var(--primary-line);
  border-radius: var(--r-xl);
  background: linear-gradient(150deg, var(--soft-blue) 0%, var(--soft-lav) 100%);
  padding: 18px 24px;
  box-shadow: var(--sh-xs);
}

.hero-main {
  min-width: 0;
}

.hero-meta {
  display: flex;
  align-items: center;
  gap: 9px;
  font-size: 11.5px;
  color: var(--muted-ink);
}

.meta-item {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  font-weight: 600;
  color: var(--ink-2);
  white-space: nowrap;
}

.meta-item :deep(svg) {
  color: var(--primary);
}

.meta-sep {
  height: 12px;
  width: 1px;
  flex: none;
  background: var(--line-strong);
}

.meta-list {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-weight: 500;
  color: var(--ink-2);
}

.goal {
  display: inline-flex;
  height: 24px;
  flex: none;
  align-items: center;
  gap: 5px;
  margin-left: auto;
  border: 1px solid var(--primary-line);
  border-radius: var(--r-pill);
  background: color-mix(in srgb, var(--surface) 60%, transparent);
  padding: 0 9px;
  font-size: 10.5px;
  font-weight: 600;
  color: var(--primary);
  font-variant-numeric: tabular-nums;
}

.goal svg {
  height: 11px;
  width: 11px;
  fill: none;
  stroke: currentColor;
  stroke-width: 2;
}

.goal.done {
  border-color: color-mix(in srgb, var(--green) 34%, var(--surface));
  background: var(--green-soft);
  color: var(--green-ink);
}

.hero-count {
  display: flex;
  align-items: baseline;
  gap: 8px;
  margin-top: 8px;
}

.hero-count b {
  font-size: 60px;
  font-weight: 800;
  line-height: 1;
  letter-spacing: -0.045em;
  color: var(--ink);
  font-variant-numeric: tabular-nums;
}

.hero-count span {
  font-size: 15px;
  font-weight: 600;
  color: var(--ink-2);
}

.hero-copy {
  margin: 9px 0 0;
  font-size: 12.5px;
  line-height: 1.6;
  color: var(--muted-ink);
}

.hero-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 10px;
  margin-top: 16px;
}

.btn {
  display: inline-flex;
  height: 40px;
  align-items: center;
  justify-content: center;
  gap: 7px;
  border: 1px solid transparent;
  border-radius: var(--r-sm);
  padding: 0 18px;
  font-size: 13.5px;
  font-weight: 600;
  white-space: nowrap;
  cursor: pointer;
  transition:
    background var(--t-fast) var(--ease),
    border-color var(--t-fast) var(--ease),
    box-shadow var(--t-fast) var(--ease),
    transform var(--t-fast) var(--ease),
    color var(--t-fast) var(--ease);
}

.btn-primary {
  background: linear-gradient(135deg, color-mix(in srgb, var(--brand) 90%, #000) 0%, var(--brand-press) 100%);
  color: var(--on-brand);
  box-shadow: var(--sh-primary);
}

.btn-primary:hover:not(:disabled) {
  transform: translateY(-1px);
  box-shadow: 0 10px 26px color-mix(in srgb, var(--brand) 30%, transparent);
}

.btn-primary:active:not(:disabled) {
  transform: translateY(0);
  box-shadow: 0 4px 12px color-mix(in srgb, var(--brand) 24%, transparent);
}

.btn-primary:disabled {
  opacity: 0.42;
  cursor: not-allowed;
  box-shadow: none;
  transform: none;
}

.btn-secondary {
  border-color: var(--line-strong);
  background: var(--surface);
  color: var(--ink);
  box-shadow: var(--sh-xs);
}

.btn-secondary:hover:not(:disabled) {
  border-color: var(--primary-line);
  background: var(--soft);
  color: var(--primary);
}

.btn-secondary:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}

.hero-art {
  position: relative;
  align-self: end;
  height: 0;
  pointer-events: none;
}

/* 猫从卡片顶边“长”出去一截：绝对定位不撑高卡片，底部贴住内容区下沿 */
.hero-cat {
  position: absolute;
  bottom: 0;
  left: 50%;
  display: block;
  width: auto;
  height: 236px;
  max-width: none;
  transform: translateX(-50%);
  object-fit: contain;
  user-select: none;
}

.hero-stats {
  display: flex;
  flex-direction: column;
  gap: 3px;
  border-left: 1px solid var(--primary-line);
  padding-left: 24px;
}

.stat-row {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 3px 0;
  font-size: 12px;
  color: var(--ink-2);
}

.ico {
  flex: none;
}

.ico-blue {
  color: var(--primary);
}

.ico-green {
  color: var(--green);
}

.ico-amber {
  color: var(--amber);
}

.stat-row b {
  margin-left: auto;
  font-size: 18px;
  font-weight: 800;
  letter-spacing: -0.02em;
  color: var(--ink);
  font-variant-numeric: tabular-nums;
}

.stat-row em {
  margin-left: 3px;
  font-size: 11px;
  font-style: normal;
  font-weight: 500;
  color: var(--muted-ink);
  letter-spacing: 0;
}

.progress-row {
  margin-top: 9px;
}

.progress-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  font-size: 11.5px;
  color: var(--ink-2);
}

.progress-label {
  display: inline-flex;
  align-items: center;
  gap: 8px;
}

.progress-num {
  font-weight: 600;
  color: var(--ink);
  font-variant-numeric: tabular-nums;
}

.track {
  height: 6px;
  margin-top: 6px;
  overflow: hidden;
  border-radius: var(--r-pill);
  background: var(--primary-line);
}

.fill {
  height: 100%;
  border-radius: var(--r-pill);
  background: linear-gradient(90deg, color-mix(in srgb, var(--brand) 62%, #fff), var(--brand));
  transition: width 300ms var(--ease);
}

/* ---------- 三张卡 ---------- */
.grid-row {
  display: grid;
  grid-template-columns: minmax(0, 1.15fr) minmax(0, 1fr) minmax(0, 0.88fr);
  gap: 16px;
  margin-top: 16px;
}

.card {
  position: relative;
  overflow: hidden;
  border: 1px solid var(--line);
  border-radius: var(--r-lg);
  background: var(--surface);
  padding: 15px 17px;
  box-shadow: var(--sh-xs);
}

.card-head {
  display: flex;
  align-items: center;
  gap: 7px;
  font-size: 13px;
  font-weight: 700;
  color: var(--ink);
}

.head-ico {
  flex: none;
  color: var(--primary);
}

.head-ico.pink {
  color: var(--pink);
}

.tag {
  display: inline-flex;
  height: 22px;
  align-items: center;
  margin-left: auto;
  border: 1px solid var(--primary-line);
  border-radius: var(--r-pill);
  background: var(--primary-soft);
  padding: 0 9px;
  font-size: 10.5px;
  font-weight: 600;
  color: var(--primary);
  white-space: nowrap;
}

.tag.is-due {
  border-color: color-mix(in srgb, var(--pink) 30%, var(--surface));
  background: var(--pink-soft);
  color: var(--pink-ink);
}

/* 复习节奏 */
.review-card {
  display: flex;
  flex-direction: column;
}

.review-body {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  margin-top: 10px;
}

.review-big {
  display: flex;
  align-items: baseline;
  gap: 8px;
}

.review-clock {
  font-size: 32px;
  font-weight: 800;
  line-height: 1.05;
  letter-spacing: -0.04em;
  color: var(--ink);
  font-variant-numeric: tabular-nums;
}

.review-note {
  margin-top: 5px;
  font-size: 11.5px;
  color: var(--muted-ink);
}

.review-art {
  height: 66px;
  width: 72px;
  flex: none;
  opacity: 0.9;
}

.review-foot {
  display: flex;
  align-items: flex-end;
  justify-content: space-between;
  gap: 12px;
  margin-top: auto;
  padding-top: 10px;
  border-top: 1px dashed var(--line);
}

.foot-label {
  display: block;
  font-size: 10.5px;
  color: var(--muted-ink);
}

.due-num {
  margin-top: 2px;
  font-size: 23px;
  font-weight: 800;
  line-height: 1.1;
  letter-spacing: -0.03em;
  color: var(--ink);
  font-variant-numeric: tabular-nums;
}

.due-num em {
  margin-left: 3px;
  font-size: 10.5px;
  font-style: normal;
  font-weight: 500;
  color: var(--muted-ink);
  letter-spacing: 0;
}

.delay {
  text-align: right;
}

.pips {
  display: flex;
  justify-content: flex-end;
  gap: 4px;
  margin-top: 6px;
}

.pips i {
  height: 4px;
  width: 13px;
  border-radius: 2px;
  background: var(--line);
}

.pips i.on {
  background: var(--primary);
}

.delay-note {
  display: block;
  margin-top: 5px;
  font-size: 10px;
  color: var(--muted-ink);
}

.review-link {
  align-self: flex-end;
  margin-top: 8px;
  border: 0;
  background: transparent;
  padding: 0;
  font-size: 11px;
  font-weight: 600;
  color: var(--primary);
  cursor: pointer;
}

.review-link:hover {
  color: var(--primary-hover);
}

.review-link:disabled {
  color: var(--muted-2);
  cursor: default;
}

/* 错词本 */
.wrong-card {
  display: flex;
  flex-direction: column;
  align-items: stretch;
  border-color: color-mix(in srgb, var(--pink) 34%, var(--surface));
  background: var(--soft-pink);
  text-align: left;
  font: inherit;
  cursor: pointer;
  transition:
    transform var(--t-base) var(--ease),
    box-shadow var(--t-base) var(--ease),
    border-color var(--t-base) var(--ease);
}

.wrong-card:hover {
  transform: translateY(-2px);
  border-color: #FFC4D7;
  box-shadow: var(--sh-sm);
}

.wrong-card:focus-visible {
  outline: 3px solid color-mix(in srgb, var(--pink) 30%, transparent);
  outline-offset: 2px;
}

.pink-ink {
  color: var(--pink-ink);
}

.count {
  display: inline-grid;
  min-width: 18px;
  height: 18px;
  place-items: center;
  margin-left: auto;
  border-radius: var(--r-pill);
  background: var(--pink);
  padding: 0 5px;
  font-size: 10px;
  font-weight: 700;
  color: #fff;
  font-variant-numeric: tabular-nums;
}

.wrong-count {
  position: relative;
  z-index: 1;
  margin-top: 8px;
  font-size: 38px;
  font-weight: 800;
  line-height: 1.05;
  letter-spacing: -0.04em;
  color: var(--pink-ink);
  font-variant-numeric: tabular-nums;
}

.wrong-copy {
  position: relative;
  z-index: 1;
  margin-top: 5px;
  max-width: 88%;
  font-size: 11px;
  line-height: 1.5;
  color: var(--ink-2);
}

.wrong-link {
  position: relative;
  z-index: 1;
  display: inline-flex;
  align-self: flex-start;
  align-items: center;
  gap: 4px;
  margin-top: auto;
  border-radius: var(--r-pill);
  background: var(--pink-soft);
  padding: 5px 11px;
  font-size: 11px;
  font-weight: 700;
  color: var(--pink-ink);
}

.wrong-art {
  position: absolute;
  right: -6px;
  top: 42px;
  height: 78px;
  width: 92px;
  opacity: 0.85;
  pointer-events: none;
}

/* 工具 */
.tools-card {
  display: flex;
  flex-direction: column;
}

.tool-row {
  display: flex;
  height: 31px;
  align-items: center;
  gap: 7px;
  border: 0;
  background: transparent;
  padding: 0;
  font-size: 12px;
  color: var(--ink);
  text-align: left;
  cursor: pointer;
}

.tool-row:first-of-type {
  margin-top: 6px;
}

.tool-ico {
  flex: none;
  color: var(--primary);
  opacity: 0.92;
}

.tool-ico.amber {
  color: var(--amber);
}

.tool-name {
  font-weight: 500;
}

.tool-meta {
  margin-left: auto;
  font-size: 10.5px;
  color: var(--muted-ink);
}

.tool-arrow {
  font-size: 13px;
  line-height: 1;
  color: var(--muted-2);
}

.tool-row:hover .tool-name {
  color: var(--primary);
}

.tool-row:hover .tool-arrow {
  color: var(--primary);
}

.tool-row:focus-visible {
  outline: 3px solid color-mix(in srgb, var(--primary) 30%, transparent);
  outline-offset: 2px;
  border-radius: 6px;
}

.tools-foot {
  margin-top: auto;
  padding-top: 8px;
  border-top: 1px dashed var(--line);
  font-size: 10.5px;
  color: var(--muted-ink);
}

/* ---------- 最近几轮 ---------- */
.rounds-card {
  margin-top: 16px;
}

.text-link {
  margin-left: auto;
  border: 0;
  background: transparent;
  padding: 0;
  font-size: 11px;
  color: var(--muted-ink);
  cursor: pointer;
  transition: color var(--t-fast) var(--ease);
}

.text-link:hover {
  color: var(--primary);
}

.rounds {
  margin-top: 8px;
}

.rounds-head,
.round-row {
  display: grid;
  grid-template-columns: 120px 160px 160px minmax(0, 1fr);
  align-items: center;
}

.rounds-head {
  border-bottom: 1px solid var(--line);
  padding: 6px 0;
  font-size: 10px;
  font-weight: 600;
  letter-spacing: 0.08em;
  color: var(--muted-2);
}

.rounds-head span:last-child {
  text-align: right;
}

.round-row {
  border-bottom: 1px solid var(--line);
  padding: 9px 0;
  font-size: 12.5px;
  color: var(--ink-2);
}

.round-row:last-child {
  border-bottom: 0;
}

.round-status {
  justify-self: end;
  border-radius: var(--r-pill);
  padding: 2px 9px;
  font-size: 10px;
  font-weight: 600;
  color: var(--muted-ink);
  background: var(--soft);
}

.round-status.is-done {
  background: var(--green-soft);
  color: var(--green-ink);
}

.round-status.is-aborted {
  background: var(--danger-soft);
  color: var(--danger-ink);
}

.round-status.is-skipped {
  background: var(--amber-soft);
  color: var(--amber-ink);
}

.round-status.is-open {
  background: var(--primary-soft);
  color: var(--primary);
}

.rounds-empty {
  padding: 18px 0 12px;
  font-size: 12px;
  color: var(--muted-ink);
}


/* ---------- 打字练习弹窗 ---------- */
.scope-hint {
  margin: -2px 0 14px;
  font-size: 12px;
  line-height: 1.6;
  color: var(--muted-ink);
}

.scope-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.scope-card {
  display: flex;
  align-items: center;
  gap: 12px;
  border: 1px solid var(--line);
  border-radius: var(--r-sm);
  background: var(--surface);
  padding: 10px 13px;
  text-align: left;
  cursor: pointer;
  transition:
    border-color var(--t-fast) var(--ease),
    background var(--t-fast) var(--ease),
    box-shadow var(--t-fast) var(--ease);
}

.scope-card:hover:not(:disabled) {
  border-color: var(--primary-line);
  background: var(--soft);
}

.scope-card.is-active {
  border-color: var(--primary);
  background: var(--primary-soft);
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--primary) 10%, transparent);
}

.scope-card:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}

.scope-card:focus-visible {
  outline: 3px solid color-mix(in srgb, var(--primary) 32%, transparent);
  outline-offset: 2px;
}

.scope-ico {
  display: grid;
  height: 32px;
  width: 32px;
  flex: none;
  place-items: center;
  border-radius: 9px;
  background: var(--primary-soft);
  color: var(--primary);
}

.scope-card.is-wrong .scope-ico {
  background: var(--pink-soft);
  color: var(--pink-ink);
}

.scope-body {
  display: flex;
  min-width: 0;
  flex: 1;
  flex-direction: column;
  gap: 2px;
}

.scope-name {
  font-size: 13px;
  font-weight: 600;
  line-height: 1.4;
  color: var(--ink);
}

.scope-desc {
  font-size: 11px;
  line-height: 1.5;
  color: var(--muted-ink);
}

.scope-count {
  flex: none;
  border: 1px solid var(--line);
  border-radius: var(--r-pill);
  background: var(--surface);
  padding: 2px 8px;
  font-size: 11px;
  font-variant-numeric: tabular-nums;
  color: var(--muted-ink);
  white-space: nowrap;
}

.scope-card.is-active .scope-count {
  border-color: var(--primary-line);
  color: var(--primary);
}

.scope-radio {
  display: grid;
  height: 16px;
  width: 16px;
  flex: none;
  place-items: center;
  border: 1.5px solid var(--line-ctl);
  border-radius: 50%;
  background: var(--surface);
  transition: border-color var(--t-fast) var(--ease);
}

.scope-card.is-active .scope-radio {
  border-color: var(--primary);
  background: var(--primary);
}

.scope-card.is-active .scope-radio::after {
  content: '';
  height: 6px;
  width: 6px;
  border-radius: 50%;
  background: #fff;
}

.pm-foot {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
}

.pm-hint {
  font-size: 11px;
  color: var(--muted-ink);
}

.pm-actions {
  display: flex;
  flex: none;
  gap: 8px;
}

/* ---------- 窄窗 ---------- */
@media (max-width: 1180px) {
  .hero {
    grid-template-columns: minmax(0, 1fr) 196px 206px;
    padding: 20px 22px;
  }

  .hero-count b {
    font-size: 52px;
  }

  /* 窄窗不再出血，回到常规布局，避免压到统计列 */
  .hero-art {
    position: static;
    display: grid;
    height: auto;
    place-items: center;
  }

  .hero-cat {
    position: static;
    width: auto;
    height: auto;
    max-width: 100%;
    max-height: 172px;
    transform: none;
  }
}

@media (max-width: 1100px) {
  .goal {
    margin-left: 2px;
  }
}

@media (max-width: 1040px) {
  .hero {
    grid-template-columns: minmax(0, 1fr) 206px;
  }

  .hero-art {
    display: none;
  }

  .grid-row {
    grid-template-columns: minmax(0, 1.15fr) minmax(0, 1fr);
  }

  .tools-card {
    grid-column: 1 / -1;
  }

  .tools-card .tool-row {
    display: inline-flex;
    width: auto;
    margin-right: 22px;
  }

  .tools-card .tool-meta {
    margin-left: 6px;
  }

  .tools-foot {
    margin-top: 8px;
  }
}

@media (max-width: 900px) {
  .dash {
    padding: 20px;
  }

  .dash-head {
    flex-direction: column;
    gap: 12px;
  }

  .head-actions {
    padding-top: 0;
  }

  .hero {
    grid-template-columns: minmax(0, 1fr);
    gap: 16px;
  }

  .hero-stats {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 4px 20px;
    border-left: 0;
    border-top: 1px solid var(--primary-line);
    padding-top: 12px;
    padding-left: 0;
  }

  .progress-row {
    grid-column: 1 / -1;
  }

  .grid-row {
    grid-template-columns: minmax(0, 1fr);
  }

  .review-art,
  .wrong-art {
    display: none;
  }

  .rounds-head,
  .round-row {
    grid-template-columns: 90px 1fr 1fr auto;
  }

  .pill-name {
    max-width: 120px;
  }
}

@media (max-width: 620px) {
  .hero-count b {
    font-size: 44px;
  }

  .head-actions {
    flex-wrap: wrap;
  }

  .pill-count {
    display: none;
  }

  .review-art {
    display: none;
  }
}
</style>
