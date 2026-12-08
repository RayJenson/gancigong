<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { NIcon } from 'naive-ui'
import {
  BookOutline,
  CheckmarkCircleOutline,
  ChevronBackOutline,
  LibraryOutline,
  TimeOutline,
  VolumeHighOutline,
} from '@vicons/ionicons5'
import { useAppStore } from '@renderer/stores/app'
import { speakWord } from '@renderer/lib/tts'
import { formatDue, formatInterval } from '@shared/time'
import type { ListInfo, LookupHit, WordRow } from '@shared/types'

const MASTERED_MINUTES = 10_080

type Tone = 'green' | 'amber' | 'pink' | 'blue' | 'plain'

interface Membership extends WordRow {
  listName: string
}

interface StateTag {
  label: string
  tone: Tone
}

const route = useRoute()
const router = useRouter()
const store = useAppStore()

const term = computed(() => String(route.params.term ?? '').trim())
const hit = ref<LookupHit | null>(null)
const members = ref<Membership[]>([])
const loading = ref(true)
const failed = ref('')
const now = ref(Date.now())

const headword = computed(() => hit.value?.term || members.value[0]?.term || term.value)
const phonetic = computed(() => hit.value?.phonetic || members.value[0]?.phonetic || '')
const meaning = computed(() => hit.value?.meaning || members.value[0]?.meaning || '')
const forms = computed(() => hit.value?.forms ?? [])
const examTags = computed(() => {
  const map: Record<string, string> = {
    cet4: 'CET-4',
    cet6: 'CET-6',
    ky: '考研',
    kaoyan: '考研',
    toefl: 'TOEFL',
    ielts: 'IELTS',
    gre: 'GRE',
  }
  return (hit.value?.tags ?? []).map((tag) => map[tag.toLowerCase()] ?? tag)
})
const example = computed(() => members.value.find((m) => m.example.trim())?.example.trim() ?? '')
const found = computed(() => Boolean(hit.value) || members.value.length > 0)

function minutesOf(m: WordRow): number {
  return m.intervalMinutes ?? (m.intervalDays ?? 0) * 1_440
}

function joinedAt(ts: number): string {
  if (!ts) return '—'
  const d = new Date(ts)
  return `${d.getMonth() + 1}月${d.getDate()}日`
}

function statusOf(m: WordRow): StateTag {
  const reps = m.reps ?? 0
  const interval = minutesOf(m)
  if (reps === 0 && interval === 0 && m.lastRating == null) {
    return { label: '未学', tone: 'plain' }
  }
  if (m.dueAt != null && m.dueAt <= now.value) return { label: '待复习', tone: 'amber' }
  if (interval >= MASTERED_MINUTES) return { label: '已掌握', tone: 'green' }
  if ((m.lapses ?? 0) >= 2) return { label: '易遗忘', tone: 'pink' }
  return { label: '学习中', tone: 'blue' }
}

const studied = computed(() =>
  members.value.some(
    (m) => (m.reps ?? 0) > 0 || minutesOf(m) > 0 || m.lastRating != null
  )
)
const mastered = computed(() => members.value.some((m) => minutesOf(m) >= MASTERED_MINUTES))
const dueCount = computed(
  () => members.value.filter((m) => m.dueAt != null && m.dueAt <= now.value).length
)
const fragileCount = computed(
  () => members.value.filter((m) => (m.lapses ?? 0) >= 2).length
)

const overall = computed<StateTag>(() => {
  if (!members.value.length) return { label: '未加入词库', tone: 'plain' }
  if (!studied.value) return { label: '未学', tone: 'plain' }
  if (dueCount.value > 0) return { label: '待复习', tone: 'amber' }
  if (mastered.value) return { label: '已掌握', tone: 'green' }
  if (fragileCount.value > 0) return { label: '易遗忘', tone: 'pink' }
  return { label: '学习中', tone: 'blue' }
})

const repsTotal = computed(() => members.value.reduce((sum, m) => sum + (m.reps ?? 0), 0))
const lapsesTotal = computed(() => members.value.reduce((sum, m) => sum + (m.lapses ?? 0), 0))
const maxInterval = computed(() => Math.max(0, ...members.value.map(minutesOf)))
const earliestDue = computed(() => {
  const list = members.value.map((m) => m.dueAt ?? 0).filter((v) => v > 0)
  return list.length ? Math.min(...list) : null
})

const intervalText = computed(() => (maxInterval.value > 0 ? formatInterval(maxInterval.value) : '—'))
const dueText = computed(() => (earliestDue.value ? formatDue(earliestDue.value, now.value) : '—'))
const dictCount = computed(() =>
  store.dictionary?.count ? store.dictionary.count.toLocaleString() : ''
)

function speak(): void {
  if (!headword.value) return
  void speakWord(headword.value)
}

async function load(): Promise<void> {
  const q = term.value
  loading.value = true
  failed.value = ''
  hit.value = null
  members.value = []
  now.value = Date.now()
  if (!q) {
    failed.value = '缺少要查询的单词'
    loading.value = false
    return
  }
  try {
    const [dict, listInfo, rows] = await Promise.all([
      window.ganci.dictLookup(q),
      window.ganci.listsList(),
      window.ganci.wordsList({ listId: null, query: q, limit: 60 }),
    ])
    hit.value = dict
    const names = new Map<number, string>(
      (listInfo as ListInfo[]).map((l) => [l.id, l.name] as [number, string])
    )
    const exact = rows.rows.filter((r) => r.term.trim().toLowerCase() === q.toLowerCase())
    members.value = exact
      .map((r) => ({ ...r, listName: names.get(r.listId) ?? '未命名词书' }))
      .sort((a, b) => a.listName.localeCompare(b.listName, 'zh-CN'))
  } catch (err) {
    failed.value = err instanceof Error ? err.message : '读取单词详情失败'
  } finally {
    loading.value = false
  }
}

watch(term, () => void load(), { immediate: true })
</script>

<template>
  <div class="wd-page">
    <div class="wd-head">
      <button class="wd-back" type="button" @click="router.back()">
        <n-icon :component="ChevronBackOutline" :size="15" />
        返回
      </button>
      <span class="wd-crumb">单词详情</span>
    </div>

    <div v-if="loading" class="wd-loading">正在查本地词库…</div>

    <div v-else-if="failed" class="wd-card wd-notfound">
      <div class="notfound-title">读取失败</div>
      <p>{{ failed }}</p>
      <button class="wd-btn" type="button" @click="load">重试</button>
    </div>

    <div v-else-if="!found" class="wd-card wd-notfound">
      <div class="notfound-mark" aria-hidden="true">?</div>
      <div class="notfound-title">没有找到「{{ term }}」</div>
      <p>本地离线词库里没有这个词。它可能拼写不同，也可能还没加入你的词库。</p>
      <div class="notfound-actions">
        <button class="wd-btn primary" type="button" @click="router.push('/words')">去词库看看</button>
        <button class="wd-btn" type="button" @click="router.push('/')">回主页</button>
      </div>
    </div>

    <template v-else>
      <section class="wd-hero">
        <div class="hero-main">
          <div class="hero-eyebrow">本地离线词库</div>
          <h1 class="hero-term">{{ headword }}</h1>
          <div class="hero-phonetic">
            <span v-if="phonetic">{{ phonetic }}</span>
            <button class="speak-btn" type="button" title="朗读单词" @click="speak">
              <n-icon :component="VolumeHighOutline" :size="15" />
            </button>
          </div>
          <p v-if="meaning" class="hero-meaning">{{ meaning }}</p>
          <div v-if="examTags.length" class="hero-tags">
            <span v-for="tag in examTags" :key="tag" class="mini-tag">{{ tag }}</span>
          </div>
        </div>

        <div class="hero-state">
          <span class="state-label">我的学习状态</span>
          <div class="state-chips">
            <span class="wd-tag tone-plain learned-chip">
              <svg v-if="studied" class="tag-check" viewBox="0 0 24 24" aria-hidden="true">
                <path d="M20 6 9 17l-5-5" />
              </svg>
              {{ studied ? '学过' : '未学过' }}
            </span>
            <span class="wd-tag" :class="`tone-${overall.tone}`">{{ overall.label }}</span>
          </div>
          <span class="state-note">
            <template v-if="members.length">
              在 {{ members.length }} 个词库中 · 累计复习 {{ repsTotal }} 次
            </template>
            <template v-else>还没有加入任何词库</template>
          </span>
        </div>
      </section>

      <div class="wd-grid">
        <section class="wd-card">
          <header class="wd-card-head">
            <n-icon :component="CheckmarkCircleOutline" :size="16" class="head-ico" />
            <span>学习状态</span>
            <span class="head-side">{{ overall.label }}</span>
          </header>

          <div class="wd-metrics">
            <div class="wd-metric">
              <b>{{ repsTotal }}</b>
              <span>累计复习</span>
            </div>
            <div class="wd-metric">
              <b>{{ lapsesTotal }}</b>
              <span>答错次数</span>
            </div>
            <div class="wd-metric">
              <b>{{ intervalText }}</b>
              <span>最长间隔</span>
            </div>
            <div class="wd-metric">
              <b>{{ dueText }}</b>
              <span>下次复习</span>
            </div>
          </div>

          <p v-if="!studied" class="wd-note">
            这个词还没有学习记录。学过一轮之后，这里会显示已掌握、待复习、易遗忘等状态。
          </p>
          <p v-else-if="dueCount > 0" class="wd-note">
            有 {{ dueCount }} 个词书里的这条词已经到期，按遗忘曲线该复习了。
          </p>
          <p v-else class="wd-note">
            <template v-if="mastered">复习间隔已经拉到 7 天以上，暂时不用频繁回看。</template>
            <template v-else>还在记忆阶梯上，按排程复习会比临时抱佛脚稳得多。</template>
          </p>
        </section>

        <section class="wd-card member-card">
          <header class="wd-card-head">
            <n-icon :component="LibraryOutline" :size="16" class="head-ico" />
            <span>词库归属</span>
            <button
              v-if="members.length"
              class="head-link"
              type="button"
              @click="router.push('/words')"
            >
              管理词库
            </button>
          </header>

          <div v-if="members.length" class="member-list">
            <div v-for="m in members" :key="m.id" class="member-row">
              <span class="member-ico"><n-icon :component="BookOutline" :size="15" /></span>
              <div class="member-main">
                <div class="member-name">{{ m.listName }}</div>
                <div class="member-meta">
                  {{ m.unitName || '未分单元' }} · 第 {{ m.reps ?? 0 }} 次复习 · 加入于
                  {{ joinedAt(m.createdAt) }}
                </div>
                <div v-if="m.meaning && m.meaning !== meaning" class="member-meaning">
                  {{ m.meaning }}
                </div>
              </div>
              <div class="member-side">
                <span class="wd-tag small" :class="`tone-${statusOf(m).tone}`">
                  {{ statusOf(m).label }}
                </span>
                <span class="member-due">
                  {{ m.dueAt ? formatDue(m.dueAt, now) : '—' }}
                </span>
              </div>
            </div>
          </div>

          <div v-if="members.length" class="member-foot">每本词书的复习进度独立计算</div>

          <div v-else class="member-empty">
            <span class="empty-ico"><n-icon :component="BookOutline" :size="18" /></span>
            <div>
              <b>这个词还不在任何词库中</b>
              <p>可以把它加进词书，再跟着排程一起复习。</p>
              <button class="member-add" type="button" @click="router.push('/words')">
                去词库看看 →
              </button>
            </div>
          </div>
        </section>
      </div>

      <section class="wd-card wd-info">
        <header class="wd-card-head">
          <n-icon :component="TimeOutline" :size="16" class="head-ico" />
          <span>词典信息</span>
          <span class="head-side">ECDICT · 本地离线</span>
        </header>

        <div v-if="forms.length" class="info-block">
          <div class="info-label">词形变化</div>
          <div class="form-chips">
            <span v-for="f in forms" :key="`${f.form}-${f.label}`" class="form-chip">
              <b>{{ f.form }}</b>
              <em>{{ f.label }}</em>
            </span>
          </div>
        </div>

        <blockquote v-if="example" class="example-quote">{{ example }}</blockquote>

        <div class="dict-foot">
          <span>本地离线词库{{ dictCount ? ` · ${dictCount} 条词条` : '' }}</span>
          <span>查词离线完成，不会联网</span>
        </div>
      </section>
    </template>
  </div>
</template>

<style scoped>
.wd-page {
  max-width: 1040px;
  margin: 0 auto;
  padding: 18px 32px 40px;
}

.wd-head {
  display: flex;
  align-items: center;
  gap: 12px;
  margin-bottom: 14px;
}

.wd-back {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  border: 0;
  background: transparent;
  padding: 0;
  font-size: 12.5px;
  color: var(--muted-ink);
  cursor: pointer;
  transition: color var(--t-fast) var(--ease);
}

.wd-back:hover {
  color: var(--primary);
}

.wd-crumb {
  font-size: 11px;
  color: var(--muted-2);
}

.wd-loading {
  padding: 60px 0;
  text-align: center;
  font-size: 13px;
  color: var(--muted-ink);
}

/* 主卡 */
.wd-hero {
  position: relative;
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 28px;
  overflow: hidden;
  border: 1px solid var(--primary-line);
  border-radius: var(--r-xl);
  background: linear-gradient(150deg, var(--soft-blue) 0%, var(--soft-lav) 100%);
  padding: 24px 26px;
  box-shadow: var(--sh-xs);
}

.hero-main {
  min-width: 0;
}

.hero-eyebrow {
  font-size: 10.5px;
  font-weight: 700;
  letter-spacing: 0.12em;
  color: var(--primary);
}

.hero-term {
  margin: 6px 0 0;
  font-size: clamp(34px, 4.4vw, 48px);
  font-weight: 800;
  line-height: 1.08;
  letter-spacing: -0.04em;
  color: var(--ink);
  word-break: break-word;
}

.hero-phonetic {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-top: 4px;
  font-size: 12.5px;
  color: var(--muted-ink);
}

.speak-btn {
  display: grid;
  height: 24px;
  width: 24px;
  place-items: center;
  border: 0;
  border-radius: 7px;
  background: transparent;
  color: var(--muted-ink);
  cursor: pointer;
}

.speak-btn:hover {
  background: color-mix(in srgb, var(--primary) 9%, transparent);
  color: var(--primary);
}

.hero-meaning {
  max-width: 62ch;
  margin: 12px 0 0;
  font-size: 15.5px;
  line-height: 1.8;
  color: var(--ink-2);
}

.hero-tags {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  margin-top: 12px;
}

.mini-tag {
  display: inline-flex;
  height: 23px;
  align-items: center;
  border: 1px solid var(--primary-line);
  border-radius: var(--r-pill);
  background: color-mix(in srgb, var(--surface) 62%, transparent);
  padding: 0 9px;
  font-size: 10.5px;
  font-weight: 600;
  color: var(--primary);
}

.mini-tag.neutral {
  border-color: var(--line);
  color: var(--muted-ink);
}

.hero-state {
  display: flex;
  flex: none;
  flex-direction: column;
  align-items: flex-end;
  gap: 7px;
  padding-top: 4px;
}

.state-label {
  font-size: 10.5px;
  color: var(--muted-ink);
}

.state-chips {
  display: flex;
  flex-wrap: wrap;
  justify-content: flex-end;
  gap: 6px;
}

.state-note {
  font-size: 10.5px;
  color: var(--muted-ink);
  text-align: right;
}

.wd-tag {
  display: inline-flex;
  height: 26px;
  align-items: center;
  gap: 4px;
  border: 1px solid transparent;
  border-radius: var(--r-pill);
  padding: 0 10px;
  font-size: 11px;
  font-weight: 600;
  white-space: nowrap;
}

.wd-tag.small {
  height: 22px;
  padding: 0 8px;
  font-size: 10px;
}

.tone-green {
  border-color: color-mix(in srgb, var(--green) 30%, var(--surface));
  background: var(--green-soft);
  color: var(--green-ink);
}

.tone-amber {
  border-color: color-mix(in srgb, var(--amber) 32%, var(--surface));
  background: var(--amber-soft);
  color: var(--amber-ink);
}

.tone-pink {
  border-color: color-mix(in srgb, var(--pink) 30%, var(--surface));
  background: var(--pink-soft);
  color: var(--pink-ink);
}

.tone-blue {
  border-color: var(--primary-line);
  background: var(--primary-soft);
  color: var(--primary);
}

.tone-plain {
  border-color: var(--line-strong);
  background: color-mix(in srgb, var(--surface) 55%, transparent);
  color: var(--ink-2);
}

.tag-check {
  height: 11px;
  width: 11px;
  fill: none;
  stroke: var(--green-ink);
  stroke-width: 2.6;
  stroke-linecap: round;
  stroke-linejoin: round;
}

/* 卡片 */
.wd-grid {
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
  gap: 14px;
  margin-top: 14px;
}

.wd-card {
  border: 1px solid var(--line);
  border-radius: var(--r-lg);
  background: var(--surface);
  padding: 16px 18px;
  box-shadow: var(--sh-xs);
}

.wd-card-head {
  display: flex;
  align-items: center;
  gap: 7px;
  font-size: 13px;
  font-weight: 700;
  color: var(--ink);
}

.head-ico {
  color: var(--primary);
}

.head-side {
  margin-left: auto;
  font-size: 10.5px;
  font-weight: 500;
  color: var(--muted-ink);
}

.head-link {
  margin-left: auto;
  border: 0;
  background: transparent;
  padding: 0;
  font-size: 10.5px;
  color: var(--muted-ink);
  cursor: pointer;
}

.head-link:hover {
  color: var(--primary);
}

.wd-metrics {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 8px;
  margin-top: 13px;
}

.wd-metric {
  border: 1px solid var(--line);
  border-radius: var(--r-sm);
  background: var(--soft);
  padding: 9px 11px;
  text-align: left;
}

.wd-metric b {
  display: block;
  overflow: hidden;
  font-size: 16px;
  font-weight: 800;
  letter-spacing: -0.02em;
  line-height: 1.25;
  color: var(--ink);
  text-overflow: ellipsis;
  white-space: nowrap;
  font-variant-numeric: tabular-nums;
}

.wd-metric span {
  display: block;
  margin-top: 2px;
  font-size: 10px;
  color: var(--muted-ink);
}

.wd-note {
  margin: 12px 0 0;
  border-top: 1px dashed var(--line);
  padding-top: 10px;
  font-size: 11px;
  line-height: 1.65;
  color: var(--muted-ink);
}

/* 词库归属 */
.member-card {
  display: flex;
  flex-direction: column;
}

.member-list {
  margin-top: 6px;
}

.member-foot {
  margin-top: auto;
  border-top: 1px dashed var(--line);
  padding-top: 9px;
  font-size: 10px;
  color: var(--muted-ink);
}

.member-row {
  display: flex;
  align-items: center;
  gap: 10px;
  border-bottom: 1px dashed var(--line);
  padding: 10px 0;
}

.member-row:last-child {
  border-bottom: 0;
  padding-bottom: 2px;
}

.member-ico {
  display: grid;
  height: 30px;
  width: 30px;
  flex: none;
  place-items: center;
  border-radius: 9px;
  background: var(--primary-soft);
  color: var(--primary);
}

.member-main {
  min-width: 0;
}

.member-name {
  overflow: hidden;
  font-size: 12.5px;
  font-weight: 600;
  line-height: 1.35;
  color: var(--ink);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.member-meta {
  margin-top: 2px;
  font-size: 10.5px;
  color: var(--muted-ink);
}

.member-meaning {
  display: -webkit-box;
  overflow: hidden;
  margin-top: 3px;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
  font-size: 10.5px;
  line-height: 1.5;
  color: var(--ink-2);
}

.member-side {
  display: flex;
  flex: none;
  flex-direction: column;
  align-items: flex-end;
  gap: 3px;
  margin-left: auto;
}

.member-due {
  font-size: 9.5px;
  color: var(--muted-ink);
}

.member-empty {
  display: flex;
  align-items: flex-start;
  gap: 10px;
  margin-top: 14px;
  border: 1px dashed var(--line);
  border-radius: var(--r-sm);
  background: var(--soft);
  padding: 12px;
}

.empty-ico {
  display: grid;
  height: 32px;
  width: 32px;
  flex: none;
  place-items: center;
  border-radius: 9px;
  background: var(--surface);
  color: var(--muted-ink);
}

.member-empty b {
  display: block;
  font-size: 12px;
  color: var(--ink);
}

.member-empty p {
  margin: 3px 0 0;
  font-size: 10.5px;
  line-height: 1.6;
  color: var(--muted-ink);
}

.member-add {
  margin-top: 7px;
  border: 0;
  background: transparent;
  padding: 0;
  font-size: 10.5px;
  font-weight: 600;
  color: var(--primary);
  cursor: pointer;
}

.member-add:hover {
  color: var(--primary-hover);
}

/* 词典信息 */
.wd-info {
  margin-top: 14px;
}

.info-block {
  margin-top: 12px;
}

.info-label {
  margin-bottom: 5px;
  font-size: 10.5px;
  font-weight: 600;
  color: var(--muted-ink);
}

.info-meaning {
  margin: 0;
  font-size: 13.5px;
  line-height: 1.8;
  color: var(--ink-2);
  white-space: pre-line;
}

.form-chips {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}

.form-chip {
  display: inline-flex;
  align-items: baseline;
  gap: 5px;
  border: 1px solid var(--line);
  border-radius: 8px;
  background: var(--soft);
  padding: 4px 8px;
}

.form-chip b {
  font-size: 12px;
  font-weight: 600;
  color: var(--ink);
}

.form-chip em {
  font-size: 9.5px;
  font-style: normal;
  color: var(--muted-ink);
}

.example-quote {
  margin: 14px 0 0;
  border-left: 3px solid var(--primary-line);
  border-radius: 0 8px 8px 0;
  background: var(--soft);
  padding: 10px 13px;
  font-size: 12px;
  line-height: 1.7;
  color: var(--ink-2);
}

.dict-foot {
  display: flex;
  justify-content: space-between;
  gap: 12px;
  margin-top: 14px;
  border-top: 1px dashed var(--line);
  padding-top: 9px;
  font-size: 10px;
  color: var(--muted-2);
}

/* 空状态 */
.wd-notfound {
  display: flex;
  flex-direction: column;
  align-items: center;
  padding: 48px 24px;
  text-align: center;
}

.notfound-mark {
  display: grid;
  height: 54px;
  width: 54px;
  place-items: center;
  margin-bottom: 12px;
  border: 2px dashed var(--primary-line);
  border-radius: 18px;
  background: var(--soft-blue);
  font-size: 22px;
  font-weight: 800;
  color: var(--primary);
}

.notfound-title {
  font-size: 17px;
  font-weight: 700;
  color: var(--ink);
}

.wd-notfound p {
  max-width: 46ch;
  margin: 7px 0 0;
  font-size: 12.5px;
  line-height: 1.7;
  color: var(--muted-ink);
}

.notfound-actions {
  display: flex;
  gap: 8px;
  margin-top: 16px;
}

.wd-btn {
  height: 36px;
  border: 1px solid var(--line-strong);
  border-radius: 10px;
  background: var(--surface);
  padding: 0 15px;
  font-size: 12.5px;
  font-weight: 600;
  color: var(--ink);
  cursor: pointer;
  box-shadow: var(--sh-xs);
}

.wd-btn.primary {
  border-color: transparent;
  background: linear-gradient(135deg, color-mix(in srgb, var(--primary) 90%, #000), var(--primary-press));
  color: #fff;
  box-shadow: var(--sh-primary);
}

.wd-btn:hover {
  border-color: var(--primary-line);
  color: var(--primary);
}

.wd-btn.primary:hover {
  color: #fff;
}

@media (max-width: 980px) {
  .wd-page {
    padding: 16px 22px 32px;
  }

  .wd-hero {
    flex-direction: column;
    gap: 14px;
    padding: 20px 20px 18px;
  }

  .hero-state {
    align-items: flex-start;
    padding-top: 0;
  }

  .state-chips {
    justify-content: flex-start;
  }

  .state-note {
    text-align: left;
  }

  .wd-grid {
    grid-template-columns: minmax(0, 1fr);
  }


}
</style>
