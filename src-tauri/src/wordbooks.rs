//! 随包发布的内置词书：resources/wordbooks/*.json.gz + manifest.json。
//! 首次启动（或版本升级）时自动写入 SQLite；已装过的词书跳过，绝不覆盖用户的自有词表。

use crate::dictionary::find_file;
use crate::models::LearnOrder;
use crate::words::{create_list, list_lists, set_list_order};
use flate2::read::GzDecoder;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::Value;
use std::io::Read;
use std::path::PathBuf;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ManifestBook {
    key: String,
    name: String,
    remark: String,
    tag: String,
    #[serde(default)]
    count: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    version: i64,
    books: Vec<ManifestBook>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawWord {
    term: String,
    #[serde(default)]
    phonetic: String,
    #[serde(default)]
    uk_phone: String,
    #[serde(default)]
    us_phone: String,
    #[serde(default)]
    meaning: String,
    #[serde(default)]
    example: String,
    #[serde(default)]
    sentences: Vec<Value>,
    #[serde(default)]
    exam_sentences: Vec<Value>,
    #[serde(default)]
    quizzes: Vec<Value>,
    #[serde(default)]
    synonyms: Vec<Value>,
    #[serde(default)]
    antonyms: Vec<Value>,
    #[serde(default)]
    rel_words: Vec<Value>,
    #[serde(default)]
    phrases: Vec<Value>,
    #[serde(default)]
    memory: String,
    #[serde(default)]
    source_word_id: String,
    #[serde(default)]
    book_id: String,
}

#[derive(Debug, Default)]
pub struct BundledReport {
    pub installed: Vec<String>,
    pub skipped: Vec<String>,
    pub words: usize,
}

const META_KEY: &str = "bundled_wordbooks_version";

fn json_text(v: &[Value]) -> String {
    serde_json::to_string(v).unwrap_or_else(|_| "[]".to_string())
}

/// 源数据里音标可能是 "ə; e" 这种多读音，只留第一个并剥掉 /[] 括号
fn clean_phonetic(raw: &str) -> String {
    let first = raw.split([';', '/']).next().unwrap_or("").trim();
    first.trim_matches(|c| c == '/' || c == '[' || c == ']').trim().to_string()
}

fn installed_version(conn: &Connection) -> Option<i64> {
    conn.query_row("select value from meta where key = ?1", [META_KEY], |r| r.get::<_, String>(0))
        .optional()
        .ok()
        .flatten()
        .and_then(|v| v.parse().ok())
}

fn mark_installed(conn: &Connection, version: i64) {
    let _ = conn.execute(
        "insert into meta (key, value) values (?1, ?2) on conflict(key) do update set value = excluded.value",
        params![META_KEY, version.to_string()],
    );
}

/// 启动调用：幂等安装内置词书。词书版本不变时立即返回。
pub fn ensure_bundled(
    conn: &Connection,
    dict: &crate::dictionary::Dictionary,
    dirs: &[PathBuf],
) -> Result<BundledReport, String> {
    let mut report = BundledReport::default();
    let Some(manifest_path) = find_file(dirs, "resources/wordbooks/manifest.json") else {
        return Ok(report); // 开发态没构建词书资源也不影响启动
    };
    let bytes = std::fs::read(&manifest_path).map_err(|e| format!("读内置词书清单失败：{e}"))?;
    let manifest: Manifest = serde_json::from_slice(&bytes)
        .map_err(|e| format!("解析内置词书清单失败：{e}"))?;
    if installed_version(conn) == Some(manifest.version) {
        return Ok(report);
    }

    let existing_names: std::collections::HashSet<String> = list_lists(conn)
        .map(|ls| ls.into_iter().map(|l| l.name).collect())
        .unwrap_or_default();

    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    for book in &manifest.books {
        if existing_names.contains(&book.name) {
            report.skipped.push(book.name.clone());
            continue;
        }
        let gz_rel = format!("resources/wordbooks/{}.json.gz", book.key);
        let Some(gz_path) = find_file(dirs, &gz_rel) else {
            report.skipped.push(format!("{}（缺少 {gz_rel}）", book.name));
            continue;
        };
        let raw = std::fs::read(&gz_path).map_err(|e| format!("读 {} 失败：{e}", book.name))?;
        let mut decoder = GzDecoder::new(&raw[..]);
        let mut plain = String::new();
        decoder.read_to_string(&mut plain).map_err(|e| format!("解压 {} 失败：{e}", book.name))?;
        let words: Vec<RawWord> = serde_json::from_str(&plain)
            .map_err(|e| format!("解析 {} 失败：{e}", book.name))?;

        let list_id = create_list(&tx, &book.name, &book.remark)?;
        // 用户要「正序」：背词顺序固定按字母，不跟随全局的随机/创建顺序
        set_list_order(&tx, list_id, Some(LearnOrder::Term))?;

        let mut ins_word = tx
            .prepare(
                "insert into words (list_id, term, phonetic, meaning, example, tags, need_meaning, created_at)
                 values (?1, ?2, ?3, ?4, ?5, ?6, 0, ?7)",
            )
            .map_err(|e| e.to_string())?;
        let mut ins_detail = tx
            .prepare(
                "insert into word_details
                 (word_id, source, book_key, source_word_id, book_id, uk_phone, us_phone,
                  examples, exam_sentences, quizzes, synonyms, antonyms, rel_words, phrases, memory, extra_json)
                 values (?1, 'kylebing-full', ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, '{}')",
            )
            .map_err(|e| e.to_string())?;
        let now = crate::util::now();

        for w in &words {
            let term = w.term.trim().to_lowercase();
            if term.is_empty() {
                continue;
            }
            let mut phonetic = clean_phonetic(&w.phonetic);
            if phonetic.is_empty() {
                // 源库缺音标的词用离线词典补，补不到就留空
                if let Some(hit) = dict.lookup(&term) {
                    phonetic = clean_phonetic(&hit.phonetic);
                }
            }
            let meaning = w.meaning.trim();
            let example = if w.example.trim().is_empty() {
                w.sentences
                    .first()
                    .and_then(|s| s.get("en").and_then(Value::as_str))
                    .unwrap_or("")
                    .to_string()
            } else {
                w.example.trim().to_string()
            };
            ins_word
                .execute(params![list_id, term, phonetic, meaning, example, book.tag, now])
                .map_err(|e| format!("写入 {} 失败：{e}", w.term))?;
            let word_id = tx.last_insert_rowid();
            ins_detail
                .execute(params![
                    word_id,
                    book.key,
                    w.source_word_id,
                    w.book_id,
                    clean_phonetic(&w.uk_phone),
                    clean_phonetic(&w.us_phone),
                    json_text(&w.sentences),
                    json_text(&w.exam_sentences),
                    json_text(&w.quizzes),
                    json_text(&w.synonyms),
                    json_text(&w.antonyms),
                    json_text(&w.rel_words),
                    json_text(&w.phrases),
                    w.memory.trim(),
                ])
                .map_err(|e| format!("写入 {} 详情失败：{e}", w.term))?;
            report.words += 1;
        }
        let installed_here = words.len();
        report.installed.push(format!("{}（{installed_here} 词 / 清单 {}）", book.name, book.count));
    }
    mark_installed(&tx, manifest.version);
    tx.commit().map_err(|e| e.to_string())?;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::{clean_phonetic, ensure_bundled};
    use crate::dictionary::Dictionary;
    use std::path::PathBuf;

    #[test]
    fn phonetic_keeps_first_variant() {
        assert_eq!(clean_phonetic("ə; e"), "ə");
        assert_eq!(clean_phonetic("/ˈæpl/"), "ˈæpl");
        assert_eq!(clean_phonetic("[əˈbɪlɪti]"), "əˈbɪlɪti");
        assert_eq!(clean_phonetic(""), "");
    }

    /// 用临时目录跑一次完整安装：六本书都要进库、详情行对齐、正序、重复调用不再装
    #[test]
    fn install_bundled_books_into_temp_db() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf();
        let dir = std::env::temp_dir().join(format!("ganci-wordbooks-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let conn = crate::db::init(&dir).expect("临时库初始化失败");
        let dict = Dictionary::empty();

        let first = ensure_bundled(&conn, &dict, &[root.clone()]).expect("首次安装失败");
        assert_eq!(first.installed.len(), 6, "应装六本：{first:?}");
        assert!(first.words > 25000, "词条数异常：{}", first.words);

        let lists: i64 = conn.query_row("select count(*) from lists", [], |r| r.get(0)).unwrap();
        assert_eq!(lists, 7); // 6 本内置 + 1 本默认「我的词库」

        let word_count: i64 = conn.query_row("select count(*) from words", [], |r| r.get(0)).unwrap();
        let detail_count: i64 = conn
            .query_row("select count(*) from word_details", [], |r| r.get(0))
            .unwrap();
        assert_eq!(word_count, detail_count, "每个词都要有详情行");

        let orders: Vec<String> = conn
            .prepare("select learn_order from lists where name in ('初中词汇','高中词汇','英语四级','英语六级','考研英语','托福词汇') order by id")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .filter_map(|r| r.ok())
            .collect();
        assert!(orders.iter().all(|o| o == "term"), "内置词书必须正序：{orders:?}");

        let second = ensure_bundled(&conn, &dict, &[root]).expect("重复安装失败");
        assert!(second.installed.is_empty(), "版本没变不该重装");
        let after: i64 = conn.query_row("select count(*) from words", [], |r| r.get(0)).unwrap();
        assert_eq!(after, word_count, "重复安装不能产生新词");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
