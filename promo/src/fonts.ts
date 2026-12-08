// 中文字体走本地文件：Noto Sans SC 可变字重（系统里就有）+ Cascadia Mono 做等宽标注。
import { continueRender, delayRender, staticFile } from 'remotion'

let started = false

export function ensureFonts(): void {
  if (started || typeof document === 'undefined') return
  started = true
  const handle = delayRender('loading local fonts')
  const faces = [
    new FontFace('NotoSC', `url(${staticFile('fonts/NotoSansSC-VF.ttf')}) format('truetype')`, {
      weight: '100 900',
    }),
    new FontFace('Cascadia', `url(${staticFile('fonts/CascadiaMono.ttf')}) format('truetype')`, {
      weight: '400',
    }),
  ]
  Promise.all(faces.map((f) => f.load()))
    .then((loaded) => {
      loaded.forEach((f) => document.fonts.add(f))
      return document.fonts.ready
    })
    .then(() => continueRender(handle))
    .catch(() => continueRender(handle))
}

ensureFonts()
