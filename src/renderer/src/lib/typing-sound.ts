/** 打字音效：点击声用带通噪声 + 低频敲击合成，错误声用下滑锯齿波，过词确认音用双音钟琴 */

let ctx: AudioContext | null = null
let noise: AudioBuffer | null = null

function audio(): AudioContext | null {
  if (!ctx) {
    const Ctor =
      window.AudioContext ??
      (window as unknown as { webkitAudioContext?: typeof AudioContext }).webkitAudioContext
    if (!Ctor) return null
    try {
      ctx = new Ctor()
    } catch {
      return null
    }
  }
  if (ctx.state === 'suspended') void ctx.resume()
  return ctx
}

function noiseBuffer(ac: AudioContext): AudioBuffer {
  if (noise) return noise
  const len = Math.floor(ac.sampleRate * 0.08)
  const buf = ac.createBuffer(1, len, ac.sampleRate)
  const data = buf.getChannelData(0)
  for (let i = 0; i < len; i += 1) data[i] = Math.random() * 2 - 1
  noise = buf
  return buf
}

export function playKey(): void {
  const ac = audio()
  if (!ac) return
  const t = ac.currentTime

  const src = ac.createBufferSource()
  src.buffer = noiseBuffer(ac)
  const band = ac.createBiquadFilter()
  band.type = 'bandpass'
  band.frequency.value = 1_700 + Math.random() * 700
  band.Q.value = 1.2
  const click = ac.createGain()
  click.gain.setValueAtTime(0.0001, t)
  click.gain.exponentialRampToValueAtTime(0.14, t + 0.004)
  click.gain.exponentialRampToValueAtTime(0.0001, t + 0.06)
  src.connect(band).connect(click).connect(ac.destination)
  src.start(t)
  src.stop(t + 0.07)

  const thump = ac.createOscillator()
  thump.type = 'triangle'
  thump.frequency.setValueAtTime(170, t)
  thump.frequency.exponentialRampToValueAtTime(85, t + 0.05)
  const body = ac.createGain()
  body.gain.setValueAtTime(0.06, t)
  body.gain.exponentialRampToValueAtTime(0.0001, t + 0.06)
  thump.connect(body).connect(ac.destination)
  thump.start(t)
  thump.stop(t + 0.07)
}

/** 单声钟琴音：正弦基频 + 两个泛音，快起音长衰减，听起来像敲了一下木琴 */
function strikeBell(ac: AudioContext, at: number, freq: number, level: number): void {
  const partials: { ratio: number; amp: number; decay: number }[] = [
    { ratio: 1, amp: 1, decay: 0.34 },
    { ratio: 2, amp: 0.26, decay: 0.2 },
    { ratio: 3, amp: 0.1, decay: 0.13 },
  ]
  for (const part of partials) {
    const osc = ac.createOscillator()
    osc.type = 'sine'
    osc.frequency.value = freq * part.ratio
    const gain = ac.createGain()
    const peak = level * part.amp
    gain.gain.setValueAtTime(0.0001, at)
    gain.gain.exponentialRampToValueAtTime(peak, at + 0.006)
    gain.gain.exponentialRampToValueAtTime(0.0001, at + part.decay)
    osc.connect(gain).connect(ac.destination)
    osc.start(at)
    osc.stop(at + part.decay + 0.02)
  }
}

/** 打完一个词的确认音：G5 → C6 两声上行「噔噔」 */
export function playChime(): void {
  const ac = audio()
  if (!ac) return
  const t = ac.currentTime + 0.01
  strikeBell(ac, t, 783.99, 0.1)
  strikeBell(ac, t + 0.13, 1046.5, 0.085)
}

/** 选项选对：C6 → E6 → G6 大三和弦琶音，比过词音更亮、更有「答对了」的完成感 */
export function playCorrect(): void {
  const ac = audio()
  if (!ac) return
  const t = ac.currentTime + 0.01
  strikeBell(ac, t, 1046.5, 0.085)
  strikeBell(ac, t + 0.085, 1318.51, 0.078)
  strikeBell(ac, t + 0.17, 1567.98, 0.072)
}

/** 选项选错：A4 → E4 下滑两声，带一点闷的低频撞击，比打字错音更沉、更像「这题错了」 */
export function playWrong(): void {
  const ac = audio()
  if (!ac) return
  const t = ac.currentTime + 0.01

  // 第一声：A4 短促钟琴
  const bell = ac.createOscillator()
  bell.type = 'sine'
  bell.frequency.setValueAtTime(440, t)
  bell.frequency.exponentialRampToValueAtTime(392, t + 0.16)
  const bellGain = ac.createGain()
  bellGain.gain.setValueAtTime(0.0001, t)
  bellGain.gain.exponentialRampToValueAtTime(0.09, t + 0.006)
  bellGain.gain.exponentialRampToValueAtTime(0.0001, t + 0.2)
  bell.connect(bellGain).connect(ac.destination)
  bell.start(t)
  bell.stop(t + 0.22)

  // 第二声：E4 更低，落下去收住
  const low = ac.createOscillator()
  low.type = 'sine'
  low.frequency.setValueAtTime(329.63, t + 0.15)
  low.frequency.exponentialRampToValueAtTime(293.66, t + 0.3)
  const lowGain = ac.createGain()
  lowGain.gain.setValueAtTime(0.0001, t + 0.15)
  lowGain.gain.exponentialRampToValueAtTime(0.085, t + 0.156)
  lowGain.gain.exponentialRampToValueAtTime(0.0001, t + 0.42)
  low.connect(lowGain).connect(ac.destination)
  low.start(t + 0.15)
  low.stop(t + 0.44)

  // 垫一层低通噪声，让「错」有落地感，不至于轻飘飘
  const thud = ac.createBufferSource()
  thud.buffer = noiseBuffer(ac)
  const lp = ac.createBiquadFilter()
  lp.type = 'lowpass'
  lp.frequency.value = 320
  const thudGain = ac.createGain()
  thudGain.gain.setValueAtTime(0.0001, t)
  thudGain.gain.exponentialRampToValueAtTime(0.05, t + 0.008)
  thudGain.gain.exponentialRampToValueAtTime(0.0001, t + 0.11)
  thud.connect(lp).connect(thudGain).connect(ac.destination)
  thud.start(t)
  thud.stop(t + 0.13)
}

export function playError(): void {
  const ac = audio()
  if (!ac) return
  const t = ac.currentTime

  const osc = ac.createOscillator()
  osc.type = 'sawtooth'
  osc.frequency.setValueAtTime(240, t)
  osc.frequency.exponentialRampToValueAtTime(110, t + 0.18)
  const filter = ac.createBiquadFilter()
  filter.type = 'lowpass'
  filter.frequency.value = 900
  const gain = ac.createGain()
  gain.gain.setValueAtTime(0.0001, t)
  gain.gain.exponentialRampToValueAtTime(0.12, t + 0.01)
  gain.gain.exponentialRampToValueAtTime(0.0001, t + 0.22)
  osc.connect(filter).connect(gain).connect(ac.destination)
  osc.start(t)
  osc.stop(t + 0.24)

  const wobble = ac.createOscillator()
  wobble.type = 'square'
  wobble.frequency.setValueAtTime(120, t)
  wobble.frequency.linearRampToValueAtTime(90, t + 0.18)
  const wobbleGain = ac.createGain()
  wobbleGain.gain.setValueAtTime(0.05, t)
  wobbleGain.gain.exponentialRampToValueAtTime(0.0001, t + 0.2)
  wobble.connect(filter).connect(wobbleGain).connect(ac.destination)
  wobble.start(t)
  wobble.stop(t + 0.21)
}
