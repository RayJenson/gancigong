// 幕二下 · 19:58 的桌面：这一段留给真实录屏，图形层只放时间与字幕。
import React from 'react'
import { AbsoluteFill, interpolate, useCurrentFrame } from 'remotion'
import { theme } from '../theme'
import { Grain, PaperEdge, Vignette } from '../components/Film'
import { ShotPlaceholder, Sfx } from '../components/Gadgets'

const C = theme.colors

export const Desktop: React.FC = () => {
  const frame = useCurrentFrame()
  const progress = interpolate(frame, [0, 240], [0.12, 0.52], { extrapolateRight: 'clamp' })

  return (
    <AbsoluteFill style={{ background: C.paper }}>
      <ShotPlaceholder
        code="SHOT A"
        spec="1920 × 1080 · 60fps"
        desc="19:58 桌面日常｜鼠标在动｜任务栏可见"
        clock="19:58"
        clockSub="距离下一轮 2 分钟"
        progress={progress}
      />

      <PaperEdge />
      <Grain />
      <Sfx name="tick" at={60} vol={0.2} />
      <Sfx name="tick" at={150} vol={0.2} />
    </AbsoluteFill>
  )
}
