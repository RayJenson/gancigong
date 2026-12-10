<script setup lang="ts">
import { computed, reactive, ref, watch } from 'vue'
import { NButton, NIcon, NInput, NModal, NRadioButton, NRadioGroup, useMessage } from 'naive-ui'
import { FolderOpenOutline, LinkOutline, PlayCircleOutline } from '@vicons/ionicons5'
import type { ContextMaterial, ContextSourceType } from '@shared/types'

const props = defineProps<{
  show: boolean
  /** 新集挂在哪个组下 */
  groupId: number | null
}>()
const emit = defineEmits<{
  (e: 'update:show', value: boolean): void
  (e: 'created', material: ContextMaterial): void
}>()

const message = useMessage()
const saving = ref(false)

const draft = reactive({
  title: '',
  kind: 'local' as ContextSourceType,
  localPath: '',
  localName: '',
  url: '',
  subtitlePath: '',
  subtitleName: '',
})

function reset(): void {
  draft.title = ''
  draft.kind = 'local'
  draft.localPath = ''
  draft.localName = ''
  draft.url = ''
  draft.subtitlePath = ''
  draft.subtitleName = ''
}

watch(
  () => props.show,
  (open) => {
    if (open) reset()
  }
)

function stripExt(name: string): string {
  return name.replace(/\.[^.]+$/, '')
}

async function pickSubtitle(): Promise<void> {
  try {
    const pick = await window.ganci.contextPickSubtitle()
    if (!pick) return
    draft.subtitlePath = pick.path
    draft.subtitleName = pick.name
    if (!draft.title.trim()) draft.title = stripExt(pick.name)
  } catch (err) {
    message.error(err instanceof Error ? err.message : '选择字幕失败')
  }
}

async function pickVideo(): Promise<void> {
  try {
    const pick = await window.ganci.contextPickVideo()
    if (!pick) return
    draft.localPath = pick.path
    draft.localName = pick.name
    if (!draft.title.trim()) draft.title = stripExt(pick.name)
  } catch (err) {
    message.error(err instanceof Error ? err.message : '选择视频失败')
  }
}

const urlValid = computed(() => /^https?:\/\/\S+$/i.test(draft.url.trim()))
const hasSubtitle = computed(() => draft.subtitleName.length > 0)
const subtitleLabel = computed(
  () => draft.subtitleName || 'SRT / VTT / TXT，字幕只是复制一份到数据目录'
)

const canSave = computed(() => {
  if (!draft.title.trim() || !draft.subtitlePath) return false
  if (draft.kind === 'local') return Boolean(draft.localPath)
  if (draft.kind === 'url') return urlValid.value
  return true
})

async function save(): Promise<void> {
  if (!canSave.value || saving.value) return
  saving.value = true
  try {
    const source =
      draft.kind === 'local' ? draft.localPath : draft.kind === 'url' ? draft.url.trim() : ''
    const material = await window.ganci.contextMaterialCreate(
      props.groupId,
      draft.title.trim(),
      draft.kind,
      source,
      draft.subtitlePath,
      null
    )
    emit('update:show', false)
    emit('created', material)
    message.success('材料已保存')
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
    class="ctx-dialog"
    title="新建一集"
    :bordered="false"
    :mask-closable="!saving"
    style="width: 560px; max-width: calc(100vw - 48px)"
    @update:show="emit('update:show', $event)"
  >
    <div class="form">
      <label class="field">
        <span class="label">标题</span>
        <NInput v-model:value="draft.title" placeholder="比如：TED · 如何培养韧性" :maxlength="60" />
      </label>

      <div class="field">
        <span class="label">视频来源</span>
        <NRadioGroup v-model:value="draft.kind" size="small">
          <NRadioButton value="local">本地视频</NRadioButton>
          <NRadioButton value="url">网络地址</NRadioButton>
          <NRadioButton value="none">只看字幕</NRadioButton>
        </NRadioGroup>
      </div>

      <div v-if="draft.kind === 'local'" class="field">
        <span class="label">视频文件</span>
        <div class="picker">
          <NButton size="small" secondary @click="pickVideo">
            <template #icon><NIcon :component="FolderOpenOutline" /></template>
            选择视频
          </NButton>
          <span class="picked" :class="{ empty: !draft.localName }">
            {{ draft.localName || '支持 mp4 / webm / m3u8，MKV 这类容器 WebView 解不了' }}
          </span>
        </div>
      </div>

      <div v-else-if="draft.kind === 'url'" class="field">
        <span class="label">视频地址</span>
        <NInput v-model:value="draft.url" placeholder="https://example.com/video.m3u8 或 B 站视频页地址">
          <template #prefix><NIcon :component="LinkOutline" /></template>
        </NInput>
        <p class="hint">直链 mp4 / m3u8 可以直接播；YouTube、哔哩哔哩只能嵌入播放，字幕要手动对照。</p>
      </div>

      <div v-else class="field">
        <div class="notice">
          <NIcon :component="PlayCircleOutline" :size="16" />
          <span>不看视频也行：只把字幕当成一篇「自己的词密集出现」的阅读材料。</span>
        </div>
      </div>

      <div class="field">
        <span class="label">字幕文件（必选）</span>
        <div class="picker">
          <NButton size="small" secondary @click="pickSubtitle">
            <template #icon><NIcon :component="FolderOpenOutline" /></template>
            选择字幕
          </NButton>
          <span class="picked" :class="{ empty: !hasSubtitle }">{{ subtitleLabel }}</span>
        </div>
      </div>

      <p class="copyright">
        内容由你提供：软件不内置、不分发、不缓存任何第三方视频或字幕。网络视频只做地址嵌入，不落地。
      </p>
    </div>

    <template #footer>
      <div class="footer">
        <NButton quaternary :disabled="saving" @click="emit('update:show', false)">取消</NButton>
        <NButton type="primary" :disabled="!canSave" :loading="saving" @click="save">创建这一集</NButton>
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

.label em {
  font-style: normal;
  font-weight: 500;
  color: var(--pink-ink);
}

.picker {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
}

.picked {
  overflow: hidden;
  font-size: 12.5px;
  color: var(--ink-2);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.picked.empty {
  color: var(--muted-2);
}

.hint {
  margin: 0;
  font-size: 11.5px;
  line-height: 1.6;
  color: var(--muted);
}

.notice {
  display: flex;
  align-items: center;
  gap: 8px;
  border-radius: 12px;
  background: var(--soft-blue);
  padding: 10px 12px;
  font-size: 12.5px;
  color: var(--ink-2);
}

.copyright {
  margin: 0;
  border-radius: 12px;
  background: var(--surface-2);
  padding: 10px 12px;
  font-size: 11.5px;
  line-height: 1.7;
  color: var(--muted);
}

.footer {
  display: flex;
  justify-content: flex-end;
  gap: 10px;
}
</style>
