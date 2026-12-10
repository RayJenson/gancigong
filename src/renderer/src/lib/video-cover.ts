/**
 * 从视频里截一帧当封面。
 *
 * 为什么在渲染层做：Rust 侧没有解码器，硬拉 ffmpeg 会让安装包大一截。
 * 浏览器本来就能解码，借 <video> + <canvas> 取一帧，再把 data URL 丢回后端落盘。
 *
 * 限制：跨域且对方没给 CORS 头的远端视频会被 canvas 污染，此时返回 null，界面走占位图。
 */
export async function captureVideoFrame(url: string, timeoutMs = 15000): Promise<string | null> {
  if (!url) return null
  return new Promise((resolve) => {
    const video = document.createElement('video')
    let settled = false
    let timer = 0

    const cleanup = (): void => {
      window.clearTimeout(timer)
      video.removeAttribute('src')
      try {
        video.load()
      } catch {
        /* 忽略：元素即将移除 */
      }
      video.remove()
    }

    const done = (value: string | null): void => {
      if (settled) return
      settled = true
      cleanup()
      resolve(value)
    }

    const shot = (): void => {
      try {
        const width = video.videoWidth
        const height = video.videoHeight
        if (!width || !height) {
          done(null)
          return
        }
        const scale = Math.min(1, 960 / width)
        const canvas = document.createElement('canvas')
        canvas.width = Math.round(width * scale)
        canvas.height = Math.round(height * scale)
        const ctx = canvas.getContext('2d')
        if (!ctx) {
          done(null)
          return
        }
        ctx.drawImage(video, 0, 0, canvas.width, canvas.height)
        done(canvas.toDataURL('image/jpeg', 0.75))
      } catch {
        // SecurityError：跨域污染，拿不到像素
        done(null)
      }
    }

    timer = window.setTimeout(() => done(null), timeoutMs)

    video.addEventListener(
      'loadeddata',
      () => {
        const duration = video.duration
        const target = Number.isFinite(duration) ? Math.min(Math.max(duration * 0.1, 1), 20) : 1
        try {
          video.currentTime = target
        } catch {
          shot()
        }
      },
      { once: true }
    )
    video.addEventListener('seeked', shot, { once: true })
    video.addEventListener('error', () => done(null), { once: true })

    video.crossOrigin = 'anonymous'
    video.muted = true
    video.preload = 'auto'
    video.style.position = 'fixed'
    video.style.left = '-9999px'
    video.style.width = '320px'
    video.style.opacity = '0'
    video.style.pointerEvents = 'none'

    video.src = url
    document.body.appendChild(video)
  })
}
