//! 语境学习内容的导入 / 导出。
//!
//! 导出是一次性 ZIP：清单 + 字幕副本 + 自定义封面 + 本地视频（视频不压缩，本来就是压缩流）。
//! 导入时先读清单、汇总解压体积、校验目标盘剩余空间，再解压并写回数据库。
//! 全程通过 `context-io` 事件上报进度，前端用它画进度条。

use crate::context::resolve_path;
use crate::state::{lock, AppState};
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

const MANIFEST_NAME: &str = "manifest.json";
const MANIFEST_KIND: &str = "gancigong-context";
const MANIFEST_VERSION: i64 = 1;
/// 预留一点余量，别把盘写满
const FREE_MARGIN: u64 = 64 * 1024 * 1024;

/* ---------------- 进度 ---------------- */

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IoProgress {
    /// export / import
    pub kind: &'static str,
    /// packing / extracting / writing / done
    pub phase: &'static str,
    pub processed: u64,
    pub total: u64,
    pub percent: f64,
    pub current: String,
}

struct Reporter {
    app: Option<AppHandle>,
    kind: &'static str,
    total: u64,
    processed: u64,
    last: Instant,
}

impl Reporter {
    fn new(app: &AppHandle, kind: &'static str, total: u64) -> Self {
        Self {
            app: Some(app.clone()),
            kind,
            total,
            processed: 0,
            // 第一次一定放行
            last: Instant::now() - Duration::from_secs(1),
        }
    }

    #[cfg(test)]
    fn silent(total: u64) -> Self {
        Self {
            app: None,
            kind: "test",
            total,
            processed: 0,
            last: Instant::now() - Duration::from_secs(1),
        }
    }

    fn add(&mut self, bytes: u64, current: &str, phase: &'static str) {
        self.processed = self.processed.saturating_add(bytes);
        self.maybe(current, phase, false);
    }

    fn finish(&mut self, current: &str) {
        self.processed = self.total;
        self.maybe(current, "done", true);
    }

    fn maybe(&mut self, current: &str, phase: &'static str, force: bool) {
        if !force && self.last.elapsed() < Duration::from_millis(90) {
            return;
        }
        self.last = Instant::now();
        let percent = if self.total == 0 {
            100.0
        } else {
            (self.processed as f64 / self.total as f64 * 100.0).min(100.0)
        };
        let Some(app) = &self.app else { return };
        let _ = app.emit(
            "context-io",
            IoProgress {
                kind: self.kind,
                phase,
                processed: self.processed,
                total: self.total,
                percent,
                current: current.to_string(),
            },
        );
    }
}

/* ---------------- 清单 ---------------- */

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    app: String,
    kind: String,
    version: i64,
    exported_at: i64,
    groups: Vec<ManifestGroup>,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct ManifestGroup {
    title: String,
    description: String,
    /// ZIP 内相对路径
    cover: Option<String>,
    created_at: i64,
    last_opened_at: Option<i64>,
    /// 上次播到第几集（按 episodes 顺序，0 起），None = 没记录
    last_episode_index: Option<i64>,
    episodes: Vec<ManifestEpisode>,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct ManifestEpisode {
    title: String,
    source_type: String,
    /// ZIP 内的视频文件（仅本地视频有）
    video: Option<String>,
    /// 网络视频的原始地址
    source_url: String,
    subtitle: Option<String>,
    subtitle_delay_ms: i64,
    created_at: i64,
    cover: Option<String>,
}

/* ---------------- 摘要 ---------------- */

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportSummary {
    pub path: String,
    pub groups: i64,
    pub episodes: i64,
    pub bytes: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportInspect {
    pub zip_path: String,
    pub groups: i64,
    pub episodes: i64,
    /// 解压后占用（未压缩总大小）
    pub total_bytes: u64,
    pub default_dir: String,
    /// 目标盘可用空间；拿不到为 null
    pub free_bytes: Option<u64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportSummary {
    pub groups: i64,
    pub episodes: i64,
    pub dir: String,
    pub bytes: u64,
}

/* ---------------- 数据库行 ---------------- */

struct GroupRow {
    id: i64,
    title: String,
    description: String,
    cover: Option<String>,
    created_at: i64,
    last_opened_at: Option<i64>,
    last_material_id: Option<i64>,
}

struct EpisodeRow {
    id: i64,
    title: String,
    source_type: String,
    source: String,
    subtitle_path: Option<String>,
    subtitle_delay_ms: i64,
    created_at: i64,
    cover: Option<String>,
}

/* ---------------- 工具 ---------------- */

fn human(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

fn safe_name(path: &Path) -> String {
    let raw = path
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "file".into());
    raw.chars()
        .map(|c| {
            if c.is_control() || "/\\:*?\"<>|".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect()
}

fn is_video(name: &str) -> bool {
    let lower = name.to_lowercase();
    [".mp4", ".m4v", ".mov", ".mkv", ".webm", ".avi", ".ts"]
        .iter()
        .any(|ext| lower.ends_with(ext))
}

/// 目标所在盘的可用空间（Windows 走 Win32；其它平台拿不到就跳过校验）。
/// 目录可能还不存在，往上找到第一个存在的祖先再问。
fn free_space(path: &Path) -> Option<u64> {
    let mut probe = path.to_path_buf();
    loop {
        if probe.exists() {
            return free_space_raw(&probe);
        }
        if !probe.pop() {
            return None;
        }
    }
}

#[cfg(windows)]
fn free_space_raw(path: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut free: u64 = 0;
    let ok = unsafe {
        GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut())
    };
    if ok == 0 {
        None
    } else {
        Some(free)
    }
}

#[cfg(not(windows))]
fn free_space_raw(_path: &Path) -> Option<u64> {
    None
}

/// 默认导入目录：设置里配了就用，没配就放「文档/赶词工导入」
fn default_import_dir(state: &AppState) -> PathBuf {
    let configured = state.settings().context_import_dir;
    if !configured.trim().is_empty() {
        return PathBuf::from(configured.trim());
    }
    dirs::document_dir()
        .unwrap_or_else(|| state.data_dir.clone())
        .join("赶词工导入")
}

fn unique_dir(base: &Path, name: &str) -> PathBuf {
    let mut target = base.join(name);
    if !target.exists() {
        return target;
    }
    let stamp = crate::util::now();
    target = base.join(format!("{name}-{stamp}"));
    target
}

/* ---------------- 导出 ---------------- */

#[tauri::command]
pub async fn context_export_pick(app: AppHandle) -> Result<Option<String>, String> {
    let stamp = chrono::Local::now().format("%Y%m%d").to_string();
    let picked = tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .set_title("导出语境学习内容")
            .set_file_name(&format!("赶词工-语境内容-{stamp}.zip"))
            .add_filter("ZIP 压缩包", &["zip"])
            .blocking_save_file()
    })
    .await
    .map_err(|e| e.to_string())?;
    Ok(picked
        .and_then(|f| f.into_path().ok())
        .map(|p| p.to_string_lossy().to_string()))
}

#[tauri::command]
pub async fn context_export_zip(
    app: AppHandle,
    dest: String,
    group_ids: Option<Vec<i64>>,
) -> Result<ExportSummary, String> {
    let dest = PathBuf::from(dest);
    tauri::async_runtime::spawn_blocking(move || export_blocking(&app, &dest, group_ids))
        .await
        .map_err(|e| e.to_string())?
}

fn export_blocking(
    app: &AppHandle,
    dest: &Path,
    group_ids: Option<Vec<i64>>,
) -> Result<ExportSummary, String> {
    let state = app.state::<AppState>();
    let data_dir = state.data_dir.clone();

    // 先把要导出什么查清楚，别在拷文件的时候一直占着数据库锁
    let (mut groups, mut materials) = {
        let conn = lock(&state.db);
        let mut gstmt = conn
            .prepare(
                "select id, title, description, cover, created_at, last_opened_at, last_material_id
                 from context_groups order by id",
            )
            .map_err(|e| e.to_string())?;
        let groups = gstmt
            .query_map([], |r| {
                Ok(GroupRow {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    description: r.get(2)?,
                    cover: r.get(3)?,
                    created_at: r.get(4)?,
                    last_opened_at: r.get(5)?,
                    last_material_id: r.get(6)?,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;

        let mut mstmt = conn
            .prepare(
                "select id, title, source_type, source, subtitle_path, subtitle_delay_ms, created_at, cover
                 from context_materials where group_id = ?1 order by id",
            )
            .map_err(|e| e.to_string())?;
        let mut materials: std::collections::HashMap<i64, Vec<EpisodeRow>> = Default::default();
        for g in &groups {
            let rows = mstmt
                .query_map([g.id], |r| {
                    Ok(EpisodeRow {
                        id: r.get(0)?,
                        title: r.get(1)?,
                        source_type: r.get(2)?,
                        source: r.get(3)?,
                        subtitle_path: r.get(4)?,
                        subtitle_delay_ms: r.get(5)?,
                        created_at: r.get(6)?,
                        cover: r.get(7)?,
                    })
                })
                .map_err(|e| e.to_string())?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| e.to_string())?;
            materials.insert(g.id, rows);
        }
        (groups, materials)
    };

    // 只导出用户勾选的组；没传或传空数组按「全部」处理
    if let Some(ids) = group_ids {
        if !ids.is_empty() {
            let keep: std::collections::HashSet<i64> = ids.into_iter().collect();
            groups.retain(|g| keep.contains(&g.id));
        }
    }

    // 组装清单 + 待写入文件
    struct Job {
        zip_name: String,
        src: PathBuf,
        bytes: u64,
    }
    let mut jobs: Vec<Job> = Vec::new();
    let mut manifest_groups: Vec<ManifestGroup> = Vec::new();
    let mut episode_count = 0i64;

    for (gi, g) in groups.iter().enumerate() {
        let mut group = ManifestGroup {
            title: g.title.clone(),
            description: g.description.clone(),
            cover: None,
            created_at: g.created_at,
            last_opened_at: g.last_opened_at,
            last_episode_index: None,
            episodes: Vec::new(),
        };

        if let Some(cover) = g.cover.as_deref().filter(|s| !s.trim().is_empty()) {
            let abs = resolve_path(&data_dir, cover);
            if abs.is_file() {
                let name = format!("covers/group-{gi}-{}", safe_name(&abs));
                let bytes = fs::metadata(&abs).map(|m| m.len()).unwrap_or(0);
                group.cover = Some(name.clone());
                jobs.push(Job {
                    zip_name: name,
                    src: abs,
                    bytes,
                });
            }
        }

        let list = materials.remove(&g.id).unwrap_or_default();
        group.last_episode_index = g
            .last_material_id
            .and_then(|id| list.iter().position(|e| e.id == id))
            .map(|i| i as i64);
        for (ei, ep) in list.iter().enumerate() {
            episode_count += 1;
            let mut item = ManifestEpisode {
                title: ep.title.clone(),
                source_type: ep.source_type.clone(),
                video: None,
                source_url: if ep.source_type == "url" {
                    ep.source.clone()
                } else {
                    String::new()
                },
                subtitle: None,
                subtitle_delay_ms: ep.subtitle_delay_ms,
                created_at: ep.created_at,
                cover: None,
            };

            if ep.source_type == "local" && !ep.source.trim().is_empty() {
                let abs = PathBuf::from(ep.source.trim());
                if abs.is_file() {
                    let name = format!("videos/g{gi}-e{ei}-{}", safe_name(&abs));
                    let bytes = fs::metadata(&abs).map(|m| m.len()).unwrap_or(0);
                    item.video = Some(name.clone());
                    jobs.push(Job {
                        zip_name: name,
                        src: abs,
                        bytes,
                    });
                }
            }

            if let Some(sub) = ep.subtitle_path.as_deref().filter(|s| !s.trim().is_empty()) {
                let abs = resolve_path(&data_dir, sub);
                if abs.is_file() {
                    let name = format!("subtitles/g{gi}-e{ei}-{}", safe_name(&abs));
                    let bytes = fs::metadata(&abs).map(|m| m.len()).unwrap_or(0);
                    item.subtitle = Some(name.clone());
                    jobs.push(Job {
                        zip_name: name,
                        src: abs,
                        bytes,
                    });
                }
            }

            if let Some(cover) = ep.cover.as_deref().filter(|s| !s.trim().is_empty()) {
                let abs = resolve_path(&data_dir, cover);
                if abs.is_file() {
                    let name = format!("covers/g{gi}-e{ei}-{}", safe_name(&abs));
                    let bytes = fs::metadata(&abs).map(|m| m.len()).unwrap_or(0);
                    item.cover = Some(name.clone());
                    jobs.push(Job {
                        zip_name: name,
                        src: abs,
                        bytes,
                    });
                }
            }

            group.episodes.push(item);
        }

        manifest_groups.push(group);
    }

    let manifest = Manifest {
        app: "gancigong".into(),
        kind: MANIFEST_KIND.into(),
        version: MANIFEST_VERSION,
        exported_at: crate::util::now(),
        groups: manifest_groups,
    };
    let manifest_bytes = serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?;
    let total = jobs.iter().map(|j| j.bytes).sum::<u64>() + manifest_bytes.len() as u64;

    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("无法创建导出目录：{e}"))?;
    }
    let file = File::create(dest).map_err(|e| format!("无法创建导出文件：{e}"))?;
    let mut zip = ZipWriter::new(file);
    let mut reporter = Reporter::new(app, "export", total);

    for job in &jobs {
        let stored = is_video(&job.zip_name);
        let opts = SimpleFileOptions::default()
            .compression_method(if stored {
                CompressionMethod::Stored
            } else {
                CompressionMethod::Deflated
            })
            .large_file(job.bytes > 4 * 1024 * 1024 * 1024);
        zip.start_file(job.zip_name.as_str(), opts)
            .map_err(|e| format!("写入压缩包失败：{e}"))?;
        let mut src = File::open(&job.src).map_err(|e| format!("读取文件失败：{e}"))?;
        let mut buf = vec![0u8; 256 * 1024];
        loop {
            let n = src.read(&mut buf).map_err(|e| format!("读取文件失败：{e}"))?;
            if n == 0 {
                break;
            }
            zip.write_all(&buf[..n])
                .map_err(|e| format!("写入压缩包失败：{e}"))?;
            reporter.add(n as u64, &job.zip_name, "packing");
        }
    }

    zip.start_file(
        MANIFEST_NAME,
        SimpleFileOptions::default().compression_method(CompressionMethod::Deflated),
    )
    .map_err(|e| format!("写入清单失败：{e}"))?;
    zip.write_all(&manifest_bytes)
        .map_err(|e| format!("写入清单失败：{e}"))?;
    zip.finish().map_err(|e| format!("收尾失败：{e}"))?;

    reporter.finish("完成");
    Ok(ExportSummary {
        path: dest.to_string_lossy().to_string(),
        groups: groups.len() as i64,
        episodes: episode_count,
        bytes: total,
    })
}

/* ---------------- 导入 ---------------- */

fn read_manifest(zip_path: &Path) -> Result<(Manifest, u64), String> {
    let file = File::open(zip_path).map_err(|e| format!("打不开压缩包：{e}"))?;
    let mut archive = ZipArchive::new(file).map_err(|e| format!("不是有效的 ZIP：{e}"))?;
    let total = (0..archive.len())
        .filter_map(|i| archive.by_index_raw(i).ok().map(|f| f.size()))
        .sum::<u64>();

    let mut entry = archive
        .by_name(MANIFEST_NAME)
        .map_err(|_| "压缩包里没有 manifest.json，可能不是赶词工导出的包".to_string())?;
    let mut text = String::new();
    entry
        .read_to_string(&mut text)
        .map_err(|e| format!("读取清单失败：{e}"))?;
    drop(entry);

    let manifest: Manifest = serde_json::from_str(&text).map_err(|e| format!("清单格式不对：{e}"))?;
    if manifest.kind != MANIFEST_KIND {
        return Err("这个 ZIP 不是语境学习内容包".into());
    }
    if manifest.version > MANIFEST_VERSION {
        return Err("压缩包来自更新版本的赶词工，当前版本读不了".into());
    }
    Ok((manifest, total))
}

#[tauri::command]
pub async fn context_import_pick(app: AppHandle) -> Result<Option<String>, String> {
    let picked = tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .set_title("选择要导入的语境内容包")
            .add_filter("ZIP 压缩包", &["zip"])
            .blocking_pick_file()
    })
    .await
    .map_err(|e| e.to_string())?;
    Ok(picked
        .and_then(|f| f.into_path().ok())
        .map(|p| p.to_string_lossy().to_string()))
}

#[tauri::command]
pub fn context_import_inspect(
    state: State<'_, AppState>,
    zip_path: String,
    dest_dir: Option<String>,
) -> Result<ImportInspect, String> {
    let path = PathBuf::from(zip_path.trim());
    if !path.is_file() {
        return Err("压缩包不存在".into());
    }
    let (manifest, total) = read_manifest(&path)?;
    let dir = match dest_dir.filter(|s| !s.trim().is_empty()) {
        Some(dir) => PathBuf::from(dir.trim()),
        None => default_import_dir(&state),
    };
    let episodes = manifest.groups.iter().map(|g| g.episodes.len() as i64).sum();
    Ok(ImportInspect {
        zip_path: path.to_string_lossy().to_string(),
        groups: manifest.groups.len() as i64,
        episodes,
        total_bytes: total,
        free_bytes: free_space(&dir),
        default_dir: dir.to_string_lossy().to_string(),
    })
}

#[tauri::command]
pub async fn context_import_zip(
    app: AppHandle,
    zip_path: String,
    dest_dir: String,
) -> Result<ImportSummary, String> {
    tauri::async_runtime::spawn_blocking(move || {
        import_blocking(&app, Path::new(zip_path.trim()), Path::new(dest_dir.trim()))
    })
    .await
    .map_err(|e| e.to_string())?
}

fn import_blocking(app: &AppHandle, zip_path: &Path, dest_dir: &Path) -> Result<ImportSummary, String> {
    if !zip_path.is_file() {
        return Err("压缩包不存在".into());
    }
    let state = app.state::<AppState>();
    let (manifest, total) = read_manifest(zip_path)?;

    // 空间够不够：不够就直接拦下来，别解压到一半把盘写满
    fs::create_dir_all(dest_dir).map_err(|e| format!("无法创建导入目录：{e}"))?;
    if let Some(free) = free_space(dest_dir) {
        if total + FREE_MARGIN > free {
            return Err(format!(
                "目标位置空间不足：需要约 {}，可用 {}。请换一个磁盘或清理后再导入。",
                human(total),
                human(free)
            ));
        }
    }

    let stem = zip_path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "导入内容".into());
    let root = unique_dir(dest_dir, &stem);
    fs::create_dir_all(&root).map_err(|e| format!("无法创建导入目录：{e}"))?;

    // 解压（带进度）
    let mut reporter = Reporter::new(app, "import", total);
    let result = extract_all(zip_path, &root, &mut reporter);
    if let Err(err) = result {
        let _ = fs::remove_dir_all(&root);
        return Err(err);
    }

    // 写回数据库
    let (groups, episodes) = match insert_manifest(&state, &manifest, &root) {
        Ok(v) => v,
        Err(err) => {
            let _ = fs::remove_dir_all(&root);
            return Err(err);
        }
    };

    reporter.finish("完成");
    Ok(ImportSummary {
        groups,
        episodes,
        dir: root.to_string_lossy().to_string(),
        bytes: total,
    })
}

fn extract_all(zip_path: &Path, root: &Path, reporter: &mut Reporter) -> Result<(), String> {
    let file = File::open(zip_path).map_err(|e| format!("打不开压缩包：{e}"))?;
    let mut archive = ZipArchive::new(file).map_err(|e| format!("不是有效的 ZIP：{e}"))?;
    let mut buf = vec![0u8; 256 * 1024];

    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| format!("读取压缩包条目失败：{e}"))?;
        let Some(rel) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
            // 带 .. 或绝对路径的条目：直接跳过，防目录穿越
            continue;
        };
        let out_path = root.join(&rel);
        if entry.is_dir() {
            fs::create_dir_all(&out_path).map_err(|e| format!("创建目录失败：{e}"))?;
            continue;
        }
        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("创建目录失败：{e}"))?;
        }
        let mut out = File::create(&out_path).map_err(|e| format!("写入文件失败：{e}"))?;
        loop {
            let n = entry.read(&mut buf).map_err(|e| format!("解压失败：{e}"))?;
            if n == 0 {
                break;
            }
            out.write_all(&buf[..n])
                .map_err(|e| format!("写入文件失败：{e}"))?;
            reporter.add(n as u64, &rel.to_string_lossy(), "extracting");
        }
    }
    Ok(())
}

fn insert_manifest(
    state: &AppState,
    manifest: &Manifest,
    root: &Path,
) -> Result<(i64, i64), String> {
    let conn = lock(&state.db);
    conn.execute_batch("begin").map_err(|e| e.to_string())?;
    match write_groups(&conn, manifest, root) {
        Ok(counts) => {
            conn.execute_batch("commit").map_err(|e| e.to_string())?;
            Ok(counts)
        }
        Err(err) => {
            // 事务里出错必须回滚，否则连接会一直卡在未提交状态
            let _ = conn.execute_batch("rollback");
            Err(err)
        }
    }
}

fn write_groups(
    conn: &rusqlite::Connection,
    manifest: &Manifest,
    root: &Path,
) -> Result<(i64, i64), String> {
    let mut group_count = 0i64;
    let mut episode_count = 0i64;

    for group in &manifest.groups {
        let cover = group
            .cover
            .as_ref()
            .map(|rel| root.join(rel))
            .filter(|p| p.is_file())
            .map(|p| p.to_string_lossy().to_string());

        let created = if group.created_at > 0 {
            group.created_at
        } else {
            crate::util::now()
        };

        conn.execute(
            "insert into context_groups (title, description, cover, created_at, last_opened_at, last_material_id)
             values (?1, ?2, ?3, ?4, null, null)",
            rusqlite::params![group.title, group.description, cover, created],
        )
        .map_err(|e| e.to_string())?;
        let group_id = conn.last_insert_rowid();
        group_count += 1;

        let mut new_ids: Vec<i64> = Vec::new();
        for ep in &group.episodes {
            let video = ep
                .video
                .as_ref()
                .map(|rel| root.join(rel))
                .filter(|p| p.is_file())
                .map(|p| p.to_string_lossy().to_string());
            let subtitle = ep
                .subtitle
                .as_ref()
                .map(|rel| root.join(rel))
                .filter(|p| p.is_file())
                .map(|p| p.to_string_lossy().to_string());
            let cover = ep
                .cover
                .as_ref()
                .map(|rel| root.join(rel))
                .filter(|p| p.is_file())
                .map(|p| p.to_string_lossy().to_string());

            let source_type = match ep.source_type.as_str() {
                "local" => {
                    if video.is_some() {
                        "local"
                    } else {
                        "none"
                    }
                }
                "url" => "url",
                _ => "none",
            };
            let source = match source_type {
                "local" => video.clone().unwrap_or_default(),
                "url" => ep.source_url.clone(),
                _ => String::new(),
            };
            let created = if ep.created_at > 0 {
                ep.created_at
            } else {
                crate::util::now()
            };

            conn.execute(
                "insert into context_materials
                 (title, source_type, source, subtitle_path, created_at, last_opened_at, subtitle_delay_ms, group_id, cover)
                 values (?1, ?2, ?3, ?4, ?5, null, ?6, ?7, ?8)",
                rusqlite::params![
                    ep.title,
                    source_type,
                    source,
                    subtitle,
                    created,
                    ep.subtitle_delay_ms,
                    group_id,
                    cover
                ],
            )
            .map_err(|e| e.to_string())?;
            new_ids.push(conn.last_insert_rowid());
            episode_count += 1;
        }

        let last = group
            .last_episode_index
            .and_then(|i| usize::try_from(i).ok())
            .and_then(|i| new_ids.get(i).copied())
            .or_else(|| new_ids.first().copied());
        if let Some(id) = last {
            let _ = conn.execute(
                "update context_groups set last_material_id = ?1 where id = ?2",
                rusqlite::params![id, group_id],
            );
        }
    }

    Ok((group_count, episode_count))
}

/* ---------------- 目录选择 ---------------- */

#[tauri::command]
pub async fn context_pick_folder(app: AppHandle, default: String) -> Result<Option<String>, String> {
    let picked = tauri::async_runtime::spawn_blocking(move || {
        let mut dialog = app.dialog().file().set_title("选择导入位置");
        if !default.trim().is_empty() {
            dialog = dialog.set_directory(default.trim());
        }
        dialog.blocking_pick_folder()
    })
    .await
    .map_err(|e| e.to_string())?;
    Ok(picked
        .and_then(|f| f.into_path().ok())
        .map(|p| p.to_string_lossy().to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_manifest() -> Manifest {
        Manifest {
            app: "gancigong".into(),
            kind: MANIFEST_KIND.into(),
            version: MANIFEST_VERSION,
            exported_at: 1_700_000_000_000,
            groups: vec![ManifestGroup {
                title: "测试组".into(),
                description: "说明".into(),
                cover: None,
                created_at: 1,
                last_opened_at: None,
                last_episode_index: Some(1),
                episodes: vec![
                    ManifestEpisode {
                        title: "第一集".into(),
                        source_type: "local".into(),
                        video: Some("videos/a.mp4".into()),
                        source_url: String::new(),
                        subtitle: Some("subtitles/a.srt".into()),
                        subtitle_delay_ms: 250,
                        created_at: 2,
                        cover: None,
                    },
                    ManifestEpisode {
                        title: "第二集".into(),
                        source_type: "url".into(),
                        video: None,
                        source_url: "https://example.com/v".into(),
                        subtitle: None,
                        subtitle_delay_ms: 0,
                        created_at: 3,
                        cover: None,
                    },
                ],
            }],
        }
    }

    fn write_test_zip(path: &Path) {
        let file = File::create(path).unwrap();
        let mut zip = ZipWriter::new(file);
        let opts = SimpleFileOptions::default();
        let manifest = serde_json::to_vec(&sample_manifest()).unwrap();
        zip.start_file(MANIFEST_NAME, opts).unwrap();
        zip.write_all(&manifest).unwrap();
        zip.start_file("videos/a.mp4", opts).unwrap();
        zip.write_all(b"fake-video").unwrap();
        zip.start_file("subtitles/a.srt", opts).unwrap();
        zip.write_all(b"1\n00:00:01,000 --> 00:00:02,000\nhi\n").unwrap();
        // 目录穿越条目：必须被忽略
        zip.start_file("../evil.txt", opts).unwrap();
        zip.write_all(b"nope").unwrap();
        zip.finish().unwrap();
    }

    #[test]
    fn reads_manifest_and_extracts_zip() {
        let dir = std::env::temp_dir().join(format!("ganci-io-zip-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let zip_path = dir.join("pkg.zip");
        write_test_zip(&zip_path);

        let (manifest, total) = read_manifest(&zip_path).unwrap();
        assert_eq!(manifest.groups.len(), 1);
        assert!(total > 10);

        let root = dir.join("out");
        let mut reporter = Reporter::silent(total);
        extract_all(&zip_path, &root, &mut reporter).unwrap();
        assert!(root.join("videos/a.mp4").is_file());
        assert!(root.join("subtitles/a.srt").is_file());
        // 穿越条目不能落到 root 外面
        assert!(!dir.join("evil.txt").exists());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_zip_without_manifest() {
        let dir = std::env::temp_dir().join(format!("ganci-io-bad-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let zip_path = dir.join("bad.zip");
        {
            let file = File::create(&zip_path).unwrap();
            let mut zip = ZipWriter::new(file);
            zip.start_file("readme.txt", SimpleFileOptions::default()).unwrap();
            zip.write_all(b"hello").unwrap();
            zip.finish().unwrap();
        }
        assert!(read_manifest(&zip_path).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn import_writes_groups_and_remaps_last_episode() {
        let dir = std::env::temp_dir().join(format!("ganci-io-db-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let conn = crate::db::init(&dir).unwrap();

        let root = dir.join("pkg");
        std::fs::create_dir_all(root.join("videos")).unwrap();
        std::fs::write(root.join("videos/a.mp4"), b"x").unwrap();
        std::fs::create_dir_all(root.join("subtitles")).unwrap();
        std::fs::write(root.join("subtitles/a.srt"), b"1").unwrap();

        let (groups, episodes) = write_groups(&conn, &sample_manifest(), &root).unwrap();
        assert_eq!((groups, episodes), (1, 2));

        let last: Option<i64> = conn
            .query_row("select last_material_id from context_groups", [], |r| r.get(0))
            .unwrap();
        let second: i64 = conn
            .query_row(
                "select id from context_materials order by id desc limit 1",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(last, Some(second), "应该指回清单里的第 2 集");

        let src: String = conn
            .query_row("select source from context_materials order by id limit 1", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert!(src.ends_with("a.mp4"), "{src}");
        let url: String = conn
            .query_row(
                "select source from context_materials order by id desc limit 1",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(url, "https://example.com/v");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
