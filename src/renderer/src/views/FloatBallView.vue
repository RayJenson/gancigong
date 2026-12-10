<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { useNextRound } from '@renderer/lib/next-round'
import appIcon from '@renderer/assets/app-icon.png'
import type { FloatBallAppearance } from '@shared/types'

const isTauri = '__TAURI_INTERNALS__' in window
const { hasSchedule, fraction, title } = useNextRound()

/**
 * 自定义图标。null = 用软件自带的图标。
 * 直径不用接：窗口边长由 Rust 按设置算好，球体在窗口里始终占 75%，
 * 换了尺寸窗口一放大，这里跟着撑开，不用再同步一份数字。
 */
const ballImage = ref<string | null>(null)
let offAppearance: (() => void) | null = null

let start: { x: number; y: number } | null = null
let dragged = false

function stopDragListeners(): void {
  window.removeEventListener('pointermove', onMove)
  window.removeEventListener('pointerup', onUp)
}

function onDown(e: PointerEvent): void {
  if (e.button !== 0) return
  start = { x: e.screenX, y: e.screenY }
  dragged = false
  window.addEventListener('pointermove', onMove)
  window.addEventListener('pointerup', onUp)
}

function onMove(e: PointerEvent): void {
  if (!start || dragged) return
  if (Math.hypot(e.screenX - start.x, e.screenY - start.y) < 5) return
  dragged = true
  stopDragListeners()
  if (isTauri) void getCurrentWindow().startDragging()
}

function onUp(): void {
  stopDragListeners()
  if (!dragged) void window.ganci.floatMenuToggle()
  start = null
}

function onContext(e: MouseEvent): void {
  e.preventDefault()
  void window.ganci.floatMenuToggle()
}

onMounted(async () => {
  document.documentElement.dataset.window = 'float'
  window.addEventListener('contextmenu', onContext)
  try {
    const state = await window.ganci.floatBallState()
    ballImage.value = state.imageUrl
  } catch {
    // 读不到就用默认图标，别让球变成空白
  }
  // 设置页改尺寸或换图标后，这里即时跟上，不用重开窗口
  offAppearance = window.ganci.onFloatBallAppearance((p: FloatBallAppearance) => {
    ballImage.value = p.imageUrl
  })
})

onBeforeUnmount(() => {
  delete document.documentElement.dataset.window
  window.removeEventListener('contextmenu', onContext)
  offAppearance?.()
  offAppearance = null
  stopDragListeners()
})
</script>

<template>
  <div class="float-root">
    <!-- 外圈倒计时环：越接近下一轮该复习的时间，环走得越满 -->
    <svg class="ring" :class="{ 'is-idle': !hasSchedule }" viewBox="0 0 100 100" aria-hidden="true">
      <circle class="ring-track" cx="50" cy="50" r="43" pathLength="100" />
      <circle
        class="ring-arc"
        cx="50"
        cy="50"
        r="43"
        pathLength="100"
        stroke-dasharray="100"
        :stroke-dashoffset="100 - fraction * 100"
      />
    </svg>

    <!-- 球体：默认是软件图标，也可以在设置里换成自己裁剪的图片 -->
    <button class="ball" type="button" :title="title" aria-label="赶词工快捷菜单" @pointerdown="onDown">
      <img class="ball-icon" :src="ballImage || appIcon" alt="赶词工" draggable="false" />
    </button>
  </div>
</template>

<style scoped>
.float-root {
  position: relative;
  display: grid;
  height: 100%;
  width: 100%;
  place-items: center;
  background: transparent;
}

.ring {
  position: absolute;
  inset: 0;
  height: 100%;
  width: 100%;
  transform: rotate(-90deg);
  pointer-events: none;
}

.ring-track,
.ring-arc {
  fill: none;
  /* 用不随缩放变粗的描边：球调到 90px 时环还是 2.5px，不会跟着变成一道粗杠 */
  stroke-width: 2.5;
  vector-effect: non-scaling-stroke;
}

.ring-track {
  /* 别用 --accent：那是设计系统里琥珀色高亮的 token（亮色下就是 #8a6410 土黄），
     倒计时环属于「主题色」语义，跟着 data-accent 走的 --brand 才是对的 */
  stroke: color-mix(in srgb, var(--brand) 30%, transparent);
}

.ring-arc {
  stroke: var(--brand);
  stroke-linecap: round;
  /* 每秒走一小格，和倒计时同步 */
  transition:
    stroke-dashoffset 1s linear,
    opacity 240ms ease;
}

.ring.is-idle .ring-arc {
  opacity: 0;
}

.ring.is-idle .ring-track {
  stroke: color-mix(in srgb, var(--brand) 16%, transparent);
}

/* 图标球：窗口透明，图标直接铺成圆形，只留一圈极淡描边勾出边缘。
   宽高按窗口的 75% 算，剩下的留白正好给外圈环——改设置里的直径时窗口变大，
   这里百分比自动跟着变，不需要前端再算一遍像素 */
.ball {
  position: relative;
  display: grid;
  height: 75%;
  width: 75%;
  place-items: center;
  overflow: hidden;
  border: 0;
  border-radius: 50%;
  padding: 0;
  background: transparent;
  cursor: grab;
  /* 窗口只比球大一点，外阴影会被矩形边界裁成方块，这里用内阴影做体积感 */
  box-shadow: inset 0 0 0 1px rgb(255 255 255 / 0.22);
  transition:
    transform 140ms ease,
    filter 140ms ease;
}

.ball-icon {
  display: block;
  height: 100%;
  width: 100%;
  border-radius: 50%;
  object-fit: cover;
  pointer-events: none;
  user-select: none;
  -webkit-user-drag: none;
}

.ball:hover {
  transform: scale(1.06);
  filter: brightness(1.06);
}

.ball:active {
  cursor: grabbing;
  transform: scale(0.98);
}
</style>
