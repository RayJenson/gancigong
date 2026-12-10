<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue'
import type { SubtitleLine, TokenSpan } from '@shared/types'

const props = defineProps<{
  lines: SubtitleLine[]
  activeIndex: number
  /**
   * 当前这句念到第几个词（line.tokens 的下标），-1 = 还没开口。
   * 只有带逐词时间轴的字幕才会有非 -1 的值。
   */
  activeWord?: number
  markedTerms: string[]
  autoscroll: boolean
  /** 是否在每个词下面显示中文简注 */
  showGloss: boolean
  /** key = line.index 的整句译文 */
  translations: Record<number, string>
  /**
   * 按整句语境取到的逐词简注：key = line.index，value = 「原样词形 → 简注」。
   * 有值就覆盖后端给的词库/词典释义（那只是通用第一义项，未必贴这句）。
   */
  glosses?: Record<number, Record<string, string>>
}>()

const emit = defineEmits<{
  (e: 'word', payload: { term: string; wordId: number | null; x: number; y: number; hint: string }): void
  (e: 'seek', ms: number): void
}>()

interface Part {
  text: string
  token: TokenSpan | null
}

const scrollEl = ref<HTMLElement | null>(null)

const markedSet = computed(() => new Set(props.markedTerms.map((t) => t.toLowerCase())))

/** 按词的起止位置把一行切成「词 / 词之间的标点和空格」交替的片段 */
function partsOf(line: SubtitleLine): Part[] {
  const tokens = line.tokens ?? []
  if (!tokens.length) return [{ text: line.text, token: null }]
  const out: Part[] = []
  let cursor = 0
  for (const token of tokens) {
    if (token.start > cursor) out.push({ text: line.text.slice(cursor, token.start), token: null })
    out.push({ text: line.text.slice(token.start, token.end), token })
    cursor = token.end
  }
  if (cursor < line.text.length) out.push({ text: line.text.slice(cursor), token: null })

  // 句末标点如果单独成段，很容易被挤到下一行独自占一行。
  // 把它并进前一个词的小格子里，和正常英文排版一样跟着词走。
  for (let i = out.length - 2; i >= 0; i -= 1) {
    const current = out[i]
    const next = out[i + 1]
    if (current.token && next.token === null && /^[.,!?;:…'"”’)\]]+$/.test(next.text)) {
      current.text += next.text
      out.splice(i + 1, 1)
    }
  }
  return out
}

/** 点任意一个词都弹卡片；词库词带 wordId 直接取释义，普通词由上层现查词典 */
function activate(ev: MouseEvent | KeyboardEvent, token: TokenSpan | null, line: SubtitleLine): void {
  if (!token) return
  const term = (token.term ?? token.surface ?? '').trim()
  // 纯标点 / 空片段没有查词意义
  if (!/[A-Za-z]/.test(term)) return
  let x = 0
  let y = 0
  if (ev instanceof MouseEvent) {
    x = ev.clientX
    y = ev.clientY
  } else {
    const rect = (ev.target as HTMLElement | null)?.getBoundingClientRect()
    x = rect ? rect.left + rect.width / 2 : 0
    y = rect ? rect.bottom : 0
  }
  emit('word', {
    term,
    wordId: token.wordId ?? null,
    x,
    y,
    // 先拿这句的语境简注顶一下，词典结果回来后再覆盖
    hint: glossOf(line, token),
  })
}

function isMarked(token: TokenSpan | null): boolean {
  // 词库词按标准词形比，普通词按字幕里的原词形比
  const key = (token?.term ?? token?.surface ?? '').toLowerCase()
  return key !== '' && markedSet.value.has(key)
}

/**
 * 逐词高亮：只对当前这句生效，念过的暗下去，正在念的挑出来。
 * 字幕没带逐词时间轴时 activeWord 恒为 -1，这里一律返回空类名，退回整句高亮。
 */
function wordClass(line: SubtitleLine, token: TokenSpan | null): string {
  if (!token || line.index !== props.activeIndex) return ''
  const at = props.activeWord ?? -1
  if (at < 0) return ''
  // partsOf 会把标点并进上一个词，下标跟 tokens 对不上，只能按对象定位
  const idx = line.tokens.indexOf(token)
  if (idx < 0 || idx > at) return ''
  return idx === at ? 'is-current' : 'is-said'
}

/** 语境简注优先；取不到就退回后端给的通用释义 */
function glossOf(line: SubtitleLine, token: TokenSpan): string {
  const scoped = props.glosses?.[line.index]
  if (scoped) {
    // 后端按小写去重，句首 The 与句中 the 只会留下一个键，所以这里要不区分大小写地找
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

watch(
  () => [props.activeIndex, props.autoscroll] as const,
  async () => {
    if (!props.autoscroll || props.activeIndex < 0) return
    await nextTick()
    const container = scrollEl.value
    if (!container) return
    const el = container.querySelector<HTMLElement>(`[data-index="${props.activeIndex}"]`)
    if (!el) return
    // 高亮行顶到第一行，而不是垂直居中：跟读时视线固定在顶部，不用去中间找当前句
    const top = el.offsetTop
    container.scrollTo({ top: Math.max(0, top), behavior: 'smooth' })
  }
)
</script>

<template>
  <div ref="scrollEl" class="subs-scroll">
    <p
      v-for="line in lines"
      :key="line.index"
      :data-index="line.index"
      class="sub-line"
      :class="{ 'is-active': line.index === activeIndex, 'with-gloss': showGloss }"
      @click="emit('seek', line.startMs)"
    >
      <template v-for="(part, i) in partsOf(line)" :key="i">
        <!-- 每个词都能点开卡片：词库词用主题色 + 放大，普通词保持原样、只在悬停时给点反馈 -->
        <span
          v-if="part.token"
          :class="[
            part.token.term ? 'hl' : '',
            part.token.term && showGloss ? 'cell' : '',
            !part.token.term && showGloss ? 'w' : '',
            !part.token.term && !showGloss ? 'is-plain' : '',
            part.token.status ?? '',
            wordClass(line, part.token),
            { 'is-marked': isMarked(part.token) }
          ]"
          :role="part.token.term ? 'button' : undefined"
          :tabindex="part.token.term ? 0 : undefined"
          :title="`${part.token.term ?? part.token.surface} · 点击查看释义`"
          @click.stop="activate($event, part.token, line)"
          @keydown.enter.prevent="activate($event, part.token, line)"
          @keydown.space.prevent="activate($event, part.token, line)"
        >
          <span class="en">{{ part.text }}</span>
          <span v-if="showGloss" class="zh">{{ glossOf(line, part.token) || '\u00a0' }}</span>
        </span>

        <span v-else class="gap">{{ part.text }}</span>
      </template>

      <!-- 整句译文另起一行，和逐词注释互不干扰 -->
      <span v-if="translations[line.index]" class="trans">{{ translations[line.index] }}</span>
    </p>

    <p v-if="!lines.length" class="subs-empty">这份字幕是空的。</p>
  </div>
</template>

<style scoped>
.subs-scroll {
  position: relative;
  display: flex;
  flex-direction: column;
  gap: 6px;
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: 18px 22px 40vh;
  scroll-behavior: smooth;
}

.sub-line {
  margin: 0;
  border-radius: 4px;
  padding: 7px 12px;
  font-size: 17px;
  line-height: 1.9;
  color: var(--muted-ink);
  cursor: pointer;
  transition:
    color var(--t-fast) var(--ease),
    border-color var(--t-fast) var(--ease);
}

.sub-line:hover {
  color: var(--ink-2);
}

/* 当前行只靠文字色和字重区分，不加竖线、不加背景 */
.sub-line.is-active {
  color: var(--ink);
  font-weight: 700;
}

/* ---------- 逐词两行排版 ---------- */

.sub-line.with-gloss {
  line-height: 1.45;
  padding-top: 7px;
  padding-bottom: 12px;
}

.sub-line.with-gloss .gap {
  vertical-align: top;
}

.w,
.hl.cell {
  display: inline-flex;
  flex-direction: column;
  align-items: center;
  vertical-align: top;
  margin: 0 3.5px;
}

/* 普通词也能点开卡片：给个指针和悬停反馈，别用主题色抢词库词的辨识度 */
.w,
.is-plain {
  cursor: pointer;
}

.w .en,
.is-plain {
  transition: color var(--t-fast) var(--ease);
}

.w:hover .en,
.is-plain:hover {
  color: var(--ink);
}

.w .en,
.hl .en {
  /* 行盒高度写成固定 px：词库词（.hl）字号是 1.14em，按 em 算行高会比别的词高一截，
     把下面的简注顶下去，英文和简注就都不在一条水平线上了 */
  line-height: 28px;
}

.w .zh,
.hl .zh {
  overflow: hidden;
  max-width: 9em;
  font-size: 12px;
  font-weight: 500;
  line-height: 1.35;
  /* 用墨色的半透明：亮暗主题都能自适应，又不至于跟正文抢注意力 */
  color: color-mix(in srgb, var(--ink) 46%, transparent);
  text-overflow: ellipsis;
  white-space: nowrap;
}

/* 词库里的词：主题色 + 放大，不要下划线和底色 */
.hl {
  font-size: 1.14em;
  font-weight: 600;
  color: var(--primary);
  cursor: pointer;
  transition: color var(--t-fast) var(--ease);
}

.hl .zh {
  font-size: 12.5px;
  color: color-mix(in srgb, var(--primary) 72%, transparent);
}

/* 逐行高亮（没有逐词时间轴）时，当前行的中文注释统一用正常文字色，
   别用半透明灰 / 主题蓝，那两种在行里看着像没加载出来。
   特异性 0,3,0：盖得住上面两条基线，但压不过下面逐字模式的 .is-current .zh。 */
.sub-line.is-active .zh {
  color: var(--ink);
}

/* 只有「待复习」再加重一点 */
.hl.due {
  font-weight: 700;
}

.hl:hover,
.hl:focus-visible {
  color: var(--primary-press);
  outline: none;
}

.sub-line.is-active .hl {
  font-weight: 750;
}

/* ---------- 逐词高亮：念过的暗下去，正在念的挑出来 ---------- */

.sub-line .en,
.sub-line .is-plain,
.sub-line .hl {
  transition: color 0.12s linear;
}

/* 念过的词保持正常文字色（亮色主题黑、暗色主题白），不再压成灰色 */
.sub-line.is-active .is-said,
.sub-line.is-active .is-said .zh {
  color: var(--ink);
}

.sub-line.is-active .is-current {
  color: var(--primary);
}

/* 词库词本来就是主题色，正在念的那个得再压深一点才分得出来 */
.sub-line.is-active .hl.is-current {
  color: var(--primary-press);
}

/* 正在念的词：单词本身划下划线，光靠颜色深浅在词库词上根本看不出来。
   只加在 .en 上，别把下面的中文简注也划进去。 */
.sub-line.is-active .is-current .en {
  text-decoration: underline;
  text-decoration-thickness: 2px;
  text-underline-offset: 3px;
}

.sub-line.is-active .is-current .zh {
  color: color-mix(in srgb, var(--primary) 72%, transparent);
}

/* 手动标记过的词右下角点一颗小粉点 */
.hl.is-marked::after {
  content: '';
  display: inline-block;
  width: 4px;
  height: 4px;
  margin-left: 2px;
  border-radius: 50%;
  background: var(--pink);
  vertical-align: super;
}

.trans {
  display: block;
  margin-top: 2px;
  font-size: 13px;
  font-weight: 400;
  line-height: 1.7;
  color: color-mix(in srgb, var(--ink) 64%, transparent);
}

.sub-line.is-active .trans {
  color: var(--ink-2);
}

.subs-empty {
  margin: 40px 0;
  text-align: center;
  font-size: 13px;
  color: var(--muted);
}
</style>
