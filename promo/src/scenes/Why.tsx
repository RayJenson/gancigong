// 幕四 · 为什么躲不掉：设置一次 → 遗忘曲线阶梯 → 悬浮球倒数。
import React from 'react'
import { AbsoluteFill, Img, interpolate, spring, staticFile, useCurrentFrame, useVideoConfig } from 'remotion'
import { theme } from '../theme'
import { DarkGrade, Grain, Vignette } from '../components/Film'
import { Sfx } from '../components/Gadgets'
import { TypeBlock } from '../components/TypeBlock'

const C = theme.colors

const LADDER = ['5 分', '30 分', '12 小时', '1 天', '2 天', '4 天', '7 天']
const LADDER_X = [70, 300, 530, 760, 990, 1220, 1450]
const LADDER_Y = [520, 472, 424, 376, 328, 280, 232]

const SettingsBeat: React.FC<{ local: number }> = ({ local }) => {
  const { fps } = useVideoConfig()
  const frame = useCurrentFrame()
  const p = spring({ frame: local, fps, config: theme.spring.smooth })
  const rows = [
    ['01', '复习时段', '09:00 – 21:30'],
    ['02', '弹窗间隔', '20 分钟'],
    ['03', '单次词数', '10 个'],
  ]
  return (
    <AbsoluteFill style={{ padding: '104px 120px' }}>
      <div style={{ fontSize: 76, fontWeight: 900, letterSpacing: '-0.03em', color: C.white, opacity: p }}>
        你只需要设置一次。
      </div>
      <div
        style={{
          position: 'absolute',
          left: 120,
          top: 260,
          width: 560,
          opacity: interpolate(p, [0, 1], [0, 1]),
        }}
      >
        {rows.map(([n, k, v], i) => {
          const rp = spring({ frame: local - 12 - i * 6, fps, config: theme.spring.snappy })
          return (
            <div
              key={n}
              style={{
                display: 'flex',
                alignItems: 'baseline',
                gap: 18,
                marginBottom: 26,
                opacity: rp,
                transform: `translateX(${interpolate(rp, [0, 1], [-24, 0])}px)`,
              }}
            >
              <span style={{ fontFamily: theme.fonts.mono, fontSize: 20, color: C.brandLight, letterSpacing: '0.1em' }}>{n}</span>
              <span style={{ fontSize: 30, color: C.whiteDim }}>{k}</span>
              <span style={{ fontSize: 30, color: C.white, fontFamily: theme.fonts.mono }}>{v}</span>
            </div>
          )
        })}
        <div style={{ marginTop: 46, fontSize: 30, color: C.whiteFaint, lineHeight: 1.5 }}>
          之后的每一次提醒，
          <br />
          都由调度器按这个网格算出来。
        </div>
      </div>

      <div
        style={{
          position: 'absolute',
          right: -70,
          top: 196,
          width: 1240,
          height: 782,
          borderRadius: 18,
          overflow: 'hidden',
          border: '1px solid rgba(244,247,244,0.14)',
          boxShadow: '0 60px 120px -40px rgba(0,0,0,0.8)',
          transform: `translateX(${interpolate(p, [0, 1], [70, 0])}px) scale(${interpolate(p, [0, 1], [0.97, 1])})`,
          opacity: p,
        }}
      >
        <Img
          src={staticFile('shots/settings.png')}
          style={{
            position: 'absolute',
            width: 1240,
            height: 775,
            top: 0,
            left: 0,
            transform: `scale(${1 + frame * 0.00012})`,
            transformOrigin: '70% 30%',
          }}
        />
      </div>
    </AbsoluteFill>
  )
}

const LadderBeat: React.FC<{ local: number }> = ({ local }) => {
  const { fps } = useVideoConfig()
  const titleP = spring({ frame: local, fps, config: theme.spring.smooth })

  const climbStart = 26
  const per = 24
  const raw = Math.max(0, (local - climbStart) / per)
  const back = local >= 196
  const idx = Math.max(0, Math.min(LADDER.length - 2, Math.floor(raw)))
  const frac = Math.max(0, Math.min(1, raw - idx))
  const ease = (t: number) => 1 - Math.pow(1 - t, 3)

  let cx = LADDER_X[0]
  let cy = LADDER_Y[0]
  if (back) {
    const bp = interpolate(local, [196, 208], [0, 1], {
      easing: theme.ease.in,
      extrapolateRight: 'clamp',
      extrapolateLeft: 'clamp',
    })
    cx = interpolate(bp, [0, 1], [LADDER_X[6], LADDER_X[0]])
    cy = interpolate(bp, [0, 1], [LADDER_Y[6], LADDER_Y[0]])
  } else if (raw > 0) {
    cx = interpolate(ease(frac), [0, 1], [LADDER_X[idx], LADDER_X[idx + 1]])
    cy = interpolate(ease(frac), [0, 1], [LADDER_Y[idx], LADDER_Y[idx + 1]])
  }
  const pop = 1 + Math.sin(Math.min(1, frac) * Math.PI) * 0.05

  return (
    <AbsoluteFill style={{ padding: '104px 120px' }}>
      <div style={{ fontSize: 70, fontWeight: 900, color: C.white, letterSpacing: '-0.03em', opacity: titleP }}>
        它记得你什么时候会忘。
      </div>

      {/* 阶梯与词片共用同一套坐标，避免两套坐标系对不上 */}
      <div style={{ position: 'absolute', left: 120, top: 230, width: 1700, height: 700 }}>
        <svg width={1700} height={700} style={{ position: 'absolute', inset: 0 }}>
          {LADDER_X.map((x, i) => {
            const p = spring({ frame: local - 4 - i * 5, fps, config: theme.spring.smooth })
            const prev = i > 0 ? { x: LADDER_X[i - 1], y: LADDER_Y[i - 1] } : null
            return (
              <g key={i} opacity={p}>
                {prev ? (
                  <path
                    d={`M ${prev.x} ${prev.y} L ${prev.x} ${LADDER_Y[i]} L ${x} ${LADDER_Y[i]}`}
                    fill="none"
                    stroke="rgba(244,247,244,0.2)"
                    strokeWidth={2}
                    strokeDasharray="6 8"
                  />
                ) : null}
                <circle cx={x} cy={LADDER_Y[i]} r={i === 6 ? 9 : 6} fill={i === 6 ? C.brandLight : 'rgba(244,247,244,0.45)'} />
                <text
                  x={x}
                  y={LADDER_Y[i] - 28}
                  fill={i === 6 ? C.brandLight : 'rgba(244,247,244,0.6)'}
                  fontSize={26}
                  fontWeight={600}
                  fontFamily={theme.fonts.display}
                  textAnchor="middle"
                >
                  {LADDER[i]}
                </text>
              </g>
            )
          })}
        </svg>

        <div
          style={{
            position: 'absolute',
            left: cx - 96,
            top: cy - 132,
            width: 192,
            height: 56,
            borderRadius: 28,
            background: back ? 'rgba(178,58,58,0.92)' : C.brand,
            border: '1px solid rgba(244,247,244,0.25)',
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'center',
            color: C.white,
            fontSize: 27,
            fontWeight: 700,
            letterSpacing: '0.01em',
            transform: `scale(${pop})`,
            boxShadow: '0 18px 40px -14px rgba(0,0,0,0.7)',
            opacity: interpolate(local, [8, 18], [0, 1], { extrapolateLeft: 'clamp', extrapolateRight: 'clamp' }),
          }}
        >
          abandon
        </div>
      </div>

      <div
        style={{
          position: 'absolute',
          left: 120,
          bottom: 104,
          fontSize: 32,
          color: C.whiteDim,
          opacity: interpolate(local, [10, 22], [0, 1], { extrapolateLeft: 'clamp', extrapolateRight: 'clamp' }),
        }}
      >
        7 个台阶：答对往上爬一格，答错直接回到 5 分钟。
      </div>

      <div
        style={{
          position: 'absolute',
          left: 120,
          bottom: 36,
          fontSize: 42,
          fontWeight: 800,
          color: C.brandLight,
          opacity: interpolate(local, [196, 212], [0, 1], { extrapolateLeft: 'clamp', extrapolateRight: 'clamp' }),
          transform: `translateY(${interpolate(local, [196, 212], [14, 0], { extrapolateLeft: 'clamp', extrapolateRight: 'clamp' })}px)`,
        }}
      >
        答错，退回 5 分钟。
      </div>
    </AbsoluteFill>
  )
}

const FloatBeat: React.FC<{ local: number }> = ({ local }) => {
  const { fps } = useVideoConfig()
  const p = spring({ frame: local, fps, config: theme.spring.smooth })
  const q = spring({ frame: local - 10, fps, config: theme.spring.bouncy })
  const breathe = 1 + Math.sin(local / 16) * 0.012
  return (
    <AbsoluteFill style={{ padding: '104px 120px' }}>
      <div style={{ fontSize: 70, fontWeight: 900, color: C.white, letterSpacing: '-0.03em', opacity: p }}>
        不弹窗的时候，
        <br />
        它就在屏幕边上倒数。
      </div>
      <div style={{ position: 'absolute', left: 120, top: 420, fontSize: 30, color: C.whiteDim, opacity: q, lineHeight: 1.7 }}>
        72px 的圆环，剩下多少时间一眼就知道。
        <br />
        点开是今日待复习、错词本和下一轮倒计时。
      </div>

      <div
        style={{
          position: 'absolute',
          left: 210,
          top: 700,
          width: 210,
          height: 210,
          opacity: q,
          transform: `scale(${interpolate(q, [0, 1], [0.4, 1]) * breathe})`,
        }}
      >
        <Img src={staticFile('shots/float-ball.png')} style={{ width: 210, height: 210 }} />
      </div>

      <div
        style={{
          position: 'absolute',
          right: 200,
          top: 210,
          width: 430,
          opacity: q,
          transform: `translateY(${interpolate(q, [0, 1], [36, 0])}px) scale(${interpolate(q, [0, 1], [0.94, 1])})`,
          borderRadius: 16,
          overflow: 'hidden',
          boxShadow: '0 50px 100px -30px rgba(0,0,0,0.8)',
        }}
      >
        <Img src={staticFile('shots/float-menu.png')} style={{ width: 430, height: 573 }} />
      </div>
    </AbsoluteFill>
  )
}

export const Why: React.FC = () => {
  const frame = useCurrentFrame()
  return (
    <AbsoluteFill style={{ background: C.canvas }}>
      {frame < 260 ? <SettingsBeat local={frame} /> : null}
      {frame >= 260 && frame < 560 ? <LadderBeat local={frame - 260} /> : null}
      {frame >= 560 ? <FloatBeat local={frame - 560} /> : null}
      <DarkGrade />
      <Grain dark />
      <Vignette strength={0.22} />
      <Sfx name="whoosh" at={0} vol={0.35} />
      <Sfx name="tick" at={262} vol={0.35} />
      <Sfx name="tick" at={562} vol={0.35} />
    </AbsoluteFill>
  )
}
