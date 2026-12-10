//! 语境学习：把用户自己的字幕解析出来，只高亮「自己词库里有的词」。
//!
//! 这里只管三件事：
//! 1. 字幕解析（SRT / WebVTT / 纯文本），并按句末标点做二次切句；
//! 2. 分词 + 词形还原后与词库求交集，输出可直接渲染的高亮片段；
//! 3. 材料与标记的增删查改，外加一个给 m3u8 / 本地视频用的取流代理。

use base64::Engine as _;
use crate::dictionary::Dictionary;
use crate::models::CsvPick;
use crate::state::{lock, AppState};
use rusqlite::{params_from_iter, Connection};
use serde::Serialize;
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;
use tauri::http::{header, Method, Request, Response, StatusCode};
use tauri::{AppHandle, State, UriSchemeResponder};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

/// 已掌握门槛：间隔 ≥ 7 天
const MASTERED_FROM_MINUTES: i64 = 10_080;

/* ------------------------------------------------------------------ *
 * 对外数据结构（字段名 camelCase，和前端 types.ts 一一对应）
 * ------------------------------------------------------------------ */

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ContextMaterial {
    pub id: i64,
    pub title: String,
    /// 'local' | 'url' | 'none'（只有字幕，没有视频）
    pub source_type: String,
    pub source: String,
    pub subtitle_path: Option<String>,
    pub created_at: i64,
    pub last_opened_at: Option<i64>,
    /// 字幕延迟（毫秒）：正数 = 字幕整体延后显示，用来对齐「字幕比画面快」的源
    pub subtitle_delay_ms: i64,
    /// 所属组；老数据可能为空
    pub group_id: Option<i64>,
    /// 单集封面（数据目录下的相对路径）
    pub cover: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ContextGroup {
    pub id: i64,
    pub title: String,
    pub description: String,
    pub cover: Option<String>,
    pub created_at: i64,
    pub last_opened_at: Option<i64>,
    /// 上次播到哪一集
    pub last_material_id: Option<i64>,
    pub episode_count: i64,
    /// 没设组封面时，拿第一集的封面兜底
    pub fallback_cover: Option<String>,
    /// 上次播到第几集（1 开始）；0 = 还没播过
    pub last_episode_no: i64,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct SubtitleLine {
    pub index: i64,
    pub start_ms: i64,
    pub end_ms: i64,
    pub text: String,
    /// 这一行切出来的词，逐个带中文简注；前端按「英文在上、中文在下」排版
    pub tokens: Vec<TokenSpan>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct TokenSpan {
    /// 在 text 中的 UTF-16 起止位置，前端可以直接 slice
    pub start: usize,
    pub end: usize,
    /// 字幕里出现的原始词形
    pub surface: String,
    /// 中文简注（只会给最常用的那一个义项）；查不到就是空串
    pub gloss: String,
    /// 命中词库时的标准词形；没命中为 null
    pub term: Option<String>,
    /// new | due | learning | mastered；没命中为 null
    pub status: Option<String>,
    pub word_id: Option<i64>,
    /// 这个词在音轨里从哪一刻开始念（绝对毫秒）。字幕没带逐词时间轴时为 None
    pub start_ms: Option<i64>,
    /// 这个词念到哪一刻（下一词开始 / 本行结束）。没有逐词时间轴时为 None
    pub end_ms: Option<i64>,
}

/// 一条 cue：文本 + 可选的逐词时间轴
#[derive(Debug)]
struct Cue {
    start: i64,
    end: i64,
    text: String,
    /// (utf16 起, utf16 止, 这个词开始念的绝对毫秒)，位置都相对 text
    words: Vec<WordTime>,
}

/// cue 里的一个词：区间 + 起始毫秒
#[derive(Debug)]
struct WordTime {
    start: usize,
    end: usize,
    start_ms: i64,
}

/// 本材料里命中过的词，点词弹卡时直接用，不用再多跑一次 IPC
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ContextWord {
    pub word_id: i64,
    pub term: String,
    pub phonetic: String,
    pub meaning: String,
    pub status: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ParsedSubtitle {
    pub lines: Vec<SubtitleLine>,
    /// 命中的不同单词数
    pub matched_count: i64,
    /// 高亮片段的出现次数（同一个词出现多次算多次）
    pub occurrences: i64,
    /// 字幕总词数，用来算「这篇里有多少是你的词」
    pub total_words: i64,
    pub duration_ms: i64,
    pub words: Vec<ContextWord>,
}

#[derive(Clone, Debug)]
struct WordInfo {
    word_id: i64,
    term: String,
    phonetic: String,
    meaning: String,
    status: String,
}

/* ------------------------------------------------------------------ *
 * 字幕解析
 * ------------------------------------------------------------------ */

/// 把一份字幕文本切成若干条带时间轴的 cue
fn parse_cues(text: &str) -> Vec<Cue> {
    if !text.contains("-->") {
        return parse_plain(text);
    }
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    // YouTube 自动字幕的 VTT 是「滚动窗口」：每一块里排在前面的是上一句（早就播过了），
    // 只有最后一行是这一块新出的，而且只有最后一行带 <ts><c> 逐词时间轴。
    // 整块都收进来会让每句话重复两遍，所以这种格式只取最后一行。
    let rolling = has_word_timing_tags(&normalized);
    let lines: Vec<&str> = normalized.lines().collect();
    let mut cues: Vec<Cue> = Vec::new();
    let mut i = 0usize;
    while i < lines.len() {
        let line = lines[i];
        if !line.contains("-->") {
            i += 1;
            continue;
        }
        let Some((start, end)) = parse_timeline(line) else {
            i += 1;
            continue;
        };
        i += 1;
        let mut raw: Vec<&str> = Vec::new();
        while i < lines.len() {
            let cur = lines[i];
            // 真正的空行才是这一块的结束
            if cur.is_empty() {
                i += 1;
                break;
            }
            if cur.contains("-->") {
                break;
            }
            // 下一个 cue 的序号行：本行全是数字，下一行是时间轴
            let numeric = !cur.trim().is_empty() && cur.trim().chars().all(|c| c.is_ascii_digit());
            let next_is_timeline = lines
                .get(i + 1)
                .map(|n| n.contains("-->"))
                .unwrap_or(false);
            if numeric && next_is_timeline {
                break;
            }
            // 「只有一个空格」的行是 YouTube 的空字幕行：留着占位，别当成块结束。
            // 早先在这里 break，会把 `17.040-->21.429`（先空一行、下一行才是台词）整条丢掉。
            raw.push(cur);
            i += 1;
        }
        if end <= start {
            continue;
        }

        // 滚动式只认最后一行有内容的；它后面若还挂着空行，说明这块没出新台词，
        // 拿到的其实只是上一句的回显。
        let (chosen, carry): (Vec<&str>, bool) = if rolling {
            match raw.iter().rposition(|l| !l.trim().is_empty()) {
                Some(k) => (vec![raw[k]], k + 1 < raw.len()),
                None => continue,
            }
        } else {
            (
                raw.iter().copied().filter(|l| !l.trim().is_empty()).collect(),
                false,
            )
        };

        let mut body = String::new();
        let mut words: Vec<WordTime> = Vec::new();
        for (n, raw_line) in chosen.iter().enumerate() {
            if n > 0 {
                body.push(' ');
            }
            let base = body.encode_utf16().count();
            let (piece, piece_words) = clean_cue_line_timed(raw_line);
            body.push_str(&piece);
            // 没有逐词轴的格式（普通 SRT / VTT）拿到的位置全是 None，别当成时间用
            if !rolling {
                continue;
            }
            for (s, e, ms) in piece_words {
                words.push(WordTime {
                    start: s + base,
                    end: e + base,
                    // 行首那个词没人给它打时间戳，就当它从这一块开头念起
                    start_ms: ms.unwrap_or(start),
                });
            }
        }

        // 去掉整行两端的空白；前面若有空白，逐词轴要跟着平移
        let lead: usize = body
            .chars()
            .take_while(|c| c.is_whitespace())
            .map(|c| c.len_utf16())
            .sum();
        let text = body.trim().to_string();
        if text.is_empty() {
            continue;
        }
        if lead > 0 {
            for w in words.iter_mut() {
                w.start = w.start.saturating_sub(lead);
                w.end = w.end.saturating_sub(lead);
            }
        }

        // 一句话说完，YouTube 会补一条 10 毫秒的「定格」块，内容和上一句一模一样；
        // 块尾挂空行的，也只是上一句的回显。这些都并进上一条并延长结束时间。
        // 有些导出工具还会把「时间轴 + 文本」整块抄两遍，同样吃掉。
        if let Some(last) = cues.last_mut() {
            let exact = last.start == start && last.end == end && last.text == text;
            let repeat = last.text == text && ((end - start) <= 60 || carry);
            if exact || repeat {
                last.end = last.end.max(end);
                continue;
            }
        }
        cues.push(Cue {
            start,
            end,
            text,
            words,
        });
    }
    cues
}

/// 有没有 `<00:01:10.960><c>` 这种逐词时间轴；只有这种格式才算滚动窗口
fn has_word_timing_tags(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i] != '<' {
            i += 1;
            continue;
        }
        let mut j = i + 1;
        let mut colon = false;
        while j < chars.len() && j - i < 24 {
            match chars[j] {
                '>' => break,
                ':' => colon = true,
                _ => {}
            }
            j += 1;
        }
        if colon && chars.get(j) == Some(&'>') {
            return true;
        }
        i = if j > i { j } else { i + 1 };
    }
    false
}

/// 没有时间轴的纯文本：按行切，每行给 4 秒的假时间轴
fn parse_plain(text: &str) -> Vec<Cue> {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    normalized
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .enumerate()
        .map(|(i, l)| {
            let start = i as i64 * 4_000;
            Cue {
                start,
                end: start + 4_000,
                text: l.to_string(),
                words: Vec::new(),
            }
        })
        .collect()
}

fn parse_timeline(line: &str) -> Option<(i64, i64)> {
    let mut it = line.split("-->");
    let left = it.next()?.trim();
    let right = it.next()?.trim();
    // VTT 可能带 cue 设置：00:00:04.500 align:start position:10%
    let right = right.split_whitespace().next().unwrap_or("");
    let start = parse_ts(left)?;
    let end = parse_ts(right)?;
    Some((start, end))
}

fn parse_ts(raw: &str) -> Option<i64> {
    let t = raw.trim().replace(',', ".");
    let parts: Vec<&str> = t.split(':').collect();
    let (h, m, s) = match parts.len() {
        3 => (parts[0], parts[1], parts[2]),
        2 => ("0", parts[0], parts[1]),
        _ => return None,
    };
    let h: i64 = h.trim().parse().ok()?;
    let m: i64 = m.trim().parse().ok()?;
    let sec: f64 = s.trim().parse().ok()?;
    if !sec.is_finite() || sec < 0.0 {
        return None;
    }
    Some(h * 3_600_000 + m * 60_000 + (sec * 1000.0).round() as i64)
}

/// 剥掉自动字幕里的非语音噪音：
/// - 行首的 `>>` / `>>>`：YouTube 用它标「换人说话」，不是台词
/// - `[Music]` / `[Applause]` / `[Laughter]` 这类方括号注释（整句只有它的 cue 会被上层直接丢掉）
/// - `♪` 音符
///
/// 必须在还原实体之后调用：VTT 里的 `>>` 写作 `&gt;&gt;`。
fn strip_noise(line: &str) -> String {
    let mut rest = line.trim_start();
    while rest.starts_with('>') {
        rest = rest.trim_start_matches('>').trim_start();
    }

    let mut out = String::with_capacity(rest.len());
    let mut chars = rest.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '[' => {
                let mut inner = String::new();
                let mut closed = false;
                while let Some(n) = chars.next() {
                    if n == ']' {
                        closed = true;
                        break;
                    }
                    if inner.len() >= 40 {
                        break;
                    }
                    inner.push(n);
                }
                if !closed {
                    // 不是注释，原样吐回去
                    out.push('[');
                    out.push_str(&inner);
                }
            }
            '♪' => {}
            c if c.is_whitespace() => {
                // 删掉注释后容易留下两个空格，压成一个
                if !out.is_empty() && !out.ends_with(' ') {
                    out.push(' ');
                }
            }
            _ => out.push(c),
        }
    }
    out.trim_end().to_string()
}

/// 去掉字幕里的样式标签（<i>、<font>、{\an8}）并还原常见实体。
/// 顺带把 VTT 的逐词时间轴 `<00:01:10.960><c> you</c>` 抽出来：
/// 时间戳属于它后面那个 <c> 包住的词，不带时间戳的词（每行第一个）从 cue 起点开始。
fn clean_cue_line_timed(line: &str) -> (String, Vec<(usize, usize, Option<i64>)>) {
    // 实体先还原再算偏移，否则 `&gt;` 变 `>` 会让后面所有位置错位
    let decoded = decode_entities(line);
    // 噪音要在算偏移之前剥掉，位置才对得上
    let cleaned = strip_noise(&decoded);
    let mut segs: Vec<(String, Option<i64>)> = Vec::new();
    let mut buf = String::new();
    let mut buf_ts: Option<i64> = None;
    let mut pending_ts: Option<i64> = None;
    let mut chars = cleaned.chars().peekable();

    fn flush(buf: &mut String, ts: &mut Option<i64>, segs: &mut Vec<(String, Option<i64>)>) {
        if !buf.is_empty() {
            segs.push((std::mem::take(buf), ts.take()));
        }
    }

    while let Some(c) = chars.next() {
        match c {
            '<' => {
                // 只有像标签的才吞掉，避免把 "a < b" 吃掉
                let mut inner = String::new();
                let mut closed = false;
                while let Some(n) = chars.next() {
                    if n == '>' {
                        closed = true;
                        break;
                    }
                    if inner.len() >= 32 {
                        break;
                    }
                    inner.push(n);
                }
                if !closed {
                    // 不是标签，原样吐回去
                    buf.push('<');
                    buf.push_str(&inner);
                    continue;
                }
                let tag = inner.trim().to_string();
                if let Some(ts) = parse_ts(&tag) {
                    // 时间戳作用于后面那个 <c>，先把手上这段收掉
                    flush(&mut buf, &mut buf_ts, &mut segs);
                    pending_ts = Some(ts);
                } else if tag == "/c" || tag == "/v" || tag == "/ruby" {
                    flush(&mut buf, &mut buf_ts, &mut segs);
                } else if tag == "c" || tag.starts_with("c.") {
                    flush(&mut buf, &mut buf_ts, &mut segs);
                    buf_ts = pending_ts.take();
                }
                // 其它标签（i / b / u / font / ruby / rt / v / lang）只是样式，文字留着
            }
            '{' => {
                // ASS 覆盖标签 {\an8} / {\i1}；没闭合就当成普通字符
                let mut skipped = String::new();
                let mut closed = false;
                for n in chars.by_ref() {
                    if n == '}' {
                        closed = true;
                        break;
                    }
                    skipped.push(n);
                }
                if !closed {
                    buf.push('{');
                    buf.push_str(&skipped);
                }
            }
            _ => {
                // 段首那个空格不算词的开始，遇到第一个非空白字符才认时间戳
                if buf.is_empty() && buf_ts.is_none() && !c.is_whitespace() {
                    buf_ts = pending_ts.take();
                }
                buf.push(c);
            }
        }
    }
    flush(&mut buf, &mut buf_ts, &mut segs);

    let mut text = String::new();
    let mut words: Vec<(usize, usize, Option<i64>)> = Vec::new();
    let mut pos: usize = 0;
    for (piece, ts) in segs {
        let base = pos;
        pos += piece.encode_utf16().count();
        text.push_str(&piece);
        let lead = piece.len() - piece.trim_start().len();
        let trail = piece.len() - piece.trim_end().len();
        if lead + trail >= piece.len() {
            continue;
        }
        let inner = &piece[lead..piece.len() - trail];
        let lead16 = piece[..lead].encode_utf16().count();
        let width16 = inner.encode_utf16().count();
        words.push((base + lead16, base + lead16 + width16, ts));
    }
    (text.trim_end().to_string(), words)
}

fn decode_entities(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ")
        .replace("&mdash;", "—")
        .replace("&ndash;", "–")
        .replace("&hellip;", "…")
        .replace("&amp;", "&")
}

fn is_sentence_end(c: char) -> bool {
    matches!(c, '.' | '!' | '?' | '。' | '！' | '？' | '…')
}

/// 字幕块经常一块塞两三句，断句体验很差。这里按句末标点再切一次，
/// 时间戳按字符比例线性插值。
/// 返回 (字节起, 字节止, utf16 起, utf16 止, 起毫秒, 止毫秒)：
/// 带着 utf16 区间是因为逐词时间轴按 utf16 记位，切完句要能重新对上。
fn split_sentences(text: &str, start: i64, end: i64) -> Vec<(usize, usize, usize, usize, i64, i64)> {
    let chars: Vec<char> = text.chars().collect();
    if chars.is_empty() {
        return Vec::new();
    }
    let mut byte_at: Vec<usize> = Vec::with_capacity(chars.len() + 1);
    let mut u16_at: Vec<usize> = Vec::with_capacity(chars.len() + 1);
    let mut b = 0usize;
    let mut u = 0usize;
    byte_at.push(0);
    u16_at.push(0);
    for c in &chars {
        b += c.len_utf8();
        u += c.len_utf16();
        byte_at.push(b);
        u16_at.push(u);
    }
    let total = u;
    let whole = (0usize, b, 0usize, u, start, end);
    if total == 0 || end <= start {
        return vec![whole];
    }

    let mut cuts: Vec<usize> = Vec::new();
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        if is_sentence_end(c) {
            let next = chars.get(i + 1).copied();
            let repeated = matches!(next, Some(n) if n == c);
            let boundary = match next {
                None => true,
                Some(n) => n.is_whitespace() || matches!(n, '"' | '\'' | '”' | '’' | ')' | ']'),
            };
            if !repeated && boundary {
                let mut j = i + 1;
                while let Some(&n) = chars.get(j) {
                    if matches!(n, '"' | '\'' | '”' | '’' | ')' | ']') {
                        j += 1;
                    } else {
                        break;
                    }
                }
                cuts.push(j);
                i = j;
                continue;
            }
        }
        i += 1;
    }
    if cuts.last().copied() != Some(chars.len()) {
        cuts.push(chars.len());
    }
    if cuts.len() <= 1 {
        return vec![whole];
    }

    let span = (end - start) as f64;
    let mut out = Vec::new();
    let mut from = 0usize;
    for cut in cuts {
        if cut <= from {
            continue;
        }
        let raw: String = chars[from..cut].iter().collect();
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            let lead = raw.len() - raw.trim_start().len();
            let trail = raw.len() - raw.trim_end().len();
            let u0 = u16_at[from] as f64 / total as f64;
            let u1 = u16_at[cut] as f64 / total as f64;
            let s = start + (span * u0).round() as i64;
            let e = start + (span * u1).round() as i64;
            let start16 = u16_at[from] + raw[..lead].encode_utf16().count();
            let end16 = start16 + trimmed.encode_utf16().count();
            out.push((
                byte_at[from] + lead,
                byte_at[cut] - trail,
                start16,
                end16,
                s,
                e.max(s + 1),
            ));
        }
        from = cut;
    }
    if out.is_empty() {
        vec![whole]
    } else {
        out
    }
}

/* ------------------------------------------------------------------ *
 * 分词 + 高亮匹配
 * ------------------------------------------------------------------ */

/// 扫出英文词：字母开头，允许词内撇号（don't / it's）；连字符当分隔符，
/// 这样 well-known 会拆成 well + known 分别匹配。
/// 返回 (utf16 起, utf16 止, 小写词形)
fn scan_tokens(text: &str) -> Vec<(usize, usize, String)> {
    let mut out = Vec::new();
    let mut pos: usize = 0;
    let mut start: Option<usize> = None;
    let mut buf = String::new();
    for ch in text.chars() {
        let width = ch.len_utf16();
        let letter = ch.is_ascii_alphabetic();
        let apostrophe = ch == '\'' || ch == '’';
        if letter {
            if start.is_none() {
                start = Some(pos);
            }
            buf.push(ch.to_ascii_lowercase());
        } else if apostrophe && !buf.is_empty() && !buf.ends_with('\'') && !buf.ends_with('’') {
            buf.push(ch);
        } else if let Some(s) = start.take() {
            push_token(&mut out, s, &buf);
            buf.clear();
        }
        pos += width;
    }
    if let Some(s) = start {
        push_token(&mut out, s, &buf);
    }
    out
}

fn push_token(out: &mut Vec<(usize, usize, String)>, start: usize, buf: &str) {
    let trimmed = buf.trim_end_matches(['\'', '’']);
    if trimmed.is_empty() {
        return;
    }
    let width: usize = trimmed.chars().map(|c| c.len_utf16()).sum();
    out.push((start, start + width, trimmed.to_string()));
}

fn resolve_word<'a>(
    vocab: &'a HashMap<String, WordInfo>,
    dict: &Dictionary,
    lower: &str,
) -> Option<&'a WordInfo> {
    if let Some(w) = vocab.get(lower) {
        return Some(w);
    }
    if let Some(base) = dict.base_form(lower) {
        if let Some(w) = vocab.get(base) {
            return Some(w);
        }
    }
    // children's / teachers' 这类所有格：先去掉撇号后半截再查
    if let Some(idx) = lower.find(|c| c == '\'' || c == '’') {
        let head = &lower[..idx];
        if !head.is_empty() {
            if let Some(w) = vocab.get(head) {
                return Some(w);
            }
            if let Some(base) = dict.base_form(head) {
                if let Some(w) = vocab.get(base) {
                    return Some(w);
                }
            }
        }
    }
    None
}

fn build_parsed(cues: Vec<Cue>, vocab: &HashMap<String, WordInfo>, dict: &Dictionary) -> ParsedSubtitle {
    let mut lines: Vec<SubtitleLine> = Vec::new();
    let mut matched_terms: HashMap<i64, ContextWord> = HashMap::new();
    let mut occurrences = 0i64;
    let mut total_words = 0i64;
    let mut duration = 0i64;

    for cue in cues {
        // 一个词念到下一个词开口为止；最后一个词一直亮到这行结束
        let word_ends: Vec<i64> = (0..cue.words.len())
            .map(|k| {
                let next = cue.words.get(k + 1).map(|n| n.start_ms).unwrap_or(cue.end);
                next.max(cue.words[k].start_ms + 1)
            })
            .collect();

        for (bs, be, u0, _u1, s, e) in split_sentences(&cue.text, cue.start, cue.end) {
            let index = lines.len() as i64;
            duration = duration.max(e);
            let sentence = &cue.text[bs..be];

            let tokens = scan_tokens(sentence);
            total_words += tokens.len() as i64;
            let mut spans: Vec<TokenSpan> = Vec::with_capacity(tokens.len());

            for (from, to, surface) in tokens {
                let matched = resolve_word(vocab, dict, &surface);
                if let Some(info) = matched {
                    occurrences += 1;
                    matched_terms.entry(info.word_id).or_insert_with(|| ContextWord {
                        word_id: info.word_id,
                        term: info.term.clone(),
                        phonetic: info.phonetic.clone(),
                        meaning: info.meaning.clone(),
                        status: info.status.clone(),
                    });
                }

                // 词库里的词优先用「你自己词书里的释义」，比通用词典更贴你正在背的那条
                let gloss = match matched {
                    Some(info) => {
                        let from_book = crate::dictionary::first_sense(&info.meaning);
                        if from_book.is_empty() {
                            dict.gloss(&surface).unwrap_or_default()
                        } else {
                            from_book
                        }
                    }
                    None => dict.gloss(&surface).unwrap_or_default(),
                };

                // 逐词时间轴按 utf16 位置对；连字符拆出来的半个词也算在同一个时间段里
                let (abs_from, abs_to) = (u0 + from, u0 + to);
                let timing = cue
                    .words
                    .iter()
                    .enumerate()
                    .find(|(_, w)| w.start < abs_to && w.end > abs_from)
                    .map(|(k, w)| (Some(w.start_ms), Some(word_ends[k])));

                spans.push(TokenSpan {
                    start: from,
                    end: to,
                    surface,
                    gloss,
                    term: matched.map(|info| info.term.clone()),
                    status: matched.map(|info| info.status.clone()),
                    word_id: matched.map(|info| info.word_id),
                    start_ms: timing.and_then(|t| t.0),
                    end_ms: timing.and_then(|t| t.1),
                });
            }

            lines.push(SubtitleLine {
                index,
                start_ms: s,
                end_ms: e,
                text: sentence.to_string(),
                tokens: spans,
            });
        }
    }

    let mut words: Vec<ContextWord> = matched_terms.into_values().collect();
    words.sort_by(|a, b| a.term.cmp(&b.term));

    ParsedSubtitle {
        matched_count: words.len() as i64,
        occurrences,
        total_words,
        duration_ms: duration,
        lines,
        words,
    }
}

fn load_vocab(
    conn: &Connection,
    scope: &str,
    active_list: Option<i64>,
    now: i64,
) -> Result<HashMap<String, WordInfo>, String> {
    let base = "select w.id, w.term, w.phonetic, w.meaning,
                       s.word_id is not null as has_state,
                       coalesce(s.interval_minutes, 0),
                       s.due_at
                from words w
                left join word_states s on s.word_id = w.id";
    let (sql, args): (String, Vec<rusqlite::types::Value>) = match scope {
        "due" => (
            format!("{base} where s.due_at is not null and s.due_at <= ?1"),
            vec![now.into()],
        ),
        "active_list" => match active_list {
            Some(id) => (
                format!("{base} where w.list_id = ?1"),
                vec![id.into()],
            ),
            None => (base.to_string(), Vec::new()),
        },
        _ => (base.to_string(), Vec::new()),
    };

    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let mut rows = stmt
        .query(params_from_iter(args))
        .map_err(|e| e.to_string())?;
    let mut map: HashMap<String, WordInfo> = HashMap::new();
    while let Some(row) = rows.next().map_err(|e| e.to_string())? {
        let word_id: i64 = row.get(0).map_err(|e| e.to_string())?;
        let term: String = row.get(1).map_err(|e| e.to_string())?;
        let phonetic: String = row.get::<_, Option<String>>(2).unwrap_or_default().unwrap_or_default();
        let meaning: String = row.get::<_, Option<String>>(3).unwrap_or_default().unwrap_or_default();
        let has_state: bool = row.get::<_, i64>(4).map(|v| v != 0).unwrap_or(false);
        let interval: i64 = row.get(5).unwrap_or(0);
        let due_at: Option<i64> = row.get::<_, Option<i64>>(6).unwrap_or(None);
        let status = if !has_state {
            "new"
        } else if due_at.map(|d| d <= now).unwrap_or(false) {
            "due"
        } else if interval >= MASTERED_FROM_MINUTES {
            "mastered"
        } else {
            "learning"
        };
        let key = term.to_lowercase();
        if key.is_empty() {
            continue;
        }
        map.entry(key).or_insert(WordInfo {
            word_id,
            term,
            phonetic,
            meaning,
            status: status.to_string(),
        });
    }
    Ok(map)
}

/* ------------------------------------------------------------------ *
 * 材料 / 标记
 * ------------------------------------------------------------------ */

fn row_to_material(row: &rusqlite::Row<'_>) -> rusqlite::Result<ContextMaterial> {
    Ok(ContextMaterial {
        id: row.get(0)?,
        title: row.get(1)?,
        source_type: row.get(2)?,
        source: row.get(3)?,
        subtitle_path: row.get(4)?,
        created_at: row.get(5)?,
        last_opened_at: row.get(6)?,
        subtitle_delay_ms: row.get(7).unwrap_or(0),
        group_id: row.get(8).unwrap_or(None),
        cover: row.get(9).unwrap_or(None),
    })
}

const MATERIAL_COLUMNS: &str =
    "id, title, source_type, source, subtitle_path, created_at, last_opened_at,
     subtitle_delay_ms, group_id, cover";

fn row_to_group(row: &rusqlite::Row<'_>) -> rusqlite::Result<ContextGroup> {
    Ok(ContextGroup {
        id: row.get(0)?,
        title: row.get(1)?,
        description: row.get(2)?,
        cover: row.get(3)?,
        created_at: row.get(4)?,
        last_opened_at: row.get(5)?,
        last_material_id: row.get(6)?,
        episode_count: row.get(7)?,
        fallback_cover: row.get(8)?,
        last_episode_no: row.get(9).unwrap_or(0),
    })
}

pub fn list_groups(conn: &Connection) -> Result<Vec<ContextGroup>, String> {
    let mut stmt = conn
        .prepare(
            "select g.id, g.title, g.description, g.cover, g.created_at, g.last_opened_at,
                    g.last_material_id,
                    (select count(*) from context_materials m where m.group_id = g.id),
                    (select m.cover from context_materials m
                      where m.group_id = g.id and m.cover is not null and m.cover <> ''
                      order by m.id limit 1),
                    (select count(*) from context_materials m3
                      where m3.group_id = g.id and g.last_material_id is not null
                        and m3.id <= g.last_material_id)
             from context_groups g
             order by coalesce(g.last_opened_at, g.created_at) desc",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt.query_map([], row_to_group).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(|e| e.to_string())?);
    }
    Ok(out)
}

pub fn get_group(conn: &Connection, id: i64) -> Result<Option<ContextGroup>, String> {
    conn.query_row(
        "select g.id, g.title, g.description, g.cover, g.created_at, g.last_opened_at,
                g.last_material_id,
                (select count(*) from context_materials m where m.group_id = g.id),
                (select m.cover from context_materials m
                  where m.group_id = g.id and m.cover is not null and m.cover <> ''
                  order by m.id limit 1),
                (select count(*) from context_materials m3
                  where m3.group_id = g.id and g.last_material_id is not null
                    and m3.id <= g.last_material_id)
         from context_groups g where g.id = ?1",
        [id],
        row_to_group,
    )
    .map(Some)
    .or_else(|e| match e {
        rusqlite::Error::QueryReturnedNoRows => Ok(None),
        other => Err(other.to_string()),
    })
}

pub fn list_materials(conn: &Connection, group_id: Option<i64>) -> Result<Vec<ContextMaterial>, String> {
    let sql = match group_id {
        Some(_) => format!(
            "select {MATERIAL_COLUMNS} from context_materials where group_id = ?1
             order by id asc"
        ),
        None => format!(
            "select {MATERIAL_COLUMNS} from context_materials
             order by coalesce(last_opened_at, created_at) desc"
        ),
    };
    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let mapper = |r: &rusqlite::Row<'_>| row_to_material(r);
    let mut out = Vec::new();
    match group_id {
        Some(id) => {
            let rows = stmt.query_map([id], mapper).map_err(|e| e.to_string())?;
            for r in rows {
                out.push(r.map_err(|e| e.to_string())?);
            }
        }
        None => {
            let rows = stmt.query_map([], mapper).map_err(|e| e.to_string())?;
            for r in rows {
                out.push(r.map_err(|e| e.to_string())?);
            }
        }
    }
    Ok(out)
}

pub fn get_material(conn: &Connection, id: i64) -> Result<Option<ContextMaterial>, String> {
    conn.query_row(
        &format!("select {MATERIAL_COLUMNS} from context_materials where id = ?1"),
        [id],
        row_to_material,
    )
    .map(Some)
    .or_else(|e| match e {
        rusqlite::Error::QueryReturnedNoRows => Ok(None),
        other => Err(other.to_string()),
    })
}

/// 字幕副本统一放在数据目录 context/ 下，只存用户自己的文本，不碰任何第三方内容
fn store_subtitle(data_dir: &Path, src: &Path) -> Result<String, String> {
    let dir = data_dir.join("context");
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建字幕目录失败：{e}"))?;
    let name = src
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "subtitle.srt".into());
    let safe: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '.' || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let stored = format!("{}-{}", crate::util::now(), safe);
    std::fs::copy(src, dir.join(&stored)).map_err(|e| format!("复制字幕失败：{e}"))?;
    Ok(format!("context/{stored}"))
}

fn cover_dir(data_dir: &Path) -> Result<PathBuf, String> {
    let dir = data_dir.join("covers");
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建封面目录失败：{e}"))?;
    Ok(dir)
}

fn stamp() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    format!("{}-{:09}", crate::util::now(), nanos)
}

/// 选中的图片复制进数据目录 covers/，返回相对路径
fn store_cover_file(data_dir: &Path, src: &Path) -> Result<String, String> {
    cover_dir(data_dir)?;
    let ext = src
        .extension()
        .map(|s| s.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let ext = match ext.as_str() {
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" => ext,
        _ => "jpg".to_string(),
    };
    let rel = format!("covers/{}.{}", stamp(), ext);
    std::fs::copy(src, data_dir.join(&rel)).map_err(|e| format!("复制封面失败：{e}"))?;
    Ok(rel)
}

/// 前端从视频截的帧（data URL）落盘成封面
fn store_cover_data_url(data_dir: &Path, data: &str) -> Result<String, String> {
    let (head, payload) = data
        .split_once(',')
        .ok_or_else(|| "封面数据格式不对".to_string())?;
    if !head.starts_with("data:image/") {
        return Err("只接受图片数据".into());
    }
    let ext = if head.contains("png") { "png" } else { "jpg" };
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(payload.trim())
        .map_err(|e| format!("解码封面失败：{e}"))?;
    if bytes.len() > 8 * 1024 * 1024 {
        return Err("封面图太大（超过 8MB）".into());
    }
    cover_dir(data_dir)?;
    let rel = format!("covers/{}.{}", stamp(), ext);
    std::fs::write(data_dir.join(&rel), bytes).map_err(|e| format!("写入封面失败：{e}"))?;
    Ok(rel)
}

/// 只删数据目录里自己存的文件，绝不碰用户原始素材
fn remove_data_file(data_dir: &Path, rel: &str) {
    let target = resolve_path(data_dir, rel);
    if target.starts_with(data_dir) {
        let _ = std::fs::remove_file(target);
    }
}

pub fn resolve_path(data_dir: &Path, path: &str) -> PathBuf {
    let p = Path::new(path);
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        data_dir.join(p)
    }
}

/* ------------------------------------------------------------------ *
 * IPC 命令
 * ------------------------------------------------------------------ */

#[tauri::command(rename_all = "camelCase")]
pub fn context_materials_list(
    state: State<'_, AppState>,
    group_id: Option<i64>,
) -> Result<Vec<ContextMaterial>, String> {
    let conn = lock(&state.db);
    list_materials(&conn, group_id)
}

/* ---------------- 组 ---------------- */

#[tauri::command]
pub fn context_groups_list(state: State<'_, AppState>) -> Result<Vec<ContextGroup>, String> {
    let conn = lock(&state.db);
    list_groups(&conn)
}

#[tauri::command(rename_all = "camelCase")]
pub fn context_group_create(
    state: State<'_, AppState>,
    title: String,
    description: Option<String>,
    cover: Option<String>,
) -> Result<ContextGroup, String> {
    let title = title.trim().to_string();
    if title.is_empty() {
        return Err("组名不能为空".into());
    }
    let conn = lock(&state.db);
    conn.execute(
        "insert into context_groups (title, description, cover, created_at, last_opened_at, last_material_id)
         values (?1, ?2, ?3, ?4, null, null)",
        rusqlite::params![
            title,
            description.unwrap_or_default(),
            cover.filter(|c| !c.is_empty()),
            crate::util::now()
        ],
    )
    .map_err(|e| format!("新建组失败：{e}"))?;
    let id = conn.last_insert_rowid();
    get_group(&conn, id)?.ok_or_else(|| "保存后读不回来".to_string())
}

/// cover 传 None = 不改；传空串 = 清空
#[tauri::command(rename_all = "camelCase")]
pub fn context_group_update(
    state: State<'_, AppState>,
    id: i64,
    title: Option<String>,
    description: Option<String>,
    cover: Option<String>,
) -> Result<ContextGroup, String> {
    {
        let conn = lock(&state.db);
        if let Some(title) = title {
            let title = title.trim().to_string();
            if title.is_empty() {
                return Err("组名不能为空".into());
            }
            conn.execute(
                "update context_groups set title = ?1 where id = ?2",
                rusqlite::params![title, id],
            )
            .map_err(|e| e.to_string())?;
        }
        if let Some(description) = description {
            conn.execute(
                "update context_groups set description = ?1 where id = ?2",
                rusqlite::params![description, id],
            )
            .map_err(|e| e.to_string())?;
        }
        if let Some(cover) = cover {
            let value = if cover.is_empty() { None } else { Some(cover) };
            conn.execute(
                "update context_groups set cover = ?1 where id = ?2",
                rusqlite::params![value, id],
            )
            .map_err(|e| e.to_string())?;
        }
        get_group(&conn, id)?.ok_or_else(|| "组不存在".to_string())
    }
}

#[tauri::command]
pub fn context_group_delete(state: State<'_, AppState>, id: i64) -> Result<i64, String> {
    let materials = {
        let conn = lock(&state.db);
        let materials = list_materials(&conn, Some(id))?;
        conn.execute("delete from context_materials where group_id = ?1", [id])
            .map_err(|e| e.to_string())?;
        conn.execute("delete from context_groups where id = ?1", [id])
            .map_err(|e| e.to_string())?;
        materials
    };
    for m in &materials {
        if let Some(path) = m.subtitle_path.as_deref() {
            remove_data_file(&state.data_dir, path);
        }
        if let Some(cover) = m.cover.as_deref() {
            remove_data_file(&state.data_dir, cover);
        }
    }
    Ok(materials.len() as i64)
}

#[tauri::command]
pub fn context_group_open(state: State<'_, AppState>, id: i64) -> Result<bool, String> {
    let conn = lock(&state.db);
    conn.execute(
        "update context_groups set last_opened_at = ?1 where id = ?2",
        rusqlite::params![crate::util::now(), id],
    )
    .map_err(|e| e.to_string())?;
    Ok(true)
}

/// 记住这个组上次播到哪一集
#[tauri::command(rename_all = "camelCase")]
pub fn context_group_set_last(
    state: State<'_, AppState>,
    id: i64,
    material_id: i64,
) -> Result<bool, String> {
    let conn = lock(&state.db);
    conn.execute(
        "update context_groups set last_material_id = ?1, last_opened_at = ?2 where id = ?3",
        rusqlite::params![material_id, crate::util::now(), id],
    )
    .map_err(|e| e.to_string())?;
    Ok(true)
}

/// 选一张本地图片当封面，复制进数据目录后返回相对路径
#[tauri::command]
pub async fn context_pick_cover(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<CsvPick>, String> {
    let picked = tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .set_title("选择封面图片")
            .add_filter("图片", &["png", "jpg", "jpeg", "webp", "gif", "bmp"])
            .blocking_pick_file()
    })
    .await
    .map_err(|e| e.to_string())?;
    let Some(path) = picked.and_then(|f| f.into_path().ok()) else {
        return Ok(None);
    };
    let name = path
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let rel = store_cover_file(&state.data_dir, &path)?;
    Ok(Some(CsvPick { path: rel, name }))
}

/// 把前端从视频里截的一帧存成封面
#[tauri::command(rename_all = "camelCase")]
pub fn context_save_thumbnail(
    state: State<'_, AppState>,
    id: i64,
    data: String,
) -> Result<String, String> {
    let rel = store_cover_data_url(&state.data_dir, &data)?;
    let conn = lock(&state.db);
    conn.execute(
        "update context_materials set cover = ?1 where id = ?2",
        rusqlite::params![rel, id],
    )
    .map_err(|e| e.to_string())?;
    Ok(rel)
}

/// 播放器截图落盘：画面 + 字幕已经在 canvas 里合成好，这里只负责解码存 PNG。
/// 存到系统「图片」目录下的「赶词工」子目录，用户能直接找到，不用再教一遍路径。
#[tauri::command]
pub fn context_screenshot_save(state: State<'_, AppState>, data: String) -> Result<String, String> {
    let (head, payload) = data
        .split_once(',')
        .ok_or_else(|| "截图数据格式不对".to_string())?;
    if !head.starts_with("data:image/png") {
        return Err("截图必须是 PNG".into());
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(payload.trim())
        .map_err(|e| format!("解码截图失败：{e}"))?;
    if bytes.len() > 32 * 1024 * 1024 {
        return Err("截图太大（超过 32MB）".into());
    }

    let dir = dirs::picture_dir()
        .unwrap_or_else(|| state.data_dir.clone())
        .join("赶词工");
    std::fs::create_dir_all(&dir).map_err(|e| format!("无法创建截图目录：{e}"))?;
    let name = format!("ganci-{}.png", chrono::Local::now().format("%Y%m%d-%H%M%S%3f"));
    let path = dir.join(name);
    std::fs::write(&path, bytes).map_err(|e| format!("截图写入失败：{e}"))?;
    Ok(path.to_string_lossy().to_string())
}

/// 在系统文件管理器里定位一个文件（Windows 资源管理器 / macOS Finder）。
/// 相对路径按数据目录解析（字幕副本就存在那里），绝对路径直接用。
#[tauri::command]
pub fn context_reveal_file(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> Result<(), String> {
    if path.trim().is_empty() {
        return Err("没有可打开的文件".into());
    }
    let abs = resolve_path(&state.data_dir, path.trim());
    if !abs.exists() {
        return Err("文件不在了，可能被移动或删除了".into());
    }
    app.opener()
        .reveal_item_in_dir(&abs)
        .map_err(|e| format!("打开所在位置失败：{e}"))
}

/// 把数据目录里的相对路径换成能直接塞进 img src 的代理地址
#[tauri::command]
pub fn context_media_url(state: State<'_, AppState>, rel: String) -> Result<String, String> {    if rel.trim().is_empty() {
        return Ok(String::new());
    }
    let abs = resolve_path(&state.data_dir, &rel);
    Ok(proxy_url(&abs.to_string_lossy()))
}

#[tauri::command(rename_all = "camelCase")]
pub async fn context_pick_subtitle(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<CsvPick>, String> {
    let picked = tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .set_title("选择字幕文件")
            .add_filter("字幕", &["srt", "vtt", "txt", "ass", "ssa", "sub"])
            .blocking_pick_file()
    })
    .await
    .map_err(|e| e.to_string())?;
    let Some(path) = picked.and_then(|f| f.into_path().ok()) else {
        return Ok(None);
    };
    let name = path
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let rel = store_subtitle(&state.data_dir, &path)?;
    Ok(Some(CsvPick { path: rel, name }))
}

#[tauri::command]
pub async fn context_pick_video(app: AppHandle) -> Result<Option<CsvPick>, String> {
    let picked = tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .set_title("选择视频文件")
            .add_filter(
                "视频（含 HLS 播放列表）",
                &["mp4", "m4v", "webm", "ogg", "mov", "m3u8"],
            )
            .blocking_pick_file()
    })
    .await
    .map_err(|e| e.to_string())?;
    let Some(path) = picked.and_then(|f| f.into_path().ok()) else {
        return Ok(None);
    };
    let name = path
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    Ok(Some(CsvPick {
        path: path.to_string_lossy().to_string(),
        name,
    }))
}

#[tauri::command(rename_all = "camelCase")]
pub fn context_material_create(
    state: State<'_, AppState>,
    group_id: Option<i64>,
    title: String,
    source_type: String,
    source: String,
    subtitle_path: Option<String>,
    cover: Option<String>,
) -> Result<ContextMaterial, String> {
    let title = title.trim().to_string();
    if title.is_empty() {
        return Err("标题不能为空".into());
    }
    let source_type = match source_type.as_str() {
        "local" | "url" | "none" => source_type,
        _ => return Err("未知的视频来源类型".into()),
    };
    if source_type != "none" && source.trim().is_empty() {
        return Err("请先选择视频或填写视频地址".into());
    }
    let now = crate::util::now();
    let conn = lock(&state.db);
    conn.execute(
        "insert into context_materials
           (title, source_type, source, subtitle_path, created_at, last_opened_at,
            subtitle_delay_ms, group_id, cover)
         values (?1, ?2, ?3, ?4, ?5, null, 0, ?6, ?7)",
        rusqlite::params![
            title,
            source_type,
            source.trim(),
            subtitle_path,
            now,
            group_id,
            cover.filter(|c| !c.is_empty())
        ],
    )
    .map_err(|e| format!("保存材料失败：{e}"))?;
    let id = conn.last_insert_rowid();
    get_material(&conn, id)?.ok_or_else(|| "保存后读不回来".to_string())
}

/// title / cover 传 None = 不改；cover 传空串 = 清空
#[tauri::command(rename_all = "camelCase")]
pub fn context_material_update(
    state: State<'_, AppState>,
    id: i64,
    title: Option<String>,
    cover: Option<String>,
) -> Result<ContextMaterial, String> {
    let conn = lock(&state.db);
    if let Some(title) = title {
        let title = title.trim().to_string();
        if title.is_empty() {
            return Err("标题不能为空".into());
        }
        conn.execute(
            "update context_materials set title = ?1 where id = ?2",
            rusqlite::params![title, id],
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(cover) = cover {
        let value = if cover.is_empty() { None } else { Some(cover) };
        conn.execute(
            "update context_materials set cover = ?1 where id = ?2",
            rusqlite::params![value, id],
        )
        .map_err(|e| e.to_string())?;
    }
    get_material(&conn, id)?.ok_or_else(|| "这一集不存在".to_string())
}

#[tauri::command(rename_all = "camelCase")]
pub fn context_material_touch(state: State<'_, AppState>, id: i64) -> Result<bool, String> {
    let conn = lock(&state.db);
    conn.execute(
        "update context_materials set last_opened_at = ?1 where id = ?2",
        rusqlite::params![crate::util::now(), id],
    )
    .map_err(|e| e.to_string())?;
    Ok(true)
}

/// 调整字幕延迟。字幕比画面快就往正数调，慢就往负数调。
#[tauri::command(rename_all = "camelCase")]
pub fn context_material_delay(
    state: State<'_, AppState>,
    id: i64,
    delay_ms: i64,
) -> Result<i64, String> {
    let clamped = delay_ms.clamp(-60_000, 60_000);
    let conn = lock(&state.db);
    conn.execute(
        "update context_materials set subtitle_delay_ms = ?1 where id = ?2",
        rusqlite::params![clamped, id],
    )
    .map_err(|e| e.to_string())?;
    Ok(clamped)
}

#[tauri::command]
pub fn context_material_delete(state: State<'_, AppState>, id: i64) -> Result<bool, String> {
    let conn = lock(&state.db);
    let material = get_material(&conn, id)?;
    conn.execute("delete from context_materials where id = ?1", [id])
        .map_err(|e| e.to_string())?;
    // 只删自己数据目录里的字幕副本，绝不去动用户原始文件
    if let Some(m) = material {
        if let Some(rel) = m.subtitle_path {
            remove_data_file(&state.data_dir, &rel);
        }
        if let Some(rel) = m.cover {
            remove_data_file(&state.data_dir, &rel);
        }
        // 如果这一集正好是组里的「上次播放」，清掉指针，别让组下次打开跳空
        if let Some(gid) = m.group_id {
            let _ = conn.execute(
                "update context_groups set last_material_id = null
                 where id = ?1 and last_material_id = ?2",
                rusqlite::params![gid, id],
            );
        }
    }
    Ok(true)
}

#[tauri::command(rename_all = "camelCase")]
pub fn context_marks_list(state: State<'_, AppState>, material_id: i64) -> Result<Vec<String>, String> {
    let conn = lock(&state.db);
    let mut stmt = conn
        .prepare("select term from context_marks where material_id = ?1 order by marked_at desc")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([material_id], |r| r.get::<_, String>(0))
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(|e| e.to_string())?);
    }
    Ok(out)
}

#[tauri::command(rename_all = "camelCase")]
pub fn context_mark_toggle(
    state: State<'_, AppState>,
    material_id: i64,
    term: String,
) -> Result<bool, String> {
    let term = term.trim().to_lowercase();
    if term.is_empty() {
        return Err("词形为空".into());
    }
    let conn = lock(&state.db);
    let existing: Option<i64> = conn
        .query_row(
            "select id from context_marks where material_id = ?1 and term = ?2",
            rusqlite::params![material_id, term],
            |r| r.get(0),
        )
        .ok();
    match existing {
        Some(id) => {
            conn.execute("delete from context_marks where id = ?1", [id])
                .map_err(|e| e.to_string())?;
            Ok(false)
        }
        None => {
            conn.execute(
                "insert into context_marks (material_id, term, marked_at) values (?1, ?2, ?3)",
                rusqlite::params![material_id, term, crate::util::now()],
            )
            .map_err(|e| e.to_string())?;
            Ok(true)
        }
    }
}

#[tauri::command(rename_all = "camelCase")]
pub fn context_parse_subtitle(
    state: State<'_, AppState>,
    path: String,
    scope: Option<String>,
) -> Result<ParsedSubtitle, String> {
    let settings = state.settings();
    let scope = scope.unwrap_or_else(|| "active_list".into());
    let vocab = {
        let conn = lock(&state.db);
        load_vocab(&conn, &scope, settings.active_list_id, crate::util::now())?
    };
    let file = resolve_path(&state.data_dir, &path);
    let bytes = std::fs::read(&file).map_err(|e| format!("读取字幕失败：{e}"))?;
    let text = crate::csv_io::decode(&bytes);
    let cues = parse_cues(&text);
    if cues.is_empty() {
        return Err("没解析出任何字幕条目。确认文件是 SRT / VTT（带时间轴）或纯文本。".into());
    }
    Ok(build_parsed(cues, &vocab, state.dict()))
}

/* ------------------------------------------------------------------ *
 * 逐词语境简注：按整句意思给每个词一条最小释义
 * ------------------------------------------------------------------ */

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GlossReply {
    /// 与入参 sentences 一一对应；每项是「词 → 简注」，只含这次要注的词
    pub glosses: Vec<HashMap<String, String>>,
    /// 命中的缓存条数（按「句子+词」算）
    pub cached: usize,
    /// 这次真正请求出去的句数（会计费）
    pub fetched: usize,
    /// 失败的分批数
    pub failed: usize,
    /// 第一条失败原因；空串表示全都成功
    pub warning: String,
}

/// 逐词简注：同一句 + 同一个词只翻一次，之后全走缓存。
#[tauri::command(rename_all = "camelCase")]
pub async fn context_gloss(
    state: State<'_, AppState>,
    sentences: Vec<String>,
    words: Vec<Vec<String>>,
) -> Result<GlossReply, String> {
    if sentences.len() != words.len() {
        return Err("句子与词表数量对不上".into());
    }
    let settings = state.settings();
    let (model, provider_key) = {
        let conn = lock(&state.db);
        let picked = match settings.translation_model_id {
            Some(id) => crate::ai::resolve_target(&conn, id)?,
            None => None,
        };
        let target = match picked {
            Some(target) => Some(target),
            None => crate::ai::first_target(&conn)?,
        };
        let key = match target.as_ref() {
            Some(t) => format!("{}:{}", t.base_url.trim(), t.model.trim()),
            None => String::new(),
        };
        (target, key)
    };
    if !crate::translate::is_configured(model.as_ref()) {
        return Err("还没配模型：去设置的「模型配置」里添加服务商、勾选模型，并选中它".into());
    }

    // 1. 归一化入参：同一句里重复的词只留一个，空词丢掉
    let mut normalized: Vec<Vec<String>> = Vec::with_capacity(sentences.len());
    for list in &words {
        let mut seen = std::collections::HashSet::new();
        let mut kept: Vec<String> = Vec::with_capacity(list.len());
        for word in list {
            let trimmed = word.trim().to_string();
            if trimmed.is_empty() {
                continue;
            }
            if seen.insert(trimmed.to_lowercase()) {
                kept.push(trimmed);
            }
        }
        normalized.push(kept);
    }

    // 2. 先吃缓存：键是「句子 + 词」
    let mut cache: HashMap<String, String> = HashMap::new();
    {
        let conn = lock(&state.db);
        for (index, sentence) in sentences.iter().enumerate() {
            if sentence.trim().is_empty() {
                continue;
            }
            for word in &normalized[index] {
                let hash = crate::gloss::cache_hash(&provider_key, sentence, word);
                if let Ok(target) = conn.query_row(
                    "select target from context_glosses where hash = ?1",
                    [&hash],
                    |r| r.get::<_, String>(0),
                ) {
                    cache.insert(hash, target);
                }
            }
        }
    }
    let cached = cache.len();

    // 3. 只请求缺的句子，并把该句缺的词一起带上
    let mut pending: Vec<(usize, crate::gloss::GlossInput)> = Vec::new();
    for (index, sentence) in sentences.iter().enumerate() {
        let trimmed = sentence.trim();
        if trimmed.is_empty() || normalized[index].is_empty() {
            continue;
        }
        let missing: Vec<String> = normalized[index]
            .iter()
            .filter(|word| !cache.contains_key(&crate::gloss::cache_hash(&provider_key, trimmed, word)))
            .cloned()
            .collect();
        if missing.is_empty() {
            continue;
        }
        pending.push((
            index,
            crate::gloss::GlossInput {
                sentence: trimmed.to_string(),
                words: missing,
            },
        ));
    }

    let mut failed = 0usize;
    let mut warning = String::new();
    if !pending.is_empty() {
        let inputs: Vec<crate::gloss::GlossInput> =
            pending.iter().map(|(_, input)| input.clone()).collect();
        let outcome = crate::gloss::gloss_batch(model.as_ref(), &inputs).await?;
        failed = outcome.failed_batches;
        warning = outcome.error.unwrap_or_default();
        let now = crate::util::now();
        let conn = lock(&state.db);
        for ((index, input), pairs) in pending.iter().zip(outcome.items.iter()) {
            let _ = index;
            for (word, text) in pairs {
                if text.trim().is_empty() {
                    continue;
                }
                let hash = crate::gloss::cache_hash(&provider_key, &input.sentence, word);
                cache.insert(hash.clone(), text.clone());
                let _ = conn.execute(
                    "insert or replace into context_glosses (hash, provider, sentence, word, target, created_at)
                     values (?1, ?2, ?3, ?4, ?5, ?6)",
                    rusqlite::params![&hash, &provider_key, &input.sentence, word, text, now],
                );
            }
        }
    }

    // 4. 按入参顺序回填
    let mut glosses: Vec<HashMap<String, String>> = Vec::with_capacity(sentences.len());
    for (index, sentence) in sentences.iter().enumerate() {
        let mut map: HashMap<String, String> = HashMap::new();
        for word in &normalized[index] {
            let hash = crate::gloss::cache_hash(&provider_key, sentence, word);
            if let Some(text) = cache.get(&hash) {
                map.insert(word.clone(), text.clone());
            }
        }
        glosses.push(map);
    }

    Ok(GlossReply {
        glosses,
        cached,
        fetched: pending.len(),
        failed,
        warning,
    })
}

/* ------------------------------------------------------------------ *
 * 整句翻译：只翻字幕文本，不碰视频
 * ------------------------------------------------------------------ */

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TranslateReply {
    /// 与入参一一对应；空串表示这句没翻成
    pub translations: Vec<String>,
    /// 命中的缓存条数
    pub cached: usize,
    /// 这次真正请求出去的条数（会计费）
    pub fetched: usize,
    /// 其中有多少条是本次新译的
    pub newly: usize,
    /// 失败的分批数（被内容审核拦下、超时等），不影响其他批次
    pub failed: usize,
    /// 第一条失败原因的友好提示；空串表示全都成功
    pub warning: String,
}

#[tauri::command(rename_all = "camelCase")]
pub async fn context_translate(
    state: State<'_, AppState>,
    texts: Vec<String>,
) -> Result<TranslateReply, String> {
    let settings = state.settings();
    // 翻译可以用用户配置的任意模型：优先选中的，否则取第一个启用的
    let selected_model = {
        let conn = lock(&state.db);
        let picked = match settings.translation_model_id {
            Some(id) => crate::ai::resolve_target(&conn, id)?,
            None => None,
        };
        // 选中的被删了就退到第一个启用的，别让用户卡死
        match picked {
            Some(target) => Some(target),
            None => crate::ai::first_target(&conn)?,
        }
    };
    if !crate::translate::is_configured(selected_model.as_ref()) {
        return Err("还没配模型：去设置的「模型配置」里添加服务商、勾选模型，并选中它".into());
    }

    // 去重：同一集里重复的短句只翻一次
    let mut unique: Vec<String> = Vec::new();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    for text in &texts {
        let key = text.trim().to_string();
        if key.is_empty() {
            continue;
        }
        if seen.insert(key.clone()) {
            unique.push(key);
        }
    }
    // 缓存键带上「具体哪个模型」：换模型等于换译文风格，不能复用
    let cache_provider = match selected_model.as_ref() {
        Some(target) => format!("{}:{}", target.base_url.trim(), target.model.trim()),
        None => "model".to_string(),
    };
    let hashes: Vec<String> = unique
        .iter()
        .map(|t| crate::translate::cache_hash(&cache_provider, t))
        .collect();

    // 先吃缓存，这一层能省掉大部分额度
    let mut cache: HashMap<String, String> = HashMap::new();
    {
        let conn = lock(&state.db);
        for hash in &hashes {
            if let Ok(target) = conn.query_row(
                "select target from context_translations where hash = ?1",
                [hash],
                |r| r.get::<_, String>(0),
            ) {
                cache.insert(hash.clone(), target);
            }
        }
    }
    let cached = cache.len();

    let missing: Vec<(usize, String)> = unique
        .iter()
        .enumerate()
        .filter(|(index, _)| !cache.contains_key(&hashes[*index]))
        .map(|(index, text)| (index, text.clone()))
        .collect();

    let mut newly = 0usize;
    let mut failed = 0usize;
    let mut warning = String::new();
    if !missing.is_empty() {
        let inputs: Vec<String> = missing.iter().map(|(_, text)| text.clone()).collect();
        let crate::translate::TranslateOutcome {
            texts: outputs,
            failed_batches,
            error,
        } = crate::translate::translate_batch(selected_model.as_ref(), &inputs).await?;
        failed = failed_batches;
        warning = error.unwrap_or_default();
        {
            let conn = lock(&state.db);
            let now = crate::util::now();
            for ((index, source), target) in missing.iter().zip(outputs.iter()) {
                if target.trim().is_empty() {
                    continue;
                }
                cache.insert(hashes[*index].clone(), target.clone());
                let _ = conn.execute(
                    "insert or replace into context_translations (hash, provider, source, target, created_at)
                     values (?1, ?2, ?3, ?4, ?5)",
                    rusqlite::params![hashes[*index], cache_provider, source, target, now],
                );
                newly += 1;
            }
        }
    }

    let translations = texts
        .iter()
        .map(|text| {
            let key = text.trim();
            if key.is_empty() {
                return String::new();
            }
            cache
                .get(&crate::translate::cache_hash(&cache_provider, key))
                .cloned()
                .unwrap_or_default()
        })
        .collect();

    Ok(TranslateReply {
        translations,
        cached,
        fetched: missing.len(),
        newly,
        failed,
        warning,
    })
}

/* ------------------------------------------------------------------ *
 * 取流代理：m3u8 / 本地视频都从这里过一手
 *
 * 为什么不用 asset 协议：
 * - 自定义协议能一并解决 m3u8 的跨域（WebView 直接请求远端会撞 CORS）；
 * - 本地视频需要 Range 才能拖动进度条，自己实现更可控。
 * ------------------------------------------------------------------ */

pub fn proxy_base() -> &'static str {
    if cfg!(windows) {
        "http://gancimedia.localhost/"
    } else {
        "gancimedia://localhost/"
    }
}

#[tauri::command]
pub fn context_proxy_base() -> String {
    proxy_base().to_string()
}

fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 3);
    for b in s.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char)
            }
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let h = (bytes[i + 1] as char).to_digit(16);
            let l = (bytes[i + 2] as char).to_digit(16);
            if let (Some(h), Some(l)) = (h, l) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn proxy_url(target: &str) -> String {
    format!("{}raw?u={}", proxy_base(), percent_encode(target))
}

fn http_client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .connect_timeout(Duration::from_secs(10))
            .user_agent(
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 \
                 (KHTML, like Gecko) Chrome/124.0 Safari/537.36",
            )
            .build()
            .unwrap_or_else(|_| reqwest::Client::new())
    })
}

fn cors_headers(builder: tauri::http::response::Builder) -> tauri::http::response::Builder {
    builder
        .header("access-control-allow-origin", "*")
        .header("access-control-allow-headers", "*")
        .header("access-control-allow-methods", "GET, OPTIONS")
        .header("access-control-expose-headers", "content-length, content-range")
        .header("cache-control", "no-store")
}

fn is_manifest_hint(target: &str, content_type: &str, head: &[u8]) -> bool {
    let lower = target.to_lowercase();
    let path_only = lower.split(['?', '#']).next().unwrap_or("");
    path_only.ends_with(".m3u8")
        || path_only.ends_with(".m3u")
        || content_type.contains("mpegurl")
        || head.starts_with(b"#EXTM3U")
}

fn parse_range(raw: Option<&str>) -> Option<(u64, Option<u64>)> {
    let v = raw?.trim();
    let rest = v.strip_prefix("bytes=")?;
    let first = rest.split(',').next()?;
    let (a, b) = first.split_once('-')?;
    let start: u64 = a.trim().parse().ok()?;
    let end = if b.trim().is_empty() {
        None
    } else {
        Some(b.trim().parse::<u64>().ok()?)
    };
    Some((start, end))
}

fn guess_mime(path: &str) -> &'static str {
    let lower = path.to_lowercase();
    let p = lower.split(['?', '#']).next().unwrap_or("");
    if p.ends_with(".m3u8") || p.ends_with(".m3u") {
        "application/vnd.apple.mpegurl"
    } else if p.ends_with(".ts") {
        "video/mp2t"
    } else if p.ends_with(".m4s") {
        "video/iso.segment"
    } else if p.ends_with(".mp4") || p.ends_with(".m4v") {
        "video/mp4"
    } else if p.ends_with(".webm") {
        "video/webm"
    } else if p.ends_with(".ogv") || p.ends_with(".ogg") {
        "video/ogg"
    } else if p.ends_with(".mov") {
        "video/quicktime"
    } else if p.ends_with(".aac") {
        "audio/aac"
    } else if p.ends_with(".m4a") {
        "audio/mp4"
    } else if p.ends_with(".mp3") {
        "audio/mpeg"
    } else if p.ends_with(".vtt") {
        "text/vtt"
    } else if p.ends_with(".jpg") || p.ends_with(".jpeg") {
        "image/jpeg"
    } else if p.ends_with(".png") {
        "image/png"
    } else if p.ends_with(".webp") {
        "image/webp"
    } else if p.ends_with(".gif") {
        "image/gif"
    } else if p.ends_with(".bmp") {
        "image/bmp"
    } else if p.ends_with(".key") {
        "application/octet-stream"
    } else {
        "application/octet-stream"
    }
}

/// 把相对地址补成绝对地址。base 可以是 http(s) URL，也可以是本地路径。
fn resolve_ref(base: &str, rel: &str) -> String {
    let rel = rel.trim();
    if rel.starts_with("http://") || rel.starts_with("https://") {
        return rel.to_string();
    }
    if base.starts_with("http://") || base.starts_with("https://") {
        let scheme_end = base.find("://").map(|i| i + 3).unwrap_or(0);
        let after = &base[scheme_end..];
        let host_end = after.find('/').map(|i| scheme_end + i);
        let (origin, path) = match host_end {
            Some(i) => (&base[..i], &base[i..]),
            None => (base, "/"),
        };
        let path = path.split(['?', '#']).next().unwrap_or("/");
        if rel.starts_with("//") {
            let scheme = &base[..scheme_end - 3];
            return format!("{scheme}:{rel}");
        }
        if rel.starts_with('/') {
            return format!("{origin}{rel}");
        }
        let dir = match path.rfind('/') {
            Some(i) => &path[..=i],
            None => "/",
        };
        return format!("{origin}{dir}{rel}");
    }
    // 本地路径
    let base_path = Path::new(base);
    if rel.starts_with('/') || rel.starts_with('\\') {
        return rel.to_string();
    }
    let dir = base_path.parent().unwrap_or_else(|| Path::new("."));
    dir.join(rel).to_string_lossy().to_string()
}

fn rewrite_uri_attrs(line: &str, resolve: &dyn Fn(&str) -> String) -> String {
    let mut out = String::with_capacity(line.len() + 64);
    let mut rest = line;
    while let Some(idx) = rest.find("URI=\"") {
        out.push_str(&rest[..idx + 5]);
        let after = &rest[idx + 5..];
        if let Some(end) = after.find('"') {
            let inner = &after[..end];
            out.push_str(&proxy_url(&resolve(inner)));
            out.push('"');
            rest = &after[end + 1..];
        } else {
            out.push_str(after);
            return out;
        }
    }
    out.push_str(rest);
    out
}

fn rewrite_manifest(text: &str, resolve: &dyn Fn(&str) -> String) -> String {
    let mut out = String::with_capacity(text.len() + 512);
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            out.push('\n');
            continue;
        }
        if trimmed.starts_with('#') {
            out.push_str(&rewrite_uri_attrs(line, resolve));
        } else {
            out.push_str(&proxy_url(&resolve(trimmed)));
        }
        out.push('\n');
    }
    out
}

async fn serve_remote(target: &str, range: Option<&str>) -> Result<Response<Vec<u8>>, String> {
    let mut req = http_client().get(target);
    if let Some(r) = range {
        req = req.header(header::RANGE, r);
    }
    let resp = req.send().await.map_err(|e| format!("请求视频地址失败：{e}"))?;
    let status = resp.status();
    let content_type = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let content_range = resp
        .headers()
        .get(reqwest::header::CONTENT_RANGE)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());
    let body = resp.bytes().await.map_err(|e| format!("读取视频数据失败：{e}"))?.to_vec();

    if is_manifest_hint(target, &content_type, &body) {
        let text = String::from_utf8_lossy(&body).into_owned();
        let rewritten = rewrite_manifest(&text, &|rel: &str| resolve_ref(target, rel));
        let mut b = cors_headers(Response::builder())
            .status(StatusCode::OK)
            .header("content-type", "application/vnd.apple.mpegurl");
        if let Some(cr) = content_range {
            b = b.header("content-range", cr);
        }
        return b.body(rewritten.into_bytes()).map_err(|e| e.to_string());
    }

    let mime = if content_type.is_empty() {
        guess_mime(target).to_string()
    } else {
        content_type
    };
    let mut b = cors_headers(Response::builder())
        .status(StatusCode::from_u16(status.as_u16()).unwrap_or(StatusCode::OK))
        .header("content-type", mime)
        .header("accept-ranges", "bytes");
    if let Some(cr) = content_range {
        b = b.header("content-range", cr);
    }
    b.body(body).map_err(|e| e.to_string())
}

/// 自定义协议是一次性响应：body 必须先整个缓冲好，才能交给 WebView2，没法流式吐。
/// 所以本地文件单次最多回 8 MiB，播放器缺数据会自己再发 Range。
/// 不设上限时，播放器开头的 `Range: bytes=0-` 会把剩下的几百 MB 全读进内存——
/// 首帧要等整份文件读完，播放中每次缓冲再分配一次几百 MB，表现就是「加载慢 + 卡顿」。
const MAX_LOCAL_CHUNK: u64 = 8 * 1024 * 1024;

fn serve_local(target: &str, range: Option<&str>) -> Result<Response<Vec<u8>>, String> {
    let path = Path::new(target);
    let meta = std::fs::metadata(path).map_err(|e| format!("读取本地文件失败：{e}"))?;
    if !meta.is_file() {
        return Err("目标不是文件".into());
    }
    let total = meta.len();
    let mut file = std::fs::File::open(path).map_err(|e| format!("打开本地文件失败：{e}"))?;

    // 本地 m3u8：整份读出来，把里面的相对路径补成本地绝对路径再套代理
    if target.to_lowercase().split(['?', '#']).next().unwrap_or("").ends_with(".m3u8") {
        let mut text = String::new();
        file.read_to_string(&mut text)
            .map_err(|e| format!("读取播放列表失败：{e}"))?;
        let rewritten = rewrite_manifest(&text, &|rel: &str| resolve_ref(target, rel));
        return cors_headers(Response::builder())
            .status(StatusCode::OK)
            .header("content-type", "application/vnd.apple.mpegurl")
            .body(rewritten.into_bytes())
            .map_err(|e| e.to_string());
    }

    let parsed = parse_range(range);
    match parsed {
        Some((start, end)) => {
            if start >= total {
                return cors_headers(Response::builder())
                    .status(StatusCode::RANGE_NOT_SATISFIABLE)
                    .header("content-range", format!("bytes */{total}"))
                    .body(Vec::new())
                    .map_err(|e| e.to_string());
            }
            let end = end.unwrap_or(total - 1).min(total - 1);
            // 开放式 Range（bytes=0-）别整份读完，按块回，剩下的让播放器再要一次
            let end = if end.saturating_sub(start) + 1 > MAX_LOCAL_CHUNK {
                start + MAX_LOCAL_CHUNK - 1
            } else {
                end
            };
            let len = end.saturating_sub(start) + 1;
            file.seek(SeekFrom::Start(start))
                .map_err(|e| format!("定位失败：{e}"))?;
            let mut buf = vec![0u8; len as usize];
            file.read_exact(&mut buf)
                .map_err(|e| format!("读取片段失败：{e}"))?;
            cors_headers(Response::builder())
                .status(StatusCode::PARTIAL_CONTENT)
                .header("content-type", guess_mime(target))
                .header("content-range", format!("bytes {start}-{end}/{total}"))
                .header("content-length", len.to_string())
                .header("accept-ranges", "bytes")
                .body(buf)
                .map_err(|e| e.to_string())
        }
        None => {
            // 正常播放器都会带 Range。真碰到不带 Range 的大文件，宁可报错也别把几百 MB 塞进内存。
            if total > 256 * 1024 * 1024 {
                return Err("文件太大且请求没带 Range，已拒绝整份读入内存".into());
            }
            let mut buf = Vec::with_capacity(total as usize);
            file.read_to_end(&mut buf)
                .map_err(|e| format!("读取文件失败：{e}"))?;
            cors_headers(Response::builder())
                .status(StatusCode::OK)
                .header("content-type", guess_mime(target))
                .header("content-length", total.to_string())
                .header("accept-ranges", "bytes")
                .body(buf)
                .map_err(|e| e.to_string())
        }
    }
}

async fn build_media_response(req: &Request<Vec<u8>>) -> Result<Response<Vec<u8>>, String> {
    let uri = req.uri().to_string();
    let raw = uri
        .split_once("u=")
        .map(|(_, v)| v)
        .ok_or_else(|| "缺少 u 参数".to_string())?;
    let target = percent_decode(raw.split('&').next().unwrap_or(raw));
    if target.is_empty() {
        return Err("目标地址为空".into());
    }
    let range = req
        .headers()
        .get(header::RANGE)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());
    if target.starts_with("http://") || target.starts_with("https://") {
        serve_remote(&target, range.as_deref()).await
    } else {
        // 本地读盘是阻塞操作，扔到 blocking 线程池：直接在 async 任务里读会占死
        // runtime 的 worker，几路 Range 并发时整个应用的 IPC 都跟着卡。
        let local = target.clone();
        tauri::async_runtime::spawn_blocking(move || serve_local(&local, range.as_deref()))
            .await
            .map_err(|e| format!("读取任务失败：{e}"))?
    }
}

/// 由 lib.rs 注册到 `gancimedia://` 自定义协议上
pub fn serve_media(request: Request<Vec<u8>>, responder: UriSchemeResponder) {
    let method = request.method().clone();
    tauri::async_runtime::spawn(async move {
        let response = if method == Method::OPTIONS {
            cors_headers(Response::builder())
                .status(StatusCode::NO_CONTENT)
                .body(Vec::new())
                .unwrap_or_else(|_| Response::new(Vec::new()))
        } else {
            match build_media_response(&request).await {
                Ok(r) => r,
                Err(msg) => {
                    let mut r = cors_headers(Response::builder())
                        .status(StatusCode::BAD_GATEWAY)
                        .header("content-type", "text/plain; charset=utf-8")
                        .body(msg.into_bytes())
                        .unwrap_or_else(|_| Response::new(Vec::new()));
                    if r.status() != StatusCode::BAD_GATEWAY {
                        r = Response::new(Vec::new());
                    }
                    r
                }
            }
        };
        responder.respond(response);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_srt() {
        let srt = "1\n00:00:01,000 --> 00:00:04,500\nWe must learn to be resilient.\n\n2\n00:00:04,500 --> 00:00:07,200\nIt shapes who we are.\n";
        let cues = parse_cues(srt);
        assert_eq!(cues.len(), 2);
        assert_eq!(cues[0].start, 1000);
        assert_eq!(cues[0].end, 4500);
        assert!(cues[0].text.contains("resilient"));
        assert!(cues[0].words.is_empty(), "SRT 没有逐词时间轴");
    }

    #[test]
    fn parses_vtt_with_settings_and_note() {
        let vtt = "WEBVTT\n\nNOTE this is a note\n\n00:00:01.000 --> 00:00:04.500 align:start position:10%\nHello <i>world</i>.\n";
        let cues = parse_cues(vtt);
        assert_eq!(cues.len(), 1);
        assert_eq!(cues[0].start, 1000);
        assert_eq!(cues[0].text, "Hello world.");
    }

    /// YouTube 自动字幕：每块是「上一句 + 这一句」的滚动窗口，只有最后一行是新的。
    /// 整块收进来会让每句话重复两遍，所以要只取最后一行。
    #[test]
    fn takes_only_last_line_of_rolling_vtt() {
        let vtt = "WEBVTT\n\n\
00:01:10.799 --> 00:01:13.120 align:start position:0%\n\
[Music]\n\
Can<00:01:10.960><c> you</c><00:01:11.119><c> look</c><00:01:11.200><c> at</c><00:01:11.360><c> us?</c>\n\n\
00:01:13.120 --> 00:01:13.130 align:start position:0%\n\
Can you look at us?\n\n\
00:01:13.130 --> 00:01:17.030 align:start position:0%\n\
Can you look at us?\n\
[Music]\n";
        let cues = parse_cues(vtt);
        let texts: Vec<&str> = cues.iter().map(|c| c.text.as_str()).collect();
        // 纯 [Music] 的块整条丢掉，不留空行
        assert_eq!(texts, vec!["Can you look at us?"], "滚动窗口没切干净：{texts:?}");
        assert_eq!(cues[0].start, 70_799);
        // 紧跟着的 10ms「定格」块内容一样，被吃掉并把结束时间补到这里
        assert_eq!(cues[0].end, 71_130);

        // 逐词时间轴：第一个词没带时间戳，从 cue 起点算；其余各按自己的 <ts>
        let words: Vec<(usize, usize, i64)> =
            cues[0].words.iter().map(|w| (w.start, w.end, w.start_ms)).collect();
        assert_eq!(words.len(), 5, "逐词轴没抽全：{words:?}");
        assert_eq!(words[0].2, 70_799);
        assert_eq!(words[1].2, 70_960);
        assert_eq!(words[4].2, 71_360);
        let text = &cues[0].text;
        for (s, e, _) in &words {
            assert!(!text[*s..*e].trim().is_empty(), "词区间切出来是空的：{:?}", &text[*s..*e]);
        }
        assert_eq!(&text[words[1].0..words[1].1], "you");
    }

    /// 自动字幕里的噪音要清掉：`>>` 是换人说话的标记，`[Music]` 是音效注释
    #[test]
    fn strips_speaker_markers_and_sound_cues() {
        let vtt = "WEBVTT\n\n\
00:00:01.000 --> 00:00:03.000\n\
&gt;&gt; No, just stand still\n\n\
00:00:03.000 --> 00:00:05.000\n\
[Music]\n\n\
00:00:05.000 --> 00:00:07.000\n\
&gt;&gt; I think [Music] we got it\n";
        let cues = parse_cues(vtt);
        let texts: Vec<&str> = cues.iter().map(|c| c.text.as_str()).collect();
        assert_eq!(
            texts,
            vec!["No, just stand still", "I think we got it"],
            "噪音没清干净：{texts:?}"
        );
    }

    /// 剥噪音不能把逐词轴的位置带歪
    #[test]
    fn keeps_word_timing_after_stripping_noise() {
        let vtt = "WEBVTT\n\n\
00:00:01.000 --> 00:00:05.000\n\
&gt;&gt; hello<00:00:01.400><c> brave</c><00:00:02.900><c> world</c>\n";
        let cues = parse_cues(vtt);
        assert_eq!(cues.len(), 1);
        assert_eq!(cues[0].text, "hello brave world");
        let words: Vec<&str> = cues[0]
            .words
            .iter()
            .map(|w| &cues[0].text[w.start..w.end])
            .collect();
        assert_eq!(words, vec!["hello", "brave", "world"]);
        assert_eq!(cues[0].words[1].start_ms, 1_400);
    }

    /// 逐词时间轴要一路挂到 token 上：念到的词能亮，没念到的不能
    #[test]
    fn attaches_word_timing_to_tokens() {
        let vtt = "WEBVTT\n\n\
00:00:01.000 --> 00:00:05.000\n\
hello<00:00:01.400><c> brave</c><00:00:02.900><c> world</c>\n";
        let cues = parse_cues(vtt);
        let vocab: HashMap<String, WordInfo> = HashMap::new();
        let manifest = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let Some(root) = manifest.parent() else { return };
        let dict = Dictionary::load(&[root.to_path_buf()]);
        let parsed = build_parsed(cues, &vocab, &dict);
        let tokens = &parsed.lines[0].tokens;
        assert_eq!(tokens.len(), 3);
        assert_eq!(tokens[0].start_ms, Some(1000));
        assert_eq!(tokens[1].start_ms, Some(1400));
        assert_eq!(tokens[2].start_ms, Some(2900));
        // 每个词的结束 = 下一个词开口；最后一个吃到行尾
        assert_eq!(tokens[0].end_ms, Some(1400));
        assert_eq!(tokens[1].end_ms, Some(2900));
        assert_eq!(tokens[2].end_ms, Some(5000));
    }

    /// TED 导出的 VTT 会把「时间轴 + 文本」整块重复一遍，
    /// 重复块必须吃掉，否则字幕列表出现两行一样的内容、词数也翻倍。
    #[test]
    fn drops_duplicated_cue_blocks() {
        let vtt = "WEBVTT\n\n00:00:01.000 --> 00:00:03.000\nhello there\n00:00:01.000 --> 00:00:03.000\nhello there\n\n00:00:04.000 --> 00:00:06.000\nbye\n";
        let cues = parse_cues(vtt);
        assert_eq!(cues.len(), 2, "重复块没被去掉：{cues:?}");
        assert_eq!(cues[0].text, "hello there");
        assert_eq!(cues[1].text, "bye");
    }

    /// 两个不同时间轴的 cue 紧挨着（中间没有空行）也不能被误合并
    #[test]
    fn keeps_adjacent_distinct_cues() {
        let vtt = "WEBVTT\n\n00:00:01.000 --> 00:00:02.000\nfirst line\n00:00:02.000 --> 00:00:03.000\nsecond line\n";
        let cues = parse_cues(vtt);
        assert_eq!(cues.len(), 2);
        assert_eq!(cues[1].start, 2000);
        assert_eq!(cues[1].text, "second line");
    }

    #[test]
    fn splits_sentences_and_interpolates_time() {
        let text = "One two. Three four!";
        let out = split_sentences(text, 0, 1000);
        assert_eq!(out.len(), 2);
        let first = &text[out[0].0..out[0].1];
        let second = &text[out[1].0..out[1].1];
        assert_eq!(first, "One two.");
        assert_eq!(second, "Three four!");
        assert!(out[0].4 < out[1].4);
        assert_eq!(out[1].5, 1000);
        // utf16 区间要和字节区间切出来的字符串一致
        assert_eq!(&text[out[0].2..out[0].3], first);
    }

    #[test]
    fn tokenizes_apostrophes_and_hyphens() {
        let tokens = scan_tokens("Don't be well-known, children's day.");
        let words: Vec<&str> = tokens.iter().map(|t| t.2.as_str()).collect();
        assert_eq!(words, vec!["don't", "be", "well", "known", "children's", "day"]);
        // 偏移要能正确切回原文
        let text = "Don't be well-known, children's day.";
        let (s, e, _) = &tokens[4];
        assert_eq!(&text[*s..*e], "children's");
    }

    #[test]
    fn joins_manifest_refs() {
        assert_eq!(
            resolve_ref("https://a.com/hls/index.m3u8", "seg1.ts"),
            "https://a.com/hls/seg1.ts"
        );
        assert_eq!(
            resolve_ref("https://a.com/hls/index.m3u8?k=1", "/x/y.ts"),
            "https://a.com/x/y.ts"
        );
        assert_eq!(
            resolve_ref("https://a.com/hls/index.m3u8", "https://b.com/z.ts"),
            "https://b.com/z.ts"
        );
    }

    #[test]
    fn rewrites_manifest_uris() {
        let text = "#EXTM3U\n#EXT-X-KEY:METHOD=AES-128,URI=\"key.bin\"\n#EXTINF:5,\nseg1.ts\n";
        let out = rewrite_manifest(text, &|rel: &str| resolve_ref("https://a.com/hls/i.m3u8", rel));
        assert!(out.contains("u=https%3A%2F%2Fa.com%2Fhls%2Fkey.bin"));
        assert!(out.contains("u=https%3A%2F%2Fa.com%2Fhls%2Fseg1.ts"));
    }

    #[test]
    fn round_trips_percent_encoding() {
        let raw = "C:\\videos\\a b.mp4?x=1&y=2";
        assert_eq!(percent_decode(&percent_encode(raw)), raw);
    }

    /// 开放式 Range（bytes=0-）不能把整份文件读进内存：
    /// 394 MB 的本地视频会让首帧等到文件读完，播放中每次缓冲都分配几百 MB。
    #[test]
    fn caps_open_ended_local_range() {
        let dir = std::env::temp_dir().join(format!("ganci-media-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("big.bin");
        let total = 9 * 1024 * 1024u64;
        std::fs::File::create(&file).unwrap().set_len(total).unwrap();

        let resp = serve_local(file.to_str().unwrap(), Some("bytes=0-")).unwrap();
        assert_eq!(resp.status(), StatusCode::PARTIAL_CONTENT);
        let cr = resp
            .headers()
            .get("content-range")
            .and_then(|v| v.to_str().ok())
            .unwrap();
        assert_eq!(cr, format!("bytes 0-{}/{total}", MAX_LOCAL_CHUNK - 1));
        assert_eq!(resp.body().len() as u64, MAX_LOCAL_CHUNK);

        // 客户端明确给了小范围就照给，别被上限截断
        let resp = serve_local(file.to_str().unwrap(), Some("bytes=0-1023")).unwrap();
        assert_eq!(resp.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(resp.body().len(), 1024);

        std::fs::remove_file(&file).ok();
        std::fs::remove_dir(&dir).ok();
    }

    /// 设计稿要求：词形覆盖率不够就得补不规则映射表。
    /// 用真实词典把常见的「不规则变形」跑一遍，覆盖不住就直接红。
    /// 逐词注释的底线：拿真实词典跑一句话，每个词都得有中文简注
    #[test]
    fn every_token_gets_a_gloss() {
        let manifest = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let Some(root) = manifest.parent() else { return };
        let dict = Dictionary::load(&[root.to_path_buf()]);
        if !dict.status().loaded {
            return;
        }
        let vocab: HashMap<String, WordInfo> = HashMap::new();
        let cues = vec![Cue {
            start: 0,
            end: 2000,
            text: "We must abandon the plan.".to_string(),
            words: Vec::new(),
        }];
        let parsed = build_parsed(cues, &vocab, &dict);
        let tokens = &parsed.lines[0].tokens;
        assert_eq!(tokens.len(), 5, "分词结果不对：{tokens:?}");
        assert!(
            tokens.iter().any(|t| t.surface == "abandon" && t.gloss.contains("放弃")),
            "abandon 的简注不对：{tokens:?}"
        );
        assert!(
            tokens.iter().all(|t| !t.gloss.is_empty()),
            "有词没拿到简注：{:?}",
            tokens.iter().filter(|t| t.gloss.is_empty()).map(|t| &t.surface).collect::<Vec<_>>()
        );
    }

    #[test]
    fn real_dictionary_covers_irregular_forms() {
        let manifest = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let Some(root) = manifest.parent() else {
            return;
        };
        let dict = Dictionary::load(&[root.to_path_buf()]);
        if !dict.status().loaded {
            // 词典还没构建（npm run dict:build），跳过而不是误报
            return;
        }
        let cases = [
            ("running", "run"),
            ("went", "go"),
            ("better", "good"),
            ("children", "child"),
            ("studies", "study"),
            ("taught", "teach"),
            ("mice", "mouse"),
            ("written", "write"),
            ("abandoned", "abandon"),
        ];
        for (form, base) in cases {
            assert_eq!(
                dict.base_form(form),
                Some(base),
                "词形 {form} 没映射到 {base}，高亮会漏词"
            );
        }
    }

    /// 本地视频拖动进度条靠 Range，本地 m3u8 靠重写播放列表，两个都得真的能跑。
    #[test]
    fn serves_local_ranges_and_rewrites_manifest() {
        let dir = std::env::temp_dir().join(format!("ganci-ctx-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let seg = dir.join("seg1.ts");
        std::fs::write(&seg, b"0123456789").unwrap();
        let manifest = dir.join("index.m3u8");
        std::fs::write(&manifest, "#EXTM3U\n#EXT-X-VERSION:3\n#EXTINF:5,\nseg1.ts\n").unwrap();

        let resp = serve_local(manifest.to_str().unwrap(), None).unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let body = String::from_utf8_lossy(resp.body()).to_string();
        assert!(
            body.contains("gancimedia") && body.contains("seg1.ts"),
            "播放列表里的分片地址要改写成代理地址：{body}"
        );
        assert!(
            body.lines().all(|l| l.starts_with('#') || l.trim().is_empty() || l.contains("u=")),
            "相对路径没改写干净：{body}"
        );

        let resp = serve_local(seg.to_str().unwrap(), Some("bytes=2-5")).unwrap();
        assert_eq!(resp.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(resp.body().as_slice(), &b"2345"[..]);

        let resp = serve_local(seg.to_str().unwrap(), Some("bytes=100-200")).unwrap();
        assert_eq!(resp.status(), StatusCode::RANGE_NOT_SATISFIABLE);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
