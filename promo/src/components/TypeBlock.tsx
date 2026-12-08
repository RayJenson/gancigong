// 逐字打字块：全片开场与收尾共用的排版引擎。
import React from 'react'
import { interpolate, spring, useCurrentFrame, useVideoConfig } from 'remotion'
import { theme } from '../theme'

export type Line = {
  text: string
  size: number
  weight?: number
  color?: string
  /** 额外等待帧数（换行前多停一拍） */
  delay?: number
  indent?: number
}

type Props = {
  lines: Line[]
  start?: number
  /** 每帧推进几个字：0.42 ≈ 每字 80ms（30fps） */
  cpf?: number
  cursor?: boolean
  cursorColor?: string
  align?: 'left' | 'center'
  lineGap?: number
}

const GAP_FRAMES = 6
const GAP_PER_CHAR = 0.06

export const TypeBlock: React.FC<Props> = ({
  lines,
  start = 0,
  cpf = 0.42,
  cursor = true,
  cursorColor = theme.colors.ink,
  align = 'left',
  lineGap = GAP_FRAMES,
}) => {
  const frame = useCurrentFrame()
  const { fps } = useVideoConfig()
  const local = frame - start

  // 每行起始帧：字符数 ÷ 速度，行间留停顿
  const lens = lines.map((l) => [...l.text].length)
  const lineStartAt: number[] = []
  let acc = 0
  lines.forEach((line, i) => {
    acc += line.delay ?? 0
    lineStartAt.push(acc)
    acc += lens[i] / cpf + lineGap
  })

  const typedOf = (i: number) =>
    Math.max(0, Math.min(lens[i], Math.floor((local - lineStartAt[i]) * cpf) + 1))

  const typingIdx = lines.findIndex((_, i) => {
    const t = typedOf(i)
    return t > 0 && t < lens[i]
  })
  const lastVisible = lines.reduce((best, _, i) => (typedOf(i) > 0 ? i : best), -1)
  const cursorLine = typingIdx >= 0 ? typingIdx : lastVisible

  // 入场：位移 + 不透明度 + 微缩放，一起走
  const enter = spring({ frame: local, fps, config: theme.spring.snappy })
  const opacity = interpolate(enter, [0, 1], [0, 1], { extrapolateRight: 'clamp' })
  const enterY = interpolate(enter, [0, 1], [14, 0], { extrapolateRight: 'clamp' })
  const enterS = interpolate(enter, [0, 1], [1.008, 1], { extrapolateRight: 'clamp' })
  const blink = Math.floor(frame / 9) % 2 === 0

  if (!lines.length) {
    return (
      <div style={{ display: 'flex', justifyContent: align === 'center' ? 'center' : 'flex-start' }}>
        <span style={{ display: 'inline-block', width: 15, height: 112, background: cursorColor, opacity: blink ? 1 : 0 }} />
      </div>
    )
  }

  return (
    <div style={{ opacity, transform: `translateY(${enterY}px) scale(${enterS})` }}>
      {lines.map((line, i) => {
        const typed = typedOf(i)
        if (typed <= 0) return null
        const chars = [...line.text]
        const isTyping = typed < lens[i]
        return (
          <div
            key={i}
            style={{
              display: 'flex',
              justifyContent: align === 'center' ? 'center' : 'flex-start',
              alignItems: 'baseline',
              fontSize: line.size,
              fontWeight: line.weight ?? 900,
              lineHeight: 1.08,
              letterSpacing: '-0.024em',
              color: line.color ?? theme.colors.ink,
              paddingLeft: line.indent ?? 0,
              minHeight: line.size * 1.08,
              whiteSpace: 'pre',
            }}
          >
            <span style={{ display: 'inline-block' }}>{chars.slice(0, typed).join('')}</span>
            {cursor && i === cursorLine ? (
              <span
                style={{
                  display: 'inline-block',
                  width: Math.max(6, line.size * 0.072),
                  height: line.size * 0.9,
                  marginLeft: line.size * 0.055,
                  background: cursorColor,
                  opacity: isTyping || blink ? 1 : 0,
                  transform: 'translateY(0.05em)',
                }}
              />
            ) : null}
          </div>
        )
      })}
    </div>
  )
}
