use crate::models::{Settings, WordRainDisplay, WordRainSource, WordRainWord};
use crate::state::{lock, AppState};
use crate::util;
use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, WebviewUrl, WebviewWindowBuilder,
};

pub const WORDRAIN_LABEL: &str = "wordrain";

/// 飘词带里留给释义气泡的高度（逻辑像素）。前端靠 wordrain_layout 拿这个数，
/// 不要各自硬编码——两边公式一漂移，轨道就会上下错位。
const BUBBLE_HEIGHT: f64 = 64.0;

/// 光标轮询间隔：40ms ≈ 25Hz，跟手够用，GetCursorPos 本身几乎不耗 CPU
const POLL_MS: u64 = 40;

static POLLING: AtomicBool = AtomicBool::new(false);
/// 静默到期的毫秒时间戳；0 = 没在静默
static SNOOZE_UNTIL: Mutex<i64> = Mutex::new(0);

fn band_height(s: &Settings) -> f64 {
    let fs = s.word_rain_font_size as f64;
    let lane_h = (fs * 2.2).ceil().max(fs + 16.0);
    lane_h * s.word_rain_lanes as f64 + BUBBLE_HEIGHT
}

/// 主显示器的物理位置、物理宽度与缩放比
fn primary_rect(app: &AppHandle) -> Option<(f64, f64, f64, f64)> {
    let m = app.primary_monitor().ok().flatten()?;
    let scale = if m.scale_factor() > 0.0 {
        m.scale_factor()
    } else {
        1.0
    };
    Some((
        m.position().x as f64,
        m.position().y as f64,
        m.size().width as f64,
        scale,
    ))
}

/// 包含指定物理坐标的那块显示器。副屏在主屏左侧时坐标是负的，按矩形包含判断即可。
fn monitor_at(app: &AppHandle, x: i32, y: i32) -> Option<(f64, f64, f64, f64)> {
    let monitors = app.available_monitors().ok()?;
    for m in monitors {
        let p = m.position();
        let s = m.size();
        let right = p.x + s.width as i32;
        let bottom = p.y + s.height as i32;
        if x >= p.x && x < right && y >= p.y && y < bottom {
            let scale = if m.scale_factor() > 0.0 {
                m.scale_factor()
            } else {
                1.0
            };
            return Some((p.x as f64, p.y as f64, s.width as f64, scale));
        }
    }
    None
}

/// 飘词带该落在哪块屏：设置为主屏就主屏，跟光标走就取光标所在屏（取不到则退回主屏）
fn target_rect(app: &AppHandle) -> Option<(f64, f64, f64, f64)> {
    let display = app.state::<AppState>().settings().word_rain_display;
    if display == WordRainDisplay::Cursor {
        if let Some((x, y)) = cursor_pos() {
            if let Some(rect) = monitor_at(app, x, y) {
                return Some(rect);
            }
        }
    }
    primary_rect(app)
}

/// 窗口的逻辑坐标与逻辑尺寸：左上角贴目标屏顶部，整条屏幕宽
fn geometry(app: &AppHandle) -> Option<(f64, f64, f64, f64)> {
    let s = app.state::<AppState>().settings();
    let (mx, my, mw, scale) = target_rect(app)?;
    Some((
        mx / scale,
        my / scale + s.word_rain_top_offset as f64,
        mw / scale,
        band_height(&s),
    ))
}

fn log_error(app: &AppHandle, message: &str) {
    let state = app.state::<AppState>();
    crate::db::log_event(
        &lock(&state.db),
        "wordrain_window_error",
        Some(json!({ "message": message })),
    );
}

#[cfg(target_os = "windows")]
fn cursor_pos() -> Option<(i32, i32)> {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;
    let mut p = POINT { x: 0, y: 0 };
    let ok = unsafe { GetCursorPos(&mut p) };
    if ok != 0 {
        Some((p.x, p.y))
    } else {
        None
    }
}

#[cfg(not(target_os = "windows"))]
fn cursor_pos() -> Option<(i32, i32)> {
    None
}

/// 前台窗口是否占满整块显示器。
///
/// 只把「窗口矩形覆盖整个 rcMonitor」算全屏。最大化窗口贴合的是 rcWork（不含任务栏），
/// 比 rcMonitor 小一条任务栏的高度，所以不会被误判——这一点很重要，
/// 误判的代价是用户在浏览器里一个词都看不到。
#[cfg(target_os = "windows")]
fn foreground_fullscreen() -> bool {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetClassNameW, GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId,
    };

    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return false;
        }

        // 自己的窗口不算：复习全屏时本来就已经把飘词藏了
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == std::process::id() {
            return false;
        }

        // 桌面与任务栏的矩形同样是满屏的，必须按类名排除
        let mut buf = [0u16; 64];
        let len = GetClassNameW(hwnd, buf.as_mut_ptr(), 64);
        if len > 0 {
            let name = String::from_utf16_lossy(&buf[..len as usize]);
            if matches!(name.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd") {
                return false;
            }
        }

        let mut r: RECT = std::mem::zeroed();
        if GetWindowRect(hwnd, &mut r) == 0 {
            return false;
        }
        let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        if mon.is_null() {
            return false;
        }
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(mon, &mut info) == 0 {
            return false;
        }
        let m = info.rcMonitor;
        // 允许 2px 误差：有些全屏窗口会留一条 1px 的边
        r.left <= m.left + 2
            && r.top <= m.top + 2
            && r.right >= m.right - 2
            && r.bottom >= m.bottom - 2
    }
}

#[cfg(not(target_os = "windows"))]
fn foreground_fullscreen() -> bool {
    false
}

/// 跟随光标所在屏：只在 display = cursor 时生效，位置尺寸没变就什么都不做
fn follow_cursor_display(app: &AppHandle) {
    if app.state::<AppState>().settings().word_rain_display != WordRainDisplay::Cursor {
        return;
    }
    let Some(win) = app.get_webview_window(WORDRAIN_LABEL) else {
        return;
    };
    let Some((x, y, width, height)) = geometry(app) else {
        return;
    };
    let (Ok(pos), Ok(size)) = (win.outer_position(), win.outer_size()) else {
        return;
    };
    let scale = win.scale_factor().unwrap_or(1.0);
    let want_x = (x * scale).round() as i32;
    let want_y = (y * scale).round() as i32;
    let want_w = (width * scale).round() as i32;
    let want_h = (height * scale).round() as i32;
    let moved = (pos.x - want_x).abs() > 4 || (pos.y - want_y).abs() > 4;
    let resized =
        (size.width as i32 - want_w).abs() > 4 || (size.height as i32 - want_h).abs() > 4;
    if moved || resized {
        let _ = win.set_position(LogicalPosition::new(x, y));
        let _ = win.set_size(LogicalSize::new(width, height));
    }
}

/// 全局光标轮询：窗口本身 mouse-through，收不到 DOM 事件，
/// 悬停判定只能靠这里把光标绝对坐标推给渲染层。
fn start_poll(app: AppHandle) {
    if POLLING.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(move || {
        let mut last_fullscreen = false;
        let mut tick: u32 = 0;
        loop {
            if !crate::RUNNING.load(Ordering::SeqCst)
                || app.get_webview_window(WORDRAIN_LABEL).is_none()
            {
                break;
            }
            if let Some((x, y)) = cursor_pos() {
                let _ = app.emit_to(
                    WORDRAIN_LABEL,
                    "wordrain:cursor",
                    json!({ "x": x, "y": y }),
                );
            }

            tick = tick.wrapping_add(1);
            // 约 480ms 查一次全屏：只在状态翻转时通知，不做无意义的重复推送
            if tick % 12 == 0 {
                let fullscreen = foreground_fullscreen();
                if fullscreen != last_fullscreen {
                    last_fullscreen = fullscreen;
                    let _ = app.emit_to(
                        WORDRAIN_LABEL,
                        "wordrain:fullscreen",
                        json!({ "fullscreen": fullscreen }),
                    );
                }
            }
            // 约 1 秒纠一次屏幕位置：切屏、拖窗口、改分辨率都能跟上
            if tick % 25 == 0 {
                follow_cursor_display(&app);
            }

            std::thread::sleep(Duration::from_millis(POLL_MS));
        }
        POLLING.store(false, Ordering::SeqCst);
    });
}

pub fn spawn(app: &AppHandle) {
    if app.get_webview_window(WORDRAIN_LABEL).is_some() {
        return;
    }
    let Some((x, y, width, height)) = geometry(app) else {
        log_error(app, "primary_monitor_unavailable");
        return;
    };

    let builder = WebviewWindowBuilder::new(
        app,
        WORDRAIN_LABEL,
        WebviewUrl::App("index.html#/wordrain".into()),
    )
    .title("赶词工飘词")
    .inner_size(width, height)
    .position(x, y)
    .decorations(false)
    .transparent(true)
    .shadow(false)
    .always_on_top(true)
    .skip_taskbar(true)
    .resizable(false)
    .maximizable(false)
    .minimizable(false)
    .closable(false)
    .focusable(false)
    .visible(false);

    let win = match builder.build() {
        Ok(w) => w,
        Err(err) => {
            log_error(app, &err.to_string());
            return;
        }
    };

    // 整窗鼠标穿透。飘词带横跨屏幕顶部，一旦拦点击就是灾难；
    // 悬停改由全局光标坐标驱动，不依赖 DOM 事件。
    let _ = win.set_ignore_cursor_events(true);

    // 记一条创建日志：出问题时能直接看出窗口建没建、被摆到了哪
    {
        let state = app.state::<AppState>();
        crate::db::log_event(
            &lock(&state.db),
            "wordrain_spawned",
            Some(json!({
                "x": x.round(),
                "y": y.round(),
                "w": width.round(),
                "h": height.round(),
            })),
        );
    }

    start_poll(app.clone());

    // 创建时 DPI 还没定，窗口可能被撑开；延迟一拍按逻辑像素再钉一次尺寸与位置
    let handle = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(80));
        if let Some(w) = handle.get_webview_window(WORDRAIN_LABEL) {
            if let Some((x, y, width, height)) = geometry(&handle) {
                let _ = w.set_position(LogicalPosition::new(x, y));
                let _ = w.set_size(LogicalSize::new(width, height));
            }
            let _ = w.set_ignore_cursor_events(true);
            let _ = w.show();
        }
    });
}

/// 开关飘词。窗口的创建/销毁不能在 IPC 回调里同步做，否则 WebView2
/// 关自己时主线程会卡死（和悬浮球踩过的是同一个坑）。
pub fn set_enabled(app: &AppHandle, enabled: bool) {
    let handle = app.clone();
    std::thread::spawn(move || {
        if enabled {
            spawn(&handle);
        } else {
            destroy(&handle);
        }
    });
}

pub fn destroy(app: &AppHandle) {
    if let Some(win) = app.get_webview_window(WORDRAIN_LABEL) {
        let _ = win.destroy();
    }
}

pub fn set_visible(app: &AppHandle, visible: bool) {
    if let Some(win) = app.get_webview_window(WORDRAIN_LABEL) {
        if visible {
            let _ = win.show();
        } else {
            let _ = win.hide();
        }
    }
}

/// 字号 / 轨道数 / 顶部偏移变了要重新摆窗口
pub fn apply_settings(app: &AppHandle) {
    if app.get_webview_window(WORDRAIN_LABEL).is_none() {
        return;
    }
    let handle = app.clone();
    std::thread::spawn(move || {
        if let Some(w) = handle.get_webview_window(WORDRAIN_LABEL) {
            if let Some((x, y, width, height)) = geometry(&handle) {
                let _ = w.set_position(LogicalPosition::new(x, y));
                let _ = w.set_size(LogicalSize::new(width, height));
            }
        }
    });
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WordRainLayout {
    pub lane_height: f64,
    pub bubble_height: f64,
}

#[tauri::command]
pub fn wordrain_layout(app: AppHandle) -> WordRainLayout {
    let s = app.state::<AppState>().settings();
    let fs = s.word_rain_font_size as f64;
    WordRainLayout {
        lane_height: (fs * 2.2).ceil().max(fs + 16.0),
        bubble_height: BUBBLE_HEIGHT,
    }
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WordRainState {
    pub snooze_until: i64,
    pub fullscreen: bool,
}

#[tauri::command]
pub fn wordrain_state(_app: AppHandle) -> WordRainState {
    WordRainState {
        snooze_until: *lock(&SNOOZE_UNTIL),
        fullscreen: foreground_fullscreen(),
    }
}

/// 静默一段时间（分钟）。0 或负数表示立刻解除。
#[tauri::command]
pub fn wordrain_snooze(app: AppHandle, minutes: i64) {
    let until = if minutes <= 0 {
        0
    } else {
        util::now() + minutes.clamp(1, 720) * 60_000
    };
    *lock(&SNOOZE_UNTIL) = until;
    let _ = app.emit_to(WORDRAIN_LABEL, "wordrain:snooze", json!({ "until": until }));
}

/// 悬停命中时临时解除穿透，让词条能接住点击；离开立刻恢复。
///
/// 这是「点击跳详情」唯一可行的做法：不解除穿透就永远收不到 click，
/// 而长期不穿透就等于让飘词带挡住屏幕顶部的所有点击。
#[tauri::command]
pub fn wordrain_clickable(app: AppHandle, on: bool) {
    if let Some(win) = app.get_webview_window(WORDRAIN_LABEL) {
        let _ = win.set_ignore_cursor_events(!on);
    }
}

fn clamp_ids(ids: &[i64]) -> Vec<i64> {
    ids.iter()
        .take(24)
        .copied()
        .filter(|i| *i > 0)
        .collect()
}

/// 按来源拼查询。`None` = 不限来源（该词表内任何有释义的词）。
fn build_query(
    source: Option<WordRainSource>,
    list_id: Option<i64>,
    exclude: &[i64],
    limit: i64,
    now: i64,
    today: i64,
) -> String {
    let mut sql = String::from(
        "select w.id, w.term, w.phonetic, w.meaning
           from words w
           left join word_states st on st.word_id = w.id
          where w.meaning <> '' and coalesce(w.need_meaning, 0) = 0",
    );

    if let Some(l) = list_id {
        sql.push_str(&format!(" and w.list_id = {l}"));
    }

    let ids = clamp_ids(exclude);
    if !ids.is_empty() {
        let list: Vec<String> = ids.iter().map(|i| i.to_string()).collect();
        sql.push_str(&format!(" and w.id not in ({})", list.join(",")));
    }

    match source {
        Some(WordRainSource::Wrong) => sql.push_str(" and coalesce(st.lapses, 0) > 0"),
        Some(WordRainSource::Due) => {
            sql.push_str(&format!(" and st.due_at is not null and st.due_at <= {now}"));
        }
        Some(WordRainSource::Today) => {
            sql.push_str(&format!(" and coalesce(st.learned_at, 0) >= {today}"));
        }
        // 混合：三类并集里随机取。不能按权重排序，否则一晚上全是错词
        Some(WordRainSource::Mix) => sql.push_str(&format!(
            " and (coalesce(st.lapses, 0) > 0
                or (st.due_at is not null and st.due_at <= {now})
                or coalesce(st.learned_at, 0) >= {today})"
        )),
        None => {}
    }

    sql.push_str(&format!(" order by random() limit {limit}"));
    sql
}

fn run_query(conn: &rusqlite::Connection, sql: &str) -> Result<Vec<WordRainWord>, String> {
    let mut stmt = conn.prepare(sql).map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            Ok(WordRainWord {
                id: r.get(0)?,
                term: r.get(1)?,
                phonetic: r.get(2)?,
                meaning: r.get(3)?,
            })
        })
        .map_err(|e| e.to_string())?;
    Ok(rows.flatten().collect())
}

/// 取一批可以飘的词。只读：不改 due_at、不写 reps、不碰任何复习进度。
///
/// 按「所选来源 → 混合 → 该词表内任意词」逐级降级。新导入的词表往往三类全空
/// （没学过、没错过、没到期），不兜底的话用户看到的是「开关开了但什么都不飘」。
pub fn pick(app: &AppHandle, count: i64, exclude: &[i64]) -> Result<Vec<WordRainWord>, String> {
    let state = app.state::<AppState>();
    let s = state.settings();
    let now = util::now();
    let today = util::start_of_day(now);
    let limit = count.clamp(1, 12);

    let mut attempts: Vec<Option<WordRainSource>> = vec![Some(s.word_rain_source)];
    if s.word_rain_source != WordRainSource::Mix {
        attempts.push(Some(WordRainSource::Mix));
    }
    attempts.push(None);

    let conn = lock(&state.db);
    for source in attempts {
        let sql = build_query(source, s.active_list_id, exclude, limit, now, today);
        let got = run_query(&conn, &sql)?;
        if !got.is_empty() {
            return Ok(got);
        }
    }
    Ok(Vec::new())
}

/// 各来源当前有多少词可飘。设置页拿它解释「为什么现在什么都不飘」。
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WordRainStats {
    pub total: i64,
    pub wrong: i64,
    pub due: i64,
    pub today: i64,
}

#[tauri::command]
pub fn wordrain_stats(app: AppHandle) -> WordRainStats {
    let state = app.state::<AppState>();
    let s = state.settings();
    let now = util::now();
    let today = util::start_of_day(now);
    let conn = lock(&state.db);

    let scope = match s.active_list_id {
        Some(l) => format!(" and w.list_id = {l}"),
        None => String::new(),
    };
    let count = |extra: &str| -> i64 {
        let sql = format!(
            "select count(*) from words w
               left join word_states st on st.word_id = w.id
              where w.meaning <> '' and coalesce(w.need_meaning, 0) = 0{scope}{extra}"
        );
        conn.query_row(&sql, [], |r| r.get(0)).unwrap_or(0)
    };

    WordRainStats {
        total: count(""),
        wrong: count(" and coalesce(st.lapses, 0) > 0"),
        due: count(&format!(" and st.due_at is not null and st.due_at <= {now}")),
        today: count(&format!(" and coalesce(st.learned_at, 0) >= {today}")),
    }
}

#[tauri::command]
pub fn wordrain_pick(
    app: AppHandle,
    count: i64,
    exclude: Vec<i64>,
) -> Result<Vec<WordRainWord>, String> {
    pick(&app, count, &exclude)
}

#[cfg(test)]
mod tests {
    use super::{band_height, clamp_ids};
    use crate::models::Settings;

    #[test]
    fn band_height_grows_with_lanes() {
        let mut s = Settings::default();
        let one = band_height(&s);
        s.word_rain_lanes = 3;
        let three = band_height(&s);
        assert!(three > one, "轨道多了窗口必须变高");
    }

    #[test]
    fn band_height_covers_all_lanes() {
        let s = Settings::default();
        let lane_h = (s.word_rain_font_size as f64 * 2.2).ceil();
        assert!(band_height(&s) >= lane_h * s.word_rain_lanes as f64);
    }

    #[test]
    fn clamp_ids_drops_junk_and_caps_length() {
        let ids: Vec<i64> = (0..40).collect();
        let kept = clamp_ids(&ids);
        assert!(kept.len() <= 24);
        assert!(kept.iter().all(|i| *i > 0), "0 与负数不是有效 word id");
    }
}
