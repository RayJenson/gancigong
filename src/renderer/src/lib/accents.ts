import type { ThemeAccent } from '@shared/types'

export interface AccentModeColors {
  /** 文字、图标、描边用的主色 */
  brand: string
  /** 实心按钮、滑杆、进度条等填充色 */
  fill: string
  /** 填充色悬停态 */
  hover: string
  /** 填充色按下态 */
  press: string
  /** 填充色上的文字 */
  onBrand: string
}

export interface AccentPreset {
  id: ThemeAccent
  name: string
  /** 设置页色点展示色（亮色模式主色） */
  swatch: string
  light: AccentModeColors
  dark: AccentModeColors
}

/**
 * 色板：id 是持久化标识，**不要改**（改了老用户的 themeAccent 会回落到默认色）；
 * 想换观感只改 name / swatch / light / dark 的色值。
 * 亮色档取饱和度高的实色，白字对比度均在 3.5 以上；暗色档另取浅亮版做文字与描边。
 */
export const ACCENTS: AccentPreset[] = [
  {
    id: 'blue',
    name: '远山蓝',
    swatch: '#4d70f5',
    light: { brand: '#4d70f5', fill: '#4d70f5', hover: '#3e60e0', press: '#3352c4', onBrand: '#ffffff' },
    dark: { brand: '#9db4ff', fill: '#3e60e0', hover: '#4d70f5', press: '#3352c4', onBrand: '#ffffff' },
  },
  {
    id: 'pine',
    name: '翡翠绿',
    swatch: '#15803d',
    light: { brand: '#15803d', fill: '#15803d', hover: '#116a31', press: '#0d5526', onBrand: '#ffffff' },
    dark: { brand: '#4ade80', fill: '#16a34a', hover: '#22c55e', press: '#116a31', onBrand: '#052e16' },
  },
  {
    id: 'ocean',
    name: '晴空蓝',
    swatch: '#0284c7',
    light: { brand: '#0284c7', fill: '#0284c7', hover: '#0270a8', press: '#015d8b', onBrand: '#ffffff' },
    dark: { brand: '#38bdf8', fill: '#0284c7', hover: '#0a97dd', press: '#0270a8', onBrand: '#04202e' },
  },
  {
    id: 'sakura',
    name: '玫瑰粉',
    swatch: '#e11d48',
    light: { brand: '#e11d48', fill: '#e11d48', hover: '#c4143d', press: '#a81033', onBrand: '#ffffff' },
    dark: { brand: '#fb7185', fill: '#e11d48', hover: '#ee3a60', press: '#c4143d', onBrand: '#2b0614' },
  },
  {
    id: 'violet',
    name: '葡萄紫',
    swatch: '#7c3aed',
    light: { brand: '#7c3aed', fill: '#7c3aed', hover: '#6b2dd6', press: '#5a24b8', onBrand: '#ffffff' },
    dark: { brand: '#a78bfa', fill: '#7c3aed', hover: '#8f55f5', press: '#6b2dd6', onBrand: '#1c0f36' },
  },
  {
    id: 'amber',
    name: '蜜橘橙',
    swatch: '#f97316',
    light: { brand: '#ea580c', fill: '#ea580c', hover: '#d04a08', press: '#b23d05', onBrand: '#ffffff' },
    dark: { brand: '#fb923c', fill: '#f97316', hover: '#f98a2e', press: '#d04a08', onBrand: '#2e1403' },
  },
  {
    id: 'slate',
    name: '湖水青',
    swatch: '#0d9488',
    light: { brand: '#0d9488', fill: '#0d9488', hover: '#0b7f75', press: '#086a62', onBrand: '#ffffff' },
    dark: { brand: '#2dd4bf', fill: '#0d9488', hover: '#13a89a', press: '#0b7f75', onBrand: '#042421' },
  },
]

export const DEFAULT_ACCENT: ThemeAccent = 'blue'

function parseHex(hex: string): [number, number, number] {
  const n = Number.parseInt(hex.slice(1), 16)
  return [(n >> 16) & 0xff, (n >> 8) & 0xff, n & 0xff]
}

/** 把主题色按比例混进中性底色，供 Naive UI 需要具体色值的配置使用 */
export function mixHex(tint: string, percent: number, base: string): string {
  const a = parseHex(tint)
  const b = parseHex(base)
  const k = percent / 100
  const channel = (i: number): string => Math.round(a[i] * k + b[i] * (1 - k)).toString(16).padStart(2, '0')
  return `#${channel(0)}${channel(1)}${channel(2)}`
}

export function isThemeAccent(value: unknown): value is ThemeAccent {
  return typeof value === 'string' && ACCENTS.some((a) => a.id === value)
}

export function accentPreset(id: ThemeAccent | string | null | undefined): AccentPreset {
  return ACCENTS.find((a) => a.id === id) ?? ACCENTS[0]
}
