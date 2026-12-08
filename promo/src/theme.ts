// 全片唯一的设计令牌来源：颜色、字体、曲线、弹簧。组件里不许写死色值。
import { Easing } from 'remotion'

export const theme = {
  colors: {
    // 白段落（开场 / 收尾）
    paper: '#ffffff',
    ink: '#0a0b0a',
    inkSoft: 'rgba(10, 11, 10, 0.62)',
    inkFaint: 'rgba(10, 11, 10, 0.32)',
    // 产品段落（强制全屏复习窗的底色）
    canvas: '#0d1a14',
    canvasDeep: '#08120d',
    // 品牌
    brand: '#1d5b43',
    brandMid: '#2f7a5c',
    brandLight: '#5fa87f',
    brandPale: '#b7e3c9',
    amber: '#c2792c',
    danger: '#b23a3a',
    white: '#f4f7f4',
    whiteDim: 'rgba(244, 247, 244, 0.55)',
    whiteFaint: 'rgba(244, 247, 244, 0.28)',
  },
  fonts: {
    display: 'NotoSC',
    mono: 'Cascadia',
  },
  ease: {
    out: Easing.bezier(0.16, 1, 0.3, 1),
    inOut: Easing.bezier(0.83, 0, 0.17, 1),
    in: Easing.bezier(0.7, 0, 0.84, 0),
  },
  spring: {
    snappy: { damping: 14, stiffness: 160, mass: 0.6 },
    smooth: { damping: 20, stiffness: 90, mass: 1 },
    bouncy: { damping: 11, stiffness: 170, mass: 0.7 },
  },
} as const

export const STAGE = { width: 1920, height: 1080, fps: 30 } as const
