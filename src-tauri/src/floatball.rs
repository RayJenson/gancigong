use crate::models::FloatBallState;
use crate::state::{lock, AppState};
use base64::Engine as _;
use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_dialog::DialogExt;

pub const BALL_LABEL: &str = "floatball";
pub const MENU_LABEL: &str = "floatmenu";

/// 默认球体直径（逻辑像素），与 Settings::default 里的 float_ball_size 保持一致
const DEFAULT_BALL_SIZE: f64 = 46.0;
/// 球直径 → 窗口边长的倍数：窗口要留一圈给倒计时环（原来 54px 球配 72px 窗口就是这个比例）
const BALL_WINDOW_RATIO: f64 = 4.0 / 3.0;
/// 自定义图标文件名（数据目录 floatball/ 下）；只有一个槽位，换图即覆盖
pub const IMAGE_NAME: &str = "ball.png";
/// 裁剪结果是 256×256 PNG，正常几十 KB；超过这个数就当异常数据拒收
const MAX_IMAGE_BYTES: usize = 4 * 1024 * 1024;
/// 选图时的原始文件上限，和主题背景保持一致
const MAX_SOURCE_BYTES: u64 = 20 * 1024 * 1024;
const MENU_WIDTH: f64 = 252.0;
const MENU_HEIGHT: f64 = 344.0;
/// 球与屏幕工作区边缘至少保留的逻辑像素
const EDGE_MARGIN: f64 = 10.0;
/// 拖动时位置落库的最小间隔，避免每秒几十次写盘
const SAVE_INTERVAL: Duration = Duration::from_millis(700);

static LAST_SAVE: Mutex<Option<Instant>> = Mutex::new(None);
/// 最近一次 Moved 的时间与待处理标记，供吸附线程判断位置是否已停稳
static LAST_MOVE: Mutex<Option<Instant>> = Mutex::new(None);
static CLAMP_PENDING: AtomicBool = AtomicBool::new(false);

/// 拖动中系统拖动循环会持续按指针摆窗口，此时再钳制会互相抢位置（表现为贴边抖动）；
/// 直接读全局左键状态判断是否还在拖
#[cfg(target_os = "windows")]
fn dragging() -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
    unsafe { (GetAsyncKeyState(VK_LBUTTON as i32) as u16 & 0x8000) != 0 }
}

#[cfg(not(target_os = "windows"))]
fn dragging() -> bool {
    false
}

/// 当前窗口所在显示器的工作区（物理像素，已排除任务栏）
#[cfg(target_os = "windows")]
fn work_area(win: &WebviewWindow) -> Option<(i32, i32, i32, i32)> {
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    let hwnd = win.hwnd().ok()?;
    unsafe {
        let monitor = MonitorFromWindow(hwnd.0, MONITOR_DEFAULTTONEAREST);
        if monitor.is_null() {
            return None;
        }
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(monitor, &mut info) == 0 {
            return None;
        }
        let r = info.rcWork;
        Some((r.left, r.top, r.right - r.left, r.bottom - r.top))
    }
}

#[cfg(not(target_os = "windows"))]
fn work_area(win: &WebviewWindow) -> Option<(i32, i32, i32, i32)> {
    let m = win.current_monitor().ok().flatten()?;
    Some((
        m.position().x,
        m.position().y,
        m.size().width as i32,
        m.size().height as i32,
    ))
}

fn ball_rect(win: &WebviewWindow) -> Option<(i32, i32, i32, i32)> {
    let pos = win.outer_position().ok()?;
    let size = win.outer_size().ok()?;
    Some((pos.x, pos.y, size.width as i32, size.height as i32))
}

/// 设置里的球直径（逻辑像素）；越界 / 缺失都回退默认，别让球算出 0 宽
fn ball_diameter(app: &AppHandle) -> f64 {
    let settings = app.state::<AppState>().settings();
    let size = settings.float_ball_size as f64;
    if (32.0..=120.0).contains(&size) {
        size
    } else {
        DEFAULT_BALL_SIZE
    }
}

/// 窗口边长：球占窗口 75%，剩下 25% 留给外圈倒计时环
fn window_size(ball: f64) -> f64 {
    (ball * BALL_WINDOW_RATIO).round().clamp(44.0, 168.0)
}

/// 把球钳进工作区，返回钳制后的位置；需要移动时顺手 set_position
fn clamp_ball(win: &WebviewWindow) -> Option<(i32, i32, i32, i32)> {
    let (x, y, w, h) = ball_rect(win)?;
    let Some((wx, wy, ww, wh)) = work_area(win) else {
        return Some((x, y, w, h));
    };
    let scale = win.scale_factor().unwrap_or(1.0);
    let margin = (EDGE_MARGIN * scale).round() as i32;
    let lo_x = wx + margin;
    let hi_x = (wx + ww - w - margin).max(lo_x);
    let lo_y = wy + margin;
    let hi_y = (wy + wh - h - margin).max(lo_y);
    let nx = x.clamp(lo_x, hi_x);
    let ny = y.clamp(lo_y, hi_y);
    if (nx, ny) != (x, y) {
        let _ = win.set_position(PhysicalPosition::new(nx, ny));
    }
    Some((nx, ny, w, h))
}

fn default_position(app: &AppHandle) -> (f64, f64) {
    let win = window_size(ball_diameter(app));
    if let Ok(Some(m)) = app.primary_monitor() {
        let scale = if m.scale_factor() > 0.0 { m.scale_factor() } else { 1.0 };
        let px = m.position().x as f64 + m.size().width as f64 - (win + 16.0) * scale;
        let py = m.position().y as f64 + m.size().height as f64 * 0.4;
        return (px / scale, py / scale);
    }
    (1200.0, 360.0)
}

/// 更新内存里的位置并按节流间隔落库；返回是否改了坐标
fn remember_position(app: &AppHandle, win: &WebviewWindow, x: i32, y: i32) {
    let scale = win.scale_factor().unwrap_or(1.0);
    let lx = (x as f64 / scale).round() as i64;
    let ly = (y as f64 / scale).round() as i64;
    {
        let state = app.state::<AppState>();
        let mut s = lock(&state.settings);
        if s.float_x == Some(lx) && s.float_y == Some(ly) {
            return;
        }
        s.float_x = Some(lx);
        s.float_y = Some(ly);
    }
    let now = Instant::now();
    {
        let mut last = lock(&LAST_SAVE);
        if let Some(t) = *last {
            if now.duration_since(t) < SAVE_INTERVAL {
                return;
            }
        }
        *last = Some(now);
    }
    let handle = app.clone();
    std::thread::spawn(move || persist(&handle));
}

/// 把当前设置整份写回数据库（拖动不记 settings_changed 日志，避免刷屏）
pub fn persist(app: &AppHandle) {
    let state = app.state::<AppState>();
    let settings = state.settings();
    let conn = lock(&state.db);
    crate::settings::save(&conn, &settings);
}

fn attach_ball_events(app: &AppHandle, win: &WebviewWindow) {
    win.on_window_event(move |event| {
        if let WindowEvent::Moved(_) = event {
            *lock(&LAST_MOVE) = Some(Instant::now());
            CLAMP_PENDING.store(true, Ordering::SeqCst);
        }
    });

    let handle = app.clone();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_millis(80));
            if !CLAMP_PENDING.swap(false, Ordering::SeqCst) {
                continue;
            }
            // 仍按着左键 = 拖动未结束，交给系统拖动循环，松手后再吸附
            if dragging() {
                CLAMP_PENDING.store(true, Ordering::SeqCst);
                continue;
            }
            let settled = match *lock(&LAST_MOVE) {
                Some(t) => t.elapsed() >= Duration::from_millis(120),
                None => true,
            };
            if !settled {
                CLAMP_PENDING.store(true, Ordering::SeqCst);
                continue;
            }
            let Some(w) = handle.get_webview_window(BALL_LABEL) else {
                break;
            };
            if let Some((x, y, _, _)) = clamp_ball(&w) {
                remember_position(&handle, &w, x, y);
            }
        }
    });
}

pub fn spawn(app: &AppHandle) {
    if app.get_webview_window(BALL_LABEL).is_some() {
        return;
    }
    let saved = {
        let state = app.state::<AppState>();
        let s = state.settings();
        (s.float_x, s.float_y)
    };
    let (x, y) = match saved {
        (Some(x), Some(y)) => (x as f64, y as f64),
        _ => default_position(app),
    };
    let win_size = window_size(ball_diameter(app));

    let builder = WebviewWindowBuilder::new(
        app,
        BALL_LABEL,
        WebviewUrl::App("index.html#/float".into()),
    )
    .title("赶词工悬浮球")
    .inner_size(win_size, win_size)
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
            let state = app.state::<AppState>();
            crate::db::log_event(
                &lock(&state.db),
                "floatball_window_error",
                Some(json!({ "message": err.to_string() })),
            );
            return;
        }
    };

    attach_ball_events(app, &win);

    // 先按保存位置摆好、钳进屏幕，再显示，避免开机时闪一下错位
    let h = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(80));
        if let Some(w) = h.get_webview_window(BALL_LABEL) {
            // 创建时 DPI 还不知道，窗口可能被撑宽；这里按逻辑像素再钉一次
            let size = window_size(ball_diameter(&h));
            let _ = w.set_size(LogicalSize::new(size, size));
            clamp_ball(&w);
            let _ = w.show();
            if let Some((x, y, _, _)) = clamp_ball(&w) {
                remember_position(&h, &w, x, y);
            }
        }
    });
}

/// 开关悬浮球。窗口的创建/销毁不能在调用方自己的 IPC 回调里同步做，
/// 否则 WebView2 关自己时主线程会卡死（菜单里点“隐藏悬浮球”同理）。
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
    close_menu(app);
    if let Some(win) = app.get_webview_window(BALL_LABEL) {
        let _ = win.destroy();
    }
}

pub fn set_visible(app: &AppHandle, visible: bool) {
    if !visible {
        // 从菜单发起复习时，这里不能同步销毁菜单自己
        let handle = app.clone();
        std::thread::spawn(move || close_menu(&handle));
    }
    if let Some(win) = app.get_webview_window(BALL_LABEL) {
        if visible {
            let _ = win.show();
        } else {
            let _ = win.hide();
        }
    }
}

pub fn close_menu(app: &AppHandle) {
    if let Some(win) = app.get_webview_window(MENU_LABEL) {
        let _ = win.destroy();
    }
}

/* ── 外观：球的大小与自定义图标 ─────────────────────────────── */

pub fn image_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("floatball")
}

/// 自定义图标 → data URL；没设、文件读不到或体积异常都返回 None（回退默认图标）
pub fn read_image_url(data_dir: &Path, name: &str) -> Option<String> {
    if name.is_empty() {
        return None;
    }
    let path = image_dir(data_dir).join(name);
    let meta = fs::metadata(&path).ok()?;
    if !meta.is_file() || meta.len() > MAX_IMAGE_BYTES as u64 {
        return None;
    }
    let bytes = fs::read(&path).ok()?;
    Some(format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}

/// 把前端裁剪好的圆形 PNG 落盘（覆盖旧图标）
pub fn store_image(data_dir: &Path, bytes: &[u8]) -> Result<(), String> {
    if bytes.is_empty() {
        return Err("图标数据是空的".into());
    }
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err("图标太大，换一张简单点的图片吧".into());
    }
    let dir = image_dir(data_dir);
    fs::create_dir_all(&dir).map_err(|e| format!("无法创建图标目录：{e}"))?;
    clear_image(data_dir);
    fs::write(dir.join(IMAGE_NAME), bytes).map_err(|e| format!("保存图标失败：{e}"))
}

pub fn clear_image(data_dir: &Path) {
    let Ok(entries) = fs::read_dir(image_dir(data_dir)) else {
        return;
    };
    for entry in entries.flatten() {
        if entry.file_name().to_string_lossy().starts_with("ball") {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// 选中一张本地图片读成 data URL，交给前端做圆形裁剪；这一步不落盘
pub fn file_data_url(path: &Path) -> Result<String, String> {
    let meta = fs::metadata(path).map_err(|e| format!("读取图片失败：{e}"))?;
    if !meta.is_file() {
        return Err("请选择一张图片文件".into());
    }
    if meta.len() > MAX_SOURCE_BYTES {
        return Err("图片超过 20 MB，换一张小一点的吧".into());
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    let mime = match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "gif" => "image/gif",
        _ => return Err("只支持 PNG / JPG / WebP / BMP / GIF 图片".into()),
    };
    let bytes = fs::read(path).map_err(|e| format!("读取图片失败：{e}"))?;
    Ok(format!(
        "data:{mime};base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}

/// 尺寸或图标变了，通知悬浮球窗口自己刷新（图标换 src，尺寸靠窗口边长带出来）
pub fn notify_appearance(app: &AppHandle) {
    let state = app.state::<AppState>();
    let settings = state.settings();
    let _ = app.emit_to(
        BALL_LABEL,
        "floatball:appearance",
        json!({
            "size": settings.float_ball_size,
            "imageUrl": read_image_url(&state.data_dir, &settings.float_ball_image),
        }),
    );
}

/// 设置里改了球直径：以原中心为基准重排窗口，再重新钳进屏幕
pub fn apply_size(app: &AppHandle) {
    let Some(win) = app.get_webview_window(BALL_LABEL) else {
        return;
    };
    let scale = win.scale_factor().unwrap_or(1.0);
    let logical = window_size(ball_diameter(app));
    let phys = (logical * scale).round() as i32;
    match ball_rect(&win) {
        Some((x, y, w, h)) => {
            if (w - phys).abs() <= 1 && (h - phys).abs() <= 1 {
                return;
            }
            let _ = win.set_size(LogicalSize::new(logical, logical));
            let _ = win.set_position(PhysicalPosition::new(x + (w - phys) / 2, y + (h - phys) / 2));
        }
        None => {
            let _ = win.set_size(LogicalSize::new(logical, logical));
        }
    }
    if let Some((x, y, _, _)) = clamp_ball(&win) {
        remember_position(app, &win, x, y);
    }
    notify_appearance(app);
}

fn open_menu(app: &AppHandle) {
    close_menu(app);

    let Some(ball) = app.get_webview_window(BALL_LABEL) else {
        return;
    };
    let Some((bx, by, bw, bh)) = ball_rect(&ball) else {
        return;
    };
    let Some((wx, wy, ww, wh)) = work_area(&ball) else {
        return;
    };
    let scale = ball.scale_factor().unwrap_or(1.0);
    let mw = (MENU_WIDTH * scale).round() as i32;
    let mh = (MENU_HEIGHT * scale).round() as i32;
    let gap = (8.0 * scale).round() as i32;
    let margin = (EDGE_MARGIN * scale).round() as i32;

    // 优先出现在球的左侧，左边放不下再翻到右侧
    let left_x = bx - mw - gap;
    let x = if left_x >= wx + margin {
        left_x
    } else {
        bx + bw + gap
    };
    let hi_x = (wx + ww - mw - margin).max(wx + margin);
    let x = x.clamp(wx + margin, hi_x);

    let center_y = by + bh / 2;
    let hi_y = (wy + wh - mh - margin).max(wy + margin);
    let y = (center_y - mh / 2).clamp(wy + margin, hi_y);

    let builder = WebviewWindowBuilder::new(
        app,
        MENU_LABEL,
        WebviewUrl::App("index.html#/float-menu".into()),
    )
    .title("赶词工快捷菜单")
    .inner_size(MENU_WIDTH, MENU_HEIGHT)
    .decorations(false)
    .transparent(true)
    .shadow(false)
    .always_on_top(true)
    .skip_taskbar(true)
    .resizable(false)
    .maximizable(false)
    .minimizable(false)
    .closable(false)
    .focused(true)
    .visible(false);

    let win = match builder.build() {
        Ok(w) => w,
        Err(err) => {
            let state = app.state::<AppState>();
            crate::db::log_event(
                &lock(&state.db),
                "floatball_menu_error",
                Some(json!({ "message": err.to_string() })),
            );
            return;
        }
    };

    let _ = win.set_position(PhysicalPosition::new(x, y));
    let _ = win.show();
    let _ = win.set_focus();

    // 点菜单外任意位置即收起；刚创建时的失焦事件忽略
    let born = Instant::now();
    let handle = app.clone();
    win.on_window_event(move |event| {
        if let WindowEvent::Focused(false) = event {
            if born.elapsed() < Duration::from_millis(250) {
                return;
            }
            let h = handle.clone();
            std::thread::spawn(move || close_menu(&h));
        }
    });
}

pub fn toggle_menu(app: &AppHandle) {
    if app.get_webview_window(MENU_LABEL).is_some() {
        close_menu(app);
    } else {
        open_menu(app);
    }
}

#[tauri::command]
pub fn float_menu_toggle(app: AppHandle) {
    // 同样挪到后台线程：菜单可能是被自己页面的点击打开的，别在主线程里建/毁窗口
    std::thread::spawn(move || toggle_menu(&app));
}

#[tauri::command]
pub fn float_menu_close(app: AppHandle) {
    std::thread::spawn(move || close_menu(&app));
}

/// 显示主窗口并跳到指定路由（悬浮球菜单用）
#[tauri::command]
pub fn open_main(app: AppHandle, path: Option<String>) {
    crate::review_windows::show_main(&app);
    let Some(path) = path else {
        return;
    };
    if !path.starts_with('/') || path.len() > 120 {
        return;
    }
    let _ = app.emit_to("main", "app:navigate", path);
}

/// 悬浮球窗口启动时拿一次外观（直径 + 自定义图标），不必为此拉整个设置包
#[tauri::command]
pub fn float_ball_state(app: AppHandle) -> Result<FloatBallState, String> {
    let state = app.state::<AppState>();
    let settings = state.settings();
    Ok(FloatBallState {
        size: settings.float_ball_size,
        image_url: read_image_url(&state.data_dir, &settings.float_ball_image),
    })
}

/// 选一张本地图片，只读成 data URL 交给前端裁剪，不落盘也不改设置
#[tauri::command]
pub async fn float_ball_image_pick(app: AppHandle) -> Result<Option<String>, String> {
    let handle = app.clone();
    let picked = tauri::async_runtime::spawn_blocking(move || {
        handle
            .dialog()
            .file()
            .set_title("选择悬浮球图标")
            .add_filter("图片", &["png", "jpg", "jpeg", "webp", "bmp", "gif"])
            .blocking_pick_file()
    })
    .await
    .map_err(|e| e.to_string())?;
    let Some(path) = picked.and_then(|f| f.into_path().ok()) else {
        return Ok(None);
    };
    file_data_url(&path).map(Some)
}

/// 保存前端裁剪好的圆形 PNG（data URL），返回可直接放进 img src 的地址
#[tauri::command]
pub fn float_ball_image_save(app: AppHandle, data: String) -> Result<String, String> {
    let (head, payload) = data
        .split_once(',')
        .ok_or_else(|| "图标数据格式不对".to_string())?;
    if !head.starts_with("data:image/") {
        return Err("只接受图片数据".into());
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(payload.trim())
        .map_err(|e| format!("解码图标失败：{e}"))?;

    let state = app.state::<AppState>();
    store_image(&state.data_dir, &bytes)?;

    let before = state.settings();
    if before.float_ball_image != IMAGE_NAME {
        let mut next = before.clone();
        next.float_ball_image = IMAGE_NAME.to_string();
        {
            let conn = lock(&state.db);
            crate::settings::save(&conn, &next);
            crate::settings::log_change(&conn, &before, &next);
        }
        *lock(&state.settings) = next;
    }

    let url = read_image_url(&state.data_dir, IMAGE_NAME).ok_or("图标写入后读不出来")?;
    notify_appearance(&app);
    Ok(url)
}

/// 恢复默认软件图标
#[tauri::command]
pub fn float_ball_image_clear(app: AppHandle) -> Result<bool, String> {
    let state = app.state::<AppState>();
    clear_image(&state.data_dir);
    let before = state.settings();
    if !before.float_ball_image.is_empty() {
        let mut next = before.clone();
        next.float_ball_image = String::new();
        {
            let conn = lock(&state.db);
            crate::settings::save(&conn, &next);
            crate::settings::log_change(&conn, &before, &next);
        }
        *lock(&state.settings) = next;
    }
    notify_appearance(&app);
    Ok(true)
}