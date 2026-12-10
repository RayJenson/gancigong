<script setup lang="ts">
import { computed, reactive, ref, watch } from 'vue'
import { NButton, NIcon, NInput, NModal, useMessage } from 'naive-ui'
import { ImageOutline, TrashOutline } from '@vicons/ionicons5'
import { hueOf, mediaUrl } from '@renderer/lib/context-media'
import type { ContextGroup } from '@shared/types'

const props = defineProps<{
  show: boolean
  group: ContextGroup | null
}>()

const emit = defineEmits<{
  (e: 'update:show', value: boolean): void
  (e: 'saved', group: ContextGroup): void
}>()

const message = useMessage()
const saving = ref(false)
const coverPreview = ref('')

const draft = reactive({
  title: '',
  description: '',
  cover: '',
})

const isEdit = computed(() => props.group !== null)

const placeholderStyle = computed(() => {
  const hue = hueOf(draft.title || '语境学习')
  return {
    background: `linear-gradient(135deg, hsl(${hue} 62% 88%), hsl(${(hue + 28) % 360} 56% 76%))`,
  }
})

watch(
  () => props.show,
  async (open) => {
    if (!open) return
    draft.title = props.group?.title ?? ''
    draft.description = props.group?.description ?? ''
    draft.cover = props.group?.cover ?? ''
    coverPreview.value = draft.cover ? await mediaUrl(draft.cover) : ''
  }
)

async function pickCover(): Promise<void> {
  try {
    const pick = await window.ganci.contextPickCover()
    if (!pick) return
    draft.cover = pick.path
    coverPreview.value = await mediaUrl(pick.path)
  } catch (err) {
    message.error(err instanceof Error ? err.message : '选择封面失败')
  }
}

function clearCover(): void {
  draft.cover = ''
  coverPreview.value = ''
}

const canSave = computed(() => draft.title.trim().length > 0)

async function save(): Promise<void> {
  if (!canSave.value || saving.value) return
  saving.value = true
  try {
    const cover = draft.cover || null
    const group = props.group
      ? await window.ganci.contextGroupUpdate(
          props.group.id,
          draft.title.trim(),
          draft.description,
          cover ?? ''
        )
      : await window.ganci.contextGroupCreate(draft.title.trim(), draft.description, cover)
    emit('update:show', false)
    emit('saved', group)
    message.success(props.group ? '组信息已更新' : '组已创建')
  } catch (err) {
    message.error(err instanceof Error ? err.message : '保存失败')
  } finally {
    saving.value = false
  }
}
</script>

<template>
  <NModal
    :show="show"
    preset="card"
    class="group-dialog"
    :title="isEdit ? '编辑分组' : '新建分组'"
    :bordered="false"
    :mask-closable="!saving"
    style="width: 560px; max-width: calc(100vw - 48px)"
    @update:show="emit('update:show', $event)"
  >
    <div class="form">
      <div class="cover-row">
        <div class="cover" :style="coverPreview ? undefined : placeholderStyle">
          <img v-if="coverPreview" :src="coverPreview" alt="组封面" />
          <span v-else class="cover-text">{{ (draft.title || '组').slice(0, 2) }}</span>
        </div>
        <div class="cover-actions">
          <p class="cover-title">组封面</p>
          <p class="cover-hint">不设也能用：会自动拿第一集的封面顶上。</p>
          <div class="cover-buttons">
            <NButton size="small" secondary @click="pickCover">
              <template #icon><NIcon :component="ImageOutline" /></template>
              选择图片
            </NButton>
            <NButton v-if="coverPreview" size="small" quaternary @click="clearCover">
              <template #icon><NIcon :component="TrashOutline" /></template>
              移除
            </NButton>
          </div>
        </div>
      </div>

      <label class="field">
        <span class="label">组名</span>
        <NInput v-model:value="draft.title" placeholder="比如：TED · 逆境与选择" :maxlength="60" />
      </label>

      <label class="field">
        <span class="label">简介</span>
        <NInput
          v-model:value="draft.description"
          type="textarea"
          placeholder="这一组是干什么的、适合什么时候看，写在右侧面板会让播放页更像个正经课程。"
          :autosize="{ minRows: 3, maxRows: 6 }"
          :maxlength="400"
        />
      </label>
    </div>

    <template #footer>
      <div class="footer">
        <NButton quaternary :disabled="saving" @click="emit('update:show', false)">取消</NButton>
        <NButton type="primary" :disabled="!canSave" :loading="saving" @click="save">
          {{ isEdit ? '保存' : '创建' }}
        </NButton>
      </div>
    </template>
  </NModal>
</template>

<style scoped>
.form {
  display: flex;
  flex-direction: column;
  gap: 16px;
}

.cover-row {
  display: flex;
  gap: 16px;
}

.cover {
  display: flex;
  width: 168px;
  height: 95px;
  flex: none;
  align-items: center;
  justify-content: center;
  overflow: hidden;
  border-radius: 12px;
  background: var(--soft);
}

.cover img {
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.cover-text {
  font-size: 24px;
  font-weight: 700;
  color: rgb(40 50 80 / 0.55);
  letter-spacing: 1px;
}

.cover-actions {
  display: flex;
  min-width: 0;
  flex-direction: column;
  justify-content: center;
  gap: 4px;
}

.cover-title {
  margin: 0;
  font-size: 12.5px;
  font-weight: 600;
  color: var(--ink-2);
}

.cover-hint {
  margin: 0;
  font-size: 11px;
  line-height: 1.6;
  color: var(--muted-2);
}

.cover-buttons {
  display: flex;
  gap: 8px;
  margin-top: 4px;
}

.field {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.label {
  font-size: 12.5px;
  font-weight: 600;
  color: var(--ink-2);
}

.footer {
  display: flex;
  justify-content: flex-end;
  gap: 10px;
}
</style>
