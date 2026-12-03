<script setup lang="ts">
import type { CardData, WrongWord } from '@shared/types'

interface Slot {
  ch: string
  letter: boolean
  pos: number
}

type FlipLabel = 'known' | 'vague' | 'forgot'

const props = defineProps<{
  stage: 'loading' | 'typing' | 'choice' | 'flip' | 'done' | 'empty'
  card: CardData | null
  slots: Slot[]
  typed: string[]
  typingWrong: { pos: number; ch: string } | null
  selected: string | null
  correctPick: string | null
  choiceWrong: number
  choiceLocked: boolean
  choiceRevealed: boolean
  flipped: boolean
  flipLabel: FlipLabel | null
  notesOpen: boolean
  pos: number
  total: number
  scope: 'new' | 'wrong'
  summaryCounts: { known: number; vague: number; forgot: number }
  summaryWrong: WrongWord[]
  dailyQuotaReached: boolean
}>()

const emit = defineEmits<{
  speak: [term: string]
  pick: [option: string]
  next: []
  refresh: []
  exit: [to?: string]
}>()

function slotChar(slot: Slot): string {
  if (!slot.letter) return slot.ch === ' ' ? '\u00a0' : slot.ch
  if (props.typingWrong && props.typingWrong.pos === slot.pos) return props.typingWrong.ch
  if (slot.pos < props.typed.length) return props.typed[slot.pos]
  return slot.ch
}

function slotClass(slot: Slot): Record<string, boolean> {
  if (!slot.letter) return { 'is-space': true }
  if (props.typingWrong && props.typingWrong.pos === slot.pos) return { 'is-wrong': true }
  if (slot.pos < props.typed.length) return { 'is-typed': true }
  if (slot.pos === props.typed.length) return { 'is-current': true }
  return {}
}

function optionClass(option: string): Record<string, boolean> {
  return {
    'is-correct': props.correctPick === option,
    'is-wrong': props.selected === option && props.correctPick !== option,
  }
}

function phoneticText(value: string): string {
  const p = value.trim()
  if (!p || p.startsWith('/') || p.startsWith('[')) return p
  return `/${p}/`
}

const ratingText = (): string => {
  if (props.flipLabel === 'known') return '认识'
  if (props.flipLabel === 'vague') return '模糊'
  if (props.flipLabel === 'forgot') return '不认识'
  return '\u00a0'
}
</script>

<template>
  <div class="doc-learn">
    <div v-if="stage === 'loading'" class="doc-muted">正在整理今天的词单…</div>

    <template v-else-if="stage === 'empty'">
      <div class="doc-line">
        {{
          scope === 'wrong'
            ? '错词本里暂时没有可复习的词。'
            : dailyQuotaReached
              ? '今天的新词目标已经完成。'
              : '这本词书暂时没有待学的新词。'
        }}
      </div>
      <div class="doc-muted">
        {{
          scope === 'wrong'
            ? '去背新词，答错的会自动收进错词本。'
            : dailyQuotaReached
              ? '可以回首页点「再学习」加练一批，也可以先去复习。'
              : '去词库导入更多单词，或先复习到期词。'
        }}
      </div>
      <div v-if="summaryWrong.length" class="doc-notes">
        <div class="doc-notes-title">今日答错</div>
        <div>{{ summaryWrong.map((w) => w.term).join('、') }}</div>
      </div>
      <button v-if="scope === 'wrong'" class="doc-link" @click="emit('exit')">返回首页</button>
      <button v-else class="doc-link" @click="emit('exit', '/words')">打开词库</button>
      <button class="doc-link" @click="emit('exit')">返回首页</button>
    </template>

    <template v-else-if="stage === 'done'">
      <div class="doc-line">
        {{
          scope === 'wrong'
            ? `本轮复盘了 ${total} 个错词。`
            : `本轮学习完成，共 ${total} 个词。`
        }}
      </div>
      <div class="doc-rating-line">
        认识 {{ summaryCounts.known }} · 模糊 {{ summaryCounts.vague }} · 不记得 {{ summaryCounts.forgot }}
      </div>
      <div v-if="summaryWrong.length" class="doc-muted">
        {{ scope === 'wrong' ? '本轮仍有' : '今天答错' }} {{ summaryWrong.length }} 个词，已留在错词本：{{
          summaryWrong.map((w) => w.term).join('、')
        }}
      </div>
      <div v-else class="doc-muted">今天没有新增错词，继续保持。</div>
      <button class="doc-link" @click="emit('refresh')">再来一轮</button>
      <button class="doc-link" @click="emit('exit')">返回首页</button>
    </template>

    <template v-else-if="card">
      <div class="doc-word-line">
        <span class="doc-word">{{ card.term }}</span>
        <span v-if="card.phonetic" class="doc-phonetic">{{ phoneticText(card.phonetic) }}</span>
        <button class="doc-speak" type="button" @click="emit('speak', card.term)">发音</button>
      </div>

      <template v-if="stage === 'typing'">
        <div class="doc-muted">照着上面的单词键入字母，拼完自动进入下一词：</div>
        <div class="doc-meaning">{{ card.meaning || '这条还没有释义，去词库补上' }}</div>
        <div class="doc-slots">
          <span v-for="(slot, i) in slots" :key="i" class="doc-slot" :class="slotClass(slot)">
            {{ slotChar(slot) }}
          </span>
        </div>
        <div class="doc-muted">打错的字母会标红，拼完自动进入下一词。</div>
      </template>

      <template v-else-if="stage === 'choice'">
        <div class="doc-muted">选出正确的中文释义，错两次会进入错词本：</div>
        <ol class="doc-options">
          <li v-for="(option, i) in card.options" :key="option">
            <button
              type="button"
              class="doc-option"
              :class="optionClass(option)"
              :disabled="choiceLocked"
              @click="emit('pick', option)"
            >
              <span class="doc-opt-key">{{ i + 1 }}</span>
              <span>{{ option }}</span>
            </button>
          </li>
        </ol>
        <div v-if="choiceRevealed" class="doc-wrong">已记入错词本，正确答案已标出。</div>
        <div v-else-if="choiceWrong === 1" class="doc-muted">还有一次机会。</div>
      </template>

      <template v-else-if="stage === 'flip'">
        <div class="doc-rating-line">
          评分：<span class="doc-rating">{{ ratingText() }}</span>
          1 = 认识 / 2 = 不认识 / 9 = 太简单 / M = 更多 / P = 发音
        </div>
        <div v-if="!flipped" class="doc-muted">这个单词，你记得吗？点底部按钮或按 1 / 2 / 9 自评。</div>
        <div v-else class="doc-reveal">
          <div class="doc-meaning">{{ card.meaning || '这条还没有释义，去词库补上' }}</div>
          <div v-if="card.forms.length" class="doc-forms">
            变形：{{ card.forms.map((f) => `${f.form}（${f.label}）`).join('、') }}
          </div>
          <div v-if="card.example" class="doc-example">{{ card.example }}</div>
          <button class="doc-link" @click="emit('next')">
            {{ pos + 1 >= total ? '完成本轮' : '继续下一个 →' }}
          </button>
        </div>
      </template>

      <div v-if="notesOpen && stage !== 'typing'" class="doc-notes">
        <div class="doc-notes-title">更多笔记助记</div>
        <div v-if="card.example">例句：{{ card.example }}</div>
        <div v-if="card.forms.length">
          变形：{{ card.forms.map((f) => `${f.form}（${f.label}）`).join('、') }}
        </div>
        <div v-if="!card.example && !card.forms.length">这条还没有更多助记内容。</div>
      </div>
    </template>
  </div>
</template>