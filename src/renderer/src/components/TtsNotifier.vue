<script setup lang="ts">
/**
 * 在线语音连不上时的「第一次」提示。
 * 挂在 NMessageProvider 里才能用 message API，本身不渲染任何东西。
 */
import { onBeforeUnmount, onMounted } from 'vue'
import { useMessage } from 'naive-ui'
import { setTtsFallbackHandler } from '@renderer/lib/tts'
import type { TtsEngine } from '@shared/types'

const message = useMessage()

/** 不同引擎挂掉的原因和补救办法不一样，别给一句通用废话 */
function advice(engine: TtsEngine): string {
  if (engine === 'youdao') {
    return '可在「设置 → 发音引擎」换成 Edge TTS 或系统自带。'
  }
  return '可在「设置 → 发音引擎」换成有道发音（国内直连），或给 Edge 填一个 HTTP 代理。'
}

onMounted(() => {
  setTtsFallbackHandler((error, engine) => {
    const reason = error.length > 80 ? `${error.slice(0, 80)}…` : error
    message.warning(
      `在线语音连不上，本次已改用系统发音。\n${advice(engine)}${reason ? `\n原因：${reason}` : ''}`,
      { duration: 10_000 }
    )
  })
})

onBeforeUnmount(() => setTtsFallbackHandler(null))
</script>

<template>
  <i style="display: none" aria-hidden="true" />
</template>