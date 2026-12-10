import { createRouter, createWebHashHistory } from 'vue-router'

const routes = [
  { path: '/', name: 'dashboard', component: () => import('@renderer/views/DashboardView.vue'), meta: { title: '主页', nav: 'dashboard' } },
  { path: '/words', name: 'words', component: () => import('@renderer/views/WordsView.vue'), meta: { title: '词库', nav: 'words' } },
  // 全局搜索命中的单词详情
  { path: '/word/:term', name: 'word', component: () => import('@renderer/views/WordLookupView.vue'), meta: { title: '单词详情', nav: 'words' } },
  // 单本词书的详情：id 传数字看某本，all 看跨词书全部单词
  { path: '/book/:id', name: 'book', component: () => import('@renderer/views/BookView.vue'), meta: { title: '词表', nav: 'words' } },
  { path: '/settings', name: 'settings', component: () => import('@renderer/views/SettingsView.vue'), meta: { title: '设置', nav: 'settings' } },
  { path: '/stats', name: 'stats', component: () => import('@renderer/views/StatsView.vue'), meta: { title: '统计', nav: 'stats' } },
  { path: '/practice', name: 'practice', component: () => import('@renderer/views/PracticeView.vue'), meta: { title: '练习', nav: 'dashboard' } },
  { path: '/reinforce', name: 'reinforce', component: () => import('@renderer/views/ReinforceView.vue'), meta: { title: '练习巩固', nav: 'reinforce' } },
  { path: '/learn', name: 'learn', component: () => import('@renderer/views/LearnView.vue'), meta: { title: '背单词', immersive: true } },
  { path: '/wrongs', name: 'wrongs', component: () => import('@renderer/views/WrongsView.vue'), meta: { title: '错词本', nav: 'wrongs' } },
  // 语境学习：用户自己的视频 + 自己的字幕，只高亮自己词库里的词
  { path: '/context', name: 'context', component: () => import('@renderer/views/ContextView.vue'), meta: { title: '语境学习', nav: 'context' } },
  // 某个组的播放页：左上视频、左下字幕、右侧组信息与选集
  // 这一页被 AppShell 的 KeepAlive 缓存（见 KEEP_ALIVE_VIEWS），
  // 点字幕里的词跳去详情再回来，视频接着播，不从头上开始
  { path: '/context/:groupId', name: 'context-group', component: () => import('@renderer/views/ContextGroupView.vue'), meta: { title: '语境学习', nav: 'context' } },
  // 复习弹窗、副屏遮罩与桌面悬浮球都是独立窗口，不带应用外壳
  { path: '/review', name: 'review', component: () => import('@renderer/views/ReviewView.vue'), meta: { bare: true } },
  { path: '/cover', name: 'cover', component: () => import('@renderer/views/CoverView.vue'), meta: { bare: true } },
  { path: '/float', name: 'float', component: () => import('@renderer/views/FloatBallView.vue'), meta: { title: '悬浮球', bare: true, floatWindow: true } },
  { path: '/float-menu', name: 'float-menu', component: () => import('@renderer/views/FloatMenuView.vue'), meta: { title: '快捷菜单', bare: true, floatWindow: true } },
  // 桌面飘词：屏幕顶部一条鼠标穿透的透明带，词从右往左飘
  { path: '/wordrain', name: 'wordrain', component: () => import('@renderer/views/WordRainView.vue'), meta: { title: '桌面飘词', bare: true, floatWindow: true } },
  // 认不出的 hash 别停在空白页
  { path: '/:pathMatch(.*)*', redirect: '/' },
]

export default createRouter({
  history: createWebHashHistory(),
  routes,
})

export type NavKey = 'dashboard' | 'words' | 'context' | 'reinforce' | 'wrongs' | 'settings' | 'stats'
