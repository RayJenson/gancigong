// 换词重拍：把词卡塞进 URL，页面每次全新加载，避免 Vue 复用组件导致状态串味。
import puppeteer from 'puppeteer-core'
import { mkdirSync } from 'node:fs'
import { dirname, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const here = dirname(fileURLToPath(import.meta.url))
const OUT = resolve(here, 'public/shots')
mkdirSync(OUT, { recursive: true })
const sleep = (ms) => new Promise((r) => setTimeout(r, ms))

const WORDS = [
  ['deliberate', '/dɪˈlɪbərət/', 'adj. 故意的；深思熟虑的', 'It was a deliberate attempt to mislead.', ['deliberated', '过去式']],
  ['inevitable', '/ɪnˈevɪtəbl/', 'adj. 不可避免的', 'Delay was inevitable after the storm.', ['inevitably', '副词']],
  ['compelling', '/kəmˈpelɪŋ/', 'adj. 令人信服的；引人入胜的', 'She made a compelling argument.', ['compel', '动词原形']],
  ['scrutiny', '/ˈskruːtəni/', 'n. 仔细审查', 'The policy came under public scrutiny.', ['scrutinize', '动词']],
  ['reluctant', '/rɪˈlʌktənt/', 'adj. 不情愿的；勉强的', 'He was reluctant to admit the mistake.', ['reluctance', '名词']],
  ['vulnerable', '/ˈvʌlnərəbl/', 'adj. 易受伤害的；脆弱的', 'Old systems are vulnerable to attack.', ['vulnerability', '名词']],
  ['accumulate', '/əˈkjuːmjəleɪt/', 'v. 积累；积聚', 'Dust had accumulated on the shelf.', ['accumulation', '名词']],
  ['profound', '/prəˈfaʊnd/', 'adj. 深刻的；深远的', 'The change had a profound effect.', ['profoundly', '副词']],
  ['subtle', '/ˈsʌtl/', 'adj. 微妙的；不易察觉的', 'There was a subtle shift in tone.', ['subtly', '副词']],
  ['thrive', '/θraɪv/', 'v. 茁壮成长；兴盛', 'Small firms thrive in this market.', ['thrived', '过去式']],
  ['immense', '/ɪˈmens/', 'adj. 巨大的；极大的', 'The project took an immense effort.', ['immensity', '名词']],
  ['endure', '/ɪnˈdjʊə/', 'v. 忍受；持续', 'The custom has endured for centuries.', ['endurance', '名词']],
]
const DECOYS = ['adj. 不可避免的', 'n. 仔细审查', 'v. 放弃；抛弃', 'adj. 巨大的；极大的', 'n. 偏见；成见', 'v. 使合格；使胜任']

const browser = await puppeteer.launch({
  executablePath: 'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe',
  headless: true,
  args: ['--font-render-hinting=none', '--hide-scrollbars'],
})
const page = await browser.newPage()
await page.setViewport({ width: 1920, height: 1080, deviceScaleFactor: 2 })

// 在 mock 挂载 window.ganci 的那一刻接管 reviewPlan，词卡从 hash 里读
await page.evaluateOnNewDocument(() => {
  let real
  Object.defineProperty(window, 'ganci', {
    configurable: true,
    get: () => real,
    set: (v) => {
      const orig = v.reviewPlan.bind(v)
      v.reviewPlan = async () => {
        const q = location.hash.split('?')[1] || ''
        const raw = new URLSearchParams(q).get('cards')
        if (!raw) return orig()
        return {
          roundId: 1,
          mode: 'fullscreen',
          lockLevel: 'app',
          ttsEnabled: false,
          delayQuotaLeft: 2,
          cards: JSON.parse(raw),
        }
      }
      real = v
    },
  })
})

for (let i = 0; i < WORDS.length; i++) {
  const [term, phonetic, meaning, example, form] = WORDS[i]
  const card = {
    wordId: 100 + i,
    term,
    phonetic,
    meaning,
    example,
    forms: [{ form: form[0], label: form[1] }],
    mode: 'choice',
    options: [meaning, ...DECOYS.filter((d) => d !== meaning).slice(0, 3)],
  }
  const tag = String(i + 1).padStart(2, '0')
  const url = `http://localhost:5273/?n=${i}#/review?mode=fullscreen&lock=app&cards=${encodeURIComponent(JSON.stringify([card]))}`
  await page.goto(url, { waitUntil: 'networkidle2' })
  await page.evaluate(() => document.fonts.ready)
  await sleep(1200)
  await page.screenshot({ path: resolve(OUT, `word-${tag}.png`) })

  const box = await page.evaluate(() => {
    const el = document.querySelectorAll('.option-btn')[2]
    if (!el) return null
    const r = el.getBoundingClientRect()
    return { x: r.x + r.width / 2, y: r.y + r.height / 2 }
  })
  if (box && i % 3 === 1) {
    await page.mouse.click(box.x, box.y)
    await sleep(420)
    await page.screenshot({ path: resolve(OUT, `word-${tag}-wrong.png`) })
  }
  console.log('✓', term, box ? 'ok' : '(no options)')
}

await browser.close()
console.log('done')
