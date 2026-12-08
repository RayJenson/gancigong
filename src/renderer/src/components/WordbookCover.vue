<script setup lang="ts">
import { computed } from 'vue'

/**
 * 词书封面：没有插图资源，就用「纸本 + 竖排书名 + 册号」拼一张，
 * 五套纸色轮着用，和应用的米纸底、墨绿品牌色是一路的。
 */
const props = withDefaults(
  defineProps<{
    name: string
    count: number
    /** 决定纸色，传词表 id 即可 */
    seed?: number
    /** hero 用 lg，卡片用 md，列表用 sm */
    size?: 'lg' | 'md' | 'sm'
    /** 右上角角标，例如「在背」 */
    ribbon?: string
  }>(),
  { seed: 0, size: 'md', ribbon: '' }
)

const TONES = 5
const tone = computed(() => Math.abs(props.seed) % TONES)
const vol = computed(() => String((Math.abs(props.seed) % 90) + 1).padStart(2, '0'))

/** 竖排书名取前两个汉字，先把「2027年」这类年份前缀剔掉 */
const glyph = computed(() => {
  const stripped = props.name.replace(/[\s（(【[].*$/, '').replace(/^\d+年?/, '')
  const cjk = stripped.match(/[\u4e00-\u9fa5]/g) ?? []
  if (cjk.length >= 2) return cjk.slice(0, 2).join('')
  if (cjk.length === 1) return cjk[0]
  return props.name.trim().slice(0, 2) || '词'
})
</script>

<template>
  <div class="cover" :class="[`tone-${tone}`, `size-${size}`]">
    <div class="cover-frame">
      <div class="cover-top">
        <span class="cover-vol">NO.{{ vol }}</span>
        <span class="cover-rule" />
      </div>
      <div class="cover-glyph">{{ glyph }}</div>
      <div class="cover-foot">
        <span class="cover-count">{{ count }}</span>
        <span class="cover-unit">词</span>
      </div>
    </div>
    <span v-if="ribbon" class="cover-ribbon">{{ ribbon }}</span>
  </div>
</template>

<style scoped>
.cover {
  position: relative;
  flex: none;
  aspect-ratio: 3 / 4;
  border-radius: 6px 12px 12px 6px;
  overflow: hidden;
  background: linear-gradient(158deg, var(--cv-a) 0%, var(--cv-b) 100%);
  box-shadow:
    0 1px 0 rgb(255 255 255 / 0.6) inset,
    0 6px 16px color-mix(in srgb, var(--cv-ink) 18%, transparent);
}

.size-lg {
  width: 152px;
}

.size-md {
  width: 104px;
}

.size-sm {
  width: 46px;
}

/* 书脊：左侧一道窄条 + 细线，让平铺的色块看起来像本册子 */
.cover::before {
  content: '';
  position: absolute;
  inset: 0 auto 0 0;
  width: 7px;
  background: color-mix(in srgb, var(--cv-ink) 20%, transparent);
  border-right: 1px solid color-mix(in srgb, var(--cv-ink) 24%, transparent);
}

.cover-frame {
  position: relative;
  display: flex;
  height: 100%;
  flex-direction: column;
  align-items: center;
  margin: 9px 9px 9px 15px;
  border: 1px solid color-mix(in srgb, var(--cv-ink) 26%, transparent);
  border-radius: 3px;
  padding: 8px 6px 7px;
  color: var(--cv-ink);
}

.cover-top {
  display: flex;
  width: 100%;
  align-items: center;
  gap: 5px;
}

.cover-vol {
  font-size: 7px;
  font-weight: 700;
  letter-spacing: 0.14em;
  opacity: 0.62;
}

.cover-rule {
  height: 1px;
  flex: 1;
  background: color-mix(in srgb, var(--cv-ink) 30%, transparent);
}

.cover-glyph {
  margin: auto 0;
  font-family: var(--font-term);
  font-size: 22px;
  font-weight: 600;
  letter-spacing: 0.08em;
  line-height: 1.08;
  writing-mode: vertical-rl;
  text-orientation: upright;
}

.cover-foot {
  display: flex;
  align-items: baseline;
  gap: 2px;
  font-variant-numeric: tabular-nums;
}

.cover-count {
  font-family: var(--font-term);
  font-size: 13px;
  font-weight: 600;
  line-height: 1;
}

.cover-unit {
  font-size: 8px;
  opacity: 0.62;
}

.size-lg .cover-frame {
  margin: 12px 12px 12px 20px;
  padding: 11px 8px 10px;
}

.size-lg .cover-vol {
  font-size: 8.5px;
}

.size-lg .cover-glyph {
  font-size: 40px;
  letter-spacing: 0.12em;
}

.size-lg .cover-count {
  font-size: 18px;
}

.size-lg .cover-unit {
  font-size: 10px;
}

.size-sm .cover-frame {
  margin: 5px 5px 5px 10px;
  padding: 4px 3px;
  border: 0;
}

.size-sm .cover-vol,
.size-sm .cover-rule,
.size-sm .cover-foot {
  display: none;
}

.size-sm .cover-glyph {
  font-size: 13px;
  letter-spacing: 0;
}

.cover-ribbon {
  position: absolute;
  top: 0;
  right: 0;
  padding: 3px 7px 4px 9px;
  border-bottom-left-radius: 8px;
  background: color-mix(in srgb, var(--cv-ink) 88%, #000);
  font-size: 9px;
  font-weight: 700;
  letter-spacing: 0.08em;
  color: #fdf8ec;
}

.tone-0 {
  --cv-a: #eaf0e4;
  --cv-b: #cbdfcc;
  --cv-ink: #1d5b43;
}

.tone-1 {
  --cv-a: #f7eddb;
  --cv-b: #e6d0ac;
  --cv-ink: #8a5a22;
}

.tone-2 {
  --cv-a: #e7ebf2;
  --cv-b: #cbd6e5;
  --cv-ink: #2f4a6b;
}

.tone-3 {
  --cv-a: #f6e7e1;
  --cv-b: #e5c7bb;
  --cv-ink: #8c4335;
}

.tone-4 {
  --cv-a: #ecebe4;
  --cv-b: #d3d0c6;
  --cv-ink: #3f4642;
}
</style>
