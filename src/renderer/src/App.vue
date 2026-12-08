<script setup lang="ts">
import { computed, onMounted } from 'vue'
import { useRoute } from 'vue-router'
import {
  darkTheme,
  dateZhCN,
  NConfigProvider,
  NDialogProvider,
  NMessageProvider,
  zhCN,
  type GlobalThemeOverrides,
} from 'naive-ui'
import AppShell from './components/AppShell.vue'
import TtsNotifier from './components/TtsNotifier.vue'
import { mixHex, type AccentModeColors } from './lib/accents'
import { useAppStore } from './stores/app'

const store = useAppStore()
const route = useRoute()
/** 悬浮球/快捷菜单是透明窗口，不能铺自定义壁纸 */
const floatWindow = computed(() => route.meta.floatWindow === true)

onMounted(() => {
  void store.initTheme()
})

const fontFamily = "'Segoe UI', 'PingFang SC', 'Microsoft YaHei', system-ui, sans-serif"

const activeColors = computed<AccentModeColors>(() =>
  store.resolvedTheme === 'dark' ? store.activeAccent.dark : store.activeAccent.light
)

const lightOverrides = computed<GlobalThemeOverrides>(() => {
  const c = activeColors.value
  return {
    common: {
      primaryColor: c.fill,
      primaryColorHover: c.hover,
      primaryColorPressed: c.press,
      primaryColorSuppl: c.fill,
      errorColor: '#E75F76',
      warningColor: '#F2B94B',
      successColor: '#44B9A6',
      infoColor: '#4D70F5',
      borderRadius: '10px',
      fontFamily,
      textColorBase: '#202B59',
      textColor1: '#202B59',
      textColor2: '#465176',
      textColor3: '#6A7490',
      borderColor: '#E8EBF4',
      dividerColor: '#E8EBF4',
      bodyColor: '#FFFFFF',
      cardColor: '#FFFFFF',
      modalColor: '#FFFFFF',
      popoverColor: '#FFFFFF',
    },
    Card: { borderRadius: '22px' },
    DataTable: {
      thColor: '#F8F9FE',
      tdColor: '#FFFFFF',
      borderColor: '#E8EBF4',
      thFontWeight: '600',
    },
    Button: { fontWeight: '600', textColorTextPrimary: c.brand },
    Tag: { borderRadius: '4px' },
  }
})

const darkOverrides = computed<GlobalThemeOverrides>(() => {
  const c = activeColors.value
  const surface = mixHex(c.fill, 10, '#151B2E')
  const surface2 = mixHex(c.fill, 12, '#1A2137')
  const line = mixHex(c.fill, 16, '#262F4A')
  return {
    common: {
      primaryColor: c.fill,
      primaryColorHover: c.hover,
      primaryColorPressed: c.press,
      primaryColorSuppl: c.fill,
      errorColor: '#F07C90',
      warningColor: '#F2B94B',
      successColor: '#5FD0BD',
      infoColor: '#9DB4FF',
      borderRadius: '10px',
      fontFamily,
      textColorBase: '#EAEEFF',
      textColor1: '#EAEEFF',
      textColor2: '#B9C2E2',
      textColor3: '#9AA3C6',
      borderColor: line,
      dividerColor: line,
      bodyColor: '#0E1220',
      cardColor: surface,
      modalColor: surface,
      popoverColor: surface2,
    },
    Card: { borderRadius: '22px' },
    DataTable: {
      thColor: surface2,
      tdColor: surface,
      borderColor: line,
      thFontWeight: '600',
    },
    Button: {
      fontWeight: '600',
      textColorPrimary: c.onBrand,
      textColorHoverPrimary: c.onBrand,
      textColorPressedPrimary: c.onBrand,
      textColorFocusPrimary: c.onBrand,
      textColorTextPrimary: c.brand,
      textColorTextHoverPrimary: c.brand,
      textColorTextPressedPrimary: c.brand,
    },
    Tag: { borderRadius: '4px' },
  }
})
</script>

<template>
  <div v-if="store.themeBackgroundUrl && !floatWindow" class="skin-bg" aria-hidden="true">
    <!-- 用 img 承载大图：CSS 变量的值长度有上限，data URL 超过约 2MB 会被浏览器丢弃 -->
    <img class="skin-image" :src="store.themeBackgroundUrl" alt="" draggable="false" decoding="async" />
    <div class="skin-scrim" />
  </div>

  <n-config-provider
    :theme="store.resolvedTheme === 'dark' ? darkTheme : null"
    :theme-overrides="store.resolvedTheme === 'dark' ? darkOverrides : lightOverrides"
    :locale="zhCN"
    :date-locale="dateZhCN"
  >
    <n-message-provider>
      <n-dialog-provider>
        <TtsNotifier />
        <AppShell />
      </n-dialog-provider>
    </n-message-provider>
  </n-config-provider>
</template>

<style scoped>
.skin-bg {
  position: fixed;
  inset: 0;
  /* 低于内容但高于 body 背景：#app 已建立层叠上下文 */
  z-index: -1;
  overflow: hidden;
  contain: strict;
  /* 固定背景单独成层，滚动时不再重绘整张壁纸 */
  will-change: transform;
  pointer-events: none;
}

.skin-image {
  position: absolute;
  inset: 0;
  height: 100%;
  width: 100%;
  object-fit: cover;
  object-position: center;
  user-select: none;
}

.skin-scrim {
  position: absolute;
  inset: 0;
  background: var(--canvas);
  opacity: calc(0.94 - var(--skin-strength) * 0.82);
  transition: opacity 200ms ease;
}
</style>
