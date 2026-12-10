#!/usr/bin/env node
/**
 * 从 KyleBing/english-vocabulary 的 full JSONL 构建赶词工内置词书。
 *
 * 源文件放在 .cache/wordbooks/full-<key>.jsonl（下载的 raw 文件），
 * 六本：junior / senior / cet4 / cet6 / ky / toefl，取自 full_line_jsonl/full/正序。
 *
 * 产出：
 *   resources/wordbooks/<key>.json.gz  每本书一份紧凑 JSON（gzip）
 *   resources/wordbooks/manifest.json  书目元信息 + 构建时间 + 来源
 *
 * 清洗规则：
 *   1. 一个词在多个分册里重复出现 → 合并所有字段并去重，信息取并集
 *   2. headWord 做 NFKD 归一化（resumé → resume、façade → facade），
 *      保证符合 app 的 ASCII 词条校验
 *   3. 按字母正序输出（这就是用户要的「正序」）
 *   4. 每条保留：音标、词性释义、例句、真题例句、真题选择题、
 *      同近义词、反义词、同根词、短语、记忆法
 */
import { gzipSync } from 'node:zlib'
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..')
const CACHE = join(ROOT, '.cache', 'wordbooks')
const OUT = join(ROOT, 'resources', 'wordbooks')

const BOOKS = [
  { key: 'junior', name: '初中词汇', remark: 'KyleBing/english-vocabulary · 初中（BSD-3-Clause）', tag: '初中' },
  { key: 'senior', name: '高中词汇', remark: 'KyleBing/english-vocabulary · 高中（BSD-3-Clause）', tag: '高中' },
  { key: 'cet4', name: '英语四级', remark: 'KyleBing/english-vocabulary · CET4（BSD-3-Clause）', tag: '四级' },
  { key: 'cet6', name: '英语六级', remark: 'KyleBing/english-vocabulary · CET6（BSD-3-Clause）', tag: '六级' },
  { key: 'ky', name: '考研英语', remark: 'KyleBing/english-vocabulary · 考研（BSD-3-Clause）', tag: '考研' },
  { key: 'toefl', name: '托福词汇', remark: 'KyleBing/english-vocabulary · TOEFL（BSD-3-Clause）', tag: '托福' },
]

/** NFKD 去掉组合音标符号，再统一成小写；项目只吃 ASCII 词 */
function normalizeTerm(raw) {
  return String(raw ?? '')
    .normalize('NFKD')
    .replace(/[\u0300-\u036f]/g, '')
    .trim()
    .toLowerCase()
}

function isEnglishShape(term) {
  if (!term || term.length > 48) return false
  if (!/^[a-z]/.test(term)) return false
  return /^[a-z'.\- ]+$/.test(term)
}

function uniqueBy(list, keyFn) {
  const seen = new Set()
  const out = []
  for (const item of list) {
    const key = keyFn(item)
    if (seen.has(key)) continue
    seen.add(key)
    out.push(item)
  }
  return out
}

function extract(o) {
  const c = o?.content?.word?.content ?? {}
  const trans = (c.trans ?? []).map((t) => ({
    pos: String(t.pos ?? '').trim(),
    cn: String(t.tranCn ?? '').trim(),
    other: String(t.tranOther ?? '').trim(),
  })).filter((t) => t.cn || t.other)

  const sentences = ((c.sentence ?? {}).sentences ?? []).map((s) => ({
    en: String(s.sContent ?? '').trim(),
    cn: String(s.sCn ?? '').trim(),
  })).filter((s) => s.en)

  const examSentences = ((c.realExamSentence ?? {}).sentences ?? []).map((s) => ({
    en: String(s.sContent ?? '').trim(),
    paper: String(s.sourceInfo?.paper ?? '').trim(),
    level: String(s.sourceInfo?.level ?? '').trim(),
    year: String(s.sourceInfo?.year ?? '').trim(),
    type: String(s.sourceInfo?.type ?? '').trim(),
  })).filter((s) => s.en)

  const quizzes = (c.exam ?? []).map((q) => ({
    question: String(q.question ?? '').trim(),
    choices: (q.choices ?? []).map((x) => String(x.choice ?? '').trim()).filter(Boolean),
    answerIndex: Number(q.answer?.rightIndex ?? 0),
    explain: String(q.answer?.explain ?? '').trim(),
    examType: Number(q.examType ?? 0),
  })).filter((q) => q.question && q.choices.length)

  const synonyms = ((c.syno ?? {}).synos ?? []).map((s) => ({
    pos: String(s.pos ?? '').trim(),
    tran: String(s.tran ?? '').trim(),
    words: (s.hwds ?? []).map((h) => String(h.w ?? '').trim()).filter(Boolean),
  })).filter((s) => s.words.length)

  const antonyms = ((c.antos ?? {}).anto ?? []).map((a) => String(a.hwd ?? '').trim()).filter(Boolean)

  const relWords = ((c.relWord ?? {}).rels ?? []).map((r) => ({
    pos: String(r.pos ?? '').trim(),
    words: (r.words ?? []).map((w) => ({
      hwd: String(w.hwd ?? '').trim(),
      tran: String(w.tran ?? '').trim(),
    })).filter((w) => w.hwd),
  })).filter((r) => r.words.length)

  const phrases = ((c.phrase ?? {}).phrases ?? []).map((p) => ({
    en: String(p.pContent ?? '').trim(),
    cn: String(p.pCn ?? '').trim(),
  })).filter((p) => p.en)

  const memory = String(c.remMethod?.val ?? '').trim()

  return {
    term: '',
    phonetic: String(c.usphone ?? c.ukphone ?? c.phone ?? '').trim(),
    ukPhone: String(c.ukphone ?? '').trim(),
    usPhone: String(c.usphone ?? '').trim(),
    meaning: trans.map((t) => `${t.pos ? t.pos + '. ' : ''}${t.cn || t.other}`).join('；'),
    example: sentences[0]?.en ?? '',
    star: Number(c.star ?? 0),
    sentences,
    examSentences,
    quizzes,
    synonyms,
    antonyms,
    relWords,
    phrases,
    memory,
    sourceWordId: String(o?.content?.word?.wordId ?? o?.bookId ?? ''),
    bookId: String(o?.bookId ?? ''),
  }
}

/** 同一个词的多个分册版本 → 字段并集合并 */
function merge(dst, src) {
  dst.phonetic ||= src.phonetic
  dst.ukPhone ||= src.ukPhone
  dst.usPhone ||= src.usPhone
  dst.meaning ||= src.meaning
  dst.example ||= src.example
  dst.star = Math.max(dst.star, src.star)
  dst.sentences = uniqueBy([...dst.sentences, ...src.sentences], (x) => x.en)
  dst.examSentences = uniqueBy([...dst.examSentences, ...src.examSentences], (x) => x.en + x.year + x.paper)
  dst.quizzes = uniqueBy([...dst.quizzes, ...src.quizzes], (x) => x.question)
  dst.synonyms = uniqueBy([...dst.synonyms, ...src.synonyms], (x) => x.pos + x.tran)
  dst.antonyms = uniqueBy([...dst.antonyms, ...src.antonyms], (x) => x)
  dst.relWords = uniqueBy([...dst.relWords, ...src.relWords], (x) => x.pos)
  dst.phrases = uniqueBy([...dst.phrases, ...src.phrases], (x) => x.en)
  dst.memory ||= src.memory
  return dst
}

function buildBook(book) {
  const file = join(CACHE, `full-${book.key}.jsonl`)
  if (!existsSync(file)) throw new Error(`缺少源文件 ${file}（请先下载 full JSONL）`)
  const rawLines = readFileSync(file, 'utf8').split('\n').filter((l) => l.trim())
  const merged = new Map()
  let badShape = 0
  let normalized = 0

  for (const line of rawLines) {
    let o
    try {
      o = JSON.parse(line)
    } catch {
      continue
    }
    const head = String(o.headWord ?? '').trim()
    const term = normalizeTerm(head)
    if (!isEnglishShape(term)) {
      badShape++
      continue
    }
    if (term !== head.toLowerCase()) normalized++
    const entry = extract(o)
    entry.term = term
    if (merged.has(term)) merge(merged.get(term), entry)
    else merged.set(term, entry)
  }

  const words = [...merged.values()].sort((a, b) => a.term.localeCompare(b.term))
  return {
    words,
    report: {
      key: book.key,
      name: book.name,
      rawLines: rawLines.length,
      uniqueWords: words.length,
      skippedBadShape: badShape,
      normalizedTerms: normalized,
      noPhonetic: words.filter((w) => !w.phonetic).length,
      withExamples: words.filter((w) => w.sentences.length).length,
      withExamSentences: words.filter((w) => w.examSentences.length).length,
      withQuizzes: words.filter((w) => w.quizzes.length).length,
      withSynonyms: words.filter((w) => w.synonyms.length).length,
      withRelWords: words.filter((w) => w.relWords.length).length,
      withPhrases: words.filter((w) => w.phrases.length).length,
      withMemory: words.filter((w) => w.memory).length,
    },
  }
}

function main() {
  mkdirSync(OUT, { recursive: true })
  const manifest = {
    version: 1,
    source: 'KyleBing/english-vocabulary (BSD-3-Clause)',
    generatedAt: new Date().toISOString(),
    note: 'full 档 JSONL 正序目录；分册合并去重后按字母正序',
    books: [],
  }
  let total = 0
  for (const book of BOOKS) {
    const { words, report } = buildBook(book)
    const json = JSON.stringify(words)
    const gz = gzipSync(json, { level: 9 })
    writeFileSync(join(OUT, `${book.key}.json.gz`), gz)
    total += words.length
    manifest.books.push({ ...book, count: words.length, bytes: gz.length, report })
    console.log(
      `${book.key.padEnd(7)} ${String(words.length).padStart(5)} 词  ` +
      `${(json.length / 1048576).toFixed(1)}MB → ${(gz.length / 1048576).toFixed(1)}MB  ` +
      `真题句 ${report.withExamSentences} / 考题 ${report.withQuizzes} / 同义 ${report.withSynonyms}`
    )
  }
  writeFileSync(join(OUT, 'manifest.json'), JSON.stringify(manifest, null, 2))
  console.log(`\n合计 ${total} 词，输出目录 ${OUT}`)
}

main()
