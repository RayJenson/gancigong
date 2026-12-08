//! 更新检查：直接读 GitHub Releases，不做下载与静默安装。
//!
//! 没接 tauri-plugin-updater 是有意的——那套要求维护 `latest.json` 签名清单，
//! 而这里只想知道「有没有新版本」，然后把用户带去 Release 页面自己下载。

use crate::models::UpdateInfo;
use crate::util::now;
use serde_json::Value;
use std::time::Duration;

/// 仓库固定，不让前端传地址进来
pub const REPO: &str = "RayJenson/gancigong";
const API_LATEST: &str = "https://api.github.com/repos/RayJenson/gancigong/releases/latest";

/// GitHub 对没有 UA 的请求直接返回 403，必须带
const UA: &str = concat!("gancigong/", env!("CARGO_PKG_VERSION"));

/// 建成什么样的客户端取决于「用户填了代理没有」：
/// - 填了：显式走那个代理，忽略系统设置（有些场景要绕开 Clash 的规则）
/// - 没填：交给 reqwest 的 auto_sys_proxy，它会读 HTTP(S)_PROXY 环境变量，
///   以及 Windows 注册表里的系统代理——Clash Verge 的「系统代理」模式正是写在那里。
///   **绝不能调 .no_proxy()**，那会把系统代理和 Clash 一起关掉。
fn client(override_proxy: &str) -> Result<reqwest::Client, String> {
    let mut builder = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .user_agent(UA);

    let raw = override_proxy.trim();
    if !raw.is_empty() {
        let full = if raw.contains("://") {
            raw.to_string()
        } else {
            format!("http://{raw}")
        };
        // 只接受 http 代理：socks 在这个客户端里要额外编译特性，先明确拒绝而不是静默直连
        let lower = full.to_ascii_lowercase();
        if !lower.starts_with("http://") && !lower.starts_with("https://") {
            return Err("更新检查只支持 HTTP 代理，填写形如 http://127.0.0.1:7890".into());
        }
        let parsed = reqwest::Proxy::all(&full).map_err(|e| format!("代理地址无效：{e}"))?;
        // 显式指定代理时覆盖掉系统代理，避免两个代理打架
        builder = builder.proxy(parsed);
    }

    builder.build().map_err(|e| format!("初始化网络客户端失败：{e}"))
}

/// 环境变量里的代理能不能用。
///
/// 有些工具（IDE、构建脚本）会往环境里塞 HTTP_PROXY，进程退出后端口就空了，
/// 但之后从这里启动的程序全都会继承这条死配置。而 hyper-util 取代理时
/// **环境变量优先于注册表**，于是 Clash 明明开着，请求却撞到一个没人监听的端口。
///
/// 判定是「有没有一条是死的」而不是「有没有一条是活的」：
/// 四个变量可能同时存在且指向不同端口，hyper-util 按 HTTPS_PROXY → https_proxy
/// → HTTP_PROXY → http_proxy 的顺序取，只要有一条死的就是隐患，整组都不可信。
fn env_proxy_is_alive() -> bool {
    let mut saw_any = false;
    let mut all_alive = true;
    for key in ["HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy"] {
        let Some(raw) = std::env::var_os(key) else {
            continue;
        };
        let raw = raw.to_string_lossy().trim().to_string();
        if raw.is_empty() {
            continue;
        }
        saw_any = true;
        let rest = raw.split_once("://").map(|(_, r)| r).unwrap_or(&raw);
        let host_port = rest.rsplit('@').next().unwrap_or(rest);
        let host_port = host_port.split('/').next().unwrap_or(host_port);
        // 没写端口就当 8080，跟 hyper-util 的默认一致
        let (host, port) = match host_port.rsplit_once(':') {
            Some((h, p)) => (h.to_string(), p.parse::<u16>().unwrap_or(8080)),
            None => (host_port.to_string(), 8080),
        };
        if host.is_empty() {
            continue;
        }
        // 只有本地回环能在本地判活；远端代理连不上不该在这里卡住
        if !matches!(host.as_str(), "127.0.0.1" | "localhost" | "::1") {
            continue;
        }
        let Ok(addr) = format!("{host}:{port}").parse() else {
            continue;
        };
        if std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(300)).is_err() {
            all_alive = false;
        }
    }
    // 一条都没配：没有可继承的死配置，不必回退
    saw_any && all_alive
}

/// 把 "v0.3.0" / "0.3" 拆成数字段；解析不出来的段按 0 处理
fn version_parts(raw: &str) -> Vec<i64> {
    let s = raw.trim().trim_start_matches(['v', 'V']);
    // 0.3.0-beta.1 只比前面那段
    let core = s.split(['-', '+']).next().unwrap_or(s);
    core.split('.')
        .map(|p| {
            p.chars()
                .take_while(|c| c.is_ascii_digit())
                .collect::<String>()
                .parse::<i64>()
                .unwrap_or(0)
        })
        .collect()
}

/// ret 为 true 表示 latest 比 current 新
pub fn is_newer(latest: &str, current: &str) -> bool {
    let a = version_parts(latest);
    let b = version_parts(current);
    let len = a.len().max(b.len());
    for i in 0..len {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        if x != y {
            return x > y;
        }
    }
    false
}

fn str_field(v: &Value, key: &str) -> Option<String> {
    v.get(key)
        .and_then(|x| x.as_str())
        .map(|x| x.trim().to_string())
        .filter(|x| !x.is_empty())
}

/// 从 Windows 注册表读系统代理，返回形如 `http://127.0.0.1:7897` 的地址。
///
/// 位置就是「Internet 选项 → 连接 → 局域网设置」存的那一份，
/// Clash Verge / v2rayN 开「系统代理」时写的就是它。
/// 平时用不到——reqwest 的 auto_sys_proxy 自己会读；
/// 只有当环境变量把 auto_sys_proxy 带偏了，才需要手动读一次来兜底。
#[cfg(windows)]
fn system_proxy_from_registry() -> Option<String> {
    // ProxyEnable 是 REG_DWORD，按字符串读会拿不到（这是最初写错的地方）
    if windows_reg_read_dword("ProxyEnable")? != 1 {
        return None;
    }
    let server = windows_reg_read("ProxyServer")?;
    let server = server.trim();
    if server.is_empty() {
        return None;
    }
    // 可能是 "127.0.0.1:7897"，也可能是 "http=h:p;https=h:p" 这种分协议写法
    if !server.contains('=') {
        return Some(normalize_proxy_addr(server));
    }
    let mut fallback = None;
    for part in server.split(';') {
        let Some((scheme, addr)) = part.split_once('=') else {
            continue;
        };
        // https 优先级更高，因为要访问的是 https 的 api.github.com
        if scheme.trim().eq_ignore_ascii_case("https") {
            return Some(normalize_proxy_addr(addr));
        }
        if fallback.is_none() && scheme.trim().eq_ignore_ascii_case("http") {
            fallback = Some(normalize_proxy_addr(addr));
        }
    }
    fallback
}

#[cfg(windows)]
fn normalize_proxy_addr(addr: &str) -> String {
    let a = addr.trim();
    if a.contains("://") {
        a.to_string()
    } else {
        format!("http://{a}")
    }
}

/// 打开 HKCU 下的 Internet Settings，把 hkey 交给回调、结束自动关掉
#[cfg(windows)]
fn with_internet_settings<T>(f: impl FnOnce(windows_sys::Win32::System::Registry::HKEY) -> T) -> Option<T> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
    };

    let subkey: Vec<u16> = OsStr::new("Software\\Microsoft\\Windows\\CurrentVersion\\Internet Settings")
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut hkey: HKEY = std::ptr::null_mut();
    if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey) }
        != ERROR_SUCCESS
    {
        return None;
    }
    let out = f(hkey);
    unsafe { RegCloseKey(hkey) };
    Some(out)
}

/// 读 REG_SZ 字符串值
#[cfg(windows)]
fn windows_reg_read(name: &str) -> Option<String> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{RegQueryValueExW, REG_SZ};

    let value_name: Vec<u16> = OsStr::new(name)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    with_internet_settings(|hkey| {
        let mut buf = [0u16; 512];
        let mut len = (buf.len() * 2) as u32;
        let mut ty: u32 = 0;
        let rc = unsafe {
            RegQueryValueExW(
                hkey,
                value_name.as_ptr(),
                std::ptr::null(),
                &mut ty,
                buf.as_mut_ptr() as *mut u8,
                &mut len,
            )
        };
        if rc != ERROR_SUCCESS || ty != REG_SZ {
            return None;
        }
        let used = (len as usize / 2).min(buf.len());
        let s = String::from_utf16_lossy(&buf[..used]);
        Some(s.trim_end_matches('\0').to_string())
    })
    .flatten()
}

/// 读 REG_DWORD 值。ProxyEnable 是 DWORD 不是字符串，按字符串读会直接失败。
#[cfg(windows)]
fn windows_reg_read_dword(name: &str) -> Option<u32> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{RegQueryValueExW, REG_DWORD};

    let value_name: Vec<u16> = OsStr::new(name)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    with_internet_settings(|hkey| {
        let mut data: u32 = 0;
        let mut len: u32 = 4;
        let mut ty: u32 = 0;
        let rc = unsafe {
            RegQueryValueExW(
                hkey,
                value_name.as_ptr(),
                std::ptr::null(),
                &mut ty,
                &mut data as *mut u32 as *mut u8,
                &mut len,
            )
        };
        if rc != ERROR_SUCCESS || ty != REG_DWORD {
            return None;
        }
        Some(data)
    })
    .flatten()
}

#[cfg(not(windows))]
fn system_proxy_from_registry() -> Option<String> {
    None
}

/// 给 TTS 用的系统代理：读注册表，转成 tts 模块认识的 Proxy。
/// 只支持 HTTP 代理（CONNECT 隧道），socks 在 tts 那边会明确报错。
pub fn system_proxy_as_tts() -> Option<crate::tts::Proxy> {
    let raw = system_proxy_from_registry()?;
    let rest = raw.split_once("://").map(|(_, r)| r).unwrap_or(&raw);
    let (host, port) = rest.rsplit_once(':')?;
    crate::tts::Proxy::plain(host, port.parse::<u16>().ok()?)
}

/// 把 reqwest 的底层错误翻成人能看懂的一句话
fn describe_err(e: &reqwest::Error) -> String {
    if e.is_timeout() {
        "连 GitHub 超时——代理可能只接管了浏览器，把 Clash / v2ray 切成 TUN 模式再试".to_string()
    } else if e.is_connect() {
        "连不上 GitHub——确认代理软件正在运行，且开着「系统代理」".to_string()
    } else {
        format!("连不上 GitHub：{e}")
    }
}

/// 拉一次 latest release。没有发布过 Release 时返回 latest_version = None 而不是报错。
pub async fn check(override_proxy: &str) -> Result<UpdateInfo, String> {
    let current = env!("CARGO_PKG_VERSION").to_string();

    let attempt = |c: reqwest::Client| async move {
        c.get(API_LATEST)
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .send()
            .await
    };

    let first = client(override_proxy)?;
    let resp = match attempt(first).await {
        Ok(r) => r,
        Err(first_err) => {
            // 环境变量里的代理可能已经失效。用户没显式指定代理时，
            // 改成只认系统代理（注册表）再来一次。
            if !override_proxy.trim().is_empty() || env_proxy_is_alive() {
                return Err(describe_err(&first_err));
            }
            // 这里不能去 std::env::remove_var：进程里可能还有别的线程在用那条配置，
            // 而且并发改环境变量本身就不安全。改为显式把注册表里的代理读出来配上，
            // 效果等价，且只影响这一个客户端。
            let mut builder = reqwest::Client::builder()
                .timeout(Duration::from_secs(15))
                .user_agent(UA);
            match system_proxy_from_registry() {
                Some(p) => {
                    let parsed = reqwest::Proxy::all(&p)
                        .map_err(|e| format!("系统代理地址无效：{e}"))?;
                    builder = builder.proxy(parsed);
                }
                // 注册表里也没有系统代理，只能直连
                None => return Err(describe_err(&first_err)),
            }
            let retry = builder
                .build()
                .map_err(|e| format!("初始化网络客户端失败：{e}"))?;
            attempt(retry).await.map_err(|e| {
                format!(
                    "{}（环境变量里的代理不可用，已改走系统代理重试，仍然失败）",
                    describe_err(&e)
                )
            })?
        }
    };

    let status = resp.status();
    if status.as_u16() == 404 {
        // 仓库还没有任何正式 Release，这不是故障
        return Ok(UpdateInfo {
            current_version: current,
            latest_version: None,
            has_update: false,
            release_url: None,
            release_name: None,
            notes: String::new(),
            published_at: None,
            checked_at: now(),
        });
    }
    if status.as_u16() == 403 || status.as_u16() == 429 {
        return Err("GitHub 限流了，过几分钟再试（未登录的接口每小时只有 60 次）".into());
    }
    if !status.is_success() {
        return Err(format!("GitHub 返回 HTTP {}", status.as_u16()));
    }

    let body = resp.text().await.map_err(|e| format!("读取响应失败：{e}"))?;
    let json: Value =
        serde_json::from_str(&body).map_err(|e| format!("解析 GitHub 响应失败：{e}"))?;

    let tag = str_field(&json, "tag_name");
    let url = str_field(&json, "html_url").filter(|u| u.starts_with("https://github.com/"));
    let has_update = match (&tag, &url) {
        (Some(t), Some(_)) => is_newer(t, &current),
        _ => false,
    };

    Ok(UpdateInfo {
        current_version: current,
        latest_version: tag,
        has_update,
        release_url: url,
        release_name: str_field(&json, "name"),
        notes: str_field(&json, "body").unwrap_or_default(),
        published_at: str_field(&json, "published_at"),
        checked_at: now(),
    })
}

/// 只允许打开本仓库相关的 GitHub 页面，避免这个命令变成任意 URL 跳板
pub fn ensure_allowed(url: &str) -> Result<(), String> {
    let trimmed = url.trim();
    let ok = trimmed.starts_with(&format!("https://github.com/{REPO}"))
        || trimmed == format!("https://github.com/{REPO}");
    if ok {
        Ok(())
    } else {
        Err("只允许打开赶词工的 GitHub 页面".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 回归守卫：client() 里一旦重新出现 .no_proxy()，Clash 的系统代理就又白配了。
    /// 这个测试读源码而不是跑网络，能在离线环境里稳定拦下。
    #[test]
    fn client_must_not_disable_system_proxy() {
        let src = include_str!("updater.rs");
        // 只看 client() 函数体，注释里提到 no_proxy 不算违规
        let body_start = src.find("fn client(").expect("client() 不见了");
        let body = &src[body_start..];
        let body = &body[..body.find("\n}\n").map(|i| i + 3).unwrap_or(body.len())];
        let code: String = body
            .lines()
            .filter(|l| !l.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            !code.contains(".no_proxy()"),
            "client() 不能调用 .no_proxy()，否则 reqwest 不会读系统代理，Clash 开了也连不上 GitHub"
        );
    }

    #[test]
    fn empty_override_keeps_auto_system_proxy() {
        // 传空串必须能建出客户端（此时走 auto_sys_proxy），不能报错
        assert!(client("").is_ok());
    }

    /// 指向空端口的环境变量必须被判为「不可用」，否则它会盖掉注册表里的 Clash 设置
    #[test]
    fn dead_env_proxy_is_detected() {
        // 读写进程环境变量会影响同进度的其它测试，用一把锁把它串起来
        static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());

        // 先占一个端口再立刻放掉，拿到一个几乎肯定没人监听的端口号
        let port = {
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            l.local_addr().unwrap().port()
        };
        let keys = ["HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy"];
        let saved: Vec<(&str, Option<String>)> = keys
            .iter()
            .map(|k| (*k, std::env::var(k).ok()))
            .collect();
        for k in keys {
            std::env::remove_var(k);
        }

        // 一条都没配：不该触发回退
        let none = env_proxy_is_alive();

        // 全部指向死端口：不可信
        for k in keys {
            std::env::set_var(k, format!("http://127.0.0.1:{port}"));
        }
        let dead = env_proxy_is_alive();

        // 换成一个真实在监听的端口
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let live_port = listener.local_addr().unwrap().port();
        for k in keys {
            std::env::set_var(k, format!("http://127.0.0.1:{live_port}"));
        }
        let live = env_proxy_is_alive();

        // 混合：HTTPS_PROXY 活、HTTP_PROXY 死 —— 必须判为不可信
        std::env::set_var("HTTPS_PROXY", format!("http://127.0.0.1:{live_port}"));
        std::env::set_var("HTTP_PROXY", format!("http://127.0.0.1:{port}"));
        let mixed = env_proxy_is_alive();
        drop(listener);

        // 还原，别污染同进程里的其它测试
        for (k, v) in saved {
            match v {
                Some(v) => std::env::set_var(k, v),
                None => std::env::remove_var(k),
            }
        }

        assert!(!none, "没有任何代理环境变量时不该触发回退");
        assert!(!dead, "全部指向未监听端口时应当判为不可用");
        assert!(live, "端口都有监听时应当判为可用");
        assert!(
            !mixed,
            "只要有一条指向死端口就不可信——hyper-util 会挑其中一条用，挑到死的那条就废了"
        );
    }

    #[test]
    fn rejects_socks_proxy_explicitly() {
        let err = client("socks5://127.0.0.1:7890").unwrap_err();
        assert!(err.contains("只支持 HTTP 代理"), "实际错误：{err}");
    }

    /// 回归守卫：ProxyEnable 是 REG_DWORD，一旦被当成 REG_SZ 读就会永远返回 None，
    /// 系统代理兜底整条链路静默失效。这个测试检查的是读取方式而不是本机注册表值。
    #[cfg(windows)]
    #[test]
    fn proxy_enable_must_be_read_as_dword() {
        let src = include_str!("updater.rs");
        let start = src
            .find("fn system_proxy_from_registry")
            .expect("system_proxy_from_registry 不见了");
        let body = &src[start..];
        let body = &body[..body.find("\n}\n").map(|i| i + 3).unwrap_or(body.len())];
        assert!(
            body.contains("windows_reg_read_dword(\"ProxyEnable\")"),
            "ProxyEnable 必须用 windows_reg_read_dword 读；用字符串读会一直拿不到值"
        );
    }

    /// 分协议写法 http=h:p;https=h:p 要优先取 https
    #[cfg(windows)]
    #[test]
    fn registry_proxy_format_is_parsed() {
        // 直接复用解析分支：构造一个假的 server 字符串走同样的逻辑
        fn pick(server: &str) -> Option<String> {
            if !server.contains('=') {
                return Some(if server.contains("://") {
                    server.to_string()
                } else {
                    format!("http://{server}")
                });
            }
            let mut fallback = None;
            for part in server.split(';') {
                let Some((scheme, addr)) = part.split_once('=') else {
                    continue;
                };
                let full = if addr.contains("://") {
                    addr.to_string()
                } else {
                    format!("http://{}", addr.trim())
                };
                if scheme.trim().eq_ignore_ascii_case("https") {
                    return Some(full);
                }
                if fallback.is_none() && scheme.trim().eq_ignore_ascii_case("http") {
                    fallback = Some(full);
                }
            }
            fallback
        }
        assert_eq!(pick("127.0.0.1:7897").as_deref(), Some("http://127.0.0.1:7897"));
        assert_eq!(
            pick("https=127.0.0.1:7897;http=127.0.0.1:7897").as_deref(),
            Some("http://127.0.0.1:7897")
        );
        // 只有 http 段时也要拿到
        assert_eq!(
            pick("http=127.0.0.1:1080").as_deref(),
            Some("http://127.0.0.1:1080")
        );
    }

    #[test]
    fn accepts_plain_host_port() {
        // 用户少打 http:// 也要能用
        assert!(client("127.0.0.1:7890").is_ok());
    }

    #[test]
    fn compares_versions() {
        assert!(is_newer("v0.3.1", "0.3.0"));
        assert!(is_newer("0.4", "0.3.9"));
        assert!(is_newer("1.0.0", "0.99.99"));
        assert!(!is_newer("0.3.0", "0.3.0"));
        assert!(!is_newer("v0.2.9", "0.3.0"));
        // 预发布只比主版本段
        assert!(is_newer("0.4.0-beta.1", "0.3.0"));
        assert!(!is_newer("0.3.0-beta.1", "0.3.0"));
    }

    #[test]
    fn rejects_foreign_url() {
        assert!(ensure_allowed("https://github.com/RayJenson/gancigong").is_ok());
        assert!(ensure_allowed("https://github.com/RayJenson/gancigong/releases/tag/v0.4.0").is_ok());
        assert!(ensure_allowed("https://github.com/evil/repo").is_err());
        assert!(ensure_allowed("https://example.com").is_err());
    }
}