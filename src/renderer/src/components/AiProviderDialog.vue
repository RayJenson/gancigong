<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { NButton, NIcon, NInput, NModal, NSelect, useMessage } from 'naive-ui'
import { CloudDownloadOutline, InformationCircleOutline } from '@vicons/ionicons5'
import type { AiProvider } from '@shared/types'

const props = defineProps<{
  show: boolean
  /** 传 null = 新建 */
  provider: AiProvider | null
  /** 该服务商已保存的模型 */
  models: string[]
}>()

const emit = defineEmits<{
  (e: 'update:show', value: boolean): void
  (e: 'saved', provider: AiProvider, models: string[]): void
}>()

const message = useMessage()
const saving = ref(false)
const fetching = ref(false)

const name = ref('')
const baseUrl = ref('')
const apiKey = ref('')
/** 从接口拉到的候选模型 */
const available = ref<string[]>([])
/** 用户勾选的模型 */
const selected = ref<string[]>([])
/** 接口拉不到时允许手填 */
const manual = ref('')

const PRESETS = [
  { name: 'ChatGPT (OpenAI)', baseUrl: 'https://api.openai.com/v1' },
  {
    name: 'Gemini (Google)',
    baseUrl: 'https://generativelanguage.googleapis.com/v1beta/openai',
  },
  { name: 'Grok (xAI)', baseUrl: 'https://api.x.ai/v1' },
  { name: 'MiniMax', baseUrl: 'https://api.minimax.chat/v1' },
  { name: 'Kimi (月之暗面)', baseUrl: 'https://api.moonshot.cn/v1' },
  { name: 'GLM (智谱)', baseUrl: 'https://open.bigmodel.cn/api/paas/v4' },
  {
    name: '通义千问 (阿里)',
    baseUrl: 'https://dashscope.aliyuncs.com/compatible-mode/v1',
  },
  { name: '豆包 (字节)', baseUrl: 'https://ark.cn-beijing.volces.com/api/v3' },
  { name: 'DeepSeek', baseUrl: 'https://api.deepseek.com/v1' },
]

const presetOptions = [
  ...PRESETS.map((item, index) => ({ label: item.name, value: index })),
  { label: '自定义（手填 Base URL）', value: -1 },
]

const modelOptions = computed(() =>
  available.value.map((item) => ({ label: item, value: item }))
)

watch(
  () => props.show,
  (open) => {
    if (!open) return
    name.value = props.provider?.name ?? ''
    baseUrl.value = props.provider?.baseUrl ?? ''
    apiKey.value = props.provider?.apiKey ?? ''
    available.value = [...props.models]
    selected.value = [...props.models]
    manual.value = ''
  }
)

function applyPreset(index: number | null): void {
  if (index == null) return
  if (index < 0) {
    name.value = name.value || '自定义服务商'
    baseUrl.value = ''
    return
  }
  const preset = PRESETS[index]
  name.value = preset.name
  baseUrl.value = preset.baseUrl
}

async function fetchModels(): Promise<void> {
  if (fetching.value) return
  if (!baseUrl.value.trim()) {
    message.warning('先填 Base URL')
    return
  }
  fetching.value = true
  try {
    const list = await window.ganci.aiFetchModels(baseUrl.value.trim(), apiKey.value.trim())
    available.value = list
    // 保留已选里的交集，再默认勾上原来选的
    selected.value = selected.value.filter((item) => list.includes(item))
    message.success(`拉到 ${list.length} 个模型，勾选你要用的`)
  } catch (err) {
    available.value = []
    message.error(err instanceof Error ? err.message : '拉取模型失败，可以手动填')
  } finally {
    fetching.value = false
  }
}

function addManual(): void {
  const value = manual.value.trim()
  if (!value) return
  if (!available.value.includes(value)) available.value = [value, ...available.value]
  if (!selected.value.includes(value)) selected.value = [...selected.value, value]
  manual.value = ''
}

async function save(): Promise<void> {
  if (saving.value) return
  if (!name.value.trim() || !baseUrl.value.trim()) {
    message.warning('服务商名称和 Base URL 都要填')
    return
  }
  saving.value = true
  try {
    const saved = await window.ganci.aiProviderSave({
      id: props.provider?.id ?? 0,
      name: name.value.trim(),
      baseUrl: baseUrl.value.trim(),
      apiKey: apiKey.value.trim(),
      createdAt: 0,
    })
    emit('update:show', false)
    emit('saved', saved, selected.value)
    message.success('已保存')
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
    :title="provider ? '编辑服务商' : '添加服务商'"
    :bordered="false"
    :mask-closable="!saving"
    style="width: 620px; max-width: calc(100vw - 48px)"
    @update:show="emit('update:show', $event)"
  >
    <div class="form">
      <label class="field">
        <span>服务商</span>
        <NSelect
          :options="presetOptions"
          size="small"
          placeholder="选一个常见服务商，或自定义"
          @update:value="applyPreset"
        />
      </label>

      <label class="field">
        <span>名称</span>
        <NInput v-model:value="name" size="small" placeholder="比如：GLM（智谱）" />
      </label>

      <label class="field">
        <span>Base URL（不带 /chat/completions）</span>
        <NInput v-model:value="baseUrl" size="small" placeholder="https://.../v1" />
      </label>

      <label class="field">
        <span>API Key</span>
        <NInput
          v-model:value="apiKey"
          type="password"
          show-password-on="click"
          size="small"
          placeholder="只存在本机数据库"
        />
      </label>

      <div class="fetch-row">
        <NButton size="small" secondary :loading="fetching" @click="fetchModels">
          <template #icon><NIcon :component="CloudDownloadOutline" /></template>
          拉取可用模型
        </NButton>
        <span class="fetch-hint">用 Key 调一次 {base}/models</span>
      </div>

      <label v-if="available.length" class="field">
        <span>选择模型（可多选）</span>
        <NSelect
          v-model:value="selected"
          multiple
          filterable
          size="small"
          :options="modelOptions"
          placeholder="勾选要用于翻译的模型"
        />
      </label>

      <div v-if="!available.length" class="manual-row">
        <NInput
          v-model:value="manual"
          size="small"
          placeholder="拉不到就手填模型名，比如 glm-4-flash"
          @keyup.enter="addManual"
        />
        <NButton size="small" tertiary @click="addManual">加入</NButton>
      </div>

      <p class="hint">
        <NIcon :component="InformationCircleOutline" :size="13" />
        有些服务商不提供 /models 接口，那就手填模型名。Key 只存本机，只有字幕文本会发出去。
      </p>
    </div>

    <template #footer>
      <div class="foot">
        <NButton quaternary @click="emit('update:show', false)">取消</NButton>
        <NButton type="primary" :loading="saving" @click="save">保存</NButton>
      </div>
    </template>
  </NModal>
</template>

<style scoped>
.form {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.field {
  display: flex;
  flex-direction: column;
  gap: 4px;
  font-size: 11.5px;
  color: var(--muted-ink);
}

.fetch-row {
  display: flex;
  align-items: center;
  gap: 10px;
}

.fetch-hint {
  font-size: 10.5px;
  color: var(--muted-2);
}

.manual-row {
  display: flex;
  gap: 8px;
}

.hint {
  display: flex;
  align-items: flex-start;
  gap: 5px;
  margin: 0;
  font-size: 10.5px;
  line-height: 1.6;
  color: var(--muted-2);
}

.foot {
  display: flex;
  justify-content: flex-end;
  gap: 10px;
}
</style>
