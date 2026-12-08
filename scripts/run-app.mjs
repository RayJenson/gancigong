#!/usr/bin/env node
/**
 * 一条命令搞定点：编正式包 → 拉起窗口。
 *
 *   npm run app                  构建 + 启动
 *   npm run app -- --no-build    只启动，不编译
 *   node scripts/run-app.mjs --if-stale   源码比 exe 新才编译，否则直接开（桌面快捷方式用这个）
 *
 * 和 `tauri dev` 的区别：这里跑的是内置前端的正式包，关掉终端也不会退出；
 * 想让改动即时生效、边改边看，用 `npm run dev`（tauri dev + 热更新）。
 */
import { spawn, spawnSync } from 'node:child_process'
import { existsSync, readdirSync, statSync } from 'node:fs'
import { homedir } from 'node:os'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..')
const exe = join(root, 'src-tauri', 'target', 'release', 'gancigong.exe')
const cargoBin = join(homedir(), '.cargo', 'bin')
// 有些终端里没刷到 .cargo\bin，这里手动垫一下，省得报 "cargo not found"
const env = {
  ...process.env,
  PATH: `${cargoBin}${process.platform === 'win32' ? ';' : ':'}${process.env.PATH ?? ''}`,
}

const argv = process.argv.slice(2)
const skipBuild = argv.includes('--no-build')
const ifStale = argv.includes('--if-stale')

const SKIP_DIRS = new Set(['node_modules', 'target', 'out', 'release', 'releases', '.git', '.cache', '.workbuddy', 'dist'])
const WATCH_DIRS = ['src', join('src-tauri', 'src')]
const WATCH_FILES = [
  'package.json',
  'vite.tauri.config.ts',
  'tsconfig.web.json',
  join('src-tauri', 'Cargo.toml'),
  join('src-tauri', 'tauri.conf.json'),
]

function latestMtime(dir, acc = { t: 0 }) {
  let entries = []
  try {
    entries = readdirSync(dir, { withFileTypes: true })
  } catch {
    return acc
  }
  for (const e of entries) {
    if (SKIP_DIRS.has(e.name)) continue
    const full = join(dir, e.name)
    if (e.isDirectory()) {
      latestMtime(full, acc)
    } else {
      try {
        const m = statSync(full).mtimeMs
        if (m > acc.t) acc.t = m
      } catch {
        /* 读不到就算了 */
      }
    }
  }
  return acc
}

/** 源码是否比上次构建的 exe 新 */
function isStale() {
  if (!existsSync(exe)) return true
  const built = statSync(exe).mtimeMs
  let newest = 0
  for (const d of WATCH_DIRS) newest = Math.max(newest, latestMtime(join(root, d)).t)
  for (const f of WATCH_FILES) {
    const p = join(root, f)
    if (existsSync(p)) newest = Math.max(newest, statSync(p).mtimeMs)
  }
  return newest > built
}

const needBuild = skipBuild ? false : ifStale ? isStale() : true

if (needBuild) {
  console.log('› 源码有更新，开始编译（改了 Rust 会慢一些）…')
  const build = spawnSync('npx', ['tauri', 'build', '--no-bundle'], {
    cwd: root,
    stdio: 'inherit',
    shell: true,
    env,
  })
  if (build.status !== 0) {
    console.error('\n✗ 构建失败，没启动。上面那条报错就是原因。')
    process.exit(build.status ?? 1)
  }
} else if (ifStale) {
  console.log('› 已是最新构建，直接打开。')
}

if (!existsSync(exe)) {
  console.error(`✗ 找不到可执行文件：${exe}\n  先不带 --no-build 跑一次。`)
  process.exit(1)
}

const child = spawn(exe, [], { cwd: root, detached: true, stdio: 'ignore' })
child.unref()
console.log(`✓ 已启动（pid ${child.pid}）`)
