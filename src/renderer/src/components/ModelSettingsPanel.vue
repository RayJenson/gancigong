<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { NButton, NIcon, useDialog, useMessage } from 'naive-ui'
import { AddOutline, CreateOutline, TrashOutline } from '@vicons/ionicons5'
import AiProviderDialog from '@renderer/components/AiProviderDialog.vue'
import type { AiModel, AiProvider } from '@shared/types'

const emit = defineEmits<{
  /** 服务商或模型有变动，通知外面重载列表 */
  (e: 'changed'): void
}>()

const message = useMessage()
const dialog = useDialog()

const providers = ref<AiProvider[]>([])
const models = ref<AiModel[]>([])
const loading = ref(true)
const testingId = ref(0)

const editorOpen = ref(false)
const editing = ref<AiProvider | null>(null)
const editingModels = ref<string[]>([])

const totalModels = computed(() => models.value.length)

async function loadAll(): Promise<void> {
  try {
    providers.value = await window.ganci.aiProvidersList()
    models.value = await window.ganci.aiModelsList()
  } catch (err) {
    message.error(err instanceof Error ? err.message : '读取模型配置失败')
  } finally {
    loading.value = false
  }
}

function modelsOf(providerId: number): AiModel[] {
  return models.value.filter((m) => m.providerId === providerId)
}

function openNew(): void {
  editing.value = null
  editingModels.value = []
  editorOpen.value = true
}

function openEdit(provider: AiProvider): void {
  editing.value = provider
  editingModels.value = modelsOf(provider.id).map((m) => m.model)
  editorOpen.value = true
}

async function onSaved(provider: AiProvider, chosen: string[]): Promise<void> {
  try {
    await window.ganci.aiModelsSet(provider.id, chosen)
    await loadAll()
    emit('changed')
  } catch (err) {
    message.error(err instanceof Error ? err.message : '保存模型失败')
  }
}

async function testModel(model: AiModel): Promise<void> {
  testingId.value = model.id
  try {
    const reply = await window.ganci.aiModelTest(model.id)
    message.success(`${model.model}：${reply}`)
  } catch (err) {
    message.error(err instanceof Error ? err.message : '测试失败')
  } finally {
    testingId.value = 0
  }
}

function removeProvider(provider: AiProvider): void {
  dialog.warning({
    title: '删除这个服务商？',
    content: `「${provider.name}」和它下面的 ${modelsOf(provider.id).length} 个模型配置都会删掉。`,
    positiveText: '删除',
    negativeText: '取消',
    onPositiveClick: async () => {
      try {
        await window.ganci.aiProviderDelete(provider.id)
        await loadAll()
        emit('changed')
        message.success('已删除')
      } catch (err) {
        message.error(err instanceof Error ? err.message : '删除失败')
      }
    },
  })
}

onMounted(loadAll)
</script>

<template>
  <div class="model-panel">
    <div class="toolbar">
      <span class="count">{{ providers.length }} 家服务商 · {{ totalModels }} 个模型</span>
      <NButton size="small" secondary @click="openNew">
        <template #icon><NIcon :component="AddOutline" /></template>
        添加服务商
      </NButton>
    </div>

    <div v-if="loading" class="note">正在读取配置…</div>

    <div v-else-if="!providers.length" class="blank">
      <p>还没有配置任何模型。点「添加服务商」，选一家、填 API Key、拉取模型后勾选即可。</p>
    </div>

    <div v-else class="providers">
      <article v-for="provider in providers" :key="provider.id" class="provider">
        <header class="provider-head">
          <div class="provider-info">
            <span class="provider-name">{{ provider.name }}</span>
            <span class="provider-base">{{ provider.baseUrl }}</span>
          </div>
          <NButton size="tiny" quaternary @click="openEdit(provider)">
            <template #icon><NIcon :component="CreateOutline" /></template>
            编辑
          </NButton>
          <NButton size="tiny" quaternary @click="removeProvider(provider)">
            <template #icon><NIcon :component="TrashOutline" /></template>
            删除
          </NButton>
        </header>

        <div class="chips">
          <span v-for="model in modelsOf(provider.id)" :key="model.id" class="chip">
            <span class="chip-name">{{ model.model }}</span>
            <button
              type="button"
              class="chip-test"
              :disabled="testingId === model.id"
              @click="testModel(model)"
            >
              {{ testingId === model.id ? '测试中' : '测试' }}
            </button>
          </span>
          <span v-if="!modelsOf(provider.id).length" class="chip-empty">
            还没勾选模型，点「编辑」拉取
          </span>
        </div>
      </article>
    </div>

    <p class="foot-note">
      Key 存放在本机数据库；翻译时只有字幕文本会发给你选中的服务商。删除服务商会连带删掉它的模型配置。
    </p>

    <AiProviderDialog
      v-model:show="editorOpen"
      :provider="editing"
      :models="editingModels"
      @saved="onSaved"
    />
  </div>
</template>

<style scoped>
.model-panel {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.toolbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}

.count {
  font-size: 11.5px;
  color: var(--muted);
}

.providers {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.provider {
  border: 1px solid var(--line);
  border-radius: 12px;
  padding: 10px 12px;
}

.provider-head {
  display: flex;
  align-items: center;
  gap: 6px;
}

.provider-info {
  display: flex;
  min-width: 0;
  flex: 1;
  flex-direction: column;
  gap: 2px;
}

.provider-name {
  font-size: 12.5px;
  font-weight: 650;
  color: var(--ink);
}

.provider-base {
  overflow: hidden;
  font-size: 10.5px;
  color: var(--muted-2);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.chips {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  margin-top: 9px;
}

.chip {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  border: 1px solid var(--line);
  border-radius: 999px;
  padding: 2px 4px 2px 10px;
  background: var(--soft);
}

.chip-name {
  font-size: 11px;
  color: var(--ink-2);
}

.chip-test {
  border: 0;
  border-radius: 999px;
  padding: 1px 8px;
  background: var(--surface);
  font: inherit;
  font-size: 10px;
  color: var(--muted-ink);
  cursor: pointer;
}

.chip-test:hover:not(:disabled) {
  color: var(--primary);
}

.chip-test:disabled {
  opacity: 0.6;
  cursor: default;
}

.chip-empty {
  font-size: 11px;
  color: var(--muted-2);
}

.note {
  padding: 30px;
  text-align: center;
  font-size: 12.5px;
  color: var(--muted);
}

.blank p {
  margin: 0;
  padding: 22px 0;
  font-size: 12.5px;
  line-height: 1.8;
  color: var(--muted-ink);
}

.foot-note {
  margin: 0;
  font-size: 10.5px;
  line-height: 1.6;
  color: var(--muted-2);
}
</style>
