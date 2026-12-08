/// <reference types="vite/client" />

import type { GanciApi } from '@shared/types'

declare global {
  interface Window {
    ganci: GanciApi
    /** 纯浏览器里跑的是内存假数据，界面据此提示「预览模式」 */
    __GANCI_MOCK__?: boolean
  }

  /** 构建时由 vite.tauri.config.ts 从 package.json 注入 */
  const __APP_VERSION__: string
}

declare module '*.vue' {
  import type { DefineComponent } from 'vue'
  const component: DefineComponent<Record<string, unknown>, Record<string, unknown>, unknown>
  export default component
}

export {}
