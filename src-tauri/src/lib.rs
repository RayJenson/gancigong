mod ai;
mod autostart;
mod context;
mod context_io;
mod csv_io;
mod db;
mod dictionary;
mod floatball;
mod flow;
mod gloss;
mod ipc;
mod kiosk;
mod models;
mod review_windows;
mod rounds;
mod scheduler;
mod settings;
mod state;
mod theme;
mod tray;
mod translate;
mod tts;
mod tts_drm;
mod updater;
mod util;
mod wordbooks;
mod wordrain;
mod words;

use crate::dictionary::Dictionary;
use crate::state::{lock, AppState};
use serde_json::json;
use std::str::FromStr;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Manager, RunEvent, WindowEvent};
use tauri_plugin_autostart::MacosLauncher;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

pub static RUNNING: AtomicBool = AtomicBool::new(true);

/// 默认的 WebView2 启动参数（不含禁代理那条，见 [`webview_args`]）
const BASE_WEBVIEW_ARGS: &str =
    "--disable-gpu --enable-low-end-device-mode --js-flags=--max-old-space-size=128";

/// 关掉 WebView2 代理的开关。单独拎出来是为了让回归测试能断言它没被误删。
pub const NO_PROXY_ARG: &str = "--no-proxy-server";

/// 算出最终要下发的 `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS`。
///
/// 必须保证结果里有 [`NO_PROXY_ARG`]，原因见 [`run`] 里的注释：
/// 开着系统代理时 Chromium 会把 `ipc.localhost` 交给代理，绕过 Tauri 的自定义协议
/// 处理器，最终落到本机 80 端口（常是 IIS）返回一堆没有 CORS 头的 HTML。
pub fn webview_args(existing: Option<&str>) -> String {
    match existing {
        // 外部已配了参数：保留它们的，只补上缺失的禁代理开关
        Some(s) if !s.contains(NO_PROXY_ARG) => format!("{} {}", s.trim(), NO_PROXY_ARG),
        Some(s) => s.to_string(),
        None => format!("{BASE_WEBVIEW_ARGS} {NO_PROXY_ARG}"),
    }
}

/// 装上 ring 作为全局 TLS provider。
///
/// 只在「还没装过」时才装：重复调用会返回 Err，这里忽略即可——
/// 也方便并行测试和热重载路径反复走这个函数。
pub fn install_crypto_provider() {
    // ring 的 provider 不带 post-quantum 算法，rustls 因此标了 deprecated。
    // 对本地语音合成这种场景，PQ 没有实际意义，用它换掉 aws-lc-rs 的编译体积是划算的。
    #[allow(deprecated)]
    {
        // Err 表示已经有别的代码先装过了，不是错误
        let _ = tokio_rustls::rustls::crypto::ring::default_provider().install_default();
    }
}

fn boxed_error(message: String) -> Box<dyn std::error::Error> {
    Box::new(std::io::Error::new(std::io::ErrorKind::Other, message))
}

/// 把 panic 落盘到数据目录。
///
/// GUI 程序的 stderr 基本看不到，用户报「启动闪退」时我们只能猜。
/// 有了这个文件，下次至少能拿到 panic 的位置和原因。
fn install_panic_log() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let dir = db::data_dir();
        let _ = std::fs::create_dir_all(&dir);
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(dir.join("crash.log"))
        {
            use std::io::Write;
            let _ = writeln!(file, "[{}] {}", util::now(), info);
        }
        default_hook(info);
    }));
}

pub fn refresh_tray_tooltip(app: &AppHandle) {
    let status = flow::flow_status(app);
    let text = if status.reason == "learning" {
        "背单词中，复习提醒已暂停".to_string()
    } else {
        match status.next_fire_at {
            None => "当前不在复习时段".to_string(),
            Some(ts) => format!(
                "{} 提醒（{}）",
                util::to_hhmm(ts),
                util::format_countdown(Some(ts), util::now())
            ),
        }
    };
    tray::update_tooltip(app, &text);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    install_panic_log();
    // 显式选 TLS provider，必须早于任何建连。
    // rustls 0.23 只要发现 aws-lc-rs 和 ring **同时**启用，就无法自动决定用谁，
    // 首次握手时 panic（「Could not automatically determine the process-level CryptoProvider」）。
    // 那个 panic 发生在 tokio worker 线程里，主线程看不到，表现成 TTS / 检查更新静默失效。
    // Cargo.toml 里已经把 tokio-rustls 的默认特性（含 aws_lc_rs）关掉、统一走 ring，
    // 这里再显式装一次是双保险：以后谁再加依赖把 aws-lc-rs 拖进来，也不会重新踩这个坑。
    install_crypto_provider();

    // 全局下发 WebView2 参数：逐窗口设置 additionalBrowserArgs 会让第二窗口建 WebView2 失败（0x8007139F）
    //
    // 必须关掉 WebView2 的代理（--no-proxy-server）：
    // 前端零网络请求（所有出网都在 Rust 侧 reqwest / tokio-tungstenite），WebView2 本身不需要代理。
    // 但系统代理开着时，Chromium 会把 http://ipc.localhost / http://tauri.localhost 这些
    // Tauri 内部伪域名当成普通 HTTP 请求交给代理，从而绕过 Tauri 注册的自定义协议处理器——
    // 请求真的发到 127.0.0.1:80（常被 IIS / HTTP.sys 或加速工具占用），返回的 HTML 没有
    // Access-Control-Allow-Origin，于是报「IPC custom protocol failed」并把后续 IPC 全部降级到
    // postMessage（表现为 tts_speak 等命令失败）。
    // 注意：系统代理绕过列表里写的是 `localhost`，它**不匹配** `ipc.localhost`（带点，是独立主机名），
    // 所以靠改系统代理绕过设置治不了，只能在 WebView2 这层关掉。
    let existing = std::env::var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS").ok();
    std::env::set_var(
        "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
        webview_args(existing.as_deref()),
    );
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            review_windows::show_main(app);
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec![]),
        ))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state() == ShortcutState::Pressed {
                        flow::handle_escape(app, "shortcut");
                    }
                })
                .build(),
        )
        .setup(|app| {
            let handle = app.handle().clone();
            // 数据库起不来时别静默闪退：落一份日志 + 弹个能看懂的框
            let state = match AppState::new(&handle) {
                Ok(state) => state,
                Err(err) => {
                    let dir = db::data_dir();
                    let _ = std::fs::create_dir_all(&dir);
                    let _ = std::fs::write(
                        dir.join("startup_error.log"),
                        format!("[{}] 启动失败：{}\n", util::now(), err),
                    );
                    {
                        use tauri_plugin_dialog::DialogExt;
                        let _ = handle
                            .dialog()
                            .message(format!(
                                "数据库初始化失败：{}\n\n数据目录：{}\n\n详情已写入该目录下的 startup_error.log。",
                                err,
                                dir.display()
                            ))
                            .title("赶词工启动失败")
                            .blocking_show();
                    }
                    return Err(boxed_error(err));
                }
            };
            let dict = Dictionary::load(&state.resource_dirs);
            let dict_status = dict.status();
            let _ = state.dict.set(dict);
            app.manage(state);

            {
                let state = app.state::<AppState>();
                let conn = lock(&state.db);
                let stale = conn
                    .execute(
                        "update rounds set status = 'aborted', finished_at = ?1 where status = 'open'",
                        [util::now()],
                    )
                    .unwrap_or(0);
                if stale > 0 {
                    db::log_event(&conn, "stale_rounds_cleaned", Some(json!({ "count": stale })));
                }
                words::ensure_default_list(&conn).map_err(boxed_error)?;
                // 内置词书：首次启动装一次，之后靠 meta 版本号跳过，不动用户自己的词表
                match wordbooks::ensure_bundled(&conn, state.dict(), &state.resource_dirs) {
                    Ok(report) if !report.installed.is_empty() => {
                        db::log_event(
                            &conn,
                            "bundled_wordbooks_installed",
                            Some(json!({
                                "books": report.installed,
                                "words": report.words,
                                "skipped": report.skipped,
                            })),
                        );
                    }
                    Ok(_) => {}
                    Err(e) => {
                        // 词书装失败不该拖垮整个应用：写事件后照常启动
                        db::log_event(&conn, "bundled_wordbooks_failed", Some(json!({ "error": e })));
                    }
                }
            }

            // 逃生快捷键是强制模式的前置条件：注册失败就不允许锁桌面
            let shortcut_ok = Shortcut::from_str(flow::ESCAPE_SHORTCUT)
                .map(|sc| app.global_shortcut().register(sc).is_ok())
                .unwrap_or(false);
            {
                let state = app.state::<AppState>();
                state.escape_ready.store(shortcut_ok, Ordering::SeqCst);
            }

            if let Some(win) = app.get_webview_window("main") {
                let handle2 = handle.clone();
                win.on_window_event(move |event| {
                    if let WindowEvent::CloseRequested { api, .. } = event {
                        // 关窗不退出：常驻托盘是「软件主动来找你」的前提
                        api.prevent_close();
                        if let Some(w) = handle2.get_webview_window("main") {
                            let _ = w.hide();
                        }
                    }
                });
            }

            tray::init(&handle).map_err(|e| boxed_error(e.to_string()))?;

            {
                let state = app.state::<AppState>();
                let settings = state.settings();
                db::log_event(
                    &lock(&state.db),
                    "startup",
                    Some(json!({
                        "db": state.data_dir.join("gancigong.db").to_string_lossy(),
                        "dictionary": dict_status,
                        "escapeShortcutRegistered": shortcut_ok,
                        "mode": settings.mode,
                        "lockLevel": settings.lock_level,
                    })),
                );
                if settings.autostart {
                    autostart::apply(&handle, true);
                }
            }

            scheduler::start_ticker(handle.clone());
            refresh_tray_tooltip(&handle);
            if app.state::<AppState>().settings().float_ball {
                floatball::spawn(&handle);
            }
            if app.state::<AppState>().settings().word_rain {
                wordrain::spawn(&handle);
            }
            Ok(())
        })
        // 语境学习的取流代理：m3u8 与本地视频都从 gancimedia:// 走，
        // 顺带把远端播放列表的跨域问题在自己的协议里解决掉
        .register_asynchronous_uri_scheme_protocol("gancimedia", |_ctx, request, responder| {
            crate::context::serve_media(request, responder);
        })
        .invoke_handler(tauri::generate_handler![
            ipc::settings_all,
            ipc::settings_set,
            tts::tts_speak,
            tts::tts_voices,
            ipc::theme_state,
            ipc::theme_background_pick,
            ipc::theme_background_clear,
            ipc::lists_list,
            ipc::lists_create,
            ipc::lists_rename,
            ipc::lists_delete,
            ipc::lists_reset_progress,
            ipc::lists_set_order,
            ipc::units_list,
            ipc::units_create,
            ipc::units_rename,
            ipc::units_delete,
            ipc::words_list,
            ipc::word_detail,
            ipc::words_create,
            ipc::words_update,
            ipc::words_delete,
            ipc::words_move,
            ipc::words_pick_csv,
            ipc::words_import,
            ipc::words_export,
            ipc::open_data_dir,
            ipc::update_check,
            ipc::open_external,
            ipc::dict_lookup,
            ipc::dict_search,
            ipc::learn_pause,
            ipc::learn_resume,
            ipc::learn_start,
            ipc::learn_wrong_list,
            ipc::learn_wrong_mark,
            ipc::wrongs_list,
            ipc::wrongs_counts,
            ipc::wrongs_remove,
            ipc::learn_finish,
            ipc::learn_progress_get,
            ipc::learn_progress_save,
            ipc::learn_progress_clear,
            ipc::dashboard_state,
            ipc::stats_overview,
            ipc::flow_status,
            ipc::review_start_now,
            ipc::review_plan,
            ipc::review_rate,
            ipc::review_finish,
            ipc::review_delay,
            ipc::review_abort,
            ipc::review_skin,
            ipc::kiosk_status,
            floatball::float_menu_toggle,
            floatball::float_menu_close,
            floatball::open_main,
            floatball::float_ball_state,
            floatball::float_ball_image_pick,
            floatball::float_ball_image_save,
            floatball::float_ball_image_clear,
            wordrain::wordrain_pick,
            wordrain::wordrain_layout,
            wordrain::wordrain_stats,
            wordrain::wordrain_state,
            wordrain::wordrain_snooze,
            wordrain::wordrain_clickable,
            context::context_materials_list,
            context::context_pick_subtitle,
            context::context_pick_video,
            context::context_material_create,
            context::context_material_update,
            context::context_material_touch,
            context::context_material_delay,
            context::context_material_delete,
            context::context_marks_list,
            context::context_mark_toggle,
            context::context_parse_subtitle,
            context::context_proxy_base,
            ai::ai_providers_list,
            ai::ai_provider_save,
            ai::ai_provider_delete,
            ai::ai_models_list,
            ai::ai_models_set,
            ai::ai_fetch_models,
            ai::ai_model_test,
            context::context_translate,
            context::context_gloss,
            context::context_groups_list,
            context::context_group_create,
            context::context_group_update,
            context::context_group_delete,
            context::context_group_open,
            context::context_group_set_last,
            context::context_pick_cover,
            context::context_save_thumbnail,
            context::context_screenshot_save,
            context::context_reveal_file,
            context_io::context_export_pick,
            context_io::context_export_zip,
            context_io::context_import_pick,
            context_io::context_import_inspect,
            context_io::context_import_zip,
            context_io::context_pick_folder,
            context::context_media_url,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| match event {
            RunEvent::ExitRequested { api, code, .. } => {
                // 主窗口只是隐藏，真正常驻由托盘决定；没有显式退出码时不算退出
                if code.is_none() {
                    api.prevent_exit();
                }
            }
            RunEvent::Exit => {
                RUNNING.store(false, Ordering::SeqCst);
                floatball::persist(app);
            }
            _ => {}
        });
}

#[cfg(test)]
mod tests {
    use super::{webview_args, NO_PROXY_ARG, BASE_WEBVIEW_ARGS};

    /// rustls 只允许**一个** TLS provider。tokio-rustls 0.26 的 default 里含 aws_lc_rs，
    /// 而 reqwest 的 rustls-tls 走 ring；两个同时启用会让 rustls 在首次握手时 panic：
    /// 「Could not automatically determine the process-level CryptoProvider」。
    /// 那个 panic 在 tokio worker 线程里，主程序不崩，只是 TTS / 检查更新静默失效，很难查。
    /// 这条守卫直接锁 Cargo.toml，防止有人把 `default-features = false` 删掉。
    #[test]
    fn tokio_rustls_must_not_pull_aws_lc_rs() {
        let cargo = include_str!("../Cargo.toml");
        let line = cargo
            .lines()
            .find(|l| l.trim_start().starts_with("tokio-rustls"))
            .expect("Cargo.toml 里找不到 tokio-rustls 依赖");
        assert!(
            line.contains("default-features = false"),
            "tokio-rustls 必须关掉默认特性（否则拖进 aws-lc-rs）：{line}"
        );
        assert!(
            line.contains("\"ring\""),
            "tokio-rustls 必须显式启用 ring：{line}"
        );
    }

    #[test]
    fn install_crypto_provider_is_idempotent() {
        // 装两次不该 panic（第二次返回 Err，被忽略）
        super::install_crypto_provider();
        super::install_crypto_provider();
    }

    #[test]
    fn adds_no_proxy_when_env_absent() {
        let a = webview_args(None);
        assert!(a.contains(NO_PROXY_ARG), "缺省参数必须自带禁代理：{a}");
        assert!(a.contains("--disable-gpu"), "原来的参数不能丢：{a}");
    }

    #[test]
    fn appends_no_proxy_to_existing_args() {
        let a = webview_args(Some("--disable-gpu"));
        assert!(a.contains(NO_PROXY_ARG), "外部参数缺禁代理时要补上：{a}");
        assert!(a.starts_with("--disable-gpu"), "外部参数要保留且在前：{a}");
    }

    #[test]
    fn does_not_duplicate_when_already_present() {
        let a = webview_args(Some("--disable-gpu --no-proxy-server"));
        assert_eq!(a.matches(NO_PROXY_ARG).count(), 1, "不能重复追加：{a}");
    }

    /// 这条是给未来的自己看的：删掉 --no-proxy-server 会让 Edge TTS / 检查更新
    /// 这些 IPC 在开了系统代理的机器上整体失效（浏览器报 IPC custom protocol failed）。
    #[test]
    fn base_args_alone_are_not_enough() {
        assert!(
            !BASE_WEBVIEW_ARGS.contains(NO_PROXY_ARG),
            "BASE_WEBVIEW_ARGS 不该包含禁代理，最终参数由 webview_args 拼"
        );
    }
}
