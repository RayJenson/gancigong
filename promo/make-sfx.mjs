// 无外部素材，直接合成一套极简音效（16-bit PCM WAV）
import { writeFileSync, mkdirSync } from 'node:fs'
import { resolve, dirname } from 'node:path'
import { fileURLToPath } from 'node:url'

const SR = 44100
const OUT = resolve(dirname(fileURLToPath(import.meta.url)), 'public/sfx')
mkdirSync(OUT, { recursive: true })

const rnd = () => Math.random() * 2 - 1
const clamp = (v) => Math.max(-1, Math.min(1, v))

function wav(name, samples) {
  const n = samples.length
  const buf = Buffer.alloc(44 + n * 2)
  buf.write('RIFF', 0)
  buf.writeUInt32LE(36 + n * 2, 4)
  buf.write('WAVE', 8)
  buf.write('fmt ', 12)
  buf.writeUInt32LE(16, 16)
  buf.writeUInt16LE(1, 20) // PCM
  buf.writeUInt16LE(1, 22) // mono
  buf.writeUInt32LE(SR, 24)
  buf.writeUInt32LE(SR * 2, 28)
  buf.writeUInt16LE(2, 32)
  buf.writeUInt16LE(16, 34)
  buf.write('data', 36)
  buf.writeUInt32LE(n * 2, 40)
  for (let i = 0; i < n; i++) buf.writeInt16LE(Math.round(clamp(samples[i]) * 32767), 44 + i * 2)
  writeFileSync(resolve(OUT, name + '.wav'), buf)
  console.log('·', name, (n / SR).toFixed(2) + 's')
}

const sec = (s) => Math.floor(s * SR)
const make = (dur, fn) => {
  const n = sec(dur)
  const out = new Float32Array(n)
  for (let i = 0; i < n; i++) out[i] = fn(i / SR, i)
  return out
}
// 一阶高通，用来把白噪声削成「咔」而不是「呼」
const hp = (a) => (t, i, prev) => a

// 1. 打字：极短的噪声爆点
wav('type', make(0.045, (t) => {
  const env = Math.exp(-t * 190) * 0.5
  return rnd() * env * (0.6 + 0.4 * Math.sin(t * 9000))
}))

// 2. 低频闷响：关不掉 / 覆盖上来
wav('thump', make(0.9, (t) => {
  const env = Math.exp(-t * 7.5)
  const body = Math.sin(2 * Math.PI * 58 * t) * 0.9 + Math.sin(2 * Math.PI * 91 * t) * 0.25
  const click = rnd() * Math.exp(-t * 260) * 0.35
  return (body * env + click) * 0.85
}))

// 3. 秒针 / 计时
wav('tick', make(0.08, (t) => {
  const env = Math.exp(-t * 120)
  return (Math.sin(2 * Math.PI * 2100 * t) * 0.5 + rnd() * 0.2) * env * 0.45
}))

// 4. 划过：转场
wav('whoosh', make(0.55, (t) => {
  const p = t / 0.55
  const env = Math.sin(Math.PI * Math.pow(p, 0.7)) ** 2
  const tone = Math.sin(2 * Math.PI * (180 + 900 * p) * t) * 0.2
  return (rnd() * 0.75 + tone) * env * 0.55
}))

// 5. 提示音：到点
wav('beep', make(0.5, (t) => {
  const env = Math.exp(-t * 6)
  return (Math.sin(2 * Math.PI * 784 * t) * 0.4 + Math.sin(2 * Math.PI * 1176 * t) * 0.22) * env
}))

// 6. 落锁：延后额度用完
wav('lock', make(0.28, (t) => {
  const env = Math.exp(-t * 40)
  const metal = Math.sin(2 * Math.PI * 430 * t) + Math.sin(2 * Math.PI * 1240 * t) * 0.5
  return (metal * 0.25 + rnd() * Math.exp(-t * 300) * 0.6) * env * 0.7
}))

// 7. 上行推进：进大段落
wav('riser', make(1.6, (t) => {
  const p = t / 1.6
  const env = Math.pow(p, 2.2)
  const sweep = Math.sin(2 * Math.PI * (110 + 520 * p * p) * t) * 0.18
  return (rnd() * 0.5 + sweep) * env * 0.5
}))

// 8. 低频铺底（垫在开场与收尾，音量很低）
wav('drone', make(12, (t) => {
  const vib = 0.5 + 0.5 * Math.sin(2 * Math.PI * 0.09 * t)
  const a = Math.sin(2 * Math.PI * 55 * t)
  const b = Math.sin(2 * Math.PI * 82.4 * t + 0.4)
  const c = Math.sin(2 * Math.PI * 110.3 * t + 1.1) * 0.4
  const fadeIn = Math.min(1, t / 2.5)
  return (a * 0.5 + b * 0.28 + c) * (0.55 + 0.45 * vib) * fadeIn * 0.3
}))

console.log('sfx done →', OUT)
