import type { ListInfo } from '@shared/types'

export interface FinishEstimate {
  /** 还剩多少个没学过的新词 */
  left: number
  /** 按这个速度要学几天；0 = 不用学了 */
  days: number
  /** 预计学完的日期；学完或量不合法时为 null */
  date: Date | null
  /** 给人看的一句话 */
  text: string
}

export function pad2(n: number): string {
  return String(n).padStart(2, '0')
}

/** 学完日期 = 剩余词数 ÷ 每日新词量，纯估算，不掺复习量 */
export function estimateFinish(total: number, learned: number, perDay: number): FinishEstimate {
  const left = Math.max(0, total - learned)
  if (left === 0) return { left, days: 0, date: null, text: '这本已经学完' }
  if (!perDay || perDay <= 0) return { left, days: 0, date: null, text: '还没设每日新词量' }
  const days = Math.ceil(left / perDay)
  const d = new Date()
  d.setDate(d.getDate() + days)
  return {
    left,
    days,
    date: d,
    text: `${d.getFullYear()}年${pad2(d.getMonth() + 1)}月${pad2(d.getDate())}日`,
  }
}

/** 某本词书「按当前设置」的预计学完文案 */
export function finishDateText(list: ListInfo, learned: number, perDay: number): string {
  return estimateFinish(list.wordCount, learned, perDay).text
}

export interface BookMeta {
  /** 学过（进过复习）的词数 */
  learned: number
  /** 待补充释义的词数 */
  missing: number
}

/**
 * 一本词书的进度：借 words_list 的 total 凑出来，
 * 不为一个数字动 Rust 侧接口。
 */
export async function fetchBookMeta(listId: number): Promise<BookMeta> {
  const [learned, missing] = await Promise.all([
    window.ganci.wordsList({ listId, scope: 'learned', limit: 1 }),
    window.ganci.wordsList({ listId, needMeaningOnly: true, limit: 1 }),
  ])
  return { learned: learned.total, missing: missing.total }
}
