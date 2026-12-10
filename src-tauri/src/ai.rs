//! 模型配置：服务商（Base URL + Key）与它下面的若干模型。
//!
//! 拆成两层是因为用户的实际心智是「我买的是某家的 Key，能用这家的一堆模型」，
//! 而不是「一个 Key 配一个模型」。翻译设置里按服务商分组选，也是这个结构。

use crate::state::{lock, AppState};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;
use std::time::Duration;
use tauri::State;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct AiProvider {
    /// 新建时传 0
    pub id: i64,
    pub name: String,
    /// 形如 https://open.bigmodel.cn/api/paas/v4（不带 /chat/completions）
    pub base_url: String,
    pub api_key: String,
    pub created_at: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct AiModel {
    pub id: i64,
    pub provider_id: i64,
    /// 冗余给前端分组用，避免再查一次
    pub provider_name: String,
    /// 模型 id，比如 glm-4-flash
    pub model: String,
    pub enabled: bool,
    pub created_at: i64,
}

/// 真正发请求时用的完整目标
#[derive(Clone, Debug)]
pub struct ModelTarget {
    pub label: String,
    pub base_url: String,
    pub api_key: String,
    pub model: String,
}

fn row_to_provider(row: &rusqlite::Row<'_>) -> rusqlite::Result<AiProvider> {
    Ok(AiProvider {
        id: row.get(0)?,
        name: row.get(1)?,
        base_url: row.get(2)?,
        api_key: row.get(3)?,
        created_at: row.get(4)?,
    })
}

fn row_to_model(row: &rusqlite::Row<'_>) -> rusqlite::Result<AiModel> {
    Ok(AiModel {
        id: row.get(0)?,
        provider_id: row.get(1)?,
        provider_name: row.get(2)?,
        model: row.get(3)?,
        enabled: row.get::<_, i64>(4)? != 0,
        created_at: row.get(5)?,
    })
}

pub fn list_providers(conn: &Connection) -> Result<Vec<AiProvider>, String> {
    let mut stmt = conn
        .prepare("select id, name, base_url, api_key, created_at from ai_providers order by id asc")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], row_to_provider)
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| e.to_string())?);
    }
    Ok(out)
}

pub fn get_provider(conn: &Connection, id: i64) -> Result<Option<AiProvider>, String> {
    conn.query_row(
        "select id, name, base_url, api_key, created_at from ai_providers where id = ?1",
        [id],
        row_to_provider,
    )
    .map(Some)
    .or_else(|e| match e {
        rusqlite::Error::QueryReturnedNoRows => Ok(None),
        other => Err(other.to_string()),
    })
}

pub fn save_provider(conn: &Connection, provider: &AiProvider) -> Result<AiProvider, String> {
    let name = provider.name.trim();
    let base_url = provider.base_url.trim().trim_end_matches('/');
    if name.is_empty() {
        return Err("给这个服务商起个名字".into());
    }
    if !base_url.starts_with("http") {
        return Err("Base URL 要以 http(s):// 开头".into());
    }

    if provider.id > 0 {
        conn.execute(
            "update ai_providers set name = ?1, base_url = ?2, api_key = ?3 where id = ?4",
            rusqlite::params![name, base_url, provider.api_key.trim(), provider.id],
        )
        .map_err(|e| format!("保存服务商失败：{e}"))?;
        get_provider(conn, provider.id)?.ok_or_else(|| "服务商不存在".to_string())
    } else {
        conn.execute(
            "insert into ai_providers (name, base_url, api_key, created_at) values (?1, ?2, ?3, ?4)",
            rusqlite::params![name, base_url, provider.api_key.trim(), crate::util::now()],
        )
        .map_err(|e| format!("保存服务商失败：{e}"))?;
        let id = conn.last_insert_rowid();
        get_provider(conn, id)?.ok_or_else(|| "保存后读不回来".to_string())
    }
}

pub fn delete_provider(conn: &Connection, id: i64) -> Result<bool, String> {
    conn.execute("delete from ai_models where provider_id = ?1", [id])
        .map_err(|e| e.to_string())?;
    conn.execute("delete from ai_providers where id = ?1", [id])
        .map_err(|e| e.to_string())?;
    Ok(true)
}

pub fn list_models(conn: &Connection) -> Result<Vec<AiModel>, String> {
    let mut stmt = conn
        .prepare(
            "select m.id, m.provider_id, p.name, m.model, m.enabled, m.created_at
             from ai_models m join ai_providers p on p.id = m.provider_id
             order by p.id asc, m.id asc",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt.query_map([], row_to_model).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| e.to_string())?);
    }
    Ok(out)
}

pub fn list_models_of(conn: &Connection, provider_id: i64) -> Result<Vec<AiModel>, String> {
    Ok(list_models(conn)?
        .into_iter()
        .filter(|m| m.provider_id == provider_id)
        .collect())
}

/// 覆盖式保存某服务商的模型清单：不在列表里的删掉，新增的插进来
pub fn set_models(conn: &Connection, provider_id: i64, models: &[String]) -> Result<(), String> {
    if get_provider(conn, provider_id)?.is_none() {
        return Err("服务商不存在".into());
    }
    let existing = list_models_of(conn, provider_id)?;
    let wanted: Vec<String> = models
        .iter()
        .map(|m| m.trim().to_string())
        .filter(|m| !m.is_empty())
        .collect();

    for model in &existing {
        if !wanted.iter().any(|w| w == &model.model) {
            conn.execute("delete from ai_models where id = ?1", [model.id])
                .map_err(|e| e.to_string())?;
        }
    }
    for model in &wanted {
        if existing.iter().any(|e| &e.model == model) {
            continue;
        }
        conn.execute(
            "insert into ai_models (provider_id, model, enabled, created_at) values (?1, ?2, 1, ?3)",
            rusqlite::params![provider_id, model, crate::util::now()],
        )
        .map_err(|e| format!("保存模型失败：{e}"))?;
    }
    Ok(())
}

/// 组装真正发请求需要的信息（带上服务商的 base_url 和 key）
pub fn resolve_target(conn: &Connection, model_id: i64) -> Result<Option<ModelTarget>, String> {
    conn.query_row(
        "select p.name, p.base_url, p.api_key, m.model
         from ai_models m join ai_providers p on p.id = m.provider_id
         where m.id = ?1",
        [model_id],
        |row| {
            Ok(ModelTarget {
                label: row.get(0)?,
                base_url: row.get(1)?,
                api_key: row.get(2)?,
                model: row.get(3)?,
            })
        },
    )
    .map(Some)
    .or_else(|e| match e {
        rusqlite::Error::QueryReturnedNoRows => Ok(None),
        other => Err(other.to_string()),
    })
}

/// 第一个启用的模型，作为「没显式选」时的兜底
pub fn first_target(conn: &Connection) -> Result<Option<ModelTarget>, String> {
    let id: Option<i64> = conn
        .query_row(
            "select m.id from ai_models m join ai_providers p on p.id = m.provider_id
             where m.enabled = 1 order by m.id asc limit 1",
            [],
            |r| r.get(0),
        )
        .ok();
    match id {
        Some(id) => resolve_target(conn, id),
        None => Ok(None),
    }
}

fn client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .timeout(Duration::from_secs(90))
            .connect_timeout(Duration::from_secs(10))
            .no_proxy()
            .build()
            .unwrap_or_else(|_| reqwest::Client::new())
    })
}

/// 从服务商拉取可用模型列表（OpenAI 兼容的 GET /models）
pub async fn fetch_models(base_url: &str, api_key: &str) -> Result<Vec<String>, String> {
    if api_key.trim().is_empty() {
        return Err("先填 API Key，再拉取模型".into());
    }
    let url = format!("{}/models", base_url.trim().trim_end_matches('/'));
    let response = client()
        .get(&url)
        .header("Authorization", format!("Bearer {}", api_key.trim()))
        .send()
        .await
        .map_err(|e| format!("请求 {url} 失败：{e}"))?;

    let status = response.status();
    let text = response
        .text()
        .await
        .map_err(|e| format!("读取模型列表失败：{e}"))?;

    if !status.is_success() {
        let hint = match status.as_u16() {
            401 | 403 => "，检查 API Key",
            404 => "，这家可能不提供 /models 接口，可以手动填模型名",
            _ => "",
        };
        return Err(format!("拉取模型失败（HTTP {status}）{hint}"));
    }

    let value: serde_json::Value = serde_json::from_str(&text)
        .map_err(|_| "服务商返回的不是 JSON，可能不支持 /models".to_string())?;
    let array = value
        .get("data")
        .and_then(|v| v.as_array())
        .or_else(|| value.get("models").and_then(|v| v.as_array()))
        .or_else(|| value.as_array())
        .ok_or_else(|| "返回里没有模型列表，可能不支持 /models".to_string())?;

    let mut out: Vec<String> = Vec::new();
    for item in array {
        let id = item
            .get("id")
            .and_then(|v| v.as_str())
            .or_else(|| item.get("name").and_then(|v| v.as_str()))
            .or_else(|| item.as_str());
        if let Some(id) = id {
            let id = id.trim().to_string();
            if !id.is_empty() && !out.contains(&id) {
                out.push(id);
            }
        }
    }
    out.sort();
    if out.is_empty() {
        return Err("这家返回了空列表，可以手动填模型名".into());
    }
    Ok(out)
}

/// 调一次 chat/completions，返回正文
pub async fn chat(
    target: &ModelTarget,
    system: &str,
    user: &str,
    max_tokens: u32,
) -> Result<String, String> {
    if target.api_key.trim().is_empty() {
        return Err(format!("「{}」还没填 API Key", target.label));
    }
    let url = format!(
        "{}/chat/completions",
        target.base_url.trim().trim_end_matches('/')
    );
    let payload = serde_json::json!({
        "model": target.model,
        "messages": [
            { "role": "system", "content": system },
            { "role": "user", "content": user }
        ],
        "temperature": 0.3,
        "max_tokens": max_tokens,
        "stream": false
    })
    .to_string();

    let mut attempt = 0usize;
    loop {
        let sent = client()
            .post(&url)
            .header("Authorization", format!("Bearer {}", target.api_key.trim()))
            .header("Content-Type", "application/json")
            .body(payload.clone())
            .send()
            .await;

        let response = match sent {
            Ok(response) => response,
            Err(err) => {
                if attempt < 2 {
                    attempt += 1;
                    tokio::time::sleep(Duration::from_millis(1_200 * attempt as u64)).await;
                    continue;
                }
                return Err(format!("请求模型失败：{err}"));
            }
        };

        let status = response.status();
        let text = response
            .text()
            .await
            .map_err(|e| format!("读取模型响应失败：{e}"))?;

        if status.as_u16() == 429 && attempt < 2 {
            attempt += 1;
            tokio::time::sleep(Duration::from_millis(1_500 * attempt as u64)).await;
            continue;
        }

        let value: serde_json::Value = serde_json::from_str(&text)
            .map_err(|_| format!("模型返回了看不懂的内容（HTTP {status}）"))?;

        if let Some(error) = value.get("error") {
            let message = error
                .get("message")
                .and_then(|v| v.as_str())
                .unwrap_or("未知错误");
            let hint = match status.as_u16() {
                401 | 403 => "，检查 API Key 是否填对、有没有开通权限",
                404 => "，检查 Base URL 和模型名是否正确",
                429 => "，调用太频繁或额度用完",
                _ => "",
            };
            return Err(format!("{}：{message}{hint}", target.label));
        }

        return value
            .get("choices")
            .and_then(|c| c.get(0))
            .and_then(|c| c.get("message"))
            .and_then(|m| m.get("content"))
            .and_then(|c| c.as_str())
            .map(|s| s.to_string())
            .ok_or_else(|| "模型返回里没有正文".to_string());
    }
}

/* ------------------------------------------------------------------ *
 * IPC
 * ------------------------------------------------------------------ */

#[tauri::command]
pub fn ai_providers_list(state: State<'_, AppState>) -> Result<Vec<AiProvider>, String> {
    let conn = lock(&state.db);
    list_providers(&conn)
}

#[tauri::command(rename_all = "camelCase")]
pub fn ai_provider_save(
    state: State<'_, AppState>,
    id: i64,
    name: String,
    base_url: String,
    api_key: String,
) -> Result<AiProvider, String> {
    let conn = lock(&state.db);
    save_provider(
        &conn,
        &AiProvider {
            id,
            name,
            base_url,
            api_key,
            created_at: 0,
        },
    )
}

#[tauri::command(rename_all = "camelCase")]
pub fn ai_provider_delete(state: State<'_, AppState>, id: i64) -> Result<bool, String> {
    let conn = lock(&state.db);
    delete_provider(&conn, id)
}

#[tauri::command]
pub fn ai_models_list(state: State<'_, AppState>) -> Result<Vec<AiModel>, String> {
    let conn = lock(&state.db);
    list_models(&conn)
}

#[tauri::command(rename_all = "camelCase")]
pub fn ai_models_set(
    state: State<'_, AppState>,
    provider_id: i64,
    models: Vec<String>,
) -> Result<Vec<AiModel>, String> {
    let conn = lock(&state.db);
    set_models(&conn, provider_id, &models)?;
    list_models(&conn)
}

/// 用当前填的 Base URL / Key 拉取可选模型（不落库，先给用户挑）
#[tauri::command(rename_all = "camelCase")]
pub async fn ai_fetch_models(base_url: String, api_key: String) -> Result<Vec<String>, String> {
    fetch_models(&base_url, &api_key).await
}

/// 试一下某个已保存的模型能不能用
#[tauri::command(rename_all = "camelCase")]
pub async fn ai_model_test(state: State<'_, AppState>, id: i64) -> Result<String, String> {
    let target = {
        let conn = lock(&state.db);
        resolve_target(&conn, id)?.ok_or_else(|| "模型不存在".to_string())?
    };
    let reply = chat(&target, "你是连通性测试助手。", "只回复两个字：正常", 16).await?;
    Ok(reply.trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn memory_db() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "create table ai_providers (
               id integer primary key autoincrement,
               name text not null,
               base_url text not null,
               api_key text not null,
               created_at integer not null
             );
             create table ai_models (
               id integer primary key autoincrement,
               provider_id integer not null,
               model text not null,
               enabled integer not null default 1,
               created_at integer not null
             );",
        )
        .unwrap();
        conn
    }

    #[test]
    fn provider_then_models_roundtrip() {
        let conn = memory_db();
        let provider = save_provider(
            &conn,
            &AiProvider {
                id: 0,
                name: " 智谱 ".into(),
                base_url: "https://open.bigmodel.cn/api/paas/v4/".into(),
                api_key: " k ".into(),
                created_at: 0,
            },
        )
        .unwrap();
        assert_eq!(provider.name, "智谱");
        assert_eq!(provider.base_url, "https://open.bigmodel.cn/api/paas/v4");

        set_models(
            &conn,
            provider.id,
            &["glm-4-flash".into(), "glm-4.7-flash".into()],
        )
        .unwrap();
        let models = list_models(&conn).unwrap();
        assert_eq!(models.len(), 2);
        assert_eq!(models[0].provider_name, "智谱");

        // 覆盖式保存：去掉一个、留一个
        set_models(&conn, provider.id, &["glm-4-flash".into()]).unwrap();
        assert_eq!(list_models(&conn).unwrap().len(), 1);
    }

    #[test]
    fn resolve_target_joins_provider() {
        let conn = memory_db();
        let provider = save_provider(
            &conn,
            &AiProvider {
                id: 0,
                name: "测试".into(),
                base_url: "https://a.com/v1".into(),
                api_key: "secret".into(),
                created_at: 0,
            },
        )
        .unwrap();
        set_models(&conn, provider.id, &["m1".into()]).unwrap();
        let model = list_models(&conn).unwrap().remove(0);

        let target = resolve_target(&conn, model.id).unwrap().unwrap();
        assert_eq!(target.base_url, "https://a.com/v1");
        assert_eq!(target.api_key, "secret");
        assert_eq!(target.model, "m1");
    }

    #[test]
    fn delete_provider_removes_its_models() {
        let conn = memory_db();
        let provider = save_provider(
            &conn,
            &AiProvider {
                id: 0,
                name: "x".into(),
                base_url: "https://a.com/v1".into(),
                api_key: "k".into(),
                created_at: 0,
            },
        )
        .unwrap();
        set_models(&conn, provider.id, &["m1".into()]).unwrap();
        delete_provider(&conn, provider.id).unwrap();
        assert!(list_models(&conn).unwrap().is_empty());
    }

    #[test]
    fn rejects_incomplete_provider() {
        let conn = memory_db();
        let mut p = AiProvider {
            id: 0,
            name: "ok".into(),
            base_url: "https://a.com/v1".into(),
            api_key: String::new(),
            created_at: 0,
        };
        p.name = "  ".into();
        assert!(save_provider(&conn, &p).is_err());
        p.name = "ok".into();
        p.base_url = "a.com".into();
        assert!(save_provider(&conn, &p).is_err());
    }
}
