<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from 'vue'
import Editor from '@tinymce/tinymce-vue'
import 'tinymce/tinymce'
import 'tinymce-i18n/langs8/zh-CN'
import 'tinymce/icons/default'
import 'tinymce/themes/silver'
import 'tinymce/models/dom'
import 'tinymce/plugins/lists'
import 'tinymce/plugins/link'
import 'tinymce/plugins/table'
import 'tinymce/plugins/code'
import 'tinymce/skins/ui/oxide/skin.css'

const emit = defineEmits<{ ready: [] }>()

const DOC_KEY = 'ganci.word-doc.v2'

const DEFAULT_DOC = `
<h1>本周工作总结</h1>
<h2>一、本周完成</h2>
<p>完成首页改版二期联调，主流程转化率提升 6.3%；会员体系灰度上线，覆盖 12% 活跃用户。</p>
<h2>二、问题与风险</h2>
<p>需求评审环节投入时间偏多，部分二级页面方案打磨过度，下周把评审 SOP 化，并把决策权限下放给一线。</p>
<h2>三、下周计划</h2>
<p>推进存量用户分层运营策略落地，统一数据指标看板口径，继续补齐英文阅读与跨文化协作能力。</p>
<h2>四、学习改进</h2>
<p class="doc-edit-hint">本行以上内容，可以自由编辑替换文字。下方为学习区。</p>
`

const CONTENT_STYLE = `
  html {
    background: #e9e9e9;
  }
  body,
  body.mce-content-body {
    box-sizing: border-box;
    width: 210mm;
    height: 297mm;
    margin: 0 auto;
    padding: 15mm 15mm 90mm;
    overflow-y: auto;
    background: #fff;
    color: #262626;
    font-family: 'SimSun', 'Songti SC', 'STSong', serif;
    font-size: 14.5px;
    line-height: 1.5;
    box-shadow: 0 1px 2px rgb(0 0 0 / 0.06), 0 10px 30px rgb(0 0 0 / 0.12);
  }
  h1 {
    margin: 0 0 16px;
    color: #1a1a1a;
    font-family: 'SimHei', 'Heiti SC', 'Microsoft YaHei', sans-serif;
    font-size: 22px;
    font-weight: 700;
    letter-spacing: 0.5px;
    text-align: center;
  }
  h2 {
    margin: 14px 0 6px;
    color: #1f1f1f;
    font-family: 'SimHei', 'Heiti SC', 'Microsoft YaHei', sans-serif;
    font-size: 15.5px;
    font-weight: 700;
    line-height: 1.5;
  }
  p {
    margin: 0 0 6px;
  }
  p.doc-edit-hint {
    margin-top: 8px;
    color: #8c8c8c;
    font-size: 13.5px;
  }
`

function readDoc(): string {
  try {
    const raw = localStorage.getItem(DOC_KEY)
    if (raw && raw.trim()) return raw
  } catch {
    /* 读不到就用示例文档 */
  }
  return DEFAULT_DOC.trim()
}

const content = ref(readDoc())
let saveTimer: number | undefined
let ready = false

watch(content, (value) => {
  if (!ready) return
  if (saveTimer) clearTimeout(saveTimer)
  saveTimer = window.setTimeout(() => {
    try {
      localStorage.setItem(DOC_KEY, value)
    } catch {
      /* 存储满了也不打断编辑 */
    }
  }, 300)
})

function onInit(): void {
  ready = true
  emit('ready')
}

const init = {
  license_key: 'gpl',
  language: 'zh-CN',
  skin: false,
  content_css: false,
  content_style: CONTENT_STYLE,
  menubar: 'file edit view insert format tools table help',
  plugins: 'lists link table code',
  toolbar:
    'undo redo | blocks | fontfamily fontsize | bold italic underline strikethrough forecolor | alignleft aligncenter alignright alignjustify | bullist numlist outdent indent | removeformat',
  statusbar: false,
  branding: false,
  promotion: false,
  resize: false,
  elementpath: false,
  font_family_formats:
    '宋体=SimSun,宋体;黑体=SimHei,黑体;微软雅黑=Microsoft YaHei,微软雅黑;Times New Roman=Times New Roman,Times,serif;Arial=Arial,sans-serif',
  font_size_formats: '12pt 14pt 16pt 18pt 24pt 36pt',
  block_formats: '正文=p;标题 1=h1;标题 2=h2;标题 3=h3;标题 4=h4;引用=blockquote',
}

function onStorage(event: StorageEvent): void {
  if (event.key === DOC_KEY && event.newValue && event.newValue !== content.value) {
    content.value = event.newValue
  }
}

onMounted(() => window.addEventListener('storage', onStorage))

onBeforeUnmount(() => {
  window.removeEventListener('storage', onStorage)
  if (saveTimer) clearTimeout(saveTimer)
})
</script>

<template>
  <div class="word-doc-editor">
    <Editor
    v-model="content"
    :init="init"
    license-key="gpl"
    :disabled="false"
    :readonly="false"
    @init="onInit"
  />
  </div>
</template>