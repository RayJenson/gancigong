use crate::models::{DictHit, DictionaryStatus, FormItem, LookupHit};
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Deserialize, Clone, Debug)]
pub struct DictForm {
    #[serde(default)]
    pub form: String,
    #[serde(default)]
    pub label: String,
}

#[derive(Deserialize, Clone, Debug)]
struct RawEntry {
    #[serde(default)]
    w: String,
    #[serde(default)]
    p: String,
    #[serde(default)]
    m: String,
    #[serde(default)]
    f: Vec<DictForm>,
    #[serde(default)]
    t: Vec<String>,
}

pub struct Dictionary {
    entries: HashMap<String, RawEntry>,
    inflections: HashMap<String, String>,
    status: DictionaryStatus,
}

impl Dictionary {
    pub fn empty() -> Self {
        Self {
            entries: HashMap::new(),
            inflections: HashMap::new(),
            status: DictionaryStatus {
                loaded: false,
                count: 0,
                source: "未构建（运行 npm run dict:build）".into(),
                generated_at: String::new(),
                bytes: 0,
            },
        }
    }

    pub fn load(dirs: &[PathBuf]) -> Self {
        let Some(file) = find_file(dirs, "resources/dictionary/words.json") else {
            return Self::empty();
        };
        let bytes = std::fs::metadata(&file).map(|m| m.len() as i64).unwrap_or(0);
        let raw: Vec<RawEntry> = match std::fs::read(&file)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
        {
            Some(v) => v,
            None => return Self::empty(),
        };
        let mut entries = HashMap::with_capacity(raw.len());
        let mut inflections: HashMap<String, String> = HashMap::new();
        for e in raw {
            let term = e.w.to_lowercase();
            if term.is_empty() {
                continue;
            }
            for f in &e.f {
                let form = f.form.to_lowercase();
                if form != term && !entries.contains_key(&form) && !inflections.contains_key(&form) {
                    inflections.insert(form, term.clone());
                }
            }
            entries.entry(term).or_insert(e);
        }
        let meta = find_file(dirs, "resources/dictionary/meta.json")
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok());
        let count = meta
            .as_ref()
            .and_then(|m| m.get("count"))
            .and_then(|v| v.as_i64())
            .unwrap_or(entries.len() as i64);
        let status = DictionaryStatus {
            loaded: true,
            count,
            source: meta
                .as_ref()
                .and_then(|m| m.get("source"))
                .and_then(|v| v.as_str())
                .unwrap_or("ECDICT (MIT)")
                .to_string(),
            generated_at: meta
                .as_ref()
                .and_then(|m| m.get("generatedAt"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            bytes: meta
                .as_ref()
                .and_then(|m| m.get("bytes"))
                .and_then(|v| v.as_i64())
                .unwrap_or(bytes),
        };
        Self {
            entries,
            inflections,
            status,
        }
    }

    pub fn status(&self) -> DictionaryStatus {
        self.status.clone()
    }

    /// 本地词库候选词搜索：英文按精确 > 前缀 > 变形 > 包含；中文按释义包含。
    pub fn search(&self, query: &str, limit: usize) -> Vec<DictHit> {
        let q = query.trim().to_lowercase();
        if q.is_empty() || limit == 0 {
            return Vec::new();
        }

        // group 越小越靠前；中文命中按“释义里的位置 + 常见度（考试标签数）”综合排序
        struct Cand {
            group: u8,
            bucket: u8,
            tags: usize,
            pos: usize,
            mlen: usize,
            tlen: usize,
            term: String,
            hit: DictHit,
        }

        let mut cands: Vec<Cand> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();

        for (key, entry) in &self.entries {
            let key_str = key.as_str();
            let group = if key_str == q.as_str() {
                0
            } else if key_str.starts_with(q.as_str()) {
                1
            } else if key_str.contains(q.as_str()) {
                3
            } else {
                continue;
            };
            seen.insert(key.clone());
            cands.push(Cand {
                group,
                bucket: 0,
                tags: 0,
                pos: 0,
                mlen: 0,
                tlen: key.len(),
                term: key.clone(),
                hit: short_hit(entry, None),
            });
        }

        for (form, base) in &self.inflections {
            let form_str = form.as_str();
            let group = if form_str == q.as_str() {
                2
            } else if form_str.starts_with(q.as_str()) {
                2
            } else if form_str.contains(q.as_str()) {
                4
            } else {
                continue;
            };
            if !seen.insert(base.clone()) {
                continue;
            }
            if let Some(entry) = self.entries.get(base) {
                cands.push(Cand {
                    group,
                    bucket: 0,
                    tags: 0,
                    pos: 0,
                    mlen: 0,
                    tlen: base.len(),
                    term: base.clone(),
                    hit: short_hit(entry, Some(form.clone())),
                });
            }
        }

        // 中文搜释义：整条释义包含即命中
        if has_cjk(&q) {
            for (key, entry) in &self.entries {
                if entry.m.is_empty() {
                    continue;
                }
                let Some(byte_pos) = entry.m.find(&q) else {
                    continue;
                };
                if !seen.insert(key.clone()) {
                    continue;
                }
                let char_pos = entry.m[..byte_pos].chars().count();
                // 命中落在前几个义项里，相关度最高
                let bucket = if char_pos <= 10 {
                    0
                } else if char_pos <= 26 {
                    1
                } else {
                    2
                };
                cands.push(Cand {
                    group: 5,
                    bucket,
                    tags: entry.t.len(),
                    pos: char_pos,
                    mlen: entry.m.chars().count(),
                    tlen: key.len(),
                    term: key.clone(),
                    hit: short_hit(entry, None),
                });
            }
        }

        cands.sort_by(|a, b| {
            a.group
                .cmp(&b.group)
                .then(a.bucket.cmp(&b.bucket))
                // 常见词（考试标签多）优先
                .then(b.tags.cmp(&a.tags))
                .then(a.pos.cmp(&b.pos))
                .then(a.mlen.cmp(&b.mlen))
                .then(a.tlen.cmp(&b.tlen))
                .then(a.term.cmp(&b.term))
        });
        cands
            .into_iter()
            .take(limit)
            .map(|c| c.hit)
            .collect()
    }

    /// 取一条最短的中文简注（逐词注释用）。
    /// 只给「最常用的那个义项」，做不到按句选义——那是模型的活。
    pub fn gloss(&self, word: &str) -> Option<String> {
        let key = word.trim().to_lowercase();
        if key.is_empty() {
            return None;
        }
        let entry = match self.entries.get(&key) {
            Some(entry) => entry,
            None => {
                let base = self.inflections.get(&key)?;
                self.entries.get(base)?
            }
        };
        let gloss = first_sense(&entry.m);
        if gloss.is_empty() {
            None
        } else {
            Some(gloss)
        }
    }

    /// 只做「词形 → 原形」的映射，不组装释义。
    /// 语境高亮要对几千个 token 反复查，走这个别走 lookup。
    pub fn base_form(&self, word: &str) -> Option<&str> {
        self.inflections.get(word).map(|s| s.as_str())
    }

    pub fn lookup(&self, term: &str) -> Option<LookupHit> {
        let key = term.trim().to_lowercase();
        if key.is_empty() {
            return None;
        }
        if let Some(e) = self.entries.get(&key) {
            return Some(to_hit(e, None));
        }
        let base = self.inflections.get(&key)?;
        let e = self.entries.get(base)?;
        Some(to_hit(e, Some(base.clone())))
    }
}

/// 从一段词典释义里抠出「第一个义项」：
/// 去掉开头的词性标记（vt. / a. / n. …），按逗号分号顿号切，取第一段，再限长。
pub fn first_sense(meaning: &str) -> String {
    let line = meaning.lines().next().unwrap_or("").trim();
    let body = strip_pos(line);
    let first = body
        .split(|c| matches!(c, ',' | '，' | ';' | '；' | '、' | '/'))
        .map(str::trim)
        .find(|s| !s.is_empty())
        .unwrap_or("");
    truncate_chars(first, 12)
}

fn strip_pos(line: &str) -> &str {
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i].is_ascii_alphabetic() {
        i += 1;
    }
    if i > 0 && i < bytes.len() && bytes[i] == b'.' {
        let rest = line[i + 1..].trim_start();
        if !rest.is_empty() {
            return rest;
        }
    }
    line
}

fn truncate_chars(text: &str, limit: usize) -> String {
    let mut out = String::new();
    for (i, ch) in text.chars().enumerate() {
        if i >= limit {
            out.push('…');
            break;
        }
        out.push(ch);
    }
    out.trim().to_string()
}

/// 查询里是否含中文（含扩展 A 区），用来决定要不要走释义匹配
fn has_cjk(text: &str) -> bool {
    text.chars().any(|c| {
        let code = c as u32;
        (0x4E00..=0x9FFF).contains(&code) || (0x3400..=0x4DBF).contains(&code)
    })
}

fn short_hit(e: &RawEntry, matched_via: Option<String>) -> DictHit {
    DictHit {
        term: e.w.clone(),
        phonetic: e.p.clone(),
        meaning: e.m.clone(),
        matched_via,
    }
}

fn to_hit(e: &RawEntry, matched_via: Option<String>) -> LookupHit {
    LookupHit {
        term: e.w.clone(),
        phonetic: e.p.clone(),
        meaning: e.m.clone(),
        tags: e.t.clone(),
        forms: e
            .f
            .iter()
            .map(|f| FormItem {
                form: f.form.clone(),
                label: f.label.clone(),
            })
            .collect(),
        matched_via,
    }
}

pub fn find_file(dirs: &[PathBuf], rel: &str) -> Option<PathBuf> {
    dirs.iter()
        .map(|d| d.join(rel))
        .find(|p| Path::new(p).exists())
}

#[cfg(test)]
mod tests {
    use super::first_sense;

    #[test]
    fn first_sense_takes_one_item_and_drops_pos() {
        assert_eq!(first_sense("vt. 放弃, 抛弃, 遗弃"), "放弃");
        assert_eq!(first_sense("a. 不可避免的, 必然的"), "不可避免的");
        assert_eq!(first_sense("n. 细看, 仔细检查, 监视"), "细看");
        assert_eq!(first_sense("prep. 的, 属于"), "的");
        assert_eq!(first_sense(""), "");
        // 只有中文、没有词性前缀也要能用
        assert_eq!(first_sense("韧性；恢复力"), "韧性");
    }

    #[test]
    fn first_sense_caps_length() {
        let out = first_sense("n. 一二三四五六七八九十十一十二十三");
        assert!(out.chars().count() <= 13, "简注太长：{out}");
        assert!(out.ends_with('…'), "截断要带省略号：{out}");
    }
}
