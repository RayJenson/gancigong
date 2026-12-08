// 幕五 · 诚实：主动说缺点。这一段是可信度的来源，节奏要静。
import React from 'react'
import { AbsoluteFill, interpolate, spring, useCurrentFrame, useVideoConfig } from 'remotion'
import { theme } from '../theme'
import { DarkGrade, Grain, Vignette } from '../components/Film'
import { KeyCap, Sfx } from '../components/Gadgets'

const C = theme.colors

const Line: React.FC<{
  at: number
  local: number
  size?: number
  color?: string
  weight?: number
  children: React.ReactNode
  gap?: number
}> = ({ at, local, size = 62, color = C.white, weight = 800, children, gap = 0 }) => {
  const { fps } = useVideoConfig()
  const p = spring({ frame: local - at, fps, config: theme.spring.smooth })
  return (
    <div
      style={{
        fontSize: size,
        fontWeight: weight,
        color,
        letterSpacing: '-0.02em',
        lineHeight: 1.35,
        marginBottom: gap,
        opacity: p,
        transform: `translateY(${interpolate(p, [0, 1], [26, 0])}px)`,
      }}
    >
      {children}
    </div>
  )
}

export const Honest: React.FC = () => {
  const frame = useCurrentFrame()
  const { fps } = useVideoConfig()
  const keyP = spring({ frame: frame - 6, fps, config: theme.spring.snappy })

  return (
    <AbsoluteFill style={{ background: C.canvasDeep }}>
      {/* 一 · 逃生键 */}
      {frame < 196 ? (
        <AbsoluteFill style={{ padding: '0 160px', justifyContent: 'center' }}>
          <div style={{ display: 'flex', gap: 14, marginBottom: 60, opacity: keyP }}>
            <KeyCap label="Ctrl" pressAt={46} size={72} />
            <KeyCap label="Alt" pressAt={50} size={72} />
            <KeyCap label="Esc" pressAt={54} size={72} />
          </div>
          <Line at={14} local={frame} size={66}>
            任何时候，Ctrl + Alt + Esc 都能中断本轮。
          </Line>
          <Line at={58} local={frame} size={40} color={C.whiteDim} weight={500}>
            它锁得住窗口，锁不住你的人。
          </Line>
        </AbsoluteFill>
      ) : null}

      {/* 二 · 三无 */}
      {frame >= 196 && frame < 432 ? (
        <AbsoluteFill style={{ padding: '0 160px', justifyContent: 'center' }}>
          <Line at={0} local={frame - 196} size={86} gap={6}>
            没有账号。
          </Line>
          <Line at={8} local={frame - 196} size={86} gap={6}>
            没有云同步。
          </Line>
          <Line at={16} local={frame - 196} size={86} gap={44}>
            没有埋点。
          </Line>
          <Line at={44} local={frame - 196} size={38} color={C.whiteDim} weight={500}>
            断网也能用 —— 词库、发音、统计全在本机。
          </Line>
        </AbsoluteFill>
      ) : null}

      {/* 三 · 边界 */}
      {frame >= 432 ? (
        <AbsoluteFill style={{ padding: '0 160px', justifyContent: 'center' }}>
          <div style={{ fontFamily: theme.fonts.mono, fontSize: 22, letterSpacing: '0.24em', color: C.brandLight, marginBottom: 40, opacity: spring({ frame: frame - 432, fps, config: theme.spring.smooth }) }}>
            已知边界 / 都写在文档里
          </div>
          {[
            '只支持 Windows',
            'Ctrl + Alt + Del 拦不住',
            '它不是防作弊系统',
          ].map((t, i) => {
            const p = spring({ frame: frame - 442 - i * 8, fps, config: theme.spring.snappy })
            return (
              <div
                key={t}
                style={{
                  display: 'flex',
                  alignItems: 'baseline',
                  gap: 22,
                  marginBottom: 20,
                  opacity: p,
                  transform: `translateX(${interpolate(p, [0, 1], [-30, 0])}px)`,
                }}
              >
                <span style={{ fontFamily: theme.fonts.mono, fontSize: 20, color: C.whiteFaint }}>{String(i + 1).padStart(2, '0')}</span>
                <span style={{ fontSize: 54, fontWeight: 700, color: C.white, letterSpacing: '-0.02em' }}>{t}</span>
              </div>
            )
          })}
        </AbsoluteFill>
      ) : null}

      <DarkGrade />
      <Grain dark />
      <Vignette strength={0.24} />
      <Sfx name="lock" at={54} vol={0.4} />
      <Sfx name="whoosh" at={194} vol={0.3} />
      <Sfx name="whoosh" at={430} vol={0.3} />
    </AbsoluteFill>
  )
}
