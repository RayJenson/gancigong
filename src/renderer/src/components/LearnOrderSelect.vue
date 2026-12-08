<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { NSelect, useMessage } from 'naive-ui'
import { useAppStore } from '@renderer/stores/app'
import type { LearnOrder } from '@shared/types'

/**
 * 词书自己的背词顺序：没设过就跟随设置页的全局值。
 * 词书级设置优先级更高，这里改完立即生效。
 */
const props = defineProps<{
  listId: number
  /** null = 跟随全局 */
  value: LearnOrder | null
}>()
const emit = defineEmits<{ saved: [order: LearnOrder | null] }>()

const message = useMessage()
const store = useAppStore()
const saving = ref(false)
/** 本地先记一份，父组件刷新慢半拍也不会看起来没生效 */
const current = ref<LearnOrder | null>(props.value)
watch(
  () => props.value,
  (v) => {
    current.value = v
  }
)

const GLOBAL_LABEL: Record<LearnOrder, string> = {
  created: '按录入顺序',
  term: '按字母顺序',
  random: '随机',
}

const globalText = computed(() => GLOBAL_LABEL[store.settings.learnOrder] ?? '按录入顺序')

const options = computed(() => [
  { label: `跟随全局（${globalText.value}）`, value: 'inherit' as const },
  { label: '按录入顺序', value: 'created' as const },
  { label: '按字母顺序', value: 'term' as const },
  { label: '随机', value: 'random' as const },
])

const note = computed(() => (current.value === null ? '这本还没单独设过' : '优先级高于全局设置'))

async function onChange(v: string): Promise<void> {
  const next = v === 'inherit' ? null : (v as LearnOrder)
  if (next === current.value || saving.value) return
  saving.value = true
  try {
    await window.ganci.listsSetOrder(props.listId, next)
    current.value = next
    emit('saved', next)
    message.success(
      next === null ? `这本词书改回跟随全局（${globalText.value}）` : `背词顺序：${GLOBAL_LABEL[next]}`
    )
  } catch (err) {
    message.error(err instanceof Error ? err.message : '设置失败')
  } finally {
    saving.value = false
  }
}
</script>

<template>
  <div class="order-pick">
    <span class="order-label">背词顺序</span>
    <n-select
      class="order-select"
      size="tiny"
      :value="current ?? 'inherit'"
      :options="options"
      :disabled="saving"
      :consistent-menu-width="false"
      @update:value="onChange"
    />
    <span class="order-note">{{ note }}</span>
  </div>
</template>

<style scoped>
.order-pick {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
  margin-top: 10px;
}

.order-label {
  font-size: 10.5px;
  font-weight: 600;
  letter-spacing: 0.04em;
  color: var(--color-muted);
}

.order-select {
  width: 172px;
}

.order-note {
  font-size: 10px;
  color: var(--color-muted);
}
</style>
