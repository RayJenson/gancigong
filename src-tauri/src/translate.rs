//! 整句翻译：用用户配置的大模型把字幕翻成中文。
//!
//! 这里只负责「批量 + 补译 + 解析」，具体是哪家模型由 `ai` 模块给出。
//! 两个硬约束：模型会漏条、输出可能被 max_tokens 截断，所以解析要能容错，
//! 缺的那几条单独补，补不上就留空，不要因此让整集失败。

use crate::ai::ModelTarget;
use sha2::{Digest, Sha256};

/// 一批塞多少句。实测 20 条仍能逐条对齐
const MODEL_BATCH: usize = 20;
/// 同时发几批。实测 4 路并发不触发限流
const MODEL_CONCURRENCY: usize = 4;
/// 一批里最多单独补译几条
const MODEL_MAX_PATCH: usize = 6;

const TRANSLATE_SYSTEM: &str = "你是专业的英译中字幕译者。用户会给一个 JSON 数组，元素形如 {\"i\":0,\"en\":\"原文\"}，\n\
它们是同一段视频里连续的英文字幕。\n\
输出一个 JSON 数组，元素形如 {\"i\":0,\"z\":\"译文\"}，i 原样带回，条数必须与输入完全一致。\n\
铁律：\n\
1. 不许合并相邻句子，不许省略；\n\
2. 即使原文只有一个词、一个语气词或一个破折号，也要单独给出译文；\n\
3. 只输出 JSON，不要解释，不要用代码块包裹。";

/// 一批翻译的结果。允许「部分成功」：某几批被拦或超时，
/// 不应该让整集都看不了。
pub struct TranslateOutcome {
    /// 与入参一一对应；空串表示这一句没翻成
    pub texts: Vec<String>,
    /// 失败的分批数
    pub failed_batches: usize,
    /// 第一条失败原因，给用户看
    pub error: Option<String>,
}

/// 是否具备调用条件
pub fn is_configured(model: Option<&ModelTarget>) -> bool {
    match model {
        Some(model) => !model.api_key.trim().is_empty() && !model.model.trim().is_empty(),
        None => false,
    }
}

/// 缓存键：按「模型身份 + 原文」算。换模型等于换译文风格，绝不能复用。
pub fn cache_hash(provider: &str, text: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(provider.as_bytes());
    hasher.update(b"\n");
    hasher.update(text.trim().as_bytes());
    let mut out = String::with_capacity(64);
    for byte in hasher.finalize() {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

/// 把厂商的错误翻译成人话：内容审核被拦需要给用户明确出路
fn friendly_error(raw: &str) -> String {
    if raw.contains("敏感") || raw.contains("不安全") || raw.contains("审核") {
        "这段内容被模型的内容审核拦下了，可以换一个模型或跳过这一集".to_string()
    } else if raw.contains("429") || raw.contains("频繁") {
        "调用太频繁或额度用完，稍后重试".to_string()
    } else {
        raw.to_string()
    }
}

/* ------------------------------------------------------------------ *
 * 解析模型输出
 * ------------------------------------------------------------------ */

/// 输出被截断时，从半截 JSON 里捞出所有「完整的」{i, z} 对。
fn salvage_items(body: &str) -> Vec<(usize, String)> {
    let mut out: Vec<(usize, String)> = Vec::new();
    let mut rest = body;
    while let Some(pos) = rest.find("\"i\"") {
        rest = &rest[pos + 3..];
        let digits: String = rest
            .trim_start_matches([':', ' ', '\n', '\r', '\t'])
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .collect();
        let Ok(id) = digits.parse::<usize>() else { continue };

        let Some(zpos) = rest.find("\"z\"") else { break };
        let after = rest[zpos + 3..].trim_start_matches([':', ' ', '\n', '\r', '\t']);
        if !after.starts_with('"') {
            rest = &rest[zpos + 3..];
            continue;
        }
        if let Some(text) = parse_json_string(after) {
            out.push((id, text));
        }
        rest = after;
    }
    out
}

/// 从字符串字面量（必须以 " 开头）里取值；没闭合就返回 None
fn parse_json_string(input: &str) -> Option<String> {
    let mut chars = input.char_indices();
    let (_, first) = chars.next()?;
    if first != '"' {
        return None;
    }
    let mut escaped = false;
    for (index, ch) in chars {
        if escaped {
            escaped = false;
            continue;
        }
        match ch {
            '\\' => escaped = true,
            '"' => return serde_json::from_str::<String>(&input[..=index]).ok(),
            _ => {}
        }
    }
    None
}

/// 按 id 归位；模型偶尔从 1 开始编号，这里顺手纠正
fn fill_by_id(items: &[serde_json::Value], expected: usize) -> Vec<Option<String>> {
    let mut slots: Vec<Option<String>> = vec![None; expected];
    let mut pairs: Vec<(usize, String)> = Vec::new();
    let mut max_id = 0usize;

    for item in items {
        let Some(id) = item.get("i").and_then(|v| v.as_u64()) else { continue };
        let text = item
            .get("z")
            .or_else(|| item.get("zh"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        if text.is_empty() {
            continue;
        }
        let id = id as usize;
        max_id = max_id.max(id);
        pairs.push((id, text));
    }

    let one_based = max_id == expected && !pairs.iter().any(|(id, _)| *id == 0);
    for (id, text) in pairs {
        let slot = if one_based { id.saturating_sub(1) } else { id };
        if slot < expected {
            slots[slot] = Some(text);
        }
    }
    slots
}

/// 解析模型输出，兼容三种形状，缺条的位置返回 None 交给补译：
/// - `[{"i":0,"z":"译文"}]`（最常见）
/// - `{"items":[{"i":0,"z":"译文"}]}`
/// - `{"translations":["译文"]}` 或裸字符串数组
fn parse_model_output(content: &str, expected: usize) -> Result<Vec<Option<String>>, String> {
    let body = content
        .trim()
        .trim_start_matches("```json")
        .trim_start_matches("```")
        .trim_end_matches("```")
        .trim();

    let json_text = match (body.find('{'), body.find('[')) {
        (Some(brace), Some(bracket)) if bracket < brace => {
            &body[bracket..=body.rfind(']').ok_or("模型返回的 JSON 不完整")?]
        }
        (Some(brace), _) => &body[brace..=body.rfind('}').ok_or("模型返回的 JSON 不完整")?],
        (None, Some(bracket)) => &body[bracket..=body.rfind(']').ok_or("模型返回的 JSON 不完整")?],
        (None, None) => return Err("模型没按要求返回 JSON".to_string()),
    };

    let slots: Vec<Option<String>> = vec![None; expected];
    let value: serde_json::Value = match serde_json::from_str(json_text) {
        Ok(value) => value,
        Err(err) => {
            // 大概率是撞了 max_tokens 被截断：捞完整的，缺的交给补译
            let salvaged = salvage_items(body);
            if salvaged.is_empty() {
                return Err(format!("解析模型输出失败：{err}"));
            }
            let mut slots = slots;
            for (id, text) in salvaged {
                if id < expected {
                    slots[id] = Some(text);
                }
            }
            return Ok(slots);
        }
    };

    if let Some(items) = value.get("items").and_then(|v| v.as_array()) {
        return Ok(fill_by_id(items, expected));
    }

    if let Some(array) = value.as_array() {
        // 模型实际最常返回的是裸数组 [{i,z}]，不是 items 包裹
        if array.iter().any(|item| item.is_object()) {
            return Ok(fill_by_id(array, expected));
        }
        let mut slots = slots;
        for (index, item) in array.iter().take(expected).enumerate() {
            let text = item.as_str().unwrap_or("").trim();
            if !text.is_empty() {
                slots[index] = Some(text.to_string());
            }
        }
        return Ok(slots);
    }

    if let Some(array) = value.get("translations").and_then(|v| v.as_array()) {
        let mut slots = slots;
        for (index, item) in array.iter().take(expected).enumerate() {
            let text = item.as_str().unwrap_or("").trim();
            if !text.is_empty() {
                slots[index] = Some(text.to_string());
            }
        }
        return Ok(slots);
    }

    Err("模型返回里没有可用的译文".to_string())
}

/* ------------------------------------------------------------------ *
 * 批量翻译
 * ------------------------------------------------------------------ */

/// 把一批句子包成给模型看的 JSON 数组
fn model_user_content(chunk: &[String]) -> Result<String, String> {
    let items: Vec<serde_json::Value> = chunk
        .iter()
        .enumerate()
        .map(|(index, text)| serde_json::json!({ "i": index, "en": text }))
        .collect();
    serde_json::to_string(&items).map_err(|e| format!("组装请求失败：{e}"))
}

async fn model_call(target: &ModelTarget, chunk: &[String]) -> Result<String, String> {
    let user = model_user_content(chunk)?;
    crate::ai::chat(target, TRANSLATE_SYSTEM, &user, 4096).await
}

/// 译一批。模型偶尔会合并/漏掉短句，缺哪条就单独补译哪条，
/// 补不上的留空（那一句不显示译文），不要因此让整集失败。
async fn model_chunk(target: &ModelTarget, chunk: &[String]) -> Result<Vec<String>, String> {
    Box::pin(model_chunk_with(target, chunk, 0)).await
}

/// depth 用来限制「被审核拦下就拆小」的递归层数
fn model_chunk_with<'a>(
    target: &'a ModelTarget,
    chunk: &'a [String],
    depth: u8,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<Vec<String>, String>> + Send + 'a>> {
    Box::pin(async move {
        let content = match model_call(target, chunk).await {
            Ok(content) => content,
            Err(err) => {
                // 内容审核是整批拒的，但真正敏感的往往只有一两句。
                // 拆成 5 条一组重试，能把其余句子救回来。
                if depth < 2 && (err.contains("敏感") || err.contains("审核")) && chunk.len() > 1 {
                    let size = if chunk.len() > 5 { 5 } else { 1 };
                    let mut out: Vec<String> = Vec::with_capacity(chunk.len());
                    for sub in chunk.chunks(size) {
                        match model_chunk_with(target, sub, depth + 1).await {
                            Ok(part) => out.extend(part),
                            Err(_) => out.extend(std::iter::repeat_n(String::new(), sub.len())),
                        }
                    }
                    if out.iter().all(|text| text.trim().is_empty()) {
                        return Err(err);
                    }
                    return Ok(out);
                }
                return Err(err);
            }
        };

        let mut slots = parse_model_output(&content, chunk.len())?;

        let missing: Vec<usize> = slots
            .iter()
            .enumerate()
            .filter(|(_, value)| value.is_none())
            .map(|(index, _)| index)
            .collect();

        if !missing.is_empty() {
            let targets: Vec<usize> = missing.into_iter().take(MODEL_MAX_PATCH).collect();
            let mut set: tokio::task::JoinSet<(usize, Option<String>)> =
                tokio::task::JoinSet::new();
            for index in targets {
                let single = vec![chunk[index].clone()];
                let target = target.clone();
                set.spawn(async move {
                    let text = match model_call(&target, &single).await {
                        Ok(content) => parse_model_output(&content, 1)
                            .ok()
                            .and_then(|mut slots| slots.pop().flatten()),
                        Err(_) => None,
                    };
                    (index, text)
                });
            }
            while let Some(joined) = set.join_next().await {
                if let Ok((index, Some(text))) = joined {
                    if index < slots.len() {
                        slots[index] = Some(text);
                    }
                }
            }
        }

        Ok(slots
            .into_iter()
            .map(|value| value.unwrap_or_default())
            .collect())
    })
}

/// 整集翻译入口：分批 + 并发 + 失败降级
pub async fn translate_batch(
    model: Option<&ModelTarget>,
    texts: &[String],
) -> Result<TranslateOutcome, String> {
    let Some(model) = model else {
        return Err("还没配模型：去设置的「模型配置」里添加服务商并勾选模型".into());
    };

    let chunks: Vec<Vec<String>> = texts.chunks(MODEL_BATCH).map(|c| c.to_vec()).collect();
    let mut set: tokio::task::JoinSet<(usize, Result<Vec<String>, String>)> =
        tokio::task::JoinSet::new();
    let mut next = 0usize;
    let mut collected: Vec<(usize, Vec<String>)> = Vec::new();
    let mut failed = 0usize;
    let mut first_error: Option<String> = None;

    while next < chunks.len() && set.len() < MODEL_CONCURRENCY {
        let target = model.clone();
        let chunk = chunks[next].clone();
        let index = next;
        set.spawn(async move { (index, model_chunk(&target, &chunk).await) });
        next += 1;
    }

    while let Some(joined) = set.join_next().await {
        let (index, result) = joined.map_err(|e| format!("翻译任务异常：{e}"))?;
        match result {
            Ok(part) => collected.push((index, part)),
            Err(err) => {
                // 某一批被内容审核拦下，不该拖累整集
                failed += 1;
                first_error.get_or_insert_with(|| friendly_error(&err));
                collected.push((index, vec![String::new(); chunks[index].len()]));
            }
        }
        if next < chunks.len() {
            let target = model.clone();
            let chunk = chunks[next].clone();
            let index = next;
            set.spawn(async move { (index, model_chunk(&target, &chunk).await) });
            next += 1;
        }
    }

    collected.sort_by_key(|(index, _)| *index);
    let mut out = Vec::with_capacity(texts.len());
    for (_, part) in collected {
        out.extend(part);
    }
    Ok(TranslateOutcome {
        texts: out,
        failed_batches: failed,
        error: first_error,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_model(key: &str) -> ModelTarget {
        ModelTarget {
            label: "测试模型".into(),
            base_url: "https://example.com/v1".into(),
            api_key: key.into(),
            model: "test-model".into(),
        }
    }

    #[test]
    fn readiness_requires_key_and_model() {
        assert!(!is_configured(None));
        assert!(!is_configured(Some(&sample_model(""))));
        assert!(is_configured(Some(&sample_model("key"))));
    }

    #[test]
    fn cache_hash_ignores_surrounding_spaces() {
        assert_eq!(cache_hash("m1", "  hello  "), cache_hash("m1", "hello"));
        assert_ne!(cache_hash("m1", "hello"), cache_hash("m1", "Hello"));
        // 换模型必须换缓存，否则会复用另一家的译文
        assert_ne!(cache_hash("m1", "hello"), cache_hash("m2", "hello"));
    }

    #[test]
    fn user_content_is_numbered_json() {
        let chunk = vec!["Hello.".to_string(), "How are you?".to_string()];
        let raw = model_user_content(&chunk).unwrap();
        let parsed: Vec<serde_json::Value> = serde_json::from_str(&raw).unwrap();
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[1]["i"], 1);
        assert_eq!(parsed[1]["en"], "How are you?");
        assert!(TRANSLATE_SYSTEM.contains("\"i\"") && TRANSLATE_SYSTEM.contains("\"z\""));
    }

    #[test]
    fn parses_model_output_leniently() {
        let items = r#"{"items":[{"i":1,"z":"第二句"},{"i":0,"z":"第一句"}]}"#;
        let slots = parse_model_output(items, 2).unwrap();
        assert_eq!(slots, vec![Some("第一句".into()), Some("第二句".into())]);

        let one_based = r#"{"items":[{"i":1,"z":"甲"},{"i":2,"z":"乙"}]}"#;
        let slots = parse_model_output(one_based, 2).unwrap();
        assert_eq!(slots, vec![Some("甲".into()), Some("乙".into())]);

        let legacy = r#"{"translations": ["甲", "乙"]}"#;
        let slots = parse_model_output(legacy, 2).unwrap();
        assert_eq!(slots, vec![Some("甲".into()), Some("乙".into())]);

        let fenced = "```json\n{\"translations\": [\"甲\"]}\n```\n以上。";
        assert_eq!(
            parse_model_output(fenced, 1).unwrap(),
            vec![Some("甲".into())]
        );
    }

    #[test]
    fn parses_bare_array_of_objects() {
        let body = r#"[{"i":0,"z":"四个月前，"},{"i":1,"z":"我的房子被突袭。"}]"#;
        let slots = parse_model_output(body, 2).unwrap();
        assert_eq!(
            slots,
            vec![
                Some("四个月前，".to_string()),
                Some("我的房子被突袭。".to_string())
            ]
        );

        let partial = r#"[{"i":0,"z":"甲"},{"i":2,"z":"丙"}]"#;
        let slots = parse_model_output(partial, 4).unwrap();
        assert_eq!(slots[0], Some("甲".to_string()));
        assert_eq!(slots[1], None);
        assert_eq!(slots[2], Some("丙".to_string()));
        assert_eq!(slots[3], None);
    }

    #[test]
    fn salvages_truncated_output() {
        let truncated = r#"{"items":[{"i":0,"z":"第一句"},{"i":1,"z":"第二句"},{"i":2,"z":"第三"#;
        let slots = parse_model_output(truncated, 4).unwrap();
        assert_eq!(slots[0], Some("第一句".into()));
        assert_eq!(slots[1], Some("第二句".into()));
        assert_eq!(slots[2], None);
        assert_eq!(slots[3], None);
    }

    #[test]
    fn json_string_handles_escapes() {
        assert_eq!(parse_json_string(r#""你好""#), Some("你好".to_string()));
        assert_eq!(
            parse_json_string(r#""他说\"走\"""#),
            Some("他说\"走\"".to_string())
        );
        assert_eq!(parse_json_string(r#""没闭合"#), None);
        assert_eq!(parse_json_string("not a string"), None);
    }

    #[test]
    fn rejects_garbage_output() {
        assert!(parse_model_output("我拒绝输出 JSON", 2).is_err());
        assert!(parse_model_output(r#"{"foo": 1}"#, 2).is_err());
    }

    /// 真实调用的冒烟测试：需要 ZHIPU_KEY 环境变量
    #[test]
    #[ignore]
    fn live_model_end_to_end() {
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
        let texts: Vec<String> = (0..45)
            .map(|i| format!("This is subtitle line number {i}, and it must be translated."))
            .collect();

        let started = std::time::Instant::now();
        let out = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(translate_batch(Some(&model), &texts))
            .expect("真实调用失败")
            .texts;

        let filled = out.iter().filter(|t| !t.trim().is_empty()).count();
        println!(
            "耗时 {:?}，共 {} 条，成功 {} 条",
            started.elapsed(),
            out.len(),
            filled
        );
        assert_eq!(out.len(), texts.len());
        assert!(filled >= texts.len() - 2, "空条太多：{filled}/{}", texts.len());
    }
}
