<script setup lang="ts">
/**
 * 悬浮球图标裁剪：圆形取景框，拖动平移、滚轮/滑杆缩放，
 * 确定时把圆圈里的内容导出成 256×256 的透明 PNG（data URL）。
 */
import { computed, nextTick, ref, watch } from 'vue'
import { NButton, NIcon, NModal, NSlider } from 'naive-ui'
import { RefreshOutline, SearchOutline } from '@vicons/ionicons5'

const props = defineProps<{ show: boolean; src: string | null }>()
const emit = defineEmits<{
  (e: 'update:show', value: boolean): void
  (e: 'confirm', dataUrl: string): void
}>()

/** 舞台边长（CSS 像素），同时也是拖动坐标的换算基准 */
const STAGE = 300
/** 圆圈与舞台边之间的留白 */
const MARGIN = 12
/** 裁剪圆半径 */
const RADIUS = STAGE / 2 - MARGIN
/** 输出图边长：96px 的球在 2 倍屏上也就 192px，256 足够清晰且体积小 */
const OUTPUT = 256
/** 最多放大到「刚好铺满」的几倍 */
const MAX_ZOOM = 4

const canvasRef = ref<HTMLCanvasElement | null>(null)
const image = ref<HTMLImageElement | null>(null)
const loading = ref(false)
const failed = ref(false)
const zoom = ref(1)
const offset = ref({ x: 0, y: 0 })
/** 指针按下时的起点，拖动过程中只做增量；用 ref 是为了让光标状态跟着变 */
const dragOrigin = ref<{ x: number; y: number; ox: number; oy: number } | null>(null)

/** 「刚好盖住圆圈」的缩放比：以短边为准，保证任何比例都不会露底 */
const coverScale = computed(() => {
  const img = image.value
  if (!img) return 1
  return Math.max((RADIUS * 2) / img.naturalWidth, (RADIUS * 2) / img.naturalHeight)
})

const scale = computed(() => coverScale.value * zoom.value)

function clampNum(v: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, v))
}

/** 图片边缘不能缩进圆里，否则会露出空白 */
function clampOffset(x: number, y: number): { x: number; y: number } {
  const img = image.value
  if (!img) return { x: 0, y: 0 }
  const s = scale.value
  const maxX = Math.max((img.naturalWidth * s) / 2 - RADIUS, 0)
  const maxY = Math.max((img.naturalHeight * s) / 2 - RADIUS, 0)
  return { x: clampNum(x, -maxX, maxX), y: clampNum(y, -maxY, maxY) }
}

function draw(): void {
  const canvas = canvasRef.value
  const ctx = canvas?.getContext('2d')
  if (!canvas || !ctx) return
  const dpr = window.devicePixelRatio || 1
  const px = Math.round(STAGE * dpr)
  if (canvas.width !== px || canvas.height !== px) {
    canvas.width = px
    canvas.height = px
  }
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0)
  ctx.clearRect(0, 0, STAGE, STAGE)

  const img = image.value
  if (img) {
    const s = scale.value
    ctx.save()
    ctx.translate(STAGE / 2 + offset.value.x, STAGE / 2 + offset.value.y)
    ctx.scale(s, s)
    ctx.imageSmoothingEnabled = true
    ctx.imageSmoothingQuality = 'high'
    ctx.drawImage(img, -img.naturalWidth / 2, -img.naturalHeight / 2)
    ctx.restore()
  }

  // 圆圈以外压暗：矩形 + 独立的圆子路径，even-odd 挖洞
  ctx.save()
  ctx.beginPath()
  ctx.rect(0, 0, STAGE, STAGE)
  ctx.moveTo(STAGE / 2 + RADIUS, STAGE / 2)
  ctx.arc(STAGE / 2, STAGE / 2, RADIUS, 0, Math.PI * 2)
  ctx.closePath()
  ctx.fillStyle = 'rgba(9, 12, 22, 0.6)'
  ctx.fill('evenodd')
  ctx.restore()

  // 取景圆描边
  ctx.beginPath()
  ctx.arc(STAGE / 2, STAGE / 2, RADIUS, 0, Math.PI * 2)
  ctx.strokeStyle = 'rgba(255, 255, 255, 0.92)'
  ctx.lineWidth = 2
  ctx.stroke()
}

function setZoom(next: number): void {
  const z = clampNum(next, 1, MAX_ZOOM)
  if (z === zoom.value) return
  zoom.value = z
  offset.value = clampOffset(offset.value.x, offset.value.y)
  draw()
}

function reset(): void {
  zoom.value = 1
  offset.value = { x: 0, y: 0 }
  draw()
}

function onPointerDown(e: PointerEvent): void {
  if (!image.value || e.button !== 0) return
  const el = e.currentTarget as HTMLElement
  el.setPointerCapture(e.pointerId)
  dragOrigin.value = { x: e.clientX, y: e.clientY, ox: offset.value.x, oy: offset.value.y }
}

function onPointerMove(e: PointerEvent): void {
  const origin = dragOrigin.value
  if (!origin) return
  offset.value = clampOffset(
    origin.ox + (e.clientX - origin.x),
    origin.oy + (e.clientY - origin.y)
  )
  draw()
}

function onPointerUp(e: PointerEvent): void {
  if (!dragOrigin.value) return
  dragOrigin.value = null
  const el = e.currentTarget as HTMLElement
  if (el.hasPointerCapture(e.pointerId)) el.releasePointerCapture(e.pointerId)
}

function onWheel(e: WheelEvent): void {
  e.preventDefault()
  setZoom(zoom.value * (e.deltaY < 0 ? 1.12 : 1 / 1.12))
}

/** 把圆圈里的内容按舞台坐标映射到输出画布，圆的边缘就是球的边缘 */
function compose(): string | null {
  const img = image.value
  if (!img) return null
  const out = document.createElement('canvas')
  out.width = OUTPUT
  out.height = OUTPUT
  const ctx = out.getContext('2d')
  if (!ctx) return null
  const k = OUTPUT / (RADIUS * 2)
  ctx.save()
  ctx.beginPath()
  ctx.arc(OUTPUT / 2, OUTPUT / 2, OUTPUT / 2, 0, Math.PI * 2)
  ctx.clip()
  // 舞台坐标 → 输出坐标：(裁剪圆心, 裁剪半径) 对齐到 (图心, 图半径)。
  // 注意这里只补「图像相对裁剪圆心的偏移」，不是舞台圆心——否则整张图会挪出去一大截
  ctx.translate(OUTPUT / 2, OUTPUT / 2)
  ctx.scale(k, k)
  ctx.translate(offset.value.x, offset.value.y)
  ctx.scale(scale.value, scale.value)
  ctx.imageSmoothingEnabled = true
  ctx.imageSmoothingQuality = 'high'
  ctx.drawImage(img, -img.naturalWidth / 2, -img.naturalHeight / 2)
  ctx.restore()
  return out.toDataURL('image/png')
}

function onConfirm(): void {
  const url = compose()
  if (!url) return
  emit('confirm', url)
  emit('update:show', false)
}

watch(
  () => props.src,
  (src) => {
    image.value = null
    failed.value = false
    loading.value = false
    if (!src) return
    loading.value = true
    const img = new Image()
    img.onload = () => {
      image.value = img
      zoom.value = 1
      offset.value = { x: 0, y: 0 }
      loading.value = false
      void nextTick(draw)
    }
    img.onerror = () => {
      loading.value = false
      failed.value = true
      void nextTick(draw)
    }
    img.src = src
  },
  { immediate: true }
)

watch(
  () => props.show,
  async (show) => {
    if (!show) return
    await nextTick()
    draw()
    // 弹窗刚挂载时 canvas 可能还没拿到尺寸，下一帧补一次，别留白板
    requestAnimationFrame(draw)
  }
)
</script>

<template>
  <n-modal
    :show="show"
    preset="card"
    title="裁剪悬浮球图标"
    class="crop-modal"
    style="width: 392px; max-width: calc(100vw - 32px)"
    @update:show="(v: boolean) => emit('update:show', v)"
  >
    <div class="crop-body">
      <div
        class="crop-stage"
        :class="{ 'is-dragging': !!dragOrigin }"
        @pointerdown="onPointerDown"
        @pointermove="onPointerMove"
        @pointerup="onPointerUp"
        @pointercancel="onPointerUp"
        @wheel="onWheel"
      >
        <canvas
          ref="canvasRef"
          class="crop-canvas"
          :style="{ width: `${STAGE}px`, height: `${STAGE}px` }"
        />
        <div v-if="loading" class="crop-note">图片加载中…</div>
        <div v-else-if="failed" class="crop-note">这张图打不开，换一张试试</div>
      </div>

      <div class="crop-zoom">
        <n-icon :component="SearchOutline" :size="14" class="crop-zoom-ico" />
        <n-slider
          class="crop-slider"
          :value="zoom"
          :min="1"
          :max="MAX_ZOOM"
          :step="0.01"
          :tooltip="false"
          :disabled="!image"
          @update:value="setZoom"
        />
        <span class="crop-zoom-val">{{ Math.round(zoom * 100) }}%</span>
      </div>

      <p class="crop-tip">拖动图片调整位置，滚轮或滑杆缩放；圆圈里的部分就是悬浮球图标。</p>
    </div>

    <template #footer>
      <div class="crop-foot">
        <n-button size="small" quaternary :disabled="!image" @click="reset">
          <template #icon>
            <n-icon :component="RefreshOutline" :size="14" />
          </template>
          复位
        </n-button>
        <span class="crop-gap" />
        <n-button size="small" @click="emit('update:show', false)">取消</n-button>
        <n-button size="small" type="primary" :disabled="!image" @click="onConfirm">
          使用这张图标
        </n-button>
      </div>
    </template>
  </n-modal>
</template>

<style scoped>
.crop-body {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.crop-stage {
  position: relative;
  display: grid;
  place-items: center;
  align-self: center;
  border: 1px solid var(--color-line);
  border-radius: 14px;
  background: var(--color-surface);
  cursor: grab;
  touch-action: none;
  user-select: none;
  overflow: hidden;
}

.crop-stage.is-dragging {
  cursor: grabbing;
}

.crop-canvas {
  display: block;
}

.crop-note {
  position: absolute;
  inset: 0;
  display: grid;
  place-items: center;
  font-size: 12px;
  color: var(--color-muted);
  pointer-events: none;
}

.crop-zoom {
  display: flex;
  align-items: center;
  gap: 10px;
}

.crop-zoom-ico {
  flex: none;
  color: var(--color-muted);
}

.crop-slider {
  flex: 1;
  min-width: 0;
}

.crop-zoom-val {
  flex: none;
  min-width: 38px;
  text-align: right;
  font-size: 11px;
  font-variant-numeric: tabular-nums;
  color: var(--color-muted);
}

.crop-tip {
  margin: 0;
  font-size: 11px;
  line-height: 1.6;
  color: var(--color-muted);
}

.crop-foot {
  display: flex;
  align-items: center;
  gap: 8px;
}

.crop-gap {
  flex: 1;
}
</style>
