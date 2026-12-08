// 幕一 · 清算：42 秒纯白底黑字，只用打字与停顿制造压迫感。
import React from 'react'
import { AbsoluteFill, Sequence, useCurrentFrame } from 'remotion'
import { theme } from '../theme'
import { TypeBlock, type Line } from '../components/TypeBlock'
import { Grain, PaperEdge, Vignette } from '../components/Film'
import { Sfx } from '../components/Gadgets'

type Card = { at: number; idx: string; lines: Line[] }

const C = theme.colors

const CARDS: Card[] = [
  {
    at: 0,
    idx: '01',
    lines: [
      { text: '你装过几个', size: 150 },
      { text: '背单词的 App？', size: 150 },
    ],
  },
  {
    at: 118,
    idx: '02',
    lines: [
      { text: '第一个。', size: 118, color: C.inkSoft },
      { text: '你坚持了 11 天。', size: 118 },
    ],
  },
  {
    at: 268,
    idx: '03',
    lines: [
      { text: '第二个。', size: 118, color: C.inkSoft },
      { text: '你坚持了 3 天。', size: 118 },
    ],
  },
  {
    at: 418,
    idx: '04',
    lines: [
      { text: '第三个。', size: 124, color: C.inkSoft },
      { text: '你连新手引导', size: 124 },
      { text: '都没走完。', size: 124 },
    ],
  },
  {
    at: 566,
    idx: '05',
    lines: [
      { text: '它们都说：', size: 118, color: C.inkSoft },
      { text: '每天 10 分钟，', size: 118 },
      { text: '坚持就有用。', size: 118 },
    ],
  },
  {
    at: 748,
    idx: '06',
    lines: [
      { text: '可是没有人告诉你——', size: 108, color: C.inkSoft },
      { text: '谁来保证', size: 116 },
      { text: '那 10 分钟？', size: 116 },
    ],
  },
  { at: 958, idx: '07', lines: [] },
  {
    at: 1078,
    idx: '08',
    lines: [
      { text: '所有背单词软件', size: 108 },
      { text: '都在等你。', size: 108 },
      { text: ' ', size: 42 },
      { text: '等你有空。', size: 76, color: C.inkSoft, delay: 30, indent: 6 },
      { text: '等你想起。', size: 76, color: C.inkSoft, indent: 6 },
      { text: '等你良心发现。', size: 76, color: C.inkSoft, indent: 6 },
    ],
  },
]

const HEARTBEATS = [1078, 1122, 1152, 1176, 1196, 1212]

export const Opening: React.FC = () => {
  const frame = useCurrentFrame()
  const active = [...CARDS].reverse().find((c) => frame >= c.at) ?? CARDS[0]
  const drift = 1 + frame * 0.000042

  return (
    <AbsoluteFill style={{ background: C.paper }}>
      <AbsoluteFill
        style={{
          padding: '0 140px',
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'center',
          transform: `scale(${drift})`,
        }}
      >
        <div style={{ width: '100%', marginTop: -20 }}>
          <TypeBlock key={active.idx} lines={active.lines} start={active.at} />
        </div>
      </AbsoluteFill>

      {/* 极小的索引标：让 42 秒的静态排版有「在往下数」的感觉 */}
      <div
        style={{
          position: 'absolute',
          top: 68,
          left: 140,
          fontFamily: theme.fonts.mono,
          fontSize: 22,
          letterSpacing: '0.2em',
          color: C.inkFaint,
        }}
      >
        {active.idx} / 08
      </div>

      <PaperEdge />
      <Grain />

      {/* 打字声：每张卡起手一下 */}
      {CARDS.map((c) => (
        <Sfx key={c.idx} name="type" at={c.at + 2} vol={0.5} />
      ))}
      {/* 心跳：从「都在等你」开始一记一记压上来 */}
      {HEARTBEATS.map((at, i) => (
        <Sfx key={at} name="thump" at={at} vol={0.34 + i * 0.08} />
      ))}
      <Sequence from={0} durationInFrames={1260} layout="none">
        <Sfx name="drone" at={0} vol={0.16} />
        <Sfx name="drone" at={620} vol={0.13} />
      </Sequence>
    </AbsoluteFill>
  )
}
