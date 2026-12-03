import { computed, ref } from 'vue'

/** 背单词/记单词的伪装皮肤；default 是赶词工原本的界面 */
export type SkinId = 'default' | 'word' | 'vscode' | 'cmd'

export interface SkinOption {
  id: SkinId
  name: string
  desc: string
  available: boolean
}

export const SKIN_OPTIONS: SkinOption[] = [
  { id: 'default', name: '默认外观', desc: '赶词工原本的样子', available: true },
  { id: 'word', name: 'Word 文档', desc: '季度总结里夹带几个词', available: true },
  { id: 'vscode', name: 'VS Code', desc: '代码注释里夹带单词', available: true },
  { id: 'cmd', name: 'CMD 终端', desc: '命令行里跑个脚本', available: true },
]

const SKIN_KEY = 'ganci.skin'
const VALID: SkinId[] = ['default', 'word', 'vscode', 'cmd']

function read(): SkinId {
  try {
    const raw = localStorage.getItem(SKIN_KEY)
    if (raw && VALID.includes(raw as SkinId)) return raw as SkinId
  } catch {
    /* 隐私模式或存储被禁用时按默认皮肤渲染 */
  }
  return 'default'
}

const skin = ref<SkinId>(read())

export function setSkin(next: SkinId): void {
  if (skin.value === next) return
  skin.value = next
  try {
    localStorage.setItem(SKIN_KEY, next)
  } catch {
    /* 写不进去只影响下次启动，不打断本次切换 */
  }
}

export function useSkin() {
  return {
    skin,
    isWord: computed(() => skin.value === 'word'),
    isVscode: computed(() => skin.value === 'vscode'),
    setSkin,
  }
}

// 主窗口和复习窗口同源，另一边切换皮肤时跟着更新
if (typeof window !== 'undefined') {
  window.addEventListener('storage', (event) => {
    if (event.key === SKIN_KEY) skin.value = read()
  })
}