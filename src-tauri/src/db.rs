use rusqlite::{Connection, OptionalExtension};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub const SCHEMA_VERSION: i64 = 17;

const SCHEMA: &str = r#"
create table if not exists meta (
  key text primary key,
  value text not null
);
create table if not exists lists (
  id integer primary key autoincrement,
  name text not null unique,
  remark text not null default '',
  created_at integer not null,
  -- 这本词书专属的背词顺序：null = 跟随全局设置
  learn_order text
);
create table if not exists units (
  id integer primary key autoincrement,
  list_id integer not null references lists(id) on delete cascade,
  name text not null,
  position integer not null default 0,
  created_at integer not null,
  unique (list_id, name)
);
create index if not exists idx_units_list on units (list_id);
create table if not exists words (
  id integer primary key autoincrement,
  list_id integer not null references lists(id) on delete cascade,
  unit_id integer references units(id) on delete set null,
  term text not null,
  phonetic text not null default '',
  meaning text not null default '',
  example text not null default '',
  tags text not null default '',
  need_meaning integer not null default 0,
  created_at integer not null,
  unique (list_id, term)
);
create index if not exists idx_words_term on words (term);
create index if not exists idx_words_need_meaning on words (need_meaning);
-- v17 自带词书的扩展信息：一个词条一行，各类内容按 JSON 存，后续加字段不必再改表
create table if not exists word_details (
  word_id integer primary key references words(id) on delete cascade,
  source text not null default '',
  book_key text not null default '',
  source_word_id text not null default '',
  book_id text not null default '',
  uk_phone text not null default '',
  us_phone text not null default '',
  examples text not null default '[]',
  exam_sentences text not null default '[]',
  quizzes text not null default '[]',
  synonyms text not null default '[]',
  antonyms text not null default '[]',
  rel_words text not null default '[]',
  phrases text not null default '[]',
  memory text not null default '',
  extra_json text not null default '{}'
);
create table if not exists word_states (
  word_id integer primary key references words(id) on delete cascade,
  interval_days integer not null default 0,
  interval_minutes integer not null default 0,
  due_at integer,
  reps integer not null default 0,
  lapses integer not null default 0,
  last_rating integer,
  last_reviewed_at integer,
  learned_at integer not null default 0
);
create index if not exists idx_states_due on word_states (due_at);
create table if not exists rounds (
  id integer primary key autoincrement,
  planned_at integer not null,
  started_at integer,
  finished_at integer,
  mode text not null,
  lock_level text not null default 'app',
  planned_count integer not null default 0,
  rated_count integer not null default 0,
  status text not null default 'open'
);
create index if not exists idx_rounds_planned on rounds (planned_at);
create table if not exists round_items (
  id integer primary key autoincrement,
  round_id integer not null references rounds(id) on delete cascade,
  word_id integer not null references words(id) on delete cascade,
  position integer not null,
  rating integer,
  shown_at integer not null,
  rated_at integer
);
create index if not exists idx_items_round on round_items (round_id);
create index if not exists idx_items_word on round_items (word_id);
create table if not exists daily_wrongs (
  day text not null,
  word_id integer not null references words(id) on delete cascade,
  created_at integer not null,
  primary key (day, word_id)
);
create index if not exists idx_daily_wrongs_day on daily_wrongs (day);
create table if not exists wrong_book (
  word_id integer primary key references words(id) on delete cascade,
  first_wrong_at integer not null,
  last_wrong_at integer not null
);
create index if not exists idx_wrong_book_last on wrong_book (last_wrong_at);
create table if not exists delay_slots (
  day text primary key,
  used integer not null default 0,
  quota integer not null
);
create table if not exists settings (
  key text primary key,
  value_json text not null
);
create table if not exists learn_progress (
  scope text primary key,
  payload text not null,
  updated_at integer not null
);
create table if not exists events (
  id integer primary key autoincrement,
  kind text not null,
  detail_json text,
  at integer not null
);
create index if not exists idx_events_at on events (at);
-- 语境学习：一条材料 = 一个视频（或纯字幕）+ 一份用户导入的字幕
create table if not exists context_materials (
  id integer primary key autoincrement,
  title text not null,
  source_type text not null,
  source text not null default '',
  subtitle_path text,
  created_at integer not null,
  last_opened_at integer,
  -- 字幕延迟（毫秒）：正数 = 字幕整体延后，用来对齐字幕比画面快的源
  subtitle_delay_ms integer not null default 0,
  -- 所属组；老库由迁移补列，所以这里不能写 not null
  group_id integer,
  -- 单集封面（数据目录下的相对路径），空 = 用视频截帧/占位图
  cover text
);
-- 语境学习的「组」：一个组 = 一门课 / 一个系列，下面是若干集
create table if not exists context_groups (
  id integer primary key autoincrement,
  title text not null,
  description text not null default '',
  cover text,
  created_at integer not null,
  last_opened_at integer,
  -- 上次播到哪一集，进入组时自动定位
  last_material_id integer
);
-- 语境学习里用户手动标记过的词
create table if not exists context_marks (
  id integer primary key autoincrement,
  material_id integer not null references context_materials(id) on delete cascade,
  term text not null,
  marked_at integer not null,
  unique (material_id, term)
);
create index if not exists idx_context_marks_material on context_marks (material_id);
-- 用户自己配置的模型：服务商（Key）与其下若干模型两层
create table if not exists ai_providers (
  id integer primary key autoincrement,
  name text not null,
  base_url text not null,
  api_key text not null,
  created_at integer not null
);
create table if not exists ai_models (
  id integer primary key autoincrement,
  provider_id integer not null,
  model text not null,
  enabled integer not null default 1,
  created_at integer not null
);
-- 整句翻译缓存，按原文哈希存：重复打开同一集不再花钱
create table if not exists context_translations (
  hash text primary key,
  provider text not null,
  source text not null,
  target text not null,
  created_at integer not null
);
-- 逐词简注缓存：同一个词在不同句子里意思不同，所以键里必须带整句
create table if not exists context_glosses (
  hash text primary key,
  provider text not null,
  sentence text not null,
  word text not null,
  target text not null,
  created_at integer not null
);
"#;

/// 沿用旧版的数据目录：%APPDATA%\赶词工\gancigong.db，老用户升级后词库与记录不丢
pub fn data_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("赶词工")
}

pub fn init(dir: &Path) -> Result<Connection, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("无法创建数据目录：{e}"))?;
    let conn = Connection::open(dir.join("gancigong.db")).map_err(|e| format!("无法打开数据库：{e}"))?;
    conn.execute_batch("pragma journal_mode = WAL; pragma foreign_keys = ON;")
        .map_err(|e| format!("数据库初始化失败：{e}"))?;
    conn.execute_batch(SCHEMA)
        .map_err(|e| format!("建表失败：{e}"))?;

    let existing: Option<String> = conn
        .query_row("select value from meta where key = 'schema_version'", [], |r| r.get(0))
        .optional()
        .map_err(|e| e.to_string())?;
    match existing {
        None => {
            conn.execute(
                "insert into meta (key, value) values ('schema_version', ?1)",
                [SCHEMA_VERSION.to_string()],
            )
            .map_err(|e| e.to_string())?;
        }
        Some(v) => {
            let version = v.parse::<i64>().unwrap_or(-1);
            if version > SCHEMA_VERSION {
                return Err(format!("数据库版本 {v} 与当前程序 {SCHEMA_VERSION} 不兼容"));
            }
            if version < 2 {
                migrate_to_v2(&conn)?;
                log_event(
                    &conn,
                    "schema_migrated",
                    Some(serde_json::json!({ "from": version, "to": 2 })),
                );
            }
            if version < 3 {
                // v3 只新增 daily_wrongs，建表已由 SCHEMA 的 if not exists 完成
                log_event(
                    &conn,
                    "schema_migrated",
                    Some(serde_json::json!({ "from": version, "to": 3 })),
                );
            }
            if version < 4 {
                // v4 只新增 learn_progress（学习中断快照），建表同样交给 SCHEMA
                log_event(
                    &conn,
                    "schema_migrated",
                    Some(serde_json::json!({ "from": version, "to": 4 })),
                );
            }
            if version < 5 {
                migrate_to_v5(&conn)?;
                log_event(
                    &conn,
                    "schema_migrated",
                    Some(serde_json::json!({ "from": version, "to": 5 })),
                );
            }
            if version < 6 {
                migrate_to_v6(&conn)?;
                log_event(
                    &conn,
                    "schema_migrated",
                    Some(serde_json::json!({ "from": version, "to": 6 })),
                );
            }
            if version < 7 {
                migrate_to_v7(&conn)?;
                log_event(
                    &conn,
                    "schema_migrated",
                    Some(serde_json::json!({ "from": version, "to": 7 })),
                );
            }
            if version < 8 {
                migrate_to_v8(&conn)?;
                log_event(
                    &conn,
                    "schema_migrated",
                    Some(serde_json::json!({ "from": version, "to": 8 })),
                );
            }
            if version < 9 {
                migrate_to_v9(&conn)?;
                log_event(
                    &conn,
                    "schema_migrated",
                    Some(serde_json::json!({ "from": version, "to": 9 })),
                );
            }
            if version < 10 {
                // v10 只新增语境学习的材料表与标记表，建表由 SCHEMA 的 if not exists 完成
                log_event(
                    &conn,
                    "schema_migrated",
                    Some(serde_json::json!({ "from": version, "to": 10 })),
                );
            }
            if version < 11 {
                migrate_to_v11(&conn)?;
                log_event(
                    &conn,
                    "schema_migrated",
                    Some(serde_json::json!({ "from": version, "to": 11 })),
                );
            }
            if version < 12 {
                migrate_to_v12(&conn)?;
                log_event(
                    &conn,
                    "schema_migrated",
                    Some(serde_json::json!({ "from": version, "to": 12 })),
                );
            }
            if version < 13 {
                // v13 只新增翻译缓存表，建表由 SCHEMA 完成
                log_event(
                    &conn,
                    "schema_migrated",
                    Some(serde_json::json!({ "from": version, "to": 13 })),
                );
            }
            if version < 14 {
                // v14 新增用户自定义模型表，建表由 SCHEMA 完成
                log_event(
                    &conn,
                    "schema_migrated",
                    Some(serde_json::json!({ "from": version, "to": 14 })),
                );
            }
            if version < 15 {
                migrate_to_v15(&conn)?;
                log_event(
                    &conn,
                    "schema_migrated",
                    Some(serde_json::json!({ "from": version, "to": 15 })),
                );
            }
            if version < 16 {
                // v16 只新增逐词简注缓存表，建表由 SCHEMA 完成
                log_event(
                    &conn,
                    "schema_migrated",
                    Some(serde_json::json!({ "from": version, "to": 16 })),
                );
            }
            if version < 17 {
                // v17 新增自带词书扩展表 word_details，建表由 SCHEMA 完成
                log_event(
                    &conn,
                    "schema_migrated",
                    Some(serde_json::json!({ "from": version, "to": 17 })),
                );
            }
            conn.execute(
                "update meta set value = ?1 where key = 'schema_version'",
                [SCHEMA_VERSION.to_string()],
            )
            .map_err(|e| e.to_string())?;
        }
    }
    // 单元索引等列迁移完成后再建，老库的 words 表此时才补上 unit_id
    conn.execute_batch("create index if not exists idx_words_unit on words (unit_id)")
        .map_err(|e| format!("建索引失败：{e}"))?;
    // 同理：context_materials.group_id 是 v12 迁移才补的列，
    // 索引必须放在迁移之后建，否则老库在 SCHEMA 阶段就会报 no such column 直接起不来。
    conn.execute_batch(
        "create index if not exists idx_context_materials_group on context_materials (group_id)",
    )
    .map_err(|e| format!("建语境分组索引失败：{e}"))?;
    Ok(conn)
}

fn has_column(conn: &Connection, table: &str, column: &str) -> Result<bool, String> {
    let mut stmt = conn
        .prepare(&format!("pragma table_info({table})"))
        .map_err(|e| e.to_string())?;
    let mut rows = stmt.query([]).map_err(|e| e.to_string())?;
    while let Some(row) = rows.next().map_err(|e| e.to_string())? {
        let name: String = row.get(1).map_err(|e| e.to_string())?;
        if name == column {
            return Ok(true);
        }
    }
    Ok(false)
}

/// v15 把「一个 Key 一个模型」的老结构拆成「服务商 + 模型」
fn migrate_to_v15(conn: &Connection) -> Result<(), String> {
    if !has_column(conn, "ai_models", "base_url")? {
        return Ok(()); // 已经是新结构
    }

    let rows: Vec<(String, String, String, String, i64, i64)> = {
        let mut stmt = conn
            .prepare("select label, base_url, api_key, model, enabled, created_at from ai_models")
            .map_err(|e| e.to_string())?;
        let mapped = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, i64>(4)?,
                    r.get::<_, i64>(5)?,
                ))
            })
            .map_err(|e| e.to_string())?;
        mapped.filter_map(|r| r.ok()).collect()
    };

    conn.execute_batch(
        "alter table ai_models rename to ai_models_old;
         create table ai_models (
           id integer primary key autoincrement,
           provider_id integer not null,
           model text not null,
           enabled integer not null default 1,
           created_at integer not null
         );",
    )
    .map_err(|e| format!("重建模型表失败：{e}"))?;

    let mut seen: HashMap<(String, String), i64> = HashMap::new();
    for (label, base_url, api_key, model, enabled, created_at) in rows {
        let key = (base_url.clone(), api_key.clone());
        let provider_id = match seen.get(&key) {
            Some(id) => *id,
            None => {
                conn.execute(
                    "insert into ai_providers (name, base_url, api_key, created_at) values (?1, ?2, ?3, ?4)",
                    rusqlite::params![label, base_url, api_key, created_at],
                )
                .map_err(|e| format!("迁移服务商失败：{e}"))?;
                let id = conn.last_insert_rowid();
                seen.insert(key, id);
                id
            }
        };
        conn.execute(
            "insert into ai_models (provider_id, model, enabled, created_at) values (?1, ?2, ?3, ?4)",
            rusqlite::params![provider_id, model, enabled, created_at],
        )
        .map_err(|e| format!("迁移模型失败：{e}"))?;
    }

    conn.execute_batch("drop table ai_models_old")
        .map_err(|e| format!("清理旧模型表失败：{e}"))?;
    Ok(())
}

/// v12 给语境学习分组：材料加 group_id / cover，并把老材料收进一个默认组，
/// 免得用户升级后打开发现「东西没了」。
fn migrate_to_v12(conn: &Connection) -> Result<(), String> {
    if !has_column(conn, "context_materials", "group_id")? {
        conn.execute_batch("alter table context_materials add column group_id integer")
            .map_err(|e| format!("升级材料分组字段失败：{e}"))?;
    }
    if !has_column(conn, "context_materials", "cover")? {
        conn.execute_batch("alter table context_materials add column cover text")
            .map_err(|e| format!("升级单集封面字段失败：{e}"))?;
    }
    conn.execute_batch("create index if not exists idx_context_materials_group on context_materials (group_id)")
        .map_err(|e| format!("建分组索引失败：{e}"))?;

    let orphans: i64 = conn
        .query_row(
            "select count(*) from context_materials where group_id is null",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if orphans > 0 {
        let now = crate::util::now();
        conn.execute(
            "insert into context_groups (title, description, cover, created_at, last_opened_at, last_material_id)
             values (?1, ?2, null, ?3, ?3, null)",
            rusqlite::params!["我的语境材料", "从旧版本升级过来的材料，可以改名或拆分", now],
        )
        .map_err(|e| format!("创建默认组失败：{e}"))?;
        let gid = conn.last_insert_rowid();
        conn.execute(
            "update context_materials set group_id = ?1 where group_id is null",
            [gid],
        )
        .map_err(|e| format!("材料归组失败：{e}"))?;
        let last: Option<i64> = conn
            .query_row(
                "select id from context_materials where group_id = ?1
                 order by coalesce(last_opened_at, created_at) desc limit 1",
                [gid],
                |r| r.get(0),
            )
            .ok();
        if let Some(material) = last {
            let _ = conn.execute(
                "update context_groups set last_material_id = ?1 where id = ?2",
                rusqlite::params![material, gid],
            );
        }
    }
    Ok(())
}

/// v11 给语境材料加字幕延迟，老库（v10 建的表）需要补列
fn migrate_to_v11(conn: &Connection) -> Result<(), String> {
    if !has_column(conn, "context_materials", "subtitle_delay_ms")? {
        conn.execute_batch(
            "alter table context_materials add column subtitle_delay_ms integer not null default 0",
        )
        .map_err(|e| format!("升级字幕延迟字段失败：{e}"))?;
    }
    Ok(())
}

/// v9 给每本词书加上自己的背词顺序，空值表示跟随全局设置
fn migrate_to_v9(conn: &Connection) -> Result<(), String> {
    if !has_column(conn, "lists", "learn_order")? {
        conn.execute_batch("alter table lists add column learn_order text")
            .map_err(|e| format!("升级词书背词顺序失败：{e}"))?;
    }
    Ok(())
}

/// v5 把复习间隔从天细化到分钟，老数据的按天间隔乘以 1440 回填
fn migrate_to_v5(conn: &Connection) -> Result<(), String> {
    if !has_column(conn, "word_states", "interval_minutes")? {
        conn.execute_batch(
            "alter table word_states add column interval_minutes integer not null default 0",
        )
        .map_err(|e| format!("升级复习间隔字段失败：{e}"))?;
    }
    conn.execute(
        "update word_states set interval_minutes = interval_days * 1440
         where interval_minutes = 0 and interval_days > 0",
        [],
    )
    .map_err(|e| format!("回填复习间隔失败：{e}"))?;
    Ok(())
}

/// v6 记录单词首次学习时间，用于「每日新词目标」的当日进度。
/// 老数据的首次学习时间已无从考证，保持 0 表示「今天之前」，
/// 不要把 last_reviewed_at 倒灌进来，否则升级当天会把复习过的旧词算成新词。
fn migrate_to_v6(conn: &Connection) -> Result<(), String> {
    if !has_column(conn, "word_states", "learned_at")? {
        conn.execute_batch(
            "alter table word_states add column learned_at integer not null default 0",
        )
        .map_err(|e| format!("升级学习时间字段失败：{e}"))?;
    }
    Ok(())
}

/// v7 建立永久错词本，把历次 daily_wrongs 里出现过的词都回填进去
fn migrate_to_v7(conn: &Connection) -> Result<(), String> {
    conn.execute(
        "insert or ignore into wrong_book (word_id, first_wrong_at, last_wrong_at)
         select word_id, min(created_at), max(created_at) from daily_wrongs group by word_id",
        [],
    )
    .map_err(|e| format!("回填错词本失败：{e}"))?;
    Ok(())
}

/// v8 用遗忘次数补全错词本：早期答对会被移出今日错词，daily_wrongs 已丢过记录
fn migrate_to_v8(conn: &Connection) -> Result<(), String> {
    conn.execute(
        "insert or ignore into wrong_book (word_id, first_wrong_at, last_wrong_at)
         select s.word_id,
                coalesce((select min(d.created_at) from daily_wrongs d where d.word_id = s.word_id),
                         s.last_reviewed_at, s.learned_at, cast(strftime('%s', 'now') as integer) * 1000),
                coalesce((select max(d.created_at) from daily_wrongs d where d.word_id = s.word_id),
                         s.last_reviewed_at, s.learned_at, cast(strftime('%s', 'now') as integer) * 1000)
         from word_states s
         where s.lapses > 0",
        [],
    )
    .map_err(|e| format!("补全错词本失败：{e}"))?;
    Ok(())
}

fn migrate_to_v2(conn: &Connection) -> Result<(), String> {
    if !has_column(conn, "words", "unit_id")? {
        conn.execute_batch(
            "alter table words add column unit_id integer references units(id) on delete set null",
        )
        .map_err(|e| format!("升级单元字段失败：{e}"))?;
    }
    Ok(())
}

pub fn log_event(conn: &Connection, kind: &str, detail: Option<serde_json::Value>) {
    let json = detail.map(|v| v.to_string());
    let _ = conn.execute(
        "insert into events (kind, detail_json, at) values (?1, ?2, ?3)",
        rusqlite::params![kind, json, crate::util::now()],
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// v12 是唯一一次「老数据要搬家」的迁移：材料得收进默认组，
    /// 并且把最近打开的那集记成上次播放，否则用户升级后会觉得东西丢了。
    #[test]
    fn v12_moves_orphan_materials_into_a_default_group() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "create table context_materials (
               id integer primary key autoincrement,
               title text not null,
               source_type text not null,
               source text not null default '',
               subtitle_path text,
               created_at integer not null,
               last_opened_at integer,
               subtitle_delay_ms integer not null default 0
             );
             create table context_groups (
               id integer primary key autoincrement,
               title text not null,
               description text not null default '',
               cover text,
               created_at integer not null,
               last_opened_at integer,
               last_material_id integer
             );
             insert into context_materials (title, source_type, created_at, last_opened_at)
               values ('第一集', 'local', 100, 100), ('第二集', 'local', 200, 900);",
        )
        .unwrap();

        migrate_to_v12(&conn).unwrap();

        let orphans: i64 = conn
            .query_row(
                "select count(*) from context_materials where group_id is null",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(orphans, 0, "老材料必须都归到默认组");

        let (group_id, last): (i64, Option<i64>) = conn
            .query_row(
                "select id, last_material_id from context_groups",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(last, Some(2), "应该把最近打开的那集记成上次播放");

        // 幂等：再跑一次不能又建一个默认组
        migrate_to_v12(&conn).unwrap();
        let groups: i64 = conn
            .query_row("select count(*) from context_groups", [], |r| r.get(0))
            .unwrap();
        assert_eq!(groups, 1);
        assert!(group_id > 0);
    }

    /// 这条是给「老库起不来」兜底的：init 先跑 SCHEMA 再迁移，
    /// SCHEMA 里任何引用新列的语句（比如给 group_id 建索引）都会在老库上直接炸，
    /// 表现是启动闪退。所以这里必须真的走 init，而不是只调迁移函数。
    #[test]
    fn init_upgrades_v11_database_instead_of_crashing() {
        let dir = std::env::temp_dir().join(format!("ganci-init-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        {
            let conn = Connection::open(dir.join("gancigong.db")).unwrap();
            conn.execute_batch(
                "create table meta (key text primary key, value text not null);
                 insert into meta (key, value) values ('schema_version', '11');
                 create table context_materials (
                   id integer primary key autoincrement,
                   title text not null,
                   source_type text not null,
                   source text not null default '',
                   subtitle_path text,
                   created_at integer not null,
                   last_opened_at integer,
                   subtitle_delay_ms integer not null default 0
                 );
                 insert into context_materials (title, source_type, created_at)
                   values ('升级前的一集', 'local', 123);",
            )
            .unwrap();
        }

        let conn = init(&dir).expect("v11 的老库必须能升级到 v12，而不是把启动搞崩");

        let version: String = conn
            .query_row("select value from meta where key = 'schema_version'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(version, SCHEMA_VERSION.to_string());

        let cols: Vec<String> = {
            let mut stmt = conn.prepare("pragma table_info(context_materials)").unwrap();
            let rows = stmt
                .query_map([], |r| r.get::<_, String>(1))
                .unwrap()
                .map(|r| r.unwrap())
                .collect();
            rows
        };
        assert!(cols.contains(&"group_id".to_string()), "缺少 group_id 列");
        assert!(cols.contains(&"cover".to_string()), "缺少 cover 列");

        let gid: i64 = conn
            .query_row(
                "select group_id from context_materials where title = '升级前的一集'",
                [],
                |r| r.get(0),
            )
            .expect("老材料应该被归进默认组");
        assert!(gid > 0);

        // v16 的逐词简注缓存表必须随 init 一起建好，
        // 否则第一次打开语境学习会因为找不到表而注不出简注
        let has_gloss_table: i64 = conn
            .query_row(
                "select count(*) from sqlite_master where type = 'table' and name = 'context_glosses'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(has_gloss_table, 1, "缺少 context_glosses 表");

        drop(conn);
        let _ = std::fs::remove_dir_all(&dir);
    }


}
