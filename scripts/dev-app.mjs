#!/usr/bin/env node
/**
 * 快速启动器：只重建「该重建的那部分」，不跑整包 release 构建。
 *
 *   node scripts/dev-app.mjs            有改动就重建，没改动就直接开（1 秒）
 *   node scripts/dev-app.mjs --force    不管有没有改动，强制重打前端 + 重编
 *   node scripts/dev-app.mjs --no-build 完全不编译，直接开窗口
 *   node scripts/dev-app.mjs --release  走正式包流程（run-app.mjs，带 LTO，慢）
 *
 * 为什么快：正式包是 release profile（lto + codegen-units=1），改一行业务代码也要重跑链接，
 * 几分钟起步；这里用 debug profile，依赖不重编，只重编 gancigong 一个 crate 并把前端嵌进去。
 *
 * 两个坑都在这解决掉：
 *   1) 老进程不退，新进程就是白点一次。App 的 CloseRequested 被拦住了，关窗只是缩到托盘，
 *      进程仍在跑；再启动时 single-instance 插件会让新进程直接退出、把旧窗口顶到前面，
 *      窗口里还是旧页面 —— 看着就像「前端没重打」。所以这里先强杀旧实例再开。
 *   2) 「前端有没有改」不能只看 index.html 的 mtime，这里额外落一个 stamp 文件记录
 *      上次前端构建完成时间，并用它跟 src 目录里最新的文件比较，还会把改了哪个文件打出来。
 *
 * 关于「热更新」：Tauri dev 模式（窗口直接加载 vite 开发服务器）在这台机器上实测加载不出来
 * （白屏，WebView2 日志 uncommitted initial navigation，5273 端口一个请求都没收到），所以不走那条路。
 */
import { spawn, spawnSync } from 'node:child_process'
import { existsSync, readdirSync, statSync, writeFileSync, mkdirSync, readFileSync } from 'node:fs'
import { homedir } from 'node:os'
import { dirname, join, relative, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..')
const srcTauri = join(root, 'src-tauri')
const devExe = join(srcTauri, 'target', 'debug', 'gancigong.exe')
const frontIndex = join(root, 'out', 'tauri-renderer', 'index.html')
const stampFile = join(root, '.cache', 'front.stamp')

const cargoBin = join(homedir(), '.cargo', 'bin')
const env = {
  ...process.env,
  PATH: `${cargoBin}${process.platform === 'win32' ? ';' : ':'}${process.env.PATH ?? ''}`,
}

const argv = process.argv.slice(2)
const skipBuild = argv.includes('--no-build')
const forceBuild = argv.includes('--force')
const releaseMode = argv.includes('--release')

if (releaseMode) {
  const r = spawnSync('node', [join(root, 'scripts', 'run-app.mjs')], { cwd: root, stdio: 'inherit' })
  process.exit(r.status ?? 1)
}

/* ---------------- 工具 ---------------- */

const sleepSync = (ms) => Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, ms)

const SKIP_DIRS = new Set(['node_modules', 'target', 'out', 'release', 'releases', '.git', '.cache', '.workbuddy', 'dist'])

/** 递归找最新文件，返回 {t, file} */
function newest(dir, acc = { t: 0, file: null }) {
  let entries = []
  try {
    entries = readdirSync(dir, { withFileTypes: true })
  } catch {
    return acc
  }
  for (const e of entries) {
    if (SKIP_DIRS.has(e.name)) continue
    const full = join(dir, e.name)
    if (e.isDirectory()) newest(full, acc)
    else {
      try {
        const m = statSync(full).mtimeMs
        if (m > acc.t) {
          acc.t = m
          acc.file = full
        }
      } catch {
        /* 读不到就算了 */
      }
    }
  }
  return acc
}

function stampOf(paths) {
  const acc = { t: 0, file: null }
  for (const p of paths) {
    const full = join(root, p)
    if (!existsSync(full)) continue
    const st = statSync(full)
    if (st.isDirectory()) newest(full, acc)
    else if (st.mtimeMs > acc.t) {
      acc.t = st.mtimeMs
      acc.file = full
    }
  }
  return acc
}

const FRONT_WATCH = [join('src', 'renderer'), join('src', 'shared'), 'vite.tauri.config.ts', 'package.json', 'tsconfig.web.json']
const RUST_WATCH = [
  join('src-tauri', 'src'),
  join('src-tauri', 'capabilities'),
  join('src-tauri', 'build.rs'),
  join('src-tauri', 'Cargo.toml'),
  join('src-tauri', 'Cargo.lock'),
  join('src-tauri', 'tauri.conf.json'),
]

/** 上次前端构建完成时间：优先 stamp，没有就退回 index.html 的 mtime */
function lastFrontBuild() {
  try {
    const s = Number(readFileSync(stampFile, 'utf8').trim())
    if (s > 0) return s
  } catch {
    /* 走下面的兜底 */
  }
  try {
    return statSync(frontIndex).mtimeMs
  } catch {
    return 0
  }
}

const front = stampOf(FRONT_WATCH)
const rust = stampOf(RUST_WATCH)
const lastFront = lastFrontBuild()
const exeMtime = existsSync(devExe) ? statSync(devExe).mtimeMs : 0
const frontStale = forceBuild || lastFront === 0 || front.t > lastFront
// 前端是嵌进 exe 的：前端构建比 exe 新也得重编，否则窗口里还是旧界面（只重打前端不重编会踩这个坑）
const rustStale = forceBuild || !exeMtime || rust.t > exeMtime || lastFront > exeMtime

const label = (p) => (p ? relative(root, p).replace(/\\/g, '/') : '?')

/* ---------------- 1. 编译 ---------------- */

const t0 = Date.now()
let built = false

if (!skipBuild) {
  if (frontStale) {
    console.log(`› 前端有改动（${label(front.file)}），重打前端…`)
    const r1 = spawnSync('npx', ['vite', 'build', '--config', 'vite.tauri.config.ts'], { cwd: root, stdio: 'inherit', shell: true, env })
    if (r1.status !== 0) {
      console.error('\n✗ 前端构建失败，没启动。')
      process.exit(r1.status ?? 1)
    }
    mkdirSync(dirname(stampFile), { recursive: true })
    writeFileSync(stampFile, String(Date.now()))
    built = true
  }
  if (rustStale || built) {
    console.log('› 增量编译（debug 版，不跑 LTO，通常几十秒）…')
    const r2 = spawnSync('cargo', ['build', '--features', 'tauri/custom-protocol'], { cwd: srcTauri, stdio: 'inherit', shell: true, env })
    if (r2.status !== 0) {
      console.error('\n✗ 编译失败，没启动。上面那条报错就是原因。')
      process.exit(r2.status ?? 1)
    }
    built = true
  }
} else if (frontStale) {
  console.log('⚠ 前端有改动，但这次带了 --no-build，窗口里会是旧界面。')
}

if (!existsSync(devExe)) {
  console.error(`✗ 找不到 ${devExe}`)
  process.exit(1)
}

if (!built) console.log('› 源码没动过，直接开。')

/* ---------------- 2. 干掉旧实例 ----------------
 * 关窗只是隐藏到托盘，进程还在；不杀的话新进程会被单实例插件挡回去，
 * 表面上「启动了」，实际看到的还是旧页面。 */

const running = () => {
  const r = spawnSync('tasklist', ['/FI', 'IMAGENAME eq gancigong.exe'], { encoding: 'utf8', windowsHide: true })
  return (r.stdout ?? '').includes('gancigong.exe')
}

if (running()) {
  console.log('› 关掉后台还在跑的旧窗口（关窗只是缩到托盘，得强杀才会真的退）…')
  spawnSync('taskkill', ['/IM', 'gancigong.exe', '/F'], { windowsHide: true })
  for (let i = 0; i < 40 && running(); i++) sleepSync(100)
  if (running()) {
    console.error('✗ 旧进程没关掉，先手动从托盘退出再试。')
    process.exit(1)
  }
}

/* ---------------- 3. 开窗口 ---------------- */

const child = spawn(devExe, [], { cwd: root, detached: true, stdio: 'ignore' })
child.unref()
console.log(`✓ 窗口已打开（pid ${child.pid}），耗时 ${((Date.now() - t0) / 1000).toFixed(1)}s`)
