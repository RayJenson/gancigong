/**
 * 关于页面的独立 CDP 校验：不依赖正在运行的 Tauri 窗口。
 * 起一个 headless Chrome，打开 #/settings，点「关于赶词工」，量尺寸并截图。
 */
import { writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { spawn } from 'node:child_process'

const BASE_URL = process.argv[2] ?? 'http://127.0.0.1:5274'
const PORT = 9333
const CHROME =
  process.env.CHROME_PATH ??
  'C:/Program Files/Google/Chrome/Application/chrome.exe'

const chrome = spawn(
  CHROME,
  [
    '--headless=new',
    `--remote-debugging-port=${PORT}`,
    '--disable-gpu',
    '--hide-scrollbars',
    '--no-first-run',
    '--user-data-dir=' + join(tmpdir(), 'ganci-cdp-profile'),
    'about:blank',
  ],
  { stdio: 'ignore' }
)

const sleep = (ms) => new Promise((r) => setTimeout(r, ms))
let seq = 0
const pending = new Map()

function connect(url) {
  return new Promise((resolve, reject) => {
    const ws = new WebSocket(url)
    ws.addEventListener('message', (ev) => {
      const d = JSON.parse(ev.data)
      if (d.id && pending.has(d.id)) {
        const { resolve: res, reject: rej } = pending.get(d.id)
        pending.delete(d.id)
        if (d.error) rej(new Error(JSON.stringify(d.error)))
        else res(d.result)
      }
    })
    ws.addEventListener('open', () => resolve(ws))
    ws.addEventListener('error', reject)
  })
}

const send = (ws, method, params = {}) =>
  new Promise((resolve, reject) => {
    const id = ++seq
    pending.set(id, { resolve, reject })
    ws.send(JSON.stringify({ id, method, params }))
  })

async function evaluate(ws, expression) {
  const r = await send(ws, 'Runtime.evaluate', {
    expression,
    awaitPromise: true,
    returnByValue: true,
  })
  if (r.exceptionDetails) throw new Error(JSON.stringify(r.exceptionDetails))
  return r.result.value
}

async function shot(ws, name) {
  const { data } = await send(ws, 'Page.captureScreenshot', { format: 'png' })
  const path = join(tmpdir(), name)
  writeFileSync(path, Buffer.from(data, 'base64'))
  return path
}

try {
  // 等 Chrome 把调试端口挂上
  let targets = null
  for (let i = 0; i < 40; i += 1) {
    try {
      targets = await (await fetch(`http://127.0.0.1:${PORT}/json/list`)).json()
      if (targets.length) break
    } catch {
      /* 端口还没起来 */
    }
    await sleep(250)
  }
  if (!targets?.length) throw new Error('Chrome 调试端口没起来')

  const page = targets.find((t) => t.type === 'page')
  const ws = await connect(page.webSocketDebuggerUrl)
  await send(ws, 'Page.enable')
  await send(ws, 'Runtime.enable')
  await send(ws, 'Emulation.setDeviceMetricsOverride', {
    width: 1440,
    height: 1000,
    deviceScaleFactor: 1,
    mobile: false,
  })

  const errors = []
  ws.addEventListener('message', (ev) => {
    const d = JSON.parse(ev.data)
    if (d.method === 'Runtime.exceptionThrown') {
      errors.push(d.params.exceptionDetails?.exception?.description ?? 'unknown')
    }
    if (d.method === 'Runtime.consoleAPICalled' && d.params.type === 'error') {
      errors.push(d.params.args.map((a) => a.value ?? a.description).join(' '))
    }
  })

  await send(ws, 'Page.navigate', { url: `${BASE_URL}/#/settings` })
  await sleep(2500)

  const tabCount = await evaluate(
    ws,
    `document.querySelectorAll('[role="tab"]').length`
  )
  const tabLabels = await evaluate(
    ws,
    `[...document.querySelectorAll('[role="tab"]')].map(t => t.querySelector('.tab-label')?.textContent)`
  )
  const hintOfAbout = await evaluate(
    ws,
    `[...document.querySelectorAll('[role="tab"]')].map(t => t.querySelector('.tab-value')?.textContent)`
  )

  // 点「关于赶词工」
  const clicked = await evaluate(
    ws,
    `(() => {
      const t = [...document.querySelectorAll('[role="tab"]')].find(x => x.id === 'tab-about')
      if (!t) return false
      t.click()
      return true
    })()`
  )
  await sleep(600)

  const about = await evaluate(
    ws,
    `(() => {
      const upd = document.getElementById('panel-about-update')
      const prj = document.getElementById('panel-about-project')
      if (!upd || !prj) return { missing: true }
      const vis = (el) => getComputedStyle(el).display !== 'none'
      const r1 = upd.getBoundingClientRect()
      const r2 = prj.getBoundingClientRect()
      return {
        active: document.querySelector('[role="tab"].is-active')?.id,
        updateVisible: vis(upd),
        projectVisible: vis(prj),
        updateRect: { w: Math.round(r1.width), h: Math.round(r1.height) },
        projectRect: { w: Math.round(r2.width), h: Math.round(r2.height) },
        versionChip: upd.querySelector('.panel-chip')?.textContent?.trim(),
        verState: upd.querySelector('.ver-state')?.textContent?.trim(),
        hasCheckBtn: !!upd.querySelector('button'),
        switchRows: upd.querySelectorAll('.switch-row').length,
        autoSwitchOn: upd.querySelector('.n-switch--active') !== null,
        metaRows: [...upd.querySelectorAll('.meta-row')].map(r => r.textContent.trim()),
        infoItems: [...prj.querySelectorAll('.info-item')].map(i => i.textContent.trim()),
        repoUrl: prj.querySelector('.repo-url')?.textContent?.trim(),
        overflowX: (() => {
          const m = document.querySelector('.tab-body')
          return m ? m.scrollWidth - m.clientWidth : -1
        })(),
      }
    })()`
  )

  const shot1 = await shot(ws, 'ganci-about-tab.png')

  // 触发一次检查更新，看 loading / 结果渲染
  const clickedCheck = await evaluate(
    ws,
    `(() => {
      const b = [...document.querySelectorAll('#panel-about-update button')]
        .find(x => x.textContent.includes('检查更新'))
      if (!b) return false
      b.click()
      return true
    })()`
  )
  await sleep(1200)
  const afterCheck = await evaluate(
    ws,
    `(() => {
      const upd = document.getElementById('panel-about-update')
      return {
        state: upd.querySelector('.ver-state')?.textContent?.trim(),
        err: upd.querySelector('.update-error')?.textContent?.trim() ?? null,
        lastChecked: [...upd.querySelectorAll('.meta-row')]
          .find(r => r.textContent.includes('上次检查'))?.querySelector('.meta-val')?.textContent?.trim(),
      }
    })()`
  )
  const shot2 = await shot(ws, 'ganci-about-checked.png')

  // 暗色模式再看一眼
  await send(ws, 'Emulation.setEmulatedMedia', {
    features: [{ name: 'prefers-color-scheme', value: 'dark' }],
  })
  await sleep(700)
  const dark = await evaluate(
    ws,
    `(() => {
      const upd = document.getElementById('panel-about-update')
      const card = upd.querySelector('.ver-card')
      return {
        theme: document.documentElement.dataset.theme,
        cardBg: getComputedStyle(card).backgroundColor,
        titleColor: getComputedStyle(upd.querySelector('.panel-title')).color,
      }
    })()`
  )
  const shot3 = await shot(ws, 'ganci-about-dark.png')

  // 窄屏
  await send(ws, 'Emulation.setEmulatedMedia', { features: [] })
  await send(ws, 'Emulation.setDeviceMetricsOverride', {
    width: 620,
    height: 900,
    deviceScaleFactor: 1,
    mobile: false,
  })
  await sleep(600)
  const narrow = await evaluate(
    ws,
    `(() => {
      const upd = document.getElementById('panel-about-update')
      const prj = document.getElementById('panel-about-project')
      const body = document.querySelector('.tab-body')
      return {
        verFlex: getComputedStyle(upd.querySelector('.ver-card')).flexDirection,
        infoCols: getComputedStyle(prj.querySelector('.info-grid')).gridTemplateColumns,
        overflowX: body ? body.scrollWidth - body.clientWidth : -1,
      }
    })()`
  )
  const shot4 = await shot(ws, 'ganci-about-narrow.png')

  console.log(
    JSON.stringify(
      {
        tabCount,
        tabLabels,
        hintOfAbout,
        clicked,
        about,
        clickedCheck,
        afterCheck,
        dark,
        narrow,
        errors,
        shots: { shot1, shot2, shot3, shot4 },
      },
      null,
      2
    )
  )
} catch (err) {
  console.error('FAILED:', err.message)
  process.exitCode = 1
} finally {
  chrome.kill()
}