<script setup lang="ts">
/**
 * 视频下方的字幕学习卡片：一次只聚焦当前一句。
 * 浅蓝紫标题栏（视频名 + 模式切换）、居中大字英文（当前词蓝色高亮）、
 * 下方中文（按模式切换）、底部四个学习工具。
 */
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { NDropdown, NIcon, type DropdownOption } from 'naive-ui'
import { ChevronDownOutline, EllipsisHorizontalOutline, PulseOutline } from '@vicons/ionicons5'
import type { SubtitleLine } from '@shared/types'

type CardMode = 'en' | 'zh-en' | 'en-gloss' | 'en-gloss-zh'

const props = defineProps<{
  title: string
  line: SubtitleLine | null
  /** 当前念到第几个词（line.tokens 下标），-1 = 无逐词时间轴 */
  activeWord: number
  mode: CardMode
  modeOptions: DropdownOption[]
  modeLabel: string
  /** 当前句整句中文译文 */
  translation: string
  moreOptions: DropdownOption[]
  loading: boolean
  parseError: string
  translating: boolean
  /** 译文还没请求过时给个可点提示 */
  translationReady: boolean
  /** 当前句每个 token 的中文简注，与 line.tokens 下标一一对应 */
  wordGlosses?: string[]
  /** 字幕时间偏移（毫秒），正数 = 字幕延后 */
  delayMs: number
}>()

const emit = defineEmits<{
  (e: 'mode', key: string): void
  (e: 'more', key: string): void
  (e: 'delay', stepMs: number): void
  (e: 'delay-reset'): void
  (e: 'word', payload: { term: string; wordId: number | null; x: number; y: number; hint: string }): void
}>()

/** 延迟显示：0 显示 0.0s，正数带 +，负数带 - */
const delayText = computed(() => {
  const v = props.delayMs / 1000
  if (!v) return '0.0s'
  return `${v > 0 ? '+' : ''}${v.toFixed(1)}s`
})

interface EnPart {
  text: string
  /** 当前词：强蓝色高亮 */
  focus: boolean
  /** 词库命中的词：淡蓝提示它是重点词 */
  learned: boolean
  term: string
  wordId: number | null
  hint: string
}

/** 「英+释义」模式下的一格：英文单词 + 它自己的中文简注 */
interface WordCell extends EnPart {
  gloss: string
}

/** 是否走"逐词释义挂在单词下方"的排版 */
const wordGlossMode = computed(() => {
  if (props.mode !== 'en-gloss' && props.mode !== 'en-gloss-zh') return false
  return Boolean(props.line?.tokens?.length)
})

/** 每个 token 一格：英文（带紧随标点）+ 该词自己的释义 */
const wordCells = computed<WordCell[]>(() => {
  const line = props.line
  if (!line) return []
  const tokens = line.tokens ?? []
  const out: WordCell[] = []
  for (let i = 0; i < tokens.length; i += 1) {
    const token = tokens[i]
    const next = tokens[i + 1]
    // 词后紧跟的标点算在这一个词头上，别让它单独成格
    const tail = line.text.slice(token.end, next ? next.start : line.text.length)
    const punct = tail.match(/^\s*([.,!?;:…'"”’)\]]+)/)?.[1] ?? ''
    out.push({
      text: line.text.slice(token.start, token.end) + punct,
      focus: i === props.activeWord && props.activeWord >= 0,
      learned: Boolean(token.term),
      term: (token.term ?? token.surface ?? '').trim(),
      wordId: token.wordId ?? null,
      // 点词卡片先用该词自己的释义占位，别拿焦点词的释义糊弄
      hint: (props.wordGlosses?.[i] ?? '').trim(),
      gloss: (props.wordGlosses?.[i] ?? '').trim(),
    })
  }
  return out
})

/** 点某个词弹释义卡片 */
function onPartClick(ev: MouseEvent, part: EnPart): void {
  if (!part.term) return
  // 拦住冒泡：父视图在 document 上挂了「点空白处关卡片」，
  // 不拦的话这次点击会继续冒上去，卡片刚弹出就被关掉（表现为点了没反应）
  ev.stopPropagation()
  emit('word', {
    term: part.term,
    wordId: part.wordId,
    x: ev.clientX,
    y: ev.clientY,
    hint: part.hint,
  })
}

/** 按 token 把当前句切成片段，保留词间空格、句末标点跟着前一个词 */
const enParts = computed<EnPart[]>(() => {
  const line = props.line
  if (!line) return []
  const gap = (): EnPart => ({ text: '', focus: false, learned: false, term: '', wordId: null, hint: '' })
  const tokens = line.tokens ?? []
  if (!tokens.length) return [{ ...gap(), text: line.text }]
  const out: EnPart[] = []
  let cursor = 0
  for (let i = 0; i < tokens.length; i += 1) {
    const token = tokens[i]
    if (token.start > cursor) {
      out.push({ ...gap(), text: line.text.slice(cursor, token.start) })
    }
    out.push({
      text: line.text.slice(token.start, token.end),
      focus: i === props.activeWord && props.activeWord >= 0,
      learned: Boolean(token.term),
      term: (token.term ?? token.surface ?? '').trim(),
      wordId: token.wordId ?? null,
      // 点词先用该词自己的释义占位
      hint: (props.wordGlosses?.[i] ?? '').trim(),
    })
    cursor = token.end
  }
  if (cursor < line.text.length) {
    out.push({ ...gap(), text: line.text.slice(cursor) })
  }
  return out
})

/** 下方中文按模式取：只显示英文时不出现任何中文；逐词释义模式下底部只留整句译文 */
const zhText = computed(() => {
  if (props.mode === 'en') return ''
  // 英+释义：释义已挂在每个单词下方，底部不放
  if (props.mode === 'en-gloss') return ''
  // 中英双语 / 英+释义+中：底部放整句译文
  return props.translation
})

const zhHint = computed(() => {
  if (props.mode === 'en') return ''
  if (props.translating) return '正在翻译这一句…'
  if (zhText.value) return ''
  // 释义类模式：没有逐词释义就直说，别把用户往「整句译文」上引
  if (props.mode === 'en-gloss' || props.mode === 'en-gloss-zh') {
    const anyGloss = wordCells.value.some((c) => c.gloss)
    return anyGloss ? '' : '这一句还没有逐词释义'
  }
  return props.translationReady ? '这一句还没有译文' : '正在准备译文…'
})

/* ---------- 按可用高度自动缩放字号 ---------- */
/**
 * 字幕卡高度是弹性的，但文字是固定字号的话：句子一长、中文释义一多，
 * 就会溢出到工具栏底下。这里按「英文 + 中文」实测总高做迭代缩放：
 * 超出可用高度就整体缩小字号，直到装得下；装得下就停手，不会被压得太小。
 */
const cardRef = ref<HTMLElement | null>(null)
const bodyRef = ref<HTMLElement | null>(null)
/** 缩放下限：再小就没法读了，宁可允许正文滚动 */
const MIN_FIT = 0.66
let observer: ResizeObserver | null = null
let fitRaf = 0

function applyFit(scale: number): void {
  cardRef.value?.style.setProperty('--fit', scale.toFixed(3))
}

/** 同步测一次：从 1 倍开始，按实际溢出比例逐步收缩 */
function fitNow(): void {
  const body = bodyRef.value
  const card = cardRef.value
  if (!body || !card) return
  applyFit(1)
  // 读一次布局，拿到 1 倍字号下的真实需求高度（含英文折行 + 中文释义）
  void body.offsetHeight
  const avail = body.clientHeight
  let need = body.scrollHeight
  if (avail <= 0 || need <= 0) return
  if (need <= avail + 2) return

  let scale = 1
  let guard = 0
  while (need > avail + 1 && scale > MIN_FIT && guard < 6) {
    const ratio = avail / need
    // 字号缩小时折行会变少、高度不是严格线性，ratio 打个折防止缩过头
    scale = Math.max(MIN_FIT, scale * Math.max(0.55, ratio * 0.97))
    applyFit(scale)
    void body.offsetHeight
    need = body.scrollHeight
    guard += 1
  }
}

/** 用 rAF 合帧，避免一轮更新里反复重排 */
function scheduleFit(): void {
  if (fitRaf) cancelAnimationFrame(fitRaf)
  fitRaf = requestAnimationFrame(() => {
    fitRaf = 0
    fitNow()
  })
}

onMounted(() => {
  observer = new ResizeObserver(() => scheduleFit())
  if (bodyRef.value) observer.observe(bodyRef.value)
  scheduleFit()
})

onBeforeUnmount(() => {
  observer?.disconnect()
  if (fitRaf) cancelAnimationFrame(fitRaf)
})

// 换句、切模式、译文/释义到位，都会改变文字量，重新算一遍
watch(
  () => [
    props.line,
    props.mode,
    props.translation,
    props.loading,
    props.parseError,
    props.wordGlosses,
  ],
  () => nextTick(scheduleFit)
)
</script>

<template>
  <section ref="cardRef" class="study-card">
    <!-- 浅蓝紫标题栏：视频名 + 中英模式切换 -->
    <header class="card-head">
      <span class="wave"><NIcon :component="PulseOutline" :size="16" /></span>
      <span class="card-title" :title="title">{{ title || '当前视频' }}</span>
      <NDropdown trigger="click" :options="modeOptions" @select="(k) => emit('mode', String(k))">
        <button type="button" class="mode-btn">
          {{ modeLabel }}
          <NIcon :component="ChevronDownOutline" :size="13" />
        </button>
      </NDropdown>
    </header>

    <!-- 当前句字幕：正文可滚动，工具栏始终钉在卡片底部 -->
    <div ref="bodyRef" class="card-body">
      <div class="card-body-inner">
        <div v-if="loading" class="card-note">正在解析字幕…</div>
        <div v-else-if="parseError" class="card-note is-error">{{ parseError }}</div>
        <template v-else-if="line">
          <!-- 英+释义 / 英+释义+中：每个单词是一格，释义挂在它自己下方 -->
          <div v-if="wordGlossMode" class="word-row">
            <span
              v-for="(cell, i) in wordCells"
              :key="i"
              class="word-cell"
              :class="{
                'is-focus': cell.focus,
                'is-learned': cell.learned && !cell.focus,
                'is-clickable': cell.term,
              }"
              :role="cell.term ? 'button' : undefined"
              :title="cell.term ? `${cell.term} · 点击查看释义` : undefined"
              @click="onPartClick($event, cell)"
            >
              <span class="w-en">{{ cell.text }}</span>
              <span v-if="cell.gloss" class="w-zh">{{ cell.gloss }}</span>
            </span>
          </div>

          <!-- 中英双语：整句英文 + 整句中文 -->
          <p v-else class="en-line">
            <template v-if="enParts.length">
              <span
                v-for="(part, i) in enParts"
                :key="i"
                class="en-part"
                :class="{
                  'is-focus': part.focus,
                  'is-learned': part.learned && !part.focus,
                  'is-clickable': part.term,
                }"
                :role="part.term ? 'button' : undefined"
                :title="part.term ? `${part.term} · 点击查看释义` : undefined"
                @click="onPartClick($event, part)"
              >{{ part.text }}</span>
            </template>
            <template v-else>{{ line.text }}</template>
          </p>

          <p v-if="zhText" class="zh-line">{{ zhText }}</p>
          <p v-else-if="zhHint" class="zh-hint">{{ zhHint }}</p>
        </template>
        <div v-else class="card-note">播放后，当前字幕会显示在这里</div>
      </div>
    </div>

    <!-- 底部工具栏：字幕时间微调 + 更多 -->
    <footer class="card-tools">
      <div class="delay-group">
        <button
          type="button"
          class="tool delay-btn"
          title="字幕太慢？点这个让字幕提前 0.5 秒"
          @click="emit('delay', -500)"
        >
          −0.5s
        </button>
        <button
          type="button"
          class="delay-value"
          :class="{ 'is-set': delayMs !== 0 }"
          :title="delayMs === 0 ? '字幕与画面对齐' : '点一下归零'"
          @click="emit('delay-reset')"
        >
          延迟 {{ delayText }}
        </button>
        <button
          type="button"
          class="tool delay-btn"
          title="字幕太快？点这个让字幕延后 0.5 秒"
          @click="emit('delay', 500)"
        >
          +0.5s
        </button>
      </div>
      <span class="tool-sep" />
      <NDropdown trigger="click" :options="moreOptions" @select="(k) => emit('more', String(k))">
        <button type="button" class="tool">
          <NIcon :component="EllipsisHorizontalOutline" :size="17" />
          <span>更多</span>
          <NIcon :component="ChevronDownOutline" :size="12" />
        </button>
      </NDropdown>
    </footer>
  </section>
</template>

<style scoped>
.study-card {
  display: flex;
  flex: 1 1 auto; /* 占满父级给出的高度，别按内容自然高度撑开去顶出工具栏 */
  min-height: 0;
  flex-direction: column;
  overflow: hidden;
  border: 1px solid var(--line);
  border-radius: 16px;
  background: var(--surface);
  /* --fit 由脚本按可用高度算出并写到这个根节点，1 = 基准字号；子元素统一继承 */
  --fit: 1;
}

/* ---------- 标题栏 ---------- */
.card-head {
  display: flex;
  flex: none;
  align-items: center;
  gap: 8px;
  border-bottom: 1px solid color-mix(in srgb, var(--primary) 16%, var(--line));
  background: linear-gradient(
    100deg,
    color-mix(in srgb, var(--primary) 11%, var(--surface)),
    color-mix(in srgb, var(--primary) 4%, var(--surface))
  );
  padding: 7px 14px;
}

.wave {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 24px;
  height: 24px;
  border-radius: 8px;
  background: color-mix(in srgb, var(--primary) 16%, var(--surface));
  color: var(--primary);
}

.card-title {
  overflow: hidden;
  min-width: 0;
  flex: 1;
  font-size: 12.5px;
  font-weight: 700;
  color: var(--ink);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.mode-btn {
  display: inline-flex;
  flex: none;
  align-items: center;
  gap: 3px;
  border: 1px solid color-mix(in srgb, var(--primary) 22%, var(--line));
  border-radius: 999px;
  padding: 3px 10px;
  background: var(--surface);
  font: inherit;
  font-size: 11px;
  font-weight: 600;
  color: var(--primary);
  cursor: pointer;
  transition: border-color var(--t-fast) var(--ease);
}

.mode-btn:hover {
  border-color: var(--primary);
}

/* ---------- 字幕内容 ---------- */
/* 正文区可被压缩、可滚动；高度不够时由它让步，工具栏永远不被裁掉 */
.card-body {
  display: flex;
  flex: 1 1 auto;
  min-height: 0;
  flex-direction: column;
  padding: 6px 20px;
  overflow-y: auto;
  text-align: center;
}

/* 内容不满时垂直居中；超过可视高度时 auto 外边距归零，从顶部开始滚动，不会裁掉上半截 */
.card-body-inner {
  display: flex;
  width: 100%;
  flex-direction: column;
  align-items: center;
  gap: 6px;
  margin-block: auto;
}

.en-line {
  margin: 0;
  max-width: 900px;
  font-size: calc(clamp(17px, 1.7vw, 22px) * var(--fit, 1));
  font-weight: 700;
  line-height: 1.35;
  letter-spacing: 0.01em;
  color: var(--ink);
}

/* ---------- 逐词释义：单词在上，释义在下 ---------- */
/* 用 flex 排格而不是 inline 文本：原来词间空格靠文本，现在靠 column-gap 补 */
.word-row {
  display: flex;
  max-width: 940px;
  flex-wrap: wrap;
  align-items: flex-start;
  justify-content: center;
  /* 行内间距 ≈ 一个空格；行间距留给下一行的单词留出呼吸感 */
  gap: 10px 0.28em;
  font-size: calc(clamp(17px, 1.7vw, 22px) * var(--fit, 1));
  font-weight: 700;
  line-height: 1.3;
  color: var(--ink);
}

.word-cell {
  display: inline-flex;
  flex-direction: column;
  align-items: center;
  gap: 2px;
  /* 词与它自己的释义绑成一列，换行时不会拆散 */
  break-inside: avoid;
  transition: color 0.12s linear;
}

.word-cell .w-en {
  letter-spacing: 0.01em;
}

/* 逐词释义：小一号、淡一点，只做提示不抢戏 */
.word-cell .w-zh {
  font-size: 0.58em;
  font-weight: 500;
  line-height: 1.3;
  letter-spacing: 0;
  color: var(--muted-ink);
  white-space: nowrap;
}

.word-cell.is-clickable {
  cursor: pointer;
}

.word-cell.is-clickable:hover .w-en {
  color: var(--primary-press);
}

/* 词库词：淡蓝 */
.word-cell.is-learned .w-en {
  color: var(--primary);
}

/* 当前念到的词：蓝色 + 浅蓝底（背景只包住单词本体，不带释义） */
.word-cell.is-focus .w-en {
  border-radius: 6px;
  background: color-mix(in srgb, var(--primary) 14%, transparent);
  color: var(--primary);
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--primary) 14%, transparent);
}

.word-cell.is-focus .w-zh {
  color: color-mix(in srgb, var(--primary) 72%, var(--muted-ink));
}

.en-part {
  transition: color 0.12s linear;
}

.en-part.is-clickable {
  cursor: pointer;
}

.en-part.is-clickable:hover {
  color: var(--primary-press);
}

/* 词库词：淡蓝，提示是值得注意的词 */
.en-part.is-learned {
  color: var(--primary);
}

/* 当前念到的词：蓝色 + 浅蓝底，跟参考图一致 */
.en-part.is-focus {
  border-radius: 6px;
  background: color-mix(in srgb, var(--primary) 14%, transparent);
  color: var(--primary);
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--primary) 14%, transparent);
}

.zh-line {
  margin: 0;
  max-width: 900px;
  font-size: calc(clamp(12.5px, 1.1vw, 15px) * var(--fit, 1));
  font-weight: 500;
  line-height: 1.55;
  color: var(--muted-ink);
}

.zh-hint {
  margin: 0;
  font-size: 11.5px;
  color: var(--muted);
}

.card-note {
  font-size: 12.5px;
  color: var(--muted);
}

.card-note.is-error {
  color: var(--danger-ink);
}

/* ---------- 工具栏 ---------- */
.card-tools {
  display: flex;
  flex: none;
  align-items: center;
  justify-content: center;
  gap: 10px;
  border-top: 1px solid var(--line);
  padding: 7px 14px;
}

/* 字幕时间微调组：三个控件拼成一个整体，视觉上是一组 */
.delay-group {
  display: inline-flex;
  align-items: center;
  gap: 2px;
  border: 1px solid color-mix(in srgb, var(--primary) 18%, var(--line));
  border-radius: 999px;
  padding: 2px;
  background: color-mix(in srgb, var(--primary) 6%, var(--surface));
}

.delay-btn {
  border: 0;
  border-radius: 999px;
  padding: 5px 12px;
  background: transparent;
  font: inherit;
  font-size: 11.5px;
  font-weight: 600;
  color: var(--primary);
  cursor: pointer;
  transition: background var(--t-fast) var(--ease);
}

.delay-btn:hover {
  background: color-mix(in srgb, var(--primary) 14%, var(--surface));
}

/* 中间那格显示当前延迟，非零时高亮提醒"字幕是偏的" */
.delay-value {
  border: 0;
  border-radius: 999px;
  padding: 5px 12px;
  background: transparent;
  font: inherit;
  font-size: 11.5px;
  font-weight: 600;
  color: var(--muted-ink);
  cursor: pointer;
  white-space: nowrap;
  transition:
    background var(--t-fast) var(--ease),
    color var(--t-fast) var(--ease);
}

.delay-value:hover {
  background: color-mix(in srgb, var(--primary) 10%, var(--surface));
}

.delay-value.is-set {
  background: color-mix(in srgb, var(--primary) 16%, var(--surface));
  color: var(--primary);
}

.tool {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  border: 1px solid color-mix(in srgb, var(--primary) 18%, var(--line));
  border-radius: 999px;
  padding: 5px 14px;
  background: color-mix(in srgb, var(--primary) 7%, var(--surface));
  font: inherit;
  font-size: 11.5px;
  font-weight: 600;
  color: var(--primary);
  cursor: pointer;
  white-space: nowrap;
  transition:
    background var(--t-fast) var(--ease),
    border-color var(--t-fast) var(--ease);
}

.tool:hover {
  border-color: var(--primary);
  background: color-mix(in srgb, var(--primary) 14%, var(--surface));
}

.tool.is-on {
  border-color: var(--primary);
  background: color-mix(in srgb, var(--primary) 20%, var(--surface));
}

.tool-sep {
  width: 1px;
  height: 20px;
  background: var(--line);
}

@media (max-width: 720px) {
  .card-body {
    padding: 6px 14px;
  }

  .card-tools {
    flex-wrap: wrap;
    padding: 7px 10px;
  }

  .tool {
    padding: 5px 10px;
  }
}
</style>
