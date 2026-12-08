// 小零件：键帽、录屏占位卡、放大镜、音效播放器。
import React from 'react'
import { AbsoluteFill, Audio, Img, Sequence, interpolate, spring, staticFile, useCurrentFrame, useVideoConfig } from 'remotion'
import { theme } from '../theme'

/* ── 音效：2–3 帧提前进，画面上才觉得「对上了」 ── */
export const Sfx: React.FC<{ name: string; at: number; vol?: number; rate?: number }> = ({
  name,
  at,
  vol = 0.6,
  rate = 1,
}) => (
  <Sequence from={at} durationInFrames={120} layout="none">
    <Audio src={staticFile(`sfx/${name}.wav`)} volume={vol} playbackRate={rate} />
  </Sequence>
)

/* ── 键帽 ── */
export const KeyCap: React.FC<{
  label: string
  pressAt?: number
  size?: number
  dark?: boolean
  strike?: boolean
}> = ({ label, pressAt = -999, size = 84, dark = true, strike = false }) => {
  const frame = useCurrentFrame()
  const { fps } = useVideoConfig()
  const t = frame - pressAt
  const pressed = t >= 0 && t < 6
  const down = pressed ? 1 : 0
  const enter = spring({ frame: frame - (pressAt - 6), fps, config: theme.spring.snappy })
  const strikeP = strike
    ? interpolate(frame - pressAt - 8, [0, 8], [0, 1], { extrapolateLeft: 'clamp', extrapolateRight: 'clamp', easing: theme.ease.out })
    : 0
  return (
    <div
      style={{
        position: 'relative',
        opacity: enter,
        transform: `translateY(${interpolate(enter, [0, 1], [18, 0])}px) scale(${interpolate(enter, [0, 1], [0.9, 1]) * (1 - down * 0.06)})`,
        padding: `${size * 0.34}px ${size * 0.46}px`,
        borderRadius: 14,
        border: `2px solid ${dark ? 'rgba(244,247,244,0.3)' : 'rgba(10,11,10,0.28)'}`,
        borderBottomWidth: 6 - down * 3,
        background: dark ? 'rgba(244,247,244,0.07)' : 'rgba(10,11,10,0.04)',
        color: dark ? theme.colors.white : theme.colors.ink,
        fontFamily: theme.fonts.mono,
        fontSize: size * 0.42,
        lineHeight: 1,
        letterSpacing: '0.04em',
        whiteSpace: 'nowrap',
      }}
    >
      {label}
      {strike ? (
        <div
          style={{
            position: 'absolute',
            left: -10,
            right: -10,
            top: '50%',
            height: 5,
            background: theme.colors.danger,
            transform: `scaleX(${strikeP})`,
            transformOrigin: 'left center',
          }}
        />
      ) : null}
    </div>
  )
}

/* ── 录屏占位卡：需要真实录屏的段落，留一块干净的板子给后期替换 ── */
export const ShotPlaceholder: React.FC<{
  code: string
  spec: string
  desc: string
  dark?: boolean
  clock?: string
  clockSub?: string
  progress?: number
}> = ({ code, spec, desc, dark = false, clock, clockSub, progress = 0 }) => {
  const ink = dark ? theme.colors.white : theme.colors.ink
  const inkSoft = dark ? theme.colors.whiteDim : theme.colors.inkSoft
  const inkFaint = dark ? theme.colors.whiteFaint : theme.colors.inkFaint
  return (
    <AbsoluteFill style={{ padding: 96 }}>
      <div
        style={{
          position: 'relative',
          width: '100%',
          height: '100%',
          border: `2px dashed ${dark ? 'rgba(244,247,244,0.22)' : 'rgba(10,11,10,0.2)'}`,
          borderRadius: 10,
          display: 'flex',
          flexDirection: 'column',
          justifyContent: 'space-between',
          padding: 64,
        }}
      >
        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'flex-start' }}>
          <div style={{ fontFamily: theme.fonts.mono, fontSize: 22, letterSpacing: '0.16em', color: inkSoft }}>
            {code} · 录屏占位
          </div>
          <div style={{ fontFamily: theme.fonts.mono, fontSize: 20, letterSpacing: '0.08em', color: inkFaint }}>
            {spec}
          </div>
        </div>

        <div>
          <div style={{ fontSize: 44, fontWeight: 700, color: ink, letterSpacing: '-0.02em' }}>{desc}</div>
          <div style={{ marginTop: 18, fontSize: 20, color: inkFaint, fontFamily: theme.fonts.mono }}>
            后期把这一段换成实拍录屏即可，其余图形层不用动
          </div>
        </div>

        <div>
          {clock ? (
            <div style={{ display: 'flex', alignItems: 'flex-end', gap: 24 }}>
              <div
                style={{
                  fontFamily: theme.fonts.mono,
                  fontSize: 132,
                  lineHeight: 1,
                  color: ink,
                  fontVariantNumeric: 'tabular-nums',
                  letterSpacing: '-0.02em',
                }}
              >
                {clock}
              </div>
              <div style={{ fontFamily: theme.fonts.mono, fontSize: 24, color: inkSoft, paddingBottom: 18 }}>{clockSub}</div>
            </div>
          ) : null}
          <div style={{ marginTop: 22, height: 4, width: '40%', background: dark ? 'rgba(244,247,244,0.12)' : 'rgba(10,11,10,0.08)' }}>
            <div style={{ height: '100%', width: `${progress * 100}%`, background: theme.colors.brand + (dark ? '' : '') }} />
          </div>
        </div>
      </div>
    </AbsoluteFill>
  )
}

/* ── 放大镜：截图局部放大，用来「证明」界面上真的没有关闭按钮 ── */
export const Loupe: React.FC<{
  src: string
  /** 放大镜中心在舞台上的坐标 */
  cx: number
  cy: number
  /** 被观察点在原图（1920×1080）上的坐标 */
  fx: number
  fy: number
  size?: number
  zoom?: number
  ring?: string
  appearAt?: number
}> = ({ src, cx, cy, fx, fy, size = 320, zoom = 2.6, ring = theme.colors.white, appearAt = 0 }) => {
  const frame = useCurrentFrame()
  const { fps } = useVideoConfig()
  const p = spring({ frame: frame - appearAt, fps, config: theme.spring.smooth })
  const k = zoom * p
  return (
    <div
      style={{
        position: 'absolute',
        left: cx - size / 2,
        top: cy - size / 2,
        width: size,
        height: size,
        borderRadius: '50%',
        overflow: 'hidden',
        border: `3px solid ${ring}`,
        boxShadow: '0 30px 70px -20px rgba(0,0,0,0.75)',
        opacity: interpolate(p, [0, 0.4], [0, 1], { extrapolateRight: 'clamp' }),
        transform: `scale(${interpolate(p, [0, 1], [0.6, 1])})`,
      }}
    >
      <Img
        src={staticFile(src)}
        style={{
          position: 'absolute',
          width: 1920 * k,
          height: 1080 * k,
          left: size / 2 - fx * k,
          top: size / 2 - fy * k,
          maxWidth: 'none',
        }}
      />
    </div>
  )
}

/* ── 底部字幕条：产品段落里的旁白都由它承担 ── */
export const Caption: React.FC<{
  children: React.ReactNode
  at?: number
  color?: string
  bg?: string
  align?: 'center' | 'left'
  bar?: boolean
}> = ({ children, at = 0, color = theme.colors.white, bg = 'rgba(8,18,13,0.82)', align = 'center', bar = false }) => {
  const frame = useCurrentFrame()
  const { fps } = useVideoConfig()
  const p = spring({ frame: frame - at, fps, config: theme.spring.snappy })
  if (bar) {
    return (
      <div
        style={{
          position: 'absolute',
          left: 0,
          right: 0,
          bottom: 0,
          height: 200,
          background:
            'linear-gradient(180deg, rgba(8,18,13,0) 0%, rgba(8,18,13,0.82) 52%, rgba(8,18,13,0.97) 100%)',
          display: 'flex',
          alignItems: 'flex-end',
          justifyContent: 'center',
          paddingBottom: 46,
          opacity: interpolate(p, [0, 1], [0, 1], { extrapolateRight: 'clamp' }),
        }}
      >
        <div
          style={{
            color,
            fontSize: 38,
            fontWeight: 600,
            letterSpacing: '0.01em',
            textShadow: '0 2px 20px rgba(0,0,0,0.65)',
            transform: `translateY(${interpolate(p, [0, 1], [16, 0])}px)`,
          }}
        >
          {children}
        </div>
      </div>
    )
  }
  return (
    <div
      style={{
        position: 'absolute',
        left: 0,
        right: 0,
        bottom: 64,
        display: 'flex',
        justifyContent: align === 'center' ? 'center' : 'flex-start',
        paddingLeft: align === 'left' ? 72 : 0,
        opacity: p,
        transform: `translateY(${interpolate(p, [0, 1], [22, 0])}px)`,
      }}
    >
      <div
        style={{
          background: bg,
          color,
          padding: '16px 34px',
          borderRadius: 8,
          fontSize: 34,
          fontWeight: 600,
          letterSpacing: '0.01em',
          backdropFilter: 'blur(2px)',
        }}
      >
        {children}
      </div>
    </div>
  )
}
