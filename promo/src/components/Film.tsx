// 五层堆叠最上面的两层：颗粒与暗角。白场用 multiply，暗场用 overlay。
import React from 'react'
import { AbsoluteFill, useCurrentFrame } from 'remotion'
import { theme } from '../theme'

const NOISE =
  "url(\"data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='220' height='220'%3E%3Cfilter id='n'%3E%3CfeTurbulence type='fractalNoise' baseFrequency='0.9' numOctaves='2'/%3E%3C/filter%3E%3Crect width='220' height='220' filter='url(%23n)' opacity='0.5'/%3E%3C/svg%3E\")"

export const Grain: React.FC<{ dark?: boolean; opacity?: number }> = ({ dark = false, opacity }) => {
  const frame = useCurrentFrame()
  return (
    <AbsoluteFill
      style={{
        pointerEvents: 'none',
        backgroundImage: NOISE,
        backgroundSize: '220px',
        backgroundPosition: `${(frame * 7) % 220}px ${(frame * 13) % 220}px`,
        opacity: opacity ?? (dark ? 0.06 : 0.018),
        mixBlendMode: dark ? 'overlay' : 'multiply',
      }}
    />
  )
}

export const Vignette: React.FC<{ strength?: number }> = ({ strength = 0.05 }) => (
  <AbsoluteFill
    style={{
      pointerEvents: 'none',
      background: `radial-gradient(ellipse at center, transparent 52%, rgba(0,0,0,${strength}) 100%)`,
    }}
  />
)

/** 白场的暖调压边：极轻的上下渐暗，让纯白不死白 */
export const PaperEdge: React.FC = () => (
  <AbsoluteFill
    style={{
      pointerEvents: 'none',
      background:
        'linear-gradient(180deg, rgba(10,11,10,0.01), transparent 14%, transparent 88%, rgba(10,11,10,0.014))',
    }}
  />
)

/** 暗场统一色调：产品截图 / 图形段落都过一层，避免素材各自为政 */
export const DarkGrade: React.FC = () => (
  <AbsoluteFill style={{ pointerEvents: 'none' }}>
    <AbsoluteFill style={{ backgroundColor: theme.colors.brand, mixBlendMode: 'soft-light', opacity: 0.16 }} />
    <AbsoluteFill
      style={{
        background:
          'linear-gradient(180deg, rgba(0,0,0,0.16), transparent 26%, transparent 74%, rgba(0,0,0,0.28))',
      }}
    />
  </AbsoluteFill>
)
