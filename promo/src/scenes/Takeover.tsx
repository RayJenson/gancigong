// 幕三 · 主动强制记忆：全片核心，58 秒。窗口压上来、关不掉、退不掉、只剩开始复习。
import React from 'react'
import { AbsoluteFill, Img, interpolate, spring, staticFile, useCurrentFrame, useVideoConfig } from 'remotion'
import { theme } from '../theme'
import { DarkGrade, Grain, Vignette } from '../components/Film'
import { Caption, KeyCap, Loupe, ShotPlaceholder, Sfx } from '../components/Gadgets'

const C = theme.colors

/* 节拍表（本地帧，30fps） */
const B = {
  to20: 50,
  slam: 62,
  q1: 78,
  noClose: 200,
  altF4: 320,
  altTab: 440,
  quota: 560,
  onlyButton: 760,
  cuts: 812,
  summary: 1560,
  close: 1660,
} as const

const STEPS = (() => {
  const out: { start: number; dur: number; i: number }[] = []
  let t = B.cuts
  for (let i = 0; i < 24; i++) {
    const dur = i < 12 ? 30 : 26
    out.push({ start: t, dur, i })
    t += dur
  }
  return out
})()

const BASE = ['01', '02', '03', '04', '05', '06', '07', '08', '09', '10', '11', '12', '01', '02', '03', '04', '05', '06', '07', '08', '09', '10', '11', '12']
const WRONGS = ['02', '05', '08', '11']

const Cursor: React.FC<{ x: number; y: number; o?: number }> = ({ x, y, o = 1 }) => (
  <svg
    width={40}
    height={52}
    viewBox="0 0 40 52"
    style={{ position: 'absolute', left: x, top: y, opacity: o, filter: 'drop-shadow(0 6px 10px rgba(0,0,0,0.55))' }}
  >
    <path d="M5 3 L5 41 L14 32 L20 47 L27 44 L21 29 L35 29 Z" fill="#ffffff" stroke="#0a0b0a" strokeWidth="2.6" />
  </svg>
)

/** 截图按指定焦点与倍数放大摆放 */
const Shot: React.FC<{ src: string; k: number; fx: number; fy: number; extra?: number }> = ({
  src,
  k,
  fx,
  fy,
  extra = 1,
}) => {
  const kk = k * extra
  return (
    <AbsoluteFill style={{ overflow: 'hidden' }}>
      <Img
        src={staticFile(src)}
        style={{
          position: 'absolute',
          width: 1920,
          height: 1080,
          maxWidth: 'none',
          transformOrigin: '0 0',
          transform: `translate(${960 - fx * kk}px, ${540 - fy * kk}px) scale(${kk})`,
        }}
      />
    </AbsoluteFill>
  )
}

/* 延后额度：3 → 2 → 1 → 0 */
const QuotaCard: React.FC<{ local: number }> = ({ local }) => {
  const { fps } = useVideoConfig()
  const seq = [
    { at: 6, n: '3', label: '今天还能推掉 3 次' },
    { at: 50, n: '2', label: '还能推掉 2 次' },
    { at: 94, n: '1', label: '最后一次' },
    { at: 138, n: '0', label: '额度用完了' },
  ]
  const cur = [...seq].reverse().find((s) => local >= s.at) ?? seq[0]
  const p = spring({ frame: local - cur.at, fps, config: theme.spring.bouncy })
  const dying = cur.n === '0'
  return (
    <AbsoluteFill style={{ background: C.canvas, alignItems: 'center', justifyContent: 'center' }}>
      <div style={{ display: 'flex', alignItems: 'baseline', gap: 28 }}>
        <div
          style={{
            fontFamily: theme.fonts.mono,
            fontSize: 400,
            lineHeight: 1,
            color: dying ? C.whiteFaint : C.white,
            transform: `scale(${interpolate(p, [0, 1], [0.82, 1])})`,
            fontVariantNumeric: 'tabular-nums',
            letterSpacing: '-0.04em',
          }}
        >
          {cur.n}
        </div>
        <div style={{ fontSize: 46, color: C.whiteDim, fontFamily: theme.fonts.mono, letterSpacing: '0.1em' }}>次延后</div>
      </div>
      <div style={{ marginTop: 10, fontSize: 42, color: dying ? C.brandLight : C.whiteDim, letterSpacing: '0.02em' }}>
        {cur.label}
      </div>
      <div style={{ position: 'absolute', bottom: 120, fontSize: 22, color: C.whiteFaint, fontFamily: theme.fonts.mono, letterSpacing: '0.2em' }}>
        DELAY QUOTA / 每日重置
      </div>
    </AbsoluteFill>
  )
}

export const Takeover: React.FC = () => {
  const frame = useCurrentFrame()
  const { fps, durationInFrames } = useVideoConfig()

  const inCuts = frame >= B.cuts && frame < B.summary
  const step = inCuts ? STEPS.find((s) => frame >= s.start && frame < s.start + s.dur) : undefined

  // 窗口压上来的那一下
  const slam = spring({ frame: frame - B.slam, fps, config: theme.spring.bouncy })
  const slamScale = interpolate(slam, [0, 1], [1.18, 1])
  const slamOpacity = interpolate(frame, [B.slam, B.slam + 3], [0, 1], { extrapolateLeft: 'clamp', extrapolateRight: 'clamp' })

  // 结束：窗口缩回去
  const closeP = interpolate(frame, [B.close, B.close + 16], [0, 1], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
    easing: theme.ease.in,
  })
  const winScale = slamScale * (1 - closeP * 0.06)
  const winOpacity = slamOpacity * (1 - closeP)

  const clock = frame < B.to20 ? '19:59' : '20:00'
  const desktopProgress = interpolate(frame, [0, B.to20], [0.52, 0.98], {
    extrapolateRight: 'clamp',
    easing: theme.ease.inOut,
  })

  // 光标轨迹
  const cursor = (() => {
    if (frame < B.noClose || frame > B.onlyButton + 40) return null
    if (frame < B.altF4) {
      const p = interpolate(frame, [B.noClose, B.noClose + 46], [0, 1], { easing: theme.ease.inOut, extrapolateLeft: 'clamp', extrapolateRight: 'clamp' })
      return { x: interpolate(p, [0, 1], [1480, 1806]), y: interpolate(p, [0, 1], [860, 96]) }
    }
    const p = interpolate(frame, [B.altF4, B.altF4 + 30], [0, 1], { easing: theme.ease.out, extrapolateLeft: 'clamp', extrapolateRight: 'clamp' })
    return { x: interpolate(p, [0, 1], [1806, 960]), y: interpolate(p, [0, 1], [96, 968]) }
  })()

  const floatIn = spring({ frame: frame - (B.close + 8), fps, config: theme.spring.bouncy })
  const summaryP = spring({ frame: frame - B.summary, fps, config: theme.spring.smooth })

  const shotKind = step ? step.i % 4 : 0

  return (
    <AbsoluteFill style={{ background: C.paper }}>
      {/* 底层：桌面占位（真实录屏由后期替换） */}
      <ShotPlaceholder
        code="SHOT A"
        spec="1920 × 1080 · 60fps"
        desc="19:58 桌面日常｜鼠标在动｜任务栏可见"
        clock={clock}
        clockSub={frame < B.to20 ? '距离下一轮 1 分钟' : '到点了'}
        progress={desktopProgress}
      />

      {/* 复习窗口：全屏压上来 */}
      {frame >= B.slam ? (
        <AbsoluteFill
          style={{
            transform: `scale(${winScale})`,
            opacity: winOpacity,
            boxShadow: '0 60px 160px -40px rgba(0,0,0,0.8)',
          }}
        >
          {inCuts && step ? (
            <>
              <Shot
                src={`shots/${(step.i % 8 === 3 ? `word-${WRONGS[Math.floor(step.i / 8) % WRONGS.length]}-wrong` : `word-${BASE[step.i]}`)}.png`}
                k={shotKind === 1 ? 3.2 : shotKind === 2 ? 1.95 : 1.0}
                fx={shotKind === 1 ? 958 : 958}
                fy={shotKind === 1 ? 448 : shotKind === 2 ? 655 : 540}
                extra={1 + ((frame - step.start) / step.dur) * 0.035}
              />
            </>
          ) : frame < B.quota || frame >= B.onlyButton ? (
            <Shot src="shots/review-choice.png" k={1} fx={960} fy={540} extra={1 + frame * 0.00003} />
          ) : null}

          {/* 放大镜：界面右上角真的没有关闭键 */}
          {frame >= B.noClose + 54 && frame < B.altF4 ? (
            <Loupe
              src="shots/review-choice.png"
              cx={1560}
              cy={300}
              fx={1830}
              fy={30}
              size={340}
              zoom={3.2}
              appearAt={B.noClose + 54}
            />
          ) : null}

          {cursor ? <Cursor x={cursor.x} y={cursor.y} /> : null}

          {/* 键帽：Alt+F4 / Alt+Tab */}
          {frame >= B.altF4 && frame < B.altTab ? (
            <div style={{ position: 'absolute', left: 0, right: 0, bottom: 300, display: 'flex', justifyContent: 'center', gap: 16 }}>
              <KeyCap label="Alt" pressAt={B.altF4 + 14} size={78} />
              <KeyCap label="F4" pressAt={B.altF4 + 14} size={78} strike />
            </div>
          ) : null}
          {frame >= B.altTab && frame < B.quota ? (
            <div style={{ position: 'absolute', left: 0, right: 0, bottom: 300, display: 'flex', justifyContent: 'center', gap: 16 }}>
              <KeyCap label="Alt" pressAt={B.altTab + 14} size={78} />
              <KeyCap label="Tab" pressAt={B.altTab + 14} size={78} strike />
            </div>
          ) : null}

          {/* 字幕 */}
          {frame >= 66 && frame < 124 ? <Caption bar at={66}>20:00 · 它来了</Caption> : null}
          {frame >= 126 && frame < B.noClose ? <Caption bar at={126}>没有提前通知，也没有「准备好再开始」</Caption> : null}
          {frame >= B.noClose + 4 && frame < B.noClose + 60 ? <Caption bar at={B.noClose + 4}>你去找关闭按钮</Caption> : null}
          {frame >= B.noClose + 66 && frame < B.altF4 ? (
            <Caption bar at={B.noClose + 66} color="#f0857e">
              这里没有关闭按钮
            </Caption>
          ) : null}
          {frame >= B.altF4 + 26 && frame < B.altF4 + 96 ? (
            <Caption bar at={B.altF4 + 26} color="#f0857e">
              Alt + F4　关不掉
            </Caption>
          ) : null}
          {frame >= B.altTab + 34 && frame < B.quota ? (
            <Caption bar at={B.altTab + 34} color="#f0857e">
              Alt + Tab　切不走
            </Caption>
          ) : null}
          {frame >= B.onlyButton && frame < B.cuts ? (
            <Caption bar at={B.onlyButton}>只剩一个按钮：开始复习</Caption>
          ) : null}

          {/* 快剪 HUD */}
          {inCuts && step ? (
            <>
              <div style={{ position: 'absolute', left: 0, right: 0, bottom: 0, height: 220, background: 'linear-gradient(180deg, rgba(8,18,13,0) 0%, rgba(8,18,13,0.62) 26%, rgba(8,18,13,0.96) 62%)', pointerEvents: 'none' }} />
              <div style={{ position: 'absolute', top: 0, left: 0, height: 5, width: `${((step.i + 1) / 24) * 100}%`, background: C.brandLight }} />
              <div
                style={{
                  position: 'absolute',
                  left: 72,
                  bottom: 46,
                  fontFamily: theme.fonts.mono,
                  fontSize: 56,
                  color: C.white,
                  fontVariantNumeric: 'tabular-nums',
                  opacity: 0.92,
                }}
              >
                {String(step.i + 1).padStart(2, '0')}
                <span style={{ fontSize: 26, opacity: 0.5 }}> / 24</span>
              </div>
              <div
                style={{
                  position: 'absolute',
                  right: 72,
                  bottom: 54,
                  fontFamily: theme.fonts.mono,
                  fontSize: 34,
                  color: C.whiteDim,
                  fontVariantNumeric: 'tabular-nums',
                }}
              >
                {(() => {
                  const sec = Math.floor(((step.i + 1) * 72) / 24)
                  return `${String(Math.floor(sec / 60)).padStart(2, '0')}:${String(sec % 60).padStart(2, '0')}`
                })()}
              </div>
            </>
          ) : null}
        </AbsoluteFill>
      ) : null}

      {/* 额度卡（整块盖住） */}
      {frame >= B.quota && frame < B.onlyButton ? (
        <AbsoluteFill>
          <QuotaCard local={frame - B.quota} />
        </AbsoluteFill>
      ) : null}

      {/* 结算 */}
      {frame >= B.summary && frame < B.close ? (
        <AbsoluteFill style={{ background: C.canvas, alignItems: 'center', justifyContent: 'center' }}>
          <div style={{ opacity: summaryP, transform: `translateY(${interpolate(summaryP, [0, 1], [30, 0])}px)` }}>
            <div style={{ fontFamily: theme.fonts.mono, fontSize: 22, letterSpacing: '0.24em', color: C.whiteFaint, textAlign: 'center' }}>
              本轮复习结束
            </div>
            <div
              style={{
                marginTop: 24,
                fontFamily: theme.fonts.mono,
                fontSize: 210,
                lineHeight: 1,
                color: C.white,
                textAlign: 'center',
                fontVariantNumeric: 'tabular-nums',
                letterSpacing: '-0.04em',
              }}
            >
              24<span style={{ fontSize: 110, opacity: 0.45 }}> / 24</span>
            </div>
            <div style={{ marginTop: 26, fontSize: 34, color: C.whiteDim, textAlign: 'center' }}>
              认识 22 · 不认识 2 · 用时 1 分 12 秒
            </div>
          </div>
        </AbsoluteFill>
      ) : null}

      {/* 桌面回来了 */}
      {frame >= B.close ? (
        <AbsoluteFill>
          <div
            style={{
              position: 'absolute',
              right: 150,
              bottom: 190,
              width: 108,
              height: 108,
              opacity: floatIn,
              transform: `scale(${interpolate(floatIn, [0, 1], [0.5, 1])})`,
            }}
          >
            <Img src={staticFile('shots/float-ball.png')} style={{ width: 108, height: 108 }} />
          </div>
          <Caption bar at={B.close + 10}>复习完最后一个词，窗口自己关掉了</Caption>
        </AbsoluteFill>
      ) : null}

      <DarkGrade />
      <Grain />
      <Vignette strength={0.12} />

      {/* 声音 */}
      <Sfx name="beep" at={B.to20 - 4} vol={0.32} />
      <Sfx name="thump" at={B.slam - 2} vol={0.95} />
      <Sfx name="tick" at={B.q1} vol={0.4} />
      <Sfx name="whoosh" at={B.noClose + 2} vol={0.3} />
      <Sfx name="thump" at={B.altF4 + 12} vol={0.5} />
      <Sfx name="thump" at={B.altTab + 12} vol={0.5} />
      <Sfx name="lock" at={B.quota + 50} vol={0.55} />
      <Sfx name="lock" at={B.quota + 94} vol={0.6} />
      <Sfx name="lock" at={B.quota + 138} vol={0.75} />
      <Sfx name="riser" at={B.onlyButton + 4} vol={0.5} />
      <Sfx name="lock" at={B.close + 2} vol={0.5} />

      {/* 快剪：每 4 步一记轻响，别每刀都响 */}
      {STEPS.filter((s) => s.i % 2 === 0).map((s) => (
        <Sfx key={s.i} name="tick" at={s.start} vol={0.22} />
      ))}
      <Sfx name="whoosh" at={B.summary - 4} vol={0.45} />
    </AbsoluteFill>
  )
}
