/**
 * 附着到已运行的赶词工实例，注入 JS 探测 IPC 状态并截图。
 * 用 flatten 会话；evaluate 失败时降级到 Page.captureScreenshot 先确认界面。
 */
import { writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { tmpdir } from 'node:os'

const PORT = 9222
const ver = await (await fetch(`http://127.0.0.1:${PORT}/json/version`)).json()
const ws = new WebSocket(ver.webSocketDebuggerUrl)
await new Promise((r, j) => {
  ws.addEventListener('open', r)
  ws.addEventListener('error', j)
})

let seq = 0
const waiters = new Map()
ws.addEventListener('message', (ev) => {
  const d = JSON.parse(ev.data)
  if (d.id && waiters.has(d.id)) {
    const { res, rej } = waiters.get(d.id)
    waiters.delete(d.id)
    d.error ? rej(new Error(JSON.stringify(d.error))) : res(d.result)
  }
})
function cmd(method, params = {}, sessionId, timeout = 25000) {
  return new Promise((res, rej) => {
    const id = ++seq
    waiters.set(id, { res, rej })
    const payload = { id, method, params }
    if (sessionId) payload.sessionId = sessionId
    ws.send(JSON.stringify(payload))
    setTimeout(() => {
      if (waiters.has(id)) {
        waiters.delete(id)
        rej(new Error('timeout ' + method))
      }
    }, timeout)
  })
}

const { targetInfos } = await cmd('Target.getTargets')
const page = targetInfos.find((t) => t.type === 'page')
console.log('target:', page.targetId.slice(0, 10))

const { sessionId } = await cmd('Target.attachToTarget', {
  targetId: page.targetId,
  flatten: true,
})
console.log('session ok')

// 1) 先截图，确认界面渲染（这一步能过说明页面活着）
try {
  const shot = await cmd('Page.captureScreenshot', { format: 'png' }, sessionId)
  const p = join(tmpdir(), 'ganci-ipc-fixed.png')
  writeFileSync(p, Buffer.from(shot.data, 'base64'))
  console.log('screenshot:', p)
} catch (e) {
  console.log('screenshot failed:', e.message)
}

// 2) 探 IPC
const EXPR = `(async () => {
  const out = { origin: location.origin };
  try {
    const res = await fetch('http://ipc.localhost/tts_voices');
    out.ipcFetch = {
      status: res.status,
      server: res.headers.get('server'),
      acao: res.headers.get('access-control-allow-origin'),
      tauriResp: res.headers.get('tauri-response'),
      body: (await res.text()).slice(0, 80),
    };
  } catch (e) { out.ipcFetch = { error: String(e) }; }
  try {
    const v = await window.__TAURI_INTERNALS__.invoke('tts_voices');
    out.invoke = { ok: true, count: Array.isArray(v) ? v.length : typeof v };
  } catch (e) { out.invoke = { ok: false, err: String(e).slice(0, 200) }; }
  return out;
})()`

try {
  const r = await cmd(
    'Runtime.evaluate',
    { expression: EXPR, awaitPromise: true, returnByValue: true },
    sessionId
  )
  console.log('PROBE:', JSON.stringify(r.result?.value ?? r, null, 2))
} catch (e) {
  console.log('evaluate failed:', e.message)
}

ws.close()
process.exit(0)