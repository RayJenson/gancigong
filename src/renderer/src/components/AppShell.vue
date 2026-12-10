<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { NIcon, NTooltip } from 'naive-ui'
import {
  AnalyticsOutline,
  AlertCircleOutline,
  BarbellOutline,
  BookOutline,
  ChevronBackOutline,
  ChevronForwardOutline,
  HomeOutline,
  PlayCircleOutline,
  SettingsOutline,
} from '@vicons/ionicons5'
import { useAppStore } from '@renderer/stores/app'
import { useSkin } from '@renderer/lib/skin'
import TitleBar from './TitleBar.vue'

const store = useAppStore()
const route = useRoute()
const router = useRouter()
const { skin } = useSkin()
const bare = computed(() => route.meta.bare === true)
const immersive = computed(() => route.meta.immersive === true)
/** 背单词页切到伪装皮肤时，用皮肤自己的标题栏替代应用标题栏 */
const customSkin = computed(
  () =>
    (skin.value === 'word' || skin.value === 'vscode' || skin.value === 'cmd') &&
    route.name === 'learn'
)
/** 浏览器预览跑的是内存假数据，别让人以为改动落库了 */
const isMock = window.__GANCI_MOCK__ === true

/**
 * 需要 KeepAlive 缓存的页面组件名。加新页面时在组件里写
 * `defineOptions({ name: 'XxxView' })`，再把名字加到这里。
 * 只放真正需要的页面：缓存会一直占着内存和播放器。
 */
const KEEP_ALIVE_VIEWS = ['ContextGroupView']

const RAIL_COLLAPSED_KEY = 'ganci.rail-collapsed'
const collapsed = ref(localStorage.getItem(RAIL_COLLAPSED_KEY) === '1')

function toggleRail(): void {
  collapsed.value = !collapsed.value
  localStorage.setItem(RAIL_COLLAPSED_KEY, collapsed.value ? '1' : '0')
}

const NAV = [
  { key: 'dashboard', label: '主页', icon: HomeOutline, to: '/' },
  { key: 'words', label: '词库', icon: BookOutline, to: '/words' },
  { key: 'context', label: '语境学习', icon: PlayCircleOutline, to: '/context' },
  { key: 'reinforce', label: '练习巩固', icon: BarbellOutline, to: '/reinforce' },
  { key: 'wrongs', label: '错词本', icon: AlertCircleOutline, to: '/wrongs' },
  { key: 'stats', label: '统计', icon: AnalyticsOutline, to: '/stats' },
  { key: 'settings', label: '设置', icon: SettingsOutline, to: '/settings' },
]

let unsubscribe: Array<() => void> = []

onMounted(async () => {
  if (bare.value) return
  await store.bootstrap()
  // 更新检查不挡首屏：扔到后台跑，失败了也不吭声
  void store.autoCheckUpdate()
  unsubscribe.push(window.ganci.onDataChanged(() => void store.refreshDashboard()))
  unsubscribe.push(
    window.ganci.onScheduleChanged((status) => {
      store.flow = status
      void store.refreshDashboard()
    })
  )
  unsubscribe.push(
    window.ganci.onNavigate((path) => {
      if (path.startsWith('/')) void router.push(path)
    })
  )
})

onBeforeUnmount(() => {
  unsubscribe.forEach((f) => f())
  unsubscribe = []
})
</script>

<template>
  <!-- 复习弹窗与副屏遮罩不带应用外壳 -->
  <router-view v-if="bare" />

  <div v-else class="app-frame">
    <TitleBar v-if="!customSkin" />
    <div class="app-body">
      <aside v-if="!immersive" class="rail" :class="{ 'is-collapsed': collapsed }">
        <nav class="rail-nav" aria-label="主导航">
          <N-tooltip
            v-for="item in NAV"
            :key="item.key"
            placement="right"
            :delay="120"
            :disabled="!collapsed"
          >
            <template #trigger>
              <RouterLink
                :to="item.to"
                class="nav-item"
                :class="{ active: route.meta.nav === item.key }"
                :aria-label="item.label"
              >
                <NIcon :component="item.icon" :size="17" class="nav-ico" />
                <span v-show="!collapsed" class="nav-text">{{ item.label }}</span>
              </RouterLink>
            </template>
            {{ item.label }}
          </N-tooltip>
        </nav>

        <div class="rail-divider" />

        <N-tooltip placement="right" :delay="120" :disabled="!collapsed">
          <template #trigger>
            <button
              class="nav-item rail-toggle"
              type="button"
              aria-label="折叠或展开导航栏"
              :aria-expanded="!collapsed"
              @click="toggleRail"
            >
              <NIcon
                :component="collapsed ? ChevronForwardOutline : ChevronBackOutline"
                :size="15"
                class="nav-ico"
              />
              <span v-show="!collapsed" class="nav-text">收起导航</span>
            </button>
          </template>
          {{ collapsed ? '展开导航' : '收起导航' }}
        </N-tooltip>

        <div class="rail-spacer" />

        <!-- 角落里的那摞书：负责气氛，不负责信息 -->
        <div v-show="!collapsed" class="rail-art" aria-hidden="true">
          <svg viewBox="0 0 168 140">
            <ellipse cx="86" cy="118" rx="56" ry="9" fill="#EEF1FF" />
            <!-- 书堆 -->
            <g stroke-linecap="round" stroke-linejoin="round">
              <path d="M40 96h78a7 7 0 0 1 7 7v9a7 7 0 0 1-7 7H40z" fill="#8FA4F2" stroke="#6B84EE" stroke-width="2.4" />
              <path d="M40 96h78a7 7 0 0 0 7-7v-4H40z" fill="#C9D5FF" stroke="#6B84EE" stroke-width="2.4" />
              <path d="M48 72h70a7 7 0 0 1 7 7 7 7 0 0 1-7 7H48z" fill="#B9C7FF" stroke="#6B84EE" stroke-width="2.4" />
              <path d="M48 86h70a7 7 0 0 0 7-7H48z" fill="#E4EAFF" stroke="#6B84EE" stroke-width="2.4" />
              <path d="M98 52h34a6 6 0 0 1 6 6 6 6 0 0 1-6 6H98z" fill="#D8E1FF" stroke="#6B84EE" stroke-width="2.4" />
              <path d="M60 30h44a6 6 0 0 1 6 6v6a6 6 0 0 1-6 6H60z" fill="#EDF1FF" stroke="#8FA6F5" stroke-width="2.2" />
            </g>
            <!-- 书签 -->
            <path d="M112 34v16l5-4 5 4V34z" fill="#F06B91" />
            <!-- 小星星 -->
            <path d="M30 58l2.6 6 6 .9-4.4 4.2 1.1 6-5.3-3-5.3 3 1.1-6-4.4-4.2 6-.9z" fill="#F2B94B" opacity=".9" />
            <path d="M140 22l1.8 4.2 4.2.6-3.1 3 .8 4.2-3.7-2.1-3.7 2.1.8-4.2-3.1-3 4.2-.6z" fill="#9FB2F8" />
            <circle cx="132" cy="74" r="3.4" fill="#F06B91" opacity=".55" />
            <circle cx="26" cy="90" r="2.6" fill="#9FB2F8" />
          </svg>
        </div>

        <div v-show="!collapsed" class="rail-foot">
          <span class="status-dot" :class="{ 'is-mock': isMock }" />
          <span>{{ isMock ? '预览模式 · 改动不保存' : '数据只存在这台电脑' }}</span>
        </div>
      </aside>

      <main class="min-w-0 flex-1 overflow-y-auto">
        <!-- 白名单内的页面留着实例（视频进度、滚动、高亮都还在），其余照旧每次重挂 -->
        <router-view v-slot="{ Component }">
          <KeepAlive :include="KEEP_ALIVE_VIEWS" :max="4">
            <component :is="Component" />
          </KeepAlive>
        </router-view>
      </main>
    </div>
  </div>
</template>

<style scoped>
.app-frame {
  display: flex;
  height: 100%;
  min-height: 0;
  flex-direction: column;
}
.app-body {
  display: flex;
  min-height: 0;
  flex: 1;
}
.rail {
  display: flex;
  width: 240px;
  flex: none;
  flex-direction: column;
  overflow: hidden;
  border-right: 1px solid var(--line);
  background: var(--surface);
  padding: 14px 16px 18px 20px;
  transition:
    width 200ms var(--ease),
    padding 200ms var(--ease);
}

.rail.is-collapsed {
  width: 76px;
  padding-left: 13px;
  padding-right: 13px;
}

.rail-nav {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.nav-item {
  position: relative;
  display: flex;
  height: 38px;
  align-items: center;
  gap: 10px;
  border-radius: 12px;
  padding: 0 12px;
  font-size: 13.5px;
  font-weight: 500;
  color: var(--ink-2);
  text-decoration: none;
  white-space: nowrap;
  transition:
    background var(--t-fast) var(--ease),
    color var(--t-fast) var(--ease),
    padding 200ms var(--ease);
}

.nav-item:hover {
  background: var(--soft);
  color: var(--ink);
}

.nav-item.active {
  background: var(--primary-soft);
  color: var(--primary);
  font-weight: 600;
}

.nav-ico {
  flex: none;
  opacity: 0.9;
  transition: opacity var(--t-fast) var(--ease);
}

.nav-item:hover .nav-ico,
.nav-item.active .nav-ico {
  opacity: 1;
}

.nav-text {
  overflow: hidden;
  text-overflow: ellipsis;
}

.rail.is-collapsed .nav-item {
  justify-content: center;
  gap: 0;
  padding: 0;
}

.rail-divider {
  height: 1px;
  margin: 12px 10px 10px;
  background: var(--line);
}

.rail-toggle {
  width: 100%;
  border: 0;
  background: transparent;
  font: inherit;
  font-size: 13px;
  color: var(--muted-ink);
  text-align: left;
  cursor: pointer;
}

.rail-toggle:hover {
  background: var(--soft);
  color: var(--ink);
}

.rail.is-collapsed .rail-toggle {
  text-align: center;
}

.rail-spacer {
  flex: 1;
  min-height: 20px;
}

.rail-art {
  margin: 0 4px 6px;
  opacity: 0.95;
}

.rail-art svg {
  display: block;
  width: 100%;
  max-width: 156px;
  height: auto;
}

.rail-foot {
  display: flex;
  align-items: center;
  gap: 7px;
  padding: 6px 6px 0;
  font-size: 10.5px;
  color: var(--muted-2);
}

.status-dot {
  height: 6px;
  width: 6px;
  flex: none;
  border-radius: 50%;
  background: var(--green);
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--green) 16%, transparent);
}

.status-dot.is-mock {
  background: var(--amber);
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--amber) 18%, transparent);
}

/* 1024 档把导航收到 208，给内容区多留 32px */
@media (max-width: 1100px) {
  .rail {
    width: 208px;
    padding-left: 16px;
    padding-right: 12px;
  }

  .rail.is-collapsed {
    width: 72px;
    padding-left: 12px;
    padding-right: 12px;
  }
}
</style>
