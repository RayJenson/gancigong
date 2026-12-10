//! 逐词语境简注：按整句意思给每个单词一条最小中文释义。
//!
//! 和 `translate` 的区别：翻译是「一句 → 一句」，这里是「一句 + N 个词 → N 条短注」。
//! 关键在于**必须带整句**：`supporting the law enforcement` 里的 enforcement 是「执行」，
//! 单独看词库释义会是「实施/强制执行」，放进句子里才知道该取哪个义项。
//!
//! 缓存键 = 整句 + 单词（+ 模型身份）。同一个词在不同句子里意思可能不同，
//! 所以不能只按单词缓存；反过来同一句重复打开则一定命中，不会重复计费。

use crate::ai::ModelTarget;
use sha2::{Digest, Sha256};

/// 一批塞几句。每句带词表，12 句 ≈ 1.2k 输出 token，留足余量不撞 max_tokens
const GLOSS_BATCH: usize = 12;
/// 同时发几批
const GLOSS_CONCURRENCY: usize = 4;
/// 一条简注最多几个字，超了截断；模型偶尔会写成长释义
const GLOSS_MAX_CHARS: usize = 10;

const GLOSS_SYSTEM: &str = "你是英汉词典的编辑，任务是在**给定整句**的语境下，给句中每个英文单词标注最短的中文释义。\n\
用户输入是一个 JSON 数组，元素形如 {\"i\":0,\"s\":\"整句话\",\"w\":[\"word1\",\"word2\"]}。\n\
输出一个 JSON 数组，元素形如 {\"i\":0,\"g\":{\"word1\":\"释义\",\"word2\":\"释义\"}}。\n\
铁律：\n\
1. g 的键必须与 w 里的词**完全一致**（原样照抄，不要改大小写、不要加词形还原后的形式）；\n\
2. 释义必须贴合这句话里的实际含义，不要给通用词典的第一义项；\n\
3. 每条释义控制在 2–6 个汉字，名词/动词/形容词只写核心意思，不要词性标注、不要括号补充；\n\
4. 虚词（the / a / of / to / and 等）也要给，用「的」「那」「和」这类极短的功能词义；\n\
5. 只输出 JSON，不要解释，不要用代码块包裹。";

/// 一条简注请求
#[derive(Clone, Debug)]
pub struct GlossInput {
    /// 这一句的原文
    pub sentence: String,
    /// 这一句里要注的词（原样词形）
    pub words: Vec<String>,
}

pub struct GlossOutcome {
    /// 与入参一一对应；空 map 表示这一句没注成
    pub items: Vec<Vec<(String, String)>>,
    pub failed_batches: usize,
    pub error: Option<String>,
}

/// 缓存键：整句 + 单词 + 模型身份。换模型等于换释义风格，不能复用。
pub fn cache_hash(provider: &str, sentence: &str, word: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(provider.as_bytes());
    hasher.update(b"\n");
    hasher.update(sentence.trim().as_bytes());
    hasher.update(b"\n");
    hasher.update(word.trim().to_lowercase().as_bytes());
    let mut out = String::with_capacity(64);
    for byte in hasher.finalize() {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

/// 把模型给的释义压到 GLOSS_MAX_CHARS 以内，并去掉常见的多余包装
fn tidy(raw: &str) -> String {
    let mut text = raw.trim().to_string();
    // 模型偶尔会写「执行（名词）」或「v. 执行」，去掉词性与括号
    for prefix in ["n.", "v.", "vt.", "vi.", "adj.", "adv.", "prep.", "conj.", "pron."] {
        if let Some(rest) = text.strip_prefix(prefix) {
            text = rest.trim().to_string();
        }
    }
    if let Some(pos) = text.find('（') {
        text.truncate(pos);
    }
    if let Some(pos) = text.find('(') {
        text.truncate(pos);
    }
    let text = text.trim().trim_matches(['，', ',', '。', '.', '、']).to_string();
    if text.chars().count() > GLOSS_MAX_CHARS {
        let cut: String = text.chars().take(GLOSS_MAX_CHARS).collect();
        return format!("{cut}…");
    }
    text
}

/// 输出被 max_tokens 截断时，从半截 JSON 里捞出所有「完整的」{"i":..,"g":{..}}。
/// 一场 TED 有 250+ 句，一批的输出很容易撞上限，捞回来多少算多少，剩下的交给补译。
fn salvage_objects(body: &str) -> Vec<serde_json::Value> {
    let bytes = body.as_bytes();
    let mut out: Vec<serde_json::Value> = Vec::new();
    let mut search = 0usize;
    while let Some(found) = body[search..].find("\"i\"") {
        let at = search + found;
        search = at + 3;
        // 往前找这个对象自己的 '{'
        let mut start = None;
        for back in (0..at).rev() {
            match bytes[back] {
                b'{' => {
                    start = Some(back);
                    break;
                }
                b' ' | b'\n' | b'\r' | b'\t' | b',' => continue,
                _ => break,
            }
        }
        let Some(start) = start else { continue };
        // 从 '{' 起做括号配对（字符串内的括号不算）
        let mut depth = 0i32;
        let mut in_string = false;
        let mut escaped = false;
        let mut end = None;
        for (offset, ch) in body[start..].char_indices() {
            if in_string {
                if escaped {
                    escaped = false;
                } else if ch == '\\' {
                    escaped = true;
                } else if ch == '"' {
                    in_string = false;
                }
                continue;
            }
            match ch {
                '"' => in_string = true,
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        end = Some(start + offset + ch.len_utf8());
                        break;
                    }
                }
                _ => {}
            }
        }
        let Some(end) = end else {
            // 这个对象被截断了，后面的也不可能完整
            break;
        };
        if let Ok(value) = serde_json::from_str::<serde_json::Value>(&body[start..end]) {
            out.push(value);
        }
        search = end;
    }
    out
}

/// 解析模型输出，容忍三种形状：
/// - `[{"i":0,"g":{"word":"释义"}}]`（最常见）
/// - `{"items":[{"i":0,"g":{...}}]}`
/// - `[{"i":0,"g":[{"w":"word","z":"释义"}]}]`（有的模型把 map 写成数组）
fn parse_output(content: &str, sentences: &[GlossInput]) -> Vec<Vec<(String, String)>> {
    let body = content
        .trim()
        .trim_start_matches("```json")
        .trim_start_matches("```")
        .trim_end_matches("```")
        .trim();

    let mut out: Vec<Vec<(String, String)>> = vec![Vec::new(); sentences.len()];
    // 截断时可能找不到收尾括号，这时不要提前返回：交给 from_str 失败后走打捞。
    let json_text = match (body.find('{'), body.find('[')) {
        (Some(brace), Some(bracket)) if bracket < brace => match body.rfind(']') {
            Some(end) => &body[bracket..=end],
            None => body,
        },
        (Some(brace), _) => match body.rfind('}') {
            Some(end) => &body[brace..=end],
            None => body,
        },
        (None, Some(bracket)) => match body.rfind(']') {
            Some(end) => &body[bracket..=end],
            None => body,
        },
        (None, None) => return out,
    };

    let Ok(value) = serde_json::from_str::<serde_json::Value>(json_text) else {
        // 多半是撞了 max_tokens 被截断：把完整的对象捞回来，缺的交给上层补
        let salvaged = salvage_objects(body);
        if salvaged.is_empty() {
            return out;
        }
        for item in &salvaged {
            apply_item(item, sentences, &mut out);
        }
        return out;
    };
    let array = value
        .get("items")
        .and_then(|v| v.as_array())
        .or_else(|| value.as_array());
    let Some(array) = array else { return out };

    for item in array {
        apply_item(item, sentences, &mut out);
    }
    out
}

/// 把一条 `{"i":0,"g":{...}}` 归位到 out[i]，按入参词表顺序、纠正模型改动的大小写
fn apply_item(item: &serde_json::Value, sentences: &[GlossInput], out: &mut [Vec<(String, String)>]) {
    let Some(index) = item.get("i").and_then(|v| v.as_u64()).map(|v| v as usize) else {
        return;
    };
    if index >= sentences.len() {
        return;
    }
    let Some(g) = item.get("g") else { return };

    let mut pairs: Vec<(String, String)> = Vec::new();
    if let Some(map) = g.as_object() {
        for (word, value) in map {
            if let Some(text) = value.as_str() {
                let text = tidy(text);
                if !text.is_empty() {
                    pairs.push((word.clone(), text));
                }
            }
        }
    } else if let Some(list) = g.as_array() {
        for entry in list {
            let word = entry
                .get("w")
                .or_else(|| entry.get("word"))
                .and_then(|v| v.as_str());
            let text = entry
                .get("z")
                .or_else(|| entry.get("zh"))
                .or_else(|| entry.get("g"))
                .and_then(|v| v.as_str());
            if let (Some(word), Some(text)) = (word, text) {
                let text = tidy(text);
                if !text.is_empty() {
                    pairs.push((word.to_string(), text));
                }
            }
        }
    }
    if pairs.is_empty() {
        return;
    }
    // 按入参词表顺序归位，顺手纠正模型改过大小写/漏给的情况
    let wanted = &sentences[index].words;
    let mut ordered: Vec<(String, String)> = Vec::with_capacity(wanted.len());
    for word in wanted {
        let hit = pairs
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(word))
            .map(|(_, text)| text.clone());
        if let Some(text) = hit {
            ordered.push((word.clone(), text));
        }
    }
    out[index] = ordered;
}

fn user_content(chunk: &[GlossInput]) -> Result<String, String> {
    let items: Vec<serde_json::Value> = chunk
        .iter()
        .enumerate()
        .map(|(index, input)| {
            serde_json::json!({ "i": index, "s": input.sentence, "w": input.words })
        })
        .collect();
    serde_json::to_string(&items).map_err(|e| format!("组装请求失败：{e}"))
}

async fn call(target: &ModelTarget, chunk: &[GlossInput]) -> Result<String, String> {
    let user = user_content(chunk)?;
    crate::ai::chat(target, GLOSS_SYSTEM, &user, 4096).await
}

/// 一批：模型漏给的那几句单独再要一次，补不上就留空（那几句不显示简注）
async fn chunk_with(
    target: &ModelTarget,
    chunk: &[GlossInput],
    depth: u8,
) -> Result<Vec<Vec<(String, String)>>, String> {
    let content = match call(target, chunk).await {
        Ok(content) => content,
        Err(err) => {
            // 内容审核整批拒时，真正敏感的可能只有一两句，拆小能救回其余
            if depth < 2 && chunk.len() > 1 && (err.contains("敏感") || err.contains("审核")) {
                let size = if chunk.len() > 5 { 5 } else { 1 };
                let mut merged: Vec<Vec<(String, String)>> = Vec::with_capacity(chunk.len());
                for sub in chunk.chunks(size) {
                    match Box::pin(chunk_with(target, sub, depth + 1)).await {
                        Ok(part) => merged.extend(part),
                        Err(_) => merged.extend(vec![Vec::new(); sub.len()]),
                    }
                }
                if merged.iter().all(|item| item.is_empty()) {
                    return Err(err);
                }
                return Ok(merged);
            }
            return Err(err);
        }
    };

    let mut parsed = parse_output(&content, chunk);
    // 整批一条都没解析出来，多半是格式完全不对，直接报错让上层降级
    if parsed.iter().all(|item| item.is_empty()) {
        return Err("模型返回的简注格式无法解析".to_string());
    }

    // 漏掉的句子单独补，最多补 6 句，避免一句话不顺就发一堆请求
    let missing: Vec<usize> = parsed
        .iter()
        .enumerate()
        .filter(|(_, item)| item.is_empty())
        .map(|(index, _)| index)
        .take(6)
        .collect();
    if !missing.is_empty() {
        let mut set: tokio::task::JoinSet<(usize, Vec<(String, String)>)> =
            tokio::task::JoinSet::new();
        for index in missing {
            let single = vec![chunk[index].clone()];
            let target = target.clone();
            set.spawn(async move {
                let got = match call(&target, &single).await {
                    Ok(content) => parse_output(&content, &single)
                        .into_iter()
                        .next()
                        .unwrap_or_default(),
                    Err(_) => Vec::new(),
                };
                (index, got)
            });
        }
        while let Some(joined) = set.join_next().await {
            if let Ok((index, got)) = joined {
                if index < parsed.len() && !got.is_empty() {
                    parsed[index] = got;
                }
            }
        }
    }

    Ok(parsed)
}

/// 整集入口：分批 + 并发 + 部分失败降级
pub async fn gloss_batch(
    model: Option<&ModelTarget>,
    inputs: &[GlossInput],
) -> Result<GlossOutcome, String> {
    let Some(model) = model else {
        return Err("还没配模型：去设置的「模型配置」里添加服务商并勾选模型".into());
    };
    if inputs.is_empty() {
        return Ok(GlossOutcome {
            items: Vec::new(),
            failed_batches: 0,
            error: None,
        });
    }

    let chunks: Vec<Vec<GlossInput>> = inputs.chunks(GLOSS_BATCH).map(|c| c.to_vec()).collect();
    let mut set: tokio::task::JoinSet<(usize, Result<Vec<Vec<(String, String)>>, String>)> =
        tokio::task::JoinSet::new();
    let mut next = 0usize;
    let mut collected: Vec<(usize, Vec<Vec<(String, String)>>)> = Vec::new();
    let mut failed = 0usize;
    let mut first_error: Option<String> = None;

    while next < chunks.len() && set.len() < GLOSS_CONCURRENCY {
        let target = model.clone();
        let chunk = chunks[next].clone();
        let index = next;
        set.spawn(async move { (index, Box::pin(chunk_with(&target, &chunk, 0)).await) });
        next += 1;
    }

    while let Some(joined) = set.join_next().await {
        let (index, result) = joined.map_err(|e| format!("简注任务异常：{e}"))?;
        match result {
            Ok(part) => collected.push((index, part)),
            Err(err) => {
                failed += 1;
                first_error.get_or_insert(err);
                collected.push((index, vec![Vec::new(); chunks[index].len()]));
            }
        }
        if next < chunks.len() {
            let target = model.clone();
            let chunk = chunks[next].clone();
            let index = next;
            set.spawn(async move { (index, Box::pin(chunk_with(&target, &chunk, 0)).await) });
            next += 1;
        }
    }

    collected.sort_by_key(|(index, _)| *index);
    let mut items = Vec::with_capacity(inputs.len());
    for (_, part) in collected {
        items.extend(part);
    }
    Ok(GlossOutcome {
        items,
        failed_batches: failed,
        error: first_error,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(sentence: &str, words: &[&str]) -> GlossInput {
        GlossInput {
            sentence: sentence.into(),
            words: words.iter().map(|w| w.to_string()).collect(),
        }
    }

    #[test]
    fn cache_hash_separates_sentence_and_word() {
        // 同一个词在不同句子里必须分开缓存
        assert_ne!(
            cache_hash("m", "supporting the law enforcement", "enforcement"),
            cache_hash("m", "law enforcement officers", "enforcement")
        );
        // 词大小写不该造成重复缓存
        assert_eq!(
            cache_hash("m", "The Law", "Law"),
            cache_hash("m", "The Law", "law")
        );
        // 换模型必须换缓存
        assert_ne!(
            cache_hash("m1", "a b", "a"),
            cache_hash("m2", "a b", "a")
        );
    }

    #[test]
    fn tidy_strips_pos_and_clamps_length() {
        assert_eq!(tidy("n. 执行（法律）"), "执行");
        assert_eq!(tidy("  实施,  "), "实施");
        assert_eq!(tidy("强制执行法律法规的规定"), "强制执行法律法规的规…");
    }

    #[test]
    fn parses_map_output_in_input_order() {
        let inputs = vec![
            input("and military buildup against Maduro", &["military", "buildup", "against"]),
            input("that led to his capture", &["led", "capture"]),
        ];
        // 模型乱序 + 大小写不一致 + 漏一个词
        let body = r#"[{"i":1,"g":{"Capture":"抓捕","led":"导致"}},
                       {"i":0,"g":{"Buildup":"集结","military":"军事的","against":"针对"}}]"#;
        let parsed = parse_output(body, &inputs);
        assert_eq!(
            parsed[0],
            vec![
                ("military".to_string(), "军事的".to_string()),
                ("buildup".to_string(), "集结".to_string()),
                ("against".to_string(), "针对".to_string()),
            ]
        );
        assert_eq!(
            parsed[1],
            vec![
                ("led".to_string(), "导致".to_string()),
                ("capture".to_string(), "抓捕".to_string()),
            ]
        );
    }

    #[test]
    fn parses_array_style_output() {
        let inputs = vec![input("supporting the law enforcement", &["enforcement", "law"])];
        let body = r#"{"items":[{"i":0,"g":[{"w":"enforcement","z":"执行"},{"w":"law","z":"法律"}]}]}"#;
        let parsed = parse_output(body, &inputs);
        assert_eq!(
            parsed[0],
            vec![
                ("enforcement".to_string(), "执行".to_string()),
                ("law".to_string(), "法律".to_string()),
            ]
        );
    }

    #[test]
    fn salvages_truncated_output() {
        let inputs = vec![
            input("first sentence here", &["first", "sentence"]),
            input("second sentence here", &["second"]),
            input("third sentence here", &["third"]),
        ];
        // 第三个对象被 max_tokens 截断在字符串中间
        let truncated = r#"[{"i":0,"g":{"first":"第一","sentence":"句子"}},{"i":1,"g":{"second":"第二"}},{"i":2,"g":{"third":"第"#;
        let parsed = parse_output(truncated, &inputs);
        assert_eq!(parsed[0].len(), 2, "完整的对象要被捞回来");
        assert_eq!(parsed[1], vec![("second".to_string(), "第二".to_string())]);
        assert!(parsed[2].is_empty(), "被截断的那句留给上层补译");
    }

    #[test]
    fn tolerates_fenced_and_garbage() {
        let inputs = vec![input("what sparked this", &["sparked"])];
        let fenced = "```json\n[{\"i\":0,\"g\":{\"sparked\":\"引发\"}}]\n```\n以上。";
        assert_eq!(parse_output(fenced, &inputs)[0].len(), 1);
        assert!(parse_output("我拒绝输出 JSON", &inputs)[0].is_empty());
    }

    /// 真实调用的冒烟测试：需要 ZHIPU_KEY 环境变量
    ///
    /// 验证的核心是「按句取义」而不是查词典：
    /// enforcement 在句中是「执行」，led 在这里是「导致」而不是「领导」。
    #[test]
    #[ignore]
    fn live_gloss_follows_sentence_meaning() {
        let key = std::env::var("ZHIPU_KEY").unwrap_or_default();
        if key.is_empty() {
            return;
        }
        crate::install_crypto_provider();
        let model = ModelTarget {
            label: "智谱 GLM-4-Flash".into(),
            base_url: "https://open.bigmodel.cn/api/paas/v4".into(),
            api_key: key,
            model: "glm-4-flash".into(),
        };
        let inputs = vec![
            GlossInput {
                sentence: "supporting the law enforcement".into(),
                words: ["enforcement", "law", "supporting"]
                    .iter()
                    .map(|w| w.to_string())
                    .collect(),
            },
            GlossInput {
                sentence: "that led to his capture".into(),
                words: ["led", "capture", "that"].iter().map(|w| w.to_string()).collect(),
            },
        ];

        let out = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(gloss_batch(Some(&model), &inputs))
            .expect("真实调用失败");

        assert_eq!(out.items.len(), 2);
        for (index, item) in out.items.iter().enumerate() {
            println!("句 {index}: {item:?}");
            assert_eq!(
                item.len(),
                inputs[index].words.len(),
                "第 {index} 句有词没注上：{:?}",
                inputs[index].words
            );
            assert!(
                item.iter().all(|(_, text)| !text.trim().is_empty()),
                "第 {index} 句有空的简注"
            );
        }
        // enforcement 在「执法」语境下必须落到「执行/执法」附近，
        // 退化成字典第一义项说明提示词没起作用
        let enforcement = out.items[0]
            .iter()
            .find(|(word, _)| word == "enforcement")
            .map(|(_, text)| text.clone())
            .unwrap_or_default();
        assert!(
            enforcement.contains("执行") || enforcement.contains("执法") || enforcement.contains("实施"),
            "enforcement 的语境义不对：{enforcement}"
        );
    }
}