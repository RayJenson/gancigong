/**
 * 常规设置里「语音代理」一行的独立校验：确认文案已改为「留空自动跟随系统代理」，
 * 并确认长文案不会把右侧输入框挤出容器。
 */
import { writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { spawn } from 'node:child_process'

const BASE_URL = process.argv[2] ?? 'http://127.0.0.1:5274'
const PORT = 9334
const CHROME =
  process.env.CHROME_PATH ?? 'C:/Program Files/Google/Chrome/Application/chrome.exe'

const chrome = spawn(
  CHROME,
  [
    '--headless=new',
    `--remote-debugging-port=${PORT}`,
    '--disable-gpu',
    '--hide-scrollbars',
    '--no-first-run',
    '--user-data-dir=' + join(tmpdir(), 'ganci-cdp-proxy'),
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
  })

  await send(ws, 'Page.navigate', { url: `${BASE_URL}/#/settings` })
  await sleep(2500)

  // 常规设置默认就是第一个页签，直接量
  const probe = await evaluate(
    ws,
    `(() => {
      const rows = [...document.querySelectorAll('.switch-row')]
      const row = rows.find(r => r.querySelector('.switch-title')?.textContent?.includes('语音代理'))
      if (!row) {
        // 引擎不是 edge 时这一行不渲染，返回当前引擎便于判断
        return { found: false, engine: document.querySelector('#panel-basic .engine-pick .is-active')?.textContent?.trim() }
      }
      const title = row.querySelector('.switch-title').textContent.trim()
      const desc = row.querySelector('.switch-desc').textContent.trim()
      const input = row.querySelector('.proxy-input input')
      const rr = row.getBoundingClientRect()
      const ir = input.getBoundingClientRect()
      return {
        found: true,
        title,
        desc,
        placeholder: input.placeholder,
        value: input.value,
        rowH: Math.round(rr.height),
        inputW: Math.round(ir.width),
        // 输入框右边界不能越过行容器
        inputInsideRow: ir.right <= rr.right + 1,
        descLines: Math.round(
          row.querySelector('.switch-desc').getBoundingClientRect().height / 18
        ),
        bodyOverflowX: (() => {
          const b = document.querySelector('.tab-body')
          return b ? b.scrollWidth - b.clientWidth : -1
        })(),
      }
    })()`
  )

  const shotBtn = await evaluate(
    ws,
    `(() => {
      const rows = [...document.querySelectorAll('.switch-row')]
      const row = rows.find(r => r.querySelector('.switch-title')?.textContent?.includes('语音代理'))
      if (!row) return false
      row.scrollIntoView({ block: 'center' })
      return true
    })()`
  )
  await sleep(400)
  const shot1 = await shot(ws, 'ganci-proxy-row.png')

  // 窄屏复查，长文案最容易在这里把输入框挤掉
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
      const rows = [...document.querySelectorAll('.switch-row')]
      const row = rows.find(r => r.querySelector('.switch-title')?.textContent?.includes('语音代理'))
      if (!row) return { found: false }
      const rr = row.getBoundingClientRect()
      const ir = row.querySelector('.proxy-input input').getBoundingClientRect()
      const dr = row.querySelector('.switch-desc').getBoundingClientRect()
      return {
        found: true,
        rowH: Math.round(rr.height),
        inputW: Math.round(ir.width),
        inputInsideRow: ir.right <= rr.right + 1,
        descH: Math.round(dr.height),
        bodyOverflowX: (() => {
          const b = document.querySelector('.tab-body')
          return b ? b.scrollWidth - b.clientWidth : -1
        })(),
      }
    })()`
  )
  const shot2 = await shot(ws, 'ganci-proxy-narrow.png')

  console.log(
    JSON.stringify({ probe, shotBtn, narrow, errors, shots: { shot1, shot2 } }, null, 2)
  )
} catch (err) {
  console.error('FAILED:', err.message)
  process.exitCode = 1
} finally {
  chrome.kill()
}