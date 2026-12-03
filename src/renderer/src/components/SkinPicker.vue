<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue'
import { NIcon } from 'naive-ui'
import { ColorPaletteOutline } from '@vicons/ionicons5'
import { SKIN_OPTIONS, useSkin, type SkinOption } from '@renderer/lib/skin'

withDefaults(defineProps<{ variant?: 'app' | 'word' | 'vscode' | 'cmd'; compact?: boolean }>(), {
  variant: 'app',
  compact: false,
})

const { skin, setSkin } = useSkin()
const root = ref<HTMLElement | null>(null)
const menu = ref<HTMLElement | null>(null)
const open = ref(false)
const menuStyle = ref<Record<string, string>>({})

const MENU_WIDTH = 268

function toggle(): void {
  if (open.value) {
    open.value = false
    return
  }
  const rect = root.value?.getBoundingClientRect()
  if (rect) {
    const left = Math.max(8, Math.min(window.innerWidth - MENU_WIDTH - 8, rect.right - MENU_WIDTH))
    const estimated = 318
    const below = rect.bottom + 6
    const top = below + estimated > window.innerHeight ? Math.max(8, rect.top - estimated - 6) : below
    menuStyle.value = { left: `${left}px`, top: `${top}px`, width: `${MENU_WIDTH}px` }
  }
  open.value = true
}

function pick(option: SkinOption): void {
  if (!option.available) return
  setSkin(option.id)
  open.value = false
}

function onDocPointerDown(event: PointerEvent): void {
  if (!open.value) return
  const target = event.target as Node
  if (root.value?.contains(target) || menu.value?.contains(target)) return
  open.value = false
}

function onViewportChange(): void {
  if (open.value) open.value = false
}

onMounted(() => {
  document.addEventListener('pointerdown', onDocPointerDown, true)
  window.addEventListener('resize', onViewportChange)
  window.addEventListener('scroll', onViewportChange, true)
})

onBeforeUnmount(() => {
  document.removeEventListener('pointerdown', onDocPointerDown, true)
  window.removeEventListener('resize', onViewportChange)
  window.removeEventListener('scroll', onViewportChange, true)
})
</script>

<template>
  <div ref="root" class="gap-skin-picker" :class="`gap-skin-picker--${variant}`">
    <button
      type="button"
      class="gap-skin-trigger"
      :class="{ 'is-compact': compact }"
      :title="compact ? '换皮肤（伪装模式）' : undefined"
      @click.stop="toggle"
    >
      <n-icon :component="ColorPaletteOutline" :size="compact ? 16 : 15" />
      <span v-if="!compact">{{ variant === 'word' || variant === 'vscode' ? '换皮肤' : '皮肤' }}</span>
    </button>

    <Teleport to="body">
      <div v-if="open" ref="menu" class="gap-skin-menu" :style="menuStyle" @pointerdown.stop>
        <div class="gap-skin-head">
          <div class="gap-skin-title">伪装皮肤</div>
          <div class="gap-skin-sub">在别人眼皮底下背两个词</div>
        </div>
        <button
          v-for="option in SKIN_OPTIONS"
          :key="option.id"
          type="button"
          class="gap-skin-item"
          :class="{ 'is-active': option.id === skin }"
          :disabled="!option.available"
          @click="pick(option)"
        >
          <span class="gap-skin-thumb" :class="`is-${option.id}`" aria-hidden="true">
            <span class="gap-skin-thumb-dot" />
            <span class="gap-skin-thumb-line" />
            <span class="gap-skin-thumb-line short" />
          </span>
          <span class="gap-skin-meta">
            <span class="gap-skin-name">
              {{ option.name }}
              <em v-if="!option.available">即将上线</em>
            </span>
            <span class="gap-skin-desc">{{ option.desc }}</span>
          </span>
          <span v-if="option.id === skin" class="gap-skin-check">✓</span>
        </button>
        <div class="gap-skin-foot">只影响背单词页和复习窗口，其他页面保持原样</div>
      </div>
    </Teleport>
  </div>
</template>

<style scoped>
.gap-skin-trigger {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  border: 1px solid var(--color-line);
  border-radius: 999px;
  background: var(--color-canvas);
  padding: 5px 11px;
  color: var(--color-muted);
  font: inherit;
  font-size: 12px;
  line-height: 1;
  cursor: pointer;
  transition:
    border-color 140ms ease,
    color 140ms ease,
    background-color 140ms ease;
}

.gap-skin-trigger:hover {
  border-color: color-mix(in srgb, var(--color-brand) 42%, var(--color-line));
  color: var(--color-ink);
}

.gap-skin-trigger.is-compact {
  padding: 5px;
  border-radius: 7px;
  background: transparent;
}

.gap-skin-picker--word .gap-skin-trigger {
  border-radius: 3px;
  border-color: #d6d6d6;
  background: #fff;
  padding: 4px 10px;
  color: #444;
}

.gap-skin-picker--word .gap-skin-trigger.is-compact {
  padding: 5px 7px;
}

.gap-skin-picker--vscode .gap-skin-trigger {
  border-color: transparent;
  background: transparent;
  padding: 4px 6px;
  color: #cccccc;
}

.gap-skin-picker--vscode .gap-skin-trigger:hover {
  background: rgb(255 255 255 / 0.12);
  color: #ffffff;
}

.gap-skin-picker--cmd .gap-skin-trigger {
  border-color: #cfcfcf;
  background: #ffffff;
  padding: 4px 6px;
  color: #333333;
}

.gap-skin-picker--cmd .gap-skin-trigger:hover {
  border-color: #0078d7;
  background: #ffffff;
  color: #0078d7;
}

.gap-skin-picker--word .gap-skin-trigger:hover {
  border-color: #2b579a;
  color: #2b579a;
}
</style>