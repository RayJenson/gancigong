/**
 * 数据目录里的相对路径 → 能直接塞进 img src 的地址。
 * 每次都走一次 IPC 太浪费，这里按相对路径缓存；封面文件名带时间戳，
 * 换封面就是换路径，缓存不会串味。
 */
const cache = new Map<string, string>()

export async function mediaUrl(rel: string | null | undefined): Promise<string> {
  if (!rel) return ''
  const hit = cache.get(rel)
  if (hit) return hit
  try {
    const url = await window.ganci.contextMediaUrl(rel)
    if (url) cache.set(rel, url)
    return url
  } catch {
    return ''
  }
}

/** 批量解析，返回 { 相对路径: url }，失败的条目直接不出现 */
export async function prefetchMedia(
  rels: Array<string | null | undefined>
): Promise<Record<string, string>> {
  const uniq = [...new Set(rels.filter((r): r is string => Boolean(r)))]
  const pairs = await Promise.all(uniq.map(async (rel) => [rel, await mediaUrl(rel)] as const))
  return Object.fromEntries(pairs.filter(([, url]) => Boolean(url)))
}

/** 没封面时按标题算个稳定的色相，做渐变占位图 */
export function hueOf(text: string): number {
  let h = 0
  for (const ch of text) h = (h * 31 + ch.codePointAt(0)!) % 360
  return h
}
