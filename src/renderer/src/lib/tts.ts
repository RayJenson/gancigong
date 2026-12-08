/**
 * 单词播报：后端按设置里选定的引擎合成并落盘缓存，前端只负责播放。
 * 在线引擎不可用（断网 / 服务异常）时退回系统语音，保证离线也不哑。
 */
import type { TtsEngine } from '@shared/types'

export interface SpeakOptions {
  /** 指定发音人（设置页试听用）；不传 = 跟随设置里的发音人 */
  voice?: string | null
  /** 设置页试听用：失败时不弹全局降级提示，由调用方自己展示详细原因 */
  silent?: boolean
}

export interface SpeakResult {
  ok: boolean
  /** 失败原因，成功时为空串 */
  error: string
  /** 实际用的引擎；完全失败时为 null */
  engine: TtsEngine | null
}

interface Clip {
  audio: string
  engine: TtsEngine
}

/** 首次降级时的提示回调，由 App 里的通知组件注册 */
type FallbackHandler = (error: string, engine: TtsEngine) => void
let fallbackHandler: FallbackHandler | null = null

export function setTtsFallbackHandler(handler: FallbackHandler | null): void {
  fallbackHandler = handler
}

const NOTICE_KEY = 'ganci.ttsFallbackNoticed'

/** 换了发音引擎就重新允许提示一次 */
export function resetTtsFallbackNotice(): void {
  try {
    localStorage.removeItem(NOTICE_KEY)
  } catch {
    /* 隐私模式下拿不到 localStorage，忽略 */
  }
}

/** 只在本次「引擎选择」下提示一次，别每念一个词弹一次 */
function notifyFallback(error: string, engine: TtsEngine): void {
  if (!fallbackHandler) return
  try {
    if (localStorage.getItem(NOTICE_KEY) === '1') return
    localStorage.setItem(NOTICE_KEY, '1')
  } catch {
    /* 存不下就每次都提示，总比闷着强 */
  }
  fallbackHandler(error, engine)
}

/** 内存里留最近合成的音频，反复念同一个词不用再走 IPC */
const MAX_CACHE = 120
const cache = new Map<string, Clip>()

/** 当前选中的引擎：既用于失败提示文案，也用于切换时失效缓存 */
let activeEngine: TtsEngine = 'edge'

/**
 * 同步设置里选的引擎。引擎变了就把内存缓存清掉，
 * 否则切到有道后还会继续播上一个引擎的音频。
 */
export function setTtsEngine(engine: TtsEngine): void {
  if (engine === activeEngine) return
  activeEngine = engine
  cache.clear()
}

/** 换发音人后调用：缓存键不含音色，不清就会继续播旧音色 */
export function clearTtsCache(): void {
  cache.clear()
}

let audio: HTMLAudioElement | null = null
/** 递增的播报序号：异步合成回来时如果已经被新的一句顶掉，就直接丢弃 */
let seq = 0

function remember(key: string, clip: Clip): void {
  if (cache.size >= MAX_CACHE) {
    const oldest = cache.keys().next().value
    if (oldest !== undefined) cache.delete(oldest)
  }
  cache.set(key, clip)
}

function stopAudio(): void {
  if (!audio) return
  const el = audio
  audio = null
  el.onended = null
  el.pause()
  el.removeAttribute('src')
}

function systemSpeak(text: string): void {
  if (!('speechSynthesis' in window)) return
  try {
    const utterance = new SpeechSynthesisUtterance(text)
    utterance.lang = 'en-US'
    utterance.rate = 0.92
    window.speechSynthesis.cancel()
    window.speechSynthesis.speak(utterance)
  } catch {
    /* 系统没装英文语音包时静默跳过 */
  }
}

/** 打断当前播报（切题、离开页面、关闭复习窗口时调用） */
export function stopSpeak(): void {
  seq += 1
  stopAudio()
  try {
    window.speechSynthesis?.cancel()
  } catch {
    /* 无语音接口 */
  }
}

/**
 * 播放一句英文。ok=false 表示回退到了系统语音，error 带具体原因。
 */
export async function speakWord(
  text: string,
  options: SpeakOptions = {}
): Promise<SpeakResult> {
  const term = text.trim()
  if (!term) return { ok: false, error: '文本为空', engine: null }

  const token = ++seq
  stopAudio()

  const voice = options.voice ?? null
  // 缓存键带上引擎与音色：换引擎/换发音人后不该命中旧音频
  const key = `${activeEngine}|${voice ?? 'auto'}|${term}`

  try {
    let clip = cache.get(key)
    if (!clip) {
      clip = await window.ganci.ttsSpeak(term, voice)
      if (clip.audio) remember(key, clip)
    }
    // 合成期间用户已经翻到下一个词了，这句就没必要出声
    if (token !== seq) return { ok: true, error: '', engine: clip.engine }

    // 选的就是系统引擎：后端不回音频，直接用系统语音
    if (clip.engine === 'system' || !clip.audio) {
      systemSpeak(term)
      if (clip.engine === 'system') return { ok: true, error: '', engine: clip.engine }
      return { ok: false, error: '服务返回空音频', engine: clip.engine }
    }

    const el = new Audio(`data:audio/mpeg;base64,${clip.audio}`)
    audio = el
    el.onended = () => {
      if (audio === el) audio = null
    }
    await el.play()
    return { ok: true, error: '', engine: clip.engine }
  } catch (err) {
    const error = err instanceof Error ? err.message : String(err)
    console.warn('[tts] 在线合成失败，改用系统发音', error)
    if (token === seq) {
      systemSpeak(term)
      if (!options.silent) notifyFallback(error, activeEngine)
    }
    return { ok: false, error, engine: null }
  }
}
