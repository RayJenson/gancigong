// 用无头 Chrome 打开真实前端（mock 数据桥接），把宣传片需要的界面截成图。
import puppeteer from 'puppeteer-core'
import { mkdirSync } from 'node:fs'
import { dirname, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const here = dirname(fileURLToPath(import.meta.url))
const OUT = resolve(here, 'public/shots')
mkdirSync(OUT, { recursive: true })

const BASE = 'http://localhost:5273/'
const CHROME = 'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe'

const sleep = (ms) => new Promise((r) => setTimeout(r, ms))

const browser = await puppeteer.launch({
  executablePath: CHROME,
  headless: true,
  args: ['--font-render-hinting=none', '--force-device-scale-factor=1', '--hide-scrollbars'],
})

async function shot({ name, hash, w = 1600, h = 1000, dsf = 2, transparent = false, prepare, settle = 1400 }) {
  const page = await browser.newPage()
  await page.setViewport({ width: w, height: h, deviceScaleFactor: dsf })
  if (transparent) await page.emulateMediaFeatures([{ name: 'prefers-color-scheme', value: 'light' }])
  await page.goto(BASE + '#' + hash, { waitUntil: 'networkidle2' })
  await page.evaluate(() => document.fonts.ready)
  await sleep(settle)
  if (prepare) await prepare(page)
  const file = resolve(OUT, name + '.png')
  await page.screenshot({ path: file, omitBackground: transparent, captureBeyondViewport: false })
  console.log('✓', name, w + 'x' + h)
  await page.close()
}

// ── 应用主界面
await shot({ name: 'dashboard', hash: '/' })
await shot({ name: 'stats', hash: '/stats' })
await shot({
  name: 'settings',
  hash: '/settings',
  prepare: async (p) => {
    // 滚到「复习时段 / 提醒」区域，让参数露出来
    await p.evaluate(() => {
      const el = [...document.querySelectorAll('*')].find(
        (n) => n.children.length === 0 && /复习时段|提醒间隔|弹窗形态/.test(n.textContent || ''),
      )
      el?.scrollIntoView({ block: 'center' })
    })
    await sleep(600)
  },
})

// ── 复习窗口：先截「看中文默写」，再走到「看词选义」，最后截答错状态
const reviewHash = '/review?round=1&mode=fullscreen&lock=app'
await shot({
  name: 'review-spell',
  hash: reviewHash,
  w: 1920,
  h: 1080,
  settle: 1500,
})

async function toChoice(p) {
  await p.keyboard.type('abandon', { delay: 55 })
  await sleep(420)
  await p.keyboard.press('Enter')
  await sleep(900)
}
async function clickOption(p, index) {
  const box = await p.evaluate((i) => {
    const r = document.querySelectorAll('.option-btn')[i].getBoundingClientRect()
    return { x: r.x + r.width / 2, y: r.y + r.height / 2 }
  }, index)
  await p.mouse.click(box.x, box.y)
  await sleep(420)
}

await shot({
  name: 'review-choice',
  hash: reviewHash,
  w: 1920,
  h: 1080,
  settle: 1500,
  prepare: toChoice,
})

await shot({
  name: 'review-wrong',
  hash: reviewHash,
  w: 1920,
  h: 1080,
  settle: 1500,
  prepare: async (p) => {
    await toChoice(p)
    await clickOption(p, 2) // 故意点错：正确项标绿、误选项标红
  },
})

await shot({
  name: 'review-correct',
  hash: reviewHash,
  w: 1920,
  h: 1080,
  settle: 1500,
  prepare: async (p) => {
    await toChoice(p)
    await clickOption(p, 0)
  },
})

// ── 悬浮球与快捷菜单（独立小窗，透明底）
await shot({
  name: 'float-ball',
  hash: '/float',
  w: 72,
  h: 72,
  dsf: 8,
  transparent: true,
  settle: 1200,
})
await shot({
  name: 'float-menu',
  hash: '/float-menu',
  w: 300,
  h: 400,
  dsf: 4,
  transparent: true,
  settle: 1200,
})

await browser.close()
console.log('done →', OUT)
