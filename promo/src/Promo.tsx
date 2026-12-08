// 时间线：全部按 30fps 的帧号对齐分镜表。
import React from 'react'
import { AbsoluteFill, Sequence, useCurrentFrame } from 'remotion'
import { theme } from './theme'
import { Opening } from './scenes/Opening'
import { Question } from './scenes/Question'
import { Desktop } from './scenes/Desktop'
import { Takeover } from './scenes/Takeover'
import { Why } from './scenes/Why'
import { Honest } from './scenes/Honest'
import { Closing } from './scenes/Closing'

export const CUES = [
  { id: 'opening', from: 0, dur: 1260 },
  { id: 'question', from: 1260, dur: 60 },
  { id: 'desktop', from: 1320, dur: 240 },
  { id: 'takeover', from: 1560, dur: 1740 },
  { id: 'why', from: 3300, dur: 780 },
  { id: 'honest', from: 4080, dur: 660 },
  { id: 'closing', from: 4740, dur: 360 },
]

export const TOTAL = 5100

export const Promo: React.FC = () => {
  const frame = useCurrentFrame()
  void frame
  return (
    <AbsoluteFill style={{ background: '#000' }}>
      <Sequence from={0} durationInFrames={1260} name="01 清算">
        <Opening />
      </Sequence>
      <Sequence from={1260} durationInFrames={60} name="02 反转">
        <Question />
      </Sequence>
      <Sequence from={1320} durationInFrames={240} name="03 桌面">
        <Desktop />
      </Sequence>
      <Sequence from={1560} durationInFrames={1740} name="04 强制">
        <Takeover />
      </Sequence>
      <Sequence from={3300} durationInFrames={780} name="05 为什么">
        <Why />
      </Sequence>
      <Sequence from={4080} durationInFrames={660} name="06 诚实">
        <Honest />
      </Sequence>
      <Sequence from={4740} durationInFrames={360} name="07 收尾">
        <Closing />
      </Sequence>
      <AbsoluteFill style={{ pointerEvents: 'none', background: theme.colors.paper, opacity: 0 }} />
    </AbsoluteFill>
  )
}
