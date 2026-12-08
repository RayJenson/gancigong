// 幕六 · 收尾：回到白底黑字，首尾闭环。
import React from 'react'
import { AbsoluteFill, interpolate, spring, useCurrentFrame, useVideoConfig } from 'remotion'
import { theme } from '../theme'
import { TypeBlock } from '../components/TypeBlock'
import { Grain, PaperEdge, Vignette } from '../components/Film'
import { Sfx } from '../components/Gadgets'

const C = theme.colors

export const Closing: React.FC = () => {
  const frame = useCurrentFrame()
  const { fps } = useVideoConfig()
  const mark = spring({ frame: frame - 216, fps, config: theme.spring.bouncy })
  const rule = interpolate(frame, [226, 244], [0, 1], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
    easing: theme.ease.out,
  })
  const tag = spring({ frame: frame - 240, fps, config: theme.spring.smooth })

  return (
    <AbsoluteFill style={{ background: C.paper }}>
      {frame < 110 ? (
        <AbsoluteFill style={{ padding: '0 140px', justifyContent: 'center', alignItems: 'stretch' }}>
          <TypeBlock
            key="c1"
            lines={[
              { text: '这不是一个', size: 96 },
              { text: '更聪明的背单词软件。', size: 96 },
            ]}
            start={0}
            cpf={0.5}
          />
        </AbsoluteFill>
      ) : null}

      {frame >= 110 && frame < 214 ? (
        <AbsoluteFill style={{ padding: '0 140px', justifyContent: 'center', alignItems: 'stretch' }}>
          <TypeBlock
            key="c2"
            lines={[
              { text: '这是一个', size: 96, color: C.inkSoft },
              { text: '不给你台阶下的', size: 96 },
              { text: '背单词软件。', size: 96 },
            ]}
            start={110}
            cpf={0.5}
          />
        </AbsoluteFill>
      ) : null}

      {frame >= 214 ? (
        <AbsoluteFill style={{ alignItems: 'center', justifyContent: 'center' }}>
          <div
            style={{
              fontSize: 196,
              fontWeight: 900,
              letterSpacing: '-0.05em',
              color: C.ink,
              opacity: mark,
              transform: `scale(${interpolate(mark, [0, 1], [1.06, 1])})`,
              lineHeight: 1,
            }}
          >
            赶词工
          </div>
          <div
            style={{
              marginTop: 42,
              height: 6,
              width: 190 * rule,
              background: C.brand,
            }}
          />
          <div
            style={{
              marginTop: 38,
              fontSize: 44,
              color: C.inkSoft,
              letterSpacing: '0.16em',
              opacity: tag,
              transform: `translateY(${interpolate(tag, [0, 1], [16, 0])}px)`,
            }}
          >
            别让单词等你
          </div>
        </AbsoluteFill>
      ) : null}

      <PaperEdge />
      <Grain />

      <Sfx name="type" at={2} vol={0.5} />
      <Sfx name="type" at={112} vol={0.5} />
      <Sfx name="thump" at={216} vol={0.55} />
    </AbsoluteFill>
  )
}
