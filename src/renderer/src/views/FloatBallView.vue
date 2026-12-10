<script setup lang="ts">
import { onBeforeUnmount, onMounted } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { useNextRound } from '@renderer/lib/next-round'
import appIcon from '@renderer/assets/app-icon.png'

const isTauri = '__TAURI_INTERNALS__' in window
const { hasSchedule, fraction, title } = useNextRound()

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

onMounted(() => {
  document.documentElement.dataset.window = 'float'
  window.addEventListener('contextmenu', onContext)
})

onBeforeUnmount(() => {
  delete document.documentElement.dataset.window
  window.removeEventListener('contextmenu', onContext)
  stopDragListeners()
})
</script>

<template>
  <div class="float-root">
    <!-- 外圈倒计时环：越接近下一轮该复习的时间，环走得越满 -->
    <svg class="ring" :class="{ 'is-idle': !hasSchedule }" viewBox="0 0 72 72" aria-hidden="true">
      <circle class="ring-track" cx="36" cy="36" r="31" pathLength="100" />
      <circle
        class="ring-arc"
        cx="36"
        cy="36"
        r="31"
        pathLength="100"
        stroke-dasharray="100"
        :stroke-dashoffset="100 - fraction * 100"
      />
    </svg>

    <!-- 球体就是软件图标本身 -->
    <button class="ball" type="button" :title="title" aria-label="赶词工快捷菜单" @pointerdown="onDown">
      <img class="ball-icon" :src="appIcon" alt="赶词工" draggable="false" />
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
  stroke-width: 3;
}

.ring-track {
  stroke: rgb(243 233 210 / 0.16);
}

.ring-arc {
  stroke: var(--accent);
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
  stroke: rgb(243 233 210 / 0.1);
}

/* 图标球：窗口透明，图标直接铺成圆形，只留一圈极淡描边勾出边缘 */
.ball {
  position: relative;
  display: grid;
  height: 54px;
  width: 54px;
  place-items: center;
  overflow: hidden;
  border: 0;
  border-radius: 50%;
  padding: 0;
  background: transparent;
  cursor: grab;
  /* 窗口只有 72px，外阴影会被矩形边界裁成方块，这里用内阴影做体积感 */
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
